//! ジャンル happy-hardcore (Happy Hardcore) の値 (登録簿の項目。docs/genres/happy-hardcore.md)
//!
//! 166〜176 BPM の歪んだ 4 つ打ち (キット hardcore) + 裏のオープンハット。長調 8 割の歌もの (song) で、ヴァースと
//! ブレイクはピアノ (8 分・16 分のスタブ、ブレイクは主題)、サビは明るいリード (saw / 矩形 / フーバー) の下で
//! ピアノのスタブとスーパーソーの 8 分裏のスタブを重ねる。ベースは 8 分裏の明るい矩形 / saw。曲の 7 割で、ヴァースとサビの
//! 4 つ打ちの上にブレイクビーツの層 (`brk`) を重ねる (90 年代中ごろの決め手。docs/genres/happy-hardcore.md 11 章)。
//! jcore (FM の音色・キックをブレイクビーツの型に替える) とは、音色 (ピアノ + ノコギリ波、fm4 を使わない)・ドラム (キックは
//! 4 つ打ちのまま)・調で分ける。
//!
//! ハードコア系の共通の部品 (UK hardcore・hard techno・gabber が借りる): フーバー `Preset::HardHoover`、スーパーソーのスタブ
//! `Preset::HardSawStab`、ピアノのスタブの型 [`PIANO_STABS`]、キット `DrumKit::Hardcore` (gabber の変種)

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef,
};
use crate::compose::melody::{Contour, Figure, Motion as M, Op::*, Style};
use crate::compose::sound::{adsr, drum, duck, fx, sidechain, synth};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Follow;
use crate::score::Scale::{self, *};
use crate::synth::{DrumKind, DrumKit, Preset};

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("happy-hardcore"),
    label: "Happy Hardcore",
    aliases: &["happyhardcore"],
    genre: Some(Genre::HappyHardcore),
    group: super::Group::Hardcore,
    seed_salt: 17,
    // 英国の曲は 170 前後 (docs/new_genres.md N3.3)。jcore (164〜174) と重ねて繋がる
    bpm: (166.0, 176.0),
    family: Family::Dance,
    // 長調 8 割 (UK hardcore・jcore との違い)。明るさの設定でも長調系を残す
    scales: &[
        (Scale::Major, 0.8),
        (Scale::Mixolydian, 0.1),
        (Scale::Minor, 0.1),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Minor],
    master_volume: 1.15,
    themes: &[
        ("festival", 3.0),
        ("fantasy", 2.0),
        ("adventure", 1.5),
        ("race", 1.0),
    ],
    feel_energy: 0.8,
    theme: crate::compose::melody::ThemeDef {
        style: &HAPPY,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.6,
        line: crate::compose::melody::Line {
            arc: 0.85,
            gap_fill: 0.85,
        },
        stair: 0.85,
        climaxes: &[(0.5, 0.85), (0.5, 0.85), (0.25, 0.5)],
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Song,
        intro: (0.2, 0.5, 0.3),
        gap: 0.4,
        // サビの前はスネアロールが主
        gap_fills: &[
            (GapFill::Snare, 0.7),
            (GapFill::Kick, 0.2),
            (GapFill::Swell, 0.1),
        ],
        long_swell: false,
        // 歌もの型: ヴァース (ピアノ) → サビ (リード)、ピアノのブレイク (8〜16) → スネアロール → サビ
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.35),
                (Arc::Three, 0.15),
                (Arc::Early, 0.2),
                (Arc::Epic, 0.3),
            ],
            verse16: 0.5,
            build16: 0.0,
            fake: 0.0,
            double: 0.3,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            valleys: &[(Valley::Br8, 0.6), (Valley::Br16, 0.4)],
        }),
        intros: &[
            (IntroKind::DrumsFirst, 0.4),
            (IntroKind::Standard, 0.4),
            (IntroKind::FilterOpen, 0.2),
        ],
        outros: &[
            (OutroKind::BeatOnly, 0.4),
            (OutroKind::Strip, 0.3),
            (OutroKind::FilterClose, 0.3),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // 裏打ちが主 (ハッピーハードコアの弾むベース)。4 分間隔だけの型 (8 分裏) に偏らないよう、16 分の裏・ギャロップ・
        // ローリングを混ぜる
        bass: &[
            "bass_off",
            "bass_off16",
            "bass_gallop16",
            "bass_off16",
            "bass_roll",
        ],
        sparse: &["bass_off16", "bass_gallop16"],
        dense: ("bass_off16", "bass_roll"),
        fill: 0.4,
        accent_scale: 0.8,
        accents: &[("8th", 0.4), ("332", 0.3), ("stop", 0.3)],
        drums: Some([HAT16, HAT8, CLAP, OFF, &["perc_trance", "perc_trance2"]]),
        setup_bass: "bass_off16",
        // ピアノのスタブ (裏打ち / 16 分のロール / 3+3+2)
        chords: &["hh_pno_off", "hh_pno_roll", "hh_pno_332"],
        arp: &["arp_updown", "arp_up"],
        perc: &["perc_trance"],
        intro_bass: &[("bass_off16", 0.6), ("bass_gallop16", 0.4)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("push", 0.25), ("slow", 0.15)],
        colors: &[
            ("secondary dominant", 0.4),
            ("borrowed bVI-bVII", 0.3),
            ("dorian IV", 0.3),
        ],
        dim: 0.05,
        sus: 0.3,
        builds: &[
            ("rising", 0.15),
            ("drop loop", 0.2),
            ("descending", 0.15),
            ("tonic pedal", 0.1),
            ("hold", 0.1),
            ("short loop", 0.1),
            ("accel", 0.1),
            ("subdominant hold", 0.1),
        ],
        inversion: None,
        hook_colors: 0.3,
        // 最後のサビの前で半音・全音上げる (セクションの頭。ユーザーの決定: 転調は happy / UK hardcore のサビ前だけ)
        lift: Lift::Chance(0.4),
        lift_semis: &[1, 2],
        lift_m3: false,
        // 一時転調はしない (転調はサビ前の上げだけ、という指定)
        away: 0.0,
        diatonic: false,
        iv_over_v: true,
        build_no_dim: true,
        sus_seven: false,
    },
    progs: ProgDef {
        // I–V–vi–IV、vi–IV–I–V、I–vi–IV–V、IV–V–iii–vi (docs/new_genres.md N3.3)
        major: &[
            ("1 | 5 | 6 | 4", "1 | 5 | 4 | 5"),
            ("6 | 4 | 1 | 5", "6 | 4 | 5 | 1"),
            ("1 | 6 | 4 | 5", "1 | 6 | 4 5 | 1"),
            ("4 | 5 | 3 | 6", "4 | 5 | 1 | 1"),
        ],
        minor: &[
            ("6 | 7 | 1 | 1", "6 | 7 | 5(maj) | 1"),
            ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Hardcore,
        // キット hardcore の終点 56 Hz (MIDI 33.3) から主音へ
        kick_tune: KickTune::Root(33.3),
        chimes: (12, 26.0, -2.0, 0.9, 0.35),
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(5.0),
                decay: Some(0.4),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(2.0),
                tone: Some(0.6),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(0.5),
                tone: Some(0.9),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[Mo::M(Motion::Chorus), Mo::Off],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Warm],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm],
        },
        lead_layers: None,
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.55,
            backbeat: Backbeat::Clap,
            hat_tone: 0.75,
            hat_vol: 0.13,
            hat_lp: 0.0,
            // 裏のオープンハットを前に
            ohat_vol: 0.18,
            notch: false,
        },
        swing: None,
        ghost: false,
        drum_clash: &[],
        lead_alt: &[],
        classic: None,
        lead_harm: None,
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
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
        // 展開の直前の合いの手 (オケヒ) は使わない
        orch_fill: 0.0,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.6,
        rev_kick: 0.3,
        uplift: true,
        impact: (0.6, 0.4),
        downlift: false,
        chimes: (0.2, 0.3),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: Some(breakbeat),
        arranged: None,
        mixed: None,
        finish: None,
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        instruments: None,
        orch: None,
    },
    // ピアノのスタブ: ヴァースは元の型 / 8 分裏 + 押し / 付点、サビは元の型 / 付点 / 8 分裏、ブレイクはストライドか分散。
    // 食い (先取り) を多めに
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.5),
            (("offpush", super::Block), 0.3),
            (("eighth", super::Spread), 0.2),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.5),
            (("dot8", super::Block), 0.25),
            (("off8", super::Block), 0.25),
        ],
        brk: &[
            (("stride", super::Stride), 0.5),
            (("eighth", super::Spread), 0.5),
        ],
        answer: 0.2,
        anticipate: 0.35,
        arp: &[(("updown", 16), 0.4), (("up", 16), 0.3), (("oct", 16), 0.3)],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 1.0,
    ..GenreDef::DEFAULT
};

