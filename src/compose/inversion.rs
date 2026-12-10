//! 分数コード (転回形): ルート位置のままだとベースが跳ぶところで、コードの 3 度 (5 度・7 度) をベースにして
//! ベースを順次進行 (2 度) か保留にする (IV – I/3 – ii、vi – V/7 – I の前半、IV – I/5 – V など)。
//!
//! 曲の骨格を曖昧にしないよう、セクションの頭・4 小節ブロックの頭 (強拍)・セクションの最後の和音・転調の準備は
//! ルート位置のまま。連続して転回しない。第 2 転回 (5 度のベース) は次の和音がそのベース音をルートにするとき (終止・保留の 6/4)、
//! 7 度のベースは次へ 2 度下がるときだけ。メロディがベース音の半音上 (短 9 度) を鳴らす和音と、長三和音の 3 度の
//! ベースの頭でメロディも 3 度を鳴らす (導音・3 度の重複) 和音は転回しない。
//! コードの構成音は変えないので、メロディ・パッド・アルペジオ (follow: chord) はそのまま。ベース (follow: root) だけが
//! ベース音に移る。頻度はジャンルの文法で変える (docs/harmony.md 12 章)

use super::{BAR, Mel, Part, Plan, Rng, harmony};
use crate::score::{Chord, Genre, Quality};

/// ジャンルごとの (候補ごとの確率, 1 曲の上限, 転回してよいセクション)
fn grammar(g: Genre, part: Part) -> Option<(f64, usize)> {
    use Part::*;
    if matches!(part, Setup | Intro | Outro) {
        return None;
    }
    match g {
        // ベースラインの動き (B メロの下降・カノン型) が定番
        Genre::Eurobeat => Some((0.6, 6)),
        // 三角波のベースが旋律的に動く
        Genre::Chiptune => Some((0.6, 5)),
        Genre::House => Some((0.3, 2)),
        // ドロップはルートのベースで押す (トランス・EDM)
        Genre::Trance if part != Drop => Some((0.3, 2)),
        Genre::Edm if matches!(part, Build | Break | Verse) => Some((0.25, 2)),
        _ => None,
    }
}

