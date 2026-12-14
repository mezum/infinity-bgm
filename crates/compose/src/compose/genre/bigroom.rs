//! ジャンル bigroom (big room) の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arc, Arp, ArrangeDef, Backbeat, Bass, Builder, CLAP, ChainDef, Chords, ClassicSound, DanceForm,
    DrumMix, Echo, Family, FormDef, GapFill, Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef,
    Hooks, IntroKind, Inversion, KickTune, Lead, Lift, Mo, Motion, OFF2, OutroKind, Part, Perc,
    Plan, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex, TransitionDef, Valley, VaryDef, Voice,
    lead_layers,
};
use crate::compose::Rng;
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::sound::{BELL_LP, adsr, rave_orch, synth, vibrato};
use crate::compose::sound::{amp, copy_notes, sidechain, swap_inst};
use crate::score::Follow;
use crate::score::Instrument;
use crate::score::Scale::{self, *};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::Preset;
use crate::synth::{FilterMode, Wave};

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("bigroom"),
    label: "Big Room",
    aliases: &["big-room"],
    genre: Some(Genre::Bigroom),
    group: super::Group::Bass,
    seed_salt: 3,
    bpm: (126.0, 132.0),
    family: Family::Dance,
    scales: &[(Scale::Minor, 0.45), (Scale::Major, 0.55)],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.15,
    // 祝祭・電気
    themes: &[
        ("festival", 3.0),
        ("cyber", 1.5),
        ("action", 1.5),
        ("space", 1.0),
    ],
    feel_energy: 0.5,
    theme: crate::compose::melody::ThemeDef {
        style: &EDM,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
    },
    form: FormDef {
        intro: (0.3, 0.5, 0.2),
        gap: 0.45,
        gap_fills: &[
            (GapFill::Snare, 0.4),
            (GapFill::Kick, 0.35),
            (GapFill::Swell, 0.25),
        ],
        long_swell: false,
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.2),
                (Arc::Early, 0.25),
                (Arc::Rising, 0.2),
                (Arc::Epic, 0.05),
            ],
            verse16: 0.4,
            build16: 0.15,
            fake: 0.2,
            double: 0.3,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            break32: false,
            epic_bridge: true,
            quiet: 0.2,
            valleys: &[
                (Valley::Br8, 0.35),
                (Valley::Br16, 0.15),
                (Valley::Groove8, 0.2),
                (Valley::Bridge8, 0.15),
                (Valley::FakeBuild, 0.1),
            ],
        }),
        intros: &[
            (IntroKind::Standard, 0.3),
            (IntroKind::DrumsFirst, 0.25),
            (IntroKind::FilterOpen, 0.25),
            (IntroKind::Teaser, 0.2),
        ],
        outros: &[
            (OutroKind::Strip, 0.15),
            (OutroKind::FilterClose, 0.2),
            (OutroKind::BeatOnly, 0.1),
            (OutroKind::Motif, 0.2),
            (OutroKind::Ambient, 0.15),
            (OutroKind::Cadence, 0.1),
            (OutroKind::HalfTime, 0.1),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        bass: &[
            "bass_off",
            "bass_electro",
            "bass_sus",
            "bass_dot8",
            "bass_dot4",
            "bass_gallop16",
        ],
        sparse: &["bass_off", "bass_dot8", "bass_dot4", "bass_gallop16"],
        dense: ("bass_electro", "bass_dot8"),
        fill: 0.35,
        accent_scale: 1.15,
        accents: &[("332", 0.3), ("dot8", 0.2), ("stop", 0.3), ("8th", 0.2)],
        drums: Some([HAT16, HAT8, CLAP, OFF2, &["perc_tribal", "perc_tribal2"]]),
        setup_bass: "bass_sus",
        chords: &["pluck"],
        arp: &["arp_up"],
        perc: &["perc_tribal"],
        // 裏の 16 分 2 つ (4 分間隔にならない)
        intro_bass: &[("bass_off", 0.5), ("bass_gallop16", 0.5)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.55), ("slow", 0.25), ("push", 0.2)],
        colors: &[
            ("borrowed iv", 0.3),
            ("borrowed bVI-bVII", 0.3),
            ("secondary dominant", 0.4),
        ],
        dim: 0.1,
        sus: 0.45,
        // big room: ドロップの頭まで和音を動かさない (ペダル・1 和音) か、ドロップのループをそのまま・短くして使う
        builds: &[
            ("rising", 0.15),
            ("tonic pedal", 0.12),
            ("hold", 0.12),
            ("dominant pedal", 0.08),
            ("drop loop", 0.15),
            ("short loop", 0.15),
            ("accel", 0.08),
            ("subdominant hold", 0.05),
            ("descending", 0.05),
            ("contrast", 0.05),
        ],
        // ドロップはルートのベースで押す
        inversion: Some(Inversion {
            p: 0.25,
            cap: 2,
            only: &[Part::Build, Part::Break, Part::Verse],
            skip: &[],
        }),
        hook_colors: 0.4,
        lift: Lift::Chance(0.25),
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.2,
        diatonic: false,
        iv_over_v: false,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        minor: &[
            ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
            ("1 | 4 | 6 | 5(maj)", "1 | 4 | 6 5(maj) | 1"),
            ("4 | 1 | 6 | 7", "4 | 1 | 7 | 1"),
            ("1 | 3 | 4 | 6", "1 | 3 | 4 7 | 1"),
            ("1 | 7 | 4 | 6", "1 | 7 | 4 5(maj) | 1"),
        ],
        major: &[
            ("6 | 4 | 1 | 5", "6 | 4 | 5 | 1"),
            ("4 | 1 | 5 | 6", "4 | 1 | 5 | 1"),
            ("1 | 3 | 6 | 4", "1 | 3 | 4 5 | 1"),
            ("2 | 4 | 1 | 5", "2 | 4 | 5 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Bigroom,
        // キットのキックの終点 50 Hz (≒ MIDI 31.35) から、主音の音名へ最短で (±6 半音)
        kick_tune: KickTune::Root(31.35),
        chimes: (12, 26.0, -2.0, 0.9, 0.35),
        // トライバルの低いタム / リム
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-3.0),
                decay: Some(0.5),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-3.0),
                decay: Some(0.5),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-2.0),
                tone: Some(0.4),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser), Mo::Off],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser)],
            chord_motions: &[
                Mo::M(Motion::Chorus),
                Mo::M(Motion::Phaser),
                Mo::M(Motion::Flanger),
                Mo::M(Motion::Tremolo),
                Mo::Off,
            ],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Clean, Tex::Warm],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm],
        },
        lead_layers: Some(&lead_layers::EDM),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.7,
            hat_vol: 0.16,
            hat_lp: 0.0,
            ohat_vol: 0.17,
            notch: false,
        },
        swing: None,
        ghost: true,
        drum_clash: &[((0, 2), (2, 2))],
        lead_alt: &[],
        classic: Some(&CLASSIC),
        // ビッグルームはオクターブと 5 度 (パワーコード風)
        lead_harm: Some(&[-7, -4, -5, -2, -3]),
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: true,
        fall: true,
        bridge_arp: true,
        break_hat: false,
        build_lead: true,
        verse_tease: Tease::HalfTime,
        climax_shaker: false,
        intro_backbeat: true,
        lead_loops: false,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.5,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.6,
        rev_kick: 0.55,
        uplift: true,
        impact: (0.85, 0.8),
        downlift: false,
        chimes: (0.2, 0.3),
    },
    hooks: Hooks {
        tracks: None,
        rework: None,
        arranged: None,
        mixed: None,
        finish: None,
        verse: None,
        drop: Some(drop),
        build: None,
        instruments: Some(instruments),
        orch: Some(rave_orch),
    },
};

