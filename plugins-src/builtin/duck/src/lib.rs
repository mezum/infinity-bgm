//! 組み込みのエフェクト `duck` (`cargo xtask wasm` が plugins/builtin/duck/duck.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::{num, text};
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry, Source};

/// サイドチェインダッキング。source トラックのノート頭で音量を下げ、release 拍かけて戻す。
/// source が空なら何もしない
pub struct Duck;

struct DuckFx {
    depth: f32,
    release: f32,
    triggers: Vec<u64>,
    i: usize,
    gain: f32,
    rel: f32,
}

impl EffectKind for Duck {
    fn name(&self) -> &str {
        "duck"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            text("source", "kick"),
            num("depth", 0.6),
            num("release", 0.5),
        ];
        P
    }
    fn source(&self) -> Source {
        Source::Notes {
            self_if_empty: false,
        }
    }
    fn create(&self, p: &ParamMap, _: f32, triggers: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(DuckFx {
            depth: p.num("depth")?,
            release: p.num("release")?,
            triggers,
            i: 0,
            gain: 1.0,
            rel: 1.0,
        }))
    }
}

impl Effect for DuckFx {
    fn set(&mut self, i: usize, v: f32) {
        match i {
            1 => self.depth = v,
            _ => self.release = v,
        }
    }
    fn control(&mut self, ctx: &Ctx) {
        self.rel = self.release.max(0.01) * ctx.spb;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let (triggers, ti) = (&self.triggers, &mut self.i);
        let smooth = 1.0 - (-1.0 / (0.002 * ctx.sr)).exp(); // 2ms で追従 (クリック防止)
        for i in 0..l.len() {
            let pos = ctx.frame + i as u64;
            while *ti + 1 < triggers.len() && triggers[*ti + 1] <= pos {
                *ti += 1;
            }
            let target = match triggers.get(*ti) {
                Some(&t) if t <= pos => {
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
