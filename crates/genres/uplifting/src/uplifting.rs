//! ジャンル trance の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arc, Arp, ArrangeDef, Backbeat, Bass, Builder, CLAP, ChainDef, Chords, ClassicSound, DanceForm,
    DrumMix, Echo, Family, FormDef, GapFill, Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef,
    Hooks, IntroKind, Inversion, KickTune, Lead, Lift, Mo, Motion, OFF, OutroKind, Part, Perc,
    Plan, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex, TransitionDef, Valley, VaryDef, Voice,
};
use crate::compose::Rng;
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::sound::lead_layers::{Layer, Table};
use crate::compose::sound::{adsr, fm_epiano_keys, rave_orch, synth};
use crate::compose::sound::{copy_notes, drum, fx, hp, sidechain, swap_inst};
use crate::compose::transition::{SPACE_BUSY, SpaceDef};
use crate::fx::FxSpec;
use crate::score::Draft;
use crate::score::Follow;
use crate::score::Instrument;
use crate::score::Scale::{self, *};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::Preset;
use crate::synth::{EnvParams, FilterMode, ModDst, ModRoute, ModSrc, SynthParams, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("uplifting"),
    label: "Uplifting Trance",
    blurb: "高揚感のあるトランス (134〜142 BPM)\n・ゲートで刻むスーパーソーの和音\n・長い主旋律はブレイクで初めて現れ、明けのドロップで全開に\n・16 分のアルペジオと裏拍のベース",
    aliases: &[],
    genre: Some(Genre::Uplifting),
    group: super::Group::Trance,
    seed_salt: 2,
    bpm: (134.0, 142.0),
    family: Family::Dance,
    scales: &[(Scale::Minor, 0.8), (Scale::Major, 0.2)],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.25,
    // 宇宙・空・光
    themes: &[
        ("space", 3.0),
        ("time", 2.0),
        ("nature", 1.5),
        ("fantasy", 1.0),
        ("adventure", 1.0),
    ],
    feel_energy: 0.0,
    theme: crate::compose::melody::ThemeDef {
        // 休符のあとから入る曲を作る (弱起が多く、実際は 25 % ほど。 docs/melody.md 6.23)
        rest_in: 0.9,
        style: &TRANCE,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.85,
        line: crate::compose::melody::Line {
            arc: 0.9,
            gap_fill: 0.9,
        },
        stair: 0.85,
        climaxes: &[(0.5, 0.85), (0.5, 0.85), (0.25, 0.5)],
        // 主題の後半の展開: 持ち上げ・応答 (docs/melody_issues_plan.md M4)
        second: &[
            (crate::compose::melody::Second::Tail, 0.0),
            (crate::compose::melody::Second::Lift, 0.5),
            (crate::compose::melody::Second::Answer, 0.1),
            (crate::compose::melody::Second::Both, 0.4),
        ],
        // 2 回目以降のドロップの後半 4 小節を、食いか応答で変える (docs/melody_issues_plan.md M5)
        drop_vary: &[
            (crate::compose::melody::DropVary::Keep, 0.2),
            (crate::compose::melody::DropVary::Push, 0.3),
            (crate::compose::melody::DropVary::Answer, 0.5),
        ],
        // 強拍・長い音の 9 度・6 度・sus4 → 3 度 (docs/melody_issues_plan.md M6-2)
        color: 0.3,
        // 頭の小節のリズムを散らす型 (docs/melody.md 6.25): 長い音の歌う線のまま、3+3+2 とその並べ替えを混ぜる。ジャンル固有の出典は無く類推
        grids: &[
            "x-----x-----x-x-",
            "x--x--x---x---x-",
            "x-x--x--x-----x-",
            "x---x-----x-----",
            "x-----x---x---x-",
            "x-------x--x--x-",
            "x---x---x-x---x-",
            "x---x---x-----x-",
        ],
        // 句の終わりを空けて返す楽器 (docs/melody.md 6.26): 鍵盤かストリングス。トランスの「リードに別のシンセが 3 拍目から 8 分の下行で返す」例から。楽器は類推
        reply: 0.75,
        reply_by: &[("keys", 0.6, 22), ("vox", 0.4, 68)],
        // 2 小節の区切りの息継ぎの置き方 (docs/melody.md 6.29)
        breath: crate::compose::melody::Breath::MIX,
        // 区切りの前と最後の山で、高い方へ最大 1 オクターブ広げる (割合は推測。docs/melody.md 6.30)
        lift_edge: 0.6,
        lift_peak: 0.9,
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::DropBreak,
        intro: (0.2, 0.5, 0.3),
        gap: 0.3,
        gap_fills: &[
            (GapFill::Snare, 0.5),
            (GapFill::Kick, 0.2),
            (GapFill::Swell, 0.3),
        ],
        long_swell: false,
        dance: Some(DanceForm {
            // 長い溜めが主 (最後の山の前に 16〜32 小節のブレイクダウン)。右肩上がり (谷が短い) は使わない
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.1),
                (Arc::Early, 0.1),
                (Arc::Epic, 0.5),
            ],
            verse16: 0.7,
            build16: 0.35,
            fake: 0.0,
            // 山は 16 + 16 小節が定番 (ユーザーの仕様。docs/genres/uplifting.md 12 章)。長い溜めは +0.2。曲の長さ (2:00〜5:00)・
            // ドロップの量の制約で引き直すので、16 + 16 の曲は 7〜8 割になる (割合は憶測)
            double: 0.7,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            // 長いブレイク (サイケデリックトランスも 30 秒〜1 分以上。Wikipedia) を 32 小節にする
            break32: false,
            // 長い溜めの最後の谷はブレイクダウン (ハーフタイムのブリッジにしない)
            epic_bridge: false,
            quiet: 0.1,
            // 谷はキックの無い 16〜32 小節のブレイクダウン (主題を鍵盤で静かに提示 → 長いビルド)
            valleys: &[
                (Valley::Br16, 0.55),
                // ブレイクは最大 16 小節 (32 小節は長く感じる)
                (Valley::Br16, 0.35),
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
        valleys: &[],
    },
    rhythm: RhythmDef {
        bass: &[
            "bass_roll",
            "bass_roll",
            "bass_off",
            "bass_roll16",
            "bass_gallop16",
            "bass_acid",
            "bass_off16",
        ],
        sparse: &["bass_off", "bass_gallop16", "bass_off16"],
        dense: ("bass_roll16", "bass_roll"),
        fill: 0.4,
        accent_scale: 1.0,
        // 区切りのフィル: 推測: タムは使わない
        fills: &[
            ("fill", 0.5),
            ("fill_cut", 0.5),
            ("fill_1", 0.4),
            ("fill_2", 0.2),
            ("fill_332", 0.4),
        ],
        accents: &[("dot8", 0.35), ("332", 0.25), ("8th", 0.2), ("stop", 0.2)],
        drums: Some([HAT16, HAT8, CLAP, OFF, &["perc_trance", "perc_trance2"]]),
        setup_bass: "bass_roll",
        chords: &["gate"],
        arp: &["arp_updown", "arp_up", "arp_pedal", "arp_oct"],
        perc: &["perc_trance"],
        intro_bass: &[
            ("bass_off", 0.5),
            ("bass_off16", 0.3),
            ("bass_gallop16", 0.2),
        ],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.55), ("slow", 0.3), ("push", 0.15)],
        colors: &[
            ("borrowed bVI-bVII", 0.3),
            ("secondary dominant", 0.4),
            ("dorian IV", 0.3),
        ],
        dim: 0.08,
        sus: 0.45,
        // トランス: ブレイクのループを引き継ぐ・ペダル・加速
        builds: &[
            ("rising", 0.15),
            ("drop loop", 0.22),
            ("tonic pedal", 0.1),
            ("hold", 0.1),
            ("short loop", 0.1),
            ("accel", 0.1),
            ("descending", 0.08),
            ("contrast", 0.08),
            ("subdominant hold", 0.07),
        ],
        // ドロップはルートのベースで押す
        inversion: Some(Inversion {
            p: 0.3,
            cap: 2,
            only: &[],
            skip: &[Part::Drop],
        }),
        hook_colors: 0.4,
        lift: Lift::Chance(0.25),
        lift_semis: &[1, 2],
        lift_m3: true,
        away: 0.2,
        diatonic: false,
        iv_over_v: false,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        minor: &[
            ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
            ("1 | 6 | 7 | 1", "1 | 6 | 7 5(maj) | 1"),
            ("6 | 7 | 1 | 1", "6 | 7 | 5(maj) | 1"),
            ("1 | 4 | 7 | 3", "6 | 4 | 5(maj) | 1"),
            ("6 | 3 | 7 | 1", "6 | 3 | 7 | 1"),
            ("1 | 3 | 7 | 4", "6 | 3 | 7 | 1"),
            ("4 | 6 | 3 | 7", "4 | 6 | 7 | 1"),
        ],
        // 長調のトランス (アップリフティング)
        major: &[
            ("6 | 4 | 1 | 5", "6 | 4 | 5 | 1"),
            ("4 | 5 | 6 | 6", "4 | 5 | 4 5 | 1"),
            ("1 | 3 | 4 | 4", "6 | 5 | 4 5 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Trance,
        // 定番 (trance) のほかは、今あるキットの一部の部品に替える (docs/genres/uplifting.md)
        kits: &[
            (0.5, [None; 5]),
            (0.25, [None, Some((DrumKit::House, 0.97)), None, None, None]),
            (
                0.25,
                [
                    None,
                    None,
                    None,
                    Some((DrumKit::House, 1.01)),
                    Some((DrumKit::House, 1.01)),
                ],
            ),
        ],
        kick_tune: KickTune::Pick(&[0.0, -1.0, -2.0]),
        chimes: (14, 24.0, -4.0, 1.1, 0.25),
        // ボンゴ / コンガ風のタム
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(12.0),
                decay: Some(0.4),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(7.0),
                decay: Some(0.5),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(7.0),
                decay: Some(0.5),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser), Mo::Off],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser)],
            // ゲートの刻みにトレモロを重ねない
            chord_motions: &[
                Mo::M(Motion::Chorus),
                Mo::M(Motion::Phaser),
                Mo::M(Motion::Flanger),
                Mo::Off,
            ],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Clean, Tex::Warm],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm],
        },
        lead_layers: Some(&UPLIFT),
        expression: 1.0,
        filter_lfo: true,
        // トランスゲートのコード
        steady: &["chords"],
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
        ghost: true,
        // 909 の金物 (本物のシンバルの録音) の型。スネアはビルドの電子音のロール、タムは短い電子音なので替えない (docs/sound_issues_plan.md「P8b」)
        live: &[
            DrumKind::Hat,
            DrumKind::OpenHat,
            DrumKind::Crash,
            DrumKind::Ride,
        ],
        drum_clash: &[((0, 2), (3, 2))],
        lead_alt: &[],
        classic: Some(&CLASSIC),
        lead_harm: None,
        vary: VaryDef {
            keep_bass: false,
            keep_env: &["chords"],
            hall: &[("lead", 0.78, 1.0)],
        },
        // 低い音まで鳴るスーパーソーの和音とパッドは、デチューンが大きい曲でうなりが耳障りになる
        detune_cap: &[("chords", 0.2), ("pad", 0.14)],
        step: STEP,
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)
        share: Some(&crate::compose::sound::space::ShareDef {
            // パッドは残響ごとキックで沈むので自前 (ユーザーの決定 2026-12-24: ジャンル特有の残響は自前にする)
            own: &[("pad", "reverb")],
            // 主旋律の残響を、鳴っている間は下げて隙間で広げる (18 章の追記)
            bloom: &["lead", "keys", "keys_pno"],
            ..crate::compose::sound::space::ShareDef::STD
        }),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: true,
        fall: true,
        bridge_arp: true,
        break_hat: false,
        build_lead: true,
        verse_tease: Tease::Fragment,
        climax_shaker: false,
        intro_backbeat: false,
        lead_loops: false,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.5,
        long_rev: &[(16.0, 0.45), (8.0, 0.35), (4.0, 0.2)],
        rev_crash: 0.85,
        rev_kick: 0.25,
        uplift: true,
        impact: (0.6, 0.5),
        downlift: false,
        chimes: (0.5, 0.6),
    },
    hooks: Hooks {
        tracks: None,
        rework: None,
        arranged: Some(arranged),
        mixed: Some(mixed),
        finish: Some(finish),
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        instruments: Some(instruments),
        orch: Some(rave_orch),
    },
    backing: Some(&super::BackingDef {
        drop: &[
            ((super::SAME, super::Block), 0.5),
            (("chop16", super::Block), 0.25),
            (("off8", super::Block), 0.25),
        ],
        kime: 0.15,
        arp: &[
            (("updown", 16), 0.3),
            (("up", 16), 0.2),
            (("three", 16), 0.3),
            (("pedal", 16), 0.2),
        ],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 1.0,
    space: Some(&SPACE),
    // 構成の雛形 (構成の回答 3 回目の表。docs/genres/uplifting.md 14 章)。型 1・型 2 の割合 (約 80 / 20 %) を書かれた型だけで正規化
    form_templates: FORMS,
    // セットアップの後半に薄いパッド、ベースは頭から薄く (回答 3 回目の注。ユーザーの決定 1)
    setup: crate::compose::ending::SetupDef {
        pad: true,
        bass: true,
    },
    ..GenreDef::DEFAULT
};

/// ヴァースの上物 (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    let pad = "pad";
    b.put("arp", k.arp, a, n);
    b.sweep("arp", "filter.cutoff", a, n, 500.0, 4000.0);
    b.put("pad", pad, a, n);
    b.hold("pad", "filter.cutoff", a, 2500.0);
}

