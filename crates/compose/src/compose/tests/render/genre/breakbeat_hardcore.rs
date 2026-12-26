//! breakbeat-hardcore の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// 曲全体の音量: seed 1〜12 を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn breakbeat_hardcore_loudness() {
    let g = Genre::BreakbeatHardcore;
    if skip_genre(g) {
        return;
    }
    let seeds: Vec<u64> = (1..=12).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (g, s)).collect();
    let res: Vec<(u64, f64, f64, f64, usize)> = seeds
        .iter()
        .zip(songs(&jobs))
        .map(|(&seed, x)| (seed, x.rms_db, x.peak_db, x.mono_db, x.nan))
        .collect();
    let mut bad = vec![];
    for &(seed, rms, peak, mono, nan) in &res {
        println!(
            "seed {seed}: RMS {rms:.2} / peak {peak:.2} dBFS / モノラル化 {mono:.2} dB / NaN {nan}"
        );
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 || mono < -1.5 || nan > 0 {
            bad.push(format!(
                "seed {seed}: RMS {rms:.1} / peak {peak:.1} / モノ {mono:.2} / NaN {nan}"
            ));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 2.0 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ベースの候補ごとの低域。定番のサインの値 (濁り -10〜-3 dB、ぶつかり -8〜-3 dB) を基に境目を置く
#[test]
fn breakbeat_hardcore_bass_low_ends() {
    super::jcore::bass_low_ends(
        Genre::BreakbeatHardcore,
        2,
        4,
        f64::MIN..=f64::MAX,
        f64::MAX,
    );
}
