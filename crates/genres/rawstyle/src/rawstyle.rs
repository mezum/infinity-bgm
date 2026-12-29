//! ジャンル rawstyle (ロウスタイル) の値 (登録簿の項目。docs/genres/rawstyle.md)
//!
//! 150〜158 BPM。主役は歪んだ硬いキック: キット `raw` (hard の変種。掃引が速く大きく、胴を強く歪ませた長い音程の尾) を
//! トラックでハードクリップ・中域の持ち上げ・軽いビットクラッシュに通す ([`mixed`])。ドロップではキックの尾の音程を
//! コードの根音と曲ごとの 2 小節の型で拍ごとに動かし (キックでベースラインを書く「ピッチング」)、ビルドの終わりは
//! 16 分のキックのロールを音程を上げながら打つ ([`rework`]・[`kick_pitch`])。
//! 上物は旋律が少なく暗い (短調・フリギア): 主題はキックのリズムを高く移したスクリーチ (`hard_screech`) のリフ。
//! ドロップは和音・パッドを置かない。多くはアンチクライマックス (キック + キックと掛け合うスクリーチ + リバースベース)、
//! 構成は雛形 ([`FORMS`]): 1 回目のドロップはアンチクライマックス、2 回目はメロディック (クライマックス) か、アンチクライマックス ([`anti_drops`])。ドロップの 4・8 小節の終わりにキックの変化 ([`kick_fill`])。
//! ユーザーの仕様 (docs/genres/rawstyle.md 11 章) に合わせてある。
//! 3 連の格子 (euphoric のクライマックス) は使わない。土台は euphoric.rs (構成・リバースベース・`tracks` の形)

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef,
};
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::parts::rawstyle::{
    PITCH_PATTERNS, climax_layer, hardclip, hardclip_os, hs_bass,
};
use crate::compose::sound::{adsr, duck, fx, sidechain, step, synth};
use crate::compose::transition::{SPACE_BUSY, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Follow;
use crate::score::Instrument;
use crate::score::Scale::{self, *};
use crate::synth::{DrumKind, DrumKit, Preset};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("rawstyle"),
    label: "Rawstyle",
    blurb: "暗く荒いハードスタイル (150〜158 BPM)\n・強く歪んだ長い尾のキックが、音程を変えてベースを弾く\n・ドロップの多くは旋律の無いアンチクライマックス (キックと叫ぶスクリーチの掛け合い)\n・1 回目のドロップはアンチクライマックス、2 回目で短いモチーフを繰り返す暗いリフのクライマックス (無い曲も)",
    aliases: &[],
    genre: Some(Genre::Rawstyle),
    group: super::Group::Hardcore,
    seed_salt: 21,
    // ハードスタイルは約 150、NI の作例は 150〜160 (docs/new_genres.md N3.7)。euphoric (147〜153)・eurobeat・chiptune と重なる
    bpm: (150.0, 158.0),
    family: Family::Dance,
    // 暗い短調系だけ (peaktime と同じ暗いジャンルの例外。LIMITS)。おまかせの明るさが「とても暗い」の端に固まらないよう、
    // ドリア (明るさの設定の「暗い」の段) を少し混ぜる (docs/genres/rawstyle.md 16 章)
    scales: &[
        (Scale::Minor, 0.5),
        (Scale::Phrygian, 0.3),
        (Scale::Dorian, 0.2),
    ],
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
            fake: 0.0,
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
        // 区切りのフィル: 推測: キックのフィル (`kick_fill`) があるので、キックは抜かない
        fills: &[
            ("fill", 1.0),
            ("fill_1", 0.5),
            ("fill_2", 0.2),
            ("fill_332", 0.3),
        ],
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
        // 和音の停滞 (i–VI・i–VII、各和音 1〜2 小節)。後ろの 5 組は調べた定番 (docs/genres/rawstyle.md 16 章): 和声的短音階の
        // 長三和音の V (i–bVII–bVI–V の下降・i–bVI–iv–V)、bVI → V の半音の下降、根音に居座るペダル、iv–i の往復
        minor: &[
            ("1 | 1 | 6 | 6", "1 | 1 | 7 | 7"),
            ("1 | 6 | 1 | 6", "1 | 6 | 7 | 7"),
            ("1 | 1 | 4 | 4", "6 | 6 | 7 | 7"),
            ("1 | 7 | 6 | 7", "1 | 7 | 6 | 6"),
            ("6 | 6 | 1 | 1", "6 | 6 | 7 | 7"),
            ("1 | 1 | 1 | 1", "6 | 6 | 7 | 7"),
            ("1 | 7 | 6 | 5(maj)", "1 | 7 | 6 5(maj) | 1"),
            ("1 | 6 | 4 | 5(maj)", "1 | 6 | 4 5(maj) | 1"),
            ("6 | 6 | 5(maj) | 5(maj)", "6 | 6 | 5(maj) | 1"),
            ("1 | 1 | 1 | 1", "1 | 1 | 6 | 5(maj)"),
            ("1 | 4 | 1 | 4", "1 | 4 | 6 | 1"),
        ],
        major: &[
            ("1 | 1 | 4 | 4", "6 | 6 | 5 | 5"),
            ("6 | 6 | 4 | 4", "1 | 1 | 5 | 5"),
        ],
        // フリギア: 1 → ♭2 の往復 (不穏)。後ろの 3 組は ♭2 へ別の和音 (iv・bIII・bVII–bVI) から入る型 (16 章)
        phrygian: Some(&[
            ("1 | 1 | 2 | 2", "1 | 1 | 7 | 7"),
            ("1 | 2 | 1 | 2", "1 | 2 | 7 | 1"),
            ("1 | 1 | 2 | 1", "6 | 6 | 2 | 2"),
            ("1 | 4 | 2 | 2", "1 | 4 | 2 | 1"),
            ("1 | 3 | 2 | 2", "1 | 3 | 2 | 1"),
            ("1 | 7 | 6 | 2", "1 | 7 | 6 2 | 1"),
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
        // 定番 (raw) のほかは、今あるキットの一部の部品に替える (docs/genres/rawstyle.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::House, 0.88)),
                    None,
                    Some((DrumKit::House, 0.79)),
                    Some((DrumKit::House, 0.79)),
                ],
            ),
        ],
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
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)
        share: Some(&crate::compose::sound::space::ShareDef {
            // パッドは残響ごとキックで沈むので自前 (ユーザーの決定 2026-12-24: ジャンル特有の残響は自前にする)
            own: &[("pad", "reverb")],
            // 残響の比を共有の前に揃える (ユーザーの決定 2026-12-24。docs/node_graph.md 段 7)
            scale: &[("keys", 0.7, 1.0), ("lead", 0.78, 1.0)],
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
        finish: Some(finish),
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        instruments: None,
        orch: None,
    },
    space: Some(&SPACE),
    // 構成の雛形 (構成の回答 3 回目「4. Rawstyle」の表。docs/genres/rawstyle.md 14 章)。セットアップは 8 小節のドラムのまま (4 つ打ち)。
    // 2 回目のビルドの「無音 1 小節 (フェイクアウト)」のため無音は 4 拍まで
    form_templates: FORMS,
    silence_max: 4,
    ..GenreDef::DEFAULT
};

