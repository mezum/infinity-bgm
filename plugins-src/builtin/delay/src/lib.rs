//! 組み込みのエフェクト `delay` (`cargo xtask wasm` が plugins/builtin/delay/delay.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::flush;
use ibgm_dsp::os::{OS4_DELAY, Os4};
use ibgm_dsp::params::num;
use ibgm_sdk::{Ctx, Effect, EffectKind, Param, ParamDesc, ParamMap, Registry};
use std::f32::consts::TAU;

/// テンポ同期ディレイ。time は拍 (0.75 = 付点 8 分)。帰還路に damp (ローパス) と lowcut (Hz、0 で無効)。
/// dry は元の音の量 (1 で従来どおり、0 でエコーだけ。共有のバスに置くとき)。
/// テープ風の項目 (docs/sound_issues_plan.md の P11): wow・flutter (ms) は読み出し位置の揺れ (小数の遅れを線形補間で読む)、
/// drive は書き込み (録音ヘッド) の tanh (4 倍のレート。作った時に 0 より大きいときだけ)、duck は入力が鳴っている間 wet を下げる量、
/// offset (拍) は右の読み出しだけ遅らせる。どれも 0 なら足す前と同じ計算
pub struct Delay;

/// wow の速さ (Hz)。テープの回転むら (遅い揺れ、0.5〜1.5 Hz の例。docs/sound_issues_plan.md の P11 の出典)
const WOW_HZ: f64 = 0.5;
/// flutter の速さ (Hz)。2 つの割り切れない速さを 0.6 : 0.4 で混ぜ、規則的に聞こえにくくする (9 Hz 前後の例)
const FLUTTER_HZ: [(f64, f32); 2] = [(8.7, 0.6), (13.1, 0.4)];
/// duck の検出のアタック・リリース (秒) と効きの強さ (reverb の duck と同じ: wet × 1 / (1 + duck·DUCK_K·e))
const DUCK_ATTACK: f32 = 0.001;
const DUCK_RELEASE: f32 = 0.05;
const DUCK_K: f32 = 16.0;

struct DelayFx {
    time: f32,
    feedback: f32,
    mix: f32,
    pingpong: bool,
    damp: f32,
    lowcut: f32,
    dry: f32,
    wow: f32,
    flutter: f32,
    drive: f32,
    duck: f32,
    offset: f32,
    buf: [Vec<f32>; 2],
    w: usize,
    lp: [f32; 2],
    /// lowcut の 1 次ハイパス (x1, y1)
    hp: [[f32; 2]; 2],
    /// drive の 4 倍のレートの tanh (作った時の drive が 0 なら None)
    os: Option<Box<[Os4; 2]>>,
    /// duck の入力の包絡
    env: f32,
}

impl EffectKind for Delay {
    fn name(&self) -> &str {
        "delay"
    }
    fn params(&self) -> &[ParamDesc] {
        // 足す項目は末尾に (既存の番号 = オートメーションの番号を動かさない)
        const P: &[ParamDesc] = &[
            num("time", 0.75),
            num("feedback", 0.4),
            num("mix", 0.3),
            ParamDesc {
                name: "pingpong",
                default: Param::Bool(true),
            },
            num("damp", 0.3),
            num("lowcut", 0.0),
            num("dry", 1.0),
            num("wow", 0.0),
            num("flutter", 0.0),
            num("drive", 0.0),
            num("duck", 0.0),
            num("offset", 0.0),
        ];
        P
    }
    fn create(&self, p: &ParamMap, sr: f32) -> Result<Box<dyn Effect>, String> {
        let drive = p.num("drive")?;
        Ok(Box::new(DelayFx {
            time: p.num("time")?,
            feedback: p.num("feedback")?,
            mix: p.num("mix")?,
            pingpong: p.flag("pingpong")?,
            damp: p.num("damp")?,
            lowcut: p.num("lowcut")?,
            dry: p.num("dry")?,
            wow: p.num("wow")?,
            flutter: p.num("flutter")?,
            drive,
            duck: p.num("duck")?,
            offset: p.num("offset")?,
            // 最大 4 秒
            buf: [
                vec![0.0; (sr * 4.0) as usize],
                vec![0.0; (sr * 4.0) as usize],
            ],
            w: 0,
            lp: [0.0; 2],
            hp: [[0.0; 2]; 2],
            os: (drive > 0.0).then(Box::default),
            env: 0.0,
        }))
    }
}

