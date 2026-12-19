//! 組み込みのエフェクト `saturate` (`cargo xtask wasm` が plugins/builtin/saturate/saturate.wasm に置く)。
//! アナログ風のサチュレーター (issue #27 の 3 番、docs/sound_issues_plan.md の P5)。歪みはいつも 4 倍のレート (`Os4`) で掛ける。
//!
//! - `mode: tape`: 対称の tanh に、遅れ (バックラッシュ) によるヒステリシスの近似を足す。遅れの幅は `hyst` × 包絡 × 飽和の深さで、
//!   小さい音ではほぼ線形、飽和するほどループが開く。後ろに高域のロールオフ (`tone`、12 dB/oct) とヘッドバンプ (`bump` dB を `bump_freq` に)。
//!   対称なので倍音は奇数次
//! - `mode: tube`: 非対称の tanh (`bias` だけずらして引き戻す)。偶数次の倍音が乗る。直流は 10 Hz のハイパスで除く
//! - `clean_freq` > 0: 4 次 Linkwitz-Riley でその周波数より下を分け、歪ませずに (遅れだけそろえて) 足し戻す (マルチバンドの歪み)
//!
//! 音量は小さい音で元のまま (傾き 1) にそろえ、大きい音ほど潰れる (`drive` のエフェクトの「振幅 1 が 1 のまま」とは違う)。
//! 帯域を分けたときに歪ませない低域と小さい音の釣り合いが変わらず、`mix` で混ぜても音量が揃う。`drive` を上げると大きい音は下がる
//! 64 サンプル (`OS4_DELAY`) 遅れる (描画が揃える)。`mix` は同じだけ遅らせた元の音と混ぜる。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める

use ibgm_dsp::os::{OS4_DELAY, Os4};
use ibgm_dsp::params::{choice, num, pick};
use ibgm_dsp::{FilterMode, Svf};
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};
use ibgm_xover::Lr4;

pub struct Saturate;

const MODES: &[&str] = &["tape", "tube"];

/// 並びは `SatFx::v` の番号と同じ (先頭の `mode` を除く)
const PARAMS: &[ParamDesc] = &[
    choice("mode", "tape", MODES),
    // 入力ゲイン (倍)
    num("drive", 2.0),
    // 歪ませた音の割合
    num("mix", 1.0),
    // tube: 非対称のずらし
    num("bias", 0.3),
    // tape: ヒステリシスの幅 (0〜1)
    num("hyst", 0.3),
    // tape: 高域のロールオフ (Hz、0 で無効)
    num("tone", 14_000.0),
    // tape: ヘッドバンプ (dB) と中心 (Hz)
    num("bump", 1.5),
    num("bump_freq", 70.0),
    // これより下を歪ませない (Hz、0 で全帯域を歪ませる)
    num("clean_freq", 0.0),
];

const DRIVE: usize = 0;
const MIX: usize = 1;
const BIAS: usize = 2;
const HYST: usize = 3;
const TONE: usize = 4;
const BUMP: usize = 5;
const BUMP_FREQ: usize = 6;
const CLEAN: usize = 7;

/// Butterworth (k = √2) になる `Svf` の reso
const RESO_BW: f32 = (2.0 - std::f32::consts::SQRT_2) / 1.9;
/// k = 1 (Q 1) になる `Svf` の reso
const RESO_Q1: f32 = 1.0 / 1.9;

/// 片チャンネルの状態
#[derive(Clone, Default)]
struct Ch {
    os: Os4,
    /// 4 倍のレートの包絡 (ピーク) と、バックラッシュの出力
    env: f32,
    m: f32,
    tone: Svf,
    bump: Svf,
    /// 直流のハイパス (前の入力・出力)
    dc: [f32; 2],
    xo: Lr4,
    /// 遅らせた [元の音, 低域]
    line: Vec<[f32; 2]>,
}

