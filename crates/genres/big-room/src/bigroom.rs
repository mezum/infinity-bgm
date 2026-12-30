//! ジャンル big-room (big room) の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{
    Arc, Arp, ArrangeDef, Backbeat, Bass, Builder, CLAP, ChainDef, Chords, ClassicSound, DanceForm,
    DrumMix, Echo, Family, FormDef, GapFill, Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef,
    Hooks, IntroKind, Inversion, KickTune, Lead, Lift, Mo, Motion, OFF2, OutroKind, Part, Perc,
    Plan, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex, TransitionDef, Valley, VaryDef, Voice,
    lead_layers,
};
use crate::compose::form::Var;
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::sound::swap_inst;
use crate::compose::sound::{BELL_LP, adsr, drum, duck, fx, rave_orch, synth, vibrato};
use crate::compose::transition::{SPACE_BUSY, SpaceDef};
use crate::compose::{Rng, stats};
use crate::fx::FxSpec;
use crate::score::Draft;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Instrument, Placement, Pos};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::Preset;
use crate::synth::{FilterMode, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("big-room"),
    label: "Big Room",
    blurb: "大きな会場向けの EDM (126〜132 BPM)\n・長いビルドと、音数の少ない大きなドロップ\n・単純で覚えやすいリードのフック\n・重いキックが前に出る",
    aliases: &["bigroom"],
    genre: Some(Genre::Bigroom),
    group: super::Group::Bass,
    seed_salt: 3,
    bpm: (126.0, 132.0),
    family: Family::Dance,
    // 短調 (自然短音階) とフリギアが 9 割以上、長調は 1 割未満 (ユーザーの回答。docs/genres/big-room.md 2.6。
    // 短調とフリギアの比は憶測)
    scales: &[
        (Scale::Minor, 0.67),
        (Scale::Phrygian, 0.3),
        (Scale::Major, 0.03),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor, Phrygian],
    // ドロップを削った分 (コード・パッド・アルペジオ) の平均 −0.35 dB を戻す。構成の雛形 (長いブレイクダウンが 2 回) で曲の RMS が
    // 下がった分 (seed 1〜12 で −0.3〜−0.5 dB、seed 7 が −17.04 dBFS) をもう 0.4 dB (docs/genres/big-room.md 4.5)
    master_volume: 1.26,
    // 祝祭・電気
    themes: &[
        ("festival", 3.0),
        ("cyber", 1.5),
        ("action", 1.5),
        ("space", 1.0),
    ],
    feel_energy: 0.5,
    theme: crate::compose::melody::ThemeDef {
        // 頭のルートは置き換えない (ビルドで鍵盤が vox に埋もれる曲が出て `lead_stands_out` に掛かる。docs/melody.md 6.23)
        off_root: 0.0,
        style: &EDM,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.8,
        },
        // 反復の単位を原型の形のまま写す (docs/melody_issues_plan.md M1)
        keep_shape: 0.8,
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
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::DropBreak,
        intro: (0.3, 0.5, 0.2),
        // ドロップの直前の無音は big room のビルドの定型 (docs/genres.md 3.4)。0.45 から上げた
        gap: 0.65,
        gap_fills: &[
            (GapFill::Snare, 0.4),
            (GapFill::Kick, 0.35),
            (GapFill::Swell, 0.25),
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
            verse16: 0.4,
            build16: 0.15,
            fake: 0.0,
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
        valleys: &[],
    },
    rhythm: RhythmDef {
        // ドロップはピッチ付きキック + 長いサブ (ルート)。ベースは最低限 (リフを主役にしない。electro house と分ける)
        bass: &["bass_dot4"],
        sparse: &["bass_off", "bass_dot8", "bass_dot4", "bass_gallop16"],
        dense: ("bass_sus", "bass_dot4"),
        fill: 0.35,
        accent_scale: 1.15,
        // 区切りのフィル: 推測: トライバルなタムのキットなのでタムも使う
        fills: &[
            ("fill", 0.3),
            ("fill_cut", 0.3),
            ("fill_snt", 0.2),
            ("fill_tom", 0.2),
            ("fill_1", 0.4),
            ("fill_2", 0.2),
            ("fill_332", 0.4),
        ],
        accents: &[("332", 0.3), ("dot8", 0.2), ("stop", 0.3), ("8th", 0.2)],
        drums: Some([HAT16, HAT8, CLAP, OFF2, &["perc_tribal", "perc_tribal2"]]),
        setup_bass: "bass_sus",
        chords: &["pluck"],
        arp: &["arp_up"],
        perc: &["perc_tribal"],
        // 裏の 16 分 2 つ (4 分間隔にならない)
        intro_bass: &[("bass_off", 0.5), ("bass_gallop16", 0.5)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.55), ("slow", 0.25), ("push", 0.2)],
        colors: &[
            ("borrowed iv", 0.3),
            ("borrowed bVI-bVII", 0.3),
            ("secondary dominant", 0.4),
        ],
        dim: 0.1,
        sus: 0.45,
        // big room: ドロップの頭まで和音を動かさない (ペダル・1 和音) か、ドロップのループをそのまま・短くして使う
        builds: &[
            ("rising", 0.15),
            // 属音のペダル (dominant pedal、0.08) は主音のペダルへ寄せた: フリギアでは v が減三和音で ♭III に替わり、
            // IV/5 のペダルの次でベースが動いてしまう (`inversions_smooth_the_bass`。docs/genres/big-room.md 2.6)
            ("tonic pedal", 0.2),
            ("hold", 0.12),
            ("drop loop", 0.15),
            ("short loop", 0.15),
            ("accel", 0.08),
            ("subdominant hold", 0.05),
            ("descending", 0.05),
            ("contrast", 0.05),
        ],
        // ドロップはルートのベースで押す
        // 確率は 0.25 → 0.15: 構成の雛形でブレイクダウンとビルドが 2 回ずつになり、分数コードが 1 曲 0.64 に増えた
        // (big room は 0.5 以下。共通の `inversions_smooth_the_bass`。docs/genres/big-room.md 4.5)
        inversion: Some(Inversion {
            p: 0.15,
            cap: 2,
            only: &[Part::Build, Part::Break, Part::Verse],
            skip: &[],
        }),
        hook_colors: 0.4,
        // ドロップで上げる転調はほとんど使わない (docs/genres.md 3.3)
        lift: Lift::Chance(0.02),
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.2,
        diatonic: false,
        iv_over_v: false,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        // big room: i–VI–III–VII か、i 一発 (リードの音形で聞かせる。4 小節目だけ VII に触れる)。docs/genres.md 3.3。
        // 長調の vi–IV–I–V 系 (progressive house の定番) は使わない
        minor: MINOR_PROGS,
        major: &[
            ("1 | 1 | 1 | 4", "1 | 1 | 4 5 | 1"),
            ("1 | 3 | 6 | 4", "1 | 3 | 4 5 | 1"),
        ],
        // フリギアも短調と同じ進行 (♭II の和音は使わない。主音とオクターブのモチーフ・主音のサブと半音でぶつかるため。
        // フリギアの色は旋律の ♭2 で出す。docs/genres/big-room.md 2.6)
        phrygian: Some(MINOR_PROGS),
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Bigroom,
        // 定番 (bigroom) のほかは、今あるキットの一部の部品に替える (docs/genres/big-room.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::Hard, 0.93)),
                    None,
                    Some((DrumKit::Hard, 1.15)),
                    Some((DrumKit::Hard, 1.14)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::House, 0.93)),
                    None,
                    Some((DrumKit::House, 1.22)),
                    Some((DrumKit::House, 1.22)),
                ],
            ),
        ],
        // キットのキックの終点 50 Hz (≒ MIDI 31.35) から、主音の音名へ最短で (±6 半音)
        kick_tune: KickTune::Root(31.35),
        chimes: (12, 26.0, -2.0, 0.9, 0.35),
        // トライバルの低いタム / リム
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-3.0),
                decay: Some(0.5),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-3.0),
                decay: Some(0.5),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-2.0),
                tone: Some(0.4),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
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
        lead_layers: Some(&lead_layers::EDM),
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
        ghost: true,
        drum_clash: &[((0, 2), (2, 2))],
        lead_alt: &[],
        classic: Some(&CLASSIC),
        // ビッグルームはオクターブと 5 度 (パワーコード風)
        lead_harm: Some(&[-7, -4, -5, -2, -3]),
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7、docs/genres/big-room.md の末尾の章)
        share: Some(&SHARE),
        tape: 0.2,
        last_note: (0.65, &[("vox", 0.5), ("lead", 0.3), ("snare", 0.2)]),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        // ビルドはスネアロールとライザーに場所を空ける (docs/genres.md 3.4。ドロップより薄く)
        build_arp: false,
        fall: true,
        bridge_arp: false,
        break_hat: false,
        build_lead: true,
        verse_tease: Tease::HalfTime,
        climax_shaker: false,
        intro_backbeat: true,
        lead_loops: false,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.5,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.6,
        rev_kick: 0.55,
        uplift: true,
        impact: (0.85, 0.8),
        downlift: false,
        chimes: (0.2, 0.3),
    },
    hooks: Hooks {
        tracks: None,
        rework: None,
        arranged: Some(arranged),
        mixed: Some(mixed),
        finish: Some(finish),
        verse: None,
        drop: Some(drop),
        build: None,
        instruments: Some(instruments),
        orch: Some(rave_orch),
    },
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.5),
            (("stab332", super::Block), 0.5),
        ],
        anticipate: 0.2,
        arp: &[(("up", 16), 0.4), (("oct", 16), 0.3), (("updown", 16), 0.3)],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 1.0,
    space: Some(&SPACE),
    // 構成の雛形 (docs/genres/big-room.md 4 章)
    form_templates: FORMS,
    // ビルドの最後の 1 拍〜1 小節の無音 (ユーザーの決定 2。表にある最後の 1 拍〜1 小節を無音にして 1 発の決め音)
    silence_max: 4,
    ..GenreDef::DEFAULT
};

