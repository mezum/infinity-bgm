//! 物理モデルのピアノ (音源プラグイン `piano`。docs/physical_piano.md) の音色。まだどのジャンルも使っていない

use crate::score::Instrument;

/// 物理モデルのグランドピアノ (ペダルは上げたまま。踏むにはパラメータ `pedal` をオートメーションで 1 にする)
pub fn physical_piano() -> Instrument {
    Instrument::plugin("piano", &[])
}
