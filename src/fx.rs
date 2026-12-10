//! エフェクト。トラック / マスターの `fx:` に並べた順に直列で掛かる。

use crate::render::Ctx;
use crate::synth::{FilterMode, Svf};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

/// 譜面に書くエフェクト定義 (`type:` で種類を選ぶ)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum FxSpec {
    Filter(FilterFx),
    Eq(Eq),
    Drive(Drive),
    Crush(Crush),
    Chorus(Chorus),
    Delay(Delay),
    Reverb(Reverb),
    Autopan(Autopan),
    Width(Width),
    Duck(Duck),
}

impl FxSpec {
    /// `type:` に書く名前
    pub fn name(&self) -> &'static str {
        match self {
            FxSpec::Filter(_) => "filter",
            FxSpec::Eq(_) => "eq",
            FxSpec::Drive(_) => "drive",
            FxSpec::Crush(_) => "crush",
            FxSpec::Chorus(_) => "chorus",
            FxSpec::Delay(_) => "delay",
            FxSpec::Reverb(_) => "reverb",
            FxSpec::Autopan(_) => "autopan",
            FxSpec::Width(_) => "width",
            FxSpec::Duck(_) => "duck",
        }
    }

    pub fn set(&mut self, name: &str, v: f32) -> bool {
        match self {
            FxSpec::Filter(p) => p.set(name, v),
            FxSpec::Eq(p) => p.set(name, v),
            FxSpec::Drive(p) => p.set(name, v),
            FxSpec::Crush(p) => p.set(name, v),
            FxSpec::Chorus(p) => p.set(name, v),
            FxSpec::Delay(p) => p.set(name, v),
            FxSpec::Reverb(p) => p.set(name, v),
            FxSpec::Autopan(p) => p.set(name, v),
            FxSpec::Width(p) => p.set(name, v),
            FxSpec::Duck(p) => p.set(name, v),
        }
    }
}

