//! 小節の頭の音の輪郭 (docs/bar_head_contour.md): 主題 (最初のドロップ・サビ・主題 A) の主旋律 `lead` の頭 8 小節で、
//! 各小節の頭に最も近い音 (拍 1 で鳴っている音。前の小節からのタイ・食いで伸びている音は区別する。無ければその小節で
//! 最初に鳴る音) の高さを小節順に並べ、隣どうしの差 (半音・スケールの段数・向き) と和音に対する度数の列が、同じジャンルの
//! 曲どうし・別のジャンルの曲どうしでどれだけ同じになるか (一致率・最頻の型・種類・エントロピー) を数える。各小節の最高音・
//! 2 小節ごとの最後の音・和音の根音の動きも同じ形で数え、同じ音域で一様に選んだ乱数 (と、和音の音から一様に選んだ乱数) の
//! 一致率を基準として並べる。譜面の作曲だけ (描画しない)。
//! `IBGM_TEST_JOBS=4 cargo test --release -p ibgm-compose --features reports bar_head_contour_report -- --ignored --nocapture`
//! (曲数は `BAR_HEAD_SEEDS`、既定 40)

use super::super::bar_head::*;
use crate::compose::*;
use std::collections::BTreeMap;

fn counts<'a>(v: &[&'a str]) -> Vec<(&'a str, usize)> {
    let mut c: BTreeMap<&str, usize> = BTreeMap::new();
    for x in v {
        *c.entry(x).or_default() += 1;
    }
    let mut c: Vec<(&str, usize)> = c.into_iter().collect();
    c.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    c
}

fn entropy(v: &[&str]) -> f64 {
    let n = v.len() as f64;
    counts(v)
        .iter()
        .map(|(_, k)| {
            let p = *k as f64 / n;
            -p * p.log2()
        })
        .sum()
}

/// ジャンル間の一致率: 別のジャンルの曲の組のうち同じ値になる割合
fn cross(per: &[Vec<&str>]) -> f64 {
    let (mut hit, mut all) = (0.0f64, 0.0f64);
    for i in 0..per.len() {
        for j in i + 1..per.len() {
            for a in &per[i] {
                for b in &per[j] {
                    hit += (a == b) as u8 as f64;
                    all += 1.0;
                }
            }
        }
    }
    hit / all.max(1.0)
}

/// 曲ごとの (1 つ目の主題, 2 つ目の主題)
type Pair = (Option<Theme>, Option<Theme>);
/// 同じ型の曲 (ジャンル, seed, 主題)
type Hit<'a> = (Genre, u64, &'a Theme);

/// 次元 `d` の値 (ジャンルごと)
fn vals<'a>(
    all: &'a [(Genre, Vec<Dims>)],
    d: &str,
    r: std::ops::Range<usize>,
) -> Vec<Vec<&'a str>> {
    all[r]
        .iter()
        .map(|(_, v)| {
            v.iter()
                .filter_map(|x| x.get(d).map(|s| s.as_str()))
                .collect()
        })
        .collect()
}

/// 小節頭の段の差が和音の根音の段の差と同じ割合・向きが同じ割合 (根音が動く小節だけ)、同じ高さが続く割合、
/// 後半 4 小節の頭が前半と同じ並び (高さまで) の割合
fn follow_rates(t: &Theme) -> [Option<f64>; 6] {
    let hd: Vec<Option<i32>> = t
        .heads
        .iter()
        .zip(&t.cx)
        .map(|(h, c)| h.midi.map(|x| deg(x, c)))
        .collect();
    let rd: Vec<i32> = t.cx.iter().map(|c| deg(c.key_root + c.root, c)).collect();
    let (mut par, mut sgn, mut n, mut same, mut m) = (0, 0, 0, 0, 0);
    for k in 1..hd.len() {
        let (Some(a), Some(b)) = (hd[k - 1], hd[k]) else {
            continue;
        };
        m += 1;
        same += (a == b) as usize;
        let rm = (rd[k] - rd[k - 1] + 3).rem_euclid(7) - 3;
        if rm == 0 {
            continue;
        }
        n += 1;
        let mm = (b - a + 3).rem_euclid(7) - 3;
        par += (mm == rm) as usize;
        sgn += ((b - a).signum() == rm.signum()) as usize;
    }
    let f = |a: usize, b: usize| (b > 0).then_some(a as f64 / b as f64);
    let rep = (hd.len() == 8).then(|| (hd[..4] == hd[4..]) as u8 as f64);
    // k 小節前と同じ段の割合 (反復の周期)
    let per = |k: usize| {
        let v: Vec<bool> = (k..hd.len())
            .filter_map(|i| Some(hd[i]? == hd[i - k]?))
            .collect();
        f(v.iter().filter(|x| **x).count(), v.len())
    };
    [f(par, n), f(sgn, n), f(same, m), rep, per(2), per(4)]
}

