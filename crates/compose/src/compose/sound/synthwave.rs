//! シンセウェーブ (アウトラン / レトロウェーブ) の音色・ビート・メロディの語法 (docs/genres.md「シンセウェーブ」、
//! docs/sound_design.md「シンセウェーブ」)。
//!
//! テクノ・ディープハウス・ダブステップと同じ形: 音程のあるパート (ベース・パッド・スタブ・アルペジオ・リード・重ね・
//! 鍵盤・ロングトーン) とシンセタムはここで作る。ドラム・変わり目の FX は sound.rs の共通の作り方にキット `retro`
//! (ゲートリバーブのスネア) を当てる。編曲は 4 つ打ちの `dance_section` で組み、[`verse_beat`] がヴァースのキックを
//! 1・3 拍 + 最後の 16 分に、16 分のハットを 2 小節目の終わりにフリックの付いた型に、スネアのフィルの半分を
//! タムのフィルに替える。ドロップ (サビ)・ビルド・セットアップ・イントロ・アウトロは 4 つ打ちのまま (DJ の繋ぎ)。

use super::{drum, duck, sidechain};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::{Builder, Part, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::{Follow, Instrument};
use crate::synth::{DrumKind, DrumKit, Preset, SynthParams};

/// サビ (ドロップ) の主旋律: 8 分と 4 分が主の歌うような線。句末は長く伸ばす (リードのビブラートが掛かる)
pub(crate) static SYNTHWAVE: Style = Style {
    cells: &[
        "x-x-x---x-x-x---",
        "x---x-x-x-------",
        "x-x-x-x-x---x---",
        "x---x---x-x-x---",
        "x-x---x-x-------",
        "x--x--x-x---x---",
    ],
    tails: &["x-x-x-----------", "x---x-----------", "x-x-x-x---------"],
    ends: &[],
    notes: (3, 7),
    strong: &[0, 8],
    max_leap: 5,
    lo: -3,
    hi: 7,
    p_app: 0.15,
    p_skip: 0.2,
    p_repeat: 0.15,
    max_run: 1,
    mutate: 0.45,
    bars: 2,
    // 0.4 → 0.55: 動きの型 (docs/melody.md 6.16) を入れた後、進行の候補が増えた main と合わせて入りの弱起が 0.12 まで減ったので戻す
    pickup: 0.55,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.4), (4, 0.4), (6, 0.2)],
    pickup_mid: 0.3,
    contours: &[Contour::Arch, Contour::Arch, Contour::Rise, Contour::Wave],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Seq, Same, Contrast],
        &[Same, Tail, Same, Tail],
        &[Same, Same, Same, Tail],
    ],
    figures: &[
        (Figure::Line, 0.5),
        (Figure::Arp, 0.25),
        (Figure::Repeat, 0.15),
        (Figure::Pedal, 0.1),
    ],
    p_oct: 0.1,
    motions: crate::compose::melody::SYNTHWAVE_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

fn synth(preset: Preset, f: impl FnOnce(&mut SynthParams)) -> Instrument {
    let mut s = Preset::base(Some(preset));
    s.preset = Some(preset);
    f(&mut s);
    Instrument::Synth(s)
}

fn delay(time: f32, feedback: f32, mix: f32, lowcut: f32) -> FxSpec {
    fx!(Delay {
        time: time,
        feedback: feedback,
        mix: mix,
        lowcut: lowcut
    })
}

/// Juno 風のコーラス (左右の位相をずらした遅いコーラス)
fn juno(mix: f32) -> FxSpec {
    fx!(Chorus {
        sync: 4.0,
        mix: mix,
        phase: 0.5
    })
}

