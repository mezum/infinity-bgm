//! ジャンル nudisco の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arc, ArrangeDef, BACK, Backbeat, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, IntroKind, Inversion, KEEP, KickTune, Lift,
    Mo, Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef,
    Valley, lead_layers,
};
use crate::score::Scale::{self, *};
use crate::synth::DrumKind;
use crate::synth::DrumKit;

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("nudisco"),
    label: "Nu-Disco",
    aliases: &["nu-disco", "disco"],
    genre: Genre::NuDisco,
    seed_salt: 10,
    // 本来 110〜124 (例は 115・121)。シンセウェーブとディープハウスの間を埋める帯にした。
    // 下端 112〜119 はシンセウェーブ、上端 115〜122 はディープハウス、117〜122 はハウスと OVERLAP_STEP 以内で重なる
    // (docs/genres.md「ニューディスコ」)
    bpm: (112.0, 122.0),
    family: Family::Dance,
    // 明るい長調が主 (長調系を半分以上)。ドリアの m7 の響き (ファンク) と短調も
    scales: &[
        (Scale::Major, 0.55),
        (Scale::Dorian, 0.3),
        (Scale::Minor, 0.15),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 1.15,
    // 夜の都会のダンスフロア (祝祭)・夜・くつろぎ
    themes: &[
        ("city", 2.5),
        ("festival", 2.0),
        ("time", 1.2),
        ("cozy", 0.8),
    ],
    feel_energy: 0.0,
    hook_style: &crate::compose::sound::nudisco::DISCO,
    form: FormDef {
        // DJ で繋ぐディスコ・ハウスなので 8 / 16 小節のイントロ (フィルタで開いていく入りが多い)
        intro: (0.15, 0.55, 0.3),
        gap: 0.25,
        gap_fills: &[
            (GapFill::Snare, 0.35),
            (GapFill::Kick, 0.35),
            (GapFill::Swell, 0.3),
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
            verse16: 0.7,
            build16: 0.1,
            fake: 0.05,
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
        // ニューディスコ: フィルタを開いていく入り (フレンチ・タッチ) が主
        intros: &[
            (IntroKind::Standard, 0.2),
            (IntroKind::DrumsFirst, 0.25),
            (IntroKind::FilterOpen, 0.45),
            (IntroKind::Teaser, 0.1),
        ],
        // テクノ: ビートを保って抜いていく (キメ・ハーフタイムで終わらない。DJ が次の曲を重ねやすい)
        // ニューディスコ: フィルタを閉じていく終わりが主 (4 つ打ちを保つ。キメ・ハーフタイムで終わらない)
        outros: &[
            (OutroKind::Strip, 0.2),
            (OutroKind::FilterClose, 0.35),
            (OutroKind::BeatOnly, 0.2),
            (OutroKind::Motif, 0.1),
            (OutroKind::Ambient, 0.15),
        ],
    },
    rhythm: RhythmDef {
        // ニューディスコ: オクターブを跳ねるベースが主 (8 分の交互・16 分のシンコペーション・スラップ風)、時々ファンク
        bass: &[
            "bass_oct",
            "bass_oct",
            "bass_disco",
            "bass_disco",
            "bass_disco_slap",
            "bass_funk",
        ],
        // ニューディスコのヴァース: 8 分のオクターブ / ファンク / 8 分裏
        sparse: &["bass_oct", "bass_oct", "bass_funk", "bass_off"],
        dense: ("bass_disco_slap", "bass_disco"),
        fill: 0.5,
        accent_scale: 1.0,
        accents: &[
            ("332", 0.3),
            ("8th", 0.3),
            ("stop", 0.25),
            ("half332", 0.15),
        ],
        // 2・4 拍だけのクラップが型 (`nudisco_sound`)
        drums: Some([HAT16, HAT8, BACK, OFF, KEEP]),
        setup_bass: "bass_oct",
        // ニューディスコ: クラビ / エレピの刻み (裏・16 分・9 度の押し)、ストリングスの駆け上がり、コンガ / タンバリン
        chords: &["nd_comp_off", "nd_comp_16", "nd9_push"],
        arp: &["fill_nd_run", "fill_nd_run32"],
        perc: &["perc_disco", "perc_disco2", "perc_house"],
        intro_bass: &[
            ("bass_off", 0.5),
            ("bass_off16", 0.3),
            ("bass_gallop16", 0.2),
        ],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("push", 0.4)],
        // ニューディスコ: セカンダリードミナント (ii–V の連鎖) とドリアの IV・借用の iv (ファンクの m7 の色)
        colors: &[
            ("secondary dominant", 0.4),
            ("dorian IV", 0.3),
            ("borrowed iv", 0.3),
        ],
        dim: 0.1,
        sus: 0.35,
        // ニューディスコ: ii–V の連鎖 (5 度圏)・ドロップのループ・上昇・下降・クリシェ。ビルドでも和音を動かす
        // (IV に留まる型は 16 小節のビルドでロングトーンが同じ音に張り付く)
        builds: &[
            ("fifths", 0.25),
            ("drop loop", 0.2),
            ("rising", 0.25),
            ("descending", 0.1),
            ("short loop", 0.1),
            ("cliche", 0.1),
        ],
        inversion: Some(Inversion {
            p: 0.3,
            cap: 2,
            only: &[],
            skip: &[],
        }),
        hook_colors: 0.4,
        // 最後のドロップで時々上げる (ディスコの転調)
        lift: Lift::Chance(0.15),
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.15,
        diatonic: false,
    },
    progs: ProgDef {
        // ニューディスコ: 7 度の和音を主にした 1 小節ずつの循環 (ii7–V–Imaj7、i7–iv のヴァンプ)。彩りの入る小節は
        // 三和音 (借用和音・副次和音に替えられる)。短調・ドリアでは vi (ドリアで減三和音) を使わない
        minor: &[
            ("1(7) | 4 | 1(7) | 4(7)", "1(7) | 4 | 7 | 1(7)"),
            ("1(7) | 7 | 4 | 7", "1(7) | 7 | 4 | 1(7)"),
            ("4(7) | 4 | 1(7) | 1(7)", "4(7) | 7 | 1(7) | 1(7)"),
            ("1(7) | 3 | 4 | 7", "1(7) | 3 | 4 7 | 1(7)"),
        ],
        major: &[
            ("2(7) | 5 | 1(7) | 6", "2(7) | 5 | 1(7) | 1(7)"),
            ("1(7) | 6 | 4 | 5", "1(7) | 6 | 4 5 | 1(7)"),
            ("4(7) | 3 | 2(7) | 1(7)", "4(7) | 3 | 2 5 | 1(7)"),
            ("1(7) | 4 | 1(7) | 4", "6(7) | 4 | 5 | 1(7)"),
            // Just the Two of Us 進行 / 丸サ進行の頭 (IVmaj7–III7–vi7。シティポップ・ファンク)。III7 は問いの 1 回だけにし、
            // 答えはダイアトニック (v7–I7 まで入れると非ダイアトニックの和音が増えすぎる)
            ("4(7) | 3(dom7) | 6(7) | 6(7)", "4(7) | 5 | 1(7) | 1(7)"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Disco,
        kick_tune: KickTune::Pick(&[-1.0, 0.0, 0.0, 1.0]),
        chimes: (11, 18.0, -4.0, 1.0, 0.3),
        // コンガ / タンバリン風 (金属音の多いハットを長めに) / カウベル
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(2.0),
                decay: Some(0.8),
                tone: Some(0.2),
            },
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(1.8),
                tone: Some(0.75),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Cowbell,
                tune: Some(-2.0),
                decay: Some(0.7),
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
            pad_textures: &[Tex::Clean, Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm, Tex::Dark],
        },
        lead_layers: Some(&lead_layers::DISCO),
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
        // ニューディスコ: 軽め (54.7 / 56.3 %)。16 分のハット・パーカッション・ギターのカッティング (ベースとキックは
        // ストレート)
        swing: Some((&[35.0, 36.0], &["hat", "perc", "gtr"])),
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
    },
    transition: TransitionDef {
        orch_fill: 0.6,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.6,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.4, 0.0),
        downlift: false,
        chimes: (0.35, 0.45),
    },
};
