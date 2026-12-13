//! `cargo xtask wasm`: WASM のプラグインをビルドしてリポジトリに置く (docs/plugins.md の「WASM プラグインの書き方」)。
//!   crates/wasm-builtin → crates/core/wasm/builtin.wasm (本体に埋め込む組み込みの音源・エフェクト)
//!   crates/plugins/fx-gain → examples/plugins/example/basic/gain.wasm (第三者の見本・読み込みのテスト)
//!   材料のソースのハッシュ → crates/core/wasm/builtin.src (テスト `wasm_builtin_matches_source` が作り直し忘れを捕まえる)
//! 組み込みのエフェクト・音源 (crates/fx・crates/dsp・crates/plugins・crates/sdk) を変えたら流してコミットする。
//! 要るもの: rustup target add wasm32-unknown-unknown

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("wasm") => {
            if let Err(e) = wasm() {
                eprintln!("xtask wasm: {e}");
                std::process::exit(1);
            }
        }
        _ => {
            eprintln!("使い方: cargo xtask wasm");
            std::process::exit(2);
        }
    }
}

fn wasm() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let home = |var: &str, dir: &str| {
        std::env::var_os(var).map(PathBuf::from).or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|h| PathBuf::from(h).join(dir))
        })
    };
    // パスを埋め込まない (どの機械でビルドしても同じバイト列にする)
    let mut flags = format!("--remap-path-prefix={}=.", root.display());
    for (var, dir, to) in [
        ("CARGO_HOME", ".cargo", "cargo"),
        ("RUSTUP_HOME", ".rustup", "rustup"),
    ] {
        if let Some(p) = home(var, dir) {
            flags += &format!(" --remap-path-prefix={}={to}", p.display());
        }
    }
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let ok = Command::new(cargo)
        .current_dir(&root)
        .env("RUSTFLAGS", flags)
        .args(["build", "--release", "--target", "wasm32-unknown-unknown"])
        .args(["-p", "wasm-builtin", "-p", "fx-gain"])
        .status()
        .map_err(|e| e.to_string())?
        .success();
    if !ok {
        return Err("wasm32 のビルドに失敗しました".into());
    }
    let t = root.join("target/wasm32-unknown-unknown/release");
    let io = |e: std::io::Error| e.to_string();
    for (from, to) in [
        ("wasm_builtin.wasm", "crates/core/wasm/builtin.wasm"),
        ("fx_gain.wasm", "examples/plugins/example/basic/gain.wasm"),
    ] {
        std::fs::copy(t.join(from), root.join(to)).map_err(io)?;
        println!("{to}");
    }
    let h = xtask::builtin_src_hash(&root).map_err(io)?;
    std::fs::write(root.join("crates/core/wasm/builtin.src"), format!("{h}\n")).map_err(io)?;
    println!("crates/core/wasm/builtin.src ({h})");
    Ok(())
}
