//! ジャンル dubstep の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arc, ArrangeDef, Backbeat, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill, Genre,
    GenreDef, GenreId, HarmonyDef, IntroKind, KickTune, Lift, Mo, Motion, OutroKind, Perc, ProgDef,
    RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley, lead_layers,
};
use crate::score::Scale::{self, *};
use crate::synth::DrumKind;
use crate::synth::DrumKit;

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("dubstep"),
    label: "Dubstep",
    aliases: &[],
    genre: Genre::Dubstep,
    seed_salt: 8,
    // 140 前後 (ハーフタイムで 70 に聞こえる)。トランスと重なり、重ねる繋ぎの相手になる
    bpm: (136.0, 144.0),
    family: Family::Dance,
    // メロディック寄り: 短調が主。長調の曲も 3 割 (docs/genres.md「ダブステップ」)
    scales: &[
        (Scale::Minor, 0.6),
        (Scale::Dorian, 0.1),
        (Scale::Major, 0.3),
    ],
    // リディアの浮遊感を使わない (暗い側はフリギアまで)
    mood_scales: &[Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.0,
    themes: &[],
    feel_energy: 0.0,
    hook_style: &crate::compose::sound::dubstep::DUB,
    form: FormDef {
        // 重ねる繋ぎに使えるよう、イントロは 8 小節が主
        intro: (0.2, 0.55, 0.25),
        gap: 0.25,
        gap_fills: &[
            (GapFill::Snare, 0.45),
            (GapFill::Kick, 0.2),
            (GapFill::Swell, 0.35),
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
            // 元からハーフタイムで、以前のハーフタイムのドロップの乱数を引いていなかった
            half_draw: false,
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
        // ダブステップ: 元からハーフタイムなので、他ジャンル用のハーフタイムの終わり方は使わない
        outros: &[
            (OutroKind::Strip, 0.25),
            (OutroKind::FilterClose, 0.25),
            (OutroKind::BeatOnly, 0.2),
            (OutroKind::Motif, 0.15),
            (OutroKind::Ambient, 0.15),
        ],
    },
    rhythm: RhythmDef {
        // ダブステップ: ウォブルの長い音 (打ち直しの位置とオクターブの跳躍で 3 種)
        bass: &["bass_wob", "bass_wob", "bass_wob_gap", "bass_wob_oct"],
        // ダブステップのヴァース: 呼びかけと応答のウォブル (遅いレートで浅く。dubstep::wobble)
        sparse: &["dub_wob_call", "dub_wob_call2"],
        dense: ("bass_wob_gap", "bass_wob_oct"),
        // ダブステップのウォブルには 4 小節目の終わりを空けた版が無い (アプローチノートは付けない)
        fill: 0.0,
        // ダブステップ: ハーフタイムの中のフィル (dubstep::half_time は変えた小節をそのまま残す)
        accent_scale: 0.8,
        accents: &[("stop", 0.35), ("332", 0.35), ("half332", 0.3)],
        // ハーフタイム・ジャングルの要素を曲ごとに選ぶ (`dubstep::half_time`・`jungle`)
        drums: None,
        setup_bass: "bass_sus",
        // ダブステップ: まばらなコード (1 拍目 / 1 拍目と 2 拍目の裏 / 裏拍のスカンク)、リムの裏打ち / 3 連。
        // アルペジオは使わない
        chords: &["dchord_one", "dchord_push", "dchord_skank"],
        arp: &[""],
        perc: &["perc_dub", "perc_dub_trip"],
        // イントロはジャンルの追加時のまま (ハーフタイムのビートの上の 8 分裏)
        intro_bass: &[("bass_off", 1.0)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("slow", 0.4)],
        // ダブステップ (メロディック寄り): 借用の bVI–bVII と iv の陰り。属和音の副次和音は少なめ
        colors: &[
            ("borrowed bVI-bVII", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        dim: 0.08,
        sus: 0.35,
        // ダブステップ: ビルドはドロップのループを引き継ぐか、ペダル・1 和音で溜める (ドロップの頭で解放)
        builds: &[
            ("rising", 0.15),
            ("drop loop", 0.25),
            ("tonic pedal", 0.15),
            ("hold", 0.15),
            ("short loop", 0.1),
            ("subdominant hold", 0.1),
            ("descending", 0.1),
        ],
        inversion: None,
        hook_colors: 0.4,
        // 転調しない (ウォブルとサブのベースの高さを曲の間で変えない)
        lift: Lift::Never,
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: false,
    },
    progs: ProgDef {
        // ダブステップ (メロディック寄り): 1 小節ずつの 4 和音の循環 (i–VI–iv–VII など)。ウォブルベースが根音を追う
        minor: &[
            ("1 | 6 | 4 | 7", "1 | 6 | 7 | 7"),
            ("6 | 4 | 1 | 7", "6 | 4 | 7 | 1"),
            ("1 | 4 | 6 | 7", "1 | 4 | 7 | 1"),
            ("6 | 1 | 4 | 1", "6 | 1 | 7 | 1"),
            ("4 | 6 | 1 | 7", "4 | 6 | 7 | 1"),
        ],
        major: &[
            ("4 | 6 | 1 | 5", "4 | 6 | 5 | 1"),
            ("6 | 5 | 4 | 4", "6 | 5 | 4 5 | 1"),
            ("4 | 1 | 6 | 5", "4 | 1 | 5 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Dub,
        // ダブステップ: キットのキックの終点 46 Hz (≒ MIDI 29.9) から主音へ (サブベースと同じ高さで鳴る)
        kick_tune: KickTune::Root(29.9),
        chimes: (10, 18.0, -6.0, 1.0, 0.3),
        // 乾いたリム / 低いタム
        percs: [
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-3.0),
                tone: Some(0.3),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-3.0),
                tone: Some(0.3),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(2.0),
                decay: Some(0.5),
                tone: Some(0.2),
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
            // ダブのディレイ (コードのオートメーション) はジャンルの型
            chord_echoes: &[Echo::Keep],
            pad_textures: &[Tex::Clean, Tex::Warm, Tex::Dark],
            textures: &[Tex::Clean, Tex::Warm, Tex::Crush, Tex::Dark],
        },
        lead_layers: Some(&lead_layers::DUB),
        expression: 1.0,
        filter_lfo: true,
        // ウォブルのベースはオートメーションで動かす
        steady: &["bass"],
        drum_mix: DrumMix {
            kick: 0.6,
            backbeat: Backbeat::DubSnare,
            hat_tone: 0.45,
            hat_vol: 0.16,
            hat_lp: 11000.0,
            ohat_vol: 0.12,
            notch: false,
        },
        swing: None,
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: false,
        fall: false,
        bridge_arp: false,
        break_hat: false,
        build_lead: false,
        verse_tease: Tease::None,
        climax_shaker: false,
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
