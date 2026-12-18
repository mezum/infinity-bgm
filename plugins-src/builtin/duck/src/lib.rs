//! 組み込みのエフェクト `duck` (`cargo xtask wasm` が plugins/builtin/duck/duck.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::num;
use ibgm_sdk::{BlockEvent, Ctx, Effect, EffectKind, ParamDesc, ParamMap, PortDesc, Registry};

/// サイドチェインダッキング。`triggers` のポートに来たノートの頭で音量を下げ、release 拍かけて戻す。
/// つないでいなければ何もしない
pub struct Duck;

struct DuckFx {
    depth: f32,
    release: f32,
    /// 最後のノートの頭 (曲頭からのサンプル位置)
    last: Option<u64>,
    /// `event` で受けたノートの頭 (次の `process` の頭の位置)
    hit: bool,
    gain: f32,
    rel: f32,
}

impl EffectKind for Duck {
    fn name(&self) -> &str {
        "duck"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("depth", 0.6), num("release", 0.5)];
        P
    }
    fn inputs(&self) -> &[PortDesc] {
        const I: &[PortDesc] = &[PortDesc::events("triggers")];
        I
    }
    fn create(&self, p: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(DuckFx {
            depth: p.num("depth")?,
            release: p.num("release")?,
            last: None,
            hit: false,
            gain: 1.0,
            rel: 1.0,
        }))
    }
}

impl Effect for DuckFx {
    fn set(&mut self, i: usize, v: f32) {
        match i {
            0 => self.depth = v,
            _ => self.release = v,
        }
    }
    fn control(&mut self, ctx: &Ctx) {
        self.rel = self.release.max(0.01) * ctx.spb;
    }
    fn event(&mut self, e: &BlockEvent) {
        if matches!(e, BlockEvent::NoteOn { .. }) {
            self.hit = true;
        }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        if std::mem::take(&mut self.hit) {
            self.last = Some(ctx.frame);
        }
        let smooth = 1.0 - (-1.0 / (0.002 * ctx.sr)).exp(); // 2ms で追従 (クリック防止)
        for i in 0..l.len() {
            let pos = ctx.frame + i as u64;
            let target = match self.last {
                Some(t) => {
                    let x = ((pos - t) as f32 / self.rel).min(1.0);
                    1.0 - self.depth * (1.0 - x) * (1.0 - x)
                }
                _ => 1.0,
            };
            self.gain += (target - self.gain) * smooth;
            l[i] *= self.gain;
            r[i] *= self.gain;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Duck)
}

ibgm_sdk::export_plugin!(register);
