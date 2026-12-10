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

use super::{Builder, Plan, Rng};
use crate::fx::{Comp, FxSpec};
use crate::score::{Follow, Genre, Instrument};
use crate::synth::{
    DrumKind, DrumParams, EnvParams, FilterMode, LfoParams, LfoWave, ModDst, ModRoute, ModSrc,
    NoiseKind, Preset, SynthParams, Wave,
};

/// `fx!(Eq { hp: 200.0 })` → `FxSpec::Eq(Eq { hp: 200.0, ..Default::default() })`
macro_rules! fx {
    ($t:ident { $($f:ident : $v:expr),* $(,)? }) => {
        FxSpec::$t(crate::fx::$t { $($f: $v,)* ..Default::default() })
    };
}

/// サイドチェインの検出元 (キック) のピーク (dBFS)。キックの eq 通過後の実測値
const KICK_PEAK_DB: f32 = 0.0;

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
    !matches!(pattern, "bass_off" | "bass_roll")
}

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

fn route(s: &mut SynthParams, src: ModSrc, dst: ModDst, depth: f32) {
    s.mods.push(ModRoute { src, dst, depth });
}

/// 揺れ物 (リード・パッド・コードに挿すモジュレーション系)。曲ごとに 1 種類選び、全パートで揃える
#[derive(Clone, Copy, PartialEq)]
enum Motion {
    Chorus,
    Flanger,
    Phaser,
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
    /// オクターブベース (ユーロビート)
    Octave,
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
    Brass,
}

#[derive(Clone, Copy, PartialEq)]
enum Arp {
    Pluck,
    Bell,
    /// 撥弦 (ハープ / ギター風)
    Ks,
    /// 三角波の短い減衰
    Tri,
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
        Trance => &[Lead::Supersaw, Lead::Supersaw, Lead::SawSquare],
        Edm => &[Lead::SawSquare, Lead::Chip, Lead::FmBrass],
        Eurobeat => &[Lead::SawSquare, Lead::Supersaw],
        Chiptune => &[Lead::Chip],
    });
    let bass = *rng.pick(match g {
        House => &[Bass::SawPluck, Bass::Acid, Bass::Fm][..],
        Trance => &[Bass::SawPluck, Bass::SawPluck, Bass::Fm],
        Edm => &[Bass::Reese, Bass::SawDrive, Bass::Fm],
        Eurobeat => &[Bass::Octave, Bass::Octave, Bass::Fm],
        Chiptune => &[Bass::Octave], // 使わない
    });
    let chords = *rng.pick(match g {
        // リードと同じ鍵盤にならないようにする
        House if lead == Lead::Organ => &[Chords::Stab, Chords::Epiano][..],
        House if lead == Lead::Epiano => &[Chords::Stab, Chords::Stab, Chords::Organ],
        House => &[Chords::Stab, Chords::Organ, Chords::Epiano],
        Trance => &[Chords::GateSaw, Chords::GatePad],
        Edm => &[Chords::Pluck, Chords::Pluck, Chords::Stab],
        Eurobeat => &[Chords::Brass],
        Chiptune => &[Chords::Pluck], // 使わない (チップチューンは chip() で別に作る)
    });
    let arp = *rng.pick(match g {
        Trance => &[Arp::Pluck, Arp::Pluck, Arp::Bell][..],
        Edm => &[Arp::Pluck, Arp::Bell],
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
        hall: *rng.pick(&[0.78, 0.85, 0.92]),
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
        House => &[WarmPad, StringPad, PwmPad, Pad][..],
        Trance => &[Pad, SweepPad, StringPad, WarmPad],
        Edm => &[Pad, PwmPad, SweepPad, DarkPad],
        Eurobeat => &[StringPad, StringPad, Pad, ChoirPad, PwmPad],
        Chiptune => &[Pad], // 使わない
    });
    let highs: Vec<Preset> = [AirPad, GlassPad, ChoirPad, StringPad]
        .into_iter()
        .filter(|&x| x != sd.pad)
        .collect();
    let p2 = match g {
        Chiptune => 0.0,
        House => 0.5,
        _ => 0.75,
    };
    sd.pad2 = rng.chance(p2).then(|| *rng.pick(&highs));
    sd.sub = matches!(g, House | Trance | Edm) && rng.chance(0.4);
    sd.ghost = matches!(g, Trance | Edm) && rng.chance(0.5);
}

