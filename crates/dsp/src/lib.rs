//! 音源とエフェクトが共有する DSP の部品 (docs/plugins.md の段 2b)。パラメータの並びの部品は [`params`]。プラグインも使ってよい。
//! 値の計算の順番は描画の PCM を決めるので、変えると既存の曲の音が変わる (`scripts/baseline.sh` で確かめる)

use ibgm_sdk::{CTRL, Ctx};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

pub mod os;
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
    /// 24 dB/oct のローパス (`lp` の後に Butterworth の 2 段目を重ねる。レゾナンスは 1 段目だけ)
    Lp24,
    /// ノッチ (カットオフの谷。`lp` + `hp`。谷の幅は reso で狭まる)
    Notch,
    /// コム (シンセだけ。カットオフの整数倍に山。[`Svf`] では素通し)
    Comb,
    /// フォルマント (シンセだけ。母音の並列のバンドパス。[`Svf`] では素通し)
    Formant,
}

impl FilterMode {
    /// 全種類 (譜面の名前は `NAMES`)
    pub const ALL: [FilterMode; 8] = [
        FilterMode::Off,
        FilterMode::Lp,
        FilterMode::Hp,
        FilterMode::Bp,
        FilterMode::Lp24,
        FilterMode::Notch,
        FilterMode::Comb,
        FilterMode::Formant,
    ];
    /// 譜面の名前 (`ALL` の順)。シンセの `filter.mode` の選択肢
    pub const NAMES: &[&str] = &["off", "lp", "hp", "bp", "lp24", "notch", "comb", "formant"];
    /// [`Svf`] だけで作れるもの (`NAMES` の頭。エフェクト `filter` の選択肢)
    pub const SVF_NAMES: &[&str] = Self::NAMES.split_at(6).0;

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
    /// サンプル & ホールド: 1 周期ごとに -1〜1 の乱数で一定 (周期の番号と種から決まる。[`Lfo::at`] は種と周期の通し番号を使う)
    Random,
}

impl LfoWave {
    /// 全種類 (譜面の名前は `name`)
    pub const ALL: [LfoWave; 5] = [
        LfoWave::Sine,
        LfoWave::Triangle,
        LfoWave::Saw,
        LfoWave::Square,
        LfoWave::Random,
    ];
    /// 譜面の名前 (`ALL` の順)。エフェクトのパラメータの選択肢 (`Param::Choice`) に使う
    pub const NAMES: &[&str] = &["sine", "triangle", "saw", "square", "random"];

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
            LfoWave::Random => hash_unit(x.floor() as i64 as u32),
        }
    }
}