/// ドロップの上物 (`Hooks::drop`)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, _: Option<u32>) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    b.put("chords", k.chords, a, n);
    b.put("arp", k.arp, a, n);
    b.hold("arp", "filter.cutoff", a, 5000.0);
}

/// イントロの 8 小節目から 1 つ足す (docs/genres/uplifting.md 22 章): 曲の 6 割 (推測) はフィルタを閉じ気味のアルペジオ (ヴァースの頭の
/// 500 Hz より閉じると、ほかの音に埋もれて聞こえない)、残りはシェイカーかパーカッション。32 小節のイントロは、24 小節目からもう片方も足す
/// (パーカッションが頭から鳴る入り・予告の入りは足さない。ヴァースの頭より厚くなり、次で減って聞こえる)
fn intro_grow(b: &mut Builder, p: &Plan) {
    let Some(s) = p.secs.iter().find(|s| s.part == Part::Intro) else {
        return;
    };
    let mut rng = Rng::new(p.seed, "uplifting-intro-grow");
    let arp_first = rng.chance(0.6);
    // パーカッションが頭から鳴る入りはシェイカー
    let shaker = rng.chance(0.5) || p.intro == IntroKind::DrumsFirst;
    for (at, arp) in [(s.at + 8, arp_first), (s.at + 24, !arp_first)] {
        let full = matches!(p.intro, IntroKind::DrumsFirst | IntroKind::Teaser);
        if at >= s.end() || at > s.at + 8 && full {
            break;
        }
        let n = s.end() - at;
        if arp {
            b.put("arp", p.kit.arp, at, n);
            b.sweep("arp", "filter.cutoff", at, n, 600.0, 1600.0);
        } else if shaker {
            b.put("shaker", "shaker", at, n);
        } else {
            b.put("perc", p.kit.perc, at, n);
        }
    }
}

