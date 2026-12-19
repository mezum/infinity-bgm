//! bundle の展開 (docs/node_graph.md 4.14)。配線の確定の前に、譜面の bundle のノードを中のノードへ置き換える。
//!
//! - 差し込み口が全部空なら (検査用の `IBGM_EXPAND=1` でなければ)、まとめたノード 1 つ (ID は bundle のまま) にする。
//! - そうでなければ中のノード (ID は `<bundle の ID>#<中の ID>`)。差し込み口に指したノードは、その中のノードの代わりに置き、
//!   中の配線のうちそのノードにつながるものを譜面のノードにつなぐ。
//! - 並び: bundle の位置に最初の中のノード、ほかは末尾 (bundle でないノードの番号は譜面のまま)。グループ・種 (位置) は bundle のもの。
//! - パラメータとオートメーションは、同じ名前・同じ型のパラメータを持つ中のノード (とまとめたノード) へ配る。
//! - 外から bundle の出力を指す参照は、中の配線の相手に付け替える。
//! - 中の配線の相手が番号の長さ 1 でないポートで `[番号]` を書いていなければ、番号ごとにつなぐ (`p[j] ← 相手[j]`)。
//!   つなぐ先のポートの長さが整数のパラメータ 1 つ (`voices` など) なら、そのパラメータを相手の長さにする
//!   (差し込んだオシレータが声の数・ユニゾンの数を知るため)。差し込んだ登録簿のノードが宣言していない入力はつながない。
//! - 音源のシンセ (`type: synth`) は、差し込み口 (`osc`・`osc2`・`sub`) に指したとき (と `IBGM_EXPAND=1`) だけ bundle
//!   `synth/bundle` に置き換える (差し込むと内側は 4 倍のレート。docs/osc_plugin.md O14)。それ以外は今の音源のまま。
//! - 譜面の `in:` でも、登録簿のノードの番号の長さが 1 でない入力を `[番号]` なしで書けば番号ごとにつなぐ ([`spread`]。bundle の外のオシレータ)。

use crate::score::{BundleNode, Instrument, Node, NodeKind, PluginNode, PortRef};
use ibgm_sdk::{Count, Param, ParamDesc, ParamMap, Value};
use std::collections::HashMap;

/// 展開した譜面のノード
pub(crate) struct Expanded {
    pub nodes: Vec<Node>,
    /// ノードごとの、元の譜面の番号 (エラーの場所と種)
    pub origin: Vec<usize>,
    /// 差し込み (形の検査は、ノードを作った後に下ろしが行う)
    pub inserts: Vec<Insert>,
}

/// 差し込み口に指したノード
pub(crate) struct Insert {
    /// bundle の譜面の番号
    pub bundle: usize,
    pub slot: &'static str,
    /// 指したノードの番号 (譜面の番号と同じ)
    pub node: usize,
    /// bundle がつなぐ入力ポートと、bundle が読む出力 (名前, 番号)
    pub ins: Vec<String>,
    pub outs: Vec<(String, u32)>,
}

/// 必ず展開するか (検査用。環境変数 `IBGM_EXPAND=1`。テストはスレッドごとに [`FORCE`] でも)
pub(crate) fn always_expand() -> bool {
    #[cfg(test)]
    if FORCE.with(|f| f.get()) {
        return true;
    }
    std::env::var("IBGM_EXPAND").is_ok_and(|v| v == "1")
}