/// ドロップの上物 (`Hooks::drop`)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, cb: Option<u32>) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    let half = n / 2;
    // 後半から入れる (最高音が前半にあればそのブロックから)。最後のドロップは頭から (最も厚い山にする)
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == super::Part::Drop)
        .is_some_and(|x| x.at == a);
    let ca = if last {
        a
    } else {
        cb.map_or(a + half, |c| c.min(a + half))
    };
    b.put("chords", k.chords, ca, e - ca);
    b.put("arp", k.arp, ca, e - ca);
    b.hold("arp", "filter.cutoff", a, 4000.0);
}

/// 音色の型 (`SoundDef::classic`)
const CLASSIC: ClassicSound = ClassicSound {
    // ドロップは big room のリードが主 (FM ブラスは時々)
    lead: &[Lead::Bigroom, Lead::Bigroom, Lead::Bigroom, Lead::FmBrass],
    bass: &[Bass::Growl, Bass::Reese, Bass::SawDrive],
    acid_alt: Bass::SawPluck,
    chords: &[Chords::Pluck, Chords::BigroomPluck, Chords::BigroomPluck],
    chords_by_lead: &[],
    arp: &[Arp::EdmPluck, Arp::EdmPluck],
    motion: &[Motion::Chorus, Motion::Flanger, Motion::Phaser],
    hall: &[0.78, 0.85, 0.92],
    pad: &[Preset::DarkPad, Preset::GlassPad],
    pad2: 0.75,
    sub: true,
    bright_bass: false,
    pump: 0.7,
    open_lead: false,
    lead2: (Voice::Fn(lead2), 0.07),
    keys: (Voice::Fn(keys), 0.3),
    vox: (Voice::Fn(vox), 0.14),
};

