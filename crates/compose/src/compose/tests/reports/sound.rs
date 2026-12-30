//! 音・ミックスのレポート (全曲の描画、帯域バランス、負荷、ポンピング、プリセット、音色、楽器系の音源、ステレオ)

use super::super::common::*;
use super::super::sound::*;
use crate::compose::*;
use std::collections::BTreeSet;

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
    for g in [Genre::Uplifting, Genre::Bigroom, Genre::Eurobeat] {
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
            let mut s = generate(g, seed, &Options::default());
            // PUMP_KICK_VAR=0〜2: キック (と検出元のゴーストキック) の部品の変種を固定して比べる
            if let Ok(v) = std::env::var("PUMP_KICK_VAR") {
                for t in s.tracks.iter_mut().filter(|t| t.name.starts_with("kick")) {
                    if let Instrument::Drum(d) = &mut t.inst {
                        d.var = v.parse().unwrap();
                    }
                }
            }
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
                            // 外した duck へのオートメーション (トランスのキックのフェードの fx.duck.depth) も外す
                            t.clips.retain(|c| {
                                !c.param
                                    .as_deref()
                                    .is_some_and(|p| p.starts_with("fx.duck."))
                            });
                        }
                    }
                    x.prune_buses();
                    x.prune_buses();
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
genre: uplifting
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
        // 5 回の最小値 (他の処理と並んで動く機械では平均だと揺れる。pad 自身の比が 1.3 になることがあった)
        let mut el = f64::MAX;
        let mut pcm = vec![];
        for _ in 0..5 {
            let t = std::time::Instant::now();
            pcm = crate::render(&s).unwrap().pcm;
            el = el.min(t.elapsed().as_secs_f64());
        }
        let rms = (pcm.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / pcm.len() as f64).sqrt();
        (20.0 * rms.log10(), el)
    };
    let (base_rms, _) = measure("pad");
    // `PRESET_EXTRA="glass_pad, unison: 2;..."` で上書きした版も測る (負荷の原因の切り分け用。しきい値の判定には入れない)
    let extra: Vec<String> = std::env::var("PRESET_EXTRA")
        .map(|v| v.split(';').map(|x| x.trim().to_string()).collect())
        .unwrap_or_default();
    println!("| preset | RMS dBFS | pad との差 | 描画秒 (13 秒分) | pad 比 |");
    println!("|---|---|---|---|---|");
    let mut bad = vec![];
    for p in presets
        .iter()
        .copied()
        .chain(extra.iter().map(|x| x.as_str()))
    {
        // pad を毎回測り直して比べる (負荷の揺れを打ち消す)
        let (rms, t) = measure(p);
        let base_t = measure("pad").1;
        println!(
            "| {p} | {rms:.1} | {:+.1} | {t:.3} | {:.2} |",
            rms - base_rms,
            t / base_t
        );
        if presets.contains(&p) && ((rms - base_rms).abs() > 3.0 || t > base_t * 2.0) {
            bad.push(p);
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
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
        ahead: 0.0,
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
    x.prune_buses();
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

/// 楽器系の音源の使い方: 25 曲 × ジャンルの使用数と、同じ役割の既存の音との音量差。
/// (トラック or 差し替えたトラック = プリセット, 比べる役割)。曲の中でそのトラックだけを鳴らし、ノートのある小節の RMS を比べる
const INSTRUMENT_USES: &[(&str, &str)] = &[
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
    x.prune_buses();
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
/// 曲全体を描画するので重い。`cargo test --release -- --ignored instrument_usage_and_levels --nocapture`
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
        for &(key, role) in INSTRUMENT_USES {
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
    for &(p, base) in INSTRUMENT_PRESETS {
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

/// 音源の呼び名 (プリセット、無ければ波形。ドラムは種類 / キット)
pub(super) fn inst_key(i: &crate::score::Instrument) -> String {
    match i {
        crate::score::Instrument::Synth(p) => p
            .preset
            .map_or(format!("osc {:?}", p.osc), |x| format!("{x:?}")),
        crate::score::Instrument::Drum(d) => format!("{:?}/{:?}", d.kind, d.kit),
        crate::score::Instrument::Plugin(p) => p.kind.name().to_string(),
    }
}

/// ジャンルの音源の棚卸し (docs/sound_design.md「ジャンル別の音源の現状」)。`GS_GENRE=pianohouse` (既定)、`GS_SEEDS=25` (曲数)、
/// `GS_MIX=2` (曲全体を描画する曲数)。(1) トラック × 音源ごとの曲数と、単体の特徴量の平均 (ドラムは 1 発、他は
/// TIMBRE_PARTS のフレーズ。サイドチェインを外したチェーン込み): 帯域・重心・アタック・-20 / -40 dB までの長さ・
/// キックの基音 (5 / 20 / 60 / 120 ms)、(2) スウィング (16 分の裏の位置、50% = ストレート)、(3) 曲全体とドロップの RMS・帯域。
/// `cargo test --release -- --ignored genre_sound_report --nocapture`
#[test]
#[ignore]
fn genre_sound_report() {
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or(d.into());
    let g: Genre = env("GS_GENRE", "piano-house").parse().unwrap();
    let n: u64 = env("GS_SEEDS", "25").parse().unwrap();
    let nmix: usize = env("GS_MIX", "2").parse().unwrap();
    let seeds: Vec<u64> = SEEDS
        .iter()
        .copied()
        .chain(100..)
        .take(n as usize)
        .collect();
    let songs: Vec<Score> = seeds
        .iter()
        .map(|&s| generate(g, s, &Options::default()))
        .collect();
    let phrase = |track: &str| -> Option<(&str, Follow, i32)> {
        let name = match track {
            "shaker" | "rev_kick" => "hat",
            "ep" | "str" | "pno" | "gtr" | "gtr2" => "chords",
            "pad2" => "pad",
            "sub" | "tri" => "bass",
            "pulse2" | "gtr_lead" => "lead",
            t => t,
        };
        TIMBRE_PARTS
            .iter()
            .find(|p| p.0 == name)
            .map(|p| (p.1, p.2, p.3))
    };
    // (track, 音源) → (曲数, 特徴量の和)
    let mut inv: BTreeMap<(String, String), (usize, Vec<Hit>)> = BTreeMap::new();
    for s in &songs {
        for t in &s.tracks {
            if t.clips.iter().all(|c| c.param.is_some()) {
                continue;
            }
            let e = inv
                .entry((t.name.clone(), inst_key(&t.inst)))
                .or_insert((0, vec![]));
            e.0 += 1;
            if let Some((text, f, o)) = phrase(&t.name)
                && let Some(pcm) = solo_pcm(s, &t.name, text, f, o)
            {
                e.1.push(hit_feats(&pcm));
            }
        }
    }
    println!("## {g:?} ({} 曲)", songs.len());
    println!(
        "| track | 音源 | 曲数 | RMS | <120 / 500 / 2k / 8k / > (dB) | 重心 Hz | アタック ms | -20 / -40 dB ms | 基音 5 / 20 / 60 / 120 ms (Hz) |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    for ((t, k), (cnt, hs)) in &inv {
        if hs.is_empty() {
            println!("| {t} | {k} | {cnt} | | | | | | |");
            continue;
        }
        let n = hs.len() as f64;
        let avg = |f: &dyn Fn(&Hit) -> f64| hs.iter().map(f).sum::<f64>() / n;
        let b: Vec<String> = (0..5)
            .map(|i| format!("{:.0}", avg(&|h| h.bands[i])))
            .collect();
        let f0 = if t.contains("kick") {
            (0..4)
                .map(|i| format!("{:.0}", avg(&|h| h.f0[i])))
                .collect::<Vec<_>>()
                .join(" / ")
        } else {
            String::new()
        };
        println!(
            "| {t} | {k} | {cnt} | {:.1} | {} | {:.0} | {:.1} | {:.0} / {:.0} | {f0} |",
            avg(&|h| h.rms),
            b.join(" / "),
            avg(&|h| h.centroid),
            avg(&|h| h.attack_ms),
            avg(&|h| h.t20_ms),
            avg(&|h| h.t40_ms),
        );
    }
    for tr in ["hat", "ohat", "shaker", "perc", "bass", "chords"] {
        let v: Vec<f64> = songs.iter().filter_map(|s| swing_of(s, tr)).collect();
        if !v.is_empty() {
            println!(
                "スウィング {tr}: {:.1}% ({} 曲)",
                v.iter().sum::<f64>() / v.len() as f64,
                v.len()
            );
        }
    }
    println!(
        "\n| seed | RMS | peak | 曲全体 <120 / 500 / 2k / 8k / > | ドロップ <120 / 500 / 2k / 8k / > | モノ化 |"
    );
    println!("|---|---|---|---|---|---|");
    for (s, seed) in songs.iter().zip(&seeds).take(nmix) {
        let r = crate::render(s).unwrap();
        let m = measure(&r.pcm);
        let fr = &r.meta.bars;
        let mut drop = vec![];
        for sec in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
            let a = fr[sec.at as usize - 1] as usize * 2;
            let e = fr[(sec.at + sec.bars - 1) as usize] as usize * 2;
            drop.extend_from_slice(&r.pcm[a..e.min(r.pcm.len())]);
        }
        let d = measure(&drop);
        let peak = 20.0 * r.pcm.iter().fold(0f32, |m, x| m.max(x.abs())).log10();
        let f = |b: &[f64; 5]| {
            b.iter()
                .map(|x| format!("{x:.1}"))
                .collect::<Vec<_>>()
                .join(" / ")
        };
        println!(
            "| {seed} | {:.1} | {peak:.1} | {} | {} | {:.2} |",
            m.rms_db,
            f(&m.bands),
            f(&d.bands),
            m.mono_db
        );
    }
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

/// ユーロビートのリードのアタック (docs/sound_design.md「ユーロビートのリード」): 曲の lead (音源・チェーン・音量) で
/// 16 分のリフを描画し、頭 25 ms と 25〜80 ms の差・立ち上がり・RMS を音源ごとに平均する。サイドチェイン (4 つ打ちの
/// キック) あり / なし。`cargo test --release -- --ignored euro_attack_report --nocapture`
#[test]
#[ignore]
fn euro_attack_report() {
    let mut by: BTreeMap<String, Vec<(Attack, Attack)>> = BTreeMap::new();
    for seed in 1..=40 {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        // リフは `riff` トラック (euro_split_riff)
        let key = synth_name(&s, "riff").unwrap_or_default();
        let (Some(a), Some(b)) = (
            track_riff(&s, &["riff"], false),
            track_riff(&s, &["riff"], true),
        ) else {
            continue;
        };
        by.entry(key)
            .or_default()
            .push((attack_of(&a), attack_of(&b)));
    }
    println!(
        "| 音源 | 曲 | 頭 − 胴 (dB) | 立ち上がり (ms) | RMS (dBFS) | キックあり: 頭 − 胴 / RMS |"
    );
    println!("|---|---|---|---|---|---|");
    for (k, v) in &by {
        let avg =
            |f: &dyn Fn(&(Attack, Attack)) -> f64| v.iter().map(f).sum::<f64>() / v.len() as f64;
        println!(
            "| {k} | {} | {:.2} | {:.1} | {:.1} | {:.2} / {:.1} |",
            v.len(),
            avg(&|x| x.0.head_db),
            avg(&|x| x.0.rise_ms),
            avg(&|x| x.0.rms),
            avg(&|x| x.1.head_db),
            avg(&|x| x.1.rms),
        );
    }
}

/// 主役 (lead の主旋律、無ければ鍵盤・vox・アルペジオ・コードの順) と伴奏のバランス (docs/sound_design.md「主役の聞き取りやすさ」)。
/// ジャンル × セクションの種類ごとに、主役 − 伴奏 (K 特性)、主役 − ドラム + ベース、帯域ごとの主役 − それ以外、
/// 1k–5k で主役が負ける 50 ms の割合、主役の Side / Mid、キックの瞬間のマスターのゲインの落ち、主役に近いトラックの差。
/// リードのサイドチェインの落ちとディレイ・リバーブの量 (wet) はリードだけを描画し直して比べる。
/// `BAL_SEEDS` (既定 10)・`BAL_GENRE` (例 house)・`BAL_TRACKS=1` (ドラムも含めトラックごとの差を全部出す)・`BAL_ROWS=1` (曲・セクションごとの主役 − 伴奏)。
/// `cargo test --release -- --ignored balance_report --nocapture`
#[test]
#[ignore]
fn balance_report() {
    use crate::fx::FxSpec;
    let n: u64 = std::env::var("BAL_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10);
    let only = std::env::var("BAL_GENRE").ok();
    let all = std::env::var("BAL_TRACKS").is_ok();
    let rows_too = std::env::var("BAL_ROWS").is_ok();
    let genres: Vec<Genre> = GENRES
        .into_iter()
        .filter(|g| {
            only.as_ref()
                .is_none_or(|o| format!("{g:?}").eq_ignore_ascii_case(o))
        })
        .collect();
    let jobs: Vec<(Genre, u64)> = genres
        .iter()
        .flat_map(|&g| (1..=n).map(move |s| (g, s)))
        .collect();
    // リードだけの描画 (サイドチェインの検出元は音量 0 で残す)。サイドチェインを外し、dry ならディレイ・リバーブも外す
    let lead_only = |s: &Score, dry: bool| {
        let mut x = s.clone();
        x.tracks
            .retain(|t| matches!(t.name.as_str(), "lead" | "kick" | "kick_sc"));
        x.prune_buses();
        for t in &mut x.tracks {
            if t.name == "lead" {
                t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
                if dry {
                    for f in &mut t.fx {
                        match f {
                            FxSpec::Delay(d) => d.mix = 0.0,
                            FxSpec::Reverb(r) => r.mix = 0.0,
                            _ => {}
                        }
                    }
                    t.clips.retain(|c| {
                        !c.param.as_deref().is_some_and(|p| {
                            p.starts_with("fx.delay") || p.starts_with("fx.reverb")
                        })
                    });
                }
            } else {
                t.volume = 0.0;
                t.clips.retain(|c| c.param.as_deref() != Some("volume"));
            }
        }
        x
    };
    type Row = (Genre, u64, Vec<SecBal>, f64, f32, f64, f64);
    let one = |g: Genre, seed: u64| -> Row {
        let s = generate(g, seed, &Options::default());
        let st = stems(&s, None);
        let bal = balance(&s, &st);
        // リードが主役のセクションのリードのエネルギー: そのまま / サイドチェイン無し / さらに dry
        let frames: Vec<usize> = st
            .meta
            .sections
            .iter()
            .filter(|m| bal.iter().any(|b| b.bar == m.bar && b.main == "lead"))
            .flat_map(|m| (m.start as usize / BAL_FRAME)..(m.end as usize / BAL_FRAME))
            .collect();
        let energy = |x: &Stems| {
            let i = x.names.iter().position(|n| n == "lead").unwrap();
            frames
                .iter()
                .filter(|&&f| f < x.e[i].len())
                .map(|&f| x.e[i][f][5] as f64)
                .sum::<f64>()
        };
        let (sc_db, wet_db) = if frames.is_empty() {
            (f64::NAN, f64::NAN)
        } else {
            let a = energy(&st);
            let b = energy(&stems(&lead_only(&s, false), None));
            let c = energy(&stems(&lead_only(&s, true), None));
            (db_ratio(a, b), db_ratio(b, c))
        };
        (g, seed, bal, st.rms_db, st.peak, sc_db, wet_db)
    };
    let rows: Vec<Row> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .chunks(jobs.len().div_ceil(8).max(1))
            .map(|c| {
                crate::test_jobs::spawn(sc, move || {
                    c.iter().map(|&(g, s)| one(g, s)).collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    if rows_too {
        for r in &rows {
            for b in &r.2 {
                println!(
                    "{:?} {} {} ({}): 主役−伴奏 {:.1} dB",
                    r.0, r.1, b.label, b.main, b.d_acc
                );
            }
        }
    }
    let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let min = |v: &[f64]| v.iter().cloned().fold(f64::INFINITY, f64::min);
    println!(
        "\n| ジャンル | セクション | 数 | 主役 | 主役−伴奏 平均 (最小) | 主役−ドラム+ベース | 主役−それ以外 <200 / 200–500 / 500–1k / **1k–5k** (最小) / >5k | 1k–5k で負ける割合 | 主役 S/M | マスターの落ち (キック) |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|");
    let mut by: BTreeMap<(String, String), Vec<&SecBal>> = BTreeMap::new();
    for r in &rows {
        for b in &r.2 {
            by.entry((format!("{:?}", r.0), b.label.clone()))
                .or_default()
                .push(b);
        }
    }
    let mut rel_rows = vec![];
    for ((g, label), v) in &by {
        let col = |f: &dyn Fn(&SecBal) -> f64| v.iter().map(|b| f(b)).collect::<Vec<f64>>();
        let mut mains: BTreeMap<&str, usize> = BTreeMap::new();
        for b in v {
            *mains.entry(&b.main).or_default() += 1;
        }
        let mains: Vec<String> = mains.iter().map(|(k, c)| format!("{k} {c}")).collect();
        let d = col(&|b| b.d_acc);
        let bands: Vec<String> = (0..5)
            .map(|k| {
                let c = col(&|b| b.bands[k]);
                if k == 3 {
                    format!("**{:.1}** ({:.1})", avg(&c), min(&c))
                } else {
                    format!("{:.1}", avg(&c))
                }
            })
            .collect();
        println!(
            "| {g} | {label} | {} | {} | {:.1} ({:.1}) | {:.1} | {} | {:.2} | {:.1} | {:.1} |",
            v.len(),
            mains.join(", "),
            avg(&d),
            min(&d),
            avg(&col(&|b| b.d_db)),
            bands.join(" / "),
            avg(&col(&|b| b.masked)),
            avg(&col(&|b| b.side)),
            avg(&col(&|b| b.master_gr)),
        );
        // 主役との差 (トラックごとの平均。鳴っているセクションだけ)
        let mut rel: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
        for b in v {
            for (t, x) in &b.rel {
                rel.entry(t).or_default().push(*x);
            }
        }
        let mut rel: Vec<(&str, f64, usize)> = rel
            .into_iter()
            .filter(|(t, _)| all || ACCOMP.contains(t) || LAYERS.contains(t))
            .map(|(t, x)| (t, avg(&x), x.len()))
            .collect();
        rel.sort_by(|a, b| b.1.total_cmp(&a.1));
        rel_rows.push(format!(
            "| {g} | {label} | {} |",
            rel.iter()
                .take(if all { 99 } else { 6 })
                .map(|(t, x, c)| format!("{t} {x:+.1} ({c})"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    println!(
        "\n| ジャンル | セクション | 主役との差 (dB、K 特性。大きい順、括弧は鳴っているセクション数) |"
    );
    println!("|---|---|---|");
    for r in rel_rows {
        println!("{r}");
    }
    println!(
        "\n| ジャンル | 曲 | RMS (dBFS) 平均 (範囲) | peak 最大 | リードのサイドチェインの落ち (dB) | リードの wet (dB、ディレイ・リバーブ込み − dry) |"
    );
    println!("|---|---|---|---|---|---|");
    for g in &genres {
        let v: Vec<&Row> = rows.iter().filter(|r| r.0 == *g).collect();
        let rms: Vec<f64> = v.iter().map(|r| r.3).collect();
        let sc: Vec<f64> = v.iter().map(|r| r.5).filter(|x| x.is_finite()).collect();
        let wet: Vec<f64> = v.iter().map(|r| r.6).filter(|x| x.is_finite()).collect();
        println!(
            "| {g:?} | {} | {:.1} ({:.1}〜{:.1}) | {:.1} | {:.1} | {:.1} |",
            v.len(),
            avg(&rms),
            min(&rms),
            rms.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
            20.0 * v.iter().map(|r| r.4).fold(0f32, f32::max).log10(),
            avg(&sc),
            avg(&wet),
        );
    }
}

/// テクノの曲ごとの作り (docs/genres.md「テクノ」): BPM・スケール・長さ・セクション・ベースの型・リードの音色・
/// ランブルの有無を 20 曲並べ、集計する。
/// `cargo test --release -- --ignored peaktime_report --nocapture`
#[test]
#[ignore]
fn peaktime_report() {
    use std::collections::BTreeMap;
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    println!("| seed | BPM | キー | 小節 | セクション | ベース | リード | ランブル |");
    println!("|---|---|---|---|---|---|---|---|");
    for seed in 1..=20 {
        let s = generate(Genre::PeakTime, seed, &Options::default());
        let bass = s
            .tracks
            .iter()
            .find(|t| t.name == "bass")
            .and_then(|t| t.clips.iter().find(|p| p.param.is_none() && p.at.bar > 16))
            .map_or("-".into(), |p| p.clip.clone());
        let lead = synth_name(&s, "lead").unwrap_or_default();
        let rumble = s.tracks.iter().any(|t| t.name == "rumble");
        let secs: Vec<String> = s
            .sections
            .iter()
            .map(|x| format!("{:?}{}", x.kind, x.bars))
            .collect();
        println!(
            "| {seed} | {} | {:?} {:?} | {} | {} | {bass} | {lead} | {} |",
            s.tempo[0].bpm,
            s.key[0].root,
            s.key[0].scale,
            s.bars,
            secs.join(" "),
            if rumble { "有" } else { "無" }
        );
        for k in [
            format!("scale {:?}", s.key[0].scale),
            format!("bass {bass}"),
            format!("lead {lead}"),
            format!("rumble {rumble}"),
        ] {
            *count.entry(k).or_default() += 1;
        }
    }
    println!("{count:#?}");
}

/// ベル系・金属系の高音の量 (docs/sound_design.md「ベル系の高音」): 候補のトラックを曲の中で描画し (トラックの音量・チェーン込み、
/// マスター前)、音域、4 kHz / 8 kHz より上のエネルギー比、3.2〜8 kHz の山 (2.5〜3.2 kHz の帯との差)、鳴っている所の
/// 音量 (lead との差) と >4 kHz の量 (lead の >4 kHz との差) を出す。
/// `cargo test --release -- --ignored bell_report --nocapture`
#[test]
#[ignore]
fn bell_report() {
    const NAMES: &[&str] = &[
        "lead", "lead2", "keys", "arp", "vox", "pad", "pad2", "pluck", "perc",
    ];
    let jobs: Vec<(Genre, u64)> = GENRES
        .into_iter()
        .flat_map(|g| {
            let extra = matches!(g, Genre::PianoHouse | Genre::Uplifting) as u64 * 6;
            SEEDS
                .into_iter()
                .chain(100..100 + extra)
                .map(move |s| (g, s))
        })
        .collect();
    let rows: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| crate::test_jobs::spawn(sc, move || bell_rows(g, seed, NAMES)))
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!(
        "| genre | seed | track | 音源 | MIDI | 音量 (lead 比) | >4k | >8k | 3.2–8k の山 | >4k の量 (lead 比) |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for r in rows {
        println!("{r}");
    }
}

/// ベル系の音色を変えたジャンル (ハウス・トランス・big room・ユーロビート) × 5 曲の RMS と peak (dBFS)。
/// `cargo test --release -- --ignored bell_loudness --nocapture`
#[test]
#[ignore]
fn bell_loudness() {
    let jobs: Vec<(Genre, u64)> = [
        Genre::PianoHouse,
        Genre::Uplifting,
        Genre::Bigroom,
        Genre::Eurobeat,
    ]
    .into_iter()
    .flat_map(|g| SEEDS.map(|s| (g, s)))
    .collect();
    let rows: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(g, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    format!(
                        "| {g:?} | {seed} | {:.1} | {:.1} |",
                        rms_db(&pcm),
                        20.0 * peak.log10()
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("| genre | seed | RMS dBFS | peak dBFS |\n|---|---|---|---|");
    for r in rows {
        println!("{r}");
    }
}

fn bell_rows(g: Genre, seed: u64, names: &[&str]) -> Vec<String> {
    let s = generate(g, seed, &Options::default());
    let (idx, hf) = track_hf(&s, names);
    let lead = idx.iter().position(|&i| s.tracks[i].name == "lead");
    let (lead_lv, lead_hi) = lead.map_or((1.0, 1.0), |l| (hf[l].active, hf[l].above[3]));
    idx.iter()
        .enumerate()
        .map(|(t, &i)| {
            let name = &s.tracks[i].name;
            let (lo, hi) = stats::expand(&s, name)
                .iter()
                .fold((i32::MAX, i32::MIN), |a, e| (a.0.min(e.midi), a.1.max(e.midi)));
            let src = synth_name(&s, name).unwrap_or_else(|| "drum".into());
            format!(
                "| {g:?} | {seed} | {name} | {src} | {lo}–{hi} | {:+.1} | {:.1} | {:.1} | {:+.1} | {:+.1} |",
                db_ratio(hf[t].active, lead_lv),
                hf[t].ratio_db(4000.0),
                hf[t].ratio_db(8000.0),
                hf[t].peak_3k8k(),
                db_ratio(hf[t].above[3], lead_hi),
            )
        })
        .collect()
}

/// ユーロビートのオーケストラヒットを曲の中で測る (docs/genres/eurobeat.md 7 章): 曲の最初のドロップ頭の
/// 1 発 (`fx_orch_hit`) の小節を、orch の層 (`orch` と `orch_*`) だけ / それ以外だけでマスター無しに描画し、層の 1 発の帯域
/// (<200 / 200–500 / 500–2k / 2k–8k / >8k、dB)・頭 (発音から 30 ms) と胴 (30〜300 ms) の差・-20 / -40 dB までの時間・発音から 200〜600 ms の平均の量 (頭 30 ms との差、残響の量)・幅 (Side / Mid)
/// と、頭 250 ms のそれ以外のトラックとの差 (全体 / <200 / 200–500)、頭 30 ms の 4〜10 kHz の割合 (頭 30 ms の全体比、金属的な
/// アタック)、曲のリバーブの本数 (`sound_chains` が数えるもの) を出す。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored euro_orch_song_report --nocapture`
#[test]
#[ignore]
fn euro_orch_song_report() {
    println!(
        "| seed | 層 | <200 | 200–500 | 500–2k | 2k–8k | >8k | 頭−胴 dB | -20 dB ms | -40 dB ms | 尾 200–600 | S/M dB | 対その他 | 対その他 <200 | 対その他 200–500 | 頭 4–10k | リバーブ |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let is_orch = |n: &str| n == "orch" || n.starts_with("orch_");
    for seed in SEEDS {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let Some(bar) = s
            .tracks
            .iter()
            .filter(|t| t.name == "orch")
            .flat_map(|t| &t.clips)
            .find(|p| p.clip == "fx_orch_hit")
            .map(|p| p.at.bar)
        else {
            continue;
        };
        let part_at = |keep: &dyn Fn(&str) -> bool, bar: u32, len: usize| {
            let mut x = s.clone();
            x.tracks.retain(|t| keep(&t.name));
            x.prune_buses();
            // 相手のトラックが残っていないサイドチェイン・duck は外す (orch 側はキック、それ以外は orch を見るものがある)
            let names: Vec<String> = x.tracks.iter().map(|t| t.name.clone()).collect();
            for t in &mut x.tracks {
                t.fx.retain(|f| {
                    f.source()
                        .is_none_or(|x| x.is_empty() || names.iter().any(|n| n == x))
                });
            }
            x.master.fx.clear();
            x.master.clips.clear();
            x.master.volume = 0.25;
            let pcm = crate::render(&x).unwrap().pcm;
            let st = ((bar - 1) as f64 * 4.0 * 60.0 / s.tempo[0].bpm * 48_000.0) as usize * 2;
            pcm[st.min(pcm.len())..(st + len).min(pcm.len())].to_vec()
        };
        let part = |keep: &dyn Fn(&str) -> bool| part_at(keep, bar, 96_000);
        let (o, r) = (part(&is_orch), part(&|n| !is_orch(n)));
        let mono = |p: &[f32]| -> Vec<f32> { p.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect() };
        let e = |x: &[f32]| {
            x.iter()
                .map(|v| (*v as f64).powi(2))
                .sum::<f64>()
                .max(1e-12)
        };
        let db = |a: f64, b: f64| 10.0 * (a / b).log10();
        let om = mono(&o);
        let tot = e(&om);
        let below: Vec<f64> = [200.0, 500.0, 2000.0, 8000.0]
            .iter()
            .map(|&f| e(&lowpass(&om, f)))
            .collect();
        let bands = [
            db(below[0], tot),
            db(below[1] - below[0], tot),
            db(below[2] - below[1], tot),
            db(below[3] - below[2], tot),
            db(tot - below[3], tot),
        ];
        let on = om.iter().position(|v| v.abs() > 1e-4).unwrap_or(0);
        let ms = |a: usize, b: usize| {
            e(&om[(on + a * 48).min(om.len())..(on + b * 48).min(om.len())]) / (b - a) as f64
        };
        let h = hit_feats(&o);
        let (mut mid, mut side) = (0f64, 0f64);
        for f in o.chunks(2) {
            mid += (0.5 * (f[0] + f[1]) as f64).powi(2);
            side += (0.5 * (f[0] - f[1]) as f64).powi(2);
        }
        // 頭 250 ms (発音から) のそれ以外のトラックとの差
        let w = |p: &[f32]| mono(p)[on.min(om.len())..(on + 12_000).min(om.len())].to_vec();
        let (ow, rw) = (w(&o), w(&r));
        let lo = |x: &[f32], f: f32| e(&lowpass(x, f));
        let layers = s.tracks.iter().filter(|t| is_orch(&t.name)).count();
        let head = &om[on.min(om.len())..(on + 1440).min(om.len())];
        let metal = db(lo(head, 10_000.0) - lo(head, 4000.0), e(head));
        let reverbs = s
            .tracks
            .iter()
            .filter(|t| t.name != "rumble" && !t.name.starts_with("chime_"))
            .flat_map(|t| &t.fx)
            .filter(|f| matches!(f, crate::fx::FxSpec::Reverb(_)))
            .count();
        println!(
            "| {seed} | {layers} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.0} | {:.0} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {metal:.1} | {reverbs} |",
            bands[0],
            bands[1],
            bands[2],
            bands[3],
            bands[4],
            db(ms(0, 30), ms(30, 300)),
            h.t20_ms,
            h.t40_ms,
            db(ms(200, 600), ms(0, 30)),
            db(side, mid),
            db(e(&ow), e(&rw)),
            db(lo(&ow, 200.0), lo(&rw, 200.0)),
            db(
                lo(&ow, 500.0) - lo(&ow, 200.0),
                lo(&rw, 500.0) - lo(&rw, 200.0)
            ),
        );
        // 8 分の合いの手 (3・4 拍目に 8 分 × 4) の 2〜4 打目の直前 20 ms に残る前の音 (打の頭 30 ms との差、dB)。余韻が次の打に被る量
        if let Some(c) = s
            .tracks
            .iter()
            .filter(|t| t.name == "orch")
            .flat_map(|t| &t.clips)
            .find(|p| p.clip.starts_with("fx_orch_call8") && p.at.beat == 1.0)
        {
            let m = mono(&part_at(&is_orch, c.at.bar, 4 * 96_000));
            let beat = 60.0 / s.tempo[0].bpm * 48_000.0;
            let res: Vec<String> = [3.5f64, 4.0, 4.5]
                .iter()
                .map(|b| {
                    let at = ((b - 1.0) * beat) as usize;
                    let pre = &m[(at - 960).min(m.len())..at.min(m.len())];
                    let post = &m[at.min(m.len())..(at + 1440).min(m.len())];
                    format!("{:.1}", db(e(pre) / 960.0, e(post) / 1440.0))
                })
                .collect();
            println!("|   | 8 分の合いの手の前の音の残り | {} |", res.join(" / "));
        }
        // IBGM_ORCH_LAYERS=1 で層ごと (その層だけを描いた 1 発の帯域と、層全体に対する大きさ・-20 dB までの時間)
        if std::env::var("IBGM_ORCH_LAYERS").is_ok() {
            for t in s.tracks.iter().filter(|t| is_orch(&t.name)) {
                let p = part(&|n| n == t.name);
                let m = mono(&p);
                let all = e(&m);
                let b: Vec<f64> = [200.0, 500.0, 2000.0, 8000.0]
                    .iter()
                    .map(|&f| e(&lowpass(&m, f)))
                    .collect();
                println!(
                    "|   | {} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | 対層全体 {:.1} | {:.0} |",
                    t.name,
                    db(b[0], all),
                    db(b[1] - b[0], all),
                    db(b[2] - b[1], all),
                    db(b[3] - b[2], all),
                    db(all - b[3], all),
                    db(all, tot),
                    hit_feats(&p).t20_ms
                );
            }
        }
    }
}

/// オーケストラヒット (orch トラック) の 1 発の特徴: 曲の orch トラック (音源・チェーン・音量) で `transition::ORCH_HIT` を
/// 145 BPM・コード 1 でソロ描画し、帯域 (<120 / 120–500 / 500–2k / 2k–8k / >8k、dB)・重心・立ち上がり・-20 dB までの時間・
/// 4 kHz / 8 kHz より上の比を出す。`cargo test --release -- --ignored orch_hit_report --nocapture`
#[test]
#[ignore]
fn orch_hit_report() {
    println!(
        "| seed | 音源 | RMS | <120 | 120–500 | 500–2k | 2k–8k | >8k | 重心 Hz | 立ち上がり ms | -20 dB ms | >4k | >8k |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for seed in SEEDS.iter().copied().chain(100..105) {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let Some(pcm) = solo_pcm(&s, "orch", transition::ORCH_HIT, Follow::Chord, 0) else {
            continue;
        };
        let h = hit_feats(&pcm);
        let mut hf = Hf::new();
        hf.push_stereo(&pcm);
        let b = h.bands;
        println!(
            "| {seed} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.0} | {:.1} | {:.0} | {:.1} | {:.1} |",
            synth_name(&s, "orch").unwrap_or_default(),
            h.rms,
            b[0],
            b[1],
            b[2],
            b[3],
            b[4],
            h.centroid,
            h.attack_ms,
            h.t20_ms,
            hf.ratio_db(4000.0),
            hf.ratio_db(8000.0)
        );
    }
}

/// 展開の直前の合いの手 (`transition::orch_fills`) の音量と帯域: ユーロビート・big room・トランス・ニューディスコ × 5 曲を、合いの手と
/// その後の頭の 1 発を外した版と描画し、曲全体の RMS・peak と、合いの手の小節 + 次の小節の 1 拍目の区間の帯域 (<120 / 120–500 /
/// 500–2k / 2k–8k / >8k の増え方、dB)・4 kHz より上の比・3.2〜8 kHz の山 (`Hf::peak_3k8k`)・モノラル化での低下を前後で出す。
/// `cargo test --release -- --ignored orch_fill_report --nocapture`
#[test]
#[ignore]
fn orch_fill_report() {
    println!(
        "| genre | seed | RMS 前 → 後 | peak 後 | か所 | 帯域の増え方 <120 / 120–500 / 500–2k / 2k–8k / >8k | >4k 前 → 後 | 3–8k の山 前 → 後 | モノラル 前 → 後 | 1 発の RMS |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|");
    let jobs: Vec<(Genre, u64)> = [
        Genre::Eurobeat,
        Genre::Bigroom,
        Genre::Uplifting,
        Genre::NuDisco,
        Genre::Psytrance,
    ]
    .into_iter()
    .flat_map(|g| SEEDS.map(|s| (g, s)))
    .collect();
    let rows: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let fills: Vec<u32> = s
                        .tracks
                        .iter()
                        .filter(|t| t.name == "orch")
                        .flat_map(|t| &t.clips)
                        .filter(|c| c.clip.starts_with("fx_orch_fill"))
                        .map(|c| c.at.bar)
                        .collect();
                    if fills.is_empty() {
                        return None;
                    }
                    let mut s0 = s.clone();
                    for t in s0.tracks.iter_mut().filter(|t| t.name == "orch") {
                        t.clips.retain(|c| {
                            !c.clip.starts_with("fx_orch_fill")
                                && !(c.clip == "fx_orch_hit" && fills.contains(&(c.at.bar - 1)))
                        });
                    }
                    let a = crate::render(&s).unwrap().pcm;
                    let b = crate::render(&s0).unwrap().pcm;
                    let bar = (4.0 * 60.0 / s.tempo[0].bpm * 48_000.0) as usize * 2;
                    let win = |pcm: &[f32]| -> Vec<f32> {
                        fills
                            .iter()
                            .flat_map(|&x| {
                                let st = (x as usize - 1) * bar;
                                // 合いの手の小節 + 次の小節の 1 拍目 (ステレオの組を崩さない長さ)
                                let e = st + bar / 2 * 5 / 4 * 2;
                                pcm[st.min(pcm.len())..e.min(pcm.len())].to_vec()
                            })
                            .collect()
                    };
                    let (wa, wb) = (win(&a), win(&b));
                    let (ma, mb) = (measure(&wa), measure(&wb));
                    let (mut ha, mut hb) = (Hf::new(), Hf::new());
                    ha.push_stereo(&wa);
                    hb.push_stereo(&wb);
                    let band = |m: &Mix, i: usize| m.rms_db + m.bands[i];
                    let peak = a.iter().fold(0f32, |m, x| m.max(x.abs()));
                    let one = solo_pcm(&s, "orch", transition::ORCH_HIT, Follow::Chord, 0)
                        .map_or(f64::NAN, |x| rms_db(&x));
                    Some(format!(
                        "| {g:?} | {seed} | {:.1} → {:.1} | {:.1} | {} | {} | {:.1} → {:.1} | {:.1} → {:.1} | {:.2} → {:.2} | {one:.1} |",
                        rms_db(&b),
                        rms_db(&a),
                        20.0 * (peak as f64).log10(),
                        fills.len(),
                        (0..5)
                            .map(|i| format!("{:+.1}", band(&ma, i) - band(&mb, i)))
                            .collect::<Vec<_>>()
                            .join(" / "),
                        hb.ratio_db(4000.0),
                        ha.ratio_db(4000.0),
                        hb.peak_3k8k(),
                        ha.peak_3k8k(),
                        mb.mono_db,
                        ma.mono_db
                    ))
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().unwrap()).collect()
    });
    for r in rows {
        println!("{r}");
    }
}

/// オケヒの使われ方 (作曲だけ、全ジャンル × 40 曲): オケヒの鳴る曲の割合・1 曲の打の数・区間ごとの打の数・音源と、
/// clip の打の型 (16 分の升。`x` が打) ごとの数、合いの手の小節で同時に鳴るもの (スネアのフィル・返し・キックのリズム変化)。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored orch_census --nocapture`
#[test]
#[ignore]
fn orch_census() {
    for g in heavy_genres() {
        let (mut songs, mut hits) = (0, 0);
        let mut secs: BTreeMap<String, usize> = BTreeMap::new();
        let mut inst: BTreeSet<String> = BTreeSet::new();
        let mut grids: BTreeMap<String, usize> = BTreeMap::new();
        let mut with: BTreeMap<String, usize> = BTreeMap::new();
        for seed in 1..=40 {
            let s = generate(g, seed, &Options::default());
            for pl in s
                .tracks
                .iter()
                .filter(|t| t.name == "orch")
                .flat_map(|t| &t.clips)
                .filter(|p| p.param.is_none())
            {
                let c = &s.clips[&pl.clip];
                let mut grid = vec![b'.'; (c.body_len() * 4.0) as usize];
                let mut b = 0.0;
                for tok in &c.notes.as_ref().unwrap().0 {
                    match tok {
                        crate::score::Token::Note { dur, .. } => {
                            grid[(b * 4.0) as usize] = b'x';
                            b += dur;
                        }
                        crate::score::Token::Rest { dur } => b += dur,
                        crate::score::Token::Bar => {}
                    }
                }
                let name = pl.clip.split("_q").next().unwrap();
                let grid = String::from_utf8(grid).unwrap();
                *grids.entry(format!("{name} {grid}")).or_default() += 1;
                let call = name.starts_with(transition::ORCH_CALL_PREFIX);
                if name.starts_with("fx_orch_fill") || call {
                    let on = |f: &dyn Fn(&str, &str) -> bool| {
                        s.tracks.iter().any(|t| {
                            t.clips.iter().any(|c| {
                                let a = beat_of(c.at);
                                let e = a + s.clips[&c.clip].body_len() * c.loops as f64;
                                let x = beat_of(pl.at);
                                c.param.is_none() && a < x + 4.0 && e > x && f(&t.name, &c.clip)
                            })
                        })
                    };
                    let k = [
                        ("フィル", on(&|t, c| t == "snare" && c.starts_with("fill"))),
                        ("返し", on(&|_, c| c.starts_with("fill_reply"))),
                        ("キック", on(&|t, c| t == "kick" && c.starts_with("acc_"))),
                    ]
                    .iter()
                    .filter(|x| x.1)
                    .map(|x| x.0)
                    .collect::<Vec<_>>()
                    .join("+");
                    let k = if call { format!("4 小節 {k}") } else { k };
                    *with.entry(k).or_default() += 1;
                }
            }
            let h = stats::chord_hits(&s, "orch");
            if h.is_empty() {
                continue;
            }
            songs += 1;
            hits += h.len();
            inst.extend(synth_name(&s, "orch"));
            for (b, ..) in h {
                let bar = (b / 4.0) as u32 + 1;
                let x = s.sections.iter().rfind(|x| x.at <= bar).unwrap();
                *secs.entry(format!("{:?}", x.kind)).or_default() += 1;
            }
        }
        if songs > 0 {
            println!(
                "{g:?}: {songs}/40 曲・1 曲 {:.1} 打・{secs:?}・{inst:?}",
                hits as f64 / songs as f64
            );
            println!("  型 {grids:?}\n  合いの手と同じ小節 {with:?}");
        }
    }
}

/// オケヒのティンパニ (`parts::timpani`) の有無の比較 (`IBGM_GENRES` のジャンル × オケヒのある曲を seed 1 から 4 曲)。
/// 最初の 24 打をまとめて (描くのもそこまで)、マスター前のトラックのまとまりごとの大きさを比べる。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored orch_timp_report --nocapture`
#[test]
#[ignore]
fn orch_timp_report() {
    println!(
        "| genre | seed | オケヒ 80–200 | 200–400 | 頭 30 ms | キック+ベース 80–200 | 200–400 | キックの頭 − ほか 頭 30 ms | <100 | 主旋律 − ほかの上物とオケヒ 250 ms | マスターの増減 打 | RMS | peak |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let jobs: Vec<(Genre, u64)> = heavy_genres()
        .into_iter()
        .flat_map(|g| {
            let hit = move |s: &u64| {
                let s = generate(g, *s, &Options::default());
                s.tracks.iter().any(|t| t.name == "orch")
            };
            (1..=12).filter(hit).take(4).map(move |s| (g, s))
        })
        .collect();
    let rows: Vec<Option<String>> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let on: Vec<usize> = stats::chord_hits(&s, "orch")
                        .iter()
                        .take(24)
                        .map(|h| (h.0 * 60.0 / s.tempo[0].bpm * 48_000.0) as usize)
                        .collect();
                    if on.is_empty() {
                        return None;
                    }
                    let mut s0 = s.clone();
                    s0.tracks.retain(|t| t.name != "orch_timp");
                    let [a, b] = [&s0, &s].map(|s| orch_mix(s, &on));
                    let cols: Vec<String> = a
                        .iter()
                        .zip(&b)
                        .map(|(a, b)| format!("{a:.1} → {b:.1}"))
                        .collect();
                    Some(format!("| {g:?} | {seed} | {} |", cols.join(" | ")))
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for r in rows.into_iter().flatten() {
        println!("{r}");
    }
}

/// 変わり目とサビ・リフの 4 小節ごとの合いの手の小節の値 (`IBGM_GENRES` のジャンル × 合いの手のある曲を seed 1 から 4 曲。曲全体を描く)。刻みの前後は、
/// `ORCH_CHOP` を 0 にした版の出力と同じ小節の行を並べて見る。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored orch_fill_bars_report --nocapture`
#[test]
#[ignore]
fn orch_fill_bars_report() {
    println!(
        "| genre | seed | 曲の RMS | 小節 | 形 | 小節の RMS | peak | オケヒ 小節 | 頭 30 ms | 80–200 打 | 谷の深さ 80–200 | 谷の深さ 全体 | キックの頭 − ほか | 主旋律 − (上物 + オケヒ) |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let jobs: Vec<(Genre, u64)> = heavy_genres()
        .into_iter()
        .flat_map(|g| {
            let fill = move |s: &u64| {
                let s = generate(g, *s, &Options::default());
                s.clips.keys().any(|c| c.starts_with("fx_orch_fill"))
            };
            (1..=12).filter(fill).take(4).map(move |s| (g, s))
        })
        .collect();
    let rows: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| crate::test_jobs::spawn(sc, move || fill_bars(g, seed)))
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    for r in rows {
        println!("{r}");
    }
}

fn fill_bars(g: Genre, seed: u64) -> Vec<String> {
    let s = generate(g, seed, &Options::default());
    let (m, out) = orch_stems(&s, usize::MAX);
    let beat = 60.0 / s.tempo[0].bpm * 48_000.0;
    let at = |b: f64| (b * beat) as usize;
    let db = |e: f64| 10.0 * e.max(1e-12).log10();
    let pow = |x: &[f32], a: usize, n: usize| -> f64 {
        let w = &x[a.min(x.len())..(a + n).min(x.len())];
        w.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / w.len().max(1) as f64
    };
    let sum = |ks: &[usize]| -> Vec<f32> {
        (0..m[0].len())
            .map(|i| ks.iter().map(|&k| m[k][i]).sum())
            .collect()
    };
    let (o, up, rest) = (&m[0], sum(&[0, 4]), sum(&[0, 2, 3, 4]));
    let (hi, lo) = (lowpass(o, 200.0), lowpass(o, 80.0));
    let low: Vec<f32> = hi.iter().zip(&lo).map(|(a, b)| a - b).collect();
    let post = mono(&out);
    let hits = stats::chord_hits(&s, "orch");
    let t = s.tracks.iter().find(|t| t.name == "orch").unwrap();
    t.clips
        .iter()
        .filter(|c| {
            c.clip.starts_with("fx_orch_fill") || c.clip.starts_with(transition::ORCH_CALL_PREFIX)
        })
        .map(|c| {
            let b0 = beat_of(c.at);
            let on: Vec<f64> = hits
                .iter()
                .map(|h| h.0)
                .filter(|b| (b0..b0 + 4.0).contains(b))
                .collect();
            // 谷: 打と次の打の間が 8 分以上の所の、次の打の直前の 40 ms。深さは打の頭 80 ms との差
            let mut ends = on[1..].to_vec();
            ends.push(b0 + 4.0);
            let depth = |x: &[f32]| -> f64 {
                let gaps: Vec<f64> = on
                    .iter()
                    .zip(&ends)
                    .filter(|(a, e)| *e - *a > 0.4)
                    .map(|(_, e)| pow(x, at(*e) - 2880, 1920))
                    .collect();
                let hit = on.iter().map(|b| pow(x, at(*b), 3840)).sum::<f64>() / on.len() as f64;
                db(hit) - db(gaps.iter().sum::<f64>() / gaps.len().max(1) as f64)
            };
            let heads = |x: &[f32]| (0..4).map(|k| pow(x, at(b0 + k as f64), 1440)).sum::<f64>();
            let (a, n) = (at(b0), at(4.0));
            let peak = out[a * 2..((a + n) * 2).min(out.len())]
                .iter()
                .fold(0f32, |a, v| a.max(v.abs()));
            let head = on.iter().map(|b| pow(o, at(*b), 1440)).sum::<f64>() / on.len() as f64;
            let tone = on.iter().map(|b| pow(&low, at(*b), 3840)).sum::<f64>() / on.len() as f64;
            format!(
                "| {g:?} | {seed} | {:.2} | {} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} |",
                rms_db(&out),
                c.at.bar,
                c.clip,
                db(pow(&post, a, n)),
                20.0 * (peak as f64).log10(),
                db(pow(o, a, n)),
                db(head),
                db(tone),
                depth(&low),
                depth(o),
                db(heads(&m[1])) - db(heads(&rest)),
                db(pow(&m[3], a, n)) - db(pow(&up, a, n)),
            )
        })
        .collect()
}

/// [`orch_timp_report`] の 1 曲の値 (打の頭 `on` の窓をまとめる)
fn orch_mix(s: &Score, on: &[usize]) -> [f64; 11] {
    // 最後に数える打の 1 秒後まで
    let (m, out) = orch_stems(s, on.iter().max().map_or(0, |o| o + 48_000));
    let sum = |ks: &[usize]| -> Vec<f32> {
        (0..m[0].len())
            .map(|i| ks.iter().map(|&k| m[k][i]).sum())
            .collect()
    };
    let win = |x: &[f32], ms: usize| -> f64 {
        let e: f64 = on
            .iter()
            .flat_map(|&o| &x[o.min(x.len())..(o + ms * 48).min(x.len())])
            .map(|v| (*v as f64).powi(2))
            .sum();
        10.0 * (e / (on.len() * ms * 48) as f64).max(1e-12).log10()
    };
    // 帯域の大きさは低域通過の量の差で
    let band = |x: &[f32], lo: f32, hi: f32| -> f64 {
        let e = |f: f32| 10f64.powf(win(&lowpass(x, f), 250) / 10.0);
        10.0 * (e(hi) - e(lo)).max(1e-12).log10()
    };
    let low = sum(&[1, 2]);
    let kick_rest = sum(&[0, 2, 3, 4]);
    let (o, kick) = (&m[0], &m[1]);
    let pre = sum(&[0, 1, 2, 3, 4]);
    let post = mono(&out);
    let peak = out.iter().fold(0f32, |a, v| a.max(v.abs()));
    [
        band(o, 80.0, 200.0),
        band(o, 200.0, 400.0),
        win(o, 30),
        band(&low, 80.0, 200.0),
        band(&low, 200.0, 400.0),
        win(kick, 30) - win(&kick_rest, 30),
        win(&lowpass(kick, 100.0), 30) - win(&lowpass(&kick_rest, 100.0), 30),
        win(&m[3], 250) - win(&sum(&[0, 4]), 250),
        win(&post, 250) - win(&pre, 250),
        rms_db(&out),
        20.0 * (peak as f64).log10(),
    ]
}

/// `end` サンプルまで (曲の終わりまで) 描いた、マスター前のまとまりごとのモノラルと、マスターの後のステレオ
fn orch_stems(s: &Score, end: usize) -> (Vec<Vec<f32>>, Vec<f32>) {
    // まとまり: 0 オケヒ、1 キック、2 ベース、3 主旋律、4 ほか
    let kind = |n: &str| match n {
        _ if n == "orch" || n.starts_with("orch_") => 0,
        "kick" => 1,
        "bass" | "sub" => 2,
        _ if n.starts_with("lead") || n.starts_with("riff") || n.starts_with("vox") => 3,
        _ => 4,
    };
    let group = by_input(
        s,
        &s.tracks.iter().map(|t| kind(&t.name)).collect::<Vec<_>>(),
    );
    let mut r = crate::render::Renderer::new(s).unwrap();
    let total = end.min(r.meta().total_frames as usize);
    let mut out = vec![0.0; total * 2];
    let mut st = vec![vec![0.0; 9600]; 5];
    let mut all = vec![vec![]; 5];
    let mut at = 0;
    while at < total {
        let k = (total - at).min(4800);
        let k = r.render_stems(&mut out[at * 2..(at + k) * 2], &group, &mut st);
        if k == 0 {
            break;
        }
        for (a, x) in all.iter_mut().zip(&st) {
            a.extend_from_slice(&x[..k * 2]);
        }
        at += k;
    }
    let m = all.iter().map(|x| mono(x)).collect();
    (m, out)
}

fn mono(x: &[f32]) -> Vec<f32> {
    x.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect()
}

/// ユーロビート 10 曲の RMS と peak (dBFS)。`cargo test --release -- --ignored euro_loudness --nocapture`
#[test]
#[ignore]
fn euro_loudness() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..105).collect();
    let rows: Vec<(u64, f64, f64, Mix)> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(Genre::Eurobeat, seed, &Options::default());
                    let pcm = crate::render(&s).unwrap().pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    let m = measure(&pcm);
                    (seed, rms_db(&pcm), 20.0 * (peak as f64).log10(), m)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "| seed | RMS dBFS | peak dBFS | <120 | 120–500 | 2k–8k | >8k | モノラル化 |\n|---|---|---|---|---|---|---|---|"
    );
    for (seed, r, p, m) in &rows {
        println!(
            "| {seed} | {r:.2} | {p:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |",
            m.bands[0], m.bands[1], m.bands[3], m.bands[4], m.mono_db
        );
    }
    let (lo, hi) = rows
        .iter()
        .fold((f64::MAX, f64::MIN), |a, r| (a.0.min(r.1), a.1.max(r.1)));
    let mean = rows.iter().map(|r| r.1).sum::<f64>() / rows.len() as f64;
    println!("RMS {lo:.2}〜{hi:.2} (幅 {:.2}、平均 {mean:.2})", hi - lo);
}

/// リバースシンバル (rev_crash) の長さの分布・高域・重なり。ジャンル × 3 曲 (seed 1〜3) で、
/// (1) 長さ (拍) ごとの数、(2) rev_crash の寄与の >4k・>8k の全体比と、曲全体の >4k・>8k に占める割合、
/// (3) 曲の RMS / peak、(4) 吸い込みの区間に重なるライザー・スネアのロール・メロディのロール・ウインドチャイムの数と、
/// rev_crash の入力ゲインを絞るギャップの数を出す。`cargo test --release -- --ignored rev_crash_report --nocapture`
#[test]
#[ignore]
fn rev_crash_report() {
    let jobs: Vec<(Genre, u64)> = GENRES
        .into_iter()
        .filter(|&g| g != Genre::Chiptune)
        .flat_map(|g| [1, 2, 3].map(|s| (g, s)))
        .collect();
    let rows: Vec<(Genre, BTreeMap<u32, usize>, String)> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| crate::test_jobs::spawn(sc, move || rev_crash_row(g, seed)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "| genre | seed | 長さ (拍×数) | rev >4k | rev >8k | 曲の >4k に占める | 曲の >8k に占める | RMS | peak | 重なり (riser/roll/mroll/chime) | ギャップ |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    let mut dist: BTreeMap<String, BTreeMap<u32, usize>> = BTreeMap::new();
    for (g, d, r) in rows {
        for (k, n) in d {
            *dist
                .entry(format!("{g:?}"))
                .or_default()
                .entry(k)
                .or_default() += n;
        }
        println!("{r}");
    }
    for (g, d) in dist {
        println!("{g}: {d:?}");
    }
}

fn rev_crash_row(g: Genre, seed: u64) -> (Genre, BTreeMap<u32, usize>, String) {
    let s = generate(g, seed, &Options::default());
    let mut lens: BTreeMap<u32, usize> = BTreeMap::new();
    let mut ov = [0usize; 4];
    let mut gaps = 0;
    let bars_of = |n: &str| note_bars(&s, n);
    let riser = bars_of("riser");
    let mroll: BTreeSet<u32> = bars_of("rlead").union(&bars_of("rkeys")).copied().collect();
    let chime: BTreeSet<u32> = bars_of("chime_up")
        .union(&bars_of("chime_down"))
        .copied()
        .collect();
    let roll: BTreeSet<u32> = s
        .tracks
        .iter()
        .filter(|t| t.name == "snare")
        .flat_map(|t| &t.clips)
        .filter(|p| p.param.is_none() && p.clip.starts_with("roll"))
        .flat_map(|p| {
            let n = (s.clips[&p.clip].body_len() / 4.0).ceil() as u32 * p.loops;
            p.at.bar..p.at.bar + n
        })
        .collect();
    if let Some(t) = s.tracks.iter().find(|t| t.name == "rev_crash") {
        for p in &t.clips {
            if p.param.is_some() {
                gaps += p.clip.starts_with("gap_in") as usize;
                continue;
            }
            let beats = s.clips[&p.clip].len();
            *lens.entry(beats as u32).or_default() += 1;
            let from = p.at.bar - (beats / 4.0).ceil() as u32;
            let win: Vec<u32> = (from..p.at.bar).collect();
            for (i, set) in [&riser, &roll, &mroll, &chime].iter().enumerate() {
                ov[i] += win.iter().any(|b| set.contains(b)) as usize;
            }
        }
    }
    let (idx, hf) = track_hf(&s, &["rev_crash"]);
    let pcm = crate::render(&s).unwrap().pcm;
    let mut mix = Hf::new();
    mix.push_stereo(&pcm);
    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
    let (r4, r8, s4, s8) = if idx.is_empty() {
        (f64::NAN, f64::NAN, f64::NAN, f64::NAN)
    } else {
        let h = &hf[0];
        (
            h.ratio_db(4000.0),
            h.ratio_db(8000.0),
            db_ratio(h.above[3], mix.above[3]),
            db_ratio(h.above[6], mix.above[6]),
        )
    };
    let ls: Vec<String> = lens.iter().map(|(k, n)| format!("{k}×{n}")).collect();
    let row = format!(
        "| {g:?} | {seed} | {} | {r4:.1} | {r8:.1} | {s4:.1} | {s8:.1} | {:.2} | {:.2} | {}/{}/{}/{} | {gaps} |",
        ls.join(" "),
        rms_db(&pcm),
        20.0 * (peak as f64).log10(),
        ov[0],
        ov[1],
        ov[2],
        ov[3]
    );
    (g, lens, row)
}

/// 曲ごとに何が変わるか (docs/sound_design.md「曲ごとの音色の揺らぎ」): ジャンル × 10 曲 (seed 1〜10) で、トラックごとに
/// 出てくる曲の数と、音源の呼び名 (プリセット / ドラムの種類)・音源の全パラメータ・チェーンの並び (種類)・チェーンの全パラメータ・
/// 音量のそれぞれの種類の数を出す。`cargo test --release -- --ignored variety_report --nocapture`
#[test]
#[ignore]
fn variety_report() {
    use crate::score::Instrument;
    for g in GENRES {
        let mut m: BTreeMap<String, (usize, [BTreeSet<String>; 5])> = BTreeMap::new();
        for seed in 1..=10 {
            let s = generate(g, seed, &Options::default());
            for t in &s.tracks {
                let e = m.entry(t.name.clone()).or_default();
                e.0 += 1;
                let name = match &t.inst {
                    Instrument::Synth(p) => p
                        .preset
                        .map_or(format!("osc {:?}", p.osc), |x| format!("{x:?}")),
                    Instrument::Drum(d) => format!("{:?}/{:?}", d.kind, d.kit),
                    Instrument::Plugin(p) => p.kind.name().to_string(),
                };
                let chain: Vec<&str> = t.fx.iter().map(|f| f.name()).collect();
                e.1[0].insert(name);
                e.1[1].insert(format!("{:?}", t.inst));
                e.1[2].insert(chain.join(">"));
                e.1[3].insert(format!("{:?}", t.fx));
                e.1[4].insert(format!("{}", t.volume));
            }
        }
        println!(
            "\n### {g:?}\n| track | 曲数 | 音源の呼び名 | 音源の値 | チェーンの並び | チェーンの値 | 音量 |"
        );
        println!("|---|---|---|---|---|---|---|");
        for (name, (n, s)) in m {
            println!(
                "| {name} | {n} | {} | {} | {} | {} | {} |",
                s[0].len(),
                s[1].len(),
                s[2].len(),
                s[3].len(),
                s[4].len()
            );
        }
    }
}

/// (パート, 曲の数, 音源とチェーンが全く同じ組の割合, 特徴量の曲間の距離の平均)
pub(super) type Spread = (&'static str, usize, f64, f64);

/// 同じジャンルの曲どうしの音色の似ている度合い (docs/metrics.md「音色の曲間のばらつき」)。`seeds` の曲で、
/// TIMBRE_PARTS のパートごとに (パート, 曲の数, 音源とチェーンが全く同じ組の割合, 特徴量の曲間の距離の平均) を返す。
/// 距離は `timbre_dist` (帯域バランス・重心・減衰の長さ)。チップチューンはベース = tri、コード = pulse2
pub(super) fn timbre_spread(g: Genre, seeds: &[u64]) -> Vec<Spread> {
    let songs: Vec<Score> = seeds
        .iter()
        .map(|&s| generate(g, s, &Options::default()))
        .collect();
    let mut out = vec![];
    for &(part, ..) in TIMBRE_PARTS {
        let name = match (g, part) {
            (Genre::Chiptune, "bass") => "tri",
            (Genre::Chiptune, "chords") => "pulse2",
            _ => part,
        };
        let mut f = vec![];
        for s in &songs {
            let Some(t) = s.tracks.iter().find(|t| t.name == name) else {
                continue;
            };
            let key = format!("{:?}{:?}", t.inst, t.fx);
            let mut s2 = s.clone();
            for t in s2.tracks.iter_mut().filter(|t| t.name == name) {
                t.name = part.into();
            }
            if let Some(x) = timbre_of(&s2, part) {
                f.push((key, x));
            }
        }
        let (mut same, mut d, mut n) = (0, 0.0, 0);
        for i in 0..f.len() {
            for j in i + 1..f.len() {
                same += (f[i].0 == f[j].0) as usize;
                d += timbre_dist(&f[i].1, &f[j].1);
                n += 1;
            }
        }
        if n > 0 {
            out.push((part, f.len(), same as f64 / n as f64, d / n as f64));
        }
    }
    out
}

/// `timbre_spread` の表: ジャンル × 10 曲 (seed 1〜10)、パートごとの「同じ組の割合」と「距離の平均」、ジャンルの平均。
/// `cargo test --release -- --ignored timbre_spread_report --nocapture`
#[test]
#[ignore]
fn timbre_spread_report() {
    let seeds: Vec<u64> = (1..=10).collect();
    let rows: Vec<(Genre, Vec<Spread>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .iter()
            .map(|&g| {
                let seeds = &seeds;
                crate::test_jobs::spawn(sc, move || (g, timbre_spread(g, seeds)))
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("| genre | part | 曲数 | 同じ組 | 距離 |\n|---|---|---|---|---|");
    let mut sum = vec![];
    for (g, r) in &rows {
        for (part, n, same, d) in r {
            println!("| {g:?} | {part} | {n} | {same:.2} | {d:.3} |");
        }
        let k = r.len().max(1) as f64;
        let (s, d) = r.iter().fold((0.0, 0.0), |a, x| (a.0 + x.2, a.1 + x.3));
        sum.push(format!("| {g:?} | {:.2} | {:.3} |", s / k, d / k));
    }
    println!("\n| genre | 同じ組 (平均) | 距離 (平均) |\n|---|---|---|");
    for s in sum {
        println!("{s}");
    }
}

/// マスターのスペクトル (docs/sound_design.md「高域の戻し」): ジャンル × 5 曲 (`SEEDS`) の帯域ごとのエネルギーの全体比
/// (`MASTER_BANDS` の 9 帯、dB)、4〜20 kHz の合計、1 オクターブごとの傾き (dB/oct、ピンクノイズで 0)、RMS・peak と、
/// ジャンルの平均。`cargo test --release -- --ignored master_spectrum_report --nocapture`
#[test]
#[ignore]
fn master_spectrum_report() {
    let jobs: Vec<(Genre, u64)> = GENRES
        .into_iter()
        .flat_map(|g| SEEDS.map(|s| (g, s)))
        .collect();
    let rows: Vec<([f64; 9], f64, f64, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(g, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let (b, slope) = master_bands(&pcm);
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    (b, slope, rms_db(&pcm), 20.0 * (peak as f64).log10())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "| genre | seed | {} | 4–22k | 傾き | RMS | peak |",
        MASTER_BANDS.join(" | ")
    );
    println!("|---|---|{}---|---|---|---|", "---|".repeat(9));
    for ((g, seed), (b, slope, r, p)) in jobs.iter().zip(&rows) {
        let bs: Vec<String> = b.iter().map(|x| format!("{x:.1}")).collect();
        println!(
            "| {g:?} | {seed} | {} | {:.1} | {slope:.2} | {r:.2} | {p:.2} |",
            bs.join(" | "),
            audible_highs(b)
        );
    }
    println!(
        "\n| genre | <20 | 2–4k | 4–8k | 8–12k | 12–22k | >22k | 4–22k | 傾き | RMS |\n|---|---|---|---|---|---|---|---|---|---|"
    );
    for g in GENRES {
        let v: Vec<_> = jobs
            .iter()
            .zip(&rows)
            .filter(|x| x.0.0 == g)
            .map(|x| x.1)
            .collect();
        let n = v.len() as f64;
        let m = |i: usize| v.iter().map(|r| r.0[i]).sum::<f64>() / n;
        println!(
            "| {g:?} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.2} | {:.2} |",
            m(0),
            m(4),
            m(5),
            m(6),
            m(7),
            m(8),
            v.iter().map(|r| audible_highs(&r.0)).sum::<f64>() / n,
            v.iter().map(|r| r.1).sum::<f64>() / n,
            v.iter().map(|r| r.2).sum::<f64>() / n
        );
    }
}

/// マスターの 4 kHz より上の内訳 (docs/sound_design.md「高域の戻し」): ジャンルごとに seed 1 の曲で、トラックの寄与
/// (volume / pan 後・マスター前) の 4 kHz / 8 kHz より上のエネルギーを全トラックの合計に対する dB で、大きい順に 12 本。
/// `cargo test --release -- --ignored master_highs_by_track --nocapture`
#[test]
#[ignore]
fn master_highs_by_track() {
    let rows: Vec<(Genre, Vec<String>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, 1, &Options::default());
                    let names: Vec<&str> = s.tracks.iter().map(|t| t.name.as_str()).collect();
                    let (idx, hf) = track_hf(&s, &names);
                    let sum: f64 = hf.iter().map(|h| h.total()).sum();
                    let mut v: Vec<(f64, String)> = idx
                        .iter()
                        .zip(&hf)
                        .map(|(&i, h)| {
                            let a4 = db_ratio(h.above[3].max(0.0), sum);
                            let a8 = db_ratio(h.above[6].max(0.0), sum);
                            (a4, format!("{} {a4:.1}/{a8:.1}", s.tracks[i].name))
                        })
                        .collect();
                    v.sort_by(|a, b| b.0.total_cmp(&a.0));
                    (g, v.into_iter().take(12).map(|x| x.1).collect())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (g, v) in rows {
        println!("{g:?}: {}", v.join(", "));
    }
}

/// ユーロビートのリフとサビの主旋律 (docs/sound_design.md「ユーロビートのサビの主旋律」): `SEEDS` の曲ごとに、リフを弾く
/// トラック (`riff`、無ければ `lead`) とサビの `lead` の (1) 音源とチェーンを `LEAD_PHRASE` でソロ描画した厚み、
/// (2) 16 分のリフでのアタック (キックあり)、(3) 曲中の区間 (synth riff / sabi) での曲との差・帯域・Side − Mid。
/// `cargo test --release -- --ignored euro_sabi_report --nocapture`
#[test]
#[ignore]
fn euro_sabi_report() {
    println!(
        "| seed | 区間 | トラック | 音源 | RMS | 胴 | 輝き | 密度 Hz | 相関 | 頭 − 胴 | 立ち上がり ms | 曲との差 (K) | <200 / 200–500 / 500–1k / 1k–5k / >5k | S − M |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for seed in SEEDS {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        // EURO_FAST=1 なら曲の描画 (区間の寄与) を省く
        let fast = std::env::var("EURO_FAST").is_ok();
        let st = (!fast).then(|| stems(&s, None));
        if let Some(st) = &st {
            println!(
                "seed {seed}: 曲の RMS {:.2} dB、peak {:.2} dB",
                st.rms_db,
                20.0 * (st.peak as f64).max(1e-9).log10()
            );
        }
        let riff = if s.tracks.iter().any(|t| t.name == "riff") {
            "riff"
        } else {
            "lead"
        };
        let sabi = super::super::sound::lead_stack(&s);
        for (label, name, stack) in [
            ("synth riff", riff, vec![riff]),
            ("sabi", "lead", sabi.clone()),
        ] {
            let f = track_feats(&s, &stack).unwrap();
            let a = attack_of(&track_riff(&s, &[name], true).unwrap());
            let (d, b, w) = st
                .as_ref()
                .and_then(|st| track_in_secs(&s, st, &stack, label))
                .unwrap_or_default();
            println!(
                "| {seed} | {label} | {} | {} | {:.1} | {:.1} | {:.1} | {:.0} | {:.2} | {:.1} | {:.1} | {d:.1} | {:.1} / {:.1} / {:.1} / {:.1} / {:.1} | {w:.1} |",
                stack.join("+"),
                synth_name(&s, name).unwrap_or_default(),
                f.rms,
                f.body,
                f.air,
                f.density,
                f.corr,
                a.head_db,
                a.rise_ms,
                b[0],
                b[1],
                b[2],
                b[3],
                b[4],
            );
        }
    }
}

/// 主旋律の一時的な音色替え (docs/sound_design.md「主旋律の一時的な音色替え」): `lead_alt` の入った曲 (ハウス・
/// ディープハウス・チップチューン × 20 曲) で、lead と lead_alt を `LEAD_PHRASE` でソロ描画した RMS の差 (替えた音色ごとの平均)。
/// `cargo test --release -- --ignored lead_alt_report --nocapture`
#[test]
#[ignore]
fn lead_alt_report() {
    use std::collections::BTreeMap;
    let mut by: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut units: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for g in [Genre::PianoHouse, Genre::DeepHouse, Genre::Chiptune] {
        for seed in 1..=20 {
            let s = generate(g, seed, &Options::default());
            let (Some(a), Some(l)) = (track_feats(&s, &["lead_alt"]), track_feats(&s, &["lead"]))
            else {
                continue;
            };
            let key = format!(
                "{g:?} {} (lead {})",
                synth_name(&s, "lead_alt").unwrap_or_default(),
                synth_name(&s, "lead").unwrap_or_default()
            );
            by.entry(key).or_default().push(a.rms - l.rms);
            let vol = |n: &str| s.tracks.iter().find(|t| t.name == n).unwrap().volume as f64;
            let unit = |n: &str, r: f64| {
                (
                    format!("{g:?} {}", synth_name(&s, n).unwrap_or_default()),
                    r - 20.0 * vol(n).log10(),
                )
            };
            for (k, x) in [unit("lead_alt", a.rms), unit("lead", l.rms)] {
                units.entry(k).or_default().push(x);
            }
        }
    }
    for (k, v) in &units {
        println!(
            "音量 1 の RMS: {k} {:.1}",
            v.iter().sum::<f64>() / v.len() as f64
        );
    }
    println!("| 替えた音色 | 曲 | lead_alt − lead (dB) |");
    println!("|---|---|---|");
    for (k, v) in by {
        println!(
            "| {k} | {} | {:+.1} |",
            v.len(),
            v.iter().sum::<f64>() / v.len() as f64
        );
    }
}

/// 1 曲の中で主旋律が使う音色の数と、同じ音色が続く最長の時間 (docs/sound_design.md「主旋律の一時的な音色替え」)。
/// セクションごとに `MAIN_ORDER` の順で半分以上の小節にノートがあるトラックを主旋律とし、音色 = (トラック, 音源の呼び名)。
/// 前 = lead_alt を lead (元の音色) として数えた値。ジャンル × 20 曲の平均 (最長は曲ごとの最大の平均と全体の最大)。
/// `cargo test --release -- --ignored lead_timbre_report --nocapture`
#[test]
#[ignore]
fn lead_timbre_report() {
    let stat = |s: &Score, merge: bool| -> (usize, f64) {
        let bars: Vec<(&str, BTreeSet<u32>)> =
            MAIN_ORDER.iter().map(|&t| (t, note_bars(s, t))).collect();
        let alt = note_bars(s, "lead_alt");
        let bpm = s.tempo.first().map_or(120.0, |t| t.bpm);
        let mut seq: Vec<(Option<String>, u32)> = vec![];
        for sec in s.sections.iter() {
            let on = |b: &BTreeSet<u32>| {
                (sec.at..sec.at + sec.bars)
                    .filter(|x| b.contains(x))
                    .count()
                    * 2
                    >= sec.bars as usize
            };
            let main = bars.iter().find(|(t, b)| {
                if merge && *t == "lead" {
                    on(&(b | &alt))
                } else if merge && *t == "lead_alt" {
                    false
                } else {
                    on(b)
                }
            });
            let key = main.map(|(t, _)| format!("{t} {}", synth_name(s, t).unwrap_or_default()));
            seq.push((key, sec.bars));
        }
        let kinds: BTreeSet<&String> = seq.iter().filter_map(|x| x.0.as_ref()).collect();
        let (mut best, mut run, mut last) = (0u32, 0u32, None::<&String>);
        for (k, n) in &seq {
            let Some(k) = k else { continue };
            run = if last == Some(k) { run + n } else { *n };
            last = Some(k);
            best = best.max(run);
        }
        (kinds.len(), best as f64 * 4.0 * 60.0 / bpm)
    };
    println!(
        "| ジャンル | 音色の数 前 → 後 | 同じ音色が続く最長 (秒、平均 / 最大) 前 → 後 | lead_alt の曲 |"
    );
    println!("|---|---|---|---|");
    for g in GENRES {
        let (mut k0, mut k1, mut r0, mut r1, mut m0, mut m1, mut n) =
            (0, 0, 0.0, 0.0, 0f64, 0f64, 0);
        for seed in 1..=20u64 {
            let s = generate(g, seed, &Options::default());
            let (a, b) = (stat(&s, true), stat(&s, false));
            (k0, k1, r0, r1) = (k0 + a.0, k1 + b.0, r0 + a.1, r1 + b.1);
            (m0, m1) = (m0.max(a.1), m1.max(b.1));
            n += s.tracks.iter().any(|t| t.name == "lead_alt") as usize;
        }
        println!(
            "| {g:?} | {:.1} → {:.1} | {:.0} / {m0:.0} → {:.0} / {m1:.0} | {n} / 20 |",
            k0 as f64 / 20.0,
            k1 as f64 / 20.0,
            r0 / 20.0,
            r1 / 20.0
        );
    }
}

/// キックのキレ (docs/sound_design.md「キックのキレ」): ジャンルごとに seed 1 の kick トラックの 1 発 (`kick_feats`)、
/// 曲の中のドロップ (最初の drop / sabi / theme) 8 小節のキックだけの帯域・クレスト・DJ の低域カットで残る量、
/// 曲全体 (`SEEDS` の 5 曲) の RMS / peak・120 Hz 未満・モノラル化の差・4〜22 kHz。
/// `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose --features reports -- --ignored kick_report --nocapture`
#[test]
#[ignore]
fn kick_report() {
    println!(
        "単発 (seed 1、トラックのチェーン込み)\n| genre | <60 | 60–120 | 120–500 | 500–2k | >2k | ピーク ms | 10 ms % | 30 ms % | 30 ms 100–2k | 低域 -20 dB ms | f0 3 / 10 / 100 ms | 落ち ms | クレスト | DJ カット E / peak | eq 後 peak |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"
    );
    for g in GENRES {
        let s = generate(g, 1, &Options::default());
        let vol = s.tracks.iter().find(|t| t.name == "kick").unwrap().volume as f64;
        let x = kick_hit(g, 1, 0);
        let k = kick_feats(&x);
        let pk = x.iter().fold(0f32, |m, v| m.max(v.abs())) as f64;
        let b: Vec<String> = k.bands.iter().map(|v| format!("{v:.1}")).collect();
        println!(
            "| {g:?} | {} | {:.1} | {:.0} | {:.0} | {:.1} | {:.0} | {:.0} / {:.0} / {:.0} | {:.0} | {:.1} | {:.1} / {:.1} | {:.1} |",
            b.join(" | "),
            k.peak_ms,
            k.e10,
            k.e30,
            k.mid30,
            k.low_t20,
            k.f0[0],
            k.f0[1],
            k.f0[2],
            k.fall_ms,
            k.crest,
            k.dj.0,
            k.dj.1,
            20.0 * (pk / vol).log10()
        );
    }
    let drops: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, 1, &Options::default());
                    let sec = s
                        .sections
                        .iter()
                        .find(|x| {
                            ["drop", "sabi", "theme"]
                                .iter()
                                .any(|p| x.name.starts_with(p))
                        })
                        .unwrap();
                    let mut k = s.clone();
                    k.tracks.retain(|t| t.name == "kick");
                    k.prune_buses();
                    let r = crate::render(&k).unwrap();
                    let (a, e) = (
                        r.meta.bars[sec.at as usize - 1] as usize,
                        r.meta.bars[(sec.at + 8) as usize - 1] as usize,
                    );
                    let x: Vec<f32> = r.pcm[a * 2..e * 2]
                        .chunks(2)
                        .map(|f| 0.5 * (f[0] + f[1]))
                        .collect();
                    let b: Vec<String> = kick_bands(&x).iter().map(|v| format!("{v:.1}")).collect();
                    let (crest, dj) = kick_crest_dj(&x);
                    format!(
                        "| {g:?} | {} {}〜 | {} | {crest:.1} | {:.1} / {:.1} | {:.1} |",
                        sec.name,
                        sec.at,
                        b.join(" | "),
                        dj.0,
                        dj.1,
                        rms_db(&x)
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "\n曲中 (seed 1、最初のドロップ 8 小節のキックだけ)\n| genre | 区間 | <60 | 60–120 | 120–500 | 500–2k | >2k | クレスト | DJ カット E / peak | RMS |\n|---|---|---|---|---|---|---|---|---|---|"
    );
    for d in drops {
        println!("{d}");
    }
    let jobs: Vec<(Genre, u64)> = GENRES
        .into_iter()
        .flat_map(|g| SEEDS.map(|s| (g, s)))
        .collect();
    type Row = (f64, f64, f64, f64, f64);
    let rows: Vec<Row> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(g, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let m = measure(&pcm);
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    (
                        m.rms_db,
                        20.0 * (peak as f64).log10(),
                        m.bands[0],
                        m.mono_db,
                        audible_highs(&master_bands(&pcm).0),
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "\n曲全体 (SEEDS の 5 曲)\n| genre | RMS 平均 (最小〜最大) | peak 最大 | <120 Hz | モノラル化 | 4–22k |\n|---|---|---|---|---|---|"
    );
    for g in GENRES {
        let v: Vec<Row> = jobs
            .iter()
            .zip(&rows)
            .filter(|x| x.0.0 == g)
            .map(|x| *x.1)
            .collect();
        let n = v.len() as f64;
        let avg = |f: fn(&Row) -> f64| v.iter().map(f).sum::<f64>() / n;
        let (lo, hi) = v
            .iter()
            .fold((f64::MAX, f64::MIN), |a, r| (a.0.min(r.0), a.1.max(r.0)));
        println!(
            "| {g:?} | {:.2} ({lo:.2}〜{hi:.2}) | {:.2} | {:.2} | {:.2} | {:.2} |",
            avg(|r| r.0),
            v.iter().map(|r| r.1).fold(f64::MIN, f64::max),
            avg(|r| r.2),
            avg(|r| r.3),
            avg(|r| r.4)
        );
    }
}

/// エフェクトのチェーンの表 (docs/variety.md「エフェクトのチェーン」): ジャンル × トラックごとに、`CHAIN_SEEDS` 曲 (既定 30) で
/// 出てきたチェーン (段の呼び名 `sound::chains::stage` の並び) の種類と最頻の並び
#[test]
#[ignore]
fn chain_report() {
    let n: u64 = std::env::var("CHAIN_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    for g in GENRES {
        let songs: Vec<Score> = (1..=n)
            .map(|s| generate(g, s, &Options::default()))
            .collect();
        println!("\n### {g:?}\n\n| トラック | 種類 | 最頻の並び (曲数) |\n|---|---:|---|");
        let mut names: Vec<&str> = vec![];
        for s in &songs {
            for t in &s.tracks {
                if !t.name.starts_with("gap_") && !names.contains(&t.name.as_str()) {
                    names.push(&t.name);
                }
            }
        }
        for name in names {
            let mut m: std::collections::BTreeMap<String, usize> = Default::default();
            for s in &songs {
                if let Some(t) = s.tracks.iter().find(|t| t.name == name) {
                    let c: Vec<String> =
                        t.fx.iter()
                            .map(crate::compose::sound::chains::stage)
                            .collect();
                    *m.entry(c.join(" > ")).or_default() += 1;
                }
            }
            let (top, k) = m.iter().max_by_key(|x| *x.1).unwrap();
            println!("| {name} | {} | `{top}` ({k}) |", m.len());
        }
    }
}

/// 生ドラム寄り (`DrumParams::live`) にした部品の前後: `IBGM_GENRES` のジャンルの seed 1〜6 で `live` のトラック (部品の変種ごとに 1 回) を、
/// live と前の作り方で 1 発ずつソロで描画し (チェーン・音量込み)、RMS・peak の差、重心、8 kHz より上の割合、-20 dB までの長さ。
/// `IBGM_GENRES=nu-disco cargo test --release -p ibgm-compose --features reports -- --ignored live_drum_report --nocapture`
#[test]
#[ignore]
fn live_drum_report() {
    println!(
        "| genre | track | var | RMS 前 → 後 | peak の差 | 重心 Hz 前 → 後 | >8k dB 前 → 後 | -20 dB ms 前 → 後 |\n|---|---|---|---|---|---|---|---|"
    );
    for g in heavy_genres() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 1..=6 {
            let s = generate(g, seed, &Options::default());
            for t in &s.tracks {
                let Instrument::Drum(d) = &t.inst else {
                    continue;
                };
                if !d.live
                    || d.reverse
                    || !seen.insert((t.name.clone(), format!("{:?}{}", d.kind, d.var)))
                {
                    continue;
                }
                let hit = |live: bool| {
                    let mut s = s.clone();
                    let x = s.tracks.iter_mut().find(|x| x.name == t.name).unwrap();
                    if let Instrument::Drum(d) = &mut x.inst {
                        d.live = live;
                    }
                    let x = solo_pcm(&s, &t.name, "x:1 | .:1", Follow::None, 0).unwrap();
                    let pk = x.iter().fold(0f32, |m, v| m.max(v.abs())) as f64;
                    (hit_feats(&x), 20.0 * pk.log10())
                };
                let ((a, pa), (b, pb)) = (hit(false), hit(true));
                println!(
                    "| {g:?} | {} ({:?}) | {} | {:.1} → {:.1} | {:+.1} | {:.0} → {:.0} | {:.1} → {:.1} | {:.0} → {:.0} |",
                    t.name,
                    d.kind,
                    d.var,
                    a.rms,
                    b.rms,
                    pb - pa,
                    a.centroid,
                    b.centroid,
                    a.bands[4],
                    b.bands[4],
                    a.t20_ms,
                    b.t20_ms
                );
            }
        }
    }
}

/// ドラムの部品の変種 (docs/sound_design.md「ドラムの部品の変種」): ジャンルごとに seed 1 の kick・clap・snare・hat・ohat の
/// トラックを変種 0〜2 で 1 発ずつソロで描画し、RMS・peak (変種 0 との差 dB)・重心・-20 dB までの長さ。
/// `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose --features reports -- --ignored drum_var_report --nocapture`
#[test]
#[ignore]
fn drum_var_report() {
    println!(
        "| genre | part | var | RMS 差 | peak 差 | 重心 Hz | -20 dB ms |\n|---|---|---|---|---|---|---|"
    );
    for g in GENRES {
        let s = generate(g, 1, &Options::default());
        for part in DRUM_PARTS {
            let Some(x): Option<Vec<Vec<f32>>> = (0..3).map(|v| var_hit(&s, part, v)).collect()
            else {
                continue;
            };
            let h: Vec<Hit> = x.iter().map(|x| hit_feats(x)).collect();
            let pk: Vec<f64> = x
                .iter()
                .map(|x| x.iter().fold(0f32, |m, v| m.max(v.abs())) as f64)
                .collect();
            for v in 0..3 {
                println!(
                    "| {g:?} | {part} | {v} | {:+.1} | {:+.1} | {:.0} | {:.0} |",
                    h[v].rms - h[0].rms,
                    20.0 * (pk[v] / pk[0]).log10(),
                    h[v].centroid,
                    h[v].t20_ms
                );
            }
        }
    }
}

/// ダブステップのドロップでベースが主役か (docs/sound_design.md「ダブステップ」のベースの主役化): 6 曲のドロップの区間で、
/// ミッドベース (bass・bass2) + サブの全体に対するエネルギーの割合と帯域別 (<120 / 120–500 / 500–2k / 2k–8k Hz) の割合、
/// ミッドベースの「重心」(1/16 拍 (16 分音符の 1/4) ごとの RMS 周波数 = fs/2π·√(Σ差分²/Σx²)、スペクトル重心の代わり) の平均・標準偏差・
/// 隣の枠との差の平均 (オクターブ。大きいほどうねりが深く速い)
/// (`cargo test --release -p ibgm-compose --features reports -- --ignored melodicdubstep_bass_report --nocapture`)
#[test]
#[ignore]
fn melodicdubstep_bass_report() {
    use crate::score::SectionKind;
    let seeds = [1u64, 2, 3, 4, 5, 6];
    let rows: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(Genre::MelodicDubstep, seed, &Options::default());
                    let group: Vec<usize> = s
                        .tracks
                        .iter()
                        .map(|t| match t.name.as_str() {
                            "bass" | "bass2" => 0,
                            "sub" => 1,
                            _ => 2,
                        })
                        .collect();
                    let group = by_input(&s, &group);
                    let mut r = crate::render::Renderer::new(&s).unwrap();
                    let total = r.meta().total_frames as usize;
                    let bars = r.meta().bars.clone();
                    let block = 48_000;
                    let mut out = vec![0.0; block * 2];
                    let mut st = vec![vec![0.0; block * 2]; 3];
                    let mut mono: Vec<Vec<f32>> = vec![vec![]; 3];
                    let mut done = 0;
                    while done < total {
                        let k = r.render_stems(
                            &mut out[..block.min(total - done) * 2],
                            &group,
                            &mut st,
                        );
                        if k == 0 {
                            break;
                        }
                        for (m, x) in mono.iter_mut().zip(&st) {
                            m.extend(x[..k * 2].chunks(2).map(|f| 0.5 * (f[0] + f[1])));
                        }
                        done += k;
                    }
                    // ドロップの区間だけを繋ぐ
                    let mut d: Vec<Vec<f32>> = vec![vec![]; 3];
                    for x in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
                        let a = bars[x.at as usize - 1] as usize;
                        let e = bars
                            .get((x.at + x.bars - 1) as usize)
                            .map_or(total, |&f| f as usize);
                        for (dd, m) in d.iter_mut().zip(&mono) {
                            dd.extend_from_slice(&m[a..e.min(m.len())]);
                        }
                    }
                    let mix: Vec<f32> = (0..d[0].len())
                        .map(|i| d[0][i] + d[1][i] + d[2][i])
                        .collect();
                    let low: Vec<f32> = (0..d[0].len()).map(|i| d[0][i] + d[1][i]).collect();
                    let en = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
                    let bands = |x: &[f32]| {
                        let mut v = vec![];
                        let mut prev = 0.0;
                        for &f in &BAND_EDGES {
                            let b = en(&lowpass(x, f));
                            v.push(b - prev);
                            prev = b;
                        }
                        v.push(en(x) - prev);
                        v
                    };
                    let (bm, bl) = (bands(&mix), bands(&low));
                    let share: Vec<String> = (0..4)
                        .map(|i| format!("{:.0}", 100.0 * bl[i] / bm[i].max(1e-12)))
                        .collect();
                    // ミッドベースの重心 (1/16 拍の枠。1/32 のウォブル (1/8 拍) の 1 周期に 2 枠)
                    let bpm = s.tempo[0].bpm;
                    let w = (48_000.0 * 60.0 / bpm / 16.0) as usize;
                    let fr: Vec<(f64, f64)> = d[0]
                        .chunks(w)
                        .map(|c| {
                            let e = en(c);
                            let df: f64 =
                                c.windows(2).map(|p| ((p[1] - p[0]) as f64).powi(2)).sum();
                            (
                                e,
                                48_000.0 / std::f64::consts::TAU * (df / e.max(1e-20)).sqrt(),
                            )
                        })
                        .collect();
                    let mx = fr.iter().map(|x| x.0).fold(0.0, f64::max);
                    let oc: Vec<f64> = fr
                        .iter()
                        .filter(|x| x.0 > mx * 1e-3)
                        .map(|x| x.1.max(1.0).log2())
                        .collect();
                    let n = oc.len().max(1) as f64;
                    let mean = oc.iter().sum::<f64>() / n;
                    let sd = (oc.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt();
                    let mv = oc.windows(2).map(|p| (p[1] - p[0]).abs()).sum::<f64>() / n;
                    format!(
                        "| {seed} | {:.0} | {:.0} | {} | {:.0} | {sd:.2} | {mv:.2} |",
                        100.0 * en(&low) / en(&mix),
                        100.0 * en(&d[0]) / en(&mix),
                        share.join(" / "),
                        mean.exp2(),
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "| seed | ベース計 % | ミッド % | 帯域別のベースの割合 % (<120 / 120–500 / 500–2k / 2k–8k) | 重心 Hz | 重心の標準偏差 oct | 隣との差 oct |"
    );
    println!("|---|---|---|---|---|---|---|");
    for r in rows {
        println!("{r}");
    }
}

/// ユーロビートのメロディの厚み (docs/genres/eurobeat.md 8 章): 区間ごとの主旋律のトラック (リフ `riff`、A メロ `vox`、
/// B メロ `vox` + B メロだけの層、サビ `lead` + 層) を比べる。(1) `LEAD_PHRASE` のソロ (seed 1〜8): RMS・胴 (200 Hz〜1 kHz)・
/// 輝き (2〜8 kHz)・倍音の密度・音の埋まり (`fill_db`。ディレイ・リバーブを外して `euro_dry`)・持続の 200–500 / 500–2k の割合 (dB)・
/// 持続の 6 kHz より上のノイズの割合 (`noise_share`)・L/R 相関・層の数。(2) 曲の中 (seed 1〜3、`lead2` もリフ・サビに数える): 区間での曲との差 (K)・
/// 帯域 <200 / 200–500 / 500–1k / 1k–5k / >5k・Side − Mid、フレーズの 5 kHz より上のノイズの割合 (`noise_in_secs`)、
/// サビのオケヒの頭 250 ms での主旋律 − オケヒ (200–500 / 全体)。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored euro_melody_report --nocapture`
#[test]
#[ignore]
fn euro_melody_report() {
    let groups = |s: &Score| -> Vec<(&'static str, Vec<String>)> {
        let own = |v: Vec<&str>| v.into_iter().map(String::from).collect();
        let b = s
            .tracks
            .iter()
            .map(|t| t.name.clone())
            .filter(|n| n == "vox" || n.starts_with("vox_"))
            .collect();
        vec![
            ("synth riff", own(vec!["riff"])),
            ("A melo", own(vec!["vox"])),
            ("B melo", b),
            ("sabi", own(lead_stack(s))),
        ]
    };
    println!(
        "| seed | 区間 | 層 | RMS | 胴 | 輝き | 密度 Hz | 埋まり dB | 200–500 | 500–2k | ノイズ >6k % | 相関 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    for seed in 1..=8 {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        for (label, names) in groups(&s) {
            let n: Vec<&str> = names.iter().map(|x| x.as_str()).collect();
            let f = track_feats(&s, &n).unwrap();
            let dry = euro_dry(&s);
            let pcm = track_pcm(&dry, &n).unwrap();
            let d = fill_db(&pcm);
            // 帯域は持続の 20 Hz〜20 kHz に対する割合 (dB)
            let all = sustain_band(&pcm, 20.0, 20000.0);
            let band = |lo, hi| 10.0 * (sustain_band(&pcm, lo, hi) / all).log10();
            println!(
                "| {seed} | {label} | {} | {:.1} | {:.1} | {:.1} | {:.0} | {d:.1} | {:.1} | {:.1} | {:.1} | {:.2} |",
                names.len(),
                f.rms,
                f.body,
                f.air,
                f.density,
                band(200.0, 500.0),
                band(500.0, 2000.0),
                noise_share(&dry, &n),
                f.corr
            );
        }
    }
    println!("| seed | 区間 | 曲との差 | <200 | 200–500 | 500–1k | 1k–5k | >5k | S−M |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for seed in 1..=3 {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let st = stems(&s, None);
        for (label, mut names) in groups(&s) {
            if matches!(label, "synth riff" | "sabi") {
                names.push("lead2".into());
            }
            let n: Vec<&str> = names.iter().map(|x| x.as_str()).collect();
            let Some((k, b, sm)) = track_in_secs(&s, &st, &n, label) else {
                continue;
            };
            println!(
                "| {seed} | {label} | {k:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {sm:.1} |",
                b[0], b[1], b[2], b[3], b[4]
            );
        }
        // 曲の中のフレーズでの 5 kHz より上のノイズの割合 (8 分・16 分の連打の頭の息を含む)
        let g = vec![
            (vec!["riff"], "synth riff"),
            (vec!["vox"], "A melo"),
            (vec!["vox", "vox_dbl"], "B melo"),
            (lead_stack(&s), "sabi"),
        ];
        let ns = noise_in_secs(&s, &g);
        println!(
            "seed {seed}: フレーズのノイズ >5k % リフ {:.2} / A メロ {:.2} / B メロ {:.2} / サビ {:.2}",
            ns[0], ns[1], ns[2], ns[3]
        );
        // サビのオケヒの頭 250 ms: 主旋律 (lead + 層) − オケヒ (orch + 層)
        let idx = |f: &dyn Fn(&str) -> bool| -> Vec<usize> {
            (0..st.names.len()).filter(|&i| f(&st.names[i])).collect()
        };
        let mel = idx(&|n| lead_stack(&s).contains(&n));
        let orch = idx(&|n| n == "orch" || n.starts_with("orch_"));
        let sabi: BTreeSet<u32> = s
            .sections
            .iter()
            .filter(|x| sec_label(&x.name) == "sabi")
            .map(|x| x.at)
            .collect();
        let (mut m, mut o) = ([0f64; 2], [0f64; 2]);
        for t in s.tracks.iter().filter(|t| t.name == "orch") {
            for p in t
                .clips
                .iter()
                .filter(|p| p.clip == "fx_orch_hit" && sabi.contains(&p.at.bar))
            {
                let a = st.meta.bars[p.at.bar as usize - 1] as usize / BAL_FRAME;
                let b = (a + 25).min(st.pre.len());
                for (g, acc) in [(&mel, &mut m), (&orch, &mut o)] {
                    for &t in g {
                        for e in &st.e[t][a..b] {
                            acc[0] += (e[1] - e[0]) as f64;
                            acc[1] += e[4] as f64;
                        }
                    }
                }
            }
        }
        if o[1] > 0.0 {
            println!(
                "seed {seed}: サビのオケヒの頭 主旋律 − オケヒ 200–500 {:.1} dB / 全体 {:.1} dB",
                10.0 * (m[0] / o[0]).log10(),
                10.0 * (m[1] / o[1]).log10()
            );
        }
    }
}

/// ステップ型 LFO の計測 (報告のみ): ジャンルごとに 40 曲で使った曲の割合・パートの内訳・掛けた区間の数、使った seed。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored step_lfo_report --nocapture`
#[test]
#[ignore]
fn step_lfo_report() {
    for g in [
        Genre::PeakTime,
        Genre::Psytrance,
        Genre::Uplifting,
        Genre::ProgHouse,
        Genre::DeepHouse,
        Genre::NuDisco,
    ] {
        let mut parts = std::collections::BTreeMap::<String, usize>::new();
        let mut used = vec![];
        let (mut drops, mut builds) = (0, 0);
        for seed in 1..=40 {
            let s = generate(g, seed, &Options::default());
            let u = step_use(&s);
            if u.parts.is_empty() {
                continue;
            }
            used.push(seed);
            for x in u.parts {
                *parts.entry(x).or_default() += 1;
            }
            for x in &s.sections {
                use crate::score::SectionKind::*;
                match x.kind {
                    Drop => drops += 1,
                    Build if (x.at - 1) * 2 >= s.bars => builds += 1,
                    _ => {}
                }
            }
        }
        println!(
            "{g:?}: {} / 40 ({:.2})  区間 ドロップ {drops}・後半のビルド {builds}  {parts:?}\n  seed {used:?}",
            used.len(),
            used.len() as f64 / 40.0
        );
    }
}
