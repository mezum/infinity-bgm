//! 主題の先取り (食い): 小節の頭の音を 16 分か 8 分早く出して、小節線をまたいで伸ばす (docs/melody.md 6.24)。
//! 使う確率はジャンルの [`super::melody::ThemeDef::ahead`] (曲ごと)。乱数は専用の系列 (`melody-ahead`)。
//!
//! 主題の音が全部決まった後 (仕上げ `tidy` の後) に場所を決め ([`pick`])、ハモリまで付けた後にずらす ([`shift`])。
//! ハモリと頂点の色の音は、ずらす前の位置 = 食った先の小節の和音で選ばれる
use super::Part::{Drop, Quiet};
use super::melody::{BAR, Note, Role, S16, no_worse};
use super::{Chord, HARM_TRACKS, Harm, Mel, Plan, Rng, mixed_seed};
use std::collections::BTreeMap;

/// ずらす音: (トラック, 小節の頭, 早める長さ)
pub type Ahead = Vec<(&'static str, i32, i32)>;

/// 食わせて減ってよい反復の小節の割合 (1 / この数)
const LOST: usize = 16;

/// 食う小節の頭を決める。4 小節ごとに 1 回 (2 小節の型の反復なら 2 小節ごとに 1 回)、セクションの頭から数えて同じ位置の
/// 小節だけにして、同じリズムの小節は全部食わせるか全部やめる (曲の中の反復を保つ)。奇数の小節線だけを使うので、
/// 2 小節ごとに切る clip の境目をまたがない。前の和音と半音でぶつかる音は近くの両方に合う音へ動かし、無ければやめる
pub fn pick(p: &Plan, h: &Harm, mel: &mut Mel) -> Ahead {
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "melody-ahead");
    if p.genre.theme.ahead <= 0.0 || !rng.chance(p.genre.theme.ahead) {
        return vec![];
    }
    // (トラック, セクション内の小節, 小節の頭) と、主題のセクション (トラック, 頭, 小節数)
    let (mut bars, mut secs) = (vec![], vec![]);
    for (&track, mt) in &mel.tracks {
        for s in p.secs.iter().filter(|s| matches!(s.part, Drop | Quiet)) {
            if mt.units.iter().any(|u| u.0 == s.t() && u.2 == "hook") {
                secs.push((track, s.t(), s.bars as i32));
                bars.extend(
                    (1..s.bars as i32)
                        .step_by(2)
                        .filter(|&i| p.mod_at(s.at + i as u32).is_none())
                        .map(|i| (track, i, s.t() + i * BAR)),
                );
            }
        }
    }
    let rhythm = |mel: &Mel, track: &str, t: i32| -> Vec<i32> {
        mel.tracks[track]
            .notes
            .iter()
            .filter(|n| n.role != Role::Pickup && (t - BAR..t + BAR).contains(&n.start))
            .map(|n| n.start - t)
            .collect()
    };
    let was = repeats(mel, &secs, &vec![]);
    // (反復の減り, 4 小節に 1 回からの離れ方, 乱数の順) の一番小さい組を使う
    let mut best: Option<((usize, usize, u64), Ahead, Vec<_>)> = None;
    for at in [&[1, 3][..], &[1], &[3]] {
        let mut groups: BTreeMap<Vec<i32>, Vec<(&'static str, i32)>> = BTreeMap::new();
        for &(track, _, t) in bars.iter().filter(|x| at.contains(&(x.1 % 4))) {
            groups
                .entry(rhythm(mel, track, t))
                .or_default()
                .push((track, t));
        }
        for d in [S16, 2 * S16] {
            let tie = rng.next();
            let (mut ahead, mut notes): (Ahead, Vec<_>) = (vec![], vec![]);
            for g in groups.values() {
                let v: Option<Vec<_>> = g
                    .iter()
                    .map(|&(track, t)| {
                        fit(h, &mel.tracks[track].notes, t, d).map(|(i, n)| (track, i, n))
                    })
                    .collect();
                if let Some(v) = v {
                    ahead.extend(g.iter().map(|&(track, t)| (track, t, d)));
                    notes.extend(v);
                }
            }
            let lost = was.saturating_sub(repeats(mel, &secs, &ahead));
            let key = (lost, bars.len().abs_diff(2 * ahead.len()), tie);
            if !ahead.is_empty() && lost * LOST <= was && best.as_ref().is_none_or(|b| key < b.0) {
                best = Some((key, ahead, notes));
            }
        }
    }
    let Some((_, ahead, notes)) = best else {
        return vec![];
    };
    for (track, i, n) in notes {
        mel.tracks.get_mut(track).unwrap().notes[i] = n;
    }
    ahead
}

/// 主題のセクションの中で、同じリズム (音の頭の位置) の小節がほかにもある小節の数 (`ahead` の音を早めた後)
fn repeats(mel: &Mel, secs: &[(&'static str, i32, i32)], ahead: &Ahead) -> usize {
    let mut n = 0;
    for &(track, at, bars) in secs {
        // 音色替え (`lead_alt`) で半分だけ鳴る曲もあるので、8 小節ごとに数える
        let mut cells = vec![vec![]; bars as usize];
        for x in mel.tracks[track]
            .notes
            .iter()
            .filter(|n| n.role != Role::Pickup)
        {
            let early = ahead.iter().find(|a| (a.0, a.1) == (track, x.start));
            let t = x.start - early.map_or(0, |a| a.2) - at;
            if let Some(c) = cells.get_mut(t.div_euclid(BAR) as usize) {
                c.push(t.rem_euclid(BAR));
            }
        }
        n += (cells.chunks(8))
            .flat_map(|w| w.iter().map(move |c| (w, c)))
            .filter(|(w, c)| !c.is_empty() && w.iter().filter(|x| x == c).count() > 1)
            .count();
    }
    n
}

/// 小節の頭 `t` の音を `d` 早められるなら、その番号と (必要なら高さを直した) 音
fn fit(h: &Harm, line: &[Note], t: i32, d: i32) -> Option<(usize, Note)> {
    let i = line
        .iter()
        .position(|n| n.start == t && n.role != Role::Pickup)?;
    let (q, n) = (*line.get(i.checked_sub(1)?)?, line[i]);
    let fixed = |r: Role| matches!(r, Role::Pickup | Role::Chroma | Role::Repeat);
    if fixed(q.role) || fixed(n.role) || q.start > t - d - S16 || n.len < 2 * S16 {
        return None;
    }
    let near = |a: usize, b: usize| line[a..b.min(line.len())].to_vec();
    let (lo, hi) = (i.saturating_sub(5), i + 6);
    [0, -1, 1, -2, 2].into_iter().find_map(|k| {
        let c = n.step + k;
        let m = Note {
            step: c,
            acc: if k == 0 { n.acc } else { h.alt(t, c) },
            role: if k == 0 { n.role } else { Role::Chord },
            ..n
        };
        let mut v = near(lo, hi);
        v[i - lo] = m;
        let ok = clear(h, &m, t - d)
            && (k == 0 || (h.is_ct(t, c) && c != q.step && no_worse(h, &near(lo, hi), &v)));
        ok.then_some((i, m))
    })
}

/// 音 `n` が `t` の和音の構成音か、構成音と半音でぶつからない
fn clear(h: &Harm, n: &Note, t: i32) -> bool {
    h.alt(t, n.step) == n.acc && (h.is_ct(t, n.step) || !h.rubs(t, n.step))
}

/// 決めた場所の音を早める。リードに重ねたハモリも揃える ([`under`]。合う音が無いハモリはその音だけ外す)。
/// 頂点の色の音に変わって前の和音とぶつかるようになった音は動かさない
pub fn shift(p: &Plan, h: &Harm, mel: &mut Mel, ahead: &Ahead) {
    let on = |n: &Note, t: i32| n.start == t && n.role != Role::Pickup;
    for &(track, t, d) in ahead {
        let notes = &mel.tracks[track].notes;
        let Some(&top) = notes.iter().find(|n| on(n, t)) else {
            continue;
        };
        if !clear(h, &top, t - d) {
            continue;
        }
        let harm = HARM_TRACKS.iter().filter(|_| track == "lead");
        for name in std::iter::once(&track).chain(harm) {
            let Some(mt) = mel.tracks.get_mut(name) else {
                continue;
            };
            mt.notes.retain_mut(|n| {
                if on(n, t) {
                    if *name != track {
                        let Some(step) = under(p, h, &top, n, t - d) else {
                            return false;
                        };
                        (n.step, n.acc) = (step, h.alt(t, step));
                    }
                    (n.start, n.len) = (t - d, n.len + d);
                } else if n.start < t - d && n.end() > t - d && n.end() <= t {
                    n.len = t - d - n.start;
                }
                true
            });
        }
    }
}

/// 早めた主旋律 `top` に揃えるハモリの段: 元の `n` の近くで、早めた位置 `s` と元の位置の両方の和音の構成音 (分数コードの
/// ベース音は除く) で、主旋律の 3・4・7・8・9・12 半音下
fn under(p: &Plan, h: &Harm, top: &Note, n: &Note, s: i32) -> Option<i32> {
    let toks: Vec<&str> = p.chords[(s / BAR) as usize].split_whitespace().collect();
    let k = (s % BAR) as usize * toks.len() / BAR as usize;
    let bass = Chord::parse(toks[k])
        .ok()
        .and_then(|c| c.bass)
        .map(|(d, a)| (p.scale.semis(d - 1) + a).rem_euclid(12));
    let pitch = |step: i32, acc: i32| p.scale.semis(step) + acc;
    [0, -1, 1, -2, 2]
        .into_iter()
        .map(|k| n.step + k)
        .find(|&c| {
            let acc = h.alt(n.start, c);
            h.is_ct(s, c)
                && h.is_ct(n.start, c)
                && h.alt(s, c) == acc
                && !h.rubs(s, c)
                && bass != Some(pitch(c, acc).rem_euclid(12))
                && [3, 4, 7, 8, 9, 12].contains(&(pitch(top.step, top.acc) - pitch(c, acc)))
        })
}
