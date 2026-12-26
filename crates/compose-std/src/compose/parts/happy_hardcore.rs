//! happy-hardcore から上げた部品 (定義の土台 [`BASE`]・ピアノのリフ・ブレイクビーツの層・レイヴのスタブ・トラック)。
//! 使うジャンル: happy-hardcore・breakbeat-hardcore (定義の大半を借りる)。ジャンルの説明は genre/happy_hardcore.rs

use crate::compose::genre::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    GenreDef, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo, Motion, OFF,
    OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley, VaryDef,
};
use crate::compose::melody::{Contour, Figure, Motion as M, Op::*, Style};
use crate::compose::sound::{adsr, drum, duck, fx, sidechain, synth};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Follow;
use crate::score::Scale::*;
use crate::synth::{DrumKind, DrumKit, Preset};

/// happy-hardcore と breakbeat-hardcore の定義の土台 (名前・テンポ・調・音量・`rework` は各ジャンルが書く)
pub const BASE: GenreDef = GenreDef {
    group: crate::compose::genre::Group::Hardcore,
    family: Family::Dance,
    mood_scales: &[Lydian, Major, Mixolydian, Minor],
    themes: &[
        ("festival", 3.0),
        ("fantasy", 2.0),
        ("adventure", 1.5),
        ("race", 1.0),
    ],
    feel_energy: 0.8,
    theme: crate::compose::melody::ThemeDef {
        // 半分ほどの曲は休符のあとから入る (docs/melody.md 6.23)
        rest_in: 0.7,
        style: &HAPPY,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.6,
        line: crate::compose::melody::Line {
            arc: 0.85,
            gap_fill: 0.85,
        },
        stair: 0.85,
        climaxes: &[(0.5, 0.85), (0.5, 0.85), (0.25, 0.5)],
        // 反復の単位を原型の形のまま写す (docs/melody_issues_plan.md M1)
        keep_shape: 0.8,
        // 主題の後半の展開: 持ち上げ・応答 (docs/melody_issues_plan.md M4)
        second: &[
            (crate::compose::melody::Second::Tail, 0.0),
            (crate::compose::melody::Second::Lift, 0.3),
            (crate::compose::melody::Second::Answer, 0.25),
            (crate::compose::melody::Second::Both, 0.45),
        ],
        // 2 回目以降のドロップの後半 4 小節を、食いか応答で変える (docs/melody_issues_plan.md M5)
        drop_vary: &[
            (crate::compose::melody::DropVary::Keep, 0.2),
            (crate::compose::melody::DropVary::Push, 0.4),
            (crate::compose::melody::DropVary::Answer, 0.4),
        ],
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: crate::compose::genre::Shape::Song,
        intro: (0.2, 0.5, 0.3),
        gap: 0.4,
        // サビの前はスネアロールが主
        gap_fills: &[
            (GapFill::Snare, 0.7),
            (GapFill::Kick, 0.2),
            (GapFill::Swell, 0.1),
        ],
        long_swell: false,
        // 歌もの型: ヴァース (ピアノ) → サビ (リード)、ピアノのブレイク (8〜16) → スネアロール → サビ
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.35),
                (Arc::Three, 0.15),
                (Arc::Early, 0.2),
                (Arc::Epic, 0.3),
            ],
            verse16: 0.5,
            build16: 0.0,
            fake: 0.0,
            double: 0.3,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            valleys: &[(Valley::Br8, 0.6), (Valley::Br16, 0.4)],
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
        // 裏打ちが主 (ハッピーハードコアの弾むベース)。4 分間隔だけの型 (8 分裏) に偏らないよう、16 分の裏・ギャロップ・
        // ローリングを混ぜる
        bass: &[
            "bass_off",
            "bass_off16",
            "bass_gallop16",
            "bass_off16",
            "bass_roll",
        ],
        sparse: &["bass_off16", "bass_gallop16"],
        dense: ("bass_off16", "bass_roll"),
        fill: 0.4,
        accent_scale: 0.8,
        // 区切りのフィル: 推測: タムは使わない (ブレイクビーツの刻みがフィルを兼ねる)
        fills: &[
            ("fill", 0.45),
            ("fill_cut", 0.55),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("8th", 0.4), ("332", 0.3), ("stop", 0.3)],
        drums: Some([HAT16, HAT8, CLAP, OFF, &["perc_trance", "perc_trance2"]]),
        setup_bass: "bass_off16",
        // ピアノのリフ (8 分裏 / 16 分のロール / 3+3+2) の 1 小節目 (ヴァース・サビは [`riff`] が 4 小節の組で置く)
        chords: &["hh_pno_off_a", "hh_pno_roll_a", "hh_pno_332_a"],
        arp: &["arp_updown", "arp_up"],
        perc: &["perc_trance"],
        intro_bass: &[("bass_off16", 0.6), ("bass_gallop16", 0.4)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("push", 0.25), ("slow", 0.15)],
        colors: &[
            ("secondary dominant", 0.4),
            ("borrowed bVI-bVII", 0.3),
            ("dorian IV", 0.3),
        ],
        dim: 0.05,
        sus: 0.3,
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
        hook_colors: 0.3,
        // 最後のサビの前で半音・全音上げる (セクションの頭。ユーザーの決定: 転調は happy / UK hardcore のサビ前だけ)
        lift: Lift::Chance(0.4),
        lift_semis: &[1, 2],
        lift_m3: false,
        // 一時転調はしない (転調はサビ前の上げだけ、という指定)
        away: 0.0,
        diatonic: false,
        iv_over_v: true,
        build_no_dim: true,
        sus_seven: false,
    },
    progs: ProgDef {
        // I–V–vi–IV、vi–IV–I–V、I–vi–IV–V、IV–V–iii–vi (docs/new_genres.md N3.3)。答えは最後の小節だけ変える
        // (ターンアラウンド。ユーザーの仕様 2: 8・16 小節ごとに、進行の最後の小節だけ解決の仕方を変える)
        major: &[
            ("1 | 5 | 6 | 4", "1 | 5 | 6 | 4 5"),
            ("6 | 4 | 1 | 5", "6 | 4 | 1 | 4 5"),
            ("1 | 6 | 4 | 5", "1 | 6 | 4 | 4 5"),
            ("4 | 5 | 3 | 6", "4 | 5 | 3 | 5"),
        ],
        minor: &[
            ("6 | 7 | 1 | 1", "6 | 7 | 1 | 5(maj)"),
            ("1 | 6 | 3 | 7", "1 | 6 | 3 | 5(maj)"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Hardcore,
        // キット hardcore の終点 56 Hz (MIDI 33.3) から主音へ
        kick_tune: KickTune::Root(33.3),
        chimes: (12, 26.0, -2.0, 0.9, 0.35),
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(5.0),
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
            chord_motions: &[Mo::M(Motion::Chorus), Mo::Off],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Warm],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm],
        },
        lead_layers: None,
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.55,
            backbeat: Backbeat::Clap,
            hat_tone: 0.75,
            hat_vol: 0.13,
            hat_lp: 0.0,
            // 裏のオープンハットを前に
            ohat_vol: 0.18,
            notch: false,
        },
        swing: None,
        ghost: false,
        // 909 の金物 (本物のシンバルの録音) の型。ブレイクのスネア (`brk`) は `tracks` で替える (docs/sound_issues_plan.md「P8b」)
        live: &[
            DrumKind::Hat,
            DrumKind::OpenHat,
            DrumKind::Crash,
            DrumKind::Ride,
        ],
        drum_clash: &[],
        lead_alt: &[],
        classic: None,
        lead_harm: None,
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7、docs/genres/happy-hardcore.md の末尾の章)
        share: Some(&SHARE),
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
        // 展開の直前の合いの手 (オケヒ) は使わない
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
        mixed: Some(mixed),
        finish: None,
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        instruments: None,
        orch: None,
    },
    // ピアノ: ヴァース・サビはリフ (2 小節のループ + 4 小節目の変化 + 最後の小節のターンアラウンド) のまま作り直さない
    // (合いの手・食いも入れない。ループの形を崩すため)。ブレイクはストライドか分散
    backing: Some(&crate::compose::genre::BackingDef {
        verse: &[(
            (crate::compose::genre::SAME, crate::compose::genre::Block),
            1.0,
        )],
        drop: &[(
            (crate::compose::genre::SAME, crate::compose::genre::Block),
            1.0,
        )],
        brk: &[
            (("stride", crate::compose::genre::Stride), 0.5),
            (("eighth", crate::compose::genre::Spread), 0.5),
        ],
        arp: &[(("updown", 16), 0.4), (("up", 16), 0.3), (("oct", 16), 0.3)],
        ..crate::compose::genre::BackingDef::DEFAULT
    }),
    peak_tension: 1.0,
    ..GenreDef::DEFAULT
};

