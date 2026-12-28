//! ジャンル acid-techno の値 (登録簿の項目。docs/genres/acid-techno.md)
//!
//! アシッドテクノ: 歪んだ 303 が主役 (主題のリフを 303 で弾き、アクセントとスライドを付ける)、硬い 909 風のドラム
//! (キット `techno`)、カットオフの掃引で展開 (セクションごとの `filter.cutoff` + 16 分のステップ型 LFO)。和音はほぼ無い。
//! ドロップの主役は 1 小節 (か 12 段) の 303 のパターンの繰り返し (`acid_main`。モノでスライドする 3 本目の 303)。主題は最後の
//! ドロップまで取っておく (本場との照合。docs/genres/acid-techno.md 11 章)。
//! 土台は peaktime.rs (漸進型の構成・`tracks` で全トラックを作る形)。303 のパターン・弾き方・音色は共通の部品
//! `sound::acid` (acid house が借りる)、ステップ型 LFO は `sound::step`。

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KEEP, KickTune, Lift, Mo,
    Motion, OFF2, OutroKind, Part, Perc, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex,
    TransitionDef, Valley, VaryDef,
};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::sound::{acid, delay, duck, fx, sidechain, step, synth};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Instrument, Placement, Pos};
use crate::synth::{DrumKind, DrumKit, ModDst, ModSrc, Preset, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("acid-techno"),
    label: "Acid Techno",
    blurb: "303 が主役のテクノ (132〜144 BPM)\n・ドロップは 303 とドラムだけ。1 小節の型をスライドさせて繰り返し、8 小節ごとに型と歪みを変える\n・フィルタをゆっくり開閉して展開する。旋律は最後のドロップだけで、絞って溜めてから終わりの 8 小節で一気に開く\n・パッドはブレイクとビルドで鳴らし、ドロップの頭で消す",
    aliases: &["acidtechno"],
    genre: Some(Genre::AcidTechno),
    group: super::Group::Techno,
    seed_salt: 18,
    // ユーザーの仕様 6: 130〜138 も 140〜150 もあり、迷えば 135〜142 が基準。範囲は仮に 132〜144 (憶測。docs/genres/acid-techno.md 12 章)
    bpm: (132.0, 144.0),
    family: Family::Dance,
    // 短調系だけ (docs/new_genres.md N3.4)。明るさの設定ではミクソリディア・長調も
    scales: &[
        (Scale::Minor, 0.5),
        (Scale::Phrygian, 0.3),
        (Scale::Dorian, 0.2),
    ],
    // 明るさの設定: とても明るいで長調だけだと「明るい」と分かれないので、リディアも残す (electro-house と同じ)
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.2,
    themes: &[],
    feel_energy: 0.3,
    theme: crate::compose::melody::ThemeDef {
        style: &ACID,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.7,
        },
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Progressive,
        intro: (0.1, 0.4, 0.5),
        gap: 0.1,
        gap_fills: &[
            (GapFill::Kick, 0.4),
            (GapFill::Snare, 0.3),
            (GapFill::Swell, 0.3),
        ],
        long_swell: false,
        // 漸進型: 山 2〜3 つ。谷はキックを残すヴァースが主 (ブレイクは 8 小節で短く少ない)
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.4),
                (Arc::Three, 0.3),
                (Arc::Rising, 0.15),
                (Arc::Epic, 0.15),
            ],
            verse16: 0.7,
            build16: 0.4,
            fake: 0.0,
            double: 0.3,
            tail_verse: 0.15,
            outro16: 0.6,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            valleys: &[
                (Valley::Groove16, 0.5),
                (Valley::Groove8, 0.3),
                (Valley::Br8, 0.2),
            ],
        }),
        // フィルタを開く入り (303 の掃引) とドラムから積む入りが多い
        intros: &[
            (IntroKind::FilterOpen, 0.4),
            (IntroKind::DrumsFirst, 0.35),
            (IntroKind::Standard, 0.15),
            (IntroKind::Teaser, 0.1),
        ],
        outros: &[
            (OutroKind::FilterClose, 0.35),
            (OutroKind::BeatOnly, 0.3),
            (OutroKind::Strip, 0.2),
            (OutroKind::Motif, 0.15),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // 低域は薄いサブ (303 が中高域の主役)。裏打ち・テクノのローリング
        bass: &[
            "bass_psy_prog",
            "bass_off16",
            "bass_gallop16",
            "bass_techno",
        ],
        sparse: &["bass_off16", "bass_off", "bass_psy_prog"],
        dense: ("bass_gallop16", "bass_psy_prog"),
        fill: 0.2,
        accent_scale: 0.5,
        // 区切りのフィル: 初期のテクノの 16 分のスネア [F1] とキック抜き [F2]。軽い型は推測 (docs/structure.md 3.16)
        fills: &[
            ("fill", 0.4),
            ("fill_cut", 0.6),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("stop", 0.5), ("332", 0.3), ("8th", 0.2)],
        drums: Some([HAT16, HAT8, CLAP, OFF2, KEEP]),
        setup_bass: "bass_off",
        // 和音のトラックはほぼ鳴らさない (2 小節に 1 発の短いスタブ。`tracks` で登録。ドロップは山の 1 発だけ)
        chords: &[STAB],
        // 2 本目の 303 (曲ごとに作る 16 分のパターン。`tracks` で登録)
        arp: &[ACID_LINE],
        perc: &["perc_techno", "ride_eighths", "perc_psy"],
        intro_bass: &[("bass_off", 0.4), ("bass_off16", 0.3), ("bass_techno", 0.3)],
    },
    harmony: HarmonyDef {
        // 和音の停滞 (根音のペダル)。彩りは少しだけ (共通の検査の彩り 3 種)
        hook_shapes: &[],
        colors: &[
            ("dorian IV", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        dim: 0.0,
        sus: 0.3,
        builds: &[
            ("tonic pedal", 0.26),
            ("hold", 0.24),
            ("drop loop", 0.2),
            // (リディアの 4 は減三和音になるので subdominant hold は使わない)
            ("short loop", 0.15),
            ("accel", 0.15),
        ],
        inversion: None,
        hook_colors: 0.25,
        // 転調しない (同じキーの反復とフィルタの開閉で展開する)
        lift: Lift::Never,
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: false,
        iv_over_v: false,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        // 1 和音のペダルが主、時々 VII・iv へ (各和音 2 小節以上)
        minor: &[
            ("1 | 1 | 1 | 1", "1 | 1 | 1 | 1"),
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
            ("1 | 1 | 7 | 7", "1 | 1 | 7 | 7"),
            ("1 | 1 | 4 | 4", "1 | 1 | 1 | 1"),
            ("1 | 1 | 6 | 6", "1 | 1 | 4 | 4"),
            ("1 | 1 | 6 | 6", "7 | 7 | 1 | 1"),
        ],
        major: &[
            ("1 | 1 | 1 | 1", "1 | 1 | 4 | 4"),
            ("1 | 1 | 7 | 7", "1 | 1 | 1 | 1"),
        ],
        // フリギア: 1 → b2 の往復
        phrygian: Some(&[
            ("1 | 1 | 1 | 1", "2 | 2 | 1 | 1"),
            ("1 | 1 | 2 | 2", "1 | 1 | 1 | 1"),
        ]),
        mixolydian: Some(&[
            ("1 | 1 | 7 | 7", "1 | 1 | 7 | 7"),
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Techno,
        // 定番 (techno) のほかは、今あるキットの一部の部品に替える (docs/genres/acid-techno.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::House, 0.79)),
                    None,
                    Some((DrumKit::House, 0.93)),
                    Some((DrumKit::House, 0.9)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    None,
                    Some((DrumKit::Tr808, 1.08)),
                    Some((DrumKit::Tr808, 1.08)),
                ],
            ),
        ],
        kick_tune: KickTune::Root(31.35),
        chimes: (8, 14.0, -9.0, 1.0, 0.3),
        // 8 分のライド (909 のライド) / 低いリム / 短い低いタム
        percs: [
            Perc {
                kind: DrumKind::Ride,
                kit: true,
                decay: Some(0.7),
                tone: Some(0.5),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-4.0),
                tone: Some(0.3),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-5.0),
                decay: Some(0.35),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[Mo::M(Motion::Phaser), Mo::M(Motion::Flanger), Mo::Off],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Warm, Tex::Dark],
        },
        // リフのジャンルは主旋律の層を足さない
        lead_layers: None,
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        // 硬い 909 風: キックを大きめ、16 分のハットを明るく
        drum_mix: DrumMix {
            kick: 0.55,
            backbeat: Backbeat::Clap,
            hat_tone: 0.55,
            hat_vol: 0.26,
            hat_lp: 11000.0,
            ohat_vol: 0.25,
            notch: true,
        },
        swing: None,
        ghost: true,
        drum_clash: &[],
        lead_alt: &[],
        classic: None,
        lead_harm: None,
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (docs/node_graph.md 段 7)。部屋の返りと送りの倍率は、残響の比を前のトラックごとのリバーブに揃えた値
        // 主役の 303 と、ダブのスタブ (帰還 0.5) のエコーはフレーズの一部なので自前
        share: Some(&crate::compose::sound::space::ShareDef {
            ret: (0.58, 0.7),
            scale: &[("lead", 0.65, 1.0)],
            own: &[("acid_main", "delay"), ("chords", "delay")],
            // 残響ごと沈むパッドも共有に (返りのダッキング)
            pump: 1.4,
            ..crate::compose::sound::space::ShareDef::STD
        }),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        // ビルドの 303 は `build` で置く
        build_arp: false,
        fall: false,
        bridge_arp: false,
        break_hat: true,
        build_lead: true,
        verse_tease: Tease::None,
        climax_shaker: true,
        intro_backbeat: true,
        lead_loops: true,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.5,
        long_rev: &[(8.0, 0.5), (4.0, 0.5)],
        rev_crash: 0.6,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.4, 0.0),
        downlift: false,
        chimes: (0.2, 0.3),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: None,
        arranged: Some(arranged),
        mixed: Some(mixed),
        finish: None,
        verse: Some(verse),
        drop: Some(drop),
        build: Some(build),
        instruments: None,
        orch: None,
    },
    space: Some(&SPACE),
    // 構成は表の雛形 (構成の回答 2 回目「5. Acid Techno」。docs/genres/acid-techno.md 16 章)
    form_templates: FORMS,
    ..GenreDef::DEFAULT
};

