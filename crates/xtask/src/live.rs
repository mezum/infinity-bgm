//! 自動更新して再起動する `live` コマンド (`cargo xtask live`。`cargo live -- <アプリの引数>` は .cargo/config.toml の別名)。
//!
//! 起動の直後と、そのあと一定間隔で `git fetch` し、上流に新しいコミットがあれば `git merge --ff-only` で取り込み、
//! `cargo build --release --bin infinity-bgm` を (古いアプリを動かしたまま) 済ませてから、アプリを終了して
//! 新しいバイナリで `--resume` 付きで起動し直す。設計のメモは docs/live.md。
//!
//! - アプリはビルドの出力 (`target/release/infinity-bgm`) を `target/live/` に写したものを動かす。Windows では
//!   動いている exe を上書きできないので、ビルドがアプリに邪魔されないようにするため (macOS も同じ形)
//! - アプリのカレントディレクトリはリポジトリの根。組み込みの WASM は `$cwd/plugins` (= 取り込んだばかりのリポジトリの
//!   `plugins/`) から読まれるので、写しの横に `plugins/` を置く必要は無い (`target/release/plugins` の古い写しは見ない)
//! - 監視側 (この exe、`target/debug/xtask`) は再ビルドしない (`--bin infinity-bgm` だけ)。監視側のソースが変わったときは
//!   警告だけ出し、次に手で起動し直すまで古い監視側のまま動く
//! - git / cargo は std の `process::Command` で呼ぶ (依存クレートは足さない)

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// 監視の設定
#[derive(Debug, Clone)]
pub struct Live {
    /// リポジトリ (作業ツリーの根)
    pub repo: PathBuf,
    /// 取り込む上流 (既定 `@{u}` = 今のブランチの upstream)
    pub upstream: String,
    /// 確認の間隔
    pub interval: Duration,
    /// ビルドのコマンド (既定 `cargo build --release --bin infinity-bgm`)
    pub build: Vec<String>,
    /// ビルドが作るアプリ
    pub app: PathBuf,
    /// 実際に動かす写し
    pub run_copy: PathBuf,
    /// アプリに渡す引数 (再起動では `--resume` を足す)
    pub args: Vec<String>,
    /// ビルドのあとアプリを起動し直す (false はビルドだけ。`cargo web` は Web 版を作り直すだけで、配信は別のスレッド)
    pub run_app: bool,
}

/// 上流を確かめた結果
#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    /// 新しいコミットは無い (上流と同じか、手元が先)
    UpToDate,
    /// 取り込んだ。変わったファイル (リポジトリの根からの相対)
    Merged(Vec<String>),
    /// 作業ツリーに変更がある (取り込まない)
    Dirty,
    /// 早送りで取り込めない (手元に上流に無いコミットがある)
    NotFastForward,
}

/// コマンドを実行して標準出力を返す (失敗なら標準エラーを含むエラー)
fn run(dir: &Path, cmd: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd[0])
        .args(&cmd[1..])
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{}: {e}", cmd.join(" ")))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(format!(
            "{}: {}",
            cmd.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// `git fetch` して、上流に新しいコミットがあれば早送りで取り込む
pub fn update(repo: &Path, upstream: &str) -> Result<Update, String> {
    run(repo, &["git", "fetch", "--quiet"])?;
    let head = run(repo, &["git", "rev-parse", "HEAD"])?;
    let up = run(repo, &["git", "rev-parse", upstream])?;
    if head == up || run(repo, &["git", "merge-base", "--is-ancestor", &up, "HEAD"]).is_ok() {
        return Ok(Update::UpToDate);
    }
    if run(repo, &["git", "merge-base", "--is-ancestor", "HEAD", &up]).is_err() {
        return Ok(Update::NotFastForward);
    }
    // 追跡しているファイルの変更だけ見る (scores/ などの未追跡は気にしない)
    if !run(
        repo,
        &["git", "status", "--porcelain", "--untracked-files=no"],
    )?
    .is_empty()
    {
        return Ok(Update::Dirty);
    }
    run(repo, &["git", "merge", "--ff-only", "--quiet", &up])?;
    let changed = run(repo, &["git", "diff", "--name-only", &head, &up])?;
    Ok(Update::Merged(changed.lines().map(String::from).collect()))
}

