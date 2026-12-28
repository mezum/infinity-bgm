//! ジャンル future-house (フューチャーハウス) の値 (登録簿の項目。docs/genres/future-house.md)
//!
//! 124〜128 BPM。構成・ビルド・変わり目は electro-house / big room (bigroom.rs) を土台に、グルーヴはディープハウス寄り
//! (弱いシャッフル・裏のオープンハット・7 度の和音)。ドロップの主役は **金属的な FM のミッドベースのフック**:
//! 主旋律のトラック `lead` を FM のミッドベース (`metal_mid_bass` / `clang_mid_bass`。発音の頭で変調と音程が落ちる
//! 硬く短い音。3 曲に 1 曲ほどはオルガンベースか中空な FM) にし、主題を裏で跳ねる短い音価・オクターブの跳躍のフックにする。低域は別のトラック (`bass` = サブ)。
//! ブレイクとビルドはピアノの和音とプラックで明るく

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KEEP, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef,
};
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::sound::{adsr, cut, duck, fx, sidechain, synth};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Follow;
use crate::score::Scale::{self, *};
use crate::synth::{
    DrumKind, DrumKit, EnvParams, ModDst, ModRoute, ModSrc, Preset, SynthParams, Wave,
};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("future-house"),
    label: "Future House",
    blurb: "金属的なベースのハウス (124〜128 BPM)\n・ドロップは、FM の金属的なベースのフック\n・裏で跳ねる、短い音のリズム\n・ブレイクはピアノやプラックで明るい",
    aliases: &["futurehouse"],
    genre: Some(Genre::FutureHouse),
    group: super::Group::House,
    seed_salt: 19,
    bpm: (124.0, 128.0),
    family: Family::Dance,
    // 短調 (自然短音階)・ドリアが 7.5 割、長調・ミクソリディアの明るい曲が 2.5 割 (仕様: 明るい曲は 2〜3 割。
    // docs/genres/future-house.md 12 章。フリギアは使わない)。短調系の上限は tests/genre/future_house.rs の LIMITS
    scales: &[
        (Scale::Minor, 0.45),
        (Scale::Dorian, 0.3),
        (Scale::Major, 0.15),
        (Scale::Mixolydian, 0.1),
    ],
    // 明るさの設定ではリディアまで (とても明るいで長調と分ける)
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 1.2,
    themes: &[("festival", 2.0), ("city", 2.0), ("cyber", 1.5)],
    feel_energy: 0.4,
    theme: melody::ThemeDef {
        style: &FUTURE,
        mid: melody::CAD_HALF,
        end: melody::CAD_TONIC,
        qa: 0.0,
        line: melody::Line {
            arc: 0.6,
            gap_fill: 0.6,
        },
        stair: 0.85,
        climaxes: &[(0.0, 0.45), (0.25, 0.6), (0.5, 0.85)],
        // 反復の単位を原型の形のまま写す (docs/melody_issues_plan.md M1)
        keep_shape: 0.8,
        // 2 回目以降のドロップの後半 4 小節を、食いか応答で変える (docs/melody_issues_plan.md M5)
        drop_vary: &[
            (crate::compose::melody::DropVary::Keep, 0.2),
            (crate::compose::melody::DropVary::Push, 0.5),
            (crate::compose::melody::DropVary::Answer, 0.3),
        ],
        // 半音下からのアプローチ・短 3 度のすり上げ (スケール外の装飾音。docs/melody_issues_plan.md M6-1)
        chroma: 0.3,
        ..melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::DropBreak,
        intro: (0.3, 0.5, 0.2),
        // ドロップの直前の無音 (1〜2 拍)
        gap: 0.5,
        gap_fills: &[
            (GapFill::Snare, 0.4),
            (GapFill::Kick, 0.3),
            (GapFill::Swell, 0.3),
        ],
        long_swell: false,
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.35),
                (Arc::Three, 0.2),
                (Arc::Early, 0.2),
                (Arc::Rising, 0.25),
            ],
            verse16: 0.4,
            // ビルドは 8〜16 小節・ダブルドロップあり
            build16: 0.1,
            fake: 0.0,
            double: 0.25,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.1,
            // ブレイク (ピアノの和音) は 8〜16
            valleys: &[
                (Valley::Br8, 0.4),
                (Valley::Br16, 0.3),
                (Valley::Groove8, 0.2),
                (Valley::FakeBuild, 0.1),
            ],
        }),
        intros: &[
            (IntroKind::Standard, 0.3),
            (IntroKind::DrumsFirst, 0.35),
            (IntroKind::FilterOpen, 0.25),
            (IntroKind::Teaser, 0.1),
        ],
        outros: &[
            (OutroKind::Strip, 0.2),
            (OutroKind::FilterClose, 0.25),
            (OutroKind::BeatOnly, 0.25),
            (OutroKind::Motif, 0.2),
            (OutroKind::Cadence, 0.1),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // サブ: ハウスの裏打ち・ディープハウスのキックの間のベースが主。ミッドベースのフックの下を支える
        bass: &[
            "bass_off",
            "bass_deep",
            "bass_deep",
            "bass_dot8",
            "bass_off16",
        ],
        sparse: &["bass_deep", "bass_dot8", "bass_off16"],
        dense: ("bass_off16", "bass_dot8"),
        fill: 0.4,
        accent_scale: 0.8,
        // 区切りのフィル: 推測: タムは使わない
        fills: &[
            ("fill", 0.35),
            ("fill_cut", 0.65),
            ("fill_1", 0.4),
            ("fill_2", 0.4),
            ("fill_332", 0.2),
        ],
        accents: &[("half332", 0.35), ("stop", 0.35), ("8th", 0.3)],
        drums: Some([HAT16, HAT8, CLAP, OFF, KEEP]),
        setup_bass: "bass_off",
        chords: &["dstab_off7", "dstab_push7"],
        arp: &["arp_oct", "arp_updown"],
        perc: &["perc_house", "perc_deep"],
        intro_bass: &[("bass_off", 0.5), ("bass_off16", 0.5)],
    },
    harmony: HarmonyDef {
        // ドロップはフックの下で 2〜4 和音のループ
        hook_shapes: &[("loop", 0.6), ("slow", 0.4)],
        colors: &[
            ("dorian IV", 0.35),
            ("borrowed iv", 0.25),
            ("borrowed bVI-bVII", 0.2),
            ("secondary dominant", 0.2),
        ],
        dim: 0.0,
        sus: 0.4,
        builds: &[
            // (リディアの 4 は減三和音になるので subdominant hold は使わない)
            // (ビルドのロングトーンが同じ音に留まる hold は使わない)
            ("rising", 0.2),
            ("tonic pedal", 0.1),
            ("drop loop", 0.2),
            ("short loop", 0.2),
            ("accel", 0.1),
            ("descending", 0.1),
            ("contrast", 0.1),
        ],
        inversion: None,
        hook_colors: 0.4,
        // 転調しない
        lift: Lift::Never,
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: false,
        iv_over_v: false,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        // ディープハウス寄りの 7 度の和音: i7–VI–III–VII・i7–iv7・i–VI–VII
        minor: &[
            ("1(7) | 6 | 3 | 7", "1(7) | 6 | 7 | 7"),
            ("1(7) | 1(7) | 4(7) | 4(7)", "1(7) | 1(7) | 6 | 7"),
            ("1 | 6 | 7 | 1", "1 | 6 | 4(7) | 7"),
            ("1(7) | 3 | 6 | 7", "1(7) | 3 | 4(7) | 1(7)"),
        ],
        // 長調: Imaj7–vi7–IV–V・IV–V–vi (明るいフック)
        major: &[
            ("1(7) | 6(7) | 4 | 5", "1(7) | 6(7) | 4 | 4"),
            ("4 | 5 | 6(7) | 1", "4 | 5 | 6(7) | 6(7)"),
            ("1(7) | 1(7) | 4(7) | 4(7)", "1(7) | 1(7) | 4 5 | 1"),
        ],
        phrygian: None,
        mixolydian: Some(&[
            ("1 | 1 | 7 | 7", "1 | 1 | 4 | 4"),
            ("1 | 7 | 4 | 1", "1 | 7 | 4 | 4"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::House,
        // 定番 (909) のほかは、今あるキットの一部の部品に替える (docs/genres/future-house.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [None, Some((DrumKit::Bigroom, 1.07)), None, None, None],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    None,
                    Some((DrumKit::Tr707, 1.07)),
                    Some((DrumKit::Tr707, 1.17)),
                ],
            ),
        ],
        kick_tune: KickTune::Pick(&[-1.0, 0.0, 0.0, 1.0]),
        chimes: (10, 20.0, -4.0, 1.0, 0.3),
        // リム・コンガ風のタム・高いリム (ガラージ寄りのパーカッション)
        percs: [
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-1.0),
                tone: Some(0.45),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(4.0),
                decay: Some(0.6),
                tone: Some(0.3),
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(4.0),
                decay: Some(1.2),
                tone: Some(0.2),
                ..Perc::NONE
            },
        ],
        chains: ChainDef {
            // 主旋律 (ミッドベース) はジャンルで組んだまま
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[Mo::M(Motion::Phaser), Mo::M(Motion::Flanger), Mo::Off],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Warm, Tex::Crush],
        },
        filter_lfo: true,
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.6,
            hat_vol: 0.22,
            hat_lp: 12000.0,
            ohat_vol: 0.2,
            notch: false,
        },
        // シャッフル (53.1 / 54.7 / 56.3 / 57.8 %。仕様: 上限を 57〜58 % まで)。ハット・シェイカー・パーカッション・スタブに掛ける。
        // サブ (bass) と主役のミッドベースはストレート (フックの裏の跳ねは型で出す)
        swing: Some((
            &[34.0, 35.0, 36.0, 37.0],
            &["hat", "shaker", "perc", "chords"],
        )),
        ghost: true,
        // ミッドベースは 2 声 (ドロップのハモリ)。3 度・6 度下を先に (明るい和音)
        lead_harm: Some(&[-2, -5, -3, -4]),
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)。主旋律の 3/8 拍の薄いディレイは自前のまま。
        // 打楽器も外し、ディレイのバスの時間は和音 (無ければ鍵盤) から取る。
        // パッドのリバーブは、後ろのダッキングで残響ごと沈むポンピングを保つため自前のまま
        share: Some(&crate::compose::sound::space::ShareDef {
            hall: 0.42,
            scale: &[
                ("lead", 0.6, 1.0),
                ("clap", 0.6, 1.0),
                ("snare", 0.7, 1.0),
                ("chords", 1.0, 1.5),
            ],
            own: &[("lead", "delay"), ("perc", "delay"), ("pad", "reverb")],
            ..crate::compose::sound::space::ShareDef::STD
        }),
        cut: (0.3, &["keys"]),
        last_note: (0.6, &[("clap", 0.5), ("vox", 0.3), ("lead", 0.2)]),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        // ビルドはスネアロールとライザーに場所を空ける。主旋律の断片を詰める鍵盤は中央へ (`mixed`)
        build_arp: false,
        fall: true,
        bridge_arp: false,
        break_hat: false,
        build_lead: true,
        verse_tease: Tease::HalfTime,
        // 山のブロックはシェイカーの 16 分を足す (跳ねるグルーヴ)
        climax_shaker: true,
        intro_backbeat: true,
        lead_loops: false,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.4,
        long_rev: &[(16.0, 0.4), (8.0, 0.4), (4.0, 0.2)],
        rev_crash: 0.6,
        rev_kick: 0.4,
        uplift: true,
        impact: (0.8, 0.7),
        downlift: false,
        chimes: (0.1, 0.2),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        drop: Some(drop),
        mixed: Some(mixed),
        ..Hooks::NONE
    },
    // ヴァースは 8 分裏・2 小節の押し、ドロップは元のまま・付点 8 分 (ミッドベースの隙間に短く)。食いを多めに (ハウスのピアノ)
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.4),
            (("offpush", super::Block), 0.3),
            (("push2", super::Block), 0.3),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.6),
            (("dot8", super::Block), 0.4),
        ],
        answer: 0.15,
        anticipate: 0.35,
        arp: &[(("oct", 16), 0.5), (("updown", 16), 0.5)],
        ..super::BackingDef::DEFAULT
    }),
    space: Some(&SPACE),
    // 構成の雛形 (docs/genres/future-house.md 13 章)
    form_templates: FORMS,
    // ビルドの最後の 1 拍〜1 小節の無音 (ユーザーの決定 2)
    silence_max: 4,
    ..GenreDef::DEFAULT
};

