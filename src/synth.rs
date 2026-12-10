//! 音源: 減算式シンセ (polyBLEP オシレータ / ユニゾン / ADSR / SVF / LFO / グライド / アルペジオ) と合成ドラム。

use crate::render::{CTRL, Ctx};
use crate::score::midi_to_hz;
use serde::{Deserialize, Serialize, Serializer};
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
    /// 2 オペレータ FM (サイン波キャリアをサイン波モジュレータで位相変調)
    Fm,
    /// Karplus-Strong の撥弦 (ノイズを短いディレイループで減衰させる)
    Ks,
    /// 4 bit (16 段) の階段状の三角波 (2A03 の三角波チャンネル風)
    Tri4,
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

/// ADSR のカーブ
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EnvCurve {
    /// decay / release が指数カーブ (自然な減衰。既定)
    #[default]
    Exp,
    /// decay / release も直線
    Lin,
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

/// モジュレーションの入力
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModSrc {
    /// LFO 1 / 2 (-1〜1)
    Lfo1,
    Lfo2,
    /// モジュレーション用エンベロープ (0〜1)
    Env2,
    /// ベロシティ (0〜1)
    Velocity,
    /// C4 からのオクターブ数 (C5 = 1)
    Keytrack,
    /// ノートごとの乱数 (-1〜1、シード由来で決定的)
    Random,
}

/// モジュレーションの出力先。depth の単位は README 参照
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModDst {
    /// 半音
    Pitch,
    /// デューティ比 (pulse / osc2 の pulse)
    Pw,
    /// フィルタカットオフ (オクターブ)
    Cutoff,
    /// 音量 (1 + depth × 入力 倍、0 未満は 0)
    Amp,
    /// ボイスのパン (-1〜1 に加算)
    Pan,
    /// FM の変調指数 (fm_index に加算)
    Fm,
}

/// モジュレーション割り当て 1 本 (`{ src: lfo1, dst: pitch, depth: 0.3 }`)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModRoute {
    pub src: ModSrc,
    pub dst: ModDst,
    pub depth: f32,
}

/// 名前付き音色。`preset:` を書くとその値が既定値になり、個別のプロパティで上書きできる
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    Supersaw,
    Pad,
    Pluck,
    Stab,
    Reese,
    Acid,
    SubBass,
    FmEpiano,
    FmBell,
    FmBass,
    Organ,
    KsPluck,
    ChipSquare,
    ChipLead,
    /// 以下はパッド系 (pad の変種)
    WarmPad,
    StringPad,
    ChoirPad,
    GlassPad,
    SweepPad,
    DarkPad,
    PwmPad,
    AirPad,
    /// 以下はジャンル特化 (名前の頭がジャンル)
    HousePiano,
    HouseOrgan,
    HouseOrganBass,
    HouseStab,
    TranceRollingBass,
    TrancePluck,
    TranceGate,
    TranceLead,
    BigroomLead,
    BigroomPluck,
    BigroomGrowl,
    EuroBrass,
    EuroOrchHit,
    EuroBass,
    EuroLead,
    EuroHyperSaw,
    EuroPiano,
    ChipTri,
    ChipPulse12,
    ChipPwmLead,
    ChipPwmSweep,
    ChipDutyCycle,
}

// ---------------------------------------------------------------------------
// 部分上書き (preset + 個別プロパティ) と差分書き出しの仕組み
// ---------------------------------------------------------------------------

/// 譜面に書くプロパティ型。`Patch` は「書かれたものだけ」を表す型
pub trait Field: Sized + PartialEq {
    type Patch: serde::de::DeserializeOwned;
    fn apply(&mut self, p: Self::Patch);
    /// base と違うところだけを書き出す (構造体以外は全体を書く)
    fn ser_diff<S: Serializer>(&self, base: &Self, s: S) -> Result<S::Ok, S::Error>;
}

struct Diff<'a, T>(&'a T, &'a T);
impl<T: Field> Serialize for Diff<'_, T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.ser_diff(self.1, s)
    }
}

macro_rules! leaf_field {
    ($($t:ty),*) => {$(
        impl Field for $t {
            type Patch = $t;
            fn apply(&mut self, p: $t) { *self = p; }
            fn ser_diff<S: Serializer>(&self, _: &Self, s: S) -> Result<S::Ok, S::Error> {
                self.serialize(s)
            }
        }
    )*};
}
leaf_field!(
    f32,
    u32,
    Wave,
    FilterMode,
    EnvCurve,
    LfoWave,
    Vec<i32>,
    Option<Preset>
);

impl Field for Vec<ModRoute> {
    type Patch = Vec<ModRoute>;
    fn apply(&mut self, p: Self::Patch) {
        *self = p;
    }
    /// 1 割り当て 1 行のフロー形式
    fn ser_diff<S: Serializer>(&self, _: &Self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.iter().map(serde_saphyr::FlowMap))
    }
}

