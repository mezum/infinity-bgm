//! 曲名のレポート

use super::super::title::*;
use crate::compose::*;

/// 曲名の例と分布 (`cargo test --release -- --ignored title_report --nocapture`、曲数は TITLE_SONGS (既定 1000)、
/// 表示する数は TITLE_SHOW (既定 30))。続けてジャンル × 明暗ごとに TITLE_EACH (既定 20) 曲の曲名をキー・BPM 付きで出す
#[test]
#[ignore]
fn title_report() {
    let n = std::env::var("TITLE_SONGS").map_or(1000, |v| v.parse().unwrap());
    let (titles, dup, top, race) = title_stats(n);
    println!("重複 {dup:.3} 最頻の単語 {top:?} レース系 {race:.3}");
    let k = std::env::var("TITLE_SHOW").map_or(30, |v| v.parse().unwrap());
    for t in titles.iter().take(k) {
        println!("  {t}");
    }
    // ジャンルごとのテーマの割合 (曲名の最後の語のテーマ)
    for g in TITLE_GENRES {
        let mut th: std::collections::BTreeMap<&str, usize> = Default::default();
        for seed in 0..200 {
            let s = generate(g, seed, &Options::default());
            let (_, parts) = title::make_parts(&s, crate::GenreDef::of_score(&s), &[], &[]);
            *th.entry(parts.last().unwrap().theme).or_default() += 1;
        }
        println!("{g:?} {th:?}");
    }
    let each = std::env::var("TITLE_EACH").map_or(20, |v| v.parse().unwrap());
    for g in TITLE_GENRES {
        for bright in [true, false] {
            println!("{g:?} {}", if bright { "明" } else { "暗" });
            let mut got = 0;
            for seed in 0.. {
                if got == each {
                    break;
                }
                let s = generate(g, seed, &Options::default());
                let feel = title::Feel::of(&s, crate::GenreDef::of_score(&s));
                if (feel.bright > 0) != bright || feel.bright == 0 {
                    continue;
                }
                got += 1;
                let key = &s.key[0];
                println!(
                    "  {:<28} {} {:?} {:.0} BPM 明暗 {} 勢い {}",
                    s.title, key.root, key.scale, s.tempo[0].bpm, feel.bright, feel.energy
                );
            }
        }
    }
}
