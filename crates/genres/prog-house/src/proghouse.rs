//! ジャンル prog-house (プログレッシブハウス) の値 (登録簿の項目。docs/plugins.md 3.4)
//!
//! 122〜128 BPM の 4 つ打ち。長いイントロ・ブレイク・ビルドと、フィルタとレイヤーの出し入れでゆっくり展開する
//! (docs/genres.md「プログレッシブハウス」)。値はデータのジャンルの見本 (examples/plugins/example/progressive/genres.yaml)
//! を元にし、見本では書けなかった「ヴァースからドロップまで 32〜64 小節かけてフィルタを開く」展開をフック
//! ([`verse`]・[`build`]・[`drop`]) で書く: 3+3+2 のプラックのコード (`chords`) のカットオフを
//! ヴァース → ビルド → ドロップの前半と続けて開き、アルペジオ・高域のパッドは後から重ねる (ドロップは派手に落とさず積み上げる)

use super::{
    Arc, Arp, ArrangeDef, Backbeat, Bass, Builder, CLAP, ChainDef, Chords, ClassicSound, DanceForm,
    DrumMix, Echo, Family, FormDef, GapFill, Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef,
    Hooks, IntroKind, KickTune, Lead, Lift, Mo, Motion, OFF, OutroKind, Part, Perc, Plan, ProgDef,
    RhythmDef, Sec, SoundDef, Tease, Tex, TransitionDef, Valley, VaryDef, Voice, lead_layers,
};
use crate::compose::chord_turn::{Turn, TurnDef};
use crate::compose::melody::{Contour, Figure, Motion as M, Op::*, Style};
use crate::compose::parts::piano;
use crate::compose::rhythm::{BASS, next_root};
use crate::compose::sound::{adsr, rave_orch, synth};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Rng, transition};
use crate::score::Draft;
use crate::score::Scale::{self, *};
use crate::score::{Instrument, Placement, Pos};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::Preset;

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("prog-house"),
    label: "Progressive House",
    blurb: "少しずつ展開するハウス (122〜128 BPM)\n・プラックとアルペジオの反復\n・パートを 1 つずつ重ねて、長く盛り上げる\n・広がりのあるパッド",
    aliases: &["proghouse", "progressive", "progressive-house"],
    genre: Some(Genre::ProgHouse),
    group: super::Group::House,
    seed_salt: 12,
    // 典型 125 (docs/new_genres.md「progressive house」)。ハウス・ディープハウス・テクノ・big room と重なる
    bpm: (122.0, 128.0),
    family: Family::Dance,
    // 長調 5・短調 4・ドリア 1 (2010 年代前半の多幸感のあるアンセム。ユーザーの回答 4 通目。docs/genres/prog-house.md 11 章)
    scales: &[
        (Scale::Major, 0.5),
        (Scale::Minor, 0.4),
        (Scale::Dorian, 0.1),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 1.25,
    // 宇宙・自然・時間・夜
    themes: &[
        ("space", 2.0),
        ("nature", 2.0),
        ("time", 1.5),
        ("night", 1.0),
    ],
    feel_energy: -0.2,
    theme: crate::compose::melody::ThemeDef {
        // 半分ほどの曲は休符のあとから入る (docs/melody.md 6.23)
        rest_in: 0.7,
        style: &PROG,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.3,
        line: crate::compose::melody::Line {
            arc: 0.8,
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
        // 12 小節目の終わりは変えない (主旋律が主題ばかりなので、4 小節の頭の弱起が多くなりすぎる)
        keep_ends: &[11],
        // 区切りの前と最後のサビの山で、高い方へ広げる (docs/melody.md 6.30。割合は推測)
        lift_edge: 0.6,
        lift_peak: 0.9,
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Progressive,
        // 長いイントロ (16 小節が多い。DJ 向け)
        intro: (0.1, 0.4, 0.5),
        // ドロップを派手に落とさないので、直前の全体の無音は少なめ
        gap: 0.15,
        gap_fills: &[
            (GapFill::Swell, 0.6),
            (GapFill::Snare, 0.25),
            (GapFill::Kick, 0.15),
        ],
        long_swell: true,
        // 漸進型: ゆっくり積む (ビルドは 16 小節が主)。ドロップとドロップの間の谷はすべてキック抜きのブレイク (ユーザーの回答
        // 6 通目。docs/genres/prog-house.md 12 章)。最後の山の前は 8〜9 割が長いブレイク (16 小節が主、時々 32。長すぎて 5:00 を
        // 超える曲は form が引き直す。回答 4 通目、11 章)、残りは短いブレイク (8 小節。長い溜めの型 `Epic` では 16)。途中の谷 (山 3 つの曲) は 16 小節
        // (`Br8` なら 8 小節)
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.4),
                (Arc::Three, 0.2),
                (Arc::Rising, 0.1),
                (Arc::Epic, 0.3),
            ],
            verse16: 0.85,
            build16: 0.8,
            fake: 0.0,
            double: 0.2,
            tail_verse: 0.3,
            outro16: 0.8,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            valleys: &[
                (Valley::AllBr16, 0.6),
                (Valley::AllBr32, 0.25),
                (Valley::Br8, 0.15),
            ],
        }),
        // フィルタを開く入りとドラムから積む入り
        intros: &[
            (IntroKind::FilterOpen, 0.45),
            (IntroKind::DrumsFirst, 0.3),
            (IntroKind::Standard, 0.25),
        ],
        outros: &[
            (OutroKind::FilterClose, 0.4),
            (OutroKind::Strip, 0.25),
            (OutroKind::BeatOnly, 0.2),
            (OutroKind::Ambient, 0.15),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // 3+3+2 (トレシーロ) が主。裏の 16 分・付点 8 分・ローリング
        bass: &[
            "bass_tresillo",
            "bass_tresillo",
            "bass_off16",
            "bass_dot8",
            "bass_roll",
        ],
        sparse: &["bass_off", "bass_off16"],
        dense: ("bass_roll16", "bass_roll"),
        fill: 0.3,
        // 4 つ打ちを大きく崩さない
        accent_scale: 0.6,
        // 区切りのフィル: 推測: タムは使わない
        fills: &[
            ("fill", 0.4),
            ("fill_cut", 0.6),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("332", 0.3), ("dot8", 0.3), ("8th", 0.2), ("stop", 0.2)],
        drums: Some([HAT16, HAT8, CLAP, OFF, &["perc_house", "perc_house2"]]),
        setup_bass: "bass_off",
        // 3+3+2 のプラック
        chords: &["pluck"],
        arp: &["arp_updown", "arp_up", "arp_pedal"],
        perc: &["perc_house"],
        intro_bass: &[
            ("bass_off", 0.4),
            ("bass_off16", 0.4),
            ("bass_gallop16", 0.2),
        ],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("slow", 0.25), ("push", 0.15)],
        colors: &[
            ("dorian IV", 0.4),
            ("borrowed bVI-bVII", 0.4),
            ("secondary dominant", 0.2),
        ],
        dim: 0.0,
        sus: 0.4,
        // ドロップの頭まで和音で溜める型 (積み上げはフィルタで)
        builds: &[
            ("hold", 0.2),
            ("tonic pedal", 0.2),
            ("rising", 0.2),
            ("subdominant hold", 0.15),
            ("drop loop", 0.15),
            ("short loop", 0.1),
        ],
        inversion: None,
        hook_colors: 0.3,
        lift: Lift::Never,
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.1,
        diatonic: false,
        iv_over_v: false,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        // 4 小節の循環 (主和音以外から始まる型も)。後半は主和音へ戻す
        minor: &[
            ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
            ("6 | 7 | 1 | 3", "6 | 7 | 1 | 1"),
            ("1 | 7 | 6 | 7", "1 | 7 | 6 7 | 1"),
            ("1 | 4 | 6 | 7", "1 | 4 | 7 | 1"),
            ("4 | 6 | 1 | 7", "4 | 6 | 7 | 1"),
        ],
        major: &[
            ("1 | 5 | 6 | 4", "1 | 5 | 4 | 1"),
            ("6 | 4 | 1 | 5", "6 | 4 | 5 | 1"),
            ("4 | 1 | 5 | 6", "4 | 1 | 5 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::House,
        // 定番 (909) のほかは、今あるキットの一部の部品に替える (docs/genres/prog-house.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::Deep, 1.38)),
                    None,
                    Some((DrumKit::Deep, 0.87)),
                    Some((DrumKit::Deep, 0.86)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::Trance, 1.03)),
                    None,
                    Some((DrumKit::Trance, 1.02)),
                    Some((DrumKit::Trance, 0.99)),
                ],
            ),
        ],
        kick_tune: KickTune::Pick(&[-1.0, 0.0]),
        chimes: (12, 22.0, -5.0, 1.2, 0.25),
        // リム / 高いタム / 中くらいのタム
        percs: [
            Perc {
                kind: DrumKind::Rim,
                tone: Some(0.6),
                ..Perc::NONE
            },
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
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser), Mo::Off],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser)],
            chord_motions: &[
                Mo::M(Motion::Chorus),
                Mo::M(Motion::Phaser),
                Mo::M(Motion::Flanger),
                Mo::Off,
            ],
            // 深いディレイ (付点 8 分が主)
            chord_echoes: &[Echo::Dotted, Echo::Dotted, Echo::Eighth],
            pad_textures: &[Tex::Clean, Tex::Warm],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm],
        },
        lead_layers: Some(&lead_layers::TRANCE),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.55,
            hat_vol: 0.18,
            hat_lp: 12000.0,
            ohat_vol: 0.16,
            notch: false,
        },
        swing: None,
        ghost: true,
        // 909 の金物 (本物のシンバルの録音) の型と、生の打楽器。スネアはビルドの電子音のロールなので替えない (docs/sound_issues_plan.md「P8b」)
        live: &[
            DrumKind::Tom,
            DrumKind::Hat,
            DrumKind::OpenHat,
            DrumKind::Crash,
            DrumKind::Ride,
        ],
        drum_clash: &[],
        lead_alt: &[],
        classic: Some(&CLASSIC),
        lead_harm: None,
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        step: STEP,
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)。鍵盤は標準の量だと前より 3 dB ほど湿る。
        share: Some(&crate::compose::sound::space::ShareDef {
            scale: &[
                ("keys", 0.75, 1.0),
                ("keys_pno", 0.75, 1.0),
                ("clap", 0.6, 1.0),
                ("snare", 0.7, 1.0),
                ("vox", 0.75, 1.0),
                ("chords", 1.0, 1.5),
            ],
            // 残響ごと沈むパッドも共有に (返りのダッキング)
            pump: 1.5,
            // 主旋律の残響を、鳴っている間は下げて隙間で広げる (17 章の追記)
            bloom: &["lead", "keys", "keys_pno"],
            // ブレイクのパッド・鍵盤の上の空気 (docs/genres/prog-house.md の末尾)
            shimmer: &[
                ("pad", 0.6, &[crate::compose::Part::Break]),
                ("keys", 0.4, &[crate::compose::Part::Break]),
                ("keys_pno", 0.4, &[crate::compose::Part::Break]),
            ],
            ..crate::compose::sound::space::ShareDef::STD
        }),
        bass_len: 0.4,
        chord_turn: Some(TurnDef {
            share: 0.7,
            track: "chords",
            bar4: &[(Turn::Add, 0.4), (Turn::Push, 0.3), (Turn::Cut, 0.3)],
            bar8: &[(Turn::Head, 0.3), (Turn::Add, 0.4), (Turn::Cut, 0.3)],
        }),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: true,
        // ドロップの頭を派手にしない
        fall: false,
        bridge_arp: true,
        break_hat: true,
        build_lead: true,
        verse_tease: Tease::Fragment,
        climax_shaker: true,
        intro_backbeat: true,
        lead_loops: false,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.0,
        // 長いリバースのスウェル (16 小節が多い)。インパクトは控えめ
        long_rev: &[(16.0, 0.5), (8.0, 0.35), (4.0, 0.15)],
        rev_crash: 0.8,
        rev_kick: 0.3,
        uplift: true,
        impact: (0.3, 0.2),
        // ブレイクの入りのダウンリフターは共通の 6 割ではなく、`arranged` ([`downlift`]) で曲の 85 % に置く (ユーザーの回答 6 通目。
        // docs/genres/prog-house.md 12 章)
        downlift: false,
        chimes: (0.3, 0.4),
    },
    hooks: Hooks {
        tracks: None,
        rework: None,
        arranged: Some(arranged),
        mixed: None,
        finish: Some(finish),
        verse: Some(verse),
        drop: Some(drop),
        build: Some(build),
        instruments: None,
        orch: Some(rave_orch),
    },
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.7),
            (("half", super::Block), 0.3),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.6),
            (("call2", super::Block), 0.4),
        ],
        anticipate: 0.2,
        arp: &[
            (("updown", 16), 0.3),
            (("up", 16), 0.2),
            (("pedal", 16), 0.2),
            (("three", 16), 0.3),
        ],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 1.0,
    space: Some(&SPACE),
    // 構成は表の雛形 (構成の回答 2 回目「1. Progressive House」。docs/genres/prog-house.md 14 章)。以前の「山 3 つ」「最後の山の前の
    // 8 小節のブレイクは短い曲だけ (`short_break`)」は並び・長さなので今回の表で上書き (ユーザーの決定 3)
    form_templates: FORMS,
    // 曲頭の 8 小節に薄いパッドを混ぜる (表の注では、淡いパッドやアルペジオのかけらを後ろに入れた方が自然とある)
    setup: crate::compose::ending::SetupDef {
        pad: true,
        bass: false,
    },
    // セットアップは続くイントロの行に合わせる: どちらの型のイントロもベースとクラップを抜くので、セットアップでも鳴らさない
    // (ベースが 1〜8 小節で鳴ってイントロで消え、ヴァースで戻るのを無くす。型 2 はパッドも。issue #5)
    setup_follow: true,
    ..GenreDef::DEFAULT
};