/// 短調 (とフリギア) の進行
const MINOR_PROGS: &[(&str, &str)] = &[
    ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
    ("1 | 6 | 3 | 7", "1 | 6 | 3 7 | 1"),
    ("1 | 1 | 1 | 7", "1 | 1 | 6 7 | 1"),
    ("1 | 1 | 6 | 7", "1 | 1 | 6 7 | 1"),
];

/// ドロップの上物 (`Hooks::drop`): 型 1 は置かない。big room のドロップはピッチ付きキック + 長いサブ + 音数の少ないリードの
/// フックまで削る (docs/genres.md 3.4〜3.6)。編曲の既定が置いたパッドも外す (コード・アルペジオ・パッドで埋めない)。
/// 型 2 (エピック型) は全開のスーパーソーの和音: 和音・アルペジオを置き、パッドも残す (docs/genres/big-room.md 4 章)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, _cb: Option<u32>) {
    if s.tpl.is_some_and(|t| t.name.starts_with("メイン")) {
        b.put("chords", p.kit.chords, s.at, s.bars);
        b.put("arp", p.kit.arp, s.at, s.bars);
        return;
    }
    let t = b.tracks.iter_mut().find(|t| t.name == "pad").unwrap();
    t.clips.retain(|c| c.param.is_some() || c.at.bar != s.at);
}

