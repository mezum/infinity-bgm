//! モードの和: 弦を部分音ごとの減衰する回転 (複素数) に分けて解く。部分音の周波数と減衰は式のまま入る。
//!
//! 部分音 n の状態 q = 速度と変位を駒の力 (N) に直したもの。虚部 = 駒に掛かる力、ハンマーの位置の変位 = Σ shape・虚部。
//! 同じ音の弦は駒で結びつく: 部分音ごとに q_j −= g・Σq (Weinreich の結合した弦)。揃った揺れは速く、打ち消し合う揺れはゆっくり減る

use super::{DAMPER, DETUNE, Note, flush};
use std::f32::consts::{PI, TAU};

/// 解く部分音の上限 (Hz)
const TOP: f32 = 12000.0;
/// この大きさ (N) を下回った高い部分音は解かない
const DEAD: f32 = 1e-5;
const W: usize = 8;

#[derive(Clone, Default)]
struct Group {
    /// 弦ごとの状態と、1 サンプルの回転 (減衰込み)
    re: [[f32; W]; 3],
    im: [[f32; W]; 3],
    cr: [[f32; W]; 3],
    ci: [[f32; W]; 3],
    /// 力 1 N を 1 サンプル加えたときの状態の増分と、駒の力 → ハンマーの位置の変位
    kick: [f32; W],
    shape: [f32; W],
}

pub struct Strings {
    g: Vec<Group>,
    /// 解いている組の数 (低い方から)
    active: usize,
    n: usize,
    couple: f32,
    give: f64,
    damp: f32,
}

impl Strings {
    pub fn new(note: &Note) -> Strings {
        let sr = note.sr;
        let top = TOP.min(0.45 * sr);
        let count = (1..).take_while(|n| note.partial(*n as f32) < top).count();
        let mut g = vec![Group::default(); count.div_ceil(W).max(1)];
        let mut give = 0.0;
        for k in 0..count {
            let n = (k + 1) as f32;
            let (q, i) = (&mut g[k / W], k % W);
            let hz = note.partial(n);
            for (j, d) in DETUNE.iter().enumerate().take(note.n) {
                let w = TAU * hz * 2f32.powf(d * note.detune / 1200.0) / sr;
                let a = (-note.sigma(hz) / sr).exp();
                (q.cr[j][i], q.ci[j][i]) = (a * w.cos(), a * w.sin());
            }
            // 弦の質量 μL = Z/(2 f0)、モードの質量はその半分。駒の力 = 張力 × 傾き = 変位 × 2 f0 Z・nπ
            let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
            let phi = sign * (n * PI * note.strike).sin();
            let force = 2.0 * note.f0 * note.z * n * PI;
            q.kick[i] = phi * 4.0 * note.f0 / note.z / sr * force / (TAU * hz) / note.n as f32;
            q.shape[i] = phi / force;
            give += (q.kick[i] * q.shape[i] * q.ci[0][i]) as f64;
        }
        Strings {
            active: g.len(),
            g,
            n: note.n,
            couple: note.drain / note.n as f32 / sr,
            give,
            damp: (-DAMPER / sr).exp(),
        }
    }

    /// 打つ前: 切り捨てた部分音を戻す。ハンマーの位置の今の変位 (m) を返す
    pub fn strike(&mut self) -> f64 {
        self.active = self.g.len();
        let mut y = 0.0;
        for g in &self.g {
            for i in 0..W {
                y += (g.shape[i] * (g.im[0][i] + g.im[1][i] + g.im[2][i])) as f64;
            }
        }
        y / self.n as f64
    }

    /// 力を加えずに 1 サンプル進めたときの、ハンマーの位置の変位 (m)
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    pub fn free(&self) -> f64 {
        let mut y = [0f32; W];
        for g in &self.g {
            for j in 0..self.n {
                for i in 0..W {
                    y[i] += g.shape[i] * (g.re[j][i] * g.ci[j][i] + g.im[j][i] * g.cr[j][i]);
                }
            }
        }
        y.iter().sum::<f32>() as f64 / self.n as f64
    }

    /// 1 サンプルの間の力 1 N で、その変位が増える量 (m/N)
    pub fn give(&self) -> f64 {
        self.give
    }

    /// 力 f (N) を加えて 1 サンプル進め、駒に掛かる力 (N) を返す
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    pub fn step(&mut self, f: f32, damped: bool) -> f32 {
        let d = if damped { self.damp } else { 1.0 };
        let mut y = [0f32; W];
        for g in &mut self.g[..self.active] {
            let (mut sr, mut si) = ([0f32; W], [0f32; W]);
            for j in 0..self.n {
                for i in 0..W {
                    let (a, b) = (g.re[j][i] + g.kick[i] * f, g.im[j][i]);
                    let (re, im) = (
                        (a * g.cr[j][i] - b * g.ci[j][i]) * d,
                        (a * g.ci[j][i] + b * g.cr[j][i]) * d,
                    );
                    (g.re[j][i], g.im[j][i]) = (re, im);
                    sr[i] += re;
                    si[i] += im;
                }
            }
            for j in 0..self.n {
                for i in 0..W {
                    g.re[j][i] -= self.couple * sr[i];
                    g.im[j][i] -= self.couple * si[i];
                }
            }
            for i in 0..W {
                y[i] += si[i];
            }
        }
        y.iter().sum()
    }

    /// 消えた高い部分音を解くのをやめる (ハンマーが離れている間だけ呼ぶ)
    pub fn prune(&mut self) {
        while self.active > 0 {
            let g = &mut self.g[self.active - 1];
            let quiet = |x: &[[f32; W]; 3]| x.iter().flatten().all(|x| x.abs() < DEAD);
            if !(quiet(&g.re) && quiet(&g.im)) {
                break;
            }
            (g.re, g.im) = Default::default();
            self.active -= 1;
        }
        for g in &mut self.g[..self.active] {
            flush(&mut g.re);
            flush(&mut g.im);
        }
    }
}
