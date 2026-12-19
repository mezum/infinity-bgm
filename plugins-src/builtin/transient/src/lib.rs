//! 組み込みのエフェクト `transient` (`cargo xtask wasm` が plugins/builtin/transient/transient.wasm に置く)。
//! トランジェントシェイパー (issue #27 の 2 番、docs/sound_issues_plan.md の P6)。しきい値は無く、入力の大きさに依らず同じだけ効く。
//!
//! 包絡 p は左右の大きい方の |x| の 20 ms の窓の最大 (25 Hz より上の定常の音では一定 = 揺れない)。そこから 2 つの遅い包絡を作る:
//! - アタック: a は p へ `attack_time` で上がり、下がるときはすぐ p に付く。立ち上がりの直後だけ p > a で、ra = 1 − a / p (0〜1)
//! - サステイン: s は p へすぐ上がり、下がるときは `sustain_time` でゆっくり下がる。減衰の途中だけ s > p で、rs = 1 − p / s (0〜1)
//!
//! ゲイン (dB) = `attack` × ra + `sustain` × rs を元の音に掛ける (遅れなし。ゲインが跳ぶのは p が跳ぶ立ち上がりの瞬間だけ)。比だけを見るので、
//! 入力を何倍にしても効き方は同じ。`attack`・`sustain` が 0 なら素通し (1 ビットも同じ)

use ibgm_dsp::params::num;
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};
use std::collections::VecDeque;

pub struct Transient;

/// 並びは譜面の書き出しの順。`set` の番号も同じ
const PARAMS: &[ParamDesc] = &[
    // 立ち上がりのゲイン (dB、負で抑える)
    num("attack", 0.0),
    // 減衰の途中のゲイン (dB、負で引き締める)
    num("sustain", 0.0),
    // アタックとみなす長さ (ms)
    num("attack_time", 20.0),
    // サステインの基準がゆっくり下がる時定数 (ms)
    num("sustain_time", 300.0),
];

/// 包絡の窓 (秒): 25 Hz の半周期。これより高い定常の音では窓の最大が一定
const WINDOW: f32 = 0.02;

struct TrFx {
    v: [f32; 4],
    sr: f32,
    /// 窓の最大 (番号と値の単調な列)
    maxes: VecDeque<(u64, f32)>,
    w: u64,
    n: u64,
    a: f32,
    s: f32,
    /// 係数 (a の上がり、s の下がり)
    ka: f32,
    ks: f32,
}

fn coef(sec: f32, sr: f32) -> f32 {
    1.0 - (-1.0 / (sec * sr)).exp()
}

impl EffectKind for Transient {
    fn name(&self) -> &str {
        "transient"
    }
    fn params(&self) -> &[ParamDesc] {
        PARAMS
    }
    fn create(&self, p: &ParamMap, sr: f32) -> Result<Box<dyn Effect>, String> {
        let mut v = [0.0; 4];
        for (i, d) in PARAMS.iter().enumerate() {
            v[i] = p.num(d.name)?;
        }
        let w = ((WINDOW * sr).round() as u64).max(1);
        Ok(Box::new(TrFx {
            v,
            sr,
            maxes: VecDeque::with_capacity(w as usize + 1),
            w,
            n: 0,
            a: 0.0,
            s: 0.0,
            ka: 0.0,
            ks: 0.0,
        }))
    }
}

impl Effect for TrFx {
    fn set(&mut self, i: usize, v: f32) {
        self.v[i] = v;
    }
    fn control(&mut self, _: &Ctx) {
        self.ka = coef(self.v[2].clamp(1.0, 500.0) * 0.001, self.sr);
        self.ks = coef(self.v[3].clamp(10.0, 5000.0) * 0.001, self.sr);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let att = self.v[0].clamp(-24.0, 24.0);
        let sus = self.v[1].clamp(-24.0, 24.0);
        for (x, y) in l.iter_mut().zip(r.iter_mut()) {
            let m = x.abs().max(y.abs());
            while self.maxes.back().is_some_and(|b| b.1 <= m) {
                self.maxes.pop_back();
            }
            self.maxes.push_back((self.n, m));
            while self.maxes[0].0 + self.w <= self.n {
                self.maxes.pop_front();
            }
            self.n += 1;
            let p = self.maxes[0].1;
            self.a = if p > self.a {
                self.a + (p - self.a) * self.ka
            } else {
                p
            };
            self.s = if p > self.s {
                p
            } else {
                self.s + (p - self.s) * self.ks
            };
            let ra = if p > 0.0 { 1.0 - self.a / p } else { 0.0 };
            let rs = if self.s > 0.0 { 1.0 - p / self.s } else { 0.0 };
            // ponytail: ゲインは滑らかにしない (1 ms で滑らかにすると、前の余韻の sustain が次の頭に 2 dB 残った)。
            // 持続音の上で打音が来たときのクリックが気になれば、先読み (数 ms 遅らせる) で頭に合わせて滑らかにする
            let k = 10f32.powf((att * ra + sus * rs) / 20.0);
            *x *= k;
            *y *= k;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Transient)
}

ibgm_sdk::export_plugin!(register);

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::{CTRL, Value};
    use std::f64::consts::TAU;

