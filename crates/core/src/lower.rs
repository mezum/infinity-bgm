//! 配線の譜面 (`nodes`) → エンジンのノード (docs/node_graph.md 4 章)。
//!
//! 譜面のノード 1 つがエンジンのノード 1 つ (並びも同じなので、配線のエラーの `nodes[番号]` は譜面の番号)。
//! bundle は先に中のノードへ展開する (`bundle.rs`。bundle の位置に中のノードの 1 つ目、ほかは末尾)。
//! エフェクトの `sidechain`・`triggers` は種類が宣言した入力ポート (SDK の `EffectKind::inputs`)。
//! 音源の乱数の種は「音源の中で何番目か」から今と同じ式で作る (N3)。遅れ (クラップの前打ち・oversample) は音源・エフェクトが返す (D7)。

use crate::fx::{BandLimit, Fx, Limiter, LookaheadLimiter};
use crate::graph::{
    Band, Effect, Fader, Gain, Inst, Kind, Limit, Mixer, NodeDef, PluginNode, Ref, Renderer, Track,
};
use crate::nodes::{
    Downmix, LoopReceive, LoopRing, LoopSend, MAX_COUNT, MIN_LOOP_DELAY, Merge, Mux, Voices,
    loop_ring,
};
use crate::render::{Event, Resolved};
use crate::score::{NodeKind, Score};
use crate::synth::{new_instrument, param_index};
use ibgm_sdk::{Channels, PortType};
use std::collections::HashMap;