/// 2 本目の 303 の clip の名前 (曲ごとに `tracks` で作る)
const ACID_LINE: &str = "acid_line";
/// 2 小節に 1 発の短いスタブ (follow: chord)
const STAB: &str = "acid_stab";
/// ドロップの主役の 303 のパターン (4 小節の clip。曲ごとに `mixed` で作る)
const MAIN_LINE: &str = "acid_main_line";
/// その型のバリエーション ([`variation`]。ドロップの 8 小節ごとに差し替える)
const MAIN_VAR: &str = "acid_main_var";
/// ドロップに別のサブベースを足す曲の割合 (ユーザーの仕様 1 では普段は 303 とキックだけで、低音の足りない曲にだけ補う。割合は憶測)
const SUB_SHARE: f64 = 0.3;
/// バリエーションの 8 小節で主役の 303 の歪み (`drive` の amount) を上げる量 (仕様 3 のディストーション量の変化。値は憶測)
const DRIVE_UP: f32 = 1.5;
/// サブベースの無い曲の主役の 303 のローカット (Hz。サブベースのある曲は 90)
const MAIN_HP_LOW: f32 = 45.0;

/// ドロップの主役の 303 (`acid_main`) のパターンの作り方 (曲の主音から読む度数。和音を追わない): 主音とオクターブが主 (オクターブの跳びでスライドが「曲がる」)、
/// 2 本目の 303 (`acid::TECHNO`、1 オクターブ上) より音を少し減らす。スライドは違う高さの次の音の半分 (鳴る音の 2 割前後)
const MAIN: acid::Line = acid::Line {
    degrees: &[("1", 4.0), ("8", 2.5), ("5", 1.0), ("7,", 1.0), ("3", 0.8)],
    density: 0.55,
    accent: 0.3,
    slide: 0.5,
};

