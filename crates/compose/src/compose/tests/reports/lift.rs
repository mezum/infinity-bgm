//! 区切りの前と山の主旋律の高さ (docs/melody.md 6.30)。`lift_edge`・`lift_peak` を 0 にした曲と比べる
//! `cargo test --release -p ibgm-compose --features reports melody_lift_report -- --ignored --nocapture` (`LIFT_SEEDS` で曲数、既定 60)

use super::super::common::*;
use super::super::melody::with_theme;
use crate::compose::*;

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}
fn share(v: &[bool]) -> f64 {
    100.0 * v.iter().filter(|x| **x).count() as f64 / v.len().max(1) as f64
}

#[test]
#[ignore]
fn melody_lift_report() {
    let n: u64 = (std::env::var("LIFT_SEEDS").ok()).map_or(60, |x| x.parse().unwrap());
    let out: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = (heavy_genres().into_iter())
            .map(|g| crate::test_jobs::spawn(sc, move || song_table(g, n)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("{}", out.concat());
}

/// (拍, MIDI, コードトーンか, 長さ) を時刻順に
type Line = Vec<(f64, i32, bool, f64)>;
fn lines(s: &crate::score::Draft) -> [Line; 3] {
    ["lead", "vox", "keys"].map(|t| {
        let mut v: Line = (stats::expand(s, t).iter())
            .map(|e| {
                (
                    e.beat,
                    e.midi,
                    e.mask >> e.midi.rem_euclid(12) & 1 == 1,
                    e.dur,
                )
            })
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        v.dedup_by(|b, a| (a.0 - b.0).abs() < 1e-6);
        v
    })
}

fn song_table(g: Genre, n: u64) -> String {
    let off = with_theme(g.def(), |t| (t.lift_edge, t.lift_peak) = (0.0, 0.0));
    let mut out = String::new();
    let mut rows: [BTreeMap<String, [Vec<f64>; 4]>; 2] = Default::default();
    let mut drops: [[Vec<f64>; 4]; 2] = Default::default();
    let [mut last_top, mut leaps, mut octs, mut ct]: [[Vec<bool>; 2]; 4] = Default::default();
    let (mut edge_songs, mut peak_songs) = (vec![], vec![]);
    for seed in 1..=n {
        let p = plan_for(g.def(), seed, &Options::default());
        let pair = [off, g.def()].map(|d| lines(&generate_draft(d, seed, &Options::default())));
        let last = p
            .secs
            .iter()
            .rposition(|s| s.kind() == SectionKind::Drop)
            .unwrap();
        let (mut edge, mut peak) = (vec![], vec![]);
        for (k, ls) in pair.iter().enumerate() {
            let song = ls.iter().flatten().map(|e| e.1).max().unwrap();
            let top = |a: f64, b: f64| {
                ls.iter()
                    .flatten()
                    .filter(|e| a <= e.0 && e.0 < b)
                    .map(|e| e.1)
                    .max()
            };
            let beat = |b: u32| (b - 1) as f64 * 4.0;
            for (i, w) in p.secs.windows(2).enumerate() {
                let (a, e) = (beat(w[0].at), beat(w[0].end()));
                // そのセクションの主な旋律
                let count = |l: &&Line| l.iter().filter(|x| a <= x.0 && x.0 < e).count();
                let l = ls.iter().max_by_key(count).unwrap();
                let own =
                    |a: f64, b: f64| l.iter().filter(|x| a <= x.0 && x.0 < b).map(|x| x.1).max();
                let mut key = format!("{:?}→{:?}", w[0].part, w[1].part);
                if i == last {
                    key += " (最後)";
                }
                let r = rows[k].entry(key).or_default();
                r[0].push(own(e - 8.0, e).is_some() as i32 as f64);
                if let (Some(x), Some(y)) = (own(e - 8.0, e), own(a, e - 8.0)) {
                    r[1].push((x - y) as f64);
                    r[2].push((x - song) as f64);
                    if let Some(z) = top(e, e + 8.0) {
                        r[3].push((x - z) as f64);
                    }
                }
                if i < last {
                    edge.push(own(e - 8.0, e));
                }
            }
            for (i, s) in p
                .secs
                .iter()
                .enumerate()
                .filter(|(_, s)| s.part == Part::Drop)
            {
                let (a, m, e) = (beat(s.at), beat(s.at + s.bars / 2), beat(s.end()));
                let r = |x: Option<i32>| x.map(|x| (x - song) as f64);
                if i != last {
                    drops[k][0].extend(r(top(a, m)));
                    drops[k][1].extend(r(top(m, e)));
                } else {
                    drops[k][2].extend(r(top(a, m)));
                    drops[k][3].extend(r(top(m, e)));
                    last_top[k].push(top(a, e) == Some(song));
                    peak.push(top(m, e));
                }
            }
            for l in ls {
                for w in l.windows(2).filter(|w| w[1].0 - w[0].0 - w[0].3 < 4.0) {
                    let d = (w[1].1 - w[0].1).abs();
                    leaps[k].push(d >= 7);
                    octs[k].push(d > 12);
                }
                ct[k].extend(
                    l.iter()
                        .filter(|e| e.0 % 2.0 == 0.0 || e.3 >= 1.0)
                        .map(|e| e.2),
                );
            }
        }
        let half = edge.len() / 2;
        let ups: Vec<i32> = (0..half)
            .filter_map(|i| Some(edge[half + i]? - edge[i]?))
            .filter(|d| *d != 0)
            .collect();
        let pk = peak[1].zip(peak[0]).map_or(0, |(a, b)| a - b);
        out += &format!("SONG {} {seed} 区切り {ups:?} 山 {pk:+}\n", g.name());
        // 変わった小節の前後の音 (拍:MIDI)
        for t in 0..3 {
            for b in 0..p.bars {
                let bar = |k: usize| -> Vec<String> {
                    let on = |e: &&(f64, i32, bool, f64)| (e.0 / 4.0).floor() == b as f64;
                    let v = pair[k][t].iter().filter(on);
                    v.map(|e| format!("{}:{}", e.0 % 4.0, e.1)).collect()
                };
                if bar(0) != bar(1) {
                    let s = p
                        .secs
                        .iter()
                        .find(|s| (s.at..s.end()).contains(&(b + 1)))
                        .unwrap();
                    let (track, at) = (["lead", "vox", "keys"][t], b + 2 - s.at);
                    out += &format!(
                        "SONG   {track} {} 小節 ({:?} の {at}) {} → {}\n",
                        b + 1,
                        s.part,
                        bar(0).join(" "),
                        bar(1).join(" ")
                    );
                }
            }
        }
        edge_songs.push(ups);
        peak_songs.push(pk);
    }
    out += &format!(
        "\n## {}\n| 区切り | 数 | 旋律がある % | 直前 2 小節 − それまで | 直前 − 曲の最高 | 直前 − 次の頭 2 小節 |\n|---|---|---|---|---|---|\n",
        g.name()
    );
    for (key, a) in &rows[0] {
        let b = &rows[1][key];
        let c = |i: usize| format!("{:.1} → {:.1}", mean(&a[i]), mean(&b[i]));
        out += &format!(
            "| {key} | {} | {:.0} | {} | {} | {} |\n",
            a[0].len(),
            100.0 * mean(&a[0]),
            c(1),
            c(2),
            c(3)
        );
    }
    for (i, what) in [
        "途中のサビの前半",
        "途中のサビの後半",
        "最後のサビの前半",
        "最後のサビの後半",
    ]
    .iter()
    .enumerate()
    {
        out += &format!(
            "{what} − 曲の最高: {:.1} → {:.1}\n",
            mean(&drops[0][i]),
            mean(&drops[1][i])
        );
    }
    for (what, v) in [
        ("最後のサビが最高音", &last_top),
        ("5 度以上の跳躍", &leaps),
        ("オクターブ超え", &octs),
        ("強拍・長い音のコードトーン", &ct),
    ] {
        out += &format!("{what}: {:.2} → {:.2} %\n", share(&v[0]), share(&v[1]));
    }
    let ups: Vec<f64> = edge_songs.iter().flatten().map(|x| *x as f64).collect();
    let pk: Vec<f64> = peak_songs
        .iter()
        .filter(|x| **x != 0)
        .map(|x| *x as f64)
        .collect();
    out + &format!(
        "区切りが変わった曲 {:.0} % ({} か所、平均 {:+.1} 半音) 山が変わった曲 {:.0} % (平均 {:+.1} 半音)\n",
        share(&edge_songs.iter().map(|x| !x.is_empty()).collect::<Vec<_>>()),
        ups.len(),
        mean(&ups),
        100.0 * pk.len() as f64 / n as f64,
        mean(&pk)
    )
}
