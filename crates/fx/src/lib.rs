//! 組み込みのエフェクト (docs/plugins.md の段 2b)。第三者のプラグインと同じく `ibgm-sdk` の trait で書く
//! (組み込みが SDK だけで書けることをコンパイラで確かめる)。共有の部品は `ibgm-dsp`。
//!
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順なので、変えると譜面の綴りが変わる。
//! 処理の中の計算の順番は PCM を決めるので、変えると既存の曲の音が変わる (`scripts/baseline.sh` で確かめる)。

use ibgm_dsp::{Lfo, LfoWave};
use ibgm_sdk::{CTRL, EffectKind, Param, ParamDesc, ParamMap, Registry};

pub mod basic;
pub mod filter;
pub mod modulation;
pub mod sidechain;
pub mod space;

/// 組み込みの 17 種を本体の登録簿に足す (第三者のプラグインの `register` と同じ形)
pub fn register(r: &mut Registry) -> Result<(), String> {
    KINDS.iter().try_for_each(|k| r.add_effect(*k))
}

/// 組み込みのエフェクト (並びは譜面のエラーの「expected one of」の一覧の順)
pub const KINDS: &[&dyn EffectKind] = &[
    &filter::Filter,
    &filter::Eq,
    &basic::Drive,
    &basic::Crush,
    &modulation::Chorus,
    &space::Delay,
    &space::Reverb,
    &basic::Autopan,
    &basic::Width,
    &sidechain::Duck,
    &sidechain::Comp,
    &modulation::Flanger,
    &modulation::Phaser,
    &modulation::Tremolo,
    &basic::Ringmod,
    &basic::Haas,
    &sidechain::Notepan,
];

const fn num(name: &'static str, v: f32) -> ParamDesc {
    ParamDesc {
        name,
        default: Param::Num(v),
    }
}

const fn choice(name: &'static str, v: &'static str, all: &'static [&'static str]) -> ParamDesc {
    ParamDesc {
        name,
        default: Param::Choice(v, all),
    }
}

/// パラメータ `wave` (LFO の波形)
fn wave(p: &ParamMap) -> Result<LfoWave, String> {
    let s = p.text("wave")?;
    LfoWave::from_name(s).ok_or_else(|| format!("wave '{s}' はありません"))
}

/// デノーマル対策: 帰還路の極小値を 0 にする
#[inline]
fn flush(x: f32) -> f32 {
    if x.abs() < 1e-15 { 0.0 } else { x }
}

/// LFO の値を制御ブロックの先頭と末尾で求める (ch ごとに phase ずらす)。[ch][先頭/末尾]
fn ends(lfo: &Lfo, w: LfoWave, phase: f32) -> [[f32; 2]; 2] {
    [0, 1].map(|ch| {
        let off = ch as f32 * phase;
        [lfo.at(w, 0.0, off), lfo.at(w, CTRL as f32, off)]
    })
}

/// 制御ブロックの先頭と末尾の値 v の直線補間。off は制御ブロックの中のブロックの先頭、i はブロックの中の位置
#[inline]
fn lerp(v: [f32; 2], off: usize, i: usize) -> f32 {
    v[0] + (v[1] - v[0]) * ((off + i) as f32 / CTRL as f32)
}
