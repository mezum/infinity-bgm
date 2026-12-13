//! 音源: 減算式シンセ (polyBLEP オシレータ / ユニゾン / ADSR / SVF / LFO / グライド / アルペジオ) と合成ドラム。

use crate::render::{CTRL, Ctx};
use crate::score::Instrument;
use crate::score::midi_to_hz;
use ibgm_sdk::{Instrument as InstrumentRt, MAX_BLOCK, Osc, OscIn, OscKind, Param};
use serde::{Deserialize, Serialize, Serializer};
use std::f32::consts::{PI, TAU};

// エフェクトと共有する部品 (ibgm-dsp)
pub use ibgm_dsp::{FilterMode, LfoWave, Svf};
pub(crate) use ibgm_dsp::{Lfo, rand};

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

impl Wave {
    /// 譜面の名前 (= 登録簿のオシレータの名前)
    pub fn name(self) -> &'static str {
        match self {
            Wave::Sine => "sine",
            Wave::Saw => "saw",
            Wave::Square => "square",
            Wave::Pulse => "pulse",
            Wave::Triangle => "triangle",
            Wave::Noise => "noise",
            Wave::Lfsr => "lfsr",
            Wave::Fm => "fm",
            Wave::Ks => "ks",
            Wave::Tri4 => "tri4",
        }
    }

    /// osc2・サブに使える (位相だけで決まる波形)。それ以外を osc2・サブに書くと無音 (従来どおり)
    fn phase_only(self) -> bool {
        !matches!(self, Wave::Noise | Wave::Lfsr | Wave::Fm | Wave::Ks)
    }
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
    /// 音量エンベロープの decay の長さ (オクターブ: decay × 2^(depth × 入力))。keytrack で低音ほど長く
    Decay,
    /// ユニゾンのデチューン幅 (detune × (1 + depth × 入力) 倍、0 未満は 0)。env2 で発音の頭だけ広げる
    Detune,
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
    HouseFmBass,
    TranceRollingBass,
    TrancePluck,
    TranceGate,
    TranceLead,
    BigroomLead,
    BigroomPluck,
    BigroomGrowl,
    EuroBrass,
    /// オーケストラヒット (どのジャンルでも使える共通の音色。旧名 `euro_orch_hit` でも読める)
    #[serde(alias = "euro_orch_hit")]
    OrchHit,
    EuroBass,
    EuroLead,
    EuroHyperSaw,
    EuroThickLead,
    EuroPiano,
    ChipTri,
    ChipPulse12,
    ChipPwmLead,
    ChipPwmSweep,
    ChipDutyCycle,
    TechnoBass,
    TechnoAcid,
    TechnoStab,
    TechnoDrone,
    TechnoPluck,
    TechnoLead,
    TechnoKeys,
    TechnoVox,
    DeepKeys,
    DeepStab,
    DeepSubBass,
    DeepRollBass,
    DeepPad,
    DubWobble,
    DubSub,
    DubPad,
    DubLead,
    DubKeys,
    DubReese,
    DubSiren,
    SynthBass,
    SynthPad,
    SynthBrass,
    SynthArp,
    SynthLead,
    SynthKeys,
    DiscoBass,
    DiscoStrings,
    DiscoClav,
    DiscoKeys,
    DiscoGtr,
    DiscoVox,
    /// 候補が 1 つだった役割の追加 (docs/sound_design.md「プリセットの追加 (候補が 1〜2 個の役割)」)
    SynthSawBass,
    SynthPolyPad,
    SynthSquareLead,
    DeepStringPad,
    TechnoPulseDrone,
    TechnoFmPluck,
    DubBellKeys,
    /// 以下は楽器系 (鍵盤・ストリングス・ギター)
    Rhodes,
    Wurli,
    GrandPiano,
    SoftPiano,
    StringStac,
    StringLegato,
    StringPizz,
    StringTrem,
    GtrPower,
    GtrMute,
    GtrLead,
    GtrClean,
    /// 上物の候補の追加 (docs/sound_design.md「上物の音色の候補」)
    SynthPolyStab,
    DiscoSynthStab,
    TechnoPercStab,
    DeepChordStab,
    DubAirPad,
    /// サイケデリックトランス (docs/sound_design.md「サイケデリックトランス」)
    PsyBass,
    PsyAcid,
    PsyFm,
    PsyLead,
    PsyZap,
    /// 保存先の plugins/ から読んだプリセット (`作者/名前`。docs/plugins.md 4.1.9)
    #[serde(skip)]
    Data(&'static str),
}

/// `preset:` の値。組み込みの名前 (別名を含む) か、読み込んだデータのプリセットの名前
#[doc(hidden)]
pub struct PresetName(Preset);

impl PresetName {
    /// 引いたプリセット (作曲のデータのジャンルの表から使う)
    pub fn get(&self) -> Preset {
        self.0
    }
}

impl<'de> Deserialize<'de> for PresetName {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::{Error, IntoDeserializer};
        let name = String::deserialize(d)?;
        let builtin: Result<Preset, serde::de::value::Error> =
            Preset::deserialize(name.as_str().into_deserializer());
        match builtin {
            Ok(p) => Ok(PresetName(p)),
            Err(e) => match crate::plugins::preset(&name) {
                Some((n, _)) => Ok(PresetName(Preset::Data(n))),
                None if name.contains('/') => Err(D::Error::custom(format!(
                    "プリセット '{name}' がありません (保存先の plugins/ のデータのプリセット)"
                ))),
                None => Err(D::Error::custom(e)),
            },
        }
    }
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
    bool,
    Vec<i32>
);

impl Field for Option<Preset> {
    type Patch = Option<PresetName>;
    fn apply(&mut self, p: Self::Patch) {
        *self = p.map(|x| x.0);
    }
    fn ser_diff<S: Serializer>(&self, _: &Self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Some(Preset::Data(n)) => s.serialize_some(n),
            _ => self.serialize(s),
        }
    }
}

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
        /// デチューンの配分 (1 = 等間隔。1 より大きいと内側のボイスが中央に寄る (JP-8000 の Super Saw は 1.45 程度))
        detune_shape: f32 = 1.0,
        /// ユニゾンのステレオ広がり (0〜1)
        spread: f32 = 0.8,
        /// 1 オクターブ下のサブオシレータの音量
        sub: f32 = 0.0,
        /// サブオシレータの波形 (sine 以外にすると 200 Hz〜1 kHz の胴が出る。Virus の HyperSub は square)
        sub_wave: Wave = Wave::Sine,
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
        /// ノイズの減衰 (秒、-35 dB まで)。0 なら一定 (従来)。ハンマーやピックの打撃音
        noise_decay: f32 = 0.0,
        /// noise_decay で減衰したあとに残るノイズの割合 (0〜1)。アタックの息と持続音のざらつきを 1 つのノイズで出す
        noise_floor: f32 = 0.0,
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
        let mut v = Preset::base(p.preset.as_ref().and_then(|x| x.as_ref()).map(|x| x.0));
        v.apply(p);
        Ok(v)
    }
}

fn route(s: &mut SynthParams, src: ModSrc, dst: ModDst, depth: f32) {
    s.mods.push(ModRoute { src, dst, depth });
}