/// トラックの定義 (名前, 音源, 音量, パン, エフェクト, follow, オクターブ)。
/// 音量は mix_report (tests.rs) の RMS・帯域バランスを見ながら決めた
pub(super) fn define_tracks(b: &mut Builder, p: &Plan) {
    let g = p.genre;
    let mut sd = choose(g, &mut Rng::new(p.seed, "sound"));
    choose_layers(g, &mut Rng::new(p.seed, "layers"), &mut sd);
    drums(b, g);
    if g == Genre::Chiptune {
        chip(b, p, &sd);
        return;
    }
    if sd.ghost {
        // ゴーストキック: キックと同じ音色で音量 0。サイドチェインの検出元にだけ使う (配置は compose 側)
        b.track(
            "kick_sc",
            drum(DrumKind::Kick, |d| d.tune = 0.0),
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
    bass(b, g, &sd, p);
    pad(b, g, &sd);
    chords(b, g, &sd);
    arp(b, g, &sd);
    leads(b, p, &sd);
}

fn drums(b: &mut Builder, g: Genre) {
    let chip = g == Genre::Chiptune;
    let noise = if chip {
        NoiseKind::Lfsr
    } else {
        NoiseKind::White
    };
    let none = (Follow::None, 0);
    // キック: サイドチェインの検出元。低域を少し持ち上げ、箱鳴り (350 Hz) を削る。中央・ドライ
    b.track(
        "kick",
        drum(DrumKind::Kick, |d| {
            d.tone = if chip { 0.15 } else { 0.5 };
            d.decay = if chip { 0.6 } else { 1.0 };
            d.tune = if g == Genre::House { -1.0 } else { 0.0 };
        }),
        if chip { 0.45 } else { 0.5 },
        0.0,
        vec![fx!(Eq {
            low: 2.0,
            low_freq: 80.0,
            mid: -3.0,
            mid_freq: 350.0,
            hp: 30.0
        })],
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
            highcut: 8000.0
        })
    };
    b.track(
        "clap",
        drum(DrumKind::Clap, |_| {}),
        0.32,
        0.0,
        vec![fx!(Eq { hp: 200.0 }), room(0.2)],
        none,
    );
    // スネア: HPF (ビルドで開く) → ルームリバーブ (ビルドで深くする)
    b.track(
        "snare",
        drum(DrumKind::Snare, |d| {
            d.tone = 0.6;
            d.noise = noise;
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
            d.noise = noise;
            d.tone = 0.7;
            d.attack = 0.001;
        }),
        0.16,
        0.15,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -2.0,
                high_freq: 10000.0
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
        drum(DrumKind::OpenHat, |d| {
            d.decay = 0.5;
            d.noise = noise;
        }),
        0.17,
        -0.2,
        vec![fx!(Eq {
            hp: 400.0,
            high: -2.0,
            high_freq: 10000.0
        })],
        none,
    );
    // パーカッション: ノートごとにランダムなパン + 短いディレイで隙間を埋める
    b.track(
        "perc",
        if g == Genre::Eurobeat {
            drum(DrumKind::Hat, |d| {
                d.tone = 0.95;
                d.decay = 0.7;
            })
        } else {
            drum(DrumKind::Tom, |d| {
                d.tune = if g == Genre::Edm { -3.0 } else { 7.0 };
                d.decay = 0.5;
            })
        },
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
    // シェイカー (ハウス): キックで軽く揺らす (docs 1.7)
    b.track(
        "shaker",
        drum(DrumKind::Hat, |d| {
            d.tone = 0.9;
            d.decay = 0.4;
        }),
        0.13,
        -0.35,
        vec![fx!(Eq { hp: 600.0 }), sidechain(3.0, 3.0, 1.0, 100.0)],
        none,
    );
    b.track(
        "crash",
        drum(DrumKind::Crash, |d| d.noise = noise),
        0.18,
        -0.15,
        vec![
            fx!(Eq {
                hp: 300.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            fx!(Width { amount: 1.4 }),
        ],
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
}

/// チップチューン: 2A03 風 (パルス 2 本 + 三角波 + ノイズ)。リバーブとサイドチェインは使わず、
/// ビットクラッシュ・短いエコー・ビブラート・パン (Pulse1 左 / Pulse2 右) で作る (docs 5.7)
fn chip(b: &mut Builder, p: &Plan, sd: &Sound) {
    let lo = p.lead_oct;
    b.track(
        "tri",
        synth(None, |s| {
            s.osc = Wave::Triangle;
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
        damp: 0.5
    });
    b.track(
        "lead",
        synth(Some(Preset::ChipLead), |s| {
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
        synth(Some(Preset::ChipSquare), |s| {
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
        synth(None, |s| {
            (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.125, 4);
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
    let beat_ms = 60_000.0 / p.bpm as f32;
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
                s.filter.cutoff = 320.0;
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
            synth(Some(Preset::FmBass), |s| {
                adsr(s, 0.002, 0.25, 0.6, 0.05);
            }),
            0.3,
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
        Bass::Octave => (
            synth(None, |s| {
                (s.osc, s.voices, s.sub) = (Wave::Saw, 1, 0.3);
                adsr(s, 0.002, 0.12, 0.4, 0.04);
                let f = &mut s.filter;
                (f.mode, f.cutoff, f.env, f.decay) = (FilterMode::Lp, 900.0, 2.0, 0.1);
            }),
            0.28,
            // ユーロビートのサイドチェインは浅め (docs 4.7)
            vec![
                tidy(40.0),
                sidechain(6.0, 4.0, 1.0, (0.3 * beat_ms).round()),
            ],
        ),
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
        (Follow::Chord, 0),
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
            (Follow::Chord, 1),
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
            synth(Some(Preset::Stab), |s| {
                adsr(s, 0.002, 0.22, 0.1, 0.12);
                s.filter.cutoff = if g == Genre::Edm { 1500.0 } else { 1800.0 };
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
            synth(Some(Preset::Organ), |s| {
                adsr(s, 0.005, 0.15, 0.8, 0.08);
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
            synth(Some(Preset::FmEpiano), |s| {
                adsr(s, 0.002, 0.8, 0.2, 0.25);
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
            synth(Some(Preset::Supersaw), |s| {
                adsr(s, 0.003, 0.1, 0.7, 0.04);
                (s.unison, s.detune) = (5, 0.15);
                s.filter.cutoff = 3500.0;
                s.filter.env = 0.0;
            }),
            0.1,
            vec![
                hp(250.0),
                sd.motion.fx(0.6),
                sidechain(6.0, 4.0, 2.0, 150.0),
                fx!(Width { amount: 1.5 }),
            ],
        ),
        Chords::GatePad => (
            synth(Some(Preset::Pad), |s| {
                adsr(s, 0.005, 0.12, 0.6, 0.05);
                s.voices = 8;
                s.filter.cutoff = 3000.0;
            }),
            0.13,
            vec![
                hp(250.0),
                sd.motion.fx(0.6),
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
        // ユーロビートのブラス: フィルタエンベロープで立ち上がり、明るさを足す
        Chords::Brass => (
            synth(None, |s| {
                (s.osc, s.unison, s.detune, s.voices) = (Wave::Saw, 3, 0.1, 6);
                adsr(s, 0.01, 0.25, 0.5, 0.1);
                let f = &mut s.filter;
                (f.mode, f.cutoff, f.env, f.attack, f.decay) =
                    (FilterMode::Lp, 1200.0, 2.0, 0.03, 0.15);
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.5);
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
    b.track("chords", inst, vol, -0.15, fx, (Follow::Chord, 0));
}

/// アルペジオ: ノートごとに左右へ振り、ピンポンディレイで広げる。filter.cutoff をセクションで開く
fn arp(b: &mut Builder, g: Genre, sd: &Sound) {
    let (inst, vol, hp) = match sd.arp {
        Arp::Pluck => (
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
                adsr(s, 0.001, 0.35, 0.0, 0.2);
                s.voices = 4;
                s.fm_index = 1.0;
                (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 4000.0);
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
    };
    b.track(
        "arp",
        inst,
        vol,
        0.0,
        vec![
            fx!(Eq { hp: hp }),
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
        (Follow::Chord, if g == Genre::Eurobeat { 1 } else { 0 }),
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
            highcut: 8000.0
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
        Lead::SawSquare => (
            synth(Some(Preset::Supersaw), |s| {
                adsr(s, 0.005, 0.35, 0.7, 0.25);
                s.voices = 4;
                (s.unison, s.detune) = (9, 0.25);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.3, 12.0);
                s.filter.cutoff = 5000.0;
            }),
            0.18,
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
                adsr(s, 0.02, 0.3, 0.75, 0.2);
                s.env2 = EnvParams {
                    attack: 0.04,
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
            synth(Some(Preset::FmEpiano), |s| {
                adsr(s, 0.002, 1.2, 0.25, 0.35);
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
            synth(Some(Preset::Organ), |s| {
                adsr(s, 0.005, 0.2, 0.8, 0.1);
                s.voices = 6;
            }),
            0.14,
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
    b.track("lead", inst, vol, 0.0, fx, (Follow::None, lo));
    // オクターブ上のレイヤー: 細いパルス。リードと被らないよう少し右に置き、短いディレイだけ
    b.track(
        "lead2",
        synth(None, |s| {
            (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.3, 4);
            adsr(s, 0.005, 0.2, 0.5, 0.2);
            (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 5000.0);
            vibrato(s, 5.5, 0.25, 0.1);
        }),
        0.07,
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
    // 鍵盤 (ブレイクの主題・ヴァースの予告): ブレイクで空間を広げるので大きめのホール
    b.track(
        "keys",
        synth(Some(Preset::FmEpiano), |s| {
            adsr(s, 0.002, 1.0, 0.2, 0.5);
            s.voices = 6;
        }),
        0.3,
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
    // ユーロビートの歌メロ代わり (ダンス系はビルドのメロディ): 矩形波 + ディレイビブラート 5.5 Hz ±20 セント (docs 4.7)、プレート風の短いリバーブ
    b.track(
        "vox",
        synth(None, |s| {
            (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.4, 2);
            adsr(s, 0.01, 0.2, 0.8, 0.15);
            (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 3500.0);
            vibrato(s, 5.5, 0.2, 0.2);
        }),
        // ダンス系はビルドの控えめなロングトーン (スネアロール・ライザーの下) だけに使うので小さめ
        if g == Genre::Eurobeat { 0.17 } else { 0.12 },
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

/// マスター: 超低域を切り、中低域の濁りを少し削って中高域 (存在感) を少し足す → 緩いグルーコンプ → (リミッタ)。
/// コンプは 2:1・アタック 10 ms で、ピークを 2〜3 dB 均す程度に留める (ポンピングや歪みを出さない)
pub(super) fn master_fx(g: Genre) -> Vec<FxSpec> {
    vec![
        if g == Genre::Chiptune {
            fx!(Eq {
                hp: 25.0,
                mid: -1.0,
                mid_freq: 300.0
            })
        } else {
            fx!(Eq {
                hp: 25.0,
                mid: -1.0,
                mid_freq: 300.0,
                mid2: 1.0,
                mid2_freq: 3000.0
            })
        },
        fx!(Comp {
            threshold: -10.0,
            ratio: 2.0,
            attack: 10.0,
            release: 200.0
        }),
    ]
}
