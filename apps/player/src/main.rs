//! infinity-bgm: GUI の無限再生のアプリ。CLI のコマンド (play・render など) は apps/generator の infinity-bgm-cli。
//!
//! - `ui` / `resume` / `genre_prefs`: GUI・再開用の状態ファイル・ジャンルの選び方の保存 (自動更新の `cargo live` は crates/xtask)

// Windows のリリースビルドは GUI のアプリとして作る (ダブルクリックで黒いコンソールの窓を出さない)。
// デバッグビルドはコンソールのアプリのまま
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

/// ジャンルの選び方の保存 (前回の選択と名前つきのプリセット)
mod genre_prefs;
/// 前回の続きから再開するための状態ファイル
mod resume;
/// GUI (AntiWebUI)
mod ui;

// 中のコードの `crate::score::…`・`crate::compose::…` などをそのまま通すための別名
use ibgm_compose as compose;
use ibgm_core::{Score, plugins, render, score};
use ibgm_player::startup::DEBUG_BUILD_WARNING;
use ibgm_player::{dj, engine};
use std::process::ExitCode;

/// CLI のアプリ (infinity-bgm-cli) のコマンド。GUI に渡されたら案内する
const CLI_COMMANDS: [&str; 5] = ["play", "render", "mix", "bench", "generate"];

fn main() -> ExitCode {
    if let Some(w) = DEBUG_BUILD_WARNING {
        eprintln!("\n*** 警告: {w} ***\n");
    }
    let result =
        ibgm_player::startup::load_plugins(std::env::args().skip(1).collect()).and_then(|args| {
            match args.first().map(String::as_str) {
                // 以前の書き方 (`infinity-bgm gui …`) も通す
                Some("gui") => ui::run(&args[1..]),
                Some(c) if CLI_COMMANDS.contains(&c) => Err(format!(
                    "{c} は CLI のコマンドです。infinity-bgm-cli {c} … で実行してください"
                )),
                _ => ui::run(&args),
            }
        });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // Windows のリリースビルドはコンソールを持たないので、ターミナルから起動されたときは親のコンソールに
            // つないでエラーを見えるようにする (親にコンソールが無ければ失敗するだけ)
            #[cfg(all(target_os = "windows", not(debug_assertions)))]
            {
                unsafe extern "system" {
                    fn AttachConsole(process_id: u32) -> i32;
                }
                // SAFETY: 引数は「親プロセス」を表す定数 (ATTACH_PARENT_PROCESS) だけで、ポインタは渡さない
                unsafe { AttachConsole(u32::MAX) };
            }
            eprintln!("エラー: {e}");
            ExitCode::FAILURE
        }
    }
}
