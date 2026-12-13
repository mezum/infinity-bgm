//! 他のトラックを参照するもの: comp (サイドチェインの信号)・duck・notepan (ノートの開始位置)

use crate::{choice, num};
use ibgm_dsp::rand;
use ibgm_sdk::{Ctx, Effect, EffectKind, Param, ParamDesc, ParamMap, Source};

const fn text(name: &'static str, v: &'static str) -> ParamDesc {
    ParamDesc {
        name,
        default: Param::Text(v),
    }
}

#[inline]
fn db_to_lin(db: f32) -> f32 {
    (db * (std::f32::consts::LN_10 / 20.0)).exp()
}

/// コンプレッサー (ピーク検出、ステレオリンク)。threshold / knee / makeup は dB、attack / release は ms。
/// source にトラック名を書くと、そのトラックの信号 (fx 通過後・volume 前) で検出する (サイドチェイン)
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
            text("source", ""),
        ];
        P
    }
    fn source(&self) -> Source {
        Source::Signal
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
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

/// ノートごとにパン位置を変える。source を省略するとそのトラック自身のノートで切り替える。
/// mode: random はノートごとに -depth〜depth (決定的)、alternate は右左右左…
pub struct Notepan;

struct NotepanFx {
    alternate: bool,
    depth: f32,
    triggers: Vec<u64>,
    i: usize,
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
            text("source", ""),
        ];
        P
    }
    fn source(&self) -> Source {
        Source::Notes {
            self_if_empty: true,
        }
    }
    fn create(&self, p: &ParamMap, _: f32, triggers: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(NotepanFx {
            alternate: p.text("mode")? == "alternate",
            depth: p.num("depth")?,
            triggers,
            i: 0,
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
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let smooth = 1.0 - (-1.0 / (0.003 * ctx.sr)).exp(); // 3ms で移動 (クリック防止)
        for i in 0..l.len() {
            let pos = ctx.frame + i as u64;
            while self.i < self.triggers.len() && self.triggers[self.i] <= pos {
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