/// ドロップの上物 (`Hooks::drop`): パッドを外し、短いスタブだけを薄く (ミッドベースのフックが主役)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, _cb: Option<u32>) {
    let t = b.tracks.iter_mut().find(|t| t.name == "pad").unwrap();
    t.clips.retain(|c| c.param.is_some() || c.at.bar != s.at);
    b.put("chords", p.kit.chords, s.at, s.bars);
    b.hold("chords", "filter.cutoff", s.at, 1800.0);
}

/// ミックスの後 (`Hooks::mixed`): ビルドで主旋律の断片を詰める鍵盤を中央に寄せ、ビルドの後に元のパンへ戻す。
/// 共通のパン (`sound::stereo`) は鍵盤を片側 (-0.55) に置き、ブレイクだけ中央にする。ピアノのブレイクの直後のビルドで
/// 大きな鍵盤のロールが片側に寄ると、セクションの左右の差が 3〜6 dB になった (seed 2 のビルド)
fn mixed(b: &mut Builder, p: &Plan) {
    sub_follows_lead(b, p);
    // ドロップ 2 のライド (回答ではライドシンバル…を重ねる)。最後にギャップがあればその小節は置かない
    let spans: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.tpl.is_some_and(|t| t.name == DROP2))
        .map(|s| {
            let gap = matches!(s.var, crate::compose::form::Var::Gap(_)) as u32;
            (s.at, s.bars - gap)
        })
        .collect();
    crate::compose::parts::house_ride::drop_ride(b, &spans);
    use crate::score::SectionKind as K;
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "keys") else {
        return;
    };
    let side = t.pan;
    let last = p.secs.last().map_or(0, |x| x.end());
    let builds: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|x| x.kind() == K::Build)
        .map(|x| (x.at, x.end()))
        .filter(|&(a, e)| {
            t.clips
                .iter()
                .any(|c| c.param.is_none() && (a..e).contains(&c.at.bar))
        })
        .collect();
    // ビルドの頭の既存のパン (ブレイクの終わりで片側へ戻す hold) は置き換える。終わりに既存のパン (次のブレイクの中央) があればそのまま
    let pan_at = |t: &crate::score::Track, bar: u32| {
        t.clips
            .iter()
            .any(|c| c.param.as_deref() == Some("pan") && c.at.bar == bar)
    };
    let ends: Vec<bool> = builds.iter().map(|&(_, e)| pan_at(t, e)).collect();
    for &(a, _) in &builds {
        t.clips
            .retain(|c| !(c.param.as_deref() == Some("pan") && c.at.bar == a));
    }
    for ((a, e), has) in builds.into_iter().zip(ends) {
        b.hold("keys", "pan", a, 0.0);
        if e < last && !has {
            b.hold("keys", "pan", e, side);
        }
    }
}

