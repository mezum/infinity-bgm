//! 組み込みのエフェクト `autopan` (`cargo xtask wasm` が plugins/builtin/autopan/autopan.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::num;
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};
use std::f32::consts::TAU;

/// オートパン。period は周期 (拍)
pub struct Autopan;

struct AutopanFx {
    period: f32,
    depth: f32,
    gl: f32,
    gr: f32,
}

impl EffectKind for Autopan {
    fn name(&self) -> &str {
        "autopan"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("period", 2.0), num("depth", 0.5)];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(AutopanFx {
            period: p.num("period")?,
            depth: p.num("depth")?,
            gl: 1.0,
            gr: 1.0,
        }))
    }
}

impl Effect for AutopanFx {
    fn set(&mut self, i: usize, v: f32) {
        *[&mut self.period, &mut self.depth][i] = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        let pan =
            self.depth * (TAU * (ctx.beat / self.period.max(0.01) as f64).fract() as f32).sin();
        self.gl = (1.0 - pan).min(1.0);
        self.gr = (1.0 + pan).min(1.0);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        l.iter_mut().for_each(|x| *x *= self.gl);
        r.iter_mut().for_each(|x| *x *= self.gr);
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Autopan)
}

ibgm_sdk::export_plugin!(register);
