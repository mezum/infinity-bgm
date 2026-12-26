//! rawstyle の曲全体の音量 (描画する)

use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// ロウスタイルの曲全体の音量: seed 1〜12 を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBTP) に届く
/// (標本の peak で -1.5 dBFS 以上。天井は標本の間の山で決まるので、標本の peak は曲により 0.2〜0.4 dB 下に出る。
/// 進行の候補を増やしたときに -1.3 では 2 曲が外れた。docs/genres/rawstyle.md 16 章)、モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn rawstyle_loudness() {
    loudness(
        Genre::Rawstyle,
        1..=12,
        Loud {
            peak_min: |_| -1.5,
            ..LOUD
        },
    );
}
