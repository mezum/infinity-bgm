//! ダブステップ (メロディック寄り) の音色・ビート・ウォブル・メロディの語法 (docs/genres.md「ダブステップ」、
//! docs/sound_design.md「ダブステップ」)。
//!
//! テクノ・ディープハウスと同じ形: 音程のあるパート (ウォブルベース・サブ・パッド・コード・リード・重ね・鍵盤・
//! ロングトーン) はここで全部作る。ドラム・変わり目の FX は sound.rs の共通の作り方にキット `dub` を当てる。
//! 編曲は 4 つ打ちの `dance_section` で組み、[`half_time`] がビルド以外のキック・バックビートをハーフタイム
//! (キック 1 拍目 + 裏の遅れたキック、スネア 3 拍目) に差し替える。他ジャンル用のハーフタイムの演出
//! (`form::Var::HalfTime`・アウトロの half time) はダブステップでは使わない。

use super::{duck, sidechain};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::{Builder, Part, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::{Follow, Instrument};
use crate::synth::{Preset, SynthParams};

/// ドロップの主旋律: 8 分・4 分の長めの音で歌う (リードはグライド付きの単音)。音数は少なめ
pub(crate) static DUB: Style = Style {
    cells: &[
        "x---x---x-x-x---",
        "x--x--x---x-----",
        "x---x--x--x-x---",
        "x-x-x---x---x---",
        "x--x--x-x-------",
        "x---x-x-x--x----",
    ],
    tails: &["x--x--x---------", "x---x---x-------", "x-x-x-----------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 5,
    lo: -3,
    hi: 7,
    p_app: 0.15,
    p_skip: 0.2,
    p_repeat: 0.1,
    max_run: 2,
    mutate: 0.45,
    bars: 2,
    pickup: 0.6,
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
        (Figure::Arp, 0.2),
        (Figure::Repeat, 0.2),
        (Figure::Pedal, 0.1),
    ],
    p_oct: 0.1,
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

/// ウォブルの LFO の周期 (拍)。1/4 = 1、1/8 = 0.5、1/8 の 3 連 = 1/3、1/16 = 0.25。小節の頭はどの周期でも位相 0
/// (位相は曲頭からの拍で決まる) なので、小節ごとに切り替えても拍とずれない
const Q4: f32 = 1.0;
const Q8: f32 = 0.5;
const Q8T: f32 = 1.0 / 3.0;
const Q16: f32 = 0.25;

/// ドロップの 4 小節ごとのレートの並び (最後の小節は速くして次の 4 小節へ渡す)
const DROP_RATES: &[[f32; 4]] = &[
    [Q8, Q8, Q8, Q8T],
    [Q4, Q8, Q4, Q16],
    [Q8, Q4, Q8, Q8T],
    [Q4, Q4, Q8, Q16],
];

/// ウォブルの深さ (オクターブ): ドロップ / ビルド / それ以外 (ヴァース・イントロ・アウトロは浅く遅く)
const DEPTH_DROP: f32 = 2.6;
const DEPTH_BUILD: f32 = 2.0;
const DEPTH_CALM: f32 = 1.0;

/// 4 つ打ちのまま残すセクション以外の 1 小節のキック `four` をハーフタイムのキック、バックビート `backbeat`
/// (clap・snare) を 3 拍目だけ `on3`、裏のオープンハット `offbeat` を 4 拍目の裏だけにする。ゴーストキック (kick_sc)
/// もキックと同じ形にする。4 つ打ちのまま残すのは、ビルド (ドロップで半分に落ちる対比) と、前後の曲と重ねて繋ぐ
/// セットアップ・イントロ・アウトロ (重ねる相手の 4 つ打ちのキックとずれて聞こえないように。DJ 用の素材)。
/// 編曲の最後 (`rhythm::accents` の後) に呼ぶ。展開直前のリズム変化 (`acc_*`) の小節はそのまま残る
pub(crate) fn half_time(b: &mut Builder, p: &Plan) {
    let kick = *Rng::new(p.seed, "dub-kick").pick(&["dub_kick", "dub_kick", "dub_kick4"]);
    let keep: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| {
            matches!(
                s.part,
                Part::Build | Part::BMelo | Part::Setup | Part::Intro | Part::Outro
            )
        })
        .map(|s| (s.at, s.end()))
        .collect();
    let swaps = [
        ("kick", "four", kick),
        ("kick_sc", "four", kick),
        ("clap", "backbeat", "on3"),
        ("snare", "backbeat", "on3"),
        ("ohat", "offbeat", "dub_ohat"),
    ];
    for (track, from, to) in swaps {
        let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) else {
            continue;
        };
        for pl in t.clips.iter_mut() {
            // 1 小節の clip の配置はセクションの中に収まる (dance_section はセクションごとに置く)
            let bar = pl.at.bar;
            if pl.param.is_none()
                && pl.clip == from
                && !keep.iter().any(|&(a, e)| (a..e).contains(&bar))
            {
                pl.clip = to.into();
            }
        }
    }
}

