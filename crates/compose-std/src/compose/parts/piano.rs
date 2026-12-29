//! 物理モデルのピアノ (音源プラグイン `piano`。docs/physical_piano.md) の音色と、曲ごとの差し替え。
//! 使うジャンル: 静かなブレイクの鍵盤に euphoric・rawstyle・gabber・big-room・j-core・uplifting・happy-hardcore、
//! ブレイクのアルペジオに melodic-dubstep (割合と音量の倍率は各ジャンルのファイル)

use crate::compose::sound::timbre;
use crate::compose::{Builder, Plan, Rng};
use crate::score::Instrument;

/// 物理モデルのグランドピアノ (ペダルは上げたまま。踏むにはパラメータ `pedal` をオートメーションで 1 にする)
pub fn physical_piano() -> Instrument {
    Instrument::plugin("piano", &[])
}

/// この曲の `track` に使うか。乱数は専用の系列なので、使わない曲は何も変わらない
pub fn chosen(p: &Plan, track: &str, share: f64) -> bool {
    Rng::new(p.seed, &format!("piano:{}:{track}", p.genre.rng_name())).chance(share)
}

/// `track` (作ってある鍵盤) の音源を `share` の曲で物理モデルのピアノに替え、音量に `gain` を掛ける
/// (元の音色と同じラウドネスになる倍率。`timbre_gain_report` で測る)
pub fn swap(b: &mut Builder, p: &Plan, track: &str, share: f64, gain: f32) {
    let i = chosen(p, track, share) as usize;
    let &(physical, gain) = timbre(track, &[(false, 1.0), (true, gain)], i, |x| x.1);
    if !physical {
        return;
    }
    let t = b.tracks.iter_mut().find(|t| t.name == track);
    let t = t.expect("差し替える鍵盤のトラック");
    t.inst = physical_piano();
    t.volume *= gain;
}
