use super::super::space_fx::*;
use crate::compose::public::*;
use std::collections::BTreeMap;

/// 変わり目の「効果音の隙間」の計測の表
/// (`cargo test --release -p ibgm-compose --features reports -- --ignored space_fx_report --nocapture`): 境界の種類ごと・ジャンルごとの FX なしの割合と型の偏り。全ジャンル × seed 1〜4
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
