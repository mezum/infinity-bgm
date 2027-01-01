//! ジャンル house の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arc, Arp, ArrangeDef, Backbeat, Bass, Builder, CLAP, ChainDef, Chords, ClassicSound, DanceForm,
    DrumMix, Echo, Family, FormDef, GapFill, Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef,
    Hooks, IntroKind, Inversion, KickTune, Lead, Lift, Mo, Motion, OFF, OutroKind, Part, Perc,
    Plan, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex, TransitionDef, Valley, VaryDef, Voice,
    lead_layers,
};
use crate::compose::Rng;
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::parts::piano;
use crate::compose::sound::{BELL_LP, adsr, fm_epiano_keys, synth};
use crate::compose::sound::{
    copy_notes, cut, echo, fx, gain_bars, hp, sidechain, swap, swap_inst, track_preset,
};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::fx::FxSpec;
use crate::score::Draft;
use crate::score::Instrument;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Placement, Pos};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::Preset;

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("piano-house"),
    label: "Piano House",
    blurb: "ピアノが主役の明るいハウス (120〜128 BPM)\n・2 小節の型で繰り返すピアノのコードのリフ\n・4 つ打ちとオープンハット\n・長調が多く、高揚感がある",
    aliases: &["pianohouse"],
    genre: Some(Genre::PianoHouse),
    group: super::Group::House,
    seed_salt: 1,
    bpm: (120.0, 128.0),
    family: Family::Dance,
    scales: &[
        (Scale::Minor, 0.25),
        (Scale::Dorian, 0.2),
        (Scale::Major, 0.55),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    // 1.15 から上げた: サブベース・PWM のパッドを下げた分 (`finish`。docs/loudness_sweep.md 2 章)
    master_volume: 1.24,
    // 都会・日常・夏
    themes: &[
        ("city", 3.0),
        ("cozy", 1.6),
        ("time", 1.6),
        ("nature", 0.8),
        ("festival", 0.8),
    ],
    feel_energy: -0.5,
    theme: crate::compose::melody::ThemeDef {
        style: &HOUSE,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_OPEN,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.7,
            gap_fill: 0.7,
        },
        climaxes: &[(0.0, 0.45), (0.25, 0.6), (0.5, 0.85)],
        // 小節の頭を食う先取り (割り当ては類推。docs/melody.md 6.24)
        ahead: 0.7,
        // 反復の単位を原型の形のまま写す (docs/melody_issues_plan.md M1)
        keep_shape: 0.8,
        // 句の 2 小節目の 4 拍目以降を、休符か長い音で空ける (呼びかけと応え。docs/melody_issues_plan.md M3)
        respond: 0.6,
        respond_long: 0.3,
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
            (crate::compose::melody::DropVary::Push, 0.5),
            (crate::compose::melody::DropVary::Answer, 0.3),
        ],
        // 強拍・長い音の 9 度・6 度・sus4 → 3 度 (docs/melody_issues_plan.md M6-2)
        color: 0.3,
        // 半音下からのアプローチ・短 3 度のすり上げ (スケール外の装飾音。docs/melody_issues_plan.md M6-1)
        chroma: 0.2,
        // 句の終わりを空けて返す楽器 (docs/melody.md 6.26): クワイア。類推
        reply: 0.85,
        reply_by: &[("vox", 1.0, 90)],
        // 2 小節の区切りの息継ぎの置き方 (docs/melody.md 6.29)
        breath: crate::compose::melody::Breath::MIX,
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Groove,
        intro: (0.2, 0.5, 0.3),
        gap: 0.25,
        gap_fills: &[
            (GapFill::Snare, 0.35),
            (GapFill::Kick, 0.35),
            (GapFill::Swell, 0.3),
        ],
        long_swell: false,
        // グルーヴ型: ピアノのフックが戻る山 2〜3 つ。谷は 8 小節のブレイク (ピアノの主題) が主
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.35),
                (Arc::Early, 0.2),
                (Arc::Rising, 0.15),
            ],
            verse16: 0.7,
            build16: 0.0,
            fake: 0.0,
            double: 0.15,
            // 最後の山の後の余韻: グルーヴに戻してからアウトロ
            tail_verse: 0.25,
            outro16: 0.6,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.25,
            valleys: &[
                (Valley::Br8, 0.5),
                (Valley::Groove8, 0.2),
                (Valley::Groove16, 0.3),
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
        valleys: &[Part::Break],
    },
    rhythm: RhythmDef {
        bass: &[
            "bass_house",
            "bass_off",
            "bass_tresillo",
            "bass_funk",
            "bass_pump",
            "bass_acid",
            "bass_off16",
        ],
        sparse: &["bass_off", "bass_tresillo", "bass_funk", "bass_off16"],
        dense: ("bass_pump", "bass_house"),
        fill: 0.6,
        accent_scale: 0.8,
        // 区切りのフィル: 初期のハウスの 16 分のスネア [F1] とキック抜き [F2]。軽い型は推測 (docs/structure.md 3.16)
        fills: &[
            ("fill", 0.45),
            ("fill_cut", 0.55),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("332", 0.3), ("half332", 0.3), ("8th", 0.2), ("stop", 0.2)],
        drums: Some([
            HAT16,
            HAT8,
            CLAP,
            OFF,
            &["perc_house", "perc_house2", "perc_house3"],
        ]),
        setup_bass: "bass_off",
        chords: &["stab", "stab_off"],
        arp: &[""],
        perc: &["perc_house"],
        intro_bass: &[
            ("bass_off", 0.5),
            ("bass_off16", 0.3),
            ("bass_gallop16", 0.2),
        ],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.5), ("slow", 0.25), ("push", 0.25)],
        colors: &[
            ("secondary dominant", 0.45),
            ("borrowed iv", 0.25),
            ("dorian IV", 0.3),
        ],
        dim: 0.15,
        sus: 0.35,
        // ハウス: 1〜2 和音のヴァンプ、IV に留まる、ii–V、下降、クリシェ
        builds: &[
            ("rising", 0.15),
            ("drop loop", 0.12),
            ("hold", 0.1),
            ("tonic pedal", 0.05),
            ("subdominant hold", 0.15),
            ("fifths", 0.12),
            ("descending", 0.1),
            ("cliche", 0.09),
            ("short loop", 0.12),
        ],
        inversion: Some(Inversion {
            p: 0.3,
            cap: 2,
            only: &[],
            skip: &[],
        }),
        hook_colors: 0.6,
        lift: Lift::Chance(0.15),
        lift_semis: &[2],
        lift_m3: false,
        away: 0.15,
        diatonic: false,
        iv_over_v: true,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        minor: &[
            ("1(7) | 4(7) | 1(7) | 4(7)", "1(7) | 4(7) | 6(7) | 7"),
            ("1(7) | 7 | 6(7) | 7", "1(7) | 7 | 6(7) | 1(7)"),
            ("1(7) | 1(7) | 4(7) | 4(7)", "1(7) | 1(7) | 4(7) | 5(7)"),
            ("1(7) | 3 | 4(7) | 4(7)", "1(7) | 3 | 7 | 1(7)"),
        ],
        // 長調のハウス: ピアノハウスの IV–I の往復 (変格終止)、ii7–V7–Imaj7、順次上行の I–ii–iii–IV
        major: &[
            ("4(7) | 1 | 4(7) | 1", "4(7) | 1 | 5 | 1"),
            ("2(7) | 5(7) | 1(7) | 6(7)", "2(7) | 5(7) | 1(7) | 1(7)"),
            ("1(7) | 6(7) | 4(7) | 5", "1(7) | 6(7) | 4(7) 5 | 1(7)"),
            ("1(7) | 2(7) | 3(7) | 4(7)", "1(7) | 2(7) | 4(7) 5 | 1(7)"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::House,
        // 定番 (909) のほかは、今あるキットの一部の部品に替える (docs/genres/piano-house.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::Tr707, 1.0)),
                    Some((DrumKit::Tr707, 1.04)),
                    Some((DrumKit::Tr707, 1.13)),
                    Some((DrumKit::Tr707, 1.18)),
                ],
            ),
        ],
        kick_tune: KickTune::Pick(&[-1.0, -1.0, 0.0, 1.0]),
        chimes: (10, 19.0, -6.0, 1.0, 0.3),
        // コンガ / リムショット / カウベル
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(5.0),
                decay: Some(0.7),
                tone: Some(0.2),
            },
            Perc {
                kind: DrumKind::Rim,
                tone: Some(0.6),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Cowbell,
                decay: Some(0.8),
                ..Perc::NONE
            },
        ],
        lead_db: &[
            (Preset::HousePiano, -8.6),
            (Preset::HouseOrgan, -8.8),
            (Preset::FmBell, -9.8),
            (Preset::Rhodes, -9.5),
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
            pad_textures: &[Tex::Clean, Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm, Tex::Dark],
        },
        lead_layers: Some(&lead_layers::HOUSE),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            // 金属音が増えて重心が下がる分を、フィルタを開けて戻す (前は 0.45)
            hat_tone: 0.58,
            hat_vol: 0.26,
            hat_lp: 11000.0,
            ohat_vol: 0.17,
            notch: false,
        },
        // ハウス: 54.7 / 56.3 / 57.8 %。ハット・シェイカーだけ
        swing: Some((&[35.0, 36.0, 36.0, 37.0], &["hat", "shaker"])),
        ghost: false,
        // 707 (生ドラムの録音) のスネア・タムと、909 の金物 (本物のシンバルの録音) の型 (docs/sound_issues_plan.md「P8b」)
        live: &[
            DrumKind::Snare,
            DrumKind::Tom,
            DrumKind::Hat,
            DrumKind::OpenHat,
            DrumKind::Crash,
            DrumKind::Ride,
        ],
        drum_clash: &[],
        lead_alt: &[Voice::Fn(rhodes), Voice::Fn(organ), Voice::Fn(bell)],
        classic: Some(&CLASSIC),
        lead_harm: None,
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[("pad", 0.0, 0.75), ("lead", 0.0, 0.75)],
        },
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)。
        // リフの付点 8 分 (主旋律が 8 分・付点 4 分の曲で崩れる) と
        // ベースの薄いディレイ (低域を左右に振らない) は自前のまま。
        // 主旋律は 0.8 倍だと芯が小さくなり、層を重ねた組の音量が揃わないので mix のまま。
        share: Some(&crate::compose::sound::space::ShareDef {
            scale: &[
                ("clap", 0.6, 1.0),
                ("snare", 0.7, 1.0),
                ("vox", 0.75, 1.0),
                ("chords", 1.0, 1.5),
                // 残響の比を共有の前に寄せる。返りのダッキングで減る分も含めて (ユーザーの決定 2026-12-24。docs/node_graph.md 段 7)。
                // ちょうど揃う 0.84 では、層を重ねた組の大きさの検査 `lead_layers_sane` を超えるので 0.9 まで
                ("lead", 0.9, 1.0),
            ],
            own: &[("stab_loop", "delay"), ("bass", "delay")],
            // 残響ごと沈むパッドも共有に (返りのダッキング)
            pump: 1.35,
            ..crate::compose::sound::space::ShareDef::HOUSE
        }),
        // ドロップのリフ (`stab_loop`) も同じ曲で切る (`drop_riff`)
        cut: (0.3, &["chords"]),
        ..SoundDef::DEFAULT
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
        intro_backbeat: true,
        lead_loops: false,
        climax_grid: crate::compose::grid::Grid::Straight,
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
    hooks: Hooks {
        tracks: None,
        rework: None,
        arranged: None,
        mixed: Some(mixed),
        finish: Some(finish),
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        instruments: Some(instruments),
        orch: None,
    },
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.4),
            (("eighth", super::Spread), 0.35),
            (("charleston", super::Block), 0.25),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.5),
            (("push2", super::Block), 0.3),
            (("stride8", super::Stride), 0.2),
        ],
        brk: &[
            (("whole", super::Block), 0.5),
            (("stride", super::Stride), 0.5),
        ],
        kime: 0.3,
        answer: 0.2,
        anticipate: 0.4,
        swing: &["chords"],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 0.5,
    space: Some(&SPACE),
    // 構成の雛形 (docs/genres/piano-house.md 12 章)。ドロップ直前の無音は表に無いので置かない
    form_templates: FORMS,
    ..GenreDef::DEFAULT
};