/// 構造体 + 部分上書き用の Patch 型 + 差分書き出しを生やす。`always [..]` のフィールドは常に書き出す
macro_rules! patch_struct {
    ($(#[$m:meta])* $name:ident, $patch:ident, always [$($al:ident),*]
     { $($(#[$fm:meta])* $f:ident : $ty:ty = $d:expr),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name { $($(#[$fm])* pub $f: $ty),* }
        impl Default for $name {
            fn default() -> Self { $name { $($f: $d),* } }
        }
        #[doc(hidden)]
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $patch { $(#[serde(default)] $f: Option<<$ty as Field>::Patch>),* }
        impl Field for $name {
            type Patch = $patch;
            fn apply(&mut self, p: $patch) {
                $(if let Some(v) = p.$f { self.$f.apply(v); })*
            }
            fn ser_diff<S: Serializer>(&self, base: &Self, s: S) -> Result<S::Ok, S::Error> {
                use serde::ser::SerializeStruct;
                let always: &[&str] = &[$(stringify!($al)),*];
                let mut m = s.serialize_struct(stringify!($name), [$(stringify!($f)),*].len())?;
                $(
                    if self.$f != base.$f || always.contains(&stringify!($f)) {
                        m.serialize_field(stringify!($f), &Diff(&self.$f, &base.$f))?;
                    } else {
                        m.skip_field(stringify!($f))?;
                    }
                )*
                m.end()
            }
        }
    };
}

/// 既定値からの部分上書きで読み、既定値との差分だけを書く
macro_rules! plain_serde {
    ($($t:ty),*) => {$(
        impl Serialize for $t {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                self.ser_diff(&<$t>::default(), s)
            }
        }
        impl<'de> Deserialize<'de> for $t {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let mut v = <$t>::default();
                v.apply(<$t as Field>::Patch::deserialize(d)?);
                Ok(v)
            }
        }
    )*};
}

patch_struct!(
    SynthParams, SynthPatch, always [osc, attack, decay, sustain, release] {
        /// 音色プリセット (他のプロパティの既定値を決める)
        preset: Option<Preset> = None,
        osc: Wave = Wave::Saw,
        /// pulse のデューティ比 (0.05〜0.95)
        duty: f32 = 0.5,
        /// デューティ比の段階 (0 = 連続)。N なら変調後のデューティ比を 1/N 刻みに丸め、主オシレータの周期の頭で
        /// 切り替える (NES 風の段階的なデューティ切り替え。8 で 12.5 / 25 / 50 / 75 % を含む 1/8 刻み)
        pw_steps: u32 = 0,
        /// ユニゾン数 (1〜16)。saw + unison 7 程度で supersaw
        unison: u32 = 1,
        /// ユニゾンのデチューン幅 (半音、両端の差の半分)
        detune: f32 = 0.15,
        /// ユニゾンのステレオ広がり (0〜1)
        spread: f32 = 0.8,
        /// 1 オクターブ下のサイン波サブオシレータの音量
        sub: f32 = 0.0,
        /// 同時発音数。1 でモノフォニック (レガート / グライド有効)
        voices: u32 = 8,
        /// ポルタメント時間 (秒、モノ時のレガートで有効)
        glide: f32 = 0.0,
        attack: f32 = 0.005,
        decay: f32 = 0.2,
        sustain: f32 = 0.7,
        release: f32 = 0.15,
        filter: FilterParams = FilterParams::default(),
        /// アルペジオ (半音オフセットの列、例 [0, 4, 7])。空なら無効
        arp: Vec<i32> = vec![],
        /// アルペジオの速さ (Hz)
        arp_rate: f32 = 30.0,
        /// ユニゾンの中央以外のボイスの音量 (JP-8000 の mix 相当、0〜1)
        uni_mix: f32 = 1.0,
        /// 2 つめのオシレータ (中央定位・ユニゾンなし)
        osc2: Wave = Wave::Saw,
        /// osc2 の音量。0 で無効
        osc2_level: f32 = 0.0,
        /// osc2 の音程 (半音、小数でデチューン)
        osc2_pitch: f32 = 0.0,
        /// ホワイトノイズの音量
        noise: f32 = 0.0,
        /// osc: fm のモジュレータ周波数比
        fm_ratio: f32 = 1.0,
        /// osc: fm の変調指数 (ラジアン)
        fm_index: f32 = 1.0,
        /// osc: ks (撥弦) のダンピング (0 = 明るく長い、1 = こもって短い)
        ks_damp: f32 = 0.5,
        /// 全エンベロープ (音量 / フィルタ / env2) のカーブ
        curve: EnvCurve = EnvCurve::Exp,
        /// モジュレーション用エンベロープ
        env2: EnvParams = EnvParams::default(),
        lfo1: LfoParams = LfoParams::default(),
        lfo2: LfoParams = LfoParams::default(),
        /// モジュレーション割り当て
        mods: Vec<ModRoute> = vec![]
    }
);

patch_struct!(
    FilterParams, FilterPatch, always [] {
        mode: FilterMode = FilterMode::Off,
        /// カットオフ (Hz)
        cutoff: f32 = 8000.0,
        /// レゾナンス (0〜1)
        reso: f32 = 0.2,
        /// フィルタエンベロープの深さ (オクターブ)
        env: f32 = 0.0,
        attack: f32 = 0.002,
        decay: f32 = 0.3,
        sustain: f32 = 0.0,
        release: f32 = 0.2,
        /// LFO の深さ (オクターブ)
        lfo_depth: f32 = 0.0,
        /// LFO の周期 (拍、テンポ同期)
        lfo_period: f32 = 1.0
    }
);

patch_struct!(
    /// ADSR (秒、sustain は 0〜1)
    EnvParams, EnvPatch, always [] {
        attack: f32 = 0.002,
        decay: f32 = 0.3,
        sustain: f32 = 0.0,
        release: f32 = 0.2
    }
);

patch_struct!(
    /// LFO。sync > 0 ならテンポ同期 (周期 = sync 拍、曲頭に位相を揃える)、0 なら rate Hz
    LfoParams, LfoPatch, always [] {
        rate: f32 = 5.0,
        sync: f32 = 0.0,
        wave: LfoWave = LfoWave::Sine,
        /// ノートオンからこの秒数かけて深さを 0 → 1 にする (ディレイビブラート)
        delay: f32 = 0.0
    }
);

plain_serde!(FilterParams, EnvParams, LfoParams);

impl Serialize for SynthParams {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.ser_diff(&Preset::base(self.preset), s)
    }
}

impl<'de> Deserialize<'de> for SynthParams {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let p = SynthPatch::deserialize(d)?;
        let mut v = Preset::base(p.preset.flatten());
        v.apply(p);
        Ok(v)
    }
}

impl Preset {
    /// プリセットの値 (preset フィールド自体は None。書き出し時の差分の基準になる)
    pub fn base(p: Option<Preset>) -> SynthParams {
        let mut s = SynthParams::default();
        let Some(p) = p else { return s };
        let f = &mut s.filter;
        let vib = |s: &mut SynthParams, rate: f32, delay: f32, depth: f32| {
            s.lfo1 = LfoParams {
                rate,
                delay,
                ..Default::default()
            };
            s.mods.push(ModRoute {
                src: ModSrc::Lfo1,
                dst: ModDst::Pitch,
                depth,
            });
        };
        match p {
            Preset::Supersaw => {
                (s.unison, s.detune, s.spread, s.uni_mix) = (7, 0.22, 0.9, 0.8);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.005, 0.4, 0.75, 0.3);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 5000.0, 0.15, 1.0, 0.3);
            }
            Preset::Pad => {
                (s.unison, s.detune, s.spread) = (5, 0.12, 0.9);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.6, 1.0, 0.8, 1.2);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 2500.0, 0.15);
                (f.lfo_depth, f.lfo_period) = (0.3, 8.0);
            }
            Preset::Pluck => {
                (s.unison, s.detune, s.spread) = (3, 0.1, 0.7);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.001, 0.3, 0.0, 0.2);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 500.0, 0.25, 4.0, 0.18);
            }
            Preset::Stab => {
                (s.unison, s.detune, s.osc2, s.osc2_level) = (3, 0.12, Wave::Square, 0.4);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.001, 0.25, 0.0, 0.15);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1200.0, 0.2, 2.5, 0.15);
            }
            Preset::Reese => {
                (s.unison, s.detune, s.spread, s.sub) = (2, 0.25, 0.4, 0.4);
                (s.voices, s.glide, s.attack, s.sustain, s.release) = (1, 0.04, 0.005, 1.0, 0.1);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 600.0, 0.2);
            }
            Preset::Acid => {
                (s.voices, s.glide, s.attack, s.decay, s.sustain, s.release) =
                    (1, 0.06, 0.002, 0.3, 0.6, 0.05);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 280.0, 0.85, 3.5, 0.18);
                // アクセント: 強いベロシティでフィルタが開く
                s.mods.push(ModRoute {
                    src: ModSrc::Velocity,
                    dst: ModDst::Cutoff,
                    depth: 1.5,
                });
            }
            Preset::SubBass => {
                s.osc = Wave::Sine;
                (s.voices, s.glide, s.attack, s.sustain, s.release) = (1, 0.03, 0.005, 1.0, 0.08);
            }
            Preset::FmEpiano => {
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 1.0, 0.8);
                (s.attack, s.decay, s.sustain, s.release) = (0.002, 1.5, 0.25, 0.4);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.5,
                    sustain: 0.0,
                    release: 0.3,
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Env2,
                    dst: ModDst::Fm,
                    depth: 2.0,
                });
                s.mods.push(ModRoute {
                    src: ModSrc::Velocity,
                    dst: ModDst::Fm,
                    depth: 1.0,
                });
            }
            Preset::FmBell => {
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 3.5, 1.5);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 2.5, 0.0, 2.0);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 1.5,
                    sustain: 0.0,
                    release: 1.0,
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Env2,
                    dst: ModDst::Fm,
                    depth: 3.0,
                });
            }
            Preset::FmBass => {
                (s.osc, s.fm_ratio, s.fm_index, s.sub) = (Wave::Fm, 1.0, 1.0, 0.3);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (1, 0.002, 0.3, 0.6, 0.05);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.15,
                    sustain: 0.0,
                    release: 0.1,
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Env2,
                    dst: ModDst::Fm,
                    depth: 4.0,
                });
            }
            Preset::Organ => {
                (s.osc, s.osc2, s.osc2_level, s.osc2_pitch, s.sub) =
                    (Wave::Sine, Wave::Sine, 0.6, 12.0, 0.5);
                (s.attack, s.decay, s.sustain, s.release) = (0.005, 0.1, 1.0, 0.05);
                s.lfo1 = LfoParams {
                    rate: 6.5,
                    ..Default::default()
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Lfo1,
                    dst: ModDst::Pitch,
                    depth: 0.05,
                });
            }
            Preset::KsPluck => {
                (s.osc, s.ks_damp) = (Wave::Ks, 0.4);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 2.0, 1.0, 0.3);
            }
            Preset::ChipSquare => {
                (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.5, 1);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 0.1, 0.7, 0.03);
            }
            Preset::ChipLead => {
                (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.25, 1);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 0.15, 0.7, 0.05);
                vib(&mut s, 6.0, 0.2, 0.3);
            }
            // パッド系。ボイス 6・ユニゾン 3〜5 までにして負荷を pad と同程度に抑える
            Preset::WarmPad => {
                // ローパス強めの saw ユニゾン、遅いアタック
                (s.unison, s.detune, s.spread) = (5, 0.1, 0.8);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.8, 1.5, 0.85, 1.5);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 1100.0, 0.1);
                (f.lfo_depth, f.lfo_period) = (0.2, 16.0);
            }
            Preset::StringPad => {
                // ストリングス風: saw ユニゾン + 中域のローパス + ディレイビブラート
                (s.unison, s.detune, s.spread) = (4, 0.08, 0.9);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.35, 1.0, 0.9, 0.8);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 3200.0, 0.1);
                vib(&mut s, 5.0, 0.4, 0.08);
            }
            Preset::ChoirPad => {
                // 声 (アー) 風: パルス波をバンドパス (第 1・第 2 フォルマントの間) で絞り、オクターブ上の三角波で明るさを足す
                (s.osc, s.duty, s.unison, s.detune) = (Wave::Pulse, 0.35, 3, 0.07);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Triangle, 0.35, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.5, 1.0, 0.9, 1.0);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Bp, 1100.0, 0.35);
                (f.lfo_depth, f.lfo_period) = (0.25, 4.0);
                vib(&mut s, 5.5, 0.3, 0.1);
            }
            Preset::GlassPad => {
                // FM の鐘のような倍音 (比 2) が長く残る。env2 で変調を少しずつ減らす
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 2.0, 0.6);
                (s.unison, s.detune, s.spread) = (3, 0.05, 0.9);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.15, 2.0, 0.6, 2.0);
                s.env2 = EnvParams {
                    attack: 0.01,
                    decay: 1.5,
                    sustain: 0.3,
                    release: 1.0,
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Env2,
                    dst: ModDst::Fm,
                    depth: 1.5,
                });
            }
            Preset::SweepPad => {
                // フィルタエンベロープでゆっくり開き、16 拍周期の LFO で開閉し続ける
                (s.unison, s.detune, s.spread) = (5, 0.14, 0.9);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.6, 1.0, 0.85, 1.2);
                (f.mode, f.cutoff, f.reso, f.env) = (FilterMode::Lp, 500.0, 0.35, 2.5);
                (f.attack, f.decay, f.sustain, f.release) = (2.0, 3.0, 0.4, 1.0);
                (f.lfo_depth, f.lfo_period) = (0.8, 16.0);
            }
            Preset::DarkPad => {
                // 三角波 + サブの暗い持続音 (低域担当。高域のエア系と重ねる)
                (s.osc, s.unison, s.detune, s.sub) = (Wave::Triangle, 3, 0.08, 0.3);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.9, 1.5, 0.9, 1.5);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 900.0, 0.1);
            }
            Preset::PwmPad => {
                // パルス幅を遅い LFO で揺らす (ユニゾン無しでも厚い)
                (s.osc, s.duty, s.unison, s.detune) = (Wave::Pulse, 0.5, 2, 0.06);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.4, 1.0, 0.85, 1.0);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 2600.0, 0.15);
                s.lfo2 = LfoParams {
                    rate: 0.4,
                    wave: LfoWave::Triangle,
                    ..Default::default()
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Lfo2,
                    dst: ModDst::Pw,
                    depth: 0.35,
                });
            }
            Preset::AirPad => {
                // ノイズ混じりの高域 (息・空気感)。ハイパスで低域を持たない
                (s.unison, s.detune, s.spread, s.noise) = (4, 0.12, 1.0, 0.35);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 1.0, 1.5, 1.0, 2.0);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Hp, 300.0, 0.1);
                (f.lfo_depth, f.lfo_period) = (0.4, 8.0);
            }
            // --- ハウス ---
            Preset::HousePiano => {
                // M1 ピアノ風: FM (比 1) のアタックを強く明るく、すぐ減衰させる + 1 オクターブ上のサインで硬さを足す
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 1.0, 0.5);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.25, 12.0);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 0.9, 0.12, 0.3);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.25,
                    sustain: 0.1,
                    release: 0.2,
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Env2,
                    dst: ModDst::Fm,
                    depth: 3.0,
                });
                s.mods.push(ModRoute {
                    src: ModSrc::Velocity,
                    dst: ModDst::Fm,
                    depth: 1.0,
                });
            }
            Preset::HouseOrgan => {
                // M1 オルガン風: サイン + 1 オクターブ上の矩形波 (奇数倍音の硬さ) + sub、発音の頭にフィルタのクリック
                (s.osc, s.osc2, s.osc2_level, s.osc2_pitch, s.sub) =
                    (Wave::Sine, Wave::Square, 0.22, 12.0, 0.4);
                (s.attack, s.decay, s.sustain, s.release) = (0.002, 0.4, 0.75, 0.08);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 2600.0, 0.1, 1.5, 0.08);
            }
            Preset::HouseOrganBass => {
                // M1 オルガンベース: サイン + 1 オクターブ上の矩形波を少し。短いフィルタのクリックで「ポン」と鳴る
                (s.osc, s.osc2, s.osc2_level, s.osc2_pitch, s.sub) =
                    (Wave::Sine, Wave::Square, 0.18, 12.0, 0.5);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (1, 0.002, 0.25, 0.55, 0.05);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1500.0, 0.15, 1.2, 0.06);
            }
            Preset::HouseStab => {
                // サンプラー風のコードスタブ (7th / 9th の和音を短く): saw × 2 + 1 オクターブ上の矩形波、短いフィルタ
                (s.unison, s.detune, s.spread) = (2, 0.08, 0.6);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.3, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (10, 0.001, 0.2, 0.0, 0.1);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1600.0, 0.3, 2.0, 0.12);
            }
            // --- トランス ---
            Preset::TranceRollingBass => {
                // ローリングベース: 鋸歯状波 + sub、ゲート 60% 程度の短い音、フィルタエンベロープで弾く
                (s.voices, s.sub) = (1, 0.45);
                (s.attack, s.decay, s.sustain, s.release) = (0.002, 0.14, 0.4, 0.03);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 360.0, 0.25, 2.2, 0.09);
            }
            Preset::TrancePluck => {
                // プラック: saw × 3 + 1 オクターブ上の矩形波、レゾナンス強めのフィルタを素早く閉じる
                (s.unison, s.detune, s.spread) = (3, 0.08, 0.8);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.25, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.001, 0.2, 0.0, 0.15);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 700.0, 0.4, 3.5, 0.11);
            }
            Preset::TranceGate => {
                // トランスゲート用の持続音: supersaw 7 本をゲート (16 分の刻み) で切る前提で、アタック・リリースを短く
                (s.unison, s.detune, s.spread, s.uni_mix) = (7, 0.2, 1.0, 0.85);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.003, 0.1, 0.8, 0.03);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 3800.0, 0.15);
            }
            Preset::TranceLead => {
                // supersaw + 1 オクターブ下の saw (厚み) + 遅いビブラート
                (s.unison, s.detune, s.spread, s.uni_mix) = (7, 0.2, 0.9, 0.8);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.35, -12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.008, 0.5, 0.75, 0.35);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 4800.0, 0.15, 0.8, 0.4);
                vib(&mut s, 5.0, 0.35, 0.12);
            }
            // --- EDM (big room) ---
            Preset::BigroomLead => {
                // big room リード: saw × 9 を広くデチューン + 1 オクターブ上の矩形波。発音の頭で上からピッチが落ちる (ダイブ)
                (s.unison, s.detune, s.spread, s.uni_mix) = (9, 0.28, 1.0, 0.9);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.35, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.003, 0.3, 0.8, 0.2);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 6500.0, 0.1);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.07,
                    sustain: 0.0,
                    release: 0.05,
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Env2,
                    dst: ModDst::Pitch,
                    depth: 4.0,
                });
            }
            Preset::BigroomPluck => {
                // 広いプラックコード: saw × 5 + 少しのノイズ、フィルタエンベロープを深く
                (s.unison, s.detune, s.spread, s.noise) = (5, 0.2, 1.0, 0.04);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.001, 0.35, 0.0, 0.2);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) = (FilterMode::Lp, 600.0, 0.2, 4.5, 0.2);
            }
            Preset::BigroomGrowl => {
                // 歪ませる前提のミッドベース: saw × 2 + sub、レゾナンスの強いローパスを 8 分で開閉 (うなり)
                (s.unison, s.detune, s.spread, s.sub) = (2, 0.1, 0.3, 0.5);
                (s.voices, s.glide, s.attack, s.decay, s.sustain, s.release) =
                    (1, 0.02, 0.003, 0.2, 0.9, 0.06);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 450.0, 0.55);
                (f.lfo_depth, f.lfo_period) = (1.6, 0.5);
            }
            // --- ユーロビート ---
            Preset::EuroBrass => {
                // シンセブラス (JD-800 風): saw × 3 + わずかにずらした saw、フィルタが 40 ms かけて開いて少し閉じる
                (s.unison, s.detune, s.spread) = (3, 0.1, 0.7);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.5, 0.07);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.012, 0.3, 0.7, 0.12);
                (f.mode, f.cutoff, f.reso, f.env) = (FilterMode::Lp, 900.0, 0.15, 2.5);
                (f.attack, f.decay, f.sustain, f.release) = (0.04, 0.25, 0.35, 0.15);
                s.mods.push(ModRoute {
                    src: ModSrc::Velocity,
                    dst: ModDst::Cutoff,
                    depth: 0.5,
                });
            }
            Preset::EuroOrchHit => {
                // オーケストラヒット風: saw × 3 + 1 オクターブ上の矩形波 + sub + ノイズを短く (和音を複数オクターブで重ねて使う)
                (s.unison, s.detune, s.spread, s.sub, s.noise) = (3, 0.12, 0.8, 0.4, 0.25);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.45, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.001, 0.3, 0.0, 0.15);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 2500.0, 0.1, 1.5, 0.15);
            }
            Preset::EuroBass => {
                // オクターブベース: saw + 1 オクターブ下の矩形波、ゲート 50% の歯切れ
                (s.voices, s.sub) = (1, 0.2);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.3, -12.0);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 0.1, 0.35, 0.03);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1100.0, 0.2, 2.0, 0.07);
            }
            Preset::EuroLead => {
                // 明るい saw リード: saw × 5 + 1 オクターブ上のパルス 30%、遅れて掛かるビブラート
                (s.unison, s.detune, s.spread, s.uni_mix) = (5, 0.18, 0.7, 0.9);
                (s.osc2, s.osc2_level, s.osc2_pitch, s.duty) = (Wave::Pulse, 0.25, 12.0, 0.3);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.004, 0.3, 0.8, 0.2);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 7000.0, 0.1);
                vib(&mut s, 5.5, 0.25, 0.15);
            }
            Preset::EuroHyperSaw => {
                // ユーロビートのシンセリフ用: saw × 7 を広くデチューン + 1 オクターブ上の矩形波 + ノイズ (息・ざらつき)。
                // アタックは即座、フィルタエンベロープで頭を明るく弾き、短い減衰とリリースで 16 分の粒を立てる (歪みはチェーンの drive)
                (s.unison, s.detune, s.spread, s.uni_mix) = (7, 0.24, 0.9, 0.85);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.3, 12.0);
                s.noise = 0.08;
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.001, 0.15, 0.6, 0.05);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 4500.0, 0.15, 1.3, 0.08);
            }
            Preset::EuroPiano => {
                // 明るい FM ピアノ (落ちサビの鍵盤): 比 2 の FM で中空の硬い倍音を頭に出してすぐ減らし、
                // 1 オクターブ上の三角波で輪郭を足す (fm_epiano の比 1 より硬く明るい)
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 2.0, 0.6);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Triangle, 0.2, 12.0);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 1.2, 0.2, 0.4);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.35,
                    sustain: 0.0,
                    release: 0.2,
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Env2,
                    dst: ModDst::Fm,
                    depth: 2.5,
                });
                s.mods.push(ModRoute {
                    src: ModSrc::Velocity,
                    dst: ModDst::Fm,
                    depth: 0.8,
                });
            }
            // --- チップチューン ---
            Preset::ChipTri => {
                // 2A03 の三角波チャンネル: 4 bit の階段状の三角波、音量は一定 (アクセントは音長で)
                (s.osc, s.voices) = (Wave::Tri4, 1);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 0.1, 1.0, 0.01);
            }
            Preset::ChipPulse12 => {
                // デューティ 12.5% の細いパルス (アルペジオ・和音の高速アルペジオ向け)
                (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.125, 1);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 0.08, 0.6, 0.02);
            }
            Preset::ChipPwmLead => {
                // PWM のリード: 25% を中心に 2 拍周期の三角波 LFO でデューティを 10〜40% に揺らす (うねる厚み)
                // + 遅れて掛かるビブラート
                (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.25, 1);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 0.15, 0.7, 0.05);
                s.lfo2 = LfoParams {
                    sync: 2.0,
                    wave: LfoWave::Triangle,
                    ..Default::default()
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Lfo2,
                    dst: ModDst::Pw,
                    depth: 0.15,
                });
                vib(&mut s, 6.0, 0.2, 0.25);
            }
            Preset::ChipPwmSweep => {
                // 発音ごとのデューティの掃引: 50% で鳴り始め、env2 で 1/8 刻みに 12.5% まで細くなる (NES の音色エンベロープ風)
                (s.osc, s.duty, s.voices, s.pw_steps) = (Wave::Pulse, 0.125, 1, 8);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 0.12, 0.6, 0.03);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.08,
                    sustain: 0.0,
                    release: 0.05,
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Env2,
                    dst: ModDst::Pw,
                    depth: 0.375,
                });
            }
            Preset::ChipDutyCycle => {
                // ノートごとにデューティを 1/8 刻みで切り替える (12.5〜62.5%。乱数はノートごとに決定的)
                (s.osc, s.duty, s.voices, s.pw_steps) = (Wave::Pulse, 0.375, 1, 8);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 0.1, 0.7, 0.03);
                s.mods.push(ModRoute {
                    src: ModSrc::Random,
                    dst: ModDst::Pw,
                    depth: 0.25,
                });
            }
        }
        s
    }
}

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
    arp_rate,
    uni_mix,
    osc2_level,
    osc2_pitch,
    noise,
    fm_ratio,
    fm_index,
    ks_damp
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
params!(EnvParams {
    attack,
    decay,
    sustain,
    release
});
params!(LfoParams { rate, sync, delay });