macro_rules! fx_params {
    ($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $f:ident : $ty:ty = $d:expr),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct $name { $($(#[$fm])* pub $f: $ty),* }
        serialize_non_default!($name { ; $($f),* });
        impl Default for $name {
            fn default() -> Self { $name { $($f: $d),* } }
        }
    };
}

fx_params!(
    /// 状態変数フィルタ (DJ 風スイープ用)
    FilterFx {
        mode: FilterMode = FilterMode::Lp,
        cutoff: f32 = 20000.0,
        reso: f32 = 0.1
    }
);
fx_params!(
    /// 3 バンド EQ (dB)。low/high はシェルフ、mid はピーキング
    Eq {
        low: f32 = 0.0,
        mid: f32 = 0.0,
        high: f32 = 0.0,
        low_freq: f32 = 150.0,
        mid_freq: f32 = 1000.0,
        high_freq: f32 = 6000.0,
        mid_q: f32 = 0.8
    }
);
fx_params!(
    /// tanh サチュレーション。amount は入力ゲイン倍率
    Drive {
        amount: f32 = 2.0,
        mix: f32 = 1.0
    }
);
fx_params!(
    /// ビットクラッシュ。downsample はサンプルホールドの間隔 (サンプル)
    Crush {
        bits: f32 = 8.0,
        downsample: f32 = 1.0,
        mix: f32 = 1.0
    }
);
fx_params!(
    /// コーラス。rate は Hz、depth / delay は ms
    Chorus {
        rate: f32 = 0.8,
        depth: f32 = 3.0,
        delay: f32 = 12.0,
        mix: f32 = 0.5
    }
);
fx_params!(
    /// テンポ同期ディレイ。time は拍 (0.75 = 付点 8 分)
    Delay {
        time: f32 = 0.75,
        feedback: f32 = 0.4,
        mix: f32 = 0.3,
        pingpong: bool = true,
        damp: f32 = 0.3
    }
);
fx_params!(
    /// リバーブ (Freeverb 系)。size / damp / width は 0〜1
    Reverb {
        size: f32 = 0.7,
        damp: f32 = 0.4,
        mix: f32 = 0.25,
        width: f32 = 1.0
    }
);
fx_params!(
    /// オートパン。period は周期 (拍)
    Autopan {
        period: f32 = 2.0,
        depth: f32 = 0.5
    }
);
fx_params!(
    /// ステレオ幅 (0 = モノ, 1 = そのまま, 2 = 広げる)
    Width { amount: f32 = 1.0 }
);
fx_params!(
    /// サイドチェインダッキング。source トラックのノート頭で音量を下げ、release 拍かけて戻す
    Duck {
        source: String = "kick".into(),
        depth: f32 = 0.6,
        release: f32 = 0.5
    }
);

params!(FilterFx { cutoff, reso });
params!(Eq {
    low,
    mid,
    high,
    low_freq,
    mid_freq,
    high_freq,
    mid_q
});
params!(Drive { amount, mix });
params!(Crush {
    bits,
    downsample,
    mix
});
params!(Chorus {
    rate,
    depth,
    delay,
    mix
});
params!(Delay {
    time,
    feedback,
    mix,
    damp
});
params!(Reverb {
    size,
    damp,
    mix,
    width
});
params!(Autopan { period, depth });
params!(Width { amount });
params!(Duck { depth, release });

// ---------------------------------------------------------------------------
// 実行時
// ---------------------------------------------------------------------------

/// 実行時のエフェクト (パラメータ + 状態)
pub(crate) struct Fx {
    pub spec: FxSpec,
    st: State,
}

enum State {
    Filter([Svf; 2]),
    Eq([[Biquad; 3]; 2]),
    None,
    Crush {
        hold: [f32; 2],
        n: f32,
    },
    Chorus {
        buf: [Vec<f32>; 2],
        w: usize,
        ph: f32,
    },
    Delay {
        buf: [Vec<f32>; 2],
        w: usize,
        lp: [f32; 2],
    },
    Reverb(Box<Freeverb>),
    Autopan {
        gl: f32,
        gr: f32,
    },
    Duck {
        triggers: Vec<u64>,
        i: usize,
        gain: f32,
        rel: f32,
    },
}

impl Fx {
    /// duck_triggers は Duck の source トラックのノート開始位置 (サンプル、昇順)
    pub fn new(spec: &FxSpec, sr: f32, duck_triggers: Vec<u64>) -> Fx {
        let st = match spec {
            FxSpec::Filter(_) => State::Filter([Svf::default(); 2]),
            FxSpec::Eq(_) => State::Eq([[Biquad::default(); 3]; 2]),
            FxSpec::Crush(_) => State::Crush {
                hold: [0.0; 2],
                n: 0.0,
            },
            FxSpec::Chorus(_) => State::Chorus {
                buf: [
                    vec![0.0; (sr * 0.06) as usize],
                    vec![0.0; (sr * 0.06) as usize],
                ],
                w: 0,
                ph: 0.0,
            },
            // ディレイは最大 4 秒
            FxSpec::Delay(_) => State::Delay {
                buf: [
                    vec![0.0; (sr * 4.0) as usize],
                    vec![0.0; (sr * 4.0) as usize],
                ],
                w: 0,
                lp: [0.0; 2],
            },
            FxSpec::Reverb(_) => State::Reverb(Box::new(Freeverb::new(sr))),
            FxSpec::Autopan(_) => State::Autopan { gl: 1.0, gr: 1.0 },
            FxSpec::Duck(_) => State::Duck {
                triggers: duck_triggers,
                i: 0,
                gain: 1.0,
                rel: 1.0,
            },
            FxSpec::Drive(_) | FxSpec::Width(_) => State::None,
        };
        Fx {
            spec: spec.clone(),
            st,
        }
    }

    /// 制御レートでの係数更新
    pub fn control(&mut self, ctx: &Ctx) {
        let sr = ctx.sr;
        match (&self.spec, &mut self.st) {
            (FxSpec::Filter(p), State::Filter(f)) => {
                f.iter_mut().for_each(|f| f.set(p.cutoff, p.reso, sr))
            }
            (FxSpec::Eq(p), State::Eq(bq)) => {
                for ch in bq.iter_mut() {
                    ch[0] = Biquad::shelf(p.low_freq, p.low, sr, false).keep_state(&ch[0]);
                    ch[1] = Biquad::peak(p.mid_freq, p.mid, p.mid_q, sr).keep_state(&ch[1]);
                    ch[2] = Biquad::shelf(p.high_freq, p.high, sr, true).keep_state(&ch[2]);
                }
            }
            (FxSpec::Reverb(p), State::Reverb(r)) => {
                r.feedback = 0.7 + 0.28 * p.size.clamp(0.0, 1.0);
                r.damp = p.damp.clamp(0.0, 1.0) * 0.4;
            }
            (FxSpec::Autopan(p), State::Autopan { gl, gr }) => {
                let pan =
                    p.depth * (TAU * (ctx.beat / p.period.max(0.01) as f64).fract() as f32).sin();
                *gl = (1.0 - pan).min(1.0);
                *gr = (1.0 + pan).min(1.0);
            }
            (FxSpec::Duck(p), State::Duck { rel, .. }) => *rel = p.release.max(0.01) * ctx.spb,
            _ => {}
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], ctx: &Ctx) {
        let sr = ctx.sr;
        match (&self.spec, &mut self.st) {
            (FxSpec::Filter(p), State::Filter(f)) => {
                for i in 0..l.len() {
                    l[i] = f[0].process(l[i], p.mode);
                    r[i] = f[1].process(r[i], p.mode);
                }
            }
            (FxSpec::Eq(_), State::Eq(bq)) => {
                for i in 0..l.len() {
                    for b in bq[0].iter_mut() {
                        l[i] = b.process(l[i]);
                    }
                    for b in bq[1].iter_mut() {
                        r[i] = b.process(r[i]);
                    }
                }
            }
            (FxSpec::Drive(p), _) => {
                let norm = 1.0 / p.amount.max(1.0).tanh();
                for x in l.iter_mut().chain(r.iter_mut()) {
                    *x += ((*x * p.amount).tanh() * norm - *x) * p.mix;
                }
            }
            (FxSpec::Crush(p), State::Crush { hold, n }) => {
                let q = 2f32.powf(p.bits.clamp(1.0, 24.0) - 1.0);
                for i in 0..l.len() {
                    *n += 1.0;
                    if *n >= p.downsample.max(1.0) {
                        *n -= p.downsample.max(1.0);
                        hold[0] = (l[i] * q).round() / q;
                        hold[1] = (r[i] * q).round() / q;
                    }
                    l[i] += (hold[0] - l[i]) * p.mix;
                    r[i] += (hold[1] - r[i]) * p.mix;
                }
            }
            (FxSpec::Chorus(p), State::Chorus { buf, w, ph }) => {
                let len = buf[0].len();
                for i in 0..l.len() {
                    buf[0][*w] = l[i];
                    buf[1][*w] = r[i];
                    // 左右で LFO の位相を 90° ずらす
                    for (ch, x) in [&mut l[i], &mut r[i]].into_iter().enumerate() {
                        let lfo = (TAU * (*ph + ch as f32 * 0.25)).sin();
                        let d =
                            ((p.delay + p.depth * lfo) * 0.001 * sr).clamp(1.0, len as f32 - 2.0);
                        let y = read_frac(&buf[ch], *w, d);
                        *x += (y - *x) * p.mix;
                    }
                    *w = (*w + 1) % len;
                    *ph = (*ph + p.rate / sr).fract();
                }
            }
            (FxSpec::Delay(p), State::Delay { buf, w, lp }) => {
                let len = buf[0].len();
                let d = ((p.time * ctx.spb) as usize).clamp(1, len - 1);
                let damp = p.damp.clamp(0.0, 0.99);
                let fb = p.feedback.clamp(0.0, 0.95);
                for i in 0..l.len() {
                    let ri = (*w + len - d) % len;
                    let (yl, yr) = (buf[0][ri], buf[1][ri]);
                    lp[0] += (yl - lp[0]) * (1.0 - damp);
                    lp[1] += (yr - lp[1]) * (1.0 - damp);
                    if p.pingpong {
                        // 入力は左へ、帰還は左右を交差
                        buf[0][*w] = (l[i] + r[i]) * 0.5 + lp[1] * fb;
                        buf[1][*w] = lp[0] * fb;
                    } else {
                        buf[0][*w] = l[i] + lp[0] * fb;
                        buf[1][*w] = r[i] + lp[1] * fb;
                    }
                    l[i] += yl * p.mix;
                    r[i] += yr * p.mix;
                    *w = (*w + 1) % len;
                }
            }
            (FxSpec::Reverb(p), State::Reverb(rv)) => {
                let w = p.width.clamp(0.0, 1.0);
                let (w1, w2) = (0.5 + w * 0.5, 0.5 - w * 0.5);
                for i in 0..l.len() {
                    let (yl, yr) = rv.process(l[i] + r[i]);
                    l[i] += (yl * w1 + yr * w2) * p.mix;
                    r[i] += (yr * w1 + yl * w2) * p.mix;
                }
            }
            (FxSpec::Autopan(_), State::Autopan { gl, gr }) => {
                l.iter_mut().for_each(|x| *x *= *gl);
                r.iter_mut().for_each(|x| *x *= *gr);
            }
            (FxSpec::Width(p), _) => {
                for i in 0..l.len() {
                    let m = (l[i] + r[i]) * 0.5;
                    let s = (l[i] - r[i]) * 0.5 * p.amount;
                    l[i] = m + s;
                    r[i] = m - s;
                }
            }
            (
                FxSpec::Duck(p),
                State::Duck {
                    triggers,
                    i: ti,
                    gain,
                    rel,
                },
            ) => {
                let smooth = 1.0 - (-1.0 / (0.002 * sr)).exp(); // 2ms で追従 (クリック防止)
                for i in 0..l.len() {
                    let pos = ctx.frame + i as u64;
                    while *ti + 1 < triggers.len() && triggers[*ti + 1] <= pos {
                        *ti += 1;
                    }
                    let target = match triggers.get(*ti) {
                        Some(&t) if t <= pos => {
                            let x = ((pos - t) as f32 / *rel).min(1.0);
                            1.0 - p.depth * (1.0 - x) * (1.0 - x)
                        }
                        _ => 1.0,
                    };
                    *gain += (target - *gain) * smooth;
                    l[i] *= *gain;
                    r[i] *= *gain;
                }
            }
            _ => {}
        }
    }
}

#[inline]
fn read_frac(buf: &[f32], w: usize, d: f32) -> f32 {
    let len = buf.len();
    let di = d as usize;
    let fr = d - di as f32;
    let a = buf[(w + len - di) % len];
    let b = buf[(w + len - di - 1) % len];
    a + (b - a) * fr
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

/// Freeverb (コム 8 本 + オールパス 4 本 × 左右)
struct Freeverb {
    combs: [[(Vec<f32>, usize, f32); 8]; 2],
    aps: [[(Vec<f32>, usize); 4]; 2],
    feedback: f32,
    damp: f32,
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
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> (f32, f32) {
        let x = x * 0.015;
        let mut out = [0.0f32; 2];
        for ch in 0..2 {
            let mut acc = 0.0;
            for (buf, i, filt) in self.combs[ch].iter_mut() {
                let y = buf[*i];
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

/// 簡易ピークリミッタ (ルックアヘッド無し、瞬時アタック)。出力は必ず ceiling 以下。
pub(crate) struct Limiter {
    gain: f32,
    rel: f32,
}

impl Limiter {
    pub fn new(sr: f32) -> Limiter {
        Limiter {
            gain: 1.0,
            rel: 1.0 - (-1.0 / (0.15 * sr)).exp(),
        }
    }

    // ponytail: ルックアヘッド無しなのでトランジェントで軽く歪む。気になれば数 ms 先読みを追加
    #[inline]
    pub fn process(&mut self, l: &mut f32, r: &mut f32, ceiling: f32) {
        let peak = l.abs().max(r.abs());
        let target = if peak > ceiling { ceiling / peak } else { 1.0 };
        self.gain += (1.0 - self.gain) * self.rel;
        self.gain = self.gain.min(target);
        *l = (*l * self.gain).clamp(-ceiling, ceiling);
        *r = (*r * self.gain).clamp(-ceiling, ceiling);
    }
}