/// 12 段 (4 つ打ちに対してずれていく型) にする曲の割合 (憶測。出典は「定番の技」とだけ)
const ODD_STEPS: f64 = 0.3;

/// ドロップの主役の 303 の 4 小節のパターン (16 分 × 64 段)。16 段の型: 1 小節の型を 3 回 + 4 小節目の後ろ 4 段だけ別の型
/// (「単純な反復に 1〜2 か所の飾り」)。12 段の型: 12 段を繰り返して 4 小節ごとに頭へ戻る。小節の終わりと型の終わりはスライドしない
fn main_line(rng: &mut Rng) -> String {
    let toks = |rng: &mut Rng| -> Vec<String> {
        acid::pattern(rng, &MAIN, 1)
            .split(' ')
            .map(String::from)
            .collect()
    };
    let unslide = |t: &str| t.trim_end_matches('~').to_string();
    let odd = rng.chance(ODD_STEPS);
    // 主の型はアクセントが音の 2〜4.5 割・スライドが 1 つ以上のものを引き直して選ぶ (アクセントは溝の要、多すぎると平らになる。
    // 1 小節の型を繰り返すので、引いた 1 本の偏りが曲全体に出る)
    let accent = format!("@{}", acid::ACCENT_VEL);
    let ok = |t: &[String]| {
        let notes = t[..12]
            .iter()
            .filter(|x| !x.starts_with('.'))
            .count()
            .max(1);
        let acc = t[..12].iter().filter(|x| x.contains(&accent)).count();
        let r = acc as f64 / notes as f64;
        (0.2..=0.45).contains(&r) && t[..11].iter().any(|x| x.ends_with('~'))
    };
    // ずれる型の長さ (ユーザーの仕様 4 にある 12/14/15 ステップ相当。12 段 = 3 拍で型の頭がいつもキックに乗る。14・15 段は 4 小節ごとの
    // 頭への戻りでまとめる)。専用の乱数 (親の系列を消費しない)
    let len = *Rng::new(rng.0, "acid-main-len").pick(&[12, 12, 14, 15]);
    let mut a = toks(rng);
    for _ in 0..16 {
        if ok(&a) {
            break;
        }
        a = toks(rng);
    }
    let b = toks(rng);
    let mut out: Vec<String> = if odd {
        let mut cell = a[..len].to_vec();
        cell[len - 1] = unslide(&cell[len - 1]);
        cell.iter().cycle().take(64).cloned().collect()
    } else {
        let mut last = a[..12].to_vec();
        last[11] = unslide(&last[11]);
        last.extend(b[12..].iter().cloned());
        [a.clone(), a.clone(), a, last].concat()
    };
    // 16 段ごと (小節の終わり) はスライドしない (型の切れ目で次の小節の頭と同じ高さに繋がらないように)
    for i in (15..64).step_by(16) {
        out[i] = unslide(&out[i]);
    }
    out.join(" ")
}

/// 型のバリエーション (ユーザーの仕様 3 にある型の入れ替え): 位置・アクセント・スライドはそのままで、主音と
/// オクターブ上を入れ替える (小節の頭の主音は残す)。入れ替えは 1 対 1 なので、スライドの前後が同じ高さにはならない
fn variation(line: &str) -> String {
    line.split(' ')
        .enumerate()
        .map(|(i, t)| {
            let swap = |from: char, to: char| {
                t.strip_prefix(from)
                    .filter(|r| r.starts_with('@'))
                    .map(|r| format!("{to}{r}"))
            };
            (i % 16 != 0)
                .then(|| swap('1', '8').or_else(|| swap('8', '1')))
                .flatten()
                .unwrap_or_else(|| t.to_string())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// 主題のリフ (303 で弾く): 16 分の頭・裏の混ざった 1 小節の型、音域は主音の 1 つ下からオクターブ上まで (オクターブの跳躍を混ぜる)。
/// 拍の頭の 8 分以上の音 (アクセントの乗る音・強拍の和音の音) を 1 つは入れる
pub static ACID: Style = Style {
    cells: &[
        "x-.xx-.x-.x-x-..",
        "x-x-.xx-..x-.x-.",
        "x-.x-.x-x-.xx-..",
        "..x-x-.xx-.x-x-.",
        "x--.x-.xx-..x-x-",
        "x-.xx-x-..x-.x--",
    ],
    tails: &["x-.xx-.x-x------", "x-x-.xx-x-------", "..x-x-.xx-------"],
    ends: &[],
    notes: (4, 7),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 7,
    p_app: 0.0,
    p_skip: 0.15,
    p_repeat: 0.12,
    max_run: 2,
    mutate: 0.5,
    bars: 2,
    pickup: 0.8,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    // 8 小節フレーズの頭の弱起 (0.2 → 0.4)。主題がドロップでは最後のドロップにしか鳴らない (ユーザーの仕様 2) ので、共通の検査
    // `melody_quality` の「1 曲の弱起の回数 1 回以上」(平均) が 0.9 回で当たった
    pickup_mid: 0.4,
    contours: &[Contour::Wave, Contour::Wave, Contour::Arch],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Same, Tail],
        &[Same, Fake, Same, Tail],
        &[Same, Hook, Fake, Contrast],
    ],
    figures: &[
        (Figure::Pedal, 0.1),
        (Figure::Repeat, 0.05),
        (Figure::Line, 0.5),
        (Figure::Arp, 0.35),
    ],
    p_oct: 0.15,
    leap_long: 0.0,
    step: 0.5,
    motions: ACID_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

const ACID_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Chord, 0.4),
    (crate::compose::melody::Motion::Common, 0.3),
    (crate::compose::melody::Motion::Guide, 0.3),
];