/// 主旋律: 歌える線 (1 小節 4〜8 音、順次が主、問いと答え)。jcore より音数を少なく、8 分と 4 分が主
static HAPPY: Style = Style {
    cells: &[
        "x-x-x-x-x---x---",
        "x---x-x-x-x-x---",
        "x-x-x---x-x-x-x-",
        "x---x---x-x-x---",
        "x-x---x-x---x---",
        "x---x-x---x-x-x-",
    ],
    tails: &["x-x-x-----------", "x---x-x-x-------", "x-x-x---x-------"],
    ends: &[],
    notes: (4, 8),
    strong: &[0, 8],
    max_leap: 5,
    lo: -3,
    hi: 8,
    p_app: 0.2,
    p_skip: 0.15,
    p_repeat: 0.1,
    max_run: 4,
    mutate: 0.4,
    bars: 2,
    pickup: 0.6,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.4), (4, 0.4), (6, 0.2)],
    pickup_mid: 0.3,
    contours: &[
        Contour::Arch,
        Contour::Rise,
        Contour::Wave,
        Contour::Descend,
        Contour::Valley,
    ],
    climax: (0.5, 0.85),
    forms: &[&[Same, Tail], &[Same, Seq], &[Same, Keep], &[Same, Tail]],
    figures: &[
        (Figure::Line, 0.7),
        (Figure::Arp, 0.15),
        (Figure::Pedal, 0.05),
        (Figure::Repeat, 0.1),
    ],
    p_oct: 0.1,
    leap_long: 0.5,
    step: 0.85,
    motions: &[
        (M::Chord, 0.35),
        (M::Guide, 0.25),
        (M::Common, 0.1),
        (M::Tension, 0.1),
        (M::Penta, 0.2),
    ],
    motion: M::Chord,
};