impl SynthParams {
    /// "filter.cutoff" "lfo1.rate" "env2.decay" "mods.0.depth" のようなネストした名前も受け付ける
    pub fn set_param(&mut self, name: &str, v: f32) -> bool {
        let Some((head, rest)) = name.split_once('.') else {
            return self.set(name, v);
        };
        match head {
            "filter" => self.filter.set(rest, v),
            "env2" => self.env2.set(rest, v),
            "lfo1" => self.lfo1.set(rest, v),
            "lfo2" => self.lfo2.set(rest, v),
            "mods" => match rest.split_once('.') {
                Some((i, "depth")) => {
                    match i.parse::<usize>().ok().and_then(|i| self.mods.get_mut(i)) {
                        Some(m) => {
                            m.depth = v;
                            true
                        }
                        None => false,
                    }
                }
                _ => false,
            },
            _ => false,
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
    /// リムショット (高い 2 つのサインの短い打撃 + クリック)
    Rim,
    /// カウベル (808 風: 540 / 800 Hz の矩形波 2 本をバンドパス)
    Cowbell,
    /// インパクト (ドロップ頭の低域のヒット: 下降するサイン + ローパスしたノイズの長い尾)
    Impact,
    /// サブドロップ (サイン波が音長をかけて約 1.4 オクターブ下降し、音長の終わりで消える)
    SubDrop,
    /// アップリフター (ノイズの上昇スイープ + 2 オクターブ上昇するトーン。長さはノートの音長)
    Uplifter,
    /// ダウンリフター (ノイズの下降スイープ + 2 オクターブ下降するトーン)
    Downlifter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoiseKind {
    #[default]
    White,
    /// チップチューン風 LFSR ノイズ
    Lfsr,
    /// LFSR の短周期モード (93 ステップ。金属的で音程感のあるノイズ)
    Metal,
}

/// ジャンル別のドラムキット。種類 (kind) ごとの合成パラメータ (音程・ピッチの掃引・減衰・クリック・歪み・
/// ノイズの量・フィルタ) をまとめて切り替える。`basic` (既定) は従来の音
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DrumKit {
    #[default]
    Basic,
    /// 909 風: 丸く短いキック、ノイズの多いハット、4 連のクラップ
    House,
    /// 長くサブの効いたキック、長めのテールのクラップとスネア
    Trance,
    /// big room: 硬く歪んで音程の残るキック、厚いクラップ (前打ち 3 + 主バースト、長い余韻)、低いトライバルタム
    Bigroom,
    /// ユーロビート: 速く硬いアタックの短いキック、金属的なハット、シンセドラムのクラップ
    Euro,
    /// チップチューン: 三角波 (4 bit) のキック・タム、純粋なノイズのハット
    Chip,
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
    /// 立ち上がり (秒)。0 で即時 (既定)
    pub attack: f32,
    /// ジャンル別キット
    pub kit: DrumKit,
    /// 逆再生: ノートの音長ぶんを先に合成し、後ろから読む (音長の終わりにアタックが来て、ちょうど切れる)
    pub reverse: bool,
}

impl Default for DrumParams {
    fn default() -> Self {
        DrumParams {
            kind: DrumKind::Kick,
            tune: 0.0,
            decay: 1.0,
            tone: 0.5,
            noise: NoiseKind::White,
            attack: 0.0,
            kit: DrumKit::Basic,
            reverse: false,
        }
    }
}

/// クラップの形: (バンドパス Hz, レゾナンス, 前打ちの区間 (秒), 間隔, 余韻の時定数, 余韻の音量, 音量)
fn clap_shape(kit: DrumKit) -> (f32, f32, f32, f32, f32, f32, f32) {
    use DrumKit as K;
    match kit {
        K::Basic => (1100.0, 0.35, 0.03, 0.01, 0.1, 0.7, 1.0),
        K::House => (1250.0, 0.4, 0.032, 0.008, 0.12, 0.6, 1.0),
        K::Trance => (1000.0, 0.3, 0.033, 0.011, 0.16, 0.7, 0.95),
        K::Bigroom => (900.0, 0.2, 0.036, 0.012, 0.2, 0.8, 0.85),
        K::Euro => (1500.0, 0.45, 0.012, 0.006, 0.07, 0.6, 1.15),
        K::Chip => (2000.0, 0.1, 0.01, 0.01, 0.05, 0.9, 0.7),
    }
}

impl DrumParams {
    /// ノートの拍より前に鳴らし始める長さ (秒)。クラップは前打ちのバーストを拍の前に置き、主バースト
    /// (余韻の頭) をちょうど拍に合わせる (レンダラがノートオンをこの分だけ早める。譜面上は拍の上のまま)
    pub fn preroll(&self) -> f32 {
        if self.kind == DrumKind::Clap && !self.reverse {
            clap_shape(self.kit).2
        } else {
            0.0
        }
    }
}

serialize_non_default!(DrumParams {
    kind;
    tune,
    decay,
    tone,
    noise,
    attack,
    kit,
    reverse
});
params!(DrumParams {
    tune,
    decay,
    tone,
    attack
});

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
        // 16 段に量子化 (実機も帯域制限していないので素朴なまま)
        Wave::Tri4 => (4.0 * (t - 0.5).abs() * 8.0).floor().min(15.0) / 7.5 - 1.0,
        Wave::Noise | Wave::Lfsr | Wave::Fm | Wave::Ks => 0.0,
    }
}

/// LFSR を 1 ステップ進めて ±1 を返す
#[inline]
fn lfsr_step(s: &mut u32) -> f32 {
    let bit = (*s ^ (*s >> 1)) & 1;
    *s = (*s >> 1) | (bit << 14);
    if *s & 1 == 0 { 1.0 } else { -1.0 }
}

/// LFSR の短周期モード (帰還をビット 6 から取る。2A03 のノイズのモードフラグ)
#[inline]
fn lfsr_short_step(s: &mut u32) -> f32 {
    let bit = (*s ^ (*s >> 6)) & 1;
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
    lin: bool,
}

impl EnvC {
    /// exp: decay / release は時定数の 4 倍 (≒ -35 dB) がその秒数になる指数カーブ。
    /// lin: decay は 1 → sustain、release は 1 → 0 をその秒数で進む傾きの直線
    fn new(a: f32, d: f32, s: f32, r: f32, sr: f32, curve: EnvCurve) -> EnvC {
        let sus = s.clamp(0.0, 1.0);
        match curve {
            EnvCurve::Exp => EnvC {
                att: 1.0 / (a.max(0.0005) * sr),
                dec: 1.0 - (-4.0 / (d.max(0.001) * sr)).exp(),
                sus,
                rel: 1.0 - (-4.0 / (r.max(0.001) * sr)).exp(),
                lin: false,
            },
            EnvCurve::Lin => EnvC {
                att: 1.0 / (a.max(0.0005) * sr),
                dec: (1.0 - sus).max(1e-3) / (d.max(0.001) * sr),
                sus,
                rel: 1.0 / (r.max(0.001) * sr),
                lin: true,
            },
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
            Stage::Decay if c.lin => {
                let d = c.sus - self.level;
                self.level += d.clamp(-c.dec, c.dec);
            }
            Stage::Decay => self.level += (c.sus - self.level) * c.dec,
            Stage::Release => {
                if c.lin {
                    self.level -= c.rel;
                } else {
                    self.level -= self.level * c.rel;
                }
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}

/// 制御レートで位相を進める LFO。sync > 0 なら曲頭からの拍位置で位相を決める (テンポ同期)、
/// 0 なら rate Hz で自走する。値は `at` で制御ブロック内の任意のサンプル位置について求める。
/// 位相は制御ブロック境界でだけ更新するので、ブロックサイズに関係なく決定的
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Lfo {
    /// 現在の制御ブロック先頭の位相
    pub ph0: f32,
    /// 1 サンプルあたりの位相増分
    pub inc: f32,
}

impl Lfo {
    /// 制御レート (CTRL サンプルごと) に 1 回呼ぶ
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
pub(crate) fn read_frac(buf: &[f32], w: usize, d: f32) -> f32 {
    let len = buf.len();
    let di = d as usize;
    let fr = d - di as f32;
    let a = buf[(w + len - di) % len];
    let b = buf[(w + len - di - 1) % len];
    a + (b - a) * fr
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
                let mut v = Voice::default();
                if p.osc == Wave::Ks {
                    // 20 Hz まで鳴らせる長さ (osc は変更できないので ks のときだけ確保)
                    v.ks = vec![0.0; (sr / 20.0) as usize];
                }
                Inst::Synth(Box::new(Synth {
                    p: p.clone(),
                    voices: vec![v; n],
                    amp_c: EnvC::default(),
                    filt_c: EnvC::default(),
                    env2_c: EnvC::default(),
                    lfo: 0.0,
                    lfos: [Lfo::default(); 2],
                    ratios: [1.0; MAX_UNI],
                    sr,
                    clock: 0,
                    rng: seed,
                    amp_pan: p
                        .mods
                        .iter()
                        .any(|m| matches!(m.dst, ModDst::Amp | ModDst::Pan)),
                    env2: p.mods.iter().any(|m| m.src == ModSrc::Env2),
                }))
            }
            crate::score::Instrument::Drum(p) => Inst::Drum(Box::new(Drum::new(p, seed, sr))),
        }
    }

    pub fn set(&mut self, name: &str, v: f32) -> bool {
        match self {
            Inst::Synth(s) => s.p.set_param(name, v),
            Inst::Drum(d) => d.p.set(name, v),
        }
    }

    /// midi が None なら音高なしの打撃 (`x`)。len はノートの長さ (サンプル)
    /// pre: ドラムのノートオンを拍より早めたサンプル数 (`DrumParams::preroll`)
    pub fn note_on(
        &mut self,
        id: u32,
        midi: Option<f32>,
        vel: f32,
        legato: bool,
        len: u32,
        pre: u32,
    ) {
        match self {
            Inst::Synth(s) => s.note_on(id, midi.unwrap_or(60.0), vel, legato),
            Inst::Drum(d) => d.note_on(midi, vel, len, pre),
        }
    }

    pub fn note_off(&mut self, id: u32) {
        if let Inst::Synth(s) = self {
            for v in s.voices.iter_mut().filter(|v| v.id == id) {
                v.held = false;
                v.amp.release();
                v.fenv.release();
                v.env2.release();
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
    env2_c: EnvC,
    /// フィルタ LFO の値
    lfo: f32,
    /// モジュレーション用 LFO 1 / 2
    lfos: [Lfo; 2],
    ratios: [f32; MAX_UNI],
    sr: f32,
    clock: u64,
    rng: u32,
    /// amp / pan への割り当てがあるか、env2 を使うか (mods の構成は途中で変わらない)
    amp_pan: bool,
    env2: bool,
}

#[derive(Debug, Clone, Default)]
struct Voice {
    id: u32,
    age: u64,
    held: bool,
    midi: f32,
    target: f32,
    vel: f32,
    /// ノートごとの乱数 (-1〜1)
    rnd: f32,
    t: u32,
    ph: [f32; MAX_UNI],
    inc: [f32; MAX_UNI],
    gl: [f32; MAX_UNI],
    gr: [f32; MAX_UNI],
    /// モジュレーション後のデューティ比・FM 変調指数。pw_steps のときは次の周期の頭で duty_next に切り替える
    duty: f32,
    duty_next: f32,
    /// 段階的なデューティのときの直流の補正に使うデューティ比 (切り替えの直流の段差を 2 ms かけて均す)
    dc: f32,
    fm_idx: f32,
    /// 基音の位相増分 (FM モジュレータ・KS 用)
    base_inc: f32,
    mph: f32,
    ph2: f32,
    inc2: f32,
    sub_ph: f32,
    sub_inc: f32,
    /// amp / pan モジュレーションの左右ゲイン (制御ブロック内で直線補間)
    mg: [f32; 2],
    mgs: [f32; 2],
    amp: Env,
    fenv: Env,
    env2: Env,
    fl: Svf,
    fr: Svf,
    noise: u32,
    lfsr: u32,
    lfsr_acc: f32,
    lfsr_out: f32,
    ks: Vec<f32>,
    ks_w: usize,
    ks_prev: f32,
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
        let uni_mix = self.p.uni_mix;
        let seed = self
            .rng
            .wrapping_add((self.clock as u32).wrapping_mul(0x9E37_79B9))
            | 1;
        let duty = self.p.duty;
        let ks = self.p.osc == Wave::Ks;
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
            v.ph2 = 0.0;
            v.mph = 0.0;
            v.duty = duty;
            v.duty_next = duty;
            v.dc = duty;
            v.mg = [1.0; 2];
            v.mgs = [0.0; 2];
            for i in 0..n {
                v.ph[i] = if n > 1 {
                    rand(&mut v.noise) * 0.5 + 0.5
                } else {
                    0.0
                };
            }
        }
        // ノートごとの乱数は専用の系列から (既存のノイズ系列を変えないため)
        let mut r = seed ^ 0x5bd1_e995;
        v.rnd = rand(&mut r);
        if ks {
            // 撥弦: ディレイループ全体をノイズで満たす
            let mut r = seed;
            v.ks.iter_mut().for_each(|x| *x = rand(&mut r));
            v.ks_prev = 0.0;
        }
        let norm = 1.0 / (n as f32).sqrt();
        for i in 0..n {
            let pan = if n > 1 {
                spread * (2.0 * i as f32 / (n - 1) as f32 - 1.0)
            } else {
                0.0
            };
            // 奇数ユニゾンの中央以外は uni_mix 倍
            let m = if n > 1 && 2 * i + 1 != n {
                uni_mix
            } else {
                1.0
            };
            v.gl[i] = (1.0 - pan).min(1.0) * norm * m;
            v.gr[i] = (1.0 + pan).min(1.0) * norm * m;
        }
        v.amp.trigger();
        v.fenv.trigger();
        v.fenv.level = 0.0; // フィルタエンベロープは毎回 0 から (プラック感を出す)
        v.env2.trigger();
        v.env2.level = 0.0;
    }

    fn control(&mut self, ctx: &Ctx) {
        let amp_pan = self.amp_pan;
        let p = &self.p;
        let sr = self.sr;
        self.amp_c = EnvC::new(p.attack, p.decay, p.sustain, p.release, sr, p.curve);
        let f = &p.filter;
        self.filt_c = EnvC::new(f.attack, f.decay, f.sustain, f.release, sr, p.curve);
        let e = &p.env2;
        self.env2_c = EnvC::new(e.attack, e.decay, e.sustain, e.release, sr, p.curve);
        self.lfo = if f.lfo_depth != 0.0 {
            (TAU * (ctx.beat / f.lfo_period.max(0.01) as f64).fract() as f32).sin()
        } else {
            0.0
        };
        self.lfos[0].control(p.lfo1.rate, p.lfo1.sync, ctx);
        self.lfos[1].control(p.lfo2.rate, p.lfo2.sync, ctx);
        let lv = [
            self.lfos[0].at(p.lfo1.wave, 0.0, 0.0),
            self.lfos[1].at(p.lfo2.wave, 0.0, 0.0),
        ];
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
            1.0 - (-(CTRL as f32) / (p.glide * sr)).exp()
        } else {
            1.0
        };
        let osc2_ratio = (p.osc2_pitch / 12.0).exp2();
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
            // モジュレーション: [pitch, pw, cutoff, amp, pan, fm]
            let mut m = [0f32; 6];
            for r in &p.mods {
                let fade = |l: &LfoParams| {
                    if l.delay > 0.0 {
                        (v.t as f32 / (l.delay * sr)).min(1.0)
                    } else {
                        1.0
                    }
                };
                let x = match r.src {
                    ModSrc::Lfo1 => lv[0] * fade(&p.lfo1),
                    ModSrc::Lfo2 => lv[1] * fade(&p.lfo2),
                    ModSrc::Env2 => v.env2.level,
                    ModSrc::Velocity => v.vel,
                    ModSrc::Keytrack => (v.midi - 60.0) / 12.0,
                    ModSrc::Random => v.rnd,
                };
                m[r.dst as usize] += x * r.depth;
            }
            let hz = midi_to_hz(v.midi + arp as f32 + m[0]);
            for i in 0..n {
                v.inc[i] = (hz * self.ratios[i] / sr).min(0.45);
            }
            v.base_inc = (hz / sr).min(0.45);
            v.inc2 = (hz * osc2_ratio / sr).min(0.45);
            v.sub_inc = hz * 0.5 / sr;
            let duty = if m[1] != 0.0 {
                (p.duty + m[1]).clamp(0.05, 0.95)
            } else {
                p.duty
            };
            if p.pw_steps > 0 {
                let k = p.pw_steps as f32;
                v.duty_next = ((duty * k).round() / k)
                    .clamp(1.0 / k, 1.0 - 1.0 / k)
                    .clamp(0.05, 0.95);
            } else {
                v.duty = duty;
            }
            v.fm_idx = (p.fm_index + m[5]).max(0.0);
            if f.mode != FilterMode::Off {
                let fc = f.cutoff * (f.env * v.fenv.level + f.lfo_depth * self.lfo + m[2]).exp2();
                v.fl.set(fc, f.reso, sr);
                v.fr.set(fc, f.reso, sr);
            }
            if amp_pan {
                let a = (1.0 + m[3]).max(0.0);
                let pan = m[4].clamp(-1.0, 1.0);
                let tg = [a * (1.0 - pan).min(1.0), a * (1.0 + pan).min(1.0)];
                for c in 0..2 {
                    v.mgs[c] = (tg[c] - v.mg[c]) / CTRL as f32;
                }
            }
        }
    }

