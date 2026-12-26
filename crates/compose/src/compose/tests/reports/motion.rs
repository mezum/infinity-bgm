//! 主題の音の動き方 (docs/melody.md 6.20): 同じジャンルの別の seed の主題どうしで音程の並びがどれだけ同じか (モチーフの
//! 音程差の列・向きの列・頂点と底の位置の一致の確率、種類の数、最頻の型の占有率) と、旋律の規則 (跳躍のあとの反対向きの順次・
//! 慣性・フレーズの大きな向き・順次の下降での着地・シーケンス) の達成度。譜面の作曲だけ (描画しない)。音高はスケールの段数。
//! `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose --features reports -- --test-threads=3 --ignored --nocapture theme_motion_report`
//! (曲数は `CHARACTER_SEEDS`、既定 50)

use crate::compose::*;
use std::collections::BTreeMap;

/// 主題 (最初のドロップ・サビ・主題 A の頭 16 小節の lead) の (16 分位置, 段数)。仕上げ (`tidy`) の後。
/// 連打の 2 打目以降 (ユーロビートの刻み) は除く
pub(super) fn theme_line(g: Genre, seed: u64) -> Vec<(i32, i32)> {
    theme_notes(g, seed).0
}

/// [`theme_line`] と、和声との関係の数 (強拍の数, うちコードトーン, うちコードトーンかぶつからない音,
/// 非和声音の数, うち前後とも 2 度で繋がる, うち片側だけ 2 度)。強拍は 1・3 拍目の頭
fn theme_notes(g: Genre, seed: u64) -> (Vec<(i32, i32)>, [usize; 6]) {
    let p = plan_for(g.def(), seed, &Options::default());
    let h = Harm::new(p.scale, &p.chords);
    let mel = compose_melody(&p, &h, &mut Rng::new(mixed_seed(g.def(), seed), "melody"));
    let part = if p.genre.family == Family::Chip {
        ThemeA
    } else {
        Drop
    };
    let s = p.secs.iter().find(|s| s.part == part).unwrap();
    let (a, b) = (s.t(), s.t() + s.bars.min(16) as i32 * BAR);
    let mut notes = mel.tracks.get("lead").map_or(vec![], |mt| mt.notes.clone());
    melody::tidy(&h, &mut notes);
    let mut v: Vec<(i32, i32)> = vec![];
    let ns: Vec<&melody::Note> = notes
        .iter()
        .filter(|n| {
            (a..b).contains(&n.start)
                && !matches!(n.role, melody::Role::Repeat | melody::Role::Roll32)
        })
        .collect();
    let mut c = [0usize; 6];
    for (i, n) in ns.iter().enumerate() {
        let ct = h.is_ct(n.start, n.step);
        if n.start % (8 * S16) == 0 {
            c[0] += 1;
            c[1] += ct as usize;
            c[2] += (ct || !h.rubs(n.start, n.step)) as usize;
        }
        if !ct {
            c[3] += 1;
            let joined = |x: &melody::Note, y: &melody::Note| y.start - x.end() <= 2 * S16;
            let st =
                |x: &melody::Note, y: &melody::Note| joined(x, y) && (x.step - y.step).abs() == 1;
            let l = i > 0 && st(ns[i - 1], n);
            let r = ns.get(i + 1).is_some_and(|q| st(n, q));
            c[4] += (l && r) as usize;
            c[5] += (l != r) as usize;
        }
    }
    for n in ns {
        let x = ((n.start - a) / S16, n.step);
        match v.last_mut() {
            Some(l) if l.0 == x.0 => l.1 = l.1.max(x.1),
            _ => v.push(x),
        }
    }
    (v, c)
}

struct Song {
    cat: BTreeMap<&'static str, String>,
    /// 規則の (当てはまった数, 機会の数)
    rate: BTreeMap<&'static str, (usize, usize)>,
}

fn ivs(v: &[(i32, i32)]) -> Vec<i32> {
    v.windows(2).map(|w| w[1].1 - w[0].1).collect()
}

