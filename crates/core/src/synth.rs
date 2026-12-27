//! 音源: 減算式シンセ (polyBLEP オシレータ / ユニゾン / ADSR / SVF / LFO / グライド / アルペジオ) と合成ドラム。
//!
//! ここにあるのは譜面の型 (YAML の読み書き・プリセット・キットの表) で、合成の内側は組み込みのプラグイン `synth`・`drum` (plugins-src/builtin/。docs/plugins.md 4.1.30・4.1.35)。

use crate::score::Instrument;
use ibgm_sdk::{Instrument as InstrumentRt, Param, ParamDesc, ParamMap, Value};
use serde::{Deserialize, Serialize, Serializer};

// エフェクトと共有する部品 (ibgm-dsp)
pub use ibgm_dsp::{FilterMode, LfoWave, Svf};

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
    /// ステップ型 LFO (`step` の段の値。曲頭からの拍で 1 段 `step.rate` 拍ずつ進む)
    Step,
}

/// モジュレーションの出力先。depth の単位は docs/score_format.md 参照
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
    /// フィルタのレゾナンス (reso に加算、0〜1 に制限)
    Reso,
    /// フォルマントの母音の位置 (`filter.vowel` に加算。1 で母音 1 つ分)
    Vowel,
    /// オシレータのノードへ渡す汎用の変調 `mod1`〜`mod4` (組み込みのオシレータは使わない。差し込んだオシレータが決める。
    /// docs/osc_plugin.md O4)
    Osc1,
    Osc2,
    Osc3,
    Osc4,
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
    /// uplifting トランスのリード・ベースの系統 (docs/genres/uplifting.md 15 章)
    UpliftAnthem,
    UpliftLegato,
    UpliftPluckLead,
    UpliftGateLead,
    UpliftOffBass,
    UpliftReeseRoll,
    UpliftPluckBass,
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
    /// ハードコア系の共通の部品 (docs/genres/happy-hardcore.md 7 章。happy hardcore で作り、UK hardcore・hard techno・gabber が借りる)
    HardHoover,
    HardSawStab,
    /// 歪ませる前提のダーティなミッドベース (エレクトロハウスのドロップの主役。docs/genres/electro-house.md 7 章)
    DirtyMidBass,
    /// 金属的な FM のミッドベース (フューチャーハウスのドロップの主役。docs/genres/future-house.md 7 章)。
    /// `metal_mid_bass` は比 2 (整数比で芯のある音)、`clang_mid_bass` は比 √2 (非整数比で鐘に近い金属音)
    MetalMidBass,
    ClangMidBass,
    /// スクリーチ (ロウスタイルのドロップの主役。docs/genres/rawstyle.md 7 章。gabber・UK hardcore も借りられる)
    HardScreech,
    /// hardstyle 系 (euphoric・rawstyle) のベースの系統 (docs/genres/euphoric.md 15 章)。どれもモノ (広がり 0) の 24 dB/oct。
    /// 歪みはチェーンで (`oversample: true`)
    HsRevBass,
    HsMidBass,
    HsDirtyBass,
    HsOffBass,
    HsSubBass,
    HsStepBass,
    /// euphoric のリードの芯の系統 (docs/genres/euphoric.md 15 章)。スーパーソーの層を上に重ねて使う
    EuphPluckLead,
    EuphRaveLead,
    EuphPowerLead,
    EuphFilterLead,
    /// rawstyle のスクリーチの系統 (`hard_screech` の別案。docs/genres/rawstyle.md 15 章)
    RawRiseScreech,
    RawFmScreech,
    RawYelpScreech,
    RawWahScreech,
    RawOctScreech,
    /// plugins/ から読んだプリセット (`作者/名前`。docs/plugins.md 4.1.9)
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
                    "プリセット '{name}' がありません (plugins/ のデータのプリセット)"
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
    Vec<i32>,
    Vec<f32>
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
        /// オシレータの波形の量子化のビット数 (0 = 掛けない)。N なら主オシレータ・osc2・サブの出力をそれぞれ
        /// (エンベロープ・フィルタの前、ボイスごとに) 2^N 段前後の階段にする (チップの DAC 風。折り返しは実機らしさとして許す)
        osc_bits: u32 = 0,
        /// 音量のエンベロープの量子化のビット数 (0 = 掛けない)。N ならボイスごとの音量のエンベロープ (0〜1。ベロシティ・
        /// トラックの音量を掛ける前) を 2^N − 1 刻みの階段にする (4 で 16 段。2A03 の 4 bit の音量風。段の変わり目は均さない)
        env_bits: u32 = 0,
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
        /// ユニゾンの音量を外側ほど下げる割合 (0〜1)。0 = 中央以外は一律 `uni_mix`、1 = 中央 1 から両端の `uni_mix` まで
        /// 並びの位置に比例して下げる (7 本で uni_mix 0.55 なら 0.55・0.7・0.85・1・0.85・0.7・0.55)
        uni_taper: f32 = 0.0,
        /// 2 つめのオシレータ (中央定位・ユニゾンなし)
        osc2: Wave = Wave::Saw,
        /// osc2 の音量。0 で無効
        osc2_level: f32 = 0.0,
        /// osc2 の音程 (半音、小数でデチューン)
        osc2_pitch: f32 = 0.0,
        /// osc2 のパン (-1〜1)
        osc2_pan: f32 = 0.0,
        /// osc2 の減衰 (秒、-35 dB まで)。0 なら一定。アタックだけのクリックの層に
        osc2_decay: f32 = 0.0,
        /// サブのパン (-1〜1)
        sub_pan: f32 = 0.0,
        /// サブの減衰 (秒、-35 dB まで)。0 なら一定
        sub_decay: f32 = 0.0,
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
        mods: Vec<ModRoute> = vec![],
        /// ステップ型 LFO (`mods` の `src: step` で使う)
        step: StepParams = StepParams::default(),
        /// 声 (発振器・フィルタ・音量) を内側で 4 倍のレートで回して落とす (発振器の折り返しを減らす。出力は
        /// `DOWN4_DELAY` = 32 サンプル遅れ、描画が揃える)
        oversample: bool = false
    }
);

patch_struct!(
    /// ステップ型 LFO。段の値を曲頭からの拍で 1 段 rate 拍ずつ読む (len 段で一巡。16 分 × 16 段なら 4/4 の小節の頭で 1 段目)
    StepParams, StepPatch, always [] {
        /// 1 段の長さ (拍。0.25 = 16 分)
        rate: f32 = 0.25,
        /// 使う段の数 (1〜16)
        len: u32 = 16,
        /// 段の頭で前の段から移る長さ (段の長さに対する割合。0 でもクリック避けに 4 ms は均す)
        glide: f32 = 0.0,
        /// 段の値 (-1〜1 の目安。16 個まで、足りない段は 0)
        values: Vec<f32> = vec![]
    }
);

