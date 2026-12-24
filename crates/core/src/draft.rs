//! 作曲のまとまり `Draft` (docs/node_graph.md 8.1・10.3 の N8)。
//!
//! 配線にする前の譜面: 先頭の項目 + トラック (音源 → エフェクトの列 → 音量・パン) + マスター。作曲はこれを組み、最後に
//! [`Draft::lower`] で配線の譜面 ([`Score`]) にする。YAML は配線にする前の譜面の形 (`tracks:`・`master:`) のまま読み書きする
//! (譜面のダイジェストはこの形で取る。9.3)。
//!
//! 下ろしの ID (6.8 の慣習): トラック `bass` は `bass` (track) → `bass/inst` → (`bass/input`) → `bass/fx0`〜 → `bass/fader`、
//! マスターは `master` (mixer) → `master/fx0`〜 → `master/gain` → `master/band` → `master/limit` → `out` (renderer)。
//! マスターの env の clip は音符の無い track `master/clips`。グループはトラック名 (マスターは `master`)。
//! env の配置の出力の名前は、動かすパラメータから `volume`・`pan`・`input`・`fx<番号>_<名前>`・音源のパラメータ名。
//!
//! バス (`buses`、docs/node_graph.md 8.1 の `b.bus`): `verb` は `verb` (mixer) → `verb/fx0`〜 → `verb/fader` で、マスターの mixer へ。
//! mixer の入力は `from` のトラックの fader (そのトラックはマスターへ行かない) の後に、`sends` のトラックの `<トラック>/send<k>`
//! (fader の後の gain。k はトラックごとにバスの順・送りの順に 0 から)。グループはバスの名前。
//!
//! オシレータの差し込み (`oscs`、docs/osc_plugin.md 2.7): トラック `lead` のシンセの差し込み口 `osc`・`osc2`・`sub` に差すノードは
//! `lead/osc`・`lead/osc2`・`lead/sub` (`lead/inst` の後ろ) で、`lead/inst` の `in:` に `notes` に続けて差し込み口の順に書く。
//! オートメーションは トラックの clips に `param: <差し込み口>.<パラメータ>` (例 `osc.position`)。

use crate::fx::{FxSpec, num_index};
use crate::render::{Target, parse_target};
use crate::score::{
    ChordProg, Clip, GenreId, Instrument, KeyChange, MeterChange, MoodInfo, Node, NodeKind,
    Placement, PluginNode, PortRef, Score, Section, TempoChange, default_meter, flow_drum,
    flow_items, is_default, one,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// 配線にする前の譜面 (作曲のまとまり)。先頭の項目は [`Score`] と同じ
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub title: String,
    pub genre: GenreId,
    #[serde(default)]
    pub seed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mood: Option<MoodInfo>,
    pub bars: u32,
    #[serde(serialize_with = "flow_items")]
    pub tempo: Vec<TempoChange>,
    #[serde(default = "default_meter", serialize_with = "flow_items")]
    pub meter: Vec<MeterChange>,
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
    #[serde(default)]
    pub clips: BTreeMap<String, Clip>,
    pub tracks: Vec<Track>,
    /// バス (トラックの音をまとめてチェーンを掛け、マスターへ)。無ければ書かない
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buses: Vec<Bus>,
    /// シンセの差し込み口に差すオシレータ (トラックごとに 1 つまで)。無ければ書かない (今のシンセのまま)
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "flow_items"
    )]
    pub oscs: Vec<Osc>,
    #[serde(default)]
    pub master: Master,
}

/// トラック `track` のシンセの差し込み口 (`osc`・`osc2`・`sub`) に差すオシレータのノード (組み込みの `wavetable` か、
/// 第三者の `作者/名前`)。書かない差し込み口はシンセの組み込みのオシレータのまま。差すとシンセの内側は 4 倍のレート (O14)
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Osc {
    pub track: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub osc: Option<PluginNode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub osc2: Option<PluginNode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<PluginNode>,
}

impl Osc {
    /// 差したノードを差し込み口の順に (差し込み口の名前, ノード)
    pub fn slots(&self) -> impl Iterator<Item = (&'static str, &PluginNode)> {
        [("osc", &self.osc), ("osc2", &self.osc2), ("sub", &self.sub)]
            .into_iter()
            .filter_map(|(k, n)| Some((k, n.as_ref()?)))
    }

    /// 差し込み口の欄 (`osc`・`osc2`・`sub` 以外は None)
    pub fn slot_mut(&mut self, name: &str) -> Option<&mut Option<PluginNode>> {
        match name {
            "osc" => Some(&mut self.osc),
            "osc2" => Some(&mut self.osc2),
            "sub" => Some(&mut self.sub),
            _ => None,
        }
    }
}

/// バス: 入力を足してエフェクトの列・音量・パンを掛け、マスターへ送る
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bus {
    pub name: String,
    #[serde(default = "one")]
    pub volume: f32,
    #[serde(default, skip_serializing_if = "is_default")]
    pub pan: f32,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "flow_items"
    )]
    pub fx: Vec<FxSpec>,
    /// 出力をこのバスへ送るトラック (fader の後。マスターへは送らない)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
    /// fader の後から量 (`amount` 倍) を分けて送るトラック (マスターへの出力はそのまま)
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "flow_items"
    )]
    pub sends: Vec<Send>,
    /// バスのエフェクトのオートメーション (env clip の配置のみ。param は `fx.*`)。送る量のオートメーションは
    /// 送る側のトラックの clips に `param: send.<バス>` で書く
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "flow_items"
    )]
    pub clips: Vec<Placement>,
}

/// バスへの送り
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Send {
    pub track: String,
    pub amount: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub name: String,
    #[serde(serialize_with = "flow_drum")]
    pub inst: Instrument,
    #[serde(default = "one")]
    pub volume: f32,
    /// -1 (左) .. 0 (中央) .. 1 (右)
    #[serde(default, skip_serializing_if = "is_default")]
    pub pan: f32,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "flow_items"
    )]
    pub fx: Vec<FxSpec>,
    #[serde(default, serialize_with = "flow_items")]
    pub clips: Vec<Placement>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Master {
    pub volume: f32,
    /// リミッタの上限 (dBFS)
    pub ceiling: f32,
    /// true でリミッタを先読み 5 ms・トゥルーピーク (4 倍) のものにする (出力は 5.6 ms 遅れる)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lookahead: bool,
    #[serde(skip_serializing_if = "Vec::is_empty", serialize_with = "flow_items")]
    pub fx: Vec<FxSpec>,
    /// env clip の配置のみ (param: volume / fx.* )
    #[serde(skip_serializing_if = "Vec::is_empty", serialize_with = "flow_items")]
    pub clips: Vec<Placement>,
}

