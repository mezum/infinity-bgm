//! 4 倍オーバーサンプリング: 上げる ([`Up4`]) → 非線形 → 帯域を絞って下げる ([`Down4`])。
//! 歪みの倍音が元のナイキスト (24 kHz) を超えて可聴域へ折り返すのを、4 倍のレートで処理してから削って防ぐ。
//! フィルタは直線位相の FIR (257 タップ、Blackman-Harris 窓、遮断は元のナイキストの 0.875 倍 = 48 kHz で 21 kHz)。
//! 通過域は 18 kHz 付近まで平ら、24 kHz から先は約 -90 dB。
//! 遅れは上げるだけで 32 サンプル、往復 ([`Os4`]) で 64 サンプル (48 kHz で 1.33 ms)

use std::sync::LazyLock;

/// FIR の長さ (4K+1 にして、遅れを元のレートの整数サンプルにする)
const TAPS: usize = 257;
/// 上げる側の 1 位相あたりのタップ数
const PHASE: usize = TAPS / 4 + 1;
/// [`Up4`] の遅れ (元のレートのサンプル数)
pub const UP4_DELAY: usize = (TAPS - 1) / 8;
/// [`Down4`] の遅れ (元のレートのサンプル数。4 倍のレートで作った音を落とすだけのとき)
pub const DOWN4_DELAY: usize = (TAPS - 1) / 8;
/// [`Os4`] の往復の遅れ (元のレートのサンプル数)
pub const OS4_DELAY: usize = (TAPS - 1) / 4;

/// 窓つき sinc のローパス (4 倍のレートで設計。直流の利得 1、左右対称)
static FIR: LazyLock<[f32; TAPS]> = LazyLock::new(|| {
    use std::f64::consts::{PI, TAU};
    let fc = 0.875 / 8.0;
    let c = (TAPS - 1) as f64 / 2.0;
    let h: Vec<f64> = (0..TAPS)
        .map(|i| {
            let t = i as f64 - c;
            let s = if t == 0.0 {
                2.0 * fc
            } else {
                (TAU * fc * t).sin() / (PI * t)
            };
            let x = TAU * i as f64 / (TAPS - 1) as f64;
            s * (0.35875 - 0.48829 * x.cos() + 0.14128 * (2.0 * x).cos()
                - 0.01168 * (3.0 * x).cos())
        })
        .collect();
    let sum: f64 = h.iter().sum();
    std::array::from_fn(|i| (h[i] / sum) as f32)
});

/// 上げる側の位相ごとのタップ。履歴 (古い → 新しい) と順に掛ける並びで、ゼロを挟む分の 4 倍を掛けてある
static POLY: LazyLock<[[f32; PHASE]; 4]> = LazyLock::new(|| {
    std::array::from_fn(|p| {
        std::array::from_fn(|i| {
            let k = p + 4 * (PHASE - 1 - i);
            if k < TAPS { FIR[k] * 4.0 } else { 0.0 }
        })
    })
});

/// 直近 n 個の値を古い順の連続した列で読める履歴 (2 倍の長さに 2 か所書く)
#[derive(Clone)]
struct Hist {
    buf: Vec<f32>,
    pos: usize,
}

impl Hist {
    fn new(n: usize) -> Hist {
        Hist {
            buf: vec![0.0; 2 * n],
            pos: 0,
        }
    }
    #[inline]
    fn push(&mut self, v: f32) -> &[f32] {
        let n = self.buf.len() / 2;
        self.buf[self.pos] = v;
        self.buf[self.pos + n] = v;
        self.pos = (self.pos + 1) % n;
        &self.buf[self.pos..self.pos + n]
    }
}

/// 内積。8 本に分けて足す (順番を固定した和なので、コンパイラが SIMD にできる。結果は決定的)
#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut acc = [0f32; 8];
    let ((ca, ra), (cb, rb)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let tail: f32 = ra.iter().zip(rb).map(|(x, y)| x * y).sum();
    for (x, y) in ca.iter().zip(cb) {
        for k in 0..8 {
            acc[k] += x[k] * y[k];
        }
    }
    acc.iter().sum::<f32>() + tail
}

/// 1 サンプルを 4 倍のレートの 4 サンプルにする (遅れ [`UP4_DELAY`])
#[derive(Clone)]
pub struct Up4(Hist);

