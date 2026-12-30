//! 物理モデルのピアノ (`type: piano`。docs/physical_piano.md)。弦の振動をモード (部分音) の和で解く ([`modal`])。
//! ここにはハンマー (非線形のばね)・弦の定数・響板・ペダルの共鳴を置く。
//! 単位は SI (力 N、速度 m/s、長さ m)。出典と推測の区別は文書に書く。

mod modal;

use ibgm_dsp::hash_unit;
use ibgm_sdk::{Ctx, Instrument, InstrumentKind, Param, ParamDesc, ParamMap, Registry};
use modal::Strings;
use std::f32::consts::{PI, TAU};

pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_instrument(&Kind)
}

ibgm_sdk::export_plugin!(register);

const PARAMS: &[ParamDesc] = &[
    // 右のペダル: 0.5 以上で踏む (ダンパーが上がり、ほかの弦も共鳴する)
    ParamDesc {
        name: "pedal",
        default: Param::Num(0.0),
    },
    ParamDesc {
        name: "voices",
        default: Param::Int(16),
    },
    // ダンパーが触れている弦の減衰 (1/s)。既定より大きいと、響板と、ダンパーの無い高い音も同じ速さで止める (リリースカット)
    ParamDesc {
        name: "damper",
        default: Param::Num(DAMPER),
    },
    // 煌びやかさ (0〜1): フェルトを硬くし (整音)、響板の高い音の効率を上げる。大きさは揃える。既定の 0 で前の音のまま
    ParamDesc {
        name: "bright",
        default: Param::Num(0.0),
    },
];

/// ハンマーが当たる位置 (弦の長さに対する割合)。A4 まで一定で、C8 の 0.06 へ下がる
const STRIKE: f32 = 0.12;
const STRIKE_TOP: f32 = 0.06;
/// 弦が響板へ逃がす減衰 (1/s)。C2 から上で一定、下は音の高さに比例
const DRAIN: f32 = 1.5;
/// 同じ音の弦のずれ (Hz と、低い音での上限のセント) と、弦ごとの割合
const DETUNE_HZ: f32 = 0.045;
const DETUNE_CENTS: f32 = 1.0;
const DETUNE: [f32; 3] = [0.0, -1.0, 1.25];
/// フェルトの緩和時間 (実測の式) に掛ける割合。1 だと高い音で、強く打っても明るくならない鍵が残る
const FELT_LAG: f64 = 0.3;
/// `bright` 1 でのフェルトの硬さの倍率
const BRIGHT_FELT: f64 = 3.0;
/// `bright` 1 で響板が `AIR_HZ` より上を余計に放つ量 (dB) と、全体を下げて大きさを揃える量 (dB)
const BRIGHT_AIR: f32 = 6.0;
const BRIGHT_TRIM: f32 = 1.5;
const AIR_HZ: f32 = 2000.0;
/// ダンパーが触れている弦の減衰 (1/s) の既定
const DAMPER: f32 = 40.0;
/// ダンパーの無い高い音 (この番号から上。F#6)
const UNDAMPED: f32 = 90.0;
/// 駒の力 (N) → 出力
const GAIN: f32 = 0.03;
/// この大きさ (N) を下回った声は止める
const SILENT: f32 = 1e-3;

/// (MIDI 番号, 1 本の弦の特性インピーダンス Z = √(張力 × 線密度) kg/s, 非調和性 B)。
/// INRIA RT-0425 の付録 A (C1〜C7 と B7) の張力・直径・密度・長さから計算した値
const STRINGS: [(f32, f32, f32); 8] = [
    (24.0, 13.08, 6.77e-5),
    (36.0, 4.357, 5.09e-5),
    (48.0, 2.300, 1.039e-4),
    (60.0, 2.150, 3.134e-4),
    (72.0, 1.931, 8.97e-4),
    (84.0, 1.847, 2.73e-3),
    (96.0, 1.689, 7.72e-3),
    (107.0, 1.415, 1.876e-2),
];

