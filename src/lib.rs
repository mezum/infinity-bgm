//! infinity-bgm: アルゴリズム作曲 BGM 用の譜面モデル・音源・レンダラ。
//!
//! - `score`: 譜面データ (YAML)
//! - `synth` / `fx`: 音源とエフェクト (プロパティは譜面から指定)
//! - `render`: 譜面 → 48 kHz ステレオ PCM + DJ 用メタデータ
//! - `dj`: DJ ミキサー (2 曲をビートマッチして繋ぐ。cpal に依存しない決定的な処理)
//! - `engine`: 再生エンジン (ワーカー / ミキサー / cpal 出力のスレッド構成と GUI 向け API)

/// f32 フィールドを名前でオートメーションできるようにする `set(name, value) -> bool` を生やす
macro_rules! params {
    ($t:ty { $($f:ident),* $(,)? }) => {
        impl $t {
            /// 名前で数値プロパティを書き換える (未知の名前なら false)
            pub fn set(&mut self, name: &str, v: f32) -> bool {
                match name {
                    $(stringify!($f) => self.$f = v,)*
                    _ => return false,
                }
                true
            }
        }
    };
}

pub mod dj;
pub mod engine;
pub mod fx;
pub mod render;
pub mod score;
pub mod synth;
/// GUI (AntiWebUI)
pub mod ui;

pub use render::{RenderMeta, Rendered, Renderer, SAMPLE_RATE, render};
pub use score::Score;
