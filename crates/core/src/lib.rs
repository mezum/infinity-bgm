//! ibgm-core: 譜面モデル・音源・エフェクト・レンダラ (infinity-bgm のワークスペースの土台)。
//!
//! - `score`: 譜面データ (YAML)
//! - `synth` / `fx`: 音源とエフェクト (プロパティは譜面から指定)
//! - `render`: 譜面 → 48 kHz ステレオ PCM + DJ 用メタデータ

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

            /// オートメーションできる数値プロパティの名前 (並びが [`Self::set_at`] の番号)
            #[allow(dead_code)]
            pub const PARAMS: &'static [&'static str] = &[$(stringify!($f)),*];

            /// `PARAMS[i]` を v にする (範囲外なら何もしない)
            #[allow(dead_code, unused_assignments)]
            pub fn set_at(&mut self, i: usize, v: f32) {
                let mut k = 0;
                $(
                    if i == k {
                        self.$f = v;
                        return;
                    }
                    k += 1;
                )*
            }

            /// 名前で数値プロパティを読む (未知の名前なら None)
            #[allow(dead_code)]
            pub fn get(&self, name: &str) -> Option<f32> {
                match name {
                    $(stringify!($f) => Some(self.$f),)*
                    _ => None,
                }
            }
        }
    };
}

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

/// 作曲のまとまり (配線にする前の譜面。docs/node_graph.md 8.1)
mod bundle;
pub mod draft;
pub mod fx;
/// 配線のエンジンとノード (docs/node_graph.md)
mod graph;
/// 配線の譜面 → エンジンのノード
mod lower;
mod nodes;
/// plugins/ から読むデータのプリセット・キット
pub mod plugins;
pub mod render;
pub mod score;
pub mod synth;
/// テストの中の重い並列処理の同時実行数の上限 (他のクレートのテストは feature `test-util` で使う)
#[cfg(any(test, feature = "test-util"))]
#[doc(hidden)]
pub mod test_jobs;
/// プラグインの種類の出どころ: ふだんは wasmtime で `.wasm` を読む。feature `static-builtin` (Web 版) では組み込みの crate を直接つなぐ
#[cfg_attr(feature = "static-builtin", path = "wasm_static.rs")]
mod wasm;
#[cfg(all(target_arch = "wasm32", not(feature = "static-builtin")))]
compile_error!(
    "wasm32 では feature static-builtin を有効にしてビルドする (wasmtime は wasm32 で動かない。docs/web_player.md)"
);

pub use render::{RenderMeta, Rendered, Renderer, SAMPLE_RATE, render};
pub use score::Score;
