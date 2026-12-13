//! ジャンル deephouse の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, IntroKind, Inversion, KEEP, KickTune, Lift,
    Mo, Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef,
    Valley, lead_layers,
};
use crate::score::Scale::{self, *};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::Preset;

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("deephouse"),
    label: "Deep House",
    aliases: &["deep-house"],
    genre: Genre::DeepHouse,
    seed_salt: 7,
    bpm: (118.0, 125.0),
    family: Family::Dance,
    // 短調・ドリアの m7 の響きが主 (docs/genres.md「ディープハウス」)
    scales: &[
        (Scale::Minor, 0.4),
        (Scale::Dorian, 0.4),
        (Scale::Major, 0.2),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 1.15,
    // 夜の都会・くつろぎ・時間 (深夜のクラブ・ラウンジ)
    themes: &[("city", 2.5), ("cozy", 2.0), ("time", 2.0), ("nature", 1.0)],
    // 落ち着いた曲 (勢いは低め)
    feel_energy: -0.8,
    hook_style: &crate::compose::sound::deephouse::DEEP,
    form: FormDef {
        // DJ 向けにイントロを長めに (ミックスの間に溶け込ませる)
        intro: (0.1, 0.5, 0.4),
        gap: 0.25,
        gap_fills: &[
            (GapFill::Snare, 0.35),
            (GapFill::Kick, 0.35),
            (GapFill::Swell, 0.3),
        ],
        long_swell: false,
        dance: Some(DanceForm {
            // グルーヴを長く保つ。サビ頭・長い溜めは少なく、山 2 つが主
            arcs: &[
                (Arc::Two, 0.45),
                (Arc::Three, 0.2),
                (Arc::Early, 0.1),
                (Arc::Rising, 0.15),
                (Arc::Epic, 0.1),
            ],
            verse16: 0.7,
            build16: 0.1,
            fake: 0.05,
            double: 0.15,
            // 最後の山の後の余韻: グルーヴに戻してからアウトロ
            tail_verse: 0.2,
            outro16: 0.6,
            half_draw: true,
            break32: false,
            epic_bridge: true,
            quiet: 0.25,
            valleys: &[
                (Valley::Br8, 0.3),
                (Valley::Br16, 0.15),
                (Valley::Groove8, 0.15),
                (Valley::Groove16, 0.1),
                (Valley::Bridge8, 0.15),
                (Valley::FakeBuild, 0.05),
            ],
        }),
        intros: &[
            (IntroKind::Standard, 0.3),
            (IntroKind::DrumsFirst, 0.25),
            (IntroKind::FilterOpen, 0.25),
            (IntroKind::Teaser, 0.2),
        ],
        outros: &[
            (OutroKind::Strip, 0.2),
            (OutroKind::BeatOnly, 0.25),
            (OutroKind::FilterClose, 0.25),
            (OutroKind::Motif, 0.15),
            (OutroKind::Ambient, 0.15),
        ],
    },
    rhythm: RhythmDef {
        // ディープハウス: キックの間のサブ寄りのベースが主。3 割はテックハウス寄りのローリング
        bass: &[
            "bass_deep",
            "bass_deep",
            "bass_off",
            "bass_funk",
            "bass_tech",
            "bass_tech",
            "bass_off16",
        ],
        sparse: &["bass_off", "bass_deep", "bass_off16"],
        dense: ("bass_tech", "bass_deep"),
        fill: 0.5,
        // ディープハウスは 4 つ打ちを崩さない (リズムの変化は控えめ)
        accent_scale: 0.5,
        accents: &[("half332", 0.4), ("stop", 0.35), ("332", 0.25)],
        drums: Some([HAT16, HAT8, CLAP, OFF, KEEP]),
        setup_bass: "bass_off",
        // ディープハウス: 9 度を積んだスタブ (裏・付点 8 分・頭の手前の 16 分)。アルペジオは使わない
        chords: &["dstab_off", "dstab_dot", "dstab_push"],
        arp: &[""],
        perc: &["perc_deep", "perc_house"],
        intro_bass: &[
            ("bass_off", 0.5),
            ("bass_off16", 0.3),
            ("bass_gallop16", 0.2),
        ],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.7), ("slow", 0.3)],
        // ディープハウス: 短調系のサブドミナント (ドリアの IV・借用の iv) の色が主。属和音の副次和音は少なめ
        colors: &[
            ("dorian IV", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        dim: 0.1,
        sus: 0.35,
        // ディープハウス: ヴァンプを崩さない (ドロップのループ・1 和音・IV に留まる) が主
        builds: &[
            ("drop loop", 0.25),
            ("hold", 0.15),
            ("subdominant hold", 0.2),
            ("short loop", 0.15),
            ("tonic pedal", 0.1),
            ("fifths", 0.1),
            ("rising", 0.05),
        ],
        inversion: Some(Inversion {
            p: 0.3,
            cap: 2,
            only: &[],
            skip: &[],
        }),
        hook_colors: 0.4,
        // 転調しない (同じキーの反復とフィルタの開閉で展開する)
        lift: Lift::Never,
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: false,
    },
    progs: ProgDef {
        // ディープハウス: 4 和音 (9 度を積む) の 2 小節ずつのヴァンプ (i7–iv7、i7–VII7、ii7–V7–Imaj7–vi7)。
        // 9 度が根音の半音上 (短 9 度) になる和音 (長調の iii・短調の ii と v) は使わない (スタブの 9 度が濁る)
        minor: &[
            ("1(7) | 1(7) | 4(7) | 4(7)", "1(7) | 1(7) | 4(7) | 4(7)"),
            ("1(7) | 1(7) | 7(7) | 7(7)", "1(7) | 1(7) | 6(7) | 6(7)"),
            ("1(7) | 4(7) | 1(7) | 4(7)", "6(7) | 7(7) | 1(7) | 1(7)"),
            ("1(7) | 1(7) | 6(7) | 7(7)", "1(7) | 1(7) | 4(7) | 4(7)"),
            // i7–IIImaj7–iv7 (上がっていくヴァンプ)
            ("1(7) | 3(7) | 4(7) | 4(7)", "1(7) | 3(7) | 6(7) | 7(7)"),
        ],
        major: &[
            ("2(7) | 5(7) | 1(7) | 6(7)", "2(7) | 5(7) | 1(7) | 1(7)"),
            ("1(7) | 1(7) | 4(7) | 4(7)", "1(7) | 1(7) | 4(7) | 4(7)"),
            ("1(7) | 6(7) | 2(7) | 5(7)", "1(7) | 6(7) | 4(7) | 1(7)"),
            // Imaj7–ii7 の 2 コードのヴァンプ
            ("1(7) | 1(7) | 2(7) | 2(7)", "1(7) | 1(7) | 4(7) | 4(7)"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Deep,
        // ディープハウスは少し低め (丸く深い)
        kick_tune: KickTune::Pick(&[-2.0, -1.0, -1.0, 0.0]),
        chimes: (9, 16.0, -8.0, 1.1, 0.3),
        // 柔らかいリム / コンガ / クラベス風の高いリム
        percs: [
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-2.0),
                tone: Some(0.35),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(3.0),
                decay: Some(0.8),
                tone: Some(0.2),
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(5.0),
                decay: Some(1.3),
                tone: Some(0.15),
                ..Perc::NONE
            },
        ],
        lead_db: &[
            (Preset::DeepKeys, -8.8),
            (Preset::DeepStab, -9.0),
            (Preset::FmBell, -7.3),
            (Preset::Rhodes, -8.7),
            (Preset::Wurli, -10.7),
        ],
        chains: ChainDef {
            // 主旋律はジャンルで組んだまま (揺れ物を足すと伴奏との差が減った: techno seed 2 のドロップで 2 dB を割った。
            // ユーロビートはフェイザーをコーラスに替えるとサビの頭 − 胴が 3.5 dB を割った: seed 2)
            lead_motions: &[Mo::Keep],
            // パッドは揺れ物が広がりの元。フェイザー・フランジャーで曲の Side が下がった (techno・nu-disco の seed 2 で
            // -1.2〜-1.8 dB) ので、左右逆相のコーラスか今のまま
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[
                Mo::M(Motion::Chorus),
                Mo::M(Motion::Phaser),
                Mo::M(Motion::Flanger),
                Mo::M(Motion::Tremolo),
                Mo::Off,
            ],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm, Tex::Dark],
        },
        lead_layers: Some(&lead_layers::DEEP),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.45,
            hat_vol: 0.26,
            hat_lp: 11000.0,
            ohat_vol: 0.12,
            notch: false,
        },
        // ディープハウス: 強め (59.4 / 60.9 %)。ベース・パーカッション (リム・コンガ)・スタブにも同じグルーヴを掛ける
        swing: Some((&[38.0, 39.0], &["hat", "shaker", "perc", "bass", "chords"])),
    },
    arrange: ArrangeDef {
        house: true,
        build_arp: false,
        fall: false,
        bridge_arp: false,
        break_hat: true,
        build_lead: true,
        verse_tease: Tease::None,
        climax_shaker: false,
    },
    transition: TransitionDef {
        orch_fill: 0.5,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.7,
        rev_kick: 0.35,
        uplift: false,
        impact: (0.25, 0.0),
        downlift: true,
        chimes: (0.35, 0.45),
    },
};