/// 主旋律: 3+3+2 のシンコペーションのプラック風の句 (音数は少なめ、分散和音と順次)。トランスより同音の連打が少なく、
/// 句末を長く伸ばして深いディレイに預ける
static PROG: Style = Style {
    cells: &[
        "x--x--x-x--x--x-",
        "x-x--x--x--x----",
        "x-x--x----x--x--",
        "x--x-x--x---x---",
        "x--x-x----x-x---",
        "x--x--x-x---x---",
    ],
    tails: &["x-x--x----------", "x--x-x----------", "x--x--x---------"],
    ends: &[],
    notes: (4, 8),
    strong: &[0, 8],
    max_leap: 7,
    lo: -3,
    hi: 7,
    p_app: 0.2,
    p_skip: 0.25,
    p_repeat: 0.08,
    max_run: 2,
    mutate: 0.3,
    bars: 2,
    pickup: 0.6,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.4), (4, 0.4), (6, 0.2)],
    pickup_mid: 0.4,
    // Descend・Valley を足すと小節頭の往復 (`-+-+-+-`) が増えたので元の 4 つ (docs/bar_head_contour.md)
    contours: &[Contour::Arch, Contour::Wave, Contour::Rise, Contour::Wave],
    climax: (0.5, 0.85),
    // 2 つ目か 3 つ目の句をシーケンスにして、同じ高さへ戻る小節頭の往復を減らす (docs/genres/prog-house.md 10.3)
    forms: &[
        &[Same, Fake, Seq, Tail],
        &[Same, Hook, Seq, Tail],
        &[Same, Seq, Same, Tail],
    ],
    figures: &[
        (Figure::Line, 0.35),
        (Figure::Arp, 0.4),
        (Figure::Pedal, 0.15),
        (Figure::Repeat, 0.1),
    ],
    p_oct: 0.15,
    leap_long: 0.3,
    step: 0.6,
    motions: &[
        (M::Chord, 0.3),
        (M::Guide, 0.15),
        (M::Common, 0.2),
        (M::Tension, 0.15),
        (M::Penta, 0.2),
    ],
    motion: M::Chord,
};