/// 303 (主役のリード・2 本目) のステップ型 LFO の深さ (カットオフ オクターブ, レゾナンス)。掃引の開き具合に合わせて 0〜1 倍する
const STEP_CUT: f32 = 1.2;
const STEP_RESO: f32 = 0.15;

/// 主役の 303 (`lead`・`acid_main`) の音色の候補 (変種, 重み, `lead` の音量の倍率, `acid_main` の音量の倍率)。先頭が基準
/// (docs/genres/acid-techno.md 19 章)
const ACID_303: &[(acid::Kind, f64, f32, f32)] = &[
    (acid::Kind::Saw, 0.35, 1.0, 1.0),
    (acid::Kind::Square, 0.2, 0.752, 0.715),
    (acid::Kind::Stack, 0.2, 1.295, 1.167),
    (acid::Kind::Dirty, 0.15, 0.841, 0.864),
    (acid::Kind::Steep, 0.1, 1.017, 1.012),
];

/// ビルドのロングトーン (`vox`) の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/acid-techno.md「vox と lead2」)
const VOXES: &[crate::compose::sound::Alt] = &[
    (Preset::TechnoVox, 0.5, 0.13, |s| {
        s.attack *= 1.5;
    }),
    (Preset::StringPad, 0.27, 0.172, |s| {
        (s.voices, s.attack, s.release) = (4, 0.15, 0.5);
        s.filter.cutoff = 1300.0;
    }),
    (Preset::ChoirPad, 0.23, 0.129, |s| {
        (s.voices, s.attack, s.release) = (4, 0.15, 0.5);
        (s.filter.cutoff, s.osc2_level) = (600.0, 0.08);
    }),
];

