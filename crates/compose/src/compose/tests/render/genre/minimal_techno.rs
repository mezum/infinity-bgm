//! minimal-techno の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// ミニマルテクノの曲全体の音量 (docs/genres/minimal-techno.md 9 章): seed 1〜12 と 117 (変種 2 のキックで小さかった曲。9.6) を描画し、RMS が -17〜-14 dBFS、peak がリミッタの
/// 天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化で -1.5 dB 以内、曲ごとのばらつき (最大 − 最小) が 1.5 dB 以内
#[test]
fn minimal_techno_loudness() {
    if skip_genre(Genre::MinimalTechno) {
        return;
    }
    let seeds: Vec<u64> = (1..=12).chain([117]).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (Genre::MinimalTechno, s)).collect();
    let mut bad = vec![];
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for (&seed, x) in seeds.iter().zip(songs(&jobs)) {
        let (rms, peak, mono) = (x.rms_db, x.peak_db, x.mono_db);
        println!("seed {seed}: RMS {rms:.1} / peak {peak:.1} dBFS / モノラル化 {mono:.2} dB");
        (lo, hi) = (lo.min(rms), hi.max(rms));
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 || mono < -1.5 || x.nan > 0 {
            bad.push(format!(
                "seed {seed}: RMS {rms:.1} / peak {peak:.1} / モノラル化 {mono:.2}"
            ));
        }
    }
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 1.5 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
