//! ジャンル trap (EDM のトラップ) の値 (登録簿の項目。docs/genres/trap.md)
//!
//! 140〜150 BPM のハーフタイム。低域の主役は **キックと同じ拍で鳴って伸びる 808** (サインのサブを長い減衰で伸ばし、
//! 4 小節ごとの句末だけ違う高さへのタイ (`~`) でオクターブ上・5 度上へグライド、軽い歪みで倍音を足す)。ハットは 8 分の基本に、
//! ほぼ 1 小節おきのロール (16 分 3 連・32 分・32 分 3 連・8 分 3 連) を重ねる。ドロップは暗い短調のフックが小節の前半で短く
//! 呼びかけ、後半にブラスのスタブが答える (音数を少なく間を空ける)。本場の作り方との照合は docs/genres/trap.md 10 章。
//! 編曲は 4 つ打ちの `dance_section` で組み、future-bass の [`half_time`]・[`hat_rolls`] を借りてドロップ・ヴァースなどを
//! ハーフタイムにする (ビルドは 4 つ打ちのまま。セットアップ・イントロ・アウトロはキックを抜き、残したハットをハーフタイムに。issue #9)。

use super::{
    Arc, ArrangeDef, Backbeat, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill, Genre,
    GenreDef, GenreId, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo, Motion, OutroKind, Perc,
    ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley, VaryDef,
};
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::parts::future_bass::{HAT_BASES, half_time, hat_rolls};
use crate::compose::sound::{adsr, duck, fx, sidechain, synth};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, SectionKind};
use crate::synth::{DrumKind, DrumKit, EnvParams, ModDst, ModRoute, ModSrc, Preset, SynthParams};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("trap"),
    label: "Trap",
    blurb: "808 が低域を担う暗いハーフタイム (140〜150 BPM)\n・キックと一緒に鳴って伸び、句末で音程が滑る、歪ませた 808\n・3 拍目のクラップと、16 分・32 分・3 連が切り替わるハットのロール\n・短調の短いフックの呼びかけにブラスのスタブが答え、ドロップ前は無音",
    aliases: &["edm-trap"],
    genre: Some(Genre::Trap),
    group: super::Group::Bass,
    seed_salt: 27,
    // 145 前後 (ハーフタイムで 70〜75 に聞こえる)。future-bass・melodicdubstep・psytrance と重ねて繋がる
    bpm: (140.0, 150.0),
    family: Family::Dance,
    // 暗い短調が主 (フリギアの不穏さを 3 割)。制作の解説は短調・フリギア (・和声的短音階) で、ドリアは挙がらないので
    // 少しだけ (docs/genres/trap.md 10 章)。長調は 1 割未満。短調系の上限は tests/genre/trap.rs の LIMITS
    scales: &[
        (Scale::Minor, 0.6),
        (Scale::Phrygian, 0.3),
        (Scale::Dorian, 0.05),
        (Scale::Major, 0.05),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.25,
    themes: &[("night", 2.0), ("city", 2.0), ("cyber", 1.0)],
    feel_energy: 0.2,
    theme: melody::ThemeDef {
        style: &TR,
        mid: melody::CAD_HALF,
        end: melody::CAD_TONIC,
        qa: 0.3,
        line: melody::Line {
            arc: 0.5,
            gap_fill: 0.7,
        },
        // 半音下からのアプローチ・短 3 度のすり上げ (スケール外の装飾音。docs/melody_issues_plan.md M6-1)
        chroma: 0.35,
        ..melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::DropBreak,
        intro: (0.2, 0.55, 0.25),
        // ドロップ直前の全体の無音 (1〜2 拍) をほぼ毎回
        gap: 0.85,
        gap_fills: &[
            (GapFill::Snare, 0.5),
            (GapFill::Kick, 0.2),
            (GapFill::Swell, 0.3),
        ],
        long_swell: true,
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.4),
                (Arc::Three, 0.2),
                (Arc::Early, 0.2),
                (Arc::Rising, 0.2),
            ],
            verse16: 0.5,
            build16: 0.3,
            fake: 0.0,
            double: 0.3,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: false,
            break32: false,
            epic_bridge: false,
            quiet: 0.1,
            valleys: &[
                (Valley::Br8, 0.45),
                (Valley::Br16, 0.2),
                (Valley::Groove8, 0.25),
                (Valley::FakeBuild, 0.1),
            ],
        }),
        // イントロ・アウトロはドラムを抜く (雛形の `plays`。issue #9) ので、ドラムから始める型 (パッドが後半だけ) と
        // ドラムだけ残す型は使わない
        intros: &[
            (IntroKind::Standard, 0.3),
            (IntroKind::FilterOpen, 0.2),
            (IntroKind::Teaser, 0.2),
        ],
        // 元からハーフタイムなので、他ジャンル用のハーフタイムの終わり方は使わない
        outros: &[
            (OutroKind::Strip, 0.3),
            (OutroKind::FilterClose, 0.2),
            (OutroKind::Motif, 0.2),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // 4 つ打ちで組むときの長い音の型。ハーフタイムの区間は `rework` が 808 の型 (`tr808_*`) に差し替える
        // (セットアップのベースが次の頭の型を予告できるよう、組む段階は共通の表の名前)
        bass: &["bass_sus", "bass_dot4", "bass_wob"],
        sparse: &["bass_sus", "bass_wob"],
        dense: ("bass_dot4", "bass_wob"),
        // 4 小節版のアプローチは使わない (808 の型に差し替えるため)
        fill: 0.0,
        accent_scale: 0.8,
        // 区切りのフィル: ループを止めて最後の 2 拍のスネア [F1]。軽い型は推測 (docs/structure.md 3.16)
        fills: &[
            ("fill", 0.25),
            ("fill_cut", 0.75),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("stop", 0.4), ("332", 0.3), ("half332", 0.3)],
        // ハーフタイムは `half_time` が差し替える (刻みの変種は使わない)
        drums: None,
        setup_bass: "bass_sus",
        // ブラスの短いスタブ (間を空ける)
        chords: &["tr_stab", "tr_stab2", "tr_stab3"],
        arp: &["arp_up", "arp_updown"],
        perc: &["perc_dub", "perc_dub_trip"],
        intro_bass: &[("bass_dot4", 0.6), ("bass_sus", 0.4)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.7), ("slow", 0.3)],
        colors: &[("borrowed iv", 0.5), ("dorian IV", 0.5)],
        dim: 0.0,
        sus: 0.15,
        builds: &[
            ("tonic pedal", 0.25),
            ("drop loop", 0.12),
            ("short loop", 0.18),
            ("accel", 0.1),
            ("rising", 0.1),
            ("descending", 0.1),
            ("contrast", 0.1),
        ],
        inversion: None,
        hook_colors: 0.2,
        // 転調しない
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
        // 和音の停滞 (i–VI・i–iv、各和音 1〜2 小節)
        minor: &[
            ("1 | 1 | 6 | 6", "1 | 1 | 4 | 4"),
            ("1 | 6 | 1 | 6", "1 | 6 | 4 | 4"),
            ("1 | 4 | 1 | 4", "1 | 4 | 6 | 7"),
            ("1 | 1 | 6 | 7", "1 | 1 | 4 | 4"),
            ("6 | 6 | 1 | 1", "6 | 6 | 7 | 7"),
        ],
        major: &[
            ("6 | 6 | 4 | 4", "1 | 1 | 5 | 5"),
            ("1 | 1 | 4 | 4", "6 | 6 | 5 | 5"),
        ],
        // フリギア: 1 → ♭2 の往復 (不穏)
        phrygian: Some(&[
            ("1 | 1 | 2 | 2", "1 | 1 | 7 | 7"),
            ("1 | 2 | 1 | 2", "1 | 2 | 7 | 1"),
        ]),
        mixolydian: Some(&[
            ("1 | 1 | 7 | 7", "1 | 1 | 4 | 4"),
            ("1 | 7 | 4 | 1", "1 | 7 | 4 | 4"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        // 808 風 (ユーザーの決定)。キックの長い尾は `rework` で縮める (808 のサブベースが低域の主役)
        kit: DrumKit::Tr808,
        // 808 が定番。909 のスネア・ハットと、707 のハット (キックとクラップは 808 のまま。docs/genres/trap.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    None,
                    Some((DrumKit::House, 1.09)),
                    Some((DrumKit::House, 0.83)),
                    Some((DrumKit::House, 0.82)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    None,
                    Some((DrumKit::Tr707, 0.92)),
                    Some((DrumKit::Tr707, 0.94)),
                ],
            ),
        ],
        kick_tune: KickTune::Pick(&[-1.0, 0.0, 0.0, 1.0]),
        chimes: (10, 22.0, -4.0, 1.0, 0.35),
        // 乾いたリム / 高いリム / 高いタム
        percs: [
            Perc {
                kind: DrumKind::Rim,
                tune: Some(2.0),
                tone: Some(0.6),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(7.0),
                decay: Some(0.7),
                tone: Some(0.5),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(4.0),
                decay: Some(0.5),
                tone: Some(0.3),
            },
        ],
        chains: ChainDef {
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[Mo::Off],
            chord_echoes: &[Echo::Keep],
            pad_textures: &[Tex::Clean, Tex::Warm],
            textures: &[Tex::Clean, Tex::Warm],
        },
        filter_lfo: true,
        drum_mix: DrumMix {
            kick: 0.55,
            backbeat: Backbeat::Clap,
            hat_tone: 0.85,
            hat_vol: 0.34,
            hat_lp: 16000.0,
            ohat_vol: 0.12,
            notch: false,
        },
        swing: None,
        ghost: true,
        // 生のスネアを重ねた胴。ハット・タム・キックは 808 (合成) が型なので替えない (docs/sound_issues_plan.md「P8b」)
        live: &[DrumKind::Snare],
        // キット 808 の変種の相性: キック 2 とスネア 2 は、キックの尾にスネアが重なって peak が上がる (`drum_var_combos`。acid-house と同じ組)
        drum_clash: &[((0, 2), (2, 2))],
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (docs/node_graph.md 段 7)。部屋の返りと送りの倍率は、残響の比を前のトラックごとのリバーブに揃えた値
        share: Some(&crate::compose::sound::space::ShareDef {
            ret: (0.58, 0.7),
            scale: &[
                ("lead", 0.68, 1.0),
                ("pad", 0.8, 1.0),
                ("keys", 0.85, 1.0),
                ("vox", 1.0, 1.4),
            ],
            ..crate::compose::sound::space::ShareDef::STD
        }),
        tape: 0.2,
        last_note: (0.65, &[("vox", 0.4), ("snare", 0.35), ("lead", 0.25)]),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        // ビルドは主旋律の断片を詰める (アルペジオはドロップで鳴らす。ビルドに重ねるとドロップより密になる)
        build_arp: false,
        fall: true,
        bridge_arp: false,
        break_hat: false,
        build_lead: true,
        verse_tease: Tease::None,
        climax_shaker: false,
        intro_backbeat: true,
        lead_loops: false,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.0,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.5,
        rev_kick: 0.0,
        uplift: true,
        impact: (0.7, 0.3),
        downlift: true,
        chimes: (0.3, 0.3),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: Some(rework),
        verse: Some(verse),
        drop: Some(drop),
        mixed: Some(mixed),
        ..Hooks::NONE
    },
    space: Some(&SPACE),
    // 構成の雛形 (docs/genres/trap.md 14 章)
    form_templates: FORMS,
    // セットアップの後半に薄いパッド (回答 5 回目の注では、暗いパッドやベル・プラック、ハットのロールを小さく入れる。ユーザーの決定 1)
    setup: crate::compose::ending::SetupDef {
        pad: true,
        bass: false,
    },
    // セットアップは続くイントロの行に合わせる (4 つ打ちのキックと 808 を鳴らさず、パッドを頭から。型 2 はハーフタイムのハット。
    // issue #9、ユーザーの決定 2026-12-19)
    setup_follow: true,
    // ビルドの最後の 1 拍〜1 小節の無音 (ユーザーの決定 2)
    silence_max: 4,
    ..GenreDef::DEFAULT
};

