//! ジャンル future-bass (フューチャーベース) の値 (登録簿の項目。docs/genres/future-bass.md)
//!
//! 140〜152 BPM のハーフタイム (kawaii future bass の作り)。ドロップの主役は **4+4+3+3+2 で刻むスーパーソーの和音** (7 度・9 度の
//! 明るい和音を [`MAIN_CHOP`] の型で刻み、上の音が主旋律 ([`melody_tops`])。サブベースも同じ打点。どちらも (主旋律も) 鳴る長さは
//! 16 分 1 つに切る ([`cut_16th`])。キックでは沈めない)。主旋律はその上のトップノートのフック
//! (頭のピッチが上がるリード)。編曲は 4 つ打ちの `dance_section` で組み、[`half_time`] がドロップ・ヴァースなど
//! (ビルド以外。セットアップ・イントロ・アウトロはキックとベースを抜き、残したハット・クラップをハーフタイムに。issue #7) を
//! ハーフタイム (キック 1 拍目、スネア 3 拍目) に差し替える。future-bass のドラムはユーザーの仕様 (docs/genres/future-bass.md 12・13 章) に合わせ、キックは 1 拍目 +
//! 主旋律の発音に合わせて小節ごとに ([`kick_steps`]。区切りに連打)、ハットは刻みと休符の型 ([`FB_HATS`]・[`FB_HAT_ROLLS`])、
//! 3 拍目にスネアを重ねる ([`FB_SNARES`])。ハーフタイムとハットのロール ([`HAT_BASES`]・[`HAT_ROLLS`]) は
//! trap が借りる共通の部品 (`super::future_bass::{half_time, hat_rolls}`。ハットの 2 つの表はいまは trap だけが使う)。

use super::{
    Arc, ArrangeDef, Backbeat, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill, Genre,
    GenreDef, GenreId, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo, Motion, OutroKind, Perc,
    ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley, VaryDef,
};
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::parts::fm::{fm, fm_marimba_cut};
use crate::compose::parts::future_bass::{four_floor_part, half_time, hat_rolls_from};
use crate::compose::parts::growl;
use crate::compose::parts::piano;
use crate::compose::parts::vocal_chop::vocal_chop;
use crate::compose::sound::cut::open;
use crate::compose::sound::{adsr, duck, fx, sidechain, synth};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Part, Plan, REST, Rng, Sec, stats};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Instrument, NoteSeq, Pos, Token};
use crate::synth::{
    DrumKind, DrumKit, EnvParams, FilterMode, LfoParams, LfoWave, ModDst, ModRoute, ModSrc, Preset,
    SynthParams, Wave,
};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("future-bass"),
    label: "Future Bass",
    blurb: "うねる和音が主役の明るいベースミュージック (140〜152 BPM)\n・ドロップは、4+4+3+3+2 (16 分の 0・4・8・11・14) で刻むスーパーソーの 7 度・9 度の和音。和音の上の音が主旋律 (サブも同じリズム)\n・ハーフタイム (スネアは 3 拍目) に裏拍で跳ねるキック、区切りでキックの連打\n・細かい刻みと休符が交互のハット。和音とベースは止める所を作り、キックとスネアで沈む",
    aliases: &["futurebass"],
    genre: Some(Genre::FutureBass),
    group: super::Group::Bass,
    seed_salt: 23,
    // 146 前後 (ハーフタイムで 70〜76 に聞こえる)。melodicdubstep・psytrance・chiptune と重ねて繋がる
    bpm: (140.0, 152.0),
    family: Family::Dance,
    // 長調が主 (明るい)。短調系は 4 割 (うち 1 割はドリア。回答 7: docs/genres/future-bass.md 17 章。ドリアの vi° は
    // `harmony::no_dim` が IV に置き換える)、リディアの浮遊感を少し。短調系の上限は tests/genre/future_bass.rs の LIMITS
    scales: &[
        (Scale::Major, 0.5),
        (Scale::Minor, 0.3),
        (Scale::Dorian, 0.1),
        (Scale::Lydian, 0.1),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 1.2,
    themes: &[("festival", 1.5), ("city", 1.5), ("sky", 2.0)],
    feel_energy: 0.3,
    theme: melody::ThemeDef {
        style: &FB,
        mid: melody::CAD_HALF,
        end: melody::CAD_TONIC,
        qa: 0.3,
        line: melody::Line {
            arc: 0.7,
            gap_fill: 0.8,
        },
        stair: 0.85,
        // 資料の「6〜7 小節目」(0.625, 0.875) だけでは頂点が 5〜7 小節目に 9 割集まったので、旋律が主役のジャンルと同じ候補 (docs/bar_head_contour.md)
        climaxes: &[(0.5, 0.85), (0.5, 0.85), (0.25, 0.5)],
        // 反復の単位を原型の形のまま写す (docs/melody_issues_plan.md M1)
        keep_shape: 0.8,
        // 2 回目以降のドロップの後半 4 小節を、食いか応答で変える (docs/melody_issues_plan.md M5)
        drop_vary: &[
            (crate::compose::melody::DropVary::Keep, 0.2),
            (crate::compose::melody::DropVary::Push, 0.4),
            (crate::compose::melody::DropVary::Answer, 0.4),
        ],
        // 主題の後半の展開 (docs/melody_issues_plan.md M4)。持ち上げ・応答は高さだけ変え、主な型 4+4+3+3+2 のリズムは変えない
        second: &[
            (crate::compose::melody::Second::Lift, 0.3),
            (crate::compose::melody::Second::Answer, 0.25),
            (crate::compose::melody::Second::Both, 0.45),
        ],
        // 強拍・長い音の 9 度・6 度 (M6。和音の add9・6 の響きを上の音で鳴らす)。sus4 → 3 度は音を割ってリズムの型が
        // 変わる (`future_bass_main_rhythm`) ので使わない
        color: 0.35,
        color_sus: false,
        ..melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::DropBreak,
        intro: (0.2, 0.55, 0.25),
        // ドロップ直前の無音 (1〜2 拍) を多めに
        gap: 0.6,
        gap_fills: &[
            (GapFill::Snare, 0.4),
            (GapFill::Kick, 0.2),
            (GapFill::Swell, 0.4),
        ],
        long_swell: true,
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.35),
                (Arc::Three, 0.2),
                (Arc::Early, 0.2),
                (Arc::Rising, 0.25),
            ],
            verse16: 0.5,
            build16: 0.1,
            fake: 0.0,
            double: 0.25,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: false,
            break32: false,
            epic_bridge: false,
            quiet: 0.15,
            valleys: &[
                (Valley::Br8, 0.4),
                (Valley::Br16, 0.25),
                (Valley::Groove8, 0.2),
                (Valley::FakeBuild, 0.15),
            ],
        }),
        // イントロ・アウトロはドラムを抜く (雛形の `plays`。issue #7) ので、ドラムから始める型 (パッドが後半だけ) と
        // ドラムだけ残す型 (抜くと無音) は使わない
        intros: &[
            (IntroKind::Standard, 0.3),
            (IntroKind::FilterOpen, 0.25),
            (IntroKind::Teaser, 0.2),
        ],
        // 元からハーフタイムなので、他ジャンル用のハーフタイムの終わり方は使わない
        outros: &[
            (OutroKind::Strip, 0.25),
            (OutroKind::FilterClose, 0.25),
            (OutroKind::Motif, 0.15),
            (OutroKind::Ambient, 0.15),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // サブ: 和音と同じ長い音 (付点 4 分の 3+3+2・トレシージョ・付点 8 分・2 分 + 4 拍目)
        bass: &[
            "bass_dot4",
            "bass_dot4",
            "bass_tresillo",
            "bass_dot8",
            "bass_wob",
        ],
        sparse: &["bass_dot4", "bass_wob"],
        dense: ("bass_dot8", "bass_tresillo"),
        fill: 0.3,
        accent_scale: 0.8,
        // 区切りのフィル: ループを止めて最後の 2 拍のスネア (トラップの型 [F1])。軽い型は推測 (docs/structure.md 3.16)
        fills: &[
            ("fill", 0.35),
            ("fill_cut", 0.65),
            ("fill_1", 0.4),
            ("fill_332", 0.3),
        ],
        accents: &[("stop", 0.35), ("332", 0.35), ("half332", 0.3)],
        // ハーフタイムは `half_time` が差し替える (刻みの変種は使わない)
        drums: None,
        setup_bass: "bass_sus",
        // スーパーソーの和音: 長く伸ばしてステップ型 LFO で刻む / 3+3+2 / 2 拍目の裏の押し。9 度入りは
        // 短 9 度になる和音の区間で `*7` に差し替える (`deephouse::safe_ninths`)
        chords: &["fb_hold", "fb_332", "fb_push"],
        arp: &["arp_up", "arp_updown"],
        // 16 分の裏に散らす (docs/genres/future-bass.md 13 章)
        perc: &["fb_perc", "fb_perc2"],
        intro_bass: &[("bass_dot4", 1.0)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("slow", 0.4)],
        colors: &[
            ("borrowed iv", 0.3),
            ("borrowed bVI-bVII", 0.25),
            ("secondary dominant", 0.25),
            ("dorian IV", 0.2),
        ],
        dim: 0.05,
        sus: 0.4,
        // (リディアの 4 は減三和音になるので subdominant hold は使わない。hold はロングトーンが同じ音に留まる)
        builds: &[
            ("rising", 0.2),
            ("drop loop", 0.25),
            ("tonic pedal", 0.1),
            ("short loop", 0.15),
            ("accel", 0.1),
            ("descending", 0.1),
            ("contrast", 0.1),
        ],
        inversion: None,
        hook_colors: 0.4,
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
        // 短調: VI–VII–i (作例の 6–7–1)・i7–VI–III–VII・VI–iv7–i–VII
        minor: &[
            ("6 | 7 | 1(7) | 1(7)", "6 | 7 | 1(7) | 7"),
            ("1(7) | 6 | 3 | 7", "1(7) | 6 | 7 | 7"),
            ("6 | 4(7) | 1(7) | 7", "6 | 4(7) | 7 | 1(7)"),
        ],
        // 長調: IVmaj7–V–iii7–vi7 (王道)・Imaj7–V–vi7–IVmaj7・vi7–IVmaj7–I–V
        major: &[
            ("4(7) | 5 | 3(7) | 6(7)", "4(7) | 5 | 6(7) | 6(7)"),
            ("1(7) | 5 | 6(7) | 4(7)", "1(7) | 5 | 4(7) | 4(7)"),
            ("6(7) | 4(7) | 1(7) | 5", "6(7) | 4(7) | 5 | 1(7)"),
            ("4(7) | 5 | 6(7) | 1(7)", "4(7) | 5 | 4(7) 5 | 1(7)"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        // 808 風 (ユーザーの決定。ハーフタイムのクラップ・スネアとハットのロールが主役)
        kit: DrumKit::Tr808,
        // 定番 (808) のほかは、今あるキットの一部の部品に替える (docs/genres/future-bass.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    None,
                    Some((DrumKit::House, 1.1)),
                    Some((DrumKit::House, 0.84)),
                    Some((DrumKit::House, 0.82)),
                ],
            ),
        ],
        kick_tune: KickTune::Pick(&[-1.0, 0.0, 0.0, 1.0]),
        // きらきらした鈴 (ビルド・ブレイクの頭)
        chimes: (10, 22.0, -4.0, 1.0, 0.35),
        // 仕様のスナップ・木・金属をキットの音で代用 (docs/genres/future-bass.md 13 章): 短く高いクラップ (指パッチン) /
        // 高いリム (ウッドブロック) / 短いカウベル (金属)
        percs: [
            Perc {
                kind: DrumKind::Clap,
                kit: true,
                tune: Some(5.0),
                decay: Some(0.35),
                tone: Some(0.6),
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(5.0),
                decay: Some(0.8),
                tone: Some(0.4),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Cowbell,
                decay: Some(0.4),
                ..Perc::NONE
            },
        ],
        chains: ChainDef {
            // 主旋律・和音はジャンルで組んだまま (和音の揺れはステップ型 LFO が担う。揺れ物は重ねない)
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[Mo::Off],
            chord_echoes: &[Echo::Keep],
            pad_textures: &[Tex::Clean, Tex::Warm],
            textures: &[Tex::Clean, Tex::Warm],
        },
        filter_lfo: true,
        drum_mix: DrumMix {
            // 0.55 → 0.5 (キット 808 のキックは尾が長く低域が多い)
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.65,
            hat_vol: 0.17,
            hat_lp: 13000.0,
            ohat_vol: 0.12,
            notch: false,
        },
        swing: None,
        ghost: true,
        // 3 拍目に重ねるアコースティック系のスネア (ユーザーの仕様)。ハット・クラッシュ・キックは 808 (合成) のまま (docs/sound_issues_plan.md「P8b」)
        live: &[DrumKind::Snare],
        // kawaii 型の曲の半分で、ドロップの直前にロングトーンか和音を止める (31 章)
        tape: 0.5,
        tape_on: Some(("coin", &["vox", "chords"])),
        // キットの変種の相性 (bigroom のキットのときに決めた組。808 でもそのまま): キック 2 とスネア 2・クラップ 2 とスネア 2 は peak が上がる
        drum_clash: &[((0, 2), (2, 2)), ((1, 2), (2, 2))],
        // リードは 3 声 (和音のトップノートのフックに 3 度・6 度下を重ねる)
        lead_harm: Some(&[-2, -5, -3, -4]),
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (docs/node_graph.md 段 7)。部屋の返りと送りの倍率は、残響の比を前のトラックごとのリバーブに揃えた値
        share: Some(&crate::compose::sound::space::ShareDef {
            ret: (0.58, 0.7),
            scale: &[
                ("lead", 0.75, 1.0),
                ("keys", 0.85, 1.0),
                ("sparkle", 0.85, 1.0),
                ("drip", 0.77, 1.0),
                ("vox", 1.0, 1.4),
            ],
            // きらきらと水滴の上の空気 (docs/genres/future-bass.md の末尾)
            shimmer: &[("sparkle", 0.4, &[]), ("drip", 0.4, &[])],
            ..crate::compose::sound::space::ShareDef::STD
        }),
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
        rev_crash: 0.6,
        rev_kick: 0.0,
        uplift: true,
        impact: (0.6, 0.3),
        downlift: false,
        chimes: (0.3, 0.3),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: Some(rework),
        mixed: Some(mixed),
        verse: Some(verse),
        drop: Some(drop),
        finish: Some(finish),
        ..Hooks::NONE
    },
    // キメ・頂点に 7 度・9 度 (明るい和声の決め手)
    peak_tension: 1.0,
    space: Some(&SPACE),
    // 構成の雛形 (docs/genres/future-bass.md 18 章)
    form_templates: FORMS,
    // セットアップの後半に薄いパッド (ユーザーの決定 1。回答 5 回目の注では、厚い和音のパッドかプラックのアルペジオを小さく入れる)
    setup: crate::compose::ending::SetupDef {
        pad: true,
        bass: false,
    },
    // セットアップは続くイントロの行に合わせる (4 つ打ちのキックとベースを鳴らさず、パッドを頭から。型 2 はハーフタイムのハット。
    // issue #7、ユーザーの決定 2026-12-19)
    setup_follow: true,
    // ビルドの最後の 1 拍〜1 小節の無音 (ユーザーの決定 2)
    silence_max: 4,
    ..GenreDef::DEFAULT
};