impl Default for Master {
    fn default() -> Self {
        Master {
            volume: 1.0,
            ceiling: -1.0,
            lookahead: false,
            fx: vec![],
            clips: vec![],
        }
    }
}

/// マスターの ID (`MASTER` の mixer・マスターの env の track・renderer)
const MASTER: &str = "master";
const MASTER_CLIPS: &str = "master/clips";
const OUT: &str = "out";

impl Draft {
    /// トラックを除いた後に、残っていないトラックへの経路を外し、入力の無くなったバスを除き、残っていないトラックを
    /// 検出元にするバスのエフェクトを外す。無い clip を指すバスのオートメーションと、無くなったバスへの送る量の
    /// オートメーションも外す (検査・計測でトラックや clips を絞って描くとき)
    pub fn prune_buses(&mut self) {
        let has = |ts: &[Track], t: &str| ts.iter().any(|x| x.name == t);
        for b in &mut self.buses {
            b.from.retain(|t| has(&self.tracks, t));
            b.sends.retain(|x| has(&self.tracks, &x.track));
        }
        self.buses
            .retain(|b| !b.from.is_empty() || !b.sends.is_empty());
        self.oscs.retain(|o| has(&self.tracks, &o.track));
        let names: Vec<String> = self.buses.iter().map(|b| b.name.clone()).collect();
        for t in &mut self.tracks {
            t.clips.retain(|c| {
                c.param
                    .as_deref()
                    .and_then(|p| p.strip_prefix("send."))
                    .is_none_or(|b| names.iter().any(|n| n == b))
            });
        }
        for b in &mut self.buses {
            b.clips.retain(|c| self.clips.contains_key(&c.clip));
            b.fx.retain(|f| {
                f.source().is_none_or(|x| {
                    x.is_empty() || has(&self.tracks, x) || names.iter().any(|n| n == x)
                })
            });
            // 外したエフェクトのオートメーションも (返りのダッキングの深さなど)
            let kinds: Vec<&str> = b.fx.iter().map(|f| f.name()).collect();
            b.clips.retain(|c| {
                let sel = c.param.as_deref().and_then(|p| p.strip_prefix("fx."));
                sel.and_then(|p| p.split_once('.'))
                    .is_none_or(|(k, _)| k.parse::<usize>().is_ok() || kinds.contains(&k))
            });
        }
    }

    /// YAML (配線にする前の形) を読み、構造の検証まで行う
    pub fn from_yaml(s: &str) -> Result<Draft, String> {
        crate::score::check_lost_accidentals(s)?;
        let d: Draft = serde_saphyr::from_str(s).map_err(|e| e.to_string())?;
        d.validate()?;
        Ok(d)
    }

    pub fn to_yaml(&self) -> Result<String, String> {
        serde_saphyr::to_string(self).map_err(|e| e.to_string())
    }

    /// 配線にする前の形の譜面か (`tracks:`・`master:` の行がある)
    pub fn is_old(text: &str) -> bool {
        text.lines()
            .any(|l| l.starts_with("tracks:") || l.starts_with("master:"))
    }

    /// 配線にする前の形の譜面の文を配線の形 (`nodes:`) に書き換える (docs/node_graph.md 8.3)。下ろしは作曲と同じ [`Draft::lower`]。
    /// `tracks:` より前 (先頭の項目・clips) は元の文のまま残し、`tracks:`・`master:` の中の行頭のコメントは、
    /// その後のトラック (マスター) のグループの最初のノードの前に移す (行末のコメントは消える)。
    /// 書き換えた文を読み直して、下ろした譜面と同じになることを確かめる
    pub fn convert(text: &str) -> Result<String, String> {
        if !Self::is_old(text) {
            return Err("既に配線の形 (nodes:) の譜面です".into());
        }
        let score = Self::from_yaml(text)?.lower()?;
        let lines: Vec<&str> = text.lines().collect();
        let cut = lines
            .iter()
            .position(|l| l.starts_with("tracks:") || l.starts_with("master:"))
            .unwrap();
        // グループ (トラック名・master) → その前に置くコメント
        let mut notes: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        let (mut pending, mut last) = (vec![], String::new());
        for l in &lines[cut..] {
            let t = l.trim_start();
            if t.starts_with('#') {
                pending.push(t);
                continue;
            }
            let key = if l.starts_with("master:") {
                Some(MASTER.to_string())
            } else {
                t.strip_prefix("- ")
                    .map(|x| x.trim_start_matches('{').trim_start())
                    .and_then(|x| x.strip_prefix("name:"))
                    .map(|x| {
                        let x = x.trim_start();
                        let end = x.find([',', '}', ' ', '#']).unwrap_or(x.len());
                        x[..end].trim_matches(['"', '\'']).to_string()
                    })
            };
            if let Some(k) = key {
                notes.entry(k.clone()).or_default().append(&mut pending);
                last = k;
            }
        }
        // 最後のトラック (マスター) の後ろのコメントは、そのグループへ
        notes.entry(last).or_default().append(&mut pending);
        let full = score.to_yaml()?;
        let at = full.find("\nnodes:\n").ok_or("nodes が書けません")? + 1;
        let mut out: String = lines[..cut].iter().map(|l| format!("{l}\n")).collect();
        for l in full[at..].lines() {
            let id = l
                .strip_prefix("- id: ")
                .or_else(|| l.strip_prefix("- {id: "))
                .map(|x| x.split([',', ' ']).next().unwrap_or(x));
            if let Some(c) = id.and_then(|id| notes.remove(id)) {
                for c in c {
                    out += &format!("{c}\n");
                }
            }
            out += &format!("{l}\n");
        }
        // 置き場の無かったコメントは末尾へ
        for c in notes.into_values().flatten() {
            out += &format!("{c}\n");
        }
        if Score::from_yaml(&out)? != score {
            return Err("書き換えた譜面が下ろした譜面と違います (変換の不具合)".into());
        }
        Ok(out)
    }

