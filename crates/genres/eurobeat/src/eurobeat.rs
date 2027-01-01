//! ジャンル eurobeat の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arp, ArrangeDef, Backbeat, Bass, CLAP, ChainDef, Chords, ClassicSound, DrumMix, Echo, Family,
    FormDef, GapFill, Genre, GenreDef, GenreId, HarmonyDef, Hooks, IntroKind, Inversion, KickTune,
    Lead, Lift, Mo, Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex,
    TransitionDef, VaryDef, Voice, lead_layers,
};
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::sound::{adsr, synth, tail, vibrato};
use crate::compose::sound::{amp, copy_notes, echo, fx, hp, move_secs, sidechain, swap_inst};
use crate::compose::{Builder, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Instrument;
use crate::score::Scale::{self, *};
use crate::score::{Draft, Follow};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::Preset;
use crate::synth::{EnvParams, FilterMode, ModDst, ModRoute, ModSrc, SynthParams, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("eurobeat"),
    label: "Euro Beat",
    blurb: "速くて派手なユーロビート (150〜160 BPM)\n・シンセのリフが主役\n・8 分や 16 分のオクターブ (時々裏打ち) で刻むベース\n・歌もの風の構成で、最後のサビで転調して盛り上がる曲もある",
    aliases: &["euro-beat"],
    genre: Some(Genre::Eurobeat),
    group: super::Group::Retro,
    seed_salt: 4,
    bpm: (150.0, 160.0),
    family: Family::Euro,
    scales: &[(Scale::Minor, 0.7), (Scale::Major, 0.3)],
    mood_scales: &[Major, Mixolydian, Dorian, Minor],
    master_volume: 1.06,
    // 速さ・夜の街・熱さ
    themes: &[
        ("race", 2.2),
        ("city", 2.0),
        ("action", 1.5),
        ("cyber", 1.0),
        ("sports", 1.0),
    ],
    feel_energy: 0.5,
    theme: crate::compose::melody::ThemeDef {
        // 頭がいつもキーの主音にならないよう散らす (docs/melody.md 6.23)
        off_root: 0.9,
        off_tonic: true,
        style: &EURO_SABI,
        mid: crate::compose::melody::CAD_TONIC,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.6,
        // サビの輪郭はジャンルの型 (下行 1 つ) で、16 分の連打に刻むので、線の規則は掛けない
        line: crate::compose::melody::Line::NONE,
        // 息継ぎ (docs/melody.md 6.29): 4 小節の区切りで揃って止まるので、そこから変える
        breath: crate::compose::melody::Breath::MIX,
        dense: true,
        // サビの小節の動きの型: 低い音と高い音の行き来で疾走感を出す (docs/melody.md の E1) ので、跳んで戻る形と動かない音との
        // 往復を多めに (重みは類推。docs/melody.md 6.28)
        moves: &[
            (crate::compose::melody::Move::Up, 0.8),
            (crate::compose::melody::Move::Down, 0.8),
            (crate::compose::melody::Move::Hill, 0.8),
            (crate::compose::melody::Move::Dip, 0.8),
            (crate::compose::melody::Move::Leap, 1.5),
            (crate::compose::melody::Move::Dive, 1.2),
            (crate::compose::melody::Move::PedalDown, 1.5),
            (crate::compose::melody::Move::PedalUp, 1.3),
            (crate::compose::melody::Move::ArpUp, 1.0),
            (crate::compose::melody::Move::ArpDown, 1.0),
            (crate::compose::melody::Move::FallThirds, 1.0),
            (crate::compose::melody::Move::ClimbThirds, 0.8),
        ],
        // 16 小節の大きな流れ: だんだん上がる・下がる・後半だけ高い・山・低い所から最後に高く
        arcs: &[
            ([-1, 0, 1, 2], 1.0),
            ([2, 1, 0, -1], 0.8),
            ([-1, -1, 2, 1], 1.0),
            ([-1, 1, 2, 0], 1.0),
            ([1, -1, -1, 2], 0.8),
        ],
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Song,
        intro: (0.15, 0.6, 0.25),
        gap: 0.25,
        gap_fills: &[(GapFill::Snare, 0.7), (GapFill::Swell, 0.3)],
        // キメの全休止 (1 拍) のフィルが 16 分のリバースシンバルにならないよう半拍以上 (docs/genres/eurobeat.md 4 章)
        long_swell: true,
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
        valleys: &[],
    },
    rhythm: RhythmDef {
        // サビ・リフは 8 分のオクターブ 5 割・16 分のオクターブ / ギャロップ 3.5 割・裏打ち 1.5 割 (ユーザーの仕様 2026-12-16 回答 6、
        // docs/genres/eurobeat.md 3 章)。曲の型の重みは 8 分のオクターブ 13・ギャロップ 4・裏打ち 3 で、2 回目以降のサビ・リフの
        // 35 % が 16 分のオクターブ (`dense`) になる分を足して仕様の割合になる。A メロは `sparse` の裏打ちが主
        bass: &[
            "bass_oct",
            "bass_oct",
            "bass_oct",
            "bass_oct",
            "bass_oct",
            "bass_oct",
            "bass_oct",
            "bass_oct",
            "bass_oct",
            "bass_oct",
            "bass_oct",
            "bass_oct",
            "bass_gallop",
            "bass_gallop",
            "bass_gallop",
            "bass_gallop",
            "bass_oct",
            "bass_off",
            "bass_off",
            "bass_off",
        ],
        sparse: &["bass_off", "bass_off", "bass_pump"],
        dense: ("bass_oct16", "bass_gallop"),
        fill: 0.7,
        accent_scale: 1.0,
        // 区切りのフィル: キメのタム回し (docs/genres/eurobeat.md 4 章) と同じ音色で。軽い型は推測
        fills: &[
            ("fill", 0.3),
            ("fill_cut", 0.1),
            ("fill_snt", 0.35),
            ("fill_tom", 0.25),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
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
        // 最後のサビで上げるのは 3〜4 割の曲だけ、幅は +1 か +2 半音 (ユーザーの仕様 2026-12-16。短 3 度は使わない)
        lift: Lift::Chance(0.35),
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.3,
        diatonic: false,
        iv_over_v: true,
        build_no_dim: false,
        sus_seven: false,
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
        // 定番のほかは、707 と 909 のスネア・ハット (docs/genres/eurobeat.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    None,
                    Some((DrumKit::Tr707, 0.89)),
                    Some((DrumKit::Tr707, 0.65)),
                    Some((DrumKit::Tr707, 0.64)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    Some((DrumKit::House, 0.95)),
                    Some((DrumKit::House, 0.55)),
                    Some((DrumKit::House, 0.55)),
                ],
            ),
        ],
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
        drum_clash: &[],
        lead_alt: &[],
        classic: Some(&CLASSIC),
        lead_harm: None,
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)
        share: Some(&crate::compose::sound::space::ShareDef::STD),
        ..SoundDef::DEFAULT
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
        intro_backbeat: true,
        lead_loops: false,
        climax_grid: crate::compose::grid::Grid::Straight,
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
        arranged: Some(b_arp),
        mixed: Some(mixed),
        finish: Some(finish),
        verse: None,
        drop: None,
        build: None,
        instruments: Some(instruments),
        orch: Some(orch),
    },
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.6),
            (("eighth", super::Block), 0.4),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.7),
            (("dot8", super::Block), 0.3),
        ],
        kime: 0.3,
        arp: &[(("harp", 16), 0.6), (("wide", 16), 0.4)],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 0.5,
    // 構成の雛形 (docs/genres/eurobeat.md 5 章)
    form_templates: FORMS,
    // セットアップの後半に薄いパッド (ユーザーの決定 1。表の注では、曲の頭の 8 小節をドラムだけにするのはかなり不自然とある)
    setup: crate::compose::ending::SetupDef {
        pad: true,
        bass: false,
    },
    ..GenreDef::DEFAULT
};

