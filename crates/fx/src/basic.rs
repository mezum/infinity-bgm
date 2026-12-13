//! 状態の無いもの・単純な状態のもの: drive・crush・autopan・width・ringmod・haas

use ibgm_dsp::{LfoWave, read_frac};
use ibgm_sdk::{Ctx, Effect, EffectKind, Param, ParamDesc, ParamMap};
use std::f32::consts::TAU;

const fn num(name: &'static str, v: f32) -> ParamDesc {
    ParamDesc {
        name,
        default: Param::Num(v),
    }
}

/// tanh サチュレーション。amount は入力ゲイン倍率
pub struct Drive;

struct DriveFx {
    amount: f32,
    mix: f32,
}

impl EffectKind for Drive {
    fn name(&self) -> &str {
        "drive"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("amount", 2.0), num("mix", 1.0)];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(DriveFx {
            amount: p.num("amount")?,
            mix: p.num("mix")?,
        }))
    }
}

impl Effect for DriveFx {
    fn set(&mut self, i: usize, v: f32) {
        *[&mut self.amount, &mut self.mix][i] = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let norm = 1.0 / self.amount.max(1.0).tanh();
        for x in l.iter_mut().chain(r.iter_mut()) {
            *x += ((*x * self.amount).tanh() * norm - *x) * self.mix;
        }
    }
}

/// ビットクラッシュ。downsample はサンプルホールドの間隔 (サンプル)
pub struct Crush;

struct CrushFx {
    bits: f32,
    downsample: f32,
    mix: f32,
    hold: [f32; 2],
    n: f32,
}

impl EffectKind for Crush {
    fn name(&self) -> &str {
        "crush"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("bits", 8.0), num("downsample", 1.0), num("mix", 1.0)];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(CrushFx {
            bits: p.num("bits")?,
            downsample: p.num("downsample")?,
            mix: p.num("mix")?,
            hold: [0.0; 2],
            n: 0.0,
        }))
    }
}

impl Effect for CrushFx {
    fn set(&mut self, i: usize, v: f32) {
        *[&mut self.bits, &mut self.downsample, &mut self.mix][i] = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let q = 2f32.powf(self.bits.clamp(1.0, 24.0) - 1.0);
        let (hold, n) = (&mut self.hold, &mut self.n);
        for i in 0..l.len() {
            *n += 1.0;
            if *n >= self.downsample.max(1.0) {
                *n -= self.downsample.max(1.0);
                hold[0] = (l[i] * q).round() / q;
                hold[1] = (r[i] * q).round() / q;
            }
            l[i] += (hold[0] - l[i]) * self.mix;
            r[i] += (hold[1] - r[i]) * self.mix;
        }
    }
}

/// オートパン。period は周期 (拍)
pub struct Autopan;

struct AutopanFx {
    period: f32,
    depth: f32,
    gl: f32,
    gr: f32,
}

impl EffectKind for Autopan {
    fn name(&self) -> &str {
        "autopan"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("period", 2.0), num("depth", 0.5)];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(AutopanFx {
            period: p.num("period")?,
            depth: p.num("depth")?,
            gl: 1.0,
            gr: 1.0,
        }))
    }
}

impl Effect for AutopanFx {
    fn set(&mut self, i: usize, v: f32) {
        *[&mut self.period, &mut self.depth][i] = v;
    }
    fn control(&mut self, ctx: &Ctx) {
        let pan =
            self.depth * (TAU * (ctx.beat / self.period.max(0.01) as f64).fract() as f32).sin();
        self.gl = (1.0 - pan).min(1.0);
        self.gr = (1.0 + pan).min(1.0);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        l.iter_mut().for_each(|x| *x *= self.gl);
        r.iter_mut().for_each(|x| *x *= self.gr);
    }
}

/// ステレオ幅 (0 = モノ, 1 = そのまま, 2 = 広げる)
pub struct Width;

struct WidthFx {
    amount: f32,
}

impl EffectKind for Width {
    fn name(&self) -> &str {
        "width"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("amount", 1.0)];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(WidthFx {
            amount: p.num("amount")?,
        }))
    }
}

impl Effect for WidthFx {
    fn set(&mut self, _: usize, v: f32) {
        self.amount = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        for i in 0..l.len() {
            let m = (l[i] + r[i]) * 0.5;
            let s = (l[i] - r[i]) * 0.5 * self.amount;
            l[i] = m + s;
            r[i] = m - s;
        }
    }
}

/// リングモジュレーター。入力に freq Hz のキャリアを掛ける
pub struct Ringmod;

struct RingmodFx {
    freq: f32,
    wave: LfoWave,
    mix: f32,
    ph: f32,
}

impl EffectKind for Ringmod {
    fn name(&self) -> &str {
        "ringmod"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("freq", 440.0),
            ParamDesc {
                name: "wave",
                default: Param::Choice("sine", LfoWave::NAMES),
            },
            num("mix", 0.5),
        ];
        P
    }
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(RingmodFx {
            freq: p.num("freq")?,
            wave: wave(p)?,
            mix: p.num("mix")?,
            ph: 0.0,
        }))
    }
}

impl Effect for RingmodFx {
    fn set(&mut self, i: usize, v: f32) {
        match i {
            0 => self.freq = v,
            _ => self.mix = v,
        }
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let inc = (self.freq / ctx.sr).clamp(0.0, 0.5);
        for i in 0..l.len() {
            let c = self.wave.at(self.ph);
            self.ph = (self.ph + inc).fract();
            l[i] += (l[i] * c - l[i]) * self.mix;
            r[i] += (r[i] * c - r[i]) * self.mix;
        }
    }
}

/// パラメータ `wave` (LFO の波形)
fn wave(p: &ParamMap) -> Result<LfoWave, String> {
    let s = p.text("wave")?;
    LfoWave::from_name(s).ok_or_else(|| format!("wave '{s}' はありません"))
}

/// Haas 効果。片チャンネルを time ms 遅らせて広げる (正で右、負で左を遅らせる)
pub struct Haas;

struct HaasFx {
    time: f32,
    mix: f32,
    buf: Vec<f32>,
    w: usize,
}

impl EffectKind for Haas {
    fn name(&self) -> &str {
        "haas"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[num("time", 12.0), num("mix", 1.0)];
        P
    }
    fn create(&self, p: &ParamMap, sr: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(HaasFx {
            time: p.num("time")?,
            mix: p.num("mix")?,
            // 最大 40 ms
            buf: vec![0.0; (sr * 0.04) as usize],
            w: 0,
        }))
    }
}

impl Effect for HaasFx {
    fn set(&mut self, i: usize, v: f32) {
        *[&mut self.time, &mut self.mix][i] = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let len = self.buf.len();
        let d = (self.time.abs() * 0.001 * ctx.sr).min(len as f32 - 2.0);
        if d < 1.0 {
            return;
        }
        let ch = if self.time > 0.0 { r } else { l };
        for x in ch.iter_mut() {
            self.buf[self.w] = *x;
            // 書き込んだ位置から d サンプル前を読む
            let y = read_frac(&self.buf, (self.w + 1) % len, d + 1.0);
            *x += (y - *x) * self.mix;
            self.w = (self.w + 1) % len;
        }
    }
}
