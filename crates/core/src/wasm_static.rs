//! 静的な構成 (feature `static-builtin`。Web 版、docs/web_player.md の「実装の記録」) の `wasm` モジュール:
//! 組み込みのプラグインの crate を本体に直接つなぎ、`register` を呼んで種類を作る (wasmtime を使わない)。
//! 第三者の `.wasm` は読めない (読み込みのエラーにする)。`Kind`・`HIDDEN`・`synth`・`drum` は wasm.rs と同じ形

use ibgm_sdk::{BundleDesc, EffectKind, InstrumentKind, NodeKind, Registry};

/// プラグインの crate の `register`
type Register = fn(&mut Registry) -> Result<(), String>;

/// 組み込みのプラグイン (plugins-src/builtin/ の brake 以外。brake は ibgm-player がつなぐ)。
/// 足したら crates/core/Cargo.toml の feature `static-builtin` と依存にも足す (漏れは plugins.rs の `static_builtin_lists_all` が見つける)
pub(crate) const BUILTIN: &[(&str, Register)] = &[
    ("autopan", fx_autopan::register),
    ("chorus", fx_chorus::register),
    ("comp", fx_comp::register),
    ("crush", fx_crush::register),
    ("delay", fx_delay::register),
    ("drive", fx_drive::register),
    ("drum", inst_drum::register),
    ("duck", fx_duck::register),
    ("eq", fx_eq::register),
    ("filter", fx_filter::register),
    ("flanger", fx_flanger::register),
    ("fm4", inst_fm4::register),
    ("haas", fx_haas::register),
    ("hardclip", fx_hardclip::register),
    ("maximizer", fx_maximizer::register),
    ("notepan", fx_notepan::register),
    ("ott", fx_ott::register),
    ("phaser", fx_phaser::register),
    ("piano", inst_piano::register),
    ("reverb", fx_reverb::register),
    ("ringmod", fx_ringmod::register),
    ("saturate", fx_saturate::register),
    ("synth", inst_synth::register),
    ("tremolo", fx_tremolo::register),
    ("transient", fx_transient::register),
    ("wavetable", osc_wavetable::register),
    ("width", fx_width::register),
];

/// 読み込んだプラグインの種類
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Fx(&'static dyn EffectKind),
    Inst(&'static dyn InstrumentKind),
    Node(&'static dyn NodeKind),
    Bundle(&'static BundleDesc),
}

impl Kind {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Kind::Fx(k) => k.name(),
            Kind::Inst(k) => k.name(),
            Kind::Node(k) => k.name(),
            Kind::Bundle(b) => b.name,
        }
    }
}

/// 組み込みの音源で、登録簿には入れないもの (wasm.rs と同じ)
pub(crate) const HIDDEN: &[&str] = &["synth", "drum"];

/// 組み込みの種類 (`plugins::read_dirs` が先頭に足す)
pub(crate) fn builtin() -> Vec<Kind> {
    let mut r = Registry::new();
    for (name, register) in BUILTIN {
        register(&mut r).unwrap_or_else(|e| panic!("組み込みのプラグイン {name} の登録: {e}"));
    }
    let fx = r.effects().map(Kind::Fx);
    let inst = r.instruments().map(Kind::Inst);
    let nodes = r.nodes().map(Kind::Node);
    fx.chain(inst)
        .chain(nodes)
        .chain(r.bundles().map(Kind::Bundle))
        .collect()
}

/// `.wasm` は読まない: 組み込み (`builtin/` の下) は直接つないだものがあるので何も足さず、第三者のものはエラー
pub(crate) fn load(_bytes: &[u8], prefix: Option<&str>) -> Result<Vec<Kind>, String> {
    match prefix {
        None => Ok(vec![]),
        Some(_) => Err("静的な構成 (Web 版) では WASM のプラグインを読めません".into()),
    }
}

fn builtin_inst(name: &str) -> &'static dyn InstrumentKind {
    crate::plugins::wasm_kinds()
        .iter()
        .find_map(|k| match k {
            Kind::Inst(i) if i.name() == name => Some(*i),
            _ => None,
        })
        .expect("組み込みの音源")
}

pub(crate) fn synth() -> &'static dyn InstrumentKind {
    builtin_inst("synth")
}

pub(crate) fn drum() -> &'static dyn InstrumentKind {
    builtin_inst("drum")
}