/// 曲ごとに選ばれる音色の音量の倍率 (docs/loudness_sweep.md 2 章。seed 1〜12・101〜130 を描画して決めた)。
/// サブベース (sine。曲の 3 割に入る) はソロでキックと同じくらい大きく、入った曲だけ RMS が 1.1 dB 大きかった
const SUB_GAIN: f32 = 0.4;
/// PWM のパッドは暖かいパッドよりソロで 4 dB ほど大きく、左右の差 (コーラス + 幅) がほとんどなので、モノラル化で
/// 落ちる (seed 114 で -1.76 dB)。暖かいパッドの大きさに寄せる
const PWM_PAD_GAIN: f32 = 0.65;
/// サブが無い曲のベース (曲の低域を 1 本で持つ): FM のベースは小さく (曲が平均 0.6 dB 小さい)、アシッドは大きい
const BASS_GAIN: &[(Preset, f32)] = &[(Preset::HouseFmBass, 1.6), (Preset::Acid, 0.85)];

/// 曲ごとに選ばれる音色 (サブベースの有無・ベース・パッド) で変わる曲の大きさとモノラル化の落ち込みを揃える
/// (`Hooks::finish`)。どれもトラックの音量 (と音量のオートメーション) の倍率で、音色・フレーズは変えない。
/// 先にミニ・ブレイクとヴァースをピアノに移す ([`solo_piano`]・[`verse_piano`])
fn finish(s: &mut Draft, p: &Plan) {
    solo_piano(s, p);
    verse_piano(s, p);
    let preset = |s: &Draft, name: &str| {
        s.tracks
            .iter()
            .find(|t| t.name == name)
            .and_then(|t| match &t.inst {
                Instrument::Synth(x) => x.preset,
                _ => None,
            })
    };
    if preset(s, "pad") == Some(Preset::PwmPad) {
        scale_track(s, "pad", PWM_PAD_GAIN);
    }
    if s.tracks.iter().any(|t| t.name == "sub") {
        scale_track(s, "sub", SUB_GAIN);
    } else if let Some(&(_, g)) = BASS_GAIN.iter().find(|x| Some(x.0) == preset(s, "bass")) {
        scale_track(s, "bass", g);
    }
}