/// ヴァース: ピアノのリフを頭から、パッドを薄く。後半に (16 小節のヴァースだけ) アルペジオ
pub fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    riff(b, p, a, n);
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 1500.0);
    if n > 8 {
        let h = a + n / 2;
        b.put("arp", p.kit.arp, h, e - h);
    }
}

/// サビ: ピアノのリフ (パッセージは 1 オクターブ上) とスーパーソーの 8 分裏のスタブ (`stab`) を頭から、アルペジオは後半から
/// (山のブロックがあればそこ。最後は頭から)
pub fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n, e) = (s.at, s.bars, s.end());
    riff(b, p, a, n);
    b.put("stab", "hh_saw_off", a, n);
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

/// リードの候補: (プリセット, 重み, 音量)。明るい saw / 矩形 / フーバー
const LEADS: &[(Preset, f64, f32)] = &[
    (Preset::EuroLead, 0.4, 0.2),
    (Preset::SynthSquareLead, 0.3, 0.127),
    (Preset::HardHoover, 0.3, 0.211),
];
/// アルペジオの候補 (等確率): (プリセット, 音量)
const ARPS: &[(Preset, f32)] = &[
    (Preset::TrancePluck, 0.11),
    (Preset::Pluck, 0.13),
    (Preset::FmBell, 0.1),
];
/// ベースの候補 (等確率): (波形, 音量)。8 分裏の明るい矩形 / saw。矩形は基音が saw より 6 dB 大きく、同じ音量では
/// ベースが 4 dB 大きくなって曲全体の RMS が 0.85 dB 上がっていたので 0.3 → 0.2 (docs/genres/happy-hardcore.md 9 章)
const BASSES: &[(crate::synth::Wave, f32)] = &[
    (crate::synth::Wave::Square, 0.2),
    (crate::synth::Wave::Saw, 0.3),
];