use super::{Arc, Part};
use crate::compose::form::{FormSec, FormTemplate, Trick};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 4 回目「5. Eurobeat」の表のとおり。型 1 約 95 % だけなので 100 % に)。16 小節のリフ・A メロ・
/// B メロは 8 + 8 (旋律の素材が 8 小節。以前の文法もリフ・A メロを 8 小節ずつ続けた)、32 小節のサビは 16 + 16。
/// 中身は以前の実装のまま (リフ = シンセリフのトラック、サビの厚いリード、キメ、ベースの型)。B メロ → サビの無音は以前の
/// `FormDef::gap` (0.25。最後のサビの前はキメ)。最後のサビの後のリフは引き算 (`Trick::Strip`) の印で山に数えない (最後のサビを
/// 最も厚い山に) が、抜かれたベース・ブラス・パッドは `last_riff_fill` で戻してフル編成で鳴らす (docs/genres/eurobeat.md 10 章)。
/// 転調しない曲は「サビ (ラスト)」の前半 8 小節を落ちサビにする (`quiet_last_sabi`。12 章)
const FORMS: &[FormTemplate] = &[FormTemplate {
    weight: 1.0,
    arc: Arc::Two,
    secs: &[
        FormSec {
            part: Part::Intro,
            name: "イントロ (ギター / FX)",
            bars: &[(8, 0.6), (16, 0.4)],
            energy: (3, 4),
            ..S
        },
        FormSec {
            part: Part::Riff,
            name: "サブリフ (シンセ・リフ)",
            bars: &[(16, 0.8), (8, 0.2)],
            energy: (5, 5),
            ..S
        },
        FormSec {
            part: Part::AMelo,
            name: "A メロ",
            bars: &[(16, 0.8), (8, 0.2)],
            energy: (3, 3),
            ..S
        },
        FormSec {
            part: Part::BMelo,
            name: "B メロ",
            bars: &[(8, 0.7), (16, 0.3)],
            energy: (4, 4),
            gap: 0.25,
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "サビ",
            bars: &[(16, 0.7), (32, 0.3)],
            energy: (5, 5),
            ..S
        },
        FormSec {
            part: Part::Riff,
            name: "リフ (再演)",
            bars: &[(16, 0.8), (8, 0.2)],
            energy: (5, 5),
            ..S
        },
        // 2 番 (表は 3 行で 32〜48 小節): A メロ 2・B メロ 2 は 1 番の行と同じ割合 (憶測)、サビ 2 は 16
        FormSec {
            part: Part::AMelo,
            name: "A メロ 2",
            bars: &[(16, 0.8), (8, 0.2)],
            energy: (3, 3),
            ..S
        },
        FormSec {
            part: Part::BMelo,
            name: "B メロ 2",
            bars: &[(8, 0.7), (16, 0.3)],
            energy: (4, 4),
            gap: 0.25,
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "サビ 2",
            bars: &[(16, 1.0)],
            energy: (5, 5),
            ..S
        },
        // 「サビ (ラスト) → リフ」32 小節 = 16 + 16
        FormSec {
            part: Part::Drop,
            name: "サビ (ラスト)",
            bars: &[(16, 1.0)],
            energy: (5, 5),
            ..S
        },
        FormSec {
            part: Part::Riff,
            name: "リフ (ラスト)",
            bars: &[(16, 1.0)],
            energy: (4, 5),
            tricks: &[Trick::Strip],
            ..S
        },
        FormSec {
            part: Part::Outro,
            name: "アウトロ (カットアウト)",
            // 表の 4 小節 (カットアウト) は 8 に寄せた: アウトロは次の曲と重ねる範囲で 8 小節のフレーズの決まり
            // (docs/form_per_genre.md 9 章。4 小節のセクションはアウトロの 20 小節より前だけ)
            bars: &[(8, 1.0)],
            energy: (1, 4),
            ..S
        },
    ],
}];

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
    lead2: (Voice::Fn(lead2), 0.09),
    keys: (Voice::Fn(keys), 0.28),
    // 音源は曲ごとの系統に替える (`euro_split_riff`)
    vox: (Voice::Fn(fat_lead), 0.2),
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

/// サビの主旋律の芯 (8.7 で A・B メロの歌メロと入れ替えた太い音): saw × 7 を狭く広げ (片側 14 セント) + 1 オクターブ下の
/// saw の胴 + 1 オクターブ上の矩形波 (輝き) + 頭の息のノイズ (`lead_layers::EURO_BREATH`。A・B メロと同じ)、ローパス 7 kHz、
/// ディレイビブラート 5.5 Hz ±20 セント (docs 4.7)。サビの 16 分の頭を立てる: 立ち上がり 0.5 ms、50 ms で持続 0.35 へ落とし、
/// ローパスを頭で +2 oct 開く (以前のサビの芯の厚いリードと同じ考え。docs/genres/eurobeat.md 8.7)
fn fat_lead() -> Instrument {
    synth(None, |s| {
        (s.unison, s.detune, s.spread) = (7, 0.14, 0.5);
        (s.sub, s.sub_wave) = (0.45, Wave::Saw);
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.15, 12.0);
        lead_layers::euro_breath(s);
        adsr(s, 0.0005, 0.05, 0.35, 0.06);
        let f = &mut s.filter;
        (f.mode, f.cutoff, f.env, f.decay) = (FilterMode::Lp, 7000.0, 2.0, 0.04);
        vibrato(s, 5.5, 0.2, 0.2);
        s.voices = 4;
    })
}

/// サビの太い芯の音量 (`LEAD_PHRASE` のソロの RMS を厚いリード (`EURO_SABI_VOL`) に揃える。`eurobeat_sound_families`)
const FAT_LEAD_VOL: f32 = 0.3;

/// サビの主旋律の芯の候補: (重み, 音量, 太い音 (`fat_lead`) からの変え方)。先頭が定番。1 オクターブ下の saw の胴と息は
/// どれも同じ。2 kHz より上が定番を超えないよう、ローパスで抑える (docs/genres/eurobeat.md 8.7)
type SabiLead = (f64, f32, fn(&mut SynthParams));
const SABI_LEADS: [SabiLead; 4] = [
    (0.4, FAT_LEAD_VOL, |_| {}),
    // オクターブの saw: 1 オクターブ上の矩形波を saw に替えて太くし、張った音にする
    (0.25, 0.3, |s| {
        (s.osc2, s.osc2_level) = (Wave::Saw, 0.32);
        (s.filter.cutoff, s.filter.env) = (3200.0, 1.3);
    }),
    // 頭の音程が落ちる: 1 オクターブ上から 30 ms で落として、弾いた音にする
    (0.2, 0.31, |s| {
        s.env2 = EnvParams {
            attack: 0.0,
            decay: 0.03,
            sustain: 0.0,
            release: 0.01,
        };
        s.mods.push(ModRoute {
            src: ModSrc::Env2,
            dst: ModDst::Pitch,
            depth: 12.0,
        });
        s.filter.cutoff = 3700.0;
    }),
    // 中空: 同じ高さの矩形波を太く混ぜる (管楽器寄り)。矩形波で頭が鈍るので、持続を少し下げて頭を立てる
    (0.15, 0.235, |s| {
        (s.osc2_level, s.osc2_pitch) = (0.7, 0.0);
        s.sustain = 0.32;
    }),
];

/// A・B メロの主旋律の音量の倍率 (系統の音量 (ソロの RMS を揃えた値) に掛ける。B メロ (二重を重ねる) の曲の中の大きさを
/// 入れ替え前と揃える。`euro_melody_report`)
const VOX_GAIN: f32 = 1.2;

/// A メロ (二重の無い区間) だけ主旋律を上げる倍率 (+3.5 dB)。系統の芯は入れ替え前の歌メロ (歪みを掛けた太い音) より曲の中で
/// 小さく聞こえる (`euro_melody_report`)
const VOX_A_GAIN: f32 = 1.5;

/// B メロだけに重ねる主旋律の二重 (歌のダブリング): 広いスーパーソー (saw × 7・片側 20 セント、左右いっぱい) を同じ高さで。
/// A メロより厚く、サビより薄い (サビは 5〜6 層)
fn vox_dbl() -> Instrument {
    synth(Some(Preset::Supersaw), |s| {
        (s.unison, s.detune, s.detune_shape, s.spread) = (7, 0.2, 1.6, 1.0);
        (s.uni_mix, s.uni_taper, s.voices) = (0.7, 1.0, 4);
        lead_layers::euro_breath(s);
        adsr(s, 0.01, 0.2, 0.7, 0.05);
        s.filter.cutoff = 8000.0;
        vibrato(s, 5.5, 0.2, 0.2);
    })
}

/// B メロの二重 (`vox_dbl`) の vox に対する大きさ (dB)。B メロの間は vox も下げて、合計の大きさを A メロと揃える
const VOX_DBL_DB: f32 = -2.0;

/// B メロの歌メロを二重にする (`vox_dbl`。vox のチェーンから残響を外して写す)。厚みで重くし、音量は上げない。
/// B メロの外 (A メロ) の vox は `VOX_A_GAIN` 倍にする
fn vox_double(b: &mut Builder, p: &Plan) {
    use crate::compose::Part::BMelo;
    let Some(v) = b.tracks.iter().find(|t| t.name == "vox").cloned() else {
        return;
    };
    let l = lead_layers::Layer {
        track: "vox_dbl",
        oct: 0,
        db: VOX_DBL_DB,
        // 音源の大きさの補正 (B メロの曲の中の大きさを A メロと揃える。`euro_melody_report`)
        gain: 1.5,
        inst: vox_dbl,
        later: false,
    };
    let k = 1.0 / (1.0 + 10f32.powf(VOX_DBL_DB / 10.0)).sqrt();
    let t = lead_layers::layer_track(&v, &l, v.volume * k);
    let def = b.defaults.get("vox").copied().unwrap_or((Follow::None, 0));
    b.track(&t.name, t.inst, t.volume, 0.0, t.fx, def);
    crate::compose::sound::copy_notes(b, p, "vox", "vox_dbl", &[BMelo], None, false);
    let vol = |x: f32| (x * 1e4).round() / 1e4;
    let a = vol(v.volume * VOX_A_GAIN);
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "vox") {
        t.volume = a;
    }
    for s in p.secs.iter().filter(|s| s.part == BMelo) {
        b.hold("vox", "volume", s.at, vol(v.volume * k));
        if !p.secs.iter().any(|x| x.part == BMelo && x.at == s.end()) {
            b.hold("vox", "volume", s.end(), a);
        }
    }
}

