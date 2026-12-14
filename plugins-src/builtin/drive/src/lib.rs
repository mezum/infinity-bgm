//! 組み込みのエフェクト `drive` (`cargo xtask wasm` が plugins/builtin/drive/drive.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::num;
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

/// tanh サチュレーション。amount は入力ゲイン倍率
pub struct Drive;

struct DriveFx {
    amount: f32,
    mix: f32,
}

impl EffectKind for Drive {
    fn name(&self) -> &str {
        "drive"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("amount", 2.0), num("mix", 1.0)];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(DriveFx {
            amount: p.num("amount")?,
            mix: p.num("mix")?,
        }))
    }
}

impl Effect for DriveFx {
    fn set(&mut self, i: usize, v: f32) {
        *[&mut self.amount, &mut self.mix][i] = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let norm = 1.0 / self.amount.max(1.0).tanh();
        for x in l.iter_mut().chain(r.iter_mut()) {
            *x += ((*x * self.amount).tanh() * norm - *x) * self.mix;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Drive)
}

ibgm_sdk::export_plugin!(register);