/// サブの最低音を置く範囲 (MIDI。F1〜C2。仕様 3)
const SUB_LOW: (i32, i32) = (29, 36);

/// ドロップのサブ (`bass`) はミッドベースのリフ (主旋律のトラック `lead` の主旋律。ハモリは除く) を同じ打点・同じ音程の
/// オクターブ下でなぞる (サブとミッドで 1 つの太いベース。仕様 3、docs/genres/future-house.md 12 章)。何オクターブ下げるかは
/// 曲で 1 つ: ドロップのリフの最低音が F1〜C2 ([`SUB_LOW`]) に最も近くなる数 (1 以上)。
/// 例外: 曲頭のセットアップ (DJ の繋ぎの 8 小節) の直後がドロップの曲 (約 5 %) のそのドロップは、セットアップのベースの型を
/// そのまま続ける (繋ぎの境目でベースの型・根音が替わらない。共通の検査 `setup_bass_leads_into_next`。12 章)
fn sub_follows_lead(b: &mut Builder, p: &Plan) {
    use crate::compose::stats::is_harm;
    use crate::score::{Pitch, SectionKind as K, Token, Transform, degree_to_midi};
    let drops: Vec<(u32, u32)> = p
        .secs
        .iter()
        .skip(2)
        .chain(p.secs.get(1).filter(|x| x.kind() != K::Drop))
        .filter(|x| x.kind() == K::Drop)
        .map(|x| (x.at, x.end()))
        .collect();
    let Some(lead) = b.tracks.iter().find(|t| t.name == "lead") else {
        return;
    };
    let pls: Vec<_> = lead
        .clips
        .iter()
        .filter(|c| {
            c.param.is_none()
                && !is_harm(&c.clip)
                && drops.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        })
        .cloned()
        .collect();
    let low = pls
        .iter()
        .flat_map(|c| {
            let tf = Transform {
                transpose: c.transpose,
                octave: c.octave,
                follow: Follow::None,
            };
            b.clips[&c.clip]
                .notes
                .iter()
                .flat_map(|seq| &seq.0)
                .filter_map(move |t| match t {
                    Token::Note { pitches, .. } => pitches.first().copied(),
                    _ => None,
                })
                .filter(|x| matches!(x, Pitch::Degree { .. }))
                .map(move |x| degree_to_midi(x, p.root, p.scale, None, tf))
        })
        .min();
    let Some(low) = low else {
        return;
    };
    // 範囲に最も近くなるオクターブ (1 オクターブ以上下げる)
    let dist = |m: i32| (SUB_LOW.0 - m).max(m - SUB_LOW.1).max(0);
    let n = (1..=4).min_by_key(|&n| dist(low - 12 * n)).unwrap();
    for &(a, e) in &drops {
        crate::compose::parts::hard_techno::clear_notes(b, "bass", a, e);
    }
    for mut c in pls {
        c.octave -= n;
        b.place("bass", c);
    }
}

