use super::*;
use std::collections::BTreeSet;

const SEEDS: [u64; 5] = [1, 2, 3, 42, 20261210];

/// 生成 → YAML → 再読込が一致し、構成が要件を満たす
#[test]
fn generate_roundtrip_and_structure() {
    for g in GENRES {
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let y = s.to_yaml().unwrap();
            let back = Score::from_yaml(&y).unwrap_or_else(|e| panic!("{g:?} {seed}: {e}"));
            assert_eq!(back, s, "{g:?} {seed}: YAML 往復で変わった");
            // 決定的
            assert_eq!(generate(g, seed, &Options::default()), s);
            let bpm = s.tempo[0].bpm;
            assert!((120.0..=160.0).contains(&bpm), "{g:?} {seed}: bpm {bpm}");
            let secs = s.bars as f64 * 240.0 / bpm;
            assert!((120.0..=180.0).contains(&secs), "{g:?} {seed}: {secs} 秒");
            // DJ 用の intro / outro (4〜8 小節) が先頭と末尾にあり、セクションが隙間なく並ぶ
            let first = &s.sections[0];
            let last = s.sections.last().unwrap();
            assert_eq!((first.kind, first.at), (SectionKind::Intro, 1));
            assert!((4..=8).contains(&first.bars));
            assert_eq!(last.kind, SectionKind::Outro);
            assert!((4..=8).contains(&last.bars));
            assert_eq!(last.at + last.bars - 1, s.bars);
            for w in s.sections.windows(2) {
                assert_eq!(w[0].at + w[0].bars, w[1].at);
            }
            // intro の頭からキックが鳴る (ビートが明確)
            let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
            assert_eq!(kick.clips[0].at, Pos::START);
            // clip の使い回し: 配置数に比べて clip が少なく、巨大な clip が無い
            let placements: usize = s.tracks.iter().map(|t| t.clips.len()).sum();
            assert!(s.clips.len() < placements, "{g:?} {seed}");
            for (name, c) in &s.clips {
                if c.notes.is_some() {
                    assert!(
                        c.len() <= 32.0 + 2.0,
                        "{g:?} {seed}: clip {name} が長すぎる"
                    );
                }
            }
            assert!(
                s.tracks
                    .iter()
                    .flat_map(|t| &t.clips)
                    .any(|p| p.follow == Follow::Chord)
            );
            assert!(
                s.tracks
                    .iter()
                    .flat_map(|t| &t.clips)
                    .any(|p| p.follow == Follow::Root)
            );
        }
    }
}

/// メロディの品質指標 (docs/genres.md 7.4 の検証項目)
#[test]
fn melody_quality() {
    for g in GENRES {
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let m = analyze(&s);
            let id = format!("{g:?} seed {seed}: {m}");
            assert!(m.notes > 60, "{id}");
            assert!(m.strong_chord_tone >= 0.85, "{id}");
            // 1 セクション内は 2 オクターブ (ユーロビートのリフ) まで
            assert!(m.section_range <= 24, "{id}");
            assert!(m.highest <= 96 && m.lowest >= 52, "{id}");
            assert!(m.max_same_run <= 4, "{id}");
            assert!(m.same_pitch_ratio <= 0.25, "{id}");
            assert!(m.leap_recovery >= 0.7, "{id}");
            assert!(m.top_rhythm_share <= 0.5, "{id}");
            assert!(m.distinct_rhythms >= 5, "{id}");
            // ドロップ (サビ) が最も厚い
            let max_drop = m
                .density
                .iter()
                .filter(|d| d.0 == SectionKind::Drop)
                .map(|d| d.2)
                .fold(0.0, f64::max);
            for d in &m.density {
                assert!(d.2 <= max_drop, "{id}");
            }
            let brk = m.density.iter().filter(|d| d.0 == SectionKind::Break);
            for d in brk {
                assert!(d.2 < max_drop * 0.6, "{id}");
            }
        }
    }
}

