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
use crate::score::Scale::{self, *};
use crate::score::Score;
use crate::score::{Follow, Instrument, Placement, Pos};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::Preset;
use crate::synth::{FilterMode, Wave};

pub(super) const DEF: GenreDef = GenreDef {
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
    // ドロップを削った分 (コード・パッド・アルペジオ) の平均 −0.35 dB を戻す
    master_volume: 1.2,
    // 祝祭・電気
    themes: &[
        ("festival", 3.0),
        ("cyber", 1.5),
        ("action", 1.5),
        ("space", 1.0),
    ],
    feel_energy: 0.5,
    theme: crate::compose::melody::ThemeDef {
        style: &EDM,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.8,
        },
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
            fake: 0.2,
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
        inversion: Some(Inversion {
            p: 0.25,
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
        arranged: None,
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
    ..GenreDef::DEFAULT
};

/// 短調 (とフリギア) の進行
const MINOR_PROGS: &[(&str, &str)] = &[
    ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
    ("1 | 6 | 3 | 7", "1 | 6 | 3 7 | 1"),
    ("1 | 1 | 1 | 7", "1 | 1 | 6 7 | 1"),
    ("1 | 1 | 6 | 7", "1 | 1 | 6 7 | 1"),
];

/// ドロップの上物 (`Hooks::drop`): 置かない。big room のドロップはピッチ付きキック + 長いサブ + 音数の少ないリードの
/// フックまで削る (docs/genres.md 3.4〜3.6)。編曲の既定が置いたパッドも外す (コード・アルペジオ・パッドで埋めない)
fn drop(b: &mut Builder, _p: &Plan, s: &Sec, _cb: Option<u32>) {
    let t = b.tracks.iter_mut().find(|t| t.name == "pad").unwrap();
    t.clips.retain(|c| c.param.is_some() || c.at.bar != s.at);
}

/// ギャップの後の仕上げ (`Hooks::mixed`): ドロップのモチーフ、ビルドの最後のクラップ、ドロップのライド
fn mixed(b: &mut Builder, p: &Plan) {
    drop_motif(b, p);
    build_vox(b, p);
    build_clap(b, p);
    drop_ride(b, p);
}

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
        b.hold("vox", "fx.reverb.size", bd.at, size);
        b.ramp("vox", "fx.reverb.mix", bd.at, bd.bars, from, to, false);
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
        let bar = d.at - 1;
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
        let at = match bd.var {
            Var::Gap(n) => 3.0 - n as f64,
            _ => 3.0,
        };
        b.tracks[ti].clips.retain(|c| {
            c.at.bar != bar
                || !c
                    .param
                    .as_deref()
                    .is_some_and(|x| x.starts_with("fx.reverb"))
        });
        let (s0, m0, p0) = (rv.size, rv.mix, rv.predelay);
        for (param, text) in [
            (
                "fx.reverb.size",
                format!("0={s0} {at}={s0} {at}={size} 4={size} 4=0 4.5=0 4.5={s0}"),
            ),
            (
                "fx.reverb.mix",
                format!("0={m0} {at}={m0} {at}={mix} 4={mix} 4={m0}"),
            ),
            (
                "fx.reverb.predelay",
                format!("0={p0} {at}={p0} {at}={pre} 4.5={pre} 4.5={p0}"),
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

/// ドロップのライド (docs/genres/big-room.md 2.4): フェイクを除く 16 小節以上のドロップの後半 8 小節に、短い金属的なライドの
/// 8 分 (裏を強く。共通の `ride_eighths`)。ドロップの最後にギャップがあればその小節は置かない
fn drop_ride(b: &mut Builder, p: &Plan) {
    let spans: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop && s.var != Var::Fake && s.bars >= 16)
        .map(|s| (s.end() - 8, 8 - matches!(s.var, Var::Gap(_)) as u32))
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

/// ドロップのモチーフ: 最後でなく、すぐ後にドロップが続かないドロップ (フェイクを除く) の前半 8 小節 (1 回目のドロップは
/// まるごと。docs/genres/big-room.md 2.5) は、主題 (`lead`・ハモリ・`lead2`・主旋律の層 `lead_*`) を外し、曲ごとに選んだ
/// 1 小節のモチーフを A A A B の 4 小節で繰り返す (トラック `stab_loop`、主題と同じ big room のリード。共通の旋律の検査の対象外)。
/// 2 回目以降の最後でないドロップは主題が後半 8 小節から、最後のドロップ (とダブルドロップ) は頭から主題。乱数は新しい系列 `big-room-motif`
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
    let text = format!("{a} | {a} | {a} | {}", bb.replace('X', x));
    let drops: Vec<&Sec> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop && s.var != crate::compose::form::Var::Fake)
        .collect();
    let bare: Vec<(u32, u32)> = drops
        .windows(2)
        .filter(|w| w[0].end() != w[1].at)
        .map(|w| {
            // 1 回目のドロップはまるごとモチーフ (主題を初めてドロップのリードで鳴らすのは 2 回目のドロップか最後のドロップ)
            let n = if w[0].at == drops[0].at {
                w[0].bars
            } else {
                w[0].bars.min(8)
            };
            (w[0].at, w[0].at + n)
        })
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
    if let Some(nx) = p
        .secs
        .iter()
        .find(|s| s.at == drops[0].end() && s.part == Part::Build)
        .filter(|_| bare[0].0 == drops[0].at)
        .filter(|_| {
            !b.tracks.iter().filter(|t| t.name == "keys").any(|t| {
                t.clips.iter().any(|c| {
                    c.param.is_none() && (drops[0].end() - 8..drops[0].end()).contains(&c.at.bar)
                })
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
                && p.secs.iter().any(|s| {
                    s.part == Part::Drop
                        && s.var != Var::Fake
                        && (s.at..s.end()).contains(&c.at.bar)
                })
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
fn finish(s: &mut Score, _: &Plan) {
    if let Some(t) = s.tracks.iter_mut().find(|t| t.name == "sub") {
        t.volume *= SUB_GAIN;
    }
}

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

/// 楽器系の音源 (`Hooks::instruments`)
/// (ドロップのコードに重ねていたパワーコードのスタブは、ドロップにコードを置かなくなったのでやめた)
fn instruments(b: &mut Builder, _p: &Plan, rng: &mut Rng) {
    // ブレイクの主題をピアノで (明るめ、減衰は短め。big room のブレイクの定番なので 7 割)
    if rng.chance(0.7) {
        let inst = synth(Some(Preset::GrandPiano), |s| {
            adsr(s, 0.001, 3.0, 0.0, 0.45);
            s.voices = 8;
        });
        // ベルより K 特性で小さいので +1.6 dB (ヴァース・ブレイクで主役とパッドの差を保つ。balance_report)
        swap_inst(b, "keys", inst, 0.36);
    }
}

pub(crate) static EDM: Style = Style {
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

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 10 章)。型の表は 多めの土台 (`SPACE_BUSY`)
const SPACE: SpaceDef = SpaceDef {
    at: &[
        (Part::Intro, 0.15),
        (Part::Verse, 0.15),
        (Part::Outro, 0.15),
        (Part::Build, 0.15),
        (Part::Break, 0.15),
    ],
    ..SPACE_BUSY
};