impl Preset {
    /// プリセットの値 (preset フィールド自体は None。書き出し時の差分の基準になる)
    pub fn base(p: Option<Preset>) -> SynthParams {
        let mut s = SynthParams::default();
        let Some(p) = p else { return s };
        if let Preset::Data(n) = p {
            return crate::plugins::preset(n).map_or(s, |(_, v)| v.clone());
        }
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
                    decay: 0.5,
                    sustain: 0.0,
                    release: 1.0,
                };
                s.mods.push(ModRoute {
                    src: ModSrc::Env2,
                    dst: ModDst::Fm,
                    depth: 3.0,
                });
                // 耳に痛い高音を抑える (docs/sound_design.md「ベル系の高音」): 比 3.5 の側帯波は 20 倍音近くまで
                // 伸びるので、変調の減衰を 1.5 → 0.5 秒に縮め (高い倍音ほど早く消える本物の鐘に近い)、高い音ほど変調を
                // 浅くし (C4 から 1 オクターブごとに −0.8)、ローパス 3 kHz で 4 kHz より上を削る。頭の 60 ms だけ
                // 1 オクターブ開いてアタックのきらめきを残す
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 2500.0, 0.1, 1.0, 0.05);
                route(&mut s, ModSrc::Keytrack, ModDst::Fm, -1.0);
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
                // 高い音域 (pad2 の C6 前後) で鐘の倍音が耳に痛くならないよう、高い音ほど変調を浅くする
                // (C4 から 1 オクターブごとに −0.25。docs/sound_design.md「ベル系の高音」)。フィルタは足さない
                // (主役の pad になったときのカットオフのオートメーションが効き始めて音が変わるため)
                route(&mut s, ModSrc::Keytrack, ModDst::Fm, -0.25);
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
            Preset::HouseFmBass => {
                // FM ベース (DX100 "Solid Bass" / TX81Z "Lately Bass" 風): 比 1 の FM の変調指数を発音の頭だけ深くして
                // (ベロシティでも) 「ポコッ」と弾き、すぐ丸いサインの胴に戻す。短い減衰と低い持続で歯切れ良く
                (s.osc, s.fm_ratio, s.fm_index, s.sub) = (Wave::Fm, 1.0, 0.35, 0.25);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (1, 0.001, 0.22, 0.3, 0.04);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 2800.0, 0.1);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.08,
                    sustain: 0.0,
                    release: 0.05,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 3.0);
                route(&mut s, ModSrc::Velocity, ModDst::Fm, 1.2);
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
            Preset::OrchHit => {
                // オーケストラヒット (Fairlight CMI の ORCH5 風。docs/sound_design.md「オーケストラヒット」): 弦・金管・打楽器が
                // 同時に鳴る 1 発。弦 = saw × 5 を広めにデチューン、金管 = 同じ高さの細いパルス (鼻にかかった倍音)、
                // 低弦・ティンパニの胴 = 1 オクターブ下の saw、打楽器 = 頭 40 ms のノイズの打撃。フィルタは頭だけ開いて
                // すぐ閉じる (金管の「パッ」、4 kHz より上は出しすぎない)。速い減衰 (D 300 ms・S 0) と、頭が 0.5 半音高く
                // 200 ms で落ちるピッチ (サンプラーで低く移調した録音の打撃の揺れ)。和音を 2 オクターブ半に重ねて使う。
                // 8 bit の粗さはチェーンの crush で足す
                (s.unison, s.detune, s.spread, s.uni_mix) = (5, 0.16, 0.8, 0.8);
                (s.sub, s.sub_wave) = (0.55, Wave::Saw);
                (s.osc2, s.osc2_level, s.osc2_pitch, s.duty) = (Wave::Pulse, 0.35, 0.0, 0.25);
                (s.noise, s.noise_decay) = (0.5, 0.04);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (12, 0.001, 0.3, 0.0, 0.08);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1600.0, 0.15, 1.8, 0.08);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.2,
                    sustain: 0.0,
                    release: 0.05,
                };
                route(&mut s, ModSrc::Env2, ModDst::Pitch, 0.5);
                route(&mut s, ModSrc::Env2, ModDst::Detune, 0.8);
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
            Preset::EuroThickLead => {
                // ユーロビートの厚いリード (docs/sound_design.md「ユーロビートのリード」): saw × 9 を JP-8000 風の
                // 内側に寄った配分でデチューン (中央を残す mix) + 1 オクターブ下の saw (胴) + 1 オクターブ上の矩形波 (輝き)。
                // 発音の頭だけピッチを 1 オクターブ上から落としデチューンを広げ (抜け)、ノイズは頭の息 + 薄い持続
                (s.unison, s.detune, s.detune_shape) = (9, 0.2, 1.45);
                (s.spread, s.uni_mix) = (0.9, 0.75);
                (s.sub, s.sub_wave) = (0.45, Wave::Saw);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.22, 12.0);
                (s.noise, s.noise_decay, s.noise_floor) = (0.14, 0.03, 0.3);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.001, 0.2, 0.75, 0.06);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 5500.0, 0.1, 1.0, 0.1);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.03,
                    sustain: 0.0,
                    release: 0.03,
                };
                route(&mut s, ModSrc::Env2, ModDst::Pitch, 12.0);
                route(&mut s, ModSrc::Env2, ModDst::Detune, 1.5);
                vib(&mut s, 5.5, 0.3, 0.12);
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
                // 高い音の頭が耳に痛くならないよう、高い音ほど変調を浅くし (C4 から 1 オクターブごとに −0.5)、
                // 6 kHz のローパスを掛ける (docs/sound_design.md「ベル系の高音」)
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 6000.0, 0.1);
                route(&mut s, ModSrc::Keytrack, ModDst::Fm, -0.5);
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
            // --- 鍵盤 (docs/sound_design.md「楽器系の音源」) ---
            Preset::Rhodes => {
                // Rhodes 風: サインの胴 + 比 14 の FM で頭だけ鳴る柔らかいトーンバーの鐘 (13 / 15 倍音)。
                // 強く弾くほど鐘が明るい。高音は変調を減らして折り返しを避け、減衰も短く
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 14.0, 0.0);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.12, 12.0);
                (s.attack, s.decay, s.sustain, s.release) = (0.002, 2.5, 0.12, 0.35);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.18,
                    sustain: 0.0,
                    release: 0.1,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 0.8);
                route(&mut s, ModSrc::Velocity, ModDst::Fm, 0.5);
                route(&mut s, ModSrc::Keytrack, ModDst::Fm, -0.3);
                route(&mut s, ModSrc::Keytrack, ModDst::Decay, -0.4);
                route(&mut s, ModSrc::Keytrack, ModDst::Pan, 0.1);
            }
            Preset::Wurli => {
                // Wurlitzer 風: FM (比 1) を深めに残したリードっぽい倍音 + 同じ高さの矩形波を少し (リードの鳴り)。
                // ベロシティで頭が吠える。歪みとトレモロはチェーン (drive / tremolo) で
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 1.0, 1.1);
                (s.osc2, s.osc2_level) = (Wave::Square, 0.1);
                (s.attack, s.decay, s.sustain, s.release) = (0.002, 1.4, 0.3, 0.2);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 3800.0, 0.1);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.3,
                    sustain: 0.0,
                    release: 0.1,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 1.2);
                route(&mut s, ModSrc::Velocity, ModDst::Fm, 0.8);
                route(&mut s, ModSrc::Keytrack, ModDst::Decay, -0.3);
            }
            Preset::GrandPiano | Preset::SoftPiano => {
                // グランドピアノ風: saw × 3 (2) をわずかにずらした複数弦 + 少し高い (伸びた) 1 オクターブ上のサイン
                // (インハーモニシティ風のうなり) + ハンマーのノイズ (25 ms で消える)。フィルタエンベロープで頭の高次倍音を
                // 速く減衰させ、高い音・強い音ほど明るく、低い音ほど長く鳴る (keytrack → decay)。低音が左・高音が右 (keytrack → pan)
                let soft = p == Preset::SoftPiano;
                (s.unison, s.detune, s.spread) = if soft {
                    (2, 0.025, 0.5)
                } else {
                    (3, 0.03, 0.4)
                };
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.22, 12.06);
                (s.noise, s.noise_decay) = if soft { (0.12, 0.02) } else { (0.3, 0.025) };
                s.voices = 10;
                (s.attack, s.decay, s.sustain, s.release) =
                    (0.001, if soft { 4.5 } else { 3.5 }, 0.0, 0.3);
                (f.mode, f.cutoff, f.reso, f.env) = if soft {
                    (FilterMode::Lp, 700.0, 0.05, 2.2)
                } else {
                    (FilterMode::Lp, 1100.0, 0.05, 2.8)
                };
                (f.attack, f.decay, f.sustain, f.release) =
                    (0.001, if soft { 0.7 } else { 0.5 }, 0.0, 0.3);
                route(&mut s, ModSrc::Keytrack, ModDst::Cutoff, 0.9);
                route(
                    &mut s,
                    ModSrc::Velocity,
                    ModDst::Cutoff,
                    if soft { 1.2 } else { 1.0 },
                );
                route(&mut s, ModSrc::Keytrack, ModDst::Decay, -0.6);
                // 奏者から見た配置: 低音が左、高音が右 (C2 で -0.3、C6 で +0.3)
                route(&mut s, ModSrc::Keytrack, ModDst::Pan, 0.15);
            }
            // --- ストリングス ---
            Preset::StringStac => {
                // スタッカート / スピッカート: saw × 4、速いアタックと短い減衰、弓の擦れ (ノイズ) を頭に少し
                (s.unison, s.detune, s.spread) = (4, 0.1, 0.8);
                (s.noise, s.noise_decay) = (0.05, 0.04);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.004, 0.14, 0.0, 0.08);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 2600.0, 0.1, 1.2, 0.08);
                route(&mut s, ModSrc::Velocity, ModDst::Cutoff, 0.6);
            }
            Preset::StringLegato => {
                // セクションのレガート: saw × 5、string_pad より速いアタックと明るさ、遅れて掛かる深めのビブラート
                // (ソロは unison: 1 で)
                (s.unison, s.detune, s.spread) = (5, 0.09, 0.9);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.12, 1.0, 0.9, 0.35);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 3800.0, 0.1);
                vib(&mut s, 5.2, 0.45, 0.15);
            }
            Preset::StringPizz => {
                // ピチカート: 撥弦 (KS) を強めにダンピングして短く減衰させ、ローパスで胴の丸さ
                (s.osc, s.ks_damp) = (Wave::Ks, 0.45);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.001, 0.45, 0.0, 0.1);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 3000.0, 0.1);
            }
            Preset::StringTrem => {
                // トレモロ (弓の速い往復): saw × 4 の持続音の音量を 12.5 Hz の三角波で揺らす
                (s.unison, s.detune, s.spread) = (4, 0.1, 0.9);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.15, 1.0, 0.9, 0.3);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 3200.0, 0.1);
                s.lfo2 = LfoParams {
                    rate: 12.5,
                    wave: LfoWave::Triangle,
                    ..Default::default()
                };
                route(&mut s, ModSrc::Lfo2, ModDst::Amp, 0.45);
            }
            // --- エレキギター (KS の弦 + ピックのノイズ。歪みとキャビネットはチェーンで) ---
            Preset::GtrPower => {
                // 歪ませる前提のパワーコード: 明るく長く鳴る弦、歪みの前で 4.5 kHz 以上を落とす (折り返し対策)
                (s.osc, s.ks_damp) = (Wave::Ks, 0.2);
                (s.noise, s.noise_decay) = (0.25, 0.015);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.001, 1.0, 1.0, 0.08);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 6000.0, 0.1);
            }
            Preset::GtrMute => {
                // パームミュートの刻み: 強いダンピング・短い減衰・ローパス 1.8 kHz + 1 オクターブ下のサイン (胴鳴りの「ズン」)
                (s.osc, s.ks_damp, s.sub) = (Wave::Ks, 0.6, 0.35);
                (s.noise, s.noise_decay) = (0.2, 0.008);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.001, 0.18, 0.0, 0.04);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 1800.0, 0.1);
            }
            Preset::GtrLead => {
                // リード: モノ (タイでレガート、グライドでスライド)、サステインの長い弦 + ディレイビブラート
                (s.osc, s.ks_damp) = (Wave::Ks, 0.15);
                (s.noise, s.noise_decay) = (0.15, 0.01);
                (s.voices, s.glide, s.attack, s.decay, s.sustain, s.release) =
                    (1, 0.05, 0.002, 1.0, 1.0, 0.15);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 4000.0, 0.1);
                vib(&mut s, 5.5, 0.3, 0.3);
            }
            Preset::GtrClean => {
                // クリーンのカッティング / アルペジオ: 中くらいのダンピング、1.2 秒で減衰 (コーラスはチェーンで)
                (s.osc, s.ks_damp) = (Wave::Ks, 0.35);
                (s.noise, s.noise_decay) = (0.12, 0.006);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.001, 1.2, 0.0, 0.15);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 6000.0, 0.1);
            }
            // --- テクノ (docs/sound_design.md「テクノ」) ---
            Preset::TechnoBass => {
                // 裏打ち / ローリングのベース: saw + サイン (サブ)、低いローパスを短いエンベロープで弾く
                (s.sub, s.voices) = (0.55, 1);
                (s.attack, s.decay, s.sustain, s.release) = (0.002, 0.14, 0.35, 0.04);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 260.0, 0.35, 1.6, 0.11);
                route(&mut s, ModSrc::Velocity, ModDst::Cutoff, 0.7);
            }
            Preset::TechnoAcid => {
                // 303 風 (acid と別の値): レゾナンスはやや控えめ、エンベロープは深く短い。スライドは glide
                (s.voices, s.glide) = (1, 0.05);
                (s.attack, s.decay, s.sustain, s.release) = (0.002, 0.22, 0.45, 0.05);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 300.0, 0.72, 3.0, 0.2);
                route(&mut s, ModSrc::Velocity, ModDst::Cutoff, 1.2);
            }
            Preset::TechnoStab => {
                // 短いマイナーコードのヒット (ダブテクノ風): saw × 2 + 1 オクターブ上の矩形波を薄く、ローパスを一瞬開く
                (s.unison, s.detune, s.spread) = (2, 0.07, 0.5);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.15, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (9, 0.001, 0.18, 0.0, 0.12);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) = (FilterMode::Lp, 950.0, 0.3, 1.5, 0.1);
            }
            Preset::TechnoDrone => {
                // 暗いドローン / パッド: saw × 3 + ノイズの床、低めのローパスを 16 拍の LFO でゆっくり揺らす
                (s.unison, s.detune, s.spread) = (3, 0.12, 0.8);
                (s.noise, s.noise_floor, s.noise_decay) = (0.05, 1.0, 0.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.8, 1.0, 0.9, 1.2);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 700.0, 0.25);
                (f.lfo_depth, f.lfo_period) = (0.6, 16.0);
            }
            Preset::TechnoPluck => {
                // アルペジオのプラック: saw + 1 オクターブ上の三角波、短い減衰
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Triangle, 0.5, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.001, 0.18, 0.0, 0.12);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1400.0, 0.25, 2.0, 0.1);
            }
            Preset::TechnoLead => {
                // 短いモチーフのリード: 細いパルス × 2 の薄いデチューン、中域のローパス
                (s.osc, s.duty) = (Wave::Pulse, 0.4);
                (s.unison, s.detune, s.spread) = (2, 0.05, 0.4);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (2, 0.002, 0.3, 0.35, 0.15);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 2200.0, 0.2, 1.2, 0.15);
            }
            Preset::TechnoKeys => {
                // 鍵盤 (ブレイクの主題): 比 2 の FM の柔らかいベル + 減衰の長い胴
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 2.0, 0.5);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.002, 1.0, 0.15, 0.45);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.3,
                    sustain: 0.0,
                    release: 0.1,
                };
                (f.mode, f.cutoff) = (FilterMode::Lp, 4500.0);
                route(&mut s, ModSrc::Env2, ModDst::Fm, 1.5);
            }
            Preset::TechnoVox => {
                // ビルドのロングトーン: 三角波 + わずかにずらした saw とノイズの息、ゆっくり立ち上がる
                s.osc = Wave::Triangle;
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.25, 0.08);
                (s.noise, s.noise_floor) = (0.03, 1.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.08, 0.5, 0.85, 0.4);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 2500.0, 0.15);
            }
            // --- ディープハウス (docs/sound_design.md「ディープハウス」) ---
            Preset::DeepKeys => {
                // エレピ風 (rhodes と別の値): サインの胴 + 比 14 の FM の鐘を弱く短く (柔らかいトーンバー) +
                // 1 オクターブ上のサインを薄く。減衰は長め、低い音ほど長く。トレモロはチェーンで
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 14.0, 0.0);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.08, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.003, 2.2, 0.2, 0.4);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 3200.0, 0.05);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.12,
                    sustain: 0.0,
                    release: 0.1,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 0.45);
                route(&mut s, ModSrc::Velocity, ModDst::Fm, 0.3);
                route(&mut s, ModSrc::Keytrack, ModDst::Fm, -0.2);
                route(&mut s, ModSrc::Keytrack, ModDst::Decay, -0.4);
            }
            Preset::DeepStab => {
                // オルガン寄りのコードスタブ: サイン + 1 オクターブ上の矩形波を薄く + ノイズのクリック、
                // ローパス 1.1 kHz、減衰 0.25 秒 (付点 8 分のディレイで飛ばす前提)
                (s.osc, s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, Wave::Square, 0.2, 12.0);
                (s.noise, s.noise_decay) = (0.1, 0.005);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (10, 0.002, 0.25, 0.0, 0.12);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1100.0, 0.1, 0.8, 0.06);
            }
            Preset::DeepSubBass => {
                // 丸いサブ寄りのベース: 三角波 + サイン (サブ)、ローパス 300 Hz。モノのレガート (グライド 30 ms)
                (s.osc, s.sub, s.voices, s.glide) = (Wave::Triangle, 0.6, 1, 0.03);
                (s.attack, s.decay, s.sustain, s.release) = (0.005, 0.3, 0.8, 0.08);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 300.0, 0.1);
            }
            Preset::DeepRollBass => {
                // テックハウスのローリングベース: saw、ローパス 300 Hz・レゾナンス 0.3、リリース 0.15 秒。
                // 頭だけ 1 半音下からしゃくる (ピッチベンドの代わり)
                (s.sub, s.voices) = (0.4, 1);
                (s.attack, s.decay, s.sustain, s.release) = (0.002, 0.16, 0.45, 0.15);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 300.0, 0.3, 1.0, 0.08);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.04,
                    sustain: 0.0,
                    release: 0.02,
                };
                route(&mut s, ModSrc::Env2, ModDst::Pitch, -1.0);
            }
            Preset::DeepPad => {
                // 暗いパッド: saw × 4、ローパス 400 Hz、立ち上がり 1 秒、フィルタの LFO は 16 拍
                (s.unison, s.detune, s.spread) = (4, 0.1, 0.8);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 1.0, 1.5, 0.9, 1.5);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 400.0, 0.15);
                (f.lfo_depth, f.lfo_period) = (0.5, 16.0);
            }
            // --- ダブステップ (docs/sound_design.md「ダブステップ」) ---
            Preset::DubWobble => {
                // ウォブルベース: saw × 2 (狭いデチューン・少し左右へ) + 1 オクターブ下の矩形波を、レゾナンスの強い
                // ローパス (280 Hz) に入れ、テンポ同期のフィルタの LFO (既定 8 分、深さ 2.6 oct) で開閉する。
                // 最低域はサブ (dub_sub) が持つので sub は無し。モノのレガート
                (s.unison, s.detune, s.spread) = (2, 0.08, 0.8);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.5, -12.0);
                (s.voices, s.glide, s.attack, s.decay, s.sustain, s.release) =
                    (1, 0.03, 0.004, 0.3, 0.9, 0.08);
                // レゾナンスは強め (0.6): 開閉のたびに山が 200 Hz〜2 kHz を通り「うなり」が聞こえる
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 280.0, 0.6);
                (f.lfo_depth, f.lfo_period) = (2.6, 0.5);
            }
            Preset::DubSub => {
                // サブベース: サインに 2 倍音をわずかに (小さいスピーカーでも高さが分かる)、モノのレガート
                (s.osc, s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, Wave::Sine, 0.12, 12.0);
                (s.voices, s.glide, s.attack, s.decay, s.sustain, s.release) =
                    (1, 0.03, 0.006, 0.3, 1.0, 0.1);
            }
            Preset::DubPad => {
                // 柔らかいパッド: saw × 4 を広く、ローパス 1.5 kHz、立ち上がり 0.6 秒、フィルタの LFO は 8 拍
                (s.unison, s.detune, s.spread) = (4, 0.12, 0.9);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.6, 1.2, 0.85, 1.2);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 1500.0, 0.1);
                (f.lfo_depth, f.lfo_period) = (0.3, 8.0);
            }
            Preset::DubLead => {
                // メロディック・ダブステップのリード: saw × 3 の狭いデチューン + 三角波 1 オクターブ下、ローパス 2.4 kHz、
                // 頭だけ少し明るく、遅いビブラート (歌うように)。ハモリを重ねられるよう 3 ボイス
                (s.unison, s.detune, s.spread) = (3, 0.1, 0.5);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Triangle, 0.4, -12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (3, 0.01, 0.4, 0.7, 0.25);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 2400.0, 0.15, 0.8, 0.2);
                s.lfo1 = LfoParams {
                    rate: 5.0,
                    delay: 0.3,
                    ..Default::default()
                };
                route(&mut s, ModSrc::Lfo1, ModDst::Pitch, 0.12);
            }
            Preset::DubKeys => {
                // 柔らかい鍵盤 (イントロ・落ちサビの主題): 三角波 + サインの胴、比 3 の FM を頭だけ弱く。減衰は長め
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 3.0, 0.0);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Triangle, 0.5, 0.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.004, 1.6, 0.15, 0.5);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 2600.0, 0.05);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.15,
                    sustain: 0.0,
                    release: 0.1,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 0.35);
                route(&mut s, ModSrc::Keytrack, ModDst::Decay, -0.3);
            }
            Preset::DubReese => {
                // リースベース (ジャングル・ドラムンベース由来): saw × 3 を広めにデチューンしてうなりを出し、ローパス 420 Hz。
                // 遅い LFO (約 7 秒) でカットオフを ±0.5 oct ゆっくり動かす。フィルタの LFO (ウォブル) も dub_wobble と同じに
                // 掛けられる。最低域はサブが持つ。広がりは狭く (モノラル互換)。モノのレガート
                (s.unison, s.detune, s.spread) = (3, 0.3, 0.35);
                (s.voices, s.glide, s.attack, s.decay, s.sustain, s.release) =
                    (1, 0.04, 0.006, 0.3, 0.95, 0.1);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 420.0, 0.35);
                (f.lfo_depth, f.lfo_period) = (2.0, 0.5);
                s.lfo2 = LfoParams {
                    rate: 0.15,
                    wave: LfoWave::Triangle,
                    ..Default::default()
                };
                route(&mut s, ModSrc::Lfo2, ModDst::Cutoff, 0.5);
            }
            Preset::DubSiren => {
                // ダブサイレン: 矩形波 + 1 オクターブ上のサインを、三角波の LFO (1 拍同期) で ±5 半音上下させる。
                // ローパス 1.8 kHz で角を落とす (チェーンの深いディレイで飛ばす前提)
                (s.osc, s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, Wave::Sine, 0.4, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (1, 0.02, 0.5, 0.8, 0.3);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 1800.0, 0.15);
                s.lfo1 = LfoParams {
                    sync: 1.0,
                    wave: LfoWave::Triangle,
                    ..Default::default()
                };
                route(&mut s, ModSrc::Lfo1, ModDst::Pitch, 5.0);
            }
            // --- シンセウェーブ (docs/sound_design.md「シンセウェーブ」) ---
            Preset::SynthBass => {
                // アナログのシーケンスベース: saw + 1 オクターブ下の矩形波 (サブ)、ローパス 700 Hz に 1 オクターブの
                // フィルタエンベロープ (80 ms) で「ブッ」と頭を立てる。16 分の連打で切れるよう短め (D 0.1 S 0.6)。モノ
                (s.sub, s.sub_wave, s.voices) = (0.5, Wave::Square, 1);
                (s.attack, s.decay, s.sustain, s.release) = (0.002, 0.1, 0.6, 0.05);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 700.0, 0.25, 1.0, 0.08);
            }
            Preset::SynthPad => {
                // Juno 風のパッド: saw × 4 (デチューン 0.12) + 薄い矩形波、ローパス 2 kHz、立ち上がり 0.3 秒。
                // 広がりはチェーンのコーラス (Juno のコーラス) で付ける
                (s.unison, s.detune, s.spread) = (4, 0.12, 0.7);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.25, 0.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.3, 1.0, 0.85, 0.9);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 2000.0, 0.1);
            }
            Preset::SynthBrass => {
                // ポリシンセのブラス (OB 風): saw × 2 + パルス 0.35、フィルタが 60 ms かけて開いて少し閉じる。
                // euro_brass (40 ms・saw × 3 + saw) より遅く柔らかい
                (s.unison, s.detune, s.spread) = (2, 0.09, 0.6);
                (s.osc2, s.osc2_level, s.osc2_pitch, s.duty) = (Wave::Pulse, 0.45, 0.0, 0.35);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.02, 0.35, 0.6, 0.18);
                (f.mode, f.cutoff, f.reso, f.env) = (FilterMode::Lp, 800.0, 0.12, 2.0);
                (f.attack, f.decay, f.sustain, f.release) = (0.06, 0.3, 0.4, 0.15);
            }
            Preset::SynthArp => {
                // アルペジオのプラック: パルス 0.3、減衰 0.15 秒、フィルタを頭だけ開く (ディレイで飛ばす前提)
                (s.osc, s.duty) = (Wave::Pulse, 0.3);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.002, 0.15, 0.0, 0.1);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1600.0, 0.2, 1.2, 0.07);
            }
            Preset::SynthLead => {
                // アナログのリード: saw + わずかにずらした矩形波 (osc2 +0.08 半音のうなり)、ローパス 3 kHz、
                // モノのグライド 60 ms、遅れて掛かるビブラート (5 Hz ±0.25 半音、0.3 秒後)
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.5, 0.08);
                (s.voices, s.glide, s.attack, s.decay, s.sustain, s.release) =
                    (1, 0.06, 0.008, 0.4, 0.75, 0.2);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 3000.0, 0.15, 0.5, 0.15);
                s.lfo1 = LfoParams {
                    rate: 5.0,
                    delay: 0.3,
                    ..Default::default()
                };
                route(&mut s, ModSrc::Lfo1, ModDst::Pitch, 0.25);
            }
            Preset::SynthKeys => {
                // DX7 風のエレピ (「ガラス」の音): FM 比 14 の鐘を頭だけ + 比 1 の胴。rhodes・fm_epiano より硬く明るい。
                // 鐘の高い側帯波は高い音ほど浅く、ローパス 4 kHz で刺さらせない
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 14.0, 0.0);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.35, 0.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.002, 1.4, 0.2, 0.4);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 4000.0, 0.05);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.08,
                    sustain: 0.0,
                    release: 0.05,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 0.6);
                route(&mut s, ModSrc::Keytrack, ModDst::Fm, -0.3);
                route(&mut s, ModSrc::Keytrack, ModDst::Decay, -0.3);
            }
            // --- ニューディスコ (docs/sound_design.md「ニューディスコ」) ---
            Preset::DiscoBass => {
                // ファンクのベース: 矩形波 + 薄い saw + サインのサブ、ローパス 450 Hz に 2 オクターブのフィルタエンベロープ
                // (0.1 秒で閉じる) で「ボン」と弾く。頭に短いノイズ (スラップ風のアタック)。オクターブの跳躍が滲まないよう
                // グライド無しのモノ
                (s.osc, s.duty, s.osc2, s.osc2_level, s.sub) =
                    (Wave::Pulse, 0.5, Wave::Saw, 0.3, 0.35);
                (s.noise, s.noise_decay) = (0.08, 0.012);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (1, 0.002, 0.18, 0.5, 0.06);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) = (FilterMode::Lp, 450.0, 0.3, 2.0, 0.1);
            }
            Preset::DiscoStrings => {
                // ストリングスマシン風: saw × 4 (デチューン 0.1) を広く、ローパス 2.8 kHz、立ち上がり 0.25 秒、
                // 遅れて掛かる浅いビブラート (白玉で揺れる)
                (s.unison, s.detune, s.spread) = (4, 0.1, 0.8);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.25, 1.0, 0.85, 0.6);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 2800.0, 0.1);
                vib(&mut s, 5.5, 0.4, 0.08);
            }
            Preset::DiscoClav => {
                // クラビ風: 細いパルス (0.25) の短い減衰、フィルタエンベロープで頭をはじく (レゾナンスで「ペチッ」)
                (s.osc, s.duty) = (Wave::Pulse, 0.25);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.001, 0.25, 0.1, 0.08);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1500.0, 0.3, 2.0, 0.06);
            }
            Preset::DiscoKeys => {
                // エレピ (ディスコの鍵盤): 比 1 の FM + 三角波の胴。頭だけ変調を深く (打鍵の「コン」)、強く弾くほど明るい。
                // rhodes・deep_keys・synth_keys より柔らかく、ローパス 3.2 kHz
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 1.0, 0.5);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Triangle, 0.3, 0.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.002, 1.2, 0.3, 0.35);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 3200.0, 0.05);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.3,
                    sustain: 0.0,
                    release: 0.2,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 1.2);
                route(&mut s, ModSrc::Velocity, ModDst::Fm, 0.8);
            }
            Preset::DiscoGtr => {
                // カッティングのギター: 撥弦 (ks、明るく長く鳴る弦) + ピックのノイズを、レゾナンスの強いローパス 1.5 kHz に
                // 通し、1 拍周期の LFO でカットオフを ±1 oct 動かす (オートワウ。バンドパスは音量が出なかった)。音の短さは
                // 譜面の 16 分の音価とリリース 50 ms で切る。
                // ミュートの刻みは弱いベロシティで (チェーンで鳴らし分ける)
                (s.osc, s.ks_damp) = (Wave::Ks, 0.05);
                (s.noise, s.noise_decay) = (0.12, 0.006);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.001, 0.4, 0.35, 0.05);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 1500.0, 0.6);
                (f.lfo_depth, f.lfo_period) = (1.0, 1.0);
            }
            Preset::DiscoVox => {
                // ボーカルチョップ風のリード: saw + わずかにずらした矩形波 (+0.1 半音のうなり) をレゾナンスの強い
                // ローパス 1.4 kHz (0.55) に通し、env2 でカットオフを頭だけ 1 oct 上げて「ワゥ」と言わせる (トークボックスの
                // 代用。バンドパスは高域の裾が残り、4 kHz より上が出すぎた)。短く切れる音で、サンプルを切り貼りした
                // チョップのように 3 声 (最後のドロップのハモリを重ねられる)
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.35, 0.1);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (3, 0.005, 0.2, 0.6, 0.08);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 1400.0, 0.55);
                s.env2 = EnvParams {
                    attack: 0.04,
                    decay: 0.15,
                    sustain: 0.0,
                    release: 0.1,
                };
                route(&mut s, ModSrc::Env2, ModDst::Cutoff, 1.0);
            }
            // --- 候補が 1 つだった役割の追加 (docs/sound_design.md「プリセットの追加」) ---
            Preset::SynthSawBass => {
                // シンセウェーブのプラックベース (synth_bass の別案): saw × 2 の薄いデチューン + サインのサブ、
                // レゾナンスのあるローパス 450 Hz を深いエンベロープ (120 ms) で弾く。サステインを低くして 8 分で跳ねる。モノ
                (s.unison, s.detune, s.spread) = (2, 0.06, 0.2);
                (s.sub, s.voices) = (0.45, 1);
                (s.attack, s.decay, s.sustain, s.release) = (0.002, 0.2, 0.3, 0.06);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 450.0, 0.35, 2.2, 0.12);
            }
            Preset::SynthPolyPad => {
                // シンセウェーブのポリパッド (synth_pad の別案、OB 風): saw × 2 + パルス 0.4、暗いローパス 900 Hz を
                // フィルタエンベロープで 1.2 秒かけて開き、持続は半分ほど開いたまま。立ち上がり 0.5 秒
                (s.unison, s.detune, s.spread) = (2, 0.1, 0.8);
                (s.osc2, s.osc2_level, s.osc2_pitch, s.duty) = (Wave::Pulse, 0.4, 0.0, 0.4);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.5, 1.2, 0.85, 1.0);
                (f.mode, f.cutoff, f.reso, f.env) = (FilterMode::Lp, 900.0, 0.15, 1.2);
                (f.attack, f.decay, f.sustain, f.release) = (1.2, 1.5, 0.6, 1.0);
            }
            Preset::SynthSquareLead => {
                // シンセウェーブの矩形波のリード (synth_lead の別案): パルス 0.45 + 1 オクターブ下の矩形波 (胴)、
                // ローパス 2.6 kHz、モノのグライド 40 ms、遅れて掛かるビブラート (5.5 Hz ±0.2 半音、0.35 秒後)
                (s.osc, s.duty) = (Wave::Pulse, 0.45);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.3, -12.0);
                (s.voices, s.glide, s.attack, s.decay, s.sustain, s.release) =
                    (1, 0.04, 0.006, 0.5, 0.7, 0.2);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 2600.0, 0.1, 0.4, 0.2);
                s.lfo1 = LfoParams {
                    rate: 5.5,
                    delay: 0.35,
                    ..Default::default()
                };
                route(&mut s, ModSrc::Lfo1, ModDst::Pitch, 0.2);
            }
            Preset::DeepStringPad => {
                // ディープハウスのストリングマシン風のパッド (deep_pad の別案): saw × 3 + 1 オクターブ上の saw を薄く、
                // ローパス 700 Hz、立ち上がり 0.7 秒、遅いビブラート (アンサンブルの揺れ)。フィルタの LFO は作曲が足す
                (s.unison, s.detune, s.spread) = (3, 0.08, 0.9);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.2, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.7, 1.5, 0.9, 1.3);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 700.0, 0.1);
                vib(&mut s, 4.5, 0.0, 0.08);
            }
            Preset::TechnoPulseDrone => {
                // テクノのパルスのドローン (techno_drone の別案): パルス 0.3 × 2 + サブの胴、レゾナンスのあるローパス
                // 600 Hz を 32 拍の LFO で深めに (0.8 oct) 開閉する。ノイズは無し (techno_drone より芯が細く硬い)
                (s.osc, s.duty) = (Wave::Pulse, 0.3);
                (s.unison, s.detune, s.spread) = (2, 0.08, 0.7);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 1.0, 1.0, 0.9, 1.2);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 600.0, 0.35);
                (f.lfo_depth, f.lfo_period) = (0.8, 32.0);
            }
            Preset::TechnoFmPluck => {
                // テクノの FM のプラック (techno_pluck の別案): 比 2 の FM を頭だけ深く (env2 60 ms) した金属的な粒、
                // ローパス 3 kHz、減衰 0.2 秒
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 2.0, 0.2);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.001, 0.2, 0.0, 0.1);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 3000.0, 0.1);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.06,
                    sustain: 0.0,
                    release: 0.05,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 2.0);
                route(&mut s, ModSrc::Keytrack, ModDst::Fm, -0.3);
            }
            Preset::DubBellKeys => {
                // ダブステップのベルの鍵盤 (dub_keys の別案): 比 4 の FM の鐘を頭 (env2 250 ms) で深くして長く残す
                // + 1 オクターブ上のサインを薄く、ローパス 2.4 kHz、減衰 2 秒。高い音ほど変調を浅く
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 4.0, 0.15);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.15, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.002, 2.0, 0.05, 0.6);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 2400.0, 0.05);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.25,
                    sustain: 0.0,
                    release: 0.1,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 0.8);
                route(&mut s, ModSrc::Keytrack, ModDst::Fm, -0.3);
                route(&mut s, ModSrc::Keytrack, ModDst::Decay, -0.3);
            }
            // --- 上物の候補の追加 (docs/sound_design.md「上物の音色の候補」) ---
            Preset::SynthPolyStab => {
                // シンセウェーブのポリシンセのスタブ (synth_brass の別案、Juno 風): saw × 3 だけ (パルス無し) を
                // ローパス 1.4 kHz + 速いフィルタエンベロープ (40 ms で閉じる) で頭だけ弾く。ブラスより細く乾いた刻み
                (s.unison, s.detune, s.spread) = (3, 0.07, 0.7);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.003, 0.25, 0.5, 0.12);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1400.0, 0.2, 1.6, 0.04);
            }
            Preset::DiscoSynthStab => {
                // ニューディスコのフレンチタッチのスタブ (disco_clav の別案): saw × 2 + 1 オクターブ下の矩形波を薄く、
                // レゾナンスのあるローパス 1 kHz を 120 ms のフィルタエンベロープで開いて閉じる。クラビより太く丸い
                (s.unison, s.detune, s.spread) = (2, 0.08, 0.6);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.25, -12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.002, 0.3, 0.2, 0.1);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1000.0, 0.35, 1.5, 0.12);
            }
            Preset::TechnoPercStab => {
                // テクノのパーカッシブなスタブ (techno_stab の別案): 比 1.41 (非整数) の FM を頭だけ深くした金属的な
                // 和音のヒット + 三角波の胴、ローパス 1.8 kHz、減衰 0.15 秒。saw のスタブより硬く鳴りが短い
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 1.41, 0.3);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Triangle, 0.4, 0.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (9, 0.001, 0.15, 0.0, 0.1);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 1800.0, 0.15);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.04,
                    sustain: 0.0,
                    release: 0.03,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 2.5);
            }
            Preset::DeepChordStab => {
                // ディープハウスのコードメモリー風のスタブ (deep_stab の別案、シカゴ / デトロイトの saw のコード):
                // saw × 2 の薄いデチューン、ローパス 800 Hz をフィルタエンベロープ (80 ms) で少し開く、減衰 0.3 秒。
                // サインのオルガン寄りのスタブより倍音が多いので、高域は開きすぎない
                (s.unison, s.detune, s.spread) = (2, 0.06, 0.5);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (10, 0.002, 0.3, 0.0, 0.15);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 800.0, 0.2, 1.0, 0.08);
            }
            Preset::DubAirPad => {
                // ダブステップの息のパッド (dub_pad の別案): 三角波 × 3 の広いデチューン + 1 オクターブ上のサインを薄く +
                // ノイズの床 (息)、ローパス 1.8 kHz、立ち上がり 0.9 秒。saw のパッドより柔らかく倍音が少ない
                s.osc = Wave::Triangle;
                (s.unison, s.detune, s.spread) = (3, 0.14, 0.9);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.2, 12.0);
                (s.noise, s.noise_floor) = (0.04, 1.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.9, 1.2, 0.9, 1.4);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 1800.0, 0.1);
            }
            // --- サイケデリックトランス (docs/sound_design.md「サイケデリックトランス」) ---
            Preset::PsyBass => {
                // キックの後に 16 分で転がるベース (KBBB): saw 1 本のモノ、低いローパスを頭だけ大きく開いて数十 ms で閉じる
                // プラック (減衰 0.12 秒・サステイン 0.3。16 分の音の長さで切れるので、キックとベースが重ならない)。
                // サブは薄く (胴は saw の基音で出す)
                (s.sub, s.voices) = (0.3, 1);
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 0.12, 0.3, 0.03);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 110.0, 0.15, 4.5, 0.04);
                route(&mut s, ModSrc::Velocity, ModDst::Cutoff, 0.8);
            }
            Preset::PsyAcid => {
                // 16 分のアシッドのシーケンス (techno_acid より鳴きを強く): レゾナンス 0.82、エンベロープ +3.5 oct、
                // 短いスライド。強弱でフィルタの開きが変わる
                (s.voices, s.glide) = (1, 0.04);
                (s.attack, s.decay, s.sustain, s.release) = (0.002, 0.16, 0.3, 0.05);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 420.0, 0.82, 3.5, 0.13);
                route(&mut s, ModSrc::Velocity, ModDst::Cutoff, 1.4);
            }
            Preset::PsyFm => {
                // うなる FM のシーケンス: 比 1.5 の FM の変調指数を頭 (env2 150 ms) で深くして閉じる「グワッ」。
                // ローパス 3.5 kHz で耳に痛い上を抑える
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 1.5, 0.3);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (2, 0.001, 0.18, 0.15, 0.06);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp, 3500.0, 0.2);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.15,
                    sustain: 0.0,
                    release: 0.05,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 4.0);
                route(&mut s, ModSrc::Keytrack, ModDst::Fm, -0.3);
            }
            Preset::PsyLead => {
                // 短いリード (プログレッシブ・サイの主題): saw × 2 の薄いデチューン + 5 度上の矩形波を薄く、
                // ローパス 1.6 kHz をフィルタエンベロープで弾く。ディレイで飛ばす前提の短い音
                (s.unison, s.detune, s.spread) = (2, 0.06, 0.5);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.12, 7.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (2, 0.002, 0.25, 0.3, 0.12);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 1600.0, 0.3, 1.8, 0.12);
            }
            Preset::PsyZap => {
                // 効果音 (ズワップ / スクイーク): 比 2 の FM を音程のエンベロープで 2 オクターブ上から一気に落とす。
                // レゾナンスのあるバンドパスで細く。音程は和音に依らない効果音として使う
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 2.0, 1.5);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (2, 0.001, 0.35, 0.1, 0.08);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Bp, 1800.0, 0.5);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.12,
                    sustain: 0.0,
                    release: 0.05,
                };
                route(&mut s, ModSrc::Env2, ModDst::Pitch, 24.0);
                route(&mut s, ModSrc::Env2, ModDst::Cutoff, 2.0);
            }
            // 上で返している
            Preset::Data(_) => {}
        }
        s
    }
}

