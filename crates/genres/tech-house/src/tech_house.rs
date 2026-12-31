//! ジャンル tech-house の値 (登録簿の項目。docs/genres/tech-house.md)
//!
//! テックハウス: 16 分の 1・5・9・12・15 番目に置く転がるベース、シャッフル (16 分のスウィング 54〜58 %) と多めの
//! パーカッション、和音はほぼ無い (1〜2 小節に 1 発の短いスタブ)。土台は deephouse.rs (groove の構成・スウィング・
//! `tracks` で全トラックを作る形)。ドラム・変わり目の FX は sound.rs の共通の作り方にキット `techno` を当てる
//! (909 寄りの硬く短いキック・暗いハット。新しいキットは作らない)。

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KEEP, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Part, Perc, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex,
    TransitionDef, Valley, VaryDef,
};
use crate::compose::backing::turn_riff;
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::sound::{Alt, delay, duck, fx, gain_bars, pick_alt, sidechain, synth};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Instrument, Placement, Pos};
use crate::synth::{DrumKind, DrumKit, Preset, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("tech-house"),
    label: "Tech House",
    blurb: "グルーヴ重視のハウス (123〜128 BPM)\n・16 分で転がるベース\n・シャッフルするハットとパーカッション、拍の頭のライド\n・ドロップは主音まわりの 2 小節の短いフックの繰り返し。和音はほぼ無く、主題は後から足す",
    aliases: &["techhouse"],
    genre: Some(Genre::TechHouse),
    group: super::Group::House,
    seed_salt: 16,
    bpm: (123.0, 128.0),
    family: Family::Dance,
    // 短調・ドリアが主、ミクソリディアで少し明るい曲も (docs/new_genres.md N3.2)
    scales: &[
        (Scale::Minor, 0.5),
        (Scale::Dorian, 0.4),
        (Scale::Mixolydian, 0.1),
    ],
    mood_scales: &[Major, Mixolydian, Dorian, Minor],
    master_volume: 1.2,
    themes: &[("city", 2.5), ("time", 2.0), ("nature", 0.5)],
    // ディープハウスより勢いがある (踊らせるグルーヴ)
    feel_energy: 0.2,
    theme: crate::compose::melody::ThemeDef {
        style: &TECH,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.7,
        },
        stair: 0.85,
        climaxes: &[(0.0, 0.45), (0.25, 0.6), (0.5, 0.85)],
        // 頭の小節のリズムを散らす型 (docs/melody.md 6.25): 3+3+2 とその並べ替え・キックを避けた裏の形に、4 分の音を 1 つは残す。類推
        grids: &[
            "..x---x-x---..x-",
            "x-....x-x---....",
            "x-x-.x-.x---....",
            "x---..x-.x-.x---",
            "x---..x-....x-..",
            "x-.x----x---..x-",
            "x-.x-x-.x---....",
            "x-.x---.....x---",
        ],
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Groove,
        // DJ 用のイントロは長め
        intro: (0.1, 0.4, 0.5),
        // ドロップの前の無音は短く・少なく
        gap: 0.15,
        gap_fills: &[
            (GapFill::Kick, 0.4),
            (GapFill::Snare, 0.4),
            (GapFill::Swell, 0.2),
        ],
        // 1 拍のミュートの吸い込み (リバースシンバル) を半拍以上に (16 分は吸い込みに聞こえない。構成の雛形でプリ・ブレイクの後の 1〜2 拍の
        // ミュートが 7 割になった。docs/genres/tech-house.md 12 章)
        long_swell: true,
        // グルーヴ型: 抜き差しで展開する。谷は 16 小節のヴァースが主、ブレイクは短い
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.35),
                (Arc::Three, 0.4),
                (Arc::Early, 0.1),
                (Arc::Rising, 0.15),
            ],
            verse16: 0.8,
            build16: 0.0,
            fake: 0.0,
            double: 0.6,
            tail_verse: 0.3,
            outro16: 0.7,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.1,
            valleys: &[
                (Valley::Groove16, 0.5),
                (Valley::Br8, 0.25),
                (Valley::Groove8, 0.25),
            ],
        }),
        intros: &[
            (IntroKind::DrumsFirst, 0.4),
            (IntroKind::FilterOpen, 0.3),
            (IntroKind::Standard, 0.2),
            (IntroKind::Teaser, 0.1),
        ],
        outros: &[
            (OutroKind::BeatOnly, 0.4),
            (OutroKind::Strip, 0.3),
            (OutroKind::FilterClose, 0.3),
        ],
        valleys: &[Part::Break],
    },
    rhythm: RhythmDef {
        // 転がるベース (16 分の 1・5・9・12・15。rhythm.rs の bass_tech*) が主
        bass: &["bass_tech", "bass_tech", "bass_tech_oct", "bass_tech_roll"],
        sparse: &["bass_tech_half", "bass_tech", "bass_tech_oct"],
        dense: ("bass_tech_roll", "bass_tech"),
        fill: 0.4,
        accent_scale: 0.6,
        // 区切りのフィル: 句末の 2 打 [F4]、キック抜き [F2] (docs/structure.md 3.16)
        fills: &[
            ("fill", 0.35),
            ("fill_cut", 0.65),
            ("fill_1", 0.2),
            ("fill_2", 0.6),
            ("fill_332", 0.2),
        ],
        accents: &[("stop", 0.45), ("half332", 0.35), ("332", 0.2)],
        drums: Some([HAT16, HAT8, CLAP, OFF, KEEP]),
        setup_bass: "bass_tech_half",
        // 1 小節に 1 発の短いスタブ (`tracks` で登録する。ほとんどの小節は鳴らさない)
        chords: &["thstab_and", "thstab_two", "thstab_push"],
        arp: &[""],
        perc: &["perc_tech", "perc_tech2", "perc_tech3"],
        intro_bass: &[
            ("bass_tech_half", 0.5),
            ("bass_off16", 0.3),
            ("bass_off", 0.2),
        ],
    },
    harmony: HarmonyDef {
        // 和音の停滞が型 (ピークタイムと同じ)。彩りは少しだけ (ドリアの IV・借用の iv・副次ドミナント)
        hook_shapes: &[],
        colors: &[
            ("dorian IV", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        dim: 0.1,
        sus: 0.3,
        builds: &[
            ("tonic pedal", 0.3),
            ("hold", 0.3),
            ("drop loop", 0.25),
            ("subdominant hold", 0.15),
        ],
        inversion: None,
        hook_colors: 0.3,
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
        // 1 和音の停滞か i–VII (各和音 2 小節以上)
        minor: &[
            ("1 | 1 | 1 | 1", "1 | 1 | 1 | 1"),
            ("1 | 1 | 7 | 7", "1 | 1 | 7 | 7"),
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
            ("1 | 1 | 4 | 4", "1 | 1 | 1 | 1"),
        ],
        major: &[
            ("1 | 1 | 1 | 1", "1 | 1 | 4 | 4"),
            ("1 | 1 | 7 | 7", "1 | 1 | 1 | 1"),
        ],
        phrygian: None,
        mixolydian: Some(&[
            ("1 | 1 | 7 | 7", "1 | 1 | 7 | 7"),
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Techno,
        // 定番のほかは、909 のクラップ・スネア・ハットと、707 のクラップ・スネア + 808 のオープンハット (docs/genres/tech-house.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::House, 0.78)),
                    Some((DrumKit::House, 1.12)),
                    Some((DrumKit::House, 1.05)),
                    Some((DrumKit::House, 0.84)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::Tr707, 0.85)),
                    Some((DrumKit::Tr707, 1.1)),
                    None,
                    Some((DrumKit::Tr808, 1.02)),
                ],
            ),
        ],
        // 短く深く暗いキック (少し低め)
        kick_tune: KickTune::Pick(&[-2.0, -1.0, -1.0, 0.0]),
        chimes: (8, 14.0, -8.0, 1.0, 0.3),
        // コンガ風の高いタム / 乾いたリム / 低めのリム (キットのリム。どれも短い)
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(9.0),
                decay: Some(0.4),
                tone: Some(0.25),
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(2.0),
                decay: Some(0.7),
                tone: Some(0.3),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                kit: true,
                tune: Some(-3.0),
                tone: Some(0.25),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[
                Mo::M(Motion::Phaser),
                Mo::M(Motion::Flanger),
                Mo::M(Motion::Tremolo),
                Mo::Off,
            ],
            chord_echoes: &[Echo::Dotted, Echo::Eighth, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Warm, Tex::Dark],
        },
        // リフのジャンルは主旋律の層を足さない
        lead_layers: None,
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.55,
            backbeat: Backbeat::Clap,
            // 金属音が増えて重心が下がる分を、フィルタを開けて戻す (前は 0.6)
            hat_tone: 0.72,
            hat_vol: 0.32,
            hat_lp: 12000.0,
            ohat_vol: 0.2,
            notch: false,
        },
        // シャッフル 54.7 / 56.3 / 57.8 %。ハット・シェイカー・パーカッション・ベース・スタブに掛ける (キック・クラップはストレート)
        swing: Some((
            &[35.0, 36.0, 37.0],
            &["hat", "shaker", "perc", "bass", "chords"],
        )),
        ghost: false,
        // 707 の録音のスネア、生のコンガ・ハット、909 のライド (本物のシンバルの録音) の型 (docs/sound_issues_plan.md「P8b」)
        live: &[
            DrumKind::Snare,
            DrumKind::Tom,
            DrumKind::Hat,
            DrumKind::OpenHat,
            DrumKind::Crash,
            DrumKind::Ride,
        ],
        drum_clash: &[],
        lead_alt: &[],
        classic: None,
        lead_harm: None,
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)。
        // フックのディレイはテープ風 (揺れと歪み) なので自前
        share: Some(&crate::compose::sound::space::ShareDef {
            own: &[("stab_loop", "delay")],
            // 残響ごと沈むパッドも共有に (返りのダッキング)
            pump: 1.55,
            ..crate::compose::sound::space::ShareDef::HOUSE
        }),
        bass_len: 0.4,
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: true,
        build_arp: false,
        fall: false,
        bridge_arp: false,
        break_hat: true,
        build_lead: false,
        verse_tease: Tease::None,
        climax_shaker: false,
        intro_backbeat: true,
        lead_loops: true,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.5,
        long_rev: &[(8.0, 0.5), (4.0, 0.5)],
        rev_crash: 0.6,
        rev_kick: 0.3,
        uplift: false,
        impact: (0.2, 0.0),
        downlift: true,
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
        build: None,
        instruments: None,
        orch: None,
    },
    backing: Some(&super::BackingDef {
        // 2 小節に 1 発 (`tech_one`) が 7〜8 割。合いの手は入れない (和音の発音を増やさない)
        verse: &[
            ((super::SAME, super::Block), 0.2),
            (("tech_one", super::Block), 0.8),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.3),
            (("tech_one", super::Block), 0.7),
        ],
        anticipate: 0.2,
        ..super::BackingDef::DEFAULT
    }),
    // 構成は表の雛形 (構成の回答 1 回目「2. Tech House」と 2 回目の型 2。docs/genres/tech-house.md 12 章)。
    // ドロップ前の無音は 2 拍まで (表にある 1〜2 拍のミュート)
    form_templates: FORMS,
    space: Some(&SPACE),
    ..GenreDef::DEFAULT
};

