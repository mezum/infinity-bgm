//! peaktime の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// テクノの曲全体の音量 (docs/sound_design.md「テクノ」): ランブルのある曲と無い曲を混ぜた 8 曲 (`SEEDS` と、
/// 以前に外れた 14・40、ランブルの無い静かな 22) を描画し、RMS が -17〜-14 dBFS (`render_all` と同じ基準)、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)。ランブルの大きさは曲ごとに試し描画で揃えている
/// (`peaktime::level_rumble`) ので、ランブルの有無で平均が 1 dB 以上違わない
#[test]
fn peaktime_loudness() {
    if skip_genre(Genre::PeakTime) {
        return;
    }
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([14, 22, 40]).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (Genre::PeakTime, s)).collect();
    let res: Vec<(u64, bool, f64, f64)> = seeds
        .iter()
        .zip(songs(&jobs))
        .map(|(&seed, x)| {
            let s = generate(Genre::PeakTime, seed, &Options::default());
            let rumble = s.tracks.iter().any(|t| t.name == "rumble");
            (seed, rumble, x.rms_db, x.peak_db)
        })
        .collect();
    let mut bad = vec![];
    for &(seed, rumble, rms, peak) in &res {
        println!("seed {seed}: ランブル {rumble} / RMS {rms:.1} / peak {peak:.1} dBFS");
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 {
            bad.push(format!("seed {seed}: RMS {rms:.1} / peak {peak:.1}"));
        }
    }
    let mean = |on: bool| {
        let v: Vec<f64> = res.iter().filter(|x| x.1 == on).map(|x| x.2).collect();
        assert!(!v.is_empty(), "ランブル {on} の曲が無い");
        v.iter().sum::<f64>() / v.len() as f64
    };
    let d = mean(true) - mean(false);
    println!("ランブルの有無による平均の差 {d:+.2} dB");
    if d.abs() > 1.0 {
        bad.push(format!("ランブルの有無で {d:+.2} dB"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
