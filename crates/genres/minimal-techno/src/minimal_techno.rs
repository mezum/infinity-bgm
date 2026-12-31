//! ジャンル minimal-techno の値 (登録簿の項目。docs/genres/minimal-techno.md)
//!
//! ミニマルテクノ: 音数が極端に少ない。短いクリック / ブリップの 1〜2 小節のリフが、カットオフの遅い動きとステップ型 LFO・
//! 1 音の抜き差しで少しずつ変わる (旋律らしい旋律は無い)。乾いた短いキック (キット `psy` の 8 分以内で切れるキック) と
//! 細いハット、サブに近い短いベース、和音はほぼ無い (1 音か空虚 5 度のスタブを 1〜2 小節に 1〜3 発)。空間はディレイと
//! リバーブの余韻で作り、パッド・アルペジオはドロップ・ヴァースに置かない (山と谷の編成の差が小さい)。ドロップの主役は主音だけの
//! 1 小節のループ (`stab_loop`。主題は最後でないドロップでは後半から。docs/genres/minimal-techno.md 10 章)。
//! 土台は peaktime.rs (漸進型の構成・`tracks` で全トラックを作る形) と detroit_techno.rs (主題の数値の型・ライドの型 `RIDES`)。

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo, Motion, OFF2,
    OutroKind, Part, Perc, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef,
};
use crate::compose::backing::turn_riff;
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::sound::step::{StepDef, StepPart};
use crate::compose::sound::{Alt, delay, duck, fx, pick_alt, sidechain, synth};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Draft, Follow, Instrument, Placement, Pos};
use crate::synth::{DrumKind, DrumKit, ModDst, ModRoute, ModSrc, Preset, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("minimal-techno"),
    label: "Minimal Techno",
    blurb: "音数を絞り、少しずつ変化させるテクノ (124〜130 BPM)\n・主音だけの 1 小節の短いループを、フィルタの動きで少しずつ変える\n・乾いた短いキックと細いハット、和音はほぼ無い\n・ディレイとリバーブの余韻で空間を作る",
    aliases: &["minimaltechno"],
    genre: Some(Genre::MinimalTechno),
    group: super::Group::Techno,
    seed_salt: 29,
    // docs/new_genres.md N3.15 (125〜130 [W13])
    bpm: (124.0, 130.0),
    family: Family::Dance,
    // 短調・ドリアが主、ミクソリディアで少し明るい曲も (N3.15)
    scales: &[
        (Scale::Minor, 0.5),
        (Scale::Dorian, 0.3),
        (Scale::Mixolydian, 0.2),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 1.9,
    themes: &[("city", 2.0), ("time", 2.5), ("nature", 1.0)],
    feel_energy: -0.2,
    theme: crate::compose::melody::ThemeDef {
        style: &MINIMAL,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.7,
        },
        // 頭の小節のリズムを散らす型 (docs/melody.md 6.25): 拍の間の 3 連打・1 小節 3〜4 音の隙間の多い形・16 分の裏。割り当ては類推
        grids: &[
            ".xxx....x---....",
            "x-....x-.....x-.",
            "..x-....x-...x-.",
            "x-.x-.....x-.x-.",
            ".x-..x-...x-.x-.",
            "x-...x-.x---..x-",
            ".x-...x-x---.x-.",
            "x-....x-..x-....",
        ],
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Progressive,
        // DJ 用のイントロは長め
        intro: (0.1, 0.4, 0.5),
        // ドロップ直前の無音はほぼ無い (平らな形)
        gap: 0.05,
        gap_fills: &[(GapFill::Kick, 0.6), (GapFill::Swell, 0.4)],
        long_swell: false,
        // 漸進型で山を低く: 谷はキックを残すヴァースが主 (ブレイクは少なく短い)、ビルドは短め
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.4),
                (Arc::Three, 0.3),
                (Arc::Rising, 0.2),
                (Arc::Early, 0.1),
            ],
            verse16: 0.7,
            build16: 0.15,
            fake: 0.0,
            double: 0.3,
            tail_verse: 0.3,
            outro16: 0.7,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            valleys: &[
                (Valley::Groove16, 0.55),
                (Valley::Groove8, 0.3),
                (Valley::Br8, 0.15),
            ],
        }),
        intros: &[
            (IntroKind::DrumsFirst, 0.45),
            (IntroKind::FilterOpen, 0.3),
            (IntroKind::Standard, 0.15),
            (IntroKind::Teaser, 0.1),
        ],
        outros: &[
            (OutroKind::BeatOnly, 0.4),
            (OutroKind::Strip, 0.3),
            (OutroKind::FilterClose, 0.3),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // 短いブリップ: 拍の間に置く音 (ディープハウスの型)・裏の「ン・タタ」・付点 8 分・エレクトロのシンコペーション
        bass: &["bass_deep", "bass_electro", "bass_off16", "bass_dot8"],
        sparse: &["bass_deep", "bass_off16", "bass_electro"],
        dense: ("bass_electro", "bass_dot8"),
        fill: 0.25,
        accent_scale: 0.4,
        // 区切りのフィル: 控えめ (推測): タムは使わず、最後の 2 打とキック抜きを多めに
        fills: &[
            ("fill", 0.2),
            ("fill_cut", 0.8),
            ("fill_1", 0.2),
            ("fill_2", 0.5),
            ("fill_332", 0.3),
        ],
        accents: &[("stop", 0.5), ("332", 0.3), ("8th", 0.2)],
        // ドロップのハットも 8 分が主 (16 分を刻む曲は 1/5)
        drums: Some([MIN_HAT, HAT8, CLAP, OFF2, &[]]),
        setup_bass: "bass_off16",
        // 1 音〜空虚 5 度のスタブを 1〜2 小節に 1〜3 発 (`tracks` で登録)
        chords: &[STAB_ONE, STAB_TWO, STAB_DUB],
        arp: &["mt_arp_off", "mt_arp_dot"],
        // 乾いたクリック・リムの型 (`tracks` で登録) と detroit-techno のライドの 8 分の裏
        perc: &["mt_click", "mt_click2", "dt_ride_off"],
        intro_bass: &[
            ("bass_off16", 0.4),
            ("bass_deep", 0.4),
            ("bass_electro", 0.2),
        ],
    },
    harmony: HarmonyDef {
        hook_shapes: &[],
        // 和音の停滞が型。彩りは少しだけ
        colors: &[
            ("dorian IV", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        dim: 0.0,
        sus: 0.3,
        builds: &[
            ("tonic pedal", 0.3),
            ("hold", 0.25),
            ("drop loop", 0.2),
            ("short loop", 0.1),
            ("accel", 0.15),
        ],
        inversion: None,
        hook_colors: 0.3,
        lift: Lift::Never,
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: false,
        iv_over_v: false,
        build_no_dim: true,
        sus_seven: false,
    },
    progs: ProgDef {
        // 1 和音の停滞が主、時々 VII・IV・VI へ (各和音 2 小節以上)
        minor: &[
            ("1 | 1 | 1 | 1", "1 | 1 | 1 | 1"),
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
            ("1 | 1 | 7 | 7", "1 | 1 | 7 | 7"),
            ("1 | 1 | 4 | 4", "1 | 1 | 1 | 1"),
            ("1 | 1 | 1 | 1", "6 | 6 | 7 | 7"),
            ("1 | 1 | 6 | 6", "1 | 1 | 1 | 1"),
        ],
        major: &[
            ("1 | 1 | 1 | 1", "1 | 1 | 4 | 4"),
            ("1 | 1 | 7 | 7", "1 | 1 | 1 | 1"),
            ("1 | 1 | 4 | 4", "1 | 1 | 1 | 1"),
        ],
        phrygian: None,
        mixolydian: Some(&[
            ("1 | 1 | 7 | 7", "1 | 1 | 7 | 7"),
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
            ("1 | 1 | 4 | 4", "1 | 1 | 1 | 1"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        // 8 分以内で切れる乾いた短いキック (クリック強め)
        kit: DrumKit::Psy,
        // 定番 (psy) のほかは、今あるキットの一部の部品に替える (docs/genres/minimal-techno.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::House, 0.86)),
                    None,
                    Some((DrumKit::House, 0.7)),
                    Some((DrumKit::House, 0.7)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::Tr808, 0.84)),
                    None,
                    Some((DrumKit::Tr808, 0.8)),
                    Some((DrumKit::Tr808, 0.83)),
                ],
            ),
        ],
        kick_tune: KickTune::Root(32.0),
        chimes: (8, 14.0, -10.0, 1.0, 0.3),
        // 乾いた高いリム (クリック) / キットの低いリム / 短いライド
        percs: [
            Perc {
                kind: DrumKind::Rim,
                tune: Some(5.0),
                decay: Some(0.35),
                tone: Some(0.6),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                kit: true,
                tune: Some(-2.0),
                decay: Some(0.5),
                tone: Some(0.35),
            },
            Perc {
                kind: DrumKind::Ride,
                kit: true,
                decay: Some(0.4),
                tone: Some(0.55),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[Mo::M(Motion::Chorus), Mo::Off],
            chord_echoes: &[Echo::Dotted, Echo::Eighth],
            pad_textures: &[Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Dark],
        },
        // リフのジャンルは主旋律の層を足さない
        lead_layers: None,
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        // 細く暗めのハット、短いキックは少し控えめ。フィルの型でスネアの 16 分が減った分の高域を、
        // ハット・裏のオープンハット (どちらも +1.6 dB) で補う (`master_highs`)
        drum_mix: DrumMix {
            // `master_volume` を下げた分をキックとベースで 1.3 dB 戻す (19 章)
            kick: 0.35,
            backbeat: Backbeat::Clap,
            hat_tone: 0.4,
            hat_vol: 0.27,
            hat_lp: 9000.0,
            ohat_vol: 0.3,
            notch: true,
        },
        // ストレート〜弱いシャッフル 50 / 51.6 / 53.1 % (ハット・パーカッションだけ)
        swing: Some((&[32.0, 33.0, 34.0], &["hat", "perc"])),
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
        step: STEP,
        // 残響の共有 (docs/node_graph.md 段 7)。部屋の返りと送りの倍率は、残響の比を前のトラックごとのリバーブに揃えた値
        // ループとスタブのエコー (帰還 0.5) はリズムそのものなので自前
        share: Some(&crate::compose::sound::space::ShareDef {
            ret: (0.58, 0.7),
            scale: &[
                ("lead", 0.72, 1.0),
                ("lead2", 1.0, 0.85),
                ("perc", 1.0, 0.87),
            ],
            // パッドは残響ごとキックで沈むので自前 (ユーザーの決定 2026-12-24: ジャンル特有の残響は自前にする)
            own: &[
                ("pad", "reverb"),
                ("stab_loop", "delay"),
                ("chords", "delay"),
            ],
            ..crate::compose::sound::space::ShareDef::STD
        }),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: false,
        fall: false,
        bridge_arp: false,
        break_hat: true,
        build_lead: true,
        verse_tease: Tease::None,
        climax_shaker: false,
        intro_backbeat: true,
        lead_loops: true,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.3,
        long_rev: &[(8.0, 0.4), (4.0, 0.6)],
        rev_crash: 0.4,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.1, 0.0),
        downlift: false,
        chimes: (0.15, 0.25),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: None,
        arranged: Some(arranged),
        mixed: Some(mixed),
        finish: Some(finish),
        verse: Some(verse),
        drop: Some(drop),
        build: Some(build),
        instruments: None,
        orch: None,
    },
    space: Some(&SPACE),
    // 構成は表の雛形 (構成の回答 2 回目「3. Minimal Techno」。docs/genres/minimal-techno.md 14 章)
    form_templates: FORMS,
    // セットアップは続くイントロ (クリック & キック) の行に合わせ、ベースを鳴らさない。サブベースはヴァース 1 で初めて入る
    // (issue #6 の案 A)
    setup_follow: true,
    ..GenreDef::DEFAULT
};

