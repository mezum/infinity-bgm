//! 分数コード (転回形): ルート位置のままだとベースが跳ぶところで、コードの 3 度 (5 度・7 度) をベースにして
//! ベースを順次進行 (2 度) か保留にする (IV – I/3 – ii、vi – V/7 – I の前半、IV – I/5 – V など)。
//!
//! 曲の骨格を曖昧にしないよう、セクションの頭・4 小節ブロックの頭 (強拍)・セクションの最後の和音・転調の準備は
//! ルート位置のまま。連続して転回しない。第 2 転回 (5 度のベース) は次の和音がそのベース音をルートにするとき (終止・保留の 6/4)、
//! 7 度のベースは次へ 2 度下がるときだけ。メロディがベース音の半音上 (短 9 度) を鳴らす和音と、長三和音の 3 度の
//! ベースの頭でメロディも 3 度を鳴らす (導音・3 度の重複) 和音は転回しない。
//! コードの構成音は変えないので、メロディ・パッド・アルペジオ (follow: chord) はそのまま。ベース (follow: root) だけが
//! ベース音に移る。頻度はジャンルの文法で変える (docs/harmony.md 12 章)
//!
//! ルート位置のベースも直前のベース音に最も近いオクターブに置く (`bass_line`。譜面にはコードのオクターブ記号 `6,` で書く。
//! docs/harmony.md 12.6)。セクションの頭は度数どおりの帯 (主音から上の 1 オクターブ) に戻し、音域の帯 `BAND` を出るときは折り返す

use super::{BAR, Mel, Part, Plan, Rng, S16, harmony};
use crate::GenreDef;
use crate::score::{Chord, Quality};

/// ルート位置のベースを置ける高さ (主音の MIDI + 半音。follow: root のトラックの octave を含まない。ベースは -2 で
/// G1〜F3、チップチューンの三角波は -1 で G2〜F4)。度数どおりの帯 (A3〜G#4 の主音から上の 1 オクターブ = 57〜79) を
/// 2 半音下げた下限 (サブベースが 49 Hz まで) と、2 半音下げた上限 (ベースが濁らない高さ)
pub(super) const BAND: (i32, i32) = (57, 77);

/// 隣り合うベース音の動きの重さ (同音・順次 < 3 度 < 4 度 ≪ 4 度超)。4 度超は 4 小節ブロックの頭 (フレーズの切れ目) なら 3/4 (4 度 2 つより重いまま)
fn leap_cost(d: i32, phrase: bool) -> f64 {
    let c = match d.abs() {
        0 => 0.0,
        1..=2 => 1.0,
        3..=4 => 2.0,
        5 => 3.0,
        6..=7 => 10.0,
        _ => 16.0,
    };
    if phrase && d.abs() > 5 { c * 0.75 } else { c }
}

