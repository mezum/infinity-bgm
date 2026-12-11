//! 自動更新して再起動する監視コマンド。`cargo live -- <アプリの引数>` (中身は [`infinity_bgm::live`])

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match infinity_bgm::live::main_with(&args) {
        Ok(code) => ExitCode::from(code.clamp(0, 255) as u8),
        Err(e) => {
            eprintln!("[live] エラー: {e}");
            ExitCode::FAILURE
        }
    }
}
