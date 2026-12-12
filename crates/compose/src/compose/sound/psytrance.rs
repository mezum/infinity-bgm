//! サイケデリックトランス (プログレッシブ寄り) の音色・編曲・メロディの語法 (docs/genres.md「サイケデリックトランス」、
//! docs/sound_design.md「サイケデリックトランス」)。
//!
//! テクノ・ニューディスコと同じ形: 音程のあるパート (転がるベース・パッド・16 分のシーケンス 2 本・リード・重ね・鍵盤・
//! ロングトーン・効果音) はここで作る。ドラム・変わり目の FX は sound.rs の共通の作り方にキット `psy` を当てる。
//! 編曲は 4 つ打ちの `dance_section` で組み、ヴァースとドロップの上物だけ [`verse`]・[`drop`] で置く。
//! 1 和音の持続の上で、16 分のシーケンスのフィルタを開閉して展開する (和声ではなく音色で動かす)

use super::{duck, sidechain};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::{Follow, Instrument};
use crate::synth::{Preset, SynthParams};

/// 主旋律: 16 分の短いリフの反復 (同じ高さを刻んで強弱と休符で動かす)。音域は狭く、句末だけ少し伸ばす
pub(crate) static PSY: Style = Style {
    cells: &[
        "x-x.x-x.x-..x-x.",
        "x.xx.xx.x-..x...",
        "x-.x-.x-x-.x-...",
        "x.x.x-x.x.x-x---",
        "x--x--x-x.x.x---",
        "xx.x.xx.x-x-....",
    ],
    tails: &["x-x.x-x---------", "x.xx.xx.x-------", "x--x--x---------"],
    ends: &[],
    notes: (4, 9),
    strong: &[0, 8],
    max_leap: 4,
    lo: -2,
    hi: 5,
    p_app: 0.0,
    p_skip: 0.2,
    p_repeat: 0.15,
    max_run: 3,
    mutate: 0.5,
    bars: 2,
    // 弱起はセクションの頭だけ (pickup_mid 0)
    pickup: 0.6,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.0,
    contours: &[Contour::Wave, Contour::Wave, Contour::Arch],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Same, Same, Tail],
        &[Same, Seq, Same, Contrast],
        &[Same, Tail, Same, Tail],
    ],
    figures: &[
        (Figure::Pedal, 0.25),
        (Figure::Repeat, 0.15),
        (Figure::Line, 0.5),
        (Figure::Arp, 0.1),
    ],
    p_oct: 0.1,
    motions: crate::compose::melody::PSY_MOTIONS,
    motion: crate::compose::melody::Motion::Common,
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

/// 音色の候補の音量の倍率 (同じフレーズのソロの RMS を先頭の候補に揃える。`psytrance_presets_level_matched`)
pub(crate) const PAD_DARK_GAIN: f32 = 0.84;
pub(crate) const PAD_AIR_GAIN: f32 = 0.86;
pub(crate) const SEQ_FM_GAIN: f32 = 1.13;
pub(crate) const SEQ_FM_PLUCK_GAIN: f32 = 1.18;
pub(crate) const KEYS_BELL_GAIN: f32 = 1.0;

/// 主のシーケンスのカットオフを開閉する範囲 (Hz。ヴァースで開いていき、ドロップで開いたまま揺らす)
const SEQ_LO: f32 = 350.0;
const SEQ_HI: f32 = 2400.0;

/// ヴァース: 暗いパッドを敷き、主のシーケンスのフィルタを開いていく。副のシーケンス (掛け合い) は後半から
/// (8 小節のヴァースは置かない)
pub(crate) fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 1200.0);
    b.put("arp", p.kit.arp, a, n);
    b.sweep("arp", "filter.cutoff", a, n, SEQ_LO, SEQ_HI);
    if n > 8 {
        let ca = a + n / 2;
        b.put("chords", p.kit.chords, ca, e - ca);
    }
}

