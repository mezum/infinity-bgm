//! 開発・配布の手順 (docs/plugins.md の「WASM プラグインの書き方」と 4.1.32)。
//!
//! `cargo xtask wasm`: WASM のプラグインをビルドしてリポジトリに置き、`cargo xtask plugins` もする。
//!   plugins-src/builtin/{名前}/ → plugins/builtin/{名前}/{名前}.wasm (組み込みの音源・エフェクト。1 プラグイン 1 クレート。本体が実行時に読む)
//!   plugins-src/example/basic/ → examples/plugins/example/basic/gain.wasm (第三者の見本・読み込みのテスト)
//!   材料のソースのハッシュ → 各 `.wasm` の横の `.src` (テスト `wasm_builtin_matches_source` が作り直し忘れを捕まえる)
//!   プラグイン (plugins-src/) や共有の部品 (crates/sdk・crates/dsp・crates/osc) を変えたら流してコミットする。
//!   要るもの: rustup target add wasm32-unknown-unknown
//! `cargo xtask plugins`: リポジトリの plugins/ を target/debug・target/release の実行ファイルの横に置く
//!   (別のカレントディレクトリから target/release/infinity-bgm(-cli) を起動しても組み込みが見つかるように)。
//!   Unix ではリンク (作り直しても古くならない)、Windows では写し。wasm32 のツールは要らない
//! `cargo xtask dist [DIR]`: `cargo build --release` して、配布物 (実行ファイル + 横の plugins/) を DIR (既定 target/dist) に作る
//! `cargo xtask live [--interval 分] [--upstream REF] [-- アプリの引数...]`: 自動更新して動かし続ける監視 (`cargo live` の中身。live.rs)
//! `cargo xtask wavdiff A.wav B.wav`: 2 つの WAV の差の大きさと位置 (wavdiff.rs。描画の変更の前後を比べる)

use std::path::{Path, PathBuf};
use std::process::Command;

mod live;
mod wavdiff;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("wasm") => wasm().and_then(|_| plugins()),
        Some("plugins") => plugins(),
        Some("dist") => dist(args.get(1).map(PathBuf::from)),
        Some("wavdiff") => wavdiff::main(&args[1..]),
        Some("live") => match live::main_with(&args[1..]) {
            Ok(code) => std::process::exit(code),
            Err(e) => Err(e),
        },
        _ => {
            eprintln!(
                "使い方: cargo xtask wasm | plugins | dist [DIR] | live [...] | wavdiff A.wav B.wav"
            );
            std::process::exit(2);
        }
    };
    if let Err(e) = r {
        eprintln!("xtask {}: {e}", args[0]);
        std::process::exit(1);
    }
}

fn root() -> Result<PathBuf, String> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())
}

fn target(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(|t| root.join(t))
        .unwrap_or_else(|| root.join("target"))
}

fn cargo() -> Command {
    Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
}

fn io(e: std::io::Error) -> String {
    e.to_string()
}

fn wasm() -> Result<(), String> {
    let root = root()?;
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
    let files = xtask::wasm_files(&root).map_err(io)?;
    // 1 回の cargo で全部 (依存のコンパイルは 1 回)
    let pkgs = files.iter().flat_map(|(pkg, _, _)| ["-p", pkg.as_str()]);
    let ok = cargo()
        .current_dir(&root)
        .env("RUSTFLAGS", flags)
        .args(["build", "--release", "--target", "wasm32-unknown-unknown"])
        .args(pkgs)
        .status()
        .map_err(io)?
        .success();
    if !ok {
        return Err("wasm32 のビルドに失敗しました".into());
    }
    let t = target(&root).join("wasm32-unknown-unknown/release");
    for (pkg, wasm, src) in files {
        std::fs::create_dir_all(root.join(&wasm).parent().unwrap()).map_err(io)?;
        let built = format!("{}.wasm", pkg.replace('-', "_"));
        std::fs::copy(t.join(built), root.join(&wasm)).map_err(io)?;
        let h = xtask::src_hash(&root, &src).map_err(io)?;
        let f = xtask::src_file(&wasm);
        std::fs::write(root.join(&f), format!("{h}\n")).map_err(io)?;
        println!("{wasm} ({h})");
    }
    Ok(())
}

/// target/{debug,release}/plugins をリポジトリの plugins/ に向ける
fn plugins() -> Result<(), String> {
    let root = root()?;
    let target = target(&root);
    for profile in ["debug", "release"] {
        let to = target.join(profile).join("plugins");
        std::fs::create_dir_all(target.join(profile)).map_err(io)?;
        // 前のもの (リンクか写し) を外す
        match std::fs::symlink_metadata(&to) {
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(&to).map_err(io)?,
            Ok(_) => std::fs::remove_file(&to).map_err(io)?,
            Err(_) => {}
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("plugins"), &to).map_err(io)?;
        #[cfg(not(unix))]
        copy_plugins(&root.join("plugins"), &to)?;
        println!("{}", to.display());
    }
    Ok(())
}

/// plugins/ の `.wasm`・`.yaml` を写す (フォルダの構成はそのまま)
fn copy_plugins(from: &Path, to: &Path) -> Result<(), String> {
    for e in std::fs::read_dir(from).map_err(io)? {
        let e = e.map_err(io)?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.file_type().map_err(io)?.is_dir() {
            copy_plugins(&src, &dst)?;
        } else if src.extension().is_some_and(|x| x == "wasm" || x == "yaml") {
            std::fs::create_dir_all(to).map_err(io)?;
            std::fs::copy(&src, &dst).map_err(io)?;
        }
    }
    Ok(())
}

/// 配布物: DIR/infinity-bgm(.exe) (GUI)・DIR/infinity-bgm-cli(.exe) (CLI) と DIR/plugins/
fn dist(dir: Option<PathBuf>) -> Result<(), String> {
    let root = root()?;
    let ok = cargo()
        .current_dir(&root)
        .args([
            "build",
            "--release",
            "-p",
            "infinity-bgm",
            "-p",
            "infinity-bgm-cli",
        ])
        .status()
        .map_err(io)?
        .success();
    if !ok {
        return Err("cargo build --release に失敗しました".into());
    }
    let target = target(&root);
    let dir = dir.unwrap_or_else(|| target.join("dist"));
    if dir.join("plugins").exists() {
        std::fs::remove_dir_all(dir.join("plugins")).map_err(io)?;
    }
    std::fs::create_dir_all(&dir).map_err(io)?;
    for name in ["infinity-bgm", "infinity-bgm-cli"] {
        let exe = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        std::fs::copy(target.join("release").join(&exe), dir.join(&exe)).map_err(io)?;
    }
    copy_plugins(&root.join("plugins"), &dir.join("plugins"))?;
    println!("{}", dir.display());
    Ok(())
}
