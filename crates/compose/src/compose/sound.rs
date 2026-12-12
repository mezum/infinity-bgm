//! 音作り: パートごとの音源 (プリセット + ADSR・フィルタ・モジュレーションの上書き) とエフェクトチェーン。
//!
//! - チェーンは役割ごとに決めた順 (EQ → 歪み / モジュレーション系 → サイドチェインコンプ → 空間系) で並べる。
//!   方針と各値の根拠は docs/sound_design.md
//! - 曲ごとの個性: 音色の選択 (リード・ベース・コード・アルペジオ) とチェーンの一部 (モジュレーション系の種類、
//!   ディレイタイム、リバーブの大きさ) を、メロディとは別の乱数系列 ("sound") で選ぶ
//! - 低域を持つのはキックとベースだけ (他は `eq` の `hp` で切る)。キックとベースは中央・ドライ
//! - リバーブは負荷が掛かるので 1 曲 6 本まで (クラップ・スネア・パッド・リード・鍵盤・ライザー)。
//!   チップチューンは使わない
//! - サイドチェインは `comp` の `source: kick`。閾値はキックのピーク (≒ 0 dBFS) から、狙いのゲインリダクションを逆算する

// fx! マクロは全フィールドを書いたときも `..Default::default()` を付ける
#![allow(clippy::needless_update)]

use super::{Builder, Family, Plan, Rng, family};
use crate::Genre;
use crate::fx::{Comp, FxSpec};
use crate::score::{Follow, Instrument};
use crate::synth::{
    ChimeDir, DRUM_VARS, DrumKind, DrumKit, DrumParams, EnvParams, FilterMode, LfoParams, LfoWave,
    ModDst, ModRoute, ModSrc, NoiseKind, Preset, SynthParams, Wave,
};
use std::collections::BTreeSet;

/// `fx!(Eq { hp: 200.0 })` → `FxSpec::Eq(Eq { hp: 200.0, ..Default::default() })`
macro_rules! fx {
    ($t:ident { $($f:ident : $v:expr),* $(,)? }) => {
        FxSpec::$t(crate::fx::$t { $($f: $v,)* ..Default::default() })
    };
}

/// シェイカー (ハウスだけ) の音量
const SHAKER_VOL: f32 = 0.16;

/// サイドチェインの検出元 (キック) のピーク (dBFS)。キックの eq 通過後の実測値
const KICK_PEAK_DB: f32 = 0.0;

pub(crate) mod chains;
pub(super) mod deephouse;
pub(super) mod dubstep;
pub(super) mod expression;
pub(super) mod lead_layers;
pub(super) mod nudisco;
pub(super) mod psytrance;
pub(super) mod synthwave;
pub(super) mod techno;
pub(crate) mod uppers;
pub(super) mod vary;

/// キックで `gr` dB 下がるサイドチェインコンプ (閾値は整数 dB に丸める)
fn sidechain(gr: f32, ratio: f32, attack: f32, release: f32) -> FxSpec {
    sidechain_from("kick", gr, ratio, attack, release)
}

/// 検出元を指定したサイドチェインコンプ (ゴーストキック `kick_sc` など)
fn sidechain_from(source: &str, gr: f32, ratio: f32, attack: f32, release: f32) -> FxSpec {
    FxSpec::Comp(Comp {
        threshold: (KICK_PEAK_DB - gr / (1.0 - 1.0 / ratio)).round(),
        ratio,
        attack,
        release,
        source: source.into(),
        ..Default::default()
    })
}

/// キックのノート頭で決まった形に下げるダッキング (`depth` = 下げる割合、`release` = 戻るまでの拍)。
/// 持続音 (パッド・サブベース) を拍に合わせて「うねらせる」ときに使う
fn duck(source: &str, depth: f32, release: f32) -> FxSpec {
    fx!(Duck {
        source: source.into(),
        depth: depth,
        release: release
    })
}

/// キックと同じ拍に音がある (重なる) ベースのパターン。裏拍だけのパターンはキックと重ならない
pub(super) fn bass_on_kick(pattern: &str) -> bool {
    super::rhythm::on_kick(pattern)
}

/// ベースの音色とパターンの相性: アシッドのパターン (スライド付き) は acid で、acid は他のパターンでは使わない。
/// reese は長い音のパターンだけ (短く刻むと唸りが出ない)
fn fit_bass(g: Genre, pattern: &str, bass: Bass) -> Bass {
    match bass {
        _ if pattern == "bass_acid" => Bass::Acid,
        Bass::Acid if g == Genre::Trance => Bass::TranceRolling,
        Bass::Acid => Bass::SawPluck,
        Bass::Reese if !super::rhythm::legato(pattern) => Bass::Growl,
        b => b,
    }
}

/// 他のジャンルに足したサイの音色の音量の倍率 (同じフレーズのソロの RMS を元の候補に揃える。`new_presets_level_matched`)
pub(crate) const PSY_ROLL_GAIN: f32 = 1.51;
pub(crate) const PSY_FM_ARP_GAIN: f32 = 0.55;

fn synth(preset: Option<Preset>, f: impl FnOnce(&mut SynthParams)) -> Instrument {
    let mut p = Preset::base(preset);
    p.preset = preset;
    f(&mut p);
    Instrument::Synth(p)
}

fn drum(kind: DrumKind, f: impl FnOnce(&mut DrumParams)) -> Instrument {
    let mut p = DrumParams {
        kind,
        ..Default::default()
    };
    f(&mut p);
    Instrument::Drum(p)
}

fn adsr(s: &mut SynthParams, a: f32, d: f32, su: f32, r: f32) {
    (s.attack, s.decay, s.sustain, s.release) = (a, d, su, r);
}

/// ディレイビブラート (lfo1 → pitch)
fn vibrato(s: &mut SynthParams, rate: f32, delay: f32, depth: f32) {
    s.lfo1 = LfoParams {
        rate,
        delay,
        ..Default::default()
    };
    s.mods.retain(|m| m.src != ModSrc::Lfo1);
    s.mods.push(ModRoute {
        src: ModSrc::Lfo1,
        dst: ModDst::Pitch,
        depth,
    });
}

/// ユーロビートのリフ・主旋律のアタック (docs/sound_design.md「主役の聞き取りやすさ」「ユーロビートのリード」): 頭だけ大きく
/// すぐ落とす (D 50 ms で S 0.35 へ) + フィルタエンベロープで頭を明るく (+2.2 oct、40 ms)、リリースは 40 ms までに縮める
/// (サビの 16 分の連打の粒が前の音の尾で埋まらない。2026-12 に D 80 ms・S 0.45・+1.8 oct 60 ms・リリースは音源のまま
/// から変更)。持続が下がる分は音量 `PUNCH_GAIN` で戻す
fn punch(s: &mut SynthParams) {
    (s.attack, s.decay, s.sustain) = (0.001, 0.05, 0.35);
    s.release = s.release.min(0.04);
    s.filter.env = s.filter.env.max(2.2);
    s.filter.decay = 0.04;
}

/// 作曲で使う fm_bell のローパス (Hz)。プリセットの 2.5 kHz (ベル系の高音の対処) から少し開く (高域の戻し。
/// 3.2〜8 kHz の山はテスト `bell_highs` で見る)。プリセットは手書きの譜面が使うので変えない
const BELL_LP: f32 = 3500.0;

/// トランス・ユーロビートの saw 系のリードのカットオフの倍率 (+7 半音。docs/sound_design.md「高域の戻し」)
const LEAD_OPEN: f32 = 1.5;

/// リードのホールの残響に入れる高域の上限 (Hz。8 kHz から開いた。高域の戻し)
const LEAD_HALL_HIGHCUT: f32 = 10000.0;

/// `punch` の持続の低下 (S 0.75 前後 → 0.35) を戻す音量の倍率 (+4.9 dB)
const PUNCH_GAIN: f32 = 1.75;

/// リリースの長い音源 (euro_lead 200 ms・supersaw 250 ms) は `punch` で 40 ms に縮めた分の尾も無くなるので、さらに +0.8 dB
const CUT_GAIN: f32 = 1.1;

fn route(s: &mut SynthParams, src: ModSrc, dst: ModDst, depth: f32) {
    s.mods.push(ModRoute { src, dst, depth });
}

/// 揺れ物 (リード・パッド・コードに挿すモジュレーション系)。`choose` で曲ごとに 1 種類選んで全パートに挿し、
/// チェーンの型 (`chains`) が役割ごとに引き直す
#[derive(Clone, Copy, PartialEq, Debug)]
enum Motion {
    Chorus,
    Flanger,
    Phaser,
    /// 左右逆相のトレモロ (チェーンの型 `chains` だけが使う)
    Tremolo,
}