/// 1 つの音の弦とハンマーの定数
#[derive(Clone, Copy)]
struct Note {
    sr: f32,
    /// 曲げの剛性が無いときの基音 (Hz)。1 本目の部分音 f0・√(1+B) が平均律の音程になる
    f0: f32,
    b: f32,
    /// 弦の本数と、1 本の特性インピーダンス
    n: usize,
    z: f32,
    /// 弦の減衰 σ(ω) = b1 + eta・ω² (1/s)
    b1: f32,
    eta: f32,
    /// 揃って揺れる弦が響板へ逃がす減衰 (1/s) と、弦のずれの単位 (セント)
    drain: f32,
    detune: f32,
    /// ハンマーが当たる位置
    strike: f32,
    /// ハンマー: 質量 (kg)・硬さ (N/m^p)・指数・緩和時間 (s)
    mass: f64,
    k: f64,
    p: f64,
    lag: f64,
}

impl Note {
    fn new(midi: f32, sr: f32) -> Note {
        let s = &STRINGS;
        let j = s[1..7].iter().take_while(|a| a.0 <= midi).count();
        let (a, c) = (s[j], s[j + 1]);
        let t = ((midi - a.0) / (c.0 - a.0)).max(0.0);
        let mix = |a: f32, c: f32| a * (c / a).powf(t);
        let (z, b) = (mix(a.1, c.1), mix(a.2, c.2));
        // 1 本しかない最低音は、弦の縦と横の揺れ (偏波) を半分ずつの 2 本で代用する (2 段の減衰のため)
        let (n, z) = match midi {
            m if m < 31.0 => (2, z * 0.5),
            m if m < 49.0 => (2, z),
            _ => (3, z),
        };
        let f1 = 440.0 * 2f32.powf((midi - 69.0) / 12.0);
        // 鍵の番号 (A0 = 1)。eta の式は RT-0425
        let i = (midi - 20.0).clamp(1.0, 88.0);
        let q = i as f64;
        // Stulov の実測の式 (縮みは mm)
        let p = 3.7 + 0.015 * q;
        Note {
            sr,
            f0: f1 / (1.0 + b).sqrt(),
            b,
            n,
            z,
            b1: 0.5 * (f1 / 261.6).powf(0.3),
            eta: 2.78e-11 * i + 1.5274e-9,
            drain: DRAIN * (f1 / 65.4).min(1.0),
            detune: DETUNE_CENTS.min(1200.0 * (1.0 + DETUNE_HZ / f1).log2()),
            strike: STRIKE * (STRIKE_TOP / STRIKE).powf(((midi - 69.0) / 39.0).clamp(0.0, 1.0)),
            mass: 0.011 - 7.3e-3 * ((q - 14.0) / 74.0).max(0.0),
            k: 183.0 * (0.045 * q).exp() * 1000f64.powf(p),
            p,
            lag: FELT_LAG * 1e-6 * (248.0 + 1.83 * q - 5.5e-2 * q * q).max(0.0),
        }
    }

    /// n 番目の部分音 (Hz)。連続の値でもよい
    fn partial(&self, n: f32) -> f32 {
        n * self.f0 * (1.0 + self.b * n * n).sqrt()
    }

    fn sigma(&self, hz: f32) -> f32 {
        self.b1 + self.eta * (TAU * hz).powi(2)
    }
}

/// ハンマーのフェルト F = K・(ξ^p + lag・d(ξ^p)/dt) (ξ は縮み、prev は 1 サンプル前の値)。力と縮みを返す。
/// 力で縮みが戻る分 (give) も同じサンプルの中で解くので、硬くても発散しない: ξ + give・F(ξ) = gap を二分法で解く (左辺は単調)
fn felt(note: &Note, gap: f64, prev: f64, give: f64) -> (f64, f64) {
    if gap <= 0.0 {
        return (0.0, 0.0);
    }
    let force = |x: f64| {
        let rate = (x - prev) * note.sr as f64 / x;
        note.k * x.powf(note.p) * (1.0 + note.lag * note.p * rate).max(0.0)
    };
    let (mut lo, mut hi) = (0.0, gap);
    for _ in 0..40 {
        let x = 0.5 * (lo + hi);
        if x + give * force(x) < gap {
            lo = x
        } else {
            hi = x
        }
    }
    (force(lo), lo)
}

