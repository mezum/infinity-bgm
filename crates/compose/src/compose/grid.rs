//! セクション単位のリズムの格子 (docs/genre_character.md 5.1 (3)・5.5 区切り 5)。
//!
//! 作曲と編曲は 16 分の格子のまま行い、編曲の最後 ([`apply`]) で、3 連のセクションに頭のある音を全トラック
//! (ドラム・ベース・コード・アルペジオ・主旋律とその重ね) まとめて 8 分 3 連の格子 (1/3 拍) へ移す。拍の頭は動かさない
//! (強拍・コードの変わり目・キックの 4 つ打ちはそのまま) ので、和声や強拍の判定を 3 連で読み替える必要が無い。
//! 拍の中の 16 分は 1 拍 3 つへ: 8 分の裏は 3 連の 3 つ目 (12/8 のシャッフル)、16 分 1 つ目は 3 連の 2 つ目。
//! 拍に 16 分が 4 つあれば 3 連 3 つにする (流れの音型は音の順を保って並べ直す)

use super::{Builder, Plan, Sec};
use crate::fx::FxSpec;
use crate::score::{NoteSeq, Placement, Token};

/// セクションの格子 ([`super::ArrangeDef::climax_grid`]・[`Sec`] の `grid`)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Grid {
    /// 16 分 (既定)
    #[default]
    Straight,
    /// 8 分 3 連 (1 拍 3 つ)
    Triplet,
}

/// 1 拍の刻み (16 分 = 12、3 連 8 分 = 16、32 分 = 6、64 分 = 3)
const U: i64 = 48;
/// 3 連 8 分
const T: i64 = U / 3;

/// クライマックス (最後のドロップと、続けて置いた直前のドロップ。フェイクドロップは除く) を `g` の格子にする
pub(super) fn mark_climax(secs: &mut [Sec], g: Grid) {
    use super::{Part::Drop, form::Var};
    let drop = |s: &Sec| s.part == Drop && s.var != Var::Fake;
    let Some(last) = secs.iter().rposition(drop) else {
        return;
    };
    let mut first = last;
    while first > 0 && drop(&secs[first - 1]) {
        first -= 1;
    }
    for s in &mut secs[first..=last] {
        s.grid = g;
    }
}

/// 3 連のセクションに頭のある音を 3 連の格子へ移し、テンポ同期のディレイの時間をそのセクションの間 3 連にする
pub(super) fn apply(b: &mut Builder, p: &Plan) {
    let ranges: Vec<(i64, i64)> = p
        .secs
        .iter()
        .filter(|s| s.grid == Grid::Triplet)
        .map(|s| ((s.at as i64 - 1) * 4 * U, (s.end() as i64 - 1) * 4 * U))
        .collect();
    if ranges.is_empty() {
        return;
    }
    for ti in 0..b.tracks.len() {
        let mut out: Vec<Placement> = vec![];
        for pl in std::mem::take(&mut b.tracks[ti].clips) {
            let Some(seq) = b.clips[&pl.clip]
                .notes
                .as_ref()
                .filter(|_| pl.param.is_none())
            else {
                out.push(pl);
                continue;
            };
            let c = &b.clips[&pl.clip];
            let (body, pick) = (units(c.body_len()), units(c.pickup));
            let at = units(super::beat_of(pl.at));
            // 3 連の格子の外 (拍の途中の 16 分など) から始まる clip は、頭を前の 3 連まで休符で伸ばす (音を前へ寄せられるよう。
            // 伸ばした分はアウフタクト)
            let lead = (at - pick).rem_euclid(T);
            let mut seq = seq.clone();
            if lead > 0 {
                seq.0.insert(
                    0,
                    Token::Rest {
                        dur: lead as f64 / U as f64,
                    },
                );
            }
            let pickup = c.pickup + lead as f64 / U as f64;
            let made: Vec<Option<NoteSeq>> = (0..pl.loops as i64)
                .map(|k| remap(&seq, at + k * body - pick - lead, lead, &ranges))
                .collect();
            if made.iter().all(|m| *m == made[0]) {
                let clip = match &made[0] {
                    Some(s) => add_clip(b, &pl.clip, s.clone(), pickup),
                    None => pl.clip.clone(),
                };
                out.push(Placement { clip, ..pl });
                continue;
            }
            // セクションの境目をまたぐ繰り返しは 1 回ずつに割る
            for (k, m) in made.into_iter().enumerate() {
                let clip = match m {
                    Some(s) => add_clip(b, &pl.clip, s, pickup),
                    None => pl.clip.clone(),
                };
                out.push(Placement {
                    clip,
                    at: super::pos(super::beat_of(pl.at) + (k as i64 * body) as f64 / U as f64),
                    loops: 1,
                    ..pl.clone()
                });
            }
        }
        b.tracks[ti].clips = out;
    }
    // テンポ同期のディレイ (付点 8 分・8 分) の反響を 3 連に (3 連 4 分・3 連 8 分)。セクションの後は元の時間へ戻す
    let delays: Vec<(String, f32)> = b
        .tracks
        .iter()
        .filter(|t| t.clips.iter().any(|c| c.param.is_none()))
        .filter_map(|t| {
            t.fx.iter().find_map(|f| match f {
                FxSpec::Delay(d) if (d.time * 3.0).fract().abs() > 1e-3 => {
                    Some((t.name.clone(), d.time))
                }
                _ => None,
            })
        })
        .collect();
    for (name, time) in delays {
        let tri = ((time * 3.0).round() / 3.0).max(1.0 / 3.0);
        for s in p.secs.iter().filter(|s| s.grid == Grid::Triplet) {
            b.hold(&name, "fx.delay.time", s.at, tri);
            if s.end() <= p.bars
                && p.secs
                    .iter()
                    .all(|x| x.at != s.end() || x.grid != Grid::Triplet)
            {
                b.hold(&name, "fx.delay.time", s.end(), time);
            }
        }
    }
}