/// 主旋律: 歌える線 (1 小節 4〜8 音、順次が主、問いと答え)。jcore より音数を少なく、8 分と 4 分が主
static HAPPY: Style = Style {
    cells: &[
        "x-x-x-x-x---x---",
        "x---x-x-x-x-x---",
        "x-x-x---x-x-x-x-",
        "x---x---x-x-x---",
        "x-x---x-x---x---",
        "x---x-x---x-x-x-",
    ],
    tails: &["x-x-x-----------", "x---x-x-x-------", "x-x-x---x-------"],
    ends: &[],
    notes: (4, 8),
    strong: &[0, 8],
    max_leap: 5,
    lo: -3,
    hi: 8,
    p_app: 0.2,
    p_skip: 0.15,
    p_repeat: 0.1,
    max_run: 4,
    mutate: 0.4,
    bars: 2,
    pickup: 0.6,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.4), (4, 0.4), (6, 0.2)],
    pickup_mid: 0.3,
    contours: &[
        Contour::Arch,
        Contour::Rise,
        Contour::Wave,
        Contour::Descend,
        Contour::Valley,
    ],
    climax: (0.5, 0.85),
    forms: &[&[Same, Tail], &[Same, Seq], &[Same, Keep], &[Same, Tail]],
    figures: &[
        (Figure::Line, 0.7),
        (Figure::Arp, 0.15),
        (Figure::Pedal, 0.05),
        (Figure::Repeat, 0.1),
    ],
    p_oct: 0.1,
    leap_long: 0.5,
    step: 0.85,
    motions: &[
        (M::Chord, 0.35),
        (M::Guide, 0.25),
        (M::Common, 0.1),
        (M::Tension, 0.1),
        (M::Penta, 0.2),
    ],
    motion: M::Chord,
};

