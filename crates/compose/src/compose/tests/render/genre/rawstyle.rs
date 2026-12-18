//! rawstyle の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// ロウスタイルの曲全体の音量: seed 1〜12 を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBTP) に届く
/// (標本の peak で -1.5 dBFS 以上。天井は標本の間の山で決まるので、標本の peak は曲により 0.2〜0.4 dB 下に出る。
/// 進行の候補を増やしたときに -1.3 では 2 曲が外れた。docs/genres/rawstyle.md 16 章)、モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn rawstyle_loudness() {
    let g = Genre::Rawstyle;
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
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.5 || mono < -1.5 || nan > 0 {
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