/// トラックの音量と音量のオートメーションに同じ倍率を掛ける (トラックが無ければ何もしない)
fn scale_track(s: &mut Draft, name: &str, g: f32) {
    let r4 = |v: f32| (v * 10000.0).round() / 10000.0;
    let Some(t) = s.tracks.iter_mut().find(|t| t.name == name) else {
        return;
    };
    t.volume = r4(t.volume * g);
    let mut scaled = vec![];
    for pl in t
        .clips
        .iter_mut()
        .filter(|c| c.param.as_deref() == Some("volume"))
    {
        let n = format!("{name}_{}", pl.clip);
        if let Some(c) = s.clips.get(&pl.clip)
            && !scaled.iter().any(|(x, _)| *x == n)
        {
            let mut c = c.clone();
            if let Some(e) = &mut c.env {
                for p in &mut e.0 {
                    p.1 = r4(p.1 * g);
                }
            }
            scaled.push((n.clone(), c));
        }
        pl.clip = n;
    }
    s.clips.extend(scaled);
}

/// ヴァースの上物 (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    b.put("chords", k.chords, a, n);
}

/// ドロップの上物 (`Hooks::drop`)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, _: Option<u32>) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    b.put("chords", k.chords, a, n);
}

/// ギャップの後の仕上げ (`Hooks::mixed`): ドロップのピアノのリフと、ピアノ・ブレイクの後のビルドのベース、ブレイクの鍵盤の音量
fn mixed(b: &mut Builder, p: &Plan) {
    drop_riff(b, p);
    build_bass(b, p);
    soften_breaks(b, p);
}