impl Effect for DelayFx {
    fn set(&mut self, i: usize, v: f32) {
        *match i {
            0 => &mut self.time,
            1 => &mut self.feedback,
            2 => &mut self.mix,
            4 => &mut self.damp,
            5 => &mut self.lowcut,
            6 => &mut self.dry,
            7 => &mut self.wow,
            8 => &mut self.flutter,
            9 => &mut self.drive,
            10 => &mut self.duck,
            _ => &mut self.offset,
        } = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        if self.wow > 0.0 || self.flutter > 0.0 || self.os.is_some() || self.duck > 0.0 {
            self.render_tape(l, r, ctx);
            return;
        }
        let sr = ctx.sr;
        let (buf, w, lp, hp) = (&mut self.buf, &mut self.w, &mut self.lp, &mut self.hp);
        let len = buf[0].len();
        let d = ((self.time * ctx.spb) as usize).clamp(1, len - 1);
        // offset 0 なら右も同じ位置 (足す前と同じ計算)
        let dr = if self.offset != 0.0 {
            (((self.time + self.offset) * ctx.spb) as usize).clamp(1, len - 1)
        } else {
            d
        };
        let damp = self.damp.clamp(0.0, 0.99);
        let fb = self.feedback.clamp(0.0, 0.95);
        let hc = (self.lowcut > 0.0).then(|| (-TAU * self.lowcut.min(sr * 0.45) / sr).exp());
        for i in 0..l.len() {
            let (yl, yr) = (buf[0][(*w + len - d) % len], buf[1][(*w + len - dr) % len]);
            lp[0] += (yl - lp[0]) * (1.0 - damp);
            lp[1] += (yr - lp[1]) * (1.0 - damp);
            let mut f = *lp;
            if let Some(a) = hc {
                for ch in 0..2 {
                    let [x1, y1] = hp[ch];
                    let y = flush(a * (y1 + f[ch] - x1));
                    hp[ch] = [f[ch], y];
                    f[ch] = y;
                }
            }
            if self.pingpong {
                // 入力は左へ、帰還は左右を交差
                buf[0][*w] = (l[i] + r[i]) * 0.5 + f[1] * fb;
                buf[1][*w] = f[0] * fb;
            } else {
                buf[0][*w] = l[i] + f[0] * fb;
                buf[1][*w] = r[i] + f[1] * fb;
            }
            if self.dry != 1.0 {
                l[i] *= self.dry;
                r[i] *= self.dry;
            }
            l[i] += yl * self.mix;
            r[i] += yr * self.mix;
            *w = (*w + 1) % len;
        }
    }
}

