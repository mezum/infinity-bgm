//! ジャンルの「らしさ」と、ジャンルを超えた似かより (docs/genre_character.md)。主題 (最初のドロップ・サビ・主題 A の頭 8 小節の
//! 主旋律) のリズムの型・輪郭・開始の仕方・シンコペーション・反復の構造、構成 (セクションの並び・長さ・ドロップの数・ブレイクの位置・
//! エネルギー)、リズムの格子 (3 連・スウィング)、セクションごとの編成を、ジャンルごとの分布と、ジャンル間で同じ値が出る確率の行列にする
//! (譜面だけ。描画はしない)。
//! `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose --features reports -- --test-threads=3 --ignored --nocapture genre_character_report`
//! (曲数は `CHARACTER_SEEDS`、既定 50)

use crate::compose::fingerprint::{MAIN_ORDER, is_fx_track};
use crate::compose::*;
use std::collections::{BTreeMap, BTreeSet};

/// 1 曲から取った値
struct Song {
    /// 次元の名前 → 値 (ジャンル間の一致を数える次元)
    cat: BTreeMap<&'static str, String>,
    /// 数値の指標 (ジャンルごとの平均を出す)
    num: BTreeMap<&'static str, f64>,
    /// セクションの種類ごとの、鳴っているトラックの組
    sets: BTreeMap<&'static str, BTreeSet<String>>,
}

/// 主題のセクション: ダンス系・ユーロビートは最初のドロップ (サビ)、チップチューンは最初の主題 A
fn theme_sec(p: &Plan) -> &Sec {
    let part = if p.genre.family == Family::Chip {
        ThemeA
    } else {
        Drop
    };
    p.secs.iter().find(|s| s.part == part).unwrap()
}

/// 編成を比べるセクションの種類 (名前は表の見出し)
fn kind_of(part: Part) -> Option<&'static str> {
    match part {
        Verse | AMelo | BMelo | ThemeB => Some("verse"),
        Build => Some("build"),
        Drop | Riff | ThemeA => Some("drop"),
        Break | Quiet | Bridge => Some("break"),
        _ => None,
    }
}

/// 構成の骨格の 1 文字
fn letter(s: &Sec) -> &'static str {
    match (s.part, s.var) {
        (Setup, _) => "",
        (Intro, _) => "I",
        (Verse, _) => "V",
        (Build, _) => "U",
        (Drop, form::Var::Fake) => "f",
        (Drop, _) => "D",
        (Break, _) => "B",
        (Outro, _) => "O",
        (Riff, _) => "R",
        (AMelo, _) => "A",
        (BMelo, _) => "b",
        (ThemeA, _) => "T",
        (ThemeB, _) => "t",
        (Bridge, _) => "C",
        (Quiet, _) => "Q",
    }
}

/// 音程の記号: = 同音、+ / - 順次 (1〜2 半音)、^ / v 跳躍 (3 半音以上)
fn step_sym(d: i32) -> char {
    match d {
        0 => '=',
        1 | 2 => '+',
        -2 | -1 => '-',
        d if d > 0 => '^',
        _ => 'v',
    }
}