/// ブレイクの鍵盤の下げ幅 (dB。docs/genres/piano-house.md 19 章): ピアノ・ブレイク、ミニ・ブレイク
const PIANO_BREAK_DB: f32 = -2.0;
const SOLO_BREAK_DB: f32 = -1.0;
/// 主旋律の替え (`lead_alt`) がオルガンの曲で、さらに下げる幅。替えの音量は 16 分の多いフレーズで合わせてあり、減らずに伸びる
/// オルガンは、ブレイクの長い音では減っていくほかの鍵盤より大きい
const ORGAN_ALT_DB: f32 = -3.5;

fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// ブレイクの和音のリフと主旋律を下げる。キックとベースが抜けた所では、ドロップと同じ音量の鍵盤がドロップと同じ大きさに聞こえる
/// (マスターのリミッタで、ドロップの方だけが抑えられるため)
fn soften_breaks(b: &mut Builder, p: &Plan) {
    for s in &p.secs {
        let db = match s.tpl.map(|t| t.name) {
            Some(PIANO_BREAK) => PIANO_BREAK_DB,
            Some(SOLO_BREAK) => SOLO_BREAK_DB,
            _ => continue,
        };
        for t in ["stab_loop", "chords", "lead", "lead_alt"] {
            let organ = t == "lead_alt" && track_preset(b, t) == Some(Preset::HouseOrgan);
            let db = if organ { db + ORGAN_ALT_DB } else { db };
            gain_bars(b, t, s.at, s.end(), gain(db));
        }
    }
}

/// ミニ・ブレイクを物理モデルのピアノで弾く曲の割合 (推測。和音がリリースカットの曲は全部)
const SOLO_PIANO: f64 = 0.8;

/// ミニ・ブレイク (雛形の「ピアノソロ」) の主旋律と和音を、普通に伸びる物理モデルのピアノ (`keys`・`pno`) に移す
/// (docs/genres/piano-house.md 18 章)。音符は変えない。和音がリリースカットの曲は全部移し (ユーザーの決定)、縮めた音の長さも戻す。ピアノ・ブレイクは、ドロップと同じ
/// M1 風のピアノのリフを先に聞かせる所なので替えない。トラックは最後に足す (ほかの音源の乱数の種を動かさない)
fn solo_piano(s: &mut Draft, p: &Plan) {
    let chords = s.tracks.iter().find(|t| t.name == "chords");
    let released = chords.is_some_and(|t| t.fx.iter().any(|f| f.name() == "ott"));
    if !released && !piano::chosen(p, "solo", SOLO_PIANO) {
        return;
    }
    // 和音は、ふだんの和音と同じ側に少しだけ寄せる (主旋律と 1 台のピアノに聴こえるように)
    let side = chords.map_or(0.0, |t| 0.2 * t.pan.signum());
    let solo = |bar: u32| {
        p.secs
            .iter()
            .any(|x| x.tpl.is_some_and(|t| t.name == SOLO_BREAK) && (x.at..x.end()).contains(&bar))
    };
    // 音量は、主旋律は元の音色の平均、和音は元のグランドピアノの曲と同じ大きさ (ほかの曲と同じだけ下げる)
    for (name, volume, pan, hp, from) in [
        ("keys", 0.31, 0.0, 120.0, &["lead", "lead_alt"][..]),
        ("pno", 0.1, side, 150.0, &["chords"][..]),
    ] {
        let mut clips = vec![];
        for t in &mut s.tracks {
            if from.contains(&t.name.as_str()) {
                clips.extend(
                    t.clips
                        .extract_if(.., |c| c.param.is_none() && solo(c.at.bar)),
                );
            }
        }
        if clips.is_empty() {
            continue;
        }
        for c in clips.iter_mut().filter(|c| c.clip.contains("_cut")) {
            let mut clip = s.clips[&c.clip].clone();
            if clip.notes.as_mut().is_some_and(cut::close) {
                c.clip += "_long";
                s.clips.insert(c.clip.clone(), clip);
            }
        }
        s.tracks.push(crate::score::Track {
            name: name.into(),
            inst: piano::physical_piano(),
            volume: volume * gain(SOLO_BREAK_DB),
            pan,
            fx: vec![
                fx!(Eq { hp: hp }),
                fx!(Reverb {
                    size: 0.66,
                    mix: 0.2,
                    predelay: 20.0,
                    lowcut: 300.0,
                    highcut: 8000.0
                }),
            ],
            clips,
        });
    }
}