impl Default for Up4 {
    fn default() -> Self {
        Up4(Hist::new(PHASE))
    }
}

impl Up4 {
    #[inline]
    pub fn push(&mut self, x: f32) -> [f32; 4] {
        let h = self.0.push(x);
        let poly = &*POLY;
        std::array::from_fn(|p| dot(&poly[p], h))
    }
}

/// 4 倍のレートの 4 サンプルを、帯域を絞って 1 サンプルにする
#[derive(Clone)]
pub struct Down4(Hist);

impl Default for Down4 {
    fn default() -> Self {
        Down4(Hist::new(TAPS))
    }
}

impl Down4 {
    #[inline]
    pub fn push(&mut self, z: [f32; 4]) -> f32 {
        // 4 つ目までの遅れが元のレートの整数サンプルになるよう、先頭のサンプルの時刻で出す
        let y = dot(&*FIR, self.0.push(z[0]));
        for v in &z[1..] {
            self.0.push(*v);
        }
        y
    }
}

/// 非線形の処理 f を 4 倍のレートで掛ける (1 チャンネル分。遅れ [`OS4_DELAY`])
#[derive(Clone, Default)]
pub struct Os4 {
    up: Up4,
    down: Down4,
}

impl Os4 {
    #[inline]
    pub fn run(&mut self, x: f32, f: impl FnMut(f32) -> f32) -> f32 {
        self.down.push(self.up.push(x).map(f))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const SR: f64 = 48_000.0;

    /// 1 秒の x (整数 Hz の周期) のうち、f0 の倍音 (ナイキスト未満) と直流に乗らない成分の割合 (dB)
    fn inharmonic_db(x: &[f32], f0: usize) -> f64 {
        let total: f64 = x.iter().map(|v| (*v as f64).powi(2)).sum();
        let mut harm = {
            let m: f64 = x.iter().map(|v| *v as f64).sum::<f64>() / x.len() as f64;
            m * m * x.len() as f64
        };
        for k in (1..).map(|k| k * f0).take_while(|f| *f < 24_000) {
            let (mut c, mut s) = (0.0, 0.0);
            for (i, v) in x.iter().enumerate() {
                let ph = TAU * k as f64 * i as f64 / SR;
                c += *v as f64 * ph.cos();
                s += *v as f64 * ph.sin();
            }
            harm += 2.0 * (c * c + s * s) / x.len() as f64;
        }
        10.0 * ((total - harm).max(1e-30) / total).log10()
    }

    /// 3001 Hz を tanh で強く歪ませる (×8)。4 倍で回すと調波でない成分 (折り返し) が 40 dB 以上減る
    #[test]
    fn os4_reduces_aliasing() {
        let f0 = 3001;
        let n = 48_000;
        let x: Vec<f32> = (0..n + 1000)
            .map(|i| (TAU * f0 as f64 * i as f64 / SR).sin() as f32)
            .collect();
        let drive = |v: f32| (v * 8.0).tanh();
        let plain: Vec<f32> = x.iter().map(|v| drive(*v)).collect();
        let mut os = Os4::default();
        let over: Vec<f32> = x.iter().map(|v| os.run(*v, drive)).collect();
        let a = inharmonic_db(&plain[1000..], f0);
        let b = inharmonic_db(&over[1000..], f0);
        println!("調波でない成分: そのまま {a:.1} dB → 4 倍 {b:.1} dB");
        assert!(a > -40.0 && b < a - 40.0, "{a} {b}");
    }

    /// 線形の処理なら往復しても元の音が OS4_DELAY 遅れて出るだけ (10 kHz までは 0.01 dB 以内)
    #[test]
    fn os4_round_trip_is_a_delay() {
        for f in [100.0, 1000.0, 10_000.0] {
            let x: Vec<f32> = (0..4000)
                .map(|i| (TAU * f * i as f64 / SR).sin() as f32)
                .collect();
            let mut os = Os4::default();
            let y: Vec<f32> = x.iter().map(|v| os.run(*v, |v| v)).collect();
            let err = (1000..4000)
                .map(|i| (y[i] - x[i - OS4_DELAY]).abs())
                .fold(0.0, f32::max);
            assert!(err < 1.2e-3, "{f} Hz: {err}");
        }
    }
}