impl Motion {
    /// 量は amount (0〜1) で決める。テンポ同期の遅い揺れ
    fn fx(self, amount: f32) -> FxSpec {
        match self {
            Motion::Chorus => fx!(Chorus {
                sync: 4.0,
                depth: 3.0,
                mix: 0.5 * amount,
                phase: 0.5
            }),
            Motion::Flanger => fx!(Flanger {
                delay: 1.5,
                depth: 2.5,
                feedback: 0.45,
                sync: 16.0,
                mix: 0.4 * amount
            }),
            Motion::Phaser => fx!(Phaser {
                freq: 900.0,
                depth: 1.5,
                feedback: 0.4,
                sync: 8.0,
                mix: 0.5 * amount
            }),
            Motion::Tremolo => fx!(Tremolo {
                depth: ((0.15 + 0.2 * amount) * 100.0).round() / 100.0,
                sync: 1.0,
                phase: 0.5
            }),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Lead {
    /// supersaw (トランスの定番)
    Supersaw,
    /// supersaw + 1 オクターブ上の矩形波 + 軽い歪み (big room / ユーロビートのシンセリード)
    SawSquare,
    /// パルス波 + PWM + ビブラート (チップ風、EDM)
    Chip,
    /// 2 オペレータ FM のブラス風リード (EDM)
    FmBrass,
    /// FM エレピ (ハウスのピアノリフ)
    Epiano,
    /// オルガン (ハウス)
    Organ,
    /// FM ベル (ハウス)
    Bell,
    /// supersaw + 1 オクターブ下の saw (トランス)
    Trance,
    /// big room リード (広いデチューン + 矩形波 + 頭のピッチダイブ)
    Bigroom,
    /// ユーロビートの明るい saw リード
    Euro,
    /// ユーロビートのシンセリフ: 強いアタック・短いリリースの supersaw + ノイズ + 歪み
    Hyper,
    /// ユーロビートの厚いリード: saw × 9 + 1 オクターブ下の saw + 頭のピッチの落とし + ノイズ + 歪み (ユーロビートの既定)
    Thick,
}

#[derive(Clone, Copy, PartialEq)]
enum Bass {
    /// 鋸歯状波 + サブ、フィルタエンベロープで弾く (ハウス / トランスの裏打ち・ローリング)
    SawPluck,
    /// 303 風
    Acid,
    /// FM ベース
    Fm,
    /// reese (デチューンした 2 本の鋸歯状波 + フェイザー)
    Reese,
    /// 鋸歯状波 + ドライブ (EDM)
    SawDrive,
    /// オクターブベース (ユーロビート、鋸歯状波 + 1 オクターブ下の矩形波)
    Octave,
    /// M1 オルガンベース (ハウス)
    HouseOrgan,
    /// FM ベース (ハウス。DX100 / TX81Z 風の頭だけ明るい短いベース)
    HouseFm,
    /// サイの短いプラックのベース (`psy_bass`。トランスのローリングの別案)
    PsyRoll,
    /// ローリングベース (トランス)
    TranceRolling,
    /// 歪ませたミッドベース (EDM、8 分でフィルタがうなる)
    Growl,
}

#[derive(Clone, Copy, PartialEq)]
enum Chords {
    Stab,
    Organ,
    Epiano,
    /// トランスのゲート: supersaw を短く刻む
    GateSaw,
    /// トランスのゲート: パッド系 (柔らかい)
    GatePad,
    Pluck,
    /// big room の広いプラックコード
    BigroomPluck,
    Brass,
}

#[derive(Clone, Copy, PartialEq)]
enum Arp {
    /// トランスのプラック
    Pluck,
    /// 素の pluck (EDM)
    EdmPluck,
    Bell,
    /// 撥弦 (ハープ / ギター風)
    Ks,
    /// 三角波の短い減衰
    Tri,
    /// うなる FM のシーケンス (`psy_fm`。トランスのプラックの別案)
    PsyFm,
}

/// 曲ごとの音色とチェーンの選択
struct Sound {
    lead: Lead,
    bass: Bass,
    chords: Chords,
    arp: Arp,
    motion: Motion,
    /// リードのディレイタイム (拍)
    delay: f32,
    /// ホール (パッド・リード) のリバーブの大きさ
    hall: f32,
    /// チップチューン: リードにしゃくり (ピッチスライド) を付ける
    scoop: bool,
    /// チップチューン: ビットクラッシュのビット数
    bits: f32,
    /// パッドの音色 (低め・主役) と、ブレイクと最後のドロップに重ねる高域のパッド (無しもある)
    pad: Preset,
    pad2: Option<Preset>,
    /// ベースをサブ (サイン波、深くダッキング) とミッド (倍音、浅いサイドチェイン) の 2 トラックに分ける
    sub: bool,
    /// 無音のゴーストキック (`kick_sc`) を検出元にして、キックが抜けるブレイクでもパッドをポンピングさせる
    ghost: bool,
}

fn choose(g: Genre, rng: &mut Rng) -> Sound {
    use Genre::*;
    let lead = *rng.pick(match g {
        House => &[Lead::Epiano, Lead::Epiano, Lead::Organ, Lead::Bell][..],
        // ジャンル間で同じ音色を使い回さない (big room の矩形波重ねはユーロビートだけ、チップ風はチップチューンだけ)
        Trance => &[Lead::Supersaw, Lead::Supersaw, Lead::Trance],
        // EDM のドロップは big room のリードが主 (FM ブラスは時々)
        Edm => &[Lead::Bigroom, Lead::Bigroom, Lead::Bigroom, Lead::FmBrass],
        // 既定は厚いリード (6/10)。従来のシンセリフ用の歪んだ supersaw・明るい saw リード・矩形波重ねは時々
        Eurobeat => &[
            Lead::Thick,
            Lead::Thick,
            Lead::Thick,
            Lead::Thick,
            Lead::Thick,
            Lead::Thick,
            Lead::Hyper,
            Lead::Hyper,
            Lead::Euro,
            Lead::SawSquare,
        ],
        Chiptune => &[Lead::Chip],
        Techno => &[Lead::Supersaw], // 使わない (テクノは techno.rs で作る)
        DeepHouse => &[Lead::Epiano], // 使わない (ディープハウスは deephouse.rs で作る)
        Dubstep => &[Lead::Supersaw], // 使わない (ダブステップは dubstep.rs で作る)
        Synthwave => &[Lead::Supersaw], // 使わない (シンセウェーブは synthwave.rs で作る)
        NuDisco => &[Lead::Supersaw], // 使わない (ニューディスコは nudisco.rs で作る)
        Psytrance => &[Lead::Supersaw], // 使わない (サイケデリックトランスは psytrance.rs で作る)
    });
    let bass = *rng.pick(match g {
        // オルガンベース・FM ベースが主 (鋸歯状波のプラックは時々。アシッドはパターンで決まる)
        House => &[
            Bass::HouseOrgan,
            Bass::HouseOrgan,
            Bass::HouseOrgan,
            Bass::HouseFm,
            Bass::HouseFm,
            Bass::HouseFm,
            Bass::SawPluck,
        ][..],
        Trance => &[
            Bass::TranceRolling,
            Bass::TranceRolling,
            Bass::Acid,
            Bass::PsyRoll,
        ],
        Edm => &[Bass::Growl, Bass::Reese, Bass::SawDrive],
        // ユーロビートのベースは硬い FM が定番 (オクターブベースの saw と半々より FM 寄りに)
        Eurobeat => &[Bass::Octave, Bass::Fm, Bass::Fm],
        Chiptune => &[Bass::Octave],    // 使わない
        Techno => &[Bass::SawPluck],    // 使わない
        DeepHouse => &[Bass::SawPluck], // 使わない
        Dubstep => &[Bass::SawPluck],   // 使わない
        Synthwave => &[Bass::SawPluck], // 使わない
        NuDisco => &[Bass::SawPluck],   // 使わない
        Psytrance => &[Bass::SawPluck], // 使わない
    });
    let chords = *rng.pick(match g {
        // リードと同じ鍵盤にならないようにする
        House if lead == Lead::Organ => &[Chords::Stab, Chords::Epiano][..],
        House if lead == Lead::Epiano => &[Chords::Stab, Chords::Stab, Chords::Organ],
        House => &[Chords::Stab, Chords::Organ, Chords::Epiano],
        // トランスゲートは supersaw を刻むのが定番 (柔らかいパッドのゲートは時々)
        Trance => &[
            Chords::GateSaw,
            Chords::GateSaw,
            Chords::GateSaw,
            Chords::GatePad,
        ],
        Edm => &[Chords::Pluck, Chords::BigroomPluck, Chords::BigroomPluck],
        Eurobeat => &[Chords::Brass],
        Chiptune => &[Chords::Pluck], // 使わない (チップチューンは chip() で別に作る)
        Techno => &[Chords::Stab],    // 使わない
        DeepHouse => &[Chords::Stab], // 使わない
        Dubstep => &[Chords::Stab],   // 使わない
        Synthwave => &[Chords::Stab], // 使わない
        NuDisco => &[Chords::Stab],   // 使わない
        Psytrance => &[Chords::Stab], // 使わない
    });
    let arp = *rng.pick(match g {
        Trance => &[Arp::Pluck, Arp::Pluck, Arp::Bell, Arp::PsyFm][..],
        Edm => &[Arp::EdmPluck, Arp::EdmPluck],
        Eurobeat => &[Arp::Ks, Arp::Tri],
        _ => &[Arp::Pluck],
    });
    let motion = *rng.pick(match g {
        House => &[Motion::Flanger, Motion::Phaser, Motion::Chorus][..],
        Eurobeat => &[Motion::Chorus, Motion::Chorus, Motion::Phaser],
        _ => &[Motion::Chorus, Motion::Flanger, Motion::Phaser],
    });
    Sound {
        lead,
        bass,
        chords,
        arp,
        motion,
        delay: *rng.pick(&[0.75, 0.75, 0.5, 1.5]),
        // ハウスは短め (ルーム〜小さいホール)。他は大きいホール
        hall: if g == House {
            *rng.pick(&[0.6, 0.66, 0.72])
        } else {
            *rng.pick(&[0.78, 0.85, 0.92])
        },
        scoop: rng.chance(0.5),
        bits: *rng.pick(&[6.0, 7.0, 8.0]),
        pad: Preset::Pad,
        pad2: None,
        sub: false,
        ghost: false,
    }
}

/// パッドとベースの構成の選択 (既存の選択の乱数列を変えないよう、後から別に引く)
fn choose_layers(g: Genre, rng: &mut Rng, sd: &mut Sound) {
    use Genre::*;
    use Preset::*;
    sd.pad = *rng.pick(match g {
        // ジャンルごとに重ならないようにする (ユーロビートはストリングス、ハウスは暖かい / PWM)
        House => &[WarmPad, PwmPad][..],
        Trance => &[Pad, SweepPad],
        Edm => &[DarkPad, GlassPad],
        Eurobeat => &[StringPad, StringPad, ChoirPad],
        Chiptune => &[Pad],  // 使わない
        Techno => &[Pad],    // 使わない
        DeepHouse => &[Pad], // 使わない
        Dubstep => &[Pad],   // 使わない
        Synthwave => &[Pad], // 使わない
        NuDisco => &[Pad],   // 使わない
        Psytrance => &[Pad], // 使わない
    });
    let highs: Vec<Preset> = [AirPad, GlassPad, ChoirPad, StringPad]
        .into_iter()
        .filter(|&x| x != sd.pad)
        .collect();
    let p2 = match g {
        // テクノは高域のパッドを重ねない (ドローンだけで暗く保つ)
        Chiptune | Techno | DeepHouse | Dubstep | Synthwave | NuDisco | Psytrance => 0.0,
        House => 0.5,
        _ => 0.75,
    };
    sd.pad2 = rng.chance(p2).then(|| *rng.pick(&highs));
    sd.sub = matches!(g, House | Trance | Edm) && rng.chance(0.4);
    sd.ghost = matches!(g, Trance | Edm | Techno | Psytrance) && rng.chance(0.5);
}

/// トラックの定義 (名前, 音源, 音量, パン, エフェクト, follow, オクターブ)。
/// 音量は mix_report (tests/reports/sound.rs) の RMS・帯域バランスを見ながら決めた
pub(super) fn define_tracks(b: &mut Builder, p: &Plan) {
    let g = p.genre;
    let mut sd = choose(g, &mut Rng::new(p.seed, "sound"));
    sd.bass = fit_bass(g, p.kit.bass, sd.bass);
    choose_layers(g, &mut Rng::new(p.seed, "layers"), &mut sd);
    let kick = drums(b, g, p, &mut Rng::new(p.seed, "kit"));
    fx_tracks(b, g, p.bpm);
    if family(g) == Family::Chip {
        chip(b, p, &sd);
        return;
    }
    if sd.ghost {
        // ゴーストキック: キックと同じ音色で音量 0。サイドチェインの検出元にだけ使う (配置は compose 側)
        b.track(
            "kick_sc",
            kick,
            0.0,
            0.0,
            vec![fx!(Eq {
                low: 2.0,
                low_freq: 80.0,
                hp: 30.0
            })],
            (Follow::None, 0),
        );
    }
    if g == Genre::Techno {
        let tune = techno_tune(p);
        techno::tracks(b, p, tune, sd.ghost);
        return;
    }
    if g == Genre::DeepHouse {
        deephouse::tracks(b, p);
        return;
    }
    if g == Genre::Dubstep {
        dubstep::tracks(b, p);
        return;
    }
    if g == Genre::Synthwave {
        synthwave::tracks(b, p);
        return;
    }
    if g == Genre::NuDisco {
        nudisco::tracks(b, p);
        return;
    }
    if g == Genre::Psytrance {
        psytrance::tracks(b, p, sd.ghost);
        return;
    }
    bass(b, g, &sd, p);
    pad(b, g, &sd);
    chords(b, g, &sd);
    arp(b, g, &sd);
    leads(b, p, &sd);
}

/// ジャンルのドラムキット (docs/sound_design.md「ドラムキット」)
pub(super) fn kit_of(g: Genre) -> DrumKit {
    match g {
        Genre::House => DrumKit::House,
        Genre::Trance => DrumKit::Trance,
        Genre::Edm => DrumKit::Bigroom,
        Genre::Eurobeat => DrumKit::Euro,
        Genre::Chiptune => DrumKit::Chip,
        Genre::Techno => DrumKit::Techno,
        Genre::DeepHouse => DrumKit::Deep,
        Genre::Dubstep => DrumKit::Dub,
        Genre::Synthwave => DrumKit::Retro,
        Genre::NuDisco => DrumKit::Disco,
        Genre::Psytrance => DrumKit::Psy,
    }
}

/// テクノのキック (とランブル) の音程: キットのキックの終点 50 Hz から主音の音名へ最短で (±6 半音)
fn techno_tune(p: &Plan) -> f32 {
    ((p.root as f32 - 31.35 + 6.0).rem_euclid(12.0) - 6.0).round()
}

/// キック (kick と kick_sc で同じ音にする)。big room は曲のキーの主音に合わせて音程を付ける
fn kick_inst(g: Genre, p: &Plan, rng: &mut Rng) -> Instrument {
    let chip = family(g) == Family::Chip;
    let tune = match g {
        Genre::House => *rng.pick(&[-1.0, -1.0, 0.0, 1.0]),
        Genre::Trance => *rng.pick(&[0.0, -1.0, -2.0]),
        // キットのキックの終点 50 Hz (≒ MIDI 31.35) から、主音の音名へ最短で (±6 半音)
        Genre::Edm => ((p.root as f32 - 31.35 + 6.0).rem_euclid(12.0) - 6.0).round(),
        Genre::Eurobeat => *rng.pick(&[0.0, 1.0, 2.0]),
        Genre::Chiptune => 0.0,
        // テクノも主音に合わせる (ランブルが同じ高さで鳴る)
        Genre::Techno => techno_tune(p),
        // ディープハウスは少し低め (丸く深い)
        Genre::DeepHouse => *rng.pick(&[-2.0, -1.0, -1.0, 0.0]),
        // ダブステップ: キットのキックの終点 46 Hz (≒ MIDI 29.9) から主音へ (サブベースと同じ高さで鳴る)
        Genre::Dubstep => ((p.root as f32 - 29.9 + 6.0).rem_euclid(12.0) - 6.0).round(),
        Genre::Synthwave => *rng.pick(&[-1.0, 0.0, 0.0, 1.0]),
        Genre::NuDisco => *rng.pick(&[-1.0, 0.0, 0.0, 1.0]),
        // サイケデリックトランス: キックとベースを同じキーに (キットのキックの終点 52 Hz ≒ MIDI 32.0 から主音へ最短で)
        Genre::Psytrance => ((p.root as f32 - 32.0 + 6.0).rem_euclid(12.0) - 6.0).round(),
    };
    drum(DrumKind::Kick, |d| {
        d.kit = kit_of(g);
        d.tone = if chip { 0.15 } else { 0.5 };
        d.decay = if chip { 0.6 } else { 1.0 };
        d.tune = tune;
        d.var = drum_vars(p)[0];
    })
}

/// ドラムの部品の変種 (docs/sound_design.md「ドラムの部品の変種」): [kick, clap, snare, hat, ohat] を部品ごとの乱数の系列で
/// 独立に選ぶ (旋律・和声・他の音色の系列は変えない)。相性の悪い組 (`DRUM_VAR_CLASH`) は後ろの部品を次の変種へずらす
pub(super) fn drum_vars(p: &Plan) -> [u8; 5] {
    let mut v = [
        "drum-kick",
        "drum-clap",
        "drum-snare",
        "drum-hat",
        "drum-ohat",
    ]
    .map(|k| Rng::new(p.seed, k).below(DRUM_VARS as usize) as u8);
    for &(g, (a, va), (b, vb)) in DRUM_VAR_CLASH {
        if g == p.genre && v[a] == va && v[b] == vb {
            v[b] = (vb + 1) % DRUM_VARS;
        }
    }
    v
}

/// (部品の番号, 変種)
pub(super) type DrumPick = (usize, u8);

/// 相性の悪い変種の組 (ジャンル, (部品, 変種), (部品, 変種))。部品は `drum_vars` の並び (0 kick・1 clap・2 snare・3 hat・4 ohat)。
/// 全通りの検査 `drum_var_combos` で見つかったもの: タイト / 短いキックと高いスネア・短いハットは頭が重なってピークが標準の
/// 組より +1 dB を超える (big room・トランス・チップチューン)
pub(super) const DRUM_VAR_CLASH: &[(Genre, DrumPick, DrumPick)] = &[
    (Genre::Edm, (0, 2), (2, 2)),
    (Genre::Trance, (0, 2), (3, 2)),
    (Genre::Chiptune, (0, 1), (3, 2)),
];

fn drums(b: &mut Builder, g: Genre, p: &Plan, rng: &mut Rng) -> Instrument {
    let chip = family(g) == Family::Chip;
    let house = matches!(g, Genre::House | Genre::DeepHouse);
    let techno = g == Genre::Techno;
    let dub = g == Genre::Dubstep;
    let retro = g == Genre::Synthwave;
    let kit = kit_of(g);
    let noise = if chip {
        NoiseKind::Lfsr
    } else {
        NoiseKind::White
    };
    let none = (Follow::None, 0);
    let kick = kick_inst(g, p, rng);
    let [_, cv, sv, hv, ov] = drum_vars(p);
    // キック: サイドチェインの検出元。低域を少し持ち上げ、箱鳴り (350 Hz) を削る。中央・ドライ
    let mut kick_fx = vec![fx!(Eq {
        low: 2.0,
        low_freq: 80.0,
        mid: -3.0,
        mid_freq: 350.0,
        hp: 30.0
    })];
    if chip {
        // チップチューンのキックは DPCM のサンプル風: 7 bit・16 kHz (補間なしのサンプルホールド) で鳴らす。
        // 三角波のチャンネルはベースが使うので、キックは別のチャンネル (DMC) の音にする (docs/sound_design.md「チップチューン」)
        kick_fx.push(fx!(Crush {
            bits: 7.0,
            downsample: 3.0,
            mix: 1.0
        }));
    }
    b.track(
        "kick",
        kick.clone(),
        // ダブステップのキックは 1 小節に 1〜2 発なので大きめ (ウォブルとサブの持続音の上で頭を立てる)
        match g {
            _ if chip => 0.45,
            Genre::Dubstep => 0.6,
            _ => 0.5,
        },
        0.0,
        kick_fx,
        none,
    );
    // クラップ: 胴鳴りを切ってルームリバーブ
    let room = |mix: f32| {
        fx!(Reverb {
            size: 0.45,
            damp: 0.6,
            mix: mix,
            predelay: 12.0,
            lowcut: 300.0,
            // 8 kHz から開いた (高域の戻し)
            highcut: 12000.0
        })
    };
    if dub {
        // ダブステップの 3 拍目 (clap のトラック): 太いスネア。高域を少し丸め、ルームを深めに
        b.track(
            "clap",
            drum(DrumKind::Snare, |d| (d.kit, d.tone, d.var) = (kit, 0.5, cv)),
            0.34,
            0.0,
            vec![
                fx!(Eq {
                    hp: 150.0,
                    // -3 → -1.5 (高域の戻し)
                    high: -1.5,
                    high_freq: 7000.0
                }),
                room(0.28),
            ],
            none,
        );
    } else if retro {
        // シンセウェーブの 2・4 拍 (clap のトラック): ゲートリバーブのスネア (キット retro のスネアがノイズの尾を
        // 保って GATE_SEC で切る)。小さいルームで尾をなじませる
        b.track(
            "clap",
            drum(DrumKind::Snare, |d| {
                (d.kit, d.tone, d.var) = (kit, 0.55, cv)
            }),
            0.3,
            0.0,
            vec![
                fx!(Eq {
                    hp: 150.0,
                    mid2: -3.0,
                    mid2_freq: 5000.0
                }),
                room(0.18),
            ],
            none,
        );
    } else {
        b.track(
            "clap",
            drum(DrumKind::Clap, |d| (d.kit, d.var) = (kit, cv)),
            0.32,
            0.0,
            vec![fx!(Eq { hp: 200.0 }), room(0.2)],
            none,
        );
    }
    // スネア: HPF (ビルドで開く) → ルームリバーブ (ビルドで深くする)
    b.track(
        "snare",
        drum(DrumKind::Snare, |d| {
            d.tone = 0.6;
            d.noise = noise;
            d.kit = kit;
            d.var = sv;
        }),
        if chip { 0.3 } else { 0.26 },
        0.0,
        if chip {
            vec![super::filter(FilterMode::Hp, 150.0)]
        } else {
            vec![super::filter(FilterMode::Hp, 200.0), room(0.15)]
        },
        none,
    );
    // ハット: 低域を切り、刺さる帯域を少し抑え、ノートごとに左右へ交互に振る
    b.track(
        "hat",
        drum(DrumKind::Hat, |d| {
            // チップのハットは時々 LFSR の短周期モード (金属的)
            d.noise = if chip && rng.chance(0.4) {
                NoiseKind::Metal
            } else {
                noise
            };
            // ハウスは少し暗く (90 年代のハウスのハットは高域を削った温かい音。docs/sound_design.md「ハウス」)
            // テクノも暗め (909 のハットの 3〜4 kHz の共鳴を削る。docs/sound_design.md「テクノ」)
            // ダブステップも暗め (4 kHz 以上を出しすぎない)
            // (高域の戻しで 10 kHz のシェルフのカットを外した。テクノは外さない。tone・ローパスはハットの重心の型
            // (`house_sound` 10.5 kHz 以下・`techno_sound` 9 kHz 以下) のためそのまま)
            d.tone = if house || techno || dub { 0.45 } else { 0.7 };
            d.attack = 0.001;
            d.kit = kit;
            d.var = hv;
        }),
        if house { 0.26 } else { 0.16 },
        0.15,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: if techno { -2.0 } else { 0.0 },
                high_freq: 10000.0,
                lp: if techno {
                    9000.0
                } else if house || dub {
                    11000.0
                } else {
                    0.0
                },
                mid2: if techno { -3.0 } else { 0.0 },
                mid2_freq: if techno { 3500.0 } else { 2500.0 }
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.25
            }),
        ],
        none,
    );
    b.track(
        "ohat",
        // ユーロビートは 16 分 1 つ分で切れる短いオープン (C C O - の休みを聞かせる。-20 dB まで約 110 ms)
        drum(DrumKind::OpenHat, |d| {
            // (148 BPM で決めた長さ。速いテンポでも 16 分 1 つに収まるよう縮める)
            d.decay = if family(g) == Family::Euro {
                0.25 * (148.0 / p.bpm as f32).min(1.0)
            } else if techno {
                0.45
            } else {
                0.5
            };
            d.noise = noise;
            d.kit = kit;
            d.var = ov;
        }),
        // ディープハウスの裏のオープンハットは弱く (ベロシティ 70 相当。docs/new_genres.md 4.4)
        match g {
            _ if family(g) == Family::Euro => 0.2,
            Genre::DeepHouse | Genre::Dubstep => 0.12,
            _ => 0.17,
        },
        -0.2,
        vec![fx!(Eq {
            hp: 400.0,
            lp: if techno { 13000.0 } else { 0.0 },
            mid2: if techno { -3.0 } else { 0.0 },
            mid2_freq: if techno { 3500.0 } else { 2500.0 }
        })],
        none,
    );
    // パーカッション: ノートごとにランダムなパン + 短いディレイで隙間を埋める
    b.track(
        "perc",
        perc_inst(g, rng),
        0.16,
        0.0,
        vec![
            fx!(Eq { hp: 150.0 }),
            fx!(Notepan { depth: 0.6 }),
            fx!(Delay {
                time: 0.75,
                feedback: 0.25,
                mix: 0.15,
                lowcut: 300.0
            }),
        ],
        none,
    );
    // シェイカー (ハウス): 柔らかい立ち上がり (粒が擦れる) と少し長い減衰、ハットより低い帯域。キックで軽く揺らす (docs 1.7)
    b.track(
        "shaker",
        drum(DrumKind::Hat, |d| {
            (d.tone, d.decay, d.attack) = (0.35, 1.4, 0.004);
            d.kit = kit;
        }),
        SHAKER_VOL,
        -0.35,
        vec![
            fx!(Eq {
                hp: 600.0,
                lp: 9000.0
            }),
            sidechain(3.0, 3.0, 1.0, 100.0),
        ],
        none,
    );
    b.track(
        "crash",
        drum(DrumKind::Crash, |d| {
            d.noise = noise;
            d.kit = kit;
        }),
        0.18,
        -0.15,
        vec![fx!(Eq { hp: 300.0 }), fx!(Width { amount: 1.4 })],
        none,
    );
    // ライザー: フェイザーの掃引 (ビルドで freq をオートメーション) → ディレイ → 大きいリバーブ
    b.track(
        "riser",
        drum(DrumKind::Riser, |_| {}),
        0.16,
        0.0,
        vec![
            fx!(Eq { hp: 300.0 }),
            fx!(Phaser {
                freq: 600.0,
                depth: 0.5,
                feedback: 0.6,
                sync: 2.0,
                mix: 0.5
            }),
            fx!(Delay {
                time: 0.5,
                feedback: 0.3,
                mix: 0.2,
                lowcut: 400.0
            }),
            fx!(Reverb {
                size: 0.9,
                mix: 0.3,
                predelay: 20.0,
                lowcut: 300.0
            }),
        ],
        none,
    );
    // ダウンリフター: リバーブの代わりにディレイで尾を引かせる (リバーブの本数を抑える)
    b.track(
        "fall",
        drum(DrumKind::Fall, |_| {}),
        0.14,
        0.0,
        vec![
            fx!(Eq { hp: 200.0 }),
            fx!(Delay {
                time: 1.0,
                feedback: 0.45,
                mix: 0.35,
                lowcut: 300.0
            }),
            fx!(Width { amount: 1.5 }),
        ],
        none,
    );
    kick
}

