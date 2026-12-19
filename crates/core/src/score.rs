//! 譜面データモデル。YAML (serde) で読み書きし、人がテキストエディタで編集できることを優先している。
//!
//! 記法の詳細は docs/score_format.md を参照。ここでは型と、文字列記法 (ノート列・コード進行・エンベロープ等) の
//! パーサ / フォーマッタ、および度数 → MIDI ノート変換の音楽理論テーブルを持つ。

use crate::fx::FxSpec;
use crate::synth::{DrumParams, SynthParams};
use ibgm_sdk::{InstrumentKind, ParamMap};
use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize, Serializer};
use std::collections::{BTreeMap, HashMap};
use std::fmt;

// ---------------------------------------------------------------------------
// 曲全体
// ---------------------------------------------------------------------------

/// 1 曲分の譜面。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Score {
    pub title: String,
    pub genre: GenreId,
    #[serde(default)]
    pub seed: u64,
    /// 明るさ (作曲時の設定と、曲から求めたスコア)。表示用で、レンダリングには使わない
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mood: Option<MoodInfo>,
    /// 曲の長さ (小節数)。レンダリング結果はちょうどこの長さになる。
    pub bars: u32,
    /// テンポ変化。先頭は必ず 1 小節目 1 拍目。
    #[serde(serialize_with = "flow_items")]
    pub tempo: Vec<TempoChange>,
    /// 拍子変化 (小節頭のみ)。省略時は 4/4。
    #[serde(default = "default_meter", serialize_with = "flow_items")]
    pub meter: Vec<MeterChange>,
    /// キー / スケール (転調)。先頭は必ず 1 小節目 1 拍目。
    #[serde(serialize_with = "flow_items")]
    pub key: Vec<KeyChange>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "flow_items"
    )]
    pub chords: Vec<ChordProg>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "flow_items"
    )]
    pub sections: Vec<Section>,
    /// 名前付きの断片素材。track のノードから名前で参照する。
    #[serde(default)]
    pub clips: BTreeMap<String, Clip>,
    /// 配線のノードの並び (docs/node_graph.md 6 章)
    #[serde(serialize_with = "write_nodes")]
    pub nodes: Vec<Node>,
}

/// 曲の明るさ (docs/cli.md の「明るさの設定」、docs/metrics.md 6 章)
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoodInfo {
    /// 作曲時の明るさの設定 (-2 とても暗い 〜 2 とても明るい。無ければおまかせ)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<i8>,
    /// 曲から求めた明るさスコア (-2 暗い 〜 2 明るい。`compose::brightness`)
    pub brightness: f64,
}

/// リストの各要素を 1 行のフロー形式 (`- { at: 1, bpm: 138 }`) で書き出す。人が読みやすいように
pub(crate) fn flow_items<T: Serialize, S: Serializer>(v: &[T], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(v.iter().map(serde_saphyr::FlowMap))
}

/// ドラムはプロパティが少ないので 1 行で書き出す
pub(crate) fn flow_drum<S: Serializer>(i: &Instrument, s: S) -> Result<S::Ok, S::Error> {
    match i {
        Instrument::Drum(_) => serde_saphyr::FlowMap(i).serialize(s),
        Instrument::Synth(_) | Instrument::Plugin(_) => i.serialize(s),
    }
}

pub(crate) fn default_meter() -> Vec<MeterChange> {
    vec![MeterChange {
        at: 1,
        sig: Meter { num: 4, den: 4 },
    }]
}

/// ジャンルの名前 (譜面の `genre:`)。一覧・表示名・別名・作曲は ibgm-compose の登録簿 (`compose::genres`) が持つ。
/// 譜面は登録簿に無い名前 (外したプラグインのジャンルなど) でも読める (鳴らすのに作曲は要らない。docs/plugins.md 1.5)。
/// 綴りはそのまま持つ (別名を正規の名前に直すのは登録簿の `find_genre`)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GenreId(&'static str);

impl GenreId {
    pub const fn new(name: &'static str) -> GenreId {
        GenreId(name)
    }

    /// 実行時に読んだ名前 (譜面・再開ファイル)。同じ名前は 1 度だけ確保して使い回す
    pub fn intern(name: &str) -> GenreId {
        // ponytail: 名前ごとに 1 回リークする。種類は読んだジャンルの名前の数だけなので小さい
        static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
        let mut v = NAMES.lock().unwrap_or_else(|e| e.into_inner());
        match v.iter().find(|n| **n == name) {
            Some(n) => GenreId(n),
            None => {
                let n: &'static str = Box::leak(name.into());
                v.push(n);
                GenreId(n)
            }
        }
    }

    pub fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for GenreId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Serialize for GenreId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0)
    }
}

impl<'de> Deserialize<'de> for GenreId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<GenreId, D::Error> {
        let s = String::deserialize(d)?;
        if s.is_empty() {
            return Err(de::Error::custom("ジャンルの名前が空です"));
        }
        Ok(GenreId::intern(&s))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TempoChange {
    pub at: Pos,
    pub bpm: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeterChange {
    /// 小節番号 (拍子は小節頭でのみ変えられる)
    pub at: u32,
    pub sig: Meter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyChange {
    pub at: Pos,
    pub root: Root,
    pub scale: Scale,
}

/// コード進行。`at` 小節から `prog` の各小節を順に並べる。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChordProg {
    pub at: u32,
    pub prog: ChordBars,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub kind: SectionKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// ジャンルでの呼び名 (構成の雛形の行の名前。アプリの表示用。docs/form_per_genre.md)。無いジャンルは空
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// 開始小節
    pub at: u32,
    /// 長さ (小節数)
    pub bars: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SectionKind {
    /// 曲頭の 8 小節の DJ のミックスイン用の素材 (打楽器だけ。和声とメロディは無い)
    Setup,
    Intro,
    Verse,
    Build,
    Drop,
    Break,
    Outro,
}

// ---------------------------------------------------------------------------
// clip とトラック
// ---------------------------------------------------------------------------

/// 断片素材。`notes` (ノート列) か `env` (オートメーション用エンベロープ) のどちらか一方を持つ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    /// アウフタクトの長さ (拍)。clip の先頭この拍数分は配置位置より前に鳴る。
    #[serde(default, skip_serializing_if = "is_zero")]
    pub pickup: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<NoteSeq>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<Envelope>,
    /// env の補間カーブ
    #[serde(default, skip_serializing_if = "is_default")]
    pub curve: Curve,
}

impl Clip {
    /// clip 全体の長さ (拍、アウフタクト込み)
    pub fn len(&self) -> f64 {
        if let Some(n) = &self.notes {
            n.len()
        } else if let Some(e) = &self.env {
            e.0.last().map_or(0.0, |p| p.0)
        } else {
            0.0
        }
    }
    /// ループ周期 (拍) = 全体長 - アウフタクト
    pub fn body_len(&self) -> f64 {
        self.len() - self.pickup
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Curve {
    #[default]
    Lin,
    Exp,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}
pub(crate) fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

pub use crate::draft::{Bus, Draft, Master, Osc, Send, Track};

pub(crate) fn one() -> f32 {
    1.0
}
fn one_u32() -> u32 {
    1
}

/// トラックの音源。トラックに 1 つだけで数も少ないので、Synth のパラメータを Box にせず持つ
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum Instrument {
    Synth(SynthParams),
    Drum(DrumParams),
    /// 登録簿の音源 (`ibgm-sdk` の `InstrumentKind`。`fm4` など)
    Plugin(PluginInst),
}

/// 登録簿の音源の定義 (種類と、全パラメータの値。並びは `kind.params()` と同じ)
#[derive(Clone)]
pub struct PluginInst {
    pub kind: &'static dyn InstrumentKind,
    pub params: ParamMap,
}

impl Instrument {
    /// 登録簿の音源 `name` を値の並びから (`fx::build_params`。YAML を通さない)。無い名前はパニック
    pub fn plugin(name: &str, items: &[(&str, ibgm_sdk::Value)]) -> Instrument {
        let kind = crate::fx::registry()
            .instrument(name)
            .unwrap_or_else(|| panic!("{name} は組み込みの音源"));
        let params = crate::fx::build_params(kind.params(), items);
        Instrument::Plugin(PluginInst { kind, params })
    }
}

impl PartialEq for PluginInst {
    fn eq(&self, o: &PluginInst) -> bool {
        self.kind.name() == o.kind.name() && self.params == o.params
    }
}

impl fmt::Debug for PluginInst {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("PluginInst")
            .field("kind", &self.kind.name())
            .field("params", &self.params)
            .finish()
    }
}

/// 組み込みの書き出し (従来の `#[serde(tag = "type")]` と同じ形)
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum BuiltinInst<'a> {
    Synth(&'a SynthParams),
    Drum(&'a DrumParams),
}

impl Serialize for Instrument {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Instrument::Synth(p) => BuiltinInst::Synth(p).serialize(s),
            Instrument::Drum(p) => BuiltinInst::Drum(p).serialize(s),
            Instrument::Plugin(p) => {
                crate::fx::write_params(s, p.kind.name(), p.kind.params(), &p.params)
            }
        }
    }
}

/// `type:` を読み、組み込みならその構造体として、それ以外は登録簿で引いて読む。
/// `type:` が先頭 (書き出しは常にこの形) なら残りの項目をそのまま渡すので、エラーの行・列は今までどおり。
/// 先頭でなければ全体を読んでから `type:` を先頭に並べ直して読み直す (エラーの行・列はその抜き書きの中の位置になる)
impl<'de> Deserialize<'de> for Instrument {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Instrument, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Instrument;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("音源の定義 ({type: <種類>, ...})")
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut a: A) -> Result<Instrument, A::Error> {
                let Some(k) = a.next_key::<String>()? else {
                    return Err(de::Error::missing_field("type"));
                };
                if k != "type" {
                    return reordered(k, a);
                }
                let ty = a.next_value::<String>()?;
                let rest = de::value::MapAccessDeserializer::new(a);
                match ty.as_str() {
                    "synth" => SynthParams::deserialize(rest).map(Instrument::Synth),
                    "drum" => DrumParams::deserialize(rest).map(Instrument::Drum),
                    _ => plugin(&ty, rest),
                }
            }
        }
        d.deserialize_map(V)
    }
}

/// 登録簿の音源を、`type:` を除いた項目から読む
fn plugin<'de, M: de::MapAccess<'de>>(
    ty: &str,
    a: de::value::MapAccessDeserializer<M>,
) -> Result<Instrument, M::Error> {
    let reg = crate::fx::registry();
    let Some(kind) = reg.instrument(ty) else {
        let mut names = vec!["synth", "drum"];
        names.extend(reg.instruments().map(|k| k.name()));
        return Err(de::Error::custom(format!(
            "unknown variant `{ty}`, expected {}",
            crate::fx::one_of(&names)
        )));
    };
    let rest = Deserializer::deserialize_map(a, RawEntries)?;
    let params = crate::fx::read_params(kind.params(), rest)?;
    Ok(Instrument::Plugin(PluginInst { kind, params }))
}

/// 平らな項目 (`名前: 値`) の並び
struct RawEntries;

impl<'de> Visitor<'de> for RawEntries {
    type Value = Vec<(String, crate::fx::Raw)>;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("パラメータの並び")
    }
    fn visit_map<A: de::MapAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
        let mut v = vec![];
        while let Some(k) = a.next_key::<String>()? {
            v.push((k, a.next_value()?));
        }
        Ok(v)
    }
}

/// `type:` が先頭でない手書きの定義: 全体を値の木として読み、`type:` を先頭に並べ直して読み直す
fn reordered<'de, A: de::MapAccess<'de>>(first: String, mut a: A) -> Result<Instrument, A::Error> {
    let mut entries = vec![(Tree::Str(first), a.next_value::<Tree>()?)];
    while let Some(k) = a.next_key::<Tree>()? {
        entries.push((k, a.next_value()?));
    }
    let Some(i) = entries
        .iter()
        .position(|(k, _)| matches!(k, Tree::Str(s) if s == "type"))
    else {
        return Err(de::Error::missing_field("type"));
    };
    let t = entries.remove(i);
    entries.insert(0, t);
    let y = serde_saphyr::to_string(&Tree::Map(entries)).map_err(de::Error::custom)?;
    serde_saphyr::from_str(&y).map_err(|e| {
        let e = e.to_string();
        de::Error::custom(e.lines().next().unwrap_or("").to_string())
    })
}

/// YAML の値の木 (`reordered` の読み直し用)
enum Tree {
    Null,
    Bool(bool),
    I64(i64),
    U64(u64),
    F64(f64),
    Str(String),
    Seq(Vec<Tree>),
    Map(Vec<(Tree, Tree)>),
}

impl<'de> Deserialize<'de> for Tree {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Tree, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Tree;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("YAML の値")
            }
            fn visit_unit<E>(self) -> Result<Tree, E> {
                Ok(Tree::Null)
            }
            fn visit_none<E>(self) -> Result<Tree, E> {
                Ok(Tree::Null)
            }
            fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Tree, D::Error> {
                Tree::deserialize(d)
            }
            fn visit_bool<E>(self, v: bool) -> Result<Tree, E> {
                Ok(Tree::Bool(v))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Tree, E> {
                Ok(Tree::I64(v))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Tree, E> {
                Ok(Tree::U64(v))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Tree, E> {
                Ok(Tree::F64(v))
            }
            fn visit_str<E>(self, v: &str) -> Result<Tree, E> {
                Ok(Tree::Str(v.into()))
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut a: A) -> Result<Tree, A::Error> {
                let mut v = vec![];
                while let Some(x) = a.next_element()? {
                    v.push(x);
                }
                Ok(Tree::Seq(v))
            }
            fn visit_map<A: de::MapAccess<'de>>(self, mut a: A) -> Result<Tree, A::Error> {
                let mut v = vec![];
                while let Some(k) = a.next_key()? {
                    v.push((k, a.next_value()?));
                }
                Ok(Tree::Map(v))
            }
        }
        d.deserialize_any(V)
    }
}

