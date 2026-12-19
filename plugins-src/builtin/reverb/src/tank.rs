//! `algo: plate`・`algo: hall` の本体 (docs/node_graph.md 段 7)。入力の左右を別々の残響 (長さを少しずらした 2 つ) に
//! 通して定位を保ち、初期反射 (左右で別のタップ) を足す。plate は Dattorro のプレート、hall は 8 本の FDN (アダマール行列)。
//! 計算はサンプルごとに状態を進めるだけなので、ブロックの大きさに依らず同じ出力になる。

use ibgm_dsp::flush;
use std::f32::consts::TAU;

/// 遅れの線 (書いた順の環)。`read(d)` は d 回前に書いた値 (d = 1 が直前)
pub struct Line {
    buf: Vec<f32>,
    w: usize,
}

impl Line {
    pub fn new(n: usize) -> Line {
        Line {
            buf: vec![0.0; n + 3],
            w: 0,
        }
    }
    #[inline]
    pub fn read(&self, d: usize) -> f32 {
        let n = self.buf.len();
        self.buf[(self.w + n - d.min(n - 1)) % n]
    }
    /// 小数の遅れ (線形補間)
    #[inline]
    fn frac(&self, d: f32) -> f32 {
        let i = d as usize;
        let a = self.read(i);
        a + (self.read(i + 1) - a) * (d - i as f32)
    }
    #[inline]
    pub fn push(&mut self, x: f32) {
        self.buf[self.w] = x;
        self.w = (self.w + 1) % self.buf.len();
    }
}

/// オールパス (遅れ d、係数 g)
#[inline]
fn allpass(line: &mut Line, d: f32, g: f32, x: f32) -> f32 {
    let o = line.frac(d);
    let v = x + g * o;
    line.push(v);
    o - g * v
}

/// 曲の頭からのサンプル位置で決まる揺れ (0〜2)。`rate` は Hz
#[inline]
fn wobble(frame: u64, rate: f32, ph: f32, sr: f32) -> f32 {
    1.0 + (TAU * ((frame as f64 * rate as f64 / sr as f64) as f32 + ph).fract()).sin()
}

/// 1 サンプルぶんの係数 (`control` で作り、freeze の間はサンプルごとに混ぜる)
#[derive(Clone, Copy)]
pub struct Coef {
    /// 残響の長さ (RT60、秒)
    pub rt: f32,
    /// 帰還路のローパスの係数 (0 で素通し)
    pub damp: f32,
    /// 揺れの幅 (0〜1)
    pub modulation: f32,
    /// freeze の掛かり具合 (0〜1。1 で入力を止め、減衰と damp を外す)
    pub freeze: f32,
    /// シマーの割合 (0〜1。帰還路でずらした音を混ぜる割合、0 で混ぜない) と音程の比
    pub shimmer: f32,
    pub ratio: f32,
}

/// Dattorro のプレート (1 入力 2 出力。長さは 29761 Hz のときのサンプル数)
pub struct Plate {
    k: f32,
    bw: f32,
    ins: [Line; 4],
    /// 2 つの半分 (A = 4453 の側、B = 4217 の側) の [揺れるオールパス, 遅れ 1, オールパス, 遅れ 2]
    tank: [[Line; 4]; 2],
    lp: [f32; 2],
    /// 1 区間の平均の長さ (秒。減衰の係数を RT60 から出す)
    seg: f32,
    /// 減衰の係数 (`rt` の秒に合わせたもの)
    g: f32,
    rt: f32,
    sh: Shift,
}