/// ドロップ: 主のシーケンスを頭から (8 小節ごとにフィルタを閉じて開き直す)、副のシーケンスは後半から (最後のドロップと
/// 山のブロックは頭から)。副のシーケンスが入った後の 8 小節ごとの 4 小節目の終わりに効果音 (ズワップ) を時々
pub(crate) fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("arp", p.kit.arp, a, n);
    let mut k = a;
    while k < e {
        let m = (e - k).min(8);
        b.sweep("arp", "filter.cutoff", k, m, SEQ_LO * 1.5, SEQ_HI * 1.3);
        k += m;
    }
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == Part::Drop)
        .is_some_and(|x| x.at == a);
    let ca = if last {
        a
    } else {
        climax.map_or(a + n / 2, |c| c.min(a + n / 2))
    };
    b.put("chords", p.kit.chords, ca, e - ca);
    if climax != Some(a) {
        b.hold("pad", "filter.cutoff", a, 1800.0);
    }
    let mut rng = Rng::new(p.seed, &format!("psy-zap{a}"));
    let mut bar = a + 3;
    while bar < e {
        // 副のシーケンスが入った後だけ (山のブロックより前を厚くしない)
        if rng.chance(0.5) && bar >= ca {
            b.put("zap", "fx_psy_zap", bar, 1);
        }
        bar += 8;
    }
}

