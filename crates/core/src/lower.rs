//! 今の譜面 (`tracks`・`master`) → 配線 (docs/node_graph.md 4.13 の対応。9 章の段 1a)。
//!
//! トラックごとに `bass` (track) → `bass/inst` → (`bass/input`) → `bass/fx0`〜 → `bass/fader` → `master` (mixer) の `in[k]`。
//! マスターは `master` → `master/fx0`〜 → `master/gain` → `master/band` → `master/limit` → `out` (renderer)。
//! マスターの env の clip は音符の無い track (`master/clips`)。サイドチェイン (comp の `source`) は相手の fader の手前のノードの
//! `audio` → `sidechain`。duck・notepan のトリガーは今と同じく作る時に渡す (段 4 でポートにする)。
//! 音源の乱数の種はトラックの位置から今と同じ式で作る (N3)。クラップの前打ちは音源の遅れにする (D7)。

use crate::fx::{BandLimit, Limiter, LookaheadLimiter};
use crate::graph::{Band, Effect, Fader, Gain, Inst, Limit, Mixer, NodeDef, Ref, Renderer, Track};
use crate::render::{Lane, Resolved, Target, build_fx, preroll};
use crate::score::{Instrument, Score};
use crate::synth::{new_instrument, param_value};
use ibgm_sdk::Source;

/// マスターの mixer の ID (入力 `in[k]` がトラック k の fader)
pub(crate) const MASTER: &str = "master";

/// レーンの行き先: (ノードの ID, ポートの名前, 音源・エフェクトの `set` の番号)
type Route = (String, String, u32);

