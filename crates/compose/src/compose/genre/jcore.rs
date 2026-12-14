//! ジャンル jcore (J-core) の値 (登録簿の項目。docs/plugins.md 3.4)
//!
//! 164〜174 BPM の速い 4 つ打ち。音程のあるパートの主役は 4 オペレータ FM の音源プラグイン `fm4` で、エレピ・ベル・
//! FM ベース・ブラス・リードをこのファイルの関数 (`fm_*`) で作る (パッドとロングトーンだけ既存のシンセ)。
//! 構成はダンス系の文法で、ブレイクを FM エレピの主題、ドロップをブラスの裏打ちのスタブとベルのアルペジオの上の
//! FM リードにする。ベースは 8 分裏 / 裏のオクターブ跳躍 (`bass_off_oct`) / ローリング

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef,
};
use crate::compose::melody::{Contour, Figure, Motion as M, Op::*, Style};
use crate::compose::sound::{adsr, duck, fx, rave_orch, sidechain, synth};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Instrument};
use crate::synth::{DrumKind, DrumKit, Preset};

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("jcore"),
    label: "J-Core",
    aliases: &["j-core"],
    genre: Some(Genre::JCore),
    group: super::Group::Hardcore,
    seed_salt: 14,
    // 160〜180 が定番。配信向けに低い側。ユーロビート・チップチューン (〜160) とは下の端で OVERLAP_STEP 以内
    bpm: (164.0, 174.0),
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
        intros: &[
            (IntroKind::DrumsFirst, 0.4),
            (IntroKind::Standard, 0.4),
            (IntroKind::FilterOpen, 0.2),
        ],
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
        // IV→V→iii→vi の下降と、vi→IV→V→I の上昇が軸 (アニメ・ゲーム音楽の語法)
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
        // 重ねの層は既存のシンセなので使わない (FM の統一感)
        lead_layers: None,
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
        rework: None,
        arranged: None,
        mixed: None,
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
    contours: &[Contour::Arch, Contour::Rise, Contour::Wave, Contour::Rise],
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
pub(crate) fn fm_epiano() -> Instrument {
    fm("algo: 5, voices: 8, key_scale: 0.5, \
        op1_ratio: 14, op1_level: 0.22, op1_attack: 0.001, op1_decay: 0.35, op1_sustain: 0, op1_release: 0.2, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 2.8, op2_sustain: 0.15, op2_release: 0.5, \
        op3_ratio: 1, op3_level: 0.4, op3_attack: 0.001, op3_decay: 1.2, op3_sustain: 0.1, op3_release: 0.4, \
        op4_ratio: 1, op4_level: 0.8, op4_attack: 0.001, op4_decay: 2.4, op4_sustain: 0.2, op4_release: 0.5")
}

/// FM ベル: 非整数の比率で金属的な倍音。余韻は長め、高い音はキースケールで丸める
pub(crate) fn fm_bell() -> Instrument {
    fm("algo: 5, voices: 6, key_scale: 0.6, \
        op1_ratio: 3.5, op1_level: 0.45, op1_attack: 0.001, op1_decay: 1.2, op1_sustain: 0, op1_release: 0.6, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 2.0, op2_sustain: 0, op2_release: 0.8, \
        op3_ratio: 7.07, op3_level: 0.2, op3_attack: 0.001, op3_decay: 0.6, op3_sustain: 0, op3_release: 0.3, \
        op4_ratio: 2, op4_level: 0.45, op4_attack: 0.001, op4_decay: 1.0, op4_sustain: 0, op4_release: 0.4")
}