/// ドロップのハット: 8 分が主 (先頭の `sixteenths` は共通の編曲が置く型。選ばれたときは 16 分のまま)
const MIN_HAT: &[&str] = &[
    "sixteenths",
    "eighths",
    "hat_8_push",
    "hat_8_gap",
    "eighths",
];

/// スタブ (follow: chord): 1 音 / 空虚 5 度を 2 小節に 1〜3 発。16 分と 8 分の頭だけで書く
const STAB_ONE: &str = "mtstab_one";
const STAB_TWO: &str = "mtstab_two";
const STAB_DUB: &str = "mtstab_dub";
const STABS: &[(&str, &str)] = &[
    (STAB_ONE, ".:8 [1 5]:16 . .:4 .:2 | .:1"),
    (STAB_TWO, ".:4 .:8 [1 5]:16 . .:2 | .:2 .:8 1:16 . .:4"),
    (STAB_DUB, ".:16 . [1 8] . .:4 .:2 | .:4 .:16 . [1 5] . .:2"),
];

/// アルペジオ (follow: chord): 8 分の裏 / 付点 8 分のまばらなブリップ (ドロップの山の 8 小節だけ)
const ARPS: &[(&str, &str)] = &[
    ("mt_arp_off", ".:8 1 . 5 . 8 . 5"),
    ("mt_arp_dot", "1:8. 5 8 1:8. 5:8 .:8"),
];

