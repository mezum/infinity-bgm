//! 音色の種類の棚卸し (docs/preset_plan.md): ジャンル × トラックごとの音色 (プリセット名と、作りの違い・上物の型まで分けた呼び名)
//! の種類・最頻の占有率・2 曲で同じになる確率、ジャンル間で共有するプリセット・キット、同じプリセットでの曲ごとの値の幅。
//! 譜面だけ (描画はしない)。`PRESET_SEEDS` (既定 50) 曲 × 14 ジャンル。
//! `IBGM_TEST_JOBS=2 cargo test --release -p ibgm-compose --features reports -- --test-threads=2 --ignored preset_census --nocapture`

use crate::compose::fingerprint::{is_fx_track, track_timbres_fine};
use crate::compose::*;
use crate::score::Instrument;
use std::collections::{BTreeMap, BTreeSet};

/// 粗い呼び名: シンセはプリセット (無ければ波形)、ドラムは種類 / キット、音源プラグインは種類
fn coarse(i: &Instrument) -> String {
    match i {
        Instrument::Synth(p) => p
            .preset
            .map_or(format!("osc {:?}", p.osc), |x| format!("{x:?}")),
        Instrument::Drum(d) => format!("{:?}/{:?}", d.kind, d.kit),
        Instrument::Plugin(p) => p.kind.name().to_string(),
    }
}

/// 曲ごとに揺れる値 (幅を見る)
fn knobs(i: &Instrument) -> Vec<(&'static str, f32)> {
    match i {
        Instrument::Synth(s) => vec![
            ("cutoff", s.filter.cutoff),
            ("reso", s.filter.reso),
            ("fenv", s.filter.env),
            ("detune", s.detune),
            ("attack", s.attack),
            ("decay", s.decay),
            ("release", s.release),
        ],
        Instrument::Drum(d) => vec![
            ("tune", d.tune),
            ("decay", d.decay),
            ("tone", d.tone),
            ("var", d.var as f32),
        ],
        Instrument::Plugin(_) => vec![],
    }
}

fn pct(x: f64) -> String {
    format!("{:.0}%", x * 100.0)
}

