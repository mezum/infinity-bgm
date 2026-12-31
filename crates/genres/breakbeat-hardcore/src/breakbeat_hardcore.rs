//! ジャンル breakbeat-hardcore (Breakbeat Hardcore) の値 (登録簿の項目。docs/genres/breakbeat-hardcore.md)
//!
//! ハッピーハードコアの 90 年代前半 (1993〜1995 年ごろ、ブレイクビーツ・ハードコアの流れから分かれた時期) の型。155〜165 BPM。
//! 全曲でブレイクビーツが主役: ヴァースはキックをブレイクビーツの型に替え (助走)、サビは 4 つ打ちのキックに切り替えて
//! その上にブレイクビーツの層を重ね、サビの前の区切りはチョップのフィル。リードはレイヴ・スタブ (オルガン・シンセブラス・
//! ハウスのスタブ) とフーバーで、スーパーソーは使わない。ベースはサイン波のサブ。ピアノのリフは happy-hardcore と同じ
//! (ユーザーの仕様 2・3)。
//! happy-hardcore (90 年代後半: ブレイクビーツは 3 割の曲のヴァースとフィルだけ、サビは 4 つ打ちだけ、スーパーソーのスタブ)
//! とはブレイクビーツの量・サビのドラム・リードの音色で、jcore (キックをブレイクビーツに替える、fm4、ヴァースにピアノが無い)
//! とはサビのドラム (4 つ打ち + ブレイクの層) と音色で分ける。
//! 借りた部品: happy-hardcore の定義の残り・ピアノのリフ・ブレイクビーツの層の型とフィル・トラック (音色を差し替える)