/// パーカッションの型 (2 小節): 乾いたクリックを 16 分の裏に少しだけ
const CLICKS: &[(&str, &str)] = &[
    (
        "mt_click",
        ".:16 . . x . . x@70 . . . . x . . . . | .:16 . . x . . . . . . x@70 . x . . .",
    ),
    (
        "mt_click2",
        ".:16 x@70 . . . . . x . . x@60 . . . . x | .:16 x@70 . . . . . x . . . . x@60 . . .",
    ),
];

/// 主題のリフ (短いクリック / ブリップ): 1 小節に 3〜5 発の 16 分・8 分の短い音。拍の頭の 8 分以上の音を 1 つは入れる
pub static MINIMAL: Style = Style {
    cells: &[
        "x-.x-...x-.x-...",
        "..x-.x-.x---....",
        "x-..x-.x-...x-..",
        "x--x-...x-..x-..",
        "....x-.x-.x-x---",
        "x-.x-.....x-x-..",
        "..x-x-..x---..x-",
        "x---..x-.x-.....",
    ],
    tails: &["x-...x-.x-------", "..x-x-..x-------", "x--x-...x-------"],
    ends: &[],
    notes: (3, 5),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 5,
    p_app: 0.0,
    p_skip: 0.15,
    p_repeat: 0.08,
    max_run: 2,
    mutate: 0.5,
    bars: 2,
    pickup: 0.9,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.2,
    // 山型だけにしない (下行・谷型・波を混ぜる。小節頭の音のジグザグを避ける)
    contours: &[
        Contour::Wave,
        Contour::Descend,
        Contour::Valley,
        Contour::Wave,
    ],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Same, Tail],
        &[Same, Same, Fake, Tail],
        &[Same, Hook, Fake, Contrast],
    ],
    figures: &[
        (Figure::Pedal, 0.05),
        (Figure::Repeat, 0.05),
        (Figure::Line, 0.75),
        (Figure::Arp, 0.15),
    ],
    p_oct: 0.1,
    leap_long: 0.0,
    step: 0.7,
    motions: MINIMAL_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

const MINIMAL_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Chord, 0.4),
    (crate::compose::melody::Motion::Guide, 0.35),
    (crate::compose::melody::Motion::Common, 0.25),
];

/// 曲ごとのベースの中域 (docs/genres/minimal-techno.md 20 章): 定番の saw・三角波 + 1 オクターブ上の四角波・FM の打音。サブと基音の大きさは
/// どれも同じで、違うのは 2 倍音から上だけ。定番のほかは `preset` を外し、波形を上書きする型 (`sound::uppers`) を掛けない
const BASSES: &[Alt] = &[
    (Preset::TechnoBass, 0.5, 0.395, |_| {}),
    // 三角波の基音は saw の 1.27 倍なので、音量を下げ、サブを上げて揃える
    (Preset::TechnoBass, 0.3, 0.31, |s| {
        s.preset = None;
        (s.osc, s.sub) = (Wave::Triangle, 0.7);
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.35, 12.0);
        s.filter.cutoff *= 1.3;
    }),
    // 変調の比が 2 なら奇数倍音だけで、この深さの範囲では基音の大きさがほぼ変わらない (J0 + J1)
    (Preset::TechnoBass, 0.2, 0.23, |s| {
        s.preset = None;
        (s.osc, s.fm_ratio, s.fm_index, s.sub) = (Wave::Fm, 2.0, 0.5, 0.95);
        s.env2.decay = 0.1;
        s.mods.push(ModRoute {
            src: ModSrc::Env2,
            dst: ModDst::Fm,
            depth: 1.3,
        });
        s.filter.cutoff *= 2.0;
    }),
];

