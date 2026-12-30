//! 作曲 (`compose`) のテスト。置き場所の指針は docs/development.md の「テスト」と docs/metrics.md を参照。
//!
//! - 回帰テスト (`cargo test` で毎回走る) は領域ごとのファイルに置く。しきい値を変えるときはそのファイルだけ触る
//! - `#[ignore]` の計測レポート (`--ignored ... --nocapture` で表を出すもの) は `reports/` の同じ名前のファイルに置く
//! - 複数の領域で使う補助 (シード、帯域の計測、1 トラックの描画、暗さ・奇抜さの指標) は `common.rs`。
//!   1 つの領域でしか使わない補助はその領域のファイルに置き、レポートからは `super::super::<領域>::*` で使う
//! - 曲全体を描画する重いテストは `render/` (`--skip tests::render` で作曲だけ)。`IBGM_GENRES` で描画と作曲だけの共通の検査のジャンルを絞る
//! - 計測のレポートは feature `reports` のときだけ入れる (`cargo test --release -p ibgm-compose --features reports -- --ignored <名前> --nocapture`)。
//!   レポートだけが使う補助は、feature なしでは使われないので dead_code を咎めない
//! - 譜面のダイジェスト (`digest.rs`、`digest/<ジャンル>.txt`) で、変更がどのジャンルのどのパートを変えたかを見る

#![cfg_attr(not(feature = "reports"), allow(dead_code))]

mod backing;
mod bar_head;
mod common;
mod data_genre;
mod digest;
mod expression;
mod genre;
mod harmony;
mod lead_layers;
mod melody;
mod mood;
mod osc;
mod registry;
mod render;
#[cfg(feature = "reports")]
mod reports;
mod reroll;
mod song;
mod sound;
mod space_fx;
mod stems;
mod stereo;
mod structure;
mod title;