/// ピアノのリフ (ハードコア系の共通の部品。ユーザーの仕様 2・3。docs/genres/happy-hardcore.md 12 章): (型の名前, [1・3 小節目,
/// 2 小節目, 4 小節目, セクションの最後の小節])。跳ねる和音の塊 (スタブ、3 声 `[1 3 5]`、follow: chord_near) と、次の
/// 和音へつなぐ単音の短いパッセージ。発音の多くは裏 (8 分裏・16 分の食い) だが、どの小節も 1 拍目 (コードの変わり目) に
/// 着地する。2 小節のループ (1・2 小節目) を基本に、4 小節目は後半 (3〜4 拍目) を 1 オクターブ上へ上がる経過音に、
/// セクションの最後の小節は次のセクションへ駆け上がるターンアラウンドにする。サビはパッセージを 1 オクターブ上で鳴らす ([`passages`])
pub const PIANO_RIFFS: &[(&str, [&str; 4])] = &[
    // 8 分裏の跳ね: x.x.x.x.x (1 拍目 + 裏 4 つ)
    (
        "hh_pno_off",
        [
            "[1 3 5]:8 [1 3 5] . [1 3 5] . [1 3 5] . [1 3 5]",
            "[1 3 5]:8 . . [1 3 5] . [1 3 5] .:16 3 5 8",
            "[1 3 5]:8 . . [1 3 5] 8:16 10 12 10 12:8 10:16 8",
            "[1 3 5]:8 . [1 3 5] . 1:16 3 5 8 10 8 12:8",
        ],
    ),
    // 16 分のロール: x.xx.xx. を 2 回
    (
        "hh_pno_roll",
        [
            "[1 3 5]:16 . [1 3 5] [1 3 5] . [1 3 5] [1 3 5] . [1 3 5] . [1 3 5] [1 3 5] . [1 3 5] [1 3 5] .",
            "[1 3 5]:16 . [1 3 5] [1 3 5] . [1 3 5] [1 3 5] . [1 3 5] . . [1 3 5] 1 3 5 8",
            "[1 3 5]:16 . [1 3 5] [1 3 5] . [1 3 5] [1 3 5] . 8 10 12 10 12 10 8 5",
            "[1 3 5]:16 . [1 3 5] [1 3 5] . [1 3 5] [1 3 5] . 3 5 8 10 12 10 8 12",
        ],
    ),
    // 3+3+2: x..x..x. を 2 回
    (
        "hh_pno_332",
        [
            "[1 3 5]:16 . . [1 3 5] . . [1 3 5] . [1 3 5] . . [1 3 5] . . [1 3 5] .",
            "[1 3 5]:16 . . [1 3 5] . . [1 3 5] . [1 3 5] . . [1 3 5] . 5 8 10",
            "[1 3 5]:16 . . [1 3 5] . . [1 3 5] . 8 . 10 12 . 10 8 5",
            "[1 3 5]:16 . . [1 3 5] . . [1 3 5] . 5 8 10 12 10 8 10 12",
        ],
    ),
];

/// リフの小節の接尾辞 ([`PIANO_RIFFS`] の並び)
const RIFF_BARS: [&str; 4] = ["a", "b", "c", "t"];

/// リフの 1 小節を、和音のスタブ (単音を休符にしたもの) と単音のパッセージ (和音を休符にしたもの) に分ける。
/// パッセージは follow: chord_scale で鳴らす (借用和音・セカンダリードミナント・短調の V の上でもスケールの音だけ:
/// `melody_stays_in_scale`)。パッセージが無ければ None
fn split_riff(text: &str) -> (String, Option<String>) {
    let (mut chord, mut run, mut in_chord, mut has_run) = (vec![], vec![], false, false);
    for tok in text.split(' ') {
        let (body, dur) = tok.split_once(':').unwrap_or((tok, ""));
        let rest = if dur.is_empty() {
            ".".to_string()
        } else {
            format!(".:{dur}")
        };
        in_chord |= body.starts_with('[');
        if in_chord {
            // 和音は閉じ括弧の 1 つで休符にする (音価は閉じ括弧に付く)
            chord.push(tok.to_string());
            if body.ends_with(']') {
                run.push(rest);
                in_chord = false;
            }
        } else if body == "." {
            chord.push(tok.to_string());
            run.push(tok.to_string());
        } else {
            chord.push(rest);
            run.push(tok.to_string());
            has_run = true;
        }
    }
    (chord.join(" "), has_run.then(|| run.join(" ")))
}

/// ピアノのリフの clip を登録する (和音 `<型>_<a|b|c|t>`、パッセージ `fill_<型>_<..>_run`。パッセージは和音の配置に重ねる
/// つなぎの飾りなので、展開の格子の検査 `four_bar_grid` などが飾りとして扱う `fill` で始める)
pub fn riff_notes(b: &mut Builder) {
    for (name, bars) in PIANO_RIFFS {
        for (k, text) in RIFF_BARS.iter().zip(bars) {
            let (chord, run) = split_riff(text);
            b.notes(&format!("{name}_{k}"), &chord);
            if let Some(run) = run {
                b.notes(&format!("fill_{name}_{k}_run"), &run);
            }
        }
    }
}