/// シードが違えばメロディが十分に違う (リズム位置と音程の 3-gram の Jaccard 係数)
#[test]
fn seeds_differ() {
    for g in GENRES {
        let sigs: Vec<BTreeSet<[(i32, i32); 3]>> = SEEDS
            .iter()
            .map(|&seed| {
                let sig = stats::signature(&generate(g, seed, &Options::default()));
                sig.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
            })
            .collect();
        for i in 0..sigs.len() {
            for j in i + 1..sigs.len() {
                let inter = sigs[i].intersection(&sigs[j]).count() as f64;
                let union = sigs[i].union(&sigs[j]).count() as f64;
                assert!(
                    inter / union < 0.3,
                    "{g:?}: seed {} と {} が似すぎ ({:.2})",
                    SEEDS[i],
                    SEEDS[j],
                    inter / union
                );
            }
        }
    }
}

#[test]
fn bpm_option_and_genre_parse() {
    let s = generate(
        Genre::Trance,
        7,
        &Options {
            bpm: Some(150.0),
            title: Some("t".into()),
        },
    );
    assert_eq!(s.tempo[0].bpm, 150.0);
    assert_eq!(s.title, "t");
    assert_eq!("euro-beat".parse::<Genre>(), Ok(Genre::Eurobeat));
    assert!("polka".parse::<Genre>().is_err());
}

/// 全ジャンル × 複数シードをレンダリングして音量・長さ・速度を確かめる (重いので release で:
/// `cargo test --release -- --ignored render_all --nocapture`)
#[test]
#[ignore]
fn render_all() {
    println!(
        "| genre | seed | BPM | 長さ | 小節 | peak dBFS | リミッタ前 peak | RMS dBFS | NaN | 描画秒 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|");
    let mut rms_all = vec![];
    for g in GENRES {
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let s = Score::from_yaml(&s.to_yaml().unwrap()).unwrap();
            let t0 = std::time::Instant::now();
            let r = crate::render(&s).unwrap();
            let el = t0.elapsed().as_secs_f64();
            let secs = r.pcm.len() as f64 / 2.0 / 48000.0;
            let peak = r.pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
            let rms = (r.pcm.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / r.pcm.len() as f64)
                .sqrt();
            let nan = r.pcm.iter().filter(|x| !x.is_finite()).count();
            // マスターを -6 dB にして描画し直したピーク + 6 dB ≒ リミッタ前のピーク
            let mut quiet = s.clone();
            quiet.master.volume *= 0.5;
            let rq = crate::render(&quiet).unwrap();
            let pre = 20.0 * rq.pcm.iter().fold(0f32, |m, x| m.max(x.abs())).log10() + 6.02;
            let rms_db = 20.0 * rms.log10();
            println!(
                "| {g:?} | {seed} | {} | {}:{:02} | {} | {:.1} | {pre:.1} | {:.1} | {nan} | {el:.2} |",
                s.tempo[0].bpm,
                secs as u32 / 60,
                secs as u32 % 60,
                s.bars,
                20.0 * peak.log10(),
                rms_db
            );
            assert_eq!(nan, 0);
            assert!((120.0..=180.0).contains(&secs));
            assert!(
                (-18.0..=-12.0).contains(&rms_db),
                "{g:?} {seed}: RMS {rms_db:.1}"
            );
            assert!(peak <= 0.9);
            assert!(el < 10.0);
            rms_all.push(rms_db);
        }
    }
}

/// メロディ指標のジャンル別平均を表にする (改善前後の比較用:
/// `cargo test --release -- --ignored melody_report --nocapture`)
#[test]
#[ignore]
fn melody_report() {
    println!(
        "| genre | 同音 | 2 度 | 3 度 | 4〜5 度 | 6 度以上 | 音階の連続 最長 | 連続の割合 | 音価の種類 | 最高音の位置 | 強拍 CT | リズムの種類 | 最頻リズム |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..105).collect();
    for g in GENRES {
        let ms: Vec<MelodyStats> = seeds
            .iter()
            .map(|&seed| analyze(&generate(g, seed, &Options::default())))
            .collect();
        let n = ms.len() as f64;
        let avg = |f: &dyn Fn(&MelodyStats) -> f64| ms.iter().map(f).sum::<f64>() / n;
        println!(
            "| {g:?} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.1} (最大 {}) | {:.2} | {:.1} | {:.2} | {:.2} | {:.1} | {:.2} |",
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
            avg(&|m| m.distinct_rhythms as f64),
            avg(&|m| m.top_rhythm_share),
        );
    }
}