/// ヴァースの和音を物理モデルのピアノで弾く曲の割合 (推測)
const VERSE_PIANO: f64 = 0.7;

/// ヴァースの和音 (エレピ `ep` か、スタブ・オルガン・グランドピアノの `chords`) を物理モデルのピアノ (`ep_pno`) に移す
/// (docs/genres/piano-house.md 20 章)。音符は変えない。リリースカットと M1 風のピアノの曲は持ち味なので替えない。ドロップは M1 風のリフのまま。
/// 倍率は元の音色と同じラウドネスになる値
fn verse_piano(s: &mut Draft, p: &Plan) {
    let ep = s.tracks.iter().any(|t| t.name == "ep");
    let from = if ep { "ep" } else { "chords" };
    let Some(t) = s.tracks.iter().find(|t| t.name == from) else {
        return;
    };
    let gain = match &t.inst {
        Instrument::Synth(x) if t.fx.iter().all(|f| f.name() != "ott") => match x.preset {
            Some(Preset::Rhodes) => 1.11,
            Some(Preset::HouseStab) => 0.47,
            Some(Preset::HouseOrgan) => 1.13,
            Some(Preset::GrandPiano) => 1.0,
            _ => return,
        },
        _ => return,
    };
    piano::move_part(s, p, (from, "ep_pno"), Part::Verse, VERSE_PIANO, gain);
}

/// ピアノ・ブレイクのストライド (左手の低音はベースのトラック。伴奏の段で置くので、ビルドの編曲の時には見えない) で終わった後の
/// ビルドは、ビルドの前半のベースをロールの間も続ける (共通のビルドの「直前にベースがあれば最後まで続ける」と同じ。
/// 検査 `build_keeps_bass`)
fn build_bass(b: &mut Builder, p: &Plan) {
    for w in p.secs.windows(2) {
        let (prev, s) = (&w[0], &w[1]);
        if s.part != Part::Build {
            continue;
        }
        let Some(t) = b.tracks.iter().find(|t| t.name == "bass") else {
            return;
        };
        let last = prev.end() - 1;
        let covers = |c: &Placement, bar: u32| {
            let len = (b.clips[&c.clip].body_len() / 4.0).ceil().max(1.0) as u32;
            c.param.is_none() && c.at.bar <= bar && bar < c.at.bar + c.loops * len
        };
        let had = t
            .clips
            .iter()
            .any(|c| c.clip != "mod_bass" && covers(c, last));
        let mid = s.at + s.bars / 2;
        let clip = t
            .clips
            .iter()
            .find(|c| covers(c, s.at) && c.at.bar >= s.at)
            .map(|c| c.clip.clone());
        let busy = t.clips.iter().any(|c| covers(c, mid));
        if let (true, Some(clip), false) = (had, clip, busy) {
            b.put("bass", &clip, mid, s.end() - mid);
        }
    }
}

/// ドロップのピアノのリフの型 (2 小節、16 分 32 個、和音は `follow: chord_near`)。シカゴハウスのスプレッドのピアノ: 4 分の格子から
/// 16 分 1〜3 つ前へずらし、3 発目を 16 分 2 つに伸ばす (docs/genres.md 1.6 [11]) / 3+3+2 の食いを 2 小節目の終わりで次の頭へ食わせる
const RIFF: &[(&str, &str)] = &[
    (
        "ph_riff_spread",
        "[1 3 5 7]:16 . . . [1 3 5 7] . . . [1 3 5 7]:8 .:16 [1 3 5 7] . . [1 3 5 7] . . . [1 3 5 7] . . \
         [1 3 5 7]:8 .:16 . . . [1 3 5 7] . . . .",
    ),
    (
        "ph_riff_332",
        "[1 3 5 7]:16 . . [1 3 5 7] . . [1 3 5 7]:8 .:16 . [1 3 5 7] . . [1 3 5 7] . . \
         [1 3 5 7]:16 . . [1 3 5 7] . . [1 3 5 7]:8 .:16 . [1 3 5 7] . . . . [1 3 5 7]",
    ),
];

