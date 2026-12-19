//! 4 次 Linkwitz-Riley (24 dB/oct) のクロスオーバー。2 帯域 ([`Lr4`]) と 3 帯域 ([`Split3`])。
//! LR4 の低域と高域は位相が揃っていて、足し戻すと 2 次の全域通過 (振幅は全域で平ら) になる:
//! (1 + s⁴) / (s² + √2 s + 1)² = (s² − √2 s + 1) / (s² + √2 s + 1)。
//! 3 帯域では低域にも上のクロスオーバーの全域通過を掛けて、3 つの和を全域通過にする (位相の補正)。
//! 1 段は Butterworth (k = √2) の TPT の SVF (`ibgm_dsp::Svf` と同じ形)

use std::f32::consts::{PI, SQRT_2};

/// Butterworth の 2 次 (TPT の SVF)。低域・高域を同じ状態から出す
#[derive(Debug, Clone, Copy, Default)]
struct Bw2 {
    ic1: f32,
    ic2: f32,
}

/// [`Bw2`] の係数 (a1, a2, a3)
#[derive(Debug, Clone, Copy, Default)]
struct Coef([f32; 3]);

impl Coef {
    fn new(freq: f32, sr: f32) -> Coef {
        let g = (PI * freq.clamp(10.0, sr * 0.45) / sr).tan();
        let a1 = 1.0 / (1.0 + g * (g + SQRT_2));
        Coef([a1, g * a1, g * g * a1])
    }
}

impl Bw2 {
    /// (低域, 高域)
    #[inline]
    fn run(&mut self, x: f32, c: &Coef) -> (f32, f32) {
        let [a1, a2, a3] = c.0;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v2, x - SQRT_2 * v1 - v2)
    }
}

/// 2 帯域の LR4 (1 チャンネル)。`set` で周波数を決めてから `run`
#[derive(Debug, Clone, Copy, Default)]
pub struct Lr4 {
    c: Coef,
    a: Bw2,
    lo: Bw2,
    hi: Bw2,
}

impl Lr4 {
    pub fn set(&mut self, freq: f32, sr: f32) {
        self.c = Coef::new(freq, sr);
    }
    /// (低域, 高域)。足すと全域通過
    #[inline]
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        let (l, h) = self.a.run(x, &self.c);
        (self.lo.run(l, &self.c).0, self.hi.run(h, &self.c).1)
    }
}

/// 3 帯域 (1 チャンネル)。低域 < `lo` ≦ 中域 < `hi` ≦ 高域。3 つの和は全域通過
#[derive(Debug, Clone, Copy, Default)]
pub struct Split3 {
    lo: Lr4,
    hi: Lr4,
    /// 低域に掛ける上のクロスオーバーの全域通過 (低域 + 高域の和)
    ap: Lr4,
}

impl Split3 {
    pub fn set(&mut self, lo: f32, hi: f32, sr: f32) {
        self.lo.set(lo, sr);
        self.hi.set(hi, sr);
        self.ap.set(hi, sr);
    }
    /// [低域, 中域, 高域]
    #[inline]
    pub fn run(&mut self, x: f32) -> [f32; 3] {
        let (l, rest) = self.lo.run(x);
        let (m, h) = self.hi.run(rest);
        let (a, b) = self.ap.run(l);
        [a + b, m, h]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const SR: f32 = 48_000.0;

    /// 正弦波 f Hz の、後半の RMS の比 (dB)。band が None なら帯域の和
    fn gain_db(f: f32, band: Option<usize>) -> f32 {
        let mut s = Split3::default();
        s.set(120.0, 2500.0, SR);
        let n = 48_000;
        let (mut e_in, mut e_out) = (0.0f64, 0.0f64);
        for i in 0..n {
            let x = (TAU * f * i as f32 / SR).sin();
            let b = s.run(x);
            let y = band.map_or(b.iter().sum(), |k| b[k]);
            if i >= n / 2 {
                e_in += (x as f64).powi(2);
                e_out += (y as f64).powi(2);
            }
        }
        (10.0 * (e_out / e_in).log10()) as f32
    }

    /// 3 帯域の和は 20 Hz〜20 kHz で平ら、各帯域はクロスオーバーで −6 dB、離れると 24 dB/oct で落ちる
    #[test]
    fn split3_sums_flat() {
        for f in [
            20.0, 60.0, 120.0, 400.0, 1000.0, 2500.0, 6000.0, 12_000.0, 20_000.0,
        ] {
            let g = gain_db(f, None);
            assert!(g.abs() < 0.01, "{f} Hz: {g} dB");
        }
        for (f, k) in [(120.0, 0), (120.0, 1), (2500.0, 1), (2500.0, 2)] {
            let g = gain_db(f, Some(k));
            assert!((g + 6.02).abs() < 0.3, "{f} Hz 帯域 {k}: {g}");
        }
        // 2 オクターブ離れると 40 dB 以上落ちる
        assert!(gain_db(480.0, Some(0)) < -40.0);
        assert!(gain_db(30.0, Some(1)) < -40.0);
        assert!(gain_db(10_000.0, Some(1)) < -40.0);
        assert!(gain_db(625.0, Some(2)) < -40.0);
    }

    /// インパルスの和の振幅スペクトルが平ら (全域通過) で、エネルギーが保たれる
    #[test]
    fn split3_impulse_allpass() {
        let mut s = Split3::default();
        s.set(150.0, 3000.0, SR);
        let y: Vec<f64> = (0..48_000)
            .map(|i| s.run(if i == 0 { 1.0 } else { 0.0 }).iter().sum::<f32>() as f64)
            .collect();
        let e: f64 = y.iter().map(|v| v * v).sum();
        assert!((e - 1.0).abs() < 1e-3, "{e}");
        for f in [50.0f64, 150.0, 1000.0, 3000.0, 15_000.0] {
            let w = std::f64::consts::TAU * f / SR as f64;
            let (c, sn) = y.iter().enumerate().fold((0.0, 0.0), |(c, s), (i, v)| {
                (c + v * (w * i as f64).cos(), s + v * (w * i as f64).sin())
            });
            let mag = (c * c + sn * sn).sqrt();
            assert!((mag - 1.0).abs() < 1e-3, "{f} Hz: {mag}");
        }
    }
}