impl Serialize for Tree {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self {
            Tree::Null => s.serialize_unit(),
            Tree::Bool(b) => s.serialize_bool(*b),
            Tree::I64(x) => s.serialize_i64(*x),
            Tree::U64(x) => s.serialize_u64(*x),
            Tree::F64(x) => s.serialize_f64(*x),
            Tree::Str(x) => s.serialize_str(x),
            Tree::Seq(v) => s.collect_seq(v),
            Tree::Map(v) => {
                let mut m = s.serialize_map(Some(v.len()))?;
                for (k, x) in v {
                    m.serialize_entry(k, x)?;
                }
                m.end()
            }
        }
    }
}

/// clip の配置。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub clip: String,
    pub at: Pos,
    #[serde(rename = "loop", default = "one_u32", skip_serializing_if = "is_one")]
    pub loops: u32,
    /// 度数での移調 (スケール内で何度ずらすか)
    #[serde(default, skip_serializing_if = "is_default")]
    pub transpose: i32,
    #[serde(default, skip_serializing_if = "is_default")]
    pub octave: i32,
    #[serde(default, skip_serializing_if = "is_default")]
    pub follow: Follow,
    /// env clip の場合のオートメーション先パラメータ名
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    /// 和音・キーを読む時点を音の頭からこの拍数だけ先にする (0 = 音の頭)。小節の最後の 8 分 / 16 分で次の小節の
    /// コードを先取りする音 (アンティシペーション) 用。和声の表は変えず、この配置の音だけが次のコードで鳴る
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ahead: f64,
}

fn is_one(v: &u32) -> bool {
    *v == 1
}

/// コード追従モード
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Follow {
    /// 追従しない (キーの主音基準)
    #[default]
    None,
    /// 度数をその時点のコードのルート基準に読み替える (スケール内移調)
    Root,
    /// 1/3/5/7 度をその時点のコード構成音に置き換える。2/4/6 度はルート基準のスケール音
    Chord,
    /// `chord` と同じだが、キーのスケールに無い音 (借用和音・セカンダリードミナント・短調の V などの構成音) は、
    /// 近くのスケール内の構成音に置き換える。dim / sus のコードの上だけはスケール外の構成音もそのまま鳴らす。
    /// 旋律のように聞こえる単音の伴奏 (アルペジオ) 用 (docs/melody.md 6.8)
    #[serde(rename = "chord_scale")]
    ChordScale,
    /// `chord` と同じ構成音を、主音から上の 1 オクターブの帯に最低音が入る転回形で鳴らす (三和音を密集の
    /// 積み方のまま回す: 1 = 最低音、3 = その上の構成音、5 = さらに上、8 = 最低音のオクターブ上。4 つ目の
    /// 構成音 (7 度) は最低音から上の 1 オクターブの内声)。帯がコードごとに独立に決まるので、
    /// 隣り合う和音が近くなり (共通音が残り、トップノートの跳躍が小さい)、曲のどこから描画しても同じ音になる。
    /// 鍵盤・パッドなど和音を弾くパート用 (docs/harmony.md 13 章)
    #[serde(rename = "chord_near")]
    ChordNear,
}

// ---------------------------------------------------------------------------
// 配線のノード (docs/node_graph.md 4・6 章)
// ---------------------------------------------------------------------------

/// 配線の 1 つの箱。YAML では `{ id, group, type, <パラメータ>…, in: {…}, auto: {…} }` の平らな表
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// 曲の中で一意の名前 (a-z・0-9・_・-・/。どの文字も特別な意味を持たない)
    pub id: String,
    /// 所属 (ダイジェストと計測の単位。書かなければ ID。N2)
    pub group: String,
    pub kind: NodeKind,
    /// 信号の入力ポート (ポートの名前, 相手)。書いた順
    pub ins: Vec<(String, PortRef)>,
    /// パラメータのポート (パラメータ名, 相手)。書いた順 (同じ制御ブロックの `set` を送る順)
    pub auto: Vec<(String, PortRef)>,
}

/// ノードの種類とパラメータ
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum NodeKind {
    /// 音符 (`notes`) と env の配置ごとの値ストリーム (名前は配置の `out:`。[`Placement::param`] に持つ)
    Track { clips: Vec<Placement> },
    /// 音源 (`synth`・`drum`・登録簿の音源)
    Inst(Instrument),
    /// エフェクト (`source` は書かない。`sidechain`・`triggers` の入力ポートでつなぐ)
    Fx(FxSpec),
    /// `in[0]`〜`in[N-1]` × `weights` の和 (`weights` が空なら全部 1)
    Mixer { weights: Vec<f32> },
    /// 音量とバランス型のパン
    Fader { volume: f32, pan: f32 },
    /// 音量 (`snap`: 差が 1e-4 未満で値に揃える)
    Gain { gain: f32, snap: bool },
    /// 20 Hz のハイパスと 20 kHz のローパス
    Bandlimit,
    /// リミッタ (`ceiling` は dBFS、`lookahead` で先読み)
    Limiter { ceiling: f32, lookahead: bool },
    /// 曲の出力
    Renderer,
    /// 声に分ける (`notes[i]`・`pitch[i]`・`gate[i]`・`velocity[i]`)
    Voices { voices: u32 },
    /// イベントの合流 (`in[0]`〜)
    Merge,
    /// 入力を選ぶ (`in[0]`〜 から `select` の番号。`fade` は切り替えのクロスフェードのサンプル数)
    Mux { select: f32, fade: u32 },
    /// ステレオ → モノ
    Downmix,
    /// ループバックの送り
    LoopbackSend,
    /// ループバックの受け (`from` の send の入力を `delay` サンプル遅らせて出す)
    LoopbackReceive { from: String, delay: u32 },
    /// 登録簿のノード (SDK の `NodeKind`。複数の入出力ポートを持つ)
    Plugin(PluginNode),
    /// 登録簿の bundle (SDK の `BundleDesc`。配線の確定の前に中のノードへ展開する。docs/node_graph.md 4.14)
    Bundle(BundleNode),
}

/// bundle の定義 (ひな形と、外から見えるパラメータの値。並びは `desc.params` と同じ)
#[derive(Clone)]
pub struct BundleNode {
    pub desc: &'static ibgm_sdk::BundleDesc,
    pub params: ibgm_sdk::ParamMap,
}

impl PartialEq for BundleNode {
    fn eq(&self, o: &BundleNode) -> bool {
        self.desc.name == o.desc.name && self.params == o.params
    }
}

impl std::fmt::Debug for BundleNode {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("BundleNode")
            .field("desc", &self.desc.name)
            .field("params", &self.params)
            .finish()
    }
}

impl Serialize for BundleNode {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        crate::fx::write_params(s, self.desc.name, self.desc.params, &self.params)
    }
}

/// 登録簿のノードの定義 (種類と、全パラメータの値。並びは `kind.params()` と同じ)
#[derive(Clone)]
pub struct PluginNode {
    pub kind: &'static dyn ibgm_sdk::NodeKind,
    pub params: ibgm_sdk::ParamMap,
}

impl PartialEq for PluginNode {
    fn eq(&self, o: &PluginNode) -> bool {
        self.kind.name() == o.kind.name() && self.params == o.params
    }
}

impl std::fmt::Debug for PluginNode {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_struct("PluginNode")
            .field("kind", &self.kind.name())
            .field("params", &self.params)
            .finish()
    }
}

/// `type:` を先頭に、既定値と違うパラメータだけを `params()` の並びで書く
impl Serialize for PluginNode {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        crate::fx::write_params(s, self.kind.name(), self.kind.params(), &self.params)
    }
}

/// `{type: <登録簿のノード>, ...}` を読む (作曲のまとまりの `oscs`。配線の譜面のノードは [`Node`] の読み方で読む)
impl<'de> Deserialize<'de> for PluginNode {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<PluginNode, D::Error> {
        let mut m = BTreeMap::<String, crate::fx::Raw>::deserialize(d)?;
        let Some(crate::fx::Raw::Str(ty)) = m.remove("type") else {
            return Err(de::Error::missing_field("type"));
        };
        let kind = crate::fx::registry()
            .node(&ty)
            .ok_or_else(|| de::Error::custom(format!("'{ty}' は登録簿のノードではありません")))?;
        let params = crate::fx::read_params(kind.params(), m.into_iter().collect())?;
        Ok(PluginNode { kind, params })
    }
}

impl NodeKind {
    /// `type:` に書く名前
    pub fn type_name(&self) -> &'static str {
        match self {
            NodeKind::Track { .. } => "track",
            NodeKind::Inst(Instrument::Synth(_)) => "synth",
            NodeKind::Inst(Instrument::Drum(_)) => "drum",
            NodeKind::Inst(Instrument::Plugin(p)) => p.kind.name(),
            NodeKind::Fx(f) => f.name(),
            NodeKind::Mixer { .. } => "mixer",
            NodeKind::Fader { .. } => "fader",
            NodeKind::Gain { .. } => "gain",
            NodeKind::Bandlimit => "bandlimit",
            NodeKind::Limiter { .. } => "limiter",
            NodeKind::Renderer => "renderer",
            NodeKind::Voices { .. } => "voices",
            NodeKind::Merge => "merge",
            NodeKind::Mux { .. } => "mux",
            NodeKind::Downmix => "downmix",
            NodeKind::LoopbackSend => "loopback-send",
            NodeKind::LoopbackReceive { .. } => "loopback-receive",
            NodeKind::Plugin(p) => p.kind.name(),
            NodeKind::Bundle(b) => b.desc.name,
        }
    }
}

/// 入力ポートにつなぐ相手 (docs/node_graph.md 3.2)。短い形 `ノードID` / `ノードID:名前` / `ノードID:名前[番号]`、
/// チャンネルを明示するときは長い形 `{ node, out, index, ch }`
#[derive(Debug, Clone, PartialEq)]
pub struct PortRef {
    pub node: String,
    /// セマンティック名 (省くと既定の出力)
    pub out: Option<String>,
    /// セマンティック内番号
    pub index: u32,
    /// チャンネル (`left`・`right`・`value`。省くとポートのチャンネル名に合わせる)
    pub ch: Option<String>,
}

impl PortRef {
    pub fn to(node: impl Into<String>) -> PortRef {
        PortRef {
            node: node.into(),
            out: None,
            index: 0,
            ch: None,
        }
    }

    pub fn out(node: impl Into<String>, out: impl Into<String>) -> PortRef {
        PortRef {
            out: Some(out.into()),
            ..PortRef::to(node)
        }
    }

    /// 短い形の文字列を読む
    pub fn parse(s: &str) -> Result<PortRef, String> {
        let (node, rest) = s.split_once(':').map_or((s, None), |(a, b)| (a, Some(b)));
        let mut r = PortRef::to(node);
        if let Some(rest) = rest {
            let (name, index) = match rest.strip_suffix(']').and_then(|x| x.split_once('[')) {
                Some((n, i)) => (
                    n,
                    i.parse()
                        .map_err(|_| format!("'{s}': 番号は 0 以上の整数で書いてください"))?,
                ),
                None => (rest, 0),
            };
            if !name_ok(name) {
                return Err(format!(
                    "'{s}': 出力の名前 '{name}' に使えない文字があります (a-z・0-9・_)"
                ));
            }
            (r.out, r.index) = (Some(name.into()), index);
        }
        if !id_ok(node) {
            return Err(format!(
                "'{s}': ノードの ID '{node}' に使えない文字があります (a-z・0-9・_・-・/)"
            ));
        }
        Ok(r)
    }
}

impl fmt::Display for PortRef {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.node)?;
        match (&self.out, self.index) {
            (None, 0) => Ok(()),
            (o, 0) => write!(f, ":{}", o.as_deref().unwrap_or("")),
            (o, i) => write!(f, ":{}[{i}]", o.as_deref().unwrap_or("")),
        }
    }
}

/// ノードの ID・グループに使える文字 (D13)
pub(crate) fn id_ok(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'/'))
}

/// セマンティック名に使える文字 (3.1)
pub(crate) fn name_ok(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
}

/// track のノードの配置 (env の行き先は `out:`)。[`Placement`] と同じ項目で、`param` を `out` と書く
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TrackClip {
    clip: String,
    at: Pos,
    #[serde(rename = "loop", default = "one_u32", skip_serializing_if = "is_one")]
    loops: u32,
    #[serde(default, skip_serializing_if = "is_default")]
    transpose: i32,
    #[serde(default, skip_serializing_if = "is_default")]
    octave: i32,
    #[serde(default, skip_serializing_if = "is_default")]
    follow: Follow,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    out: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero")]
    ahead: f64,
}

impl From<&Placement> for TrackClip {
    fn from(p: &Placement) -> TrackClip {
        TrackClip {
            clip: p.clip.clone(),
            at: p.at,
            loops: p.loops,
            transpose: p.transpose,
            octave: p.octave,
            follow: p.follow,
            out: p.param.clone(),
            ahead: p.ahead,
        }
    }
}

impl From<TrackClip> for Placement {
    fn from(c: TrackClip) -> Placement {
        Placement {
            clip: c.clip,
            at: c.at,
            loops: c.loops,
            transpose: c.transpose,
            octave: c.octave,
            follow: c.follow,
            param: c.out,
            ahead: c.ahead,
        }
    }
}

