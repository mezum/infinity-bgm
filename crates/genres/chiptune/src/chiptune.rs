//! ジャンル chiptune の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    ArrangeDef, Backbeat, ChainDef, DrumMix, Echo, Family, FormDef, GapFill, Genre, GenreDef,
    GenreId, HarmonyDef, Hooks, IntroKind, Inversion, KickTune, Lift, Mo, Motion, OutroKind, Perc,
    ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, VaryDef, Voice, lead_layers,
};
use crate::compose::Plan;
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::sound::{adsr, synth};
use crate::score::Scale::{self, *};
use crate::score::{Draft, Instrument};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::Preset;

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("chiptune"),
    label: "Chiptune",
    blurb: "ゲーム機の音源風 (140〜160 BPM)\n・矩形波・三角波・ノイズだけで鳴らす\n・2 本の矩形波の旋律とハモリ、三角波のベースで和音を表す\n・明るく跳ねる旋律",
    aliases: &[],
    genre: Some(Genre::Chiptune),
    group: super::Group::Retro,
    seed_salt: 5,
    bpm: (140.0, 160.0),
    family: Family::Chip,
    scales: &[
        (Scale::Major, 0.6),
        (Scale::Minor, 0.2),
        (Scale::Mixolydian, 0.2),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 0.9,
    // レトロゲーム
    themes: &[
        ("puzzle", 3.0),
        ("adventure", 1.5),
        ("fantasy", 1.5),
        ("action", 1.0),
        ("sports", 0.8),
    ],
    feel_energy: 0.0,
    theme: crate::compose::melody::ThemeDef {
        style: &CHIP,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.3,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.8,
        },
        stair: 0.85,
        // 反復の単位を原型の形のまま写す (docs/melody_issues_plan.md M1)
        keep_shape: 0.8,
        // 主題の後半の展開: 持ち上げ・応答 (docs/melody_issues_plan.md M4)
        second: &[
            (crate::compose::melody::Second::Tail, 0.0),
            (crate::compose::melody::Second::Lift, 0.3),
            (crate::compose::melody::Second::Answer, 0.25),
            (crate::compose::melody::Second::Both, 0.45),
        ],
        // 小節の動きの型: 和音をなぞる形・動かない音との往復・3 度の折れを多めに (割り当ては類推。docs/melody.md 6.27)
        moves: &[
            (crate::compose::melody::Move::Up, 0.8),
            (crate::compose::melody::Move::Down, 0.8),
            (crate::compose::melody::Move::Hill, 0.8),
            (crate::compose::melody::Move::Dip, 0.8),
            (crate::compose::melody::Move::Leap, 1.2),
            (crate::compose::melody::Move::Dive, 1.0),
            (crate::compose::melody::Move::PedalDown, 1.2),
            (crate::compose::melody::Move::PedalUp, 1.0),
            (crate::compose::melody::Move::ArpUp, 1.2),
            (crate::compose::melody::Move::ArpDown, 1.2),
            (crate::compose::melody::Move::FallThirds, 1.2),
            (crate::compose::melody::Move::ClimbThirds, 1.0),
        ],
        // 2 小節の区切りの息継ぎの置き方 (docs/melody.md 6.29)
        breath: crate::compose::melody::Breath::MIX,
        // 12 小節目の終わりは変えない (4 小節の頭の弱起が多くなりすぎないように)
        keep_ends: &[11],
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Loop,
        intro: (0.3, 0.6, 0.1),
        gap: 0.12,
        gap_fills: &[
            (GapFill::Snare, 0.5),
            (GapFill::Kick, 0.3),
            (GapFill::Swell, 0.2),
        ],
        long_swell: false,
        dance: None,
        intros: &[(IntroKind::Standard, 1.0)],
        outros: &[
            (OutroKind::Strip, 0.4),
            (OutroKind::Cadence, 0.35),
            (OutroKind::HalfTime, 0.25),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        bass: &["bass_oct", "tri_arp", "tri_root5", "tri_walk"],
        sparse: &["tri_arp", "tri_walk", "tri_root5"],
        dense: ("bass_oct", "tri_arp"),
        fill: 0.5,
        accent_scale: 0.8,
        // 区切りのフィル: 推測: タムは足さない (同時に鳴る声の数の決まり)
        fills: &[
            ("fill", 0.5),
            ("fill_cut", 0.5),
            ("fill_1", 0.4),
            ("fill_2", 0.2),
            ("fill_332", 0.4),
        ],
        accents: &[("8th", 0.4), ("332", 0.3), ("stop", 0.3)],
        // 2A03 の 3 声のドラムの型 (`chip_section`)
        drums: None,
        setup_bass: "bass_oct",
        chords: &[""],
        arp: &["arp_up", "arp_updown"],
        perc: &[""],
        intro_bass: &[("bass_off", 1.0)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("push", 0.4)],
        colors: &[
            ("borrowed bVI-bVII", 0.3),
            ("secondary dominant", 0.3),
            ("aug cliche", 0.2),
            ("V+", 0.2),
        ],
        dim: 0.15,
        sus: 0.35,
        builds: &[
            ("rising", 0.3),
            ("descending", 0.2),
            ("contrast", 0.15),
            ("fifths", 0.15),
            ("subdominant hold", 0.1),
            ("cliche", 0.1),
        ],
        // 三角波のベースが旋律的に動く
        inversion: Some(Inversion {
            p: 0.6,
            cap: 5,
            only: &[],
            skip: &[],
        }),
        // 0.6 → 0.5: 構成の雛形 (表の 96〜144 小節) で曲が 2 割短くなり、曲ごとの彩りの数 (主題 A の繰り返し・アウトロの
        // マリオ終止) が同じまま 8 小節あたりの密度が共通の上限 (0.9) を超えた (0.89 → 0.95。docs/genres/chiptune.md 12 章)
        hook_colors: 0.5,
        // 最後の主題 A (再現) の頭で 3 割の曲だけ上げる (以前は全曲。ゲームの BGM はループして頭のキーへ戻るので、
        // 2 周目で上げる曲は少数派とみた。docs/genres/chiptune.md 13 章)
        lift: Lift::Chance(0.3),
        lift_semis: &[2, 2, 1],
        lift_m3: true,
        away: 0.25,
        diatonic: false,
        iv_over_v: true,
        // とても明るい (リディア) の 16 小節のブリッジで、明るさの設定が IV → iv を IV に戻した和音 (リディアでは減三和音) が
        // 6 小節続いた (構成の雛形でブリッジの 16 小節が増えて出た。docs/genres/chiptune.md 12 章)
        build_no_dim: true,
        sus_seven: false,
    },
    progs: ProgDef {
        minor: &[
            ("1 | 7 | 6 | 7", "1 | 4 | 5(maj) | 1"),
            ("1 | 6 | 7 | 1", "4 | 5 | 6 7 | 1"),
            ("1 | 1 | 6 | 7", "1 | 1 | 4 5(maj) | 1"),
        ],
        major: &[
            ("1 | 5 | 6 | 4", "1 | 5 | 4 5 | 1"),
            ("1 | 4 | 5 | 1", "6 | 4 | 5 | 1"),
            ("1 | 6 | 2 | 5", "1 | 6 | 2 5 | 1"),
            ("1 | 3 | 4 | 5", "1 | 3 | 4 5 | 1"),
            ("1 | 2 | 4 | 5", "1 | 2 | 4 5 | 1"),
        ],
        phrygian: None,
        mixolydian: Some(&[("1 | 7 | 4 | 1", "1 | 7 | 4 5 | 1")]),
        sub_minor: (
            &[("6 | 7 | 1 | 1", "4 | 5 | 6 | 5(maj)")],
            &[("6 | 6 | 7 | 7", "6 | 6 | 7 | 7")],
        ),
        sub_major: (
            &[
                ("4 | 5 | 3 | 6", "4 | 5 | 6 | 5"),
                ("6 | 4 | 1 | 5", "2 | 4 | 5 | 5"),
            ],
            &[("4 | 4 | 5 | 5", "4 | 4 | 5 | 5")],
        ),
    },
    sound: SoundDef {
        kit: DrumKit::Chip,
        kick_tune: KickTune::Fixed(0.0),
        chimes: (16, 22.0, -1.0, 0.9, 0.2),
        percs: [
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
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(0.7),
                tone: Some(0.95),
                ..Perc::NONE
            },
        ],
        lead_db: &[
            (Preset::ChipLead, -6.9),
            (Preset::ChipPwmLead, -7.2),
            (Preset::ChipPulse12, -9.7),
            (Preset::ChipDutyCycle, -6.5),
        ],
        chains: ChainDef {
            lead_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser), Mo::Off],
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
        lead_layers: Some(&lead_layers::CHIP),
        expression: 0.5,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.45,
            backbeat: Backbeat::Clap,
            hat_tone: 0.7,
            hat_vol: 0.16,
            hat_lp: 0.0,
            ohat_vol: 0.17,
            notch: false,
        },
        swing: None,
        ghost: false,
        drum_clash: &[((0, 1), (3, 2))],
        lead_alt: &[Voice::Fn(pulse12), Voice::Fn(duty_cycle)],
        classic: None,
        // 3 度・6 度の 2 声だけ (Pulse の 2 声)
        lead_harm: Some(&[-2, -5]),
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
        orch_fill: 0.5,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.6,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.4, 0.0),
        downlift: false,
        chimes: (0.2, 0.3),
    },
    hooks: Hooks {
        tracks: None,
        rework: None,
        arranged: None,
        mixed: None,
        finish: Some(two_pulses),
        verse: None,
        drop: None,
        build: None,
        // チップ音源の統一感を保つ
        instruments: None,
        orch: None,
    },
    backing: Some(&super::BackingDef {
        arp: &[
            (("up", 16), 0.3),
            (("updown", 16), 0.3),
            (("pedal", 16), 0.2),
            (("random", 16), 0.2),
        ],
        ..super::BackingDef::DEFAULT
    }),
    // 構成の雛形 (docs/genres/chiptune.md 12 章)
    form_templates: FORMS,
    // セットアップの後半に矩形波のアルペジオ (ユーザーの決定 1。表の注では、曲の頭の 8 小節をドラムだけにするのはかなり不自然とある)
    setup: crate::compose::ending::SetupDef {
        pad: true,
        bass: false,
    },
    ..GenreDef::DEFAULT
};

