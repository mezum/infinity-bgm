//! euphoric の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// ハードスタイルの曲全体の音量: 12 曲を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn euphoric_loudness() {
    loudness(
        Genre::Euphoric,
        SEEDS.iter().copied().chain(4..=10),
        Loud {
            // 先読みのリミッタは天井 (-1 dBFS) の 0.3 dB 下を狙うので、山がちょうど -1.3 に揃う曲がある
            peak_min: |_| -1.35,
            ..LOUD
        },
    );
}