/// 16 + 16 小節の山 (`Hooks::arranged`): 続けて鳴るドロップの 1 つ目 (前半 16 小節) はパーカッションを外して主旋律とベース・
/// 16 分のクローズドハットで押し、2 つ目 (17 小節目から) の頭から主軸のライド (8 分裏) とパーカッションを、主旋律の最高音の
/// ブロックからシェイカーを足して最高潮にする (ユーザーの仕様。docs/genres/uplifting.md 12・13 章)。共通の編曲はドロップごとに
/// 後半 8 小節からパーカッションを置くので、そのままでは 9〜16・25〜32 小節に鳴って 17 小節目で消える
fn arranged(b: &mut Builder, p: &Plan) {
    intro_grow(b, p);
    let pairs: Vec<(u32, u32, u32)> = p
        .secs
        .windows(2)
        .filter(|w| w[0].part == Part::Drop && w[1].part == Part::Drop && w[0].end() == w[1].at)
        .map(|w| (w[0].at, w[1].at, w[1].end()))
        .collect();
    if !pairs.is_empty() {
        // ライド: big-room の `drop_ride` の音色に倣う (キットは uplifting のもの。音量・減衰・明るさは憶測)。高域だけ
        b.track(
            "ride",
            drum(DrumKind::Ride, |d| {
                (d.kit, d.decay, d.tone) = (DrumKit::Trance, 0.45, 0.8);
            }),
            0.1,
            0.25,
            vec![fx!(Eq { hp: 2500.0 })],
            (Follow::None, 0),
        );
        // 8 分裏 (共通の `offbeat` と同じ形。オープンハットと clip を共有すると強弱の揺らぎの付け方が変わるので別の名前)
        b.notes("up_ride", ".:8 x . x . x . x");
    }
    for &(a, m, e) in &pairs {
        let Some(t) = b.tracks.iter_mut().find(|t| t.name == "perc") else {
            return;
        };
        // 刻みの型 (`drum_grooves` の後の名前) は前半に置かれたものを引き継ぐ
        let clip = t
            .clips
            .iter()
            .find(|c| c.param.is_none() && (a..e).contains(&c.at.bar))
            .map_or(p.kit.perc.to_string(), |c| c.clip.clone());
        t.clips
            .retain(|c| c.param.is_some() || !(a..e).contains(&c.at.bar));
        b.put("perc", &clip, m, e - m);
        b.put("ride", "up_ride", m, e - m);
        // シェイカーは 2 つ目の主旋律の最高音の 8 小節ブロックから (共通の編曲がパーカッションを置く位置と同じ規則。山の頂点を
        // いちばん厚くする。`climax_alignment`)
        let c = p.peaks.get(&m).map_or(m, |&c| m + (c - m) / 8 * 8);
        b.put("shaker", "shaker", c, e - c);
    }
}