/// 編曲の後 (`Hooks::arranged`): 雛形のブレイクダウンに和音 (回答ではキックを抜き、大きなスーパーソーの和音とパッドと主旋律)。
/// 1 小節に 1 つの全音符の和音 (トラック `chords`)。ブレイクのフィルタの LFO もここで掛かる
fn arranged(b: &mut Builder, p: &Plan) {
    for s in p
        .secs
        .iter()
        .filter(|s| s.part == Part::Break && s.tpl.is_some())
    {
        b.put("chords", "pad", s.at, s.bars);
    }
}

/// ギャップの後の仕上げ (`Hooks::mixed`): ドロップのモチーフ、ビルドの最後のクラップ、ドロップのライド
fn mixed(b: &mut Builder, p: &Plan) {
    drop_motif(b, p);
    long_build_vox(b, p);
    build_vox(b, p);
    build_clap(b, p);
    drop_ride(b, p);
    drop_clap(b, p);
}

/// クラップの強化 (型 1 のドロップ 2 の後半。回答では後半 16 小節にライド、強めたクラップ、高音のリードを足す): クラップの
/// 2・4 拍にスネアを重ねる (既存のビルドのスネアのトラック)。最後にギャップがあればその小節は置かない
fn drop_clap(b: &mut Builder, p: &Plan) {
    if !b.has("snare") {
        return;
    }
    for s in p.secs.iter().filter(|s| s.part == Part::Drop) {
        let Some((_, mid, _)) = crate::compose::form::half_of(p, s) else {
            continue;
        };
        let a = mid.max(s.at);
        let e = s.end() - matches!(s.var, Var::Gap(_)) as u32;
        if a < e {
            b.put("snare", "backbeat", a, e - a);
        }
    }
}

/// 16 小節のビルドの旋律 (vox) は後半 8 小節だけ (前半は共通のビルドと同じ「ロール無しの溜め」。スネアロール・ライザーも
/// 後半 8 小節から)。構成の雛形でブレイクダウンの後の 16 小節のビルドが 4 割になり、前半の静かな鍵盤のロールの上で vox の
/// ロングトーンが鍵盤と同じ大きさになった (共通の `lead_stands_out`。docs/genres/big-room.md 4.5)。spans は (頭, 後半の頭)
fn long_build_vox(b: &mut Builder, p: &Plan) {
    let spans: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Build && s.bars > 8)
        .map(|s| (s.at, s.end() - 8))
        .collect();
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "vox") else {
        return;
    };
    t.clips
        .retain(|c| c.param.is_some() || !spans.iter().any(|&(a, e)| (a..e).contains(&c.at.bar)));
    // ビルドの間は 2 dB 下げる (前半の鍵盤のロールが静かな分、セクション全体では vox が前に出る)。[推定] 量は検査の余裕から
    let v = t.volume;
    for &(a, h) in &spans {
        b.hold("vox", "volume", a, v * LONG_BUILD_VOX);
        if h + 8 <= p.bars {
            b.hold("vox", "volume", h + 8, v);
        }
    }
}

/// 16 小節のビルドの後半の vox の音量の倍率 (−2.3 dB。鍵盤の残響が元の値へ戻るようになった分、0.8 から下げた。`lead_stands_out`)
const LONG_BUILD_VOX: f32 = 0.77;

/// ビルドの旋律 (vox) のリバーブ: ビルドの間の大きさと、返りの量 (ビルドの頭 → 終わり)。[推定] 出典は「深いリバーブ (または
/// センドを徐々に増やす)」まで
const VOX_VERB: (f32, f32, f32) = (0.9, 0.3, 0.6);

/// ビルドの旋律の深いリバーブ (ユーザーの回答 6 通目の 5。docs/genres/big-room.md 3.4): ドロップの直前のビルドでは、vox のリバーブを
/// 大きいホールにして返りをビルドの間に徐々に増やし (空間が膨らむ)、ドロップの頭で残響を切って (大きさ 0 を半拍。`build_clap` と同じ)
/// 元の値に戻す (ドロップの 1 拍目で乾く)。ほかのセクションの vox は元のルームのまま。曲のリバーブを 7 本に保つため、モチーフの
/// 残響 (`stab_hall`) を足した曲ではスネアのリバーブを外した (`drop_motif`)。vox の既存のリバーブのオートメーションはこれで置き換える
fn build_vox(b: &mut Builder, p: &Plan) {
    let Some(ti) = b.tracks.iter().position(|t| t.name == "vox") else {
        return;
    };
    let Some(rv) = b.tracks[ti].fx.iter().find_map(|f| match f {
        FxSpec::Reverb(r) => Some(r.clone()),
        _ => None,
    }) else {
        return;
    };
    b.tracks[ti].clips.retain(|c| {
        !c.param
            .as_deref()
            .is_some_and(|x| x.starts_with("fx.reverb"))
    });
    let (size, from, to) = VOX_VERB;
    let (s0, m0) = (rv.size, rv.mix);
    for w in p.secs.windows(2) {
        let (bd, d) = (&w[0], &w[1]);
        if bd.part != Part::Build || d.part != Part::Drop {
            continue;
        }
        // vox の鳴る後半 8 小節 (16 小節のビルドは `long_build_vox` で前半を外す) で返りを増やす
        let a = bd.end() - bd.bars.min(8);
        b.hold("vox", "fx.reverb.size", a, size);
        b.ramp("vox", "fx.reverb.mix", a, bd.end() - a, from, to, false);
        // 最後の小節: ドロップの頭で残響を切って元の大きさへ (名前は gap_ で始める。小節単位のオートメーションで four_bar_grid の例外)
        let text = format!("0={size} 4={size} 4=0 4.5=0 4.5={s0}");
        let c = b.env(&format!("gap_vox_verb_{text}"), &text, false);
        b.auto("vox", &c, d.at - 1, "fx.reverb.size");
        b.hold("vox", "fx.reverb.mix", d.at, m0);
    }
}

