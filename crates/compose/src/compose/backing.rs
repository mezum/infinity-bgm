//! バッキング (伴奏の和音のパート: コード・パッド・スタブ・アルペジオ) の型の表と生成器 (docs/backing.md)。
//!
//! - 和音の型 [`CHORDS`]: 名前つきの 1 小節の clip (度数は `follow: chord` で読む)。
//! - アルペジオ [`ARPS`]: 度数の周期 × 音価から [`arp_text`] で 1 小節の clip を作る。既存の名前 (`arp_up` など) は
//!   今までと同じ音符の列になる。

use super::Builder;

/// 和音の型 (follow: chord)。展開の直前のリズム変化 ([`super::rhythm::accents`]) の対象は [`ACCENT_CHORDS`]
pub(super) const CHORDS: &[(&str, &str)] = &[
    ("pad", "[1 3 5]:1"),
    ("pad7", "[1 3 5 7]:1"),
    (
        "stab",
        "[1 3 5 7]:8 .:16 [1 3 5 7]:8 .:16 [1 3 5 7]:8. .:16 [1 3 5 7]:8 .:16 [1 3 5 7]:8 .:16",
    ),
    (
        "stab_off",
        ".:8 [1 3 5 7] . [1 3 5 7] . [1 3 5 7] . [1 3 5 7]",
    ),
    (
        "gate",
        "[1 3 5]:16 . [1 3 5] [1 3 5] . [1 3 5] [1 3 5] . [1 3 5] . [1 3 5] [1 3 5] . [1 3 5] . [1 3 5]",
    ),
    (
        "pluck",
        "[1 3 5 8]:8 .:16 [1 3 5 8]:8 .:16 [1 3 5 8]:8 .:8 [1 3 5 8]:8 .:16 [1 3 5 8]:8 .:16",
    ),
    (
        "brass",
        "[1 3 5]:8 . . [1 3 5] . [1 3 5]:16 [1 3 5] [1 3 5]:8 .",
    ),
    ("chord_hit", "[1 3 5]:2 .:2"),
    // --- テクノ ---
    // スタブ (follow: chord の三和音を 16 分で短く。ディレイで飛ばす): 裏の 16 分 2 発 / 8 分の裏 / 3-3 の 2 発
    (
        "tstab_dub",
        ".:16 . [1 3 5] . . . . . . . [1 3 5] . . . . .",
    ),
    ("tstab_off", ".:8 [1 3 5]:16 . .:8 . . [1 3 5]:16 . .:8 ."),
    (
        "tstab_332",
        "[1 3 5]:16 . . [1 3 5] . . . . . . . . . . . .",
    ),
    // --- ディープハウス ---
    // スタブ (follow: chord): 9 度を積んだ m9 / maj9 (`dstab_*`) と、9 度が根音の半音上になる和音の区間用の 4 和音
    // (`dstab_*7`。編曲の後に genre::deephouse::safe_ninths が差し替える)。8 分の裏 2 発 / 3-3 の 3 発 / 次の小節への
    // 16 分の食い。16 分と 8 分の頭だけで書き、スウィング (sound::groove) で 16 分の裏がハットと揃って遅れる
    ("dstab_off", ".:8 [1 3 5 7 9]:8 .:4 .:8 [1 3 5 7 9]:8 .:4"),
    ("dstab_off7", ".:8 [1 3 5 7]:8 .:4 .:8 [1 3 5 7]:8 .:4"),
    (
        "dstab_dot",
        "[1 3 5 7 9]:16 . . [1 3 5 7 9] . . [1 3 5 7 9] . .:2",
    ),
    (
        "dstab_dot7",
        "[1 3 5 7]:16 . . [1 3 5 7] . . [1 3 5 7] . .:2",
    ),
    (
        "dstab_push",
        ".:4 .:8 [1 3 5 7 9]:8 .:4 .:8 .:16 [1 3 5 7 9]",
    ),
    ("dstab_push7", ".:4 .:8 [1 3 5 7]:8 .:4 .:8 .:16 [1 3 5 7]"),
    // --- ダブステップ: まばらなコード (follow: chord): 1 拍目だけ / 1 拍目と 2 拍目の裏 ---
    ("dchord_one", "[1 3 5 8]:4. .:8 .:2"),
    ("dchord_push", "[1 3 5 8]:8 .:8 .:8 [1 3 5 8]:8 .:2"),
    // --- シンセウェーブ: 1 拍目 + 2 拍目の裏の押し / 8 分の刻み (3+3+2) ---
    ("swstab_push", "[1 3 5 8]:4. [1 3 5 8]:8 .:2"),
    ("swstab_eight", "[1 3 5 8]:8 . . [1 3 5 8] . . [1 3 5 8] ."),
];

/// 展開の直前のリズム変化を和音のトラックに掛ける型 (和音の積み方は clip の最初の和音から読む)
pub(super) const ACCENT_CHORDS: &[&str] = &["stab", "stab_off", "gate", "pluck", "brass"];

/// アルペジオ (follow: chord、docs 2.6): (名前, 度数の周期, 音価 (16 = 16 分))。1 小節を周期で埋める
pub(super) const ARPS: &[(&str, &[&str], u32)] = &[
    ("arp_up", &["1", "3", "5", "8"], 16),
    ("arp_updown", &["1", "3", "5", "8", "5", "3"], 16),
    ("arp_pedal", &["1", "5", "1", "8", "1", "5", "1", "3"], 16),
    ("arp_oct", &["1", "8", "5", "8"], 16),
    ("harp", &["1", "5", "8", "10", "8", "5"], 16),
    ("arp_techno", &["1", "8", "5", "3"], 16),
    ("arp_sw8", &["1", "3", "5", "8", "10", "8", "5", "3"], 8),
];

/// 度数の周期を音価 `rate` (16 = 16 分、8 = 8 分) で 1 小節に並べた clip の文字列
pub(super) fn arp_text(cycle: &[&str], rate: u32) -> String {
    let notes: Vec<&str> = cycle.iter().copied().cycle().take(rate as usize).collect();
    format!("{}:{rate} {}", notes[0], notes[1..].join(" "))
}

/// 型の表の clip を登録する (編曲の最初に)
pub(super) fn define(b: &mut Builder) {
    for &(name, text) in CHORDS {
        b.notes(name, text);
    }
    for &(name, cycle, rate) in ARPS {
        b.notes(name, &arp_text(cycle, rate));
    }
}

/// clip の最初の和音 (2 音以上の音符) の積み方 (`[1 3 5 7]` の形)。和音が無ければ None
pub(super) fn voicing(b: &Builder, clip: &str) -> Option<String> {
    use crate::score::Token;
    let seq = b.clips.get(clip)?.notes.as_ref()?;
    seq.0.iter().find_map(|t| match t {
        Token::Note { pitches, .. } if pitches.len() > 1 => Some(format!(
            "[{}]",
            pitches
                .iter()
                .map(|p| p.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        )),
        _ => None,
    })
}