/// ピアノのリフ (和音のスタブ) を `a` から `n` 小節置く: 4 小節の組 a b a c (2 小節のループ + 4 小節目の変化) を
/// 繰り返し、セクションの最後の小節はターンアラウンド (t)。単音のパッセージは [`passages`] が後で重ねる
pub fn riff(b: &mut Builder, p: &Plan, a: u32, n: u32) {
    let fam = p.kit.chords.trim_end_matches("_a");
    for i in 0..n {
        let k = if i + 1 == n && n >= 4 {
            "t"
        } else {
            ["a", "b", "a", "c"][i as usize % 4]
        };
        b.put("chords", &format!("{fam}_{k}"), a + i, 1);
    }
}

/// リフの単音のパッセージ (`Hooks::mixed`): ピアノのリフの小節に、パッセージ (`fill_<型>_<..>_run`) を同じトラックに
/// follow: chord_scale で重ねる。バッキングの作り直し (`backing`) の後に置くのは、和音の配置の後ろに並べるため
/// (配置の並びで展開の連なりを見る検査 `four_bar_grid` が、同じ小節の重ねを飾りとして飛ばせる)。ヴァースでは
/// 1 オクターブ下げて和音と同じ音域に、サビでは下げずに 1 オクターブ上で鳴らす (ユーザーの仕様 3: サビや折り返しで
/// 1 オクターブ上へ上げる。単音なので和音の跳躍の検査 `chord_parts_move_smoothly` には掛からない。和音を上げると、
/// ヴァースからの変わり目でトップノートが 9〜11 半音跳ぶ)
fn passages(b: &mut Builder, p: &Plan) {
    let Some(t) = b.tracks.iter().find(|t| t.name == "chords") else {
        return;
    };
    let put: Vec<(String, u32)> = t
        .clips
        .iter()
        .filter(|pl| pl.param.is_none())
        .flat_map(|pl| {
            (pl.at.bar..pl.at.bar + pl.loops).map(move |bar| (format!("fill_{}_run", pl.clip), bar))
        })
        .filter(|(run, _)| b.clips.contains_key(run))
        .collect();
    for (clip, bar) in put {
        let drop = p
            .secs
            .iter()
            .any(|s| s.part == Part::Drop && (s.at..s.end()).contains(&bar));
        b.place(
            "chords",
            crate::score::Placement {
                clip,
                at: crate::score::Pos::bar(bar),
                loops: 1,
                transpose: 0,
                octave: if drop { 0 } else { -1 },
                follow: Follow::ChordScale,
                param: None,
                ahead: 0.0,
            },
        );
    }
}
/// サビの直前の区切りの小節 (サビでないセクションの最後の小節で、次がサビ)
pub fn fill_bars(p: &Plan) -> Vec<u32> {
    p.secs
        .windows(2)
        .filter(|w| w[1].part == Part::Drop && !matches!(w[0].part, Part::Drop | Part::Setup))
        .map(|w| w[0].end() - 1)
        .collect()
}

/// ブレイクビーツの層: `parts` のセクションでキックが 4 つ打ち (`four`) の小節に、ブレイクのスネア (`brk` の型 `pat`) を
/// 重ね、サビの直前の区切りの小節は 1 小節のチョップのフィル (`chop`) にする。キックは替えない (jcore はキックを
/// ブレイクの型に替える。ここは 4 つ打ちのまま上に乗せる)。展開の直前のリズム変化の小節 (`four` でない) には層を置かない
pub fn breakbeat(b: &mut Builder, p: &Plan, pat: &str, parts: &[Part], chop: &str) {
    let fills = fill_bars(p);
    let spans: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| parts.contains(&s.part))
        .map(|s| (s.at, s.end()))
        .collect();
    let bars: Vec<u32> = four_bars(b)
        .into_iter()
        .filter(|bar| !fills.contains(bar) && spans.iter().any(|&(a, e)| (a..e).contains(bar)))
        .collect();
    for bar in bars {
        b.put("brk", pat, bar, 1);
    }
    for bar in fills {
        b.put("brk", chop, bar, 1);
    }
}

/// キックが 4 つ打ち (`four`) の小節
pub fn four_bars(b: &Builder) -> Vec<u32> {
    b.tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .filter(|pl| pl.param.is_none() && pl.clip == "four")
        .flat_map(|pl| pl.at.bar..pl.at.bar + pl.loops)
        .collect()
}

