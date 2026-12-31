//! ジャンル french-house (フレンチハウス / フィルターハウス) の値 (登録簿の項目。docs/genres/french-house.md)
//!
//! 120〜126 BPM。土台は nudisco.rs (グルーヴ型の構成・ディスコの音色・`tracks` で全トラックを作る形)。サンプルは使わず、
//! **合成の短いループ** (7 度・9 度の和音のチョップ + ストリングス + ギターのカッティング + ベース。1〜2 小節の和音の
//! 繰り返し) を曲の大半で鳴らし、ループ全体に同じローパスの掃引 (共通の部品 `sound::filter_loop`) を掛けて展開を作る。
//! ループのトラックは深くポンプし (キックのダッキング)、フェイザーと軽いビットクラッシュを通す (フィルターハウスの質感)。
//! 主題はループの一部の短いリフ (2 小節の型の反復)

use super::{
    Arc, ArrangeDef, BACK, Backbeat, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KEEP, KickTune, Lift, Mo,
    OFF, OutroKind, Part, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef,
};
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::sound::{adsr, duck, filter_loop, fx, sidechain, synth};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Follow;
use crate::score::Scale::{self, *};
use crate::synth::{DrumKind, DrumKit, Preset};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("french-house"),
    label: "French House",
    blurb: "フィルターで展開するディスコ風のハウス (120〜126 BPM)\n・7 度・9 度の和音の 2 小節のループを最初から最後まで繰り返す (最初のドロップはループだけ)\n・ループと打楽器のフィルターをゆっくり開け閉めする。打楽器ごとこもった所から始まる曲も\n・キックで深く沈むポンプと、フェイザーのざらつき、強めに跳ねるハット",
    aliases: &["frenchhouse", "filter-house"],
    genre: Some(Genre::FrenchHouse),
    group: super::Group::House,
    seed_salt: 20,
    // nudisco (〜122) の上に置く。deephouse・pianohouse・proghouse・tech-house・future-house と ±3 BPM で重なる
    bpm: (120.0, 126.0),
    family: Family::Dance,
    // 長調 4 割・ドリア 3 割・短調 3 割 (ディスコの明るさとファンクの m7)。短調系の上限は tests/genre/french_house.rs の LIMITS
    scales: &[
        (Scale::Major, 0.4),
        (Scale::Dorian, 0.3),
        (Scale::Minor, 0.3),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 1.2,
    themes: &[("city", 2.5), ("festival", 1.5), ("time", 1.2)],
    feel_energy: 0.2,
    theme: melody::ThemeDef {
        style: &FRENCH,
        mid: melody::CAD_HALF,
        end: melody::CAD_TONIC,
        qa: 0.0,
        line: melody::Line {
            arc: 0.5,
            gap_fill: 0.6,
        },
        stair: 0.85,
        climaxes: &[(0.0, 0.45), (0.25, 0.6), (0.5, 0.85)],
        // 半音下からのアプローチ・短 3 度のすり上げ (スケール外の装飾音。docs/melody_issues_plan.md M6-1)
        chroma: 0.2,
        // 頭の小節のリズムを散らす型 (docs/melody.md 6.25): 8 分の裏や付点の後から入る形・キックを避けた裏の形。スタブの書き方からの類推
        grids: &[
            "..x-.x-..x-x-.x-",
            "..x-.x-x-..x-.x-",
            "x-x-..x-x-.x-.x-",
            ".x-x-.x-x---..x-",
            "x-.x-x-..x-.x---",
            "x--x-x-x..x-..x-",
            "x-..x-x-..x---..",
            "x-.x-...x-..x-..",
        ],
        ..melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Groove,
        intro: (0.15, 0.55, 0.3),
        gap: 0.15,
        gap_fills: &[
            (GapFill::Snare, 0.35),
            (GapFill::Kick, 0.35),
            (GapFill::Swell, 0.3),
        ],
        long_swell: false,
        // グルーヴ型: ループが戻る山が多め。谷はフィルタを閉じるブレイク (8 小節) が主
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.4),
                (Arc::Early, 0.15),
                (Arc::Rising, 0.15),
            ],
            verse16: 0.6,
            build16: 0.0,
            fake: 0.0,
            double: 0.3,
            tail_verse: 0.1,
            outro16: 0.4,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.1,
            valleys: &[
                (Valley::Br8, 0.5),
                (Valley::Groove8, 0.3),
                (Valley::Groove16, 0.2),
            ],
        }),
        // フィルタを開いていく入り・閉じていく終わりが主 (フィルターハウス)
        intros: &[
            (IntroKind::FilterOpen, 0.6),
            (IntroKind::DrumsFirst, 0.25),
            (IntroKind::Standard, 0.15),
        ],
        outros: &[
            (OutroKind::FilterClose, 0.5),
            (OutroKind::BeatOnly, 0.3),
            (OutroKind::Strip, 0.2),
        ],
        valleys: &[Part::Break, Part::Quiet],
    },
    rhythm: RhythmDef {
        // ファンクのベース・オクターブの 16 分が主 (ループの一部)
        bass: &[
            "bass_funk",
            "bass_funk",
            "bass_oct16",
            "bass_dot8",
            "bass_oct",
        ],
        sparse: &["bass_dot8", "bass_oct", "bass_funk"],
        dense: ("bass_oct16", "bass_funk"),
        fill: 0.4,
        accent_scale: 0.8,
        // 区切りのフィル: 推測: 元になるディスコの生ドラムのタムを、スネアの後に短く
        fills: &[
            ("fill", 0.3),
            ("fill_cut", 0.3),
            ("fill_snt", 0.4),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("8th", 0.4), ("stop", 0.35), ("332", 0.25)],
        drums: Some([HAT16, HAT8, BACK, OFF, KEEP]),
        setup_bass: "bass_oct",
        // ループ: 9 度を積んだ和音のチョップ (1 小節の型。曲ごとに 1 つを曲の大半で繰り返す)
        chords: &["fh9_chop", "fh9_stut", "fh9_push"],
        arp: &["fill_fh_run"],
        perc: &["perc_house", "perc_deep"],
        intro_bass: &[("bass_off16", 0.5), ("bass_gallop16", 0.5)],
    },
    harmony: HarmonyDef {
        // 2 小節のループを回す (曲中ほぼ変えない)
        hook_shapes: &[("loop", 0.8), ("slow", 0.2)],
        colors: &[
            ("dorian IV", 0.4),
            ("borrowed iv", 0.3),
            ("secondary dominant", 0.3),
        ],
        dim: 0.0,
        sus: 0.3,
        // ビルドでも和音を変えない (ドロップのループのまま。緊張を高めるのはフィルタが開くこととスネアロールだけ。
        // ユーザーの仕様、docs/genres/french-house.md 11 章)。short loop はループの最後の 2 小節 (= 同じ 2 小節のループ) を回す。
        // 2 回目のビルドは 1 回目と別の型を引くことがあるので 2 つ置く
        builds: &[("drop loop", 0.5), ("short loop", 0.5)],
        inversion: None,
        // サビの素材 (ドロップ・ヴァース・ブレイクのループ) に彩りを入れない (ループの和音を崩さない)。彩りはビルドの上昇の進行だけ。
        // テクノと同じく彩りの種類の検査 (`harmony_variety_and_clashes`) の下限を 1 にした (docs/genres/french-house.md 10.6)
        hook_colors: 0.0,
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
        // 7 度の 2 小節のループ (i7–iv7・i7–VII・iv7–i7)。短調・ドリアでは 6 (ドリアで減三和音) を使わない。
        // 答えも問いと同じ (サンプルのループは曲中同じ和音を繰り返す。docs/genres/french-house.md 10.3)
        minor: &[
            ("1(7) | 4(7) | 1(7) | 4(7)", "1(7) | 4(7) | 1(7) | 4(7)"),
            ("1(7) | 7 | 1(7) | 7", "1(7) | 7 | 1(7) | 7"),
            ("4(7) | 1(7) | 4(7) | 1(7)", "4(7) | 1(7) | 4(7) | 1(7)"),
        ],
        // 長調: ii7–V・Imaj7–IVmaj7・vi7–ii7・IVmaj7–iii7 のループ
        major: &[
            ("2(7) | 5 | 2(7) | 5", "2(7) | 5 | 2(7) | 5"),
            ("1(7) | 4(7) | 1(7) | 4(7)", "1(7) | 4(7) | 1(7) | 4(7)"),
            ("6(7) | 2(7) | 6(7) | 2(7)", "6(7) | 2(7) | 6(7) | 2(7)"),
            ("4(7) | 3(7) | 4(7) | 3(7)", "4(7) | 3(7) | 4(7) | 3(7)"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::House,
        // 909 が定番。707 と、909 のキック + 808 (docs/genres/french-house.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    Some((DrumKit::Tr707, 1.04)),
                    Some((DrumKit::Tr707, 1.05)),
                    Some((DrumKit::Tr707, 0.94)),
                    Some((DrumKit::Tr707, 1.17)),
                    Some((DrumKit::Tr707, 1.16)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::Tr808, 0.98)),
                    Some((DrumKit::Tr808, 0.92)),
                    Some((DrumKit::Tr808, 1.24)),
                    Some((DrumKit::Tr808, 1.24)),
                ],
            ),
        ],
        kick_tune: KickTune::Pick(&[-1.0, 0.0, 0.0, 1.0]),
        chimes: (11, 18.0, -4.0, 1.0, 0.3),
        // コンガ風のタム / タンバリン風 (長めのハット) / リム
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(3.0),
                decay: Some(0.7),
                tone: Some(0.25),
            },
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(1.6),
                tone: Some(0.7),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(1.0),
                tone: Some(0.4),
                ..Perc::NONE
            },
        ],
        chains: ChainDef {
            // ループのチェーン (ローパス・フェイザー・クラッシュ・ポンプ) はジャンルで組んだまま
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::Keep],
            chord_motions: &[Mo::Keep],
            chord_echoes: &[Echo::Eighth, Echo::Off],
            pad_textures: &[Tex::Clean],
            textures: &[Tex::Clean, Tex::Warm],
        },
        filter_lfo: true,
        drum_mix: DrumMix {
            kick: 0.55,
            backbeat: Backbeat::Clap,
            hat_tone: 0.65,
            hat_vol: 0.25,
            // 11000 → 0 (ローパスなし。nudisco と同じ): ループを 2 小節の繰り返しにして 4〜22 kHz が −16.0 dB に下がった
            // (`master_highs` の下限 −15.9)。909 の 16 分のハット [FH5] の高域を戻す。docs/genres/french-house.md 10.6
            hat_lp: 0.0,
            ohat_vol: 0.25,
            notch: false,
        },
        // 8 分裏・16 分のハットとパーカッションを強めに跳ねる (55.5 / 56.3 / 57.8 %。ユーザーの仕様の 55〜58 %、
        // docs/genres/french-house.md 11 章)。ループとベースはストレート
        swing: Some((&[35.5, 36.0, 37.0], &["hat", "perc"])),
        ghost: true,
        // ディスコのレコードの生のスネア・タムと、909 の金物 (本物のシンバルの録音) の型 (docs/sound_issues_plan.md「P8b」)
        live: &[
            DrumKind::Snare,
            DrumKind::Tom,
            DrumKind::Hat,
            DrumKind::OpenHat,
            DrumKind::Crash,
            DrumKind::Ride,
        ],
        lead_harm: Some(&[-2, -5, -3, -4]),
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)
        share: Some(&crate::compose::sound::space::ShareDef::HOUSE),
        bass_len: 0.4,
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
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
        orch_fill: 0.0,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.5,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.3, 0.0),
        downlift: false,
        chimes: (0.2, 0.3),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        arranged: Some(arranged),
        mixed: Some(mixed),
        verse: Some(verse),
        drop: Some(drop),
        build: Some(build),
        finish: Some(finish),
        ..Hooks::NONE
    },
    // 構成は表の雛形 (構成の回答 1 回目「4. French House」。docs/genres/french-house.md 13 章)。ドロップ前の無音は使わない
    form_templates: FORMS,
    // フィルター・オープン A → グルーヴ B の 4 小節のスネアロールを置かない (ビルド〜リエントリーと同じく、表に「激しいスネアロールの
    // 連打」は無い。最後の 1 小節のフィルとフィルタの開きだけ。issue #3)
    groove_roll: false,
    // セットアップの後半に閉じた薄いパッド (表のフィルタード・イントロの「LPF のかかった和音」。ユーザーの決定 1)
    setup: crate::compose::ending::SetupDef {
        pad: true,
        bass: false,
    },
    space: Some(&SPACE),
    // 同じ 2 小節のループを曲の最初から最後まで (ブレイク・アウトロも)。docs/genres/french-house.md 11 章
    chord_loop: true,
    ..GenreDef::DEFAULT
};