/// ドロップのフック: 2 小節の掛け合い (コールアンドレスポンス。ユーザーの仕様 docs/genres/trap.md 11 章の 2)。1 小節目でリードが
/// 呼びかけ (休符で間を空けた 3〜5 音)、2 小節目は頭の 1 拍で着地して休み、ブラスのスタブ (`tr_stab*`) が残りで答える。
/// 輪郭は下がる形・波を多めに (暗い)
pub static TR: Style = Style {
    cells: &[
        "x-x-..x-..x-x-..",
        "x--x--x-..x-x-..",
        "x-.x.x-...x-x-..",
        "..x-x-.x..x-x-..",
        "x-x.x-....x-x-..",
        "x--x..x-x-......",
        "x.x.x-....x-x-..",
        ".x-x-x....x-x-..",
        "x--.x--.x-......",
        "..x--x-x..x-....",
        "x-x--x....x-x-..",
        "x---x-x...x-....",
    ],
    // 2 小節目 (答えの小節): 頭の 1 拍で着地して休む
    // (種類を多めに: 答えの小節は小節の半分を占めるので、同じ型ばかりだと 1 曲のリズムが単調になる。`melody_quality`)
    tails: &[
        "x---............",
        "x-..............",
        "x-x-............",
        "x--x............",
        "x.x-............",
        ".x--............",
        "..x-............",
        "x.x.x...........",
    ],
    ends: &[],
    notes: (3, 5),
    // 呼びかけは前半に寄るので、2 拍目の頭も強拍に (和音の音にする)
    strong: &[0, 4, 8],
    max_leap: 7,
    lo: -3,
    hi: 7,
    p_app: 0.1,
    p_skip: 0.2,
    p_repeat: 0.1,
    max_run: 2,
    mutate: 0.55,
    bars: 2,
    pickup: 0.55,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.35,
    contours: &[
        Contour::Descend,
        Contour::Wave,
        Contour::Arch,
        Contour::Valley,
    ],
    climax: (0.4, 0.75),
    // 2 小節の掛け合いを 4 つ (8 小節)。対比と句末を混ぜる (フックの反復だけにしない。リズムの種類を保つ)
    // (同じモチーフの反復は頭の 1 回だけ: 答えの小節が半分を占めるので、反復を増やすと 1 曲のリズムの種類が足りなくなる)
    forms: &[
        &[Same, Contrast, Fake, Tail],
        &[Same, Fake, Contrast, Tail],
        &[Same, Contrast, Contrast, Tail],
    ],
    figures: &[
        (Figure::Line, 0.4),
        (Figure::Repeat, 0.25),
        (Figure::Arp, 0.2),
        (Figure::Pedal, 0.15),
    ],
    p_oct: 0.15,
    leap_long: 0.25,
    step: 0.5,
    motions: &[
        (melody::Motion::Chord, 0.6),
        (melody::Motion::Penta, 0.2),
        (melody::Motion::Common, 0.2),
    ],
    motion: melody::Motion::Chord,
};

