//! 組み込みのエフェクト `ringmod` (`cargo xtask wasm` が plugins/builtin/ringmod/ringmod.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::LfoWave;
use ibgm_dsp::params::{choice, num, wave};
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

/// リングモジュレーター。入力に freq Hz のキャリアを掛ける
pub struct Ringmod;

struct RingmodFx {
    freq: f32,
    wave: LfoWave,
    mix: f32,
    ph: f32,
}

impl EffectKind for Ringmod {
    fn name(&self) -> &str {
        "ringmod"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("freq", 440.0),
            choice("wave", "sine", LfoWave::NAMES),
            num("mix", 0.5),
        ];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(RingmodFx {
            freq: p.num("freq")?,
            wave: wave(p)?,
            mix: p.num("mix")?,
            ph: 0.0,
        }))
    }
}

impl Effect for RingmodFx {
    fn set(&mut self, i: usize, v: f32) {
        match i {
            0 => self.freq = v,
            _ => self.mix = v,
        }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let inc = (self.freq / ctx.sr).clamp(0.0, 0.5);
        for i in 0..l.len() {
            let c = self.wave.at(self.ph);
            self.ph = (self.ph + inc).fract();
            l[i] += (l[i] * c - l[i]) * self.mix;
            r[i] += (r[i] * c - r[i]) * self.mix;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Ringmod)
}

ibgm_sdk::export_plugin!(register);
