//! synthwave の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// シンセウェーブの曲全体の音量 (docs/sound_design.md「シンセウェーブ」): 12 曲を描画し、RMS が -18〜-14 dBFS (導入・アウトロのドラムを抜いたので下限 -18。`rms_floor`)、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化の低下が 1.5 dB 以内。曲ごとのばらつき
/// (最大 − 最小) は 1.5 dB 以内。seed 104 (モノラル化 -1.51 dB)・59 は直す前にパッドの幅で外れた / 外れかけた曲
/// (docs/loudness_sweep.md 3 章)
#[test]
fn synthwave_loudness() {
    loudness(
        Genre::Synthwave,
        SEEDS.iter().copied().chain([4, 6, 10, 12, 17, 59, 104]),
        Loud {
            rms_min: rms_floor(Genre::Synthwave),
            spread: 1.5,
            ..LOUD
        },
    );
}
