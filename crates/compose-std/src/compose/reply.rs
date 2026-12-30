//! 主題の句の終わりを空けて、別の楽器が短く返す (掛け合い。docs/melody.md 6.26)。
//! 使う確率と返す楽器はジャンルの [`super::melody::ThemeDef::reply`]・[`super::melody::ThemeDef::reply_by`]。
//! 乱数は専用の系列 (`melody-reply`)。
//!
//! 場所は編曲の前に決め ([`pick`])、主旋律を切るのは伴奏が見る写しと、頂点の色の音・ハモリまで付けた後の主旋律
//! ([`cut`])、返しを置くのは旋律を置いた後 ([`place`])、主旋律が抜けたドロップの返しを外すのは編曲の最後 ([`prune`])
use super::Part::Drop;
use super::builder::clip_notes;
use super::form::Var;
use super::melody::{BAR, Note, Role, S16};
use super::{Builder, Harm, Mel, Plan, Rng, beat_of, mixed_seed};
use crate::score::{Clip, Curve, Follow, Placement, Pos};

/// 返しの clip の名前の頭
pub const REPLY: &str = "fill_reply";
/// 返す句末 (16 小節の中の小節の番号) の組と重み。曲ごとに 1 つ
const WHERE: &[(&[u32], f64)] = &[(&[3, 11], 0.4), (&[7], 0.25), (&[3, 7, 11], 0.35)];
/// 決めた句末で実際に返す確率 (句ごと)
const EACH: f64 = 0.85;
/// 返しのリズム (3 拍目から。最後の音は小節の終わりの 16 分前まで) と、高さの動き (コードトーンの上下)
const SHAPES: &[(&[i32], &[i32])] = &[
    (&[0, 2, 4, 6], &[0, -1, -1, -1]),
    (&[0, 3, 6], &[0, -1, -1]),
    (&[2, 4, 6], &[0, -1, 1]),
    (&[0, 2, 3, 6], &[0, 0, -1, -1]),
    (&[2, 3, 4], &[0, 1, -1]),
];

/// 返す所
pub struct Reply {
    pub bar: u32,
    /// 返しの前の主旋律の最後の音の段
    last: i32,
    /// 主題の最低音の段
    low: i32,
}

/// 返す句末 (16 小節の中の小節の番号) の組を曲ごとに引く (返さない曲は空)。返す楽器が無いジャンルでも同じように引く。続きの乱数も返す
pub fn ends(p: &Plan) -> (Rng, &'static [u32]) {
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "melody-reply");
    let p = p.genre.theme.reply;
    let at = if p > 0.0 && rng.chance(p) {
        *rng.weighted(WHERE)
    } else {
        &[]
    };
    (rng, at)
}

/// 返す句末 (4 小節ごと) を決める。3 拍目以降に主旋律の音の頭がある句末 (アウフタクトを含む)・セクションの最後の小節・
/// キメ・転調の前・ギャップは選ばない
pub fn pick(p: &Plan, mel: &Mel) -> Vec<Reply> {
    let (mut rng, at) = ends(p);
    if at.is_empty() || p.genre.theme.reply_by.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    for s in p.secs.iter().filter(|s| s.part == Drop) {
        for b in (3..s.bars).step_by(4) {
            let go = rng.chance(EACH);
            let bar = s.at + b;
            if !go
                || !at.contains(&(b % 16))
                || bar + 1 == s.end()
                || p.kime == Some(bar)
                || p.mod_at(bar + 1).is_some()
                || matches!(s.var, Var::Gap(_)) && bar + 2 >= s.end()
            {
                continue;
            }
            let t = (bar as i32 - 1) * BAR;
            let (cut, end) = (t + 8 * S16, t + BAR);
            // この小節で主題を鳴らすトラックが 1 つだけで、ほかの旋律が重ならない
            let mut on = mel
                .tracks
                .values()
                .filter(|mt| mt.notes.iter().any(|n| n.start < end && n.end() > t));
            let (Some(mt), None) = (on.next(), on.next()) else {
                continue;
            };
            if mt.notes.iter().any(|n| (cut..end).contains(&n.start)) {
                continue;
            }
            let low = mt.notes.iter().map(|n| n.step).min().unwrap();
            let Some(n) = mt
                .notes
                .iter()
                .filter(|n| n.start < cut)
                .max_by_key(|n| n.start)
            else {
                continue;
            };
            // 音が 8 分より短くなるなら切らない
            if n.start < t || n.start > cut - 2 * S16 {
                continue;
            }
            out.push(Reply {
                bar,
                last: n.step,
                low,
            });
        }
    }
    out
}

/// 返す句末の主旋律 (ハモリも) を、3 拍目の頭で切る。その後に音の頭がある所 (頂点の色の音に割った音) は返すのをやめる
pub fn cut(mel: &mut Mel, replies: &mut Vec<Reply>) {
    replies.retain(|r| {
        let cut = (r.bar as i32 - 1) * BAR + 8 * S16;
        let mut notes = mel.tracks.values().flat_map(|mt| &mt.notes);
        if notes.any(|n| (cut..cut + 8 * S16).contains(&n.start)) {
            return false;
        }
        for n in mel.tracks.values_mut().flat_map(|mt| &mut mt.notes) {
            if n.start < cut && n.end() > cut {
                n.len = cut - n.start;
            }
        }
        true
    });
}

