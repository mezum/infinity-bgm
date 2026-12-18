//! 組み込みのエフェクト `drive` (`cargo xtask wasm` が plugins/builtin/drive/drive.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::os::{OS4_DELAY, Os4};
use ibgm_dsp::params::{flag, num};
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

/// tanh サチュレーション。amount は入力ゲイン倍率
pub struct Drive;

struct DriveFx {
    amount: f32,
    mix: f32,
    /// `oversample: true` のとき左右の 4 倍オーバーサンプリング
    os: Option<[Os4; 2]>,
}

impl EffectKind for Drive {
    fn name(&self) -> &str {
        "drive"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("amount", 2.0),
            num("mix", 1.0),
            flag("oversample", false),
        ];
        P
    }
    fn create(&self, p: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(DriveFx {
            amount: p.num("amount")?,
            mix: p.num("mix")?,
            os: p.flag("oversample")?.then(Default::default),
        }))
    }
}

impl Effect for DriveFx {
    /// `oversample` の 4 倍の往復の分
    fn latency(&self) -> u32 {
        if self.os.is_some() {
            OS4_DELAY as u32
        } else {
            0
        }
    }
    fn set(&mut self, i: usize, v: f32) {
        *[&mut self.amount, &mut self.mix][i] = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let (amount, mix) = (self.amount, self.mix);
        let norm = 1.0 / amount.max(1.0).tanh();
        let f = move |x: f32| x + ((x * amount).tanh() * norm - x) * mix;
        match &mut self.os {
            None => l.iter_mut().chain(r.iter_mut()).for_each(|x| *x = f(*x)),
            Some([ol, or]) => {
                l.iter_mut().for_each(|x| *x = ol.run(*x, f));
                r.iter_mut().for_each(|x| *x = or.run(*x, f));
            }
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Drive)
}

ibgm_sdk::export_plugin!(register);
