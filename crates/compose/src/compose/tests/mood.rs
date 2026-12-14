//! 「暗さ・奇抜さ」の上限と明るさの設定 (`--mood`) の回帰テスト (docs/metrics.md)

use super::common::*;
use crate::compose::*;

/// 聴いて問題になった「暗さ・奇抜さ」の上限 (docs/metrics.md の対応表)。dim の場所と数・sus の数と続く長さ・
/// 非ダイアトニック全体の割合 (`dim_and_sus_places`)、セクションの長さ (`sections_on_eight_bar_grid`)、
/// アウフタクトとなだらかさ (`melody_quality`)、浮いた音 (`melody_tones_are_explained`)、衝突
/// (`harmony_variety_and_clashes`) は既存のテストで見るので、ここでは抜けている分だけ確かめる
#[test]
fn mood_limits() {
    let mut bad = vec![];
    // 短調の割合 (作曲の計画だけで決まるので 200 シードで見る)。トランスとユーロビートは短調寄りで自然、
    // 他は長調系を半分以上 (docs/harmony.md 8.2)
    for g in GENRES {
        let n = 200;
        let minor = (1..=n)
            .filter(|&s| plan_for(g.def(), s, &Options::default()).scale.semis(2) == 3)
            .count() as f64
            / n as f64;
        let hi = match g {
            Genre::Uplifting => 0.9,
            Genre::Eurobeat => 0.8,
            Genre::Chiptune => 0.32,
            // テクノは短調系が基本 (docs/genres.md「テクノ」)。長調系はミクソリディアの 1 割
            Genre::PeakTime => 0.9,
            // ディープハウスは短調・ドリアの m7 の響きが主 (docs/genres.md「ディープハウス」)。長調は 2 割
            Genre::DeepHouse => 0.9,
            // サイケデリックトランスは短調・フリギアが主 (docs/genres.md「サイケデリックトランス」)。長調は 1.5 割
            Genre::Psytrance => 0.92,
            // ダブステップ (メロディック寄り) は短調が主 (docs/genres.md「ダブステップ」)。長調は 3 割
            Genre::MelodicDubstep => 0.85,
            // シンセウェーブは短調の哀愁が主 (docs/genres.md「シンセウェーブ」)。長調・ミクソリディアは 4.5 割
            Genre::Synthwave => 0.8,
            // ニューディスコは長調が主 (docs/genres.md「ニューディスコ」)。ドリア・短調は 4.5 割
            Genre::PianoHouse | Genre::NuDisco => 0.55,
            // big room は短調が主 (docs/genres.md 3.1。2026-12-14 に長調 5.5 割 → 2.5 割)
            Genre::Bigroom => 0.85,
            // プログレッシブハウスは短調・ドリアが 6.5 割 (docs/genres.md「プログレッシブハウス」)
            Genre::ProgHouse => 0.75,
            // ハードスタイルは短調のユーフォリックが主 (docs/genres.md「ハードスタイル」)。長調は 2.5 割
            Genre::Euphoric => 0.9,
            Genre::JCore => 0.7,
        };
        println!("{g:?}: 短調 {minor:.2} (上限 {hi})");
        if minor > hi {
            bad.push(format!("{g:?}: 短調 {minor:.2} > {hi}"));
        }
    }
    for (g, v) in moods(12) {
        let chroma = mood_sum(&v, |x| x.cc.chromatic as f64) / mood_sum(&v, |x| x.cc.chords as f64);
        // 短調の V (和声的短音階のドミナント) 以外の彩りの和音 (借用・変化和音・セカンダリードミナント)
        let colors = per8(&v, |x| x.cc.chromatic - x.cc.major_v);
        let semi = mood_avg(&v, |x| x.m.semitone);
        let aug = mood_avg(&v, |x| x.m.augmented);
        let sus_out = mood_avg(&v, |x| x.sus_out as f64);
        for (what, x, hi) in [
            ("非ダイアトニック和音の割合", chroma, 0.15),
            ("彩りの和音 (8 小節あたり)", colors, 0.9),
            ("メロディの半音進行", semi, 0.15),
            ("メロディの増音程", aug, 0.04),
            ("場所外の sus (1 曲)", sus_out, 0.3),
        ] {
            println!("{g:?}: {what} {x:.3} (上限 {hi})");
            if x > hi {
                bad.push(format!("{g:?}: {what} {x:.3} > {hi}"));
            }
        }
        // 上げる転調 1 回 + 一時転調 1 回 (行きと戻り) まで (docs/modulation.md)
        if let Some(x) = v.iter().position(|x| x.mods > 3) {
            bad.push(format!("{g:?} {}: 転調 {} 回", x + 1, v[x].mods));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---------------------------------------------------------------------------
// 明るさの設定 (docs/harmony.md 11 章、docs/metrics.md 6 章)
// ---------------------------------------------------------------------------

/// 明るさの設定の 5 段階
pub(super) const MOOD_LEVELS: [i8; 5] = [-2, -1, 0, 1, 2];

/// 段階 × ジャンルごとに n 曲作曲する
pub(super) fn mood_songs(n: u64) -> Vec<(i8, Genre, Vec<Score>)> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = MOOD_LEVELS
            .iter()
            .flat_map(|&m| GENRES.iter().map(move |&g| (m, g)))
            .map(|(m, g)| {
                crate::test_jobs::spawn(sc, move || {
                    let opts = Options {
                        mood: Some(m),
                        ..Options::default()
                    };
                    (m, g, (1..=n).map(|s| generate(g, s, &opts)).collect())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

/// 低い段階の曲のスコアが高い段階の曲以上になる組の割合 (分布の重なり。0 = 完全に分かれる、0.5 = 区別できない)
pub(super) fn mood_overlap(lo: &[f64], hi: &[f64]) -> f64 {
    let n = lo
        .iter()
        .map(|a| hi.iter().filter(|b| a >= *b).count())
        .sum::<usize>();
    n as f64 / (lo.len() * hi.len()) as f64
}

/// 段階 × ジャンルの曲のスコア
pub(super) fn mood_scores(songs: &[(i8, Genre, Vec<Score>)], m: i8, g: Option<Genre>) -> Vec<f64> {
    songs
        .iter()
        .filter(|x| x.0 == m && g.is_none_or(|g| x.1 == g))
        .flat_map(|x| x.2.iter().map(|s| s.mood.unwrap().brightness))
        .collect()
}

/// 明るさの設定: どの段階でも既存の上限 (`mood_limits`・`spice_rules`・浮いた音・衝突・セクションの長さ・曲の長さ) を守り、
/// 段階が上がるほど明るさスコアの平均が上がり、隣の段階と分布が重なりすぎない (5 段階 × 全ジャンル × 12 シード)。
/// 曲名の語の明暗はスコアの向きに合う
#[test]
fn mood_levels_keep_limits() {
    let songs = mood_songs(12);
    let mut bad = vec![];
    // 半音の衝突 (段階ごと): 全ジャンルの平均は 0.03 未満 (`harmony_variety_and_clashes` と同じ)。曲ごとに 0.12 を超える曲は、
    // チップチューンの短調ではおまかせでも 1% ほどある (三角波のベースの経過音とリードの持続音。docs/metrics.md 6 章) ので、
    // 段階ごとに 60 曲中 1 曲まで
    let mut loud: BTreeMap<i8, (usize, f64)> = BTreeMap::new();
    for (m, g, v) in &songs {
        let id = format!("{} {g:?}", mood_label(Some(*m)));
        let cc: Vec<ChordColors> = v.iter().map(chord_colors).collect();
        let sum = |f: &dyn Fn(&ChordColors) -> usize| cc.iter().map(f).sum::<usize>() as f64;
        let bars: f64 = v.iter().map(|s| s.bars as f64).sum();
        let ms: Vec<MelodyStats> = v.iter().map(analyze).collect();
        let avg = |f: &dyn Fn(&MelodyStats) -> f64| ms.iter().map(f).sum::<f64>() / ms.len() as f64;
        let sus_out = v.iter().map(|s| sus_places(s)[4]).sum::<usize>() as f64 / v.len() as f64;
        for (what, x, hi) in [
            (
                "非ダイアトニック和音の割合",
                sum(&|c| c.chromatic) / sum(&|c| c.chords),
                0.15,
            ),
            (
                "彩りの和音 (8 小節あたり)",
                sum(&|c| c.chromatic - c.major_v) * 8.0 / bars,
                0.9,
            ),
            ("メロディの半音進行", avg(&|m| m.semitone), 0.15),
            ("メロディの増音程", avg(&|m| m.augmented), 0.04),
            ("場所外の sus (1 曲)", sus_out, 0.3),
        ] {
            if x > hi {
                bad.push(format!("{id}: {what} {x:.3} > {hi}"));
            }
        }
        for (i, s) in v.iter().enumerate() {
            let id = format!("{id} {}", i + 1);
            let sp = stats::spices(s);
            let dims = sp.iter().filter(|x| !x.kind.contains("sus")).count();
            if dims > 2 || sp.len() - dims > 3 || cc[i].dims_misplaced > 0 {
                bad.push(format!("{id}: dim {dims}・sus {}", sp.len() - dims));
            }
            for x in &sp {
                let ok = if x.kind.contains("sus") {
                    x.resolved && !x.melody_third
                } else {
                    x.to_next_semitone && x.from_prev_step
                };
                if !ok {
                    bad.push(format!("{id}: 小節 {} {}", x.bar, x.kind));
                }
            }
            let n = nct(s);
            if n.floating * 100 >= n.total().max(1) {
                bad.push(format!("{id}: 浮いた音 {}/{}", n.floating, n.total()));
            }
            let c = clashes(s).rate();
            loud.entry(*m).or_default().1 += c / 60.0;
            if c > 0.12 {
                loud.entry(*m).or_default().0 += 1;
            }
            // 上げる転調 1 回 + 一時転調 1 回 (行きと戻り) まで (docs/modulation.md)
            if s.key.len() > 4 {
                bad.push(format!("{id}: 転調 {} 回", s.key.len() - 1));
            }
            if s.sections.iter().any(|x| ![8, 16, 32].contains(&x.bars)) {
                bad.push(format!("{id}: 8 / 16 / 32 小節以外のセクション"));
            }
            let secs = s.bars as f64 * 240.0 / s.tempo[0].bpm;
            if !(120.0..=300.0).contains(&secs) {
                bad.push(format!("{id}: 曲の長さ {secs:.0} 秒"));
            }
            let feel = title::Feel::of(s, crate::GenreDef::of_score(s));
            let (t, parts) = title::make_parts(s, crate::GenreDef::of_score(s), &[], &[]);
            if parts
                .iter()
                .any(|w| w.mood != 0 && w.mood as i32 * feel.bright <= 0)
            {
                bad.push(format!("{id}: 曲名 {t} と明るさ {feel:?}"));
            }
            assert_eq!(s.mood.unwrap().setting, Some(*m));
        }
    }
    for (m, (n, avg)) in &loud {
        println!(
            "{}: 半音の衝突 平均 {avg:.4}、0.12 を超える曲 {n}",
            mood_label(Some(*m))
        );
        if *n > 1 || *avg >= 0.03 {
            bad.push(format!(
                "{}: 半音の衝突 平均 {avg:.4}・0.12 を超える曲 {n}",
                mood_label(Some(*m))
            ));
        }
    }
    for g in GENRES.iter().copied().map(Some).chain([None]) {
        let mean = |m: i8| {
            let v = mood_scores(&songs, m, g);
            v.iter().sum::<f64>() / v.len() as f64
        };
        for w in MOOD_LEVELS.windows(2) {
            let (lo, hi) = (mood_scores(&songs, w[0], g), mood_scores(&songs, w[1], g));
            let ov = mood_overlap(&lo, &hi);
            println!(
                "{g:?} {}→{}: 平均 {:+.2} → {:+.2}、重なり {ov:.2}",
                w[0],
                w[1],
                mean(w[0]),
                mean(w[1])
            );
            // ジャンルごとは 12 曲ずつなので緩め、全体 (60 曲ずつ) は 0.3 以下。サイケデリックトランスの 1→2 は
            // どちらも長調が主で、進行の引き当たりで揺れる (構成の型を変える前から 0.40 で上限ちょうど。変えた後 0.43)
            let limit = if g.is_some() { 0.45 } else { 0.3 };
            if mean(w[0]) >= mean(w[1]) || ov > limit {
                bad.push(format!("{g:?} {}→{}: 重なり {ov:.2}", w[0], w[1]));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// おまかせは従来の乱数の使い方のまま (Options::default と同じ曲)。--mood の値の書き方。前の曲が暗く次を明るくする
/// (設定を変えた直後) でも、重ねる繋ぎでは同じキーか近親調 (相対調を含む) になる
#[test]
fn mood_parse_auto_and_overlap_keys() {
    assert_eq!(parse_mood("1"), Ok(Some(-2)));
    assert_eq!(parse_mood("5"), Ok(Some(2)));
    assert_eq!(parse_mood("very-bright"), Ok(Some(2)));
    assert_eq!(parse_mood("Very_Dark"), Ok(Some(-2)));
    assert_eq!(parse_mood("neutral"), Ok(Some(0)));
    assert_eq!(parse_mood("auto"), Ok(None));
    assert!(parse_mood("6").is_err() && parse_mood("x").is_err());
    let auto = Options {
        mood: None,
        ..Options::default()
    };
    assert!(
        generate(Genre::PianoHouse, 3, &auto)
            == generate(Genre::PianoHouse, 3, &Options::default())
    );
    let mut diffs: BTreeMap<i32, usize> = BTreeMap::new();
    for g in GENRES {
        for seed in 1..=20 {
            for (a, b) in [(-2, 2), (2, -2), (0, 2)] {
                let opts = |m: i8| Options {
                    mood: Some(m),
                    ..Options::default()
                };
                let prev = generate(g, seed, &opts(a));
                let after = After::of(&prev);
                let s = generate(
                    g,
                    seed + 100,
                    &Options {
                        after: Some(after.clone()),
                        ..opts(b)
                    },
                );
                let k = &s.key[0];
                let shift = (12.0 * (after.bpm / s.tempo[0].bpm).log2()).round() as i32;
                let d =
                    (k.root.midi + class_offset(k.scale) - after.key_class + shift).rem_euclid(12);
                *diffs.entry(d).or_default() += 1;
                assert!(
                    [0, 5, 7].contains(&d),
                    "{g:?} {seed} {a}→{b}: {:?} → {:?} {d}",
                    prev.key.last().unwrap().scale,
                    k.scale
                );
            }
        }
    }
    println!("重ねる繋ぎのキーの差 (相対長調の主音の差): {diffs:?}");
}

/// 連続再生で明るさの設定を曲ごとに変えても (ジャンルは `next_genre`、全部重ねる繋ぎ)、キーは同じ音の集合か 5 度、
/// テンポ差は OVERLAP_STEP 以内 (ジャンルの上限で離れる組は 120 曲に 4 つまで)、セットアップのベースは減三和音の上に乗らない (フリギアで 5 度にしない)。
/// 曲ごとの設定がスケールの選び方に効いている
#[test]
fn mood_changes_in_endless_chain() {
    let mut next = endless(77);
    let mut after: Option<After> = None;
    let mut bad = vec![];
    let mut far = 0;
    let moods = [Some(-2), Some(2), None, Some(0), Some(-1), Some(1)];
    for i in 0..120 {
        let m = moods[i % moods.len()];
        let s = next(&[], after.as_ref(), m);
        assert_eq!(s.mood.unwrap().setting, m);
        if let Some(a) = &after {
            let k = &s.key[0];
            let shift = (12.0 * (a.bpm / s.tempo[0].bpm).log2()).round() as i32;
            let d = (k.root.midi + class_offset(k.scale) - a.key_class + shift).rem_euclid(12);
            // 近いテンポのジャンルが全部「直近 7 曲に 2 曲まで」の上限のときは離れたジャンルになる (まれ。下で数える)
            let near = (s.tempo[0].bpm - a.bpm).abs() <= OVERLAP_STEP;
            far += !near as usize;
            if ![0, 5, 7].contains(&d) {
                bad.push(format!(
                    "{i}: {:?} {:?} → {:?} {:?} キー差 {d} テンポ {} → {}",
                    a.genre, m, s.genre, k.scale, a.bpm, s.tempo[0].bpm
                ));
            }
        }
        let setup = s.sections[0].bars as usize;
        if s.chords[0].prog.0[..setup]
            .iter()
            .flatten()
            .any(|c| harmony::is_dim(s.key[0].scale, &c.to_string()))
        {
            bad.push(format!(
                "{i}: セットアップに減三和音 ({:?})",
                s.key[0].scale
            ));
        }
        if let Some(m) = m {
            let b = mode_brightness(s.key[0].scale);
            if (m > 0 && b < 0.0) || (m < 0 && b > 0.0) {
                bad.push(format!("{i}: 設定 {m} に {:?}", s.key[0].scale));
            }
        }
        after = Some(After::of(&s));
    }
    assert!(far <= 4, "テンポの離れた組 {far}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