impl StepParams {
    /// 平らなパラメータの名前 (`rate`・`len`・`glide`・`v0`〜`v15`) の値
    fn get(&self, name: &str) -> Option<f32> {
        match name {
            "rate" => Some(self.rate),
            "len" => Some(self.len as f32),
            "glide" => Some(self.glide),
            _ => {
                let i: usize = name.strip_prefix('v')?.parse().ok()?;
                Some(self.values.get(i).copied().unwrap_or(0.0))
            }
        }
    }
}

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
        lfo_period: f32 = 1.0,
        /// フィルタの前の tanh の入力の倍率 (0 = 掛けない)。0 より大きいと声を 4 倍のレートで回す
        drive: f32 = 0.0,
        /// `mode: formant` の母音の位置 (0 = A・1 = E・2 = I・3 = O・4 = U、間は連続)
        vowel: f32 = 0.0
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

plain_serde!(FilterParams, EnvParams, LfoParams, StepParams);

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
    #[cfg_attr(target_arch = "wasm32", optimize(size))]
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
            // --- uplifting トランスの系統 ---
            Preset::UpliftAnthem => {
                // アンセムのスーパーソー: saw × 11・片側 28 セント、並びを中央に寄せ (1.65 乗)、外側ほど小さく (両端 0.55)。
                // 10 kHz の 24 dB/oct で上を整える
                (s.unison, s.detune, s.detune_shape, s.spread) = (11, 0.28, 1.65, 1.0);
                (s.uni_mix, s.uni_taper) = (0.55, 1.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.005, 0.25, 0.8, 0.18);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp24, 10000.0, 0.1, 0.5, 0.3);
            }
            Preset::UpliftLegato => {
                // 歌うレガートのリード: saw × 7・片側 18 セントのモノ、70 ms のグライド、遅れて掛かるビブラート
                (s.unison, s.detune, s.detune_shape, s.spread) = (7, 0.18, 1.5, 0.8);
                (s.uni_mix, s.uni_taper) = (0.7, 1.0);
                (s.voices, s.glide) = (1, 0.07);
                (s.attack, s.decay, s.sustain, s.release) = (0.015, 0.4, 0.85, 0.22);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 5000.0, 0.15, 0.6, 0.35);
                vib(&mut s, 5.0, 0.4, 0.1);
            }
            Preset::UpliftPluckLead => {
                // プラックのリード: saw × 7 を狭く + 1 オクターブ上の矩形波を薄く、600 Hz の 24 dB/oct を 3.5 oct の
                // エンベロープで弾く。フィルタと音量の持続を少し残して、長い音も痩せきらない
                (s.unison, s.detune, s.spread) = (7, 0.1, 0.7);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.2, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.001, 0.3, 0.35, 0.08);
                (f.mode, f.cutoff, f.reso, f.env, f.decay, f.sustain) =
                    (FilterMode::Lp24, 600.0, 0.25, 3.5, 0.16, 0.3);
            }
            Preset::UpliftGateLead => {
                // 刻むリード: saw × 9 のカットオフを 16 分のステップ型 LFO で 1.2 oct 開閉する (音量は切らない)
                (s.unison, s.detune, s.detune_shape, s.spread) = (9, 0.22, 1.5, 0.9);
                (s.uni_mix, s.uni_taper) = (0.6, 1.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.003, 0.3, 0.8, 0.15);
                (f.mode, f.cutoff, f.reso) = (FilterMode::Lp24, 3500.0, 0.2);
                s.step = StepParams {
                    rate: 0.25,
                    len: 16,
                    glide: 0.15,
                    values: vec![
                        1.0, -0.6, 0.2, -0.6, 1.0, -0.6, 0.2, -1.0, 1.0, -0.6, 0.2, -0.6, 1.0, 0.2,
                        -0.6, -1.0,
                    ],
                };
                route(&mut s, ModSrc::Step, ModDst::Cutoff, 1.2);
            }
            Preset::UpliftOffBass => {
                // 裏拍のベース: saw × 3 (片側 12 セント、広げない) + サブ、700 Hz を浅いエンベロープで弾く。S 0.4 で 8 分の裏を太く
                (s.unison, s.detune, s.spread, s.sub) = (3, 0.12, 0.0, 0.4);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (1, 0.005, 0.18, 0.4, 0.08);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 700.0, 0.2, 1.5, 0.15);
            }
            Preset::UpliftReeseRoll => {
                // うなるローリング: saw × 4 (片側 22 セント、広げない) + サブ、500 Hz の 24 dB/oct を 8 拍の LFO でゆっくり動かす
                (s.unison, s.detune, s.spread, s.sub) = (4, 0.22, 0.0, 0.45);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (1, 0.002, 0.14, 0.45, 0.04);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp24, 500.0, 0.2, 1.5, 0.12);
                (f.lfo_depth, f.lfo_period) = (0.5, 8.0);
            }
            Preset::UpliftPluckBass => {
                // プラックのベース: saw + 6 セント上の矩形波 + サブ、500 Hz を 2 oct のエンベロープで弾く短い音 (S 0.1)
                (s.osc2, s.osc2_level, s.osc2_pitch, s.sub) = (Wave::Square, 0.6, 0.06, 0.4);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (1, 0.001, 0.13, 0.1, 0.04);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 500.0, 0.3, 2.0, 0.11);
            }
            // --- big room ---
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
                // 歪ませる前提のパワーコード: 明るく長く鳴る弦、歪みの前で 6 kHz 以上を落とす (折り返し対策)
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
            // --- ハードコア系 ---
            Preset::HardHoover => {
                // フーバー (レイヴの「ウォー」) の近似: パルス × 5 を広くデチューンし、遅い LFO でパルス幅を揺らす (PWM の厚み)。
                // 1 オクターブ下の saw で胴を足し、発音の頭は 2 半音下からしゃくり上げる (env2 → pitch の負)。歪み・コーラスはチェーンで
                (s.osc, s.duty, s.unison, s.detune, s.spread, s.uni_mix) =
                    (Wave::Pulse, 0.35, 5, 0.25, 0.9, 0.85);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.45, -12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.01, 0.4, 0.8, 0.25);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 3500.0, 0.2, 0.8, 0.3);
                s.lfo1 = LfoParams {
                    rate: 2.5,
                    wave: LfoWave::Triangle,
                    ..Default::default()
                };
                route(&mut s, ModSrc::Lfo1, ModDst::Pw, 0.3);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.12,
                    sustain: 0.0,
                    release: 0.05,
                };
                route(&mut s, ModSrc::Env2, ModDst::Pitch, -2.0);
            }
            Preset::HardSawStab => {
                // 8 分裏のスタブ向きの短い supersaw (ユニゾン 7 まで。描画の負荷) + 1 オクターブ上の矩形波。
                // フィルタのエンベロープで頭を明るく弾き、16 分 1 つ分で落とす
                (s.unison, s.detune, s.spread, s.uni_mix) = (7, 0.22, 0.9, 0.8);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.3, 12.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (8, 0.002, 0.25, 0.2, 0.12);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 3000.0, 0.15, 1.5, 0.12);
            }
            Preset::DirtyMidBass => {
                // saw × 3 + 1 オクターブ下の矩形 (胴を中低域に寄せる。主旋律の音域で鳴らしてもミッドベースの帯域になる)、
                // レゾナンスのあるローパスをフィルタエンベロープで弾き、16 分の LFO で開閉する (「しゃべる」ワウ)。
                // モノで短いグライド。最低域は別のトラックに任せる (sub 0)。トラックで歪ませる (drive → hardclip) 前提で、素の音は丸め
                (s.unison, s.detune, s.spread) = (3, 0.12, 0.3);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.8, -12.0);
                (s.voices, s.glide, s.attack, s.decay, s.sustain, s.release) =
                    (1, 0.015, 0.002, 0.25, 0.75, 0.05);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 700.0, 0.5, 2.5, 0.18);
                (f.lfo_depth, f.lfo_period) = (1.0, 0.25);
            }
            Preset::MetalMidBass => {
                // 比 2 の FM (矩形に近い中空の音) + 1 オクターブ上の矩形 (メタリックベースの作り: 2 つ目を +12)。
                // 発音の頭だけ変調を深くし (env2 → fm)、音程を 3 半音上から落とす (弾む「ピュン」)。硬く短いアタック、
                // 短い減衰。ローパスをフィルタエンベロープと強弱で開く。モノの短いグライド。高い音ほど変調を浅く (折り返し・耳に痛い上を抑える)
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 2.0, 1.0);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.3, 12.0);
                (s.voices, s.glide, s.attack, s.decay, s.sustain, s.release) =
                    (1, 0.02, 0.001, 0.18, 0.45, 0.04);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 2500.0, 0.3, 1.5, 0.12);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.1,
                    sustain: 0.0,
                    release: 0.05,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 3.5);
                route(&mut s, ModSrc::Env2, ModDst::Pitch, 3.0);
                route(&mut s, ModSrc::Velocity, ModDst::Cutoff, 1.0);
                route(&mut s, ModSrc::Keytrack, ModDst::Fm, -0.5);
            }
            Preset::ClangMidBass => {
                // 比 √2 の FM (側帯波が基音の整数倍に乗らない鐘の金属音) を浅めの変調で。基音を 1 オクターブ下の矩形のサブで
                // 支え (音程を聞き取りやすく)、頭は変調を深く・音程を 5 半音上から落とす。バンドパスの手前の帯域を残すローパス
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, std::f32::consts::SQRT_2, 0.7);
                (s.sub, s.sub_wave) = (0.2, Wave::Square);
                (s.voices, s.glide, s.attack, s.decay, s.sustain, s.release) =
                    (1, 0.02, 0.001, 0.15, 0.4, 0.04);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 3000.0, 0.25, 1.8, 0.1);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.08,
                    sustain: 0.0,
                    release: 0.05,
                };
                route(&mut s, ModSrc::Env2, ModDst::Fm, 4.5);
                route(&mut s, ModSrc::Env2, ModDst::Pitch, 5.0);
                route(&mut s, ModSrc::Velocity, ModDst::Cutoff, 1.0);
                route(&mut s, ModSrc::Keytrack, ModDst::Fm, -0.4);
            }
            Preset::HardScreech => {
                // スクリーチ (歪んだ高いリードの「叫び」): saw × 3 + 5 度上の矩形を、レゾナンスの強いバンドパスに通す。
                // 発音の頭は 7 半音上から 150 ms で落とし (叫んで沈む)、速い LFO で音程を細かく揺らし、遅い LFO で
                // バンドパスを動かす (声に近い帯域の移り)。2 声 (ドロップのハモリ)。歪み (hardclip) はトラックで
                (s.unison, s.detune, s.spread, s.uni_mix) = (3, 0.18, 0.6, 0.8);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.5, 7.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (2, 0.003, 0.3, 0.75, 0.08);
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Bp, 1600.0, 0.7, 1.2, 0.15);
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.15,
                    sustain: 0.0,
                    release: 0.05,
                };
                route(&mut s, ModSrc::Env2, ModDst::Pitch, 7.0);
                s.lfo1 = LfoParams {
                    rate: 7.0,
                    wave: LfoWave::Triangle,
                    ..Default::default()
                };
                route(&mut s, ModSrc::Lfo1, ModDst::Pitch, 0.25);
                s.lfo2 = LfoParams {
                    rate: 0.0,
                    sync: 2.0,
                    wave: LfoWave::Triangle,
                    ..Default::default()
                };
                route(&mut s, ModSrc::Lfo2, ModDst::Cutoff, 0.8);
            }
            // hardstyle 系のベース: 単音・グライド無し・広がり 0 (低域をモノに)
            Preset::HsRevBass
            | Preset::HsMidBass
            | Preset::HsDirtyBass
            | Preset::HsOffBass
            | Preset::HsSubBass
            | Preset::HsStepBass => {
                (s.voices, s.glide, s.spread) = (1, 0.0, 0.0);
                f.mode = FilterMode::Lp24;
                match p {
                    // リバースベース: saw × 2 の薄いデチューン + サイン。音の長さ近くまで膨らみ (A 100 ms)、離すと切れる。LP 650 Hz
                    Preset::HsRevBass => {
                        (s.unison, s.detune, s.sub) = (2, 0.08, 0.4);
                        (s.attack, s.decay, s.sustain, s.release) = (0.1, 0.1, 1.0, 0.012);
                        (f.cutoff, f.reso) = (650.0, 0.2);
                    }
                    // キックの尾と繋がるミッドベース: saw + 同じ高さの矩形波 + サイン、LP 300 Hz を 80 ms だけ 1.5 oct 開く、短い減衰
                    Preset::HsMidBass => {
                        (s.osc2, s.osc2_level, s.sub) = (Wave::Square, 0.6, 0.5);
                        (s.attack, s.decay, s.sustain, s.release) = (0.003, 0.18, 0.35, 0.03);
                        (f.cutoff, f.reso, f.env, f.decay) = (300.0, 0.2, 1.5, 0.08);
                    }
                    // 強く歪ませる前提のダーティなベース: saw × 2 + サイン、LP 550 Hz・reso 0.3 を 150 ms で 1 oct 開く
                    Preset::HsDirtyBass => {
                        (s.unison, s.detune, s.sub) = (2, 0.1, 0.3);
                        (s.attack, s.decay, s.sustain, s.release) = (0.005, 0.25, 0.7, 0.02);
                        (f.cutoff, f.reso, f.env, f.decay) = (550.0, 0.3, 1.0, 0.15);
                    }
                    // 裏拍のハードベース: saw + サイン、D 180 ms・S 0.3 の弾く形、LP 900 Hz を 120 ms で 1 oct 開く
                    Preset::HsOffBass => {
                        s.sub = 0.5;
                        (s.attack, s.decay, s.sustain, s.release) = (0.002, 0.18, 0.3, 0.04);
                        (f.cutoff, f.env, f.decay) = (900.0, 1.0, 0.12);
                    }
                    // サブ: 三角波 + サイン、LP 160 Hz (倍音はチェーンの軽い歪みで足す)
                    Preset::HsSubBass => {
                        (s.osc, s.sub) = (Wave::Triangle, 0.5);
                        (s.attack, s.decay, s.sustain, s.release) = (0.005, 0.3, 0.9, 0.05);
                        f.cutoff = 160.0;
                    }
                    // ステップのベース: saw × 2 + サイン、LP 400 Hz・reso 0.45 (作曲が 16 分のステップ型 LFO でカットオフを刻む)
                    _ => {
                        (s.unison, s.detune, s.sub) = (2, 0.08, 0.3);
                        (s.attack, s.decay, s.sustain, s.release) = (0.003, 0.2, 0.8, 0.02);
                        (f.cutoff, f.reso) = (400.0, 0.45);
                    }
                }
            }
            // euphoric のプラックのリード: saw × 4 (12 セント) + 7 セント高い saw、LP24 1.2 kHz を 140 ms で 2.5 oct 開いて 0.3 まで閉じる。芯として層の下に
            // 置くので、音量は 140 ms で 0.6 まで落として残し、弾く形はフィルタで出す (S 0 だと層との音量の釣り合いが芯ごとに崩れる)
            Preset::EuphPluckLead => {
                (s.unison, s.detune, s.spread) = (4, 0.12, 0.6);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.7, 0.07);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.002, 0.14, 0.6, 0.07);
                (f.mode, f.cutoff, f.reso, f.env, f.decay, f.sustain) =
                    (FilterMode::Lp24, 1200.0, 0.2, 2.5, 0.14, 0.3);
            }
            // スタッカートのレイヴのリード: saw × 3 (10 セント) + 同じ高さの矩形波、D 90 ms で 0.5 まで落ちる短い頭、R 30 ms、LP 4 kHz
            Preset::EuphRaveLead => {
                (s.unison, s.detune, s.spread) = (3, 0.1, 0.5);
                (s.osc2, s.osc2_level) = (Wave::Square, 0.5);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.001, 0.09, 0.5, 0.03);
                (f.mode, f.cutoff, f.env, f.decay) = (FilterMode::Lp24, 4000.0, 1.0, 0.09);
            }
            // 5 度を重ねたリード (和音のリードの近似): saw × 4 (20 セント) + 5 度上の saw、LP 6 kHz
            Preset::EuphPowerLead => {
                (s.unison, s.detune, s.spread) = (4, 0.2, 0.7);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.55, 7.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.005, 0.3, 0.8, 0.15);
                (f.mode, f.cutoff) = (FilterMode::Lp24, 6000.0);
            }
            // フィルタのリード: saw × 7 (内側に寄せた配分・外側ほど小さく)、LP24 1.5 kHz・reso 0.3 を 350 ms で 2.5 oct 開いて
            // S 0.3 まで閉じる (ビルドで開いていくリードの音)
            Preset::EuphFilterLead => {
                (s.unison, s.detune, s.detune_shape, s.spread) = (7, 0.25, 1.6, 0.8);
                (s.uni_mix, s.uni_taper) = (0.6, 1.0);
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.005, 0.3, 0.8, 0.15);
                (f.mode, f.cutoff, f.reso, f.env, f.decay, f.sustain) =
                    (FilterMode::Lp24, 1500.0, 0.3, 2.5, 0.35, 0.3);
            }
            // rawstyle のスクリーチの別案。どれも 2 声、歪みはチェーンで
            Preset::RawRiseScreech
            | Preset::RawFmScreech
            | Preset::RawYelpScreech
            | Preset::RawWahScreech
            | Preset::RawOctScreech => {
                (s.voices, s.attack, s.decay, s.sustain, s.release) = (2, 0.003, 0.3, 0.8, 0.08);
                let pitch_env = |s: &mut SynthParams, decay: f32, depth: f32| {
                    s.env2 = EnvParams {
                        attack: 0.001,
                        decay,
                        sustain: 0.0,
                        release: 0.05,
                    };
                    route(s, ModSrc::Env2, ModDst::Pitch, depth);
                };
                let fast_vib = |s: &mut SynthParams, rate: f32, depth: f32| {
                    s.lfo1 = LfoParams {
                        rate,
                        wave: LfoWave::Triangle,
                        ..Default::default()
                    };
                    route(s, ModSrc::Lfo1, ModDst::Pitch, depth);
                };
                match p {
                    // 下からしゃくり上げる: saw × 7 を広く、1 オクターブ下から 80 ms で上がる + 20 Hz の細かい揺れ、
                    // 共鳴の強いバンドパス 1.8 kHz を発音ごとに 1.5 oct 弾く
                    Preset::RawRiseScreech => {
                        (s.unison, s.detune, s.spread, s.uni_mix) = (7, 0.25, 0.6, 0.7);
                        let f = &mut s.filter;
                        (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                            (FilterMode::Bp, 1800.0, 0.75, 1.5, 0.2);
                        pitch_env(&mut s, 0.08, -12.0);
                        fast_vib(&mut s, 20.0, 0.15);
                    }
                    // FM のスクリーチ: 比 2 の FM を頭 60 ms で深くし、1 オクターブ上から 60 ms で落とす、バンドパス 2.8 kHz
                    Preset::RawFmScreech => {
                        (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 2.0, 2.5);
                        (s.unison, s.detune, s.spread) = (2, 0.1, 0.5);
                        let f = &mut s.filter;
                        (f.mode, f.cutoff, f.reso) = (FilterMode::Bp, 2800.0, 0.6);
                        pitch_env(&mut s, 0.06, 12.0);
                        route(&mut s, ModSrc::Env2, ModDst::Fm, 4.0);
                        fast_vib(&mut s, 7.0, 0.2);
                    }
                    // 長く落ちる「yelp」: saw × 3 + 1 オクターブ上の saw、1 オクターブ上から 300 ms で落とす、LP24 2.2 kHz・
                    // reso 0.55 を 300 ms で 1.5 oct 弾く、遅れて掛かる 6 Hz の揺れ
                    Preset::RawYelpScreech => {
                        (s.unison, s.detune, s.spread) = (3, 0.15, 0.6);
                        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.6, 12.0);
                        let f = &mut s.filter;
                        (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                            (FilterMode::Lp24, 2200.0, 0.55, 1.5, 0.3);
                        pitch_env(&mut s, 0.3, 12.0);
                        fast_vib(&mut s, 6.0, 0.3);
                        s.lfo1.delay = 0.15;
                    }
                    // 声のような開閉: saw × 3 + 1 オクターブ上の矩形波、LP24 900 Hz・reso 0.8 を 16 分 (0.25 拍) の LFO で
                    // 2 oct 開閉、頭は 7 半音上から 120 ms で落とす
                    Preset::RawWahScreech => {
                        (s.unison, s.detune, s.spread) = (3, 0.15, 0.6);
                        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.4, 12.0);
                        let f = &mut s.filter;
                        (f.mode, f.cutoff, f.reso) = (FilterMode::Lp24, 900.0, 0.8);
                        pitch_env(&mut s, 0.12, 7.0);
                        s.lfo2 = LfoParams {
                            rate: 0.0,
                            sync: 0.25,
                            wave: LfoWave::Triangle,
                            ..Default::default()
                        };
                        route(&mut s, ModSrc::Lfo2, ModDst::Cutoff, 2.0);
                    }
                    // 1 オクターブ上の saw を逆向きにずらして重ねた生の saw (フィルタは高域を整えるだけ)、5 半音下から 100 ms で
                    // しゃくり上げ、9 Hz の深い揺れ
                    _ => {
                        (s.unison, s.detune, s.spread) = (2, 0.3, 0.6);
                        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.8, 12.15);
                        let f = &mut s.filter;
                        (f.mode, f.cutoff) = (FilterMode::Lp24, 6000.0);
                        pitch_env(&mut s, 0.1, -5.0);
                        fast_vib(&mut s, 9.0, 0.35);
                    }
                }
            }
            // 上で返している
            Preset::Data(_) => {}
        }
        // 2A03 のパルスの音量は 4 bit (16 段): 立ち上がり・減衰を階段にする。三角波 (ChipTri) は音量の制御が無い
        // (鳴る / 止まるだけ) ので掛けない
        if matches!(
            p,
            Preset::ChipSquare
                | Preset::ChipLead
                | Preset::ChipPulse12
                | Preset::ChipPwmLead
                | Preset::ChipPwmSweep
                | Preset::ChipDutyCycle
        ) {
            s.env_bits = 4;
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
    ks_damp,
    uni_taper,
    osc2_pan,
    osc2_decay,
    sub_pan,
    sub_decay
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
    lfo_period,
    drive,
    vowel
});
params!(EnvParams {
    attack,
    decay,
    sustain,
    release
});
params!(LfoParams { rate, sync, delay });

