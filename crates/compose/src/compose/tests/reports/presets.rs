//! 追加したプリセットと同じ役割の既存の音色の比較 (docs/sound_design.md「プリセットの追加」)

use super::super::sound::{NEW_PRESETS, phrase, shape_phrase, traits};

/// 追加したプリセットごとに、同じトラックのもう一方の候補 (既存) との違いと音量の差。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored new_preset_report --nocapture`
#[test]
#[ignore]
fn new_preset_report() {
    println!(
        "| preset | 比べる音色 | RMS dB | 重心 Hz | アタック ms | 減衰 ms | 広がり |\n|---|---|---|---|---|---|---|"
    );
    for &(p, down, base) in NEW_PRESETS {
        let a = traits(&phrase(p, down));
        let b = traits(&phrase(base, down));
        println!(
            "| {p} | {base} | {:.1} ({:+.1}) | {:.0} / {:.0} | {:.0} / {:.0} | {:.0} / {:.0} | {:.2} / {:.2} |",
            a.0,
            a.0 - b.0,
            a.1,
            b.1,
            a.2,
            b.2,
            a.3,
            b.3,
            a.4,
            b.4
        );
    }
}

/// 上物の型 (`sound::uppers`) ごとに、元の音 (素) との違い。RMS は倍率を掛ける前の差 (倍率の目安は −差)。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored upper_shape_report --nocapture`
#[test]
#[ignore]
fn upper_shape_report() {
    use crate::compose::sound::uppers::TABLE;
    println!(
        "| track | preset | 型 | 倍率前の RMS 差 dB | 倍率 | 重心 Hz | アタック ms | 減衰 ms | 広がり |\n|---|---|---|---|---|---|---|---|---|"
    );
    for (t, p, xs) in TABLE {
        let b = traits(&shape_phrase(t, *p, None));
        for x in xs.iter().skip(1) {
            let a = traits(&shape_phrase(t, *p, Some(x)));
            println!(
                "| {t} | {p:?} | {} | {:+.1} | {:.2} | {:.0} / {:.0} | {:.0} / {:.0} | {:.0} / {:.0} | {:.2} / {:.2} |",
                x.name,
                a.0 - b.0,
                x.gain,
                a.1,
                b.1,
                a.2,
                b.2,
                a.3,
                b.3,
                a.4,
                b.4
            );
        }
    }
}

/// 上物の候補の追加の前後を比べる曲全体の値: ジャンル × 5 曲の RMS・peak (dBFS)・120–500 Hz の割合 (dB)・モノラル化の
/// 低下 (dB)。前後は同じコマンドを分岐元と比べる。
/// `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose --features reports -- --ignored uppers_mix_report --nocapture`
#[test]
#[ignore]
fn uppers_mix_report() {
    use super::super::common::{SEEDS, measure};
    use crate::compose::*;
    let jobs: Vec<_> = GENRES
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
                    let m = measure(&pcm);
                    format!(
                        "| {g:?} | {seed} | {:.2} | {:.2} | {:.2} | {:.2} |",
                        m.rms_db,
                        20.0 * (peak as f64).log10(),
                        m.bands[1],
                        m.mono_db
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("| genre | seed | RMS | peak | 120–500 | モノラル化 |\n|---|---|---|---|---|---|");
    for r in rows {
        println!("{r}");
    }
}

/// 音色の候補の音量合わせ (docs/preset_plan.md 1.4): 候補の表の「写す値」と、音量を揃えた後の低域・高域の量の差。
/// `IBGM_TIMBRE=<ジャンル>:<トラック>` (コンマ区切り。トラックを省くとそのジャンルの表の全部)、`IBGM_TIMBRE_SEEDS` (既定 3)。
/// `IBGM_TIMBRE=electro-house:bass cargo test --release -p ibgm-compose --features reports -- --ignored timbre_gain_report --nocapture`
#[test]
#[ignore]
fn timbre_gain_report() {
    use super::super::render::timbre::{SEEDS_N, rows, tables};
    use crate::compose::public::Genre;
    let want = std::env::var("IBGM_TIMBRE").expect("IBGM_TIMBRE=<ジャンル>:<トラック> を指定");
    let seeds = std::env::var("IBGM_TIMBRE_SEEDS").map_or(SEEDS_N, |x| x.parse().unwrap());
    for w in want.split(',') {
        let (g, t) = w.trim().split_once(':').unwrap_or((w.trim(), ""));
        let genre: Genre = g.parse().unwrap_or_else(|e| panic!("IBGM_TIMBRE: {e}"));
        let ts = if t.is_empty() {
            tables(genre)
        } else {
            vec![t.to_string()]
        };
        for t in ts {
            let v = rows(genre, &t, seeds);
            if v.is_empty() {
                println!(
                    "\n{g} {t}: 候補の表 (sound::timbre) を通らないか、候補を替えても音が変わらない"
                );
                continue;
            }
            println!(
                "\n{g} {t} (先頭が基準。帯域は音量を揃えた後の基準との差 dB)\n\
                 | 音色 | 今の値 | 写す値 | 今の差 dB (seed の幅) | peak | <120 | 120–500 | 500–2k | 2k–8k | >8k | 注意 |\n\
                 |---|---|---|---|---|---|---|---|---|---|---|"
            );
            for r in &v {
                // 目安 (憶測): 基準で効いている帯域が 6 dB 以上減る・候補で効いている高域が 6 dB 以上増える
                let mut note = vec![];
                if r.bands[0] < -6.0 && r.share.0[0] > -10.0 {
                    note.push("低域が足りない");
                }
                if (3..5).any(|i| r.bands[i] > 6.0 && r.share.1[i] > -15.0) {
                    note.push("高域が耳に痛いかも");
                }
                if !r.sane {
                    note.push("NaN / 無音");
                }
                // どちらでもほとんど鳴っていない帯域 (全体比 −25 dB 未満) の差は意味が無いので出さない
                let bands: Vec<String> = (0..5)
                    .map(|i| match r.share.0[i].max(r.share.1[i]) < -25.0 {
                        true => "—".into(),
                        false => format!("{:+.1}", r.bands[i]),
                    })
                    .collect();
                println!(
                    "| {} | {} | {:.3} | {:+.1} ({:+.1}〜{:+.1}) | {:.1} | {} | {} |",
                    r.name,
                    r.gain,
                    r.new_gain,
                    r.d,
                    r.range.0,
                    r.range.1,
                    r.peak,
                    bands.join(" | "),
                    note.join("・")
                );
            }
        }
    }
}
