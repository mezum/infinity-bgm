//! ジャンル j-core (J-core) の値 (登録簿の項目。docs/plugins.md 3.4)
//!
//! 172〜180 BPM の速い 4 つ打ち。音程のあるパートの主役は 4 オペレータ FM の音源プラグイン `fm4` で、エレピ・ベル・
//! FM ベース・ブラス・リードをこのファイルの関数 (`fm_*`) で作る (パッドとロングトーンだけ既存のシンセ)。
//! 構成はダンス系の文法で、ブレイクを明るいピアノの主題、ドロップをブラスの裏打ちのスタブとベルのアルペジオの上の
//! FM リード (スーパーソーの層を重ねる。`lead_layers::JCORE`) にする。ベースは 8 分裏 / 裏のオクターブ跳躍 (`bass_off_oct`) / ローリング
//!
//! 音色はパートごとの候補 (`BASS`・`CHORDS` など) から曲ごとに選び、fm4 の値を曲ごとに少し揺らす (`vary_fm`)。
//! ドラムはガバキックの 4 つ打ち / ブレイクビーツ / 併用 (ヴァースだけブレイクビーツ) を曲ごとに選ぶ (`Drums`)。サビのキックは
//! どの型でも 4 つ打ちで、後半にブレイクビーツの層とライドを重ねる

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef,
};
use crate::compose::melody::{Contour, Figure, Motion as M, Op::*, Style};
use crate::compose::sound::{adsr, drum, duck, fx, rave_orch, sidechain, synth};
use crate::compose::transition::{SPACE_BUSY, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Instrument};
use crate::synth::{DrumKind, DrumKit, Preset};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("j-core"),
    label: "J-Core",
    blurb: "日本発の速いハードコア (172〜180 BPM)\n・ガバキックやブレイクビーツ\n・アニメ・ゲーム音楽風の明るい旋律\n・音数が多く、展開が速い",
    aliases: &["jcore"],
    genre: Some(Genre::JCore),
    group: super::Group::Hardcore,
    seed_salt: 14,
    // 160〜200 の幅で 170〜190 (平均 179) が中心 (docs/genres/j-core.md 1 章)。ガバ (175〜190) より遅く、ハッピー・UK ハードコア
    // (166〜176) より速い側
    bpm: (172.0, 180.0),
    family: Family::Dance,
    // 明るい長調が主 (泣きの短調も)
    scales: &[(Scale::Major, 0.55), (Scale::Minor, 0.45)],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    // 歌もの型 (2026-12-14) で密なセクション (サビ・大サビ) の割合が増えたぶん少し下げる (seed 37 が -13.8 dBFS だった)
    master_volume: 1.15,
    themes: &[
        ("festival", 2.5),
        ("fantasy", 2.0),
        ("action", 2.0),
        ("puzzle", 1.0),
        ("race", 1.0),
    ],
    feel_energy: 0.7,
    theme: crate::compose::melody::ThemeDef {
        style: &JCORE,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.5,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.8,
        },
        stair: 0.85,
        climaxes: &[(0.5, 0.85), (0.5, 0.85), (0.25, 0.5)],
        // 4 小節ごとの句末の語尾のオクターブ跳躍・16 分の駆け上がり (8 小節に 1〜2 回。docs/genres/j-core.md 3 章、ユーザーの仕様)
        flourish: 1.0,
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Song,
        intro: (0.2, 0.5, 0.3),
        gap: 0.4,
        gap_fills: &[
            (GapFill::Snare, 0.5),
            (GapFill::Kick, 0.3),
            (GapFill::Swell, 0.2),
        ],
        long_swell: false,
        // 歌もの型: サビ頭と落ちサビ → 大サビが多め、大サビの繰り返しも。間奏 (FM エレピの主題) は 8 割
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.15),
                (Arc::Early, 0.25),
                (Arc::Epic, 0.3),
            ],
            verse16: 0.5,
            build16: 0.0,
            fake: 0.0,
            double: 0.35,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            valleys: &[(Valley::Br8, 0.8), (Valley::Groove8, 0.2)],
        }),
        // イントロから高速アルペジオと主旋律の断片でフルスロットル (表にあるイントロ (高速リフ)。ユーザーの決定。
        // アルペジオは [`rework`])
        intros: &[(IntroKind::Teaser, 1.0)],
        outros: &[
            (OutroKind::BeatOnly, 0.4),
            (OutroKind::Strip, 0.3),
            (OutroKind::FilterClose, 0.3),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // 4 分間隔だけの型 (裏・裏のオクターブ跳躍) に偏らないよう、「ン・タタ」とローリングを混ぜる
        bass: &[
            "bass_off_oct",
            "bass_off16",
            "bass_roll",
            "bass_off16",
            "bass_roll",
        ],
        sparse: &["bass_off16", "bass_roll"],
        dense: ("bass_roll", "bass_off16"),
        fill: 0.4,
        accent_scale: 0.8,
        accents: &[("8th", 0.4), ("332", 0.3), ("stop", 0.3)],
        drums: Some([HAT16, HAT8, CLAP, OFF, &["perc_trance", "perc_trance2"]]),
        setup_bass: "bass_off16",
        // ブラスの裏打ちのスタブ / 「タタ」の 2 連
        chords: &["jc_stab_off", "jc_stab_push"],
        arp: &["arp_updown", "arp_up"],
        perc: &["perc_trance"],
        intro_bass: &[("bass_off16", 0.6), ("bass_roll", 0.4)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.5), ("push", 0.3), ("slow", 0.2)],
        colors: &[
            ("secondary dominant", 0.4),
            ("borrowed bVI-bVII", 0.3),
            ("dorian IV", 0.3),
        ],
        dim: 0.1,
        sus: 0.35,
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
        hook_colors: 0.4,
        // 最後のドロップで上げる (J-core の定番の半音・全音上げ)
        lift: Lift::Chance(0.35),
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.15,
        diatonic: false,
        iv_over_v: true,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        // 王道進行 IV→V→iii→vi・小室進行 vi→IV→V→I・カノン進行 I→V→vi→iii→IV→I→IV→V が軸 (アニメ・ゲーム音楽の語法。
        // 短調は平行調の長調の同じ並び: 王道 = VI→VII→v→i、小室 = i→VI→VII→III。docs/genres/j-core.md 2 章)。
        // 短調のカノン (i→v→VI→III) は melody_quality (セクション内の音域) に当たって見送った
        major: &[
            ("4 | 5 | 3 | 6", "4 | 5 | 3 6 | 2 5"),
            ("6 | 4 | 5 | 1", "6 | 4 | 5 | 1"),
            ("1 | 5 | 6 | 3", "4 | 1 | 4 | 5"),
            ("4 | 5 | 6 | 1", "4 | 5 | 3 6 | 4 5"),
        ],
        minor: &[
            ("6 | 7 | 5 | 1", "6 | 7 | 5(maj) | 1"),
            ("1 | 6 | 7 | 3", "4 | 6 | 7 | 1"),
            ("6 | 7 | 1 | 1", "4 | 5(maj) | 1 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        // 速いテンポでも次の拍の前に切れる、硬く少し歪んだキック
        kit: DrumKit::Bigroom,
        kick_tune: KickTune::Root(31.0),
        chimes: (12, 26.0, -2.0, 0.9, 0.35),
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(4.0),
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
            chord_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser), Mo::Off],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Warm],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm],
        },
        // サビの主旋律はスーパーソーの層の上に FM の芯 (docs/genres/j-core.md 2 章)
        lead_layers: Some(&super::lead_layers::JCORE),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.55,
            backbeat: Backbeat::Clap,
            hat_tone: 0.7,
            hat_vol: 0.14,
            hat_lp: 0.0,
            ohat_vol: 0.15,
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
        rework: Some(rework),
        arranged: None,
        mixed: Some(break_arp),
        finish: None,
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        instruments: None,
        orch: Some(rave_orch),
    },
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.6),
            (("eighth", super::Block), 0.4),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.6),
            (("fb_lead", super::Block), 0.2),
            (("stride8", super::Stride), 0.2),
        ],
        brk: &[(("eighth", super::Spread), 1.0)],
        answer: 0.2,
        anticipate: 0.2,
        arp: &[
            (("updown", 16), 0.3),
            (("up", 16), 0.2),
            (("three", 16), 0.3),
            (("wide", 16), 0.2),
        ],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 1.0,
    space: Some(&SPACE),
    // 構成は表の雛形 (構成の回答 4 回目「4. J-core」。docs/genres/j-core.md 4 章)。ドロップ前の無音は 2 拍まで
    // (表に 1 小節の無音は無い)
    form_templates: FORMS,
    ..GenreDef::DEFAULT
};

