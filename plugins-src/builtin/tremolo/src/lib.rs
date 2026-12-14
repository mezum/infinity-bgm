//! 組み込みのエフェクト `tremolo` (`cargo xtask wasm` が plugins/builtin/tremolo/tremolo.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::{choice, num, wave};
use ibgm_dsp::{Lfo, LfoWave, ends, lerp};
use ibgm_sdk::{CTRL, Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

/// トレモロ。depth 0〜1 (1 で無音まで下がる)。phase 0.5 で左右逆相 = オートパン
pub struct Tremolo;

struct TremoloFx {
    depth: f32,
    rate: f32,
    sync: f32,
    wave: LfoWave,
    phase: f32,
    lfo: Lfo,
    v: [[f32; 2]; 2],
}

impl EffectKind for Tremolo {
    fn name(&self) -> &str {
        "tremolo"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("depth", 0.5),
            num("rate", 4.0),
            num("sync", 0.0),
            choice("wave", "sine", LfoWave::NAMES),
            num("phase", 0.0),
        ];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(TremoloFx {
            depth: p.num("depth")?,
            rate: p.num("rate")?,
            sync: p.num("sync")?,
            wave: wave(p)?,
            phase: p.num("phase")?,
            lfo: Lfo::default(),
            v: [[0.0; 2]; 2],
        }))
    }
}

impl Effect for TremoloFx {
    fn set(&mut self, i: usize, v: f32) {
        *match i {
            0 => &mut self.depth,
            1 => &mut self.rate,
            2 => &mut self.sync,
            _ => &mut self.phase,
        } = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        self.lfo.control(self.rate, self.sync, ctx);
        self.v = ends(&self.lfo, self.wave, self.phase);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let off = (ctx.frame % CTRL as u64) as usize;
        let depth = self.depth.clamp(0.0, 1.0);
        for i in 0..l.len() {
            l[i] *= 1.0 - depth * (0.5 + 0.5 * lerp(self.v[0], off, i));
            r[i] *= 1.0 - depth * (0.5 + 0.5 * lerp(self.v[1], off, i));
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Tremolo)
}

ibgm_sdk::export_plugin!(register);
