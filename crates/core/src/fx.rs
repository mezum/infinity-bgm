//! エフェクト。トラック / マスターの `fx:` に **書いた順に直列で** 掛かる (同じ種類を何個でも挿せる)。
//! トラックの信号の流れ: 音源 → fx[0] → fx[1] → … → volume / pan → マスターの fx → リミッタ。
//!
//! 係数の更新は制御レート (`control`、32 サンプルごと) で行い、LFO の値は制御ブロック内で直線補間する。
//! 状態は全てサンプル単位で進むので、ブロックサイズに関係なく同じ入力からは同じ出力になる。

use crate::render::Ctx;
use crate::synth::{FilterMode, LfoWave};
use ibgm_sdk::{
    BlockEvent, Effect, EffectKind, MAX_BLOCK, Param, ParamDesc, ParamMap, Registry, Value,
};
use serde::de::{self, IntoDeserializer, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::marker::PhantomData;
use std::sync::LazyLock;

/// 譜面に書くエフェクト定義 (`type:` で種類を選ぶ)。組み込みの 17 種と、登録簿 ([`registry`]) のプラグイン
#[derive(Debug, Clone, PartialEq)]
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
    Comp(Comp),
    Flanger(Flanger),
    Phaser(Phaser),
    Tremolo(Tremolo),
    Ringmod(Ringmod),
    Haas(Haas),
    Notepan(Notepan),
    /// 登録簿のエフェクト (`ibgm-sdk` の `EffectKind`)
    Plugin(PluginFx),
}

macro_rules! fx_spec_dispatch {
    ($($v:ident($t:ty) => $n:literal),* $(,)?) => {
        /// 組み込みのエフェクトの `type:` の名前
        pub(crate) const BUILTIN: &[&str] = &[$($n),*];

        impl FxSpec {
            /// `type:` に書く名前
            pub fn name(&self) -> &'static str {
                match self { $(FxSpec::$v(_) => $n,)* FxSpec::Plugin(p) => p.kind.name() }
            }
            /// 数値プロパティを名前で書き換える (未知の名前なら false)
            pub fn set(&mut self, name: &str, v: f32) -> bool {
                match self { $(FxSpec::$v(p) => p.set(name, v),)* FxSpec::Plugin(p) => p.set(name, v) }
            }
            /// パラメータの名前と値 (組み込みは構造体のフィールドの順、プラグインは `params()` の順)
            fn values(&self) -> Vec<(&'static str, Value)> {
                match self { $(FxSpec::$v(p) => p.values(),)* FxSpec::Plugin(p) => p.params.0.clone() }
            }
            /// 組み込みの種類 (`BUILTIN` にある名前) のパラメータを、`type:` を除いた項目から読む
            fn builtin<E: de::Error>(ty: &str, rest: Vec<(String, Raw)>) -> Result<FxSpec, E> {
                let d = de::value::MapDeserializer::new(rest.into_iter());
                match ty {
                    $($n => <$t>::deserialize(d).map(FxSpec::$v),)*
                    _ => unreachable!("組み込みでない種類 {ty}"),
                }
            }
        }

        /// 組み込みの書き出し (`type:` を先頭に、既定値と違うフィールドだけ)
        #[derive(Serialize)]
        #[serde(tag = "type")]
        enum BuiltinRef<'a> { $(#[serde(rename = $n)] $v(&'a $t),)* }

        impl Serialize for FxSpec {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                match self {
                    $(FxSpec::$v(p) => BuiltinRef::$v(p).serialize(s),)*
                    FxSpec::Plugin(p) => p.serialize(s),
                }
            }
        }
    };
}
fx_spec_dispatch!(
    Filter(FilterFx) => "filter", Eq(Eq) => "eq", Drive(Drive) => "drive", Crush(Crush) => "crush",
    Chorus(Chorus) => "chorus", Delay(Delay) => "delay", Reverb(Reverb) => "reverb",
    Autopan(Autopan) => "autopan", Width(Width) => "width", Duck(Duck) => "duck", Comp(Comp) => "comp",
    Flanger(Flanger) => "flanger", Phaser(Phaser) => "phaser", Tremolo(Tremolo) => "tremolo",
    Ringmod(Ringmod) => "ringmod", Haas(Haas) => "haas", Notepan(Notepan) => "notepan",
);

/// エフェクト・オシレータ・音源の登録簿 (大域。譜面の読み込み (serde) には文脈が無いので、どこからでも引ける形にする)。
/// 中身は `plugins::load` で読んだ WASM。組み込み (`plugins/builtin/{名前}/`。エフェクト 17 種・hardclip・fm4・synth・drum。元のソースは plugins-src/builtin/) が先頭で、
/// その後に第三者のもの (main.rs は起動の最初に読む)。
/// 同じ名前の二重登録はここでパニックする
pub fn registry() -> &'static Registry {
    static R: LazyLock<Registry> = LazyLock::new(|| {
        use crate::wasm::Kind;
        let add = |r: &mut Registry, k: &Kind| match *k {
            Kind::Fx(f) => r.add_effect(f),
            Kind::Inst(i) => r.add_instrument(i),
            Kind::Node(n) => r.add_node(n),
            Kind::Bundle(b) => r.add_bundle(b),
        };
        let mut r = Registry::new();
        for w in crate::plugins::wasm_kinds()
            .iter()
            .filter(|k| !crate::wasm::HIDDEN.contains(&k.name()))
        {
            add(&mut r, w).expect("WASM のプラグインの登録 (名前は読み込みで重複を外してある)");
        }
        r
    });
    &R
}

/// 登録簿のエフェクトの定義 (種類と、全パラメータの値。並びは `kind.params()` と同じ)
#[derive(Clone)]
pub struct PluginFx {
    pub kind: &'static dyn EffectKind,
    pub params: ParamMap,
}

/// 数値のパラメータの番号
pub(crate) fn num_index(desc: &[ParamDesc], name: &str) -> Option<usize> {
    desc.iter()
        .position(|d| d.name == name && matches!(d.default, Param::Num(_)))
}

impl PluginFx {
    fn num_index(&self, name: &str) -> Option<usize> {
        num_index(self.kind.params(), name)
    }

    fn set(&mut self, name: &str, v: f32) -> bool {
        let Some(i) = self.num_index(name) else {
            return false;
        };
        self.params.0[i].1 = Value::Num(v);
        true
    }

    /// `type:` を除いた項目から読む (書いていない項目は既定値、知らない名前・合わない型はエラー)
    fn read<E: de::Error>(
        kind: &'static dyn EffectKind,
        rest: Vec<(String, Raw)>,
    ) -> Result<PluginFx, E> {
        Ok(PluginFx {
            kind,
            params: read_params(kind.params(), rest)?,
        })
    }
}

/// プラグイン (エフェクト・音源) のパラメータを `type:` を除いた項目から読む
/// (書いていない項目は既定値、知らない名前・合わない型はエラー)
pub(crate) fn read_params<E: de::Error>(
    desc: &[ParamDesc],
    rest: Vec<(String, Raw)>,
) -> Result<ParamMap, E> {
    let mut params = ParamMap::defaults(desc);
    for (k, raw) in rest {
        let Some(i) = desc.iter().position(|d| d.name == k) else {
            let names: Vec<&str> = desc.iter().map(|d| d.name).collect();
            return Err(E::custom(format!(
                "unknown field `{k}`, expected {}",
                one_of(&names)
            )));
        };
        let d = raw.into_deserializer();
        params.0[i].1 = match desc[i].default {
            Param::Num(_) => Value::Num(f32::deserialize(d)?),
            Param::Int(_) => Value::Int(i64::deserialize(d)?),
            Param::Bool(_) => Value::Bool(bool::deserialize(d)?),
            Param::Text(_) => Value::Text(String::deserialize(d)?),
            Param::Choice(_, opts) => {
                let s = String::deserialize(d)?;
                if !opts.contains(&s.as_str()) {
                    return Err(E::unknown_variant(&s, opts));
                }
                Value::Text(s)
            }
        };
    }
    Ok(params)
}

