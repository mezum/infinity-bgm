//! 「暗さ・奇抜さ」と明るさスコアのレポート (docs/metrics.md)

use super::super::common::*;
use super::super::mood::*;
use crate::compose::*;

/// 「暗さ・奇抜さ」の指標をジャンルごとに 1 つの表にする (docs/metrics.md。
/// `cargo test --release -- --ignored mood_report --nocapture`、シード数は MOOD_SEEDS (既定 100))
#[test]
#[ignore]
fn mood_report() {
    let n: u64 = std::env::var("MOOD_SEEDS").map_or(100, |v| v.parse().unwrap());
    let cols = moods(n);
    type Row = (&'static str, fn(&[Mood]) -> String);
    fn pct(v: &[Mood], f: impl Fn(&Mood) -> bool) -> String {
        format!(
            "{:.0}%",
            100.0 * v.iter().filter(|x| f(x)).count() as f64 / v.len() as f64
        )
    }
    /// 1 曲あたり / 8 小節あたり
    fn per(v: &[Mood], f: impl Fn(&Mood) -> usize + Copy) -> String {
        format!("{:.2} / {:.2}", mood_avg(v, |x| f(x) as f64), per8(v, f))
    }
    let rows: [Row; 25] = [
        ("短調の曲", |v| pct(v, |x| x.minor)),
        ("非ダイアトニック和音の割合", |v| {
            format!(
                "{:.3}",
                mood_sum(v, |x| x.cc.chromatic as f64) / mood_sum(v, |x| x.cc.chords as f64)
            )
        }),
        ("dim (1 曲 / 8 小節)", |v| per(v, |x| x.cc.dims)),
        ("sus (1 曲 / 8 小節)", |v| per(v, |x| x.cc.sus)),
        ("借用・変化和音 (1 曲 / 8 小節)", |v| {
            per(v, |x| x.cc.chromatic - x.cc.secondary - x.cc.major_v)
        }),
        (
            "セカンダリードミナント (1 曲 / 8 小節)",
            |v| per(v, |x| x.cc.secondary),
        ),
        (
            "短調の V (長三和音・属七。1 曲 / 8 小節)",
            |v| per(v, |x| x.cc.major_v),
        ),
        ("場所外の dim / sus (1 曲)", |v| {
            format!(
                "{:.2} / {:.2}",
                mood_avg(v, |x| x.cc.dims_misplaced as f64),
                mood_avg(v, |x| x.sus_out as f64)
            )
        }),
        ("sus が続く最長 (小節)", |v| {
            v.iter().map(|x| x.cc.sus_run).max().unwrap().to_string()
        }),
        ("転調 (回/曲)", |v| {
            format!("{:.2}", mood_avg(v, |x| x.mods as f64))
        }),
        ("転調の手法", |v| {
            let mut c: BTreeMap<&str, usize> = BTreeMap::new();
            for m in v.iter().filter_map(|x| x.method) {
                *c.entry(m).or_default() += 1;
            }
            c.iter()
                .map(|(k, n)| format!("{k} {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        }),
        ("メロディの半音進行", |v| {
            format!("{:.3}", mood_avg(v, |x| x.m.semitone))
        }),
        ("メロディの増音程", |v| {
            format!("{:.3}", mood_avg(v, |x| x.m.augmented))
        }),
        ("メロディの跳躍 (4 度以上 / 6 度以上)", |v| {
            format!(
                "{:.2} / {:.2}",
                mood_avg(v, |x| x.m.intervals[3] + x.m.intervals[4]),
                mood_avg(v, |x| x.m.intervals[4])
            )
        }),
        ("メロディの 2 度 / 音階の連続", |v| {
            format!(
                "{:.2} / {:.2}",
                mood_avg(v, |x| x.m.intervals[1]),
                mood_avg(v, |x| x.m.scale_run_ratio)
            )
        }),
        ("浮いた音", |v| {
            format!(
                "{:.4}",
                mood_sum(v, |x| x.nct.floating as f64) / mood_sum(v, |x| x.nct.total() as f64)
            )
        }),
        ("半音の衝突", |v| {
            format!("{:.4}", mood_avg(v, |x| x.clash))
        }),
        ("最後のドロップが最高音", |v| {
            pct(v, |x| x.last_highest)
        }),
        ("最高音の位置 (フレーズ内)", |v| {
            format!("{:.2}", mood_avg(v, |x| x.m.climax_pos))
        }),
        ("アウフタクト (回/曲) / 4 小節頭", |v| {
            format!(
                "{:.1} / {:.2}",
                mood_avg(v, |x| x.m.pickup_count as f64),
                mood_avg(v, |x| x.m.inner_pickup_ratio)
            )
        }),
        ("曲の長さ (平均 / 最短〜最長)", |v| {
            let mmss = |t: f64| format!("{}:{:02}", t as u32 / 60, t as u32 % 60);
            let (lo, hi) = v
                .iter()
                .fold((f64::MAX, 0f64), |(a, b), x| (a.min(x.secs), b.max(x.secs)));
            format!(
                "{} / {}〜{}",
                mmss(mood_avg(v, |x| x.secs)),
                mmss(lo),
                mmss(hi)
            )
        }),
        ("構成の型 (種類 / 最多の型の割合)", |v| {
            let mut c: BTreeMap<&str, usize> = BTreeMap::new();
            for x in v {
                *c.entry(&x.form).or_default() += 1;
            }
            format!(
                "{} / {:.0}%",
                c.len(),
                100.0 * *c.values().max().unwrap() as f64 / v.len() as f64
            )
        }),
        ("8 / 16 / 32 小節以外のセクション", |v| {
            v.iter().map(|x| x.off_grid).sum::<usize>().to_string()
        }),
        ("展開直前のリズム変化", |v| {
            format!(
                "{:.2}",
                mood_sum(v, |x| x.accents.1 as f64) / mood_sum(v, |x| x.accents.0 as f64)
            )
        }),
        ("曲数", |v| v.len().to_string()),
    ];
    let head: Vec<String> = cols.iter().map(|c| format!("{:?}", c.0)).collect();
    println!("| 指標 | {} |", head.join(" | "));
    println!("|---|{}", "---|".repeat(cols.len()));
    for (name, f) in rows {
        let v: Vec<String> = cols.iter().map(|c| f(&c.1)).collect();
        println!("| {name} | {} |", v.join(" | "));
    }
}

fn quantile(v: &[f64], q: f64) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q).round() as usize]
}

/// 段階 × ジャンルの明るさスコアの分布 (`cargo test --release -- --ignored brightness_report --nocapture`、
/// 曲数は MOOD_SEEDS (既定 100))。平均 (10〜90 パーセンタイル)、おまかせの分布、隣の段階との重なり、スケールの内訳
#[test]
#[ignore]
fn brightness_report() {
    let n: u64 = std::env::var("MOOD_SEEDS").map_or(100, |v| v.parse().unwrap());
    let songs = mood_songs(n);
    let gs = heavy_genres();
    let row = |v: &[f64]| {
        format!(
            "{:+.2} ({:+.2}〜{:+.2})",
            v.iter().sum::<f64>() / v.len() as f64,
            quantile(v, 0.1),
            quantile(v, 0.9)
        )
    };
    println!(
        "| 段階 | {} | 全体 |",
        gs.iter()
            .map(|g| format!("{g:?}"))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    println!("|---|{}---|", "---|".repeat(gs.len()));
    for &m in &MOOD_LEVELS {
        let cells: Vec<String> = gs
            .iter()
            .map(|&g| row(&mood_scores(&songs, m, Some(g))))
            .collect();
        println!(
            "| {} | {} | {} |",
            mood_label(Some(m)),
            cells.join(" | "),
            row(&mood_scores(&songs, m, None))
        );
    }
    let auto: Vec<Vec<f64>> = gs
        .iter()
        .map(|&g| {
            (1..=n)
                .map(|s| generate(g, s, &Options::default()).mood.unwrap().brightness)
                .collect()
        })
        .collect();
    let cells: Vec<String> = auto.iter().map(|v| row(v)).collect();
    println!(
        "| おまかせ | {} | {} |",
        cells.join(" | "),
        row(&auto.concat())
    );
    println!("\n隣の段階との重なり (低い段階の曲が高い段階の曲以上になる組の割合):");
    for g in gs.iter().copied().map(Some).chain([None]) {
        let mut line = format!("- {}:", g.map_or("全体".into(), |g| format!("{g:?}")));
        for w in MOOD_LEVELS.windows(2) {
            line += &format!(
                " {}→{} {:.2}",
                w[0],
                w[1],
                mood_overlap(&mood_scores(&songs, w[0], g), &mood_scores(&songs, w[1], g))
            );
        }
        println!("{line}");
    }
    println!("\nスケールの内訳と、スコアの内訳 (旋法 / 和音 / メロディ):");
    for &m in &MOOD_LEVELS {
        for &g in &gs {
            let v = &songs.iter().find(|x| x.0 == m && x.1 == g).unwrap().2;
            let mut c: BTreeMap<String, usize> = BTreeMap::new();
            let mut parts = [0.0; 3];
            for s in v {
                *c.entry(format!("{:?}", s.key[0].scale)).or_default() += 1;
                let b = brightness(s);
                parts[0] += b.mode / v.len() as f64;
                parts[1] += b.chords / v.len() as f64;
                parts[2] += b.melody / v.len() as f64;
            }
            println!(
                "- {} {g:?}: {c:?} {:+.2} / {:+.2} / {:+.2}、転調 {}",
                mood_label(Some(m)),
                parts[0],
                parts[1],
                parts[2],
                v.iter().filter(|s| s.key.len() > 1).count()
            );
        }
    }
}
