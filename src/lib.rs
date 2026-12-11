//! infinity-bgm: アルゴリズム作曲 BGM の作曲・描画・DJ 再生と GUI。
//!
//! - `score` / `synth` / `fx` / `render`: 譜面・音源・エフェクト・レンダラ (クレート `ibgm-core` の再エクスポート)
//! - `compose`: アルゴリズム作曲 (クレート `ibgm-compose` の再エクスポート)
//! - `stretch`: 描画済みの PCM を音程を保ったまま伸縮して読む (DJ のテンポ合わせ)
//! - `dj`: DJ ミキサー (2 曲をビートマッチして繋ぐ。cpal に依存しない決定的な処理)
//! - `engine`: 再生エンジン (ワーカー / ミキサー / cpal 出力のスレッド構成と GUI 向け API)

pub mod dj;
pub mod engine;
/// 自動更新して再起動する `live` コマンド (git fetch → ビルド → 再起動)
pub mod live;
/// 前回の続きから再開するための状態ファイル
pub mod resume;
/// 時間伸縮 (音程を保ったままテンポを変える)
pub mod stretch;
#[cfg(test)]
use ibgm_core::test_jobs;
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
pub use ibgm_core::{RenderMeta, Rendered, Renderer, SAMPLE_RATE, Score, fx, render, score, synth};
