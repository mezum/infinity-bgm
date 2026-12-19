//! 組み込みのエフェクト `width` (`cargo xtask wasm` が plugins/builtin/width/width.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::num;
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};
use ibgm_xover::Lr4;

/// ステレオ幅 (0 = モノ, 1 = そのまま, 2 = 広げる)。`mono_freq` (Hz) > 0 ならそれより下をモノにし、上だけ広げる
pub struct Width;

struct WidthFx {
    amount: f32,
    mono_freq: f32,
    /// `mono_freq` > 0 で作ったとき、M (全域通過にする) と S (高域だけ残す) の LR4。0 なら今までと同じ計算
    xo: Option<[Lr4; 2]>,
}

impl EffectKind for Width {
    fn name(&self) -> &str {
        "width"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("amount", 1.0), num("mono_freq", 0.0)];
        P
    }
    fn create(&self, p: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
        let mono_freq = p.num("mono_freq")?;
        Ok(Box::new(WidthFx {
            amount: p.num("amount")?,
            mono_freq,
            xo: (mono_freq > 0.0).then(Default::default),
        }))
    }
}

impl Effect for WidthFx {
    fn set(&mut self, i: usize, v: f32) {
        *[&mut self.amount, &mut self.mono_freq][i] = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        if let Some(xo) = &mut self.xo {
            xo.iter_mut().for_each(|x| x.set(self.mono_freq, ctx.sr));
        }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        for i in 0..l.len() {
            let mut m = (l[i] + r[i]) * 0.5;
            let mut s = (l[i] - r[i]) * 0.5 * self.amount;
            if let Some([xm, xs]) = &mut self.xo {
                // LR4 の低域と高域は同じ位相なので、M を全域通過にそろえ、S は高域だけ残す
                let (a, b) = xm.run(m);
                m = a + b;
                s = xs.run(s).1;
            }
            l[i] = m + s;
            r[i] = m - s;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Width)
}

ibgm_sdk::export_plugin!(register);

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::{CTRL, Value};
    use std::f32::consts::TAU;

    fn run(set: &[(&str, f32)], l: &[f32], r: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let mut p = ParamMap::defaults(Width.params());
        for (n, v) in set {
            p.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = Value::Num(*v);
        }
        let mut fx = Width.create(&p, 48_000.0).unwrap();
        let (mut l, mut r) = (l.to_vec(), r.to_vec());
        for (i, (bl, br)) in l.chunks_mut(CTRL).zip(r.chunks_mut(CTRL)).enumerate() {
            let ctx = Ctx {
                sr: 48_000.0,
                spb: 24_000.0,
                beat: 0.0,
                frame: (i * CTRL) as u64,
            };
            fx.control(&ctx);
            fx.process(bl, br, None, &ctx);
        }
        (l, r)
    }

    /// 後半の RMS
    fn rms(x: &[f32]) -> f32 {
        let h = &x[x.len() / 2..];
        (h.iter().map(|v| v * v).sum::<f32>() / h.len() as f32).sqrt()
    }

    /// 左右で逆相の f Hz を mono_freq 120・amount 2 に通した L−R の RMS (入力の L−R の RMS 比)
    fn side_ratio(f: f32) -> f32 {
        let l: Vec<f32> = (0..48_000)
            .map(|i| (TAU * f * i as f32 / 48_000.0).sin())
            .collect();
        let r: Vec<f32> = l.iter().map(|v| -v).collect();
        let (yl, yr) = run(&[("amount", 2.0), ("mono_freq", 120.0)], &l, &r);
        let d: Vec<f32> = yl.iter().zip(&yr).map(|(a, b)| a - b).collect();
        let d0: Vec<f32> = l.iter().zip(&r).map(|(a, b)| a - b).collect();
        rms(&d) / rms(&d0)
    }

    #[test]
    fn mono_freq_keeps_lows_mono() {
        // 30 Hz の L−R は −40 dB 以下、2 kHz は amount どおり 2 倍
        assert!(side_ratio(30.0) < 0.01, "{}", side_ratio(30.0));
        assert!(
            (side_ratio(2000.0) - 2.0).abs() < 0.01,
            "{}",
            side_ratio(2000.0)
        );
        // L+R (M) の振幅は変わらない (全域通過)
        let x: Vec<f32> = (0..48_000)
            .map(|i| (TAU * 80.0 * i as f32 / 48_000.0).sin())
            .collect();
        let (yl, yr) = run(&[("amount", 2.0), ("mono_freq", 120.0)], &x, &x);
        assert!((rms(&yl) / rms(&x) - 1.0).abs() < 1e-3);
        assert!(yl.iter().zip(&yr).all(|(a, b)| (a - b).abs() < 1e-6));
    }

    /// mono_freq 0 (既定) は今までと 1 ビットも同じ計算
    #[test]
    fn default_is_old_math() {
        let l: Vec<f32> = (0..500).map(|i| (i as f32 * 0.07).sin()).collect();
        let r: Vec<f32> = (0..500).map(|i| (i as f32 * 0.11).cos() * 0.5).collect();
        let (yl, yr) = run(&[("amount", 1.7)], &l, &r);
        for i in 0..l.len() {
            let m = (l[i] + r[i]) * 0.5;
            let s = (l[i] - r[i]) * 0.5 * 1.7;
            assert_eq!((yl[i], yr[i]), (m + s, m - s));
        }
    }
}