    const SR: f32 = 48_000.0;

    fn run(set: &[(&str, f32)], x: &[f32]) -> Vec<f32> {
        let mut p = ParamMap::defaults(PARAMS);
        for (n, v) in set {
            p.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = Value::Num(*v);
        }
        let mut fx = Transient.create(&p, SR).unwrap();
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

    fn sine(f: f64, a: f32, len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| a * (TAU * f * i as f64 / SR as f64).sin() as f32)
            .collect()
    }

    /// 打音: 無音から立ち上がり 50 ms で減衰する 200 Hz を 0.25 秒ごとに 4 回
    fn hits(a: f32) -> Vec<f32> {
        (0..48_000)
            .map(|i| {
                let t = (i % 12_000) as f32 / SR;
                a * (-t / 0.05).exp() * (TAU * 200.0 * i as f64 / SR as f64).sin() as f32
            })
            .collect()
    }

    fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |m, v| m.max(v.abs()))
    }
    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }
    fn db(a: f32, b: f32) -> f32 {
        20.0 * (a / b).log10()
    }

    /// attack・sustain が 0 なら 1 ビットも同じ
    #[test]
    fn zero_is_bypass() {
        let mut s = 5u32;
        let mut x = hits(0.8);
        for v in &mut x {
            *v += 0.1 * ibgm_dsp::rand(&mut s);
        }
        assert_eq!(run(&[("attack_time", 5.0)], &x), x);
    }

    /// 頭 (各打の最初の 10 ms) のピークが attack で上下し、余韻 (60〜200 ms) の RMS が sustain で上下する。
    /// attack は余韻をほとんど変えず、sustain は頭をほとんど変えない
    #[test]
    fn attack_and_sustain_move_head_and_tail() {
        let x = hits(0.5);
        let head = |y: &[f32]| peak(&y[12_000..12_480]);
        let tail = |y: &[f32]| rms(&y[12_000 + 2880..12_000 + 9600]);
        for (set, dh, dt) in [
            (("attack", 6.0), 3.0f32, 0.0f32),
            (("attack", -6.0), -3.0, 0.0),
            (("sustain", 6.0), 0.0, 2.0),
            (("sustain", -6.0), 0.0, -2.0),
        ] {
            let y = run(&[set], &x);
            let (h, t) = (db(head(&y), head(&x)), db(tail(&y), tail(&x)));
            println!("{set:?}: 頭 {h:+.2} dB、余韻 {t:+.2} dB");
            for (got, want) in [(h, dh), (t, dt)] {
                if want == 0.0 {
                    assert!(got.abs() < 1.0, "{set:?}: {h} {t}");
                } else {
                    assert!(got * want.signum() > want.abs(), "{set:?}: {h} {t}");
                }
            }
        }
    }

    /// 定常のサイン (40 Hz・100 Hz・1 kHz) は、立ち上がりの後はほぼ変わらない
    #[test]
    fn steady_sine_is_kept() {
        for f in [40.0, 100.0, 1000.0] {
            let x = sine(f, 0.5, 48_000);
            let y = run(&[("attack", 12.0), ("sustain", 12.0)], &x);
            let d = x[24_000..]
                .iter()
                .zip(&y[24_000..])
                .fold(0f32, |m, (a, b)| m.max((a - b).abs()));
            println!("{f} Hz: 差の最大 {d:e}");
            assert!(d < 0.5 * 0.01, "{f} Hz: {d}");
        }
    }

    /// 入力を 1/100 にしても、出力は 1/100 になるだけ (しきい値が無い)
    #[test]
    fn level_independent() {
        let set = [("attack", 9.0), ("sustain", -6.0)];
        let x = hits(0.9);
        let small: Vec<f32> = x.iter().map(|v| v * 0.01).collect();
        let (a, b) = (run(&set, &x), run(&set, &small));
        let d = a
            .iter()
            .zip(&b)
            .fold(0f32, |m, (a, b)| m.max((a * 0.01 - b).abs()));
        assert!(d < 1e-6, "{d}");
    }
}