/// 音色の型 (`SoundDef::classic`): supersaw のリード、ローリングのベース、プラックのコード、暖かいパッド
const CLASSIC: ClassicSound = ClassicSound {
    lead: &[Lead::Supersaw, Lead::Supersaw, Lead::Trance],
    bass: &[Bass::TranceRolling, Bass::TranceRolling, Bass::SawPluck],
    acid_alt: Bass::TranceRolling,
    chords: &[Chords::Pluck],
    chords_by_lead: &[],
    arp: &[Arp::Pluck, Arp::Pluck, Arp::Bell],
    motion: &[Motion::Chorus, Motion::Phaser],
    hall: &[0.82, 0.88, 0.92],
    pad: &[Preset::WarmPad, Preset::SweepPad],
    pad2: 0.6,
    sub: true,
    bright_bass: false,
    pump: 0.55,
    open_lead: true,
    lead2: (Voice::Fn(lead2), 0.16),
    keys: (Voice::Fn(keys), 0.3),
    vox: (Voice::Fn(vox), 0.18),
};

/// オクターブ上のレイヤー: 短いプラック
fn lead2() -> Instrument {
    synth(Some(Preset::TrancePluck), |s| {
        adsr(s, 0.001, 0.3, 0.0, 0.2);
        s.voices = 4;
    })
}