/// 下ろしたノードと、警告 (renderer の直前が limiter でない。4.12)
#[cfg_attr(target_arch = "wasm32", optimize(size))]
pub(crate) fn lower(
    score: &Score,
    res: &Resolved,
    total: u64,
    sr: f32,
) -> Result<(Vec<NodeDef>, Vec<String>), String> {
    let by_id: HashMap<&str, usize> = score
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();
    // track の音符 (エラーの順は譜面の順)
    let mut events: Vec<Vec<Event>> = vec![];
    for (i, n) in score.nodes.iter().enumerate() {
        events.push(match &n.kind {
            NodeKind::Track { clips } => {
                res.events(clips, total, &format!("nodes[{i}] ({})", n.id))?
            }
            _ => vec![],
        });
    }
    // ループバックの履歴 (send ごと。長さは読む receive の delay の最大から)
    let mut rings: HashMap<&str, u32> = HashMap::new();
    for n in &score.nodes {
        if let NodeKind::LoopbackSend = n.kind {
            rings.insert(&n.id, 0);
        }
    }
    for n in &score.nodes {
        if let NodeKind::LoopbackReceive { from, delay } = &n.kind
            && let Some(d) = rings.get_mut(from.as_str())
        {
            *d = (*d).max(*delay);
        }
    }
    let rings: HashMap<String, LoopRing> = rings
        .into_iter()
        .map(|(k, d)| (k.to_string(), loop_ring(d)))
        .collect();
    let ex = crate::bundle::expand(&score.nodes, crate::bundle::always_expand())?;
    let mut defs = vec![];
    let mut errs = vec![];
    // 音源の種 (譜面の音源の中で何番目か。音源として数える bundle (`inst_seed`) も数え、その中のノードはみなこの種。N3)
    let inst_seed: Vec<Option<u32>> = score
        .nodes
        .iter()
        .scan(0u32, |k, n| {
            let inst = match &n.kind {
                NodeKind::Inst(_) => true,
                NodeKind::Bundle(b) => b.desc.inst_seed,
                _ => false,
            };
            *k += inst as u32;
            Some(inst.then(|| {
                (score.seed as u32) ^ (score.seed >> 32) as u32 ^ k.wrapping_mul(0x9E37_79B9)
            }))
        })
        .collect();
    for (n, &i) in ex.nodes.iter().zip(&ex.origin) {
        let at = format!("nodes[{i}] ({})", n.id);
        let mut ins: Vec<(String, Ref)> =
            n.ins.iter().map(|(p, r)| (p.clone(), r.into())).collect();
        let autos = n.auto.iter().map(|(p, r)| {
            (
                p.clone(),
                Ref {
                    auto: true,
                    ..r.into()
                },
            )
        });
        let node: Box<dyn crate::graph::Node> = match &n.kind {
            NodeKind::Bundle(_) => unreachable!("展開してある"),
            NodeKind::Track { clips } => Box::new(Track {
                events: events[i].clone(),
                ei: 0,
                lanes: res.lanes(clips, &at)?,
            }),
            NodeKind::Inst(inst) => {
                let seed = inst_seed[i].expect("音源");
                let rt = new_instrument(inst, seed, sr).map_err(|e| format!("{at}: {e}"))?;
                let params = params(n, &at, |p| param_index(inst, p), &mut errs);
                Box::new(Inst {
                    inst: rt,
                    params,
                    ev: vec![],
                })
            }
            NodeKind::Fx(spec) => {
                let fx = Fx::new(spec, sr).map_err(|e| format!("{at}: {e}"))?;
                let params = params(n, &at, |p| fx.index(p), &mut errs);
                let extra = spec
                    .kind()
                    .inputs()
                    .first()
                    .map(|p| (p.name.to_string(), kind_of(p.ty)));
                Box::new(Effect {
                    fx,
                    extra,
                    params,
                    ev: vec![],
                })
            }
            NodeKind::Plugin(p) => {
                // ponytail: 種は譜面の中の位置から (並べ替えると変わる。音源の N3 と同じ考え。bundle の中のノードは bundle の位置)。
                // 音源として数える bundle の中のノードは音源の種 (音源と同じく下位 1 ビットを立てる。差し込んだノードは譜面の位置が別)
                let seed = match inst_seed[i] {
                    Some(s) => s | 1,
                    None => {
                        (score.seed as u32)
                            ^ (score.seed >> 32) as u32
                            ^ (i as u32 + 1).wrapping_mul(0x85EB_CA6B)
                    }
                };
                let k = p.kind;
                let expand = |ports: &[ibgm_sdk::PortDesc]| -> Result<Vec<(String, Kind)>, String> {
                    let mut v = vec![];
                    for d in ports {
                        let c = ibgm_sdk::count(&p.params, d).map_err(|e| format!("{at}: {e}"))?;
                        for j in 0..c {
                            let name = match d.count {
                                ibgm_sdk::Count::Fixed(1) => d.name.to_string(),
                                _ => format!("{}[{j}]", d.name),
                            };
                            v.push((name, kind_of(d.ty)));
                        }
                    }
                    Ok(v)
                };
                let (ins_, outs) = (expand(k.inputs())?, expand(k.outputs())?);
                // 必須の入力
                for d in k.inputs().iter().filter(|d| d.required) {
                    let base = |x: &str| x.split('[').next() == Some(d.name);
                    if !ins.iter().any(|(q, _)| base(q)) {
                        errs.push(format!("{at}.in: 入力 '{}' は必須です", d.name));
                    }
                }
                let node = k
                    .create(&p.params, sr, seed)
                    .map_err(|e| format!("{at}: {e}"))?;
                let params = params(n, &at, |q| crate::fx::num_index(k.params(), q), &mut errs);
                Box::new(PluginNode {
                    node,
                    name: k.name().into(),
                    ins: ins_,
                    outs,
                    params,
                    guard: crate::plugins::third_party(k.name()),
                    warned: false,
                    ev: vec![],
                })
            }
            NodeKind::Mixer { weights } => {
                let n_in = ins.len();
                if !weights.is_empty() && weights.len() != n_in {
                    errs.push(format!(
                        "{at}.weights: 長さ {} が入力の数 {n_in} と違います",
                        weights.len()
                    ));
                }
                Box::new(Mixer {
                    n: n_in,
                    weights: weights.clone(),
                })
            }
            &NodeKind::Fader { volume, pan } => Box::new(Fader::new(volume, pan)),
            &NodeKind::Gain { gain, snap } => Box::new(Gain {
                gain,
                g: gain,
                snap,
            }),
            NodeKind::Bandlimit => Box::new(Band(BandLimit::new(sr))),
            &NodeKind::Limiter { ceiling, lookahead } => Box::new(Limit {
                ceiling: 10f32.powf(ceiling.min(0.0) / 20.0),
                limiter: Limiter::new(sr),
                lookahead: lookahead.then(|| LookaheadLimiter::new(sr)),
            }),
            NodeKind::Renderer => Box::new(Renderer),
            &NodeKind::Voices { voices } => {
                if !(1..=MAX_COUNT as u32).contains(&voices) {
                    errs.push(format!("{at}.voices: 1〜{MAX_COUNT} で書いてください"));
                }
                Box::new(Voices::new(voices.clamp(1, MAX_COUNT as u32) as usize))
            }
            NodeKind::Merge => Box::new(Merge::new(count_in(&ins, &at, &mut errs))),
            &NodeKind::Mux { select, fade } => {
                Box::new(Mux::new(count_in(&ins, &at, &mut errs), select, fade))
            }
            NodeKind::Downmix => Box::new(Downmix),
            NodeKind::LoopbackSend => Box::new(LoopSend(rings[&n.id].clone())),
            NodeKind::LoopbackReceive { from, delay } => {
                if *delay < MIN_LOOP_DELAY {
                    errs.push(format!(
                        "{at}.delay: {delay} は短すぎます ({MIN_LOOP_DELAY} サンプル以上)"
                    ));
                }
                let ring = match rings.get(from) {
                    Some(r) => r.clone(),
                    None => {
                        errs.push(format!(
                            "{at}.from: loopback-send のノード '{from}' がありません"
                        ));
                        loop_ring(0)
                    }
                };
                Box::new(LoopReceive {
                    from: from.clone(),
                    delay: *delay,
                    ring,
                })
            }
        };
        ins.extend(autos);
        defs.push(NodeDef {
            id: n.id.clone(),
            at: i,
            node,
            ins,
        });
    }
    // 差し込み口に指したノードの形: bundle がつなぐ入力と読む出力を持つこと
    for x in &ex.inserts {
        let d = &defs[x.node];
        let ins: Vec<String> = d.node.inputs().into_iter().map(|p| p.name).collect();
        let outs: Vec<String> = d.node.outputs().into_iter().map(|o| o.0).collect();
        let has_in = |p: &String| {
            ins.contains(p)
                || p.rsplit_once('.')
                    .is_some_and(|(a, _)| ins.iter().any(|x| x == a))
        };
        let has_out = |(o, k): &(String, u32)| {
            outs.contains(&format!("{o}[{k}]")) || (*k == 0 && outs.contains(o))
        };
        if !x.ins.iter().all(has_in) || !x.outs.iter().all(has_out) {
            let b = &score.nodes[x.bundle];
            // 番号ごとのポート (`inc[0]`・`inc[1]`…) は名前 1 つにまとめる
            let list = |v: Vec<String>| {
                let mut b: Vec<String> = vec![];
                for x in v {
                    let x = x.split('[').next().unwrap_or("").to_string();
                    if !b.contains(&x) {
                        b.push(x);
                    }
                }
                if b.is_empty() {
                    "無し".into()
                } else {
                    b.join("・")
                }
            };
            let outs = x.outs.iter().map(|(o, k)| {
                if *k == 0 {
                    o.clone()
                } else {
                    format!("{o}[{k}]")
                }
            });
            errs.push(format!(
                "nodes[{}] ({}).in.{}: '{}' ({}) は差し込み口 {} の形ではありません (入力 {}、出力 {} が要ります)",
                x.bundle,
                b.id,
                x.slot,
                d.id,
                ex.nodes[x.node].kind.type_name(),
                x.slot,
                list(x.ins.clone()),
                list(outs.collect())
            ));
        }
    }
    if !errs.is_empty() {
        return Err(errs.join("\n"));
    }
    // リミッタの置き忘れ (4.12。N5 = a: renderer の直前のノードが limiter でなければ)
    let mut warnings = vec![];
    for n in &score.nodes {
        if let NodeKind::Renderer = n.kind
            && let Some((_, r)) = n.ins.iter().find(|(p, _)| p.starts_with("audio"))
            && let Some(&s) = by_id.get(r.node.as_str())
            && !matches!(score.nodes[s].kind, NodeKind::Limiter { .. })
        {
            warnings.push(format!(
                "renderer '{}' の直前 ('{}') が limiter ではありません。ピークが 0 dBFS を超えると WAV や再生で割れます",
                n.id, r.node
            ));
        }
    }
    Ok((defs, warnings))
}

