//! detroit-techno から上げた部品。使うジャンル: detroit-techno・deep-house (`bare_drops`)・minimal-techno (`RIDES`)

use crate::compose::{Part, Plan, Sec};

/// ライドの型 (パーカッションのトラックで鳴らす。スウィングが掛かる): 8 分 (表を弱く) / 8 分の裏 / 16 分の 909 風の刻み。
/// minimal-techno などは `b.notes` で登録して `rhythm.perc` に名前を書けば借りられる
pub(crate) const RIDES: &[(&str, &str)] = &[
    ("dt_ride8", "x:8@62 x x@62 x x@62 x x@62 x"),
    ("dt_ride_off", ".:8 x . x . x . x@85"),
    (
        "dt_ride16",
        "x:16@60 . x@90 . x@60 . x@90 x@50 x@60 . x@90 . x@60 . x@90 .",
    ),
];

/// 主題を前半から外すドロップ (始まり, 終わり): 最後でなく、すぐ後にドロップが続かないもの (フェイクを除く。ダブルドロップの前を
/// 外すと続けて作った主題の頭が浮く)
pub(crate) fn bare_drops(p: &Plan) -> Vec<(u32, u32)> {
    let drops: Vec<&Sec> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop && s.var != crate::compose::form::Var::Fake)
        .collect();
    drops
        .windows(2)
        .filter(|w| w[0].end() != w[1].at)
        .map(|w| (w[0].at, w[0].end()))
        .collect()
}