use super::{Genre, GenreDef, GenreId, Hooks};
use crate::compose::form::{FormSec, FormTemplate, Role::*, Trick};
use crate::compose::parts::happy_hardcore as hh;
use crate::compose::sound::{SoundDef, adsr, fx};
use crate::compose::transition::{SPACE_BUSY, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::{Instrument, Scale};
use crate::synth::{
    DrumKind, DrumKit, EnvParams, FilterMode, ModDst, ModRoute, ModSrc, Preset, SynthParams, Wave,
};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("breakbeat-hardcore"),
    label: "Breakbeat Hardcore",
    blurb: "90 年代前半の、ブレイクビーツが主役のハードコア (155〜165 BPM)\n・ヴァースはブレイクビーツ、サビは 4 つ打ち + ブレイクで開く\n・オルガンやブラスのレイヴ・スタブ、フーバー\n・跳ねるピアノのリフとサイン波のサブベース",
    aliases: &[],
    genre: Some(Genre::BreakbeatHardcore),
    seed_salt: 34,
    // 1992〜93 年に 135 → 155、1993 年のハッピーハードコアは 160 (docs/genres/breakbeat-hardcore.md の出典 [B2])。
    // happy-hardcore (166〜176) の下端・jcore (164〜174) と重ねて繋がる
    bpm: (155.0, 165.0),
    // 長調が主 (祝祭的なレイヴ) だが、ダークコアへ分かれる前の短調も残す (推定。happy-hardcore の長調 8 割より少なく)
    scales: &[
        (Scale::Major, 0.55),
        (Scale::Mixolydian, 0.1),
        (Scale::Minor, 0.35),
    ],
    master_volume: 1.15,
    theme: crate::compose::melody::ThemeDef {
        // 2 小節の区切りの息継ぎの置き方 (docs/melody.md 6.29)
        breath: crate::compose::melody::Breath::SOFT,
        // ブレイクビーツのキック ([`KICKS`]) は 3 拍目の裏の 16 分 2 つ。1 拍半の弱起はこれを踏む
        last_beat: [&[3, 3, 6, 6]; 2],
        style: &crate::compose::melody::Style {
            // もとからある弱起は 1 拍まで (1 拍半の型は同じキックを抜かす。docs/melody.md 6.29)
            pickup_lens: &[(2, 0.4), (4, 0.6)],
            ..*hh::BASE.theme.style
        },
        ..hh::BASE.theme
    },
    // サブベースは 3+3+2 (トレシージョ)・付点 8 分・付点 4 分の長めの音を主に、16 分の裏を混ぜる (ブレイクビーツの下で
    // 低域を長く鳴らす。happy-hardcore の 8 分裏の刻みとの違い。刻みの出典は無い: 推定)
    rhythm: super::RhythmDef {
        bass: &[
            "bass_tresillo",
            "bass_tresillo",
            "bass_dot8",
            "bass_dot4",
            "bass_off16",
        ],
        sparse: &["bass_dot4", "bass_tresillo"],
        dense: ("bass_dot8", "bass_off16"),
        setup_bass: "bass_tresillo",
        intro_bass: &[("bass_tresillo", 0.6), ("bass_dot8", 0.4)],
        ..hh::BASE.rhythm
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: Some(rework),
        verse: Some(hh::verse),
        drop: Some(hh::drop),
        ..hh::BASE.hooks
    },
    // 主役のブレイクは生ドラムの録音なので、キックとクラップ以外の全部を生ドラム寄りに (docs/sound_issues_plan.md「P8b」)
    sound: SoundDef {
        live: &[
            DrumKind::Snare,
            DrumKind::Tom,
            DrumKind::Hat,
            DrumKind::OpenHat,
            DrumKind::Crash,
            DrumKind::Ride,
        ],
        share: Some(&SHARE),
        // 定番のほかは、break と 909 のスネア・ハット (キックは主音に合わせるので替えない。docs/genres/breakbeat-hardcore.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    None,
                    Some((DrumKit::Break, 1.11)),
                    Some((DrumKit::Break, 1.0)),
                    Some((DrumKit::Break, 1.0)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    Some((DrumKit::House, 1.22)),
                    Some((DrumKit::House, 0.83)),
                    Some((DrumKit::House, 0.83)),
                ],
            ),
        ],
        ..hh::BASE.sound
    },
    space: Some(&SPACE),
    // 構成は表の雛形 (構成の回答 4 回目「3. Breakbeat Hardcore」。docs/genres/breakbeat-hardcore.md 12 章)。ドロップ前の
    // 無音は 2 拍まで (表に 1 小節の無音は無い)
    form_templates: FORMS,
    ..hh::BASE
};

/// 残響の共有の値 (docs/genres/breakbeat-hardcore.md 16 章)。クラップ・スネアは前のトラックのリバーブと残響の大きさを揃え、リード・鍵盤は
/// 標準の量のまま (happy-hardcore のように絞ると、静かな曲がさらに下がって曲ごとの音量のばらつきが 2 dB を超えた)。
/// パッドのリバーブは後ろのダッキングで残響ごと沈むので、`own` で自前に残す
const SHARE: crate::compose::sound::space::ShareDef = crate::compose::sound::space::ShareDef {
    scale: &[
        ("clap", 0.58, 1.0),
        ("snare", 0.68, 1.0),
        // 残響の比を共有の前に揃える (ユーザーの決定 2026-12-24。docs/node_graph.md 段 7)。鍵盤を前の比まで
        // 下げる (0.75) と、静かな曲がさらに下がって音量のばらつきの検査 (2.0 dB) を超えるので 0.85 まで
        ("keys", 0.85, 1.0),
        ("lead", 0.81, 1.0),
    ],
    own: &[("pad", "reverb")],
    ..crate::compose::sound::space::ShareDef::STD
};

/// ブレイクビーツの層の型 (happy-hardcore の型。専用の系列) とヴァースのキックの型 (16 分。jcore と同じ形: アーメン風 /
/// 2 ステップ)
const BRK_PATTERNS: &[&str] = &["hh_brk_amen", "hh_brk_two", "hh_brk_roll"];
const KICKS: &[(&str, &str)] = &[
    ("bh_brk_kick", "x:16 . x . . . . . . . x x . . . ."),
    ("bh_brk_kick2", "x:16 . . . . . . . . . x . . . . ."),
];