/// プラグインのパラメータを値の並びから組み立てる (作曲が組み込みの音源・エフェクトを作る用。YAML を通さない)。
/// 書いていない項目は既定値。値は YAML で読んだときと同じに直す: 整数の項目に整数の `Num` を渡してよい。
/// 知らない名前・合わない型はパニック (組み込みの値の書き間違い)
pub(crate) fn build_params(desc: &[ParamDesc], items: &[(&str, Value)]) -> ParamMap {
    let mut params = ParamMap::defaults(desc);
    for (k, v) in items {
        let i = desc
            .iter()
            .position(|d| d.name == *k)
            .unwrap_or_else(|| panic!("知らないパラメータ `{k}`"));
        params.0[i].1 = match (&desc[i].default, v) {
            (Param::Int(_), Value::Num(x)) if x.fract() == 0.0 => Value::Int(*x as i64),
            (Param::Num(_), Value::Num(_))
            | (Param::Int(_), Value::Int(_))
            | (Param::Bool(_), Value::Bool(_))
            | (Param::Text(_) | Param::Choice(..), Value::Text(_)) => v.clone(),
            _ => panic!("パラメータ `{k}` の型が合わない"),
        };
    }
    params
}

impl FxSpec {
    /// 登録簿のエフェクト `name` を値の並びから ([`build_params`])。無い名前はパニック
    pub fn plugin(name: &str, items: &[(&str, Value)]) -> FxSpec {
        let kind = registry()
            .effect(name)
            .unwrap_or_else(|| panic!("{name} は組み込みのプラグイン"));
        FxSpec::Plugin(PluginFx {
            kind,
            params: build_params(kind.params(), items),
        })
    }
}

impl PartialEq for PluginFx {
    fn eq(&self, o: &PluginFx) -> bool {
        self.kind.name() == o.kind.name() && self.params == o.params
    }
}

impl fmt::Debug for PluginFx {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("PluginFx")
            .field("kind", &self.kind.name())
            .field("params", &self.params)
            .finish()
    }
}

/// 組み込みと同じく `type:` を先頭に、既定値と違うパラメータだけを `params()` の並びで書く
impl Serialize for PluginFx {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        write_params(s, self.kind.name(), self.kind.params(), &self.params)
    }
}

/// プラグイン (エフェクト・音源) の書き出し: `type:` を先頭に、既定値と違うパラメータだけを `params()` の並びで
pub(crate) fn write_params<S: Serializer>(
    s: S,
    name: &str,
    desc: &[ParamDesc],
    params: &ParamMap,
) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeMap;
    let mut m = s.serialize_map(None)?;
    m.serialize_entry("type", name)?;
    for (d, (name, v)) in desc.iter().zip(&params.0) {
        if *v == d.default.value() {
            continue;
        }
        match v {
            Value::Num(x) => m.serialize_entry(name, x)?,
            Value::Int(x) => m.serialize_entry(name, x)?,
            Value::Bool(b) => m.serialize_entry(name, b)?,
            Value::Text(t) => m.serialize_entry(name, t)?,
        }
    }
    m.end()
}

/// serde の「expected one of」の形の一覧
pub(crate) fn one_of(names: &[&str]) -> String {
    let list: Vec<String> = names.iter().map(|n| format!("`{n}`")).collect();
    format!("one of {}", list.join(", "))
}

/// `type:` を読み、組み込みならその構造体として、それ以外は登録簿で引いて読む
impl<'de> Deserialize<'de> for FxSpec {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<FxSpec, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = FxSpec;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("エフェクトの定義 ({type: <種類>, ...})")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<FxSpec, A::Error> {
                let (mut ty, mut rest) = (None, vec![]);
                while let Some(k) = a.next_key::<String>()? {
                    if k == "type" {
                        ty = Some(a.next_value::<String>()?);
                    } else {
                        rest.push((k, a.next_value::<Raw>()?));
                    }
                }
                let ty = ty.ok_or_else(|| de::Error::missing_field("type"))?;
                if BUILTIN.contains(&ty.as_str()) {
                    return FxSpec::builtin(&ty, rest);
                }
                let Some(kind) = registry().effect(&ty) else {
                    let names: Vec<&str> = registry().effects().map(|k| k.name()).collect();
                    return Err(de::Error::custom(format!(
                        "unknown variant `{ty}`, expected {}",
                        one_of(&names)
                    )));
                };
                PluginFx::read(kind, rest).map(FxSpec::Plugin)
            }
        }
        d.deserialize_map(V)
    }
}

/// fx の項目の値を `type:` を読むまで溜めておく (serde の内部タグ付き enum と同じく `deserialize_any` で読む)
#[derive(Debug, Clone)]
pub(crate) enum Raw {
    Bool(bool),
    I64(i64),
    U64(u64),
    F64(f64),
    Str(String),
}

impl<'de> Deserialize<'de> for Raw {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Raw, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = Raw;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("数値・真偽値・文字列")
            }
            fn visit_bool<E>(self, v: bool) -> Result<Raw, E> {
                Ok(Raw::Bool(v))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Raw, E> {
                Ok(Raw::I64(v))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Raw, E> {
                Ok(Raw::U64(v))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Raw, E> {
                Ok(Raw::F64(v))
            }
            fn visit_str<E>(self, v: &str) -> Result<Raw, E> {
                Ok(Raw::Str(v.into()))
            }
        }
        d.deserialize_any(V)
    }
}

pub(crate) struct RawDe<E>(Raw, PhantomData<E>);

impl<E: de::Error> IntoDeserializer<'_, E> for Raw {
    type Deserializer = RawDe<E>;
    fn into_deserializer(self) -> RawDe<E> {
        RawDe(self, PhantomData)
    }
}

impl<'de, E: de::Error> Deserializer<'de> for RawDe<E> {
    type Error = E;
    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, E> {
        match self.0 {
            Raw::Bool(b) => v.visit_bool(b),
            Raw::I64(x) => v.visit_i64(x),
            Raw::U64(x) => v.visit_u64(x),
            Raw::F64(x) => v.visit_f64(x),
            Raw::Str(s) => v.visit_string(s),
        }
    }
    /// 文字列は単位 variant の名前 (`mode: lp` など)
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        v: V,
    ) -> Result<V::Value, E> {
        match self.0 {
            Raw::Str(s) => v.visit_enum(s.into_deserializer()),
            _ => self.deserialize_any(v),
        }
    }
    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option unit
        unit_struct newtype_struct seq tuple tuple_struct map struct identifier ignored_any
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
        impl $name {
            /// フィールドの名前と値 (宣言の順。trait に移した種類のパラメータに渡す)
            fn values(&self) -> Vec<(&'static str, Value)> {
                vec![$((stringify!($f), self.$f.to_value())),*]
            }
        }
    };
}

/// 型付きのパラメータの値 → SDK の値
trait ToValue {
    fn to_value(&self) -> Value;
}
impl ToValue for f32 {
    fn to_value(&self) -> Value {
        Value::Num(*self)
    }
}
impl ToValue for u32 {
    fn to_value(&self) -> Value {
        Value::Int(*self as i64)
    }
}
impl ToValue for bool {
    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
}
impl ToValue for String {
    fn to_value(&self) -> Value {
        Value::Text(self.clone())
    }
}
impl ToValue for LfoWave {
    fn to_value(&self) -> Value {
        Value::Text(LfoWave::NAMES[LfoWave::ALL.iter().position(|w| w == self).unwrap()].into())
    }
}
impl ToValue for FilterMode {
    fn to_value(&self) -> Value {
        Value::Text(format!("{self:?}").to_lowercase())
    }
}
impl ToValue for NotepanMode {
    fn to_value(&self) -> Value {
        Value::Text(format!("{self:?}").to_lowercase())
    }
}

