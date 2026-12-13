//! ジャンル eurobeat の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arp, ArrangeDef, Backbeat, Bass, CLAP, ChainDef, Chords, ClassicSound, DrumMix, Echo, Family,
    FormDef, GapFill, Genre, GenreDef, GenreId, HarmonyDef, Hooks, IntroKind, Inversion, KickTune,
    Lead, Lift, Mo, Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex,
    TransitionDef, lead_layers,
};
use crate::compose::sound::{adsr, synth, vibrato};
use crate::score::Instrument;
use crate::score::Scale::{self, *};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::Preset;
use crate::synth::{FilterMode, Wave};

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("eurobeat"),
    label: "Euro Beat",
    aliases: &["euro-beat"],
    genre: Genre::Eurobeat,
    seed_salt: 4,
    bpm: (150.0, 160.0),
    family: Family::Euro,
    scales: &[(Scale::Minor, 0.7), (Scale::Major, 0.3)],
    mood_scales: &[Major, Mixolydian, Dorian, Minor],
    master_volume: 1.09,
    // 速さ・夜の街・熱さ
    themes: &[
        ("race", 2.2),
        ("city", 2.0),
        ("action", 1.5),
        ("cyber", 1.0),
        ("sports", 1.0),
    ],
    feel_energy: 0.5,
    hook_style: &crate::compose::melody::EURO_SABI,
    form: FormDef {
        intro: (0.15, 0.6, 0.25),
        gap: 0.25,
        gap_fills: &[(GapFill::Snare, 0.7), (GapFill::Swell, 0.3)],
        long_swell: false,
        dance: None,
        intros: &[
            (IntroKind::Standard, 0.5),
            (IntroKind::DrumsFirst, 0.25),
            (IntroKind::FilterOpen, 0.25),
        ],
        // ユーロビートはリフで終わる (Motif 相当は常に入る) ので、キメと抜きを多めに
        outros: &[
            (OutroKind::Strip, 0.25),
            (OutroKind::Cadence, 0.35),
            (OutroKind::FilterClose, 0.2),
            (OutroKind::HalfTime, 0.2),
        ],
    },
    rhythm: RhythmDef {
        // 裏打ち (オフビート) が基本。オクターブ系は時々
        bass: &[
            "bass_off",
            "bass_off",
            "bass_off",
            "bass_off",
            "bass_off",
            "bass_off",
            "bass_oct",
            "bass_gallop",
            "bass_oct16",
        ],
        sparse: &["bass_off", "bass_off", "bass_pump"],
        dense: ("bass_oct16", "bass_gallop"),
        fill: 0.7,
        accent_scale: 1.0,
        accents: &[("8th", 0.35), ("332", 0.35), ("half332", 0.3)],
        drums: Some([
            &["euro_hat"],
            &["four"],
            CLAP,
            OFF,
            &["backbeat", "perc_euro2"],
        ]),
        setup_bass: "bass_off",
        chords: &["brass"],
        arp: &["harp"],
        perc: &["backbeat"],
        intro_bass: &[("bass_off", 1.0)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("push", 0.4)],
        colors: &[("secondary dominant", 0.7), ("V+", 0.3)],
        dim: 0.08,
        sus: 0.3,
        // ユーロビート・チップチューン: B メロらしい進行 (サブドミナント / vi 始まり、下降、ii–V、V で終わる)
        builds: &[
            ("rising", 0.25),
            ("descending", 0.25),
            ("contrast", 0.2),
            ("subdominant hold", 0.1),
            ("fifths", 0.1),
            ("cliche", 0.1),
        ],
        // ベースラインの動き (B メロの下降・カノン型) が定番
        inversion: Some(Inversion {
            p: 0.6,
            cap: 6,
            only: &[],
            skip: &[],
        }),
        hook_colors: 0.6,
        // 最後のサビで必ず上げる
        lift: Lift::Last,
        lift_semis: &[1, 2],
        lift_m3: true,
        away: 0.3,
        diatonic: false,
    },
    progs: ProgDef {
        // ユーロビート: 短調は VI–VII–v–i (平行長調の王道進行)・i–VI–VII–III (平行長調の小室進行)、長調は王道進行・小室進行・カノン進行
        minor: &[
            ("6 | 7 | 5 | 1", "6 | 7 | 5(maj) | 1"),
            ("1 | 6 | 7 | 1", "1 | 6 | 7 | 1"),
            ("1 | 6 | 7 | 3", "1 | 6 | 7 | 1"),
            ("4 | 5(maj) | 1 | 1", "4 | 5(maj) | 6 7 | 1"),
            ("6 | 7 | 3 | 6", "4 | 7 | 5(maj) | 1"),
        ],
        major: &[
            ("4 | 5 | 3 | 6", "4 | 5 | 1 | 1"),
            ("4 | 5 | 3 | 6", "2 | 5 | 1 | 1"),
            ("6 | 4 | 5 | 1", "6 | 4 | 5 | 1"),
            ("1 | 5 | 6 | 3", "4 | 1 | 2 5 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (
            &[
                ("1 | 1 | 6 | 7", "1 | 1 | 6 | 7"),
                ("1 | 5 | 6 | 7", "1 | 5 | 6 | 7"),
            ],
            &[
                ("4 | 5 | 6 | 7", "4 | 5 | 6 | 5(maj)"),
                ("6 | 7 | 1 | 1", "4 | 5 | 6 | 5(maj)"),
            ],
        ),
        sub_major: (
            &[
                ("1 | 1 | 4 | 5", "1 | 1 | 4 | 5"),
                ("1 | 3 | 4 | 5", "1 | 3 | 4 | 5"),
            ],
            &[
                ("2 | 3 | 4 | 5", "2 | 3 | 4 | 5"),
                ("4 | 5 | 6 | 5", "4 | 5 | 4 | 5"),
            ],
        ),
    },
    sound: SoundDef {
        kit: DrumKit::Euro,
        kick_tune: KickTune::Pick(&[0.0, 1.0, 2.0]),
        chimes: (16, 22.0, -1.0, 0.9, 0.2),
        // タンバリン風の金属的なハット / カウベル
        percs: [
            Perc {
                kind: DrumKind::Cowbell,
                tune: Some(2.0),
                decay: Some(0.6),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(0.7),
                tone: Some(0.95),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(0.7),
                tone: Some(0.95),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            // 主旋律はジャンルで組んだまま (揺れ物を足すと伴奏との差が減った: techno seed 2 のドロップで 2 dB を割った。
            // ユーロビートはフェイザーをコーラスに替えるとサビの頭 − 胴が 3.5 dB を割った: seed 2)
            lead_motions: &[Mo::Keep],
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
        lead_layers: Some(&lead_layers::EURO),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.7,
            hat_vol: 0.16,
            hat_lp: 0.0,
            ohat_vol: 0.2,
            notch: false,
        },
        swing: None,
        ghost: false,
        lead_alt: &[],
        classic: Some(&CLASSIC),
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: false,
        fall: false,
        bridge_arp: false,
        break_hat: false,
        build_lead: true,
        verse_tease: Tease::None,
        climax_shaker: false,
    },
    transition: TransitionDef {
        orch_fill: 0.85,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.85,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.4, 0.0),
        downlift: true,
        chimes: (0.3, 0.5),
    },
    hooks: Hooks {
        tracks: None,
        rework: None,
        arranged: None,
        mixed: None,
        finish: None,
        verse: None,
        drop: None,
        build: None,
    },
};