/// アシッドテクノの音程のあるパートのトラック
pub fn tracks(b: &mut Builder, p: &Plan, ghost: bool) {
    let mut rng = Rng::new(p.seed, "acid-techno-sound");
    let lo = p.lead_oct;
    let src = if ghost { "kick_sc" } else { "kick" };
    let dt = *rng.pick(&[0.75, 0.75, 0.5]);

    // 2 本目の 303 のパターン (2 小節、専用の乱数)
    let line = acid::pattern(&mut Rng::new(p.seed, "acid-line"), &acid::TECHNO, 2);
    b.notes(ACID_LINE, &line);
    b.notes(STAB, "[1 5 8]:16 .:16 .:8 .:4 .:2 .:1");

    // ベース: 薄いサブ (saw + サブを低いローパスで)。303 の下の低域だけ
    b.track(
        "bass",
        synth(Preset::TechnoBass, |s| s.filter.cutoff = 180.0),
        0.26,
        0.0,
        vec![
            fx!(Eq {
                hp: 35.0,
                mid: -4.0,
                mid_freq: 300.0
            }),
            sidechain(8.0, 8.0, 1.0, 90.0),
        ],
        (Follow::Root, -2),
    );

    // 主役の 303: 曲ごとに波形 (saw / square)・レゾナンス・歪みの量、16 分のステップ型 LFO をカットオフ + レゾナンスへ
    let mut alt = Rng::new(p.seed, "preset:acid-techno");
    let weights: Vec<(usize, f64)> = (0..ACID_303.len()).map(|i| (i, ACID_303[i].1)).collect();
    let pick = *alt.weighted(&weights);
    // 主題の 303 と主役の 303 は同じ変種 (音量の倍率はチェーンが違うので別々)
    let &(kind, _, gain, _) = crate::compose::sound::timbre("lead", ACID_303, pick, |x| x.2);
    let &(main_kind, _, _, main_gain) =
        crate::compose::sound::timbre("acid_main", ACID_303, pick, |x| x.3);
    let reso = (0.78 + 0.1 * alt.f()) as f32;
    let drive = (3.0 + 1.5 * alt.f()) as f32;
    let mut s = acid::synth(&acid::Voice {
        osc: Wave::Saw,
        cutoff: 500.0,
        reso,
        env: 3.0,
        decay: 0.2,
        // 2 声 (ドロップのハモリ)。スライドは 2 本目の 303 (モノ) が受け持つ
        voices: 2,
        glide: 0.0,
        accent: 2.0,
    });
    kind.shape(&mut s);
    step::apply(
        &mut s,
        &mut Rng::new(p.seed, "step:lead"),
        STEP_CUT,
        STEP_RESO,
    );
    b.track(
        "lead",
        Instrument::Synth(s),
        0.3 * gain,
        0.0,
        vec![
            fx!(Eq { hp: 120.0 }),
            fx!(Drive {
                amount: drive,
                mix: 0.55
            }),
            fx!(Eq {
                lp: 7000.0,
                mid2: 1.5,
                mid2_freq: 1800.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.35, 0.18, 400.0),
            fx!(Reverb {
                size: 0.7,
                mix: 0.12,
                predelay: 20.0,
                lowcut: 300.0,
                highcut: 6000.0
            }),
        ],
        (Follow::None, lo),
    );
    // ざらつく変種は歪みの直後にクリップ (`drive` の後。自動化は `fx.drive.amount` なので当たらない)
    if let Some(d) = kind.dirt() {
        b.tracks.last_mut().unwrap().fx.insert(2, d);
    }

    // 2 本目の 303 (オクターブ上の 16 分のパターン): 細く、歪みは軽く、左右に振るディレイ
    let mut s2 = acid::synth(&acid::Voice {
        osc: Wave::Saw,
        cutoff: 700.0,
        reso: 0.8,
        env: 2.5,
        decay: 0.15,
        voices: 1,
        glide: 0.05,
        accent: 1.8,
    });
    step::apply(
        &mut s2,
        &mut Rng::new(p.seed, "step:arp"),
        STEP_CUT,
        STEP_RESO,
    );
    b.track(
        "arp",
        Instrument::Synth(s2),
        0.13,
        0.15,
        vec![
            fx!(Eq { hp: 250.0 }),
            fx!(Drive {
                amount: 2.0,
                mix: 0.4
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.3
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            delay(dt, 0.4, 0.25, 400.0),
        ],
        (Follow::Root, 0),
    );

    // ドロップの主役の 303 (主題の 1 オクターブ下で、和音が動いても曲の主音のままパターンを繰り返す): モノ・グライドでスライド、
    // 主題の 303 と同じ波形・歪み
    let mut s3 = acid::synth(&acid::Voice {
        osc: Wave::Saw,
        cutoff: 500.0,
        reso,
        env: 3.0,
        decay: 0.2,
        voices: 1,
        glide: 0.06,
        accent: 2.0,
    });
    main_kind.shape(&mut s3);
    step::apply(
        &mut s3,
        &mut Rng::new(p.seed, "step:main"),
        STEP_CUT,
        STEP_RESO,
    );
    b.track(
        "acid_main",
        Instrument::Synth(s3),
        0.23 * main_gain,
        0.0,
        vec![
            fx!(Eq { hp: 90.0 }),
            fx!(Drive {
                amount: drive,
                mix: 0.55
            }),
            fx!(Eq {
                lp: 7000.0,
                mid2: 1.5,
                mid2_freq: 1800.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            crate::compose::sound::tape(
                delay(dt, 0.35, 0.3, 400.0),
                crate::compose::sound::TAPE_WEAK,
                0.22,
            ),
        ],
        (Follow::None, lo - 1),
    );
    if let Some(d) = main_kind.dirt() {
        b.tracks.last_mut().unwrap().fx.insert(2, d);
    }

    // ドローン / パッド (広がり。暗いローパスをゆっくり揺らす)。ドロップでは鳴らさない (ユーザーの仕様 2) ので、曲の S/M はほぼこれが作る:
    // 幅 2.0・音量 0.15 (1.5・0.1 では共通の検査 `stereo_width_and_mono` の S/M が −12.6 dB。docs/genres/acid-techno.md 13.1)
    let (drone_p, drone_g) = *alt.pick(&[
        (Preset::TechnoDrone, 1.0),
        (
            Preset::TechnoPulseDrone,
            crate::compose::sound::PULSE_DRONE_GAIN,
        ),
    ]);
    b.track(
        "pad",
        synth(drone_p, |s| {
            s.filter.lfo_period = *rng.pick(&[16.0, 16.0, 8.0]);
        }),
        0.15 * drone_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 180.0,
                low: -3.0,
                low_freq: 250.0,
                lp: 6000.0
            }),
            fx!(Reverb {
                size: 0.85,
                mix: 0.28,
                predelay: 30.0,
                lowcut: 200.0,
                highcut: 6000.0
            }),
            duck(src, 0.5, 0.9),
            fx!(Width { amount: 2.0 }),
        ],
        (Follow::ChordNear, 0),
    );

    // スタブ (ドロップの山の 1 発と、展開の直前の変化だけ)
    let (stab_p, stab_g) = *Rng::new(p.seed, "preset:acid-techno:chords").pick(&[
        (Preset::TechnoStab, 1.0),
        (
            Preset::TechnoPercStab,
            crate::compose::sound::PERC_STAB_GAIN,
        ),
    ]);
    b.track(
        "chords",
        synth(stab_p, |_| {}),
        0.12 * stab_g,
        -0.15,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            crate::compose::sound::tape(
                delay(dt, 0.5, 0.28, 400.0),
                crate::compose::sound::TAPE_WEAK,
                0.3,
            ),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::Chord, 0),
    );

    // オクターブ上の重ね (最後のドロップ): プラック / FM のプラックを薄く
    let (l2_p, l2_g) = *Rng::new(p.seed, "preset:acid-techno:lead2").pick(&[
        (Preset::TechnoPluck, 1.0),
        (Preset::TechnoFmPluck, crate::compose::sound::FM_PLUCK_GAIN),
    ]);
    b.track(
        "lead2",
        synth(l2_p, |s| {
            s.filter.cutoff = 2800.0;
            s.decay = 0.22;
        }),
        0.18 * l2_g,
        0.25,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.5, 0.3, 0.2, 500.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの主題・予告)
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.8,
            mix: mix,
            predelay: 20.0,
            lowcut: 250.0,
            highcut: 7000.0
        })
    };
    b.track(
        "keys",
        synth(Preset::TechnoKeys, |s| s.filter.cutoff *= 0.85),
        0.3,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.4, 0.25, 400.0),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ビルドのロングトーン
    let (inst, vol) = crate::compose::sound::pick_alt(p, "vox", VOXES);
    b.track(
        "vox",
        inst,
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: 2.0,
                mid2_freq: 3000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
            fx!(Reverb {
                size: 0.7,
                damp: 0.3,
                mix: 0.2,
                predelay: 10.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, lo),
    );
}

/// 303 のカットオフの掃引 (`bars` 小節で from → to Hz) と、それに合わせたステップ型 LFO の深さ (閉じているほど浅く)
fn acid_sweep(b: &mut Builder, track: &str, at: u32, bars: u32, from: f32, to: f32) {
    if bars == 0 {
        return;
    }
    b.sweep(track, "filter.cutoff", at, bars, from, to);
    let Some(i) = step_route(b, track) else {
        return;
    };
    // 300 Hz で 0.2 倍、2.4 kHz 以上で 1 倍
    let k = |hz: f32| ((hz / 300.0).log2() / 3.0).clamp(0.0, 1.0) * 0.8 + 0.2;
    let r3 = |x: f32| (x * 1000.0).round() / 1000.0;
    for (j, d) in [(i, STEP_CUT), (i + 1, STEP_RESO)] {
        let param = format!("mods.{j}.depth");
        b.ramp(
            track,
            &param,
            at,
            bars,
            r3(d * k(from)),
            r3(d * k(to)),
            false,
        );
    }
}

