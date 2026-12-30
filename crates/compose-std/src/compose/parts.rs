//! ジャンルどうしで共有する部品 (docs/compose_split_plan.md 6 章の Q3: ジャンルの crate どうしの直接の依存は禁止し、借りる部品は
//! 共有の側に上げる)。モジュールは貸していたジャンルの名前で、中身は元のジャンルのファイルから値も乱数の引き方も変えずに移したもの。
//! ここを変えると借りているジャンル全部の曲が変わる (各モジュールの先頭に使うジャンルを書く)

pub mod deephouse;
pub mod detroit_techno;
pub mod fm;
pub mod future_bass;
pub mod growl;
pub mod happy_hardcore;
pub mod hard_techno;
pub mod house_ride;
pub mod orch_chop;
pub mod peaktime;
pub mod piano;
pub mod rawstyle;
pub mod sync_pluck;
pub mod talking;
pub mod timpani;
pub mod vocal_chop;
