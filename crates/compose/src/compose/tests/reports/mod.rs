//! `#[ignore]` の計測レポート (表を出すもの)。どれも `cargo test --release -- --ignored <名前> --nocapture` で実行する
//! (名前の一覧の出し方は docs/metrics.md 7 章)。回帰テストはここに置かない

mod backing;
mod bar_head;
mod baseline;
mod break_levels;
mod breath;
mod character;
mod examples;
mod expression;
mod harmony;
mod lead_layers;
mod melody;
mod melody_hook;
mod melody_start;
mod mood;
mod motion;
mod piano;
mod preset_census;
mod presets;
mod reroll;
mod sameness;
mod saturate;
mod sound;
mod space_fx;
mod structure;
mod title;
