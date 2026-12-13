//! ジャンル psytrance の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, IntroKind, KEEP, KickTune, Lift, Mo, Motion,
    OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    lead_layers,
};
use crate::score::Scale::{self, *};
use crate::synth::DrumKind;
use crate::synth::DrumKit;

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("psytrance"),
    label: "Psytrance",
    aliases: &["psy", "psy-trance"],
    genre: Genre::Psytrance,
    seed_salt: 11,
    // 本来 138〜148 (full-on は 140〜148)。配信向けにプログレッシブ寄り (136〜140) を中心にした帯。
    // トランス・ダブステップ・チップチューンと OVERLAP_STEP 以内で重なる (docs/genres.md「サイケデリックトランス」)
    bpm: (136.0, 145.0),
    family: Family::Dance,
    // 短調とフリギア (bII の不穏さ) が主。ゴアの明るい曲として長調も少し
    scales: &[
        (Scale::Minor, 0.5),
        (Scale::Phrygian, 0.35),
        (Scale::Major, 0.15),
    ],
    // 長調まで (リディアの浮遊感は合わない。docs/new_genres.md 7 の 8)
    mood_scales: &[Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.35,
    // 宇宙・幻想・自然 (ゴアの森と浜)・電脳
    themes: &[
        ("space", 2.5),
        ("fantasy", 1.8),
        ("nature", 1.5),
        ("cyber", 1.2),
    ],
    feel_energy: 0.0,
    hook_style: &crate::compose::sound::psytrance::PSY,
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
            // 長いブレイクとビルドの溜め (Epic) が多い。サビ頭は無し
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.2),
                (Arc::Rising, 0.15),
                (Arc::Epic, 0.35),
            ],
            verse16: 0.7,
            build16: 0.35,
            fake: 0.05,
            double: 0.3,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            // 長いブレイク (サイケデリックトランスも 30 秒〜1 分以上。Wikipedia) を 32 小節にする
            break32: true,
            // ブリッジ (歌メロのハーフタイム) を使わない
            epic_bridge: false,
            quiet: 0.1,
            // 長いブレイクが主 (16 / 32 小節)。ハーフタイムのブリッジ (歌メロ) は使わない
            valleys: &[
                (Valley::Br16, 0.45),
                (Valley::Br8, 0.15),
                (Valley::Br32, 0.15),
                (Valley::Groove16, 0.15),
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
        // サイケデリックトランス: KBBB と KBB (プログレッシブ寄り)、時々 8 分裏 (プログレッシブ・サイ)。どれもキックの拍を空ける
        bass: &[
            "bass_psy",
            "bass_psy",
            "bass_psy_prog",
            "bass_psy_prog",
            "bass_off",
        ],
        // サイケデリックトランスのヴァース: 8 分裏 / KBB / 裏の 16 分 2 つ
        sparse: &["bass_off", "bass_psy_prog", "bass_off16"],
        dense: ("bass_psy", "bass_psy_prog"),
        // サイケデリックトランスもベースの動きを少なく (1 和音の上の反復)
        fill: 0.3,
        // テクノ・サイケデリックトランスは 4 つ打ちを崩さない (リズムの変化は控えめ)
        accent_scale: 0.5,
        accents: &[("stop", 0.5), ("8th", 0.3), ("332", 0.2)],
        // ドロップのキックの間の 8 分裏のオープンハットが型 (Bonedo)。パーカッションは Kit で選ぶ
        drums: Some([HAT16, HAT8, CLAP, OFF, KEEP]),
        setup_bass: "bass_psy",
        // サイケデリックトランス: 16 分のシーケンス (主: アルペジオ・副: コードのトラック)、トライバルのパーカッション
        chords: &["psy_call", "psy_call2", "psy_gallop"],
        arp: &["psy_seq", "psy_seq2", "psy_seq3"],
        perc: &["perc_psy", "perc_psy2", "perc_techno"],
        intro_bass: &[
            ("bass_off", 0.5),
            ("bass_off16", 0.3),
            ("bass_gallop16", 0.2),
        ],
    },
    harmony: HarmonyDef {
        // テクノ・サイケデリックトランスは各和音 2 小節以上の停滞が型なので変えない
        hook_shapes: &[],
        // テクノはサビの素材に彩りを入れない (plan の n_hook が 0)。ビルドの素材 (rising でしか使わない) 用
        colors: &[("dorian IV", 0.5), ("borrowed iv", 0.5)],
        // テクノはスタブ・アルペジオをスケール内の音だけにするので減和音を入れない
        dim: 0.0,
        sus: 0.35,
        // サイケデリックトランス: 1 和音で溜める型が主。主題が 1 和音の持続なので、ドロップのループは少なめ
        // (引き継ぐと 1 和音のままで「hold」と同じ形になる)
        builds: &[
            ("tonic pedal", 0.3),
            ("subdominant hold", 0.1),
            ("short loop", 0.25),
            ("hold", 0.2),
            ("drop loop", 0.15),
        ],
        inversion: None,
        // 借用和音を入れない (和音の停滞と、シーケンスをスケール内の音だけにする)
        hook_colors: 0.0,
        lift: Lift::Never,
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: true,
    },
    progs: ProgDef {
        minor: &[
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
            ("1 | 1 | 6 | 6", "1 | 1 | 7 | 7"),
            ("1 | 1 | 7 | 7", "6 | 6 | 7 | 7"),
            ("1 | 1 | 1 | 1", "6 | 6 | 1 | 1"),
            ("1 | 1 | 4 | 4", "1 | 1 | 7 | 7"),
        ],
        major: &[
            ("1 | 1 | 1 | 1", "4 | 4 | 1 | 1"),
            ("1 | 1 | 6 | 6", "4 | 4 | 5 | 5"),
            ("1 | 1 | 4 | 4", "1 | 1 | 5 | 5"),
        ],
        // サイケデリックトランス: 1 和音の持続 (主和音のペダル) が主。動くときは bII (フリギア)・bVII・bVI へ 2 小節以上
        phrygian: Some(&[
            ("1 | 1 | 1 | 1", "1 | 1 | 2 | 1"),
            ("1 | 1 | 2 | 2", "1 | 1 | 2 | 1"),
            ("1 | 1 | 7 | 7", "1 | 1 | 2 | 2"),
            ("1 | 1 | 1 | 1", "6 | 6 | 2 | 2"),
        ]),
        // ミクソリディアも長調系の表
        mixolydian: Some(&[
            ("1 | 1 | 1 | 1", "4 | 4 | 1 | 1"),
            ("1 | 1 | 6 | 6", "4 | 4 | 5 | 5"),
            ("1 | 1 | 4 | 4", "1 | 1 | 5 | 5"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Psy,
        // サイケデリックトランス: キックとベースを同じキーに (キットのキックの終点 52 Hz ≒ MIDI 32.0 から主音へ最短で)
        kick_tune: KickTune::Root(32.0),
        chimes: (12, 22.0, -5.0, 1.0, 0.35),
        // トライバルのタム (中くらい) / 高いリム / 短い低いタム
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(5.0),
                decay: Some(0.5),
                tone: Some(0.25),
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(3.0),
                tone: Some(0.4),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-3.0),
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
        lead_layers: Some(&lead_layers::PSY),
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
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: true,
        fall: false,
        bridge_arp: false,
        break_hat: false,
        build_lead: true,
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