/// 主旋律を置いた後 (`Hooks::mixed`): 鍵盤の経過句 ([`passages`]) と、ロールのあるビルドの vox ([`build_vox`])
fn mixed(b: &mut Builder, p: &Plan) {
    passages(b, p);
    build_vox(b, p);
}

/// 鍵盤の断片のロールがあるビルド (雛形の `Trick::Build` の行) で、vox (ロングトーン) を 3 dB 下げ、次のセクションの頭で戻す。
/// 歌もの型の vox は B メロの主役の大きさなので、そのままではロールに対して 2.4 dB しか下がらず主役を食う (`lead_stands_out`)
fn build_vox(b: &mut Builder, p: &Plan) {
    let Some(v) = b.tracks.iter().find(|t| t.name == "vox").map(|t| t.volume) else {
        return;
    };
    for s in p.secs.iter().filter(|s| {
        s.tpl
            .is_some_and(|t| t.has(crate::compose::form::Trick::Build))
    }) {
        let rolled = b
            .tracks
            .iter()
            .filter(|t| t.name == "keys" || t.name == "lead")
            .any(|t| {
                t.clips.iter().any(|c| {
                    c.param.is_none()
                        && crate::compose::stats::is_roll(&c.clip)
                        && (s.at..s.end()).contains(&c.at.bar)
                })
            });
        if !rolled {
            continue;
        }
        b.hold("vox", "volume", s.at, v * 0.7);
        if s.end() <= p.bars {
            b.hold("vox", "volume", s.end(), v);
        }
    }
}

