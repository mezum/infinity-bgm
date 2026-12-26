//! 組み込みのエフェクト `filter` (`cargo xtask wasm` が plugins/builtin/filter/filter.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::params::{choice, num};
use ibgm_dsp::{FilterMode, Svf, read_frac};
use ibgm_sdk::{Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};

/// 状態変数フィルタ (DJ 風スイープ用)。`comb` はカットオフの整数倍に山を持つ帰還のコム。
/// `follow` ≠ 0 なら入力の大きさの包絡でカットオフを動かす (エンベロープフォロワー = オートフィルタ)
pub struct Filter;

/// `mode` の選択肢 (`FilterMode::NAMES` の頭。SVF の 6 種 + comb)
const MODES: &[&str] = FilterMode::NAMES.split_at(7).0;
/// コムのカットオフの下限 (Hz。シンセの `filter.mode: comb` と同じ)
const COMB_MIN: f32 = 20.0;

struct FilterFx {
    mode: FilterMode,
    cutoff: f32,
    reso: f32,
    /// 包絡 (振幅、1 で頭打ち) 1 あたりにカットオフを動かすオクターブ (0 で無効)
    follow: f32,
    follow_attack: f32,
    follow_release: f32,
    f: [Svf; 2],
    cb: [Comb; 2],
    env: f32,
    att: f32,
    rel: f32,
}

impl EffectKind for Filter {
    fn name(&self) -> &str {
        "filter"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            choice("mode", "lp", MODES),
            num("cutoff", 20000.0),
            num("reso", 0.1),
            num("follow", 0.0),
            num("follow_attack", 5.0),
            num("follow_release", 150.0),
        ];
        P
    }
    fn create(&self, p: &ParamMap, sr: f32) -> Result<Box<dyn Effect>, String> {
        let m = p.text("mode")?;
        let mode = FilterMode::from_name(m)
            .filter(|_| MODES.contains(&m))
            .ok_or_else(|| format!("mode '{m}' はありません"))?;
        // コムはカットオフの下限の 1 周期が入る長さ
        let len = if mode == FilterMode::Comb {
            (sr / COMB_MIN) as usize + 4
        } else {
            0
        };
        Ok(Box::new(FilterFx {
            mode,
            cutoff: p.num("cutoff")?,
            reso: p.num("reso")?,
            follow: p.num("follow")?,
            follow_attack: p.num("follow_attack")?,
            follow_release: p.num("follow_release")?,
            f: [Svf::default(); 2],
            cb: std::array::from_fn(|_| Comb {
                buf: vec![0.0; len],
                ..Comb::default()
            }),
            env: 0.0,
            att: 0.0,
            rel: 0.0,
        }))
    }
}

impl FilterFx {
    /// 包絡で動かしたカットオフ (follow が 0 なら cutoff そのまま)
    fn cutoff_now(&self) -> f32 {
        if self.follow == 0.0 {
            self.cutoff
        } else {
            self.cutoff * (self.follow * self.env.min(1.0)).exp2()
        }
    }
}

impl Effect for FilterFx {
    fn set(&mut self, i: usize, v: f32) {
        *match i {
            1 => &mut self.cutoff,
            3 => &mut self.follow,
            4 => &mut self.follow_attack,
            5 => &mut self.follow_release,
            _ => &mut self.reso,
        } = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        let (cutoff, reso, sr) = (self.cutoff_now(), self.reso, ctx.sr);
        if self.follow != 0.0 {
            let tc = |ms: f32| (-1.0 / (ms.max(0.05) * 0.001 * sr)).exp();
            (self.att, self.rel) = (tc(self.follow_attack), tc(self.follow_release));
        }
        if self.mode == FilterMode::Comb {
            let fc = cutoff.clamp(COMB_MIN, sr * 0.45);
            for c in self.cb.iter_mut() {
                c.d = sr / fc;
                c.fb = reso.clamp(0.0, 1.0) * 0.98;
            }
        } else {
            self.f.iter_mut().for_each(|f| f.set(cutoff, reso, sr))
        }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let f = &mut self.f;
        for i in 0..l.len() {
            if self.follow != 0.0 {
                // 包絡は入力の左右の大きい方のピーク (attack / release の 1 次の追従)
                let e = l[i].abs().max(r[i].abs());
                let c = if e > self.env { self.att } else { self.rel };
                self.env = e + (self.env - e) * c;
            }
            if self.mode == FilterMode::Comb {
                l[i] = self.cb[0].process(l[i]);
                r[i] = self.cb[1].process(r[i]);
            } else {
                l[i] = f[0].process(l[i], self.mode);
                r[i] = f[1].process(r[i], self.mode);
            }
        }
    }
}

/// 帰還のコム (シンセの `Comb` と同じ式: 遅れ = 1 / カットオフ、帰還 = 0.98 · reso、出力 × (1 − 帰還))
#[derive(Default)]
struct Comb {
    buf: Vec<f32>,
    /// 次に書く位置
    w: usize,
    /// 遅れ (サンプル、小数)
    d: f32,
    fb: f32,
}

impl Comb {
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = x + self.fb * read_frac(&self.buf, self.w, self.d);
        self.buf[self.w] = y;
        self.w = (self.w + 1) % self.buf.len();
        y * (1.0 - self.fb)
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Filter)
}

