//! ジャンル electro-house (エレクトロハウス) の値 (登録簿の項目。docs/genres/electro-house.md)
//!
//! 126〜130 BPM。構成・ビルド・変わり目は big room (bigroom.rs) を土台にし、ドロップの主役をリードから
//! **歪んだノコギリ波のミッドベースのリフ** に替える: 主旋律のトラック `lead` をミッドベース (`dirty_mid_bass` を
//! drive → hardclip で歪ませる。1 オクターブ下の矩形で胴を中低域に寄せる) にし、主題をベースのリフ (16 分のシンコペーション・同音・
//! オクターブ) にする。低域は別のトラック (`bass` = サブ) に任せる。フリギアの曲は 1→♭2 の和音の動き

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo,
    Motion, OFF2, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef,
};
use crate::compose::backing::turn_riff;
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::sound::{adsr, duck, fx, sidechain, synth};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Placement, Pos};
use crate::synth::{
    DrumKind, DrumKit, EnvParams, FilterMode, LfoParams, ModDst, ModRoute, ModSrc, Preset,
    SynthParams, Wave,
};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("electro-house"),
    label: "Electro House",
    blurb: "歪んだベースが主役のハウス (126〜130 BPM)\n・ドロップは、歪んだミッドベースのリフ\n・暗めの短調\n・ビルドで溜めて、一気に落とす",
    aliases: &["electrohouse"],
    genre: Some(Genre::ElectroHouse),
    group: super::Group::Bass,
    seed_salt: 15,
    bpm: (126.0, 130.0),
    family: Family::Dance,
    // 短調・フリギア (1→♭2)・ドリアが主、ミクソリディアで少し明るい曲も。暗いジャンルの例外 (peaktime と同じ。
    // 短調系の上限は tests/genre/electro_house.rs の LIMITS)
    scales: &[
        (Scale::Minor, 0.55),
        (Scale::Phrygian, 0.2),
        (Scale::Dorian, 0.15),
        (Scale::Mixolydian, 0.1),
    ],
    // 明るさの設定ではリディアまで (とても明るいで長調と分ける。big room と同じ)
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.2,
    themes: &[("cyber", 3.0), ("action", 2.0), ("festival", 1.5)],
    feel_energy: 0.6,
    theme: melody::ThemeDef {
        style: &ELECTRO,
        mid: melody::CAD_HALF,
        end: melody::CAD_TONIC,
        qa: 0.0,
        line: melody::Line {
            arc: 0.6,
            gap_fill: 0.6,
        },
        // 2 回目以降のドロップの後半 4 小節を、食いか応答で変える (docs/melody_issues_plan.md M5)
        drop_vary: &[
            (crate::compose::melody::DropVary::Keep, 0.2),
            (crate::compose::melody::DropVary::Push, 0.5),
            (crate::compose::melody::DropVary::Answer, 0.3),
        ],
        // 頭の小節のリズムを散らす型 (docs/melody.md 6.25): トレシーロの倍 (3+3+3+3+2+2)・3+3+2 の並べ替え・3 つ組の並びの 1 か所だけ 4 の形。4 つ打ちに 3 つ組を重ねるリフからの類推
        grids: &[
            "x-.x-.x-.x-.x-x-",
            "x-x-.x-.x-..x---",
            "x-x-.x-.x-x-.x-.",
            "x-.x-x-.x-.x-x-.",
            "x-.x-.x-x-x-x---",
            "..x-.x-.x-x-.x-.",
            "x-.x-..x-.x-.x-.",
            "x-.x-.x-.x-..x-.",
        ],
        ..melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::DropBreak,
        intro: (0.3, 0.5, 0.2),
        // ドロップの直前の無音 (1〜2 拍)
        gap: 0.6,
        gap_fills: &[
            (GapFill::Snare, 0.4),
            (GapFill::Kick, 0.3),
            (GapFill::Swell, 0.3),
        ],
        // ギャップのフィルの吸い込みは半拍以上 (4 小節のビルドの後で 16 分のリバースシンバルが出た。`rev_crash_lengths`)
        long_swell: true,
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.35),
                (Arc::Three, 0.2),
                (Arc::Early, 0.2),
                (Arc::Rising, 0.25),
            ],
            verse16: 0.4,
            // 長いビルド (16 小節が多い)・ダブルドロップあり
            build16: 0.6,
            fake: 0.0,
            double: 0.35,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.1,
            // ブレイクは短く (8 が主)
            valleys: &[
                (Valley::Br8, 0.45),
                (Valley::Br16, 0.15),
                (Valley::Groove8, 0.3),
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
        // サブ: ルートとオクターブのシンコペーション (エレクトロ) が主。ミッドベースのリフの下を支える
        bass: &["bass_electro", "bass_electro", "bass_dot8", "bass_off16"],
        sparse: &["bass_off", "bass_dot8", "bass_gallop16"],
        dense: ("bass_electro", "bass_dot8"),
        fill: 0.35,
        accent_scale: 1.0,
        // 区切りのフィル: 推測
        fills: &[
            ("fill", 0.3),
            ("fill_cut", 0.35),
            ("fill_snt", 0.35),
            ("fill_1", 0.4),
            ("fill_2", 0.2),
            ("fill_332", 0.4),
        ],
        accents: &[("332", 0.35), ("stop", 0.35), ("8th", 0.3)],
        drums: Some([HAT16, HAT8, CLAP, OFF2, &["perc_tribal"]]),
        setup_bass: "bass_off",
        chords: &["eh_stab", "eh_stab332"],
        arp: &["arp_oct", "arp_up"],
        perc: &["perc_tribal"],
        intro_bass: &[("bass_off", 0.5), ("bass_off16", 0.5)],
    },
    harmony: HarmonyDef {
        // ドロップは和音の停滞 (1〜2 和音)
        hook_shapes: &[("slow", 0.5), ("loop", 0.5)],
        colors: &[
            ("borrowed iv", 0.3),
            ("borrowed bVI-bVII", 0.3),
            ("secondary dominant", 0.2),
            ("dorian IV", 0.2),
        ],
        dim: 0.0,
        sus: 0.45,
        builds: &[
            // (リディアの 4 は減三和音になるので subdominant hold は使わない)
            ("rising", 0.15),
            ("tonic pedal", 0.2),
            ("hold", 0.15),
            ("drop loop", 0.15),
            ("short loop", 0.15),
            ("accel", 0.1),
            ("descending", 0.05),
            ("contrast", 0.05),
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
        // i–VI–VII–i・i–iv–VI–V 系と、i の停滞
        minor: &[
            ("1 | 6 | 7 | 1", "1 | 6 | 7 | 7"),
            ("1 | 1 | 6 | 7", "1 | 1 | 6 7 | 1"),
            ("1 | 4 | 6 | 7", "1 | 4 | 6 | 1"),
            ("1 | 1 | 1 | 7", "1 | 1 | 6 | 7"),
        ],
        // 長調 (明るさの設定のとき): big room と同じ (長調の 7 は減三和音になるので使わない)
        major: &[
            ("1 | 1 | 1 | 4", "1 | 1 | 4 5 | 1"),
            ("1 | 3 | 6 | 4", "1 | 3 | 4 5 | 1"),
        ],
        // フリギア: 1→♭2 (II) の不穏な動き
        phrygian: Some(&[
            ("1 | 2 | 1 | 2", "1 | 2 | 1 | 1"),
            ("1 | 1 | 2 | 2", "1 | 1 | 2 | 1"),
            ("1 | 1 | 1 | 2", "1 | 1 | 7 | 2"),
        ]),
        mixolydian: Some(&[
            ("1 | 1 | 7 | 7", "1 | 1 | 4 | 4"),
            ("1 | 1 | 4 | 4", "1 | 1 | 7 | 1"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::House,
        // 909 が定番。big room の厚いクラップと、707 のハット (docs/genres/electro-house.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [None, Some((DrumKit::Bigroom, 1.08)), None, None, None],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    None,
                    Some((DrumKit::Tr707, 1.17)),
                    Some((DrumKit::Tr707, 1.17)),
                ],
            ),
        ],
        kick_tune: KickTune::Pick(&[-1.0, 0.0, 0.0, 1.0]),
        chimes: (12, 26.0, -2.0, 0.9, 0.35),
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-3.0),
                decay: Some(0.4),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-2.0),
                tone: Some(0.5),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(2.0),
                tone: Some(0.6),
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
            hat_tone: 0.7,
            hat_vol: 0.17,
            hat_lp: 0.0,
            ohat_vol: 0.18,
            notch: false,
        },
        ghost: true,
        // ミッドベースは 2 声 (ドロップのハモリ)。5 度・4 度下を先に (パワーコード風)
        lead_harm: Some(&[-4, -3, -5, -2]),
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)。ホールは前の主旋律・鍵盤の長さ (2.5 秒前後) に
        share: Some(&crate::compose::sound::space::ShareDef {
            hall: 0.5,
            scale: &[
                ("lead", 0.6, 1.0),
                ("keys", 0.8, 1.0),
                ("clap", 0.6, 1.0),
                ("snare", 0.7, 1.0),
                ("vox", 0.75, 1.0),
                ("chords", 1.0, 1.5),
            ],
            ..crate::compose::sound::space::ShareDef::STD
        }),
        tape: 0.2,
        last_note: (0.8, &[("vox", 0.4), ("lead", 0.3), ("snare", 0.3)]),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        // ビルドはスネアロールとライザーに場所を空ける
        build_arp: false,
        fall: true,
        bridge_arp: false,
        break_hat: false,
        build_lead: true,
        verse_tease: Tease::HalfTime,
        // 山のブロックはシェイカーの 16 分を足す (16 分のグルーヴ)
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
    // スタブ中心: ヴァースは 3+3+2・8 分裏、ドロップは付点 8 分・3+3+2 (ミッドベースの隙間に短く)
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.4),
            (("stab332", super::Block), 0.35),
            (("off8", super::Block), 0.25),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.5),
            (("dot8", super::Block), 0.25),
            (("charleston", super::Block), 0.25),
        ],
        anticipate: 0.15,
        arp: &[(("oct", 16), 0.5), (("up", 16), 0.5)],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 0.5,
    space: Some(&SPACE),
    // 構成の雛形 (docs/genres/electro-house.md 13 章)。無音は「無音ストップ」の長さが書かれていないので 2 拍まで (既定)
    form_templates: FORMS,
    ..GenreDef::DEFAULT
};

