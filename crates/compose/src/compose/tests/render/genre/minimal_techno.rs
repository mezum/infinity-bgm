//! minimal-techno の曲全体の音量 (描画する)

use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// ミニマルテクノの曲全体の音量 (docs/genres/minimal-techno.md 9 章): seed 1〜12 と 117 (変種 2 のキックで小さかった曲。9.6) を描画し、RMS が -17〜-14 dBFS、peak がリミッタの
/// 天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化で -1.5 dB 以内、曲ごとのばらつき (最大 − 最小) が 1.5 dB 以内
#[test]
fn minimal_techno_loudness() {
    loudness(
        Genre::MinimalTechno,
        (1..=12).chain([117]),
        Loud {
            spread: 1.5,
            // 2.36 dB の曲が残る (docs/genres/minimal-techno.md 19 章)
            squash: (2.5, 3.0),
            ..LOUD
        },
    );
}
