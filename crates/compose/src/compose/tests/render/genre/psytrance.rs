//! psytrance の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// サイケデリックトランスの曲全体の音量 (docs/sound_design.md「サイケデリックトランス」): 10 曲を描画し、RMS が -17〜-14 dBFS、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化 -1.5 dB 以内。曲ごとのばらつきは 1.5 dB 以内
#[test]
fn psytrance_loudness() {
    if skip_genre(Genre::Psytrance) {
        return;
    }
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([4, 5, 6, 7, 8]).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (Genre::Psytrance, s)).collect();
    let res: Vec<(u64, f64, f64, f64)> = seeds
        .iter()
        .zip(songs(&jobs))
        .map(|(&seed, x)| (seed, x.rms_db, x.peak_db, x.mono_db))
        .collect();
    let mut bad = vec![];
    for &(seed, rms, peak, mono) in &res {
        println!("seed {seed}: RMS {rms:.1} / peak {peak:.1} dBFS / モノラル化 {mono:.2} dB");
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 || mono < -1.5 {
            bad.push(format!(
                "seed {seed}: RMS {rms:.1} / peak {peak:.1} / モノ {mono:.2}"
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