/// ビルドの最後のリバーブの深いクラップの値 (大きさ・返り・プリディレイ ms)。[推定] 出典は「プリディレイ長め・リバーブ深め」まで
const CLAP_VERB: (f32, f32, f32) = (0.92, 0.55, 60.0);

/// ビルドの最後の 1 発 (docs/genres/big-room.md 2.4): ドロップの直前のビルドの最後の 1 拍 (ギャップがあればギャップの直前の
/// 1 拍) にクラップを 1 発、そのトラックのリバーブを深くして鳴らす。直接音はギャップの頭で止まり (ギャップの入力ゲインは
/// そのまま。無音は最長 2 拍のまま)、残響が無音の間に鳴る。ドロップの頭で残響を切り (ギャップと同じく大きさ 0 を半拍)、
/// 元の値に戻す。クラップはビルドで鳴っていないので、そのリバーブを借りる (曲のリバーブは 7 本まで。変わり目の FX の仕組みに
/// リバーブを深く掛けた 1 発は無い)。ギャップがその小節に付けた残響の長さのオートメーションは、これで置き換える
fn build_clap(b: &mut Builder, p: &Plan) {
    let Some(ti) = b.tracks.iter().position(|t| t.name == "clap") else {
        return;
    };
    let Some(rv) = b.tracks[ti].fx.iter().find_map(|f| match f {
        FxSpec::Reverb(r) => Some(r.clone()),
        _ => None,
    }) else {
        return;
    };
    let (size, mix, pre) = CLAP_VERB;
    let hit = b.notes("fill_verb_clap", "x:4@120");
    for w in p.secs.windows(2) {
        let (bd, d) = (&w[0], &w[1]);
        // ギャップの直前の 1 拍 (1 小節の無音なら前の小節の 4 拍目)
        let n = match bd.var {
            Var::Gap(n) => n as u32,
            _ => 0,
        };
        let beat = 4 * d.at - 1 - n;
        let (bar, at) = (beat / 4, (beat % 4) as f64);
        // ドロップの頭までの拍
        let off = ((d.at - bar) * 4) as f64;
        if bd.part != Part::Build || d.part != Part::Drop || p.kime == Some(bar) {
            continue;
        }
        // その小節でクラップが鳴っていれば置かない
        let clips = &b.clips;
        let busy = b.tracks[ti].clips.iter().any(|c| {
            let len = (clips[&c.clip].body_len() / 4.0).ceil().max(1.0) as u32;
            c.param.is_none() && c.at.bar <= bar && bar < c.at.bar + c.loops * len
        });
        if busy {
            continue;
        }
        b.tracks[ti].clips.retain(|c| {
            !(bar..d.at).contains(&c.at.bar)
                || !c
                    .param
                    .as_deref()
                    .is_some_and(|x| x.starts_with("fx.reverb"))
        });
        let (s0, m0, p0) = (rv.size, rv.mix, rv.predelay);
        for (param, text) in [
            (
                "fx.reverb.size",
                format!(
                    "0={s0} {at}={s0} {at}={size} {off}={size} {off}=0 {}=0 {}={s0}",
                    off + 0.5,
                    off + 0.5
                ),
            ),
            (
                "fx.reverb.mix",
                format!("0={m0} {at}={m0} {at}={mix} {off}={mix} {off}={m0}"),
            ),
            (
                "fx.reverb.predelay",
                format!(
                    "0={p0} {at}={p0} {at}={pre} {}={pre} {}={p0}",
                    off + 0.5,
                    off + 0.5
                ),
            ),
        ] {
            // 名前は gap_ で始める (ギャップのオートメーションと同じく小節単位。four_bar_grid の例外)
            let c = b.env(&format!("gap_verb_{param}_{text}"), &text, false);
            b.auto("clap", &c, bar, param);
        }
        b.place(
            "clap",
            Placement {
                clip: hit.clone(),
                at: Pos {
                    bar,
                    beat: at + 1.0,
                },
                loops: 1,
                transpose: 0,
                octave: 0,
                follow: Follow::None,
                param: None,
                ahead: 0.0,
            },
        );
    }
}

/// ドロップのライド (docs/genres/big-room.md 2.4・4 章): ドロップの行の後半 8 小節 (最後のドロップの行は後半。型 1 のドロップ 2 の
/// 「後半 16 小節でライド」) に、短い金属的なライドの 8 分 (裏を強く。共通の `ride_eighths`)。ドロップの最後にギャップがあれば
/// その小節は置かない
fn drop_ride(b: &mut Builder, p: &Plan) {
    let rows = crate::compose::form::drop_rows(p);
    let gap_end = |e: u32| {
        p.secs
            .iter()
            .any(|s| s.end() == e && matches!(s.var, Var::Gap(_))) as u32
    };
    let spans: Vec<(u32, u32)> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.2 - r.0 >= 16)
        .map(|(i, &(_, m, e))| {
            let a = if i + 1 == rows.len() { m } else { e - 8 };
            (a, e - a - gap_end(e))
        })
        .collect();
    if spans.is_empty() {
        return;
    }
    // [推定] 音量・減衰・明るさ (gabber のライドの 0.1・高域だけに倣う)
    b.track(
        "ride",
        drum(DrumKind::Ride, |d| {
            (d.kit, d.decay, d.tone) = (DrumKit::Bigroom, 0.45, 0.8);
        }),
        0.09,
        0.25,
        vec![fx!(Eq { hp: 2500.0 })],
        (Follow::None, 0),
    );
    for (a, n) in spans {
        b.put("ride", "ride_eighths", a, n);
    }
}

