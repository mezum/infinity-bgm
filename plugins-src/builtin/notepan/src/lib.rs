//! 組み込みのエフェクト `notepan` (`cargo xtask wasm` が plugins/builtin/notepan/notepan.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::{choice, num};
use ibgm_dsp::rand;
use ibgm_sdk::{BlockEvent, Ctx, Effect, EffectKind, ParamDesc, ParamMap, PortDesc, Registry};

/// `triggers` のポートに来たノートごとにパン位置を変える (同じ位置の和音は 1 回)。
/// mode: random はノートごとに -depth〜depth (決定的)、alternate は右左右左…
pub struct Notepan;

struct NotepanFx {
    alternate: bool,
    depth: f32,
    /// 受けたノートの位置の数
    i: usize,
    /// `event` で受けたノートの頭 (次の `process` の頭の位置)
    hit: bool,
    pan: f32,
    target: f32,
    rng: u32,
}

impl EffectKind for Notepan {
    fn name(&self) -> &str {
        "notepan"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            choice("mode", "random", &["random", "alternate"]),
            num("depth", 0.5),
        ];
        P
    }
    fn inputs(&self) -> &[PortDesc] {
        const I: &[PortDesc] = &[PortDesc::events("triggers")];
        I
    }
    fn create(&self, p: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(NotepanFx {
            alternate: p.text("mode")? == "alternate",
            depth: p.num("depth")?,
            i: 0,
            hit: false,
            pan: 0.0,
            target: 0.0,
            rng: 0x2545_f491,
        }))
    }
}

impl Effect for NotepanFx {
    fn set(&mut self, _: usize, v: f32) {
        self.depth = v;
    }
    fn event(&mut self, e: &BlockEvent) {
        if matches!(e, BlockEvent::NoteOn { .. }) {
            self.hit = true;
        }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let smooth = 1.0 - (-1.0 / (0.003 * ctx.sr)).exp(); // 3ms で移動 (クリック防止)
        for i in 0..l.len() {
            if i == 0 && std::mem::take(&mut self.hit) {
                self.i += 1;
                let d = self.depth.clamp(0.0, 1.0);
                self.target = if !self.alternate {
                    d * rand(&mut self.rng)
                } else if self.i % 2 == 1 {
                    d
                } else {
                    -d
                };
            }
            self.pan += (self.target - self.pan) * smooth;
            l[i] *= (1.0 - self.pan).min(1.0);
            r[i] *= (1.0 + self.pan).min(1.0);
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Notepan)
}

ibgm_sdk::export_plugin!(register);