/// ミニマルテクノの音程のあるパートのトラック
pub fn tracks(b: &mut Builder, p: &Plan, ghost: bool) {
    for &(name, text) in STABS
        .iter()
        .chain(ARPS)
        .chain(CLICKS)
        .chain(crate::compose::parts::detroit_techno::RIDES)
    {
        b.notes(name, text);
    }
    let mut rng = Rng::new(p.seed, "minimal-techno-sound");
    let mut alt = Rng::new(p.seed, "preset:minimal-techno");
    let lo = p.lead_oct;
    let src = if ghost { "kick_sc" } else { "kick" };
    // ディレイ: 付点 8 分が主 (リズムに使う)、時々 8 分
    let dt = *rng.pick(&[0.75, 0.75, 0.5]);

    // ベース: サブに近い短いベース (低く切る)。中域は曲ごと ([`BASSES`])。浅めのサイドチェイン
    let bass_cut = (190.0 + 70.0 * rng.f()).round() as f32;
    let (mut bass, bass_vol) = pick_alt(p, "bass", BASSES);
    if let Instrument::Synth(s) = &mut bass {
        // `techno_bass` の 260 Hz 比
        s.filter.cutoff = (s.filter.cutoff * bass_cut / 260.0).round();
        (s.decay, s.sustain, s.release) = (0.18, 0.2, 0.06);
    }
    b.track(
        "bass",
        bass,
        bass_vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 35.0,
                mid: -3.0,
                mid_freq: 300.0
            }),
            sidechain(6.0, 8.0, 1.0, 90.0),
        ],
        (Follow::Root, -2),
    );

    // 暗く薄いドローン (イントロ・ブレイク・ビルド・アウトロだけ。ヴァース・ドロップからは `arranged` で外す)
    b.track(
        "pad",
        synth(Preset::TechnoDrone, |s| {
            s.filter.lfo_period = *rng.pick(&[16.0, 8.0]);
            s.filter.cutoff *= 0.8;
        }),
        0.09,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0,
                lp: 5500.0
            }),
            fx!(Reverb {
                size: 0.85,
                mix: 0.32,
                predelay: 30.0,
                lowcut: 250.0,
                highcut: 6000.0
            }),
            duck(src, 0.5, 0.9),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::ChordNear, 0),
    );

    // スタブ: 1 音 / 空虚 5 度の短いヒットを付点 8 分のディレイで飛ばして広げる (リバーブは 1 曲 7 本までなので使わない)
    let (stab_p, stab_g) = *Rng::new(p.seed, "preset:minimal-techno:chords").pick(&[
        (
            Preset::TechnoPercStab,
            crate::compose::sound::PERC_STAB_GAIN,
        ),
        (Preset::DeepStab, 1.0),
    ]);
    let stab_cut = (900.0 + 500.0 * rng.f()).round() as f32;
    b.track(
        "chords",
        synth(stab_p, |s| {
            s.filter.cutoff = stab_cut;
            (s.attack, s.decay, s.sustain, s.release) = (0.002, 0.18, 0.0, 0.12);
        }),
        0.2 * stab_g,
        -0.2,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            crate::compose::sound::tape(
                delay(dt, 0.5, 0.35, 400.0),
                crate::compose::sound::TAPE_STRONG,
                0.25,
            ),
            fx!(Width { amount: 1.8 }),
        ],
        (Follow::Chord, 0),
    );

    // アルペジオ (イントロ・アウトロの予告だけ): 短い FM のブリップ
    b.track(
        "arp",
        synth(Preset::FmBell, |s| {
            s.filter.cutoff = 3800.0;
            (s.decay, s.release) = (0.12, 0.08);
            s.fm_index *= 0.5;
        }),
        0.08,
        0.0,
        vec![
            fx!(Eq { hp: 350.0 }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.5
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            delay(dt, 0.45, 0.3, 400.0),
        ],
        (Follow::Chord, 0),
    );

    // リード (主題のリフ): 短いクリック / ブリップ。FM のブリップ / saw のブリップ / パーカッシブなスタブの単音 (2 声)
    let presence = |hp: f32, gain: f32| {
        fx!(Eq {
            hp: hp,
            mid2: gain,
            mid2_freq: 2600.0
        })
    };
    // 頭の山がほかのトラックの上に突き出てマスターのリミッタを引く音色は、その分を下げる (docs/genres/minimal-techno.md 19 章)
    let (inst, vol, cut, bright) = match alt.below(3) {
        0 => (
            synth(Preset::TechnoFmPluck, |s| {
                s.voices = 2;
                (s.decay, s.sustain, s.release) = (0.14, 0.0, 0.08);
                s.filter.cutoff = 2600.0;
                // 頭の FM を深く (2 → 3): 山の高さは変えずに 1〜5 kHz を増やす (主旋律の聞き取りやすさ。19 章)
                s.mods
                    .iter_mut()
                    .filter(|m| m.src == ModSrc::Env2)
                    .for_each(|m| m.depth *= 1.5);
            }),
            0.46 * crate::compose::sound::FM_PLUCK_GAIN,
            0.67,
            9.0,
        ),
        1 => (
            synth(Preset::TechnoPluck, |s| {
                s.voices = 2;
                (s.decay, s.sustain, s.release) = (0.16, 0.05, 0.08);
                s.filter.cutoff = 1400.0;
            }),
            0.46,
            0.45,
            6.0,
        ),
        _ => (
            synth(Preset::TechnoPercStab, |s| {
                s.voices = 2;
                (s.decay, s.sustain, s.release) = (0.15, 0.0, 0.08);
            }),
            0.46 * crate::compose::sound::PERC_STAB_GAIN,
            1.0,
            5.0,
        ),
    };
    let vol = vol * cut;
    // ドロップのループ (`stab_loop`、[`drop_loop`]): 主題と同じ音色の 1 小節の短いループ。付点 8 分のディレイで飛ばし (ループの
    // 1 小節に 3/16 の食い違いが乗る)、リバーブは付けない (1 曲 7 本まで)。パッドを外したドロップの幅はスタブと同じくらい
    b.track(
        "stab_loop",
        inst.clone(),
        vol,
        0.0,
        vec![
            presence(250.0, bright),
            sidechain(3.0, 3.0, 5.0, 150.0),
            crate::compose::sound::tape(
                delay(dt, 0.45, 0.35, 400.0),
                crate::compose::sound::TAPE_STRONG,
                0.3,
            ),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::None, lo),
    );

    // 余韻で空間を作る: 左右に跳ねるディレイと長めのリバーブ
    b.track(
        "lead",
        inst,
        vol,
        0.0,
        vec![
            presence(250.0, bright),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.45, 0.35, 400.0),
            fx!(Reverb {
                size: 0.85,
                mix: 0.3,
                predelay: 25.0,
                lowcut: 300.0,
                highcut: 7000.0
            }),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): 細いブリップを薄く
    b.track(
        "lead2",
        synth(Preset::TechnoPluck, |s| {
            s.filter.cutoff = 3100.0;
            (s.decay, s.release) = (0.12, 0.07);
        }),
        0.21 * cut,
        0.3,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.25, 500.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの主題・予告): テクノの鍵盤を暗く短く
    b.track(
        "keys",
        synth(Preset::TechnoKeys, |s| {
            s.filter.cutoff *= 0.75;
            s.release = 0.2;
        }),
        0.28,
        -0.1,
        vec![
            fx!(Eq {
                hp: 180.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.45, 0.3, 400.0),
            fx!(Reverb {
                size: 0.75,
                mix: 0.3,
                predelay: 20.0,
                lowcut: 250.0,
                highcut: 6500.0
            }),
        ],
        (Follow::None, lo),
    );

    // ビルドのロングトーン: テクノの声のパッドを暗く
    b.track(
        "vox",
        synth(Preset::TechnoVox, |s| {
            s.filter.cutoff *= 0.8;
            s.attack = 0.2;
        }),
        0.12,
        0.0,
        vec![
            presence(260.0, 5.0),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.22, 400.0),
            fx!(Reverb {
                size: 0.8,
                damp: 0.35,
                mix: 0.25,
                predelay: 15.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, lo),
    );
}

/// パッドの空虚 5 度 (共通の `pad`・`pad7` の三和音・4 和音の代わり)
const PAD5: &str = "mtpad5";

/// 共通の編曲がヴァース・ドロップに置くパッドを外し (和音を鳴らすのは短いスタブだけ。同時に鳴るパートを少なく)、
/// 残り (イントロ・ブレイク・ビルド・アウトロ) は空虚 5 度にする。ビルドの後半の 16 分のハットは 8 分に (ビルドを
/// ドロップより薄く保つ。山と谷の差を小さく) (`Hooks::arranged`)
fn arranged(b: &mut Builder, p: &Plan) {
    // スウィング (`sound::groove`) と強弱 (`expression`) が掛かるよう、ここで置く
    odd_loop(b, p);
    hat_vary(b, p);
    b.notes(PAD5, "[1 5 8]:1");
    let build = |bar: u32| {
        p.secs
            .iter()
            .any(|s| s.part == Part::Build && (s.at..s.end()).contains(&bar))
    };
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "hat") {
        for c in t.clips.iter_mut() {
            if c.param.is_none() && c.clip == "sixteenths" && build(c.at.bar) {
                c.clip = "eighths".into();
            }
        }
    }
    // キック・ドロップ (構成の雛形のキックを抜くヴァース) は、以前のキック抜きの谷 (ブレイク・ビルド) と同じく空虚 5 度のパッドを敷く
    // (左右の広がり。抜くと描画の S/M が -10.8 dB で共通の -10.5 を下回った。docs/genres/minimal-techno.md 14 章)
    let kick_out = |s: &Sec| {
        s.tpl
            .and_then(|t| t.plays)
            .is_some_and(|r| !r.contains(&crate::compose::form::Role::Kick))
    };
    for s in p.secs.iter().filter(|s| kick_out(s)) {
        b.put("pad", PAD5, s.at, s.bars);
    }
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "pad") else {
        return;
    };
    for c in t.clips.iter_mut().filter(|c| c.param.is_none()) {
        if c.clip == "pad" || c.clip == "pad7" {
            c.clip = PAD5.into();
        }
    }
    t.clips.retain(|c| {
        c.param.is_some()
            || !p.secs.iter().any(|s| {
                matches!(s.part, Part::Verse | Part::Drop | Part::Riff)
                    && !kick_out(s)
                    && (s.at..s.end()).contains(&c.at.bar)
            })
    });
}

