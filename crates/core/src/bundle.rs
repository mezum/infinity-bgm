//! bundle の展開 (docs/node_graph.md 4.14)。配線の確定の前に、譜面の bundle のノードを中のノードへ置き換える。
//!
//! - 差し込み口が全部空なら (検査用の `IBGM_EXPAND=1` でなければ)、まとめたノード 1 つ (ID は bundle のまま) にする。
//! - そうでなければ中のノード (ID は `<bundle の ID>#<中の ID>`)。差し込み口に指したノードは、その中のノードの代わりに置き、
//!   中の配線のうちそのノードにつながるものを譜面のノードにつなぐ。
//! - 並び: bundle の位置に最初の中のノード、ほかは末尾 (bundle でないノードの番号は譜面のまま)。グループ・種 (位置) は bundle のもの。
//! - パラメータとオートメーションは、同じ名前・同じ型のパラメータを持つ中のノード (とまとめたノード) へ配る。
//! - 外から bundle の出力を指す参照は、中の配線の相手に付け替える。

use crate::score::{Node, NodeKind, PluginNode, PortRef};
use ibgm_sdk::{Param, ParamDesc, ParamMap};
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

/// 譜面のノードの bundle を展開する (`force` ならまとめたノードを使わない)
pub(crate) fn expand(src: &[Node], force: bool) -> Result<Expanded, String> {
    let reg = crate::fx::registry();
    let mut errs = vec![];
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
            // 相手の並び (ポートの後ろ, 相手)。外向きの入力はチャンネルごとに書いたものがあれば全部
            let srcs: Vec<(&str, PortRef)> = if fnode == "in" {
                ext.iter()
                    .filter(|e| e.0 == fport)
                    .map(|e| (e.1, e.2.clone()))
                    .collect()
            } else {
                let mut r = PortRef::parse(from).map_err(|e| format!("{at}: {e}"))?;
                r.node = id_of(fnode);
                if let Some(&j) = filled.get(fnode) {
                    let x = inserts.iter_mut().rfind(|x| x.node == j).unwrap();
                    x.outs.push((r.out.clone().unwrap_or_default(), r.index));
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
                    let own = |p: &String| *p == tport || p.starts_with(&format!("{tport}."));
                    if src[j].ins.iter().any(|(p, _)| own(p)) {
                        errs.push(format!(
                            "nodes[{j}] ({}).in.{tport}: 差し込まれたノードの入力は {} がつなぎます。in: を消してください",
                            src[j].id, n.id
                        ));
                    }
                    let x = inserts.iter_mut().rfind(|x| x.node == j).unwrap();
                    x.ins.push(tport.to_string());
                    &mut nodes[j]
                }
                None => &mut made[pos[tnode]],
            };
            for (sfx, r) in srcs {
                dst.ins.push((format!("{tport}{sfx}"), r));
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
    if !errs.is_empty() {
        return Err(errs.join("\n"));
    }
    Ok(Expanded {
        nodes,
        origin,
        inserts,
    })
}
