//! ジャンル rawstyle (ロウスタイル) の値 (登録簿の項目。docs/genres/rawstyle.md)
//!
//! 150〜158 BPM。主役は歪んだ硬いキック: キット `raw` (hard の変種。掃引が速く大きく、胴を強く歪ませた長い音程の尾) を
//! トラックでハードクリップ・中域の持ち上げ・軽いビットクラッシュに通す ([`mixed`])。ドロップではキックの尾の音程を
//! コードの根音と曲ごとの 2 小節の型で拍ごとに動かし (キックでベースラインを書く「ピッチング」)、ビルドの終わりは
//! 16 分のキックのロールを音程を上げながら打つ ([`rework`]・[`kick_pitch`])。
//! 上物は旋律が少なく暗い (短調・フリギア): 主題はキックのリズムを高く移したスクリーチ (`hard_screech`) のリフ。
//! ドロップ (アンチクライマックス) は和音・パッドを置かず、キック + スクリーチ + リバースベースだけ。
//! 3 連の格子 (euphoric のクライマックス) は使わない。土台は euphoric.rs (構成・リバースベース・`tracks` の形)

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef,
};
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::sound::{adsr, duck, fx, sidechain, step, synth};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Follow;
use crate::score::Instrument;
use crate::score::Scale::{self, *};
use crate::synth::{DrumKind, DrumKit, Preset};

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("rawstyle"),
    label: "Rawstyle",
    aliases: &[],
    genre: Some(Genre::Rawstyle),
    group: super::Group::Hardcore,
    seed_salt: 21,
    // ハードスタイルは約 150、NI の作例は 150〜160 (docs/new_genres.md N3.7)。euphoric (147〜153)・eurobeat・chiptune と重なる
    bpm: (150.0, 158.0),
    family: Family::Dance,
    // 暗い短調とフリギアだけ (peaktime と同じ暗いジャンルの例外。LIMITS)
    scales: &[(Scale::Minor, 0.6), (Scale::Phrygian, 0.4)],
    // 明るさの設定: とても明るいで長調だけだと「明るい」と分かれないのでリディアも残す (acid-techno と同じ)
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 0.98,
    themes: &[("action", 2.5), ("space", 1.5), ("fantasy", 1.0)],
    feel_energy: 0.7,
    theme: crate::compose::melody::ThemeDef {
        style: &RAW,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.5,
            gap_fill: 0.7,
        },
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::DropBreak,
        intro: (0.2, 0.5, 0.3),
        gap: 0.4,
        // ドロップの前の溜めはキックのロール
        gap_fills: &[
            (GapFill::Kick, 0.6),
            (GapFill::Snare, 0.2),
            (GapFill::Swell, 0.2),
        ],
        long_swell: false,
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.45),
                (Arc::Three, 0.2),
                (Arc::Rising, 0.15),
                (Arc::Epic, 0.2),
            ],
            verse16: 0.5,
            // 長いビルドのロングトーンは同じ音に留まりやすい (melody_quality)
            build16: 0.25,
            // ハーフタイムはフェイクドロップだけ (ユーザーの決定)
            fake: 0.3,
            double: 0.35,
            tail_verse: 0.2,
            outro16: 0.5,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            // ブレイクは短い (暗いパッドと短い主題)。キックを残す谷も
            valleys: &[
                (Valley::Br8, 0.45),
                (Valley::Br16, 0.3),
                (Valley::Groove8, 0.25),
            ],
        }),
        intros: &[
            (IntroKind::DrumsFirst, 0.6),
            (IntroKind::Standard, 0.2),
            (IntroKind::FilterOpen, 0.2),
        ],
        outros: &[
            (OutroKind::BeatOnly, 0.5),
            (OutroKind::Strip, 0.25),
            (OutroKind::FilterClose, 0.25),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // 拍の裏で膨らむベース: 裏の 16 分 2 つのリバースベース・ギャロップ・「ン・タタ」(低域の主役はキックの尾。
        // euphoric の 1 拍 1 音の bass_rev とは分ける)
        bass: &["bass_rev2", "bass_rev2", "bass_gallop16", "bass_off16"],
        sparse: &["bass_rev2", "bass_gallop16"],
        dense: ("bass_gallop16", "bass_rev2"),
        fill: 0.3,
        accent_scale: 0.8,
        accents: &[("stop", 0.5), ("8th", 0.3), ("332", 0.2)],
        drums: Some([HAT16, HAT8, CLAP, OFF, &["perc_tribal", "perc_tribal2"]]),
        setup_bass: "bass_rev2",
        // 和音は暗い短いスタブだけ (ドロップには置かない。`tracks` で登録)
        chords: &[STAB, STAB_OFF],
        arp: &["arp_updown", "arp_up"],
        perc: &["perc_tribal"],
        intro_bass: &[("bass_rev2", 0.6), ("bass_gallop16", 0.4)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.5), ("slow", 0.5)],
        colors: &[
            ("dorian IV", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        dim: 0.0,
        sus: 0.3,
        builds: &[
            ("tonic pedal", 0.25),
            ("drop loop", 0.25),
            ("short loop", 0.2),
            ("accel", 0.15),
            ("rising", 0.15),
        ],
        inversion: None,
        hook_colors: 0.4,
        // 転調しない (キックの音程の追従を単純に保つ)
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
        // 和音の停滞 (i–VI・i–VII、各和音 1〜2 小節)
        minor: &[
            ("1 | 1 | 6 | 6", "1 | 1 | 7 | 7"),
            ("1 | 6 | 1 | 6", "1 | 6 | 7 | 7"),
            ("1 | 1 | 4 | 4", "6 | 6 | 7 | 7"),
            ("1 | 7 | 6 | 7", "1 | 7 | 6 | 6"),
            ("6 | 6 | 1 | 1", "6 | 6 | 7 | 7"),
            ("1 | 1 | 1 | 1", "6 | 6 | 7 | 7"),
        ],
        major: &[
            ("1 | 1 | 4 | 4", "6 | 6 | 5 | 5"),
            ("6 | 6 | 4 | 4", "1 | 1 | 5 | 5"),
        ],
        // フリギア: 1 → ♭2 の往復 (不穏)
        phrygian: Some(&[
            ("1 | 1 | 2 | 2", "1 | 1 | 7 | 7"),
            ("1 | 2 | 1 | 2", "1 | 2 | 7 | 1"),
            ("1 | 1 | 2 | 1", "6 | 6 | 2 | 2"),
        ]),
        mixolydian: Some(&[
            ("1 | 1 | 7 | 7", "1 | 1 | 4 | 4"),
            ("1 | 7 | 4 | 1", "1 | 7 | 4 | 4"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Raw,
        // キックの尾を曲の主音に (キットの終点 48 Hz ≒ MIDI 30.64 から最短で)
        kick_tune: KickTune::Root(KIT_END_MIDI),
        chimes: (8, 18.0, -8.0, 1.0, 0.3),
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-4.0),
                decay: Some(0.45),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-3.0),
                tone: Some(0.35),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(1.0),
                decay: Some(0.35),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[Mo::M(Motion::Phaser), Mo::M(Motion::Flanger), Mo::Off],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Dark, Tex::Warm],
        },
        // リフのジャンルは主旋律の層を足さない
        lead_layers: None,
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            // キックが全体のエネルギーのほとんど。ハットを明るく大きめにして高域 (master_highs) を保つ
            // (中央のキックが大きいと横の広がり (S/M) が足りないので euphoric より少し小さく)
            kick: 0.4,
            backbeat: Backbeat::Clap,
            hat_tone: 0.7,
            hat_vol: 0.21,
            hat_lp: 0.0,
            ohat_vol: 0.23,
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
        build_arp: true,
        fall: true,
        bridge_arp: false,
        break_hat: false,
        build_lead: true,
        verse_tease: Tease::None,
        climax_shaker: false,
        intro_backbeat: true,
        lead_loops: false,
        // 3 連のクライマックスは使わない (euphoric との違い)
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.0,
        long_rev: &[(8.0, 0.5), (4.0, 0.5)],
        rev_crash: 0.6,
        rev_kick: 0.6,
        uplift: true,
        impact: (0.8, 0.6),
        downlift: true,
        chimes: (0.05, 0.1),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: Some(rework),
        arranged: None,
        mixed: Some(mixed),
        finish: None,
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        instruments: None,
        orch: None,
    },
    ..GenreDef::DEFAULT
};