const P_INS: [(f32, f32); 4] = [(142.0, 0.75), (107.0, 0.75), (379.0, 0.625), (277.0, 0.625)];
const P_TANK: [[f32; 4]; 2] = [
    [672.0, 4453.0, 1800.0, 3720.0],
    [908.0, 4217.0, 2656.0, 3163.0],
];
/// 揺れの幅 (29761 Hz のサンプル、片側) と速さ (Hz)
const P_EXC: f32 = 16.0;
const P_RATE: [f32; 2] = [0.5, 0.63];
/// 出力のタップ: (半分, 線 1・2・3, 位置, 符号)
const P_L: [(usize, usize, f32, f32); 7] = [
    (1, 1, 266.0, 1.0),
    (1, 1, 2974.0, 1.0),
    (1, 2, 1913.0, -1.0),
    (1, 3, 1996.0, 1.0),
    (0, 1, 1990.0, -1.0),
    (0, 2, 187.0, -1.0),
    (0, 3, 1066.0, -1.0),
];
const P_R: [(usize, usize, f32, f32); 7] = [
    (0, 1, 353.0, 1.0),
    (0, 1, 3627.0, 1.0),
    (0, 2, 1228.0, -1.0),
    (0, 3, 2673.0, 1.0),
    (1, 1, 2111.0, -1.0),
    (1, 2, 335.0, -1.0),
    (1, 3, 121.0, -1.0),
];

impl Plate {
    /// `stretch` は長さの倍率 (大きさ)
    pub fn new(sr: f32, stretch: f32) -> Plate {
        let k = sr / 29761.0 * stretch;
        let line = |n: f32| Line::new((n * k + P_EXC * k * 2.0) as usize + 2);
        let total: f32 = P_TANK.iter().flatten().sum();
        Plate {
            k,
            bw: 0.0,
            ins: P_INS.map(|(n, _)| line(n)),
            tank: P_TANK.map(|h| h.map(line)),
            lp: [0.0; 2],
            seg: total / 4.0 * k / sr,
            g: 0.0,
            rt: -1.0,
            sh: Shift::new(sr, 2),
        }
    }

    #[inline]
    pub fn tick(&mut self, x: f32, c: &Coef, frame: u64, sr: f32) -> (f32, f32) {
        let k = self.k;
        if c.rt != self.rt {
            self.rt = c.rt;
            self.g = 10f32.powf(-3.0 * self.seg / c.rt.max(0.05));
        }
        let mut g = self.g;
        let mut a = c.damp;
        if c.freeze > 0.0 {
            g += (1.0 - g) * c.freeze;
            a *= 1.0 - c.freeze;
        }
        // 入力の帯域 (0.9995) と拡散
        self.bw += (x - self.bw) * 0.9995;
        let mut v = self.bw;
        for (line, (n, gi)) in self.ins.iter_mut().zip(P_INS) {
            v = allpass(line, n * k, gi, v);
        }
        let mut fb = [
            self.tank[1][3].read((P_TANK[1][3] * k) as usize) * g,
            self.tank[0][3].read((P_TANK[0][3] * k) as usize) * g,
        ];
        let taps = self.sh.taps(c);
        for (h, f) in fb.iter_mut().enumerate() {
            *f = self.sh.run(h, *f, taps, c);
        }
        for h in 0..2 {
            let [n0, n1, n2, _] = P_TANK[h].map(|n| n * k);
            let t = &mut self.tank[h];
            let exc = P_EXC * k * c.modulation * wobble(frame, P_RATE[h], h as f32 * 0.25, sr);
            let y = allpass(&mut t[0], n0 - exc, -0.7, v + fb[h]);
            let o1 = t[1].read(n1 as usize);
            t[1].push(y);
            self.lp[h] = o1 * (1.0 - a) + self.lp[h] * a;
            let y = allpass(&mut t[2], n2, 0.5, self.lp[h] * g);
            t[3].push(y);
        }
        let out = |taps: &[(usize, usize, f32, f32); 7]| {
            taps.iter()
                .map(|&(h, l, d, s)| s * self.tank[h][l].read((d * k) as usize))
                .sum::<f32>()
                * 0.6
        };
        (out(&P_L), out(&P_R))
    }
}

/// 8 本の FDN (1 入力 2 出力)。入力は 4 段のオールパスで拡散し、帰還路にローパス (高い所ほど早く減る) と揺れ
pub struct Fdn {
    diff: [Line; 4],
    dlen: [f32; 4],
    lines: [Line; 8],
    len: [f32; 8],
    lp: [f32; 8],
    sr: f32,
    /// 線ごとの減衰 (`rt` の秒に合わせたもの)
    g: [f32; 8],
    rt: f32,
    sh: Shift,
}

