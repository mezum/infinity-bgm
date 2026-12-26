//! trap の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// トラップの曲全体の音量: seed 1〜12 を描画し、RMS が -18〜-14 dBFS (導入・アウトロのドラムを抜いたので下限 -18。`rms_floor`)、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn trap_loudness() {
    loudness(
        Genre::Trap,
        SEEDS.iter().copied().chain(4..=12),
        Loud {
            rms_min: rms_floor(Genre::Trap),
            ..LOUD
        },
    );
}

/// 808 の候補ごとの低域。808 はキックと同じ拍で鳴る主役の低域なので、定番の値 (濁り -15〜-12 dB、ぶつかり -5〜-3 dB) を基に境目を置く
#[test]
fn trap_bass_low_ends() {
    super::jcore::bass_low_ends(Genre::Trap, 2, 4, f64::MIN..=-6.0, -1.0);
}