use super::{Arc, Part};
use crate::compose::form::{FormSec, FormTemplate, Role::*, Trick, Trick::PreChorus};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 5 回目「5. Chiptune」の表のとおり)。チップチューンの Part (主題 A・主題 B・ブリッジ) で書く:
/// 2 回目以降の主題が山 (1 オクターブ上・16 分のハット・アルペジオ・クラッシュ。以前の実装)。32 小節の主題は 16 + 16。
/// 最後の主題 A の頭で上げる転調は 3 割の曲 (`Lift::Chance`)。最後の主題 (型 1 の 2 周目の主題 B) の前の無音は以前の `FormDef::gap` (0.12)。
/// 型 2 の最後の主題はラストサビ (主題 A) で、転調の直前は無音にしないので置かない
const FORMS: &[FormTemplate] = &[
    // 型 1: ゲーム BGM ループ型 (約 75 %)
    FormTemplate {
        weight: 0.75,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "ショート・イントロ",
                bars: &[(4, 0.6), (8, 0.4)],
                energy: (3, 4),
                // ゲーム BGM は DJ 用のセットアップを付けず、このイントロから (issue #16)
                tricks: &[Trick::Setup(0)],
                ..S
            },
            FormSec {
                part: Part::ThemeA,
                name: "主題 A (メイン・メロディ)",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (4, 5),
                ..S
            },
            FormSec {
                part: Part::ThemeB,
                name: "主題 B (展開・対比)",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (4, 4),
                ..S
            },
            FormSec {
                part: Part::Bridge,
                name: "ブリッジ (上昇)",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (3, 4),
                ..S
            },
            FormSec {
                part: Part::ThemeA,
                name: "主題 A (2 周目・強化)",
                gap: 0.12,
                bars: &[(16, 0.8), (32, 0.2)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::ThemeB,
                name: "主題 B (2 周目)",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (4, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "ループ終了",
                // 表の 4 小節 (カットアウト) は 8 に寄せた: アウトロは次の曲と重ねる範囲で 8 小節のフレーズの決まり
                // (docs/form_per_genre.md 9 章。4 小節のセクションはアウトロの 20 小節より前だけ)
                bars: &[(8, 1.0)],
                energy: (3, 3),
                ..S
            },
        ],
    },
    // 型 2: チップチューン・ロック / EDM 型 (約 25 %)。A メロ = 主題 B (表どおりアルペジオを抜く)、B メロ = ブリッジ (上がる進行・
    // ビートを保ったプリコーラスの編曲・スネアのフィル)、サビ = 主題 A、ソロ / ブレイク = ドラムを抜いたブリッジ (アルペジオが前に出る)
    FormTemplate {
        weight: 0.25,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (3, 4),
                // ゲーム BGM は DJ 用のセットアップを付けず、このイントロから (issue #16)
                tricks: &[Trick::Setup(0)],
                ..S
            },
            FormSec {
                part: Part::ThemeB,
                name: "A メロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                plays: Some(&[Kick, Bass, Hat, Clap, Lead, Fx]),
                ..S
            },
            FormSec {
                part: Part::Bridge,
                name: "B メロ",
                bars: &[(8, 0.8), (16, 0.2)],
                energy: (4, 4),
                // ハーフタイムのブリッジではなく、ビートを保った上昇型のプリコーラス (docs/genres/chiptune.md 13.3)
                tricks: &[PreChorus],
                ..S
            },
            FormSec {
                part: Part::ThemeA,
                name: "サビ",
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Bridge,
                name: "ソロ / ブレイク",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (3, 4),
                plays: Some(&[Bass, Arp, Lead, Fx]),
                ..S
            },
            FormSec {
                part: Part::ThemeA,
                name: "ラストサビ",
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                // 表の 4 小節 (カットアウト) は 8 に寄せた: アウトロは次の曲と重ねる範囲で 8 小節のフレーズの決まり
                // (docs/form_per_genre.md 9 章。4 小節のセクションはアウトロの 20 小節より前だけ)
                bars: &[(8, 1.0)],
                energy: (3, 3),
                ..S
            },
        ],
    },
];