struct Voice {
    id: u32,
    midi: f32,
    age: u64,
    note: Note,
    strings: Strings,
    /// ハンマーの位置・速度と、残りの時間 (サンプル。0 で離れたまま)
    y: f64,
    v: f64,
    /// フェルトの縮み (m)
    squeeze: f64,
    left: u32,
    held: bool,
    on: bool,
    /// 駒の力の包絡 (止めてよいかの判定)
    env: f32,
}

impl Voice {
    /// damp は弦に掛ける 1 サンプルの減衰 (1 で無し)
    fn step(&mut self, damp: f32) -> f32 {
        let mut f = 0.0;
        if self.left > 0 {
            self.left -= 1;
            let dt = 1.0 / self.note.sr as f64;
            let y = self.y + self.v * dt;
            let gap = y - self.strings.free();
            let give = self.strings.give() + dt * dt / self.note.mass;
            (f, self.squeeze) = felt(&self.note, gap, self.squeeze, give);
            self.v -= f * dt / self.note.mass;
            self.y += self.v * dt;
            // 2 mm 離れたら戻らない (キャッチャーが受ける)
            if gap < -2e-3 {
                self.left = 0;
            }
        }
        let y = self.strings.step(f as f32, damp);
        self.env = (self.env * 0.9995).max(y.abs());
        y
    }
}

/// 消えた振動を 0 にする。非正規化数まで減ると、FTZ の無いブラウザで計算が桁違いに遅くなるため (聞こえる大きさの和は変わらない)。
/// 全部 0 なら true
fn flush(x: &mut [[f32; 8]]) -> bool {
    let mut still = true;
    for x in x.iter_mut().flatten() {
        if x.abs() < 1e-15 {
            *x = 0.0;
        }
        still &= *x == 0.0;
    }
    still
}

/// (周波数 Hz, 減衰 1/s, 入力の強さ, 左右の音量)
type Mode = (f32, f32, f32, [f32; 2]);

/// 減衰する正弦波の束 (響板のモードと、ペダルで共鳴する弦)
#[derive(Default)]
struct Bank {
    re: Vec<[f32; 8]>,
    im: Vec<[f32; 8]>,
    cr: Vec<[f32; 8]>,
    ci: Vec<[f32; 8]>,
    /// 入力から除く分 (1 サンプルだけ)・入力の強さ・左右の音量
    off: Vec<[f32; 8]>,
    g: Vec<[f32; 8]>,
    w: [Vec<[f32; 8]>; 2],
}

impl Bank {
    fn new(modes: &[Mode], sr: f32) -> Bank {
        let col = |f: &dyn Fn(&Mode) -> f32| -> Vec<[f32; 8]> {
            modes
                .chunks(8)
                .map(|c| std::array::from_fn(|i| c.get(i).map_or(0.0, f)))
                .collect()
        };
        let zero = vec![[0.0; 8]; modes.len().div_ceil(8)];
        Bank {
            re: zero.clone(),
            im: zero.clone(),
            off: zero,
            cr: col(&|m| (-m.1 / sr).exp() * (TAU * m.0 / sr).cos()),
            ci: col(&|m| (-m.1 / sr).exp() * (TAU * m.0 / sr).sin()),
            g: col(&|m| m.2),
            w: [col(&|m| m.3[0]), col(&|m| m.3[1])],
        }
    }