/// 主題: ループの一部の短いリフ。16 分の食い・3 拍の押しの 1 小節の型を 2 小節単位で同じ音のまま繰り返す
pub static FRENCH: Style = Style {
    cells: &[
        "x--x--x-..x-x-..",
        "x-.xx-.x..x-x---",
        "..x-x-..x--x..x-",
        "x---..x-x-..x-x.",
        "x-x-..x---x-..x.",
        "..x--x--x-..x---",
    ],
    tails: &["x--x--x---------", "..x-x-..x-------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 7,
    p_app: 0.05,
    p_skip: 0.2,
    p_repeat: 0.1,
    max_run: 2,
    mutate: 0.4,
    bars: 2,
    pickup: 0.85,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.3,
    contours: &[Contour::Wave, Contour::Arch, Contour::Wave],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Fake, Tail],
        &[Same, Fake, Same, Tail],
        &[Same, Hook, Fake, Contrast],
    ],
    figures: &[
        (Figure::Line, 0.55),
        (Figure::Arp, 0.3),
        (Figure::Repeat, 0.15),
    ],
    p_oct: 0.1,
    leap_long: 0.0,
    step: 0.5,
    motions: &[
        (melody::Motion::Chord, 0.4),
        (melody::Motion::Guide, 0.3),
        (melody::Motion::Common, 0.15),
        (melody::Motion::Penta, 0.15),
    ],
    motion: melody::Motion::Chord,
};