/// 2A03 のパルスは 2 本 (docs/genres/chiptune.md 10 章): 1 本目は主旋律 (`lead`・`lead_alt`)、2 本目は小節ごとに
/// エコー / ハモリ (`pulse2`) > アルペジオ (`arp`) > 主旋律に重ねたハモリ (`lead` の `harm*`) のどれか 1 つだけ。
/// `pulse2` の鳴る小節からアルペジオを外し、`pulse2` かアルペジオの鳴る小節にかかる主旋律のハモリを外す
fn two_pulses(s: &mut Draft, _: &Plan) {
    use crate::compose::stats;
    use std::collections::BTreeSet;
    let bars = |s: &Draft, t: &str| -> BTreeSet<u32> {
        stats::expand(s, t)
            .iter()
            .flat_map(|e| {
                let a = (e.beat / 4.0).floor() as u32 + 1;
                let b = ((e.beat + e.dur - 1e-6) / 4.0).floor() as u32 + 1;
                a..=b
            })
            .collect()
    };
    let p2 = bars(s, "pulse2");
    let clips = &s.clips;
    if let Some(t) = s.tracks.iter_mut().find(|t| t.name == "arp") {
        let mut out = vec![];
        for pl in t.clips.drain(..) {
            // 小節単位の音の配置だけを分ける (アウフタクト・拍の途中の配置はそのまま)
            let len = clips.get(&pl.clip).map_or(0.0, |c| c.len());
            let n = (len / 4.0).round() as u32;
            if pl.param.is_some() || pl.at.beat != 1.0 || n == 0 || len != n as f64 * 4.0 {
                out.push(pl);
                continue;
            }
            // 4 小節の塊ごとに残すか外す (`four_bar_grid`。配置の頭はセクションの頭)
            let m = (4 / n).max(1);
            let mut run: Option<crate::score::Placement> = None;
            for k in (0..pl.loops).step_by(m as usize) {
                let at = pl.at.bar + k * n;
                let c = m.min(pl.loops - k);
                if (at..at + c * n).any(|b| p2.contains(&b)) {
                    out.extend(run.take());
                } else if let Some(r) = &mut run {
                    r.loops += c;
                } else {
                    let mut r = pl.clone();
                    (r.at.bar, r.loops) = (at, c);
                    run = Some(r);
                }
            }
            out.extend(run);
        }
        t.clips = out;
    }
    let busy: BTreeSet<u32> = p2.union(&bars(s, "arp")).copied().collect();
    let clips = &s.clips;
    for t in s
        .tracks
        .iter_mut()
        .filter(|t| matches!(t.name.as_str(), "lead" | "lead_alt"))
    {
        t.clips.retain(|pl| {
            let n = clips.get(&pl.clip).map_or(0.0, |c| c.len() / 4.0).ceil() as u32;
            !stats::is_harm(&pl.clip)
                || !(pl.at.bar..pl.at.bar + n.max(1)).any(|b| busy.contains(&b))
        });
    }
}