    /// damp は全部に掛ける減衰 (1 で無し)
    #[cfg_attr(target_arch = "wasm32", target_feature(enable = "simd128"))]
    fn step(&mut self, x: f32, damp: f32) -> [f32; 2] {
        let (mut l, mut r) = ([0f32; 8], [0f32; 8]);
        for q in 0..self.re.len() {
            let (re, im) = (&mut self.re[q], &mut self.im[q]);
            let (cr, ci, g) = (&self.cr[q], &self.ci[q], &self.g[q]);
            let off = std::mem::take(&mut self.off[q]);
            let (wl, wr) = (&self.w[0][q], &self.w[1][q]);
            for i in 0..8 {
                let a = (re[i] * cr[i] - im[i] * ci[i]) * damp + g[i] * (x - off[i]);
                let b = (re[i] * ci[i] + im[i] * cr[i]) * damp;
                (re[i], im[i]) = (a, b);
                l[i] += a * wl[i];
                r[i] += a * wr[i];
            }
        }
        [l.iter().sum(), r.iter().sum()]
    }

    /// 消えた分を 0 にする。全部消えていれば true
    fn flush(&mut self) -> bool {
        flush(&mut self.re) & flush(&mut self.im)
    }

    /// `step` で入る x を、i 番目からの `SYMPATHY` 個にだけ先に打ち消しておく
    fn undo(&mut self, i: usize, x: f32) {
        for i in i..i + SYMPATHY {
            self.off[i / 8][i % 8] += x;
        }
    }
}

/// 響板のモードの数・密度 (1/Hz)・損失係数。いちばん低いモードは 55 Hz で、上の端は約 1.2 kHz
const BOARD_MODES: usize = 64;
const BOARD_DENSITY: f32 = 0.055;
const BOARD_LOSS: f32 = 0.02;
/// モードの和の強さ (そのまま通す道に対する比)
const BOARD_MODAL: f32 = 0.35;

/// 響板の低い側のモード (木の箱の鳴り)。弦の力をそのまま通す道に足す
fn soundboard(sr: f32) -> Bank {
    let modes: Vec<_> = (0..BOARD_MODES)
        .map(|k| {
            let r = |s: u32| hash_unit(k as u32 * 2 + s);
            let hz = 55.0 + (k as f32 + 0.4 * r(0)) / BOARD_DENSITY;
            let sigma = BOARD_LOSS * PI * hz;
            // 平均の強さが 1 になる入力 (密度 n のモードの和の 2 乗平均 = n・g²/(2σ))
            let g = (2.0 * sigma / BOARD_DENSITY).sqrt() / sr;
            // 符号を交互にすると、山と山の間が打ち消し合わない
            let sign = if k % 2 == 0 {
                BOARD_MODAL
            } else {
                -BOARD_MODAL
            };
            let pan = 0.4 * r(1);
            (hz, sigma, g * sign, [1.0 - pan, 1.0 + pan])
        })
        .collect();
    Bank::new(&modes, sr)
}

/// 共鳴を解く弦 1 つの部分音の数
const SYMPATHY: usize = 3;
/// 共鳴の強さに掛ける割合。1 だと、一方通行のため打った音から余計に引き、踏むと頭が小さくなって後が膨らむ
const SYMPATHY_GAIN: f32 = 0.2;

/// ペダルを踏んだときに共鳴する弦 (A0〜C8 の低い部分音。鍵ごとに `SYMPATHY` 個ずつ並べる)。
/// 駒が動いた分だけ弦の力が減る (入力は負)。強さは同じ音の弦の結合と同じ `drain` ([`SYMPATHY_GAIN`] 倍) で、実数の信号で動かすので 2 倍にする。
/// ponytail: 弦 → 共鳴の一方通行。双方向にするなら声の側にも同じ力を返す
fn sympathy(sr: f32) -> Bank {
    let mut modes = vec![];
    for midi in 21..=108 {
        let n = Note::new(midi as f32, sr);
        for k in 1..=SYMPATHY {
            let hz = n.partial(k as f32);
            modes.push((
                hz,
                n.sigma(hz) + n.drain,
                -2.0 * SYMPATHY_GAIN * n.drain / sr,
                [1.0; 2],
            ));
        }
    }
    Bank::new(&modes, sr)
}

/// `bright` での (全体の倍率, `AIR_HZ` より上に足す割合)
fn tilt(bright: f32) -> [f32; 2] {
    let gain = |db: f32| 10f32.powf(bright * db / 20.0);
    [gain(-BRIGHT_TRIM), gain(BRIGHT_AIR) - 1.0]
}