/// 最後のドロップの溜めと爆発 (ユーザーの回答 2 通目の 1。docs/genres/acid-techno.md 15 章): 終わりの 8 小節の前は `pre` の狭い幅で
/// 絞ったまま少しずつ開き、終わりの 8 小節の頭で `open` へ一気に開く (区切りは 4 小節の格子の上)。8 小節以下のドロップは全部 `open`
fn burst(b: &mut Builder, track: &str, at: u32, bars: u32, pre: (f32, f32), open: (f32, f32)) {
    let k = bars.saturating_sub(8);
    acid_sweep(b, track, at, k, pre.0, pre.1);
    acid_sweep(b, track, at + k, bars - k, open.0, open.1);
}

/// 最後のドロップの絞った区間の主題の音量の倍率 (-3 dB。値は憶測)
const HELD: f32 = 0.708;

/// カットオフを固定する (と、それに合わせたステップ型 LFO の深さ)
fn acid_hold(b: &mut Builder, track: &str, at: u32, hz: f32) {
    b.hold(track, "filter.cutoff", at, hz);
    let Some(i) = step_route(b, track) else {
        return;
    };
    let k = ((hz / 300.0).log2() / 3.0).clamp(0.0, 1.0) * 0.8 + 0.2;
    let r3 = |x: f32| (x * 1000.0).round() / 1000.0;
    b.hold(track, &format!("mods.{i}.depth"), at, r3(STEP_CUT * k));
    b.hold(
        track,
        &format!("mods.{}.depth", i + 1),
        at,
        r3(STEP_RESO * k),
    );
}

/// トラックの `step` → カットオフの mods の番号 (レゾナンスはその次)
fn step_route(b: &Builder, track: &str) -> Option<usize> {
    let t = b.tracks.iter().find(|t| t.name == track)?;
    let Instrument::Synth(s) = &t.inst else {
        return None;
    };
    s.mods
        .iter()
        .position(|m| m.src == ModSrc::Step && m.dst == ModDst::Cutoff)
}

/// ヴァース: ドローンを開き、後半から 2 本目の 303 を閉じたフィルタから少しずつ開く (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    let half = n / 2;
    b.put("pad", "pad", a, n);
    b.sweep("pad", "filter.cutoff", a, n, 500.0, 2200.0);
    b.put("arp", k.arp, a + half, n - half);
    acid_sweep(b, "arp", a + half, n - half, 300.0, 1000.0);
}

/// ドロップ: 2 本目の 303 は頭から (前半は閉じ気味から開く)。ただし最初のドロップは 303 が 1 本 (主役の `acid_main` だけ。ユーザーの
/// 仕様 5 にある、303 を 1 本だけにしてフィルタの動きで展開していく作り)。山の頭に 1 発のスタブ (`Hooks::drop`)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, cb: Option<u32>) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    let first = p.secs.iter().find(|x| x.part == Part::Drop).map(|x| x.at) == Some(a);
    let last = p.secs.iter().rfind(|x| x.part == Part::Drop).map(|x| x.at) == Some(a);
    if !first {
        // 最後のドロップは主題の 303 が頭から鳴るので、2 本目は終わりの 8 小節だけ (3 本重ねるのは山場の短い間に限る。仕様 5)
        let at = if last { a + n.saturating_sub(8) } else { a };
        b.put("arp", k.arp, at, a + n - at);
        acid_sweep(b, "arp", at, a + n - at, 600.0, 2200.0);
    }
    if let Some(c) = cb {
        b.put("chords", "chord_hit", c, 1);
    }
}

/// 303 ソロのブレイク (`Hooks::arranged`): キック抜きのブレイクで 2 本目の 303 を鳴らし、カットオフを閉じた所から全開まで掃引する
/// (表ではキックが抜け、303 のレゾナンスとカットオフを大きく振って荒々しくする。ほかの役は雛形の `plays` が抜く。値は憶測)
fn arranged(b: &mut Builder, p: &Plan) {
    // 32 小節の山の継ぎ目の FX は半分だけ (控えめのジャンルの FX なしの境界 30〜40 %。値は憶測)
    crate::compose::parts::peaktime::thin_seams(b, p, 0.5);
    // 8 小節のセカンド・ブレイク (ドロップの直後のビルド) の 7 割は、ライザーを後半の 4 小節だけにする (ドロップ → セカンド・ブレイクの
    // 境界が毎回ライザーで埋まり、控えめの FX なしの境界 30〜40 % の下端だった。docs/genres/acid-techno.md 16 章。確率は憶測)
    let mut rng = Rng::new(p.seed, "acid-second-riser");
    for w in p.secs.windows(2) {
        let s = &w[1];
        if w[0].part != Part::Drop || s.part != Part::Build || s.bars != 8 || !rng.chance(0.7) {
            continue;
        }
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "riser") {
            t.clips
                .retain(|pl| pl.param.is_some() || pl.at != Pos::bar(s.at));
        }
        let r = crate::compose::riser(b, 4);
        b.put("riser", &r, s.at + 4, 1);
    }
    for s in p.secs.iter().filter(|s| s.part == Part::Break) {
        b.put("arp", p.kit.arp, s.at, s.bars);
        acid_sweep(b, "arp", s.at, s.bars, 400.0, 3200.0);
    }
}

/// ビルド: 2 本目の 303 を開いていく (`Hooks::build`)
fn build(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    b.put("arp", k.arp, a, n);
    acid_sweep(b, "arp", a, n, 400.0, 2600.0);
}

