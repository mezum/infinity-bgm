//! 組み込みのエフェクト `phaser` (`cargo xtask wasm` が plugins/builtin/phaser/phaser.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::{choice, num, wave};
use ibgm_dsp::{Lfo, LfoWave, ends, flush, lerp};
use ibgm_sdk::{CTRL, Ctx, Effect, EffectKind, Param, ParamDesc, ParamMap, Registry};
use std::f32::consts::PI;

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

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Phaser)
}

ibgm_sdk::export_plugin!(register);
