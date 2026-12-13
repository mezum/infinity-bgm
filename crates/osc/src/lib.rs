//! 組み込みのオシレータ 10 種 (docs/plugins.md 3.2.1、段 3)。第三者のプラグインと同じく `ibgm-sdk` の trait で書く。
//!
//! 計算の順番は PCM を決めるので、変えると既存の曲の音が変わる (`scripts/baseline.sh` で確かめる)。

use ibgm_dsp::{rand, read_frac};
use ibgm_sdk::{MAX_UNISON, Osc, OscIn, OscKind, Param, ParamDesc, Registry};
use std::f32::consts::TAU;
use std::marker::PhantomData;

/// 組み込みの 10 種を本体の登録簿に足す (第三者のプラグインの `register` と同じ形)
pub fn register(r: &mut Registry) -> Result<(), String> {
    KINDS.iter().try_for_each(|k| r.add_osc(*k))
}

/// 組み込みのオシレータ (並びは譜面の `osc:` の名前の一覧の順)
pub const KINDS: &[&dyn OscKind] = &[
    &BasicKind::<Sine>("sine", PhantomData),
    &BasicKind::<Saw>("saw", PhantomData),
    &BasicKind::<Square>("square", PhantomData),
    &BasicKind::<Pulse>("pulse", PhantomData),
    &BasicKind::<Triangle>("triangle", PhantomData),
    &NoiseKind,
    &LfsrKind,
    &FmKind,
    &KsKind,
    &BasicKind::<Tri4>("tri4", PhantomData),
];

// ---------------------------------------------------------------------------
// 位相から波形を作るもの (sine・saw・square・pulse・triangle・tri4)
// ---------------------------------------------------------------------------

#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// 位相 t (0〜1)・増分 dt・デューティ比 d から 1 サンプルを作る波形
trait Shape: Send + Sync + 'static {
    /// デューティ比で直流が変わる (段階的なデューティのとき直流の補正を均す)
    const PULSE: bool = false;
    fn at(t: f32, dt: f32, d: f32) -> f32;
}

struct Sine;
impl Shape for Sine {
    #[inline]
    fn at(t: f32, _: f32, _: f32) -> f32 {
        (t * TAU).sin()
    }
}

struct Saw;
impl Shape for Saw {
    #[inline]
    fn at(t: f32, dt: f32, _: f32) -> f32 {
        2.0 * t - 1.0 - blep(t, dt)
    }
}

#[inline]
fn pulse(t: f32, dt: f32, d: f32) -> f32 {
    let mut t2 = t - d;
    if t2 < 0.0 {
        t2 += 1.0;
    }
    let naive = if t < d { 1.0 } else { -1.0 };
    naive + blep(t, dt) - blep(t2, dt) - (2.0 * d - 1.0)
}

struct Square;
impl Shape for Square {
    #[inline]
    fn at(t: f32, dt: f32, _: f32) -> f32 {
        pulse(t, dt, 0.5)
    }
}

struct Pulse;
impl Shape for Pulse {
    const PULSE: bool = true;
    #[inline]
    fn at(t: f32, dt: f32, d: f32) -> f32 {
        pulse(t, dt, d)
    }
}

/// 三角波は倍音が速く減衰するので素朴な実装で十分
struct Triangle;
impl Shape for Triangle {
    #[inline]
    fn at(t: f32, _: f32, _: f32) -> f32 {
        4.0 * (t - 0.5).abs() - 1.0
    }
}

/// 4 bit (16 段) の階段状の三角波 (2A03 の三角波チャンネル風)。実機も帯域制限していないので素朴なまま
struct Tri4;
impl Shape for Tri4 {
    #[inline]
    fn at(t: f32, _: f32, _: f32) -> f32 {
        (4.0 * (t - 0.5).abs() * 8.0).floor().min(15.0) / 7.5 - 1.0
    }
}

