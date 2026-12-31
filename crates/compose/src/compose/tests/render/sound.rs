//! 曲全体を描画する重いテスト (sound.rs から移した。補助は `super::super::sound`)

use super::super::common::*;
use super::super::sound::*;
use crate::compose::genre::SoundDef;
use crate::compose::internals::*;
use crate::compose::public::*;
use crate::score::{Instrument, Placement, Score};
use crate::synth::ModSrc;

/// エフェクトのチェーンの型 (`sound::chains`) をすべて 1 回ずつ、チップチューン以外の全ジャンルの seed 1 の曲の上物の
/// 全トラックに当てて、最初のドロップ相当 (drop / sabi / theme A。`lead_stands_out` と同じ) の終わりまで描画: 描画側で解決でき、
/// NaN なし・RMS が元の曲の同じ区間 ±1 dB・モノラル化 -1.5 dB 以内 (peak はマスターのリミッタで常に天井以下なので見ない)
#[test]
fn chain_types_sane() {
    use crate::compose::internals::sound::chains::{KINDS, force};
    let gs: Vec<Genre> = heavy_genres()
        .into_iter()
        .filter(|&g| g != Genre::Chiptune)
        .collect();
    let jobs: Vec<(Genre, usize)> = gs
        .iter()
        .flat_map(|&g| (0..KINDS).map(move |k| (g, k)))
        .collect();
    let mut rows: Vec<(Genre, Option<usize>, f64, f64, bool)> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, k)| {
                crate::test_jobs::spawn(sc, move || {
                    let mut s = generate(g, 1, &Options::default());
                    force(&mut s.tracks, k);
                    let m = levels(&s, first_drop_end(&s), 1.0);
                    (g, Some(k), m.rms_db, m.mono_db, m.finite)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    // 元の曲は共有の描画 (`song`) の先頭から取る
    let base: Vec<(Genre, u64)> = gs.iter().map(|&g| (g, 1)).collect();
    for (g, x) in gs.into_iter().zip(songs(&base)) {
        let (rms, mono, finite) = x.head.unwrap();
        rows.push((g, None, rms, mono, finite));
    }
    rows.sort_by_key(|r| (GENRES.iter().position(|g| *g == r.0), r.1));
    let mut bad = vec![];
    for &(g, k, rms, mono, finite) in &rows {
        let base = rows.iter().find(|r| r.0 == g && r.1.is_none()).unwrap().2;
        println!("{g:?} 型 {k:?}: RMS {rms:.2} (元 {base:.2}) モノラル化 {mono:.2}");
        if !finite || (rms - base).abs() > 1.0 || mono < -1.5 {
            bad.push(format!(
                "{g:?} 型 {k:?}: RMS {rms:.2} (元 {base:.2}) モノラル化 {mono:.2}"
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ブレイク (キック無し) の直後のビルド: ダンス系の全ジャンル (ハウス・ディープハウス・テクノ・トランス・big room) で、キックがハイパス
/// (+ 音量) で少しずつ入り、次のセクション (ドロップ) の頭で元のハイパス・音量・ダッキングの深さに戻る (docs/structure.md 3.9)。
/// ブレイクの後でないビルドには付けない。ユーロビート・チップチューンにはブレイク明けのビルドが無い。
/// `--nocapture` で該当する曲の割合と、ジャンルごとに 1 曲描画したキックの小節ごとの RMS・曲の RMS / peak を出す
#[test]
fn break_build_kick_fade() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..120).collect();
    // ジャンルごとに並列に作曲して見る。返すのは (外れたもの, 描画する曲, 表の行)
    let check = &|g: Genre| {
        let mut bad = vec![];
        let (mut builds, mut faded, mut with_vol, mut songs) = (0, 0, 0, 0);
        let mut sample = None;
        for &seed in &seeds {
            let s = generate(g, seed, &Options::default());
            let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
            let hp0 = kick
                .fx
                .iter()
                .find_map(|f| match f {
                    crate::fx::FxSpec::Eq(q) => Some(q.hp),
                    _ => None,
                })
                .unwrap_or(30.0);
            let mut any = false;
            for w in s.sections.windows(2) {
                let fade = auto_at(&s, "kick", "fx.eq.hp", w[1].at);
                if !(w[0].name.starts_with("break") && w[1].name.starts_with("build")) {
                    if w[1].name.starts_with("build") && fade.is_some() {
                        bad.push(format!(
                            "{g:?} {seed} {}: ブレイクの後でないのにフェード",
                            w[1].name
                        ));
                    }
                    continue;
                }
                builds += 1;
                any = true;
                let (a, e) = (w[1].at, w[1].at + w[1].bars);
                let Some((from, to)) = fade else {
                    bad.push(format!("{g:?} {seed} {}: フェードが無い", w[1].name));
                    continue;
                };
                faded += 1;
                sample.get_or_insert(seed);
                if from < 300.0 || (to - hp0).abs() > 1e-3 {
                    bad.push(format!("{g:?} {seed}: ハイパス {from} → {to}"));
                }
                if auto_at(&s, "kick", "fx.eq.hp", e) != Some((hp0, hp0)) {
                    bad.push(format!("{g:?} {seed}: {e} 小節目でハイパスが戻らない"));
                }
                if auto_at(&s, "kick", "volume", a).is_some() {
                    with_vol += 1;
                    if auto_at(&s, "kick", "volume", e) != Some((kick.volume, kick.volume)) {
                        bad.push(format!("{g:?} {seed}: {e} 小節目で音量が戻らない"));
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
                        bad.push(format!("{g:?} {seed}: パッドのダッキングが戻らない"));
                    }
                }
            }
            songs += any as usize;
        }
        let line = format!(
            "{g:?}: 該当する曲 {songs} / {} ({:.0}%)、ブレイク明けのビルド {builds}、フェード {faded} (音量も {with_vol})",
            seeds.len(),
            100.0 * songs as f64 / seeds.len() as f64
        );
        // グルーヴ型はビルドを使わず、歌もの型のビルド相当は B メロ ("B melo")。雛形のジャンルは、宣言にブレイク → ビルドの
        // 並びがあるときだけ (psytrance はブレイクの後が直接ドロップ。docs/genres/psytrance.md 4 章)
        let d = g.def();
        // 雛形のジャンルでも、歌もの型 (`FormDef::shape`) のビルドは B メロの編曲なので見ない。ただし行が `Trick::Build` の
        // ビルドはビルドの編曲 (happy-hardcore・breakbeat-hardcore・j-core の型 2。docs/form_per_genre.md 9 章)
        let build_shape = matches!(
            d.form.shape,
            form::Shape::DropBreak | form::Shape::Progressive
        );
        let expect = d.form_templates.iter().any(|t| {
            t.secs.windows(2).any(|w| {
                w[0].part == Break
                    && w[1].part == Build
                    && (build_shape || w[1].has(form::Trick::Build))
            })
        });
        if d.family == Family::Dance && expect && builds == 0 {
            bad.push(format!("{g:?}: ブレイク明けのビルドが無い"));
        }
        let sample = sample.map(|seed| (g, seed));
        (bad, sample, line)
    };
    let mut bad = vec![];
    let mut samples = vec![];
    std::thread::scope(|sc| {
        let hs: Vec<_> = heavy_genres()
            .into_iter()
            .map(|g| crate::test_jobs::spawn(sc, move || check(g)))
            .collect();
        for h in hs {
            let (b, sample, line) = h.join().unwrap();
            println!("{line}");
            bad.extend(b);
            samples.extend(sample);
        }
    });
    // フェードした曲をジャンルごとに 1 曲、並列に描画する
    let rendered: Vec<Vec<String>> = std::thread::scope(|sc| {
        let hs: Vec<_> = samples
            .iter()
            .map(|&(g, seed)| {
                // 曲全体は共有の描画 (`song`) から。枠はキックだけの描画で取る
                sc.spawn(move || {
                    let mut bad = vec![];
                    // フェードした曲を描画: NaN なし・RMS -17〜-14 dBFS。キックだけの小節ごとの RMS (ビルドの頭 → 終わり → ドロップ)
                    let x = song(g, seed);
                    let s = generate(g, seed, &Options::default());
                    let mut k = s.clone();
                    k.tracks.retain(|t| t.name == "kick");
                    k.prune_buses();
                    let w = s
                        .sections
                        .windows(2)
                        .find(|w| {
                            w[0].name.starts_with("break")
                                && w[1].name.starts_with("build")
                                && auto_at(&s, "kick", "fx.eq.hp", w[1].at).is_some()
                        })
                        .unwrap();
                    let (a, e) = (w[1].at, w[1].at + w[1].bars);
                    // 見るのはドロップの頭の小節まで
                    let (bars, pcm) = crate::test_jobs::with_slot(|| {
                        let r = crate::render::Renderer::new(&k).unwrap();
                        (r.meta().bars.clone(), render_until(&k, e))
                    });
                    let bar_rms = |bar: u32| {
                        let (a, b) = (bars[bar as usize - 1], bars[bar as usize]);
                        rms_db(&pcm[a as usize * 2..b as usize * 2])
                    };
                    let (rms, peak) = (x.rms_db, x.peak_db);
                    println!(
                        "  {g:?} seed {seed} {} ({a}〜{} 小節): キックの RMS 1 小節目 {:.1} / {} 小節目 {:.1} / 最後の 1 つ前 {:.1} / ドロップ頭 {:.1} dB、曲 RMS {rms:.1} dBFS・peak {peak:.1} dBFS",
                        w[1].name,
                        e - 1,
                        bar_rms(a),
                        a + w[1].bars / 2,
                        bar_rms(a + w[1].bars / 2),
                        bar_rms(e - 2),
                        bar_rms(e)
                    );
                    if bar_rms(a) >= bar_rms(e) - 3.0 {
                        bad.push(format!("{g:?} {seed}: キックがビルドの頭で小さくない"));
                    }
                    if x.nan > 0 || !(rms_floor(g)..=-14.0).contains(&rms) || peak > -0.9 {
                        bad.push(format!("{g:?} {seed}: RMS {rms:.1} peak {peak:.1}"));
                    }

                    bad
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    bad.extend(rendered.into_iter().flatten());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ベル系の高音が耳に痛くない (docs/sound_design.md「ベル系の高音」): FM ベル (fm_bell) を使うトラック
/// (ハウスの lead2・ベルのリード、big room の keys、トランスのベルのアルペジオ) と ユーロビートの keys (euro_piano)・高い pad2
/// (glass_pad) を曲の中で描画し、4 kHz より上が全体の `MAX_4K` dB 以下、8 kHz より上が `MAX_8K` dB 以下、
/// 3.2〜8 kHz に 2.5〜3.2 kHz の帯より `MAX_PEAK` dB 以上大きい山が無い。リード (saw 系 −7〜−12 dB) の明るい側と同程度が目安。
/// 高域の戻し (docs/sound_design.md「高域の戻し」) でベルのローパスを 2.5 → 3.5 kHz (トランスのアルペジオのチェーンは 3 → 4 kHz) に
/// 開いたので、上限を −7 → −5.5 dB・−15 → −14 dB に (以前の痛い状態は −0.8〜−3.5 dB・−1.2〜−8.4 dB。山の上限 0 dB はそのまま)
#[test]
fn bell_highs() {
    const MAX_4K: f64 = -5.5;
    const MAX_8K: f64 = -14.0;
    const MAX_PEAK: f64 = 0.0;
    let jobs = [
        (Genre::PianoHouse, 1, "lead2"),
        (Genre::PianoHouse, 103, "lead"),
        (Genre::Bigroom, 1, "keys"),
        (Genre::Uplifting, 2, "arp"),
        (Genre::Uplifting, 42, "pad2"),
        // Eurobeat の keys (落ちサビのピアノ) は構成の雛形で落ちサビが無くなり鳴らない (docs/genres/eurobeat.md 5 章)
    ];
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .filter(|x| heavy_genres().contains(&x.0))
            .map(|&(g, seed, t)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let (_, hf) = track_hf(&s, &[t]);
                    let h = &hf[0];
                    let (r4, r8, pk) = (h.ratio_db(4000.0), h.ratio_db(8000.0), h.peak_3k8k());
                    let id = format!(
                        "{g:?} {seed} {t} ({}): >4k {r4:.1} / >8k {r8:.1} / 山 {pk:+.1} dB",
                        synth_name(&s, t).unwrap_or_default()
                    );
                    // 鳴っているセクション (聴き比べる場所の目安)
                    let bars = note_bars(&s, t);
                    let secs: Vec<String> = s
                        .sections
                        .iter()
                        .filter(|x| (x.at..x.at + x.bars).any(|b| bars.contains(&b)))
                        .map(|x| format!("{} {}–{}", x.name, x.at, x.at + x.bars - 1))
                        .collect();
                    println!("{id} | {}", secs.join(", "));
                    (r4 > MAX_4K || r8 > MAX_8K || pk > MAX_PEAK).then_some(id)
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 高域が抑えられすぎていない・可聴域の外が出ていない (docs/sound_design.md「高域の戻し」): 全ジャンル × 3 曲 (seed 1〜3) の
/// マスターで、4〜22 kHz のエネルギーが全体の `MIN_4K` dB 以上、22 kHz より上が `MAX_ULTRA` dB 以下 (出力の帯域制限)。
/// 値はレポート `master_spectrum_report` を参照。耳に痛い側の検査はトラック単位の `bell_highs` (山の有無) に残す。
/// 同じ曲で RMS が -17〜-14 dBFS (`*_loudness` と同じ基準。音量のテストの無いハウス・トランス・big room・ユーロビート・チップチューンも
/// 3 曲ずつ見る)・NaN 無し
#[test]
fn master_highs() {
    const MIN_4K: f64 = -15.9;
    const MAX_ULTRA: f64 = -25.0;
    let jobs: Vec<(Genre, u64)> = heavy_genres()
        .into_iter()
        .flat_map(|g| [1, 2, 3].map(|s| (g, s)))
        .collect();
    let bad: Vec<String> = jobs
        .iter()
        .zip(songs(&jobs))
        .filter_map(|(&(g, seed), x)| {
            let (b, slope) = x.bands.unwrap();
            let hi = audible_highs(&b);
            println!(
                "{g:?} {seed}: 4–22k {hi:.1} dB、>22k {:.1} dB、傾き {slope:.2} dB/oct、RMS {:.2} dBFS",
                b[8], x.rms_db
            );
            // trap は仮に -17.0 dB (質問中): 構成の雛形 (docs/form_per_genre.md 8 章) で、ビルド・ライザーの無いループの型
            // (型 2) の曲が増え、seed 2・3 で -16.0〜-16.8 dB (雛形の前の trap は -14.6〜-15.3)
            // french-house・tech-house も仮に -17.0 dB (質問中、docs/form_per_genre.md 13 章): 表の閉じたフィルタのイントロ・ブレイク・
            // アウトロ (french) とキック・ベース・ハットだけの抜き (tech 型 2) が 16 小節ずつ入り、french の seed 1・3 で -16.6・-16.5 dB、
            // tech の seed 3 (型 2) で -16.4 dB (雛形の前は -15.8・-15.6)
            let min_4k = if matches!(
                g,
                Genre::Trap | Genre::FrenchHouse | Genre::TechHouse
            ) {
                -17.0
            } else {
                MIN_4K
            };
            (hi < min_4k || b[8] > MAX_ULTRA || !(rms_floor(g)..=-14.0).contains(&x.rms_db) || x.nan > 0)
                .then(|| {
                    format!(
                        "{g:?} {seed}: 4–22k {hi:.1} dB、>22k {:.1} dB、RMS {:.2} dBFS、NaN {}",
                        b[8], x.rms_db, x.nan
                    )
                })
        })
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 主役が伴奏に埋もれない (docs/sound_design.md「主役の聞き取りやすさ」の基準): 全ジャンル × 2 曲を最初のドロップ相当
/// (drop / sabi / theme A) の終わりまで描画し、主旋律 (lead・keys) が主役のセクションで
/// 主役 − 伴奏 ≥ `MIN_ACC` dB、1k–5k の主役 − それ以外 (ドラム・ベース込み) ≥ `MIN_PRESENCE` dB、伴奏のどのトラックも
/// 主役より 4 dB 以上小さく、主旋律の重ね (lead2・gtr_lead) は 2.5 dB 以上小さい。vox (ビルドのロングトーン) が主役の
/// セクションは 主役 − 伴奏 ≥ 0 dB、伴奏のどのトラックも 2 dB 以上小さい。主旋律が主役のセクションが 1 つも無い曲は何も測れないので
/// 失敗にする。`NO_MELODY` のジャンルだけは、代わりの主役がドロップの半分以上の小節で鳴っていればよい。minimal-techno は、音色が
/// `techno_fm_pluck` で主旋律が一番埋もれやすい seed 4 を、重ねの入る最後のドロップまで足す (docs/genres/minimal-techno.md 19 章)
#[test]
fn lead_stands_out() {
    const MIN_ACC: f64 = 2.0;
    const MIN_PRESENCE: f64 = -4.5;
    // 最初のドロップまで主旋律が無い曲のあるジャンルと、代わりの主役
    const NO_MELODY: &[(Genre, &[&str])] = &[
        // リフが主役の曲は、サビの主題を短いシンセのリフに替える
        (Genre::Synthwave, &["stab_loop"]),
        // 主役は和音のループのチョップ。1 回目のドロップは主題を外す
        (Genre::FrenchHouse, &["chords"]),
        // 主役はスタブのループと歪んだランブル。インダストリアル・パウンドのドロップはスタブを置かず、ランブルだけ
        (Genre::HardTechno, &["stab_loop", "rumble"]),
        // 主役は 303 のベース
        (Genre::AcidHouse, &["bass"]),
        // 主役は 303 のパターン。主題は最後のドロップだけ
        (Genre::AcidTechno, &["acid_main"]),
        // 主役はキックとスクリーチ
        (Genre::Rawstyle, &["screech"]),
    ];
    let jobs: Vec<(Genre, u64)> = heavy_genres()
        .into_iter()
        .flat_map(|g| [(g, 1), (g, 2)])
        .chain((!skip_genre(Genre::MinimalTechno)).then_some((Genre::MinimalTechno, 4)))
        .collect();
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let end = s
                        .sections
                        .iter()
                        .find(|x| {
                            matches!(sec_label(&x.name).as_str(), "drop" | "sabi" | "theme A")
                        })
                        .map(|x| x.at + x.bars)
                        .unwrap();
                    let end = if (g, seed) == (Genre::MinimalTechno, 4) {
                        last_drop_end(&s) + 1
                    } else {
                        end
                    };
                    let mut bad = vec![];
                    let mut melodies = 0;
                    for b in balance_until(&s, end) {
                        let id = format!("{g:?} {seed} {} ({}): {b:?}", b.label, b.main);
                        let melody =
                            matches!(b.main.as_str(), "lead" | "riff" | "lead_alt" | "keys");
                        melodies += melody as usize;
                        if melody && (b.d_acc < MIN_ACC || b.bands[3] < MIN_PRESENCE) {
                            bad.push(id.clone());
                        }
                        if b.main == "vox" && b.d_acc < 0.0 {
                            bad.push(id.clone());
                        }
                        if melody || b.main == "vox" {
                            for (t, x) in &b.rel {
                                let lim = match (LAYERS.contains(&t.as_str()), melody) {
                                    (true, _) => -2.5,
                                    (false, true) => -4.0,
                                    (false, false) => -2.0,
                                };
                                if (ACCOMP.contains(&t.as_str()) || LAYERS.contains(&t.as_str()))
                                    && *x > lim
                                {
                                    bad.push(format!("{g:?} {seed} {}: {t} {x:+.1} dB", b.label));
                                }
                            }
                        }
                    }
                    let drop = s.sections.iter().find(|x| x.at + x.bars == end).unwrap();
                    let plays = |n: &&str| {
                        note_bars(&s, n).range(drop.at..end).count() * 2 >= drop.bars as usize
                    };
                    if melodies == 0 && !NO_MELODY.iter().any(|x| x.0 == g && x.1.iter().any(plays))
                    {
                        bad.push(format!("{g:?} {seed}: 主旋律も代わりの主役も無い"));
                    }
                    bad
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ステップ型 LFO を使った曲 (sound/step.rs) の音量: 6 ジャンル × 3 曲 (どれも使う曲。`step_lfo_report` の seed) を描画し、
/// RMS -17〜-14 dBFS・peak -1 dBFS 以下・モノラル化 -1.5 dB 以内。掛けたトラックだけのソロ (サイドチェイン・マスターのエフェクト無し) を
/// 掛けない譜面 (深さ・drive の mix のオートメーションを外す。既定は 0) と比べ、peak の増え・RMS の減り・6 kHz より上の瞬間の
/// 最大値 (段差のクリック) の増えを見る
#[test]
fn step_lfo_loudness() {
    let jobs: Vec<(Genre, u64)> = [
        (Genre::PeakTime, [2, 5, 7]),
        (Genre::Psytrance, [3, 6, 8]),
        (Genre::Uplifting, [3, 5, 8]),
        (Genre::ProgHouse, [3, 5, 8]),
        (Genre::DeepHouse, [2, 5, 7]),
        (Genre::NuDisco, [3, 5, 8]),
    ]
    .into_iter()
    .filter(|(g, _)| heavy_genres().contains(g))
    .flat_map(|(g, ss)| ss.map(|s| (g, s)))
    .collect();
    let full = songs(&jobs);
    let solo: Vec<(Vec<String>, [f64; 6])> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    use crate::fx::FxSpec;
                    let s = generate(g, seed, &Options::default());
                    let parts = step_use(&s).parts;
                    let names: Vec<&str> =
                        parts.iter().map(|x| x.split(':').next().unwrap()).collect();
                    let mut on = s.clone();
                    on.tracks.retain(|t| names.contains(&t.name.as_str()));
                    on.prune_buses();
                    for t in &mut on.tracks {
                        t.fx.retain(|f| {
                            !matches!(f, FxSpec::Comp(c) if !c.source.is_empty())
                                && !matches!(f, FxSpec::Duck(_))
                        });
                        // 外したエフェクトへのオートメーションも外す
                        t.clips.retain(|c| {
                            !c.param.as_deref().is_some_and(|p| {
                                p.starts_with("fx.duck") || p.starts_with("fx.comp")
                            })
                        });
                    }
                    on.master.fx.clear();
                    on.master.clips.clear();
                    let mut off = on.clone();
                    for t in &mut off.tracks {
                        // 掛けない譜面: step の深さ (既定 0) と drive の mix (既定 0) のオートメーションを外す
                        let step: Vec<String> = match &t.inst {
                            crate::score::Instrument::Synth(p) => p
                                .mods
                                .iter()
                                .enumerate()
                                .filter(|(_, m)| m.src == crate::synth::ModSrc::Step)
                                .map(|(i, _)| format!("mods.{i}.depth"))
                                .collect(),
                            _ => vec![],
                        };
                        t.clips.retain(|c| {
                            c.param
                                .as_ref()
                                .is_none_or(|p| p != "fx.drive.mix" && !step.contains(p))
                        });
                    }
                    let m = |x: &crate::score::Score| {
                        let pcm = crate::render(x).unwrap().pcm;
                        let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
                        let lo = lowpass(&mono, 6000.0);
                        let hi = mono
                            .iter()
                            .zip(&lo)
                            .fold(0f32, |m, (a, b)| m.max((a - b).abs()));
                        let pk = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                        (
                            rms_db(&pcm),
                            20.0 * (pk as f64).log10(),
                            20.0 * (hi as f64).log10(),
                        )
                    };
                    let (a, b) = (m(&on), m(&off));
                    (parts, [a.0, a.1, a.2, b.0, b.1, b.2])
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for ((&(g, seed), x), (parts, v)) in jobs.iter().zip(&full).zip(&solo) {
        let line = format!(
            "{g:?} {seed}: RMS {:.2} peak {:.2} モノラル化 {:.2} | ソロ {parts:?} RMS {:+.2} peak {:+.2} 6k 超の最大 {:+.2} dB (掛けない譜面との差)",
            x.rms_db,
            x.peak_db,
            x.mono_db,
            v[0] - v[3],
            v[1] - v[4],
            v[2] - v[5]
        );
        println!("{line}");
        // ソロの基準: peak の増え 3 dB・RMS の減り 4 dB・6 kHz 超の瞬間の最大の増え 6 dB まで (実測は docs/preset_plan.md 5.6)
        if parts.is_empty()
            || !(rms_floor(g)..=-14.0).contains(&x.rms_db)
            || x.peak_db > -1.0 + 1e-3
            || x.mono_db < -1.5
            || x.nan > 0
            || v[1] - v[4] > 3.0
            || v[0] - v[3] < -4.0
            || v[2] - v[5] > 6.0
        {
            bad.push(line);
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ベースの音の長さの強弱 (sound/bass_len.rs) を使わないジャンルの定義 (同じ曲の前後を比べる)
fn flat_bass(g: Genre) -> &'static GenreDef {
    let d = g.def();
    Box::leak(Box::new(GenreDef {
        sound: SoundDef {
            bass_len: 0.0,
            ..d.sound.clone()
        },
        ..d.clone()
    }))
}

/// ベースの音の長さの強弱: 使う曲は 4 割前後で、使わない曲は何も変わらず、使う曲もベースの長さとリリースだけが変わる
/// (音の頭・高さ・強さは同じ)。最初の 3 曲を描画して、長い音 (8 分の裏) の実際に鳴っている長さが短い音の 1.4 倍以上、
/// ベースの RMS が ±1 dB、キックとの低域の重なり ([`low_overlap`]) が前より悪くならない
///
/// [`low_overlap`]: super::genre::jcore::low_overlap
#[test]
fn bass_note_length() {
    use super::genre::jcore::low_overlap;
    const SR: f64 = 48_000.0;
    let bass = |s: &Score| s.tracks.iter().position(|t| t.name == "bass").unwrap();
    let mut bad = vec![];
    for g in [
        Genre::TechHouse,
        Genre::ProgHouse,
        Genre::DeepHouse,
        Genre::NuDisco,
        Genre::FrenchHouse,
    ] {
        if skip_genre(g) {
            continue;
        }
        let flat = flat_bass(g);
        let mut hits = vec![];
        for seed in 1..=80 {
            let (new, old) = (
                generate(g, seed, &Options::default()),
                generate(flat, seed, &Options::default()),
            );
            if new == old {
                continue;
            }
            let notes = |s: &Score| -> Vec<(i64, i32)> {
                crate::compose::stats::expand(s, "bass")
                    .iter()
                    .map(|e| ((e.beat * 1e4).round() as i64, e.midi))
                    .collect()
            };
            assert_eq!(notes(&new), notes(&old), "{g:?} {seed}: 音の頭・高さ");
            // 同じ名前のクリップは強弱まで同じ (変えたベースは別の名前 `_len`)
            for (k, c) in &new.clips {
                assert!(
                    old.clips.get(k).is_none_or(|o| o == c),
                    "{g:?} {seed}: {k} が変わった"
                );
            }
            let mut same = new.clone();
            let (i, j) = (bass(&new), bass(&old));
            same.tracks[i] = old.tracks[j].clone();
            same.clips = old.clips.clone();
            assert!(same == old, "{g:?} {seed}: ベース以外が変わった");
            hits.push((seed, new, old));
        }
        println!("{g:?}: {} / 80 曲", hits.len());
        if !(22..=42).contains(&hits.len()) {
            bad.push(format!("{g:?}: {} / 80 曲", hits.len()));
        }
        let lines: Vec<(bool, String)> = std::thread::scope(|sc| {
            let hs: Vec<_> = hits
                .iter()
                .take(3)
                .map(|(seed, new, old)| {
                    crate::test_jobs::spawn(sc, move || {
                        // ベースだけ (キックは無音でサイドチェインの検出元に残す) / サイドチェインも外したもの
                        let solo = |s: &Score, duck: bool| -> Vec<f32> {
                            let mut x = s.clone();
                            x.tracks
                                .retain(|t| t.name == "bass" || (duck && t.name.starts_with("kick")));
                            for t in x.tracks.iter_mut() {
                                if t.name != "bass" {
                                    t.volume = 0.0;
                                    t.clips.retain(|c| c.param.as_deref() != Some("volume"));
                                } else if !duck {
                                    t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
                                }
                            }
                            x.prune_buses();
                            let pcm = crate::render(&x).unwrap().pcm;
                            pcm.as_chunks::<2>()
                                .0
                                .iter()
                                .map(|c| 0.5 * (c[0] + c[1]))
                                .collect()
                        };
                        let fpb = SR * 60.0 / new.tempo[0].bpm;
                        let ev = crate::compose::stats::expand(new, "bass");
                        let was = crate::compose::stats::expand(old, "bass");
                        // 変えた音の、拍の頭 (無ければ間の 16 分) と 8 分の裏の、頭のピークから 20 dB 落ちるまでの長さ (ms) の平均
                        let lens = |x: &[f32]| {
                            let (mut on, mut mid, mut off) = (vec![], vec![], vec![]);
                            for (i, e) in ev.iter().enumerate() {
                                if (e.dur - was[i].dur).abs() < 1e-6 {
                                    continue;
                                }
                                let a = (e.beat * fpb) as usize;
                                let z = ev.get(i + 1).map_or(x.len(), |n| (n.beat * fpb) as usize);
                                let w = 960;
                                let top: Vec<f32> = x[a.min(x.len())..z.min(x.len())]
                                    .chunks(w / 4)
                                    .map(|c| c.iter().fold(0f32, |m, v| m.max(v.abs())))
                                    .collect();
                                let peak = top.iter().fold(0f32, |m, v| m.max(*v));
                                let Some(k) = top.iter().rposition(|v| *v > 0.1 * peak) else {
                                    continue;
                                };
                                let ms = (k + 1) as f64 * (w / 4) as f64 * 1000.0 / SR;
                                let f = e.beat.rem_euclid(1.0);
                                if f < 0.01 {
                                    on.push(ms)
                                } else if (f - 0.5).abs() < 0.01 {
                                    off.push(ms)
                                } else {
                                    mid.push(ms)
                                }
                            }
                            let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
                            let short = if on.is_empty() { &mid } else { &on };
                            (mean(short), mean(&off))
                        };
                        let (dry, wet, wet0) = (solo(new, false), solo(new, true), solo(old, true));
                        let (short, long) = lens(&dry);
                        let (short0, long0) = lens(&solo(old, false));
                        let level = rms_db(&wet) - rms_db(&wet0);
                        let (m, c) = low_overlap(new);
                        let (m0, c0) = low_overlap(old);
                        let ok = long / short >= 1.4
                            && level.abs() <= 1.0
                            && m <= m0.max(-4.0) + 1.0
                            && c <= c0.max(-9.0) + 1.0;
                        (
                            ok,
                            format!(
                                "{g:?} {seed}: 短 {short:.0} / 長 {long:.0} ms (前 {short0:.0} / {long0:.0})、比 {:.2}、大きさ {level:+.2} dB、\
                                 濁り {m:.1} (前 {m0:.1})、ぶつかり {c:.1} (前 {c0:.1})",
                                long / short
                            ),
                        )
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for (ok, line) in lines {
            println!("{line}");
            if !ok {
                bad.push(line);
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// テープストップ (sound/tape.rs): 使う曲は 2 割前後で、使わない曲は何も変わらず、使う曲も 1〜2 か所の `mods` の深さと残響への送りだけが
/// 変わる。最初の 3 曲を描画して、止めるパートの音程 (零交差の数) が前の半分以下まで落ち、最後は 18 dB (残響込みで 20 dB) 以上小さく
/// (止まる)、その後は元に戻ることを音で測る
#[test]
fn tape_stop() {
    const SR: f64 = 48_000.0;
    let mut bad = vec![];
    for g in [
        Genre::Trap,
        Genre::Bigroom,
        Genre::ElectroHouse,
        Genre::MelodicDubstep,
    ] {
        if skip_genre(g) {
            continue;
        }
        let d = g.def();
        let flat: &'static GenreDef = Box::leak(Box::new(GenreDef {
            sound: SoundDef {
                tape: 0.0,
                ..d.sound.clone()
            },
            ..d.clone()
        }));
        let mut hits = vec![];
        for seed in 1..=80 {
            let (new, old) = (
                generate(g, seed, &Options::default()),
                generate(flat, seed, &Options::default()),
            );
            if new == old {
                continue;
            }
            // 止めるパートの `mods` と残響・ディレイの量を除くと、元と同じ
            let taped: Vec<String> = new
                .tracks
                .iter()
                .filter(|t| t.clips.iter().any(|c| c.clip.starts_with("tape_")))
                .map(|t| t.name.clone())
                .collect();
            let strip = |s: &Score| {
                let mut s = s.clone();
                let wet = |c: &Placement| {
                    c.param.as_deref().is_some_and(|p| {
                        p.starts_with("send.") || p.starts_with("mods.") || p.ends_with(".mix")
                    })
                };
                for t in s.tracks.iter_mut().filter(|t| taped.contains(&t.name)) {
                    t.clips.retain(|c| !wet(c));
                    if let Instrument::Synth(s) = &mut t.inst {
                        s.mods
                            .retain(|m| m.src != ModSrc::Velocity || m.depth != 0.0);
                    }
                }
                s.clips
                    .retain(|k, c| c.notes.is_some() && !k.starts_with("tape_"));
                s
            };
            assert!(strip(&new) == strip(&old), "{g:?} {seed}: ほかが変わった");
            // (パート, 頭 (拍), 長さ, 前の音)
            let mut spots = vec![];
            for t in &new.tracks {
                for c in t.clips.iter().filter(|c| c.clip.starts_with("tape_pitch")) {
                    let at = (c.at.bar - 1) as f64 * 4.0 + c.at.beat - 1.0;
                    spots.push((
                        t.name.clone(),
                        at,
                        new.clips[&c.clip].env.as_ref().unwrap().0[6].0,
                    ));
                }
            }
            let mut at: Vec<i64> = spots.iter().map(|s| (s.1 * 100.0) as i64).collect();
            at.sort();
            at.dedup();
            assert!(
                (1..=2).contains(&at.len()),
                "{g:?} {seed}: {} か所",
                at.len()
            );
            hits.push((seed, new, old, spots));
        }
        println!("{g:?}: {} / 80 曲", hits.len());
        if !(8..=26).contains(&hits.len()) {
            bad.push(format!("{g:?}: {} / 80 曲", hits.len()));
        }
        let lines: Vec<(bool, String)> = std::thread::scope(|sc| {
            let hs: Vec<_> = hits
                .iter()
                .take(3)
                .map(|(seed, new, old, spots)| {
                    crate::test_jobs::spawn(sc, move || {
                        let mut out = vec![];
                        let fpb = SR * 60.0 / new.tempo[0].bpm;
                        // 見るのは止めた 1 小節後から 2 小節まで
                        let end = spots.iter().map(|x| x.1 + x.2 + 12.0).fold(0.0, f64::max);
                        let mono = |s: &Score| -> Vec<f32> {
                            let pcm = render_until(s, (end / 4.0) as u32 + 2);
                            let f = pcm.as_chunks::<2>().0;
                            f.iter().map(|c| 0.5 * (c[0] + c[1])).collect()
                        };
                        // パートだけ (`wet` でなければ、エフェクト・残響のバス・音量のオートメーションも外す)
                        let solo = |s: &Score, t: &str, wet: bool| {
                            let mut x = s.clone();
                            // サイドチェインの検出元 (キック) は無音で残す
                            x.tracks
                                .retain(|y| y.name == t || (wet && y.name.starts_with("kick")));
                            for y in x.tracks.iter_mut().filter(|y| y.name != t) {
                                y.volume = 0.0;
                                y.clips.retain(|c| c.param.is_none());
                                y.fx.clear();
                            }
                            if !wet {
                                let y = &mut x.tracks[0];
                                y.fx.clear();
                                y.clips.retain(|c| {
                                    c.param.as_deref().is_none_or(|p| p.starts_with("mods."))
                                });
                                x.buses.clear();
                            }
                            x.prune_buses();
                            mono(&x)
                        };
                        let mix = {
                            let mut x = new.clone();
                            x.master.clips.clear();
                            mono(&x)
                        };
                        for (t, at, len) in spots {
                            let (a, b) = (solo(new, t, false), solo(old, t, false));
                            let (aw, bw) = (solo(new, t, true), solo(old, t, true));
                            let cut = |x: &[f32], p: f64, q: f64| -> Vec<f32> {
                                let i = |p: f64| (((at + p * len) * fpb) as usize).min(x.len());
                                x[i(p)..i(q)].to_vec()
                            };
                            let hz = |x: Vec<f32>| {
                                let n = x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
                                n as f64 / (x.len() as f64 / SR)
                            };
                            let (hz0, hz1) = (hz(cut(&b, 0.65, 0.8)), hz(cut(&a, 0.65, 0.8)));
                            let end = rms_db(&cut(&a, 0.97, 1.0)) - rms_db(&cut(&b, 0.9, 1.0));
                            let head = rms_db(&cut(&a, 0.0, 0.2)) - rms_db(&cut(&b, 0.0, 0.2));
                            let share = rms_db(&cut(&b, 0.0, 0.5)) - rms_db(&cut(&mix, 0.0, 0.5));
                            // ほとんど鳴っていない層は見ない
                            if share < -30.0 {
                                continue;
                            }
                            let wet = rms_db(&cut(&aw, 0.95, 1.0)) - rms_db(&cut(&bw, 0.9, 1.0));
                            // 止めた 1 小節後から 2 小節
                            let (p, q) = (1.0 + 4.0 / len, 1.0 + 12.0 / len);
                            // (前も余韻だけなら見ない)
                            let was = rms_db(&cut(&b, p, q));
                            let back = if was > rms_db(&cut(&b, 0.0, 0.2)) - 30.0 {
                                rms_db(&cut(&a, p, q)) - was
                            } else {
                                0.0
                            };
                            // 止めてから戻るまでのプツッ (2 階差分の最大) は、前の同じパートの 4 小節の最大を超えない
                            let snap = |x: &[f32]| {
                                let d = x.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs());
                                20.0 * d.fold(1e-9, f32::max).log10()
                            };
                            let span = 1.0 + 8.0 / len;
                            let snap = snap(&cut(&aw, 0.0, span)) - snap(&cut(&bw, -4.0 / len, span));
                            out.push((
                                snap <= 3.0
                                    && hz1 <= hz0 / 2.0
                                    && end <= -18.0
                                    && wet <= -20.0
                                    && head.abs() < 1.5
                                    && back.abs() < 1.0,
                                format!(
                                    "{g:?} {seed} {t} 拍 {at} 長さ {len}: 音程 {hz0:.0} → {hz1:.0} Hz、終わり {end:.1} dB (残響込み {wet:.1})、\
                                     頭 {head:+.1} dB、戻り {back:+.1} dB、跳ね {snap:+.1} dB、全体との差 {share:.1} dB"
                                ),
                            ));
                        }
                        out
                    })
                })
                .collect();
            hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        for (ok, line) in lines {
            println!("{line}");
            if !ok {
                bad.push(line);
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 隙間で広がる残響 (`ShareDef::bloom`): 主旋律と鍵盤の残響が、鳴っている間は前より小さく、どちらも鳴らない隙間では前より大きい
/// (曲ごとに向き、平均で 1 dB 以上)。
/// 返りにキックのダッキングが重ならない
#[test]
fn reverb_blooms_in_gaps() {
    use crate::compose::internals::sound::space::{BLOOM, HALL, ShareDef};
    const NAMES: [&str; 3] = ["lead", "keys", "keys_pno"];
    for g in [Genre::Uplifting, Genre::ProgHouse] {
        if skip_genre(g) {
            continue;
        }
        let d = g.def();
        let share = ShareDef {
            bloom: &[],
            ..d.sound.share.unwrap().clone()
        };
        let old: &'static GenreDef = Box::leak(Box::new(GenreDef {
            sound: SoundDef {
                share: Some(Box::leak(Box::new(share))),
                ..d.sound.clone()
            },
            ..d.clone()
        }));
        let v: Vec<(f64, f64)> = std::thread::scope(|sc| {
            let jobs: Vec<_> = (1..=3u64)
                .map(|seed| {
                    crate::test_jobs::spawn(sc, move || {
                        let a = generate(old, seed, &Options::default());
                        let b = generate(g, seed, &Options::default());
                        let bus = b.buses.iter().find(|x| x.name == BLOOM).unwrap();
                        assert!(
                            bus.fx.iter().all(|f| f.name() != "duck"),
                            "{g:?} {seed}: キックのダッキングが重なっている"
                        );
                        // 主旋律と鍵盤の残響だけ (送りあり − なし)。検出の相手とキックは残す
                        let wet = |s: &Score| -> Vec<f32> {
                            let mut x = s.clone();
                            let keep = |n: &str| NAMES.contains(&n);
                            x.tracks
                                .retain(|t| keep(&t.name) || t.name.starts_with("kick"));
                            x.buses.retain(|b| [HALL, BLOOM].contains(&b.name.as_str()));
                            for b in &mut x.buses {
                                b.sends.retain(|s| keep(&s.track));
                            }
                            x.buses.retain(|b| !b.sends.is_empty());
                            x.master.fx.clear();
                            x.master.clips.clear();
                            let run = |x: &mut Score| {
                                let to: Vec<_> = (x.buses.iter())
                                    .map(|b| format!("send.{}", b.name))
                                    .collect();
                                for t in &mut x.tracks {
                                    t.clips.retain(|c| {
                                        (c.param.as_ref()).is_none_or(|p| {
                                            !p.starts_with("send.") || to.contains(p)
                                        })
                                    });
                                }
                                crate::render(x).unwrap().pcm
                            };
                            let on = run(&mut x);
                            x.buses.clear();
                            let off = run(&mut x);
                            on.iter().zip(&off).map(|(a, b)| a - b).collect()
                        };
                        // (頭, 終わり) の拍。重なる音は 1 つにまとめる
                        let mut ev: Vec<(f64, f64)> = (NAMES.iter())
                            .flat_map(|n| crate::compose::stats::expand(&a, n))
                            .map(|n| (n.beat, n.beat + n.dur))
                            .collect();
                        ev.sort_by(|a, b| a.0.total_cmp(&b.0));
                        ev.dedup_by(|y, x| y.0 <= x.1 + 0.01 && (x.1 = x.1.max(y.1), true).1);
                        let on: Vec<_> = ev.iter().map(|x| (x.0 + 0.1, x.1)).collect();
                        let (wa, wb) = (wet(&a), wet(&b));
                        let spb = 60.0 / a.tempo[0].bpm * 48_000.0;
                        let lv = |w: &[f32], r: &[(f64, f64)]| {
                            let at = |x: f64| ((x * spb) as usize * 2).min(w.len());
                            let v: Vec<f32> = (r.iter())
                                .flat_map(|r| &w[at(r.0)..at(r.1.max(r.0))])
                                .copied()
                                .collect();
                            rms_db(&v)
                        };
                        // コンプの戻り (リリース 200 ms) を待って半拍後から。残響を送る音が前に無い (無音の) 隙間は数えない
                        // ビルドのロール (`expand` は旋律の指標用なので除く) が鳴っている所は隙間ではない
                        let rolls: Vec<_> = (NAMES.iter())
                            .flat_map(|n| crate::compose::stats::expand_roll(&a, n))
                            .collect();
                        let gaps: Vec<_> = (ev.windows(2))
                            .filter(|w| w[1].0 - w[0].1 > 0.99)
                            .map(|w| (w[0].1 + 0.5, w[1].0.min(w[0].1 + 2.0)))
                            .filter(|r| {
                                !(rolls.iter()).any(|n| n.beat < r.1 && n.beat + n.dur > r.0 - 0.5)
                            })
                            .filter(|&r| lv(&wa, &[r]) > -70.0)
                            .collect();
                        assert!(!gaps.is_empty(), "{g:?} {seed}: 測る隙間が無い");
                        let (p, q) = (lv(&wb, &on) - lv(&wa, &on), lv(&wb, &gaps) - lv(&wa, &gaps));
                        println!(
                            "{g:?} {seed}: 鳴っている間 {p:+.1} dB、隙間 {} か所 {q:+.1} dB",
                            gaps.len()
                        );
                        assert!(p < 0.0 && q > 0.0, "{g:?} {seed}: {p:+.1} {q:+.1} dB");
                        (p, q)
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        let n = v.len() as f64;
        let (p, q) = v
            .iter()
            .fold((0.0, 0.0), |a, x| (a.0 + x.0 / n, a.1 + x.1 / n));
        assert!(p < -1.0 && q > 1.0, "{g:?}: 平均 {p:+.1} {q:+.1} dB");
    }
}