/// トラップのロール (1 小節。後半を 8 分 3 連・16 分 → 32 分・16 分 3 連 + 32 分 3 連)。future-bass の [`crate::compose::parts::future_bass::HAT_ROLLS`]
/// (偶数番目の小節) に加えて、残りの小節にも置く
const TRAP_ROLLS: &[(&str, &str)] = &[
    (
        "tr_roll_trip8",
        "x:8 x@60 x x@60 x:8t@80 x@70 x@75 x@85 x@75 x@90",
    ),
    (
        "tr_roll_stutter",
        "x:8 x@60 x x@60 x:16@70 x@60 x@75 x@65 x:32@60 x@65 x@70 x@75 x@80 x@85 x@90 x@100",
    ),
    (
        "tr_roll_32t",
        "x:8 x@60 x x@60 x x@60 x:16t@70 x@75 x@80 x:32t@65 x@70 x@75 x@85 x@90 x@100",
    ),
];

/// 足すロールの確率 (ふつう, 2 回目以降のドロップ)。2 回目以降のドロップはハットを細かくする (11 章の 3。値は憶測)
const MORE_ROLLS: (f64, f64) = (0.5, 0.9);

/// [`hat_rolls`] が置かなかったハーフタイムの区間の小節 (セクションの 3・5・7… 小節目) に確率 [`MORE_ROLLS`] で
/// [`TRAP_ROLLS`] を置く。展開直前のリズム変化・キメ・セクションの最後の小節には置かない。乱数は専用の系列
fn more_rolls(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "trap-roll");
    for &(name, text) in TRAP_ROLLS {
        b.notes(name, text);
    }
    let skip: Vec<u32> = b
        .tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .filter(|c| c.clip.starts_with("acc_"))
        .map(|c| c.at.bar)
        .collect();
    let bases: Vec<&str> = HAT_BASES.iter().map(|x| x.0).collect();
    for s in &p.secs {
        let prob = if later_drop(p, s) {
            MORE_ROLLS.1
        } else {
            MORE_ROLLS.0
        };
        for bar in (s.at + 2..s.end() - 1).step_by(2) {
            if skip.contains(&bar) || p.kime == Some(bar) || !rng.chance(prob) {
                continue;
            }
            let roll = rng.pick(TRAP_ROLLS).0;
            // ハーフタイムの区間 (基本のハットが HAT_BASES) だけが置き換わる
            b.replace_bar("hat", bar, roll, &bases);
        }
    }
}

/// ドロップの 808 (キックの型ごと): (キックの型, 通常の小節, 2 回目以降のドロップの通常の小節, スライドの小節)。
/// 808 はキックと同じ拍で鳴らし (キックとベースが 1 つのパート)、次の打点まで伸ばす (docs/genres/trap.md 10 章 [T3][T4][T5][T6])。
/// 2 回目以降のドロップは 2 打目をオクターブ上に跳ねさせる (打点は同じ。11 章の 3 の、808 の型を込み入らせる点、[T2] の
/// オクターブの跳ね)。スライドの小節は最後の 1〜2 拍で `{}` (行き先の度数) へ滑る
const DROP_808: &[(&str, &str, &str, &str)] = &[
    // キック 1 拍目・3 拍目の裏
    (
        "dub_kick",
        "1:2~ 1:8 1:4.",
        "1:2~ 1:8 8:4.",
        "1:2~ 1:8 1:8~ {}:4",
    ),
    // キック 1 拍目・4 拍目の裏
    (
        "dub_kick4",
        "1:2.~ 1:8 1:8",
        "1:2.~ 1:8 8:8",
        "1:2.~ {}:8 {}:8",
    ),
    // キック 1 拍目・2 拍目の裏
    (
        "tr_kick",
        "1:4. 1:2~ 1:8",
        "1:4. 8:2~ 8:8",
        "1:4. 1:4.~ {}:4",
    ),
    // キック 1 拍目・1 拍目の 4 つ目の 16 分・3 拍目の裏
    (
        "tr_kick2",
        "1:8. 1:4~ 1:8. 1:4.",
        "1:8. 8:4~ 8:8. 1:4.",
        "1:8. 1:4~ 1:8. 1:8~ {}:4",
    ),
];
/// ダブルタイムの小節 (キックは 4 つ打ち) の 808: 1・3 拍目のキックで打つ
const FOUR_808: (&str, &str, &str, &str) = ("four", "1:2 1:2", "1:2 1:2", "1:2 1:4~ {}:4");
/// スライドの行き先 (度数, clip の名前の接尾辞): オクターブ上 / 5 度上 (アタック・次への跳躍) / 下の 5 度 (4 度下へ
/// 落ちる。重さの着地。ユーザーの仕様 docs/genres/trap.md 11 章の 1)
const SLIDE_TO: &[((&str, &str), f64)] = &[
    (("8", "to8"), 0.4),
    (("5", "to5"), 0.25),
    (("5,", "dn5"), 0.35),
];
/// 句の途中 (4 小節の 2・3 小節目のどちらか) にもスライドを置く確率 (句ごと。句末だけに固定すると予測できすぎる。
/// 11 章の 1。値は憶測)
const SLIDE_MID: f64 = 0.35;
/// ヴァース・ブレイク (と、キックの型が読めないとき) の 808: 全音符で伸ばし、句末だけスライド
const CALM_808: (&str, &str, &str, &str) = ("hold", "1:1", "1:1", "1:2.~ {}:4");

