//! 構成・繋ぎのレポート (構成の集計、変奏の描画、最高音と厚み、DJ の繋ぎ目、余韻の衝突、セットアップの重なり)

use super::super::structure::*;
use crate::compose::*;
use std::collections::BTreeSet;

/// メロディの最高音と編曲の厚みの対応 (`cargo test --release -- --ignored climax_report --nocapture`)
#[test]
#[ignore]
fn climax_report() {
    println!(
        "| ジャンル | 最高音のブロックの厚み比 | 最後のドロップが最高音 | 最後のドロップが最も厚い | ドロップごと (最高音@小節 厚み) |"
    );
    println!("|---|---|---|---|---|");
    for g in GENRES {
        let (mut ratio, mut hi, mut thick, mut n) = (0.0, 0, 0, 0);
        let mut ex = String::new();
        for seed in 1..=10 {
            let c = climax(&generate(g, seed, &Options::default()));
            ratio += c.block_ratio();
            hi += c.last_highest as usize;
            thick += c.last_thickest as usize;
            n += 1;
            if seed == 1 {
                ex = c
                    .drops
                    .iter()
                    .map(|d| format!("{}@{} {:.1}", d.0, d.1, d.2))
                    .collect::<Vec<_>>()
                    .join(", ");
            }
        }
        println!(
            "| {g:?} | {:.2} | {hi}/{n} | {thick}/{n} | {ex} |",
            ratio / n as f64
        );
    }
}

/// 曲頭の導入・イントロとドロップの音量と低域 (`cargo test --release -- --ignored section_levels_report --nocapture`。
/// issue #5〜#9・#11・#15 の計測の追試)。seed 42 で、セットアップ・最初のイントロ・最初のドロップ・アウトロの区間全体の
/// RMS と 120 Hz 以下 (2 段の Butterworth) の RMS (dBFS)。`IBGM_GENRES` で絞れる (既定は issue の 7 ジャンル)
#[test]
#[ignore]
fn section_levels_report() {
    use super::super::common::{heavy_genres, lowpass, rms_db};
    use crate::score::SectionKind as K;
    let gs: Vec<Genre> = if std::env::var("IBGM_GENRES").is_ok() {
        heavy_genres()
    } else {
        use Genre::*;
        vec![
            ProgHouse,
            MinimalTechno,
            FutureBass,
            MelodicDubstep,
            Trap,
            BreakbeatHardcore,
            Synthwave,
        ]
    };
    println!("| ジャンル | 区間 | 小節 | RMS | 低域 |");
    println!("|---|---|---|---|---|");
    for g in gs {
        let r = crate::render(&generate(g, 42, &Options::default())).unwrap();
        for kind in [K::Setup, K::Intro, K::Drop, K::Outro] {
            let Some(s) = r.meta.sections.iter().find(|s| s.kind == kind) else {
                continue;
            };
            let (a, e) = (
                r.meta.bars[s.bar as usize - 1] as usize,
                r.meta.bars[(s.bar + s.bars) as usize - 1] as usize,
            );
            let pcm = &r.pcm[2 * a..2 * e];
            let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
            println!(
                "| {g:?} | {kind:?} | {} | {:.1} | {:.1} |",
                s.bar,
                rms_db(pcm),
                rms_db(&lowpass(&mono, 120.0))
            );
        }
    }
}