/// リフ: 2〜4 音の短い句を 16 分のシンコペーションで (音域は主音の 1 つ下から 5 度上まで)
pub static TECH: Style = Style {
    // 拍の頭の 4 分以上の音 (ハモリを重ねられる音) を 1 つは入れる
    cells: &[
        "x-.x-.x-........",
        "x-.x-.x-x---....",
        "x---.x-...x-.x-.",
        "...x-.x-x---....",
        "x-......x---.x-.",
        "..x-.x-.x---....",
    ],
    tails: &["x-.x-...x-------", "..x-..x-x-------", "...x-.x-x-------"],
    ends: &[],
    notes: (3, 5),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 5,
    p_app: 0.0,
    p_skip: 0.15,
    p_repeat: 0.1,
    max_run: 2,
    mutate: 0.6,
    bars: 2,
    pickup: 0.9,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.2,
    contours: &[Contour::Wave, Contour::Wave, Contour::Arch],
    climax: (0.5, 0.85),
    // 同じ句の反復 (Hook) にリズムフェイク・対比を混ぜる (共通の旋律の検査の「リズムの種類」を満たす)
    forms: &[
        &[Same, Hook, Same, Tail],
        &[Same, Fake, Same, Tail],
        &[Same, Hook, Fake, Contrast],
    ],
    figures: &[
        (Figure::Pedal, 0.05),
        (Figure::Repeat, 0.05),
        (Figure::Line, 0.55),
        (Figure::Arp, 0.35),
    ],
    p_oct: 0.1,
    leap_long: 0.0,
    step: 0.5,
    motions: TECH_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

const TECH_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Chord, 0.4),
    (crate::compose::melody::Motion::Common, 0.3),
    (crate::compose::melody::Motion::Guide, 0.3),
];