/// キット raw のキックの終点 (48 Hz) の MIDI の高さ
pub(crate) const KIT_END_MIDI: f32 = 30.64;

/// キックのハードクリップ (drive, ceiling, bias)。euphoric (2.0, 0.55, 0.08) より強く潰す
pub(crate) const KICK_CLIP: (f32, f32, f32) = (3.0, 0.5, 0.1);

/// 暗いスタブの clip の名前 (2 小節に 1 発 / 8 分裏の 2 発。follow: chord)
const STAB: &str = "raw_stab";
const STAB_OFF: &str = "raw_stab_off";

/// ドロップのキックの音程の型 (2 小節 × 4 拍。コードの根音からのスケールの段)。曲ごとに 1 つ
pub(crate) const PITCH_PATTERNS: &[[i32; 8]] = &[
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 2],
    [0, 0, 0, 2, 0, 0, -1, 0],
    [0, 0, 2, 0, 0, 0, 4, 2],
    [0, 0, 0, 0, 0, 0, 1, 2],
    [0, 2, 0, 0, 0, 2, 4, 0],
];

/// `{type: hardclip, …}` (段 2 のエフェクトプラグイン)
pub(crate) fn hardclip(drive: f32, ceiling: f32, bias: f32) -> FxSpec {
    serde_saphyr::from_str(&format!(
        "{{type: hardclip, drive: {drive}, ceiling: {ceiling}, bias: {bias}}}"
    ))
    .expect("hardclip は組み込みのプラグイン")
}