impl Serialize for PortRef {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let Some(ch) = &self.ch else {
            return s.collect_str(self);
        };
        let mut m = s.serialize_map(None)?;
        m.serialize_entry("node", &self.node)?;
        if let Some(o) = &self.out {
            m.serialize_entry("out", o)?;
        }
        if self.index != 0 {
            m.serialize_entry("index", &self.index)?;
        }
        m.serialize_entry("ch", ch)?;
        m.end()
    }
}

/// 書き出しの組み込みの種類 (`type:` を先頭に、既定値でないパラメータだけ)
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Own {
    Track {
        #[serde(serialize_with = "flow_items")]
        clips: Vec<TrackClip>,
    },
    Mixer {
        #[serde(skip_serializing_if = "Vec::is_empty")]
        weights: Vec<f32>,
    },
    Fader {
        volume: f32,
        #[serde(skip_serializing_if = "is_default")]
        pan: f32,
    },
    Gain {
        gain: f32,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        snap: bool,
    },
    Bandlimit,
    Limiter {
        ceiling: f32,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        lookahead: bool,
    },
    Renderer,
    Voices {
        voices: u32,
    },
    Merge,
    Mux {
        #[serde(skip_serializing_if = "is_default")]
        select: f32,
        #[serde(skip_serializing_if = "is_default")]
        fade: u32,
    },
    Downmix,
    #[serde(rename = "loopback-send")]
    LoopbackSend,
    #[serde(rename = "loopback-receive")]
    LoopbackReceive {
        from: String,
        delay: u32,
    },
}

#[derive(Serialize)]
#[serde(untagged)]
enum KindRef<'a> {
    Inst(&'a Instrument),
    Fx(&'a FxSpec),
    Node(&'a PluginNode),
    Bundle(&'a BundleNode),
    Own(Own),
}

/// `in:`・`auto:` の書き出し (1 行の表。mixer の `in[0]`〜 は並び)
struct Ports<'a>(&'a [(String, PortRef)]);

impl Serialize for Ports<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let seq = self
            .0
            .iter()
            .enumerate()
            .all(|(k, (p, _))| *p == format!("in[{k}]"));
        if seq && !self.0.is_empty() {
            serde_saphyr::FlowSeq(self.0.iter().map(|x| &x.1).collect::<Vec<_>>()).serialize(s)
        } else {
            let m: Vec<(&str, &PortRef)> = self.0.iter().map(|(p, r)| (p.as_str(), r)).collect();
            serde_saphyr::FlowMap(PairMap(&m)).serialize(s)
        }
    }
}

struct PairMap<'a>(&'a [(&'a str, &'a PortRef)]);

impl Serialize for PairMap<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.0.iter().copied())
    }
}

impl Serialize for Node {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct N<'a> {
            id: &'a str,
            group: &'a str,
            #[serde(flatten)]
            kind: KindRef<'a>,
            #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
            ins: Option<Ports<'a>>,
            #[serde(skip_serializing_if = "Option::is_none")]
            auto: Option<Ports<'a>>,
        }
        let kind = match &self.kind {
            NodeKind::Inst(i) => KindRef::Inst(i),
            NodeKind::Fx(f) => KindRef::Fx(f),
            NodeKind::Plugin(p) => KindRef::Node(p),
            NodeKind::Bundle(b) => KindRef::Bundle(b),
            NodeKind::Track { clips } => KindRef::Own(Own::Track {
                clips: clips.iter().map(TrackClip::from).collect(),
            }),
            NodeKind::Mixer { weights } => KindRef::Own(Own::Mixer {
                weights: weights.clone(),
            }),
            &NodeKind::Fader { volume, pan } => KindRef::Own(Own::Fader { volume, pan }),
            &NodeKind::Gain { gain, snap } => KindRef::Own(Own::Gain { gain, snap }),
            NodeKind::Bandlimit => KindRef::Own(Own::Bandlimit),
            &NodeKind::Limiter { ceiling, lookahead } => {
                KindRef::Own(Own::Limiter { ceiling, lookahead })
            }
            NodeKind::Renderer => KindRef::Own(Own::Renderer),
            &NodeKind::Voices { voices } => KindRef::Own(Own::Voices { voices }),
            NodeKind::Merge => KindRef::Own(Own::Merge),
            &NodeKind::Mux { select, fade } => KindRef::Own(Own::Mux { select, fade }),
            NodeKind::Downmix => KindRef::Own(Own::Downmix),
            NodeKind::LoopbackSend => KindRef::Own(Own::LoopbackSend),
            NodeKind::LoopbackReceive { from, delay } => KindRef::Own(Own::LoopbackReceive {
                from: from.clone(),
                delay: *delay,
            }),
        };
        fn ports(v: &[(String, PortRef)]) -> Option<Ports<'_>> {
            (!v.is_empty()).then_some(Ports(v))
        }
        N {
            id: &self.id,
            group: &self.group,
            kind,
            ins: ports(&self.ins),
            auto: ports(&self.auto),
        }
        .serialize(s)
    }
}

/// ノードの並びの書き出し: ノードごとにブロック (キーごとに 1 行) で、値の表・並びはフロー (1 行) に書く。
/// track の `clips` だけは今までどおり 1 配置 1 行の並び。ノード 1 つの直列化 (ダイジェストが数える) は変えず、
/// それを値の木に読み直して並べ替えるだけ
fn write_nodes<S: Serializer>(v: &[Node], s: S) -> Result<S::Ok, S::Error> {
    use serde::ser::{Error, SerializeMap, SerializeSeq};
    struct Block(Vec<(Tree, Tree)>);
    impl Serialize for Block {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            let mut m = s.serialize_map(Some(self.0.len()))?;
            for (k, x) in &self.0 {
                match x {
                    Tree::Seq(items) if matches!(k, Tree::Str(k) if k == "clips") => {
                        m.serialize_entry(k, &FlowItems(items))?
                    }
                    Tree::Seq(_) => m.serialize_entry(k, &serde_saphyr::FlowSeq(x))?,
                    Tree::Map(_) => m.serialize_entry(k, &serde_saphyr::FlowMap(x))?,
                    _ => m.serialize_entry(k, x)?,
                }
            }
            m.end()
        }
    }
    struct FlowItems<'a>(&'a [Tree]);
    impl Serialize for FlowItems<'_> {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            s.collect_seq(self.0.iter().map(serde_saphyr::FlowMap))
        }
    }
    let mut q = s.serialize_seq(Some(v.len()))?;
    for n in v {
        let text = serde_saphyr::to_string(n).map_err(S::Error::custom)?;
        let Tree::Map(entries) = serde_saphyr::from_str(&text).map_err(S::Error::custom)? else {
            return Err(S::Error::custom("ノードが表になっていません"));
        };
        q.serialize_element(&Block(entries))?;
    }
    q.end()
}

/// YAML の値の木を型に読む (一度 YAML に書いて読み直す。エラーは 1 行目だけ)
fn from_tree<T: serde::de::DeserializeOwned>(t: &Tree) -> Result<T, String> {
    let y = serde_saphyr::to_string(t).map_err(|e| e.to_string())?;
    serde_saphyr::from_str(&y).map_err(|e| e.to_string().lines().next().unwrap_or("").to_string())
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Node, D::Error> {
        let Tree::Map(entries) = Tree::deserialize(d)? else {
            return Err(de::Error::custom(
                "ノードは { id: …, type: …, … } の表で書いてください",
            ));
        };
        node_of(entries).map_err(de::Error::custom)
    }
}

fn tree_str(t: Tree, what: &str) -> Result<String, String> {
    match t {
        Tree::Str(s) => Ok(s),
        _ => Err(format!("{what} は文字列で書いてください")),
    }
}

fn port_ref(t: Tree, at: &str) -> Result<PortRef, String> {
    match t {
        Tree::Str(s) => PortRef::parse(&s).map_err(|e| format!("{at}: {e}")),
        Tree::Map(m) => {
            let mut r = PortRef::to("");
            for (k, v) in m {
                let k = tree_str(k, at)?;
                match k.as_str() {
                    "node" => r.node = tree_str(v, &format!("{at}.node"))?,
                    "out" => r.out = Some(tree_str(v, &format!("{at}.out"))?),
                    "ch" => r.ch = Some(tree_str(v, &format!("{at}.ch"))?),
                    "index" => {
                        r.index = match v {
                            Tree::U64(x) => x as u32,
                            Tree::I64(x) if x >= 0 => x as u32,
                            _ => return Err(format!("{at}.index: 0 以上の整数で書いてください")),
                        }
                    }
                    _ => {
                        return Err(format!(
                            "{at}: 項目 '{k}' はありません (node・out・index・ch)"
                        ));
                    }
                }
            }
            if !id_ok(&r.node) {
                return Err(format!("{at}: node にノードの ID を書いてください"));
            }
            Ok(r)
        }
        _ => Err(format!(
            "{at}: 相手は 'ノードID:名前[番号]' か {{ node: …, ch: … }} で書いてください"
        )),
    }
}

fn ports(t: Tree, what: &str) -> Result<Vec<(String, PortRef)>, String> {
    match t {
        Tree::Seq(v) => v
            .into_iter()
            .enumerate()
            .map(|(k, x)| Ok((format!("in[{k}]"), port_ref(x, &format!("{what}[{k}]"))?)))
            .collect(),
        Tree::Map(m) => m
            .into_iter()
            .map(|(k, x)| {
                let k = tree_str(k, what)?;
                let r = port_ref(x, &format!("{what}.{k}"))?;
                Ok((k, r))
            })
            .collect(),
        _ => Err(format!("{what} は {{ ポート: 相手 }} の表で書いてください")),
    }
}

fn node_of(entries: Vec<(Tree, Tree)>) -> Result<Node, String> {
    let (mut id, mut group, mut ty) = (None, None, None);
    let (mut ins, mut auto, mut rest) = (vec![], vec![], vec![]);
    for (k, v) in entries {
        let k = tree_str(k, "項目の名前")?;
        match k.as_str() {
            "id" => id = Some(tree_str(v, "id")?),
            "group" => group = Some(tree_str(v, "group")?),
            "type" => ty = Some(tree_str(v, "type")?),
            "in" => ins = ports(v, "in")?,
            "auto" => auto = ports(v, "auto")?,
            _ => rest.push((Tree::Str(k), v)),
        }
    }
    let id = id.ok_or("ノードに id がありません")?;
    let at = |e: String| format!("ノード '{id}': {e}");
    let ty = ty.ok_or_else(|| at("type がありません".into()))?;
    let reg = crate::fx::registry();
    // 組み込みの種類は小さな表として読む
    fn own<T: serde::de::DeserializeOwned>(rest: Vec<(Tree, Tree)>) -> Result<T, String> {
        from_tree(&Tree::Map(rest))
    }
    let kind = match ty.as_str() {
        "track" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct P {
                #[serde(default)]
                clips: Vec<TrackClip>,
            }
            let p: P = own(rest).map_err(at)?;
            NodeKind::Track {
                clips: p.clips.into_iter().map(Placement::from).collect(),
            }
        }
        "mixer" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct P {
                #[serde(default)]
                weights: Vec<f32>,
            }
            let p: P = own(rest).map_err(at)?;
            NodeKind::Mixer { weights: p.weights }
        }
        "fader" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct P {
                #[serde(default = "one")]
                volume: f32,
                #[serde(default)]
                pan: f32,
            }
            let p: P = own(rest).map_err(at)?;
            NodeKind::Fader {
                volume: p.volume,
                pan: p.pan,
            }
        }
        "gain" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct P {
                #[serde(default = "one")]
                gain: f32,
                #[serde(default)]
                snap: bool,
            }
            let p: P = own(rest).map_err(at)?;
            NodeKind::Gain {
                gain: p.gain,
                snap: p.snap,
            }
        }
        "limiter" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct P {
                #[serde(default = "minus_one")]
                ceiling: f32,
                #[serde(default)]
                lookahead: bool,
            }
            fn minus_one() -> f32 {
                -1.0
            }
            let p: P = own(rest).map_err(at)?;
            NodeKind::Limiter {
                ceiling: p.ceiling,
                lookahead: p.lookahead,
            }
        }
        "bandlimit" | "renderer" | "merge" | "downmix" | "loopback-send" => {
            if let Some((Tree::Str(k), _)) = rest.first() {
                return Err(at(format!("{ty} にパラメータ '{k}' はありません")));
            }
            match ty.as_str() {
                "bandlimit" => NodeKind::Bandlimit,
                "renderer" => NodeKind::Renderer,
                "merge" => NodeKind::Merge,
                "downmix" => NodeKind::Downmix,
                _ => NodeKind::LoopbackSend,
            }
        }
        "voices" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct P {
                voices: u32,
            }
            let p: P = own(rest).map_err(at)?;
            NodeKind::Voices { voices: p.voices }
        }
        "mux" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct P {
                #[serde(default)]
                select: f32,
                #[serde(default)]
                fade: u32,
            }
            let p: P = own(rest).map_err(at)?;
            NodeKind::Mux {
                select: p.select,
                fade: p.fade,
            }
        }
        "loopback-receive" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct P {
                from: String,
                delay: u32,
            }
            let p: P = own(rest).map_err(at)?;
            NodeKind::LoopbackReceive {
                from: p.from,
                delay: p.delay,
            }
        }
        _ => {
            // 音源・エフェクト: `type:` を先頭にした表として、今の読み方で読む
            let mut m = vec![(Tree::Str("type".into()), Tree::Str(ty.clone()))];
            m.extend(rest);
            if matches!(ty.as_str(), "synth" | "drum") || reg.instrument(&ty).is_some() {
                NodeKind::Inst(from_tree(&Tree::Map(m)).map_err(at)?)
            } else if crate::fx::BUILTIN.contains(&ty.as_str()) || reg.effect(&ty).is_some() {
                // 段 2 の書き出しの `source: ""` は書いていないのと同じ (保存した譜面を読めるように)
                let is_source = |k: &Tree| matches!(k, Tree::Str(k) if k == "source");
                m.retain(|(k, v)| !(is_source(k) && matches!(v, Tree::Str(v) if v.is_empty())));
                if m.iter().any(|(k, _)| is_source(k)) {
                    return Err(at(SOURCE_IN_NODES.into()));
                }
                NodeKind::Fx(from_tree(&Tree::Map(m)).map_err(at)?)
            } else if let Some(kind) = reg.node(&ty) {
                let mut raw = vec![];
                for (k, v) in m.into_iter().skip(1) {
                    raw.push((tree_str(k, "項目の名前")?, from_tree(&v).map_err(at)?));
                }
                let params = crate::fx::read_params::<serde::de::value::Error>(kind.params(), raw)
                    .map_err(|e| at(e.to_string()))?;
                NodeKind::Plugin(PluginNode { kind, params })
            } else if let Some(desc) = reg.bundle(&ty) {
                let mut raw = vec![];
                for (k, v) in m.into_iter().skip(1) {
                    raw.push((tree_str(k, "項目の名前")?, from_tree(&v).map_err(at)?));
                }
                let params = crate::fx::read_params::<serde::de::value::Error>(desc.params, raw)
                    .map_err(|e| at(e.to_string()))?;
                NodeKind::Bundle(BundleNode { desc, params })
            } else {
                let mut names = vec![
                    "track",
                    "mixer",
                    "fader",
                    "gain",
                    "bandlimit",
                    "limiter",
                    "renderer",
                    "voices",
                    "merge",
                    "mux",
                    "downmix",
                    "loopback-send",
                    "loopback-receive",
                    "synth",
                    "drum",
                ];
                names.extend(reg.instruments().map(|k| k.name()));
                names.extend(reg.effects().map(|k| k.name()));
                names.extend(reg.nodes().map(|k| k.name()));
                names.extend(reg.bundles().map(|b| b.name));
                return Err(at(format!(
                    "unknown variant `{ty}`, expected {}",
                    crate::fx::one_of(&names)
                )));
            }
        }
    };
    Ok(Node {
        group: group.unwrap_or_else(|| id.clone()),
        id,
        kind,
        ins,
        auto,
    })
}

