//! 組み込みのエフェクト `reverb` (`cargo xtask wasm` が plugins/builtin/reverb/reverb.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

mod tank;

use ibgm_dsp::params::{choice, num};
use ibgm_dsp::{flush, lerp};
use ibgm_sdk::{CTRL, Ctx, Effect, EffectKind, ParamDesc, ParamMap, Registry};
use std::f32::consts::TAU;

/// リバーブ (Freeverb 系)。size / damp / width は 0〜1。predelay は ms、lowcut / highcut は
/// 残響への入力に掛けるフィルタ (Hz、0 で無効)。dry は元の音の量 (1 で従来どおり、0 で残響だけ)。
/// modulation (0〜1) はコムの読み出し位置の揺れ、duck (0〜1) は入力の大きさで wet を下げる量、
/// freeze (0.5 以上で効く) は入力を止めて尾を保つ。この 3 つは 0 なら計算の経路を通らない (既定で出力不変)。
/// algo は残響の作り: freeverb (既定、入力をモノにまとめる従来の音)、plate (Dattorro のプレート)、hall (8 本の FDN)。
/// plate・hall は入力の左右を別々に響かせて定位を保ち、size は RT60 (plate 0.1〜2.9 秒、hall 0.1〜5.7 秒) と部屋の大きさ
/// (線の長さ。作った時に決まり、オートメーションでは RT60 だけが動く) に効く。early (0〜1) は初期反射の量 (plate・hall だけ)。
/// shimmer (0〜1) は帰還路で shift 半音 (既定 +12、1〜24 の上向きだけ) ずらした音を混ぜる割合 (シマー。plate・hall だけ、0 ならずらさない)
pub struct Reverb;

/// modulation 1 のときの読み出し位置の揺れ幅 (44.1 kHz のサンプル、片側)。コムの速さの上限 1.1 Hz で
/// ピッチの揺れは最大 12·2π·1.1/44100 ≒ 0.0019 (3.3 セント)。Dattorro のプレートの揺れ (約 12 サンプル) と同じ大きさ
const MOD_SAMPLES: f32 = 12.0;
/// duck の検出のアタック・リリース (秒) と効きの強さ (入力の包絡 e に対して wet × 1 / (1 + duck·DUCK_K·e))
const DUCK_ATTACK: f32 = 0.001;
const DUCK_RELEASE: f32 = 0.05;
const DUCK_K: f32 = 16.0;

struct ReverbFx {
    /// [size, damp, mix, width, predelay, lowcut, highcut, dry, modulation, duck, freeze] (`params()` の番号)
    p: [f32; 11],
    rv: Box<Freeverb>,
    /// コムの読み出し位置のずれ (サンプル) の、制御ブロックの先頭と末尾 [ch][コム][先頭/末尾]
    md: [[[f32; 2]; 8]; 2],
    /// freeze の掛かり具合 (0〜1) の、制御ブロックの先頭と末尾 (切り替えを 1 ブロックの直線にする)
    fz: [f32; 2],
    /// duck の入力の包絡
    env: f32,
    /// plate・hall の本体と前処理 (freeverb なら None)
    nu: Option<Box<Nu>>,
    early: f32,
    /// 入力の左右の差 (Side) の倍率 (plate・hall だけ。1 で入力の定位のまま、0 でモノにまとめる)
    spread: f32,
    shimmer: f32,
    /// シマーのずらす量 (半音)
    shift: f32,
}

/// plate・hall の本体と、左右別のプリディレイ・ローカット・ハイカットの状態
struct Nu {
    hall: bool,
    space: tank::Space,
    pre: [tank::Line; 2],
    lc: [[f32; 2]; 2],
    hc: [f32; 2],
    coef: tank::Coef,
}

