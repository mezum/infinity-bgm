//! 組み込みのエフェクト `ott` (`cargo xtask wasm` が plugins/builtin/ott/ott.wasm に置く)。
//! 3 帯域の上下方向のコンプレッサー (issue #27 の 1 番、docs/sound_issues_plan.md の P4)。
//! 4 次 Linkwitz-Riley で低域・中域・高域に分け (`ibgm_xover::Split3`。3 つの和は全域通過)、帯域ごとに
//! 左右リンクのピークの包絡から、`above` より上は下向き (`down_ratio`)、`below` より下は上向き (`up_ratio`、最大 `up_max`) に圧縮する。
//! 圧縮の量 (dB) に `depth` を掛け、帯域ごとのゲインを足す。`mix` は全域通過にそろえた元の音と混ぜる
//! (元の音をそのまま混ぜるとクロスオーバーの付近で打ち消し合うため)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める

use ibgm_dsp::params::num;
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};
use ibgm_xover::Split3;

#[inline]
fn db_to_lin(db: f32) -> f32 {
    (db * (std::f32::consts::LN_10 / 20.0)).exp()
}

pub struct Ott;

/// 並びは `OttFx::v` の番号と同じ
const PARAMS: &[ParamDesc] = &[
    // クロスオーバー (Hz)
    num("cross_low", 120.0),
    num("cross_high", 2500.0),
    // 下向きの圧縮のしきい値 (dB) と比
    num("above", -24.0),
    num("down_ratio", 8.0),
    // 上向きの圧縮のしきい値 (dB) と比、持ち上げの上限 (dB)
    num("below", -36.0),
    num("up_ratio", 3.0),
    num("up_max", 18.0),
    // 包絡の時定数 (ms)
    num("attack", 5.0),
    num("release", 120.0),
    // 帯域ごとの出力のゲイン (dB)
    num("low_gain", 0.0),
    num("mid_gain", 0.0),
    num("high_gain", 0.0),
    // 圧縮の量 (0 で圧縮しない、1 でしきい値と比のとおり)
    num("depth", 1.0),
    // 圧縮した音の割合
    num("mix", 1.0),
];

const CROSS_LOW: usize = 0;
const CROSS_HIGH: usize = 1;
const ABOVE: usize = 2;
const DOWN_RATIO: usize = 3;
const BELOW: usize = 4;
const UP_RATIO: usize = 5;
const UP_MAX: usize = 6;
const ATTACK: usize = 7;
const RELEASE: usize = 8;
const GAIN: usize = 9;
const DEPTH: usize = 12;
const MIX: usize = 13;

struct OttFx {
    v: [f32; 14],
    split: [Split3; 2],
    /// 帯域ごとの包絡 (線形のピーク)
    env: [f32; 3],
    att: f32,
    rel: f32,
}

impl EffectKind for Ott {
    fn name(&self) -> &str {
        "ott"
    }
    fn params(&self) -> &[ParamDesc] {
        PARAMS
    }
    fn create(&self, p: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
        let mut v = [0.0; 14];
        for (i, d) in PARAMS.iter().enumerate() {
            v[i] = p.num(d.name)?;
        }
        Ok(Box::new(OttFx {
            v,
            split: Default::default(),
            env: [0.0; 3],
            att: 0.0,
            rel: 0.0,
        }))
    }
}

impl OttFx {
    /// 包絡のレベル (dBFS) → 圧縮の量 (dB。負で下げる、正で持ち上げる)
    fn curve(&self, x: f32) -> f32 {
        let v = &self.v;
        let down = if x > v[ABOVE] {
            -(x - v[ABOVE]) * (1.0 - 1.0 / v[DOWN_RATIO].max(1.0))
        } else {
            0.0
        };
        let up = if x < v[BELOW] {
            ((v[BELOW] - x) * (1.0 - 1.0 / v[UP_RATIO].max(1.0))).min(v[UP_MAX].max(0.0))
        } else {
            0.0
        };
        down + up
    }
}

impl Effect for OttFx {
    fn set(&mut self, i: usize, v: f32) {
        self.v[i] = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        let sr = ctx.sr;
        let tc = |ms: f32| (-1.0 / (ms.max(0.05) * 0.001 * sr)).exp();
        self.att = tc(self.v[ATTACK]);
        self.rel = tc(self.v[RELEASE]);
        for s in &mut self.split {
            s.set(
                self.v[CROSS_LOW],
                self.v[CROSS_HIGH].max(self.v[CROSS_LOW]),
                sr,
            );
        }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let (depth, mix) = (self.v[DEPTH], self.v[MIX].clamp(0.0, 1.0));
        for i in 0..l.len() {
            let bl = self.split[0].run(l[i]);
            let br = self.split[1].run(r[i]);
            let (mut wl, mut wr) = (0.0, 0.0);
            for b in 0..3 {
                let pk = bl[b].abs().max(br[b].abs());
                let co = if pk > self.env[b] { self.att } else { self.rel };
                let e = pk + (self.env[b] - pk) * co;
                self.env[b] = if e < 1e-12 { 0.0 } else { e };
                let lvl = if self.env[b] > 0.0 {
                    20.0 * self.env[b].log10()
                } else {
                    -240.0
                };
                let g = db_to_lin(depth * self.curve(lvl) + self.v[GAIN + b]);
                wl += bl[b] * g;
                wr += br[b] * g;
            }
            let (dl, dr) = (bl.iter().sum::<f32>(), br.iter().sum::<f32>());
            l[i] = dl + (wl - dl) * mix;
            r[i] = dr + (wr - dr) * mix;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Ott)
}

ibgm_sdk::export_plugin!(register);

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::{CTRL, Value};
    use std::f32::consts::TAU;