/// ドロップのフック: 和音のトップノートを歌う短い句。主な型は 4+4+3+3+2 (`x---x---x--x--x-`。ユーザーの指摘 2026-12-18、
/// 和音・ベースの [`MAIN_CHOP`] と同じ打点)。崩しは 2 拍目の裏を足す / 3 拍目の裏で食う / 4 拍目を詰める型 (同じ骨格の 0・4・8)。
/// 句末は 3 拍目で伸ばす。輪郭は上がる形を多めに (ピッチの上がるフレーズ)。docs/genres/future-bass.md 20 章
pub static FB: Style = Style {
    cells: &[
        "x---x---x--x--x-",
        "x---x---x--x--x-",
        "x---x---x--x--x-",
        "x---x---x--x--x-",
        "x---x-x-x--x--x-",
        "x---x---x-x--x--",
        "x---x---x--x-x-x",
    ],
    tails: &["x---x---x-------", "x---x---x--x----"],
    ends: &[],
    notes: (3, 6),
    // 骨格の音は 1 拍目と 3 拍目の頭 (主な型の打点)
    strong: &[0, 8],
    max_leap: 7,
    lo: -3,
    hi: 9,
    p_app: 0.1,
    p_skip: 0.2,
    p_repeat: 0.1,
    max_run: 2,
    mutate: 0.15,
    bars: 1,
    pickup: 0.5,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.3,
    contours: &[Contour::Rise, Contour::Rise, Contour::Arch, Contour::Wave],
    climax: (0.5, 0.85),
    // 4 小節ごとに対比と句末 (フックの反復だけにしない。リズムの種類を保つ)
    forms: &[
        &[Same, Contrast, Same, Tail, Same, Contrast, Hook, Tail],
        &[Same, Hook, Contrast, Tail, Same, Fake, Contrast, Tail],
        &[Same, Contrast, Fake, Contrast, Same, Hook, Contrast, Tail],
    ],
    figures: &[
        (Figure::Line, 0.45),
        (Figure::Arp, 0.3),
        (Figure::Repeat, 0.15),
        (Figure::Pedal, 0.1),
    ],
    p_oct: 0.1,
    leap_long: 0.25,
    step: 0.6,
    motions: &[
        (melody::Motion::Chord, 0.35),
        (melody::Motion::Penta, 0.2),
        (melody::Motion::Tension, 0.25),
        (melody::Motion::Common, 0.2),
    ],
    motion: melody::Motion::Chord,
};

/// future-bass のハーフタイムのハット (docs/genres/future-bass.md 12・13 章): 16 分を基調に、細かい刻み (16 分の連打・
/// 32 分・3 連) と無音 (休符) を交互に置く。スネア (3 拍目の頭) の周りは空ける。曲ごとに 1 つ
const FB_HATS: &[(&str, &str)] = &[
    // 仕様のミニ・パターン: ステップ 3〜4 を細かく、11〜12 を 32 分のロール、後半を休符で溜める
    (
        "fbh_mini",
        "x:16 . x@60 x@75 x . x@60 . . . x:32@55 x@65 x@75 x@90 x:16@80 . . .",
    ),
    // 拍の頭の 16 分 2 つ + 休符
    (
        "fbh_pair",
        "x:16 x@55 . . x x@55 . . x@70 . . . x x@55 x@70 x@85",
    ),
    // 16 分の裏の刻み (トラップ寄り)
    (
        "fbh_off",
        "x:16 . . x@60 x . . x@60 . . x@65 . x . x@60 x@80",
    ),
];

/// future-bass のハットのロール (セクションの偶数番目の小節。32 分・3 連と休符)
const FB_HAT_ROLLS: &[(&str, &str)] = &[
    // ミニ・パターン + 4 拍目を 16 分 3 連
    (
        "fbr_t16",
        "x:16 . x@60 x@75 x . x@60 . . . x:32@55 x@65 x@75 x@90 x:16t@60 x@70 x@80 x@90 x@100 x@110",
    ),
    // 3 拍目を 32 分の 8 連打、4 拍目は休んで最後に 16 分 2 つ
    (
        "fbr_32",
        "x:16 x@55 . . x . . . x:32@60 x@70 x@80 x@90 x@100 x@110 x@120 x@127 .:8 x:16@70 x@90",
    ),
    // 1 拍目を 8 分 3 連、2・3 拍目は 8 分、3 拍目の裏に 32 分
    (
        "fbr_t8",
        "x:8t@85 x@60 x@70 x:16 . x@60 . x . . . x:32@60 x@70 x@80 x@95 .:8",
    ),
    // 小節の最後の 8 分を 64 分の連打 (15 章。だんだん強く)
    (
        "fbr_64",
        "x:16 . x@60 x@75 x . x@60 . . . x@60 . x@70 x@80 x:64@65 x@70 x@75 x@80 x@90 x@100 x@110 x@120",
    ),
];

/// ロールの小節のハットの音程の上がり方 (半音。後半の 2 拍で上げ、次の小節の頭で戻す。15 章「ピッチを細かく変化」)
const ROLL_TUNE: f32 = 3.0;

/// ハーフタイムの区間 (ヴァース・ドロップ) の 1 小節のキックの数の上限 (1 拍目を含む。メロディに合わせる前の型は 3 個前後)
const KICK_MAX: usize = 3;

/// フレーズの区切りの小節のキックのフィル: (名前, 連打の始まりの 16 分, 連打)。連打の前はその小節のキックのまま
/// (11 番目の 16 分より前だけ)
const FB_KICK_FILLS: &[(&str, usize, &str)] = &[
    ("f16", 12, "x@70 x@80 x@90 x@105"),
    ("f32", 13, "x@70 x:32@75 x@85 x@95 x@110"),
];

/// ビルドの最後の小節 (ドロップの直前): 4 つ打ちから 16 分・32 分の連打へ (4 拍目は空ける。`four_stop` の置き換え)
const FB_FOUR_ROLL: (&str, &str) = (
    "fb_four_roll",
    "x:4 x:16@70 x@75 x@85 x@95 x:32@70 x@75 x@80 x@85 x@95 x@105 x@115 x@127 .:4",
);

/// ドロップのスネアの重ね (3 拍目の頭にクラップと重ねる弱いスネア)。後半のゴーストはやめた (ユーザーの指摘 2026-12-18
/// 「スネアは 3 拍目だけ」。docs/genres/future-bass.md 20 章)
const FB_SNARES: &[(&str, &str)] = &[("fbs_3", ".:2 x:16@60 . . . . . . .")];

/// 16 分の裏 (奇数のステップ) に散らすパーカッション (スナップ・木・金属の代わりの音は `SoundDef::percs`)
const FB_PERCS: &[(&str, &str)] = &[
    ("fb_perc", ".:16 . . x@70 . . . . . . . x@55 . x@85 . ."),
    ("fb_perc2", ".:16 x@60 . . . . . x@80 . . . . . x@65 . x@90"),
];

/// 1 小節のキックの打点 (0 始まりの 16 分) を、その小節の主旋律の発音 `notes` ((16 分の位置, 長さ (16 分))) に合わせて
/// 選ぶ。1 拍目は必ず打ち、3 拍目の頭 (8) はスネアに譲る (kawaii future bass の定番: ハーフタイムで 1 拍目にキック、
/// 3 拍目にスネア)。強い音 (拍の頭 → 長い音 (16 分 3 つ以上) → ほか、同じなら前から) から、隣の 16 分を空けて
/// [`KICK_MAX`] まで。旋律が細かく動く小節ほどキックが詰まり、伸ばす・休む所ではキックも休む
fn kick_steps(notes: &[(usize, usize)]) -> Vec<usize> {
    let mut c: Vec<&(usize, usize)> = notes.iter().filter(|n| n.0 != 0 && n.0 != 8).collect();
    c.sort_by_key(|n| (n.0 % 4 != 0, n.1 < 3, n.0));
    let mut k = vec![0usize];
    for n in c {
        if k.len() < KICK_MAX && k.iter().all(|&x| x.abs_diff(n.0) > 1) {
            k.push(n.0);
        }
    }
    k.sort();
    k
}

/// 打ち直しの型 (`x--.`) の発音 ((16 分の位置, 長さ (16 分)))
fn chop_notes(pat: &str) -> Vec<(usize, usize)> {
    let b = pat.as_bytes();
    (0..b.len())
        .filter(|&i| b[i] == b'x')
        .map(|i| (i, 1 + b[i + 1..].iter().take_while(|&&c| c == b'-').count()))
        .collect()
}