pub struct Kind;

impl InstrumentKind for Kind {
    fn name(&self) -> &str {
        "piano"
    }
    fn params(&self) -> &[ParamDesc] {
        PARAMS
    }
    fn create(&self, p: &ParamMap, sr: f32, _: u32) -> Result<Box<dyn Instrument>, String> {
        let voices = p.int("voices")?;
        if !(1..=64).contains(&voices) {
            return Err(format!("voices は 1〜64 ({voices})"));
        }
        let pedal = p.num("pedal")?;
        let damper = p.num("damper")?;
        if damper.is_nan() || damper < 0.0 {
            return Err(format!("damper は 0 以上 ({damper})"));
        }
        let bright = p.num("bright")?;
        if !(0.0..=1.0).contains(&bright) {
            return Err(format!("bright は 0〜1 ({bright})"));
        }
        Ok(Box::new(Piano {
            sr,
            max: voices as usize,
            voices: vec![],
            age: 0,
            pedal,
            damper,
            bright,
            tilt: tilt(bright),
            low: 0.0,
            down: pedal >= 0.5,
            board: soundboard(sr),
            strings: sympathy(sr),
            ringing: 0.0,
            still: true,
        }))
    }
}

struct Piano {
    sr: f32,
    max: usize,
    voices: Vec<Voice>,
    age: u64,
    /// `set` の値と、次の `control` から効く状態
    pedal: f32,
    down: bool,
    /// ダンパーの減衰 (1/s)
    damper: f32,
    bright: f32,
    /// [`tilt`] の値 (`bright` に少しずつ寄せる) と、`AIR_HZ` より下の成分 (1 次の低域通過)
    tilt: [f32; 2],
    low: f32,
    board: Bank,
    strings: Bank,
    /// 共鳴の弦の包絡 (0 なら計算しない)
    ringing: f32,
    /// 響板が止まっている (弦の力も無ければ、出力は 0)
    still: bool,
}

