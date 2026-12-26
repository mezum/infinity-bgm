//! ibgm-player: DJ 再生 (時間伸縮・DJ ミキサー・再生エンジン)。
//!
//! - `stretch`: 描画済みの PCM を音程を保ったまま伸縮して読む (DJ のテンポ合わせ)
//! - `dj`: DJ ミキサー (2 曲をビートマッチして繋ぐ。cpal に依存しない決定的な処理)
//! - `view`: 表示の文と計算 (デスクトップ版と Web 版で共通)
//! - `engine`: 再生エンジン (ワーカー / ミキサー / cpal 出力のスレッド構成と GUI 向け API)
//! - `startup`: アプリ (GUI・CLI) の起動時の共通の処理 (プラグインの読み込み・デバッグビルドの警告)
//!
//! `engine`・`startup` は feature `native-output` (既定) のときだけ。外すと cpal・rtrb に依存しない (Web 版)

// 中のコードの `crate::score::…`・`crate::render(…)`・`crate::compose::…` をそのまま通す
use ibgm_compose as compose;
#[cfg(test)]
use ibgm_core::test_jobs;
use ibgm_core::{fx, render, score, synth};

pub mod dj;
#[cfg(feature = "native-output")]
pub mod engine;
#[cfg(feature = "native-output")]
pub mod startup;
/// 時間伸縮 (音程を保ったままテンポを変える)
pub mod stretch;
/// 表示の文と計算
pub mod view;