/// レイヴのスタブのアクセント (ユーザーの仕様 4 の折衷): イントロの最後の小節、ブレイクの 4 小節ごとの頭、サビの直前の
/// 区切りの小節に、短い和音の 3 発 (`rave`、オルガンのスタブ)
pub fn rave_accents(b: &mut Builder, p: &Plan) {
    let mut bars = fill_bars(p);
    for s in &p.secs {
        match s.part {
            Part::Intro => bars.push(s.end() - 1),
            Part::Break => bars.extend((s.at..s.end()).step_by(4)),
            _ => {}
        }
    }
    bars.sort();
    bars.dedup();
    for bar in bars {
        b.put("rave", "fill_rave_hit", bar, 1);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // ブレイクビーツの層 (16 分、1 小節。キックの音は持たない): アーメン風 (2・4 拍 + 2 拍目の 4 つ目・3 拍目の 2 つ目・
    // 4 拍目の 4 つ目のゴースト) / 2 ステップ (2・4 拍 + 3 拍目の裏のゴースト) / 16 分で走る (2・4 拍 + 裏の 16 分のゴースト)
    ("hh_brk_amen", ".:16 . . . x . . x@45 . x@40 . . x . . x@45"),
    ("hh_brk_two", ".:16 . . . x . . . . . x@40 . x . . ."),
    (
        "hh_brk_roll",
        ".:16 . x@35 . x . x@35 x@40 . x@35 . . x . x@35 x@40",
    ),
    // ブレイクビーツのチョップのフィル (区切りの 1 小節、16 分): アーメン風の 2 拍 + 16 分で詰めるスネア
    (
        "fill_brk_chop",
        ".:16 . . . x . . x@45 . x@40 x . x x@60 x@70 x@85",
    ),
    // レイヴのスタブのアクセント (x..x..x. の 3 発 + 休み)
    ("fill_rave_hit", "[1 3 5]:16 . . [1 3 5] . . [1 3 5]:8 .:2"),
    // スーパーソーの 8 分裏のスタブ (サビ)
    (
        "hh_saw_off",
        ".:8 [1 3 5]:8 .:8 [1 3 5]:8 .:8 [1 3 5]:8 .:8 [1 3 5]:8",
    ),
];

/// 音程のあるパートのトラック (`Hooks::tracks`)。fm4 は使わない (jcore との違い)
pub fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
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
    let width = |amount: f32| fx!(Width { amount: amount });

    // ベース: 8 分裏の明るい矩形 / saw (1 オクターブ下のサインで胴)。キックでポンプ
    let (wave, vol) =
        *crate::compose::sound::pick_timbre(&mut Rng::new(p.seed, "hh-bass"), "bass", BASSES);
    b.track(
        "bass",
        synth(None, |s| {
            s.osc = wave;
            (s.sub, s.voices, s.glide) = (0.5, 1, 0.0);
            adsr(s, 0.002, 0.15, 0.6, 0.05);
            (s.filter.cutoff, s.filter.reso, s.filter.env, s.filter.decay) =
                (900.0, 0.15, 1.5, 0.1);
        }),
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 35.0,
                mid: -2.0,
                mid_freq: 300.0,
                lp: 5000.0
            }),
            sidechain(6.0, 8.0, 1.0, 60.0),
        ],
        (Follow::Root, -2),
    );

    b.track(
        "pad",
        synth(Some(Preset::WarmPad), |_| {}),
        0.08,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0
            }),
            hall(0.3),
            duck("kick", 0.6, 0.6),
            width(1.6),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド: エア / グラス (jcore の候補と同じ音量の倍率。専用の系列)
    let (pad2, pad2_gain) =
        *Rng::new(p.seed, "hh-pad2").pick(&[(Preset::AirPad, 1.0f32), (Preset::GlassPad, 0.75)]);
    b.track(
        "pad2",
        synth(Some(pad2), |s| {
            s.voices = 6;
            // フィルタの無いパッド (グラス) にもゆっくり揺れるローパスを掛ける (エアと同じ 8 拍周期。filter_moves_in_songs)
            if s.filter.mode == crate::synth::FilterMode::Off {
                (s.filter.mode, s.filter.cutoff) = (crate::synth::FilterMode::Lp, 6000.0);
            }
            if s.filter.lfo_depth == 0.0 {
                (s.filter.lfo_depth, s.filter.lfo_period) = (0.3, 8.0);
            }
        }),
        0.06 * pad2_gain,
        0.1,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            duck("kick", 0.4, 0.6),
            width(1.6),
        ],
        (Follow::ChordNear, 1),
    );

    // ピアノのスタブ (伴奏の主役。主旋律より 4 dB 以上小さく: lead_stands_out): M1 風のハウスピアノを短く明るく。
    // コーラスで左右に広げ、キックで軽くポンプ
    b.track(
        "chords",
        synth(Some(Preset::HousePiano), |s| {
            adsr(s, 0.001, 0.5, 0.05, 0.15);
            s.voices = 12;
        }),
        0.085,
        -0.1,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: 1.5,
                mid2_freq: 2500.0
            }),
            fx!(Chorus {
                mix: 0.4,
                phase: 0.5
            }),
            width(1.8),
            sidechain(5.0, 6.0, 1.0, 120.0),
        ],
        (Follow::ChordNear, 0),
    );

    // スーパーソーのスタブ (サビの 8 分裏)
    b.track(
        "stab",
        synth(Some(Preset::HardSawStab), |_| {}),
        0.09,
        0.1,
        vec![
            fx!(Eq {
                hp: 300.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            fx!(Chorus {
                mix: 0.5,
                phase: 0.5
            }),
            width(2.0),
            sidechain(7.0, 6.0, 1.0, 150.0),
        ],
        (Follow::ChordNear, 0),
    );

    let (pre, vol) = *Rng::new(p.seed, "hh-arp").pick(ARPS);
    b.track(
        "arp",
        synth(Some(pre), |s| s.voices = 6),
        vol,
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
            width(1.6),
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

    // リード: saw / 矩形 / フーバー (専用の系列)
    let mut r = Rng::new(p.seed, "hh-lead");
    let ws: Vec<(usize, f64)> = LEADS.iter().enumerate().map(|(i, c)| (i, c.1)).collect();
    let (pre, _, vol) = *crate::compose::sound::timbre("lead", LEADS, *r.weighted(&ws), |c| c.2);
    let hoover = pre == Preset::HardHoover;
    let mut chain = vec![fx!(Eq {
        hp: 250.0,
        mid2: 2.0,
        mid2_freq: 3000.0
    })];
    if hoover {
        // フーバーは歪みとコーラスで厚く (preset_plan.md 4.3)
        chain.push(fx!(Drive {
            amount: 2.0,
            mix: 0.3
        }));
        chain.push(fx!(Chorus {
            mix: 0.5,
            phase: 0.5
        }));
    }
    chain.extend([
        sidechain(4.0, 4.0, 2.0, 120.0),
        fx!(Delay {
            time: 0.75,
            feedback: 0.3,
            mix: 0.15,
            lowcut: 400.0
        }),
        hall(0.15),
    ]);
    b.track(
        "lead",
        synth(Some(pre), |_| {}),
        vol,
        0.0,
        chain,
        (Follow::None, lo),
    );

    // オクターブ上の重ね: 矩形を混ぜた明るいプラック / トランスのプラック (専用の系列)
    let (inst, vol) = if Rng::new(p.seed, "hh-lead2").chance(0.5) {
        let i = synth(Some(Preset::Pluck), |s| {
            adsr(s, 0.001, 0.3, 0.0, 0.15);
            (s.osc2, s.osc2_level) = (crate::synth::Wave::Square, 0.3);
            s.voices = 4;
            s.filter.cutoff = 2500.0;
        });
        (i, 0.2)
    } else {
        let i = synth(Some(Preset::TrancePluck), |s| {
            adsr(s, 0.001, 0.3, 0.0, 0.2);
            s.voices = 4;
            s.filter.cutoff = 2500.0;
        });
        (i, 0.18)
    };
    b.track(
        "lead2",
        inst,
        vol,
        0.2,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -3.0,
                high_freq: 8000.0
            }),
            width(1.6),
            sidechain(4.0, 4.0, 2.0, 120.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの主題): グランドピアノ / ハウスピアノ
    let pno = *Rng::new(p.seed, "hh-keys").pick(&[Preset::GrandPiano, Preset::HousePiano]);
    b.track(
        "keys",
        synth(Some(pno), |_| {}),
        0.3,
        -0.1,
        vec![
            fx!(Eq {
                hp: 120.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            width(1.4),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.15,
                lowcut: 400.0
            }),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ロングトーン (ビルド): ストリングス / クワイア (jcore の候補と同じ音量の倍率。専用の系列)
    let (vox, vox_gain) =
        *Rng::new(p.seed, "hh-vox").pick(&[(Preset::StringPad, 1.0f32), (Preset::ChoirPad, 1.4)]);
    b.track(
        "vox",
        synth(Some(vox), |s| adsr(s, 0.12, 0.6, 0.85, 0.5)),
        0.16 * vox_gain,
        0.0,
        vec![fx!(Eq { hp: 300.0 }), hall(0.3)],
        (Follow::None, lo),
    );

    // ブレイクビーツの層 (`breakbeat` が置く): キット break の明るく短いスネアとゴーストノート。4 つ打ちのキックの上に重ねる
    // ので、キックの音は持たない (低域はキットの 4 つ打ちとベースに任せる)。部品の変種は専用の系列
    let var = Rng::new(p.seed, "hh-brk-var").below(crate::synth::DRUM_VARS as usize) as u8;
    b.track(
        "brk",
        drum(DrumKind::Snare, |d| {
            (d.kit, d.tone, d.var, d.live) = (DrumKit::Break, 0.7, var, true)
        }),
        0.16,
        -0.05,
        vec![fx!(Eq {
            hp: 200.0,
            mid2: -3.0,
            mid2_freq: 5000.0
        })],
        (Follow::None, 0),
    );

    // レイヴのスタブ (アクセント): M1 風のオルガンを短く。和音は平行に動かす (follow: chord)
    b.track(
        "rave",
        synth(Some(Preset::HouseOrgan), |s| adsr(s, 0.001, 0.2, 0.0, 0.1)),
        0.08,
        0.15,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: 1.5,
                mid2_freq: 1500.0
            }),
            width(1.6),
            fx!(Delay {
                time: 0.75,
                feedback: 0.25,
                mix: 0.15,
                lowcut: 400.0
            }),
        ],
        (Follow::Chord, 0),
    );

    riff_notes(b);
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

/// 残響の共有の値。`scale` は前のトラックのリバーブと残響の大きさを揃える倍率 (クラップ・スネアのような短い打音と、速いテンポのリード・鍵盤は、同じ量だと共有の方が 2〜5 dB 大きい)
/// パッドのリバーブは後ろのダッキングで残響ごと沈むので、`own` で自前に残す (共有すると尾が沈まない)
const SHARE: crate::compose::sound::space::ShareDef = crate::compose::sound::space::ShareDef {
    scale: &[
        ("clap", 0.58, 1.0),
        ("snare", 0.71, 1.0),
        ("lead", 0.8, 1.0),
        ("keys", 0.74, 1.0),
    ],
    own: &[("pad", "reverb")],
    // ブレイクの鍵盤と、ブレイク + ビルドの歌メロ (歌はビルドで戻る) の上の空気 (docs/genres/happy-hardcore.md の末尾)
    shimmer: &[
        ("keys", 0.4, &[crate::compose::Part::Break]),
        (
            "vox",
            0.4,
            &[crate::compose::Part::Break, crate::compose::Part::Build],
        ),
    ],
    ..crate::compose::sound::space::ShareDef::STD
};