/// 拍からずれるループ (docs/genres/minimal-techno.md 12 章、ユーザーの回答 3): ドロップに、曲ごとに
/// 3 / 5 / 7 拍の周期で 1 打ずつ弱く重ね、周期が小節とずれて回る。打つのは拍の頭でない 16 分 (キックの間)。
/// 回答 2 通目 (13 章) で、全部をパーカッションの乾いたクリック (@60) にせず、1 打おきに短いシンセのクリック (スタブの音色の
/// 根音を @40。`chords` のトラック。トラックは増やさない) を混ぜる。周期の頭で位相を戻し、収まらない最後の周期は鳴らさない:
/// 3・5 拍は 4 小節、7 拍は 8 小節 (ずれを長く聴かせる。8 小節に収まらないドロップの端数は 4 小節の型)。主軸のベースと
/// 主音の 1 小節のループ (`stab_loop`) は変えない。乱数は新しい系列 `minimal-techno-poly`
fn odd_loop(b: &mut Builder, p: &Plan) {
    if !b.tracks.iter().any(|t| t.name == "perc") {
        return;
    }
    let mut r = Rng::new(p.seed, "minimal-techno-poly");
    let n = *r.pick(&[3usize, 5, 7]);
    let off = *r.pick(&[1usize, 3]);
    // (小節数, パーカッションの clip, シンセの clip)
    let mut make = |bars: usize| {
        let len = 16 * bars;
        let (mut perc, mut syn) = (vec!["."; len], vec!["."; len]);
        for k in 0..len / 4 / n {
            if k % 2 == 0 {
                perc[off + 4 * n * k] = "x@60";
            } else {
                syn[off + 4 * n * k] = "1@40";
            }
        }
        let text = |v: &[&str]| format!("{}:16 {}", v[0], v[1..].join(" "));
        let tag = if bars == 4 {
            String::new()
        } else {
            format!("_{bars}")
        };
        (
            bars as u32,
            b.notes(&format!("{POLY}{n}_{off}{tag}"), &text(&perc)),
            b.notes(&format!("{POLY}s{n}_{off}{tag}"), &text(&syn)),
        )
    };
    let short = make(4);
    let long = if n == 7 { make(8) } else { short.clone() };
    for s in p.secs.iter().filter(|s| s.part == Part::Drop) {
        let main = s.bars / long.0 * long.0;
        let rest = s.bars - main;
        for (track, a, z) in [("perc", &long.1, &short.1), ("chords", &long.2, &short.2)] {
            b.put(track, a, s.at, main);
            b.put(track, z, s.at + main, rest);
        }
    }
}