/// ドロップのモチーフの 1 小節 (16 分 16 個)。A は主音とオクターブだけ (同音連打とオクターブ跳躍。和音が動いても
/// 半音でぶつからない)。B (4 小節目) は `X` (短調系は 7 度、長調系は 5 度。どちらも曲の和音と半音でぶつからない) を通って
/// 後半を空ける (タメ)。docs/genres.md 3.6、docs/genres/big-room.md 1 章。
/// A の `Y` はフリギアの曲だけ ♭2 (`2`) にして「根音 → ♭2 → 根音」を繰り返す小節の頭の核にする (ユーザーの回答 6 通目の 4。
/// big-room.md 3.3)。ほかの旋法の曲は元の音 (A の組の 2 つ目) のまま
const MOTIF_A: &[(&str, &str)] = &[
    ("1:8 .:16 Y:8 .:16 1:8 8:8 .:8 1:8 .:8", "1"),
    ("1:8 .:16 Y:8 .:16 1:8 8:4 .:4", "8"),
    ("1:16 1:16 .:8 Y:8 .:16 1:8 .:16 1:8 8:8 .:8", "8"),
];
const MOTIF_B: &[&str] = &[
    "1:8 .:16 1:8 .:16 X:8 8:4 .:4",
    "8:8 .:16 X:8 .:16 1:4 .:4 .:8",
];