params!(SynthParams {
    duty,
    detune,
    detune_shape,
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
    noise_decay,
    noise_floor,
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

    /// `set_param` の名前 → オートメーションの番号 (音源の `set` に渡す)。
    /// 並びは本体の PARAMS、filter.、env2.、lfo1.、lfo2.、mods.<i>.depth
    pub fn param_index(&self, name: &str) -> Option<usize> {
        let at = |names: &[&str], n: &str| names.iter().position(|x| *x == n);
        let Some((head, rest)) = name.split_once('.') else {
            return at(Self::PARAMS, name);
        };
        let mut base = Self::PARAMS.len();
        for (g, names) in Self::GROUPS {
            if head == g {
                return at(names, rest).map(|i| base + i);
            }
            base += names.len();
        }
        match (head, rest.split_once('.')) {
            ("mods", Some((i, "depth"))) => i
                .parse::<usize>()
                .ok()
                .filter(|&i| i < self.mods.len())
                .map(|i| base + i),
            _ => None,
        }
    }

    const GROUPS: [(&str, &[&str]); 4] = [
        ("filter", FilterParams::PARAMS),
        ("env2", EnvParams::PARAMS),
        ("lfo1", LfoParams::PARAMS),
        ("lfo2", LfoParams::PARAMS),
    ];

    /// [`Self::param_index`] の番号の値を v にする
    pub fn set_index(&mut self, i: usize, v: f32) {
        let mut i = i;
        if i < Self::PARAMS.len() {
            return self.set_at(i, v);
        }
        i -= Self::PARAMS.len();
        for (g, names) in Self::GROUPS {
            if i < names.len() {
                return match g {
                    "filter" => self.filter.set_at(i, v),
                    "env2" => self.env2.set_at(i, v),
                    "lfo1" => self.lfo1.set_at(i, v),
                    _ => self.lfo2.set_at(i, v),
                };
            }
            i -= names.len();
        }
        if let Some(m) = self.mods.get_mut(i) {
            m.depth = v;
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
    /// ウインドチャイム: 金属の短い棒 (非整数倍音) を音長のあいだに `grains` 本、高音域で順に鳴らすグリッサンド。
    /// 最初の粒が音長の頭、最後の粒が音長の終わり。粒ごとに左右へ振る
    WindChime,
}

/// ウインドチャイムのグリッサンドの向き
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChimeDir {
    /// 低い棒から高い棒へ
    #[default]
    Up,
    Down,
    /// 順不同 (風で揺れた感じ)
    Random,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
    /// テクノ: 909 風の硬く短いキック (クリック強め)、暗く金属的なハット・ライド、薄いクラップ
    Techno,
    /// ディープハウス: 柔らかく丸いキック (クリック弱め・歪み少なめ)、低く柔らかいクラップ、暗めのハット、コンガ風のタム
    Deep,
    /// ダブステップ: 深く少し長いキック、太い胴と長いノイズの尾のスネア、少し暗いハット
    Dub,
    /// シンセウェーブ (LinnDrum 風): 短く締まったキック、ゲートリバーブのスネア (ノイズの尾を保って急に切る)、
    /// 大きく音程の落ちるシンセタム
    Retro,
    /// ニューディスコ: 乾いた短いキック、ドライなクラップ、明るいハット、コンガ
    Disco,
    /// サイケデリックトランス: 掃引が速く 8 分以内で切れる短いキック (クリック強め。ベースの 16 分と重ならない)、
    /// 締まったクラップ、明るく金属的なハット
    Psy,
    /// ハードスタイル: 大きく掃引して長い音程の尾を残し、強く歪ませた (矩形に近い) キック、厚いクラップ
    Hard,
    /// 保存先の plugins/ から読んだキット (`作者/名前`。docs/plugins.md 4.1.9)
    Data(&'static str),
}

impl DrumKit {
    pub(crate) const BUILTIN: [(DrumKit, &'static str); 13] = [
        (DrumKit::Basic, "basic"),
        (DrumKit::House, "house"),
        (DrumKit::Trance, "trance"),
        (DrumKit::Bigroom, "bigroom"),
        (DrumKit::Euro, "euro"),
        (DrumKit::Chip, "chip"),
        (DrumKit::Techno, "techno"),
        (DrumKit::Deep, "deep"),
        (DrumKit::Dub, "dub"),
        (DrumKit::Retro, "retro"),
        (DrumKit::Disco, "disco"),
        (DrumKit::Psy, "psy"),
        (DrumKit::Hard, "hard"),
    ];

    /// 譜面の名前
    pub fn name(self) -> &'static str {
        match self {
            DrumKit::Data(n) => n,
            k => DrumKit::BUILTIN
                .iter()
                .find(|b| b.0 == k)
                .map_or("", |b| b.1),
        }
    }

    /// 合成の値 (組み込みは表から、データのキットは読み込んだ値)
    fn def(self) -> KitDef {
        match self {
            DrumKit::Data(n) => crate::plugins::kit(n)
                .map_or_else(|| builtin_kit(DrumKit::Basic), |(_, d)| d.clone()),
            k => builtin_kit(k),
        }
    }

    /// 変種の表 (`drum_var`) を引くときの組み込みのキット (データのキットは base)
    fn builtin(self) -> DrumKit {
        match self {
            DrumKit::Data(n) => crate::plugins::kit(n).map_or(DrumKit::Basic, |(_, d)| d.base),
            k => k,
        }
    }
}

impl Serialize for DrumKit {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for DrumKit {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let name = String::deserialize(d)?;
        if let Some(b) = DrumKit::BUILTIN.iter().find(|b| b.1 == name) {
            return Ok(b.0);
        }
        match crate::plugins::kit(&name) {
            Some((n, _)) => Ok(DrumKit::Data(n)),
            None if name.contains('/') => Err(D::Error::custom(format!(
                "キット '{name}' がありません (保存先の plugins/ のデータのキット)"
            ))),
            None => {
                const NAMES: [&str; 13] = [
                    "basic", "house", "trance", "bigroom", "euro", "chip", "techno", "deep", "dub",
                    "retro", "disco", "psy", "hard",
                ];
                Err(D::Error::unknown_variant(&name, &NAMES))
            }
        }
    }
}

patch_struct!(
    /// キット: キック
    KickDef, KickPatch, always [] {
        /// 終点 (Hz)・掃引の初期量 (倍)・ピッチの時定数 (秒)・減衰 (秒)
        f: f32 = 48.0, sweep: f32 = 4.0, pitch: f32 = 0.03, decay: f32 = 0.15,
        /// クリックの量・時定数 (秒)
        click: f32 = 0.6, click_t: f32 = 0.002,
        /// 胴の歪み (tanh の入力倍率)・三角波 (4 bit) にする・音量
        drive: f32 = 1.4, tri: bool = false, gain: f32 = 1.0,
        /// 打った瞬間の歪みの上乗せ (倍率)・その時定数 (秒)
        punch: f32 = 0.0, punch_t: f32 = 0.0
    }
);

patch_struct!(
    /// キット: タム
    TomDef, TomPatch, always [] {
        f: f32 = 110.0, drop: f32 = 0.8, pitch: f32 = 0.06, decay: f32 = 0.15, noise: f32 = 0.2, tri: bool = false
    }
);

patch_struct!(
    /// キット: スネア
    SnareDef, SnarePatch, always [] {
        /// 胴 (Hz)・掃引 (Hz)・ピッチの時定数・胴の減衰・胴の量
        f: f32 = 185.0, sweep: f32 = 120.0, pitch: f32 = 0.01, decay: f32 = 0.05, body: f32 = 0.6,
        /// ノイズの基本量・ノイズの時定数・ノイズの HPF (Hz)・三角波
        noise: f32 = 0.4, noise_t: f32 = 0.08, hp: f32 = 1500.0, tri: bool = false,
        /// ゲートリバーブのゲートが閉じるまで (秒、0 で無し)
        gate: f32 = 0.0
    }
);

patch_struct!(
    /// キット: クラップ
    ClapDef, ClapPatch, always [] {
        /// バンドパス (Hz)・レゾナンス・前打ちの区間 (秒)・間隔・余韻の時定数・余韻の音量・音量
        bp: f32 = 1100.0, q: f32 = 0.35, win: f32 = 0.03, gap: f32 = 0.01, tail: f32 = 0.1, level: f32 = 0.7, gain: f32 = 1.0
    }
);

patch_struct!(
    /// キット: ハット・オープンハット・クラッシュ・ライド
    CymbalDef, CymbalPatch, always [] {
        /// フィルタの倍率・金属音の割合 (ライドは ride_mix)・金属音の周波数の倍率・減衰の倍率・音量 (ライドは ride_gain)
        filter: f32 = 1.0, mix: f32 = 0.4, ride_mix: f32 = 0.8, metal: f32 = 1.0, decay: f32 = 1.0, gain: f32 = 1.0, ride_gain: f32 = 1.0
    }
);

/// キットの合成の値 (種類ごとの表)。組み込みの 13 種は `builtin_kit`、データのキットは base の値に部分上書き
#[derive(Debug, Clone, PartialEq)]
pub struct KitDef {
    /// 変種 (`var`) の表を引くキット
    pub base: DrumKit,
    pub kick: KickDef,
    pub tom: TomDef,
    pub snare: SnareDef,
    pub clap: ClapDef,
    pub cymbal: CymbalDef,
}

/// 組み込みのキットの表
pub(crate) fn builtin_kit(kit: DrumKit) -> KitDef {
    use DrumKit as K;
    // (終点 Hz, 掃引の初期量 (倍), ピッチの時定数, 減衰, クリック, クリックの時定数, 歪み, 三角波, 音量)
    let (f, sweep, pitch, decay, click, click_t, drive, tri, gain) = match kit {
        K::Basic => (48.0, 4.0, 0.03, 0.15, 0.6, 0.002, 1.4, false, 1.0),
        K::House => (56.0, 6.0, 0.018, 0.11, 0.7, 0.003, 1.25, false, 1.0),
        K::Trance => (50.0, 8.0, 0.025, 0.13, 0.5, 0.002, 1.6, false, 0.85),
        K::Bigroom => (50.0, 9.0, 0.016, 0.21, 1.0, 0.004, 3.5, false, 0.45),
        K::Euro => (62.0, 8.0, 0.01, 0.09, 1.2, 0.002, 2.0, false, 1.0),
        K::Chip => (50.0, 3.0, 0.04, 0.15, 0.0, 0.002, 1.0, true, 1.0),
        K::Techno => (50.0, 5.5, 0.018, 0.12, 0.9, 0.0025, 1.8, false, 0.9),
        K::Deep => (52.0, 4.0, 0.024, 0.13, 0.3, 0.003, 1.15, false, 1.0),
        K::Dub => (46.0, 5.5, 0.026, 0.18, 0.55, 0.003, 1.5, false, 0.9),
        K::Retro => (57.0, 6.0, 0.017, 0.105, 0.8, 0.003, 1.3, false, 1.0),
        K::Disco => (58.0, 6.0, 0.016, 0.1, 0.6, 0.003, 1.2, false, 1.0),
        // 掃引が速く短い (8 分以内で -20 dB)。頭のクリックを強く
        K::Psy => (52.0, 7.0, 0.014, 0.075, 1.1, 0.0025, 1.7, false, 0.95),
        // 掃引を大きく遅め (頭の「トーン」が落ちる)、長い尾 (拍の大半)。胴を強く歪ませて矩形に近い倍音の尾にする
        K::Hard => (50.0, 11.0, 0.03, 0.085, 1.0, 0.003, 6.0, false, 0.55),
        K::Data(_) => unreachable!("データのキットは DrumKit::def で引く"),
    };
    // アタックの歪み (docs/sound_design.md「キックのキレ」)
    let (punch, punch_t) = kick_punch(kit);
    let kick = KickDef {
        f,
        sweep,
        pitch,
        decay,
        click,
        click_t,
        drive,
        tri,
        gain,
        punch,
        punch_t,
    };
    let (f, drop, pitch, decay, noise, tri) = match kit {
        K::Basic => (110.0, 0.8, 0.06, 0.15, 0.2, false),
        // コンガ風: 高く、ピッチの落ちが小さい
        K::House => (165.0, 0.35, 0.03, 0.11, 0.05, false),
        K::Trance => (125.0, 0.7, 0.06, 0.17, 0.15, false),
        // トライバルの低いタム
        K::Bigroom => (85.0, 1.3, 0.05, 0.22, 0.25, false),
        // シンセタム (大きく落ちる)
        K::Euro => (140.0, 1.0, 0.07, 0.16, 0.2, false),
        K::Chip => (140.0, 1.5, 0.05, 0.12, 0.0, true),
        K::Techno => (100.0, 0.9, 0.05, 0.14, 0.2, false),
        // コンガ風 (ハウスより少し低く丸い)
        K::Deep => (150.0, 0.3, 0.035, 0.13, 0.04, false),
        K::Dub => (115.0, 0.7, 0.05, 0.16, 0.12, false),
        // シンセタム (Simmons 風: 大きく落ちる)
        K::Retro => (150.0, 1.2, 0.08, 0.2, 0.15, false),
        // コンガ風 (高く、ピッチの落ちが小さく短い)
        K::Disco => (175.0, 0.3, 0.03, 0.1, 0.05, false),
        // 中くらいの高さのトライバルのタム
        K::Psy => (120.0, 0.8, 0.04, 0.12, 0.15, false),
        K::Hard => (85.0, 1.3, 0.05, 0.22, 0.25, false),
        K::Data(_) => unreachable!(),
    };
    let tom = TomDef {
        f,
        drop,
        pitch,
        decay,
        noise,
        tri,
    };
    // (胴 Hz, 掃引 Hz, ピッチの時定数, 胴の減衰, 胴の量, ノイズの基本量, ノイズの時定数, ノイズの HPF, 三角波)
    let (f, sweep, pitch, decay, body, noise, noise_t, hp, tri) = match kit {
        K::Basic => (185.0, 120.0, 0.01, 0.05, 0.6, 0.4, 0.08, 1500.0, false),
        K::House => (200.0, 140.0, 0.008, 0.04, 0.45, 0.5, 0.07, 2200.0, false),
        K::Trance => (190.0, 120.0, 0.01, 0.06, 0.5, 0.45, 0.12, 1800.0, false),
        K::Bigroom => (175.0, 160.0, 0.012, 0.08, 0.8, 0.5, 0.15, 1200.0, false),
        K::Euro => (230.0, 150.0, 0.006, 0.035, 0.55, 0.5, 0.06, 2500.0, false),
        K::Chip => (220.0, 200.0, 0.02, 0.03, 0.25, 0.6, 0.06, 800.0, true),
        K::Techno => (195.0, 130.0, 0.009, 0.04, 0.4, 0.5, 0.09, 2000.0, false),
        K::Deep => (190.0, 120.0, 0.01, 0.05, 0.5, 0.45, 0.08, 1800.0, false),
        // 胴を太く長く、ノイズの尾を長く (ハーフタイムの 3 拍目の 1 発で空間を埋める)
        K::Dub => (180.0, 140.0, 0.012, 0.08, 0.7, 0.5, 0.16, 1400.0, false),
        // ゲートリバーブ: ノイズの尾をほとんど減衰させず (0.5 秒)、GATE_SEC で急に切る
        K::Retro => (195.0, 130.0, 0.01, 0.07, 0.55, 0.45, 0.5, 1000.0, false),
        K::Disco => (205.0, 140.0, 0.008, 0.05, 0.5, 0.5, 0.09, 2000.0, false),
        K::Psy => (200.0, 140.0, 0.008, 0.04, 0.45, 0.5, 0.08, 2200.0, false),
        K::Hard => (180.0, 160.0, 0.012, 0.07, 0.75, 0.5, 0.14, 1400.0, false),
        K::Data(_) => unreachable!(),
    };
    let gate = if kit == K::Retro { GATE_SEC } else { 0.0 };
    let snare = SnareDef {
        f,
        sweep,
        pitch,
        decay,
        body,
        noise,
        noise_t,
        hp,
        tri,
        gate,
    };
    let (bp, q, win, gap, tail, level, gain) = clap_shape(kit);
    let clap = ClapDef {
        bp,
        q,
        win,
        gap,
        tail,
        level,
        gain,
    };
    // (フィルタの倍率, 金属音の割合, 金属音の周波数の倍率, 減衰の倍率, 音量)
    let hat = |ride: bool| match kit {
        K::Basic => (1.0, if ride { 0.8 } else { 0.4 }, 1.0, 1.0, 1.0),
        K::House => (1.25, if ride { 0.6 } else { 0.2 }, 1.0, 0.9, 1.0),
        K::Trance => (1.1, if ride { 0.7 } else { 0.35 }, 1.08, 1.25, 1.0),
        K::Bigroom => (0.85, if ride { 0.6 } else { 0.25 }, 0.93, 1.1, 1.0),
        K::Euro => (1.0, if ride { 0.9 } else { 0.6 }, 1.3, 0.85, 1.0),
        K::Chip => (1.0, 0.0, 1.0, 0.6, if ride { 0.35 } else { 0.9 }),
        K::Techno => (0.9, if ride { 0.85 } else { 0.45 }, 1.15, 1.0, 1.0),
        K::Deep => (1.0, if ride { 0.55 } else { 0.15 }, 1.0, 0.9, 1.0),
        K::Dub => (0.9, if ride { 0.6 } else { 0.2 }, 1.0, 1.0, 1.0),
        K::Retro => (1.0, if ride { 0.6 } else { 0.3 }, 1.0, 0.9, 1.0),
        K::Disco => (1.15, if ride { 0.55 } else { 0.25 }, 1.0, 0.85, 1.0),
        // 明るく金属的 (16 分のハットが前に出る)、短め
        K::Psy => (1.2, if ride { 0.8 } else { 0.45 }, 1.2, 0.85, 1.0),
        K::Hard => (0.9, if ride { 0.6 } else { 0.3 }, 1.0, 1.0, 1.0),
        K::Data(_) => unreachable!(),
    };
    let ((filter, mix, metal, decay, gain), (_, ride_mix, _, _, ride_gain)) =
        (hat(false), hat(true));
    let cymbal = CymbalDef {
        filter,
        mix,
        ride_mix,
        metal,
        decay,
        gain,
        ride_gain,
    };
    KitDef {
        base: kit,
        kick,
        tom,
        snare,
        clap,
        cymbal,
    }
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
    /// キットの中の部品の変種 (0 = キットの標準の音。`drum_var` の表)。作曲は部品ごとに独立に選ぶ
    pub var: u8,
    /// 逆再生: ノートの音長ぶんを先に合成し、後ろから読む (音長の終わりにアタックが来て、ちょうど切れる)
    pub reverse: bool,
    /// reverse の膨らみのカーブ (0 で無効 = 従来)。音長の中の位置 x (0〜1) で音量を x^swell 倍にし、シンバル系
    /// (hat / open_hat / crash / ride) は減衰を音長ぶん伸ばす (元の減衰で頭が消えないようにする)。どんな音長でも
    /// 同じ形 (後半で立ち上がる) になる: swell 1.5 なら半分の位置で -9 dB、3/4 で -3.7 dB
    pub swell: f32,
    /// wind_chime: 粒 (棒を鳴らす回数) の数 (1〜24)
    pub grains: u32,
    /// wind_chime: 一番低い棒から一番高い棒までの幅 (半音)
    pub range: f32,
    /// wind_chime: グリッサンドの向き
    pub dir: ChimeDir,
    /// wind_chime: 時刻・音程・強さ・パンのばらつき (0〜1)
    pub jitter: f32,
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
            var: 0,
            reverse: false,
            swell: 0.0,
            grains: 12,
            range: 24.0,
            dir: ChimeDir::Up,
            jitter: 0.3,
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
        K::Techno => (1150.0, 0.35, 0.028, 0.009, 0.13, 0.55, 0.9),
        K::Deep => (1000.0, 0.3, 0.03, 0.011, 0.15, 0.55, 0.9),
        K::Dub => (1000.0, 0.28, 0.034, 0.011, 0.18, 0.7, 0.95),
        K::Retro => (1200.0, 0.35, 0.025, 0.01, 0.12, 0.6, 1.0),
        K::Disco => (1300.0, 0.4, 0.03, 0.009, 0.1, 0.55, 1.0),
        K::Psy => (1200.0, 0.35, 0.026, 0.009, 0.11, 0.6, 0.95),
        // 厚く広いクラップ (big room 寄り)
        K::Hard => (950.0, 0.22, 0.034, 0.012, 0.18, 0.8, 0.9),
        K::Data(_) => unreachable!(),
    }
}

/// キックのアタックの歪み (docs/sound_design.md「キックのキレ」): (打った瞬間に drive へ上乗せする倍率, その時定数 秒)。
/// 胴が矩形に近づいて奇数倍音 (掃引中の 200〜400 Hz の 3・5 倍 = 中域) が出る。tanh なのでピークはほぼ増えない。0 で無し
fn kick_punch(kit: DrumKit) -> (f32, f32) {
    use DrumKit as K;
    match kit {
        K::Basic | K::Chip => (0.0, 0.0),
        K::Disco => (3.0, 0.012),
        K::House => (3.0, 0.012),
        K::Trance => (3.0, 0.014),
        K::Bigroom => (3.0, 0.015),
        K::Euro => (3.0, 0.01),
        K::Techno => (1.0, 0.008),
        K::Deep => (1.5, 0.01),
        K::Dub => (1.0, 0.01),
        K::Retro => (3.0, 0.012),
        K::Psy => (2.0, 0.008),
        K::Hard => (3.0, 0.02),
        K::Data(_) => unreachable!(),
    }
}

/// 部品の変種の数 (0 = キットの標準 + 変種 1・2)
pub const DRUM_VARS: u8 = 3;

/// 部品の変種 (docs/sound_design.md「ドラムの部品の変種」): (音程 半音, 減衰の倍率, tone の加算, 音量 dB)。
/// キットの標準 (var 0) からのずれで、キットの音作り (型) は保つ。主音に合わせるキック (bigroom・techno・dub) は音程を動かさない。
/// 音量はソロの RMS を標準に ±1 dB で揃えた値。表に無い種類・var 0 は変えない
fn drum_var(kit: DrumKit, kind: DrumKind, var: u8) -> (f32, f32, f32, f32) {
    use DrumKind as D;
    use DrumKit as K;
    let i = match var {
        1 => 0,
        2 => 1,
        _ => return (0.0, 1.0, 0.0, 0.0),
    };
    let t: [(f32, f32, f32, f32); 2] = match (kind, kit) {
        // チップチューン: 三角波のキックの長さ (`kick_punch` の余韻の上限があるので短い側だけ)・LFSR の周期 (音程) だけを動かす (2A03 の範囲)
        (D::Kick, K::Chip) => [(0.0, 0.7, 0.0, 0.85), (0.0, 0.85, 0.0, 0.2)],
        (D::Hat, K::Chip) => [(-4.0, 1.2, 0.0, -1.7), (3.0, 0.8, 0.0, 0.5)],
        (D::Snare | D::Clap | D::OpenHat, K::Chip) => [(-4.0, 1.2, 0.0, 0.0), (3.0, 0.8, 0.0, 0.0)],
        // 重いキックが型 (techno・dub) と主音に合わせる big room: 音程は動かさず、アタックの強弱と長さだけ。
        // big room は長い尾が型 (`edm_sound` の 450 ms) なので短くしない
        (D::Kick, K::Bigroom | K::Hard) => [(0.0, 1.0, -0.2, 0.0), (0.0, 1.0, 0.15, 0.0)],
        (D::Kick, K::Techno | K::Dub) => [(0.0, 1.0, -0.2, 0.0), (0.0, 0.88, 0.15, 0.0)],
        // トランスは終点を 56 Hz 以下に置く (`trance_sound`) ので音程は上げない
        (D::Kick, K::Trance) => [(0.0, 1.02, -0.35, 0.0), (0.0, 0.85, 0.15, 0.0)],
        // 1: 丸い (クリックとアタック弱め) / 2: 短くタイト (高め・アタック強め)。どちらも `kick_punch` の基準の中
        (D::Kick, _) => [(0.0, 1.02, -0.35, 0.0), (1.0, 0.85, 0.15, 0.0)],
        // 1: 低く太い (尾が長い) / 2: 高く締まる (ノイズ多め)
        (D::Snare, _) => [(-1.5, 1.2, -0.1, 0.0), (2.0, 0.8, 0.15, -0.7)],
        // 1: 低く広い (尾が長い) / 2: 高くタイト
        (D::Clap, _) => [(-2.0, 1.25, 0.0, 0.0), (2.0, 0.8, 0.0, 0.0)],
        // 1: 暗めで長い / 2: 短く締まる
        (D::Hat, _) => [(-1.0, 1.35, -0.2, -2.3), (1.0, 0.7, 0.0, 1.2)],
        // ユーロビートのオープンは 16 分 1 つで切れる短さが型なので伸ばさない
        (D::OpenHat, K::Euro) => [(-1.0, 0.9, -0.1, 0.0), (1.0, 0.8, 0.1, 1.2)],
        (D::OpenHat, _) => [(-1.0, 1.2, -0.15, -1.3), (1.0, 0.8, 0.1, 1.4)],
        _ => return (0.0, 1.0, 0.0, 0.0),
    };
    t[i]
}

impl DrumParams {
    /// 部品の変種 (`var`) を当てた値 (音程・減衰・tone) と音量の倍率。var 0 はそのまま (従来の音とビット一致)
    fn varied(&self) -> (DrumParams, f32) {
        let mut p = self.clone();
        if self.var == 0 {
            return (p, 1.0);
        }
        let (dt, md, dtone, db) = drum_var(self.kit.builtin(), self.kind, self.var);
        p.tune += dt;
        p.decay *= md;
        p.tone = (p.tone + dtone).clamp(0.0, 1.0);
        (p, 10f32.powf(db / 20.0))
    }

    /// ノートの拍より前に鳴らし始める長さ (秒)。クラップは前打ちのバーストを拍の前に置き、主バースト
    /// (余韻の頭) をちょうど拍に合わせる (レンダラがノートオンをこの分だけ早める。譜面上は拍の上のまま)
    pub fn preroll(&self) -> f32 {
        if self.kind == DrumKind::Clap && !self.reverse {
            self.kit.def().clap.win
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
    var,
    reverse,
    swell,
    grains,
    range,
    dir,
    jitter
});
params!(DrumParams {
    tune,
    decay,
    tone,
    attack,
    range,
    jitter
});

// ---------------------------------------------------------------------------
// 部品
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// 実行時の音源
// ---------------------------------------------------------------------------

const MAX_UNI: usize = 16;

/// 譜面の音源の定義から実行時の音源を作る (組み込みのシンセとドラム、登録簿の音源)。失敗するのは登録簿の音源の `create` だけ
pub(crate) fn new_instrument(
    spec: &Instrument,
    seed: u32,
    sr: f32,
) -> Result<Box<dyn InstrumentRt>, String> {
    let seed = seed | 1;
    Ok(match spec {
        crate::score::Instrument::Synth(p) => {
            let n = if p.voices == 0 { 1 } else { p.voices.min(32) } as usize;
            let v = Voice::default();
            let kind = |w: Wave| {
                crate::fx::registry()
                    .osc(w.name())
                    .expect("組み込みのオシレータは登録簿にある")
            };
            let per_voice = |w: Wave| (0..n).map(|_| kind(w).create(sr)).collect::<Vec<_>>();
            // osc2・サブは位相だけで決まる波形のときだけ鳴る (osc2・sub_wave は変更できない)
            let side = |w: Wave| if w.phase_only() { per_voice(w) } else { vec![] };
            let mut s = Synth {
                kind: kind(p.osc),
                oscs: per_voice(p.osc),
                osc2: side(p.osc2),
                subs: side(p.sub_wave),
                oparams: vec![],
                buf: Box::new(Bufs {
                    inc: [0.0; MAX_UNI * MAX_BLOCK],
                    base: [0.0; MAX_BLOCK],
                    duty: [0.0; MAX_BLOCK],
                    fm: [0.0; MAX_BLOCK],
                    half: [0.5; MAX_BLOCK],
                    side: [[0.0; MAX_BLOCK]; 3],
                    o: [[0.0; MAX_BLOCK]; 2],
                }),
                vbuf: (0..n)
                    .map(|_| VoiceBuf {
                        m: 0,
                        l: [0.0; MAX_BLOCK],
                        r: [0.0; MAX_BLOCK],
                        amp: [0.0; MAX_BLOCK],
                    })
                    .collect(),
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
                decay_mod: p.mods.iter().any(|m| m.dst == ModDst::Decay),
                nz_c: 1.0,
            };
            s.load_oparams();
            Box::new(s)
        }
        crate::score::Instrument::Drum(p) => Box::new(Drum::new(p, seed, sr)),
        crate::score::Instrument::Plugin(p) => Box::new(Guarded {
            name: p.kind.name().to_string(),
            inst: p.kind.create(&p.params, sr, seed)?,
            warned: false,
        }),
    })
}

/// 第三者の音源の出力の検査 (エフェクトと同じ: NaN・無限大・±`GUARD_LIMIT` を超えたら、その区間を無音にして 1 回だけ知らせる)。
/// 組み込みは検査しない
struct Guarded {
    name: String,
    inst: Box<dyn InstrumentRt>,
    warned: bool,
}

impl InstrumentRt for Guarded {
    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool, len: u32, pre: u32) {
        self.inst.note_on(id, midi, vel, legato, len, pre);
    }
    fn note_off(&mut self, id: u32) {
        self.inst.note_off(id);
    }
    fn set(&mut self, index: usize, v: f32) {
        self.inst.set(index, v);
    }
    fn control(&mut self, ctx: &crate::render::Ctx) {
        self.inst.control(ctx);
    }
    fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.inst.render(l, r);
        self.check(l, r);
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], ev: &[(u32, ibgm_sdk::BlockEvent)]) {
        self.inst.run(l, r, ev);
        self.check(l, r);
    }
}

impl Guarded {
    fn check(&mut self, l: &mut [f32], r: &mut [f32]) {
        let lim = crate::fx::GUARD_LIMIT;
        // NaN は比較が偽になるので、`<=` で NaN・無限大・過大をまとめて弾く
        if !l.iter().chain(r.iter()).all(|x| x.abs() <= lim) {
            l.fill(0.0);
            r.fill(0.0);
            if !self.warned {
                self.warned = true;
                eprintln!(
                    "音源 '{}' の出力が NaN か過大 (±{lim} を超える) なので、その区間を無音にしました",
                    self.name
                );
            }
        }
    }
}

/// オートメーションの名前 → 実行時の音源の `set` の番号 (数値でない・無い名前なら None)
pub(crate) fn param_index(spec: &Instrument, name: &str) -> Option<usize> {
    match spec {
        Instrument::Synth(p) => p.param_index(name),
        Instrument::Drum(_) => DrumParams::PARAMS.iter().position(|x| *x == name),
        Instrument::Plugin(p) => crate::fx::num_index(p.kind.params(), name),
    }
}

pub(crate) struct Synth {
    /// 主オシレータの種類と、ボイスごとの実行時のオシレータ (osc2・サブは鳴らせる波形のときだけ。それ以外は空)
    kind: &'static dyn OscKind,
    oscs: Vec<Box<dyn Osc>>,
    osc2: Vec<Box<dyn Osc>>,
    subs: Vec<Box<dyn Osc>>,
    /// 主オシレータの種類のパラメータ (`kind.params()` の並び) の今の値
    oparams: Vec<f32>,
    buf: Box<Bufs>,
    vbuf: Vec<VoiceBuf>,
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
    /// decay への割り当てがある (ボイスごとの音量エンベロープの係数 `Voice::amp_c` を使う)
    decay_mod: bool,
    /// ノイズの減衰の 1 サンプルあたりの係数 (noise_decay > 0 のとき)
    nz_c: f32,
}

/// ブロック描画の作業領域 (ボイスごとに使い回す)
struct Bufs {
    /// オシレータに渡す変調 (ユニゾンごとの位相の増分、基音の増分、デューティ比、FM の深さ)
    inc: [f32; MAX_UNI * MAX_BLOCK],
    base: [f32; MAX_BLOCK],
    duty: [f32; MAX_BLOCK],
    fm: [f32; MAX_BLOCK],
    /// サブのデューティ比 (0.5 で一定)
    half: [f32; MAX_BLOCK],
    /// osc2 の位相の増分とデューティ比、サブの位相の増分
    side: [[f32; MAX_BLOCK]; 3],
    /// osc2・サブの出力 (L・R)
    o: [[f32; MAX_BLOCK]; 2],
}

/// ボイスごとのブロック描画の結果
struct VoiceBuf {
    /// 鳴っているサンプル数 (この後ろは鳴り終わっている)
    m: usize,
    /// フィルタ前の音 (オシレータ・osc2・ノイズ・サブの和)
    l: [f32; MAX_BLOCK],
    r: [f32; MAX_BLOCK],
    /// 音量エンベロープ × ベロシティ
    amp: [f32; MAX_BLOCK],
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
    /// ユニゾンごとの位相の増分 (制御レートで更新してオシレータに渡す)
    inc: [f32; MAX_UNI],
    /// ユニゾンごとの左右の音量
    gain: [[f32; 2]; MAX_UNI],
    /// モジュレーション後のデューティ比・FM 変調指数。pw_steps のときは duty_next を渡し、オシレータが周期の頭で切り替える
    duty: f32,
    duty_next: f32,
    fm_idx: f32,
    /// 基音・osc2・サブの位相の増分
    base_inc: f32,
    inc2: f32,
    sub_inc: f32,
    /// amp / pan モジュレーションの左右ゲイン (制御ブロック内で直線補間)
    mg: [f32; 2],
    mgs: [f32; 2],
    amp: Env,
    fenv: Env,
    env2: Env,
    fl: Svf,
    fr: Svf,
    /// ボイスの乱数 (ユニゾンの初期位相とノイズ)
    noise: u32,
    /// ボイスごとの音量エンベロープの係数 (decay への割り当てがあるとき)
    amp_c: EnvC,
    /// ノイズの音量 (noise_decay > 0 のとき発音ごとに 1 から減衰)
    nz: f32,
}

/// ユニゾンの i 本目 (n 本中) の音程のずれ (半音)。detune_shape で内側のボイスを中央に寄せる
fn uni_off(p: &SynthParams, i: usize, n: usize, detune: f32) -> f32 {
    if n < 2 {
        return 0.0;
    }
    let x = 2.0 * i as f32 / (n - 1) as f32 - 1.0;
    let x = if p.detune_shape != 1.0 {
        x.signum() * x.abs().powf(p.detune_shape)
    } else {
        x
    };
    detune * x
}

impl Synth {
    fn unison(&self) -> usize {
        (self.p.unison as usize).clamp(1, MAX_UNI)
    }

    /// 主オシレータの種類のパラメータを、同じ名前のシンセの数値のプロパティから読み直す
    fn load_oparams(&mut self) {
        self.oparams.clear();
        for d in self.kind.params() {
            if let Param::Num(def) = d.default {
                self.oparams.push(self.p.get(d.name).unwrap_or(def));
            }
        }
    }
}

impl InstrumentRt for Synth {
    fn note_off(&mut self, id: u32) {
        for v in self.voices.iter_mut().filter(|v| v.id == id) {
            v.held = false;
            v.amp.release();
            v.fenv.release();
            v.env2.release();
        }
    }

    fn set(&mut self, index: usize, v: f32) {
        self.p.set_index(index, v);
        self.load_oparams();
    }

    /// ボイスごとにブロックで エンベロープ → オシレータ → osc2・ノイズ・サブを足す、のあと、
    /// サンプルごと・ボイスごとにフィルタ・音量を掛けて足す (フィルタの帰還はボイスをまたいで並べた方が速い)。
    /// 各サンプルの演算の順番は 1 サンプルずつ作っていたときと同じ (ボイスの和もボイスの順)
    fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let len = out_l.len();
        let n = self.unison();
        let Synth {
            p,
            voices,
            oscs,
            osc2,
            subs,
            oparams,
            buf: b,
            vbuf,
            ..
        } = self;
        let p = &*p;
        let stepped = p.pw_steps > 0;
        let o2 = p.osc2_level > 0.0 && !osc2.is_empty();
        let sub = p.sub > 0.0 && !subs.is_empty();
        for (vi, v) in voices.iter_mut().enumerate() {
            let vb = &mut vbuf[vi];
            vb.m = 0;
            if v.amp.stage == Stage::Idle {
                continue;
            }
            // エンベロープは音に依らないので先に進め、鳴り終わるまでの長さ m を決める
            let c = if self.decay_mod { v.amp_c } else { self.amp_c };
            let mut m = 0;
            while m < len {
                v.fenv.next(&self.filt_c);
                if self.env2 {
                    v.env2.next(&self.env2_c);
                }
                vb.amp[m] = v.amp.next(&c) * v.vel;
                v.t += 1;
                m += 1;
                if v.amp.stage == Stage::Idle {
                    break;
                }
            }
            vb.m = m;
            // 変調 (いまは制御ブロックの中で一定)
            if n == 1 {
                b.inc[..m].fill(v.inc[0]);
            } else {
                // 短いので 1 つずつ写す (copy_from_slice だとサンプルごとに memcpy の呼び出しになる)
                let src = &v.inc[..n];
                for (k, d) in b.inc[..n * m].iter_mut().enumerate() {
                    *d = src[k % n];
                }
            }
            b.base[..m].fill(v.base_inc);
            b.duty[..m].fill(if stepped { v.duty_next } else { v.duty });
            b.fm[..m].fill(v.fm_idx);
            let io = OscIn {
                unison: n,
                inc: &b.inc[..n * m],
                base: &b.base[..m],
                duty: &b.duty[..m],
                stepped,
                fm: &b.fm[..m],
                gain: &v.gain[..n],
                params: oparams,
            };
            let (l, r) = (&mut vb.l[..m], &mut vb.r[..m]);
            oscs[vi].render(l, r, &io);
            // osc2・サブ: 中央定位・ユニゾンなし (位相だけで決まる波形なので音程とデューティ比だけ渡す)
            fn side<'a>(inc: &'a [f32], duty: &'a [f32]) -> OscIn<'a> {
                OscIn {
                    unison: 1,
                    inc,
                    base: inc,
                    duty,
                    stepped: false,
                    fm: duty,
                    gain: &[[1.0; 2]],
                    params: &[],
                }
            }
            let [sl, sr] = &mut b.o;
            if o2 {
                b.side[0][..m].fill(v.inc2);
                b.side[1][..m].fill(v.duty);
                osc2[vi].render(
                    &mut sl[..m],
                    &mut sr[..m],
                    &side(&b.side[0][..m], &b.side[1][..m]),
                );
                for ((l, r), x) in l.iter_mut().zip(r.iter_mut()).zip(&sl[..m]) {
                    let x = x * p.osc2_level;
                    *l += x;
                    *r += x;
                }
            }
            if p.noise > 0.0 {
                for (l, r) in l.iter_mut().zip(r.iter_mut()) {
                    let mut x = rand(&mut v.noise) * p.noise;
                    if p.noise_decay > 0.0 {
                        x *= if p.noise_floor > 0.0 {
                            p.noise_floor + (1.0 - p.noise_floor) * v.nz
                        } else {
                            v.nz
                        };
                        v.nz *= self.nz_c;
                    }
                    *l += x;
                    *r += x;
                }
            }
            if sub {
                b.side[2][..m].fill(v.sub_inc);
                subs[vi].render(
                    &mut sl[..m],
                    &mut sr[..m],
                    &side(&b.side[2][..m], &b.half[..m]),
                );
                for ((l, r), x) in l.iter_mut().zip(r.iter_mut()).zip(&sl[..m]) {
                    let x = x * p.sub;
                    *l += x;
                    *r += x;
                }
            }
        }
        let fm = p.filter.mode;
        for s in 0..len {
            let (mut ol, mut or) = (0.0, 0.0);
            for (v, vb) in voices.iter_mut().zip(vbuf.iter()) {
                if s >= vb.m {
                    continue;
                }
                let (mut l, mut r) = (vb.l[s], vb.r[s]);
                if fm != FilterMode::Off {
                    l = v.fl.process(l, fm);
                    r = v.fr.process(r, fm);
                }
                if self.amp_pan {
                    v.mg[0] += v.mgs[0];
                    v.mg[1] += v.mgs[1];
                    l *= v.mg[0];
                    r *= v.mg[1];
                }
                ol += l * vb.amp[s];
                or += r * vb.amp[s];
            }
            out_l[s] = ol;
            out_r[s] = or;
        }
    }

    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool, _: u32, _: u32) {
        let midi = midi.unwrap_or(60.0);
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
        v.nz = 1.0;
        v.amp_c = self.amp_c;
        if !(mono && was_held && self.p.glide > 0.0) {
            v.midi = midi;
        }
        if v.amp.stage == Stage::Idle {
            v.noise = seed;
            v.fl = Svf::default();
            v.fr = Svf::default();
            v.duty = duty;
            v.duty_next = duty;
            v.mg = [1.0; 2];
            v.mgs = [0.0; 2];
            // ユニゾンの初期位相はボイスのノイズの系列から
            let mut ph = [0.0; MAX_UNI];
            if n > 1 {
                ph[..n]
                    .iter_mut()
                    .for_each(|x| *x = rand(&mut v.noise) * 0.5 + 0.5);
            }
            self.oscs[vi].start(&ph[..n], v.noise);
            if let Some(o) = self.osc2.get_mut(vi) {
                o.start(&[0.0], 0);
            }
            if let Some(o) = self.subs.get_mut(vi) {
                o.start(&[0.0], 0);
            }
        }
        // ノートごとの乱数は専用の系列から (既存のノイズ系列を変えないため)
        let mut r = seed ^ 0x5bd1_e995;
        v.rnd = rand(&mut r);
        self.oscs[vi].trigger(seed);
        let norm = 1.0 / (n as f32).sqrt();
        for (i, g) in v.gain[..n].iter_mut().enumerate() {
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
            *g = [
                (1.0 - pan).min(1.0) * norm * m,
                (1.0 + pan).min(1.0) * norm * m,
            ];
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
        if p.noise_decay > 0.0 {
            self.nz_c = (-4.0 / (p.noise_decay * sr)).exp();
        }
        let decay_mod = self.decay_mod;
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
            *r = (uni_off(p, i, n, p.detune) / 12.0).exp2();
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
            // モジュレーション: [pitch, pw, cutoff, amp, pan, fm, decay, detune]
            let mut m = [0f32; 8];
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
            if m[7] != 0.0 {
                let d = p.detune * (1.0 + m[7]).max(0.0);
                for (i, inc) in v.inc.iter_mut().enumerate().take(n) {
                    *inc = (hz * (uni_off(p, i, n, d) / 12.0).exp2() / sr).min(0.45);
                }
            } else {
                for i in 0..n {
                    v.inc[i] = (hz * self.ratios[i] / sr).min(0.45);
                }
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
            if decay_mod {
                let d = p.decay * m[6].clamp(-6.0, 6.0).exp2();
                v.amp_c = EnvC::new(p.attack, d, p.sustain, p.release, sr, p.curve);
            }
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
}

// ---------------------------------------------------------------------------
// 合成ドラム
// ---------------------------------------------------------------------------

pub(crate) struct Drum {
    p: DrumParams,
    /// キットの合成の値 (作るときに 1 回引く)
    def: KitDef,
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

/// ゲートリバーブのスネア (キット retro) のゲートが閉じるまでの長さ (秒、decay で伸縮)。80 年代の定番は 150〜250 ms
pub(crate) const GATE_SEC: f32 = 0.2;

/// ウインドチャイムの粒の上限
const MAX_GRAINS: usize = 24;

/// ウインドチャイムの粒の立ち上がり (秒)。0 から直線で上げて、打った瞬間のクリック (硬さ) を和らげる
const CHIME_ATTACK_SEC: f32 = 0.008;

/// ウインドチャイムの棒の振動モード (両端自由の棒の 1〜3 次: 1 : 2.756 : 5.404) と相対音量
const CHIME_MODES: [(f32, f32); 3] = [(1.0, 1.0), (2.756, 0.5), (5.404, 0.25)];

/// ウインドチャイムの 1 粒 (棒を 1 回鳴らす)。モードごとに減衰する回転 (coupled form) で正弦波を作る
#[derive(Debug, Clone, Copy, Default)]
struct Grain {
    /// 鳴り始め (ノートオンからのサンプル数) と鳴っている長さ
    start: u32,
    life: u32,
    /// 立ち上がりの傾き (1 サンプルあたりの増分)
    att: f32,
    gl: f32,
    gr: f32,
    /// モードごとの [x, y, cos, sin, 減衰]。出力は y
    m: [[f32; 5]; 3],
}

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
    /// ゲートリバーブのスネア: ゲートが閉じ始めるサンプル (0 は無し) と、閉じた後の減衰の係数
    gate: u32,
    gcoef: f32,
    /// キックの打った瞬間に足す歪み (drive に対する倍率の上乗せ) と、その減衰の係数
    kdrv: f32,
    kdc: f32,
    /// ウインドチャイムの粒と数、鳴り終わる位置
    grains: [Grain; MAX_GRAINS],
    ng: usize,
    end: u32,
}

impl Drum {
    pub(crate) fn new(p: &DrumParams, seed: u32, sr: f32) -> Drum {
        Drum::with_def(p, p.kit.def(), seed, sr)
    }

    /// キットの値を直接渡す (読み込み前のデータのキットの試し鳴らし)
    pub(crate) fn with_def(p: &DrumParams, def: KitDef, seed: u32, sr: f32) -> Drum {
        Drum {
            p: p.clone(),
            def,
            voices: vec![DrumVoice::default(); 4],
            rev: vec![vec![]; 4],
            sr,
            clock: 0,
            rng: seed,
        }
    }
}

impl InstrumentRt for Drum {
    fn set(&mut self, index: usize, v: f32) {
        self.p.set_at(index, v);
    }

    fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (l, r) in l.iter_mut().zip(r) {
            (*l, *r) = self.next();
        }
    }

    /// pre: ノートオンを拍より早めたサンプル数 (`preroll` から曲頭で切り詰めたもの)
    fn note_on(&mut self, _: u32, midi: Option<f32>, vel: f32, _: bool, len: u32, pre: u32) {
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
        let (pv, vg) = self.p.varied();
        let p = &pv;
        let sr = self.sr;
        let tm = ((p.tune + midi.map_or(0.0, |m| m - 60.0)) / 12.0).exp2();
        let dm = p.decay.max(0.05);
        let tau = |s: f32| (-1.0 / (s * sr)).exp();
        let mut v = DrumVoice {
            active: true,
            age: self.clock,
            len: len.max(1),
            vel: vel * vg,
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
        match p.kind {
            DrumKind::Kick => {
                // (終点 Hz, 掃引の初期量 (倍), ピッチの時定数, 減衰, クリック, クリックの時定数, 歪み, 三角波, 音量)
                let k = &self.def.kick;
                let (f, sw, pt, at, click, ct, drive, tri, gain) = (
                    k.f, k.sweep, k.pitch, k.decay, k.click, k.click_t, k.drive, k.tri, k.gain,
                );
                v.f_end = f * tm;
                v.fd = v.f_end * sw;
                v.pcoef = tau(pt);
                v.acoef = tau(at * dm);
                v.namp = click * p.tone;
                v.ncoef = tau(ct);
                (v.drive, v.tri, v.gain) = (drive, tri, gain);
                // 歪みで変わる音量の補正 (basic の歪み 1.4 では 1)
                v.norm = 1.4f32.tanh() / drive.tanh();
                // アタックの歪み (docs/sound_design.md「キックのキレ」): 量は tone 0.5 で 1 倍 (tone 0 のランブルには付かない)
                let (kd, kt) = (k.punch, k.punch_t);
                v.kdrv = kd * 2.0 * p.tone;
                v.kdc = tau(kt);
            }
            DrumKind::Tom => {
                let k = &self.def.tom;
                let (f, drop, pt, at, nz, tri) = (k.f, k.drop, k.pitch, k.decay, k.noise, k.tri);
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
                let k = &self.def.snare;
                let (f, sw, pt, at, body, nb, nt, hp, tri) = (
                    k.f, k.sweep, k.pitch, k.decay, k.body, k.noise, k.noise_t, k.hp, k.tri,
                );
                if k.gate > 0.0 {
                    v.gate = (k.gate * dm * sr) as u32;
                    v.gcoef = tau(0.012);
                }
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
                let c = &self.def.clap;
                let (bp, q, win, gap, tail, lev, gain) =
                    (c.bp, c.q, c.win, c.gap, c.tail, c.level, c.gain);
                v.svf.set(bp * tm, q, sr);
                // 余韻の時定数は発音時の decay (変種を当てた値) で決める
                (v.cwin, v.cgap, v.ctail, v.clev, v.gain) =
                    (win, gap, tail * p.decay.max(0.05), lev, gain);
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
                let c = &self.def.cymbal;
                let (mix, gain) = if ride {
                    (c.ride_mix, c.ride_gain)
                } else {
                    (c.mix, c.gain)
                };
                let (fm, mm, tmul) = (c.filter, c.metal, c.decay);
                v.svf.set(fc * fm * tm * (0.6 + 0.8 * p.tone), 0.2, sr);
                // 膨らみのカーブを使う逆再生は、減衰を音長ぶん伸ばす (形は swell で付ける)
                let stretch = if p.reverse && p.swell > 0.0 {
                    v.len as f32 / sr
                } else {
                    0.0
                };
                v.acoef = tau(t * tmul * dm + stretch);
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
            DrumKind::WindChime => chime_setup(&mut v, p, sr),
            DrumKind::Riser | DrumKind::Fall => {}
        }
        let chime = p.kind == DrumKind::WindChime;
        if p.reverse && chime {
            // ステレオ (L, R 交互) で音長ぶんを合成して後ろから読む
            let n = (v.len as usize).min((REV_MAX_SEC * sr) as usize);
            let mut fwd = v.clone();
            let buf = &mut self.rev[vi];
            buf.clear();
            buf.reserve(2 * n);
            for _ in 0..n {
                let (l, r) = if fwd.active {
                    chime_tick(&mut fwd)
                } else {
                    (0.0, 0.0)
                };
                buf.extend([l, r]);
            }
            let fade = ((0.03 * sr) as usize).min(n / 2).max(1);
            for (i, x) in buf.chunks_mut(2).rev().take(fade).enumerate() {
                x.iter_mut().for_each(|x| *x *= i as f32 / fade as f32);
            }
            v.rev = true;
        } else if p.reverse {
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
            // 膨らみのカーブ: buf[j] は音長の中の位置 (len - j) / len で鳴る
            if p.swell > 0.0 {
                let len = v.len as f32;
                for (j, x) in buf.iter_mut().enumerate() {
                    *x *= ((len - j as f32) / len).powf(p.swell);
                }
            }
            v.rev = true;
        }
        self.voices[vi] = v;
    }

    fn control(&mut self, _: &Ctx) {
        let sr = self.sr;
        let k = self.p.kind;
        for v in self.voices.iter_mut().filter(|v| v.active && !v.rev) {
            sweep_ctrl(v, k, sr);
        }
    }
}

impl Drum {
    #[inline]
    fn next(&mut self) -> (f32, f32) {
        let p = &self.p;
        let sr = self.sr;
        if p.kind == DrumKind::WindChime {
            let (mut ol, mut or) = (0.0, 0.0);
            for (v, buf) in self.voices.iter_mut().zip(&self.rev).filter(|x| x.0.active) {
                let (l, r) = if v.rev {
                    let i = (v.len - v.t) as usize;
                    v.t += 1;
                    if v.t >= v.len {
                        v.active = false;
                    }
                    if i <= buf.len() / 2 {
                        (buf[2 * i - 2], buf[2 * i - 1])
                    } else {
                        (0.0, 0.0)
                    }
                } else {
                    chime_tick(v)
                };
                ol += l * v.vel;
                or += r * v.vel;
            }
            return (ol, or);
        }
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

/// ウインドチャイムの粒を決める (時刻・棒の音程・強さ・パン)。乱数はボイスの種 (シード + 発音の通し番号) から
fn chime_setup(v: &mut DrumVoice, p: &DrumParams, sr: f32) {
    let n = (p.grains as usize).clamp(1, MAX_GRAINS);
    let j = p.jitter.clamp(0.0, 1.0);
    let mut rng = v.noise ^ 0x2545_f491;
    // 演奏順 → 棒の番号 (低い順)
    let mut order: [usize; MAX_GRAINS] = std::array::from_fn(|i| i);
    match p.dir {
        ChimeDir::Up => {}
        ChimeDir::Down => order[..n].reverse(),
        ChimeDir::Random => {
            for i in (1..n).rev() {
                let k = ((rand(&mut rng) * 0.5 + 0.5) * (i + 1) as f32) as usize;
                order.swap(i, k.min(i));
            }
        }
    }
    // 一番低い棒 1.6 kHz (tune と音高で移調)。高い棒・高いモードほど短く鳴る
    let base = 1600.0 * v.tm;
    let step = if n > 1 {
        v.len as f32 / (n - 1) as f32
    } else {
        0.0
    };
    let tau0 = 0.45 * p.decay.max(0.05);
    let mut end = 0;
    for k in 0..n {
        let tube = order[k];
        let x = if n > 1 {
            tube as f32 / (n - 1) as f32
        } else {
            0.5
        };
        // 演奏順の位置 (0〜1)。粒の間隔は両端で広く中ほどで詰まり (なめらかに変わる)、強さは中ほどが山で
        // 両端は 1/4 (-12 dB)。急に鳴り始めず、急に終わらない。1.3 倍は山にした分 (平均 0.73 倍) の音量の補い
        let u = if n > 1 {
            k as f32 / (n - 1) as f32
        } else {
            0.5
        };
        let at = u + 0.35 * (TAU * u).sin() / TAU;
        let swell = 1.3 * (0.25 + 0.75 * (PI * u).sin());
        // 両端の粒は音長の頭と終わりに合わせ、間の粒だけ時刻を揺らす (揺れは小さめ: 間隔のなめらかさを保つ)
        let dt = if k == 0 || k == n - 1 {
            0.0
        } else {
            rand(&mut rng) * 0.2 * j * step
        };
        let start = (at * (n - 1) as f32 * step + dt).max(0.0) as u32;
        let f = base * ((p.range * x + rand(&mut rng) * 0.6 * j) / 12.0).exp2();
        let amp = swell * (1.0 - 0.45 * j * (rand(&mut rng) * 0.5 + 0.5));
        // 中ほど (中央寄り) の粒が大きいので、左右は以前 (±0.7) より広く振る (両端は振り切る)
        let pan = ((x * 2.0 - 1.0) * 1.05 + rand(&mut rng) * 0.25 * j).clamp(-1.0, 1.0);
        let tau = tau0 * (2000.0 / f).powf(0.3);
        let g = &mut v.grains[k];
        g.start = start;
        g.life = (tau * 9.2 * sr) as u32;
        g.att = 1.0 / (CHIME_ATTACK_SEC * sr).max(1.0);
        (g.gl, g.gr) = ((1.0 - pan).min(1.0), (1.0 + pan).min(1.0));
        for (m, &(ratio, a)) in g.m.iter_mut().zip(&CHIME_MODES) {
            let fm = f * ratio;
            // 明るさ (tone) で上のモードの量を変える。ナイキストに近いモードは鳴らさない
            let a = if fm < 0.42 * sr {
                amp * a * if ratio > 1.0 { 2.0 * p.tone } else { 1.0 }
            } else {
                0.0
            };
            let w = TAU * fm / sr;
            *m = [
                a,
                0.0,
                w.cos(),
                w.sin(),
                (-1.0 / (tau / ratio.powf(0.7) * sr)).exp(),
            ];
        }
        end = end.max(start + g.life);
    }
    v.ng = n;
    v.end = end.max(1);
}

/// ウインドチャイムを 1 サンプル進める (L, R)
#[inline]
fn chime_tick(v: &mut DrumVoice) -> (f32, f32) {
    let t = v.t;
    let (mut l, mut r) = (0.0, 0.0);
    for g in v.grains[..v.ng].iter_mut() {
        if t < g.start || t >= g.start + g.life {
            continue;
        }
        let mut s = 0.0;
        for m in g.m.iter_mut() {
            let [x, y, c, sn, d] = *m;
            m[0] = d * (x * c - y * sn);
            m[1] = d * (x * sn + y * c);
            s += m[1];
        }
        let s = s * ((t - g.start) as f32 * g.att).min(1.0);
        l += s * g.gl;
        r += s * g.gr;
    }
    v.t += 1;
    if v.t >= v.end {
        v.active = false;
    }
    (l * 0.3, r * 0.3)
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
#[inline(always)]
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
                if v.gate > 0 && v.t >= v.gate {
                    v.namp *= v.gcoef;
                    v.amp *= v.gcoef;
                }
                let n = v.svf.process(n, FilterMode::Hp);
                if v.amp < 1e-4 && v.namp < 1e-4 {
                    v.active = false;
                }
                body * v.mix + n
            } else {
                // 打った瞬間だけ歪みを深くして胴を矩形に近づける (倍音で中域のアタック。tom は kdrv 0)
                let drive = v.drive * (1.0 + v.kdrv);
                v.kdrv *= v.kdc;
                (body * drive).tanh() * v.norm * v.gain + n
            }
        }
        DrumKind::Clap => {
            // 間隔 cgap の前打ちのバースト (0.7) を cwin まで → 主バースト (1.0) + 余韻。cwin が拍の位置
            let e = if t < v.cwin {
                0.7 * (-(t % v.cgap) / 0.003).exp()
            } else {
                let u = t - v.cwin;
                (-u / 0.003).exp() * (1.0 - v.clev) + (-u / v.ctail).exp() * v.clev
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
        // ステレオなので chime_tick で鳴らす (ここには来ない)
        DrumKind::WindChime => 0.0,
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
                | DrumKind::WindChime
        )
    {
        v.active = false;
    }
    v.t += 1;
    s
}
