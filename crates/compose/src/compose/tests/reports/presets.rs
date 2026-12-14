//! 追加したプリセットと同じ役割の既存の音色の比較 (docs/sound_design.md「プリセットの追加」)

use super::super::sound::{NEW_PRESETS, phrase, shape_phrase, traits};

/// 追加したプリセットごとに、同じトラックのもう一方の候補 (既存) との違いと音量の差。
/// `cargo test --release -p ibgm-compose -- --ignored new_preset_report --nocapture`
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
/// `cargo test --release -p ibgm-compose -- --ignored upper_shape_report --nocapture`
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
/// `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose -- --ignored uppers_mix_report --nocapture`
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