/// ドロップのモチーフ: 雛形の型 1 のドロップ 1 の行はまるごと (docs/genres/big-room.md 2.5)、ドロップ 2 の行は前半 (4 章。
/// 「前半はドロップ 1 と同じ」) で、主題 (`lead`・ハモリ・`lead2`・主旋律の層 `lead_*`) を外し、曲ごとに選んだ
/// 1 小節のモチーフを A A A B の 4 小節で繰り返す (トラック `stab_loop`、主題と同じ big room のリード。共通の旋律の検査の対象外)。
/// 主題がドロップで鳴るのはドロップ 2 の後半から。型 2 (エピック型) はモチーフを置かない。乱数は新しい系列 `big-room-motif`
fn drop_motif(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "big-room-motif");
    let ((a, y), bb) = (*rng.pick(MOTIF_A), *rng.pick(MOTIF_B));
    // 4 小節目に 1 音だけ通る音: 長調系は 5 度、フリギアは ♭2 (主音の半音上。ユーザーの回答 1。docs/genres/big-room.md 2.7)、
    // ほかの短調系は 7 度
    let x = match p.scale {
        Major | Lydian => "5",
        Phrygian => "2",
        _ => "7",
    };
    let a = a.replace('Y', if p.scale == Phrygian { "2" } else { y });
    // 半分の曲は 1 オクターブ上の主音から始める (割合は推測。型を選ぶ乱数とは別の系列)
    let a = if Rng::new(p.seed, "riff-start").chance(0.5) {
        a.replacen('1', "8", 1)
    } else {
        a
    };
    let text = format!("{a} | {a} | {a} | {}", bb.replace('X', x));
    // 型 1 のドロップ 1 の行はまるごと、最後のドロップ (ドロップ 2) の行は前半がモチーフ (docs/genres/big-room.md 2.5・4 章)
    let rows = crate::compose::form::drop_rows(p);
    let bare: Vec<(u32, u32)> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| motif_row(p, r.0))
        .map(|(i, &(a, m, e))| (a, if i + 1 == rows.len() { m } else { e }))
        .collect();
    if bare.is_empty() {
        return;
    }
    let motif = b.notes("br_motif", &text);
    for t in b.tracks.iter_mut().filter(|t| t.name.starts_with("lead")) {
        t.clips.retain(|c| {
            c.param.is_some() || !bare.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
    // まるごとモチーフにした 1 回目のドロップのすぐ後のビルドは、主旋律のロール (直前の主旋律を刻む) を外す
    // (直前の 8 小節に主旋律が無くなったので。ロールはスネアが受け持つ)
    let first = rows[0].2;
    if let Some(nx) = p
        .secs
        .iter()
        .find(|s| s.at == first && s.part == Part::Build)
        .filter(|_| bare[0] == (rows[0].0, first))
        .filter(|_| {
            !b.tracks.iter().filter(|t| t.name == "keys").any(|t| {
                t.clips
                    .iter()
                    .any(|c| c.param.is_none() && (first - 8..first).contains(&c.at.bar))
            })
        })
    {
        for t in b
            .tracks
            .iter_mut()
            .filter(|t| t.name.starts_with("lead") || t.name == "keys")
        {
            t.clips.retain(|c| {
                c.param.is_some()
                    || !stats::is_roll(&c.clip)
                    || !(nx.at..nx.end()).contains(&c.at.bar)
            });
        }
    }
    // 主題の芯の音色とチェーンを写す。リバーブは外す (曲のリバーブは 7 本まで。残響は下の `stab_hall` が受け持つ)
    let mut t = b.tracks.iter().find(|t| t.name == "lead").unwrap().clone();
    t.name = "stab_loop".into();
    t.clips.clear();
    t.fx.retain(|f| f.name() != "reverb");
    // 重ね (docs/genres/big-room.md 2.3): 中域の芯 (`stab_loop`) + 1 オクターブ上のノイズ混じりのリード (`stab_loop_up`) +
    // サブに被らない 1 オクターブ下の低中域 (`stab_loop_low`。サブは 200 Hz より下)。チェーンは芯と同じ (歪み・EQ・キックの
    // サイドチェイン・ディレイ)。低中域は EQ を 100 Hz〜1.5 kHz に替える
    let mut up = t.clone();
    (up.name, up.inst, up.volume) = ("stab_loop_up".into(), motif_up(), t.volume * UP_GAIN);
    let mut low = t.clone();
    (low.name, low.volume) = ("stab_loop_low".into(), t.volume * LOW_GAIN);
    for f in &mut low.fx {
        if matches!(f, FxSpec::Eq(_)) {
            *f = fx!(Eq {
                hp: 100.0,
                lp: 1500.0
            });
        }
    }
    // 空間の壁: 芯の写しを残響だけ (dry 0) の大きいホールに通し、残響の後ろでキックで強くダッキングする (パッドと同じ並び。
    // 残響が拍ごとに引いて戻り、音と音の隙間を埋める)。曲のリバーブを 7 本に保つため、スネアのリバーブを外す ([`build_vox`])
    let src = if b.has("kick_sc") { "kick_sc" } else { "kick" };
    let mut hall = t.clone();
    (hall.name, hall.volume) = ("stab_hall".into(), t.volume * HALL_GAIN);
    hall.fx = vec![
        fx!(Eq { hp: 300.0 }),
        fx!(Reverb {
            size: 0.92,
            damp: 0.45,
            mix: 1.0,
            dry: 0.0,
            // 残響の左右の広さを抑える (モノラル化で 1.5 dB 以内。主題にも付けると 1.0 で 1.7 dB 落ちた)
            width: 0.5,
            predelay: 20.0,
            lowcut: 300.0,
            highcut: 9000.0
        }),
        duck(src, HALL_DUCK, 0.7),
    ];
    if let Some(v) = b.tracks.iter_mut().find(|t| t.name == "snare") {
        v.fx.retain(|f| !matches!(f, FxSpec::Reverb(_)));
        v.clips.retain(|c| {
            !c.param
                .as_deref()
                .is_some_and(|x| x.starts_with("fx.reverb"))
        });
    }
    b.tracks.extend([t, up, low, hall]);
    // ドロップの主題 (最後のドロップ・後半 8 小節) にも同じ重ねと残響を付ける (ドロップのリードの音作りを揃える)。
    // ハモリ・下支え・分散和音は写さない。主題に 1 オクターブ上の層 (`lead_oct`) があれば上は写さない
    let theme: Vec<Placement> = b
        .tracks
        .iter()
        .find(|t| t.name == "lead")
        .unwrap()
        .clips
        .iter()
        .filter(|c| {
            c.param.is_none()
                && !(stats::is_harm(&c.clip)
                    || stats::is_under(&c.clip)
                    || stats::is_spread(&c.clip))
                && p.secs
                    .iter()
                    .any(|s| s.part == Part::Drop && (s.at..s.end()).contains(&c.at.bar))
        })
        .cloned()
        .collect();
    let oct_layer = b.has("lead_oct");
    for (name, oct) in [("stab_loop_up", 1), ("stab_loop_low", -1), ("stab_hall", 0)] {
        if name == "stab_loop_up" && oct_layer {
            continue;
        }
        for c in &theme {
            b.place(
                name,
                Placement {
                    octave: c.octave + oct,
                    ..c.clone()
                },
            );
        }
    }
    for (name, oct) in [
        ("stab_loop", 0),
        ("stab_loop_up", 1),
        ("stab_loop_low", -1),
        ("stab_hall", 0),
    ] {
        for &(a, e) in &bare {
            b.place(
                name,
                Placement {
                    clip: motif.clone(),
                    at: Pos::bar(a),
                    loops: (e - a) / 4,
                    transpose: 0,
                    octave: p.lead_oct + oct,
                    follow: Follow::None,
                    param: None,
                    ahead: 0.0,
                },
            );
        }
    }
}

/// モチーフの重ねの音量 (芯に対する倍率)。[推定] 芯を主役に保つ値 (lead_layers の 1 オクターブ上 −10 dB・5 度 −9 dB に倣う)
const UP_GAIN: f32 = 0.35;
const LOW_GAIN: f32 = 0.45;
/// 空間の壁 (残響だけ) の音量と、キックでのダッキングの深さ。[推定]
const HALL_GAIN: f32 = 0.8;
const HALL_DUCK: f32 = 0.9;

/// モチーフの 1 オクターブ上: デチューンしたノコギリにノイズを混ぜる (持続中も残るノイズ `noise_floor`)
fn motif_up() -> Instrument {
    synth(Some(Preset::Supersaw), |s| {
        (s.unison, s.detune, s.voices) = (5, 0.2, 4);
        adsr(s, 0.002, 0.15, 0.6, 0.15);
        s.filter.cutoff = 7000.0;
        (s.noise, s.noise_decay, s.noise_floor) = (0.25, 0.05, 0.5);
    })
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
    crate::compose::parts::orch_chop::vary(s, p, ORCH_CHOP);
    crate::compose::parts::timpani::add(s, ORCH_TIMP);
    crate::compose::parts::orch_chop::choke(s);
}

/// オケヒに重ねるティンパニの音量 (docs/sound_design.md「オケヒのティンパニ」)
const ORCH_TIMP: f32 = 0.45;

/// 変わり目の合いの手のオケヒのうち、刻めるもの (`parts::orch_chop`) を刻む割合
const ORCH_CHOP: f64 = 0.6;

/// 音色の型 (`SoundDef::classic`)
const CLASSIC: ClassicSound = ClassicSound {
    // ドロップは big room のリードが主 (FM ブラスは時々)
    lead: &[Lead::Bigroom, Lead::Bigroom, Lead::Bigroom, Lead::FmBrass],
    bass: &[Bass::Growl, Bass::Reese, Bass::SawDrive],
    acid_alt: Bass::SawPluck,
    chords: &[Chords::Pluck, Chords::BigroomPluck, Chords::BigroomPluck],
    chords_by_lead: &[],
    arp: &[Arp::EdmPluck, Arp::EdmPluck],
    motion: &[Motion::Chorus, Motion::Flanger, Motion::Phaser],
    hall: &[0.78, 0.85, 0.92],
    pad: &[Preset::DarkPad, Preset::GlassPad],
    pad2: 0.75,
    sub: true,
    bright_bass: false,
    pump: 0.7,
    open_lead: false,
    lead2: (Voice::Fn(lead2), 0.07),
    keys: (Voice::Fn(keys), 0.3),
    vox: (Voice::Fn(vox), 0.14),
};

/// オクターブ上のレイヤー: 細いパルス
fn lead2() -> Instrument {
    synth(None, |s| {
        (s.osc, s.duty, s.voices) = (Wave::Pulse, 0.3, 4);
        adsr(s, 0.005, 0.2, 0.5, 0.2);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 5000.0);
        vibrato(s, 5.5, 0.25, 0.1);
    })
}

/// 鍵盤: ベル
fn keys() -> Instrument {
    synth(Some(Preset::FmBell), |s| {
        s.filter.cutoff = BELL_LP;
        adsr(s, 0.001, 1.0, 0.1, 0.6);
        (s.voices, s.fm_index) = (6, 1.0);
    })
}

/// ロングトーン: FM のガラス
fn vox() -> Instrument {
    synth(Some(Preset::GlassPad), |s| {
        adsr(s, 0.04, 0.8, 0.7, 0.4);
        s.voices = 4;
    })
}

/// ビルドなどのロングトーン (`vox`) の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/big-room.md「vox と lead2」)
const VOXES: &[crate::compose::sound::Alt] = &[
    (Preset::GlassPad, 0.6, 0.14, |s| {
        if let Instrument::Synth(x) = vox() {
            *s = x;
        }
    }),
    (Preset::ChoirPad, 0.2, 0.196, |s| {
        adsr(s, 0.04, 0.8, 0.7, 0.4);
        s.voices = 4;
        (s.filter.cutoff, s.osc2_level) = (900.0, 0.2);
    }),
    (Preset::StringPad, 0.2, 0.222, |s| {
        adsr(s, 0.04, 0.8, 0.7, 0.4);
        s.voices = 4;
        s.filter.cutoff = 2200.0;
    }),
];

/// オクターブ上の重ね (`lead2`) の候補 (並びは [`VOXES`] と同じ)
const LEAD2S: &[crate::compose::sound::Alt] = &[
    (Preset::Supersaw, 0.6, 0.07, |s| {
        // 定番はプリセットの無いパルス波なので、全体を上書きする (表のプリセットは使われない)
        if let Instrument::Synth(x) = lead2() {
            *s = x;
        }
    }),
    (Preset::Pluck, 0.4, 0.18, |s| {
        (s.decay, s.sustain, s.release, s.voices) = (0.5, 0.25, 0.2, 4);
        (s.filter.cutoff, s.filter.env) = (1800.0, 1.8);
    }),
];

/// 楽器系の音源 (`Hooks::instruments`)
/// (ドロップのコードに重ねていたパワーコードのスタブは、ドロップにコードを置かなくなったのでやめた)
fn instruments(b: &mut Builder, p: &Plan, rng: &mut Rng) {
    for (track, xs) in [("vox", VOXES), ("lead2", LEAD2S)] {
        let (inst, vol) = crate::compose::sound::pick_alt(p, track, xs);
        swap_inst(b, track, inst, vol);
    }
    // ブレイクの主題をピアノで (明るめ、減衰は短め。big room のブレイクの定番なので 7 割)
    if rng.chance(0.7) {
        let inst = synth(Some(Preset::GrandPiano), |s| {
            adsr(s, 0.001, 3.0, 0.0, 0.45);
            s.voices = 8;
        });
        // ベルより K 特性で小さいので +1.6 dB (ヴァース・ブレイクで主役とパッドの差を保つ。balance_report)
        swap_inst(b, "keys", inst, 0.36);
        // そのうち 7 割は物理モデルのピアノ (割合は推測。docs/physical_piano.md 1.2)
        crate::compose::parts::piano::swap(b, p, "keys", 0.7, 1.11);
    }
}

pub static EDM: Style = Style {
    cells: &[
        "x--x-x-x--x-x---",
        "x-xx-x--x-x-x---",
        "xx-x--x-x---x---",
        "xx-x-x-xx--x----",
        "x--x-x-x-x--x---",
        "x-xx-x--x---x-x-",
    ],
    tails: &["x--x--x-x-------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 7,
    lo: -3,
    hi: 6,
    p_app: 0.1,
    p_skip: 0.25,
    p_repeat: 0.2,
    max_run: 3,
    mutate: 0.4,
    bars: 1,
    pickup: 0.45,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.4), (3, 0.15), (4, 0.3), (6, 0.15)],
    pickup_mid: 0.4,
    contours: &[Contour::Wave, Contour::Arch, Contour::Descend],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Fake, Hook, Same, Hook, Fake, Tail],
        &[Same, Hook, Hook, Contrast, Same, Hook, Hook, Tail],
        &[Same, Hook, Same, Hook, Fake, Hook, Hook, Tail],
    ],
    // フック: 同音連打とオクターブ跳躍を主に (docs/genres.md 3.6。2026-12-14 に Repeat 0.3・Arp 0.2・p_oct 0.15 から強めた)
    figures: &[
        (Figure::Repeat, 0.4),
        (Figure::Line, 0.35),
        (Figure::Arp, 0.25),
    ],
    p_oct: 0.25,
    leap_long: 0.0,
    step: 0.5,
    motions: &[
        (melody::Motion::Chord, 0.3),
        (melody::Motion::Penta, 0.35),
        (melody::Motion::Common, 0.2),
        (melody::Motion::Tension, 0.15),
    ],
    motion: melody::Motion::Chord,
};