/// 主題はブレイクダウンで初めて聴かせる (`Hooks::mixed`): 最初のブレイクより前のドロップ から、主旋律と
/// その重ね (名前が `lead` で始まるトラック) を外す (直後のビルドのロールも)。前のドロップはゲートの和音・アルペジオ・ベースで押し、主題はブレイクで
/// 鍵盤が静かに出し、ブレイク明けのドロップで supersaw に戻る (docs/genres/uplifting.md 11 章)。ブレイクの無い曲は変えない
fn mixed(b: &mut Builder, p: &Plan) {
    let Some(brk) = p.secs.iter().find(|s| s.part == Part::Break).map(|s| s.at) else {
        return;
    };
    // ブレイクより前のドロップと、その直後のビルド (前のドロップの主題から作るロール。`build_roll`)
    let early: Vec<(u32, u32)> = p
        .secs
        .windows(2)
        .flat_map(|w| [(&w[0], false), (&w[1], w[0].part == Part::Drop)])
        .filter(|&(s, after_drop)| {
            s.end() <= brk && (s.part == Part::Drop || s.part == Part::Build && after_drop)
        })
        .map(|(s, _)| (s.at, s.end()))
        .collect();
    for t in b.tracks.iter_mut().filter(|t| t.name.starts_with("lead")) {
        t.clips.retain(|c| {
            c.param.is_some() || !early.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
}

/// 分けたサブベース (共通の `sound::bass` の `sub`。曲の 4 割で足す) の音量の倍率 (`finish`)
const SUB_GAIN: f32 = 0.5;

/// 分けたサブベースを 6 dB 下げる (`Hooks::finish`)。サブのサイン (音量 0.24) はミッドのベースより 7 dB ほど大きく、ミッドの
/// ベースは 110 Hz の hp でもほとんど小さくならないので、サブのある曲だけ曲全体の RMS が 1.2〜1.3 dB 大きかった
/// (曲ごとのばらつきのいちばん大きな原因。docs/loudness_sweep.md)
fn finish(s: &mut Draft, p: &Plan) {
    if let Some(t) = s.tracks.iter_mut().find(|t| t.name == "sub") {
        t.volume *= SUB_GAIN;
    }
    // 主旋律のまとまりのシンセは内側 4 倍で回す (発振器の折り返しを減らす。15 章)。歪みの 4 倍は付けても外しても折り返しが変わらなかったので付けない (docs/sound_baseline.md「発振器の折り返し」)
    crate::compose::sound::oversample_leads(s);
    // FM のエレピの曲の 7 割 (推測) は、ブレイクの主題を物理モデルのピアノで弾く (20 章)。`soft_piano` の曲は `instruments` で替える
    let fm = |t: &crate::score::Track| matches!(&t.inst, Instrument::Synth(x) if t.name == "keys" && x.preset == Some(Preset::FmEpiano));
    if s.tracks.iter().any(fm) {
        crate::compose::parts::piano::move_breaks(s, p, 0.7, 1.24);
    }
    crate::compose::parts::orch_chop::vary(s, p, ORCH_CHOP);
    crate::compose::parts::timpani::add(s, ORCH_TIMP);
    crate::compose::parts::orch_chop::choke(s);
}

/// オケヒに重ねるティンパニの音量 (docs/sound_design.md「オケヒのティンパニ」)
const ORCH_TIMP: f32 = 0.4;

/// 変わり目の合いの手のオケヒのうち、刻めるもの (`parts::orch_chop`) を刻む割合
const ORCH_CHOP: f64 = 0.5;

/// 音色の型 (`SoundDef::classic`)
const CLASSIC: ClassicSound = ClassicSound {
    // ジャンル間で同じ音色を使い回さない (big room の矩形波重ねはユーロビートだけ、チップ風はチップチューンだけ)
    lead: &[Lead::Supersaw, Lead::Supersaw, Lead::Trance],
    bass: &[
        Bass::TranceRolling,
        Bass::TranceRolling,
        Bass::Acid,
        Bass::PsyRoll,
    ],
    acid_alt: Bass::TranceRolling,
    // トランスゲートは supersaw を刻むのが定番 (柔らかいパッドのゲートは時々)
    chords: &[
        Chords::GateSaw,
        Chords::GateSaw,
        Chords::GateSaw,
        Chords::GatePad,
    ],
    chords_by_lead: &[],
    arp: &[Arp::Pluck, Arp::Pluck, Arp::Bell, Arp::PsyFm],
    motion: &[Motion::Chorus, Motion::Flanger, Motion::Phaser],
    hall: &[0.78, 0.85, 0.92],
    pad: &[Preset::Pad, Preset::SweepPad],
    pad2: 0.75,
    sub: true,
    bright_bass: true,
    pump: 0.6,
    open_lead: true,
    lead2: (Voice::Fn(lead2), 0.18),
    keys: (Voice::Fn(fm_epiano_keys), 0.3),
    vox: (Voice::Fn(vox), 0.2),
};

/// オクターブ上のレイヤー: プラック
fn lead2() -> Instrument {
    synth(Some(Preset::TrancePluck), |s| {
        adsr(s, 0.001, 0.25, 0.0, 0.15);
        s.voices = 4;
        s.filter.cutoff = 2000.0;
    })
}

/// ロングトーン: ストリングス
fn vox() -> Instrument {
    synth(Some(Preset::StringPad), |s| {
        adsr(s, 0.08, 0.5, 0.9, 0.3);
        s.voices = 4;
    })
}

/// 楽器系の音源 (`Hooks::instruments`)
fn instruments(b: &mut Builder, p: &Plan, rng: &mut Rng) {
    use crate::compose::Part::*;
    lead_family(b, p);
    bass_family(b, p);
    let mut roll = |x: f64| rng.chance(x);
    // ブレイクで主題を弾く鍵盤を柔らかいピアノに
    if roll(0.45) {
        let inst = synth(Some(Preset::SoftPiano), |s| adsr(s, 0.001, 4.5, 0.0, 0.5));
        swap_inst(b, "keys", inst, 0.3);
        // そのうち 8 割は物理モデルのピアノ (割合は推測。docs/physical_piano.md 1.2)
        crate::compose::parts::piano::swap(b, p, "keys", 0.8, 0.98);
    }
    // ロングトーン (vox) をビブラートの深いストリングスのレガートに
    if roll(0.5) {
        let inst = synth(Some(Preset::StringLegato), |s| {
            adsr(s, 0.1, 0.5, 0.9, 0.35);
            s.voices = 4;
        });
        swap_inst(b, "vox", inst, 0.2);
    }
    // ヴァースのアルペジオをピチカートで
    if roll(0.35) {
        b.track(
            "pizz",
            synth(Some(Preset::StringPizz), |s| s.voices = 4),
            0.3,
            0.0,
            vec![
                hp(200.0),
                fx!(Notepan {
                    mode: crate::fx::NotepanMode::Alternate,
                    depth: 0.3
                }),
                sidechain(4.0, 4.0, 2.0, 120.0),
                fx!(Delay {
                    time: 0.5,
                    feedback: 0.3,
                    mix: 0.2,
                    lowcut: 400.0
                }),
            ],
            (Follow::Chord, 0),
        );
        copy_notes(b, p, "arp", "pizz", &[Verse], None, true);
    }
    // ブレイクの緊張: パッドに 1 オクターブ上のストリングスのトレモロを重ねる
    if roll(0.35) {
        b.track(
            "str",
            synth(Some(Preset::StringTrem), |s| s.voices = 4),
            0.13,
            0.0,
            vec![
                hp(350.0),
                fx!(Chorus {
                    sync: 8.0,
                    mix: 0.3,
                    phase: 0.5
                }),
                fx!(Width { amount: 1.5 }),
            ],
            (Follow::ChordNear, 1),
        );
        copy_notes(b, p, "pad", "str", &[Break], None, false);
    }
}

pub static TRANCE: Style = Style {
    cells: &[
        "x--x--x-x---x---",
        "x--x--x---x-x---",
        "x-------x---x---",
        "x-------x-x-x---",
        "x---x--x--x-x---",
        "x---x--x-x------",
        "x-----x-x---x---",
    ],
    tails: &["x---x-x-x-------", "x-x-x-----------", "x---x-----------"],
    ends: &[],
    notes: (3, 8),
    strong: &[0, 8],
    max_leap: 5,
    lo: -3,
    hi: 7,
    p_app: 0.25,
    p_skip: 0.1,
    p_repeat: 0.05,
    max_run: 3,
    mutate: 0.35,
    bars: 2,
    pickup: 0.8,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.3), (4, 0.35), (6, 0.2), (8, 0.1), (12, 0.05)],
    pickup_mid: 0.15,
    contours: &[
        Contour::Arch,
        Contour::Rise,
        Contour::Wave,
        Contour::Descend,
        Contour::Valley,
    ],
    climax: (0.5, 0.85),
    forms: &[&[Same, Tail], &[Same, Keep], &[Same, Tail], &[Same, Seq]],
    figures: &[
        (Figure::Line, 0.75),
        (Figure::Arp, 0.1),
        (Figure::Pedal, 0.05),
        (Figure::Repeat, 0.1),
    ],
    p_oct: 0.15,
    leap_long: 0.6,
    step: 0.8,
    motions: &[
        (melody::Motion::Chord, 0.4),
        (melody::Motion::Guide, 0.2),
        (melody::Motion::Tension, 0.2),
        (melody::Motion::Penta, 0.2),
    ],
    motion: melody::Motion::Chord,
};

/// ステップ型 LFO (docs/preset_plan.md 5.6): 曲の 4 割で、ドロップと後半のビルドにパッドのトランスゲート (音量) とアルペジオのカットオフ
const STEP: crate::compose::sound::step::StepDef = crate::compose::sound::step::StepDef {
    share: 0.4,
    parts: &[
        crate::compose::sound::step::StepPart {
            track: "pad",
            rate: 0.25,
            cutoff: 0.0,
            reso: 0.0,
            amp: 0.8,
            drive: 0.0,
        },
        crate::compose::sound::step::StepPart {
            track: "arp",
            rate: 0.25,
            cutoff: 1.0,
            reso: 0.1,
            amp: 0.0,
            drive: 0.0,
        },
    ],
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 10 章)。型の表は 多めの土台 (`SPACE_BUSY`)
const SPACE: SpaceDef = SpaceDef {
    at: &[
        (Part::Intro, 0.1),
        (Part::Verse, 0.1),
        (Part::Outro, 0.1),
        (Part::Build, 0.1),
        (Part::Break, 0.1),
    ],
    ..SPACE_BUSY
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 3 回目「1. Uplifting Trance」の表のとおり)。アウトロの「16 または 32」は共通の決まり (アウトロは 16 小節まで)
/// で 16 だけ。32 小節のクライマックスは 16 + 16 (17 小節目からライド・パーカッション。12・13 章) になる。テック・ドロップはリードを抜いた
/// グルーヴなので、最後の山を Drop (クライマックス) に保つためヴァースとして読む (docs/genres/uplifting.md 14 章)
const FORMS: &[FormTemplate] = &[
    // 型 1: 王道ユーフォリック・クライマックス型 (約 80 %)
    FormTemplate {
        weight: 0.8,
        arc: Arc::Epic,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "ローリング・イントロ",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (2, 3),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ドライビング・セクション",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (3, 4),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイクダウン (前半: 静)",
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (1, 2),
                ..S
            },
            FormSec {
                part: Part::Quiet,
                name: "ブレイクダウン (後半: 昇華)",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (3, 3),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルドアップ",
                bars: &[(8, 0.6), (16, 0.4)],
                energy: (4, 4),
                gap: 0.3,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "クライマックス (メイン)",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "クールダウン (アウトロ)",
                bars: &[(16, 1.0)],
                energy: (2, 3),
                ..S
            },
        ],
    },
    // 型 2: テック・トランス・ハイブリッド型 (約 20 %)
    FormTemplate {
        weight: 0.2,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "テック・イントロ",
                bars: &[(16, 0.8), (32, 0.2)],
                energy: (3, 3),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ドライビング & アシッド",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (4, 4),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイクダウン",
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルドアップ",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (4, 4),
                gap: 0.3,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "クライマックス (メイン)",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "テック・ドロップ (後奏)",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (4, 5),
                plays: Some(&[Kick, Bass, Hat, Clap, Arp, Fx]),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 1.0)],
                energy: (2, 2),
                ..S
            },
        ],
    },
];

