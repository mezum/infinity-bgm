//! WASM の材料のハッシュ (`cargo xtask wasm` が `.wasm` の横の `.src` に 1 ファイルずつ書き、
//! ibgm-core のテスト `wasm_builtin_matches_source` が今のソースと比べる)

use std::path::{Path, PathBuf};

const FX: &[&str] = &["crates/sdk", "crates/dsp", "crates/fx"];
const SYNTH: &[&str] = &["crates/sdk", "crates/dsp", "crates/osc", "crates/synth"];

/// 組み込みの WASM の名前と材料のクレート。名前は入口 `crates/wasm-builtin/src/bin/{名前}.rs`、
/// 置き場所 `plugins/builtin/{名前}/{名前}.wasm`、中の種類の名前 (譜面の `type:`) のどれとも同じ
pub const BUILTINS: &[(&str, &[&str])] = &[
    ("filter", FX),
    ("eq", FX),
    ("drive", FX),
    ("crush", FX),
    ("chorus", FX),
    ("delay", FX),
    ("reverb", FX),
    ("autopan", FX),
    ("width", FX),
    ("duck", FX),
    ("comp", FX),
    ("flanger", FX),
    ("phaser", FX),
    ("tremolo", FX),
    ("ringmod", FX),
    ("haas", FX),
    ("notepan", FX),
    ("hardclip", &["crates/sdk", "crates/plugins/fx-hardclip"]),
    ("fm4", &["crates/sdk", "crates/plugins/inst-fm4"]),
    ("synth", SYNTH),
    ("drum", SYNTH),
];

/// 第三者の見本の WASM (crates/plugins/fx-gain。本体の読み込みのテストにも使う)
pub const EXAMPLE_WASM: &str = "examples/plugins/example/basic/gain.wasm";

/// 組み込みの `.wasm` の位置 (リポジトリの根から)
pub fn builtin_wasm(name: &str) -> String {
    format!("plugins/builtin/{name}/{name}.wasm")
}

/// ハッシュを書く `.wasm` の (位置, 材料のディレクトリ・ファイル) の一覧 (リポジトリの根から)。ハッシュは `.wasm` の横の `.src`
pub fn wasm_files() -> Vec<(String, Vec<String>)> {
    let mut v: Vec<_> = BUILTINS
        .iter()
        .map(|(n, src)| {
            let mut s: Vec<String> = src.iter().map(|d| d.to_string()).collect();
            s.push("crates/wasm-builtin/Cargo.toml".into());
            s.push(format!("crates/wasm-builtin/src/bin/{n}.rs"));
            (builtin_wasm(n), s)
        })
        .collect();
    v.push((
        EXAMPLE_WASM.into(),
        vec!["crates/sdk".into(), "crates/plugins/fx-gain".into()],
    ));
    v
}

/// `.wasm` の横のハッシュのファイル
pub fn src_file(wasm: &str) -> String {
    format!("{}.src", wasm.trim_end_matches(".wasm"))
}

/// 材料 (ディレクトリかファイル) の (位置, 中身) の FNV-1a 64 の 16 進。CR は除く (Windows の改行の変換で変わらないように)
pub fn src_hash(root: &Path, src: &[String]) -> std::io::Result<String> {
    fn walk(d: &Path, rel: &str, out: &mut Vec<(String, PathBuf)>) -> std::io::Result<()> {
        if !d.is_dir() {
            out.push((rel.to_string(), d.to_path_buf()));
            return Ok(());
        }
        for e in std::fs::read_dir(d)? {
            let e = e?;
            walk(
                &e.path(),
                &format!("{rel}/{}", e.file_name().to_string_lossy()),
                out,
            )?;
        }
        Ok(())
    }
    let mut files = vec![];
    for d in src {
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
