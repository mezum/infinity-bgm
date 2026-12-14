//! 組み込みのエフェクト `reverb` (`cargo xtask wasm` が plugins/builtin/reverb/reverb.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::flush;
use ibgm_dsp::params::num;
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};
use std::f32::consts::TAU;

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

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Reverb)
}

ibgm_sdk::export_plugin!(register);
