//! eurobeat の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// ユーロビートの曲全体の音量とリミッタの潰し方 (docs/genres/eurobeat.md 18 章): オケヒの頭がキックと重なってリミッタを引く。
/// ばらつきは 1.5 dB 以内。seed 5・6 は一番潰れる曲
#[test]
fn eurobeat_loudness() {
    loudness(
        Genre::Eurobeat,
        SEEDS.iter().copied().chain([5, 6, 7]),
        Loud {
            spread: 1.5,
            ..LOUD
        },
    );
}