/// キット raw のキックの終点 (48 Hz) の MIDI の高さ
pub const KIT_END_MIDI: f32 = 30.64;

/// キックのハードクリップ (drive, ceiling, bias)。euphoric (2.0, 0.55, 0.08) より強く潰す
pub const KICK_CLIP: (f32, f32, f32) = (3.0, 0.5, 0.1);

/// 暗いスタブの clip の名前 (2 小節に 1 発 / 8 分裏の 2 発。follow: chord)
const STAB: &str = "raw_stab";
const STAB_OFF: &str = "raw_stab_off";

/// 主音 `root` (MIDI) から `semis` 半音の高さにキックの尾 (キットの終点) を合わせる音程 (半音、-6〜+5)
pub fn kick_tune(root: i32, semis: i32) -> f32 {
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
    t.fx.push(hardclip_os(KICK_CLIP.0, KICK_CLIP.1, KICK_CLIP.2));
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
    escalate(b, p);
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

/// アンチクライマックス (主旋律の無いドロップ) の (開始小節, 終わりの次の小節): 雛形のアンチクライマックスの行 (呼び名が
/// [`ANTI_ROW`] で始まる行。32 小節なら 16 + 16 の両方) のセクション。1 回目のドロップは必ずアンチクライマックス、2 回目は
/// 雛形で「アンチクライマックス 2」か「メロディック」(構成の回答。以前の構成の型の重みは上書き。docs/genres/rawstyle.md 14 章)
fn anti_drops(p: &Plan) -> Vec<(u32, u32)> {
    p.secs
        .iter()
        .filter(|s| s.tpl.is_some_and(|t| t.name.starts_with(ANTI_ROW)))
        .map(|s| (s.at, s.end()))
        .collect()
}

/// 最後のクライマックスの (開始小節, 終わりの次の小節) (メロディックの曲の最後のドロップ。クライマックスの無い曲は None)
fn last_climax(p: &Plan) -> Option<(u32, u32)> {
    let anti = anti_drops(p);
    p.secs
        .iter()
        .filter(|s| s.part == Part::Drop)
        .map(|s| (s.at, s.end()))
        .rfind(|x| !anti.contains(x))
}

/// ドロップ・ミッドイントロのキックの変化 (ユーザーの仕様 8: フレーズの区切り = 4・8 小節の終わり)
#[derive(Clone, Copy, PartialEq, Debug)]
enum KickFill {
    /// 4 分 3 発 + 8 分 2 発 (`raw_kick_8`)
    Eight,
    /// 4 拍目を 16 分 4 発にして尾の音程を 1 オクターブ上げていく (音程つきの連打)
    Pitched,
    /// 4 拍目を空けて次の小節の頭へリバースキックで吸い込む (溜め)
    Suck,
    /// 8 分 → 16 分のロール (`raw_kick_roll8`)。尾の音程を小節かけて 1 オクターブ上げ、次のセクションへ
    Roll,
}

/// ドロップ (`bars` 小節) の `r` 小節目 (1 始まり) のキックの変化。前半は 4 つ打ちのまま (基本の型を見せる)、前半の終わりに
/// 溜め、後半の 4 小節目に音程つきの連打、最後の小節にロール。8 の倍数の途中の小節は 8 分のフィル
fn kick_fill(r: u32, bars: u32) -> Option<KickFill> {
    if !r.is_multiple_of(4) {
        None
    } else if r == bars {
        Some(KickFill::Roll)
    } else if r == bars / 2 {
        Some(KickFill::Suck)
    } else if r.is_multiple_of(8) {
        Some(KickFill::Eight)
    } else {
        (r > bars / 2).then_some(KickFill::Pitched)
    }
}

/// セクション `s` の小節 `bar` のキックの変化 (本当のドロップと、ミッドイントロ = 16 小節のヴァースの後半の 4 小節目ごと)
fn fill_at(s: &Sec, bar: u32) -> Option<KickFill> {
    match s.part {
        Part::Drop => kick_fill(bar - s.at + 1, s.bars),
        Part::Verse if s.bars > 8 => {
            let h = s.at + s.bars / 2;
            (bar >= h && (bar - h + 1).is_multiple_of(4)).then_some(KickFill::Pitched)
        }
        _ => None,
    }
}

/// キックの尾の音程 (`tune` のオートメーション): ドロップはコードの根音 + 型で拍ごとに (クライマックスは曲ごとの 2 小節の型
/// [`PITCH_PATTERNS`]、アンチクライマックスは根音だけで、4 小節のフレーズの最後の拍を 1 オクターブ上げて次へ繋ぐ)。
/// ミッドイントロ (16 小節のヴァースの後半) はアンチクライマックスと同じ。キックの変化 ([`fill_at`]) の小節は拍の中で
/// 音程を上げる。ビルドの最後の小節 (16 分のロール) は主音から 7 半音上げていく。ほかのセクションは主音
fn kick_pitch(b: &mut Builder, p: &Plan) {
    let base = kick_tune(p.root, 0);
    let song = *Rng::new(p.seed, "raw-kick-pitch").pick(PITCH_PATTERNS);
    let anti = anti_drops(p);
    let r2 = |x: f32| (x * 100.0).round() / 100.0;
    for s in &p.secs {
        let (pat, from) = match s.part {
            Part::Drop => {
                if anti.contains(&(s.at, s.end())) {
                    (None, s.at)
                } else {
                    (Some(song), s.at)
                }
            }
            Part::Verse if s.bars > 8 => {
                b.hold("kick", "tune", s.at, base);
                (None, s.at + s.bars / 2)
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
                continue;
            }
            _ => {
                b.hold("kick", "tune", s.at, base);
                continue;
            }
        };
        // 4 小節ごとに 1 つのオートメーション (配置は 4 小節の格子の上)。拍ごとに (頭の値, 拍の終わりの値)
        for blk in (from..s.end()).step_by(4) {
            let mut v: Vec<(f32, f32)> = vec![];
            for bar in blk..(blk + 4).min(s.end()) {
                let deg =
                    crate::compose::rhythm::root_degree(&p.chords[(bar - 1) as usize]).unwrap_or(1);
                let half = ((bar - s.at) % 2 * 4) as usize;
                let fill = fill_at(s, bar);
                for j in 0..4 {
                    let st = pat.map_or(0, |pt| pt[half + j]);
                    let x = kick_tune(p.root, p.scale.semis(deg - 1 + st));
                    v.push(match fill {
                        Some(KickFill::Pitched) if j == 3 => (x, r2(x + 12.0)),
                        Some(KickFill::Roll) => {
                            (r2(x + 3.0 * j as f32), r2(x + 3.0 * (j + 1) as f32))
                        }
                        // アンチクライマックス・ミッドイントロ: 4 小節のフレーズの最後の拍をオクターブ上で次へ繋ぐ
                        None if pat.is_none() && j == 3 && bar == blk + 3 => {
                            (r2(x + 12.0), r2(x + 12.0))
                        }
                        _ => (x, x),
                    });
                }
            }
            let mut text: Vec<String> = v
                .iter()
                .enumerate()
                .map(|(j, (x, y))| format!("{j}={x} {j}.99={y}"))
                .collect();
            text.push(format!("{}={}", v.len(), v[v.len() - 1].1));
            let name = format!(
                "raw_tune_{}",
                v.iter()
                    .map(|(x, y)| if x == y {
                        x.to_string()
                    } else {
                        format!("{x}g{y}")
                    })
                    .collect::<Vec<_>>()
                    .join("_")
            );
            let c = b.env(&name, &text.join(" "), false);
            b.auto("kick", &c, blk, "tune");
        }
    }
}

/// キックのロール (`Hooks::rework`): ビルドの最後の 2 小節を 8 分 → 16 分のロールに (最後の拍の止めは残す)。ドロップと
/// ミッドイントロは 4・8 小節の終わりにキックの変化 ([`fill_at`]: 8 分のフィル・音程つきの 16 分・リバースキックの溜め・
/// ロール。4 つ打ちのままの小節だけ。3 連は使わない)。ミッドイントロの頭にインパクト。ドロップの
/// パッドを外す (アンチクライマックス: キック + スクリーチ + リバースベース)
fn rework(b: &mut Builder, p: &Plan) {
    use crate::compose::transition::{Fx, fx_at};
    let roll8 = b.notes("raw_kick_roll8", "x:8 x x x x:16 x x x x x x x");
    let roll = b.notes("raw_kick_roll", "x:16 x x x x x x x x x x x .:4");
    let eight = b.notes("raw_kick_8", "x:4 x x x:8 x");
    let p16 = b.notes("raw_kick_p16", "x:4 x x x:16 x x x");
    let suck = b.notes("raw_kick_suck", "x:4 x x .:4");
    for s in &p.secs {
        match s.part {
            Part::Build if s.bars >= 2 => {
                b.replace_bar("kick", s.end() - 2, &roll8, &["four"]);
                b.replace_bar("kick", s.end() - 1, &roll, &["four_stop"]);
            }
            Part::Drop | Part::Verse => {
                if s.part == Part::Verse && s.bars > 8 {
                    fx_at(b, Fx::Impact, s.at + s.bars / 2, 4.0);
                }
                for bar in s.at..s.end() {
                    let clip = match fill_at(s, bar) {
                        None => continue,
                        Some(KickFill::Eight) => &eight,
                        Some(KickFill::Pitched) => &p16,
                        Some(KickFill::Roll) => &roll8,
                        Some(KickFill::Suck) => &suck,
                    };
                    let placed = b.replace_bar("kick", bar, clip, &["four"]);
                    if placed && clip == &suck {
                        fx_at(b, Fx::RevKick, bar + 1, 1.0);
                    }
                }
            }
            _ => {}
        }
    }
    let drops: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop)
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
/// クライマックスは主旋律のスクリーチのリフ + 暗いアルペジオの刻み
fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n, e) = (s.at, s.bars, s.end());
    let anti = anti_drops(p);
    if anti.contains(&(a, e)) {
        // アンチクライマックス: スクリーチをキックとの掛け合いに (曲ごとの 2 小節の型。前半は根音とオクターブ、16 小節以上は
        // 後半を 2〜4 音の短い音型に変える)
        let i = Rng::new(p.seed, "raw-screech").below(SCREECH.len());
        if n >= 16 {
            let h = a + n / 2;
            b.put("screech", SCREECH[i].0, a, h - a);
            b.put("screech", SCREECH[i].2, h, e - h);
        } else {
            b.put("screech", SCREECH[i].0, a, n);
        }
        return;
    }
    let last = last_climax(p) == Some((a, e));
    // 暗いアルペジオ (16 分の刻み): 最後のクライマックスは頭から、ほかは後半から (主旋律の最高音の 8 小節ブロック・山の
    // ブロックが前ならそこから。前半型でもクライマックスがビルドより厚い。共通の検査 `melody_quality`)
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

