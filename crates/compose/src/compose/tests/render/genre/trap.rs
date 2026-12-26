//! trap の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// トラップの曲全体の音量: seed 1〜12 を描画し、RMS が -18〜-14 dBFS (導入・アウトロのドラムを抜いたので下限 -18。`rms_floor`)、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn trap_loudness() {
    if skip_genre(Genre::Trap) {
        return;
    }
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(4..=12).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (Genre::Trap, s)).collect();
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
        if !(rms_floor(Genre::Trap)..=-14.0).contains(&rms) || peak < -1.3 || mono < -1.5 || nan > 0
        {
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

/// 808 の候補ごとの低域。808 はキックと同じ拍で鳴る主役の低域なので、定番の値 (濁り -15〜-12 dB、ぶつかり -5〜-3 dB) を基に境目を置く
#[test]
fn trap_bass_low_ends() {
    super::jcore::bass_low_ends(Genre::Trap, 2, 4, f64::MIN..=-6.0, -1.0);
}
