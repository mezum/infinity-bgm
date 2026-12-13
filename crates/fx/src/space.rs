//! 空間系: delay (テンポ同期ディレイ)・reverb (Freeverb 系)

use crate::{flush, num};
use ibgm_sdk::{Ctx, Effect, EffectKind, Param, ParamDesc, ParamMap};
use std::f32::consts::TAU;

/// テンポ同期ディレイ。time は拍 (0.75 = 付点 8 分)。帰還路に damp (ローパス) と lowcut (Hz、0 で無効)
pub struct Delay;

struct DelayFx {
    time: f32,
    feedback: f32,
    mix: f32,
    pingpong: bool,
    damp: f32,
    lowcut: f32,
    buf: [Vec<f32>; 2],
    w: usize,
    lp: [f32; 2],
    /// lowcut の 1 次ハイパス (x1, y1)
    hp: [[f32; 2]; 2],
}

impl EffectKind for Delay {
    fn name(&self) -> &str {
        "delay"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("time", 0.75),
            num("feedback", 0.4),
            num("mix", 0.3),
            ParamDesc {
                name: "pingpong",
                default: Param::Bool(true),
            },
            num("damp", 0.3),
            num("lowcut", 0.0),
        ];
        P
    }
    fn create(&self, p: &ParamMap, sr: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(DelayFx {
            time: p.num("time")?,
            feedback: p.num("feedback")?,
            mix: p.num("mix")?,
            pingpong: p.flag("pingpong")?,
            damp: p.num("damp")?,
            lowcut: p.num("lowcut")?,
            // 最大 4 秒
            buf: [
                vec![0.0; (sr * 4.0) as usize],
                vec![0.0; (sr * 4.0) as usize],
            ],
            w: 0,
            lp: [0.0; 2],
            hp: [[0.0; 2]; 2],
        }))
    }
}

impl Effect for DelayFx {
    fn set(&mut self, i: usize, v: f32) {
        *match i {
            0 => &mut self.time,
            1 => &mut self.feedback,
            2 => &mut self.mix,
            4 => &mut self.damp,
            _ => &mut self.lowcut,
        } = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let sr = ctx.sr;
        let (buf, w, lp, hp) = (&mut self.buf, &mut self.w, &mut self.lp, &mut self.hp);
        let len = buf[0].len();
        let d = ((self.time * ctx.spb) as usize).clamp(1, len - 1);
        let damp = self.damp.clamp(0.0, 0.99);
        let fb = self.feedback.clamp(0.0, 0.95);
        let hc = (self.lowcut > 0.0).then(|| (-TAU * self.lowcut.min(sr * 0.45) / sr).exp());
        for i in 0..l.len() {
            let ri = (*w + len - d) % len;
            let (yl, yr) = (buf[0][ri], buf[1][ri]);
            lp[0] += (yl - lp[0]) * (1.0 - damp);
            lp[1] += (yr - lp[1]) * (1.0 - damp);
            let mut f = *lp;
            if let Some(a) = hc {
                for ch in 0..2 {
                    let [x1, y1] = hp[ch];
                    let y = flush(a * (y1 + f[ch] - x1));
                    hp[ch] = [f[ch], y];
                    f[ch] = y;
                }
            }
            if self.pingpong {
                // 入力は左へ、帰還は左右を交差
                buf[0][*w] = (l[i] + r[i]) * 0.5 + f[1] * fb;
                buf[1][*w] = f[0] * fb;
            } else {
                buf[0][*w] = l[i] + f[0] * fb;
                buf[1][*w] = r[i] + f[1] * fb;
            }
            l[i] += yl * self.mix;
            r[i] += yr * self.mix;
            *w = (*w + 1) % len;
        }
    }
}

/// リバーブ (Freeverb 系)。size / damp / width は 0〜1。predelay は ms、lowcut / highcut は
/// 残響への入力に掛けるフィルタ (Hz、0 で無効)。dry は元の音の量 (1 で従来どおり、0 で残響だけ)
pub struct Reverb;

struct ReverbFx {
    /// [size, damp, mix, width, predelay, lowcut, highcut, dry] (`params()` の番号)
    p: [f32; 8],
    rv: Box<Freeverb>,
}

