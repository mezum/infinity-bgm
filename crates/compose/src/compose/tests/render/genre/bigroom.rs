//! big-room の曲全体の音量 (描画する)

use crate::compose::*;

/// ビッグルームの曲全体の音量 (docs/loudness_sweep.md): seed 1〜12 と 129 (分けたサブベースで大きかった曲) を描画し、条件は
/// `uplifting_loudness` と同じ (RMS -17〜-14 dBFS・peak -1.3 dBFS 以上・モノラル化 -1.5 dB 以内・ばらつき 2 dB 以内)
#[test]
fn bigroom_loudness() {
    super::uplifting::loudness(Genre::Bigroom, &[129]);
}