/// 鍵盤 (ブレイクの主題・予告): 柔らかいエレピ (トランスの FM エレピより暗く、余韻を長く)
fn keys() -> Instrument {
    synth(Some(Preset::Rhodes), |s| {
        adsr(s, 0.002, 1.6, 0.15, 0.6);
        s.voices = 6;
    })
}

/// 7 割の曲 (推測) は、ブレイクの主題を物理モデルのピアノで弾く (docs/genres/prog-house.md 22 章)。
/// 倍率はエレピと同じラウドネスになる値
fn finish(s: &mut Draft, p: &Plan) {
    piano::move_breaks(s, p, 0.7, 1.12);
}

/// ロングトーン: ストリングス
fn vox() -> Instrument {
    synth(Some(Preset::StringPad), |s| {
        adsr(s, 0.1, 0.5, 0.9, 0.4);
        s.voices = 4;
    })
}

/// プラックのコードのカットオフ (Hz) を開いていく段: ヴァースの頭 → ヴァースの終わり (= ビルドの頭) →
/// ビルドの終わり (= ドロップの頭) → ドロップの前半の終わり。セクションをまたいで続けて開く
const CUT: [f32; 4] = [250.0, 800.0, 1800.0, 6000.0];

/// 型 1 のイントロの終わりのアルペジオのカットオフ (Hz)。ヴァースはここから開く
const ARP_INTRO_CUT: f32 = 600.0;