/// スタブの型 (follow: chord、1 小節に 1 発。16 分と 8 分の頭だけで書く): 1 拍目の裏 / 2 拍目の裏 / 小節の最後の 16 分 (次の頭への食い)
const STABS: &[(&str, &str)] = &[
    ("thstab_and", ".:8 [1 3 5 8]:16 . .:4 .:2"),
    ("thstab_two", ".:4 .:8 [1 3 5 8]:16 . .:2"),
    ("thstab_push", ".:2 .:4 .:8 .:16 [1 3 5 8]:16"),
];

/// 追加の音色の音量の倍率 (peaktime.rs と同じ: ソロの RMS を元の音色に揃える)
const PERC_STAB_GAIN: f32 = crate::compose::sound::PERC_STAB_GAIN;

/// 曲ごとのベースの中域 (docs/genres/tech-house.md 17 章): 定番の saw・四角波・三角波 + 1 オクターブ上の四角波。サブと基音の大きさは
/// どれも同じで、違うのは 2 倍音から上だけ。定番のほかは `preset` を外し、カットオフを動かす型 (`sound::uppers`) を掛けない
const BASSES: &[Alt] = &[
    (Preset::DeepRollBass, 0.5, 0.37, |_| {}),
    // 四角波の基音は saw の 2 倍なので、音量を半分、サブを 2 倍に
    (Preset::DeepRollBass, 0.3, 0.205, |s| {
        s.preset = None;
        (s.osc, s.sub) = (Wave::Pulse, 0.8);
    }),
    // 三角波の基音は saw の 1.27 倍。saw のまま足すと 2 倍音が打ち消し合う
    (Preset::DeepRollBass, 0.2, 0.295, |s| {
        s.preset = None;
        (s.osc, s.sub) = (Wave::Triangle, 0.51);
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.35, 12.0);
        s.filter.cutoff *= 1.3;
    }),
];