/// ブレイクビーツ (`Hooks::rework`、全曲。ユーザーの仕様 1 の 1993〜1995 年の型): ヴァース・サビ・ビルドの 4 つ打ちの小節に
/// ブレイクのスネアの層を重ね、サビの前の区切りの小節はチョップのフィル (happy-hardcore の [`hh::breakbeat`])。
/// そのあとヴァースと、構成の雛形で 4 つ打ちでない行 (`Trick::Breaks`: 型 1 のサビ・ドラム・ビルド) の 4 つ打ちのキックを
/// ブレイクビーツのキックに替える (型 1 は 4 つ打ちでない区間が主役、型 2 はヴァースがブレイクビーツでサビは 4 つ打ちに
/// 切り替えて開放する。docs/genres/breakbeat-hardcore.md 12 章)。イントロ・アウトロの行も `Breaks` (表のとおりブレイクビーツ。
/// ユーザーの決定 2026-12-17)。曲頭のセットアップ 8 小節も、続くイントロと同じブレイクビーツのキックと層にする (4 つ打ちから
/// イントロで急に切り替わらないように。issue #11、ユーザーの決定 2026-12-19)。
/// 最後にレイヴのスタブのアクセント (イントロ・ブレイク・フィル)
fn rework(b: &mut Builder, p: &Plan) {
    let pat = *Rng::new(p.seed, "bh-brk").pick(BRK_PATTERNS);
    hh::breakbeat(
        b,
        p,
        pat,
        &[
            Part::Setup,
            Part::Intro,
            Part::Verse,
            Part::Drop,
            Part::Build,
            Part::Outro,
        ],
        "fill_brk_chop",
    );
    let kick = Rng::new(p.seed, "bh-kick").pick(KICKS).0;
    let verses: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| {
            matches!(s.part, Part::Setup | Part::Verse)
                || s.tpl.is_some_and(|t| t.has(Trick::Breaks))
        })
        .map(|s| (s.at, s.end()))
        .collect();
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "kick") {
        for pl in t.clips.iter_mut().filter(|pl| {
            pl.param.is_none()
                && pl.clip == "four"
                && verses.iter().any(|&(a, e)| (a..e).contains(&pl.at.bar))
        }) {
            pl.clip = kick.into();
        }
    }
    hh::rave_accents(b, p);
}

/// トラックの音色を差し替える (名前のトラックがシンセなら `f` で書き換える)
fn retune(b: &mut Builder, name: &str, f: impl FnOnce(&mut SynthParams)) {
    if let Some(Instrument::Synth(s)) = b
        .tracks
        .iter_mut()
        .find(|t| t.name == name)
        .map(|t| &mut t.inst)
    {
        f(s);
    }
}

/// リードの候補: (プリセット, 重み, 音量)。レイヴ・スタブ (シンセブラス・オルガン) とフーバー (ユーザーの仕様 4: 90 年代前半の
/// レトロ・レイヴ感。スーパーソーは使わない)
const LEADS: &[(Preset, f64, f32)] = &[
    (Preset::SynthBrass, 0.35, 0.2),
    (Preset::HouseOrgan, 0.3, 0.123),
    (Preset::HardHoover, 0.35, 0.15),
];
/// サビの 8 分裏のスタブの候補 (等確率): (プリセット, 音量)。オルガン / シンセブラス / ハウスのスタブ
const STABS: &[(Preset, f32)] = &[
    (Preset::HouseOrgan, 0.09),
    (Preset::SynthBrass, 0.09),
    (Preset::HouseStab, 0.09),
];