struct SatFx {
    tube: bool,
    v: [f32; 8],
    /// 作った時に clean_freq > 0 なら帯域を分ける
    split: bool,
    ch: [Ch; 2],
    at: usize,
    /// 包絡のリリース (4 倍のレート)、直流のハイパスの係数
    rel: f32,
    dc_r: f32,
}

impl EffectKind for Saturate {
    fn name(&self) -> &str {
        "saturate"
    }
    fn params(&self) -> &[ParamDesc] {
        PARAMS
    }
    fn create(&self, p: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
        let mut v = [0.0; 8];
        for (i, d) in PARAMS[1..].iter().enumerate() {
            v[i] = p.num(d.name)?;
        }
        let ch = Ch {
            line: vec![[0.0; 2]; OS4_DELAY],
            ..Default::default()
        };
        Ok(Box::new(SatFx {
            tube: pick(p, "mode", MODES)? == 1,
            split: v[CLEAN] > 0.0,
            v,
            ch: [ch.clone(), ch],
            at: 0,
            rel: 0.0,
            dc_r: 0.0,
        }))
    }
}

/// tape の 1 サンプル (4 倍のレート): バックラッシュ m を x の ±w に収め、x と m の平均を tanh で飽和させる
#[inline]
fn tape(x: f32, d: f32, norm: f32, hyst: f32, rel: f32, env: &mut f32, m: &mut f32) -> f32 {
    let a = x.abs();
    *env = if a > *env { a } else { a + (*env - a) * rel };
    let t = (d * *env).tanh();
    let w = hyst * *env * t * t;
    *m = m.clamp(x - w, x + w);
    (d * 0.5 * (x + *m)).tanh() * norm
}

impl Effect for SatFx {
    fn latency(&self) -> u32 {
        OS4_DELAY as u32
    }
    fn set(&mut self, i: usize, v: f32) {
        // 0 は `mode` (選択肢はオートメーションできない)
        self.v[i - 1] = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        let sr = ctx.sr;
        // 包絡のリリース 50 ms (4 倍のレート)
        self.rel = (-1.0 / (0.05 * 4.0 * sr)).exp();
        self.dc_r = 1.0 - std::f32::consts::TAU * 10.0 / sr;
        let v = self.v;
        for c in &mut self.ch {
            c.tone.set(v[TONE], RESO_BW, sr);
            c.bump.set(v[BUMP_FREQ], RESO_Q1, sr);
            c.xo.set(v[CLEAN], sr);
        }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let v = self.v;
        let d = v[DRIVE].max(1e-3);
        let mix = v[MIX].clamp(0.0, 1.0);
        let (tube, split, rel, dc_r) = (self.tube, self.split, self.rel, self.dc_r);
        let b = v[BIAS];
        let tb = b.tanh();
        // 小さい音の傾きを 1 にする割り
        let norm = if tube {
            1.0 / (d * (1.0 - tb * tb))
        } else {
            1.0 / d
        };
        let hyst = v[HYST].clamp(0.0, 1.0);
        let bump = 10f32.powf(v[BUMP] / 20.0) - 1.0;
        let tone = v[TONE] > 0.0;
        let at = self.at;
        for (c, buf) in self.ch.iter_mut().zip([&mut *l, &mut *r]) {
            for (k, x) in buf.iter_mut().enumerate() {
                let (lo, hi) = if split { c.xo.run(*x) } else { (0.0, *x) };
                let (env, m) = (&mut c.env, &mut c.m);
                let mut y = if tube {
                    c.os.run(hi, |u| ((d * u + b).tanh() - tb) * norm)
                } else {
                    c.os.run(hi, |u| tape(u, d, norm, hyst, rel, env, m))
                };
                if tube {
                    let o = y - c.dc[0] + dc_r * c.dc[1];
                    c.dc = [y, o];
                    y = o;
                } else {
                    if tone {
                        y = c.tone.process(y, FilterMode::Lp);
                    }
                    if bump != 0.0 {
                        y += bump * c.bump.process(y, FilterMode::Bp);
                    }
                }
                let i = (at + k) % OS4_DELAY;
                let [dry, low] = std::mem::replace(&mut c.line[i], [lo + hi, lo]);
                let wet = low + y;
                *x = dry + (wet - dry) * mix;
            }
        }
        self.at = (at + l.len()) % OS4_DELAY;
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Saturate)
}