    /// 参照切れ・範囲外などの検証 (先頭の項目は [`Score`] と同じ)
    pub fn validate(&self) -> Result<(), String> {
        let h = self.head();
        h.validate()?;
        let mut names = std::collections::HashSet::new();
        for (ti, t) in self.tracks.iter().enumerate() {
            if !names.insert(t.name.as_str()) {
                return Err(format!(
                    "tracks[{ti}]: トラック名 '{}' が重複しています",
                    t.name
                ));
            }
            h.check_placements(
                &t.clips,
                &format!("tracks[{ti}] ({})", t.name),
                false,
                "param",
            )?;
        }
        h.check_placements(&self.master.clips, "master", true, "param")?;
        for (oi, o) in self.oscs.iter().enumerate() {
            let at = format!("oscs[{oi}] ({})", o.track);
            match self.tracks.iter().find(|t| t.name == o.track) {
                None => return Err(format!("{at}: トラック '{}' がありません", o.track)),
                Some(Track {
                    inst: Instrument::Synth(_),
                    ..
                }) => {}
                Some(_) => {
                    return Err(format!(
                        "{at}: オシレータを差せるのはシンセ (type: synth) のトラックだけです"
                    ));
                }
            }
            if self.oscs[..oi].iter().any(|x| x.track == o.track) {
                return Err(format!(
                    "{at}: トラック '{}' のオシレータが 2 か所に書いてあります (1 つにまとめてください)",
                    o.track
                ));
            }
        }
        let mut routed = HashMap::new();
        for (bi, b) in self.buses.iter().enumerate() {
            let at = format!("buses[{bi}] ({})", b.name);
            h.check_placements(&b.clips, &at, true, "param")?;
            if let Some(p) = b
                .clips
                .iter()
                .filter_map(|p| p.param.as_deref())
                .find(|p| !p.starts_with("fx."))
            {
                return Err(format!(
                    "{at}.clips: param '{p}' は使えません (バスのオートメーションはエフェクトの数値 fx.… だけです)"
                ));
            }
            if !names.insert(b.name.as_str()) {
                return Err(format!(
                    "{at}: バスの名前 '{}' がトラックか別のバスと重なっています",
                    b.name
                ));
            }
            let has = |t: &str| self.tracks.iter().any(|x| x.name == t);
            for t in &b.from {
                if !has(t) {
                    return Err(format!("{at}.from: トラック '{t}' がありません"));
                }
                if let Some(o) = routed.insert(t.as_str(), b.name.as_str()) {
                    return Err(format!(
                        "{at}.from: トラック '{t}' は既にバス '{o}' へ送っています (出力の行き先は 1 つ)"
                    ));
                }
            }
            for (k, x) in b.sends.iter().enumerate() {
                if !has(&x.track) {
                    return Err(format!(
                        "{at}.sends[{k}]: トラック '{}' がありません",
                        x.track
                    ));
                }
                if b.from.contains(&x.track) {
                    return Err(format!(
                        "{at}.sends[{k}]: トラック '{}' は from でこのバスへ全部送っています",
                        x.track
                    ));
                }
            }
        }
        Ok(())
    }

    /// 先頭の項目だけの配線の譜面 (`nodes` は空)
    fn head(&self) -> Score {
        Score {
            title: self.title.clone(),
            genre: self.genre,
            seed: self.seed,
            mood: self.mood,
            bars: self.bars,
            tempo: self.tempo.clone(),
            meter: self.meter.clone(),
            key: self.key.clone(),
            chords: self.chords.clone(),
            sections: self.sections.clone(),
            clips: self.clips.clone(),
            nodes: vec![],
        }
    }