/// ドロップ (譜面の種類がドロップ。リフを含み)
fn real_drop(s: &Sec) -> bool {
    s.kind() == SectionKind::Drop
}

/// 2 回目以降のドロップ ([`real_drop`] の 2 つ目から)
fn later_drop(p: &Plan, s: &Sec) -> bool {
    real_drop(s) && p.secs.iter().any(|x| real_drop(x) && x.at < s.at)
}

/// ハーフタイムの区間 (ドロップ・ヴァース・ブレイク・落ちサビ。4 つ打ちのまま残す区間以外) のベースを 808 にする。
/// ドロップはキックの型に合わせた型 ([`DROP_808`])、ダブルタイムの小節 (`double`) は [`FOUR_808`]、ほかは [`CALM_808`]。
/// 4 小節目 (句末) と、確率で句の途中の 1 小節はスライドで次へ渡す型。セットアップの直後のセクションは最初の 4 小節を
/// 組んだ型のまま (セットアップのベースが予告した型を頭で保つ。`setup_bass_leads_into_next`)。[`half_time`] の後に呼ぶ
/// (キックの型を読む)。乱数は専用の系列
fn bass_808(b: &mut Builder, p: &Plan, double: &[u32]) {
    let kick = b
        .tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .find_map(|c| DROP_808.iter().find(|d| d.0 == c.clip))
        .copied();
    let after_setup = p.secs.first().is_some_and(|s| s.part == Part::Setup);
    for (i, s) in p.secs.iter().enumerate().skip(1) {
        if matches!(
            s.part,
            Part::Build | Part::BMelo | Part::Setup | Part::Intro | Part::Outro
        ) {
            continue;
        }
        let drop = matches!(s.part, Part::Drop | Part::Riff);
        let later = later_drop(p, s);
        let from = if i == 1 && after_setup {
            s.at + 4
        } else {
            s.at
        };
        // 4 小節ごとの句末 (セクションの 4・8・12… 小節目) はスライドの型。句の途中 (2・3 小節目) にも確率で 1 回。
        // 行き先は 1 回ごと (乱数は句ごとの専用の系列)
        for ph in (s.at..s.end()).step_by(4) {
            let mut rng = Rng::new(p.seed, &format!("trap-slide{ph}"));
            let end = *rng.weighted(SLIDE_TO);
            let mid = rng
                .chance(SLIDE_MID)
                .then(|| (ph + 1 + rng.below(2) as u32, *rng.weighted(SLIDE_TO)));
            for bar in ph.max(from)..(ph + 4).min(s.end()) {
                let (k, main, main2, turn) = if double.contains(&bar) {
                    FOUR_808
                } else {
                    kick.filter(|_| drop).unwrap_or(CALM_808)
                };
                let to = match mid {
                    _ if bar - ph == 3 => Some(end),
                    Some((m, to)) if m == bar => Some(to),
                    _ => None,
                };
                let clip = match to {
                    Some((to, name)) => {
                        b.notes(&format!("tr808_{k}_{name}"), &turn.replace("{}", to))
                    }
                    None if later => b.notes(&format!("tr808_{k}_b"), main2),
                    None => b.notes(&format!("tr808_{k}"), main),
                };
                b.replace_bar("bass", bar, &clip, &["bass_sus", "bass_dot4", "bass_wob"]);
            }
        }
    }
}

/// ドロップの後半をダブルタイムにする確率 (最初のドロップ, 2 回目以降)。11 章の 4 (割合は回答でも分からないとされる。値は憶測)
const DOUBLE: (f64, f64) = (0.2, 0.6);

/// ダブルタイムにする小節: ドロップごとに確率 [`DOUBLE`] で、最後の 4 小節か (16 小節以上なら半々で) 最後の 8 小節。
/// 乱数はドロップごとの専用の系列
fn double_bars(p: &Plan) -> Vec<u32> {
    let mut v = vec![];
    for s in p.secs.iter().filter(|s| real_drop(s)) {
        let mut rng = Rng::new(p.seed, &format!("trap-double{}", s.at));
        let prob = if later_drop(p, s) { DOUBLE.1 } else { DOUBLE.0 };
        if s.bars < 8 || !rng.chance(prob) {
            continue;
        }
        let n = if s.bars >= 16 && rng.chance(0.5) {
            8
        } else {
            4
        };
        v.extend(s.end() - n..s.end());
    }
    v
}

/// ダブルタイムの小節 (`double`) のドラムを、ハーフタイムから 4 つ打ち・2 拍目と 4 拍目のクラップ・16 分のハット・裏の
/// オープンハットに戻す。展開直前のリズム変化 (`acc_*`) の小節は触らない (差し替え元の型だけを置き換える)。
/// ハットのロールの後に呼ぶ
fn double_time(b: &mut Builder, double: &[u32], kicks: &[&str]) {
    let hats: Vec<&str> = HAT_BASES
        .iter()
        .chain(crate::compose::parts::future_bass::HAT_ROLLS)
        .chain(TRAP_ROLLS)
        .map(|x| x.0)
        .collect();
    for &bar in double {
        for (track, to, from) in [
            ("kick", "four", kicks),
            ("kick_sc", "four", kicks),
            ("clap", "backbeat", &["on3"][..]),
            ("snare", "backbeat", &["on3"]),
            ("ohat", "offbeat", &["dub_ohat"]),
            ("hat", "sixteenths", &hats),
        ] {
            b.replace_bar(track, bar, to, from);
        }
    }
}

