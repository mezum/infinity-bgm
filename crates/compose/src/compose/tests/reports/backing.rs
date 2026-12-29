//! バッキング (伴奏の和音のパート: コード・パッド・アルペジオ・ピアノ・ギターなど) のリズムの計測 (docs/backing.md)。
//! ジャンル × トラックごとに、音の頭の位置 (拍の頭 / 8 分の裏 / 16 分 / 3 連 / その他 = スウィングで動いた音)、1 小節の音数、
//! 1 回の発音の音の数 (ブロックか単音か)、1 曲の中の 1 小節のリズムの型の種類の数、メロディの音の頭との一致・メロディの休みに
//! 鳴る割合 (偶然の値と並べる) と、最頻の 1 小節の型のジャンル間の一致の確率 (genre_character_report の「間 / 内」と同じ出し方)。
//! 作曲だけで描画はしない。
//! `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose --features reports -- --test-threads=3 --ignored --nocapture backing_rhythm_report`
//! (曲数は `BACKING_SEEDS`、既定 40)

use crate::compose::stats;
use crate::compose::*;
use crate::score::Instrument;
use std::collections::{BTreeMap, BTreeSet};

/// バッキングとして数えるトラック (主旋律の層・ハモリ・ベース・ドラム・効果音は除く)
const BACKING: &[&str] = &[
    "chords", "pad", "pad2", "arp", "pizz", "ep", "str", "pno", "gtr", "gtr2", "organ",
];
/// 持続音のパート (「刻むバッキング」の和集合からは除く)
const SUSTAIN: &[&str] = &["pad", "pad2"];
/// メロディとして数えるトラック (ジャンルによって主旋律を弾く所が違う)
const MELODY: &[&str] = &["lead", "riff", "lead_alt", "keys", "keys_pno", "vox"];

/// 1 拍の刻み (12 = 16 分と 3 連の両方が整数になる。melody::S16 = 3 と同じ)
const TPB: f64 = 12.0;

#[derive(Default, Clone)]
struct Acc {
    /// 拍の頭・8 分の裏・16 分・3 連・その他
    pos: [usize; 5],
    /// 音のある小節の数
    bars: usize,
    /// 発音の音の数の合計と、2 音以上の発音の数
    voices: usize,
    block: usize,
    /// メロディのある小節での発音の数・メロディの頭と一致・メロディの休み
    with_mel: usize,
    unison: usize,
    in_rest: usize,
    /// 同じ小節の 16 分の格子の点のうち、メロディの頭の点・メロディが鳴っていない点 (偶然の値)
    grid: usize,
    grid_onset: usize,
    grid_rest: usize,
    /// 曲ごとの 1 小節の型の種類の数の合計と、曲の数
    kinds: usize,
    songs: usize,
}

impl Acc {
    fn add(&mut self, o: &Acc) {
        for i in 0..5 {
            self.pos[i] += o.pos[i];
        }
        self.bars += o.bars;
        self.voices += o.voices;
        self.block += o.block;
        self.with_mel += o.with_mel;
        self.unison += o.unison;
        self.in_rest += o.in_rest;
        self.grid += o.grid;
        self.grid_onset += o.grid_onset;
        self.grid_rest += o.grid_rest;
        self.kinds += o.kinds;
        self.songs += o.songs;
    }
    fn onsets(&self) -> usize {
        self.pos.iter().sum()
    }
}

fn pos_class(beat: f64) -> usize {
    let t = (beat * TPB).round() as i64;
    let f = t.rem_euclid(12);
    if (beat * TPB - t as f64).abs() > 0.01 {
        4
    } else if f == 0 {
        0
    } else if f == 6 {
        1
    } else if f % 3 == 0 {
        2
    } else {
        3
    }
}

fn kind_of(part: Part) -> &'static str {
    match part {
        Verse | AMelo | BMelo | ThemeB => "verse",
        Drop | Riff | ThemeA => "drop",
        _ => "other",
    }
}

/// 1 曲の結果: (トラック → 集計, 区分 → (トラックの名前 → 最頻の 1 小節の型), 曲にあったトラック以外の名前)
struct Song {
    acc: BTreeMap<String, Acc>,
    by_kind: BTreeMap<&'static str, Acc>,
    cat: BTreeMap<String, String>,
    other: BTreeSet<String>,
}

