//! 組み込みのエフェクト `chorus` (`cargo xtask wasm` が plugins/builtin/chorus/chorus.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::{choice, num, wave};
use ibgm_dsp::{Lfo, LfoWave, read_frac};
use ibgm_sdk::{CTRL, Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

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

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Chorus)
}

ibgm_sdk::export_plugin!(register);
