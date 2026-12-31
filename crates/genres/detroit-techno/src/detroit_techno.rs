//! ジャンル detroit-techno の値 (登録簿の項目。docs/genres/detroit-techno.md)
//!
//! デトロイトテクノ: 温かいストリングス / パッドの 7 度・9 度の和音 (同じ積み方のまま平行に動く `follow: root` のスタブと、
//! 9 度を足したパッド) と、FM / アナログの短いシーケンスのリフ。909 風のドラム (硬すぎない) にハットとライドのシャッフル、
//! ベースはシンプルな反復。土台は peaktime.rs (漸進型の構成・`tracks` で全トラックを作る形・テクノのキット) と
//! deephouse.rs (9 度の和音の扱い)。
//!
//! 共通の部品 (minimal-techno などが借りる): 9 度を小節ごとに安全にする [`safe_ninths`]、ライドの型 [`RIDES`]

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KEEP, KickTune, Lift, Mo,
    Motion, OFF2, OutroKind, Perc, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex, TransitionDef,
    Valley, VaryDef,
};
use crate::compose::Part;
use crate::compose::chord_turn::{Turn, TurnDef};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::parts::detroit_techno::{RIDES, bare_drops};
use crate::compose::sound::step::{StepDef, StepPart};
use crate::compose::sound::{Alt, delay, duck, fx, gain_bars, sidechain, synth};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Chord, Follow, Instrument, Pos};
use crate::synth::{DrumKind, DrumKit, Preset, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("detroit-techno"),
    label: "Detroit Techno",
    blurb: "温かく情感のある、元祖のテクノ (120〜126 BPM)\n・7 度・9 度を積んだストリングスとパッドの和音が平行に動く。ドロップはこの和音のリフで始まることが多い\n・FM やアナログの短いシーケンスのリフが後から加わる\n・硬すぎない 909 のドラムに、ほぼまっすぐか強めに跳ねるハットとライド。曲によってリムショットやシェイカーも",
    aliases: &["detroittechno"],
    genre: Some(Genre::DetroitTechno),
    group: super::Group::Techno,
    seed_salt: 26,
    // 古典の帯 (120〜125 前後。docs/genres/detroit-techno.md 10 章)
    bpm: (120.0, 126.0),
    family: Family::Dance,
    // 短調だが暗すぎない: ドリアが主 (peaktime の短調 5 割・フリギアと分ける)、長調 2 割
    scales: &[
        (Scale::Dorian, 0.5),
        (Scale::Minor, 0.3),
        (Scale::Major, 0.2),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 1.27,
    themes: &[("city", 2.5), ("time", 2.0), ("nature", 1.0)],
    feel_energy: 0.0,
    theme: crate::compose::melody::ThemeDef {
        style: &DETROIT,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.7,
        },
        // 頭の小節のリズムを散らす型 (docs/melody.md 6.25): 2+1+2+1+2・3 つ組を 16 分ずつずらした形・3+3+3+3+4 の終わりを遅らせた形。非対称の型を通すデトロイトの曲から
        grids: &[
            "x.xx.xx.x---....",
            "..x--x--x--x--x-",
            ".x--x--x--x--x--",
            "x--x--x--x---.x-",
            ".x-x-..x-.x-x---",
            "x-x--x--x--x--x-",
            "x--x--x--x------",
            "x--x-----x--x---",
        ],
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Progressive,
        intro: (0.1, 0.4, 0.5),
        gap: 0.1,
        gap_fills: &[
            (GapFill::Kick, 0.3),
            (GapFill::Snare, 0.3),
            (GapFill::Swell, 0.4),
        ],
        long_swell: false,
        // 漸進型: 山 2〜3 つ。谷はキックを残すヴァースと、ストリングスが前に出る 8 小節のブレイク
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.4),
                (Arc::Three, 0.3),
                (Arc::Rising, 0.15),
                (Arc::Epic, 0.15),
            ],
            verse16: 0.6,
            build16: 0.3,
            fake: 0.0,
            double: 0.25,
            tail_verse: 0.2,
            outro16: 0.6,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            valleys: &[
                (Valley::Groove16, 0.4),
                (Valley::Br8, 0.4),
                (Valley::Groove8, 0.2),
            ],
        }),
        intros: &[
            (IntroKind::DrumsFirst, 0.35),
            (IntroKind::FilterOpen, 0.25),
            (IntroKind::Standard, 0.25),
            (IntroKind::Teaser, 0.15),
        ],
        outros: &[
            (OutroKind::Strip, 0.3),
            (OutroKind::FilterClose, 0.25),
            (OutroKind::BeatOnly, 0.3),
            (OutroKind::Motif, 0.15),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // シンプルな反復 (16 分の裏のギャロップ・付点 8 分・裏の「ン・タタ」)。peaktime の型 (techno・acid・roll) と分ける。
        // 下の 7 度に下がる型 (bass_funk) はハモリと半音でぶつかるので使わない
        bass: &["bass_gallop16", "bass_gallop16", "bass_dot8", "bass_off16"],
        sparse: &["bass_off16", "bass_gallop16", "bass_dot8"],
        dense: ("bass_gallop16", "bass_oct16"),
        fill: 0.3,
        accent_scale: 0.5,
        // 区切りのフィル: 初期のテクノの 16 分のスネア [F1]。タムへ下りる型は推測 (docs/structure.md 3.16)
        fills: &[
            ("fill", 0.35),
            ("fill_cut", 0.45),
            ("fill_snt", 0.2),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("stop", 0.45), ("332", 0.35), ("8th", 0.2)],
        drums: Some([HAT16, HAT8, CLAP, OFF2, KEEP]),
        setup_bass: "bass_off16",
        // 7 度・9 度を積んだスタブ (`tracks` で登録。follow: root で同じ積み方のまま平行に動く)
        chords: &[STAB_OFF, STAB_DOT, STAB_PUSH],
        arp: &["arp_pedal", "arp_techno", "arp_oct"],
        // ライド (909 のライド。`tracks` で登録、パーカッションの音は 3 つともライド)
        perc: &["dt_ride8", "dt_ride_off", "dt_ride16"],
        intro_bass: &[
            ("bass_off16", 0.4),
            ("bass_gallop16", 0.4),
            ("bass_off", 0.2),
        ],
    },
    harmony: HarmonyDef {
        hook_shapes: &[],
        colors: &[
            ("dorian IV", 0.45),
            ("borrowed iv", 0.3),
            ("secondary dominant", 0.25),
        ],
        dim: 0.0,
        sus: 0.3,
        builds: &[
            ("tonic pedal", 0.25),
            ("hold", 0.2),
            ("drop loop", 0.25),
            ("short loop", 0.15),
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
        // 三和音で書き、7 度・9 度はスタブ・パッドの積み方で鳴らす (進行に (7) を付けると sus・ドリアの IV が入らない)。
        // 和音は 2 小節ずつ、i–VII–VI の下がる平行移動・i–iv (ドリアでは i–IV) のヴァンプ
        minor: &[
            ("1 | 1 | 7 | 7", "6 | 6 | 7 | 7"),
            ("1 | 1 | 4 | 4", "1 | 1 | 4 | 4"),
            ("1 | 1 | 6 | 6", "7 | 7 | 1 | 1"),
            ("1 | 1 | 4 | 4", "6 | 6 | 7 | 7"),
            ("1 | 1 | 7 | 7", "1 | 1 | 4 | 4"),
            ("1 | 1 | 3 | 3", "4 | 4 | 1 | 1"),
        ],
        major: &[
            ("1 | 1 | 4 | 4", "1 | 1 | 4 | 4"),
            ("1 | 1 | 6 | 6", "4 | 4 | 5 | 5"),
            ("4 | 4 | 1 | 1", "6 | 6 | 5 | 5"),
        ],
        phrygian: None,
        mixolydian: Some(&[
            ("1 | 1 | 7 | 7", "1 | 1 | 4 | 4"),
            ("1 | 1 | 4 | 4", "7 | 7 | 1 | 1"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Techno,
        // 定番 (techno) のほかは、今あるキットの一部の部品に替える (docs/genres/detroit-techno.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::Tr808, 0.77)),
                    None,
                    Some((DrumKit::Tr808, 1.07)),
                    Some((DrumKit::Tr808, 1.08)),
                ],
            ),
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
        ],
        kick_tune: KickTune::Root(31.35),
        chimes: (8, 14.0, -9.0, 1.0, 0.3),
        // ライドの 3 つの音 (明るさ・長さ・高さ)
        percs: [
            Perc {
                kind: DrumKind::Ride,
                kit: true,
                decay: Some(0.7),
                tone: Some(0.5),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Ride,
                kit: true,
                tune: Some(-1.0),
                decay: Some(1.0),
                tone: Some(0.4),
            },
            Perc {
                kind: DrumKind::Ride,
                kit: true,
                tune: Some(1.0),
                decay: Some(0.5),
                tone: Some(0.6),
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser), Mo::Off],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Warm],
            textures: &[Tex::Clean, Tex::Warm, Tex::Dark],
        },
        // リフのジャンルは主旋律の層を足さない
        lead_layers: None,
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        // 硬すぎない 909: キックを少し控えめ、ハットは明るすぎず。フィルの型でスネアの 16 分が減った分の高域を、
        // ハット (+1.8 dB) と裏のオープンハット (+2.2 dB) で補う (`master_highs`)
        drum_mix: DrumMix {
            kick: 0.48,
            backbeat: Backbeat::Clap,
            hat_tone: 0.5,
            hat_vol: 0.32,
            hat_lp: 10000.0,
            ohat_vol: 0.285,
            notch: true,
        },
        // 曲ごとに 2 つのモード (ユーザーの仕様、docs/genres/detroit-techno.md 11 章): ストレート系 50.0 / 51.6 % と
        // シャッフル系 56.3 / 57.8 % が半々 (半々は憶測)。ハット・シェイカー・ライド (perc)・リムショットだけ
        // (キック・クラップ・ベース・和音はストレート)
        swing: Some((&[32.0, 33.0, 36.0, 37.0], &["hat", "shaker", "perc", "rim"])),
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
        // ダブのスタブ (帰還 0.5) のエコーはフレーズの一部なので自前
        share: Some(&crate::compose::sound::space::ShareDef {
            ret: (0.58, 0.7),
            scale: &[("lead", 0.8, 1.0)],
            own: &[("chords", "delay")],
            // 残響ごと沈むパッドも共有に (返りのダッキング)
            pump: 1.45,
            ..crate::compose::sound::space::ShareDef::STD
        }),
        chord_turn: Some(TurnDef {
            share: 0.7,
            track: "chords",
            bar4: &[(Turn::Add, 0.5), (Turn::Push, 0.3), (Turn::Cut, 0.2)],
            bar8: &[(Turn::Head, 0.5), (Turn::Add, 0.3), (Turn::Cut, 0.2)],
        }),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: true,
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
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.6,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.3, 0.0),
        downlift: false,
        chimes: (0.25, 0.35),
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
    // 構成は表の雛形 (構成の回答 2 回目「2. Detroit Techno」。docs/genres/detroit-techno.md 13 章)
    form_templates: FORMS,
    ..GenreDef::DEFAULT
};