/// テックハウスの音程のあるパートのトラック
pub fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    for &(name, text) in STABS {
        b.notes(name, text);
    }
    let mut rng = Rng::new(p.seed, "tech-house-sound");
    let lo = p.lead_oct;
    let beat_ms = 60_000.0 / crate::compose::SOUND_BPM as f32;
    let dt = *rng.pick(&[0.75, 0.75, 0.5]);

    // ベース: 短いローリング (ディープハウスの bass_tech と同じ作り)。中域は曲ごと ([`BASSES`])。キックと同じ拍に
    // 音があるので深めのサイドチェイン
    let cut = (260.0 + 80.0 * rng.f()).round() as f32;
    let (mut inst, vol) = pick_alt(p, "bass", BASSES);
    if let Instrument::Synth(s) = &mut inst {
        // `deep_roll_bass` の 300 Hz 比
        s.filter.cutoff = (s.filter.cutoff * cut / 300.0).round();
    }
    b.track(
        "bass",
        inst,
        vol,
        0.0,
        vec![
            fx!(Drive {
                amount: 1.6,
                mix: 0.25
            }),
            fx!(Eq {
                hp: 35.0,
                mid: -3.0,
                mid_freq: 300.0
            }),
            sidechain(10.0, 8.0, 1.0, (0.35 * beat_ms).round()),
        ],
        (Follow::Root, -2),
    );

    // ライド (ドロップの拍の頭、[`drop_hook`]): 909 系の短いライドを小さく (キックの下で目立たせない)
    b.track(
        "ride",
        crate::compose::sound::drum(DrumKind::Ride, |d| {
            (d.kit, d.decay, d.tone) = (DrumKit::Techno, 0.6, 0.5);
        }),
        0.12,
        0.3,
        vec![fx!(Eq { hp: 3000.0 }), duck("kick", 0.4, 0.6)],
        (Follow::None, 0),
    );

    // パッド: ブレイク・ビルドだけの暗く薄いパッド (ドロップ・ヴァースからは `arranged` で外す)
    b.track(
        "pad",
        synth(Preset::DeepPad, |s| {
            s.filter.lfo_period = 8.0;
            s.filter.cutoff = 1100.0;
        }),
        0.13,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.3,
                phase: 0.5
            }),
            fx!(Reverb {
                size: 0.65,
                mix: 0.26,
                predelay: 25.0,
                lowcut: 220.0,
                highcut: 6000.0
            }),
            duck("kick", 0.45, 0.9),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ドロップの山の 8 小節に重ねる。`climax_block`): 同じ音色を 1 オクターブ上で明るく薄く、幅を広く
    b.track(
        "pad2",
        synth(Preset::DeepPad, |s| {
            (s.filter.cutoff, s.filter.lfo_depth) = (2200.0, 0.25);
        }),
        0.07,
        -0.1,
        vec![
            fx!(Eq {
                hp: 450.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.35,
                phase: 0.5
            }),
            duck("kick", 0.35, 0.9),
            fx!(Width { amount: 1.7 }),
        ],
        (Follow::ChordNear, 1),
    );

    // スタブ: オルガン寄り / テクノのスタブ / パーカッシブな FM のスタブを 1 発だけ鳴らし、ディレイで飛ばす
    let (stab_p, stab_v) = *Rng::new(p.seed, "preset:tech-house:chords").pick(&[
        (Preset::DeepStab, 0.15),
        (Preset::TechnoStab, 0.14),
        (Preset::TechnoPercStab, 0.14 * PERC_STAB_GAIN),
    ]);
    let stab_cut = 0.85 + 0.3 * rng.f() as f32;
    b.track(
        "chords",
        synth(stab_p, |s| {
            s.filter.cutoff = (s.filter.cutoff * stab_cut).round();
        }),
        stab_v,
        -0.15,
        vec![
            fx!(Eq {
                hp: 220.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            delay(dt, 0.45, 0.35, 400.0),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::Chord, 0),
    );

    // リード (リフ): オルガンの単音 / テクノのスタブの単音 / 短く切ったパルスのリード
    let (inst, vol) = crate::compose::sound::pick_timbre(
        &mut Rng::new(p.seed, "preset:tech-house:lead"),
        "lead",
        &[
            (
                synth(Preset::DeepStab, |s| {
                    s.voices = 4;
                    (s.decay, s.sustain, s.release) = (0.35, 0.3, 0.1);
                    s.filter.cutoff = 1700.0;
                }),
                0.27,
            ),
            (
                synth(Preset::TechnoStab, |s| {
                    s.voices = 2;
                    (s.decay, s.sustain, s.release) = (0.25, 0.3, 0.1);
                    s.filter.cutoff = 1600.0;
                }),
                0.44,
            ),
            (
                synth(Preset::TechnoLead, |s| {
                    s.voices = 2;
                    (s.decay, s.sustain, s.release) = (0.2, 0.4, 0.08);
                }),
                0.28,
            ),
        ],
    )
    .clone();
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.6,
            mix: mix,
            predelay: 15.0,
            lowcut: 250.0,
            highcut: 7000.0
        })
    };
    let lead_eq = fx!(Eq {
        hp: 220.0,
        mid2: 2.0,
        mid2_freq: 2800.0
    });
    b.track(
        "lead",
        inst.clone(),
        vol,
        0.0,
        vec![
            lead_eq.clone(),
            sidechain(3.0, 3.0, 5.0, 150.0),
            // パッドが少ないぶん、左右に跳ねるディレイとリバーブを多めにして広がりを作る
            delay(dt, 0.4, 0.3, 400.0),
            hall(0.2),
        ],
        (Follow::None, lo),
    );

    // ドロップのフック (`stab_loop`、[`drop_hook`]): 主題と同じ音色の短い音を 2 小節の型で繰り返す。ディレイで飛ばし、
    // リバーブは付けない (主題と同時に鳴るのは最後のドロップだけ。hard-techno の `stab_loop` と同じ)。パッドを外したドロップの
    // 幅はスタブ `chords` と同じ
    // 主旋律の音量合わせ (候補の表の 0.44) はこのトラックに掛けない (テクノのスタブは合わせる前の 0.3 のまま)
    let loop_vol = match &inst {
        Instrument::Synth(s) if s.preset == Some(Preset::TechnoStab) => 0.3,
        _ => vol,
    };
    b.track(
        "stab_loop",
        inst.clone(),
        loop_vol,
        0.0,
        vec![
            lead_eq,
            sidechain(3.0, 3.0, 5.0, 150.0),
            crate::compose::sound::tape(
                delay(dt, 0.4, 0.3, 400.0),
                crate::compose::sound::TAPE_WEAK,
                0.2,
            ),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): 明るいプラック / FM のプラックを薄く (候補の乱数は専用の系列)
    let (l2_p, l2_g) = *Rng::new(p.seed, "preset:tech-house:lead2").pick(&[
        (Preset::TechnoPluck, 1.0),
        (Preset::TechnoFmPluck, crate::compose::sound::FM_PLUCK_GAIN),
    ]);
    b.track(
        "lead2",
        synth(l2_p, |s| {
            s.filter.cutoff = 2700.0;
            s.decay = 0.2;
        }),
        0.2 * l2_g,
        0.25,
        vec![
            fx!(Eq {
                hp: 450.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.5, 0.3, 0.2, 500.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (イントロの予告): リードと同じ音色を少し小さく
    b.track(
        "keys",
        inst,
        vol * 0.9,
        -0.1,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -1.0,
                mid2_freq: 700.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.35, 0.22, 400.0),
            hall(0.25),
        ],
        (Follow::None, lo),
    );

    // ビルド・ブリッジのロングトーン: パッドの音色を速く立ち上げる
    b.track(
        "vox",
        synth(Preset::DeepPad, |s| {
            (s.voices, s.attack, s.release) = (3, 0.1, 0.4);
            (s.filter.cutoff, s.filter.lfo_depth) = (1500.0, 0.15);
        }),
        0.15,
        0.0,
        vec![
            fx!(Eq {
                hp: 260.0,
                mid2: 2.0,
                mid2_freq: 3000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.3, 0.18, 400.0),
            fx!(Reverb {
                size: 0.55,
                damp: 0.35,
                mix: 0.2,
                predelay: 10.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, lo),
    );
}

/// 共通の編曲がヴァース・ドロップに置くパッド (`pad7`) を減らす (`Hooks::arranged`): ヴァースは外し、ドロップは後半の
/// 8 小節だけ残す (8 小節のドロップは外す)。和音は短いスタブが主。パッドはブレイク・ビルド、ドロップの後半と山の 8 小節
/// (`drop` が置く `pad`) だけ (パッドを全部外すと広がりが足りない: `stereo_width_and_mono` の Side / Mid が -12 dB)
fn arranged(b: &mut Builder, p: &Plan) {
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "pad") else {
        return;
    };
    t.clips.retain_mut(|c| {
        if c.param.is_some() || c.clip != "pad7" {
            return true;
        }
        let Some(s) = p.secs.iter().find(|s| (s.at..s.end()).contains(&c.at.bar)) else {
            return true;
        };
        match s.part {
            Part::Verse => false,
            Part::Drop | Part::Riff if c.loops >= 16 => {
                let half = c.loops / 2;
                c.at = crate::score::Pos::bar(c.at.bar + half);
                c.loops -= half;
                true
            }
            Part::Drop | Part::Riff => false,
            _ => true,
        }
    });
}

/// ヴァース: パーカッションは頭から (共通の編曲は 16 小節のヴァースの後半だけ)、スタブは後半だけ (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    if n > 8 {
        b.put("perc", k.perc, a, 8);
    }
    let ca = a + n / 2;
    b.put("chords", k.chords, ca, e - ca);
}

/// ドロップ: スタブはセクションの頭から (1 小節に 1 発)。山の 8 小節 (メロディの最高音のブロック) だけ薄いパッドを足す (`Hooks::drop`)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, cb: Option<u32>) {
    b.put("chords", p.kit.chords, s.at, s.bars);
    // 後半は `arranged` が残す `pad7` が鳴っている (山が後半なら足さず、`mixed` が音量を上げる)
    let half = kept_pad(s);
    if let Some(c) = cb.filter(|&c| c < half) {
        b.put("pad", "pad", c, (c + 8).min(half) - c);
    }
}

/// ドロップで [`arranged`] が共通の編曲のパッド (`pad7`) を残す最初の小節 (残さないドロップは終わり)
fn kept_pad(s: &Sec) -> u32 {
    if s.bars >= 16 {
        s.at + s.bars / 2
    } else {
        s.end()
    }
}

/// 後半に来た山の 8 小節のパッドの音量の倍率 (和音を 2 つ重ねて鳴らしていた頃の大きさに揃えた)
const PEAK_PAD: f32 = 1.24;

/// リフの出だしの度数の重み ([`turn_riff`]。型の中の度数だけ。配分は推測)
const HOOK_START: &[(i32, f64)] = &[(1, 0.4), (5, 0.2), (7, 0.1), (8, 0.3)];

/// ドロップのフックの型 (2 小節、16 分 32 個。度数は主音から: 1・5・7・8 だけ (どの和音の上でも半音でぶつからない)、
/// 1 つの型の音程は 2〜3 種、短い音で 2 小節に 4〜6 音。拍の裏・16 分の食いで「拍の周りを動く」スタブ)
const HOOK: &[(&str, &str)] = &[
    // 8 分の裏 2 つ + 3 拍目の 4 つ目の 16 分 / 2 小節目は最後を 7 度に
    (
        "th_hook_off",
        ".:16 . 1 . . . 1 . . . . 8 . . . . . . 1 . . . 1 . . . . . . . 7 .",
    ),
    // 3+3+4 の食い (1 拍目の 4 つ目・2 拍目の 3 つ目・3 拍目の 3 つ目)
    (
        "th_hook_33",
        ".:16 . . 1 . . 1 . . . 8 . . . . . . . . 1 . . 1 . . . . . 5 . . .",
    ),
    // 裏の 2 打と、2 小節目の最後の 16 分で次の頭へ食う
    (
        "th_hook_push",
        ".:16 . 1 . . . . 8 . . . . . . . . . . 1 . . . . 8 . . . . . . . 5",
    ),
    // 呼びかけ (1 小節目の前半に 3 打) と答え (2 小節目の後半に 2 打)
    (
        "th_hook_call",
        "1:16 . . 1 . . 8 . . . . . . . . . . . . . . . . . . . 7 . . 5 . .",
    ),
];

/// ドロップのフック (`Hooks::mixed`): ドロップの全小節に、曲ごとに 1 つ選んだ 2 小節の型 ([`HOOK`]) を主音から
/// 繰り返す (トラック `stab_loop`。共通の旋律の検査の対象外)。最後のドロップ (と、そこへ続くダブルドロップ) 以外では、主題 (`lead`・
/// ハモリ) を前半 8 小節から外して後半 8 小節で足し (8 小節ごとに要素を足す)、オクターブ上の `lead2` と高域のパッド `pad2` は外す
/// (上モノはフック・1 小節に 1 発のスタブ・後半の薄いパッドと主題。全部が揃うのは最後の山)。主題を丸ごと外すと 2 山の曲で
/// 主旋律が 60 音を切る (`melody_quality`)。パッドまで外すと広がりが足りない (`stereo_width_and_mono` の Side / Mid が -11 dB)。
/// hard-techno の `drop_riff` と同じ形。ドロップには拍の頭のライド (`ride`) も足す。docs/genres/tech-house.md 10 章
fn drop_hook(b: &mut Builder, p: &Plan) {
    let (name, text) = *Rng::new(p.seed, "tech-house-hook").pick(HOOK);
    let (name, text) = &turn_riff(p, name, text, HOOK_START);
    let hook = b.notes(name, text);
    let drops: Vec<&Sec> = p.secs.iter().filter(|s| s.part == Part::Drop).collect();
    // 主題を減らすドロップ: 最後でなく、すぐ後にドロップが続かないもの (ダブルドロップの前を外すと、続けて作った主題の後ろの
    // 頭が前の音を失って浮く。hard-techno・rawstyle と同じ理由)
    // (雛形の行ごと: 32 小節の行は 16 + 16 を 1 つの山として、行の頭 8 小節)
    let bare = crate::compose::form::bare_rows(p);
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| ["lead", "lead2", "pad2"].contains(&t.name.as_str()))
    {
        let half = t.name == "lead";
        t.clips.retain(|c| {
            c.param.is_some()
                || !bare
                    .iter()
                    .any(|&(a, e)| (a..if half { e.min(a + 8) } else { e }).contains(&c.at.bar))
        });
    }
    let ride = b.notes("th_ride", "x x x x");
    for s in drops {
        b.put("ride", &ride, s.at, s.bars);
        b.place(
            "stab_loop",
            Placement {
                clip: hook.clone(),
                at: Pos::bar(s.at),
                loops: s.bars / 2,
                transpose: 0,
                octave: p.lead_oct,
                follow: Follow::None,
                param: None,
                ahead: 0.0,
            },
        );
    }
}