impl EffectKind for Reverb {
    fn name(&self) -> &str {
        "reverb"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("size", 0.7),
            num("damp", 0.4),
            num("mix", 0.25),
            num("width", 1.0),
            num("predelay", 0.0),
            num("lowcut", 0.0),
            num("highcut", 0.0),
            num("dry", 1.0),
        ];
        P
    }
    fn create(&self, p: &ParamMap, sr: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        let mut v = [0.0; 8];
        for (x, d) in v.iter_mut().zip(self.params()) {
            *x = p.num(d.name)?;
        }
        Ok(Box::new(ReverbFx {
            p: v,
            rv: Box::new(Freeverb::new(sr)),
        }))
    }
}

impl Effect for ReverbFx {
    fn set(&mut self, i: usize, v: f32) {
        self.p[i] = v;
    }
    fn control(&mut self, _: &Ctx) {
        let [size, damp, ..] = self.p;
        self.rv.feedback = 0.7 + 0.28 * size.clamp(0.0, 1.0);
        self.rv.damp = damp.clamp(0.0, 1.0) * 0.4;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let sr = ctx.sr;
        let [_, _, mix, width, predelay, lowcut, highcut, dry] = self.p;
        let rv = &mut self.rv;
        let w = width.clamp(0.0, 1.0);
        let (w1, w2) = (0.5 + w * 0.5, 0.5 - w * 0.5);
        let pre = (predelay.clamp(0.0, 250.0) * 0.001 * sr) as usize;
        let pre = pre.min(rv.pre.len() - 1);
        let lc = (lowcut > 0.0).then(|| (-TAU * lowcut.min(sr * 0.45) / sr).exp());
        let hc = (highcut > 0.0).then(|| (-TAU * highcut.min(sr * 0.45) / sr).exp());
        for i in 0..l.len() {
            let mut x = l[i] + r[i];
            if let Some(a) = lc {
                let [x1, y1] = rv.lc;
                let y = flush(a * (y1 + x - x1));
                rv.lc = [x, y];
                x = y;
            }
            if let Some(a) = hc {
                rv.hc = flush(x + (rv.hc - x) * a);
                x = rv.hc;
            }
            if pre > 0 {
                let n = rv.pre.len();
                rv.pre[rv.pw] = x;
                x = rv.pre[(rv.pw + n - pre) % n];
                rv.pw = (rv.pw + 1) % n;
            }
            let (yl, yr) = rv.process(x);
            if dry != 1.0 {
                l[i] *= dry;
                r[i] *= dry;
            }
            l[i] += (yl * w1 + yr * w2) * mix;
            r[i] += (yr * w1 + yl * w2) * mix;
        }
    }
}

/// Freeverb (コム 8 本 + オールパス 4 本 × 左右) + 入力側のプリディレイ / ローカット / ハイカット
struct Freeverb {
    combs: [[(Vec<f32>, usize, f32); 8]; 2],
    aps: [[(Vec<f32>, usize); 4]; 2],
    feedback: f32,
    damp: f32,
    pre: Vec<f32>,
    pw: usize,
    lc: [f32; 2],
    hc: f32,
}

impl Freeverb {
    fn new(sr: f32) -> Freeverb {
        const C: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        const A: [usize; 4] = [556, 441, 341, 225];
        let k = sr / 44100.0;
        let len = |n: usize, ch: usize| (((n + ch * 23) as f32) * k) as usize;
        Freeverb {
            combs: [0, 1].map(|ch| C.map(|n| (vec![0.0; len(n, ch)], 0, 0.0))),
            aps: [0, 1].map(|ch| A.map(|n| (vec![0.0; len(n, ch)], 0))),
            feedback: 0.84,
            damp: 0.2,
            pre: vec![0.0; (sr * 0.25) as usize + 1],
            pw: 0,
            lc: [0.0; 2],
            hc: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> (f32, f32) {
        let x = x * 0.015;
        let mut out = [0.0f32; 2];
        for ch in 0..2 {
            let mut acc = 0.0;
            for (buf, i, filt) in self.combs[ch].iter_mut() {
                let y = buf[*i];
                *filt = y * (1.0 - self.damp) + *filt * self.damp;
                buf[*i] = x + *filt * self.feedback;
                *i = (*i + 1) % buf.len();
                acc += y;
            }
            for (buf, i) in self.aps[ch].iter_mut() {
                let b = buf[*i];
                buf[*i] = acc + b * 0.5;
                *i = (*i + 1) % buf.len();
                acc = b - acc;
            }
            out[ch] = acc;
        }
        (out[0] * 3.0, out[1] * 3.0)
    }
}