#[cfg(test)]
thread_local! {
    /// テスト用: このスレッドの描画は必ず展開する
    pub(crate) static FORCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// 種類のパラメータの既定値に、bundle のパラメータのうち同じ名前・同じ型のものを入れる
fn share(desc: &[ParamDesc], from: &ParamMap) -> ParamMap {
    let mut p = ParamMap::defaults(desc);
    for (name, v) in &from.0 {
        if let Some(x) = p.0.iter_mut().find(|x| x.0 == *name)
            && std::mem::discriminant(&x.1) == std::mem::discriminant(v)
        {
            x.1 = v.clone();
        }
    }
    p
}

/// シンセを分けた bundle の名前
pub(crate) const SYNTH_BUNDLE: &str = "synth/bundle";

/// 音源のシンセを bundle `synth/bundle` に置き換える (差し込み口に指したときか force。差し込んだら 4 倍のレート)
fn synth_bundle(n: &Node, force: bool) -> Result<Option<Node>, String> {
    let NodeKind::Inst(Instrument::Synth(p)) = &n.kind else {
        return Ok(None);
    };
    let Some(desc) = crate::fx::registry().bundle(SYNTH_BUNDLE) else {
        return Ok(None);
    };
    let filled = n
        .ins
        .iter()
        .any(|(k, _)| desc.slots.iter().any(|s| s.port == k));
    if !filled && !force {
        return Ok(None);
    }
    let mut params = crate::synth::synth_map(p)?;
    if filled && let Some(x) = params.0.iter_mut().find(|x| x.0 == "oversample") {
        x.1 = Value::Bool(true);
    }
    Ok(Some(Node {
        kind: NodeKind::Bundle(BundleNode { desc, params }),
        ..n.clone()
    }))
}

/// 譜面のノードの bundle を展開する (`force` ならまとめたノードを使わない)
#[cfg_attr(target_arch = "wasm32", optimize(size))]
pub(crate) fn expand(src: &[Node], force: bool) -> Result<Expanded, String> {
    let reg = crate::fx::registry();
    let mut errs = vec![];
    let conv: Vec<Node> = src
        .iter()
        .enumerate()
        .map(|(i, n)| {
            synth_bundle(n, force)
                .map(|x| x.unwrap_or_else(|| n.clone()))
                .map_err(|e| format!("nodes[{i}] ({}): {e}", n.id))
        })
        .collect::<Result<_, _>>()?;
    let src = &conv[..];
    let mut nodes: Vec<Node> = src.to_vec();
    let mut origin: Vec<usize> = (0..src.len()).collect();
    let mut inserts: Vec<Insert> = vec![];
    let index: HashMap<&str, usize> = src
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();
    // 展開した bundle の ID → (譜面の番号, 外向きの出力の名前 → 相手)
    let mut outs: HashMap<&str, (usize, HashMap<&str, PortRef>)> = HashMap::new();
    // 差し込んだノードの ID → bundle の ID
    let mut taken: HashMap<&str, &str> = HashMap::new();
    for (i, n) in src.iter().enumerate() {
        let NodeKind::Bundle(b) = &n.kind else {
            continue;
        };
        let d = b.desc;
        let at = format!("nodes[{i}] ({})", n.id);
        // in: を差し込み口 (中の ID → 指したノードの番号) と外向きの入力 (入力の名前, `.left` などの後ろ, 相手) に分ける
        let mut filled: HashMap<&str, usize> = HashMap::new();
        let mut ext: Vec<(&str, &str, &PortRef)> = vec![];
        for (k, r) in &n.ins {
            if let Some(s) = d.slots.iter().find(|s| s.port == k) {
                match index.get(r.node.as_str()) {
                    None => errs.push(format!("{at}.in.{k}: ノード '{}' がありません", r.node)),
                    Some(&j) if matches!(src[j].kind, NodeKind::Bundle(_)) => errs.push(format!(
                        "{at}.in.{k}: '{}' は bundle なので差し込めません",
                        r.node
                    )),
                    Some(&j) => {
                        if let Some(prev) = taken.insert(&src[j].id, &n.id) {
                            errs.push(format!(
                                "'{}' は {prev} と {} の両方に差し込まれています (1 つにしてください)",
                                r.node, n.id
                            ));
                        }
                        filled.insert(s.node, j);
                        inserts.push(Insert {
                            bundle: i,
                            slot: s.port,
                            node: j,
                            ins: vec![],
                            outs: vec![],
                        });
                    }
                }
                continue;
            }
            let base = d
                .inputs
                .iter()
                .map(|p| p.name)
                .find(|p| k == p || k.strip_prefix(p).is_some_and(|x| x.starts_with('.')));
            match base {
                Some(p) => ext.push((p, &k[p.len()..], r)),
                None => {
                    let all: Vec<&str> = d.inputs.iter().map(|p| p.name).collect();
                    let slots: Vec<&str> = d.slots.iter().map(|s| s.port).collect();
                    errs.push(format!(
                        "{at}.in: ポート '{k}' はありません (入力: {}、差し込み口: {})",
                        if all.is_empty() {
                            "無し".into()
                        } else {
                            all.join(", ")
                        },
                        if slots.is_empty() {
                            "無し".into()
                        } else {
                            slots.join(", ")
                        }
                    ));
                }
            }
        }
        for (k, _) in &n.auto {
            if !d
                .params
                .iter()
                .any(|p| p.name == k && matches!(p.default, Param::Num(_)))
            {
                errs.push(format!(
                    "{at}.auto.{k}: {} に数値のパラメータ '{k}' はありません (オートメーションできないプロパティです)",
                    d.name
                ));
            }
        }
        // まとめたノード (静的な切り替え。docs/osc_plugin.md 4 章の案 A)
        if let Some(f) = d.fast.filter(|_| filled.is_empty() && !force) {
            let kind = reg.node(f).expect("登録で確かめてある");
            nodes[i].kind = NodeKind::Plugin(PluginNode {
                kind,
                params: share(kind.params(), &b.params),
            });
            continue;
        }
        let id_of = |x: &str| match filled.get(x) {
            Some(&j) => src[j].id.clone(),
            None => format!("{}#{x}", n.id),
        };
        // 中のノード (差し込み口のものは指したノードが代わりになる)
        let mut made: Vec<Node> = vec![];
        let mut pos: HashMap<&str, usize> = HashMap::new();
        for &(x, k) in d.nodes {
            if filled.contains_key(x) {
                continue;
            }
            let kind = reg.node(k).expect("登録で確かめてある");
            let auto = n
                .auto
                .iter()
                .filter(|(p, _)| crate::fx::num_index(kind.params(), p).is_some())
                .cloned()
                .collect();
            pos.insert(x, made.len());
            made.push(Node {
                id: id_of(x),
                group: n.group.clone(),
                kind: NodeKind::Plugin(PluginNode {
                    kind,
                    params: share(kind.params(), &b.params),
                }),
                ins: vec![],
                auto,
            });
        }
        // 中の配線 (書式は登録で確かめてある)
        let mut out_map: HashMap<&str, PortRef> = HashMap::new();
        for &(to, from) in d.wires {
            let (fnode, fport) = from.split_once(':').unwrap_or_default();
            // 番号ごとにつなぐときの長さ (相手が番号の長さ 1 でないポートで、`[番号]` を書いていない)
            let mut many = None;
            // 相手の並び (ポートの後ろ, 相手)。外向きの入力はチャンネルごとに書いたものがあれば全部
            let srcs: Vec<(&str, PortRef)> = if fnode == "in" {
                ext.iter()
                    .filter(|e| e.0 == fport)
                    .map(|e| (e.1, e.2.clone()))
                    .collect()
            } else {
                let mut r = PortRef::parse(from).map_err(|e| format!("{at}: {e}"))?;
                r.node = id_of(fnode);
                let s = match filled.get(fnode) {
                    Some(&j) => &nodes[j],
                    None => &made[pos[fnode]],
                };
                if !fport.contains('[')
                    && let NodeKind::Plugin(p) = &s.kind
                    && let Some(o) = p
                        .kind
                        .outputs()
                        .iter()
                        .find(|o| Some(o.name) == r.out.as_deref())
                    && o.count != Count::Fixed(1)
                {
                    many = Some(
                        ibgm_sdk::count(&p.params, o).map_err(|e| format!("{at}: {} {e}", s.id))?,
                    );
                }
                if let Some(&j) = filled.get(fnode) {
                    let x = inserts.iter_mut().rfind(|x| x.node == j).unwrap();
                    for k in 0..many.unwrap_or(1) {
                        x.outs
                            .push((r.out.clone().unwrap_or_default(), r.index + k));
                    }
                }
                vec![("", r)]
            };
            let (tnode, tport) = to.split_once(':').unwrap_or_default();
            if tnode == "out" {
                match srcs.as_slice() {
                    [] => {}
                    [("", r)] => {
                        out_map.insert(tport, r.clone());
                    }
                    _ => errs.push(format!(
                        "{at}.in.{fport}: bundle の出力 {tport} にそのまま出る入力は、チャンネルを分けずに書いてください"
                    )),
                }
                continue;
            }
            let dst = match filled.get(tnode) {
                Some(&j) => {
                    let own = |p: &String| {
                        *p == tport
                            || p.starts_with(&format!("{tport}."))
                            || p.starts_with(&format!("{tport}["))
                    };
                    if src[j].ins.iter().any(|(p, _)| own(p)) {
                        errs.push(format!(
                            "nodes[{j}] ({}).in.{tport}: 差し込まれたノードの入力は {} がつなぎます。in: を消してください",
                            src[j].id, n.id
                        ));
                    }
                    &mut nodes[j]
                }
                None => &mut made[pos[tnode]],
            };
            // 差し込んだノード (登録簿のノード) が宣言していない入力はつながない (オシレータは使わない入力を宣言しなくてよい)
            if filled.contains_key(tnode)
                && let NodeKind::Plugin(p) = &dst.kind
                && !p.kind.inputs().iter().any(|d| d.name == tport)
                && crate::fx::num_index(p.kind.params(), tport).is_none()
            {
                continue;
            }
            let names: Vec<String> = match many {
                None => vec![tport.to_string()],
                Some(k) => {
                    // つなぐ先のポートの宣言 (長さが整数のパラメータ 1 つなら、相手の長さに合わせる)
                    let fixed = match &mut dst.kind {
                        NodeKind::Plugin(p) => {
                            let d = p.kind.inputs().iter().find(|d| d.name == tport);
                            if let Some(&Count::Param(c)) = d.map(|d| &d.count)
                                && !c.contains('*')
                                && let Some(x) = p.params.0.iter_mut().find(|x| x.0 == c)
                                && let Value::Int(v) = &mut x.1
                            {
                                *v = k as i64;
                            }
                            d.is_some_and(|d| d.count == Count::Fixed(1))
                        }
                        _ => false,
                    };
                    (0..k)
                        .map(|j| match fixed {
                            true => tport.to_string(),
                            false => format!("{tport}[{j}]"),
                        })
                        .collect()
                }
            };
            if let Some(&j) = filled.get(tnode) {
                let x = inserts.iter_mut().rfind(|x| x.node == j).unwrap();
                x.ins.extend(names.iter().cloned());
            }
            for (sfx, r) in srcs {
                for (k, name) in names.iter().enumerate() {
                    let r = PortRef {
                        index: r.index + k as u32,
                        ..r.clone()
                    };
                    dst.ins.push((format!("{name}{sfx}"), r));
                }
            }
        }
        let mut made = made.into_iter();
        nodes[i] = made
            .next()
            .expect("差し込み口でない中のノードがある (登録で確かめてある)");
        for m in made {
            nodes.push(m);
            origin.push(i);
        }
        outs.insert(&n.id, (i, out_map));
    }
    // 外から、展開した bundle の出力を指す参照を付け替える (チャンネルの指定はそのまま)
    for (k, node) in nodes.iter_mut().enumerate() {
        for (p, r) in node.ins.iter_mut().chain(node.auto.iter_mut()) {
            let Some((b, map)) = outs.get(r.node.as_str()) else {
                continue;
            };
            let NodeKind::Bundle(bn) = &src[*b].kind else {
                unreachable!()
            };
            let all: Vec<&str> = bn.desc.outputs.iter().map(|o| o.name).collect();
            let name = r.out.as_deref().or(all.first().copied()).unwrap_or("");
            match map.get(name).filter(|_| r.index == 0) {
                Some(t) => {
                    let ch = r.ch.take();
                    *r = PortRef { ch, ..t.clone() };
                }
                None => errs.push(format!(
                    "nodes[{}] ({}).in.{p}: '{}' に出力 '{name}' はありません (出力: {})",
                    origin[k],
                    node.id,
                    r.node,
                    if all.is_empty() {
                        "無し".into()
                    } else {
                        all.join(", ")
                    }
                )),
            }
        }
    }
    spread(&mut nodes, &origin, &mut errs);
    if !errs.is_empty() {
        return Err(errs.join("\n"));
    }
    Ok(Expanded {
        nodes,
        origin,
        inserts,
    })
}

/// 譜面の `in:` に、登録簿のノードの番号の長さが 1 でない入力ポートを `[番号]` なしで書いたら、番号ごとにつなぐ (`p[j] ← 相手[j]`。
/// docs/node_graph.md 4.14 の bundle の中の配線と同じ規則。bundle の外でオシレータを使う docs/osc_plugin.md 2.6)。
/// ポートの長さが整数のパラメータ 1 つ (`voices`) かその定数倍 (`voices*4`) なら、パラメータを相手の長さから決める
/// (そのノードで最初に決めたポートが勝ち。ほかのポートは長さが合わなければエラー)。相手の長さも同じ規則で決まるときは、相手を先に決める
fn spread(nodes: &mut [Node], origin: &[usize], errs: &mut Vec<String>) {
    // 番号ごとにつなぐ入力 (in: の番号)
    // bundle の中のノード (ID に `#`) は bundle の配線がつなぐので触らない (形の合わない差し込みは下ろしがエラーにする)
    let pending = |n: &Node| -> Vec<usize> {
        let NodeKind::Plugin(p) = &n.kind else {
            return vec![];
        };
        if n.id.contains('#') {
            return vec![];
        }
        n.ins
            .iter()
            .enumerate()
            .filter(|(_, (k, _))| {
                p.kind
                    .inputs()
                    .iter()
                    .any(|d| d.name == k && d.count != Count::Fixed(1))
            })
            .map(|(i, _)| i)
            .collect()
    };
    let index: HashMap<String, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), i))
        .collect();
    // 相手の出力の番号の長さ (r.index から先)
    let len = |n: &Node, r: &PortRef| -> u32 {
        let all = match &n.kind {
            NodeKind::Plugin(p) => {
                let outs = p.kind.outputs();
                let o = match &r.out {
                    Some(name) => outs.iter().find(|o| o.name == name),
                    None => outs.first(),
                };
                o.and_then(|o| ibgm_sdk::count(&p.params, o).ok())
                    .unwrap_or(1)
            }
            NodeKind::Voices { voices } => *voices,
            _ => 1,
        };
        all.saturating_sub(r.index).max(1)
    };
    let mut fixed: Vec<Vec<&'static str>> = vec![vec![]; nodes.len()];
    loop {
        let mut progress = false;
        for i in 0..nodes.len() {
            let todo = pending(&nodes[i]);
            let waits = todo.iter().any(|&k| {
                index
                    .get(&nodes[i].ins[k].1.node)
                    .is_some_and(|&j| j != i && !pending(&nodes[j]).is_empty())
            });
            if todo.is_empty() || waits {
                continue;
            }
            progress = true;
            let lens: Vec<u32> = todo
                .iter()
                .map(|&k| {
                    let r = &nodes[i].ins[k].1;
                    index.get(&r.node).map_or(1, |&j| len(&nodes[j], r))
                })
                .collect();
            let at = format!("nodes[{}] ({})", origin[i], nodes[i].id);
            let n = &mut nodes[i];
            let NodeKind::Plugin(p) = &mut n.kind else {
                unreachable!()
            };
            let mut add = vec![];
            for (&k, &l) in todo.iter().zip(&lens) {
                let (key, r) = n.ins[k].clone();
                let d = p.kind.inputs().iter().find(|d| d.name == key).unwrap();
                if let Count::Param(expr) = d.count {
                    let (name, mul) = expr
                        .split_once('*')
                        .map_or((expr, Some(1)), |(a, b)| (a, b.parse::<u32>().ok()));
                    if let Some(m) = mul
                        && !fixed[i].contains(&name)
                        && l % m == 0
                        && let Some(x) = p.params.0.iter_mut().find(|x| x.0 == name)
                        && let Value::Int(v) = &mut x.1
                    {
                        *v = (l / m) as i64;
                        fixed[i].push(name);
                    }
                }
                let c = match ibgm_sdk::count(&p.params, d) {
                    Ok(c) => c,
                    Err(e) => {
                        errs.push(format!("{at}.in.{key}: {e}"));
                        continue;
                    }
                };
                if c != l {
                    errs.push(format!(
                        "{at}.in.{key}: '{r}' の番号の長さ {l} がポート {key} の長さ {c} と違います (番号ごとにつなぐ入力は、つなぐ相手と長さを揃えてください)"
                    ));
                }
                for j in 0..c.min(l) {
                    add.push((
                        format!("{key}[{j}]"),
                        PortRef {
                            index: r.index + j,
                            ..r.clone()
                        },
                    ));
                }
            }
            let mut k = 0;
            n.ins.retain(|_| {
                k += 1;
                !todo.contains(&(k - 1))
            });
            n.ins.extend(add);
        }
        if !progress {
            break;
        }
    }
}