fn ivs_str(v: &[(i32, i32)]) -> String {
    ivs(v)
        .iter()
        .map(|d| format!("{d:+}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// 4 小節の大きな向き: 最初の小節・中の 2 小節・最後の小節の平均の高さで分ける
fn arc(v: &[(i32, i32)]) -> &'static str {
    let mean = |f: i32, t: i32| {
        let x: Vec<f64> = v
            .iter()
            .filter(|n| (f * 16..t * 16).contains(&n.0))
            .map(|n| n.1 as f64)
            .collect();
        (!x.is_empty()).then(|| x.iter().sum::<f64>() / x.len() as f64)
    };
    let (Some(a), Some(b), Some(c)) = (mean(0, 1), mean(1, 3), mean(3, 4)) else {
        return "?";
    };
    if b - a.max(c) >= 1.0 {
        "山"
    } else if a.min(c) - b >= 1.0 {
        "谷"
    } else if c - a >= 1.5 {
        "上昇"
    } else if a - c >= 1.5 {
        "下降"
    } else {
        "平坦"
    }
}

fn song(g: Genre, seed: u64) -> Song {
    let (v, c) = theme_notes(g, seed);
    let bars = |f: i32, t: i32| -> Vec<(i32, i32)> {
        v.iter()
            .filter(|n| (f * 16..t * 16).contains(&n.0))
            .map(|n| (n.0 - f * 16, n.1))
            .collect()
    };
    let mut cat = BTreeMap::new();
    cat.insert("モチーフ 1 小節の音程", ivs_str(&bars(0, 1)));
    cat.insert("モチーフ 2 小節の音程", ivs_str(&bars(0, 2)));
    let dirs = |v: &[(i32, i32)]| -> String {
        ivs(v)
            .iter()
            .map(|d| match d.signum() {
                1 => '+',
                -1 => '-',
                _ => '=',
            })
            .collect()
    };
    cat.insert("モチーフ 1 小節の向き", dirs(&bars(0, 1)));
    cat.insert("モチーフ 2 小節の向き", dirs(&bars(0, 2)));
    cat.insert("主題 8 小節の向き", dirs(&bars(0, 8)));
    // 輪郭: 最高音・最低音が最初に出る小節 (16 小節)
    let top = v
        .iter()
        .max_by_key(|n| (n.1, -n.0))
        .map_or(-1, |n| n.0 / 16);
    let low = v.iter().min_by_key(|n| (n.1, n.0)).map_or(-1, |n| n.0 / 16);
    cat.insert("輪郭 (頂点・底の小節)", format!("{top}/{low}"));
    let mut rate: BTreeMap<&'static str, (usize, usize)> = BTreeMap::new();
    for (k, hit, all) in [
        ("強拍のコードトーン %", c[1], c[0]),
        ("強拍のコードトーン・ぶつからない音 %", c[2], c[0]),
        ("非和声音のうち前後とも 2 度 %", c[4], c[3]),
        ("非和声音のうち片側だけ 2 度 %", c[5], c[3]),
        (
            "非和声音のうち 2 度で繋がらない %",
            c[3] - c[4] - c[5],
            c[3],
        ),
    ] {
        let e = rate.entry(k).or_default();
        e.0 += hit;
        e.1 += all;
    }
    let phr: Vec<&str> = (0..4).map(|k| arc(&bars(4 * k, 4 * k + 4))).collect();
    cat.insert("4 小節の向き ×4", phr.join(""));
    cat.insert(
        "主題 16 小節の向き",
        arc(&bars(0, 16)
            .iter()
            .map(|n| (n.0 / 4, n.1))
            .collect::<Vec<_>>())
        .into(),
    );

    let mut add = |k: &'static str, hit: bool| {
        let e = rate.entry(k).or_default();
        e.0 += hit as usize;
        e.1 += 1;
    };
    for a in &phr {
        for (k, l) in [
            ("4 小節: 上昇 %", "上昇"),
            ("4 小節: 山 %", "山"),
            ("4 小節: 下降 %", "下降"),
            ("4 小節: 谷 %", "谷"),
            ("4 小節: 平坦 %", "平坦"),
        ] {
            add(k, *a == l);
        }
    }
    let iv = ivs(&v);
    for d in &iv {
        add("跳躍 (4 度以上) %", d.abs() >= 3);
        add("3 度 %", d.abs() == 2);
        add("順次 %", d.abs() == 1);
        add("同音 %", *d == 0);
    }
    // 規則 1: 4 度以上の跳躍の次の (同音でない) 音程
    // 同音 (連打) は線の動きでないので飛ばして、次に動く音程を見る
    let mv: Vec<i32> = iv.iter().copied().filter(|d| *d != 0).collect();
    for w in mv.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a.abs() >= 3 {
            add(
                "跳躍後に逆向きの順次 %",
                b.signum() == -a.signum() && b.abs() <= 1,
            );
            add("跳躍後に逆向き %", b.signum() == -a.signum());
            add(
                "跳躍後に同じ向きへ跳躍 %",
                b.signum() == a.signum() && b.abs() >= 2,
            );
        }
        // 規則 2: 順次の次が同じ向きの順次 (慣性)
        if a.abs() == 1 {
            add("順次の後に同じ向きの順次 %", b == a);
        }
    }
    for w in mv.windows(2) {
        add("向きの反転 %", w[0].signum() != w[1].signum());
    }
    for k in 1..=4 {
        let p = bars(4 * k - 4, 4 * k);
        let n = p.len();
        if n >= 2 {
            let d = p[n - 1].1 - p[n - 2].1;
            add("フレーズ末が順次の下降 %", d == -1);
        }
    }
    // モチーフ (1 小節) の反復: 前のどれかの小節とリズムが同じ小節のうち、音程の並びも同じで高さが違う (シーケンス) /
    // 高さまで同じ / 違う
    let units: Vec<Vec<(i32, i32)>> = (0..16).map(|b| bars(b, b + 1)).collect();
    for k in 1..16 {
        let r = |u: &[(i32, i32)]| u.iter().map(|n| n.0).collect::<Vec<_>>();
        let same_r: Vec<usize> = (0..k)
            .filter(|&j| !units[k].is_empty() && r(&units[j]) == r(&units[k]))
            .collect();
        if same_r.is_empty() {
            continue;
        }
        // シーケンス: 最初の音の高さが違い、音程の 3 分の 2 以上が同じ (移した先でコードに合わせ直した音は許す)
        let exact = same_r.iter().any(|&j| units[j] == units[k]);
        let seq = !exact
            && same_r.iter().any(|&j| {
                let (a, b) = (ivs(&units[j]), ivs(&units[k]));
                units[j][0].1 != units[k][0].1
                    && a.iter().zip(&b).filter(|(x, y)| x == y).count() * 3 >= a.len() * 2
            });
        add("リズムの反復のうち同じ音 %", exact);
        add("リズムの反復のうちシーケンス %", seq);
    }
    Song { cat, rate }
}