impl Instrument for Piano {
    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, _: bool, _: u32) {
        let midi = midi.unwrap_or(60.0).clamp(21.0, 108.0);
        self.age += 1;
        // 同じ鍵なら同じ弦をもう一度打つ。無ければ空き、それも無ければ離した声・古い声の順に奪う
        // ponytail: 奪うと前の音は切れる。声の数を増やせば避けられる
        let i = match self.voices.iter().position(|v| v.on && v.midi == midi) {
            Some(i) => i,
            None => {
                let note = Note::new(midi, self.sr);
                let v = Voice {
                    id,
                    midi,
                    age: 0,
                    note,
                    strings: Strings::new(&note),
                    y: 0.0,
                    v: 0.0,
                    squeeze: 0.0,
                    left: 0,
                    held: true,
                    on: true,
                    env: 0.0,
                };
                if self.voices.len() < self.max {
                    self.voices.push(v);
                    self.voices.len() - 1
                } else {
                    let i = (0..self.max)
                        .min_by_key(|i| {
                            let v = &self.voices[*i];
                            (v.on, v.held, v.age)
                        })
                        .unwrap_or(0);
                    self.voices[i] = v;
                    i
                }
            }
        };
        let v = &mut self.voices[i];
        v.note.k = Note::new(midi, self.sr).k * BRIGHT_FELT.powf(self.bright as f64);
        (v.id, v.age, v.held) = (id, self.age, true);
        (v.y, v.squeeze) = (v.strings.strike(), 0.0);
        // ハンマーの速度: ベロシティ 0〜1 で 0.5〜5 m/s
        v.v = 0.5 * 10f64.powf(vel.clamp(0.0, 1.0) as f64);
        v.left = (0.03 * self.sr) as u32;
    }

    fn note_off(&mut self, id: u32) {
        for v in self.voices.iter_mut().filter(|v| v.id == id) {
            v.held = false;
        }
    }

    fn set(&mut self, index: usize, v: f32) {
        match index {
            0 => self.pedal = v,
            2 => self.damper = v.max(0.0),
            3 => self.bright = v.clamp(0.0, 1.0),
            _ => {}
        }
    }

    fn control(&mut self, _: &Ctx) {
        self.down = self.pedal >= 0.5;
        if self.ringing < SILENT {
            self.ringing = 0.0;
        }
        for v in self.voices.iter_mut().filter(|v| v.on && v.left == 0) {
            v.strings.prune();
            v.on = v.env > SILENT;
        }
        // オートメーションで変えても段差が出ないよう少しずつ (最後はちょうどの値に揃える)
        let to = tilt(self.bright);
        for (x, to) in self.tilt.iter_mut().zip(to) {
            *x += 0.1 * (to - *x);
            if (to - *x).abs() < 1e-4 {
                *x = to;
            }
        }
        if self.low.abs() < 1e-15 {
            self.low = 0.0;
        }
        self.still = self.board.flush() && self.low == 0.0;
        if self.down {
            self.strings.flush();
        }
    }

    fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        let quiet = !self.down && self.ringing == 0.0 && self.voices.iter().all(|v| !v.on);
        if quiet && self.still {
            l.fill(0.0);
            r.fill(0.0);
            return;
        }
        let off = (-self.damper / self.sr).exp();
        let cut = self.damper > DAMPER;
        // 切るときは、鍵を全部離したら響板の鳴りも止める
        let board = match cut && !self.down && self.voices.iter().all(|v| !(v.on && v.held)) {
            true => off,
            false => 1.0,
        };
        let (smooth, [level, air]) = (1.0 - (-TAU * AIR_HZ / self.sr).exp(), self.tilt);
        for (l, r) in l.iter_mut().zip(r) {
            let mut x = 0.0;
            for v in self.voices.iter_mut().filter(|v| v.on) {
                let damped = !v.held && !self.down && (v.midi < UNDAMPED || cut);
                let y = v.step(if damped { off } else { 1.0 });
                x += y;
                if self.down {
                    // 自分の弦は声の側で解いているので、共鳴には数えない
                    self.strings.undo((v.midi - 21.0) as usize * SYMPATHY, y);
                }
            }
            if self.down || self.ringing > 0.0 {
                let (g, damp) = if self.down { (x, 1.0) } else { (0.0, off) };
                let y = self.strings.step(g, damp)[0];
                self.ringing = (self.ringing * 0.9995).max(y.abs());
                x += y;
            }
            let b = self.board.step(x, board);
            self.low += smooth * (x - self.low);
            x += air * (x - self.low);
            *l = (x + b[0]) * level * GAIN;
            *r = (x + b[1]) * level * GAIN;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ハンマーが弦に触れている時間 (ms。最初に触れてから最後に離れるまで)
    fn contact(midi: f32, v: f64) -> f64 {
        let note = Note::new(midi, 48000.0);
        let mut x = Voice {
            id: 0,
            midi,
            age: 0,
            note,
            strings: Strings::new(&note),
            y: 0.0,
            v,
            squeeze: 0.0,
            left: 1440,
            held: true,
            on: true,
            env: 0.0,
        };
        let mut last = 0;
        for i in 1..1440 {
            let before = x.v;
            x.step(1.0);
            if x.v != before {
                last = i;
            }
        }
        last as f64 / 48.0
    }

    /// 触れている時間が、低い音ほど・弱いほど長い (実測: 低音で約 4 ms、最高音で 1 ms 未満。KTH の講義)
    #[test]
    fn contact_time() {
        {
            let t = |m: f32| [1.0, 2.5, 5.0].map(|v| contact(m, v));
            let all = [24.0, 60.0, 84.0, 105.0].map(t);
            println!("接触 ms (1 / 2.5 / 5 m/s) C1・C4・C6・A7: {all:.2?}");
            assert!(all.iter().all(|a| a[0] > a[2]), "{all:?}");
            assert!(
                (2.0..8.0).contains(&all[0][1]) && all[3][1] < 1.5,
                "{all:?}"
            );
        }
    }
}
