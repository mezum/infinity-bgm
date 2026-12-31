//! ジャンル euphoric (ユーフォリック・ハードスタイル) の値 (登録簿の項目。docs/plugins.md 3.4)
//!
//! 150 BPM 前後。主役はキック: キット `hard` (大きく掃引して長い音程の尾を残す、強く歪ませたキック) を主音に合わせ、
//! トラックでハードクリップ (`hardclip`、非対称) と中域の持ち上げを掛ける ([`mixed`])。ベースはキックの後の拍の裏を
//! 膨らんで切れるリバースベース (`bass_rev*`) で、ミッドイントロ (ヴァース) などだけ。ドロップはベースを抜き、尾を伸ばした
//! キックだけで低域を埋める ([`finish`]・[`drop_decay`]。docs/genres/euphoric.md 11 章)。構成は雛形 ([`FORMS`]): ヴァースを「キックとリバースベースの
//! ミッドイントロ」、ブレイクを静かな主題、1 回目のドロップを旋律の無いアンチクライマックス、2 回目を supersaw の主題とコードの「クライマックス」にする。
//! クライマックスは 4 小節ごとに 2 小節目の終わりを 3 連の 8 分、4 小節目の終わりを 8 分のキックのフィルにする ([`rework`])。
//! 最後の山のドロップは全トラックを 8 分 3 連の格子に乗せる (`climax_grid`、grid.rs)

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef,
};
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::sound::lead_layers::{Core, Layer, Table};
use crate::compose::sound::{adsr, duck, fx, rave_orch, sidechain, synth};
use crate::compose::transition::{SPACE_BUSY, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Instrument;
use crate::score::Scale::{self, *};
use crate::score::{Draft, Follow};
use crate::synth::{DrumKind, DrumKit, Preset, SynthParams};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("euphoric"),
    label: "Euphoric Hardstyle",
    blurb: "旋律的なハードスタイル (147〜153 BPM)\n・ドロップは歪んだキックの長い尾だけで低域を埋め、尾がコードをなぞる\n・スーパーソーの壮大なリード\n・ブレイクの旋律を、ドロップでキックと重ねる",
    aliases: &[],
    genre: Some(Genre::Euphoric),
    group: super::Group::Hardcore,
    seed_salt: 13,
    // 150〜160 が定番 (docs/new_genres.md「hardstyle」)。配信向けに低い側。
    // ユーロビート・チップチューンと重なり、サイケデリックトランス (〜145) とは OVERLAP_STEP 以内で拍を重ねる繋ぎができる
    bpm: (147.0, 153.0),
    family: Family::Dance,
    // ユーフォリックな短調が主
    scales: &[(Scale::Minor, 0.75), (Scale::Major, 0.25)],
    mood_scales: &[Major, Mixolydian, Dorian, Minor, Phrygian],
    // 0.92 → 0.97: キックの尾をコードの根音に合わせたら peak が天井 (-1 dBFS) に届かない曲があった (docs/genres/euphoric.md 10.3)。
    // 0.97 → 1.0: ビルドのリバースベースを抜き、アンチクライマックスのパッドをドローンにしたら同じく届かない曲があった (12.6)
    master_volume: 1.0,
    // 祝祭・幻想・活劇
    themes: &[
        ("festival", 2.5),
        ("fantasy", 2.0),
        ("action", 2.0),
        ("space", 1.0),
    ],
    feel_energy: 0.6,
    theme: crate::compose::melody::ThemeDef {
        // 半分ほどの曲は休符のあとから入る (docs/melody.md 6.23)
        rest_in: 0.7,
        style: &HARD,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.4,
        line: crate::compose::melody::Line {
            arc: 0.9,
            gap_fill: 0.9,
        },
        stair: 0.85,
        climaxes: &[(0.5, 0.85), (0.5, 0.85), (0.25, 0.5)],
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
        // 2 小節の区切りの息継ぎの置き方 (docs/melody.md 6.29)
        breath: crate::compose::melody::Breath::MIX,
        // キックのフィル ([`rework`]) と同じ刻みで入る
        last_beat: [&[4, 4, 4], &[6, 6]],
        // 区切りの前と最後のサビの山で、高い方へ広げる (docs/melody.md 6.30。割合は推測)
        lift_edge: 0.6,
        lift_peak: 0.9,
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::DropBreak,
        intro: (0.2, 0.5, 0.3),
        gap: 0.4,
        // クライマックスの前の溜めはキックのロールが定番
        gap_fills: &[
            (GapFill::Kick, 0.5),
            (GapFill::Snare, 0.3),
            (GapFill::Swell, 0.2),
        ],
        long_swell: false,
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.4),
                (Arc::Three, 0.15),
                (Arc::Early, 0.1),
                (Arc::Rising, 0.1),
                (Arc::Epic, 0.25),
            ],
            verse16: 0.6,
            build16: 0.4,
            fake: 0.0,
            double: 0.3,
            // クライマックスの後にキックとリバースベースだけのミッドイントロへ戻る
            tail_verse: 0.2,
            outro16: 0.5,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            // 静かな主題のブレイク (16 / 32 小節) が主
            valleys: &[
                (Valley::Br16, 0.5),
                // ブレイクは最大 16 小節 (32 小節は長く感じる)
                (Valley::Br16, 0.25),
                (Valley::Br8, 0.1),
                (Valley::Groove8, 0.15),
            ],
        }),
        // キックから入る型が主 (DJ がキックで合わせる)
        intros: &[
            (IntroKind::DrumsFirst, 0.5),
            (IntroKind::Standard, 0.3),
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
        // リバースベース: 拍の裏で膨らんで次のキックの前で切れる (3/16)・2 音・オクターブ交互
        bass: &["bass_rev", "bass_rev", "bass_rev2", "bass_rev_oct"],
        sparse: &["bass_rev", "bass_rev_oct"],
        dense: ("bass_rev2", "bass_rev"),
        fill: 0.3,
        accent_scale: 0.8,
        // 区切りのフィル: 推測: タムは使わない (キックの連打がフィルを兼ねる)
        fills: &[
            ("fill", 0.5),
            ("fill_cut", 0.5),
            ("fill_1", 0.5),
            ("fill_2", 0.2),
            ("fill_332", 0.3),
        ],
        accents: &[("stop", 0.4), ("8th", 0.3), ("332", 0.3)],
        drums: Some([HAT16, HAT8, CLAP, OFF, &["perc_tribal", "perc_tribal2"]]),
        setup_bass: "bass_rev",
        // supersaw の白玉の再打 / 裏のスタブ
        chords: &["hs_chord", "hs_chord_off"],
        arp: &["arp_updown", "arp_up"],
        perc: &["perc_tribal"],
        intro_bass: &[("bass_rev", 0.6), ("bass_rev_oct", 0.4)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.5), ("slow", 0.35), ("push", 0.15)],
        colors: &[
            ("borrowed bVI-bVII", 0.5),
            ("secondary dominant", 0.2),
            ("dorian IV", 0.3),
        ],
        dim: 0.05,
        sus: 0.4,
        builds: &[
            ("rising", 0.2),
            ("drop loop", 0.2),
            ("tonic pedal", 0.15),
            ("hold", 0.15),
            ("short loop", 0.1),
            ("accel", 0.1),
            ("subdominant hold", 0.1),
        ],
        inversion: None,
        hook_colors: 0.3,
        lift: Lift::Chance(0.2),
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.15,
        diatonic: false,
        iv_over_v: false,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        // ユーフォリックな短調の循環 (VI・VII から主和音へ)
        minor: &[
            ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
            ("6 | 7 | 1 | 1", "6 | 7 | 5(maj) | 1"),
            ("1 | 7 | 6 | 7", "1 | 7 | 6 5(maj) | 1"),
            ("4 | 6 | 7 | 1", "4 | 6 | 7 5(maj) | 1"),
            ("1 | 3 | 7 | 6", "4 | 6 | 7 | 1"),
        ],
        major: &[
            ("6 | 4 | 1 | 5", "6 | 4 | 5 | 1"),
            ("1 | 5 | 6 | 4", "1 | 5 | 4 5 | 1"),
            ("4 | 5 | 6 | 1", "4 | 5 | 4 5 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Hard,
        // 定番 (hard) のほかは、今あるキットの一部の部品に替える (docs/genres/euphoric.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::House, 1.03)),
                    None,
                    Some((DrumKit::House, 1.07)),
                    Some((DrumKit::House, 1.06)),
                ],
            ),
        ],
        // キックの尾を曲の主音に (キットの終点 50 Hz ≒ MIDI 31.35 から最短で)
        kick_tune: KickTune::Root(KIT_END),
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
                tune: Some(2.0),
                decay: Some(0.4),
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
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser), Mo::Off],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Warm],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm],
        },
        lead_layers: Some(&LAYERS),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            // キックとベースが全体のエネルギーのほとんどを占めるので、ハットを大きめ・明るめにして高域
            // (マスターの 4〜22 kHz。`master_highs`) を保つ
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.7,
            hat_vol: 0.17,
            hat_lp: 0.0,
            ohat_vol: 0.18,
            notch: false,
        },
        swing: None,
        // キックの無いブレイクはポンプさせない (静かな主題)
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
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)
        share: Some(&crate::compose::sound::space::ShareDef {
            // パッドは残響ごとキックで沈むので自前 (ユーザーの決定 2026-12-24: ジャンル特有の残響は自前にする)
            own: &[("pad", "reverb")],
            // 残響の比を共有の前に揃える (ユーザーの決定 2026-12-24。docs/node_graph.md 段 7)
            scale: &[("lead", 0.81, 1.0), ("vox", 0.86, 1.0)],
            ..crate::compose::sound::space::ShareDef::STD
        }),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: true,
        fall: true,
        bridge_arp: false,
        break_hat: false,
        build_lead: true,
        verse_tease: Tease::None,
        climax_shaker: false,
        intro_backbeat: true,
        lead_loops: false,
        // 最後の山のドロップ (クライマックス) は全パートが 3 連のノリ
        climax_grid: crate::compose::grid::Grid::Triplet,
    },
    transition: TransitionDef {
        orch_fill: 0.3,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.6,
        rev_kick: 0.5,
        uplift: true,
        impact: (0.8, 0.6),
        downlift: false,
        chimes: (0.1, 0.2),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: Some(rework),
        arranged: None,
        mixed: Some(mixed),
        finish: Some(finish),
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        instruments: None,
        orch: Some(rave_orch),
    },
    backing: Some(&super::BackingDef {
        kime: 0.2,
        arp: &[
            (("updown", 16), 0.4),
            (("up", 16), 0.3),
            (("three", 16), 0.3),
        ],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 0.5,
    space: Some(&SPACE),
    // 構成の雛形 (構成の回答 3 回目「3. Euphoric Hardstyle」の表。docs/genres/euphoric.md 14・16 章)。ドロップ 1 がクライマックスの型 0.67・
    // アンチクライマックスの型 0.33 (ユーザーの決定 2026-12-19)。
    // セットアップは 8 小節のドラムのまま (4 つ打ち)。無音は 2 拍まで (表の 1〜2 小節のキック抜きは全体の無音ではないと読んだ)
    form_templates: FORMS,
    ..GenreDef::DEFAULT
};

/// `{type: hardclip, …}` (段 2 のエフェクトプラグイン)。キックの強い歪みだけ 4 倍のオーバーサンプリング (`hardclip_os`)。
/// スクリーチ・主旋律の歪みは付けても外しても折り返しが変わらなかったので付けない (docs/sound_baseline.md「発振器の折り返し」)
use crate::compose::parts::rawstyle::{hardclip, hardclip_os, hs_bass};

/// キックの音作り (`Hooks::mixed`): 胴の tanh の後に非対称のハードクリップで頭を潰し (偶数次の倍音)、
/// 500 Hz〜1 kHz を持ち上げる (docs/new_genres.md「hardstyle」。マスターではなくキックのトラックの EQ)。
/// キックの尾の音程 ([`kick_pitch`])
fn mixed(b: &mut Builder, p: &Plan) {
    kick_pitch(b, p);
    // アンチクライマックス: 旋律 (主旋律とその重ね・アルペジオ・鍵盤・合唱) と supersaw の和音を外し、キック + スクリーチ
    // (+ 下に敷くパッド) にする
    let anti = anti_drops(p);
    for t in b.tracks.iter_mut().filter(|t| {
        t.name.starts_with("lead") || ["arp", "keys", "vox", "chords"].contains(&t.name.as_str())
    }) {
        t.clips.retain(|c| {
            c.param.is_some() || !anti.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
    anti_drone(b, p, &anti);
    build_sub(b, p);
    // 1 オクターブ上の層 (`lead_oct`) は最後のクライマックス (雛形の行 [`CLIMAX2`]) の後半からだけ (後半で厚くする。
    // docs/genres/euphoric.md 15 章)。クライマックスから始まる型のドロップ 1 にも置かない (最後の山を厚く。16 章)
    let last: Vec<&Sec> = p
        .secs
        .iter()
        .filter(|s| s.tpl.is_some_and(|t| t.name == CLIMAX2.name))
        .collect();
    if let (Some(a), Some(e)) = (last.first().map(|s| s.at), last.last().map(|s| s.end())) {
        let h = a + (e - a) / 2;
        let drops = real_drops(p);
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "lead_oct") {
            t.clips.retain(|c| {
                c.param.is_some()
                    || c.at.bar >= h
                    || !drops.iter().any(|&(x, y)| (x..y).contains(&c.at.bar))
            });
        }
    }
    let t = b.tracks.iter_mut().find(|t| t.name == "kick").unwrap();
    t.fx.push(hardclip_os(KICK_CLIP.0, KICK_CLIP.1, KICK_CLIP.2));
    t.fx.push(fx!(Eq {
        mid: 3.0,
        mid_freq: 800.0,
        mid_q: 0.8
    }));
}

/// アンチクライマックスのパッドのカットオフ (pad・pad2。Hz)。明るい和音の響きを消し、暗いドローンにする値 (**憶測**)
const ANTI_PAD_CUT: (f32, f32) = (1200.0, 2000.0);
/// アンチクライマックスのパッドの広がり (pad・pad2 の Width)。ドローンにすると和音の積みより左右の差が減り、共通の検査
/// `stereo_width_and_mono` の S/M (基準 -10.5 dB) を割ったので、区間の中だけ広げる (**憶測**の値)
const ANTI_PAD_WIDTH: (f32, f32) = (4.0, 4.0);

/// アンチクライマックスのパッド (ユーザーの回答 6 通目の 1。docs/genres/euphoric.md 12 章): 2 枚は残し、和音の積みを
/// 主音 + 5 度 (pad) と主音 (pad2、1 オクターブ上) のドローンに替え (3 度が無く明るい和音に聴こえない)、ローパスで
/// 高域を削る (区間の中のカットオフのオートメーションは外して固定し、区間の後で元へ戻す)。音は和音の根音を追わず、その時の
/// キーの主音に固定する (回答 7 通目の 1: 主音 (+5 度) のペダル。転調した区間はその調の主音。docs/genres/euphoric.md 13 章)
fn anti_drone(b: &mut Builder, p: &Plan, anti: &[(u32, u32)]) {
    if anti.is_empty() {
        return;
    }
    let clips = [
        ("pad", b.notes("eu_drone", "[1 5]:1")),
        ("pad2", b.notes("eu_drone2", "1:1")),
    ];
    let inside = |bar: u32| anti.iter().any(|&(a, e)| (a..e).contains(&bar));
    let names: Vec<&str> = ["pad", "pad2"].into_iter().filter(|n| b.has(n)).collect();
    for (name, clip) in &clips {
        let Some(t) = b.tracks.iter_mut().find(|t| t.name == *name) else {
            continue;
        };
        t.clips.retain(|c| {
            !matches!(
                c.param.as_deref(),
                Some("filter.cutoff" | "fx.width.amount")
            ) || !inside(c.at.bar)
        });
        for c in t
            .clips
            .iter_mut()
            .filter(|c| c.param.is_none() && inside(c.at.bar))
        {
            c.clip = clip.clone();
            c.follow = Follow::None;
        }
    }
    for &(a, e) in anti {
        for (name, cut, width) in [
            ("pad", ANTI_PAD_CUT.0, ANTI_PAD_WIDTH.0),
            ("pad2", ANTI_PAD_CUT.1, ANTI_PAD_WIDTH.1),
        ] {
            if !names.contains(&name) {
                continue;
            }
            for (param, v) in [("filter.cutoff", cut), ("fx.width.amount", width)] {
                // 区間の後へ戻す値 (区間の前に効いていた値。無ければ音色・エフェクトの値)。次のセクションが自分で決めるなら戻さない
                let t = b.tracks.iter().find(|t| t.name == name).unwrap();
                let base = match param {
                    "filter.cutoff" => match &t.inst {
                        crate::score::Instrument::Synth(s) => Some(s.filter.cutoff),
                        _ => None,
                    },
                    _ => t.fx.iter().find_map(|f| match f {
                        FxSpec::Width(w) => Some(w.amount),
                        _ => None,
                    }),
                };
                let prev = t
                    .clips
                    .iter()
                    // アンチドロップが続くとき、1 つ前の区間の値を「前の値」にしない
                    .filter(|c| {
                        c.param.as_deref() == Some(param) && c.at.bar < a && !inside(c.at.bar)
                    })
                    .max_by(|x, y| {
                        x.at.bar
                            .cmp(&y.at.bar)
                            .then(x.at.beat.total_cmp(&y.at.beat))
                    })
                    .and_then(|c| b.clips[&c.clip].env.as_ref()?.0.last().map(|x| x.1))
                    .or(base);
                let next = t
                    .clips
                    .iter()
                    .any(|c| c.param.as_deref() == Some(param) && c.at.bar == e);
                b.hold(name, param, a, v);
                if let Some(back) = prev.filter(|_| !next && e <= p.bars) {
                    b.hold(name, param, e, back);
                }
            }
        }
    }
}

/// ビルドのサブの持続音を入れる曲の割合 (16 小節以上のビルドがある曲の中で。回答 7 通目の 2 の「バリエーション」。**憶測**の値)
const BUILD_SUB: f64 = 0.5;

/// 長いビルド (16 小節以上) の最後の 4 か 8 小節 (曲ごと) に、ごく薄いサブの持続音 (その時のキーの主音) を敷く (回答 7 通目の 2。
/// docs/genres/euphoric.md 13 章)。リバースベースのトラック (`bass`) とは別のトラック `build_sub` (ビルドで抜くのはリバースベース・
/// ミッドベースで、`bass` は鳴らさないまま)。立ち上がりを長くして下から滲ませ、ドロップ前のギャップ (無音) の頭で止める。
/// 強弱・ミックスの後に足すので、ほかのトラックの譜面は変わらない (専用の乱数)
fn build_sub(b: &mut Builder, p: &Plan) {
    let builds: Vec<&Sec> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Build && s.bars >= 16)
        .collect();
    let mut r = Rng::new(p.seed, "eu-build-sub");
    if builds.is_empty() || !r.chance(BUILD_SUB) {
        return;
    }
    let len = if r.chance(0.5) { 8 } else { 4 };
    // サイン波のサブ。ごく薄く (既定のサブ `sub` の 0.24 の半分以下)、2 秒かけて立ち上がる (値は**憶測**)
    b.track(
        "build_sub",
        synth(Some(Preset::SubBass), |s| {
            adsr(s, 2.0, 0.1, 1.0, 0.2);
            s.voices = 1;
        }),
        0.1,
        0.0,
        vec![
            fx!(Eq {
                hp: 30.0,
                lp: 200.0
            }),
            duck("kick", 0.85, 0.8),
        ],
        (Follow::None, -2),
    );
    for s in builds {
        let gap = match s.var {
            crate::compose::form::Var::Gap(g) => g as u32,
            _ => 0,
        };
        let text = match gap {
            0 => format!("1:{}b", len * 4),
            g => format!("1:{}b .:{g}b", len * 4 - g),
        };
        let clip = b.notes(&format!("eu_build_sub{len}_{gap}"), &text);
        b.put("build_sub", &clip, s.end() - len, len);
    }
}

/// ドロップはリバースベースを抜き、低域をキックの長い尾 ([`drop_decay`]) だけにする (`Hooks::finish`。
/// ユーザーの仕様 4: リバースベースはミッドイントロだけで使う。docs/genres/euphoric.md 11 章)。強弱の後で抜く (強弱の乱数の
/// 引き方を変えず、ほかのパートの譜面を変えない)。ビルドも抜く (回答 6 通目の 4: ビルドの低域はスネアロールとライザーに譲る。
/// リバースベースはイントロ・ミッドイントロ・アウトロだけ。docs/genres/euphoric.md 12 章)
fn finish(s: &mut Draft, p: &Plan) {
    // 主旋律のまとまりのシンセは内側 4 倍で回す
    // (発振器の折り返しを減らす。docs/sound_baseline.md「発振器の折り返し」)
    crate::compose::sound::oversample_leads(s);
    let mut drops = real_drops(p);
    drops.extend(
        p.secs
            .iter()
            .filter(|s| s.part == Part::Build)
            .map(|s| (s.at, s.end())),
    );
    if let Some(t) = s.tracks.iter_mut().find(|t| t.name == "bass") {
        t.clips.retain(|c| {
            c.param.is_some() || !drops.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
    crate::compose::parts::orch_chop::vary(s, p, ORCH_CHOP);
    crate::compose::parts::timpani::add(s, ORCH_TIMP);
    crate::compose::parts::orch_chop::choke(s);
}

/// オケヒに重ねるティンパニの音量 (docs/sound_design.md「オケヒのティンパニ」)
const ORCH_TIMP: f32 = 0.4;

/// 変わり目の合いの手のオケヒのうち、刻めるもの (`parts::orch_chop`) を刻む割合
const ORCH_CHOP: f64 = 0.6;

/// 本当のドロップの (開始小節, 終わりの次の小節)
fn real_drops(p: &Plan) -> Vec<(u32, u32)> {
    p.secs
        .iter()
        .filter(|s| s.part == Part::Drop)
        .map(|s| (s.at, s.end()))
        .collect()
}

/// アンチクライマックス (旋律の無い 1 回目のドロップ。ユーザーの仕様 2、docs/genres/euphoric.md 11 章) の (開始小節, 終わりの次の小節)。
/// 雛形のアンチクライマックスの行 ([`ANTI_ROW`]) のセクション (32 小節なら 16 + 16 の両方)。アンチクライマックスから始まる型の
/// 曲だけ (3 曲に 1 曲。docs/genres/euphoric.md 16 章)
fn anti_drops(p: &Plan) -> Vec<(u32, u32)> {
    p.secs
        .iter()
        .filter(|s| s.tpl.is_some_and(|t| t.name == ANTI_ROW))
        .map(|s| (s.at, s.end()))
        .collect()
}

/// ドロップのキックの減衰の倍率 (曲ごとの減衰に掛ける。ほかのセクションは曲ごとの値のまま)。尾がベースを兼ねるので、
/// 低域 (120 Hz 未満) が -20 dB に落ちるまで (キットのままで 195 ms = 150 BPM の 1 拍の 0.49) を 1 拍の 9 割前後まで
/// 伸ばし、次のキックまで低域を途切れさせない (`euphoric_kick_tail`。docs/genres/euphoric.md 11 章)。テンポに反比例。
/// アタック・歪みの性格 (キット・ハードクリップ) は変えない
pub fn drop_decay(bpm: f64) -> f32 {
    (1.75 * 150.0 / bpm * 100.0).round() as f32 / 100.0
}

/// キット hard のキックの尾の終点 (50 Hz。MIDI)
const KIT_END: f32 = 31.35;

/// キックの尾 (キットの終点) を MIDI の高さ `midi` のピッチクラスに合わせる音程 (半音、-6〜+5。`KickTune::Root` と同じ式)
fn kick_tune(midi: i32) -> f32 {
    ((midi as f32 - KIT_END + 6.0).rem_euclid(12.0) - 6.0).round()
}

/// キックの尾の音程 (`tune` のオートメーション): クライマックス (ドロップ) は尾をコードの根音に合わせ、
/// コードが変わる拍で動かす (尾がベースを兼ねてコード進行をなぞる。docs/genres/euphoric.md 10 章)。4 小節ごとに
/// 1 つのオートメーション。ほかのセクションはその時のキーの主音
fn kick_pitch(b: &mut Builder, p: &Plan) {
    // 曲ごとの揺らぎ込みの減衰 (ドロップはその倍率。ほかのセクションはそのまま)
    let base = b
        .tracks
        .iter()
        .find(|t| t.name == "kick")
        .and_then(|t| match &t.inst {
            crate::score::Instrument::Drum(d) => Some(d.decay),
            _ => None,
        })
        .unwrap_or(1.0);
    let long = (base * drop_decay(p.bpm) * 100.0).round() / 100.0;
    let anti = anti_drops(p);
    for s in &p.secs {
        let real = s.part == Part::Drop;
        b.hold("kick", "decay", s.at, if real { long } else { base });
        if !real {
            b.hold("kick", "tune", s.at, kick_tune(p.root + p.key_off(s.at)));
            continue;
        }
        for blk in (s.at..s.end()).step_by(4) {
            let end = (blk + 4).min(s.end());
            // (拍, 音程): コードの変わり目ごと
            let mut pts: Vec<(f64, f32)> = vec![];
            for bar in blk..end {
                let root = p.root + p.key_off(bar);
                let cs: Vec<&str> = p.chords[(bar - 1) as usize].split_whitespace().collect();
                for (k, c) in cs.iter().enumerate() {
                    let rc = crate::score::Chord::parse(c).unwrap().resolve(p.scale);
                    let v = kick_tune(root + p.scale.semis(rc.root_step) + rc.acc);
                    if pts.last().is_none_or(|x| x.1 != v) {
                        let t = (bar - blk) as f64 * 4.0 + 4.0 * k as f64 / cs.len() as f64;
                        pts.push(((t * 1000.0).round() / 1000.0, v));
                    }
                }
            }
            let len = ((end - blk) * 4) as f64;
            // アンチクライマックス: 4 小節のフレーズの最後の拍で尾を 1 オクターブ上げて次へ繋ぐ (キックの音程の変化。rawstyle と同じ)
            if anti.contains(&(s.at, s.end())) && end - blk == 4 {
                let v = pts[pts.len() - 1].1 + 12.0;
                pts.retain(|x| x.0 < len - 1.0);
                pts.push((len - 1.0, v));
            }
            let mut text = vec![];
            for (i, &(t, v)) in pts.iter().enumerate() {
                let next = pts.get(i + 1).map_or(len, |x| x.0);
                text.push(format!("{t}={v} {}={v}", next - 0.01));
            }
            text.push(format!("{len}={}", pts[pts.len() - 1].1));
            let name = format!(
                "hs_tune_{}",
                pts.iter()
                    .map(|(t, v)| format!("{t}:{v}"))
                    .collect::<Vec<_>>()
                    .join("_")
            );
            let c = b.env(&name, &text.join(" "), false);
            b.auto("kick", &c, blk, "tune");
        }
    }
}

/// キックのハードクリップ (drive, ceiling, bias)
pub const KICK_CLIP: (f32, f32, f32) = (2.0, 0.55, 0.08);

/// クライマックスのキックのフィル (`Hooks::rework`): 4 小節ごとに 2 小節目の終わりを 3 連の 8 分、4 小節目の終わりを 8 分に
/// (4 つ打ちのままの小節だけ。リズム変化・展開の直前の止めは残す)
fn rework(b: &mut Builder, p: &Plan) {
    let trip = b.notes("hs_kick_trip", "x:4 x x x:8t x x");
    let eight = b.notes("hs_kick_8", "x:4 x x x:8 x");
    for s in p.secs.iter().filter(|s| s.part == Part::Drop) {
        for k in (0..s.bars).step_by(4) {
            b.replace_bar("kick", s.at + k + 1, &trip, &["four"]);
            if k + 4 < s.bars {
                b.replace_bar("kick", s.at + k + 3, &eight, &["four"]);
            }
        }
    }
}

/// ヴァース (ミッドイントロ): キックとリバースベースが主。暗いパッドを薄く敷き、後半にアルペジオをフィルタで開いていく
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 900.0);
    if n > 8 {
        let h = a + n / 2;
        b.put("arp", p.kit.arp, h, e - h);
        b.sweep("arp", "filter.cutoff", h, e - h, 600.0, 2500.0);
    }
    // 短いスクリーチ (ユーザーの仕様 3、回答 6 通目の 3。docs/genres/euphoric.md 11.4・12.4): 前半はキックとリバースベースだけ。
    // 後半の 4 小節ごとに、1 小節の型を 2・4 小節目 (2 小節ごと) か 3・4 小節目 (連続) に差し込む (型と置き方は曲ごとに 1 つ。
    // 専用の乱数。置き方は回答 6 で足した系列で、型の選び方は変えない)
    // (配置は 4 小節の格子の上: 休みと型を並べた 4 小節の clip。共通の検査 `four_bar_grid`)
    let (name, bar) = SCREECH[Rng::new(p.seed, "eu-screech").below(SCREECH.len())];
    let (tag, text) = if Rng::new(p.seed, "eu-screech-dense").chance(0.5) {
        ("2", format!(".:1 {bar} .:1 {bar}"))
    } else {
        ("34", format!(".:1 .:1 {bar} {bar}"))
    };
    let clip = b.notes(&format!("{name}_{tag}"), &text);
    for at in (a + n / 2..e).step_by(4).filter(|&b| b + 4 <= e) {
        b.put("screech", &clip, at, 4);
    }
}

/// アンチクライマックスのスクリーチの型 (2 小節。follow: root の度数)。rawstyle のアンチクライマックスの型 (`raw_scr_kick`・`raw_scr_off`) と
/// 同じリズム: 小節の前半 1〜2 拍で鳴り (キックと同時の頭・8 分裏)、後半の 2 拍はキックだけ (4 拍目の裏の合いの手を除く)
const ANTI_SCREECH: &[(&str, &str)] = &[
    ("eu_scr_anti_kick", "1:8 . 1 . .:2 1:8 . 8 . .:4 .:8 8"),
    ("eu_scr_anti_off", ".:8 1 . 1 .:2 .:8 1 . 1 .:4 .:8 8"),
];

/// ミッドイントロの短いスクリーチの 1 小節の型 (follow: root の度数、1 = 根音・8 = オクターブ上)。キックの拍を避けた裏拍の
/// 3 発 (2 発目からオクターブ上へ) / 前半を空けて 3 拍目の 16 分裏から 2 拍の 16 分の合いの手 (次の小節の頭へ繋ぐ)。型は**憶測**
const SCREECH: &[(&str, &str)] = &[
    ("eu_scr_off", ".:8 1:8 .:8 8:8 .:8 8:8 .:4"),
    ("eu_scr_332", ".:2 .:16 1:16 . 1 . . 8 ."),
];

/// クライマックス: supersaw のコードを頭から、アルペジオは後半から (山のブロックがあればそこ。最後は頭から)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n, e) = (s.at, s.bars, s.end());
    if anti_drops(p).contains(&(a, e)) {
        // アンチクライマックス: 和音・アルペジオを置かず、キックと掛け合うスクリーチ (曲ごとの 2 小節の型。専用の乱数)。
        // 主旋律などは `mixed` で外す。パッド (pad・pad2) は残し、`mixed` で閉じたドローンに替える (広がりを保つ。パッドを
        // 外すと共通の検査 `stereo_width_and_mono` の S/M が足りなかった。docs/genres/euphoric.md 11.5・12 章)
        let i = Rng::new(p.seed, "eu-anti-screech").below(ANTI_SCREECH.len());
        b.put("screech", ANTI_SCREECH[i].0, a, n);
        return;
    }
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
    b.hold("arp", "filter.cutoff", la, 4000.0);
}

/// ビルドのロングトーン (`vox`) の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/euphoric.md「vox と lead2」)
const VOXES: &[crate::compose::sound::Alt] = &[
    (Preset::ChoirPad, 0.6, 0.15, |s| {
        adsr(s, 0.15, 0.8, 0.9, 0.5);
        s.voices = 4;
    }),
    (Preset::StringPad, 0.4, 0.17, |s| {
        adsr(s, 0.15, 0.8, 0.9, 0.5);
        s.voices = 4;
        s.filter.cutoff = 2000.0;
    }),
];

/// オクターブ上の重ね (`lead2`) の候補 (並びは [`VOXES`] と同じ)
const LEAD2S: &[crate::compose::sound::Alt] = &[
    (Preset::Supersaw, 0.6, 0.12, |s| {
        adsr(s, 0.004, 0.3, 0.5, 0.2);
        (s.unison, s.voices) = (5, 4);
        uneven(s);
        s.filter.cutoff = 3500.0;
    }),
    (Preset::Pluck, 0.4, 0.125, |s| {
        (s.decay, s.sustain, s.release, s.voices) = (0.5, 0.25, 0.2, 4);
        (s.filter.cutoff, s.filter.env) = (1800.0, 1.8);
    }),
];

/// 音程のあるパートのトラック (`Hooks::tracks`)
fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "hardstyle-sound");
    let lo = p.lead_oct;
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.85,
            mix: mix,
            predelay: 20.0,
            lowcut: 300.0,
            highcut: 8000.0
        })
    };

    // ベース (イントロ・ミッドイントロ・アウトロの裏拍): 曲ごとの系統 (リバースベース・ミッドベース・ダーティ・裏拍のハード・
    // サブ・ステップ。`hs_bass`)。リバースベースは立ち上がりを音の長さ近くまで伸ばし (膨らむ)、離すと即座に切れる (逆再生の形)。
    // キックの拍には置かないので浅いサイドチェイン (検出の保険)
    let cut = (500.0 + 200.0 * rng.f()).round() as f32;
    hs_bass(b, p, 0.36, cut, 0.11, 35.0, 1.0);

    // パッド: 暖かいパッド (クライマックスでコードの下を埋め、ブレイクで広げる)
    b.track(
        "pad",
        synth(Some(Preset::WarmPad), |_| {}),
        0.1,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0
            }),
            hall(0.3),
            duck("kick", 0.6, 0.6),
            // 1.3 → 2.0 (pad2 は 1.6 → 2.2): ドロップの低域をキックの長い尾 (中央) だけにしたら全体の広がり (S/M) が
            // 下がった (共通の検査 `stereo_width_and_mono`。docs/genres/euphoric.md 11 章)
            fx!(Width { amount: 2.0 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ドロップの山のブロックで重ねる。climax_block): 1 オクターブ上の明るいパッド
    b.track(
        "pad2",
        synth(Some(Preset::AirPad), |s| s.voices = 6),
        0.07,
        0.1,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            duck("kick", 0.4, 0.6),
            fx!(Width { amount: 2.2 }),
        ],
        (Follow::ChordNear, 1),
    );

    // コード: 厚い supersaw の白玉 (ユーフォリックなクライマックス)。キックで深くポンプ。残響はパッドに任せる
    b.track(
        "chords",
        synth(Some(Preset::Supersaw), |s| {
            adsr(s, 0.01, 0.6, 0.7, 0.25);
            (s.unison, s.detune) = (9, 0.28);
            uneven(s);
            s.filter.cutoff = 4500.0;
        }),
        0.08,
        -0.1,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            sidechain(9.0, 6.0, 1.0, 180.0),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::ChordNear, 0),
    );

    // アルペジオ: 明るいプラック
    b.track(
        "arp",
        synth(Some(Preset::Pluck), |s| {
            adsr(s, 0.001, 0.2, 0.0, 0.1);
            s.voices = 4;
            s.filter.cutoff = 2000.0;
        }),
        0.09,
        0.0,
        vec![
            fx!(Eq { hp: 300.0 }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.4
            }),
            sidechain(6.0, 4.0, 2.0, 140.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.35,
                mix: 0.22,
                lowcut: 400.0
            }),
        ],
        (Follow::Chord, 0),
    );

    // リード: ユーフォリックな supersaw (広いユニゾン + 軽い歪み) / big room のリード (曲ごと)
    let (inst, vol) = if rng.chance(0.65) {
        (
            synth(Some(Preset::Supersaw), |s| {
                adsr(s, 0.004, 0.4, 0.8, 0.25);
                (s.unison, s.detune) = (11, 0.32);
                uneven(s);
                s.filter.cutoff = 6500.0;
            }),
            0.2,
        )
    } else {
        (synth(Some(Preset::BigroomLead), |_| {}), 0.18)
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
            fx!(Drive {
                amount: 2.0,
                mix: 0.25
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.18,
                lowcut: 400.0
            }),
            hall(0.18),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね: 細い supersaw
    let (inst, vol) = crate::compose::sound::pick_alt(p, "lead2", LEAD2S);
    b.track(
        "lead2",
        inst,
        vol,
        0.2,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの静かな主題): グランドピアノ (余韻を長く)
    b.track(
        "keys",
        synth(Some(Preset::GrandPiano), |s| {
            adsr(s, 0.001, 2.5, 0.0, 0.6);
            s.voices = 8;
        }),
        0.32,
        -0.1,
        vec![
            fx!(Eq {
                hp: 120.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            fx!(Delay {
                time: 0.75,
                feedback: 0.35,
                mix: 0.2,
                lowcut: 400.0
            }),
            hall(0.35),
        ],
        (Follow::None, lo),
    );
    // 曲の 9 割は物理モデルのピアノ (割合は推測。docs/physical_piano.md 1.2)
    crate::compose::parts::piano::swap(b, p, "keys", 0.9, 0.9);

    // ロングトーン: 合唱のパッド (ビルド)。0.16 → 0.15: 構成の雛形で長いブレイクの後のビルド (主役は鍵盤の主題) が増え、合唱が
    // 主役から 3.7 dB しか下がらない曲があった (共通の検査 `lead_stands_out` は 4 dB。docs/genres/euphoric.md 14 章)
    let (inst, vol) = crate::compose::sound::pick_alt(p, "vox", VOXES);
    b.track(
        "vox",
        inst,
        vol,
        0.0,
        vec![fx!(Eq { hp: 300.0 }), hall(0.3)],
        (Follow::None, lo),
    );

    // スクリーチ (ミッドイントロの短い差し込み): rawstyle と同じ音色の定義 (`Preset::HardScreech`。頭のピッチの落ち = ピッチベンドと
    // 速い揺れ = LFO でうねる金属的な音)。落ちを 1 オクターブに深め、揺れを大きく (rawstyle のアンチクライマックスのスクリーチと同じ値)。
    // 音量は控えめ・左右に跳ねるディレイ。専用の乱数
    let mut sc = crate::synth::Preset::base(Some(Preset::HardScreech));
    sc.preset = Some(Preset::HardScreech);
    let mut sr = Rng::new(p.seed, "eu-screech-sound");
    sc.filter.cutoff = (1600.0 + 800.0 * sr.f()).round() as f32;
    sc.filter.reso = (0.6 + 0.15 * sr.f()) as f32;
    sc.env2.decay = 0.25;
    for m in sc.mods.iter_mut() {
        match (m.src, m.dst) {
            (crate::synth::ModSrc::Env2, crate::synth::ModDst::Pitch) => m.depth = 12.0,
            (crate::synth::ModSrc::Lfo1, crate::synth::ModDst::Pitch) => m.depth = 0.6,
            _ => {}
        }
    }
    // アンチクライマックスのある曲は、1 回目のドロップに広いパッド・和音・重ねが無いので、スクリーチを広げる (rawstyle の
    // クライマックスなしの曲と同じ値。共通の検査 `stereo_width_and_mono` の S/M。docs/genres/euphoric.md 11.5)
    let anti = !anti_drops(p).is_empty();
    if anti {
        sc.spread = 0.8;
    }
    let (dmix, dfb, width) = if anti {
        (0.5, 0.5, 2.0)
    } else {
        (0.28, 0.4, 1.6)
    };
    b.track(
        "screech",
        crate::score::Instrument::Synth(sc),
        0.16,
        0.0,
        vec![
            fx!(Eq {
                hp: 300.0,
                mid2: 2.0,
                mid2_freq: 2500.0
            }),
            hardclip(3.5, 0.55, 0.05),
            fx!(Eq { lp: 12000.0 }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: dfb,
                mix: dmix,
                lowcut: 500.0
            }),
            fx!(Width { amount: width }),
        ],
        (Follow::Root, lo),
    );

    for &(name, text) in PATTERNS.iter().chain(ANTI_SCREECH) {
        b.notes(name, text);
    }
}

/// スーパーソーの並べ方: 位置の比を内側に寄せ (位置 t の 1.65 乗)、音量を中央 1 から両端 0.58 まで直線で下げる
/// (docs/genres/euphoric.md 15 章。等間隔だと隣り合う声のうなりが揃って人工的に揺れる)
pub fn uneven(s: &mut SynthParams) {
    (s.detune_shape, s.uni_taper, s.uni_mix) = (1.65, 1.0, 0.58);
}

/// 層: 左右いっぱいの広いスーパーソー (12 声・38 セント。芯より 3 dB 下)。芯がスーパーソーでない曲は必ず重ねる (看板の音)
fn eu_wide() -> Instrument {
    synth(Some(Preset::Supersaw), |s| {
        (s.unison, s.detune, s.spread, s.voices) = (12, 0.38, 1.0, 4);
        uneven(s);
        s.uni_mix = 0.55;
        adsr(s, 0.006, 0.3, 0.75, 0.2);
        s.filter.cutoff = 8000.0;
    })
}
/// 層: 1 オクターブ上の細いスーパーソー (芯より 6 dB 下)。クライマックスの後半だけ ([`mixed`])
fn eu_up() -> Instrument {
    synth(Some(Preset::Supersaw), |s| {
        (s.unison, s.detune, s.voices) = (7, 0.25, 4);
        uneven(s);
        adsr(s, 0.003, 0.2, 0.6, 0.15);
        s.filter.cutoff = 7000.0;
    })
}
/// アタックの層: 1 オクターブ上の短いプラック
fn eu_pluck() -> Instrument {
    synth(Some(Preset::Pluck), |s| {
        adsr(s, 0.001, 0.12, 0.0, 0.05);
        s.voices = 4;
    })
}
static EU_WIDE: Layer = Layer {
    track: "lead_wide",
    oct: 0,
    db: -3.0,
    gain: 1.33,
    inst: eu_wide,
    later: false,
};
static EU_UP: Layer = Layer {
    track: "lead_oct",
    oct: 1,
    db: -6.0,
    gain: 1.57,
    inst: eu_up,
    later: false,
};
static EU_PLUCK: Layer = Layer {
    track: "lead_pluck",
    oct: 1,
    db: -9.0,
    gain: 1.8,
    inst: eu_pluck,
    later: false,
};

/// 芯の候補 (曲ごと。既存の芯 = スーパーソー / big room のリードと同じ重み): 12 声のアンセムのスーパーソー・プラック・
/// スタッカートのレイヴ・5 度の重ね・フィルタのリード (docs/genres/euphoric.md 15 章)。音量は同じフレーズのソロの RMS を
/// スーパーソーの芯に揃える (検査 `euphoric_lead_families`)
static CORES: [Core; 5] = [
    Core {
        inst: || {
            synth(Some(Preset::Supersaw), |s| {
                adsr(s, 0.005, 0.22, 0.75, 0.15);
                (s.unison, s.detune) = (12, 0.36);
                uneven(s);
                s.filter.cutoff = 9000.0;
            })
        },
        vol: 0.21,
        attack_db: 0.0,
    },
    Core {
        inst: || synth(Some(Preset::EuphPluckLead), |_| {}),
        vol: 0.24,
        attack_db: 0.0,
    },
    Core {
        inst: || synth(Some(Preset::EuphRaveLead), |_| {}),
        vol: 0.22,
        attack_db: 0.0,
    },
    Core {
        inst: || synth(Some(Preset::EuphPowerLead), |_| {}),
        vol: 0.16,
        attack_db: 0.0,
    },
    Core {
        inst: || synth(Some(Preset::EuphFilterLead), |_| {}),
        vol: 0.23,
        attack_db: 0.0,
    },
];

/// 芯がスーパーソーの族 (スーパーソー・big room のリード) でない組は、広いスーパーソーの層が無ければ引き直す
fn bad_layers(core: &str, body: &[&Layer], _attack: Option<&Layer>) -> bool {
    let saw = core.starts_with("Supersaw") || core.starts_with("BigroomLead");
    !saw && !body.iter().any(|l| l.track == EU_WIDE.track)
}

/// 主旋律の層 (芯 × 重ねる層 × アタックの層、`sound::lead_layers`)。重ねる層の先頭は広いスーパーソー (引き直しで
/// 決まらないときの組)
static LAYERS: Table = Table {
    cores: &CORES,
    bodies: &[&[&EU_WIDE], &[&EU_WIDE, &EU_UP], &[], &[&EU_UP]],
    attacks: &[None, Some(&EU_PLUCK)],
    base: 0.0,
    bad: bad_layers,
    // 層の大きさはスーパーソーの芯 (音量 0.2) の基準で、どの芯にも同じ大きさで重ねる
    layer_vol: Some(0.2),
};

const PATTERNS: &[(&str, &str)] = &[
    // supersaw のコード: 2 分の再打 (キックのポンプでうねる) / 8 分裏のスタブ
    ("hs_chord", "[1 3 5 8]:2 [1 3 5 8]:2"),
    (
        "hs_chord_off",
        ".:8 [1 3 5]:8 .:8 [1 3 5]:8 .:8 [1 3 5]:8 .:8 [1 3 5]:8",
    ),
];

/// クライマックスの主旋律: 8 分の格子で 1 拍に 1〜2 音の骨太な句 (次の段で 3 連の格子へ移しやすい型)。
/// 長い音の後は大きく跳び (ユーフォリックな短調の旋律)、2 小節の句を同じ音のまま返してから答える
pub static HARD: Style = Style {
    cells: &[
        "x-x---x-x---x-x-",
        "x-x---x-x---x---",
        "x-x-x---x-x-x---",
        "x-x-x---x---x-x-",
        "x---x-x-x---x---",
    ],
    tails: &["x-x---x-x-------", "x-x---x---------", "x-x-x-----------"],
    ends: &[],
    notes: (3, 7),
    strong: &[0, 8],
    max_leap: 5,
    lo: -3,
    hi: 7,
    p_app: 0.15,
    p_skip: 0.15,
    p_repeat: 0.08,
    max_run: 2,
    // 16 分へ割る変異は控えめ (8 分の格子を保つ)
    mutate: 0.2,
    bars: 2,
    pickup: 0.6,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.3), (4, 0.5), (6, 0.2)],
    pickup_mid: 0.2,
    contours: &[
        Contour::Arch,
        Contour::Rise,
        Contour::Wave,
        Contour::Descend,
        Contour::Valley,
    ],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Same, Tail],
        &[Same, Hook, Seq, Tail],
        &[Same, Seq, Hook, Contrast],
    ],
    figures: &[
        (Figure::Line, 0.65),
        (Figure::Arp, 0.15),
        (Figure::Repeat, 0.1),
        (Figure::Pedal, 0.1),
    ],
    p_oct: 0.1,
    leap_long: 0.4,
    step: 0.6,
    motions: &[
        (melody::Motion::Chord, 0.4),
        (melody::Motion::Guide, 0.15),
        (melody::Motion::Common, 0.15),
        (melody::Motion::Tension, 0.1),
        (melody::Motion::Penta, 0.2),
    ],
    motion: melody::Motion::Chord,
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 10 章)。型の表は 多めの土台 (`SPACE_BUSY`)
const SPACE: SpaceDef = SpaceDef {
    at: &[
        (Part::Intro, 0.3),
        // ヴァース・アウトロの頭は 0.3 → 0.05: 構成の雛形では境界のほとんど (ブレイク → ビルド → ドロップ → ブレイク) に変わり目の FX が
        // 付き、空いているのはセットアップ → ミッドイントロとドロップ → アウトロだけ。多めのジャンルの FX なし 10〜20 % (`space_fx_targets`)
        // を割った (7 %) ので、その 2 つを空けておく (docs/form_per_genre.md 9 章)
        (Part::Verse, 0.05),
        (Part::Outro, 0.05),
        (Part::Build, 0.3),
        (Part::Break, 0.3),
    ],
    ..SPACE_BUSY
};