/// 監視側 (crates/xtask と `cargo live` の別名) が変わったか (変わっても監視側は作り直さない)
pub fn touches_watcher(changed: &[String]) -> bool {
    changed
        .iter()
        .any(|f| f.starts_with("crates/xtask/") || f == ".cargo/config.toml")
}

fn warn_watcher(changed: &[String]) {
    if touches_watcher(changed) {
        log(
            "監視コマンド (cargo live = crates/xtask) 自体も変わりました。反映するには cargo live を手で起動し直してください",
        );
    }
}

/// 再起動の引数: 元の引数に `--resume` を足す (既にあれば足さない)
pub fn restart_args(args: &[String]) -> Vec<String> {
    let mut v = args.to_vec();
    if !v.iter().any(|a| a == "--resume") {
        v.push("--resume".into());
    }
    v
}

impl Live {
    /// 既定の設定: リポジトリは `repo`、ビルドの出力は `CARGO_TARGET_DIR` (無ければ `repo/target`)
    pub fn new(repo: PathBuf, args: Vec<String>) -> Live {
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .map(|t| if t.is_absolute() { t } else { repo.join(t) })
            .unwrap_or_else(|| repo.join("target"));
        let exe = format!("infinity-bgm{}", std::env::consts::EXE_SUFFIX);
        Live {
            upstream: "@{u}".into(),
            interval: Duration::from_secs(600),
            build: ["cargo", "build", "--release", "--bin", "infinity-bgm"]
                .map(String::from)
                .to_vec(),
            app: target.join("release").join(&exe),
            run_copy: target.join("live").join(&exe),
            repo,
            args,
            run_app: true,
        }
    }

    /// ビルドする (出力はそのまま端末に出す)
    pub fn build(&self) -> Result<(), String> {
        let st = Command::new(&self.build[0])
            .args(&self.build[1..])
            .current_dir(&self.repo)
            .stdin(Stdio::null())
            .status()
            .map_err(|e| format!("{}: {e}", self.build.join(" ")))?;
        if st.success() {
            Ok(())
        } else {
            Err(format!("{} が失敗しました ({st})", self.build.join(" ")))
        }
    }