/// ループのトラック (同じローパスの掃引を掛ける) と、カットオフの下限 (ベースは低域を残す)
const LOOP: &[(&str, f32)] = &[("chords", 0.0), ("gtr", 0.0), ("pad", 0.0), ("bass", 350.0)];

/// ループの開き切ったカットオフ
const OPEN: f32 = 18000.0;

/// セクションごとのループのカットオフ (頭, 終わり) Hz: イントロは閉じた所から少し開け、ヴァースで開いていき、
/// ビルドでほぼ開け、ドロップで全開。ブレイクは閉じてから 4 kHz まで、アウトロは閉じていく
fn curve(s: &Sec) -> (f32, f32) {
    match s.part {
        Part::Setup => (250.0, 250.0),
        Part::Intro => (250.0, 1200.0),
        Part::Verse => (900.0, 6000.0),
        Part::Build => (1500.0, 14000.0),
        Part::Break => (400.0, 4000.0),
        Part::Quiet => (800.0, 2500.0),
        Part::Bridge => (1000.0, 6000.0),
        Part::Outro => (12000.0, 300.0),
        _ => (OPEN, OPEN),
    }
}

/// ベースと主旋律を軽く歪ませる (`Hooks::finish`)。3 割の曲 (推測) は、ブレイクの主題を物理モデルのピアノで弾く (docs/genres/french-house.md 19 章)。
/// 倍率は元の鍵盤より 1 dB 小さくなる値 (元のままだと、ブレイクがドロップとほとんど同じ大きさ)
fn finish(s: &mut crate::score::Draft, p: &Plan) {
    crate::compose::parts::piano::move_breaks(s, p, 0.3, 1.55);
    crate::compose::sound::saturate::bass(s, 12.0, 0.95);
    crate::compose::sound::saturate::lead(s);
}

