//! happy-hardcore の曲全体の音量と低域 (描画する)

use super::uplifting::{LOUD, loudness};
use crate::compose::*;

/// ハッピーハードコアの曲全体の音量: seed 1〜12 と 62・116 (矩形のベースで大きかった曲。docs/genres/happy-hardcore.md 9 章) を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く
/// (-1.3 dBFS 以上)、モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn happy_hardcore_loudness() {
    loudness(Genre::HappyHardcore, (1..=12).chain([62, 116]), LOUD);
}

/// 低域 (キット hardcore のキックと 8 分裏のベース。jcore の `low_overlap`): 6 曲で、裏の濁り (キックの尾の低域 /
/// ベースの低域) が +3 dB 以下 (裏打ちのベースが裏で主役)、頭のぶつかり (ベース / キック) が -6 dB 以下
#[test]
fn happy_hardcore_low_end() {
    super::jcore::low_ends(Genre::HappyHardcore, 3.0, -6.0);
}