/// ブラス (`chords`) のサビの音量の倍率。和音の刻みが小さく、ブラスの厚い和音が聞こえなかった (docs/genres/eurobeat.md 9 章)
const BRASS_SABI_GAIN: f32 = 1.19;
/// サビの間だけのブラスの EQ: 中域のベル (Hz, dB, Q) と、元の 1.5 kHz の持ち上げ (+2 dB) の替わりの値 (dB)。主旋律
/// (サビの中央は A5〜B5、基音 0.9〜1 kHz) より下の 500 Hz〜1 kHz (金管の張り) を前へ出し、主旋律の基音と重なる 1.5 kHz は持ち上げない
const BRASS_SABI_EQ: (f32, f32, f32, f32) = (700.0, 3.0, 0.7, 0.0);
/// サビの主旋律の芯 (`lead`) の音量の倍率 (+1.5 dB)。ブラスを上げた分、主旋律が伴奏に埋もれないように (`lead_stands_out`)
const LEAD_SABI_GAIN: f32 = 1.19;
/// A メロのブラスの刻みの音量 (−6 dB)。A → B メロ → サビと段々厚くする
const BRASS_A_GAIN: f32 = 0.5;
/// サビの間だけの pad のハイパス (Hz。ほかの区間は元の 180 Hz)
const PAD_SABI_HP: f32 = 300.0;

/// サビ (続くサビはまとめて) の間だけ `param` を `on` にし、サビの後は `off` に戻す
fn sabi_hold(b: &mut Builder, p: &Plan, track: &str, param: &str, on: f32, off: f32) {
    use crate::compose::Part::Drop;
    for s in p.secs.iter().filter(|s| s.part == Drop) {
        b.hold(track, param, s.at, on);
        if !p.secs.iter().any(|x| x.part == Drop && x.at == s.end()) {
            b.hold(track, param, s.end(), off);
        }
    }
}

/// 最初の EQ
fn first_eq<'a>(b: &'a mut Builder, track: &str) -> Option<&'a mut crate::fx::Eq> {
    let t = b.tracks.iter_mut().find(|t| t.name == track)?;
    t.fx.iter_mut().find_map(|f| match f {
        FxSpec::Eq(e) => Some(e),
        _ => None,
    })
}

/// ブラスの厚みの区間ごとの配分 (docs/genres/eurobeat.md 9 章):
/// - A メロにも `chords` (EuroBrass) を 8 分裏の短い刻みで小さく置く (和音の楽器が無かった)
/// - サビの間だけブラスの中域を前へ (`BRASS_SABI_EQ`)。区間ごとの音量は `brass_mix`
/// - サビの間だけ pad のハイパスを 180 → 300 Hz (`PAD_SABI_HP`) にして、200〜500 Hz (胴・ベース・オケヒの低域と重なる) をブラスに空ける
fn euro_brass(b: &mut Builder, p: &Plan) {
    use crate::compose::Part::AMelo;
    let (freq, gain, q, mid2) = BRASS_SABI_EQ;
    let Some(e) = first_eq(b, "chords") else {
        return;
    };
    // ベルの周波数と幅だけ置く (持ち上げはサビの間のオートメーション)
    (e.mid_freq, e.mid_q) = (freq, q);
    let off = (e.mid, e.mid2);
    sabi_hold(b, p, "chords", "fx.eq.mid", gain, off.0);
    sabi_hold(b, p, "chords", "fx.eq.mid2", mid2, off.1);
    if let Some(hp) = first_eq(b, "pad").map(|e| e.hp) {
        sabi_hold(b, p, "pad", "fx.eq.hp", PAD_SABI_HP, hp);
    }
    b.notes(
        "brass_a",
        ".:8 [1 3 5]:16@80 .:16 .:8 [1 3 5]:16@80 .:16 .:8 [1 3 5]:16@80 .:16 .:8 [1 3 5]:16@80 .:16",
    );
    for s in p.secs.iter().filter(|s| s.part == AMelo) {
        b.put("chords", "brass_a", s.at, s.bars);
    }
}

/// 区間ごとの音量 (`Hooks::mixed`。伴奏を主旋律の下へ下げる `sound::balance` の後): ブラスはサビで `BRASS_SABI_GAIN`、
/// A メロで `BRASS_A_GAIN` 倍、サビの主旋律の芯は `LEAD_SABI_GAIN` 倍 (docs/genres/eurobeat.md 9 章)
fn mixed(b: &mut Builder, p: &Plan) {
    use crate::compose::Part::{AMelo, Drop};
    section_gain(b, p, "chords", |x| match x {
        AMelo => BRASS_A_GAIN,
        Drop => BRASS_SABI_GAIN,
        _ => 1.0,
    });
    section_gain(
        b,
        p,
        "lead",
        |x| if x == Drop { LEAD_SABI_GAIN } else { 1.0 },
    );
}

/// `track` の音量を区間ごとに `gain` 倍する (その区間の頭で効いている音量に掛けて、区間の頭に置く)
fn section_gain(b: &mut Builder, p: &Plan, track: &str, gain: impl Fn(Part) -> f32) {
    let Some(t) = b.tracks.iter().find(|t| t.name == track) else {
        return;
    };
    let holds: Vec<(u32, f32)> = t
        .clips
        .iter()
        .filter(|pl| pl.param.as_deref() == Some("volume"))
        .filter_map(|pl| Some((pl.at.bar, b.clips[&pl.clip].env.as_ref()?.0.first()?.1)))
        .collect();
    let base = t.volume;
    for s in &p.secs {
        let v = holds
            .iter()
            .filter(|h| h.0 <= s.at)
            .max_by_key(|h| h.0)
            .map_or(base, |h| h.1);
        b.hold(
            track,
            "volume",
            s.at,
            (v * gain(s.part) * 1e4).round() / 1e4,
        );
    }
}

/// 楽器系の音源 (`Hooks::instruments`)
fn instruments(b: &mut Builder, p: &Plan, rng: &mut Rng) {
    use crate::compose::Part::*;
    let mut roll = |x: f64| rng.chance(x);
    euro_split_riff(b, p);
    euro_bass(b, p);
    vox_double(b, p);
    last_riff_fill(b, p);
    euro_brass(b, p);
    // ギターのバッキング: A / B メロはパームミュートの 8 分刻み、サビはブラスと同じリズムのパワーコード
    if roll(0.55) {
        b.notes(
            "chug",
            "[1 5]:8 [1 5]@80 [1 5] [1 5]@80 [1 5] [1 5]@80 [1 5] [1 5]@80",
        );
        b.notes(
            "power_brass",
            "[1 5 8]:8 . . [1 5 8] . [1 5 8]:16 [1 5 8] [1 5 8]:8 .",
        );
        let mut fx = amp(5.0, 4500.0);
        fx.push(sidechain(3.0, 4.0, 2.0, 100.0));
        b.track(
            "gtr",
            synth(Some(Preset::GtrMute), |s| adsr(s, 0.001, 0.18, 0.0, 0.04)),
            0.09,
            -0.3,
            fx.clone(),
            (Follow::Chord, -1),
        );
        b.track(
            "gtr2",
            synth(Some(Preset::GtrPower), |s| {
                adsr(s, 0.001, 1.0, 1.0, 0.08);
                s.ks_damp = 0.25;
            }),
            0.05,
            0.3,
            fx,
            (Follow::Chord, -1),
        );
        for s in p.secs.iter().filter(|s| matches!(s.part, AMelo | BMelo)) {
            let n = if s.part == BMelo { s.bars - 1 } else { s.bars };
            b.put("gtr", "chug", s.at, n);
        }
        copy_notes(b, p, "chords", "gtr2", &[Drop], Some("power_brass"), false);
    }
    // シンセリフのユニゾン: リフのリードを歪んだギターで 1 オクターブ下に重ねる
    if roll(0.4) {
        let lo = b.defaults.get("riff").map_or(0, |d| d.1);
        let mut fx = amp(8.0, 5500.0);
        fx.push(sidechain(3.0, 4.0, 5.0, 150.0));
        fx.push(fx!(Delay {
            time: 0.75,
            feedback: 0.3,
            mix: 0.15,
            lowcut: 400.0
        }));
        b.track(
            "gtr_lead",
            synth(Some(Preset::GtrLead), |_| {}),
            0.05,
            -0.15,
            fx,
            (Follow::None, lo - 1),
        );
        copy_notes(b, p, "riff", "gtr_lead", &[Riff], None, false);
    }
    // サビの裏のストリングスのスタッカート (8 分、上の声部)
    if roll(0.4) {
        b.notes(
            "str_stac",
            "[3 5 8]:8 [3 5 8]@75 [3 5 8]@90 [3 5 8]@75 [3 5 8] [3 5 8]@75 [3 5 8]@90 [3 5 8]@75",
        );
        b.track(
            "str",
            synth(Some(Preset::StringStac), |s| {
                adsr(s, 0.003, 0.12, 0.0, 0.06)
            }),
            0.2,
            0.2,
            vec![
                hp(300.0),
                fx!(Chorus {
                    sync: 4.0,
                    mix: 0.25,
                    phase: 0.5
                }),
                sidechain(3.0, 4.0, 2.0, 100.0),
                fx!(Width { amount: 1.4 }),
            ],
            (Follow::ChordNear, 1),
        );
        for s in p.secs.iter().filter(|s| s.part == Drop) {
            b.put("str", "str_stac", s.at, s.bars);
        }
    }
    // 落ちサビの鍵盤をグランドピアノ風に + B メロの前半に 8 分のピアノの刻み (コードはまだ入らない所)
    if roll(0.4) {
        let piano = |vel_cut: f32| {
            synth(Some(Preset::GrandPiano), |s| {
                adsr(s, 0.001, 3.5, 0.0, 0.4);
                s.filter.cutoff = 1300.0;
                s.voices = 8;
                s.mods[1].depth = vel_cut;
            })
        };
        swap_inst(b, "keys", piano(1.0), 0.28);
        b.notes(
            "pno_comp",
            "[1 3 5]:8 [3 5 8]@80 [1 3 5]@90 [3 5 8]@80 [1 3 5] [3 5 8]@80 [1 3 5]@90 [3 5 8]@80",
        );
        b.track(
            "pno",
            piano(1.2),
            0.05,
            0.1,
            vec![
                fx!(Eq {
                    hp: 200.0,
                    mid2: 2.0,
                    mid2_freq: 2500.0
                }),
                sidechain(3.0, 4.0, 2.0, 100.0),
                echo(0.12),
            ],
            (Follow::ChordNear, 0),
        );
        for s in p.secs.iter().filter(|s| s.part == BMelo) {
            b.put("pno", "pno_comp", s.at, s.bars / 2);
        }
    }
    quiet_last_sabi(b, p);
}

