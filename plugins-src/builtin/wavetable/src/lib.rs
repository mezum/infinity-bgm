//! 組み込みのオシレータ `wavetable` (docs/osc_plugin.md 5 章、O19・O21)。シンセの差し込み口 (`osc`・`osc2`・`sub`) に差す。
//! 6 つの表 (64 フレーム) を全部数式で作り、SDK の表の補助 ([`ibgm_sdk::wt`]) でノードにする (第三者と同じ道)。
//!
//! | 表 | 位置 0 → 1 |
//! |---|---|
//! | `basic` | sine → triangle → saw → square (1/3 ごと。倍音の振幅を補間) |
//! | `pwm` | パルス幅 50 % → 5 % |
//! | `growl` | FM (変調は基音の 1 倍 + 2 倍の半分) の深さ 0 → 8、後半は tanh で飽和を 1 → 7 倍 |
//! | `vowel` | 鋸歯の倍音に母音 A → E → I → O → U のフォルマント (基音 110 Hz のとき) |
//! | `sync` | ハードシンク (従の鋸歯の周波数の比 1 → 8) |
//! | `clip` | sine の tanh と 鋸歯のハードクリップを半分ずつ、強さ 1 → 16 |

use ibgm_sdk::Registry;
use ibgm_sdk::wt::{FRAMES, Table, TableOsc};
use std::f32::consts::{PI, TAU};

pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_node(&WAVETABLE)
}

pub static WAVETABLE: TableOsc = TableOsc::new(
    "wavetable",
    &[
        ("basic", basic),
        ("pwm", pwm),
        ("growl", growl),
        ("vowel", vowel),
        ("sync", sync),
        ("clip", clip),
    ],
);

ibgm_sdk::export_plugin!(register);

/// フレーム f の位置 (0〜1)
fn x(f: usize) -> f32 {
    f as f32 / (FRAMES - 1) as f32
}

/// 鋸歯 (下がる向き。基音が +sin になるので sine と揃う) の k 本目
fn saw(k: usize) -> f32 {
    2.0 / (PI * k as f32)
}

fn basic() -> Table {
    // 基音を +sin に揃えた 4 つの波形の倍音の振幅
    let shape = |w: usize, k: usize| -> f32 {
        let odd = k % 2 == 1;
        match w {
            0 => (k == 1) as u8 as f32,
            1 if odd => {
                let s = if (k / 2) % 2 == 0 { 1.0 } else { -1.0 };
                s * 8.0 / (PI * PI * (k * k) as f32)
            }
            2 => saw(k),
            3 if odd => 4.0 / (PI * k as f32),
            _ => 0.0,
        }
    };
    Table::from_harmonics(FRAMES, |f, h| {
        let s = x(f) * 3.0;
        let w = (s as usize).min(2);
        let t = s - w as f32;
        for (i, h) in h.iter_mut().enumerate() {
            let k = i + 1;
            *h = (shape(w, k) * (1.0 - t) + shape(w + 1, k) * t, 0.0);
        }
    })
}

fn pwm() -> Table {
    // 幅 d のパルス (直流を除く) = Σ (4 / πk) sin(πkd) cos(2πk (t − d/2))
    Table::from_harmonics(FRAMES, |f, h| {
        let d = 0.5 - 0.45 * x(f);
        for (i, h) in h.iter_mut().enumerate() {
            let k = (i + 1) as f32;
            *h = (4.0 / (PI * k) * (PI * k * d).sin(), PI / 2.0 - PI * k * d);
        }
    })
}

fn growl() -> Table {
    Table::from_cycles(FRAMES, 4096, |f, y| {
        let x = x(f);
        let depth = 8.0 * x;
        let g = 1.0 + 12.0 * (x - 0.5).max(0.0);
        let n = y.len() as f32;
        for (i, y) in y.iter_mut().enumerate() {
            let t = TAU * i as f32 / n;
            let s = (t + depth * (t.sin() + 0.5 * (2.0 * t).sin())).sin();
            *y = (g * s).tanh();
        }
    })
}

/// 母音 A・E・I・O・U の第 1〜5 フォルマントの (周波数 Hz, 帯域幅 Hz, 音量 dB)。シンセの `filter.mode: formant` と同じ表
/// (Csound のマニュアルの表、テナー)
const VOWELS: [[[f32; 3]; 5]; 5] = [
    [
        [650.0, 80.0, 0.0],
        [1080.0, 90.0, -6.0],
        [2650.0, 120.0, -7.0],
        [2900.0, 130.0, -8.0],
        [3250.0, 140.0, -22.0],
    ],
    [
        [400.0, 70.0, 0.0],
        [1700.0, 80.0, -14.0],
        [2600.0, 100.0, -12.0],
        [3200.0, 120.0, -14.0],
        [3580.0, 120.0, -20.0],
    ],
    [
        [290.0, 40.0, 0.0],
        [1870.0, 90.0, -15.0],
        [2800.0, 100.0, -18.0],
        [3250.0, 120.0, -20.0],
        [3540.0, 120.0, -30.0],
    ],
    [
        [400.0, 40.0, 0.0],
        [800.0, 80.0, -10.0],
        [2600.0, 100.0, -12.0],
        [2800.0, 120.0, -12.0],
        [3000.0, 120.0, -26.0],
    ],
    [
        [350.0, 40.0, 0.0],
        [600.0, 60.0, -20.0],
        [2700.0, 100.0, -17.0],
        [2900.0, 120.0, -14.0],
        [3300.0, 120.0, -26.0],
    ],
];

/// フォルマントの位置を決める基音 (Hz)。ほかの高さではフォルマントも同じ比で動く (表の決まり)
pub const VOWEL_F0: f32 = 110.0;

fn vowel() -> Table {
    Table::from_harmonics(FRAMES, |f, h| {
        let s = x(f) * 4.0;
        let v = (s as usize).min(3);
        let t = s - v as f32;
        let fm: Vec<[f32; 3]> = (0..5)
            .map(|j| {
                let (a, b) = (VOWELS[v][j], VOWELS[v + 1][j]);
                [0, 1, 2].map(|q| a[q] + (b[q] - a[q]) * t)
            })
            .collect();
        for (i, h) in h.iter_mut().enumerate() {
            let k = i + 1;
            let hz = k as f32 * VOWEL_F0;
            // 山の半値幅は帯域幅の半分 + 倍音の間隔の半分 (山が倍音の間に落ちて消えないように)
            let env: f32 = fm
                .iter()
                .map(|[c, bw, db]| {
                    let w = bw * 0.5 + VOWEL_F0 * 0.5;
                    10f32.powf(db / 20.0) / (1.0 + ((hz - c) / w).powi(2))
                })
                .sum();
            *h = (saw(k) * env, 0.0);
        }
    })
}

fn sync() -> Table {
    Table::from_cycles(FRAMES, 16384, |f, y| {
        let r = 1.0 + 7.0 * x(f) as f64;
        let n = y.len() as f64;
        for (i, y) in y.iter_mut().enumerate() {
            *y = (1.0 - 2.0 * (r * i as f64 / n).fract()) as f32;
        }
    })
}

fn clip() -> Table {
    Table::from_cycles(FRAMES, 16384, |f, y| {
        let g = 16f32.powf(x(f));
        let n = y.len() as f32;
        for (i, y) in y.iter_mut().enumerate() {
            let t = i as f32 / n;
            *y = 0.5 * (g * (TAU * t).sin()).tanh() + 0.5 * (g * (1.0 - 2.0 * t)).clamp(-1.0, 1.0);
        }
    })
}

#[cfg(test)]
mod tests;
