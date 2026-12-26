//! piano-house の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// ピアノハウスの曲全体の音量 (docs/loudness_sweep.md): サブベースの有無・パッドの音色 (PWM / 暖かい) を混ぜた曲を描画し、
/// RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化の低下が 1.5 dB 以内。
/// 曲ごとのばらつき (最大 − 最小) は 1.5 dB 以内。seed 114 (PWM のパッドでモノラル化 -1.76 dB)・119・126・64 (RMS -17.3〜-17.5)
/// は直す前に外れた曲
#[test]
fn pianohouse_loudness() {
    loudness(
        Genre::PianoHouse,
        SEEDS.iter().copied().chain([64, 114, 119, 126]),
        Loud {
            spread: 1.5,
            ..LOUD
        },
    );
}
