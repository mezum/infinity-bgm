//! 区切りの前と曲の山で、主旋律を高い方へ最大 1 オクターブ広げる (docs/melody.md 6.30)。フレーズを丸ごと移すのではなく、頂点の音へ
//! 向かって少しずつ大きく持ち上げ、頂点の後は戻す。リズムは変えない。乱数は専用の系列 (`melody-lift`)
use super::form::Var;
use super::melody::{self, BAR, Note, Role, S16};
use super::{Harm, Mel, Part, Plan, ROLL_TRACKS, Rng, Sec, mel_pitch, mixed_seed};
use crate::score::SectionKind;

fn last_drop(p: &Plan) -> Option<&Sec> {
    p.secs.iter().rfind(|s| s.kind() == SectionKind::Drop)
}

fn span(s: &Sec) -> std::ops::Range<i32> {
    s.t()..s.t() + s.bars as i32 * BAR
}

/// 範囲の主旋律の (最低音, 最高音)
fn reach(p: &Plan, mel: &Mel, on: impl Fn(i32) -> bool) -> (i32, i32) {
    (mel.tracks.values())
        .flat_map(|mt| mt.notes.iter().map(move |n| (mt, n)))
        .filter(|(_, n)| on(n.start))
        .map(|(mt, n)| mel_pitch(p, mt, n))
        .fold((i32::MAX, i32::MIN), |(a, b), v| (a.min(v), b.max(v)))
}

/// 山: 最後のドロップの最後の 8 小節の、5〜7 小節目のどれかの一番長い音を頂点にして、曲の最高音にする。前の 1〜2 小節で上り、
/// 後の 1 小節で戻る。最後のドロップで登る曲 ([`super::climb_last_drop`]) は呼ばない
pub fn peak(p: &Plan, h: &Harm, mel: &mut Mel) {
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "melody-lift");
    let on = rng.chance(p.genre.theme.lift_peak);
    let (bar, up) = (rng.range(4, 6), rng.range(1, 2));
    let Some(s) = last_drop(p).filter(|_| on) else {
        return;
    };
    let ph = span(s).end - 8 * BAR;
    // 引いた小節で届かなければ、ほかの小節も試す
    for b in [bar, 4 + (bar - 3) % 3, 4 + (bar - 2) % 3] {
        let t = ph + b * BAR;
        // 頂点の候補: その小節の長い音から (同じ長さなら前から)
        let mut tops: Vec<(i32, i32)> = (mel.tracks.get("lead").iter())
            .flat_map(|mt| &mt.notes)
            .filter(|n| n.role != Role::Pickup && (t..t + BAR).contains(&n.start))
            .map(|n| (-n.len, n.start))
            .collect();
        tops.sort();
        let tops: Vec<i32> = tops.iter().map(|x| x.1).collect();
        let win = t - 2 * BAR..(t + 2 * BAR).min(ph + 7 * BAR);
        let rest = reach(p, mel, |x| !win.contains(&x)).1;
        if rise(p, h, mel, s, "lead", (up, &tops, win.end), rest + 1, 96) {
            return;
        }
    }
}