// ---------------------------------------------------------------------------
// 読み書きと検証
// ---------------------------------------------------------------------------

/// 配線の譜面のエフェクトに `source` を書いたときのエラー
const SOURCE_IN_NODES: &str = "source は書けません。in: { sidechain: … } (comp) か in: { triggers: … } (duck・notepan) でつないでください";

/// 古い形の譜面を読んだときのエラー
pub const OLD_FORMAT: &str = "古い形 (tracks:・master:) の譜面です。`infinity-bgm-cli convert <ファイル>` で配線の形 (nodes:) に変換してください";

impl Score {
    /// YAML を読み、構造的な検証まで行う。エラーには行・列 (YAML 構文/型エラー) か
    /// フィールドのパス (意味的エラー) が入る。
    pub fn from_yaml(s: &str) -> Result<Score, String> {
        // 配線にする前の形 (`tracks:`・`master:`) は変換の道具を案内する (読むのは `convert` だけ。docs/node_graph.md 8.3)
        if crate::draft::Draft::is_old(s) {
            return Err(OLD_FORMAT.into());
        }
        check_lost_accidentals(s)?;
        let score: Score = serde_saphyr::from_str(s).map_err(|e| e.to_string())?;
        score.validate()?;
        Ok(score)
    }

    pub fn to_yaml(&self) -> Result<String, String> {
        serde_saphyr::to_string(self).map_err(|e| e.to_string())
    }

    /// 参照切れ・範囲外などの検証。小節内の拍位置の検証はレンダラ構築時に行う。
    #[cfg_attr(target_arch = "wasm32", optimize(size))]
    pub fn validate(&self) -> Result<(), String> {
        let bars = self.bars;
        let pos_ok = |p: &Pos, path: &str| -> Result<(), String> {
            if p.bar > bars + 1 || (p.bar == bars + 1 && p.beat != 1.0) {
                return Err(format!(
                    "{path}: 位置 {p} が曲の長さ ({bars} 小節) を超えています"
                ));
            }
            Ok(())
        };
        if bars == 0 {
            return Err("bars: 1 以上を指定してください".into());
        }
        if self.tempo.first().map(|t| t.at) != Some(Pos::START) {
            return Err("tempo: 先頭のテンポは at: 1 (1 小節目 1 拍目) で指定してください".into());
        }
        for (i, t) in self.tempo.iter().enumerate() {
            pos_ok(&t.at, &format!("tempo[{i}]"))?;
            if !(20.0..=400.0).contains(&t.bpm) {
                return Err(format!("tempo[{i}]: bpm {} は範囲外です (20〜400)", t.bpm));
            }
            if i > 0 && t.at <= self.tempo[i - 1].at {
                return Err(format!("tempo[{i}]: 位置は昇順に並べてください"));
            }
        }
        if self.meter.first().map(|m| m.at) != Some(1) {
            return Err("meter: 先頭の拍子は at: 1 で指定してください".into());
        }
        for (i, m) in self.meter.iter().enumerate() {
            if m.at > bars || (i > 0 && m.at <= self.meter[i - 1].at) {
                return Err(format!("meter[{i}]: 位置が範囲外か昇順でありません"));
            }
        }
        if self.key.first().map(|k| k.at) != Some(Pos::START) {
            return Err("key: 先頭のキーは at: 1 で指定してください".into());
        }
        for (i, k) in self.key.iter().enumerate() {
            pos_ok(&k.at, &format!("key[{i}]"))?;
            if i > 0 && k.at <= self.key[i - 1].at {
                return Err(format!("key[{i}]: 位置は昇順に並べてください"));
            }
        }
        for (i, c) in self.chords.iter().enumerate() {
            if c.at == 0 || c.at + c.prog.0.len() as u32 - 1 > bars {
                return Err(format!(
                    "chords[{i}]: 小節範囲 {}〜 が曲の長さを超えています",
                    c.at
                ));
            }
        }
        for (i, s) in self.sections.iter().enumerate() {
            if s.at == 0 || s.bars == 0 || s.at + s.bars - 1 > bars {
                return Err(format!("sections[{i}]: 小節範囲が不正です"));
            }
        }
        for (name, c) in &self.clips {
            let path = format!("clips.{name}");
            match (&c.notes, &c.env) {
                (Some(_), None) | (None, Some(_)) => {}
                _ => {
                    return Err(format!(
                        "{path}: notes と env のどちらか一方だけを指定してください"
                    ));
                }
            }
            // notes の clip は全体を pickup にできる (配置位置でちょうど終わる素材。逆再生の FX など)
            let max_ok = c.pickup < c.len() || (c.notes.is_some() && c.pickup == c.len());
            if c.pickup < 0.0 || !max_ok {
                return Err(format!(
                    "{path}: pickup は 0 以上かつ clip の長さ未満 (notes なら長さ以下) にしてください"
                ));
            }
            if c.curve == Curve::Exp
                && c.env
                    .as_ref()
                    .is_some_and(|e| e.0.iter().any(|p| p.1 <= 0.0))
            {
                return Err(format!("{path}: curve: exp の値は正の数にしてください"));
            }
        }
        let mut errs = vec![];
        let mut ids = HashMap::new();
        for (i, n) in self.nodes.iter().enumerate() {
            let at = format!("nodes[{i}] ({})", n.id);
            if !id_ok(&n.id) {
                errs.push(format!(
                    "nodes[{i}]: ID '{}' に使えない文字があります (使えるのは a-z・0-9・_・-・/)",
                    n.id
                ));
            } else if let Some(j) = ids.insert(n.id.as_str(), i) {
                errs.push(format!(
                    "nodes[{i}]: ID '{}' は nodes[{j}] と重複しています",
                    n.id
                ));
            }
            if !id_ok(&n.group) {
                errs.push(format!(
                    "{at}.group: '{}' に使えない文字があります (ID と同じく a-z・0-9・_・-・/)",
                    n.group
                ));
            }
            if let NodeKind::Track { clips } = &n.kind {
                if let Err(e) = self.check_placements(clips, &at, false, "out") {
                    errs.push(e);
                }
                for (k, p) in clips.iter().enumerate() {
                    if let Some(o) = &p.param
                        && (!name_ok(o) || o == "notes")
                    {
                        errs.push(format!(
                            "{at}.clips[{k}].out: 出力の名前 '{o}' は使えません (a-z・0-9・_ だけ。notes は音符の出力)"
                        ));
                    }
                }
            }
            if let NodeKind::Fx(f) = &n.kind
                && *f != f.without_source()
            {
                errs.push(format!("{at}: {SOURCE_IN_NODES}"));
            }
        }
        if errs.is_empty() {
            Ok(())
        } else {
            Err(errs.join("\n"))
        }
    }