/// キックの打点 `k` の 1 小節の頭から `upto` 個の 16 分の音の並び (1 拍目は強く、拍の頭は 85、ほかは 80)
fn kick_text(k: &[usize], upto: usize) -> String {
    (0..upto)
        .map(|i| match (i, k.contains(&i)) {
            (0, _) => "x:16".to_string(),
            (_, true) => format!("x@{}", if i % 4 == 0 { 85 } else { 80 }),
            _ => ".".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// ハーフタイムのセクション (ヴァース・ドロップなど) のキックを、小節ごとに主旋律の発音に合わせる ([`kick_steps`]。主旋律の
/// 無い小節は和音の打ち直しの型: ドロップは [`drop_chops`] (句の終わりの崩しも)、ほかは [`MAIN_CHOP`])。フレーズの区切り
/// (8 小節目ごと、ドロップの直前の小節は必ず) は後半を連打 ([`FB_KICK_FILLS`]) に。ビルドの最後の小節 (`four_stop`) は
/// 連打 ([`FB_FOUR_ROLL`]) に。4 つ打ちの区間とキックの無い区間はそのまま。`half` は `half_time` が置いたキックの型。
/// ゴーストキック (`kick_sc`) も同じ形。乱数は `<rng_name>-kick<小節>` (フィル)。docs/genres/future-bass.md 20.7
fn fb_kicks(b: &mut Builder, p: &Plan, half: &str) {
    b.notes(FB_FOUR_ROLL.0, FB_FOUR_ROLL.1);
    for (i, s) in p.secs.iter().enumerate() {
        let next_drop = p
            .secs
            .get(i + 1)
            .is_some_and(|x| matches!(x.part, Part::Drop | Part::Riff));
        if four_floor_part(s.part) {
            if next_drop {
                for t in ["kick", "kick_sc"] {
                    b.replace_bar(t, s.end() - 1, FB_FOUR_ROLL.0, &["four_stop"]);
                }
            }
            continue;
        }
        let mut rng = Rng::new(p.seed, &format!("{}-kick{}", p.genre.rng_name(), s.at));
        let chops = matches!(s.part, Part::Drop | Part::Riff).then(|| drop_chops(p, s));
        let clips: Vec<String> = (0..s.bars)
            .map(|k| {
                let bar = s.at + k;
                let a = (bar - 1) as f64 * 4.0;
                let mut notes: Vec<(usize, usize)> = p
                    .melody
                    .iter()
                    .filter(|m| m.0 >= a - 1e-6 && m.0 < a + 4.0 - 1e-6)
                    .map(|m| ((m.0 - a) * 4.0, (m.1 - m.0) * 4.0))
                    .filter(|m| (m.0 - m.0.round()).abs() < 1e-6)
                    .map(|m| (m.0.round() as usize, m.1.round() as usize))
                    .collect();
                if notes.is_empty() {
                    notes = chop_notes(chops.as_ref().map_or(MAIN_CHOP.1, |c| c[k as usize].1));
                }
                let ks = kick_steps(&notes);
                let name: String = ks.iter().map(|x| format!("_{x}")).collect();
                let fill =
                    (bar == s.end() - 1 && next_drop) || ((k + 1) % 8 == 0 && rng.chance(0.7));
                if fill && p.kime != Some(bar) {
                    let &(f, from, tail) = rng.pick(FB_KICK_FILLS);
                    let head: Vec<usize> = ks.into_iter().filter(|&x| x < 11).collect();
                    let text = format!("{} {tail}", kick_text(&head, from));
                    b.notes(&format!("fbk{name}_{f}"), &text)
                } else {
                    b.notes(&format!("fbk{name}"), &kick_text(&ks, 16))
                }
            })
            .collect();
        for t in ["kick", "kick_sc"] {
            let Some(tr) = b.tracks.iter_mut().find(|x| x.name == t) else {
                continue;
            };
            let mut bars = vec![];
            tr.clips.retain(|pl| {
                let hit =
                    pl.param.is_none() && pl.clip == half && (s.at..s.end()).contains(&pl.at.bar);
                if hit {
                    bars.extend(pl.at.bar..pl.at.bar + pl.loops);
                }
                !hit
            });
            for bar in bars {
                let c = clips
                    .get((bar - s.at) as usize)
                    .map_or(half, |c| c.as_str());
                b.put(t, c, bar, 1);
            }
        }
    }
}

/// ドロップの小節にスネアの重ね ([`FB_SNARES`]) を置く (スネアのフィル・キメの小節は除く)。
/// 乱数は `<rng_name>-snare<小節>`
fn fb_snares(b: &mut Builder, p: &Plan) {
    for &(name, text) in FB_SNARES {
        b.notes(name, text);
    }
    for s in p
        .secs
        .iter()
        .filter(|s| matches!(s.part, Part::Drop | Part::Riff))
    {
        let clip = Rng::new(p.seed, &format!("{}-snare{}", p.genre.rng_name(), s.at))
            .pick(FB_SNARES)
            .0;
        for bar in s.at..s.end() {
            let busy = b
                .tracks
                .iter()
                .filter(|t| t.name == "snare")
                .flat_map(|t| &t.clips)
                .any(|c| c.param.is_none() && c.at.bar <= bar && bar < c.at.bar + c.loops.max(1));
            if !busy && p.kime != Some(bar) {
                b.put("snare", clip, bar, 1);
            }
        }
    }
}

/// ハットのロールの小節 (`fbr_*`) で、後半の 2 拍に音程を [`ROLL_TUNE`] まで上げ、小節の終わりで戻す。オートメーションは
/// 4 小節の格子の頭に 4 小節分のエンベロープ 1 つで置き (ロールの小節だけ上がる)、次の格子の頭で 0 に戻す
fn roll_tune(b: &mut Builder) {
    let bars: std::collections::BTreeSet<u32> = b
        .tracks
        .iter()
        .filter(|t| t.name == "hat")
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.is_none() && c.clip.starts_with("fbr_"))
        .flat_map(|c| c.at.bar..c.at.bar + c.loops.max(1))
        .collect();
    let blocks: std::collections::BTreeSet<u32> =
        bars.iter().map(|x| (x - 1) / 4 * 4 + 1).collect();
    for &g in &blocks {
        let mut pts = vec!["0=0".to_string()];
        let mut name = "fb_roll_tune".to_string();
        for k in 0..4 {
            if bars.contains(&(g + k)) {
                let a = k * 4;
                pts.push(format!("{}=0 {}={ROLL_TUNE} {}=0", a + 2, a + 4, a + 4));
                name.push_str(&format!("_{k}"));
            }
        }
        pts.push("16=0".into());
        let c = b.env(&name, &pts.join(" "), false);
        b.auto("hat", &c, g, "tune");
        if !blocks.contains(&(g + 4)) {
            b.hold("hat", "tune", g + 4, 0.0);
        }
    }
}

/// 和音のうねりの型 (ステップ型 LFO → 音量。段の値は 0 = そのまま、-1 = 無音、16 分 × 16 段): 段の間の移り。
/// 区切りの頭で沈んで膨らむ「スウェル」(サイドチェイン風のうねり) にする: 4 分ごと / 3+3+2 (付点 8 分) /
/// 3+3+3+3+4。ドロップのリズムは和音の打ち直し ([`MAIN_CHOP`]) が担うので、音を切る刻み (8 分・16 分・3 連のゲート) は
/// 使わない (付点の位置の打点を消してしまう。docs/genres/future-bass.md 11 章)。`sound/step.rs` (カットオフ・
/// レゾナンス) の音量版。乱数は呼ぶ側の専用の系列
pub fn chord_wobble(rng: &mut Rng) -> (f32, Vec<f32>, f32) {
    (0.25, swell(WOBBLES[rng.below(3)]), 0.5)
}

/// うねりの区切り (16 分の数。1 小節 16): 4 分 / 付点 8 分の 3+3+2 / 3+3+3+3+4 / 8 分。曲の既定の型は前の 3 つから
/// ([`chord_wobble`])、8 分はフレーズで切り替える先だけ ([`lfo_phrases`])
const WOBBLES: [&[usize]; 4] = [
    &[4, 4, 4, 4],
    &[3, 3, 2, 3, 3, 2],
    &[3, 3, 3, 3, 4],
    &[2, 2, 2, 2, 2, 2, 2, 2],
];

/// 区切りの並びをステップ型 LFO の段の値 (16 個) にする
fn swell(groups: &[usize]) -> Vec<f32> {
    groups
        .iter()
        .flat_map(|&g| {
            if g == 2 {
                SWELL2.to_vec()
            } else {
                SWELL[..g].to_vec()
            }
        })
        .collect()
}

/// スウェルの 1 区切り (16 分ごと): 頭で沈んで膨らむ
const SWELL: [f32; 4] = [-1.0, -0.45, -0.15, 0.0];
/// 8 分の区切り (16 分 2 つで沈んで戻る)
const SWELL2: [f32; 2] = [-1.0, -0.2];

/// ドロップのうねりの段の値。音は 16 分で切れて膨らむ間が無いので ([`cut_16th`])、区切りの頭の打点を強く、ほかの打点を弱くする。
/// 頭で沈む [`SWELL`] のままだと、打点の頭が 20 dB 沈んで聞こえなくなる
fn accents(groups: &[usize]) -> Vec<f32> {
    groups
        .iter()
        .flat_map(|&g| (0..g).map(|i| if i == 0 { ACCENT.0 } else { ACCENT.1 }))
        .collect()
}

/// [`accents`] の値 (区切りの頭, ほか)。音量は 1 + 値 × [`WOBBLE_DROP`] 倍 (+1.8 / +0.7 dB)。短くした分の音量をここで補う。
/// 主旋律より 4 dB 以上小さく保つ (`lead_stands_out`)
const ACCENT: (f32, f32) = (0.25, 0.1);

/// ドロップのうねりの周期をフレーズ (8 小節) ごとに切り替える (ユーザーの追加の説明 15 章「LFO の周期を 4 分・8 分・付点 8 分に
/// 切り替える規則」): ドロップの奇数番目のフレーズは曲の既定の型、偶数番目は周期の違う型 (既定が 4 分なら付点 8 分か 8 分、
/// 付点 8 分なら 4 分か 8 分。乱数 `<rng_name>-lfo<小節>`)。段の値 `step.v<i>` のオートメーションで替え、ドロップの後は既定に戻す
fn lfo_phrases(b: &mut Builder, p: &Plan) {
    let base = Rng::new(p.seed, "step:chords").below(3);
    let set = |b: &mut Builder, bar: u32, steps: Vec<f32>| {
        for (i, v) in steps.into_iter().enumerate() {
            b.hold("chords", &format!("step.v{i}"), bar, v);
        }
    };
    for s in p
        .secs
        .iter()
        .filter(|s| matches!(s.part, Part::Drop | Part::Riff))
    {
        // 作り変えのドロップ (雛形の `half` の行) の前半は、和音のうねりを 8 分 (既定の型の倍以上の速さ) にする
        // (構成の回答 5 回目では和音を刻む速さ (LFO の速さ) を変えるとある)
        let fast = crate::compose::form::half_of(p, s).map_or(0, |x| x.1);
        let mut cur = usize::MAX;
        for (j, bar) in (s.at..s.end()).step_by(8).enumerate() {
            let k = if bar < fast {
                3
            } else if j % 2 == 0 {
                base
            } else {
                let alt: &[usize] = if base == 0 { &[1, 3] } else { &[0, 3] };
                *Rng::new(p.seed, &format!("{}-lfo{bar}", p.genre.rng_name())).pick(alt)
            };
            if k != cur {
                set(b, bar, accents(WOBBLES[k]));
                cur = k;
            }
        }
        if s.end() <= p.bars {
            set(b, s.end(), swell(WOBBLES[base]));
        }
    }
}

/// ドロップの和音とベースの打ち直しの主な型 (1 小節、16 分。`x` = 打つ、`-` = 伸ばす、`.` = 休む): 4+4+3+3+2 (打点は 16 分の
/// 0・4・8・11・14。ユーザーの指摘 2026-12-18「メロディやベースは `x---x---x--x--x-` の 1 小節のリズムをメインに」)。
/// 伸ばしっぱなしにせず、音の終わりを 16 分 1 つ空けて刻む ("chop")。ベースは同じ打点。docs/genres/future-bass.md 20 章。
/// `-` の長さは和音の先取り・打ち直しの計算に使い、鳴る長さは最後に [`cut_16th`] が 16 分にする
pub static MAIN_CHOP: (&str, &str) = ("44332", "x--.x--.x-.x-.x-");

/// 句の終わり (4・8 小節目) の崩し: 3 拍目で伸ばす / 3 拍目の 16 分 4 つ目まで刻んで伸ばす / 4 拍目を 16 分で詰めて次の小節へ
/// 押す。どれも主な型の頭 (0・4・8) は同じ
const TURNS: &[(&str, &str)] = &[
    ("t8", "x--.x--.x-------"),
    ("t11", "x--.x--.x-.x----"),
    ("t13", "x--.x--.x-.x-x.x"),
];

/// 型の 1 小節を音の並び (`tone` を打ち、`-` で伸ばし、`.` で休む) にする
fn chop_text(pat: &str, tone: &str) -> String {
    let mut out = vec![];
    let b = pat.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let run = 1 + b[i + 1..].iter().take_while(|&&c| c == b'-').count();
        let t = if b[i] == b'x' { tone } else { "." };
        out.push(format!("{t}:{}b", run as f64 / 4.0));
        i += run;
    }
    out.join(" ")
}

/// ドロップの小節ごとの打ち直しの型: 主な型 ([`MAIN_CHOP`]) を基本に、4 小節ごとの句の終わりの小節だけ崩す ([`TURNS`]
/// から小節ごとに引く)。どの型も 3 拍目の頭で打つので、1 小節に和音が 2 つある小節もそのまま。乱数は専用の系列
/// (`<ジャンル>-chop<小節>`)
fn drop_chops(p: &Plan, s: &Sec) -> Vec<&'static (&'static str, &'static str)> {
    let mut rng = Rng::new(p.seed, &format!("{}-chop{}", p.genre.rng_name(), s.at));
    (0..s.bars)
        .map(|k| {
            if (k + 1) % 4 == 0 {
                rng.pick(TURNS)
            } else {
                &MAIN_CHOP
            }
        })
        .collect()
}

/// 和音をクラップで沈める割合
const CLAP_DUCK: f32 = 0.4;

/// オープンハットの減衰の倍率 (共通の 0.5 から短く)
const OHAT_DECAY: f32 = 0.25;

/// キックの減衰の倍率 (キット 808 の 120 Hz 未満 -20 dB まで 655 ms → 約 520 ms。bigroom のキットのときと同じくらい)
const KICK_DECAY: f32 = 0.8;

/// 和音のうねりの深さ: ドロップ / ビルド (終わりに向けて) / ほか (刻まない)
const WOBBLE_DROP: f32 = 0.9;
const WOBBLE_BUILD: f32 = 0.6;

/// `chords` のステップ型 LFO → 音量の mods の番号
fn wobble_route(b: &Builder) -> Option<usize> {
    let t = b.tracks.iter().find(|t| t.name == "chords")?;
    let crate::score::Instrument::Synth(s) = &t.inst else {
        return None;
    };
    s.mods
        .iter()
        .position(|m| m.src == ModSrc::Step && m.dst == ModDst::Amp)
}

/// 4 つ打ちで組んだ後 (`Hooks::rework`): ハーフタイム・ハットのロール・9 度の安全化・和音のうねりの深さ
fn rework(b: &mut Builder, p: &Plan) {
    // キット 808 の長い尾を少し縮める (サブベースと重なる時間を減らす。サイドチェインの検出元も同じ音)
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| t.name == "kick" || t.name == "kick_sc")
    {
        if let crate::score::Instrument::Drum(d) = &mut t.inst {
            d.decay = KICK_DECAY;
        }
    }
    // キックは `half_time` が置いた仮の型をセクションごとに差し替える (`fb_kicks`)
    half_time(b, p, &["dub_kick"], "fb-kick");
    fb_kicks(b, p, "dub_kick");
    hat_rolls_from(b, p, 0.6, "fb-hat", FB_HATS, FB_HAT_ROLLS);
    halve_hats(b, p);
    roll_tune(b);
    fb_snares(b, p);
    // オープンハットは短く切る (「シュッ」と抜ける)
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "ohat")
        && let crate::score::Instrument::Drum(d) = &mut t.inst
    {
        d.decay = OHAT_DECAY;
    }
    // ビルドは刻みを増やす: ハットの無い前半に 8 分 (後半は 16 分。ドロップは休符のある刻み)
    for s in p.secs.iter().filter(|s| s.part == Part::Build) {
        b.put("hat", "eighths", s.at, s.bars / 2);
    }
    crate::compose::parts::deephouse::safe_ninths(b, p, "fb_");
    sparkles(b, p);
    let Some(i) = wobble_route(b) else {
        return;
    };
    lfo_phrases(b, p);
    let param = format!("mods.{i}.depth");
    for s in &p.secs {
        match s.part {
            Part::Drop | Part::Riff => {
                b.hold("chords", &param, s.at, WOBBLE_DROP);
                tighten(b, p, s);
            }
            Part::Build | Part::BMelo => {
                b.ramp("chords", &param, s.at, s.bars, 0.0, WOBBLE_BUILD, false)
            }
            _ => b.hold("chords", &param, s.at, 0.0),
        }
    }
}

/// ドロップで 16 分に切るトラック ([`cut_16th`]) とリリース (秒)、短くした分の音量を補う強さの倍率 (和音は [`ACCENT`] で
/// 補う)。サブのリリースは、切り際がプツッと鳴らない長さに
const CUTS: &[(&str, f32, f64)] = &[
    ("chords", 0.02, 1.0),
    ("bass", 0.03, 1.26),
    ("bass_hi", 0.02, 1.26),
    ("lead", 0.02, 1.26),
    ("lead2", 0.02, 1.26),
];

/// 短い音の中で音程がぼけないよう、ドロップの頭のしゃくり (env2) を詰める (秒)
const SCOOP: f32 = 0.04;

/// 短い打点がクラップに呑まれないよう、ドロップの和音の [`CLAP_DUCK`] を浅くする
const CLAP_DUCK_DROP: f32 = 0.2;

/// 主旋律がキックで沈む比: ふだん (5 dB) / ドロップ (約 2 dB)。戻るのに 16 分より長くかかり、短い打点が丸ごと沈むので浅くする
const LEAD_DUCK: (f32, f32) = (4.0, 1.4);

/// ドロップの高域のパッド (`pad2`) の強さの倍率 (-8 dB)。伸びる音が打点の隙間を埋めないように
const PAD2_DROP: f64 = 0.4;

/// ドロップの隙間を埋めるものを詰める (残響は残す): リリースを短く、和音と主旋律のディレイを止める (ドロップの最後の投げは
/// 残る)。頭のしゃくりとクラップ・キックでの沈みも短い打点に合わせる。ドロップの後で元に戻す
fn tighten(b: &mut Builder, p: &Plan, s: &Sec) {
    let cuts = CUTS.iter().map(|&(t, r, _)| (t, "release", r, REST));
    let hits = ["chords", "lead"].into_iter().flat_map(|t| {
        [
            (t, "fx.delay.mix", 0.0, REST),
            (t, "env2.decay", SCOOP, REST),
        ]
    });
    let ducks = [
        ("chords", "fx.duck.depth", CLAP_DUCK_DROP, CLAP_DUCK),
        ("lead", "fx.comp.ratio", LEAD_DUCK.1, LEAD_DUCK.0),
    ];
    for (t, param, v, back) in cuts.chain(hits).chain(ducks) {
        b.hold(t, param, s.at, v);
        if s.end() <= p.bars {
            b.hold(t, param, s.end(), back);
        }
    }
}

/// ミックスの後 (`Hooks::mixed`)
fn mixed(b: &mut Builder, p: &Plan) {
    drop_end_pickups(b, p);
    cut_rolls(b);
    kawaii(b, p);
}