/// 1 小節の型の文字列 (1 拍 12 刻みの位置。その他の位置は `~`)
fn bar_pattern(onsets: &[f64], bar0: f64) -> String {
    let mut v: Vec<String> = onsets
        .iter()
        .map(|b| {
            let t = (b - bar0) * TPB;
            if (t - t.round()).abs() > 0.01 {
                "~".into()
            } else {
                format!("{}", t.round() as i64)
            }
        })
        .collect();
    v.dedup();
    v.join(",")
}

fn song(g: Genre, seed: u64) -> Song {
    let p = plan_for(g.def(), seed, &Options::default());
    let s = generate(g, seed, &Options::default());
    let bar_of = |b: f64| (b / 4.0).floor() as u32 + 1;
    let kind_at = |bar: u32| {
        p.secs
            .iter()
            .find(|x| (x.at..x.end()).contains(&bar))
            .map_or("other", |x| kind_of(x.part))
    };
    // メロディ (主旋律の候補のトラックを全部重ねる)
    let mut mel: Vec<stats::Ev> = MELODY.iter().flat_map(|n| stats::expand(&s, n)).collect();
    mel.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    let mel_bars: BTreeSet<u32> = mel.iter().map(|e| bar_of(e.beat)).collect();
    let mel_on: BTreeSet<i64> = mel.iter().map(|e| (e.beat * TPB).round() as i64).collect();
    let sounding = |b: f64| {
        let i = mel.partition_point(|e| e.beat <= b + 1e-6);
        mel[..i]
            .iter()
            .rev()
            .take(8)
            .any(|e| b < e.beat + e.dur - 1e-6)
    };

    let mut acc = BTreeMap::new();
    let mut by_kind: BTreeMap<&'static str, Acc> = BTreeMap::new();
    let mut cat = BTreeMap::new();
    // 刻むバッキングの和集合 (区分ごとの 1 小節の型)
    let mut union: BTreeMap<u32, BTreeSet<i64>> = BTreeMap::new();
    for t in s
        .tracks
        .iter()
        .filter(|t| BACKING.contains(&t.name.as_str()))
    {
        let ev = stats::expand_hits(&s, &t.name);
        if ev.is_empty() {
            continue;
        }
        let voices: BTreeMap<i64, usize> = stats::chord_voicings(&s, &t.name)
            .into_iter()
            .map(|(b, v)| ((b * TPB * 8.0).round() as i64, v.len()))
            .collect();
        let mut a = Acc {
            songs: 1,
            ..Default::default()
        };
        let mut per_bar: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
        for e in &ev {
            per_bar.entry(bar_of(e.beat)).or_default().push(e.beat);
        }
        let rhythmic = !SUSTAIN.contains(&t.name.as_str());
        for (&bar, beats) in &per_bar {
            let k = kind_at(bar);
            let mut one = Acc {
                bars: 1,
                ..Default::default()
            };
            for &b in beats {
                one.pos[pos_class(b)] += 1;
                let n = voices
                    .get(&((b * TPB * 8.0).round() as i64))
                    .copied()
                    .unwrap_or(1);
                one.voices += n;
                one.block += (n > 1) as usize;
                if mel_bars.contains(&bar) {
                    one.with_mel += 1;
                    one.unison += mel_on.contains(&((b * TPB).round() as i64)) as usize;
                    one.in_rest += !sounding(b) as usize;
                }
                if k != "other" && rhythmic {
                    union
                        .entry(bar)
                        .or_default()
                        .insert(((b - (bar - 1) as f64 * 4.0) * TPB * 8.0).round() as i64);
                }
            }
            // 偶然の値: メロディもある小節の 16 分の格子
            if mel_bars.contains(&bar) {
                for i in 0..16 {
                    let b = (bar - 1) as f64 * 4.0 + i as f64 * 0.25;
                    one.grid += 1;
                    one.grid_onset += mel_on.contains(&((b * TPB).round() as i64)) as usize;
                    one.grid_rest += !sounding(b) as usize;
                }
            }
            a.add(&one);
            if k != "other" && rhythmic {
                // 小節の数はトラックごとに数える (複数のトラックの和は「トラック・小節」の数)
                by_kind.entry(k).or_default().add(&one);
            }
        }
        let pats: Vec<(u32, String)> = per_bar
            .iter()
            .map(|(&bar, v)| (bar, bar_pattern(v, (bar - 1) as f64 * 4.0)))
            .collect();
        a.kinds = pats.iter().map(|x| &x.1).collect::<BTreeSet<_>>().len();
        for k in ["drop", "verse"] {
            let mut c: BTreeMap<&String, usize> = BTreeMap::new();
            for (bar, pt) in &pats {
                if kind_at(*bar) == k {
                    *c.entry(pt).or_default() += 1;
                }
            }
            if let Some((pt, _)) = c.into_iter().max_by_key(|x| x.1) {
                cat.insert(format!("{}: {k}", t.name), pt.clone());
            }
        }
        acc.insert(t.name.clone(), a);
    }
    // 刻むバッキングの和集合の最頻の 1 小節の型 (区分ごと)
    for k in ["drop", "verse"] {
        let mut c: BTreeMap<String, usize> = BTreeMap::new();
        for (bar, v) in &union {
            if kind_at(*bar) == k {
                let s: Vec<String> = v
                    .iter()
                    .map(|x| {
                        if x % 8 == 0 {
                            format!("{}", x / 8)
                        } else {
                            "~".into()
                        }
                    })
                    .collect();
                *c.entry(s.join(",")).or_default() += 1;
            }
        }
        if let Some((pt, _)) = c.into_iter().max_by_key(|x| x.1) {
            cat.insert(format!("(刻む和集合): {k}"), pt);
        }
    }
    let other = s
        .tracks
        .iter()
        .filter(|t| !matches!(t.inst, Instrument::Drum(_)))
        .map(|t| t.name.clone())
        .filter(|n| {
            !BACKING.contains(&n.as_str())
                && !MELODY.contains(&n.as_str())
                && !n.starts_with("lead")
                && !n.starts_with("bass")
                && !n.starts_with("gap_")
                && !crate::compose::fingerprint::is_fx_track(n)
        })
        .collect();
    Song {
        acc,
        by_kind,
        cat,
        other,
    }
}

