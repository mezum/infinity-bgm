//! 組み込みのエフェクト `comp` (`cargo xtask wasm` が plugins/builtin/comp/comp.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::num;
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, PortDesc, Registry};

#[inline]
fn db_to_lin(db: f32) -> f32 {
    (db * (std::f32::consts::LN_10 / 20.0)).exp()
}

/// コンプレッサー (ピーク検出、ステレオリンク)。threshold / knee / makeup は dB、attack / release は ms。
/// `sidechain` のポートにつないだ信号で検出する (サイドチェイン。つないでいなければ自分の入力で検出)
pub struct Comp;

struct CompFx {
    threshold: f32,
    ratio: f32,
    attack: f32,
    release: f32,
    knee: f32,
    makeup: f32,
    mix: f32,
    env: f32,
    att: f32,
    rel: f32,
    /// これ未満のピークは計算せずゲインリダクション 0 (ニーの下端)
    lin_lo: f32,
    makeup_lin: f32,
}

impl EffectKind for Comp {
    fn name(&self) -> &str {
        "comp"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("threshold", -18.0),
            num("ratio", 4.0),
            num("attack", 5.0),
            num("release", 120.0),
            num("knee", 6.0),
            num("makeup", 0.0),
            num("mix", 1.0),
        ];
        P
    }
    fn inputs(&self) -> &[PortDesc] {
        const I: &[PortDesc] = &[PortDesc::stereo("sidechain")];
        I
    }
    fn create(&self, p: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(CompFx {
            threshold: p.num("threshold")?,
            ratio: p.num("ratio")?,
            attack: p.num("attack")?,
            release: p.num("release")?,
            knee: p.num("knee")?,
            makeup: p.num("makeup")?,
            mix: p.num("mix")?,
            env: 0.0,
            att: 0.0,
            rel: 0.0,
            lin_lo: 0.0,
            makeup_lin: 0.0,
        }))
    }
}

impl CompFx {
    /// 静特性: 入力レベル x (dBFS) → ゲインリダクション (dB、0 以上)。ソフトニー
    fn gr(&self, x: f32) -> f32 {
        let over = x - self.threshold;
        let w = self.knee.max(0.0);
        let k = 1.0 - 1.0 / self.ratio.max(1.0);
        if 2.0 * over <= -w {
            0.0
        } else if w > 0.0 && 2.0 * over.abs() <= w {
            k * (over + w / 2.0).powi(2) / (2.0 * w)
        } else {
            k * over
        }
    }
}

impl Effect for CompFx {
    fn set(&mut self, i: usize, v: f32) {
        *match i {
            0 => &mut self.threshold,
            1 => &mut self.ratio,
            2 => &mut self.attack,
            3 => &mut self.release,
            4 => &mut self.knee,
            5 => &mut self.makeup,
            _ => &mut self.mix,
        } = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        let sr = ctx.sr;
        let tc = |ms: f32| (-1.0 / (ms.max(0.05) * 0.001 * sr)).exp();
        self.att = tc(self.attack);
        self.rel = tc(self.release);
        self.lin_lo = db_to_lin(self.threshold - self.knee.max(0.0) / 2.0);
        self.makeup_lin = db_to_lin(self.makeup);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], sc: Option<[&[f32]; 2]>, _: &Ctx) {
        let mix = self.mix.clamp(0.0, 1.0);
        for i in 0..l.len() {
            let (kl, kr) = match sc {
                Some(k) => (k[0][i], k[1][i]),
                None => (l[i], r[i]),
            };
            let pk = kl.abs().max(kr.abs());
            let gr = if pk <= self.lin_lo {
                0.0
            } else {
                self.gr(20.0 * pk.log10())
            };
            let co = if gr > self.env { self.att } else { self.rel };
            self.env = gr + (self.env - gr) * co;
            if self.env < 1e-6 {
                self.env = 0.0;
            }
            let g = if self.env == 0.0 {
                self.makeup_lin
            } else {
                db_to_lin(self.makeup - self.env)
            };
            l[i] += (l[i] * g - l[i]) * mix;
            r[i] += (r[i] * g - r[i]) * mix;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Comp)
}

ibgm_sdk::export_plugin!(register);