/// 直前のセクションの種類
fn prev(p: &Plan, s: &Sec) -> Option<Part> {
    let i = p.secs.iter().position(|x| x.at == s.at)?;
    i.checked_sub(1).map(|j| p.secs[j].part)
}

/// 直前のセクションが雛形の行でアルペジオを鳴らす ([`arranged`] が置く型 1 のイントロ・型 2 のミニ・ブレイク)
fn after_arp(p: &Plan, s: &Sec) -> bool {
    let i = p.secs.iter().position(|x| x.at == s.at).unwrap_or(0);
    i.checked_sub(1)
        .and_then(|j| p.secs[j].tpl)
        .and_then(|t| t.plays)
        .is_some_and(|x| x.contains(&Arp))
}

/// ヴァース: 暗いパッドの上で、プラックのコードのフィルタを閉じた所から開いていく。アルペジオは後半から重ねる
/// (アルペジオのあるイントロの後は、途切れないよう頭から続けて開く。issue #5)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 1800.0);
    b.put("chords", k.chords, a, n);
    b.sweep("chords", "filter.cutoff", a, n, CUT[0], CUT[1]);
    if after_arp(p, s) {
        b.put("arp", k.arp, a, n);
        b.sweep("arp", "filter.cutoff", a, n, ARP_INTRO_CUT, 1500.0);
    } else if n > 8 {
        let h = a + n / 2;
        b.put("arp", k.arp, h, e - h);
        b.sweep("arp", "filter.cutoff", h, e - h, 600.0, 1500.0);
    }
}

/// ビルド: プラックのコードを鳴らし続けてフィルタをさらに開く (最後の小節はキックと一緒に止める)。
/// ヴァース・ブレイク ([`arranged`] がプラックを開いていく) の後なら続きから
fn build(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    let from = if matches!(prev(p, s), Some(Part::Verse | Part::Break)) {
        CUT[1]
    } else {
        CUT[0]
    };
    b.put("chords", k.chords, a, n - 1);
    b.sweep("chords", "filter.cutoff", a, n - 1, from, CUT[2]);
}

/// 型 2 のイントロ (行がアルペジオもパッドも抜く、ドラムだけの入り) を厚くしていく (docs/genres/prog-house.md 24 章): 8 小節目から
/// パーカッション、32 小節なら 24 小節目からシェイカー。パーカッションが頭から鳴る入り (`DrumsFirst`) は 8 小節目からシェイカー
fn intro_grow(b: &mut Builder, p: &Plan) {
    let Some(s) = p.secs.iter().find(|s| s.part == Part::Intro) else {
        return;
    };
    if s.tpl
        .and_then(|t| t.plays)
        .is_none_or(|x| x.contains(&Chords))
    {
        return;
    }
    let add = |b: &mut Builder, t: &str, clip: &str, at: u32| {
        b.put(t, clip, at, s.end().saturating_sub(at));
    };
    if p.intro == IntroKind::DrumsFirst {
        add(b, "shaker", "shaker", s.at + 8);
    } else {
        add(b, "perc", p.kit.perc, s.at + 8);
        add(b, "shaker", "shaker", s.at + 24);
    }
}

