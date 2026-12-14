//! 組み込みのエフェクト `crush` (`cargo xtask wasm` が plugins/builtin/crush/crush.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::num;
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

/// ビットクラッシュ。downsample はサンプルホールドの間隔 (サンプル)
pub struct Crush;

struct CrushFx {
    bits: f32,
    downsample: f32,
    mix: f32,
    hold: [f32; 2],
    n: f32,
}

impl EffectKind for Crush {
    fn name(&self) -> &str {
        "crush"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("bits", 8.0), num("downsample", 1.0), num("mix", 1.0)];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(CrushFx {
            bits: p.num("bits")?,
            downsample: p.num("downsample")?,
            mix: p.num("mix")?,
            hold: [0.0; 2],
            n: 0.0,
        }))
    }
}

impl Effect for CrushFx {
    fn set(&mut self, i: usize, v: f32) {
        *[&mut self.bits, &mut self.downsample, &mut self.mix][i] = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let q = 2f32.powf(self.bits.clamp(1.0, 24.0) - 1.0);
        let (hold, n) = (&mut self.hold, &mut self.n);
        for i in 0..l.len() {
            *n += 1.0;
            if *n >= self.downsample.max(1.0) {
                *n -= self.downsample.max(1.0);
                hold[0] = (l[i] * q).round() / q;
                hold[1] = (r[i] * q).round() / q;
            }
            l[i] += (hold[0] - l[i]) * self.mix;
            r[i] += (hold[1] - r[i]) * self.mix;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Crush)
}

ibgm_sdk::export_plugin!(register);