fx_params!(
    /// 状態変数フィルタ (DJ 風スイープ用)
    FilterFx {
        mode: FilterMode = FilterMode::Lp,
        cutoff: f32 = 20000.0,
        reso: f32 = 0.1,
        /// 入力の大きさの包絡 (振幅、1 で頭打ち) 1 あたりにカットオフを動かすオクターブ (オートフィルタ)。0 で無効
        follow: f32 = 0.0,
        follow_attack: f32 = 5.0,
        follow_release: f32 = 150.0
    }
);
fx_params!(
    /// パラメトリック EQ (RBJ biquad)。low / high はシェルフ、mid / mid2 はピーキング (dB)。
    /// hp / lp はハイパス / ローパス (Hz、0 で無効。傾きは hp_slope / lp_slope の 12〜48 dB/oct)、notch はノッチ (Hz、0 で無効)。
    /// channel で L/R・Mid・Side のどれに掛けるか。dyn_range ≠ 0 なら mid2 のゲインを帯域の大きさで動かす (Dynamic EQ)
    Eq {
        low: f32 = 0.0,
        mid: f32 = 0.0,
        high: f32 = 0.0,
        low_freq: f32 = 150.0,
        mid_freq: f32 = 1000.0,
        high_freq: f32 = 6000.0,
        mid_q: f32 = 0.8,
        mid2: f32 = 0.0,
        mid2_freq: f32 = 2500.0,
        mid2_q: f32 = 1.0,
        hp: f32 = 0.0,
        lp: f32 = 0.0,
        hp_slope: f32 = 12.0,
        lp_slope: f32 = 12.0,
        notch: f32 = 0.0,
        notch_q: f32 = 4.0,
        /// mid2 のゲインを動かす最大 (dB、負で大きいとき削る)。0 で無効
        dyn_range: f32 = 0.0,
        dyn_threshold: f32 = -24.0,
        dyn_attack: f32 = 5.0,
        dyn_release: f32 = 120.0,
        channel: EqChannel = EqChannel::Stereo
    }
);
fx_params!(
    /// tanh サチュレーション。amount は入力ゲイン倍率。oversample で 4 倍のレートで歪ませる
    Drive {
        amount: f32 = 2.0,
        mix: f32 = 1.0,
        oversample: bool = false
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
    /// コーラス。rate は Hz (sync > 0 なら sync 拍周期)、depth / delay は ms、phase は左右の位相差 (周期 1)
    Chorus {
        rate: f32 = 0.8,
        depth: f32 = 3.0,
        delay: f32 = 12.0,
        mix: f32 = 0.5,
        sync: f32 = 0.0,
        wave: LfoWave = LfoWave::Sine,
        phase: f32 = 0.25
    }
);
fx_params!(
    /// テンポ同期ディレイ。time は拍 (0.75 = 付点 8 分)。帰還路に damp (ローパス) と lowcut (Hz、0 で無効)
    Delay {
        time: f32 = 0.75,
        feedback: f32 = 0.4,
        mix: f32 = 0.3,
        pingpong: bool = true,
        damp: f32 = 0.3,
        lowcut: f32 = 0.0,
        /// 元の音の量 (1 で従来どおり、0 でエコーだけ。共有のバスに置くとき)
        dry: f32 = 1.0,
        /// テープの遅い揺れ (ms、0.5 Hz)。読み出し位置を 0〜2 倍の幅で揺らす。0 で掛けない
        wow: f32 = 0.0,
        /// テープの速い揺れ (ms、8.7 Hz と 13.1 Hz の混ぜ)。0 で掛けない
        flutter: f32 = 0.0,
        /// 書き込み (録音ヘッド) の tanh の強さ (4 倍のレート)。作った時に 0 より大きいときだけ効く
        drive: f32 = 0.0,
        /// 入力が鳴っている間エコーを下げる量 (0〜1。reverb の duck と同じ包絡)。0 で掛けない
        duck: f32 = 0.0,
        /// 右の読み出しだけ遅らせる (拍。負で早める)
        offset: f32 = 0.0
    }
);
fx_params!(
    /// リバーブ (Freeverb 系)。size / damp / width は 0〜1。predelay は ms、lowcut / highcut は
    /// 残響への入力に掛けるフィルタ (Hz、0 で無効)
    Reverb {
        size: f32 = 0.7,
        damp: f32 = 0.4,
        mix: f32 = 0.25,
        width: f32 = 1.0,
        predelay: f32 = 0.0,
        lowcut: f32 = 0.0,
        highcut: f32 = 0.0,
        /// 元の音 (ドライ) の量。1 で従来どおり (ドライはそのまま残り、mix は送りの量)、0 で残響だけ
        /// (キックの残響だけを低域に残すテクノのランブルなど)
        dry: f32 = 1.0,
        /// 残響の揺らぎ (0〜1)。コムの読み出し位置を 0.3〜1.1 Hz で最大 ±12 サンプル (44.1 kHz) 揺らし、鳴きを抑える。0 で掛けない
        modulation: f32 = 0.0,
        /// 入力が鳴っている間 wet を下げる量 (0〜1。アタック 1 ms・リリース 50 ms の包絡)。0 で掛けない
        duck: f32 = 0.0,
        /// 0.5 以上で入力を止め、帰還を 1 にして尾を保つ (オートメーションで途中から掛ける)。0 で掛けない
        freeze: f32 = 0.0,
        /// 残響の作り: freeverb (従来、入力をモノにまとめる)・plate (Dattorro)・hall (8 本の FDN)。plate・hall は定位を保つ
        algo: ReverbAlgo = ReverbAlgo::Freeverb,
        /// 初期反射の量 (0〜1。plate・hall だけ)
        early: f32 = 0.0,
        /// 入力の Side の倍率 (plate・hall だけ。1 で入力の定位のまま、0 でモノにまとめる)
        spread: f32 = 1.0,
        /// シマー: 帰還路で `shift` 半音ずらした音を混ぜる割合 (0〜1。plate・hall だけ、0 でずらさない)
        shimmer: f32 = 0.0,
        /// シマーのずらす量 (半音、1〜24 の上向き)
        shift: f32 = 12.0
    }
);

/// リバーブの残響の作り ([`Reverb::algo`])
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReverbAlgo {
    #[default]
    Freeverb,
    Plate,
    Hall,
}

impl ToValue for ReverbAlgo {
    fn to_value(&self) -> Value {
        Value::Text(format!("{self:?}").to_lowercase())
    }
}
fx_params!(
    /// オートパン。period は周期 (拍)
    Autopan {
        period: f32 = 2.0,
        depth: f32 = 0.5
    }
);
fx_params!(
    /// ステレオ幅 (0 = モノ, 1 = そのまま, 2 = 広げる)。mono_freq (Hz) > 0 ならそれより下をモノにし、上だけ広げる (0 で無効)
    Width {
        amount: f32 = 1.0,
        mono_freq: f32 = 0.0
    }
);
fx_params!(
    /// サイドチェインダッキング。source トラックのノート頭で音量を下げ、release 拍かけて戻す
    Duck {
        source: String = "kick".into(),
        depth: f32 = 0.6,
        release: f32 = 0.5
    }
);
fx_params!(
    /// コンプレッサー (ピーク検出、ステレオリンク)。threshold / knee / makeup は dB、attack / release は ms。
    /// source にトラック名を書くと、そのトラックの信号 (fx 通過後・volume 前) で検出する (サイドチェイン)
    Comp {
        threshold: f32 = -18.0,
        ratio: f32 = 4.0,
        attack: f32 = 5.0,
        release: f32 = 120.0,
        knee: f32 = 6.0,
        makeup: f32 = 0.0,
        mix: f32 = 1.0,
        source: String = String::new()
    }
);
fx_params!(
    /// フランジャー。delay / depth は ms (delay〜delay+depth を往復)、feedback は -0.95〜0.95
    Flanger {
        delay: f32 = 1.0,
        depth: f32 = 2.0,
        feedback: f32 = 0.5,
        rate: f32 = 0.25,
        sync: f32 = 0.0,
        wave: LfoWave = LfoWave::Triangle,
        phase: f32 = 0.25,
        mix: f32 = 0.5
    }
);
fx_params!(
    /// フェイザー (1 次オールパスの直列)。freq を中心に ±depth オクターブ掃引する
    Phaser {
        stages: u32 = 4,
        freq: f32 = 800.0,
        depth: f32 = 1.5,
        feedback: f32 = 0.4,
        rate: f32 = 0.3,
        sync: f32 = 0.0,
        wave: LfoWave = LfoWave::Sine,
        phase: f32 = 0.25,
        mix: f32 = 0.5
    }
);
fx_params!(
    /// トレモロ。depth 0〜1 (1 で無音まで下がる)。phase 0.5 で左右逆相 = オートパン
    Tremolo {
        depth: f32 = 0.5,
        rate: f32 = 4.0,
        sync: f32 = 0.0,
        wave: LfoWave = LfoWave::Sine,
        phase: f32 = 0.0
    }
);
fx_params!(
    /// リングモジュレーター。入力に freq Hz のキャリアを掛ける
    Ringmod {
        freq: f32 = 440.0,
        wave: LfoWave = LfoWave::Sine,
        mix: f32 = 0.5
    }
);
fx_params!(
    /// Haas 効果。片チャンネルを time ms 遅らせて広げる (正で右、負で左を遅らせる)
    Haas {
        time: f32 = 12.0,
        mix: f32 = 1.0
    }
);

/// ノートごとのパン位置の決め方
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NotepanMode {
    /// ノートごとにランダム (-depth〜depth、決定的)
    #[default]
    Random,
    /// 右左右左…と交互
    Alternate,
}

/// eq を掛けるチャンネル
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EqChannel {
    /// L・R それぞれ (今までどおり)
    #[default]
    Stereo,
    /// Mid ((L + R) / 2) だけ
    Mid,
    /// Side ((L − R) / 2) だけ
    Side,
}
impl ToValue for EqChannel {
    fn to_value(&self) -> Value {
        Value::Text(format!("{self:?}").to_lowercase())
    }
}

fx_params!(
    /// ノートごとにパン位置を変える。source を省略するとそのトラック自身のノートで切り替える
    Notepan {
        mode: NotepanMode = NotepanMode::Random,
        depth: f32 = 0.5,
        source: String = String::new()
    }
);

params!(FilterFx {
    cutoff,
    reso,
    follow,
    follow_attack,
    follow_release
});
params!(Eq {
    low,
    mid,
    high,
    low_freq,
    mid_freq,
    high_freq,
    mid_q,
    mid2,
    mid2_freq,
    mid2_q,
    hp,
    lp,
    hp_slope,
    lp_slope,
    notch,
    notch_q,
    dyn_range,
    dyn_threshold,
    dyn_attack,
    dyn_release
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
    mix,
    sync,
    phase
});
params!(Delay {
    time,
    feedback,
    mix,
    damp,
    lowcut,
    dry,
    wow,
    flutter,
    drive,
    duck,
    offset
});
params!(Reverb {
    size,
    damp,
    mix,
    width,
    predelay,
    lowcut,
    highcut,
    dry,
    modulation,
    duck,
    freeze,
    early,
    spread,
    shimmer,
    shift
});
params!(Autopan { period, depth });
params!(Width { amount, mono_freq });
params!(Duck { depth, release });
params!(Comp {
    threshold,
    ratio,
    attack,
    release,
    knee,
    makeup,
    mix
});
params!(Flanger {
    delay,
    depth,
    feedback,
    rate,
    sync,
    phase,
    mix
});
params!(Phaser {
    freq,
    depth,
    feedback,
    rate,
    sync,
    phase,
    mix
});
params!(Tremolo {
    depth,
    rate,
    sync,
    phase
});
params!(Ringmod { freq, mix });
params!(Haas { time, mix });
params!(Notepan { depth });

impl FxSpec {
    /// 検出信号やトリガーに使う他トラック名 (作曲のまとまり `Draft` の comp・duck・notepan の `source`。下ろすと入力ポートの配線になる)。
    /// 空ならそのトラック自身
    pub fn source(&self) -> Option<&str> {
        match self {
            FxSpec::Comp(p) => Some(&p.source),
            FxSpec::Duck(p) => Some(&p.source),
            FxSpec::Notepan(p) => Some(&p.source),
            _ => None,
        }
    }

    /// `source` を `src` にしたもの (`source` の無い種類はそのまま)。配線の譜面では `source` を書かず、入力ポートでつなぐ
    pub fn with_source(&self, src: &str) -> FxSpec {
        let mut s = self.clone();
        match &mut s {
            FxSpec::Comp(p) => p.source = src.into(),
            FxSpec::Duck(p) => p.source = src.into(),
            FxSpec::Notepan(p) => p.source = src.into(),
            FxSpec::Plugin(p) => {
                if let Some(v) = p.params.0.iter_mut().find(|(n, _)| *n == "source") {
                    v.1 = Value::Text(src.into());
                }
            }
            _ => {}
        }
        s
    }

    /// `source` を既定値にしたもの (配線の譜面では `source` を書かないので、書き出しで省かれる値にしておく)
    pub fn without_source(&self) -> FxSpec {
        match self {
            FxSpec::Duck(_) => self.with_source(&Duck::default().source),
            FxSpec::Plugin(p) => match ParamMap::defaults(p.kind.params()).get("source") {
                Some(Value::Text(d)) => self.with_source(d),
                _ => self.clone(),
            },
            _ => self.with_source(""),
        }
    }

    /// 種類 (登録簿の `EffectKind`)
    pub fn kind(&self) -> &'static dyn EffectKind {
        match self {
            FxSpec::Plugin(p) => p.kind,
            _ => registry()
                .effect(self.name())
                .expect("組み込みの種類は登録簿にある"),
        }
    }

    /// `kind.params()` の並びのパラメータ
    fn param_map(&self, kind: &dyn EffectKind) -> ParamMap {
        let v = self.values();
        ParamMap(
            kind.params()
                .iter()
                .map(|d| {
                    let x = v.iter().find(|(n, _)| *n == d.name);
                    (
                        d.name,
                        x.expect("ParamDesc と構造体のフィールドが合う").1.clone(),
                    )
                })
                .collect(),
        )
    }
}