/// パーカッション・シェイカーを前に出す (左右に振ってある打楽器が主役の一つ。和音・パッドが少ないぶんの広がりにもなる)
/// (`Hooks::mixed`)
fn mixed(b: &mut Builder, p: &Plan) {
    for s in p
        .secs
        .iter()
        .filter(|s| matches!(s.part, Part::Drop | Part::Riff))
    {
        let Some(&peak) = p.peaks.get(&s.at) else {
            continue;
        };
        let c = s.at + (peak - s.at) / 8 * 8;
        let (from, to) = (c.max(kept_pad(s)), (c + 8).min(s.end()));
        if from < to {
            gain_bars(b, "pad", from, to, PEAK_PAD);
        }
    }
    drop_hook(b, p);
    // イントロのパーカッション (構成の雛形の表: 型 1 のビルド・グルーヴは打楽器を少しずつ足す形で後半から、型 2 のパーカッション・
    // インは「細かいパーカッション」で頭から)。ドラムから積む入りは共通の編曲がパーカッションを頭から置く
    for s in p.secs.iter().filter(|s| s.part == Part::Intro) {
        let from = if s.tpl.is_some_and(|t| t.plays.is_some()) {
            s.at
        } else {
            s.at + s.bars / 2
        };
        if p.intro != IntroKind::DrumsFirst {
            b.put("perc", p.kit.perc, from, s.end() - from);
        }
        b.put("shaker", "shaker", from, s.end() - from);
    }
    for t in b.tracks.iter_mut() {
        match t.name.as_str() {
            "perc" => t.volume *= 1.4,
            "shaker" => t.volume *= 1.3,
            _ => {}
        }
    }
}

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章): FX なしの境界が入れる前から 30% を下回るので
/// 空いている境界には足さず (`at` は空)、既存の短いリバースシンバルの置き換え (`swap`) とリバーブのスローだけ。型の表は控えめの土台
const SPACE: SpaceDef = SpaceDef {
    at: &[],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// ドラム中心のアウトロ (ベース・リフを抜く)
const OUTRO_DRUMS: &[crate::compose::form::Role] = &[Kick, Hat, Clap, Fx];

/// 構成の雛形 (構成の回答 1 回目「2. Tech House」の型 1 (約 70 %) と 2 回目の型 2 (約 30 %))。型 1 の「16 または 32」は割合が
/// 無いので 5 割ずつ (憶測)。32 小節のドロップは 16 + 16。各セクションの中身は以前の実装のまま (ドロップのフック・ライド・
/// 主題は後半から)。型 2 のアウトロの 32 小節 (2 割) は 16 に寄せた (アウトロは 16 小節まで)
const FORMS: &[FormTemplate] = &[
    // 型 1: ミニマル・ドロップ型 (約 70 %)
    FormTemplate {
        weight: 0.7,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "ビルド・グルーヴ",
                bars: &[(16, 1.0)],
                energy: (3, 3),
                ..S
            },
            // キックの HPF・ノイズ FX・短いスネアのロール・リフの断片。最後の 1〜2 拍をミュート (表では約 70 % の曲で)
            FormSec {
                part: Part::Build,
                name: "プリ・ブレイク (ライズ)",
                bars: &[(8, 1.0)],
                energy: (3, 4),
                gap: 0.7,
                gap_beats: &[(1, 0.5), (2, 0.5)],
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・グルーヴ A",
                bars: &[(16, 0.5), (32, 0.5)],
                energy: (5, 5),
                ..S
            },
            // キック・ベース抜き。FX・パーカッション・リードの断片 (パッドは表に無い)
            FormSec {
                part: Part::Break,
                name: "ブレイクダウン",
                bars: &[(8, 0.5), (16, 0.5)],
                energy: (2, 2),
                plays: Some(&[Hat, Lead, Fx]),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・グルーヴ B",
                bars: &[(32, 1.0)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 1.0)],
                energy: (2, 2),
                plays: Some(OUTRO_DRUMS),
                ..S
            },
        ],
    },
    // 型 2: ループ抜き差し型 (約 30 %)。ライズやミュートは使わず、ベースの出し入れと打楽器の増減だけで進む
    FormTemplate {
        weight: 0.3,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "パーカッション・イン",
                bars: &[(16, 0.8), (32, 0.2)],
                energy: (2, 2),
                // 表はベース抜き。セットアップのベース (繋ぎ) がイントロの頭で消えるので、以前どおりベースは残す (deep-house と同じ。質問)
                plays: Some(&[Kick, Bass, Hat, Fx]),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "ベース & リフ・イン (A)",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (4, 4),
                ..S
            },
            // ハット・パーカッション・FX だけ
            FormSec {
                part: Part::Break,
                name: "ストリップ (ベース抜き)",
                bars: &[(8, 0.8), (16, 0.2)],
                energy: (2, 2),
                plays: Some(&[Hat, Fx]),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "フル・グルーヴ (B)",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            // スタブを抜き、キック・ベース・ハットだけ (変わり目の FX は残す)
            FormSec {
                part: Part::Verse,
                name: "2nd ストリップ",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (3, 3),
                plays: Some(&[Kick, Bass, Hat, Fx]),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 1.0)],
                energy: (2, 2),
                plays: Some(OUTRO_DRUMS),
                ..S
            },
        ],
    },
];
