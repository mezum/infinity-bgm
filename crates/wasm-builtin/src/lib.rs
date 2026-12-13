//! 組み込みの WASM (`cargo xtask wasm`)。各クレートの `register` をまとめて公開する

pub fn register(r: &mut ibgm_sdk::Registry) -> Result<(), String> {
    ibgm_fx::register(r)?;
    fx_hardclip::register(r)?;
    inst_fm4::register(r)
}

ibgm_sdk::export_plugin!(register);
