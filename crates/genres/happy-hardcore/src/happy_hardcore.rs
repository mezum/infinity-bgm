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
use crate::compose::form::{FormSec, FormTemplate, Role::*, Trick};
use crate::compose::parts::happy_hardcore::{self as hh, BASE, breakbeat, rave_accents};
use crate::compose::parts::piano;
use crate::compose::sound::SoundDef;
use crate::compose::transition::{SPACE_BUSY, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng};
use crate::score::{Instrument, Scale};
use crate::synth::{DrumKit, Preset};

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
    theme: crate::compose::melody::ThemeDef {
        // 小節の動きの型: 順に動く形・跳んで戻る形・和音をなぞる形 (割り当ては類推。docs/melody.md 6.27)
        moves: &[
            (crate::compose::melody::Move::Up, 1.0),
            (crate::compose::melody::Move::Down, 1.0),
            (crate::compose::melody::Move::Hill, 1.0),
            (crate::compose::melody::Move::Dip, 1.0),
            (crate::compose::melody::Move::Leap, 1.5),
            (crate::compose::melody::Move::Dive, 1.0),
            (crate::compose::melody::Move::PedalDown, 0.8),
            (crate::compose::melody::Move::PedalUp, 0.8),
            (crate::compose::melody::Move::ArpUp, 1.0),
            (crate::compose::melody::Move::ArpDown, 1.0),
            (crate::compose::melody::Move::FallThirds, 0.8),
            (crate::compose::melody::Move::ClimbThirds, 0.8),
        ],
        // 2 小節の区切りの息継ぎの置き方 (docs/melody.md 6.29)
        breath: crate::compose::melody::Breath::MIX,
        // 12 小節目の終わりは変えない (4 小節の頭の弱起が多くなりすぎないように)
        keep_ends: &[11],
        // 区切りの前と最後のサビの山で、高い方へ広げる (docs/melody.md 6.30。割合は推測)
        lift_edge: 0.6,
        lift_peak: 0.9,
        ..BASE.theme
    },
    sound: SoundDef {
        // 定番のほかは、break のスネア・ハットと 909 のハット (キックは主音に合わせるので替えない。docs/genres/happy-hardcore.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    None,
                    Some((DrumKit::Break, 1.17)),
                    Some((DrumKit::Break, 1.0)),
                    Some((DrumKit::Break, 1.0)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    None,
                    Some((DrumKit::House, 0.83)),
                    Some((DrumKit::House, 0.83)),
                ],
            ),
        ],
        ..BASE.sound
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: Some(rework),
        ..BASE.hooks
    },
    space: Some(&SPACE),
    // 構成は表の雛形 (構成の回答 4 回目「2. Happy Hardcore」。docs/genres/happy-hardcore.md 13 章)。ドロップ前の無音は
    // 2 拍まで (表に 1 小節の無音は無い)
    form_templates: FORMS,
    ..BASE
};

/// ブレイクビーツの割合と型 (専用の系列 `hh-brk`)。曲の 3 割に、ヴァースの 4 つ打ちの小節に重ね、サビの前の
/// 区切りの小節はチョップのフィルにする。サビには置かない (ユーザーの仕様 1: 1996 年以降の 4 つ打ち中心の Happy Hardcore は
/// 2〜4 割、定番はヴァースや繋ぎで力を溜め、サビを 4 つ打ちで一気に抜ける形。docs/genres/happy-hardcore.md 12 章)
const BRK_SONGS: f64 = 0.3;
const BRK_PATTERNS: &[&str] = &["hh_brk_amen", "hh_brk_two", "hh_brk_roll"];

/// 上物 (`Hooks::tracks`): 共通の部品のまま、ブレイクの鍵盤がグランドピアノの曲のうち 8 割を物理モデルのピアノに替える
/// (割合は推測。docs/physical_piano.md 1.2)
fn tracks(b: &mut Builder, p: &Plan, ghost: bool) {
    hh::tracks(b, p, ghost);
    let grand =
        |i: &Instrument| matches!(i, Instrument::Synth(s) if s.preset == Some(Preset::GrandPiano));
    if b.tracks.iter().any(|t| t.name == "keys" && grand(&t.inst)) {
        piano::swap(b, p, "keys", 0.8, 1.07);
    }
}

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

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 4 回目「2. Happy Hardcore」の表のとおり。型 1 の約 85 % だけが書かれているので 100 %)。32 小節の
/// ドロップは 16 + 16。各セクションの中身は以前の実装のまま (ピアノのリフ・ブレイクの鍵盤の主題・スーパーソーのスタブ、最後の
/// ドロップは頭からアルペジオ)。ビルドは B メロではなくビルドの編曲 (`Trick::Build`: ピアノのブレイクの後でキックのフェードイン
/// とスネアロール。`FormDef::shape` は歌もの型のまま)、ビルド → ドロップの無音は以前の `FormDef::gap` (0.4) の確率
const FORMS: &[FormTemplate] = &[FormTemplate {
    weight: 1.0,
    arc: crate::compose::form::Arc::Two,
    secs: &[
        FormSec {
            part: Part::Intro,
            name: "イントロ (ビート & リフ)",
            bars: &[(16, 0.8), (8, 0.2)],
            energy: (3, 4),
            ..S
        },
        FormSec {
            part: Part::Verse,
            name: "ヴァース",
            bars: &[(16, 0.7), (8, 0.3)],
            energy: (3, 4),
            ..S
        },
        // キック抜き。ピアノ (鍵盤の主題) とパッド
        FormSec {
            part: Part::Break,
            name: "ピアノ・ブレイク",
            bars: &[(16, 0.7), (8, 0.3)],
            energy: (2, 3),
            ..S
        },
        FormSec {
            part: Part::Build,
            name: "ビルドアップ",
            bars: &[(8, 0.8), (4, 0.2)],
            energy: (4, 4),
            gap: 0.4,
            tricks: &[Trick::Build],
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "メイン・レイヴ",
            bars: &[(32, 0.8), (16, 0.2)],
            energy: (5, 5),
            ..S
        },
        // ドラム抜き。ピアノとパッドだけ
        FormSec {
            part: Part::Break,
            name: "セカンド・ブレイク",
            bars: &[(16, 0.7), (8, 0.3)],
            energy: (2, 3),
            plays: Some(&[Chords, Lead, Fx]),
            ..S
        },
        FormSec {
            part: Part::Build,
            name: "ビルドアップ",
            bars: &[(8, 0.8), (4, 0.2)],
            energy: (4, 4),
            gap: 0.4,
            tricks: &[Trick::Build],
            ..S
        },
        // 高域のアルペジオの強化は以前の最後のドロップの処理 (頭からアルペジオ)
        FormSec {
            part: Part::Drop,
            name: "メイン 2",
            bars: &[(32, 0.8), (16, 0.2)],
            energy: (5, 5),
            ..S
        },
        // リードを外して、キックを中心に
        FormSec {
            part: Part::Outro,
            name: "アウトロ",
            bars: &[(16, 0.8), (8, 0.2)],
            energy: (3, 3),
            plays: Some(&[Kick, Bass, Hat, Clap, Fx]),
            ..S
        },
    ],
}];