/// ヴァースのビート (編曲の最後、`rhythm::accents` の後に呼ぶ):
/// - ヴァースの 1 小節のキック `four` を 1・3 拍 + 最後の 16 分 (`sw_kick`) に
/// - 16 分のハット `sixteenths` (偶数小節の配置) を 2 小節目の終わりに 32 分のフリックの付いた `sw_hat` に
/// - スネアのフィル `fill` の半分をシンセタムの下行のフィル (`fill_sw_tom`) に (転調の直前の小節は除く)
///
/// 展開直前のリズム変化 (`acc_*`) の小節はそのまま残る
pub(crate) fn verse_beat(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "synthwave-beat");
    let verse: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Verse)
        .map(|s| (s.at, s.end()))
        .collect();
    let mut toms = vec![];
    for t in b.tracks.iter_mut() {
        for pl in t.clips.iter_mut().filter(|c| c.param.is_none()) {
            let bar = pl.at.bar;
            match (t.name.as_str(), pl.clip.as_str()) {
                ("kick", "four") if verse.iter().any(|&(a, e)| (a..e).contains(&bar)) => {
                    pl.clip = "sw_kick".into();
                }
                ("hat", "sixteenths") if pl.loops % 2 == 0 => {
                    pl.clip = "sw_hat".into();
                    pl.loops /= 2;
                }
                // 転調の直前の小節はスネアのフィルのまま (転調をドラムで知らせる)
                ("snare", "fill")
                    if rng.chance(0.5) && !p.mods.iter().any(|m| m.bar == bar + 1) =>
                {
                    toms.push(bar)
                }
                _ => {}
            }
        }
    }
    let snare = b.tracks.iter_mut().find(|t| t.name == "snare").unwrap();
    snare
        .clips
        .retain(|c| !(c.param.is_none() && c.clip == "fill" && toms.contains(&c.at.bar)));
    for bar in toms {
        b.put("toms", "fill_sw_tom", bar, 1);
    }
}

/// 追加の音色の音量の倍率 (`new_preset_report` の同じフレーズのソロの RMS で元の音色に揃える)
pub(crate) const SAW_BASS_GAIN: f32 = 1.93;
pub(crate) const POLY_PAD_GAIN: f32 = 0.98;
pub(crate) const SQUARE_LEAD_GAIN: f32 = 0.76;
pub(crate) const POLY_STAB_GAIN: f32 = 1.64;