/// リバースシンバルの膨らみのカーブ (DrumParams::swell)
pub(super) const REV_SWELL: f32 = 3.0;

/// 変わり目の FX のトラック (配置は transition.rs)。リバーブは使わない (1 曲のリバーブの本数を増やさない):
/// 逆再生はそれ自体が膨らむ形なので幅だけ、インパクト・リフターはディレイで尾を引かせる。
/// チップチューンは LFSR ノイズのスイープだけ
fn fx_tracks(b: &mut Builder, g: Genre, bpm: f64) {
    let none = (Follow::None, 0);
    let kit = kit_of(g);
    if family(g) == Family::Chip {
        for (name, kind) in [
            ("chip_sweep", DrumKind::Riser),
            ("chip_fall", DrumKind::Fall),
        ] {
            b.track(
                name,
                drum(kind, |d| d.noise = NoiseKind::Lfsr),
                0.12,
                0.0,
                vec![
                    fx!(Eq { hp: 300.0 }),
                    fx!(Crush {
                        bits: 6.0,
                        mix: 0.4
                    }),
                ],
                none,
            );
        }
        return;
    }
    let tail = |time: f32, mix: f32| {
        fx!(Delay {
            time: time,
            feedback: 0.35,
            mix: mix,
            lowcut: 300.0
        })
    };
    // リバースシンバル: クラッシュを逆再生。長さは 2 拍〜4 小節 (transition.rs の rev_lens) なので、どの長さでも同じ形に
    // なるよう膨らみのカーブ (swell: 位置 x で x^3 倍、減衰は音長ぶん伸ばす) で後半に立ち上げる。前半はほぼ聞こえず (30% で -34 dB)、
    // 中盤からなめらかに大きくなる (以前の 1.5 は頭で急に立ち上がり、半分で -12 dB と前半から聞こえていた)
    b.track(
        "rev_crash",
        drum(DrumKind::Crash, |d| {
            (d.kit, d.reverse, d.decay, d.swell) = (kit, true, 3.0, REV_SWELL)
        }),
        0.2,
        0.1,
        vec![
            fx!(Eq {
                hp: 300.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            fx!(Width { amount: 1.5 }),
        ],
        none,
    );
    // リバースキック: 減衰を長くしたキックを逆再生 (サブの膨らみが吸い込むように立ち上がる)
    b.track(
        "rev_kick",
        drum(DrumKind::Kick, |d| {
            (d.kit, d.reverse, d.decay) = (kit, true, 2.5)
        }),
        0.3,
        0.0,
        vec![fx!(Eq {
            hp: 40.0,
            mid: -3.0,
            mid_freq: 350.0
        })],
        none,
    );
    b.track(
        "rev_clap",
        drum(DrumKind::Clap, |d| {
            (d.kit, d.reverse, d.decay) = (kit, true, 4.0)
        }),
        0.22,
        0.0,
        vec![fx!(Eq { hp: 300.0 }), fx!(Width { amount: 1.3 })],
        none,
    );
    b.track(
        "uplift",
        drum(DrumKind::Uplifter, |_| {}),
        0.1,
        0.0,
        vec![fx!(Eq { hp: 250.0 }), fx!(Width { amount: 1.4 })],
        none,
    );
    // インパクト: 低域のヒットに 1 拍のディレイで尾を付ける
    b.track(
        "impact",
        drum(DrumKind::Impact, |_| {}),
        0.3,
        0.0,
        vec![
            fx!(Eq {
                hp: 25.0,
                lp: 8000.0
            }),
            tail(1.0, 0.2),
        ],
        none,
    );
    // サブドロップ: キックとぶつかる帯域なのでキックで軽くダッキング
    b.track(
        "subdrop",
        drum(DrumKind::SubDrop, |_| {}),
        0.3,
        0.0,
        vec![
            fx!(Eq {
                hp: 25.0,
                lp: 200.0
            }),
            duck("kick", 0.5, 0.5),
        ],
        none,
    );
    b.track(
        "downlift",
        drum(DrumKind::Downlifter, |_| {}),
        0.1,
        0.0,
        vec![
            fx!(Eq { hp: 200.0 }),
            tail(1.0, 0.3),
            fx!(Width { amount: 1.5 }),
        ],
        none,
    );
    if family(g) == Family::Euro {
        // オーケストラヒット: 和音を 2 オクターブ半に重ねて 1 発 (follow: chord)。古い 8 bit サンプラーの粗さを crush で
        // 足し (8 bit・2 サンプルのホールド = 24 kHz 相当を半分混ぜる)、その後のローパスで 4 kHz より上の量化ノイズを抑える。
        // 共通の音色なので他のジャンルでも同じチェーンで使える
        b.track(
            "orch",
            synth(Some(Preset::OrchHit), |_| {}),
            // 旧 euro_orch_hit (0.1) と 1 発の RMS を揃える (低域が増え、減衰が速くなった分)
            0.14,
            0.0,
            vec![
                fx!(Crush {
                    bits: 8.0,
                    downsample: 2.0,
                    mix: 0.5
                }),
                fx!(Eq {
                    hp: 70.0,
                    mid2: 2.0,
                    mid2_freq: 1500.0,
                    lp: 5000.0
                }),
                sidechain(3.0, 4.0, 2.0, 100.0),
                tail(0.75, 0.15),
            ],
            (Follow::Chord, 0),
        );
    } else if matches!(g, Genre::Edm | Genre::Trance) {
        // EDM・トランス: 展開の直前の合いの手 (transition::orch_fills) だけ。90 年代のレイヴ / トランスのスタブ (ORCH5 の
        // サンプルそのもの) として同じ音源と crush を使う。中域の持ち上げ (mid2) は無し。1 発の RMS はユーロビートと同じくらい
        b.track(
            "orch",
            synth(Some(Preset::OrchHit), |_| {}),
            0.14,
            0.0,
            vec![
                fx!(Crush {
                    bits: 8.0,
                    downsample: 2.0,
                    mix: 0.5
                }),
                fx!(Eq {
                    hp: 70.0,
                    lp: 5000.0
                }),
                sidechain(3.0, 4.0, 2.0, 100.0),
                tail(0.75, 0.15),
            ],
            (Follow::Chord, 0),
        );
    } else if g == Genre::NuDisco {
        // ニューディスコ: ストリングスのヒット (ディスコの定番のスタブ)。パッドと同じストリングスマシンを立ち上がり 5 ms・
        // 減衰 0.15 秒・サステイン 0 の短いスタッカートにし、1 オクターブ下の根音の濁りはハイパスで抜く。1 発の RMS は
        // ユーロビートのオケヒと揃える (0.12 では 6 dB 小さく、合いの手の小節の帯域がほぼ増えなかった)
        b.track(
            "orch",
            synth(Some(Preset::DiscoStrings), |s| {
                (s.attack, s.decay, s.sustain, s.release) = (0.005, 0.15, 0.0, 0.12);
            }),
            0.22,
            0.0,
            vec![
                fx!(Eq {
                    hp: 200.0,
                    mid2: -2.0,
                    mid2_freq: 3500.0
                }),
                sidechain(3.0, 4.0, 2.0, 100.0),
                tail(0.75, 0.15),
            ],
            (Follow::Chord, 0),
        );
    } else if g == Genre::Psytrance {
        // サイケデリックトランス: 合いの手はズワップ (音程が一気に落ちる効果音) を和音の高さで鳴らす
        b.track(
            "orch",
            synth(Some(Preset::PsyZap), |_| {}),
            0.12,
            0.0,
            vec![
                fx!(Eq {
                    hp: 300.0,
                    high: -2.0,
                    high_freq: 6000.0
                }),
                sidechain(3.0, 4.0, 2.0, 100.0),
                tail(0.75, 0.15),
            ],
            (Follow::Chord, 0),
        );
    }
    // ウインドチャイム: 上昇 (小節頭に向けて鳴らす) と下降 (小節頭から)。棒の数・音域・高さ・余韻をジャンルで変える
    // 高さは以前 (house -2 / trance 0 / EDM 2 / techno -5 / deep house -4 / euro 3) から 4 半音下げた (一番高い棒が 4〜6 kHz に収まり、
    // 耳に痛い 6 kHz 以上に基音が出ない)。余韻 (decay) は 120 BPM での値で、テンポに反比例させる (粒の終わりから -40 dB まで約 1 小節)
    let (grains, range, tune, decay, jitter) = match g {
        Genre::House => (10, 19.0, -6.0, 1.0, 0.3),
        Genre::Trance => (14, 24.0, -4.0, 1.1, 0.25),
        Genre::Edm => (12, 26.0, -2.0, 0.9, 0.35),
        Genre::Techno => (8, 14.0, -9.0, 1.0, 0.35),
        Genre::DeepHouse => (9, 16.0, -8.0, 1.1, 0.3),
        Genre::Dubstep => (10, 18.0, -6.0, 1.0, 0.3),
        Genre::Synthwave => (12, 20.0, -5.0, 1.0, 0.3),
        Genre::NuDisco => (11, 18.0, -4.0, 1.0, 0.3),
        Genre::Psytrance => (12, 22.0, -5.0, 1.0, 0.35),
        Genre::Eurobeat | Genre::Chiptune => (16, 22.0, -1.0, 0.9, 0.2),
    };
    // 譜面に書く値なので 2 桁に丸める
    let decay = (decay * (12_000.0 / bpm) as f32).round() / 100.0;
    for (name, dir) in [("chime_up", ChimeDir::Up), ("chime_down", ChimeDir::Down)] {
        b.track(
            name,
            // tone 0.3: 上のモード (2.756 / 5.404 倍。4 kHz 以上に出る) を既定の 6 割に (ベル系の高音が耳に痛くないように)
            drum(DrumKind::WindChime, |d| {
                (d.grains, d.range, d.tune, d.decay, d.jitter, d.dir, d.tone) =
                    (grains, range, tune, decay, jitter, dir, 0.3)
            }),
            if family(g) == Family::Euro {
                0.15
            } else {
                0.22
            },
            0.0,
            // 高域を抑え (6 kHz のローパスと 5 kHz を中心に 3〜8 kHz を -6 dB)、ディレイの代わりに長めのリバーブで粒をなじませる。
            // リバーブは eq の後なので高域は既に削れている。damp 0.5 で尾を少し暗くする
            vec![
                fx!(Eq {
                    hp: 1200.0,
                    lp: 6000.0,
                    mid2: -6.0,
                    mid2_freq: 5000.0,
                    mid2_q: 0.7
                }),
                fx!(Reverb {
                    size: 0.8,
                    damp: 0.5,
                    mix: 0.4,
                    predelay: 20.0,
                    lowcut: 1500.0
                }),
                fx!(Width { amount: 1.5 }),
            ],
            none,
        );
    }
}

/// パーカッション (ジャンルごとの候補からシードで選ぶ)
fn perc_inst(g: Genre, rng: &mut Rng) -> Instrument {
    let kit = kit_of(g);
    match (g, rng.below(3)) {
        // ハウス: コンガ / リムショット / カウベル
        (Genre::House, 0) => drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay, d.tone) = (kit, 5.0, 0.7, 0.2)
        }),
        (Genre::House, 1) => drum(DrumKind::Rim, |d| d.tone = 0.6),
        (Genre::House, _) => drum(DrumKind::Cowbell, |d| d.decay = 0.8),
        // トランス: ボンゴ / コンガ風のタム
        (Genre::Trance, 0) => drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay) = (kit, 12.0, 0.4)
        }),
        (Genre::Trance, _) => drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay) = (kit, 7.0, 0.5)
        }),
        // EDM: トライバルの低いタム / リム
        (Genre::Edm, 2) => drum(DrumKind::Rim, |d| (d.tune, d.tone) = (-2.0, 0.4)),
        (Genre::Edm, _) => drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay) = (kit, -3.0, 0.5)
        }),
        // テクノ: 8 分のライド / 低いリム / 短い低いタム
        (Genre::Techno, 0) => drum(DrumKind::Ride, |d| {
            (d.kit, d.decay, d.tone) = (kit, 0.7, 0.45)
        }),
        (Genre::Techno, 1) => drum(DrumKind::Rim, |d| (d.tune, d.tone) = (-4.0, 0.3)),
        (Genre::Techno, _) => drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay) = (kit, -5.0, 0.35)
        }),
        // ディープハウス: 柔らかいリム / コンガ / クラベス風の高いリム
        (Genre::DeepHouse, 0) => drum(DrumKind::Rim, |d| (d.tune, d.tone) = (-2.0, 0.35)),
        (Genre::DeepHouse, 1) => drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay, d.tone) = (kit, 3.0, 0.8, 0.2)
        }),
        (Genre::DeepHouse, _) => drum(DrumKind::Rim, |d| {
            (d.tune, d.decay, d.tone) = (5.0, 1.3, 0.15)
        }),
        // ダブステップ: 乾いたリム / 低いタム
        (Genre::Dubstep, 2) => drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay, d.tone) = (kit, 2.0, 0.5, 0.2)
        }),
        (Genre::Dubstep, _) => drum(DrumKind::Rim, |d| (d.tune, d.tone) = (-3.0, 0.3)),
        // シンセウェーブ: タンバリン風 (金属音の多いハットを長めに)
        (Genre::Synthwave, _) => drum(DrumKind::Hat, |d| {
            (d.kit, d.tone, d.decay) = (kit, 0.8, 1.6)
        }),
        // ニューディスコ: コンガ / タンバリン風 (金属音の多いハットを長めに) / カウベル
        (Genre::NuDisco, 0) => drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay, d.tone) = (kit, 2.0, 0.8, 0.2)
        }),
        (Genre::NuDisco, 1) => drum(DrumKind::Hat, |d| {
            (d.kit, d.tone, d.decay) = (kit, 0.75, 1.8)
        }),
        (Genre::NuDisco, _) => drum(DrumKind::Cowbell, |d| (d.tune, d.decay) = (-2.0, 0.7)),
        // サイケデリックトランス: トライバルのタム (中くらい) / 高いリム / 短い低いタム
        (Genre::Psytrance, 0) => drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay, d.tone) = (kit, 5.0, 0.5, 0.25)
        }),
        (Genre::Psytrance, 1) => drum(DrumKind::Rim, |d| (d.tune, d.tone) = (3.0, 0.4)),
        (Genre::Psytrance, _) => drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay) = (kit, -3.0, 0.35)
        }),
        // ユーロビート: タンバリン風の金属的なハット / カウベル
        (Genre::Eurobeat, 0) => drum(DrumKind::Cowbell, |d| (d.tune, d.decay) = (2.0, 0.6)),
        _ => drum(DrumKind::Hat, |d| {
            (d.kit, d.tone, d.decay) = (kit, 0.95, 0.7)
        }),
    }
}

