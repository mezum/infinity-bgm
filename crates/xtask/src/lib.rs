//! WASM の材料のハッシュ (`cargo xtask wasm` が `.wasm` の横の `.src` に 1 ファイルずつ書き、
//! ibgm-core のテスト `wasm_builtin_matches_source` が今のソースと比べる)

use std::path::{Path, PathBuf};

/// プラグインの元のソースのグループ (`plugins-src/{グループ}/{プラグイン名}/` が 1 クレート) と、出来上がりの置き場所
const GROUPS: &[(&str, &str)] = &[
    ("builtin", "plugins/builtin"),
    ("example", "examples/plugins/example"),
];

/// 作る WASM の一覧 (リポジトリの根から): (パッケージ名, 置き場所, 材料のディレクトリ)。
/// `plugins-src/{グループ}/{フォルダ}/` の cdylib のクレート (`fx-eq` など) が `{置き場所}/{フォルダ}/{種類の接頭辞を除いたパッケージ名}.wasm`
/// (`plugins/builtin/eq/eq.wasm`・`examples/plugins/example/basic/gain.wasm`)。
/// 材料はクレートのフォルダと、依存 (`[dependencies]`) を辿ったワークスペースの共有の部品 (`crates/sdk` など)。ハッシュは `.wasm` の横の `.src`
pub fn wasm_files(root: &Path) -> std::io::Result<Vec<(String, String, Vec<String>)>> {
    let ws = std::fs::read_to_string(root.join("Cargo.toml"))?;
    let mut v = vec![];
    for (group, out) in GROUPS {
        let mut dirs: Vec<String> = std::fs::read_dir(root.join("plugins-src").join(group))?
            .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
            .collect::<Result<_, _>>()?;
        dirs.sort();
        for d in dirs {
            let dir = format!("plugins-src/{group}/{d}");
            let toml = std::fs::read_to_string(root.join(&dir).join("Cargo.toml"))?;
            if !toml
                .lines()
                .any(|l| l.starts_with("crate-type") && l.contains("cdylib"))
            {
                continue; // WASM にしないもの (繋ぎ方の dj-brake は本体が組み込む)
            }
            let pkg = toml
                .lines()
                .find_map(|l| l.strip_prefix("name = \""))
                .and_then(|l| l.strip_suffix('"'))
                .expect("Cargo.toml の name");
            let stem = pkg.split_once('-').map_or(pkg, |p| p.1);
            let mut src = vec![dir];
            deps(root, &ws, &toml, &mut src)?;
            v.push((pkg.to_string(), format!("{out}/{d}/{stem}.wasm"), src));
        }
    }
    Ok(v)
}

/// Cargo.toml の `[dependencies]` のうち、ワークスペースの path の依存 (`ibgm-sdk = { path = "crates/sdk" }`) を辿って src に足す
pub fn deps(root: &Path, ws: &str, toml: &str, src: &mut Vec<String>) -> std::io::Result<()> {
    let mut sec = "";
    for l in toml.lines().map(str::trim) {
        if l.starts_with('[') {
            sec = l;
            continue;
        }
        let Some(name) = l
            .split(['.', ' ', '='])
            .next()
            .filter(|n| sec == "[dependencies]" && !n.is_empty())
        else {
            continue;
        };
        let path = ws.lines().find_map(|w| {
            let rest = w.strip_prefix(name)?.trim_start().strip_prefix('=')?;
            Some(
                rest.split_once("path = \"")?
                    .1
                    .split('"')
                    .next()?
                    .to_string(),
            )
        });
        if let Some(p) = path.filter(|p| !src.contains(p)) {
            src.push(p.clone());
            deps(
                root,
                ws,
                &std::fs::read_to_string(root.join(&p).join("Cargo.toml"))?,
                src,
            )?;
        }
    }
    Ok(())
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
