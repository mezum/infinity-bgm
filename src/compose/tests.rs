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
            let (lo, hi) = bpm_range(g);
            assert!((lo..=hi).contains(&bpm), "{g:?} {seed}: bpm {bpm}");
            let secs = s.bars as f64 * 240.0 / bpm;
            assert!((120.0..=300.0).contains(&secs), "{g:?} {seed}: {secs} 秒");
            // DJ 用の setup (8 小節) / outro が先頭と末尾にあり、セクションが隙間なく並ぶ
            let first = &s.sections[0];
            let last = s.sections.last().unwrap();
            assert_eq!(
                (first.kind, first.at, first.bars, first.name.as_str()),
                (SectionKind::Setup, 1, 8, "setup")
            );
            assert_eq!(last.kind, SectionKind::Outro);
            assert!((4..=16).contains(&last.bars));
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

/// 音作り: チェーンとオートメーションの参照が描画側で解決でき、役割どおりのチェーンが書かれている
#[test]
fn sound_chains() {
    use crate::fx::FxSpec;
    let mut leads = BTreeSet::new();
    for g in GENRES {
        for seed in SEEDS.iter().copied().chain(100..110) {
            let s = generate(g, seed, &Options::default());
            // オートメーション先 (fx.reverb.mix など) とサイドチェインの参照を描画側で検証する
            crate::render::Renderer::new(&s).unwrap_or_else(|e| panic!("{g:?} {seed}: {e}"));
            let reverbs = s
                .tracks
                .iter()
                .flat_map(|t| &t.fx)
                .filter(|f| matches!(f, FxSpec::Reverb(_)))
                .count();
            let haas = s
                .tracks
                .iter()
                .flat_map(|t| &t.fx)
                .any(|f| matches!(f, FxSpec::Haas(_)));
            assert!(!haas, "{g:?} {seed}: haas は使わない (モノラル互換)");
            let y = s.to_yaml().unwrap();
            if g == Genre::Chiptune {
                assert_eq!(reverbs, 0, "{g:?} {seed}: チップチューンにリバーブ");
            } else {
                assert!(
                    // ダンス系はビルドのメロディ (vox) のリバーブで 1 本増えた
                    (3..=7).contains(&reverbs),
                    "{g:?} {seed}: リバーブ {reverbs} 本"
                );
            }
            for t in &s.tracks {
                let has = |name: &str| t.fx.iter().any(|f| f.name() == name);
                let sidechained = t.fx.iter().any(|f| {
                    matches!(f, FxSpec::Comp(c) if c.source.starts_with("kick"))
                        || matches!(f, FxSpec::Duck(d) if d.source.starts_with("kick"))
                });
                match t.name.as_str() {
                    // 低域 (キック・ベース) は中央・ドライ。他のパートは eq か filter で低域を切る
                    "kick" | "kick_sc" | "bass" | "sub" | "tri" => {
                        assert!(!has("reverb") && t.pan == 0.0, "{g:?} {seed}: {}", t.name)
                    }
                    _ if g != Genre::Chiptune => {
                        assert!(
                            has("eq") || has("filter"),
                            "{g:?} {seed}: {} に eq が無い",
                            t.name
                        )
                    }
                    _ => {}
                }
                if g != Genre::Chiptune
                    && matches!(
                        t.name.as_str(),
                        "bass" | "sub" | "pad" | "pad2" | "chords" | "lead"
                    )
                {
                    assert!(
                        sidechained,
                        "{g:?} {seed}: {} にサイドチェインが無い",
                        t.name
                    );
                }
                if t.name == "lead"
                    && let crate::score::Instrument::Synth(p) = &t.inst
                {
                    leads.insert((g as u8, format!("{:?}{:?}", p.preset, p.osc2_level)));
                }
            }
            // ADSR は譜面に明示される
            assert!(
                y.contains("attack:") && y.contains("release:"),
                "{g:?} {seed}"
            );
        }
    }
    // 曲ごとの個性: チップチューン以外はシードによってリードの音色が変わる
    for g in [Genre::House, Genre::Trance, Genre::Edm, Genre::Eurobeat] {
        let n = leads.iter().filter(|x| x.0 == g as u8).count();
        assert!(n >= 2, "{g:?}: リードの音色が 1 種類しかない");
    }
}

