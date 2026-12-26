//! 組み込みのエフェクト `eq` (`cargo xtask wasm` が plugins/builtin/eq/eq.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::{choice, num};
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, PortDesc, Registry};
use std::f32::consts::PI;

/// パラメトリック EQ (RBJ biquad)。low / high はシェルフ、mid / mid2 はピーキング (dB)。
/// hp / lp はハイパス / ローパス (Hz、0 で無効。傾きは `hp_slope`・`lp_slope` の 12〜48 dB/oct)、notch はノッチ (Hz、0 で無効)。
/// `channel` で L/R・Mid・Side のどれに掛けるかを選ぶ。`dyn_range` ≠ 0 なら mid2 のゲインを帯域の大きさ (か `sidechain`) で動かす (Dynamic EQ)
pub struct Eq;

/// パラメータ (`params()` の番号)
const LOW: usize = 0;
const MID: usize = 1;
const HIGH: usize = 2;
const LOW_FREQ: usize = 3;
const MID_FREQ: usize = 4;
const HIGH_FREQ: usize = 5;
const MID_Q: usize = 6;
const MID2: usize = 7;
const MID2_FREQ: usize = 8;
const MID2_Q: usize = 9;
const HP: usize = 10;
const LP: usize = 11;
const HP_SLOPE: usize = 12;
const LP_SLOPE: usize = 13;
const NOTCH: usize = 14;
const NOTCH_Q: usize = 15;
const DYN_RANGE: usize = 16;
const DYN_THRESHOLD: usize = 17;
const DYN_ATTACK: usize = 18;
const DYN_RELEASE: usize = 19;
/// 数値のパラメータの数 (この後ろに選択肢の `channel`)
const NUMS: usize = 20;

/// `channel` の選択肢
const CHANNELS: &[&str] = &["stereo", "mid", "side"];

/// biquad の並び (左右それぞれ): low・mid・high・mid2・hp × 4 段・lp × 4 段・notch
const B_HP: usize = 4;
const B_LP: usize = 8;
const B_NOTCH: usize = 12;
const BANDS: usize = 13;

struct EqFx {
    p: [f32; NUMS],
    /// 0 = stereo (L・R)、1 = mid、2 = side
    channel: usize,
    bq: Box<[[Biquad; BANDS]; 2]>,
    /// hp / lp の段数 (2 次の段。傾き 12 dB/oct ごとに 1 段)
    stages: [usize; 2],
    /// Dynamic EQ の検出のバンドパス (左右) と包絡 (振幅)、時定数の係数
    det: [Biquad; 2],
    env: f32,
    att: f32,
    rel: f32,
    /// 係数を計算したときのパラメータ (係数の計算は重いので、変わったときだけ計算し直す)
    prev: Option<[f32; NUMS]>,
    /// 前の control から set が来たか (来ていなければ比べもしない。WASM では比べるだけでも目立つ)
    dirty: bool,
}

impl EffectKind for Eq {
    fn name(&self) -> &str {
        "eq"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("low", 0.0),
            num("mid", 0.0),
            num("high", 0.0),
            num("low_freq", 150.0),
            num("mid_freq", 1000.0),
            num("high_freq", 6000.0),
            num("mid_q", 0.8),
            num("mid2", 0.0),
            num("mid2_freq", 2500.0),
            num("mid2_q", 1.0),
            num("hp", 0.0),
            num("lp", 0.0),
            num("hp_slope", 12.0),
            num("lp_slope", 12.0),
            num("notch", 0.0),
            num("notch_q", 4.0),
            num("dyn_range", 0.0),
            num("dyn_threshold", -24.0),
            num("dyn_attack", 5.0),
            num("dyn_release", 120.0),
            choice("channel", "stereo", CHANNELS),
        ];
        P
    }
    fn inputs(&self) -> &[PortDesc] {
        const I: &[PortDesc] = &[PortDesc::stereo("sidechain")];
        I
    }
    fn create(&self, p: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
        let mut v = [0.0; NUMS];
        for (x, d) in v.iter_mut().zip(self.params()) {
            *x = p.num(d.name)?;
        }
        Ok(Box::new(EqFx {
            p: v,
            channel: ibgm_dsp::params::pick(p, "channel", CHANNELS)?,
            bq: Box::new([[Biquad::default(); BANDS]; 2]),
            stages: [1, 1],
            det: [Biquad::default(); 2],
            env: 0.0,
            att: 0.0,
            rel: 0.0,
            prev: None,
            dirty: true,
        }))
    }
}