// ---------------------------------------------------------------------------
// 実行時
// ---------------------------------------------------------------------------

/// サイドチェイン用に各トラックが書き出す 1 サブブロック分の信号 (fx 通過後・volume 前)
pub(crate) type ScBuf = [[f32; MAX_BLOCK]; 2];

/// 実行時のエフェクト。組み込みもプラグインも、種類 (`EffectKind`) が作った `Effect` を通る
#[doc(hidden)] // DJ のミキサー (ibgm-player) 用
pub struct Fx {
    kind: &'static dyn EffectKind,
    e: Box<dyn Effect>,
    /// サイドチェインの検出元 (`process_sc` の `sc` の番号。ステレオの入力ポートを持つ種類)。None なら自分の入力で検出
    pub sc: Option<usize>,
    /// 出力を検査するか (第三者のプラグイン。組み込みは検査しない)
    guard: bool,
    /// 検査で無音にしたことを 1 回だけ知らせる
    warned: bool,
}

/// プラグインの出力の上限 (+30 dBFS)。これを超えるか NaN・無限大なら、そのブロックを無音にする
pub(crate) const GUARD_LIMIT: f32 = 32.0;

impl Fx {
    /// 失敗するのは種類の `create` (プラグイン) だけ
    pub fn new(spec: &FxSpec, sr: f32) -> Result<Fx, String> {
        let kind = spec.kind();
        Ok(Fx {
            kind,
            e: kind.create(&spec.param_map(kind), sr)?,
            sc: None,
            guard: matches!(spec, FxSpec::Plugin(_)),
            warned: false,
        })
    }

    /// 登録簿の種類とパラメータから作る (DJ のミキサー用)。出力を検査するのは組み込みでない種類だけ
    pub fn from_kind(kind: &'static dyn EffectKind, p: &ParamMap, sr: f32) -> Result<Fx, String> {
        Ok(Fx {
            kind,
            e: kind.create(p, sr)?,
            sc: None,
            guard: !BUILTIN.contains(&kind.name()),
            warned: false,
        })
    }

    /// オートメーション: 数値プロパティを名前で書き換える (名前は譜面の読み込みで検証済み)
    pub fn set(&mut self, name: &str, v: f32) {
        if let Some(i) = num_index(self.kind.params(), name) {
            self.e.set(i, v);
        }
    }

    /// 入力に対して出力を遅らせるサンプル数 (種類が作った時に返す。oversample の drive・hardclip など)
    pub fn latency(&self) -> usize {
        self.e.latency() as usize
    }