/// 主旋律: 16 分の駆け上がり・跳躍の多い忙しい句 (1 小節 6〜11 音)。同音の連打は少なく、音域は広め
static JCORE: Style = Style {
    cells: &[
        "x-xxx-x-x-xxx-x-",
        "x-x-xx-xx-x-x-x-",
        "x--xx-x-x-xx-xx-",
        "x-xx-xx-x-x-xxx-",
        "xx-x-x-xx-x-x-x-",
        "x-x-x-xxx-x-x-xx",
    ],
    tails: &["x-xx-x-x--------", "x-x-xx-x-x------", "x-xxx-x---------"],
    ends: &[],
    notes: (6, 11),
    strong: &[0, 8],
    max_leap: 7,
    lo: -3,
    hi: 8,
    p_app: 0.25,
    p_skip: 0.2,
    p_repeat: 0.08,
    max_run: 4,
    mutate: 0.5,
    bars: 2,
    pickup: 0.7,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.3), (4, 0.4), (6, 0.2), (8, 0.1)],
    pickup_mid: 0.5,
    contours: &[
        Contour::Arch,
        Contour::Rise,
        Contour::Wave,
        Contour::Descend,
        Contour::Valley,
    ],
    climax: (0.5, 0.85),
    forms: &[&[Same, Tail], &[Same, Seq], &[Same, Seq, Same, Contrast]],
    figures: &[
        (Figure::Line, 0.6),
        (Figure::Arp, 0.2),
        (Figure::Pedal, 0.05),
        (Figure::Repeat, 0.15),
    ],
    p_oct: 0.1,
    leap_long: 0.3,
    step: 0.8,
    motions: &[
        (M::Chord, 0.25),
        (M::Guide, 0.3),
        (M::Common, 0.15),
        (M::Tension, 0.1),
        (M::Penta, 0.2),
    ],
    motion: M::Chord,
};

/// `{type: fm4, …}` の音源
fn fm(params: &str) -> Instrument {
    serde_saphyr::from_str(&format!("{{type: fm4, {params}}}")).expect("fm4 は組み込みの音源")
}

/// FM エレピ (DX のエレピ風): (高い比率のティン → 胴) + (胴の倍音)。高い音はキースケールで柔らかく
pub fn fm_epiano() -> Instrument {
    fm("algo: 5, voices: 8, key_scale: 0.5, \
        op1_ratio: 14, op1_level: 0.22, op1_attack: 0.001, op1_decay: 0.35, op1_sustain: 0, op1_release: 0.2, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 2.8, op2_sustain: 0.15, op2_release: 0.5, \
        op3_ratio: 1, op3_level: 0.4, op3_attack: 0.001, op3_decay: 1.2, op3_sustain: 0.1, op3_release: 0.4, \
        op4_ratio: 1, op4_level: 0.8, op4_attack: 0.001, op4_decay: 2.4, op4_sustain: 0.2, op4_release: 0.5")
}