/// ヴァース: ピアノのスタブを頭から、パッドを薄く。後半に (16 小節のヴァースだけ) アルペジオ
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("chords", p.kit.chords, a, n);
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 1500.0);
    if n > 8 {
        let h = a + n / 2;
        b.put("arp", p.kit.arp, h, e - h);
    }
}

/// サビ: ピアノのスタブとスーパーソーの 8 分裏のスタブを頭から、アルペジオは後半から (山のブロックがあればそこ。最後は頭から)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("chords", p.kit.chords, a, n);
    b.put("stab", "hh_saw_off", a, n);
    if climax != Some(a) {
        b.hold("pad", "filter.cutoff", a, 3000.0);
    }
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == Part::Drop)
        .is_some_and(|x| x.at == a);
    let la = if last {
        a
    } else {
        climax.map_or(a + n / 2, |c| c.min(a + n / 2))
    };
    b.put("arp", p.kit.arp, la, e - la);
}

/// リードの候補: (プリセット, 重み, 音量)。明るい saw / 矩形 / フーバー
const LEADS: &[(Preset, f64, f32)] = &[
    (Preset::EuroLead, 0.4, 0.2),
    (Preset::SynthSquareLead, 0.3, 0.2),
    (Preset::HardHoover, 0.3, 0.15),
];
/// アルペジオの候補 (等確率): (プリセット, 音量)
const ARPS: &[(Preset, f32)] = &[
    (Preset::TrancePluck, 0.11),
    (Preset::Pluck, 0.13),
    (Preset::FmBell, 0.1),
];
/// ベースの候補 (等確率): (波形, 音量)。8 分裏の明るい矩形 / saw。矩形は基音が saw より 6 dB 大きく、同じ音量では
/// ベースが 4 dB 大きくなって曲全体の RMS が 0.85 dB 上がっていたので 0.3 → 0.2 (docs/genres/happy-hardcore.md 9 章)
const BASSES: &[(crate::synth::Wave, f32)] = &[
    (crate::synth::Wave::Square, 0.2),
    (crate::synth::Wave::Saw, 0.3),
];

