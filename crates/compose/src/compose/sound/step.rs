//! ステップ型 LFO の作曲側 (docs/preset_plan.md 5.3、音源の側は docs/plugins.md 4.1.36): 段の値の型を曲ごとに 1 つ引き、
//! シンセの `mods` に `step` → カットオフ・レゾナンスを足す。acid techno で作った共通の部品 (後のアシッド系・テクノ系が借りる)。
//!
//! - 乱数は呼ぶ側が渡す専用の系列 (`step:<トラック>` など。既存の系列を引かない)
//! - step は加算の変調なので、カットオフの掃引 (`filter.cutoff` のオートメーション) と重ねられる。掃引で閉じる区間では
//!   返り値の番号の `mods.<i>.depth` も下げる (閉じたフィルタの上で刻みだけが鳴らないように)

use crate::compose::{Builder, Part, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::{Follow, Instrument, Placement, Pos};
use crate::synth::{ModDst, ModRoute, ModSrc, SynthParams};

/// 段の値の型 (段の値 -1〜1, 段の数)。4 分の頭を強く / 8 分の裏を強く / 3+3+2 / 3 段の周期 (4 分とずれる) / 乱数の段
pub(crate) fn values(rng: &mut Rng) -> (Vec<f32>, u32) {
    let four = |v: [f32; 4]| v.repeat(4);
    match rng.below(5) {
        0 => (four([1.0, -0.5, 0.1, -0.8]), 16),
        1 => (four([-0.8, -0.2, 1.0, -0.4]), 16),
        2 => ([1.0, -0.5, -0.9, 0.9, -0.5, -0.9, 0.6, -0.6].repeat(2), 16),
        3 => (vec![1.0, -0.3, -0.9], 3),
        // 乱数の段 (0.1 刻み)。1 段目は強く (小節の頭が分かるように)
        _ => {
            let mut v: Vec<f32> = (0..16)
                .map(|_| ((rng.f() * 2.0 - 1.0) * 10.0).round() as f32 / 10.0)
                .collect();
            v[0] = 1.0;
            (v, 16)
        }
    }
}

/// `s` にステップ型 LFO (16 分、段の型は [`values`]) と `step` → カットオフ (オクターブ)・レゾナンスの変調を足す。
/// 返り値は (カットオフ, レゾナンス) の `mods` の番号
pub(crate) fn apply(s: &mut SynthParams, rng: &mut Rng, cutoff: f32, reso: f32) -> (usize, usize) {
    let (v, len) = values(rng);
    s.step.values = v;
    s.step.len = len;
    s.step.rate = 0.25;
    s.step.glide = 0.15;
    let i = s.mods.len();
    for (dst, depth) in [(ModDst::Cutoff, cutoff), (ModDst::Reso, reso)] {
        s.mods.push(ModRoute {
            src: ModSrc::Step,
            dst,
            depth,
        });
    }
    (i, i + 1)
}

/// ゲート (音量) の段の型 (0 = 開き、-1 = 閉じ。`dst: amp` の depth 1 で 1 + 値 倍)。トランスゲートの 16 段
fn gates(rng: &mut Rng) -> Vec<f32> {
    let p: [f32; 16] = match rng.below(4) {
        0 => [
            0., -1., 0., -1., 0., -1., 0., -1., 0., -1., 0., -1., 0., -1., 0., -1.,
        ],
        1 => [
            0., 0., -1., 0., 0., 0., -1., 0., 0., 0., -1., 0., 0., 0., -1., 0.,
        ],
        2 => [
            0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., 0., -1., 0., -1.,
        ],
        _ => [
            0., 0., -1., -1., 0., -1., 0., -1., 0., 0., -1., -1., 0., -1., 0., 0.,
        ],
    };
    p.to_vec()
}

/// ジャンルのステップ型 LFO の使い方 (`SoundDef::step`。docs/preset_plan.md 5.6)。使う曲でも、掛けるのはドロップと
/// 曲の後半のビルドだけ ([`spans`])
#[derive(Debug, Clone, Copy)]
pub(crate) struct StepDef {
    /// 使う曲の割合 (0 = 使わない)
    pub(crate) share: f64,
    /// 掛けるパートの候補。使う曲で、鳴っている候補を半分の確率でそれぞれ選ぶ (1 つも当たらなければ先頭)
    pub(crate) parts: &'static [StepPart],
}

impl StepDef {
    pub(crate) const NONE: StepDef = StepDef {
        share: 0.0,
        parts: &[],
    };
}

impl Default for StepDef {
    fn default() -> Self {
        StepDef::NONE
    }
}

/// 掛けるパート 1 つ。深さは区間の中の値 (曲ごとに 0.75〜1 倍)。0 の行き先は足さない
#[derive(Debug, Clone, Copy)]
pub(crate) struct StepPart {
    pub(crate) track: &'static str,
    /// 1 段の長さ (拍)。ゲート (`amp` > 0) は曲ごとに 8 分・16 分から引くので使わない
    pub(crate) rate: f32,
    /// `step` → カットオフ (オクターブ)
    pub(crate) cutoff: f32,
    /// `step` → レゾナンス
    pub(crate) reso: f32,
    /// `step` → 音量 (ゲート。段の値は [`gates`])
    pub(crate) amp: f32,
    /// サチュレーター: チェーンの頭のフィルタ・EQ の後に足す drive の `mix` の上限 (段の値で 16 分ごとに 0〜これ。0 は足さない)
    pub(crate) drive: f32,
}

/// 足す drive の入力ゲイン倍率
const DRIVE_AMOUNT: f32 = 2.5;

/// 掛ける区間 (開始小節, 小節数, ビルドか)。ドロップと、曲の後半に始まるビルド
pub(crate) fn spans(p: &Plan) -> Vec<(u32, u32, bool)> {
    p.secs
        .iter()
        .filter(|s| s.part == Part::Drop || (s.part == Part::Build && (s.at - 1) * 2 >= p.bars))
        .map(|s| (s.at, s.bars, s.part == Part::Build))
        .collect()
}

/// 曲ごとにステップ型 LFO を使うか決め、使う曲は選んだパートの音源に `step` と変調を足し、区間の中だけ深さを上げる
/// (`mods.<i>.depth` のオートメーション。音源の既定の深さは 0)。drive は 16 分の段差のオートメーション (`fx.drive.mix`)。
/// 乱数は専用の系列 (`step-use:<ジャンル>`・`step:<トラック>`) で、使わない曲は何も変えない
pub(crate) fn song(b: &mut Builder, p: &Plan) {
    let def = p.genre.sound.step;
    if def.share <= 0.0 {
        return;
    }
    // 使う曲: 続きの seed で割合が揃うよう、seed × 黄金比の小数部 (ジャンルごとにずらす) で決める (独立に引くと
    // 40 曲で ±1 割ぶれる)
    let label = format!("step-use:{}", p.genre.rng_name());
    let x = (p.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 11) as f64 / (1u64 << 53) as f64;
    if (x + Rng::new(0, &label).f()).fract() >= def.share {
        return;
    }
    let mut use_rng = Rng::new(p.seed, &label);
    let spans = spans(p);
    // 区間の中で音を鳴らしているシンセのパートだけが候補
    let plays = |b: &Builder, track: &str| {
        b.tracks.iter().any(|t| {
            t.name == track
                && matches!(t.inst, Instrument::Synth(_))
                && t.clips.iter().any(|c| {
                    c.param.is_none()
                        && spans.iter().any(|&(at, n, _)| {
                            let body = (b.clips[&c.clip].body_len() / 4.0).max(1.0);
                            let end = c.at.bar as f64 + c.loops as f64 * body;
                            (c.at.bar as f64) < (at + n) as f64 && end > at as f64
                        })
                })
        })
    };
    let cands: Vec<StepPart> = def
        .parts
        .iter()
        .copied()
        .filter(|x| plays(b, x.track))
        .collect();
    let mut on: Vec<StepPart> = cands
        .iter()
        .copied()
        .filter(|_| use_rng.chance(0.5))
        .collect();
    if on.is_empty()
        && let Some(&x) = cands.first()
    {
        on.push(x);
    }
    for part in on {
        let mut rng = Rng::new(p.seed, &format!("step:{}", part.track));
        put(b, p, &spans, part, &mut rng);
    }
}

/// 1 パートに掛ける ([`song`])
fn put(b: &mut Builder, p: &Plan, spans: &[(u32, u32, bool)], part: StepPart, rng: &mut Rng) {
    let k = (0.75 + 0.25 * rng.f()) as f32;
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == part.track) else {
        return;
    };
    let Instrument::Synth(s) = &mut t.inst else {
        return;
    };
    if part.amp > 0.0 {
        s.step.values = gates(rng);
        s.step.len = 16;
        s.step.rate = *rng.pick(&[0.25, 0.5]);
        s.step.glide = 0.2;
    } else {
        let (v, len) = values(rng);
        s.step.values = v;
        s.step.len = len;
        s.step.rate = part.rate;
        s.step.glide = 0.15;
    }
    let mut routes = vec![];
    for (dst, depth) in [
        (ModDst::Cutoff, part.cutoff),
        (ModDst::Reso, part.reso),
        (ModDst::Amp, part.amp),
    ] {
        if depth > 0.0 {
            routes.push((s.mods.len(), depth * k));
            s.mods.push(ModRoute {
                src: ModSrc::Step,
                dst,
                depth: 0.0,
            });
        }
    }
    // 1 小節ぶんの drive の段 (16 分。段の値 -1〜1 → mix 0〜上限)
    let drive: Vec<f32> = (0..16)
        .map(|i| {
            let v = s
                .step
                .values
                .get(i % s.step.len as usize)
                .copied()
                .unwrap_or(0.0);
            r3(part.drive * k * (v + 1.0) / 2.0)
        })
        .collect();
    if part.drive > 0.0 {
        // 頭のフィルタ・EQ の後 (フィルタのループ (nudisco) を頭のまま保ち、低域を切ってから歪ませる)
        let at =
            t.fx.iter()
                .take_while(|f| matches!(f, FxSpec::Filter(_) | FxSpec::Eq(_)))
                .count();
        t.fx.insert(
            at,
            fx!(Drive {
                amount: DRIVE_AMOUNT,
                mix: 0.0
            }),
        );
    }
    let track = part.track;
    for (j, &(at, n, build)) in spans.iter().enumerate() {
        let prev = j > 0 && spans[j - 1].0 + spans[j - 1].1 == at;
        let next = spans.get(j + 1).is_some_and(|x| x.0 == at + n);
        let len = n as f32 * 4.0;
        for &(i, d) in &routes {
            let d = r3(d);
            // 入り: 前も区間なら深さのまま、ビルドは区間の全体で 0 から、ドロップは 16 分で立ち上げる。
            // 切り: 次も区間なら深さのまま、でなければ最後の 16 分で 0 へ (段差でクリックを出さない)
            let mut pts = vec![];
            match (prev, build) {
                (true, _) => pts.push((0.0, d)),
                (false, true) => pts.push((0.0, 0.0)),
                (false, false) => pts.extend([(0.0, 0.0), (0.25, d)]),
            }
            if next {
                pts.push((len, d));
            } else {
                pts.extend([(len - 0.25, d), (len, 0.0)]);
            }
            let text = pts
                .iter()
                .map(|(x, v)| format!("{x}={v}"))
                .collect::<Vec<_>>()
                .join(" ");
            let flag = |on: bool, c: &'static str| if on { c } else { "" };
            let shape = [flag(prev, "p"), flag(build, "b"), flag(next, "n")].concat();
            let c = b.env(&format!("step_depth_{d}_{n}{shape}"), &text, false);
            b.auto(track, &c, at, &format!("mods.{i}.depth"));
        }
        if part.drive > 0.0 {
            let text = drive
                .iter()
                .enumerate()
                .map(|(i, v)| format!("{}={v} {}={v}", i as f32 * 0.25, i as f32 * 0.25 + 0.22))
                .collect::<Vec<_>>()
                .join(" ");
            let c = b.env(&format!("step_drive_{track}"), &text, false);
            b.place(
                track,
                Placement {
                    clip: c,
                    at: Pos::bar(at),
                    loops: n,
                    transpose: 0,
                    octave: 0,
                    follow: Follow::None,
                    param: Some("fx.drive.mix".into()),
                    ahead: 0.0,
                },
            );
            if !next && at + n <= p.bars {
                b.hold(track, "fx.drive.mix", at + n, 0.0);
            }
        }
    }
}

fn r3(x: f32) -> f32 {
    (x * 1000.0).round() / 1000.0
}