/// FM ベル: 非整数の比率で金属的な倍音。余韻は長め、高い音はキースケールで丸める
pub fn fm_bell() -> Instrument {
    fm("algo: 5, voices: 6, key_scale: 0.6, \
        op1_ratio: 3.5, op1_level: 0.45, op1_attack: 0.001, op1_decay: 1.2, op1_sustain: 0, op1_release: 0.6, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 2.0, op2_sustain: 0, op2_release: 0.8, \
        op3_ratio: 7.07, op3_level: 0.2, op3_attack: 0.001, op3_decay: 0.6, op3_sustain: 0, op3_release: 0.3, \
        op4_ratio: 2, op4_level: 0.45, op4_attack: 0.001, op4_decay: 1.0, op4_sustain: 0, op4_release: 0.4")
}

/// FM ベース: フィードバックで鋸歯に近い芯 + 音の頭だけ明るい (変調の包絡が速く落ちる)。下にサインの 1 オクターブ下
pub fn fm_bass() -> Instrument {
    fm("algo: 5, voices: 2, feedback: 0.45, \
        op1_ratio: 1, op1_level: 0.55, op1_attack: 0.001, op1_decay: 0.18, op1_sustain: 0.2, op1_release: 0.05, \
        op2_ratio: 1, op2_level: 0.9, op2_attack: 0.001, op2_decay: 0.6, op2_sustain: 0.8, op2_release: 0.04, \
        op3_ratio: 1, op3_level: 0, \
        op4_ratio: 0.5, op4_level: 0.6, op4_attack: 0.001, op4_decay: 1, op4_sustain: 1, op4_release: 0.04")
}

/// FM ブラス: 変調がキャリアより少し遅く立ち上がって明るくなる (吹き込み)。2 対を僅かにずらして厚く (対の中は同じ比率。
/// 対の中でずらすと差の周波数 (数十 Hz) の側帯波が出る)
pub fn fm_brass() -> Instrument {
    fm("algo: 5, voices: 6, feedback: 0.3, key_scale: 0.3, \
        op1_ratio: 1, op1_level: 0.5, op1_attack: 0.03, op1_decay: 0.3, op1_sustain: 0.55, op1_release: 0.12, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.008, op2_decay: 0.5, op2_sustain: 0.85, op2_release: 0.12, \
        op3_ratio: 1.004, op3_level: 0.45, op3_attack: 0.035, op3_decay: 0.3, op3_sustain: 0.5, op3_release: 0.12, \
        op4_ratio: 1.004, op4_level: 0.9, op4_attack: 0.01, op4_decay: 0.5, op4_sustain: 0.85, op4_release: 0.12")
}

/// FM リード: ((フィードバックの鋸歯 → 2 倍) + 1 倍) → キャリア。明るく芯があり、ビブラートを浅く
pub fn fm_lead() -> Instrument {
    fm(
        "algo: 4, voices: 2, feedback: 0.55, key_scale: 0.3, vib_depth: 0.12, vib_rate: 5.5, \
        op1_ratio: 1, op1_level: 0.5, op1_attack: 0.002, op1_decay: 0.4, op1_sustain: 0.6, op1_release: 0.15, \
        op2_ratio: 2, op2_level: 0.3, op2_attack: 0.002, op2_decay: 0.3, op2_sustain: 0.5, op2_release: 0.15, \
        op3_ratio: 1, op3_level: 0.3, op3_attack: 0.002, op3_decay: 0.5, op3_sustain: 0.6, op3_release: 0.15, \
        op4_ratio: 1, op4_level: 1, op4_attack: 0.003, op4_decay: 0.6, op4_sustain: 0.85, op4_release: 0.15",
    )
}

/// DX のソリッドベース: (帰還の鋸歯 → 胴) + (比 2 の短い打撃 → 頭のアタック)。頭が硬く、すぐ落ち着く
pub fn fm_bass_slap() -> Instrument {
    fm("algo: 5, voices: 2, feedback: 0.6, \
        op1_ratio: 1, op1_level: 0.5, op1_attack: 0.001, op1_decay: 0.08, op1_sustain: 0.15, op1_release: 0.05, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 0.5, op2_sustain: 0.7, op2_release: 0.04, \
        op3_ratio: 2, op3_level: 0.5, op3_attack: 0.001, op3_decay: 0.08, op3_sustain: 0, op3_release: 0.03, \
        op4_ratio: 1, op4_level: 0.5, op4_attack: 0.001, op4_decay: 0.25, op4_sustain: 0.4, op4_release: 0.04")
}

/// 丸いベース: 浅い変調の胴 + 1 オクターブ下のサイン + 薄い 2 倍 (オルガン寄りの太さ。鋸歯のざらつきは少ない)
pub fn fm_bass_round() -> Instrument {
    fm("algo: 7, voices: 2, feedback: 0.2, \
        op1_ratio: 1, op1_level: 0.3, op1_attack: 0.001, op1_decay: 0.3, op1_sustain: 0.35, op1_release: 0.05, \
        op2_ratio: 1, op2_level: 0.9, op2_attack: 0.001, op2_decay: 0.6, op2_sustain: 0.85, op2_release: 0.04, \
        op3_ratio: 0.5, op3_level: 0.6, op3_attack: 0.001, op3_decay: 1, op3_sustain: 1, op3_release: 0.04, \
        op4_ratio: 2, op4_level: 0.15, op4_attack: 0.001, op4_decay: 0.3, op4_sustain: 0.5, op4_release: 0.04")
}