ibgm_sdk::export_plugin!(register);

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::{CTRL, Value};
    use std::f64::consts::TAU;

    const SR: f32 = 48_000.0;

    fn run(set: &[(&str, Value)], x: &[f32]) -> Vec<f32> {
        let mut p = ParamMap::defaults(PARAMS);
        for (n, v) in set {
            p.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = v.clone();
        }
        let mut fx = Saturate.create(&p, SR).unwrap();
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

    fn n(name: &'static str, v: f32) -> (&'static str, Value) {
        (name, Value::Num(v))
    }
    fn tube() -> (&'static str, Value) {
        ("mode", Value::Text("tube".into()))
    }

    fn sine(f: f64, a: f32, len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| a * (TAU * f * i as f64 / SR as f64).sin() as f32)
            .collect()
    }

    /// 1 秒の後半の、f0 の k 倍音の振幅
    fn harm(x: &[f32], f0: f64, k: usize) -> f64 {
        let h = &x[x.len() / 2..];
        let w = TAU * f0 * k as f64 / SR as f64;
        let (c, s) = h.iter().enumerate().fold((0.0, 0.0), |(c, s), (i, v)| {
            (
                c + *v as f64 * (w * i as f64).cos(),
                s + *v as f64 * (w * i as f64).sin(),
            )
        });
        2.0 * (c * c + s * s).sqrt() / h.len() as f64
    }

    /// 後半のうち、f0 の倍音 (ナイキスト未満) と直流に乗らない成分の割合 (dB)
    fn inharmonic_db(x: &[f32], f0: f64) -> f64 {
        let h = &x[x.len() / 2..];
        let total: f64 = h.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / h.len() as f64;
        let mean = h.iter().map(|v| *v as f64).sum::<f64>() / h.len() as f64;
        let mut harmo = mean * mean;
        for k in (1..).take_while(|k| f0 * (*k as f64) < 24_000.0) {
            harmo += harm(x, f0, k).powi(2) / 2.0;
        }
        10.0 * ((total - harmo).max(1e-30) / total).log10()
    }

    /// mix 0 は 64 サンプル遅れた元の音そのもの
    #[test]
    fn mix_zero_is_delayed_dry() {
        let x = sine(440.0, 0.8, 4000);
        for mode in [vec![], vec![tube()]] {
            let mut set = mode.clone();
            set.extend([n("drive", 8.0), n("mix", 0.0)]);
            let y = run(&set, &x);
            assert!(y[..OS4_DELAY].iter().all(|v| *v == 0.0));
            assert_eq!(&y[OS4_DELAY..], &x[..x.len() - OS4_DELAY]);
        }
    }

    /// tape は対称 (偶数次なし、3 倍音あり)、tube は非対称 (2 倍音あり)
    #[test]
    fn harmonics_by_mode() {
        let x = sine(200.0, 0.7, 48_000);
        let tape = run(&[n("drive", 4.0), n("tone", 0.0), n("bump", 0.0)], &x);
        let tb = run(&[tube(), n("drive", 4.0)], &x);
        let db = |y: &[f32], k| 20.0 * (harm(y, 200.0, k) / harm(y, 200.0, 1)).log10();
        println!(
            "tape: 2 倍音 {:.1} dB・3 倍音 {:.1} dB / tube: 2 倍音 {:.1} dB・3 倍音 {:.1} dB",
            db(&tape, 2),
            db(&tape, 3),
            db(&tb, 2),
            db(&tb, 3)
        );
        assert!(db(&tape, 2) < -80.0 && db(&tape, 4) < -80.0);
        assert!(db(&tape, 3) > -30.0);
        assert!(db(&tb, 2) > -30.0);
        // 振幅 0.01 の小さい音はほぼ線形 (3 倍音 −60 dB より下)
        let q = run(
            &[n("drive", 4.0), n("tone", 0.0), n("bump", 0.0)],
            &sine(200.0, 0.01, 48_000),
        );
        assert!(db(&q, 3) < -60.0, "{}", db(&q, 3));
    }

    /// tape のヒステリシス: 大きい 50 Hz のサインで、0 を上向きに横切るときは負、下向きのときは正 (ループが開く)
    #[test]
    fn tape_hysteresis_loop() {
        let x = sine(50.0, 0.9, 48_000);
        let y = run(
            &[
                n("drive", 3.0),
                n("hyst", 0.5),
                n("tone", 0.0),
                n("bump", 0.0),
            ],
            &x,
        );
        // 遅れを戻して 1 周期 (960 サンプル) の 0 の位置 (上向き 0、下向き 480)
        let at = |i: usize| y[24_000 + i + OS4_DELAY];
        assert!(at(0) < -0.02, "{}", at(0));
        assert!(at(480) > 0.02, "{}", at(480));
        // hyst 0 ならループは閉じる
        let z = run(
            &[
                n("drive", 3.0),
                n("hyst", 0.0),
                n("tone", 0.0),
                n("bump", 0.0),
            ],
            &x,
        );
        assert!(z[24_000 + OS4_DELAY].abs() < 1e-3);
    }

    /// 3 kHz を強く歪ませても、折り返し (調波でない成分) は −80 dB より下。
    /// 2998 Hz にするのは、48 kHz を割り切る周波数だと折り返しが倍音の上に重なって見えないため。
    /// 4 倍にしないと (比べのため素の tanh を同じ道具で測る) −30 dB 前後
    #[test]
    fn aliasing_is_low() {
        let f0 = 2998.0;
        let x = sine(f0, 0.9, 48_000);
        let naive: Vec<f32> = x.iter().map(|v| (8.0 * v).tanh()).collect();
        let a = inharmonic_db(&naive, f0);
        println!("4 倍なしの tanh: {a:.1} dB");
        assert!(a > -60.0, "{a}");
        for set in [
            vec![n("drive", 8.0), n("tone", 0.0), n("bump", 0.0)],
            vec![tube(), n("drive", 8.0)],
        ] {
            let y = run(&set, &x);
            let a = inharmonic_db(&y, f0);
            println!("{set:?}: {a:.1} dB");
            assert!(a < -80.0, "{a}");
        }
    }

    /// clean_freq: 低域だけの音は歪まない (元の音の全域通過 = mix 0 と同じ)、全帯域なら歪む
    #[test]
    fn multiband_keeps_low_clean() {
        let x = sine(40.0, 0.9, 48_000);
        for mode in [vec![], vec![tube()]] {
            let mut on = mode.clone();
            on.extend([n("drive", 8.0), n("clean_freq", 200.0), n("bump", 0.0)]);
            let mut dry = on.clone();
            dry.push(n("mix", 0.0));
            let (y, d) = (run(&on, &x), run(&dry, &x));
            let diff = y[24_000..]
                .iter()
                .zip(&d[24_000..])
                .map(|(a, b)| (a - b).abs())
                .fold(0f32, f32::max);
            assert!(diff < 2e-3, "{diff}");
            let mut full = mode.clone();
            full.extend([n("drive", 8.0), n("bump", 0.0)]);
            let f = run(&full, &x);
            let diff = f[24_000..]
                .iter()
                .zip(&x[24_000 - OS4_DELAY..])
                .map(|(a, b)| (a - b).abs())
                .fold(0f32, f32::max);
            assert!(diff > 0.05, "{diff}");
        }
    }

    #[test]
    fn silence_stays_silent() {
        for mode in [vec![], vec![tube()]] {
            let mut set = mode;
            set.extend([n("drive", 8.0), n("clean_freq", 150.0)]);
            assert!(run(&set, &[0.0; 2000]).iter().all(|v| v.abs() < 1e-9));
        }
    }
}