/// DJ の繋ぎ目の比較 (`cargo test --release -- --ignored dj_pairs_report --nocapture`): 前の曲に合わせて作った 201 曲の
/// 連なり (200 組) と、独立に作った 201 曲の連なりで、テンポ差・音程のずれ (セント)・キーの関係・重なる区間の
/// コードの半音の衝突、キーとテンポのばらつきを比べる
#[test]
#[ignore]
fn dj_pairs_report() {
    fn rot(m: u16, k: i32) -> u16 {
        let k = k.rem_euclid(12) as u32;
        ((m << k) | (m >> ((12 - k) % 12))) & 0xFFF
    }
    let class = |s: &Score, last: bool| {
        let k = if last {
            s.key.last().unwrap()
        } else {
            &s.key[0]
        };
        let iv = k.scale.intervals();
        (k.root.midi
            + if iv.contains(&3) && !iv.contains(&4) {
                3
            } else {
                0
            })
        .rem_euclid(12)
    };
    for chained in [false, true] {
        let mut z = 12345u64;
        let mut prev: Option<Score> = None;
        let mut songs = vec![];
        for _ in 0..201 {
            z = z
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let after = prev.as_ref().filter(|_| chained).map(After::of);
            // 重ねる前提なら、ジャンルは前の曲のテンポに近いものから (再生と同じ)
            let g = match &after {
                Some(a) => next_genre(
                    &GENRES,
                    Some(a),
                    &[],
                    (z >> 11) as f64 / (1u64 << 53) as f64,
                ),
                None => GENRES[(z >> 33) as usize % GENRES.len()],
            };
            let opts = Options {
                after,
                ..Options::default()
            };
            let s = generate(g, z >> 40, &opts);
            prev = Some(s.clone());
            songs.push(s);
        }
        let (mut dbpm, mut cents, mut rel) = (
            BTreeMap::<i32, usize>::new(),
            [0usize; 4],
            BTreeMap::<i32, usize>::new(),
        );
        let (mut rub8, mut bad8, mut rub16, mut bad16) = (0u32, 0, 0u32, 0);
        for w in songs.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            let (ta, tb) = (a.tempo[0].bpm, b.tempo[0].bpm);
            *dbpm.entry((tb - ta).abs().round() as i32).or_default() += 1;
            let shift = 12.0 * (ta / tb).log2();
            let c = (100.0 * shift).abs();
            cents[if c <= 10.0 {
                0
            } else if c <= 20.0 {
                1
            } else if c <= 30.0 {
                2
            } else {
                3
            }] += 1;
            let sh = shift.round() as i32;
            *rel.entry((class(b, false) - class(a, true) + sh).rem_euclid(12))
                .or_default() += 1;
            let (ma, mb) = (bar_masks(a), bar_masks(b));
            let n = ma.len();
            for i in 0..8 {
                let r = rubs(ma[n - 8 + i], rot(mb[i], sh));
                rub8 += r;
                bad8 += (r > 0) as usize;
            }
            for i in 0..16 {
                let r = rubs(ma[n - 16 + i], rot(mb[i], sh));
                rub16 += r;
                bad16 += (r > 0) as usize;
            }
        }
        let keys: BTreeSet<i32> = songs
            .iter()
            .map(|s| s.key[0].root.midi.rem_euclid(12))
            .collect();
        let mut kc = [0usize; 12];
        for s in &songs {
            kc[s.key[0].root.midi.rem_euclid(12) as usize] += 1;
        }
        let bpms: Vec<f64> = songs.iter().map(|s| s.tempo[0].bpm).collect();
        let mut bh = BTreeMap::<i32, usize>::new();
        for b in &bpms {
            *bh.entry(*b as i32).or_default() += 1;
        }
        println!(
            "## {}",
            if chained {
                "前の曲に合わせる"
            } else {
                "独立に作曲"
            }
        );
        println!("テンポ差 (BPM: 組数) {dbpm:?}");
        println!("音程のずれ |セント| ≤10 / ≤20 / ≤30 / >30: {cents:?}");
        println!("キーの関係 (相対長調の主音の差 + 丸めたずれ: 組数) {rel:?}");
        println!(
            "コードの半音の衝突: アウトロ×イントロ 8 小節 平均 {:.2} 組/小節 (衝突のある小節 {:.0}%)、ロングミックス 16 小節 平均 {:.2} 組/小節 ({:.0}%)",
            rub8 as f64 / 1600.0,
            bad8 as f64 / 16.0,
            rub16 as f64 / 3200.0,
            bad16 as f64 / 32.0
        );
        println!("主音のピッチクラス {} 種: {kc:?}", keys.len());
        println!("テンポ (BPM: 曲数) {bh:?}");
    }
}