/// FM ストリングス: 帰還の鋸歯を浅く掛けた 2 対を 10 セント弱ずらし、少し遅い立ち上がり + ビブラート
/// (8 分のスタブでも頭が聞こえる長さ)
pub fn fm_strings() -> Instrument {
    // リリースは 16 分 (175 BPM で 86 ms) より短く: 長いと前の和音の余韻が次のアタックと重なって濁る
    fm(
        "algo: 5, voices: 6, feedback: 0.35, key_scale: 0.3, vib_depth: 0.08, vib_rate: 5, \
        op1_ratio: 1, op1_level: 0.35, op1_attack: 0.05, op1_decay: 0.5, op1_sustain: 0.7, op1_release: 0.06, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.03, op2_decay: 0.6, op2_sustain: 0.9, op2_release: 0.06, \
        op3_ratio: 1.005, op3_level: 0.3, op3_attack: 0.06, op3_decay: 0.5, op3_sustain: 0.7, op3_release: 0.06, \
        op4_ratio: 1.005, op4_level: 0.9, op4_attack: 0.035, op4_decay: 0.6, op4_sustain: 0.9, op4_release: 0.06",
    )
}

/// FM オルガン: 4 つともキャリア (比 1・2・3・4 の加算。ドローバー風)。立ち上がりと切れが速い
pub fn fm_organ() -> Instrument {
    fm("algo: 8, voices: 6, \
        op1_ratio: 1, op1_level: 0.8, op1_attack: 0.003, op1_decay: 1, op1_sustain: 1, op1_release: 0.06, \
        op2_ratio: 2, op2_level: 0.55, op2_attack: 0.003, op2_decay: 1, op2_sustain: 1, op2_release: 0.06, \
        op3_ratio: 3, op3_level: 0.3, op3_attack: 0.003, op3_decay: 1, op3_sustain: 1, op3_release: 0.06, \
        op4_ratio: 4, op4_level: 0.2, op4_attack: 0.002, op4_decay: 0.15, op4_sustain: 0.4, op4_release: 0.05")
}

/// FM マリンバ: 比 4 の短い打撃で頭を硬く + 比 4 の倍音 (木琴の第 2 部分音) を短く。余韻は短め、高い音はキースケールで丸める
pub fn fm_marimba() -> Instrument {
    fm("algo: 5, voices: 6, key_scale: 0.6, \
        op1_ratio: 4, op1_level: 0.45, op1_attack: 0.001, op1_decay: 0.05, op1_sustain: 0, op1_release: 0.05, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 0.7, op2_sustain: 0, op2_release: 0.3, \
        op3_ratio: 1, op3_level: 0, \
        op4_ratio: 4, op4_level: 0.18, op4_attack: 0.001, op4_decay: 0.08, op4_sustain: 0, op4_release: 0.05")
}

/// 明るい FM エレピ (DX のエレピのティンを強く長く): `fm_epiano` の比 14 の変調を深く長く、胴の倍音を少し足す
pub fn fm_epiano_bright() -> Instrument {
    fm("algo: 5, voices: 8, key_scale: 0.5, \
        op1_ratio: 14, op1_level: 0.35, op1_attack: 0.001, op1_decay: 0.6, op1_sustain: 0, op1_release: 0.2, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 2.4, op2_sustain: 0.15, op2_release: 0.5, \
        op3_ratio: 1, op3_level: 0.5, op3_attack: 0.001, op3_decay: 1.2, op3_sustain: 0.15, op3_release: 0.4, \
        op4_ratio: 1, op4_level: 0.8, op4_attack: 0.001, op4_decay: 2.4, op4_sustain: 0.2, op4_release: 0.5")
}

/// 矩形に近い FM リード: 変調を全部 2 倍 (偶数倍) にして奇数倍音だけにする (帰還の鋸歯も 2 倍の上なので奇数のまま)。
/// `fm_lead` より中域が細く鼻にかかった音
pub fn fm_square_lead() -> Instrument {
    fm(
        "algo: 4, voices: 2, feedback: 0.25, key_scale: 0.3, vib_depth: 0.12, vib_rate: 5.5, \
        op1_ratio: 2, op1_level: 0.3, op1_attack: 0.002, op1_decay: 0.4, op1_sustain: 0.6, op1_release: 0.15, \
        op2_ratio: 2, op2_level: 0.45, op2_attack: 0.002, op2_decay: 0.3, op2_sustain: 0.7, op2_release: 0.15, \
        op3_ratio: 2, op3_level: 0.15, op3_attack: 0.002, op3_decay: 0.5, op3_sustain: 0.6, op3_release: 0.15, \
        op4_ratio: 1, op4_level: 1, op4_attack: 0.003, op4_decay: 0.6, op4_sustain: 0.85, op4_release: 0.15",
    )
}

/// 音色の候補: (作る関数, 重み, トラックの音量の倍率 (単体の RMS を先頭の候補に揃える))
pub type Cand = (fn() -> Instrument, f64, f32);

pub const BASS: &[Cand] = &[
    (fm_bass, 0.4, 1.0),
    (fm_bass_slap, 0.3, 0.85),
    (fm_bass_round, 0.3, 1.15),
];
pub const CHORDS: &[Cand] = &[
    (fm_brass, 0.4, 1.0),
    (fm_organ, 0.3, 1.45),
    (fm_strings, 0.3, 0.95),
];
/// アルペジオとオクターブ上の重ね (lead2) は同じ表を別の乱数で引く
pub const BELLS: &[Cand] = &[
    (fm_bell, 0.4, 1.0),
    (fm_marimba, 0.35, 2.0),
    (fm_epiano_bright, 0.25, 0.7),
];
/// ブレイクの主題の鍵盤: 明るいピアノ (ハウスピアノ / 明るいグランドピアノ) が 9.5 割 (docs/genres/j-core.md 2 章、ユーザーの仕様)、
/// 残りは明るい FM エレピ。先頭の `fm_epiano` (重み 0、引かない) は音量の基準 (今までの音色)
pub const KEYS: &[Cand] = &[
    (fm_epiano, 0.0, 1.0),
    (piano_house, 0.5, 0.85),
    (piano_bright, 0.45, 1.84),
    (fm_epiano_bright, 0.05, 1.0),
];