/// 区切りの前: セクションの最後の 1〜2 小節で、最後の小節の頭か最後の音へ上がる。最後のドロップより高くはしない。
/// 触らない所: イントロ・アウトロとその前、最後のドロップ、語尾の飾りが上がるジャンルのドロップ、フェイクドロップ、
/// 次がその断片を詰めるロールのビルド (上げる前の音で作ってある)
pub fn edges(p: &Plan, h: &Harm, mel: &mut Mel) {
    let th = &p.genre.theme;
    if th.lift_edge <= 0.0 {
        return;
    }
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "melody-lift-edge");
    let Some(last) = last_drop(p).map(|s| s.at) else {
        return;
    };
    let cap = reach(p, mel, |x| {
        (p.secs.iter()).any(|s| s.at == last && span(s).contains(&x))
    })
    .1;
    for w in p.secs.windows(2) {
        let (s, next) = (&w[0], &w[1]);
        let on = rng.chance(th.lift_edge);
        let (up, end_top) = (rng.range(1, 2), rng.chance(0.5));
        let rolled = ROLL_TRACKS.iter().any(|r| {
            (mel.tracks.get(r.0))
                .is_some_and(|mt| mt.notes.iter().any(|n| span(next).contains(&n.start)))
        });
        if !on
            || s.at == last
            || matches!(s.part, Part::Setup | Part::Intro | Part::Outro)
            || next.part == Part::Outro
            || (s.part == Part::Drop && (th.flourish > 0.0 || s.var == Var::Fake))
            || rolled
        {
            continue;
        }
        let end = span(s).end;
        let main = |t: &&&'static str| {
            mel.tracks.get(**t).map_or(0, |mt| {
                (mt.notes.iter())
                    .filter(|n| n.role != Role::Pickup && span(s).contains(&n.start))
                    .count()
            })
        };
        let Some(&track) = ["lead", "vox", "keys"].iter().max_by_key(main) else {
            continue;
        };
        let notes = mel.tracks.get(track).map_or(&[][..], |mt| &mt.notes);
        let tail = |n: &&Note| n.role != Role::Pickup && (end - BAR..end).contains(&n.start);
        let tail: Vec<i32> = notes.iter().filter(tail).map(|n| n.start).collect();
        let (Some(&a), Some(&b)) = (tail.iter().min(), tail.iter().max()) else {
            continue;
        };
        let tops = if end_top { [b, a] } else { [a, b] };
        let old = reach(p, mel, |x| (end - 2 * BAR..end).contains(&x)).1;
        rise(
            p,
            h,
            mel,
            s,
            track,
            (up, &tops, end),
            old + 2,
            cap + p.root - 1,
        );
    }
}