/// ギターのカッティングの型 (曲ごとに 1 つ。専用の乱数)
fn gtr_pattern(p: &Plan) -> &'static str {
    Rng::new(p.seed, "french-house-gtr").pick(&["fh_gtr16", "fh_gtr_skank"])
}

/// ヴァース (`Hooks::verse`): ストリングスの白玉を敷き、ループのチョップを頭から、ギターを後半から
/// (ギターの 16 分は発音が多いので、ヴァースの前半に置くとドロップより密になる)。ループのカットオフは編曲の後 (`mixed`) にまとめて書く
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad7", a, n);
    b.hold("pad", "filter.cutoff", a, 2200.0);
    b.put("chords", p.kit.chords, a, n);
    let ga = a + n / 2;
    b.put("gtr", gtr_pattern(p), ga, e - ga);
}

/// ドロップ (`Hooks::drop`): ループのチョップとギターを頭から (パッドは共通の編曲が置く)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, _cb: Option<u32>) {
    b.put("chords", p.kit.chords, s.at, s.bars);
    b.put("gtr", gtr_pattern(p), s.at, s.bars);
}

/// ビルド (`Hooks::build`): ループのチョップを続けながらフィルタを開いていき、最後の小節の後半でストリングスが駆け上がる
fn build(b: &mut Builder, p: &Plan, s: &Sec) {
    b.put("chords", p.kit.chords, s.at, s.bars);
    b.put("arp", p.kit.arp, s.end() - 1, 1);
}

/// 編曲の後 (`Hooks::arranged`): イントロとブレイクにもループのチョップを置く (閉じたフィルタの中で鳴らし続ける。
/// ループが曲の大半)。9 度がぶつかる小節は 7 度の版へ
fn arranged(b: &mut Builder, p: &Plan) {
    for s in &p.secs {
        if matches!(s.part, Part::Intro | Part::Break) {
            b.put("chords", p.kit.chords, s.at, s.bars);
        }
        // フィルタを閉じる終わり: 共通の編曲は前半だけ和音を置くので、後半 (最後の小節の手前まで) もループを鳴らして閉じきる
        if s.part == Part::Outro && p.outro == OutroKind::FilterClose {
            let h = s.bars / 2;
            b.put("chords", p.kit.chords, s.at + h, s.bars - h - 1);
        }
    }
    crate::compose::parts::deephouse::safe_ninths(b, p, "fh9_");
}