/// ビルドのロングトーン (`vox`) の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/rawstyle.md「vox と lead2」)
const VOXES: &[crate::compose::sound::Alt] = &[
    (Preset::ChoirPad, 0.6, 0.14, |s| {
        adsr(s, 0.3, 0.8, 0.85, 0.6);
        s.voices = 3;
        s.filter.cutoff *= 0.75;
    }),
    (Preset::StringPad, 0.4, 0.184, |s| {
        adsr(s, 0.3, 0.8, 0.85, 0.6);
        s.voices = 3;
        s.filter.cutoff = 1500.0;
    }),
];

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

    // ベース (euphoric より暗く小さい。低域の主役はキックの尾): 曲ごとの系統 (`hs_bass`。euphoric と同じ 6 系統)。
    // 歪みは euphoric の 3.5 / 3 倍
    let cut = (420.0 + 160.0 * rng.f()).round() as f32;
    hs_bass(b, p, 0.3, cut, 0.06, 40.0, 3.5 / 3.0);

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
    // 系統は曲ごと (`SCREECHES`、専用の乱数)。カットオフ・レゾナンスは系統の値からの揺らぎ (hard_screech で 1300〜2000 Hz・0.62〜0.77)
    let (lp, lgain) = *crate::compose::sound::pick_timbre(
        &mut Rng::new(p.seed, "raw-lead-family"),
        "lead",
        &SCREECHES,
    );
    let mut s = crate::synth::Preset::base(Some(lp));
    s.preset = Some(lp);
    let mut alt = Rng::new(p.seed, "preset:rawstyle");
    s.filter.cutoff = (s.filter.cutoff * (0.8125 + 0.4375 * alt.f() as f32)).round();
    s.filter.reso = (s.filter.reso - 0.08 + 0.15 * alt.f() as f32).clamp(0.0, 0.9);
    step::apply(&mut s, &mut Rng::new(p.seed, "step:lead"), 0.9, 0.1);
    let drive = (2.5 + 1.5 * alt.f()) as f32;
    b.track(
        "lead",
        Instrument::Synth(s),
        0.22 * lgain,
        0.0,
        vec![
            fx!(Eq {
                hp: 300.0,
                mid2: 2.0,
                mid2_freq: 2500.0
            }),
            scr_clip(lp, drive, 0.55, 0.05),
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
    // 系統は曲ごと (主旋律とは別の専用の乱数。曲の中で 2 つのスクリーチが聴こえる)。頭の落ちを深める「dying bird」は hard_screech だけ
    let (sp, sgain) = SCREECHES[Rng::new(p.seed, "raw-screech-family").below(SCREECHES.len())];
    let mut sc = crate::synth::Preset::base(Some(sp));
    sc.preset = Some(sp);
    let mut sr = Rng::new(p.seed, "raw-screech-sound");
    sc.filter.cutoff = (sc.filter.cutoff * (0.875 + 0.5 * sr.f() as f32)).round();
    sc.filter.reso = (sc.filter.reso - 0.05 + 0.15 * sr.f() as f32).clamp(0.0, 0.9);
    if sp == Preset::HardScreech {
        sc.env2.decay = 0.25;
        for m in sc.mods.iter_mut() {
            match (m.src, m.dst) {
                (crate::synth::ModSrc::Env2, crate::synth::ModDst::Pitch) => m.depth = 12.0,
                (crate::synth::ModSrc::Lfo1, crate::synth::ModDst::Pitch) => m.depth = 0.6,
                _ => {}
            }
        }
    }
    step::apply(&mut sc, &mut Rng::new(p.seed, "step:screech"), 0.9, 0.1);
    // クライマックスなしの曲は広い lead2・アルペジオがドロップに無いので、スクリーチを広げる (共通の検査 `stereo_width_and_mono`
    // の S/M)。ユーザーの仕様 (docs/genres/rawstyle.md 12 章): 芯は中央寄りに置き、広がりはディレイでも作る。帯域で分ける幅の
    // 仕組みは無いので、ユニゾンの広がり・Width は控えめにし (前は 1.0・2.3 で左右いっぱい)、低域を切った (lowcut 500 Hz)
    // 左右に跳ねるディレイを深めて中高域の広がりを足す (リバーブは 1 曲 7 本の上限に達している)
    let no_climax = last_climax(p).is_none();
    if no_climax {
        sc.spread = 0.8;
    }
    // (ディレイの mix・feedback, Width)
    let (dmix, dfb, width) = if no_climax {
        (0.5, 0.5, 2.0)
    } else {
        (0.28, 0.4, 1.6)
    };
    b.track(
        "screech",
        Instrument::Synth(sc),
        0.22 * sgain,
        0.0,
        vec![
            fx!(Eq {
                hp: 300.0,
                mid2: 2.0,
                mid2_freq: 2500.0
            }),
            scr_clip(sp, SCREECH_DRIVE, 0.55, 0.05),
            fx!(Eq { lp: 12000.0 }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            // リバーブはトラック数の上限 (共通の検査 `sound_chains`) があるので、左右に跳ねるディレイを深めにして広げる
            // (掛け合いで空いた拍にディレイの返りが左右に残る。ユーザーの仕様 6 のディレイの掛かり方)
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

    // オクターブ上の重ね: 主旋律と同じ系統の細いスクリーチ (左右に広げる。hard_screech はバンドパスを上げて細く)
    b.track(
        "lead2",
        synth(Some(lp), |s| {
            if lp == Preset::HardScreech {
                s.filter.cutoff = 2600.0;
                s.filter.reso = 0.5;
            }
            s.spread = 1.0;
        }),
        0.1 * lgain,
        0.0,
        vec![
            fx!(Eq {
                hp: 600.0,
                high: -3.0,
                high_freq: 8000.0
            }),
            scr_clip(lp, 2.0, 0.6, 0.0),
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
    // 曲の 7 割は物理モデルのピアノ (割合は推測。docs/physical_piano.md 1.2)
    crate::compose::parts::piano::swap(b, p, "keys", 0.7, 0.84);

    // ロングトーン: 暗い合唱のパッド (ビルド)
    let (inst, vol) = crate::compose::sound::pick_alt(p, "vox", VOXES);
    b.track(
        "vox",
        inst,
        vol,
        0.0,
        vec![fx!(Eq { hp: 300.0 }), hall(0.35)],
        (Follow::None, lo),
    );

    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
    for &(a, x, m, y) in SCREECH {
        b.notes(a, x);
        b.notes(m, y);
    }
}

/// スクリーチの系統 (プリセット, 音量の倍率)。主旋律 (`lead`・`lead2`) とアンチクライマックス (`screech`) で別々に曲ごとに選ぶ
/// (docs/genres/rawstyle.md 15 章): 頭が上から落ちる hard_screech・下からしゃくり上げる・FM・長く落ちる yelp・声のような開閉・
/// 1 オクターブ上の saw の重ね。倍率は同じフレーズのソロの RMS を hard_screech に揃える値 (検査 `rawstyle_screech_families`)
pub const SCREECHES: [(Preset, f32); 6] = [
    (Preset::HardScreech, 1.0),
    (Preset::RawRiseScreech, 1.07),
    (Preset::RawFmScreech, 1.14),
    (Preset::RawYelpScreech, 1.06),
    (Preset::RawWahScreech, 1.48),
    (Preset::RawOctScreech, 1.02),
];

/// 2 回目の山 (雛形の 1 回目のアンチクライマックスより後の本当のドロップ) でキックとスクリーチの歪みを強める量 (hardclip の drive に足す)。
/// 構成の回答 (docs/genres/rawstyle.md 14 章): 2 回目の山は歪みを増やして破壊力を上げる。値は**憶測**
const ESCALATE: (f32, f32) = (1.0, 1.5);

/// 2 回目の山のキック・スクリーチの歪みを強め、区間の後で戻す (`mixed`)
fn escalate(b: &mut Builder, p: &Plan) {
    for s in p.secs.iter().filter(|s| {
        s.part == Part::Drop && s.tpl.is_some_and(|t| t.name != "アンチクライマックス 1")
    }) {
        for (name, base, add) in [
            ("kick", KICK_CLIP.0, ESCALATE.0),
            ("screech", SCREECH_DRIVE, ESCALATE.1),
        ] {
            b.hold(name, "fx.hardclip.drive", s.at, base + add);
            if s.end() <= p.bars {
                b.hold(name, "fx.hardclip.drive", s.end(), base);
            }
        }
    }
}

/// アンチクライマックスのスクリーチの歪み (hardclip の drive)
const SCREECH_DRIVE: f32 = 3.5;

/// スクリーチの歪み: FM のスクリーチだけ 4 倍 (ほかの系統は付けても外しても折り返しが変わらなかった。
/// docs/sound_baseline.md「発振器の折り返し」)
fn scr_clip(p: Preset, drive: f32, ceiling: f32, bias: f32) -> crate::fx::FxSpec {
    if p == Preset::RawFmScreech {
        hardclip_os(drive, ceiling, bias)
    } else {
        hardclip(drive, ceiling, bias)
    }
}

/// 主旋律のまとまり (スクリーチ) のシンセは内側 4 倍で回す (`Hooks::finish`。発振器の折り返しを減らす。
/// docs/sound_baseline.md「発振器の折り返し」)
fn finish(s: &mut crate::score::Draft, _p: &Plan) {
    crate::compose::sound::oversample_leads(s);
}

/// アンチクライマックスのスクリーチの型 (2 小節。follow: root の度数、1 = 根音・2 / 3 = スケールの 2 度・3 度上・
/// 8 = オクターブ上)。(前半の名前, 前半, 後半の名前, 後半)。どれもキックとの掛け合い (ユーザーの仕様 5): 小節の前半の
/// 1〜2 拍でスクリーチが鳴り (キックと同時の頭・8 分裏・キックのあいだ)、後半の 2 拍はキックだけ (4 拍目の裏の
/// 合いの手を除く)。前半は根音とオクターブ、後半は 2 度・3 度を混ぜた 2〜4 音の短い音型 (仕様 6)。
/// NI の作例 (キックの MIDI を写して高く移す)・2 拍目の「dying bird」・キックの裏の合いの手・3+3+2 が元
const SCREECH: &[(&str, &str, &str, &str)] = &[
    (
        "raw_scr_kick",
        "1:8 . 1 . .:2 1:8 . 8 . .:4 .:8 8",
        "raw_scr_kick_m",
        "1:8 . 3 . .:2 1:8 . 8 . .:4 .:8 3",
    ),
    (
        "raw_scr_beat2",
        ".:4 8 .:2 .:4 8 .:8 1 1 .",
        "raw_scr_beat2_m",
        ".:4 8 .:2 .:4 8 .:8 2 1 .",
    ),
    (
        "raw_scr_off",
        ".:8 1 . 1 .:2 .:8 1 . 1 .:4 .:8 8",
        "raw_scr_off_m",
        ".:8 1 . 3 .:2 .:8 2 . 1 .:4 .:8 8",
    ),
    (
        "raw_scr_332",
        "1:16 . . 1 . . 1 . .:2 1:16 . . 1 . . 8 . .:2",
        "raw_scr_332_m",
        "1:16 . . 3 . . 1 . .:2 1:16 . . 2 . . 8 . .:2",
    ),
];

const PATTERNS: &[(&str, &str)] = &[
    // 2 小節に 1 発の暗いスタブ / 8 分裏の 2 発
    (STAB, "[1 5 8]:8 .:8 .:4 .:2 .:1"),
    (STAB_OFF, ".:8 [1 5 8]:8 .:4 .:8 [1 5 8]:8 .:4"),
];

/// スクリーチのリフ: キックのリズムを高く移した型 (4 分の頭 + 8 分の裏・3+3+2、短く切る)。1 小節 2〜3 音 (ユーザーの仕様 9: 音数を
/// 絞って隙間を残す)、音域は狭く (主音の 3 つ下から 5 つ上)、同じ音・隣の音が多い。2 小節のモチーフを同じ音のまま返す (Hook)
pub static RAW: Style = Style {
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
    notes: (2, 3),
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
    // 2 小節の短いモチーフの反復 (ユーザーの仕様 9: 音数を抑えて短く刻み、繰り返す。4 単位 = 2 小節のモチーフ)。
    // 1 小節のモチーフ (8 単位) は共通の検査 `melody_quality` の最頻リズムの割合 (0.5 以下) に当たる
    forms: &[
        &[Same, Hook, Hook, Tail],
        &[Same, Hook, Fake, Tail],
        &[Same, Hook, Hook, Hook, Fake, Hook, Hook, Tail],
        &[Same, Hook, Hook, Hook, Same, Hook, Hook, Tail],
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

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章)。型の表は多めの土台 (`SPACE_BUSY`)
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

use crate::compose::form::{FormSec, FormTemplate};

const S: FormSec = FormSec::DEFAULT;

/// 雛形のアンチクライマックスの行の呼び名の頭 ([`anti_drops`] が読む)
const ANTI_ROW: &str = "アンチクライマックス";

/// 構成の雛形 (構成の回答 3 回目「4. Rawstyle」の表のとおり)。型 1 (約 85 %) だけなので 100 %。ダーク・イントロはキックと
/// スクリーチの今のヴァース ([`verse`]。16 小節なら後半がミッドイントロ) として読む。ビルドの「4 小節 (2 割)」は 4 小節のセクション
/// (段 C) まで 8 小節だけ。「8〜16 小節ごとのキックの音色の切り替え」は今のキックの変化 ([`kick_fill`]: 8 小節目の溜めとリバース
/// キック、16 小節目のロール) のまま。2 回目のドロップの「アンチクライマックス 2 (またはメロディック)」は雛形を 2 つに分け、
/// アンチクライマックス 2 (= クライマックスの無い曲) は以前のユーザーの決定の 2 割を仮に保つ (**憶測**。docs/genres/rawstyle.md 14 章の問)
macro_rules! raw_form {
    ($drop2:expr) => {
        &[
            FormSec {
                part: Part::Verse,
                name: "ダーク・イントロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 4),
                ..S
            },
            // ドロップ頭の 1〜2 拍の無音 (以前の確率 0.4)
            FormSec {
                part: Part::Build,
                name: "ショート・ビルド",
                bars: &[(8, 1.0)],
                energy: (4, 4),
                gap: 0.4,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "アンチクライマックス 1",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイク (ダーク / シネマ)",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 2),
                ..S
            },
            // 無音 1 小節 (フェイクアウト)
            FormSec {
                part: Part::Build,
                name: "ビルドアップ",
                bars: &[(8, 1.0)],
                energy: (4, 4),
                gap: 1.0,
                gap_beats: &[(4, 1.0)],
                ..S
            },
            $drop2,
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                ..S
            },
        ]
    };
}

const FORMS: &[FormTemplate] = &[
    // 2 回目のドロップがメロディック (クライマックス)
    FormTemplate {
        weight: 0.8,
        arc: Arc::Two,
        secs: raw_form!(FormSec {
            part: Part::Drop,
            name: "メロディック (ドロップ 2)",
            bars: &[(32, 0.7), (16, 0.3)],
            energy: (5, 5),
            ..S
        }),
    },
    // 2 回目のドロップもアンチクライマックス (クライマックスの無い曲)
    FormTemplate {
        weight: 0.2,
        arc: Arc::Two,
        secs: raw_form!(FormSec {
            part: Part::Drop,
            name: "アンチクライマックス 2",
            bars: &[(32, 0.7), (16, 0.3)],
            energy: (5, 5),
            ..S
        }),
    },
];