/// オクターブ上のレイヤー: 細いパルス
fn lead2() -> Instrument {
    synth(None, |s| {
        (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.3, 4);
        adsr(s, 0.005, 0.2, 0.5, 0.2);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 5000.0);
        vibrato(s, 5.5, 0.25, 0.1);
    })
}

/// 鍵盤: ベル
fn keys() -> Instrument {
    synth(Some(Preset::FmBell), |s| {
        s.filter.cutoff = BELL_LP;
        adsr(s, 0.001, 1.0, 0.1, 0.6);
        (s.voices, s.fm_index) = (6, 1.0);
    })
}

/// ロングトーン: FM のガラス
fn vox() -> Instrument {
    synth(Some(Preset::GlassPad), |s| {
        adsr(s, 0.04, 0.8, 0.7, 0.4);
        s.voices = 4;
    })
}

/// 楽器系の音源 (`Hooks::instruments`)
fn instruments(b: &mut Builder, p: &Plan, rng: &mut Rng) {
    use crate::compose::Part::*;
    let mut roll = |x: f64| rng.chance(x);
    // ブレイクの主題をピアノで (明るめ、減衰は短め。big room のブレイクの定番なので 7 割)
    if roll(0.7) {
        let inst = synth(Some(Preset::GrandPiano), |s| {
            adsr(s, 0.001, 3.0, 0.0, 0.45);
            s.voices = 8;
        });
        // ベルより K 特性で小さいので +1.6 dB (ヴァース・ブレイクで主役とパッドの差を保つ。balance_report)
        swap_inst(b, "keys", inst, 0.36);
    }
    // ドロップのコードに歪んだパワーコード (ルート + 5 度 + オクターブ) のスタブを重ねる
    if roll(0.3) && b.clips.contains_key("pluck") {
        b.notes(
            "power_pluck",
            "[1 5 8]:8 .:16 [1 5 8]:8 .:16 [1 5 8]:8 .:8 [1 5 8]:8 .:16 [1 5 8]:8 .:16",
        );
        let mut fx = amp(6.0, 5000.0);
        fx.push(sidechain(8.0, 6.0, 1.0, 180.0));
        b.track(
            "gtr",
            synth(Some(Preset::GtrPower), |s| adsr(s, 0.001, 1.0, 1.0, 0.06)),
            0.05,
            0.0,
            fx,
            (Follow::Chord, -1),
        );
        copy_notes(b, p, "chords", "gtr", &[Drop], Some("power_pluck"), false);
    }
}

pub(crate) static EDM: Style = Style {
    cells: &[
        "x--x-x-x--x-x---",
        "x-xx-x--x-x-x---",
        "xx-x--x-x---x---",
        "xx-x-x-xx--x----",
        "x--x-x-x-x--x---",
        "x-xx-x--x---x-x-",
    ],
    tails: &["x--x--x-x-------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 7,
    lo: -3,
    hi: 6,
    p_app: 0.1,
    p_skip: 0.25,
    p_repeat: 0.12,
    max_run: 3,
    mutate: 0.4,
    bars: 1,
    pickup: 0.45,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.4), (3, 0.15), (4, 0.3), (6, 0.15)],
    pickup_mid: 0.4,
    contours: &[Contour::Wave, Contour::Arch, Contour::Descend],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Fake, Hook, Same, Hook, Fake, Tail],
        &[Same, Hook, Hook, Contrast, Same, Hook, Hook, Tail],
        &[Same, Hook, Same, Hook, Fake, Hook, Hook, Tail],
    ],
    figures: &[
        (Figure::Repeat, 0.3),
        (Figure::Line, 0.5),
        (Figure::Arp, 0.2),
    ],
    p_oct: 0.15,
    leap_long: 0.0,
    motions: &[
        (melody::Motion::Chord, 0.3),
        (melody::Motion::Penta, 0.35),
        (melody::Motion::Common, 0.2),
        (melody::Motion::Tension, 0.15),
    ],
    motion: melody::Motion::Chord,
};