/// ミックスの後 (`Hooks::mixed`): ループ全体のローパスの掃引 (共通の部品)。
/// (フェイザーの mix はオートメーションにしない: チェーンの型 (`sound::chains::force`) が揺れ物を差し替えると対象が無くなる)
fn mixed(b: &mut Builder, p: &Plan) {
    let first = late_theme(b, p);
    filter_loop::apply(b, p, LOOP, curve);
    if let Some((a, e)) = first {
        loop_drop_filter(b, a, e);
    }
    // 打楽器もループと一緒に閉じる (グループのフィルタ。docs/genres/french-house.md 10.3)。イントロを閉じる曲はキックも
    let shut = shut_intro(p);
    let kick: &[(&str, f32)] = if shut { KICK } else { &[] };
    for &(name, _) in DRUMS.iter().chain(kick) {
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == name) {
            t.fx.insert(0, filter_loop::lowpass(OPEN, 0.0));
        }
    }
    filter_loop::apply(b, p, DRUMS, |s| drum_curve(s, shut));
    filter_loop::apply(b, p, kick, |s| drum_curve(s, shut));
}

/// ループだけのドロップ (1 回目) の中のフィルタの動き: 16 小節以上なら、前半は全開、後半の前の半分でループのローパスを 2.5 kHz まで
/// 閉じていき、残りで全開に戻す (主題が無くても単調にならない「焦らしと解放」)。8 小節なら最後の 4 小節で閉じていく (次の
/// ヴァース・ブレイクの閉じたループへ繋ぐ)。オートメーションの点は 4 小節の格子 (`four_bar_grid`)。
/// docs/genres/french-house.md 11 章。値は憶測
fn loop_drop_filter(b: &mut Builder, a: u32, e: u32) {
    let n = e - a;
    for &(t, floor) in LOOP {
        let dip = DIP.max(floor);
        if !b.has(t) {
            continue;
        }
        if n >= 16 {
            let (h, q) = (a + n / 2 / 4 * 4, a + n * 3 / 4 / 4 * 4);
            b.sweep(t, filter_loop::PARAM, h, q - h, OPEN, dip);
            b.sweep(t, filter_loop::PARAM, q, e - q, dip, OPEN);
        } else if n >= 8 {
            b.sweep(t, filter_loop::PARAM, e - 4, 4, OPEN, dip);
        }
    }
}

/// ループだけのドロップで閉じる底 (Hz)
const DIP: f32 = 2500.0;

/// イントロを閉じる曲の打楽器の、セットアップの終わり (イントロの頭) のカットオフ (Hz)。セットアップとイントロの 16〜24 小節を
/// かけて開く (仕様では 16〜32 小節の間にゆっくり開ける)
const SHUT_MID: f32 = 4000.0;

/// イントロを打楽器ごと閉じた所から始めるか (曲の半分。新しい系列 `french-house-intro-drums`。docs/genres/french-house.md 11 章)
fn shut_intro(p: &Plan) -> bool {
    Rng::new(p.seed, "french-house-intro-drums").chance(0.5)
}

/// イントロを閉じる曲で、キックにも掛けるローパスの下限 (低音の胴は残し、アタックの明るさを閉じる)
const KICK: &[(&str, f32)] = &[("kick", 300.0)];

/// ループと一緒にローパスを通す打楽器と、カットオフの下限 (ハットの 500 Hz の低域カットの上に高域の擦れを残す)。
/// キック (ポンプの源・低域) とスネア (別のフィルタを持つ) は通さない
const DRUMS: &[(&str, f32)] = &[
    ("clap", 1200.0),
    ("hat", 1200.0),
    ("ohat", 1200.0),
    ("perc", 1200.0),
    ("shaker", 1200.0),
];

/// 打楽器のカットオフ: ブレイク・落ちサビはループと同じ掃引 (下限で切り上げ)。イントロを閉じる曲 (`shut`) は、セットアップの頭の
/// ループの閉じた値から、セットアップとイントロをかけて全開まで開ける (キックの胴とハットの明るさが現れていく)。
/// ほか (ヴァース・ビルド・ドロップ・アウトロ) は開いたまま
fn drum_curve(s: &Sec, shut: bool) -> (f32, f32) {
    match s.part {
        Part::Break | Part::Quiet => curve(s),
        Part::Setup if shut => (curve(s).0, SHUT_MID),
        Part::Intro if shut => (SHUT_MID, OPEN),
        _ => (OPEN, OPEN),
    }
}