    /// 配線の譜面に下ろす (docs/node_graph.md 4.13・8.1)。トラックの順に音源のノードを並べる (乱数の種が今と同じ。N3)。
    /// マスターの後ろには必ず `bandlimit` → `limiter` → `renderer` を置き、全ノードに `group:` を付ける (D14)
    #[cfg_attr(target_arch = "wasm32", optimize(size))]
    pub fn lower(&self) -> Result<Score, String> {
        self.validate()?;
        let mut nodes = vec![];
        // サイドチェインの検出元 (トラック・バスの fx 通過後・volume 前) のノード
        let last = |name: &str| -> Option<String> {
            if let Some(t) = self.tracks.iter().find(|t| t.name == name) {
                return Some(match t.fx.len() {
                    0 if has_input(t) => format!("{}/input", t.name),
                    0 => format!("{}/inst", t.name),
                    k => format!("{}/fx{}", t.name, k - 1),
                });
            }
            let b = self.buses.iter().find(|b| b.name == name)?;
            Some(match b.fx.len() {
                0 => b.name.clone(),
                k => format!("{}/fx{}", b.name, k - 1),
            })
        };
        // トラックの送り: (トラック, バス, 量) を送りの番号の順に
        let sends: Vec<(&str, &str, f32)> = self
            .buses
            .iter()
            .flat_map(|b| {
                b.sends
                    .iter()
                    .map(|x| (x.track.as_str(), b.name.as_str(), x.amount))
            })
            .collect();
        let send_id = |t: &str, i: usize| {
            let k = sends[..i].iter().filter(|x| x.0 == t).count();
            format!("{t}/send{k}")
        };
        for (ti, t) in self.tracks.iter().enumerate() {
            let path = format!("tracks[{ti}] ({})", t.name);
            let name = t.name.as_str();
            if !crate::score::id_ok(name) {
                return Err(format!(
                    "{path}: トラック名 '{name}' はノードの ID に使えない文字を含みます (使えるのは a-z・0-9・_・-・/)"
                ));
            }
            if name == MASTER || name == OUT || name.starts_with("master/") {
                return Err(format!(
                    "{path}: トラック名 '{name}' はマスターのノードの ID (master・master/…・out) と重なるので使えません。\
                     別の名前にしてください"
                ));
            }
            let id = |s: &str| format!("{name}/{s}");
            let my_sends: Vec<(&str, String)> = sends
                .iter()
                .enumerate()
                .filter(|x| x.1.0 == name)
                .map(|(i, x)| (x.1, send_id(name, i)))
                .collect();
            let osc = self.oscs.iter().find(|o| o.track == name);
            let (clips, routes) =
                route_lanes(&t.clips, &t.fx, Some(&t.inst), osc, name, &path, &my_sends)?;
            let mut push = |nid: String, kind: NodeKind, ins: Vec<(String, PortRef)>| {
                let auto = auto_of(&routes, &nid, name);
                nodes.push(Node {
                    group: name.into(),
                    id: nid,
                    kind,
                    ins,
                    auto,
                });
            };
            push(name.into(), NodeKind::Track { clips }, vec![]);
            let slots: Vec<_> = osc.into_iter().flat_map(Osc::slots).collect();
            let mut ins = vec![("notes".into(), PortRef::to(name))];
            ins.extend(slots.iter().map(|&(k, _)| (k.into(), PortRef::to(id(k)))));
            push(id("inst"), NodeKind::Inst(t.inst.clone()), ins);
            for (k, n) in slots {
                push(id(k), NodeKind::Plugin(n.clone()), vec![]);
            }
            let mut prev = id("inst");
            if has_input(t) {
                push(
                    id("input"),
                    NodeKind::Gain {
                        gain: 1.0,
                        snap: true,
                    },
                    vec![("audio".into(), PortRef::to(&prev))],
                );
                prev = id("input");
            }
            for (i, spec) in t.fx.iter().enumerate() {
                let (spec, extra) = self.wire_source(spec, Some(name), &path, i, &last)?;
                let mut ins = vec![("audio".into(), PortRef::to(&prev))];
                ins.extend(extra);
                prev = id(&format!("fx{i}"));
                push(prev.clone(), NodeKind::Fx(spec), ins);
            }
            push(
                id("fader"),
                NodeKind::Fader {
                    volume: t.volume,
                    pan: t.pan,
                },
                vec![("audio".into(), PortRef::to(&prev))],
            );
            for (i, x) in sends.iter().enumerate().filter(|x| x.1.0 == name) {
                push(
                    send_id(name, i),
                    NodeKind::Gain {
                        gain: x.2,
                        snap: false,
                    },
                    vec![("audio".into(), PortRef::to(id("fader")))],
                );
            }
        }

        // バス
        for (bi, b) in self.buses.iter().enumerate() {
            let path = format!("buses[{bi}] ({})", b.name);
            let g = b.name.as_str();
            if !crate::score::id_ok(g) || g == MASTER || g == OUT || g.starts_with("master/") {
                return Err(format!(
                    "{path}: バスの名前 '{g}' は使えません (使えるのは a-z・0-9・_・-・/ で、master・master/…・out は不可)"
                ));
            }
            let lanes = format!("{g}/clips");
            let (clips, routes) = route_lanes(&b.clips, &b.fx, None, None, g, &path, &[])?;
            let mut push = |nid: String, kind: NodeKind, ins: Vec<(String, PortRef)>| {
                let auto = auto_of(&routes, &nid, &lanes);
                nodes.push(Node {
                    group: g.into(),
                    id: nid,
                    kind,
                    ins,
                    auto,
                });
            };
            if !clips.is_empty() {
                push(lanes.clone(), NodeKind::Track { clips }, vec![]);
            }
            let mut ins: Vec<PortRef> = b
                .from
                .iter()
                .map(|t| PortRef::to(format!("{t}/fader")))
                .collect();
            ins.extend(
                sends
                    .iter()
                    .enumerate()
                    .filter(|x| x.1.1 == g)
                    .map(|(i, x)| PortRef::to(send_id(x.0, i))),
            );
            push(
                g.into(),
                NodeKind::Mixer { weights: vec![] },
                ins.into_iter()
                    .enumerate()
                    .map(|(k, r)| (format!("in[{k}]"), r))
                    .collect(),
            );
            let mut prev = g.to_string();
            for (i, spec) in b.fx.iter().enumerate() {
                let (spec, extra) = self.wire_source(spec, Some(g), &path, i, &last)?;
                let mut ins = vec![("audio".into(), PortRef::to(&prev))];
                ins.extend(extra);
                prev = format!("{g}/fx{i}");
                push(prev.clone(), NodeKind::Fx(spec), ins);
            }
            push(
                format!("{g}/fader"),
                NodeKind::Fader {
                    volume: b.volume,
                    pan: b.pan,
                },
                vec![("audio".into(), PortRef::to(&prev))],
            );
        }

        // マスター
        let m = &self.master;
        let g = MASTER;
        let (clips, routes) = route_lanes(&m.clips, &m.fx, None, None, MASTER, "master", &[])?;
        let mut push = |nid: &str, kind: NodeKind, ins: Vec<(String, PortRef)>| {
            let auto = auto_of(&routes, nid, MASTER_CLIPS);
            nodes.push(Node {
                id: nid.into(),
                group: g.into(),
                kind,
                ins,
                auto,
            });
        };
        push(
            MASTER,
            NodeKind::Mixer { weights: vec![] },
            self.tracks
                .iter()
                .filter(|t| !self.buses.iter().any(|b| b.from.contains(&t.name)))
                .map(|t| &t.name)
                .chain(self.buses.iter().map(|b| &b.name))
                .enumerate()
                .map(|(k, n)| (format!("in[{k}]"), PortRef::to(format!("{n}/fader"))))
                .collect(),
        );
        if !m.clips.is_empty() {
            push(MASTER_CLIPS, NodeKind::Track { clips }, vec![]);
        }
        let mut prev = MASTER.to_string();
        for (i, spec) in m.fx.iter().enumerate() {
            let (spec, extra) = self.wire_source(spec, None, "master", i, &last)?;
            let mut ins = vec![("audio".into(), PortRef::to(&prev))];
            ins.extend(extra);
            prev = format!("master/fx{i}");
            push(&prev.clone(), NodeKind::Fx(spec), ins);
        }
        push(
            "master/gain",
            NodeKind::Gain {
                gain: m.volume,
                snap: false,
            },
            vec![("audio".into(), PortRef::to(&prev))],
        );
        push(
            "master/band",
            NodeKind::Bandlimit,
            vec![("audio".into(), PortRef::to("master/gain"))],
        );
        push(
            "master/limit",
            NodeKind::Limiter {
                ceiling: m.ceiling,
                lookahead: m.lookahead,
            },
            vec![("audio".into(), PortRef::to("master/band"))],
        );
        push(
            OUT,
            NodeKind::Renderer,
            vec![("audio".into(), PortRef::to("master/limit"))],
        );
        self.check_ids(&nodes)?;
        let mut s = self.head();
        s.nodes = nodes;
        Ok(s)
    }

    /// 下ろした ID の重なり (トラック名が `master`・`out`、`<別のトラック>/inst` の形など)。どの名前がなぜ使えないかを書く
    fn check_ids(&self, nodes: &[Node]) -> Result<(), String> {
        // ID はトラック名から作るので、重なるのはトラック同士 (`a` と `a/inst` など。マスターの名前は上で弾く)
        let owner = |n: &Node| match self.tracks.iter().position(|t| t.name == n.group) {
            Some(ti) => format!("tracks[{ti}] ({})", n.group),
            None => {
                let bi = self.buses.iter().position(|b| b.name == n.group);
                format!("buses[{}] ({})", bi.unwrap_or(0), n.group)
            }
        };
        let mut seen: HashMap<&str, &Node> = HashMap::new();
        for n in nodes {
            if let Some(a) = seen.insert(&n.id, n) {
                return Err(format!(
                    "{}: トラック名から作るノードの ID '{}' が {} のノードの ID と重なるので、このトラック名は使えません。\
                     トラック名 x からは x・x/inst・x/osc・x/osc2・x/sub・x/input・x/fx0〜・x/fader・x/send0〜、バス x からは x・x/fx0〜・x/fader の ID を作るので、\
                     重ならない名前にしてください",
                    owner(n),
                    n.id,
                    owner(a)
                ));
            }
        }
        Ok(())
    }