/// サイケデリックトランスの音程のあるパートのトラック。`ghost` はゴーストキックの有無 (ブレイクでもパッドをうねらせる)
pub(super) fn tracks(b: &mut Builder, p: &Plan, ghost: bool) {
    let mut rng = Rng::new(p.seed, "psytrance-sound");
    let lo = p.lead_oct;
    let src = if ghost { "kick_sc" } else { "kick" };
    // ディレイ: 3/16 (付点 8 分) が基本、時々 8 分
    let dt = *rng.pick(&[0.75, 0.75, 0.5]);

    // ベース: キックの後の 16 分の転がり (KBBB)。キックと重ならないので浅いサイドチェイン (検出の保険)
    let cut = (100.0 + 30.0 * rng.f()).round() as f32;
    b.track(
        "bass",
        synth(Preset::PsyBass, |s| s.filter.cutoff = cut),
        0.55,
        0.0,
        vec![
            fx!(Eq {
                hp: 35.0,
                mid: -2.0,
                mid_freq: 300.0
            }),
            sidechain(3.0, 8.0, 1.0, 60.0),
        ],
        (Follow::Root, -2),
    );

    // パッド: 暗いドローン (既存のテクノのドローン・汎用の暗いパッド・ダブステップの息のパッドから。候補の乱数は専用の系列)
    let (pad_p, pad_g) = *Rng::new(p.seed, "preset:psytrance:pad").pick(&[
        (Preset::TechnoDrone, 1.0),
        (Preset::DarkPad, PAD_DARK_GAIN),
        (Preset::DubAirPad, PAD_AIR_GAIN),
    ]);
    b.track(
        "pad",
        synth(pad_p, |_| {}),
        0.1 * pad_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0,
                lp: 6000.0
            }),
            fx!(Reverb {
                size: 0.85,
                mix: 0.28,
                predelay: 30.0,
                lowcut: 200.0,
                highcut: 6000.0
            }),
            duck(src, 0.5, 0.9),
            fx!(Width { amount: 1.3 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 主のシーケンス: 16 分のアシッド / うなる FM / テクノの FM のプラック (既存)。カットオフをセクションで開閉する
    let (seq_p, seq_g) = *Rng::new(p.seed, "preset:psytrance:arp").pick(&[
        (Preset::PsyAcid, 1.0),
        (Preset::PsyAcid, 1.0),
        (Preset::PsyFm, SEQ_FM_GAIN),
        (Preset::TechnoFmPluck, SEQ_FM_PLUCK_GAIN),
    ]);
    b.track(
        "arp",
        synth(seq_p, |_| {}),
        0.12 * seq_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 180.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            delay(dt, 0.4, 0.2, 400.0),
        ],
        (Follow::Chord, 0),
    );

    // 副のシーケンス (掛け合い): 主と違う音色 (主がアシッドなら FM、それ以外はアシッド)。左右に振る
    let (call_p, call_g) = if seq_p == Preset::PsyAcid {
        (Preset::PsyFm, SEQ_FM_GAIN)
    } else {
        (Preset::PsyAcid, 1.0)
    };
    b.track(
        "chords",
        synth(call_p, |s| s.filter.cutoff *= 1.5),
        0.1 * call_g,
        -0.2,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.4
            }),
            sidechain(5.0, 4.0, 2.0, 120.0),
            delay(dt, 0.5, 0.28, 400.0),
        ],
        (Follow::Chord, 0),
    );

    // リード: 短いリード / アシッド / FM (曲ごと)
    let presence = |hp: f32| {
        fx!(Eq {
            hp: hp,
            mid2: 2.0,
            mid2_freq: 3000.0
        })
    };
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.82,
            mix: mix,
            predelay: 20.0,
            lowcut: 250.0,
            highcut: 7000.0
        })
    };
    let (inst, vol) = match rng.below(3) {
        0 => (synth(Preset::PsyLead, |_| {}), 0.28),
        1 => (
            synth(Preset::PsyAcid, |s| {
                (s.voices, s.glide) = (2, 0.0);
                (s.filter.cutoff, s.filter.reso) = (900.0, 0.6);
                s.release = 0.1;
            }),
            0.26,
        ),
        _ => (synth(Preset::PsyFm, |_| {}), 0.26),
    };
    b.track(
        "lead",
        inst,
        vol,
        0.0,
        vec![
            presence(220.0),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.4, 0.22, 400.0),
            hall(0.16),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): 短いリードを細く
    b.track(
        "lead2",
        synth(Preset::PsyLead, |s| {
            s.filter.cutoff = 2600.0;
            (s.decay, s.sustain) = (0.2, 0.1);
        }),
        0.2,
        0.25,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.5, 0.3, 0.2, 500.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの主題・予告): テクノの鍵盤 / ダブステップのベルの鍵盤 (既存)
    let (keys_p, keys_g) = *Rng::new(p.seed, "preset:psytrance:keys").pick(&[
        (Preset::TechnoKeys, 1.0),
        (Preset::DubBellKeys, KEYS_BELL_GAIN),
    ]);
    b.track(
        "keys",
        // 音源の共有を避けるため少し暗く (`melody_parts_per_genre`)
        synth(keys_p, |s| s.filter.cutoff *= 0.85),
        0.3 * keys_g,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.45, 0.25, 400.0),
            hall(0.32),
        ],
        (Follow::None, lo),
    );

    // ビルドのロングトーン (テクノのもの)
    b.track(
        "vox",
        synth(Preset::TechnoVox, |s| s.filter.cutoff *= 0.85),
        0.13,
        0.0,
        vec![
            presence(250.0),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
            fx!(Reverb {
                size: 0.75,
                damp: 0.3,
                mix: 0.22,
                predelay: 10.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, lo),
    );

    // 効果音 (ズワップ): 付点 8 分のディレイで飛ばす。控えめな音量で右へ
    b.track(
        "zap",
        synth(Preset::PsyZap, |_| {}),
        0.07,
        0.3,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -3.0,
                high_freq: 6000.0
            }),
            delay(0.75, 0.5, 0.3, 500.0),
        ],
        (Follow::None, 0),
    );
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // 主のシーケンス (follow: chord → 単音なので chord_scale の度数): 主音の 16 分の刻みに 3・5・8 度を挟む /
    // 刻みと休符のゲート / 3 音の周期 (付点 8 分の周期で 4 分とずれる)。強弱でフィルタの開きが変わる
    (
        "psy_seq",
        "1:16@110 1@60 8@85 1@60 1@110 1@60 3@85 1@60 1@110 1@60 5@85 1@60 1@110 8@75 1@60 3@85",
    ),
    (
        "psy_seq2",
        "1:16@110 . 1@80 1@95 . 1@80 1@110 . 8@95 . 1@80 1@95 . 1@80 5@110 .",
    ),
    (
        "psy_seq3",
        "1:16@110 3@70 5@90 1@110 3@70 5@90 1@110 3@70 5@90 1@110 3@70 5@90 1@110 3@70 5@90 8@100",
    ),
    // 副のシーケンス (掛け合い): 後半の短い応答 / 2 拍目の応答 / 16 分のギャロップ
    ("psy_call", ".:2 1:16 8 1 8 5:8 3:8"),
    ("psy_call2", ".:4 8:16 7 5 3 .:2"),
    (
        "psy_gallop",
        "1:16 . 1@80 1 . 1@80 1 . 8 . 8@80 8 . 5@80 5 .",
    ),
    // 効果音: 小節の 4 拍目の頭 (fx_ は 4 小節の格子の検査で飾り扱い)
    ("fx_psy_zap", ".:2. 8:8 ."),
    // パーカッション: トライバルの 16 分のシンコペーション / ギャロップ
    ("perc_psy", ".:16 . x . . x@70 . x . . x . x@70 . x ."),
    ("perc_psy2", "x:16 . x x . . x . x . x x . . x ."),
];