    /// clip の配置の検証。`key` は env の行き先の項目名 (配線の譜面は `out`、作曲のまとまりは `param`)
    pub(crate) fn check_placements(
        &self,
        ps: &[Placement],
        path: &str,
        env_only: bool,
        key: &str,
    ) -> Result<(), String> {
        for (i, p) in ps.iter().enumerate() {
            let path = format!("{path}.clips[{i}]");
            let Some(c) = self.clips.get(&p.clip) else {
                return Err(format!(
                    "{path}: clip '{}' が clips に定義されていません",
                    p.clip
                ));
            };
            if p.at.bar > self.bars {
                return Err(format!("{path}: 位置 {} が曲の長さを超えています", p.at));
            }
            if p.loops == 0 || (p.loops > 1 && c.body_len() <= 0.0) {
                return Err(format!(
                    "{path}: loop は 1 以上 (かつ clip の長さが 0 でないこと)"
                ));
            }
            match (c.env.is_some(), &p.param) {
                (true, None) => {
                    return Err(format!("{path}: env clip には {key} を指定してください"));
                }
                (false, Some(_)) => {
                    return Err(format!("{path}: {key} は env clip にのみ指定できます"));
                }
                (false, None) if env_only => {
                    return Err(format!("{path}: master には env clip のみ配置できます"));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// 臨時記号は度数の後ろ (`4#`) に書くので `#` の前は空白にならず、YAML のコメントにはならない。
/// ただし前置で `#4` と書くと、引用符なしのスカラーでは「空白 + `#`」以降がコメントになり音が黙って
/// 消える (`notes: 1 #4 5` は `1` だけになる)。`#` の直後が数字か `#` で始まるコメントはこの事故と
/// みなしてエラーにする (本当のコメントは `# ` と空白を空ければよい)。
/// ブロックスカラー (`|` / `>`) と引用符の中の `#` は文字なので対象外。
pub(crate) fn check_lost_accidentals(src: &str) -> Result<(), String> {
    let mut block: Option<usize> = None; // ブロックスカラーを始めた行の字下げ
    let mut quote: Option<char> = None; // 開いている引用符 (複数行に渡りうる)
    for (ln, line) in src.lines().enumerate() {
        let indent = line.len() - line.trim_start().len();
        if let Some(b) = block {
            if line.trim().is_empty() || indent > b {
                continue;
            }
            block = None;
        }
        let start_indent = indent;
        let mut code_end = line.len();
        let (mut prev, mut prev_raw) = (None::<char>, ' '); // 直前の空白以外の文字 / 直前の文字
        let mut it = line.char_indices().peekable();
        while let Some((i, c)) = it.next() {
            match quote {
                Some('"') if c == '\\' => {
                    it.next();
                }
                Some('"') if c == '"' => quote = None,
                Some('\'') if c == '\'' => {
                    // '' は引用符内の ' (閉じない)
                    if it.next_if(|&(_, n)| n == '\'').is_none() {
                        quote = None;
                    }
                }
                Some(_) => {}
                None if c == '#' && prev_raw.is_whitespace() => {
                    let body = &line[i + 1..];
                    if body
                        .trim_start_matches('#')
                        .starts_with(|d: char| d.is_ascii_digit())
                    {
                        let word = line[i..].split_whitespace().next().unwrap_or("");
                        return Err(format!(
                            "{} 行目: '{word}' 以降が YAML のコメントとして読み飛ばされます。\
                             臨時記号は度数の後ろに書いてください (例: 4#)。\
                             コメントなら # の後に空白を入れてください",
                            ln + 1
                        ));
                    }
                    code_end = i;
                    break;
                }
                // 引用符はスカラーの先頭でだけ開く (5' のようなオクターブ記号は文字)
                None if (c == '"' || c == '\'')
                    && matches!(prev, None | Some(':' | '-' | '[' | '{' | ',' | '?')) =>
                {
                    quote = Some(c)
                }
                None => {}
            }
            prev_raw = c;
            if !c.is_whitespace() {
                prev = Some(c);
            }
        }
        if quote.is_none() {
            // `key: |` / `- >-` のようなブロックスカラーの開始
            let code = line[..code_end].trim_end();
            let h = code.trim_end_matches(|c: char| c == '-' || c == '+' || c.is_ascii_digit());
            if let Some(before) = h.strip_suffix(['|', '>']) {
                let before = before.trim_end();
                if before.is_empty() || before.ends_with([':', '-']) {
                    block = Some(start_indent);
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 位置
// ---------------------------------------------------------------------------

/// 小節・拍位置。bar も beat も 1 始まり。beat は 4 分音符単位で小数可 (例: 16:4.5)。
/// YAML では整数 `17` (= 17 小節目頭) か文字列 `"16:4.5"` で書く。
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Pos {
    pub bar: u32,
    pub beat: f64,
}

impl Pos {
    pub const START: Pos = Pos { bar: 1, beat: 1.0 };

    pub fn bar(bar: u32) -> Pos {
        Pos { bar, beat: 1.0 }
    }

    pub fn parse(s: &str) -> Result<Pos, String> {
        let (b, bt) = s.split_once(':').unwrap_or((s, "1"));
        let bar: u32 = b
            .trim()
            .parse()
            .map_err(|_| format!("位置 '{s}': 小節番号が数値ではありません"))?;
        let beat: f64 = bt
            .trim()
            .parse()
            .map_err(|_| format!("位置 '{s}': 拍が数値ではありません"))?;
        if bar == 0 || !beat.is_finite() || beat < 1.0 {
            return Err(format!("位置 '{s}': 小節・拍は 1 から数えます"));
        }
        Ok(Pos { bar, beat })
    }
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.beat == 1.0 {
            write!(f, "{}", self.bar)
        } else {
            write!(f, "{}:{}", self.bar, self.beat)
        }
    }
}

impl Serialize for Pos {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.beat == 1.0 {
            s.serialize_u32(self.bar)
        } else {
            s.serialize_str(&self.to_string())
        }
    }
}

impl<'de> Deserialize<'de> for Pos {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Pos, D::Error> {
        struct V;
        impl Visitor<'_> for V {
            type Value = Pos;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("小節番号 (例: 17) か \"小節:拍\" (例: \"16:4\")")
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Pos, E> {
                Pos::parse(&v.to_string()).map_err(E::custom)
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Pos, E> {
                Pos::parse(&v.to_string()).map_err(E::custom)
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Pos, E> {
                Pos::parse(v).map_err(E::custom)
            }
        }
        d.deserialize_any(V)
    }
}

/// 文字列記法を持つ型の serde 実装 (Display で書き、FromStr 相当の parse で読む)
macro_rules! string_serde {
    ($t:ty) => {
        impl Serialize for $t {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }
        impl<'de> Deserialize<'de> for $t {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let s = String::deserialize(d)?;
                <$t>::parse(&s).map_err(de::Error::custom)
            }
        }
    };
}

// ---------------------------------------------------------------------------
// 拍子・キー・スケール
// ---------------------------------------------------------------------------

/// 拍子 (例: "4/4", "7/8")
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meter {
    pub num: u32,
    pub den: u32,
}

impl Meter {
    pub fn parse(s: &str) -> Result<Meter, String> {
        let err = || format!("拍子 '{s}': \"4/4\" のように書いてください (分母は 1,2,4,8,16)");
        let (n, d) = s.split_once('/').ok_or_else(err)?;
        let (num, den): (u32, u32) = (
            n.trim().parse().map_err(|_| err())?,
            d.trim().parse().map_err(|_| err())?,
        );
        if num == 0 || ![1, 2, 4, 8, 16].contains(&den) {
            return Err(err());
        }
        Ok(Meter { num, den })
    }
    /// 1 小節の長さ (4 分音符単位の拍数)
    pub fn beats(&self) -> f64 {
        self.num as f64 * 4.0 / self.den as f64
    }
}

impl fmt::Display for Meter {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}
string_serde!(Meter);

/// 主音 (例: "A", "C#", "Bb3")。オクターブ省略時は 4 (C4 = MIDI 60)。
/// 度数 1・オクターブ記号なしの音がこの高さになる。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    pub name: String,
    pub midi: i32,
}

impl Root {
    pub fn parse(s: &str) -> Result<Root, String> {
        let err = || format!("主音 '{s}': C, F#, Bb, A3 のように書いてください");
        let mut cs = s.trim().chars().peekable();
        let pc = match cs.next().ok_or_else(err)?.to_ascii_uppercase() {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => return Err(err()),
        };
        let acc = match cs.peek() {
            Some('#') => 1,
            Some('b') => -1,
            _ => 0,
        };
        if acc != 0 {
            cs.next();
        }
        let rest: String = cs.collect();
        let oct: i32 = if rest.is_empty() {
            4
        } else {
            rest.parse().map_err(|_| err())?
        };
        Ok(Root {
            name: s.trim().to_string(),
            midi: 12 * (oct + 1) + pc + acc,
        })
    }
}

impl fmt::Display for Root {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.name)
    }
}
string_serde!(Root);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scale {
    Major,
    Minor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    PentatonicMajor,
    PentatonicMinor,
    Blues,
}

impl Scale {
    /// 主音からの半音数
    pub fn intervals(self) -> &'static [i32] {
        match self {
            Scale::Major => &[0, 2, 4, 5, 7, 9, 11],
            Scale::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Scale::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
            Scale::MelodicMinor => &[0, 2, 3, 5, 7, 9, 11],
            Scale::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Scale::Phrygian => &[0, 1, 3, 5, 7, 8, 10],
            Scale::Lydian => &[0, 2, 4, 6, 7, 9, 11],
            Scale::Mixolydian => &[0, 2, 4, 5, 7, 9, 10],
            Scale::Locrian => &[0, 1, 3, 5, 6, 8, 10],
            Scale::PentatonicMajor => &[0, 2, 4, 7, 9],
            Scale::PentatonicMinor => &[0, 3, 5, 7, 10],
            Scale::Blues => &[0, 3, 5, 6, 7, 10],
        }
    }

    /// 0 始まりのスケール段数 (負数・オクターブ超え可) → 主音からの半音数
    pub fn semis(self, step: i32) -> i32 {
        let iv = self.intervals();
        let n = iv.len() as i32;
        iv[step.rem_euclid(n) as usize] + 12 * step.div_euclid(n)
    }
}

// ---------------------------------------------------------------------------
// コード
// ---------------------------------------------------------------------------

/// コード (例: "6", "7b", "5(dom7)", "4#(dim)", "1/3", "5(7)/4", "7b/1")。
/// 度数 1〜7 + 任意の臨時記号。品質省略時はスケール上のダイアトニック三和音。
/// `/` の後ろは分数コードのベース音で、キーの度数 (1〜7 + 後置の `#` / `b`) で書く
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub acc: i32,
    pub degree: i32,
    pub quality: Option<Quality>,
    /// 分数コードのベース音 (キーの度数, 臨時記号)
    pub bass: Option<(i32, i32)>,
    /// ルート位置のベースのオクターブ (後置の `'` / `,`。`6,` = ベースを度数どおりの帯の 1 オクターブ下に)
    pub oct: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    /// ダイアトニック 4 和音 ("7")
    Seventh,
    Maj,
    Min,
    Dim,
    Aug,
    Sus2,
    Sus4,
    Maj7,
    Min7,
    Dom7,
    M7b5,
    Dim7,
    Add9,
    Power,
    /// 6 の和音 (I6、クリシェの終着点など)
    Sixth,
    MinSixth,
    /// sus4 + 短 7 度 (ドミナントの前の浮遊感)
    Dom7Sus4,
}

const QUALITIES: &[(&str, Quality, &[i32])] = &[
    ("7", Quality::Seventh, &[]),
    ("maj", Quality::Maj, &[0, 4, 7]),
    ("min", Quality::Min, &[0, 3, 7]),
    ("dim", Quality::Dim, &[0, 3, 6]),
    ("aug", Quality::Aug, &[0, 4, 8]),
    ("sus2", Quality::Sus2, &[0, 2, 7]),
    ("sus4", Quality::Sus4, &[0, 5, 7]),
    ("maj7", Quality::Maj7, &[0, 4, 7, 11]),
    ("min7", Quality::Min7, &[0, 3, 7, 10]),
    ("dom7", Quality::Dom7, &[0, 4, 7, 10]),
    ("m7b5", Quality::M7b5, &[0, 3, 6, 10]),
    ("dim7", Quality::Dim7, &[0, 3, 6, 9]),
    ("add9", Quality::Add9, &[0, 4, 7, 14]),
    ("5", Quality::Power, &[0, 7]),
    ("6", Quality::Sixth, &[0, 4, 7, 9]),
    ("m6", Quality::MinSixth, &[0, 3, 7, 9]),
    ("7sus4", Quality::Dom7Sus4, &[0, 5, 7, 10]),
];

/// キーに対して解決済みのコード
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedChord {
    /// ルートのスケール段数 (0 始まり)
    pub root_step: i32,
    pub acc: i32,
    /// ルートからの半音数 (先頭 len 個が有効)
    pub tones: [i32; 4],
    pub len: usize,
    /// 分数コードのベース音の主音からの半音数。ルートと同じ音なら None。
    /// `resolve` は度数で書いたコードのルートと同じ帯 (主音から上の 1 オクターブ) に置き、
    /// `link_basses` が直前のベース音に最も近いオクターブへ動かす
    pub bass: Option<i32>,
    /// ルート位置のベースのオクターブ (`Chord::oct`)
    pub oct: i32,
}

impl ResolvedChord {
    /// 明確に dim / sus のコード (減三和音を含むもの、sus2・sus4・7sus4)。スケール外の構成音を
    /// メロディ・アルペジオに使ってよいコード (docs/melody.md 6.6)
    pub fn is_spice(&self) -> bool {
        let t = &self.tones[..self.len];
        (t.contains(&3) && t.contains(&6))
            || [&[0, 2, 7][..], &[0, 5, 7], &[0, 5, 7, 10]].contains(&t)
    }

    /// ベース音の主音からの半音数 (分数コードでなければルート。オクターブ記号の分を含む)
    pub fn bass_semis(&self, scale: Scale) -> i32 {
        self.bass
            .unwrap_or_else(|| scale.semis(self.root_step) + self.acc + 12 * self.oct)
    }
}

/// 時刻順のコード列で、分数コードのベース音を直前のコードのベース音に最も近いオクターブに置く
/// (同じ距離なら下)。ルート位置のコードのベースは度数どおりの帯 (主音から上の 1 オクターブ) のままなので、
/// ベースの順次進行 (IV – I/3 – ii、i – i/7# – i/7) やペダル (1 – 4/1 – 5/1) がオクターブで折り返さない。
/// `key` はその時刻の (主音の MIDI, スケール)
pub fn link_basses(chords: &mut [(f64, ResolvedChord)], key: impl Fn(f64) -> (i32, Scale)) {
    let mut prev: Option<i32> = None;
    for (t, c) in chords.iter_mut() {
        let (root, scale) = key(*t);
        if let (Some(b), Some(p)) = (c.bass.as_mut(), prev) {
            // root + b を p に最も近づける (差を -6〜+5 に)
            let d = (root + *b - p + 6).rem_euclid(12) - 6;
            *b = p + d - root;
        }
        prev = Some(root + c.bass_semis(scale));
    }
}

impl Chord {
    #[cfg_attr(target_arch = "wasm32", optimize(size))]
    pub fn parse(s: &str) -> Result<Chord, String> {
        let err = |m: &str| format!("コード '{s}': {m}");
        // 後置のオクターブ記号 (ルート位置のベースの高さ)
        let body = s.trim_end_matches(['\'', ',']);
        let marks = &s[body.len()..];
        let oct = marks.matches('\'').count() as i32 - marks.matches(',').count() as i32;
        if !marks.is_empty() && body.contains('/') {
            return Err(err(
                "分数コードのベース音は直前のベース音に最も近い高さに置かれるので、オクターブ記号は書けません",
            ));
        }
        let s = body;
        let (s, bass) = match s.split_once('/') {
            None => (s, None),
            Some((c, b)) => {
                // ベース音は度数 + 後置の # / b だけ (新しい書式なので旧表記の前置は読まない)
                let (acc, digits, rest) = parse_acc(b, b"").map_err(|e| err(&e))?;
                let deg = match digits {
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" if rest.is_empty() => {
                        digits.parse().unwrap()
                    }
                    _ => {
                        return Err(err(
                            "/ の後ろはベース音の度数 1〜7 (臨時記号は後ろに # / b。例: 1/3, 7b/1, 5/4#)",
                        ));
                    }
                };
                (c, Some((deg, acc)))
            }
        };
        // 臨時記号は度数の後ろに # / b (6b = 同主調から借りた bVI)。
        // 旧表記の前置 + / - と、一時期の前置 # / b も読む
        let (acc, digits, rest) = parse_acc(s, b"+-#b").map_err(|e| err(&e))?;
        let degree = match digits {
            "1" | "2" | "3" | "4" | "5" | "6" | "7" => digits.parse().unwrap(),
            _ => return Err(err("度数 1〜7 が必要です")),
        };
        let quality = if rest.is_empty() {
            None
        } else {
            let q = rest
                .strip_prefix('(')
                .and_then(|r| r.strip_suffix(')'))
                .ok_or_else(|| err("品質は 5(dom7) のように括弧で書きます"))?;
            let names: Vec<_> = QUALITIES.iter().map(|x| x.0).collect();
            Some(
                QUALITIES
                    .iter()
                    .find(|x| x.0 == q)
                    .ok_or_else(|| {
                        err(&format!(
                            "未知の品質 '{q}' (使えるもの: {})",
                            names.join(", ")
                        ))
                    })?
                    .1,
            )
        };
        Ok(Chord {
            acc,
            degree,
            quality,
            bass,
            oct,
        })
    }

    pub fn resolve(&self, scale: Scale) -> ResolvedChord {
        let rs = self.degree - 1;
        let mut tones = [0; 4];
        let len;
        match self.quality {
            None | Some(Quality::Seventh) => {
                len = if self.quality.is_some() { 4 } else { 3 };
                for (i, t) in tones.iter_mut().enumerate().take(len) {
                    *t = scale.semis(rs + 2 * i as i32) - scale.semis(rs);
                }
            }
            Some(q) => {
                let iv = QUALITIES.iter().find(|x| x.1 == q).unwrap().2;
                len = iv.len();
                tones[..len].copy_from_slice(iv);
            }
        }
        // ルートと同じ音のベース (1/1 など) は分数コードでないのと同じ
        let bass = self
            .bass
            .map(|(d, a)| scale.semis(d - 1) + a)
            .filter(|&b| b != scale.semis(rs) + self.acc);
        ResolvedChord {
            root_step: rs,
            acc: self.acc,
            tones,
            len,
            bass,
            oct: self.oct,
        }
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.degree)?;
        write_acc(f, self.acc)?;
        if let Some(q) = self.quality {
            write!(f, "({})", QUALITIES.iter().find(|x| x.1 == q).unwrap().0)?;
        }
        if let Some((d, a)) = self.bass {
            write!(f, "/{d}")?;
            write_acc(f, a)?;
        }
        let mark = if self.oct > 0 { "'" } else { "," };
        write!(f, "{}", mark.repeat(self.oct.unsigned_abs() as usize))
    }
}

/// 小節ごとのコード列 (例: "6 | 4 | 1 | 5 5(dom7)")。`|` で小節を区切り、
/// 1 小節内の複数コードは小節を等分する。`%` は直前の小節の繰り返し。
#[derive(Debug, Clone, PartialEq)]
pub struct ChordBars(pub Vec<Vec<Chord>>);

impl ChordBars {
    pub fn parse(s: &str) -> Result<ChordBars, String> {
        let mut bars: Vec<Vec<Chord>> = vec![];
        for (i, bar) in s.split('|').enumerate() {
            let toks: Vec<&str> = bar.split_whitespace().collect();
            let chords = if toks == ["%"] {
                bars.last()
                    .cloned()
                    .ok_or_else(|| "コード進行: 先頭の小節に % は使えません".to_string())?
            } else {
                toks.iter()
                    .map(|t| Chord::parse(t))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| format!("コード進行 {} 小節目: {e}", i + 1))?
            };
            if chords.is_empty() {
                return Err(format!("コード進行 {} 小節目が空です", i + 1));
            }
            bars.push(chords);
        }
        Ok(ChordBars(bars))
    }
}