/// 整数 n → -1〜1 の値 (決定的なハッシュ。S&H の LFO の 1 周期の値)
#[inline]
pub fn hash_unit(n: u32) -> f32 {
    let mut h = n.wrapping_mul(0x9E37_79B9) ^ 0x7F4A_7C15;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    (h as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// 状態変数フィルタ (Simper の TPT SVF)。`Lp24` のときだけ 2 段目 (`jc*`・`b*`、k = √2) も通す。
/// 係数を毎サンプル変えても状態が飛ばない形なので、カットオフを速く動かしても破綻しない
#[derive(Debug, Clone, Copy, Default)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    jc1: f32,
    jc2: f32,
    b1: f32,
    b2: f32,
    b3: f32,
}

impl Svf {
    #[inline]
    pub fn set(&mut self, cutoff: f32, reso: f32, sr: f32) {
        let g = (PI * cutoff.clamp(10.0, sr * 0.45) / sr).tan();
        self.k = 2.0 - 1.9 * reso.clamp(0.0, 1.0);
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
        self.b1 = 1.0 / (1.0 + g * (g + std::f32::consts::SQRT_2));
        self.b2 = g * self.b1;
        self.b3 = g * self.b2;
    }

    #[inline]
    pub fn process(&mut self, x: f32, mode: FilterMode) -> f32 {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        match mode {
            // コム・フォルマントはシンセが別の部品で処理する
            FilterMode::Off | FilterMode::Comb | FilterMode::Formant => x,
            FilterMode::Lp => v2,
            FilterMode::Bp => v1,
            FilterMode::Hp => x - self.k * v1 - v2,
            FilterMode::Notch => x - self.k * v1,
            FilterMode::Lp24 => {
                let w3 = v2 - self.jc2;
                let w1 = self.b1 * self.jc1 + self.b2 * w3;
                let w2 = self.jc2 + self.b2 * self.jc1 + self.b3 * w3;
                self.jc1 = 2.0 * w1 - self.jc1;
                self.jc2 = 2.0 * w2 - self.jc2;
                w2
            }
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
    /// `ph0` の周期の通し番号 (自走は曲頭から数え、テンポ同期は拍位置から決める。S&H が使う)
    pub cyc: u32,
    /// S&H の乱数の種 (既定 0)
    pub seed: u32,
}

impl Lfo {
    /// 制御レート (CTRL サンプルごと) に 1 回呼ぶ
    #[inline]
    pub fn control(&mut self, rate: f32, sync: f32, ctx: &Ctx) {
        if sync > 0.0 {
            let q = ctx.beat / sync as f64;
            self.ph0 = q.fract() as f32;
            self.cyc = q.floor() as i64 as u32;
            self.inc = 1.0 / (sync * ctx.spb.max(1.0));
        } else {
            let q = self.ph0 + self.inc * CTRL as f32;
            self.cyc = self.cyc.wrapping_add(q.floor() as i64 as u32);
            self.ph0 = q.fract();
            self.inc = rate / ctx.sr;
        }
    }
    /// 制御ブロック先頭から k サンプル目、位相オフセット off (周期 1) の値
    #[inline]
    pub fn at(&self, w: LfoWave, k: f32, off: f32) -> f32 {
        let x = self.ph0 + self.inc * k + off;
        if w == LfoWave::Random {
            return hash_unit(self.cyc.wrapping_add(x.floor() as i64 as u32) ^ self.seed);
        }
        w.at(x)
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

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    /// 正弦波 f Hz を通したときの利得 (dB。立ち上がりを捨てた後半の RMS の比)
    fn gain_db(mode: FilterMode, cutoff: f32, reso: f32, f: f32) -> f32 {
        let mut svf = Svf::default();
        svf.set(cutoff, reso, SR);
        let n = 48_000;
        let (mut e_in, mut e_out) = (0.0f64, 0.0f64);
        for i in 0..n {
            let x = (TAU * f * i as f32 / SR).sin();
            let y = svf.process(x, mode);
            if i >= n / 2 {
                e_in += (x as f64).powi(2);
                e_out += (y as f64).powi(2);
            }
        }
        (10.0 * (e_out / e_in).log10()) as f32
    }

    /// lp24: レゾナンス 0 でカットオフの 1 オクターブ上が約 -26 dB (lp は約 -14 dB)。その先も 1 オクターブで 20 dB 以上落ちる
    #[test]
    fn lp24_slope() {
        let fc = 1000.0;
        let g = |m, f| gain_db(m, fc, 0.0, f);
        let (pass, at2, at4) = (
            g(FilterMode::Lp24, 100.0),
            g(FilterMode::Lp24, 2.0 * fc),
            g(FilterMode::Lp24, 4.0 * fc),
        );
        let lp = g(FilterMode::Lp, 2.0 * fc);
        println!(
            "lp24: 100 Hz {pass:.2} dB、2 kHz {at2:.1} dB、4 kHz {at4:.1} dB (lp の 2 kHz {lp:.1} dB)"
        );
        assert!(pass.abs() < 0.2, "{pass}");
        assert!((-28.0..-22.0).contains(&at2), "{at2}");
        assert!(at4 - at2 < -20.0, "{at2} {at4}");
        // レゾナンスで カットオフの山が立つ (1 段目と同じ値の付け方)
        assert!(gain_db(FilterMode::Lp24, fc, 0.9, fc) > g(FilterMode::Lp24, fc) + 12.0);
    }

    /// カットオフ・レゾナンスを毎サンプル大きく動かしても (音符ごとの跳び + 速い掃引)、値が発散しない
    #[test]
    fn lp24_survives_per_sample_modulation() {
        let mut svf = Svf::default();
        let mut s = 1u32;
        let mut peak = 0.0f32;
        for i in 0..96_000 {
            let jump = if (i / 300) % 2 == 0 { 60.0 } else { 15_000.0 };
            let sweep = 20.0 * 1000f32.powf(0.5 + 0.5 * (i as f32 * 0.01).sin());
            let fc = if i < 48_000 { jump } else { sweep };
            svf.set(fc, 1.0, SR);
            let y = svf.process(rand(&mut s), FilterMode::Lp24);
            assert!(y.is_finite());
            peak = peak.max(y.abs());
        }
        assert!(peak < 20.0, "{peak}");
    }
}
