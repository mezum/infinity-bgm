//! 組み込みのエフェクト `haas` (`cargo xtask wasm` が plugins/builtin/haas/haas.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::num;
use ibgm_dsp::read_frac;
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

/// Haas 効果。片チャンネルを time ms 遅らせて広げる (正で右、負で左を遅らせる)
pub struct Haas;

struct HaasFx {
    time: f32,
    mix: f32,
    buf: Vec<f32>,
    w: usize,
}

impl EffectKind for Haas {
    fn name(&self) -> &str {
        "haas"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("time", 12.0), num("mix", 1.0)];
        P
    }
    fn create(&self, p: &ParamMap, sr: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(HaasFx {
            time: p.num("time")?,
            mix: p.num("mix")?,
            // 最大 40 ms
            buf: vec![0.0; (sr * 0.04) as usize],
            w: 0,
        }))
    }
}

impl Effect for HaasFx {
    fn set(&mut self, i: usize, v: f32) {
        *[&mut self.time, &mut self.mix][i] = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let len = self.buf.len();
        let d = (self.time.abs() * 0.001 * ctx.sr).min(len as f32 - 2.0);
        if d < 1.0 {
            return;
        }
        let ch = if self.time > 0.0 { r } else { l };
        for x in ch.iter_mut() {
            self.buf[self.w] = *x;
            // 書き込んだ位置から d サンプル前を読む
            let y = read_frac(&self.buf, (self.w + 1) % len, d + 1.0);
            *x += (y - *x) * self.mix;
            self.w = (self.w + 1) % len;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Haas)
}

ibgm_sdk::export_plugin!(register);