// ---------------------------------------------------------------------------
// リード・ベースの系統 (docs/genres/uplifting.md 15 章)
// ---------------------------------------------------------------------------

/// ベロシティでカットオフを開く (強い音ほど明るく)
fn vel(s: &mut SynthParams, depth: f32) {
    s.mods.push(ModRoute {
        src: ModSrc::Velocity,
        dst: ModDst::Cutoff,
        depth,
    });
}

/// スーパーソーを 9 本・外側ほど小さく (中央寄せ 1.6 乗、両端 0.6) し、上を 24 dB/oct で整える (今までの 2 系統の作り直し)
fn wide9(s: &mut SynthParams, cutoff: f32) {
    (s.unison, s.detune, s.detune_shape) = (9, 0.24, 1.6);
    (s.uni_mix, s.uni_taper) = (0.6, 1.0);
    (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp24, cutoff);
    vel(s, 0.5);
}

fn lead_saw() -> Instrument {
    synth(Some(Preset::Supersaw), |s| {
        adsr(s, 0.005, 0.4, 0.75, 0.3);
        s.voices = 4;
        wide9(s, 7000.0);
    })
}
fn lead_trance() -> Instrument {
    synth(Some(Preset::TranceLead), |s| {
        adsr(s, 0.008, 0.5, 0.75, 0.35);
        wide9(s, 7200.0);
    })
}
fn lead_anthem() -> Instrument {
    synth(Some(Preset::UpliftAnthem), |s| vel(s, 0.5))
}
fn lead_legato() -> Instrument {
    synth(Some(Preset::UpliftLegato), |s| vel(s, 0.5))
}
fn lead_pluck() -> Instrument {
    synth(Some(Preset::UpliftPluckLead), |s| vel(s, 1.0))
}
fn lead_gate() -> Instrument {
    synth(Some(Preset::UpliftGateLead), |s| vel(s, 0.5))
}