/// キックの減衰の倍率 (キット 808 の 120 Hz 未満 -20 dB まで 655 ms を短く。サブベースの頭と重なる時間を減らす)
const KICK_DECAY: f32 = 0.4;

/// 4 つ打ちで組んだ後 (`Hooks::rework`): キックの尾・ハーフタイム・ハットのロール (future-bass より密に)・808
fn rework(b: &mut Builder, p: &Plan) {
    // キット 808 の長い尾を縮める (サイドチェインの検出元のゴーストキックも同じ音)
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| t.name == "kick" || t.name == "kick_sc")
    {
        if let crate::score::Instrument::Drum(d) = &mut t.inst {
            d.decay = KICK_DECAY;
        }
    }
    const KICKS: &[&str] = &["dub_kick", "dub_kick4", "tr_kick", "tr_kick2"];
    half_time(b, p, KICKS, "trap-kick");
    let double = double_bars(p);
    bass_808(b, p, &double);
    hat_rolls(b, p, 0.9, "trap-hat");
    more_rolls(b, p);
    switch_rolls(b, p);
    double_time(b, &double, KICKS);
    break_snare(b, p);
    dark_intro(b, p);
}

/// 型 1 のダーク・イントロ ([`DARK_INTRO`]。表では不穏なパッドにベル / プラックの短いフレーズ): 後半にアルペジオ (ドロップと同じ型・
/// 音色。FM のプラック) を重ねる (ドラムと 808 を抜いたパッドだけの導入が 16〜24 小節続かないように。issue #9)
fn dark_intro(b: &mut Builder, p: &Plan) {
    for s in p
        .secs
        .iter()
        .filter(|s| s.tpl.is_some_and(|t| t.plays == Some(DARK_INTRO)))
    {
        let a = s.at + s.bars / 2;
        b.put("arp", p.kit.arp, a, s.end() - a);
    }
}

/// 型 2 のブレイク ([`BEAT_BREAK`]。表ではパッドとスネアのみ): 3 拍目のスネア (ハーフタイムのクラップの型) を足す
fn break_snare(b: &mut Builder, p: &Plan) {
    for s in p
        .secs
        .iter()
        .filter(|s| s.tpl.is_some_and(|t| t.name == BEAT_BREAK))
    {
        b.put("clap", "on3", s.at, s.bars);
    }
}

/// スイッチアップ (雛形の `half` の行 = 2 回目のドロップ) の前半: ハットのロールの型を変える。小節ごとに [`TRAP_ROLLS`] (8 分 3 連・
/// 16 分 → 32 分・32 分 3 連) を置き、1 回目のドロップ (偶数番目の小節に future-bass の型、残りに確率でトラップの型) と違う、
/// 毎小節ロールの刻みにする (構成の回答 5 回目ではハットの連打の型を変えるとある)。展開直前のリズム変化・キメ・
/// セクションの最後の小節は置かない。乱数は専用の系列
fn switch_rolls(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "trap-switch");
    let skip: Vec<u32> = b
        .tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .filter(|c| c.clip.starts_with("acc_"))
        .map(|c| c.at.bar)
        .collect();
    let from: Vec<&str> = HAT_BASES
        .iter()
        .chain(crate::compose::parts::future_bass::HAT_ROLLS)
        .chain(TRAP_ROLLS)
        .map(|x| x.0)
        .collect();
    for s in p.secs.iter().filter(|s| real_drop(s)) {
        let Some((_, mid, _)) = crate::compose::form::half_of(p, s) else {
            continue;
        };
        for bar in s.at..mid.min(s.end() - 1) {
            if skip.contains(&bar) || p.kime == Some(bar) {
                continue;
            }
            let roll = rng.pick(TRAP_ROLLS).0;
            b.replace_bar("hat", bar, roll, &from);
        }
    }
}

/// ヴァース (`Hooks::verse`): 暗いパッドを敷き、スタブは後半から (8 小節のヴァースは頭から)。閉じ気味
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 1500.0);
    let ca = if n > 8 { a + n / 2 } else { a };
    b.put("chords", p.kit.chords, ca, e - ca);
    b.hold("chords", "filter.cutoff", ca, 1800.0);
}

/// ドロップ (`Hooks::drop`): パッドを外し、ブラスのスタブを開いて、ベルのアルペジオを頭から重ねる
/// (ハーフタイムで薄くなる刻みを埋める。ビルドより密に。後半から足す案は共通の検査 `climax_alignment` に当たって
/// 見送った。docs/genres/trap.md 10.4)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, _cb: Option<u32>) {
    let (a, n) = (s.at, s.bars);
    let t = b.tracks.iter_mut().find(|t| t.name == "pad").unwrap();
    t.clips.retain(|c| c.param.is_some() || c.at.bar != a);
    // ブラスのスタブ: 4 小節の掛け合いの句は 3・4 小節目で答える型 (`<型>_c4`)、ほかは 2 小節の型
    let mut at = a;
    for ph in call4_bars(p, s) {
        b.put("chords", p.kit.chords, at, ph - at);
        let text = PATTERNS.iter().find(|x| x.0 == p.kit.chords).unwrap().1;
        let c = b.notes(
            &format!("{}_c4", p.kit.chords),
            &format!(".:1 .:1 {CALL4_ANSWER} {}", &text[".:1 ".len()..]),
        );
        b.put("chords", &c, ph, 4);
        at = ph + 4;
    }
    b.put("chords", p.kit.chords, at, s.end() - at);
    b.hold("chords", "filter.cutoff", a, 4000.0);
    b.put("arp", p.kit.arp, a, n);
    // リードのグライド: 4 小節の句の終わりの掛け合い (3・4 小節目) だけ。毎音にはかけない (音がぼやける)。
    // オートメーションは 4 小節の格子の頭に置く (`four_bar_grid`)。セクションの後は 0 に戻す
    let c = b.env(
        "trap_glide",
        &format!("0=0 8=0 8={LEAD_GLIDE} 16={LEAD_GLIDE}"),
        false,
    );
    for ph in (a..s.end()).step_by(4) {
        b.auto("lead", &c, ph, "glide");
    }
    b.hold("lead", "glide", s.end(), 0.0);
}