/// サブの候補: (重み, 音量, 変え方)。先頭が定番。どれも `sub_bass` (1 声・広がり 0) で、倍音の量と頭・減衰だけが違う
/// (docs/genres/future-house.md 15 章)
type Sub = (f64, f32, fn(&mut SynthParams));
const SUBS: &[Sub] = &[
    // 丸いサイン
    (0.5, 0.23, |s| adsr(s, 0.003, 0.18, 0.75, 0.05)),
    // オルガン風: 1 オクターブ上のサインを少し足し、短く弾む
    (0.25, 0.296, |s| {
        adsr(s, 0.002, 0.14, 0.5, 0.04);
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.25, 12.0);
    }),
    // 打撃: ミッドベースと一緒に頭の音程が 1 オクターブ上から落ちる
    (0.25, 0.25, |s| {
        adsr(s, 0.002, 0.18, 0.65, 0.05);
        s.env2 = DROP_ENV;
        s.mods.push(route(ModSrc::Env2, ModDst::Pitch, 12.0));
    }),
];

/// 頭の音程の落ちの包絡 (約 30 ms)
const DROP_ENV: EnvParams = EnvParams {
    attack: 0.001,
    decay: 0.03,
    sustain: 0.0,
    release: 0.05,
};

fn route(src: ModSrc, dst: ModDst, depth: f32) -> ModRoute {
    ModRoute { src, dst, depth }
}

