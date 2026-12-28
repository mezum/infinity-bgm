//! 和音の刻みの変化 (docs/backing.md 10 章): ドロップの 8 小節の中で、4 小節目・8 小節目の和音の刻みだけを少し変えて頭へ戻す。
//! ほかの小節は同じ刻みのまま。使う曲・小節・変え方は専用の乱数 (`chord-turn`) で決め、使わない曲は何も変えない

use super::{Builder, Part, Plan, Rng, beat_of, clip_notes, stats};
use crate::score::{NoteSeq, Pitch, Placement, Pos, Token};

/// 変えた小節の clip の名前の頭
pub const TURN: &str = "fill_turn_";

/// 変え方
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Turn {
    /// 後半に 1 打足す (4 拍目の裏。前後が空いていなければ 4 拍目・3 拍目の頭)
    Add,
    /// 最後の 1 打を抜く
    Cut,
    /// 後半の最後の 1 打を 16 分早める
    Push,
    /// 小節の頭を 16 分 2 つにする
    Head,
}

/// ジャンルの表 (`SoundDef::chord_turn`)
#[derive(Debug, Clone, Copy)]
pub struct TurnDef {
    /// 使う曲の割合
    pub share: f64,
    pub track: &'static str,
    /// 4 小節目 / 8 小節目の変え方と重み
    pub bar4: &'static [(Turn, f64)],
    pub bar8: &'static [(Turn, f64)],
}

/// 変える小節 (8 小節の中の番号) と重み。曲ごとに 1 つ
const WHERE: &[(&[u32], f64)] = &[(&[7], 0.4), (&[3], 0.2), (&[3, 7], 0.4)];

/// 1 打: (頭 (16 分), 長さ, 音, 強さ)
type Hit = (i32, f64, Vec<Pitch>, Option<u8>);

/// 強弱の後に掛ける (クリップの写しが増えても揺らぎの乱数がずれない)
pub fn apply(b: &mut Builder, p: &Plan) {
    let Some(d) = p.genre.sound.chord_turn else {
        return;
    };
    let mut rng = Rng::new(p.seed, &format!("chord-turn:{}", p.genre.rng_name()));
    if !rng.chance(d.share) {
        return;
    }
    let at = *rng.weighted(WHERE);
    // 曲で使う変え方の順 (先の変え方が合わない小節は次を試す)
    let mut order = |v: &[(Turn, f64)]| {
        let mut v = v.to_vec();
        let mut out = vec![];
        while !v.is_empty() {
            let w = *rng.weighted(&v);
            v.retain(|x| x.0 != w);
            out.push(w);
        }
        out
    };
    let ways = [(3, order(d.bar4)), (7, order(d.bar8))];
    let mel = melody(b);
    let Some(ti) = b.tracks.iter().position(|t| t.name == d.track) else {
        return;
    };
    for s in p.secs.iter().filter(|s| s.part == Part::Drop) {
        for k in 0..s.bars {
            let bar = s.at + k;
            let Some((_, ways)) = ways.iter().find(|w| w.0 == k % 8 && at.contains(&w.0)) else {
                continue;
            };
            if busy(b, p, bar) {
                continue;
            }
            let found = b.tracks[ti].clips.iter().position(|c| {
                let len = b.clips[&c.clip].body_len() / 4.0;
                c.param.is_none()
                    && c.at.beat == 1.0
                    && (len == 1.0 || len == 2.0)
                    && c.at.bar <= bar
                    && bar < c.at.bar + c.loops * len as u32
            });
            let Some(i) = found else { continue };
            let pl = b.tracks[ti].clips[i].clone();
            let clip = &b.clips[&pl.clip];
            let len = (clip.body_len() / 4.0) as u32;
            let (n, off) = ((bar - pl.at.bar) / len, (bar - pl.at.bar) % len);
            let Some(notes) = clip.notes.as_ref().filter(|_| clip.pickup == 0.0) else {
                continue;
            };
            let fill = b.tracks.iter().any(|t| {
                t.name == "snare" && t.clips.iter().any(|c| c.at.bar == bar && is_fill(&c.clip))
            });
            let t = (bar - off - 1) as f64 * 4.0;
            let fits = ways
                .iter()
                // スネアのフィルがある小節では、後半を混ませない
                .filter(|w| !fill || matches!(w, Turn::Cut | Turn::Head))
                .find_map(|&w| {
                    let (seq, new) = turn(notes, off as i32 * 16, w)?;
                    new.iter()
                        .all(|&(x, rung)| clear(&mel, t + x as f64 / 4.0, rung, w))
                        .then_some((w, seq))
                });
            let Some((way, seq)) = fits else { continue };
            let name = format!("{TURN}{way:?}{off}_{}", pl.clip).to_lowercase();
            let name = b.notes(&name, &seq.to_string());
            let part = |clip: &str, from: u32, loops: u32| Placement {
                clip: clip.into(),
                at: Pos::bar(pl.at.bar + from * len),
                loops,
                ..pl.clone()
            };
            let v = [
                part(&pl.clip, 0, n),
                part(&name, n, 1),
                part(&pl.clip, n + 1, pl.loops - n - 1),
            ];
            b.tracks[ti]
                .clips
                .splice(i..=i, v.into_iter().filter(|c| c.loops > 0));
        }
    }
}