impl EffectKind for Reverb {
    fn name(&self) -> &str {
        "reverb"
    }
    fn params(&self) -> &[ParamDesc] {
        // 足す項目は末尾に (既存の番号 = オートメーションの番号を動かさない)
        const P: &[ParamDesc] = &[
            num("size", 0.7),
            num("damp", 0.4),
            num("mix", 0.25),
            num("width", 1.0),
            num("predelay", 0.0),
            num("lowcut", 0.0),
            num("highcut", 0.0),
            num("dry", 1.0),
            num("modulation", 0.0),
            num("duck", 0.0),
            num("freeze", 0.0),
            choice("algo", "freeverb", &["freeverb", "plate", "hall"]),
            num("early", 0.0),
            num("spread", 1.0),
            num("shimmer", 0.0),
            num("shift", 12.0),
        ];
        P
    }
    fn create(&self, p: &ParamMap, sr: f32) -> Result<Box<dyn Effect>, String> {
        let mut v = [0.0; 11];
        for (x, d) in v.iter_mut().zip(self.params()) {
            *x = p.num(d.name)?;
        }
        let shimmer = p.num("shimmer")?;
        let nu = match p.text("algo")? {
            "freeverb" if shimmer > 0.0 => {
                return Err("reverb の shimmer は algo: plate か hall で使う".into());
            }
            "freeverb" => None,
            a => {
                let hall = a == "hall";
                Some(Box::new(Nu {
                    hall,
                    space: tank::Space::new(hall, sr, v[0].clamp(0.0, 1.0)),
                    pre: [0, 1].map(|_| tank::Line::new((sr * 0.25) as usize + 1)),
                    lc: [[0.0; 2]; 2],
                    hc: [0.0; 2],
                    coef: tank::Coef {
                        rt: 1.0,
                        damp: 0.0,
                        modulation: 0.0,
                        freeze: 0.0,
                        shimmer: 0.0,
                        ratio: 1.0,
                    },
                }))
            }
        };
        Ok(Box::new(ReverbFx {
            p: v,
            rv: Box::new(Freeverb::new(sr)),
            md: [[[0.0; 2]; 8]; 2],
            fz: [0.0; 2],
            env: 0.0,
            nu,
            early: p.num("early")?,
            spread: p.num("spread")?,
            shimmer,
            shift: p.num("shift")?,
        }))
    }
}

impl Effect for ReverbFx {
    fn set(&mut self, i: usize, v: f32) {
        match i {
            0..11 => self.p[i] = v,
            // 11 は algo (作った時に決まる)
            11 => {}
            12 => self.early = v,
            13 => self.spread = v,
            14 => self.shimmer = v,
            _ => self.shift = v,
        }
    }
    fn control(&mut self, ctx: &Ctx) {
        let [size, damp, .., modulation, _, freeze] = self.p;
        if let Some(nu) = &mut self.nu {
            let z = if freeze >= 0.5 { 1.0 } else { 0.0 };
            self.fz = [self.fz[1], z];
            nu.coef.rt = tank::Space::rt(nu.hall, size);
            nu.coef.damp = damp.clamp(0.0, 1.0) * 0.7;
            nu.coef.modulation = modulation.clamp(0.0, 1.0);
            nu.coef.shimmer = self.shimmer.clamp(0.0, 1.0);
            nu.coef.ratio = 2f32.powf(self.shift.clamp(1.0, 24.0) / 12.0);
            return;
        }
        self.rv.feedback = 0.7 + 0.28 * size.clamp(0.0, 1.0);
        self.rv.damp = damp.clamp(0.0, 1.0) * 0.4;
        let z = if freeze >= 0.5 { 1.0 } else { 0.0 };
        self.fz = [self.fz[1], z];
        if modulation > 0.0 {
            // コム k の速さは 0.3〜1.1 Hz、位相はコムごとに 1/8、右は 1/4 周期ずらす。位相は曲頭からのサンプル位置で決める
            let a = modulation.min(1.0) * MOD_SAMPLES * ctx.sr / 44100.0;
            let at = |f: u64, rate: f64, ph: f64| {
                let x = (f as f64 * rate / ctx.sr as f64 + ph).fract() as f32;
                a * (1.0 + (TAU * x).sin())
            };
            for (ch, m) in self.md.iter_mut().enumerate() {
                for (k, e) in m.iter_mut().enumerate() {
                    let rate = 0.3 + 0.8 * k as f64 / 7.0;
                    let ph = k as f64 / 8.0 + ch as f64 * 0.25;
                    *e = [
                        at(ctx.frame, rate, ph),
                        at(ctx.frame + CTRL as u64, rate, ph),
                    ];
                }
            }
        }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let [.., modulation, duck, _] = self.p;
        if self.nu.is_some() {
            self.render_space(l, r, ctx);
        } else if modulation > 0.0 || duck > 0.0 || self.fz != [0.0; 2] {
            self.render::<true>(l, r, ctx);
        } else {
            self.render::<false>(l, r, ctx);
        }
    }
}

