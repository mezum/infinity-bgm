//! uk-hardcore の曲全体の音量と、キックの歪み (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// UK ハードコアの曲全体の音量: seed 1〜12 を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く
/// (-1.3 dBFS 以上)、モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn uk_hardcore_loudness() {
    let g = Genre::UkHardcore;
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

/// キックのトラックだけを描画した 2〜8 kHz のエネルギーの割合 (dB、全帯域に対して。`measure` の帯域)
fn kick_bite(g: Genre, seed: u64) -> f64 {
    let mut s = generate(g, seed, &Options::default());
    s.tracks.retain(|t| t.name == "kick");
    s.prune_buses();
    // マスターを 12 dB 下げてコンプ・リミッタを効かせない (ジャンルの master_volume の差が帯域の割合に出ないように)
    s.master.volume *= 0.25;
    measure(&crate::render(&s).unwrap().pcm).bands[3]
}

/// キックの硬さ (決め手): キックのトラックだけを描画し、2〜8 kHz の割合が同じ seed の happy-hardcore (同じキット hardcore、
/// クリップ・高域の持ち上げ無し) より 2.5 dB 以上大きい (seed 1〜2)
#[test]
fn uk_hardcore_kick_bite() {
    let g = Genre::UkHardcore;
    if skip_genre(g) {
        return;
    }
    let mut bad = vec![];
    for seed in 1..=2 {
        let (uk, hh) = (kick_bite(g, seed), kick_bite(Genre::HappyHardcore, seed));
        println!("seed {seed}: キックの 2〜8 kHz uk {uk:.1} dB / happy-hardcore {hh:.1} dB");
        if uk < hh + 2.5 {
            bad.push(format!("seed {seed}: uk {uk:.1} / happy {hh:.1}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ベースの候補ごとの低域
#[test]
fn uk_hardcore_bass_low_ends() {
    super::jcore::bass_low_ends(Genre::UkHardcore, 2, 5, f64::MIN..=7.0, -6.0);
}
