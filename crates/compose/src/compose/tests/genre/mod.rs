//! ジャンル専用のテスト (1 ジャンル 1 ファイル) と、共通のテストが読むジャンルごとの基準 (`Limits`)。
//! 新しいジャンルは `<名前>.rs` を足し、下の `mod` と `LIMITS` に 1 行ずつ (基準が既定のままなら `LIMITS` の行は要らない)。
//! 曲全体を描画するジャンル専用のテストは `tests/render/genre/<名前>.rs`
// 基準は全項目を書いていても `..Limits::DEFAULT` で終える (項目を足しても各ファイルを触らない)
#![allow(clippy::needless_update)]

use crate::compose::*;

mod acid_house;
mod acid_techno;
mod bigroom;
mod breakbeat_hardcore;
mod chiptune;
mod deephouse;
mod detroit_techno;
pub(super) mod electro_house;
mod euphoric;
mod eurobeat;
mod french_house;
mod future_bass;
mod future_house;
mod gabber;
mod happy_hardcore;
mod hard_techno;
mod jcore;
mod melodicdubstep;
mod minimal_techno;
mod nudisco;
mod peaktime;
mod pianohouse;
mod proghouse;
mod psytrance;
mod rawstyle;
mod synthwave;
mod tech_house;
mod trap;
mod uk_hardcore;
mod uplifting;

/// 共通のテストが読むジャンルごとの基準
pub(super) struct Limits {
    /// 短調系の割合の上限 (`mood_limits`、200 シード。docs/harmony.md 8.2)
    pub(super) minor_max: f64,
    /// キックのキレ (`kick_punch`): (<60 Hz の上限 dB, 30 ms の 100 Hz〜2 kHz の下限 dB, 余韻の上限 ms)。None は見ない
    pub(super) kick: Option<(f64, f64, f64)>,
}

impl Limits {
    /// 既定: 長調系を半分以上 (docs/harmony.md 8.2)、キックは見ない
    pub(super) const DEFAULT: Limits = Limits {
        minor_max: 0.5,
        kick: None,
    };
}

const LIMITS: &[(Genre, Limits)] = &[
    (Genre::Bigroom, bigroom::LIMITS),
    (Genre::Chiptune, chiptune::LIMITS),
    (Genre::DeepHouse, deephouse::LIMITS),
    (Genre::Euphoric, euphoric::LIMITS),
    (Genre::Eurobeat, eurobeat::LIMITS),
    (Genre::JCore, jcore::LIMITS),
    (Genre::MelodicDubstep, melodicdubstep::LIMITS),
    (Genre::NuDisco, nudisco::LIMITS),
    (Genre::PeakTime, peaktime::LIMITS),
    (Genre::PianoHouse, pianohouse::LIMITS),
    (Genre::ProgHouse, proghouse::LIMITS),
    (Genre::Psytrance, psytrance::LIMITS),
    (Genre::Synthwave, synthwave::LIMITS),
    (Genre::Uplifting, uplifting::LIMITS),
    (Genre::ElectroHouse, electro_house::LIMITS),
    (Genre::TechHouse, tech_house::LIMITS),
    (Genre::HappyHardcore, happy_hardcore::LIMITS),
    (Genre::AcidTechno, acid_techno::LIMITS),
    (Genre::FutureHouse, future_house::LIMITS),
    (Genre::FrenchHouse, french_house::LIMITS),
    (Genre::Rawstyle, rawstyle::LIMITS),
    (Genre::FutureBass, future_bass::LIMITS),
    (Genre::HardTechno, hard_techno::LIMITS),
    (Genre::AcidHouse, acid_house::LIMITS),
    (Genre::Gabber, gabber::LIMITS),
    (Genre::DetroitTechno, detroit_techno::LIMITS),
    (Genre::Trap, trap::LIMITS),
    (Genre::UkHardcore, uk_hardcore::LIMITS),
    (Genre::MinimalTechno, minimal_techno::LIMITS),
    (Genre::BreakbeatHardcore, breakbeat_hardcore::LIMITS),
];

/// ジャンルの基準 (表に無いジャンルは `Limits::DEFAULT`)
pub(super) fn limits(g: Genre) -> &'static Limits {
    LIMITS
        .iter()
        .find(|x| x.0 == g)
        .map_or(&Limits::DEFAULT, |x| &x.1)
}
