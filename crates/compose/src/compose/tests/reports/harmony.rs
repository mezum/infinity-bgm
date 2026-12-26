//! 和声のレポート (衝突の箇所、コードの彩り、ビルドの進行、dim / sus、不自然な動き)

use super::super::harmony::*;
use crate::compose::*;

/// 衝突の箇所を表示する (`CLASH_DEBUG=1 CLASH=chiptune,103 cargo test --release -- --ignored clash_debug --nocapture`)
#[test]
#[ignore]
fn clash_debug() {
    let v = std::env::var("CLASH").unwrap_or("chiptune,103".into());
    let (g, seed) = v.split_once(',').unwrap();
    let s = generate(
        g.parse::<Genre>().unwrap(),
        seed.parse().unwrap(),
        &Options::default(),
    );
    println!("{:?}", clashes(&s));
    println!(
        "{}",
        s.to_yaml()
            .unwrap()
            .lines()
            .take_while(|l| !l.starts_with("clips"))
            .collect::<Vec<_>>()
            .join(
                "
"
            )
    );
}

/// コードの彩り・構成・長さのジャンル別の集計 (docs/harmony.md 8 章、docs/structure.md。
/// `cargo test --release -- --ignored chord_report --nocapture`)
#[test]
#[ignore]
fn chord_report() {
    let n = 60u64;
    println!(
        "| genre | 短調 | dim のある曲 | dim/曲 | 場所外の dim/曲 | sus のある曲 | sus/曲 | sus 拍/曲 | sus の最長 (小節) | 非ダイアトニック/曲 (割合) | 転調 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    let mut extra = vec![];
    for g in GENRES {
        let mut t = ChordColors::default();
        let (mut minor, mut with_dim, mut with_sus, mut modu) = (0, 0, 0, 0);
        let mut colors: BTreeMap<&str, usize> = BTreeMap::new();
        let mut forms: BTreeMap<String, usize> = BTreeMap::new();
        let mut durs = vec![];
        for seed in 1..=n {
            let p = plan_for(g.def(), seed, &Options::default());
            let s = generate(g, seed, &Options::default());
            let c = chord_colors(&s);
            if c.dims_misplaced > 0 {
                extra.push(format!("{g:?} {seed}: 場所外の dim {}", c.dims_misplaced));
            }
            minor += (s.key[0].scale.semis(2) == 3) as usize;
            with_dim += (c.dims > 0) as usize;
            with_sus += (c.sus > 0) as usize;
            modu += (s.key.len() > 1) as usize;
            t.chords += c.chords;
            t.dims += c.dims;
            t.dims_misplaced += c.dims_misplaced;
            t.sus += c.sus;
            t.sus_beats += c.sus_beats;
            t.sus_run = t.sus_run.max(c.sus_run);
            t.chromatic += c.chromatic;
            for k in p.colors.iter().chain(p.mods.iter().flat_map(|x| &x.fore)) {
                *colors.entry(k).or_default() += 1;
            }
            let form: Vec<String> = p
                .secs
                .iter()
                .map(|x| format!("{:?}{}", x.part, x.bars))
                .collect();
            *forms.entry(form.join(" ")).or_default() += 1;
            durs.push(s.bars as f64 * 240.0 / s.tempo[0].bpm);
        }
        let f = n as f64;
        let pct = |x: usize| format!("{:.0}%", 100.0 * x as f64 / f);
        println!(
            "| {g:?} | {} | {} | {:.2} | {:.2} | {} | {:.2} | {:.1} | {} | {:.1} ({:.2}) | {} |",
            pct(minor),
            pct(with_dim),
            t.dims as f64 / f,
            t.dims_misplaced as f64 / f,
            pct(with_sus),
            t.sus as f64 / f,
            t.sus_beats / f,
            t.sus_run,
            t.chromatic as f64 / f,
            t.chromatic as f64 / t.chords as f64,
            pct(modu)
        );
        durs.sort_by(f64::total_cmp);
        let mmss = |x: f64| format!("{}:{:02}", x as u32 / 60, x as u32 % 60);
        extra.push(format!(
            "{g:?}: 彩り {colors:?}\n  構成 {} 種 / 長さ {} / {} / {} (最短 / 中央 / 最長)",
            forms.len(),
            mmss(durs[0]),
            mmss(durs[durs.len() / 2]),
            mmss(durs[durs.len() - 1])
        ));
        for (k, v) in &forms {
            extra.push(format!("  {v:3} {k}"));
        }
    }
    for e in extra {
        println!("{e}");
    }
}

/// ビルドのコード進行の偏りを表にする (docs/harmony.md 9 章。
/// `cargo test --release -- --ignored build_report --nocapture`、シード数は BUILD_SEEDS (既定 100))
#[test]
#[ignore]
fn build_report() {
    let n: u64 = std::env::var("BUILD_SEEDS").map_or(100, |v| v.parse().unwrap());
    for g in GENRES {
        let obs: Vec<BuildObs> = (1..=n).flat_map(|s| observe_builds(g, s)).collect();
        let total = obs.len() as f64;
        let hist = |f: &dyn Fn(&BuildObs) -> String| {
            let mut c: BTreeMap<String, usize> = BTreeMap::new();
            for o in &obs {
                *c.entry(f(o)).or_default() += 1;
            }
            let mut v: Vec<(String, usize)> = c.into_iter().collect();
            v.sort_by_key(|x| std::cmp::Reverse(x.1));
            v
        };
        let fmt = |v: &[(String, usize)], k: usize| {
            v.iter()
                .take(k)
                .map(|(s, c)| format!("{s} {:.0}%", 100.0 * *c as f64 / total))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let progs = hist(&|o| o.bars.join(" | "));
        let shapes = hist(&|o| format!("{:?}", o.roots));
        println!("## {g:?}: ビルド {} 個 ({n} 曲)", obs.len());
        println!(
            "- 進行の種類 (計画のまま) {}、根音の列の種類 {}",
            progs.len(),
            shapes.len()
        );
        println!("- 型: {}", fmt(&hist(&|o| o.kind.to_string()), 12));
        println!("- 多い根音の列: {}", fmt(&shapes, 4));
        println!(
            "- 根音の動き: {}",
            fmt(&hist(&|o| o.contour.to_string()), 9)
        );
        println!("- 最後のコード: {}", fmt(&hist(&|o| o.last.to_string()), 9));
        println!(
            "- 次のセクションの頭への根音の動き (半音): {}",
            fmt(
                &hist(&|o| o.link.map_or("転調".into(), |d| d.to_string())),
                12
            )
        );
        let avg = |f: &dyn Fn(&BuildObs) -> f64| obs.iter().map(f).sum::<f64>() / total;
        // 型ごとの例 (最初に出た進行) と、メロディ・ベースの音の高さの種類の平均
        let mut kinds: Vec<&str> = obs.iter().map(|o| o.kind).collect();
        kinds.sort();
        kinds.dedup();
        for k in kinds {
            let v: Vec<&BuildObs> = obs.iter().filter(|o| o.kind == k).collect();
            let m = |f: &dyn Fn(&BuildObs) -> usize| {
                v.iter().map(|o| f(o) as f64).sum::<f64>() / v.len() as f64
            };
            println!(
                "  - {k}: 例 {} / メロディ {:.1} 音・ベース {:.1} 音",
                v[0].bars.join(" | "),
                m(&|o| o.mel),
                m(&|o| o.bass)
            );
        }
        println!(
            "- 1 小節あたりのコード数 前半 / 後半: {:.2} / {:.2}",
            avg(&|o| o.rate.0),
            avg(&|o| o.rate.1)
        );
        println!();
    }
}

/// サビ / ドロップの進行の種類と、ジャンルをまたいだ重なり (docs/harmony.md 14 章・docs/variety.md 12 章。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored --nocapture progression_report`、曲数は PROG_SEEDS (既定 100))。
/// 最初のドロップ相当の頭 8 小節を、和音 (度数表記) と根音の骨格 (主音からの半音。小節内の和音の数も含む) で比べる
#[test]
#[ignore]
fn progression_report() {
    let n: u64 = std::env::var("PROG_SEEDS").map_or(100, |v| v.parse().unwrap());
    // (ジャンル, 和音 8 小節, 骨格 8 小節, 骨格の頭 4 小節, 和声リズムの型)
    let songs: Vec<(Genre, String, String, String, &'static str)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || {
                    (1..=n)
                        .map(|seed| {
                            let p = plan_for(g.def(), seed, &Options::default());
                            let s = p
                                .secs
                                .iter()
                                .find(|s| s.kind() == SectionKind::Drop)
                                .unwrap();
                            let bars = &p.chords[s.at as usize - 1..][..8];
                            let skel: Vec<String> = bars
                                .iter()
                                .map(|b| {
                                    b.split_whitespace()
                                        .map(|c| chord_root(p.scale, c).to_string())
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                })
                                .collect();
                            (
                                g,
                                bars.join(" | "),
                                skel.join(" | "),
                                skel[..4].join(" | "),
                                p.hook_shape,
                            )
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    type Song = (Genre, String, String, String, &'static str);
    type Key = fn(&Song) -> &String;
    let dims: [(&str, Key); 3] = [
        ("和音 8 小節", |x| &x.1),
        ("骨格 8 小節", |x| &x.2),
        ("骨格 頭 4 小節", |x| &x.3),
    ];
    // 値ごとに出てくるジャンル
    let owners = |k: Key| {
        let mut m: BTreeMap<&String, std::collections::BTreeSet<&str>> = BTreeMap::new();
        for x in &songs {
            m.entry(k(x)).or_default().insert(x.0.name());
        }
        m
    };
    let own: Vec<_> = dims.iter().map(|d| owners(d.1)).collect();
    println!(
        "| genre | {} | 和声リズムの型 |\n|---|{}---|",
        dims.map(|d| format!("{} 種類 / 最頻 / 他ジャンルと共有", d.0))
            .join(" | "),
        "---|".repeat(dims.len())
    );
    for g in GENRES {
        let v: Vec<&Song> = songs.iter().filter(|x| x.0 == g).collect();
        let cells: Vec<String> = dims
            .iter()
            .zip(&own)
            .map(|(d, o)| {
                let mut c: BTreeMap<&String, usize> = BTreeMap::new();
                for x in &v {
                    *c.entry(d.1(x)).or_default() += 1;
                }
                let shared = v.iter().filter(|x| o[d.1(x)].len() > 1).count();
                format!(
                    "{} / {}% / {:.0}%",
                    c.len(),
                    100 * c.values().max().unwrap() / v.len(),
                    100.0 * shared as f64 / v.len() as f64
                )
            })
            .collect();
        let shapes: Vec<String> = crate::compose::harmony::HOOK_SHAPES
            .iter()
            .map(|k| format!("{k} {}", v.iter().filter(|x| x.4 == *k).count()))
            .collect();
        println!("| {g:?} | {} | {} |", cells.join(" | "), shapes.join(" / "));
    }
    let total = songs.len() as f64;
    for (d, o) in dims.iter().zip(&own) {
        let shared = songs.iter().filter(|x| o[d.1(x)].len() > 1).count();
        let mut top: Vec<(&&String, &std::collections::BTreeSet<&str>)> = o.iter().collect();
        top.sort_by_key(|x| std::cmp::Reverse(x.1.len()));
        println!(
            "\n{}: 全ジャンルで {} 種類、他ジャンルと共有する曲 {:.0}%。多くのジャンルに出るもの: {}",
            d.0,
            o.len(),
            100.0 * shared as f64 / total,
            top.iter()
                .take(5)
                .map(|(k, gs)| format!("`{k}` ({} ジャンル)", gs.len()))
                .collect::<Vec<_>>()
                .join("、")
        );
    }
}

// ---------------------------------------------------------------------------
// dim / sus の使われ方 (docs/harmony.md 10 章)
// ---------------------------------------------------------------------------

/// 度数風の和音名 (主音からの半音と構成音から。ログ用)
fn spice_name((r, t): &(i32, Vec<i32>)) -> String {
    const N: [&str; 12] = [
        "I", "bII", "II", "bIII", "III", "IV", "#IV", "V", "bVI", "VI", "bVII", "VII",
    ];
    let q = match t.as_slice() {
        [0, 4, 7] => "",
        [0, 3, 7] => "m",
        [0, 4, 7, 10] => "7",
        [0, 3, 7, 10] => "m7",
        [0, 4, 7, 11] => "M7",
        [0, 2, 7] => "sus2",
        [0, 5, 7] => "sus4",
        [0, 5, 7, 10] => "7sus4",
        [0, 3, 6] => "dim",
        [0, 3, 6, 9] => "dim7",
        [0, 3, 6, 10] => "m7b5",
        [0, 4, 8] => "aug",
        [0, 4, 7, 9] => "6",
        _ => "?",
    };
    format!("{}{q}", N[*r as usize])
}

/// sus / dim の数と、不自然になりうる型の数を表にする。SPICE_GENRE を付けると、そのジャンルの全出現を前後の和音・
/// ベース・メロディつきで並べる (`SPICE_GENRE=eurobeat cargo test --release -- --ignored spice_report --nocapture`)
#[test]
#[ignore]
fn spice_report() {
    let n: u64 = std::env::var("SPICE_SEEDS").map_or(60, |v| v.parse().unwrap());
    let detail = std::env::var("SPICE_GENRE").ok();
    for (g, songs) in spice_songs(n) {
        let all: Vec<&stats::Spice> = songs.iter().flatten().collect();
        let sus: Vec<&&stats::Spice> = all.iter().filter(|x| x.kind.contains("sus")).collect();
        let dim: Vec<&&stats::Spice> = all.iter().filter(|x| !x.kind.contains("sus")).collect();
        let songs_with = |f: &dyn Fn(&stats::Spice) -> bool| {
            songs.iter().filter(|v| v.iter().any(f)).count() as f64 / songs.len() as f64
        };
        let zero = songs.iter().filter(|v| v.is_empty()).count() as f64 / songs.len() as f64;
        println!(
            "## {g:?} ({n} 曲): dim のある曲 {:.0}%・sus のある曲 {:.0}%・どちらも無い曲 {:.0}%、1 曲あたり dim {:.2}・sus {:.2}",
            100.0 * songs_with(&|x| !x.kind.contains("sus")),
            100.0 * songs_with(&|x| x.kind.contains("sus")),
            100.0 * zero,
            dim.len() as f64 / n as f64,
            sus.len() as f64 / n as f64
        );
        println!(
            "- sus: 未解決 {}・メロディの 3 度とぶつかる {}・メロディが sus の音 {} / {}",
            sus.iter().filter(|x| !x.resolved).count(),
            sus.iter().filter(|x| x.melody_third).count(),
            sus.iter().filter(|x| x.melody_sus).count(),
            sus.len()
        );
        println!(
            "- dim: 次へ半音で上がらない {}・前から 2 度以内で来ない {}・ベースが根音を弾かない {}・メロディが構成音 / 解決先以外 {} / {}",
            dim.iter().filter(|x| !x.to_next_semitone).count(),
            dim.iter().filter(|x| !x.from_prev_step).count(),
            dim.iter().filter(|x| !x.bass_root).count(),
            dim.iter().filter(|x| x.melody_foreign > 0).count(),
            dim.len()
        );
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for x in &all {
            let at = if x.section.contains("key") {
                x.section.split(" (").next().unwrap().to_string() + " (key)"
            } else {
                x.section.split(' ').next().unwrap().to_string()
            };
            *kinds.entry(format!("{} @ {at}", x.kind)).or_default() += 1;
        }
        println!("- 種類 @ セクション: {kinds:?}");
        if detail
            .as_deref()
            .is_some_and(|d| d.parse::<Genre>().ok() == Some(g))
        {
            for (si, v) in songs.iter().enumerate() {
                for x in v {
                    let name =
                        |c: &Option<(i32, Vec<i32>)>| c.as_ref().map_or("-".into(), spice_name);
                    println!(
                        "  seed {:>2} 小節 {:>3}+{:.0} {:<16} {} → {} → {} ({:.0} 拍) 解決 {} メロ3度 {} 半音↑ {} 前2度 {} ベース根音 {} ベース {:?} メロ {:?}",
                        si + 1,
                        x.bar,
                        x.beat,
                        x.section.chars().take(16).collect::<String>(),
                        name(&x.prev),
                        spice_name(&x.this),
                        name(&x.next),
                        x.beats,
                        x.resolved as u8,
                        x.melody_third as u8,
                        x.to_next_semitone as u8,
                        x.from_prev_step as u8,
                        x.bass_root as u8,
                        x.bass,
                        x.melody
                    );
                }
            }
        }
    }
}

/// dim / sus 以外で不自然になりうる動き (`SPICE_SEEDS`、既定 60): 非ダイアトニックの和音の前後の組の上位と、
/// 根音が三全音で動く箇所、解決しないセカンダリードミナント (長三和音・属七の非ダイアトニックで、次の根音が 4 度上でない)
#[test]
#[ignore]
fn motion_report() {
    let n: u64 = std::env::var("SPICE_SEEDS").map_or(60, |v| v.parse().unwrap());
    for g in GENRES {
        let mut pairs: BTreeMap<String, usize> = BTreeMap::new();
        let (mut tritone, mut unresolved, mut chroma, mut total) = (0, 0, 0, 0);
        for seed in 1..=n {
            let v = stats::chord_seq(&generate(g, seed, &Options::default()));
            for w in v.windows(3) {
                let (a, b, c) = (&w[0], &w[1], &w[2]);
                total += 1;
                if (b.1 - a.1).rem_euclid(12) == 6 {
                    tritone += 1;
                }
                if !b.3 {
                    continue;
                }
                chroma += 1;
                let dom = b.2.starts_with(&[0, 4, 7]) && (b.2.len() == 3 || b.2[3] == 10);
                if dom && (c.1 - b.1).rem_euclid(12) != 5 {
                    unresolved += 1;
                }
                let name = |x: &(u32, i32, Vec<i32>, bool)| spice_name(&(x.1, x.2.clone()));
                *pairs
                    .entry(format!("{} → {} → {}", name(a), name(b), name(c)))
                    .or_default() += 1;
            }
        }
        let mut top: Vec<(String, usize)> = pairs.into_iter().collect();
        top.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!(
            "## {g:?}: 和音 {total}、非ダイアトニック {chroma}、根音の三全音の動き {tritone}、4 度上へ解決しない長三和音・属七の非ダイアトニック {unresolved}"
        );
        for (k, c) in top.iter().take(15) {
            println!("  {c:>4} {k}");
        }
    }
}

/// 転調の位置と直前の演出の集計 (docs/harmony.md 7 章。`MOD_SEEDS` 既定 120、`MOD_VERBOSE=1` で曲ごと。
/// `cargo test --release -- --ignored modulation_report --nocapture`)
#[test]
#[ignore]
fn modulation_report() {
    let n: u64 = std::env::var("MOD_SEEDS").map_or(120, |v| v.parse().unwrap());
    let verbose = std::env::var("MOD_VERBOSE").is_ok();
    println!(
        "| genre | 転調 | セクションの頭 | セクションの途中 | 直前のセクション | 直前 2 小節に新しいキーの V | スネアのロール・フィル | ライザー・吸い込み | キックを抜く・キメ |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    for g in GENRES {
        let (mut total, mut head, mut mid) = (0, 0, 0);
        let mut prevs: BTreeMap<String, usize> = BTreeMap::new();
        let (mut has_v, mut snare, mut fx, mut stop) = (0, 0, 0, 0);
        for seed in 1..=n {
            let p = plan_for(g.def(), seed, &Options::default());
            // 上げる転調 (無ければ最後の転調)
            let Some(&crate::compose::harmony::Mod { bar: m, semis, .. }) = p.mods.last() else {
                continue;
            };
            let fore = &p.mods.last().unwrap().fore;
            let s = generate(g, seed, &Options::default());
            total += 1;
            let i = p
                .secs
                .iter()
                .position(|x| x.at <= m && m < x.end())
                .unwrap();
            let at_head = p.secs[i].at == m;
            let prev = if at_head {
                format!("{:?}", p.secs[i - 1].part)
            } else {
                format!("{:?} の途中", p.secs[i].part)
            };
            if at_head {
                head += 1;
            } else {
                mid += 1;
            }
            *prevs.entry(prev.clone()).or_default() += 1;
            // 直前 2 小節のコード (旧キーの度数) に新しいキーの V を根音にするものがあるか
            let v_root = (semis + 7).rem_euclid(12);
            let two: Vec<String> = (m - 2..m)
                .map(|b| p.chords[b as usize - 1].clone())
                .collect();
            let v = two.iter().any(|b| {
                b.split_whitespace()
                    .any(|c| super::super::harmony::chord_root(p.scale, c) == v_root)
            });
            has_v += v as usize;
            let sn: Vec<String> = (m - 2..m)
                .flat_map(|b| clips_over(&s, "snare", b))
                .collect();
            let rolled = sn
                .iter()
                .any(|c| c.starts_with("roll") || c.starts_with("fill"));
            snare += rolled as usize;
            let riser: usize = ["riser", "rev_crash", "chip_sweep", "uplift"]
                .iter()
                .map(|t| clips_over(&s, t, m - 1).len())
                .sum();
            fx += (riser > 0) as usize;
            let kick = clips_over(&s, "kick", m - 1);
            let stopped = p.kime == Some(m - 1) || !kick.iter().any(|c| c == "four");
            stop += stopped as usize;
            if verbose {
                println!(
                    "{g:?} {seed}: bar {m} +{semis} {prev} | {} | snare {sn:?} | fx {riser} | kick {kick:?} | {:?}",
                    two.join(" | "),
                    fore
                );
            }
        }
        let prevs: Vec<String> = prevs.iter().map(|(k, v)| format!("{k} {v}")).collect();
        println!(
            "| {g:?} | {total}/{n} | {head} | {mid} | {} | {has_v} | {snare} | {fx} | {stop} |",
            prevs.join("、")
        );
    }
}

/// 転調の直前の小節でベース (bass / sub / tri) が止まる経路の集計 (docs/harmony.md 7.6。
/// `MOD_SEEDS=100 cargo test --release -- --ignored modulation_bass_report --nocapture`、`MOD_VERBOSE=1` で曲ごと)
#[test]
#[ignore]
fn modulation_bass_report() {
    let n: u64 = std::env::var("MOD_SEEDS").map_or(100, |v| v.parse().unwrap());
    let verbose = std::env::var("MOD_VERBOSE").is_ok();
    for g in GENRES {
        let (mut total, mut gap, mut kime, mut silent, mut four_stop) = (0, 0, 0, 0, 0);
        let mut why: BTreeMap<String, usize> = BTreeMap::new();
        let mut beat4: Vec<f64> = vec![];
        for seed in 1..=n {
            let p = plan_for(g.def(), seed, &Options::default());
            let Some(m) = p.mods.last().map(|x| x.bar) else {
                continue;
            };
            let s = generate(g, seed, &Options::default());
            total += 1;
            let prev = p.secs.iter().rfind(|x| x.end() == m).unwrap();
            // ギャップ: 直前の小節で入力ゲインを絞る
            let has_gap = s.tracks.iter().any(|t| {
                t.clips
                    .iter()
                    .any(|c| c.param.as_deref() == Some("input") && c.at.bar == m - 1)
            });
            gap += has_gap as usize;
            kime += (p.kime == Some(m - 1)) as usize;
            four_stop += clips_over(&s, "kick", m - 1)
                .iter()
                .any(|c| c == "four_stop") as usize;
            let end = (m - 1) as f64 * 4.0;
            let mut tail = 0.0f64;
            let mut info = vec![];
            for t in ["bass", "sub", "tri"] {
                if let Some(e) = stats::expand(&s, t)
                    .iter()
                    .filter(|e| e.beat < end && e.beat + e.dur > end - 4.0)
                    .map(|e| e.beat + e.dur)
                    .reduce(f64::max)
                {
                    tail = tail.max(e.min(end) - (end - 4.0));
                }
                let Some(tr) = s.tracks.iter().find(|x| x.name == t) else {
                    continue;
                };
                let autos: Vec<String> = tr
                    .clips
                    .iter()
                    .filter(|c| c.param.is_some())
                    .filter(|c| {
                        let len = (s.clips[&c.clip].body_len() / 4.0).ceil() as u32 * c.loops;
                        c.at.bar < m && c.at.bar + len.max(1) >= m
                    })
                    .map(|c| format!("{}={}", c.param.as_deref().unwrap(), c.clip))
                    .collect();
                info.push(format!("{t} {:?} {autos:?}", clips_over(&s, t, m - 1)));
            }
            // キックの 4 拍目の抜きがベースの聞こえ方を損ねないか: ベース (と sub) だけを描画し (キックは音量 0 で
            // サイドチェインの検出元として残す)、直前の小節の 4 拍目と 1〜3 拍目の RMS を比べる
            if g != Genre::Chiptune && tail >= 4.0 {
                let mut x = super::super::structure::excerpt(&s, prev.at, m);
                for t in &mut x.tracks {
                    if t.name == "kick" {
                        t.volume = 0.0;
                        t.clips.retain(|c| c.param.as_deref() != Some("volume"));
                    } else if !matches!(t.name.as_str(), "bass" | "sub") {
                        t.clips.clear();
                    }
                }
                let pcm = crate::render(&x).unwrap().pcm;
                let spb = 60.0 / x.tempo[0].bpm * 48_000.0;
                let at = |beat: f64| (((m - prev.at - 1) as f64 * 4.0 + beat) * spb) as usize * 2;
                let d = super::super::common::rms_db(&pcm[at(3.0)..at(4.0)])
                    - super::super::common::rms_db(&pcm[at(0.0)..at(3.0)]);
                if clips_over(&s, "kick", m - 1)
                    .iter()
                    .any(|c| c == "four_stop")
                {
                    beat4.push(d);
                }
            }
            let cut = tail < 4.0;
            silent += cut as usize;
            if cut {
                let k = if has_gap {
                    "gap".into()
                } else if p.kime == Some(m - 1) {
                    "kime".into()
                } else {
                    format!("{:?} {}", prev.part, info.join(" / "))
                };
                *why.entry(k).or_default() += 1;
            }
            if verbose {
                println!(
                    "{g:?} {seed}: bar {m} {:?} {:?} tail {tail:.2} | {}",
                    prev.part,
                    prev.var,
                    info.join(" / ")
                );
            }
        }
        println!(
            "{g:?}: 転調 {total} / ギャップ {gap} / キメ {kime} / four_stop {four_stop} / 最後の拍でベースが止まる {silent}"
        );
        for (k, v) in &why {
            println!("  {v}: {k}");
        }
        if !beat4.is_empty() {
            beat4.sort_by(f64::total_cmp);
            println!(
                "  four_stop の小節のベース: 4 拍目 − 1〜3 拍目 最小 {:.1} / 中央 {:.1} / 最大 {:.1} dB ({} 曲)",
                beat4[0],
                beat4[beat4.len() / 2],
                beat4[beat4.len() - 1],
                beat4.len()
            );
        }
    }
}

/// ベースライン (コードのベース音の並び) と分数コードの集計 (docs/harmony.md 12 章。
/// `BASS_SEEDS=100 cargo test --release -- --ignored bass_report --nocapture`)
#[test]
#[ignore]
fn bass_report() {
    use super::super::harmony::{bass_songs, leap_class};
    let n: u64 = std::env::var("BASS_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    println!(
        "| genre | 動き | 同音 | 1〜2 | 3〜4 | 5 | 6〜7 | 8〜 | 4 度超 (6〜) | セクション頭への 4 度超 | 4 度超のうち転回形で順次にできる | 分数コード/曲 | 分数コードのある曲 | 3 度 / 5 度 / 7 度 / 構成音外 | 前後が順次か保留 | セクション頭・最後の和音 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for (g, songs) in bass_songs(n) {
        let mut cls = [0usize; 6];
        let (mut moves, mut head_leaps, mut heads, mut fixable) = (0, 0, 0, 0);
        let (mut slash, mut with_slash, mut kinds, mut ctx_ok, mut bad_place) =
            (0, 0, [0usize; 4], 0, 0);
        for v in &songs {
            with_slash += v.iter().any(|b| b.slash.is_some()) as usize;
            for (i, b) in v.iter().enumerate() {
                if let Some(x) = b.slash {
                    slash += 1;
                    let k = (0..b.len)
                        .position(|j| b.tones[j] == x)
                        .map_or(3, |j| (j - 1).min(2));
                    kinds[k] += 1;
                    let pd = i.checked_sub(1).map(|j| b.midi - v[j].midi);
                    let nd = v.get(i + 1).map(|c| c.midi - b.midi);
                    if pd.is_none_or(|d| d.abs() <= 2) && nd.is_none_or(|d| d.abs() <= 2) {
                        ctx_ok += 1;
                    }
                    let last = v.get(i + 1).is_none_or(|c| c.head);
                    if b.head || last {
                        bad_place += 1;
                    }
                }
                if i == 0 {
                    continue;
                }
                let d = b.midi - v[i - 1].midi;
                moves += 1;
                cls[leap_class(d)] += 1;
                if b.head {
                    heads += 1;
                    head_leaps += (d.abs() > 5) as usize;
                }
                // 4 度を超える跳躍のうち、この和音の 3 度 / 5 度をベースにすると (直前のベースに最も近い高さで)
                // 前後とも 2 半音以内になるもの
                if d.abs() > 5
                    && let Some(nx) = v.get(i + 1)
                {
                    let p = v[i - 1].midi;
                    let root = b.midi - b.slash.unwrap_or(0);
                    fixable += (1..b.len.min(3)).any(|j| {
                        let x = p + (root + b.tones[j] - p + 6).rem_euclid(12) - 6;
                        (x - p).abs() <= 2 && (nx.midi - x).abs() <= 2
                    }) as usize;
                }
            }
        }
        let pc = |x: usize| format!("{:.0}%", 100.0 * x as f64 / moves.max(1) as f64);
        let leaps = cls[4] + cls[5];
        println!(
            "| {g:?} | {moves} | {} | {} | {} | {} | {} | {} | {} | {head_leaps}/{heads} | {fixable}/{leaps} | {:.2} | {:.0}% | {}/{}/{}/{} | {ctx_ok}/{slash} | {bad_place} |",
            pc(cls[0]),
            pc(cls[1]),
            pc(cls[2]),
            pc(cls[3]),
            pc(cls[4]),
            pc(cls[5]),
            pc(leaps),
            slash as f64 / songs.len() as f64,
            100.0 * with_slash as f64 / songs.len() as f64,
            kinds[0],
            kinds[1],
            kinds[2],
            kinds[3],
        );
    }
}

/// 転回形の文脈 (前のコード → 分数コード → 次のコード) の多いもの (ジャンル別。
/// `BASS_SEEDS=100 cargo test --release -- --ignored inversion_contexts --nocapture`)
#[test]
#[ignore]
fn inversion_contexts() {
    let n: u64 = std::env::var("BASS_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    for g in GENRES {
        let mut m: BTreeMap<String, usize> = BTreeMap::new();
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            let minor = s.key[0].scale.semis(2) == 3;
            let toks: Vec<String> = s
                .chords
                .iter()
                .flat_map(|c| c.prog.0.iter().flatten().map(|x| x.to_string()))
                .collect();
            for i in 1..toks.len().saturating_sub(1) {
                if toks[i].contains('/') && toks[i - 1] != toks[i] {
                    let mut j = i + 1;
                    while j + 1 < toks.len() && toks[j] == toks[i] {
                        j += 1;
                    }
                    let k = format!(
                        "{} {} → {} → {}",
                        if minor { "短" } else { "長" },
                        toks[i - 1],
                        toks[i],
                        toks[j]
                    );
                    *m.entry(k).or_default() += 1;
                }
            }
        }
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        let total: usize = v.iter().map(|x| x.1).sum();
        let top: Vec<String> = v.iter().take(12).map(|(k, c)| format!("{k} {c}")).collect();
        println!("{g:?} ({total}): {}", top.join(" / "));
    }
}

/// ベースラインの跳躍の内訳と音域 (docs/harmony.md 12.6。`BASS_SEEDS=100 cargo test --release -- --ignored bass_range_report --nocapture`)。
/// 4 度超 (6 半音〜) の跳躍のうち、オクターブを変えれば 5 半音以内になるもの・セクション頭 / ブロック頭へのもの、
/// コードのベース音の主音からの範囲、鳴るベース (bass・sub・tri) の音域 (MIDI。括弧は 5% / 95% 点)
#[test]
#[ignore]
fn bass_range_report() {
    use super::super::harmony::bass_songs;
    let n: u64 = std::env::var("BASS_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    println!(
        "| genre | 動き | 4 度超 | うちオクターブで 5 半音以内にできる | セクション頭への 4 度超 | ブロック頭への 4 度超 | 主音からの範囲 | bass の音域 | sub の音域 | tri の音域 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|");
    let pct = |v: &mut Vec<i32>| -> String {
        if v.is_empty() {
            return "-".into();
        }
        v.sort();
        let q = |f: f64| v[((v.len() - 1) as f64 * f) as usize];
        format!("{}〜{} ({} / {})", v[0], v[v.len() - 1], q(0.05), q(0.95))
    };
    for (g, v) in bass_songs(n) {
        let (mut moves, mut leaps, mut oct, mut head, mut strong) = (0, 0, 0, 0, 0);
        for line in &v {
            for i in 1..line.len() {
                let d = line[i].midi - line[i - 1].midi;
                moves += 1;
                if d.abs() > 5 {
                    leaps += 1;
                    oct += (((d + 6).rem_euclid(12) - 6).abs() <= 5) as usize;
                    head += line[i].head as usize;
                    strong += (line[i].strong && !line[i].head) as usize;
                }
            }
        }
        let (mut rel, mut bass, mut sub, mut tri) = (vec![], vec![], vec![], vec![]);
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            for b in stats::bass_line(&s) {
                if b.kind == SectionKind::Setup {
                    continue;
                }
                let k = s.key.iter().rfind(|k| k.at.bar <= b.bar).unwrap();
                rel.push(b.midi - k.root.midi);
            }
            for (name, out) in [("bass", &mut bass), ("sub", &mut sub), ("tri", &mut tri)] {
                out.extend(stats::expand(&s, name).iter().map(|e| e.midi));
            }
        }
        let p = |x: usize| format!("{:.1}%", 100.0 * x as f64 / moves.max(1) as f64);
        println!(
            "| {g:?} | {moves} | {} | {} | {} | {} | {} | {} | {} | {} |",
            p(leaps),
            p(oct),
            p(head),
            p(strong),
            pct(&mut rel),
            pct(&mut bass),
            pct(&mut sub),
            pct(&mut tri),
        );
    }
}

/// 和音のパートを chord_near にした前後 (同じ譜面の chord_near を chord に戻したもの = 前) の、曲全体の RMS・peak (dBFS)・
/// 120 Hz 未満と 120–500 Hz の割合 (dB)。chord_near を使うジャンル × 5 曲
/// (docs/harmony.md 13 章。`cargo test --release -- --ignored voicing_loudness --nocapture`)
#[test]
#[ignore]
fn voicing_loudness() {
    use super::super::common::{SEEDS, measure};
    let jobs: Vec<(Genre, u64)> = GENRES
        .into_iter()
        .filter(|&g| g != Genre::Chiptune)
        .flat_map(|g| SEEDS.map(|s| (g, s)))
        .collect();
    let rows: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let after = generate(g, seed, &Options::default());
                    let mut before = after.clone();
                    for p in before.tracks.iter_mut().flat_map(|t| &mut t.clips) {
                        if p.follow == Follow::ChordNear {
                            p.follow = Follow::Chord;
                        }
                    }
                    let m = |s: &Score| {
                        let pcm = crate::render(s).unwrap().pcm;
                        let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                        let x = measure(&pcm);
                        (x.rms_db, 20.0 * (peak as f64).log10(), x.bands[0], x.bands[1])
                    };
                    let (a, b) = (m(&before), m(&after));
                    format!(
                        "| {g:?} | {seed} | {:.2} → {:.2} | {:.2} → {:.2} | {:.2} → {:.2} | {:.2} → {:.2} |",
                        a.0, b.0, a.1, b.1, a.2, b.2, a.3, b.3
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("| genre | seed | RMS | peak | <120 | 120–500 |\n|---|---|---|---|---|---|");
    for r in rows {
        println!("{r}");
    }
}

/// コードのパートの和音の並べ方: ジャンル × トラック × 追従のモードごとの、和音の変わり目のトップノートの跳躍
/// (平均・90 パーセンタイル・最大・5 半音を超える割合)・各声部の移動量の平均・最低音の平均 (MIDI)
/// (docs/harmony.md 13 章。`cargo test --release -- --ignored voicing_report --nocapture`)
#[test]
#[ignore]
fn voicing_report() {
    use super::super::harmony::voice_moves;
    let n = 20u64;
    println!(
        "| genre | track | follow | 変わり目 | top 平均 | top p90 | top 最大 | top >5 | 声部の移動 | 最低音 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for g in GENRES {
        type Row = (Vec<i32>, f64, f64, usize);
        let mut rows: BTreeMap<(String, String), Row> = BTreeMap::new();
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            for t in &s.tracks {
                let Some(p) = t.clips.iter().find(|p| p.param.is_none()) else {
                    continue;
                };
                let v = voice_moves(&s, &t.name);
                if v.is_empty() {
                    continue;
                }
                let vs = stats::chord_voicings(&s, &t.name);
                // VOICING_DEBUG=<トラック名>: そのトラックの 6 半音を超えるトップノートの跳躍の箇所 (拍) を表示
                if std::env::var("VOICING_DEBUG").is_ok_and(|x| x == t.name) {
                    for x in v.iter().filter(|x| x.1 > 6) {
                        let i = vs.iter().position(|y| y.0 == x.0).unwrap();
                        println!("{g:?} {seed} 拍 {}: {:?} → {:?}", x.0, vs[i - 1].1, vs[i].1);
                    }
                }
                let r = rows
                    .entry((t.name.clone(), format!("{:?}", p.follow)))
                    .or_default();
                r.0.extend(v.iter().map(|x| x.1));
                r.1 += v.iter().map(|x| x.2).sum::<f64>();
                r.2 += vs.iter().map(|x| x.1[0] as f64).sum::<f64>() / vs.len() as f64;
                r.3 += 1;
            }
        }
        for ((t, f), (mut tops, mv, low, songs)) in rows {
            tops.sort();
            let k = tops.len();
            println!(
                "| {g:?} | {t} | {f} | {k} | {:.2} | {} | {} | {:.2} | {:.2} | {:.1} |",
                tops.iter().sum::<i32>() as f64 / k as f64,
                tops[k * 9 / 10],
                tops[k - 1],
                tops.iter().filter(|&&x| x > 5).count() as f64 / k as f64,
                mv / k as f64,
                low / songs as f64
            );
        }
    }
}