    const SR: f32 = 48_000.0;

    fn run(set: &[(&str, f32)], x: &[f32]) -> Vec<f32> {
        let mut p = ParamMap::defaults(PARAMS);
        for (n, v) in set {
            p.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = Value::Num(*v);
        }
        let mut fx = Ott.create(&p, SR).unwrap();
        let (mut l, mut r) = (x.to_vec(), x.to_vec());
        for (i, (bl, br)) in l.chunks_mut(CTRL).zip(r.chunks_mut(CTRL)).enumerate() {
            let ctx = Ctx {
                sr: SR,
                spb: 24_000.0,
                beat: 0.0,
                frame: (i * CTRL) as u64,
            };
            fx.control(&ctx);
            fx.process(bl, br, None, &ctx);
        }
        assert_eq!(l, r);
        l
    }

    fn sine(f: f32, db: f32) -> Vec<f32> {
        let a = db_to_lin(db);
        (0..48_000)
            .map(|i| a * (TAU * f * i as f32 / SR).sin())
            .collect()
    }

    /// 後半のピークに当たるレベル (dB。RMS + 3.01)
    fn level(x: &[f32]) -> f32 {
        let h = &x[x.len() / 2..];
        10.0 * (h.iter().map(|v| v * v).sum::<f32>() / h.len() as f32).log10() + 3.01
    }

    /// 3 帯域に分けて足しただけの音 (全域通過)
    fn allpass(x: &[f32]) -> Vec<f32> {
        let mut s = Split3::default();
        s.set(120.0, 2500.0, SR);
        x.iter().map(|v| s.run(*v).iter().sum()).collect()
    }

    /// 静特性 (attack をほぼ 0 にして包絡をピークに合わせる。既定の 5 ms では包絡がピークに届かず、圧縮は浅くなる)
    #[test]
    fn downward_and_upward_amounts() {
        let at = |x: &[f32], set: &[(&str, f32)]| {
            let mut s = vec![("attack", 0.05)];
            s.extend_from_slice(set);
            level(&run(&s, x))
        };
        // 中域の中ほど (550 Hz)。−6 dB は above (−24) を 18 dB 超え、比 8 で 15.75 dB 下がる
        // (ほかの帯域へ漏れた −59 dB は持ち上がって足されるので、ここは up_max 0 で比べる)
        let y = at(&sine(550.0, -6.0), &[("up_max", 0.0)]);
        assert!((y + 21.75).abs() < 0.5, "{y}");
        // −60 dB は below (−36) を 24 dB 下回り、比 3 で 16 dB 持ち上がる
        let y = at(&sine(550.0, -60.0), &[]);
        assert!((y + 44.0).abs() < 0.5, "{y}");
        // 持ち上げは up_max まで: −90 dB → +18 dB
        let y = at(&sine(550.0, -90.0), &[]);
        assert!((y + 72.0).abs() < 0.5, "{y}");
        // しきい値の間 (−30 dB) は変わらない。depth 0.5 は dB で半分
        let y = at(&sine(550.0, -30.0), &[]);
        assert!((y + 30.0).abs() < 0.3, "{y}");
        let y = at(&sine(550.0, -6.0), &[("depth", 0.5), ("up_max", 0.0)]);
        assert!((y + 13.875).abs() < 0.5, "{y}");
        // 既定の attack (5 ms) でも下向きに効く (静特性より浅い)
        let y = level(&run(&[("up_max", 0.0)], &sine(550.0, -6.0)));
        assert!((-21.75..-15.0).contains(&y), "{y}");
        // 帯域ごと: 30 Hz は低域のゲインだけが効く
        let y = at(
            &sine(30.0, -30.0),
            &[("depth", 0.0), ("low_gain", 6.0), ("mid_gain", -20.0)],
        );
        assert!((y + 24.0).abs() < 0.3, "{y}");
    }

    /// depth 0 (帯域のゲイン 0) と mix 0 は、帯域に分けて足しただけの音 (振幅が平らな全域通過) と同じ
    #[test]
    fn depth_or_mix_zero_is_allpass() {
        let x: Vec<f32> = (0..20_000)
            .map(|i| (i as f32 * 0.013).sin() * 0.7 + (i as f32 * 0.31).sin() * 0.2)
            .collect();
        let ap = allpass(&x);
        let d = run(&[("depth", 0.0)], &x);
        let m = run(&[("mix", 0.0)], &x);
        for i in 0..x.len() {
            assert!(
                (d[i] - ap[i]).abs() < 1e-6 && (m[i] - ap[i]).abs() < 1e-6,
                "{i}"
            );
        }
    }

    #[test]
    fn silence_stays_silent() {
        assert!(run(&[], &[0.0; 1000]).iter().all(|v| *v == 0.0));
    }
}