/// 明るいピアノ (M1 風のハウスピアノ。FM のアタックが強く、すぐ減衰する)
pub fn piano_house() -> Instrument {
    synth(Some(Preset::HousePiano), |s| s.voices = 10)
}

/// 明るいグランドピアノ: フィルタを開いて頭の倍音を長めに残す (倍音の多い、アタックの強い減衰音)
pub fn piano_bright() -> Instrument {
    synth(Some(Preset::GrandPiano), |s| {
        s.filter.cutoff *= 1.6;
        s.filter.decay *= 1.5;
    })
}

/// 高域のパッドとロングトーンの候補 (既存のシンセのパッド): (プリセット, 音量の倍率 (単体の RMS を先頭に揃える))。等確率
pub const PAD2: &[(Preset, f32)] = &[
    (Preset::AirPad, 1.0),
    (Preset::GlassPad, 0.75),
    (Preset::ChoirPad, 1.1),
];
pub const VOX: &[(Preset, f32)] = &[
    (Preset::StringPad, 1.0),
    (Preset::ChoirPad, 1.4),
    (Preset::GlassPad, 0.7),
];

/// パートの音色を候補から選び、値を曲ごとに揺らす: (音源, 音量の倍率)。乱数はパートごとの専用の系列 (`jcore-fm-<パート>`)
fn pick_fm(p: &Plan, part: &str, cands: &[Cand]) -> (Instrument, f32) {
    let mut r = Rng::new(p.seed, &format!("jcore-fm-{part}"));
    let ws: Vec<(usize, f64)> = cands.iter().enumerate().map(|(i, c)| (i, c.1)).collect();
    let c = cands[*r.weighted(&ws)];
    let mut inst = (c.0)();
    vary_fm(&mut inst, &mut r);
    (inst, c.2)
}

/// 繋ぎ方 (algo 1〜8) ごとのキャリアのビット (fm4 の `ALGOS` と同じ。bit 0 が op1)
const CARRIERS: [u8; 8] = [
    0b1000, 0b1000, 0b1000, 0b1000, 0b1010, 0b1110, 0b1110, 0b1111,
];

/// fm4 の曲ごとの揺らぎ (docs/sound_design.md「曲ごとの音色の揺らぎ」の fm4 版): モジュレータのレベル (明るさ) ±0.2 オクターブ、
/// 全オペレータの減衰・リリース ±0.15 オクターブ、帰還 ±0.06。キャリアのレベル (音量) と比率 (音色の骨格) は変えない
fn vary_fm(inst: &mut Instrument, r: &mut Rng) {
    let Instrument::Plugin(pi) = inst else {
        return;
    };
    let algo = match pi.params.get("algo") {
        Some(ibgm_sdk::Value::Int(a)) => (*a as usize).clamp(1, 8),
        _ => return,
    };
    let carriers = CARRIERS[algo - 1];
    let mut u = |lo: f64, hi: f64| (lo + (hi - lo) * r.f()) as f32;
    // 譜面に短く書けるよう丸める
    let round = |x: f32| ((x as f64 * 1000.0).round() / 1000.0) as f32;
    for (name, v) in pi.params.0.iter_mut() {
        let ibgm_sdk::Value::Num(x) = v else {
            continue;
        };
        let op = name
            .strip_prefix("op")
            .and_then(|n| n[..1].parse::<u32>().ok());
        *x = match (op, name.rsplit('_').next()) {
            (None, _) if *name == "feedback" && *x > 0.0 => (*x + u(-0.06, 0.06)).clamp(0.0, 1.0),
            (Some(i), Some("level")) if carriers & (1 << (i - 1)) == 0 && *x > 0.0 => {
                (*x * u(-0.2, 0.2).exp2()).min(1.0)
            }
            (Some(_), Some("decay" | "release")) => *x * u(-0.15, 0.15).exp2(),
            _ => continue,
        };
        *x = round(*x);
    }
}

/// ヴァース: パッドを薄く敷き、後半にベルのアルペジオをフィルタ無しで (音量で) 入れる
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 1500.0);
    if n > 8 {
        let h = a + n / 2;
        b.put("arp", p.kit.arp, h, e - h);
    }
}

/// ドロップ: ブラスのスタブを頭から、ベルのアルペジオは後半から (山のブロックがあればそこ。最後は頭から)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("chords", p.kit.chords, a, n);
    // 山のブロックが頭ならパッドは開いたまま (climax_block)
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