/// ピアノのスタブの型 (ハードコア系の共通の部品。和音は 3 声。分散 (2 音ずつ) でトップノートが跳ばない): 8 分裏 / 16 分のロール / 3+3+2。
/// ジャンルの `rhythm.chords` に名前を書き、`tracks` で `b.notes` に登録する
pub(crate) const PIANO_STABS: &[(&str, &str)] = &[
    (
        "hh_pno_off",
        ".:8 [1 3 5]:8 .:8 [1 3 5]:8 .:8 [1 3 5]:8 .:8 [1 3 5]:8",
    ),
    // x.xx.xx.x.xx.xx. (16 分)
    (
        "hh_pno_roll",
        "[1 3 5]:16 . [1 3 5] [1 3 5] . [1 3 5] [1 3 5] . \
         [1 3 5] . [1 3 5] [1 3 5] . [1 3 5] [1 3 5] .",
    ),
    // x..x..x.x..x..x. (16 分)
    (
        "hh_pno_332",
        "[1 3 5]:16 . . [1 3 5] . . [1 3 5] . \
         [1 3 5] . . [1 3 5] . . [1 3 5] .",
    ),
];

/// ブレイクビーツの層の割合と型 (専用の系列 `hh-brk`)。曲の 7 割に、ヴァースとサビの 4 つ打ちの小節に重ねる
/// (docs/genres/happy-hardcore.md 11 章: 90 年代中ごろは「4 つ打ちのキックと並んでブレイクビーツが走る」のが gabber との違い。
/// 後半の年代ほどブレイクが減るので全曲にはしない)
const BRK_SONGS: f64 = 0.7;
const BRK_PATTERNS: &[&str] = &["hh_brk_amen", "hh_brk_two", "hh_brk_roll"];

/// ブレイクビーツの層 (`Hooks::rework`): ヴァース・サビでキックが 4 つ打ち (`four`) の小節に、ブレイクのスネア (`brk`) を
/// 重ねる。キックは替えない (jcore はキックをブレイクの型に替える。ここは 4 つ打ちのまま上に乗せる)。展開の直前の
/// リズム変化・フィルの小節 (`four` でない) には置かない
fn breakbeat(b: &mut Builder, p: &Plan) {
    let mut r = Rng::new(p.seed, "hh-brk");
    if !r.chance(BRK_SONGS) {
        return;
    }
    let pat = *r.pick(BRK_PATTERNS);
    let spans: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| matches!(s.part, Part::Verse | Part::Drop))
        .map(|s| (s.at, s.end()))
        .collect();
    let put: Vec<(u32, u32)> = b
        .tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .filter(|pl| {
            pl.param.is_none()
                && pl.clip == "four"
                && spans.iter().any(|&(a, e)| (a..e).contains(&pl.at.bar))
        })
        .map(|pl| (pl.at.bar, pl.loops))
        .collect();
    for (bar, n) in put {
        b.put("brk", pat, bar, n);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // ブレイクビーツの層 (16 分、1 小節。キックの音は持たない): アーメン風 (2・4 拍 + 2 拍目の 4 つ目・3 拍目の 2 つ目・
    // 4 拍目の 4 つ目のゴースト) / 2 ステップ (2・4 拍 + 3 拍目の裏のゴースト) / 16 分で走る (2・4 拍 + 裏の 16 分のゴースト)
    ("hh_brk_amen", ".:16 . . . x . . x@45 . x@40 . . x . . x@45"),
    ("hh_brk_two", ".:16 . . . x . . . . . x@40 . x . . ."),
    (
        "hh_brk_roll",
        ".:16 . x@35 . x . x@35 x@40 . x@35 . . x . x@35 x@40",
    ),
    // スーパーソーの 8 分裏のスタブ (サビ)
    (
        "hh_saw_off",
        ".:8 [1 3 5]:8 .:8 [1 3 5]:8 .:8 [1 3 5]:8 .:8 [1 3 5]:8",
    ),
];