    #[inline]
    fn next(&mut self) -> (f32, f32) {
        let (amp_pan, env2) = (self.amp_pan, self.env2);
        let p = &self.p;
        let n = self.unison();
        let stepped = p.pw_steps > 0;
        let slew = if stepped {
            1.0 - (-1.0 / (0.002 * self.sr)).exp()
        } else {
            0.0
        };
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
                Wave::Ks => {
                    // 平均化ローパスの半サンプル遅れを補正して音程を合わせる
                    let len = v.ks.len() as f32;
                    let d = (1.0 / v.base_inc - 0.5 * p.ks_damp).clamp(1.0, len - 2.0);
                    let y = read_frac(&v.ks, v.ks_w, d);
                    let avg = 0.5 * (y + v.ks_prev);
                    v.ks_prev = y;
                    let w = v.ks_w;
                    v.ks[w] = (y + (avg - y) * p.ks_damp.clamp(0.0, 1.0)) * 0.9995;
                    v.ks_w = (w + 1) % v.ks.len();
                    l = y;
                    r = y;
                }
                Wave::Fm => {
                    let m = v.fm_idx * (TAU * v.mph).sin();
                    v.mph = (v.mph + v.base_inc * p.fm_ratio).fract();
                    for i in 0..n {
                        let s = (TAU * v.ph[i] + m).sin();
                        v.ph[i] += v.inc[i];
                        if v.ph[i] >= 1.0 {
                            v.ph[i] -= 1.0;
                        }
                        l += s * v.gl[i];
                        r += s * v.gr[i];
                    }
                }
                w => {
                    // 段階的なデューティ: osc の直流の補正 (幅で決まる) を、均したデューティ比の値に置き換える
                    let dc = if stepped && w == Wave::Pulse {
                        v.dc += (v.duty - v.dc) * slew;
                        2.0 * (v.duty - v.dc)
                    } else {
                        0.0
                    };
                    for i in 0..n {
                        let s = osc(w, v.ph[i], v.inc[i], v.duty) + dc;
                        v.ph[i] += v.inc[i];
                        if v.ph[i] >= 1.0 {
                            v.ph[i] -= 1.0;
                            // 段階的なデューティは周期の頭 (立ち上がり) で切り替える (途中で幅が跳ぶとクリックになる)
                            if i == 0 && stepped {
                                v.duty = v.duty_next;
                            }
                        }
                        l += s * v.gl[i];
                        r += s * v.gr[i];
                    }
                }
            }
            if p.osc2_level > 0.0 {
                let s = osc(p.osc2, v.ph2, v.inc2, v.duty) * p.osc2_level;
                v.ph2 += v.inc2;
                if v.ph2 >= 1.0 {
                    v.ph2 -= 1.0;
                }
                l += s;
                r += s;
            }
            if p.noise > 0.0 {
                let s = rand(&mut v.noise) * p.noise;
                l += s;
                r += s;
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
            if amp_pan {
                v.mg[0] += v.mgs[0];
                v.mg[1] += v.mgs[1];
                l *= v.mg[0];
                r *= v.mg[1];
            }
            v.fenv.next(&self.filt_c);
            if env2 {
                v.env2.next(&self.env2_c);
            }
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
    /// 逆再生用のバッファ (ボイスごと。発音時に音長ぶんを合成して後ろから読む。容量は使い回す)
    rev: Vec<Vec<f32>>,
    sr: f32,
    clock: u64,
    rng: u32,
}

/// 808 系メタリック音の矩形波周波数 (Hz)
const METAL: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

/// 逆再生で合成する長さの上限 (秒)。これより長いノートは頭が無音になる (終わりの位置は変わらない)
const REV_MAX_SEC: f32 = 8.0;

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
    /// 胴の歪み (tanh の入力倍率) と、歪みで変わる音量の補正
    drive: f32,
    norm: f32,
    /// 胴を三角波 (4 bit) にする (チップ)
    tri: bool,
    /// スネア: 胴の量 / ハット系: 金属音の割合 / アップリフター系: トーンの割合
    mix: f32,
    /// ハット系: 金属音の周波数の倍率
    mmul: f32,
    /// クラップ: バースト区間の長さ・間隔・余韻の時定数・余韻の音量
    cwin: f32,
    cgap: f32,
    ctail: f32,
    clev: f32,
    /// 出力の倍率 (キットごとの音量合わせ)
    gain: f32,
    /// サブドロップ・リフター: 1 サンプルごとの周波数の倍率
    fmul: f32,
    /// 逆再生中 (rev バッファを後ろから読む)
    rev: bool,
}

impl Drum {
    pub(crate) fn new(p: &DrumParams, seed: u32, sr: f32) -> Drum {
        Drum {
            p: p.clone(),
            voices: vec![DrumVoice::default(); 4],
            rev: vec![vec![]; 4],
            sr,
            clock: 0,
            rng: seed,
        }
    }