struct BasicKind<S>(&'static str, PhantomData<S>);

impl<S: Shape> OscKind for BasicKind<S> {
    fn name(&self) -> &str {
        self.0
    }
    fn create(&self, sr: f32) -> Box<dyn Osc> {
        Box::new(Basic::<S> {
            ph: [0.0; MAX_UNISON],
            cur: 0.0,
            dc: 0.0,
            fresh: false,
            slew: 1.0 - (-1.0 / (0.002 * sr)).exp(),
            _s: PhantomData,
        })
    }
}

struct Basic<S> {
    ph: [f32; MAX_UNISON],
    /// 段階的なデューティ: いま使っているデューティ比と、直流の補正に使う均した値 (切り替えの段差を 2 ms かけて均す)
    cur: f32,
    dc: f32,
    /// start の直後 (次の render の最初のデューティ比で cur と dc を初期化する)
    fresh: bool,
    slew: f32,
    _s: PhantomData<S>,
}

impl<S: Shape> Osc for Basic<S> {
    fn start(&mut self, phase: &[f32], _: u32) {
        self.ph[..phase.len()].copy_from_slice(phase);
        self.fresh = true;
    }

    fn render(&mut self, l: &mut [f32], r: &mut [f32], m: &OscIn) {
        let stepped = S::PULSE && m.stepped;
        if self.fresh {
            self.fresh = false;
            (self.cur, self.dc) = (m.duty[0], m.duty[0]);
        }
        let u = m.unison.min(MAX_UNISON);
        let gain = &m.gain[..u];
        for (s, ((l, r), inc)) in l.iter_mut().zip(r).zip(m.inc.chunks_exact(u)).enumerate() {
            // 段階的なデューティ: 直流の補正 (幅で決まる) を、均したデューティ比の値に置き換える
            let dc = if stepped {
                self.dc += (self.cur - self.dc) * self.slew;
                2.0 * (self.cur - self.dc)
            } else {
                0.0
            };
            let (mut ol, mut or) = (0.0, 0.0);
            let duty = m.duty[s];
            for (i, ((ph, &inc), g)) in self.ph[..u].iter_mut().zip(inc).zip(gain).enumerate() {
                let d = if stepped { self.cur } else { duty };
                let x = S::at(*ph, inc, d) + dc;
                *ph += inc;
                if *ph >= 1.0 {
                    *ph -= 1.0;
                    // 段階的なデューティは周期の頭 (立ち上がり) で切り替える (途中で幅が跳ぶとクリックになる)
                    if i == 0 && stepped {
                        self.cur = duty;
                    }
                }
                ol += x * g[0];
                or += x * g[1];
            }
            *l = ol;
            *r = or;
        }
    }
}

// ---------------------------------------------------------------------------
// ノイズ
// ---------------------------------------------------------------------------

struct NoiseKind;
impl OscKind for NoiseKind {
    fn name(&self) -> &str {
        "noise"
    }
    fn create(&self, _: f32) -> Box<dyn Osc> {
        Box::new(Noise(1))
    }
}

/// ホワイトノイズ (ボイスの乱数の種から)
struct Noise(u32);
impl Osc for Noise {
    fn start(&mut self, _: &[f32], seed: u32) {
        self.0 = seed;
    }
    fn render(&mut self, l: &mut [f32], r: &mut [f32], _: &OscIn) {
        for (l, r) in l.iter_mut().zip(r) {
            *l = rand(&mut self.0);
            *r = *l;
        }
    }
}

struct LfsrKind;
impl OscKind for LfsrKind {
    fn name(&self) -> &str {
        "lfsr"
    }
    fn create(&self, _: f32) -> Box<dyn Osc> {
        Box::new(Lfsr {
            s: 1,
            acc: 0.0,
            out: 0.0,
        })
    }
}

/// ファミコン風 15bit LFSR ノイズ (音高 ×8 の周波数でクロック)
struct Lfsr {
    s: u32,
    acc: f32,
    out: f32,
}
impl Osc for Lfsr {
    fn start(&mut self, _: &[f32], _: u32) {
        self.s = 1;
    }
    fn render(&mut self, l: &mut [f32], r: &mut [f32], m: &OscIn) {
        for (s, (l, r)) in l.iter_mut().zip(r).enumerate() {
            // 1 本目の増分 (ユニゾンのデチューンを含む。従来どおり)
            self.acc += m.inc[s * m.unison] * 8.0;
            while self.acc >= 1.0 {
                self.acc -= 1.0;
                let bit = (self.s ^ (self.s >> 1)) & 1;
                self.s = (self.s >> 1) | (bit << 14);
                self.out = if self.s & 1 == 0 { 1.0 } else { -1.0 };
            }
            *l = self.out;
            *r = self.out;
        }
    }
}

// ---------------------------------------------------------------------------
// FM・撥弦
// ---------------------------------------------------------------------------

const FM_PARAMS: &[ParamDesc] = &[ParamDesc {
    name: "fm_ratio",
    default: Param::Num(1.0),
}];

struct FmKind;
impl OscKind for FmKind {
    fn name(&self) -> &str {
        "fm"
    }
    fn params(&self) -> &[ParamDesc] {
        FM_PARAMS
    }
    fn create(&self, _: f32) -> Box<dyn Osc> {
        Box::new(Fm {
            ph: [0.0; MAX_UNISON],
            mph: 0.0,
        })
    }
}

/// 2 オペレータ FM (サイン波キャリアをサイン波モジュレータで位相変調)。モジュレータは基音 × fm_ratio
struct Fm {
    ph: [f32; MAX_UNISON],
    mph: f32,
}
impl Osc for Fm {
    fn start(&mut self, phase: &[f32], _: u32) {
        self.ph[..phase.len()].copy_from_slice(phase);
        self.mph = 0.0;
    }
    fn render(&mut self, l: &mut [f32], r: &mut [f32], m: &OscIn) {
        let ratio = m.params[0];
        let u = m.unison.min(MAX_UNISON);
        let gain = &m.gain[..u];
        for (s, ((l, r), inc)) in l.iter_mut().zip(r).zip(m.inc.chunks_exact(u)).enumerate() {
            let x = m.fm[s] * (TAU * self.mph).sin();
            self.mph = (self.mph + m.base[s] * ratio).fract();
            let (mut ol, mut or) = (0.0, 0.0);
            for ((ph, &inc), g) in self.ph[..u].iter_mut().zip(inc).zip(gain) {
                let y = (TAU * *ph + x).sin();
                *ph += inc;
                if *ph >= 1.0 {
                    *ph -= 1.0;
                }
                ol += y * g[0];
                or += y * g[1];
            }
            *l = ol;
            *r = or;
        }
    }
}

const KS_PARAMS: &[ParamDesc] = &[ParamDesc {
    name: "ks_damp",
    default: Param::Num(0.5),
}];

struct KsKind;
impl OscKind for KsKind {
    fn name(&self) -> &str {
        "ks"
    }
    fn params(&self) -> &[ParamDesc] {
        KS_PARAMS
    }
    fn create(&self, sr: f32) -> Box<dyn Osc> {
        Box::new(Ks {
            // 20 Hz まで鳴らせる長さ
            buf: vec![0.0; (sr / 20.0) as usize],
            w: 0,
            prev: 0.0,
        })
    }
}

/// Karplus-Strong の撥弦 (ノイズを短いディレイループで減衰させる)。ks_damp: 0 = 明るく長い、1 = こもって短い
struct Ks {
    buf: Vec<f32>,
    w: usize,
    prev: f32,
}
impl Osc for Ks {
    fn start(&mut self, _: &[f32], _: u32) {}
    /// 撥弦: ディレイループ全体をノイズで満たす
    fn trigger(&mut self, seed: u32) {
        let mut r = seed;
        self.buf.iter_mut().for_each(|x| *x = rand(&mut r));
        self.prev = 0.0;
    }
    fn render(&mut self, l: &mut [f32], r: &mut [f32], m: &OscIn) {
        let damp = m.params[0];
        let len = self.buf.len() as f32;
        for (s, (l, r)) in l.iter_mut().zip(r).enumerate() {
            // 平均化ローパスの半サンプル遅れを補正して音程を合わせる
            let d = (1.0 / m.base[s] - 0.5 * damp).clamp(1.0, len - 2.0);
            let y = read_frac(&self.buf, self.w, d);
            let avg = 0.5 * (y + self.prev);
            self.prev = y;
            self.buf[self.w] = (y + (avg - y) * damp.clamp(0.0, 1.0)) * 0.9995;
            self.w = (self.w + 1) % self.buf.len();
            *l = y;
            *r = y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::MAX_BLOCK;

    /// 10 種とも、ブロックの区切り方 (1〜MAX_BLOCK) に関係なく同じ出力で、無音にならないこと
    #[test]
    fn block_size_does_not_change_output() {
        let mut rs = 0x9e37_79b9u32;
        let mut rnd = move || {
            rs ^= rs << 13;
            rs ^= rs >> 17;
            rs ^= rs << 5;
            rs
        };
        let total = 4800;
        for kind in KINDS {
            for (unison, stepped) in [(1, false), (5, false), (1, true), (3, true)] {
                // 変調は 32 サンプルごとに変える (本体の制御レートと同じ)
                let mut inc = vec![0f32; total * unison];
                let (mut base, mut duty, mut fm) =
                    (vec![0f32; total], vec![0f32; total], vec![0f32; total]);
                for s in 0..total {
                    let k = (s / 32) as f32;
                    base[s] = 0.004 + 0.002 * (k * 0.3).sin();
                    duty[s] = 0.5 + 0.4 * (k * 0.7).sin();
                    fm[s] = 1.0 + (k * 0.2).sin();
                    for i in 0..unison {
                        inc[s * unison + i] = base[s] * (1.0 + 0.01 * i as f32);
                    }
                }
                let gain: Vec<[f32; 2]> =
                    (0..unison).map(|i| [1.0 / (i + 1) as f32, 0.5]).collect();
                let params: Vec<f32> = kind
                    .params()
                    .iter()
                    .map(|d| match d.default {
                        Param::Num(v) => v,
                        _ => 0.0,
                    })
                    .collect();
                let phase: Vec<f32> = (0..unison).map(|i| i as f32 * 0.13).collect();
                let run = |max: usize, rnd: &mut dyn FnMut() -> u32| {
                    let mut o = kind.create(48000.0);
                    o.start(&phase, 77);
                    o.trigger(99);
                    let (mut l, mut r) = (vec![0f32; total], vec![0f32; total]);
                    let mut s = 0;
                    while s < total {
                        let e = (s + 1 + rnd() as usize % max).min(total);
                        let m = OscIn {
                            unison,
                            inc: &inc[s * unison..e * unison],
                            base: &base[s..e],
                            duty: &duty[s..e],
                            stepped,
                            fm: &fm[s..e],
                            gain: &gain,
                            params: &params,
                        };
                        o.render(&mut l[s..e], &mut r[s..e], &m);
                        s = e;
                    }
                    (l, r)
                };
                let a = run(MAX_BLOCK, &mut || MAX_BLOCK as u32 - 1);
                let b = run(37, &mut rnd);
                assert_eq!(a, b, "{} unison {unison} stepped {stepped}", kind.name());
                assert!(a.0.iter().any(|x| *x != 0.0), "{}: 無音", kind.name());
            }
        }
    }
}
