//! フィルタ: filter (状態変数フィルタ)・eq (パラメトリック EQ)

use crate::{choice, num};
use ibgm_dsp::{FilterMode, Svf};
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap};
use std::f32::consts::PI;

/// 状態変数フィルタ (DJ 風スイープ用)
pub struct Filter;

struct FilterFx {
    mode: FilterMode,
    cutoff: f32,
    reso: f32,
    f: [Svf; 2],
}

impl EffectKind for Filter {
    fn name(&self) -> &str {
        "filter"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            choice("mode", "lp", FilterMode::NAMES),
            num("cutoff", 20000.0),
            num("reso", 0.1),
        ];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        let m = p.text("mode")?;
        Ok(Box::new(FilterFx {
            mode: FilterMode::from_name(m).ok_or_else(|| format!("mode '{m}' はありません"))?,
            cutoff: p.num("cutoff")?,
            reso: p.num("reso")?,
            f: [Svf::default(); 2],
        }))
    }
}

impl Effect for FilterFx {
    fn set(&mut self, i: usize, v: f32) {
        match i {
            1 => self.cutoff = v,
            _ => self.reso = v,
        }
    }
    fn control(&mut self, ctx: &Ctx) {
        let (cutoff, reso) = (self.cutoff, self.reso);
        self.f.iter_mut().for_each(|f| f.set(cutoff, reso, ctx.sr))
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let f = &mut self.f;
        for i in 0..l.len() {
            l[i] = f[0].process(l[i], self.mode);
            r[i] = f[1].process(r[i], self.mode);
        }
    }
}

/// パラメトリック EQ (RBJ biquad)。low / high はシェルフ、mid / mid2 はピーキング (dB)。
/// hp / lp は 12 dB/oct のハイパス / ローパス (Hz、0 で無効)
pub struct Eq;

/// パラメータ (`params()` の番号)
const LOW: usize = 0;
const MID: usize = 1;
const HIGH: usize = 2;
const LOW_FREQ: usize = 3;
const MID_FREQ: usize = 4;
const HIGH_FREQ: usize = 5;
const MID_Q: usize = 6;
const MID2: usize = 7;
const MID2_FREQ: usize = 8;
const MID2_Q: usize = 9;
const HP: usize = 10;
const LP: usize = 11;

struct EqFx {
    p: [f32; 12],
    bq: Box<[[Biquad; 6]; 2]>,
    /// 係数を計算したときのパラメータ (係数の計算は重いので、変わったときだけ計算し直す)
    prev: Option<[f32; 12]>,
    /// 前の control から set が来たか (来ていなければ比べもしない。WASM では比べるだけでも目立つ)
    dirty: bool,
}

impl EffectKind for Eq {
    fn name(&self) -> &str {
        "eq"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("low", 0.0),
            num("mid", 0.0),
            num("high", 0.0),
            num("low_freq", 150.0),
            num("mid_freq", 1000.0),
            num("high_freq", 6000.0),
            num("mid_q", 0.8),
            num("mid2", 0.0),
            num("mid2_freq", 2500.0),
            num("mid2_q", 1.0),
            num("hp", 0.0),
            num("lp", 0.0),
        ];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        let mut v = [0.0; 12];
        for (x, d) in v.iter_mut().zip(self.params()) {
            *x = p.num(d.name)?;
        }
        Ok(Box::new(EqFx {
            p: v,
            bq: Box::new([[Biquad::default(); 6]; 2]),
            prev: None,
            dirty: true,
        }))
    }
}

impl Effect for EqFx {
    fn set(&mut self, i: usize, v: f32) {
        self.p[i] = v;
        self.dirty = true;
    }
    fn control(&mut self, ctx: &Ctx) {
        let (p, sr) = (&self.p, ctx.sr);
        if !std::mem::take(&mut self.dirty) || self.prev.as_ref() == Some(p) {
            return;
        }
        for ch in self.bq.iter_mut() {
            ch[0] = Biquad::shelf(p[LOW_FREQ], p[LOW], sr, false).keep_state(&ch[0]);
            ch[1] = Biquad::peak(p[MID_FREQ], p[MID], p[MID_Q], sr).keep_state(&ch[1]);
            ch[2] = Biquad::shelf(p[HIGH_FREQ], p[HIGH], sr, true).keep_state(&ch[2]);
            ch[3] = Biquad::peak(p[MID2_FREQ], p[MID2], p[MID2_Q], sr).keep_state(&ch[3]);
            ch[4] = Biquad::pass(p[HP], sr, true).keep_state(&ch[4]);
            ch[5] = Biquad::pass(p[LP], sr, false).keep_state(&ch[5]);
        }
        self.prev = Some(*p);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let (p, bq) = (&self.p, &mut self.bq);
        let extra = [p[MID2] != 0.0, p[HP] > 0.0, p[LP] > 0.0];
        for i in 0..l.len() {
            for b in bq[0][..3].iter_mut() {
                l[i] = b.process(l[i]);
            }
            for b in bq[1][..3].iter_mut() {
                r[i] = b.process(r[i]);
            }
            for (k, on) in extra.iter().enumerate() {
                if *on {
                    l[i] = bq[0][3 + k].process(l[i]);
                    r[i] = bq[1][3 + k].process(r[i]);
                }
            }
        }
    }
}

/// RBJ biquad
#[derive(Debug, Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn norm(b: [f32; 3], a: [f32; 3]) -> Biquad {
        Biquad {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn keep_state(mut self, old: &Biquad) -> Biquad {
        self.z1 = old.z1;
        self.z2 = old.z2;
        self
    }

    fn peak(f: f32, db: f32, q: f32, sr: f32) -> Biquad {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * f.clamp(20.0, sr * 0.45) / sr;
        let al = w.sin() / (2.0 * q.max(0.1));
        let c = w.cos();
        Biquad::norm(
            [1.0 + al * a, -2.0 * c, 1.0 - al * a],
            [1.0 + al / a, -2.0 * c, 1.0 - al / a],
        )
    }

    /// Butterworth (Q = 0.707) のハイパス / ローパス
    fn pass(f: f32, sr: f32, high: bool) -> Biquad {
        let w = 2.0 * PI * f.clamp(10.0, sr * 0.45) / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
        let a = [1.0 + al, -2.0 * c, 1.0 - al];
        if high {
            Biquad::norm([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], a)
        } else {
            Biquad::norm([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], a)
        }
    }

    fn shelf(f: f32, db: f32, sr: f32, high: bool) -> Biquad {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * f.clamp(20.0, sr * 0.45) / sr;
        let (s, c) = w.sin_cos();
        let al = s / 2.0 * 2f32.sqrt();
        let sa = 2.0 * a.sqrt() * al;
        if high {
            Biquad::norm(
                [
                    a * ((a + 1.0) + (a - 1.0) * c + sa),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                    a * ((a + 1.0) + (a - 1.0) * c - sa),
                ],
                [
                    (a + 1.0) - (a - 1.0) * c + sa,
                    2.0 * ((a - 1.0) - (a + 1.0) * c),
                    (a + 1.0) - (a - 1.0) * c - sa,
                ],
            )
        } else {
            Biquad::norm(
                [
                    a * ((a + 1.0) - (a - 1.0) * c + sa),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                    a * ((a + 1.0) - (a - 1.0) * c - sa),
                ],
                [
                    (a + 1.0) + (a - 1.0) * c + sa,
                    -2.0 * ((a - 1.0) + (a + 1.0) * c),
                    (a + 1.0) + (a - 1.0) * c - sa,
                ],
            )
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        // transposed direct form II
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}