/// スタブの型 (1 小節、follow: root): 1・3 拍目の裏 / 付点 8 分の 3 発 / 4 拍目の裏の押し。`*7` は 9 度を抜いた版
const STAB_OFF: &str = "dtstab_off";
const STAB_DOT: &str = "dtstab_dot";
const STAB_PUSH: &str = "dtstab_push";
const STABS: &[(&str, &str)] = &[
    (STAB_OFF, ".:8 [1 3 5 7 9]:8 .:4 .:8 [1 3 5 7 9]:4."),
    (STAB_DOT, "[1 3 5 7 9]:8. [1 3 5 7 9]:8. [1 3 5 7 9]:8 .:2"),
    (STAB_PUSH, "[1 3 5 7 9]:4 .:2 .:8 [1 3 5 7 9]:8"),
    ("dtstab_off7", ".:8 [1 3 5 7]:8 .:4 .:8 [1 3 5 7]:4."),
    ("dtstab_dot7", "[1 3 5 7]:8. [1 3 5 7]:8. [1 3 5 7]:8 .:2"),
    ("dtstab_push7", "[1 3 5 7]:4 .:2 .:8 [1 3 5 7]:8"),
];

/// パッド (follow: chord_near) の 9 度を足した和音と、9 度を抜いた版 (共通の `pad`)
const PAD9: &str = "dtpad9";

