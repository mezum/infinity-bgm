//! ジャンル rawstyle (ロウスタイル) の値 (登録簿の項目。docs/genres/rawstyle.md)
//!
//! 150〜158 BPM。主役は歪んだ硬いキック: キット `raw` (hard の変種。掃引が速く大きく、胴を強く歪ませた長い音程の尾) を
//! トラックでハードクリップ・中域の持ち上げ・軽いビットクラッシュに通す ([`mixed`])。ドロップではキックの尾の音程を
//! コードの根音と曲ごとの 2 小節の型で拍ごとに動かし (キックでベースラインを書く「ピッチング」)、ビルドの終わりは
//! 16 分のキックのロールを音程を上げながら打つ ([`rework`]・[`kick_pitch`])。
//! 上物は旋律が少なく暗い (短調・フリギア): 主題はキックのリズムを高く移したスクリーチ (`hard_screech`) のリフ。
//! ドロップは和音・パッドを置かない。多くはアンチクライマックス (キック + キックと掛け合うスクリーチ + リバースベース)、
//! クライマックスは無いか、最後の連なり・最初の連なり・前半と最後のどれか ([`anti_drops`])。ドロップの 4・8 小節の終わりにキックの変化 ([`kick_fill`])。
//! ユーザーの仕様 (docs/genres/rawstyle.md 11 章) に合わせてある。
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
    blurb: "暗く荒いハードスタイル (150〜158 BPM)\n・強く歪んだ長い尾のキックが、音程を変えてベースを弾く\n・ドロップの多くは旋律の無いアンチクライマックス (キックと叫ぶスクリーチの掛け合い)\n・クライマックスの無い曲も。置くなら前半・後半・その両方。短いモチーフを繰り返す暗いリフ",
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
    front_layer(b, p);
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

/// 構成の型 (ユーザーの仕様 1。docs/genres/rawstyle.md 11 章)
#[derive(Clone, Copy, PartialEq, Debug)]
enum RawForm {
    /// クライマックスなし (全部のドロップがアンチクライマックス)
    NoClimax,
    /// 後半にクライマックス (最後のドロップの連なりだけ)
    Late,
    /// 前半がクライマックス、後半はアンチクライマックス
    Front,
    /// 前半と最後がクライマックス、あいだはアンチクライマックス (ドロップの連なりが 3 つ以上の曲だけ。2 つ以下は後半型)。
    /// (前半型と同じ「前半・後半でメリハリ」で、最後のドロップを最も厚く保つ)
    Ends,
}

/// 構成の型の重み (ユーザーの決定 2026-12-16。docs/genres/rawstyle.md 11.6)。クライマックスなしは「割合を低くして」2 割、
/// 前半型 (クライマックス → アンチクライマックスで終わる) も作る。値は憶測: 仕様 1 の 3 つの流れ (なし・後半・前半と後半で
/// メリハリ) のうち「最後だけクライマックス」を分かりやすい展開として最も多く、前半型と前後型 (前半と最後) で「メリハリ」を分ける。
/// クライマックスなし・前半型の曲は「最後のドロップが最も厚い」などの共通の検査から外す (`tests/common.rs` の `anti_end`)
const FORMS: &[(RawForm, f64)] = &[
    (RawForm::NoClimax, 0.2),
    (RawForm::Late, 0.4),
    (RawForm::Front, 0.2),
    (RawForm::Ends, 0.2),
];

/// 曲の構成の型 (専用の乱数)
fn raw_form(p: &Plan) -> RawForm {
    *Rng::new(p.seed, "raw-form").weighted(FORMS)
}