/// 句の終わりのリードのグライドの時間 (秒。[T5] の 50〜80 ms の中ほど)
const LEAD_GLIDE: f32 = 0.07;

/// 8 小節のフレーズの前半 4 小節を「呼びかけ 2 小節 → 答え 2 小節」の掛け合いにする確率 (ユーザーの回答 2 通目: 4 小節単位を
/// 2〜3 割混ぜる。前半だけなので 4 小節の句の 2.5 割。docs/genres/trap.md 13 章)
const CALL4: f64 = 0.5;

/// 4 小節の掛け合いの答えの 1 小節目 (句の 3 小節目) のスタブ: 1 拍目・2 拍目・その裏・4 拍目・その裏 (3 拍目のクラップは避ける)。
/// 2 小節目 (句の 4 小節目) は曲の 2 小節の型の 2 小節目 (2 拍目からの連打) で締める
const CALL4_ANSWER: &str = "[1 3 5]:8 .:8 [1 3 5]:8 [1 3 5]:8 .:4 [1 3 5]:8 [1 3 5]:8";

/// 4 小節の掛け合いにする句の頭の小節: ドロップの 8 小節のフレーズの前半ごとに確率 [`CALL4`]。句の 1・2 小節目は
/// リードの呼びかけ (2 小節のモチーフ: 呼びかけと着地) でスタブは休み、3・4 小節目はリードが休んでスタブが答える。後半は選ばない
/// (フレーズの末尾変化のモチーフを残す。後半も選ぶと 1 曲のリズムが偏る曲が出た: 共通の検査 `melody_quality` の最頻リズムの割合
/// 0.51)。乱数は句ごとの専用の系列
fn call4_bars(p: &Plan, s: &Sec) -> Vec<u32> {
    if !real_drop(s) {
        return vec![];
    }
    (s.at..s.end())
        .step_by(4)
        .filter(|&ph| {
            (ph - s.at).is_multiple_of(8)
                && ph + 4 <= s.end()
                && Rng::new(p.seed, &format!("trap-call4{ph}")).chance(CALL4)
        })
        .collect()
}

/// 4 小節の掛け合いの答えの 2 小節でリードが休む clip
const CALL4_REST: &str = "trap_call4_rest";

/// 2 回目以降のドロップのリードのカットオフの倍率 (ユーザーの回答 2 通目: フックは変えず、音色の明るさを変える。値は憶測)
const LATER_BRIGHT: f32 = 1.6;

/// 主旋律を置いた後 (`Hooks::mixed`): 4 小節の掛け合いの句の 3・4 小節目のリード (と重ねの `lead2`) を外す。2 回目以降のドロップは
/// リードのフィルタを開いて明るくし、ドロップの後で戻す (音色の揺らぎ `vary` の後の値から)
fn mixed(b: &mut Builder, p: &Plan) {
    // 外す配置は 2 小節の休符の clip に置き換える (配置の連なりを 4 小節の格子の上で切らない。共通の検査 `four_bar_grid`)
    let rest = b.notes(CALL4_REST, ".:1 .:1");
    for s in &p.secs {
        for ph in call4_bars(p, s) {
            for t in b
                .tracks
                .iter_mut()
                .filter(|t| t.name == "lead" || t.name == "lead2")
            {
                for c in t.clips.iter_mut() {
                    if c.param.is_none() && (ph + 2..ph + 4).contains(&c.at.bar) {
                        c.clip = rest.clone();
                    }
                }
            }
        }
    }
    let Some(base) = b
        .tracks
        .iter()
        .find(|t| t.name == "lead")
        .and_then(|t| match &t.inst {
            crate::score::Instrument::Synth(x) => Some(x.filter.cutoff),
            _ => None,
        })
    else {
        return;
    };
    let later: Vec<&Sec> = p.secs.iter().filter(|s| later_drop(p, s)).collect();
    for s in &later {
        b.hold("lead", "filter.cutoff", s.at, base * LATER_BRIGHT);
        // 続けて 2 回目以降のドロップ (ダブルドロップ) なら戻さない
        if !later.iter().any(|x| x.at == s.end()) {
            b.hold("lead", "filter.cutoff", s.end(), base);
        }
    }
}

/// 808 の候補: (重み, 音量, 歪み (amount, mix, 後段のローパス Hz), 変え方)。先頭が定番。どれも 808 の範囲で、サインとグライド
/// 90 ms は共通 (docs/genres/trap.md 18 章)
type Bass = (f64, f32, (f32, f32, f32), fn(&mut SynthParams));
const BASSES: &[Bass] = &[
    // 軽い歪み・長い
    (0.4, 0.22, (2.2, 0.45, 2500.0), |_| {}),
    // クリーン: ほぼサインのまま
    (0.2, 0.278, (1.2, 0.2, 2500.0), |_| {}),
    // 強い歪み: 倍音が多く、小さいスピーカーでも聞こえる
    (0.2, 0.167, (4.0, 0.6, 3000.0), |_| {}),
    // パンチ: 頭を 1 オクターブ上から落とし、早めに引く
    (0.2, 0.263, (2.2, 0.45, 2500.0), |s| {
        adsr(s, 0.003, 0.8, 0.35, 0.22);
        s.env2.decay = 0.03;
        for m in &mut s.mods {
            m.depth = 12.0;
        }
    }),
];