impl ReverbFx {
    /// plate・hall: 左右別に前処理 (ローカット・ハイカット・プリディレイ) → 初期反射と後部残響 (tank.rs)
    fn render_space(&mut self, l: &mut [f32], r: &mut [f32], ctx: &Ctx) {
        let sr = ctx.sr;
        let [_, _, mix, width, predelay, lowcut, highcut, dry, _, duck, _] = self.p;
        let nu = self.nu.as_mut().unwrap();
        // 1 より上は残響の Side をさらに広げる (M/S で Side を width 倍)
        let w = width.clamp(0.0, 2.0);
        let (w1, w2) = (0.5 + w * 0.5, 0.5 - w * 0.5);
        let pre = (predelay.clamp(0.0, 250.0) * 0.001 * sr) as usize;
        let lc = (lowcut > 0.0).then(|| (-TAU * lowcut.min(sr * 0.45) / sr).exp());
        let hc = (highcut > 0.0).then(|| (-TAU * highcut.min(sr * 0.45) / sr).exp());
        let off = (ctx.frame % CTRL as u64) as usize;
        let dk = (duck > 0.0).then(|| {
            let c = |t: f32| 1.0 - (-1.0 / (t * sr)).exp();
            (duck.min(1.0) * DUCK_K, c(DUCK_ATTACK), c(DUCK_RELEASE))
        });
        for i in 0..l.len() {
            let mut x = [l[i], r[i]];
            if self.spread != 1.0 {
                let (m, s) = ((x[0] + x[1]) * 0.5, (x[0] - x[1]) * 0.5 * self.spread);
                x = [m + s, m - s];
            }
            let g = dk.map(|(k, ca, cr)| {
                let a = (x[0] + x[1]).abs();
                self.env += (a - self.env) * if a > self.env { ca } else { cr };
                1.0 / (1.0 + k * self.env)
            });
            for (ch, x) in x.iter_mut().enumerate() {
                if let Some(a) = lc {
                    let [x1, y1] = nu.lc[ch];
                    let y = flush(a * (y1 + *x - x1));
                    nu.lc[ch] = [*x, y];
                    *x = y;
                }
                if let Some(a) = hc {
                    nu.hc[ch] = flush(*x + (nu.hc[ch] - *x) * a);
                    *x = nu.hc[ch];
                }
                if pre > 0 {
                    nu.pre[ch].push(*x);
                    *x = nu.pre[ch].read(pre + 1);
                }
            }
            nu.coef.freeze = if self.fz != [0.0; 2] {
                lerp(self.fz, off, i)
            } else {
                0.0
            };
            let frame = ctx.frame + i as u64;
            let (mut yl, mut yr) = nu.space.tick(x[0], x[1], &nu.coef, self.early, frame, sr);
            if let Some(g) = g {
                yl *= g;
                yr *= g;
            }
            if dry != 1.0 {
                l[i] *= dry;
                r[i] *= dry;
            }
            l[i] += (yl * w1 + yr * w2) * mix;
            r[i] += (yr * w1 + yl * w2) * mix;
        }
    }

    /// X が false なら modulation・duck・freeze の計算を全部外した形 (足す前と同じ計算・同じ速さ)
    fn render<const X: bool>(&mut self, l: &mut [f32], r: &mut [f32], ctx: &Ctx) {
        let sr = ctx.sr;
        let [
            _,
            _,
            mix,
            width,
            predelay,
            lowcut,
            highcut,
            dry,
            modulation,
            duck,
            _,
        ] = self.p;
        let rv = &mut self.rv;
        let w = width.clamp(0.0, 1.0);
        let (w1, w2) = (0.5 + w * 0.5, 0.5 - w * 0.5);
        let pre = (predelay.clamp(0.0, 250.0) * 0.001 * sr) as usize;
        let pre = pre.min(rv.pre.len() - 1);
        let lc = (lowcut > 0.0).then(|| (-TAU * lowcut.min(sr * 0.45) / sr).exp());
        let hc = (highcut > 0.0).then(|| (-TAU * highcut.min(sr * 0.45) / sr).exp());
        let off = (ctx.frame % CTRL as u64) as usize;
        let frz = X && self.fz != [0.0; 2];
        let modu = X && modulation > 0.0;
        let dk = (X && duck > 0.0).then(|| {
            let c = |t: f32| 1.0 - (-1.0 / (t * sr)).exp();
            (duck.min(1.0) * DUCK_K, c(DUCK_ATTACK), c(DUCK_RELEASE))
        });
        let (fb0, damp0) = (rv.feedback, rv.damp);
        let mut m = [[0.0f32; 8]; 2];
        for i in 0..l.len() {
            let mut x = l[i] + r[i];
            let g = dk.map(|(k, ca, cr)| {
                let a = x.abs();
                self.env += (a - self.env) * if a > self.env { ca } else { cr };
                1.0 / (1.0 + k * self.env)
            });
            if let Some(a) = lc {
                let [x1, y1] = rv.lc;
                let y = flush(a * (y1 + x - x1));
                rv.lc = [x, y];
                x = y;
            }
            if let Some(a) = hc {
                rv.hc = flush(x + (rv.hc - x) * a);
                x = rv.hc;
            }
            if pre > 0 {
                let n = rv.pre.len();
                rv.pre[rv.pw] = x;
                x = rv.pre[(rv.pw + n - pre) % n];
                rv.pw = (rv.pw + 1) % n;
            }
            if frz {
                // 入力を止め、帰還を 1・damp を 0 に (損失の無い循環なので大きくならない)
                let z = lerp(self.fz, off, i);
                x *= 1.0 - z;
                rv.feedback = fb0 * (1.0 - z) + z; // z = 1 でちょうど 1 (丸めで 1 を超えない)
                rv.damp = damp0 * (1.0 - z);
            }
            if modu {
                for (mc, e) in m.iter_mut().zip(&self.md) {
                    for (v, e) in mc.iter_mut().zip(e) {
                        *v = lerp(*e, off, i);
                    }
                }
            }
            let (mut yl, mut yr) = if modu {
                rv.process::<true>(x, &m)
            } else {
                rv.process::<false>(x, &m)
            };
            if let Some(g) = g {
                yl *= g;
                yr *= g;
            }
            if dry != 1.0 {
                l[i] *= dry;
                r[i] *= dry;
            }
            l[i] += (yl * w1 + yr * w2) * mix;
            r[i] += (yr * w1 + yl * w2) * mix;
        }
        if frz {
            (rv.feedback, rv.damp) = (fb0, damp0);
        }
    }
}