/// ドロップの上物 (`Hooks::drop`): パッドを外し、短いスタブだけを薄く (ミッドベースのリフが主役)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, _cb: Option<u32>) {
    let t = b.tracks.iter_mut().find(|t| t.name == "pad").unwrap();
    t.clips.retain(|c| c.param.is_some() || c.at.bar != s.at);
    b.put("chords", p.kit.chords, s.at, s.bars);
    b.hold("chords", "filter.cutoff", s.at, 1400.0);
}

/// リフの出だしの度数の重み ([`turn_riff`]。型の中の度数だけ。配分は推測)
const RIFF_START: &[(i32, f64)] = &[(1, 0.5), (8, 0.5)];

/// ドロップのリフ (1 小節、16 分 16 個)。度数は曲の主音・オクターブと、つなぎの 7 度だけ (和音が動いても同じ音のまま繰り返す。
/// 5 度は VI・♭II の和音と半音でぶつかるので使わない)。3+3+2 のシンコペーション・裏の食い・オクターブの跳ね・止め。
/// 1 小節に 4〜6 音。docs/genres/electro-house.md 11 章
const RIFF: &[(&str, &str)] = &[
    ("eh_riff_332", "1:8 .:16 8:8 .:16 1:8 1:8 .:16 8:8 .:16 7:8"),
    (
        "eh_riff_push",
        ".:16 1:8 .:16 1:8 8:8 .:16 1:8 .:16 8:8 .:16 .:16",
    ),
    ("eh_riff_oct", "1:8 8:16 .:16 1:8 .:8 1:8 8:16 .:16 7:8 .:8"),
    ("eh_riff_stop", "1:8 .:16 1:8 .:16 8:8 .:4 7:8 .:8"),
];