    /// pre: ノートオンを拍より早めたサンプル数 (`preroll` から曲頭で切り詰めたもの)
    fn note_on(&mut self, midi: Option<f32>, vel: f32, len: u32, pre: u32) {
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
            drive: 1.4,
            norm: 1.0,
            gain: 1.0,
            mmul: 1.0,
            ..Default::default()
        };
        use DrumKit as K;
        let kit = p.kit;
        match p.kind {
            DrumKind::Kick => {
                // (終点 Hz, 掃引の初期量 (倍), ピッチの時定数, 減衰, クリック, クリックの時定数, 歪み, 三角波, 音量)
                let (f, sw, pt, at, click, ct, drive, tri, gain) = match kit {
                    K::Basic => (48.0, 4.0, 0.03, 0.15, 0.6, 0.002, 1.4, false, 1.0),
                    K::House => (52.0, 3.5, 0.022, 0.13, 0.7, 0.003, 1.25, false, 1.0),
                    K::Trance => (44.0, 5.0, 0.035, 0.2, 0.5, 0.002, 1.6, false, 0.85),
                    K::Bigroom => (50.0, 6.0, 0.02, 0.24, 1.0, 0.004, 3.5, false, 0.45),
                    K::Euro => (58.0, 5.0, 0.012, 0.11, 1.2, 0.002, 2.0, false, 1.0),
                    K::Chip => (50.0, 3.0, 0.04, 0.15, 0.0, 0.002, 1.0, true, 1.0),
                };
                v.f_end = f * tm;
                v.fd = v.f_end * sw;
                v.pcoef = tau(pt);
                v.acoef = tau(at * dm);
                v.namp = click * p.tone;
                v.ncoef = tau(ct);
                (v.drive, v.tri, v.gain) = (drive, tri, gain);
                if kit != K::Basic {
                    v.norm = 1.4f32.tanh() / drive.tanh();
                }
            }
            DrumKind::Tom => {
                let (f, drop, pt, at, nz, tri) = match kit {
                    K::Basic => (110.0, 0.8, 0.06, 0.15, 0.2, false),
                    // コンガ風: 高く、ピッチの落ちが小さい
                    K::House => (165.0, 0.35, 0.03, 0.11, 0.05, false),
                    K::Trance => (125.0, 0.7, 0.06, 0.17, 0.15, false),
                    // トライバルの低いタム
                    K::Bigroom => (85.0, 1.3, 0.05, 0.22, 0.25, false),
                    // シンセタム (大きく落ちる)
                    K::Euro => (140.0, 1.0, 0.07, 0.16, 0.2, false),
                    K::Chip => (140.0, 1.5, 0.05, 0.12, 0.0, true),
                };
                v.f_end = f * tm;
                v.fd = v.f_end * drop;
                v.pcoef = tau(pt);
                v.acoef = tau(at * dm);
                v.namp = nz * p.tone;
                v.ncoef = tau(0.005);
                v.tri = tri;
            }
            DrumKind::Snare => {
                // (胴 Hz, 掃引 Hz, ピッチの時定数, 胴の減衰, 胴の量, ノイズの基本量, ノイズの時定数, ノイズの HPF, 三角波)
                let (f, sw, pt, at, body, nb, nt, hp, tri) = match kit {
                    K::Basic => (185.0, 120.0, 0.01, 0.05, 0.6, 0.4, 0.08, 1500.0, false),
                    K::House => (200.0, 140.0, 0.008, 0.04, 0.45, 0.5, 0.07, 2200.0, false),
                    K::Trance => (190.0, 120.0, 0.01, 0.06, 0.5, 0.45, 0.12, 1800.0, false),
                    K::Bigroom => (175.0, 160.0, 0.012, 0.08, 0.8, 0.5, 0.15, 1200.0, false),
                    K::Euro => (230.0, 150.0, 0.006, 0.035, 0.55, 0.5, 0.06, 2500.0, false),
                    K::Chip => (220.0, 200.0, 0.02, 0.03, 0.25, 0.6, 0.06, 800.0, true),
                };
                v.f_end = f * tm;
                v.fd = sw * tm;
                v.pcoef = tau(pt);
                v.acoef = tau(at * dm);
                v.namp = nb + 0.6 * p.tone;
                v.ncoef = tau(nt * dm);
                v.svf.set(hp * tm, 0.1, sr);
                (v.mix, v.tri) = (body, tri);
            }
            DrumKind::Clap => {
                let (bp, q, win, gap, tail, lev, gain) = clap_shape(kit);
                v.svf.set(bp * tm, q, sr);
                (v.cwin, v.cgap, v.ctail, v.clev, v.gain) = (win, gap, tail, lev, gain);
                if !p.reverse {
                    // 前打ちを曲頭で切り詰めた分は飛ばす (主バーストは拍の上のまま)
                    v.t = ((win * sr) as u32).saturating_sub(pre);
                }
            }
            DrumKind::Hat | DrumKind::OpenHat | DrumKind::Crash | DrumKind::Ride => {
                let (fc, t) = match p.kind {
                    DrumKind::Hat => (7000.0, 0.03),
                    DrumKind::OpenHat => (7000.0, 0.22),
                    DrumKind::Crash => (4500.0, 0.9),
                    _ => (5500.0, 0.6),
                };
                let ride = p.kind == DrumKind::Ride;
                // (フィルタの倍率, 金属音の割合, 金属音の周波数の倍率, 減衰の倍率, 音量)
                let (fm, mix, mm, tmul, gain) = match kit {
                    K::Basic => (1.0, if ride { 0.8 } else { 0.4 }, 1.0, 1.0, 1.0),
                    K::House => (1.25, if ride { 0.6 } else { 0.2 }, 1.0, 0.9, 1.0),
                    K::Trance => (1.1, if ride { 0.7 } else { 0.35 }, 1.08, 1.25, 1.0),
                    K::Bigroom => (0.85, if ride { 0.6 } else { 0.25 }, 0.93, 1.1, 1.0),
                    K::Euro => (1.0, if ride { 0.9 } else { 0.6 }, 1.3, 0.85, 1.0),
                    K::Chip => (1.0, 0.0, 1.0, 0.6, if ride { 0.35 } else { 0.9 }),
                };
                v.svf.set(fc * fm * tm * (0.6 + 0.8 * p.tone), 0.2, sr);
                v.acoef = tau(t * tmul * dm);
                (v.mix, v.mmul, v.gain) = (mix, mm, gain);
            }
            DrumKind::Rim => {
                v.f_end = 1700.0 * tm;
                v.acoef = tau(0.018 * dm);
                v.namp = 0.5 * p.tone;
                v.ncoef = tau(0.003);
                v.svf.set(2500.0 * tm, 0.3, sr);
            }
            DrumKind::Cowbell => {
                v.acoef = tau(0.12 * dm);
                v.svf.set(800.0 * tm, 0.35, sr);
            }
            DrumKind::Impact => {
                v.f_end = 35.0 * tm;
                v.fd = 85.0 * tm;
                v.pcoef = tau(0.08);
                v.acoef = tau(0.7 * dm);
                v.namp = 0.9 * p.tone;
                v.ncoef = tau(0.25 * dm);
                v.svf.set(1500.0 * tm, 0.1, sr);
                v.drive = 2.0;
                v.norm = 1.4f32.tanh() / 2f32.tanh();
            }
            DrumKind::SubDrop => {
                // 80 Hz から音長をかけて 1.4 オクターブ下げる
                v.f_end = 80.0 * tm;
                v.fmul = (-1.4 / v.len as f32).exp2();
            }
            DrumKind::Uplifter | DrumKind::Downlifter => {
                let up = p.kind == DrumKind::Uplifter;
                v.f_end = if up { 250.0 } else { 1000.0 } * tm;
                v.fmul = ((if up { 2.0 } else { -2.0 }) / v.len as f32).exp2();
                v.mix = 0.6 * p.tone;
            }
            DrumKind::Riser | DrumKind::Fall => {}
        }
        if p.reverse {
            // 音長ぶん (上限 REV_MAX_SEC) を先に合成しておき、後ろから読む
            let n = (v.len as usize).min((REV_MAX_SEC * sr) as usize);
            let mut fwd = v.clone();
            let buf = &mut self.rev[vi];
            buf.clear();
            buf.reserve(n);
            for i in 0..n {
                if i % CTRL == 0 {
                    sweep_ctrl(&mut fwd, p.kind, sr);
                }
                buf.push(if fwd.active {
                    tick(&mut fwd, p, sr)
                } else {
                    0.0
                });
            }
            // 逆再生の頭 (= 順方向の尾の切れ目) を 30 ms でフェードインしてクリックを消す
            let fade = ((0.03 * sr) as usize).min(n / 2).max(1);
            for (i, x) in buf.iter_mut().rev().take(fade).enumerate() {
                *x *= i as f32 / fade as f32;
            }
            v.rev = true;
        }
        self.voices[vi] = v;
    }