/// 線の長さ (ms) と、入力の拡散の長さ (ms)
const F_LEN: [f32; 8] = [31.3, 37.9, 43.1, 47.9, 53.3, 59.7, 67.1, 73.9];
const F_DIFF: [f32; 4] = [4.1, 5.9, 8.3, 11.7];
/// 揺れの幅 (44.1 kHz のサンプル、片側)
const F_EXC: f32 = 8.0;
/// 左右の出力の符号 (互いに直交)
const F_L: [f32; 8] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
const F_R: [f32; 8] = [1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0];

impl Fdn {
    pub fn new(sr: f32, stretch: f32) -> Fdn {
        let ms = |x: f32| x * 0.001 * sr * stretch;
        let exc = F_EXC * sr / 44100.0;
        Fdn {
            diff: F_DIFF.map(|x| Line::new(ms(x) as usize + 2)),
            dlen: F_DIFF.map(ms),
            lines: F_LEN.map(|x| Line::new((ms(x) + exc * 2.0) as usize + 2)),
            len: F_LEN.map(ms),
            lp: [0.0; 8],
            sr,
            g: [0.0; 8],
            rt: -1.0,
            sh: Shift::new(sr, 4),
        }
    }

    #[inline]
    pub fn tick(&mut self, x: f32, c: &Coef, frame: u64) -> (f32, f32) {
        let sr = self.sr;
        if c.rt != self.rt {
            self.rt = c.rt;
            for (g, n) in self.g.iter_mut().zip(self.len) {
                *g = 10f32.powf(-3.0 * n / (sr * c.rt.max(0.05)));
            }
        }
        let mut v = x;
        for (line, d) in self.diff.iter_mut().zip(self.dlen) {
            v = allpass(line, d, 0.6, v);
        }
        let exc = F_EXC * sr / 44100.0 * c.modulation;
        let mut o = [0.0f32; 8];
        for (i, oi) in o.iter_mut().enumerate() {
            let m = if exc > 0.0 {
                exc * wobble(frame, 0.2 + 0.11 * i as f32, i as f32 / 8.0, sr)
            } else {
                0.0
            };
            *oi = self.lines[i].frac(self.len[i] - m);
        }
        let (mut l, mut r) = (0.0, 0.0);
        let mut s = [0.0f32; 8];
        for i in 0..8 {
            l += o[i] * F_L[i];
            r += o[i] * F_R[i];
            let mut g = self.g[i];
            let mut a = c.damp;
            if c.freeze > 0.0 {
                g += (1.0 - g) * c.freeze;
                a *= 1.0 - c.freeze;
            }
            self.lp[i] = o[i] * (1.0 - a) + self.lp[i] * a;
            s[i] = self.lp[i] * g;
        }
        let taps = self.sh.taps(c);
        // ずらすのは 8 本のうち 4 本 (アダマールで全部の線へ混ざる)。8 本全部だと線が短い (31〜74 ms) ぶん
        // 1 秒に何度も上へ移り、元の高さが残らない (shimmer 0.5 で尾の 880 Hz が 440 Hz と同じ大きさ)
        for (i, v) in s.iter_mut().take(4).enumerate() {
            *v = self.sh.run(i, *v, taps, c);
        }
        // アダマール (8 次、正規化)
        let mut h = 1;
        while h < 8 {
            for i in (0..8).step_by(h * 2) {
                for j in i..i + h {
                    (s[j], s[j + h]) = (s[j] + s[j + h], s[j] - s[j + h]);
                }
            }
            h *= 2;
        }
        let n = 8f32.sqrt().recip();
        for i in 0..8 {
            self.lines[i].push(s[i] * n + v * F_R[(i + 3) % 8]);
        }
        (l * n, r * n)
    }
}

/// 初期反射: 左右で別のタップ (ms, 量, 反対側から取るか)。時間は `stretch` 倍
pub struct Early {
    buf: [Line; 2],
    taps: [[(f32, f32, bool); 8]; 2],
}