/// 最後のサビの前半を落ちサビにする小節数
const QUIET_BARS: u32 = 8;
/// 落ちサビで抜くトラック: ドラム (キック・スネア / クラップ・ハット・パーカッション)・ベース・刻む伴奏 (ブラス・パワーコード・
/// ストリングスのスタッカート)。主旋律 (と層)・パッド・アルペジオは残す
const QUIET_CUT: [&str; 9] = [
    "kick", "snare", "hat", "ohat", "perc", "bass", "chords", "gtr2", "str",
];
/// 頭の 1 小節だけ残すトラック: 直前の合いの手・キメを受けるオケヒ・クラッシュ・打撃の 1 発 (「ドン」と着地してから引く)
const QUIET_HEAD: [&str; 3] = ["orch", "crash", "impact"];

/// 落ちサビにする最後のサビの (頭, フル編成に戻る小節): 上げる転調の無い曲で、サビ 2 と直結した最後のサビ
/// (docs/genres/eurobeat.md 12 章)。転調する曲は転調の前の駆け上がり・キメのまま (None)
pub fn quiet_last_sabi_bars(p: &Plan) -> Option<(u32, u32)> {
    use crate::compose::harmony::ModKind;
    let i = p.secs.iter().rposition(|s| s.part == Part::Drop)?;
    let s = &p.secs[i];
    let direct = i > 0 && p.secs[i - 1].part == Part::Drop;
    let lifts = p.mods.iter().any(|m| m.kind == ModKind::Lift);
    (direct && !lifts && s.bars >= 2 * QUIET_BARS).then_some((s.at, s.at + QUIET_BARS))
}

/// 転調しない曲の最後のサビの前半 8 小節を落ちサビ風にする (ユーザーの決定 2026-12-19、issue #14 の指摘 2。
/// docs/genres/eurobeat.md 12 章): サビ 2 と同じサビが 32 小節続いて聞こえないよう、ドラム・ベース・刻む伴奏を抜いて
/// 主旋律・パッド・アルペジオだけで歌い、最後の 4 小節はスネアロール (4 分 → 32 分、音量とハイパスを上げる) とライザーで
/// 後半のフル編成へ渡す (戻る小節の頭のクラッシュは共通の編曲の「8 小節後の 1 発」)。以前の文法の落ちサビ (`Part::Quiet`) と j-core の `Trick::Roll` と同じ形。
/// 楽器を足し終えた後 (`Hooks::instruments` の最後) に抜く。乱数は使わない
fn quiet_last_sabi(b: &mut Builder, p: &Plan) {
    let Some((a, m)) = quiet_last_sabi_bars(p) else {
        return;
    };
    let cuts = QUIET_CUT
        .iter()
        .map(|&t| (t, a))
        .chain(QUIET_HEAD.iter().map(|&t| (t, a + 1)));
    for (name, from) in cuts {
        crate::compose::form::cut(b, name, from, m);
        // 小節の途中で始まる配置 (フィル・アプローチ) も抜く
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == name) {
            t.clips
                .retain(|pl| pl.param.is_some() || !(from..m).contains(&pl.at.bar));
        }
    }
    if b.has("snare") {
        // 4 分 → 8 分 → 16 分 → 32 分を 1 小節ずつ。std の `roll` (最後の 1 拍は休符) と違い、32 分は小節の終わりまで
        // 詰めて後半の頭へ繋ぐ (サビの途中の小節なので、2・4 拍目のスネアの決まり `drum_grooves_keep_type` を保つ)
        let roll = format!(
            "x:4{} | x:8{} | x:16{} | x:32{}",
            " x".repeat(3),
            " x".repeat(7),
            " x".repeat(15),
            " x".repeat(31)
        );
        let roll = b.notes("euro_quiet_roll", &roll);
        let vol = b.tracks.iter().find(|t| t.name == "snare").unwrap().volume;
        b.put("snare", &roll, m - 4, 4);
        b.ramp("snare", "volume", m - 4, 4, 0.12, 0.3, false);
        b.ramp("snare", "fx.filter.cutoff", m - 4, 4, 300.0, 4000.0, true);
        b.hold("snare", "volume", m, vol);
        b.hold("snare", "fx.filter.cutoff", m, 200.0);
    }
    if b.has("riser") {
        let r = crate::compose::riser(b, 4);
        b.put("riser", &r, m - 4, 1);
        b.sweep("riser", "fx.phaser.freq", m - 4, 4, 400.0, 6000.0);
    }
}

/// リフの音量の倍率 (+2 dB)。オケヒの金管の層が大きくなり、リフが聞き取りづらくなった (docs/genres/eurobeat.md 8.7)
const RIFF_GAIN: f32 = 1.26;

/// ユーロビート: リフ (synth riff・アウトロ) を今の lead の音色のまま別のトラック `riff` に移し、lead (サビの主旋律) は
/// 層にした厚い音色に替える (docs/sound_design.md「ユーロビートのサビの主旋律」)。リフとサビが同じ音色で区間を変えて
/// 鳴っていたので、サビがリフの続きに聞こえた。乱数は使わない (他の音色の選択は変わらない)
pub fn euro_split_riff(b: &mut Builder, p: &Plan) {
    use crate::compose::Part::{Outro, Riff};
    let Some(lead) = b.tracks.iter().find(|t| t.name == "lead").cloned() else {
        return;
    };
    let def = b.defaults.get("lead").copied().unwrap_or((Follow::None, 0));
    // リフの空間は控えめに: ディレイの付点 4 分 (主旋律の曲ごとの選択) は付点 8 分に縮め、ホールの送りは 0.7 倍。16 分の刻みに
    // 長いエコー・残響が重なると隣の音の高さが混ざって倍音の密度が上がり (`euro_sabi_vs_riff` の 40 曲でリフ 1.5〜3.2 kHz、
    // 残響を外すと 1.5〜1.8 kHz)、サビの主旋律より厚く聞こえた
    let mut fx = lead.fx;
    for f in &mut fx {
        match f {
            FxSpec::Delay(d) if d.time == 1.5 => d.time = 0.75,
            FxSpec::Reverb(r) => r.mix = ((r.mix * 0.7 * 100.0).round() / 100.0).max(0.01),
            _ => {}
        }
    }
    b.track(
        "riff",
        lead.inst,
        lead.volume * RIFF_GAIN,
        lead.pan,
        fx,
        def,
    );
    // リフの区間 (synth riff・アウトロ) の配置を全部移す: ノート (セットアップに掛かるアウフタクト付きの頭も)、
    // オートメーション (ディレイを投げる・ギャップ前の保持)
    move_secs(b, p, "lead", "riff", true, |s| {
        matches!(s.part, Riff | Outro)
    });
    // 層 1 (lead): 中央の芯。太い音の 4 種 ([`SABI_LEADS`]) から専用の乱数で選ぶ。A・B メロ (`vox`) は曲ごとの系統 (`lead_layers::euro_core`)。8.7 で入れ替えた
    let ws: Vec<(usize, f64)> = SABI_LEADS
        .iter()
        .enumerate()
        .map(|(i, c)| (i, c.0))
        .collect();
    let (_, vol, shape) = *crate::compose::sound::timbre(
        "lead",
        &SABI_LEADS,
        *Rng::new(p.seed, "preset:eurobeat:lead").weighted(&ws),
        |c| c.1,
    );
    let mut inst = fat_lead();
    if let Instrument::Synth(s) = &mut inst {
        shape(s);
    }
    swap_inst(b, "lead", inst, vol);
    let (core, vol) = lead_layers::euro_core(p.seed);
    swap_inst(b, "vox", core, vol * VOX_GAIN);
    // 層 2 (重ねる層・アタックの層) は lead_layers で曲ごとに選ぶ
}

