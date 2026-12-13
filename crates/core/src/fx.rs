//! エフェクト。トラック / マスターの `fx:` に **書いた順に直列で** 掛かる (同じ種類を何個でも挿せる)。
//! トラックの信号の流れ: 音源 → fx[0] → fx[1] → … → volume / pan → マスターの fx → リミッタ。
//!
//! 係数の更新は制御レート (`control`、32 サンプルごと) で行い、LFO の値は制御ブロック内で直線補間する。
//! 状態は全てサンプル単位で進むので、ブロックサイズに関係なく同じ入力からは同じ出力になる。

use crate::render::{CTRL, Ctx};
use crate::synth::{FilterMode, Lfo, LfoWave, Svf, rand, read_frac};
use ibgm_sdk::{Effect, EffectKind, Param, ParamDesc, ParamMap, Registry, Source, Value};
use serde::de::{self, IntoDeserializer, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::f32::consts::{PI, TAU};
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
        const BUILTIN: &[&str] = &[$($n),*];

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

/// エフェクトの登録簿 (大域。譜面の読み込み (serde) には文脈が無いので、どこからでも引ける形にする)。
/// 本体に組み込むプラグインはここで登録する
pub fn registry() -> &'static Registry {
    static R: LazyLock<Registry> = LazyLock::new(|| {
        let mut r = Registry::new();
        fx_hardclip::register(&mut r).expect("fx-hardclip の登録");
        for k in r.effects() {
            assert!(
                !BUILTIN.contains(&k.name()),
                "プラグインのエフェクト '{}' は組み込みと同じ名前です",
                k.name()
            );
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
fn num_index(desc: &[ParamDesc], name: &str) -> Option<usize> {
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
        let desc = kind.params();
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
        Ok(PluginFx { kind, params })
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
        use serde::ser::SerializeMap;
        let mut m = s.serialize_map(None)?;
        m.serialize_entry("type", self.kind.name())?;
        for (d, (name, v)) in self.kind.params().iter().zip(&self.params.0) {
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
}

/// serde の「expected one of」の形の一覧
fn one_of(names: &[&str]) -> String {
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
                    let names: Vec<&str> = BUILTIN
                        .iter()
                        .copied()
                        .chain(registry().effects().map(|k| k.name()))
                        .collect();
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
enum Raw {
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

struct RawDe<E>(Raw, PhantomData<E>);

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
        reso: f32 = 0.1
    }
);
fx_params!(
    /// パラメトリック EQ (RBJ biquad)。low / high はシェルフ、mid / mid2 はピーキング (dB)。
    /// hp / lp は 12 dB/oct のハイパス / ローパス (Hz、0 で無効)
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
        lp: f32 = 0.0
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
        lowcut: f32 = 0.0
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
        dry: f32 = 1.0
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

fx_params!(
    /// ノートごとにパン位置を変える。source を省略するとそのトラック自身のノートで切り替える
    Notepan {
        mode: NotepanMode = NotepanMode::Random,
        depth: f32 = 0.5,
        source: String = String::new()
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
    mid_q,
    mid2,
    mid2_freq,
    mid2_q,
    hp,
    lp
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
    lowcut
});
params!(Reverb {
    size,
    damp,
    mix,
    width,
    predelay,
    lowcut,
    highcut,
    dry
});
params!(Autopan { period, depth });
params!(Width { amount });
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
    /// 検出信号やトリガーに使う他トラック名 (comp / duck / notepan と、`Source` が None でないプラグインの source)。
    /// 空ならそのトラック自身
    pub fn source(&self) -> Option<&str> {
        match self {
            FxSpec::Comp(p) => Some(&p.source),
            FxSpec::Duck(p) => Some(&p.source),
            FxSpec::Notepan(p) => Some(&p.source),
            FxSpec::Plugin(p) if p.kind.source() != Source::None => match p.params.get("source") {
                Some(Value::Text(s)) => Some(s),
                _ => Some(""),
            },
            _ => None,
        }
    }

    /// trait で書いた種類 (プラグインと、trait に移した組み込み)
    pub fn kind(&self) -> Option<&'static dyn EffectKind> {
        match self {
            FxSpec::Plugin(p) => Some(p.kind),
            _ => ibgm_fx::kind(self.name()),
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

    /// プラグインの他トラックの参照の仕方 (組み込みは None)
    pub(crate) fn plugin_source(&self) -> Source {
        match self {
            FxSpec::Plugin(p) => p.kind.source(),
            _ => Source::None,
        }
    }
}

// ---------------------------------------------------------------------------
// 実行時
// ---------------------------------------------------------------------------

/// サイドチェイン用に各トラックが書き出す 1 サブブロック分の信号 (fx 通過後・volume 前)
pub(crate) type ScBuf = [[f32; CTRL]; 2];

const MAX_STAGES: usize = 12;

/// 実行時のエフェクト (パラメータ + 状態)
#[doc(hidden)] // DJ のミキサー (ibgm-player) 用
pub struct Fx {
    pub spec: FxSpec,
    /// trait で書いた種類 (このとき `st` は `State::Plugin`)
    kind: Option<&'static dyn EffectKind>,
    /// comp のサイドチェイン検出元 (トラック番号)。None なら自分の入力で検出
    pub sc: Option<usize>,
    st: State,
}

enum State {
    Filter([Svf; 2]),
    Eq {
        bq: Box<[[Biquad; 6]; 2]>,
        prev: Option<Eq>,
    },
    Chorus {
        buf: [Vec<f32>; 2],
        w: usize,
        ph: f32,
        lfo: Lfo,
    },
    Delay {
        buf: [Vec<f32>; 2],
        w: usize,
        lp: [f32; 2],
        /// lowcut の 1 次ハイパス (x1, y1)
        hp: [[f32; 2]; 2],
    },
    Reverb(Box<Freeverb>),
    Duck {
        triggers: Vec<u64>,
        i: usize,
        gain: f32,
        rel: f32,
    },
    Comp {
        env: f32,
        c: CompC,
    },
    /// LFO を使うもの共通: 制御ブロック先頭と末尾の LFO 値 [ch][0/1]
    Flanger {
        buf: [Vec<f32>; 2],
        w: usize,
        lfo: Lfo,
        v: [[f32; 2]; 2],
    },
    Phaser {
        ap: [[f32; MAX_STAGES]; 2],
        last: [f32; 2],
        lfo: Lfo,
        /// オールパス係数 [ch][先頭/末尾]
        a: [[f32; 2]; 2],
    },
    Tremolo {
        lfo: Lfo,
        v: [[f32; 2]; 2],
    },
    Notepan {
        triggers: Vec<u64>,
        i: usize,
        pan: f32,
        target: f32,
        rng: u32,
    },
    Plugin(Box<dyn Effect>),
}

#[derive(Debug, Clone, Copy, Default)]
struct CompC {
    att: f32,
    rel: f32,
    /// これ未満のピークは計算せずゲインリダクション 0 (ニーの下端)
    lin_lo: f32,
    makeup_lin: f32,
}

/// デノーマル対策: 帰還路の極小値を 0 にする
#[inline]
fn flush(x: f32) -> f32 {
    if x.abs() < 1e-15 { 0.0 } else { x }
}

/// コンプの静特性: 入力レベル x (dBFS) → ゲインリダクション (dB、0 以上)。ソフトニー
fn comp_gr(p: &Comp, x: f32) -> f32 {
    let over = x - p.threshold;
    let w = p.knee.max(0.0);
    let k = 1.0 - 1.0 / p.ratio.max(1.0);
    if 2.0 * over <= -w {
        0.0
    } else if w > 0.0 && 2.0 * over.abs() <= w {
        k * (over + w / 2.0).powi(2) / (2.0 * w)
    } else {
        k * over
    }
}

impl Fx {
    /// triggers は duck / notepan (と `Source::Notes` のプラグイン) の source トラックのノート開始位置
    /// (サンプル、昇順)。失敗するのはプラグインの `create` だけ
    pub fn new(spec: &FxSpec, sr: f32, triggers: Vec<u64>) -> Result<Fx, String> {
        let kind = spec.kind();
        let st = match kind {
            Some(k) => State::Plugin(k.create(&spec.param_map(k), sr, triggers)?),
            None => Fx::legacy_state(spec, sr, triggers),
        };
        Ok(Fx {
            spec: spec.clone(),
            kind,
            sc: None,
            st,
        })
    }

    /// 比べるため (テスト専用): trait に移す前の実装で作る
    #[cfg(test)]
    fn legacy(spec: &FxSpec, sr: f32, triggers: Vec<u64>) -> Fx {
        Fx {
            spec: spec.clone(),
            kind: None,
            sc: None,
            st: Fx::legacy_state(spec, sr, triggers),
        }
    }

    /// enum のまま残っている組み込みの状態
    fn legacy_state(spec: &FxSpec, sr: f32, triggers: Vec<u64>) -> State {
        match spec {
            FxSpec::Filter(_) => State::Filter([Svf::default(); 2]),
            FxSpec::Eq(_) => State::Eq {
                bq: Box::new([[Biquad::default(); 6]; 2]),
                prev: None,
            },
            FxSpec::Chorus(_) => State::Chorus {
                buf: [
                    vec![0.0; (sr * 0.06) as usize],
                    vec![0.0; (sr * 0.06) as usize],
                ],
                w: 0,
                ph: 0.0,
                lfo: Lfo::default(),
            },
            // ディレイは最大 4 秒
            FxSpec::Delay(_) => State::Delay {
                buf: [
                    vec![0.0; (sr * 4.0) as usize],
                    vec![0.0; (sr * 4.0) as usize],
                ],
                w: 0,
                lp: [0.0; 2],
                hp: [[0.0; 2]; 2],
            },
            FxSpec::Reverb(_) => State::Reverb(Box::new(Freeverb::new(sr))),
            FxSpec::Duck(_) => State::Duck {
                triggers,
                i: 0,
                gain: 1.0,
                rel: 1.0,
            },
            FxSpec::Comp(_) => State::Comp {
                env: 0.0,
                c: CompC::default(),
            },
            // フランジャーは最大 25 ms
            FxSpec::Flanger(_) => State::Flanger {
                buf: [
                    vec![0.0; (sr * 0.025) as usize],
                    vec![0.0; (sr * 0.025) as usize],
                ],
                w: 0,
                lfo: Lfo::default(),
                v: [[0.0; 2]; 2],
            },
            FxSpec::Phaser(_) => State::Phaser {
                ap: [[0.0; MAX_STAGES]; 2],
                last: [0.0; 2],
                lfo: Lfo::default(),
                a: [[0.0; 2]; 2],
            },
            FxSpec::Tremolo(_) => State::Tremolo {
                lfo: Lfo::default(),
                v: [[0.0; 2]; 2],
            },
            FxSpec::Notepan(_) => State::Notepan {
                triggers,
                i: 0,
                pan: 0.0,
                target: 0.0,
                rng: 0x2545_f491,
            },
            FxSpec::Plugin(_)
            | FxSpec::Drive(_)
            | FxSpec::Crush(_)
            | FxSpec::Autopan(_)
            | FxSpec::Width(_)
            | FxSpec::Ringmod(_)
            | FxSpec::Haas(_) => unreachable!("trait で作る種類"),
        }
    }

    /// オートメーション: 数値プロパティを名前で書き換える (名前は譜面の読み込みで検証済み)
    pub fn set(&mut self, name: &str, v: f32) {
        self.spec.set(name, v);
        if let (Some(k), State::Plugin(e)) = (self.kind, &mut self.st)
            && let Some(i) = num_index(k.params(), name)
        {
            e.set(i, v);
        }
    }

    /// 制御レートでの係数更新
    pub fn control(&mut self, ctx: &Ctx) {
        let sr = ctx.sr;
        // LFO 値を制御ブロックの先頭と末尾で求める (ch ごとに phase ずらす)
        let ends = |lfo: &Lfo, w: LfoWave, phase: f32| {
            [0, 1].map(|ch| {
                let off = ch as f32 * phase;
                [lfo.at(w, 0.0, off), lfo.at(w, CTRL as f32, off)]
            })
        };
        match (&self.spec, &mut self.st) {
            (_, State::Plugin(e)) => e.control(ctx),
            (FxSpec::Filter(p), State::Filter(f)) => {
                f.iter_mut().for_each(|f| f.set(p.cutoff, p.reso, sr))
            }
            (FxSpec::Eq(p), State::Eq { bq, prev }) => {
                // 係数の計算は重いので、パラメータが変わったときだけ
                if prev.as_ref() == Some(p) {
                    return;
                }
                for ch in bq.iter_mut() {
                    ch[0] = Biquad::shelf(p.low_freq, p.low, sr, false).keep_state(&ch[0]);
                    ch[1] = Biquad::peak(p.mid_freq, p.mid, p.mid_q, sr).keep_state(&ch[1]);
                    ch[2] = Biquad::shelf(p.high_freq, p.high, sr, true).keep_state(&ch[2]);
                    ch[3] = Biquad::peak(p.mid2_freq, p.mid2, p.mid2_q, sr).keep_state(&ch[3]);
                    ch[4] = Biquad::pass(p.hp, sr, true).keep_state(&ch[4]);
                    ch[5] = Biquad::pass(p.lp, sr, false).keep_state(&ch[5]);
                }
                *prev = Some(p.clone());
            }
            (FxSpec::Reverb(p), State::Reverb(r)) => {
                r.feedback = 0.7 + 0.28 * p.size.clamp(0.0, 1.0);
                r.damp = p.damp.clamp(0.0, 1.0) * 0.4;
            }
            (FxSpec::Duck(p), State::Duck { rel, .. }) => *rel = p.release.max(0.01) * ctx.spb,
            (FxSpec::Comp(p), State::Comp { c, .. }) => {
                let tc = |ms: f32| (-1.0 / (ms.max(0.05) * 0.001 * sr)).exp();
                *c = CompC {
                    att: tc(p.attack),
                    rel: tc(p.release),
                    lin_lo: db_to_lin(p.threshold - p.knee.max(0.0) / 2.0),
                    makeup_lin: db_to_lin(p.makeup),
                };
            }
            (FxSpec::Chorus(p), State::Chorus { lfo, .. }) => lfo.control(p.rate, p.sync, ctx),
            (FxSpec::Flanger(p), State::Flanger { lfo, v, .. }) => {
                lfo.control(p.rate, p.sync, ctx);
                *v = ends(lfo, p.wave, p.phase);
            }
            (FxSpec::Tremolo(p), State::Tremolo { lfo, v }) => {
                lfo.control(p.rate, p.sync, ctx);
                *v = ends(lfo, p.wave, p.phase);
            }
            (FxSpec::Phaser(p), State::Phaser { lfo, a, .. }) => {
                lfo.control(p.rate, p.sync, ctx);
                let coef = |x: f32| {
                    let f = (p.freq * (p.depth * x).exp2()).clamp(20.0, sr * 0.45);
                    let t = (PI * f / sr).tan();
                    (t - 1.0) / (t + 1.0)
                };
                *a = ends(lfo, p.wave, p.phase).map(|e| e.map(coef));
            }
            _ => {}
        }
    }

    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], ctx: &Ctx) {
        self.process_sc(l, r, &[], ctx);
    }

    /// sc は各トラックのサイドチェイン信号 (comp の source 用)
    pub fn process_sc(&mut self, l: &mut [f32], r: &mut [f32], sc: &[ScBuf], ctx: &Ctx) {
        let sr = ctx.sr;
        // 制御ブロック内での位置 (LFO の補間用)
        let off = (ctx.frame % CTRL as u64) as usize;
        let lerp = |v: [f32; 2], i: usize| v[0] + (v[1] - v[0]) * ((off + i) as f32 / CTRL as f32);
        let key = self.sc.and_then(|i| sc.get(i));
        match (&self.spec, &mut self.st) {
            (_, State::Plugin(e)) => {
                let n = l.len();
                e.process(l, r, key.map(|k| [&k[0][..n], &k[1][..n]]), ctx)
            }
            (FxSpec::Filter(p), State::Filter(f)) => {
                for i in 0..l.len() {
                    l[i] = f[0].process(l[i], p.mode);
                    r[i] = f[1].process(r[i], p.mode);
                }
            }
            (FxSpec::Eq(p), State::Eq { bq, .. }) => {
                let extra = [p.mid2 != 0.0, p.hp > 0.0, p.lp > 0.0];
                for i in 0..l.len() {
                    for b in bq[0][..3].iter_mut() {
                        l[i] = b.process(l[i]);
                    }
                    for b in bq[1][..3].iter_mut() {
                        r[i] = b.process(r[i]);
                    }
                    for (k, on) in extra.iter().enumerate() {
                        if *on {
                            l[i] = bq[0][3 + k].process(l[i]);
                            r[i] = bq[1][3 + k].process(r[i]);
                        }
                    }
                }
            }
            (FxSpec::Chorus(p), State::Chorus { buf, w, ph, lfo }) => {
                let len = buf[0].len();
                let sync = p.sync > 0.0;
                for i in 0..l.len() {
                    buf[0][*w] = l[i];
                    buf[1][*w] = r[i];
                    // sync なら拍に揃えた位相、そうでなければ自走する位相
                    let base = if sync {
                        lfo.ph0 + lfo.inc * (off + i) as f32
                    } else {
                        *ph
                    };
                    for (ch, x) in [&mut l[i], &mut r[i]].into_iter().enumerate() {
                        let v = p.wave.at(base + ch as f32 * p.phase);
                        let d = ((p.delay + p.depth * v) * 0.001 * sr).clamp(1.0, len as f32 - 2.0);
                        let y = read_frac(&buf[ch], *w, d);
                        *x += (y - *x) * p.mix;
                    }
                    *w = (*w + 1) % len;
                    if !sync {
                        *ph = (*ph + p.rate / sr).fract();
                    }
                }
            }
            (FxSpec::Delay(p), State::Delay { buf, w, lp, hp }) => {
                let len = buf[0].len();
                let d = ((p.time * ctx.spb) as usize).clamp(1, len - 1);
                let damp = p.damp.clamp(0.0, 0.99);
                let fb = p.feedback.clamp(0.0, 0.95);
                let hc = (p.lowcut > 0.0).then(|| (-TAU * p.lowcut.min(sr * 0.45) / sr).exp());
                for i in 0..l.len() {
                    let ri = (*w + len - d) % len;
                    let (yl, yr) = (buf[0][ri], buf[1][ri]);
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
                    if p.pingpong {
                        // 入力は左へ、帰還は左右を交差
                        buf[0][*w] = (l[i] + r[i]) * 0.5 + f[1] * fb;
                        buf[1][*w] = f[0] * fb;
                    } else {
                        buf[0][*w] = l[i] + f[0] * fb;
                        buf[1][*w] = r[i] + f[1] * fb;
                    }
                    l[i] += yl * p.mix;
                    r[i] += yr * p.mix;
                    *w = (*w + 1) % len;
                }
            }
            (FxSpec::Reverb(p), State::Reverb(rv)) => {
                let w = p.width.clamp(0.0, 1.0);
                let (w1, w2) = (0.5 + w * 0.5, 0.5 - w * 0.5);
                let pre = (p.predelay.clamp(0.0, 250.0) * 0.001 * sr) as usize;
                let pre = pre.min(rv.pre.len() - 1);
                let lc = (p.lowcut > 0.0).then(|| (-TAU * p.lowcut.min(sr * 0.45) / sr).exp());
                let hc = (p.highcut > 0.0).then(|| (-TAU * p.highcut.min(sr * 0.45) / sr).exp());
                for i in 0..l.len() {
                    let mut x = l[i] + r[i];
                    if let Some(a) = lc {
                        let [x1, y1] = rv.lc;
                        let y = flush(a * (y1 + x - x1));
                        rv.lc = [x, y];
                        x = y;
                    }
                    if let Some(a) = hc {
                        rv.hc = flush(x + (rv.hc - x) * a);
                        x = rv.hc;
                    }
                    if pre > 0 {
                        let n = rv.pre.len();
                        rv.pre[rv.pw] = x;
                        x = rv.pre[(rv.pw + n - pre) % n];
                        rv.pw = (rv.pw + 1) % n;
                    }
                    let (yl, yr) = rv.process(x);
                    if p.dry != 1.0 {
                        l[i] *= p.dry;
                        r[i] *= p.dry;
                    }
                    l[i] += (yl * w1 + yr * w2) * p.mix;
                    r[i] += (yr * w1 + yl * w2) * p.mix;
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
            (FxSpec::Comp(p), State::Comp { env, c }) => {
                let mix = p.mix.clamp(0.0, 1.0);
                for i in 0..l.len() {
                    let (kl, kr) = match key {
                        Some(k) => (k[0][i], k[1][i]),
                        None => (l[i], r[i]),
                    };
                    let pk = kl.abs().max(kr.abs());
                    let gr = if pk <= c.lin_lo {
                        0.0
                    } else {
                        comp_gr(p, 20.0 * pk.log10())
                    };
                    let co = if gr > *env { c.att } else { c.rel };
                    *env = gr + (*env - gr) * co;
                    if *env < 1e-6 {
                        *env = 0.0;
                    }
                    let g = if *env == 0.0 {
                        c.makeup_lin
                    } else {
                        db_to_lin(p.makeup - *env)
                    };
                    l[i] += (l[i] * g - l[i]) * mix;
                    r[i] += (r[i] * g - r[i]) * mix;
                }
            }
            (FxSpec::Flanger(p), State::Flanger { buf, w, v, .. }) => {
                let len = buf[0].len() as f32;
                let fb = p.feedback.clamp(-0.95, 0.95);
                for i in 0..l.len() {
                    for (ch, x) in [&mut l[i], &mut r[i]].into_iter().enumerate() {
                        let m = 0.5 + 0.5 * lerp(v[ch], i);
                        let d = ((p.delay + p.depth * m) * 0.001 * sr).clamp(1.0, len - 2.0);
                        let y = read_frac(&buf[ch], *w, d);
                        buf[ch][*w] = flush(*x + y * fb);
                        *x += (y - *x) * p.mix;
                    }
                    *w = (*w + 1) % buf[0].len();
                }
            }
            (FxSpec::Phaser(p), State::Phaser { ap, last, a, .. }) => {
                let n = (p.stages as usize).clamp(1, MAX_STAGES);
                let fb = p.feedback.clamp(-0.9, 0.9);
                for i in 0..l.len() {
                    for (ch, x) in [&mut l[i], &mut r[i]].into_iter().enumerate() {
                        let c = lerp(a[ch], i);
                        let mut u = *x + last[ch] * fb;
                        for s in ap[ch][..n].iter_mut() {
                            let y = c * u + *s;
                            *s = flush(u - c * y);
                            u = y;
                        }
                        last[ch] = flush(u);
                        *x += (u - *x) * p.mix;
                    }
                }
            }
            (FxSpec::Tremolo(p), State::Tremolo { v, .. }) => {
                let depth = p.depth.clamp(0.0, 1.0);
                for i in 0..l.len() {
                    l[i] *= 1.0 - depth * (0.5 + 0.5 * lerp(v[0], i));
                    r[i] *= 1.0 - depth * (0.5 + 0.5 * lerp(v[1], i));
                }
            }
            (
                FxSpec::Notepan(p),
                State::Notepan {
                    triggers,
                    i: ti,
                    pan,
                    target,
                    rng,
                },
            ) => {
                let smooth = 1.0 - (-1.0 / (0.003 * sr)).exp(); // 3ms で移動 (クリック防止)
                for i in 0..l.len() {
                    let pos = ctx.frame + i as u64;
                    while *ti < triggers.len() && triggers[*ti] <= pos {
                        *ti += 1;
                        let d = p.depth.clamp(0.0, 1.0);
                        *target = match p.mode {
                            NotepanMode::Random => d * rand(rng),
                            NotepanMode::Alternate if *ti % 2 == 1 => d,
                            NotepanMode::Alternate => -d,
                        };
                    }
                    *pan += (*target - *pan) * smooth;
                    l[i] *= (1.0 - *pan).min(1.0);
                    r[i] *= (1.0 + *pan).min(1.0);
                }
            }
            _ => {}
        }
    }
}

#[inline]
fn db_to_lin(db: f32) -> f32 {
    (db * (std::f32::consts::LN_10 / 20.0)).exp()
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

    /// Butterworth (Q = 0.707) のハイパス / ローパス
    fn pass(f: f32, sr: f32, high: bool) -> Biquad {
        let w = 2.0 * PI * f.clamp(10.0, sr * 0.45) / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
        let a = [1.0 + al, -2.0 * c, 1.0 - al];
        if high {
            Biquad::norm([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], a)
        } else {
            Biquad::norm([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], a)
        }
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

/// Freeverb (コム 8 本 + オールパス 4 本 × 左右) + 入力側のプリディレイ / ローカット / ハイカット
struct Freeverb {
    combs: [[(Vec<f32>, usize, f32); 8]; 2],
    aps: [[(Vec<f32>, usize); 4]; 2],
    feedback: f32,
    damp: f32,
    pre: Vec<f32>,
    pw: usize,
    lc: [f32; 2],
    hc: f32,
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
            pre: vec![0.0; (sr * 0.25) as usize + 1],
            pw: 0,
            lc: [0.0; 2],
            hc: 0.0,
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

#[cfg(test)]
mod tests {
    use super::*;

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
            let mut sc = [[0f32; CTRL]; 2];
            if let Some(k) = key {
                sc[0][..n].copy_from_slice(&k[f..f + n]);
                sc[1][..n].copy_from_slice(&k[f..f + n]);
            }
            fx.process_sc(&mut l[f..f + n], &mut r[f..f + n], &[sc], &ctx);
            f += n;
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
        run(
            &mut Fx::new(&spec, SR, vec![]).unwrap(),
            &mut l,
            &mut r,
            None,
        );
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
            run(&mut Fx::new(&s, SR, vec![]).unwrap(), &mut l, &mut r, None);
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
            vec![],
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
            run(&mut Fx::new(&s, SR, vec![]).unwrap(), &mut l, &mut r, None);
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
        run(
            &mut Fx::new(&spec, SR, vec![]).unwrap(),
            &mut l,
            &mut r,
            None,
        );
        assert!((l[24_000] - 0.5).abs() < 0.01, "{}", l[24_000]);
        assert!(l[24_000 + 6_000] < 0.01, "{}", l[30_000]);
        assert!(l[24_000 + 18_000] > 0.99, "{}", l[42_000]);
    }

    /// trait に移した組み込みのパラメータの記述 (`ParamDesc`) が、譜面の型付きの構造体と同じ並び・同じ既定値
    /// (並びは書き出しの順、既定値は書き出しの差分の基準)
    #[test]
    fn builtin_kinds_match_typed_params() {
        for k in ibgm_fx::KINDS {
            let spec: FxSpec = serde_saphyr::from_str(&format!("{{type: {}}}", k.name())).unwrap();
            assert_eq!(
                spec.values(),
                ParamMap::defaults(k.params()).0,
                "{}",
                k.name()
            );
            for (d, (_, v)) in k.params().iter().zip(spec.values()) {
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

    /// 段 2b の一時テスト: trait に移した組み込みが、移す前の実装と同じ PCM を出す (ビット一致)。
    /// 数値のパラメータをオートメーションで動かし、途中でテンポを変え、ブロックの長さを (新旧で別々に) 1〜32 でばらす
    #[test]
    fn migrated_fx_match_legacy() {
        type Auto = &'static [(&'static str, f32, f32)];
        let cases: &[(&str, Auto)] = &[
            ("{type: filter}", &[]),
            (
                "{type: filter, mode: hp, cutoff: 300, reso: 0.8}",
                &[("cutoff", 20.0, 22_000.0), ("reso", 0.0, 1.0)],
            ),
            (
                "{type: filter, mode: bp, cutoff: 1000}",
                &[("cutoff", 5000.0, 50.0)],
            ),
            ("{type: filter, mode: \"off\"}", &[("cutoff", 100.0, 200.0)]),
            ("{type: eq}", &[]),
            (
                "{type: eq, low: 3, mid: -4, high: 2, low_freq: 90, mid_freq: 700, high_freq: 9000, mid_q: 1.5, mid2: 5, mid2_freq: 3000, mid2_q: 2, hp: 40, lp: 15000}",
                &[],
            ),
            (
                "{type: eq, mid2: 2, hp: 30, lp: 12000}",
                &[
                    ("low", -12.0, 12.0),
                    ("mid", 6.0, -6.0),
                    ("high", 0.0, 9.0),
                    ("low_freq", 50.0, 400.0),
                    ("mid_freq", 200.0, 5000.0),
                    ("high_freq", 3000.0, 12000.0),
                    ("mid_q", 0.3, 4.0),
                    ("mid2", -8.0, 8.0),
                    ("mid2_freq", 800.0, 6000.0),
                    ("mid2_q", 0.5, 3.0),
                    ("hp", 0.0, 500.0),
                    ("lp", 20000.0, 0.0),
                ],
            ),
            ("{type: eq, hp: 100}", &[("hp", 100.0, 100.0)]),
            ("{type: chorus}", &[]),
            (
                "{type: chorus, sync: 0.5, wave: square, phase: 0.4, mix: 0.8}",
                &[
                    ("rate", 0.1, 5.0),
                    ("depth", 0.5, 10.0),
                    ("delay", 5.0, 30.0),
                    ("mix", 0.2, 1.0),
                    ("sync", 0.25, 4.0),
                    ("phase", 0.0, 1.0),
                ],
            ),
            (
                "{type: chorus, wave: triangle}",
                &[("rate", 0.1, 9.0), ("sync", 1.0, -1.0)],
            ),
            ("{type: flanger}", &[]),
            (
                "{type: flanger, feedback: -0.95, sync: 1, wave: saw}",
                &[
                    ("delay", 0.5, 5.0),
                    ("depth", 0.5, 8.0),
                    ("feedback", -0.99, 0.99),
                    ("rate", 0.05, 3.0),
                    ("sync", 0.0, 2.0),
                    ("phase", 0.0, 0.5),
                    ("mix", 0.0, 1.0),
                ],
            ),
            ("{type: phaser}", &[]),
            (
                "{type: phaser, stages: 12, feedback: 0.9, wave: triangle}",
                &[
                    ("freq", 100.0, 5000.0),
                    ("depth", 0.0, 4.0),
                    ("feedback", -0.95, 0.95),
                    ("rate", 0.1, 4.0),
                    ("sync", 0.0, 1.0),
                    ("phase", 0.0, 0.5),
                    ("mix", 0.0, 1.0),
                ],
            ),
            ("{type: phaser, stages: 0, sync: 0.5}", &[]),
            ("{type: phaser, stages: 40, wave: square}", &[]),
            ("{type: tremolo}", &[]),
            (
                "{type: tremolo, depth: 1, sync: 0.25, wave: saw, phase: 0.5}",
                &[
                    ("depth", 0.0, 1.5),
                    ("rate", 0.5, 20.0),
                    ("sync", 0.0, 1.0),
                    ("phase", 0.0, 1.0),
                ],
            ),
            ("{type: delay}", &[]),
            (
                "{type: delay, time: 0.5, feedback: 0.95, pingpong: false, damp: 0.6, lowcut: 300}",
                &[
                    ("time", 0.1, 3.0),
                    ("feedback", 0.0, 1.0),
                    ("mix", 0.0, 1.0),
                    ("damp", 0.0, 1.0),
                    ("lowcut", 0.0, 2000.0),
                ],
            ),
            ("{type: delay, lowcut: 30000, time: 9}", &[]),
            ("{type: reverb}", &[]),
            (
                "{type: reverb, size: 1, damp: 0.1, mix: 0.6, width: 0.3, predelay: 40, lowcut: 200, highcut: 6000, dry: 0}",
                &[],
            ),
            (
                "{type: reverb, predelay: 10}",
                &[
                    ("size", 0.0, 1.2),
                    ("damp", 1.0, 0.0),
                    ("mix", 0.0, 1.0),
                    ("width", -0.5, 1.5),
                    ("predelay", 0.0, 300.0),
                    ("lowcut", 0.0, 800.0),
                    ("highcut", 20000.0, 0.0),
                    ("dry", 1.0, 0.3),
                ],
            ),
        ];
        for (yaml, auto) in cases {
            let spec: FxSpec = serde_saphyr::from_str(yaml).unwrap();
            assert!(spec.kind().is_some(), "{yaml}");
            let a = drive_fx(Fx::new(&spec, SR, vec![]).unwrap(), auto, 1);
            let b = drive_fx(Fx::legacy(&spec, SR, vec![]), auto, 7);
            let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert!(
                bits(&a.0) == bits(&b.0) && bits(&a.1) == bits(&b.1),
                "{yaml}"
            );
        }
    }

    /// 3 秒のステレオのノイズとサインを、描画と同じ手順 (制御ブロックの頭でオートメーション → control) で処理する
    fn drive_fx(mut fx: Fx, auto: &[(&str, f32, f32)], mut seed: u32) -> (Vec<f32>, Vec<f32>) {
        let n = 3 * SR as usize;
        let h = n / 2 / CTRL * CTRL;
        let mut l = noise(3.0);
        let mut r: Vec<f32> = sine(110.0, 3.0, 0.7)
            .iter()
            .zip(&l)
            .map(|(a, b)| a - 0.5 * b)
            .collect();
        l.iter_mut()
            .zip(sine(1300.0, 3.0, 0.3))
            .for_each(|(a, b)| *a += b);
        let mut ctx = Ctx {
            sr: SR,
            spb: 0.0,
            beat: 0.0,
            frame: 0,
        };
        let mut pos = 0;
        while pos < n {
            if pos % CTRL == 0 {
                let t = pos as f32 / n as f32;
                for (name, a, b) in auto {
                    fx.set(name, a + (b - a) * t);
                }
                // 120 bpm → 後半は 150 bpm
                (ctx.spb, ctx.beat) = if pos < h {
                    (24_000.0, pos as f64 / 24_000.0)
                } else {
                    (19_200.0, h as f64 / 24_000.0 + (pos - h) as f64 / 19_200.0)
                };
                fx.control(&ctx);
            }
            let len = (1.0 + rand(&mut seed).abs() * 31.0) as usize;
            let len = len.min(CTRL - pos % CTRL).min(n - pos);
            ctx.frame = pos as u64;
            fx.process_sc(&mut l[pos..pos + len], &mut r[pos..pos + len], &[], &ctx);
            pos += len;
        }
        (l, r)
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
            fn create(&self, _: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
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

    /// オートメーション (`Fx::set`) がプラグインの中の値に届く
    #[test]
    fn plugin_automation_reaches_effect() {
        let spec: FxSpec = serde_saphyr::from_str("{type: hardclip, ceiling: 0.5}").unwrap();
        let mut fx = Fx::new(&spec, SR, vec![]).unwrap();
        let (mut l, mut r) = (vec![0.9f32; 64], vec![-0.9f32; 64]);
        run(&mut fx, &mut l[..32], &mut r[..32], None);
        fx.set("ceiling", 0.2);
        run(&mut fx, &mut l[32..], &mut r[32..], None);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(near(l[0], 0.5) && near(r[0], -0.5) && near(l[63], 0.2) && near(r[63], -0.2));
        assert!(fx.spec.clone().set("ceiling", 0.0) && !fx.spec.clone().set("ceil", 0.0));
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
        run(
            &mut Fx::new(&spec, SR, vec![0, 24_000]).unwrap(),
            &mut l,
            &mut r,
            None,
        );
        // 1 つめのノートは右、2 つめは左
        assert!(l[20_000] < 0.01 && r[20_000] > 0.99);
        assert!(l[40_000] > 0.99 && r[40_000] < 0.01);
    }
}
