//! 変わり目の合いの手のオケヒ (`transition::orch_fills`) と、サビ・リフの 4 小節ごとの合いの手 (`transition::orch_calls`。
//! eurobeat だけ) の一部を、16 分の升で歯抜けに刻む (docs/sound_design.md「合いの手の刻み」)。
//! 使うジャンル: eurobeat・big-room・uplifting・euphoric・nu-disco・psytrance (割合は各ジャンルの `ORCH_CHOP`)。ここを変えると使っているジャンルの曲が変わる。
//! 譜面にした後 (`Hooks::finish`) に合いの手の clip を差し替えるだけで、合いの手の場所とほかのパートは変えない

use crate::compose::transition::{ORCH_CALL_PREFIX, ORCH_CALL_VEL};
use crate::compose::{Draft, Plan, Rng, beat_of, mixed_seed};
use crate::score::{Clip, Curve, Envelope, Follow, Instrument, NoteSeq, Placement, Pos};

/// 刻んだ合いの手の clip 名の接頭辞 (`fx_orch_fill` で始まるので、合いの手としても数えられる)
pub const PREFIX: &str = "fx_orch_fill16";
/// 刻んだ 4 小節ごとの合いの手の clip 名の接頭辞 (`transition::ORCH_CALL_PREFIX` で始まる)。`_hit` が付くものは次の小節の頭の 1 発込み
pub const CALL_PREFIX: &str = "fx_orch_call16";

/// 2 拍の型 (`X` = 強い打、`x` = 弱い打、`.` = 休み) と重み。どれも最後の打の後に休みを置き、次の拍の頭へ着く
const SHAPES: &[(&str, f64)] = &[("X..x.xX.", 0.4), ("X.xX..X.", 0.35), ("Xx.X..X.", 0.25)];
/// 3 連の格子のセクション (`grid`。euphoric の最後の山) の型。16 分のままではほかのパートとぶつかる
const TRIPLET: &str = "X.xX.x";
/// 弱い打のベロシティの、強い打に対する割合
const SOFT: f64 = 0.78;
/// 刻む小節の打のリリース (秒)。元のリリースは 16 分より長く、休みが埋まる
const RELEASE: f32 = 0.015;

/// 刻んだ clip か
pub fn is_chop(clip: &str) -> bool {
    clip.starts_with(PREFIX) || clip.starts_with(CALL_PREFIX)
}

/// 曲の型 (2 種類の合いの手で同じ)
fn motif(p: &Plan) -> (&'static str, Rng) {
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "orch-chop");
    (*rng.weighted(SHAPES), rng)
}

/// 型の 2 拍のノート列 (強い打のベロシティ `vel`)
fn beats2(shape: &str, vel: u8) -> String {
    let step = 2.0 / shape.len() as f64;
    let soft = (vel as f64 * SOFT).round();
    // 既定の 100 は書かない
    let hard = if vel == 100 {
        String::new()
    } else {
        format!("@{vel}")
    };
    let hits = shape.chars().map(|c| match c {
        '.' => format!(".:{step}b"),
        'x' => format!("[1, 1 5 8 10]:{step}b@{soft}"),
        _ => format!("[1, 1 5 8 10]:{step}b{hard}"),
    });
    hits.collect::<Vec<_>>().join(" ")
}

fn add_clip(s: &mut Draft, name: &str, text: &str) {
    s.clips.entry(name.into()).or_insert_with(|| Clip {
        pickup: 0.0,
        notes: Some(NoteSeq::parse(text).expect("刻みの型")),
        env: None,
        curve: Curve::Lin,
    });
}

/// 4 小節ごとの合いの手を、刻めるもの (後半の 2 拍にフィル・主旋律の返しが無く、キックのリズム変化も無い) の中から `share` の割合で
/// 刻む。続けては刻まない (刻んだ次の合いの手は元の形)。型は変わり目の合いの手と同じで、次の小節の頭の 1 発は変えない。
/// 主旋律とぶつかる音を抜く (`transition::drop_orch_call_rubs`) 前に呼ぶ
pub fn vary_calls(s: &mut Draft, p: &Plan, share: f64) {
    let shape = motif(p).0;
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "orch-chop-call");
    let Some(t) = s.tracks.iter().position(|t| t.name == "orch") else {
        return;
    };
    let mut last = false;
    for i in 0..s.tracks[t].clips.len() {
        let pl = &s.tracks[t].clips[i];
        if pl.param.is_some() || !pl.clip.starts_with(ORCH_CALL_PREFIX) {
            continue;
        }
        let on = rng.chance(share);
        last = on && !last && half(s, beat_of(pl.at)) == Some(false);
        if !last {
            continue;
        }
        let mut name = CALL_PREFIX.to_string();
        let mut text = format!(".:2 {}", beats2(shape, ORCH_CALL_VEL));
        if pl.clip.ends_with("_hit") {
            name += "_hit";
            text += &format!(" | [1, 1 5 8 10]:4@{ORCH_CALL_VEL} .:2.");
        }
        add_clip(s, &name, &text);
        s.tracks[t].clips[i].clip = name;
    }
}