/// ベースの 6 系統 (docs/genres/eurobeat.md 6 章)。曲ごとに専用の乱数の系列 (`euro-bass`) で選ぶ (FM は定番なので 2 倍の
/// 重み)。チェーン (低域の整理・サイドチェイン) は `ClassicSound::bass` で選んだ型のまま。音量は同じフレーズのソロの RMS を
/// オクターブのベースに揃える (FM は今までの音量のまま) (`eurobeat_sound_families`)
const BASSES: [(fn() -> Instrument, f32); 7] = [
    (bass_octave, 0.28),
    (bass_fm, 0.34),
    (bass_fm, 0.34),
    (bass_saw, 0.26),
    (bass_sub, 0.175),
    (bass_mute, 0.42),
    (bass_slide, 0.15),
];

fn euro_bass(b: &mut Builder, p: &Plan) {
    let (inst, vol) =
        *crate::compose::sound::pick_timbre(&mut Rng::new(p.seed, "euro-bass"), "bass", &BASSES);
    swap_inst(b, "bass", inst(), vol);
}

/// オクターブのパルスベース (今までの `Bass::Octave`): saw + 1 オクターブ下の矩形波、ローパス 1.1 kHz、D 100 ms・S 0.35
fn bass_octave() -> Instrument {
    synth(Some(Preset::EuroBass), |s| adsr(s, 0.001, 0.1, 0.35, 0.03))
}

/// FM のベース (今までの `Bass::Fm`): 変調の深さを短いエンベロープで落とす。8 分の裏を短く切る
fn bass_fm() -> Instrument {
    synth(Some(Preset::FmBass), |s| adsr(s, 0.001, 0.12, 0.4, 0.03))
}

/// 硬い saw のベース: saw × 2・片側 5 セント (モノ)、ローパス 900 Hz、D 150 ms・S 0.5・R 50 ms
fn bass_saw() -> Instrument {
    synth(None, |s| {
        (s.unison, s.detune, s.spread, s.voices, s.sub) = (2, 0.05, 0.0, 1, 0.3);
        adsr(s, 0.002, 0.15, 0.5, 0.05);
        let f = &mut s.filter;
        (f.mode, f.cutoff, f.reso, f.env, f.decay) = (FilterMode::Lp24, 900.0, 0.15, 1.0, 0.12);
    })
}

/// 歩くサブベース: 三角波をローパス 180 Hz で丸め、A 5 ms・R 50 ms
fn bass_sub() -> Instrument {
    synth(Some(Preset::SubBass), |s| {
        s.osc = Wave::Triangle;
        adsr(s, 0.005, 0.2, 0.9, 0.05);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp24, 180.0);
    })
}

/// ミュートのベース: 矩形波 + サブ、D 70 ms・S 0 で短く切り、ローパス 600 Hz を頭だけ開く (16 分の刻み向き)
fn bass_mute() -> Instrument {
    synth(None, |s| {
        (s.osc, s.voices, s.sub) = (Wave::Square, 1, 0.4);
        adsr(s, 0.001, 0.07, 0.0, 0.03);
        let f = &mut s.filter;
        (f.mode, f.cutoff, f.reso, f.env, f.decay) = (FilterMode::Lp24, 600.0, 0.2, 1.5, 0.05);
    })
}

/// スライドのベース: パルス 35 % + サブ、ローパス 1.1 kHz。刻みの音は重ならず (レガートのグライドが掛からない) ので、
/// 1 音ずつ 2 半音下から 70 ms で滑り上げる
fn bass_slide() -> Instrument {
    synth(None, |s| {
        (s.osc, s.duty, s.voices, s.sub) = (Wave::Pulse, 0.35, 1, 0.3);
        adsr(s, 0.002, 0.15, 0.5, 0.05);
        let f = &mut s.filter;
        (f.mode, f.cutoff, f.reso, f.env, f.decay) = (FilterMode::Lp24, 1100.0, 0.15, 1.0, 0.1);
        s.env2 = EnvParams {
            attack: 0.001,
            decay: 0.07,
            sustain: 0.0,
            release: 0.02,
        };
        s.mods.push(ModRoute {
            src: ModSrc::Env2,
            dst: ModDst::Pitch,
            depth: -2.0,
        });
    })
}

/// 譜面にした後 (`Hooks::finish`): サビ・リフの 4 小節ごとのオケヒの合いの手のうち、主旋律・リフと半音でぶつかるものを
/// 外す。主旋律のまとまりのシンセは内側 4 倍で回し (発振器の折り返しを減らす)、歪みの 4 倍は空気の層 (`lead_air`) だけに
/// 残す (ほかの段は付けても外しても折り返しが変わらなかった。docs/sound_baseline.md「発振器の折り返し」)。マスターは先読みのリミッタにする
/// (トゥルーピークを天井 −1 dBTP の下に。どの遅れも描画で揃える)
fn finish(s: &mut Draft, p: &Plan) {
    sabi_heights(s, p);
    crate::compose::parts::orch_chop::vary_calls(s, p, ORCH_CHOP_CALL);
    crate::compose::transition::drop_orch_call_rubs(s);
    crate::compose::parts::orch_chop::vary(s, p, ORCH_CHOP);
    orch_layers(s, p.seed);
    crate::compose::sound::oversample_leads(s);
    for t in s.tracks.iter_mut().filter(|t| t.name == "lead_air") {
        for f in &mut t.fx {
            if let FxSpec::Drive(d) = f {
                d.oversample = true;
            }
        }
    }
    let has_orch = s.tracks.iter().any(|t| t.name == "orch");
    // メロディの重さ (docs/genres/eurobeat.md 8 章): B メロの二重・サビの 1 オクターブ下の胴に、チェーンの頭で
    // 倍音を足す歪み (リフの厚いリードの埋まりに寄せる。4 倍は付けない: 上の段と同じく折り返しが変わらない段)
    for t in s
        .tracks
        .iter_mut()
        .filter(|t| matches!(t.name.as_str(), "vox_dbl" | "lead_sub"))
    {
        let (amount, mix) = MELODY_DRIVE;
        t.fx.insert(
            0,
            fx!(Drive {
                amount: amount,
                mix: mix
            }),
        );
        // サビの 1 オクターブ下の胴はオケヒの頭で下げる (200〜500 Hz をオケヒの低音の層と取り合わない)
        if t.name == "lead_sub" && has_orch {
            t.fx.push(crate::compose::sound::duck("orch", 0.6, 1.0));
        }
    }
    crate::compose::parts::timpani::add(s, ORCH_TIMP);
    crate::compose::parts::orch_chop::choke(s);
}

/// オケヒに重ねるティンパニの音量 (docs/genres/eurobeat.md 7.8)
const ORCH_TIMP: f32 = 0.8;

/// 変わり目の合いの手のオケヒのうち、刻めるもの (`parts::orch_chop`) を刻む割合
const ORCH_CHOP: f64 = 0.7;
/// サビ・リフの 4 小節ごとの合いの手を刻む割合 (続けては刻まない。docs/genres/eurobeat.md 7.10)
const ORCH_CHOP_CALL: f64 = 0.7;

/// サビの芯を 1 オクターブ上げた曲 (docs/genres/eurobeat.md 8.8。高いキーの曲は上げない) は、層を上げる前の高さに残す:
/// 広がり (`lead_wide`) は芯の 1 オクターブ下、胴 (`lead_sub`) は 2 オクターブ下 (中低域の厚みを保つ)、上の層 (`lead_air`・
/// `lead_oct`・`lead_pluck`・`lead2`) は芯と同じ高さ (さらに上は高すぎる)。上げたかどうかは、同じ lead から分けたリフ
/// (上げない) との高さの差で見る
fn sabi_heights(s: &mut Draft, p: &Plan) {
    let in_part = |part: Part, bar: u32| {
        p.secs
            .iter()
            .any(|x| x.part == part && (x.at..x.end()).contains(&bar))
    };
    let oct = |name: &str, part: Part| {
        let t = s.tracks.iter().find(|t| t.name == name)?;
        t.clips
            .iter()
            .find(|pl| pl.param.is_none() && in_part(part, pl.at.bar))
            .map(|pl| pl.octave)
    };
    if oct("lead", Part::Drop) <= oct("riff", Part::Riff) {
        return;
    }
    const KEEP: [&str; 6] = [
        "lead_wide",
        "lead_sub",
        "lead_air",
        "lead_oct",
        "lead_pluck",
        "lead2",
    ];
    for t in s
        .tracks
        .iter_mut()
        .filter(|t| KEEP.contains(&t.name.as_str()))
    {
        for pl in t
            .clips
            .iter_mut()
            .filter(|pl| pl.param.is_none() && in_part(Part::Drop, pl.at.bar))
        {
            pl.octave -= 1;
        }
    }
}