/// 進行を書き換える。入れた (小節, コード) を返す
pub(super) fn apply(p: &mut Plan, mel: &Mel, rng: &mut Rng) -> Vec<(u32, String)> {
    let scale = p.scale;
    // (小節 0 始まり, 小節内の番号, 小節内の数, セクション番号)
    let mut slots = vec![];
    for (b, bar) in p.chords.iter().enumerate() {
        let n = bar.split_whitespace().count();
        let Some(si) = p
            .secs
            .iter()
            .position(|s| (s.at as usize - 1..s.end() as usize - 1).contains(&b))
        else {
            continue;
        };
        for k in 0..n {
            slots.push((b, k, n, si));
        }
    }
    let tok = |p: &Plan, (b, k, ..): (usize, usize, usize, usize)| -> String {
        p.chords[b].split_whitespace().nth(k).unwrap().to_string()
    };
    let up = |b: usize| {
        p.modulation
            .map_or(0, |(m, s)| if b + 1 >= m as usize { s } else { 0 })
    };
    // ルート位置のベース (主音の MIDI + 度数どおりの帯)
    let root_bass = |p: &Plan, s| {
        let rc = Chord::parse(&tok(p, s)).unwrap().resolve(scale);
        p.root + up(s.0) + rc.bass_semis(scale)
    };
    // 転調の準備・予兆の小節 (0 始まり) は触らない
    let frozen = |b: usize| {
        p.modulation.is_some_and(|(m, _)| {
            let from = p.fore_from.unwrap_or(m).min(m.saturating_sub(2));
            (from as usize - 1..m as usize).contains(&b)
        })
    };
    let notes: Vec<(i32, i32, i32)> = mel
        .tracks
        .values()
        .flat_map(|t| &t.notes)
        .map(|n| (n.start, n.len, (scale.semis(n.step) + n.acc).rem_euclid(12)))
        .collect();
    // 同じコードが続く slot をまとめる (2 小節ずつの進行は 2 小節を 1 つの和音として転回する)
    let mut runs: Vec<(usize, usize)> = vec![];
    for i in 0..slots.len() {
        match runs.last_mut() {
            Some(r) if slots[r.0].3 == slots[i].3 && tok(p, slots[r.0]) == tok(p, slots[i]) => {
                r.1 = i + 1
            }
            _ => runs.push((i, i + 1)),
        }
    }
    let strong = |p: &Plan, (b, k, _, si): (usize, usize, usize, usize)| {
        k == 0 && (b + 1 - p.secs[si].at as usize) % 4 == 0
    };
    let mut out = vec![];
    let mut used = 0;
    let mut per_sec = std::collections::BTreeMap::new();
    let mut last_inv = usize::MAX;
    for ri in 1..runs.len().saturating_sub(1) {
        let (r, prev, next) = (runs[ri], slots[runs[ri - 1].0], slots[runs[ri + 1].0]);
        let s = slots[r.0];
        let si = s.3;
        let sec = &p.secs[si];
        let Some((prob, cap)) = grammar(p.genre, sec.part) else {
            continue;
        };
        if prev.3 != si
            || next.3 != si
            || (r.0..r.1).any(|i| strong(p, slots[i]) || frozen(slots[i].0))
            || last_inv == ri - 1
            || frozen(next.0)
            || used >= cap
            || per_sec.get(&si).copied().unwrap_or(0) >= 2
        {
            continue;
        }
        let name = tok(p, s);
        let c = Chord::parse(&name).unwrap();
        if c.bass.is_some()
            || !matches!(
                c.quality,
                None | Some(
                    Quality::Seventh
                        | Quality::Maj
                        | Quality::Min
                        | Quality::Maj7
                        | Quality::Min7
                        | Quality::Dom7
                )
            )
            || harmony::is_dim(scale, &name)
            || harmony::is_dim(scale, &tok(p, prev))
            || harmony::is_dim(scale, &tok(p, next))
        {
            continue;
        }
        let rc = c.resolve(scale);
        let (pb, cb, nb) = (root_bass(p, prev), root_bass(p, s), root_bass(p, next));
        if (cb - pb).abs().max((nb - cb).abs()) < 5 {
            continue;
        }
        let key = p.root + up(s.0);
        let span = |(b, k, n, _): (usize, usize, usize, usize)| {
            (
                b as i32 * BAR + k as i32 * BAR / n as i32,
                b as i32 * BAR + (k as i32 + 1) * BAR / n as i32,
            )
        };
        let (t0, t1) = (span(s).0, span(slots[r.1 - 1]).1);
        let mut best: Option<(i32, i32)> = None;
        for j in 1..rc.len {
            let pc = cb + rc.tones[j];
            // 直前のベースに最も近い高さ (レンダラの link_basses と同じ)
            let x = pb + (pc - pb + 6).rem_euclid(12) - 6;
            let (din, dout) = (x - pb, nb - x);
            let ok = din.abs() <= 2
                && dout.abs() <= 2
                && match j {
                    1 => dout != 0,
                    // 第 2 転回は次の和音のルートと同じベース (I/5 → V の終止の 6/4、V → I/5 → V・I → IV/1 → I の保留)
                    2 => dout == 0,
                    _ => matches!(dout, -2 | -1),
                };
            let xpc = (x - key).rem_euclid(12);
            let clash = notes.iter().any(|&(st, len, m)| {
                st < t1
                    && st + len > t0
                    && (m == (xpc + 1) % 12 || (j == 1 && rc.tones[1] == 4 && st == t0 && m == xpc))
            });
            let cost = din.abs() + dout.abs();
            if ok && !clash && best.is_none_or(|(c, _)| cost < c) {
                best = Some((cost, xpc));
            }
        }
        let Some((_, xpc)) = best else {
            continue;
        };
        if !rng.chance(prob) {
            continue;
        }
        let deg = harmony::degree_name(scale, xpc, c.acc < 0);
        let new = format!("{name}/{deg}");
        for &(b, k, ..) in &slots[r.0..r.1] {
            let mut toks: Vec<String> = p.chords[b].split_whitespace().map(String::from).collect();
            toks[k] = new.clone();
            p.chords[b] = toks.join(" ");
        }
        used += 1;
        *per_sec.entry(si).or_insert(0) += 1;
        last_inv = ri;
        out.push((s.0 as u32 + 1, new));
    }
    out
}
