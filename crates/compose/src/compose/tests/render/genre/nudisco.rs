//! nudisco の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// ニューディスコの曲全体の音量 (docs/sound_design.md「ニューディスコ」): 10 曲を描画し、RMS が -17〜-14 dBFS、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)。曲ごとのばらつき (最大 − 最小) は 1.5 dB 以内
#[test]
fn nudisco_loudness() {
    loudness(
        Genre::NuDisco,
        SEEDS.iter().copied().chain([4, 6, 10, 12, 17]),
        Loud {
            mono_min: f64::MIN,
            spread: 1.5,
            ..LOUD
        },
    );
}
