//! LFO で揺らすもの: chorus・flanger・phaser・tremolo。LFO の値は制御ブロックの先頭と末尾で求め、その間を直線で補間する

use crate::{choice, ends, flush, lerp, num, wave};
use ibgm_dsp::{Lfo, LfoWave, read_frac};
use ibgm_sdk::{CTRL, Ctx, Effect, EffectKind, Param, ParamDesc, ParamMap};
use std::f32::consts::PI;

/// コーラス。rate は Hz (sync > 0 なら sync 拍周期)、depth / delay は ms、phase は左右の位相差 (周期 1)
pub struct Chorus;

struct ChorusFx {
    rate: f32,
    depth: f32,
    delay: f32,
    mix: f32,
    sync: f32,
    wave: LfoWave,
    phase: f32,
    buf: [Vec<f32>; 2],
    w: usize,
    ph: f32,
    lfo: Lfo,
}

impl EffectKind for Chorus {
    fn name(&self) -> &str {
        "chorus"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("rate", 0.8),
            num("depth", 3.0),
            num("delay", 12.0),
            num("mix", 0.5),
            num("sync", 0.0),
            choice("wave", "sine", LfoWave::NAMES),
            num("phase", 0.25),
        ];
        P
    }
    fn create(&self, p: &ParamMap, sr: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(ChorusFx {
            rate: p.num("rate")?,
            depth: p.num("depth")?,
            delay: p.num("delay")?,
            mix: p.num("mix")?,
            sync: p.num("sync")?,
            wave: wave(p)?,
            phase: p.num("phase")?,
            buf: [
                vec![0.0; (sr * 0.06) as usize],
                vec![0.0; (sr * 0.06) as usize],
            ],
            w: 0,
            ph: 0.0,
            lfo: Lfo::default(),
        }))
    }
}

impl Effect for ChorusFx {
    fn set(&mut self, i: usize, v: f32) {
        *match i {
            0 => &mut self.rate,
            1 => &mut self.depth,
            2 => &mut self.delay,
            3 => &mut self.mix,
            4 => &mut self.sync,
            _ => &mut self.phase,
        } = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        self.lfo.control(self.rate, self.sync, ctx);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let sr = ctx.sr;
        let off = (ctx.frame % CTRL as u64) as usize;
        let (buf, w, ph, lfo) = (&mut self.buf, &mut self.w, &mut self.ph, &self.lfo);
        let len = buf[0].len();
        let sync = self.sync > 0.0;
        for i in 0..l.len() {
            buf[0][*w] = l[i];
            buf[1][*w] = r[i];
            // sync なら拍に揃えた位相、そうでなければ自走する位相
            let base = if sync {
                lfo.ph0 + lfo.inc * (off + i) as f32
            } else {
                *ph
            };
            for (ch, x) in [&mut l[i], &mut r[i]].into_iter().enumerate() {
                let v = self.wave.at(base + ch as f32 * self.phase);
                let d = ((self.delay + self.depth * v) * 0.001 * sr).clamp(1.0, len as f32 - 2.0);
                let y = read_frac(&buf[ch], *w, d);
                *x += (y - *x) * self.mix;
            }
            *w = (*w + 1) % len;
            if !sync {
                *ph = (*ph + self.rate / sr).fract();
            }
        }
    }
}

/// フランジャー。delay / depth は ms (delay〜delay+depth を往復)、feedback は -0.95〜0.95
pub struct Flanger;

struct FlangerFx {
    delay: f32,
    depth: f32,
    feedback: f32,
    rate: f32,
    sync: f32,
    wave: LfoWave,
    phase: f32,
    mix: f32,
    buf: [Vec<f32>; 2],
    w: usize,
    lfo: Lfo,
    /// 制御ブロックの先頭と末尾の LFO の値 [ch][0/1]
    v: [[f32; 2]; 2],
}

impl EffectKind for Flanger {
    fn name(&self) -> &str {
        "flanger"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("delay", 1.0),
            num("depth", 2.0),
            num("feedback", 0.5),
            num("rate", 0.25),
            num("sync", 0.0),
            choice("wave", "triangle", LfoWave::NAMES),
            num("phase", 0.25),
            num("mix", 0.5),
        ];
        P
    }
    fn create(&self, p: &ParamMap, sr: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(FlangerFx {
            delay: p.num("delay")?,
            depth: p.num("depth")?,
            feedback: p.num("feedback")?,
            rate: p.num("rate")?,
            sync: p.num("sync")?,
            wave: wave(p)?,
            phase: p.num("phase")?,
            mix: p.num("mix")?,
            // 最大 25 ms
            buf: [
                vec![0.0; (sr * 0.025) as usize],
                vec![0.0; (sr * 0.025) as usize],
            ],
            w: 0,
            lfo: Lfo::default(),
            v: [[0.0; 2]; 2],
        }))
    }
}