fn collision(v: &[&String]) -> f64 {
    let mut c: BTreeMap<&String, f64> = BTreeMap::new();
    for x in v {
        *c.entry(x).or_default() += 1.0;
    }
    let n = v.len() as f64;
    c.values().map(|k| k * (k - 1.0)).sum::<f64>() / (n * (n - 1.0)).max(1.0)
}

/// `MOTION_LIST=bigroom,1,2,3` で、その曲の主題を小節ごとの段数で出す (聴きどころを選ぶ用)
fn list() {
    let Ok(v) = std::env::var("MOTION_LIST") else {
        return;
    };
    let mut it = v.split(',');
    let g: Genre = it.next().unwrap().parse().unwrap();
    for seed in it.map(|s| s.parse::<u64>().unwrap()) {
        let line = theme_line(g, seed);
        let p = plan_for(g.def(), seed, &Options::default());
        let part = if p.genre.family == Family::Chip {
            ThemeA
        } else {
            Drop
        };
        let at = p.secs.iter().find(|s| s.part == part).map_or(0, |s| s.at);
        println!("{} seed {seed}: (主題は {at} 小節目から)", g.name());
        for b in 0..16 {
            let bar: Vec<String> = line
                .iter()
                .filter(|n| n.0 / 16 == b)
                .map(|n| format!("{}@{}", n.1, n.0 % 16))
                .collect();
            println!("  {:2}: {}", b + 1, bar.join(" "));
        }
    }
}