/// Freeverb (コム 8 本 + オールパス 4 本 × 左右) + 入力側のプリディレイ / ローカット / ハイカット
struct Freeverb {
    combs: [[(Vec<f32>, usize, f32); 8]; 2],
    aps: [[(Vec<f32>, usize); 4]; 2],
    feedback: f32,
    damp: f32,
    pre: Vec<f32>,
    pw: usize,
    lc: [f32; 2],
    hc: f32,
}

impl Freeverb {
    fn new(sr: f32) -> Freeverb {
        const C: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        const A: [usize; 4] = [556, 441, 341, 225];
        let k = sr / 44100.0;
        let len = |n: usize, ch: usize| (((n + ch * 23) as f32) * k) as usize;
        Freeverb {
            combs: [0, 1].map(|ch| C.map(|n| (vec![0.0; len(n, ch)], 0, 0.0))),
            aps: [0, 1].map(|ch| A.map(|n| (vec![0.0; len(n, ch)], 0))),
            feedback: 0.84,
            damp: 0.2,
            pre: vec![0.0; (sr * 0.25) as usize + 1],
            pw: 0,
            lc: [0.0; 2],
            hc: 0.0,
        }
    }

    /// MOD なら m (コムの読み出し位置のずれ。サンプル、0〜2·MOD_SAMPLES。遅れが m だけ短くなる) で線形補間して読む。
    /// MOD でなければ m は見ず、整数の位置で読む (足す前と同じ計算)
    #[inline]
    fn process<const MOD: bool>(&mut self, x: f32, m: &[[f32; 8]; 2]) -> (f32, f32) {
        let x = x * 0.015;
        let mut out = [0.0f32; 2];
        for ch in 0..2 {
            let mut acc = 0.0;
            for (k, (buf, i, filt)) in self.combs[ch].iter_mut().enumerate() {
                let y = if MOD {
                    let n = buf.len();
                    let d = m[ch][k];
                    let j = d as usize;
                    let a = buf[(*i + j) % n];
                    a + (buf[(*i + j + 1) % n] - a) * (d - j as f32)
                } else {
                    buf[*i]
                };
                *filt = y * (1.0 - self.damp) + *filt * self.damp;
                buf[*i] = x + *filt * self.feedback;
                *i = (*i + 1) % buf.len();
                acc += y;
            }
            for (buf, i) in self.aps[ch].iter_mut() {
                let b = buf[*i];
                buf[*i] = acc + b * 0.5;
                *i = (*i + 1) % buf.len();
                acc = b - acc;
            }
            out[ch] = acc;
        }
        (out[0] * 3.0, out[1] * 3.0)
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Reverb)
}