/// サビの直後のリフの並びのうち、最初 (1 回目のサビの後の再演) と最後 (最後のサビの後)。2 つ以上ある曲だけ
fn riff_runs(p: &Plan) -> Option<(Vec<&crate::compose::Sec>, Vec<&crate::compose::Sec>)> {
    let mut runs: Vec<Vec<&crate::compose::Sec>> = (1..p.secs.len())
        .filter(|&i| p.secs[i].part == Part::Riff && p.secs[i - 1].part == Part::Drop)
        .map(|i| {
            p.secs[i..]
                .iter()
                .take_while(|s| s.part == Part::Riff)
                .collect()
        })
        .collect();
    (runs.len() >= 2).then(|| {
        let last = runs.pop().unwrap();
        (runs.swap_remove(0), last)
    })
}

/// 最後のリフ (最後のサビの後。`Trick::Strip`) を埋める (docs/genres/eurobeat.md 10 章)。引き算は 16 小節なら前半 8 小節だけ
/// ベース・コード・パッドを抜く作りだが、雛形の 16 小節は 8 + 8 のセクションなので両方とも抜けて、16 小節ずっとリフ・ドラム・
/// オケヒだけだった。1 回目のサビの後のリフ (再演) の同じ位置の配置を写してフル編成に戻す。バッキングの型を掛けた後
/// (`Hooks::instruments`) に写す: 編曲の時点で和音を置くと、バッキングのキメの小節の抽選 (曲全体の和音の小節から選ぶ) がずれて
/// 最初のリフのブラスまで変わる
fn last_riff_fill(b: &mut Builder, p: &Plan) {
    let Some((src, dst)) = riff_runs(p) else {
        return;
    };
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| matches!(t.name.as_str(), "bass" | "chords" | "pad"))
    {
        for (k, d) in dst.iter().enumerate() {
            let s = src[k.min(src.len() - 1)];
            if s.bars != d.bars {
                continue;
            }
            let add: Vec<_> = t
                .clips
                .iter()
                // 次のコードへのアプローチ (`fill_`、次のコードに合わせた移調) は写さない (最後のリフは転調の後で、次のコードも違う)
                .filter(|pl| {
                    pl.param.is_none()
                        && (s.at..s.end()).contains(&pl.at.bar)
                        && !pl.clip.starts_with("fill")
                        && pl.transpose == 0
                })
                .map(|pl| {
                    let mut pl = pl.clone();
                    pl.at.bar = pl.at.bar - s.at + d.at;
                    pl
                })
                .collect();
            t.clips.extend(add);
        }
    }
}

/// B メロのアルペジオ (`Hooks::arranged`。docs/genres/eurobeat.md 8.8): サビのアルペジオ (`arp`。明るいプラック・16 分・
/// 音ごとに左右へ振る・ディレイ) を B メロ全体にも置き、サビより 1 オクターブ下 (主旋律の 1 オクターブ上あたり) で鳴らす。
/// 型 (和音の構成音を上下する `harp`・2 オクターブをまたぐ `wide`) は曲ごとにバッキングが選ぶ
fn b_arp(b: &mut Builder, p: &Plan) {
    for s in p.secs.iter().filter(|s| s.part == Part::BMelo) {
        b.put("arp", p.kit.arp, s.at, s.bars);
        for t in b.tracks.iter_mut().filter(|t| t.name == "arp") {
            for pl in t
                .clips
                .iter_mut()
                .filter(|pl| pl.param.is_none() && (s.at..s.end()).contains(&pl.at.bar))
            {
                pl.octave -= 1;
            }
        }
    }
}

/// B メロの二重・サビの 1 オクターブ下の胴の歪み (量, 混ぜる割合)。サビの太い芯には掛けない (頭が潰れる。8.7)
const MELODY_DRIVE: (f32, f32) = (4.0, 0.4);

/// 和音の何番目の音か・度数 → 残すか
type Keep = fn(usize, i32) -> bool;

/// オケヒの層 (docs/genres/eurobeat.md 7 章)。`orch` (中域の核) の打をそのまま写し、和音から層ごとに残す音を選ぶ (`Keep`)。
/// 和音は `[1, 1 5 8 10]` を芯ごと 1 オクターブ下げたもので、C なら C2 / C3 G3 C4 E4。役割は 4 つ:
/// 1 低域の押し出し (`orch_low`)、2 中域の核 (`orch` と `orch_tp`)、3 高域のきらびやかさ (`orch_hi`)、4 頭の金属的な打撃 (`orch_air`)。
/// 最後の数は発音を 1 発ごとに前後へずらす幅 (± ms。奏者の入りのばらつき)。芯は動かさず (残響を切る鍵・サイドチェインの基準)、
/// 頭の打撃は芯にそろえ、低域はキックと離れないよう小さく
const ORCH_LAYERS: [(lead_layers::Layer, Keep, f64); 4] = [
    // 1 低域: 根音と 5 度を 1 オクターブ下に (C2・G2。C1 は 60 Hz より下で切れ、ピッチの落ちのあとに音が抜けて短く聞こえる)。
    // 軽くデチューンした鋸波 + 同じ高さのサイン + 半分の量のサブ (C1・G1)、ピッチが上から一瞬で落ちる
    (
        lead_layers::Layer {
            track: "orch_low",
            oct: -1,
            db: 2.0,
            gain: 1.0,
            inst: orch_low,
            later: false,
        },
        |i, d| i >= 1 && matches!(d, 1 | 5),
        3.0,
    ),
    // 2 中域の核 (芯に重ねる): 根音を 1・2 オクターブ上に (C4・C5)。デチューンなし・中央の鋸波 + 薄いパルスで芯のある金管
    (
        lead_layers::Layer {
            track: "orch_tp",
            oct: 1,
            db: 0.0,
            gain: 1.0,
            inst: orch_tp,
            later: false,
        },
        |i, d| i == 1 || d == 8,
        10.0,
    ),
    // 3 高域: 根音・5 度・8 度を 2 オクターブ上に (C5・G5・C6)。強くデチューンした鋸波 × 8 を左右いっぱいに
    (
        lead_layers::Layer {
            track: "orch_hi",
            oct: 2,
            db: 2.0,
            gain: 1.0,
            inst: orch_hi,
            later: false,
        },
        |i, d| i >= 1 && matches!(d, 1 | 5 | 8),
        10.0,
    ),
    // 4 頭の打撃: 音程の聞こえない FM の金属音 + ノイズを 4〜10 kHz に集めた短い一撃 (1 音だけ)
    (
        lead_layers::Layer {
            track: "orch_air",
            oct: 2,
            // バス (`ORCH_BUS`) の音量で下がる分 (バスに入らない低域の層との比) を戻して +12
            db: 12.0,
            gain: 1.0,
            inst: orch_air,
            later: false,
        },
        |i, _| i == 1,
        0.0,
    ),
];

fn orch_low() -> Instrument {
    synth(Some(Preset::EuroBrass), |s| {
        // 鋸波 × 3 を ±10 セント + 同じ高さのサイン (胴)。1 オクターブ下のサインのサブは半分だけ (重さを足す。主にすると
        // 60 Hz より下で切れて、ピッチの落ちのあとに音が抜ける)。頭の開きは控えめ (開きすぎると頭だけが大きく、胴が短く聞こえる)
        (s.detune, s.spread) = (0.1, 0.3);
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 1.0, 0.0);
        (s.sub, s.sub_wave) = (0.5, Wave::Sine);
        (s.voices, s.attack, s.decay, s.sustain, s.release) =
            (8, 0.003, 0.8 + ORCH_TAIL, 0.0, 0.1 + ORCH_TAIL);
        let f = &mut s.filter;
        (f.cutoff, f.env, f.attack, f.decay, f.sustain) = (500.0, 1.2, 0.005, 0.25, 0.0);
        // 頭の打撃: ピッチが 19 半音 (1 オクターブ + 5 度) 上から 20 ms ほどで落ちる (長くするとタムに聞こえる)
        s.env2 = EnvParams {
            attack: 0.0005,
            decay: 0.02,
            sustain: 0.0,
            release: 0.05,
        };
        s.mods.push(ModRoute {
            src: ModSrc::Env2,
            dst: ModDst::Pitch,
            depth: 19.0,
        });
    })
}

fn orch_tp() -> Instrument {
    synth(Some(Preset::EuroBrass), |s| {
        // 芯のある音: デチューンなし・中央。ずらした鋸波の代わりに薄いパルスを同じ高さで (鼻にかかった金管の倍音)
        (s.unison, s.spread) = (1, 0.0);
        (s.osc2, s.osc2_level, s.osc2_pitch, s.duty) = (Wave::Pulse, 0.3, 0.0, 0.3);
        (s.voices, s.attack, s.decay, s.sustain, s.release) =
            (4, 0.003, 0.3 + ORCH_TAIL, 0.0, 0.1 + ORCH_TAIL);
        let f = &mut s.filter;
        (f.cutoff, f.env, f.attack, f.decay, f.sustain) = (2800.0, 2.5, 0.002, 0.2, 0.0);
    })
}