/// チップチューン: 2A03 風 (パルス 2 本 + 三角波 + ノイズ)。リバーブとサイドチェインは使わず、
/// ビットクラッシュ・短いエコー・ビブラート・パン (Pulse1 左 / Pulse2 右) で作る (docs 5.7)
fn chip(b: &mut Builder, p: &Plan, sd: &Sound) {
    let lo = p.lead_oct;
    // PWM の変種 (別の乱数系列で引くので、他の選択は変わらない): リードは LFO の PWM、アルペジオは発音ごとの
    // デューティ掃引、Pulse2 はノートごとの段階的なデューティ切り替え。半分前後の曲で使う
    let mut pr = Rng::new(p.seed, "chip-pwm");
    let lead = *pr.pick(&[Preset::ChipLead, Preset::ChipPwmLead]);
    let arp = *pr.pick(&[Preset::ChipPulse12, Preset::ChipPwmSweep]);
    let p2 = if pr.chance(0.4) {
        Preset::ChipDutyCycle
    } else {
        Preset::ChipSquare
    };
    b.track(
        "tri",
        synth(Some(Preset::ChipTri), |s| {
            s.voices = 1;
            adsr(s, 0.002, 0.1, 0.9, 0.02);
        }),
        0.39,
        0.0,
        vec![fx!(Eq { hp: 35.0 })],
        (Follow::Root, -1),
    );
    let echo = fx!(Delay {
        time: sd.delay.min(0.75),
        feedback: 0.25,
        mix: 0.18,
        pingpong: false,
        // 実機のエコーは別のチャンネルで小さく鳴らし直すだけ (こもらない)
        damp: 0.0
    });
    b.track(
        "lead",
        synth(Some(lead), |s| {
            s.voices = 2;
            adsr(s, 0.001, 0.12, 0.75, 0.04);
            vibrato(s, 6.0, 0.18, if sd.scoop { 0.25 } else { 0.35 });
            if sd.scoop {
                // 発音の瞬間に下からしゃくり上げる
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.04,
                    sustain: 0.0,
                    release: 0.02,
                };
                route(s, ModSrc::Env2, ModDst::Pitch, -1.0);
            }
        }),
        0.18,
        -0.2,
        vec![
            fx!(Crush {
                bits: sd.bits,
                mix: 0.35
            }),
            echo,
        ],
        (Follow::None, lo),
    );
    b.track(
        "pulse2",
        synth(Some(p2), |s| {
            s.voices = 2;
            adsr(s, 0.001, 0.12, 0.6, 0.04);
            vibrato(s, 6.0, 0.25, 0.2);
        }),
        0.08,
        0.3,
        vec![fx!(Crush {
            bits: sd.bits,
            mix: 0.35
        })],
        (Follow::None, lo),
    );
    b.track(
        "arp",
        synth(Some(arp), |s| {
            s.voices = 4;
            adsr(s, 0.001, 0.08, 0.5, 0.03);
        }),
        0.07,
        0.0,
        vec![
            fx!(Crush {
                bits: sd.bits - 1.0,
                downsample: 2.0,
                mix: 0.5
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.4
            }),
        ],
        (Follow::Chord, 0),
    );
}

fn bass(b: &mut Builder, g: Genre, sd: &Sound, p: &Plan) {
    // 低域の整理: 35 Hz 以下を切り、300 Hz の濁りを削る。サブを分けるときはミッドの基音 (110 Hz 以下) を切る
    let hp_mid = if sd.sub { 110.0 } else { 0.0 };
    let tidy = |hp: f32| {
        fx!(Eq {
            hp: hp.max(hp_mid),
            mid: -3.0,
            mid_freq: 300.0
        })
    };
    // サイドチェイン: リリースはテンポに合わせる。キックと同じ拍に音があるパターンは 1 拍の 0.35 倍
    // (時定数。次のキックまでに 95% 戻る) で深く、裏拍のパターンはキックと重ならないので浅く短く。
    // サブを分けたときのミッドは浅め (倍音はキックの帯域とあまり重ならない)
    // (リリースは SOUND_BPM での値で書き、compose.rs でテンポに合わせて伸縮する)
    let beat_ms = 60_000.0 / super::SOUND_BPM as f32;
    let on_kick = bass_on_kick(p.kit.bass);
    let sc = |gr: f32| {
        let gr = if sd.sub { gr * 0.5 } else { gr };
        if on_kick {
            sidechain(gr + 2.0, 8.0, 1.0, (0.35 * beat_ms).round())
        } else {
            sidechain(gr * 0.6, 8.0, 1.0, (0.25 * beat_ms).round())
        }
    };
    let (inst, vol, fx) = match sd.bass {
        Bass::SawPluck => (
            synth(None, |s| {
                (s.osc, s.voices, s.sub) = (Wave::Saw, 1, 0.5);
                adsr(s, 0.003, 0.15, 0.5, 0.05);
                let f = &mut s.filter;
                (f.mode, f.reso, f.env, f.decay) = (FilterMode::Lp, 0.3, 2.5, 0.12);
                f.cutoff = if g == Genre::Trance { 420.0 } else { 380.0 };
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.8);
            }),
            0.28,
            vec![
                fx!(Drive {
                    amount: 2.0,
                    mix: 0.3
                }),
                tidy(35.0),
                sc(10.0),
            ],
        ),
        Bass::Acid => (
            synth(Some(Preset::Acid), |s| {
                adsr(s, 0.002, 0.25, 0.5, 0.05);
                s.sub = 0.4;
                // トランスのアシッドはやや明るく、レゾナンスを抑えて長めに鳴らす (ローリングの代わり)
                if g == Genre::Trance {
                    (s.filter.cutoff, s.filter.reso, s.decay) = (420.0, 0.75, 0.3);
                } else {
                    s.filter.cutoff = 320.0;
                }
            }),
            0.25,
            vec![
                fx!(Drive {
                    amount: 3.0,
                    mix: 0.5
                }),
                tidy(40.0),
                sc(9.0),
                fx!(Delay {
                    time: 0.75,
                    feedback: 0.3,
                    mix: 0.12,
                    lowcut: 500.0
                }),
            ],
        ),
        Bass::Fm => (
            // 裏打ちの 8 分を短く切る (ゲート 50 % 前後。D 0.25・S 0.6 では 8 分の裏が次の表まで伸びて刻みがぼやけた)。
            // 持続が下がる分は音量で戻す
            synth(Some(Preset::FmBass), |s| {
                adsr(s, 0.001, 0.12, 0.4, 0.03);
            }),
            0.34,
            vec![tidy(35.0), sc(9.0)],
        ),
        Bass::Reese => (
            synth(Some(Preset::Reese), |s| {
                adsr(s, 0.005, 0.2, 1.0, 0.08);
                s.filter.cutoff = 800.0;
                s.filter.env = 1.0;
                s.filter.decay = 0.2;
            }),
            0.25,
            vec![
                fx!(Drive {
                    amount: 3.0,
                    mix: 0.5
                }),
                fx!(Eq {
                    hp: 35.0,
                    lp: 5000.0
                }),
                fx!(Phaser {
                    sync: 8.0,
                    depth: 1.0,
                    mix: 0.3
                }),
                sc(12.0),
            ],
        ),
        Bass::SawDrive => (
            synth(None, |s| {
                (s.osc, s.voices, s.sub) = (Wave::Saw, 1, 0.5);
                adsr(s, 0.003, 0.15, 0.5, 0.05);
                let f = &mut s.filter;
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 600.0, 0.3, 2.5, 0.12);
            }),
            0.26,
            vec![
                fx!(Drive {
                    amount: 3.0,
                    mix: 0.5
                }),
                tidy(35.0),
                sc(12.0),
            ],
        ),
        // M1 オルガンベース: 5 度 + 1 オクターブ上 (+19 半音) の矩形波を薄く足してドローバー風の倍音にし、ローパスを
        // 低めに、発音の頭に短いノイズのクリック (オルガンのキークリック)。減衰は短めで歯切れ良く
        Bass::HouseOrgan => (
            synth(Some(Preset::HouseOrganBass), |s| {
                adsr(s, 0.002, 0.2, 0.45, 0.05);
                (s.osc2_level, s.osc2_pitch) = (0.14, 19.0);
                (s.noise, s.noise_decay) = (0.12, 0.006);
                s.filter.cutoff = 900.0;
            }),
            0.3,
            vec![tidy(35.0), sc(9.0)],
        ),
        Bass::HouseFm => (
            synth(Some(Preset::HouseFmBass), |s| {
                adsr(s, 0.001, 0.22, 0.3, 0.04);
            }),
            0.3,
            vec![tidy(35.0), sc(9.0)],
        ),
        Bass::TranceRolling => (
            synth(Some(Preset::TranceRollingBass), |s| {
                adsr(s, 0.002, 0.14, 0.4, 0.03);
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.8);
            }),
            0.27,
            vec![
                fx!(Drive {
                    amount: 1.5,
                    mix: 0.25
                }),
                tidy(35.0),
                sc(10.0),
            ],
        ),
        // サイの短いプラック: キックの間で切れる短い音なのでドライブは浅く。音量はトランスのローリングに揃える
        Bass::PsyRoll => (
            synth(Some(Preset::PsyBass), |_| {}),
            0.27 * PSY_ROLL_GAIN,
            vec![
                fx!(Drive {
                    amount: 1.5,
                    mix: 0.2
                }),
                tidy(35.0),
                sc(8.0),
            ],
        ),
        Bass::Growl => (
            synth(Some(Preset::BigroomGrowl), |s| {
                adsr(s, 0.003, 0.2, 0.9, 0.06);
            }),
            0.19,
            vec![
                fx!(Drive {
                    amount: 4.0,
                    mix: 0.6
                }),
                fx!(Eq {
                    hp: hp_mid.max(35.0),
                    lp: 6000.0,
                    mid: -3.0,
                    mid_freq: 300.0
                }),
                sc(12.0),
            ],
        ),
        Bass::Octave => (
            synth(Some(Preset::EuroBass), |s| {
                adsr(s, 0.001, 0.1, 0.35, 0.03);
            }),
            0.28,
            // ユーロビートのサイドチェインは浅め (docs 4.7)。裏打ちはキックと重ならないので他と同じ浅い設定
            vec![
                tidy(40.0),
                if on_kick {
                    sidechain(6.0, 4.0, 1.0, (0.3 * beat_ms).round())
                } else {
                    sc(10.0)
                },
            ],
        ),
    };
    // 長い音のパターン (持続音・付点 4 分) は低域のエネルギーが多いので 2 dB 下げる
    let vol = if super::rhythm::legato(p.kit.bass) {
        vol * 0.8
    } else {
        vol
    };
    b.track("bass", inst, vol, 0.0, fx, (Follow::Root, -2));
    if sd.sub {
        // サブベース: サイン波で最低域だけを持ち、キックのノート頭で深く下げて 1 拍かけて戻す (うねり)。
        // 倍音が無いので drive や EQ のブーストは掛けない
        b.track(
            "sub",
            synth(Some(Preset::SubBass), |s| {
                adsr(s, 0.005, 0.2, 1.0, 0.08);
                s.voices = 1;
            }),
            0.24,
            0.0,
            vec![
                fx!(Eq {
                    hp: 30.0,
                    lp: 200.0
                }),
                duck("kick", 0.85, 0.8),
            ],
            (Follow::Root, -2),
        );
    }
}

/// パッド: EQ で低域を整理 → 揺れ物 → サイドチェイン → ホール → ステレオ幅。
/// 音色は曲ごとに選ぶ (warm / strings / choir / sweep / dark / PWM / 素の pad)。サイドチェインはキックの
/// ノート頭で決まった形に下げる duck (持続音を拍に合わせてうねらせる)。深さはジャンルで変える。
/// ブレイクと最後のドロップには高域のパッド (pad2: air / glass / choir / strings) を重ねる。
/// オートメーション: filter.cutoff (セクションごと)、fx.reverb.mix (ブレイクで深く)、fx.width.amount
fn pad(b: &mut Builder, g: Genre, sd: &Sound) {
    let src = if sd.ghost { "kick_sc" } else { "kick" };
    // ポンピングの深さ: EDM が最も深く、ユーロビートは浅い (docs/sound_design.md)
    let depth = match g {
        Genre::Edm => 0.7,
        Genre::Trance => 0.6,
        Genre::House => 0.45,
        _ => 0.3,
    };
    b.track(
        "pad",
        synth(Some(sd.pad), |s| {
            if sd.pad == Preset::Pad {
                adsr(s, 0.5, 1.0, 0.8, 1.0);
                s.filter.cutoff = 3000.0;
            }
            s.voices = 6;
        }),
        0.14,
        0.0,
        vec![
            fx!(Eq {
                hp: 180.0,
                low: -3.0,
                low_freq: 250.0
            }),
            sd.motion.fx(0.8),
            fx!(Reverb {
                size: sd.hall,
                mix: 0.28,
                predelay: 30.0,
                lowcut: 200.0,
                highcut: 7000.0
            }),
            // ダッキングはリバーブの後に掛けて、残響ごとポンピングさせる (前に掛けると残響で埋まって効かない)
            duck(src, depth, 0.9),
            fx!(Width { amount: 1.3 }),
        ],
        (Follow::ChordNear, 0),
    );
    if let Some(p2) = sd.pad2 {
        // 高域のパッド: 低域をしっかり切って 1 オクターブ上で鳴らす。リバーブの本数を増やさないよう、
        // 長いリリースとコーラス・幅で広げる
        b.track(
            "pad2",
            synth(Some(p2), |s| s.voices = 6),
            0.08,
            0.1,
            vec![
                fx!(Eq {
                    hp: 400.0,
                    high: -2.0,
                    high_freq: 9000.0
                }),
                fx!(Chorus {
                    sync: 8.0,
                    mix: 0.3,
                    phase: 0.5
                }),
                duck(src, depth * 0.7, 0.9),
                fx!(Width { amount: 1.6 }),
            ],
            (Follow::ChordNear, 1),
        );
    }
}