fn song(g: Genre, seed: u64) -> Song {
    let p = plan_for(g.def(), seed, &Options::default());
    let s = generate(g, seed, &Options::default());
    let mut cat = BTreeMap::new();
    let mut num = BTreeMap::new();
    let beat = |bar: u32| (bar - 1) as f64 * 4.0;

    // ---- 主題 ----
    let ts = theme_sec(&p);
    let (t0, t1) = (beat(ts.at), beat(ts.at + 8));
    let main = MAIN_ORDER
        .iter()
        .map(|&n| (n, stats::expand(&s, n)))
        .find(|(_, ev)| ev.iter().any(|e| (t0..t1).contains(&e.beat)));
    if let Some((name, ev)) = main {
        // 同じ拍の和音は最高音だけ
        let mut mel: Vec<&stats::Ev> = vec![];
        for e in ev.iter().filter(|e| (t0..t1).contains(&e.beat)) {
            match mel.last_mut() {
                Some(l) if (l.beat - e.beat).abs() < 1e-6 => {
                    if e.midi > l.midi {
                        *l = e;
                    }
                }
                _ => mel.push(e),
            }
        }
        let pos = |e: &stats::Ev| (e.beat - t0) * 4.0;
        let onsets = |from: f64, to: f64| -> String {
            mel.iter()
                .filter(|e| (from..to).contains(&pos(e)))
                .map(|e| format!("{}", (pos(e) - from).round()))
                .collect::<Vec<_>>()
                .join(",")
        };
        cat.insert("主題の音色トラック", name.to_string());
        cat.insert("主題のリズム (1 小節)", onsets(0.0, 16.0));
        cat.insert("主題のリズム (2 小節)", onsets(0.0, 32.0));
        // 粗い型: 頭 2 拍のリズムと、輪郭の上下だけ (順次と跳躍を区別しない)
        cat.insert("主題の頭 2 拍のリズム", onsets(0.0, 8.0));
        // 3-3-2 (16 分の 0・3・6) で始まる
        num.insert(
            "3-3-2 で始まる %",
            (onsets(0.0, 8.0).starts_with("0,3,6") as u8 as f64) * 100.0,
        );
        let iv: Vec<i32> = mel.windows(2).map(|w| w[1].midi - w[0].midi).collect();
        cat.insert(
            "主題の輪郭の上下 (最初の 6 音程)",
            iv.iter()
                .filter(|d| **d != 0)
                .take(6)
                .map(|d| if *d > 0 { '+' } else { '-' })
                .collect(),
        );
        // 向きの反転: 同音を除いた隣り合う音程で向きが変わる割合 (ジグザグの度合い)
        let dirs: Vec<i32> = iv.iter().filter(|d| **d != 0).map(|d| d.signum()).collect();
        if dirs.len() > 1 {
            num.insert(
                "向きの反転 %",
                dirs.windows(2).filter(|w| w[0] != w[1]).count() as f64 / (dirs.len() - 1) as f64
                    * 100.0,
            );
        }
        cat.insert(
            "主題の輪郭 (最初の 8 音程)",
            iv.iter().take(8).map(|&d| step_sym(d)).collect(),
        );
        // 開始の仕方: 直前 2 拍に主旋律の音があればアウフタクト、無ければ頭から / 休符始まり
        let pickup = ev.iter().any(|e| (t0 - 2.0..t0).contains(&e.beat));
        let head = mel.first().is_some_and(|e| pos(e) < 0.5);
        cat.insert(
            "主題の開始",
            match (pickup, head) {
                (true, _) => "アウフタクト",
                (false, true) => "頭から",
                (false, false) => "休符始まり",
            }
            .into(),
        );
        // 反復の構造: 2 小節ごとの 4 単位。リズムが新しければ新しい文字、同じリズムで音高も同じなら同じ文字、
        // 音高が違えば ' (音程の並びが同じ = 移高なら ~)
        let units: Vec<(String, Vec<i32>)> = (0..4)
            .map(|k| {
                let (a, b) = (k as f64 * 32.0, (k + 1) as f64 * 32.0);
                let v: Vec<&&stats::Ev> = mel.iter().filter(|e| (a..b).contains(&pos(e))).collect();
                (
                    v.iter()
                        .map(|e| format!("{}", (pos(e) - a).round()))
                        .collect::<Vec<_>>()
                        .join(","),
                    v.iter().map(|e| e.midi).collect(),
                )
            })
            .collect();
        let mut letters: Vec<String> = vec![];
        let mut next = b'a';
        for k in 0..4 {
            let same_r = (0..k).find(|&j| units[j].0 == units[k].0);
            let l = match same_r {
                None => {
                    let c = (next as char).to_string();
                    next += 1;
                    c
                }
                Some(j) => {
                    let base = letters[j].chars().next().unwrap().to_string();
                    let (pa, pb) = (&units[j].1, &units[k].1);
                    if pa == pb {
                        base
                    } else if pa.len() == pb.len()
                        && pa
                            .windows(2)
                            .zip(pb.windows(2))
                            .all(|(x, y)| x[1] - x[0] == y[1] - y[0])
                    {
                        format!("{base}~")
                    } else {
                        format!("{base}'")
                    }
                }
            };
            letters.push(l);
        }
        cat.insert("主題の反復の構造 (2 小節 × 4)", letters.join(" "));
        // フレーズ末 (4・8 小節目の最後の音) の向き: 上行 = 問い、下行 = 答え
        let end_dir = |to: f64| {
            let v: Vec<&&stats::Ev> = mel.iter().filter(|e| pos(e) < to).collect();
            match v.len() {
                0 | 1 => '?',
                n => match v[n - 1].midi.cmp(&v[n - 2].midi) {
                    std::cmp::Ordering::Greater => '上',
                    std::cmp::Ordering::Less => '下',
                    std::cmp::Ordering::Equal => '同',
                },
            }
        };
        cat.insert(
            "フレーズ末の向き (4 / 8 小節目)",
            format!("{}{}", end_dir(64.0), end_dir(128.0)),
        );
        let n = mel.len().max(1) as f64;
        let ivn = iv.len().max(1) as f64;
        num.insert("音数 / 小節", mel.len() as f64 / 8.0);
        num.insert(
            "同音 %",
            iv.iter().filter(|d| **d == 0).count() as f64 / ivn * 100.0,
        );
        num.insert(
            "順次 %",
            iv.iter().filter(|d| (1..=2).contains(&d.abs())).count() as f64 / ivn * 100.0,
        );
        num.insert(
            "跳躍 %",
            iv.iter().filter(|d| d.abs() >= 3).count() as f64 / ivn * 100.0,
        );
        // 16 分の裏 (シンコペーション) と、拍の裏から次の拍をまたぐ音 (食い)
        num.insert(
            "16 分裏 %",
            mel.iter()
                .filter(|e| pos(e).round() as i32 % 2 == 1)
                .count() as f64
                / n
                * 100.0,
        );
        num.insert(
            "拍またぎ %",
            mel.iter()
                .filter(|e| {
                    let p = pos(e).round() as i32;
                    p % 4 != 0 && (p / 4 + 1) * 4 < p + (e.dur * 4.0).round() as i32
                })
                .count() as f64
                / n
                * 100.0,
        );
        // 1・3 拍目 (強拍) の音がコードトーンの割合
        let strong: Vec<&&stats::Ev> = mel
            .iter()
            .filter(|e| (pos(e).round() as i32) % 8 == 0)
            .collect();
        if !strong.is_empty() {
            num.insert(
                "強拍のコードトーン %",
                strong
                    .iter()
                    .filter(|e| e.mask >> (e.midi.rem_euclid(12)) & 1 == 1)
                    .count() as f64
                    / strong.len() as f64
                    * 100.0,
            );
        }
        num.insert(
            "全音のコードトーン %",
            mel.iter()
                .filter(|e| e.mask >> (e.midi.rem_euclid(12)) & 1 == 1)
                .count() as f64
                / n
                * 100.0,
        );
        // 音価と動き: 短い音 (8 分未満) の後と、長い音 (4 分以上) の後の音程の大きさ (半音)
        let after = |short: bool| {
            let v: Vec<f64> = mel
                .windows(2)
                .filter(|w| {
                    if short {
                        w[0].dur < 0.5
                    } else {
                        w[0].dur >= 1.0
                    }
                })
                .map(|w| (w[1].midi - w[0].midi).abs() as f64)
                .collect();
            (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
        };
        if let Some(x) = after(true) {
            num.insert("短い音の後の音程", x);
        }
        if let Some(x) = after(false) {
            num.insert("長い音の後の音程", x);
        }
        num.insert(
            "主題の 3 連の音 %",
            mel.iter()
                .filter(|e| ((pos(e) - pos(e).round()).abs()) > 0.01)
                .count() as f64
                / n
                * 100.0,
        );
    }

    // ---- 構成 ----
    let body: Vec<&Sec> = p.secs.iter().filter(|x| x.part != Setup).collect();
    cat.insert(
        "構成の骨格",
        body.iter().map(|x| letter(x)).collect::<String>(),
    );
    cat.insert(
        "構成 (長さ付き)",
        body.iter()
            .map(|x| format!("{}{}", letter(x), x.bars))
            .collect::<Vec<_>>()
            .join(" "),
    );
    // 骨格から長さ・イントロ・アウトロ・フェイクを外し、山 (D/R/T) と谷 (B/Q/C/V/A/b/t) の交替だけにしたもの
    let mut shape = String::new();
    for x in &body {
        let c = match x.part {
            Drop if x.var == form::Var::Fake => continue,
            Drop | Riff | ThemeA => '山',
            Build => '溜',
            Intro | Outro => continue,
            _ => '谷',
        };
        if !shape.ends_with(c) {
            shape.push(c);
        }
    }
    cat.insert("山と谷の交替", shape);
    let total = p.bars.saturating_sub(8).max(1) as f64;
    let share = |f: &dyn Fn(&Sec) -> bool| {
        body.iter().filter(|x| f(x)).map(|x| x.bars).sum::<u32>() as f64 / total * 100.0
    };
    num.insert("小節数", p.bars as f64);
    num.insert(
        "ドロップの数",
        body.iter()
            .filter(|x| x.part == Drop && x.var != form::Var::Fake)
            .count() as f64,
    );
    num.insert("ドロップ %", share(&|x| x.part == Drop));
    num.insert("ビルド %", share(&|x| x.part == Build));
    num.insert(
        "ブレイク %",
        share(&|x| matches!(x.part, Break | Quiet | Bridge)),
    );
    num.insert(
        "ヴァース %",
        share(&|x| matches!(x.part, Verse | AMelo | BMelo)),
    );
    if let Some(b) = body
        .iter()
        .find(|x| matches!(x.part, Break | Quiet | Bridge))
    {
        num.insert("最初のブレイクの位置 %", (b.at - 9) as f64 / total * 100.0);
    }
    num.insert(
        "ギャップのあるセクション",
        body.iter()
            .filter(|x| matches!(x.var, form::Var::Gap(_)))
            .count() as f64,
    );

    // ---- 編成・格子 ----
    let names: Vec<&String> = s
        .tracks
        .iter()
        .map(|t| &t.name)
        .filter(|n| !n.starts_with("gap_") && *n != "kick_sc" && !is_fx_track(n))
        .collect();
    let evs: Vec<(&String, Vec<stats::Ev>)> = names
        .iter()
        .map(|n| (*n, stats::expand_hits(&s, n)))
        .collect();
    let mut sets: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
    let mut energy: BTreeMap<&'static str, Vec<f64>> = BTreeMap::new();
    for x in &body {
        let Some(k) = kind_of(x.part) else { continue };
        let (a, b) = (beat(x.at), beat(x.end()));
        let on: BTreeSet<String> = evs
            .iter()
            .filter(|(_, ev)| ev.iter().any(|e| (a..b).contains(&e.beat)))
            .map(|(n, _)| n.to_string())
            .collect();
        energy.entry(k).or_default().push(on.len() as f64);
        // 最初に出たセクションの組を、その種類の代表にする
        sets.entry(k).or_insert(on);
    }
    for (k, v) in energy {
        let key: &'static str = match k {
            "verse" => "鳴るトラック数: verse",
            "build" => "鳴るトラック数: build",
            "drop" => "鳴るトラック数: drop",
            _ => "鳴るトラック数: break",
        };
        num.insert(key, v.iter().sum::<f64>() / v.len() as f64);
    }
    // 格子: 全トラックの音の頭のうち 16 分の格子に乗らない音 (3 連は 1/3 拍の倍数)。セクションの種類ごと
    let mut grid: BTreeMap<&'static str, (usize, usize)> = BTreeMap::new();
    for x in &body {
        let k = kind_of(x.part).unwrap_or("other");
        let (a, b) = (beat(x.at), beat(x.end()));
        for (_, ev) in &evs {
            for e in ev.iter().filter(|e| (a..b).contains(&e.beat)) {
                let q = e.beat * 4.0;
                let off = (q - q.round()).abs() > 0.01;
                let t3 = (e.beat * 3.0 - (e.beat * 3.0).round()).abs() < 0.01;
                let g = grid.entry(k).or_default();
                g.0 += 1;
                g.1 += (off && t3) as usize;
                // 3 連の格子のセクション (euphoric のクライマックス。grid.rs) は別にも数える
                if x.grid == grid::Grid::Triplet {
                    let g = grid.entry("climax").or_default();
                    g.0 += 1;
                    g.1 += (off && t3) as usize;
                }
            }
        }
    }
    for (k, (all, trip)) in grid {
        let key: &'static str = match k {
            "verse" => "3 連の音 %: verse",
            "build" => "3 連の音 %: build",
            "drop" => "3 連の音 %: drop",
            "break" => "3 連の音 %: break",
            "climax" => "3 連の音 %: 3 連のセクション",
            _ => "3 連の音 %: その他",
        };
        num.insert(key, trip as f64 / all.max(1) as f64 * 100.0);
    }
    Song { cat, num, sets }
}