    /// 制御レートでの係数更新
    pub fn control(&mut self, ctx: &Ctx) {
        self.e.control(ctx);
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], ctx: &Ctx) {
        self.process_sc(l, r, &[], ctx);
    }

    /// オートメーションの名前の `set` の番号 (数値でない・無い名前なら None)
    pub(crate) fn index(&self, name: &str) -> Option<usize> {
        num_index(self.kind.params(), name)
    }

    /// sc は各トラックのサイドチェイン信号 (`self.sc` の番号で引く)
    pub fn process_sc(&mut self, l: &mut [f32], r: &mut [f32], sc: &[ScBuf], ctx: &Ctx) {
        let n = l.len();
        let key = self.sc.and_then(|i| sc.get(i));
        self.e
            .process(l, r, key.map(|k| [&k[0][..n], &k[1][..n]]), ctx);
        self.check(l, r);
    }

    /// 出来事 (オートメーションの set・control) を挟みながら、ブロック (`MAX_BLOCK` 以下) をまとめて処理する (描画用)。
    /// key はサイドチェインの検出元のいまのブロックの信号 (`l` 以上の長さ。呼び出し側が引く)
    pub(crate) fn run_sc(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
        key: Option<[&[f32]; 2]>,
        ev: &[(u32, BlockEvent)],
    ) {
        let n = l.len();
        self.e.run(l, r, key.map(|k| [&k[0][..n], &k[1][..n]]), ev);
        self.check(l, r);
    }

    /// 出力の検査 (組み込みでない種類だけ)
    fn check(&mut self, l: &mut [f32], r: &mut [f32]) {
        // NaN は比較が偽になるので、`<=` で NaN・無限大・過大をまとめて弾く
        if self.guard && !l.iter().chain(r.iter()).all(|x| x.abs() <= GUARD_LIMIT) {
            l.fill(0.0);
            r.fill(0.0);
            if !self.warned {
                self.warned = true;
                eprintln!(
                    "エフェクト '{}' の出力が NaN か過大 (±{GUARD_LIMIT} を超える) なので、そのブロックを無音にしました",
                    self.kind.name()
                );
            }
        }
    }
}

/// 出力の帯域制限: 20 Hz のハイパスと 20 kHz のローパス (どちらも 12 dB/oct の Butterworth)。曲の描画と DJ の出力の
/// リミッタの前に常に掛け、可聴域の外 (直流・サブソニック・超音波) を出さない。4 次 (24 dB/oct) にすると、ローパスの
/// 鳴き (Q 1.3 の段) で DJ のスクラッチのクリックが増え、ハイパスの位相の回りが大きくなるので 2 次に留めた。
/// 20 Hz の極は f32 だと係数が 1 に近く丸めが効くので f64 で計算する。
/// 48 kHz で 10 Hz −12 dB・40 Hz −0.26 dB・16 kHz −0.2 dB・18 kHz −0.7 dB・22 kHz −12 dB
#[doc(hidden)] // DJ のミキサー (ibgm-player) 用
pub struct BandLimit {
    /// [ハイパス, ローパス] の係数 (b0, b1, b2, a1, a2)
    co: [[f64; 5]; 2],
    /// [チャンネル][段] の状態 (transposed direct form II)
    z: [[[f64; 2]; 2]; 2],
}

impl BandLimit {
    pub const LOW: f64 = 20.0;
    pub const HIGH: f64 = 20_000.0;

    pub fn new(sr: f32) -> BandLimit {
        let sr = sr as f64;
        let co = |f: f64, high: bool| {
            let w = std::f64::consts::TAU * f.min(sr * 0.45) / sr;
            let (s, c) = w.sin_cos();
            let al = s * std::f64::consts::FRAC_1_SQRT_2;
            let a0 = 1.0 + al;
            let (b0, b1) = if high {
                ((1.0 + c) / 2.0, -(1.0 + c))
            } else {
                ((1.0 - c) / 2.0, 1.0 - c)
            };
            [b0 / a0, b1 / a0, b0 / a0, -2.0 * c / a0, (1.0 - al) / a0]
        };
        BandLimit {
            co: [co(Self::LOW, true), co(Self::HIGH, false)],
            z: [[[0.0; 2]; 2]; 2],
        }
    }

    #[inline]
    pub fn process(&mut self, l: &mut f32, r: &mut f32) {
        for (ch, x) in [l, r].into_iter().enumerate() {
            let mut v = *x as f64;
            for (k, [b0, b1, b2, a1, a2]) in self.co.iter().enumerate() {
                let z = &mut self.z[ch][k];
                let y = b0 * v + z[0];
                z[0] = b1 * v - a1 * y + z[1];
                z[1] = b2 * v - a2 * y;
                v = y;
            }
            *x = v as f32;
        }
    }
}