/// 2 つの集まりから 1 曲ずつ選んだとき、値が同じになる確率 (同じ集まりなら自分どうしの組を除く。character.rs と同じ)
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

fn pct(a: usize, b: usize) -> f64 {
    a as f64 / b.max(1) as f64 * 100.0
}

fn row(name: &str, a: &Acc) {
    let n = a.onsets();
    println!(
        "| {name} | {} | {:.1} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.1} | {:.0} | {:.1} | {:.0} ({:.0}) | {:.0} ({:.0}) |",
        a.songs,
        n as f64 / a.bars.max(1) as f64,
        pct(a.pos[0], n),
        pct(a.pos[1], n),
        pct(a.pos[2], n),
        pct(a.pos[3], n),
        pct(a.pos[4], n),
        a.voices as f64 / n.max(1) as f64,
        pct(a.block, n),
        a.kinds as f64 / a.songs.max(1) as f64,
        pct(a.unison, a.with_mel),
        pct(a.grid_onset, a.grid),
        pct(a.in_rest, a.with_mel),
        pct(a.grid_rest, a.grid),
    );
}

const HEAD: &str = "| 曲数 | 音 / 小節 | 拍頭 % | 8 分裏 % | 16 分 % | 3 連 % | その他 % | 音の数 / 発音 | ブロック % | 型の種類 / 曲 | メロと一致 % (偶然) | メロの休み % (偶然) |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|";