/// 合いの手を `share` の割合で刻む。型は曲に 1 つ。後半の 2 拍に置き、ドラムのフィルか主旋律の返しがその 2 拍にある小節は
/// 前半に置いて譲る。キックのリズム変化があってフィルの無い小節 (合いの手がそのリズムに揃えてある)・1 小節のフィルのある小節は
/// 元の形のまま
pub fn vary(s: &mut Draft, p: &Plan, share: f64) {
    let (straight, mut rng) = motif(p);
    let Some(t) = s.tracks.iter().position(|t| t.name == "orch") else {
        return;
    };
    for i in 0..s.tracks[t].clips.len() {
        let pl = &s.tracks[t].clips[i];
        if pl.param.is_some() || !pl.clip.starts_with("fx_orch_fill") || !rng.chance(share) {
            continue;
        }
        let Some(front) = half(s, beat_of(pl.at)) else {
            continue;
        };
        let (kind, shape) = match pl.clip.contains("_t3") {
            true => ("_t3", TRIPLET),
            false => ("", straight),
        };
        let name = format!("{PREFIX}{}{kind}", if front { "_front" } else { "" });
        let hits = beats2(shape, 100);
        let text = match front {
            true => format!("{hits} .:2"),
            false => format!(".:2 {hits}"),
        };
        add_clip(s, &name, &text);
        s.tracks[t].clips[i].clip = name;
    }
}

/// `at` 拍からの小節で刻む場所: 前半の 2 拍か (後半に譲る相手がいる)。None は刻まない
fn half(s: &Draft, at: f64) -> Option<bool> {
    let (mut front, mut acc) = (false, false);
    for t in &s.tracks {
        for p in t.clips.iter().filter(|p| p.param.is_none()) {
            let (a, c) = (beat_of(p.at), &p.clip);
            if a >= at + 4.0 || a + s.clips[c].body_len() * p.loops as f64 <= at {
                continue;
            }
            if c.starts_with("fill_bar") {
                return None;
            }
            // 1 小節の 3+3+2 のキックも、前半の 2 拍の打 (頭と 4 つ目の 8 分) はどの型にもある
            acc |= t.name == "kick" && c.starts_with("acc_");
            front |= c.starts_with("fill") && !matches!(t.name.as_str(), "bass" | "sub");
        }
    }
    (front || !acc).then_some(front)
}

/// 刻む小節だけ、オケヒの全部の層とティンパニのリリースを [`RELEASE`] にする。層・ティンパニを足した後に呼ぶ
pub fn choke(s: &mut Draft) {
    let Some(orch) = s.tracks.iter().find(|t| t.name == "orch") else {
        return;
    };
    let chops = |p: &&Placement| p.param.is_none() && is_chop(&p.clip);
    let bars: Vec<Pos> = orch.clips.iter().filter(chops).map(|p| p.at).collect();
    let sounds = |n: &str| n == "orch" || n.starts_with("orch_") && n != "orch_gate";
    for t in s.tracks.iter_mut().filter(|t| sounds(&t.name)) {
        let params: Vec<(String, f32)> = match &t.inst {
            Instrument::Synth(p) => vec![("release".into(), p.release)],
            Instrument::Plugin(p) => (1..=4)
                .map(|i| format!("op{i}_release"))
                .filter_map(|k| p.params.num(&k).ok().map(|v| (k, v)))
                .collect(),
            Instrument::Drum(_) => vec![],
        };
        for (param, rest) in params {
            let clip = format!("orch_choke_{rest}");
            // 次の小節の頭の 1 発 (層は最大 10 ms 早い) の前に戻す
            let env = format!("0={RELEASE} 3.9={RELEASE} 3.9={rest}");
            s.clips.entry(clip.clone()).or_insert_with(|| Clip {
                pickup: 0.0,
                notes: None,
                env: Some(Envelope::parse(&env).expect("リリースの線")),
                curve: Curve::Lin,
            });
            t.clips.extend(bars.iter().map(|&at| Placement {
                clip: clip.clone(),
                at,
                loops: 1,
                transpose: 0,
                octave: 0,
                follow: Follow::None,
                param: Some(param.clone()),
                ahead: 0.0,
            }));
        }
    }
}