/// リムショットのシンコペーション (1 小節、16 分の隙間): キックの拍の頭 (1・5・9・13 番目の 16 分) には置かない ([DT1])
const RIMS: &[(&str, &str)] = &[
    ("dt_rim_a", ".:16 . . x . . x@85 . . x . . . . x@85 ."),
    ("dt_rim_b", ".:16 . . x . . . x@85 . . x . . x@85 . ."),
];

/// ライドに足すパーカッション (曲ごと、新しい系列 `detroit-techno-perc2`): 0 = 足さない (5 割)・1 = リムショットの
/// シンコペーション・2 = シェイカーの 16 分 (2.5 割ずつ。割合は憶測)。ユーザーの仕様 (docs/genres/detroit-techno.md 11 章)
fn extra_perc(p: &Plan) -> (u8, &'static str) {
    let mut r = Rng::new(p.seed, "detroit-techno-perc2");
    let kind = if r.chance(0.5) {
        0
    } else if r.chance(0.5) {
        1
    } else {
        2
    };
    (kind, r.pick(RIMS).0)
}

/// 足すパーカッションを `a`〜`e` に置く。シェイカーは共通の編曲が山の 8 小節 (`cb`〜) に置く分を避ける
fn put_extra(b: &mut Builder, p: &Plan, a: u32, e: u32, cb: Option<u32>) {
    match extra_perc(p) {
        (1, rim) => b.put("rim", rim, a, e - a),
        (2, _) => {
            let (c, ce) = cb.map_or((e, e), |c| (c.clamp(a, e), (c + 8).clamp(a, e)));
            b.put("shaker", "shaker", a, c - a);
            b.put("shaker", "shaker", ce, e - ce);
        }
        _ => {}
    }
}