use crate::compose::form::FormSec;

const S: FormSec = FormSec::DEFAULT;

/// 雛形のアンチクライマックスの行の呼び名 ([`anti_drops`] が読む)
const ANTI_ROW: &str = "アンチクライマックス (ドロップ 1)";

/// クライマックス始まりの型のドロップ 1 の行の呼び名
const CLIMAX1_ROW: &str = "クライマックス (ドロップ 1)";

/// 雛形の行 (2 つの型で共通。ドロップ 1 の行だけ違う)。ミッドイントロはキックとリバースベース・スクリーチの
/// 今のヴァース ([`verse`]) として読む。ビルド 2 の「4 小節 (2 割)」は 4 小節のセクション (段 C) まで 8 小節だけ。
/// ドロップ前の無音は以前の確率 (0.4)・長さ (1〜2 拍) のまま (表の 1〜2 小節のキック抜きは無音ではない、と読んだ。**憶測**)。
/// 32 小節のドロップは 16 + 16 (クライマックスは今のダブルドロップの山)
const MID_INTRO: FormSec = FormSec {
    part: Part::Verse,
    name: "イントロ (ミッドイントロ)",
    bars: &[(16, 0.7), (32, 0.3)],
    energy: (3, 4),
    ..S
};
const BREAKDOWN: FormSec = FormSec {
    part: Part::Break,
    name: "ブレイクダウン",
    bars: &[(16, 0.7), (32, 0.3)],
    energy: (2, 2),
    ..S
};
const BUILD1: FormSec = FormSec {
    part: Part::Build,
    name: "ビルドアップ",
    bars: &[(8, 0.8), (16, 0.2)],
    energy: (4, 4),
    gap: 0.4,
    ..S
};
/// ドロップ 1 の行 (呼び名だけ型ごとに替える。小節数は 2 つの型で同じにし、構成の乱数の引き方を揃える)
const DROP1: FormSec = FormSec {
    part: Part::Drop,
    name: ANTI_ROW,
    bars: &[(16, 0.7), (32, 0.3)],
    energy: (5, 5),
    ..S
};
const SECOND_BREAK: FormSec = FormSec {
    part: Part::Break,
    name: "セカンド・ブレイク",
    bars: &[(16, 0.8), (8, 0.2)],
    energy: (2, 3),
    ..S
};
const BUILD2: FormSec = FormSec {
    part: Part::Build,
    name: "ビルドアップ 2",
    bars: &[(8, 1.0)],
    energy: (4, 4),
    gap: 0.4,
    ..S
};
const CLIMAX2: FormSec = FormSec {
    part: Part::Drop,
    name: "クライマックス (ドロップ 2)",
    bars: &[(32, 0.8), (16, 0.2)],
    energy: (5, 5),
    ..S
};
const OUTRO: FormSec = FormSec {
    part: Part::Outro,
    name: "アウトロ",
    bars: &[(16, 0.8), (8, 0.2)],
    energy: (3, 3),
    ..S
};