/// 最後の山の前のブレイク (ビルドの前のブレイク。`Hooks::arranged`): キック抜きのパッドと鍵盤の主題の下で、プラックのコードを
/// 閉じた所からヴァースと同じだけ開いていき、ビルド → ドロップへ続けて開く (ユーザーの回答 4 通目では、プラックのフィルタを
/// ブレイクの前半かヴァースの間に少しずつ開ける。ブレイク全体にかけるのは憶測。docs/genres/prog-house.md 11 章)
fn arranged(b: &mut Builder, p: &Plan) {
    intro_grow(b, p);
    for (i, s) in p.secs.iter().enumerate() {
        // 雛形の行がアルペジオを鳴らす型 1 のイントロ (閉じ気味) と型 2 のミニ・ブレイク (ヴァースの続きから開く) に置く
        // (共通のイントロ・ブレイクはアルペジオを置かないので、行の `Arp` が空振りしていた。issue #5)
        if s.tpl
            .and_then(|t| t.plays)
            .is_some_and(|x| x.contains(&Arp))
        {
            match s.part {
                Part::Intro => {
                    b.put("arp", p.kit.arp, s.at, s.bars);
                    b.sweep("arp", "filter.cutoff", s.at, s.bars, 400.0, ARP_INTRO_CUT);
                }
                Part::Break => {
                    b.put("arp", p.kit.arp, s.at, s.bars);
                    b.sweep("arp", "filter.cutoff", s.at, s.bars, 1500.0, 3500.0);
                }
                _ => {}
            }
        }
        match p.secs.get(i + 1).map(|x| x.part) {
            Some(Part::Build) if s.part == Part::Break => {
                b.put("chords", p.kit.chords, s.at, s.bars);
                b.sweep("chords", "filter.cutoff", s.at, s.bars, CUT[0], CUT[1]);
            }
            // ビルドの無い型 2 のミニ・ブレイク: ヴァースの続きから、ビルドの代わりに開く (表ではフィルタの開け閉めで 1 本の上り坂)
            Some(Part::Drop) if s.part == Part::Break => {
                b.put("chords", p.kit.chords, s.at, s.bars);
                b.sweep("chords", "filter.cutoff", s.at, s.bars, CUT[1], CUT[2]);
            }
            _ => {}
        }
    }
    build_kick(b, p);
    downlift(b, p);
    bass_jumps(b, p);
}

/// ブレイクの入りのダウンリフター (ユーザーの回答 6 通目の 2。docs/genres/prog-house.md 12 章): 曲の 85 % で、ドロップから
/// ブレイクへ入るすべての境界に、下がっていくノイズのスイープを 2 か 4 小節 (半々。憶測) 置く。
/// FX の量の釣り合い (控えめのジャンルの FX なしの境界 30〜40 %、`space_fx_targets`): 同じ境界のインパクト (共通の変わり目の
/// FX が 3 割で置く) は外し、ブレイク → ビルドの境界の吸い込み (リバースキック・クラップ・シンバル) も外す (ブレイクから
/// ビルドへはプラックのフィルタの開きで続けてつなぐ。[`arranged`]。転調する境界は除く)
fn downlift(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "proghouse-downlift");
    let on = rng.chance(0.85);
    let drop_at = |b: &mut Builder, tracks: &[&str], bar: u32| {
        for t in b
            .tracks
            .iter_mut()
            .filter(|t| tracks.contains(&t.name.as_str()))
        {
            t.clips
                .retain(|pl| pl.param.is_some() || pl.at != Pos::bar(bar));
        }
    };
    for (i, s) in p.secs.iter().enumerate().skip(1) {
        match (p.secs[i - 1].part, s.part) {
            // 構成の雛形 (14 章) ではブレイクの前はヴァース (山は 1 回)。ヴァースからの入りにも置く (仮)
            (Part::Drop | Part::Verse, Part::Break) if on => {
                let beats = if rng.chance(0.5) { 8.0 } else { 16.0 };
                drop_at(b, &["impact"], s.at);
                transition::fx_at(b, transition::Fx::Downlift, s.at, beats);
            }
            // 転調するビルドの頭は吸い込みで知らせるので残す
            (Part::Break, Part::Build) if !p.mods.iter().any(|m| m.bar == s.at) => {
                drop_at(b, &["rev_kick", "rev_clap", "rev_crash"], s.at)
            }
            _ => {}
        }
    }
}

