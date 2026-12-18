//! synthwave の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// シンセウェーブの曲全体の音量 (docs/sound_design.md「シンセウェーブ」): 12 曲を描画し、RMS が -18〜-14 dBFS (導入・アウトロのドラムを抜いたので下限 -18。`rms_floor`)、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化の低下が 1.5 dB 以内。曲ごとのばらつき
/// (最大 − 最小) は 1.5 dB 以内。seed 104 (モノラル化 -1.51 dB)・59 は直す前にパッドの幅で外れた / 外れかけた曲
/// (docs/loudness_sweep.md 3 章)
#[test]
fn synthwave_loudness() {
    if skip_genre(Genre::Synthwave) {
        return;
    }
    let seeds: Vec<u64> = SEEDS
        .iter()
        .copied()
        .chain([4, 6, 10, 12, 17, 59, 104])
        .collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (Genre::Synthwave, s)).collect();
    let res: Vec<(u64, f64, f64, f64)> = seeds
        .iter()
        .zip(songs(&jobs))
        .map(|(&seed, x)| (seed, x.rms_db, x.peak_db, x.mono_db))
        .collect();
    let mut bad = vec![];
    for &(seed, rms, peak, mono) in &res {
        println!("seed {seed}: RMS {rms:.1} / peak {peak:.1} dBFS / モノラル化 {mono:.2} dB");
        if !(rms_floor(Genre::Synthwave)..=-14.0).contains(&rms) || peak < -1.3 || mono < -1.5 {
            bad.push(format!(
                "seed {seed}: RMS {rms:.1} / peak {peak:.1} / モノラル化 {mono:.2}"
            ));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 1.5 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