/// 系統 1 つ (音源, トラックの音量)
pub type Tone = (fn() -> Instrument, f32);

/// 主旋律の芯の系統と音量 (同じフレーズのソロの RMS を揃える。`uplifting_families_level`)。重複は重み
pub const LEADS: &[Tone] = &[
    (lead_saw, 0.2),
    (lead_trance, 0.175),
    (lead_anthem, 0.217),
    (lead_anthem, 0.217),
    (lead_legato, 0.2),
    (lead_pluck, 0.233),
    (lead_gate, 0.214),
];

/// 主旋律の残響 (ホール) の送りの倍率。芯は乾き気味に (輪郭を残響に埋めない)
const LEAD_HALL: f32 = 0.6;
/// 残響を浅くして減った分の主旋律の音量の戻し (+1 dB)
const LEAD_DRY: f32 = 1.12;

/// 主旋律の芯を曲ごとに選ぶ (専用の乱数 `uplift-lead`。ほかの選択は変わらない)。チェーンは今までのもの (残響だけ浅く)
fn lead_family(b: &mut Builder, p: &Plan) {
    let (f, vol) =
        *crate::compose::sound::pick_timbre(&mut Rng::new(p.seed, "uplift-lead"), "lead", LEADS);
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "lead") else {
        return;
    };
    (t.inst, t.volume) = (f(), vol * LEAD_DRY);
    for x in &mut t.fx {
        if let FxSpec::Reverb(r) = x {
            r.mix = (r.mix * LEAD_HALL * 100.0).round() / 100.0;
        }
    }
}