ibgm_sdk::export_plugin!(register);

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::{CTRL, Value};

    const SR: f32 = 48_000.0;

    /// 項目 set を書き換えた reverb に (l, r) を通す (制御ブロックごとに auto(サンプル位置) → control → process)
    fn run_auto(
        set: &[(&str, f32)],
        xl: &[f32],
        xr: &[f32],
        mut auto: impl FnMut(usize, &mut dyn Effect),
    ) -> (Vec<f32>, Vec<f32>) {
        run_algo("freeverb", set, xl, xr, &mut auto)
    }

    /// algo を選んで [`run_auto`] と同じに通す
    fn run_algo(
        algo: &str,
        set: &[(&str, f32)],
        xl: &[f32],
        xr: &[f32],
        auto: &mut dyn FnMut(usize, &mut dyn Effect),
    ) -> (Vec<f32>, Vec<f32>) {
        let mut p = ParamMap::defaults(Reverb.params());
        for (n, v) in set {
            p.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = Value::Num(*v);
        }
        p.0.iter_mut().find(|(k, _)| *k == "algo").unwrap().1 = Value::Text(algo.into());
        let mut fx = Reverb.create(&p, SR).unwrap();
        let (mut l, mut r) = (xl.to_vec(), xr.to_vec());
        for (i, (bl, br)) in l.chunks_mut(CTRL).zip(r.chunks_mut(CTRL)).enumerate() {
            let ctx = Ctx {
                sr: SR,
                spb: 24_000.0,
                beat: 0.0,
                frame: (i * CTRL) as u64,
            };
            auto(i * CTRL, fx.as_mut());
            fx.control(&ctx);
            fx.process(bl, br, None, &ctx);
        }
        (l, r)
    }

    fn run(set: &[(&str, f32)], xl: &[f32], xr: &[f32]) -> (Vec<f32>, Vec<f32>) {
        run_auto(set, xl, xr, |_, _| {})
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    fn db(x: f32) -> f32 {
        20.0 * x.log10()
    }

    /// 秒の範囲 [a, b) のサンプル
    fn span(x: &[f32], a: f32, b: f32) -> &[f32] {
        &x[(a * SR) as usize..(b * SR) as usize]
    }

    fn noise(n: usize, seed: u32) -> Vec<f32> {
        let mut s = seed;
        (0..n).map(|_| ibgm_dsp::rand(&mut s) * 0.3).collect()
    }

    /// 出力のビット列の FNV-1a
    fn hash(l: &[f32], r: &[f32]) -> u64 {
        l.iter().chain(r).fold(0xcbf2_9ce4_8422_2325, |h, x| {
            (h ^ x.to_bits() as u64).wrapping_mul(0x100_0000_01b3)
        })
    }

    /// 既定値 (mod・duck・freeze が 0) は足す前の出力とビット一致 (値は足す前のコードで取った)。
    /// exp を使う lowcut・highcut は OS の数学ライブラリで変わりうるので外す
    #[test]
    fn default_matches_before() {
        let (xl, xr) = (noise(24_000, 1), noise(24_000, 7));
        let (l, r) = run(&[], &xl, &xr);
        let (l2, r2) = run(
            &[
                ("size", 0.9),
                ("predelay", 30.0),
                ("dry", 0.5),
                ("width", 0.6),
            ],
            &xl,
            &xr,
        );
        println!("{:#x} {:#x}", hash(&l, &r), hash(&l2, &r2));
        assert_eq!(
            [hash(&l, &r), hash(&l2, &r2)],
            [0x362e_1956_660c_6a7a, 0xfaa8_2f48_8efc_296f]
        );
    }

    /// modulation の効き (インパルスの尾 0.5〜2.5 秒、size 0.9)。Freeverb の左右はコムの長さが違うので mod 0 でも相関はほぼ 0
    /// (0.007) で、mod で下がる余地が無い。効くのはコムの共振の鳴き: 200〜1200 Hz のスペクトルの尖り (上位 1% と中央値の比)
    /// が 14.7 → 11.7 dB。尾の大きさは線形補間の読みの高域の損失で 1.3 dB ほど下がる
    #[test]
    fn modulation_smears_ringing() {
        let mut x = vec![0.0; (3.0 * SR) as usize];
        x[0] = 1.0;
        let corr = |l: &[f32], r: &[f32]| {
            let lr: f32 = l.iter().zip(r).map(|(a, b)| a * b).sum();
            let ll: f32 = l.iter().map(|a| a * a).sum();
            let rr: f32 = r.iter().map(|a| a * a).sum();
            lr / (ll * rr).sqrt()
        };
        // 200〜1200 Hz を 1 Hz おきに Goertzel で測り、上位 1% と中央値の比 (dB)
        let peaky = |x: &[f32]| {
            let mut m: Vec<f32> = (200..1200)
                .map(|hz| {
                    let c = 2.0 * (TAU * hz as f32 / SR).cos();
                    let (mut s1, mut s2) = (0.0f32, 0.0f32);
                    for v in x {
                        (s1, s2) = (v + c * s1 - s2, s1);
                    }
                    s1 * s1 + s2 * s2 - c * s1 * s2
                })
                .collect();
            m.sort_by(f32::total_cmp);
            10.0 * (m[990] / m[500]).log10()
        };
        let m = [0.0, 1.0].map(|mo| {
            let (l, r) = run(
                &[
                    ("modulation", mo),
                    ("dry", 0.0),
                    ("mix", 1.0),
                    ("size", 0.9),
                ],
                &x,
                &x,
            );
            let (l, r) = (span(&l, 0.5, 2.5), span(&r, 0.5, 2.5));
            (peaky(l), corr(l, r), db(rms(l)))
        });
        println!(
            "mod 0 → 1: 尖り {:.2} → {:.2} dB、相関 {:.4} → {:.4}、尾の RMS {:.2} → {:.2} dB",
            m[0].0, m[1].0, m[0].1, m[1].1, m[0].2, m[1].2
        );
        assert!(m[1].0 < m[0].0 - 2.0);
        assert!(m[1].1.abs() < 0.05);
        assert!((m[1].2 - m[0].2).abs() < 2.0);
    }

    /// duck 1 で音が鳴っている間は wet が下がり、切れたあとは尾が戻る (440 Hz を 1 秒、そのあと無音)
    #[test]
    fn duck_lowers_wet_while_playing() {
        let n = (2.0 * SR) as usize;
        let x: Vec<f32> = (0..n)
            .map(|i| {
                if i < SR as usize {
                    0.3 * (TAU * 440.0 * i as f32 / SR).sin()
                } else {
                    0.0
                }
            })
            .collect();
        let wet = |d: f32| run(&[("duck", d), ("dry", 0.0), ("mix", 1.0)], &x, &x).0;
        let (w0, w1) = (wet(0.0), wet(1.0));
        let on = db(rms(span(&w1, 0.5, 1.0)) / rms(span(&w0, 0.5, 1.0)));
        let off = db(rms(span(&w1, 1.2, 1.6)) / rms(span(&w0, 1.2, 1.6)));
        println!("鳴っている間 {on:.2} dB、切れたあと (0.2〜0.6 秒) {off:.2} dB");
        assert!(on < -10.0, "{on}");
        assert!(off > -1.0, "{off}");
    }

    /// 途中 (0.5 秒) から freeze 1 をオートメーションで掛けると、入力が続いても止まり、尾が 10 秒残って大きくならない
    /// (mod 0 は損失の無い循環でほぼ一定。mod 1 は線形補間の読みの高域の損失で 10 秒に −5 dB ほど減る)。
    /// 入力が 1 秒で止まる場合に 6 秒で外すと、尾は普通に減る
    #[test]
    fn freeze_holds_tail() {
        let x = noise((12.0 * SR) as usize, 5);
        let mut x1 = x.clone();
        x1[SR as usize..].fill(0.0);
        let go = |x: &[f32], m: f32, off: Option<f32>| {
            run_auto(
                &[("modulation", m), ("dry", 0.0), ("mix", 1.0)],
                x,
                x,
                |f, fx| {
                    if f == (0.5 * SR) as usize {
                        fx.set(10, 1.0);
                    }
                    if off.is_some_and(|t| f == (t * SR) as usize) {
                        fx.set(10, 0.0);
                    }
                },
            )
        };
        for (m, lo) in [(0.0, 0.9), (1.0, 0.4)] {
            let (l, r) = go(&x, m, None);
            assert!(l.iter().chain(&r).all(|v| v.is_finite()));
            let a = rms(span(&l, 0.6, 1.6));
            let b = rms(span(&l, 10.0, 11.0));
            println!("mod {m}: 1 秒目 {:.2} dB → 10 秒目 {:.2} dB", db(a), db(b));
            assert!(b > a * lo, "{a} → {b}");
            // 1 秒ごとの窓で 1 秒目より大きくならない
            for k in 2..11 {
                assert!(rms(span(&l, k as f32, k as f32 + 1.0)) <= a * 1.05);
            }
        }
        let (l, _) = go(&x1, 0.0, Some(6.0));
        let t = db(rms(span(&l, 10.0, 11.0)) / rms(span(&l, 0.6, 1.6)));
        println!("6 秒で外したあと 10 秒目 {t:.1} dB");
        assert!(t < -40.0, "{t}");
    }

    /// 残響だけ (dry 0・mix 1) を algo で
    fn wet(algo: &str, set: &[(&str, f32)], xl: &[f32], xr: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let mut v = vec![("dry", 0.0), ("mix", 1.0)];
        v.extend_from_slice(set);
        run_algo(algo, &v, xl, xr, &mut |_, _| {})
    }

    fn corr(l: &[f32], r: &[f32]) -> f32 {
        let lr: f32 = l.iter().zip(r).map(|(a, b)| a * b).sum();
        let ll: f32 = l.iter().map(|a| a * a).sum();
        let rr: f32 = r.iter().map(|a| a * a).sum();
        lr / (ll * rr).sqrt()
    }

    /// 同じ mix で残響の大きさが Freeverb と揃う (続くノイズの 2〜4 秒目、真ん中の音)。共有のバスの大きさ
    /// (plate 0.35・hall 0.6) を、トラックに挿していた典型 (Freeverb 0.5・0.8) と比べる
    #[test]
    fn level_matches_freeverb() {
        let x = noise((4.0 * SR) as usize, 3);
        let lv = |a: &str, size: f32| {
            let (l, r) = wet(a, &[("size", size)], &x, &x);
            db((rms(span(&l, 2.0, 4.0)) + rms(span(&r, 2.0, 4.0))) / 2.0)
        };
        let (p, f5) = (lv("plate", 0.35), lv("freeverb", 0.5));
        let (h, f8) = (lv("hall", 0.6), lv("freeverb", 0.8));
        println!("plate {p:.2} / freeverb 0.5 {f5:.2}、hall {h:.2} / freeverb 0.8 {f8:.2} dB");
        assert!((p - f5).abs() < 1.5 && (h - f8).abs() < 1.5);
    }

    /// 左だけの音は残響も左に寄る (Freeverb はモノにまとめるので左右が同じ)。真ん中の音の尾は左右が揃わない (広がる)
    #[test]
    fn keeps_stereo_image() {
        let x = noise((2.0 * SR) as usize, 9);
        let z = vec![0.0; x.len()];
        for a in ["plate", "hall"] {
            let (l, r) = wet(a, &[("early", 0.5)], &x, &z);
            let side = db(rms(&l) / rms(&r));
            let (cl, cr) = wet(a, &[], &x, &x);
            let c = corr(span(&cl, 0.5, 2.0), span(&cr, 0.5, 2.0));
            println!("{a}: 左だけの音の残響の左右差 {side:.1} dB、真ん中の音の尾の相関 {c:.2}");
            assert!(side > 6.0, "{a} {side}");
            assert!(c.abs() < 0.5, "{a} {c}");
        }
        let (l, r) = wet("freeverb", &[], &x, &z);
        assert!(db(rms(&l) / rms(&r)).abs() < 1.0);
    }

    /// インパルスの尾が −60 dB に落ちる時間が size の RT60 の ±35 % (100 ms ごとの RMS が最初の窓から 60 dB 下がる時刻)
    #[test]
    fn decay_follows_size() {
        let mut x = vec![0.0; (7.0 * SR) as usize];
        x[0] = 1.0;
        for (a, size) in [("plate", 0.35), ("hall", 0.6), ("hall", 0.2)] {
            let (l, _) = wet(a, &[("size", size), ("damp", 0.0)], &x, &x);
            let w = (0.1 * SR) as usize;
            let e: Vec<f32> = l.chunks(w).map(|c| db(rms(c))).collect();
            let top = e[1];
            // 最初の窓 (初期の立ち上がり) から 30 dB 落ちる時刻の 2 倍 (床のノイズに埋もれないように T30 で見る)
            let t30 = e.iter().skip(1).position(|v| *v < top - 30.0).unwrap() as f32 * 0.1;
            let rt = tank::Space::rt(a == "hall", size);
            println!(
                "{a} {size}: RT60 の目標 {rt:.2} 秒、測った値 {:.2} 秒",
                t30 * 2.0
            );
            assert!((t30 * 2.0 - rt).abs() < rt * 0.35, "{a} {size}");
        }
    }

    /// plate・hall の freeze: 0.5 秒から掛けると入力が続いても尾が保たれ、大きくならない
    #[test]
    fn freeze_holds_tail_space() {
        let x = noise((6.0 * SR) as usize, 5);
        for a in ["plate", "hall"] {
            let (l, r) = run_algo(a, &[("dry", 0.0), ("mix", 1.0)], &x, &x, &mut |f, fx| {
                if f == (0.5 * SR) as usize {
                    fx.set(10, 1.0);
                }
            });
            assert!(l.iter().chain(&r).all(|v| v.is_finite()));
            let (p, q) = (rms(span(&l, 0.6, 1.6)), rms(span(&l, 5.0, 6.0)));
            println!("{a}: 1 秒目 {:.2} dB → 5 秒目 {:.2} dB", db(p), db(q));
            assert!(q > p * 0.5 && q < p * 1.1, "{a} {p} {q}");
        }
    }

    /// 帯域の大きさ (hz の ±2.8 % を 15 点の Goertzel で)
    fn band(x: &[f32], hz: f32) -> f32 {
        (0..15)
            .map(|k| {
                let f = hz * (1.0 + (k as f32 - 7.0) * 0.004);
                let c = 2.0 * (TAU * f / SR).cos();
                let (mut s1, mut s2) = (0.0f32, 0.0f32);
                for v in x {
                    (s1, s2) = (v + c * s1 - s2, s1);
                }
                s1 * s1 + s2 * s2 - c * s1 * s2
            })
            .sum::<f32>()
            .sqrt()
    }

    /// 440 Hz を 0.5 秒鳴らした尾 (1〜2 秒) の、shift 上の帯域の 440 Hz との差 (dB) と、2 秒目の大きさ (頭の 0.5 秒との差、dB)
    fn shimmer_tail(a: &str, set: &[(&str, f32)], up: f32) -> (f32, f32) {
        let n = (3.0 * SR) as usize;
        let x: Vec<f32> = (0..n)
            .map(|i| {
                if i < SR as usize / 2 {
                    0.3 * (TAU * 440.0 * i as f32 / SR).sin()
                } else {
                    0.0
                }
            })
            .collect();
        let (l, _) = wet(a, set, &x, &x);
        let t = span(&l, 1.0, 2.0);
        (
            db(band(t, 440.0 * up) / band(t, 440.0)),
            db(rms(span(&l, 2.0, 2.5)) / rms(span(&l, 0.0, 0.5))),
        )
    }

    /// shimmer で尾に 1 オクターブ上 (shift 7 なら 5 度上) が積もる。0 では元の音だけ
    #[test]
    fn shimmer_adds_octave() {
        for a in ["plate", "hall"] {
            let s = [0.0, 0.3, 0.6].map(|m| shimmer_tail(a, &[("size", 0.6), ("shimmer", m)], 2.0));
            let (f, _) = shimmer_tail(
                a,
                &[("size", 0.6), ("shimmer", 0.6), ("shift", 7.0)],
                1.4983,
            );
            println!(
                "{a}: 尾の 880 Hz − 440 Hz {:.1} / {:.1} / {:.1} dB、2 秒目 {:.1} / {:.1} / {:.1} dB (shimmer 0 / 0.3 / 0.6)、shift 7 の 659 Hz {f:.1} dB",
                s[0].0, s[1].0, s[2].0, s[0].1, s[1].1, s[2].1
            );
            assert!(
                s[0].0 < -35.0 && s[1].0 > -20.0 && s[2].0 > s[1].0,
                "{a} {s:?}"
            );
            assert!(f > -20.0, "{a} {f}");
        }
    }

    /// 帰還を強く (size 1・damp 0・shimmer 1) してノイズを 4 秒入れても、尾が大きくならず有限で、止めると消える。
    /// shift 0 (1 に丸める)・1・7・12・24、freeze を 1 秒から掛けたもの。shift を丸めないと 0 (ずらさない) では帰還の補い (`tank::SH_GAIN`) の分だけ
    /// 1 秒に 8 dB ずつ大きくなった (hall)。1 半音でもずらせば上へ移って減る
    #[test]
    fn sustains_without_growth() {
        let mut x = noise((14.0 * SR) as usize, 11);
        x[(4.0 * SR) as usize..].fill(0.0);
        for a in ["plate", "hall"] {
            for (shift, frz) in [
                (0.0, false),
                (1.0, false),
                (7.0, false),
                (12.0, false),
                (24.0, false),
                (12.0, true),
            ] {
                let set = [
                    ("size", 1.0),
                    ("damp", 0.0),
                    ("shimmer", 1.0),
                    ("shift", shift),
                    ("dry", 0.0),
                    ("mix", 1.0),
                ];
                let (l, r) = run_algo(a, &set, &x, &x, &mut |f, fx| {
                    if frz && f == SR as usize {
                        fx.set(10, 1.0);
                    }
                });
                assert!(l.iter().chain(&r).all(|v| v.is_finite()));
                let top = rms(span(&l, 3.0, 4.0));
                let w: Vec<f32> = (4..14)
                    .map(|k| db(rms(span(&l, k as f32, k as f32 + 1.0)) / top))
                    .collect();
                println!("{a} shift {shift} freeze {frz}: 入力を止めたあと 1 秒ごと {w:.0?} dB");
                assert!(w.iter().all(|v| *v < 1.0), "{a} {shift} {w:?}");
                if !frz {
                    assert!(w[9] < -40.0, "{a} {shift} {w:?}");
                }
            }
        }
    }

    /// shimmer は plate・hall だけ (freeverb で 0 より大きいと作る時にエラー)
    #[test]
    fn shimmer_needs_plate_or_hall() {
        let mut p = ParamMap::defaults(Reverb.params());
        p.0.iter_mut().find(|(k, _)| *k == "shimmer").unwrap().1 = Value::Num(0.5);
        assert!(Reverb.create(&p, SR).is_err());
    }
}