const E_TAPS: [[(f32, f32, bool); 8]; 2] = [
    [
        (4.3, 0.84, false),
        (7.9, -0.71, true),
        (11.3, 0.65, false),
        (16.1, 0.55, true),
        (21.7, -0.47, false),
        (27.9, 0.40, true),
        (34.1, 0.33, false),
        (43.7, -0.27, false),
    ],
    [
        (5.1, 0.84, false),
        (8.7, -0.71, true),
        (12.4, 0.65, false),
        (15.2, 0.55, true),
        (23.3, -0.47, false),
        (26.6, 0.40, true),
        (36.9, 0.33, false),
        (41.2, -0.27, false),
    ],
];

impl Early {
    pub fn new(sr: f32, stretch: f32) -> Early {
        let n = (50.0 * 0.001 * sr * stretch) as usize + 2;
        let norm = E_TAPS[0]
            .iter()
            .map(|t| t.1 * t.1)
            .sum::<f32>()
            .sqrt()
            .recip();
        Early {
            buf: [Line::new(n), Line::new(n)],
            taps: E_TAPS.map(|ch| ch.map(|(ms, g, x)| (ms * 0.001 * sr * stretch, g * norm, x))),
        }
    }

    #[inline]
    pub fn tick(&mut self, l: f32, r: f32) -> (f32, f32) {
        self.buf[0].push(l);
        self.buf[1].push(r);
        let out = |ch: usize| {
            self.taps[ch]
                .iter()
                .map(|&(d, g, x)| g * self.buf[ch ^ x as usize].read(d as usize))
                .sum::<f32>()
        };
        (out(0), out(1))
    }
}

/// 後部残響の種類
pub enum Tank {
    Plate(Plate),
    Hall(Fdn),
}

impl Tank {
    #[inline]
    fn tick(&mut self, x: f32, c: &Coef, frame: u64, sr: f32) -> (f32, f32) {
        match self {
            Tank::Plate(p) => p.tick(x, c, frame, sr),
            Tank::Hall(f) => f.tick(x, c, frame),
        }
    }
}

/// 左右の入力を別々の残響に通して定位を保つ: 左の出力 = 左の残響の左 + 右の残響の左 × [`CROSS`]
const CROSS: f32 = 0.3;

/// 左右の残響と初期反射の組 (入力は前処理 (プリディレイ・ローカット・ハイカット) の後)
pub struct Space {
    tanks: [Tank; 2],
    early: Early,
    /// 出力の大きさ (Freeverb と同じ mix で同じくらいの残響の大きさ。`level_matches_freeverb`)
    gain: f32,
}

impl Space {
    pub fn new(hall: bool, sr: f32, size: f32) -> Space {
        // 2 つ目は長さを少しずらして、真ん中の音でも左右の尾が揃わない (広がる) ようにする
        let make = |s: f32| {
            if hall {
                Tank::Hall(Fdn::new(sr, (0.7 + 0.6 * size) * s))
            } else {
                Tank::Plate(Plate::new(sr, (0.6 + 0.6 * size) * s))
            }
        };
        Space {
            tanks: [make(1.0), make(1.031)],
            early: Early::new(sr, if hall { 1.0 } else { 0.5 } + size * 0.5),
            gain: if hall { HALL_GAIN } else { PLATE_GAIN },
        }
    }

    /// 大きさ (size 0〜1) → RT60 (秒): plate 0.1 + 2.8·size^1.2 (0.1〜2.9)、hall 0.1 + 5.6·size^1.2 (0.1〜5.7)。
    /// size 0 で尾がすぐ消える (ギャップの間に size を 0 へ下げるオートメーションで尾を切る)
    pub fn rt(hall: bool, size: f32) -> f32 {
        let s = size.clamp(0.0, 1.0).powf(1.2);
        if hall { 0.1 + 5.6 * s } else { 0.1 + 2.8 * s }
    }

    /// `early` は初期反射の量 (0〜1)
    #[inline]
    pub fn tick(
        &mut self,
        l: f32,
        r: f32,
        c: &Coef,
        early: f32,
        frame: u64,
        sr: f32,
    ) -> (f32, f32) {
        let z = 1.0 - c.freeze;
        let (el, er) = if early > 0.0 {
            let (a, b) = self.early.tick(l * z, r * z);
            (a * early, b * early)
        } else {
            (0.0, 0.0)
        };
        let (ll, lr) = self.tanks[0].tick(l * z, c, frame, sr);
        let (rl, rr) = self.tanks[1].tick(r * z, c, frame, sr);
        (
            (ll + rl * CROSS + el) * self.gain,
            (rr + lr * CROSS + er) * self.gain,
        )
    }
}