/// ミッドベースの候補: (プリセット, 音量, 変え方 (音源, 曲ごとのカットオフ, 曲ごとの変調の深さ))。先頭が定番。
/// 頭の音程の落ち・ユニゾン・フィルタの揺れは共通 (`tracks`。15 章)
type Mid = (Preset, f32, fn(&mut SynthParams, f32, f32));
const MIDS: &[Mid] = &[
    // 金属的な FM (比 2 / 比 √2)
    (Preset::MetalMidBass, 0.2, |s, cut, index| {
        (s.filter.cutoff, s.fm_index) = (cut, index)
    }),
    (Preset::ClangMidBass, 0.266, |s, cut, index| {
        (s.filter.cutoff, s.fm_index) = (cut, index)
    }),
    // オルガンベース: 丸く弾む。下はサブのトラックに任せるので、1 オクターブ下のサインは半分に。
    // 1k–5k が伴奏に埋もれない (`lead_stands_out`) よう、プリセットより明るい側へ
    (Preset::HouseOrganBass, 0.2, |s, cut, _| {
        s.filter.cutoff = (2600.0 * cut / MID_CUT).round();
        (s.sub, s.osc2_level) = (0.25, 0.3);
        s.mods.push(route(ModSrc::Env2, ModDst::Pitch, 12.0));
    }),
    // ホロウ: 比 2 の浅い FM (奇数倍音) で中空。変調の頭と強弱を浅くして金属的にしない
    (Preset::HouseFmBass, 0.323, |s, cut, index| {
        s.filter.cutoff = (2000.0 * cut / MID_CUT).round();
        (s.fm_ratio, s.fm_index) = (2.0, 0.6 * index);
        for m in &mut s.mods {
            m.depth = if m.src == ModSrc::Env2 { 1.5 } else { 0.4 };
        }
        s.mods.push(route(ModSrc::Env2, ModDst::Pitch, 12.0));
    }),
];
/// ミッドベースのカットオフ (曲ごとに 2200〜3400 Hz) の中央
const MID_CUT: f32 = 2800.0;