/// 音程のあるパートのトラック (`Hooks::tracks`)。パッド・パッド 2・ロングトーン以外は fm4
fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "jcore-sound");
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
    // fm4 は片チャンネル分を左右に出すので、コーラスで左右に分けてから幅を広げる (リードは中央のまま)
    let chorus = || {
        fx!(Chorus {
            mix: 0.7,
            phase: 0.5
        })
    };
    let width = || fx!(Width { amount: 1.8 });
    kit(b, p);

    let (inst, gain) = pick_fm(p, "bass", BASS);
    b.track(
        "bass",
        inst,
        0.5 * gain,
        0.0,
        vec![
            fx!(Eq {
                hp: 35.0,
                mid: -2.0,
                mid_freq: 300.0,
                lp: 5000.0
            }),
            sidechain(4.0, 8.0, 1.0, 60.0),
        ],
        (Follow::Root, -2),
    );

    b.track(
        "pad",
        synth(Some(Preset::WarmPad), |_| {}),
        0.09,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0
            }),
            hall(0.3),
            duck("kick", 0.6, 0.6),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ドロップの山のブロックで重ねる。climax_block)
    let (pre, gain) = *Rng::new(p.seed, "jcore-pad2").pick(PAD2);
    b.track(
        "pad2",
        synth(Some(pre), |s| s.voices = 6),
        0.06 * gain,
        0.1,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            duck("kick", 0.4, 0.6),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::ChordNear, 1),
    );

    // コード: FM ブラス / オルガン / ストリングスの裏打ちのスタブ。キックでポンプ
    let (inst, gain) = pick_fm(p, "chords", CHORDS);
    b.track(
        "chords",
        inst,
        0.14 * gain,
        -0.1,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            chorus(),
            width(),
            sidechain(7.0, 6.0, 1.0, 150.0),
        ],
        (Follow::ChordNear, 0),
    );

    // アルペジオ: FM ベル / マリンバ / 明るいエレピ
    let (inst, gain) = pick_fm(p, "arp", BELLS);
    b.track(
        "arp",
        inst,
        0.12 * gain,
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
            chorus(),
            width(),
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

    // リード: FM リード (2/3) / FM ブラス (1/3)。そのうえで 3 割は矩形に近い FM リード (専用の系列。前の 2 つの選び方は変えない)
    let (mut inst, mut vol) = if rng.chance(0.65) {
        (fm_lead(), 0.2)
    } else {
        (fm_brass(), 0.22)
    };
    let mut r = Rng::new(p.seed, "jcore-fm-lead");
    if r.chance(0.3) {
        (inst, vol) = (fm_square_lead(), 0.2 * SQUARE_GAIN);
    }
    vary_fm(&mut inst, &mut r);
    b.track(
        "lead",
        inst,
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: 2.0,
                mid2_freq: 3000.0
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.16,
                lowcut: 400.0
            }),
            hall(0.15),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね: アルペジオと同じ候補 (別の系列)
    let (inst, gain) = pick_fm(p, "lead2", BELLS);
    b.track(
        "lead2",
        inst,
        0.11 * gain,
        0.2,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -3.0,
                high_freq: 8000.0
            }),
            chorus(),
            width(),
            sidechain(4.0, 4.0, 2.0, 120.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの主題): 明るいピアノ 9.5 割 / 明るい FM エレピ
    let (inst, gain) = pick_fm(p, "keys", KEYS);
    b.track(
        "keys",
        inst,
        0.4 * gain,
        -0.1,
        vec![
            fx!(Eq {
                hp: 120.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            chorus(),
            width(),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.18,
                lowcut: 400.0
            }),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ブレイクの後半からビルドの 16 分のピアノのアルペジオ (`break_arp` が置く): 鍵盤と同じ音色 (同じ系列で引く)、コードに付いて
    // スケールの音だけで動く (単音の線なので `chord_scale`。melody_stays_in_scale)。リバーブは足さない (上限 7 本。ディレイだけ)
    let (inst, gain) = pick_fm(p, "keys", KEYS);
    b.track(
        "keys_arp",
        inst,
        0.3 * gain,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            chorus(),
            width(),
            fx!(Delay {
                time: 0.75,
                feedback: 0.25,
                mix: 0.15,
                lowcut: 400.0
            }),
        ],
        (Follow::ChordScale, 0),
    );

    // ロングトーン (ビルド): ストリングス / クワイア / グラスのパッド
    let (pre, gain) = *Rng::new(p.seed, "jcore-vox").pick(VOX);
    b.track(
        "vox",
        synth(Some(pre), |s| {
            adsr(s, 0.1, 0.8, 0.9, 0.4);
        }),
        0.16 * gain,
        0.0,
        vec![fx!(Eq { hp: 300.0 }), hall(0.3)],
        (Follow::None, lo),
    );

    // ブレイクビーツのスネア (`breakbeat` が置く): キット break の明るく短いスネア。ゴーストノートは弱く、乾いたまま
    // (リバーブはクラップのルームに任せる)。部品の変種は専用の系列で
    let var = Rng::new(p.seed, "jcore-brk").below(crate::synth::DRUM_VARS as usize) as u8;
    b.track(
        "brk",
        drum(DrumKind::Snare, |d| {
            (d.kit, d.tone, d.var) = (DrumKit::Break, 0.6, var)
        }),
        0.2,
        0.05,
        vec![fx!(Eq {
            hp: 180.0,
            mid2: -3.0,
            mid2_freq: 5000.0
        })],
        (Follow::None, 0),
    );

    // ライド (サビの後半の 16 分。`breakbeat` が置く): 高域だけ、少し右へ
    let kit = match drums(p).0 {
        Drums::Break => DrumKit::Break,
        _ => DrumKit::Gabber,
    };
    b.track(
        "ride",
        drum(DrumKind::Ride, |d| d.kit = kit),
        0.1,
        0.3,
        vec![fx!(Eq { hp: 2500.0 })],
        (Follow::None, 0),
    );

    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

/// 矩形に近い FM リードの音量の倍率 (単体の RMS を `fm_lead` に揃える)
pub const SQUARE_GAIN: f32 = 0.9;

/// ドラムの型 (曲ごと)
#[derive(Clone, Copy, PartialEq, Debug)]
enum Drums {
    /// ガバキック (キット gabber) の 4 つ打ちだけ
    Gabber,
    /// ブレイクビーツ (キット break): ビルド・イントロ・アウトロ・セットアップ・サビ以外のキックをシンコペーションの型に
    Break,
    /// 併用 (キット gabber): ヴァース・B メロ・谷のグルーヴはブレイクビーツ、ドロップはガバキックの 4 つ打ち
    Mixed,
}

/// 曲のドラムの型と、ブレイクビーツのキック・スネアの型 (専用の系列 `jcore-drums`)
fn drums(p: &Plan) -> (Drums, &'static str, &'static str) {
    let mut r = Rng::new(p.seed, "jcore-drums");
    let d = *r.weighted(&[
        (Drums::Gabber, 0.4),
        (Drums::Break, 0.25),
        (Drums::Mixed, 0.35),
    ]);
    let kick = *r.pick(&["jc_brk_kick", "jc_brk_kick2", "jc_brk_kick3"]);
    let snare = *r.pick(&["jc_brk_snare", "jc_brk_snare2"]);
    (d, kick, snare)
}

/// キットの基準の終点 (MIDI。主音に合わせる `KickTune::Root` の値): gabber 62 Hz・break 55 Hz
const GABBER_END: f32 = 35.1;
const BREAK_END: f32 = 33.0;

/// 共通のドラム (キット bigroom で作られる) を曲の型のキットに替える。キックは主音に合わせ直す
fn kit(b: &mut Builder, p: &Plan) {
    let (kit, end) = match drums(p).0 {
        Drums::Break => (DrumKit::Break, BREAK_END),
        _ => (DrumKit::Gabber, GABBER_END),
    };
    for t in &mut b.tracks {
        if let Instrument::Drum(d) = &mut t.inst
            && d.kit == DrumKit::Bigroom
        {
            d.kit = kit;
            if d.kind == DrumKind::Kick {
                d.tune = ((p.root as f32 - end + 6.0).rem_euclid(12.0) - 6.0).round();
                // 尾を 1 拍に対して前のテンポ (164〜174、中央 169) と同じ割合に (速くした分だけ短く。裏のベースを濁さない `jcore_low_end`)
                d.decay = (d.decay as f64 * 169.0 / p.bpm * 100.0).round() as f32 / 100.0;
            }
        }
    }
}

/// 編曲の手直し (`Hooks::rework`): ブレイクビーツ ([`breakbeat`]) と、イントロの頭からの高速アルペジオ (表にあるイントロ (高速リフ)。
/// 型 2 のイントロは雛形の `plays` が抜く)
fn rework(b: &mut Builder, p: &Plan) {
    breakbeat(b, p);
    for s in p.secs.iter().filter(|s| s.part == Part::Intro) {
        b.put("arp", p.kit.arp, s.at, s.bars);
    }
}

/// ブレイクビーツ: 型の区間 (サビを除く) の 4 つ打ち (`four`) をシンコペーションのキックに替え、同じ小節に
/// ブレイクのスネア (`brk`) を重ねる。サビ (ドロップ) はどの型でもキックを 4 つ打ちのまま、後半にブレイクのスネアと
/// ライドを重ねる (クラップの裏打ちと閉じたハットは残す) (docs/genres/j-core.md 2・3 章、ユーザーの仕様)。展開直前のリズム変化・フィルの小節 (`four` でない) はそのまま
fn breakbeat(b: &mut Builder, p: &Plan) {
    let (d, kick, snare) = drums(p);
    let on = |part: Part| match d {
        Drums::Gabber => false,
        Drums::Break => !matches!(
            part,
            Part::Build | Part::Setup | Part::Intro | Part::Outro | Part::Drop
        ),
        Drums::Mixed => matches!(part, Part::Verse | Part::BMelo | Part::Break),
    };
    let spans: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| on(s.part))
        .map(|s| (s.at, s.end()))
        .collect();
    // サビの後半 (16 小節なら後半 8 小節)
    let late: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop)
        .map(|s| (s.at + s.bars / 2, s.end()))
        .collect();
    // サビの後半はクラップの裏打ちと閉じたハットを残したまま、ブレイクのスネアとライドを重ねる (docs/genres/j-core.md 3 章)
    let mut put = vec![];
    let mut layer = vec![];
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "kick") {
        for pl in t.clips.iter_mut() {
            let bar = pl.at.bar;
            if pl.param.is_some() || pl.clip != "four" {
                continue;
            }
            if spans.iter().any(|&(a, e)| (a..e).contains(&bar)) {
                pl.clip = kick.into();
                put.push((bar, pl.loops));
            } else {
                // 4 つ打ちの配置とサビの後半の重なり (配置はサビの頭から始まることが多い。1 小節 1 周の `four`)
                for &(a, e) in &late {
                    let (x, y) = (bar.max(a), (bar + pl.loops).min(e));
                    if x < y {
                        layer.push((x, y - x));
                    }
                }
            }
        }
    }
    for (bar, n) in put {
        b.put("brk", snare, bar, n);
    }
    // 4 つ打ちの上の層
    for (bar, n) in layer {
        b.put("brk", snare, bar, n);
    }
    for (a, e) in late {
        b.put("ride", "jc_ride16", a, e - a);
    }
}

