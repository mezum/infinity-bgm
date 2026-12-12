//! ニューディスコ (ディスコ・ハウス / フレンチ・タッチ寄り) の音色・編曲・メロディの語法 (docs/genres.md「ニューディスコ」、
//! docs/sound_design.md「ニューディスコ」)。
//!
//! ディープハウス・シンセウェーブと同じ形: 音程のあるパート (ベース・ストリングス・鍵盤の刻み・ギターのカッティング・
//! ストリングスの駆け上がり・ボーカルチョップ風のリード・重ね・鍵盤・ロングトーン) はここで作る。ドラム・変わり目の FX は
//! sound.rs の共通の作り方にキット `disco` を当てる。スウィングは sound.rs の `groove` (ハット・パーカッション・ギター)。
//! 編曲は 4 つ打ちの `dance_section` で組み、ヴァースとドロップの上物だけ [`verse`]・[`drop`] で置く。鍵盤の刻みと
//! ギターはチェーンの頭のローパス (`fx.filter.cutoff`) をヴァースで開いていき、ドロップで開き切る (フレンチ・タッチの
//! フィルタのループ)

use super::{duck, sidechain};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::{Follow, Instrument};
use crate::synth::{FilterMode, Preset, SynthParams};

/// ドロップの主旋律 (ボーカルチョップ風): 1 拍目から入り、16 分の裏へ食う短い音の反復。句末だけ少し伸ばす
pub(crate) static DISCO: Style = Style {
    cells: &[
        "x-x-..x-x---x---",
        "x-..x-x-..x-x---",
        "x--x--x-x-------",
        "x-x-x-..x--x----",
        "x---..x-..x-x---",
        "x---x-x-..x-x---",
    ],
    tails: &["x-x-x-----------", "..x-x-x---------", "x--x--x---------"],
    ends: &[],
    notes: (4, 7),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 7,
    p_app: 0.1,
    p_skip: 0.2,
    p_repeat: 0.12,
    max_run: 2,
    mutate: 0.45,
    bars: 2,
    pickup: 0.7,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.4), (4, 0.4), (6, 0.2)],
    pickup_mid: 0.2,
    contours: &[Contour::Arch, Contour::Wave, Contour::Rise],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Same, Same, Tail],
        &[Same, Seq, Same, Contrast],
        &[Same, Tail, Same, Tail],
    ],
    figures: &[
        (Figure::Line, 0.5),
        (Figure::Repeat, 0.2),
        (Figure::Arp, 0.3),
    ],
    p_oct: 0.05,
    motions: crate::compose::melody::DISCO_MOTIONS,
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

/// 鍵盤の刻み・ギターのループを開閉するローパス (チェーンの頭。開き切った値)
const LOOP_OPEN: f32 = 16000.0;

/// ギターのカッティングの型 (曲ごとに 1 つ。専用の乱数なので他の判断は変わらない)
fn gtr_pattern(p: &Plan) -> &'static str {
    Rng::new(p.seed, "nudisco-gtr").pick(&["nd_gtr16", "nd_gtr16", "nd_gtr_skank"])
}

/// ヴァース: ストリングスの白玉を薄く敷き、鍵盤の刻みを頭から、ギターを後半から (8 小節のヴァースは頭から) 置いて、
/// どちらもチェーンのローパスを開いていく (フレンチ・タッチのフィルタのループ)
pub(crate) fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad7", a, n);
    b.hold("pad", "filter.cutoff", a, 1800.0);
    b.put("chords", p.kit.chords, a, n);
    b.sweep("chords", "fx.filter.cutoff", a, n, 700.0, 9000.0);
    let ga = if n > 8 { a + n / 2 } else { a };
    b.put("gtr", gtr_pattern(p), ga, e - ga);
    b.sweep("gtr", "fx.filter.cutoff", ga, e - ga, 900.0, 9000.0);
}

/// ドロップ: 鍵盤の刻みとギターを開き切ったローパスで頭から。ストリングスの駆け上がりは 8 小節目の後半
/// (最後のドロップは 4 小節ごと。最も厚くする)。パッド (ストリングスの白玉) は共通の編曲が置く
pub(crate) fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n) = (s.at, s.bars);
    b.put("chords", p.kit.chords, a, n);
    b.hold("chords", "fx.filter.cutoff", a, LOOP_OPEN);
    b.put("gtr", gtr_pattern(p), a, n);
    b.hold("gtr", "fx.filter.cutoff", a, LOOP_OPEN);
    if climax != Some(a) {
        b.hold("pad", "filter.cutoff", a, 2400.0);
    }
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == Part::Drop)
        .is_some_and(|x| x.at == a);
    let step = if last { 4 } else { 8 };
    let mut bar = a + step - 1;
    while bar < s.end() {
        b.put("arp", p.kit.arp, bar, 1);
        bar += step;
    }
}