/// シンセウェーブの音程のあるパートとシンセタムのトラック
pub(super) fn tracks(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "synthwave-sound");
    let lo = p.lead_oct;
    let beat_ms = 60_000.0 / crate::compose::SOUND_BPM as f32;
    // 音色の候補 (専用の乱数。既存の乱数の並びは変えない)。倍率は同じフレーズのソロの RMS を揃える音量
    let mut alt = Rng::new(p.seed, "preset:synthwave");
    let (bass_p, bass_g) = *alt.pick(&[
        (Preset::SynthBass, 1.0),
        (Preset::SynthSawBass, SAW_BASS_GAIN),
    ]);
    let (pad_p, pad_g) = *alt.pick(&[
        (Preset::SynthPad, 1.0),
        (Preset::SynthPolyPad, POLY_PAD_GAIN),
    ]);
    let (lead_p, lead_g) = *alt.pick(&[
        (Preset::SynthLead, 1.0),
        (Preset::SynthSquareLead, SQUARE_LEAD_GAIN),
    ]);

    // ベース: 16 分のシーケンスベース。キックで深めにうねらせる (サイドチェインのポンプ)
    let cut = (600.0 + 200.0 * rng.f()).round() as f32;
    b.track(
        "bass",
        // 曲ごとのカットオフ (600〜800 Hz) は synth_bass の 700 Hz に対する比で掛ける
        synth(bass_p, |s| {
            s.filter.cutoff = (s.filter.cutoff * cut / 700.0).round()
        }),
        0.36 * bass_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 35.0,
                mid: -2.0,
                mid_freq: 300.0
            }),
            sidechain(8.0, 6.0, 1.0, (0.3 * beat_ms).round()),
        ],
        (Follow::Root, -2),
    );

    // パッド: Juno 風のコーラスで広げ、ホールを薄く。キックでうねらせる
    b.track(
        "pad",
        synth(pad_p, |_| {}),
        0.12 * pad_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -2.0,
                low_freq: 300.0
            }),
            juno(0.45),
            fx!(Reverb {
                size: 0.8,
                mix: 0.28,
                predelay: 30.0,
                lowcut: 250.0,
                highcut: 7000.0
            }),
            duck("kick", 0.45, 0.9),
            fx!(Width { amount: 1.3 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ブレイク・落ちサビ): 同じ音色を 1 オクターブ上で薄く (リバーブは足さない)
    b.track(
        "pad2",
        synth(Preset::SynthPad, |s| s.filter.cutoff = 3500.0),
        0.06,
        0.1,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -3.0,
                high_freq: 7000.0
            }),
            juno(0.45),
            duck("kick", 0.3, 0.9),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::ChordNear, 1),
    );

    // スタブ: ポリシンセのブラス (または Juno 風の saw のスタブ)。付点 8 分のディレイを薄く。
    // 候補の乱数は役割ごとの専用の系列 (上の `preset:synthwave` の並びを変えない)
    let (stab_p, stab_g) = *Rng::new(p.seed, "preset:synthwave:chords").pick(&[
        (Preset::SynthBrass, 1.0),
        (Preset::SynthBrass, 1.0),
        (Preset::SynthPolyStab, POLY_STAB_GAIN),
    ]);
    b.track(
        "chords",
        synth(stab_p, |_| {}),
        0.13 * stab_g,
        -0.15,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            juno(0.3),
            sidechain(5.0, 4.0, 2.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
        ],
        (Follow::ChordNear, 0),
    );

    // アルペジオ: パルスのプラックを付点 8 分のディレイ (帰還多め) で飛ばす。左右に交互に振る
    b.track(
        "arp",
        synth(Preset::SynthArp, |_| {}),
        0.12,
        0.0,
        vec![
            fx!(Eq {
                hp: 300.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.3
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            delay(0.75, 0.45, 0.25, 400.0),
        ],
        (Follow::Chord, 0),
    );

    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.85,
            mix: mix,
            predelay: 25.0,
            lowcut: 300.0,
            highcut: 7000.0
        })
    };
    // リード: アナログのモノのリード (グライド・遅れたビブラート)。大きいホールと 4 分 / 付点 8 分のディレイ
    let dly = *rng.pick(&[0.75, 0.75, 1.0]);
    b.track(
        "lead",
        synth(lead_p, |_| {}),
        0.24 * lead_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dly, 0.35, 0.2, 400.0),
            hall(0.25),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): DX 風のエレピを薄く短く (リバーブ無し)
    b.track(
        "lead2",
        synth(Preset::SynthKeys, |s| {
            (s.decay, s.sustain) = (0.7, 0.0);
        }),
        0.1,
        0.25,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -3.0,
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.5, 0.3, 0.2, 500.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (イントロの予告・落ちサビの主題): DX 風のエレピ + コーラス
    b.track(
        "keys",
        synth(Preset::SynthKeys, |_| {}),
        0.26,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            juno(0.3),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.22, 400.0),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ビルド・ブリッジのロングトーン: ブラスを柔らかく伸ばす
    b.track(
        "vox",
        synth(Preset::SynthBrass, |s| {
            (s.voices, s.attack, s.release) = (4, 0.15, 0.5);
            s.filter.cutoff = 1400.0;
        }),
        0.15,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                high: -2.0,
                high_freq: 6000.0
            }),
            juno(0.35),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
        ],
        (Follow::None, lo),
    );

    // シンセタム (フィル): キット retro のタム。音高はノートの度数で (下行)。ルームを深めに
    b.track(
        "toms",
        drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay, d.tone) = (DrumKit::Retro, -12.0, 1.0, 0.4)
        }),
        0.2,
        0.0,
        vec![
            fx!(Eq { hp: 70.0 }),
            fx!(Notepan { depth: 0.4 }),
            fx!(Reverb {
                size: 0.5,
                damp: 0.5,
                mix: 0.2,
                predelay: 10.0,
                lowcut: 200.0,
                highcut: 8000.0
            }),
        ],
        (Follow::None, 0),
    );
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // タムの下行のフィル (後半 2 拍。名前の fill_ は 4 小節の格子の検査で飾り扱い)
    ("fill_sw_tom", ".:2 8:16 8 5 5 3 3 1 1@115"),
];