impl DelayFx {
    /// テープ風の項目を使うときの形: 小数の遅れ (線形補間)・wow / flutter の揺れ・録音の drive・ducking。
    /// 揺れの位相は曲頭からのサンプル位置で決める (ブロックの区切りに依らない)。右は揺れを 1/4 周期ずらす
    fn render_tape(&mut self, l: &mut [f32], r: &mut [f32], ctx: &Ctx) {
        let sr = ctx.sr;
        let len = self.buf[0].len();
        let ms = sr * 0.001;
        let (wow, flutter) = (self.wow.max(0.0) * ms, self.flutter.max(0.0) * ms);
        // drive の 4 倍の往復の遅れの分だけ手前を読む (書き込みが OS4_DELAY 遅れるため)
        let lat = if self.os.is_some() {
            OS4_DELAY as f32
        } else {
            0.0
        };
        let base = [self.time, self.time + self.offset].map(|t| t * ctx.spb - lat);
        let damp = self.damp.clamp(0.0, 0.99);
        let fb = self.feedback.clamp(0.0, 0.95);
        let hc = (self.lowcut > 0.0).then(|| (-TAU * self.lowcut.min(sr * 0.45) / sr).exp());
        let g = self.drive.max(1e-3);
        let dk = (self.duck > 0.0).then(|| {
            let c = |t: f32| 1.0 - (-1.0 / (t * sr)).exp();
            (self.duck.min(1.0) * DUCK_K, c(DUCK_ATTACK), c(DUCK_RELEASE))
        });
        let sin = |hz: f64, f: u64, ph: f64| {
            (TAU * (f as f64 * hz / sr as f64 + ph).fract() as f32).sin()
        };
        for i in 0..l.len() {
            let f = ctx.frame + i as u64;
            let mut y = [0.0f32; 2];
            for (ch, y) in y.iter_mut().enumerate() {
                let ph = ch as f64 * 0.25;
                let mut d = base[ch];
                if wow > 0.0 {
                    d += wow * (1.0 + sin(WOW_HZ, f, ph));
                }
                if flutter > 0.0 {
                    let s: f32 = FLUTTER_HZ.iter().map(|&(hz, a)| a * sin(hz, f, ph)).sum();
                    d += flutter * (1.0 + s);
                }
                let d = d.clamp(1.0, (len - 2) as f32);
                let k = d as usize;
                let buf = &self.buf[ch];
                let a = buf[(self.w + len - k) % len];
                let b = buf[(self.w + len - k - 1) % len];
                *y = a + (b - a) * (d - k as f32);
            }
            let [yl, yr] = y;
            self.lp[0] += (yl - self.lp[0]) * (1.0 - damp);
            self.lp[1] += (yr - self.lp[1]) * (1.0 - damp);
            let mut fv = self.lp;
            if let Some(a) = hc {
                for ch in 0..2 {
                    let [x1, y1] = self.hp[ch];
                    let y = flush(a * (y1 + fv[ch] - x1));
                    self.hp[ch] = [fv[ch], y];
                    fv[ch] = y;
                }
            }
            let mut v = if self.pingpong {
                [(l[i] + r[i]) * 0.5 + fv[1] * fb, fv[0] * fb]
            } else {
                [l[i] + fv[0] * fb, r[i] + fv[1] * fb]
            };
            if let Some(os) = &mut self.os {
                // 小さい音の傾きは 1 のまま、大きい音ほど潰れる
                for (o, v) in os.iter_mut().zip(&mut v) {
                    *v = flush(o.run(*v, |x| (g * x).tanh() / g));
                }
            }
            self.buf[0][self.w] = v[0];
            self.buf[1][self.w] = v[1];
            let gd = dk.map_or(1.0, |(k, ca, cr)| {
                let a = (l[i] + r[i]).abs();
                self.env += (a - self.env) * if a > self.env { ca } else { cr };
                1.0 / (1.0 + k * self.env)
            });
            if self.dry != 1.0 {
                l[i] *= self.dry;
                r[i] *= self.dry;
            }
            l[i] += yl * self.mix * gd;
            r[i] += yr * self.mix * gd;
            self.w = (self.w + 1) % len;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Delay)
}

ibgm_sdk::export_plugin!(register);

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::{CTRL, Value};

    const SR: f32 = 48_000.0;