/// 主題のリフ (FM / アナログの短いシーケンス): 16 分の食いと付点 8 分の 3+3+…の型。拍の頭の 8 分以上の音を 1 つは入れる
pub static DETROIT: Style = Style {
    cells: &[
        "x-.x-.x-..x-x-..",
        "x--x--x--x--x-..",
        "..x-.x-.x--x....",
        "x-.x-...x-.x-.x-",
        "x--x--x-x-..x-..",
        "...x-.x-x--x....",
    ],
    tails: &["x--x--x-x-------", "..x-.x-.x-------", "x-.x-...x-------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 6,
    p_app: 0.0,
    p_skip: 0.15,
    p_repeat: 0.1,
    max_run: 2,
    mutate: 0.55,
    bars: 2,
    pickup: 0.85,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    // 主題を前半から外すドロップ (`mixed`) では 9 小節目の入りに弱起が付く
    pickup_mid: 0.5,
    contours: &[Contour::Wave, Contour::Arch, Contour::Wave],
    climax: (0.5, 0.85),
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
    motions: DETROIT_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

const DETROIT_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Chord, 0.4),
    (crate::compose::melody::Motion::Common, 0.3),
    (crate::compose::melody::Motion::Guide, 0.3),
];

/// 曲ごとのベース (docs/genres/detroit-techno.md 18 章): 定番の saw・四角波・リース風。基音とサブの大きさ (音量 × 波形・`sub`) は
/// どれも同じで、違うのは 2 倍音から上だけ。定番のほかは `preset` を外し、波形を上書きする型 (`sound::uppers`) を掛けない
const BASSES: &[Alt] = &[
    (Preset::TechnoBass, 0.5, 0.3, |_| {}),
    // 四角波の基音は saw の 2 倍なので、音量を半分、サブを 2 倍に
    (Preset::TechnoBass, 0.3, 0.175, |s| {
        s.preset = None;
        s.osc = Wave::Pulse;
        s.sub = 0.94;
    }),
    // 2 本目の saw は 1 オクターブ上から少しずらす: うなりは 2 倍音から上だけで、基音は揺れない
    (Preset::TechnoBass, 0.2, 0.29, |s| {
        s.preset = None;
        (s.osc2_level, s.osc2_pitch) = (0.5, 12.3);
        s.filter.sustain = 0.5;
    }),
];