/// 2 つの集まりから 1 曲ずつ選んだとき、値が同じになる確率 (同じ集まりなら自分どうしの組を除く)
fn collision(a: &[&String], b: &[&String], same: bool) -> f64 {
    let mut ca: BTreeMap<&String, f64> = BTreeMap::new();
    for v in a {
        *ca.entry(v).or_default() += 1.0;
    }
    let mut cb: BTreeMap<&String, f64> = BTreeMap::new();
    for v in b {
        *cb.entry(v).or_default() += 1.0;
    }
    let hits: f64 = ca
        .iter()
        .map(|(k, n)| n * (cb.get(k).copied().unwrap_or(0.0) - same as u8 as f64))
        .sum();
    let pairs = a.len() as f64 * (b.len() as f64 - same as u8 as f64);
    hits / pairs.max(1.0)
}

fn jaccard(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    let u = a.union(b).count();
    if u == 0 {
        1.0
    } else {
        a.intersection(b).count() as f64 / u as f64
    }
}

/// ジャンルの短い名前 (表の列)
fn short(g: Genre) -> String {
    g.name().chars().take(5).collect()
}

#[test]
#[ignore]
fn genre_character_report() {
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
    println!("# genre_character_report ({n} 曲 / ジャンル)\n");

    // 0. 主題のリズムの型の素材 (Style の cells・tails) をジャンル間で共有している数 (静的)
    println!("## 主題のリズムの型の素材 (theme.style の cells + tails) の共有数\n");
    let cells: Vec<(Genre, BTreeSet<&str>)> = GENRES
        .iter()
        .map(|&g| {
            let st = g.def().theme.style;
            (g, st.cells.iter().chain(st.tails).copied().collect())
        })
        .collect();
    print!("| | 数 |");
    for (g, _) in &cells {
        print!(" {} |", short(*g));
    }
    println!("\n|---|---:|{}", "---:|".repeat(cells.len()));
    for (g, a) in &cells {
        print!("| {} | {} |", short(*g), a.len());
        for (_, b) in &cells {
            print!(" {} |", a.intersection(b).count());
        }
        println!();
    }
    let mut cnt: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, a) in &cells {
        for c in a {
            *cnt.entry(c).or_default() += 1;
        }
    }
    let mut cv: Vec<_> = cnt.into_iter().filter(|x| x.1 > 1).collect();
    cv.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!(
        "\n複数のジャンルにある型: {}",
        cv.iter()
            .map(|(c, k)| format!("`{c}` ×{k}"))
            .collect::<Vec<_>>()
            .join("、")
    );

    // 1. 次元ごとの、ジャンル内の種類数・最頻値と、ジャンル間の一致の確率の行列
    let dims: BTreeSet<&'static str> = all
        .iter()
        .flat_map(|(_, v)| v.iter().flat_map(|s| s.cat.keys().copied()))
        .collect();
    let mut summary = vec![];
    for d in &dims {
        println!("\n## {d}\n");
        println!("| genre | 種類 | 最頻値 | 割合 |\n|---|---:|---|---:|");
        let vals: Vec<Vec<&String>> = all
            .iter()
            .map(|(_, v)| v.iter().filter_map(|s| s.cat.get(d)).collect())
            .collect();
        for ((g, _), v) in all.iter().zip(&vals) {
            let mut c: BTreeMap<&String, usize> = BTreeMap::new();
            for x in v {
                *c.entry(x).or_default() += 1;
            }
            let top = c.iter().max_by_key(|x| x.1);
            println!(
                "| {} | {} | `{}` | {:.0}% |",
                g.name(),
                c.len(),
                top.map_or("-".into(), |t| t.0.to_string()),
                top.map_or(0.0, |t| *t.1 as f64 / v.len().max(1) as f64 * 100.0)
            );
        }
        println!("\nジャンル間で同じ値が出る確率 (%、対角はジャンル内):\n");
        print!("| |");
        for (g, _) in &all {
            print!(" {} |", short(*g));
        }
        println!("\n|---|{}", "---:|".repeat(all.len()));
        let mut pairs = vec![];
        let mut diag = vec![];
        for (i, (g, _)) in all.iter().enumerate() {
            print!("| {} |", short(*g));
            for j in 0..all.len() {
                let c = collision(&vals[i], &vals[j], i == j) * 100.0;
                print!(" {c:.0} |");
                if i == j {
                    diag.push(c);
                } else if i < j {
                    pairs.push((c, all[i].0, all[j].0));
                }
            }
            println!();
        }
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!(
            "\n一致の高い組: {}",
            pairs
                .iter()
                .take(5)
                .map(|(c, a, b)| format!("{}–{} {c:.0}%", a.name(), b.name()))
                .collect::<Vec<_>>()
                .join("、")
        );
        let off = pairs.iter().map(|x| x.0).sum::<f64>() / pairs.len() as f64;
        let dg = diag.iter().sum::<f64>() / diag.len() as f64;
        summary.push((
            *d,
            dg,
            off,
            pairs.iter().filter(|x| x.0 > 0.0).count(),
            pairs.len(),
        ));
    }
    println!("\n## 次元ごとのまとめ (ジャンル間の一致の確率の平均 / ジャンル内の平均)\n");
    println!(
        "| 次元 | ジャンル内 % | ジャンル間 % | 間 / 内 | 一致が 0 でない組 |\n|---|---:|---:|---:|---:|"
    );
    summary.sort_by(|a, b| (b.2 / b.1.max(1e-9)).total_cmp(&(a.2 / a.1.max(1e-9))));
    for (d, dg, off, nz, np) in &summary {
        println!(
            "| {d} | {dg:.1} | {off:.2} | {:.2} | {nz} / {np} |",
            off / dg.max(1e-9)
        );
    }

    // 2. 数値の指標の平均
    let keys: BTreeSet<&'static str> = all
        .iter()
        .flat_map(|(_, v)| v.iter().flat_map(|s| s.num.keys().copied()))
        .collect();
    println!("\n## 数値の指標 (ジャンルごとの平均。値の無い曲は除く)\n");
    print!("| 指標 |");
    for (g, _) in &all {
        print!(" {} |", short(*g));
    }
    println!("\n|---|{}", "---:|".repeat(all.len()));
    for k in &keys {
        print!("| {k} |");
        for (_, v) in &all {
            let x: Vec<f64> = v.iter().filter_map(|s| s.num.get(k).copied()).collect();
            if x.is_empty() {
                print!(" |");
            } else {
                print!(" {:.1} |", x.iter().sum::<f64>() / x.len() as f64);
            }
        }
        println!();
    }

    // 3. 編成: セクションの種類ごとの、鳴っているトラックの組の Jaccard の平均 (ジャンル間・ジャンル内)
    for k in ["verse", "build", "drop", "break"] {
        println!("\n## 編成の重なり: {k} (鳴っているトラックの組の Jaccard の平均 %)\n");
        print!("| |");
        for (g, _) in &all {
            print!(" {} |", short(*g));
        }
        println!("\n|---|{}", "---:|".repeat(all.len()));
        let mut pairs = vec![];
        for (i, (g, a)) in all.iter().enumerate() {
            print!("| {} |", short(*g));
            for (j, (h, b)) in all.iter().enumerate() {
                let mut sum = 0.0;
                let mut cnt = 0usize;
                for (x, sa) in a.iter().enumerate() {
                    for (y, sb) in b.iter().enumerate() {
                        if i == j && x == y {
                            continue;
                        }
                        if let (Some(p), Some(q)) = (sa.sets.get(k), sb.sets.get(k)) {
                            sum += jaccard(p, q);
                            cnt += 1;
                        }
                    }
                }
                if cnt == 0 {
                    print!(" |");
                } else {
                    let v = sum / cnt as f64 * 100.0;
                    print!(" {v:.0} |");
                    if i < j {
                        pairs.push((v, *g, *h));
                    }
                }
            }
            println!();
        }
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!(
            "\n重なりの大きい組: {}",
            pairs
                .iter()
                .take(5)
                .map(|(c, a, b)| format!("{}–{} {c:.0}%", a.name(), b.name()))
                .collect::<Vec<_>>()
                .join("、")
        );
        // ジャンルごとの、半分以上の曲で鳴るトラック
        for (g, v) in &all {
            let mut c: BTreeMap<&String, usize> = BTreeMap::new();
            let mut m = 0;
            for s in v {
                if let Some(set) = s.sets.get(k) {
                    m += 1;
                    for t in set {
                        *c.entry(t).or_default() += 1;
                    }
                }
            }
            if m > 0 {
                let t: Vec<&str> = c
                    .iter()
                    .filter(|x| *x.1 * 2 >= m)
                    .map(|x| x.0.as_str())
                    .collect();
                println!("- {}: {}", g.name(), t.join(" "));
            }
        }
    }

    // 4. スウィングの設定 (静的)
    println!("\n## スウィング (SoundDef::swing)\n");
    for g in GENRES {
        if let Some((amt, tr)) = g.def().sound.swing {
            println!("- {}: {:?} を {:?} に", g.name(), amt, tr);
        }
    }
}