/// ロールの打つ間隔が 32 分以下になる最初の打点の (トークンの番号, 頭からの拍)。そこから終わりまでが細かい
fn fine_from(seq: &NoteSeq) -> Option<(usize, f64)> {
    let (mut at, mut tied, mut hits) = (0.0, false, vec![]);
    for (i, t) in seq.0.iter().enumerate() {
        match t {
            Token::Note { dur, tie, .. } => {
                if !tied {
                    hits.push((i, at));
                }
                (at, tied) = (at + dur, *tie);
            }
            Token::Rest { dur } => (at, tied) = (at + dur, false),
            Token::Bar => {}
        }
    }
    let coarse = hits
        .windows(2)
        .rposition(|w| w[1].1 - w[0].1 > 0.125 + 1e-6);
    let from = coarse.map_or(0, |i| i + 1);
    (from + 1 < hits.len()).then(|| hits[from])
}

/// ビルドで鍵盤が弾く主旋律のロールは、打つ間隔が 32 分以下になった打点から、ピアノのリリースを切り、音も詰めて隙間を空け、
/// ディレイを止める (ユーザーの決定 2026-12-30。docs/genres/future-bass.md 29 章)。それより粗い所とほかの所は普通に伸びる。残響は残す
fn cut_rolls(b: &mut Builder) {
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "keys") else {
        return;
    };
    // 音色の揺らぎ (`sound::chains`) でディレイが外れた曲もある
    let echo = t.fx.iter().any(|f| f.name() == "delay");
    let mut spans = vec![];
    for c in &mut t.clips {
        if c.param.is_some() || !stats::is_roll(&c.clip) {
            continue;
        }
        let mut clip = b.clips[&c.clip].clone();
        let end = c.at.bar + (clip.body_len() / 4.0).ceil() as u32;
        let Some(seq) = &mut clip.notes else { continue };
        let Some((i, beat)) = fine_from(seq) else {
            continue;
        };
        let from = Pos {
            bar: c.at.bar + (beat / 4.0) as u32,
            beat: 1.0 + beat % 4.0,
        };
        spans.push((from, Pos::bar(end)));
        let mut fine = NoteSeq(seq.0.split_off(i));
        open(&mut fine);
        seq.0.append(&mut fine.0);
        c.clip += "_cut";
        b.clips.insert(c.clip.clone(), clip);
    }
    for (from, end) in spans {
        for (at, damper, bright, mix) in [
            (from, piano::CUT, 0.0, 0.0),
            (end, piano::RING, piano::BRIGHT, REST),
        ] {
            b.hold_at("keys", "damper", at, damper);
            b.hold_at("keys", "bright", at, bright);
            if echo {
                b.hold_at("keys", "fx.delay.mix", at, mix);
            }
        }
    }
}

/// ドロップの最後の小節に入る鍵盤のアウフタクト (次のセクションの主題の入り) を外す。ドロップの上物は 1 小節に 4 つまで
/// (`future_bass_kawaii`) で、アルペジオ・きらきら・lead2・pad2 の鳴る最後の小節に鍵盤が重なると 5 つになる。主題の高さを
/// 変える (docs/melody_issues_plan.md M4・M6) と主の乱数の進み方が変わり、ブレイクの入りにアウフタクトが付く曲が出た
fn drop_end_pickups(b: &mut Builder, p: &Plan) {
    let ends: Vec<u32> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop)
        .map(|s| s.end())
        .collect();
    let Some(ti) = b.tracks.iter().position(|t| t.name == "keys") else {
        return;
    };
    for ci in 0..b.tracks[ti].clips.len() {
        let pl = &b.tracks[ti].clips[ci];
        let name = pl.clip.clone();
        if pl.param.is_some()
            || !ends.contains(&pl.at.bar)
            || pl.at.beat != 1.0
            || b.clips.get(&name).is_none_or(|c| c.pickup <= 0.0)
        {
            continue;
        }
        let np = format!("{name}_np");
        let mut c = b.clips[&name].clone();
        if let Some(seq) = &mut c.notes
            && let Some(i) = seq.0.iter().position(|t| matches!(t, Token::Bar))
        {
            seq.0.drain(..=i);
        }
        c.pickup = 0.0;
        b.clips.insert(np.clone(), c);
        b.tracks[ti].clips[ci].clip = np;
    }
}

/// ヴァース (`Hooks::verse`): パッドを敷き、和音は後半から (8 小節のヴァースは頭から)。刻まずに閉じ気味
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 1800.0);
    let ca = if n > 8 { a + n / 2 } else { a };
    b.put("chords", p.kit.chords, ca, e - ca);
    b.hold("chords", "filter.cutoff", ca, 1600.0);
}

/// ドロップ (`Hooks::drop`): パッドを外し、うねるスーパーソーの和音を頭から開いて (和音が主役)。和音とサブベースは
/// 同じ付点のシンコペーションで打ち直す ([`drop_chops`])。上昇するアルペジオを頭から重ねる (ハーフタイムで薄くなる
/// 刻みを埋める。ビルドより密に)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, _cb: Option<u32>) {
    let (a, n, e) = (s.at, s.bars, s.end());
    let t = b.tracks.iter_mut().find(|t| t.name == "pad").unwrap();
    t.clips.retain(|c| c.param.is_some() || c.at.bar != a);
    // ベースは 4 つ打ちの編曲が置いた型 (とフィル) を外して、和音と同じリズムに
    let t = b.tracks.iter_mut().find(|t| t.name == "bass").unwrap();
    t.clips
        .retain(|c| c.param.is_some() || !(a..e).contains(&c.at.bar) || c.clip.contains("kime"));
    for (k, &&(name, pat)) in drop_chops(p, s).iter().enumerate() {
        let bar = a + k as u32;
        if p.kime == Some(bar) {
            continue;
        }
        let c = b.notes(&format!("fb_c{name}"), &chop_text(pat, "[1 3 5 7 9]"));
        b.notes(&format!("fb_c{name}7"), &chop_text(pat, "[1 3 5 7]"));
        b.put("chords", &c, bar, 1);
        // ベースも和音と同じ所で止める (和音とベースが両方止まる瞬間で、次のキック・スネアが立つ)
        let l = b.notes(&format!("fbb_{name}"), &chop_text(pat, "1"));
        b.put("bass", &l, bar, 1);
        // 高いベースの重ね (サブと同じ打点。kawaii future bass の作り: サイン波のサブ + 高いベース。20 章)
        b.put("bass_hi", &l, bar, 1);
    }
    b.hold("chords", "filter.cutoff", a, 5000.0);
    b.put("arp", p.kit.arp, a, n);
    // パーカッション (小節の後半のゴースト。ユーザーの仕様 12 章) はドロップの頭から。4 つ打ちの編曲は主旋律の最高音の
    // ブロックから入れるが、主題の後半を持ち上げる (docs/melody_issues_plan.md M4) と最高音が後半に移り、前半のゴーストが消える
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "perc") {
        t.clips
            .retain(|c| c.param.is_some() || !(a..e).contains(&c.at.bar));
        b.put("perc", p.kit.perc, a, n);
    }
}

/// ドロップの和音・ベース・主旋律の音の長さ (拍。16 分)
const CUT: f64 = 0.25;

/// 譜面にした後 (`Hooks::finish`)
fn finish(s: &mut crate::score::Draft, p: &Plan) {
    melody_tops(s, p);
    cut_16th(s);
    if piano::chosen(p, "pno", DROP_PIANO) {
        drop_piano(s);
    }
    raise_chop(s);
    lead_marimba(s);
}

/// ボーカルチョップ風のリードだけを 1 オクターブ上げる (ユーザーの決定 2026-12-30。docs/genres/future-bass.md 30 章)。
/// 和音の上の音 (`melody_tops`) やキックが旋律を読み終えた後に配置を上げるので、ほかのパートは変わらない
fn raise_chop(s: &mut crate::score::Draft) {
    let chop = |t: &&mut crate::score::Track| {
        t.name == "lead"
            && matches!(&t.inst, Instrument::Synth(x) if x.filter.mode == FilterMode::Formant)
    };
    for t in s.tracks.iter_mut().filter(chop) {
        for c in t.clips.iter_mut().filter(|c| c.param.is_none()) {
            c.octave += 1;
        }
    }
}

/// ドロップの和音にピアノを重ねる曲の割合 (ユーザーの決定「半分くらいの曲」)
const DROP_PIANO: f64 = 0.5;
/// 重ねるピアノの音量と、打つ瞬間 (20 ms ほど) だけの持ち上げ (dB)。胴は和音より 10 dB 以上小さく、角だけを足す
const DROP_PIANO_VOL: f32 = 0.025;
const DROP_PIANO_PUNCH: f32 = 12.0;
/// 重ねるピアノのパン。和音 (0.2) の反対の側に置く
const DROP_PIANO_PAN: f32 = 0.3;
/// 重ねるピアノが弾く、和音の上からの音の数 (下の音はベースと濁る)
const DROP_PIANO_TOPS: usize = 3;

/// ドロップの和音と同じ打点・長さで、リリースを切ったピアノを薄く重ねる (`pno`。docs/genres/future-bass.md 29 章)。和音の配置を
/// 写し、和音の上の [`DROP_PIANO_TOPS`] 音だけを弾く。トラックは最後に足す (ほかの音源の乱数の種を動かさない)
fn drop_piano(s: &mut crate::score::Draft) {
    use crate::score::{SectionKind, Token, Track};
    let drops: Vec<_> = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Drop)
        .map(|x| x.at..x.at + x.bars)
        .collect();
    let Some(chords) = s.tracks.iter().find(|t| t.name == "chords") else {
        return;
    };
    let pan = -DROP_PIANO_PAN * chords.pan.signum();
    let mut clips = vec![];
    for c in &chords.clips {
        if c.param.is_some() || !drops.iter().any(|d| d.contains(&c.at.bar)) {
            continue;
        }
        let mut c = c.clone();
        let mut clip = s.clips[&c.clip].clone();
        for t in clip.notes.iter_mut().flat_map(|n| &mut n.0) {
            if let Token::Note { pitches, .. } = t {
                pitches.drain(..pitches.len().saturating_sub(DROP_PIANO_TOPS));
            }
        }
        c.clip += "_pno";
        s.clips.insert(c.clip.clone(), clip);
        clips.push(c);
    }
    if clips.is_empty() {
        return;
    }
    s.tracks.push(Track {
        name: "pno".into(),
        inst: piano::cut_piano(),
        volume: DROP_PIANO_VOL,
        pan,
        fx: vec![
            fx!(Eq { hp: 300.0 }),
            piano::punch(DROP_PIANO_PUNCH),
            duck("clap", CLAP_DUCK_DROP, 0.25),
            fx!(Reverb {
                size: 0.8,
                mix: 0.2,
                predelay: 25.0,
                lowcut: 300.0,
                highcut: 9000.0
            }),
        ],
        clips,
    });
}

/// ドロップで始まる [`CUTS`] の音を [`CUT`] で切り、残りを休符にする (`pad2` は切らずに
/// 弱める)。打点と高さは変えず、強さは [`CUTS`] の倍率で
/// 上げる (伸ばさず、鋭い縁でリズムを立てる。ユーザーの依頼 2026-12-28。docs/genres/future-bass.md 28 章)。打点を決める処理 (`melody_tops` の
/// 打ち直しと先取り、キックの型) は長さを見るので、最後に切る
fn cut_16th(s: &mut crate::score::Draft) {
    use crate::score::{NoteSeq, SectionKind, Token};
    let drops: Vec<(f64, f64)> = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Drop)
        .map(|x| ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0))
        .collect();
    let in_drop = |t: f64| drops.iter().any(|d| t >= d.0 - 1e-6 && t < d.1 - 1e-6);
    // `at` 拍から始まる音の並びを切る。切る音が無ければ None
    let cut = |seq: &NoteSeq, at: f64, len: f64, gain: f64| -> Option<NoteSeq> {
        let (mut out, mut t, mut hit) = (vec![], at, false);
        // タイで続く音の、鳴らす残りの長さ (切る音の間だけ Some)
        let mut left: Option<f64> = None;
        for tok in &seq.0 {
            let mut tok = tok.clone();
            let mut rest = 0.0;
            match &mut tok {
                Token::Note { dur, tie, vel, .. } => {
                    let (full, held) = (*dur, *tie);
                    if left.is_some() || in_drop(t) {
                        let keep = left.unwrap_or(len).min(full);
                        rest = full - keep;
                        *dur = keep;
                        if gain != 1.0 {
                            let v = vel.unwrap_or(crate::score::DEFAULT_VEL) as f64 * gain;
                            *vel = Some(v.round().min(127.0) as u8);
                        }
                        *tie = held && rest == 0.0 && keep < left.unwrap_or(len);
                        hit = true;
                        left = held.then(|| left.unwrap_or(len) - keep);
                    }
                    t += full;
                }
                Token::Rest { dur } => {
                    t += *dur;
                    left = None;
                }
                Token::Bar => {}
            }
            if !matches!(tok, Token::Note { dur: 0.0, .. }) {
                out.push(tok);
            }
            if rest > 0.0 {
                out.push(Token::Rest { dur: rest });
            }
        }
        hit.then_some(NoteSeq(out))
    };
    let mut old = std::collections::BTreeSet::new();
    for t in &mut s.tracks {
        let (len, gain) = match CUTS.iter().find(|c| c.0 == t.name) {
            Some(c) => (CUT, c.2),
            None if t.name == "pad2" => (f64::MAX, PAD2_DROP),
            None => continue,
        };
        for pl in t.clips.iter_mut().filter(|c| c.param.is_none()) {
            let mut clip = s.clips[&pl.clip].clone();
            let Some(seq) = &clip.notes else { continue };
            let at = (pl.at.bar - 1) as f64 * 4.0 + pl.at.beat - 1.0 - clip.pickup;
            // ハモリは上げない (主旋律の 6 割以下の強さのまま)
            let gain = if crate::compose::stats::is_harm(&pl.clip) {
                1.0
            } else {
                gain
            };
            if let Some(new) = cut(seq, at, len, gain) {
                clip.notes = Some(new);
                let mut name = format!("{}_s16", pl.clip);
                // 同じ clip でも、ドロップの境目にかかる所は切る音が違う
                if s.clips.get(&name).is_some_and(|c| c.notes != clip.notes) {
                    name += &format!("_{}", pl.at.bar);
                }
                s.clips.insert(name.clone(), clip);
                old.insert(std::mem::replace(&mut pl.clip, name));
            }
        }
    }
    let used: std::collections::BTreeSet<&String> = s
        .tracks
        .iter()
        .flat_map(|t| t.clips.iter().map(|c| &c.clip))
        .collect();
    s.clips.retain(|n, _| !old.contains(n) || used.contains(n));
}

/// 主旋律が動いて打ち直すときの、打ち直しの前後の最短 (拍。8 分。16 分の細かい動きでは打ち直さない)
const MIN_SEG: f64 = 0.5;

/// 和音の上の音の帯 (MIDI。主旋律の音をこの帯へオクターブで移す)
const TOP_RANGE: (i32, i32) = (64, 84);

