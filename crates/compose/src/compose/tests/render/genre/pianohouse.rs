//! piano-house の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// ピアノハウスの曲全体の音量 (docs/loudness_sweep.md): サブベースの有無・パッドの音色 (PWM / 暖かい) を混ぜた曲を描画し、
/// RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化の低下が 1.5 dB 以内。
/// 曲ごとのばらつき (最大 − 最小) は 1.6 dB 以内 (seed 1〜12・101〜130 の目標。いちばん大きい seed 8 と小さい 126 を
/// 入れているので、ほかのジャンルの 10 曲の 1.5 dB より広い)。seed 114 (PWM のパッドでモノラル化 -1.76 dB)・119・126 (RMS -17.3) は
/// 直す前に外れた曲
#[test]
fn pianohouse_loudness() {
    if skip_genre(Genre::PianoHouse) {
        return;
    }
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([8, 114, 119, 126]).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (Genre::PianoHouse, s)).collect();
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
                "seed {seed}: RMS {rms:.1} / peak {peak:.1} / モノラル化 {mono:.2}"
            ));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 1.6 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