    /// エフェクトの `source` (トラック名かバスの名前) を入力ポートの配線にする: comp は相手の fx 通過後の音を `sidechain` へ、
    /// duck・notepan は相手の track の `notes` を `triggers` へ (notepan の省略は自分のトラック。バスにはノートが無いのでエラー)。
    /// `source` は空にする。`me` は自分のトラック・バスの名前 (マスターは None)
    #[cfg_attr(target_arch = "wasm32", optimize(size))]
    fn wire_source(
        &self,
        spec: &FxSpec,
        me: Option<&str>,
        path: &str,
        i: usize,
        last: &dyn Fn(&str) -> Option<String>,
    ) -> Result<(FxSpec, Vec<(String, PortRef)>), String> {
        let src = match spec.source() {
            None => return Ok((spec.clone(), vec![])),
            Some("") => match spec {
                FxSpec::Notepan(_) => Some(me.ok_or_else(|| {
                    format!(
                        "{path}.fx[{i}]: マスターの {} には source が必要です",
                        spec.name()
                    )
                })?),
                _ => None,
            },
            Some(name) => Some(name),
        };
        let mut ins = vec![];
        if let Some(s) = src {
            let Some(at) = last(s) else {
                return Err(format!(
                    "{path}.fx[{i}]: {} の source トラック '{s}' がありません",
                    spec.name()
                ));
            };
            if matches!(spec, FxSpec::Comp(_)) {
                if Some(s) == me {
                    return Err(format!(
                        "{path}.fx[{i}]: {} の source に自分自身は指定できません (省略すると自分の入力で検出します)",
                        spec.name()
                    ));
                }
                ins.push(("sidechain".into(), PortRef::to(at)));
            } else if self.tracks.iter().any(|t| t.name == s) {
                ins.push(("triggers".into(), PortRef::to(s)));
            } else {
                return Err(format!(
                    "{path}.fx[{i}]: {} の source にバス '{s}' は指定できません (ノートが無いので、トラックを指定してください)",
                    spec.name()
                ));
            }
        }
        Ok((spec.without_source(), ins))
    }

    /// 配線の譜面から作曲のまとまりに戻す ([`Draft::lower`] の逆。統計・指紋・繋ぎの情報を、読んだ譜面からも取るため)。
    /// 下ろしの ID の慣習 (6.8) に沿わない譜面はエラー。オートメーションの `param` は `fx.<番号>.<名前>` の形に揃う
    #[cfg_attr(target_arch = "wasm32", optimize(size))]
    pub fn lift(s: &Score) -> Result<Draft, String> {
        let by_id: HashMap<&str, &Node> = s.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        let get = |id: &str| by_id.get(id).map(|n| &n.kind);
        let miss =
            |id: &str| format!("ノード '{id}' がありません (下ろしの慣習の形でない譜面です)");
        // env の出力の名前 → param (その出力を受けるパラメータのポートから)
        let param_of =
            |track: &str, out: &str| -> String {
                for n in &s.nodes {
                    for (port, r) in &n.auto {
                        if r.node == track && r.out.as_deref() == Some(out) {
                            let role = n.id.rsplit('/').next().unwrap_or("");
                            if role.strip_prefix("send").is_some_and(|k| {
                                !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit())
                            }) && let Some(bus) = s.nodes.iter().find(|m| {
                                matches!(m.kind, NodeKind::Mixer { .. })
                                    && m.ins.iter().any(|(_, r)| r.node == n.id)
                            }) {
                                return format!("send.{}", bus.group);
                            }
                            return match role {
                                "inst" | "fader" => port.clone(),
                                "osc" | "osc2" | "sub" if matches!(n.kind, NodeKind::Plugin(_)) => {
                                    format!("{role}.{port}")
                                }
                                "input" => "input".into(),
                                "gain" => "volume".into(),
                                _ => format!("fx.{}.{port}", role.trim_start_matches("fx")),
                            };
                        }
                    }
                }
                // つながっていない出力 (エフェクトの数値でないパラメータ) は名前から
                match out.strip_prefix("fx").and_then(|x| x.split_once('_')) {
                    Some((i, n)) if i.bytes().all(|b| b.is_ascii_digit()) => format!("fx.{i}.{n}"),
                    _ => out.into(),
                }
            };
        let clips_of = |id: &str| -> Vec<Placement> {
            match get(id) {
                Some(NodeKind::Track { clips }) => clips
                    .iter()
                    .map(|p| Placement {
                        param: p.param.as_deref().map(|o| param_of(id, o)),
                        ..p.clone()
                    })
                    .collect(),
                _ => vec![],
            }
        };
        let fx_of = |g: &str| -> Vec<FxSpec> {
            (0..)
                .map_while(|i| {
                    let n = by_id.get(format!("{g}/fx{i}").as_str())?;
                    let NodeKind::Fx(spec) = &n.kind else {
                        return None;
                    };
                    let src = n
                        .ins
                        .iter()
                        .find(|(p, _)| p == "sidechain" || p == "triggers")
                        .map(|(_, r)| {
                            let g = by_id.get(r.node.as_str()).map_or("", |x| x.group.as_str());
                            // notepan の省略 (自分のトラック) は空に戻す
                            match spec {
                                FxSpec::Notepan(_) if g == n.group => "",
                                _ => g,
                            }
                        });
                    Some(spec.with_source(src.unwrap_or("")))
                })
                .collect()
        };
        // バス: id がグループと同じ mixer (マスターを除く)
        let mut buses = vec![];
        for n in &s.nodes {
            let NodeKind::Mixer { .. } = n.kind else {
                continue;
            };
            if n.id != n.group || n.group == MASTER {
                continue;
            }
            let g = n.group.as_str();
            let Some(&NodeKind::Fader { volume, pan }) = get(&format!("{g}/fader")) else {
                return Err(miss(&format!("{g}/fader")));
            };
            let (mut from, mut sends) = (vec![], vec![]);
            for (_, r) in &n.ins {
                match (r.node.strip_suffix("/fader"), get(&r.node)) {
                    (Some(t), _) => from.push(t.to_string()),
                    (None, Some(&NodeKind::Gain { gain, .. })) => sends.push(Send {
                        track: by_id[r.node.as_str()].group.clone(),
                        amount: gain,
                    }),
                    _ => {
                        return Err(format!(
                            "バス '{g}' の入力 '{}' が下ろしの慣習の形ではありません",
                            r.node
                        ));
                    }
                }
            }
            buses.push(Bus {
                name: g.into(),
                volume,
                pan,
                fx: fx_of(g),
                from,
                sends,
                clips: clips_of(&format!("{g}/clips")),
            });
        }
        let (mut tracks, mut oscs) = (vec![], vec![]);
        for n in &s.nodes {
            if !matches!(n.kind, NodeKind::Track { .. }) || n.id != n.group || n.group == MASTER {
                continue;
            }
            let g = n.group.as_str();
            let Some(NodeKind::Inst(inst)) = get(&format!("{g}/inst")) else {
                return Err(miss(&format!("{g}/inst")));
            };
            let Some(&NodeKind::Fader { volume, pan }) = get(&format!("{g}/fader")) else {
                return Err(miss(&format!("{g}/fader")));
            };
            let mut osc = Osc {
                track: g.into(),
                ..Osc::default()
            };
            for (port, r) in &by_id[format!("{g}/inst").as_str()].ins {
                let Some(slot) = osc.slot_mut(port) else {
                    continue;
                };
                match get(&r.node) {
                    Some(NodeKind::Plugin(p))
                        if r.node == format!("{g}/{port}") && r.out.is_none() =>
                    {
                        *slot = Some(p.clone())
                    }
                    _ => {
                        return Err(format!(
                            "'{g}/inst' の差し込み口 {port} の '{}' が下ろしの慣習の形 ('{g}/{port}' の登録簿のノード) ではありません",
                            r.node
                        ));
                    }
                }
            }
            if osc.slots().next().is_some() {
                oscs.push(osc);
            }
            tracks.push(Track {
                name: g.into(),
                inst: inst.clone(),
                volume,
                pan,
                fx: fx_of(g),
                clips: clips_of(g),
            });
        }
        let Some(&NodeKind::Gain { gain: volume, .. }) = get("master/gain") else {
            return Err(miss("master/gain"));
        };
        let Some(&NodeKind::Limiter { ceiling, lookahead }) = get("master/limit") else {
            return Err(miss("master/limit"));
        };
        Ok(Draft {
            title: s.title.clone(),
            genre: s.genre,
            seed: s.seed,
            mood: s.mood,
            bars: s.bars,
            tempo: s.tempo.clone(),
            meter: s.meter.clone(),
            key: s.key.clone(),
            chords: s.chords.clone(),
            sections: s.sections.clone(),
            clips: s.clips.clone(),
            tracks,
            buses,
            oscs,
            master: Master {
                volume,
                ceiling,
                lookahead,
                fx: fx_of(MASTER),
                clips: clips_of(MASTER_CLIPS),
            },
        })
    }
}