/// 音程のあるパートのトラック (`Hooks::tracks`)
fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "future-house-sound");
    let lo = p.lead_oct;

    // サブ: 低域だけを受け持つ丸いベース (ミッドベースの下)。深いサイドチェイン
    // 候補 ([`SUBS`]) から専用の乱数で選ぶ
    let ws: Vec<(usize, f64)> = SUBS.iter().enumerate().map(|(i, c)| (i, c.0)).collect();
    let (_, sub_vol, shape) = *crate::compose::sound::timbre(
        "bass",
        SUBS,
        *Rng::new(p.seed, "preset:future-house:bass").weighted(&ws),
        |c| c.1,
    );
    b.track(
        "bass",
        synth(Some(Preset::SubBass), |s| {
            s.filter.cutoff = 160.0;
            shape(s);
        }),
        sub_vol,
        0.0,
        vec![fx!(Eq { hp: 30.0 }), sidechain(9.0, 8.0, 1.0, 90.0)],
        (Follow::Root, -2),
    );

    // パッド: 明るめの暖かいパッド (ヴァース・ブレイク)
    b.track(
        "pad",
        synth(Some(Preset::WarmPad), |_| {}),
        0.08,
        0.0,
        vec![
            fx!(Eq {
                hp: 220.0,
                low: -3.0,
                low_freq: 250.0
            }),
            fx!(Reverb {
                size: 0.8,
                mix: 0.3,
                predelay: 20.0,
                lowcut: 300.0,
                highcut: 8000.0
            }),
            duck("kick", 0.6, 0.6),
            fx!(Width { amount: 1.7 }),
        ],
        (Follow::ChordNear, 0),
    );

    // スタブ: 7 度の短い和音 (ディープハウスの型 `dstab_off7`・`dstab_push7`: 8 分裏・2 拍目裏の押し)。曲ごとにカットオフ。
    // 音色の候補は専用の乱数 (曲ごとの値の乱数の並びを変えない)。倍率はソロの大きさを揃える音量
    let stab_cut = (1800.0 + 900.0 * rng.f()).round() as f32;
    let mut alt = Rng::new(p.seed, "preset:future-house");
    let (stab_p, stab_g) = *alt.pick(&[(Preset::HouseStab, 1.0), (Preset::DeepStab, 1.0)]);
    b.track(
        "chords",
        synth(Some(stab_p), |s| {
            adsr(s, 0.002, 0.16, 0.0, 0.09);
            s.filter.cutoff = stab_cut;
        }),
        0.1 * stab_g,
        -0.15,
        vec![
            fx!(Eq {
                hp: 300.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            sidechain(6.0, 6.0, 1.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.18,
                lowcut: 500.0
            }),
            fx!(Width { amount: 1.8 }),
        ],
        (Follow::Chord, 0),
    );

    // アルペジオ: 明るいプラック
    b.track(
        "arp",
        synth(Some(Preset::Pluck), |s| {
            adsr(s, 0.001, 0.15, 0.0, 0.08);
            s.voices = 4;
            s.filter.cutoff = 2200.0;
        }),
        0.07,
        0.0,
        vec![
            fx!(Eq { hp: 350.0 }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.4
            }),
            sidechain(6.0, 4.0, 2.0, 140.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.2,
                lowcut: 400.0
            }),
        ],
        (Follow::Chord, 0),
    );

    // ミッドベース (主旋律のトラック。ドロップの主役): 金属的な FM が 3 曲に 2 曲、ほかはオルガンベースかホロウ ([`MIDS`])。
    // 歪みは薄く (きれいで明るい)、1.5 kHz・3 kHz を持ち上げて金属の鳴りを前に出す。曲ごとにカットオフ・変調の深さ
    // 金属的な 2 種は前と同じ乱数 (`alt`) で選び、3 曲に 1 曲ほどを専用の乱数で金属的でない 2 種に替える
    let metal = alt.below(2);
    let mid = *Rng::new(p.seed, "preset:future-house:lead").weighted(&[
        (metal, 0.65),
        (2, 0.2),
        (3, 0.15),
    ]);
    let (mid_p, mid_vol, shape) = *crate::compose::sound::timbre("lead", MIDS, mid, |c| c.1);
    // 頭の音程の落ちの幅 (専用の乱数。12 半音が主、24 半音を 3 曲に 1 曲。割合は憶測)
    let drop_semis = *Rng::new(p.seed, "future-house-pitch-drop").pick(&[12.0, 12.0, 24.0]);
    let cut = (2200.0 + 1200.0 * rng.f()).round() as f32;
    let index = ((0.8 + 0.5 * rng.f()) * 10.0).round() as f32 / 10.0;
    let amount = ((1.2 + 0.6 * rng.f()) * 10.0).round() as f32 / 10.0;
    b.track(
        "lead",
        synth(Some(mid_p), |s| {
            shape(s, cut, index);
            // 頭の音程の落ち: 12 / 24 半音上から約 30 ms (env2 の減衰。−35 dB までの時間) で落とす (音程のしゃくりでなく
            // アタックの打撃感。仕様 5)。env2 は変調の深さ (fm) と共有なので、頭の金属の鳴りも同じ 30 ms に短くなる
            s.env2.decay = 0.03;
            for m in s.mods.iter_mut().filter(|m| m.dst == ModDst::Pitch) {
                m.depth = drop_semis;
            }
            // 2 小節で開閉するゆっくりしたフィルタの揺れ (フックの繰り返しに表情)
            (s.filter.lfo_depth, s.filter.lfo_period) = (0.4, 8.0);
            // ドロップのハモリ (`lead_harm`) を鳴らせるように 2 声。ユニゾン 2 を左右に広げる (曲全体の広がり。パンは中央)
            (s.voices, s.unison, s.detune, s.spread) = (2, 2, 0.06, 1.0);
        }),
        mid_vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 90.0,
                mid: 2.0,
                mid_freq: 1500.0
            }),
            fx!(Drive {
                amount: amount,
                mix: 0.35
            }),
            fx!(Eq {
                lp: 9000.0,
                mid2: 1.5,
                mid2_freq: 3000.0
            }),
            sidechain(7.0, 8.0, 1.0, 100.0),
            fx!(Delay {
                time: 0.375,
                feedback: 0.2,
                mix: 0.07,
                lowcut: 600.0
            }),
            // 薄いホールで横を作る (主役は中央のまま。曲全体の S/M)
            fx!(Reverb {
                size: 0.7,
                mix: 0.3,
                predelay: 15.0,
                lowcut: 400.0,
                highcut: 8000.0
            }),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): ベル寄りの FM のプラックを薄く
    b.track(
        "lead2",
        synth(Some(Preset::TechnoFmPluck), |s| {
            adsr(s, 0.002, 0.22, 0.2, 0.12);
            s.voices = 2;
        }),
        0.12,
        0.2,
        vec![
            fx!(Eq {
                hp: 600.0,
                high: -3.0,
                high_freq: 7000.0
            }),
            sidechain(6.0, 4.0, 2.0, 150.0),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの和音・ヴァースの予告): ハウスのピアノ / 明るいプラック。リリースカットピアノの曲はピアノ
    let piano = (Preset::HousePiano, 0.6);
    let (mut keys_p, mut keys_g) = *alt.pick(&[piano, (Preset::BigroomPluck, 0.9)]);
    if cut::chosen(p) {
        // 1.5 は下のユニゾンで下がる分
        (keys_p, keys_g) = (piano.0, piano.1 * 1.5);
    }
    b.track(
        "keys",
        synth(Some(keys_p), |s| {
            adsr(s, 0.001, 0.8, 0.2, 0.3);
            // 残響・ディレイを外すと左右の広がりが無くなる (`stereo_width_and_mono`) ので、ユニゾンで広げる
            if cut::chosen(p) {
                (s.unison, s.detune, s.spread) = (2, 0.06, 1.0);
            }
        }),
        0.42 * keys_g,
        -0.1,
        vec![
            // 1k–5k を持ち上げる (ヴァースの予告で主役になるときの聞き取りやすさ。`lead_stands_out`)
            fx!(Eq {
                hp: 220.0,
                mid2: 2.5,
                mid2_freq: 2500.0
            }),
            // ピンポンにしない (疎なピアノの和音・ビルドの詰めでは最初のこだまの側に寄る。seed 2 のビルドで L−R +6 dB)
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.18,
                lowcut: 400.0,
                pingpong: false
            }),
            fx!(Reverb {
                size: 0.75,
                mix: 0.28,
                predelay: 20.0,
                lowcut: 300.0,
                highcut: 9000.0
            }),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::None, lo),
    );

    // ロングトーン (ビルド): 空気のパッド / ストリングスのパッド
    b.track(
        "vox",
        synth(Some(*alt.pick(&[Preset::AirPad, Preset::StringPad])), |s| {
            adsr(s, 0.12, 0.7, 0.8, 0.45);
            s.voices = 4;
        }),
        0.13,
        0.0,
        vec![
            fx!(Eq { hp: 320.0 }),
            fx!(Reverb {
                size: 0.8,
                mix: 0.3,
                predelay: 25.0,
                lowcut: 300.0,
                highcut: 9000.0
            }),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::None, lo),
    );
}