    /// 項目 set の delay に (l, r) を block サンプルずつ通す (120 BPM、1 拍 24000 サンプル)
    fn run_block(
        set: &[(&str, f32)],
        flags: &[(&str, bool)],
        xl: &[f32],
        xr: &[f32],
        block: usize,
    ) -> (Vec<f32>, Vec<f32>) {
        let mut p = ParamMap::defaults(Delay.params());
        for (n, v) in set {
            p.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = Value::Num(*v);
        }
        for (n, v) in flags {
            p.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = Value::Bool(*v);
        }
        let mut fx = Delay.create(&p, SR).unwrap();
        let (mut l, mut r) = (xl.to_vec(), xr.to_vec());
        let mut f = 0;
        for (bl, br) in l.chunks_mut(block).zip(r.chunks_mut(block)) {
            let ctx = Ctx {
                sr: SR,
                spb: 24_000.0,
                beat: 0.0,
                frame: f as u64,
            };
            if f % CTRL == 0 {
                fx.control(&ctx);
            }
            fx.process(bl, br, None, &ctx);
            f += bl.len();
        }
        (l, r)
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

    /// 既定値 (新しい項目が 0) は足す前の出力とビット一致 (値は足す前のコードで取った)。
    /// exp を使う lowcut は OS の数学ライブラリで変わりうるので外す
    #[test]
    fn default_matches_before() {
        let (xl, xr) = (noise(60_000, 1), noise(60_000, 7));
        let h: Vec<u64> = [
            (vec![], true),
            (
                vec![
                    ("time", 0.5),
                    ("feedback", 0.7),
                    ("damp", 0.6),
                    ("dry", 0.4),
                ],
                true,
            ),
            (vec![("time", 0.33), ("mix", 0.8)], false),
        ]
        .iter()
        .map(|(s, pp)| {
            let (l, r) = run_block(s, &[("pingpong", *pp)], &xl, &xr, 32);
            hash(&l, &r)
        })
        .collect();
        println!("{h:#x?}");
        assert_eq!(
            h,
            [
                0xde77_76c5_570f_f02e,
                0x4b01_e629_0ee3_07a1,
                0xa521_92a1_d385_1b57
            ]
        );
    }

    fn run(set: &[(&str, f32)], xl: &[f32], xr: &[f32]) -> (Vec<f32>, Vec<f32>) {
        run_block(set, &[("pingpong", false)], xl, xr, 32)
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    fn db(x: f32) -> f32 {
        20.0 * x.log10()
    }

    fn sine(hz: f32, amp: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| amp * (TAU * hz * i as f32 / SR).sin())
            .collect()
    }

    /// 上向きに 0 を横切る時刻 (線形補間) の間隔から、周波数の最小・最大 (Hz)
    fn freq_range(x: &[f32]) -> (f32, f32) {
        let z: Vec<f32> = (1..x.len())
            .filter(|&i| x[i - 1] < 0.0 && x[i] >= 0.0)
            .map(|i| i as f32 - x[i] / (x[i] - x[i - 1]))
            .collect();
        z.windows(2).fold((f32::MAX, 0.0f32), |(lo, hi), w| {
            let f = SR / (w[1] - w[0]);
            (lo.min(f), hi.max(f))
        })
    }

    /// wow 2 ms (0.5 Hz) で 1 kHz のエコーの音の高さが揺れる。揺れの最大は 2π·0.5 Hz·2 ms = ±0.63 % (±6.3 Hz)。
    /// 揺らさないと 1 kHz のまま。flutter 0.3 ms は速い (8.7・13.1 Hz) 細かい揺れ
    #[test]
    fn wow_bends_pitch() {
        let x = sine(1000.0, 0.5, (3.0 * SR) as usize);
        let echo = |set: &[(&str, f32)]| {
            let mut s = vec![
                ("dry", 0.0),
                ("mix", 1.0),
                ("feedback", 0.0),
                ("time", 0.25),
            ];
            s.extend_from_slice(set);
            let (l, r) = run(&s, &x, &x);
            (freq_range(&l[SR as usize..]), freq_range(&r[SR as usize..]))
        };
        let (a, _) = echo(&[]);
        let (w, wr) = echo(&[("wow", 2.0)]);
        let (fl, _) = echo(&[("flutter", 0.3)]);
        println!("揺れなし {a:.2?}、wow 2 ms 左 {w:.2?} 右 {wr:.2?}、flutter 0.3 ms {fl:.2?} Hz");
        // 0 を横切る時刻の補間の誤差で ±0.3 Hz ほどぶれる
        assert!(a.1 - a.0 < 1.0, "{a:?}");
        for (lo, hi) in [w, wr] {
            assert!((hi - 1000.0 - 6.3).abs() < 1.0 && (1000.0 - lo - 6.3).abs() < 1.0);
        }
        // flutter: 0.3 ms × (8.7·0.6 + 13.1·0.4)·2π ≒ ±2 %
        assert!(fl.1 - fl.0 > 20.0 && fl.1 - fl.0 < 60.0, "{fl:?}");
    }

    /// offset 0.25 拍で右だけ 6000 サンプル遅れる (左は time の 24000 のまま)
    #[test]
    fn offset_delays_right_only() {
        let mut x = vec![0.0; 60_000];
        x[0] = 1.0;
        let peak = |v: &[f32]| {
            (1..v.len())
                .max_by(|a, b| v[*a].abs().total_cmp(&v[*b].abs()))
                .unwrap()
        };
        for wow in [0.0, 0.001] {
            let (l, r) = run(
                &[
                    ("time", 1.0),
                    ("offset", 0.25),
                    ("dry", 0.0),
                    ("feedback", 0.0),
                    ("wow", wow),
                ],
                &x,
                &x,
            );
            assert_eq!((peak(&l), peak(&r)), (24_000, 30_000), "wow {wow}");
        }
    }

    /// duck 1 で入力が鳴っている間はエコーが下がり、切れたあとは戻る (440 Hz を 1 秒、そのあと無音。time 0.25 拍)
    #[test]
    fn duck_lowers_echo_while_playing() {
        let n = (2.0 * SR) as usize;
        let mut x = sine(440.0, 0.3, n);
        x[SR as usize..].fill(0.0);
        let wet = |d: f32| {
            run(
                &[
                    ("duck", d),
                    ("dry", 0.0),
                    ("mix", 1.0),
                    ("feedback", 0.6),
                    ("time", 0.25),
                ],
                &x,
                &x,
            )
            .0
        };
        let (w0, w1) = (wet(0.0), wet(1.0));
        let at = |w: &[f32], a: f32, b: f32| rms(&w[(a * SR) as usize..(b * SR) as usize]);
        let on = db(at(&w1, 0.5, 1.0) / at(&w0, 0.5, 1.0));
        let off = db(at(&w1, 1.2, 1.6) / at(&w0, 1.2, 1.6));
        println!("鳴っている間 {on:.2} dB、切れたあと (0.2〜0.6 秒) {off:.2} dB");
        assert!(on < -10.0, "{on}");
        assert!(off > -1.0, "{off}");
    }

    /// drive: 小さい音はほぼそのまま (遅れは 4 倍の往復の分を手前で読んで揃える)、大きい音は 3 倍音が乗り、
    /// 帰還 0.95 で大きく入れても大きくならない
    #[test]
    fn drive_saturates_loud_only() {
        let h3 = |x: &[f32], f0: f32| {
            let g = |hz: f32| {
                let (c, s) = x.iter().enumerate().fold((0.0, 0.0), |(c, s), (i, v)| {
                    let p = TAU * hz * i as f32 / SR;
                    (c + v * p.cos(), s + v * p.sin())
                });
                (c * c + s * s).sqrt()
            };
            db(g(3.0 * f0) / g(f0))
        };
        let echo = |amp: f32, drive: f32| {
            let x = sine(200.0, amp, (1.5 * SR) as usize);
            let (l, _) = run(
                &[
                    ("drive", drive),
                    ("dry", 0.0),
                    ("mix", 1.0),
                    ("feedback", 0.0),
                    ("time", 0.5),
                ],
                &x,
                &x,
            );
            l[(0.5 * SR) as usize..(1.5 * SR) as usize].to_vec()
        };
        let (q0, q4) = (echo(0.01, 0.0), echo(0.01, 4.0));
        let diff = q0
            .iter()
            .zip(&q4)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        let (a, b) = (h3(&echo(0.8, 4.0), 200.0), h3(&echo(0.01, 4.0), 200.0));
        println!("小さい音の差の最大 {diff:.2e}、3 倍音: 振幅 0.8 で {a:.1} dB、0.01 で {b:.1} dB");
        assert!(diff < 0.01 * 0.01, "{diff}");
        assert!(a > -30.0 && b < -60.0);
        let x = noise((6.0 * SR) as usize, 3)
            .iter()
            .map(|v| v * 4.0)
            .collect::<Vec<_>>();
        let (l, r) = run(
            &[
                ("drive", 2.0),
                ("feedback", 0.95),
                ("dry", 0.0),
                ("mix", 1.0),
            ],
            &x,
            &x,
        );
        let m = l.iter().chain(&r).fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(m.is_finite() && m < 2.0, "{m}");
    }

    /// 新しい項目を全部使っても、ブロックの長さで出力が 1 ビットも変わらない
    #[test]
    fn block_size_independent() {
        let (xl, xr) = (noise(30_000, 2), noise(30_000, 4));
        let set = [
            ("time", 0.3),
            ("wow", 1.5),
            ("flutter", 0.2),
            ("drive", 3.0),
            ("duck", 0.5),
            ("offset", 0.1),
            ("lowcut", 200.0),
        ];
        for pp in [true, false] {
            let o: Vec<_> = [1, 7, 32]
                .map(|b| run_block(&set, &[("pingpong", pp)], &xl, &xr, b))
                .into();
            assert!(o.iter().all(|x| *x == o[0]));
        }
    }
}
