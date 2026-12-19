//! ウェーブテーブルのグロウルベース (docs/sound_issues_plan.md P14 の A)。使うジャンル: melodic-dubstep (ドロップの `bass`)。
//! シンセの主のオシレータに表 `growl` を差し、`lfo1` (拍に同期) → `osc1` (表の位置) で倍音を動かす。
//! 位置の基準・変調の深さ・LFO の速さは区間ごとにオートメーションで変える ([`POSITION`]・[`DEPTH`]・[`RATE`] の名前)。
//! ここを変えると使っているジャンルの曲が変わる

use crate::compose::Builder;
use crate::fx::FxSpec;
use crate::score::{Follow, Instrument};
use crate::synth::{LfoParams, ModDst, ModRoute, ModSrc};

/// 位置の基準 (差したノードのパラメータ)
pub const POSITION: &str = "osc.position";
/// lfo1 → osc1 の深さ (`growl_bass` が mods の先頭に置く)
pub const DEPTH: &str = "mods.0.depth";
/// lfo1 の周期 (拍)
pub const RATE: &str = "lfo1.sync";

/// `{type: ott, …}` (3 帯域の上下方向のコンプ)。`depth` は効きの深さ
pub fn ott(depth: f32) -> FxSpec {
    serde_saphyr::from_str(&format!("{{type: ott, depth: {depth}}}")).expect("ott は組み込み")
}

/// シンセ `inst` を、主のオシレータに表 `growl` (位置 `position`) を差したグロウルベースにしてトラックを作る。
/// 声 1 (mono)・グライド 60 ms・ユニゾン 3 (detune 0.1。資料の「ユニゾンで大きく」、重さの目安の上限)、組み込みのサブは切る
/// (最低域は別トラックのサブが持つ)。lfo1 はサイン・周期 2 拍 (資料の 1/2)、深さ `depth` で osc1 へ (mods の先頭)。
/// 後段は `fx` のまま (歪み → [`ott`] → eq の HP 150 Hz 前後、が資料の形)。osc2 など、ほかのシンセの値は `inst` のまま
#[allow(clippy::too_many_arguments)]
pub fn growl_bass(
    b: &mut Builder,
    track: &str,
    inst: Instrument,
    position: f32,
    depth: f32,
    volume: f32,
    fx: Vec<FxSpec>,
    def: (Follow, i32),
) {
    let Instrument::Synth(mut s) = inst else {
        panic!("グロウルベースはシンセに差す");
    };
    (s.voices, s.glide, s.sub) = (1, 0.06, 0.0);
    (s.unison, s.detune) = (3, 0.1);
    s.lfo1 = LfoParams {
        sync: 2.0,
        ..Default::default()
    };
    s.mods.insert(
        0,
        ModRoute {
            src: ModSrc::Lfo1,
            dst: ModDst::Osc1,
            depth,
        },
    );
    b.track(track, Instrument::Synth(s), volume, 0.0, fx, def);
    b.osc(
        track,
        "osc",
        crate::compose::sound::wavetable("growl", position),
    );
}