#[test]
#[ignore]
fn backing_rhythm_report() {
    let n: u64 = std::env::var("BACKING_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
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
    println!("# backing_rhythm_report ({n} 曲 / ジャンル)\n");
    println!(
        "位置: 拍頭 = 拍の頭、8 分裏、16 分 = 拍の 2・4 番目の 16 分、3 連 = 16 分に乗らない 1/3・1/6 拍、その他 = 格子に乗らない (スウィングで遅らせた音)。\
         メロと一致 = メロディ (lead・riff・lead_alt・keys・vox) の音の頭と同じ位置、メロの休み = メロディの音が鳴っていない位置。\
         括弧はメロディのある同じ小節の 16 分の格子の点での値 (偶然の値)\n"
    );

    // 1. ジャンル × トラック
    println!("## 1. ジャンル × トラック (曲全体)\n");
    println!("| genre / track {HEAD}");
    let mut total: BTreeMap<String, Acc> = BTreeMap::new();
    for (g, songs) in &all {
        let mut m: BTreeMap<&String, Acc> = BTreeMap::new();
        for s in songs {
            for (t, a) in &s.acc {
                m.entry(t).or_default().add(a);
            }
        }
        for (t, a) in &m {
            row(&format!("{} / {t}", g.name()), a);
            total.entry((*t).clone()).or_default().add(a);
        }
    }
    println!("\n全ジャンル:\n\n| track {HEAD}");
    for (t, a) in &total {
        row(t, a);
    }

    // 2. 刻むバッキング (パッドを除く) の区分ごとの位置
    println!(
        "\n## 2. 刻むバッキング (パッドを除く) の区分ごと\n\n音 / 小節はトラック 1 本・1 小節あたり。型の種類はここでは数えない (0)"
    );
    for k in ["verse", "drop"] {
        println!("\n### {k}\n\n| genre {HEAD}");
        for (g, songs) in &all {
            let mut a = Acc::default();
            for s in songs {
                if let Some(x) = s.by_kind.get(k) {
                    a.add(x);
                    a.songs += 1;
                }
            }
            row(g.name(), &a);
        }
    }

    // 3. 最頻の 1 小節の型: ジャンル内の種類数・最頻値と、ジャンル間の一致の確率
    let dims: BTreeSet<String> = all
        .iter()
        .flat_map(|(_, v)| v.iter().flat_map(|s| s.cat.keys().cloned()))
        .collect();
    let mut summary = vec![];
    println!("\n## 3. 最頻の 1 小節の型 (位置は 1 拍 12 刻み、~ は格子外)\n");
    for d in &dims {
        let vals: Vec<Vec<&String>> = all
            .iter()
            .map(|(_, v)| v.iter().filter_map(|s| s.cat.get(d)).collect())
            .collect();
        let present = vals.iter().filter(|v| v.len() >= 2).count();
        if present == 0 {
            continue;
        }
        println!("\n### {d}\n\n| genre | 曲 | 種類 | 最頻値 | 割合 |\n|---|---:|---:|---|---:|");
        for ((g, _), v) in all.iter().zip(&vals) {
            if v.is_empty() {
                continue;
            }
            let mut c: BTreeMap<&String, usize> = BTreeMap::new();
            for x in v {
                *c.entry(x).or_default() += 1;
            }
            let top = c.iter().max_by_key(|x| x.1).unwrap();
            println!(
                "| {} | {} | {} | `{}` | {:.0}% |",
                g.name(),
                v.len(),
                c.len(),
                top.0,
                pct(*top.1, v.len())
            );
        }
        // ジャンル間 (値のある組だけ) とジャンル内
        let (mut pairs, mut diag) = (vec![], vec![]);
        for i in 0..all.len() {
            if vals[i].len() < 2 {
                continue;
            }
            diag.push(collision(&vals[i], &vals[i], true) * 100.0);
            for j in i + 1..all.len() {
                if vals[j].len() >= 2 {
                    pairs.push((
                        collision(&vals[i], &vals[j], false) * 100.0,
                        all[i].0,
                        all[j].0,
                    ));
                }
            }
        }
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let hi: Vec<String> = pairs
            .iter()
            .filter(|x| x.0 > 0.0)
            .take(5)
            .map(|(c, a, b)| format!("{}–{} {c:.0}%", a.name(), b.name()))
            .collect();
        println!("\n一致の高い組: {}", hi.join("、"));
        let off = pairs.iter().map(|x| x.0).sum::<f64>() / pairs.len().max(1) as f64;
        let dg = diag.iter().sum::<f64>() / diag.len().max(1) as f64;
        let nz = pairs.iter().filter(|x| x.0 > 0.0).count();
        summary.push((d.clone(), diag.len(), dg, off, nz, pairs.len()));
    }
    println!(
        "\n## 4. まとめ (最頻の 1 小節の型の、ジャンル間の一致の確率の平均 / ジャンル内の平均)\n"
    );
    println!(
        "| 次元 | ジャンル数 | ジャンル内 % | ジャンル間 % | 間 / 内 | 一致が 0 でない組 |\n|---|---:|---:|---:|---:|---:|"
    );
    for (d, k, dg, off, nz, np) in &summary {
        println!(
            "| {d} | {k} | {dg:.1} | {off:.2} | {:.2} | {nz} / {np} |",
            off / dg.max(1e-9)
        );
    }

    // 5. 分類していないトラック (BACKING の漏れの確認)
    println!("\n## 5. ベース・ドラム・主旋律・効果音・バッキングのどれでもないトラック\n");
    for (g, songs) in &all {
        let o: BTreeSet<&String> = songs.iter().flat_map(|s| &s.other).collect();
        if !o.is_empty() {
            println!(
                "- {}: {}",
                g.name(),
                o.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(" ")
            );
        }
    }
}

/// バッキングを変えた後の音量 (docs/backing.md 8 章): 全ジャンル × seed 11・23・37 を描画して、RMS (-17〜-14 dBFS)・
/// peak (-1.0 dBFS 以下)・モノラル化 (-1.5 dB 以内) を出す。WAV は書かない
/// `IBGM_TEST_JOBS=2 cargo test --release -p ibgm-compose --features reports -- --test-threads=2 --ignored --nocapture backing_loudness_report`
#[test]
#[ignore]
fn backing_loudness_report() {
    let jobs: Vec<(Genre, u64)> = GENRES
        .iter()
        .flat_map(|&g| [11, 23, 37].map(|s| (g, s)))
        .collect();
    let mut bad = 0;
    println!("| genre | seed | RMS dBFS | peak dBFS | モノラル化 dB |\n|---|---:|---:|---:|---:|");
    for (&(g, seed), x) in jobs.iter().zip(super::super::common::songs(&jobs)) {
        let ok =
            (-17.0..=-14.0).contains(&x.rms_db) && x.peak_db <= -1.0 + 1e-6 && x.mono_db >= -1.5;
        bad += !ok as usize;
        println!(
            "| {g:?} | {seed} | {:.2} | {:.2} | {:.2} |{}",
            x.rms_db,
            x.peak_db,
            x.mono_db,
            if ok { "" } else { " ← 外れ" }
        );
    }
    println!("外れ {bad} / {}", jobs.len());
}

/// 聴きどころの一覧: ジャンルごとに seed 1〜3 で、作り直した型 (`bk_*`)・ストライド・キメ・合いの手・食いのある小節
/// `cargo test --release -p ibgm-compose --features reports -- --ignored --nocapture backing_listen_report`
#[test]
#[ignore]
fn backing_listen_report() {
    for g in GENRES {
        for seed in 1..=3 {
            let s = generate(g, seed, &Options::default());
            let Some(t) = s.tracks.iter().find(|t| t.name == "chords") else {
                continue;
            };
            let mut by: BTreeMap<String, Vec<u32>> = BTreeMap::new();
            for pl in t.clips.iter().filter(|p| p.param.is_none()) {
                let c = pl.clip.trim_end_matches("_sw");
                let kind = if c.starts_with("fill_ant") {
                    "食い".to_string()
                } else if let Some(r) = c.strip_prefix("bk_") {
                    let k = r.split('_').next().unwrap();
                    if c.contains("_t_") {
                        format!("ストライド {k}")
                    } else {
                        k.to_string()
                    }
                } else {
                    continue;
                };
                by.entry(kind)
                    .or_default()
                    .extend(pl.at.bar..pl.at.bar + pl.loops);
            }
            let line: Vec<String> = by
                .iter()
                .map(|(k, v)| format!("{k} {}〜{} ({} 小節)", v[0], v[v.len() - 1], v.len()))
                .collect();
            println!("{g:?} {seed}: {}", line.join("、"));
        }
    }
}