fn orch_hi() -> Instrument {
    synth(None, |s| {
        (s.unison, s.detune, s.spread, s.uni_taper, s.uni_mix) = (8, 0.3, 1.0, 0.5, 0.7);
        (s.voices, s.attack, s.decay, s.sustain, s.release) =
            (4, 0.002, 0.25 + ORCH_TAIL, 0.0, 0.08 + ORCH_TAIL);
        (s.filter.mode, s.filter.cutoff, s.filter.reso) = (FilterMode::Lp, 9000.0, 0.1);
    })
}

fn orch_air() -> Instrument {
    synth(None, |s| {
        // 整数でない比の FM は倍音が揃わず金属的になる。ノイズと半々で、synth のハイパスで 4 kHz より下を切る
        (s.osc, s.fm_ratio, s.fm_index, s.noise) = (Wave::Fm, 3.53, 8.0, 1.0);
        (s.voices, s.attack, s.decay, s.sustain, s.release) = (1, 0.0005, 0.05, 0.0, 0.03);
        (s.filter.mode, s.filter.cutoff, s.filter.reso) = (FilterMode::Hp, 4000.0, 0.2);
    })
}

/// オケヒの余韻を伸ばす量 (秒)。芯と、頭の打撃以外の層の減衰・リリースに足す
const ORCH_TAIL: f32 = 0.15;

/// オケヒのコンプ (閾値 dB, 比, アタック ms, リリース ms, メイクアップ dB)。芯と各層のトラックに 1 本ずつ (バスにまとめて
/// 1 本にすると、長い低域と胴の和にコンプが押さえ続けられ、頭と胴の差が縮み、次の打の前の残りが増える)
const ORCH_COMP: (f32, f32, f32, f32, f32) = (-18.0, 6.0, 20.0, 100.0, 8.0);

/// 芯と中域・高域・頭の打撃の層をまとめるバス (粗さ → 薄い歪み → ディレイの尾) と、その音量 (歪みと残響で増えた中域の分を下げる)。
/// 低域の層はバスに入れない (粗さと尾で低域が濁る)
const ORCH_BUS: (&str, f32) = ("orch_bus", 0.8);
/// 薄い歪み (量, 混ぜる割合)
const ORCH_GLUE: (f32, f32) = (3.0, 0.2);
/// 残響のバス (送りで受ける。低域の層は送らない) と、芯・中域・高域・頭の打撃から送る量
const ORCH_VERB: (&str, f32) = ("orch_verb", 0.18);
/// 残響を切るまでの拍 (打の頭から)。無音のトラック `orch_gate` をこれだけ遅らせて置き、残響のバスの duck を掛ける
const ORCH_GATE: f64 = 0.75;
/// 16 分の刻みの打で残響を切るまでの拍
const ORCH_GATE_CHOP: f64 = 0.25;

/// ギャップで閉じた入力が、次の小節の頭より早く開く拍 (`form` のギャップ)。これより早い音は頭が欠ける
const GAP_OPEN: f64 = 0.02;

/// `orch` の打を層のトラックに写し、層ごと・1 発ごとに発音をずらす (譜面にした後。半音のぶつかりを抜いた後の和音から選ぶ)
fn orch_layers(s: &mut Draft, seed: u64) {
    use crate::score::{Pitch, Placement, Pos, Token};
    let Some(orch) = s.tracks.iter_mut().find(|t| t.name == "orch") else {
        return;
    };
    // 芯ごと 1 オクターブ下げる (層は芯の配置を写すので、打楽器まで全部が下がる)。聴いて決めた高さ
    for pl in orch.clips.iter_mut().filter(|p| p.param.is_none()) {
        pl.octave -= 1;
    }
    // 粗さ・ディレイの尾はバスで 1 回だけ掛ける (芯と層のトラックには帯域の EQ とコンプだけ残す)。コンプはキックの
    // サイドチェインをやめ (頭がキックと同じ瞬間で、頭が削れて埋もれる)、自分の音で強めに潰す: 遅めのアタックで頭を通し、
    // 胴を持ち上げて輪郭を立てる
    let mut bus_fx = vec![];
    for f in &mut orch.fx {
        match f {
            // バスはトラックの音量 (fader) の後で、音が芯の音量の分だけ小さい。粗さ (量子化の段の細かさ) をその分だけずらして、
            // トラックの中で掛けていた時と揃える
            FxSpec::Crush(c) => {
                let mut c = c.clone();
                c.bits -= orch.volume.log2();
                bus_fx.push(FxSpec::Crush(c));
            }
            FxSpec::Delay(_) => {
                let (amount, mix) = ORCH_GLUE;
                bus_fx.push(fx!(Drive {
                    amount: amount,
                    mix: mix
                }));
                bus_fx.push(f.clone());
            }
            FxSpec::Comp(c) => {
                c.source = String::new();
                (c.threshold, c.ratio, c.attack, c.release, c.makeup) = ORCH_COMP;
            }
            _ => {}
        }
    }
    orch.fx
        .retain(|f| matches!(f, FxSpec::Eq(_) | FxSpec::Comp(_)));
    // チェーンのオートメーション (ギャップのディレイの帰還) はバスへ移したエフェクトのものなので外す (バスにはオートメーションが無い)
    orch.clips
        .retain(|p| p.param.as_deref().is_none_or(|x| !x.starts_with("fx.")));
    let orch = orch.clone();
    let mut rng = Rng::new(seed, "orch_spread");
    // テンポは曲で 1 つ。拍は 1/4096 に丸める (拍の和に誤差を出さない)
    let beats = |ms: f64| (ms / 60_000.0 * s.tempo[0].bpm * 4096.0).trunc() / 4096.0;
    for (l, keep, spread) in &ORCH_LAYERS {
        let mut t = lead_layers::layer_track(&orch, l, orch.volume);
        // 層ごとの帯域 (チェーンは芯の写しなので EQ だけ替える)
        for f in &mut t.fx {
            if let FxSpec::Eq(e) = f {
                match l.track {
                    // 低域: 40 Hz より上 (1 オクターブ下げた C1 の基音を残す)、厚みは 100 Hz のベルで足す (マスターでは足さない)
                    "orch_low" => (e.hp, e.mid2, e.mid, e.mid_freq) = (40.0, 0.0, 5.0, 100.0),
                    // 高域: 500 Hz より下を切り、3〜6 kHz を持ち上げ、芯のローパス (7 kHz) を外して 12 kHz まで
                    "orch_hi" => {
                        (e.hp, e.mid, e.mid2_freq, e.mid2, e.lp) =
                            (500.0, 0.0, 4500.0, 3.0, 12_000.0)
                    }
                    // 頭の打撃: 4〜10 kHz に集める
                    "orch_air" => (e.hp, e.mid, e.mid2, e.lp) = (4000.0, 0.0, 0.0, 10_000.0),
                    _ => {}
                }
            }
        }
        // 頭の打撃 (ノイズ + 金属音) の 1 ms 未満の山がキックと重なってマスターのリミッタを引くので、フェーダーの後の大きさで切る
        // (docs/genres/eurobeat.md 18 章)
        if l.track == "orch_air" {
            t.fx.push(crate::compose::parts::rawstyle::hardclip(
                1.0,
                0.4 / t.volume,
                0.0,
            ));
        }
        // ギャップの入力のオートメーションは写す (音源のパラメータは音源が違うので写さない)
        t.clips.extend(
            orch.clips
                .iter()
                .filter(|p| p.param.as_deref() == Some("input"))
                .cloned(),
        );
        let hits = orch.clips.iter().filter(|p| p.param.is_none()).cloned();
        for (n, mut pl) in hits.enumerate() {
            let name = format!("{}_{}_{n}", pl.clip, l.track);
            let mut c = s.clips[&pl.clip].clone();
            // 配置の頭の音を早められる限度 (拍): 曲の頭より前へは出さず、ギャップの直後は入力が開いてから
            let gap =
                |p: &Placement| p.param.as_deref() == Some("input") && p.at.bar + 1 == pl.at.bar;
            let early = match pl.at {
                Pos::START => 0.0,
                _ if orch.clips.iter().any(gap) => GAP_OPEN,
                _ => 1.0,
            };
            let q = &mut c.notes.as_mut().expect("オケヒの clip はノート列").0;
            // 小節線は演奏に影響しない。前の音・休符がすぐ前に来るよう外す
            q.retain(|t| !matches!(t, Token::Bar));
            let mut head = 0.0;
            for i in 0..q.len() {
                if let Token::Note { dur, .. } = &mut q[i] {
                    // 音の終わりは動かさず、前の音・休符を同じだけ伸び縮みさせる
                    let d = beats(spread * (2.0 * rng.f() - 1.0));
                    let d = if i == 0 { d.max(-early) } else { d };
                    *dur -= d;
                    match i.checked_sub(1).map(|k| &mut q[k]) {
                        Some(Token::Note { dur, .. } | Token::Rest { dur }) => *dur += d,
                        _ => head = d,
                    }
                }
            }
            if head > 0.0 {
                q.insert(0, Token::Rest { dur: head });
            } else if head < 0.0 {
                c.pickup = -head;
            }
            // 早めた音も、変わり目の後の和音・キーで鳴らす
            pl.ahead = 1.0 / 16.0;
            for tok in q.iter_mut() {
                if let Token::Note { pitches, dur, .. } = tok {
                    let mut i = 0;
                    pitches.retain(|p| {
                        i += 1;
                        matches!(p, Pitch::Degree { deg, .. } if keep(i - 1, *deg))
                    });
                    if pitches.is_empty() {
                        let dur = *dur;
                        *tok = Token::Rest { dur };
                    }
                }
            }
            s.clips.insert(name.clone(), c);
            (pl.clip, pl.octave) = (name, pl.octave + l.oct);
            t.clips.push(pl);
        }
        s.tracks.push(t);
    }
    // 残響を切る鍵: 無音のトラックに打を ORCH_GATE 拍遅らせて置く (4/4 の小節の中で数える)
    let mut gate = crate::score::Track {
        name: "orch_gate".into(),
        inst: synth(None, |s| {
            (s.osc, s.voices, s.attack, s.decay, s.sustain, s.release) =
                (Wave::Sine, 1, 0.001, 0.01, 0.0, 0.01)
        }),
        volume: 0.0,
        pan: 0.0,
        fx: vec![],
        clips: vec![],
    };
    for mut pl in orch.clips.iter().filter(|p| p.param.is_none()).cloned() {
        // 16 分の刻みは打ごとにすぐ切る (休みを残響で埋めない)
        let chop = crate::compose::parts::orch_chop::is_chop(&pl.clip);
        pl.at.beat += if chop { ORCH_GATE_CHOP } else { ORCH_GATE };
        // 刻みに続く次の小節の頭の 1 発は、ふつうの長さで切る
        if chop && s.clips[&pl.clip].body_len() > 4.0 {
            let name = format!("{}_gate", pl.clip);
            let mut c = s.clips[&pl.clip].clone();
            let q = &mut c.notes.as_mut().expect("オケヒの clip はノート列").0;
            let bar = q.iter().position(|t| matches!(t, Token::Bar));
            let bar = bar.expect("2 小節の clip");
            if let Token::Rest { dur } = &mut q[bar - 1] {
                *dur += ORCH_GATE - ORCH_GATE_CHOP;
            }
            q.remove(bar);
            s.clips.insert(name.clone(), c);
            pl.clip = name;
        }
        if pl.at.beat >= 5.0 {
            (pl.at.bar, pl.at.beat) = (pl.at.bar + 1, pl.at.beat - 4.0);
        }
        gate.clips.push(pl);
    }
    s.tracks.push(gate);
    let layers: Vec<String> = std::iter::once("orch")
        .chain(ORCH_LAYERS.iter().map(|(l, ..)| l.track))
        .filter(|t| *t != "orch_low")
        .map(String::from)
        .collect();
    let (bus, bus_vol) = ORCH_BUS;
    s.buses.push(crate::score::Bus {
        name: bus.into(),
        volume: bus_vol,
        pan: 0.0,
        fx: bus_fx,
        from: layers.clone(),
        sends: vec![],
        clips: vec![],
    });
    // 残響: 短めのプレート風 (送りだけを鳴らす)。低い所は濁るので 300 Hz より下は入れず、低域の層も送らない。
    // 打の ORCH_GATE 拍後に duck で落とす (ゲートの代わり。戻りは残響が消えてから)
    let (verb, amount) = ORCH_VERB;
    s.buses.push(crate::score::Bus {
        name: verb.into(),
        volume: 1.0,
        pan: 0.0,
        fx: vec![
            fx!(Reverb {
                size: 0.55,
                damp: 0.35,
                mix: 1.0,
                dry: 0.0,
                lowcut: 300.0
            }),
            crate::compose::sound::duck("orch_gate", 1.0, 2.0),
        ],
        from: vec![],
        sends: layers
            .iter()
            .map(|t| crate::score::Send {
                track: t.clone(),
                amount,
            })
            .collect(),
        clips: vec![],
    });
}