/// ドロップの主役はループ (`Hooks::mixed`): 最後のドロップ (と、そこへ続くダブルドロップ) 以外では、オクターブ上の `lead2` を外し、
/// 主題 (`lead`) は、1 回目のドロップでは丸ごと外し (16 小節ずっとループだけ)、2 回目以降は前半 8 小節から外して後半 8 小節で足す
/// (ユーザーの仕様、docs/genres/french-house.md 11 章)。主題を丸ごと外した 1 回目のドロップ (始まり, 終わり) を返す
fn late_theme(b: &mut Builder, p: &Plan) -> Option<(u32, u32)> {
    let drops: Vec<&Sec> = p.secs.iter().filter(|s| s.part == Part::Drop).collect();
    // (雛形の行ごと: 32 小節の行は 16 + 16 を 1 つの山として扱う)
    let bare = crate::compose::form::bare_rows(p);
    let first = bare.first().copied().filter(|x| x.0 == drops[0].at);
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| ["lead", "lead2"].contains(&t.name.as_str()))
    {
        let half = t.name == "lead";
        t.clips.retain(|c| {
            c.param.is_some()
                || !bare.iter().any(|&(a, e)| {
                    (a..if half && Some((a, e)) != first {
                        e.min(a + 8)
                    } else {
                        e
                    })
                        .contains(&c.at.bar)
                })
        });
    }
    first
}

/// ループのトラックの質感: フェイザー (8 拍周期) → 軽いビットクラッシュ (サンプル風)
fn texture(bits: f32) -> [FxSpec; 2] {
    [
        fx!(Phaser {
            freq: 900.0,
            depth: 1.2,
            feedback: 0.45,
            sync: 8.0,
            mix: 0.3
        }),
        fx!(Crush {
            bits: bits,
            downsample: 2.0,
            mix: 0.25
        }),
    ]
}