/// 音程のあるパートのトラック (`Hooks::tracks`)。fm4 は使わない (jcore との違い)
fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let lo = p.lead_oct;
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.8,
            mix: mix,
            predelay: 15.0,
            lowcut: 300.0,
            highcut: 8000.0
        })
    };
    let width = |amount: f32| fx!(Width { amount: amount });

    // ベース: 8 分裏の明るい矩形 / saw (1 オクターブ下のサインで胴)。キックでポンプ
    let (wave, vol) = *Rng::new(p.seed, "hh-bass").pick(BASSES);
    b.track(
        "bass",
        synth(None, |s| {
            s.osc = wave;
            (s.sub, s.voices, s.glide) = (0.5, 1, 0.0);
            adsr(s, 0.002, 0.15, 0.6, 0.05);
            (s.filter.cutoff, s.filter.reso, s.filter.env, s.filter.decay) =
                (900.0, 0.15, 1.5, 0.1);
        }),
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 35.0,
                mid: -2.0,
                mid_freq: 300.0,
                lp: 5000.0
            }),
            sidechain(6.0, 8.0, 1.0, 60.0),
        ],
        (Follow::Root, -2),
    );

    b.track(
        "pad",
        synth(Some(Preset::WarmPad), |_| {}),
        0.08,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0
            }),
            hall(0.3),
            duck("kick", 0.6, 0.6),
            width(1.6),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド: エア / グラス (jcore の候補と同じ音量の倍率。専用の系列)
    let (pad2, pad2_gain) =
        *Rng::new(p.seed, "hh-pad2").pick(&[(Preset::AirPad, 1.0f32), (Preset::GlassPad, 0.75)]);
    b.track(
        "pad2",
        synth(Some(pad2), |s| {
            s.voices = 6;
            // フィルタの無いパッド (グラス) にもゆっくり揺れるローパスを掛ける (エアと同じ 8 拍周期。filter_moves_in_songs)
            if s.filter.mode == crate::synth::FilterMode::Off {
                (s.filter.mode, s.filter.cutoff) = (crate::synth::FilterMode::Lp, 6000.0);
            }
            if s.filter.lfo_depth == 0.0 {
                (s.filter.lfo_depth, s.filter.lfo_period) = (0.3, 8.0);
            }
        }),
        0.06 * pad2_gain,
        0.1,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            duck("kick", 0.4, 0.6),
            width(1.6),
        ],
        (Follow::ChordNear, 1),
    );

    // ピアノのスタブ (伴奏の主役。主旋律より 4 dB 以上小さく: lead_stands_out): M1 風のハウスピアノを短く明るく。
    // コーラスで左右に広げ、キックで軽くポンプ
    b.track(
        "chords",
        synth(Some(Preset::HousePiano), |s| {
            adsr(s, 0.001, 0.5, 0.05, 0.15);
            s.voices = 12;
        }),
        0.085,
        -0.1,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: 1.5,
                mid2_freq: 2500.0
            }),
            fx!(Chorus {
                mix: 0.4,
                phase: 0.5
            }),
            width(1.8),
            sidechain(5.0, 6.0, 1.0, 120.0),
        ],
        (Follow::ChordNear, 0),
    );

    // スーパーソーのスタブ (サビの 8 分裏)
    b.track(
        "stab",
        synth(Some(Preset::HardSawStab), |_| {}),
        0.09,
        0.1,
        vec![
            fx!(Eq {
                hp: 300.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            fx!(Chorus {
                mix: 0.5,
                phase: 0.5
            }),
            width(2.0),
            sidechain(7.0, 6.0, 1.0, 150.0),
        ],
        (Follow::ChordNear, 0),
    );

    let (pre, vol) = *Rng::new(p.seed, "hh-arp").pick(ARPS);
    b.track(
        "arp",
        synth(Some(pre), |s| s.voices = 6),
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.4
            }),
            width(1.6),
            sidechain(5.0, 4.0, 2.0, 120.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.2,
                lowcut: 400.0
            }),
        ],
        (Follow::Chord, 0),
    );

    // リード: saw / 矩形 / フーバー (専用の系列)
    let mut r = Rng::new(p.seed, "hh-lead");
    let ws: Vec<(usize, f64)> = LEADS.iter().enumerate().map(|(i, c)| (i, c.1)).collect();
    let (pre, _, vol) = LEADS[*r.weighted(&ws)];
    let hoover = pre == Preset::HardHoover;
    let mut chain = vec![fx!(Eq {
        hp: 250.0,
        mid2: 2.0,
        mid2_freq: 3000.0
    })];
    if hoover {
        // フーバーは歪みとコーラスで厚く (preset_plan.md 4.3)
        chain.push(fx!(Drive {
            amount: 2.0,
            mix: 0.3
        }));
        chain.push(fx!(Chorus {
            mix: 0.5,
            phase: 0.5
        }));
    }
    chain.extend([
        sidechain(4.0, 4.0, 2.0, 120.0),
        fx!(Delay {
            time: 0.75,
            feedback: 0.3,
            mix: 0.15,
            lowcut: 400.0
        }),
        hall(0.15),
    ]);
    b.track(
        "lead",
        synth(Some(pre), |_| {}),
        vol,
        0.0,
        chain,
        (Follow::None, lo),
    );

    // オクターブ上の重ね: 矩形を混ぜた明るいプラック / トランスのプラック (専用の系列)
    let (inst, vol) = if Rng::new(p.seed, "hh-lead2").chance(0.5) {
        let i = synth(Some(Preset::Pluck), |s| {
            adsr(s, 0.001, 0.3, 0.0, 0.15);
            (s.osc2, s.osc2_level) = (crate::synth::Wave::Square, 0.3);
            s.voices = 4;
            s.filter.cutoff = 2500.0;
        });
        (i, 0.2)
    } else {
        let i = synth(Some(Preset::TrancePluck), |s| {
            adsr(s, 0.001, 0.3, 0.0, 0.2);
            s.voices = 4;
            s.filter.cutoff = 2500.0;
        });
        (i, 0.18)
    };
    b.track(
        "lead2",
        inst,
        vol,
        0.2,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -3.0,
                high_freq: 8000.0
            }),
            width(1.6),
            sidechain(4.0, 4.0, 2.0, 120.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの主題): グランドピアノ / ハウスピアノ
    let pno = *Rng::new(p.seed, "hh-keys").pick(&[Preset::GrandPiano, Preset::HousePiano]);
    b.track(
        "keys",
        synth(Some(pno), |_| {}),
        0.3,
        -0.1,
        vec![
            fx!(Eq {
                hp: 120.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            width(1.4),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.15,
                lowcut: 400.0
            }),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ロングトーン (ビルド): ストリングス / クワイア (jcore の候補と同じ音量の倍率。専用の系列)
    let (vox, vox_gain) =
        *Rng::new(p.seed, "hh-vox").pick(&[(Preset::StringPad, 1.0f32), (Preset::ChoirPad, 1.4)]);
    b.track(
        "vox",
        synth(Some(vox), |s| adsr(s, 0.12, 0.6, 0.85, 0.5)),
        0.16 * vox_gain,
        0.0,
        vec![fx!(Eq { hp: 300.0 }), hall(0.3)],
        (Follow::None, lo),
    );

    // ブレイクビーツの層 (`breakbeat` が置く): キット break の明るく短いスネアとゴーストノート。4 つ打ちのキックの上に重ねる
    // ので、キックの音は持たない (低域はキットの 4 つ打ちとベースに任せる)。部品の変種は専用の系列
    let var = Rng::new(p.seed, "hh-brk-var").below(crate::synth::DRUM_VARS as usize) as u8;
    b.track(
        "brk",
        drum(DrumKind::Snare, |d| {
            (d.kit, d.tone, d.var) = (DrumKit::Break, 0.7, var)
        }),
        0.16,
        -0.05,
        vec![fx!(Eq {
            hp: 200.0,
            mid2: -3.0,
            mid2_freq: 5000.0
        })],
        (Follow::None, 0),
    );

    for &(name, text) in PIANO_STABS.iter().chain(PATTERNS) {
        b.notes(name, text);
    }
}