/// ミッドベースのフック: 裏の 8 分に跳ねる短い音 (16 分 + 休み) の 1 小節の型を同じ音のまま返す。
/// オクターブの跳躍を混ぜ、句末は 8 分以上で落ちる
pub static FUTURE: Style = Style {
    cells: &[
        "x-.x..x.x-.x..x.",
        "x.x...x-x.x...x-",
        "..x-..x-..x...x.",
        "x-.x..x...x.x.x.",
        "..x.x.x-..x.x-..",
        "x...x.x-x-..x.x.",
        "x-..x.x...x-..x.",
        "..x...x.x-..x-x.",
    ],
    tails: &["x.x...x.x-------", "..x...x-x-------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 7,
    lo: -5,
    hi: 7,
    p_app: 0.0,
    p_skip: 0.25,
    p_repeat: 0.1,
    max_run: 3,
    mutate: 0.45,
    bars: 1,
    // ドロップの頭の弱起 (旋法の割合を変えた 12 章で、共通の検査の 20 曲のサビ相当の頭の弱起が 0.20 (基準 0.3 以上) に
    // 下がった。100 曲の平均は 0.38 で基準に近かったので、0.6 → 0.75 で余裕を取った)
    pickup: 0.75,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.3,
    contours: &[Contour::Wave, Contour::Wave, Contour::Descend],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Same, Hook, Same, Hook, Fake, Tail],
        &[Same, Same, Hook, Hook, Same, Same, Fake, Tail],
        &[Same, Hook, Hook, Hook, Same, Hook, Contrast, Tail],
    ],
    figures: &[
        (Figure::Repeat, 0.15),
        (Figure::Pedal, 0.1),
        (Figure::Line, 0.45),
        (Figure::Arp, 0.3),
    ],
    p_oct: 0.5,
    leap_long: 0.0,
    step: 0.5,
    motions: &[
        (melody::Motion::Common, 0.15),
        (melody::Motion::Chord, 0.5),
        (melody::Motion::Penta, 0.25),
        (melody::Motion::Tension, 0.1),
    ],
    motion: melody::Motion::Chord,
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章): FX なしの境界が入れる前から 30% を下回るので
/// 空いている境界には足さず (`at` は空)、既存の短いリバースシンバルの置き換え (`swap`) とリバーブのスローだけ。型の表は控えめの土台
const SPACE: SpaceDef = SpaceDef {
    at: &[],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate};

