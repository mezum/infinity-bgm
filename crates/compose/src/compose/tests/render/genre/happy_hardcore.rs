//! happy-hardcore の曲全体の音量と低域 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// ハッピーハードコアの曲全体の音量: seed 1〜12 と 62・116 (矩形のベースで大きかった曲。docs/genres/happy-hardcore.md 9 章) を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く
/// (-1.3 dBFS 以上)、モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn happy_hardcore_loudness() {
    let g = Genre::HappyHardcore;
    if skip_genre(g) {
        return;
    }
    let seeds: Vec<u64> = (1..=12).chain([62, 116]).collect();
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

/// 低域 (キット hardcore のキックと 8 分裏のベース。jcore の `low_overlap`): 6 曲で、裏の濁り (キックの尾の低域 /
/// ベースの低域) が +3 dB 以下 (裏打ちのベースが裏で主役)、頭のぶつかり (ベース / キック) が -6 dB 以下
#[test]
fn happy_hardcore_low_end() {
    let g = Genre::HappyHardcore;
    if skip_genre(g) {
        return;
    }
    let mut bad = vec![];
    for seed in 1..=6 {
        let (mud, clash) = super::jcore::low_overlap(&generate(g, seed, &Options::default()));
        println!("seed {seed}: 濁り {mud:.1} dB / ぶつかり {clash:.1} dB");
        if mud > 3.0 || clash > -6.0 {
            bad.push(format!("seed {seed}: 濁り {mud:.1} / ぶつかり {clash:.1}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
