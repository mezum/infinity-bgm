//! 変わり目の合いの手のオケヒ (`transition::orch_fills`) の一部を、16 分の升で歯抜けに刻む (docs/sound_design.md「合いの手の刻み」)。
//! 使うジャンル: eurobeat・big-room・uplifting・euphoric (割合は各ジャンルの `ORCH_CHOP`)。ここを変えると使っているジャンルの曲が変わる。
//! 譜面にした後 (`Hooks::finish`) に合いの手の clip を差し替えるだけで、合いの手の場所とほかのパートは変えない

use crate::compose::{Draft, Plan, Rng, beat_of, mixed_seed};
use crate::score::{Clip, Curve, Envelope, Follow, Instrument, NoteSeq, Placement, Pos};

/// 刻んだ合いの手の clip 名の接頭辞 (`fx_orch_fill` で始まるので、合いの手としても数えられる)
pub const PREFIX: &str = "fx_orch_fill16";

/// 2 拍の型 (`X` = 強い打、`x` = 弱い打、`.` = 休み) と重み。どれも最後の打の後に休みを置き、次の拍の頭へ着く
const SHAPES: &[(&str, f64)] = &[("X..x.xX.", 0.4), ("X.xX..X.", 0.35), ("Xx.X..X.", 0.25)];
/// 3 連の格子のセクション (`grid`。euphoric の最後の山) の型。16 分のままではほかのパートとぶつかる
const TRIPLET: &str = "X.xX.x";
/// 弱い打のベロシティ (強い打は既定の 100)
const SOFT: u8 = 78;
/// 刻む小節の打のリリース (秒)。元のリリースは 16 分より長く、休みが埋まる
const RELEASE: f32 = 0.015;

/// 合いの手を `share` の割合で刻む。型は曲に 1 つ。後半の 2 拍に置き、ドラムのフィルか主旋律の返しがその 2 拍にある小節は
/// 前半に置いて譲る。キックのリズム変化があってフィルの無い小節 (合いの手がそのリズムに揃えてある)・1 小節のフィルのある小節は
/// 元の形のまま
pub fn vary(s: &mut Draft, p: &Plan, share: f64) {
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "orch-chop");
    let straight = *rng.weighted(SHAPES);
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
        let step = 2.0 / shape.len() as f64;
        let hits = shape.chars().map(|c| match c {
            '.' => format!(".:{step}b"),
            'x' => format!("[1, 1 5 8 10]:{step}b@{SOFT}"),
            _ => format!("[1, 1 5 8 10]:{step}b"),
        });
        let mut text: Vec<String> = hits.collect();
        text.insert(if front { text.len() } else { 0 }, ".:2".into());
        s.clips.entry(name.clone()).or_insert_with(|| Clip {
            pickup: 0.0,
            notes: Some(NoteSeq::parse(&text.join(" ")).expect("刻みの型")),
            env: None,
            curve: Curve::Lin,
        });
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
    let chops = |p: &&Placement| p.param.is_none() && p.clip.starts_with(PREFIX);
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
