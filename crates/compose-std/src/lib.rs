//! ibgm-compose-std: 作曲の共通の処理 (形式・和声・旋律・リズム・音色・題名・統計・登録簿の型・ジャンルどうしで共有する部品)。
//! 中身は `compose` モジュール (crates/compose-std/src/compose.rs と compose/)。外から使う公開の面は [`compose::public`] の
//! 項目で、入口の crate `ibgm-compose` がそのまま出す。`compose` の中の部品はジャンルの crate (crates/genres/*) と作曲の検査が
//! 使うために `pub` にしてある (プラグインの API ではない。docs/compose_split_plan.md 5.3)

// 中のコードの `crate::score::…`・`crate::render(…)` をそのまま通す
use ibgm_core::{fx, render, score, synth};

#[doc(hidden)]
pub mod compose;

pub use compose::public::*;
