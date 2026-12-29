//! メロディのレポート (指標の平均、非和声音の分類)

use super::super::common::*;
use crate::compose::*;

/// メロディ指標のジャンル別平均を表にする (改善前後の比較用:
/// `cargo test --release -- --ignored melody_report --nocapture`)
#[test]
#[ignore]
fn melody_report() {
    println!(
        "| genre | 同音 | 2 度 | 3 度 | 4〜5 度 | 6 度以上 | 音階の連続 最長 | 連続の割合 | 音価の種類 | 最高音の位置 | 強拍 CT | 強拍 CT+テンション | 跳躍後の反行 | リズムの種類 | 最頻リズム | 弱起 (回/曲) | 弱起 (4 小節頭) | 弱起 (モチーフ) | セクション頭の弱起 | サビ相当の頭の弱起 | それ以外の 4 小節頭の弱起 | 弱起の長さ [≤8分 ≤1拍 ≤1.5拍 ≤2拍 >2拍] |"
    );
    println!(
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"
    );
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..105).collect();
    for g in GENRES {
        let ms: Vec<MelodyStats> = seeds
            .iter()
            .map(|&seed| analyze(&generate(g, seed, &Options::default())))
            .collect();
        let n = ms.len() as f64;
        let avg = |f: &dyn Fn(&MelodyStats) -> f64| ms.iter().map(f).sum::<f64>() / n;
        let mut lens = [0; 5];
        for m in &ms {
            for (a, b) in lens.iter_mut().zip(m.pickup_lens) {
                *a += b;
            }
        }
        println!(
            "| {g:?} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.1} (最大 {}) | {:.2} | {:.1} | {:.2} | {:.2} | {:.2} | {:.2} | {:.1} | {:.2} | {:.1} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {lens:?} |",
            avg(&|m| m.intervals[0]),
            avg(&|m| m.intervals[1]),
            avg(&|m| m.intervals[2]),
            avg(&|m| m.intervals[3]),
            avg(&|m| m.intervals[4]),
            avg(&|m| m.max_scale_run as f64),
            ms.iter().map(|m| m.max_scale_run).max().unwrap(),
            avg(&|m| m.scale_run_ratio),
            avg(&|m| m.dur_kinds as f64),
            avg(&|m| m.climax_pos),
            avg(&|m| m.strong_chord_tone),
            avg(&|m| m.strong_stable),
            avg(&|m| m.leap_recovery),
            avg(&|m| m.distinct_rhythms as f64),
            avg(&|m| m.top_rhythm_share),
            avg(&|m| m.pickup_count as f64),
            avg(&|m| m.pickup_ratio),
            avg(&|m| m.pickup_motif_ratio),
            avg(&|m| m.entry_pickup_ratio),
            avg(&|m| m.main_entry_pickup_ratio),
            avg(&|m| m.inner_pickup_ratio),
        );
    }
}

