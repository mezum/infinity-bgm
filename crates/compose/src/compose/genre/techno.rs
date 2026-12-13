//! ジャンル techno の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, IntroKind, KEEP, KickTune, Lift, Mo, Motion,
    OFF2, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    lead_layers,
};
use crate::score::Scale::{self, *};
use crate::synth::DrumKind;
use crate::synth::DrumKit;

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("techno"),
    label: "Techno",
    aliases: &[],
    genre: Genre::Techno,
    seed_salt: 6,
    bpm: (124.0, 132.0),
    family: Family::Dance,
    // 短調系が基本 (docs/genres.md「テクノ」)。フリギアは暗すぎるので 1 割、ミクソリディアで少し明るい曲も
    scales: &[
        (Scale::Minor, 0.5),
        (Scale::Dorian, 0.3),
        (Scale::Phrygian, 0.1),
        (Scale::Mixolydian, 0.1),
    ],
    // 長調系はミクソリディアと長調まで (リディアの浮遊感は合わない)
    mood_scales: &[Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.21,
    themes: &[],
    feel_energy: 0.0,
    hook_style: &crate::compose::sound::techno::TECHNO,
    form: FormDef {
        // DJ 向けにイントロを長めに (16 小節が多い)
        intro: (0.1, 0.4, 0.5),
        gap: 0.2,
        gap_fills: &[
            (GapFill::Kick, 0.3),
            (GapFill::Snare, 0.3),
            (GapFill::Swell, 0.4),
        ],
        long_swell: false,
        dance: Some(DanceForm {
            // サビ頭は無し (ドロップは「戻ってくる」もの)。長い溜めと山 2〜3 つ
            arcs: &[
                (Arc::Two, 0.35),
                (Arc::Three, 0.25),
                (Arc::Rising, 0.15),
                (Arc::Epic, 0.25),
            ],
            verse16: 0.7,
            // ビルドが長い (16 小節を多めに)
            build16: 0.4,
            fake: 0.05,
            double: 0.3,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            break32: false,
            // ブリッジ (歌メロのハーフタイム) を使わない
            epic_bridge: false,
            quiet: 0.1,
            // ブレイクは短め、グルーヴのまま谷にすることも多い。ハーフタイムのブリッジ (歌メロ) は使わない
            valleys: &[
                (Valley::Br8, 0.4),
                (Valley::Br16, 0.15),
                (Valley::Groove8, 0.25),
                (Valley::Groove16, 0.1),
                (Valley::FakeBuild, 0.1),
            ],
        }),
        // テクノ・サイケデリックトランス: フィルタを開いていく入りとドラムから積む入りが多い (レイヤーの出入りとフィルタで展開する)
        intros: &[
            (IntroKind::Standard, 0.2),
            (IntroKind::DrumsFirst, 0.35),
            (IntroKind::FilterOpen, 0.35),
            (IntroKind::Teaser, 0.1),
        ],
        outros: &[
            (OutroKind::Strip, 0.25),
            (OutroKind::FilterClose, 0.3),
            (OutroKind::BeatOnly, 0.3),
            (OutroKind::Motif, 0.15),
        ],
    },
    rhythm: RhythmDef {
        // テクノ: 裏打ち・ローリング (16 分の裏)、時々アシッド
        bass: &[
            "bass_off",
            "bass_techno",
            "bass_techno",
            "bass_roll",
            "bass_acid",
            "bass_acid",
            "bass_off16",
        ],
        sparse: &["bass_techno", "bass_off", "bass_off16"],
        dense: ("bass_techno", "bass_acid"),
        // テクノはベースの動きを少なく (反復が主体)
        fill: 0.3,
        // テクノ・サイケデリックトランスは 4 つ打ちを崩さない (リズムの変化は控えめ)
        accent_scale: 0.5,
        accents: &[("stop", 0.5), ("332", 0.3), ("8th", 0.2)],
        drums: Some([HAT16, HAT8, CLAP, OFF2, KEEP]),
        setup_bass: "bass_off",
        chords: &["tstab_dub", "tstab_off", "tstab_332"],
        arp: &["arp_pedal", "arp_techno", "arp_oct"],
        perc: &["perc_techno", "ride_eighths", "perc_psy"],
        // 16 分の裏のローリング (4 分間隔にならない)
        intro_bass: &[("bass_off", 0.4), ("bass_off16", 0.3), ("bass_techno", 0.3)],
    },
    harmony: HarmonyDef {
        // テクノ・サイケデリックトランスは各和音 2 小節以上の停滞が型なので変えない
        hook_shapes: &[],
        // テクノはサビの素材に彩りを入れない (plan の n_hook が 0)。ビルドの素材 (rising でしか使わない) 用
        colors: &[("dorian IV", 0.5), ("borrowed iv", 0.5)],
        // テクノはスタブ・アルペジオをスケール内の音だけにするので減和音を入れない
        dim: 0.0,
        sus: 0.35,
        // テクノ: ドロップの頭まで和音を動かさない (ペダル・1 和音) か、ドロップのループを引き継ぐ
        builds: &[
            // 属音のペダル (dominant pedal) は短調で長三和音の V になりスケール外の音が出るので使わない
            ("tonic pedal", 0.26),
            ("hold", 0.24),
            ("drop loop", 0.2),
            ("subdominant hold", 0.15),
            ("short loop", 0.15),
        ],
        inversion: None,
        // 借用和音を入れない (和音の停滞と、シーケンスをスケール内の音だけにする)
        hook_colors: 0.0,
        // 転調しない (同じキーの反復とフィルタの開閉で展開する)
        lift: Lift::Never,
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: true,
    },
    progs: ProgDef {
        minor: &[
            ("1 | 1 | 6 | 6", "1 | 1 | 4 | 4"),
            ("1 | 1 | 7 | 7", "1 | 1 | 7 | 7"),
            ("1 | 1 | 1 | 1", "6 | 6 | 7 | 7"),
            ("1 | 1 | 4 | 4", "1 | 1 | 4 | 4"),
            ("1 | 1 | 6 | 6", "7 | 7 | 1 | 1"),
        ],
        major: &[
            ("1 | 1 | 4 | 4", "1 | 1 | 4 | 4"),
            ("1 | 1 | 7 | 7", "1 | 1 | 4 | 4"),
            ("1 | 1 | 6 | 6", "4 | 4 | 1 | 1"),
        ],
        // テクノ: 1〜2 和音の停滞 (各和音 2 小節以上)。頭は主和音、答えの最後はドロップの頭 (主和音) へ自然に入る和音
        phrygian: Some(&[
            ("1 | 1 | 2 | 2", "1 | 1 | 2 | 1"),
            ("1 | 1 | 1 | 1", "2 | 2 | 1 | 1"),
            ("1 | 1 | 7 | 7", "1 | 1 | 2 | 2"),
        ]),
        // ミクソリディアも長調系の表
        mixolydian: Some(&[
            ("1 | 1 | 4 | 4", "1 | 1 | 4 | 4"),
            ("1 | 1 | 7 | 7", "1 | 1 | 4 | 4"),
            ("1 | 1 | 6 | 6", "4 | 4 | 1 | 1"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Techno,
        // テクノも主音に合わせる (ランブルが同じ高さで鳴る)
        kick_tune: KickTune::Root(31.35),
        chimes: (8, 14.0, -9.0, 1.0, 0.35),
        // 8 分のライド / 低いリム / 短い低いタム
        percs: [
            Perc {
                kind: DrumKind::Ride,
                kit: true,
                decay: Some(0.7),
                tone: Some(0.45),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-4.0),
                tone: Some(0.3),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-5.0),
                decay: Some(0.35),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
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
            pad_textures: &[Tex::Clean, Tex::Warm, Tex::Dark],
            textures: &[Tex::Clean, Tex::Warm, Tex::Crush, Tex::Dark],
        },
        lead_layers: Some(&lead_layers::TECHNO),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.45,
            hat_vol: 0.16,
            hat_lp: 9000.0,
            ohat_vol: 0.17,
            notch: true,
        },
        swing: None,
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: true,
        fall: false,
        bridge_arp: false,
        break_hat: true,
        build_lead: false,
        verse_tease: Tease::None,
        climax_shaker: true,
    },
    transition: TransitionDef {
        orch_fill: 0.5,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.6,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.4, 0.0),
        downlift: false,
        chimes: (0.2, 0.3),
    },
};
