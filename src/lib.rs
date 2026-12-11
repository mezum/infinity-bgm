//! infinity-bgm: アルゴリズム作曲 BGM 用の譜面モデル・音源・レンダラ。
//!
//! - `score`: 譜面データ (YAML)
//! - `synth` / `fx`: 音源とエフェクト (プロパティは譜面から指定)
//! - `render`: 譜面 → 48 kHz ステレオ PCM + DJ 用メタデータ
//! - `stretch`: 描画済みの PCM を音程を保ったまま伸縮して読む (DJ のテンポ合わせ)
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
/// 既定値と同じフィールドを書き出さない Serialize を生やす (生成した譜面を読みやすくするため)。
/// `[...]` の前のフィールドは常に書き出す
macro_rules! serialize_non_default {
    ($t:ty { $($a:ident),* ; $($f:ident),* $(,)? }) => {
        impl serde::Serialize for $t {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                use serde::ser::SerializeStruct;
                let d = <$t>::default();
                let mut m = s.serialize_struct(stringify!($t), [$(stringify!($a),)* $(stringify!($f)),*].len())?;
                $(m.serialize_field(stringify!($a), &self.$a)?;)*
                $(
                    if self.$f != d.$f {
                        m.serialize_field(stringify!($f), &self.$f)?;
                    } else {
                        m.skip_field(stringify!($f))?;
                    }
                )*
                m.end()
            }
        }
    };
}

pub mod compose;
pub mod fx;
/// 自動更新して再起動する `live` コマンド (git fetch → ビルド → 再起動)
pub mod live;
pub mod render;
/// 前回の続きから再開するための状態ファイル
pub mod resume;
pub mod score;
/// 時間伸縮 (音程を保ったままテンポを変える)
pub mod stretch;
pub mod synth;
#[cfg(test)]
mod test_jobs;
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

pub use render::{RenderMeta, Rendered, Renderer, SAMPLE_RATE, render};
pub use score::Score;