/// 譜面にした後 (`Hooks::finish`): ドロップの和音の打点ごとに、上の音をその時の主旋律の音にし、下に和音の構成音を
/// 3 半音以上あけて 4 つまで積む (短 9 度になる音は除く)。和音のトップノートが旋律の線になる (future bass の旋律は
/// 和音で担う。docs/genres/future-bass.md 11.6)。打点が主旋律の休みなら、小節の中の直前の音 (無ければ直後の音) を使う。
/// 小節に主旋律が無い・下に 2 音積めない打点がある小節は元の積み方 (`[1 3 5 7 9]`) のまま
fn melody_tops(s: &mut crate::score::Draft, p: &Plan) {
    use crate::score::{SectionKind, Token};
    let mel = crate::compose::stats::expand(s, "lead");
    let harm = crate::compose::stats::expand_harm(s, "lead");
    let roots = chord_roots(s);
    let hits = crate::compose::stats::expand(s, "chords");
    let drops: Vec<(u32, u32)> = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Drop)
        .map(|x| (x.at, x.at + x.bars))
        .collect();
    let key = |bar: u32| {
        let k = s.key.iter().rfind(|k| k.at.bar <= bar).unwrap_or(&s.key[0]);
        (k.root.midi, k.scale)
    };
    let Some(ti) = s.tracks.iter().position(|t| t.name == "chords") else {
        return;
    };
    // 譜面にする時に続く小節の同じ型は 1 つの配置 (loop) にまとまるので、ドロップの型を 1 小節ずつに割る
    let split: Vec<_> = std::mem::take(&mut s.tracks[ti].clips)
        .into_iter()
        .flat_map(|pl| {
            let n = if pl.param.is_none() && pl.clip.starts_with("fb_c") && pl.at.beat == 1.0 {
                pl.loops.max(1)
            } else {
                1
            };
            (0..n).map(move |k| {
                let mut x = pl.clone();
                if n > 1 {
                    x.at.bar += k;
                    x.loops = 1;
                }
                x
            })
        })
        .collect();
    s.tracks[ti].clips = split;
    let mut new_clips = vec![];
    for pi in 0..s.tracks[ti].clips.len() {
        let pl = &s.tracks[ti].clips[pi];
        let bar = pl.at.bar;
        if pl.param.is_some()
            || !pl.clip.starts_with("fb_c")
            || pl.loops != 1
            || !drops.iter().any(|&(a, e)| (a..e).contains(&bar))
        {
            continue;
        }
        let Some(seq) = &s.clips[&pl.clip].notes else {
            continue;
        };
        let (b0, b1) = ((bar - 1) as f64 * 4.0, bar as f64 * 4.0);
        let (root, scale) = key(bar);
        let mut ant = Rng::new(p.seed, &format!("{}-ant{bar}", p.genre.rng_name()));
        // ドロップの頭の小節は、最初の発音を sus4 で鳴らし、2 つ目の発音で長三和音に落ち着かせる (解決の音を少し遅らせる。15 章)
        let mut sus = drops.iter().any(|&(a, _)| a == bar)
            && Rng::new(p.seed, &format!("{}-sus{bar}", p.genre.rng_name())).chance(SUS_HEAD);
        let eps = 1e-6;
        let mask_at = |t: f64| {
            hits.iter()
                .find(|e| (e.beat - t).abs() < eps)
                .map(|e| e.mask)
        };
        let mut t = b0;
        let mut toks = vec![];
        let mut ok = true;
        for tok in &seq.0 {
            match tok {
                Token::Note { dur, vel, tie, .. } => {
                    // 鳴っている間に主旋律が動いたら、そこで打ち直して上の音を追う
                    let mut cuts = vec![t];
                    cuts.extend(
                        mel.iter()
                            .map(|e| e.beat)
                            .filter(|&b| b >= t + MIN_SEG - eps && b <= t + dur - MIN_SEG + eps),
                    );
                    // 先取り (15 章): 和音の変わり目で終わる 1 拍以上の音は、確率で変わり目の半拍前で打ち直す (次の和音で積む)
                    let change = roots.iter().position(|c| c.0 > t + eps).filter(|&i| {
                        i > 0 && (roots[i].1, &roots[i].2) != (roots[i - 1].1, &roots[i - 1].2)
                    });
                    if let Some(i) = change
                        && (roots[i].0 - t - dur).abs() < eps
                        && *dur >= 1.0 - eps
                        && drops
                            .iter()
                            .any(|&(_, e)| roots[i].0 < (e - 1) as f64 * 4.0 - eps)
                        && ant.chance(ANTICIPATE)
                    {
                        cuts.push(t + dur - 0.5);
                    }
                    cuts.push(t + dur);
                    cuts.sort_by(f64::total_cmp);
                    cuts.dedup_by(|a, b| (*a - *b).abs() < eps);
                    for w in cuts.windows(2) {
                        let u = w[0];
                        let m = mel
                            .iter()
                            .find(|e| e.beat <= u + eps && u + eps < e.beat + e.dur)
                            .or_else(|| {
                                mel.iter()
                                    .rfind(|e| e.beat >= b0 - eps && e.beat <= u + eps)
                            })
                            .or_else(|| mel.iter().find(|e| e.beat > u && e.beat < b1 - eps));
                        let (Some(m), Some(mask)) = (m, mask_at(t)) else {
                            ok = false;
                            break;
                        };
                        let Some(i) = roots.iter().rposition(|c| c.0 <= u + eps) else {
                            ok = false;
                            break;
                        };
                        // 先取り (15 章): 和音の変わり目の 16 分〜半拍前に始まって変わり目までに終わる発音は、次の和音で積む
                        let ahead = roots.get(i + 1).is_some_and(|n| {
                            (n.1, &n.2) != (roots[i].1, &roots[i].2)
                                && (0.25 - eps..=0.5 + eps).contains(&(n.0 - u))
                                && w[1] <= n.0 + eps
                                && drops.iter().any(|&(_, e)| n.0 < (e - 1) as f64 * 4.0 - eps)
                        });
                        let (_, cr, ref tones) = roots[i + ahead as usize];
                        let mask = if ahead {
                            tones
                                .iter()
                                .fold(0u16, |a, x| a | 1 << (cr + x).rem_euclid(12))
                        } else {
                            mask
                        };
                        // sus4 は長三和音で、上の音・ハモリが 3 度でないときだけ (4 度と半音でぶつからない)
                        let third = (cr + 4).rem_euclid(12);
                        let use_sus = sus
                            && w[0] == t
                            && tones.contains(&4)
                            && m.midi.rem_euclid(12) != third
                            && !harm.iter().any(|h| {
                                h.beat < t + dur - eps
                                    && h.beat + h.dur > t + eps
                                    && h.midi.rem_euclid(12) == third
                            });
                        let mask = if use_sus {
                            mask & !(1 << third) | 1 << (cr + 5).rem_euclid(12)
                        } else {
                            mask
                        };
                        let colors = color_tones(cr, tones, root, scale, use_sus);
                        let third = if use_sus || !tones.iter().any(|x| [3, 4].contains(x)) {
                            0
                        } else {
                            1 << (cr + if tones.contains(&4) { 4 } else { 3 }).rem_euclid(12)
                        };
                        let Some(pitches) = voicing(m.midi, mask, colors, third, root, scale)
                        else {
                            ok = false;
                            break;
                        };
                        toks.push(Token::Note {
                            pitches,
                            dur: w[1] - w[0],
                            vel: *vel,
                            tie: *tie && w[1] >= t + dur - eps,
                        });
                    }
                    if !ok {
                        break;
                    }
                    sus = false;
                    t += dur;
                }
                Token::Rest { dur } => {
                    toks.push(tok.clone());
                    t += dur;
                }
                Token::Bar => toks.push(tok.clone()),
            }
        }
        if ok {
            new_clips.push((pi, format!("{}_m{bar}", pl.clip), toks));
        }
    }
    for (pi, name, toks) in new_clips {
        let pl = &mut s.tracks[ti].clips[pi];
        let mut clip = s.clips[&pl.clip].clone();
        clip.notes = Some(crate::score::NoteSeq(toks));
        s.clips.insert(name.clone(), clip);
        pl.clip = name;
        pl.follow = Follow::None;
        pl.octave = 0;
        pl.transpose = 0;
    }
    // 置き換えて使われなくなった型の clip を外す
    let used: std::collections::BTreeSet<String> = s
        .tracks
        .iter()
        .flat_map(|t| t.clips.iter().map(|c| c.clip.clone()))
        .collect();
    s.clips
        .retain(|name, _| !name.starts_with("fb_c") || used.contains(name));
}

/// 和音の変わり目で終わる長い音を、変わり目の半拍前で打ち直して次の和音を先に鳴らす確率 (15 章)
const ANTICIPATE: f64 = 0.5;

/// ドロップの頭の小節の最初の発音を sus4 にする確率 (長三和音のときだけ。15 章)
const SUS_HEAD: f64 = 0.7;

/// 和音の並び (拍, 根音の音名 0〜11, 構成音 (根音からの半音))。1 小節に 2 つあれば小節を等分する
pub fn chord_roots(s: &crate::score::Draft) -> Vec<(f64, i32, Vec<i32>)> {
    let seq = crate::compose::stats::chord_seq(s);
    seq.iter()
        .enumerate()
        .map(|(i, (bar, r, tones, _))| {
            let n = seq.iter().filter(|x| x.0 == *bar).count();
            let k = seq[..i].iter().filter(|x| x.0 == *bar).count();
            let tonic = s
                .key
                .iter()
                .rfind(|k| k.at.bar <= *bar)
                .unwrap_or(&s.key[0])
                .root
                .midi;
            (
                (*bar - 1) as f64 * 4.0 + 4.0 * k as f64 / n as f64,
                (tonic + r).rem_euclid(12),
                tones.clone(),
            )
        })
        .collect()
}

/// 和音 (根音の音名 `cr`、構成音 `tones`) に足す彩りの音 (音名のビット集合。キー `root`・`scale` の音だけ): 長三和音は
/// 長 7 度 (maj7。無ければ 9 度 = add9)、短三和音は短 7 度と 9 度 (m9)、7 度のある和音は 9 度。sus4 は 9 度。
/// 減・増三和音は足さない (15 章)
fn color_tones(cr: i32, tones: &[i32], root: i32, scale: Scale, sus: bool) -> u16 {
    let diatonic = |x: i32| (0..7).any(|d| (root + scale.semis(d) - cr - x).rem_euclid(12) == 0);
    let has = |x: i32| tones.contains(&x);
    let add: &[i32] = if !has(7) {
        &[]
    } else if sus {
        &[2]
    } else if has(4) && !has(10) && !has(11) && diatonic(11) {
        &[11]
    } else if has(3) && !has(10) && !has(11) {
        &[10, 2]
    } else {
        &[2]
    };
    add.iter()
        .filter(|&&x| diatonic(x))
        .fold(0, |m, &x| m | 1 << (cr + x).rem_euclid(12))
}

/// 上の音 `m` (MIDI、[`TOP_RANGE`] へオクターブで移す) の下に、和音の構成音 (`mask` の音名) と彩りの音 (`colors`) を
/// 3 半音以上あけて 4 つまで積む (上の音と短 9 度になる音は除く。音名の種類が多い積み方。いちばん下は構成音)。キー
/// (`root`・`scale`) の度数の音の並び (低い順)。3 音に満たなければ None
fn voicing(
    m: i32,
    mask: u16,
    colors: u16,
    third: u16,
    root: i32,
    scale: crate::score::Scale,
) -> Option<Vec<crate::score::Pitch>> {
    let mut top = m;
    while top > TOP_RANGE.1 {
        top -= 12;
    }
    while top < TOP_RANGE.0 {
        top += 12;
    }
    // 帯の中の候補 (構成音・彩りの音、上の音と短 9 度にならない) から 4 つまでを、隣を 3 半音以上あけて選ぶ。
    // 音名の種類 > 彩りの音の数 > 音の数 の順に多いもの (上から順に取るだけだと、7 度・9 度が隣の構成音と近くて
    // 飛ばされ、三和音の重ねになる)。3 度 (`third`) は必ず入れる (抜くと sus2 の響きになる)。いちばん下は構成音
    let pcs = mask | colors;
    let cands: Vec<i32> = (top - 20..=top - 3)
        .rev()
        .filter(|&c| pcs >> c.rem_euclid(12) & 1 == 1 && (top - c).rem_euclid(12) != 1)
        .collect();
    let mut best: Option<(i32, Vec<i32>)> = None;
    for bits in 1u32..1 << cands.len() {
        if bits.count_ones() > 4 {
            continue;
        }
        let mut v = vec![top];
        v.extend(
            (0..cands.len())
                .filter(|i| bits >> i & 1 == 1)
                .map(|i| cands[i]),
        );
        let low = *v.last().unwrap();
        if v.windows(2).any(|w| w[0] - w[1] < 3) || mask >> low.rem_euclid(12) & 1 == 0 {
            continue;
        }
        let names = v.iter().fold(0u16, |m, x| m | 1 << x.rem_euclid(12));
        let score = (names & third != 0) as i32 * 1000
            + names.count_ones() as i32 * 100
            + (names & colors & !mask).count_ones() as i32 * 10
            + v.len() as i32;
        if best.as_ref().is_none_or(|b| score > b.0) {
            best = Some((score, v));
        }
    }
    let mut v = best.map(|b| b.1).filter(|v| v.len() >= 3)?;
    v.reverse();
    Some(v.iter().map(|&x| degree(x, root, scale)).collect())
}

/// MIDI の音 `x` をキー (`root`・`scale`) の度数に
fn degree(x: i32, root: i32, scale: Scale) -> crate::score::Pitch {
    let semis = x - root;
    let st = (-21..=35).rfind(|&k| scale.semis(k) <= semis).unwrap();
    crate::score::Pitch::Degree {
        deg: st.rem_euclid(7) + 1,
        acc: semis - scale.semis(st),
        oct: st.div_euclid(7),
    }
}

/// kawaii 型にする割合: 曲の明るさ (`stats::brightness`、−2〜+2) が 0 未満なら無し、0 で 2 割、+2 で 10 割の直線
/// (ユーザーの決定 2026-12-30。値は統括の案。docs/genres/future-bass.md 31 章)
pub fn kawaii_share(bright: f64) -> f64 {
    if bright < 0.0 {
        0.0
    } else {
        (0.2 + 0.4 * bright).min(1.0)
    }
}

/// kawaii 型の曲か (音色を替えた後の印は、丸い矩形波のリード)
fn is_kawaii(t: &crate::score::Track) -> bool {
    t.name == "lead"
        && matches!(&t.inst, Instrument::Synth(s) if s.preset == Some(Preset::ChipSquare))
}