/// 最後でないドロップの頭 8 小節の和音の合いの手 (4 小節): 2 小節目の 1 拍目の裏と 4 小節目の小節末に 16 分の単発。
/// docs/genres/electro-house.md 12 章 (仕様 4)
const STAB_HITS: (&str, &str) = (
    "eh_stab_hits",
    ".:1 .:8 [1 3 5]:16 . .:2 .:4 .:1 .:2 .:4 .:8 [1 3 5]:16 .",
);

/// ドロップのリフ (`Hooks::mixed`): 最後でないドロップの行 (雛形の行。32 小節の行は 16 + 16 で 1 つ) では、前半 8 小節の主題
/// (`lead`・ハモリ) とオクターブ上の重ね (`lead2`) を外し、代わりに曲ごとに 1 つ選んだ 1 小節のリフ ([`RIFF`]) を同じミッドベースで
/// 繰り返す (トラック `stab_loop`)。主題は 9 小節目から入り、最後のドロップの行は頭から主題。主題とリフは
/// 同時に鳴らさない (ミッドベースが 2 本重なると濁る)。和音のスタブ (`chords`) も主題と一緒に後半から入る (8 小節ごとに
/// 要素を足す)。tech-house の `drop_hook` と同じ規則
fn drop_riff(b: &mut Builder, p: &Plan) {
    let (name, text) = *Rng::new(p.seed, "electro-house-riff").pick(RIFF);
    // フリギアの曲はつなぎを 7 度でなく ♭2 に (スケール内。この時代のエレクトロハウスの半音上の動き。仕様 3 の
    // 「フラット 7 度、フラット 2 度など」)
    let (name, text) = &if p.scale == Scale::Phrygian {
        turn_riff(
            p,
            &format!("{name}_b2"),
            &text.replace("7:", "2:"),
            RIFF_START,
        )
    } else {
        turn_riff(p, name, text, RIFF_START)
    };
    let riff = b.notes(name, text);
    b.notes(STAB_HITS.0, STAB_HITS.1);
    // 最後でないドロップの行の頭 8 小節 (32 小節の行も頭 8 小節だけ。docs/genres/electro-house.md 13 章)。型 1 のドロップ 2
    // (最後の行) も 32 小節なら頭 8 小節はリフ (音色の切り替えの型を変える。14 章)。16 小節のドロップ 2 は頭から主題のまま
    // (前半 8 小節をリフにすると曲の最後の山の主題が 8 小節だけになり、頂点の sus が主題の無い所に残る。`mood_levels_keep_limits`)
    let rows = crate::compose::form::drop_rows(p);
    let name_at = |a: u32| {
        p.secs
            .iter()
            .find(|s| s.at == a)
            .and_then(|s| s.tpl)
            .map(|t| t.name)
    };
    let bare: Vec<(u32, u32)> = rows
        .iter()
        .enumerate()
        .filter(|&(i, r)| i + 1 < rows.len() || (name_at(r.0) == Some(DROP2) && r.2 - r.0 >= 32))
        .map(|(_, &(a, _, e))| (a, e.min(a + 8)))
        .collect();
    let cx = complextro(b, p, text);
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| ["lead", "lead2"].contains(&t.name.as_str()))
    {
        t.clips.retain(|c| {
            c.param.is_some() || !bare.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
    for (a, e) in bare {
        // 和音のスタブは後半から。頭 8 小節は 2 小節に 1 発の合いの手だけ (2 小節目の 1 拍目の裏・4 小節目の小節末)。
        // 鳴る小節を半分に抑えて、主題の最高音のある後半が前半より薄くならないようにする (`climax_alignment`)
        crate::compose::parts::hard_techno::clear_notes(b, "chords", a, e);
        b.put("chords", STAB_HITS.0, a, e - a);
        // 型 1 のドロップ 1 / 2 はリフの音を 3 つの音色のトラックへ振り分ける (コンプレクストロ)。ほかは 1 本のミッドベース
        let clips: Vec<(&str, String, u32)> = match (name_at(a), &cx) {
            (Some(DROP1), Some(c)) => c.0.clone(),
            (Some(DROP2), Some(c)) => c.1.clone(),
            _ => vec![("stab_loop", riff.clone(), 1)],
        };
        for (track, clip, period) in clips {
            b.place(
                track,
                Placement {
                    clip,
                    at: Pos::bar(a),
                    loops: (e - a) / period,
                    transpose: 0,
                    octave: p.lead_oct,
                    follow: Follow::None,
                    param: None,
                    ahead: 0.0,
                },
            );
        }
    }
}

/// 型 1 のドロップの行の呼び名 ([`drop_riff`] がコンプレクストロの切り替えを置く)
const DROP1: &str = "ドロップ 1 (暴れるベース)";
const DROP2: &str = "ドロップ 2 (バリエーション)";

/// 音色の切り替えの型 (4 区切り。0 = ミッドベースのソー波 `stab_loop`、1 = FM のグロウル `stab_growl`、2 = シンクのプラック `stab_pluck`)。
/// A-B-A-C などの掛け合い
const SWITCH: &[[usize; 4]] = &[
    [0, 1, 0, 2],
    [0, 2, 0, 1],
    [0, 1, 2, 1],
    [0, 1, 1, 2],
    [0, 2, 1, 2],
];
/// 切り替えの単位 (拍) と重み (回答では 1〜2 拍ごと。2 拍と 1 小節を半分ずつは憶測。1 拍は 1 区切り 1 音前後になり細切れなので入れない)
const SWITCH_UNIT: &[(u32, f64)] = &[(2, 0.5), (4, 0.5)];
/// 切り替えの音色のトラック
const SWITCH_TRACKS: [&str; 3] = ["stab_loop", "stab_growl", "stab_pluck"];

/// コンプレクストロの切り替え (docs/genres/electro-house.md 14 章): 型 1 の曲だけ、1 小節のリフ `text` の音を、曲ごとに選んだ単位
/// ([`SWITCH_UNIT`]) で区切り、型 ([`SWITCH`]) どおりに 3 つの音色のトラックへ振り分けた clip を作る (音程・リズムは同じ。
/// 鳴らすトラックだけ変える)。型 4 区切りの長さ (2 拍なら 2 小節、1 小節なら 4 小節) で繰り返す。ドロップ 2 はドロップ 1 と別の型。
/// 返すのは (ドロップ 1, ドロップ 2) の (トラック, clip, 小節数) の並び。型 1 でなければ None (トラックも足さない)
#[allow(clippy::type_complexity)]
fn complextro(
    b: &mut Builder,
    p: &Plan,
    text: &str,
) -> Option<(
    Vec<(&'static str, String, u32)>,
    Vec<(&'static str, String, u32)>,
)> {
    if !p
        .secs
        .iter()
        .any(|s| s.tpl.is_some_and(|t| t.name == DROP1))
    {
        return None;
    }
    let mut rng = Rng::new(p.seed, "electro-house-complextro");
    let unit = *rng.weighted(SWITCH_UNIT);
    let i = rng.below(SWITCH.len());
    let j = (i + 1 + rng.below(SWITCH.len() - 1)) % SWITCH.len();
    // リフの音 (16 分の位置, 長さ, 字句)。長さの無い字句は直前の長さ
    let mut notes = vec![];
    let (mut at, mut len) = (0u32, 4u32);
    for tok in text.split_whitespace() {
        let (x, d) = tok.split_once(':').unwrap_or((tok, ""));
        if !d.is_empty() {
            len = 16 / d.parse::<u32>().expect("リフの長さ");
        }
        notes.push((at, len, x));
        at += len;
    }
    complextro_tracks(b, p.lead_oct);
    let mut make = |k: usize| {
        let bars = unit; // 4 区切り × unit 拍 = unit 小節
        SWITCH_TRACKS
            .iter()
            .enumerate()
            .map(|(t, &track)| {
                let body: Vec<String> = (0..bars)
                    .flat_map(|bar| {
                        notes.iter().map(move |&(at, len, x)| {
                            let slot = ((bar * 16 + at) / (unit * 4)) as usize % 4;
                            let x = if SWITCH[k][slot] == t { x } else { "." };
                            format!("{x}:{}", 16 / len)
                        })
                    })
                    .collect();
                let name = format!("eh_cx{k}_{unit}_{track}");
                (track, b.notes(&name, &body.join(" ")), bars)
            })
            .collect::<Vec<_>>()
    };
    Some((make(i), make(j)))
}

/// コンプレクストロの音色のトラック (トラックの並びの最後。描画の乱数の番号をずらさない)。いまのミッドベース `stab_loop` に、
/// melodic-dubstep の応答のベース (FM のグロウル) と、ハードシンクのプラックを足す。低域はサブ (`bass`) 1 本のまま。左右に振り分ける (`sound::place`)
fn complextro_tracks(b: &mut Builder, lo: i32) {
    b.track(
        "stab_growl",
        synth(Some(Preset::FmBass), |s| {
            (s.fm_ratio, s.fm_index, s.sub) = (1.0, 2.0, 0.0);
            (s.glide, s.decay, s.sustain, s.release) = (0.03, 0.3, 0.85, 0.06);
            // ユニゾン 2 を左右に (曲全体の S/M。単音のままでは横が出ない)
            (s.unison, s.detune, s.spread) = (2, 0.06, 1.0);
            (s.filter.mode, s.filter.cutoff, s.filter.reso) = (FilterMode::Bp, 750.0, 0.55);
            (s.filter.lfo_depth, s.filter.lfo_period) = (1.4, 0.5);
            s.lfo1 = LfoParams {
                sync: 0.25,
                ..Default::default()
            };
            s.mods.push(ModRoute {
                src: ModSrc::Lfo1,
                dst: ModDst::Fm,
                depth: 2.5,
            });
            s.mods.push(ModRoute {
                src: ModSrc::Lfo1,
                dst: ModDst::Cutoff,
                depth: 0.8,
            });
        }),
        0.3,
        -0.35,
        vec![
            fx!(Drive {
                amount: 3.5,
                mix: 0.6
            }),
            fx!(Eq {
                hp: 150.0,
                lp: 4500.0,
                mid2: -3.0,
                mid2_freq: 2500.0,
                high: -4.0,
                high_freq: 5000.0
            }),
            sidechain(8.0, 8.0, 1.0, 100.0),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::None, lo),
    );
    crate::compose::parts::sync_pluck::sync_pluck(
        b,
        "stab_pluck",
        0.32,
        0.35,
        vec![
            fx!(Eq {
                hp: 150.0,
                lp: 7000.0,
                mid2: 2.0,
                mid2_freq: 1500.0
            }),
            fx!(Drive {
                amount: 2.0,
                mix: 0.4
            }),
            sidechain(8.0, 8.0, 1.0, 100.0),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::None, lo),
    );
}

/// ギャップの後の仕上げ (`Hooks::mixed`): ドロップのリフと、ドロップ 2 の後半のライド
fn mixed(b: &mut Builder, p: &Plan) {
    drop_riff(b, p);
    // 型 1 のドロップ 2 の後半 (回答では後半 16 小節に一番目立つ高音のリードやライドを足す。高域のリードは今の
    // 1 オクターブ上の重ね `lead2`)。最後にギャップがあればその小節は置かない
    let spans: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter_map(|s| {
            let (_, mid, _) = crate::compose::form::half_of(p, s)?;
            let a = mid.max(s.at);
            let e = s.end() - matches!(s.var, crate::compose::form::Var::Gap(_)) as u32;
            (a < e).then_some((a, e - a))
        })
        .collect();
    crate::compose::parts::house_ride::drop_ride(b, &spans);
}

/// ミッドベースの歪み: 前段の tanh (`drive`) で倍音を足し、`hardclip` で頭を潰す (今のエフェクトの組み合わせ。
/// `drive` の形の追加は要らなかった)
fn hardclip(drive: f32, ceiling: f32) -> FxSpec {
    crate::compose::parts::rawstyle::hardclip(drive, ceiling, 0.0)
}

/// サブの候補: (重み, 音量, 変え方)。先頭が定番。どれも `sub_bass` (1 声・広がり 0) で、倍音の量と頭だけが違う
/// (docs/genres/electro-house.md 17 章)
type Sub = (f64, f32, fn(&mut SynthParams));
const SUBS: &[Sub] = &[
    // 丸いサイン
    (0.5, 0.27, |s| adsr(s, 0.003, 0.2, 0.8, 0.05)),
    // 三角波: 倍音が少しあり、小さいスピーカーでも輪郭が出る
    (0.25, 0.349, |s| {
        adsr(s, 0.003, 0.2, 0.8, 0.05);
        s.osc = Wave::Triangle;
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 300.0);
    }),
    // 打撃: 頭の音程が 1 オクターブ上から落ち、胴は早く引く
    (0.25, 0.335, |s| {
        adsr(s, 0.002, 0.14, 0.6, 0.04);
        s.env2 = EnvParams {
            attack: 0.001,
            decay: 0.03,
            sustain: 0.0,
            release: 0.05,
        };
        s.mods.push(route(ModSrc::Env2, ModDst::Pitch, 12.0));
    }),
];

/// ミッドベース (`lead`・`stab_loop`) の候補: (重み, 音量, 変え方)。先頭が定番。どれも `dirty_mid_bass` (1 オクターブ下の矩形の胴) と
/// 同じチェーンで、曲ごとのカットオフ・LFO の周期を入れた後に掛ける (17 章)
type Mid = (f64, f32, fn(&mut SynthParams, &mut Rng));
const MIDS: &[Mid] = &[
    // ダーティな saw
    (0.45, 0.22, |_, _| {}),
    // PWM: パルスの幅が揺れて鼻にかかる
    (0.25, 0.208, |s, _| {
        (s.osc, s.duty) = (Wave::Pulse, 0.4);
        s.lfo1.sync = 2.0;
        s.mods.push(route(ModSrc::Lfo1, ModDst::Pw, 0.15));
    }),
    // 脈打つ saw: 8 分の LFO で音量を刻み、フィルタの開閉は浅く
    (0.15, 0.226, |s, _| {
        s.lfo1.sync = 0.5;
        s.mods.push(route(ModSrc::Lfo1, ModDst::Amp, 0.35));
        s.filter.lfo_depth = 0.3;
    }),
    // しゃべる: 母音のフィルタをトーキングベースと同じ動きで切り替える
    (0.15, 0.213, |s, rng| {
        let t = crate::compose::parts::talking::talking_bass(rng);
        s.filter = t.filter;
        // 包絡を 0 にすると曲ごとの揺らぎ (`vary`) の乱数の数がずれ、共有のこだまの量も変わるので、聴こえない深さで残す
        s.filter.env = 0.01;
        (s.step, s.env2, s.mods) = (t.step, t.env2, t.mods);
    }),
];

fn route(src: ModSrc, dst: ModDst, depth: f32) -> ModRoute {
    ModRoute { src, dst, depth }
}

/// 音程のあるパートのトラック (`Hooks::tracks`)
fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "electro-house-sound");
    let lo = p.lead_oct;

    // サブ: 低域だけを受け持つ丸いベース (ミッドベースの下)。深いサイドチェイン
    // 候補 ([`SUBS`]) から専用の乱数で選ぶ
    let ws: Vec<(usize, f64)> = SUBS.iter().enumerate().map(|(i, c)| (i, c.0)).collect();
    let (_, sub_vol, shape) = *crate::compose::sound::timbre(
        "bass",
        SUBS,
        *Rng::new(p.seed, "preset:electro-house:bass").weighted(&ws),
        |c| c.1,
    );
    b.track(
        "bass",
        synth(Some(Preset::SubBass), |s| {
            s.filter.cutoff = 180.0;
            shape(s);
        }),
        sub_vol,
        0.0,
        vec![fx!(Eq { hp: 30.0 }), sidechain(9.0, 8.0, 1.0, 90.0)],
        (Follow::Root, -2),
    );

    // パッド: 暗いパッド (ヴァース・ブレイク)
    b.track(
        "pad",
        synth(Some(Preset::DarkPad), |_| {}),
        0.09,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0
            }),
            fx!(Reverb {
                size: 0.85,
                mix: 0.3,
                predelay: 20.0,
                lowcut: 300.0,
                highcut: 7000.0
            }),
            duck("kick", 0.6, 0.6),
            fx!(Width { amount: 1.8 }),
        ],
        (Follow::ChordNear, 0),
    );

    // スタブ: 短い saw の和音 (3+3+2 / 1 発)。曲ごとにカットオフ
    let stab_cut = (1400.0 + 800.0 * rng.f()).round() as f32;
    // 音色の候補は専用の乱数 (曲ごとの値の乱数の並びを変えない)。倍率はソロの大きさを揃える音量
    let mut alt = Rng::new(p.seed, "preset:electro-house");
    let (stab_p, stab_g) = *alt.pick(&[(Preset::Stab, 1.0), (Preset::BigroomPluck, 0.9)]);
    b.track(
        "chords",
        synth(Some(stab_p), |s| {
            adsr(s, 0.002, 0.18, 0.0, 0.08);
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
                feedback: 0.35,
                mix: 0.2,
                lowcut: 500.0
            }),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::Chord, 0),
    );

    // アルペジオ: プラック
    b.track(
        "arp",
        synth(Some(Preset::Pluck), |s| {
            adsr(s, 0.001, 0.18, 0.0, 0.1);
            s.voices = 4;
            s.filter.cutoff = 1800.0;
        }),
        0.08,
        0.0,
        vec![
            fx!(Eq { hp: 300.0 }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.35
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

    // ミッドベース (主旋律のトラック。ドロップの主役): ダーティなミッドベースを drive → hardclip で歪ませ、
    // 1 kHz 付近を持ち上げる。曲ごとにカットオフ・LFO の周期 (8 分 / 16 分)・歪みの量
    let cut = (600.0 + 400.0 * rng.f()).round() as f32;
    let period = *rng.pick(&[0.25, 0.25, 0.5]);
    // 歪みは控えめ (2 声のハモリを強く潰すと濁って耳に痛い)
    let amount = ((1.5 + 1.0 * rng.f()) * 10.0).round() as f32 / 10.0;
    // 音色は候補 ([`MIDS`]) から専用の乱数で選ぶ
    let mut alt_mid = Rng::new(p.seed, "preset:electro-house:lead");
    let ws: Vec<(usize, f64)> = MIDS.iter().enumerate().map(|(i, c)| (i, c.0)).collect();
    let (_, mid_vol, shape) =
        *crate::compose::sound::timbre("lead", MIDS, *alt_mid.weighted(&ws), |c| c.1);
    let mid = synth(Some(Preset::DirtyMidBass), |s| {
        s.filter.cutoff = cut;
        s.filter.lfo_period = period;
        // ドロップのハモリ (`lead_harm`) を鳴らせるように 2 声。ユニゾンを左右に広げる (曲全体の広がり。パンは中央)
        s.voices = 2;
        s.spread = 1.0;
        shape(s, &mut alt_mid);
    });
    let mid_fx = vec![
        fx!(Eq {
            hp: 80.0,
            mid: 2.0,
            mid_freq: 1000.0
        }),
        fx!(Drive {
            amount: amount,
            mix: 0.5
        }),
        hardclip(1.2, 0.8),
        fx!(Eq {
            lp: 5000.0,
            mid2: 0.0,
            mid2_freq: 2500.0
        }),
        sidechain(8.0, 8.0, 1.0, 100.0),
        fx!(Delay {
            time: 0.75,
            feedback: 0.25,
            mix: 0.08,
            lowcut: 500.0
        }),
        fx!(Reverb {
            size: 0.75,
            mix: 0.2,
            predelay: 20.0,
            lowcut: 400.0,
            highcut: 7000.0
        }),
    ];
    b.track(
        "lead",
        mid.clone(),
        mid_vol,
        0.0,
        mid_fx.clone(),
        (Follow::None, lo),
    );
    // ドロップのリフ ([`drop_riff`]): 主題と同じミッドベース。主題の無い小節だけ鳴らす (共通の旋律の検査の対象外)。
    // リバーブは外し (曲のリバーブが 7 本の上限)、代わりに少し広げる (単音のリフは 2 声のハモリの主題より Side が小さく、
    // 曲全体の S/M が -10.6 dB で下限を割った)
    let mut riff_fx = mid_fx[..mid_fx.len() - 1].to_vec();
    riff_fx.push(fx!(Width { amount: 1.3 }));
    b.track("stab_loop", mid, mid_vol, 0.0, riff_fx, (Follow::None, lo));

    // オクターブ上の重ね (最後のドロップ): 細い saw を薄く
    b.track(
        "lead2",
        synth(Some(Preset::Supersaw), |s| {
            adsr(s, 0.003, 0.25, 0.4, 0.15);
            (s.unison, s.voices) = (3, 2);
            s.filter.cutoff = 2500.0;
        }),
        0.12,
        0.2,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            sidechain(6.0, 4.0, 2.0, 150.0),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::None, lo),
    );

    let (keys_p, keys_g) = *alt.pick(&[(Preset::BigroomPluck, 1.0), (Preset::Pluck, 1.0)]);
    // 鍵盤 (ブレイクの短いフック): 明るいプラック (big room のプラック / 素のプラック)
    b.track(
        "keys",
        synth(Some(keys_p), |s| {
            adsr(s, 0.001, 0.7, 0.25, 0.35);
        }),
        0.45 * keys_g,
        -0.1,
        vec![
            // 1k–5k を持ち上げる (ヴァースの予告で主役になるときの聞き取りやすさ。`lead_stands_out`)
            fx!(Eq {
                hp: 200.0,
                mid2: 2.5,
                mid2_freq: 2500.0
            }),
            fx!(Delay {
                time: 0.75,
                feedback: 0.35,
                mix: 0.2,
                lowcut: 400.0
            }),
            fx!(Reverb {
                size: 0.8,
                mix: 0.3,
                predelay: 20.0,
                lowcut: 300.0,
                highcut: 8000.0
            }),
            fx!(Width { amount: 1.4 }),
        ],
        (Follow::None, lo),
    );

    // ロングトーン (ビルド): 掃くパッド / ガラスのパッド
    b.track(
        "vox",
        synth(
            Some(*alt.pick(&[Preset::SweepPad, Preset::GlassPad])),
            |s| {
                adsr(s, 0.1, 0.8, 0.8, 0.4);
                s.voices = 4;
            },
        ),
        0.14,
        0.0,
        vec![
            fx!(Eq { hp: 300.0 }),
            fx!(Reverb {
                size: 0.8,
                mix: 0.3,
                predelay: 20.0,
                lowcut: 300.0,
                highcut: 8000.0
            }),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::None, lo),
    );

    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // スタブ: 2 拍目の裏と 4 拍目の頭の 2 発 (ミッドベースの隙間) / 3+3+2 の 16 分の 3 発
    ("eh_stab", ".:4 .:8 [1 3 5]:16 . .:4 [1 3 5]:16 . .:8"),
    ("eh_stab332", "[1 3 5]:16 . . [1 3 5] . . [1 3 5] . .:2"),
];

/// ミッドベースのリフ: 16 分のシンコペーション (3+3+2・裏の 16 分) の 1 小節の型を同じ音のまま返す。
/// 音域は狭く、同音の連打とオクターブ跳躍を混ぜる (跳躍の後は順次で戻る)
pub static ELECTRO: Style = Style {
    cells: &[
        "x-.x-.x-x-.x-.x-",
        "x-.x-.x-..x-x-..",
        "x-x-.x-x-.x-x-..",
        "x--x--x-x--x--x-",
        "x-.xx-.x-.xx-.x-",
        "xx-.x-.xx-.x-x-.",
    ],
    tails: &["x-.x-.x-x-------", "x-x-.x-x--------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 7,
    lo: -2,
    hi: 5,
    p_app: 0.0,
    p_skip: 0.2,
    p_repeat: 0.2,
    max_run: 3,
    mutate: 0.3,
    bars: 1,
    pickup: 0.6,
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
        (Figure::Repeat, 0.3),
        (Figure::Pedal, 0.1),
        (Figure::Line, 0.4),
        (Figure::Arp, 0.2),
    ],
    p_oct: 0.15,
    leap_long: 0.0,
    step: 0.55,
    motions: &[
        (melody::Motion::Common, 0.35),
        (melody::Motion::Chord, 0.35),
        (melody::Motion::Penta, 0.15),
        (melody::Motion::Tension, 0.15),
    ],
    motion: melody::Motion::Chord,
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章): FX なしの境界が入れる前から 30% を下回るので
/// 空いている境界には足さず (`at` は空)、既存の短いリバースシンバルの置き換え (`swap`) とリバーブのスローだけ。型の表は控えめの土台
const SPACE: SpaceDef = SpaceDef {
    at: &[],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Half, Role};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 6 回目「2. Electro House」の表。docs/genres/electro-house.md 13 章)。型 1・型 2 の割合 (約 70 / 30 %)。