fn units(beats: f64) -> i64 {
    (beats * U as f64).round() as i64
}

/// `seq` の 3 連の写しを clip に足して名前を返す (同じ中身の写しがあればそれ)
fn add_clip(b: &mut Builder, base: &str, seq: NoteSeq, pickup: f64) -> String {
    let src = b.clips[base].clone();
    for i in 1.. {
        let name = if i == 1 {
            format!("{base}_t3")
        } else {
            format!("{base}_t3_{i}")
        };
        match b.clips.get(&name) {
            Some(c) if c.notes.as_ref() == Some(&seq) && c.pickup == pickup => return name,
            Some(_) => continue,
            None => {
                b.clips.insert(
                    name.clone(),
                    crate::score::Clip {
                        notes: Some(seq),
                        pickup,
                        ..src
                    },
                );
                return name;
            }
        }
    }
    unreachable!()
}

struct Ev {
    on: i64,
    end: i64,
    tok: Token,
    /// 3 連のセクションの中に頭がある
    inside: bool,
}

/// `start` (拍 × U) から鳴らす `seq` のうち、`ranges` の中に頭のある音を 3 連の格子へ移す。移す音が無ければ None。
/// 頭の `lead` は前へ伸ばした休符 (重なりを避けるために音を元の clip の頭より前へは寄せない)
fn remap(seq: &NoteSeq, start: i64, lead: i64, ranges: &[(i64, i64)]) -> Option<NoteSeq> {
    let range = |t: i64| ranges.iter().find(|r| (r.0..r.1).contains(&t)).copied();
    let mut evs: Vec<Ev> = vec![];
    let mut t = start;
    for tok in &seq.0 {
        match tok {
            Token::Bar => {}
            Token::Rest { dur } => t += units(*dur),
            Token::Note { dur, .. } => {
                let d = units(*dur);
                evs.push(Ev {
                    on: t,
                    end: t + d,
                    tok: tok.clone(),
                    inside: range(t).is_some(),
                });
                t += d;
            }
        }
    }
    let total = t;
    if !evs.iter().any(|e| e.inside && e.on % T != 0) {
        return None;
    }
    let orig: Vec<(i64, i64)> = evs.iter().map(|e| (e.on, e.end)).collect();
    // 流れの音型 (1 拍に 16 分が 4 つ並ぶ拍が続く。アルペジオ・16 分のハット) は音の順を保って 3 連に並べ直す
    let stream = |i: usize| {
        let b = orig[i].0.div_euclid(U) * U;
        (0..4).all(|k| {
            orig.iter()
                .any(|&(on, end)| on == b + k * U / 4 && end == on + U / 4)
        })
    };
    // 新しい頭: 拍の中で最も近い 3 連 (等距離の 8 分の裏は後ろ = シャッフル)。拍の終わりに寄る音は次の拍の頭
    let mut new_on: Vec<Option<i64>> = vec![None; evs.len()];
    let mut i = 0;
    while i < evs.len() {
        let e = &evs[i];
        if !e.inside || e.on % T == 0 {
            new_on[i] = Some(e.on);
            i += 1;
            continue;
        }
        let (r0, r1) = range(e.on).unwrap();
        if stream(i) {
            // 流れの拍が続く間を、最初の拍の頭から 3 連で音の順に埋める (1 拍 3 音。余りの最後の音は落とす)
            let b0 = e.on.div_euclid(U) * U;
            let j0 = evs.iter().position(|x| x.on == b0).unwrap();
            let mut j = j0;
            while j < evs.len() && evs[j].inside && stream(j) {
                j += 1;
            }
            let beats = (evs[j - 1].on.div_euclid(U) * U - b0) / U + 1;
            for (m, k) in (j0..j).enumerate() {
                let m = m as i64;
                new_on[k] = (m < 3 * beats).then_some(b0 + m * T);
            }
            i = j;
            continue;
        }
        let b0 = e.on.div_euclid(U) * U;
        let off = e.on - b0;
        let q = (off + T / 2) / T; // 0..=3 (8 分の裏 = 24 → 2)
        new_on[i] = Some((b0 + q * T).clamp(r0, r1 - T));
        i += 1;
    }
    // 重なり: 前の音を 1 つ前の 3 連へ寄せられなければ後の音を落とす (前の音が伸びて埋める)
    let mut last: Option<usize> = None;
    let mut before: Option<i64> = None;
    for i in 0..evs.len() {
        let Some(n) = new_on[i] else { continue };
        if let Some(l) = last
            && new_on[l].unwrap() >= n
        {
            let moved = new_on[l].unwrap() - T;
            if evs[l].inside
                && evs[l].on % T != 0
                && moved < n
                && moved >= start + lead
                && before.is_none_or(|b| moved > b)
            {
                new_on[l] = Some(moved);
            } else {
                new_on[i] = None;
                continue;
            }
        }
        before = last.map(|l| new_on[l].unwrap());
        last = Some(i);
    }
    // 終わり: 次の音に続いていた (レガート) なら次の新しい頭まで、離れていたら 3 連に丸める (最短 3 連 8 分)
    let kept: Vec<usize> = (0..evs.len()).filter(|&i| new_on[i].is_some()).collect();
    let mut toks = vec![];
    let mut cur = start;
    for (k, &i) in kept.iter().enumerate() {
        let on = new_on[i].unwrap();
        let next = kept.get(k + 1).map_or(total, |&j| new_on[j].unwrap());
        let next_orig = evs.get(i + 1).map_or(total, |x| x.on);
        let end = if !evs[i].inside {
            evs[i].end
        } else if evs[i].end >= next_orig {
            next
        } else if range(evs[i].end).is_some() || evs[i].end % U != 0 {
            let b0 = evs[i].end.div_euclid(U) * U;
            (b0 + ((evs[i].end - b0 + T / 2) / T) * T).max(on + T)
        } else {
            evs[i].end
        }
        .min(next)
        .min(total);
        if end <= on {
            continue;
        }
        if on > cur {
            toks.push(Token::Rest {
                dur: (on - cur) as f64 / U as f64,
            });
        }
        let mut tok = evs[i].tok.clone();
        if let Token::Note { dur, .. } = &mut tok {
            *dur = (end - on) as f64 / U as f64;
        }
        toks.push(tok);
        cur = end;
    }
    if total > cur {
        toks.push(Token::Rest {
            dur: (total - cur) as f64 / U as f64,
        });
    }
    Some(NoteSeq(toks))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> String {
        let s = NoteSeq::parse(text).unwrap();
        remap(&s, 0, 0, &[(0, 4 * U)]).map_or("-".into(), |x| x.to_string())
    }

    #[test]
    fn triplet_remap() {
        // 8 分の裏は 3 連の 3 つ目 (シャッフル)、16 分の流れは 1 拍 3 つ、裏の 16 分 2 つは 3 連の 2・3 つ目
        assert_eq!(run("x:4 x x x"), "-");
        assert_eq!(
            run(".:8 x . x . x . x"),
            ".:4t x:8t .:4t x:8t .:4t x:8t .:4t x:8t"
        );
        assert_eq!(
            run("1:16 3 5 8 5 3 1 3 5 8 5 3 1 3 5 8"),
            "1:8t 3 5 8 5 3 1 3 5 8 5 3"
        );
        assert_eq!(
            run(".:16 1@80 1:8@110 .:16 1@80 1:8@110 .:16 1@80 1:8@110 .:16 1@80 1:8@110"),
            ".:8t 1@80 1@110 . 1@80 1@110 . 1@80 1@110 . 1@80 1@110"
        );
        // レガートの 8 分は長短 (2:1)
        assert_eq!(run("1:8 2 3 4 5:2"), "1:4t 2:8t 3:4t 4:8t 5:2");
    }
}