/// 傾き (dB/oct) → 2 次の段の数 (12 → 1 段 … 48 → 4 段)
fn stages(slope: f32) -> usize {
    ((slope / 12.0).round() as usize).clamp(1, 4)
}

/// n 段 (2n 次) の Butterworth の k 段目の Q。1 段なら今までの 0.707 (同じ値) を使う
fn butter_q(n: usize, k: usize) -> f32 {
    if n == 1 {
        std::f32::consts::FRAC_1_SQRT_2
    } else {
        1.0 / (2.0 * ((2 * k + 1) as f32 * PI / (4 * n) as f32).sin())
    }
}

impl Effect for EqFx {
    fn set(&mut self, i: usize, v: f32) {
        self.p[i] = v;
        self.dirty = true;
    }
    fn control(&mut self, ctx: &Ctx) {
        let (p, sr) = (&self.p, ctx.sr);
        if std::mem::take(&mut self.dirty) && self.prev.as_ref() != Some(p) {
            self.stages = [stages(p[HP_SLOPE]), stages(p[LP_SLOPE])];
            let [nh, nl] = self.stages;
            for ch in self.bq.iter_mut() {
                ch[0] = Biquad::shelf(p[LOW_FREQ], p[LOW], sr, false).keep_state(&ch[0]);
                ch[1] = Biquad::peak(p[MID_FREQ], p[MID], p[MID_Q], sr).keep_state(&ch[1]);
                ch[2] = Biquad::shelf(p[HIGH_FREQ], p[HIGH], sr, true).keep_state(&ch[2]);
                ch[3] = Biquad::peak(p[MID2_FREQ], p[MID2], p[MID2_Q], sr).keep_state(&ch[3]);
                for k in 0..nh {
                    let b = &mut ch[B_HP + k];
                    *b = Biquad::pass(p[HP], butter_q(nh, k), sr, true).keep_state(b);
                }
                for k in 0..nl {
                    let b = &mut ch[B_LP + k];
                    *b = Biquad::pass(p[LP], butter_q(nl, k), sr, false).keep_state(b);
                }
                ch[B_NOTCH] = Biquad::notch(p[NOTCH], p[NOTCH_Q], sr).keep_state(&ch[B_NOTCH]);
            }
            if p[DYN_RANGE] != 0.0 {
                for d in self.det.iter_mut() {
                    *d = Biquad::band(p[MID2_FREQ], p[MID2_Q], sr).keep_state(d);
                }
                let tc = |ms: f32| (-1.0 / (ms.max(0.05) * 0.001 * sr)).exp();
                (self.att, self.rel) = (tc(p[DYN_ATTACK]), tc(p[DYN_RELEASE]));
            }
            self.prev = Some(*p);
        }
        // Dynamic EQ: 包絡がしきい値を超えた分 (dB) を、|dyn_range| を上限に mid2 のゲインへ足す (dyn_range の符号の向き)。係数は制御ブロックごと
        let d = p[DYN_RANGE];
        if d != 0.0 {
            let over = (20.0 * self.env.max(1e-9).log10() - p[DYN_THRESHOLD]).clamp(0.0, d.abs());
            let g = p[MID2] + over.copysign(d);
            for ch in self.bq.iter_mut() {
                ch[3] = Biquad::peak(p[MID2_FREQ], g, p[MID2_Q], sr).keep_state(&ch[3]);
            }
        }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], sc: Option<[&[f32]; 2]>, _: &Ctx) {
        let (p, bq) = (&self.p, &mut self.bq);
        let dynamic = p[DYN_RANGE] != 0.0;
        let [nh, nl] = self.stages;
        let extra = [
            (3, 1, p[MID2] != 0.0 || dynamic),
            (B_HP, nh, p[HP] > 0.0),
            (B_LP, nl, p[LP] > 0.0),
            (B_NOTCH, 1, p[NOTCH] > 0.0),
        ];
        // 掛けるチャンネル (stereo は L・R、mid / side は M・S の片方)
        let on = [self.channel != 2, self.channel != 1];
        let ms = self.channel != 0;
        for i in 0..l.len() {
            if dynamic {
                let (a, b) = sc.map_or((l[i], r[i]), |k| (k[0][i], k[1][i]));
                let e = self.det[0]
                    .process(a)
                    .abs()
                    .max(self.det[1].process(b).abs());
                let c = if e > self.env { self.att } else { self.rel };
                self.env = e + (self.env - e) * c;
            }
            let mut x = [l[i], r[i]];
            if ms {
                x = [(x[0] + x[1]) * 0.5, (x[0] - x[1]) * 0.5];
            }
            for (c, ch) in bq.iter_mut().enumerate() {
                if !on[c] {
                    continue;
                }
                let v = &mut x[c];
                for b in ch[..3].iter_mut() {
                    *v = b.process(*v);
                }
                for &(at, n, used) in &extra {
                    if used {
                        for b in ch[at..at + n].iter_mut() {
                            *v = b.process(*v);
                        }
                    }
                }
            }
            if ms {
                x = [x[0] + x[1], x[0] - x[1]];
            }
            [l[i], r[i]] = x;
        }
    }
}

