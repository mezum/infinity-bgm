//! ジャンル breakbeat-hardcore (登録簿の項目と手続き。中身は [`breakbeat_hardcore`]、docs/compose_split_plan.md 5.3)。
//!
//! ジャンルのファイルは crate に分ける前のモジュールの道のまま書いてある: `super::…` は登録簿の部品 (下の glob)、
//! `crate::compose::…` は共通の処理 (ibgm-compose-std)、`crate::score` などは譜面の型 (ibgm-core)
// 全項目を書いていても `..GenreDef::DEFAULT` などで終える (後から項目を足してもファイルを触らない)
#![allow(clippy::needless_update)]

use ibgm_compose_std::compose;
use ibgm_compose_std::compose::genre::*;
use ibgm_core::{fx, score, synth};

pub mod breakbeat_hardcore;
