//! hard-techno の曲全体の音量 (描画する)

use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// ハードテクノの曲全体の音量 (docs/genres/hard-techno.md 9 章): seed 1〜12 と 56・60 (上限を超えていた曲) を描画し、RMS が -17〜-14 dBFS、peak がリミッタの
/// 天井 (-1 dBFS) の近く (-1.5 dBFS 以上)、モノラル化で -1.5 dB 以内、曲ごとのばらつき (最大 − 最小) が 1.5 dB 以内
#[test]
fn hard_techno_loudness() {
    loudness(
        Genre::HardTechno,
        (1..=12).chain([56, 60]),
        Loud {
            spread: 1.5,
            // 先読みのリミッタは標本の間の山で下げるので、標本の peak は狙い (天井の 0.3 dB 下) より低く出る曲がある (rawstyle と同じ)
            peak_min: |_| -1.5,
            ..LOUD
        },
    );
}
