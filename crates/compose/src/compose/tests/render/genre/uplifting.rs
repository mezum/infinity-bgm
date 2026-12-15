//! uplifting の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// アップリフティングの曲全体の音量 (docs/loudness_sweep.md): seed 1〜12 と 58・61・121 (小さかった曲) を描画し、RMS が -17〜-14 dBFS、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn uplifting_loudness() {
    loudness(Genre::Uplifting, &[58, 61, 121]);
}

/// `*_loudness` の共通の形: seed 1〜12 と `extra` を描画して、RMS -17〜-14 dBFS・peak -1.3 dBFS 以上・モノラル化 -1.5 dB 以内・
/// NaN 無し・ばらつき 2 dB 以内
pub(super) fn loudness(g: Genre, extra: &[u64]) {
    if skip_genre(g) {
        return;
    }
    let seeds: Vec<u64> = (1..=12).chain(extra.iter().copied()).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (g, s)).collect();
    let mut bad = vec![];
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for (&seed, x) in seeds.iter().zip(songs(&jobs)) {
        let (rms, peak, mono) = (x.rms_db, x.peak_db, x.mono_db);
        println!(
            "seed {seed}: RMS {rms:.2} / peak {peak:.2} dBFS / モノラル化 {mono:.2} dB / NaN {}",
            x.nan
        );
        (lo, hi) = (lo.min(rms), hi.max(rms));
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 || mono < -1.5 || x.nan > 0 {
            bad.push(format!(
                "seed {seed}: RMS {rms:.1} / peak {peak:.1} / モノラル化 {mono:.2} / NaN {}",
                x.nan
            ));
        }
    }
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 2.0 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
