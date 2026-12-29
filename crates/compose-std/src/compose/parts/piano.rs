//! 物理モデルのピアノ (音源プラグイン `piano`。docs/physical_piano.md) の音色と、曲ごとの差し替え。
//! 使うジャンル: 静かなブレイクの鍵盤に euphoric・rawstyle・gabber・big-room・j-core・uplifting・happy-hardcore、
//! ブレイクのアルペジオに melodic-dubstep、鍵盤の全部とドロップの和音の重ねに future-bass、
//! ミニ・ブレイクの主旋律と和音に piano-house、エレピなどの曲のブレイクだけに uk-hardcore・prog-house・uplifting・melodic-dubstep ([`move_breaks`]) (割合と音量の倍率は各ジャンルのファイル)

use crate::compose::sound::timbre;
use crate::compose::{Builder, Draft, Part, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Instrument;

/// 物理モデルのグランドピアノ (ペダルは上げたまま。踏むにはパラメータ `pedal` をオートメーションで 1 にする)
pub fn physical_piano() -> Instrument {
    Instrument::plugin("piano", &[])
}

/// リリースを切ったもの (リリースカットピアノ)
pub fn cut_piano() -> Instrument {
    Instrument::plugin("piano", &[("damper", ibgm_sdk::Value::Num(CUT))])
}

/// 打つ瞬間 (20 ms ほど) だけを `db` 持ち上げる (`transient`)
pub fn punch(db: f32) -> FxSpec {
    FxSpec::plugin("transient", &[("attack", ibgm_sdk::Value::Num(db))])
}

/// リリースを切るときのダンパー (パラメータ `damper`、1/s)。離して約 20 ms で −40 dB (`sound::cut::RELEASE` と同じくらい)
pub const CUT: f32 = 200.0;
/// 普通のダンパー (`damper` の既定)
pub const RING: f32 = 40.0;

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

/// `keys` のブレイクの音符だけを、`share` の曲で物理モデルのピアノ (トラック `keys_pno`) に移す。ビルドの刻みなどは元の音色のまま。
/// `Hooks::finish` から呼ぶ (強弱の揺らぎを付けた後なので、ほかのトラックは変わらない)。エフェクト・パンは `keys` の写しで、
/// 音量に `gain` を掛ける。トラックは最後に足す (ほかの音源の乱数の種を動かさない)
pub fn move_breaks(s: &mut Draft, p: &Plan, share: f64, gain: f32) {
    let Some(t) = s.tracks.iter_mut().find(|t| t.name == "keys") else {
        return;
    };
    let brk = |bar: u32| {
        let mut secs = p.secs.iter().filter(|x| x.part == Part::Break);
        secs.any(|x| (x.at..x.end()).contains(&bar))
    };
    if !chosen(p, "keys", share) {
        return;
    }
    let mut pno = t.clone();
    pno.clips = t
        .clips
        .extract_if(.., |c| c.param.is_none() && brk(c.at.bar))
        .collect();
    if pno.clips.is_empty() {
        return;
    }
    // トラックとエフェクトのオートメーションは両方に (音源のパラメータは元の音色だけ)
    let lane = |x: &str| ["volume", "pan", "input"].contains(&x) || x.starts_with("fx.");
    let lanes = t.clips.iter();
    let lanes = lanes.filter(|c| c.param.as_deref().is_some_and(lane));
    for mut c in lanes.cloned() {
        // `volume` の値はトラックの音量を置き換えるので、こちらにも倍率を掛ける
        if c.param.as_deref() == Some("volume") {
            let mut clip = s.clips[&c.clip].clone();
            for x in clip.env.iter_mut().flat_map(|e| &mut e.0) {
                x.1 *= gain;
            }
            c.clip += "_pno";
            s.clips.insert(c.clip.clone(), clip);
        }
        pno.clips.push(c);
    }
    pno.name = "keys_pno".into();
    pno.inst = physical_piano();
    pno.volume *= gain;
    s.tracks.push(pno);
}