/// 主役の 303 の弾き方 (主題の clip にアクセント) と、セクションごとのカットオフの掃引 (`Hooks::mixed`)
fn mixed(b: &mut Builder, p: &Plan) {
    drop_line(b, p);
    // 303 ソロ・ブレイクは 303 だけ (表)。共通の伴奏が置く鍵盤の主題を外す
    for s in p.secs.iter().filter(|s| s.part == Part::Break) {
        crate::compose::parts::hard_techno::clear_notes(b, "keys", s.at, s.end());
    }
    // 音の無くなった鍵盤に残る定位の自動化も外す (トラックごと鳴らない。音源の重なりの検査 `melody_parts_per_genre`)
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "keys")
        && t.clips.iter().all(|c| c.param.is_some())
    {
        t.clips.clear();
    }
    let mut rng = Rng::new(p.seed, "acid-articulate");
    // ハモリ・ロールの clip は元の強さの型のまま
    let clips: Vec<String> = b
        .tracks
        .iter()
        .filter(|t| t.name == "lead")
        .flat_map(|t| t.clips.iter().filter(|c| c.param.is_none()))
        .map(|c| c.clip.clone())
        .filter(|c| !crate::compose::stats::is_harm(c) && !crate::compose::stats::is_roll(c))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    for c in clips {
        if let Some(seq) = b.clips.get_mut(&c).and_then(|x| x.notes.as_mut()) {
            acid::articulate(seq, &mut rng, 0.3);
        }
    }
    // 主役の 303 の掃引: ドロップで開き (最後のドロップは終わりの 8 小節で一気に)、ビルドで開いていき、谷は閉じる
    let last = p.secs.iter().rfind(|x| x.part == Part::Drop).map(|x| x.at);
    for s in &p.secs {
        let (a, n) = (s.at, s.bars);
        match s.part {
            Part::Drop | Part::Riff if Some(a) == last => {
                burst(b, "lead", a, n, (600.0, 1200.0), (2800.0, 3600.0));
                // 絞った区間は主題を -3 dB (終わりの 8 小節の頭で元の音量に)
                let k = n.saturating_sub(8);
                if k > 0
                    && let Some(v) = b.tracks.iter().find(|t| t.name == "lead").map(|t| t.volume)
                {
                    b.hold("lead", "volume", a, (v * HELD * 1000.0).round() / 1000.0);
                    b.hold("lead", "volume", a + k, v);
                }
            }
            Part::Drop | Part::Riff => acid_sweep(b, "lead", a, n, 500.0, 2200.0),
            Part::Build => acid_sweep(b, "lead", a, n, 350.0, 1800.0),
            _ => acid_hold(b, "lead", a, 450.0),
        }
        // 主役の 303 のパターン: ドロップの全体でゆっくり開く (最後のドロップは大きく)
        match s.part {
            Part::Drop if Some(a) == last => {
                burst(b, "acid_main", a, n, (400.0, 1200.0), (2400.0, 3200.0))
            }
            Part::Drop => acid_sweep(b, "acid_main", a, n, 350.0, 2400.0),
            _ => {}
        }
    }
}

