//! detroit-techno の曲全体の音量 (描画する)

use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// デトロイトテクノの曲全体の音量 (docs/genres/detroit-techno.md 9 章): seed 1〜12 を描画し、RMS が -17〜-14 dBFS、peak がリミッタの
/// 天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化で -1.5 dB 以内、曲ごとのばらつき (最大 − 最小) が 1.5 dB 以内
#[test]
fn detroit_techno_loudness() {
    loudness(
        Genre::DetroitTechno,
        1..=12,
        Loud {
            spread: 1.5,
            ..LOUD
        },
    );
}