/// ドロップのピアノのリフ (`Hooks::mixed`): ドロップの和音の刻み (`chords` と、それを写す `str`) を、曲ごとに
/// 1 つ選んだ 2 小節のピアノのリフ ([`RIFF`]、トラック `stab_loop`、M1 風のピアノ) の繰り返しに替える。最後のドロップの行
/// (雛形のメイン・フック 2) 以外では、主題 (`lead` と音色の重ね `lead_*`) を行の頭 8 小節から外して 9 小節目から足し、オクターブ上の
/// `lead2` も外す (ドロップの頭はピアノのリフ。主題が頭から鳴るのは最後のドロップ)。nu-disco の `drop_riff` と同じ形。
/// docs/genres/piano-house.md 10 章
fn drop_riff(b: &mut Builder, p: &Plan) {
    let (name, text) = *Rng::new(p.seed, "pianohouse-riff").pick(RIFF);
    let riff = b.notes(name, text);
    // ピアノ・ブレイク (雛形の行) もリフが主役 (キック・ベース抜きで明るいピアノの和音が前面。docs/genres/piano-house.md 13 章)
    let riffs: Vec<&Sec> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop || s.tpl.is_some_and(|t| t.name == PIANO_BREAK))
        .collect();
    // 最後でないドロップの行 (雛形の行。32 小節の行は 16 + 16 で 1 つ)
    let rows = crate::compose::form::drop_rows(p);
    let bare: Vec<(u32, u32)> = rows
        .iter()
        .take(rows.len().saturating_sub(1))
        .map(|&(a, _, e)| (a, e))
        .collect();
    let spans: Vec<(u32, u32)> = riffs.iter().map(|s| (s.at, s.end())).collect();
    for t in b.tracks.iter_mut() {
        let name = t.name.as_str();
        let cut: Vec<(u32, u32)> = if name == "chords" || name == "str" {
            spans.clone()
        } else if name == "lead2" {
            bare.clone()
        } else if name.starts_with("lead") {
            bare.iter().map(|&(a, e)| (a, e.min(a + 8))).collect()
        } else {
            continue;
        };
        t.clips
            .retain(|c| c.param.is_some() || !cut.iter().any(|&(a, e)| (a..e).contains(&c.at.bar)));
    }
    b.track(
        "stab_loop",
        synth(Some(Preset::HousePiano), |s| {
            adsr(s, 0.001, 0.6, 0.0, 0.2);
            s.voices = 8;
        }),
        0.15,
        -0.1,
        vec![
            hp(180.0),
            sidechain(5.0, 4.0, 2.0, 150.0),
            echo(0.15),
            fx!(Width { amount: 1.3 }),
            // 打鍵の山を抑える (マスターのリミッタを引く。docs/genres/piano-house.md 21 章)
            piano::punch(-4.0),
        ],
        (Follow::ChordNear, 0),
    );
    for s in riffs {
        b.place(
            "stab_loop",
            Placement {
                clip: riff.clone(),
                at: Pos::bar(s.at),
                loops: s.bars / 2,
                transpose: 0,
                octave: 0,
                follow: Follow::ChordNear,
                param: None,
                ahead: 0.0,
            },
        );
    }
    cut::cut(b, p, "stab_loop");
}

/// 音色の型 (`SoundDef::classic`)
const CLASSIC: ClassicSound = ClassicSound {
    lead: &[Lead::Epiano, Lead::Epiano, Lead::Organ, Lead::Bell],
    // オルガンベース・FM ベースが主 (鋸歯状波のプラックは時々。アシッドはパターンで決まる)
    bass: &[
        Bass::HouseOrgan,
        Bass::HouseOrgan,
        Bass::HouseOrgan,
        Bass::HouseFm,
        Bass::HouseFm,
        Bass::HouseFm,
        Bass::SawPluck,
    ],
    acid_alt: Bass::SawPluck,
    chords: &[Chords::Stab, Chords::Organ, Chords::Epiano],
    // リードと同じ鍵盤にならないようにする
    chords_by_lead: &[
        (Lead::Organ, &[Chords::Stab, Chords::Epiano]),
        (Lead::Epiano, &[Chords::Stab, Chords::Stab, Chords::Organ]),
    ],
    arp: &[Arp::Pluck],
    motion: &[Motion::Flanger, Motion::Phaser, Motion::Chorus],
    // 短め (ルーム〜小さいホール)
    hall: &[0.6, 0.66, 0.72],
    // ジャンルごとに重ならないようにする (ユーロビートはストリングス、ハウスは暖かい / PWM)
    pad: &[Preset::WarmPad, Preset::PwmPad],
    pad2: 0.5,
    sub: true,
    bright_bass: false,
    pump: 0.45,
    open_lead: false,
    lead2: (Voice::Fn(lead2), 0.09),
    keys: (Voice::Fn(fm_epiano_keys), 0.3),
    vox: (Voice::Fn(vox), 0.15),
};

/// オクターブ上のレイヤー: ベル
fn lead2() -> Instrument {
    synth(Some(Preset::FmBell), |s| {
        s.filter.cutoff = BELL_LP;
        adsr(s, 0.001, 0.8, 0.0, 0.4);
        (s.voices, s.fm_index) = (4, 1.2);
    })
}

