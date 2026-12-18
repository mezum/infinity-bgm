//! 配線の譜面 (`nodes`) → エンジンのノード (docs/node_graph.md 4 章)。
//!
//! 譜面のノード 1 つがエンジンのノード 1 つ (並びも同じなので、配線のエラーの `nodes[番号]` は譜面の番号)。
//! duck・notepan の `triggers` は、今は作る時に渡す (相手は track の `notes` だけ。ポートにするのは段 4)。
//! 音源の乱数の種は「音源の中で何番目か」から今と同じ式で作る (N3)。クラップの前打ちは音源の遅れにする (D7)。

use crate::fx::{BandLimit, Fx, Limiter, LookaheadLimiter};
use crate::graph::{Band, Effect, Fader, Gain, Inst, Limit, Mixer, NodeDef, Ref, Renderer, Track};
use crate::render::{Ev, Event, Resolved};
use crate::score::{Instrument, NodeKind, Score};
use crate::synth::{new_instrument, param_index};
use ibgm_sdk::Source;
use std::collections::HashMap;

/// 下ろしたノードと、警告 (renderer の直前が limiter でない。4.12)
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
    let mut defs = vec![];
    let mut errs = vec![];
    let mut insts = 0u32;
    for (i, n) in score.nodes.iter().enumerate() {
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
            NodeKind::Track { clips } => Box::new(Track {
                events: events[i].clone(),
                ei: 0,
                lanes: res.lanes(clips, &at)?,
            }),
            NodeKind::Inst(inst) => {
                insts += 1;
                let seed = (score.seed as u32)
                    ^ (score.seed >> 32) as u32
                    ^ insts.wrapping_mul(0x9E37_79B9);
                let rt = new_instrument(inst, seed, sr).map_err(|e| format!("{at}: {e}"))?;
                let params = params(n, &at, |p| param_index(inst, p), &mut errs);
                // 音源の遅れ: シンセの oversample と、クラップの前打ち (D7)
                let pre = match inst {
                    Instrument::Drum(d) => (d.preroll() * sr) as u32,
                    _ => 0,
                };
                let latency = pre as usize
                    + match inst {
                        Instrument::Synth(p) if p.oversample => ibgm_dsp::os::DOWN4_DELAY,
                        _ => 0,
                    };
                Box::new(Inst {
                    inst: rt,
                    params,
                    latency,
                    pre,
                    ev: vec![],
                })
            }
            NodeKind::Fx(spec) => {
                // triggers: 相手の track のノートの開始位置
                let mut trig = vec![];
                if let Some(k) = ins.iter().position(|(p, _)| p == "triggers") {
                    let (_, r) = ins.remove(k);
                    let notes = spec.kind().source() != Source::None
                        && spec.kind().source() != Source::Signal;
                    match by_id.get(r.node.as_str()) {
                        _ if !notes => errs.push(format!(
                            "{at}.in: ポート 'triggers' はありません ({} はノートで動く種類ではありません)",
                            spec.name()
                        )),
                        Some(&s)
                            if matches!(score.nodes[s].kind, NodeKind::Track { .. })
                                && r.out.as_deref().is_none_or(|o| o == "notes")
                                && r.index == 0
                                && r.ch.is_none() =>
                        {
                            trig = events[s]
                                .iter()
                                .filter(|e| matches!(e.ev, Ev::On { .. }))
                                .map(|e| e.frame)
                                .collect();
                            trig.dedup();
                        }
                        _ => errs.push(format!(
                            "{at}.in.triggers: '{r}' は track のノードの notes にしてください (今は track の音符だけをつなげます)"
                        )),
                    }
                }
                let fx = Fx::new(spec, sr, trig).map_err(|e| format!("{at}: {e}"))?;
                let params = params(n, &at, |p| fx.index(p), &mut errs);
                Box::new(Effect {
                    sidechain: spec.kind().source() == Source::Signal,
                    fx,
                    params,
                    latency: spec.latency(),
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
        };
        ins.extend(autos);
        defs.push(NodeDef {
            id: n.id.clone(),
            node,
            ins,
        });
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
