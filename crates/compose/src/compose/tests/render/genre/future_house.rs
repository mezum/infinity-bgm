//! future-house の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, loudness};
use crate::compose::*;

/// フューチャーハウスの曲全体の音量: seed 1〜12 を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn future_house_loudness() {
    loudness(
        Genre::FutureHouse,
        SEEDS.iter().copied().chain(4..=12),
        LOUD,
    );
}

/// サブの候補ごとの低域
#[test]
fn future_house_bass_low_ends() {
    super::jcore::bass_low_ends(Genre::FutureHouse, 3, 3, f64::MIN..=-4.0, -9.0);
}