fn chords(b: &mut Builder, g: Genre, sd: &Sound) {
    let hp = |f: f32| fx!(Eq { hp: f });
    let echo = |mix: f32| {
        fx!(Delay {
            time: 0.75,
            feedback: 0.3,
            mix: mix,
            lowcut: 400.0
        })
    };
    let (inst, vol, fx) = match sd.chords {
        // ハウスのスタブ: 揺れ物 (フランジャー等) を薄く、キックで揺らす、付点 8 分のディレイ
        Chords::Stab => (
            synth(Some(Preset::HouseStab), |s| {
                adsr(s, 0.002, 0.22, 0.1, 0.12);
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.6);
            }),
            0.12,
            vec![
                hp(200.0),
                sd.motion.fx(0.7),
                sidechain(if g == Genre::Edm { 8.0 } else { 5.0 }, 4.0, 2.0, 150.0),
                echo(0.15),
            ],
        ),
        Chords::Organ => (
            synth(Some(Preset::HouseOrgan), |s| {
                adsr(s, 0.002, 0.3, 0.7, 0.08);
                s.voices = 8;
            }),
            0.08,
            vec![
                fx!(Eq {
                    hp: 200.0,
                    mid2: -2.0,
                    mid2_freq: 500.0
                }),
                // ロータリー風の揺れ (左右逆相のトレモロ = オートパン)
                fx!(Tremolo {
                    depth: 0.25,
                    sync: 0.5,
                    phase: 0.5
                }),
                sidechain(5.0, 4.0, 2.0, 150.0),
                echo(0.12),
            ],
        ),
        Chords::Epiano => (
            synth(Some(Preset::HousePiano), |s| {
                adsr(s, 0.001, 0.8, 0.15, 0.25);
            }),
            0.14,
            vec![
                hp(180.0),
                fx!(Tremolo {
                    depth: 0.3,
                    sync: 1.0,
                    phase: 0.5
                }),
                sidechain(5.0, 4.0, 2.0, 150.0),
                echo(0.15),
            ],
        ),
        // トランスのゲート: 短く刻むので空間系は入れず、幅で広げる
        Chords::GateSaw => (
            synth(Some(Preset::TranceGate), |s| {
                // ゲートの閉じ (リリース) は 12 ms で、休むマスを無音近くまで落とす
                adsr(s, 0.003, 0.1, 0.8, 0.012);
                // JP-8000 の Super Saw: 7 本、内側のボイスを中央に寄せる (docs/sound_design.md「トランス」)
                (s.unison, s.detune, s.detune_shape) = (7, 0.2, 1.45);
                s.filter.cutoff = 6000.0;
            }),
            // 明るくした分、主役 (リード) との差を保つよう 1 dB 下げる (balance_report)
            0.09,
            vec![
                hp(250.0),
                // 揺れ物の残り (フランジャーの帰還) で休むマスを埋めないよう薄く
                sd.motion.fx(0.3),
                sidechain(6.0, 4.0, 2.0, 150.0),
                fx!(Width { amount: 1.5 }),
            ],
        ),
        Chords::GatePad => (
            synth(Some(Preset::Pad), |s| {
                adsr(s, 0.005, 0.12, 0.6, 0.012);
                s.voices = 8;
                s.filter.cutoff = 3000.0;
            }),
            0.13,
            vec![
                hp(250.0),
                // 揺れ物の残り (フランジャーの帰還) で休むマスを埋めないよう薄く
                sd.motion.fx(0.3),
                sidechain(6.0, 4.0, 2.0, 150.0),
                fx!(Width { amount: 1.5 }),
            ],
        ),
        // EDM の pluck コード: 深いサイドチェイン (ポンピング) + ディレイ
        Chords::Pluck => (
            synth(Some(Preset::Pluck), |s| {
                adsr(s, 0.001, 0.25, 0.0, 0.15);
                (s.unison, s.detune) = (4, 0.12);
                s.filter.cutoff = 900.0;
                s.filter.env = 3.0;
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.8);
            }),
            0.13,
            vec![
                hp(200.0),
                sidechain(9.0, 6.0, 1.0, 180.0),
                echo(0.2),
                fx!(Width { amount: 1.3 }),
            ],
        ),
        // big room の広いプラックコード: 深いサイドチェイン + ディレイ
        Chords::BigroomPluck => (
            synth(Some(Preset::BigroomPluck), |s| {
                adsr(s, 0.001, 0.35, 0.0, 0.2);
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.8);
            }),
            0.11,
            vec![
                hp(220.0),
                sidechain(9.0, 6.0, 1.0, 180.0),
                echo(0.2),
                fx!(Width { amount: 1.4 }),
            ],
        ),
        // ユーロビートのブラス (JD-800 風): フィルタエンベロープで立ち上がり、明るさを足す
        Chords::Brass => (
            // ヒットの頭を立てる: 立ち上がり 12 → 6 ms、フィルタが開くまで 40 → 20 ms (16 分 = 97 ms の刻みで遅れないよう)
            synth(Some(Preset::EuroBrass), |s| {
                adsr(s, 0.006, 0.25, 0.5, 0.1);
                s.filter.attack = 0.02;
            }),
            0.1,
            vec![
                fx!(Eq {
                    hp: 200.0,
                    mid2: 2.0,
                    mid2_freq: 1500.0
                }),
                sd.motion.fx(0.5),
                sidechain(3.0, 4.0, 2.0, 100.0),
            ],
        ),
    };
    // ハウスのスタブ・ユーロのブラスは和音の塊を平行に動かすのが型 (リフのヒット)。それ以外 (オルガン・エレピ・
    // ゲート・プラック) は近い転回形でつなぐ (docs/harmony.md 13 章)
    let follow = match sd.chords {
        Chords::Stab | Chords::Brass => Follow::Chord,
        _ => Follow::ChordNear,
    };
    b.track("chords", inst, vol, -0.15, fx, (follow, 0));
}