    /// ビルドの出力を写して起動する
    pub fn start(&self, args: &[String]) -> Result<Child, String> {
        if let Some(d) = self.run_copy.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
            // 写しの横にも plugins を見せる (「実行ファイルの横以外から読みました」の知らせを毎回出さない)。
            // 既にあれば失敗するだけ。Windows はリンクを張らないので知らせが出る (読むのは同じリポジトリの plugins/)
            #[cfg(unix)]
            let _ = std::os::unix::fs::symlink(self.repo.join("plugins"), d.join("plugins"));
        }
        std::fs::copy(&self.app, &self.run_copy)
            .map_err(|e| format!("{} → {}: {e}", self.app.display(), self.run_copy.display()))?;
        Command::new(&self.run_copy)
            .args(args)
            .current_dir(&self.repo)
            .stdin(Stdio::null())
            .spawn()
            .map_err(|e| format!("{}: {e}", self.run_copy.display()))
    }

    /// 今のコミット (分からなければ None)
    fn head(&self) -> Option<String> {
        run(&self.repo, &["git", "rev-parse", "HEAD"])
            .map_err(|e| log(&e))
            .ok()
    }

    /// 上流を確かめて、早送りで取り込めるなら取り込む (取り込めない・失敗は知らせるだけで、今のコードのまま)
    pub fn pull(&self) {
        match update(&self.repo, &self.upstream) {
            Ok(Update::UpToDate) => {}
            Ok(Update::Merged(changed)) => {
                log(&format!(
                    "更新を取り込みました ({} ファイル)",
                    changed.len()
                ));
                warn_watcher(&changed);
            }
            Ok(Update::Dirty) => {
                log("作業ツリーに変更があるので取り込みません (今のまま動かします)")
            }
            Ok(Update::NotFastForward) => log(
                "上流に早送りで取り込めません (手元に別のコミットがあります)。今のまま動かします",
            ),
            Err(e) => log(&format!(
                "更新の確認に失敗しました (今のまま動かします): {e}"
            )),
        }
    }

    /// 1 回分の確認: 取り込んで、今のコミットが最後にビルドしたもの (`built`) と違えばビルドする。できたら true (呼び出し側が
    /// アプリを入れ替える)。別の端末で `git pull` した分も、ビルドに失敗した分も、`built` と違うままなのでここで拾う
    pub fn check(&self, built: &mut Option<String>) -> bool {
        let before = self.head();
        self.pull();
        let head = self.head();
        if head.is_none() || head == *built {
            return false;
        }
        if before == head
            && let (Some(a), Some(b)) = (&*built, &head)
        {
            log("前のビルドの後に、手元のコードが変わっています");
            if let Ok(x) = run(&self.repo, &["git", "diff", "--name-only", a, b]) {
                warn_watcher(&x.lines().map(String::from).collect::<Vec<_>>());
            }
        }
        log("ビルドしています (その間もアプリは動き続けます)");
        match self.build() {
            Ok(()) => {
                *built = head;
                true
            }
            Err(e) => {
                log(&format!(
                    "ビルドに失敗しました。今のまま動かし、次の確認で再挑戦します: {e}"
                ));
                false
            }
        }
    }

    /// 監視を続ける。アプリが自分で終わったら (窓を閉じた) その終了コードで戻る
    pub fn watch(&self) -> Result<i32, String> {
        // 起動の直後にも取り込む (止めていた間の更新を、最初のビルドに入れる)
        log("最新のコードを確認しています");
        self.pull();
        // ビルドの前に読む (ビルドの間に別の端末で取り込まれた分は、次の確認で拾う)
        let mut built = self.head();
        log("ビルドしています");
        self.build()?;
        let mut child = if self.run_app {
            Some(self.start(&self.args)?)
        } else {
            None
        };
        // 端末で r + Enter: 次の確認を待たずに、いますぐ取り込む (差分があればビルドして入れ替える)
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for l in std::io::stdin().lines().map_while(Result::ok) {
                if l.trim().eq_ignore_ascii_case("r") && tx.send(()).is_err() {
                    break;
                }
            }
        });
        log("r + Enter で、いますぐ更新を確認します");
        loop {
            let t0 = Instant::now();
            while t0.elapsed() < self.interval {
                if let Some(st) = child
                    .as_mut()
                    .map(|c| c.try_wait())
                    .transpose()
                    .map_err(|e| e.to_string())?
                    .flatten()
                {
                    log(&format!("アプリが終了しました ({st})。監視も終わります"));
                    return Ok(st.code().unwrap_or(1));
                }
                if rx.try_recv().is_ok() {
                    log("更新を確認します");
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            if self.check(&mut built)
                && let Some(c) = &mut child
            {
                log("アプリを再起動します");
                // ponytail: 強制終了 (状態ファイルは 2 秒ごとに書いているので、位置は最大 2 秒戻る)
                let _ = c.kill();
                let _ = c.wait();
                *c = self.start(&restart_args(&self.args))?;
            }
        }
    }
}

pub(crate) fn log(msg: &str) {
    eprintln!("[live] {msg}");
}

/// `live [--interval 分] [--upstream REF] [-- アプリの引数...]`
pub fn main_with(args: &[String]) -> Result<i32, String> {
    let live = parse(args)?;
    log(&format!(
        "{} を {:.1} 分ごとに確認します ({}、アプリの引数 {:?})",
        live.upstream,
        live.interval.as_secs_f64() / 60.0,
        live.repo.display(),
        live.args
    ));
    live.watch()
}