/// RBJ biquad
#[derive(Debug, Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn norm(b: [f32; 3], a: [f32; 3]) -> Biquad {
        Biquad {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn keep_state(mut self, old: &Biquad) -> Biquad {
        self.z1 = old.z1;
        self.z2 = old.z2;
        self
    }

    fn peak(f: f32, db: f32, q: f32, sr: f32) -> Biquad {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * f.clamp(20.0, sr * 0.45) / sr;
        let al = w.sin() / (2.0 * q.max(0.1));
        let c = w.cos();
        Biquad::norm(
            [1.0 + al * a, -2.0 * c, 1.0 - al * a],
            [1.0 + al / a, -2.0 * c, 1.0 - al / a],
        )
    }

    /// ハイパス / ローパス (1 段なら Butterworth の Q = 0.707。段を重ねるときは [`butter_q`])
    fn pass(f: f32, q: f32, sr: f32, high: bool) -> Biquad {
        let w = 2.0 * PI * f.clamp(10.0, sr * 0.45) / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        let a = [1.0 + al, -2.0 * c, 1.0 - al];
        if high {
            Biquad::norm([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], a)
        } else {
            Biquad::norm([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], a)
        }
    }

    /// ノッチ (f で谷、q で幅)
    fn notch(f: f32, q: f32, sr: f32) -> Biquad {
        let w = 2.0 * PI * f.clamp(20.0, sr * 0.45) / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q.max(0.1));
        Biquad::norm([1.0, -2.0 * c, 1.0], [1.0 + al, -2.0 * c, 1.0 - al])
    }

    /// バンドパス (山の高さ 0 dB。Dynamic EQ の検出)
    fn band(f: f32, q: f32, sr: f32) -> Biquad {
        let w = 2.0 * PI * f.clamp(20.0, sr * 0.45) / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q.max(0.1));
        Biquad::norm([al, 0.0, -al], [1.0 + al, -2.0 * c, 1.0 - al])
    }

    fn shelf(f: f32, db: f32, sr: f32, high: bool) -> Biquad {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * f.clamp(20.0, sr * 0.45) / sr;
        let (s, c) = w.sin_cos();
        let al = s / 2.0 * 2f32.sqrt();
        let sa = 2.0 * a.sqrt() * al;
        if high {
            Biquad::norm(
                [
                    a * ((a + 1.0) + (a - 1.0) * c + sa),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                    a * ((a + 1.0) + (a - 1.0) * c - sa),
                ],
                [
                    (a + 1.0) - (a - 1.0) * c + sa,
                    2.0 * ((a - 1.0) - (a + 1.0) * c),
                    (a + 1.0) - (a - 1.0) * c - sa,
                ],
            )
        } else {
            Biquad::norm(
                [
                    a * ((a + 1.0) - (a - 1.0) * c + sa),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                    a * ((a + 1.0) - (a - 1.0) * c - sa),
                ],
                [
                    (a + 1.0) + (a - 1.0) * c + sa,
                    -2.0 * ((a - 1.0) + (a + 1.0) * c),
                    (a + 1.0) + (a - 1.0) * c - sa,
                ],
            )
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        // transposed direct form II
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Eq)
}

