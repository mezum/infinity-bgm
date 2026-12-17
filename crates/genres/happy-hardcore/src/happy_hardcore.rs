//! ジャンル happy-hardcore (Happy Hardcore) の値 (登録簿の項目。docs/genres/happy-hardcore.md)
//!
//! 166〜176 BPM の歪んだ 4 つ打ち (キット hardcore) + 裏のオープンハット。長調 8 割の歌もの (song) で、ヴァースと
//! ブレイクはピアノ (跳ねるスタブ + つなぎの短いパッセージの 2 小節のリフ、ブレイクは主題)、サビは明るいリード
//! (saw / 矩形 / フーバー) の下で、トップノートを上げたピアノのリフとスーパーソーの 8 分裏のスタブを重ねる。ベースは
//! 8 分裏の明るい矩形 / saw。90 年代後半 (4 つ打ち中心) の型: ブレイクビーツは曲の 3 割だけ、ヴァース (助走) と
//! サビの前のフィルに置き、サビは 4 つ打ちだけで突き抜ける。イントロ・ブレイク・フィルにレイヴのスタブのアクセント
//! (docs/genres/happy-hardcore.md 12 章、ユーザーの仕様)。90 年代前半 (ブレイクビーツ中心) は breakbeat-hardcore、
//! 2000 年代 (スーパーソー) は uk-hardcore。
//! jcore (FM の音色・キックをブレイクビーツの型に替える) とは、音色 (ピアノ + ノコギリ波、fm4 を使わない)・ドラム (キックは
//! 4 つ打ちのまま)・調で分ける。
//!
//! ハードコア系の共通の部品 (UK hardcore・hard techno・gabber・breakbeat-hardcore が借りる): フーバー `Preset::HardHoover`、
//! スーパーソーのスタブ `Preset::HardSawStab`、ピアノのリフ [`PIANO_RIFFS`]、キット `DrumKit::Hardcore` (gabber の変種)

use super::{Genre, GenreDef, GenreId, Hooks};
use crate::compose::parts::happy_hardcore::{BASE, breakbeat, rave_accents};
use crate::compose::transition::{SPACE_BUSY, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng};
use crate::score::Scale;

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("happy-hardcore"),
    label: "Happy Hardcore",
    blurb: "90 年代後半の、明るく速いハードコア (166〜176 BPM)\n・長調の、歌うようなリード\n・跳ねるピアノのリフと裏拍のベース\n・サビは 4 つ打ちで突き抜ける (ブレイクビーツは一部の曲のヴァースだけ)",
    aliases: &["happyhardcore"],
    genre: Some(Genre::HappyHardcore),
    seed_salt: 17,
    // 英国の曲は 170 前後 (docs/new_genres.md N3.3)。jcore (164〜174) と重ねて繋がる
    bpm: (166.0, 176.0),
    // 長調 8 割 (UK hardcore・jcore との違い)。明るさの設定でも長調系を残す
    scales: &[
        (Scale::Major, 0.8),
        (Scale::Mixolydian, 0.1),
        (Scale::Minor, 0.1),
    ],
    master_volume: 1.15,
    hooks: Hooks {
        rework: Some(rework),
        ..BASE.hooks
    },
    space: Some(&SPACE),
    ..BASE
};

/// ブレイクビーツの割合と型 (専用の系列 `hh-brk`)。曲の 3 割に、ヴァースの 4 つ打ちの小節に重ね、サビの前の
/// 区切りの小節はチョップのフィルにする。サビには置かない (ユーザーの仕様 1: 1996 年以降の 4 つ打ち中心の Happy Hardcore は
/// 2〜4 割、定番はヴァースや繋ぎで力を溜め、サビを 4 つ打ちで一気に抜ける形。docs/genres/happy-hardcore.md 12 章)
const BRK_SONGS: f64 = 0.3;
const BRK_PATTERNS: &[&str] = &["hh_brk_amen", "hh_brk_two", "hh_brk_roll"];

/// 編曲の手直し (`Hooks::rework`): ブレイクビーツ ([`breakbeat`]) とレイヴのスタブのアクセント ([`rave_accents`])
fn rework(b: &mut Builder, p: &Plan) {
    if Rng::new(p.seed, "hh-brk").chance(BRK_SONGS) {
        let pat = *Rng::new(p.seed, "hh-brk-pat").pick(BRK_PATTERNS);
        breakbeat(b, p, pat, &[Part::Verse], "fill_brk_chop");
    }
    rave_accents(b, p);
}

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章)。型の表は多めの土台 (`SPACE_BUSY`)
const SPACE: SpaceDef = SpaceDef {
    at: &[
        (Part::Intro, 0.3),
        (Part::Verse, 0.3),
        (Part::Outro, 0.3),
        (Part::Build, 0.3),
        (Part::Break, 0.3),
    ],
    ..SPACE_BUSY
};
