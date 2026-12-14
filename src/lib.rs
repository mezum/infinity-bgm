//! infinity-bgm: アルゴリズム作曲 BGM の作曲・描画・DJ 再生と GUI。
//!
//! - `score` / `synth` / `fx` / `render`: 譜面・音源・エフェクト・レンダラ (クレート `ibgm-core` の再エクスポート)
//! - `compose`: アルゴリズム作曲 (クレート `ibgm-compose` の再エクスポート)
//! - `stretch` / `dj` / `engine`: 時間伸縮・DJ ミキサー・再生エンジン (クレート `ibgm-player` の再エクスポート)
//! - `ui` / `resume` / `genre_prefs`: GUI・再開用の状態ファイル・ジャンルの選び方の保存 (このクレート。自動更新の `cargo live` は crates/xtask)

/// ジャンルの選び方の保存 (前回の選択と名前つきのプリセット)
pub mod genre_prefs;
/// 前回の続きから再開するための状態ファイル
pub mod resume;
/// GUI (AntiWebUI)
pub mod ui;

/// デバッグビルド (`cargo run` に `--release` を付け忘れた) のときの警告。release なら None
pub const DEBUG_BUILD_WARNING: Option<&str> = if cfg!(debug_assertions) {
    Some(
        "デバッグビルドです。レンダリングが数十倍遅くなります (1 曲に数分)。`cargo run --release` で実行してください",
    )
} else {
    None
};

// 中のコードの `crate::score::…`・`crate::render(…)`・`crate::compose::…` をそのまま通すための再エクスポート
pub use ibgm_compose as compose;
pub use ibgm_core::{
    RenderMeta, Rendered, Renderer, SAMPLE_RATE, Score, fx, plugins, render, score, synth,
};
pub use ibgm_player::{dj, engine, stretch};