/// ブレイクのピアノ (`Hooks::mixed`): 8 小節以上のブレイクは前半を主題のソロ (鍵盤)、後半を 16 分のピアノのアルペジオ (`keys_arp`) にし、
/// 直後がビルドならビルドの間もアルペジオを続ける (docs/genres/j-core.md 3 章、ユーザーの仕様)。後半の主題の clip (と続くビルドの
/// 鍵盤のロール) は抜く
fn break_arp(b: &mut Builder, p: &Plan) {
    for (i, s) in p.secs.iter().enumerate() {
        if s.part != Part::Break || s.bars < 8 {
            continue;
        }
        let h = s.at + s.bars / 2;
        let Some(t) = b.tracks.iter_mut().find(|t| t.name == "keys") else {
            return;
        };
        // 主題の clip が後半の頭で切れていないブレイクはソロのまま
        if !t.clips.iter().any(|c| c.at.bar == h) {
            continue;
        }
        let e = match p.secs.get(i + 1) {
            Some(n) if n.part == Part::Build && n.at == s.end() => n.end(),
            _ => s.end(),
        };
        // 続くビルドの鍵盤 (後半の主題から作った主旋律のロール。型 2 のビルド) も抜く: 元の主題が鳴らなくなるのでアルペジオだけ
        t.clips.retain(|c| !(h..e).contains(&c.at.bar));
        b.put("keys_arp", "jc_piano_arp", h, e - h);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // ブレイクの後半のピアノのアルペジオ (16 分の上下)
    ("jc_piano_arp", "1:16 3 5 8 5 3 1 3 5 8 5 3 1 3 5 8"),
    // サビの後半のライド (16 分。拍の頭を強く)
    (
        "jc_ride16",
        "x:16 x@50 x@70 x@50 x x@50 x@70 x@50 x x@50 x@70 x@50 x x@50 x@70 x@50",
    ),
    // ブレイクビーツのキック (16 分): アーメン風 (1・1 拍目の 3 つ目・3 拍目の裏とその次) / 2 ステップ (1・3 拍目の裏) /
    // 1・2 拍目の裏の 16 分・3 拍目の裏
    ("jc_brk_kick", "x:16 . x . . . . . . . x x . . . ."),
    ("jc_brk_kick2", "x:16 . . . . . . . . . x . . . . ."),
    ("jc_brk_kick3", "x:16 . . . . . x . . . x . . . . ."),
    // ブレイクのスネア: 2・4 拍 + ゴーストノート (弱い 16 分) 2 種
    (
        "jc_brk_snare",
        ".:16 . . . x . . x@40 . x@45 . . x . . x@40",
    ),
    ("jc_brk_snare2", ".:16 . . . x . . . . . x@40 . x . x@35 ."),
    // ブラスの 8 分裏のスタブ
    (
        "jc_stab_off",
        ".:8 [1 3 5]:8 .:8 [1 3 5]:8 .:8 [1 3 5]:8 .:8 [1 3 5]:8",
    ),
    // 「タタ」(拍の裏と次の 16 分) を 2 拍目だけ 8 分の裏 1 つに: ..xx ..x. ..xx ..xx (16 分刻み、1 小節)
    (
        "jc_stab_push",
        ".:8 [1 3 5]:16 [1 3 5] .:8 [1 3 5]:8 .:8 [1 3 5]:16 [1 3 5] .:8 [1 3 5]:16 [1 3 5]",
    ),
];

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章)。型の表は多めの土台 (`SPACE_BUSY`)
const SPACE: SpaceDef = SpaceDef {
    at: &[
        (Part::Intro, 0.35),
        (Part::Verse, 0.35),
        (Part::Outro, 0.35),
        (Part::Build, 0.35),
        (Part::Break, 0.35),
    ],
    ..SPACE_BUSY
};