/// ウォブルベースのフィルタの LFO の周期と深さをセクションごと (ドロップは小節ごと) に置く。
/// ドロップは 4 小節ごとのレートの並び ([`DROP_RATES`]) を、ビルドは 1/4 → 1/8 → 1/8T → 1/16 と速める
pub(crate) fn wobble(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "wobble");
    for s in &p.secs {
        let (a, n) = (s.at, s.bars);
        match s.part {
            // 4 小節ごとに 1 つの段の env (オートメーションは 4 小節の格子に置く)
            Part::Drop | Part::Riff => {
                b.hold("bass", "filter.lfo_depth", a, DEPTH_DROP);
                for k in (0..n).step_by(4) {
                    let rates = *rng.pick(DROP_RATES);
                    let c = steps(b, &rates, 4.0);
                    b.auto("bass", &c, a + k, "filter.lfo_period");
                }
            }
            Part::Build | Part::BMelo => {
                b.hold("bass", "filter.lfo_depth", a, DEPTH_BUILD);
                let c = steps(b, &[Q4, Q8, Q8T, Q16], n as f32);
                b.auto("bass", &c, a, "filter.lfo_period");
            }
            _ => {
                b.hold("bass", "filter.lfo_depth", a, DEPTH_CALM);
                b.hold("bass", "filter.lfo_period", a, 2.0);
            }
        }
    }
}

/// 値を `beats` 拍ずつ段で並べた env の clip (段の境目は同じ時刻の 2 点で跳ぶ)
fn steps(b: &mut Builder, vals: &[f32], beats: f32) -> String {
    let mut text = vec![];
    for (i, v) in vals.iter().enumerate() {
        let t = i as f32 * beats;
        text.push(format!("{t}={v} {}={v}", t + beats));
    }
    let name = format!(
        "wob_{}_{beats}",
        vals.iter()
            .map(|v| format!("{v:.3}"))
            .collect::<Vec<_>>()
            .join("_")
    );
    b.env(&name, &text.join(" "), false)
}