/// 出力の大きさ (`level_matches_freeverb` で合わせた)
const PLATE_GAIN: f32 = 2.79;
const HALL_GAIN: f32 = 2.4;

/// シマー: 帰還路の線に、音程をずらした音を混ぜる。遅れの線を 2 つの読み出しで読み、遅れを一定の速さで縮めて (ドップラー)
/// 音程を上げる。読み出しは半周期ずらし、三角窓で交差フェード (窓の和が 1)。ずらした音には [`SH_TONE`] Hz の 1 次ローパス
/// (回るたびに上へ積もる高域と線形補間の荒れを抑える) と [`SH_LOW`] Hz の 1 次ハイパス
pub struct Shift {
    n: f32,
    ph: f32,
    a: f32,
    hp: f32,
    /// 線ごとの (遅れの線, ローパスの状態, ハイパスの [x1, y1])
    lines: Vec<(Line, f32, [f32; 2])>,
}

/// 窓の長さ (秒)。資料の粒 50〜100 ms の真ん中 (docs/space_fx_plan.md 4.1 の 4096 サンプル @48 kHz ≒ 85 ms)
const SH_WINDOW: f32 = 0.08;
/// 三角窓の交差フェードの大きさの補い。2 つの読み出しが非相関 (残響の尾) なら窓の 2 乗の和の平均は 2/3 なので、
/// √(3/2) 倍で平均の大きさを揃える (補わないと 1 周ごとに 1.8 dB 減り、シマーを掛けるほど尾が短くなる)。
/// 2 つの読み出しが揃う成分では 1 周で最大 √(3/2) 倍になるが、ずらした音は 1 周ごとに上の音程へ移り、ローパスと damp で減るので積もらない。
/// 揃ったまま動かない直流と低い所は [`SH_LOW`] で切り、shift は 1 半音以上の上向きだけにする (`sustains_without_growth` で確かめた)
const SH_GAIN: f32 = 1.224_744_9;
/// ずらした音のローパス (Hz)
const SH_TONE: f32 = 9000.0;
/// ずらした音のハイパス (Hz)
const SH_LOW: f32 = 100.0;

impl Shift {
    pub fn new(sr: f32, count: usize) -> Shift {
        let n = SH_WINDOW * sr;
        Shift {
            n,
            ph: 0.0,
            a: (-TAU * SH_TONE / sr).exp(),
            hp: (-TAU * SH_LOW / sr).exp(),
            lines: (0..count)
                .map(|_| (Line::new(n as usize + 4), 0.0, [0.0; 2]))
                .collect(),
        }
    }

    /// `c.shimmer` > 0 なら窓の位相を 1 サンプル進め、2 つの読み出しの (遅れ, 窓) を返す (ratio > 1 で上げる)
    #[inline]
    fn taps(&mut self, c: &Coef) -> Option<[(f32, f32); 2]> {
        (c.shimmer > 0.0).then(|| {
            self.ph = (self.ph + (c.ratio - 1.0) / self.n).rem_euclid(1.0);
            [self.ph, (self.ph + 0.5).fract()]
                .map(|p| (1.0 + self.n * (1.0 - p), 1.0 - (2.0 * p - 1.0).abs()))
        })
    }

    /// 線 i に x を書き、taps があればずらした音を `c.shimmer` の割合で混ぜて返す (無ければ x のまま)
    #[inline]
    fn run(&mut self, i: usize, x: f32, taps: Option<[(f32, f32); 2]>, c: &Coef) -> f32 {
        let (line, lp, [x1, y1]) = &mut self.lines[i];
        line.push(x);
        let Some(taps) = taps else { return x };
        let s: f32 = taps.iter().map(|&(d, w)| line.frac(d) * w).sum::<f32>() * SH_GAIN;
        *lp = s + (*lp - s) * self.a;
        *y1 = flush(self.hp * (*y1 + *lp - *x1));
        *x1 = *lp;
        x + (*y1 - x) * c.shimmer
    }
}