/// デトロイトテクノの音程のあるパートのトラック
pub fn tracks(b: &mut Builder, p: &Plan, ghost: bool) {
    for &(name, text) in STABS.iter().chain(RIDES).chain(RIMS) {
        b.notes(name, text);
    }
    // 9 度は内声 (2 度として最低音から 1 オクターブの中。トップノートは三和音のまま滑らかに動く)
    b.notes(PAD9, "[1 2 3 5]:1");
    let mut rng = Rng::new(p.seed, "detroit-techno-sound");
    let mut alt = Rng::new(p.seed, "preset:detroit-techno");
    let lo = p.lead_oct;
    let src = if ghost { "kick_sc" } else { "kick" };
    let dt = *rng.pick(&[0.75, 0.75, 0.5]);

    // リムショット (909 の乾いた短い音。曲の 1/4 でドロップ・ヴァースの後半に、[`put_extra`])
    b.track(
        "rim",
        crate::compose::sound::drum(DrumKind::Rim, |d| d.kit = DrumKit::Techno),
        0.12,
        0.2,
        vec![fx!(Eq { hp: 400.0 })],
        (Follow::None, 0),
    );

    // ベース: サブの付いた短いベース (シンプルな反復)。中域の波形は曲ごと ([`BASSES`])。浅めのサイドチェイン
    let bass_cut = (240.0 + 80.0 * rng.f()).round() as f32;
    let (mut bass, bass_vol) = crate::compose::sound::pick_alt(p, "bass", BASSES);
    if let Instrument::Synth(s) = &mut bass {
        s.filter.cutoff = bass_cut;
    }
    b.track(
        "bass",
        bass,
        bass_vol,
        0.0,
        vec![
            fx!(Drive {
                amount: 1.4,
                mix: 0.2
            }),
            fx!(Eq {
                hp: 38.0,
                mid: -3.0,
                mid_freq: 300.0
            }),
            sidechain(6.0, 8.0, 1.0, 90.0),
        ],
        (Follow::Root, -2),
    );

    // 温かいストリングスのパッド (9 度を足した和音が主。キックで軽くうねらせる)
    let (pad_p, pad_g) = *alt.pick(&[
        (
            Preset::DeepStringPad,
            crate::compose::sound::STRING_PAD_GAIN,
        ),
        (Preset::StringPad, 0.8),
    ]);
    b.track(
        "pad",
        synth(pad_p, |s| {
            s.filter.lfo_period = *rng.pick(&[16.0, 8.0]);
            s.filter.cutoff *= 0.9;
        }),
        0.12 * pad_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 300.0,
                lp: 7000.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.3,
                phase: 0.5
            }),
            fx!(Reverb {
                size: 0.8,
                mix: 0.3,
                predelay: 30.0,
                lowcut: 250.0,
                highcut: 6500.0
            }),
            duck(src, 0.45, 0.9),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::ChordNear, 0),
    );

    // スタブ: 7 度・9 度を積んだシンセストリングス / コードメモリー風の saw。follow: root で同じ積み方のまま平行に動く
    let stab_cut = (900.0 + 500.0 * rng.f()).round() as f32;
    let (stab_p, stab_g) = *Rng::new(p.seed, "preset:detroit-techno:chords").pick(&[
        (
            Preset::DeepChordStab,
            crate::compose::sound::CHORD_STAB_GAIN,
        ),
        (Preset::DiscoStrings, 0.9),
    ]);
    b.track(
        "chords",
        synth(stab_p, |s| {
            s.filter.cutoff = stab_cut;
            (s.attack, s.decay, s.sustain, s.release) = (0.004, 0.35, 0.2, 0.2);
            s.voices = 10;
        }),
        0.11 * stab_g,
        -0.15,
        vec![
            fx!(Eq {
                hp: 220.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            crate::compose::sound::tape(
                delay(dt, 0.45, 0.25, 400.0),
                crate::compose::sound::TAPE_WEAK,
                0.17,
            ),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::Root, 0),
    );

    // アルペジオ: FM のプラック (ドロップの後半・ビルド)
    let (arp_p, arp_g) = *alt.pick(&[
        (Preset::TechnoFmPluck, crate::compose::sound::FM_PLUCK_GAIN),
        (Preset::FmBell, 0.6),
    ]);
    b.track(
        "arp",
        synth(arp_p, |s| {
            s.filter.cutoff = s.filter.cutoff.min(5000.0);
            s.decay *= 0.8;
        }),
        0.11 * arp_g,
        0.0,
        vec![
            fx!(Eq { hp: 300.0 }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.4
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            delay(dt, 0.45, 0.25, 400.0),
        ],
        (Follow::Chord, 0),
    );

    // リード (主題のリフ): FM のシーケンス / アナログ (saw) のシーケンス。2 声 (ドロップのハモリ)
    let presence = |hp: f32| {
        fx!(Eq {
            hp: hp,
            mid2: 3.0,
            mid2_freq: 2800.0
        })
    };
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.8,
            mix: mix,
            predelay: 20.0,
            lowcut: 250.0,
            highcut: 7000.0
        })
    };
    let (inst, vol) = if alt.chance(0.5) {
        (
            synth(Preset::TechnoFmPluck, |s| {
                s.voices = 3;
                (s.decay, s.release) = (0.28, 0.12);
                s.filter.cutoff = 3200.0;
            }),
            0.3 * crate::compose::sound::FM_PLUCK_GAIN,
        )
    } else {
        (
            synth(Preset::TechnoPluck, |s| {
                s.voices = 3;
                (s.decay, s.sustain, s.release) = (0.3, 0.15, 0.12);
                s.filter.cutoff = 1500.0;
            }),
            0.3,
        )
    };
    b.track(
        "lead",
        inst,
        vol,
        0.0,
        vec![
            // プレゼンスは vox より 0.5 dB 強く: 主題を前半から外したドロップでは、主題がアルペジオと同時に入る
            // (主役の聞き取りやすさ `lead_stands_out` の 1k–5k)。FM の pluck は 1k–5k の芯が 1.5 kHz 付近にあるので、
            // そこも +1.5 dB (seed 1 の drop で下限 −4.5 に対し −4.66 → −4.06 dB)
            fx!(Eq {
                hp: 220.0,
                mid: 1.5,
                mid_freq: 1500.0,
                mid2: 3.5,
                mid2_freq: 2800.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.4, 0.22, 400.0),
            hall(0.16),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): ベルを薄く
    b.track(
        "lead2",
        synth(Preset::FmBell, |s| {
            s.filter.cutoff = 3600.0;
            (s.decay, s.release) = (0.35, 0.2);
            s.fm_index *= 0.6;
        }),
        0.12,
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

    // 鍵盤 (ブレイクの主題・予告): FM のエレピ
    b.track(
        "keys",
        synth(Preset::FmEpiano, |s| s.filter.cutoff *= 0.8),
        0.26,
        -0.1,
        vec![
            fx!(Eq {
                hp: 160.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.4, 0.25, 400.0),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ビルドのロングトーン: ストリングス
    b.track(
        "vox",
        synth(Preset::StringPad, |s| {
            (s.attack, s.release) = (0.15, 0.5);
            s.filter.cutoff = 2200.0;
        }),
        0.14,
        0.0,
        vec![
            presence(260.0),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
            fx!(Reverb {
                size: 0.75,
                damp: 0.3,
                mix: 0.22,
                predelay: 10.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, lo),
    );
}

/// 和音の 9 度 (根音の 1 つ上のスケールの音) が根音の半音上 (短 9 度) にならないか (小節の和音が全部)
fn ninth_ok(p: &Plan, chord: &str) -> bool {
    chord.split_whitespace().all(|c| {
        let rc = Chord::parse(c).unwrap().resolve(p.scale);
        p.scale.semis(rc.root_step + 1) - p.scale.semis(rc.root_step) != 1
    })
}

/// 9 度を積んだ 1 小節の型の配置を小節ごとに見て、9 度が短 9 度になる和音の小節だけ `pairs` の (9 度の版, 抜いた版) の
/// 抜いた版に替える (配置を同じ版が続く小節の塊に分ける)。小節の頭に無い配置・先取り (`ahead`) の配置は全体を抜いた版に。
/// 乱数は使わない。編曲の後 (`Hooks::arranged`) に呼ぶ。deephouse の `safe_ninths` (配置ごと・chords だけ) を小節ごと・
/// トラック指定にしたもの (minimal-techno などが借りる)
pub fn safe_ninths(b: &mut Builder, p: &Plan, track: &str, pairs: &[(&str, &str)]) {
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) else {
        return;
    };
    let mut out = vec![];
    for pl in std::mem::take(&mut t.clips) {
        let Some(&(_, plain)) = pairs.iter().find(|x| x.0 == pl.clip && pl.param.is_none()) else {
            out.push(pl);
            continue;
        };
        if pl.at.beat != 1.0 || pl.ahead != 0.0 {
            out.push(crate::score::Placement {
                clip: plain.into(),
                ..pl
            });
            continue;
        }
        let ok = |bar: u32| {
            // sus2 では 2 度と 3 度 (= sus の音) が同じ高さになる密集のパッドも抜いた版に (鳴る高さは同じ)
            p.chords
                .get(bar as usize - 1)
                .is_none_or(|c| ninth_ok(p, c) && !(track == "pad" && c.contains("sus2")))
        };
        let (a, e) = (pl.at.bar, pl.at.bar + pl.loops.max(1));
        let mut i = a;
        while i < e {
            let k = ok(i);
            let mut j = i + 1;
            while j < e && ok(j) == k {
                j += 1;
            }
            out.push(crate::score::Placement {
                clip: if k { pl.clip.clone() } else { plain.into() },
                at: Pos::bar(i),
                loops: j - i,
                ..pl.clone()
            });
            i = j;
        }
    }
    t.clips = out;
}

/// 山の継ぎ目の FX を間引き、パッドの三和音 (共通の編曲の `pad`・`pad7`) を 9 度を足した和音に替え、スタブ・パッドの 9 度を小節ごとに安全にする (`Hooks::arranged`)
fn arranged(b: &mut Builder, p: &Plan) {
    // 構成の雛形の 32 小節の山の継ぎ目の FX は半分だけ (控えめのジャンルの FX なしの境界 30〜40 %。値は憶測)
    crate::compose::parts::peaktime::thin_seams(b, p, 0.5);
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "pad") {
        for c in t.clips.iter_mut().filter(|c| c.param.is_none()) {
            if c.clip == "pad" || c.clip == "pad7" {
                c.clip = PAD9.into();
            }
        }
    }
    safe_ninths(b, p, "pad", &[(PAD9, "pad")]);
    safe_ninths(
        b,
        p,
        "chords",
        &[
            (STAB_OFF, "dtstab_off7"),
            (STAB_DOT, "dtstab_dot7"),
            (STAB_PUSH, "dtstab_push7"),
        ],
    );
}

/// ヴァース: ストリングスのパッドを頭から敷いて開き、スタブは後半から (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    let half = n / 2;
    b.put("pad", PAD9, a, n);
    b.sweep("pad", "filter.cutoff", a, n, 900.0, 2600.0);
    b.put("chords", k.chords, a + half, n - half);
    b.sweep("chords", "filter.cutoff", a + half, n - half, 600.0, 1500.0);
    put_extra(b, p, a + half, a + n, None);
}

/// ドロップ: スタブとストリングスのパッドは頭から。アルペジオは後半から (最後のドロップは頭から、主題を前半から外すドロップは
/// 主題と一緒に後半から) (`Hooks::drop`)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, cb: Option<u32>) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    let half = n / 2;
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == super::Part::Drop)
        .is_some_and(|x| x.at == a);
    b.put("chords", k.chords, a, n);
    b.hold("chords", "filter.cutoff", a, 1800.0);
    // パッドは共通の編曲が頭から置く (`arranged` が `PAD9` に替える)
    b.hold("pad", "filter.cutoff", a, 2400.0);
    let ca = if last {
        a
    } else if bare_drops(p).iter().any(|x| x.0 == a) {
        a + half
    } else {
        cb.map_or(a + half, |c| c.min(a + half))
    };
    b.put("arp", k.arp, ca, e - ca);
    b.sweep("arp", "filter.cutoff", ca, e - ca, 1200.0, 4000.0);
    put_extra(b, p, a, e, cb);
}

/// ドロップのパッドの音量の倍率 (同じ和音を 2 回重ねて鳴らしていた頃の大きさに揃えた)
const DROP_PAD: f32 = 1.26;

/// ドロップの頭は和音のリフ (`Hooks::mixed`): 最後でなく、すぐ後にドロップが続かないドロップ では、主題 (`lead`) を
/// 前半 8 小節から外して後半から足し、オクターブ上の `lead2` は外す (ドロップの頭は 7 度・9 度のスタブとストリングスのパッド・ベース・
/// リズム)。最後のドロップ (とダブルドロップ) は頭から主題が揃う。tech-house の `drop_hook`・minimal-techno の `drop_loop` と同じ規則。
/// docs/genres/detroit-techno.md 10 章
fn mixed(b: &mut Builder, p: &Plan) {
    for s in p
        .secs
        .iter()
        .filter(|s| matches!(s.part, Part::Drop | Part::Riff))
    {
        gain_bars(b, "pad", s.at, s.end(), DROP_PAD);
    }
    let bare = bare_drops(p);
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
}

/// ビルド: スタブのフィルタを開いていく (`Hooks::build`)
fn build(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n) = (s.at, s.bars);
    b.put("chords", p.kit.chords, a, n);
    b.sweep("chords", "filter.cutoff", a, n, 500.0, 2400.0);
}

/// ステップ型 LFO (docs/preset_plan.md 5.6): 曲の 4 割で、ドロップと後半のビルドにシーケンス (主題のリフ・アルペジオ) のカットオフ
const STEP: StepDef = StepDef {
    share: 0.4,
    parts: &[
        StepPart {
            track: "lead",
            rate: 0.25,
            cutoff: 1.0,
            reso: 0.12,
            amp: 0.0,
            drive: 0.0,
        },
        StepPart {
            track: "arp",
            rate: 0.25,
            cutoff: 1.2,
            reso: 0.15,
            amp: 0.0,
            drive: 0.0,
        },
    ],
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 10 章)。型の表は 控えめの土台 (`SPACE_CALM`)
const SPACE: SpaceDef = SpaceDef {
    at: &[(Part::Outro, 0.05)],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 2 回目「2. Detroit Techno」の表のとおり)。32 小節のドロップは 16 + 16。各セクションの中身は以前の
/// 実装のまま (ストリングスのパッドとスタブ、主題を前半から外すドロップ、追加のパーカッション)。アウトロの「32 (2 割)」は共通の
/// 決まり (16 小節まで) で 16 だけ。ビルドは無い (表では無いセクション: スネアロールのビルドアップ)
const FORMS: &[FormTemplate] = &[
    // 型 1: ソウルフル・レイヤー型 (約 75 %)
    FormTemplate {
        weight: 0.75,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "リズム & シンセ・イン",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "グルーヴ確立",
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (3, 3),
                ..S
            },
            // キックを鳴らしたまま、ストリングスのパッドが上から入る (表ではストリングス・イン)
            FormSec {
                part: Part::Drop,
                name: "コード / ストリングス展開",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (4, 5),
                ..S
            },
            // パッドと主旋律を抜き、リズムとベースだけ (表「ストリップ」)
            FormSec {
                part: Part::Verse,
                name: "ストリップ (ドラム & ベース)",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (3, 3),
                plays: Some(&[Kick, Bass, Hat, Clap, Fx]),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・リプライズ",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 1.0)],
                energy: (2, 2),
                ..S
            },
        ],
    },
    // 型 2: マシーン・ファンク型 (約 25 %)。パッドの情緒よりベースと短いスタブ・ハットで押す
    FormTemplate {
        weight: 0.25,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ・ビート",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (2, 2),
                ..S
            },
            // ベースとスタブの反復 (主旋律・アルペジオは B から)
            FormSec {
                part: Part::Drop,
                name: "リフ & ベース A",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (4, 4),
                plays: Some(&[Kick, Bass, Hat, Clap, Chords, Fx]),
                ..S
            },
            // キック抜け。スタブとハット・パーカッション、FX
            FormSec {
                part: Part::Break,
                name: "ブレイク (パーカッション)",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (2, 2),
                plays: Some(&[Hat, Chords, Fx]),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "リフ & ベース B",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "ストリップ・アウト",
                bars: &[(16, 1.0)],
                energy: (2, 2),
                ..S
            },
        ],
    },
];