/// 残響の共有で自前に残すもの: ビルドの最後のクラップ ([`build_clap`]) とビルドの旋律 ([`build_vox`]) のリバーブ。大きさ・返り・
/// プリディレイをその 1 か所だけ大きく動かすので、バスに移すと部屋を使うほかのトラックの残響まで動く。`stab_hall` (dry 0) は共通の決まりで残る
/// `scale` は前のトラックのリバーブと残響の大きさを揃える倍率 (クラップ・スネアのような短い打音と、速いテンポのリード・鍵盤は、同じ量だと共有の方が 2〜5 dB 大きい)
const SHARE: crate::compose::sound::space::ShareDef = crate::compose::sound::space::ShareDef {
    scale: &[("snare", 0.72, 1.0), ("chords", 1.0, 1.45)],
    own: &[("clap", "reverb"), ("vox", "reverb")],
    // 残響ごと沈むパッドも共有に (返りのダッキング)
    pump: 1.6,
    ..crate::compose::sound::space::ShareDef::STD
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 10 章)。型の表は 多めの土台 (`SPACE_BUSY`)
/// 雛形 (ビルド → ドロップが 2 回) で空いている境界が減ったので、ブレイク・イントロの境界は 0.15 → 0.05 (FX なしの境界を 10〜20 % に)
const SPACE: SpaceDef = SpaceDef {
    at: &[
        (Part::Intro, 0.05),
        (Part::Verse, 0.15),
        (Part::Outro, 0.15),
        (Part::Build, 0.15),
        (Part::Break, 0.05),
    ],
    ..SPACE_BUSY
};

