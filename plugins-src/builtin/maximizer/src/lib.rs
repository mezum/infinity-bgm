//! 組み込みのエフェクト `maximizer` (`cargo xtask wasm` が plugins/builtin/maximizer/maximizer.wasm に置く)。
//! トラック・バスに挿す先読みのブリックウォール・リミッタ / マキシマイザ (issue #27 の 4 番、docs/sound_issues_plan.md の P3)。
//! 中身はマスターの `limiter` ノードの `lookahead: true` と同じ `ibgm_limiter::LookaheadLimiter` (4 倍に補間したトゥルーピークを見て、
//! 天井の 0.3 dB 下を狙い、最後に標本値を天井で切る)。左右は同じゲイン (リンク)。
//!
//! `gain` (dB) で持ち上げてから天井 `ceiling` (dBFS) で抑える。`lookahead` (ms) と `release` (ms) は作るときだけ読む
//! (遅れが曲の途中で変わらないように)。遅れは `latency` で宣言し、描画が揃える

use ibgm_dsp::params::num;
use ibgm_limiter::LookaheadLimiter;
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

pub struct Maximizer;

/// 並びは譜面の書き出しの順。`set` の番号も同じ
const PARAMS: &[ParamDesc] = &[
    // 天井 (dBFS)
    num("ceiling", -1.0),
    // 入力ゲイン (dB)
    num("gain", 0.0),
    // 先読み (ms、作るときだけ)
    num("lookahead", 5.0),
    // リリース (ms、作るときだけ)
    num("release", 100.0),
];

struct MaxFx {
    lim: LookaheadLimiter,
    /// 天井と入力ゲイン (倍)
    ceiling: f32,
    gain: f32,
}

fn db(v: f32) -> f32 {
    10f32.powf(v / 20.0)
}

impl EffectKind for Maximizer {
    fn name(&self) -> &str {
        "maximizer"
    }
    fn params(&self) -> &[ParamDesc] {
        PARAMS
    }
    fn create(&self, p: &ParamMap, sr: f32) -> Result<Box<dyn Effect>, String> {
        let ms = |n: &str| p.num(n).map(|v| v.clamp(0.1, 1000.0) * 0.001);
        Ok(Box::new(MaxFx {
            lim: LookaheadLimiter::with(sr, ms("lookahead")?.min(0.05), ms("release")?),
            ceiling: db(p.num("ceiling")?),
            gain: db(p.num("gain")?),
        }))
    }
}

impl Effect for MaxFx {
    fn latency(&self) -> u32 {
        self.lim.delay() as u32
    }
    fn set(&mut self, i: usize, v: f32) {
        match i {
            0 => self.ceiling = db(v),
            1 => self.gain = db(v),
            _ => {}
        }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            *a *= self.gain;
            *b *= self.gain;
            self.lim.process(a, b, self.ceiling);
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Maximizer)
}

ibgm_sdk::export_plugin!(register);

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::Value;
    use std::f64::consts::TAU;

    const SR: f32 = 48_000.0;

    /// block サンプルずつ掛ける。返すのは (左, 遅れ)
    fn run(set: &[(&str, f32)], l: &[f32], r: &[f32], block: usize) -> (Vec<f32>, Vec<f32>, usize) {
        let mut p = ParamMap::defaults(PARAMS);
        for (n, v) in set {
            p.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = Value::Num(*v);
        }
        let mut fx = Maximizer.create(&p, SR).unwrap();
        let (mut l, mut r) = (l.to_vec(), r.to_vec());
        for (i, (bl, br)) in l.chunks_mut(block).zip(r.chunks_mut(block)).enumerate() {
            let ctx = Ctx {
                sr: SR,
                spb: 24_000.0,
                beat: 0.0,
                frame: (i * block) as u64,
            };
            fx.control(&ctx);
            fx.process(bl, br, None, &ctx);
        }
        (l, r, fx.latency() as usize)
    }

    fn sine(f: f64, a: f32, len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| a * (TAU * f * i as f64 / SR as f64).sin() as f32)
            .collect()
    }

    /// 大きい音・標本の間の山 (12 kHz を 45° ずらす)・急な立ち上がりでも、標本値は天井を超えない
    #[test]
    fn never_exceeds_ceiling() {
        let ceil = db(-1.0);
        let mut s = 7u32;
        let x: Vec<f32> = (0..48_000)
            .map(|i| match i / 16_000 {
                0 => 1.6 * (TAU * 12_000.0 * i as f64 / SR as f64 + TAU / 8.0).sin() as f32,
                1 => 4.0 * ibgm_dsp::rand(&mut s),
                _ => {
                    if (i / 1200) % 2 == 1 {
                        8.0
                    } else {
                        0.01
                    }
                }
            })
            .collect();
        let (l, r, _) = run(&[("gain", 6.0)], &x, &x, 32);
        assert_eq!(l, r);
        assert!(l.iter().all(|v| v.abs() <= ceil));
    }

    /// 天井より下の音は、宣言した遅れだけずれた元の音そのもの (先読み 5 ms で 48 kHz なら 32 + 240 − 1 サンプル)
    #[test]
    fn quiet_is_delayed_dry_and_latency_matches() {
        let x = sine(440.0, 0.5, 8000);
        let (l, _, d) = run(&[], &x, &x, 32);
        assert_eq!(d, ibgm_dsp::os::UP4_DELAY + 240 - 1);
        assert!(l[..d].iter().all(|v| *v == 0.0));
        assert_eq!(&l[d..], &x[..x.len() - d]);
        let (_, _, d2) = run(&[("lookahead", 2.0)], &x, &x, 32);
        assert_eq!(d2, ibgm_dsp::os::UP4_DELAY + 96 - 1);
    }

    /// 入力ゲインで持ち上げると RMS が上がり、ピークは天井のまま (ドラムのような急な減衰の音)
    #[test]
    fn gain_raises_rms() {
        let x: Vec<f32> = (0..48_000)
            .map(|i| {
                let t = (i % 6000) as f32 / SR;
                0.8 * (-t / 0.02).exp() * (TAU * 200.0 * i as f64 / SR as f64).sin() as f32
            })
            .collect();
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        let (a, _, _) = run(&[], &x, &x, 32);
        let (b, _, _) = run(&[("gain", 9.0)], &x, &x, 32);
        let up = 20.0 * (rms(&b) / rms(&a)).log10();
        // 既定のリリース (100 ms) では +2 dB ほど (減衰の途中でゲインが戻りきらない)
        assert!(up > 1.5, "{up}");
        assert!(b.iter().all(|v| v.abs() <= db(-1.0)));
    }

    /// ブロックの長さ (1・7・32・128) に依らず同じ出力
    #[test]
    fn block_size_independent() {
        let mut s = 3u32;
        let x: Vec<f32> = (0..20_000).map(|_| 3.0 * ibgm_dsp::rand(&mut s)).collect();
        let y: Vec<f32> = x.iter().rev().copied().collect();
        let base = run(&[("gain", 3.0)], &x, &y, 1);
        for b in [7, 32, 128] {
            assert_eq!(run(&[("gain", 3.0)], &x, &y, b), base);
        }
    }
}