/// 非和声音の分類のジャンル別の合計 (`cargo test --release -- --ignored nct_report --nocapture`)。
/// `NCT_DEBUG=pianohouse,1` で、その曲の説明できない音を前後の音と生成時の役割つきで表示する
#[test]
#[ignore]
fn nct_report() {
    println!(
        "| genre | 音数 | CT | 経過 | 強拍/長い経過 | 刺繍 | 倚音 | 掛留 | 先取 | 逸音 | テンション | 浮いた音 | 浮いた音の割合 | 伸ばした音の衝突 | 跳躍の連続 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for g in GENRES {
        let mut t = Nct::default();
        for seed in 1..=20 {
            t.add(&nct(&generate(g, seed, &Options::default())));
        }
        println!(
            "| {g:?} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.3} | {} | {} |",
            t.total(),
            t.chord_tone,
            t.passing,
            t.accented_passing,
            t.neighbor,
            t.appoggiatura,
            t.suspension,
            t.anticipation,
            t.escape,
            t.tension,
            t.floating,
            t.floating as f64 / t.total() as f64,
            t.held_clash,
            t.leap_chain
        );
    }
    // 浮いた音の内訳 (前後の音の形と、生成時の音型・役割)
    let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
    for g in GENRES {
        for seed in 1..=20 {
            let s = generate(g, seed, &Options::default());
            let p = plan_for(g.def(), seed, &Options::default());
            let h = Harm::new(p.scale, &p.chords);
            let mel = compose_melody(&p, &h, &mut Rng::new(mixed_seed(g.def(), seed), "melody"));
            for &name in MELODY_TRACKS {
                let ev = stats::expand(&s, name);
                for i in 0..ev.len() {
                    if stats::classify(&ev, i) != NctKind::Floating {
                        continue;
                    }
                    let e = ev[i];
                    let joined = |a: &stats::Ev, b: &stats::Ev| b.beat - (a.beat + a.dur) <= 0.5;
                    let pv = i.checked_sub(1).map(|k| ev[k]).filter(|x| joined(x, &e));
                    let nx = ev.get(i + 1).copied().filter(|x| joined(&e, x));
                    let shape = match (pv, nx) {
                        (_, None) => "解決しないまま休符・フレーズの終わり",
                        (Some(a), _) if a.midi == e.midi => {
                            "同じ高さのままコードが変わった (連打・ペダル・伸ばし)"
                        }
                        (_, Some(b)) if !stats_ct(&b) => {
                            "解決先も非和声音 (2 度の連なりがコードトーンに着かない)"
                        }
                        (Some(a), Some(b))
                            if (e.midi - a.midi).abs() > 2 && (b.midi - e.midi).abs() > 2 =>
                        {
                            "跳躍で入って跳躍で出る"
                        }
                        _ => "その他 (順次で入り跳躍で出る等)",
                    };
                    let t = (e.beat * (4 * S16) as f64).round() as i32;
                    let role = mel
                        .tracks
                        .get(name)
                        .and_then(|mt| mt.notes.iter().find(|n| n.start == t))
                        .map_or("?".to_string(), |n| format!("{:?}/{:?}", n.role, n.fig));
                    *kinds.entry(format!("形: {shape}")).or_default() += 1;
                    *kinds.entry(format!("生成時: {role}")).or_default() += 1;
                }
            }
        }
    }
    for (k, n) in &kinds {
        println!("{k}: {n}");
    }
    if let Ok(v) = std::env::var("NCT_DEBUG") {
        let (g, seed) = v.split_once(',').unwrap();
        let (g, seed): (Genre, u64) = (g.parse().unwrap(), seed.parse().unwrap());
        // NCT_MOOD=-2 などで明るさの設定 (--mood) を指定する
        let opts = Options {
            mood: std::env::var("NCT_MOOD").ok().map(|v| v.parse().unwrap()),
            ..Options::default()
        };
        let s = generate(g, seed, &opts);
        // 生成時の役割 (骨格音・経過音・倚音・アウフタクト) を引けるように作り直す
        let p = plan_for(g.def(), seed, &opts);
        let h = Harm::new(p.scale, &p.chords);
        let mel = compose_melody(&p, &h, &mut Rng::new(mixed_seed(g.def(), seed), "melody"));
        for &name in MELODY_TRACKS {
            let ev = stats::expand(&s, name);
            for i in 0..ev.len() {
                let k = stats::classify(&ev, i);
                if k != NctKind::Floating && std::env::var("NCT_ALL").is_err() {
                    continue;
                }
                let t = (ev[i].beat * (4 * S16) as f64).round() as i32;
                let role = mel
                    .tracks
                    .get(name)
                    .and_then(|mt| mt.notes.iter().find(|n| n.start == t))
                    .map(|n| format!("{:?}/{:?}", n.role, n.fig));
                let ctx: Vec<String> = ev[i.saturating_sub(2)..(i + 3).min(ev.len())]
                    .iter()
                    .map(|e| format!("{}{}", e.midi, if stats_ct(e) { "" } else { "*" }))
                    .collect();
                println!(
                    "{name} 小節 {} 拍 {:.2} {:?} {} [{}] chord {:?}",
                    t / BAR + 1,
                    (t % BAR) as f64 / (4 * S16) as f64 + 1.0,
                    k,
                    role.unwrap_or_default(),
                    ctx.join(" "),
                    p.chords[(t / BAR) as usize]
                );
            }
        }
    }
}

fn stats_ct(e: &stats::Ev) -> bool {
    e.mask >> e.midi.rem_euclid(12) & 1 == 1
}

