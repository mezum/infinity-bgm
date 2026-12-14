//! 組み込みの音源 `fm4` (`cargo xtask wasm` が plugins/builtin/fm4/fm4.wasm に置く)
#![cfg_attr(target_arch = "wasm32", no_main)]

fn register(r: &mut ibgm_sdk::Registry) -> Result<(), String> {
    inst_fm4::register(r)
}

ibgm_sdk::export_plugin!(register);

/// ネイティブのビルド (`cargo build --workspace`) を通すだけ (中身は wasm32 でだけ使う)
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let _ = register;
}