ibgm_sdk::export_plugin!(register);

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::{CTRL, Value};
    use std::f64::consts::TAU;

    const SR: f32 = 48_000.0;

    /// 制御ブロック (CTRL) ごとに control を呼び、その中を block サンプルずつ process する (本体の区切り方)
    fn run(mode: &str, set: &[(&str, f32)], x: [&[f32]; 2], block: usize) -> [Vec<f32>; 2] {
        let mut p = ParamMap::defaults(Filter.params());
        for (n, v) in set {
            p.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = Value::Num(*v);
        }
        p.0[0].1 = Value::Text(mode.into());
        let mut fx = Filter.create(&p, SR).unwrap();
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
                fx.process(&mut bl[i..e], &mut br[i..e], None, &ctx);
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

    fn noise(seed: u32, len: usize) -> Vec<f32> {
        let mut s = seed;
        (0..len).map(|_| 0.5 * ibgm_dsp::rand(&mut s)).collect()
    }

    /// 足す前の filter で描いた出力の FNV-1a (mode ごと・左右で違う入力)。標準の tan の最後のビットが OS で違いうるので Mac だけ
    #[cfg(target_os = "macos")]
    #[test]
    fn defaults_match_before_extension() {
        let (a, b) = (noise(9, 9600), noise(4, 9600));
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for mode in ["off", "lp", "hp", "bp", "lp24", "notch"] {
            for v in run(mode, &[("cutoff", 900.0), ("reso", 0.6)], [&a, &b], CTRL) {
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
    const BEFORE: u64 = 0x1ccae241136961d9;

    /// 定常のサインの、後半の RMS の比 (dB)
    fn gain_db(mode: &str, set: &[(&str, f32)], f: f64) -> f32 {
        let x = sine(f, 0.5, 24_000);
        let [l, _] = run(mode, set, [&x, &x], CTRL);
        20.0 * (rms(&l[12_000..]) / rms(&x[12_000..])).log10()
    }

    /// コム: カットオフの整数倍に山 (0 dB 付近)、その間に谷 ((1 − 帰還) / (1 + 帰還) = reso 0.9 で −24 dB)
    #[test]
    fn comb_peak_spacing() {
        let set = [("cutoff", 500.0), ("reso", 0.9)];
        for k in 1..=4 {
            let pk = gain_db("comb", &set, 500.0 * k as f64);
            let dip = gain_db("comb", &set, 500.0 * (k as f64 + 0.5));
            assert!(pk > -1.0, "山 {k}: {pk:.2}");
            assert!(dip < -20.0, "谷 {k}: {dip:.2}");
        }
        // reso 0 は帰還なし = 素通し
        assert!(gain_db("comb", &[("cutoff", 500.0), ("reso", 0.0)], 750.0).abs() < 1e-3);
    }

    /// オートフィルタ: 大きい入力でカットオフが上がり (lp 200 Hz + follow 4 で 2 kHz が通る)、無音の後は元のカットオフに戻る
    #[test]
    fn follower_moves_cutoff_and_returns() {
        let set = [("cutoff", 200.0), ("follow", 4.0)];
        let loud = sine(2000.0, 0.9, 24_000);
        let [a, _] = run("lp", &set, [&loud, &loud], CTRL);
        let [b, _] = run("lp", &[("cutoff", 200.0)], [&loud, &loud], CTRL);
        let up = 20.0 * (rms(&a[12_000..]) / rms(&b[12_000..])).log10();
        assert!(up > 20.0, "{up:.1} dB");
        // 大きい音 → 1 秒の無音 → 小さい音: 小さい音の区間は follow 0 と 0.1 dB 以内、無音の終わりは無音
        let mut x = loud.clone();
        x.extend(vec![0.0; 48_000]);
        x.extend(sine(2000.0, 0.001, 24_000));
        let [a, _] = run("lp", &set, [&x, &x], CTRL);
        let [b, _] = run("lp", &[("cutoff", 200.0)], [&x, &x], CTRL);
        assert!(a[60_000..72_000].iter().all(|v| v.abs() < 1e-6));
        let d = 20.0 * (rms(&a[84_000..]) / rms(&b[84_000..])).log10();
        assert!(d.abs() < 0.1, "{d:.3} dB");
        // 負の follow は大きい音で閉じる
        let [c, _] = run(
            "lp",
            &[("cutoff", 4000.0), ("follow", -4.0)],
            [&loud, &loud],
            CTRL,
        );
        assert!(rms(&c[12_000..]) < rms(&loud[12_000..]) * 0.1);
    }

    /// ブロックの長さ (1・7・32) で出力が 1 ビットも変わらない
    #[test]
    fn block_size_independent() {
        let (a, b) = (noise(3, 20_000), noise(8, 20_000));
        for mode in ["lp", "comb"] {
            let set = [("cutoff", 300.0), ("reso", 0.7), ("follow", 3.0)];
            let base = run(mode, &set, [&a, &b], 1);
            for k in [7, 32] {
                assert_eq!(run(mode, &set, [&a, &b], k), base, "{mode} {k}");
            }
        }
    }

    /// 選択肢は SVF の 6 種 + comb (formant は作る時にエラー)
    #[test]
    fn modes() {
        assert_eq!(&MODES[..6], FilterMode::SVF_NAMES);
        assert_eq!(MODES[6], "comb");
        let mut p = ParamMap::defaults(Filter.params());
        p.0[0].1 = Value::Text("formant".into());
        assert!(Filter.create(&p, SR).is_err());
    }
}