/// アルペジオ: ノートごとに左右へ振り、ピンポンディレイで広げる。filter.cutoff をセクションで開く
fn arp(b: &mut Builder, g: Genre, sd: &Sound) {
    let (inst, vol, hp) = match sd.arp {
        Arp::Pluck => (
            // トランスのプラック: 余韻を少し残す (-20 dB まで 70 ms → 約 150 ms。アンプ・フィルタの減衰は教材の 200〜400 /
            // 150〜300 ms の短い側。16 分で濁らないよう)
            synth(Some(Preset::TrancePluck), |s| {
                adsr(s, 0.001, 0.25, 0.0, 0.12);
                s.voices = 4;
                s.filter.cutoff = 1500.0;
                s.filter.decay = 0.15;
            }),
            // 余韻が伸びた分 1 dB 下げる
            0.105,
            250.0,
        ),
        Arp::EdmPluck => (
            synth(Some(Preset::Pluck), |s| {
                adsr(s, 0.001, 0.15, 0.0, 0.1);
                (s.unison, s.detune, s.voices) = (2, 0.06, 4);
                s.filter.cutoff = 1800.0;
                s.filter.env = 2.5;
                s.filter.decay = 0.12;
            }),
            0.12,
            250.0,
        ),
        Arp::Bell => (
            synth(Some(Preset::FmBell), |s| {
                s.filter.cutoff = BELL_LP;
                adsr(s, 0.001, 0.35, 0.0, 0.2);
                s.voices = 4;
                s.fm_index = 1.0;
            }),
            0.14,
            300.0,
        ),
        Arp::Ks => (
            synth(Some(Preset::KsPluck), |s| {
                adsr(s, 0.001, 0.6, 1.0, 0.2);
                s.ks_damp = 0.3;
                s.voices = 4;
                (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 6000.0);
            }),
            0.19,
            200.0,
        ),
        Arp::Tri => (
            synth(None, |s| {
                (s.osc, s.voices) = (Wave::Triangle, 4);
                adsr(s, 0.001, 0.3, 0.0, 0.3);
                (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 6000.0);
            }),
            0.16,
            200.0,
        ),
        // うなる FM のシーケンス (サイから): 4 声。音量はトランスのプラックに揃える
        Arp::PsyFm => (
            synth(Some(Preset::PsyFm), |s| s.voices = 4),
            0.105 * PSY_FM_ARP_GAIN,
            250.0,
        ),
    };
    // ベルはシンセのフィルタをセクションのオートメーション (〜7 kHz) が開けてしまうので、チェーンの EQ でも
    // 4 kHz のローパスを掛ける (3 kHz から戻した。高域の戻し) (docs/sound_design.md「ベル系の高音」)。他の音色は掛けない (0 = 無効)
    let lp = if sd.arp == Arp::Bell { 4000.0 } else { 0.0 };
    b.track(
        "arp",
        inst,
        vol,
        0.0,
        vec![
            fx!(Eq { hp: hp, lp: lp }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.35
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            fx!(Delay {
                time: if sd.delay == 0.75 { 0.75 } else { 0.5 },
                feedback: 0.4,
                mix: 0.22,
                lowcut: 400.0
            }),
        ],
        (Follow::Chord, if family(g) == Family::Euro { 1 } else { 0 }),
    );
}

/// リード: EQ → (歪み) → 揺れ物 → サイドチェイン → ピンポンディレイ → リバーブ。
/// レイヤー (lead2)・鍵盤 (keys)・歌メロ代わり (vox) も
fn leads(b: &mut Builder, p: &Plan, sd: &Sound) {
    let g = p.genre;
    let lo = p.lead_oct;
    let delay = fx!(Delay {
        time: sd.delay,
        feedback: 0.35,
        mix: 0.2,
        lowcut: 400.0
    });
    let hall = |mix: f32, predelay: f32| {
        fx!(Reverb {
            size: sd.hall,
            mix: mix,
            predelay: predelay,
            lowcut: 250.0,
            highcut: LEAD_HALL_HIGHCUT
        })
    };
    let presence = |hp: f32| {
        fx!(Eq {
            hp: hp,
            mid2: 2.0,
            mid2_freq: 3000.0
        })
    };
    let (inst, vol, fx) = match sd.lead {
        Lead::Supersaw => (
            synth(Some(Preset::Supersaw), |s| {
                adsr(s, 0.005, 0.4, 0.75, 0.3);
                s.voices = 4;
                s.filter.cutoff = 4500.0;
                // JP-8000 のデチューンの配分 (内側のボイスを中央に寄せる。docs/sound_design.md「トランス」)
                s.detune_shape = 1.45;
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.5);
            }),
            0.2,
            vec![
                presence(200.0),
                sd.motion.fx(0.5),
                sidechain(3.0, 3.0, 5.0, 150.0),
                delay,
                hall(0.2, 20.0),
            ],
        ),
        Lead::Trance => (
            synth(Some(Preset::TranceLead), |s| {
                adsr(s, 0.008, 0.5, 0.75, 0.35);
                s.detune_shape = 1.45;
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.5);
            }),
            0.19,
            vec![
                presence(200.0),
                sd.motion.fx(0.5),
                sidechain(3.0, 3.0, 5.0, 150.0),
                delay,
                hall(0.22, 25.0),
            ],
        ),
        Lead::Bigroom => (
            // 頭 (ピッチのダイブ) を立て、持続を下げてドロップの短い刻みの粒を出す (持続の低下は音量で戻す)
            synth(Some(Preset::BigroomLead), |s| {
                adsr(s, 0.002, 0.25, 0.6, 0.15);
            }),
            0.18,
            vec![
                fx!(Drive {
                    amount: 2.0,
                    mix: 0.35
                }),
                presence(250.0),
                sidechain(5.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.16, 15.0),
            ],
        ),
        Lead::Euro => (
            synth(Some(Preset::EuroLead), |s| {
                adsr(s, 0.004, 0.3, 0.8, 0.2);
                punch(s);
            }),
            0.19 * PUNCH_GAIN * CUT_GAIN,
            vec![
                presence(220.0),
                sd.motion.fx(0.4),
                sidechain(3.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.14, 10.0),
            ],
        ),
        // 16 分の粒を立てる: drive で倍音を足し、リバーブは控えめ (ディレイで広げる)
        Lead::Hyper => (
            synth(Some(Preset::EuroHyperSaw), |s| {
                adsr(s, 0.001, 0.15, 0.6, 0.05);
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.5);
                punch(s);
            }),
            0.15 * PUNCH_GAIN,
            vec![
                fx!(Drive {
                    amount: 2.5,
                    mix: 0.45
                }),
                presence(250.0),
                sd.motion.fx(0.35),
                sidechain(3.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.12, 10.0),
            ],
        ),
        // 胴 (150 Hz から上) を残して歪みは浅く、中央の芯はそのまま (広がりはユニゾンの両脇とディレイで)
        Lead::Thick => (
            synth(Some(Preset::EuroThickLead), |s| {
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.5);
                punch(s);
            }),
            0.17 * PUNCH_GAIN,
            vec![
                fx!(Drive {
                    amount: 2.0,
                    mix: 0.3
                }),
                presence(150.0),
                sd.motion.fx(0.35),
                sidechain(3.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.12, 10.0),
            ],
        ),
        Lead::SawSquare => (
            synth(Some(Preset::Supersaw), |s| {
                adsr(s, 0.005, 0.35, 0.7, 0.25);
                s.voices = 4;
                (s.unison, s.detune) = (9, 0.25);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.3, 12.0);
                s.filter.cutoff = 5000.0;
                if family(g) == Family::Euro {
                    punch(s);
                }
            }),
            if family(g) == Family::Euro {
                0.18 * PUNCH_GAIN * CUT_GAIN
            } else {
                0.18
            },
            vec![
                fx!(Drive {
                    amount: 1.5,
                    mix: 0.3
                }),
                presence(220.0),
                sd.motion.fx(0.5),
                sidechain(if g == Genre::Edm { 5.0 } else { 3.0 }, 4.0, 5.0, 150.0),
                delay,
                hall(0.16, 15.0),
            ],
        ),
        Lead::Chip => (
            synth(Some(Preset::ChipLead), |s| {
                adsr(s, 0.002, 0.2, 0.7, 0.12);
                (s.voices, s.unison, s.detune) = (2, 2, 0.05);
                // PWM (lfo2) + ディレイビブラート (lfo1)
                s.lfo2 = LfoParams {
                    sync: 2.0,
                    wave: LfoWave::Triangle,
                    ..Default::default()
                };
                route(s, ModSrc::Lfo2, ModDst::Pw, 0.15);
                (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 7000.0);
            }),
            0.19,
            vec![
                presence(250.0),
                fx!(Crush {
                    bits: 10.0,
                    mix: 0.2
                }),
                sidechain(4.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.18, 20.0),
            ],
        ),
        Lead::FmBrass => (
            synth(None, |s| {
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 1.0, 1.2);
                (s.unison, s.detune, s.voices) = (3, 0.08, 4);
                // ドロップの刻みで遅れないよう立ち上がりを速く (20 → 5 ms、明るさの山 40 → 10 ms)
                adsr(s, 0.005, 0.3, 0.75, 0.2);
                s.env2 = EnvParams {
                    attack: 0.01,
                    decay: 0.3,
                    sustain: 0.3,
                    release: 0.2,
                };
                route(s, ModSrc::Env2, ModDst::Fm, 2.0);
                route(s, ModSrc::Velocity, ModDst::Fm, 0.8);
                vibrato(s, 5.5, 0.3, 0.12);
                (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 6000.0);
            }),
            0.2,
            vec![
                presence(200.0),
                sd.motion.fx(0.5),
                sidechain(4.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.18, 20.0),
            ],
        ),
        // ハウスの鍵盤リード: 150 Hz 以下を切り、付点 8 分ディレイ + 小さめのホール (docs 1.7)
        Lead::Epiano => (
            synth(Some(Preset::HousePiano), |s| {
                adsr(s, 0.001, 1.0, 0.15, 0.35);
                s.voices = 6;
            }),
            0.25,
            vec![
                fx!(Eq {
                    hp: 150.0,
                    mid2: -2.0,
                    mid2_freq: 600.0,
                    high: 2.0
                }),
                fx!(Tremolo {
                    depth: 0.2,
                    sync: 2.0,
                    phase: 0.5
                }),
                sidechain(3.0, 3.0, 5.0, 150.0),
                delay,
                hall(0.2, 0.0),
            ],
        ),
        Lead::Organ => (
            synth(Some(Preset::HouseOrgan), |s| {
                adsr(s, 0.005, 0.2, 0.8, 0.1);
                s.voices = 6;
            }),
            // 鍵盤のリードの中で最も小さかった (balance_report: ピアノのコードと同じ大きさのドロップがあった)
            0.18,
            vec![
                fx!(Eq {
                    hp: 150.0,
                    mid2: -2.0,
                    mid2_freq: 500.0
                }),
                fx!(Chorus {
                    rate: 5.5,
                    depth: 1.0,
                    mix: 0.3
                }),
                sidechain(3.0, 3.0, 5.0, 150.0),
                delay,
                hall(0.18, 0.0),
            ],
        ),
        Lead::Bell => (
            synth(Some(Preset::FmBell), |s| {
                s.filter.cutoff = BELL_LP;
                adsr(s, 0.001, 1.2, 0.0, 0.8);
                s.voices = 6;
            }),
            0.23,
            vec![
                fx!(Eq { hp: 300.0 }),
                sidechain(3.0, 3.0, 5.0, 150.0),
                delay,
                hall(0.25, 30.0),
            ],
        ),
    };
    // 暗めのジャンル (トランス・ユーロビート) の saw 系の主役はフィルタを開く (高域の戻し)
    let mut inst = inst;
    if let Instrument::Synth(s) = &mut inst
        && matches!(g, Genre::Trance | Genre::Eurobeat)
        && sd.lead != Lead::Bell
    {
        s.filter.cutoff = (s.filter.cutoff * LEAD_OPEN).round();
    }
    b.track("lead", inst, vol, 0.0, fx, (Follow::None, lo));
    // オクターブ上のレイヤー: リードと被らないよう少し右に置き、短いディレイだけ。音色はジャンルごとに別
    // (ハウス: ベル、トランス: プラック、EDM: 細いパルス、ユーロビート: 明るい saw リード)
    let (l2, l2_vol) = match g {
        Genre::House => (
            synth(Some(Preset::FmBell), |s| {
                s.filter.cutoff = BELL_LP;
                adsr(s, 0.001, 0.8, 0.0, 0.4);
                (s.voices, s.fm_index) = (4, 1.2);
            }),
            0.09,
        ),
        Genre::Trance => (
            synth(Some(Preset::TrancePluck), |s| {
                adsr(s, 0.001, 0.25, 0.0, 0.15);
                s.voices = 4;
                s.filter.cutoff = 2000.0;
            }),
            0.18,
        ),
        Genre::Eurobeat => (
            synth(Some(Preset::EuroLead), |s| {
                adsr(s, 0.004, 0.25, 0.7, 0.15);
                s.voices = 3;
            }),
            0.09,
        ),
        _ => (
            synth(None, |s| {
                (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.3, 4);
                adsr(s, 0.005, 0.2, 0.5, 0.2);
                (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 5000.0);
                vibrato(s, 5.5, 0.25, 0.1);
            }),
            0.07,
        ),
    };
    b.track(
        "lead2",
        l2,
        l2_vol,
        0.25,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            fx!(Delay {
                time: 0.5,
                feedback: 0.3,
                mix: 0.2,
                lowcut: 500.0
            }),
        ],
        (Follow::None, lo),
    );
    // 鍵盤 (ブレイクの主題・ヴァースの予告・落ちサビ): ブレイクで空間を広げるので大きめのホール。
    // 音色はジャンルごとに別 (トランス: FM エレピ、EDM: ベル、ユーロビート: 明るい FM ピアノ。ハウスはリードが鍵盤)
    let (keys, keys_vol) = match g {
        Genre::Edm => (
            synth(Some(Preset::FmBell), |s| {
                s.filter.cutoff = BELL_LP;
                adsr(s, 0.001, 1.0, 0.1, 0.6);
                (s.voices, s.fm_index) = (6, 1.0);
            }),
            0.3,
        ),
        Genre::Eurobeat => (
            synth(Some(Preset::EuroPiano), |s| {
                adsr(s, 0.001, 1.2, 0.2, 0.4);
                s.voices = 6;
            }),
            0.28,
        ),
        _ => (
            synth(Some(Preset::FmEpiano), |s| {
                adsr(s, 0.002, 1.0, 0.2, 0.5);
                s.voices = 6;
            }),
            0.3,
        ),
    };
    b.track(
        "keys",
        keys,
        keys_vol,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            fx!(Chorus {
                sync: 4.0,
                mix: 0.25,
                phase: 0.5
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.35,
                mix: 0.22,
                lowcut: 400.0
            }),
            hall(0.3, 25.0),
        ],
        (Follow::None, lo),
    );
    // ユーロビートの歌メロ代わり (ダンス系はビルド・ブリッジのロングトーン): プレート風の短いリバーブ。
    // 音色はジャンルごとに別 (ユーロビート: 矩形波 + ディレイビブラート 5.5 Hz ±20 セント (docs 4.7)、
    // ハウス: クワイア (声のアー)、トランス: ストリングス、EDM: FM のガラス)。ダンス系は控えめな音量
    let (vox, vox_vol) = match g {
        Genre::House => (
            synth(Some(Preset::ChoirPad), |s| {
                adsr(s, 0.06, 0.5, 0.9, 0.3);
                s.voices = 4;
            }),
            0.15,
        ),
        Genre::Trance => (
            synth(Some(Preset::StringPad), |s| {
                adsr(s, 0.08, 0.5, 0.9, 0.3);
                s.voices = 4;
            }),
            0.2,
        ),
        Genre::Edm => (
            synth(Some(Preset::GlassPad), |s| {
                adsr(s, 0.04, 0.8, 0.7, 0.4);
                s.voices = 4;
            }),
            0.14,
        ),
        _ => (
            synth(None, |s| {
                (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.4, 2);
                adsr(s, 0.01, 0.2, 0.8, 0.15);
                (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 3500.0);
                vibrato(s, 5.5, 0.2, 0.2);
                // ユーロビートは 16 分の連打と下支えの和音を弾くので、リリースを詰めて声を足す (docs/melody.md 6.15)
                if family(g) == Family::Euro {
                    (s.release, s.voices) = (0.05, 4);
                }
            }),
            if family(g) == Family::Euro {
                0.17
            } else {
                0.12
            },
        ),
    };
    b.track(
        "vox",
        vox,
        vox_vol,
        0.0,
        vec![
            presence(250.0),
            fx!(Chorus {
                mix: 0.25,
                phase: 0.5
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.18,
                lowcut: 400.0
            }),
            fx!(Reverb {
                size: 0.6,
                damp: 0.15,
                mix: 0.15,
                predelay: 5.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, lo),
    );
}

/// マスター: 超低域を切り、中低域の濁りを少し削る → 緩いグルーコンプ → (帯域制限 → リミッタ はレンダラが常に)。
/// マスターの EQ はカットだけ (ブーストしない。docs/sound_design.md「高域の戻し」)。明るさはトラック側のカットを緩めて出す。
/// コンプは 2:1・アタック 10 ms で、ピークを 2〜3 dB 均す程度に留める (ポンピングや歪みを出さない)
pub(super) fn master_fx() -> Vec<FxSpec> {
    vec![
        fx!(Eq {
            hp: 25.0,
            mid: -1.0,
            mid_freq: 300.0
        }),
        // ステレオ幅 (セクションで動かす。`stereo`)
        fx!(Width { amount: 1.0 }),
        fx!(Comp {
            threshold: -10.0,
            ratio: 2.0,
            attack: 10.0,
            release: 200.0
        }),
    ]
}

// ---------------------------------------------------------------------------
// 楽器系の音源 (鍵盤・ストリングス・ギター) の割り当て (docs/sound_design.md「楽器系の音源」)
// ---------------------------------------------------------------------------

/// 楽器系の音源をジャンルの特徴に合わせて足す / 差し替える。編曲 (セクションごとの配置) の後に呼ぶ。
/// 選択は別の乱数系列 ("instruments") なので、他の音色・メロディ・配置は変わらない。既存のパートの配置を
/// セクションの種類で写す (`copy_notes`) か、既存のトラックの音源を差し替える (`swap`) だけで、配置の規則は増やさない
pub(super) fn instruments(b: &mut Builder, p: &Plan) {
    use super::Part::*;
    let g = p.genre;
    let mut rng = Rng::new(p.seed, "instruments");
    // 判断ごとに必ず 1 回引く (ジャンルの中で判断の順が変わっても他の判断の乱数がずれない)
    let mut roll = |x: f64| rng.chance(x);
    let hp = |f: f32| fx!(Eq { hp: f });
    let echo = |mix: f32| {
        fx!(Delay {
            time: 0.75,
            feedback: 0.3,
            mix: mix,
            lowcut: 400.0
        })
    };
    // ギターのキャビネット風: 歪みの前でローカット、歪みの後でローカット・ハイカット + 中域のピーク
    let amp = |drive: f32, lp: f32| {
        vec![
            fx!(Eq { hp: 90.0 }),
            fx!(Drive { amount: drive }),
            fx!(Eq {
                hp: 110.0,
                lp: lp,
                mid: 4.0,
                mid_freq: 1600.0,
                mid_q: 0.9,
                mid2: -3.0,
                mid2_freq: 400.0
            }),
        ]
    };
    let preset = |b: &Builder, track: &str| match b.tracks.iter().find(|t| t.name == track) {
        Some(t) => match &t.inst {
            Instrument::Synth(s) => s.preset,
            _ => None,
        },
        None => None,
    };
    match g {
        Genre::House => {
            // ピアノハウスのコードスタブ: スタブ / M1 ピアノのコードをグランドピアノ風に
            if roll(0.45)
                && matches!(
                    preset(b, "chords"),
                    Some(Preset::HouseStab | Preset::HousePiano)
                )
            {
                let inst = synth(Some(Preset::GrandPiano), |s| {
                    adsr(s, 0.001, 2.5, 0.0, 0.18);
                    s.filter.cutoff = 1400.0;
                });
                swap(
                    b,
                    "chords",
                    inst,
                    0.15,
                    vec![
                        fx!(Eq {
                            hp: 180.0,
                            mid2: 2.0,
                            mid2_freq: 2500.0
                        }),
                        sidechain(5.0, 4.0, 2.0, 150.0),
                        echo(0.15),
                    ],
                );
            }
            // ヴァースのコードはエレピ (Rhodes) で: 左右に揺れるトレモロ + 薄いフェイザー
            if roll(0.45) {
                b.track(
                    "ep",
                    synth(Some(Preset::Rhodes), |s| adsr(s, 0.002, 2.0, 0.12, 0.3)),
                    0.16,
                    -0.1,
                    vec![
                        fx!(Eq {
                            hp: 150.0,
                            mid2: -2.0,
                            mid2_freq: 500.0
                        }),
                        fx!(Tremolo {
                            depth: 0.35,
                            sync: 1.0,
                            phase: 0.5
                        }),
                        fx!(Phaser {
                            sync: 8.0,
                            mix: 0.25
                        }),
                        sidechain(5.0, 4.0, 2.0, 150.0),
                        echo(0.15),
                    ],
                    (Follow::ChordNear, 0),
                );
                copy_notes(b, p, "chords", "ep", &[Verse], None, true);
            }
            // ドロップにストリングスのスタブ (コードと同じリズム、1 オクターブ上)
            if roll(0.3) {
                b.track(
                    "str",
                    synth(Some(Preset::StringStac), |s| adsr(s, 0.004, 0.16, 0.0, 0.1)),
                    0.35,
                    0.2,
                    vec![
                        hp(300.0),
                        fx!(Chorus {
                            sync: 4.0,
                            mix: 0.3,
                            phase: 0.5
                        }),
                        sidechain(5.0, 4.0, 2.0, 150.0),
                        fx!(Width { amount: 1.3 }),
                    ],
                    (Follow::ChordNear, 1),
                );
                copy_notes(b, p, "chords", "str", &[Drop], None, false);
            }
        }
        Genre::Trance => {
            // ブレイクで主題を弾く鍵盤を柔らかいピアノに
            if roll(0.45) {
                let inst = synth(Some(Preset::SoftPiano), |s| adsr(s, 0.001, 4.5, 0.0, 0.5));
                swap_inst(b, "keys", inst, 0.3);
            }
            // ロングトーン (vox) をビブラートの深いストリングスのレガートに
            if roll(0.5) {
                let inst = synth(Some(Preset::StringLegato), |s| {
                    adsr(s, 0.1, 0.5, 0.9, 0.35);
                    s.voices = 4;
                });
                swap_inst(b, "vox", inst, 0.2);
            }
            // ヴァースのアルペジオをピチカートで
            if roll(0.35) {
                b.track(
                    "pizz",
                    synth(Some(Preset::StringPizz), |s| s.voices = 4),
                    0.3,
                    0.0,
                    vec![
                        hp(200.0),
                        fx!(Notepan {
                            mode: crate::fx::NotepanMode::Alternate,
                            depth: 0.3
                        }),
                        sidechain(4.0, 4.0, 2.0, 120.0),
                        fx!(Delay {
                            time: 0.5,
                            feedback: 0.3,
                            mix: 0.2,
                            lowcut: 400.0
                        }),
                    ],
                    (Follow::Chord, 0),
                );
                copy_notes(b, p, "arp", "pizz", &[Verse], None, true);
            }
            // ブレイクの緊張: パッドに 1 オクターブ上のストリングスのトレモロを重ねる
            if roll(0.35) {
                b.track(
                    "str",
                    synth(Some(Preset::StringTrem), |s| s.voices = 4),
                    0.13,
                    0.0,
                    vec![
                        hp(350.0),
                        fx!(Chorus {
                            sync: 8.0,
                            mix: 0.3,
                            phase: 0.5
                        }),
                        fx!(Width { amount: 1.5 }),
                    ],
                    (Follow::ChordNear, 1),
                );
                copy_notes(b, p, "pad", "str", &[Break], None, false);
            }
        }
        Genre::Edm => {
            // ブレイクの主題をピアノで (明るめ、減衰は短め。EDM のブレイクの定番なので 7 割)
            if roll(0.7) {
                let inst = synth(Some(Preset::GrandPiano), |s| {
                    adsr(s, 0.001, 3.0, 0.0, 0.45);
                    s.voices = 8;
                });
                // ベルより K 特性で小さいので +1.6 dB (ヴァース・ブレイクで主役とパッドの差を保つ。balance_report)
                swap_inst(b, "keys", inst, 0.36);
            }
            // ドロップのコードに歪んだパワーコード (ルート + 5 度 + オクターブ) のスタブを重ねる
            if roll(0.3) && b.clips.contains_key("pluck") {
                b.notes(
                    "power_pluck",
                    "[1 5 8]:8 .:16 [1 5 8]:8 .:16 [1 5 8]:8 .:8 [1 5 8]:8 .:16 [1 5 8]:8 .:16",
                );
                let mut fx = amp(6.0, 5000.0);
                fx.push(sidechain(8.0, 6.0, 1.0, 180.0));
                b.track(
                    "gtr",
                    synth(Some(Preset::GtrPower), |s| adsr(s, 0.001, 1.0, 1.0, 0.06)),
                    0.05,
                    0.0,
                    fx,
                    (Follow::Chord, -1),
                );
                copy_notes(b, p, "chords", "gtr", &[Drop], Some("power_pluck"), false);
            }
        }
        Genre::Eurobeat => {
            euro_split_riff(b, p);
            // ギターのバッキング: A / B メロはパームミュートの 8 分刻み、サビはブラスと同じリズムのパワーコード
            if roll(0.55) {
                b.notes(
                    "chug",
                    "[1 5]:8 [1 5]@80 [1 5] [1 5]@80 [1 5] [1 5]@80 [1 5] [1 5]@80",
                );
                b.notes(
                    "power_brass",
                    "[1 5 8]:8 . . [1 5 8] . [1 5 8]:16 [1 5 8] [1 5 8]:8 .",
                );
                let mut fx = amp(5.0, 4500.0);
                fx.push(sidechain(3.0, 4.0, 2.0, 100.0));
                b.track(
                    "gtr",
                    synth(Some(Preset::GtrMute), |s| adsr(s, 0.001, 0.18, 0.0, 0.04)),
                    0.09,
                    -0.3,
                    fx.clone(),
                    (Follow::Chord, -1),
                );
                b.track(
                    "gtr2",
                    synth(Some(Preset::GtrPower), |s| {
                        adsr(s, 0.001, 1.0, 1.0, 0.08);
                        s.ks_damp = 0.25;
                    }),
                    0.05,
                    0.3,
                    fx,
                    (Follow::Chord, -1),
                );
                for s in p.secs.iter().filter(|s| matches!(s.part, AMelo | BMelo)) {
                    let n = if s.part == BMelo { s.bars - 1 } else { s.bars };
                    b.put("gtr", "chug", s.at, n);
                }
                copy_notes(b, p, "chords", "gtr2", &[Drop], Some("power_brass"), false);
            }
            // シンセリフのユニゾン: リフのリードを歪んだギターで 1 オクターブ下に重ねる
            if roll(0.4) {
                let lo = b.defaults.get("riff").map_or(0, |d| d.1);
                let mut fx = amp(8.0, 5500.0);
                fx.push(sidechain(3.0, 4.0, 5.0, 150.0));
                fx.push(fx!(Delay {
                    time: 0.75,
                    feedback: 0.3,
                    mix: 0.15,
                    lowcut: 400.0
                }));
                b.track(
                    "gtr_lead",
                    synth(Some(Preset::GtrLead), |_| {}),
                    0.05,
                    -0.15,
                    fx,
                    (Follow::None, lo - 1),
                );
                copy_notes(b, p, "riff", "gtr_lead", &[Riff], None, false);
            }
            // サビの裏のストリングスのスタッカート (8 分、上の声部)
            if roll(0.4) {
                b.notes(
                    "str_stac",
                    "[3 5 8]:8 [3 5 8]@75 [3 5 8]@90 [3 5 8]@75 [3 5 8] [3 5 8]@75 [3 5 8]@90 [3 5 8]@75",
                );
                b.track(
                    "str",
                    synth(Some(Preset::StringStac), |s| {
                        adsr(s, 0.003, 0.12, 0.0, 0.06)
                    }),
                    0.2,
                    0.2,
                    vec![
                        hp(300.0),
                        fx!(Chorus {
                            sync: 4.0,
                            mix: 0.25,
                            phase: 0.5
                        }),
                        sidechain(3.0, 4.0, 2.0, 100.0),
                        fx!(Width { amount: 1.4 }),
                    ],
                    (Follow::ChordNear, 1),
                );
                for s in p.secs.iter().filter(|s| s.part == Drop) {
                    b.put("str", "str_stac", s.at, s.bars);
                }
            }
            // 落ちサビの鍵盤をグランドピアノ風に + B メロの前半に 8 分のピアノの刻み (コードはまだ入らない所)
            if roll(0.4) {
                let piano = |vel_cut: f32| {
                    synth(Some(Preset::GrandPiano), |s| {
                        adsr(s, 0.001, 3.5, 0.0, 0.4);
                        s.filter.cutoff = 1300.0;
                        s.voices = 8;
                        s.mods[1].depth = vel_cut;
                    })
                };
                swap_inst(b, "keys", piano(1.0), 0.28);
                b.notes(
                    "pno_comp",
                    "[1 3 5]:8 [3 5 8]@80 [1 3 5]@90 [3 5 8]@80 [1 3 5] [3 5 8]@80 [1 3 5]@90 [3 5 8]@80",
                );
                b.track(
                    "pno",
                    piano(1.2),
                    0.05,
                    0.1,
                    vec![
                        fx!(Eq {
                            hp: 200.0,
                            mid2: 2.0,
                            mid2_freq: 2500.0
                        }),
                        sidechain(3.0, 4.0, 2.0, 100.0),
                        echo(0.12),
                    ],
                    (Follow::ChordNear, 0),
                );
                for s in p.secs.iter().filter(|s| s.part == BMelo) {
                    b.put("pno", "pno_comp", s.at, s.bars / 2);
                }
            }
        }
        Genre::Chiptune => {}  // チップ音源の統一感を保つ
        Genre::Techno => {}    // 合成の音だけ (楽器系は足さない)
        Genre::DeepHouse => {} // 鍵盤・スタブは deephouse.rs の合成の音色で作る
        Genre::Dubstep => {}   // 鍵盤・パッドは dubstep.rs の合成の音色で作る
        Genre::Synthwave => {} // 鍵盤・ブラスは synthwave.rs の合成の音色で作る
        Genre::NuDisco => {}   // 鍵盤・ギター・ストリングスは nudisco.rs の合成の音色で作る
        Genre::Psytrance => {} // 合成の音だけ (楽器系は足さない)
    }
    lead_alt(b, p);
    lead_layers::apply(b, p);
}

/// `from` の配置 (ノート・オートメーション) のうち、`pick` のセクションの小節で始まるものを `to` に移す。
/// `same_inst` でなければ、音源のプロパティ (duty・mods など) のオートメーションは移さない (音源が違うと当てられない。
/// チェーン `fx.*` は同じなので移す)
fn move_secs(
    b: &mut Builder,
    p: &Plan,
    from: &str,
    to: &str,
    same_inst: bool,
    pick: impl Fn(&super::Sec) -> bool,
) {
    let hit = |bar: u32| {
        p.secs
            .iter()
            .any(|s| pick(s) && s.at <= bar && bar < s.end())
    };
    let mut moved = vec![];
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == from) {
        t.clips.retain(|pl| {
            let ok = same_inst || pl.param.as_ref().is_none_or(|x| x.starts_with("fx."));
            let mv = ok && hit(pl.at.bar);
            if mv {
                moved.push(pl.clone());
            }
            !mv
        });
    }
    for pl in moved {
        b.place(to, pl);
    }
}