/// FM ベース: フィードバックで鋸歯に近い芯 + 音の頭だけ明るい (変調の包絡が速く落ちる)。下にサインの 1 オクターブ下
pub(crate) fn fm_bass() -> Instrument {
    fm("algo: 5, voices: 2, feedback: 0.45, \
        op1_ratio: 1, op1_level: 0.55, op1_attack: 0.001, op1_decay: 0.18, op1_sustain: 0.2, op1_release: 0.05, \
        op2_ratio: 1, op2_level: 0.9, op2_attack: 0.001, op2_decay: 0.6, op2_sustain: 0.8, op2_release: 0.04, \
        op3_ratio: 1, op3_level: 0, \
        op4_ratio: 0.5, op4_level: 0.6, op4_attack: 0.001, op4_decay: 1, op4_sustain: 1, op4_release: 0.04")
}

/// FM ブラス: 変調がキャリアより少し遅く立ち上がって明るくなる (吹き込み)。2 対を僅かにずらして厚く (対の中は同じ比率。
/// 対の中でずらすと差の周波数 (数十 Hz) の側帯波が出る)
pub(crate) fn fm_brass() -> Instrument {
    fm("algo: 5, voices: 6, feedback: 0.3, key_scale: 0.3, \
        op1_ratio: 1, op1_level: 0.5, op1_attack: 0.03, op1_decay: 0.3, op1_sustain: 0.55, op1_release: 0.12, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.008, op2_decay: 0.5, op2_sustain: 0.85, op2_release: 0.12, \
        op3_ratio: 1.004, op3_level: 0.45, op3_attack: 0.035, op3_decay: 0.3, op3_sustain: 0.5, op3_release: 0.12, \
        op4_ratio: 1.004, op4_level: 0.9, op4_attack: 0.01, op4_decay: 0.5, op4_sustain: 0.85, op4_release: 0.12")
}

/// FM リード: ((フィードバックの鋸歯 → 2 倍) + 1 倍) → キャリア。明るく芯があり、ビブラートを浅く
pub(crate) fn fm_lead() -> Instrument {
    fm(
        "algo: 4, voices: 2, feedback: 0.55, key_scale: 0.3, vib_depth: 0.12, vib_rate: 5.5, \
        op1_ratio: 1, op1_level: 0.5, op1_attack: 0.002, op1_decay: 0.4, op1_sustain: 0.6, op1_release: 0.15, \
        op2_ratio: 2, op2_level: 0.3, op2_attack: 0.002, op2_decay: 0.3, op2_sustain: 0.5, op2_release: 0.15, \
        op3_ratio: 1, op3_level: 0.3, op3_attack: 0.002, op3_decay: 0.5, op3_sustain: 0.6, op3_release: 0.15, \
        op4_ratio: 1, op4_level: 1, op4_attack: 0.003, op4_decay: 0.6, op4_sustain: 0.85, op4_release: 0.15",
    )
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

    b.track(
        "bass",
        fm_bass(),
        0.5,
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
    b.track(
        "pad2",
        synth(Some(Preset::AirPad), |s| s.voices = 6),
        0.06,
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

    // コード: FM ブラスの裏打ちのスタブ。キックでポンプ
    b.track(
        "chords",
        fm_brass(),
        0.14,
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

    // アルペジオ: FM ベル
    b.track(
        "arp",
        fm_bell(),
        0.12,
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

    // リード: FM リード (2/3) / FM ブラス (1/3)
    let (inst, vol) = if rng.chance(0.65) {
        (fm_lead(), 0.2)
    } else {
        (fm_brass(), 0.22)
    };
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

    // オクターブ上の重ね: FM ベル
    b.track(
        "lead2",
        fm_bell(),
        0.11,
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

    // 鍵盤 (ブレイクの主題): FM エレピ
    b.track(
        "keys",
        fm_epiano(),
        0.4,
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

    // ロングトーン (ビルド): ストリングスのパッド
    b.track(
        "vox",
        synth(Some(Preset::StringPad), |s| {
            adsr(s, 0.1, 0.8, 0.9, 0.4);
        }),
        0.16,
        0.0,
        vec![fx!(Eq { hp: 300.0 }), hall(0.3)],
        (Follow::None, lo),
    );

    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

const PATTERNS: &[(&str, &str)] = &[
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