/// 目標の指標の表 (ジャンルごとと、まとめ)。まとめの一致率はジャンル内の一致率のジャンル平均、割合は全曲の割合
#[test]
#[ignore]
fn bar_head_metric_report() {
    let n: u64 = std::env::var("BAR_HEAD_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    let all = first_themes(n);
    println!("# bar_head_metric_report ({n} 曲 / ジャンル)\n");
    println!(
        "| genre | 頭 向き 4 一致 % | 一様 % | ジグザグ 8 % | 一様 % | `+-+`・`-+-` % | 一様 % | 頂点 5〜7 % | 頂点の一致 % | 一様 % | 1・3・5 小節の頭が同じ % | 頂点の小節 1〜8 % |"
    );
    println!("|---|{}---|", "---:|".repeat(11));
    let row = |name: &str, ms: &[(Metric, Metric)], peaks: [f64; 8]| {
        let a = |f: &dyn Fn(&Metric) -> f64, u: bool| {
            mean(ms.iter().map(|(r, b)| f(if u { b } else { r }) * 100.0))
        };
        let ps: Vec<String> = peaks.iter().map(|p| format!("{:.0}", p * 100.0)).collect();
        println!(
            "| {name} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.0} | {:.1} | {:.1} | {:.0} | {} |",
            a(&|m| m.dir4, false),
            a(&|m| m.dir4, true),
            a(&|m| m.zig8, false),
            a(&|m| m.zig8, true),
            a(&|m| m.zig4, false),
            a(&|m| m.zig4, true),
            a(&|m| m.peak57, false),
            a(&|m| m.peak_coll, false),
            a(&|m| m.peak_coll, true),
            a(&|m| m.same135, false),
            ps.join(" ")
        );
    };
    let per: Vec<(Genre, Metric, Metric)> = all
        .iter()
        .map(|(g, v)| {
            let r: Vec<&Theme> = v.iter().collect();
            (*g, metric(&r), metric_uniform(&r))
        })
        .collect();
    for (g, r, u) in &per {
        row(g.name(), &[(*r, *u)], r.peaks);
    }
    let ng = per.len();
    let groups: [(&str, Vec<usize>); 6] = [
        ("初期 14", (0..EARLY).collect()),
        ("新しい", (EARLY..ng).collect()),
        ("全体", (0..ng).collect()),
        (
            "全体 (eurobeat を除く)",
            (0..ng).filter(|&i| per[i].0 != Genre::Eurobeat).collect(),
        ),
        (
            "値を入れたジャンル",
            (0..ng).filter(|&i| tuned(per[i].0)).collect(),
        ),
        (
            "変えていないジャンル",
            (0..ng).filter(|&i| !tuned(per[i].0)).collect(),
        ),
    ];
    for (name, ix) in &groups {
        let ms: Vec<(Metric, Metric)> = ix.iter().map(|&i| (per[i].1, per[i].2)).collect();
        let mut pk = [0.0; 8];
        for &i in ix {
            for (p, q) in pk.iter_mut().zip(per[i].1.peaks) {
                *p += q / ix.len() as f64;
            }
        }
        row(&format!("**{name}** ({})", ix.len()), &ms, pk);
    }
}

#[test]
#[ignore]
fn bar_head_contour_report() {
    let n: u64 = std::env::var("BAR_HEAD_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
    let songs: Vec<(Genre, Vec<Pair>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || (g, (1..=n).map(|s| themes(g, s)).collect()))
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let first: Vec<(Genre, Vec<&Theme>)> = songs
        .iter()
        .map(|(g, v)| (*g, v.iter().filter_map(|x| x.0.as_ref()).collect()))
        .collect();
    let real: Vec<(Genre, Vec<Dims>)> = first
        .iter()
        .map(|(g, v)| (*g, v.iter().map(|t| dims(t)).collect()))
        .collect();
    // 乱数の基準 (REPS 回): スケールの段から一様 / 和音の構成音から一様
    let base = |chord: bool, rep: u64| -> Vec<(Genre, Vec<Dims>)> {
        let mut rng = Rng::new(rep, if chord { "bar-head-ct" } else { "bar-head-uni" });
        first
            .iter()
            .map(|(g, v)| {
                (
                    *g,
                    v.iter()
                        .map(|t| dims(&random_copy(t, &mut rng, chord)))
                        .collect(),
                )
            })
            .collect()
    };
    let uni: Vec<Vec<(Genre, Vec<Dims>)>> = (0..REPS).map(|r| base(false, r)).collect();
    let cts: Vec<Vec<(Genre, Vec<Dims>)>> = (0..REPS).map(|r| base(true, r)).collect();
    let ng = real.len();
    let groups = [
        ("初期 14", 0..EARLY),
        ("新しい", EARLY..ng),
        ("全体", 0..ng),
    ];

    println!("# bar_head_contour_report ({n} 曲 / ジャンル、主題の頭 8 小節の lead)\n");
    let dnames: Vec<&'static str> = real[0].1[0].keys().copied().collect();

    // 1. まとめ: 次元ごとに、ジャンル内の一致率の平均・ジャンル間の一致率 (実際 / 一様乱数 / 和音の音の乱数)
    println!(
        "## 1. まとめ (一致率 %。ジャンル内 = 同じジャンルの 2 曲、ジャンル間 = 別のジャンルの 2 曲)\n"
    );
    println!(
        "乱数の基準は {REPS} 回の平均。「一様」= 曲ごとの実際の頭の音の範囲 (段) から一様、「和音」= その範囲のうち小節頭の和音の構成音から一様。\n"
    );
    print!("| 次元 |");
    for (gn, _) in &groups {
        print!(" {gn} 内 | {gn} 間 | 一様 内 | 和音 内 |");
    }
    println!("\n|---|{}", "---:|".repeat(4 * groups.len()));
    for d in &dnames {
        print!("| {d} |");
        for (_, r) in &groups {
            let within = |a: &[(Genre, Vec<Dims>)]| {
                mean(vals(a, d, r.clone()).iter().map(|v| collision(v) * 100.0))
            };
            let w = within(&real);
            let x = cross(&vals(&real, d, r.clone())) * 100.0;
            let bu = mean(uni.iter().map(|a| within(a)));
            let bc = mean(cts.iter().map(|a| within(a)));
            print!(" {w:.1} | {x:.1} | {bu:.1} | {bc:.1} |");
        }
        println!();
    }

    // 2. 全体の最頻の型
    println!("\n## 2. 全体 (全ジャンル) の上位 5 つの型\n");
    for d in &dnames {
        for (gn, r) in &groups {
            let v: Vec<&str> = vals(&real, d, r.clone()).concat();
            let top: Vec<String> = counts(&v)
                .iter()
                .take(5)
                .map(|(s, k)| format!("`{s}` {:.0}%", *k as f64 / v.len() as f64 * 100.0))
                .collect();
            println!(
                "- {d} ({gn}、{} 種、エントロピー {:.2} bit): {}",
                counts(&v).len(),
                entropy(&v),
                top.join(" / ")
            );
        }
    }

    // 3. ジャンルごと
    println!(
        "\n## 3. ジャンルごと (一致率 % / 種類 / エントロピー bit / 最頻の型 占有 % / 上位 5)\n"
    );
    for d in &dnames {
        println!("\n### {d}\n");
        println!(
            "| genre | 一致 % | 一様 % | 和音 % | 種類 | エントロピー | 最頻の型 | 占有 % | 上位 5 |"
        );
        println!("|---|---:|---:|---:|---:|---:|---|---:|---|");
        for (gi, (g, v)) in real.iter().enumerate() {
            let x: Vec<&str> = v
                .iter()
                .filter_map(|m| m.get(d).map(|s| s.as_str()))
                .collect();
            let c = counts(&x);
            let bu = mean(
                uni.iter()
                    .map(|a| collision(&vals(a, d, gi..gi + 1)[0]) * 100.0),
            );
            let bc = mean(
                cts.iter()
                    .map(|a| collision(&vals(a, d, gi..gi + 1)[0]) * 100.0),
            );
            let top5: Vec<String> = c
                .iter()
                .take(5)
                .map(|(s, k)| format!("`{s}`×{k}"))
                .collect();
            println!(
                "| {} | {:.1} | {bu:.1} | {bc:.1} | {} | {:.2} | `{}` | {:.0} | {} |",
                g.name(),
                collision(&x) * 100.0,
                c.len(),
                entropy(&x),
                c[0].0,
                c[0].1 as f64 / x.len() as f64 * 100.0,
                top5.join(" ")
            );
        }
    }

    // 4. 小節頭の音と和音の関係 (切り分け)
    println!("\n## 4. 小節頭の音と和音の根音の動き (主題の頭 8 小節、ジャンルごとの平均 %)\n");
    println!(
        "「平行」= 根音が動く小節で、頭の音の段の動き (-3〜+3 に畳む) が根音の段の動きと同じ。「同じ向き」= 向きが根音の動きと同じ。"
    );
    println!(
        "「同じ高さ」= 隣の小節の頭が同じ段。「後半 = 前半」= 5〜8 小節の頭が 1〜4 小節と同じ段の並び。度数の分布は頭の音の和音に対する度数。\n"
    );
    println!(
        "| genre | 平行 | 同じ向き | 一様 平行 | 一様 同じ向き | 同じ高さ | 一様 同じ高さ | 後半 = 前半 | 2 小節前と同じ | 一様 | 4 小節前と同じ | 一様 | R | 3 | 5 | 7 | 9 | 11 | 13 | 他 | O | T | L | - |"
    );
    println!("|---|{}", "---:|".repeat(24));
    let avg_rate = |ts: &[&Theme], i: usize| {
        mean(
            ts.iter()
                .filter_map(|t| follow_rates(t)[i])
                .map(|x| x * 100.0),
        )
    };
    for (g, ts) in &first {
        let mut rng = Rng::new(7, "bar-head-follow");
        let rnd: Vec<Theme> = (0..REPS)
            .flat_map(|_| {
                ts.iter()
                    .map(|t| random_copy(t, &mut rng, false))
                    .collect::<Vec<_>>()
            })
            .collect();
        let rr: Vec<&Theme> = rnd.iter().collect();
        let mut lab: BTreeMap<&str, usize> = BTreeMap::new();
        let mut kinds: BTreeMap<char, usize> = BTreeMap::new();
        let mut tot = 0;
        for t in ts {
            for (h, c) in t.heads.iter().zip(&t.cx) {
                *kinds.entry(h.kind).or_default() += 1;
                if let Some(m) = h.midi {
                    *lab.entry(chord_label(m, c)).or_default() += 1;
                    tot += 1;
                }
            }
        }
        let kt: usize = kinds.values().sum();
        let p = |k: usize, n: usize| k as f64 / n.max(1) as f64 * 100.0;
        print!(
            "| {} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} |",
            g.name(),
            avg_rate(ts, 0),
            avg_rate(ts, 1),
            avg_rate(&rr, 0),
            avg_rate(&rr, 1),
            avg_rate(ts, 2),
            avg_rate(&rr, 2),
            avg_rate(ts, 3)
        );
        for i in [4, 5] {
            print!(" {:.0} | {:.0} |", avg_rate(ts, i), avg_rate(&rr, i));
        }
        for l in ["R", "3", "5", "7", "9", "11", "13", "他"] {
            print!(" {:.0} |", p(lab.get(l).copied().unwrap_or(0), tot));
        }
        for k in ['O', 'T', 'L', '-'] {
            print!(" {:.0} |", p(kinds.get(&k).copied().unwrap_or(0), kt));
        }
        println!();
    }

    // 5. 2 つ目の主題 (ユーロビートのシンセリフ・チップチューンの主題 B)
    println!("\n## 5. 2 つ目の主題 (ある曲だけ)\n");
    println!(
        "| genre | 曲数 | 頭 段 8 一致 % | 頭 向き 8 一致 % | 和音の度数 8 一致 % | 1 つ目と頭 段 8 が同じ曲 % | 最頻の向き 8 (占有 %) |"
    );
    println!("|---|---:|---:|---:|---:|---:|---|");
    for (g, v) in &songs {
        let pairs: Vec<(&Theme, &Theme)> = v
            .iter()
            .filter_map(|x| Some((x.0.as_ref()?, x.1.as_ref()?)))
            .collect();
        if pairs.is_empty() {
            continue;
        }
        let d2: Vec<Dims> = pairs.iter().map(|p| dims(p.1)).collect();
        let col =
            |k: &str| collision(&d2.iter().map(|m| m[k].as_str()).collect::<Vec<_>>()) * 100.0;
        let same = pairs
            .iter()
            .filter(|p| dims(p.0)["b 頭 段 8"] == dims(p.1)["b 頭 段 8"])
            .count();
        let dirs: Vec<&str> = d2.iter().map(|m| m["c 頭 向き 8"].as_str()).collect();
        let top = counts(&dirs)[0];
        println!(
            "| {} | {} | {:.1} | {:.1} | {:.1} | {:.0} | `{}` ({:.0}) |",
            g.name(),
            pairs.len(),
            col("b 頭 段 8"),
            col("c 頭 向き 8"),
            col("d 頭 和音の度数 8"),
            same as f64 / pairs.len() as f64 * 100.0,
            top.0,
            top.1 as f64 / dirs.len() as f64 * 100.0
        );
    }

    // 6. 聴いて分かる例: 別のジャンル (初期) で頭の段の動き (8 小節) が同じ曲の組
    println!("\n## 6. 頭の段の動き (8 小節) が同じ曲の組 (別のジャンル。同じ高さだけの型は除く)\n");
    let mut by: BTreeMap<&str, Vec<Hit>> = BTreeMap::new();
    let keyed: Vec<(Genre, u64, &Theme, String)> = songs
        .iter()
        .flat_map(|(g, v)| {
            v.iter().enumerate().filter_map(move |(i, x)| {
                let t = x.0.as_ref()?;
                Some((*g, i as u64 + 1, t, dims(t)["b 頭 段 8"].clone()))
            })
        })
        .collect();
    for k in &keyed {
        if k.3.split(',').all(|x| x == "+0") || k.3.contains('?') {
            continue;
        }
        by.entry(k.3.as_str()).or_default().push((k.0, k.1, k.2));
    }
    let mut groups2: Vec<(&str, Vec<Hit>)> = by
        .into_iter()
        .filter(|(_, v)| {
            let mut gs: Vec<Genre> = v.iter().map(|x| x.0).collect();
            gs.dedup();
            gs.len() >= 2
        })
        .collect();
    groups2.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    for (pat, v) in groups2.iter().take(12) {
        let list: Vec<String> = v
            .iter()
            .take(8)
            .map(|(g, s, t)| {
                let hs: Vec<String> = t
                    .heads
                    .iter()
                    .zip(&t.cx)
                    .map(|(h, c)| {
                        h.midi
                            .map_or("?".into(), |m| format!("{}{}", chord_label(m, c), h.kind))
                    })
                    .collect();
                format!(
                    "{} {s} ({} {} 小節〜、{})",
                    g.name(),
                    t.sec,
                    t.at,
                    hs.join(" ")
                )
            })
            .collect();
        println!("- `{pat}` ({} 曲): {}", v.len(), list.join(" / "));
    }
    // 向き (8 小節) が全体で最も多い 2 つの型の曲 (ジャンルごとに 2 曲まで。小節頭の段 (主音から) と鳴り方)
    println!(
        "\n## 7. 頭の向き (8 小節) の多い型の曲 (ジャンルごとに 2 曲まで、頭の音の段と和音の度数)\n"
    );
    for pat in ["+-+-+-+", "-+-+-+-"] {
        let mut list = vec![];
        for (g, v) in &songs {
            let hit: Vec<String> = v
                .iter()
                .enumerate()
                .filter_map(|(i, x)| {
                    let t = x.0.as_ref()?;
                    let m = dims(t);
                    (m["c 頭 向き 8"] == pat).then(|| {
                        format!(
                            "{} {} ({} {} 小節〜、段 {} / 度数 {})",
                            g.name(),
                            i + 1,
                            t.sec,
                            t.at,
                            m["e 頭 主音からの段 8"],
                            m["d 頭 和音の度数 8"]
                        )
                    })
                })
                .take(2)
                .collect();
            list.extend(hit);
        }
        println!("- `{pat}`: {}", list.join(" / "));
    }
}
