//! 区切りのドラムのフィルの型 (docs/structure.md 3.16)。編曲が置いたスネアの 16 分 (`fill`) を、同じ小節のまま
//! ジャンルの表 (`RhythmDef::fills`) の型に差し替える。入る場所と、ほかの抽選は変えない (専用の乱数)

use super::form::Var;
use super::sound::drum;
use super::{Builder, Plan, Rng, beat_of, clip_notes};
use crate::fx::{Eq, FxSpec};
use crate::score::{Follow, Instrument};
use crate::synth::DrumKind;

/// フィルの型 (1 小節。音は後半 2 拍の中)
pub struct Fill {
    /// `RhythmDef::fills` に書く名前。スネア・タムの clip の名前でもある
    pub name: &'static str,
    /// スネア・タムのノート (空は鳴らさない)
    snare: &'static str,
    toms: &'static str,
    /// 重い型 (16 小節ごと・セクションの終わり)。それ以外は軽い型 (途中の 8 小節目)
    pub heavy: bool,
    /// 後半 2 拍のキックを抜く
    cut: bool,
    /// 主旋律が混む小節でも使う (短いか、キックを抜いて場所を空ける)
    sparse: bool,
}

/// 元の型 (後半 2 拍のスネアの 16 分。文字列は編曲の `fill`)
const BASE: &str = "fill";

pub const FILLS: &[Fill] = &[
    Fill {
        name: BASE,
        snare: "",
        toms: "",
        heavy: true,
        cut: false,
        sparse: false,
    },
    // キックを抜いて、スネアが 8 分から 16 分へ詰まる
    Fill {
        name: "fill_cut",
        snare: ".:2 x:8@95 x@105 x:16@108 x@114 x@120 x@127",
        toms: "",
        heavy: true,
        cut: true,
        sparse: true,
    },
    // スネア 4 つ → タムが高い方から下りる
    Fill {
        name: "fill_snt",
        snare: ".:2 x:16@90 x@95 x@102 x@110 .:4",
        toms: ".:2. 8:16@110 5@105 3@112 1@122",
        heavy: true,
        cut: false,
        sparse: false,
    },
    // タムだけで高い方から下りる
    Fill {
        name: "fill_tom",
        snare: "",
        toms: ".:2 8:16@100 8@90 5@105 5@95 3@110 3@100 1@115 1@125",
        heavy: true,
        cut: false,
        sparse: false,
    },
    // 最後の 1 拍だけ
    Fill {
        name: "fill_1",
        snare: ".:2. x:16@88 x@98 x@110 x@124",
        toms: "",
        heavy: false,
        cut: false,
        sparse: true,
    },
    // 最後の 2 打だけ
    Fill {
        name: "fill_2",
        snare: ".:2. .:8 x:16@100 x@120",
        toms: "",
        heavy: false,
        cut: false,
        sparse: true,
    },
    // 3+3+2 で末尾の刻みを崩す (最後の 2 は 16 分 2 つ)
    Fill {
        name: "fill_332",
        snare: ".:2 x:8.@100 x@108 x:16@112 x@122",
        toms: "",
        heavy: false,
        cut: false,
        sparse: true,
    },
];

/// 曲で使う型 (軽い型 2 つまで・重い型 1 つ) を引き、区切りの重さと主旋律の混み具合で置き分ける
pub fn vary(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "drum-fills");
    let mut pick = |heavy: bool, not: Option<&str>| {
        let v: Vec<(&'static Fill, f64)> = FILLS
            .iter()
            .filter(|f| f.heavy == heavy && Some(f.name) != not)
            .filter_map(|f| {
                let w = p.genre.rhythm.fills.iter().find(|x| x.0 == f.name)?.1;
                (w > 0.0).then_some((f, w))
            })
            .collect();
        (!v.is_empty()).then(|| *rng.weighted(&v))
    };
    let heavy = pick(true, None);
    let light: Vec<&Fill> = pick(false, None)
        .into_iter()
        .flat_map(|a| [Some(a), pick(false, Some(a.name))])
        .flatten()
        .collect();
    if light.is_empty() && heavy.is_none() {
        return;
    }
    let Some(snare) = b.tracks.iter().position(|t| t.name == "snare") else {
        return;
    };
    let mut bars: Vec<u32> = b.tracks[snare]
        .clips
        .iter()
        .filter(|c| c.param.is_none() && c.clip == BASE)
        .map(|c| c.at.bar)
        .collect();
    bars.sort();
    let mut n = 0usize;
    for bar in bars {
        let Some(s) = p.secs.iter().find(|s| s.at <= bar && bar < s.end()) else {
            continue;
        };
        // キメ・転調の直前 (スネアで知らせる)・ギャップの小節 (`form::gaps` がフィルを付ける) はそのまま
        let last = bar + 1 == s.end();
        if p.kime == Some(bar)
            || p.mod_at(bar + 1).is_some()
            || (last && matches!(s.var, Var::Gap(_)))
        {
            continue;
        }
        let busy = melody_hits(b, bar) >= 3;
        // キックを抜けるのは、前の小節から同じ刻みが続いているときだけ (リズム変化の小節と重ねない)
        let ok = |f: &&Fill| {
            (!busy || f.sparse)
                && (!f.cut || kick(b, bar).is_some_and(|k| Some(k) == kick(b, bar - 1)))
        };
        let weighty = last || (bar + 1 - s.at).is_multiple_of(16);
        // 軽い型は途中の区切りごとに交互に
        n += !weighty as usize;
        let lights = light.iter().cycle().skip(n).take(light.len()).copied();
        let f = if weighty {
            heavy.into_iter().chain(lights).find(ok)
        } else {
            lights.chain(heavy).find(ok)
        };
        if let Some(f) = f.filter(|f| f.name != BASE) {
            place(b, p, f, bar);
        }
    }
}