/// ベースの候補: (重み, 音量, 変え方)。先頭が定番のサイン波のサブ。どれも 1 声のサブで、リース・fm4・スーパーソーは使わない
/// (docs/genres/breakbeat-hardcore.md 18 章)
type Bass = (f64, f32, fn(&mut SynthParams));
const BASSES: &[Bass] = &[
    (0.5, 0.35, |_| {}),
    // 808 風: 頭の音程が落ちて、伸びは控えめ
    (0.2, 0.337, |s| {
        adsr(s, 0.002, 0.6, 0.4, 0.05);
        s.env2 = EnvParams {
            attack: 0.001,
            decay: 0.035,
            sustain: 0.0,
            release: 0.03,
        };
        s.mods.push(ModRoute {
            src: ModSrc::Env2,
            dst: ModDst::Pitch,
            depth: 7.0,
        });
    }),
    // 倍音入り: 1 オクターブ上のサインを薄く
    (0.2, 0.338, |s| {
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.25, 12.0);
    }),
    // 丸い矩形: 24 dB のローパスで丸める
    (0.1, 0.282, |s| {
        s.osc = Wave::Square;
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp24, 350.0);
    }),
];

/// 音程のあるパートのトラック (`Hooks::tracks`): happy-hardcore のトラックを作り、音色を 90 年代前半に差し替える。
/// ベースはサイン波のサブ (出典 [B1] [B2])、サビのスタブはレイヴ・スタブ、リードはレイヴ・スタブかフーバー。
/// keys・lead2・vox は happy-hardcore と別の音源にする (`melody_parts_per_genre`)
fn tracks(b: &mut Builder, p: &Plan, ghost: bool) {
    hh::tracks(b, p, ghost);
    let (pre, vol) = *Rng::new(p.seed, "bh-stab").pick(STABS);
    retune(b, "stab", |s| *s = preset(pre));
    set_volume(b, "stab", vol);
    let ws: Vec<(usize, f64)> = BASSES.iter().enumerate().map(|(i, c)| (i, c.0)).collect();
    let (_, vol, shape) = *crate::compose::sound::timbre(
        "bass",
        BASSES,
        *Rng::new(p.seed, "preset:breakbeat-hardcore:bass").weighted(&ws),
        |c| c.1,
    );
    retune(b, "bass", |s| {
        (s.osc, s.sub) = (Wave::Sine, 0.0);
        s.filter.env = 0.5;
        shape(s);
    });
    set_volume(b, "bass", vol);

    let mut r = Rng::new(p.seed, "bh-lead");
    let ws: Vec<(usize, f64)> = LEADS.iter().enumerate().map(|(i, c)| (i, c.1)).collect();
    let (pre, _, vol) = *crate::compose::sound::timbre("lead", LEADS, *r.weighted(&ws), |c| c.2);
    retune(b, "lead", |s| *s = preset(pre));
    set_volume(b, "lead", vol);
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "lead") {
        // happy-hardcore のリードの鎖 (フーバーなら歪みとコーラス) を、選んだ音色に合わせて作り直す
        t.fx.retain(|x| !matches!(x, FxSpec::Drive(_) | FxSpec::Chorus(_)));
        if pre == Preset::HardHoover {
            t.fx.insert(
                1,
                fx!(Drive {
                    amount: 2.0,
                    mix: 0.3
                }),
            );
            t.fx.insert(
                2,
                fx!(Chorus {
                    mix: 0.5,
                    phase: 0.5
                }),
            );
        }
    }
    retune(b, "keys", |s| s.voices = 7);
    // ブレイクの鍵盤がグランドピアノの曲の 5 割は物理モデルのピアノ (割合は推測。M1 風のピアノの曲は替えない。docs/physical_piano.md 1.2)
    if crate::compose::sound::track_preset(b, "keys") == Some(Preset::GrandPiano) {
        crate::compose::parts::piano::swap(b, p, "keys", 0.5, 1.03);
    }
    retune(b, "lead2", |s| s.filter.cutoff = 3200.0);
    retune(b, "vox", |s| adsr(s, 0.09, 0.6, 0.85, 0.5));
    for &(name, text) in KICKS {
        b.notes(name, text);
    }
}