/// 音程のあるパートのトラック (`Hooks::tracks`)。`ghost` はゴーストキック (キックの抜けるブレイクでもループがポンプする)
fn tracks(b: &mut Builder, p: &Plan, ghost: bool) {
    let mut rng = Rng::new(p.seed, "french-house-sound");
    let mut alt = Rng::new(p.seed, "preset:french-house");
    let lo = p.lead_oct;
    let src = if ghost { "kick_sc" } else { "kick" };
    let bits = *rng.pick(&[9.0, 10.0, 11.0]);
    let lp = || filter_loop::lowpass(OPEN, 0.25);

    // ベース: ディスコのベース (ループの一部としてローパスを通す)。キックで深くうねらせる
    let (bass_p, bass_g) = *crate::compose::sound::pick_timbre(
        &mut alt,
        "bass",
        &[(Preset::DiscoBass, 1.0), (Preset::SynthBass, 0.9)],
    );
    let cut = (450.0 + 150.0 * rng.f()).round() as f32;
    b.track(
        "bass",
        synth(Some(bass_p), |s| s.filter.cutoff = cut),
        0.36 * bass_g,
        0.0,
        vec![
            lp(),
            fx!(Eq {
                hp: 35.0,
                mid: -2.0,
                mid_freq: 300.0
            }),
            sidechain(9.0, 8.0, 1.0, 140.0),
        ],
        (Follow::Root, -2),
    );

    // パッド (ループのストリングス): ローパス → 質感 → 深いポンプ → ホール
    let pad_p = *alt.pick(&[Preset::DiscoStrings, Preset::StringPad]);
    let mut pad_fx = vec![
        lp(),
        fx!(Eq {
            hp: 220.0,
            low: -2.0,
            low_freq: 300.0
        }),
    ];
    pad_fx.extend(texture(bits));
    pad_fx.extend([
        duck(src, 0.8, 0.8),
        fx!(Reverb {
            size: 0.7,
            mix: 0.22,
            predelay: 25.0,
            lowcut: 300.0,
            highcut: 7000.0
        }),
        fx!(Width { amount: 1.5 }),
    ]);
    b.track(
        "pad",
        synth(Some(pad_p), |_| {}),
        0.12,
        0.0,
        pad_fx,
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ブレイク・落ちサビ)
    b.track(
        "pad2",
        synth(Some(Preset::DiscoStrings), |s| s.filter.cutoff = 4500.0),
        0.05,
        0.1,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -3.0,
                high_freq: 7000.0
            }),
            duck(src, 0.6, 0.8),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::ChordNear, 1),
    );

    // ループのチョップ (主役): 9 度を積んだ和音の短い刻み。ローパス → 質感 → 深いポンプ → 薄いディレイ
    let (stab_p, stab_g) = *alt.pick(&[
        (
            Preset::DiscoSynthStab,
            crate::compose::sound::SYNTH_STAB_GAIN,
        ),
        (Preset::HouseStab, 1.0),
    ]);
    let mut chord_fx = vec![
        lp(),
        fx!(Eq {
            hp: 180.0,
            mid2: -2.0,
            mid2_freq: 3000.0
        }),
    ];
    chord_fx.extend(texture(bits));
    chord_fx.extend([
        duck(src, 0.85, 0.75),
        fx!(Delay {
            time: 0.75,
            feedback: 0.25,
            mix: 0.12,
            lowcut: 400.0
        }),
        fx!(Width { amount: 1.6 }),
    ]);
    b.track(
        "chords",
        synth(Some(stab_p), |s| adsr(s, 0.003, 0.25, 0.3, 0.12)),
        0.15 * stab_g,
        -0.1,
        chord_fx,
        (Follow::ChordNear, 0),
    );

    // ギターのカッティング (ループの一部)
    let mut gtr_fx = vec![
        lp(),
        fx!(Eq {
            hp: 300.0,
            mid2: -2.0,
            mid2_freq: 3500.0
        }),
    ];
    gtr_fx.extend(texture(bits));
    gtr_fx.extend([
        duck(src, 0.75, 0.7),
        fx!(Delay {
            time: 0.5,
            feedback: 0.2,
            mix: 0.12,
            lowcut: 500.0
        }),
    ]);
    b.track(
        "gtr",
        synth(Some(Preset::DiscoGtr), |_| {}),
        0.11,
        0.2,
        gtr_fx,
        (Follow::ChordNear, 1),
    );

    // ストリングスの駆け上がり (ビルドの最後の小節)
    b.track(
        "arp",
        synth(Some(Preset::DiscoStrings), |s| {
            (s.attack, s.release) = (0.01, 0.2);
            s.filter.cutoff = 5000.0;
        }),
        0.1,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(3.0, 4.0, 2.0, 120.0),
        ],
        (Follow::Chord, 0),
    );

    // リード (ループの上の短いリフ): フレンチタッチの saw のスタブ / オルガン。フェイザーと 8 分 / 付点 8 分のディレイ
    let (lead_p, lead_g) = *crate::compose::sound::pick_timbre(
        &mut alt,
        "lead",
        &[(Preset::DiscoSynthStab, 1.0), (Preset::HouseOrgan, 0.8)],
    );
    let dly = *rng.pick(&[0.5, 0.75]);
    b.track(
        "lead",
        synth(Some(lead_p), |s| {
            adsr(s, 0.004, 0.3, 0.5, 0.15);
            s.voices = 2;
            s.filter.cutoff = 3500.0;
        }),
        0.24 * lead_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: 1.5,
                mid2_freq: 2000.0,
                lp: 6000.0
            }),
            fx!(Phaser {
                freq: 1200.0,
                depth: 1.0,
                feedback: 0.3,
                sync: 16.0,
                mix: 0.2
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            fx!(Delay {
                time: dly,
                feedback: 0.3,
                mix: 0.18,
                lowcut: 400.0
            }),
            fx!(Reverb {
                size: 0.6,
                mix: 0.2,
                predelay: 15.0,
                lowcut: 300.0,
                highcut: 7000.0
            }),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): FM のエレピを薄く短く
    b.track(
        "lead2",
        synth(Some(Preset::FmEpiano), |s| {
            (s.decay, s.sustain) = (0.5, 0.0);
            s.voices = 2;
        }),
        0.1,
        0.25,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -3.0,
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            fx!(Delay {
                time: 0.5,
                feedback: 0.3,
                mix: 0.2,
                lowcut: 500.0
            }),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクと落ちサビの主題): シンセの鍵盤
    b.track(
        "keys",
        synth(Some(Preset::SynthKeys), |s| s.filter.cutoff *= 0.9),
        0.28,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.35,
                mix: 0.2,
                lowcut: 400.0
            }),
            fx!(Reverb {
                size: 0.6,
                mix: 0.25,
                predelay: 20.0,
                lowcut: 250.0,
                highcut: 7000.0
            }),
            fx!(Width { amount: 1.4 }),
        ],
        (Follow::None, lo),
    );

    // ビルド・ブリッジのロングトーン: ストリングスを柔らかく伸ばす
    b.track(
        "vox",
        synth(Some(Preset::DiscoStrings), |s| {
            (s.voices, s.attack, s.release) = (4, 0.25, 0.5);
            s.filter.cutoff = 2600.0;
        }),
        0.22,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                high: -2.0,
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.2,
                lowcut: 400.0
            }),
        ],
        (Follow::None, lo),
    );
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // ループのチョップ (follow: chord_near、9 度を積む。短 9 度になる小節は 4 和音の版 `<名前>7`):
    // 8 分と 16 分の刻み / 16 分のスタッター (サンプルを細かく切った刻み) / 頭と 2 拍目裏・4 拍目の押し
    (
        "fh9_chop",
        "[1 2 3 5 7]:8 .:16 [1 2 3 5 7]:16 .:8 [1 2 3 5 7]:8 .:16 [1 2 3 5 7]:16 .:8 [1 2 3 5 7]:8 .:8",
    ),
    (
        "fh9_chop7",
        "[1 3 5 7]:8 .:16 [1 3 5 7]:16 .:8 [1 3 5 7]:8 .:16 [1 3 5 7]:16 .:8 [1 3 5 7]:8 .:8",
    ),
    (
        "fh9_stut",
        "[1 2 3 5 7]:16 [1 2 3 5 7] . [1 2 3 5 7] . . [1 2 3 5 7] . [1 2 3 5 7] [1 2 3 5 7] . [1 2 3 5 7] . . [1 2 3 5 7] .",
    ),
    (
        "fh9_stut7",
        "[1 3 5 7]:16 [1 3 5 7] . [1 3 5 7] . . [1 3 5 7] . [1 3 5 7] [1 3 5 7] . [1 3 5 7] . . [1 3 5 7] .",
    ),
    (
        "fh9_push",
        "[1 2 3 5 7]:8 .:8 .:16 [1 2 3 5 7]:8. .:8 [1 2 3 5 7]:8 .:8 [1 2 3 5 7]:8",
    ),
    (
        "fh9_push7",
        "[1 3 5 7]:8 .:8 .:16 [1 3 5 7]:8. .:8 [1 3 5 7]:8 .:8 [1 3 5 7]:8",
    ),
    // ギターのカッティング: 16 分の刻み (8 分裏のアクセント) / 8 分裏の 16 分 2 つ
    (
        "fh_gtr16",
        "[3 5 8]:16@40 [3 5 8]@40 [3 5 8]@105 [3 5 8]@40 [3 5 8]@40 [3 5 8]@55 [3 5 8]@105 [3 5 8]@40 \
         [3 5 8]@40 [3 5 8]@40 [3 5 8]@105 [3 5 8]@40 [3 5 8]@55 [3 5 8]@40 [3 5 8]@105 [3 5 8]@40",
    ),
    (
        "fh_gtr_skank",
        ".:8 [3 5 8]:16 [3 5 8]@55 .:8 [3 5 8]:16 . .:8 [3 5 8]:16 [3 5 8]@55 .:8 [3 5 8]:16 .",
    ),
    // ストリングスの駆け上がり (小節の後半)。名前の fill_ は 4 小節の格子の検査で飾り扱い
    ("fill_fh_run", ".:2 1:16 3 5 8 10 12 15 17"),
];

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 10 章)。型の表は 控えめの土台 (`SPACE_CALM`)
const SPACE: SpaceDef = SpaceDef {
    at: &[(Part::Outro, 0.15)],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 1 回目「4. French House」の型 1。約 80 % の型だけが書かれているので全曲この型 (ユーザーの決定 7))。