fn has_input(t: &Track) -> bool {
    t.clips.iter().any(|p| p.param.as_deref() == Some("input"))
}

/// レーンの行き先: (出力の名前, ノードの ID, ポート = パラメータ名)。ポートの無いもの (エフェクトの数値でないパラメータ) は出力だけ
type Route = (String, Option<(String, String)>);

/// env の配置の `param` を出力の名前 (`out`) に替えた配置と、出力ごとの行き先 (最初に現れた順 = 今の `set` を送る順)。
/// 書き方の違う 2 つの `param` が同じパラメータを動かすのはエラー (合流の禁止。決定 6)
#[cfg_attr(target_arch = "wasm32", optimize(size))]
fn route_lanes(
    clips: &[Placement],
    fx: &[FxSpec],
    inst: Option<&Instrument>,
    osc: Option<&Osc>,
    g: &str,
    path: &str,
    sends: &[(&str, String)],
) -> Result<(Vec<Placement>, Vec<Route>), String> {
    let mut routes: Vec<Route> = vec![];
    // 出力の名前ごとに、最初に書いた param と配置の番号
    let mut first: HashMap<String, (String, usize)> = HashMap::new();
    let mut out = vec![];
    for (pi, p) in clips.iter().enumerate() {
        let Some(param) = &p.param else {
            out.push(p.clone());
            continue;
        };
        let at = format!("{path}.clips[{pi}]");
        let to = |node: &str, port: &str| Some((node.to_string(), port.to_string()));
        // 差し込んだオシレータのパラメータ (`osc.position` など)
        let slot = param.split_once('.').and_then(|(k, n)| {
            let (k, node) = osc?.slots().find(|x| x.0 == k)?;
            Some((k, n, node))
        });
        let (name, to): (String, _) = if let Some((k, n, node)) = slot {
            if num_index(node.kind.params(), n).is_none() {
                return Err(format!(
                    "{at}: param '{param}': {} に数値のパラメータ '{n}' はありません",
                    node.kind.name()
                ));
            }
            // 出力の名前はシンセのパラメータ (`osc2_level` など) と重ならないように `in_` を付ける
            (format!("in_{k}_{n}"), to(k, n))
        } else if let Some(bus) = param.strip_prefix("send.") {
            let Some((_, id)) = sends.iter().find(|x| x.0 == bus) else {
                return Err(format!(
                    "{at}: param '{param}': このトラックはバス '{bus}' へ送っていません (buses の sends に書いてください)"
                ));
            };
            (
                format!("send_{bus}"),
                to(id.rsplit('/').next().unwrap(), "gain"),
            )
        } else {
            let target = parse_target(param, fx, inst).map_err(|e| format!("{at}: {e}"))?;
            match &target {
                Target::Volume if inst.is_some() => ("volume".into(), to("fader", "volume")),
                Target::Volume => ("volume".into(), to("gain", "gain")),
                Target::Pan => ("pan".into(), to("fader", "pan")),
                Target::Input => ("input".into(), to("input", "gain")),
                Target::Inst(_) => (param.replace('.', "_"), to("inst", param)),
                Target::Fx(i, n) => (
                    format!("fx{i}_{n}"),
                    num_index(fx[*i].kind().params(), n).and_then(|_| to(&format!("fx{i}"), n)),
                ),
            }
        };
        match first.get(&name) {
            Some((q, k)) if q != param => {
                return Err(format!(
                    "{at}: param '{param}' は clips[{k}] の '{q}' と同じパラメータを動かします \
                     (1 つのパラメータに 2 本のオートメーションはつなげません。書き方を揃えてください)"
                ));
            }
            Some(_) => {}
            None => {
                first.insert(name.clone(), (param.clone(), pi));
                let to = to.map(|(n, port)| (format!("{g}/{n}"), port));
                routes.push((name.clone(), to));
            }
        }
        out.push(Placement {
            param: Some(name),
            ..p.clone()
        });
    }
    Ok((out, routes))
}