/// ダブステップの音程のあるパートのトラック
pub(super) fn tracks(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "dubstep-sound");
    let lo = p.lead_oct;
    let beat_ms = 60_000.0 / crate::compose::SOUND_BPM as f32;

    // ウォブルベース: 中低域 (90 Hz〜3 kHz) だけを持つ。最低域はサブ。刺さる帯域 (2〜5 kHz) は削り、
    // 4 kHz 以上はほぼ出さない。中央 (モノ) に置き、キックで軽く下げる
    let cut = (200.0 + 40.0 * rng.f()).round() as f32;
    b.track(
        "bass",
        synth(Preset::DubWobble, |s| s.filter.cutoff = cut),
        0.3,
        0.0,
        vec![
            fx!(Drive {
                amount: 1.6,
                mix: 0.3
            }),
            fx!(Eq {
                hp: 90.0,
                lp: 3500.0,
                mid2: -3.0,
                mid2_freq: 2500.0,
                high: -6.0,
                high_freq: 5000.0
            }),
            sidechain(6.0, 4.0, 1.0, (0.3 * beat_ms).round()),
        ],
        (Follow::Root, -2),
    );

    // サブベース: ウォブルの配置を写す (compose::layer_low)。サインで 150 Hz まで、キックの頭で深く下げる (中央・ドライ)
    b.track(
        "sub",
        synth(Preset::DubSub, |_| {}),
        0.3,
        0.0,
        vec![
            fx!(Eq {
                hp: 28.0,
                lp: 150.0
            }),
            duck("kick", 0.8, 0.6),
        ],
        (Follow::Root, -2),
    );

    // パッド: 柔らかく広い。キックでゆっくりうねらせる (ハーフタイムなので 2 拍で戻す)
    b.track(
        "pad",
        synth(Preset::DubPad, |_| {}),
        0.12,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                high: -2.0, // -3 → -2 (高域の戻し)
                high_freq: 6000.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.3,
                phase: 0.5
            }),
            fx!(Reverb {
                size: 0.85,
                mix: 0.3,
                predelay: 30.0,
                lowcut: 250.0,
                highcut: 6000.0
            }),
            duck("kick", 0.4, 2.0),
            fx!(Width { amount: 1.9 }),
        ],
        (Follow::Chord, 0),
    );

    // 高域のパッド (ブレイク・落ちサビ): 同じ音色を 1 オクターブ上で薄く (リバーブは足さない)
    b.track(
        "pad2",
        synth(Preset::DubPad, |s| s.filter.cutoff = 2500.0),
        0.06,
        0.1,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -4.0,
                high_freq: 6000.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.3,
                phase: 0.5
            }),
            duck("kick", 0.3, 2.0),
            fx!(Width { amount: 1.9 }),
        ],
        (Follow::Chord, 1),
    );

    // まばらなコード: 鍵盤の和音を 1 拍目 (+ 2 拍目の裏) に置き、付点 8 分のディレイで余韻を伸ばす
    b.track(
        "chords",
        synth(Preset::DubKeys, |s| s.decay = 1.2),
        0.14,
        -0.15,
        vec![
            fx!(Eq {
                hp: 220.0,
                mid2: -2.0,
                mid2_freq: 3000.0,
                high: -2.0, // -3 → -2 (高域の戻し)
                high_freq: 6000.0
            }),
            sidechain(4.0, 4.0, 2.0, 150.0),
            delay(0.75, 0.35, 0.22, 400.0),
        ],
        (Follow::Chord, 0),
    );

    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.8,
            mix: mix,
            predelay: 25.0,
            lowcut: 300.0,
            highcut: 6500.0
        })
    };
    // リード: 歌うような saw のリード。付点 8 分 / 4 分のディレイとホール
    let dly = *rng.pick(&[0.75, 0.75, 1.0]);
    b.track(
        "lead",
        synth(Preset::DubLead, |_| {}),
        0.26,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3500.0,
                // 6 kHz から上のシェルフ (-4 dB) は外した (高域の戻し)
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dly, 0.35, 0.2, 400.0),
            hall(0.22),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): 鍵盤の音で薄く短く (リバーブ無し)
    b.track(
        "lead2",
        synth(Preset::DubKeys, |s| {
            (s.decay, s.sustain) = (0.7, 0.0);
        }),
        0.1,
        0.25,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -4.0,
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.5, 0.3, 0.2, 500.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (イントロの予告・落ちサビの主題)
    b.track(
        "keys",
        synth(Preset::DubKeys, |_| {}),
        0.28,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 3000.0,
                high: -2.0, // -3 → -2 (高域の戻し)
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.22, 400.0),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ビルド・ブリッジのロングトーン: パッドの音色を速く立ち上げ、少し明るく
    b.track(
        "vox",
        synth(Preset::DubPad, |s| {
            (s.voices, s.attack, s.release) = (4, 0.12, 0.5);
            (s.filter.cutoff, s.filter.lfo_depth) = (1800.0, 0.2);
        }),
        0.15,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                high: -2.0, // -3 → -2 (高域の戻し)
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
        ],
        (Follow::None, lo),
    );
}