    fn control(&mut self) {
        let sr = self.sr;
        let k = self.p.kind;
        for v in self.voices.iter_mut().filter(|v| v.active && !v.rev) {
            sweep_ctrl(v, k, sr);
        }
    }

    #[inline]
    fn next(&mut self) -> (f32, f32) {
        let p = &self.p;
        let sr = self.sr;
        let mut out = 0.0;
        for (v, buf) in self.voices.iter_mut().zip(&self.rev).filter(|x| x.0.active) {
            let s = if v.rev {
                // 音長の終わりから buf.len() サンプル前に始まり、音長ちょうどで切れる
                let i = (v.len - v.t) as usize;
                v.t += 1;
                if v.t >= v.len {
                    v.active = false;
                }
                if i <= buf.len() { buf[i - 1] } else { 0.0 }
            } else {
                tick(v, p, sr)
            };
            out += s * v.vel;
        }
        (out, out)
    }
}

/// 長さに沿って変わるフィルタ (ライザー・リフター) を制御レートで更新する
fn sweep_ctrl(v: &mut DrumVoice, k: DrumKind, sr: f32) {
    if !matches!(
        k,
        DrumKind::Riser | DrumKind::Fall | DrumKind::Uplifter | DrumKind::Downlifter
    ) {
        return;
    }
    let x = v.t as f32 / v.len as f32;
    let x = if matches!(k, DrumKind::Riser | DrumKind::Uplifter) {
        x
    } else {
        1.0 - x
    };
    v.svf.set(400.0 * v.tm * 20f32.powf(x), 0.5, sr);
}

