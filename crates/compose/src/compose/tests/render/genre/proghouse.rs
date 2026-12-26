//! proghouse の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, loudness};
use crate::compose::*;

/// プログレッシブハウスの曲全体の音量 (docs/sound_design.md「プログレッシブハウス」): 10 曲を描画し、RMS が -17〜-14 dBFS、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは、
/// 長いブレイク (32 小節) の有無で差が出るので 2 dB 以内
#[test]
fn proghouse_loudness() {
    loudness(
        Genre::ProgHouse,
        SEEDS.iter().copied().chain([4, 5, 6, 7, 8]),
        LOUD,
    );
}