/// 主旋律の替え (`SoundDef::lead_alt`): 2A03 の矩形波のデューティ違い (三角波はベースのチャンネル)
fn pulse12() -> Instrument {
    synth(Some(Preset::ChipPulse12), |s| {
        adsr(s, 0.002, 0.2, 0.7, 0.12);
    })
}

/// 主旋律の替え: デューティを動かす矩形波
fn duty_cycle() -> Instrument {
    synth(Some(Preset::ChipDutyCycle), |_| {})
}

pub static CHIP: Style = Style {
    cells: &[
        "x-xx-xx-x---x-x-",
        "x---x-xxx---x---",
        "x--xx-x-x--x--x-",
        "x-x-xx-xx-xxx---",
        "x-xxx--x--x-x---",
        "x--x-xx-x---x-xx",
        "x-xx-x-xx-x-x-x-",
    ],
    tails: &["x--x--x-x-------", "x-xxx-x-x-------"],
    ends: &[],
    notes: (5, 11),
    strong: &[0, 4, 8, 12],
    max_leap: 6,
    lo: -4,
    hi: 7,
    p_app: 0.2,
    p_skip: 0.2,
    p_repeat: 0.1,
    max_run: 3,
    mutate: 0.4,
    bars: 2,
    pickup: 0.75,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.3), (3, 0.1), (4, 0.35), (6, 0.15), (8, 0.1)],
    pickup_mid: 0.4,
    contours: &[
        Contour::Arch,
        Contour::Rise,
        Contour::Wave,
        Contour::Descend,
        Contour::Valley,
    ],
    climax: (0.55, 0.8),
    forms: &[
        &[Same, Seq, Contrast, Tail],
        &[Same, Tail, Contrast, Same],
        &[Same, Seq, Invert, Tail],
    ],
    figures: &[
        (Figure::Line, 0.45),
        (Figure::Arp, 0.25),
        (Figure::Pedal, 0.1),
        (Figure::Repeat, 0.2),
    ],
    p_oct: 0.2,
    leap_long: 0.0,
    step: 0.6,
    // ガイドトーン (7 度を好む) は使わない: 三角波のウォーキングベース (tri_walk の 1-3-5-6) の 6 度が
    // 旋律の 7 度と半音でぶつかる
    motions: &[
        (melody::Motion::Chord, 0.45),
        (melody::Motion::Penta, 0.35),
        (melody::Motion::Common, 0.2),
    ],
    motion: melody::Motion::Chord,
};