/// 胴の波形 (サインか 4 bit の三角波)。位相 0 で 0 から上がる
#[inline]
fn body_wave(ph: f32, tri: bool) -> f32 {
    if tri {
        let x = 4.0 * ((ph + 0.75).fract() - 0.5).abs() - 1.0;
        ((x + 1.0) * 8.0).floor().min(15.0) / 7.5 - 1.0
    } else {
        (ph * TAU).sin()
    }
}

/// 1 ボイスを 1 サンプル進める (ベロシティを掛ける前の値)。鳴り終わったら active を落とす
#[inline]
fn tick(v: &mut DrumVoice, p: &DrumParams, sr: f32) -> f32 {
    let noise = match p.noise {
        NoiseKind::White => rand(&mut v.noise),
        NoiseKind::Lfsr | NoiseKind::Metal => {
            v.lacc += 16000.0 * v.tm / sr;
            while v.lacc >= 1.0 {
                v.lacc -= 1.0;
                v.lout = if p.noise == NoiseKind::Lfsr {
                    lfsr_step(&mut v.lfsr)
                } else {
                    lfsr_short_step(&mut v.lfsr)
                };
            }
            v.lout
        }
    };
    let t = v.t as f32 / sr;
    let s = match p.kind {
        DrumKind::Kick | DrumKind::Tom | DrumKind::Snare => {
            let body = body_wave(v.ph, v.tri) * v.amp;
            v.ph = (v.ph + (v.f_end + v.fd) / sr).fract();
            v.fd *= v.pcoef;
            let n = noise * v.namp;
            v.namp *= v.ncoef;
            if p.kind == DrumKind::Snare {
                let n = v.svf.process(n, FilterMode::Hp);
                if v.amp < 1e-4 && v.namp < 1e-4 {
                    v.active = false;
                }
                body * v.mix + n
            } else {
                (body * v.drive).tanh() * v.norm * v.gain + n
            }
        }
        DrumKind::Clap => {
            // 間隔 cgap の前打ちのバースト (0.7) を cwin まで → 主バースト (1.0) + 余韻。cwin が拍の位置
            let e = if t < v.cwin {
                0.7 * (-(t % v.cgap) / 0.003).exp()
            } else {
                let u = t - v.cwin;
                (-u / 0.003).exp() * (1.0 - v.clev)
                    + (-u / (v.ctail * p.decay.max(0.05))).exp() * v.clev
            };
            if t > v.cwin && e < 1e-4 {
                v.active = false;
            }
            v.svf.process(noise, FilterMode::Bp) * e * 3.0 * v.gain
        }
        DrumKind::Hat | DrumKind::OpenHat | DrumKind::Crash | DrumKind::Ride => {
            let mut m = 0.0;
            for (ph, f) in v.mph.iter_mut().zip(METAL) {
                *ph = (*ph + f * v.mmul * v.tm / sr).fract();
                m += if *ph < 0.5 { 1.0 } else { -1.0 };
            }
            let x = m / 6.0 * v.mix + noise * (1.0 - v.mix);
            let mode = if p.kind == DrumKind::Ride {
                FilterMode::Bp
            } else {
                FilterMode::Hp
            };
            v.svf.process(x, mode) * v.amp * 1.5 * v.gain
        }
        DrumKind::Rim => {
            // 1.7 kHz と 0.47 倍の 2 つのサイン + バンドパスしたクリック
            let a = (v.ph * TAU).sin() * 0.6 + (v.mph[0] * TAU).sin() * 0.5;
            v.ph = (v.ph + v.f_end / sr).fract();
            v.mph[0] = (v.mph[0] + v.f_end * 0.276 / sr).fract();
            let n = v.svf.process(noise * v.namp, FilterMode::Bp);
            v.namp *= v.ncoef;
            (a * v.amp + n) * 1.2
        }
        DrumKind::Cowbell => {
            let mut m = 0.0;
            for (ph, f) in v.mph.iter_mut().zip([540.0, 800.0]) {
                *ph = (*ph + f * v.tm / sr).fract();
                m += if *ph < 0.5 { 0.5 } else { -0.5 };
            }
            v.svf.process(m, FilterMode::Bp) * v.amp * 2.0
        }
        DrumKind::Impact => {
            let body = (v.ph * TAU).sin() * v.amp;
            v.ph = (v.ph + (v.f_end + v.fd) / sr).fract();
            v.fd *= v.pcoef;
            let n = v.svf.process(noise * v.namp, FilterMode::Lp);
            v.namp *= v.ncoef;
            if v.amp < 1e-4 && v.namp < 1e-4 {
                v.active = false;
            }
            (body * v.drive).tanh() * v.norm + n
        }
        DrumKind::SubDrop => {
            // 5 ms で立ち上がり、音長の終わりで 0 になるように直線で消える
            let x = v.t as f32 / v.len as f32;
            let a = (t / 0.005).min(1.0) * (1.0 - x);
            let s = (v.ph * TAU).sin();
            v.ph = (v.ph + v.f_end / sr).fract();
            v.f_end *= v.fmul;
            if v.t + 1 >= v.len {
                v.active = false;
            }
            s * a
        }
        DrumKind::Riser | DrumKind::Fall | DrumKind::Uplifter | DrumKind::Downlifter => {
            let x = v.t as f32 / v.len as f32;
            let up = matches!(p.kind, DrumKind::Riser | DrumKind::Uplifter);
            let a = if up { x * x } else { (1.0 - x) * (1.0 - x) };
            if v.t + 1 >= v.len {
                v.active = false;
            }
            let n = v.svf.process(noise, FilterMode::Bp) * a * 1.5;
            if matches!(p.kind, DrumKind::Riser | DrumKind::Fall) {
                n
            } else {
                // トーン: 鋸歯状波 (素朴) を音長かけて 2 オクターブ上下させる
                let tone = 2.0 * v.ph - 1.0;
                v.ph = (v.ph + v.f_end / sr).fract();
                v.f_end *= v.fmul;
                n * (1.0 - v.mix) + tone * a * v.mix * 0.5
            }
        }
    };
    let s = if p.attack > 0.0 {
        s * (t / p.attack).min(1.0)
    } else {
        s
    };
    v.amp *= v.acoef;
    if v.amp < 1e-4
        && !matches!(
            p.kind,
            DrumKind::Snare
                | DrumKind::Clap
                | DrumKind::Riser
                | DrumKind::Fall
                | DrumKind::Uplifter
                | DrumKind::Downlifter
                | DrumKind::SubDrop
                | DrumKind::Impact
        )
    {
        v.active = false;
    }
    v.t += 1;
    s
}
