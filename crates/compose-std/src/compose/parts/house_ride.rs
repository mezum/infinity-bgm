//! ハウス系のドロップのライド (構成の雛形の 2 回目のドロップ。docs/form_per_genre.md 11 章)。使うジャンル: electro-house・future-house

use crate::compose::Builder;
use crate::compose::sound::{drum, fx};
use crate::fx::FxSpec;
use crate::score::Follow;
use crate::synth::{DrumKind, DrumKit};

/// ドロップのライド: 区間 (頭, 小節数) ごとに短い金属的なライドの 8 分 (裏を強く。共通の `ride_eighths`)。トラック `ride` を
/// 並びの最後に足す。音は big-room の `drop_ride` に倣い、キットだけハウス。[推定] 音量・減衰・明るさ・パン
pub fn drop_ride(b: &mut Builder, spans: &[(u32, u32)]) {
    if spans.iter().all(|x| x.1 == 0) {
        return;
    }
    b.track(
        "ride",
        drum(DrumKind::Ride, |d| {
            (d.kit, d.decay, d.tone) = (DrumKit::House, 0.45, 0.8);
        }),
        0.09,
        0.25,
        vec![fx!(Eq { hp: 2500.0 })],
        (Follow::None, 0),
    );
    for &(a, n) in spans {
        b.put("ride", "ride_eighths", a, n);
    }
}
