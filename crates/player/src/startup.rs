//! アプリの起動時の共通の処理 (GUI の apps/player と CLI の apps/generator が使う)

/// デバッグビルド (`cargo run` に `--release` を付け忘れた) のときの警告。release なら None
pub const DEBUG_BUILD_WARNING: Option<&str> = if cfg!(debug_assertions) {
    Some(
        "デバッグビルドです。レンダリングが数十倍遅くなります (1 曲に数分)。`--release` を付けてビルドしてください",
    )
} else {
    None
};

/// 引数から `--plugin-dir DIR`・`--no-default-plugins` を取り除き、プラグイン (組み込みの音源・エフェクトも) と
/// データのジャンルを探索先から読む。読めないものは標準エラーに知らせて続ける。残りの引数を返す。
/// 組み込みが見つからない・足りないときは Err (表示用の文)
pub fn load_plugins(mut args: Vec<String>) -> Result<Vec<String>, String> {
    let (mut extra, mut defaults) = (vec![], true);
    while let Some(i) = args
        .iter()
        .position(|a| a == "--plugin-dir" || a == "--no-default-plugins")
    {
        if args[i] == "--no-default-plugins" {
            defaults = false;
            args.remove(i);
            continue;
        }
        let Some(d) = args.get(i + 1).cloned() else {
            return Err("--plugin-dir の値がありません".into());
        };
        args.drain(i..i + 2);
        extra.push(std::path::PathBuf::from(d));
    }
    for d in extra.iter().filter(|d| !d.is_dir()) {
        eprintln!(
            "プラグイン: --plugin-dir {}: フォルダがありません",
            d.display()
        );
    }
    let dirs = ibgm_core::plugins::search_dirs(&extra, defaults);
    for e in ibgm_core::plugins::load(&dirs) {
        eprintln!("プラグイン: {e}");
    }
    if let Some(n) = ibgm_core::plugins::builtin_notice() {
        eprintln!("プラグイン: {n}");
    }
    let missing = ibgm_core::plugins::missing_builtin();
    if !missing.is_empty() {
        let list: Vec<String> = dirs.iter().map(|d| format!("  {}", d.display())).collect();
        let what = if !ibgm_core::plugins::builtin_found() {
            "が見つかりません".to_string()
        } else {
            format!("が足りません (無いもの: {})", missing.join(", "))
        };
        return Err(format!(
            "組み込みの音源・エフェクト (builtin/{{名前}}/{{名前}}.wasm) {what}。探した場所:\n{}\n\
             実行ファイルの横に plugins/ フォルダを置くか、--plugin-dir で場所を指定してください \
             (開発中はリポジトリ直下で起動するか、cargo xtask plugins で target/ に置く)",
            if list.is_empty() {
                "  (無し)".into()
            } else {
                list.join("\n")
            }
        ));
    }
    // データのジャンル (プリセット・キットの後。ジャンルの音色がデータのプリセットを使えるように)
    for e in ibgm_compose::load_genres() {
        eprintln!("プラグイン: {e}");
    }
    Ok(args)
}
