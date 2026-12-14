//! 組み込みのエフェクト `flanger` (`cargo xtask wasm` が plugins/builtin/flanger/flanger.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::{choice, num, wave};
use ibgm_dsp::{Lfo, LfoWave, ends, flush, lerp, read_frac};
use ibgm_sdk::{CTRL, Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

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

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Flanger)
}

ibgm_sdk::export_plugin!(register);
