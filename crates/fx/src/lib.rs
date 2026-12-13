//! 組み込みのエフェクト (docs/plugins.md の段 2b)。第三者のプラグインと同じく `ibgm-sdk` の trait で書く
//! (組み込みが SDK だけで書けることをコンパイラで確かめる)。共有の部品は `ibgm-dsp`。
//!
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順なので、変えると譜面の綴りが変わる。
//! 処理の中の計算の順番は PCM を決めるので、変えると既存の曲の音が変わる (`scripts/baseline.sh` で確かめる)。

use ibgm_sdk::EffectKind;

mod basic;

/// 組み込みのエフェクトの種類 (譜面の `type:` の名前で引く)
pub fn kind(name: &str) -> Option<&'static dyn EffectKind> {
    KINDS.iter().copied().find(|k| k.name() == name)
}

/// trait に移した組み込みのエフェクト
pub const KINDS: &[&dyn EffectKind] = &[
    &basic::Drive,
    &basic::Crush,
    &basic::Autopan,
    &basic::Width,
    &basic::Ringmod,
    &basic::Haas,
];