impl fmt::Display for ChordBars {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (i, bar) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(" | ")?;
            }
            for (j, c) in bar.iter().enumerate() {
                if j > 0 {
                    f.write_str(" ")?;
                }
                write!(f, "{c}")?;
            }
        }
        Ok(())
    }
}
string_serde!(ChordBars);

// ---------------------------------------------------------------------------
// ノート記法
// ---------------------------------------------------------------------------

/// ノート列。1 トークン = 1 ノート / 休符 / 小節線。docs/score_format.md の「ノート記法」参照。
#[derive(Debug, Clone, PartialEq)]
pub struct NoteSeq(pub Vec<Token>);

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Note {
        pitches: Vec<Pitch>,
        dur: f64,
        vel: Option<u8>,
        tie: bool,
    },
    Rest {
        dur: f64,
    },
    /// 小節線 `|` (可読性のためだけのもので演奏には影響しない)
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pitch {
    /// スケール度数 (1 始まり、8 以上も可)、臨時記号 (半音)、オクターブ
    Degree { deg: i32, acc: i32, oct: i32 },
    /// 音階を持たない打撃 (`x`)
    Hit,
}

pub const DEFAULT_VEL: u8 = 100;

impl NoteSeq {
    /// 長さ (拍)
    pub fn len(&self) -> f64 {
        self.0
            .iter()
            .map(|t| match t {
                Token::Note { dur, .. } | Token::Rest { dur } => *dur,
                Token::Bar => 0.0,
            })
            .sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0.0
    }

    #[cfg_attr(target_arch = "wasm32", optimize(size))]
    pub fn parse(s: &str) -> Result<NoteSeq, String> {
        let mut toks = vec![];
        let mut dur = 1.0; // 音長は省略時に直前の値を引き継ぐ (初期値は 4 分音符)
        let mut chars = s.char_indices().peekable();
        while let Some(&(start, c)) = chars.peek() {
            if c.is_whitespace() {
                chars.next();
                continue;
            }
            // トークンの切り出し ([...] の中の空白はトークンを区切らない)
            let mut end = start;
            let mut depth = 0;
            while let Some(&(i, c)) = chars.peek() {
                if c.is_whitespace() && depth == 0 {
                    break;
                }
                match c {
                    '[' => depth += 1,
                    ']' => depth -= 1,
                    _ => {}
                }
                end = i + c.len_utf8();
                chars.next();
            }
            let text = &s[start..end];
            let col = s[..start].chars().count() + 1;
            let tok = parse_token(text, &mut dur)
                .map_err(|e| format!("ノート列 {col} 文字目 '{text}': {e}"))?;
            toks.push(tok);
        }
        Ok(NoteSeq(toks))
    }
}

fn parse_token(t: &str, dur: &mut f64) -> Result<Token, String> {
    if t == "|" {
        return Ok(Token::Bar);
    }
    // ピッチ部と修飾部 (:音長 @ベロシティ ~タイ) に分ける
    let (head, mut rest) = if t.starts_with('[') {
        let close = t.find(']').ok_or("']' がありません")?;
        (&t[..=close], &t[close + 1..])
    } else {
        let i = t.find([':', '@', '~']).unwrap_or(t.len());
        (&t[..i], &t[i..])
    };
    if let Some(r) = rest.strip_prefix(':') {
        let i = r.find(['@', '~']).unwrap_or(r.len());
        *dur = parse_dur(&r[..i])?;
        rest = &r[i..];
    }
    let mut vel = None;
    if let Some(r) = rest.strip_prefix('@') {
        let i = r.find('~').unwrap_or(r.len());
        let v: u8 = r[..i].parse().map_err(|_| "ベロシティは @0〜@127")?;
        if v > 127 {
            return Err("ベロシティは @0〜@127".into());
        }
        vel = Some(v);
        rest = &r[i..];
    }
    let tie = rest == "~";
    if !tie && !rest.is_empty() {
        return Err(format!("解釈できない部分 '{rest}'"));
    }
    if head == "r" || head == "." {
        if vel.is_some() || tie {
            return Err("休符にベロシティ・タイは付けられません".into());
        }
        return Ok(Token::Rest { dur: *dur });
    }
    let pitches = if let Some(inner) = head.strip_prefix('[') {
        let inner = inner.strip_suffix(']').ok_or("']' がありません")?;
        inner
            .split_whitespace()
            .map(parse_pitch)
            .collect::<Result<Vec<_>, _>>()?
    } else {
        vec![parse_pitch(head)?]
    };
    if pitches.is_empty() {
        return Err("[] の中に音がありません".into());
    }
    Ok(Token::Note {
        pitches,
        dur: *dur,
        vel,
        tie,
    })
}

/// 先頭から `set` に含まれる臨時記号 (`#` `+` = 半音上、`b` `-` = 半音下、複数可) を読み、
/// (半音数, バイト数) を返す。
fn take_acc(s: &str, set: &[u8]) -> (i32, usize) {
    let n = s.bytes().take_while(|c| set.contains(c)).count();
    let acc = s
        .bytes()
        .take(n)
        .map(|c| if c == b'#' || c == b'+' { 1 } else { -1 })
        .sum();
    (acc, n)
}

/// 度数の臨時記号を読む: 度数の後ろの `#` / `b` (新表記) か、前の `pre` (旧表記) のどちらか一方。
/// 戻り値は (半音数, 度数の前の臨時記号のバイト数, 度数の後ろの臨時記号の直後からの残り)。
/// 音長の `b` (拍) は `:` の後ろにしか現れないので、度数の後ろの `b` とは衝突しない (`7b:3b`)。
fn parse_acc<'a>(s: &'a str, pre: &[u8]) -> Result<(i32, &'a str, &'a str), String> {
    let (a, n) = take_acc(s, pre);
    let body = &s[n..];
    let nd = body.bytes().take_while(u8::is_ascii_digit).count();
    let (b, m) = take_acc(&body[nd..], b"#b");
    if n > 0 && m > 0 {
        return Err("臨時記号は度数の前と後ろの一方だけに書いてください".into());
    }
    Ok((a + b, &body[..nd], &body[nd + m..]))
}

/// 臨時記号は主音 (F#, Bb) と同じく度数の後ろに # / b で書く
fn write_acc(f: &mut fmt::Formatter, acc: i32) -> fmt::Result {
    let c = if acc > 0 { "#" } else { "b" };
    f.write_str(&c.repeat(acc.unsigned_abs() as usize))
}

fn parse_pitch(s: &str) -> Result<Pitch, String> {
    if s == "x" {
        return Ok(Pitch::Hit);
    }
    if s.starts_with(['#', 'b']) {
        return Err(format!(
            "音高 '{s}': 臨時記号は度数の後ろに書きます (例: 4#, 7b)"
        ));
    }
    // ノート列の前置は旧表記の + / - だけ (前置の # は YAML のコメントになりやすいので受け付けない)
    let (acc, digits, rest) = parse_acc(s, b"+-").map_err(|e| format!("音高 '{s}': {e}"))?;
    let deg: i32 = digits
        .parse()
        .map_err(|_| format!("音高 '{s}': 度数 (1 以上の数字) か x が必要です"))?;
    if deg < 1 {
        return Err(format!("音高 '{s}': 度数は 1 から"));
    }
    let mut oct = 0;
    for c in rest.chars() {
        match c {
            '\'' => oct += 1,
            ',' => oct -= 1,
            _ => return Err(format!("音高 '{s}': 解釈できない文字 '{c}'")),
        }
    }
    Ok(Pitch::Degree { deg, acc, oct })
}

const NOTE_VALUES: [u32; 7] = [1, 2, 4, 8, 16, 32, 64];

/// 音長: "4" (4 分) "8." (付点 8 分) "16t" (3 連 16 分) "3b" (3 拍) → 拍数
fn parse_dur(s: &str) -> Result<f64, String> {
    let err = || format!("音長 '{s}': 1,2,4,8,16,32,64 (+付点 . / 3 連 t) か 拍数+b (例: 3b)");
    if let Some(b) = s.strip_suffix('b') {
        let v: f64 = b.parse().map_err(|_| err())?;
        return if v > 0.0 && v.is_finite() {
            Ok(v)
        } else {
            Err(err())
        };
    }
    let nd = s.chars().take_while(|c| c.is_ascii_digit()).count();
    let v: u32 = s[..nd].parse().map_err(|_| err())?;
    if !NOTE_VALUES.contains(&v) {
        return Err(err());
    }
    let rest = &s[nd..];
    let dots = rest.chars().take_while(|&c| c == '.').count();
    let trip = match &rest[dots..] {
        "" => false,
        "t" => true,
        _ => return Err(err()),
    };
    Ok(note_value_beats(v, dots, trip))
}

fn note_value_beats(v: u32, dots: usize, trip: bool) -> f64 {
    let b = 4.0 / v as f64 * (2.0 - 0.5f64.powi(dots as i32));
    if trip { b * 2.0 / 3.0 } else { b }
}

fn fmt_dur(beats: f64) -> String {
    for v in NOTE_VALUES {
        for dots in 0..=2 {
            for trip in [false, true] {
                if (note_value_beats(v, dots, trip) - beats).abs() < 1e-9 {
                    return format!("{v}{}{}", ".".repeat(dots), if trip { "t" } else { "" });
                }
            }
        }
    }
    format!("{beats}b")
}

impl fmt::Display for Pitch {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Pitch::Hit => f.write_str("x"),
            Pitch::Degree { deg, acc, oct } => {
                write!(f, "{deg}")?;
                write_acc(f, acc)?;
                let c = if oct > 0 { "'" } else { "," };
                f.write_str(&c.repeat(oct.unsigned_abs() as usize))
            }
        }
    }
}

impl fmt::Display for NoteSeq {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut cur = 1.0;
        for (i, t) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(" ")?;
            }
            let d = match t {
                Token::Bar => {
                    f.write_str("|")?;
                    continue;
                }
                Token::Rest { dur } => {
                    f.write_str(".")?;
                    *dur
                }
                Token::Note { pitches, dur, .. } => {
                    if pitches.len() == 1 {
                        write!(f, "{}", pitches[0])?;
                    } else {
                        let ps: Vec<String> = pitches.iter().map(|p| p.to_string()).collect();
                        write!(f, "[{}]", ps.join(" "))?;
                    }
                    *dur
                }
            };
            if d != cur {
                write!(f, ":{}", fmt_dur(d))?;
                cur = d;
            }
            if let Token::Note { vel, tie, .. } = t {
                if let Some(v) = vel {
                    write!(f, "@{v}")?;
                }
                if *tie {
                    f.write_str("~")?;
                }
            }
        }
        Ok(())
    }
}
string_serde!(NoteSeq);

/// オートメーション用エンベロープ: "拍=値" の並び (例: "0=200 8=8000")。
/// 拍は clip 先頭からの位置 (昇順、同じ拍を 2 つ書くと段差)。
#[derive(Debug, Clone, PartialEq)]
pub struct Envelope(pub Vec<(f64, f32)>);

impl Envelope {
    pub fn parse(s: &str) -> Result<Envelope, String> {
        let mut pts: Vec<(f64, f32)> = vec![];
        for t in s.split_whitespace() {
            let err = || format!("エンベロープ '{t}': 拍=値 (例: 4=0.5) で書いてください");
            let (b, v) = t.split_once('=').ok_or_else(err)?;
            let (b, v): (f64, f32) = (b.parse().map_err(|_| err())?, v.parse().map_err(|_| err())?);
            if !b.is_finite() || b < 0.0 || !v.is_finite() || pts.last().is_some_and(|p| p.0 > b) {
                return Err(format!(
                    "エンベロープ '{t}': 拍は 0 以上の昇順にしてください"
                ));
            }
            pts.push((b, v));
        }
        if pts.is_empty() {
            return Err("エンベロープが空です".into());
        }
        Ok(Envelope(pts))
    }
}