/// 拍からずれるループの clip の名前の頭 (`mt_poly<周期の拍数>_<16 分のずれ>`)
const POLY: &str = "mt_poly";

/// ドロップのクローズドハットの弱い音 (ベロシティ 90 未満) だけ、4 小節の中で ±8 % 揺らす (ユーザーの回答 2: 全体のスウィングは
/// 上げず、一部だけベロシティを微調整)。1 小節の型をそのまま繰り返す配置を、揺らした 4 小節の写し (`<名前>_mt4`) に替える。
/// タイミングの微調整は音ごとに時刻をずらす下地が無いので見送り。乱数は新しい系列 `minimal-techno-hat`
fn hat_vary(b: &mut Builder, p: &Plan) {
    use crate::score::Token;
    let drop = |bar: u32| {
        p.secs
            .iter()
            .any(|s| s.part == Part::Drop && (s.at..s.end()).contains(&bar))
    };
    let Some(ti) = b.tracks.iter().position(|t| t.name == "hat") else {
        return;
    };
    let mut r = Rng::new(p.seed, "minimal-techno-hat");
    for pi in 0..b.tracks[ti].clips.len() {
        let pl = &b.tracks[ti].clips[pi];
        let c = &b.clips[&pl.clip];
        if pl.param.is_some() || !pl.loops.is_multiple_of(4) || !drop(pl.at.bar) || c.pickup != 0.0
        {
            continue;
        }
        if (c.body_len() - 4.0).abs() > 1e-9 {
            continue;
        }
        let name = format!("{}_mt4", pl.clip);
        if !b.clips.contains_key(&name) {
            let mut c = c.clone();
            let Some(one) = c.notes.take().map(|n| n.0) else {
                continue;
            };
            let mut toks = vec![];
            for _ in 0..4 {
                for t in &one {
                    let mut t = t.clone();
                    if let Token::Note { vel, .. } = &mut t {
                        let v = vel.unwrap_or(crate::score::DEFAULT_VEL) as f64;
                        if v < 90.0 {
                            *vel = Some((v * (1.0 + 0.08 * (2.0 * r.f() - 1.0))).round() as u8);
                        }
                    }
                    toks.push(t);
                }
            }
            c.notes = Some(crate::score::NoteSeq(toks));
            b.clips.insert(name.clone(), c);
        }
        let pl = &mut b.tracks[ti].clips[pi];
        pl.clip = name;
        pl.loops /= 4;
    }
}

/// ヴァース: スタブは後半だけ、閉じ気味に (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n) = (s.at, s.bars);
    let half = n / 2;
    b.put("chords", p.kit.chords, a + half, n - half);
    b.hold("chords", "filter.cutoff", a + half, 900.0);
}

