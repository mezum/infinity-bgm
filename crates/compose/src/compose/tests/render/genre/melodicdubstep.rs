//! melodicdubstep の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// ダブステップの曲全体の音量 (docs/sound_design.md「ダブステップ」): 10 曲を描画し、RMS が -18〜-14 dBFS (導入・アウトロのドラムを抜いたので下限 -18。`rms_floor`)、peak が
/// リミッタの天井 (-1 dBFS) の近く (-1.5 dBFS 以上。ウォブル・サブの持続音が主で波高率の小さい短い曲は天井に届く手前で
/// RMS の上限に近づくので、他のジャンルの -1.3 より 0.2 dB 緩い)。ウォブルとサブで曲ごとにばらつきやすいので、
/// 最大 − 最小を 1.5 dB 以内に
#[test]
fn melodicdubstep_loudness() {
    if skip_genre(Genre::MelodicDubstep) {
        return;
    }
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([4, 6, 10, 12, 17]).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (Genre::MelodicDubstep, s)).collect();
    let res: Vec<(u64, f64, f64)> = seeds
        .iter()
        .zip(songs(&jobs))
        .map(|(&seed, x)| (seed, x.rms_db, x.peak_db))
        .collect();
    let mut bad = vec![];
    for &(seed, rms, peak) in &res {
        println!("seed {seed}: RMS {rms:.1} / peak {peak:.1} dBFS");
        if !(rms_floor(Genre::MelodicDubstep)..=-14.0).contains(&rms) || peak < -1.5 {
            bad.push(format!("seed {seed}: RMS {rms:.1} / peak {peak:.1}"));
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