impl fmt::Display for Envelope {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let s: Vec<String> = self.0.iter().map(|(b, v)| format!("{b}={v}")).collect();
        f.write_str(&s.join(" "))
    }
}
string_serde!(Envelope);

// ---------------------------------------------------------------------------
// 度数 → 音高
// ---------------------------------------------------------------------------

/// 配置側の音高トランスフォーム
#[derive(Debug, Clone, Copy, Default)]
pub struct Transform {
    pub transpose: i32,
    pub octave: i32,
    pub follow: Follow,
}

/// 度数表記の音を MIDI ノート番号にする。`chord` は follow が none 以外のときに使う
/// (コードが無ければ主音上のコード扱い)。
pub fn degree_to_midi(
    p: Pitch,
    root: i32,
    scale: Scale,
    chord: Option<&ResolvedChord>,
    tf: Transform,
) -> i32 {
    let Pitch::Degree { deg, acc, oct } = p else {
        return 60;
    };
    let step = deg - 1 + tf.transpose;
    let base = match (tf.follow, chord) {
        (Follow::None, _) | (_, None) => root + scale.semis(step),
        // 3 / 5 / 7 度はコードの構成音 (品質を明示したコードや借用和音ではスケールの音と違う) を使う。
        // コードに無い度数 (2 / 4 / 6 度、7 度の無いコードの 7 度) はルートからスケールの音程で数える。
        // ダイアトニックのコードではスケールの音と構成音が一致するので、従来と同じ音になる
        (Follow::Root, Some(c)) => {
            let (idx, o) = (step.rem_euclid(7), step.div_euclid(7));
            let croot = root + scale.semis(c.root_step) + c.acc;
            let p = if idx % 2 == 0 && ((idx / 2) as usize) < c.len {
                croot + c.tones[(idx / 2) as usize]
            } else {
                croot + scale.semis(c.root_step + idx) - scale.semis(c.root_step)
            };
            // 分数コード: 1 度 (8, 15 …) はベース音。ほかの度数はルート位置と同じ音 (ベース音がルートから
            // オクターブ近く離れたとき (link_basses) は、ルートをベース音に最も近づけるオクターブだけ動かす)。
            // パターンの 5, や 7, がベース音の 1 オクターブ下まで落ちない
            if c.bass.is_some() {
                let b = root + c.bass_semis(scale);
                if idx == 0 {
                    b + 12 * o
                } else {
                    p + b - croot + (croot - b + 6).rem_euclid(12) - 6 + 12 * o
                }
            } else {
                p + 12 * (o + c.oct)
            }
        }
        (Follow::ChordNear, Some(c)) => {
            let (idx, o) = (step.rem_euclid(7), step.div_euclid(7));
            let croot = root + scale.semis(c.root_step) + c.acc;
            // 回すのは三和音 (先頭 3 音まで)。密集の積み方で k 番目の音 (0 = ルート位置の根音、負は下のオクターブ)
            let n = c.len.min(3) as i32;
            let tone = |k: i32| croot + c.tones[k.rem_euclid(n) as usize] + 12 * k.div_euclid(n);
            // 最低音 (1 度) は主音以上で最も低い構成音。3 / 5 度はその上に積む。8 度 (三和音の 7 度も) は最低音のオクターブ上
            let mut j = -2 * n;
            while tone(j) < root {
                j += 1;
            }
            if idx % 2 == 0 && (idx / 2 < n || (idx == 6 && c.len == 3)) {
                tone(j + idx / 2 + n * o)
            } else if idx == 6 && c.len == 4 {
                // 4 つ目の構成音 (7 度・6 度・add9 の 9 度) は最低音から上の 1 オクターブ (密集の内声。
                // 最低音は三和音の音なので、7 度が一番下に来ることはない)
                let b = tone(j);
                b + (croot + c.tones[3] - b).rem_euclid(12) + 12 * o
            } else {
                // 構成音でない度数 (2 / 4 / 6 度、9 度) は最低音から上の 1 オクターブに置く
                let b = tone(j) + 12 * o;
                b + (root + scale.semis(c.root_step + idx) + c.acc - b).rem_euclid(12)
            }
        }
        (Follow::Chord | Follow::ChordScale, Some(c)) => {
            let (idx, o) = (step.rem_euclid(7), step.div_euclid(7));
            let croot = root + scale.semis(c.root_step) + c.acc;
            let m = if idx % 2 == 0 && ((idx / 2) as usize) < c.len {
                croot + c.tones[(idx / 2) as usize] + 12 * o
            } else if idx == 6 {
                croot + 12 * (o + 1) // 7 度を持たないコードではルートのオクターブ上
            } else {
                root + scale.semis(c.root_step + idx) + c.acc + 12 * o
            };
            let in_scale =
                |x: i32| (0..7).any(|k| (scale.semis(k) - (x - root)).rem_euclid(12) == 0);
            if tf.follow == Follow::Chord || c.is_spice() || in_scale(m + acc) {
                m
            } else {
                // スケール内の構成音のうち最も近い音 (同じ距離なら下)。無ければ (転調の準備の和音などで
                // 構成音が全部スケール外) 近いスケールの音
                let near = |ok: &dyn Fn(i32) -> bool| {
                    (0..=6)
                        .flat_map(|d| [m + acc - d, m + acc + d])
                        .find(|&x| ok(x))
                        .map(|x| x - acc)
                };
                let ct = |x: i32| {
                    c.tones[..c.len]
                        .iter()
                        .any(|&t| (x - croot - t).rem_euclid(12) == 0)
                };
                near(&|x| in_scale(x) && ct(x))
                    .or_else(|| near(&in_scale))
                    .unwrap_or(m)
            }
        }
    };
    base + acc + 12 * (oct + tf.octave)
}

