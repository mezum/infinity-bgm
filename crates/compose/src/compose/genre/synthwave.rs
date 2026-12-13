//! ジャンル synthwave の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arc, ArrangeDef, BACK, Backbeat, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HarmonyDef, IntroKind, KEEP, KickTune, Lift, Mo, OFF2,
    OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley, lead_layers,
};
use crate::score::Scale::{self, *};
use crate::synth::DrumKind;
use crate::synth::DrumKit;

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("synthwave"),
    label: "Synthwave",
    aliases: &["outrun", "retrowave"],
    genre: Genre::Synthwave,
    seed_salt: 9,
    // 本来 80〜118 (Wikipedia・Mode Audio)。DJ で繋ぐため速めの帯に。上端 115〜116 は
    // ディープハウス (118〜) と OVERLAP_STEP 以内で重なる (docs/genres.md「シンセウェーブ」)
    bpm: (104.0, 116.0),
    family: Family::Dance,
    // 短調の哀愁が主。長調 (シンセポップ寄り) と bVII のミクソリディアも
    scales: &[
        (Scale::Minor, 0.55),
        (Scale::Major, 0.3),
        (Scale::Mixolydian, 0.15),
    ],
    // リディアは使わない。暗い側は短調まで (フリギアの不穏さは合わない)
    mood_scales: &[Major, Mixolydian, Dorian, Minor],
    master_volume: 1.0,
    // 80 年代の懐かしさ (レトロ)・夜の都会・ネオン・時間
    themes: &[
        ("retro", 3.0),
        ("city", 1.5),
        ("cyber", 1.0),
        ("time", 1.0),
        ("race", 0.4),
    ],
    // 中くらいのテンポで流す曲 (勢いは少し低め)
    feel_energy: -0.3,
    hook_style: &crate::compose::sound::synthwave::SYNTHWAVE,
    form: FormDef {
        // 遅いので 16 小節のイントロは少なめ (8 小節で約 17 秒)
        intro: (0.25, 0.6, 0.15),
        gap: 0.25,
        // ゲートリバーブのスネア / タムで埋める (Snare のフィル)
        gap_fills: &[
            (GapFill::Snare, 0.45),
            (GapFill::Kick, 0.2),
            (GapFill::Swell, 0.35),
        ],
        // 16 分のリバースシンバルは吸い込みに聞こえないので半拍以上に (他のジャンルの譜面を変えないためシンセウェーブだけ)
        long_swell: true,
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
    },
    rhythm: RhythmDef {
        // シンセウェーブ: 16 分の同音連打が主。8 分のオクターブ交互も
        bass: &[
            "bass_sw16",
            "bass_sw16",
            "bass_sw16",
            "bass_oct",
            "bass_oct16",
        ],
        // シンセウェーブのヴァース: 8 分の連打 / 8 分のオクターブ
        sparse: &["bass_sw8", "bass_sw8", "bass_oct"],
        dense: ("bass_oct16", "bass_sw16"),
        fill: 0.4,
        accent_scale: 1.0,
        // シンセウェーブ: 後半抜き・8 分 (タムのフィルと重ねる)
        accents: &[("stop", 0.4), ("8th", 0.35), ("332", 0.25)],
        // 2・4 拍だけのゲートのスネアが型 (`synthwave_sound`)。16 分は 2 小節周期のフリック付き
        // (`synthwave::verse_beat` の `sw_hat`) が型なので、8 分 + 16 分の型を 1/3 だけ
        drums: Some([&["sw_hat", "sw_hat", "sw_hat_8_16"], HAT8, BACK, OFF2, KEEP]),
        setup_bass: "bass_sw16",
        // シンセウェーブ: ブラス / ポリシンセのスタブ、4 音の上行 / 8 分のアルペジオ、2・4 拍のタンバリン
        chords: &["swstab_push", "swstab_eight", "brass"],
        arp: &["arp_up", "arp_up", "arp_sw8"],
        perc: &["perc_sw", "perc_sw2"],
        intro_bass: &[
            ("bass_off", 0.5),
            ("bass_off16", 0.3),
            ("bass_gallop16", 0.2),
        ],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.5), ("slow", 0.25), ("push", 0.25)],
        // シンセウェーブ: 借用の bVI–bVII (80 年代の映画・ポップの明るい陰り) が主
        colors: &[
            ("borrowed bVI-bVII", 0.45),
            ("borrowed iv", 0.25),
            ("secondary dominant", 0.3),
        ],
        dim: 0.08,
        sus: 0.35,
        // シンセウェーブ: プリコーラスらしく上がる・下がる進行が主 (歌もの風)。ドロップのループの引き継ぎも
        builds: &[
            ("rising", 0.3),
            ("drop loop", 0.2),
            ("descending", 0.15),
            ("subdominant hold", 0.15),
            ("contrast", 0.1),
            ("hold", 0.1),
        ],
        inversion: None,
        hook_colors: 0.4,
        // 最後のサビで上げる (80 年代のポップの転調)
        lift: Lift::Chance(0.25),
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.15,
        diatonic: false,
    },
    progs: ProgDef {
        // シンセウェーブ: 短調の i–bVII–bVI–bVII・アンダルシア終止 (i–VII–VI–V)、長調の I–V–vi–IV・50 年代進行 (I–vi–IV–V)
        minor: &[
            ("1 | 7 | 6 | 7", "1 | 7 | 6 7 | 1"),
            ("1 | 7 | 6 | 5(maj)", "1 | 7 | 6 5(maj) | 1"),
            ("6 | 7 | 1 | 3", "6 | 7 | 4 | 1"),
            ("1 | 3 | 7 | 6", "1 | 3 | 7 6 | 1"),
            ("1 | 6 | 1 | 7", "1 | 6 | 4 7 | 1"),
        ],
        major: &[
            ("1 | 5 | 6 | 4", "1 | 5 | 4 | 1"),
            ("1 | 6 | 4 | 5", "1 | 6 | 4 5 | 1"),
            ("1 | 4 | 6 | 5", "1 | 4 | 5 | 1"),
            ("4 | 1 | 5 | 5", "4 | 1 | 5 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Retro,
        kick_tune: KickTune::Pick(&[-1.0, 0.0, 0.0, 1.0]),
        chimes: (12, 20.0, -5.0, 1.0, 0.3),
        // タンバリン風 (金属音の多いハットを長めに)
        percs: [
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(1.6),
                tone: Some(0.8),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(1.6),
                tone: Some(0.8),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(1.6),
                tone: Some(0.8),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            // 主旋律はジャンルで組んだまま (揺れ物を足すと伴奏との差が減った: techno seed 2 のドロップで 2 dB を割った。
            // ユーロビートはフェイザーをコーラスに替えるとサビの頭 − 胴が 3.5 dB を割った: seed 2)
            lead_motions: &[Mo::Keep],
            // パッド・コードのコーラスはジャンルの型
            pad_motions: &[Mo::Keep],
            chord_motions: &[Mo::Keep],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm, Tex::Dark],
        },
        lead_layers: Some(&lead_layers::SYNTHWAVE),
        expression: 0.5,
        filter_lfo: false,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::GatedSnare,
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