#[test]
#[ignore]
fn preset_census() {
    let n: u64 = std::env::var("PRESET_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(50);
    // (ジャンル, 曲ごとの (トラック, 粗い呼び名, 細かい呼び名, 揺れる値))
    type Row = (String, String, String, Vec<(&'static str, f32)>);
    let all: Vec<(Genre, Vec<Vec<Row>>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || {
                    let songs = (1..=n)
                        .map(|seed| {
                            let s = generate(g, seed, &Options::default());
                            s.tracks
                                .iter()
                                .zip(track_timbres_fine(&s))
                                .filter(|(t, _)| {
                                    !t.name.starts_with("gap_")
                                        && t.name != "kick_sc"
                                        && !is_fx_track(&t.name)
                                })
                                .map(|(t, fine)| {
                                    (t.name.clone(), coarse(&t.inst), fine, knobs(&t.inst))
                                })
                                .collect()
                        })
                        .collect();
                    (g, songs)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });

    // 1. ジャンル × トラック
    let mut rank = vec![];
    let mut shared: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    println!("## ジャンル × トラック ({n} 曲)\n");
    println!(
        "| genre | track | 曲 | プリセット種 | 音色種 | 最頻の音色 | 占有 | 同じ確率 | プリセットの内訳 |\n|---|---|---:|---:|---:|---|---:|---:|---|"
    );
    let mut spans = vec![];
    for (g, songs) in &all {
        let mut by: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
        for r in songs.iter().flatten() {
            by.entry(r.0.as_str()).or_default().push(r);
            shared
                .entry(r.1.clone())
                .or_default()
                .insert(format!("{}:{}", g.name(), r.0));
        }
        for (t, rows) in &by {
            let m = rows.len() as f64;
            let count = |f: &dyn Fn(&Row) -> &String| {
                let mut c: BTreeMap<&String, usize> = BTreeMap::new();
                for r in rows {
                    *c.entry(f(r)).or_default() += 1;
                }
                let mut v: Vec<(&String, usize)> = c.into_iter().collect();
                v.sort_by_key(|x| std::cmp::Reverse(x.1));
                v
            };
            let fine = count(&|r| &r.2);
            let co = count(&|r| &r.1);
            let same: f64 = fine.iter().map(|x| (x.1 as f64 / m).powi(2)).sum();
            let top = fine[0].1 as f64 / m;
            let br: Vec<String> = co.iter().map(|(k, c)| format!("{k} {c}")).collect();
            println!(
                "| {} | {t} | {} | {} | {} | `{}` | {} | {} | {} |",
                g.name(),
                rows.len(),
                co.len(),
                fine.len(),
                fine[0].0.chars().take(50).collect::<String>(),
                pct(top),
                pct(same),
                br.join(", ")
            );
            rank.push((
                same,
                g.name(),
                t.to_string(),
                rows.len(),
                co.len(),
                fine.len(),
            ));
            // 同じプリセットでの曲ごとの値の幅 (5 曲以上)
            for (k, c) in &co {
                if *c < 5 {
                    continue;
                }
                let xs: Vec<&&Row> = rows.iter().filter(|r| &r.1 == *k).collect();
                let w: Vec<String> = xs[0]
                    .3
                    .iter()
                    .enumerate()
                    .filter_map(|(i, (name, _))| {
                        let v: Vec<f32> = xs.iter().map(|r| r.3[i].1).collect();
                        let (lo, hi) = v
                            .iter()
                            .fold((f32::MAX, f32::MIN), |a, &x| (a.0.min(x), a.1.max(x)));
                        (hi > lo).then(|| match *name {
                            "cutoff" => {
                                format!("cutoff {lo:.0}–{hi:.0} ({:.2} oct)", (hi / lo).log2())
                            }
                            _ => format!("{name} {lo:.3}–{hi:.3}"),
                        })
                    })
                    .collect();
                spans.push(format!(
                    "| {} | {t} | {k} | {c} | {} |",
                    g.name(),
                    if w.is_empty() {
                        "(揺れない)".into()
                    } else {
                        w.join(", ")
                    }
                ));
            }
        }
    }

    // 2. 少ない・偏っている順 (2 曲で同じ音色になる確率の高い順。曲の 2 割以上で出るトラック)
    rank.retain(|r| r.3 as u64 * 5 >= n);
    rank.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!(
        "\n## 少ない・偏っている順\n\n| 同じ確率 | genre | track | 曲 | プリセット種 | 音色種 |\n|---:|---|---|---:|---:|---:|"
    );
    for r in &rank {
        println!(
            "| {} | {} | {} | {} | {} | {} |",
            pct(r.0),
            r.1,
            r.2,
            r.3,
            r.4,
            r.5
        );
    }

    // 3. ジャンル間の共有 (2 ジャンル以上で使うプリセット・キット)
    println!("\n## ジャンル間で共有する音色\n\n| 呼び名 | ジャンル数 | 使う所 |\n|---|---:|---|");
    for (k, v) in &shared {
        let gs: BTreeSet<&str> = v.iter().map(|x| x.split(':').next().unwrap()).collect();
        if gs.len() > 1 {
            let list: Vec<&str> = v.iter().map(|x| x.as_str()).collect();
            println!("| {k} | {} | {} |", gs.len(), list.join(", "));
        }
    }

    // 4. 同じプリセットでの曲ごとの値の幅
    println!(
        "\n## 同じプリセットでの曲ごとの値の幅 (5 曲以上)\n\n| genre | track | 呼び名 | 曲 | 幅 |\n|---|---|---|---:|---|"
    );
    for s in spans {
        println!("{s}");
    }
}