/// ブレイク明けのビルドのキック (ユーザーの回答 6 通目の 1。docs/genres/prog-house.md 12 章): 曲ごとに 6 割はキック無し
/// (スネアロール・ライザー・プラックのフィルタの開きだけ。フェス系)、4 割は後半からハイパスの掛かった軽いキックの 4 つ打ち
/// (共通の `kick_fade_in` のフェードの途中から鳴る) を入れ、ドロップの直前で再び抜く (最後の 1 小節か 2 拍を半々。クラブ系)。
/// 割合は仕様の値、1 小節か 2 拍かの半々は憶測
fn build_kick(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "proghouse-build-kick");
    let none = rng.chance(0.6);
    let two_beats = rng.chance(0.5);
    for (i, s) in p.secs.iter().enumerate() {
        if s.part != Part::Build || i == 0 || p.secs[i - 1].part != Part::Break {
            continue;
        }
        let (a, e) = (s.at, s.end());
        if none {
            crate::compose::parts::hard_techno::clear_notes(b, "kick", a, e);
            continue;
        }
        crate::compose::parts::hard_techno::clear_notes(b, "kick", a, a + s.bars / 2);
        crate::compose::parts::hard_techno::clear_notes(b, "kick", e - 1, e);
        if two_beats {
            let c = b.notes("four_half", "x x . .");
            b.put("kick", &c, e - 1, 1);
        }
    }
}

/// 最後の音が根音のままのベースの型 (3+3+2 `bass_tresillo` は 5 度・付点 8 分 `bass_dot8` はオクターブで終わる)
const JUMPERS: &[&str] = &["bass_off16", "bass_roll"];

/// ドロップのベースで、次の小節で和音の根音が変わる小節の最後の音 (16 分) を、5 度上かオクターブ上へ跳ねさせる
/// (ユーザーの回答 4 通目の 3 では、和音が変わる手前で一瞬 5 度上かオクターブ上へ跳ぶ)。根音のままで終わる型 ([`JUMPERS`]) の
/// 1 小節の配置だけを小節ごとに分けて、その小節を最後の音だけ替えた型にする (4 小節目にアプローチノートのある `_f` は替えない)。
/// 5 度かオクターブかは半々 (憶測。新しい乱数の系列)。docs/genres/prog-house.md 11 章
fn bass_jumps(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "proghouse-bass-jump");
    let in_drop = |bar: u32| {
        p.secs
            .iter()
            .any(|s| s.part == Part::Drop && (s.at..s.end()).contains(&bar))
    };
    let Some(i) = b.tracks.iter().position(|t| t.name == "bass") else {
        return;
    };
    let clips = std::mem::take(&mut b.tracks[i].clips);
    let mut out = Vec::with_capacity(clips.len());
    for pl in clips {
        let text = BASS
            .iter()
            .find(|x| x.0 == pl.clip && JUMPERS.contains(&x.0))
            .map(|x| x.1);
        let Some(text) = text.filter(|_| pl.param.is_none() && pl.at.beat == 1.0) else {
            out.push(pl);
            continue;
        };
        let (mut run, end) = (pl.at.bar, pl.at.bar + pl.loops);
        for bar in pl.at.bar..end {
            if !(in_drop(bar) && bar < p.bars && next_root(p, bar).is_some()) {
                continue;
            }
            if bar > run {
                out.push(Placement {
                    at: Pos::bar(run),
                    loops: bar - run,
                    ..pl.clone()
                });
            }
            let up = if rng.chance(0.5) { "5" } else { "8" };
            // 最後の音の度数 `1` (強さ `@..` は残す) を替える
            let (head, last) = text.rsplit_once(' ').unwrap();
            let clip = b.notes(
                &format!("{}_jump{up}", pl.clip),
                &format!("{head} {up}{}", &last[1..]),
            );
            out.push(Placement {
                clip,
                at: Pos::bar(bar),
                loops: 1,
                ..pl.clone()
            });
            run = bar + 1;
        }
        if run < end {
            out.push(Placement {
                at: Pos::bar(run),
                loops: end - run,
                ..pl
            });
        }
    }
    b.tracks[i].clips = out;
}

