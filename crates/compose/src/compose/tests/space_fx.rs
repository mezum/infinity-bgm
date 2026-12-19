//! 変わり目の「効果音の隙間」(docs/space_fx_plan.md 2.2・10 章): セクションの境界の前後 2 小節に変わり目の FX が何も無い割合と、
//! FX の型の偏り (一番多い型の割合)。空いている境界の FX (`transition::space`) を入れたジャンルは目標の範囲に入り、
//! 入れていないジャンルは値を持たない (ダイジェストで出力不変を見る)

use super::common::heavy_genres;
use crate::compose::public::*;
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
        // 雛形の 32 小節の行を 16 + 16 に分けた継ぎ目 (同じ呼び名の続くドロップ) は境界に数えない (表の 1 行の中。
        // docs/form_per_genre.md 13 章)
        .filter(|w| {
            !(w[0].kind == SectionKind::Drop
                && w[1].kind == SectionKind::Drop
                && !w[0].label.is_empty()
                && w[0].label == w[1].label)
        })
        .map(|w| {
            let a = w[1].at as f64;
            let (lo, hi) = ((a - 3.0) * 4.0, (a + 1.0) * 4.0);
            let fx = spans.iter().any(|&(x, y)| x < hi && y > lo);
            (w[0].kind, w[1].kind, fx)
        })
        .collect();
    (out, kinds)
}

/// ジャンルの集計: (境界の数, FX なしの数, 型の数, 一番多い型, その割合, スローの数, rev_crash の割合)
fn summary(
    g: Genre,
    seeds: std::ops::RangeInclusive<u64>,
) -> (usize, usize, usize, String, f64, usize, f64) {
    let (mut n, mut empty, mut throws) = (0, 0, 0);
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for seed in seeds {
        let s = generate(g, seed, &Options::default());
        let (b, k) = gaps(&s);
        // スロー 1 回 = リバーブの mix の 1 本
        throws += s
            .tracks
            .iter()
            .flat_map(|t| &t.clips)
            .filter(|pl| {
                // 共有の空間のジャンルはホール・部屋への送る量 (段 7)
                matches!(
                    pl.param.as_deref(),
                    Some("fx.reverb.mix" | "send.verb_hall" | "send.verb_room")
                ) && pl.clip.starts_with("throw_")
            })
            .count();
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
    (
        n,
        empty,
        kinds.len(),
        top,
        c as f64 / total.max(1) as f64,
        throws,
        kinds.get("rev_crash").copied().unwrap_or(0) as f64 / total.max(1) as f64,
    )
}

/// 値を入れたジャンル: 控えめ (ハウス・テクノ系) と多め (トランス・ハード系・big room)
const CALM: &[&str] = &[
    "french-house",
    "peak-time",
    "prog-house",
    "acid-techno",
    "minimal-techno",
    "detroit-techno",
    "synthwave",
];
const BUSY: &[&str] = &[
    "uplifting",
    "big-room",
    "euphoric",
    "hard-techno",
    "psytrance",
    "j-core",
    "rawstyle",
    "gabber",
    "happy-hardcore",
    "uk-hardcore",
    "breakbeat-hardcore",
];
/// 入れる前から FX なしの境界が 30% を下回る控えめ・中のジャンル: 空いている境界には足さず (`at` が空)、短いリバースシンバルの
/// 置き換えとスローだけ (docs/space_fx_plan.md 11 章)
const FULL: &[&str] = &[
    "deep-house",
    "piano-house",
    "tech-house",
    "acid-house",
    "nu-disco",
    "electro-house",
    "future-house",
    "melodic-dubstep",
    "future-bass",
    "trap",
];
/// 値を入れたジャンル
fn on(g: Genre) -> bool {
    [CALM, BUSY, FULL].iter().any(|l| l.contains(&g.name()))
}

/// 計測の表 (`--ignored --nocapture`): 境界の種類ごと・ジャンルごとの FX なしの割合と型の偏り。全ジャンル × seed 1〜4
/// (docs/space_fx_plan.md 2.2 と同じ) と、全ジャンル × seed 1〜20
#[test]
#[ignore]
fn space_fx_report() {
    for (label, gs, seeds) in [
        ("全ジャンル seed 1〜4", GENRES.to_vec(), 1..=4u64),
        ("全ジャンル seed 1〜20", GENRES.to_vec(), 1..=20),
    ] {
        println!("## {label}");
        let mut by: BTreeMap<(String, String), (usize, usize)> = BTreeMap::new();
        for &g in &gs {
            for seed in seeds.clone() {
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
        println!("| ジャンル | 境界 | FX なし | 種類 | 一番多い | スロー |");
        for &g in &gs {
            let (n, e, k, top, share, throws, _) = summary(g, seeds.clone());
            println!(
                "| {} | {n} | {:.0}% | {k} | {top} {:.0}% | {throws} |",
                g.name(),
                100.0 * e as f64 / n as f64,
                100.0 * share
            );
        }
    }
}

/// 空いている境界の FX の値を入れたジャンル: 控えめ (ハウス・テクノ系) は FX なしの境界が 30〜40%、多め (トランス・ハード系・
/// big room) は 10〜20%。どれも型が 3 種以上で一番多い型が 40% 以下 (seed 1〜20)。入れる前から 30% を下回るジャンル (FULL) は
/// 境界に足さず (`at` が空、40% 以下)、rev_crash が 40% 以下。値の無いジャンル (chiptune・eurobeat) は `space` が None
/// (出力不変はダイジェストで見る)
#[test]
fn space_fx_targets() {
    let rows: Vec<_> = std::thread::scope(|sc| {
        let hs: Vec<_> = heavy_genres()
            .iter()
            .filter(|&&g| on(g))
            .map(|&g| crate::test_jobs::spawn(sc, move || (g, summary(g, 1..=20))))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for (g, (n, e, k, top, share, throws, crash)) in rows {
        let empty = e as f64 / n as f64;
        println!(
            "{}: 境界 {n} FX なし {:.0}% 型 {k} 一番多い {top} {:.0}% スロー {throws}",
            g.name(),
            100.0 * empty,
            100.0 * share
        );
        // 埋まっているジャンル (FULL) は足していないので下限は無く、偏りは rev_crash で見る (nu-disco はオケヒが 4 割を超えるが
        // ジャンルの合いの手なので減らさない)
        let (lo, hi, share) = if CALM.contains(&g.name()) {
            (0.3, 0.4, share)
        } else if FULL.contains(&g.name()) {
            (0.0, 0.4, crash)
        } else {
            (0.1, 0.2, share)
        };
        if !(lo..=hi).contains(&empty) || k < 3 || share > 0.4 || throws == 0 {
            bad.push(g.name());
        }
    }
    for &g in GENRES.iter() {
        let d = g.def().space;
        if d.is_some() != on(g) || FULL.contains(&g.name()) != d.is_some_and(|d| d.at.is_empty()) {
            bad.push(g.name());
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