/// 合いの手の音 (`Hooks::orch`)
fn orch(b: &mut Builder) {
    // オーケストラヒット: 和音を 2 オクターブ半に重ねて 1 発 (follow: chord)。古い 8 bit サンプラーの粗さを crush で
    // 足し (8 bit・2 サンプルのホールド = 24 kHz 相当を半分混ぜる)、その後のローパスで 4 kHz より上の量化ノイズを抑える。
    // 共通の音色なので他のジャンルでも同じチェーンで使える
    b.track(
        "orch",
        synth(Some(Preset::OrchHit), |s| {
            (s.attack, s.noise, s.noise_decay, s.env2.decay) = (0.003, 0.2, 0.018, 0.035);
            // 余韻: 減衰・リリースを共通の音色 (0.3 / 0.08 秒) より 0.15 秒長く (層も同じだけ伸ばす)
            (s.decay, s.release) = (0.3 + ORCH_TAIL, 0.08 + ORCH_TAIL);
            let f = &mut s.filter;
            (f.cutoff, f.env, f.attack, f.decay) = (1200.0, 2.0, 0.002, 0.11);
            for m in &mut s.mods {
                if m.dst == ModDst::Pitch {
                    m.depth = 0.3;
                }
            }
        }),
        // 旧 euro_orch_hit (0.1) と 1 発の RMS を揃える (低域が増え、減衰が速くなった分)
        0.14,
        0.0,
        vec![
            fx!(Crush {
                bits: 10.0,
                downsample: 2.0,
                mix: 0.35
            }),
            // 400〜800 Hz を少し削ってこもりを取る (層にも写る。低域・高域の層は替える)
            fx!(Eq {
                hp: 70.0,
                mid: -2.0,
                mid_freq: 600.0,
                mid2: 2.5,
                mid2_freq: 2800.0,
                lp: 7000.0
            }),
            sidechain(3.0, 4.0, 2.0, 100.0),
            tail(0.75, 0.12),
        ],
        (Follow::Chord, 0),
    );
}

/// サビ (歌メロ相当)。シンセリードがユニゾンで重なる前提で、リフのように 8 分と 16 分で刻む (docs/melody.md 6.7):
/// 8 分の連打に 16 分の対と 3+3+2 の食いを混ぜる。モチーフ内の区切りは 1 拍前後の音と短い休符で息継ぎし、
/// 2 拍以上伸ばすのはフレーズ末 (4・8 小節目の終止) だけ (`ends`)
pub static EURO_SABI: Style = Style {
    cells: &[
        "x-xx-xx-x-x-x-x-",
        "x-x-x-x-x-xx-x-.",
        "x-x-x-x---x-x-x-",
        "x-x---x-x-x-x-x-",
        "x-x-x-x-x-xx-xx-",
        "xx-xx-x-x-x-x-x-",
    ],
    tails: &["x-xx-xx-x-x-x---", "x-x-x-xx-x-x-x-.", "x-x-x-xx-----..."],
    ends: &["x-xx-xx-x-------", "x-x-xx-x--------", "x-x-x-x-x-------"],
    notes: (7, 11),
    strong: &[0, 4, 8, 12],
    max_leap: 5,
    lo: -3,
    hi: 6,
    p_app: 0.2,
    p_skip: 0.25,
    // 同音の連打 (刻み) を語法として使う。仕上げ (tidy) でコードトーンへ寄せた音が続くことがあるので、
    // 生成時の連続は 2 音まで (曲全体の同音連続の上限 4 を守る)
    p_repeat: 0.3,
    max_run: 2,
    mutate: 0.2,
    bars: 2,
    pickup: 0.85,
    pickup_unit: 2,
    // サビ頭の 1〜2 拍前から 8 分 2〜4 音で入る (docs/genres.md 4.6)。3 拍の長い弱起は、転調の前で新しいキーの
    // 構成音へ寄せたときに同じ高さの連打が 5 音以上になるので使わない
    pickup_lens: &[(4, 0.35), (6, 0.4), (8, 0.25)],
    pickup_mid: 0.5,
    contours: &[Contour::Arch],
    climax: (0.7, 0.9),
    forms: &[&[Same, Tail, Same, Tail], &[Same, Seq, Same, Tail]],
    figures: &[
        (Figure::Repeat, 0.4),
        (Figure::Line, 0.35),
        (Figure::Arp, 0.25),
    ],
    p_oct: 0.15,
    leap_long: 0.4,
    step: 0.8,
    motions: &[
        (melody::Motion::Chord, 0.45),
        (melody::Motion::Guide, 0.2),
        (melody::Motion::Penta, 0.2),
        (melody::Motion::Tension, 0.15),
    ],
    motion: melody::Motion::Chord,
};