/// 主音 `root` (MIDI) から `semis` 半音の高さにキックの尾 (キットの終点) を合わせる音程 (半音、-6〜+5)
pub(crate) fn kick_tune(root: i32, semis: i32) -> f32 {
    ((root + semis) as f32 - KIT_END_MIDI + 6.0)
        .rem_euclid(12.0)
        .round()
        - 6.0
}

/// キックの音作り (NI のロウキックの作り: 歪み → 中域 (≒ 400 Hz) の持ち上げ → ビットクラッシュ)。
/// 胴の tanh の後に非対称のハードクリップで頭を潰し、400 Hz と 2 kHz を持ち上げ、軽くビットクラッシュを混ぜる。
/// キックの音程 ([`kick_pitch`])
fn mixed(b: &mut Builder, p: &Plan) {
    let t = b.tracks.iter_mut().find(|t| t.name == "kick").unwrap();
    t.fx.push(hardclip(KICK_CLIP.0, KICK_CLIP.1, KICK_CLIP.2));
    t.fx.push(fx!(Eq {
        mid: 4.0,
        mid_freq: 400.0,
        mid_q: 0.9,
        mid2: 2.0,
        mid2_freq: 2000.0
    }));
    t.fx.push(fx!(Crush {
        bits: 8.0,
        downsample: 1.0,
        mix: 0.3
    }));
    kick_pitch(b, p);
    climax_layer(b, p);
    // アンチクライマックス: 旋律 (主旋律・その重ね・アルペジオ) を外し、キックとスクリーチだけにする
    let anti = anti_drops(p);
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| ["lead", "lead2", "arp", "keys", "vox"].contains(&t.name.as_str()))
    {
        t.clips.retain(|c| {
            c.param.is_some() || !anti.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
}

/// アンチクライマックス (主旋律の無いドロップ) の (開始小節, 終わりの次の小節): 本当のドロップ (フェイクを除く) のうち
/// 最後でなく、すぐ後にドロップが続かないもの。残り (最後のドロップと、そこへ続くダブルドロップ) が主旋律のあるクライマックス
/// (docs/genres/rawstyle.md 10 章)
fn anti_drops(p: &Plan) -> Vec<(u32, u32)> {
    let real: Vec<&Sec> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop && s.var != crate::compose::form::Var::Fake)
        .collect();
    // ダブルドロップ (ドロップのすぐ後にドロップ) は続けてクライマックスにする (主旋律は 2 つのドロップを続けて作るので、
    // 前を外すと後ろの頭の音が前の音を失って浮く。共通の検査 `mood_levels_keep_limits` の浮いた音)
    real.windows(2)
        .filter(|w| w[0].end() != w[1].at)
        .map(|w| (w[0].at, w[0].end()))
        .collect()
}

/// 最後でない 16 小節のドロップで、主旋律の最高音が前半にあるとき、オクターブ上の重ね (`lead2`。共通の処理は後半に置く)
/// を前半へ移す (リフの主題は前半と後半が同じ型なので、最高音は前半に来る。山を最高音のブロックに揃える)
pub(crate) fn climax_layer(b: &mut Builder, p: &Plan) {
    let last = p.secs.iter().rfind(|x| x.part == Part::Drop).map(|x| x.at);
    for s in &p.secs {
        let (a, n, e) = (s.at, s.bars, s.end());
        let h = a + n / 2;
        if s.part != Part::Drop
            || n < 16
            || Some(a) == last
            || p.peaks.get(&a).is_none_or(|&c| c >= h)
        {
            continue;
        }
        let in_half = |bar: u32, from: u32, to: u32| bar >= from && bar < to;
        let lead: Vec<crate::score::Placement> = b
            .tracks
            .iter()
            .find(|t| t.name == "lead")
            .map(|t| {
                t.clips
                    .iter()
                    .filter(|c| {
                        c.param.is_none()
                            && in_half(c.at.bar, a, h)
                            && !crate::compose::stats::is_harm(&c.clip)
                            && !crate::compose::stats::is_under(&c.clip)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let copies: Vec<crate::score::Placement> = lead
            .into_iter()
            .filter_map(|mut c| {
                let len = (b.clips[&c.clip].body_len() / 4.0).round() as u32;
                if len == 0 {
                    return None;
                }
                // 後半へまたぐ繰り返しは前半の分だけ
                c.loops = c.loops.min((h - c.at.bar) / len);
                c.octave += 1;
                (c.loops > 0).then_some(c)
            })
            .collect();
        let Some(t) = b.tracks.iter_mut().find(|t| t.name == "lead2") else {
            continue;
        };
        t.clips
            .retain(|c| c.param.is_some() || !in_half(c.at.bar, h, e));
        t.clips.extend(copies);
        t.clips.sort_by(|x, y| {
            (x.at.bar, x.at.beat)
                .partial_cmp(&(y.at.bar, y.at.beat))
                .unwrap()
        });
    }
}

/// キックの尾の音程 (`tune` のオートメーション): ドロップはコードの根音 + 曲ごとの 2 小節の型 ([`PITCH_PATTERNS`]) で
/// 拍ごとに、ビルドの最後の小節 (16 分のロール) は主音から 7 半音上げていく。ほかのセクションは主音
fn kick_pitch(b: &mut Builder, p: &Plan) {
    let base = kick_tune(p.root, 0);
    let song = *Rng::new(p.seed, "raw-kick-pitch").pick(PITCH_PATTERNS);
    let anti = anti_drops(p);
    let r2 = |x: f32| (x * 100.0).round() / 100.0;
    for s in &p.secs {
        match s.part {
            Part::Drop if s.var != crate::compose::form::Var::Fake => {
                // アンチクライマックスは尾をコードの根音に置くだけ (拍ごとに動かす「キックの旋律」はクライマックスだけ)
                let pat = if anti.contains(&(s.at, s.end())) {
                    PITCH_PATTERNS[0]
                } else {
                    song
                };
                // 4 小節ごとに 1 つのオートメーション (配置は 4 小節の格子の上)。拍の頭から次の拍の直前まで同じ値
                // (8 分・16 分のフィルの音も拍の値)
                for blk in (s.at..s.end()).step_by(4) {
                    let mut v = vec![];
                    for bar in blk..(blk + 4).min(s.end()) {
                        let deg =
                            crate::compose::rhythm::root_degree(&p.chords[(bar - 1) as usize])
                                .unwrap_or(1);
                        let half = ((bar - s.at) % 2 * 4) as usize;
                        v.extend(
                            pat[half..half + 4]
                                .iter()
                                .map(|&st| kick_tune(p.root, p.scale.semis(deg - 1 + st))),
                        );
                    }
                    let mut text: Vec<String> = v
                        .iter()
                        .enumerate()
                        .map(|(j, x)| format!("{j}={x} {j}.99={x}"))
                        .collect();
                    text.push(format!("{}={}", v.len(), v[v.len() - 1]));
                    let name = format!(
                        "raw_tune_{}",
                        v.iter()
                            .map(|x| x.to_string())
                            .collect::<Vec<_>>()
                            .join("_")
                    );
                    let c = b.env(&name, &text.join(" "), false);
                    b.auto("kick", &c, blk, "tune");
                }
            }
            Part::Build => {
                // 最後の 2 小節 (8 分 → 16 分のロール) で 7 半音上げていく (オートメーションは最後の 4 小節の頭から)
                let from = s.end() - 4.min(s.bars);
                let top = r2(base + 7.0);
                let c = b.env(
                    &format!("raw_tune_roll_{base}"),
                    &format!("0={base} 8={base} 16={top}"),
                    false,
                );
                b.hold("kick", "tune", s.at, base);
                b.auto("kick", &c, from, "tune");
            }
            _ => b.hold("kick", "tune", s.at, base),
        }
    }
}

/// キックのロール (`Hooks::rework`): ビルドの最後の 2 小節を 8 分 → 16 分のロールに (最後の拍の止めは残す)、ドロップの
/// 8 小節ごとの終わりを 8 分のフィルに (4 つ打ちのままの小節だけ。3 連は使わない)。ドロップ (フェイクを除く) のパッドを外す
/// (アンチクライマックス: キック + スクリーチ + リバースベース)
fn rework(b: &mut Builder, p: &Plan) {
    let roll8 = b.notes("raw_kick_roll8", "x:8 x x x x:16 x x x x x x x");
    let roll = b.notes("raw_kick_roll", "x:16 x x x x x x x x x x x .:4");
    let eight = b.notes("raw_kick_8", "x:4 x x x:8 x");
    for s in &p.secs {
        match s.part {
            Part::Build if s.bars >= 2 => {
                b.replace_bar("kick", s.end() - 2, &roll8, &["four"]);
                b.replace_bar("kick", s.end() - 1, &roll, &["four_stop"]);
            }
            Part::Drop if s.var != crate::compose::form::Var::Fake => {
                for k in (7..s.bars).step_by(8) {
                    if k + 1 < s.bars {
                        b.replace_bar("kick", s.at + k, &eight, &["four"]);
                    }
                }
            }
            _ => {}
        }
    }
    let drops: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop && s.var != crate::compose::form::Var::Fake)
        .map(|s| (s.at, s.end()))
        .collect();
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "pad") {
        t.clips.retain(|c| {
            c.param.is_some() || !drops.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
}

/// ヴァース: キックとリバースベースが主。暗いパッドを閉じ気味に薄く、16 小節なら後半にスクリーチをフィルタで開いていく
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 700.0);
    // 後半はミッドイントロ (キック + スクリーチ、旋律なし): アンチクライマックスと同じ型のスクリーチをフィルタで開いていく
    if n > 8 {
        let h = a + n / 2;
        let i = Rng::new(p.seed, "raw-screech").below(SCREECH.len());
        b.put("screech", SCREECH[i].0, h, e - h);
        b.sweep("screech", "filter.cutoff", h, e - h, 600.0, 1800.0);
    }
}

/// ドロップ: 和音・パッドは置かない。アンチクライマックス ([`anti_drops`]) はキック + スクリーチ + リバースベース、
/// クライマックス (最後のドロップ) は主旋律のスクリーチのリフ + 暗いアルペジオの刻み
fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n, e) = (s.at, s.bars, s.end());
    if anti_drops(p).contains(&(a, e)) {
        // アンチクライマックス: スクリーチをキックの周りに (曲ごとの 2 小節の型。根音とそのオクターブだけ)
        let i = Rng::new(p.seed, "raw-screech").below(SCREECH.len());
        b.put("screech", SCREECH[i].0, a, n);
        return;
    }
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == Part::Drop)
        .is_some_and(|x| x.at == a);
    // 暗いアルペジオ (16 分の刻み): 最後のドロップは頭から、ほかは後半から (主旋律の最高音の 8 小節ブロック・山の
    // ブロックが前ならそこから)
    let mut la = if last { a } else { a + n / 2 };
    if let Some(&c) = p.peaks.get(&a) {
        la = la.min(a + (c - a) / 8 * 8);
    }
    if let Some(c) = climax {
        la = la.min(c);
    }
    b.put("arp", p.kit.arp, la, e - la);
    b.hold("arp", "filter.cutoff", la, 2200.0);
}

/// 音程のあるパートのトラック (`Hooks::tracks`)
fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "rawstyle-sound");
    let lo = p.lead_oct;
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.8,
            mix: mix,
            predelay: 15.0,
            lowcut: 350.0,
            highcut: 7000.0
        })
    };

    // リバースベース: 歪ませた saw (euphoric より暗く小さい。低域の主役はキックの尾)
    let cut = (420.0 + 160.0 * rng.f()).round() as f32;
    b.track(
        "bass",
        synth(Some(Preset::Reese), |s| {
            adsr(s, 0.06, 0.1, 1.0, 0.012);
            s.glide = 0.0;
            s.filter.cutoff = cut;
        }),
        0.3,
        0.0,
        vec![
            fx!(Eq {
                hp: 40.0,
                mid: -2.0,
                mid_freq: 300.0
            }),
            hardclip(3.5, 0.6, 0.0),
            fx!(Eq { lp: 3500.0 }),
            sidechain(3.0, 8.0, 1.0, 60.0),
        ],
        (Follow::Root, -2),
    );

    // パッド: 暗いパッド (ヴァース・ブレイク。ドロップには置かない)
    b.track(
        "pad",
        synth(Some(Preset::DarkPad), |s| s.filter.cutoff = 1200.0),
        0.12,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0
            }),
            hall(0.35),
            duck("kick", 0.6, 0.6),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::ChordNear, 0),
    );

    // スタブ: 暗く短い saw の和音 (ブレイク・アウトロ)
    b.track(
        "chords",
        synth(Some(Preset::TechnoStab), |s| s.filter.cutoff = 1800.0),
        0.1,
        -0.15,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            sidechain(6.0, 4.0, 2.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.4,
                mix: 0.25,
                lowcut: 400.0
            }),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::Chord, 0),
    );

    // アルペジオ: 暗いプラック (ヴァースの後半・ビルド・最後のドロップの後半)
    b.track(
        "arp",
        synth(Some(Preset::Pluck), |s| {
            adsr(s, 0.001, 0.15, 0.0, 0.08);
            s.voices = 4;
            s.filter.cutoff = 1500.0;
        }),
        0.08,
        0.0,
        vec![
            fx!(Eq { hp: 350.0 }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.8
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

    // スクリーチ (主題のリフ): バンドパスの叫ぶ音 + 16 分のステップ型 LFO をカットオフへ (専用の乱数)、ハードクリップで歪ませる
    let mut s = crate::synth::Preset::base(Some(Preset::HardScreech));
    s.preset = Some(Preset::HardScreech);
    let mut alt = Rng::new(p.seed, "preset:rawstyle");
    s.filter.cutoff = (1300.0 + 700.0 * alt.f()).round() as f32;
    s.filter.reso = (0.62 + 0.15 * alt.f()) as f32;
    step::apply(&mut s, &mut Rng::new(p.seed, "step:lead"), 0.9, 0.1);
    let drive = (2.5 + 1.5 * alt.f()) as f32;
    b.track(
        "lead",
        Instrument::Synth(s),
        0.22,
        0.0,
        vec![
            fx!(Eq {
                hp: 300.0,
                mid2: 2.0,
                mid2_freq: 2500.0
            }),
            hardclip(drive, 0.55, 0.05),
            fx!(Eq { lp: 12000.0 }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            fx!(Delay {
                time: 0.5,
                feedback: 0.3,
                mix: 0.15,
                lowcut: 500.0
            }),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // アンチクライマックスのスクリーチ: 主旋律と同じ音色の頭のピッチの落ち (叫んで沈む) を 1 オクターブに深め
    // (「dying bird」)、速い揺れを大きく。音程は根音とオクターブだけ (旋律にしない)。専用の乱数
    let mut sc = crate::synth::Preset::base(Some(Preset::HardScreech));
    sc.preset = Some(Preset::HardScreech);
    let mut sr = Rng::new(p.seed, "raw-screech-sound");
    sc.filter.cutoff = (1400.0 + 800.0 * sr.f()).round() as f32;
    sc.filter.reso = (0.65 + 0.15 * sr.f()) as f32;
    sc.env2.decay = 0.25;
    for m in sc.mods.iter_mut() {
        match (m.src, m.dst) {
            (crate::synth::ModSrc::Env2, crate::synth::ModDst::Pitch) => m.depth = 12.0,
            (crate::synth::ModSrc::Lfo1, crate::synth::ModDst::Pitch) => m.depth = 0.6,
            _ => {}
        }
    }
    step::apply(&mut sc, &mut Rng::new(p.seed, "step:screech"), 0.9, 0.1);
    b.track(
        "screech",
        Instrument::Synth(sc),
        0.22,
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
            // リバーブはトラック数の上限 (共通の検査 `sound_chains`) があるので、ディレイを深めにして広がりを出す
            fx!(Delay {
                time: 0.75,
                feedback: 0.35,
                mix: 0.2,
                lowcut: 500.0
            }),
        ],
        (Follow::Root, lo),
    );

    // オクターブ上の重ね: 細いスクリーチ (左右に広げる)
    b.track(
        "lead2",
        synth(Some(Preset::HardScreech), |s| {
            s.filter.cutoff = 2600.0;
            s.filter.reso = 0.5;
            s.spread = 1.0;
        }),
        0.1,
        0.0,
        vec![
            fx!(Eq {
                hp: 600.0,
                high: -3.0,
                high_freq: 8000.0
            }),
            hardclip(2.0, 0.6, 0.0),
            sidechain(5.0, 4.0, 2.0, 150.0),
            fx!(Width { amount: 1.9 }),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの暗く短い主題): 暗めのグランドピアノ
    b.track(
        "keys",
        synth(Some(Preset::GrandPiano), |s| {
            adsr(s, 0.001, 2.0, 0.0, 0.5);
            s.voices = 8;
            s.filter.cutoff *= 0.8;
        }),
        0.4,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -3.0,
                mid2_freq: 2500.0
            }),
            fx!(Delay {
                time: 0.75,
                feedback: 0.4,
                mix: 0.25,
                lowcut: 400.0
            }),
            hall(0.4),
        ],
        (Follow::None, lo),
    );

    // ロングトーン: 暗い合唱のパッド (ビルド)
    b.track(
        "vox",
        synth(Some(Preset::ChoirPad), |s| {
            adsr(s, 0.3, 0.8, 0.85, 0.6);
            s.voices = 3;
            s.filter.cutoff *= 0.75;
        }),
        0.14,
        0.0,
        vec![fx!(Eq { hp: 300.0 }), hall(0.35)],
        (Follow::None, lo),
    );

    for &(name, text) in PATTERNS.iter().chain(SCREECH) {
        b.notes(name, text);
    }
}

/// アンチクライマックスのスクリーチの型 (2 小節。follow: root の度数、1 = 根音・8 = オクターブ上)。
/// NI の作例 (キックの MIDI を写して高く移す)・2 拍目の「dying bird」・キックの裏の合いの手・3+3+2
const SCREECH: &[(&str, &str)] = &[
    ("raw_scr_kick", "1:8 . 1 . 1 . 1 . 1 . 1 . 8 . 8:4"),
    ("raw_scr_beat2", ".:4 8 .:2 .:4 8 .:8 1 1 ."),
    ("raw_scr_off", ".:8 1 . 1 . 1 . 1 . 1 . 1 . 8 8 ."),
    (
        "raw_scr_332",
        "1:16 . . 1 . . 1 . 1:4 .:4 1:16 . . 1 . . 1 . 8:8 . 8 .",
    ),
];

const PATTERNS: &[(&str, &str)] = &[
    // 2 小節に 1 発の暗いスタブ / 8 分裏の 2 発
    (STAB, "[1 5 8]:8 .:8 .:4 .:2 .:1"),
    (STAB_OFF, ".:8 [1 5 8]:8 .:4 .:8 [1 5 8]:8 .:4"),
];

/// スクリーチのリフ: キックのリズムを高く移した型 (4 分の頭 + 8 分の裏・3+3+2、短く切る)。1 小節 2〜4 音、音域は狭く (主音の 3 つ下から
/// 5 つ上)、同じ音・隣の音が多い。1 小節の型を同じ音のまま返す
pub(crate) static RAW: Style = Style {
    cells: &[
        "x-..x-..x-.x....",
        "x---..x-..x-....",
        "x-.x-.x-........",
        "..x-..x-..x-x---",
        "x-----x-x-------",
        "x--x--x---......",
    ],
    tails: &["x-..x-.x--------", "x--x--x---------", "x-------x-------"],
    ends: &[],
    notes: (2, 4),
    strong: &[0, 8],
    max_leap: 5,
    lo: -3,
    hi: 5,
    p_app: 0.05,
    p_skip: 0.1,
    p_repeat: 0.15,
    max_run: 2,
    mutate: 0.3,
    bars: 1,
    pickup: 0.7,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.6), (4, 0.4)],
    pickup_mid: 0.25,
    contours: &[Contour::Wave, Contour::Arch],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Same, Hook, Tail],
        &[Same, Fake, Same, Tail],
        &[Same, Hook, Same, Contrast],
    ],
    figures: &[
        (Figure::Pedal, 0.25),
        (Figure::Repeat, 0.1),
        (Figure::Line, 0.5),
        (Figure::Arp, 0.15),
    ],
    p_oct: 0.1,
    leap_long: 0.2,
    step: 0.6,
    motions: &[
        (melody::Motion::Chord, 0.45),
        (melody::Motion::Common, 0.2),
        (melody::Motion::Guide, 0.35),
    ],
    motion: melody::Motion::Chord,
};