/// `in[k]` の入力の数 (書いた番号の最大 + 1。上限は桁違いの値を止めるだけ。D12)
fn count_in(ins: &[(String, Ref)], at: &str, errs: &mut Vec<String>) -> usize {
    let n = ins
        .iter()
        .filter_map(|(p, _)| {
            p.strip_prefix("in[")?
                .strip_suffix(']')?
                .parse::<usize>()
                .ok()
        })
        .map(|k| k + 1)
        .max()
        .unwrap_or(0);
    if n > MAX_COUNT {
        errs.push(format!("{at}.in: 入力は {MAX_COUNT} 本までです ({n} 本)"));
    }
    n.min(MAX_COUNT)
}

/// ポートの型 → エンジンの信号の型
fn kind_of(t: PortType) -> Kind {
    match t {
        PortType::Events => Kind::Events,
        PortType::Value {
            channels: Channels::Mono,
        } => Kind::Mono,
        PortType::Value {
            channels: Channels::Stereo,
        } => Kind::Stereo,
    }
}

/// パラメータのポート: (名前, `set` の番号)。数値でないパラメータはエラー
fn params(
    n: &crate::score::Node,
    at: &str,
    index: impl Fn(&str) -> Option<usize>,
    errs: &mut Vec<String>,
) -> crate::graph::Params {
    let mut v = vec![];
    for (p, _) in &n.auto {
        match index(p) {
            Some(k) => v.push((p.clone(), k as u32)),
            None => errs.push(format!(
                "{at}.auto.{p}: {} に数値のパラメータ '{p}' はありません (オートメーションできないプロパティです)",
                n.kind.type_name()
            )),
        }
    }
    v
}
