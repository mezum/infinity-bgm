//! deephouse の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// ディープハウスの曲全体の音量 (docs/sound_design.md「ディープハウス」): ベースの種類 (サブ寄り / テックハウスの
/// ローリング) を混ぜた 10 曲を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)。
/// 曲ごとのばらつき (最大 − 最小) は 1.5 dB 以内、ベースの種類による平均の差は 0.5 dB 以内 (`deephouse::master_trim`)
#[test]
fn deephouse_loudness() {
    if skip_genre(Genre::DeepHouse) {
        return;
    }
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([4, 6, 10, 12, 17]).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (Genre::DeepHouse, s)).collect();
    let res: Vec<(u64, bool, f64, f64)> = seeds
        .iter()
        .zip(songs(&jobs))
        .map(|(&seed, x)| {
            let o = Options::default();
            let tech = plan_for(Genre::DeepHouse.def(), seed, &o).kit.bass == "bass_tech";
            (seed, tech, x.rms_db, x.peak_db)
        })
        .collect();
    let mut bad = vec![];
    for &(seed, tech, rms, peak) in &res {
        println!("seed {seed}: テック {tech} / RMS {rms:.1} / peak {peak:.1} dBFS");
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 {
            bad.push(format!("seed {seed}: RMS {rms:.1} / peak {peak:.1}"));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.2), a.1.max(x.2)));
    let mean = |on: bool| {
        let v: Vec<f64> = res.iter().filter(|x| x.1 == on).map(|x| x.2).collect();
        assert!(!v.is_empty(), "テック {on} の曲が無い");
        v.iter().sum::<f64>() / v.len() as f64
    };
    let d = mean(true) - mean(false);
    println!(
        "ばらつき {:.2} dB、ベースの種類による平均の差 {d:+.2} dB",
        hi - lo
    );
    if hi - lo > 1.5 || d.abs() > 0.5 {
        bad.push(format!("ばらつき {:.2} dB、差 {d:+.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