/// ドロップの主役 (`Hooks::mixed`): ドロップの全小節に、曲ごとの 4 小節の 303 のパターン ([`main_line`]) を
/// 繰り返す (トラック `acid_main`)。主題 (`lead`・ハモリ・オクターブ上の `lead2`) は最後のドロップにだけ残し、
/// ほかのドロップからは外す。主題はビルド・ブレイクなどドロップ以外にも残る
fn drop_line(b: &mut Builder, p: &Plan) {
    let line = main_line(&mut Rng::new(p.seed, "acid-main"));
    let var = variation(&line);
    let clip = b.notes(MAIN_LINE, &line);
    let var = b.notes(MAIN_VAR, &var);
    let drops: Vec<&Sec> = p.secs.iter().filter(|s| s.part == Part::Drop).collect();
    let spans: Vec<(u32, u32)> = drops.iter().map(|s| (s.at, s.end())).collect();
    let in_drop = |bar: u32| spans.iter().any(|&(a, e)| (a..e).contains(&bar));
    // 主題 (と重ね) は最後のドロップだけ (ユーザーの仕様 2 では長い旋律をずっとは鳴らさない)。ほかのドロップ (ダブルドロップの前半も)
    // からは外す。3 本 (主題 + 主役 + 2 本目) になるのは最後のドロップの終わりの 8 小節だけ (仕様 5。2 本目の置き方は `drop`)。
    // 主題を最後のドロップの一部 (頭か終わりの 8 小節) に絞ると、共通の検査 `melody_quality` (主旋律の音数・弱起)・`mood_levels_keep_limits`・
    // `space_fx_targets` (ドロップの終わりのリバーブのスロー) に当たった (docs/genres/acid-techno.md 13.2)
    let climax = drops.last().map(|s| s.at..s.end());
    // オクターブ上の重ね (`lead2`。303 でない上モノ) は最後のドロップの終わりの 8 小節だけ (仕様 2 ではほとんど無い〜ときどき)
    let tail = drops
        .last()
        .map(|s| s.end().saturating_sub(8).max(s.at)..s.end());
    // ドロップは 303 + ドラムに削ぐ (ユーザーの仕様 2): ドローンのパッドはブレイク・ビルドで鳴らし、ドロップの頭で消す。
    // 単発のスタブ (山の頭の 1 発) は残す
    let sub = Rng::new(p.seed, "acid-sub").chance(SUB_SHARE);
    // 低域 (ユーザーの仕様 1): 基本は 303 + キックだけ (`bass` を外す)。サブベースを足す曲は下で置き直す
    for t in b.tracks.iter_mut() {
        let keep = match t.name.as_str() {
            "lead" => climax.clone(),
            "lead2" => tail.clone(),
            "pad" | "bass" => None,
            _ => continue,
        };
        t.clips.retain(|c| {
            let bar = c.at.bar;
            c.param.is_some() || !in_drop(bar) || keep.as_ref().is_some_and(|r| r.contains(&bar))
        });
    }
    // 主題を外したドロップの直後のビルド (構成の雛形のセカンド・ブレイク) の主旋律のロール (直前の主旋律の断片を詰めたもの) も外す
    // (鳴っていない主旋律の続きになる。煽るのは 2 本目の 303 とライザー。hard-techno のキック抜きと同じ。docs/genres/acid-techno.md 16 章)
    let last = drops.last().map(|s| s.at);
    let after: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|x| {
            x.part == Part::Build && drops.iter().any(|d| d.end() == x.at && Some(d.at) != last)
        })
        .map(|x| (x.at, x.end()))
        .collect();
    for t in &mut b.tracks {
        t.clips.retain(|c| {
            !crate::compose::stats::is_roll(&c.clip)
                || !after.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
    // ベースの無いドロップ (サブベースを足さない曲) の直後のビルドもベースを入れない (直前にベースの無いビルドはロールの間も
    // 鳴らさない。共通の編曲の決まり。hard-techno と同じ)
    if !sub {
        for &(a, e) in &after {
            crate::compose::parts::hard_techno::clear_notes(b, "bass", a, e);
        }
    }
    // サブベースの無い曲は主役の 303 の低音域を残す (ローカットを 90 → 45 Hz。キックとはサイドチェインで整理。仕様 1 の
    // 「303 の低音域とキックのテールで低域を成立させる」。値は憶測)
    if !sub
        && let Some(t) = b.tracks.iter_mut().find(|t| t.name == "acid_main")
        && let Some(FxSpec::Eq(q)) = t.fx.first_mut()
    {
        q.hp = MAIN_HP_LOW;
    }
    let drive = b
        .tracks
        .iter()
        .find(|t| t.name == "acid_main")
        .and_then(|t| {
            t.fx.iter().find_map(|f| match f {
                FxSpec::Drive(d) => Some(d.amount),
                _ => None,
            })
        })
        .unwrap_or(3.0);
    for s in drops {
        // 8 小節ごとに型と歪みを差し替える (ユーザーの仕様 3): 前の 8 小節は元の型、次の 8 小節はオクターブを入れ替えた型 + 歪みを強く
        for k in 0..(s.bars / 8).max(1) {
            let (at, bars) = (s.at + k * 8, s.bars.min(8));
            let alt = k % 2 == 1;
            b.place(
                "acid_main",
                Placement {
                    clip: if alt { var.clone() } else { clip.clone() },
                    at: Pos::bar(at),
                    loops: (bars / 4).max(1),
                    transpose: 0,
                    octave: p.lead_oct - 1,
                    follow: Follow::None,
                    param: None,
                    ahead: 0.0,
                },
            );
            b.hold(
                "acid_main",
                "fx.drive.amount",
                at,
                if alt { drive + DRIVE_UP } else { drive },
            );
        }
        if sub {
            // 低域を足す曲: キックの裏の主音のサブ (ローパス済みの `bass`)。8 分裏と「ン・タタ」の交互 (`bass_off16`。8 分裏だけの
            // `bass_off` では共通の検査 `bass_pattern_distribution` の「4 分間隔だけの小節 3 割以下」を越えた)
            b.put("bass", "bass_off16", s.at, s.bars);
        }
    }
}

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 10 章)。型の表は 控えめの土台 (`SPACE_CALM`)
const SPACE: SpaceDef = SpaceDef {
    at: &[(Part::Outro, 0.1)],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 2 回目「5. Acid Techno」の表のとおり。型は 1 つ)。32 小節のドロップは 16 + 16。各セクションの中身は
/// 以前の実装のまま (ドロップの主役の 303 のパターン、主題は最後のドロップだけ、2 本目の 303)。アウトロの「32 (2 割)」は共通の
/// 決まり (16 小節まで) で 16 だけ
const FORMS: &[FormTemplate] = &[FormTemplate {
    weight: 1.0,
    arc: Arc::Two,
    secs: &[
        FormSec {
            part: Part::Intro,
            name: "イントロ・ドライブ",
            bars: &[(16, 0.8), (32, 0.2)],
            energy: (3, 3),
            ..S
        },
        FormSec {
            part: Part::Verse,
            name: "アシッド・ビルド",
            bars: &[(32, 0.7), (16, 0.3)],
            energy: (4, 4),
            ..S
        },
        // キック抜き。暴れる 303 (主題の 303 と 2 本目) と FX。ブレイクの暗いドローンは以前の回答 (14 章の 2 で、ブレイクのドローンから
        // ドロップへの差は良いという評価) の中身として残す
        FormSec {
            part: Part::Break,
            name: "ブレイク (303 ソロ)",
            bars: &[(8, 0.6), (16, 0.4)],
            energy: (2, 3),
            plays: Some(&[Chords, Lead, Arp, Fx]),
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "ドロップ (303 全開)",
            bars: &[(32, 0.8), (16, 0.2)],
            energy: (5, 5),
            ..S
        },
        // キックを外し、303 とライザー (ビルドのロール・ライザー) で 4〜8 小節盛り上げる: ビルドからキックだけ抜く (hard-techno の
        // キック抜きと同じ形)
        FormSec {
            part: Part::Build,
            name: "セカンド・ブレイク (短)",
            bars: &[(8, 0.8), (4, 0.2)],
            energy: (3, 3),
            plays: Some(&[Bass, Hat, Clap, Chords, Lead, Arp, Fx]),
            gap: 0.1,
            gap_beats: &[(2, 1.0)],
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "クライマックス",
            bars: &[(32, 0.7), (16, 0.3)],
            energy: (5, 5),
            ..S
        },
        FormSec {
            part: Part::Outro,
            name: "アウトロ",
            bars: &[(16, 1.0)],
            energy: (2, 3),
            ..S
        },
    ],
}];