/// プリセットの音色 (既定値のまま)
fn preset(p: Preset) -> SynthParams {
    let mut s = Preset::base(Some(p));
    s.preset = Some(p);
    s
}

fn set_volume(b: &mut Builder, name: &str, v: f32) {
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == name) {
        t.volume = v;
    }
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

/// アウトロで鳴らす役: ベースを抜く (表ではベースを抜いてドラムと残響だけにする。そのうちベースを抜く方だけ。ユーザーの決定 2026-12-17)
const NO_BASS: &[crate::compose::form::Role] = &[Kick, Hat, Clap, Chords, Lead, Arp, Fx];

/// 4 つ打ちでないブレイクビーツの行 (キックをブレイクビーツの型に替える。[`rework`])
const BREAKS: &[Trick] = &[Trick::Breaks];

/// 構成の雛形 (構成の回答 4 回目「3. Breakbeat Hardcore」の表のとおり)。32 小節のドロップは 16 + 16。各セクションの中身は
/// 以前の実装のまま (ピアノのリフ・レイヴ・スタブ・ブレイクのスネアの層・チョップのフィル)。谷 → ドロップの無音は以前の
/// `FormDef::gap` (0.4) の確率。ビルドは B メロではなくビルドの編曲 (`Trick::Build`: ブレイクの後でキックのフェードインと
/// スネアロール。`FormDef::shape` は happy-hardcore の歌もの型のまま)
const FORMS: &[FormTemplate] = &[
    // 型 1: 90 年代レイヴ・ループ型 (約 80 %)。サビもビルドもブレイクビーツ (4 つ打ちでない)
    FormTemplate {
        weight: 0.8,
        arc: crate::compose::form::Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "アーメンドラム・イントロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                // 表にある高速ブレイクビーツ (4 つ打ちでない)
                tricks: BREAKS,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "レイヴ・スタブ & ベース A",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                tricks: BREAKS,
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ピアノ / パッド・ブレイク",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ドラム・ビルド",
                bars: &[(8, 0.6), (4, 0.4)],
                energy: (4, 4),
                gap: 0.4,
                tricks: &[Trick::Breaks, Trick::Build],
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "レイヴ・スタブ & ベース B",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                tricks: BREAKS,
                ..S
            },
            // スタブとピアノを外し、ブレイクビーツと太いベースのみ
            FormSec {
                part: Part::Verse,
                name: "サブ & ドラム・ストリップ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 4),
                plays: Some(&[Kick, Bass, Hat, Clap, Fx]),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (2, 3),
                // 表の「ベースを抜く」。キックはブレイクビーツのまま
                plays: Some(NO_BASS),
                tricks: BREAKS,
                ..S
            },
        ],
    },
    // 型 2: 4 つ打ちハイブリッド (約 20 %)。サビだけ 4 つ打ち (+ 裏のブレイクの層)、間はブレイクビーツ
    FormTemplate {
        weight: 0.2,
        arc: crate::compose::form::Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "ブレイクビーツ・イントロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                // 表にある高速ブレイクビーツ (4 つ打ちでない)
                tricks: BREAKS,
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイク・セクション",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 2),
                // ドロップ前の無音はビルド・ヴァースの後だけ (静かなブレイクの後の無音は残響に埋もれて間にならない。
                // 共通の gap_keeps_tail_and_fills。docs/genres/breakbeat-hardcore.md 12 章)
                gap: 0.0,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "4 つ打ちメイン A",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            // 4 つ打ちを外してブレイクビーツとベースだけに戻る
            FormSec {
                part: Part::Verse,
                name: "ブレイクビーツ・セクション",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (4, 4),
                plays: Some(&[Kick, Bass, Hat, Clap, Fx]),
                gap: 0.4,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "4 つ打ちメイン B",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                // 表の「ベースを抜く」。キックはブレイクビーツのまま
                plays: Some(NO_BASS),
                tricks: BREAKS,
                ..S
            },
        ],
    },
];