/// 構成の集計 (`cargo test --release -- --ignored form_report --nocapture`、`FORM_SEEDS` 既定 60)。
/// ジャンルごとの構成の種類数・長さの分布・エネルギーカーブの型 (生成側の Arc と、密度から測った形)・変奏の数、
/// 先頭 3 シードのセクションごとの密度、構成ごとの曲数を出す
#[test]
#[ignore]
fn form_report() {
    let n: u64 = std::env::var("FORM_SEEDS").map_or(60, |v| v.parse().unwrap());
    for g in GENRES {
        let mut forms: BTreeMap<String, usize> = BTreeMap::new();
        let mut arcs: BTreeMap<String, usize> = BTreeMap::new();
        let mut shapes: BTreeMap<String, usize> = BTreeMap::new();
        let mut vars: BTreeMap<String, usize> = BTreeMap::new();
        let mut durs = vec![];
        let mut ex: Vec<String> = vec![];
        // ギャップ・ハーフタイムのある曲の数、ギャップで直接音を止める長さ (拍) と、ドロップのハーフタイムの連続 (小節) の分布
        let (mut gap_songs, mut half_songs) = (0, 0);
        let mut gap_len: BTreeMap<String, usize> = BTreeMap::new();
        let mut half_len: BTreeMap<u32, usize> = BTreeMap::new();
        for seed in 1..=n {
            let p = plan_for(g.def(), seed, &Options::default());
            let s = generate(g, seed, &Options::default());
            gap_songs += (!gap_lengths(&s).is_empty()) as usize;
            for x in &p.secs {
                if let form::Var::Gap(b) = x.var {
                    *gap_len.entry(format!("{b} 拍")).or_default() += 1;
                }
            }
            let runs: Vec<u32> = half_time_runs(&s).into_iter().filter(|&r| r > 0).collect();
            half_songs += (!runs.is_empty()) as usize;
            for r in runs {
                *half_len.entry(r).or_default() += 1;
            }
            let form: Vec<String> = p
                .secs
                .iter()
                .map(|x| format!("{:?}{}", x.part, x.bars))
                .collect();
            *forms.entry(form.join(" ")).or_default() += 1;
            *arcs.entry(format!("{:?}", p.arc)).or_default() += 1;
            let d = section_density(&s);
            *shapes.entry(form::curve_shape(&d)).or_default() += 1;
            for x in &p.secs {
                if let Some(l) = x.var.label() {
                    *vars.entry(l).or_default() += 1;
                }
            }
            durs.push(s.bars as f64 * 240.0 / s.tempo[0].bpm);
            if seed <= 3 {
                let row: Vec<String> = s
                    .sections
                    .iter()
                    .zip(&d)
                    .map(|(x, d)| format!("{} {d:.1}", x.name))
                    .collect();
                ex.push(format!("  seed {seed} ({:?}): {}", p.arc, row.join(" / ")));
            }
        }
        durs.sort_by(f64::total_cmp);
        let mmss = |x: f64| format!("{}:{:02}", x as u32 / 60, x as u32 % 60);
        let q = |f: f64| mmss(durs[((durs.len() - 1) as f64 * f) as usize]);
        println!(
            "\n### {g:?}: 構成 {} 種 / 長さ 最短 {} ・ 25% {} ・ 中央 {} ・ 75% {} ・ 最長 {}",
            forms.len(),
            q(0.0),
            q(0.25),
            q(0.5),
            q(0.75),
            q(1.0)
        );
        println!("カーブの型 (生成) {arcs:?}");
        println!("カーブの形 (密度から) {shapes:?}");
        println!("変奏 {vars:?}");
        println!(
            "ギャップのある曲 {gap_songs}/{n} ({:.0}%) 長さ {gap_len:?} / ドロップのハーフタイムのある曲 {half_songs}/{n} ({:.0}%) 連続の小節数 {half_len:?}",
            gap_songs as f64 * 100.0 / n as f64,
            half_songs as f64 * 100.0 / n as f64
        );
        for e in ex {
            println!("{e}");
        }
        for (k, v) in &forms {
            println!("  {v:3} {k}");
        }
    }
}