use crate::compose::form::{FormSec, FormTemplate, Role::*, Trick};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 4 回目「4. J-core」の表のとおり)。32 小節のドロップは 16 + 16。歌もの型の Part の読み方
/// (`FormDef::shape` = Song) のまま: A メロ = ヴァース、B メロ = ビルド、サビ・大サビ = ドロップ、間奏 = ブレイク、落ちサビ = Quiet。
/// 各セクションの中身は以前の実装のまま (サビのスーパーソーの層 + FM の芯・後半のブレイクの層とライド、間奏の前半はピアノの主題・
/// 後半は 16 分のアルペジオ、旋律の語尾の飾り)。B メロ → サビの無音は以前の `FormDef::gap` (0.4) の確率。
/// 型 2 のブレイク明けのビルドはビルドの編曲 (`Trick::Build`: キックのフェードイン・スネアロール)、型 1 の落ちサビは最後の
/// 4 小節をスネアロールにして大サビへ (`Trick::Roll`)
const FORMS: &[FormTemplate] = &[
    // 型 1: 歌もの・アニソン構成型 (約 70 %)。大サビは必ず半音〜全音上げる (`Trick::Lift`)
    FormTemplate {
        weight: 0.7,
        arc: Arc::Epic,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ (高速リフ)",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (4, 4),
                // 歌もの型は DJ 用のセットアップを付けず、高速リフのイントロから (issue #13)
                tricks: &[Trick::Setup(0)],
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "A メロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                ..S
            },
            // 表は 8 が 7 割・16 が 3 割だが 8 だけ (表の 4 節では B メロは 8 小節が締まりよく収まるとあるのと以前の歌もの型。16 小節の
            // B メロは 1 小節 1 音のロングトーン (共通の `pre_chorus`) が上端で 5 回同じ高さに並ぶ曲が出る。docs/genres/j-core.md 4 章)
            FormSec {
                part: Part::Build,
                name: "B メロ",
                bars: &[(8, 1.0)],
                energy: (4, 4),
                gap: 0.4,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "サビ",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "間奏",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Quiet,
                name: "落ちサビ",
                bars: &[(8, 0.6), (16, 0.4)],
                energy: (3, 3),
                tricks: &[Trick::Roll],
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "大サビ",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                tricks: &[Trick::Lift],
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (2, 4),
                ..S
            },
        ],
    },
    // 型 2: クラブ / ハード・レイヴ寄り (約 30 %)。転調は以前の確率 (`HarmonyDef::lift`)
    FormTemplate {
        weight: 0.3,
        arc: Arc::Two,
        secs: &[
            // 硬いキック・ベース・FX (イントロのアルペジオと主旋律の断片、パッドを抜く)
            FormSec {
                part: Part::Intro,
                name: "イントロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (4, 4),
                plays: Some(&[Kick, Bass, Hat, Clap, Fx]),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "ドロップ 1 (リフ / キック)",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "メロディック・ブレイク",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (2, 3),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルド",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (4, 4),
                gap: 0.4,
                tricks: &[Trick::Build],
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "クライマックス (サビ)",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            // キックだけへ
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                plays: Some(&[Kick, Fx]),
                ..S
            },
        ],
    },
];