use crate::compose::form::{FormSec, FormTemplate, Half};

const S: FormSec = FormSec::DEFAULT;

/// 型 1 のドロップの呼び名 ([`drop_motif`] がモチーフの行を読む)
const DROP1: &str = "ドロップ 1 (ミニマル・巨大キック)";
const DROP2: &str = "ドロップ 2 (フル・エナジー)";

/// ビルドの最後の 1 拍〜1 小節の無音 (拍と重み。回答では 1 小節 (または 2〜4 拍)。重みは憶測)
const STOP: &[(u8, f64)] = &[(4, 0.5), (2, 0.3), (1, 0.2)];

/// 構成の雛形 (構成の回答 6 回目「1. Big Room」の表。docs/genres/big-room.md 4 章)。型 1・型 2 の割合 (約 90 / 10 %)。
/// ビルド 2 の「4 小節 (2 割)」(型 2) は表どおり 4 小節も (段 C の 4 小節の行)。イントロ・ブレイク・アウトロの中身は今のまま
/// (`plays` を書かない)。型 1 のドロップ 1 はモチーフだけ、ドロップ 2 は前半がモチーフ・後半が主題 + ライド + スネアの重ね
/// ([`drop_motif`]・[`drop_ride`]・[`drop_clap`])。型 2 のドロップはコード・アルペジオ・主題の全開 ([`drop`])
const FORMS: &[FormTemplate] = &[
    // 型 1: 王道フェスティバル・ドロップ型 (約 90 %)
    FormTemplate {
        weight: 0.9,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ・ビート",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (3, 3),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイクダウン (アンセム)",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (2, 3),
                ..S
            },
            // 最後の 1 拍〜1 小節を無音にして決めの 1 発 (必須の扱いなので確率 1)
            FormSec {
                part: Part::Build,
                name: "ビルドアップ",
                bars: &[(8, 0.6), (16, 0.4)],
                energy: (4, 4),
                gap: 1.0,
                gap_beats: STOP,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: DROP1,
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイクダウン 2",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルドアップ 2",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (4, 4),
                gap: 1.0,
                gap_beats: STOP,
                ..S
            },
            // 前半はドロップ 1 と同じ (モチーフ)、後半でライド・クラップの強化・高域のリード (主題と 1 オクターブ上の重ね)
            FormSec {
                part: Part::Drop,
                name: DROP2,
                bars: &[(32, 0.6), (16, 0.4)],
                energy: (5, 5),
                half: Some(Half { plays: None }),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                ..S
            },
        ],
    },
    // 型 2: ビッグルーム・トランス / エピック型 (約 10 %)。ドロップで音数を減らさない
    FormTemplate {
        weight: 0.1,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイクダウン",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (2, 2),
                ..S
            },
            // 無音は書かれていない (確率は以前の `FormDef::gap` の 0.65)
            FormSec {
                part: Part::Build,
                name: "ビルドアップ",
                bars: &[(8, 0.8), (16, 0.2)],
                energy: (4, 4),
                gap: 0.65,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・ドロップ 1",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイクダウン 2",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (2, 2),
                ..S
            },
            // スネアロール + 無音 1 小節
            FormSec {
                part: Part::Build,
                name: "ビルドアップ 2",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (4, 4),
                gap: 1.0,
                gap_beats: &[(4, 1.0)],
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・ドロップ 2",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                ..S
            },
        ],
    },
];

/// 型 1 (モチーフで押すドロップ) の行か
fn motif_row(p: &Plan, at: u32) -> bool {
    p.secs
        .iter()
        .find(|s| s.at == at)
        .and_then(|s| s.tpl)
        .is_some_and(|t| [DROP1, DROP2].contains(&t.name))
}