/// ロングトーン: クワイア (声のアー)
fn vox() -> Instrument {
    synth(Some(Preset::ChoirPad), |s| {
        adsr(s, 0.06, 0.5, 0.9, 0.3);
        s.voices = 4;
    })
}

/// 主旋律の替え (`SoundDef::lead_alt`): エレピ
fn rhodes() -> Instrument {
    synth(Some(Preset::Rhodes), |s| s.voices = 6)
}

/// 主旋律の替え: オルガン
fn organ() -> Instrument {
    synth(Some(Preset::HouseOrgan), |s| {
        adsr(s, 0.005, 0.2, 0.8, 0.1);
        s.voices = 6;
    })
}

/// 主旋律の替え: ベル
fn bell() -> Instrument {
    synth(Some(Preset::FmBell), |s| {
        s.filter.cutoff = BELL_LP;
        adsr(s, 0.001, 1.2, 0.0, 0.8);
        s.voices = 6;
    })
}

/// ビルドなどのロングトーン (`vox`) の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/piano-house.md「vox と lead2」)
const VOXES: &[crate::compose::sound::Alt] = &[
    (Preset::ChoirPad, 0.6, 0.15, |s| {
        if let Instrument::Synth(x) = vox() {
            *s = x;
        }
    }),
    (Preset::StringPad, 0.2, 0.158, |s| {
        adsr(s, 0.06, 0.5, 0.9, 0.3);
        s.voices = 4;
        s.filter.cutoff = 2200.0;
    }),
    (Preset::HouseOrgan, 0.2, 0.11, |s| {
        adsr(s, 0.02, 0.3, 0.8, 0.2);
        s.voices = 4;
        s.filter.cutoff = 2600.0;
    }),
];

/// オクターブ上の重ね (`lead2`) の候補 (並びは [`VOXES`] と同じ)
const LEAD2S: &[crate::compose::sound::Alt] = &[
    (Preset::FmBell, 0.6, 0.09, |s| {
        if let Instrument::Synth(x) = lead2() {
            *s = x;
        }
    }),
    (Preset::Rhodes, 0.4, 0.1, |s| {
        (s.decay, s.sustain, s.voices) = (0.8, 0.0, 4);
    }),
];

/// 楽器系の音源 (`Hooks::instruments`)
fn instruments(b: &mut Builder, p: &Plan, rng: &mut Rng) {
    for (track, xs) in [("vox", VOXES), ("lead2", LEAD2S)] {
        let (inst, vol) = crate::compose::sound::pick_alt(p, track, xs);
        swap_inst(b, track, inst, vol);
    }
    use crate::compose::Part::*;
    let mut roll = |x: f64| rng.chance(x);
    // ピアノハウスのコードスタブ: スタブ / M1 ピアノのコードをグランドピアノ風に
    if roll(0.45)
        && matches!(
            track_preset(b, "chords"),
            Some(Preset::HouseStab | Preset::HousePiano)
        )
    {
        let inst = synth(Some(Preset::GrandPiano), |s| {
            adsr(s, 0.001, 2.5, 0.0, 0.18);
            s.filter.cutoff = 1400.0;
        });
        swap(
            b,
            "chords",
            inst,
            0.15,
            vec![
                fx!(Eq {
                    hp: 180.0,
                    mid2: 2.0,
                    mid2_freq: 2500.0
                }),
                sidechain(5.0, 4.0, 2.0, 150.0),
                echo(0.15),
            ],
        );
    }
    // ヴァースのコードはエレピ (Rhodes) で: 左右に揺れるトレモロ + 薄いフェイザー
    if roll(0.45) {
        b.track(
            "ep",
            synth(Some(Preset::Rhodes), |s| adsr(s, 0.002, 2.0, 0.12, 0.3)),
            0.16,
            -0.1,
            vec![
                fx!(Eq {
                    hp: 150.0,
                    mid2: -2.0,
                    mid2_freq: 500.0
                }),
                fx!(Tremolo {
                    depth: 0.35,
                    sync: 1.0,
                    phase: 0.5
                }),
                fx!(Phaser {
                    sync: 8.0,
                    mix: 0.25
                }),
                sidechain(5.0, 4.0, 2.0, 150.0),
                echo(0.15),
            ],
            (Follow::ChordNear, 0),
        );
        copy_notes(b, p, "chords", "ep", &[Verse], None, true);
    }
    // ドロップにストリングスのスタブ (コードと同じリズム、1 オクターブ上)
    if roll(0.3) {
        b.track(
            "str",
            synth(Some(Preset::StringStac), |s| adsr(s, 0.004, 0.16, 0.0, 0.1)),
            0.35,
            0.2,
            vec![
                hp(300.0),
                fx!(Chorus {
                    sync: 4.0,
                    mix: 0.3,
                    phase: 0.5
                }),
                sidechain(5.0, 4.0, 2.0, 150.0),
                fx!(Width { amount: 1.3 }),
            ],
            (Follow::ChordNear, 1),
        );
        copy_notes(b, p, "chords", "str", &[Drop], None, false);
    }
}