fn is_fill(clip: &str) -> bool {
    clip.starts_with("fill")
}

/// ほかの変化がある小節: キメ・転調の前・句の終わりの返し・展開の直前の変化・ギャップと、ベースと軽いスネア (後半の 1 拍ほど)
/// 以外のフィル
fn busy(b: &Builder, p: &Plan, bar: u32) -> bool {
    let light = |c: &str| super::fills::FILLS.iter().any(|f| f.name == c && !f.heavy);
    p.kime == Some(bar)
        || p.mod_at(bar + 1).is_some()
        || p.replies.contains(&bar)
        || b.tracks.iter().any(|t| {
            t.clips.iter().filter(|c| c.at.bar == bar).any(|c| {
                let c = (c.param.as_deref(), c.clip.as_str());
                match c {
                    (Some(param), _) => param == "input",
                    (_, c) if is_fill(c) => {
                        !(["bass", "sub"].contains(&t.name.as_str()) || light(c))
                    }
                    (_, c) => c.starts_with("acc_") || c.starts_with("gap_"),
                }
            })
        })
}

/// 主旋律のトラックの音の (頭, 終わり) (曲頭からの拍)
fn melody(b: &Builder) -> Vec<(f64, f64)> {
    let mut v = vec![];
    for t in &b.tracks {
        if !t.name.starts_with("lead") && !stats::MELODY_TRACKS.contains(&t.name.as_str()) {
            continue;
        }
        for c in t.clips.iter().filter(|c| c.param.is_none()) {
            let clip = &b.clips[&c.clip];
            for k in 0..c.loops {
                let at = beat_of(c.at) + k as f64 * clip.body_len();
                // タイの続きは頭に数えない
                let (heads, notes) = (clip_notes(clip), clip.notes.as_ref());
                for (i, x) in heads {
                    let toks = notes.iter().flat_map(|n| &n.0).skip(i);
                    let mut len = 0.0;
                    for t in toks {
                        let Token::Note { dur, tie, .. } = t else {
                            break;
                        };
                        len += dur;
                        if !tie {
                            break;
                        }
                    }
                    v.push((at + x, at + x + len));
                }
            }
        }
    }
    v
}

/// 拍 `a` に和音の頭を置いてよいか。主旋律の頭と 16 分だけずれない (頭の 2 つ打ちは、ずれるのが型なので見ない)。
/// 和音が鳴っていなかった所 (`rung` でない) は主旋律の休みか、主旋律の頭と揃う所 (キメと同じ形) だけ (早める音は元から
/// 主旋律と重なっているので見ない)
fn clear(mel: &[(f64, f64)], a: f64, rung: bool, way: Turn) -> bool {
    mel.iter().all(|&(s, e)| {
        let near = ((s - a).abs() - 0.25).abs() < 0.05;
        let apart = (s - a).abs() < 0.05 || s >= a + 0.24 || e <= a + 0.01;
        (way == Turn::Head || !near) && (rung || way == Turn::Push || apart)
    })
}

