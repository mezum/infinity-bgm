//! 主旋律の層の全組み合わせの計測 (docs/sound_design.md「主旋律の層」)

use super::super::lead_layers::combos;
use crate::compose::GENRES;

/// 組み合わせごとの `LEAD_PHRASE` のソロの特徴量 (芯だけとの差)。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored lead_layers_report --nocapture`
#[test]
#[ignore]
fn lead_layers_report() {
    println!(
        "| genre | 芯 | 芯 dBFS | 層 | RMS 差 dB | 層の大きさ dB (目標) | 重心 Hz | アタック ms | 減衰 ms | 広がり | 2〜8 kHz dB (芯) | 密度 Hz (芯) | モノラル化 dB |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|"
    );
    // `LEVEL_GENRES=pianohouse,eurobeat` で絞る
    let want = std::env::var("LEVEL_GENRES").unwrap_or_default();
    let gs: Vec<_> = GENRES
        .into_iter()
        .filter(|g| want.is_empty() || want.split(',').any(|w| w.parse().ok() == Some(*g)))
        .collect();
    for c in combos(&gs) {
        let rel: Vec<String> = c
            .rel
            .iter()
            .map(|(n, r, w)| format!("{n} {r:+.1} ({w:+.0})"))
            .collect();
        println!(
            "| {:?} | {} | {:.1} | {} | {:+.1} | {} | {:.0} | {:.0} | {:.0} | {:.2} | {:.1} ({:.1}) | {:.0} ({:.0}) | {:.2} |",
            c.genre,
            c.core,
            c.core_feats.rms,
            c.layers,
            c.d_rms,
            rel.join(", "),
            c.traits.0,
            c.traits.1,
            c.traits.2,
            c.traits.3,
            c.feats.air,
            c.core_feats.air,
            c.feats.density,
            c.core_feats.density,
            c.feats.mono_db
        );
    }
}

/// ジャンル × `SEEDS` の曲全体の RMS・peak (dBFS)。層の前後の比較用。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored song_levels_report --nocapture` (`LEVEL_GENRES=pianohouse,eurobeat` で絞る)
#[test]
#[ignore]
fn song_levels_report() {
    use crate::compose::tests::common::{SEEDS, rms_db};
    use crate::compose::*;
    let want = std::env::var("LEVEL_GENRES").unwrap_or_default();
    let gs: Vec<Genre> = GENRES
        .into_iter()
        .filter(|g| want.is_empty() || want.split(',').any(|w| w.parse::<Genre>().ok() == Some(*g)))
        .collect();
    let jobs: Vec<(Genre, u64)> = gs.iter().flat_map(|&g| SEEDS.map(|s| (g, s))).collect();
    let res: Vec<(Genre, u64, f64, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(g, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let peak = 20.0 * (pcm.iter().fold(0f32, |m, x| m.max(x.abs())) as f64).log10();
                    (g, seed, rms_db(&pcm), peak)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("| genre | seed | RMS dBFS | peak dBFS |\n|---|---|---|---|");
    for (g, seed, rms, peak) in res {
        println!("| {g:?} | {seed} | {rms:.2} | {peak:.2} |");
    }
}
