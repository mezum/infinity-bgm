//! peaktime の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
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
    let res = loudness(
        Genre::PeakTime,
        SEEDS.iter().copied().chain([14, 22, 40]),
        Loud {
            mono_min: f64::MIN,
            spread: f64::MAX,
            ..LOUD
        },
    );
    let mean = |on: bool| {
        let v: Vec<f64> = res
            .iter()
            .filter(|x| {
                let s = generate(Genre::PeakTime, x.0, &Options::default());
                s.tracks.iter().any(|t| t.name == "rumble") == on
            })
            .map(|x| x.1)
            .collect();
        assert!(!v.is_empty(), "ランブル {on} の曲が無い");
        v.iter().sum::<f64>() / v.len() as f64
    };
    let d = mean(true) - mean(false);
    println!("ランブルの有無による平均の差 {d:+.2} dB");
    assert!(d.abs() <= 1.0, "ランブルの有無で {d:+.2} dB");
}