fn bass_off() -> Instrument {
    synth(Some(Preset::UpliftOffBass), |s| vel(s, 0.6))
}
fn bass_reese() -> Instrument {
    synth(Some(Preset::UpliftReeseRoll), |s| vel(s, 0.6))
}
fn bass_pluck() -> Instrument {
    synth(Some(Preset::UpliftPluckBass), |s| vel(s, 0.8))
}
fn bass_psy() -> Instrument {
    synth(Some(Preset::PsyBass), |_| {})
}

/// ベースの系統と音量の倍率 (None = 今までの選択 (ほぼローリング) のまま)。重複は重み。倍率は今までのベースの音量
/// (編曲がオートメーションに書いた値) に掛ける
pub const BASSES: &[Option<Tone>] = &[
    None,
    None,
    Some((bass_off, 0.684)),
    Some((bass_reese, 0.708)),
    Some((bass_pluck, 1.0)),
    Some((bass_psy, 1.0)),
];

/// ベースの音源を曲ごとに選ぶ (専用の乱数 `uplift-bass`)。アシッドのパターンの曲は acid のまま。チェーンは今までのもの
fn bass_family(b: &mut Builder, p: &Plan) {
    let i = Rng::new(p.seed, "uplift-bass").below(BASSES.len());
    let Some((f, gain)) =
        *crate::compose::sound::timbre("bass", BASSES, i, |x| x.map_or(1.0, |x| x.1))
    else {
        return;
    };
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "bass") else {
        return;
    };
    if matches!(&t.inst, Instrument::Synth(s) if s.preset == Some(Preset::Acid)) {
        return;
    }
    t.inst = f();
    t.volume *= gain;
}