const S: FormSec = FormSec::DEFAULT;

/// ドロップ 2 の呼び名 ([`mixed`] が読む)
const DROP2: &str = "ドロップ 2 (リード追加・強化)";

/// ビルドの最後の 1 拍〜1 小節の無音 (拍と重み。回答では最後の 1 拍〜1 小節を無音にし、よく使うのは 1〜2 拍の無音
/// (かクラップ 1 発) とされる。重みは憶測)
const STOP: &[(u8, f64)] = &[(1, 0.35), (2, 0.35), (4, 0.3)];

/// 構成の雛形 (構成の回答 6 回目「3. Future House」の表。docs/genres/future-house.md 13 章)。型 1 (約 85 %) だけなので 100 % に。
/// ビルド 2 の「4 小節 (2 割)」は表どおり 4 小節も (段 C の 4 小節の行)。イントロ・ヴァース・ブレイク・アウトロの中身は今のまま
/// (`plays` を書かない)。ドロップ 2 はライドを足す (高域のリードは今の最後のドロップの 1 オクターブ上の重ね `lead2`。「オクターブ・
/// プラック」のアルペジオは progressive house の決め手 (ドロップのアルペジオ) と重なるので足さない。docs/genres/future-house.md 13 章)
const FORMS: &[FormTemplate] = &[FormTemplate {
    weight: 1.0,
    arc: Arc::Two,
    secs: &[
        FormSec {
            part: Part::Intro,
            name: "イントロ・グルーヴ",
            bars: &[(16, 0.7), (8, 0.3)],
            energy: (2, 3),
            ..S
        },
        FormSec {
            part: Part::Verse,
            name: "ヴァース (コード & メロディ)",
            bars: &[(16, 0.7), (8, 0.3)],
            energy: (3, 3),
            ..S
        },
        // 最後の 1 拍〜1 小節を無音に (「または クラップ 1 発」があるので確率は 0.8。憶測)
        FormSec {
            part: Part::Build,
            name: "ビルドアップ",
            bars: &[(8, 0.8), (16, 0.2)],
            energy: (4, 4),
            gap: 0.8,
            gap_beats: STOP,
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "ドロップ 1 (金属的 FM ベース)",
            bars: &[(16, 0.6), (32, 0.4)],
            energy: (5, 5),
            ..S
        },
        // ベースを外し、コードと主旋律のかけら
        FormSec {
            part: Part::Break,
            name: "ブレイク / ヴァース 2",
            bars: &[(16, 0.8), (8, 0.2)],
            energy: (2, 3),
            ..S
        },
        FormSec {
            part: Part::Build,
            name: "ビルドアップ 2",
            bars: &[(8, 0.8), (4, 0.2)],
            energy: (4, 4),
            gap: 0.8,
            gap_beats: STOP,
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: DROP2,
            bars: &[(32, 0.7), (16, 0.3)],
            energy: (5, 5),
            ..S
        },
        FormSec {
            part: Part::Outro,
            name: "アウトロ",
            bars: &[(16, 0.8), (8, 0.2)],
            energy: (2, 3),
            ..S
        },
    ],
}];