/// ドロップ: スタブは頭から (パッドは置かない)。山の 8 小節 (主旋律の最高音のブロック) だけ短いブリップのアルペジオを
/// 1 つ足す (1 音の要素の抜き差しで山を作る) (`Hooks::drop`)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, cb: Option<u32>) {
    b.put("chords", p.kit.chords, s.at, s.bars);
    b.sweep("chords", "filter.cutoff", s.at, s.bars, 900.0, 1800.0);
    if let Some(c) = cb {
        let n = (c + 8).min(s.end()) - c;
        b.put("arp", p.kit.arp, c, n);
        b.sweep("arp", "filter.cutoff", c, n, 1500.0, 3800.0);
    }
}

/// ビルド: 後半だけスタブを置いてフィルタを開いていく (ビルドをドロップより薄く保つ) (`Hooks::build`)
fn build(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n) = (s.at, s.bars);
    let h = a + n / 2;
    b.put("chords", p.kit.chords, h, a + n - h);
    b.sweep("chords", "filter.cutoff", h, a + n - h, 500.0, 1800.0);
}

/// リフのカットオフのゆっくりした動き (展開の主): ドロップは閉じ気味から開き、ヴァースは少し開いて戻らない程度、
/// ほかのセクション (セットアップを含む) は固定 (`Hooks::mixed`)
fn mixed(b: &mut Builder, p: &Plan) {
    drop_loop(b, p);
    // クラップは主旋律と同じ 1〜5 kHz にいてキックの山にも重なるので 1.2 dB 下げる (19 章)
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "clap") {
        t.volume *= 0.87;
    }
    for s in &p.secs {
        let (a, n) = (s.at, s.bars);
        match s.part {
            Part::Drop | Part::Riff => {
                b.sweep("lead", "filter.cutoff", a, n, 1000.0, 2600.0);
                b.sweep("stab_loop", "filter.cutoff", a, n, 900.0, 2600.0);
            }
            Part::Verse | Part::Build => b.sweep("lead", "filter.cutoff", a, n, 800.0, 1600.0),
            _ => b.hold("lead", "filter.cutoff", a, 1200.0),
        }
    }
}

/// リフの出だしの度数の重み ([`turn_riff`]。型の中の度数だけ。配分は推測)
const LOOP_START: &[(i32, f64)] = &[(1, 0.5), (8, 0.5)];

/// ドロップのループの型 (1 小節、16 分 16 個。度数は主音とオクターブだけ (どの和音の上でも半音でぶつからない)、1 小節に 3〜4 音の
/// 短い音。拍の頭を避けてキックの間に置く)。tech-house のフック (2 小節に 4〜6 音、1・5・7・8 度) より短く少ない
const LOOP: &[(&str, &str)] = &[
    // 裏の 16 分 3 つ (1 拍目の 2 つ目・2 拍目の 4 つ目・4 拍目の 3 つ目)
    ("mt_loop_a", ".:16 1 . . . . . 1 . . . . . . 8 ."),
    // 3+3+... の食い (付点 8 分の間隔で 3 打 + 最後の裏)
    ("mt_loop_b", ".:16 . . 1 . . 1 . . 8 . . . . 1 ."),
    // 8 分の裏 2 つと 16 分の食い
    ("mt_loop_c", ".:16 . 1 . . . . 1 . . 1 . . . 8 ."),
    // 呼びかけ (前半 2 打) と答え (後半の高い 1 打)
    ("mt_loop_d", ".:16 1 . 1 . . . . . . . . 8 . . ."),
];

/// ドロップのループ (`Hooks::mixed`): ドロップの全小節に、曲ごとに 1 つ選んだ 1 小節の型 ([`LOOP`]) を主音から
/// 繰り返す (トラック `stab_loop`。共通の旋律の検査の対象外)。最後のドロップ (と、そこへ続くダブルドロップ) 以外では、主題 (`lead`)
/// を前半 8 小節から外して後半 8 小節で足し、オクターブ上の `lead2` は外す (ドロップの頭はループ・スタブ・リズムだけ。主題を丸ごと
/// 外すと 2 山の曲で主旋律が足りない (`melody_quality`))。tech-house の `drop_hook` と同じ形。docs/genres/minimal-techno.md 10 章
fn drop_loop(b: &mut Builder, p: &Plan) {
    let (name, text) = *Rng::new(p.seed, "minimal-techno-loop").pick(LOOP);
    let (name, text) = &turn_riff(p, name, text, LOOP_START);
    let lp = b.notes(name, text);
    let drops: Vec<&Sec> = p.secs.iter().filter(|s| s.part == Part::Drop).collect();
    // 主題を減らすドロップ: 最後でなく、すぐ後にドロップが続かないもの (ダブルドロップの前を外すと続けて作った主題の頭が浮く)
    let mut bare: Vec<(u32, u32)> = drops
        .windows(2)
        .filter(|w| w[0].end() != w[1].at)
        .map(|w| (w[0].at, w[0].end()))
        .collect();
    // 山が 1 つの曲 (構成の雛形。docs/genres/minimal-techno.md 14 章) は、その山の頭のドロップ (キックが戻るリエントリー)
    if bare.is_empty()
        && let Some(s) = drops.first()
    {
        bare.push((s.at, s.end()));
    }
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| ["lead", "lead2"].contains(&t.name.as_str()))
    {
        let half = t.name == "lead";
        t.clips.retain(|c| {
            c.param.is_some()
                || !bare
                    .iter()
                    .any(|&(a, e)| (a..if half { e.min(a + 8) } else { e }).contains(&c.at.bar))
        });
    }
    for s in drops {
        b.place(
            "stab_loop",
            Placement {
                clip: lp.clone(),
                at: Pos::bar(s.at),
                loops: s.bars,
                transpose: 0,
                octave: p.lead_oct,
                follow: Follow::None,
                param: None,
                ahead: 0.0,
            },
        );
    }
}

