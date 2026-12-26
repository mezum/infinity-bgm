//! breakbeat-hardcore の曲全体の音量 (描画する)

use super::uplifting::{LOUD, loudness};
use crate::compose::*;

/// 曲全体の音量: seed 1〜12 を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn breakbeat_hardcore_loudness() {
    loudness(Genre::BreakbeatHardcore, 1..=12, LOUD);
}

/// ベースの候補ごとの低域: 濁り 0 dB 以下、頭のぶつかり -1 dB 以下 (定番のサインは濁り -10〜-3 dB、ぶつかり -8〜-3 dB)
#[test]
fn breakbeat_hardcore_bass_low_ends() {
    super::jcore::bass_low_ends(Genre::BreakbeatHardcore, 2, 4, f64::MIN..=0.0, -1.0);
}