/// セクション `s` の、頂点の候補 `tops` の 1〜2 小節前 (`up` 小節前を先に試す) から `end` までの音を、頂点へ向かって最大 7 段持ち上げる
/// (頂点から離れた音ほど少なく)。1・3 拍目の頭と 4 分以上の音はコードトーンへ寄せ、頂点以外は頂点より下に抑えて、仕上げ (`tidy`) を
/// 掛ける。次をどれも満たす一番大きい幅を使い、無ければ元のまま:
/// リズムと前後の音が仕上げの後も変わらない、頂点が範囲でただ 1 つの最高音で `floor` 以上、MIDI `cap` と音域 (`Style::hi` + 7 段・セクション内 2 オクターブ)
/// の中、5 段以上の跳躍・同じ高さの反復・1・3 拍目の頭と 4 分以上のコードトーンでない音が増えない、次の主旋律の音 (ほかの
/// トラックも) まで 1 オクターブ以内
#[allow(clippy::too_many_arguments)]
fn rise(
    p: &Plan,
    h: &Harm,
    mel: &mut Mel,
    s: &Sec,
    track: &'static str,
    (up, tops, end): (i32, &[i32], i32),
    floor: i32,
    cap: i32,
) -> bool {
    let sec = span(s);
    let low = reach(p, mel, |x| sec.contains(&x)).0;
    let next = (mel.tracks.values())
        .flat_map(|mt| mt.notes.iter().map(move |n| (mt, n)))
        .filter(|(_, n)| n.start >= end)
        .min_by_key(|(_, n)| n.start)
        .map(|(mt, n)| mel_pitch(p, mt, n));
    let mt = mel.tracks.get_mut(track).unwrap();
    mt.notes.sort_by_key(|n| n.start);
    let line: Vec<Note> = (mt.notes.iter())
        .filter(|n| (sec.start - BAR..sec.end + 2 * BAR).contains(&n.start))
        .copied()
        .collect();
    let own = |v: &[Note]| -> Vec<Note> {
        (v.iter())
            .filter(|n| sec.contains(&n.start))
            .copied()
            .collect()
    };
    let loud = |n: &Note| n.start % (8 * S16) == 0 || n.len >= 4 * S16;
    let off = |v: &[Note]| {
        (v.iter())
            .filter(|n| loud(n) && !h.is_ct(n.start, n.step))
            .count()
    };
    let same = |v: &[Note]| v.windows(2).filter(|w| w[0].step == w[1].step).count();
    // 仕上げの後のリズム (音の頭と長さ)
    let done = |v: &[Note]| {
        let mut v = v.to_vec();
        melody::tidy(h, &mut v);
        v
    };
    let rhythm = |v: &[Note]| v.iter().map(|n| (n.start, n.len)).collect::<Vec<_>>();
    let was = done(&line);
    let ct = |t: i32, from: i32, by: &[i32]| by.iter().map(|k| from + k).find(|&c| h.is_ct(t, c));
    let tries = (2..=7).rev().flat_map(|d| {
        [up, 3 - up]
            .into_iter()
            .flat_map(move |u| tops.iter().map(move |&t| (d, u, t)))
    });
    for (d, up, top) in tries {
        // 頂点の前の小節の頭から (`up` = 2 ならもう 1 小節前から)。小節の途中の頂点は、その小節の頭から数える
        let from = (top - 1).div_euclid(BAR) * BAR - (up - 1) * BAR;
        let inside =
            |n: &Note| (from.max(sec.start)..end).contains(&n.start) && n.role != Role::Pickup;
        let Some(apex) = line.iter().find(|n| n.start == top) else {
            continue;
        };
        let Some(peak) = ct(top, apex.step + d, &[0, -1]) else {
            continue;
        };
        let before = (line.iter().rfind(|n| n.start < from)).map_or(from - BAR, |n| n.start);
        let mut new = line.clone();
        for i in 0..new.len() {
            let n = line[i];
            if !inside(&n) {
                continue;
            }
            let w = if n.start <= top {
                (n.start - before) as f64 / (top - before) as f64
            } else {
                (end - n.start) as f64 / (end - top) as f64
            };
            let to = n.step + ((peak - apex.step) as f64 * w).round() as i32;
            // 前の音との上下を保つ (元が違う高さなら、同じ高さにしない)
            let was = i.checked_sub(1).map(|k| (line[k].step, new[k].step));
            let ok = |c: i32| {
                c < peak && was.is_none_or(|(a, b)| (n.step - a).signum() == (c - b).signum())
            };
            let near = [0, -1, 1, -2, 2].map(|k| to + k);
            let step = if n.start == top {
                Some(peak)
            } else if loud(&n) {
                let ct = |c: &i32| *c < peak && h.is_ct(n.start, *c);
                let mut both = near.into_iter().filter(ct);
                both.clone().find(|&c| ok(c)).or_else(|| both.next())
            } else {
                near.into_iter().find(|&c| ok(c))
            };
            let m = &mut new[i];
            m.step = step.unwrap_or(to.min(peak - 1));
            m.acc = h.alt(m.start, m.step);
            if h.is_ct(m.start, m.step) {
                m.role = Role::Chord;
            }
        }
        let fixed = done(&new);
        // 仕上げが前後のセクションの音を動かすようになるのも避ける (跳躍の後の反行を次の頭に求める)
        let moved = |(a, b): (&Note, &Note)| !inside(a) && a.step != b.step;
        if rhythm(&fixed) != rhythm(&was) || fixed.iter().zip(&was).any(moved) {
            continue;
        }
        for n in new.iter_mut().filter(|n| inside(n)) {
            if let Some(m) = fixed.iter().find(|m| m.start == n.start) {
                (n.step, n.acc, n.role) = (m.step, m.acc, m.role);
            }
        }
        let pitch = |n: &Note| mel_pitch(p, mt, n);
        let high = pitch(new.iter().find(|n| n.start == top).unwrap());
        let ok = high >= floor
            && p.root + high <= cap.min(96)
            && high - low <= 24
            && peak <= p.genre.theme.style.hi + 7
            && (new
                .iter()
                .filter(|n| ((top / BAR - 2) * BAR..end).contains(&n.start)))
            .all(|n| n.start == top || pitch(n) < high)
            && new.iter().zip(&line).all(|(n, o)| n.step - o.step <= 7)
            && off(&new) <= off(&line)
            && same(&new) <= same(&line)
            && melody::no_worse(h, &own(&line), &own(&new))
            && (end < sec.end
                || next.is_none_or(|x| {
                    let l = new.iter().rfind(|n| inside(n));
                    l.is_none_or(|n| (x - pitch(n)).abs() <= 12)
                }));
        if ok {
            for n in mt.notes.iter_mut().filter(|n| inside(n)) {
                *n = *new.iter().find(|m| m.start == n.start).unwrap();
            }
            return true;
        }
    }
    false
}
