//! acid-house の曲全体の音量 (描画する)

use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// アシッドハウスの曲全体の音量 (docs/genres/acid-house.md 9 章): seed 1〜12 を描画し、RMS が -17〜-14 dBFS、peak がリミッタの
/// 天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化で -1.5 dB 以内、曲ごとのばらつき (最大 − 最小) が 1.5 dB 以内
#[test]
fn acid_house_loudness() {
    loudness(
        Genre::AcidHouse,
        1..=12,
        Loud {
            spread: 1.5,
            ..LOUD
        },
    );
}
