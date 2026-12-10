//! 音源: 減算式シンセ (polyBLEP オシレータ / ユニゾン / ADSR / SVF / LFO / グライド / アルペジオ) と合成ドラム。

use crate::render::Ctx;
use crate::score::midi_to_hz;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

// ---------------------------------------------------------------------------
// プロパティ (譜面に書くもの)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Wave {
    Sine,
    Saw,
    Square,
    Pulse,
    Triangle,
    Noise,
    /// ファミコン風 15bit LFSR ノイズ (音高でクロックが変わる)
    Lfsr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilterMode {
    #[default]
    Off,
    Lp,
    Hp,
    Bp,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SynthParams {
    pub osc: Wave,
    /// pulse のデューティ比 (0.05〜0.95)
    pub duty: f32,
    /// ユニゾン数 (1〜16)。saw + unison 7 程度で supersaw
    pub unison: u32,
    /// ユニゾンのデチューン幅 (半音、両端の差の半分)
    pub detune: f32,
    /// ユニゾンのステレオ広がり (0〜1)
    pub spread: f32,
    /// 1 オクターブ下のサイン波サブオシレータの音量
    pub sub: f32,
    /// 同時発音数。1 でモノフォニック (レガート / グライド有効)
    pub voices: u32,
    /// ポルタメント時間 (秒、モノ時のレガートで有効)
    pub glide: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub filter: FilterParams,
    /// アルペジオ (半音オフセットの列、例 [0, 4, 7])。空なら無効
    pub arp: Vec<i32>,
    /// アルペジオの速さ (Hz)
    pub arp_rate: f32,
}

impl Default for SynthParams {
    fn default() -> Self {
        SynthParams {
            osc: Wave::Saw,
            duty: 0.5,
            unison: 1,
            detune: 0.15,
            spread: 0.8,
            sub: 0.0,
            voices: 8,
            glide: 0.0,
            attack: 0.005,
            decay: 0.2,
            sustain: 0.7,
            release: 0.15,
            filter: FilterParams::default(),
            arp: vec![],
            arp_rate: 30.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FilterParams {
    pub mode: FilterMode,
    /// カットオフ (Hz)
    pub cutoff: f32,
    /// レゾナンス (0〜1)
    pub reso: f32,
    /// フィルタエンベロープの深さ (オクターブ)
    pub env: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    /// LFO の深さ (オクターブ)
    pub lfo_depth: f32,
    /// LFO の周期 (拍、テンポ同期)
    pub lfo_period: f32,
}

impl Default for FilterParams {
    fn default() -> Self {
        FilterParams {
            mode: FilterMode::Off,
            cutoff: 8000.0,
            reso: 0.2,
            env: 0.0,
            attack: 0.002,
            decay: 0.3,
            sustain: 0.0,
            release: 0.2,
            lfo_depth: 0.0,
            lfo_period: 1.0,
        }
    }
}

serialize_non_default!(SynthParams {
    osc;
    duty,
    unison,
    detune,
    spread,
    sub,
    voices,
    glide,
    attack,
    decay,
    sustain,
    release,
    filter,
    arp,
    arp_rate
});
serialize_non_default!(FilterParams {
    mode;
    cutoff,
    reso,
    env,
    attack,
    decay,
    sustain,
    release,
    lfo_depth,
    lfo_period
});
serialize_non_default!(DrumParams {
    kind;
    tune,
    decay,
    tone,
    noise
});

params!(SynthParams {
    duty,
    detune,
    spread,
    sub,
    glide,
    attack,
    decay,
    sustain,
    release,
    arp_rate
});
params!(FilterParams {
    cutoff,
    reso,
    env,
    attack,
    decay,
    sustain,
    release,
    lfo_depth,
    lfo_period
});

impl SynthParams {
    /// "filter.cutoff" のようなネストした名前も受け付ける
    pub fn set_param(&mut self, name: &str, v: f32) -> bool {
        match name.strip_prefix("filter.") {
            Some(n) => self.filter.set(n, v),
            None => self.set(name, v),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumKind {
    #[default]
    Kick,
    Snare,
    Clap,
    Hat,
    OpenHat,
    Tom,
    Crash,
    Ride,
    /// ノイズスイープ (上昇)。長さはノートの音長
    Riser,
    /// ノイズスイープ (下降)
    Fall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoiseKind {
    #[default]
    White,
    /// チップチューン風 LFSR ノイズ
    Lfsr,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DrumParams {
    pub kind: DrumKind,
    /// 音程 (半音)
    pub tune: f32,
    /// 減衰の長さ (倍率)
    pub decay: f32,
    /// 明るさ / ノイズ成分 (0〜1)
    pub tone: f32,
    pub noise: NoiseKind,
}

impl Default for DrumParams {
    fn default() -> Self {
        DrumParams {
            kind: DrumKind::Kick,
            tune: 0.0,
            decay: 1.0,
            tone: 0.5,
            noise: NoiseKind::White,
        }
    }
}

params!(DrumParams { tune, decay, tone });

// ---------------------------------------------------------------------------
// 部品
// ---------------------------------------------------------------------------

/// 状態変数フィルタ (Simper の TPT SVF)
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Svf {
    ic1: f32,
    ic2: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
}

impl Svf {
    pub fn set(&mut self, cutoff: f32, reso: f32, sr: f32) {
        let g = (PI * cutoff.clamp(10.0, sr * 0.45) / sr).tan();
        self.k = 2.0 - 1.9 * reso.clamp(0.0, 1.0);
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    #[inline]
    pub fn process(&mut self, x: f32, mode: FilterMode) -> f32 {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        match mode {
            FilterMode::Off => x,
            FilterMode::Lp => v2,
            FilterMode::Bp => v1,
            FilterMode::Hp => x - self.k * v1 - v2,
        }
    }
}

/// xorshift32 (決定的なノイズ源)
#[inline]
pub(crate) fn rand(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    (*s as f32 / u32::MAX as f32) * 2.0 - 1.0
}

#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[inline]
fn osc(w: Wave, t: f32, dt: f32, duty: f32) -> f32 {
    match w {
        Wave::Sine => (t * TAU).sin(),
        Wave::Saw => 2.0 * t - 1.0 - blep(t, dt),
        Wave::Square | Wave::Pulse => {
            let d = if w == Wave::Square { 0.5 } else { duty };
            let mut t2 = t - d;
            if t2 < 0.0 {
                t2 += 1.0;
            }
            let naive = if t < d { 1.0 } else { -1.0 };
            naive + blep(t, dt) - blep(t2, dt) - (2.0 * d - 1.0)
        }
        // 三角波は倍音が速く減衰するので素朴な実装で十分
        Wave::Triangle => 4.0 * (t - 0.5).abs() - 1.0,
        Wave::Noise | Wave::Lfsr => 0.0,
    }
}

/// LFSR を 1 ステップ進めて ±1 を返す
#[inline]
fn lfsr_step(s: &mut u32) -> f32 {
    let bit = (*s ^ (*s >> 1)) & 1;
    *s = (*s >> 1) | (bit << 14);
    if *s & 1 == 0 { 1.0 } else { -1.0 }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Stage {
    #[default]
    Idle,
    Attack,
    Decay,
    Release,
}

#[derive(Debug, Clone, Copy, Default)]
struct Env {
    stage: Stage,
    level: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct EnvC {
    att: f32,
    dec: f32,
    sus: f32,
    rel: f32,
}

impl EnvC {
    /// decay / release は時定数の 4 倍 (≒ -35 dB) がその秒数になる指数カーブ
    fn new(a: f32, d: f32, s: f32, r: f32, sr: f32) -> EnvC {
        EnvC {
            att: 1.0 / (a.max(0.0005) * sr),
            dec: 1.0 - (-4.0 / (d.max(0.001) * sr)).exp(),
            sus: s.clamp(0.0, 1.0),
            rel: 1.0 - (-4.0 / (r.max(0.001) * sr)).exp(),
        }
    }
}

impl Env {
    fn trigger(&mut self) {
        self.stage = Stage::Attack; // 現在のレベルから立ち上げる (クリック防止)
    }
    fn release(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }
    #[inline]
    fn next(&mut self, c: &EnvC) -> f32 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += c.att;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => self.level += (c.sus - self.level) * c.dec,
            Stage::Release => {
                self.level -= self.level * c.rel;
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}

// ---------------------------------------------------------------------------
// 実行時の音源
// ---------------------------------------------------------------------------

const MAX_UNI: usize = 16;

/// レンダラがトラックごとに持つ音源
pub(crate) enum Inst {
    Synth(Box<Synth>),
    Drum(Box<Drum>),
}

impl Inst {
    pub fn new(spec: &crate::score::Instrument, seed: u32, sr: f32) -> Inst {
        let seed = seed | 1;
        match spec {
            crate::score::Instrument::Synth(p) => {
                let n = if p.voices == 0 { 1 } else { p.voices.min(32) } as usize;
                Inst::Synth(Box::new(Synth {
                    p: p.clone(),
                    voices: vec![Voice::default(); n],
                    amp_c: EnvC::default(),
                    filt_c: EnvC::default(),
                    lfo: 0.0,
                    ratios: [1.0; MAX_UNI],
                    sr,
                    clock: 0,
                    rng: seed,
                }))
            }
            crate::score::Instrument::Drum(p) => Inst::Drum(Box::new(Drum {
                p: p.clone(),
                voices: vec![DrumVoice::default(); 4],
                sr,
                clock: 0,
                rng: seed,
            })),
        }
    }

    pub fn set(&mut self, name: &str, v: f32) -> bool {
        match self {
            Inst::Synth(s) => s.p.set_param(name, v),
            Inst::Drum(d) => d.p.set(name, v),
        }
    }

    /// midi が None なら音高なしの打撃 (`x`)。len はノートの長さ (サンプル)
    pub fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool, len: u32) {
        match self {
            Inst::Synth(s) => s.note_on(id, midi.unwrap_or(60.0), vel, legato),
            Inst::Drum(d) => d.note_on(midi, vel, len),
        }
    }

    pub fn note_off(&mut self, id: u32) {
        if let Inst::Synth(s) = self {
            for v in s.voices.iter_mut().filter(|v| v.id == id) {
                v.held = false;
                v.amp.release();
                v.fenv.release();
            }
        }
    }

    pub fn control(&mut self, ctx: &Ctx) {
        match self {
            Inst::Synth(s) => s.control(ctx),
            Inst::Drum(d) => d.control(),
        }
    }

    #[inline]
    pub fn next(&mut self) -> (f32, f32) {
        match self {
            Inst::Synth(s) => s.next(),
            Inst::Drum(d) => d.next(),
        }
    }
}

pub(crate) struct Synth {
    p: SynthParams,
    voices: Vec<Voice>,
    amp_c: EnvC,
    filt_c: EnvC,
    lfo: f32,
    ratios: [f32; MAX_UNI],
    sr: f32,
    clock: u64,
    rng: u32,
}

#[derive(Debug, Clone, Default)]
struct Voice {
    id: u32,
    age: u64,
    held: bool,
    midi: f32,
    target: f32,
    vel: f32,
    t: u32,
    ph: [f32; MAX_UNI],
    inc: [f32; MAX_UNI],
    gl: [f32; MAX_UNI],
    gr: [f32; MAX_UNI],
    sub_ph: f32,
    sub_inc: f32,
    amp: Env,
    fenv: Env,
    fl: Svf,
    fr: Svf,
    noise: u32,
    lfsr: u32,
    lfsr_acc: f32,
    lfsr_out: f32,
}

impl Synth {
    fn unison(&self) -> usize {
        (self.p.unison as usize).clamp(1, MAX_UNI)
    }

    fn note_on(&mut self, id: u32, midi: f32, vel: f32, legato: bool) {
        self.clock += 1;
        let mono = self.voices.len() == 1;
        let vi = if mono {
            0
        } else {
            // 空きボイス、無ければ最も古いボイスを奪う
            self.voices
                .iter()
                .position(|v| v.amp.stage == Stage::Idle)
                .unwrap_or_else(|| {
                    (0..self.voices.len())
                        .min_by_key(|&i| self.voices[i].age)
                        .unwrap()
                })
        };
        let n = self.unison();
        let spread = self.p.spread;
        let seed = self
            .rng
            .wrapping_add((self.clock as u32).wrapping_mul(0x9E37_79B9))
            | 1;
        let v = &mut self.voices[vi];
        let was_held = v.held && v.amp.stage != Stage::Idle;
        v.id = id;
        v.held = true;
        v.target = midi;
        if mono && legato && was_held {
            return; // レガート: エンベロープを再トリガーせずピッチだけ移る
        }
        v.age = self.clock;
        v.vel = vel;
        v.t = 0;
        if !(mono && was_held && self.p.glide > 0.0) {
            v.midi = midi;
        }
        if v.amp.stage == Stage::Idle {
            v.noise = seed;
            v.lfsr = 1;
            v.fl = Svf::default();
            v.fr = Svf::default();
            v.sub_ph = 0.0;
            for i in 0..n {
                v.ph[i] = if n > 1 {
                    rand(&mut v.noise) * 0.5 + 0.5
                } else {
                    0.0
                };
            }
        }
        let norm = 1.0 / (n as f32).sqrt();
        for i in 0..n {
            let pan = if n > 1 {
                spread * (2.0 * i as f32 / (n - 1) as f32 - 1.0)
            } else {
                0.0
            };
            v.gl[i] = (1.0 - pan).min(1.0) * norm;
            v.gr[i] = (1.0 + pan).min(1.0) * norm;
        }
        v.amp.trigger();
        v.fenv.trigger();
        v.fenv.level = 0.0; // フィルタエンベロープは毎回 0 から (プラック感を出す)
    }

    fn control(&mut self, ctx: &Ctx) {
        let p = &self.p;
        let sr = self.sr;
        self.amp_c = EnvC::new(p.attack, p.decay, p.sustain, p.release, sr);
        let f = &p.filter;
        self.filt_c = EnvC::new(f.attack, f.decay, f.sustain, f.release, sr);
        self.lfo = if f.lfo_depth != 0.0 {
            (TAU * (ctx.beat / f.lfo_period.max(0.01) as f64).fract() as f32).sin()
        } else {
            0.0
        };
        let n = self.unison();
        for (i, r) in self.ratios.iter_mut().enumerate().take(n) {
            let off = if n > 1 {
                p.detune * (2.0 * i as f32 / (n - 1) as f32 - 1.0)
            } else {
                0.0
            };
            *r = (off / 12.0).exp2();
        }
        let glide_c = if p.glide > 0.0 {
            1.0 - (-(crate::render::CTRL as f32) / (p.glide * sr)).exp()
        } else {
            1.0
        };
        for v in self
            .voices
            .iter_mut()
            .filter(|v| v.amp.stage != Stage::Idle)
        {
            v.midi += (v.target - v.midi) * glide_c;
            let arp = if p.arp.is_empty() {
                0
            } else {
                p.arp[(v.t as f32 / sr * p.arp_rate) as usize % p.arp.len()]
            };
            let hz = midi_to_hz(v.midi + arp as f32);
            for i in 0..n {
                v.inc[i] = (hz * self.ratios[i] / sr).min(0.45);
            }
            v.sub_inc = hz * 0.5 / sr;
            if f.mode != FilterMode::Off {
                let fc = f.cutoff * (f.env * v.fenv.level + f.lfo_depth * self.lfo).exp2();
                v.fl.set(fc, f.reso, sr);
                v.fr.set(fc, f.reso, sr);
            }
        }
    }

    #[inline]
    fn next(&mut self) -> (f32, f32) {
        let p = &self.p;
        let n = self.unison();
        let (mut ol, mut or) = (0.0, 0.0);
        for v in self.voices.iter_mut() {
            if v.amp.stage == Stage::Idle {
                continue;
            }
            let (mut l, mut r) = (0.0, 0.0);
            match p.osc {
                Wave::Noise => {
                    l = rand(&mut v.noise);
                    r = l;
                }
                Wave::Lfsr => {
                    // 音高 ×8 の周波数でクロック
                    v.lfsr_acc += v.inc[0] * 8.0;
                    while v.lfsr_acc >= 1.0 {
                        v.lfsr_acc -= 1.0;
                        v.lfsr_out = lfsr_step(&mut v.lfsr);
                    }
                    l = v.lfsr_out;
                    r = l;
                }
                w => {
                    for i in 0..n {
                        let s = osc(w, v.ph[i], v.inc[i], p.duty);
                        v.ph[i] += v.inc[i];
                        if v.ph[i] >= 1.0 {
                            v.ph[i] -= 1.0;
                        }
                        l += s * v.gl[i];
                        r += s * v.gr[i];
                    }
                }
            }
            if p.sub > 0.0 {
                let s = (v.sub_ph * TAU).sin() * p.sub;
                v.sub_ph = (v.sub_ph + v.sub_inc).fract();
                l += s;
                r += s;
            }
            let fm = p.filter.mode;
            if fm != FilterMode::Off {
                l = v.fl.process(l, fm);
                r = v.fr.process(r, fm);
            }
            v.fenv.next(&self.filt_c);
            let a = v.amp.next(&self.amp_c) * v.vel;
            v.t += 1;
            ol += l * a;
            or += r * a;
        }
        (ol, or)
    }
}

// ---------------------------------------------------------------------------
// 合成ドラム
// ---------------------------------------------------------------------------

pub(crate) struct Drum {
    p: DrumParams,
    voices: Vec<DrumVoice>,
    sr: f32,
    clock: u64,
    rng: u32,
}

/// 808 系メタリック音の矩形波周波数 (Hz)
const METAL: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

#[derive(Debug, Clone, Default)]
struct DrumVoice {
    active: bool,
    age: u64,
    t: u32,
    len: u32,
    vel: f32,
    tm: f32,
    ph: f32,
    f_end: f32,
    fd: f32,
    pcoef: f32,
    amp: f32,
    acoef: f32,
    namp: f32,
    ncoef: f32,
    mph: [f32; 6],
    noise: u32,
    lfsr: u32,
    lacc: f32,
    lout: f32,
    svf: Svf,
}

impl Drum {
    fn note_on(&mut self, midi: Option<f32>, vel: f32, len: u32) {
        self.clock += 1;
        let vi = self
            .voices
            .iter()
            .position(|v| !v.active)
            .unwrap_or_else(|| {
                (0..self.voices.len())
                    .min_by_key(|&i| self.voices[i].age)
                    .unwrap()
            });
        let p = &self.p;
        let sr = self.sr;
        let tm = ((p.tune + midi.map_or(0.0, |m| m - 60.0)) / 12.0).exp2();
        let dm = p.decay.max(0.05);
        let tau = |s: f32| (-1.0 / (s * sr)).exp();
        let mut v = DrumVoice {
            active: true,
            age: self.clock,
            len: len.max(1),
            vel,
            tm,
            amp: 1.0,
            noise: self
                .rng
                .wrapping_add((self.clock as u32).wrapping_mul(0x9E37_79B9))
                | 1,
            lfsr: 1,
            ..Default::default()
        };
        match p.kind {
            DrumKind::Kick => {
                v.f_end = 48.0 * tm;
                v.fd = v.f_end * 4.0;
                v.pcoef = tau(0.03);
                v.acoef = tau(0.15 * dm);
                v.namp = 0.6 * p.tone;
                v.ncoef = tau(0.002);
            }
            DrumKind::Tom => {
                v.f_end = 110.0 * tm;
                v.fd = v.f_end * 0.8;
                v.pcoef = tau(0.06);
                v.acoef = tau(0.15 * dm);
                v.namp = 0.2 * p.tone;
                v.ncoef = tau(0.005);
            }
            DrumKind::Snare => {
                v.f_end = 185.0 * tm;
                v.fd = 120.0 * tm;
                v.pcoef = tau(0.01);
                v.acoef = tau(0.05 * dm);
                v.namp = 0.4 + 0.6 * p.tone;
                v.ncoef = tau(0.08 * dm);
                v.svf.set(1500.0 * tm, 0.1, sr);
            }
            DrumKind::Clap => v.svf.set(1100.0 * tm, 0.35, sr),
            DrumKind::Hat | DrumKind::OpenHat | DrumKind::Crash | DrumKind::Ride => {
                let (fc, t) = match p.kind {
                    DrumKind::Hat => (7000.0, 0.03),
                    DrumKind::OpenHat => (7000.0, 0.22),
                    DrumKind::Crash => (4500.0, 0.9),
                    _ => (5500.0, 0.6),
                };
                v.svf.set(fc * tm * (0.6 + 0.8 * p.tone), 0.2, sr);
                v.acoef = tau(t * dm);
            }
            DrumKind::Riser | DrumKind::Fall => {}
        }
        self.voices[vi] = v;
    }

    fn control(&mut self) {
        let sr = self.sr;
        let k = self.p.kind;
        if !matches!(k, DrumKind::Riser | DrumKind::Fall) {
            return;
        }
        for v in self.voices.iter_mut().filter(|v| v.active) {
            let x = v.t as f32 / v.len as f32;
            let x = if k == DrumKind::Riser { x } else { 1.0 - x };
            v.svf.set(400.0 * v.tm * 20f32.powf(x), 0.5, sr);
        }
    }

    #[inline]
    fn next(&mut self) -> (f32, f32) {
        let p = &self.p;
        let sr = self.sr;
        let mut out = 0.0;
        for v in self.voices.iter_mut().filter(|v| v.active) {
            let noise = match p.noise {
                NoiseKind::White => rand(&mut v.noise),
                NoiseKind::Lfsr => {
                    v.lacc += 16000.0 * v.tm / sr;
                    while v.lacc >= 1.0 {
                        v.lacc -= 1.0;
                        v.lout = lfsr_step(&mut v.lfsr);
                    }
                    v.lout
                }
            };
            let t = v.t as f32 / sr;
            let s = match p.kind {
                DrumKind::Kick | DrumKind::Tom | DrumKind::Snare => {
                    let body = (v.ph * TAU).sin() * v.amp;
                    v.ph = (v.ph + (v.f_end + v.fd) / sr).fract();
                    v.fd *= v.pcoef;
                    let n = noise * v.namp;
                    v.namp *= v.ncoef;
                    if p.kind == DrumKind::Snare {
                        let n = v.svf.process(n, FilterMode::Hp);
                        if v.amp < 1e-4 && v.namp < 1e-4 {
                            v.active = false;
                        }
                        body * 0.6 + n
                    } else {
                        (body * 1.4).tanh() + n
                    }
                }
                DrumKind::Clap => {
                    // 10ms 間隔の 3 連バースト + 残響
                    let e = if t < 0.03 {
                        (-(t % 0.01) / 0.003).exp()
                    } else {
                        (-(t - 0.03) / (0.1 * p.decay.max(0.05))).exp() * 0.7
                    };
                    if t > 0.03 && e < 1e-4 {
                        v.active = false;
                    }
                    v.svf.process(noise, FilterMode::Bp) * e * 3.0
                }
                DrumKind::Hat | DrumKind::OpenHat | DrumKind::Crash | DrumKind::Ride => {
                    let mut m = 0.0;
                    for (ph, f) in v.mph.iter_mut().zip(METAL) {
                        *ph = (*ph + f * v.tm / sr).fract();
                        m += if *ph < 0.5 { 1.0 } else { -1.0 };
                    }
                    let mix = if p.kind == DrumKind::Ride { 0.8 } else { 0.4 };
                    let x = m / 6.0 * mix + noise * (1.0 - mix);
                    let mode = if p.kind == DrumKind::Ride {
                        FilterMode::Bp
                    } else {
                        FilterMode::Hp
                    };
                    v.svf.process(x, mode) * v.amp * 1.5
                }
                DrumKind::Riser | DrumKind::Fall => {
                    let x = v.t as f32 / v.len as f32;
                    let a = if p.kind == DrumKind::Riser {
                        x * x
                    } else {
                        (1.0 - x) * (1.0 - x)
                    };
                    if v.t + 1 >= v.len {
                        v.active = false;
                    }
                    v.svf.process(noise, FilterMode::Bp) * a * 1.5
                }
            };
            v.amp *= v.acoef;
            if v.amp < 1e-4
                && !matches!(
                    p.kind,
                    DrumKind::Snare | DrumKind::Clap | DrumKind::Riser | DrumKind::Fall
                )
            {
                v.active = false;
            }
            v.t += 1;
            out += s * v.vel;
        }
        (out, out)
    }
}