/// kawaii 型の音色の音量: 前の音色とラウドネスが揃う倍率 (リードは [`LEAD_VOL`]、木琴のアルペジオは矩形波、オルゴールは
/// ベルに対して) と、木琴の重ね・コイン・跳ねる音の音量
const SQUARE_GAIN: f32 = 0.51;
const MARIMBA_ARP_GAIN: f32 = 2.0;
const ORGEL_GAIN: f32 = 0.92;
const LEAD_MARIMBA_VOL: f32 = 0.12;
const COIN_VOL: f32 = 0.07;
const HOP_VOL: f32 = 0.16;

/// 差し込む音 (コイン・キュッ・跳ねる音) の 16 分の歯抜けの刻み。曲ごとに主な型を 1 つ選び、入らない所だけほかの型にする
/// (ユーザーの依頼 2026-12-30。docs/genres/future-bass.md 31.1)
const STUTTERS: [&str; 5] = ["x.xx.x.x", "xx.x..x", "x..xx.x", "x.xx..x", "xx..x.x"];
/// 差し込みを刻みにする割合と、刻みの弱い粒・強い粒 (コインとキュッは最後、跳ねる音は頭) の強さ
const STUTTER: f64 = 0.55;
const STUTTER_VEL: (u8, u8) = (72, 100);

/// キュッの入る曲の割合 (kawaii 型の中で)
const SQUEAK: f64 = 0.6;

/// kawaii 型でない曲のうち差し込みを入れる割合と、そのうち明るい曲でキュッにする割合 (ユーザーの依頼 2026-12-31。値は推測。
/// docs/genres/future-bass.md 31.2)
const CHOP: f64 = 0.65;
const CHOP_SQUEAK: f64 = 0.3;
/// kawaii 型でない曲の差し込み (`chop`) の音量: 丸いコイン・切った和音・声の切れ端
const SOFT_COIN_VOL: f32 = 0.09;
const STAB_VOL: f32 = 0.13;
const VOICE_CUT_VOL: f32 = 0.1;
/// キュッは、kawaii 型の曲より控えめにする倍率
const CHOP_SQUEAK_GAIN: f32 = 0.7;

/// おもちゃを握ったような「キュッ」の 3 種: (音色, 音程の跳ね上がる幅 (半音), 音量)。0 = ゴムのこすれ、1 = 笛入りの人形、2 = 電子音
fn squeak(kind: usize) -> (Instrument, i32, f32) {
    let (osc, up, rise, vol) = [
        (Wave::Saw, 12, 0.08, 0.147),
        (Wave::Pulse, 8, 0.05, 0.095),
        (Wave::Fm, 10, 0.06, 0.078),
    ][kind];
    let route = |src, dst, depth| ModRoute { src, dst, depth };
    let inst = synth(None, |s| {
        (s.osc, s.voices) = (osc, 1);
        // 握る間に音程が跳ね上がり、潰れ切って止まる
        adsr(s, 0.006, 0.16, 0.35, 0.012);
        s.env2 = EnvParams {
            attack: rise,
            decay: 0.1,
            sustain: 0.6,
            release: 0.02,
        };
        s.mods = vec![route(ModSrc::Env2, ModDst::Pitch, up as f32)];
        match kind {
            // のこぎり波に細かい震え (くっついては滑る動き) を足し、共鳴も音程と一緒に上げる
            0 => {
                (s.filter.mode, s.filter.cutoff, s.filter.reso) = (FilterMode::Bp, 1800.0, 0.6);
                s.lfo1 = LfoParams {
                    rate: 70.0,
                    wave: LfoWave::Triangle,
                    ..Default::default()
                };
                s.mods.extend([
                    route(ModSrc::Lfo1, ModDst::Pitch, 0.5),
                    route(ModSrc::Lfo1, ModDst::Amp, 0.35),
                    route(ModSrc::Env2, ModDst::Cutoff, 1.0),
                ]);
            }
            // 細いパルスと息のノイズを、ゴムの胴の共鳴に通す
            1 => {
                (s.duty, s.noise, s.noise_decay, s.noise_floor) = (0.3, 0.15, 0.05, 0.3);
                (s.filter.mode, s.filter.cutoff, s.filter.reso) = (FilterMode::Bp, 3000.0, 0.45);
            }
            // 比 2 の変調を、音程と一緒に深くする
            _ => {
                (s.fm_ratio, s.fm_index) = (2.0, 0.6);
                s.mods.push(route(ModSrc::Env2, ModDst::Fm, 1.8));
            }
        }
    });
    (inst, up, vol)
}

/// 差し込む 1 音: (拍, 長さ, 高さ, 強さ)
type Hit = (f64, f64, Vec<crate::score::Pitch>, Option<u8>);

/// `at` 小節目から 4 小節の clip に `hits` を並べて置く
fn put_hits(b: &mut Builder, track: &str, at: u32, hits: Vec<Hit>) {
    let from = (at - 1) as f64 * 4.0;
    let (mut toks, mut now) = (vec![], from);
    for (t, dur, pitches, vel) in hits {
        if t > now + 1e-6 {
            toks.push(Token::Rest { dur: t - now });
        }
        toks.push(Token::Note {
            pitches,
            dur,
            vel,
            tie: false,
        });
        now = t + dur;
    }
    if from + 16.0 > now + 1e-6 {
        toks.push(Token::Rest {
            dur: from + 16.0 - now,
        });
    }
    let c = b.notes(&format!("fb_{track}{at}"), ".:1");
    b.clips.get_mut(&c).unwrap().notes = Some(NoteSeq(toks));
    b.put(track, &c, at, 4);
}

/// オルゴール: 片持ちの櫛歯の第 2 部分音 (基音の約 6.3 倍) を頭だけに付けた、細い FM のベル
fn orgel() -> Instrument {
    fm("algo: 5, voices: 6, key_scale: 0.6, \
        op1_ratio: 6.27, op1_level: 0.08, op1_attack: 0.001, op1_decay: 0.06, op1_sustain: 0, op1_release: 0.05, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 0.8, op2_sustain: 0, op2_release: 0.5, \
        op3_ratio: 1, op3_level: 0, \
        op4_ratio: 2, op4_level: 0.1, op4_attack: 0.001, op4_decay: 0.2, op4_sustain: 0, op4_release: 0.2")
}

/// `track` の音源を替え、音量 (とそのオートメーション) に `gain` を掛ける
fn revoice(b: &mut Builder, track: &str, inst: Instrument, gain: f32) {
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) else {
        return;
    };
    t.inst = inst;
    t.volume *= gain;
    for c in &mut t.clips {
        if c.param.as_deref() != Some("volume") {
            continue;
        }
        let mut clip = b.clips[&c.clip].clone();
        for x in clip.env.iter_mut().flat_map(|e| &mut e.0) {
            // `REST` (トラックの音量に戻す印) は掛けない
            if x.1 != REST {
                x.1 *= gain;
            }
        }
        c.clip = format!("{}_kw_{track}", c.clip);
        b.clips.insert(c.clip.clone(), clip);
    }
}

/// kawaii 型の主旋律・アルペジオ・きらきらの音色 ([`kawaii`])
fn toy_voices(b: &mut Builder, p: &Plan) {
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "lead") else {
        return;
    };
    let old = match &t.inst {
        Instrument::Synth(s) if s.filter.mode == FilterMode::Formant => CHOP_VOL,
        Instrument::Synth(s) if s.preset == Some(Preset::FmBell) => LEAD_VOL * BELL_GAIN,
        _ => LEAD_VOL,
    };
    t.fx = lead_chain();
    let square = synth(Some(Preset::ChipSquare), |s| {
        lead_shape(s);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp24, 4000.0);
    });
    revoice(b, "lead", square, LEAD_VOL * SQUARE_GAIN / old);
    if Rng::new(p.seed, "kawaii:future-bass:arp").chance(0.5) {
        revoice(b, "arp", fm_marimba_cut(), MARIMBA_ARP_GAIN);
    } else {
        revoice(b, "arp", arp_inst(Preset::ChipSquare), 1.0);
    }
    revoice(b, "sparkle", orgel(), ORGEL_GAIN);
}

/// 明るい曲を kawaii 型にする (`mixed` の最後): 主旋律を丸い矩形波 (木琴の重ねは [`lead_marimba`])、アルペジオを木琴か矩形波、
/// きらきらをオルゴールに替え、コイン・キュッ・跳ねる音を足す。ドロップの前のテープストップは `SoundDef::tape_on`。打点・切り方・鍵盤は
/// 変えない。足すトラックは末尾 (ほかの音源の乱数の種を動かさない)。明るさは主旋律と和声だけで決まるので、足した音では動かない。
/// ほかの曲の一部にも、曲に合わせた音 1 つ (`chop` かキュッ) と跳ねる音を、同じ置き方で少なめに差し込む (31.2)
fn kawaii(b: &mut Builder, p: &Plan) {
    let mut d = b.clone().finish(p);
    let lead = stats::expand(&d, "lead");
    // 上物の鳴る小節 (`future_bass_kawaii` と同じ数え方)
    let ups = ["arp", "sparkle", "lead2", "pad2", "keys"].map(|t| {
        let bars = stats::expand(&d, t).into_iter().map(|e| bar_of(e.beat));
        bars.collect::<std::collections::BTreeSet<u32>>()
    });
    cut_16th(&mut d);
    let bright = stats::brightness(&d).score;
    let cute = Rng::new(p.seed, "kawaii:future-bass").chance(kawaii_share(bright));
    let mut pick = Rng::new(p.seed, "chops:future-bass");
    if cute {
        toy_voices(b, p);
    } else if !pick.chance(CHOP) {
        return;
    }

    // 残響の代わりに薄いエコー (トラックごとのリバーブを増やさない)
    let small = |hp: f32| {
        let echo = fx!(Delay {
            time: 0.75,
            feedback: 0.2,
            mix: 0.15,
            lowcut: 600.0
        });
        vec![fx!(Eq { hp: hp }), echo]
    };
    let squeaks = if cute {
        let mut rng = Rng::new(p.seed, "kawaii:future-bass:squeak");
        rng.chance(SQUEAK).then(|| squeak(rng.below(3)))
    } else {
        // キュッは明るい曲だけ
        (bright >= 0.0 && pick.chance(CHOP_SQUEAK)).then(|| squeak(pick.below(3)))
    };
    let deg = |deg: i32| crate::score::Pitch::Degree {
        deg,
        acc: 0,
        oct: 0,
    };
    // 句の終わりの音の、繰り返す高さと最後に上がる高さ (和音の度数)
    let (mut low, mut high) = (vec![deg(5)], vec![deg(8)]);
    // コイン: 細くない矩形波の短い 2 音 (和音の 5 度 → 根音の 4 度上がり)
    let coin = |cutoff: f32| {
        synth(Some(Preset::ChipSquare), |s| {
            adsr(s, 0.001, 0.22, 0.0, 0.05);
            (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, cutoff);
        })
    };
    let tail = if cute { "coin" } else { "chop" };
    // 最後の粒が 2 音 (コイン) か
    let mut pair = true;
    if cute {
        let follow = (Follow::ChordScale, 1);
        b.track(tail, coin(5000.0), COIN_VOL, 0.4, small(600.0), follow);
    } else if squeaks.is_none() {
        // どちらも `tracks` が必ず足す
        let inst = |b: &Builder, name: &str| {
            let t = b.tracks.iter().find(|t| t.name == name);
            t.unwrap().inst.clone()
        };
        let mut voice = inst(b, "lead");
        let sung = matches!(&voice, Instrument::Synth(s) if s.filter.mode == FilterMode::Formant);
        let (inst, vol, follow) = if sung {
            // 声の主旋律の曲は、同じ声の短い切れ端
            pair = false;
            if let Instrument::Synth(s) = &mut voice {
                adsr(s, 0.004, 0.12, 0.3, 0.04);
            }
            (voice, VOICE_CUT_VOL, (Follow::ChordScale, 0))
        } else if pick.chance(0.5) {
            // ドロップの和音の音色を短く切り、最後だけ転回を上げる
            pair = false;
            (low, high) = ([1, 3, 5].map(deg).to_vec(), [3, 5, 8].map(deg).to_vec());
            let mut stab = inst(b, "chords");
            if let Instrument::Synth(s) = &mut stab {
                adsr(s, 0.003, 0.12, 0.0, 0.05);
                s.filter.cutoff = 3000.0;
            }
            (stab, STAB_VOL, (Follow::Chord, 1))
        } else {
            // 角を丸めて 1 オクターブ下げたコイン
            (coin(1600.0), SOFT_COIN_VOL, (Follow::ChordScale, 0))
        };
        b.track(tail, inst, vol, 0.4, small(400.0), follow);
    }
    b.track(
        "hop",
        blip(),
        HOP_VOL,
        -0.4,
        small(400.0),
        (Follow::None, 0),
    );
    if let Some((inst, _, vol)) = &squeaks {
        b.track(
            "squeak",
            inst.clone(),
            vol * if cute { 1.0 } else { CHOP_SQUEAK_GAIN },
            0.25,
            vec![fx!(Eq { hp: 200.0 })],
            (Follow::None, 0),
        );
    }
    // 刻み: 曲の主な型から順に、粒が主旋律の打点と 3 拍目のスネアに重ならない所 (`starts` は小節の中の 16 分) を探す。主旋律の
    // 打点をまたがない所、8 分の頭から入る所、後ろの順に選ぶ
    let mut rng = Rng::new(p.seed, "kawaii:future-bass:stutter");
    let mut pats = STUTTERS;
    pats.rotate_left(rng.below(STUTTERS.len()));
    let busy = |t: f64| lead.iter().any(|e| (e.beat - t).abs() < 0.25 - 1e-6);
    let stutter = |bar: u32, starts: std::ops::Range<usize>, tail: bool| -> Option<Vec<f64>> {
        let at = |q: usize| (bar - 1) as f64 * 4.0 + q as f64 / 4.0;
        pats.iter().find_map(|pat| {
            let fits = starts.clone().filter_map(|q| {
                let hits: Vec<usize> = pat.match_indices('x').map(|(i, _)| q + i).collect();
                let (a, z) = (hits[0], hits[hits.len() - 1]);
                let free = z < 16 && hits.iter().all(|&h| h != 8 && !busy(at(h)));
                (free && !(tail && busy(at(z + 1)))).then(|| {
                    let over = (a..z).filter(|&h| busy(at(h))).count();
                    ((over, q % 2, 16 - q), hits.iter().map(|&h| at(h)).collect())
                })
            });
            fits.min_by_key(|x: &(_, Vec<f64>)| x.0).map(|x| x.1)
        })
    };
    let chords = stats::chord_seq(&d);
    for s in p.secs.iter().filter(|s| s.part == Part::Drop) {
        for at in (s.at..s.end()).step_by(4) {
            if at + 4 > s.end() || p.kime.is_some_and(|k| (at..at + 4).contains(&k)) {
                continue;
            }
            let free = |bar: u32| ups.iter().filter(|u| u.contains(&bar)).count() < 4;
            // 句の終わりの小節の、主旋律が 8 分以上休む所 (後ろの拍から探す)
            let last = (at + 2) as f64 * 4.0;
            let hit = |q: usize| {
                let t = last + q as f64 / 4.0;
                let near = |e: &stats::Ev| e.beat > t - 0.25 - 1e-6 && e.beat < t + 0.5 - 1e-6;
                !lead.iter().any(near)
            };
            let one = || {
                let q = [12, 10, 6, 2].into_iter().find(|&q| hit(q))?;
                Some(vec![last + q as f64 / 4.0])
            };
            let many = rng.chance(STUTTER).then(|| stutter(at + 3, 0..16, true));
            if let Some(ts) = many.flatten().or_else(one)
                && free(at + 3)
            {
                let (end, n) = (ts[ts.len() - 1], ts.len());
                let vel = |t: f64| match t == end {
                    _ if n == 1 => None,
                    true => Some(STUTTER_VEL.1),
                    false => Some(STUTTER_VEL.0),
                };
                // キュッの曲は、8 小節の句の終わりをコインの代わりにキュッにする。kawaii 型でない曲は 8 小節の句の終わりだけ
                let phrase = (at - s.at) % 8 == 4;
                match &squeaks {
                    _ if !cute && !phrase => {}
                    Some((_, up, _)) if phrase => {
                        // 跳ね上がった先が和音の根音 (最後の 1 つの前は 4 度下) に届く高さから始める
                        let bar: Vec<_> = chords.iter().filter(|c| c.0 == at + 3).collect();
                        let root = bar[((end - last) / 4.0 * bar.len() as f64) as usize].1;
                        let top = p.root + 30 + (root - 6).rem_euclid(12) - up;
                        let note = |&t: &f64| {
                            let low = if t == end { 0 } else { 5 };
                            let dur = if n == 1 { 0.375 } else { CUT };
                            (t, dur, vec![degree(top - low, p.root, p.scale)], vel(t))
                        };
                        put_hits(b, "squeak", at, ts.iter().map(note).collect());
                    }
                    // 刻みは 5 度を繰り返し、最後の 1 つで根音へ上がる
                    _ => {
                        let tone = |&t: &f64| match t == end && !pair {
                            true => (t, CUT, high.clone(), vel(t)),
                            false => (t, 0.125, low.clone(), vel(t)),
                        };
                        let mut hits: Vec<Hit> = ts.iter().map(tone).collect();
                        if pair {
                            let to = (at + 3) as f64 * 4.0;
                            let dur = 0.5f64.min(to - end - 0.125);
                            hits.push((end + 0.125, dur, high.clone(), vel(end)));
                        }
                        put_hits(b, tail, at, hits);
                    }
                }
            }
            // 跳ねる音: 句の前半 (きらきらの無い 4 小節) の 2・3 小節目で、1 拍以上空く主旋律の音を 8 分遅れて
            // 1 オクターブ上で追いかける。刻む句では、最初に型の入る 1 音を同じ高さで刻む (だんだん弱く)
            if (at - s.at) % 8 != 0 || !free(at + 1) || !free(at + 2) {
                continue;
            }
            let (from, to) = (at as f64 * 4.0, (at + 2) as f64 * 4.0);
            let mut many = rng.chance(STUTTER);
            let mut hits: Vec<Hit> = vec![];
            for (i, e) in lead.iter().enumerate() {
                let next = lead.get(i + 1).map_or(f64::MAX, |n| n.beat);
                if e.beat < from - 1e-6 || e.beat > to - 1.0 + 1e-6 || next - e.beat < 1.0 - 1e-6 {
                    continue;
                }
                let t = e.beat + 0.5;
                if hits.last().is_some_and(|h| h.0 > t - 1.0 + 1e-6) {
                    continue;
                }
                let q = (t.rem_euclid(4.0) * 4.0).round() as usize;
                let ts = many.then(|| stutter(bar_of(t), q..q + 1, false)).flatten();
                many &= ts.is_none();
                let up = if e.midi + 12 > HOP_TOP { 0 } else { 12 };
                let pitch = vec![degree(e.midi + up, p.root, p.scale)];
                match ts {
                    Some(ts) => hits.extend(ts.iter().enumerate().map(|(k, &t)| {
                        let vel = STUTTER_VEL.1.saturating_sub(8 * k as u8);
                        (t, CUT, pitch.clone(), Some(vel))
                    })),
                    None => hits.push((t, CUT, pitch, None)),
                }
            }
            if !hits.is_empty() {
                put_hits(b, "hop", at, hits);
            }
        }
    }
}