#[test]
#[ignore]
fn theme_motion_report() {
    list();
    let n: u64 = std::env::var("CHARACTER_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(50);
    let all: Vec<(Genre, Vec<Song>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || {
                    (g, (1..=n).map(|s| song(g, s)).collect::<Vec<_>>())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("# theme_motion_report ({n} 曲 / ジャンル)\n");
    let dims: Vec<&'static str> = all[0].1[0].cat.keys().copied().collect();
    for d in &dims {
        println!("\n## {d}\n");
        println!("| genre | 一致 % | 種類 | 最頻の型 | 占有 % |\n|---|---:|---:|---|---:|");
        for (g, v) in &all {
            let vals: Vec<&String> = v.iter().filter_map(|s| s.cat.get(d)).collect();
            let mut c: BTreeMap<&String, usize> = BTreeMap::new();
            for x in &vals {
                *c.entry(x).or_default() += 1;
            }
            let top = c.iter().max_by_key(|x| x.1).unwrap();
            let shown: String = top.0.chars().take(40).collect();
            println!(
                "| {} | {:.1} | {} | `{shown}` | {:.0} |",
                g.name(),
                collision(&vals) * 100.0,
                c.len(),
                *top.1 as f64 / vals.len() as f64 * 100.0
            );
        }
    }
    println!("\n## 規則の達成度 (全曲の合計の割合 %)\n");
    let keys: Vec<&'static str> = all[0]
        .1
        .iter()
        .flat_map(|s| s.rate.keys().copied())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    print!("| 指標 |");
    for (g, _) in &all {
        print!(" {} |", g.name().chars().take(5).collect::<String>());
    }
    println!("\n|---|{}", "---:|".repeat(all.len()));
    for k in &keys {
        print!("| {k} |");
        for (_, v) in &all {
            let (a, b) = v
                .iter()
                .filter_map(|s| s.rate.get(k))
                .fold((0, 0), |x, y| (x.0 + y.0, x.1 + y.1));
            print!(" {:.0} |", a as f64 / b.max(1) as f64 * 100.0);
        }
        println!();
    }
}

/// 線の規則の前後の確かめ: 14 ジャンル × seed 1〜3 の曲全体の RMS・peak (dBFS)・モノラル化の低下 (dB) と、同じ seed で
/// 2 回作った譜面が一致するか (docs/melody.md 6.20。WAV は書かない。`IBGM_GENRES` で対象のジャンルを絞る。
/// `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose --features reports -- --ignored --nocapture motion_loudness`)
#[test]
#[ignore]
fn motion_loudness() {
    use super::super::common::measure;
    let jobs: Vec<(Genre, u64)> = super::super::common::heavy_genres()
        .into_iter()
        .flat_map(|g| [1, 2, 3].map(|s| (g, s)))
        .collect();
    let rows: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let same = s == generate(g, seed, &Options::default());
                    let pcm = crate::render(&s).unwrap().pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    let x = measure(&pcm);
                    let ok = (-17.0..=-14.0).contains(&x.rms_db)
                        && 20.0 * (peak as f64).log10() <= -0.99
                        && x.mono_db >= -1.5
                        && same;
                    format!(
                        "| {g:?} | {seed} | {:.2} | {:.2} | {:.2} | {same} | {} |",
                        x.rms_db,
                        20.0 * (peak as f64).log10(),
                        x.mono_db,
                        if ok { "ok" } else { "NG" }
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "| genre | seed | RMS | peak | モノラル化 | 同じ譜面 | 判定 |\n|---|---|---|---|---|---|---|"
    );
    for r in rows {
        println!("{r}");
    }
}