/// 追加の音色の音量の倍率 (同じフレーズのソロの RMS で元の音色に揃える。`new_presets_level_matched`)
pub(crate) const SYNTH_STAB_GAIN: f32 = 1.41;

/// ニューディスコの音程のあるパートのトラック
pub(super) fn tracks(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "nudisco-sound");
    let lo = p.lead_oct;
    let beat_ms = 60_000.0 / crate::compose::SOUND_BPM as f32;
    let lp = || crate::compose::filter(FilterMode::Lp, LOOP_OPEN);

    // ベース: オクターブを跳ねるファンクのベース。キックでうねらせる (ディスコ・ハウスのポンプ)
    let cut = (420.0 + 100.0 * rng.f()).round() as f32;
    b.track(
        "bass",
        synth(Preset::DiscoBass, |s| s.filter.cutoff = cut),
        0.36,
        0.0,
        vec![
            fx!(Eq {
                hp: 35.0,
                mid: -2.0,
                mid_freq: 300.0
            }),
            sidechain(7.0, 6.0, 1.0, (0.3 * beat_ms).round()),
        ],
        (Follow::Root, -2),
    );

    // パッド: ストリングスの白玉。キックで深めにうねらせる
    b.track(
        "pad",
        synth(Preset::DiscoStrings, |_| {}),
        0.12,
        0.0,
        vec![
            fx!(Eq {
                hp: 220.0,
                low: -2.0,
                low_freq: 300.0
            }),
            fx!(Reverb {
                size: 0.7,
                mix: 0.22,
                predelay: 25.0,
                lowcut: 300.0,
                highcut: 7000.0
            }),
            duck("kick", 0.5, 0.9),
            fx!(Width { amount: 1.3 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ブレイク・落ちサビ): 同じストリングスを 1 オクターブ上で薄く (リバーブは足さない)
    b.track(
        "pad2",
        synth(Preset::DiscoStrings, |s| s.filter.cutoff = 4000.0),
        0.05,
        0.1,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -3.0,
                high_freq: 7000.0
            }),
            duck("kick", 0.3, 0.9),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::ChordNear, 1),
    );

    // 鍵盤の刻み: クラビ風。ローパス (ループの開閉) → フェイザー (フレンチ・タッチ) → サイドチェイン → 薄いディレイ
    // (またはフレンチタッチの saw のスタブ。候補の乱数は役割ごとの専用の系列)
    let (stab_p, stab_g) = *Rng::new(p.seed, "preset:nudisco:chords").pick(&[
        (Preset::DiscoClav, 1.0),
        (Preset::DiscoClav, 1.0),
        (Preset::DiscoSynthStab, SYNTH_STAB_GAIN),
    ]);
    b.track(
        "chords",
        synth(stab_p, |_| {}),
        0.13 * stab_g,
        -0.15,
        vec![
            lp(),
            fx!(Eq {
                hp: 200.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            fx!(Phaser {
                freq: 800.0,
                depth: 0.4,
                feedback: 0.3,
                sync: 8.0,
                mix: 0.25
            }),
            sidechain(6.0, 4.0, 2.0, 150.0),
            delay(0.75, 0.25, 0.15, 400.0),
        ],
        (Follow::ChordNear, 0),
    );

    // ギターのカッティング: 撥弦のプラックをワウ (バンドパスの LFO) に通し、ローパス (ループの開閉) と 8 分のディレイ
    b.track(
        "gtr",
        synth(Preset::DiscoGtr, |_| {}),
        0.12,
        0.0,
        vec![
            lp(),
            fx!(Eq {
                hp: 300.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            delay(0.5, 0.2, 0.12, 500.0),
        ],
        (Follow::ChordNear, 1),
    );

    // ストリングスの駆け上がり (ビルドの終わり・ドロップの 8 小節目): 立ち上がりの速いストリングス
    b.track(
        "arp",
        synth(Preset::DiscoStrings, |s| {
            (s.attack, s.release) = (0.01, 0.25);
        }),
        0.1,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(3.0, 4.0, 2.0, 120.0),
        ],
        (Follow::Chord, 0),
    );

    // リード: ボーカルチョップ風 (バンドパスのワウ)。ディスコはドライなので小さいルームと 8 分 / 付点 8 分のディレイ
    let dly = *rng.pick(&[0.5, 0.75, 0.75]);
    b.track(
        "lead",
        synth(Preset::DiscoVox, |_| {}),
        0.26,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 4000.0,
                lp: 5000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dly, 0.3, 0.18, 400.0),
            fx!(Reverb {
                size: 0.55,
                mix: 0.15,
                predelay: 15.0,
                lowcut: 300.0,
                highcut: 7000.0
            }),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): エレピを薄く短く (リバーブ無し)
    b.track(
        "lead2",
        synth(Preset::DiscoKeys, |s| {
            (s.decay, s.sustain) = (0.6, 0.0);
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

    // 鍵盤 (イントロの予告・ブレイクと落ちサビの主題): エレピ
    b.track(
        "keys",
        synth(Preset::DiscoKeys, |_| {}),
        0.28,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.2, 400.0),
            fx!(Reverb {
                size: 0.6,
                mix: 0.25,
                predelay: 20.0,
                lowcut: 250.0,
                highcut: 7000.0
            }),
        ],
        (Follow::None, lo),
    );

    // ビルド・ブリッジのロングトーン: ストリングスを柔らかく伸ばす (空間はディレイで)
    b.track(
        "vox",
        synth(Preset::DiscoStrings, |s| {
            (s.voices, s.attack, s.release) = (4, 0.3, 0.6);
            s.filter.cutoff = 2200.0;
        }),
        0.22,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                high: -2.0,
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.3, 0.2, 400.0),
        ],
        (Follow::None, lo),
    );
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // 鍵盤の刻み (follow: chord_near): 8 分裏のスカンク + 2 拍目の裏の 16 分 2 つ / 16 分のシンコペーション /
    // 9 度を積んだ押し (短 9 度になる小節は 4 和音の版 `nd9_push7`。deephouse::safe_ninths)
    (
        "nd_comp_off",
        ".:8 [1 3 5 7]:8 .:8 [1 3 5 7]:16 [1 3 5 7]:16 .:8 [1 3 5 7]:8 .:8 [1 3 5 7]:8",
    ),
    (
        "nd_comp_16",
        "[1 3 5 7]:16 . [1 3 5 7] . . . [1 3 5 7] . . [1 3 5 7] . . [1 3 5 7] . . .",
    ),
    (
        "nd9_push",
        "[1 2 3 5 7]:8. [1 2 3 5 7]:16 .:4 .:8 [1 2 3 5 7]:8 .:4",
    ),
    (
        "nd9_push7",
        "[1 3 5 7]:8. [1 3 5 7]:16 .:4 .:8 [1 3 5 7]:8 .:4",
    ),
    // ギターのカッティング: 16 分の刻み (弱いミュートと 8 分裏のアクセント) / 8 分裏の 16 分 2 つ (チキンスクラッチ)
    (
        "nd_gtr16",
        "[3 5 8]:16@45 [3 5 8]@45 [3 5 8]@110 [3 5 8]@45 [3 5 8]@45 [3 5 8]@45 [3 5 8]@110 [3 5 8]@60 \
         [3 5 8]@45 [3 5 8]@45 [3 5 8]@110 [3 5 8]@45 [3 5 8]@45 [3 5 8]@60 [3 5 8]@110 [3 5 8]@45",
    ),
    (
        "nd_gtr_skank",
        ".:8 [3 5 8]:16 [3 5 8]@60 .:8 [3 5 8]:16 [3 5 8]@60 .:8 [3 5 8]:16 [3 5 8]@60 .:8 [3 5 8]:16 [3 5 8]@60",
    ),
    // ストリングスの駆け上がり (小節の後半、構成音だけ。follow: chord → 単音なので chord_scale): 16 分 / 32 分。
    // 名前の fill_ は 4 小節の格子の検査で飾り扱い
    ("fill_nd_run", ".:2 1:16 3 5 8 10 12 15 17"),
    ("fill_nd_run32", ".:2. 1:32 3 5 8 10 12 15 17"),
    // パーカッション: コンガ (16 分のシンコペーション) / タンバリン (16 分の裏、2・4 拍を強く)
    ("perc_disco", ".:16 . x x@80 . . x . . x . x@80 . . x ."),
    (
        "perc_disco2",
        ".:16 . x@70 x . . x@70 x@90 . . x@70 x . . x@70 x@90",
    ),
];