pub(crate) fn lower(
    score: &Score,
    res: &Resolved,
    total: u64,
    sr: f32,
) -> Result<Vec<NodeDef>, String> {
    let mut all_events = vec![];
    for (ti, t) in score.tracks.iter().enumerate() {
        let path = format!("tracks[{ti}] ({})", t.name);
        all_events.push(res.events(&t.clips, total, &path)?);
    }
    // トラックの音源・エフェクト・レーン (エラーの順は今と同じ)
    let mut built = vec![];
    for (ti, t) in score.tracks.iter().enumerate() {
        let path = format!("tracks[{ti}] ({})", t.name);
        let seed = (score.seed as u32)
            ^ (score.seed >> 32) as u32
            ^ (ti as u32 + 1).wrapping_mul(0x9E37_79B9);
        let inst = new_instrument(&t.inst, seed, sr).map_err(|e| format!("{path}: {e}"))?;
        let fx = build_fx(&t.fx, score, &all_events, sr, &path, Some(ti))?;
        let lanes = res.lanes(&t.clips, &t.fx, Some(&t.inst), &path)?;
        built.push((inst, fx, lanes));
    }
    let master_fx = build_fx(&score.master.fx, score, &all_events, sr, "master", None)?;
    let master_lanes = res.lanes(&score.master.clips, &score.master.fx, None, "master")?;

    // トラックの fx 通過後・volume 前 (サイドチェインの検出元)
    let last: Vec<String> = score
        .tracks
        .iter()
        .zip(&built)
        .map(|(t, (_, fx, lanes))| match fx.len() {
            0 if lanes.iter().any(|l| l.target == Target::Input) => format!("{}/input", t.name),
            0 => format!("{}/inst", t.name),
            k => format!("{}/fx{}", t.name, k - 1),
        })
        .collect();
    let sidechain = |sc: Option<usize>| sc.map(|d| ("sidechain".to_string(), Ref::to(&last[d])));

    let mut defs = vec![];
    for ((ti, t), (inst, fx, lanes)) in score.tracks.iter().enumerate().zip(built) {
        let name = &t.name;
        let id = |s: &str| format!("{name}/{s}");
        let fxn = |i: usize| id(&format!("fx{i}"));
        let mut routes = vec![];
        let mut inits = vec![];
        for l in &lanes {
            let (route, init) = match &l.target {
                Target::Volume => ((id("fader"), "volume".into(), 0), t.volume),
                Target::Pan => ((id("fader"), "pan".into(), 0), t.pan),
                Target::Input => ((id("input"), "gain".into(), 0), 1.0),
                Target::Inst(i) => (
                    (id("inst"), l.param.clone(), *i as u32),
                    inst_value(&t.inst, *i),
                ),
                Target::Fx(i, p) => match fx[*i].index(p) {
                    Some(k) => ((fxn(*i), p.clone(), k as u32), fx_value(&t.fx[*i], p)),
                    None => ((String::new(), String::new(), 0), f32::NAN), // 今も送っていない
                },
            };
            routes.push(route);
            inits.push(init);
        }
        let has_input = lanes.iter().any(|l| l.target == Target::Input);
        let mut events = all_events[ti].clone();
        let pre = preroll(&mut events, &t.inst, sr);
        defs.push(NodeDef {
            id: name.clone(),
            node: Box::new(Track {
                events,
                ei: 0,
                lanes: lanes.into_iter().zip(inits).collect(),
            }),
            ins: vec![],
        });
        // 音源の遅れ: シンセの oversample と、クラップの前打ち (D7)
        let inst_lat = pre
            + match &t.inst {
                Instrument::Synth(p) if p.oversample => ibgm_dsp::os::DOWN4_DELAY,
                _ => 0,
            };
        let (params, mut ins) = params_of(&routes, name, &id("inst"));
        ins.insert(0, ("notes".into(), Ref::to(name)));
        defs.push(NodeDef {
            id: id("inst"),
            node: Box::new(Inst {
                inst,
                params,
                latency: inst_lat,
                ev: vec![],
            }),
            ins,
        });
        let mut prev = id("inst");
        if has_input {
            let (_, mut ins) = params_of(&routes, name, &id("input"));
            ins.push(("audio".into(), Ref::to(&prev)));
            defs.push(NodeDef {
                id: id("input"),
                node: Box::new(Gain {
                    gain: 1.0,
                    g: 1.0,
                    snap: true,
                }),
                ins,
            });
            prev = id("input");
        }
        for (i, (f, spec)) in fx.into_iter().zip(&t.fx).enumerate() {
            let (params, mut ins) = params_of(&routes, name, &fxn(i));
            ins.push(("audio".into(), Ref::to(&prev)));
            ins.extend(sidechain(f.sc));
            defs.push(NodeDef {
                id: fxn(i),
                node: Box::new(Effect {
                    sidechain: spec.kind().source() == Source::Signal,
                    fx: f,
                    params,
                    latency: spec.latency(),
                    ev: vec![],
                }),
                ins,
            });
            prev = fxn(i);
        }
        let (_, mut ins) = params_of(&routes, name, &id("fader"));
        ins.push(("audio".into(), Ref::to(&prev)));
        defs.push(NodeDef {
            id: id("fader"),
            node: Box::new(Fader::new(t.volume, t.pan)),
            ins,
        });
    }

    // マスター
    let m = &score.master;
    defs.push(NodeDef {
        id: MASTER.into(),
        node: Box::new(Mixer {
            n: score.tracks.len(),
        }),
        ins: score
            .tracks
            .iter()
            .enumerate()
            .map(|(k, t)| (format!("in[{k}]"), Ref::to(format!("{}/fader", t.name))))
            .collect(),
    });
    let clips = "master/clips";
    let mut routes = vec![];
    let mut inits = vec![];
    for l in &master_lanes {
        let (route, init) = match &l.target {
            Target::Volume => (("master/gain".into(), "gain".into(), 0), m.volume),
            Target::Fx(i, p) => match master_fx[*i].index(p) {
                Some(k) => (
                    (format!("master/fx{i}"), p.clone(), k as u32),
                    fx_value(&m.fx[*i], p),
                ),
                None => ((String::new(), String::new(), 0), f32::NAN),
            },
            _ => unreachable!("マスターのレーンは volume と fx だけ (parse_target)"),
        };
        routes.push(route);
        inits.push(init);
    }
    if !master_lanes.is_empty() {
        defs.push(NodeDef {
            id: clips.into(),
            node: Box::new(Track {
                events: vec![],
                ei: 0,
                lanes: master_lanes
                    .into_iter()
                    .zip(inits)
                    .collect::<Vec<(Lane, f32)>>(),
            }),
            ins: vec![],
        });
    }
    let mut prev = MASTER.to_string();
    for (i, (f, spec)) in master_fx.into_iter().zip(&m.fx).enumerate() {
        let id = format!("master/fx{i}");
        let (params, mut ins) = params_of(&routes, clips, &id);
        ins.push(("audio".into(), Ref::to(&prev)));
        ins.extend(sidechain(f.sc));
        defs.push(NodeDef {
            id: id.clone(),
            node: Box::new(Effect {
                sidechain: spec.kind().source() == Source::Signal,
                fx: f,
                params,
                latency: spec.latency(),
                ev: vec![],
            }),
            ins,
        });
        prev = id;
    }
    let (_, mut ins) = params_of(&routes, clips, "master/gain");
    ins.push(("audio".into(), Ref::to(&prev)));
    defs.push(NodeDef {
        id: "master/gain".into(),
        node: Box::new(Gain {
            gain: m.volume,
            g: m.volume,
            snap: false,
        }),
        ins,
    });
    defs.push(NodeDef {
        id: "master/band".into(),
        node: Box::new(Band(BandLimit::new(sr))),
        ins: vec![("audio".into(), Ref::to("master/gain"))],
    });
    defs.push(NodeDef {
        id: "master/limit".into(),
        node: Box::new(Limit {
            ceiling: 10f32.powf(m.ceiling.min(0.0) / 20.0),
            limiter: Limiter::new(sr),
            lookahead: m.lookahead.then(|| LookaheadLimiter::new(sr)),
        }),
        ins: vec![("audio".into(), Ref::to("master/band"))],
    });
    defs.push(NodeDef {
        id: "out".into(),
        node: Box::new(Renderer),
        ins: vec![("audio".into(), Ref::to("master/limit"))],
    });
    Ok(defs)
}

/// ノード `node` に行くレーンの、パラメータのポート (音源・エフェクトの `set` の番号つき) と配線 (`track` の `auto{k}` から)。
/// 並びはレーンの順 (今の `set` を送る順)
fn params_of(
    routes: &[Route],
    track: &str,
    node: &str,
) -> (crate::graph::Params, Vec<(String, Ref)>) {
    routes
        .iter()
        .enumerate()
        .filter(|(_, r)| r.0 == node)
        .map(|(k, (_, port, i))| {
            (
                (port.clone(), *i),
                (port.clone(), Ref::out(track, format!("auto{k}"))),
            )
        })
        .unzip()
}

/// レーンの最初の点より前に流す値 = つなぐ先のパラメータの譜面の値 (D3)。数値でなければ NaN (送らない)
fn inst_value(inst: &Instrument, i: usize) -> f32 {
    param_value(inst, i).unwrap_or(f32::NAN)
}

fn fx_value(spec: &crate::fx::FxSpec, name: &str) -> f32 {
    spec.num(name).unwrap_or(f32::NAN)
}