/// メロディの品質指標 (docs/genres.md 7.4 と docs/melody.md 5 章の目安)
#[test]
fn melody_quality() {
    let mut bad = vec![];
    for g in GENRES {
        // 音程の分布はフック (1 つのモチーフの反復) の型で曲ごとに大きく振れるので、
        // 1 曲ごとには外れ値だけを弾き、目安の範囲はジャンル内の平均で確かめる
        let mut sum = [0.0; 5];
        // アウフタクト: [セクション頭の割合, それ以外の 4 小節頭の割合, モチーフ単位の割合, 1 曲の回数,
        // サビ相当の頭の割合]
        let mut pickup = [0.0; 5];
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let m = analyze(&s);
            let id = format!("{g:?} seed {seed}: {m}");
            let iv = m.intervals;
            for (a, x) in pickup.iter_mut().zip([
                m.entry_pickup_ratio,
                m.inner_pickup_ratio,
                m.pickup_motif_ratio,
                m.pickup_count as f64,
                m.main_entry_pickup_ratio,
            ]) {
                *a += x / SEEDS.len() as f64;
            }
            // アウフタクトが導く先は必ず小節の 1 拍目
            if m.pickup_off_downbeat > 0 {
                bad.push(format!("{g:?} {seed}: 1 拍目以外へのアウフタクト"));
            }
            // アウフタクトが前の音と重ならない (同じトラックで前の音を切ってから入る)
            for &name in MELODY_TRACKS {
                let ev = stats::expand(&s, name);
                for w in ev.windows(2) {
                    if w[0].beat + w[0].dur > w[1].beat + 1e-9 {
                        bad.push(format!(
                            "{g:?} {seed}: {name} の音が重なる ({} 拍)",
                            w[1].beat
                        ));
                    }
                }
            }
            for (a, x) in sum.iter_mut().zip(iv) {
                *a += x / SEEDS.len() as f64;
            }
            let checks = [
                ("音数", m.notes > 60),
                // 強拍の倚音 (2 度上から解決する非和声音) を意図して入れるので 1 割強は許す
                ("強拍のコードトーン率", m.strong_chord_tone >= 0.8),
                // 1 セクション内は 2 オクターブ (ユーロビートのリフ) まで
                ("セクション内の音域", m.section_range <= 24),
                ("音域", m.highest <= 96 && m.lowest >= 52),
                ("同音連続", m.max_same_run <= 4),
                ("同音の割合", iv[0] <= 0.35),
                // 順次がほぼ無い乱高下と、ほぼ順次だけの曲を弾く。音数の少ないフック (3 3 5 4 3 / 4 3 2 など) は
                // 2 度が 6 割を超えても自然なので、なだらかさは下のジャンル平均で見る (旧実装は平均 0.62〜0.68)
                ("2 度の割合", (0.1..=0.7).contains(&iv[1])),
                ("6 度以上の割合", iv[4] <= 0.25),
                (
                    "音階の連続",
                    m.max_scale_run <= 8 && m.scale_run_ratio <= 0.15,
                ),
                // 跳躍が 2〜3 回しか無い曲もあるので、1 曲ごとには緩めにする
                ("跳躍後の反行率", m.leap_recovery >= 0.5),
                ("音価の種類", m.dur_kinds >= 5),
                ("最頻リズムの割合", m.top_rhythm_share <= 0.5),
                ("リズムの種類", m.distinct_rhythms >= 5),
            ];
            for (what, ok) in checks {
                if !ok {
                    bad.push(format!("{what}: {id}"));
                }
            }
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
        // ジャンル平均の目安 (docs/melody.md 5 章)。歌曲コーパスは同音 20% / 2 度 49% / 3 度 16% /
        // 4〜5 度 11% / 6 度以上 4%。器楽は声楽より同音が少なくオクターブが多い (docs/melody.md 1 章) ので、
        // 同音は下限を下げ、跳躍側に寄せた範囲にしている
        let avg = [
            ("同音", sum[0], 0.06, 0.3),
            // アウフタクト (多くは順次) を減らし、説明できない非和声音 (2 度で動く浮いた音) をコードトーンへ
            // 直した (tidy) ので、2 度の下限と跳躍の上限を広げた (0.3 → 0.25、0.3 → 0.33)。EDM が 0.25〜0.29 になる
            ("2 度", sum[1], 0.25, 0.52),
            ("4 度以上", sum[3] + sum[4], 0.1, 0.33),
            ("6 度以上", sum[4], 0.0, 0.15),
            // アウフタクトは構造上の強い頭だけ: セクションの入りの半分前後、それ以外の 4 小節頭とモチーフ単位は
            // まれ、1 曲に数回〜十数回 (docs/melody.md 6.2。前回は 4 小節頭の 4〜8 割に付けていて使いすぎだった)
            // セクション頭全体には B メロ相当 (弱起を付けない) も入る
            ("セクション頭の弱起", pickup[0], 0.15, 0.8),
            ("サビ相当の頭の弱起", pickup[4], 0.3, 0.9),
            ("それ以外の 4 小節頭の弱起", pickup[1], 0.0, 0.2),
            ("モチーフ単位の弱起", pickup[2], 0.0, 0.2),
            ("1 曲の弱起の回数", pickup[3], 1.0, 15.0),
        ];
        for (what, x, lo, hi) in avg {
            if !(lo..=hi).contains(&x) {
                bad.push(format!(
                    "{g:?} 平均の{what}の割合 {x:.2} が {lo}〜{hi} の外"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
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
            after: None,
            avoid_words: vec![],
            avoid_titles: vec![],
            mood: None,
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
            assert!((120.0..=300.0).contains(&secs));
            assert!(
                (-17.0..=-14.0).contains(&rms_db),
                "{g:?} {seed}: RMS {rms_db:.1}"
            );
            assert!(peak <= 0.9);
            // 1 コアで曲の長さの 1/15 以下 (5 分の曲で 20 秒)
            assert!(el < secs / 15.0, "{g:?} {seed}: 描画 {el:.1} 秒");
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
        "| genre | 同音 | 2 度 | 3 度 | 4〜5 度 | 6 度以上 | 音階の連続 最長 | 連続の割合 | 音価の種類 | 最高音の位置 | 強拍 CT | リズムの種類 | 最頻リズム | 弱起 (回/曲) | 弱起 (4 小節頭) | 弱起 (モチーフ) | セクション頭の弱起 | サビ相当の頭の弱起 | それ以外の 4 小節頭の弱起 | 弱起の長さ [≤8分 ≤1拍 ≤1.5拍 ≤2拍 >2拍] |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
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
            "| {g:?} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.1} (最大 {}) | {:.2} | {:.1} | {:.2} | {:.2} | {:.1} | {:.2} | {:.1} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {lens:?} |",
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
            avg(&|m| m.pickup_count as f64),
            avg(&|m| m.pickup_ratio),
            avg(&|m| m.pickup_motif_ratio),
            avg(&|m| m.entry_pickup_ratio),
            avg(&|m| m.main_entry_pickup_ratio),
            avg(&|m| m.inner_pickup_ratio),
        );
    }
}

/// ミックスの計測値 (帯域ごとのエネルギー比、L/R 相関、モノラル化での低下)
struct Mix {
    rms_db: f64,
    /// <120 / 120–500 / 500–2k / 2k–8k / >8k Hz の割合 (dB、全体比)
    bands: [f64; 5],
    /// L/R の相関係数
    corr: f64,
    /// (L+R)/2 の RMS とステレオ RMS の差 (dB、0 に近いほどモノラル互換)
    mono_db: f64,
}

const BAND_EDGES: [f32; 4] = [120.0, 500.0, 2000.0, 8000.0];

/// 2 段の Butterworth ローパス (24 dB/oct、48 kHz のモノ信号)
fn lowpass(x: &[f32], fc: f32) -> Vec<f32> {
    let w = std::f32::consts::TAU * fc / 48_000.0;
    let (s, c) = w.sin_cos();
    let al = s / std::f32::consts::SQRT_2;
    let a0 = 1.0 + al;
    let (b0, b1, a1, a2) = (
        (1.0 - c) / 2.0 / a0,
        (1.0 - c) / a0,
        -2.0 * c / a0,
        (1.0 - al) / a0,
    );
    let mut y = x.to_vec();
    for _ in 0..2 {
        let (mut x1, mut x2, mut y1, mut y2) = (0f32, 0f32, 0f32, 0f32);
        for v in y.iter_mut() {
            let out = b0 * *v + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, *v, y1, out);
            *v = out;
        }
    }
    y
}

/// 2 段の Butterworth ローパス (24 dB/oct) を通したエネルギーの差で帯域ごとのエネルギーを近似する
fn measure(pcm: &[f32]) -> Mix {
    let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    let energy = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let total = energy(&mono).max(1e-12);
    let below: Vec<f64> = BAND_EDGES
        .iter()
        .map(|&f| energy(&lowpass(&mono, f)))
        .collect();
    let mut bands = [0.0; 5];
    let mut prev = 0.0;
    for (i, b) in below.iter().chain([total].iter()).enumerate() {
        bands[i] = 10.0 * ((b - prev).max(1e-12) / total).log10();
        prev = *b;
    }
    let (mut ll, mut rr, mut lr) = (0f64, 0f64, 0f64);
    for f in pcm.chunks(2) {
        let (l, r) = (f[0] as f64, f[1] as f64);
        (ll, rr, lr) = (ll + l * l, rr + r * r, lr + l * r);
    }
    let n = pcm.len() as f64;
    Mix {
        rms_db: 10.0 * (energy(pcm) / n).log10(),
        bands,
        corr: lr / (ll * rr).sqrt().max(1e-12),
        mono_db: 10.0 * (total / (n / 2.0) / (energy(pcm) / n)).log10(),
    }
}

/// ミックスの検証表: 全ジャンル × 5 シードの RMS・ピーク・リミッタ前ピーク・帯域バランス・ステレオ・描画時間。
/// `MIX_SOLO=1` で 1 シード目をトラックごとのソロでも測る (ステレオの確認用、数分掛かる)。
/// `MIX_SEEDS=1,2` でシードを絞れる。
/// `cargo test --release -- --ignored mix_report --nocapture --test-threads=1`
#[test]
#[ignore]
fn mix_report() {
    println!(
        "| genre | seed | 長さ | RMS | peak | リミッタ前 | <120 | 120–500 | 500–2k | 2k–8k | >8k | 相関 | モノ化 | 描画秒 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let mut solo_rows = vec![];
    let seeds: Vec<u64> = std::env::var("MIX_SEEDS")
        .map(|v| v.split(',').map(|x| x.trim().parse().unwrap()).collect())
        .unwrap_or(SEEDS.to_vec());
    let solo = std::env::var("MIX_SOLO").is_ok();
    for g in GENRES {
        for &seed in &seeds {
            let s = generate(g, seed, &Options::default());
            let s = Score::from_yaml(&s.to_yaml().unwrap()).unwrap();
            let t0 = std::time::Instant::now();
            let r = crate::render(&s).unwrap();
            let el = t0.elapsed().as_secs_f64();
            assert!(r.pcm.iter().all(|x| x.is_finite()), "{g:?} {seed}: NaN");
            let secs = r.pcm.len() as f64 / 2.0 / 48000.0;
            let peak = 20.0 * r.pcm.iter().fold(0f32, |m, x| m.max(x.abs())).log10();
            let mut quiet = s.clone();
            quiet.master.volume *= 0.5;
            let rq = crate::render(&quiet).unwrap();
            let pre = 20.0 * rq.pcm.iter().fold(0f32, |m, x| m.max(x.abs())).log10() + 6.02;
            let m = measure(&r.pcm);
            println!(
                "| {g:?} | {seed} | {}:{:02} | {:.1} | {peak:.1} | {pre:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.2} | {:.1} | {el:.2} |",
                secs as u32 / 60,
                secs as u32 % 60,
                m.rms_db,
                m.bands[0],
                m.bands[1],
                m.bands[2],
                m.bands[3],
                m.bands[4],
                m.corr,
                m.mono_db,
            );
            if !solo || seed != seeds[0] {
                continue;
            }
            // トラックごとのソロ (他のトラックは volume 0。サイドチェインの検出は volume の前なので効いたまま)
            let solo_of = |s: &Score, i: usize| {
                let mut solo = s.clone();
                for (j, t) in solo.tracks.iter_mut().enumerate() {
                    if j != i {
                        t.volume = 0.0;
                        t.clips.retain(|c| c.param.as_deref() != Some("volume"));
                    }
                }
                crate::render(&solo).unwrap().pcm
            };
            let mut kick = vec![];
            for i in 0..s.tracks.len() {
                let pcm = solo_of(&s, i);
                let m = measure(&pcm);
                match s.tracks[i].name.as_str() {
                    "kick" => kick = pcm,
                    // キックが鳴っている間 (5 ms 単位でキックのエネルギーが最大の 1/10 以上) にベースが持つエネルギーの割合。
                    // サイドチェインを外した場合と比べる
                    "bass" if !kick.is_empty() => {
                        let mut dry = s.clone();
                        dry.tracks[i].fx.retain(|f| f.name() != "comp");
                        let frames = |x: &[f32]| -> Vec<f64> {
                            x.chunks(480)
                                .map(|c| c.iter().map(|v| (*v as f64).powi(2)).sum())
                                .collect()
                        };
                        let k = frames(&kick);
                        let kmax = k.iter().cloned().fold(0.0, f64::max);
                        let share = |b: &[f32]| {
                            let b = frames(b);
                            let on: f64 = b
                                .iter()
                                .zip(&k)
                                .filter(|(_, k)| **k > kmax * 0.1)
                                .map(|x| x.0)
                                .sum();
                            on / b.iter().sum::<f64>()
                        };
                        println!(
                            "{g:?}: キックが鳴っている間のベースのエネルギー割合 {:.2} (サイドチェイン無しなら {:.2})",
                            share(&pcm),
                            share(&solo_of(&dry, i))
                        );
                    }
                    _ => {}
                }
                solo_rows.push(format!(
                    "| {g:?} | {} | {:.1} | {:.2} | {:.1} |",
                    s.tracks[i].name, m.rms_db, m.corr, m.mono_db
                ));
            }
        }
    }
    println!("\n| genre | track | RMS | 相関 | モノ化 |\n|---|---|---|---|---|");
    for r in solo_rows {
        println!("{r}");
    }
}

/// トラックごとの負荷の内訳 (fx を外したとき・ノートを外したときに減る描画時間)。
/// `cargo test --release -- --ignored track_cost --nocapture --test-threads=1`
#[test]
#[ignore]
fn track_cost() {
    let time = |s: &Score| {
        let t0 = std::time::Instant::now();
        crate::render(s).unwrap();
        t0.elapsed().as_secs_f64()
    };
    for g in [Genre::Trance, Genre::Edm, Genre::Eurobeat] {
        let s = generate(g, 2, &Options::default());
        let base = time(&s);
        println!("{g:?}: 全体 {base:.2} 秒");
        for i in 0..s.tracks.len() {
            let mut nofx = s.clone();
            nofx.tracks[i].fx.clear();
            nofx.tracks[i]
                .clips
                .retain(|c| !c.param.as_deref().is_some_and(|p| p.starts_with("fx.")));
            let mut nonotes = s.clone();
            nonotes.tracks[i].clips.retain(|c| c.param.is_some());
            println!(
                "  {:8} fx {:.2} 秒 / 音源 {:.2} 秒",
                s.tracks[i].name,
                base - time(&nofx),
                base - time(&nonotes)
            );
        }
    }
}

/// サイドチェインのポンピングの計測: ドロップ (サビ) のキックの頭から 1 拍を 8 分割し、
/// 対象トラックの低域 (<120 Hz、ベース以外は全帯域) のエネルギーを、キックのサイドチェイン
/// (`comp` の `source: kick` と `duck`) を外した場合と比べる (dB、負 = 下がっている)。
/// 「重なり」はサイドチェインを外した場合のエネルギーのうち、キックの頭から 1/8 拍に入る割合
/// (裏拍のベースは小さい)。キックとベース等だけを描画するので速い。
/// `cargo test --release -- --ignored pump_report --nocapture`
#[test]
#[ignore]
fn pump_report() {
    use crate::fx::FxSpec;
    let seeds: Vec<u64> = std::env::var("PUMP_SEEDS")
        .map(|v| v.split(',').map(|x| x.trim().parse().unwrap()).collect())
        .unwrap_or(SEEDS.to_vec());
    println!("| genre | seed | track | 重なり | 0 | 1/8 | 2/8 | 3/8 | 4/8 | 5/8 | 6/8 | 7/8 拍 |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    for g in GENRES {
        if g == Genre::Chiptune {
            continue;
        }
        for &seed in &seeds {
            let s = generate(g, seed, &Options::default());
            let bpm = s.tempo[0].bpm;
            let fpb = 48_000.0 * 60.0 / bpm; // 1 拍のフレーム数
            let drops: Vec<(f64, f64)> = s
                .sections
                .iter()
                .filter(|x| x.kind == SectionKind::Drop)
                .map(|x| ((x.at - 1) as f64 * 4.0, (x.at - 1 + x.bars) as f64 * 4.0))
                .collect();
            let kicks: Vec<f64> = stats::expand(&s, "kick")
                .iter()
                .map(|e| e.beat)
                .filter(|b| drops.iter().any(|d| *b >= d.0 && *b + 1.0 <= d.1))
                .collect();
            let targets: Vec<String> = s
                .tracks
                .iter()
                .filter(|t| {
                    t.fx.iter().any(|f| {
                        matches!(f, FxSpec::Comp(c) if c.source.starts_with("kick"))
                            || matches!(f, FxSpec::Duck(_))
                    }) && matches!(t.name.as_str(), "bass" | "sub" | "pad" | "pad2" | "chords")
                })
                .map(|t| t.name.clone())
                .collect();
            for name in targets {
                // キック (と検出元のゴーストキック) と対象だけを残す
                let only = |dry: bool| {
                    let mut x = s.clone();
                    x.tracks
                        .retain(|t| t.name.starts_with("kick") || t.name == name);
                    for t in x.tracks.iter_mut() {
                        if t.name.starts_with("kick") {
                            t.volume = 0.0;
                        } else if dry {
                            t.fx.retain(|f| {
                                !matches!(f, FxSpec::Comp(c) if c.source.starts_with("kick"))
                                    && !matches!(f, FxSpec::Duck(_))
                            });
                        }
                    }
                    let pcm = crate::render(&x).unwrap().pcm;
                    let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
                    if name == "bass" || name == "sub" {
                        lowpass(&mono, 120.0)
                    } else {
                        mono
                    }
                };
                let (wet, dry) = (only(false), only(true));
                let mut ew = [0f64; 8];
                let mut ed = [0f64; 8];
                for &k in &kicks {
                    let f0 = k * fpb;
                    for (bin, (w, d)) in ew.iter_mut().zip(ed.iter_mut()).enumerate() {
                        let a = (f0 + bin as f64 * fpb / 8.0) as usize;
                        let b = ((f0 + (bin + 1) as f64 * fpb / 8.0) as usize).min(wet.len());
                        for i in a..b {
                            *w += (wet[i] as f64).powi(2);
                            *d += (dry[i] as f64).powi(2);
                        }
                    }
                }
                let total: f64 = ed.iter().sum();
                if total < 1e-6 {
                    continue; // ドロップで鳴らないトラック
                }
                let row: Vec<String> = ew
                    .iter()
                    .zip(&ed)
                    .map(|(w, d)| format!("{:.1}", 10.0 * (w.max(1e-12) / d.max(1e-12)).log10()))
                    .collect();
                println!(
                    "| {g:?} | {seed} | {name} | {:.2} | {} |",
                    ed[0] / total.max(1e-12),
                    row.join(" | ")
                );
            }
        }
    }
}

/// 展開 (セクション・パートの入りと抜け・メロディの入り・転調・コード進行の切り替え) が 4 小節グリッド
/// (1, 5, 9, … 小節目の頭) に乗っている。展開の直前を飾る要素 (フィル・スネアロール・ライザー・
/// キックを止める 1 小節・ディレイを投げる 1 小節・曲の最後の 1 発) と、アウフタクト (配置位置より前に
/// 鳴る pickup)、チップチューンのエコー (3 ステップ遅れの写し) は除く
#[test]
fn four_bar_grid() {
    let on_grid = |beat: f64| (beat / 16.0 - (beat / 16.0).round()).abs() < 1e-9;
    let mut bad = vec![];
    for g in GENRES {
        for seed in SEEDS.iter().copied().chain(100..120) {
            let s = generate(g, seed, &Options::default());
            let id = format!("{g:?} {seed}");
            assert_eq!(s.bars % 8, 0, "{id}: 全体 {} 小節", s.bars);
            for sec in &s.sections {
                if (sec.at - 1) % 4 != 0 || sec.bars % 4 != 0 {
                    bad.push(format!(
                        "{id}: section {} at {} bars {}",
                        sec.name, sec.at, sec.bars
                    ));
                }
            }
            for k in &s.key {
                if !on_grid(beat_of(k.at)) {
                    bad.push(format!("{id}: 転調 {:?}", k.at));
                }
            }
            for c in &s.chords {
                if (c.at - 1) % 4 != 0 {
                    bad.push(format!("{id}: コード進行 at {}", c.at));
                }
            }
            assert!(s.tempo.len() == 1 && s.meter.len() == 1);
            for t in &s.tracks {
                // 配置を時刻順に並べ、隙間なく続く配置をまとめた「連なり」の頭と終わりを見る
                // (頭, 終わり, 1 発だけの打撃 = 終わりを見ない)
                let mut runs: Vec<(f64, f64, bool)> = vec![];
                let mut ps: Vec<&Placement> = t.clips.iter().collect();
                ps.sort_by(|a, b| beat_of(a.at).total_cmp(&beat_of(b.at)));
                for p in ps {
                    let clip = &s.clips[&p.clip];
                    let mut at = beat_of(p.at);
                    if let Some(param) = &p.param {
                        if p.clip != "delay_throw" && !on_grid(at) {
                            bad.push(format!("{id}: {} の {param} が {:?}", t.name, p.at));
                        }
                        continue;
                    }
                    let deco = p.clip.starts_with("fill")
                        || p.clip.starts_with("roll")
                        || p.clip.starts_with("riser")
                        // 変わり目の FX (リバースシンバル・インパクト等、transition.rs)
                        || p.clip.starts_with("fx_")
                        || p.clip == "four_stop"
                        // 最後の 2 小節の打撃・キメ (アウトロの終わり方)
                        || (p.at.bar + 1 >= s.bars
                            && (p.clip.ends_with("hit") || p.clip.ends_with("kime")));
                    if t.name == "pulse2" && p.at.beat != 1.0 {
                        at -= 0.75; // エコー
                    }
                    let end = at + p.loops as f64 * clip.body_len();
                    match runs.last_mut() {
                        Some(r) if (r.1 - at).abs() < 1e-9 => r.1 = end,
                        _ if deco => {}
                        _ => runs.push((at, end, p.clip.ends_with("hit"))),
                    }
                }
                for (a, e, oneshot) in runs {
                    // 抜けは展開の 1 小節前 (ドロップ前のブレイク・キメ) までと、曲の最後の 2 小節 (アウトロの
                    // 終わり方) では許す
                    let tail = e >= (s.bars as f64 - 2.0) * 4.0 - 1e-9;
                    if !on_grid(a) || !(oneshot || tail || on_grid(e) || on_grid(e + 4.0)) {
                        bad.push(format!(
                            "{id}: {} の連なり {}〜{} 小節",
                            t.name,
                            a / 4.0 + 1.0,
                            e / 4.0 + 1.0
                        ));
                    }
                }
            }
        }
    }
    let n = bad.len();
    bad.truncate(40);
    assert!(n == 0, "{n} 件\n{}", bad.join("\n"));
}

/// パッド系プリセットの音量 (RMS) と描画負荷を、同じ和音 (3 和音 × 4 小節) で pad と比べる。
/// 音量は pad との差が ±3 dB 以内、負荷は pad の 2 倍以内であること。
/// `cargo test --release -- --ignored preset_report --nocapture`
#[test]
#[ignore]
fn preset_report() {
    let presets = [
        "pad",
        "warm_pad",
        "string_pad",
        "choir_pad",
        "glass_pad",
        "sweep_pad",
        "dark_pad",
        "pwm_pad",
        "air_pad",
    ];
    let measure = |preset: &str| {
        let y = format!(
            r#"
title: t
genre: trance
bars: 8
tempo: [{{at: 1, bpm: 145}}]
key: [{{at: 1, root: A3, scale: minor}}]
clips:
  c: {{ notes: "[1 3 5]:1 | [6, 1 3]:1 | [4 6 8]:1 | [5 7 9]:1" }}
tracks:
  - name: p
    inst: {{ type: synth, preset: {preset} }}
    clips: [{{clip: c, at: 1, loop: 2}}]
"#
        );
        let s = Score::from_yaml(&y).unwrap();
        let t0 = std::time::Instant::now();
        let mut el = 0.0;
        let mut pcm = vec![];
        for _ in 0..3 {
            let t = std::time::Instant::now();
            pcm = crate::render(&s).unwrap().pcm;
            el += t.elapsed().as_secs_f64() / 3.0;
        }
        let _ = t0;
        let rms = (pcm.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / pcm.len() as f64).sqrt();
        (20.0 * rms.log10(), el)
    };
    let (base_rms, base_t) = measure("pad");
    println!("| preset | RMS dBFS | pad との差 | 描画秒 (13 秒分) | pad 比 |");
    println!("|---|---|---|---|---|");
    let mut bad = vec![];
    for p in presets {
        let (rms, t) = measure(p);
        println!(
            "| {p} | {rms:.1} | {:+.1} | {t:.3} | {:.2} |",
            rms - base_rms,
            t / base_t
        );
        if (rms - base_rms).abs() > 3.0 || t > base_t * 2.0 {
            bad.push(p);
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// 転調の手法・借用和音の種類がシードとジャンルで複数出て、その箇所で各パートの音がコードとぶつからない
/// (同時に鳴る持続音どうしの半音の衝突の割合。彩りの小節が全体より極端に多くない)
#[test]
fn harmony_variety_and_clashes() {
    use std::collections::BTreeMap;
    let mut methods: BTreeMap<u8, BTreeSet<&str>> = BTreeMap::new();
    let mut colors: BTreeMap<u8, BTreeMap<&str, usize>> = BTreeMap::new();
    let mut bad = vec![];
    let mut total = Clashes::default();
    let mut places: BTreeMap<u8, [usize; 5]> = BTreeMap::new();
    for g in GENRES {
        for seed in SEEDS.iter().copied().chain(100..130) {
            let p = plan_for(g, seed, &Options::default());
            if let Some(m) = p.mod_method {
                methods.entry(g as u8).or_default().insert(m.label());
            }
            for c in &p.colors {
                *colors.entry(g as u8).or_default().entry(c).or_default() += 1;
            }
            if !SEEDS.contains(&seed) && seed >= 110 {
                continue; // 衝突の計測は 15 シードまで (時間短縮)
            }
            let s = generate(g, seed, &Options::default());
            for (a, b) in places
                .entry(g as u8)
                .or_default()
                .iter_mut()
                .zip(color_places(&s))
            {
                *a += b;
            }
            let c = clashes(&s);
            for (a, b) in [
                (&mut total.steps, c.steps),
                (&mut total.clashes, c.clashes),
                (&mut total.colored_steps, c.colored_steps),
                (&mut total.colored_clashes, c.colored_clashes),
            ] {
                *a += b;
            }
            if c.rate() > 0.12 || (c.colored_steps >= 64 && c.colored_rate() > 0.15) {
                bad.push(format!(
                    "{g:?} {seed}: 衝突 {:.3} (彩りの小節 {:.3}, {} 16 分)",
                    c.rate(),
                    c.colored_rate(),
                    c.colored_steps
                ));
            }
        }
    }
    println!(
        "衝突: 全体 {:.3} / 彩りの小節 {:.3}",
        total.rate(),
        total.colored_rate()
    );
    for (g, m) in &methods {
        println!("転調 {g}: {m:?}");
    }
    for (g, c) in &colors {
        println!("彩り {g}: {c:?}");
    }
    // sus / dim の場所と量は dim_and_sus_places で確かめる
    for (g, p) in &places {
        println!(
            "sus/dim の場所 {g}: 直前 {} / 頂点 {} / 末尾 {} / 転調 {} / それ以外 {}",
            p[0], p[1], p[2], p[3], p[4]
        );
    }
    let all_methods: BTreeSet<&str> = methods.values().flatten().copied().collect();
    assert!(all_methods.len() >= 5, "{all_methods:?}");
    for g in [Genre::Eurobeat, Genre::Chiptune] {
        assert!(methods[&(g as u8)].len() >= 2, "{g:?}");
    }
    for g in GENRES {
        assert!(
            colors[&(g as u8)].len() >= 3,
            "{g:?}: {:?}",
            colors[&(g as u8)]
        );
    }
    let kinds: BTreeSet<&str> = colors.values().flat_map(|c| c.keys().copied()).collect();
    assert!(kinds.len() >= harmony::COLORS.len() - 1, "{kinds:?}");
    assert!(total.rate() < 0.03 && total.colored_rate() < total.rate() * 2.0 + 0.02);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// dim と sus の場所と量 (docs/harmony.md 8 章): 減三和音を含むコードは 4 小節ブロックの最後の小節の後半 2 拍で
/// 次のコードの根音へ半音で繋ぐものだけ、1 曲に 3 個まで。dim の無い曲が全体の半分以上 (ジャンルごとに 4 割以上)。
/// sus は 1 曲に 5 個まで、続くのは 2 小節まで、sus の無い曲もある。ダイアトニックでないコードは全体の 12% 以下
#[test]
fn dim_and_sus_places() {
    let mut bad = vec![];
    let (mut no_dim_all, mut no_sus_all, mut total) = (0, 0, 0);
    let (mut chords, mut chromatic) = (0, 0);
    for g in GENRES {
        let mut no_dim = 0;
        let n = 40;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            let c = chord_colors(&s);
            let id = format!("{g:?} {seed}");
            if c.dims_misplaced > 0 || c.dims > 2 {
                bad.push(format!(
                    "{id}: dim {} (場所外 {})",
                    c.dims, c.dims_misplaced
                ));
            }
            if c.sus > 3 || c.sus_run > 2 {
                bad.push(format!("{id}: sus {} (続く {} 小節)", c.sus, c.sus_run));
            }
            no_dim += (c.dims == 0) as usize;
            no_sus_all += (c.sus == 0) as usize;
            chords += c.chords;
            chromatic += c.chromatic;
        }
        if no_dim * 10 < n as usize * 8 {
            bad.push(format!("{g:?}: dim の無い曲 {no_dim}/{n}"));
        }
        no_dim_all += no_dim;
        total += n as usize;
    }
    println!(
        "dim の無い曲 {no_dim_all}/{total}、sus の無い曲 {no_sus_all}/{total}、非ダイアトニック {:.3}",
        chromatic as f64 / chords as f64
    );
    assert!(
        no_dim_all * 100 >= total * 85,
        "dim の無い曲 {no_dim_all}/{total}"
    );
    assert!(no_sus_all * 2 >= total, "sus の無い曲 {no_sus_all}/{total}");
    assert!(chromatic as f64 / chords as f64 <= 0.12);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 曲構成の種類と長さ (docs/structure.md): 60 シードでジャンルごとに 15 種以上の並びが出て、変奏 (ギャップ・ハーフタイム・
/// フェイクドロップ・引き算) も付く。長さは 2〜5 分の間にばらつく (最短が 2:30 未満、最長が 4:00 超)。先頭はセットアップ
/// 8 小節、イントロは無いか 8 / 16 小節 (3 通りとも出る)、アウトロは 8 か 16 小節、セクションは 8 / 16 / 32 小節
#[test]
fn forms_variety_and_length() {
    let mut durs = vec![];
    let mut vars = BTreeSet::new();
    for g in GENRES {
        let (mut kinds, mut intros) = (BTreeSet::new(), BTreeSet::new());
        for seed in 1..=60 {
            let p = plan_for(g, seed, &Options::default());
            let v: Vec<(Part, u32)> = p.secs.iter().map(|s| (s.part, s.bars)).collect();
            assert_eq!(v[0], (Setup, 8), "{g:?} {seed}: {v:?}");
            intros.insert(match v[1] {
                (Intro, n) => n,
                _ => 0,
            });
            assert!(v[2..].iter().all(|x| !matches!(x.0, Setup | Intro)));
            assert!(
                matches!(v.last(), Some((Outro, 8 | 16))),
                "{g:?} {seed}: {v:?}"
            );
            assert!(v.iter().all(|x| [8, 16, 32].contains(&x.1)), "{v:?}");
            vars.extend(
                p.secs
                    .iter()
                    .map(|s| format!("{:?}", s.var).chars().take(3).collect::<String>()),
            );
            kinds.insert(v);
            let d = p.bars as f64 * 240.0 / p.bpm;
            assert!((120.0..=300.0).contains(&d), "{g:?} {seed}: {d} 秒");
            durs.push(d);
        }
        println!("{g:?}: 構成 {} 種", kinds.len());
        assert!(kinds.len() >= 15, "{g:?}: 構成 {} 種", kinds.len());
        assert_eq!(intros.len(), 3, "{g:?}: イントロの長さ {intros:?}");
    }
    assert_eq!(vars.len(), 5, "変奏の種類 {}", vars.len());
    let (lo, hi) = durs
        .iter()
        .fold((f64::MAX, 0f64), |(a, b), &d| (a.min(d), b.max(d)));
    println!("長さ {lo:.0}〜{hi:.0} 秒");
    assert!(lo < 150.0 && hi > 240.0, "{lo} {hi}");
}

/// 展開・ループの直前のリズム変化 (rhythm::accents): 4 つ打ちのセクションの最後の小節のうち 2〜7 割でキックが
/// 変化し (ジャンルごとに 15% 以上)、種類が 4 種以上、コード楽器も同じリズムになる曲があり、ゴーストキック
/// (サイドチェインの検出元) にも同じ変化が写る。全部の展開で変える曲ばかりにはならない
#[test]
fn rhythm_accents() {
    let mut kinds = BTreeSet::new();
    let (mut ends, mut varied, mut chord_songs, mut all_varied) = (0, 0, 0, 0);
    let mut by_genre = vec![];
    for g in GENRES {
        let (mut ge, mut gv) = (0, 0);
        for seed in 1..=20 {
            let s = generate(g, seed, &Options::default());
            let find = |n: &str| s.tracks.iter().find(|t| t.name == n);
            let acc: BTreeMap<u32, &str> = find("kick")
                .unwrap()
                .clips
                .iter()
                .filter(|c| c.clip.starts_with("acc_"))
                .map(|c| (c.at.bar, c.clip.as_str()))
                .collect();
            kinds.extend(acc.values().map(|c| c.to_string()));
            if let Some(sc) = find("kick_sc") {
                for (bar, c) in &acc {
                    assert!(
                        sc.clips.iter().any(|x| x.at.bar == *bar && x.clip == *c),
                        "{g:?} {seed}: ゴーストキックに {c} が無い ({bar} 小節)"
                    );
                }
            }
            chord_songs += find("chords")
                .is_some_and(|t| t.clips.iter().any(|c| c.clip.starts_with("acc_")))
                as usize;
            let (mut e, mut v) = (0, 0);
            for w in s.sections.windows(2) {
                let four = matches!(w[0].kind, SectionKind::Verse | SectionKind::Drop)
                    && !w[0].name.starts_with("quiet");
                if four && w[1].kind != SectionKind::Outro {
                    e += 1;
                    v += acc.contains_key(&(w[0].at + w[0].bars - 1)) as usize;
                }
            }
            all_varied += (e > 1 && v == e) as usize;
            ge += e;
            gv += v;
        }
        by_genre.push((g, gv as f64 / ge as f64));
        ends += ge;
        varied += gv;
    }
    let rate = varied as f64 / ends as f64;
    println!(
        "展開の直前のリズム変化 {rate:.2} {by_genre:?} 種類 {kinds:?} コードも変わる曲 {chord_songs}/100、全部の展開で変える曲 {all_varied}"
    );
    assert!((0.2..=0.7).contains(&rate), "{rate}");
    assert!(by_genre.iter().all(|x| x.1 >= 0.15), "{by_genre:?}");
    assert!(kinds.len() >= 4, "{kinds:?}");
    assert!(chord_songs >= 20, "{chord_songs}");
    assert!(all_varied * 4 <= 100, "{all_varied}");
}

/// 展開 (セクション) は 8 / 16 / 32 小節で、全セクションの開始小節と転調の小節が「8 の倍数 + 1」。
/// DJ で繋いだとき 2 曲のフレーズ (8 小節) が揃うように
#[test]
fn sections_on_eight_bar_grid() {
    let mut bad = vec![];
    for g in GENRES {
        for seed in 1..=60 {
            let s = generate(g, seed, &Options::default());
            for sec in &s.sections {
                if (sec.at - 1) % 8 != 0 || ![8, 16, 32].contains(&sec.bars) {
                    bad.push(format!(
                        "{g:?} {seed}: {} at {} bars {}",
                        sec.name, sec.at, sec.bars
                    ));
                }
            }
            for k in s.key.iter().skip(1) {
                if k.at.beat != 1.0 || (k.at.bar - 1) % 8 != 0 {
                    bad.push(format!("{g:?} {seed}: 転調 {:?}", k.at));
                }
            }
            assert_eq!(s.bars % 8, 0);
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 衝突の箇所を表示する (`CLASH_DEBUG=1 CLASH=chiptune,103 cargo test --release -- --ignored clash_debug --nocapture`)
#[test]
#[ignore]
fn clash_debug() {
    let v = std::env::var("CLASH").unwrap_or("chiptune,103".into());
    let (g, seed) = v.split_once(',').unwrap();
    let s = generate(
        g.parse().unwrap(),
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

/// ドロップの山がメロディの最高音に揃う: 最高音の 4 小節ブロックはドロップの平均以上に厚く、
/// 最後のドロップが最も厚く、(ハウス / トランス / EDM は) 最も高い
#[test]
fn climax_alignment() {
    for g in GENRES {
        let (mut ratio, mut hi, mut thick) = (0.0, 0, 0);
        for seed in SEEDS {
            let c = climax(&generate(g, seed, &Options::default()));
            ratio += c.block_ratio();
            hi += c.last_highest as usize;
            thick += c.last_thickest as usize;
        }
        let n = SEEDS.len();
        assert!(ratio / n as f64 >= 1.0, "{g:?}: {:.2}", ratio / n as f64);
        assert!(
            thick * 5 >= n * 4,
            "{g:?}: 最後のドロップが最も厚い {thick}/{n}"
        );
        // ユーロビート (リフ・B メロ) とチップチューン (B') は最後のサビより高い部分があり、
        // 3 段以内で届かないことがある (lift_last_drop)
        if !matches!(g, Genre::Eurobeat | Genre::Chiptune) {
            assert!(hi * 5 >= n * 4, "{g:?}: 最後のドロップが最高音 {hi}/{n}");
        }
    }
}

/// イントロ・アウトロの型がシードとジャンルで複数出る。DJ のミックスのため、イントロは 1 小節目から、
/// アウトロは最後の 2 小節を除いてキックが毎拍鳴る (最後の 2 小節だけはキメ・残響で抜けてよい)。
/// ハーフタイムの型は後半のキックが 1 拍目だけなので、前半だけ毎拍を見る
#[test]
fn intro_outro_kinds() {
    use std::collections::BTreeMap;
    let mut kinds: BTreeMap<u8, (BTreeSet<&str>, BTreeSet<&str>)> = BTreeMap::new();
    let mut bad = vec![];
    for g in GENRES {
        for seed in SEEDS.iter().copied().chain(100..125) {
            let p = plan_for(g, seed, &Options::default());
            let k = kinds.entry(g as u8).or_default();
            k.0.insert(p.intro.label());
            k.1.insert(p.outro.label());
            if seed >= 110 {
                continue;
            }
            let s = generate(g, seed, &Options::default());
            let kicks: BTreeSet<i64> = stats::expand(&s, "kick")
                .iter()
                .map(|e| (e.beat * 4.0).round() as i64)
                .collect();
            for sec in &s.sections {
                let a = (sec.at as i64 - 1) * 4;
                let n = sec.bars as i64 * 4;
                let check = match sec.kind {
                    crate::score::SectionKind::Setup | crate::score::SectionKind::Intro => a..a + n,
                    crate::score::SectionKind::Outro if p.outro == ending::OutroKind::HalfTime => {
                        a..a + n / 2
                    }
                    crate::score::SectionKind::Outro => a..a + n - 8,
                    _ => continue,
                };
                if let Some(b) = check.clone().find(|b| !kicks.contains(&(b * 4))) {
                    bad.push(format!("{g:?} {seed} {}: 拍 {b} にキックが無い", sec.name));
                }
            }
        }
    }
    for (g, (i, o)) in &kinds {
        println!("{g}: イントロ {i:?} / アウトロ {o:?}");
    }
    let outros: BTreeSet<&str> = kinds.values().flat_map(|k| k.1.iter().copied()).collect();
    let intros: BTreeSet<&str> = kinds.values().flat_map(|k| k.0.iter().copied()).collect();
    assert!(
        outros.len() >= 7 && intros.len() >= 4,
        "{intros:?} {outros:?}"
    );
    for (g, (_, o)) in &kinds {
        assert!(o.len() >= 3, "{g}: {o:?}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A メロ相当とサビ相当の間 (ビルド・B メロ・ブリッジ) にメロディがあり、音価の中央値がサビ相当より長く、
/// 前のメロディのあるセクション (A 相当) 以上 (シンプルなタイミング)。最後の音はサビの最初の音より低い (サビへ上がる導線)
#[test]
fn pre_chorus_melody() {
    let mut bad = vec![];
    for g in GENRES {
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let mut ev: Vec<stats::Ev> = MELODY_TRACKS
                .iter()
                .flat_map(|t| stats::expand(&s, t))
                .collect();
            ev.sort_by(|a, b| a.beat.total_cmp(&b.beat));
            let in_sec = |sec: &crate::score::Section| -> Vec<stats::Ev> {
                let (a, b) = (
                    (sec.at - 1) as f64 * 4.0,
                    (sec.at + sec.bars - 1) as f64 * 4.0,
                );
                ev.iter()
                    .filter(|e| e.beat >= a && e.beat < b)
                    .copied()
                    .collect()
            };
            let median = |v: &[stats::Ev]| {
                let mut d: Vec<f64> = v.iter().map(|e| e.dur).collect();
                d.sort_by(f64::total_cmp);
                d[d.len() / 2]
            };
            for (i, sec) in s.sections.iter().enumerate() {
                let b_like = ["build", "B melo", "bridge"]
                    .iter()
                    .any(|n| sec.name.starts_with(n));
                if !b_like {
                    continue;
                }
                let id = format!("{g:?} {seed} {}", sec.name);
                let v = in_sec(sec);
                if v.len() < 4 {
                    bad.push(format!("{id}: メロディが {} 音", v.len()));
                    continue;
                }
                let m = median(&v);
                println!("{g:?} {seed} {}: {} 音, 中央値 {m} 拍", sec.name, v.len());
                // 前後でメロディのあるセクション
                let around = [
                    s.sections[..i].iter().rev().find(|x| in_sec(x).len() >= 4),
                    s.sections.get(i + 1),
                ];
                for x in around.into_iter().flatten() {
                    let w = in_sec(x);
                    if w.len() >= 4 {
                        println!("    {}: 中央値 {} 拍", x.name, median(&w));
                    }
                    // サビ相当より長く、A 相当 (EDM のハーフタイムのヴァースなど) より短くはない
                    let after = x.at > sec.at;
                    if w.len() >= 4 && (median(&w) > m || (after && median(&w) >= m)) {
                        bad.push(format!(
                            "{id}: 音価の中央値 {m} 拍が {} ({} 拍) 以下",
                            x.name,
                            median(&w)
                        ));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 非和声音の分類のジャンル別の合計 (`cargo test --release -- --ignored nct_report --nocapture`)。
/// `NCT_DEBUG=house,1` で、その曲の説明できない音を前後の音と生成時の役割つきで表示する
#[test]
#[ignore]
fn nct_report() {
    println!(
        "| genre | 音数 | CT | 経過 | 強拍/長い経過 | 刺繍 | 倚音 | 掛留 | 先取 | 逸音 | 浮いた音 | 浮いた音の割合 | 伸ばした音の衝突 | 跳躍の連続 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for g in GENRES {
        let mut t = Nct::default();
        for seed in 1..=20 {
            t.add(&nct(&generate(g, seed, &Options::default())));
        }
        println!(
            "| {g:?} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.3} | {} | {} |",
            t.total(),
            t.chord_tone,
            t.passing,
            t.accented_passing,
            t.neighbor,
            t.appoggiatura,
            t.suspension,
            t.anticipation,
            t.escape,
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
            let p = plan_for(g, seed, &Options::default());
            let h = Harm::new(p.scale, &p.chords);
            let mel = compose_melody(&p, &h, &mut Rng::new(mixed_seed(g, seed), "melody"));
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
                    let t = (e.beat * 4.0).round() as i32;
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
        let s = generate(g, seed, &Options::default());
        // 生成時の役割 (骨格音・経過音・倚音・アウフタクト) を引けるように作り直す
        let p = plan_for(g, seed, &Options::default());
        let h = Harm::new(p.scale, &p.chords);
        let mel = compose_melody(&p, &h, &mut Rng::new(mixed_seed(g, seed), "melody"));
        for &name in MELODY_TRACKS {
            let ev = stats::expand(&s, name);
            for i in 0..ev.len() {
                let k = stats::classify(&ev, i);
                if k != NctKind::Floating && std::env::var("NCT_ALL").is_err() {
                    continue;
                }
                let t = (ev[i].beat * 4.0).round() as i32;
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
                    t / 16 + 1,
                    (t % 16) as f64 / 4.0 + 1.0,
                    k,
                    role.unwrap_or_default(),
                    ctx.join(" "),
                    p.chords[(t / 16) as usize]
                );
            }
        }
    }
}

fn stats_ct(e: &stats::Ev) -> bool {
    e.mask >> e.midi.rem_euclid(12) & 1 == 1
}

/// メロディの音は「コードトーン + 経過音・刺繍音 (+ 意図した倚音・掛留)」で説明できる。説明できない浮いた音は
/// 1% 未満 (改善前は 5〜10%)
#[test]
fn melody_tones_are_explained() {
    for g in GENRES {
        let mut t = Nct::default();
        for seed in SEEDS {
            t.add(&nct(&generate(g, seed, &Options::default())));
        }
        let r = t.floating as f64 / t.total() as f64;
        assert!(r < 0.01, "{g:?}: 浮いた音 {r:.3} {t:?}");
    }
}

/// 転調する曲では、転調の 2 小節以上前から予兆 (新しいキーへ近づく和音・ライザー) があり、予兆の手法が複数出る。
/// 転調は 4 小節グリッド上
#[test]
fn modulation_is_foreshadowed() {
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    let mut leads: BTreeMap<u32, usize> = BTreeMap::new();
    let mut places = [0; 2];
    let mut bad = vec![];
    for g in GENRES {
        for seed in 1..=40 {
            let p = plan_for(g, seed, &Options::default());
            let Some((m, _)) = p.modulation else { continue };
            let s = generate(g, seed, &Options::default());
            assert_eq!(
                (m - 1) % 4,
                0,
                "{g:?} {seed}: 転調が 4 小節グリッドの外 ({m})"
            );
            places[p.secs.iter().any(|x| x.at == m) as usize] += 1;
            for f in &p.fore {
                *kinds.entry(f).or_default() += 1;
            }
            let lead = foreshadow_lead(&s).unwrap_or(0);
            *leads.entry(lead).or_default() += 1;
            if lead < 2 || p.fore.is_empty() {
                bad.push(format!("{g:?} {seed}: 予兆 {lead} 小節前 {:?}", p.fore));
            }
        }
    }
    println!("予兆の手法: {kinds:?}");
    println!("予兆の始まり (転調の何小節前: 曲数): {leads:?}");
    println!(
        "転調の位置: サビの途中 {} / セクションの頭 {}",
        places[0], places[1]
    );
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    let harmonic = ["dominant pedal", "ii-V", "rising", "hint"];
    assert!(
        harmonic.iter().filter(|k| kinds.contains_key(*k)).count() >= 3,
        "{kinds:?}"
    );
    assert!(places[0] > 0 && places[1] > 0);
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
                None => GENRES[(z >> 33) as usize % 5],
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

/// 前の曲に重ねて作ると、ジャンルは前の曲のテンポの近くを範囲に含むものになり ([`next_genre`])、テンポ差は
/// 3 BPM 以内でジャンルの範囲に収まる。キーは同じキー (相対調含む) か 5 度関係
/// (テンポ差による音程のずれを半音に丸めて含める)
#[test]
fn follows_previous_song() {
    let class = |k: &KeyChange| {
        let iv = k.scale.intervals();
        (k.root.midi
            + if iv.contains(&3) && !iv.contains(&4) {
                3
            } else {
                0
            })
        .rem_euclid(12)
    };
    let mut prev = generate(Genre::House, 1, &Options::default());
    for i in 0..30u64 {
        let after = After::of(&prev);
        let g = next_genre(&GENRES, Some(&after), &[], (i as f64 * 0.618).fract());
        let opts = Options {
            after: Some(after),
            ..Options::default()
        };
        let s = generate(g, i + 100, &opts);
        let (ta, tb) = (prev.tempo[0].bpm, s.tempo[0].bpm);
        let (lo, hi) = bpm_range(g);
        assert!(
            (tb - ta).abs() <= OVERLAP_STEP && (lo..=hi).contains(&tb),
            "{g:?}: {ta} → {tb}"
        );
        let sh = (12.0 * (ta / tb).log2()).round() as i32;
        let rel = (class(&s.key[0]) - class(prev.key.last().unwrap()) + sh).rem_euclid(12);
        assert!(matches!(rel, 0 | 5 | 7), "{g:?}: キーの関係 {rel}");
        prev = s;
    }
}

/// 1 トラックだけの短い譜面を描画する (master は素通し・音量 1)。`clip` は clips の 1 行 (`{ notes: ... }`)
fn render_one(inst: &str, clip: &str, at: &str, follow: &str, bars: u32) -> crate::Rendered {
    let y = format!(
        r#"
title: t
genre: trance
bars: {bars}
tempo: [{{at: 1, bpm: 145}}]
key: [{{at: 1, root: A3, scale: minor}}]
chords: [{{at: 1, prog: "1"}}]
clips:
  c: {clip}
tracks:
  - name: p
    volume: 0.25
    inst: {inst}
    clips: [{{clip: c, at: "{at}", follow: {follow}}}]
master: {{volume: 1.0}}
"#
    );
    let s = Score::from_yaml(&y).unwrap_or_else(|e| panic!("{inst}: {e}"));
    crate::render(&s).unwrap()
}

fn rms_db(x: &[f32]) -> f64 {
    10.0 * (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64)
        .max(1e-20)
        .log10()
}

/// 追加したプリセット・ドラムキット・FX 音源を単体で描画して、無音でない・クリップしない・NaN なし・
/// 音量が揃っている (同じ役割の既存の音色やキットとの差) を確かめる
#[test]
fn new_sounds_sane() {
    let mut bad = vec![];
    // (プリセット, オクターブ下げ, 比べる既存プリセット)
    let presets = [
        ("house_piano", 0, "fm_epiano"),
        ("house_organ", 0, "organ"),
        ("house_organ_bass", 2, "fm_bass"),
        ("house_stab", 0, "stab"),
        ("trance_rolling_bass", 2, "fm_bass"),
        ("trance_pluck", 0, "pluck"),
        ("trance_gate", 0, "supersaw"),
        ("trance_lead", 0, "supersaw"),
        ("bigroom_lead", 0, "supersaw"),
        ("bigroom_pluck", 0, "pluck"),
        ("bigroom_growl", 2, "reese"),
        ("euro_brass", 0, "supersaw"),
        ("euro_orch_hit", 0, "stab"),
        ("euro_bass", 2, "fm_bass"),
        ("euro_lead", 0, "supersaw"),
        ("chip_tri", 1, "chip_square"),
        ("chip_pulse12", 0, "chip_square"),
    ];
    let synth = |preset: &str, down: i32| {
        let o = ",".repeat(down as usize);
        let clip =
            format!("{{ notes: \"1{o}:8 3{o} 5{o} 8{o} 5{o} 3{o} 1{o}:4 | [1{o} 3{o} 5{o}]:1\" }}");
        render_one(
            &format!("{{type: synth, preset: {preset}}}"),
            &clip,
            "1",
            "none",
            3,
        )
        .pcm
    };
    for (p, down, base) in presets {
        let x = synth(p, down);
        let r = rms_db(&x);
        let rb = rms_db(&synth(base, down));
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        if !x.iter().all(|v| v.is_finite()) || r < -45.0 || peak > 0.88 || (r - rb).abs() > 6.0 {
            bad.push(format!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2}"));
        }
    }
    // ドラム: キットごとに 1 発。basic との差が ±5 dB 以内 (タムはコンガ風などで音域が変わるので ±7 dB)
    let hit = |inst: String| render_one(&inst, "{ notes: \"x:1\" }", "1", "none", 2).pcm;
    for kind in [
        "kick", "snare", "clap", "hat", "open_hat", "tom", "crash", "ride",
    ] {
        let base = rms_db(&hit(format!("{{type: drum, kind: {kind}}}")));
        for kit in ["house", "trance", "bigroom", "euro", "chip"] {
            let noise = if kit == "chip" { "lfsr" } else { "white" };
            let x = hit(format!(
                "{{type: drum, kind: {kind}, kit: {kit}, noise: {noise}}}"
            ));
            let r = rms_db(&x);
            let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
            let tol = if kind == "tom" { 7.0 } else { 5.0 };
            if !x.iter().all(|v| v.is_finite()) || peak > 0.88 || (r - base).abs() > tol {
                bad.push(format!(
                    "{kind}/{kit}: RMS {r:.1} (basic {base:.1}) peak {peak:.2}"
                ));
            }
        }
    }
    // 新しい種類 (長さのある FX は 1 小節)
    for kind in [
        "rim",
        "cowbell",
        "impact",
        "sub_drop",
        "uplifter",
        "downlifter",
    ] {
        let x = render_one(
            &format!("{{type: drum, kind: {kind}}}"),
            "{ notes: \"x:1\" }",
            "1",
            "none",
            2,
        )
        .pcm;
        let r = rms_db(&x);
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        if !x.iter().all(|v| v.is_finite()) || r < -50.0 || peak > 0.88 {
            bad.push(format!("{kind}: RMS {r:.1} peak {peak:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 逆再生: 配置位置 (小節頭) で終わる clip (pickup = 長さ) に置いた reverse のドラムが、小節頭のサンプルで
/// ちょうど切れ、後半ほど大きい (膨らむ)。ブロックサイズに依らず同じ PCM になる
#[test]
fn reverse_ends_on_bar() {
    for (kind, beats) in [
        ("crash", 4.0f64),
        ("kick", 1.0),
        ("clap", 2.0),
        ("snare", 0.5),
    ] {
        let inst = format!("{{type: drum, kind: {kind}, reverse: true, decay: 3}}");
        let clip = format!("{{ pickup: {beats}, notes: \"x:{beats}b\" }}");
        let y_at = "3";
        let r = render_one(&inst, &clip, y_at, "none", 4);
        let end = r.meta.bars[2] as usize; // 3 小節目の頭
        let start = end - (beats * 48_000.0 * 60.0 / 145.0).round() as usize;
        let mono: Vec<f32> = r.pcm.chunks(2).map(|f| f[0].abs()).collect();
        let last = mono.iter().rposition(|v| *v > 1e-6).unwrap();
        let first = mono.iter().position(|v| *v > 1e-6).unwrap();
        // 最後の音は小節頭の 1 サンプル前 (誤差 0)、最初の音は配置の開始以降
        assert_eq!(
            last + 1,
            end,
            "{kind}: 終わりが {} サンプルずれた",
            last as i64 + 1 - end as i64
        );
        assert!(first + 1 >= start, "{kind}: 開始より前に鳴った");
        let half = (start + end) / 2;
        let e = |a: usize, b: usize| mono[a..b].iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
        assert!(
            e(half, end) > e(start, half),
            "{kind}: 後半が前半より小さい"
        );
        // ブロックサイズ非依存
        let s = Score::from_yaml(&format!(
            "title: t\ngenre: trance\nbars: 4\ntempo: [{{at: 1, bpm: 145}}]\nkey: [{{at: 1, root: A3, scale: minor}}]\nclips:\n  c: {clip}\ntracks:\n  - name: p\n    inst: {inst}\n    clips: [{{clip: c, at: 3}}]\n"
        ))
        .unwrap();
        let a = crate::render(&s).unwrap().pcm;
        let mut rr = crate::render::Renderer::new(&s).unwrap();
        let mut b = vec![];
        let mut buf = vec![0.0; 2 * 77];
        while let n @ 1.. = rr.render_block(&mut buf) {
            b.extend_from_slice(&buf[..n * 2]);
        }
        assert!(a == b, "{kind}: ブロックサイズで結果が変わった");
    }
}

/// アプローチノートの行き先: 臨時記号 (後置の # / b) 付きのルートは None
#[test]
fn bass_root_degree() {
    use super::rhythm::root_degree;
    assert_eq!(root_degree("5"), Some(5));
    assert_eq!(root_degree("4(sus4)"), Some(4));
    assert_eq!(root_degree("6b(maj)"), None);
    assert_eq!(root_degree("4#"), None);
}

/// ベースのリズムパターン: ジャンルごとに 4 種類以上がシードとセクションで選ばれ、ジャンル間で分布が違う
/// (小節数の割合の全変動距離が 0.3 以上)。アプローチノートが入る。`--nocapture` で分布を出す
#[test]
fn bass_pattern_distribution() {
    let mut dist: Vec<BTreeMap<String, f64>> = vec![];
    let mut bad = vec![];
    for g in GENRES {
        let mut m: BTreeMap<String, f64> = BTreeMap::new();
        let mut fills = 0;
        for seed in SEEDS.iter().copied().chain(100..120) {
            let s = generate(g, seed, &Options::default());
            for t in s
                .tracks
                .iter()
                .filter(|t| t.name == "bass" || t.name == "tri")
            {
                for p in t.clips.iter().filter(|p| p.param.is_none()) {
                    let c = &s.clips[&p.clip];
                    if p.clip.starts_with("fill_") {
                        fills += 1;
                        continue;
                    }
                    let name = p.clip.strip_suffix("_f").unwrap_or(&p.clip).to_string();
                    *m.entry(name).or_default() += p.loops as f64 * c.body_len() / 4.0;
                }
            }
        }
        let total: f64 = m.values().sum();
        m.values_mut().for_each(|v| *v /= total);
        let mut row: Vec<(String, f64)> = m.iter().map(|(k, v)| (k.clone(), *v)).collect();
        row.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!(
            "{g:?} (アプローチ {fills} 回): {}",
            row.iter()
                .map(|(k, v)| format!("{k} {:.0}%", v * 100.0))
                .collect::<Vec<_>>()
                .join(", ")
        );
        // アウトロの締め (bass_hit / bass_kime) と持続音を除いて 4 種類以上
        let kinds = m
            .keys()
            .filter(|k| !matches!(k.as_str(), "bass_hit" | "bass_kime" | "tri_half"))
            .count();
        if kinds < 4 {
            bad.push(format!("{g:?}: {kinds} 種類"));
        }
        if fills == 0 {
            bad.push(format!("{g:?}: アプローチノートが無い"));
        }
        dist.push(m);
    }
    for i in 0..dist.len() {
        for j in i + 1..dist.len() {
            let keys: BTreeSet<&String> = dist[i].keys().chain(dist[j].keys()).collect();
            let tv: f64 = keys
                .iter()
                .map(|k| (dist[i].get(*k).unwrap_or(&0.0) - dist[j].get(*k).unwrap_or(&0.0)).abs())
                .sum::<f64>()
                / 2.0;
            println!("{:?}-{:?}: {tv:.2}", GENRES[i], GENRES[j]);
            if tv < 0.3 {
                bad.push(format!(
                    "{:?}-{:?}: 分布が近い {tv:.2}",
                    GENRES[i], GENRES[j]
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 変わり目の FX トラック
const FX_TRACKS: [&str; 10] = [
    "rev_crash",
    "rev_kick",
    "rev_clap",
    "uplift",
    "impact",
    "subdrop",
    "downlift",
    "orch",
    "chip_sweep",
    "chip_fall",
];

/// 変わり目の FX: ジャンルごとに種類が偏らず (4 種類以上、1 種類が 6 割以下)、チップチューンは LFSR の
/// スイープだけ。小節頭で終わる FX は配置位置 (小節頭) で終わり、どれもセクション頭か 8 小節フレーズの頭にある。
/// `--nocapture` で配置の一覧 (ジャンル × 種類 × 境界) を出す
#[test]
fn transition_fx_variety() {
    let mut bad = vec![];
    for g in GENRES {
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        let mut at_kind: BTreeMap<(&str, String), usize> = BTreeMap::new();
        for seed in SEEDS.iter().copied().chain(100..120) {
            let s = generate(g, seed, &Options::default());
            for t in s
                .tracks
                .iter()
                .filter(|t| FX_TRACKS.contains(&t.name.as_str()))
            {
                for p in &t.clips {
                    let name = FX_TRACKS.iter().find(|n| **n == t.name).unwrap();
                    *count.entry(name).or_default() += 1;
                    let sec = s.sections.iter().rfind(|x| x.at <= p.at.bar).unwrap();
                    let head = if sec.at == p.at.bar {
                        format!("{:?} 頭", sec.kind)
                    } else {
                        format!("{:?} 内", sec.kind)
                    };
                    *at_kind.entry((name, head)).or_default() += 1;
                    if p.at.beat != 1.0 || (p.at.bar - 1) % 4 != 0 {
                        bad.push(format!("{g:?} {seed}: {} at {}", t.name, p.at));
                    }
                    let c = &s.clips[&p.clip];
                    if t.name.starts_with("rev_") && c.pickup != c.len() {
                        bad.push(format!("{g:?} {seed}: {} が小節頭で終わらない", p.clip));
                    }
                }
            }
        }
        let total: usize = count.values().sum();
        println!("{g:?}: {count:?}");
        for ((k, h), n) in &at_kind {
            println!("  {k} @ {h}: {n}");
        }
        if g == Genre::Chiptune {
            if count.keys().any(|k| !k.starts_with("chip_")) || total == 0 {
                bad.push(format!("{g:?}: {count:?}"));
            }
        } else if count.len() < 4 || count.values().any(|&n| n * 10 > total * 6) {
            bad.push(format!("{g:?}: 偏り {count:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 音色の特徴量 (同じパートを決まったフレーズでソロ描画したもの)
#[derive(Clone, Copy, Default)]
struct Timbre {
    /// <120 / 120–500 / 500–2k / 2k–8k / >8k Hz のエネルギー比 (dB、全体比)
    bands: [f64; 5],
    /// スペクトル重心の近似 (帯域の中心周波数の log2 をエネルギーで重み付けした平均)
    centroid: f64,
    /// 最初の発音のピークから -20 dB に落ちるまでの秒数
    t20: f64,
}

/// 音色の比較に使うパートと、そのパートに鳴らす決まったフレーズ (clip, follow, octave)
const TIMBRE_PARTS: &[(&str, &str, Follow, i32)] = &[
    ("kick", "x:1 | .:1", Follow::None, 0),
    ("clap", "x:1 | .:1", Follow::None, 0),
    ("snare", "x:1 | .:1", Follow::None, 0),
    ("hat", "x:1 | .:1", Follow::None, 0),
    ("ohat", "x:1 | .:1", Follow::None, 0),
    ("perc", "x:1 | .:1", Follow::None, 0),
    ("crash", "x:1 | .:1", Follow::None, 0),
    (
        "bass",
        "1:8 1 1 1 1 1 1 1 | 1:8 1 1 1 1 1 1 1",
        Follow::Root,
        -2,
    ),
    ("chords", "[1 3 5]:2 .:2 | [1 3 5]:2 .:2", Follow::Chord, 0),
    ("pad", "[1 3 5]:1 | [1 3 5]:1", Follow::Chord, 0),
    (
        "arp",
        "1:16 3 5 8 1 3 5 8 1 3 5 8 1 3 5 8",
        Follow::Chord,
        0,
    ),
    ("lead", "1:8 3 5 8 5 3 1 . | 5:4 3 1:2", Follow::None, 1),
    ("lead2", "1:8 3 5 8 5 3 1 . | 5:4 3 1:2", Follow::None, 1),
    ("keys", "1:8 3 5 8 5 3 1 . | 5:4 3 1:2", Follow::None, 1),
    ("vox", "1:8 3 5 8 5 3 1 . | 5:4 3 1:2", Follow::None, 1),
];

/// 生成した曲のトラック (音源とチェーン) を、決まったフレーズでソロ描画して特徴量を測る。
/// サイドチェイン (他トラックを参照する comp / duck) は外す
fn timbre_of(s: &Score, track: &str) -> Option<Timbre> {
    let &(_, text, follow, octave) = TIMBRE_PARTS.iter().find(|p| p.0 == track)?;
    let mut t = s.tracks.iter().find(|t| t.name == track)?.clone();
    t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
    t.volume = 0.3;
    t.pan = 0.0;
    t.clips = vec![Placement {
        clip: "c".into(),
        at: Pos::START,
        loops: 1,
        transpose: 0,
        octave,
        follow,
        param: None,
    }];
    let mut x = s.clone();
    x.bars = 3;
    x.tempo = vec![TempoChange {
        at: Pos::START,
        bpm: 145.0,
    }];
    x.key.truncate(1);
    x.chords = vec![ChordProg {
        at: 1,
        prog: ChordBars::parse("1 | 6 | 1").unwrap(),
    }];
    x.sections.clear();
    x.clips = BTreeMap::from([(
        "c".to_string(),
        Clip {
            pickup: 0.0,
            notes: Some(NoteSeq::parse(text).unwrap()),
            env: None,
            curve: Curve::Lin,
        },
    )]);
    x.tracks = vec![t];
    x.master.fx.clear();
    x.master.clips.clear();
    x.master.volume = 1.0;
    let pcm = crate::render(&x).unwrap().pcm;
    let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    let m = measure(&pcm);
    let centers = [60.0f64, 250.0, 1000.0, 4000.0, 12000.0];
    let w: Vec<f64> = m.bands.iter().map(|d| 10f64.powf(d / 10.0)).collect();
    let centroid = w
        .iter()
        .zip(centers)
        .map(|(w, c)| w * c.log2())
        .sum::<f64>()
        / w.iter().sum::<f64>().max(1e-12);
    // 10 ms ごとの平均パワーで、最初の 1 拍のピークから -20 dB まで
    let fr: Vec<f64> = mono
        .chunks(480)
        .map(|c| c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / c.len() as f64)
        .collect();
    let beat = (60.0 / 145.0 / 0.01) as usize;
    let (pi, pk) = fr[..beat.min(fr.len())]
        .iter()
        .enumerate()
        .fold((0, 0.0), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
    let end = fr[pi..]
        .iter()
        .position(|v| *v < pk * 0.01)
        .unwrap_or(fr.len() - pi);
    Some(Timbre {
        bands: m.bands,
        centroid,
        t20: end as f64 * 0.01,
    })
}

/// 2 つの音色の距離: 帯域バランスの差 (dB の RMS / 6) + 重心の差 (オクターブ) + 減衰の長さの比 (log2 の絶対値)
fn timbre_dist(a: &Timbre, b: &Timbre) -> f64 {
    let bd = (a
        .bands
        .iter()
        .zip(&b.bands)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f64>()
        / 5.0)
        .sqrt();
    bd / 6.0 + (a.centroid - b.centroid).abs() + (a.t20.max(0.01) / b.t20.max(0.01)).log2().abs()
}

/// ジャンル間の音色の使い回しと似ている度合い。パートごとに、(1) 全く同じ音源 (プリセット・パラメータ) を
/// 共有するジャンルの組の数 (10 組中) と、(2) ジャンルごとの平均特徴量のジャンル間の距離 (平均と最小) を出す。
/// チップチューンはベース = tri、コード = pulse2 で比べる。
/// `cargo test --release -- --ignored timbre_report --nocapture`
#[test]
#[ignore]
fn timbre_report() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..103).collect();
    let songs: Vec<Vec<Score>> = GENRES
        .iter()
        .map(|&g| {
            seeds
                .iter()
                .map(|&s| generate(g, s, &Options::default()))
                .collect()
        })
        .collect();
    println!("| part | 同一音源を共有する組 (/10) | 距離 平均 | 距離 最小 (組) |");
    println!("|---|---|---|---|");
    let (mut tot_shared, mut tot_mean) = (0, 0.0);
    for &(part, ..) in TIMBRE_PARTS {
        let mut insts: Vec<BTreeSet<String>> = vec![];
        let mut feats: Vec<Option<Timbre>> = vec![];
        for (gi, &g) in GENRES.iter().enumerate() {
            let name = match (g, part) {
                (Genre::Chiptune, "bass") => "tri",
                (Genre::Chiptune, "chords") => "pulse2",
                _ => part,
            };
            let mut set = BTreeSet::new();
            let mut acc = Timbre::default();
            let mut n = 0.0;
            for s in &songs[gi] {
                let Some(t) = s.tracks.iter().find(|t| t.name == name) else {
                    continue;
                };
                set.insert(format!("{:?}", t.inst));
                let mut s2 = s.clone();
                for t in s2.tracks.iter_mut().filter(|t| t.name == name) {
                    t.name = part.into();
                }
                if let Some(f) = timbre_of(&s2, part) {
                    for i in 0..5 {
                        acc.bands[i] += f.bands[i];
                    }
                    acc.centroid += f.centroid;
                    acc.t20 += f.t20;
                    n += 1.0;
                }
            }
            insts.push(set);
            feats.push((n > 0.0).then(|| Timbre {
                bands: acc.bands.map(|b| b / n),
                centroid: acc.centroid / n,
                t20: acc.t20 / n,
            }));
        }
        let mut shared = 0;
        let mut ds = vec![];
        for i in 0..GENRES.len() {
            for j in i + 1..GENRES.len() {
                shared += (!insts[i].is_disjoint(&insts[j])) as usize;
                if let (Some(a), Some(b)) = (&feats[i], &feats[j]) {
                    ds.push((
                        timbre_dist(a, b),
                        format!("{:?}-{:?}", GENRES[i], GENRES[j]),
                    ));
                }
            }
        }
        let mean = ds.iter().map(|d| d.0).sum::<f64>() / ds.len().max(1) as f64;
        let min = ds
            .iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .cloned()
            .unwrap_or_default();
        println!(
            "| {part} | {shared} | {mean:.2} | {:.2} ({}) |",
            min.0, min.1
        );
        tot_shared += shared;
        tot_mean += mean;
    }
    println!(
        "| 合計 / 平均 | {tot_shared} | {:.2} | |",
        tot_mean / TIMBRE_PARTS.len() as f64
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
            let p = plan_for(g, seed, &Options::default());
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
            for k in p.colors.iter().chain(&p.fore) {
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

/// examples/gen_*.yaml の選定用 (`cargo test --release -- --ignored examples_report --nocapture`)。
/// ジャンルごとに `EX_SEEDS` (既定 40) 個のシードを作曲・描画し、指標と点数を表にする (点数の高い順)。
/// `EX_FILES=a.yaml,b.yaml` を付けると、代わりにその譜面 (手書き含む) を同じ指標で出す。点数の式と選定は docs/examples.md
#[test]
#[ignore]
fn examples_report() {
    fn row(s: &Score) -> (f64, String) {
        let r = crate::render(s).unwrap();
        let rms =
            (r.pcm.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / r.pcm.len() as f64).sqrt();
        let rms = 20.0 * rms.log10();
        let peak = 20.0 * r.pcm.iter().fold(0f32, |m, x| m.max(x.abs())).log10();
        let nan = r.pcm.iter().filter(|x| !x.is_finite()).count();
        let m = analyze(s);
        let c = climax(s);
        let cl = clashes(s).rate();
        let n = nct(s);
        let tot = n.total().max(1) as f64;
        let float = n.floating as f64 / tot;
        let nonchord = 1.0 - n.chord_tone as f64 / tot;
        let fs = foreshadow_lead(s);
        let modu = s
            .sections
            .iter()
            .find_map(|x| x.name.find("(key").map(|i| x.name[i..].to_string()))
            .unwrap_or_else(|| "-".into());
        let outro = s.sections.last().map_or(String::new(), |x| x.name.clone());
        // ドロップのベースで最も長く鳴るパターン (アプローチノート版 `_f` は元の名前にまとめる)
        let mut bass: std::collections::BTreeMap<String, u32> = Default::default();
        if let Some(t) = s
            .tracks
            .iter()
            .find(|t| t.name == "bass" || t.name == "tri")
        {
            for p in &t.clips {
                let inside = s.sections.iter().any(|x| {
                    x.kind == SectionKind::Drop && (x.at..x.at + x.bars).contains(&p.at.bar)
                });
                if inside {
                    *bass
                        .entry(p.clip.trim_end_matches("_f").into())
                        .or_default() += p.loops;
                }
            }
        }
        let bass = bass
            .into_iter()
            .max_by_key(|x| x.1)
            .map_or("-".into(), |x| x.0);
        // 進行の素直さ: sus / dim の和音と、臨時記号付き (借用・セカンダリー) のコードの 8 小節あたりの数
        let color: usize = color_places(s).iter().sum();
        let borrowed: usize = s
            .chords
            .iter()
            .flat_map(|p| p.prog.0.iter().flatten())
            .filter(|c| c.acc != 0)
            .count();
        let per8 = |x: usize| x as f64 * 8.0 / s.bars as f64;
        let bright = matches!(
            s.key[0].scale,
            Scale::Major | Scale::Mixolydian | Scale::Lydian | Scale::PentatonicMajor
        );
        let iv = m.intervals;
        let score = 2.0 * c.last_highest as u8 as f64 + 0.5 * bright as u8 as f64
            - 0.5 * per8(color + borrowed)
            + (s.key.len() > 1) as u8 as f64
            + fs.is_some_and(|x| x >= 2) as u8 as f64
            + (m.leap_recovery - 0.5)
            - 10.0 * cl
            - 20.0 * float
            - 3.0 * (iv[1] - 0.41).abs()
            - 2.0 * (iv[0] - 0.18).abs()
            - 5.0 * (iv[4] - 0.15).max(0.0)
            - if (-17.0..=-14.0).contains(&rms) {
                0.0
            } else {
                5.0
            };
        let k = &s.key[0];
        // 構成の型: セクション名を構成の記号 (I V Bu D Br C O R A B TA TB Q) + 小節数に縮める
        let form: Vec<String> = s
            .sections
            .iter()
            .map(|x| {
                let n = x.name.split(" (").next().unwrap_or("");
                let n = n.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
                let t = match n {
                    "intro" => "I",
                    "verse" => "V",
                    "build" => "Bu",
                    "drop" | "sabi" => "D",
                    "break" => "Br",
                    "bridge" => "C",
                    "outro" => "O",
                    "synth riff" => "R",
                    "A melo" => "A",
                    "B melo" => "B",
                    "theme A" => "TA",
                    "theme B" => "TB",
                    _ if n.starts_with("quiet") => "Q",
                    _ => n,
                };
                format!("{t}{}", x.bars)
            })
            .collect();
        let secs = s.bars as f64 * 240.0 / s.tempo[0].bpm;
        let cc = chord_colors(s);
        let line = format!(
            "| {:.2} | {} {:?} | {}/{} | {:.1}/{:.1} | {} | {} ({}:{:02}) | {} | {} | {} | {} | {} | {:.2}/{:.2}/{:.2} | {:.2} | {:.2} | {:.3} | {:.3} | {} | {:.1} | {:.1} | {nan} |",
            score,
            k.root.name,
            k.scale,
            cc.dims,
            cc.sus,
            per8(color),
            per8(borrowed),
            s.tempo[0].bpm,
            s.bars,
            secs as u32 / 60,
            secs as u32 % 60,
            form.join(" "),
            modu,
            fs.map_or("-".into(), |x| x.to_string()),
            outro,
            bass,
            iv[0],
            iv[1],
            iv[4],
            m.leap_recovery,
            nonchord,
            float,
            cl,
            if c.last_highest { "○" } else { "×" },
            rms,
            peak,
        );
        (score, line)
    }
    let head = "| 点 | キー | dim/sus (数) | sus・dim/借用 (8 小節あたり) | BPM | 小節 (長さ) | 構成の型 | 転調 | 予兆 (小節前) | アウトロ | ドロップのベース | 同音/2度/6度以上 | 跳躍後の反行 | 非和声音 | 浮いた音 | 半音衝突 | 最後のドロップが最高音 | RMS | peak | NaN |";
    let sep = "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|";
    if let Ok(files) = std::env::var("EX_FILES") {
        println!("| 譜面 |{}\n|---{sep}", &head[1..]);
        for f in files.split(',') {
            let s = Score::from_yaml(&std::fs::read_to_string(f).unwrap()).unwrap();
            println!("| {f} {}", row(&s).1);
        }
        return;
    }
    let n: u64 = std::env::var("EX_SEEDS").map_or(40, |v| v.parse().unwrap());
    /// (点数, シード, 表の行)
    type Ranked = Vec<(f64, u64, String)>;
    let rows: Vec<(Genre, Ranked)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .iter()
            .map(|&g| {
                sc.spawn(move || {
                    let mut v: Vec<_> = (1..=n)
                        .map(|seed| {
                            let (sc, l) = row(&generate(g, seed, &Options::default()));
                            (sc, seed, l)
                        })
                        .collect();
                    v.sort_by(|a, b| b.0.total_cmp(&a.0));
                    (g, v)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (g, v) in rows {
        println!("\n### {g:?}\n\n| seed |{}\n|---{sep}", &head[1..]);
        for (_, seed, l) in v {
            println!("| {seed} {l}");
        }
    }
}

/// セクションごとの密度: 1 小節あたりの鳴っているトラック数 (音量 0・メロディ・変わり目の FX は除く。4/4 拍子の譜面用)
fn section_density(s: &Score) -> Vec<f64> {
    let nb = s.bars as usize;
    let mut layers = vec![0usize; nb];
    let fx = [
        "rev_", "uplift", "impact", "subdrop", "downlift", "orch", "chip_", "riser", "fall",
        "crash",
    ];
    for t in &s.tracks {
        if t.volume <= 0.0
            || MELODY_TRACKS.contains(&t.name.as_str())
            || fx.iter().any(|p| t.name.starts_with(p))
        {
            continue;
        }
        let mut on = vec![false; nb];
        for e in stats::expand(s, &t.name) {
            let a = ((e.beat.max(0.0) / 4.0) as usize).min(nb - 1);
            let b = (((e.beat + e.dur - 1e-3).max(0.0) / 4.0) as usize).min(nb - 1);
            for x in &mut on[a..=b] {
                *x = true;
            }
        }
        for (l, o) in layers.iter_mut().zip(on) {
            *l += o as usize;
        }
    }
    s.sections
        .iter()
        .map(|x| {
            let r = x.at as usize - 1..(x.at + x.bars) as usize - 1;
            layers[r.clone()].iter().sum::<usize>() as f64 / r.len() as f64
        })
        .collect()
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
        for seed in 1..=n {
            let p = plan_for(g, seed, &Options::default());
            let s = generate(g, seed, &Options::default());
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
        for e in ex {
            println!("{e}");
        }
        for (k, v) in &forms {
            println!("  {v:3} {k}");
        }
    }
}

/// エネルギーカーブ (docs/structure.md): ジャンルごとにカーブの型が 4 種以上 (チップは 3 種以上) 出る。
/// 最後の山 (kind: drop の最後) の密度が他の山以上 (差 0.25 トラックまでは同じとみなす) の曲が 9 割以上、
/// フェイクドロップは最後の山より薄い。
/// ギャップはマスター音量のオートメーションで、ドロップの直前の小節に置かれ、次のセクションの頭で元の音量に戻る
#[test]
fn form_energy_curve() {
    let mut bad = vec![];
    for g in GENRES {
        let mut arcs = BTreeSet::new();
        let (mut ok, mut n) = (0, 0);
        for seed in 1..=60 {
            let p = plan_for(g, seed, &Options::default());
            let s = generate(g, seed, &Options::default());
            arcs.insert(format!("{:?}", p.arc));
            let d = section_density(&s);
            let peaks: Vec<usize> = (0..s.sections.len())
                .filter(|&i| s.sections[i].kind == SectionKind::Drop)
                .collect();
            let last = *peaks.last().unwrap();
            n += 1;
            // 0.25 トラックの差 (フィル 1 つ程度) は同じとみなす
            let fine = peaks.iter().all(|&i| d[last] + 0.25 >= d[i]);
            ok += fine as usize;
            if !fine {
                let v: Vec<String> = peaks
                    .iter()
                    .map(|&i| format!("{} {:.2}", s.sections[i].name, d[i]))
                    .collect();
                println!("{g:?} {seed}: {}", v.join(" / "));
            }
            for (i, x) in p.secs.iter().enumerate() {
                match x.var {
                    form::Var::Fake if d[i] >= d[last] => bad.push(format!(
                        "{g:?} {seed}: {} {:.1} >= {:.1}",
                        s.sections[i].name, d[i], d[last]
                    )),
                    form::Var::Gap(_) => {
                        let next = &p.secs[i + 1];
                        assert!(matches!(next.part, Drop | ThemeA | ThemeB), "{g:?} {seed}");
                        let at = |c: &Placement| c.at.bar;
                        assert!(
                            s.master
                                .clips
                                .iter()
                                .any(|c| at(c) == x.end() - 1
                                    && c.param.as_deref() == Some("volume")),
                            "{g:?} {seed}: ギャップが無い"
                        );
                        // DJ の繋ぎ区間に掛からない: B として重なる最初の 16 小節 (イントロ + 続き) と、A として重なる
                        // アウトロとその前の 8 小節 (ロングミックス 16 小節・エコー系の 1 小節前) より外
                        let outro = p.secs.last().unwrap().at;
                        let bar = x.end() - 1;
                        assert!(
                            bar > 16 && bar + 8 < outro,
                            "{g:?} {seed}: ギャップが繋ぎの区間 ({bar} 小節、アウトロ {outro})"
                        );
                    }
                    _ => {}
                }
            }
        }
        let need = if g == Genre::Chiptune { 3 } else { 4 };
        assert!(arcs.len() >= need, "{g:?}: {arcs:?}");
        assert!(ok * 10 >= n * 9, "{g:?}: 最後の山が最も厚い {ok}/{n}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーロビートの形の集計: ハットの基本形・ベースのパターン・リフの音価・リードの音色
#[derive(Default)]
struct EuroShape {
    /// サビ・リフの拍のうち、ハットが 16 分の 1・2 つ目、オープンが 3 つ目、4 つ目が休みの拍の割合
    hat_basic: f64,
    /// ベースが鳴る小節のパターン別の割合
    bass: BTreeMap<String, f64>,
    /// リフ (lead のシンセリフ区間) の音価別の音数の割合
    riff_len: BTreeMap<String, f64>,
    /// リード (lead トラック) の音色別の曲数
    lead: BTreeMap<String, usize>,
    /// サビ (lead) の 16 分音符の割合 (歌メロ相当は 16 分主体にしない)
    sabi16: f64,
}

fn euro_shape(seeds: &[u64]) -> EuroShape {
    use crate::score::Instrument;
    let mut r = EuroShape::default();
    let (mut beats, mut basic) = (0usize, 0usize);
    let (mut sabi_n, mut sabi16, mut riff_n) = (0usize, 0usize, 0usize);
    for &seed in seeds {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let hat = stats::expand(&s, "hat");
        let ohat = stats::expand(&s, "ohat");
        let lead = stats::expand(&s, "lead");
        let at_beat = |v: &[stats::Ev], b: f64| -> Vec<f64> {
            v.iter()
                .filter(|e| e.beat >= b - 1e-6 && e.beat < b + 1.0 - 1e-6)
                .map(|e| ((e.beat - b) * 4.0).round())
                .collect()
        };
        for sec in &s.sections {
            let riff = sec.name.starts_with("synth riff");
            let sabi = sec.name.starts_with("sabi");
            if !riff && !sabi {
                continue;
            }
            let b0 = (sec.at - 1) as f64 * 4.0;
            let b1 = b0 + sec.bars as f64 * 4.0;
            for k in 0..sec.bars * 4 {
                let b = b0 + k as f64;
                let (h, o) = (at_beat(&hat, b), at_beat(&ohat, b));
                if h.is_empty() && o.is_empty() {
                    continue; // キメ
                }
                beats += 1;
                basic += (h == [0.0, 1.0] && o == [2.0]) as usize;
            }
            for e in lead.iter().filter(|e| e.beat >= b0 && e.beat < b1) {
                let q = (e.dur * 4.0).round() as i32;
                if riff {
                    riff_n += 1;
                    let k = match q {
                        1 => "16 分",
                        2 => "8 分",
                        3 => "付点 8 分",
                        4 => "4 分",
                        _ => "それより長い",
                    };
                    *r.riff_len.entry(k.into()).or_default() += 1.0;
                } else {
                    sabi_n += 1;
                    sabi16 += (q == 1) as usize;
                }
            }
        }
        let t = s.tracks.iter().find(|t| t.name == "bass").unwrap();
        for p in t.clips.iter().filter(|p| p.param.is_none()) {
            if p.clip.starts_with("fill_") {
                continue;
            }
            let name = p.clip.strip_suffix("_f").unwrap_or(&p.clip).to_string();
            *r.bass.entry(name).or_default() += p.loops as f64 * s.clips[&p.clip].body_len() / 4.0;
        }
        let l = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        let name = match &l.inst {
            Instrument::Synth(p) => p.preset.map_or("(なし)".into(), |x| format!("{x:?}")),
            _ => "?".into(),
        };
        *r.lead.entry(name).or_default() += 1;
    }
    r.hat_basic = basic as f64 / beats.max(1) as f64;
    let tb: f64 = r.bass.values().sum();
    r.bass.values_mut().for_each(|v| *v /= tb);
    r.riff_len
        .values_mut()
        .for_each(|v| *v /= riff_n.max(1) as f64);
    r.sabi16 = sabi16 as f64 / sabi_n.max(1) as f64;
    r
}

/// `cargo test --release -- --ignored euro_report --nocapture`
#[test]
#[ignore]
fn euro_report() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..120).collect();
    let r = euro_shape(&seeds);
    let pct = |m: &BTreeMap<String, f64>| {
        let mut v: Vec<_> = m.iter().collect();
        v.sort_by(|a, b| b.1.total_cmp(a.1));
        v.iter()
            .map(|(k, x)| format!("{k} {:.0}%", *x * 100.0))
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!(
        "ハットの基本形 (サビ・リフの拍): {:.0}%",
        r.hat_basic * 100.0
    );
    println!("ベース: {}", pct(&r.bass));
    println!("リフの音価: {}", pct(&r.riff_len));
    println!("サビの 16 分: {:.0}%", r.sabi16 * 100.0);
    println!("リード: {:?}", r.lead);
}

/// ユーロビートの形 (25 曲): サビ・リフのハットは C C O - の基本形、ベースは裏打ちが主でオクターブ系も残る、
/// リフは 16 分主体でサビ (歌メロ相当) は 16 分主体にしない、リードは既定の歪んだ supersaw が多数で他も使う
#[test]
fn eurobeat_shape() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..120).collect();
    let r = euro_shape(&seeds);
    let b = |k: &str| r.bass.get(k).copied().unwrap_or(0.0);
    let hyper = r.lead.get("EuroHyperSaw").copied().unwrap_or(0);
    let others = seeds.len() - hyper;
    let checks = [
        ("ハットの基本形", r.hat_basic >= 0.9),
        ("裏打ちベース", b("bass_off") >= 0.5),
        (
            "オクターブ系のベース",
            b("bass_oct") > 0.0 && b("bass_gallop") > 0.0 && b("bass_oct16") > 0.0,
        ),
        (
            "リフの 16 分",
            r.riff_len.get("16 分").copied().unwrap_or(0.0) >= 0.75,
        ),
        ("サビの 16 分", r.sabi16 <= 0.2),
        ("新リードの使用率", hyper * 2 > seeds.len() && others >= 3),
    ];
    let bad: Vec<_> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(
        bad.is_empty(),
        "{bad:?}: hat {:.2} bass {:?} riff {:?} sabi16 {:.2} lead {:?}",
        r.hat_basic,
        r.bass,
        r.riff_len,
        r.sabi16,
        r.lead
    );
}

/// トラックを決まったフレーズ (TIMBRE_PARTS) でソロ描画した RMS (dBFS)。トラックの音量は残し、サイドチェインは外す
fn solo_rms(s: &Score, track: &str) -> Option<f64> {
    let &(_, text, follow, octave) = TIMBRE_PARTS.iter().find(|p| p.0 == track)?;
    let mut t = s.tracks.iter().find(|t| t.name == track)?.clone();
    t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
    t.pan = 0.0;
    t.clips = vec![Placement {
        clip: "c".into(),
        at: Pos::START,
        loops: 1,
        transpose: 0,
        octave,
        follow,
        param: None,
    }];
    let mut x = s.clone();
    x.bars = 3;
    x.tempo = vec![TempoChange {
        at: Pos::START,
        bpm: 145.0,
    }];
    x.key.truncate(1);
    x.chords = vec![ChordProg {
        at: 1,
        prog: ChordBars::parse("1 | 6 | 1").unwrap(),
    }];
    x.sections.clear();
    x.clips = BTreeMap::from([(
        "c".to_string(),
        Clip {
            pickup: 0.0,
            notes: Some(NoteSeq::parse(text).unwrap()),
            env: None,
            curve: Curve::Lin,
        },
    )]);
    x.tracks = vec![t];
    x.master.fx.clear();
    x.master.clips.clear();
    x.master.volume = 1.0;
    let pcm = crate::render(&x).unwrap().pcm;
    // 鳴っている 2 小節の RMS
    let n = (2.0 * 4.0 * 60.0 / 145.0 * 48000.0) as usize * 2;
    Some(rms_db(&pcm[..n.min(pcm.len())]))
}

/// keys / lead2 / vox はジャンルごとに別の音源 (同一音源を共有するジャンルの組が 0) で、音量は音色を変えていない
/// ジャンル (keys: トランス、lead2: EDM、vox: ユーロビート) の同じパートと ±6 dB 以内。vox はダンス系を元から
/// ユーロビートより 3 dB 小さく (0.12 / 0.17) しているので、その差を引いた値と比べる
#[test]
fn melody_parts_per_genre() {
    let mut bad = vec![];
    let dance_vox = 20.0 * (0.12f64 / 0.17).log10();
    for (part, reference, offset) in [
        ("keys", Genre::Trance, 0.0),
        ("lead2", Genre::Edm, 0.0),
        ("vox", Genre::Eurobeat, dance_vox),
    ] {
        let mut insts: Vec<(Genre, BTreeSet<String>)> = vec![];
        let mut rms: Vec<(Genre, f64)> = vec![];
        for g in GENRES {
            let mut set = BTreeSet::new();
            for seed in SEEDS {
                let s = generate(g, seed, &Options::default());
                if let Some(t) = s.tracks.iter().find(|t| t.name == part) {
                    set.insert(format!("{:?}", t.inst));
                    if rms.iter().all(|r| r.0 != g) {
                        rms.push((g, solo_rms(&s, part).unwrap()));
                    }
                }
            }
            insts.push((g, set));
        }
        for i in 0..insts.len() {
            for j in i + 1..insts.len() {
                if !insts[i].1.is_disjoint(&insts[j].1) {
                    bad.push(format!(
                        "{part}: {:?} と {:?} が同じ音源",
                        insts[i].0, insts[j].0
                    ));
                }
            }
        }
        let r0 = rms.iter().find(|r| r.0 == reference).unwrap().1;
        println!("{part}: {rms:.1?}");
        for (g, r) in &rms {
            let want = if *g == reference { r0 } else { r0 + offset };
            if (r - want).abs() > 6.0 {
                bad.push(format!(
                    "{part}: {g:?} {r:.1} dB ({reference:?} {r0:.1} dB)"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 追加したプリセット (euro_hyper_saw / euro_piano) を単体で描画: 無音でない・クリップしない・NaN なし・
/// 同じ役割の既存の音色と ±6 dB 以内
#[test]
fn euro_presets_sane() {
    let mut bad = vec![];
    let one = |preset: &str| {
        render_one(
            &format!("{{type: synth, preset: {preset}}}"),
            "{ notes: \"1:16 3 5 8 5 3 1 3 5:8 3 1:4 | [1 3 5]:1\" }",
            "1",
            "none",
            3,
        )
        .pcm
    };
    for (p, base) in [("euro_hyper_saw", "supersaw"), ("euro_piano", "fm_epiano")] {
        let x = one(p);
        let (r, rb) = (rms_db(&x), rms_db(&one(base)));
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        println!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2}");
        if !x.iter().all(|v| v.is_finite()) || r < -45.0 || peak > 0.88 || (r - rb).abs() > 6.0 {
            bad.push(format!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// チップチューンの PWM のプリセット: NaN なし・既存の chip 系と ±6 dB・ブロックサイズ非依存・幅の変化でクリックが
/// 出ない (隣り合うサンプルの差の最大が、幅を変えないパルス (chip_square) の 1.1 倍以内)
#[test]
fn chip_pwm_presets() {
    let mut bad = vec![];
    let clip = "{ notes: \"1:16 3 5 8 5 3 1 3 5:8 3 1:4 | 1:2. 5:4\" }";
    let yaml = |preset: &str| {
        format!(
            "title: t\ngenre: chiptune\nbars: 3\ntempo: [{{at: 1, bpm: 145}}]\nkey: [{{at: 1, root: A3, scale: minor}}]\nclips:\n  c: {clip}\ntracks:\n  - name: p\n    volume: 0.25\n    inst: {{type: synth, preset: {preset}}}\n    clips: [{{clip: c, at: 1}}]\nmaster: {{volume: 1.0}}\n"
        )
    };
    let jump = |x: &[f32]| {
        x.chunks(2)
            .map(|f| f[0])
            .collect::<Vec<_>>()
            .windows(2)
            .fold(0f32, |m, w| m.max((w[1] - w[0]).abs()))
    };
    let square = crate::render(&Score::from_yaml(&yaml("chip_square")).unwrap())
        .unwrap()
        .pcm;
    for (p, base) in [
        ("chip_pwm_lead", "chip_lead"),
        ("chip_pwm_sweep", "chip_pulse12"),
        ("chip_duty_cycle", "chip_square"),
    ] {
        let s = Score::from_yaml(&yaml(p)).unwrap();
        let x = crate::render(&s).unwrap().pcm;
        let xb = crate::render(&Score::from_yaml(&yaml(base)).unwrap())
            .unwrap()
            .pcm;
        let (r, rb) = (rms_db(&x), rms_db(&xb));
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        println!(
            "{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2} 最大の段差 {:.3} (chip_square {:.3})",
            jump(&x),
            jump(&square)
        );
        if !x.iter().all(|v| v.is_finite()) || peak > 0.88 || (r - rb).abs() > 6.0 {
            bad.push(format!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2}"));
        }
        if jump(&x) > jump(&square) * 1.1 {
            bad.push(format!("{p}: クリック {:.3}", jump(&x)));
        }
        let mut rr = crate::render::Renderer::new(&s).unwrap();
        let mut y = vec![];
        let mut buf = vec![0.0; 2 * 77];
        while let n @ 1.. = rr.render_block(&mut buf) {
            y.extend_from_slice(&buf[..n * 2]);
        }
        if x != y {
            bad.push(format!("{p}: ブロックサイズで結果が変わった"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// チップチューンの作曲で PWM の変種を使う割合 (25 曲): リード・アルペジオ・Pulse2 のそれぞれで PWM 版も従来の音色も使う
#[test]
fn chip_pwm_usage() {
    use crate::score::Instrument;
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..120).collect();
    let mut count: BTreeMap<(&str, String), usize> = BTreeMap::new();
    for &seed in &seeds {
        let s = generate(Genre::Chiptune, seed, &Options::default());
        for name in ["lead", "arp", "pulse2"] {
            if let Some(Instrument::Synth(p)) =
                s.tracks.iter().find(|t| t.name == name).map(|t| &t.inst)
            {
                *count
                    .entry((name, format!("{:?}", p.preset.unwrap())))
                    .or_default() += 1;
            }
        }
    }
    println!("{count:?}");
    let n = |t: &str, p: &str| count.get(&(t, p.to_string())).copied().unwrap_or(0);
    let total = seeds.len();
    for (t, pwm, old) in [
        ("lead", "ChipPwmLead", "ChipLead"),
        ("arp", "ChipPwmSweep", "ChipPulse12"),
        ("pulse2", "ChipDutyCycle", "ChipSquare"),
    ] {
        assert!(
            n(t, pwm) * 5 >= total && n(t, old) * 5 >= total,
            "{t}: {pwm} {} / {old} {}",
            n(t, pwm),
            n(t, old)
        );
    }
}

/// 配置した track の param のオートメーションの、`bar` 小節目の頭から始まる env の (最初の値, 最後の値)
fn auto_at(s: &Score, track: &str, param: &str, bar: u32) -> Option<(f32, f32)> {
    let t = s.tracks.iter().find(|t| t.name == track)?;
    let p = t
        .clips
        .iter()
        .find(|c| c.param.as_deref() == Some(param) && c.at == Pos::bar(bar))?;
    let env = s.clips[&p.clip].env.as_ref()?;
    Some((env.0.first()?.1, env.0.last()?.1))
}

/// トランスのブレイク明けのビルド: 多くはキックがハイパス (+ 音量) でフェードインし、次のセクションの頭で元の
/// ハイパス・音量・ダッキングの深さに戻る。ハウス・EDM には入れない。
/// `--nocapture` で型の数と、フェードした曲の描画の RMS を出す
#[test]
fn trance_kick_fade() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..120).collect();
    let (mut builds, mut faded, mut with_vol) = (0, 0, 0);
    let mut bad = vec![];
    let mut sample = None;
    for &seed in &seeds {
        let s = generate(Genre::Trance, seed, &Options::default());
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        let hp0 = kick
            .fx
            .iter()
            .find_map(|f| match f {
                crate::fx::FxSpec::Eq(q) => Some(q.hp),
                _ => None,
            })
            .unwrap();
        for w in s.sections.windows(2) {
            if !(w[0].name.starts_with("break") && w[1].name.starts_with("build")) {
                continue;
            }
            builds += 1;
            let (a, e) = (w[1].at, w[1].at + w[1].bars);
            let Some((from, to)) = auto_at(&s, "kick", "fx.eq.hp", a) else {
                continue;
            };
            faded += 1;
            sample.get_or_insert(seed);
            if from < 300.0 || (to - hp0).abs() > 1e-3 {
                bad.push(format!("{seed}: ハイパス {from} → {to}"));
            }
            if auto_at(&s, "kick", "fx.eq.hp", e) != Some((hp0, hp0)) {
                bad.push(format!("{seed}: {e} 小節目でハイパスが戻らない"));
            }
            if auto_at(&s, "kick", "volume", a).is_some() {
                with_vol += 1;
                if auto_at(&s, "kick", "volume", e) != Some((kick.volume, kick.volume)) {
                    bad.push(format!("{seed}: {e} 小節目で音量が戻らない"));
                }
            }
            if let Some(pad) = s.tracks.iter().find(|t| t.name == "pad") {
                let d = pad.fx.iter().find_map(|f| match f {
                    crate::fx::FxSpec::Duck(d) => Some(d.depth),
                    _ => None,
                });
                if let Some(d) = d
                    && auto_at(&s, "pad", "fx.duck.depth", e).map(|x| x.1) != Some(d)
                {
                    bad.push(format!("{seed}: パッドのダッキングが戻らない"));
                }
            }
        }
    }
    println!("ブレイク明けのビルド {builds}、フェード {faded} (音量も {with_vol})");
    if builds == 0 || faded * 10 < builds * 6 || faded == builds {
        bad.push(format!("フェードの割合 {faded}/{builds}"));
    }
    for g in [Genre::House, Genre::Edm] {
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let k = s.tracks.iter().find(|t| t.name == "kick").unwrap();
            if k.clips
                .iter()
                .any(|c| c.param.as_deref() == Some("fx.eq.hp"))
            {
                bad.push(format!("{g:?} {seed}: キックのフェードがある"));
            }
        }
    }
    // フェードした曲を描画: NaN なし・RMS -17〜-14 dBFS
    let s = generate(Genre::Trance, sample.unwrap(), &Options::default());
    let pcm = crate::render(&s).unwrap().pcm;
    // キックだけの小節ごとの RMS (ビルドの頭 → 終わり → ドロップ)
    let mut k = s.clone();
    k.tracks.retain(|t| t.name == "kick");
    let r = crate::render(&k).unwrap();
    let w = s
        .sections
        .windows(2)
        .find(|w| {
            w[0].name.starts_with("break")
                && w[1].name.starts_with("build")
                && auto_at(&s, "kick", "fx.eq.hp", w[1].at).is_some()
        })
        .unwrap();
    let bar_rms = |bar: u32| {
        let (a, b) = (r.meta.bars[bar as usize - 1], r.meta.bars[bar as usize]);
        rms_db(&r.pcm[a as usize * 2..b as usize * 2])
    };
    let (a, e) = (w[1].at, w[1].at + w[1].bars);
    println!(
        "キックの RMS: ビルド 1 小節目 {:.1} / {} 小節目 {:.1} / 最後の 1 つ前 {:.1} / ドロップ頭 {:.1} dB",
        bar_rms(a),
        a + w[1].bars / 2,
        bar_rms(a + w[1].bars / 2),
        bar_rms(e - 2),
        bar_rms(e)
    );
    let r = rms_db(&pcm);
    println!("seed {}: RMS {r:.1} dBFS", sample.unwrap());
    if !pcm.iter().all(|v| v.is_finite()) || !(-17.0..=-14.0).contains(&r) {
        bad.push(format!("RMS {r:.1}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 1 曲の「暗さ・奇抜さ」の指標 (docs/metrics.md)。`mood_report` と `mood_limits` で使う
struct Mood {
    minor: bool,
    bars: u32,
    secs: f64,
    cc: ChordColors,
    sus_out: usize,
    mods: usize,
    method: Option<&'static str>,
    m: MelodyStats,
    nct: Nct,
    clash: f64,
    last_highest: bool,
    form: String,
    off_grid: usize,
    /// 展開の直前 (4 つ打ちのセクションの最後の小節) の数と、そのうちキックのリズムが変わる数
    accents: (usize, usize),
}

fn mood(g: Genre, seed: u64) -> Mood {
    let p = plan_for(g, seed, &Options::default());
    let s = generate(g, seed, &Options::default());
    let acc: BTreeSet<u32> =
        s.tracks
            .iter()
            .find(|t| t.name == "kick")
            .map_or(BTreeSet::new(), |t| {
                t.clips
                    .iter()
                    .filter(|c| c.clip.starts_with("acc_"))
                    .map(|c| c.at.bar)
                    .collect()
            });
    let mut accents = (0, 0);
    for w in s.sections.windows(2) {
        let four = matches!(w[0].kind, SectionKind::Verse | SectionKind::Drop)
            && !w[0].name.starts_with("quiet");
        if four && w[1].kind != SectionKind::Outro {
            accents.0 += 1;
            accents.1 += acc.contains(&(w[0].at + w[0].bars - 1)) as usize;
        }
    }
    let form: Vec<String> = p
        .secs
        .iter()
        .map(|x| format!("{:?}{}", x.part, x.bars))
        .collect();
    Mood {
        minor: s.key[0].scale.semis(2) == 3,
        bars: s.bars,
        secs: s.bars as f64 * 240.0 / s.tempo[0].bpm,
        cc: chord_colors(&s),
        sus_out: sus_places(&s)[4],
        mods: s.key.len() - 1,
        method: p.mod_method.map(|m| m.label()),
        m: analyze(&s),
        nct: nct(&s),
        clash: clashes(&s).rate(),
        last_highest: climax(&s).last_highest,
        form: form.join(" "),
        off_grid: s
            .sections
            .iter()
            .filter(|x| ![8, 16, 32].contains(&x.bars))
            .count(),
        accents,
    }
}

fn moods(n: u64) -> Vec<(Genre, Vec<Mood>)> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .iter()
            .map(|&g| sc.spawn(move || (g, (1..=n).map(|s| mood(g, s)).collect::<Vec<_>>())))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

fn mood_sum(v: &[Mood], f: impl Fn(&Mood) -> f64) -> f64 {
    v.iter().map(f).sum()
}

fn mood_avg(v: &[Mood], f: impl Fn(&Mood) -> f64) -> f64 {
    mood_sum(v, f) / v.len() as f64
}

/// 8 小節あたりの数
fn per8(v: &[Mood], f: impl Fn(&Mood) -> usize) -> f64 {
    mood_sum(v, |x| f(x) as f64) * 8.0 / mood_sum(v, |x| x.bars as f64)
}

/// 「暗さ・奇抜さ」の指標をジャンルごとに 1 つの表にする (docs/metrics.md。
/// `cargo test --release -- --ignored mood_report --nocapture`、シード数は MOOD_SEEDS (既定 100、1 秒程度))
#[test]
#[ignore]
fn mood_report() {
    let n: u64 = std::env::var("MOOD_SEEDS").map_or(100, |v| v.parse().unwrap());
    let cols = moods(n);
    type Row = (&'static str, fn(&[Mood]) -> String);
    fn pct(v: &[Mood], f: impl Fn(&Mood) -> bool) -> String {
        format!(
            "{:.0}%",
            100.0 * v.iter().filter(|x| f(x)).count() as f64 / v.len() as f64
        )
    }
    /// 1 曲あたり / 8 小節あたり
    fn per(v: &[Mood], f: impl Fn(&Mood) -> usize + Copy) -> String {
        format!("{:.2} / {:.2}", mood_avg(v, |x| f(x) as f64), per8(v, f))
    }
    let rows: [Row; 25] = [
        ("短調の曲", |v| pct(v, |x| x.minor)),
        ("非ダイアトニック和音の割合", |v| {
            format!(
                "{:.3}",
                mood_sum(v, |x| x.cc.chromatic as f64) / mood_sum(v, |x| x.cc.chords as f64)
            )
        }),
        ("dim (1 曲 / 8 小節)", |v| per(v, |x| x.cc.dims)),
        ("sus (1 曲 / 8 小節)", |v| per(v, |x| x.cc.sus)),
        ("借用・変化和音 (1 曲 / 8 小節)", |v| {
            per(v, |x| x.cc.chromatic - x.cc.secondary - x.cc.major_v)
        }),
        (
            "セカンダリードミナント (1 曲 / 8 小節)",
            |v| per(v, |x| x.cc.secondary),
        ),
        (
            "短調の V (長三和音・属七。1 曲 / 8 小節)",
            |v| per(v, |x| x.cc.major_v),
        ),
        ("場所外の dim / sus (1 曲)", |v| {
            format!(
                "{:.2} / {:.2}",
                mood_avg(v, |x| x.cc.dims_misplaced as f64),
                mood_avg(v, |x| x.sus_out as f64)
            )
        }),
        ("sus が続く最長 (小節)", |v| {
            v.iter().map(|x| x.cc.sus_run).max().unwrap().to_string()
        }),
        ("転調 (回/曲)", |v| {
            format!("{:.2}", mood_avg(v, |x| x.mods as f64))
        }),
        ("転調の手法", |v| {
            let mut c: BTreeMap<&str, usize> = BTreeMap::new();
            for m in v.iter().filter_map(|x| x.method) {
                *c.entry(m).or_default() += 1;
            }
            c.iter()
                .map(|(k, n)| format!("{k} {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        }),
        ("メロディの半音進行", |v| {
            format!("{:.3}", mood_avg(v, |x| x.m.semitone))
        }),
        ("メロディの増音程", |v| {
            format!("{:.3}", mood_avg(v, |x| x.m.augmented))
        }),
        ("メロディの跳躍 (4 度以上 / 6 度以上)", |v| {
            format!(
                "{:.2} / {:.2}",
                mood_avg(v, |x| x.m.intervals[3] + x.m.intervals[4]),
                mood_avg(v, |x| x.m.intervals[4])
            )
        }),
        ("メロディの 2 度 / 音階の連続", |v| {
            format!(
                "{:.2} / {:.2}",
                mood_avg(v, |x| x.m.intervals[1]),
                mood_avg(v, |x| x.m.scale_run_ratio)
            )
        }),
        ("浮いた音", |v| {
            format!(
                "{:.4}",
                mood_sum(v, |x| x.nct.floating as f64) / mood_sum(v, |x| x.nct.total() as f64)
            )
        }),
        ("半音の衝突", |v| {
            format!("{:.4}", mood_avg(v, |x| x.clash))
        }),
        ("最後のドロップが最高音", |v| {
            pct(v, |x| x.last_highest)
        }),
        ("最高音の位置 (フレーズ内)", |v| {
            format!("{:.2}", mood_avg(v, |x| x.m.climax_pos))
        }),
        ("アウフタクト (回/曲) / 4 小節頭", |v| {
            format!(
                "{:.1} / {:.2}",
                mood_avg(v, |x| x.m.pickup_count as f64),
                mood_avg(v, |x| x.m.inner_pickup_ratio)
            )
        }),
        ("曲の長さ (平均 / 最短〜最長)", |v| {
            let mmss = |t: f64| format!("{}:{:02}", t as u32 / 60, t as u32 % 60);
            let (lo, hi) = v
                .iter()
                .fold((f64::MAX, 0f64), |(a, b), x| (a.min(x.secs), b.max(x.secs)));
            format!(
                "{} / {}〜{}",
                mmss(mood_avg(v, |x| x.secs)),
                mmss(lo),
                mmss(hi)
            )
        }),
        ("構成の型 (種類 / 最多の型の割合)", |v| {
            let mut c: BTreeMap<&str, usize> = BTreeMap::new();
            for x in v {
                *c.entry(&x.form).or_default() += 1;
            }
            format!(
                "{} / {:.0}%",
                c.len(),
                100.0 * *c.values().max().unwrap() as f64 / v.len() as f64
            )
        }),
        ("8 / 16 / 32 小節以外のセクション", |v| {
            v.iter().map(|x| x.off_grid).sum::<usize>().to_string()
        }),
        ("展開直前のリズム変化", |v| {
            format!(
                "{:.2}",
                mood_sum(v, |x| x.accents.1 as f64) / mood_sum(v, |x| x.accents.0 as f64)
            )
        }),
        ("曲数", |v| v.len().to_string()),
    ];
    let head: Vec<String> = cols.iter().map(|c| format!("{:?}", c.0)).collect();
    println!("| 指標 | {} |", head.join(" | "));
    println!("|---|{}", "---|".repeat(cols.len()));
    for (name, f) in rows {
        let v: Vec<String> = cols.iter().map(|c| f(&c.1)).collect();
        println!("| {name} | {} |", v.join(" | "));
    }
}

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
            .filter(|&s| plan_for(g, s, &Options::default()).scale.semis(2) == 3)
            .count() as f64
            / n as f64;
        let hi = match g {
            Genre::Trance => 0.9,
            Genre::Eurobeat => 0.8,
            Genre::Chiptune => 0.32,
            _ => 0.55,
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
        if let Some(x) = v.iter().position(|x| x.mods > 1) {
            bad.push(format!("{g:?} {}: 転調 {} 回", x + 1, v[x].mods));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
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
        (GENRES[(z >> 33) as usize % 5], z >> 40)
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

/// 重ねない繋ぎのキー: 余韻が残る繋ぎ (Link::Tail) の余韻 (2 小節) は次の曲のセットアップ (和声無し、ベースは後半 4 小節から)
/// の上に乗るので、余韻の小節と次の曲の最初の 2 小節の半音の組は 0。キーは前の曲に合わせない (主音の差が 10 通り以上)
#[test]
fn tail_link_avoids_semitone_clash() {
    let mut z = 99u64;
    let mut next = || {
        z = z
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (GENRES[(z >> 33) as usize % 5], z >> 40)
    };
    for link in [Link::Tail, Link::Clean] {
        let (mut total, mut diffs) = (0, BTreeSet::new());
        for _ in 0..60 {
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
            total += rubs(after.tail, m[0]) + rubs(after.tail, m[1]);
            diffs.insert((b.key[0].root.midi - a.key.last().unwrap().root.midi).rem_euclid(12));
        }
        assert!(diffs.len() >= 10, "{link:?}: {diffs:?}");
        // 切る種類 (Clean) は B のセットアップを飛ばして入るので、余韻と重なるのは Tail だけ
        if link == Link::Tail {
            assert_eq!(total, 0, "{link:?}");
        }
    }
}

/// 連続再生の 1000 曲の曲名と、その集計 (曲名の重複率、最頻の単語の割合、レース系の単語を含む割合、型の数)
fn title_stats(n: usize) -> (Vec<String>, f64, (String, f64), f64) {
    use std::collections::BTreeMap;
    let mut next = endless(2026);
    let titles: Vec<String> = (0..n).map(|_| next(&[], None, None).title).collect();
    let uniq: BTreeSet<&String> = titles.iter().collect();
    let dup = 1.0 - uniq.len() as f64 / n as f64;
    let mut words: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0;
    for t in &titles {
        for w in title::words(t) {
            *words.entry(w).or_default() += 1;
            total += 1;
        }
    }
    let top = words.iter().max_by_key(|x| x.1).unwrap();
    let top = (top.0.clone(), *top.1 as f64 / total as f64);
    // レース系: レースのテーマにしか無い単語
    let of = |race: bool| -> BTreeSet<String> {
        title::vocab()
            .iter()
            .filter(|w| (w.theme == "race") == race)
            .flat_map(|w| title::words(w.text))
            .collect()
    };
    let others = of(false);
    let race: BTreeSet<String> = of(true)
        .into_iter()
        .filter(|w| !others.contains(w))
        .collect();
    let race = titles
        .iter()
        .filter(|t| title::words(t).iter().any(|w| race.contains(w)))
        .count() as f64
        / n as f64;
    (titles, dup, top, race)
}

/// 曲名 (1000 曲の連続再生): 重複 5% 以下、最頻の単語が全単語の 2% 以下、レース系の単語を含む曲名 15% 以下、
/// 直近 4 曲と単語が被らない、実在の作品名・不適切な語が無い。同じシードなら同じ曲名 (`--title` は優先)
#[test]
fn title_variety() {
    let (titles, dup, top, race) = title_stats(1000);
    println!("重複 {dup:.3} 最頻の単語 {top:?} レース系 {race:.3}");
    assert!(dup <= 0.05, "{dup}");
    assert!(top.1 <= 0.02, "{top:?}");
    assert!(race <= 0.15, "{race}");
    for (i, t) in titles.iter().enumerate() {
        let ws = title::words(t);
        for p in &titles[i.saturating_sub(4)..i] {
            assert!(!title::words(p).iter().any(|w| ws.contains(w)), "{p} / {t}");
        }
        let lower = t.to_ascii_lowercase();
        const BAD: &[&str] = &[
            "kill", "blood", "death", "dead", "gun", "war", "hell", "drug", "sex", "nazi", "hate",
            "slave", "terror", "bomb", "murder", "suicide", "demon", "satan", "drunk", "weed",
            "porn", "gore",
        ];
        // 不適切な語は単語の一致 (warm の war などを誤検出しない)、作品名は部分一致
        assert!(
            !ws.iter()
                .any(|w| BAD.iter().any(|b| w.trim_end_matches('s') == *b))
                && !title::BLOCKED.iter().any(|b| lower.contains(b)),
            "{t}"
        );
    }
    let a = generate(Genre::House, 5, &Options::default()).title;
    assert_eq!(a, generate(Genre::House, 5, &Options::default()).title);
    let opts = Options {
        title: Some("Fixed".into()),
        ..Options::default()
    };
    assert_eq!(generate(Genre::House, 5, &opts).title, "Fixed");
}

const TITLE_GENRES: [Genre; 5] = [
    Genre::House,
    Genre::Trance,
    Genre::Edm,
    Genre::Eurobeat,
    Genre::Chiptune,
];

/// 曲名と曲の明暗: 長調の曲の曲名に暗い語が無く、短調の曲の曲名に明るい語が無い。勢いのある曲に穏やかな語、
/// 穏やかな曲に勢いのある語も無い。曲名は曲の中身を変えない (曲名を固定しても曲は同じ)
#[test]
fn title_matches_mood() {
    let (mut major, mut minor) = (0, 0);
    for g in TITLE_GENRES {
        for seed in 0..40 {
            let s = generate(g, seed, &Options::default());
            let (t, parts) = title::make_parts(&s, &[], &[]);
            assert_eq!(t, s.title);
            let feel = title::Feel::of(&s);
            let sc = s.key[0].scale;
            for w in &parts {
                match sc {
                    Scale::Major => assert!(w.mood >= 0, "{g:?} {seed} {sc:?} {t}"),
                    Scale::Minor => assert!(w.mood <= 0, "{g:?} {seed} {sc:?} {t}"),
                    _ => {}
                }
                assert!(
                    w.energy as i32 * feel.energy >= 0,
                    "{g:?} {seed} {feel:?} {t}"
                );
            }
            major += (sc == Scale::Major) as usize;
            minor += (sc == Scale::Minor) as usize;
            if seed % 10 == 0 {
                let opts = Options {
                    title: Some("Fixed".into()),
                    ..Options::default()
                };
                let mut f = generate(g, seed, &opts);
                f.title = s.title.clone();
                assert!(f == s, "{g:?} {seed}");
            }
        }
    }
    assert!(major >= 40 && minor >= 40, "{major} {minor}");
}

/// 曲名の例と分布 (`cargo test --release -- --ignored title_report --nocapture`、曲数は TITLE_SONGS (既定 1000)、
/// 表示する数は TITLE_SHOW (既定 30))。続けてジャンル × 明暗ごとに TITLE_EACH (既定 20) 曲の曲名をキー・BPM 付きで出す
#[test]
#[ignore]
fn title_report() {
    let n = std::env::var("TITLE_SONGS").map_or(1000, |v| v.parse().unwrap());
    let (titles, dup, top, race) = title_stats(n);
    println!("重複 {dup:.3} 最頻の単語 {top:?} レース系 {race:.3}");
    let k = std::env::var("TITLE_SHOW").map_or(30, |v| v.parse().unwrap());
    for t in titles.iter().take(k) {
        println!("  {t}");
    }
    // ジャンルごとのテーマの割合 (曲名の最後の語のテーマ)
    for g in TITLE_GENRES {
        let mut th: std::collections::BTreeMap<&str, usize> = Default::default();
        for seed in 0..200 {
            let s = generate(g, seed, &Options::default());
            let (_, parts) = title::make_parts(&s, &[], &[]);
            *th.entry(parts.last().unwrap().theme).or_default() += 1;
        }
        println!("{g:?} {th:?}");
    }
    let each = std::env::var("TITLE_EACH").map_or(20, |v| v.parse().unwrap());
    for g in TITLE_GENRES {
        for bright in [true, false] {
            println!("{g:?} {}", if bright { "明" } else { "暗" });
            let mut got = 0;
            for seed in 0.. {
                if got == each {
                    break;
                }
                let s = generate(g, seed, &Options::default());
                let feel = title::Feel::of(&s);
                if (feel.bright > 0) != bright || feel.bright == 0 {
                    continue;
                }
                got += 1;
                let key = &s.key[0];
                println!(
                    "  {:<28} {} {:?} {:.0} BPM 明暗 {} 勢い {}",
                    s.title, key.root, key.scale, s.tempo[0].bpm, feel.bright, feel.energy
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// ビルド (サビ / ドロップ直前の盛り上げ区間) のコード進行 (docs/harmony.md 9 章)
// ---------------------------------------------------------------------------

/// ビルド相当のセクション: ダンス系のビルド、ユーロビートの B メロ、チップチューンのブリッジ (主題 A の再現の前)
fn build_like(g: Genre, s: &Sec) -> bool {
    matches!(s.part, Build | BMelo) || (g == Genre::Chiptune && s.part == Bridge)
}

/// コードの根音 (主音からの半音、0〜11)
fn chord_root(scale: Scale, c: &str) -> i32 {
    let rc = crate::score::Chord::parse(c).unwrap().resolve(scale);
    (scale.semis(rc.root_step) + rc.acc).rem_euclid(12)
}

/// 1 つのビルドのコードとその分類
struct BuildObs {
    /// 進行の型 (harmony::BUILD_KINDS)
    kind: &'static str,
    /// 小節ごとのコード (計画のまま)
    bars: Vec<String>,
    /// 根音の列 (経過的な減七を除き、同じ根音が続くものはまとめる)
    roots: Vec<i32>,
    /// 根音の動きの型: static (1 つの根音) / rising / falling / fifths / mixed
    contour: &'static str,
    /// 最後のコードの種類 (V / sus4 / IV / bVII / I / other)
    last: &'static str,
    /// 次のセクションの最初のコードの根音 − 最後のコードの根音 (半音、0〜11)。転調する場合は None
    link: Option<i32>,
    /// 1 小節あたりのコードの数 (経過和音を除く) の前半 / 後半
    rate: (f64, f64),
    /// メロディ (ダンス系・ユーロビートは vox、チップチューンは lead) とベース (チップチューンは tri) の音の高さの種類
    mel: usize,
    bass: usize,
}

/// `track` の [from, to) 小節 (1 始まり) の音の高さの種類
fn pitches(score: &Score, track: &str, from: u32, to: u32) -> usize {
    let r = (from - 1) as f64 * 4.0..(to - 1) as f64 * 4.0;
    stats::expand(score, track)
        .iter()
        .filter(|e| r.contains(&e.beat))
        .map(|e| e.midi)
        .collect::<BTreeSet<_>>()
        .len()
}

fn observe_builds(g: Genre, seed: u64) -> Vec<BuildObs> {
    let p = plan_for(g, seed, &Options::default());
    let score = generate(g, seed, &Options::default());
    let (mel_track, bass_track) = if g == Genre::Chiptune {
        ("lead", "tri")
    } else {
        ("vox", "bass")
    };
    let mut out = vec![];
    for (i, s) in p.secs.iter().enumerate() {
        let Some(next) = p.secs.get(i + 1) else {
            continue;
        };
        if !build_like(g, s) {
            continue;
        }
        let bars: Vec<String> = p.chords[s.at as usize - 1..(s.end() - 1) as usize].to_vec();
        let toks = |b: &str| -> Vec<String> {
            b.split_whitespace()
                .filter(|c| !c.contains("(dim7)"))
                .map(String::from)
                .collect()
        };
        let mut roots: Vec<i32> = vec![];
        for b in &bars {
            for c in toks(b) {
                let r = chord_root(p.scale, &c);
                if roots.last() != Some(&r) {
                    roots.push(r);
                }
            }
        }
        let moves: Vec<i32> = roots
            .windows(2)
            .map(|w| {
                let d = (w[1] - w[0]).rem_euclid(12);
                if d > 6 { d - 12 } else { d }
            })
            .collect();
        let (up, down) = (
            moves.iter().filter(|&&d| (1..=2).contains(&d)).count(),
            moves.iter().filter(|&&d| (-2..=-1).contains(&d)).count(),
        );
        let fifths = moves.iter().filter(|&&d| d.abs() >= 5).count();
        let m = moves.len();
        let contour = if m == 0 {
            "static"
        } else if 2 * up >= m && up > down {
            "rising"
        } else if 2 * down >= m && down > up {
            "falling"
        } else if 2 * fifths >= m {
            "fifths"
        } else {
            "mixed"
        };
        let last_bar = toks(bars.last().unwrap());
        let lc = last_bar.last().unwrap().clone();
        let lr = chord_root(p.scale, &lc);
        let last = if lc.contains("sus") {
            "sus4"
        } else {
            match lr {
                7 => "V",
                5 => "IV",
                10 => "bVII",
                0 => "I",
                _ => "other",
            }
        };
        let modulated = p.modulation.is_some_and(|(m, _)| m == next.at);
        let head = p.chords[next.at as usize - 1]
            .split_whitespace()
            .next()
            .unwrap()
            .to_string();
        let link = (!modulated).then(|| (chord_root(p.scale, &head) - lr).rem_euclid(12));
        let n = bars.len();
        let count = |r: std::ops::Range<usize>| {
            let mut c = 0;
            let mut prev: Option<String> = None;
            for b in &bars[r.clone()] {
                for x in toks(b) {
                    if prev.as_ref() != Some(&x) {
                        c += 1;
                    }
                    prev = Some(x);
                }
            }
            c as f64 / r.len() as f64
        };
        let kind = p.build_kinds[if g == Genre::Eurobeat {
            0
        } else {
            s.idx.min(1)
        }];
        out.push(BuildObs {
            mel: pitches(&score, mel_track, s.at, s.end()),
            bass: pitches(&score, bass_track, s.at, s.end()),
            kind,
            rate: (count(0..n / 2), count(n / 2..n)),
            bars,
            roots,
            contour,
            last,
            link,
        });
    }
    out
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

/// ビルドの進行が上昇系に偏らず、型が十分にばらけ、ドロップ (次のセクション) の頭へ自然に繋がる (docs/harmony.md 9 章)
#[test]
fn build_progressions() {
    let mut bad = vec![];
    for g in GENRES {
        let obs: Vec<BuildObs> = (1..=60).flat_map(|s| observe_builds(g, s)).collect();
        let n = obs.len() as f64;
        let share = |f: &dyn Fn(&BuildObs) -> bool| obs.iter().filter(|o| f(o)).count() as f64 / n;
        let kinds: BTreeSet<&str> = obs.iter().map(|o| o.kind).collect();
        let shapes: BTreeSet<&Vec<i32>> = obs.iter().map(|o| &o.roots).collect();
        let (rising_kind, rising) = (
            share(&|o| o.kind == "rising"),
            share(&|o| o.contour == "rising"),
        );
        println!(
            "{g:?}: 型 {} 種・根音の列 {} 種、rising の型 {rising_kind:.2}・上昇の動き {rising:.2}",
            kinds.len(),
            shapes.len()
        );
        assert!(kinds.iter().all(|k| harmony::BUILD_KINDS.contains(k)));
        if rising_kind > 0.4 || rising > 0.45 {
            bad.push(format!(
                "{g:?}: 上昇系 (型 {rising_kind:.2} / 動き {rising:.2})"
            ));
        }
        if kinds.len() < 5 || shapes.len() < 25 {
            bad.push(format!(
                "{g:?}: 型 {} 種・根音の列 {} 種",
                kinds.len(),
                shapes.len()
            ));
        }
        // 1 つの型が 3 割を超えない
        for k in &kinds {
            let x = share(&|o| o.kind == *k);
            if x > 0.3 && *k != "rising" {
                bad.push(format!("{g:?}: {k} {x:.2}"));
            }
        }
        // ドロップの頭への繋がり (転調するものは準備の和音なので除く)
        for o in &obs {
            if let Some(d) = o.link {
                let to = (o.roots.last().unwrap() + d).rem_euclid(12);
                if !harmony::links(*o.roots.last().unwrap(), to) {
                    bad.push(format!("{g:?}: {} → 頭 (+{d})", o.bars.join(" | ")));
                }
            }
        }
    }
    // 2 回目以降のビルド: 同じ型と変奏の両方が出る
    let (mut same, mut all) = (0, 0);
    for g in [Genre::House, Genre::Trance, Genre::Edm] {
        for s in 1..=60 {
            let p = plan_for(g, s, &Options::default());
            if p.secs.iter().filter(|x| x.part == Build).count() > 1 {
                all += 1;
                same += (p.build_kinds[0] == p.build_kinds[1]) as usize;
            }
        }
    }
    let r = same as f64 / all as f64;
    println!("2 回目のビルドが同じ型: {same} / {all}");
    if !(0.3..=0.8).contains(&r) {
        bad.push(format!("2 回目のビルドが同じ型 {r:.2}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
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

/// 曲ごとの dim / sus (5 ジャンル × SPICE_SEEDS (既定 60) シード)
fn spice_songs(n: u64) -> Vec<(Genre, Vec<Vec<stats::Spice>>)> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .iter()
            .map(|&g| {
                sc.spawn(move || {
                    let v = (1..=n)
                        .map(|s| stats::spices(&generate(g, s, &Options::default())))
                        .collect();
                    (g, v)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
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

/// dim / sus は「スパイス」として効く形だけ (docs/harmony.md 10 章): sus は次の和音で 3 度へ解決し、鳴っている間に
/// メロディが 3 度を鳴らさない。減七は前の和音の根音から半音上がり、次の和音の根音へ半音上がる経過和音。
/// dim のある曲はジャンルごとに 2 割以下 (ユーロビートは 1 割以下)、dim も sus も無い曲が 45% 以上 (全体で半分以上)
#[test]
fn spice_rules() {
    let mut bad = vec![];
    let (mut zero_all, mut total) = (0, 0);
    for (g, songs) in spice_songs(60) {
        let n = songs.len();
        for (i, v) in songs.iter().enumerate() {
            for x in v {
                let id = format!("{g:?} {} 小節 {} {}", i + 1, x.bar, x.kind);
                if x.kind.contains("sus") {
                    if !x.resolved {
                        bad.push(format!("{id}: 解決しない sus"));
                    }
                    if x.melody_third {
                        bad.push(format!("{id}: メロディの 3 度とぶつかる sus"));
                    }
                } else if !(x.to_next_semitone && x.from_prev_step) {
                    bad.push(format!("{id}: 半音で繋がらない減七"));
                }
            }
            let dims = v.iter().filter(|x| !x.kind.contains("sus")).count();
            if dims > 2 || v.len() - dims > 3 {
                bad.push(format!(
                    "{g:?} {}: dim {dims}・sus {}",
                    i + 1,
                    v.len() - dims
                ));
            }
        }
        let with_dim = songs
            .iter()
            .filter(|v| v.iter().any(|x| !x.kind.contains("sus")))
            .count() as f64
            / n as f64;
        let zero = songs.iter().filter(|v| v.is_empty()).count();
        println!(
            "{g:?}: dim のある曲 {with_dim:.2}、dim も sus も無い曲 {:.2}",
            zero as f64 / n as f64
        );
        let hi = if g == Genre::Eurobeat { 0.1 } else { 0.2 };
        if with_dim > hi {
            bad.push(format!("{g:?}: dim のある曲 {with_dim:.2} > {hi}"));
        }
        if zero * 100 < n * 45 {
            bad.push(format!("{g:?}: dim も sus も無い曲 {zero}/{n}"));
        }
        zero_all += zero;
        total += n;
    }
    if zero_all * 2 < total {
        bad.push(format!("dim も sus も無い曲 {zero_all}/{total}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---------------------------------------------------------------------------
// 楽器系の音源 (鍵盤・ストリングス・ギター・ウインドチャイム)
// ---------------------------------------------------------------------------

/// 追加した楽器系のプリセットと、比べる同じ役割の既存プリセット
const INSTRUMENT_PRESETS: [(&str, &str); 12] = [
    ("rhodes", "fm_epiano"),
    ("wurli", "fm_epiano"),
    ("grand_piano", "house_piano"),
    ("soft_piano", "fm_epiano"),
    ("string_stac", "stab"),
    ("string_legato", "string_pad"),
    ("string_pizz", "pluck"),
    ("string_trem", "string_pad"),
    ("gtr_power", "ks_pluck"),
    ("gtr_mute", "pluck"),
    ("gtr_lead", "ks_pluck"),
    ("gtr_clean", "ks_pluck"),
];

const INST_PHRASE: &str = "1:8 3 5 8 5 3 1:4 | [1 3 5]:1";
/// 音域の両端 (2 オクターブ下の和音と 2〜3 オクターブ上の速い音)
const INST_EXTREMES: &str = "[1,, 5,,]:2 1,,:2 | 1'':16 3'' 5'' 1''' 5'' 3'' 1'':8 .:4.";

/// 譜面をブロックサイズ block で描画する
fn render_blocks(s: &Score, block: usize) -> Vec<f32> {
    let mut rr = crate::render::Renderer::new(s).unwrap();
    let mut y = vec![];
    let mut buf = vec![0.0; 2 * block];
    while let n @ 1.. = rr.render_block(&mut buf) {
        y.extend_from_slice(&buf[..n * 2]);
    }
    y
}

fn one_score(inst: &str, notes: &str, bars: u32) -> Score {
    let y = format!(
        "title: t\ngenre: trance\nbars: {bars}\ntempo: [{{at: 1, bpm: 145}}]\nkey: [{{at: 1, root: A3, scale: minor}}]\nchords: [{{at: 1, prog: \"1\"}}]\nclips:\n  c: {{ notes: \"{notes}\" }}\ntracks:\n  - name: p\n    volume: 0.25\n    inst: {inst}\n    clips: [{{clip: c, at: 1}}]\nmaster: {{volume: 1.0}}\n"
    );
    Score::from_yaml(&y).unwrap_or_else(|e| panic!("{inst}: {e}"))
}

fn rms_lin(x: &[f32]) -> f64 {
    (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

/// 楽器系のプリセットとウインドチャイムを単体で描画: NaN/Inf なし・クリップしない・同じ役割の既存の音色と ±6 dB・
/// ブロックサイズ非依存・音域の両端で破綻しない (有限・無音でない・ピーク 0.95 以下)。チャイムは左右に広がる
#[test]
fn instrument_presets_sane() {
    let mut bad = vec![];
    let peak = |x: &[f32]| x.iter().fold(0f32, |m, v| m.max(v.abs()));
    let finite = |x: &[f32]| x.iter().all(|v| v.is_finite());
    for (p, base) in INSTRUMENT_PRESETS {
        let inst = format!("{{type: synth, preset: {p}}}");
        let s = one_score(&inst, INST_PHRASE, 3);
        let x = crate::render(&s).unwrap().pcm;
        let xb = crate::render(&one_score(
            &format!("{{type: synth, preset: {base}}}"),
            INST_PHRASE,
            3,
        ))
        .unwrap()
        .pcm;
        let (r, rb) = (rms_db(&x), rms_db(&xb));
        println!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {:.2}", peak(&x));
        if !finite(&x) || peak(&x) > 0.88 || (r - rb).abs() > 6.0 {
            bad.push(format!(
                "{p}: RMS {r:.1} ({base} {rb:.1}) peak {:.2}",
                peak(&x)
            ));
        }
        if render_blocks(&s, 77) != x {
            bad.push(format!("{p}: ブロックサイズで結果が変わった"));
        }
        let e = crate::render(&one_score(&inst, INST_EXTREMES, 3))
            .unwrap()
            .pcm;
        let half = e.len() / 3;
        let (lo, hi) = (rms_db(&e[..half]), rms_db(&e[half..2 * half]));
        println!(
            "  両端: 低音 {lo:.1} / 高音 {hi:.1} dB, peak {:.2}",
            peak(&e)
        );
        if !finite(&e) || peak(&e) > 0.95 || lo < -60.0 || hi < -60.0 {
            bad.push(format!(
                "{p}: 両端 低音 {lo:.1} 高音 {hi:.1} peak {:.2}",
                peak(&e)
            ));
        }
    }
    // ウインドチャイム: 向き・粒の数・ばらつき・逆再生
    let crash = rms_db(
        &crate::render(&one_score("{type: drum, kind: crash}", "x:1", 3))
            .unwrap()
            .pcm,
    );
    for inst in [
        "{type: drum, kind: wind_chime}",
        "{type: drum, kind: wind_chime, dir: down, grains: 20, jitter: 0.8}",
        "{type: drum, kind: wind_chime, dir: random, tune: 7, decay: 2}",
        "{type: drum, kind: wind_chime, reverse: true}",
    ] {
        let s = one_score(inst, "x:1", 3);
        let x = crate::render(&s).unwrap().pcm;
        let r = rms_db(&x);
        let (l, rr): (Vec<f32>, Vec<f32>) = x.chunks(2).map(|f| (f[0], f[1])).unzip();
        let corr = l.iter().zip(&rr).map(|(a, b)| (a * b) as f64).sum::<f64>()
            / (rms_lin(&l) * rms_lin(&rr) * l.len() as f64).max(1e-20);
        println!(
            "{inst}: RMS {r:.1} (crash {crash:.1}) peak {:.2} 左右の相関 {corr:.2}",
            peak(&x)
        );
        if !finite(&x) || peak(&x) > 0.88 || (r - crash).abs() > 6.0 || corr > 0.9 {
            bad.push(format!(
                "{inst}: RMS {r:.1} peak {:.2} corr {corr:.2}",
                peak(&x)
            ));
        }
        if render_blocks(&s, 77) != x {
            bad.push(format!("{inst}: ブロックサイズで結果が変わった"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 楽器系の音源の使い方: 25 曲 × ジャンルの使用数と、同じ役割の既存の音との音量差。
/// (トラック or 差し替えたトラック = プリセット, 比べる役割)。曲の中でそのトラックだけを鳴らし、ノートのある小節の RMS を比べる
const INSTRUMENT_USES: [(&str, &str); 14] = [
    ("ep", "chords"),
    ("pno", "chords"),
    ("gtr", "chords"),
    ("gtr2", "chords"),
    ("pizz", "arp"),
    ("gtr_lead", "lead"),
    ("chime_up", "crash"),
    ("chime_down", "crash"),
    ("chords=GrandPiano", "chords"),
    ("keys=SoftPiano", "keys"),
    ("keys=GrandPiano", "keys"),
    ("vox=StringLegato", "vox"),
    ("str=StringTrem", "pad"),
    ("str=StringStac", "chords"),
];

/// 曲の中でトラック `track` だけを鳴らし (他トラックを参照するサイドチェインは外す)、ノートを置いた小節での RMS
fn active_rms(s: &Score, track: &str) -> Option<f64> {
    let mut x = s.clone();
    x.tracks.retain(|t| t.name == track);
    let t = x.tracks.first_mut()?;
    t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
    let mut bars = BTreeSet::new();
    for pl in t.clips.iter().filter(|p| p.param.is_none()) {
        // 小節頭に向けて鳴らす clip (pickup) は前の小節から
        let c = &x.clips[&pl.clip];
        let pk = (c.pickup / 4.0).ceil() as u32;
        let n = ((pl.loops as f64 * c.body_len() + c.pickup) / 4.0).ceil() as u32;
        let a = pl.at.bar.saturating_sub(pk).max(1);
        bars.extend(a..a + n.max(1));
    }
    x.master.fx.clear();
    x.master.clips.clear();
    x.master.volume = 1.0;
    let r = crate::render(&x).ok()?;
    let fr = &r.meta.bars;
    let mut acc = (0.0, 0usize);
    for &b in bars.iter().filter(|&&b| (b as usize) < fr.len()) {
        let (a, e) = (fr[b as usize - 1] as usize * 2, fr[b as usize] as usize * 2);
        acc.0 += r.pcm[a..e.min(r.pcm.len())]
            .iter()
            .map(|v| (*v as f64).powi(2))
            .sum::<f64>();
        acc.1 += e - a;
    }
    (acc.1 > 0).then(|| 10.0 * (acc.0 / acc.1 as f64).max(1e-20).log10())
}

fn preset_of(s: &Score, track: &str) -> Option<String> {
    match &s.tracks.iter().find(|t| t.name == track)?.inst {
        crate::score::Instrument::Synth(p) => p.preset.map(|p| format!("{p:?}")),
        _ => None,
    }
}

/// 楽器系の音源の使用数 (25 曲 × ジャンル) と音量: 使うジャンルでは 25 曲中 1 曲以上、チップチューンは 0。
/// 音量は同じ役割の既存の音 (同じ曲の役割のトラック、差し替えは差し替えていない曲の同じトラック) と平均で ±6 dB 以内。
/// 曲全体を描画するので重い (約 3 分)。`cargo test --release -- --ignored instrument_usage_and_levels --nocapture`
#[test]
#[ignore]
fn instrument_usage_and_levels() {
    let mut bad = vec![];
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..120).collect();
    println!("| ジャンル | 音源 | 使用 (/25) | RMS (dB) | 比べる既存 (dB) |");
    println!("|---|---|---|---|---|");
    // 新しいトラックの音源 (プリセット・全パラメータ) をジャンル間で共有しない
    let mut insts: BTreeMap<String, Vec<(Genre, String)>> = BTreeMap::new();
    for g in GENRES {
        let songs: Vec<Score> = seeds
            .iter()
            .map(|&s| generate(g, s, &Options::default()))
            .collect();
        for s in &songs {
            for t in &s.tracks {
                let inst = format!("{:?}", t.inst);
                let new = ["GrandPiano", "SoftPiano", "StringLegato", "Rhodes"];
                if INSTRUMENT_USES.iter().any(|u| u.0 == t.name)
                    || new.iter().any(|n| inst.contains(n))
                {
                    insts.entry(inst).or_default().push((g, t.name.clone()));
                }
            }
        }
        for (key, role) in INSTRUMENT_USES {
            let (track, want) = key
                .split_once('=')
                .map_or((key, None), |(t, p)| (t, Some(p)));
            let uses = |s: &Score| match want {
                Some(p) => preset_of(s, track).as_deref() == Some(p),
                None => s.tracks.iter().any(|t| t.name == track),
            };
            let used: Vec<&Score> = songs.iter().filter(|s| uses(s)).collect();
            if used.is_empty() {
                continue;
            }
            if g == Genre::Chiptune {
                bad.push(format!("{g:?}: {key} を使った"));
            }
            let avg = |v: Vec<f64>| v.iter().sum::<f64>() / v.len().max(1) as f64;
            let r = avg(used.iter().filter_map(|s| active_rms(s, track)).collect());
            // 比べる既存: 新しいトラックは同じ曲の役割のトラック、差し替えは差し替えていない曲の同じトラック
            let refs: Vec<f64> = if matches!(track, "chords" | "keys" | "vox") {
                let new = ["GrandPiano", "SoftPiano", "StringLegato"];
                songs
                    .iter()
                    .filter(|s| preset_of(s, track).is_none_or(|p| !new.contains(&p.as_str())))
                    .filter_map(|s| active_rms(s, role))
                    .collect()
            } else {
                used.iter().filter_map(|s| active_rms(s, role)).collect()
            };
            let rr = avg(refs.clone());
            println!(
                "| {g:?} | {key} | {} | {r:.1} | {role} {rr:.1} |",
                used.len()
            );
            if !refs.is_empty() && (r - rr).abs() > 6.0 {
                bad.push(format!("{g:?} {key}: {r:.1} dB ({role} {rr:.1} dB)"));
            }
        }
    }
    for (inst, v) in &insts {
        if v.iter().any(|x| x.0 != v[0].0) {
            bad.push(format!("ジャンル間で共有: {v:?} {inst}"));
        }
    }
    println!(
        "新しい音源 {} 種、ジャンル間の共有 0 であること",
        insts.len()
    );
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 楽器系のプリセットの特徴量 (同じフレーズを単体で描画): RMS・帯域・スペクトル重心の近似 (Hz)・最初の音が -20 dB に
/// 落ちるまでの時間・描画時間 (比べる既存の音との比)。`cargo test --release -- --ignored instrument_report --nocapture`
#[test]
#[ignore]
fn instrument_report() {
    let feats = |pcm: &[f32]| {
        let m = measure(pcm);
        let centers = [60.0f64, 250.0, 1000.0, 4000.0, 12000.0];
        let w: Vec<f64> = m.bands.iter().map(|d| 10f64.powf(d / 10.0)).collect();
        let c = w
            .iter()
            .zip(centers)
            .map(|(w, c)| w * c.log2())
            .sum::<f64>()
            / w.iter().sum::<f64>().max(1e-12);
        let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        let fr: Vec<f64> = mono
            .chunks(480)
            .map(|c| c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / c.len() as f64)
            .collect();
        let (pi, pk) = fr[..40]
            .iter()
            .enumerate()
            .fold((0, 0.0), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
        let t20 = fr[pi..]
            .iter()
            .position(|v| *v < pk * 0.01)
            .unwrap_or(fr.len() - pi);
        (m, 2f64.powf(c), t20 as f64 * 0.01)
    };
    let time = |s: &Score| {
        let t = std::time::Instant::now();
        for _ in 0..5 {
            crate::render(s).unwrap();
        }
        t.elapsed().as_secs_f64()
    };
    println!(
        "| preset | RMS | 帯域 <120/500/2k/8k/> (dB) | 重心 Hz | -20 dB (秒) | 描画 (比べる音との比) |"
    );
    println!("|---|---|---|---|---|---|");
    // 1 音 (C4 の 4 分) の減衰と、フレーズの重心
    for (p, base) in INSTRUMENT_PRESETS {
        let inst = format!("{{type: synth, preset: {p}}}");
        let s = one_score(&inst, INST_PHRASE, 3);
        let x = crate::render(&s).unwrap().pcm;
        let (m, c, _) = feats(&x);
        let one = crate::render(&one_score(&inst, "1:1 | .:1", 3))
            .unwrap()
            .pcm;
        let (_, _, t20) = feats(&one);
        let sb = one_score(&format!("{{type: synth, preset: {base}}}"), INST_PHRASE, 3);
        let ratio = time(&s) / time(&sb);
        println!(
            "| {p} | {:.1} | {:.0} / {:.0} / {:.0} / {:.0} / {:.0} | {c:.0} | {t20:.2} | {ratio:.2} ({base}) |",
            m.rms_db, m.bands[0], m.bands[1], m.bands[2], m.bands[3], m.bands[4]
        );
    }
    // 音域で変わる減衰 (keytrack → decay): グランドピアノの C2 / C4 / C6
    for p in ["grand_piano", "rhodes", "gtr_power"] {
        let v: Vec<String> = ["1,,", "1", "1''"]
            .iter()
            .map(|n| {
                let x = crate::render(&one_score(
                    &format!("{{type: synth, preset: {p}}}"),
                    &format!("{n}:1~ {n}:1~ {n}:1~ {n}:1"),
                    5,
                ))
                .unwrap()
                .pcm;
                format!("{:.2}", feats(&x).2)
            })
            .collect();
        println!(
            "{p}: 押さえたままで -20 dB まで (A1 / A3 / A5) {}",
            v.join(" / ")
        );
    }
}

/// セットアップ (曲頭の 8 小節、DJ のミックスイン用): 全ジャンル × 60 シードで先頭のセクションが `setup` でちょうど 8 小節、
/// 鳴るのは打楽器 (キック・サイドチェイン用のゴーストキック・ハット・クラップ / スネア・パーカッション)、変わり目の FX
/// (リバースのクラッシュ / キック / クラップ・アップリフター)、主音 (とオクターブ) だけのベース (チップチューンは三角波。
/// 最後の小節は次のコードへのアプローチの音も) だけ。
/// コード楽器 (パッド・コード・アルペジオ) は鳴らない。メロディ (lead / keys / vox) は次のセクションへのアウフタクトとして
/// 最後の小節 (29 拍目以降) だけ許す
#[test]
fn setup_percussion_and_bass() {
    const PERC: &[&str] = &[
        "kick", "kick_sc", "hat", "ohat", "clap", "snare", "perc", "shaker", "crash",
    ];
    let mut bad = vec![];
    let (mut pickups, mut basses) = (0, 0);
    for g in GENRES {
        for seed in 1..=60 {
            let s = generate(g, seed, &Options::default());
            let first = &s.sections[0];
            assert_eq!(
                (first.kind, first.at, first.bars, first.name.as_str()),
                (SectionKind::Setup, 1, 8, "setup"),
                "{g:?} {seed}"
            );
            assert!(s.meter.iter().all(|m| m.sig == s.meter[0].sig));
            let end = 32.0;
            let tonic = s.key[0].root.midi.rem_euclid(12);
            let mut has_bass = false;
            for t in &s.tracks {
                let notes: Vec<_> = stats::expand(&s, &t.name)
                    .into_iter()
                    .filter(|e| e.beat < end)
                    .collect();
                let ev: Vec<f64> = notes.iter().map(|e| e.beat).collect();
                if ev.is_empty() {
                    continue;
                }
                let name = t.name.as_str();
                if matches!(name, "bass" | "sub" | "tri") {
                    has_bass = true;
                    // 最後の小節 (29 拍目以降) は次のセクションの最初のコードのルートへのアプローチを許す
                    if notes
                        .iter()
                        .any(|e| e.midi.rem_euclid(12) != tonic && e.beat < 28.0)
                    {
                        bad.push(format!("{g:?} {seed}: {name} が主音以外"));
                    }
                    continue;
                }
                let ok = PERC.contains(&name)
                    || name.starts_with("rev_")
                    || name == "uplift"
                    || (matches!(name, "lead" | "keys" | "vox") && ev.iter().all(|&b| b >= 28.0));
                if !ok {
                    bad.push(format!("{g:?} {seed}: {name} {:?}", &ev[..ev.len().min(4)]));
                } else if !PERC.contains(&name) && !name.starts_with("rev_") && name != "uplift" {
                    pickups += 1;
                }
            }
            basses += has_bass as usize;
        }
    }
    println!(
        "セットアップの最後の小節のアウフタクト: {pickups} / 300 曲、ベース {basses} / 300 曲"
    );
    assert_eq!(basses, 300);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 重ねる繋ぎ (ロングミックス) で B の和声が A と重なる小節の半音の組 (`cargo test --release -- --ignored setup_mix_clash_report --nocapture`)。
/// 16 小節のロングミックス (B の setup + intro が 16 小節以上のときだけ) は B のイントロの最初の 8 小節が A の最後の 8 小節と重なる。
/// 8 小節の繋ぎ (フィルタスイープ・8 小節のロングミックス) は B の setup (和声無し、主音のベースだけ) が重なる。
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
            (GENRES[(z >> 33) as usize % 5], z >> 40)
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

// ---------------------------------------------------------------------------
// 明るさの設定 (docs/harmony.md 11 章、docs/metrics.md 6 章)
// ---------------------------------------------------------------------------

/// 明るさの設定の 5 段階
const MOOD_LEVELS: [i8; 5] = [-2, -1, 0, 1, 2];

/// 段階 × ジャンルごとに n 曲作曲する
fn mood_songs(n: u64) -> Vec<(i8, Genre, Vec<Score>)> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = MOOD_LEVELS
            .iter()
            .flat_map(|&m| GENRES.iter().map(move |&g| (m, g)))
            .map(|(m, g)| {
                sc.spawn(move || {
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
fn mood_overlap(lo: &[f64], hi: &[f64]) -> f64 {
    let n = lo
        .iter()
        .map(|a| hi.iter().filter(|b| a >= *b).count())
        .sum::<usize>();
    n as f64 / (lo.len() * hi.len()) as f64
}

fn quantile(v: &[f64], q: f64) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * q).round() as usize]
}

/// 段階 × ジャンルの曲のスコア
fn mood_scores(songs: &[(i8, Genre, Vec<Score>)], m: i8, g: Option<Genre>) -> Vec<f64> {
    songs
        .iter()
        .filter(|x| x.0 == m && g.is_none_or(|g| x.1 == g))
        .flat_map(|x| x.2.iter().map(|s| s.mood.unwrap().brightness))
        .collect()
}

/// 段階 × ジャンルの明るさスコアの分布 (`cargo test --release -- --ignored brightness_report --nocapture`、
/// 曲数は MOOD_SEEDS (既定 100))。平均 (10〜90 パーセンタイル)、おまかせの分布、隣の段階との重なり、スケールの内訳
#[test]
#[ignore]
fn brightness_report() {
    let n: u64 = std::env::var("MOOD_SEEDS").map_or(100, |v| v.parse().unwrap());
    let songs = mood_songs(n);
    let row = |v: &[f64]| {
        format!(
            "{:+.2} ({:+.2}〜{:+.2})",
            v.iter().sum::<f64>() / v.len() as f64,
            quantile(v, 0.1),
            quantile(v, 0.9)
        )
    };
    println!(
        "| 段階 | {} | 全体 |",
        GENRES.map(|g| format!("{g:?}")).join(" | ")
    );
    println!("|---|{}---|", "---|".repeat(GENRES.len()));
    for &m in &MOOD_LEVELS {
        let cells: Vec<String> = GENRES
            .iter()
            .map(|&g| row(&mood_scores(&songs, m, Some(g))))
            .collect();
        println!(
            "| {} | {} | {} |",
            mood_label(Some(m)),
            cells.join(" | "),
            row(&mood_scores(&songs, m, None))
        );
    }
    let auto: Vec<Vec<f64>> = GENRES
        .iter()
        .map(|&g| {
            (1..=n)
                .map(|s| generate(g, s, &Options::default()).mood.unwrap().brightness)
                .collect()
        })
        .collect();
    let cells: Vec<String> = auto.iter().map(|v| row(v)).collect();
    println!(
        "| おまかせ | {} | {} |",
        cells.join(" | "),
        row(&auto.concat())
    );
    println!("\n隣の段階との重なり (低い段階の曲が高い段階の曲以上になる組の割合):");
    for g in GENRES.iter().copied().map(Some).chain([None]) {
        let mut line = format!("- {}:", g.map_or("全体".into(), |g| format!("{g:?}")));
        for w in MOOD_LEVELS.windows(2) {
            line += &format!(
                " {}→{} {:.2}",
                w[0],
                w[1],
                mood_overlap(&mood_scores(&songs, w[0], g), &mood_scores(&songs, w[1], g))
            );
        }
        println!("{line}");
    }
    println!("\nスケールの内訳と、スコアの内訳 (旋法 / 和音 / メロディ):");
    for &m in &MOOD_LEVELS {
        for g in GENRES {
            let v = &songs.iter().find(|x| x.0 == m && x.1 == g).unwrap().2;
            let mut c: BTreeMap<String, usize> = BTreeMap::new();
            let mut parts = [0.0; 3];
            for s in v {
                *c.entry(format!("{:?}", s.key[0].scale)).or_default() += 1;
                let b = brightness(s);
                parts[0] += b.mode / v.len() as f64;
                parts[1] += b.chords / v.len() as f64;
                parts[2] += b.melody / v.len() as f64;
            }
            println!(
                "- {} {g:?}: {c:?} {:+.2} / {:+.2} / {:+.2}、転調 {}",
                mood_label(Some(m)),
                parts[0],
                parts[1],
                parts[2],
                v.iter().filter(|s| s.key.len() > 1).count()
            );
        }
    }
}

/// 明るさの設定: どの段階でも既存の上限 (`mood_limits`・`spice_rules`・浮いた音・衝突・セクションの長さ・曲の長さ) を守り、
/// 段階が上がるほど明るさスコアの平均が上がり、隣の段階と分布が重なりすぎない (5 段階 × 5 ジャンル × 12 シード)。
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
            if s.key.len() > 2 {
                bad.push(format!("{id}: 転調 {} 回", s.key.len() - 1));
            }
            if s.sections.iter().any(|x| ![8, 16, 32].contains(&x.bars)) {
                bad.push(format!("{id}: 8 / 16 / 32 小節以外のセクション"));
            }
            let secs = s.bars as f64 * 240.0 / s.tempo[0].bpm;
            if !(120.0..=300.0).contains(&secs) {
                bad.push(format!("{id}: 曲の長さ {secs:.0} 秒"));
            }
            let feel = title::Feel::of(s);
            let (t, parts) = title::make_parts(s, &[], &[]);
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
            // ジャンルごとは 12 曲ずつなので緩め、全体 (60 曲ずつ) は 0.3 以下
            let limit = if g.is_some() { 0.4 } else { 0.3 };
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
    assert!(generate(Genre::House, 3, &auto) == generate(Genre::House, 3, &Options::default()));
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
/// テンポ差は OVERLAP_STEP 以内、セットアップのベースは減三和音の上に乗らない (フリギアで 5 度にしない)。
/// 曲ごとの設定がスケールの選び方に効いている
#[test]
fn mood_changes_in_endless_chain() {
    let mut next = endless(77);
    let mut after: Option<After> = None;
    let mut bad = vec![];
    let moods = [Some(-2), Some(2), None, Some(0), Some(-1), Some(1)];
    for i in 0..120 {
        let m = moods[i % moods.len()];
        let s = next(&[], after.as_ref(), m);
        assert_eq!(s.mood.unwrap().setting, m);
        if let Some(a) = &after {
            let k = &s.key[0];
            let shift = (12.0 * (a.bpm / s.tempo[0].bpm).log2()).round() as i32;
            let d = (k.root.midi + class_offset(k.scale) - a.key_class + shift).rem_euclid(12);
            if ![0, 5, 7].contains(&d) || (s.tempo[0].bpm - a.bpm).abs() > OVERLAP_STEP {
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
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---------------------------------------------------------------------------
// ステレオの広がり (docs/sound_design.md「ステレオの広がり」)
// ---------------------------------------------------------------------------

/// ミックス全体のステレオの指標
#[derive(Clone, Copy, Default, Debug)]
struct Stereo {
    /// Side / Mid のエネルギー比 (dB)。M = (L+R)/2、S = (L-R)/2。-∞ がモノラル、0 で M と S が同じ
    sm_db: f64,
    /// 帯域別の L/R 相関 (<150 Hz / 150 Hz〜2 kHz / >2 kHz)
    corr: [f64; 3],
    /// L と R の RMS の差 (dB、正 = 左が大きい)。曲全体
    bal_db: f64,
    /// セクション単位の L/R の差の絶対値の最大 (dB) とそのセクションの名前
    bal_sec_db: f64,
    bal_sec: &'static str,
    /// モノラル (M) にしたときの RMS の変化 (dB、ステレオの RMS 比。0 に近いほどモノラル互換)
    mono_db: f64,
    /// 時間方向の動き: 1 拍ごとの L/R の差 (dB) の標準偏差
    move_db: f64,
    /// セクションの種類別の Side / Mid (dB): ヴァース系 (verse / build / break) とドロップ
    sm_verse: f64,
    sm_drop: f64,
}

fn stereo_of(r: &crate::Rendered) -> Stereo {
    let pcm = &r.pcm;
    let (l, rr): (Vec<f32>, Vec<f32>) = pcm.chunks(2).map(|f| (f[0], f[1])).unzip();
    let e = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| *x as f64 * *y as f64)
            .sum::<f64>()
    };
    let corr = |a: &[f32], b: &[f32]| e(a, b) / (e(a, a) * e(b, b)).sqrt().max(1e-20);
    let (l150, r150) = (lowpass(&l, 150.0), lowpass(&rr, 150.0));
    let (l2k, r2k) = (lowpass(&l, 2000.0), lowpass(&rr, 2000.0));
    let sub = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<f32>>();
    let (lm, rm) = (sub(&l2k, &l150), sub(&r2k, &r150));
    let (lh, rh) = (sub(&l, &l2k), sub(&rr, &r2k));
    let sm = |a: usize, b: usize| {
        let (mut m, mut s) = (0.0, 0.0);
        for i in a..b {
            let (x, y) = (l[i] as f64, rr[i] as f64);
            m += (x + y).powi(2);
            s += (x - y).powi(2);
        }
        10.0 * (s.max(1e-20) / m.max(1e-20)).log10()
    };
    let bal = |a: usize, b: usize| {
        10.0 * (e(&l[a..b], &l[a..b]).max(1e-20) / e(&rr[a..b], &rr[a..b]).max(1e-20)).log10()
    };
    let n = l.len();
    let (ee_l, ee_r) = (e(&l, &l), e(&rr, &rr));
    let mono = l
        .iter()
        .zip(&rr)
        .map(|(x, y)| (0.5 * (*x as f64 + *y as f64)).powi(2))
        .sum::<f64>();
    let mut st = Stereo {
        sm_db: sm(0, n),
        corr: [corr(&l150, &r150), corr(&lm, &rm), corr(&lh, &rh)],
        bal_db: bal(0, n),
        mono_db: 10.0 * (mono / (0.5 * (ee_l + ee_r))).log10(),
        ..Default::default()
    };
    let (mut vs, mut ds) = ((0.0, 0.0), (0.0, 0.0));
    for sec in &r.meta.sections {
        let (a, b) = (sec.start as usize, (sec.end as usize).min(n));
        if b <= a {
            continue;
        }
        if bal(a, b).abs() > st.bal_sec_db {
            st.bal_sec_db = bal(a, b).abs();
            st.bal_sec = sec.name.clone().leak();
        }
        let (m, s) = l[a..b]
            .iter()
            .zip(&rr[a..b])
            .fold((0.0, 0.0), |acc, (x, y)| {
                let (x, y) = (*x as f64, *y as f64);
                (acc.0 + (x + y).powi(2), acc.1 + (x - y).powi(2))
            });
        match sec.kind {
            SectionKind::Drop => (ds.0, ds.1) = (ds.0 + m, ds.1 + s),
            SectionKind::Verse | SectionKind::Build | SectionKind::Break => {
                (vs.0, vs.1) = (vs.0 + m, vs.1 + s)
            }
            _ => {}
        }
    }
    let db = |x: (f64, f64)| 10.0 * (x.1.max(1e-20) / x.0.max(1e-20)).log10();
    (st.sm_verse, st.sm_drop) = (db(vs), db(ds));
    let beats: Vec<f64> = r
        .meta
        .beats
        .windows(2)
        .filter(|w| (w[1] as usize) <= n && w[1] > w[0])
        .map(|w| bal(w[0] as usize, w[1] as usize))
        .filter(|b| b.abs() < 30.0)
        .collect();
    let mean = beats.iter().sum::<f64>() / beats.len().max(1) as f64;
    st.move_db =
        (beats.iter().map(|b| (b - mean).powi(2)).sum::<f64>() / beats.len().max(1) as f64).sqrt();
    st
}

/// トラックのパンの一覧 (固定のパン・notepan・width・autopan / tremolo の位相・ピンポンのディレイ)
fn pan_layout(s: &Score) -> String {
    use crate::fx::FxSpec;
    let mut v = vec![];
    for t in &s.tracks {
        let mut x = format!("{} {:+.2}", t.name, t.pan);
        for f in &t.fx {
            match f {
                FxSpec::Notepan(n) => x += &format!(" notepan {:?} {:.2}", n.mode, n.depth),
                FxSpec::Width(w) => x += &format!(" width {:.1}", w.amount),
                FxSpec::Autopan(a) => x += &format!(" autopan {:.2}", a.depth),
                FxSpec::Delay(d) if d.pingpong => x += " pingpong",
                FxSpec::Chorus(_) => x += " chorus",
                _ => {}
            }
        }
        if let crate::score::Instrument::Synth(p) = &t.inst {
            if p.unison > 1 {
                x += &format!(" uni {}×{:.1}", p.unison, p.spread);
            }
            if p.mods.iter().any(|m| m.dst == crate::synth::ModDst::Pan) {
                x += " modpan";
            }
        }
        v.push(x);
    }
    v.join(" / ")
}

/// ステレオの広がりの計測表: 全ジャンル × `STEREO_SEEDS` (既定 1,2,3)。
/// `cargo test --release -- --ignored stereo_report --nocapture`。`STEREO_LAYOUT=1` でトラックごとのパンも出す
#[test]
#[ignore]
fn stereo_report() {
    let seeds: Vec<u64> = std::env::var("STEREO_SEEDS")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or(vec![1, 2, 3]);
    println!(
        "| ジャンル | seed | S/M (dB) | ヴァース系 / ドロップ | 相関 <150 / 150–2k / >2k | L−R (dB) | セクション最大 | モノラル化 (dB) | 1 拍の動き (dB) |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    for g in GENRES {
        for &seed in &seeds {
            let s = generate(g, seed, &Options::default());
            let r = crate::render(&s).unwrap();
            let x = stereo_of(&r);
            println!(
                "| {g:?} | {seed} | {:.1} | {:.1} / {:.1} | {:.3} / {:.2} / {:.2} | {:+.2} | {:.2} ({}) | {:.2} | {:.2} |",
                x.sm_db,
                x.sm_verse,
                x.sm_drop,
                x.corr[0],
                x.corr[1],
                x.corr[2],
                x.bal_db,
                x.bal_sec_db,
                x.bal_sec,
                x.mono_db,
                x.move_db
            );
            if std::env::var("STEREO_LAYOUT").is_ok() {
                println!("  {}", pan_layout(&s));
            }
        }
    }
}

/// ステレオの広がりの回帰 (各ジャンル 1 曲): 広がり (Side / Mid) が一定以上、モノラルにしたときの RMS の低下が
/// 1.5 dB 以内、150 Hz 以下の L/R 相関 0.9 以上、L/R の RMS の差が曲全体で ±1 dB・セクション単位で ±2.5 dB 以内。
/// 主要パート (キック・ベース・リード) はモノラルで消えないよう中央 (パン 0、notepan / width / haas なし)
#[test]
fn stereo_width_and_mono() {
    use crate::fx::FxSpec;
    let mut bad = vec![];
    for g in GENRES {
        let s = generate(g, 2, &Options::default());
        let id = format!("{g:?}");
        for t in &s.tracks {
            let wide = t.fx.iter().any(|f| {
                matches!(
                    f,
                    FxSpec::Notepan(_) | FxSpec::Width(_) | FxSpec::Haas(_) | FxSpec::Autopan(_)
                )
            });
            if matches!(t.name.as_str(), "kick" | "bass" | "lead" | "tri") && (t.pan != 0.0 || wide)
            {
                bad.push(format!("{id}: {} が中央にない", t.name));
            }
        }
        let x = stereo_of(&crate::render(&s).unwrap());
        // 改善前 (パンが控えめ) は dance 系 -12.4〜-7.0 dB、チップチューン -26 dB
        let min_sm = if g == Genre::Chiptune { -24.0 } else { -10.5 };
        if x.sm_db < min_sm {
            bad.push(format!("{id}: S/M {:.1} dB < {min_sm}", x.sm_db));
        }
        if x.mono_db < -1.5 {
            bad.push(format!("{id}: モノラル化 {:.2} dB", x.mono_db));
        }
        if x.corr[0] < 0.9 {
            bad.push(format!("{id}: 150 Hz 以下の相関 {:.3}", x.corr[0]));
        }
        if x.bal_db.abs() > 1.0 || x.bal_sec_db > 2.5 {
            bad.push(format!(
                "{id}: L−R {:+.2} dB、セクション最大 {:.2} dB ({})",
                x.bal_db, x.bal_sec_db, x.bal_sec
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// setup → 次のセクション (intro、無ければ verse / drop / 主題) の境目のベースの繋がり
/// (`cargo test --release setup_bass_leads_into_next -- --nocapture` で集計を表示)。
/// setup の最後の 2 小節と次のセクションの最初の 2 小節のベース (チップチューンは三角波) の有無・パターン・音域・音高・
/// 音量とフィルタを比べる
#[test]
fn setup_bass_leads_into_next() {
    // 配置の clip 名からパターン名 (4 小節版の `_f`・setup の簡素版の `_setup` を除く)
    let base = |c: &str| {
        c.trim_end_matches("_f")
            .trim_end_matches("_setup")
            .to_string()
    };
    // `beat` に鳴っている (配置の範囲に入る) ノートの clip
    let clip_at = |s: &Score, t: &Track, beat: f64| {
        t.clips
            .iter()
            .filter(|p| p.param.is_none())
            .find(|p| {
                let at = (p.at.bar - 1) as f64 * 4.0 + p.at.beat - 1.0;
                let len = s.clips[&p.clip].body_len() * p.loops as f64;
                at <= beat && beat < at + len
            })
            .map(|p| base(&p.clip))
    };
    // オートメーションの値 (最初の点より前は None = 既定値)
    let auto_at = |s: &Score, t: &Track, param: &str, beat: f64| {
        let mut pts = vec![];
        for p in t.clips.iter().filter(|p| p.param.as_deref() == Some(param)) {
            let c = &s.clips[&p.clip];
            let at = (p.at.bar - 1) as f64 * 4.0 + p.at.beat - 1.0;
            for k in 0..p.loops {
                for &(b, v) in &c.env.as_ref().unwrap().0 {
                    pts.push((at + k as f64 * c.body_len() + b, v));
                }
            }
        }
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let i = pts.partition_point(|p| p.0 <= beat + 1e-9);
        if i == 0 {
            return None;
        }
        let (b0, v0) = pts[i - 1];
        Some(pts.get(i).map_or(v0, |&(b1, v1)| {
            if b1 - b0 < 1e-9 {
                v1
            } else {
                v0 + (v1 - v0) * ((beat - b0) / (b1 - b0)) as f32
            }
        }))
    };
    let mut bad = vec![];
    println!(
        "| ジャンル | 曲 | 次が intro | (a) 次の頭でベースが消える | (b) パターンが替わる | (b) 最低音が 1 オクターブ以上飛ぶ | \
         (c) 根音が変わる | (c) うちアプローチ無し | (d) 音量・フィルタの段差 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    for g in GENRES {
        let n = 80;
        let mut c = [0usize; 7];
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            let id = format!("{g:?} {seed}");
            let next = &s.sections[1];
            let e = (next.at - 1) as f64 * 4.0;
            let name = if g == Genre::Chiptune { "tri" } else { "bass" };
            let t = s.tracks.iter().find(|t| t.name == name).unwrap();
            let notes = stats::expand(&s, name);
            let win = |from: f64, to: f64| -> Vec<&stats::Ev> {
                notes
                    .iter()
                    .filter(|x| x.beat >= from - 1e-9 && x.beat < to - 1e-9)
                    .collect()
            };
            let (before, after) = (win(e - 8.0, e), win(e, e + 8.0));
            c[0] += (next.kind == SectionKind::Intro) as usize;
            if before.is_empty() {
                bad.push(format!("{id}: setup の最後の 2 小節にベースが無い"));
                continue;
            }
            // (a) 次のセクションの最初の小節にベースが無い
            if win(e, e + 4.0).is_empty() {
                c[1] += 1;
                bad.push(format!("{id}: 次のセクションの頭でベースが消える"));
                continue;
            }
            // (b) パターン (setup の 7 小節目と次の 1 小節目) と音域 (最低音)
            let (pa, pb) = (clip_at(&s, t, e - 8.0), clip_at(&s, t, e));
            if pa != pb {
                c[2] += 1;
                bad.push(format!("{id}: パターン {pa:?} → {pb:?}"));
            }
            let lo = |v: &[&stats::Ev]| v.iter().map(|x| x.midi).min().unwrap();
            if (lo(&before) - lo(&after)).abs() >= 12 {
                c[3] += 1;
                bad.push(format!("{id}: 最低音 {} → {}", lo(&before), lo(&after)));
            }
            // (c) setup の音 (7 小節目の最初の音) と次の最初の音のピッチクラス。setup の最後の音が次の音の 2 半音以内
            // (アプローチ、または 2 度上への順次進行) なら繋がっている
            let held = before[0].midi;
            let first = after[0].midi;
            let last = before.last().unwrap().midi;
            if held.rem_euclid(12) != first.rem_euclid(12) {
                c[4] += 1;
                if (last - first).abs() > 2 {
                    c[5] += 1;
                    bad.push(format!("{id}: 根音 {held} → {first} (最後の音 {last})"));
                }
            }
            // (d) 境目の直前と直後の音量・カットオフ (1.5 倍以上の差。未設定は既定値 = 音量はトラックの値、カットオフは開放)
            let mut step = false;
            for param in ["volume", "filter.cutoff"] {
                let (x, y) = (auto_at(&s, t, param, e - 0.05), auto_at(&s, t, param, e));
                let dflt = if param == "volume" { t.volume } else { 20000.0 };
                let (x, y) = (x.unwrap_or(dflt), y.unwrap_or(dflt));
                if x.max(y) / x.min(y) >= 1.5 {
                    step = true;
                    bad.push(format!("{id}: {param} {x} → {y}"));
                }
            }
            c[6] += step as usize;
        }
        let pc = |k: usize| format!("{} ({:.0}%)", c[k], 100.0 * c[k] as f64 / n as f64);
        println!(
            "| {g:?} | {n} | {} | {} | {} | {} | {} | {} | {} |",
            pc(0),
            pc(1),
            pc(2),
            pc(3),
            pc(4),
            pc(5),
            pc(6)
        );
    }
    // 修正前 (setup はジャンルの定番を主音で、intro のベースは独立) は (a) 0〜38%・(b) 9〜64%・(c) 0〜29%・(d) 0〜25%
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