/// 主旋律の和音 (ハモリ) の数・位置・音程の分布をジャンル別に表にする (10 シード:
/// `cargo test --release -- --ignored harmony_notes_report --nocapture`)。`HARM_LIST=1` で 1 曲ごとの一覧
/// (小節.拍、セクション、主旋律の MIDI、重ねた音程) も出す。`HARM_SEEDS=1,2` でシードを指定
#[test]
#[ignore]
fn harmony_notes_report() {
    use super::super::melody::harm_notes;
    use std::collections::{BTreeMap, BTreeSet};
    let seeds: Vec<u64> = std::env::var("HARM_SEEDS")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_else(|| SEEDS.iter().copied().chain(100..105).collect());
    let list = std::env::var("HARM_LIST").is_ok();
    println!(
        "| genre | ハモリのある曲 | 箇所 / 曲 | うち 3 和音 | 最初 / 途中 / 最後のドロップ (箇所 / セクション) | 小節頭の割合 | 音程 (半音: 割合) |"
    );
    println!("|---|---|---|---|---|---|---|");
    for g in GENRES {
        let (mut with, mut places, mut triads, mut down) = (0, 0, 0, 0);
        let mut ivs: BTreeMap<i32, usize> = BTreeMap::new();
        let mut by_pos = [(0usize, 0usize); 3];
        for &seed in &seeds {
            let s = generate(g, seed, &Options::default());
            let hs = harm_notes(&s);
            with += !hs.is_empty() as usize;
            let mut at: BTreeMap<i64, Vec<i32>> = BTreeMap::new();
            for (sec, e, top) in &hs {
                let iv = top.map_or(0, |t| t.midi - e.midi);
                *ivs.entry(iv).or_default() += 1;
                at.entry((e.beat * 4.0).round() as i64)
                    .or_default()
                    .push(iv);
                if list {
                    println!(
                        "{g:?} seed {seed}: {}.{} {} 主旋律 {} に {} 半音下 ({} 拍)",
                        (e.beat / 4.0).floor() as i64 + 1,
                        (e.beat % 4.0) + 1.0,
                        sec.name,
                        top.map_or(0, |t| t.midi),
                        iv,
                        e.dur
                    );
                }
            }
            places += at.len();
            triads += at.values().filter(|v| v.len() > 1).count();
            down += at.keys().filter(|&&t| t % 16 == 0).count();
            // 盛り上がるセクション (ドロップ相当、リフを除く) を順に最初 / 途中 / 最後に分ける
            let secs: Vec<_> = s
                .sections
                .iter()
                .filter(|x| {
                    x.kind == crate::score::SectionKind::Drop && !x.name.starts_with("synth riff")
                })
                .collect();
            for (i, x) in secs.iter().enumerate() {
                let k = if i + 1 == secs.len() {
                    2
                } else if i == 0 {
                    0
                } else {
                    1
                };
                let n = hs
                    .iter()
                    .filter(|h| h.0.at == x.at)
                    .map(|h| (h.1.beat * 4.0).round() as i64)
                    .collect::<BTreeSet<_>>()
                    .len();
                by_pos[k].0 += n;
                by_pos[k].1 += 1;
            }
        }
        let n = seeds.len() as f64;
        let total: usize = ivs.values().sum();
        let dist: Vec<String> = ivs
            .iter()
            .map(|(k, v)| format!("{k}: {:.2}", *v as f64 / total.max(1) as f64))
            .collect();
        let pos: Vec<String> = by_pos
            .iter()
            .map(|&(a, b)| format!("{:.1}", a as f64 / b.max(1) as f64))
            .collect();
        println!(
            "| {g:?} | {with} / {} | {:.1} | {:.2} | {} | {:.2} | {} |",
            seeds.len(),
            places as f64 / n,
            triads as f64 / places.max(1) as f64,
            pos.join(" / "),
            down as f64 / places.max(1) as f64,
            dist.join(", ")
        );
    }
}

