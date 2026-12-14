//! 組み込みのエフェクト `width` (`cargo xtask wasm` が plugins/builtin/width/width.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::num;
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

/// ステレオ幅 (0 = モノ, 1 = そのまま, 2 = 広げる)
pub struct Width;

struct WidthFx {
    amount: f32,
}

impl EffectKind for Width {
    fn name(&self) -> &str {
        "width"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("amount", 1.0)];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(WidthFx {
            amount: p.num("amount")?,
        }))
    }
}

impl Effect for WidthFx {
    fn set(&mut self, _: usize, v: f32) {
        self.amount = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        for i in 0..l.len() {
            let m = (l[i] + r[i]) * 0.5;
            let s = (l[i] - r[i]) * 0.5 * self.amount;
            l[i] = m + s;
            r[i] = m - s;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Width)
}

ibgm_sdk::export_plugin!(register);