/// 構成の変奏 (ギャップ・ハーフタイム・フェイクドロップ・引き算) を含む曲を描画して、NaN が無く RMS が -17〜-14 dBFS に
/// 収まることを確かめる。描画時間は曲の長さとの比を表示する (他の処理と並ぶと遅くなるので assert しない。
/// 1/15 の検査は render_all)。`cargo test --release -- --ignored form_render --nocapture`
#[test]
#[ignore]
fn form_render() {
    let seeds: Vec<u64> = std::env::var("FORM_RENDER_SEEDS").map_or(vec![1, 2, 3], |v| {
        v.split(',').map(|x| x.parse().unwrap()).collect()
    });
    for g in GENRES {
        for &seed in &seeds {
            let s = generate(g, seed, &Options::default());
            let t0 = std::time::Instant::now();
            let r = crate::render(&s).unwrap();
            let el = t0.elapsed().as_secs_f64();
            let secs = r.pcm.len() as f64 / 2.0 / 48000.0;
            let nan = r.pcm.iter().filter(|x| !x.is_finite()).count();
            let rms = 10.0
                * (r.pcm.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / r.pcm.len() as f64)
                    .log10();
            let vars: Vec<String> = s
                .sections
                .iter()
                .filter_map(|x| x.name.split_once(" (").map(|v| v.1.to_string()))
                .filter(|v| !v.starts_with("key"))
                .collect();
            println!(
                "{g:?} {seed}: {}:{:02} RMS {rms:.1} NaN {nan} 描画 {el:.1} 秒 (1/{:.1}) {vars:?}",
                secs as u32 / 60,
                secs as u32 % 60,
                secs / el
            );
            assert_eq!(nan, 0);
            assert!((-17.0..=-14.0).contains(&rms), "{g:?} {seed}: RMS {rms:.1}");
        }
    }
}

/// 重ねない繋ぎのキーの自由度と、エコー / リバーブの余韻との半音の衝突 (docs/harmony.md「曲の繋ぎ目の和声」。
/// `cargo test --release -- --ignored tail_clash_report --nocapture`)。前の曲のアウトロ直前の小節 (余韻になる小節) と、
/// 次の曲の 1〜2 小節 (セットアップなので和声は無く、半音の組は 0 になる) のコードの半音の組を、繋ぎの区分ごとに 200 組で数える
#[test]
#[ignore]
fn tail_clash_report() {
    let mut z = 777u64;
    let mut next = || {
        z = z
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (GENRES[(z >> 33) as usize % GENRES.len()], z >> 40)
    };
    for (label, link) in [
        ("重ねる (同じキーか近親調)", Link::Overlap),
        ("余韻が残る (緩い制限)", Link::Tail),
        ("完全に切る (自由)", Link::Clean),
    ] {
        let (mut hit, mut total, mut keys) = (0, 0, BTreeSet::new());
        for _ in 0..200 {
            let (ga, sa) = next();
            let (gb, sb) = next();
            let a = generate(ga, sa, &Options::default());
            let after = After {
                link,
                ..After::of(&a)
            };
            let b = generate(
                gb,
                sb,
                &Options {
                    after: Some(after.clone()),
                    ..Options::default()
                },
            );
            let m = bar_masks(&b);
            let r = rubs(after.tail, m[0]) + rubs(after.tail, m[1]);
            hit += (r > 0) as usize;
            total += r;
            keys.insert((b.key[0].root.midi - a.key.last().unwrap().root.midi).rem_euclid(12));
        }
        println!(
            "{label}: 衝突のある組 {hit}/200、半音の組 {:.2}/組、主音の差 {} 種",
            total as f64 / 200.0,
            keys.len()
        );
    }
}