/// 簡易ピークリミッタ (ルックアヘッド無し、瞬時アタック)。出力は必ず ceiling 以下。
#[doc(hidden)] // DJ のミキサー (ibgm-player) 用
pub struct Limiter {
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

/// 先読みリミッタ (マスターの `lookahead: true`。クレート `ibgm-limiter` に置き、プラグイン `maximizer` と共有する)
pub use ibgm_limiter::LookaheadLimiter;

/// 組み込みのエフェクト 17 種のネイティブの定義 (plugins-src/builtin/ の各クレート。WASM と比べるテスト用。並びは `BUILTIN` と同じ)
#[cfg(test)]
pub(crate) const NATIVE: &[&dyn EffectKind] = &[
    &fx_filter::Filter,
    &fx_eq::Eq,
    &fx_drive::Drive,
    &fx_crush::Crush,
    &fx_chorus::Chorus,
    &fx_delay::Delay,
    &fx_reverb::Reverb,
    &fx_autopan::Autopan,
    &fx_width::Width,
    &fx_duck::Duck,
    &fx_comp::Comp,
    &fx_flanger::Flanger,
    &fx_phaser::Phaser,
    &fx_tremolo::Tremolo,
    &fx_ringmod::Ringmod,
    &fx_haas::Haas,
    &fx_notepan::Notepan,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::CTRL;
    use ibgm_dsp::os::Up4;
    use ibgm_dsp::rand;
    use std::f32::consts::TAU;

    const SR: f32 = 48_000.0;

    /// 120 bpm で制御レートを模して fx を掛ける。key は comp のサイドチェイン入力 (トラック 0 扱い)
    fn run(fx: &mut Fx, l: &mut [f32], r: &mut [f32], key: Option<&[f32]>) {
        let mut f = 0;
        while f < l.len() {
            let n = CTRL.min(l.len() - f);
            let ctx = Ctx {
                sr: SR,
                spb: 24_000.0,
                beat: f as f64 / 24_000.0,
                frame: f as u64,
            };
            fx.control(&ctx);
            let mut sc = [[0f32; MAX_BLOCK]; 2];
            if let Some(k) = key {
                sc[0][..n].copy_from_slice(&k[f..f + n]);
                sc[1][..n].copy_from_slice(&k[f..f + n]);
            }
            fx.process_sc(&mut l[f..f + n], &mut r[f..f + n], &[sc], &ctx);
            f += n;
        }
    }

    /// `run` と同じ区切りで、trig の位置 (曲頭から) にイベントの入力ポートの `NoteOn` を送る
    fn run_trig(fx: &mut Fx, l: &mut [f32], r: &mut [f32], trig: &[usize]) {
        for (b, (bl, br)) in l.chunks_mut(CTRL).zip(r.chunks_mut(CTRL)).enumerate() {
            let f = b * CTRL;
            let ctx = Ctx {
                sr: SR,
                spb: 24_000.0,
                beat: f as f64 / 24_000.0,
                frame: f as u64,
            };
            let mut ev = vec![(0, BlockEvent::Control(ctx))];
            let on = BlockEvent::NoteOn {
                id: 1,
                midi: None,
                vel: 1.0,
                legato: false,
                len: 1,
            };
            let here = trig.iter().filter(|&&t| (f..f + bl.len()).contains(&t));
            ev.extend(here.map(|&t| ((t - f) as u32, on)));
            fx.run_sc(bl, br, None, &ev);
        }
    }

    fn sine(hz: f32, secs: f32, amp: f32) -> Vec<f32> {
        (0..(secs * SR) as usize)
            .map(|i| amp * (TAU * hz * i as f32 / SR).sin())
            .collect()
    }

    fn noise(secs: f32) -> Vec<f32> {
        let mut s = 1u32;
        (0..(secs * SR) as usize)
            .map(|_| rand(&mut s) * 0.5)
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    fn db(x: f32) -> f32 {
        20.0 * x.log10()
    }

    /// 定常状態 (後半) でのゲイン (dB)
    fn gain_db(spec: FxSpec, hz: f32) -> f32 {
        let x = sine(hz, 0.5, 0.25);
        let (mut l, mut r) = (x.clone(), x.clone());
        run(&mut Fx::new(&spec, SR).unwrap(), &mut l, &mut r, None);
        let h = x.len() / 2;
        db(rms(&l[h..]) / rms(&x[h..]))
    }

    /// 出力の帯域制限 (`BandLimit`): 可聴域の外を切り、20 Hz〜20 kHz の中はほとんど変えない。サイン波の定常状態のゲインで
    /// 10 Hz −10 dB 以下、40 Hz −0.3 dB 以内、1 kHz ±0.01 dB、18 kHz −1 dB 以内、22 kHz −10 dB 以下。
    /// 2 つ重ねても (DJ の出力: 曲の描画と出力段の両方で掛かる) 40 Hz −0.6 dB 以内
    #[test]
    fn band_limit_response() {
        let gain = |hz: f32, n: usize| {
            let x = sine(hz, 2.0, 0.25);
            let (mut l, mut r) = (x.clone(), x.clone());
            for _ in 0..n {
                let mut b = BandLimit::new(SR);
                for (a, c) in l.iter_mut().zip(r.iter_mut()) {
                    b.process(a, c);
                }
            }
            let h = x.len() / 2;
            assert_eq!(l, r);
            db(rms(&l[h..]) / rms(&x[h..]))
        };
        for (hz, lo, hi) in [
            (10.0, -99.0, -10.0),
            (40.0, -0.3, 0.01),
            (1000.0, -0.01, 0.01),
            (18000.0, -1.0, 0.01),
            (22000.0, -99.0, -10.0),
        ] {
            let g = gain(hz, 1);
            assert!((lo..=hi).contains(&g), "{hz} Hz: {g:.3} dB");
        }
        let g = gain(40.0, 2);
        assert!(g > -0.6, "2 段の 40 Hz: {g:.3} dB");
        // キックの形 (160 → 50 Hz に 40 ms で下がるサイン、減衰 0.3 秒): ハイパスの位相の回りでピークが +0.77 dB 動く
        // (20 Hz でも 15 Hz でもほぼ同じ。曲の peak はリミッタの前に置くので −1.0 dBFS のまま)。1 dB を超えない
        let mut ph = 0.0f32;
        let kick: Vec<f32> = (0..SR as usize / 2)
            .map(|i| {
                let t = i as f32 / SR;
                ph += TAU * (50.0 + 110.0 * (-t / 0.04).exp()) / SR;
                0.8 * ph.sin() * (-t / 0.3).exp()
            })
            .collect();
        let (mut l, mut r) = (kick.clone(), kick.clone());
        let mut b = BandLimit::new(SR);
        for (a, c) in l.iter_mut().zip(r.iter_mut()) {
            b.process(a, c);
        }
        let pk = |x: &[f32]| x.iter().fold(0f32, |m, v| m.max(v.abs()));
        let d = db(pk(&l) / pk(&kick));
        assert!(d.abs() < 1.0, "キックのピーク {d:+.2} dB");
    }

    #[test]
    fn eq_frequency_response() {
        let peak = FxSpec::Eq(Eq {
            mid: 6.0,
            mid_freq: 1000.0,
            ..Default::default()
        });
        assert!((gain_db(peak.clone(), 1000.0) - 6.0).abs() < 0.3);
        assert!(gain_db(peak, 100.0).abs() < 0.5);
        let shelf = FxSpec::Eq(Eq {
            low: -6.0,
            low_freq: 200.0,
            ..Default::default()
        });
        assert!((gain_db(shelf.clone(), 40.0) + 6.0).abs() < 0.5);
        assert!(gain_db(shelf, 5000.0).abs() < 0.3);
        let mid2 = FxSpec::Eq(Eq {
            mid2: -9.0,
            mid2_freq: 3000.0,
            ..Default::default()
        });
        assert!((gain_db(mid2, 3000.0) + 9.0).abs() < 0.3);
        // 12 dB/oct: 2 オクターブ下で約 -24 dB、カットオフで -3 dB
        let hp = FxSpec::Eq(Eq {
            hp: 200.0,
            ..Default::default()
        });
        assert!(gain_db(hp.clone(), 50.0) < -20.0);
        assert!((gain_db(hp.clone(), 200.0) + 3.0).abs() < 0.5);
        assert!(gain_db(hp, 3000.0).abs() < 0.2);
        let lp = FxSpec::Eq(Eq {
            lp: 2000.0,
            ..Default::default()
        });
        assert!(gain_db(lp.clone(), 8000.0) < -20.0);
        assert!(gain_db(lp, 200.0).abs() < 0.2);
    }

    #[test]
    fn comp_gain_reduction() {
        // -6 dBFS のサイン、threshold -18 / ratio 4 / ハードニー → 出力 -15 dBFS (9 dB 圧縮)
        let spec = |makeup: f32| {
            FxSpec::Comp(Comp {
                threshold: -18.0,
                ratio: 4.0,
                knee: 0.0,
                attack: 1.0,
                release: 1000.0,
                makeup,
                ..Default::default()
            })
        };
        let out = |s: FxSpec, amp: f32| {
            let x = sine(1000.0, 1.0, amp);
            let (mut l, mut r) = (x.clone(), x.clone());
            run(&mut Fx::new(&s, SR).unwrap(), &mut l, &mut r, None);
            let h = l.len() / 2;
            db(l[h..].iter().fold(0f32, |m, v| m.max(v.abs())))
        };
        let o = out(spec(0.0), 0.5);
        assert!((o + 15.0).abs() < 0.5, "{o}");
        let o = out(spec(6.0), 0.5);
        assert!((o + 9.0).abs() < 0.5, "{o}");
        // -12 dBFS → (-12 - -18) × (1 - 1/4) = 4.5 dB 圧縮
        let o = out(spec(0.0), 0.25);
        assert!((o + 16.5).abs() < 0.5, "{o}");
        // しきい値 (ニー下端) より小さい信号には掛からない
        let below = FxSpec::Comp(Comp {
            threshold: -6.0,
            ..Default::default()
        });
        assert!(gain_db(below, 1000.0).abs() < 0.01);
    }

    #[test]
    fn comp_sidechain_follows_key() {
        // 入力は一定のサイン。検出信号 (キー) が大きい区間だけ下がる
        let x = sine(220.0, 1.0, 0.1);
        let mut key = vec![0f32; x.len()];
        key[..x.len() / 2].iter_mut().for_each(|v| *v = 0.9);
        let mut fx = Fx::new(
            &FxSpec::Comp(Comp {
                threshold: -20.0,
                ratio: 10.0,
                release: 30.0,
                source: "kick".into(),
                ..Default::default()
            }),
            SR,
        )
        .unwrap();
        fx.sc = Some(0);
        let (mut l, mut r) = (x.clone(), x.clone());
        run(&mut fx, &mut l, &mut r, Some(&key));
        let q = x.len() / 4;
        let loud = db(rms(&l[q..2 * q]) / rms(&x[q..2 * q]));
        let quiet = db(rms(&l[3 * q..]) / rms(&x[3 * q..]));
        assert!(loud < -12.0, "{loud}");
        assert!(quiet.abs() < 0.1, "{quiet}");
    }

    #[test]
    fn all_effects_stay_finite_and_change_signal() {
        let specs = [
            FxSpec::Flanger(Flanger {
                feedback: 0.95,
                ..Default::default()
            }),
            FxSpec::Flanger(Flanger {
                feedback: -0.95,
                sync: 1.0,
                ..Default::default()
            }),
            FxSpec::Phaser(Phaser {
                feedback: 0.9,
                stages: 12,
                ..Default::default()
            }),
            FxSpec::Chorus(Chorus {
                sync: 2.0,
                wave: LfoWave::Square,
                ..Default::default()
            }),
            FxSpec::Tremolo(Tremolo::default()),
            FxSpec::Ringmod(Ringmod::default()),
            FxSpec::Haas(Haas::default()),
            FxSpec::Delay(Delay {
                feedback: 0.95,
                lowcut: 300.0,
                ..Default::default()
            }),
            FxSpec::Reverb(Reverb {
                size: 1.0,
                predelay: 40.0,
                lowcut: 200.0,
                highcut: 6000.0,
                ..Default::default()
            }),
            FxSpec::Reverb(Reverb {
                modulation: 1.0,
                duck: 0.5,
                ..Default::default()
            }),
            FxSpec::Comp(Comp::default()),
            FxSpec::Eq(Eq {
                hp: 100.0,
                lp: 8000.0,
                mid2: 6.0,
                ..Default::default()
            }),
        ];
        let x = noise(4.0);
        for s in specs {
            let (mut l, mut r) = (x.clone(), x.clone());
            run(&mut Fx::new(&s, SR).unwrap(), &mut l, &mut r, None);
            assert!(
                l.iter().chain(&r).all(|v| v.is_finite() && v.abs() < 50.0),
                "{s:?} が発散した"
            );
            let diff: Vec<f32> = l
                .iter()
                .chain(&r)
                .zip(x.iter().chain(&x))
                .map(|(a, b)| a - b)
                .collect();
            assert!(rms(&diff) > 0.02 * rms(&x), "{s:?} が信号を変えていない");
        }
    }

    #[test]
    fn modulation_lfo_is_tempo_synced() {
        // sync 1 拍のトレモロ (depth 1): 拍頭 (位相 0) で 0.5 倍、LFO が最大の 1/4 拍で 0 倍、3/4 拍で 1 倍
        let x = vec![1f32; 48_000];
        let (mut l, mut r) = (x.clone(), x.clone());
        let spec = FxSpec::Tremolo(Tremolo {
            depth: 1.0,
            sync: 1.0,
            ..Default::default()
        });
        run(&mut Fx::new(&spec, SR).unwrap(), &mut l, &mut r, None);
        assert!((l[24_000] - 0.5).abs() < 0.01, "{}", l[24_000]);
        assert!(l[24_000 + 6_000] < 0.01, "{}", l[30_000]);
        assert!(l[24_000 + 18_000] > 0.99, "{}", l[42_000]);
    }

    /// trait に移した組み込みのパラメータの記述 (`ParamDesc`) が、譜面の型付きの構造体と同じ並び・同じ既定値
    /// (並びは書き出しの順、既定値は書き出しの差分の基準)。構造体の `source` は作曲のまとまり (`Draft`) だけのもの
    #[test]
    fn builtin_kinds_match_typed_params() {
        for k in NATIVE {
            let spec: FxSpec = serde_saphyr::from_str(&format!("{{type: {}}}", k.name())).unwrap();
            let mut values = spec.values();
            values.retain(|(n, _)| *n != "source");
            assert_eq!(values, ParamMap::defaults(k.params()).0, "{}", k.name());
            for (d, (_, v)) in k.params().iter().zip(values) {
                // オートメーションできる名前 (`params!`) と数値のパラメータが一致する
                assert_eq!(
                    spec.clone().set(d.name, 0.0),
                    matches!(v, Value::Num(_)),
                    "{} の {}",
                    k.name(),
                    d.name
                );
            }
        }
    }

    /// プラグインのパラメータの型ごとの読み込みと、既定値と違うものだけの書き出し
    #[test]
    fn plugin_params_read_and_write_by_kind() {
        use ibgm_sdk::{Effect, ParamDesc};
        struct K;
        impl EffectKind for K {
            fn name(&self) -> &str {
                "test/kinds"
            }
            fn params(&self) -> &[ParamDesc] {
                const W: &[&str] = &["sine", "square"];
                &[
                    ParamDesc {
                        name: "n",
                        default: Param::Num(1.0),
                    },
                    ParamDesc {
                        name: "k",
                        default: Param::Int(4),
                    },
                    ParamDesc {
                        name: "b",
                        default: Param::Bool(true),
                    },
                    ParamDesc {
                        name: "c",
                        default: Param::Choice("sine", W),
                    },
                    ParamDesc {
                        name: "t",
                        default: Param::Text("kick"),
                    },
                ]
            }
            fn create(&self, _: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
                Err("使わない".into())
            }
        }
        type E = de::value::Error;
        let read = |rest: Vec<(&str, Raw)>| {
            PluginFx::read::<E>(
                &K,
                rest.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            )
        };
        let p = read(vec![
            ("k", Raw::I64(6)),
            ("b", Raw::Bool(false)),
            ("c", Raw::Str("square".into())),
            ("n", Raw::I64(1)),
        ])
        .unwrap();
        let v: Vec<&Value> = p.params.0.iter().map(|(_, v)| v).collect();
        assert_eq!(
            v,
            [
                &Value::Num(1.0),
                &Value::Int(6),
                &Value::Bool(false),
                &Value::Text("square".into()),
                &Value::Text("kick".into())
            ]
        );
        let y = serde_saphyr::to_string(&serde_saphyr::FlowMap(FxSpec::Plugin(p))).unwrap();
        assert_eq!(y.trim(), "{type: test/kinds, k: 6, b: false, c: square}");
        for (rest, want) in [
            (
                vec![("c", Raw::Str("tri".into()))],
                "unknown variant `tri`, expected `sine` or `square`",
            ),
            (
                vec![("k", Raw::F64(4.5))],
                "invalid type: floating point `4.5`, expected i64",
            ),
            (
                vec![("x", Raw::I64(1))],
                "unknown field `x`, expected one of `n`, `k`, `b`, `c`, `t`",
            ),
        ] {
            assert_eq!(read(rest).unwrap_err().to_string(), want);
        }
    }

    /// プラグインの出力が NaN・過大なら、そのブロックを無音にする (組み込みは検査しない)
    #[test]
    fn plugin_output_is_guarded() {
        use ibgm_sdk::ParamDesc;
        struct Bad;
        struct BadFx;
        impl EffectKind for Bad {
            fn name(&self) -> &str {
                "test/bad"
            }
            fn params(&self) -> &[ParamDesc] {
                &[]
            }
            fn create(&self, _: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
                Ok(Box::new(BadFx))
            }
        }
        /// 1 つめのブロックは NaN、2 つめは過大な値を 1 つ混ぜる
        impl Effect for BadFx {
            fn set(&mut self, _: usize, _: f32) {}
            fn process(&mut self, l: &mut [f32], _: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
                match ctx.frame {
                    0 => l[3] = f32::NAN,
                    32 => l[5] = -GUARD_LIMIT * 1.01,
                    _ => {}
                }
            }
        }
        static BAD: Bad = Bad;
        let spec = FxSpec::Plugin(PluginFx {
            kind: &BAD,
            params: ParamMap(vec![]),
        });
        let (mut l, mut r) = (vec![0.5f32; 96], vec![0.5f32; 96]);
        run(&mut Fx::new(&spec, SR).unwrap(), &mut l, &mut r, None);
        assert!(l[..64].iter().chain(&r[..64]).all(|x| *x == 0.0), "{l:?}");
        assert!(l[64..].iter().chain(&r[64..]).all(|x| *x == 0.5), "{l:?}");
        assert!(!Fx::new(&FxSpec::Drive(Drive::default()), SR).unwrap().guard);
    }

    /// 値の並びから組み立てたもの (`FxSpec::plugin`・`Instrument::plugin`) が YAML で読んだものと同じ
    #[test]
    fn plugin_from_values_matches_yaml() {
        use Value::{Bool, Num, Text};
        let a = FxSpec::plugin(
            "hardclip",
            &[
                ("drive", Num(1.7)),
                ("bias", Num(0.05)),
                ("oversample", Bool(true)),
            ],
        );
        let b: FxSpec =
            serde_saphyr::from_str("{type: hardclip, drive: 1.7, bias: 0.05, oversample: true}")
                .unwrap();
        assert_eq!(a, b);
        let a = crate::score::Instrument::plugin(
            "fm4",
            &[
                ("algo", Num(5.0)),
                ("op1_ratio", Num(1.41)),
                ("filter_mode", Text("hp".into())),
            ],
        );
        let b: crate::score::Instrument =
            serde_saphyr::from_str("{type: fm4, algo: 5, op1_ratio: 1.41, filter_mode: hp}")
                .unwrap();
        assert_eq!(a, b);
    }

    /// オートメーション (`Fx::set`) がプラグインの中の値に届く
    #[test]
    fn plugin_automation_reaches_effect() {
        let spec: FxSpec = serde_saphyr::from_str("{type: hardclip, ceiling: 0.5}").unwrap();
        let mut fx = Fx::new(&spec, SR).unwrap();
        let (mut l, mut r) = (vec![0.9f32; 64], vec![-0.9f32; 64]);
        run(&mut fx, &mut l[..32], &mut r[..32], None);
        fx.set("ceiling", 0.2);
        run(&mut fx, &mut l[32..], &mut r[32..], None);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(near(l[0], 0.5) && near(r[0], -0.5) && near(l[63], 0.2) && near(r[63], -0.2));
        assert!(spec.clone().set("ceiling", 0.0) && !spec.clone().set("ceil", 0.0));
    }

    /// 帯域分割などのエフェクト (P3〜P6) を譜面の YAML から使える: `ott`・`saturate`・`maximizer`・`transient` (WASM のプラグイン) と `width` の `mono_freq`。
    /// 書き出しは既定と違う項目だけ (`mono_freq` を書かない width は今までと同じ綴り)
    #[test]
    fn multiband_fx_from_yaml() {
        for (src, has_mono) in [
            ("{type: ott, depth: 0.5}", false),
            ("{type: width, amount: 1.5, mono_freq: 120}", true),
            ("{type: width, amount: 1.5}", false),
            (
                "{type: saturate, mode: tube, drive: 4, clean_freq: 150}",
                false,
            ),
            ("{type: maximizer, ceiling: -0.5, gain: 4}", false),
            ("{type: transient, attack: 6, sustain: -3}", false),
            ("{type: reverb, algo: hall, shimmer: 0.4, shift: 7}", false),
            (
                "{type: delay, wow: 1.5, flutter: 0.2, drive: 2, duck: 0.5, offset: 0.25}",
                false,
            ),
            (
                "{type: eq, hp: 150, hp_slope: 48, notch: 700, channel: side, dyn_range: -4, dyn_threshold: -30}",
                false,
            ),
            (
                "{type: filter, mode: comb, cutoff: 400, reso: 0.8, follow: 2, follow_release: 80}",
                false,
            ),
        ] {
            let spec: FxSpec = serde_saphyr::from_str(src).unwrap();
            let y = serde_saphyr::to_string(&spec).unwrap();
            assert_eq!(serde_saphyr::from_str::<FxSpec>(&y).unwrap(), spec, "{y}");
            assert_eq!(y.contains("mono_freq"), has_mono, "{y}");
            let mut fx = Fx::new(&spec, SR).unwrap();
            let (mut l, mut r) = (vec![0.3f32; 4800], vec![-0.1f32; 4800]);
            run(&mut fx, &mut l, &mut r, None);
            assert!(l.iter().chain(&r).all(|x| x.is_finite()));
        }
    }

    #[test]
    fn notepan_alternates() {
        let x = vec![1f32; 48_000];
        let (mut l, mut r) = (x.clone(), x.clone());
        let spec = FxSpec::Notepan(Notepan {
            mode: NotepanMode::Alternate,
            depth: 1.0,
            ..Default::default()
        });
        run_trig(
            &mut Fx::new(&spec, SR).unwrap(),
            &mut l,
            &mut r,
            &[0, 24_000],
        );
        // 1 つめのノートは右、2 つめは左
        assert!(l[20_000] < 0.01 && r[20_000] > 0.99);
        assert!(l[40_000] > 0.99 && r[40_000] < 0.01);
    }

    /// 先読みリミッタに l・r を通す (出力は遅れの分を詰めて、入力と同じ時刻に揃える)
    fn limit(l: &[f32], r: &[f32], ceiling: f32) -> (Vec<f32>, Vec<f32>) {
        let mut lim = LookaheadLimiter::new(SR);
        let d = lim.delay();
        let (mut ol, mut or) = (vec![], vec![]);
        for i in 0..l.len() + d {
            let (mut a, mut b) = (
                l.get(i).copied().unwrap_or(0.0),
                r.get(i).copied().unwrap_or(0.0),
            );
            lim.process(&mut a, &mut b, ceiling);
            if i >= d {
                ol.push(a);
                or.push(b);
            }
        }
        (ol, or)
    }

    /// 4 倍に補間したトゥルーピーク
    fn true_peak(x: &[f32]) -> f32 {
        let mut up = Up4::default();
        x.iter()
            .chain(&[0.0; 64])
            .flat_map(|v| up.push(*v))
            .fold(0.0, |m, v| m.max(v.abs()))
    }

    /// 1 秒 (整数 Hz) の x のうち f Hz の正弦に乗らない成分の割合 (dB)
    fn residual_db(x: &[f32], f: f32) -> f32 {
        let (mut c, mut s, mut e) = (0.0f64, 0.0f64, 0.0f64);
        for (i, v) in x.iter().enumerate() {
            let ph = (TAU * f * i as f32 / SR) as f64;
            c += *v as f64 * ph.cos();
            s += *v as f64 * ph.sin();
            e += (*v as f64).powi(2);
        }
        let fund = 2.0 * (c * c + s * s) / x.len() as f64;
        (10.0 * ((e - fund).max(1e-30) / e).log10()) as f32
    }

    /// 標本の間に山がある音 (12 kHz を 45° ずらす) と急な大音量でも、トゥルーピークが天井を超えない
    #[test]
    fn lookahead_limiter_holds_true_peak() {
        let ceiling = 10f32.powf(-1.0 / 20.0);
        let mut s = 9u32;
        let x: Vec<f32> = (0..96_000)
            .map(|i| {
                let t = i as f32 / SR;
                let isp = 1.6 * (TAU * 12_000.0 * t + TAU / 8.0).sin();
                let burst = if (i / 4800) % 3 == 1 { 4.0 } else { 0.3 };
                let jump = if (i / 2400) % 2 == 1 { 10.0 } else { 0.01 };
                match i / 32_000 {
                    0 => isp,
                    1 => burst * rand(&mut s),
                    _ => jump * (TAU * 9_000.0 * t + TAU / 8.0).sin(),
                }
            })
            .collect();
        // 入力の標本値は 1.6 × 0.707 ≒ 1.13 でも、山は 1.6
        assert!(true_peak(&x[..32_000]) > 1.55);
        let (l, r) = limit(&x, &x, ceiling);
        for k in 0..3 {
            let tp = true_peak(&l[k * 32_000..(k + 1) * 32_000]);
            println!(
                "区間 {k}: トゥルーピーク {:.4} dBTP (天井 -1)",
                20.0 * tp.log10()
            );
            assert!(tp <= ceiling, "{k}: {tp}");
        }
        assert_eq!(l, r);
    }

    /// ゆっくりした音は歪ませない: 天井より下はそのまま (遅れるだけ)、天井の 2 倍の 1 kHz・100 Hz も
    /// 一定のゲインで下げるだけ (正弦に乗らない成分が -60 dB 未満)
    #[test]
    fn lookahead_limiter_keeps_slow_signals_clean() {
        let ceiling = 10f32.powf(-1.0 / 20.0);
        let sine = |f: f32, a: f32| -> Vec<f32> {
            (0..96_000)
                .map(|i| a * (TAU * f * i as f32 / SR).sin())
                .collect()
        };
        let quiet = sine(440.0, 0.5);
        assert_eq!(limit(&quiet, &quiet, ceiling).0, quiet);
        for f in [1000.0, 100.0] {
            let x = sine(f, 2.0 * ceiling);
            let (y, _) = limit(&x, &x, ceiling);
            let res = residual_db(&y[48_000..], f);
            let peak = y[48_000..].iter().fold(0f32, |m, v| m.max(v.abs()));
            println!(
                "{f} Hz: 正弦に乗らない成分 {res:.1} dB、ピーク {:.2} dBFS",
                20.0 * peak.log10()
            );
            // 狙いは天井の 0.3 dB 下 (`process`)
            assert!(res < -60.0 && peak > ceiling * 0.96, "{f} Hz: {res} {peak}");
        }
    }
}
