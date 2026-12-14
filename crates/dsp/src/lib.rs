//! 音源とエフェクトが共有する DSP の部品 (docs/plugins.md の段 2b)。パラメータの並びの部品は [`params`]。プラグインも使ってよい。
//! 値の計算の順番は描画の PCM を決めるので、変えると既存の曲の音が変わる (`scripts/baseline.sh` で確かめる)

use ibgm_sdk::{CTRL, Ctx};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

pub mod params;

/// 状態変数フィルタの出力の種類
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilterMode {
    #[default]
    Off,
    Lp,
    Hp,
    Bp,
}

impl FilterMode {
    /// 全種類 (譜面の名前は `NAMES`)
    pub const ALL: [FilterMode; 4] = [
        FilterMode::Off,
        FilterMode::Lp,
        FilterMode::Hp,
        FilterMode::Bp,
    ];
    /// 譜面の名前 (`ALL` の順)。エフェクトのパラメータの選択肢 (`Param::Choice`) に使う
    pub const NAMES: &[&str] = &["off", "lp", "hp", "bp"];

    pub fn from_name(s: &str) -> Option<FilterMode> {
        Self::NAMES
            .iter()
            .position(|n| *n == s)
            .map(|i| Self::ALL[i])
    }
}

/// LFO の波形。位相 0 で値 0 から上がる (saw / square は -1 / +1 から)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LfoWave {
    #[default]
    Sine,
    Triangle,
    /// 上昇ランプ
    Saw,
    Square,
}

impl LfoWave {
    /// 全種類 (譜面の名前は `name`)
    pub const ALL: [LfoWave; 4] = [
        LfoWave::Sine,
        LfoWave::Triangle,
        LfoWave::Saw,
        LfoWave::Square,
    ];
    /// 譜面の名前 (`ALL` の順)。エフェクトのパラメータの選択肢 (`Param::Choice`) に使う
    pub const NAMES: &[&str] = &["sine", "triangle", "saw", "square"];

    pub fn from_name(s: &str) -> Option<LfoWave> {
        Self::NAMES
            .iter()
            .position(|n| *n == s)
            .map(|i| Self::ALL[i])
    }

    /// 位相 x (周期 1、範囲外も可) → -1〜1
    #[inline]
    pub fn at(self, x: f32) -> f32 {
        match self {
            LfoWave::Sine => (TAU * x).sin(),
            LfoWave::Triangle => 4.0 * ((x + 0.75).rem_euclid(1.0) - 0.5).abs() - 1.0,
            LfoWave::Saw => 2.0 * x.rem_euclid(1.0) - 1.0,
            LfoWave::Square => {
                if x.rem_euclid(1.0) < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        }
    }
}

/// 状態変数フィルタ (Simper の TPT SVF)
#[derive(Debug, Clone, Copy, Default)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
}

impl Svf {
    #[inline]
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
pub fn rand(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    (*s as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// 制御レートで位相を進める LFO。sync > 0 なら曲頭からの拍位置で位相を決める (テンポ同期)、
/// 0 なら rate Hz で自走する。値は `at` で制御ブロック内の任意のサンプル位置について求める。
/// 位相は制御ブロック境界でだけ更新するので、ブロックサイズに関係なく決定的
#[derive(Debug, Clone, Copy, Default)]
pub struct Lfo {
    /// 現在の制御ブロック先頭の位相
    pub ph0: f32,
    /// 1 サンプルあたりの位相増分
    pub inc: f32,
}

impl Lfo {
    /// 制御レート (CTRL サンプルごと) に 1 回呼ぶ
    #[inline]
    pub fn control(&mut self, rate: f32, sync: f32, ctx: &Ctx) {
        if sync > 0.0 {
            self.ph0 = (ctx.beat / sync as f64).fract() as f32;
            self.inc = 1.0 / (sync * ctx.spb.max(1.0));
        } else {
            self.ph0 = (self.ph0 + self.inc * CTRL as f32).fract();
            self.inc = rate / ctx.sr;
        }
    }
    /// 制御ブロック先頭から k サンプル目、位相オフセット off (周期 1) の値
    #[inline]
    pub fn at(&self, w: LfoWave, k: f32, off: f32) -> f32 {
        w.at(self.ph0 + self.inc * k + off)
    }
}

/// リングバッファ buf の書き込み位置 w から d サンプル前を線形補間で読む (d >= 1)
#[inline]
pub fn read_frac(buf: &[f32], w: usize, d: f32) -> f32 {
    let len = buf.len();
    let di = d as usize;
    let fr = d - di as f32;
    let a = buf[(w + len - di) % len];
    let b = buf[(w + len - di - 1) % len];
    a + (b - a) * fr
}

/// デノーマル対策: 帰還路の極小値を 0 にする
#[inline]
pub fn flush(x: f32) -> f32 {
    if x.abs() < 1e-15 { 0.0 } else { x }
}

/// LFO の値を制御ブロックの先頭と末尾で求める (ch ごとに phase ずらす)。[ch][先頭/末尾]
pub fn ends(lfo: &Lfo, w: LfoWave, phase: f32) -> [[f32; 2]; 2] {
    [0, 1].map(|ch| {
        let off = ch as f32 * phase;
        [lfo.at(w, 0.0, off), lfo.at(w, CTRL as f32, off)]
    })
}

/// 制御ブロックの先頭と末尾の値 v の直線補間。off は制御ブロックの中のブロックの先頭、i はブロックの中の位置
#[inline]
pub fn lerp(v: [f32; 2], off: usize, i: usize) -> f32 {
    v[0] + (v[1] - v[0]) * ((off + i) as f32 / CTRL as f32)
}