/// 構成の雛形 (構成の回答 3 回目「3. Euphoric Hardstyle」の表。docs/genres/euphoric.md 14・16 章)。ユーザーの決定 (2026-12-19、
/// issue #10): ドロップ 1 からクライマックスの型 0.67、アンチクライマックスから始まる型 0.33 (以前の 100 % を上書き)。
/// 型の選び方は構成の乱数の 1 回 (型が 1 つの時も引いていた) で、2 つの型は行の並び・小節数の候補が同じなので、引く回数は変わらない。
/// アンチクライマックスの型を先に置く (重みの累積の下側。アンチクライマックスの型になる曲は以前と同じ譜面)
const FORMS: &[crate::compose::form::FormTemplate] = &[
    crate::compose::form::FormTemplate {
        weight: 0.33,
        arc: Arc::Two,
        secs: &[
            MID_INTRO,
            BREAKDOWN,
            BUILD1,
            DROP1,
            SECOND_BREAK,
            BUILD2,
            CLIMAX2,
            OUTRO,
        ],
    },
    crate::compose::form::FormTemplate {
        weight: 0.67,
        arc: Arc::Two,
        secs: &[
            MID_INTRO,
            BREAKDOWN,
            BUILD1,
            FormSec {
                name: CLIMAX1_ROW,
                ..DROP1
            },
            SECOND_BREAK,
            BUILD2,
            CLIMAX2,
            OUTRO,
        ],
    },
];