/// ノード `node` に行くレーンの、パラメータのポートの配線 (`track` の出力から。レーンの順)
fn auto_of(routes: &[Route], node: &str, track: &str) -> Vec<(String, PortRef)> {
    routes
        .iter()
        .filter_map(|(out, to)| {
            let (n, port) = to.as_ref()?;
            (n == node).then(|| (port.clone(), PortRef::out(track, out)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(tracks: &str) -> Draft {
        Draft::from_yaml(&format!(
            "title: t\ngenre: pianohouse\nbars: 1\ntempo: [{{ at: 1, bpm: 120 }}]\nkey: [{{ at: 1, root: C, scale: major }}]\n\
             clips: {{ n: {{ notes: \"1\" }}, e: {{ env: 0=1 4=0 }} }}\ntracks:\n{tracks}"
        ))
        .unwrap()
    }

    /// エンジンが使う名前と重なるトラック名・同じパラメータへの 2 本のオートメーションはエラー (自動で名前を変えない)
    #[test]
    fn lowering_errors() {
        for (name, want) in [
            ("master", "'master'"),
            ("out", "'out'"),
            ("a/inst", "ID 'a/inst' が tracks[0] (a)"),
        ] {
            let d = draft(&format!(
                "- {{ name: a, inst: {{ type: synth }}, clips: [{{ clip: n, at: 1 }}] }}\n\
                 - {{ name: \"{name}\", inst: {{ type: synth }}, clips: [{{ clip: n, at: 1 }}] }}\n"
            ));
            let e = d.lower().unwrap_err();
            assert!(e.contains(want) && e.contains("使えません"), "{name}: {e}");
        }
        let d = draft(
            "- { name: a, inst: { type: synth }, fx: [{ type: eq }], clips: [{ clip: n, at: 1 }, \
             { clip: e, at: 1, param: fx.eq.hp }, { clip: e, at: 1, param: fx.0.hp }] }\n",
        );
        let e = d.lower().unwrap_err();
        assert!(e.contains("'fx.0.hp'") && e.contains("'fx.eq.hp'"), "{e}");
    }

    /// 下ろした譜面を作曲のまとまりに戻して下ろし直すと同じ (examples すべて。手で配線した osc_io.yaml は下ろしの形でないので除く)
    #[test]
    fn lift_roundtrip() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.extension().is_some_and(|x| x == "yaml") && !path.ends_with("osc_io.yaml") {
                let s = Score::from_yaml(&std::fs::read_to_string(&path).unwrap()).unwrap();
                let d = Draft::lift(&s).unwrap_or_else(|e| panic!("{path:?}: {e}"));
                assert_eq!(d.lower().unwrap(), s, "{path:?}");
            }
        }
    }

    /// オシレータの差し込み (`oscs`): `<トラック>/osc`・`/sub` のノードと `inst` の `in:`、位置のオートメーションは差したノードへ、
    /// 戻して下ろし直すと同じ (YAML も)。書かなければ下ろした譜面に何も足さない。誤りの文言
    #[test]
    fn oscs_lower_and_lift() {
        let head = "title: t\ngenre: pianohouse\nbars: 1\ntempo: [{ at: 1, bpm: 120 }]\nkey: [{ at: 1, root: C, scale: major }]\n\
                    clips: { n: { notes: \"1\" }, e: { env: 0=1 4=0 } }\n";
        let tracks = "tracks:\n\
             - { name: a, inst: { type: synth, mods: [{ src: lfo1, dst: osc1, depth: 0.5 }] }, \
             clips: [{ clip: n, at: 1 }, { clip: e, at: 1, param: osc.position }, { clip: e, at: 1, param: filter.cutoff }] }\n\
             - { name: b, inst: { type: synth }, clips: [{ clip: n, at: 1 }] }\n\
             - { name: k, inst: { type: drum, kind: kick } }\n";
        let osc = "- { track: a, osc: { type: wavetable, table: growl }, sub: { type: wavetable, table: vowel, position: 0.25 } }";
        let lower = |tracks: &str, oscs: &str| {
            Draft::from_yaml(&format!("{head}{tracks}oscs:\n{oscs}\n")).and_then(|d| d.lower())
        };
        let d = Draft::from_yaml(&format!("{head}{tracks}oscs:\n{osc}\n")).unwrap();
        let s = d.lower().unwrap();
        let node = |id: &str| {
            s.nodes
                .iter()
                .find(|n| n.id == id)
                .unwrap_or_else(|| panic!("{id}"))
        };
        let ins: Vec<_> = node("a/inst")
            .ins
            .iter()
            .map(|(p, r)| format!("{p}={}", r.node))
            .collect();
        assert_eq!(ins, ["notes=a", "osc=a/osc", "sub=a/sub"]);
        let ids: Vec<_> = s.nodes.iter().map(|n| n.id.as_str()).take(5).collect();
        assert_eq!(ids, ["a", "a/inst", "a/osc", "a/sub", "a/fader"]);
        assert!(matches!(&node("a/osc").kind, NodeKind::Plugin(p) if p.kind.name() == "wavetable"));
        assert_eq!(
            node("a/osc").auto,
            [("position".into(), PortRef::out("a", "in_osc_position"))]
        );
        assert_eq!(node("a/inst").auto[0].0, "filter.cutoff");
        assert!(node("a/sub").auto.is_empty() && node("a/sub").group == "a");
        assert_eq!(node("b/inst").ins.len(), 1);
        // 戻して下ろし直すと同じ、YAML を読み直しても同じ
        let back = Draft::lift(&s).unwrap();
        assert_eq!(back, d);
        assert_eq!(back.lower().unwrap(), s);
        assert_eq!(Draft::from_yaml(&d.to_yaml().unwrap()).unwrap(), d);
        assert_eq!(Score::from_yaml(&s.to_yaml().unwrap()).unwrap(), s);
        // 差さない (oscs が空) なら書き出しにも出ず、下ろした譜面は今のまま (差し込みの無いトラックと同じ)
        let plain = tracks.replace("{ clip: e, at: 1, param: osc.position }, ", "");
        let mut d0 = Draft::from_yaml(&format!("{head}{plain}")).unwrap();
        assert!(!d0.to_yaml().unwrap().contains("oscs"));
        let s0 = d0.lower().unwrap();
        d0.oscs = d.oscs.clone();
        let s1 = d0.lower().unwrap();
        assert_eq!(s0.nodes.len() + 2, s1.nodes.len());
        // 誤り
        for (t, o, want) in [
            (
                tracks,
                "- { track: x, osc: { type: wavetable } }",
                "トラック 'x' がありません",
            ),
            (
                tracks,
                "- { track: a, osc: { type: wavetable } }\n- { track: a, sub: { type: wavetable } }",
                "2 か所",
            ),
            (
                tracks,
                "- { track: k, osc: { type: wavetable } }",
                "シンセ (type: synth) のトラックだけ",
            ),
            (
                tracks,
                "- { track: a, osc: { type: wavetable, pos: 1 } }",
                "unknown field `pos`",
            ),
            (
                tracks,
                "- { track: a, osc: { type: eq } }",
                "'eq' は登録簿のノードではありません",
            ),
            (
                &tracks.replace("osc.position", "osc.size"),
                "- { track: a, osc: { type: wavetable } }",
                "wavetable に数値のパラメータ 'size' はありません",
            ),
            (
                tracks,
                "- { track: b, osc: { type: wavetable } }",
                "osc.position",
            ),
        ] {
            let e = lower(t, o).unwrap_err();
            assert!(e.contains(want), "{o}: {e}");
        }
    }

    /// バス (8.1 の `b.bus`): オケヒの層をまとめてチェーンを掛けるバス (`from`) と、共有のリバーブへの送り (`sends`)。
    /// 下ろした配線・グループ・サイドチェインの参照先にバス・戻して下ろし直すと同じ
    #[test]
    fn buses_lower_and_lift() {
        let d = draft(
            "- { name: kick, inst: { type: drum, kind: kick }, clips: [{ clip: n, at: 1 }] }\n\
             - { name: hit1, inst: { type: synth }, clips: [{ clip: n, at: 1 }] }\n\
             - { name: hit2, inst: { type: synth }, clips: [{ clip: n, at: 1 }] }\n\
             - { name: pad, inst: { type: synth }, fx: [{ type: comp, source: orch }], clips: [{ clip: n, at: 1 }, { clip: e, at: 1, param: send.verb }] }\n\
             buses:\n\
             - { name: orch, fx: [{ type: comp, source: kick }, { type: drive }, { type: reverb, size: 0.3 }], from: [hit1, hit2] }\n\
             - { name: verb, volume: 0.8, fx: [{ type: reverb, mix: 1 }], sends: [{ track: pad, amount: 0.3 }, { track: hit2, amount: 0.1 }], clips: [{ clip: e, at: 1, param: fx.0.size }] }\n",
        );
        let s = d.lower().unwrap();
        let node = |id: &str| {
            s.nodes
                .iter()
                .find(|n| n.id == id)
                .unwrap_or_else(|| panic!("{id}"))
        };
        let ins =
            |id: &str| -> Vec<String> { node(id).ins.iter().map(|x| x.1.node.clone()).collect() };
        assert_eq!(
            ins("master"),
            ["kick/fader", "pad/fader", "orch/fader", "verb/fader"]
        );
        assert_eq!(ins("orch"), ["hit1/fader", "hit2/fader"]);
        assert_eq!(ins("verb"), ["pad/send0", "hit2/send0"]);
        // 送る量とバスのエフェクトのオートメーション
        assert_eq!(node("pad/send0").auto[0].0, "gain");
        assert_eq!(node("pad/send0").auto[0].1.node, "pad");
        assert_eq!(node("verb/fx0").auto[0].0, "size");
        assert_eq!(node("verb/fx0").auto[0].1.node, "verb/clips");
        assert_eq!(ins("orch/fx0"), ["orch", "kick/inst"]);
        assert_eq!(ins("pad/fx0"), ["pad/inst", "orch/fx2"]);
        assert_eq!(
            node("hit2/send0").kind,
            NodeKind::Gain {
                gain: 0.1,
                snap: false
            }
        );
        assert_eq!(
            (
                node("orch/fx1").group.as_str(),
                node("hit2/send0").group.as_str()
            ),
            ("orch", "hit2")
        );
        let back = Draft::lift(&s).unwrap();
        assert_eq!(back, d);
        assert_eq!(back.lower().unwrap(), s);
        // 誤り: 知らないトラック・2 つのバスへ・送り先が自分の from・duck の source にバス・トラックと同じ名前
        type Edit = fn(&mut Draft);
        let cases: [(Edit, &str); 7] = [
            (
                |d| {
                    let c = d.tracks[3].clips[1].clone();
                    d.tracks[1].clips.push(c)
                },
                "このトラックはバス 'verb' へ送っていません",
            ),
            (
                |d| d.buses[1].clips[0].param = Some("volume".into()),
                "バスのオートメーションはエフェクトの数値",
            ),
            (
                |d| d.buses[0].from[1] = "hit3".into(),
                "buses[0] (orch).from: トラック 'hit3' がありません",
            ),
            (
                |d| d.buses[1].from.push("hit1".into()),
                "既にバス 'orch' へ送っています",
            ),
            (
                |d| d.buses[1].from.push("pad".into()),
                "from でこのバスへ全部送っています",
            ),
            (
                |d| {
                    d.tracks[3].fx[0] =
                        serde_saphyr::from_str("{ type: duck, source: orch }").unwrap()
                },
                "バス 'orch' は指定できません",
            ),
            (
                |d| d.buses[1].name = "pad".into(),
                "バスの名前 'pad' がトラックか別のバスと重なっています",
            ),
        ];
        for (edit, want) in cases {
            let mut x = d.clone();
            edit(&mut x);
            let e = x.validate().and_then(|_| x.lower()).unwrap_err();
            assert!(e.contains(want), "{want}: {e}");
        }
    }

    /// 古い形はエラーで案内し、convert は頭の文とコメントを残して配線の形にする
    #[test]
    fn convert_old_format() {
        let old = "# 頭\ntitle: t\ngenre: pianohouse\nbars: 1\ntempo: [{ at: 1, bpm: 120 }]\n\
                   key: [{ at: 1, root: C, scale: major }]\nclips: { n: { notes: \"1\" } }\ntracks:\n\
                   # キック\n- { name: a, inst: { type: synth }, clips: [{ clip: n, at: 1 }] }\n\
                   master:\n  # マスター\n  volume: 0.5\n";
        assert_eq!(Score::from_yaml(old).unwrap_err(), crate::score::OLD_FORMAT);
        let new = Draft::convert(old).unwrap();
        assert!(new.starts_with("# 頭\ntitle: t\n"), "{new}");
        let next = |c: &str| {
            new.split(c)
                .nth(1)
                .and_then(|x| x.lines().next())
                .unwrap_or("")
        };
        assert!(next("# キック\n").contains("id: a"), "{new}");
        assert!(next("# マスター\n").contains("id: master"), "{new}");
        assert_eq!(
            Score::from_yaml(&new).unwrap(),
            Draft::from_yaml(old).unwrap().lower().unwrap()
        );
        assert!(Draft::convert(&new).is_err());
    }
}
