//! psytrance の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// サイケデリックトランスの曲全体の音量 (docs/sound_design.md「サイケデリックトランス」): 10 曲を描画し、RMS が -17〜-14 dBFS、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化 -1.5 dB 以内。曲ごとのばらつきは 1.5 dB 以内
#[test]
fn psytrance_loudness() {
    loudness(
        Genre::Psytrance,
        SEEDS.iter().copied().chain([4, 5, 6, 7, 8]),
        Loud {
            spread: 1.5,
            ..LOUD
        },
    );
}