impl SynthParams {
    /// 数値のプロパティを名前で読む。"filter.cutoff" "lfo1.rate" "env2.decay" のような入れ子の名前も受け付ける (mods は除く)
    pub fn num(&self, name: &str) -> Option<f32> {
        let Some((head, rest)) = name.split_once('.') else {
            return self.get(name);
        };
        match head {
            "filter" => self.filter.get(rest),
            "env2" => self.env2.get(rest),
            "lfo1" => self.lfo1.get(rest),
            "lfo2" => self.lfo2.get(rest),
            "step" => self.step.get(rest),
            _ => None,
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
    /// ガバ (J-core): 高く掃引して終点を高め (62 Hz) に置き、胴を強く歪ませた (矩形に近い)「ドゥフ」の尾のキック、
    /// 薄いクラップ、明るいハット
    Gabber,
    /// ブレイクビーツ: タイトで短いキック、明るく短いスネア (ゴーストノート向き)、乾いた短いハット
    Break,
    /// ハードコア (happy hardcore・UK hardcore): gabber の変種。歪みを抑えて尾を短くし (裏のベースと重ならない)、
    /// 終点を少し下げてきれいな胴を残す。クラップ・ハットは gabber より明るい
    Hardcore,
    /// ロウスタイル (rawstyle。gabber・UK hardcore も借りられる): hard の変種。掃引を速く大きく (頭の音程が速く落ちる)、
    /// 胴を hard の倍近く歪ませて尾を長く (拍の 8〜9 割まで鳴る、音程の残る尾)。クラップは乾いて短く
    Raw,
    /// TR-808 風 (acid house・future bass。trap も借りられる): 低い正弦波の長い尾のキック (音程の落ちは短く浅い、クリック弱め、
    /// 歪みはごく軽く)、短い胴 + 明るいノイズのスネア、4 発 + 余韻のクラップ、金属的で細いハット (6 本の矩形波の比が 808 と同じ)
    Tr808,
    /// TR-707 風: 生ドラムを録った短い PCM。締まって中域の出たキック、丸い胴のスネア、電子的で乾いたクラップ、短いハット
    Tr707,
    /// 生ドラム寄り (P8): 膜の振動モード 8 本の胴 + 響き線のスネア、モード 6 本のタム、FM の金物、
    /// サブを歪ませずアタックだけを歪ませるキック (帯域分け 150 Hz)。ジャンルはキットの性格を残したまま
    /// スネア・タム・金物だけをこの作り方に替えて使う (`DrumParams::live`)
    Live,
    /// plugins/ から読んだキット (`作者/名前`。docs/plugins.md 4.1.9)
    Data(&'static str),
}

impl DrumKit {
    pub(crate) const BUILTIN: [(DrumKit, &'static str); 20] = [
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
        (DrumKit::Gabber, "gabber"),
        (DrumKit::Break, "break"),
        (DrumKit::Hardcore, "hardcore"),
        (DrumKit::Raw, "raw"),
        (DrumKit::Tr808, "808"),
        (DrumKit::Tr707, "707"),
        (DrumKit::Live, "live"),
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
    pub(crate) fn def(self) -> KitDef {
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
                "キット '{name}' がありません (plugins/ のデータのキット)"
            ))),
            None => {
                const NAMES: [&str; 20] = [
                    "basic", "house", "trance", "bigroom", "euro", "chip", "techno", "deep", "dub",
                    "retro", "disco", "psy", "hard", "gabber", "break", "hardcore", "raw", "808",
                    "707", "live",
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
        punch: f32 = 0.0, punch_t: f32 = 0.0,
        /// 帯域分け (Hz、0 で分けない): これより下 (サブ) は歪ませず、上 (アタック) だけを歪ませる
        split: f32 = 0.0
    }
);

patch_struct!(
    /// キット: タム
    TomDef, TomPatch, always [] {
        f: f32 = 110.0, drop: f32 = 0.8, pitch: f32 = 0.06, decay: f32 = 0.15, noise: f32 = 0.2, tri: bool = false,
        /// 胴を膜の振動モード (減衰する正弦波) の何本で鳴らすか (0〜8、0 で 1 本の胴)
        modes: f32 = 0.0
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
        gate: f32 = 0.0,
        /// 胴のモードの本数 (0〜8、0 で 1 本の胴)・響き線のノイズの量 (胴の包絡に追う帯域ノイズ、0 で無し)
        modes: f32 = 0.0, wires: f32 = 0.0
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
        filter: f32 = 1.0, mix: f32 = 0.4, ride_mix: f32 = 0.8, metal: f32 = 1.0, decay: f32 = 1.0, gain: f32 = 1.0, ride_gain: f32 = 1.0,
        /// 金属音を FM で作るときの変調指数 (0 で矩形波 6 本)
        fm: f32 = 0.0
    }
);

params!(KickDef {
    f,
    sweep,
    pitch,
    decay,
    click,
    click_t,
    drive,
    gain,
    punch,
    punch_t,
    split
});
params!(TomDef {
    f,
    drop,
    pitch,
    decay,
    noise,
    modes
});
params!(SnareDef {
    f,
    sweep,
    pitch,
    decay,
    body,
    noise,
    noise_t,
    hp,
    gate,
    modes,
    wires
});
params!(ClapDef {
    bp,
    q,
    win,
    gap,
    tail,
    level,
    gain
});
params!(CymbalDef {
    filter,
    mix,
    ride_mix,
    metal,
    decay,
    gain,
    ride_gain,
    fm
});

/// キットの合成の値 (種類ごとの表)。組み込みの 20 種は `builtin_kit`、データのキットは base の値に部分上書き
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
        // 終点を高め (62 Hz) に置き、大きく掃引。強い歪みで矩形に近い胴の「ドゥフ」を 8 分の手前まで保つ
        K::Gabber => (62.0, 10.0, 0.022, 0.1, 1.0, 0.003, 9.0, false, 0.5),
        // タイトで短い (ブレイクビーツのシンコペーションで次の打点と重ならない)
        K::Break => (55.0, 6.0, 0.016, 0.1, 0.9, 0.0025, 1.6, false, 0.95),
        // gabber より終点を下げ (56 Hz)、歪みを半分に、減衰を短く (8 分裏のベースの前に落ちる)
        K::Hardcore => (56.0, 9.0, 0.02, 0.08, 1.0, 0.003, 4.5, false, 0.6),
        // hard より掃引を大きく速く (頭の「トーン」が短く落ちる)、胴を強く歪ませて減衰を長く (音程の残る長い尾)
        K::Raw => (48.0, 13.0, 0.02, 0.11, 1.1, 0.003, 10.0, false, 0.45),
        // 低い正弦波の長い尾 (bigroom より長い)。音程の落ちは短く浅く (2.2 倍から 12 ms)、クリックは弱く、歪みはごく軽く
        K::Tr808 => (50.0, 2.2, 0.012, 0.3, 0.15, 0.0015, 1.1, false, 0.8),
        // 終点を高めに置いて掃引を浅く (胴の中域が出る)、短く切る
        K::Tr707 => (62.0, 5.2, 0.018, 0.09, 1.0, 0.002, 1.8, false, 0.95),
        // 締まった生寄りのキック (55 Hz、ビーター音のクリック強め)。アタックの歪みは 150 Hz より上だけ (`split`)
        K::Live => (55.0, 5.0, 0.02, 0.13, 0.8, 0.003, 1.3, false, 1.0),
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
        split: if kit == K::Live { LIVE_SPLIT } else { 0.0 },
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
        K::Gabber => (100.0, 1.2, 0.05, 0.16, 0.25, false),
        K::Break => (130.0, 0.6, 0.04, 0.14, 0.15, false),
        K::Hardcore => (110.0, 1.0, 0.05, 0.15, 0.2, false),
        K::Raw => (85.0, 1.3, 0.05, 0.2, 0.25, false),
        // 正弦波に近い丸いタム (音程の落ちは小さく、ノイズはわずか)
        K::Tr808 => (130.0, 0.45, 0.04, 0.2, 0.04, false),
        // 録ったアコースティックのタム (少しシモンズ寄りの落ち)
        K::Tr707 => (125.0, 0.5, 0.05, 0.14, 0.08, false),
        // 生のタム: 音程の落ちは小さく (打った直後の張力の増え分だけ)、胴は長め
        K::Live => (110.0, 0.25, 0.05, 0.17, 0.08, false),
        K::Data(_) => unreachable!(),
    };
    let tom = TomDef {
        f,
        drop,
        pitch,
        decay,
        noise,
        tri,
        modes: match kit {
            K::Live => 6.0,
            K::Tr707 => 4.0,
            _ => 0.0,
        },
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
        K::Gabber => (190.0, 150.0, 0.01, 0.05, 0.6, 0.5, 0.1, 1800.0, false),
        // 高めの胴・短いノイズ (ゴーストノートが前のスネアの尾に埋もれない)。乾いて明るい
        K::Break => (215.0, 140.0, 0.007, 0.04, 0.55, 0.55, 0.075, 2400.0, false),
        K::Hardcore => (200.0, 150.0, 0.009, 0.05, 0.6, 0.5, 0.11, 1800.0, false),
        K::Raw => (190.0, 150.0, 0.01, 0.05, 0.6, 0.5, 0.1, 1800.0, false),
        // 短い胴 (238 Hz。808 の胴鳴り 2 本のうち低い方。2 本目は作れない) + 明るく短いノイズ (HPF 高め)
        K::Tr808 => (238.0, 60.0, 0.008, 0.06, 0.5, 0.55, 0.075, 2600.0, false),
        // 録った生のスネア: 丸い胴、尾は短く切れる
        K::Tr707 => (190.0, 50.0, 0.008, 0.075, 0.5, 0.4, 0.07, 1500.0, false),
        // 生のスネア: 胴の (0,1) を 180 Hz に (Synth Secrets の実測)、胴は長めで掃引は小さく、HP のノイズは控えめにして
        // 響き線 (`wires`) で埋める
        K::Live => (180.0, 30.0, 0.008, 0.1, 0.42, 0.3, 0.09, 1800.0, false),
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
        modes: match kit {
            K::Live => 8.0,
            K::Tr707 => 5.0,
            _ => 0.0,
        },
        wires: match kit {
            K::Live => 0.6,
            K::Tr707 => 0.3,
            _ => 0.0,
        },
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
        K::Gabber => (1.1, if ride { 0.7 } else { 0.4 }, 1.1, 0.9, 1.0),
        // 乾いて短い
        K::Break => (1.15, if ride { 0.6 } else { 0.3 }, 1.0, 0.75, 1.0),
        // 明るく短め (裏のオープンハットが前に出る)
        K::Hardcore => (1.15, if ride { 0.7 } else { 0.35 }, 1.1, 0.9, 1.0),
        // 明るく金属的 (キックの尾が低域と中域を占めるので、高域はハットが受け持つ)
        K::Raw => (1.15, if ride { 0.7 } else { 0.4 }, 1.15, 0.9, 1.0),
        // 矩形波 6 本 (金属音の周波数の倍率 1 = 808 の比) を主に、ノイズは少なく、細く (フィルタ高め)。矩形波の和は HPF で
        // 多く削れるので音量で basic に揃える (ライドは ride_gain)
        K::Tr808 => (
            1.25,
            if ride { 0.85 } else { 0.7 },
            1.0,
            0.9,
            if ride { 1.1 } else { 2.1 },
        ),
        // 録ったシンバル 1 枚を短く切ったもの
        K::Tr707 => (
            1.05,
            if ride { 0.75 } else { 0.5 },
            1.0,
            0.7,
            if ride { 0.8 } else { 1.38 },
        ),
        // FM の金物 (`fm`) を主に。少し長め
        K::Live => (
            1.0,
            if ride { 0.8 } else { 0.55 },
            1.0,
            1.1,
            if ride { 0.8 } else { 1.38 },
        ),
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
        fm: if matches!(kit, K::Live | K::Tr707) {
            3.0
        } else {
            0.0
        },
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

/// キットのスネア・タム・金物を、キット live の作り方に替えた値 (`DrumParams::live`)。音程はキットのまま。もうその作り方の部品 (live・データのキット) は変えない。ソロの RMS は替える前と ±1.5 dB (render.rs の `live_parts_levels`)
fn live_def(def: &KitDef) -> KitDef {
    let mut d = def.clone();
    let s = &mut d.snare;
    if s.modes == 0.0 && !s.tri {
        // 胴は長く、掃引は小さく (打った直後の張力の増え分だけ)、HP のノイズを減らした分を響き線で埋める
        (s.modes, s.wires) = (8.0, 0.7);
        s.sweep *= 0.5;
        s.decay = (s.decay * 2.5).min(0.13);
        s.body *= 0.6;
        s.hp *= 0.8;
        // ゲートリバーブのスネアはノイズの尾が残響の役なので減らさない
        if s.gate == 0.0 {
            s.noise *= 0.68;
        }
    }
    let t = &mut d.tom;
    if t.modes == 0.0 && !t.tri {
        t.modes = 6.0;
        t.drop *= 0.7;
        t.decay *= 1.12;
    }
    let c = &mut d.cymbal;
    if c.fm == 0.0 && c.mix > 0.0 {
        // 金属音の割合は、キットごとの違いを半分残して増やす。大きさは前の割合で変わるので、ソロの RMS が揃う直線で直す
        c.fm = 3.0;
        // 矩形波の音程を上げて硬くするための倍率。FM は元から 4 倍上なので掛けない
        c.metal = 1.0;
        let (m, r) = (c.mix, c.ride_mix);
        c.mix = 0.42 + 0.48 * m;
        c.gain *= 1.84 - 1.08 * m;
        c.ride_mix = 0.5 + 0.5 * r;
        c.ride_gain *= 1.55 - 1.13 * r;
    }
    d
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
    /// 生ドラム寄りに鳴らす (snare・tom・hat・open_hat・crash・ride)。音程・長さ・ゲートなどのキットの性格は残し、
    /// 作り方だけをキット live のもの (膜のモードの胴・響き線・FM の金物) に替える (`live_def`)
    pub live: bool,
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
    /// clap・hat・open_hat・crash・ride の左右の広がり (0〜1、0 でモノラル)。部分音・クラップのバーストを左右に振り、
    /// 左右のノイズの相関を 1 − spread にする
    pub spread: f32,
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
            live: false,
            reverse: false,
            swell: 0.0,
            grains: 12,
            range: 24.0,
            dir: ChimeDir::Up,
            jitter: 0.3,
            spread: DRUM_SPREAD,
        }
    }
}

/// キット live のキックの帯域分け (Hz)。サブ (〜100 Hz) を歪みから外し、掃引の頭 (275 Hz から) の大半は上の帯域に入る
const LIVE_SPLIT: f32 = 150.0;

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
        // 薄く高い (キックの歪みの帯域を避ける)
        K::Gabber => (1400.0, 0.4, 0.024, 0.008, 0.1, 0.55, 0.95),
        K::Break => (1300.0, 0.4, 0.026, 0.009, 0.1, 0.55, 1.0),
        K::Hardcore => (1300.0, 0.35, 0.028, 0.009, 0.12, 0.6, 0.95),
        // 乾いて短く高め (キックの尾の歪みの帯域を避ける)
        K::Raw => (1500.0, 0.4, 0.022, 0.008, 0.09, 0.55, 0.95),
        // 前打ち 3 発 + 主バーストの 4 発、余韻は少し長め
        K::Tr808 => (1100.0, 0.35, 0.03, 0.01, 0.15, 0.65, 1.0),
        // 前打ちが少なく余韻の短い、電子的なクラップ
        K::Tr707 => (1450.0, 0.45, 0.02, 0.01, 0.08, 0.5, 1.1),
        K::Live => (1250.0, 0.4, 0.032, 0.008, 0.12, 0.6, 1.0),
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
        K::Gabber => (3.0, 0.02),
        K::Break => (2.0, 0.01),
        K::Hardcore => (3.0, 0.015),
        K::Raw => (3.0, 0.02),
        // ごく軽く (正弦波の胴を保つ)
        K::Tr808 => (0.5, 0.006),
        K::Tr707 => (3.0, 0.012),
        K::Live => (3.0, 0.015),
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
        // big room は長い尾が型 (`bigroom_sound` の 450 ms) なので短くしない
        (D::Kick, K::Bigroom | K::Hard | K::Gabber | K::Hardcore | K::Raw) => {
            [(0.0, 1.0, -0.2, 0.0), (0.0, 1.0, 0.15, 0.0)]
        }
        (D::Kick, K::Techno | K::Dub) => [(0.0, 1.0, -0.2, 0.0), (0.0, 0.88, 0.15, 0.0)],
        // トランスは終点を 56 Hz 以下に置く (`uplifting_sound`) ので音程は上げない
        (D::Kick, K::Trance) => [(0.0, 1.02, -0.35, 0.0), (0.0, 0.85, 0.15, 0.0)],
        // 707 は元からクリックが強いので、タイトな側 (キック・スネア) は明るくしない (頭が重なってピークが上がる)
        (D::Kick, K::Tr707) => [(0.0, 1.02, -0.35, 0.0), (1.0, 0.85, -0.05, -1.0)],
        // 1: 丸い (クリックとアタック弱め) / 2: 短くタイト (高め・アタック強め)。どちらも `kick_punch` の基準の中
        (D::Kick, _) => [(0.0, 1.02, -0.35, 0.0), (1.0, 0.85, 0.15, 0.0)],
        (D::Snare, K::Tr707) => [(-1.5, 1.2, -0.1, 0.0), (2.0, 0.8, 0.0, -1.4)],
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

serialize_non_default!(DrumParams {
    kind;
    tune,
    decay,
    tone,
    noise,
    attack,
    kit,
    var,
    live,
    reverse,
    swell,
    grains,
    range,
    dir,
    jitter,
    spread
});
params!(DrumParams {
    tune,
    decay,
    tone,
    attack,
    range,
    jitter,
    spread
});

/// ドラムの左右の広がり (`spread`) の既定値
pub const DRUM_SPREAD: f32 = 0.3;

/// 譜面の音源の定義から実行時の音源を作る (組み込みのシンセとドラム、登録簿の音源)。
/// 組み込みは譜面の型を平らなパラメータの並びに写して、組み込みの WASM のシンセ・ドラム (元のソースは plugins-src/builtin/synth・drum) に渡す
#[cfg_attr(target_arch = "wasm32", optimize(size))]
pub(crate) fn new_instrument(
    spec: &Instrument,
    seed: u32,
    sr: f32,
) -> Result<Box<dyn InstrumentRt>, String> {
    let seed = seed | 1;
    Ok(match spec {
        Instrument::Synth(p) => crate::wasm::synth().create(&synth_map(p)?, sr, seed)?,
        Instrument::Drum(p) => drum(p, &p.kit.def(), seed, sr)?,
        Instrument::Plugin(p) => Box::new(Guarded {
            name: p.kind.name().to_string(),
            inst: p.kind.create(&p.params, sr, seed)?,
            warned: false,
        }),
    })
}

/// キットの値を直接渡してドラムを作る (読み込み前のデータのキットの試し鳴らしにも使う)
pub(crate) fn drum(
    p: &DrumParams,
    def: &KitDef,
    seed: u32,
    sr: f32,
) -> Result<Box<dyn InstrumentRt>, String> {
    crate::wasm::drum().create(&drum_map(p, def), sr, seed)
}

/// 選択肢のパラメータ name の i 番目の選択肢 (譜面の enum の並びと同じ。`choice_names_match_score` が確かめる)
pub(crate) fn option(desc: &[ParamDesc], name: &str, i: usize) -> &'static str {
    match desc.iter().find(|d| d.name == name).map(|d| d.default) {
        Some(Param::Choice(_, all)) => all[i],
        _ => panic!("組み込みの音源に選択肢のパラメータ '{name}' がありません"),
    }
}

/// 平らなパラメータの並びの name の値を v にする (並びに無い名前は書き間違いなので止める)
fn put(m: &mut ParamMap, name: &str, v: Value) {
    let slot = m.0.iter_mut().find(|(n, _)| *n == name);
    slot.unwrap_or_else(|| panic!("synth・drum のパラメータに '{name}' がありません"))
        .1 = v;
}

/// シンセの譜面の型 → 組み込みのシンセ (`synth`) の平らなパラメータの並び
#[cfg_attr(target_arch = "wasm32", optimize(size))]
pub(crate) fn synth_map(p: &SynthParams) -> Result<ParamMap, String> {
    let desc = crate::wasm::synth().params();
    let max = desc.iter().filter(|d| d.name.ends_with(".src")).count();
    if p.mods.len() > max {
        return Err(format!("mods は {max} 本までです ({} 本)", p.mods.len()));
    }
    let steps = desc.iter().filter(|d| d.name.starts_with("step.v")).count();
    if p.step.values.len() > steps {
        return Err(format!(
            "step.values は {steps} 個までです ({} 個)",
            p.step.values.len()
        ));
    }
    let mut m = ParamMap::defaults(desc);
    let text = |s: &str| Value::Text(s.into());
    let opt = |name: &str, i: usize| text(option(desc, name, i));
    for (name, v) in &mut m.0 {
        *v = match *name {
            "osc" => text(p.osc.name()),
            "osc2" => text(p.osc2.name()),
            "sub_wave" => text(p.sub_wave.name()),
            "pw_steps" => Value::Int(p.pw_steps.into()),
            "osc_bits" => Value::Int(p.osc_bits.into()),
            "env_bits" => Value::Int(p.env_bits.into()),
            "oversample" => Value::Bool(p.oversample),
            "unison" => Value::Int(p.unison.into()),
            "voices" => Value::Int(p.voices.into()),
            "arp" => text(
                &p.arp
                    .iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
            ),
            "curve" => opt(name, p.curve as usize),
            "filter.mode" => opt(name, p.filter.mode as usize),
            "lfo1.wave" => opt(name, p.lfo1.wave as usize),
            "lfo2.wave" => opt(name, p.lfo2.wave as usize),
            n => match n.strip_prefix("mods.").and_then(|x| x.split_once('.')) {
                Some((i, f)) => match (p.mods.get(i.parse::<usize>().unwrap_or(usize::MAX)), f) {
                    (None, _) => continue,
                    // src の選択肢の頭は割り当ての無い欄の none
                    (Some(r), "src") => opt(name, r.src as usize + 1),
                    (Some(r), "dst") => opt(name, r.dst as usize),
                    (Some(r), _) => Value::Num(r.depth),
                },
                None => Value::Num(p.num(n).unwrap_or_else(|| {
                    panic!("synth のパラメータ '{n}' が SynthParams にありません")
                })),
            },
        };
    }
    Ok(m)
}

/// ドラムの譜面の型とキットの値 → 組み込みのドラム (`drum`) の平らなパラメータの並び。部品の変種 (`var`) の表はここで引く
#[cfg_attr(target_arch = "wasm32", optimize(size))]
pub(crate) fn drum_map(p: &DrumParams, def: &KitDef) -> ParamMap {
    let live = p.live.then(|| live_def(def));
    let def = live.as_ref().unwrap_or(def);
    let desc = crate::wasm::drum().params();
    let mut m = ParamMap::defaults(desc);
    let opt = |name: &str, i: usize| Value::Text(option(desc, name, i).into());
    put(&mut m, "kind", opt("kind", p.kind as usize));
    put(&mut m, "noise", opt("noise", p.noise as usize));
    put(&mut m, "dir", opt("dir", p.dir as usize));
    put(&mut m, "var", Value::Int(p.var.into()));
    put(&mut m, "reverse", Value::Bool(p.reverse));
    put(&mut m, "grains", Value::Int(p.grains.into()));
    put(&mut m, "swell", Value::Num(p.swell));
    for n in DrumParams::PARAMS {
        put(&mut m, n, Value::Num(p.get(n).unwrap()));
    }
    // 変種: 音程・減衰・tone のずれと音量の倍率 (var 0 では使わない)
    if p.var != 0 {
        let (dt, md, dtone, db) = drum_var(p.kit.builtin(), p.kind, p.var);
        put(&mut m, "var_tune", Value::Num(dt));
        put(&mut m, "var_decay", Value::Num(md));
        put(&mut m, "var_tone", Value::Num(dtone));
        put(&mut m, "var_gain", Value::Num(10f32.powf(db / 20.0)));
    }
    for (g, tri) in [
        ("kick", def.kick.tri),
        ("tom", def.tom.tri),
        ("snare", def.snare.tri),
    ] {
        put(&mut m, &format!("{g}.tri"), Value::Bool(tri));
    }
    for (name, v) in &mut m.0 {
        let Some((g, f)) = name.split_once('.') else {
            continue;
        };
        let x = match g {
            "kick" => def.kick.get(f),
            "tom" => def.tom.get(f),
            "snare" => def.snare.get(f),
            "clap" => def.clap.get(f),
            "cymbal" => def.cymbal.get(f),
            _ => None,
        };
        if let Some(x) = x {
            *v = Value::Num(x);
        }
    }
    m
}

/// 第三者の音源の出力の検査 (エフェクトと同じ: NaN・無限大・±`GUARD_LIMIT` を超えたら、その区間を無音にして 1 回だけ知らせる)。
/// 組み込みは検査しない
struct Guarded {
    name: String,
    inst: Box<dyn InstrumentRt>,
    warned: bool,
}

impl InstrumentRt for Guarded {
    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool, len: u32) {
        self.inst.note_on(id, midi, vel, legato, len);
    }
    fn latency(&self) -> u32 {
        self.inst.latency()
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

/// オートメーションの名前 → 実行時の音源の `set` の番号 (数値でない・無い名前なら None)。
/// 組み込みは `synth`・`drum` のパラメータの並びの位置 (シンセの mods は使っている欄だけ、ドラムは `DrumParams::PARAMS` だけ)
pub(crate) fn param_index(spec: &Instrument, name: &str) -> Option<usize> {
    use crate::fx::num_index;
    match spec {
        Instrument::Synth(p) => {
            if let Some(i) = name.strip_prefix("mods.").and_then(|x| x.split_once('.')) {
                i.0.parse::<usize>().ok().filter(|&i| i < p.mods.len())?;
            }
            num_index(crate::wasm::synth().params(), name)
        }
        Instrument::Drum(_) => DrumParams::PARAMS
            .contains(&name)
            .then(|| num_index(crate::wasm::drum().params(), name))?,
        Instrument::Plugin(p) => num_index(p.kind.params(), name),
    }
}

/// ゲートリバーブのスネア (キット retro) のゲートが閉じるまでの長さ (秒、decay で伸縮)。80 年代の定番は 150〜250 ms
pub(crate) const GATE_SEC: f32 = 0.2;