/// メロディのスケール外の音 (docs/melody.md 6.6): 全ジャンル × `SCALE_SEEDS` (既定 100) シードで、旋律系のトラック
/// ([`stats::LINE_TRACKS`] とハモリ) のスケール外の音を、そのときのコードの種類で分類する。伴奏のアルペジオ
/// (follow: chord のトラック) のスケール外の音と、そのうち C5 以上の音の数も出す。`SCALE_GENRE=bigroom` で、
/// そのジャンルの例を表示する (`cargo test --release -- --ignored scale_report --nocapture`)
#[test]
#[ignore]
fn scale_report() {
    use stats::OutKind as K;
    use std::collections::BTreeMap;
    let n: u64 = std::env::var("SCALE_SEEDS").map_or(100, |v| v.parse().unwrap());
    let show = std::env::var("SCALE_GENRE").ok();
    let names = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    let name = |m: i32| {
        format!(
            "{}{}",
            names[m.rem_euclid(12) as usize],
            m.div_euclid(12) - 1
        )
    };
    println!(
        "| genre | 音数 | スケール外 | 曲数 | dim | sus | 転調の準備・予兆 | 短調の V | セカンダリー | 借用 | ダイアトニック上の半音 | うちコードトーン | 転調先のキーの弱起 | 伴奏アルペジオのスケール外 (C5 以上) | 彩りの和音の上の強拍・長い音の半音の衝突 (うち pulse2) |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for g in GENRES {
        let (mut total, mut next, mut songs, mut ct) = (0, 0, 0, 0);
        let mut by: BTreeMap<K, usize> = BTreeMap::new();
        let mut tracks: BTreeMap<&str, usize> = BTreeMap::new();
        let mut per_seed: Vec<(u64, usize)> = vec![];
        let (mut arp, mut arp_hi, mut rubs, mut rubs_p2) = (0, 0, 0, 0);
        // follow: chord の伴奏の単音のトラック別 [音数, スケール外, うち C4 以上, うち C5 以上]
        let mut follow: BTreeMap<String, [usize; 4]> = BTreeMap::new();
        let mut examples = vec![];
        let shown = show
            .as_deref()
            .is_some_and(|x| format!("{g:?}").eq_ignore_ascii_case(x));
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            let (outs, t, nk) = stats::scale_outs(&s, stats::LINE_TRACKS);
            total += t;
            next += nk;
            songs += !outs.is_empty() as usize;
            if !outs.is_empty() {
                per_seed.push((seed, outs.len()));
            }
            for o in &outs {
                *by.entry(o.kind).or_default() += 1;
                *tracks.entry(o.track).or_default() += 1;
                ct += o.chord_tone as usize;
                if !shown {
                    continue;
                }
                let bar = (o.beat / 4.0).floor() as u32 + 1;
                let chord = s
                    .chords
                    .iter()
                    .find(|c| (c.at..c.at + c.prog.0.len() as u32).contains(&bar))
                    .map(|c| {
                        c.prog.0[(bar - c.at) as usize]
                            .iter()
                            .map(|x| x.to_string())
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_default();
                let key = s.key.iter().rfind(|k| k.at.bar <= bar).unwrap();
                examples.push(format!(
                    "seed {seed} 小節 {bar} 拍 {:.2} {} {} (キー {} {:?}、コード {chord}): {:?}{}",
                    o.beat % 4.0 + 1.0,
                    o.track,
                    name(o.midi),
                    key.root.name,
                    key.scale,
                    o.kind,
                    if o.chord_tone { " 構成音" } else { "" }
                ));
            }
            let rs = stats::chromatic_rubs(&s);
            rubs += rs.len();
            rubs_p2 += rs.iter().filter(|r| r.0 == "pulse2").count();
            if shown {
                for (t, beat, midi, dur) in rs {
                    examples.push(format!(
                        "seed {seed} 小節 {} 拍 {:.2} {t} {} ({dur} 拍): 半音の衝突",
                        (beat / 4.0).floor() + 1.0,
                        beat % 4.0 + 1.0,
                        name(midi)
                    ));
                }
            }
            for t in stats::chord_follow_tracks(&s) {
                let (ao, nt, _) = stats::chord_mono_outs(&s, &[t]);
                if nt == 0 {
                    continue;
                }
                let e = follow.entry(t.to_string()).or_default();
                e[0] += nt;
                e[1] += ao.len();
                e[2] += ao.iter().filter(|o| o.midi >= 60).count();
                e[3] += ao.iter().filter(|o| o.midi >= 72).count();
                arp += ao.len();
                arp_hi += ao.iter().filter(|o| o.midi >= 72).count();
                if shown {
                    for o in &ao {
                        examples.push(format!(
                            "seed {seed} 小節 {} 拍 {:.2} {t} {}: {:?}",
                            (o.beat / 4.0).floor() + 1.0,
                            o.beat % 4.0 + 1.0,
                            name(o.midi),
                            o.kind
                        ));
                    }
                }
            }
        }
        let k = |x: K| by.get(&x).copied().unwrap_or(0);
        let outs: usize = by.values().sum();
        println!(
            "| {g:?} | {total} | {outs} ({:.2}%) | {songs}/{n} | {} | {} | {} | {} | {} | {} | {} | {ct} | {next} | {arp} ({arp_hi}) | {rubs} ({rubs_p2}) |",
            outs as f64 * 100.0 / total.max(1) as f64,
            k(K::Dim),
            k(K::Sus),
            k(K::Modulation),
            k(K::MajorV),
            k(K::Secondary),
            k(K::Borrowed),
            k(K::Diatonic),
        );
        let f: Vec<String> = follow
            .iter()
            .map(|(t, v)| format!("{t} {}/{} (C4 以上 {}, C5 以上 {})", v[1], v[0], v[2], v[3]))
            .collect();
        println!(
            "    follow: chord の単音の伴奏 (スケール外/音数): {}",
            f.join("、")
        );
        if outs > 0 {
            per_seed.sort_by_key(|x| std::cmp::Reverse(x.1));
            println!("    トラック別: {tracks:?}");
            println!("    多いシード: {:?}", &per_seed[..per_seed.len().min(10)]);
        }
        for e in examples.iter().take(60) {
            println!("    {e}");
        }
    }
}

/// 主旋律 (lead) のリズム: ユーロビートのシンセリフ・サビと、他のジャンルのドロップ (サビ相当) の音価の分布・
/// 1 小節の音数・同音連打・最長の音・休符・シンコペーション・発音位置 (`LEAD_SEEDS` 曲、既定 100。
/// `cargo test --release -- --ignored lead_rhythm_report --nocapture`)
#[test]
#[ignore]
fn lead_rhythm_report() {
    use super::super::melody::LeadRhythm;
    let n: u64 = std::env::var("LEAD_SEEDS").map_or(100, |v| v.parse().unwrap());
    let rows: Vec<(String, LeadRhythm)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .iter()
            .map(|&g| {
                crate::test_jobs::spawn(sc, move || {
                    let (mut riff, mut drop) = (LeadRhythm::default(), LeadRhythm::default());
                    // 曲全体の同音連続の最長 (melody_quality の上限 4) を超える曲の数
                    let mut over = 0;
                    for seed in 1..=n {
                        let s = generate(g, seed, &Options::default());
                        over += (analyze(&s).max_same_run > 4) as usize;
                        riff.add(&s, |x| x.name.starts_with("synth riff"));
                        drop.add(&s, |x| {
                            x.kind == SectionKind::Drop && !x.name.starts_with("synth riff")
                        });
                    }
                    let mut v = vec![];
                    if riff.notes > 0 {
                        v.push((format!("{g:?} シンセリフ"), riff));
                    }
                    let name = if g == Genre::Eurobeat {
                        "サビ"
                    } else {
                        "ドロップ"
                    };
                    v.push((format!("{g:?} {name} (同音連続 > 4: {over} 曲)"), drop));
                    v
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!(
        "| 区間 | 音数/小節 | 16 分 | 8 分 | 付点 8 分 | 4 分 | 付点 4 分以上 | 8 分以下 | 2 拍以上 (うちフレーズ末) | 同音の連続 | 最長 (拍) | 休符 | シンコペーション |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for (name, r) in &rows {
        println!(
            "| {name} | {:.1} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.3} ({}/{}) | {:.2} | {} | {:.2} | {:.2} |",
            r.per_bar(),
            r.share(0),
            r.share(1),
            r.share(2),
            r.share(3),
            r.share(4),
            r.short(),
            r.long.0 as f64 / r.notes.max(1) as f64,
            r.long.1,
            r.long.0,
            r.same.0 as f64 / r.same.1.max(1) as f64,
            r.longest,
            r.rest(),
            r.synco as f64 / r.notes.max(1) as f64,
        );
    }
    println!("\n発音位置 (小節内の 16 分位置ごとの割合 %)");
    for (name, r) in &rows {
        let v: Vec<String> = r
            .onsets
            .iter()
            .map(|&x| format!("{:.0}", x as f64 * 100.0 / r.notes.max(1) as f64))
            .collect();
        println!("    {name}: {}", v.join(" "));
    }
}

/// ユーロビートの主旋律のトラックをセクションの種類ごとに数える (docs/melody.md 6.15): 打数/小節 (連打は 1 打ずつ)、
/// 音の長さの分布 [16 分, 8 分, 付点 8 分〜4 分, それより長い]、和音になっている打の割合 (同じトラックのハモリか下支えが
/// 鳴っている、または分散和音の打)、下支えの付いた打・分散和音の打の割合。シード `SEEDS` の 5 曲 (`EURO_LINES_SEEDS` で 1〜N)。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored euro_lines_report --nocapture`
#[test]
#[ignore]
fn euro_lines_report() {
    use std::collections::BTreeMap;
    // (セクション, トラック) → (打数, 小節, 長さ 4 種, 和音, 下支え, 分散和音)
    type Row = (usize, u32, [usize; 4], usize, usize, usize);
    let mut rows: BTreeMap<(String, &str), Row> = BTreeMap::new();
    let seeds: Vec<u64> = match std::env::var("EURO_LINES_SEEDS") {
        Ok(n) => (1..=n.parse().unwrap()).collect(),
        Err(_) => SEEDS.to_vec(),
    };
    // 分散和音の打のうち伴奏のアルペジオ (arp) が同時に鳴る数・全数、その時の arp と分散和音の音の高さの差 (半音) の合計と
    // 1 オクターブ以内に入る数
    let (mut with_arp, mut spread_n, mut diff, mut close) = (0, 0, 0i64, 0);
    for seed in seeds {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let arp = stats::expand(&s, "arp");
        for track in ["lead", "vox"] {
            for x in stats::expand_spread(&s, track) {
                spread_n += 1;
                if let Some(a) = arp
                    .iter()
                    .rfind(|a| a.beat <= x.beat + 1e-9 && x.beat < a.beat + a.dur - 1e-9)
                {
                    with_arp += 1;
                    diff += (a.midi - x.midi) as i64;
                    close += ((a.midi - x.midi).abs() < 12) as usize;
                }
            }
        }
        for track in ["riff", "lead", "vox", "keys", "keys_pno"] {
            let ev = stats::expand_hits(&s, track);
            let harm = stats::expand_harm(&s, track);
            let under = stats::expand_under(&s, track);
            let spread = stats::expand_spread(&s, track);
            let sounding = |v: &[stats::Ev], t: f64| {
                v.iter()
                    .any(|e| e.beat <= t + 1e-9 && t < e.beat + e.dur - 1e-9)
            };
            for sec in &s.sections {
                let (a, b) = (
                    (sec.at - 1) as f64 * 4.0,
                    (sec.at + sec.bars - 1) as f64 * 4.0,
                );
                let v: Vec<&stats::Ev> = ev
                    .iter()
                    .filter(|e| e.beat >= a - 1e-9 && e.beat < b)
                    .collect();
                if v.len() < sec.bars as usize {
                    continue;
                }
                // "sabi 2 (strip)" → "sabi"
                let kind: String = sec
                    .name
                    .split(' ')
                    .take_while(|w| !w.starts_with(|c: char| c.is_ascii_digit()))
                    .collect::<Vec<_>>()
                    .join(" ");
                let r = rows.entry((kind, track)).or_default();
                r.1 += sec.bars;
                for e in v {
                    r.0 += 1;
                    let d = (e.dur * 4.0).round() as i32;
                    r.2[match d {
                        ..=1 => 0,
                        2 => 1,
                        3 | 4 => 2,
                        _ => 3,
                    }] += 1;
                    let u = sounding(&under, e.beat);
                    let sp = spread.iter().any(|x| (x.beat - e.beat).abs() < 1e-6);
                    r.3 += (u || sp || sounding(&harm, e.beat)) as usize;
                    r.4 += u as usize;
                    r.5 += sp as usize;
                }
            }
        }
    }
    println!(
        "分散和音の打 {spread_n}、うち arp が同時に鳴る {with_arp} (arp − 分散 平均 {:+.1} 半音、1 オクターブ以内 {close})",
        diff as f64 / with_arp.max(1) as f64
    );
    println!(
        "| セクション | トラック | 打数/小節 | 16 分 | 8 分 | 付点 8 分〜4 分 | それより長い | 和音 | 下支え | 分散和音 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for ((kind, track), (n, bars, d, ch, un, sp)) in rows {
        let f = |x: usize| x as f64 / n.max(1) as f64;
        println!(
            "| {kind} | {track} | {:.1} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |",
            n as f64 / bars as f64,
            f(d[0]),
            f(d[1]),
            f(d[2]),
            f(d[3]),
            f(ch),
            f(un),
            f(sp)
        );
    }
}

/// メロディのコードに対する動きの似かより (docs/melody.md 6.16・docs/variety.md 13 章):
/// 強拍・全音のコード内の位置、音程の 2-gram、2 小節の輪郭、コードの変わり目で同じ音を保つ割合をジャンルごとに平均し、
/// 曲どうしの余弦類似度をジャンル内・ジャンル間で平均する。曲数は `MOTION_SEEDS` (既定 30、seed 1〜N)。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored --nocapture melody_motion_report`
#[test]
#[ignore]
fn melody_motion_report() {
    use super::super::melody::{Motion, cosine, motion};
    let n: u64 = std::env::var("MOTION_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    let all: Vec<(Genre, Vec<Motion>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .iter()
            .map(|&g| sc.spawn(move || (g, (1..=n).map(|s| motion(g, s)).collect())))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    const DEG: [&str; 8] = ["R", "3", "5", "7", "9", "11", "13", "他"];
    let header = |what: &str| {
        println!(
            "| {what} | 曲数 | 強拍 {} | 全音 9・11・13 | 輪郭 上・下・山・谷・平 | 保つ | ペンタ |",
            DEG.join(" ")
        );
        println!("|---|---|---|---|---|---|---|");
    };
    let print_row = |label: String, ms: &[&Motion]| {
        let k = ms.len().max(1) as f64;
        let avg = |f: &dyn Fn(&Motion) -> f64| ms.iter().map(|m| f(m)).sum::<f64>() / k;
        let row = |r: std::ops::Range<usize>, f: &dyn Fn(&Motion, usize) -> f64| {
            r.map(|i| format!("{:.2}", avg(&|m| f(m, i))))
                .collect::<Vec<_>>()
                .join(" ")
        };
        println!(
            "| {label} | {} | {} | {} | {} | {:.2} | {:.2} |",
            ms.len(),
            row(0..8, &|m, i| m.strong[i]),
            row(4..7, &|m, i| m.all[i]),
            row(0..5, &|m, i| m.contour[i]),
            avg(&|m| m.hold),
            avg(&|m| m.penta)
        );
    };
    header("genre");
    for (g, ms) in &all {
        print_row(format!("{g:?}"), &ms.iter().collect::<Vec<_>>());
    }
    // 動きの型ごと (素材が 1 つのジャンルだけ: ユーロビート・チップチューンは素材ごとに型が違うので除く)
    println!();
    header("動きの型");
    let single: Vec<&Motion> = all
        .iter()
        .filter(|(g, _)| !matches!(g, Genre::Eurobeat | Genre::Chiptune))
        .flat_map(|(_, ms)| ms.iter())
        .collect();
    let mut kinds: Vec<crate::compose::melody::Motion> = single
        .iter()
        .filter_map(|m| m.kinds.first().copied())
        .collect();
    kinds.sort();
    kinds.dedup();
    for k in kinds {
        let ms: Vec<&Motion> = single
            .iter()
            .copied()
            .filter(|m| m.kinds.first() == Some(&k))
            .collect();
        print_row(format!("{k:?}"), &ms);
    }
    // 曲どうしの類似度 (特徴ごと。保つ割合は 1 − 差)
    type Feat<'a> = (&'a str, &'a dyn Fn(&Motion) -> Vec<f64>);
    let feats: [Feat; 5] = [
        ("強拍の位置", &|m| m.strong.to_vec()),
        ("全音の位置", &|m| m.all.to_vec()),
        ("音程 2-gram", &|m| m.ngram.clone()),
        ("輪郭", &|m| m.contour.to_vec()),
        ("保つ", &|m| vec![m.hold]),
    ];
    let sim = |a: &Motion, b: &Motion| -> Vec<f64> {
        feats
            .iter()
            .map(|(_, f)| {
                let (x, y) = (f(a), f(b));
                if x.len() == 1 {
                    1.0 - (x[0] - y[0]).abs()
                } else {
                    cosine(&x, &y)
                }
            })
            .collect()
    };
    let mut within = vec![0.0; feats.len()];
    let mut between = vec![0.0; feats.len()];
    let (mut nw, mut nb) = (0.0, 0.0);
    let names: Vec<&str> = feats.iter().map(|f| f.0).collect();
    println!();
    println!("| genre | ジャンル内の類似度 ({}) |", names.join(" / "));
    println!("|---|---|");
    for (gi, (g, ms)) in all.iter().enumerate() {
        let mut w = vec![0.0; feats.len()];
        let mut c = 0.0;
        for i in 0..ms.len() {
            for j in i + 1..ms.len() {
                for (x, s) in w.iter_mut().zip(sim(&ms[i], &ms[j])) {
                    *x += s;
                }
                c += 1.0;
            }
            for (_, ms2) in all.iter().skip(gi + 1) {
                for m2 in ms2 {
                    for (x, s) in between.iter_mut().zip(sim(&ms[i], m2)) {
                        *x += s;
                    }
                    nb += 1.0;
                }
            }
        }
        for (a, x) in within.iter_mut().zip(&w) {
            *a += x;
        }
        nw += c;
        let w: Vec<String> = w.iter().map(|x| format!("{:.3}", x / c)).collect();
        println!("| {g:?} | {} |", w.join(" / "));
    }
    let f = |v: &[f64], n: f64| {
        v.iter()
            .map(|x| format!("{:.3}", x / n))
            .collect::<Vec<_>>()
            .join(" / ")
    };
    println!("| (全ジャンル) ジャンル内 | {} |", f(&within, nw));
    println!("| (全ジャンル) ジャンル間 | {} |", f(&between, nb));
}

/// キメ・最高潮の 7 度・9 度 (docs/melody.md 6.22) のジャンル別の数 (主旋律 `lead` のドロップ。`PEAK_SEEDS` 曲、既定 30):
/// 8 小節ごとの頂点・キメ (1・3 拍目の頭の付点 4 分以上) のうち 7 度・9 度の割合、そのうち解決した割合、構成音と半音で
/// ぶつかった数、強拍のコードトーンの割合、浮いた非和声音の割合 (`nct`、メロディのトラック全部)、半音の衝突の割合
/// (`clashes`、シンセのトラック全部)。`PEAK_LIST=bigroom,1,2` でその曲の 7 度・9 度の場所 (小節・拍・根音からの半音) を出す。
/// `PEAK_MODE=minor` で短調系の曲だけ (7 度・9 度には短調系の曲の 11 度・13 度を含む。`stats::peak_tones`)。
/// `IBGM_TEST_JOBS=8 cargo test --release -p ibgm-compose --features reports -- --ignored --nocapture peak_tension_report`
#[test]
#[ignore]
fn peak_tension_report() {
    if let Ok(v) = std::env::var("PEAK_LIST") {
        let mut it = v.split(',');
        let g: Genre = it.next().unwrap().parse().unwrap();
        for seed in it.map(|s| s.parse::<u64>().unwrap()) {
            let s = generate(g, seed, &Options::default());
            let r = stats::peak_tones(&s);
            println!("{} seed {seed}:", g.name());
            for &name in MELODY_TRACKS {
                let ev = stats::expand(&s, name);
                for i in 0..ev.len() {
                    if stats::classify(&ev, i) == NctKind::Floating {
                        let ctx: Vec<i32> = ev[i.saturating_sub(2)..(i + 3).min(ev.len())]
                            .iter()
                            .map(|e| e.midi)
                            .collect();
                        println!("  浮いた音 {name} 拍 {:.2} {ctx:?}", ev[i].beat);
                    }
                }
            }
            for (bar, beat, rel, top) in r.at {
                let name = match rel {
                    2 => "9 度",
                    5 => "11 度",
                    9 => "13 度",
                    10 => "短 7 度",
                    _ => "長 7 度",
                };
                let kind = if top { "頂点" } else { "キメ" };
                println!("  小節 {bar} 拍 {beat:.2} {name} ({kind})");
            }
        }
    }
    let n: u64 = std::env::var("PEAK_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    // `PEAK_MODE=minor` (major) で短調系 (長調系) の曲だけ数える (スケールの 3 度で分ける)
    let mode = std::env::var("PEAK_MODE").ok();
    let mode = &mode;
    let rows: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || {
                    let mut r = stats::PeakTones::default();
                    let mut nc = Nct::default();
                    let (mut cl, mut steps) = (0, 0);
                    for seed in 1..=n {
                        let s = generate(g, seed, &Options::default());
                        if mode
                            .as_deref()
                            .is_some_and(|m| (m == "minor") != (s.key[0].scale.semis(2) == 3))
                        {
                            continue;
                        }
                        let x = stats::peak_tones(&s);
                        r.tops += x.tops;
                        r.top_ext += x.top_ext;
                        r.kimes += x.kimes;
                        r.kime_ext += x.kime_ext;
                        r.resolved += x.resolved;
                        r.rubs += x.rubs;
                        r.strong += x.strong;
                        r.strong_ct += x.strong_ct;
                        nc.add(&nct(&s));
                        let c = stats::clashes(&s);
                        cl += c.clashes;
                        steps += c.steps;
                    }
                    let pct = |a: usize, b: usize| a as f64 / b.max(1) as f64 * 100.0;
                    format!(
                        "| {} | {} | {:.0} | {} | {:.0} | {:.0} | {} | {:.0} | {:.2} | {:.2} |",
                        g.name(),
                        r.tops,
                        pct(r.top_ext, r.tops),
                        r.kimes,
                        pct(r.kime_ext, r.kimes),
                        pct(r.resolved, r.top_ext + r.kime_ext),
                        r.rubs,
                        pct(r.strong_ct, r.strong),
                        pct(nc.floating, nc.total()),
                        pct(cl, steps),
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("# peak_tension_report ({n} 曲 / ジャンル)\n");
    println!(
        "| genre | 頂点 | 頂点の 7・9 度 % | キメ | キメの 7・9 度 % | 解決 % | ぶつかり | 強拍 CT % | 浮いた音 % | 半音の衝突 % |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for r in rows {
        println!("{r}");
    }
}