/// 「16 または 32」は割合が無いので 5 割ずつ (憶測)。フル・グルーヴ (32 小節) は 16 + 16。全体のフィルタの開閉は以前の実装
/// (`curve`: イントロで閉じた所から、ヴァースで開き、ブレイクで閉じ、ビルドで開き直す) がそのまま行に当たる
const FORMS: &[FormTemplate] = &[FormTemplate {
    weight: 1.0,
    arc: Arc::Two,
    secs: &[
        FormSec {
            part: Part::Intro,
            name: "フィルタード・イントロ",
            bars: &[(16, 1.0)],
            energy: (2, 2),
            ..S
        },
        // LPF が徐々に開く (ヴァースのループのカットオフ 0.9 → 6 kHz)
        FormSec {
            part: Part::Verse,
            name: "フィルター・オープン A",
            bars: &[(16, 0.5), (32, 0.5)],
            energy: (4, 4),
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "グルーヴ B (フック追加)",
            bars: &[(16, 0.5), (32, 0.5)],
            energy: (5, 5),
            ..S
        },
        FormSec {
            part: Part::Break,
            name: "フィルター・ダウン (ブレイク)",
            bars: &[(8, 0.5), (16, 0.5)],
            energy: (2, 3),
            ..S
        },
        // LPF が開き直しながらキックが戻る。スネアのロールは置かない (表に、激しく連打するスネアロールは無い): クラップ・スネアの役を抜く。
        // 主旋律の役 (左へ振った鍵盤のロール・ボーカルの駆け上がり) も表に無いので抜く (残すとスネアのロールの無いビルドで鍵盤が左へ
        // 偏った: stereo_width_and_mono のセクションの左右差 3.2 dB)
        FormSec {
            part: Part::Build,
            name: "ビルド〜リエントリー",
            bars: &[(8, 1.0)],
            energy: (4, 4),
            plays: Some(&[Kick, Bass, Hat, Chords, Arp, Fx]),
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "フル・グルーヴ",
            bars: &[(32, 1.0)],
            energy: (5, 5),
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
}];