ibgm_sdk::export_plugin!(register);

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::{CTRL, Value};
    use std::f64::consts::TAU;

    const SR: f32 = 48_000.0;

    /// 制御ブロック (CTRL) ごとに control を呼び、その中を block サンプルずつ process する (本体の区切り方)
    fn run(
        set: &[(&str, f32)],
        ch: &str,
        x: [&[f32]; 2],
        sc: Option<[&[f32]; 2]>,
        block: usize,
    ) -> [Vec<f32>; 2] {
        let mut p = ParamMap::defaults(Eq.params());
        for (n, v) in set {
            p.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = Value::Num(*v);
        }
        p.0.iter_mut().find(|(k, _)| *k == "channel").unwrap().1 = Value::Text(ch.into());
        let mut fx = Eq.create(&p, SR).unwrap();
        let (mut l, mut r) = (x[0].to_vec(), x[1].to_vec());
        let mut at = 0;
        for (bl, br) in l.chunks_mut(CTRL).zip(r.chunks_mut(CTRL)) {
            let ctx = Ctx {
                sr: SR,
                spb: 24_000.0,
                beat: 0.0,
                frame: at as u64,
            };
            fx.control(&ctx);
            let mut i = 0;
            while i < bl.len() {
                let e = (i + block).min(bl.len());
                let s = sc.map(|[a, b]| [&a[at + i..at + e], &b[at + i..at + e]]);
                fx.process(&mut bl[i..e], &mut br[i..e], s, &ctx);
                i = e;
            }
            at += bl.len();
        }
        [l, r]
    }

    fn sine(f: f64, a: f32, len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| a * (TAU * f * i as f64 / SR as f64).sin() as f32)
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// 定常のサインの、後半の RMS の比 (dB)
    fn gain_db(set: &[(&str, f32)], f: f64) -> f32 {
        let x = sine(f, 0.5, 24_000);
        let [l, _] = run(set, "stereo", [&x, &x], None, CTRL);
        20.0 * (rms(&l[12_000..]) / rms(&x[12_000..])).log10()
    }

    /// 傾き: 1 オクターブ外で 12 / 24 / 48 dB/oct の Butterworth の目安 (−12.3 / −24.1 / −48.2 dB)、カットオフで −3 dB、通過域は平ら
    #[test]
    fn slopes() {
        for (slope, want) in [(12.0, -12.3), (24.0, -24.1), (48.0, -48.2)] {
            let hp = [("hp", 1000.0), ("hp_slope", slope)];
            let lp = [("lp", 1000.0), ("lp_slope", slope)];
            let (h, l) = (gain_db(&hp, 500.0), gain_db(&lp, 2000.0));
            assert!((h - want).abs() < 1.0, "hp {slope}: {h:.2}");
            assert!((l - want).abs() < 1.0, "lp {slope}: {l:.2}");
            assert!(
                (gain_db(&hp, 1000.0) + 3.0).abs() < 0.3,
                "hp {slope} の -3 dB"
            );
            assert!(
                (gain_db(&lp, 1000.0) + 3.0).abs() < 0.3,
                "lp {slope} の -3 dB"
            );
            assert!(gain_db(&hp, 8000.0).abs() < 0.1, "hp {slope} の通過域");
            assert!(gain_db(&lp, 125.0).abs() < 0.1, "lp {slope} の通過域");
        }
    }

    /// ノッチ: 谷は深く、2 オクターブ離れればほぼ素通し
    #[test]
    fn notch_dip() {
        let n = [("notch", 1000.0), ("notch_q", 4.0)];
        assert!(gain_db(&n, 1000.0) < -40.0, "{}", gain_db(&n, 1000.0));
        assert!(gain_db(&n, 250.0).abs() < 0.1);
        assert!(gain_db(&n, 4000.0).abs() < 0.1);
    }

    /// side はモノの入力を 1 ビットも変えず、mid は逆相の入力を 1 ビットも変えない。反対の向きでは効く
    #[test]
    fn mid_side_only() {
        let set = [
            ("hp", 150.0),
            ("hp_slope", 48.0),
            ("high", 6.0),
            ("mid", -4.0),
        ];
        let mut s = 5u32;
        let x: Vec<f32> = (0..9600).map(|_| 0.5 * ibgm_dsp::rand(&mut s)).collect();
        let neg: Vec<f32> = x.iter().map(|v| -v).collect();
        assert_eq!(
            run(&set, "side", [&x, &x], None, CTRL),
            [x.clone(), x.clone()]
        );
        assert_eq!(
            run(&set, "mid", [&x, &neg], None, CTRL),
            [x.clone(), neg.clone()]
        );
        // 50 Hz の Side (逆相) は side の hp 150 Hz・48 dB/oct で消え、同じ 50 Hz の Mid (同相) は残る
        let lo = sine(50.0, 0.5, 48_000);
        let lo_neg: Vec<f32> = lo.iter().map(|v| -v).collect();
        let hp = [("hp", 150.0), ("hp_slope", 48.0)];
        let [l, _] = run(&hp, "side", [&lo, &lo_neg], None, CTRL);
        assert!(rms(&l[24_000..]) < rms(&lo) * 1e-3);
        let [l, _] = run(&hp, "mid", [&lo, &lo_neg], None, CTRL);
        assert_eq!(l, lo);
        let [l, r] = run(&hp, "side", [&lo, &lo], None, CTRL);
        assert_eq!([l, r], [lo.clone(), lo.clone()]);
    }

    /// 足す前の eq で描いた出力の FNV-1a (今までの項目の組み合わせ・左右で違う入力)。標準の sin の最後のビットが OS で違いうるので Mac だけ
    #[cfg(target_os = "macos")]
    #[test]
    fn defaults_match_before_extension() {
        let mut s = 9u32;
        let a: Vec<f32> = (0..9600).map(|_| 0.5 * ibgm_dsp::rand(&mut s)).collect();
        let b: Vec<f32> = (0..9600).map(|_| 0.5 * ibgm_dsp::rand(&mut s)).collect();
        let cases: [&[(&str, f32)]; 4] = [
            &[],
            &[("low", 3.0), ("mid", -4.0), ("high", 2.0), ("mid_q", 2.0)],
            &[
                ("mid2", -6.0),
                ("mid2_freq", 300.0),
                ("hp", 40.0),
                ("lp", 9000.0),
            ],
            &[("hp", 200.0), ("low_freq", 90.0), ("high_freq", 9000.0)],
        ];
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for set in cases {
            for v in run(set, "stereo", [&a, &b], None, CTRL) {
                for x in v {
                    for byte in x.to_bits().to_le_bytes() {
                        h = (h ^ byte as u64).wrapping_mul(0x0100_0000_01b3);
                    }
                }
            }
        }
        assert_eq!(h, BEFORE, "{h:#x}");
    }
    #[cfg(target_os = "macos")]
    const BEFORE: u64 = 0x6d63daa347883df;

    /// Dynamic EQ: 帯域が大きいと mid2 を最大 |dyn_range| まで削り、小さいと動かさない。sidechain をつなぐとその大きさで動く
    #[test]
    fn dynamic_band() {
        let set = [
            ("mid2_freq", 100.0),
            ("mid2_q", 1.0),
            ("dyn_range", -6.0),
            ("dyn_threshold", -30.0),
        ];
        let db = |y: &[f32], x: &[f32]| 20.0 * (rms(&y[24_000..]) / rms(&x[24_000..])).log10();
        let loud = sine(100.0, 0.5, 48_000);
        let [l, _] = run(&set, "stereo", [&loud, &loud], None, CTRL);
        assert!((db(&l, &loud) + 6.0).abs() < 0.3, "{}", db(&l, &loud));
        // しきい値を山で 3 dB 超える大きさなら 3 dB 弱 (1:1 で超えた分を削る。包絡は attack 5 ms の追従なので、100 Hz の山より 1 dB ほど低く見る)
        let mid_amp = 10f32.powf(-27.0 / 20.0);
        let m = sine(100.0, mid_amp, 48_000);
        let [l, _] = run(&set, "stereo", [&m, &m], None, CTRL);
        let d = db(&l, &m);
        assert!((-3.1..-1.8).contains(&d), "{d}");
        let quiet = sine(100.0, 0.01, 48_000);
        let [l, _] = run(&set, "stereo", [&quiet, &quiet], None, CTRL);
        assert!(db(&l, &quiet).abs() < 0.05, "{}", db(&l, &quiet));
        // 帯域の外 (3 kHz) は大きくても削らない
        let hi = sine(3000.0, 0.5, 48_000);
        let [l, _] = run(&set, "stereo", [&hi, &hi], None, CTRL);
        assert!(db(&l, &hi).abs() < 0.1, "{}", db(&l, &hi));
        // 外のトリガー: 小さい入力でも sidechain が大きければ削る、sidechain が無音なら削らない
        let [l, _] = run(&set, "stereo", [&quiet, &quiet], Some([&loud, &loud]), CTRL);
        assert!((db(&l, &quiet) + 6.0).abs() < 0.3, "{}", db(&l, &quiet));
        let zero = vec![0.0; 48_000];
        let [l, _] = run(&set, "stereo", [&loud, &loud], Some([&zero, &zero]), CTRL);
        assert!(db(&l, &loud).abs() < 0.05);
        // 正の dyn_range は持ち上げる
        let up = [
            ("mid2_freq", 100.0),
            ("dyn_range", 4.0),
            ("dyn_threshold", -30.0),
        ];
        let [l, _] = run(&up, "stereo", [&loud, &loud], None, CTRL);
        assert!((db(&l, &loud) - 4.0).abs() < 0.3, "{}", db(&l, &loud));
    }

    /// ブロックの長さ (1・7・32) で出力が 1 ビットも変わらない (全部の項目を使って)
    #[test]
    fn block_size_independent() {
        let mut s = 3u32;
        let x: Vec<f32> = (0..20_000)
            .map(|i| (i as f32 / 3000.0).sin() * ibgm_dsp::rand(&mut s))
            .collect();
        let y: Vec<f32> = x.iter().rev().copied().collect();
        let set = [
            ("hp", 80.0),
            ("hp_slope", 48.0),
            ("lp", 9000.0),
            ("lp_slope", 24.0),
            ("notch", 700.0),
            ("mid2_freq", 300.0),
            ("dyn_range", -5.0),
            ("dyn_threshold", -20.0),
        ];
        for ch in ["stereo", "mid", "side"] {
            let base = run(&set, ch, [&x, &y], Some([&y, &x]), 1);
            for b in [7, 32] {
                assert_eq!(run(&set, ch, [&x, &y], Some([&y, &x]), b), base, "{ch} {b}");
            }
        }
    }
}