/// 音程のあるパートのトラック (`Hooks::tracks`)
fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut alt = Rng::new(p.seed, "preset:trap");
    let lo = p.lead_oct;
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.75,
            mix: mix,
            predelay: 20.0,
            lowcut: 300.0,
            highcut: 8000.0
        })
    };

    let ws: Vec<(usize, f64)> = BASSES.iter().enumerate().map(|(i, c)| (i, c.0)).collect();
    let (_, bass_vol, (amount, mix, lp), shape) = *crate::compose::sound::timbre(
        "bass",
        BASSES,
        *Rng::new(p.seed, "preset:trap:bass").weighted(&ws),
        |c| c.1,
    );

    // 808: サインのサブを長い減衰で伸ばし (持続 0.45 まで落ちて残る)、違う高さへのタイでグライド (90 ms)。
    // 頭で 2 半音上から落とす (808 の「ドン」)。軽い歪みで倍音を足し (小さいスピーカーでも音程が聞こえる)、
    // 上を 2.5 kHz で丸める。キックとは同じ拍で鳴るので、サイドチェインは浅く
    b.track(
        "bass",
        synth(Some(Preset::SubBass), |s| {
            adsr(s, 0.003, 1.3, 0.45, 0.22);
            s.glide = 0.09;
            s.filter.cutoff = 1200.0;
            s.env2 = EnvParams {
                attack: 0.001,
                decay: 0.035,
                sustain: 0.0,
                release: 0.03,
            };
            s.mods.push(ModRoute {
                src: ModSrc::Env2,
                dst: ModDst::Pitch,
                depth: 2.0,
            });
            shape(s);
        }),
        bass_vol,
        0.0,
        vec![
            fx!(Eq { hp: 28.0 }),
            fx!(Drive {
                amount: amount,
                mix: mix
            }),
            fx!(Eq { lp: lp }),
            sidechain(4.0, 8.0, 1.0, 140.0),
        ],
        (Follow::Root, -2),
    );

    // パッド (ヴァース・ブレイク): 暗く広い
    b.track(
        "pad",
        synth(Some(Preset::DarkPad), |s| s.filter.cutoff = 2000.0),
        0.12,
        0.0,
        vec![
            fx!(Eq {
                hp: 220.0,
                low: -3.0,
                low_freq: 250.0
            }),
            hall(0.3),
            duck("kick", 0.6, 1.0),
            fx!(Width { amount: 1.8 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ブレイク): ガラスのパッド / 掃引するパッドを 1 オクターブ上で薄く (曲ごと。専用の乱数)
    let pad2 = *Rng::new(p.seed, "preset:trap:pad2").pick(&[Preset::GlassPad, Preset::SweepPad]);
    b.track(
        "pad2",
        synth(Some(pad2), |s| s.filter.cutoff = 3500.0),
        0.05,
        0.1,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -3.0,
                high_freq: 7000.0
            }),
            duck("kick", 0.4, 2.0),
            fx!(Width { amount: 1.8 }),
        ],
        (Follow::ChordNear, 1),
    );

    // ブラスのスタブ (ドロップの和音。短く間を空ける): 2 種のブラスから曲ごと
    let brass =
        *Rng::new(p.seed, "preset:trap:brass").pick(&[Preset::EuroBrass, Preset::SynthBrass]);
    b.track(
        "chords",
        synth(Some(brass), |s| {
            adsr(s, 0.008, 0.25, 0.3, 0.12);
            s.spread = 0.9;
        }),
        0.13,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -1.5,
                mid2_freq: 3000.0,
                high: 3.0,
                high_freq: 7000.0
            }),
            sidechain(6.0, 6.0, 1.0, 160.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.25,
                mix: 0.12,
                lowcut: 500.0
            }),
            hall(0.26),
            fx!(Width { amount: 1.8 }),
        ],
        (Follow::Chord, 0),
    );

    // アルペジオ (ドロップ): ベル寄りの FM のプラック、左右に振る
    b.track(
        "arp",
        synth(Some(Preset::TechnoFmPluck), |s| {
            adsr(s, 0.001, 0.18, 0.0, 0.1);
            s.voices = 4;
        }),
        0.08,
        0.0,
        vec![
            fx!(Eq { hp: 400.0 }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.6
            }),
            sidechain(6.0, 4.0, 2.0, 140.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.22,
                lowcut: 400.0
            }),
        ],
        (Follow::Chord, 0),
    );

    // リード (フック): ブラス / ベル / デチューンした saw (曲ごと)。頭で音程を上から落とす「ザップ」。
    // モノ (1 声): 続けて弾く音の間をグライドで滑らせる (グライドの時間は `drop` が句末の小節だけ入れる。ユーザーの仕様
    // docs/genres/trap.md 11 章の 5)。モノなのでハモリは付かない (共通の `harmonize` はボイス 1 のリードを和音にしない)
    let (lead_p, lead_g) = *crate::compose::sound::pick_timbre(
        &mut alt,
        "lead",
        &[
            (Preset::SynthBrass, 0.9),
            (Preset::FmBell, 0.76),
            (Preset::DubLead, 1.0),
        ],
    );
    b.track(
        "lead",
        synth(Some(lead_p), |s| {
            s.voices = 1;
            adsr(s, 0.004, 0.3, 0.5, 0.18);
            s.env2 = EnvParams {
                attack: 0.001,
                decay: 0.04,
                sustain: 0.0,
                release: 0.04,
            };
            s.mods.push(ModRoute {
                src: ModSrc::Env2,
                dst: ModDst::Pitch,
                depth: 2.0,
            });
        }),
        0.2 * lead_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 300.0,
                mid: 2.0,
                mid_freq: 2200.0,
                high: 2.0,
                high_freq: 7000.0
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.2,
                lowcut: 500.0
            }),
            hall(0.26),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): 細いプラックを薄く
    b.track(
        "lead2",
        synth(Some(Preset::Pluck), |s| {
            adsr(s, 0.002, 0.2, 0.15, 0.14);
            s.voices = 3;
        }),
        0.25,
        0.2,
        vec![
            fx!(Eq {
                hp: 700.0,
                high: -3.0,
                high_freq: 8000.0
            }),
            sidechain(6.0, 4.0, 2.0, 150.0),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの和音・主題の予告): ベルの鍵盤 / FM の鍵盤 (曲ごと。専用の乱数)
    let keys = *Rng::new(p.seed, "preset:trap:keys").pick(&[Preset::DubBellKeys, Preset::FmEpiano]);
    b.track(
        "keys",
        synth(Some(keys), |s| {
            adsr(s, 0.002, 0.9, 0.2, 0.35);
        }),
        0.3,
        -0.1,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: 2.0,
                mid2_freq: 2500.0
            }),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.18,
                lowcut: 400.0,
                pingpong: false
            }),
            hall(0.28),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::None, lo),
    );

    // ロングトーン (ビルド): ストリングスのパッド / 暗いパッド (曲ごと。専用の乱数)
    let vox = *Rng::new(p.seed, "preset:trap:vox").pick(&[Preset::StringPad, Preset::DarkPad]);
    b.track(
        "vox",
        synth(Some(vox), |s| {
            adsr(s, 0.15, 0.6, 0.8, 0.5);
            s.voices = 4;
        }),
        0.13,
        0.0,
        vec![
            fx!(Eq { hp: 320.0 }),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.2,
                lowcut: 400.0
            }),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::None, lo),
    );

    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