/// 小節ごと・コードごとの (ベース音の高さ, ルート位置のオクターブ記号)。高さは主音の MIDI + 半音 (トラックの octave を含まない)。
/// - 曲の最初・セクションの頭・セットアップ: 度数どおりの帯 (従来の高さ。setup のベース・DJ の繋ぎと揃う)
/// - 分数コード: 直前のベース音に最も近いオクターブ (同じ距離なら下。レンダラの `link_basses` と同じ)。記号は 0
/// - ほかのルート位置: `BAND` の中のオクターブから、曲全体で動きの重さ (`leap_cost`。度数どおりの帯から動かすと
///   0.5 足す) の和が最小になるものを選ぶ (ビタビ。直前に寄せるのが基本で、進行が 1 周ごとに上がっていく
///   (I – IV – V – I) ときの折り返しは、フレーズの切れ目と、次のセクションの頭へ向かうところに寄る)
pub(super) fn bass_line(p: &Plan) -> Vec<Vec<(i32, i32)>> {
    // (小節, 度数どおりの高さ, 分数コードか, 頭か, ブロックの頭か)
    let mut slots = vec![];
    for (b, bar) in p.chords.iter().enumerate() {
        let tonic = p.root + p.key_off(b as u32 + 1);
        let sec = p
            .secs
            .iter()
            .find(|s| (s.at as usize..s.end() as usize).contains(&(b + 1)));
        for (k, tok) in bar.split_whitespace().enumerate() {
            let rc = Chord::parse(tok).unwrap().resolve(p.scale);
            let head = slots.is_empty()
                || sec.is_none_or(|s| s.part == Part::Setup || (k == 0 && s.at as usize == b + 1));
            let phrase = k == 0 && sec.is_some_and(|s| (b + 1 - s.at as usize).is_multiple_of(4));
            slots.push((
                b,
                tonic + rc.bass_semis(p.scale),
                rc.bass.is_some(),
                head,
                phrase,
            ));
        }
    }
    let near = |q: i32, d: i32| q + (d - q + 6).rem_euclid(12) - 6;
    // 候補ごとの (高さ, 累積の重さ, 前の候補)
    let mut lattice: Vec<Vec<(i32, f64, usize)>> = vec![];
    for (i, &(_, d, slash, head, phrase)) in slots.iter().enumerate() {
        let prev = lattice.last();
        let cands: Vec<(i32, f64, usize)> = match prev {
            // 分数コードは前の候補ごとに高さが決まる
            Some(pv) if slash => pv
                .iter()
                .enumerate()
                .map(|(j, &(q, c, _))| {
                    let x = near(q, d);
                    (x, c + leap_cost(x - q, phrase), j)
                })
                .collect(),
            _ => {
                let xs: Vec<i32> = if head || i == 0 {
                    vec![d]
                } else {
                    (BAND.0..=BAND.1)
                        .filter(|x| (x - d).rem_euclid(12) == 0)
                        .collect()
                };
                xs.into_iter()
                    .map(|x| match prev {
                        None => (x, 0.0, 0),
                        Some(pv) => pv
                            .iter()
                            .enumerate()
                            .map(|(j, &(q, c, _))| {
                                // 度数どおりの帯から動かす分を少し重くする (同じ重さなら従来の高さ)。
                                // 分数コード (転回形・ペダル) の次は順次か保留で抜ける
                                let shift = if x == d { 0.0 } else { 0.5 };
                                let out = if slots[i - 1].2 && (x - q).abs() > 2 {
                                    50.0
                                } else {
                                    0.0
                                };
                                (x, c + leap_cost(x - q, phrase) + shift + out, j)
                            })
                            .fold((x, f64::MAX, 0), |a, b| if b.1 < a.1 { b } else { a }),
                    })
                    .collect()
            }
        };
        lattice.push(cands);
    }
    // 最小の重さの経路を後ろから辿る (同じ重さなら低い方)
    let mut xs = vec![0; slots.len()];
    if let Some(last) = lattice.last() {
        let mut j = (0..last.len()).fold(0, |a, b| if last[b].1 < last[a].1 { b } else { a });
        for i in (0..slots.len()).rev() {
            xs[i] = lattice[i][j].0;
            j = lattice[i][j].2;
        }
    }
    let mut out: Vec<Vec<(i32, i32)>> = vec![vec![]; p.chords.len()];
    for (&(b, d, slash, ..), x) in slots.iter().zip(xs) {
        out[b].push((x, if slash { 0 } else { (x - d) / 12 }));
    }
    out
}

/// ジャンルごとの転回形の文法 ([`super::harmony::HarmonyDef::inversion`])
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Inversion {
    /// 候補ごとの確率
    pub(crate) p: f64,
    /// 1 曲の上限
    pub(crate) cap: usize,
    /// 使うパート (空 = セットアップ・イントロ・アウトロ以外のすべて)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub(crate) only: &'static [Part],
    /// 使わないパート
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub(crate) skip: &'static [Part],
}

