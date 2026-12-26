//! infinity-bgm: GUI の無限再生のアプリ。CLI のコマンド (play・render など) は apps/generator の infinity-bgm-cli。
//!
//! - `ui` / `resume` / `genre_prefs` / `theme`: GUI・再開用の状態ファイル・ジャンルの選び方の保存・テーマ (自動更新の `cargo live` は crates/xtask)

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
/// 画面のテーマ (色の表と選択の保存)
mod theme;
/// GUI (AntiWebUI)
mod ui;

// 中のコードの `crate::score::…`・`crate::compose::…` などをそのまま通すための別名
use ibgm_compose as compose;
use ibgm_core::{Score, plugins, render, score};
use ibgm_player::startup::DEBUG_BUILD_WARNING;
use ibgm_player::{dj, engine, view};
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
            // ダブルクリックで起動したときはコンソールが無いので、メッセージの窓でも知らせる
            #[cfg(all(target_os = "windows", not(debug_assertions)))]
            {
                #[link(name = "user32")]
                unsafe extern "system" {
                    fn MessageBoxW(
                        hwnd: *mut core::ffi::c_void,
                        text: *const u16,
                        caption: *const u16,
                        kind: u32,
                    ) -> i32;
                }
                let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
                let (text, caption) = (wide(&e), wide("infinity-bgm"));
                // SAFETY: どちらも 0 で終わる UTF-16 の列で、呼び出しの間は生きている。0x10 = MB_ICONERROR
                unsafe {
                    MessageBoxW(core::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), 0x10)
                };
            }
            ExitCode::FAILURE
        }
    }
}
