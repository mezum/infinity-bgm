//! 組み込みのエフェクト `tremolo` (`cargo xtask wasm` が plugins/builtin/tremolo/tremolo.wasm に置く)
#![cfg_attr(target_arch = "wasm32", no_main)]

fn register(r: &mut ibgm_sdk::Registry) -> Result<(), String> {
    r.add_effect(&ibgm_fx::modulation::Tremolo)
}

ibgm_sdk::export_plugin!(register);

/// ネイティブのビルド (`cargo build --workspace`) を通すだけ (中身は wasm32 でだけ使う)
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let _ = register;
}
