//! 組み込みの WASM の材料のハッシュ (`cargo xtask wasm` が `plugins/ibgm/builtin/builtin.src` に書き、
//! ibgm-core のテスト `wasm_builtin_matches_source` が今のソースと比べる)

use std::path::{Path, PathBuf};

/// 組み込みの WASM (リポジトリの根からの位置)
pub const BUILTIN_WASM: &str = "plugins/ibgm/builtin/builtin.wasm";
/// 材料のハッシュ (リポジトリの根からの位置)
pub const BUILTIN_HASH: &str = "plugins/ibgm/builtin/builtin.src";

/// 組み込みの WASM と見本の WASM の材料 (リポジトリの根からの位置)
pub const BUILTIN_SRC: &[&str] = &[
    "crates/sdk",
    "crates/dsp",
    "crates/fx",
    "crates/osc",
    "crates/synth",
    "crates/wasm-builtin",
    "crates/plugins/fx-hardclip",
    "crates/plugins/inst-fm4",
    "crates/plugins/fx-gain",
];

/// 材料のファイルの (位置, 中身) の FNV-1a 64 の 16 進。CR は除く (Windows の改行の変換で変わらないように)
pub fn builtin_src_hash(root: &Path) -> std::io::Result<String> {
    fn walk(d: &Path, rel: &str, out: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
        for e in std::fs::read_dir(d)? {
            let e = e?;
            let rel = format!("{rel}/{}", e.file_name().to_string_lossy());
            if e.file_type()?.is_dir() {
                walk(&e.path(), &rel, out)?;
            } else {
                out.push((rel, e.path()));
            }
        }
        Ok(())
    }
    let mut files = vec![];
    for d in BUILTIN_SRC {
        walk(&root.join(d), d, &mut files)?;
    }
    files.sort();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (rel, path) in files {
        let body = std::fs::read(path)?;
        let bytes = rel
            .bytes()
            .chain([0])
            .chain(body.into_iter().filter(|b| *b != b'\r'));
        for b in bytes.chain([0]) {
            h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    Ok(format!("{h:016x}"))
}