/// (候補ごとの確率, 1 曲の上限)。転回してよくないセクションは None
fn grammar(g: &'static GenreDef, part: Part) -> Option<(f64, usize)> {
    use Part::*;
    if matches!(part, Setup | Intro | Outro) {
        return None;
    }
    let x = g.harmony.inversion.as_ref()?;
    if (!x.only.is_empty() && !x.only.contains(&part)) || x.skip.contains(&part) {
        return None;
    }
    Some((x.p, x.cap))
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
    let mods = &p.mods;
    let up = |b: usize| -> i32 {
        mods.iter()
            .filter(|m| m.bar as usize <= b + 1)
            .map(|m| m.semis)
            .sum()
    };
    // ベース音の高さ (ルート位置も直前に寄せた高さ。bass_line)
    let mut line = bass_line(p);
    // 転調の準備・予兆の小節 (0 始まり) は触らない
    let frozen = |b: usize| {
        p.mods.iter().any(|x| {
            let from = x.fore_from.unwrap_or(x.bar).min(x.bar.saturating_sub(2));
            (from as usize - 1..x.bar as usize).contains(&b)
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
        k == 0 && (b + 1 - p.secs[si].at as usize).is_multiple_of(4)
    };
    let mut out = vec![];
    let mut used = 0;
    let mut per_sec = std::collections::BTreeMap::new();
    let mut last_inv = usize::MAX;
    let mut accepted = vec![];
    // ラインクリシェ (長調のビルドの cliche 型 I – Imaj7 – I6 – V。上声が 1 → 7 → 6 → 5 と下りる) のベースも
    // C B A G と下ろす (I – I/7 – I/6 – V)。転回形が 2 つ続く唯一の型 (経過の順次進行)
    let set = |chords: &mut Vec<String>, r: (usize, usize), new: &str| {
        for &(b, k, ..) in &slots[r.0..r.1] {
            let mut toks: Vec<String> = chords[b].split_whitespace().map(String::from).collect();
            toks[k] = new.to_string();
            chords[b] = toks.join(" ");
        }
    };
    let mut cliche = vec![];
    for ri in 1..runs.len().saturating_sub(2) {
        let w = &runs[ri - 1..ri + 3];
        let si = slots[w[0].0].3;
        let Some((prob, cap)) = grammar(p.genre, p.secs[si].part) else {
            continue;
        };
        let names: Vec<String> = w.iter().map(|r| tok(p, slots[r.0])).collect();
        if names != ["1", "1(7)", "1(6)", "5"]
            || scale.semis(2) != 4
            || w.iter()
                .any(|r| slots[r.0].3 != si || (r.0..r.1).any(|i| frozen(slots[i].0)))
            || (w[1].0..w[2].1).any(|i| strong(p, slots[i]))
            || used + 2 > cap
            || !rng.chance(prob)
        {
            continue;
        }
        set(&mut p.chords, w[1], "1(7)/7");
        set(&mut p.chords, w[2], "1(6)/6");
        let after = bass_line(p);
        let at = |(b, k, ..): (usize, usize, usize, usize)| after[b][k].0;
        let line_ok = w
            .windows(2)
            .all(|x| (at(slots[x[1].0]) - at(slots[x[0].0])).abs() <= 2);
        if !line_ok {
            set(&mut p.chords, w[1], "1(7)");
            set(&mut p.chords, w[2], "1(6)");
            continue;
        }
        accepted.push((slots[w[0].0], slots[w[1].0], slots[w[2].0]));
        accepted.push((slots[w[1].0], slots[w[2].0], slots[w[3].0]));
        line = after;
        cliche.extend([ri, ri + 1]);
        used += 2;
        *per_sec.entry(si).or_insert(0) += 2;
        for r in &w[1..3] {
            out.push((slots[r.0].0 as u32 + 1, tok(p, slots[r.0])));
        }
    }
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
            || cliche.contains(&(ri - 1))
            || cliche.contains(&(ri + 1))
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
        let at = |(b, k, ..): (usize, usize, usize, usize)| line[b][k].0;
        let (pb, cb, nb) = (at(prev), at(s), at(next));
        // ルート位置のままだと 4 度以上跳ぶところか、転回すると経過の順次進行になるところ
        let leap = (cb - pb).abs().max((nb - cb).abs()) >= 5;
        let key = p.root + up(s.0);
        let span = |(b, k, n, _): (usize, usize, usize, usize)| {
            (
                b as i32 * BAR + k as i32 * 16 / n as i32 * S16,
                b as i32 * BAR + (k as i32 + 1) * 16 / n as i32 * S16,
            )
        };
        let (t0, t1) = (span(s).0, span(slots[r.1 - 1]).1);
        let mut best: Option<(i32, i32)> = None;
        for j in 1..rc.len {
            let pc = cb + rc.tones[j];
            // 直前のベースに最も近い高さ (レンダラの link_basses と同じ)
            let x = pb + (pc - pb + 6).rem_euclid(12) - 6;
            // 次の和音のベースも x に最も近い高さに置かれる (bass_line)
            let (din, dout) = (x - pb, (nb - x + 6).rem_euclid(12) - 6);
            // 経過: 前から次へ同じ向きに順次で通り抜ける (vi – iii/5 – IV のカノンの下降、I – V/7 – vi)
            let passing = din * dout > 0;
            let ok = (leap || passing)
                && din.abs() <= 2
                && dout.abs() <= 2
                && match j {
                    1 => dout != 0,
                    // 第 2 転回は次の和音のルートと同じベース (I/5 → V の終止の 6/4、V → I/5 → V・I → IV/1 → I の保留)
                    // か、経過の 6/4 (弱拍で順次に通り抜ける。S7)
                    2 => dout == 0 || passing,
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
        let old: Vec<String> = slots[r.0..r.1]
            .iter()
            .map(|&(b, ..)| p.chords[b].clone())
            .collect();
        for &(b, k, ..) in &slots[r.0..r.1] {
            let mut toks: Vec<String> = p.chords[b].split_whitespace().map(String::from).collect();
            toks[k] = new.clone();
            p.chords[b] = toks.join(" ");
        }
        // ベースの高さは曲全体で選び直すので、これまでに入れた転回形も含めて前後が順次か保留のままか確かめ、崩れたら戻す
        let after = bass_line(p);
        accepted.push((prev, s, next));
        let at = |(b, k, ..): (usize, usize, usize, usize)| after[b][k].0;
        if accepted
            .iter()
            .any(|&(a, x, y)| (at(x) - at(a)).abs() > 2 || (at(y) - at(x)).abs() > 2)
        {
            accepted.pop();
            for (&(b, ..), o) in slots[r.0..r.1].iter().zip(old) {
                p.chords[b] = o;
            }
            continue;
        }
        line = after;
        used += 1;
        *per_sec.entry(si).or_insert(0) += 1;
        last_inv = ri;
        out.push((s.0 as u32 + 1, new));
    }
    out
}