/// 拍の小節 (1 始まり)
fn bar_of(beat: f64) -> u32 {
    (beat / 4.0).floor() as u32 + 1
}

/// 跳ねる音の高さの上限 (C7)
const HOP_TOP: i32 = 96;

/// kawaii 型の主旋律に木琴を薄く重ねる (`finish` で、16 分に切った後の譜面を写す。`lead_pluck`)
fn lead_marimba(s: &mut crate::score::Draft) {
    let Some(lead) = s.tracks.iter().find(|t| is_kawaii(t)) else {
        return;
    };
    let clips = lead.clips.iter();
    let clips = clips.filter(|c| c.param.is_none() && !stats::is_harm(&c.clip));
    let clips = clips.cloned().collect();
    s.tracks.push(crate::score::Track {
        name: "lead_pluck".into(),
        inst: fm_marimba_cut(),
        volume: LEAD_MARIMBA_VOL,
        pan: 0.0,
        fx: vec![fx!(Eq { hp: 400.0 })],
        clips,
    });
}

/// ベースの候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/future-bass.md 26 章)
type Bass = (Preset, f64, f32, fn(&mut SynthParams));

/// サブの候補。どれも 1 声・広がり 0 で、基音 1 本が主
const SUBS: &[Bass] = &[
    // サイン波
    (Preset::SubBass, 0.6, 0.22, |s| {
        adsr(s, 0.004, 0.3, 0.85, 0.08);
        s.filter.cutoff = 150.0;
    }),
    // 三角波: 奇数倍音が薄く乗る
    (Preset::SubBass, 0.2, 0.269, |s| {
        adsr(s, 0.004, 0.3, 0.85, 0.08);
        (s.osc, s.filter.cutoff) = (Wave::Triangle, 400.0);
    }),
    // 頭の打撃: 出だしの 30 ms だけ 1 オクターブ上から落ちる
    (Preset::SubBass, 0.2, 0.22, |s| {
        adsr(s, 0.004, 0.3, 0.85, 0.08);
        s.filter.cutoff = 300.0;
        s.env2 = EnvParams {
            attack: 0.001,
            decay: 0.03,
            sustain: 0.0,
            release: 0.02,
        };
        s.mods.push(ModRoute {
            src: ModSrc::Env2,
            dst: ModDst::Pitch,
            depth: 12.0,
        });
    }),
];

/// サブの上に重ねる音 (`bass_hi`) の候補
const BASS_HIS: &[Bass] = &[
    // 細い saw
    (Preset::SynthBass, 0.4, BASS_HI_VOL, |s| {
        adsr(s, 0.003, 0.25, 0.6, 0.06);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp24, 1100.0);
    }),
    // 矩形: 中空
    (Preset::SynthBass, 0.25, 0.032, |s| {
        adsr(s, 0.003, 0.25, 0.6, 0.06);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp24, 1100.0);
        s.osc = Wave::Square;
    }),
    // プラック: フィルタで弾いてすぐ引く
    (Preset::UpliftPluckBass, 0.2, 0.207, |s| s.sub = 0.0),
    // リース: デチューンした 2 本のうなり
    (Preset::Reese, 0.15, 0.052, |s| {
        adsr(s, 0.003, 0.25, 0.8, 0.06);
        (s.sub, s.spread, s.glide) = (0.0, 0.0, 0.0);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp24, 1100.0);
    }),
];