/// 音色の型 (`SoundDef::classic`)
const CLASSIC: ClassicSound = ClassicSound {
    // 既定は厚いリード (6/10)。従来のシンセリフ用の歪んだ supersaw・明るい saw リード・矩形波重ねは時々
    lead: &[
        Lead::Thick,
        Lead::Thick,
        Lead::Thick,
        Lead::Thick,
        Lead::Thick,
        Lead::Thick,
        Lead::Hyper,
        Lead::Hyper,
        Lead::Euro,
        Lead::SawSquare,
    ],
    // ベースは硬い FM が定番 (オクターブベースの saw と半々より FM 寄りに)
    bass: &[Bass::Octave, Bass::Fm, Bass::Fm],
    acid_alt: Bass::SawPluck,
    chords: &[Chords::Brass],
    chords_by_lead: &[],
    arp: &[Arp::Ks, Arp::Tri],
    motion: &[Motion::Chorus, Motion::Chorus, Motion::Phaser],
    hall: &[0.78, 0.85, 0.92],
    pad: &[Preset::StringPad, Preset::StringPad, Preset::ChoirPad],
    pad2: 0.75,
    sub: false,
    bright_bass: false,
    pump: 0.3,
    open_lead: true,
    lead2: (lead2, 0.09),
    keys: (keys, 0.28),
    vox: (vox, 0.17),
};

/// オクターブ上のレイヤー: 明るい saw リード
fn lead2() -> Instrument {
    synth(Some(Preset::EuroLead), |s| {
        adsr(s, 0.004, 0.25, 0.7, 0.15);
        s.voices = 3;
    })
}

/// 鍵盤: 明るい FM ピアノ
fn keys() -> Instrument {
    synth(Some(Preset::EuroPiano), |s| {
        adsr(s, 0.001, 1.2, 0.2, 0.4);
        s.voices = 6;
    })
}

/// 歌メロ代わり: 矩形波 + ディレイビブラート 5.5 Hz ±20 セント (docs 4.7)。16 分の連打と下支えの和音を弾くので、
/// リリースを詰めて声を足す (docs/melody.md 6.15)
fn vox() -> Instrument {
    synth(None, |s| {
        (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.4, 2);
        adsr(s, 0.01, 0.2, 0.8, 0.15);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 3500.0);
        vibrato(s, 5.5, 0.2, 0.2);
        (s.release, s.voices) = (0.05, 4);
    })
}