/// `bar` の後半 2 拍の主旋律の音の頭の数 (16 分の位置で数える。同時の音は 1 つ)
fn melody_hits(b: &Builder, bar: u32) -> usize {
    let from = bar as f64 * 4.0 - 2.0;
    let mut hits = std::collections::BTreeSet::new();
    let lines = ["lead", "riff", "lead_alt", "keys", "vox"];
    for t in b.tracks.iter().filter(|t| lines.contains(&t.name.as_str())) {
        for c in t.clips.iter().filter(|c| c.param.is_none()) {
            let clip = &b.clips[&c.clip];
            let (at, body, ns) = (beat_of(c.at), clip.body_len(), clip_notes(clip));
            for k in 0..c.loops {
                let at = at + k as f64 * body - from;
                hits.extend(
                    ns.iter()
                        .map(|x| ((at + x.1) * 4.0).round() as i64)
                        .filter(|i| (0..8).contains(i)),
                );
            }
        }
    }
    hits.len()
}

/// `bar` で鳴っているキックの clip
fn kick(b: &Builder, bar: u32) -> Option<&str> {
    let t = b.tracks.iter().find(|t| t.name == "kick")?;
    let at = (bar - 1) as f64 * 4.0;
    t.clips
        .iter()
        .find(|c| {
            let from = beat_of(c.at);
            c.param.is_none()
                && from <= at
                && at < from + c.loops as f64 * b.clips[&c.clip].body_len()
        })
        .map(|c| c.clip.as_str())
}

fn place(b: &mut Builder, p: &Plan, f: &Fill, bar: u32) {
    let t = b.tracks.iter_mut().find(|t| t.name == "snare").unwrap();
    t.clips
        .retain(|c| !(c.param.is_none() && c.clip == BASE && c.at.bar == bar));
    if !f.snare.is_empty() {
        b.notes(f.name, f.snare);
        b.put("snare", f.name, bar, 1);
    }
    if !f.toms.is_empty() {
        toms(b, p);
        let clip = b.notes(&format!("{}_t", f.name), f.toms);
        b.put("toms", &clip, bar, 1);
    }
    if f.cut {
        let at = (bar - 1) as f64 * 4.0;
        b.rest_at("kick", |_| false, |t| (at + 2.0..at + 4.0).contains(&t));
    }
}

/// タムのトラック (使う曲だけ、最後に足す: 音源の乱数はトラックの番号で決まるので、途中に入れるとほかの音が変わる)。
/// 音色は曲のスネアのキットのタム、音量はスネアに合わせる (スネアの 0.26 に対して 0.22)
fn toms(b: &mut Builder, p: &Plan) {
    if b.has("toms") {
        return;
    }
    let s = b.tracks.iter().find(|t| t.name == "snare").unwrap();
    let kit = match &s.inst {
        Instrument::Drum(d) => d.kit,
        _ => Default::default(),
    };
    let vol = s.volume * 0.85;
    b.track(
        "toms",
        drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay, d.tone) = (kit, -5.0, 0.8, 0.5);
            d.live = p.genre.sound.live.contains(&DrumKind::Tom);
        }),
        vol,
        0.0,
        vec![FxSpec::Eq(Eq {
            hp: 70.0,
            ..Default::default()
        })],
        (Follow::None, 0),
    );
}