impl Effect for FlangerFx {
    fn set(&mut self, i: usize, v: f32) {
        *match i {
            0 => &mut self.delay,
            1 => &mut self.depth,
            2 => &mut self.feedback,
            3 => &mut self.rate,
            4 => &mut self.sync,
            6 => &mut self.phase,
            _ => &mut self.mix,
        } = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        self.lfo.control(self.rate, self.sync, ctx);
        self.v = ends(&self.lfo, self.wave, self.phase);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let sr = ctx.sr;
        let off = (ctx.frame % CTRL as u64) as usize;
        let (buf, w, v) = (&mut self.buf, &mut self.w, &self.v);
        let len = buf[0].len() as f32;
        let fb = self.feedback.clamp(-0.95, 0.95);
        for i in 0..l.len() {
            for (ch, x) in [&mut l[i], &mut r[i]].into_iter().enumerate() {
                let m = 0.5 + 0.5 * lerp(v[ch], off, i);
                let d = ((self.delay + self.depth * m) * 0.001 * sr).clamp(1.0, len - 2.0);
                let y = read_frac(&buf[ch], *w, d);
                buf[ch][*w] = flush(*x + y * fb);
                *x += (y - *x) * self.mix;
            }
            *w = (*w + 1) % buf[0].len();
        }
    }
}

/// フェイザー (1 次オールパスの直列)。freq を中心に ±depth オクターブ掃引する
pub struct Phaser;

const MAX_STAGES: usize = 12;

struct PhaserFx {
    stages: i64,
    freq: f32,
    depth: f32,
    feedback: f32,
    rate: f32,
    sync: f32,
    wave: LfoWave,
    phase: f32,
    mix: f32,
    ap: [[f32; MAX_STAGES]; 2],
    last: [f32; 2],
    lfo: Lfo,
    /// オールパス係数 [ch][先頭/末尾]
    a: [[f32; 2]; 2],
}

impl EffectKind for Phaser {
    fn name(&self) -> &str {
        "phaser"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            ParamDesc {
                name: "stages",
                default: Param::Int(4),
            },
            num("freq", 800.0),
            num("depth", 1.5),
            num("feedback", 0.4),
            num("rate", 0.3),
            num("sync", 0.0),
            choice("wave", "sine", LfoWave::NAMES),
            num("phase", 0.25),
            num("mix", 0.5),
        ];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(PhaserFx {
            stages: p.int("stages")?,
            freq: p.num("freq")?,
            depth: p.num("depth")?,
            feedback: p.num("feedback")?,
            rate: p.num("rate")?,
            sync: p.num("sync")?,
            wave: wave(p)?,
            phase: p.num("phase")?,
            mix: p.num("mix")?,
            ap: [[0.0; MAX_STAGES]; 2],
            last: [0.0; 2],
            lfo: Lfo::default(),
            a: [[0.0; 2]; 2],
        }))
    }
}

impl Effect for PhaserFx {
    fn set(&mut self, i: usize, v: f32) {
        *match i {
            1 => &mut self.freq,
            2 => &mut self.depth,
            3 => &mut self.feedback,
            4 => &mut self.rate,
            5 => &mut self.sync,
            7 => &mut self.phase,
            _ => &mut self.mix,
        } = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        let sr = ctx.sr;
        self.lfo.control(self.rate, self.sync, ctx);
        let (freq, depth) = (self.freq, self.depth);
        let coef = |x: f32| {
            let f = (freq * (depth * x).exp2()).clamp(20.0, sr * 0.45);
            let t = (PI * f / sr).tan();
            (t - 1.0) / (t + 1.0)
        };
        self.a = ends(&self.lfo, self.wave, self.phase).map(|e| e.map(coef));
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let off = (ctx.frame % CTRL as u64) as usize;
        let (ap, last, a) = (&mut self.ap, &mut self.last, &self.a);
        let n = (self.stages.clamp(1, MAX_STAGES as i64)) as usize;
        let fb = self.feedback.clamp(-0.9, 0.9);
        for i in 0..l.len() {
            for (ch, x) in [&mut l[i], &mut r[i]].into_iter().enumerate() {
                let c = lerp(a[ch], off, i);
                let mut u = *x + last[ch] * fb;
                for s in ap[ch][..n].iter_mut() {
                    let y = c * u + *s;
                    *s = flush(u - c * y);
                    u = y;
                }
                last[ch] = flush(u);
                *x += (u - *x) * self.mix;
            }
        }
    }
}

/// トレモロ。depth 0〜1 (1 で無音まで下がる)。phase 0.5 で左右逆相 = オートパン
pub struct Tremolo;

struct TremoloFx {
    depth: f32,
    rate: f32,
    sync: f32,
    wave: LfoWave,
    phase: f32,
    lfo: Lfo,
    v: [[f32; 2]; 2],
}

impl EffectKind for Tremolo {
    fn name(&self) -> &str {
        "tremolo"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("depth", 0.5),
            num("rate", 4.0),
            num("sync", 0.0),
            choice("wave", "sine", LfoWave::NAMES),
            num("phase", 0.0),
        ];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(TremoloFx {
            depth: p.num("depth")?,
            rate: p.num("rate")?,
            sync: p.num("sync")?,
            wave: wave(p)?,
            phase: p.num("phase")?,
            lfo: Lfo::default(),
            v: [[0.0; 2]; 2],
        }))
    }
}

impl Effect for TremoloFx {
    fn set(&mut self, i: usize, v: f32) {
        *match i {
            0 => &mut self.depth,
            1 => &mut self.rate,
            2 => &mut self.sync,
            _ => &mut self.phase,
        } = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        self.lfo.control(self.rate, self.sync, ctx);
        self.v = ends(&self.lfo, self.wave, self.phase);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let off = (ctx.frame % CTRL as u64) as usize;
        let depth = self.depth.clamp(0.0, 1.0);
        for i in 0..l.len() {
            l[i] *= 1.0 - depth * (0.5 + 0.5 * lerp(self.v[0], off, i));
            r[i] *= 1.0 - depth * (0.5 + 0.5 * lerp(self.v[1], off, i));
        }
    }
}
