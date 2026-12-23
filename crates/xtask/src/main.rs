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
//! `cargo xtask web`: Web 版 (apps/web-player) を wasm32 でビルドし、サイトへ写すファイルだけを target/web-player/ に置く
//!   (docs/web_player.md の 16 章)。profile は web (Cargo.toml)、wasm-opt -Oz があれば使う (無ければそのまま。19 章)
//! `cargo xtask serve [--port N] [--interval 分] [--upstream REF]`: Web 版を手元で配信し、更新を取り込んで作り直す (`cargo web` の中身。serve.rs)
//! `cargo xtask wavdiff A.wav B.wav`: 2 つの WAV の差の大きさと位置 (wavdiff.rs。描画の変更の前後を比べる)

use std::path::{Path, PathBuf};
use std::process::Command;

mod live;
mod serve;
mod wavdiff;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("wasm") => wasm().and_then(|_| plugins()),
        Some("plugins") => plugins(),
        Some("dist") => dist(args.get(1).map(PathBuf::from)),
        Some("web") => web(),
        Some("serve") => serve::main_with(&args[1..]),
        Some("wavdiff") => wavdiff::main(&args[1..]),
        Some("live") => match live::main_with(&args[1..]) {
            Ok(code) => std::process::exit(code),
            Err(e) => Err(e),
        },
        _ => {
            eprintln!(
                "使い方: cargo xtask wasm | plugins | dist [DIR] | web | serve [...] | live [...] | wavdiff A.wav B.wav"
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

/// パスを埋め込まない RUSTFLAGS (どの機械でビルドしても同じバイト列にする)
fn remap_flags(root: &Path) -> String {
    let home = |var: &str, dir: &str| {
        std::env::var_os(var).map(PathBuf::from).or_else(|| {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(|h| PathBuf::from(h).join(dir))
        })
    };
    let mut flags = format!("--remap-path-prefix={}=.", root.display());
    for (var, dir, to) in [
        ("CARGO_HOME", ".cargo", "cargo"),
        ("RUSTUP_HOME", ".rustup", "rustup"),
    ] {
        if let Some(p) = home(var, dir) {
            flags += &format!(" --remap-path-prefix={}={to}", p.display());
        }
    }
    flags
}

fn wasm() -> Result<(), String> {
    let root = root()?;
    let flags = remap_flags(&root);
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

/// `crates/genres/{名前}/` の crate `genre-{名前}` を "z" で組む `--config` (Web 版の profile)
fn genre_size_flags(root: &Path) -> Result<Vec<String>, String> {
    let mut v = vec![];
    for e in std::fs::read_dir(root.join("crates/genres")).map_err(io)? {
        let name = e.map_err(io)?.file_name();
        v.push("--config".into());
        v.push(format!(
            "profile.web.package.\"genre-{}\".opt-level=\"z\"",
            name.to_string_lossy()
        ));
    }
    Ok(v)
}

/// Web 版の .wasm がこのバイト数を超えたら警告する (気づかずに増えるのを捕まえる。docs/web_player.md の 19 章)
const WASM_SIZE_LIMIT: u64 = 2_000_000;

/// Web 版: target/web-player/ に index.html・style.css・player.js・worker.js・worklet.js・wave.js・infinity-bgm.wasm・LICENSES.txt。
/// RUSTFLAGS (simd128) がプラグインの wasm32 のビルドと違うので、作り直しを繰り返さないよう target/web-build で組む。
/// ファイル名は固定で、読み込みに `?v=<中身のハッシュ>` を付ける (`__VERSION__` を置き換える。サイトのキャッシュの設定に頼らない)
fn web() -> Result<(), String> {
    let root = root()?;
    let target = target(&root);
    let build = target.join("web-build");
    let ok = cargo()
        .current_dir(&root)
        // 標準ライブラリも大きさ優先で組み直し、パニックは理由を残さず止める (nightly。rust-toolchain.toml。19 章)
        .env(
            "RUSTFLAGS",
            format!(
                "{} -C target-feature=+simd128 -Zunstable-options -Cpanic=immediate-abort",
                remap_flags(&root)
            ),
        )
        .args([
            "build",
            "--profile",
            "web",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .args([
            "-Zbuild-std=std,panic_abort",
            "-Zbuild-std-features=optimize_for_size",
        ])
        .args(["-p", "infinity-bgm-web", "--target-dir"])
        .arg(&build)
        // ジャンルの crate も作曲と同じく "z" (ルートの Cargo.toml の profile.web。数が多いのでフォルダから足す)
        .args(genre_size_flags(&root)?)
        .status()
        .map_err(io)?
        .success();
    if !ok {
        return Err("wasm32 のビルドに失敗しました".into());
    }
    // 別の場所に作ってから入れ替える (`cargo web` が配信している最中に欠けたファイルを返さないように)
    let dest = target.join("web-player");
    let out = target.join("web-player.new");
    if out.exists() {
        std::fs::remove_dir_all(&out).map_err(io)?;
    }
    std::fs::create_dir_all(&out).map_err(io)?;
    let built = build.join("wasm32-unknown-unknown/web/infinity_bgm_web.wasm");
    let wasm = out.join("infinity-bgm.wasm");
    // wasm-opt (binaryen) は入っていれば使う (-Oz。-O3 と速さは同じで少し小さい)。無い・失敗したらそのまま写す
    let opt = Command::new("wasm-opt")
        .args([
            "-Oz",
            "--enable-simd",
            "--enable-bulk-memory",
            "--enable-nontrapping-float-to-int",
            "--enable-sign-ext",
            "--enable-mutable-globals",
            "--enable-reference-types",
            "--enable-multivalue",
        ])
        .arg(&built)
        .arg("-o")
        .arg(&wasm)
        .status()
        .is_ok_and(|s| s.success());
    if !opt {
        println!("wasm-opt を使わずに写します");
        std::fs::copy(&built, &wasm).map_err(io)?;
    }
    // wasm-opt を使えなかったときは大きくて当たり前なので見ない
    let size = std::fs::metadata(&wasm).map_err(io)?.len();
    if opt && size > WASM_SIZE_LIMIT {
        eprintln!(
            "警告: infinity-bgm.wasm が {size} バイトで、上限 {WASM_SIZE_LIMIT} バイトを超えています (docs/web_player.md の 19 章を見てください)"
        );
    }
    let web = root.join("apps/web-player/web");
    let src = [
        wasm.to_string_lossy().into_owned(),
        "apps/web-player/web".into(),
    ];
    let v = xtask::src_hash(&root, &src).map_err(io)?[..12].to_string();
    for e in std::fs::read_dir(&web).map_err(io)? {
        let p = e.map_err(io)?.path();
        let text = std::fs::read_to_string(&p).map_err(io)?;
        std::fs::write(
            out.join(p.file_name().unwrap()),
            text.replace("__VERSION__", &v),
        )
        .map_err(io)?;
    }
    // .wasm に入る crate の名前・版・ライセンスの一覧と、本体の許諾文
    let tree = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(&root)
        .args([
            "tree",
            "--target",
            "wasm32-unknown-unknown",
            "-p",
            "infinity-bgm-web",
        ])
        .args(["-e", "normal", "--prefix", "none", "--format", "{p} ({l})"])
        .output()
        .map_err(io)?;
    let mut crates: Vec<String> = String::from_utf8_lossy(&tree.stdout)
        .lines()
        .filter_map(|l| {
            // この workspace の crate (「名前 v版 (パス) (ライセンス)」) は本体の許諾文に入るので並べない
            let l = l.trim_end_matches(" (*)");
            if l.contains(&*root.to_string_lossy()) {
                return None;
            }
            let mut w = l.split_whitespace();
            let (name, ver) = (w.next()?, w.next()?);
            let lic = l
                .rsplit_once(" (")
                .map_or("", |x| x.1.trim_end_matches(')'));
            Some(format!("{name} {ver} ({lic})"))
        })
        .collect();
    crates.sort();
    crates.dedup();
    let mut lic = String::from(
        "infinity-bgm (Web 版) は MIT OR Apache-2.0 (下の 2 つの許諾文)。\n\n\
         infinity-bgm.wasm に入っているほかの crate (名前 版 (ライセンス)):\n",
    );
    for c in crates {
        lic += &format!("  {c}\n");
    }
    for f in ["LICENSE-MIT", "LICENSE-APACHE"] {
        lic += &format!("\n==== {f} ====\n\n");
        lic += &std::fs::read_to_string(root.join(f)).map_err(io)?;
    }
    std::fs::write(out.join("LICENSES.txt"), lic).map_err(io)?;
    // 入れ替え: 古いものを脇へ → 新しいものを置く → 古いものを消す (無いのは 2 つの rename の間だけ)
    let old = target.join("web-player.old");
    let _ = std::fs::remove_dir_all(&old);
    if dest.exists() {
        std::fs::rename(&dest, &old).map_err(io)?;
    }
    std::fs::rename(&out, &dest).map_err(io)?;
    let _ = std::fs::remove_dir_all(&old);
    println!("{}", dest.display());
    Ok(())
}
