//! ibgm-compose: アルゴリズム作曲 (形式・和声・旋律・リズム・音色・題名・統計)。
//! 中身は `compose` モジュール (crates/compose/src/compose.rs と compose/) で、ここはその再エクスポートだけ

// 中のコードの `crate::score::…`・`crate::render(…)`・`crate::Rendered` をそのまま通す
#[cfg(test)]
use ibgm_core::{Rendered, test_jobs};
use ibgm_core::{fx, render, score, synth};

mod compose;

pub use compose::*;