pub static HOUSE: Style = Style {
    cells: &[
        "x-.x-.x-..x-x---",
        "x--x--x---x--x--",
        "..x---x---x-x---",
        "..x---x-x--x----",
        "..x---x---x--x--",
        "x-.x-...x---x---",
        "x-.x-...x--x-x--",
    ],
    tails: &["x--x--x---------", "..x-..x-x-------", "x-.x-.x---------"],
    ends: &[],
    notes: (3, 7),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 6,
    p_app: 0.05,
    p_skip: 0.2,
    p_repeat: 0.05,
    max_run: 2,
    mutate: 0.6,
    bars: 2,
    pickup: 0.5,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.35), (4, 0.3), (6, 0.2), (8, 0.15)],
    pickup_mid: 0.4,
    contours: &[Contour::Wave, Contour::Wave, Contour::Arch],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Same, Tail],
        &[Same, Hook, Fake, Tail],
        &[Same, Hook, Same, Keep],
    ],
    figures: &[
        (Figure::Line, 0.35),
        (Figure::Repeat, 0.4),
        (Figure::Arp, 0.15),
        (Figure::Pedal, 0.1),
    ],
    p_oct: 0.1,
    leap_long: 0.0,
    step: 0.5,
    motions: &[
        (melody::Motion::Chord, 0.3),
        (melody::Motion::Common, 0.3),
        (melody::Motion::Penta, 0.2),
        (melody::Motion::Tension, 0.1),
        (melody::Motion::Guide, 0.1),
    ],
    motion: melody::Motion::Chord,
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章): FX なしの境界が入れる前から 30% を下回るので
/// 空いている境界には足さず (`at` は空)、既存の短いリバースシンバルの置き換え (`swap`) とリバーブのスローだけ。型の表は控えめの土台
const SPACE: SpaceDef = SpaceDef {
    at: &[],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 雛形のピアノ・ブレイクの呼び名 ([`drop_riff`] がリフを置く)
const PIANO_BREAK: &str = "ピアノ・ブレイク (溜め)";
/// ミニ・ブレイクの呼び名 ([`solo_piano`])
const SOLO_BREAK: &str = "ミニ・ブレイク (ピアノソロ)";

/// 構成の雛形 (構成の回答 1 回目「6. Piano House」の表。docs/genres/piano-house.md 12・13 章)。型 1 (約 85 %) だけなので 100 % に。
/// 表のとおりだと 144〜152 小節で、120 BPM 台の前半では 5:00 を超える。メイン・フックは 2 回とも表の 32 小節のまま、回答の、長い構成を短くするなら
/// 前半から詰めるという方針に合わせてビート・イントロとヴァースに 8 小節も許す (割合は憶測。13 章で数えた値)。
/// ビルドを 4 小節に縮める型は 2 割 (憶測)。ピアノ・ブレイクはキックとベースを抜き、ドロップと同じピアノのリフが主役
/// ([`drop_riff`])。ミニ・ブレイクはドラム・ベースを抜いてピアノ (主題・和音) とパッドだけ
const FORMS: &[FormTemplate] = &[FormTemplate {
    weight: 1.0,
    arc: Arc::Two,
    secs: &[
        FormSec {
            part: Part::Intro,
            name: "ビート・イントロ",
            bars: &[(16, 0.5), (8, 0.5)],
            energy: (2, 3),
            ..S
        },
        FormSec {
            part: Part::Verse,
            name: "ヴァース (ベース & コード)",
            bars: &[(16, 0.5), (8, 0.5)],
            energy: (3, 3),
            ..S
        },
        // キック・ベース抜き。明るいピアノの和音のリフ (ドロップと同じ)・主題・パッド・ハット (クラップ・スネアのフィルは残す)
        FormSec {
            part: Part::Break,
            name: PIANO_BREAK,
            bars: &[(16, 1.0)],
            energy: (2, 3),
            plays: Some(&[Hat, Clap, Chords, Lead, Fx]),
            ..S
        },
        FormSec {
            part: Part::Build,
            name: "ビルド",
            bars: &[(8, 0.8), (4, 0.2)],
            energy: (4, 4),
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "メイン・フック (ドロップ)",
            bars: &[(32, 1.0)],
            energy: (5, 5),
            ..S
        },
        // ドラム抜き。ピアノ (主題・和音) とパッドだけ。ベースの役は残す: ブレイクのベースのトラックはストライドの左手の
        // 低音 (ピアノの一部) と転調の準備の根音だけ (ふつうのベースの型は置かれない)。変わり目の効果音も残す
        FormSec {
            part: Part::Break,
            name: SOLO_BREAK,
            bars: &[(8, 0.5), (16, 0.5)],
            energy: (3, 3),
            plays: Some(&[Bass, Chords, Lead, Fx]),
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "メイン・フック 2",
            bars: &[(32, 1.0)],
            energy: (5, 5),
            ..S
        },
        FormSec {
            part: Part::Outro,
            name: "アウトロ",
            bars: &[(16, 1.0)],
            energy: (2, 3),
            ..S
        },
    ],
}];