/// 空けた所に、別の楽器の短い返しを置く。高さは主旋律の最後の音から下のコードトーン (主題の音域の中)。その楽器が
/// 和音などを鳴らしていれば、返す間は休ませる
pub fn place(b: &mut Builder, p: &Plan, h: &Harm, replies: &[Reply]) {
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "melody-reply-by");
    // その曲で元から鳴っている楽器だけ (使っていないトラックを鳴らすと、曲の残響の本数が増える)
    let used = |name: &str| {
        (b.tracks.iter()).any(|t| t.name == name && t.clips.iter().any(|c| c.param.is_none()))
    };
    let by: Vec<((&str, u8), f64)> = (p.genre.theme.reply_by.iter())
        .filter(|x| used(x.0))
        .map(|x| ((x.0, x.2), x.1))
        .collect();
    if replies.is_empty() || by.is_empty() {
        return;
    }
    let (track, soft) = *rng.weighted(&by);
    // 曲で使う形は 2 つまで
    let two = [*rng.pick(SHAPES), *rng.pick(SHAPES)];
    let mut spans = vec![];
    for (k, r) in replies.iter().enumerate() {
        let (on, moves) = two[k % 2];
        let t = (r.bar as i32 - 1) * BAR + 8 * S16;
        // 主旋律の最後の音より下から。主題の最低音より下へ出るなら、入る高さを上げる
        let line = (-1..8).find_map(|up| {
            let mut step = r.last + up;
            let mut v: Vec<Note> = vec![];
            for (i, (&s, &m)) in on.iter().zip(moves).enumerate() {
                let s = t + s * S16;
                let ct = |x: &i32| h.is_ct(s, *x);
                step = match m {
                    _ if i == 0 => step,
                    0 => step,
                    m => (1..5).map(|d| step + m * d).find(ct)?,
                };
                if !ct(&step) || step < r.low {
                    return None;
                }
                let next = on.get(i + 1).map_or(on[i] + 2, |x| *x);
                v.push(Note {
                    start: s,
                    len: (next - on[i]).min(2) * S16,
                    step,
                    acc: h.alt(s, step),
                    role: Role::Chord,
                    fig: super::melody::Figure::Line,
                });
            }
            Some(v)
        });
        let Some(line) = line else {
            continue;
        };
        let bar = (r.bar as i32 - 1) * BAR;
        let rel = super::melody::shift(&line, -bar, 0);
        let mut seq = super::melody::to_seq(0, &rel, BAR);
        for x in &mut seq.0 {
            if let crate::score::Token::Note { vel, .. } = x {
                *vel = Some(soft);
            }
        }
        let same = (b.clips.iter())
            .find(|(n, c)| n.starts_with(REPLY) && c.notes.as_ref() == Some(&seq))
            .map(|x| x.0.clone());
        let clip = same.unwrap_or_else(|| {
            let name = format!("{REPLY}{}", k + 1);
            b.clips.insert(
                name.clone(),
                Clip {
                    pickup: 0.0,
                    notes: Some(seq),
                    env: None,
                    curve: Curve::Lin,
                },
            );
            name
        });
        spans.push(r.bar as f64 * 4.0 - 2.0);
        b.place(
            track,
            Placement {
                clip,
                at: Pos::bar(r.bar),
                loops: 1,
                transpose: 0,
                octave: p.lead_oct,
                follow: Follow::None,
                param: None,
                ahead: 0.0,
            },
        );
    }
    b.rest_at(
        track,
        |c| c.clip.starts_with(REPLY),
        |t| {
            spans
                .iter()
                .any(|a| (*a - 1e-6..a + 2.0 - 1e-6).contains(&t))
        },
    );
    // 全部休んだ配置 (和音の食いなど) は外す
    let clips = &b.clips;
    let t = b.tracks.iter_mut().find(|t| t.name == track).unwrap();
    t.clips
        .retain(|c| c.param.is_some() || !clip_notes(&clips[&c.clip]).is_empty());
}

/// 直前の 2 小節で主旋律が鳴らない返しを外す (雛形やジャンルの編曲が、ドロップの主旋律を抜いた所)
pub fn prune(b: &mut Builder) {
    let mut heads: Vec<f64> = vec![];
    for t in b.tracks.iter().filter(|t| t.name.starts_with("lead")) {
        for c in t.clips.iter().filter(|c| c.param.is_none()) {
            let clip = &b.clips[&c.clip];
            for k in 0..c.loops {
                let at = beat_of(c.at) + k as f64 * clip.body_len();
                heads.extend(clip_notes(clip).iter().map(|x| at + x.1));
            }
        }
    }
    for t in &mut b.tracks {
        t.clips.retain(|c| {
            let a = beat_of(c.at);
            !c.clip.starts_with(REPLY) || heads.iter().any(|x| (a - 4.0..a + 2.0).contains(x))
        });
    }
}
