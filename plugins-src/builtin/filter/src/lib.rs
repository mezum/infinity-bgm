//! 組み込みのエフェクト `filter` (`cargo xtask wasm` が plugins/builtin/filter/filter.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::{choice, num};
use ibgm_dsp::{FilterMode, Svf};
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

/// 状態変数フィルタ (DJ 風スイープ用)
pub struct Filter;

struct FilterFx {
    mode: FilterMode,
    cutoff: f32,
    reso: f32,
    f: [Svf; 2],
}

impl EffectKind for Filter {
    fn name(&self) -> &str {
        "filter"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            choice("mode", "lp", FilterMode::SVF_NAMES),
            num("cutoff", 20000.0),
            num("reso", 0.1),
        ];
        P
    }
    fn create(&self, p: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
        let m = p.text("mode")?;
        Ok(Box::new(FilterFx {
            mode: FilterMode::from_name(m)
                .filter(|_| FilterMode::SVF_NAMES.contains(&m))
                .ok_or_else(|| format!("mode '{m}' はありません"))?,
            cutoff: p.num("cutoff")?,
            reso: p.num("reso")?,
            f: [Svf::default(); 2],
        }))
    }
}

impl Effect for FilterFx {
    fn set(&mut self, i: usize, v: f32) {
        match i {
            1 => self.cutoff = v,
            _ => self.reso = v,
        }
    }
    fn control(&mut self, ctx: &Ctx) {
        let (cutoff, reso) = (self.cutoff, self.reso);
        self.f.iter_mut().for_each(|f| f.set(cutoff, reso, ctx.sr))
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let f = &mut self.f;
        for i in 0..l.len() {
            l[i] = f[0].process(l[i], self.mode);
            r[i] = f[1].process(r[i], self.mode);
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Filter)
}

ibgm_sdk::export_plugin!(register);