/// キットの変種 2 (短くタイト。共通の `drum_var` で減衰 0.85 倍) のキックの音量の倍率 (`finish`)
const KICK_VAR2_GAIN: f32 = 1.12;

/// キットの変種 2 のキックを 1 dB 上げる (`Hooks::finish`)。8 分以内で切れる短いキックをさらに短くするので、標準・変種 1 より
/// ソロの RMS が 0.8 dB 小さく、変種 2 の曲は曲全体の RMS が平均で 0.5 dB 小さかった (seed 1〜12・101〜130 の小さい 3 曲が
/// どれも変種 2。docs/genres/minimal-techno.md 9.6)。音量のオートメーション (ビルド明けの立ち上がり) も同じ倍率に
fn finish(s: &mut Draft, _: &Plan) {
    let Some(t) = s.tracks.iter_mut().find(|t| t.name == "kick") else {
        return;
    };
    if !matches!(&t.inst, Instrument::Drum(d) if d.var == 2) {
        return;
    }
    let r4 = |v: f32| (v * 10000.0).round() / 10000.0;
    t.volume = r4(t.volume * KICK_VAR2_GAIN);
    for pl in t
        .clips
        .iter_mut()
        .filter(|c| c.param.as_deref() == Some("volume"))
    {
        let name = format!("kick_{}", pl.clip);
        if !s.clips.contains_key(&name)
            && let Some(mut c) = s.clips.get(&pl.clip).cloned()
        {
            if let Some(e) = &mut c.env {
                for p in &mut e.0 {
                    p.1 = r4(p.1 * KICK_VAR2_GAIN);
                }
            }
            s.clips.insert(name.clone(), c);
        }
        pl.clip = name;
    }
}

/// ステップ型 LFO (docs/preset_plan.md 5.6): 曲の 5 割で、ドロップと後半のビルドに主題のリフのカットオフ・レゾナンス
/// (少しずつ変わるのが決め手なので、テクノ系の既定 3〜5 割の上端)
const STEP: StepDef = StepDef {
    share: 0.5,
    parts: &[
        StepPart {
            track: "stab_loop",
            rate: 0.25,
            cutoff: 1.0,
            reso: 0.15,
            amp: 0.0,
            drive: 0.0,
        },
        StepPart {
            track: "lead",
            rate: 0.25,
            cutoff: 1.0,
            reso: 0.15,
            amp: 0.0,
            drive: 0.0,
        },
    ],
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 10 章)。型の表は 控えめの土台 (`SPACE_CALM`)
const SPACE: SpaceDef = SpaceDef {
    // ヴァース (構成の雛形のサブベース・イン → マイクロ・レイヤー → キック・ドロップ) の頭は 0.7 (0.1 では FX なしの境界が 43 % で
    // 控えめの 30〜40 % を超えた。32 小節の行の継ぎ目を境界に数えなくなってからは 0.4 でも 42 %。docs/genres/minimal-techno.md 14 章。値は憶測)
    at: &[(Part::Verse, 0.7), (Part::Outro, 0.05)],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 2 回目「3. Minimal Techno」の表のとおり。型は 1 つ)。32 小節のドロップは 16 + 16。各セクションの中身は
/// 以前の実装のまま (主音のループ・拍からずれるループ・スタブ)。アウトロの「32 (2 割)」は共通の決まり (16 小節まで) で 16 だけ。
/// ビルド・スネアロールは無い (表「無いセクション」)
const FORMS: &[FormTemplate] = &[FormTemplate {
    weight: 1.0,
    arc: Arc::Rising,
    secs: &[
        FormSec {
            part: Part::Intro,
            name: "クリック & キック",
            bars: &[(16, 0.7), (32, 0.3)],
            energy: (2, 2),
            // キックと短いハット・クリック。以前の中身の空虚 5 度のパッド (左右の広がり) は残す (ユーザーの決定 3。
            // docs/genres/minimal-techno.md 14 章)
            plays: Some(&[Kick, Hat, Chords, Fx]),
            ..S
        },
        FormSec {
            part: Part::Verse,
            name: "サブベース・イン",
            bars: &[(16, 0.7), (32, 0.3)],
            energy: (3, 3),
            // 上記 + 低いサブベース
            plays: Some(&[Kick, Hat, Bass, Fx]),
            ..S
        },
        FormSec {
            part: Part::Verse,
            name: "マイクロ・レイヤー A",
            bars: &[(32, 0.8), (16, 0.2)],
            energy: (4, 4),
            ..S
        },
        // キックだけ抜く (ベース・クリック・スタブは鳴り続ける)。スネアロールを置かない (クラップの役も抜く)
        FormSec {
            part: Part::Verse,
            name: "キック・ドロップ",
            bars: &[(8, 0.7), (16, 0.3)],
            energy: (2, 2),
            plays: Some(&[Bass, Hat, Chords, Fx]),
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "リエントリー & ピーク",
            bars: &[(32, 0.8), (16, 0.2)],
            energy: (4, 5),
            ..S
        },
        FormSec {
            part: Part::Outro,
            name: "アウトロ",
            bars: &[(16, 1.0)],
            energy: (2, 2),
            // 要素を削り、キックとクリック (と以前の中身のパッド) に
            plays: Some(&[Kick, Hat, Chords, Fx]),
            ..S
        },
    ],
}];