/// ビルドの「4 小節 (2 割)」は表どおり 4 小節も (段 C の 4 小節の行)。イントロ・ブレイク・アウトロの中身は今のまま (`plays` を
/// 書かない)。ドロップの中身も今のまま (最後でないドロップの行は頭 8 小節がリフ、最後のドロップの行は頭から主題。[`drop_riff`])
const FORMS: &[FormTemplate] = &[
    // 型 1: コンプレクストロ / アグレッシブ型 (約 70 %)
    FormTemplate {
        weight: 0.7,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ・パンピング",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                ..S
            },
            // キック抜き (または薄いビート)。コードパッド・主旋律。パートはヴァース (以前の中身: 疎らなベースの型 `sparse`。
            // ブレイクにするとベースが鳴らず、ベースの型の分布が minimal-techno に近づく。共通の `bass_pattern_distribution`)。
            // 「キック抜き」でキックとクラップを外し、ハットだけの薄いビート
            FormSec {
                part: Part::Verse,
                name: "ブレイクダウン (ヴァース)",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 3),
                plays: Some(&[
                    Role::Bass,
                    Role::Hat,
                    Role::Chords,
                    Role::Lead,
                    Role::Arp,
                    Role::Fx,
                ]),
                ..S
            },
            // 無音は書かれていない (確率は以前の `FormDef::gap` の 0.6)
            FormSec {
                part: Part::Build,
                name: "ビルドアップ",
                bars: &[(8, 0.8), (16, 0.2)],
                energy: (4, 4),
                gap: 0.6,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: DROP1,
                bars: &[(32, 0.6), (16, 0.4)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイクダウン 2",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 2),
                ..S
            },
            // スネアロール + 無音ストップ
            FormSec {
                part: Part::Build,
                name: "ビルドアップ 2",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (4, 4),
                gap: 1.0,
                ..S
            },
            // 後半でライド・高域のリード (`mixed`)
            FormSec {
                part: Part::Drop,
                name: DROP2,
                bars: &[(32, 0.7), (16, 0.3)],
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
    // 型 2: ファンキー・エレクトロ型 (約 30 %)。リフのグルーヴ A → ブレイク → ビルド → グルーヴ B
    FormTemplate {
        weight: 0.3,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ",
                bars: &[(16, 0.8), (32, 0.2)],
                energy: (3, 3),
                ..S
            },
            // 太く歪んだベースリフ (ドロップのリフの部品。Part は山)
            FormSec {
                part: Part::Drop,
                name: "リフ・グルーヴ A",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (4, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイク (フィルターダウン)",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルド",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (4, 4),
                gap: 0.6,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "リフ・グルーヴ B (全開)",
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
