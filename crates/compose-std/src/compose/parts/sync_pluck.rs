//! オシレータのハードシンクのプラック (docs/sound_issues_plan.md P14 の D)。使うジャンル: electro-house (ドロップのリフの `stab_pluck`)。
//! シンセの主のオシレータに表 `sync` (従の鋸歯の周波数 = 主の 1〜8 倍) を差し、`env2` → `osc1` (表の位置) で発音の頭だけ従を高くする。
//! 音の高さは主のまま、倍音の山だけが「キュッ」と下りる。
//! ここを変えると使っているジャンルの曲が変わる

use crate::compose::Builder;
use crate::compose::sound::{adsr, wavetable};
use crate::fx::FxSpec;
use crate::score::{Follow, Instrument};
use crate::synth::{EnvParams, FilterMode, ModDst, ModRoute, ModSrc, SynthParams, Wave};

/// 下り切った後の表の位置。従が主の 14 半音 10 セント上 (2.26 倍 = 1 + 7 × 0.18)
const REST: f32 = 0.18;
/// 頭で足す位置 (従が主の 6.5 倍 = 約 32 半音上から下りる)
const SWEEP: f32 = 0.6;

/// ハードシンクのプラックのトラックを作る。単音のリフ用 (声 2 は前の音の余韻の分)
pub fn sync_pluck(
    b: &mut Builder,
    track: &str,
    volume: f32,
    pan: f32,
    fx: Vec<FxSpec>,
    def: (Follow, i32),
) {
    let mut s = SynthParams {
        voices: 2,
        unison: 2,
        detune: 0.06,
        spread: 1.0,
        // シンクしない鋸歯を小さく重ねる (主の音の高さの支え)
        osc2: Wave::Saw,
        osc2_level: 0.25,
        ..Default::default()
    };
    adsr(&mut s, 0.001, 0.25, 0.0, 0.1);
    s.env2 = EnvParams {
        attack: 0.001,
        decay: 0.12,
        sustain: 0.0,
        release: 0.1,
    };
    for (src, dst, depth) in [
        (ModSrc::Env2, ModDst::Osc1, SWEEP),
        // 倍音の山は音の高さと一緒に上がるので、カットオフも少し追わせる (オクターブ上の音が痩せない)
        (ModSrc::Keytrack, ModDst::Cutoff, 0.4),
    ] {
        s.mods.push(ModRoute { src, dst, depth });
    }
    // ローパスは倍音の山 (従の周波数) より上に置き、シンクの動きを隠さない
    let f = &mut s.filter;
    (f.mode, f.cutoff, f.reso, f.env, f.decay) = (FilterMode::Lp, 1500.0, 0.1, 2.0, 0.15);
    b.track(track, Instrument::Synth(s), volume, pan, fx, def);
    b.osc(track, "osc", wavetable("sync", REST));
}