/// 808 (follow: root)・スタブ (follow: chord)・キックの型。808 の `~` は違う高さへのタイ (モノのグライドで滑る)
const PATTERNS: &[(&str, &str)] = &[
    // ブラスのスタブ (2 小節。1 小節目はリードの呼びかけの間は休み、2 小節目の 2 拍目からリードの着地に答えて連打して締める。
    // 3 拍目のクラップは避ける): 2 拍目・その裏・3 拍目の裏・4 拍目・その裏 / 2 拍目・2 拍目の 4 つ目の 16 分・3 拍目の裏・
    // 4 拍目・その裏 / 2 拍目の裏・3 拍目の裏・4 拍目・その 16 分後・4 拍目の裏
    (
        "tr_stab",
        ".:1 .:4 [1 3 5]:8 [1 3 5]:8 .:8 [1 3 5]:8 [1 3 5]:8 [1 3 5]:8",
    ),
    (
        "tr_stab2",
        ".:1 .:4 [1 3 5]:8. [1 3 5]:8. [1 3 5]:8 [1 3 5]:8 [1 3 5]:8",
    ),
    (
        "tr_stab3",
        ".:1 .:4. [1 3 5]:8 .:8 [1 3 5]:8 [1 3 5]:16 [1 3 5]:16 [1 3 5]:8",
    ),
    // ハーフタイムのキック: 1 拍目 + 2 拍目の裏 / 1 拍目 + 1 拍目の 4 つ目の 16 分 + 3 拍目の裏
    ("tr_kick", "x:16 . . . . . x@80 . . . . . . . . ."),
    ("tr_kick2", "x:16 . . x@75 . . . . . . x@85 . . . . ."),
];

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章): FX なしの境界が入れる前から 30% を下回るので
/// 空いている境界には足さず (`at` は空)、既存の短いリバースシンバルの置き換え (`swap`) とリバーブのスローだけ。型の表は控えめの土台
const SPACE: SpaceDef = SpaceDef {
    at: &[],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Half, Role, Role::*};

/// 型 1 のダーク・イントロ: 不穏なパッド・ベル / プラックの短いフレーズ・薄い FX (表。ドラムと 808 を抜く。issue #9)
const DARK_INTRO: &[Role] = &[Chords, Lead, Arp, Fx];
/// 型 2 のイントロ: 不穏なループ (パッド / プラック) + 薄いハット (表。キックと 808 を抜き、ハットはハーフタイム)
const LOOP_INTRO: &[Role] = &[Hat, Chords, Lead, Arp, Fx];
/// 型 1 のアウトロ: ドラムを抜き、808 とパッドの残響で終わる (表)
const OUTRO_808: &[Role] = &[Bass, Chords, Fx];
/// 型 2 のアウトロ: ドラムを引き、ループ (808・パッド・プラック) のみに (表)
const OUTRO_LOOP: &[Role] = &[Bass, Chords, Lead, Arp, Fx];

const S: FormSec = FormSec::DEFAULT;

/// 型 2 のブレイクの呼び名 (スネアを足す。[`break_snare`])
const BEAT_BREAK: &str = "ブレイク (ベース抜き)";

/// ビルドの最後の 1 拍〜1 小節の無音 (拍と重み。重みは憶測)
const STOP: &[(u8, f64)] = &[(4, 0.4), (2, 0.3), (1, 0.3)];

/// 構成の雛形 (構成の回答 5 回目「2. Trap」の表。docs/genres/trap.md 14 章)。型 1・型 2 の割合 (約 75 / 25 %)。
/// イントロ・アウトロは表のとおり 4 つ打ちをやめ、`plays` でドラム (型 2 のイントロはキック) を抜く (issue #9、ユーザーの決定
/// 2026-12-19。セットアップも続く行に合わせる `setup_follow`)
const FORMS: &[FormTemplate] = &[
    // 型 1: EDM Trap / ハイブリッド型 (約 75 %)
    FormTemplate {
        weight: 0.75,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "ダーク・イントロ",
                bars: &[(8, 0.6), (16, 0.4)],
                energy: (2, 2),
                plays: Some(DARK_INTRO),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルドアップ",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (4, 4),
                gap: 1.0,
                gap_beats: STOP,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "ドロップ 1 (808 & リード)",
                bars: &[(16, 0.8), (32, 0.2)],
                energy: (5, 5),
                ..S
            },
            // リードを抜き、薄いドラム + パッド + ベース (ハーフタイムのヴァース)
            FormSec {
                part: Part::Verse,
                name: "ブレイク (ヴァース)",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 3),
                plays: Some(&[Kick, Bass, Hat, Clap, Chords, Fx]),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルドアップ 2",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (4, 4),
                gap: 1.0,
                gap_beats: STOP,
                ..S
            },
            // スイッチアップ: 前半はハットのロールの型を変える (`switch_rolls`)。後半は今の 2 回目以降のドロップ (終盤のダブルタイム)
            FormSec {
                part: Part::Drop,
                name: "ドロップ 2 (スイッチアップ)",
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (5, 5),
                half: Some(Half { plays: None }),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(8, 0.8), (16, 0.2)],
                energy: (2, 2),
                plays: Some(OUTRO_808),
                ..S
            },
        ],
    },
    // 型 2: ビートテープ / ヒップホップ寄り (約 25 %)。ビルドも派手なドロップも置かず、808 とハットの抜き差しでループする
    FormTemplate {
        weight: 0.25,
        arc: Arc::Rising,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (2, 3),
                plays: Some(LOOP_INTRO),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ヴァース (ビート・イン)",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (4, 4),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "フック",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (5, 5),
                ..S
            },
            // 表どおり 808 を抜き、パッドとスネアのみ(ユーザーの決定 2026-12-17): 鍵盤 (主題の倍の音価) を抜き、ハーフタイムの
            // スネアを足す (`break_snare`)。変わり目の FX は残す
            FormSec {
                part: Part::Break,
                name: BEAT_BREAK,
                bars: &[(8, 0.7), (4, 0.2)],
                energy: (2, 2),
                plays: Some(&[Clap, Chords, Fx]),
                ..S
            },
            // 「ヴァース 2 → フック 2」(32 小節) は 16 + 16 の 2 行に
            FormSec {
                part: Part::Verse,
                name: "ヴァース 2",
                bars: &[(16, 1.0)],
                energy: (4, 4),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "フック 2",
                bars: &[(16, 1.0)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(8, 0.8), (16, 0.2)],
                energy: (2, 2),
                plays: Some(OUTRO_LOOP),
                ..S
            },
        ],
    },
];