// 主旋律の層 (lead_layers の表。芯は上の系統): 広がり (全曲)・1 オクターブ上 (2 回目以降のドロップ)・空気 (2 オクターブ上の
// ハイパス)・アタック (プラック / クリック)

fn layer_wide() -> Instrument {
    synth(Some(Preset::Supersaw), |s| {
        (s.unison, s.detune, s.detune_shape, s.spread) = (11, 0.32, 1.6, 1.0);
        (s.uni_mix, s.uni_taper, s.voices) = (0.55, 1.0, 4);
        adsr(s, 0.01, 0.3, 0.8, 0.2);
        s.filter.cutoff = 7000.0;
    })
}
fn layer_oct() -> Instrument {
    synth(Some(Preset::Supersaw), |s| {
        (s.unison, s.detune, s.uni_taper, s.voices) = (5, 0.2, 1.0, 4);
        adsr(s, 0.005, 0.25, 0.8, 0.18);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp24, 9000.0);
    })
}
fn layer_air() -> Instrument {
    synth(None, |s| {
        (s.osc, s.unison, s.detune, s.spread, s.voices) = (Wave::Saw, 3, 0.25, 1.0, 4);
        adsr(s, 0.005, 0.25, 0.8, 0.18);
        (s.filter.mode, s.filter.cutoff, s.filter.reso) = (FilterMode::Hp, 7000.0, 0.1);
    })
}
fn layer_pluck() -> Instrument {
    synth(Some(Preset::TrancePluck), |s| s.voices = 4)
}
/// 短い FM の打撃 (変調の深さを 20 ms で落とし、音量も 40 ms で消す)
fn layer_click() -> Instrument {
    synth(None, |s| {
        (s.osc, s.fm_ratio, s.fm_index, s.voices) = (Wave::Fm, 3.0, 0.0, 4);
        adsr(s, 0.001, 0.04, 0.0, 0.03);
        s.env2 = EnvParams {
            attack: 0.001,
            decay: 0.02,
            sustain: 0.0,
            release: 0.02,
        };
        s.mods.push(ModRoute {
            src: ModSrc::Env2,
            dst: ModDst::Fm,
            depth: 5.0,
        });
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 6000.0);
    })
}

static WIDE: Layer = Layer {
    track: "lead_wide",
    oct: 0,
    // −3 dB だと、息継ぎをずらして音の詰まった主題 (docs/melody.md 6.29) で主役との差が 2.5 dB を切る曲がある
    db: -3.3,
    gain: 1.07,
    inst: layer_wide,
    later: false,
};
static OCT: Layer = Layer {
    track: "lead_oct",
    oct: 1,
    db: -5.0,
    gain: 1.0,
    inst: layer_oct,
    later: true,
};
static AIR: Layer = Layer {
    track: "lead_air",
    oct: 2,
    db: -12.0,
    gain: 2.45,
    inst: layer_air,
    later: false,
};
static PLUCK: Layer = Layer {
    track: "lead_pluck",
    oct: 1,
    db: -6.0,
    gain: 1.23,
    inst: layer_pluck,
    later: false,
};
static CLICK: Layer = Layer {
    track: "lead_click",
    oct: 0,
    db: -8.0,
    gain: 1.66,
    inst: layer_click,
    later: false,
};

fn never(_: &str, _: &[&Layer], _: Option<&Layer>) -> bool {
    false
}

/// uplifting の主旋律の層。広がりの層 (大きなスーパーソー) は全曲で重ねる
pub static UPLIFT: Table = Table {
    cores: &[],
    bodies: &[
        &[&WIDE, &AIR],
        &[&WIDE, &OCT, &AIR],
        &[&WIDE, &OCT, &AIR],
        &[&WIDE],
        &[&WIDE, &OCT],
    ],
    attacks: &[None, Some(&PLUCK), Some(&PLUCK), Some(&CLICK)],
    base: 0.0,
    layer_vol: None,
    bad: never,
};