/// 監視の引数を読む (`cargo web` も使う)
pub fn parse(args: &[String]) -> Result<Live, String> {
    let (ours, app) = match args.iter().position(|a| a == "--") {
        Some(i) => (&args[..i], args[i + 1..].to_vec()),
        None => (args, vec![]),
    };
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let repo = PathBuf::from(run(&cwd, &["git", "rev-parse", "--show-toplevel"])?);
    let mut live = Live::new(repo, app);
    let mut it = ours.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} の値がありません"));
        match a.as_str() {
            "--interval" => {
                let m: f64 = val()?.parse().map_err(|e| format!("--interval: {e}"))?;
                if !(m > 0.0 && m.is_finite()) {
                    return Err("--interval は正の分数".into());
                }
                live.interval = Duration::from_secs_f64(m * 60.0);
            }
            "--upstream" => live.upstream = val()?,
            _ => {
                return Err(format!(
                    "不明な引数 '{a}'\n使い方: live [--interval 分 (既定 10)] [--upstream REF (既定 @{{u}})] [-- アプリの引数...]"
                ));
            }
        }
    }
    Ok(live)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(dir: &Path, args: &[&str]) -> String {
        let mut v = vec!["git"];
        v.extend_from_slice(args);
        run(dir, &v).unwrap()
    }

    /// 上流 (ふつうのリポジトリ) と、それを clone した手元。ネットワークも本物の origin も使わない
    fn repos(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("infinity-bgm-live-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (up, local) = (root.join("up"), root.join("local"));
        std::fs::create_dir_all(&up).unwrap();
        git(&up, &["init", "--quiet", "-b", "main"]);
        git(&up, &["config", "user.email", "t@example.invalid"]);
        git(&up, &["config", "user.name", "t"]);
        std::fs::write(up.join("a.txt"), "1").unwrap();
        git(&up, &["add", "."]);
        git(&up, &["commit", "--quiet", "-m", "1"]);
        git(&root, &["clone", "--quiet", "up", "local"]);
        git(&local, &["config", "user.email", "t@example.invalid"]);
        git(&local, &["config", "user.name", "t"]);
        (root, up, local)
    }

    fn commit(dir: &Path, file: &str, text: &str) {
        std::fs::write(dir.join(file), text).unwrap();
        git(dir, &["add", "."]);
        git(dir, &["commit", "--quiet", "-m", text]);
    }

    #[test]
    fn update_merges_only_fast_forward() {
        let (root, up, local) = repos("ff");
        // 差分なし
        assert_eq!(update(&local, "@{u}").unwrap(), Update::UpToDate);
        // 差分あり → 取り込む
        commit(&up, "a.txt", "2");
        commit(&up, "src_live.txt", "3");
        assert_eq!(
            update(&local, "@{u}").unwrap(),
            Update::Merged(vec!["a.txt".into(), "src_live.txt".into()])
        );
        assert_eq!(std::fs::read_to_string(local.join("a.txt")).unwrap(), "2");
        assert_eq!(update(&local, "@{u}").unwrap(), Update::UpToDate);
        // 作業ツリーが汚れている → 取り込まない (未追跡のファイルは構わない)
        commit(&up, "a.txt", "4");
        std::fs::write(local.join("a.txt"), "local edit").unwrap();
        assert_eq!(update(&local, "@{u}").unwrap(), Update::Dirty);
        git(&local, &["checkout", "--quiet", "--", "a.txt"]);
        std::fs::write(local.join("untracked.txt"), "x").unwrap();
        assert!(matches!(update(&local, "@{u}").unwrap(), Update::Merged(_)));
        // 手元にだけコミットがある (先に進んでいる) → 何もしない
        commit(&local, "b.txt", "local");
        assert_eq!(update(&local, "@{u}").unwrap(), Update::UpToDate);
        // 分岐した → 取り込まない
        commit(&up, "a.txt", "5");
        let before = git(&local, &["rev-parse", "HEAD"]);
        assert_eq!(update(&local, "@{u}").unwrap(), Update::NotFastForward);
        assert_eq!(git(&local, &["rev-parse", "HEAD"]), before);
        // 上流が無い → エラー (落ちない)
        assert!(update(&local, "no-such-ref").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn restart_args_add_resume_once() {
        let a = vec!["--device".to_string(), "null".into()];
        assert_eq!(restart_args(&a), ["--device", "null", "--resume"]);
        assert_eq!(restart_args(&restart_args(&a)), restart_args(&a));
        assert!(touches_watcher(&[
            "README.md".into(),
            "crates/xtask/src/live.rs".into()
        ]));
        assert!(touches_watcher(&[".cargo/config.toml".into()]));
        assert!(touches_watcher(&["crates/xtask/Cargo.toml".into()]));
        assert!(!touches_watcher(&["apps/player/src/ui.rs".into()]));
        assert!(!touches_watcher(&["plugins/builtin/eq/eq.wasm".into()]));
    }

    /// 差分なし → 何もしない、差分あり → ビルドして入れ替える、ビルド失敗 → 入れ替えずに次で再挑戦、
    /// 別の端末で取り込んであった → ビルドして入れ替える、ff できない → 取り込まない。ビルドとアプリは小さなコマンドで代用する
    #[cfg(unix)]
    #[test]
    fn check_builds_and_restarts() {
        let (root, up, local) = repos("restart");
        let marker = root.join("built");
        let mut live = Live::new(local.clone(), vec!["30".into()]);
        // ビルド = 手元の build_ok があれば成功し、回数を数える
        live.build = vec![
            "sh".into(),
            "-c".into(),
            format!("test -e build_ok && echo x >> {}", marker.display()),
        ];
        live.app = "/bin/sleep".into();
        live.run_copy = root.join("run").join("sleep");
        std::fs::write(local.join("build_ok"), "").unwrap();
        let builds = || std::fs::read_to_string(&marker).map_or(0, |s| s.lines().count());
        let mut built = live.head();
        assert!(!live.check(&mut built) && builds() == 0, "差分なし");
        commit(&up, "a.txt", "2");
        assert!(
            live.check(&mut built) && builds() == 1 && built == live.head(),
            "差分あり"
        );
        // ビルドに失敗 → 入れ替えない。次の確認で (差分が無くても) 再挑戦する
        std::fs::remove_file(local.join("build_ok")).unwrap();
        commit(&up, "a.txt", "3");
        assert!(!live.check(&mut built) && built != live.head() && builds() == 1);
        std::fs::write(local.join("build_ok"), "").unwrap();
        assert!(live.check(&mut built) && builds() == 2);
        assert!(!live.check(&mut built) && builds() == 2);
        // 別の端末で先に pull してある (上流との差は無い) → それでもビルドする
        commit(&up, "a.txt", "4");
        git(&local, &["pull", "--quiet", "--ff-only"]);
        assert!(live.check(&mut built) && builds() == 3);
        assert!(!live.check(&mut built) && builds() == 3);
        // ff できない → 取り込まない (手元のコミットの分は 1 回だけビルドする)
        commit(&local, "b.txt", "local");
        commit(&up, "a.txt", "5");
        let head = live.head();
        assert!(live.check(&mut built) && builds() == 4 && live.head() == head);
        assert!(!live.check(&mut built) && builds() == 4);
        // 写して起動 → 終了 → 引数を足して起動し直す
        let mut c = live.start(&live.args).unwrap();
        assert!(c.try_wait().unwrap().is_none());
        c.kill().unwrap();
        c.wait().unwrap();
        let mut c = live.start(&restart_args(&live.args)).unwrap();
        // sleep は --resume を知らないので、すぐ失敗して終わる (引数が渡っている)
        assert!(!c.wait().unwrap().success());
        // アプリはリポジトリの根で動く (組み込みは取り込んだばかりの $cwd/plugins から読まれる)
        // (macOS ではシステムのバイナリの写しは起動できないので、スクリプトで代用する)
        live.app = root.join("pwd.sh");
        live.run_copy = root.join("run").join("pwd.sh");
        std::fs::write(&live.app, "#!/bin/sh\npwd > cwd.txt\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&live.app, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut c = live.start(&[]).unwrap();
        assert!(c.wait().unwrap().success());
        let cwd = std::fs::read_to_string(local.join("cwd.txt")).unwrap();
        assert_eq!(
            Path::new(cwd.trim()).canonicalize().unwrap(),
            local.canonicalize().unwrap()
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