/// 主旋律とその替えの音色を音量 1・lead のチェーンで `LEAD_PHRASE` を弾いた RMS (dB、`lead_alt_report`)
fn lead_unit_db(g: Genre, x: Preset) -> Option<f32> {
    use Preset::*;
    Some(match (g, x) {
        (Genre::House, HousePiano) => -8.6,
        (Genre::House, HouseOrgan) => -8.8,
        (Genre::House, FmBell) => -9.8,
        (Genre::House, Rhodes) => -9.5,
        (Genre::DeepHouse, DeepKeys) => -8.8,
        (Genre::DeepHouse, DeepStab) => -9.0,
        (Genre::DeepHouse, FmBell) => -7.3,
        (Genre::DeepHouse, Rhodes) => -8.7,
        (Genre::DeepHouse, Wurli) => -10.7,
        (Genre::Chiptune, ChipLead) => -6.9,
        (Genre::Chiptune, ChipPwmLead) => -7.2,
        (Genre::Chiptune, ChipPulse12) => -9.7,
        (Genre::Chiptune, ChipDutyCycle) => -6.5,
        _ => return None,
    })
}

/// 主旋律の一時的な音色替えが入る曲の割合 (lead がサビ / ドロップ以外でも鳴るジャンル)
const LEAD_ALT_P: f64 = 0.5;

/// 主旋律の一時的な音色替え (docs/sound_design.md「主旋律の一時的な音色替え」): サビ / ドロップ以外のセクション
/// (イントロ・ヴァース・ビルド・ブレイク) で lead が弾く配置を、曲ごとの確率で `lead_alt` (ジャンルに合う別の音色) に
/// 移す。サビ / ドロップとアウトロは元の音色のまま (戻ったときに映える)。切り替えはセクションの頭 (配置ごと移す)。
/// 音色は lead と違うものから選び、音量は `LEAD_PHRASE` の RMS を lead に揃える (`lead_unit_db`)。
/// チェーンは lead と同じ。専用の乱数なので他の判断は変わらない
fn lead_alt(b: &mut Builder, p: &Plan) {
    use crate::score::SectionKind as K;
    let mut rng = Rng::new(p.seed, "lead_alt");
    let pick = |s: &super::Sec| matches!(s.kind(), K::Intro | K::Verse | K::Build | K::Break);
    let Some(lead) = b.tracks.iter().find(|t| t.name == "lead").cloned() else {
        return;
    };
    let cur = match &lead.inst {
        Instrument::Synth(s) => s.preset,
        _ => None,
    };
    let has = lead.clips.iter().any(|pl| {
        pl.param.is_none()
            && p.secs
                .iter()
                .any(|s| pick(s) && s.at <= pl.at.bar && pl.at.bar < s.end())
    });
    let opts: Vec<Instrument> = match p.genre {
        Genre::House => vec![
            synth(Some(Preset::Rhodes), |s| s.voices = 6),
            synth(Some(Preset::HouseOrgan), |s| {
                adsr(s, 0.005, 0.2, 0.8, 0.1);
                s.voices = 6;
            }),
            synth(Some(Preset::FmBell), |s| {
                s.filter.cutoff = BELL_LP;
                adsr(s, 0.001, 1.2, 0.0, 0.8);
                s.voices = 6;
            }),
        ],
        Genre::DeepHouse => vec![
            synth(Some(Preset::Rhodes), |s| s.voices = 6),
            synth(Some(Preset::Wurli), |s| s.voices = 6),
            // ビブラフォン風: ベルの FM を浅く、減衰を長く
            synth(Some(Preset::FmBell), |s| {
                s.filter.cutoff = BELL_LP;
                s.fm_index *= 0.5;
                adsr(s, 0.001, 1.8, 0.0, 1.0);
                s.voices = 6;
            }),
        ],
        // 2A03 の矩形波のデューティ違い (三角波はベースのチャンネル)
        Genre::Chiptune => vec![
            synth(Some(Preset::ChipPulse12), |s| {
                adsr(s, 0.002, 0.2, 0.7, 0.12);
            }),
            synth(Some(Preset::ChipDutyCycle), |_| {}),
        ],
        // ほかは lead がドロップ / サビでしか鳴らない (サビ以外の主旋律は鍵盤・vox・リフで、もう別の音色)
        _ => vec![],
    };
    let opts: Vec<Instrument> = opts
        .into_iter()
        .filter(|i| !matches!(i, Instrument::Synth(s) if s.preset == cur && cur.is_some()))
        .collect();
    // 判断ごとに必ず引く (系列をずらさない)
    let on = rng.chance(LEAD_ALT_P);
    let k = rng.below(opts.len().max(1));
    if !on || !has || opts.is_empty() {
        return;
    }
    let inst = opts[k].clone();
    // 音量: 音量 1 で `LEAD_PHRASE` を弾いた RMS (lead のチェーン込み、lead_alt_report) の差を lead の音量に掛ける
    let unit = |i: &Instrument| match i {
        Instrument::Synth(s) => s.preset.and_then(|x| lead_unit_db(p.genre, x)),
        _ => None,
    };
    let gain = match (unit(&lead.inst), unit(&inst)) {
        (Some(l), Some(a)) => 10f32.powf((l - a) / 20.0),
        _ => 1.0,
    };
    let def = b.defaults.get("lead").copied().unwrap_or((Follow::None, 0));
    b.track("lead_alt", inst, lead.volume * gain, lead.pan, lead.fx, def);
    move_secs(b, p, "lead", "lead_alt", false, pick);
}

/// トラックの音源と音量を差し替える (チェーンはそのまま)
fn swap_inst(b: &mut Builder, track: &str, inst: Instrument, volume: f32) {
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) {
        (t.inst, t.volume) = (inst, volume);
    }
}

/// トラックの音源・音量・チェーンを差し替える
fn swap(b: &mut Builder, track: &str, inst: Instrument, volume: f32, fx: Vec<FxSpec>) {
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) {
        (t.inst, t.volume, t.fx) = (inst, volume, fx);
    }
}

/// ユーロビートのサビの主旋律の音量 (`euro_sabi_report` の LEAD_PHRASE の RMS をリフの厚いリードに揃える)
const EURO_SABI_VOL: f32 = 0.24;

/// ユーロビート: リフ (synth riff・アウトロ) を今の lead の音色のまま別のトラック `riff` に移し、lead (サビの主旋律) は
/// 層にした厚い音色に替える (docs/sound_design.md「ユーロビートのサビの主旋律」)。リフとサビが同じ音色で区間を変えて
/// 鳴っていたので、サビがリフの続きに聞こえた。乱数は使わない (他の音色の選択は変わらない)
fn euro_split_riff(b: &mut Builder, p: &Plan) {
    use super::Part::{Outro, Riff};
    let Some(lead) = b.tracks.iter().find(|t| t.name == "lead").cloned() else {
        return;
    };
    let def = b.defaults.get("lead").copied().unwrap_or((Follow::None, 0));
    // リフの空間は控えめに: ディレイの付点 4 分 (主旋律の曲ごとの選択) は付点 8 分に縮め、ホールの送りは 0.7 倍。16 分の刻みに
    // 長いエコー・残響が重なると隣の音の高さが混ざって倍音の密度が上がり (`euro_sabi_vs_riff` の 40 曲でリフ 1.5〜3.2 kHz、
    // 残響を外すと 1.5〜1.8 kHz)、サビの主旋律より厚く聞こえた
    let mut fx = lead.fx;
    for f in &mut fx {
        match f {
            FxSpec::Delay(d) if d.time == 1.5 => d.time = 0.75,
            FxSpec::Reverb(r) => r.mix = ((r.mix * 0.7 * 100.0).round() / 100.0).max(0.01),
            _ => {}
        }
    }
    b.track("riff", lead.inst, lead.volume, lead.pan, fx, def);
    // リフの区間 (synth riff・アウトロ) の配置を全部移す: ノート (セットアップに掛かるアウフタクト付きの頭も)、
    // オートメーション (ディレイを投げる・ギャップ前の保持)
    move_secs(b, p, "lead", "riff", true, |s| {
        matches!(s.part, Riff | Outro)
    });
    // 層 1 (lead): 中央の芯。厚いリードを狭く寄せ、頭を立てたもの (`lead_layers::euro_thick_core`)
    let core = lead_layers::euro_thick_core();
    swap_inst(b, "lead", core, EURO_SABI_VOL);
    // 層 2 (重ねる層・アタックの層) は lead_layers で曲ごとに選ぶ (今までの左右いっぱいのスーパーソー `lead_wide` も候補の 1 つ)
}