/// 候補を専用の乱数 (`preset:future-bass:<track>`) で 1 つ選ぶ
fn pick_bass(seed: u64, track: &str, xs: &'static [Bass]) -> &'static Bass {
    let ws: Vec<(usize, f64)> = xs.iter().enumerate().map(|(i, c)| (i, c.1)).collect();
    let i = *Rng::new(seed, &format!("preset:future-bass:{track}")).weighted(&ws);
    crate::compose::sound::timbre(track, xs, i, |c| c.2)
}

/// 共通のホール
fn hall(mix: f32) -> FxSpec {
    fx!(Reverb {
        size: 0.8,
        mix: mix,
        predelay: 25.0,
        lowcut: 300.0,
        highcut: 9000.0
    })
}

/// サイン波を頭で 1 オクターブ下から跳ね上げる短い音
fn blip() -> Instrument {
    synth(None, |s| {
        s.osc = Wave::Sine;
        adsr(s, 0.001, 0.07, 0.0, 0.04);
        s.env2 = EnvParams {
            attack: 0.001,
            decay: 0.05,
            sustain: 0.0,
            release: 0.02,
        };
        s.mods.push(ModRoute {
            src: ModSrc::Env2,
            dst: ModDst::Pitch,
            depth: -12.0,
        });
    })
}

/// リードの音量と、FM のベルの倍率
const LEAD_VOL: f32 = 0.2;
const BELL_GAIN: f32 = 0.723;

/// リードのエフェクト
fn lead_chain() -> Vec<FxSpec> {
    vec![
        fx!(Eq {
            hp: 300.0,
            mid: 2.0,
            mid_freq: 2500.0
        }),
        sidechain(5.0, LEAD_DUCK.0, 2.0, 150.0),
        fx!(Delay {
            time: 0.75,
            feedback: 0.3,
            mix: 0.2,
            lowcut: 500.0
        }),
        hall(0.28),
    ]
}

/// リードの包絡: 頭で音程を下からしゃくる
fn lead_shape(s: &mut SynthParams) {
    s.voices = 3;
    adsr(s, 0.004, 0.3, 0.55, 0.2);
    s.env2 = EnvParams {
        attack: 0.001,
        decay: 0.07,
        sustain: 0.0,
        release: 0.05,
    };
    s.mods.push(ModRoute {
        src: ModSrc::Env2,
        dst: ModDst::Pitch,
        depth: -1.5,
    });
}

/// アルペジオの音色 (頭で音程が上がる短いプラック)
fn arp_inst(arp: Preset) -> Instrument {
    synth(Some(arp), |s| {
        adsr(s, 0.001, 0.16, 0.0, 0.1);
        s.voices = 4;
        // 矩形波は 24 dB/oct で角を丸める (柔らかい矩形波)
        if arp == Preset::ChipSquare {
            s.filter.mode = FilterMode::Lp24;
        }
        s.filter.cutoff = 2600.0;
        s.env2 = EnvParams {
            attack: 0.001,
            decay: 0.05,
            sustain: 0.0,
            release: 0.05,
        };
        s.mods.push(ModRoute {
            src: ModSrc::Env2,
            dst: ModDst::Pitch,
            depth: -1.0,
        });
    })
}

/// 音程のあるパートのトラック (`Hooks::tracks`)
fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "future-bass-sound");
    let mut alt = Rng::new(p.seed, "preset:future-bass");
    let lo = p.lead_oct;
    // サブ: 丸いサイン寄りのベース ([`SUBS`])。キックで深く沈める
    let &(pre, _, vol, shape) = pick_bass(p.seed, "bass", SUBS);
    b.track(
        "bass",
        synth(Some(pre), shape),
        vol,
        0.0,
        vec![fx!(Eq { hp: 28.0 }), sidechain(9.0, 8.0, 1.0, 140.0)],
        (Follow::Root, -2),
    );

    // パッド (ヴァース・ブレイク): 明るく広い
    b.track(
        "pad",
        synth(Some(Preset::WarmPad), |s| s.filter.cutoff = 2800.0),
        0.09,
        0.0,
        vec![
            fx!(Eq {
                hp: 220.0,
                low: -3.0,
                low_freq: 250.0
            }),
            hall(0.3),
            fx!(Width { amount: 1.7 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ブレイク): 空気のパッド / ガラスのパッドを 1 オクターブ上で薄く (曲ごと。専用の乱数)
    let pad2 =
        *Rng::new(p.seed, "preset:future-bass:pad2").pick(&[Preset::AirPad, Preset::GlassPad]);
    b.track(
        "pad2",
        synth(Some(pad2), |s| s.filter.cutoff = 4000.0),
        0.05,
        0.1,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -3.0,
                high_freq: 7000.0
            }),
            fx!(Width { amount: 1.8 }),
        ],
        (Follow::ChordNear, 1),
    );

    // うねるスーパーソーの和音 (ドロップの主役): ユニゾン 7 (描画の負荷の上限)、広がりはモノラル化で痩せない程度に。
    // 発音の頭で音程を 0.7 半音下からしゃくる (env2 → pitch)。ステップ型 LFO → 音量で刻み (型は曲ごと、深さは `rework` が
    // セクションごとに置く)。キックでは沈めない (キックが和音の打点に合うので、沈めると刻みの頭が消える。
    // ユーザーの指摘 2026-12-18。20.7)。3 拍目のクラップでだけ沈める
    let cut = (4200.0 + 1600.0 * rng.f()).round() as f32;
    let (rate, values, glide) = chord_wobble(&mut Rng::new(p.seed, "step:chords"));
    b.track(
        "chords",
        synth(Some(Preset::Supersaw), |s| {
            (s.unison, s.detune, s.spread, s.uni_mix) = (7, 0.18, 0.85, 0.75);
            adsr(s, 0.006, 0.4, 0.8, 0.18);
            s.filter.cutoff = cut;
            s.env2 = EnvParams {
                attack: 0.001,
                decay: 0.09,
                sustain: 0.0,
                release: 0.05,
            };
            s.mods.push(ModRoute {
                src: ModSrc::Env2,
                dst: ModDst::Pitch,
                depth: -0.7,
            });
            (s.step.rate, s.step.len, s.step.glide) = (rate, values.len() as u32, glide);
            s.step.values = values;
            s.mods.push(ModRoute {
                src: ModSrc::Step,
                dst: ModDst::Amp,
                depth: 0.0,
            });
        }),
        0.11,
        0.0,
        vec![
            fx!(Eq {
                hp: 180.0,
                mid2: -1.5,
                mid2_freq: 3000.0
            }),
            // クラップ (3 拍目) の瞬間に沈める
            duck("clap", CLAP_DUCK, 0.25),
            fx!(Delay {
                time: 0.75,
                feedback: 0.25,
                mix: 0.1,
                lowcut: 500.0
            }),
            hall(0.24),
            fx!(Width { amount: 1.8 }),
        ],
        (Follow::Chord, 0),
    );

    // アルペジオ (ドロップ): 上昇する明るいプラック (頭で音程が上がる)。音色は曲ごとに プラック / 柔らかい矩形波 (チップ風) /
    // ピチカート (kawaii future bass の上物。専用の乱数。20 章)
    let arp = *Rng::new(p.seed, "preset:future-bass:arp").pick(&[
        Preset::Pluck,
        Preset::ChipSquare,
        Preset::StringPizz,
    ]);
    b.track(
        "arp",
        arp_inst(arp),
        0.07,
        0.0,
        vec![
            fx!(Eq { hp: 400.0 }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.5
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

    // リード (和音のトップノートのフック): 明るい saw のリード (ユニゾン 3) か、ベル寄りの FM のプラック (曲ごと)。
    // 頭で音程を下からしゃくる (ピッチの上がるフレーズ)。3 声 (ハモリ)
    let (lead_p, lead_g) = *crate::compose::sound::pick_timbre(
        &mut alt,
        "lead",
        &[(Preset::TranceLead, 1.0), (Preset::FmBell, BELL_GAIN)],
    );
    let mut lead_fx = lead_chain();
    // 3 曲に 1 曲はボーカルチョップ風 (フォルマントのリード。22 章)。専用の乱数なので、ほかの曲とほかのパートは変わらない
    let mut chop = Rng::new(p.seed, "preset:future-bass:chop");
    if chop.below(3) == 0 {
        // エ・イの第 2 フォルマント (1.7〜1.9 kHz の 1.2〜1.4 倍) を前に。1 オクターブ上げて ([`raise_chop`]) 増えた 4 kHz より
        // 上は抑える
        lead_fx[0] = fx!(Eq {
            hp: 300.0,
            mid: 5.0,
            mid_freq: 2200.0,
            high: -3.0,
            high_freq: 5000.0
        });
        lead_fx.insert(0, growl::ott(CHOP_OTT));
        vocal_chop(b, "lead", &mut chop, CHOP_VOL, lead_fx, (Follow::None, lo));
    } else {
        b.track(
            "lead",
            synth(Some(lead_p), lead_shape),
            LEAD_VOL * lead_g,
            0.0,
            lead_fx,
            (Follow::None, lo),
        );
    }

    // オクターブ上の重ね (最後のドロップ): 細いプラックを薄く
    b.track(
        "lead2",
        synth(Some(Preset::TrancePluck), |s| {
            adsr(s, 0.002, 0.2, 0.15, 0.14);
            s.voices = 3;
        }),
        0.27,
        0.2,
        vec![
            fx!(Eq {
                hp: 700.0,
                high: -3.0,
                high_freq: 8000.0
            }),
            sidechain(6.0, 4.0, 2.0, 150.0),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (イントロ・ブレイクの主題): 全曲、普通に伸びる物理モデルのピアノ (ユーザーの決定 2026-12-29。29 章)。ビルドのロールだけ
    // リリースを切る ([`cut_rolls`])
    b.track(
        "keys",
        piano::physical_piano(),
        0.4,
        -0.1,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: 2.5,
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

    // ロングトーン (ビルド): ガラスのパッド / ストリングスのパッド (曲ごと。専用の乱数)
    let vox =
        *Rng::new(p.seed, "preset:future-bass:vox").pick(&[Preset::GlassPad, Preset::StringPad]);
    b.track(
        "vox",
        synth(Some(vox), |s| {
            adsr(s, 0.1, 0.6, 0.8, 0.4);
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

    // 高いベースの重ね (ドロップ): ベース ([`BASS_HIS`]) を 1 オクターブ上で細く (サブの上の芯。kawaii future bass の作り。20 章)
    let &(pre, _, vol, shape) = pick_bass(p.seed, "bass_hi", BASS_HIS);
    b.track(
        "bass_hi",
        synth(Some(pre), shape),
        vol,
        0.0,
        vec![fx!(Eq { hp: 90.0 }), sidechain(9.0, 8.0, 1.0, 140.0)],
        (Follow::Root, -1),
    );

    // きらきらの上物 (グロッケン風のベル): 2 オクターブ上の短い FM のベル。静かな導入・ブレイクで前に、ドロップは句の後半だけ
    // 和音の上で (`sparkle`。20 章)
    b.track(
        "sparkle",
        synth(Some(Preset::FmBell), |s| {
            adsr(s, 0.001, 0.35, 0.0, 0.3);
            s.voices = 4;
        }),
        SPARKLE_VOL,
        0.25,
        vec![
            fx!(Eq { hp: 1200.0 }),
            sidechain(4.0, 4.0, 2.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.35,
                mix: 0.25,
                lowcut: 1500.0
            }),
            hall(0.3),
        ],
        // 単音の上物なので、スケールに無い構成音 (セカンダリードミナントの 3 度など) は近くのスケール内の音に
        (Follow::ChordScale, 2),
    );

    // 水滴の音 (区間の終わりの合いの手): サイン波を頭で 1 オクターブ下から跳ね上げる短い音 (`drip`。20 章)
    b.track(
        "drip",
        blip(),
        DRIP_VOL,
        -0.3,
        vec![fx!(Eq { hp: 400.0 }), hall(0.35)],
        (Follow::None, 2),
    );
    for &(name, text) in SPARKLES.iter().chain([&DRIP]) {
        b.notes(name, text);
    }

    for &(name, text) in PATTERNS.iter().chain(FB_PERCS) {
        b.notes(name, text);
    }
}

/// 高いベースの重ね・きらきらの上物・水滴の音の音量 ([`tracks`])
const BASS_HI_VOL: f32 = 0.05;
const SPARKLE_VOL: f32 = 0.11;
const DRIP_VOL: f32 = 0.07;
/// ボーカルチョップ風のリードの音量と、頭に挿す OTT の深さ (母音ごとの音量の差をならし、息の高域を出す)
const CHOP_VOL: f32 = 0.25;
const CHOP_OTT: f32 = 0.3;

/// きらきらの上物の型 (1 小節、follow: chord。曲ごとに 1 つ): 2 拍目の 16 分と 4 拍目の下りの粒 / 8 分の上下
const SPARKLES: &[(&str, &str)] = &[
    ("fb_sp1", ".:4 8:16 . 5 . .:4 9:16 8 5 3"),
    ("fb_sp2", "8:8 . 5 . 9 . 8 5"),
];

/// 水滴の音 (4 小節。最後の小節の 4 拍目の裏に 2 粒。4 小節の区切りの頭から置く)
const DRIP: (&str, &str) = ("fb_drip", ".:1 .:1 .:1 .:2 .:4 .:8 5:16 8");

/// きらきらの上物と水滴の音を置く (`rework` から): 静かな導入 (イントロ)・ブレイクは全部、ドロップは 8 小節の句の後半 4 小節だけ
/// (アルペジオ・リードと全部を同時に鳴らさない)。水滴はイントロ・ブレイクの最後の小節。型は曲ごと (乱数 `<rng_name>-sparkle`)
fn sparkles(b: &mut Builder, p: &Plan) {
    let clip = Rng::new(p.seed, &format!("{}-sparkle", p.genre.rng_name()))
        .pick(SPARKLES)
        .0;
    for s in &p.secs {
        match s.part {
            Part::Intro | Part::Break => {
                b.put("sparkle", clip, s.at, s.bars);
                if s.bars >= 4 {
                    b.put("drip", DRIP.0, s.end() - 4, 4);
                }
            }
            Part::Drop => {
                for k in (0..s.bars).filter(|k| k % 8 >= 4) {
                    b.put("sparkle", clip, s.at + k, 1);
                }
            }
            _ => {}
        }
    }
}

/// 和音とキックの型 (follow: chord)。`fb_*` は 9 度入り、`fb_*7` は短 9 度になる区間の 4 和音 (`safe_ninths`)
const PATTERNS: &[(&str, &str)] = &[
    // 長く伸ばす (ステップ型 LFO が刻む): 2 分 + 2 分
    ("fb_hold", "[1 3 5 7 9]:2 [1 3 5 7 9]:2"),
    ("fb_hold7", "[1 3 5 7]:2 [1 3 5 7]:2"),
    // 3+3+2 (付点 4 分 2 つ + 4 分)
    ("fb_332", "[1 3 5 7 9]:4. [1 3 5 7 9]:4. [1 3 5 7 9]:4"),
    ("fb_3327", "[1 3 5 7]:4. [1 3 5 7]:4. [1 3 5 7]:4"),
    // 1 拍目と 2 拍目の裏の押し、3 拍目から伸ばす
    ("fb_push", "[1 3 5 7 9]:4. [1 3 5 7 9]:8 [1 3 5 7 9]:2"),
    ("fb_push7", "[1 3 5 7]:4. [1 3 5 7]:8 [1 3 5 7]:2"),
];

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章): FX なしの境界が入れる前から 30% を下回るので
/// 空いている境界には足さず (`at` は空)、既存の短いリバースシンバルの置き換え (`swap`) とリバーブのスローだけ。型の表は控えめの土台
const SPACE: SpaceDef = SpaceDef {
    at: &[],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Half, Role};

/// 型 1 のイントロ: キック抜き。豊かなコード (プラック・鍵盤)・薄い FX (表。ドラムとベースを抜く。issue #7)
const INTRO_CHORDS: &[Role] = &[Role::Chords, Role::Lead, Role::Arp, Role::Fx];
/// 型 2 のイントロ: プラック・アルペジオと薄いビート (キックとベースを抜き、ハーフタイムのハットと 3 拍目のクラップ)
const INTRO_BEAT: &[Role] = &[
    Role::Hat,
    Role::Clap,
    Role::Chords,
    Role::Lead,
    Role::Arp,
    Role::Fx,
];
/// 型 1 のアウトロ: ドラム (とベース・主旋律) を抜き、コードの残響で静かに終わる
const OUTRO_CHORDS: &[Role] = &[Role::Chords, Role::Fx];
/// 型 2 のアウトロ: プラックと和音で終わる (ドラムとベースを抜く)
const OUTRO_PLUCK: &[Role] = &[Role::Chords, Role::Lead, Role::Arp, Role::Fx];

const S: FormSec = FormSec::DEFAULT;

/// 型 2 のドロップ 2 の呼び名 (前半のリズムを半分にする行。[`halve_hats`] が読む)
const HALVE: &str = "ドロップ 2 (転調 or 変化)";

/// 型 2 のドロップ 2 ([`HALVE`] の行) の前半: ハットを 8 分だけにする (16 分の刻み・ロールを外す。回答では前半のリズムを半分の密度にし、
/// 後半で全部を出す。読み方は憶測)。ハットのロールの後に呼ぶ
fn halve_hats(b: &mut Builder, p: &Plan) {
    for s in p
        .secs
        .iter()
        .filter(|s| s.tpl.is_some_and(|t| t.name == HALVE))
    {
        let Some((_, mid, _)) = crate::compose::form::half_of(p, s) else {
            continue;
        };
        let e = mid.min(s.end());
        if s.at >= e {
            continue;
        }
        crate::compose::form::cut(b, "hat", s.at, e);
        // 3 連のロールの型は長さが整数の小節にならず `cut` が残すので、ここで外す
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "hat") {
            t.clips
                .retain(|c| c.param.is_some() || !(s.at..e).contains(&c.at.bar));
        }
        b.put("hat", "eighths", s.at, e - s.at);
    }
}

/// ビルドの最後の 1 拍〜1 小節の無音 (拍と重み。回答 4 章では 1 小節 (または 2 拍)。重みは憶測)
const STOP: &[(u8, f64)] = &[(4, 0.4), (2, 0.4), (1, 0.2)];

/// 構成の雛形 (構成の回答 5 回目「1. Future Bass」の表。docs/genres/future-bass.md 18 章)。型 1・型 2 の割合 (約 80 / 20 %)。
/// ビルド 2 の「4 小節 (2 割)」は 4 小節のセクション (段 C) まで 8 小節だけ。イントロ・アウトロは表のとおり 4 つ打ちをやめ、
/// `plays` でキック (とベース) を抜く (issue #7、ユーザーの決定 2026-12-19。セットアップも続く行に合わせる `setup_follow`)。
/// ドロップ 2 の作り変え: 前半は和音のうねりを速く ([`lfo_phrases`])。後半にリードをオクターブ上げてアルペジオを加える点は
/// 今の編曲がすでにしている (1 オクターブ上の重ね `lead2` は最後のドロップの後半 (16 小節の行は全体)、アルペジオはどのドロップにも頭から)
const FORMS: &[FormTemplate] = &[
    // 型 1: メロディック・エモーショナル型 (約 80 %)
    FormTemplate {
        weight: 0.8,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ (コード / プラック)",
                bars: &[(8, 0.6), (16, 0.4)],
                energy: (2, 2),
                plays: Some(INTRO_CHORDS),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ヴァース (A メロ)",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (2, 3),
                ..S
            },
            // 1 小節 (または 2 拍) の無音 + ワンショット (確率は今の 0.6)
            FormSec {
                part: Part::Build,
                name: "ビルドアップ",
                bars: &[(8, 0.8), (16, 0.2)],
                energy: (4, 4),
                gap: 0.6,
                gap_beats: STOP,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "ドロップ 1 (スーパーソー & サイドチェイン)",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (5, 5),
                ..S
            },
            // ドラムを外し、コードと主旋律のかけら
            FormSec {
                part: Part::Break,
                name: "ブレイク / ヴァース 2",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 3),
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
            FormSec {
                part: Part::Drop,
                name: "ドロップ 2 (作り変え / 強化)",
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (5, 5),
                half: Some(Half { plays: None }),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (2, 2),
                plays: Some(OUTRO_CHORDS),
                ..S
            },
        ],
    },
    // 型 2: カワイイ・フューチャーベース / ゲーム系 (約 20 %)
    FormTemplate {
        weight: 0.2,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (2, 3),
                plays: Some(INTRO_BEAT),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ヴァース",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルド",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (4, 4),
                gap: 0.6,
                gap_beats: STOP,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "ドロップ 1",
                bars: &[(16, 0.8), (32, 0.2)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイク (ピアノ / オルゴール)",
                bars: &[(8, 0.6), (16, 0.4)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルド 2",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (4, 4),
                gap: 1.0,
                gap_beats: STOP,
                ..S
            },
            // 前半はリズムを半分に (ハットを 16 分の刻みとロールから 8 分へ。`halve_hats`。憶測)、後半で全開
            FormSec {
                part: Part::Drop,
                name: HALVE,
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
                plays: Some(OUTRO_PLUCK),
                ..S
            },
        ],
    },
];