/// 重ねる繋ぎ (ロングミックス) で B の和声が A と重なる小節の半音の組 (`cargo test --release -- --ignored setup_mix_clash_report --nocapture`)。
/// 16 小節のロングミックス (B の setup + intro が 16 小節以上のときだけ) は B のイントロの最初の 8 小節が A の最後の 8 小節と重なる。
/// 8 小節の繋ぎ (フィルタスイープ・8 小節のロングミックス) は B の setup (和音の楽器無し、イントロの進行をなぞるベースだけ) が重なる。
/// setup のベースは DJ の低域の入れ替え (8 小節の繋ぎの中間点 = setup の 5 小節目) まで聞こえないので、前半と後半に分けて数える。
/// 重ねる区分 (fit_intro あり) と、キーを合わせない区分 (Clean) を 200 組ずつ比べる
#[test]
#[ignore]
fn setup_mix_clash_report() {
    for (label, link) in [
        ("重ねる (fit_intro)", Link::Overlap),
        ("合わせない", Link::Clean),
    ] {
        let mut z = 4242u64;
        let mut next = || {
            z = z
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (GENRES[(z >> 33) as usize % GENRES.len()], z >> 40)
        };
        let (mut long, mut bars, mut rub, mut hit_bars) = (0, 0, 0, 0);
        // setup のベースの小節: [前半, 後半] の (小節数, 半音の組, 半音の組がある小節)
        let mut sb_ = [(0, 0, 0); 2];
        for _ in 0..200 {
            let (ga, sa) = next();
            let (gb, sb) = next();
            let a = generate(ga, sa, &Options::default());
            let after = After {
                link,
                ..After::of(&a)
            };
            let b = generate(
                gb,
                sb,
                &Options {
                    after: Some(after.clone()),
                    ..Options::default()
                },
            );
            let mb = bar_masks(&b);
            // setup の 8 小節 × A の最後の 8 小節 (8 小節の繋ぎ)
            for j in (0..8).filter(|&j| mb[j] != 0) {
                let r = rubs(after.bars[8 + j], mb[j]);
                let h = &mut sb_[j / 4];
                *h = (h.0 + 1, h.1 + r, h.2 + (r > 0) as u32);
            }
            let intro = b.sections.get(1).filter(|x| x.kind == SectionKind::Intro);
            if intro.is_some_and(|x| x.bars >= 8) {
                long += 1;
                for j in 0..8 {
                    let r = rubs(after.bars[8 + j], mb[8 + j]);
                    bars += 1;
                    rub += r;
                    hit_bars += (r > 0) as usize;
                }
            }
        }
        println!(
            "{label}: 8 小節の繋ぎで setup のベースが鳴る小節 前半 {} / 後半 {}、半音の組 前半 {:.2} / 後半 {:.2} 組/小節 \
             (ある小節 {:.0}% / {:.0}%)。16 小節のミックスが取れる組 {long}/200、\
             重なる 8 小節の半音の組 {:.2}/小節、半音の組がある小節 {:.0}%",
            sb_[0].0,
            sb_[1].0,
            sb_[0].1 as f64 / sb_[0].0.max(1) as f64,
            sb_[1].1 as f64 / sb_[1].0.max(1) as f64,
            100.0 * sb_[0].2 as f64 / sb_[0].0.max(1) as f64,
            100.0 * sb_[1].2 as f64 / sb_[1].0.max(1) as f64,
            rub as f64 / bars.max(1) as f64,
            100.0 * hit_bars as f64 / bars.max(1) as f64
        );
    }
}

/// ドロップのセクションごとに、キックがハーフタイムの小節の最長の連続 (0 はハーフタイム無し)
fn half_time_runs(s: &Score) -> Vec<u32> {
    let half = half_time_bars(s);
    s.sections
        .iter()
        .filter(|x| x.kind == SectionKind::Drop)
        .map(|x| {
            let (mut run, mut best) = (0, 0);
            for bar in x.at..x.at + x.bars {
                run = if half.contains(&bar) { run + 1 } else { 0 };
                best = best.max(run);
            }
            best
        })
        .collect()
}