/// ドロップ: 落とさずに積み上げる。プラックのコードは頭から鳴らし、前半 (最長 16 小節) をかけてフィルタを開き切る。
/// 続けてのドロップは開いたまま。アルペジオは後半から (山のブロックがあればそこから。最後のドロップとアルペジオのある
/// ミニ・ブレイクの後は頭から)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("chords", k.chords, a, n);
    let open = (n / 2).clamp(8, 16);
    match prev(p, s) {
        // 続けてのドロップ (ダブルドロップ) は開いたまま
        Some(Part::Drop) => b.hold("chords", "filter.cutoff", a, CUT[3]),
        Some(Part::Build | Part::Break) => {
            b.sweep("chords", "filter.cutoff", a, open, CUT[2], CUT[3])
        }
        _ => b.sweep("chords", "filter.cutoff", a, open, CUT[1], CUT[3]),
    }
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == Part::Drop)
        .is_some_and(|x| x.at == a);
    let la = if last || after_arp(p, s) {
        a
    } else {
        climax.map_or(a + n / 2, |c| c.min(a + n / 2))
    };
    b.put("arp", k.arp, la, e - la);
    b.hold("arp", "filter.cutoff", la, 3500.0);
}

/// ステップ型 LFO (docs/preset_plan.md 5.6): 曲の 4 割で、ドロップと後半のビルドにプラックのコード・アルペジオのカットオフと、浅いパッドのゲート
const STEP: crate::compose::sound::step::StepDef = crate::compose::sound::step::StepDef {
    share: 0.4,
    parts: &[
        crate::compose::sound::step::StepPart {
            track: "chords",
            rate: 0.25,
            cutoff: 1.0,
            reso: 0.1,
            amp: 0.0,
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
        crate::compose::sound::step::StepPart {
            track: "pad",
            rate: 0.25,
            cutoff: 0.0,
            reso: 0.0,
            amp: 0.5,
            drive: 0.0,
        },
    ],
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 10 章)。型の表は 控えめの土台 (`SPACE_CALM`)
const SPACE: SpaceDef = SpaceDef {
    at: &[(Part::Verse, 0.1), (Part::Outro, 0.1)],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 2 回目「1. Progressive House」の表のとおり)。32 小節のドロップは 16 + 16。各セクションの中身は以前の
/// 実装のまま (ヴァース → ブレイク → ビルド → ドロップと続けて開くプラック、ブレイク明けのビルドのキック、ブレイクの入りのダウンリフター)。
/// アウトロの「32 (2〜3 割)」は共通の決まり (16 小節まで) で 16 だけ。ビルド → ドロップの無音は以前の `FormDef::gap` (0.15)
const FORMS: &[FormTemplate] = &[
    // 型 1: メロディック・ビルド型 (約 65 %)。山は 1 回
    FormTemplate {
        weight: 0.65,
        arc: Arc::Epic,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ・ビルド",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (2, 2),
                // キック・ハット・薄いパッド・閉じ気味のアルペジオ (ベース・クラップ・主旋律は後から)
                plays: Some(&[Kick, Hat, Chords, Arp, Fx]),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ベース & テーマ導入",
                bars: &[(32, 0.6), (16, 0.4)],
                energy: (3, 4),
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
                name: "ロング・ビルド",
                bars: &[(8, 0.6), (16, 0.4)],
                energy: (4, 4),
                gap: 0.15,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "クライマックス",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 1.0)],
                energy: (2, 2),
                // リードとパッドを抜き、ドラムとベースに
                plays: Some(&[Kick, Bass, Hat, Clap, Fx]),
                ..S
            },
        ],
    },
    // 型 2: ジャーニー (漸進・反復) 型 (約 35 %)。ブレイクもスネアロールも置かず、足し引きとフィルタの開きで 1 つの坂道にする
    FormTemplate {
        weight: 0.35,
        arc: Arc::Rising,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "ベースレス・イントロ",
                bars: &[(16, 0.8), (32, 0.2)],
                energy: (2, 2),
                plays: Some(&[Kick, Hat, Fx]),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ベース・イン",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (3, 3),
                plays: Some(&[Kick, Bass, Hat, Clap, Fx]),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "アルペジオ & スタブ積層",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (4, 4),
                plays: Some(&[Kick, Bass, Hat, Clap, Chords, Arp, Fx]),
                ..S
            },
            // キック抜き。パッドとアルペジオ (ベースは抜く)。スネアロールを置かない (クラップの役を抜く)
            FormSec {
                part: Part::Break,
                name: "ミニ・ブレイク",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (2, 3),
                plays: Some(&[Hat, Chords, Arp, Fx]),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "ピーク・レイヤー",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "段階的アウトロ",
                bars: &[(16, 1.0)],
                energy: (2, 2),
                ..S
            },
        ],
    },
];