/// アンチクライマックス (主旋律の無いドロップ) の (開始小節, 終わりの次の小節)。本当のドロップ (フェイクを除く) を
/// すぐ続くものどうしの連なり (ダブルドロップ) にまとめ、構成の型 ([`raw_form`]) でクライマックスにする連なりを決める:
/// クライマックスなしは全部、後半型は最後の連なり以外、前半型は最初の連なり以外がアンチクライマックス。
/// 前後型は最初のドロップと最後の連なり以外。連なりの中は同じ扱い (前後型の最初の連なりの 2 つ目からはアンチクライマックス) (主旋律は続くドロップを続けて作るので、アンチクライマックスのすぐ後にクライマックスを
/// 続けると頭の音が前の音を失って浮く。共通の検査 `mood_levels_keep_limits`)。ドロップが 1 つの曲は、クライマックスなし
/// の型ならアンチクライマックス、ほかはクライマックス (docs/genres/rawstyle.md 11 章)
fn anti_drops(p: &Plan) -> Vec<(u32, u32)> {
    let mut chains: Vec<Vec<&Sec>> = vec![];
    for s in p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop && s.var != crate::compose::form::Var::Fake)
    {
        match chains.last_mut() {
            Some(c) if c.last().unwrap().end() == s.at => c.push(s),
            _ => chains.push(vec![s]),
        }
    }
    let keep = match raw_form(p) {
        RawForm::NoClimax => None,
        RawForm::Late => chains.len().checked_sub(1),
        RawForm::Front => Some(0),
        RawForm::Ends => chains.len().checked_sub(1),
    };
    // 前後型の最初のクライマックスは連なりの最初のドロップだけ (クライマックスのすぐ後のアンチクライマックスは浮いた音を
    // 作らない。アンチクライマックスを減らしすぎない)
    let first = raw_form(p) == RawForm::Ends && chains.len() >= 3;
    chains
        .iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != keep)
        .flat_map(|(i, c)| {
            c.iter()
                .enumerate()
                .filter(move |(j, _)| !(first && i == 0 && *j == 0))
                .map(|(_, s)| (s.at, s.end()))
        })
        .collect()
}

/// 最後のクライマックスの (開始小節, 終わりの次の小節) (前半型は最初の連なりの最後、後半型・前後型は最後のドロップ)
fn last_climax(p: &Plan) -> Option<(u32, u32)> {
    let anti = anti_drops(p);
    p.secs
        .iter()
        .filter(|s| s.part == Part::Drop && s.var != crate::compose::form::Var::Fake)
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
        Part::Drop if s.var != crate::compose::form::Var::Fake => kick_fill(bar - s.at + 1, s.bars),
        Part::Verse if s.bars > 8 => {
            let h = s.at + s.bars / 2;
            (bar >= h && (bar - h + 1).is_multiple_of(4)).then_some(KickFill::Pitched)
        }
        _ => None,
    }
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

/// 前半型の曲の最後のクライマックス (曲の唯一の山) は、オクターブ上の重ね (`lead2`) をドロップ全体に置く (共通の処理と
/// [`climax_layer`] は半分だけ)。山を曲でいちばん厚く (ビルドの刻みより密に。共通の検査 `melody_quality`)
fn front_layer(b: &mut Builder, p: &Plan) {
    if raw_form(p) != RawForm::Front {
        return;
    }
    let Some((a, e)) = last_climax(p) else {
        return;
    };
    let inside = |c: &crate::score::Placement| c.param.is_none() && c.at.bar >= a && c.at.bar < e;
    let copies: Vec<crate::score::Placement> = b
        .tracks
        .iter()
        .filter(|t| t.name == "lead")
        .flat_map(|t| &t.clips)
        .filter(|c| {
            inside(c)
                && !crate::compose::stats::is_harm(&c.clip)
                && !crate::compose::stats::is_under(&c.clip)
        })
        .map(|c| {
            let mut c = c.clone();
            c.octave += 1;
            c
        })
        .collect();
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "lead2") else {
        return;
    };
    t.clips.retain(|c| !inside(c));
    t.clips.extend(copies);
    t.clips.sort_by(|x, y| {
        (x.at.bar, x.at.beat)
            .partial_cmp(&(y.at.bar, y.at.beat))
            .unwrap()
    });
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
            Part::Drop if s.var != crate::compose::form::Var::Fake => {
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
/// ロール。4 つ打ちのままの小節だけ。3 連は使わない)。ミッドイントロの頭にインパクト。ドロップ (フェイクを除く) の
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
    // クライマックスなしの曲は広い lead2・アルペジオがドロップに無いので、スクリーチを広げる (共通の検査 `stereo_width_and_mono`
    // の S/M)。ユーザーの仕様 (docs/genres/rawstyle.md 12 章): 芯は中央寄りに置き、広がりはディレイでも作る。帯域で分ける幅の
    // 仕組みは無いので、ユニゾンの広がり・Width は控えめにし (前は 1.0・2.3 で左右いっぱい)、低域を切った (lowcut 500 Hz)
    // 左右に跳ねるディレイを深めて中高域の広がりを足す (リバーブは 1 曲 7 本の上限に達している)
    let no_climax = raw_form(p) == RawForm::NoClimax;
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

    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
    for &(a, x, m, y) in SCREECH {
        b.notes(a, x);
        b.notes(m, y);
    }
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
