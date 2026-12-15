//! 変わり目の「効果音の隙間」(docs/space_fx_plan.md 2.2・10 章): セクションの境界の前後 2 小節に変わり目の FX が何も無い割合と、
//! FX の型の偏り (一番多い型の割合)。空いている境界の FX (`transition::space`) を入れたジャンルは目標の範囲に入り、
//! 入れていないジャンルは値を持たない (ダイジェストで出力不変を見る)

use crate::compose::*;
use crate::score::{Score, SectionKind};
use std::collections::BTreeMap;

/// 変わり目の FX のトラック (docs/space_fx_plan.md 1.2 の 14 種と、空いている境界用の短いスイープ 2 種)
const FX_TRACKS: &[&str] = &[
    "rev_crash",
    "rev_kick",
    "rev_clap",
    "uplift",
    "impact",
    "subdrop",
    "downlift",
    "riser",
    "fall",
    "orch",
    "chip_sweep",
    "chip_fall",
    "chime_up",
    "chime_down",
    "riser_short",
    "fall_short",
];

/// (前のセクションの種類, 次の種類, 前後 2 小節に FX があるか)
type Boundary = (SectionKind, SectionKind, bool);

/// 曲の境界ごとの (前のセクションの種類, 次の種類, 前後 2 小節に FX があるか) と、FX のトラックごとの配置の数
pub(super) fn gaps(s: &Score) -> (Vec<Boundary>, BTreeMap<String, usize>) {
    let mut spans = vec![];
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for t in s
        .tracks
        .iter()
        .filter(|t| FX_TRACKS.contains(&t.name.as_str()))
    {
        for pl in t.clips.iter().filter(|pl| pl.param.is_none()) {
            let c = &s.clips[&pl.clip];
            let at = (pl.at.bar - 1) as f64 * 4.0 + pl.at.beat - 1.0;
            spans.push((at - c.pickup, at + c.body_len() * pl.loops as f64));
            *kinds.entry(t.name.clone()).or_default() += 1;
        }
    }
    let out = s
        .sections
        .windows(2)
        .map(|w| {
            let a = w[1].at as f64;
            let (lo, hi) = ((a - 3.0) * 4.0, (a + 1.0) * 4.0);
            let fx = spans.iter().any(|&(x, y)| x < hi && y > lo);
            (w[0].kind, w[1].kind, fx)
        })
        .collect();
    (out, kinds)
}

/// ジャンルの集計: (境界の数, FX なしの数, 型の数, 一番多い型, その割合)
fn summary(g: Genre, seeds: std::ops::RangeInclusive<u64>) -> (usize, usize, usize, String, f64) {
    let (mut n, mut empty) = (0, 0);
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for seed in seeds {
        let s = generate(g, seed, &Options::default());
        let (b, k) = gaps(&s);
        n += b.len();
        empty += b.iter().filter(|x| !x.2).count();
        for (t, c) in k {
            *kinds.entry(t).or_default() += c;
        }
    }
    let total: usize = kinds.values().sum();
    let (top, c) = kinds
        .iter()
        .max_by_key(|x| *x.1)
        .map_or((String::new(), 0), |(t, c)| (t.clone(), *c));
    (n, empty, kinds.len(), top, c as f64 / total.max(1) as f64)
}

/// 計測の表 (`--ignored --nocapture`): 境界の種類ごと・ジャンルごとの FX なしの割合と型の偏り (29 ジャンル × seed 1〜4)
#[test]
#[ignore]
fn space_fx_report() {
    let mut by: BTreeMap<(String, String), (usize, usize)> = BTreeMap::new();
    for &g in GENRES.iter() {
        for seed in 1..=4 {
            let s = generate(g, seed, &Options::default());
            for (p, c, fx) in gaps(&s).0 {
                let e = by.entry((format!("{p:?}"), format!("{c:?}"))).or_default();
                e.0 += 1;
                e.1 += !fx as usize;
            }
        }
    }
    println!("| 境界 | 数 | FX なし |");
    for ((p, c), (n, e)) in &by {
        println!(
            "| {p} → {c} | {n} | {:.0}% |",
            100.0 * *e as f64 / *n as f64
        );
    }
    println!("| ジャンル | 境界 | FX なし | 種類 | 一番多い |");
    for &g in GENRES.iter() {
        let (n, e, k, top, share) = summary(g, 1..=4);
        println!(
            "| {} | {n} | {:.0}% | {k} | {top} {:.0}% |",
            g.name(),
            100.0 * e as f64 / n as f64,
            100.0 * share
        );
    }
}