pub fn midi_to_hz(m: f32) -> f32 {
    440.0 * ((m - 69.0) / 12.0).exp2()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notation_roundtrip() {
        let src = "1:8 3 5' 4#,@90~ 4 | [1 3 5]:2. . x:16t 7b:3b r:4";
        let seq = NoteSeq::parse(src).unwrap();
        assert_eq!(seq.0.len(), 11);
        assert_eq!(
            seq.0[3],
            Token::Note {
                pitches: vec![Pitch::Degree {
                    deg: 4,
                    acc: 1,
                    oct: -1
                }],
                dur: 0.5,
                vel: Some(90),
                tie: true
            }
        );
        assert_eq!(
            seq.0[6],
            Token::Note {
                pitches: vec![
                    Pitch::Degree {
                        deg: 1,
                        acc: 0,
                        oct: 0
                    },
                    Pitch::Degree {
                        deg: 3,
                        acc: 0,
                        oct: 0
                    },
                    Pitch::Degree {
                        deg: 5,
                        acc: 0,
                        oct: 0
                    }
                ],
                dur: 3.0,
                vel: None,
                tie: false
            }
        );
        assert_eq!(seq.0[7], Token::Rest { dur: 3.0 });
        assert!((seq.len() - (0.5 * 5.0 + 3.0 + 3.0 + 1.0 / 6.0 + 3.0 + 1.0)).abs() < 1e-9);
        let again = NoteSeq::parse(&seq.to_string()).unwrap();
        assert_eq!(seq, again);
        assert!(NoteSeq::parse("1 2 q").unwrap_err().contains("5 文字目"));
        assert!(NoteSeq::parse("1:3").is_err());
        assert_eq!(
            ChordBars::parse("6 | % | -7 5(dom7)").unwrap().to_string(),
            "6 | 6 | 7b 5(dom7)"
        );
        // 借用和音は度数の後ろに # / b で書き出す (旧表記の前置 + / - と前置 # / b も読む)。
        // 品質 (6, m6, 7sus4)
        assert_eq!(
            ChordBars::parse("b6 | +4(dim7) | 1(6) 4(m6) | 5(7sus4) 6b 4#(dim)")
                .unwrap()
                .to_string(),
            "6b | 4#(dim7) | 1(6) 4(m6) | 5(7sus4) 6b 4#(dim)"
        );
        let c = Chord::parse("7b(maj)").unwrap().resolve(Scale::Major);
        assert_eq!(
            (c.root_step, c.acc, c.tones[..c.len].to_vec()),
            (6, -1, vec![0, 4, 7])
        );
    }

    #[test]
    fn degree_to_pitch() {
        let a = Root::parse("A").unwrap().midi; // A4 = 69
        assert_eq!(a, 69);
        assert_eq!(Root::parse("Bb3").unwrap().midi, 58);
        let n = |s: &str| {
            NoteSeq::parse(s)
                .unwrap()
                .0
                .into_iter()
                .map(|t| match t {
                    Token::Note { pitches, .. } => pitches[0],
                    _ => unreachable!(),
                })
                .collect::<Vec<_>>()
        };
        let tf = Transform::default();
        // A マイナー: 1=A4, 3=C5, 7=G5, 7#=G#5, 8=A5, 5,=E4
        let m: Vec<i32> = n("1 3 7 7# 8 5,")
            .into_iter()
            .map(|p| degree_to_midi(p, a, Scale::Minor, None, tf))
            .collect();
        assert_eq!(m, [69, 72, 79, 80, 81, 64]);
        // 転調: B マイナーへ (同じ度数が全音上がる)
        let b = Root::parse("B").unwrap().midi;
        assert_eq!(degree_to_midi(n("3")[0], b, Scale::Minor, None, tf), 74);
        // コード追従: A マイナーの 6 (F メジャー) 上で 1 3 5 7 → F A C F(上)
        let c = Chord::parse("6").unwrap().resolve(Scale::Minor);
        let tf = Transform {
            follow: Follow::Chord,
            ..tf
        };
        let m: Vec<i32> = n("1 3 5 7")
            .into_iter()
            .map(|p| degree_to_midi(p, a, Scale::Minor, Some(&c), tf))
            .collect();
        assert_eq!(m, [77, 81, 84, 89]);
        // 和声的なドミナント: 5(maj) の 3 度は G#
        let c = Chord::parse("5(maj)").unwrap().resolve(Scale::Minor);
        assert_eq!(degree_to_midi(n("3")[0], a, Scale::Minor, Some(&c), tf), 80);
        // follow: chord_scale: スケール外の構成音 (G#) は近くのスケール内の構成音 (B) に、ほかはそのまま。
        // dim (7(dim) = G# B D) の上ではスケール外の構成音も鳴らす
        let cs = Transform {
            follow: Follow::ChordScale,
            ..tf
        };
        let m: Vec<i32> = n("1 3 5")
            .into_iter()
            .map(|p| degree_to_midi(p, a, Scale::Minor, Some(&c), cs))
            .collect();
        assert_eq!(m, [76, 83, 83]);
        let d = Chord::parse("7#(dim)").unwrap().resolve(Scale::Minor);
        assert_eq!(degree_to_midi(n("1")[0], a, Scale::Minor, Some(&d), cs), 80);
        // follow: root でも 3 / 5 度はコードの構成音: C メジャーの bVII (Bb) の 5 度は F、V(maj) in Am の 3 度は G#
        let root = Transform {
            follow: Follow::Root,
            ..tf
        };
        let c = Chord::parse("7b(maj)").unwrap().resolve(Scale::Major);
        assert_eq!(
            degree_to_midi(n("5")[0], 60, Scale::Major, Some(&c), root),
            77
        );
        let c = Chord::parse("5(maj)").unwrap().resolve(Scale::Minor);
        assert_eq!(
            degree_to_midi(n("3")[0], a, Scale::Minor, Some(&c), root),
            80
        );
        assert!((midi_to_hz(69.0) - 440.0).abs() < 1e-3);
    }

    /// follow: chord_near: 主音から上の 1 オクターブに最低音が入る転回形 (密集の積み方のまま回す)。
    /// 長 7 度を含むコードはルート位置
    #[test]
    fn chord_near_voicing() {
        let at = |c: &str, notes: &str, scale: Scale| -> Vec<i32> {
            let c = Chord::parse(c).unwrap().resolve(scale);
            let tf = Transform {
                follow: Follow::ChordNear,
                ..Transform::default()
            };
            let Token::Note { pitches, .. } = &NoteSeq::parse(notes).unwrap().0[0] else {
                unreachable!()
            };
            pitches
                .iter()
                .map(|&p| degree_to_midi(p, 60, scale, Some(&c), tf))
                .collect()
        };
        // C メジャー: I = C E G (ルート位置のまま)、IV = C F A、V = D G B、vi = C E A、ii = D F A
        let tri = "[1 3 5]";
        assert_eq!(at("1", tri, Scale::Major), [60, 64, 67]);
        assert_eq!(at("4", tri, Scale::Major), [60, 65, 69]);
        assert_eq!(at("5", tri, Scale::Major), [62, 67, 71]);
        assert_eq!(at("6", tri, Scale::Major), [60, 64, 69]);
        assert_eq!(at("2", tri, Scale::Major), [62, 65, 69]);
        // 8 (と三和音の 7) は最低音のオクターブ上、構成音でない 2 / 9 度は最低音から上の 1 オクターブ・その上
        assert_eq!(at("4", "[1 3 5 8 7]", Scale::Major), [60, 65, 69, 72, 72]);
        assert_eq!(at("4", "[1 2 9]", Scale::Major), [60, 67, 79]);
        // 4 和音は三和音を回して 7 度を最低音から上の 1 オクターブ (内声) に: V7 = D F G B、IVmaj7 = C E F A
        assert_eq!(at("5(7)", "[1 3 5 7]", Scale::Major), [62, 67, 71, 65]);
        assert_eq!(at("4(maj7)", "[1 3 5 7]", Scale::Major), [60, 65, 69, 64]);
        // 4 和音の上で三和音の clip は三和音だけ (7 度を足さない)
        assert_eq!(at("1(maj7)", "[1 3 5]", Scale::Major), [60, 64, 67]);
        // 借用和音 bVII (Bb D F) は D F Bb。オクターブ記号はそのまま効く
        assert_eq!(at("7b(maj)", "[1 3 5,]", Scale::Major), [62, 65, 58]);
    }

    /// 臨時記号: 度数の後ろの # / b で書き出し、旧表記の前置 + / - も同じ意味で読む
    #[test]
    fn accidentals_sharp_flat() {
        let p = |s: &str| NoteSeq::parse(s).unwrap();
        let new = p("4# 7b 1## 3bb' [1 3# 5b]:8 4#,:3b 2b:2.@90~ 7b:8t x . r 7#,:8. 3b'@90~");
        let old = p("+4 -7 ++1 --3' [1 +3 -5]:8 +4,:3b -2:2.@90~ -7:8t x . r +7,:8. -3'@90~");
        assert_eq!(new, old);
        assert_eq!(
            old.to_string(),
            "4# 7b 1## 3bb' [1 3# 5b]:8 4#,:2. 2b@90~ 7b:8t x . . 7#,:8. 3b'@90~"
        );
        // 音長の b (拍) は : の後ろだけ: 7b = ♭7、7:3b = 7 度を 3 拍、7b:3b = ♭7 を 3 拍
        let deg = |deg, acc| Pitch::Degree { deg, acc, oct: 0 };
        let note = |t: &Token| match t {
            Token::Note { pitches, dur, .. } => (pitches[0], *dur),
            _ => unreachable!(),
        };
        let v = p("7b 7:3b 7b:3b 7b 7#:8 x 7b");
        let got: Vec<_> = v.0.iter().map(note).collect();
        assert_eq!(
            got,
            [
                (deg(7, -1), 1.0),
                (deg(7, 0), 3.0),
                (deg(7, -1), 3.0),
                (deg(7, -1), 3.0), // 音長は直前の 3 拍を引き継ぐ
                (deg(7, 1), 0.5),
                (Pitch::Hit, 0.5),
                (deg(7, -1), 0.5),
            ]
        );
        assert_eq!(v.to_string(), "7b 7:2. 7b 7b 7#:8 x 7b");
        // 曖昧・不正なもの: 前置 # / b (ノート列では受け付けない)、前置と後置の混在、
        // 音長より後ろの臨時記号、度数の無い臨時記号、打撃・休符への臨時記号
        for bad in [
            "#4", "b7", "-7b", "+4#", "7,b", "7:8b#", "b", "#", "xb", ".b", "r#", "7:b",
        ] {
            assert!(NoteSeq::parse(bad).is_err(), "{bad}");
        }
        // コード: 旧表記・前置 # / b は読めて、後置に正規化。前置と後置の混在はエラー
        assert_eq!(
            ChordBars::parse("+4 | -7 --3 | #4 b6 | 6bb")
                .unwrap()
                .to_string(),
            "4# | 7b 3bb | 4# 6b | 6bb"
        );
        for bad in ["b7b", "#4#", "+4b", "7b5", "b", "8b"] {
            assert!(Chord::parse(bad).is_err(), "{bad}");
        }
    }

    /// ジャンルは名前のまま持つ (登録簿に無い名前・別名も読めて、同じ綴りで書き出す)
    #[test]
    fn genre_is_an_open_name() {
        for g in ["pianohouse", "outrun", "acme/hardstyle"] {
            let y = mini_score("1", "1").replace("genre: pianohouse", &format!("genre: {g}"));
            let s = Score::from_yaml(&y).unwrap();
            assert_eq!(s.genre, GenreId::new(g));
            assert!(s.to_yaml().unwrap().contains(&format!("\ngenre: {g}\n")));
        }
        assert!(
            Score::from_yaml(&mini_score("1", "1").replace("genre: pianohouse", "genre: ''"))
                .is_err()
        );
    }

    fn mini_score(notes: &str, prog: &str) -> String {
        format!(
            "title: t\ngenre: pianohouse\nbars: 2\ntempo: [{{ at: 1, bpm: 120 }}]\n\
             key: [{{ at: 1, root: F#, scale: minor }}]\nchords:\n  - {{ at: 1, prog: {prog} }}\n\
             clips:\n  a:\n    notes: {notes}\nnodes:\n  - {{ id: t, type: track, clips: [{{ clip: a, at: 1 }}] }}\n  \
             - {{ id: t/inst, type: synth, in: {{ notes: t }} }}\n  - {{ id: out, type: renderer, in: {{ audio: t/inst }} }}\n"
        )
    }

    /// 後置の # は直前が空白にならないので、引用符なしのプレーンスカラー (フロー形式 {...} の中も)
    /// のまま欠けずに往復する
    #[test]
    fn yaml_roundtrip_with_sharps() {
        let notes = "1 4# | 3#:8. [1 3# 5b]:8 2## 7b:5b 7#,:8.";
        let prog = "4#(dim7) 7b | 1#";
        let s = Score::from_yaml(&mini_score(notes, prog)).unwrap();
        assert_eq!(s.clips["a"].notes.as_ref().unwrap().to_string(), notes);
        assert_eq!(s.chords[0].prog.to_string(), prog);
        let y = s.to_yaml().unwrap();
        assert!(
            y.contains("4#(dim7) 7b | 1#") && y.contains("1 4# | 3#:8."),
            "{y}"
        );
        let back = Score::from_yaml(&y).unwrap_or_else(|e| panic!("{e}\n{y}"));
        assert_eq!(back, s);
        // 引用符付き・ブロック形式でも同じ
        let q = mini_score(&format!("'{notes}'"), &format!("\"{prog}\""));
        assert_eq!(Score::from_yaml(&q).unwrap(), s);
        let block = mini_score(&format!("|\n      {notes}\n"), prog);
        assert_eq!(Score::from_yaml(&block).unwrap(), s);
        // 旧表記の譜面を読んで書き出すと後置に正規化され、意味は変わらない
        let old = Score::from_yaml(&mini_score(
            "1 +4 | +3:8. [1 +3 -5]:8 ++2 -7:5b +7,:8.",
            "\"+4(dim7) -7 | +1\"",
        ))
        .unwrap();
        assert_eq!(old, s);
    }

    /// 分数コード: `/` の後ろはベース音のキーの度数 (後置の # / b)。往復・位置付きのエラー・
    /// follow: root はベース音、follow: chord はコードの構成音
    #[test]
    fn slash_chords() {
        let prog = "1/3 5/7 6(min7)/5 4/1 5(7)/4 | 2(min)/1 4/5 7b/1 1/5 5/4# 1/1";
        let s = Score::from_yaml(&mini_score("1", prog)).unwrap();
        assert_eq!(s.chords[0].prog.to_string(), prog);
        let y = s.to_yaml().unwrap();
        assert!(y.contains(prog), "{y}");
        assert_eq!(Score::from_yaml(&y).unwrap(), s);
        for bad in [
            "1/", "/3", "1/8", "1/b7", "1/#4", "1/3(min)", "1/3/5", "1/x", "1/0",
        ] {
            assert!(Chord::parse(bad).is_err(), "{bad}");
        }
        let e = Score::from_yaml(&mini_score("1", "\"1 | 4 5/b7\"")).unwrap_err();
        assert!(e.contains("2 小節目") && e.contains("5/b7"), "{e}");

        let n = |s: &str| match NoteSeq::parse(s).unwrap().0[0] {
            Token::Note { ref pitches, .. } => pitches[0],
            _ => unreachable!(),
        };
        let at = |c: &str, f: Follow, notes: &str, scale: Scale| -> Vec<i32> {
            let c = Chord::parse(c).unwrap().resolve(scale);
            let tf = Transform {
                follow: f,
                ..Transform::default()
            };
            notes
                .split(' ')
                .map(|p| degree_to_midi(n(p), 48, scale, Some(&c), tf))
                .collect()
        };
        let pats = "1 3 5 8 5, 7,";
        // C3 メジャー: ベースは度数で書いたコードのルートと同じ高さ (5/7 の B は 7 の B2)。
        // 1 / 8 はベース音、ほかはルート位置と同じ音 (4/1 の 5 は C4、5, は C3 = ベース音)
        assert_eq!(
            at("5/7", Follow::Root, pats, Scale::Major),
            [59, 59, 62, 71, 50, 53]
        );
        assert_eq!(
            at("1/3", Follow::Root, pats, Scale::Major),
            [52, 52, 55, 64, 43, 59 - 12]
        );
        assert_eq!(
            at("4/1", Follow::Root, pats, Scale::Major),
            [48, 57, 60, 60, 48, 52]
        );
        // 7b/1 (コード外のベース)、5(maj)/7# in A マイナー相当 (C マイナーの B)
        assert_eq!(
            at("7b(maj)/1", Follow::Root, "1 3 5", Scale::Major),
            [48, 50, 53]
        );
        assert_eq!(at("5(maj)/7#", Follow::Root, "1 3", Scale::Minor), [59, 59]);
        // follow: chord は分数コードでも従来どおり (ルート位置の構成音)
        for f in [Follow::Chord, Follow::None] {
            assert_eq!(
                at("5/7", f, pats, Scale::Major),
                at("5", f, pats, Scale::Major)
            );
        }
        // ベース音は直前のベース音に最も近いオクターブ (ルート位置は度数どおりの帯のまま)
        let line = |prog: &str, scale: Scale| -> Vec<i32> {
            let mut v: Vec<(f64, ResolvedChord)> = prog
                .split(' ')
                .enumerate()
                .map(|(i, c)| (i as f64, Chord::parse(c).unwrap().resolve(scale)))
                .collect();
            link_basses(&mut v, |_| (48, scale));
            v.iter()
                .map(|(_, c)| {
                    degree_to_midi(
                        n("1"),
                        48,
                        scale,
                        Some(c),
                        Transform {
                            follow: Follow::Root,
                            ..Transform::default()
                        },
                    )
                })
                .collect()
        };
        assert_eq!(line("4 1/3 2", Scale::Major), [53, 52, 50]);
        assert_eq!(
            line("5 1 4/1 5/1 7b(maj)/1", Scale::Major),
            [55, 48, 48, 48, 48]
        );
        assert_eq!(line("4 1/5 5", Scale::Major), [53, 55, 55]);
        assert_eq!(
            line("1 1/7# 1/7 1/6# 4", Scale::Minor),
            [48, 47, 46, 45, 53]
        );
        // 折り返しはルート位置の側で起きる (I – V/7 – vi は B1 → A2)
        assert_eq!(line("1 5/7 6", Scale::Major), [48, 47, 57]);
        // ルート位置のオクターブ記号: 6, で帯の 1 オクターブ下 (I – V/7 – vi, は C B A と下降)。
        // パターンのほかの度数も一緒に動く。次の分数コードは記号の付いた高さに寄せる
        assert_eq!(line("1 5/7 6, 4/5", Scale::Major), [48, 47, 45, 43]);
        assert_eq!(
            at("6,", Follow::Root, pats, Scale::Major),
            at("6", Follow::Root, pats, Scale::Major)
                .iter()
                .map(|x| x - 12)
                .collect::<Vec<_>>()
        );
        assert_eq!(line("1 4'", Scale::Major), [48, 65]);
        let c = Chord::parse("5(7),").unwrap();
        assert_eq!((c.oct, c.to_string()), (-1, "5(7),".to_string()));
        assert_eq!(Chord::parse("2''").unwrap().to_string(), "2''");
        // 分数コードはベース音を直前に寄せるので記号は書けない
        assert!(Chord::parse("1/3,").is_err());
        // ルートと同じベース (1/1) は分数コードでないのと同じ
        assert_eq!(
            at("1/1", Follow::Root, pats, Scale::Major),
            at("1", Follow::Root, pats, Scale::Major)
        );
    }

    /// 前置で「空白 + #」と書くとコメントとして音が消えるので、読み込み時にエラーにする
    #[test]
    fn lost_accidental_is_error() {
        for (notes, prog) in [
            ("1 #4 5", "1"),
            ("1 5 3", "1 #4 | 5"),
            ("1 ##4", "1"),
            ("1", "#4"),
        ] {
            let e = Score::from_yaml(&mini_score(notes, prog)).unwrap_err();
            assert!(e.contains("コメント"), "{notes} / {prog}: {e}");
        }
        // 引用符の中・普通のコメント・オクターブ記号の ' は誤検出しない
        let ok = mini_score("1 5' 4# # コメント", "'#4 | b7'");
        Score::from_yaml(&ok).unwrap();
        let ok = mini_score("7b 3 #コメント", "\"1 | #4 it''s\" ");
        assert!(!Score::from_yaml(&ok).unwrap_err().contains("コメント"));
    }

    /// 同梱の examples がすべて読め、書き出し → 再読込で変わらない
    #[test]
    fn examples_load_and_roundtrip() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
        let mut n = 0;
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.extension().is_some_and(|x| x == "yaml") {
                let s = Score::from_yaml(&std::fs::read_to_string(&path).unwrap())
                    .unwrap_or_else(|e| panic!("{path:?}: {e}"));
                let y = s.to_yaml().unwrap();
                assert_eq!(Score::from_yaml(&y).unwrap(), s, "{path:?}");
                n += 1;
            }
        }
        assert!(n >= 3);
    }
}