/// `o` (16 分) から始まる小節の刻みを変える。返すのは新しい列と、足した・動かした音の頭 (と、そこで元から和音が
/// 鳴っていたか)。合わない刻みなら None
fn turn(seq: &NoteSeq, o: i32, way: Turn) -> Option<(NoteSeq, Vec<(i32, bool)>)> {
    let (mut hits, mut pos): (Vec<Hit>, f64) = (vec![], 0.0);
    for t in &seq.0 {
        match t {
            Token::Note {
                pitches,
                dur,
                vel,
                tie,
            } => {
                if *tie || (pos * 4.0).fract() != 0.0 {
                    return None;
                }
                hits.push(((pos * 4.0) as i32, *dur, pitches.clone(), *vel));
                pos += dur;
            }
            Token::Rest { dur } => pos += dur,
            Token::Bar => {}
        }
    }
    let old = hits.clone();
    let rung = |x: i32| {
        old.iter()
            .any(|h| h.0 < x && h.0 as f64 / 4.0 + h.1 > x as f64 / 4.0)
    };
    let on = |hits: &[Hit], x: i32| hits.iter().any(|h| h.0 == x);
    let inside = |h: &&Hit| (o..o + 16).contains(&h.0);
    let last = hits.iter().rposition(|h| (o + 8..o + 16).contains(&h.0));
    let new = match way {
        Turn::Add => {
            let x = [o + 14, o + 12, o + 8]
                .into_iter()
                .find(|x| (x - 1..=x + 1).all(|y| !on(&hits, y)))?;
            let i = hits.iter().rposition(|h| (o..x).contains(&h.0))?;
            let h = hits[i].clone();
            // 伸ばしている音の途中なら、その残りを打ち直す
            let left = h.0 as f64 / 4.0 + h.1 - x as f64 / 4.0;
            let len = if left > 0.0 { left } else { h.1.min(0.5) };
            hits.insert(i + 1, (x, len, h.2, h.3));
            vec![x]
        }
        Turn::Cut => {
            // 2 打以上ある小節だけ。2 拍以上伸ばす音は抜かない (面が半分消える)
            let i = hits.iter().rposition(|h| inside(&h))?;
            if hits.iter().filter(inside).count() < 2 || hits[i].1 >= 2.0 {
                return None;
            }
            hits.remove(i);
            vec![]
        }
        Turn::Push => {
            let x = hits[last?].0 - 1;
            if on(&hits, x) || on(&hits, x - 1) {
                return None;
            }
            hits[last?].0 = x;
            vec![x]
        }
        Turn::Head => {
            if on(&hits, o + 1) || on(&hits, o + 2) {
                return None;
            }
            let i = hits.iter().position(|h| inside(&h))?;
            let h = hits[i].clone();
            if h.0 == o {
                hits[i].1 = 0.25;
                hits.insert(i + 1, (o + 1, (h.1 - 0.25).max(0.25), h.2, h.3));
                vec![o + 1]
            } else {
                let two = [o, o + 1].map(|x| (x, 0.25, h.2.clone(), h.3));
                hits.splice(i..i, two);
                vec![o, o + 1]
            }
        }
    };
    let (mut out, mut cur) = (vec![], 0.0);
    for (i, h) in hits.iter().enumerate() {
        let at = h.0 as f64 / 4.0;
        if at > cur {
            out.push(Token::Rest { dur: at - cur });
        }
        let next = hits.get(i + 1).map_or(pos, |x| x.0 as f64 / 4.0);
        let dur = h.1.min(next - at);
        out.push(Token::Note {
            pitches: h.2.clone(),
            dur,
            vel: h.3,
            tie: false,
        });
        cur = at + dur;
    }
    if pos > cur {
        out.push(Token::Rest { dur: pos - cur });
    }
    Some((
        NoteSeq(out),
        new.into_iter().map(|x| (x, rung(x))).collect(),
    ))
}