/// `from` のノートの配置のうち `parts` のセクションで始まるもの (セットアップに掛かる pickup を除く) を `to` に写す (`mv` なら `from` から消す)。
/// clip を `clip` に差し替えるときは長さの違いを loop の数で合わせる。follow はそのまま (和音の追従
/// (chord / chord_near) は写し先のトラックの既定に合わせる)、オクターブは 2 つのトラックの既定のオクターブの差だけずらす
fn copy_notes(
    b: &mut Builder,
    p: &Plan,
    from: &str,
    to: &str,
    parts: &[super::Part],
    clip: Option<&str>,
    mv: bool,
) {
    let in_parts = |bar: u32| {
        p.secs
            .iter()
            .any(|s| parts.contains(&s.part) && s.at <= bar && bar < s.end())
    };
    let in_setup = |bar: u32| {
        p.secs
            .iter()
            .any(|s| s.part == super::Part::Setup && s.at <= bar && bar < s.end())
    };
    let oct = |t: &str| b.defaults.get(t).map_or(0, |d| d.1);
    let shift = oct(to) - oct(from);
    let near = |f: Follow| matches!(f, Follow::Chord | Follow::ChordNear);
    let fol = b.defaults.get(to).map(|d| d.0).filter(|&f| near(f));
    let clips = &b.clips;
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == from) else {
        return;
    };
    let mut hit = vec![];
    t.clips.retain(|pl| {
        // セットアップ (打楽器だけの曲頭) に掛かるアウフタクト (pickup) は写さない
        // 下支え (主旋律の下の和音の音) は元のトラックだけに置き、層・ユニゾンには写さない (移すときは一緒に)
        let h = pl.param.is_none()
            && (mv || !super::stats::is_under(&pl.clip))
            && in_parts(pl.at.bar)
            && (clips[&pl.clip].pickup == 0.0 || !in_setup(pl.at.bar - 1));
        if h {
            hit.push(pl.clone());
        }
        !(h && mv)
    });
    for mut pl in hit {
        if let Some(c) = clip {
            let ratio = b.clips[&pl.clip].body_len() / b.clips[c].body_len();
            pl.loops = ((pl.loops as f64 * ratio).round() as u32).max(1);
            pl.clip = c.into();
        }
        pl.octave += shift;
        if let Some(f) = fol
            && near(pl.follow)
        {
            pl.follow = f;
        }
        b.place(to, pl);
    }
}

// ---------------------------------------------------------------------------
// 主役の聞き取りやすさ (docs/sound_design.md「主役の聞き取りやすさ」)
// ---------------------------------------------------------------------------

/// 主旋律 (lead・鍵盤の主題・vox のロングトーン) が鳴るセクションだけ伴奏の音量を下げる (dB)。
/// 主役のいないセクション (イントロ・アウトロのパッドなど) は元の音量のまま
fn accomp_cut(g: Genre, track: &str) -> f32 {
    if family(g) == Family::Chip {
        return 0.0; // 主旋律が伴奏より 10 dB 以上大きい (balance_report)
    }
    match track {
        "pad" => -7.0,
        "pad2" => -4.0,
        "arp" | "pizz" => -3.0,
        // ハウスのコードはピアノ / スタブで、鍵盤のリードと同じ帯域でぶつかるので深めに
        "chords" if matches!(g, Genre::House | Genre::DeepHouse) => -4.0,
        "chords" | "ep" | "str" | "pno" | "gtr" | "gtr2" => -2.0,
        _ => 0.0,
    }
}

/// 伴奏の明瞭度の帯域 (2.5 kHz) の常時のカット (dB)。-3 から戻した (高域の戻し)
const ACCOMP_CLARITY_CUT: f32 = -2.0;

/// 編曲・楽器の割り当ての後に呼ぶ。セクションの半分以上の小節で主旋律のトラックにノートがあれば、伴奏を
/// `accomp_cut` だけ下げた音量をセクションの頭で保持し (`hold`)、主旋律の無いセクションの頭で元に戻す
pub(super) fn balance(b: &mut Builder, p: &Plan) {
    // ビルドのロール (直前の主旋律の断片の反復、stats::is_roll) は主旋律に数えない (ビルドは vox のロングトーンが主役)
    let bars_of = |b: &Builder, track: &str| -> BTreeSet<u32> {
        let mut bars = BTreeSet::new();
        for t in b.tracks.iter().filter(|t| t.name == track) {
            for pl in t
                .clips
                .iter()
                .filter(|c| c.param.is_none() && !super::stats::is_roll(&c.clip))
            {
                let n = (pl.loops as f64 * b.clips[&pl.clip].body_len() / 4.0).ceil() as u32;
                bars.extend(pl.at.bar..pl.at.bar + n.max(1));
            }
        }
        bars
    };
    // ユーロビートのリフ (`riff`) と一時的に替えた主旋律 (`lead_alt`) も lead と同じに扱う (lead から分けたトラック)
    let melody: Vec<BTreeSet<u32>> = [&["lead", "riff", "lead_alt"][..], &["keys"], &["vox"]]
        .iter()
        .map(|ts| ts.iter().flat_map(|t| bars_of(b, t)).collect())
        .collect();
    // 0: 主旋律なし、1: lead / keys、2: vox だけ (ビルドのロングトーン。小さめの音色なのでパッドをさらに下げる)
    let sung: Vec<u8> = p
        .secs
        .iter()
        .map(|s| {
            let on = |m: &BTreeSet<u32>| m.range(s.at..s.end()).count() * 2 >= s.bars as usize;
            match (on(&melody[0]) || on(&melody[1]), on(&melody[2])) {
                (true, _) => 1,
                (false, true) => 2,
                _ => 0,
            }
        })
        .collect();
    let tracks: Vec<(String, f32)> = b
        .tracks
        .iter()
        .filter(|t| accomp_cut(p.genre, &t.name) != 0.0)
        .map(|t| (t.name.clone(), t.volume))
        .collect();
    for (name, base) in tracks {
        // ノートの無いトラックは finish で消えるので、オートメーションだけを残さない
        if bars_of(b, &name).is_empty() {
            continue;
        }
        // 主旋律の明瞭度の帯域 (1〜5 kHz) を伴奏から少し空ける (常時。2.5 kHz を中心に -3 dB、Q 0.7)。
        // 最後に幅 (Side だけを上げる) を足し、下げている間も Side は元の大きさに保つ (中央だけを主役に空ける)
        let widths = {
            let t = b.tracks.iter_mut().find(|t| t.name == name).unwrap();
            t.fx.push(fx!(Eq {
                mid: ACCOMP_CLARITY_CUT,
                mid_freq: 2500.0,
                mid_q: 0.7
            }));
            t.fx.push(fx!(Width { amount: 1.0 }));
            t.fx.iter()
                .filter(|f| matches!(f, FxSpec::Width(_)))
                .count()
        };
        let width_param = format!("fx.width{widths}.amount");
        let round = |x: f32| (x * 1e3).round() / 1e3;
        let cut = accomp_cut(p.genre, &name);
        let (mut vol, mut wide) = (base, 1.0);
        for (s, &on) in p.secs.iter().zip(&sung) {
            let db = match on {
                0 => 0.0,
                2 if name == "pad" => cut - 4.0,
                _ => cut,
            };
            // Side は下げない (幅を 1 倍未満にはしない)
            let (v, w) = (
                if db == 0.0 {
                    base
                } else {
                    round(base * 10f32.powf(db / 20.0)).max(0.001)
                },
                round(10f32.powf(-db / 20.0).max(1.0)),
            );
            if v != vol {
                b.hold(&name, "volume", s.at, v);
                vol = v;
            }
            if w != wide {
                b.hold(&name, &width_param, s.at, w);
                wide = w;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// ステレオの配置 (docs/sound_design.md「ステレオの広がり」)
// ---------------------------------------------------------------------------

/// パンとステレオ幅をジャンルの型で決める。作曲の最後に呼ぶ (別の乱数系列 "stereo" で左右の入れ替えだけ引く)。
/// 中央: キック・ベース・スネア / クラップ・主旋律 (低域はモノラルのまま)。大きく振る: ハット・シェイカー・
/// パーカッション (50〜85%)、掛け合いの上物 (lead2 と keys / ギター 2 本 / ピアノとストリングスを逆の側に
/// 45〜65%)。パッド・コードは幅を広く、変わり目の FX はオートパンで左右に流す。チップチューンはハードパン寄り
/// (L / C / R)。マスターの幅はドロップで広げる
pub(super) fn stereo(b: &mut Builder, p: &Plan) {
    let s = if Rng::new(p.seed, "stereo").chance(0.5) {
        1.0
    } else {
        -1.0
    };
    let chip = family(p.genre) == Family::Chip;
    // 掛け合いの相手がいないギター (EDM のパワーコード) は左右逆相のコーラスで左右に重ねる (ダブリング風。
    // Haas はモノラルで櫛形になるので使わない)
    let lone_gtr = !b.has("gtr2");
    for t in &mut b.tracks {
        let fx = &mut t.fx;
        let mut widen = |w: f32| match fx.iter_mut().find_map(|f| match f {
            FxSpec::Width(x) => Some(x),
            _ => None,
        }) {
            Some(x) => x.amount = x.amount.max(w),
            None => fx.push(fx!(Width { amount: w })),
        };
        let pan = match t.name.as_str() {
            "lead" | "tri" => Some(0.0),
            "pulse2" if chip => Some(0.8 * s),
            "arp" if chip => {
                fx.retain(|f| !matches!(f, FxSpec::Notepan(_)));
                Some(-0.8 * s)
            }
            "hat" => Some(if chip { -0.5 * s } else { 0.55 * s }),
            "ohat" => Some(-0.5 * s),
            "shaker" => Some(-0.7 * s),
            "lead2" => Some(0.6 * s),
            "keys" | "orch" => Some(-0.55 * s),
            "gtr" if lone_gtr => {
                fx.push(fx!(Chorus {
                    mix: 0.5,
                    phase: 0.5
                }));
                Some(0.3 * s)
            }
            "gtr" => Some(-0.65 * s),
            "gtr2" => Some(0.65 * s),
            "gtr_lead" => Some(-0.4 * s),
            "ep" | "pno" => Some(0.45 * s),
            "str" => {
                widen(1.5);
                Some(-0.5 * s)
            }
            "chords" => {
                widen(1.6);
                Some(-0.2 * s)
            }
            "pad" | "pad2" | "vox" => {
                widen(1.7);
                None
            }
            "riser" | "downlift" | "uplift" | "fall" | "rev_crash" | "impact" | "chime_up"
            | "chime_down" => {
                // 2 小節で左右を 1 往復 (拍に同期)
                fx.push(fx!(Autopan {
                    period: 8.0,
                    depth: 0.6
                }));
                None
            }
            _ => None,
        };
        let deep = match t.name.as_str() {
            "perc" => 0.85,
            "arp" => 0.7,
            "pizz" => 0.6,
            _ => 0.0,
        };
        for f in fx.iter_mut() {
            if let FxSpec::Notepan(n) = f {
                n.depth = n.depth.max(deep);
            }
        }
        if let Some(x) = pan {
            t.pan = x;
        }
    }
    // ブレイク・落ちサビ (鍵盤が主題で、左右の相手がいない) は鍵盤を中央に寄せる
    let end = p.secs.last().map_or(0, |x| x.end());
    // ノートの無い keys (finish で消える) にオートメーションを置くと残ってしまう
    let keys = b
        .tracks
        .iter()
        .any(|t| t.name == "keys" && t.clips.iter().any(|c| c.param.is_none()));
    for sec in p
        .secs
        .iter()
        .filter(|x| matches!(x.part, super::Part::Quiet | super::Part::Break))
    {
        if keys {
            b.hold("keys", "pan", sec.at, 0.0);
            if sec.end() < end {
                b.hold("keys", "pan", sec.end(), -0.55 * s);
            }
        }
    }
    // マスターの幅: ドロップで広げ、ヴァース・ビルド・ブレイクは少し狭める (セットアップ・イントロ・アウトロはそのまま)
    for sec in &p.secs {
        use crate::score::SectionKind as K;
        let w = match sec.kind() {
            K::Drop => 1.35,
            K::Verse | K::Build | K::Break => 0.85,
            _ => 1.0,
        };
        let clip = b.env(&format!("hold_{w}"), &format!("0={w} 1={w}"), false);
        b.master.push(crate::score::Placement {
            clip,
            at: crate::score::Pos::bar(sec.at),
            loops: 1,
            transpose: 0,
            octave: 0,
            follow: Follow::None,
            param: Some("fx.width.amount".into()),
        });
    }
}

// ---------------------------------------------------------------------------
// スウィング (docs/sound_design.md「ハウス」「ディープハウス」)
// ---------------------------------------------------------------------------

/// ジャンルのスウィング: 量の候補 (8 分の頭から 2 つ目の 16 分までの長さ、1/128 拍単位。32 がストレート) と、
/// 掛けるトラック。None はストレート
fn swing(g: Genre) -> Option<(&'static [f64], &'static [&'static str])> {
    match g {
        // ハウス: 54.7 / 56.3 / 57.8 %。ハット・シェイカーだけ
        Genre::House => Some((&[35.0, 36.0, 36.0, 37.0], &["hat", "shaker"])),
        // ディープハウス: 強め (59.4 / 60.9 %)。ベース・パーカッション (リム・コンガ)・スタブにも同じグルーヴを掛ける
        Genre::DeepHouse => Some((&[38.0, 39.0], &["hat", "shaker", "perc", "bass", "chords"])),
        // ニューディスコ: 軽め (54.7 / 56.3 %)。16 分のハット・パーカッション・ギターのカッティング (ベースとキックは
        // ストレート)
        Genre::NuDisco => Some((&[35.0, 36.0], &["hat", "perc", "gtr"])),
        _ => None,
    }
}

/// スウィング (MPC / TR-909 のシャッフル): 16 分の刻みで、8 分の中の 2 つ目の 16 分を遅らせる。量と掛けるトラックは
/// ジャンルの表 ([`swing`]。50 % がストレート、66.7 % が 3 連)。キック・クラップ・コードはストレートのまま
/// (909 も楽器ごとに掛け外しできる)。乱数は別の系列 ("groove") なので他は変わらない。
/// 作曲の最後に呼ぶ (clip を `<名前>_sw` に差し替える)
pub(super) fn groove(b: &mut Builder, p: &Plan) {
    use crate::score::Token;
    let Some((amounts, tracks)) = swing(p.genre) else {
        return;
    };
    // 2 進で割り切れる長さ (1/128 拍単位) にして、ループの長さに誤差を溜めない
    let k = *Rng::new(p.seed, "groove").pick(amounts);
    let (first, second) = (k / 128.0, (64.0 - k) / 128.0);
    for &name in tracks {
        let Some(ti) = b.tracks.iter().position(|t| t.name == name) else {
            continue;
        };
        let used: BTreeSet<String> = b.tracks[ti]
            .clips
            .iter()
            .filter(|c| c.param.is_none())
            .map(|c| c.clip.clone())
            .collect();
        for clip in used {
            let Some(seq) = b.clips[&clip].notes.clone() else {
                continue;
            };
            // 16 分の音・休符 (8 分の頭か裏から) と、8 分の頭から始まる 8 分の倍数の長さだけなら書き換えられる
            let (mut pos, mut out, mut swung) = (0.0f64, vec![], false);
            let mut ok = true;
            for mut t in seq.0 {
                let dur = match &mut t {
                    Token::Note { dur, .. } | Token::Rest { dur } => dur,
                    Token::Bar => {
                        out.push(t);
                        continue;
                    }
                };
                let even = (pos * 2.0).fract() == 0.0;
                let d = *dur;
                if d == 0.25 {
                    *dur = if even { first } else { second };
                    swung |= !even;
                } else if !(even && (d * 2.0).fract() == 0.0) {
                    ok = false;
                    break;
                }
                pos += d;
                out.push(t);
            }
            if !ok || !swung {
                continue;
            }
            let sw = format!("{clip}_sw");
            let mut c = b.clips[&clip].clone();
            c.notes = Some(crate::score::NoteSeq(out));
            b.clips.insert(sw.clone(), c);
            for pl in b.tracks[ti].clips.iter_mut().filter(|c| c.clip == clip) {
                pl.clip = sw.clone();
            }
        }
    }
}
