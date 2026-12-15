//! ステップ型 LFO の作曲側 (docs/preset_plan.md 5.3、音源の側は docs/plugins.md 4.1.36): 段の値の型を曲ごとに 1 つ引き、
//! シンセの `mods` に `step` → カットオフ・レゾナンスを足す。acid techno で作った共通の部品 (後のアシッド系・テクノ系が借りる)。
//!
//! - 乱数は呼ぶ側が渡す専用の系列 (`step:<トラック>` など。既存の系列を引かない)
//! - step は加算の変調なので、カットオフの掃引 (`filter.cutoff` のオートメーション) と重ねられる。掃引で閉じる区間では
//!   返り値の番号の `mods.<i>.depth` も下げる (閉じたフィルタの上で刻みだけが鳴らないように)

use crate::compose::Rng;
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
