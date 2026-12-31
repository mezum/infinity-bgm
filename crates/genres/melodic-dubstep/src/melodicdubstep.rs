//! ジャンル melodic-dubstep (メロディック・ダブステップ) の値 (登録簿の項目。docs/plugins.md 3.4)
//!
//! ダブステップ (メロディック寄り) の音色・ビート・ウォブル・メロディの語法 (docs/genres.md「ダブステップ」、
//! docs/sound_design.md「ダブステップ」)。
//!
//! テクノ・ディープハウスと同じ形: 音程のあるパート (ウォブルベース・サブ・パッド・コード・リード・重ね・鍵盤・
//! ロングトーン) はここで全部作る。ドラム・変わり目の FX は sound.rs の共通の作り方にキット `dub` を当てる。
//! 編曲は 4 つ打ちの `dance_section` で組み、[`half_time`] がビルド以外のキック・バックビートをハーフタイム
//! (キック 1 拍目 + 裏の遅れたキック、スネア 3 拍目) に差し替える。他ジャンル用のハーフタイムの演出
//! (`form::Var::HalfTime`・アウトロの half time) はダブステップでは使わない。

use super::{
    Arc, ArrangeDef, Backbeat, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill, Genre,
    GenreDef, GenreId, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo, Motion, OutroKind, Perc,
    ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex, TransitionDef, Valley, VaryDef, lead_layers,
};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::parts::{growl, piano, talking};
use crate::compose::sound::{
    AIR_PAD_GAIN, BELL_KEYS_GAIN, delay, drum, duck, fx, sidechain, synth, vol_at,
};
use crate::compose::transition::{Fx, SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Draft, Follow, Instrument};
use crate::synth::{DrumKind, DrumKit, FilterMode, LfoParams, ModDst, ModRoute, ModSrc, Preset};
use std::collections::BTreeMap;

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("melodic-dubstep"),
    label: "Melodic Dubstep",
    blurb: "旋律的なダブステップ (136〜144 BPM、ハーフタイム)\n・3 拍目のスネアで、ゆったり聞こえる\n・ドロップはスーパーソーの厚い和音の壁\n・隙間をウォブルベースが埋め、上に長い旋律",
    aliases: &["melodicdubstep"],
    genre: Some(Genre::MelodicDubstep),
    group: super::Group::Bass,
    seed_salt: 8,
    // 140 前後 (ハーフタイムで 70 に聞こえる)。トランスと重なり、重ねる繋ぎの相手になる
    bpm: (136.0, 144.0),
    family: Family::Dance,
    // メロディック寄り: 短調が主。長調の曲も 3 割 (docs/genres.md「ダブステップ」)
    scales: &[
        (Scale::Minor, 0.6),
        (Scale::Dorian, 0.1),
        (Scale::Major, 0.3),
    ],
    // リディアの浮遊感を使わない (暗い側はフリギアまで)
    mood_scales: &[Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.0,
    themes: &[],
    feel_energy: 0.0,
    theme: crate::compose::melody::ThemeDef {
        style: &DUB,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.6,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.9,
        },
        stair: 0.85,
        // 反復の単位を原型の形のまま写す (docs/melody_issues_plan.md M1)
        keep_shape: 0.8,
        // 句の 2 小節目の 4 拍目以降を、休符か長い音で空ける (呼びかけと応え。docs/melody_issues_plan.md M3)
        respond: 0.7,
        respond_long: 0.6,
        // 主題の後半の展開: 持ち上げ・応答 (docs/melody_issues_plan.md M4)
        second: &[
            (crate::compose::melody::Second::Tail, 0.0),
            (crate::compose::melody::Second::Lift, 0.3),
            (crate::compose::melody::Second::Answer, 0.25),
            (crate::compose::melody::Second::Both, 0.45),
        ],
        // 2 回目以降のドロップの後半 4 小節を、食いか応答で変える (docs/melody_issues_plan.md M5)
        drop_vary: &[
            (crate::compose::melody::DropVary::Keep, 0.2),
            (crate::compose::melody::DropVary::Push, 0.4),
            (crate::compose::melody::DropVary::Answer, 0.4),
        ],
        // 強拍・長い音の 9 度・6 度・sus4 → 3 度 (docs/melody_issues_plan.md M6-2)
        color: 0.3,
        // 2 小節の区切りの息継ぎの置き方 (docs/melody.md 6.29)
        breath: crate::compose::melody::Breath::MIX,
        // ハーフタイムのキックは 8 分の裏にも来る
        last_beat: [&[6, 6]; 2],
        // 12 小節目の終わりは変えない (4 小節の頭の弱起が多くなりすぎないように)
        keep_ends: &[11],
        // 区切りの前と最後のサビの山で、高い方へ広げる (docs/melody.md 6.30。割合は推測)
        lift_edge: 0.6,
        lift_peak: 0.9,
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::DropBreak,
        // 重ねる繋ぎに使えるよう、イントロは 8 小節が主
        intro: (0.2, 0.55, 0.25),
        gap: 0.25,
        gap_fills: &[
            (GapFill::Snare, 0.45),
            (GapFill::Kick, 0.2),
            (GapFill::Swell, 0.35),
        ],
        long_swell: true,
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.2),
                (Arc::Early, 0.25),
                (Arc::Rising, 0.2),
                (Arc::Epic, 0.05),
            ],
            verse16: 0.7,
            build16: 0.1,
            fake: 0.0,
            double: 0.3,
            tail_verse: 0.0,
            outro16: 0.4,
            // 元からハーフタイムで、以前のハーフタイムのドロップの乱数を引いていなかった
            half_draw: false,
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
        // イントロ・アウトロはドラムとベースを抜く (雛形の `plays`。issue #8) ので、ドラムから始める型 (パッドが後半だけ) と
        // ドラムだけ残す型 (抜くと無音) は使わない
        intros: &[
            (IntroKind::Standard, 0.3),
            (IntroKind::FilterOpen, 0.25),
            (IntroKind::Teaser, 0.2),
        ],
        // ダブステップ: 元からハーフタイムなので、他ジャンル用のハーフタイムの終わり方は使わない
        outros: &[
            (OutroKind::Strip, 0.25),
            (OutroKind::FilterClose, 0.25),
            (OutroKind::Motif, 0.15),
            (OutroKind::Ambient, 0.15),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // ダブステップ: ウォブルの長い音 (打ち直しの位置とオクターブの跳躍で 3 種)
        bass: &["bass_wob", "bass_wob", "bass_wob_gap", "bass_wob_oct"],
        // ダブステップのヴァース: 呼びかけと応答のウォブル (遅いレートで浅く。melodicdubstep::wobble)
        sparse: &["dub_wob_call", "dub_wob_call2"],
        dense: ("bass_wob_gap", "bass_wob_oct"),
        // ダブステップのウォブルには 4 小節目の終わりを空けた版が無い (アプローチノートは付けない)
        fill: 0.0,
        // ダブステップ: ハーフタイムの中のフィル (melodicdubstep::half_time は変えた小節をそのまま残す)
        accent_scale: 0.8,
        // 区切りのフィル: 推測
        fills: &[
            ("fill", 0.4),
            ("fill_cut", 0.4),
            ("fill_snt", 0.2),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("stop", 0.35), ("332", 0.35), ("half332", 0.3)],
        // ハーフタイム・ジャングルの要素を曲ごとに選ぶ (`melodicdubstep::half_time`・`jungle`)
        drums: None,
        setup_bass: "bass_sus",
        // ダブステップ: まばらなコード (1 拍目 / 1 拍目と 2 拍目の裏 / 裏拍のスカンク)、リムの裏打ち / 3 連。
        // アルペジオは使わない
        chords: &["dchord_one", "dchord_push", "dchord_skank"],
        arp: &[""],
        perc: &["perc_dub", "perc_dub_trip"],
        // イントロはジャンルの追加時のまま (ハーフタイムのビートの上の 8 分裏)
        intro_bass: &[("bass_off", 1.0)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("slow", 0.4)],
        // ダブステップ (メロディック寄り): 借用の bVI–bVII と iv の陰り。属和音の副次和音は少なめ
        colors: &[
            ("borrowed bVI-bVII", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        dim: 0.08,
        sus: 0.35,
        // ダブステップ: ビルドはドロップのループを引き継ぐか、ペダル・1 和音で溜める (ドロップの頭で解放)
        builds: &[
            ("rising", 0.15),
            ("drop loop", 0.25),
            ("tonic pedal", 0.15),
            ("hold", 0.15),
            ("short loop", 0.1),
            ("subdominant hold", 0.1),
            ("descending", 0.1),
        ],
        inversion: None,
        hook_colors: 0.4,
        // 転調しない (ウォブルとサブのベースの高さを曲の間で変えない)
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
        // ダブステップ (メロディック寄り): 1 小節ずつの 4 和音の循環 (i–VI–iv–VII など)。ウォブルベースが根音を追う
        minor: &[
            ("1 | 6 | 4 | 7", "1 | 6 | 7 | 7"),
            ("6 | 4 | 1 | 7", "6 | 4 | 7 | 1"),
            ("1 | 4 | 6 | 7", "1 | 4 | 7 | 1"),
            ("6 | 1 | 4 | 1", "6 | 1 | 7 | 1"),
            ("4 | 6 | 1 | 7", "4 | 6 | 7 | 1"),
            // 平行長調との間を往復する進行 (長調から見た vi–IV–I–V。docs/genres/melodic-dubstep.md 2.4)
            ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
        ],
        major: &[
            ("6 | 4 | 1 | 5", "6 | 4 | 5 | 1"),
            ("4 | 6 | 1 | 5", "4 | 6 | 5 | 1"),
            ("6 | 5 | 4 | 4", "6 | 5 | 4 5 | 1"),
            ("4 | 1 | 6 | 5", "4 | 1 | 5 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Dub,
        // ダブステップ: キットのキックの終点 46 Hz (≒ MIDI 29.9) から主音へ (サブベースと同じ高さで鳴る)
        kick_tune: KickTune::Root(29.9),
        chimes: (10, 18.0, -6.0, 1.0, 0.3),
        // 乾いたリム / 低いタム
        percs: [
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-3.0),
                tone: Some(0.3),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-3.0),
                tone: Some(0.3),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(2.0),
                decay: Some(0.5),
                tone: Some(0.2),
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            // 主旋律はジャンルで組んだまま (揺れ物を足すと伴奏との差が減った: techno seed 2 のドロップで 2 dB を割った。
            // ユーロビートはフェイザーをコーラスに替えるとサビの頭 − 胴が 3.5 dB を割った: seed 2)
            lead_motions: &[Mo::Keep],
            // パッドは揺れ物が広がりの元。フェイザー・フランジャーで曲の Side が下がった (techno・nu-disco の seed 2 で
            // -1.2〜-1.8 dB) ので、左右逆相のコーラスか今のまま
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[
                Mo::M(Motion::Chorus),
                Mo::M(Motion::Phaser),
                Mo::M(Motion::Flanger),
                Mo::M(Motion::Tremolo),
                Mo::Off,
            ],
            // ダブのディレイ (コードのオートメーション) はジャンルの型
            chord_echoes: &[Echo::Keep],
            pad_textures: &[Tex::Clean, Tex::Warm, Tex::Dark],
            textures: &[Tex::Clean, Tex::Warm, Tex::Crush, Tex::Dark],
        },
        lead_layers: Some(&lead_layers::DUB),
        expression: 1.0,
        filter_lfo: true,
        // ウォブルのベースはオートメーションで動かす
        steady: &["bass"],
        drum_mix: DrumMix {
            kick: 0.6,
            backbeat: Backbeat::DubSnare,
            hat_tone: 0.45,
            hat_vol: 0.16,
            hat_lp: 11000.0,
            ohat_vol: 0.12,
            notch: false,
        },
        swing: None,
        ghost: false,
        drum_clash: &[],
        lead_alt: &[],
        classic: None,
        lead_harm: None,
        vary: VaryDef {
            keep_bass: true,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (docs/node_graph.md 段 7)。部屋の返りと送りの倍率は、残響の比を前のトラックごとのリバーブに揃えた値
        // 残響ごと拍で引く壁のホールと、ダブの飛ばし・サイレンのディレイは自前
        // パッドのホールも自前 (後ろのダッキングで残響ごと拍で沈む。共有すると返りが沈まない)
        share: Some(&crate::compose::sound::space::ShareDef {
            ret: (0.58, 0.7),
            scale: &[
                ("lead", 0.85, 1.0),
                ("keys", 0.75, 1.0),
                ("keys_pno", 0.75, 1.0),
                ("vox", 1.0, 1.4),
            ],
            own: &[
                ("pad", "reverb"),
                ("wall", "reverb"),
                ("chords", "delay"),
                ("siren", "delay"),
            ],
            // ブレイクのパッドの上の空気 (docs/genres/melodic-dubstep.md の末尾)
            shimmer: &[("pad", 1.2, &[crate::compose::Part::Break])],
            ..crate::compose::sound::space::ShareDef::STD
        }),
        tape: 0.2,
        last_note: (0.4, &[("vox", 0.5), ("lead", 0.3), ("snare", 0.2)]),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: false,
        fall: false,
        bridge_arp: false,
        break_hat: false,
        build_lead: false,
        verse_tease: Tease::None,
        climax_shaker: false,
        intro_backbeat: true,
        lead_loops: false,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.5,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.6,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.4, 0.0),
        downlift: false,
        chimes: (0.2, 0.3),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: Some(rework),
        arranged: None,
        mixed: Some(bass_lead),
        finish: Some(finish),
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        // 鍵盤・パッドは melodicdubstep.rs の合成の音色で作る
        instruments: None,
        orch: None,
    },
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.7),
            (("charleston", super::Block), 0.3),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.7),
            (("half", super::Block), 0.3),
        ],
        answer: 0.3,
        anticipate: 0.2,
        swing8: &["chords"],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 1.0,
    space: Some(&SPACE),
    // 構成の雛形 (docs/genres/melodic-dubstep.md 4 章)
    form_templates: FORMS,
    // セットアップの後半に薄いパッド (ユーザーの決定 1。回答 5 回目の表のイントロでは豊かなパッド和音、ピアノ)
    setup: crate::compose::ending::SetupDef {
        pad: true,
        bass: false,
    },
    // セットアップは続くシネマティック・イントロに合わせる (4 つ打ちのキックとベースを鳴らさず、パッドを頭から。issue #8、
    // ユーザーの決定 2026-12-19)
    setup_follow: true,
    // ビルド 2 の 1 小節の無音ストップ (ユーザーの決定 2)
    silence_max: 4,
    ..GenreDef::DEFAULT
};

/// ドロップの主旋律: 8 分・4 分の長めの音で歌う (リードはグライド付きの単音)。音数は少なめ
pub static DUB: Style = Style {
    cells: &[
        "x-----xxx---x---",
        "x-----xx--x-----",
        "x--x----x-x-x---",
        "x--x----x---x-x-",
        "x----x----x-x---",
        "x----x--x--x----",
    ],
    tails: &["x-----x---------", "x--x------------", "x---------------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 5,
    lo: -3,
    hi: 7,
    p_app: 0.15,
    p_skip: 0.2,
    p_repeat: 0.1,
    max_run: 2,
    mutate: 0.45,
    bars: 2,
    pickup: 0.6,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.4), (4, 0.4), (6, 0.2)],
    pickup_mid: 0.3,
    contours: &[Contour::Arch, Contour::Arch, Contour::Rise, Contour::Wave],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Contrast, Same, Tail],
        &[Same, Contrast, Hook, Tail],
        &[Same, Contrast, Fake, Tail],
    ],
    figures: &[
        (Figure::Line, 0.4),
        (Figure::Arp, 0.3),
        (Figure::Repeat, 0.2),
        (Figure::Pedal, 0.1),
    ],
    p_oct: 0.1,
    leap_long: 0.25,
    step: 0.6,
    motions: DUB_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

/// ウォブルの LFO の周期 (拍) を音価の名前から。LFO の位相は曲頭からの拍 / 周期の小数部 (`synth.rs` の `control`)
/// なので、拍位置 t で周期を a → b に切り替えても、t が a と b のどちらでも割り切れれば位相 0 同士で繋がる。
/// どの周期も 2 拍 (半小節) を割り切る。1 拍を割り切らないのは 4 分の 3 連 (2/3 拍) だけ
pub fn period(name: &str) -> f32 {
    match name {
        "4" => 1.0,
        "4T" => 2.0 / 3.0,
        "8" => 0.5,
        "8T" => 1.0 / 3.0,
        "16" => 0.25,
        "16T" => 1.0 / 6.0,
        "32" => 0.125,
        _ => panic!("ウォブルの周期 {name}"),
    }
}

/// ドロップの 4 小節ごとのレートの並び。`|` で小節を区切り、1 小節は 1 / 2 / 4 個の音価 (小節・半小節・1 拍ずつ)。
/// 最後の小節は速くして次の 4 小節へ渡す。4 分の 3 連 (4T) は半小節より細かく区切らない (1 拍の境目で位相が飛ぶ)。
/// 3 連 (4T・8T・16T) と 1/16 以下を多めに
pub const DROP_RATES: &[&str] = &[
    "8|8|8 8T|16 16 16 32",
    "4|8|4T|16",
    "8T|8T|8|16T",
    "8|16|8 8T|32",
    "4T|4T|8T|16 16 16T 32",
    "16|16 8T|16|16T",
    "8 16|8 16|8T|16T 32",
    "4 8|4T|8 8T|16 16 32 32",
    "8T|16T|8T|16 16 32 16T",
    "4T 8T|8|16|8T 16T",
];

/// レートの並び ([`DROP_RATES`]) を (長さ (拍), 周期) の段に
pub fn segments(pat: &str) -> Vec<(f32, f32)> {
    let mut v: Vec<(f32, f32)> = vec![];
    for bar in pat.split('|') {
        let names: Vec<&str> = bar.split(' ').collect();
        let len = 4.0 / names.len() as f32;
        for n in names {
            let q = period(n);
            // 同じ周期が続く段はまとめる (境目が無い)
            match v.last_mut() {
                Some(l) if l.1 == q => l.0 += len,
                _ => v.push((len, q)),
            }
        }
    }
    v
}

/// ヴァース・ブリッジの 4 小節ごとのレートの並び: 遅いレート (1/4・1/4T・1/8) だけ、小節か半小節で切り替える
/// (ドロップで速く細かくなる対比)。4T を含むので 1 拍では区切らない
pub const VERSE_RATES: &[&str] = &[
    "4|4|8|4T",
    "4T|4T|4|8",
    "8|4|8|4T",
    "4|4T 8|4|8",
    "4T|4|4T|8 4",
];

/// 2 回目以降のドロップのレートの並び (1 回目の [`DROP_RATES`] より細かい: 1 拍ごとの切り替え・1/16T・1/32 が多い)。
/// 4 分の 3 連 (4T) は使わない (1 拍で区切っても位相が飛ばない)
pub const DROP_RATES_B: &[&str] = &[
    "16 8T 16 32|8T 8T 16T 16T|16 16 32 32|8T 16T 32 32",
    "8 16|16T 16T 8T 8T|8 16|16T 32 16T 32",
    "16|8T 16 8T 16|32 32 16 16|16T 16T 32 32",
    "8T|16 32 16 32|8T 16T|16T 16T 32 32",
    "16T 16T 16 16|8 8T|16 16 16T 32|32",
    "8T 16|8T 16T|8T 16|32 32 16T 16T",
];

/// ウォブルの深さ (オクターブ): ドロップ / ビルド / ヴァース・ブリッジ (控えめ) / それ以外 (イントロ・アウトロは浅く遅く)。
/// ドロップは 2.6 → 4.0 (カットオフが ±4 oct、280 Hz の中心から 4.5 kHz 近くまで開く。ベースを主役に)
const DEPTH_DROP: f32 = 4.0;
const DEPTH_BUILD: f32 = 2.0;
const DEPTH_VERSE: f32 = 1.6;
const DEPTH_CALM: f32 = 1.0;

/// 4 つ打ちのまま残すセクション以外の 1 小節のキック `four` をハーフタイムのキック、バックビート `backbeat`
/// (clap・snare) を 3 拍目だけ `on3`、裏のオープンハット `offbeat` を 4 拍目の裏だけにする。ゴーストキック (kick_sc)
/// もキックと同じ形にする。4 つ打ちのまま残すのは、ビルド (ドロップで半分に落ちる対比) と、前後の曲と重ねて繋ぐ
/// セットアップ・イントロ・アウトロ (いまはこの 3 つのドラムを雛形の `plays`・`setup_follow` で抜くので鳴らない。issue #8)。
/// 編曲の最後 (`rhythm::accents` の後) に呼ぶ。展開直前のリズム変化 (`acc_*`) の小節はそのまま残る
pub fn half_time(b: &mut Builder, p: &Plan) {
    let kick = *Rng::new(p.seed, "dub-kick").pick(&["dub_kick", "dub_kick", "dub_kick4"]);
    let keep = four_floor(p);
    let swaps = [
        ("kick", "four", kick),
        ("kick_sc", "four", kick),
        ("clap", "backbeat", "on3"),
        ("snare", "backbeat", "on3"),
        ("ohat", "offbeat", "dub_ohat"),
    ];
    for (track, from, to) in swaps {
        let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) else {
            continue;
        };
        // 1 小節の clip の配置はセクションの中に収まる (dance_section はセクションごとに置く)。ドロップの途中 (9 小節目) から
        // 4 つ打ちにする区間 (`trance_drop`) の頭をまたぐ配置は、そこで 2 つに分ける
        let mut split = vec![];
        for pl in t.clips.iter_mut() {
            if let Some(&(a, _)) = keep.iter().find(|&&(a, _)| {
                pl.param.is_none()
                    && pl.clip == from
                    && pl.at.beat == 1.0
                    && pl.at.bar < a
                    && a < pl.at.bar + pl.loops
            }) {
                let rest = pl.at.bar + pl.loops - a;
                pl.loops -= rest;
                let mut q = pl.clone();
                (q.at, q.loops) = (crate::score::Pos::bar(a), rest);
                split.push(q);
            }
        }
        t.clips.extend(split);
        for pl in t.clips.iter_mut() {
            let bar = pl.at.bar;
            if pl.param.is_none()
                && pl.clip == from
                && !keep.iter().any(|&(a, e)| (a..e).contains(&bar))
            {
                pl.clip = to.into();
            }
        }
    }
}

/// 4 つ打ちのまま残す区間 (ビルドと、前後の曲と重ねるセットアップ・イントロ・アウトロ、[`trance_drop`]) の
/// (開始, 終了) 小節
fn four_floor(p: &Plan) -> Vec<(u32, u32)> {
    p.secs
        .iter()
        .filter(|s| {
            matches!(
                s.part,
                Part::Build | Part::BMelo | Part::Setup | Part::Intro | Part::Outro
            )
        })
        .map(|s| (s.at, s.end()))
        .chain(trance_drop(p))
        .collect()
}

/// ドロップの後半を 4 つ打ちにする曲の割合 (2 つ続くドロップのある曲 (構成の雛形で 100 曲で 82。32 小節のドロップは 16 + 16) の
/// うち。曲全体で 2〜3 割になる値。docs/genres/melodic-dubstep.md 2.6・4 章。雛形の前は 100 曲で 33 に 0.75)
pub const FOUR_DROP: f64 = 0.3;

/// 2 つ続くドロップの無い曲 (雛形で 100 曲で 18) で、16 小節以上のドロップの後半 (9 小節目から) を 4 つ打ちにする割合 (曲全体で
/// 1 割ほどになる値。docs/genres/melodic-dubstep.md 3.3・4 章。雛形の前は 0.15)
pub const FOUR_HALF: f64 = 0.55;

/// ドロップの後半だけ 4 つ打ちにする (メロディック・トランス化) 区間 (開始, 終了) 小節。2 つ続くドロップ (16 + 16 小節) の
/// ある曲は 2 つ目のドロップ全体 (17 小節目から。仕様 5)、無い曲は最後の 16 小節以上のドロップの後半 (9 小節目から。回答 6)。
/// 引かなかった曲は None (それぞれ専用の系列)
fn trance_drop(p: &Plan) -> Option<(u32, u32)> {
    let peak = |x: &Sec| matches!(x.part, Part::Drop | Part::Riff);
    if let Some(w) = p.secs.windows(2).find(|w| peak(&w[0]) && peak(&w[1])) {
        return Rng::new(p.seed, "dub-trance-drop")
            .chance(FOUR_DROP)
            .then_some((w[1].at, w[1].end()));
    }
    let s = p.secs.iter().rfind(|x| peak(x) && x.bars >= 16)?;
    Rng::new(p.seed, "dub-trance-half")
        .chance(FOUR_HALF)
        .then_some((s.at + s.bars / 2, s.end()))
}

/// 展開直前のリズム変化 (キックの `acc_*`。止め・3-3-2 など) の小節
fn accent_bars(b: &Builder) -> Vec<u32> {
    b.tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .filter(|c| c.clip.starts_with("acc_"))
        .map(|c| c.at.bar)
        .collect()
}

/// `a` から `n` 小節を clip で埋める。`skip` の小節は飛ばす
fn put_except(b: &mut Builder, track: &str, clip: &str, a: u32, n: u32, skip: &[u32]) {
    let mut from = a;
    for bar in a..a + n {
        if skip.contains(&bar) {
            b.put(track, clip, from, bar - from);
            from = bar + 1;
        }
    }
    b.put(track, clip, from, a + n - from);
}

/// ジャングルの要素 (docs/sound_design.md「ダブステップ」): ハーフタイムの骨組み (キック 1 拍目・3 拍目のスネア) は
/// そのままに、ブレイクのスネア (`brk`) のゴーストノート、4・8 小節目のブレイクビーツ風のフィル、16 分のシャッフル
/// (ハット・ボンゴ) を足す。ドロップの一部 (16 小節のドロップの後半 8 小節 1/2、2 回目以降の 8 小節のドロップの
/// 最後の 4 小節 0.35) はブレイクビーツ寄りの密な刻み (`dub_brk`) に替える。展開直前のリズム変化の小節には置かない
pub fn jungle(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "jungle");
    // ハット・ボンゴのシャッフルは 15 % の曲だけ (まっすぐが 8〜9 割。docs/genres/melodic-dubstep.md 2.5。乱数を引く回数は同じ)
    let shuffle = rng.chance(SHUFFLE_SONGS);
    let ghost = *rng.pick(&["dub_ghost", "dub_ghost2"]);
    let skip = accent_bars(b);
    let keep = four_floor(p);
    let mut drops = 0;
    for s in &p.secs {
        let (a, n, e) = (s.at, s.bars, s.end());
        let (from, dense) = match s.part {
            Part::Drop | Part::Riff => {
                drops += 1;
                let dense = if n >= 16 && rng.chance(0.5) {
                    a + 8
                } else if drops > 1 && n >= 8 && rng.chance(0.35) {
                    e - 4
                } else {
                    e
                };
                let bongo = if shuffle { "dub_shuffle" } else { "dub_bongo" };
                put_except(b, "bongo", bongo, a + n / 2, n - n / 2, &skip);
                (a, dense)
            }
            // ヴァースは後半だけゴーストノート (8 小節のヴァースは頭から)
            Part::Verse => (if n > 8 { a + n / 2 } else { a }, e),
            _ => continue,
        };
        put_except(b, "brk", ghost, from, dense - from, &skip);
        put_except(b, "brk", "dub_brk", dense, e - dense, &skip);
        for k in (a + 3..dense).step_by(4) {
            if k >= from && !skip.contains(&k) && rng.chance(0.5) {
                b.put("brk", "fill_dub_brk", k, 1);
            }
        }
    }
    // 16 分のハットをシャッフルに (ハーフタイムの区間だけ。ビルド・DJ 用の区間はまっすぐのまま)
    if shuffle {
        let t = b.tracks.iter_mut().find(|t| t.name == "hat").unwrap();
        for pl in t.clips.iter_mut() {
            let bar = pl.at.bar;
            if pl.param.is_none()
                && pl.clip == "sixteenths"
                && !keep.iter().any(|&(a, e)| (a..e).contains(&bar))
            {
                pl.clip = "dub_hat_shuf".into();
            }
        }
    }
}

/// ハットのシャッフルの曲の割合 (仕様 4 ではまっすぐが 8〜9 割の残りの中ほど。0.6 から)
pub const SHUFFLE_SONGS: f64 = 0.15;

/// ダブの要素: コードの一部の小節だけディレイを深くして飛ばす (4 小節ごとの最後の小節の後半、0.4)、
/// ダブサイレン (ブレイク・落ちサビの頭、ドロップ明けのヴァースの頭、各 0.5)
pub fn dub_fx(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "dub-fx");
    let mix = b.env("dub_throw_mix", "0=-1 2=-1 2=0.55 4=0.55", false);
    let fb = b.env("dub_throw_fb", "0=0.35 2=0.35 2=0.62 4=0.62", false);
    // 飛ばしの間 (小節の後半) だけテープ風に揺らす
    let (w, f) = crate::compose::sound::TAPE_WEAK;
    let wow = b.env("dub_throw_wow", &format!("0=0 2=0 2={w} 4={w}"), false);
    let flutter = b.env("dub_throw_flutter", &format!("0=0 2=0 2={f} 4={f}"), false);
    let chords: Vec<(u32, u32)> = b
        .tracks
        .iter()
        .filter(|t| t.name == "chords")
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.is_none())
        .map(|c| {
            (
                c.at.bar,
                c.at.bar + c.loops * (b.clips[&c.clip].body_len() / 4.0) as u32,
            )
        })
        .collect();
    let mut prev = None;
    for s in &p.secs {
        let (a, e) = (s.at, s.end());
        if matches!(s.part, Part::Drop | Part::Riff | Part::Verse) {
            for k in (a + 3..e).step_by(4) {
                if chords.iter().any(|&(x, y)| (x..y).contains(&k)) && rng.chance(0.4) {
                    b.auto("chords", &mix, k, "fx.delay.mix");
                    b.auto("chords", &fb, k, "fx.delay.feedback");
                    b.auto("chords", &wow, k, "fx.delay.wow");
                    b.auto("chords", &flutter, k, "fx.delay.flutter");
                    if k < p.bars {
                        b.hold("chords", "fx.delay.mix", k + 1, crate::compose::REST);
                        b.hold("chords", "fx.delay.feedback", k + 1, 0.35);
                        b.hold("chords", "fx.delay.wow", k + 1, 0.0);
                        b.hold("chords", "fx.delay.flutter", k + 1, 0.0);
                    }
                }
            }
        }
        let siren = matches!(s.part, Part::Break | Part::Quiet)
            || (s.part == Part::Verse && matches!(prev, Some(Part::Drop | Part::Riff)));
        if siren && rng.chance(0.5) {
            b.put("siren", "fx_dub_siren", a, 1);
        }
        prev = Some(s.part);
    }
}

/// ウォブルベースのフィルタの LFO の周期と深さをセクションごと (ドロップは 4 小節ごと) に置く。
/// ドロップは 4 小節ごとのレートの並び ([`DROP_RATES`]。小節・半小節・1 拍で切り替わる) を、
/// ビルドは 1/4 → 1/8 → 1/8T → 1/16 → 1/16T → 1/32 と速める。ヴァース・ブリッジは遅いレート ([`VERSE_RATES`]) で浅く
pub fn wobble(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "wobble");
    let mut vrng = Rng::new(p.seed, "wobble-verse");
    let mut brng = Rng::new(p.seed, "wobble-b");
    let mut drops = 0;
    for s in &p.secs {
        let (a, n) = (s.at, s.bars);
        match s.part {
            // 4 小節ごとに 1 つの段の env (オートメーションは 4 小節の格子に置く)。2 回目以降のドロップは
            // 細かい並び (DROP_RATES_B、専用の乱数。元の系列も同じだけ引いて並びをずらさない)
            Part::Drop | Part::Riff => {
                drops += 1;
                b.hold("bass", "filter.lfo_depth", a, DEPTH_DROP);
                for k in (0..n).step_by(4) {
                    let pat = *rng.pick(DROP_RATES);
                    let pat = if drops > 1 {
                        *brng.pick(DROP_RATES_B)
                    } else {
                        pat
                    };
                    let c = steps(b, &segments(pat));
                    b.auto("bass", &c, a + k, "filter.lfo_period");
                }
            }
            // 段の長さ n / 2 拍 (n は 4 の倍数) はどの周期でも割り切れる (4T は使わない)
            Part::Build | Part::BMelo => {
                b.hold("bass", "filter.lfo_depth", a, DEPTH_BUILD);
                let rates = ["4", "4", "8", "8T", "8T", "16", "16T", "32"];
                let segs: Vec<(f32, f32)> =
                    rates.iter().map(|r| (n as f32 / 2.0, period(r))).collect();
                let c = steps(b, &segs);
                b.auto("bass", &c, a, "filter.lfo_period");
            }
            // ヴァース・ブリッジ: 控えめなウォブル (遅いレート・浅い・休符で間を空ける)。音量は下げない
            Part::Verse | Part::Bridge => {
                b.hold("bass", "filter.lfo_depth", a, DEPTH_VERSE);
                for k in (0..n).step_by(4) {
                    let pat = *vrng.pick(VERSE_RATES);
                    let c = steps(b, &segments(pat));
                    b.auto("bass", &c, a + k, "filter.lfo_period");
                }
            }
            _ => {
                b.hold("bass", "filter.lfo_depth", a, DEPTH_CALM);
                b.hold("bass", "filter.lfo_period", a, 2.0);
            }
        }
    }
}

/// グロウルベースの位置の基準と lfo1 → osc1 の深さ: ドロップの外 (位置は止め、FM の半分の終わり = 倍音の多い所。
/// フィルタのウォブルが開閉する素材を saw に近い厚さで残す。位置の低い所は倍音が少なく、HP 150 Hz で痩せる)
const GROWL_CALM: (f32, f32) = (0.5, 0.0);
/// ドロップの前半 (8 小節。位置 0.25〜0.75 = FM の「ウォ」→ 潰れ始め)・後半 (16 小節のドロップの 9 小節目から。
/// 1 小節かけて基準を上げ、0.3〜0.9 の荒い側へ)
const GROWL_DROP: (f32, f32) = (0.5, 0.25);
const GROWL_DROP_B: (f32, f32) = (0.6, 0.3);
/// lfo1 の周期 (拍) の候補と重み: 1/2 (資料の Trigger 1/2) を主に、1 小節と 1/4 を混ぜる。4 小節ごとに選ぶ
const GROWL_RATES: &[(f32, f64)] = &[(2.0, 0.5), (4.0, 0.25), (1.0, 0.25)];
/// グロウルの音量 (ウォブルの 0.37 の +1.5 dB。OTT の下向きの圧縮で下がる分を戻し、曲全体の RMS をウォブルの曲と揃える)
const GROWL_VOLUME: f32 = 0.44;
/// グロウルの後段の OTT の深さ (浅く。0.35 では下向きの圧縮でベースが 6 dB 以上下がった)
const GROWL_OTT: f32 = 0.25;

/// グロウルベース (`bass` に表 growl を差した曲だけ) の位置・深さ・LFO の速さをセクションごとに置く (`wobble` の後)。
/// ドロップだけ位置を動かし、外は止める。乱数は専用の系列 (`dub-growl`)
pub fn growl(b: &mut Builder, p: &Plan) {
    if !b.oscs.iter().any(|o| o.track == "bass") {
        return;
    }
    let mut rng = Rng::new(p.seed, "dub-growl");
    let set = |b: &mut Builder, bar: u32, (pos, depth): (f32, f32)| {
        b.hold("bass", growl::POSITION, bar, pos);
        b.hold("bass", growl::DEPTH, bar, depth);
    };
    for s in &p.secs {
        let (a, n) = (s.at, s.bars);
        if !matches!(s.part, Part::Drop | Part::Riff) {
            set(b, a, GROWL_CALM);
            continue;
        }
        set(b, a, GROWL_DROP);
        if n >= 16 {
            // 1 小節で上げてドロップの終わりまで保つ (オートメーションの配置は 4 小節の格子に置く。レンダラは配置の間を
            // 直線で結ぶので、終わりまで 1 つの env にする)
            let (x, y, len) = (GROWL_DROP.0, GROWL_DROP_B.0, (n - 8) * 4);
            let c = b.env(
                &format!("growl_up_{x}_{y}_{len}"),
                &format!("0={x} 4={y} {len}={y}"),
                false,
            );
            b.auto("bass", &c, a + 8, growl::POSITION);
            b.hold("bass", growl::DEPTH, a + 8, GROWL_DROP_B.1);
        }
        for k in (0..n).step_by(4) {
            let r = *rng.weighted(GROWL_RATES);
            b.hold("bass", growl::RATE, a + k, r);
        }
    }
}

/// ドロップのベースの型を曲構造に合わせて差し替える (docs/genres.md 5d.2)。`wobble` の前に呼ぶ
/// (ヴァースの呼びかけと応答のウォブルは `rhythm::sparse` が選ぶ)。
/// - 16 小節のドロップ: 前半 8 小節 (A) と後半 8 小節 (B) で型を変える。2 回目以降のドロップは A と B を入れ替えた変形
///   (8 小節のドロップは 1 回目が A、2 回目以降が B)
pub fn bass_form(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "dub-bass-form");
    let mut drops = 0;
    for s in p
        .secs
        .iter()
        .filter(|s| matches!(s.part, Part::Drop | Part::Riff))
    {
        let (a, n, e) = (s.at, s.bars, s.end());
        drops += 1;
        // 型の配置だけ (キメなどの飾りは残す)
        let inside = |pl: &crate::score::Placement| {
            pl.param.is_none() && (a..e).contains(&pl.at.bar) && pl.clip.starts_with("bass_wob")
        };
        let t = b.tracks.iter_mut().find(|t| t.name == "bass").unwrap();
        let Some(main) = t
            .clips
            .iter()
            .find(|pl| inside(pl))
            .map(|pl| pl.clip.clone())
        else {
            continue;
        };
        // B の型: 刻みの多い dub_wob_chop か、今の型と違うウォブル
        let alt = *rng.pick(&[
            "dub_wob_chop",
            "dub_wob_chop",
            "bass_wob_gap",
            "bass_wob_oct",
        ]);
        let alt = if alt == main { "dub_wob_chop" } else { alt };
        let (first, second) = if drops == 1 {
            (main.as_str(), alt)
        } else {
            (alt, main.as_str())
        };
        let (first, second) = (first.to_string(), second.to_string());
        t.clips.retain(|pl| !inside(pl));
        if n >= 16 {
            b.put("bass", &first, a, 8);
            b.put("bass", &second, a + 8, n - 8);
        } else {
            b.put("bass", &first, a, n);
        }
    }
}

/// 掛け合いの型 (ドロップごと)
#[derive(Clone, Copy, PartialEq, Debug)]
enum Call {
    /// 2 小節ごとに、2 小節目の後半 2 拍を応答のベースに
    Half,
    /// 4 小節ごとに、4 小節目を丸ごと応答のベースに
    Bar,
    /// 毎小節、最後の 1 拍を応答のベースに (速い掛け合い。2 回目以降のドロップだけ)
    Beat,
    /// 偶数小節は後半 2 拍、奇数小節は最後の 1 拍 (最後のドロップで直前が `Beat` のとき。毎小節に応答)
    Both,
}

/// 応答のベース (bass2) の 1 小節のフレーズ (follow: root)。記号 → (応答の頭の拍, 音符)。`-` は休み
fn response(c: char) -> (f64, &'static str) {
    match c {
        'h' => (2.0, ".:2 1:8. 1:16 .:8 1:8"),
        'H' => (2.0, ".:2 1:4 8:8 1:8"),
        'b' => (0.0, "1:8. 1:16 .:8 1:8 1:4 8:8 1:8"),
        't' => (3.0, ".:2. 1:16 1 1 1"),
        _ => (4.0, ".:1"),
    }
}

/// ベースだけで鳴らす場面で抜く上物のトラック
const UPPERS: &[&str] = &[
    "pad", "pad2", "chords", "wall", "lead", "lead2", "lead_oct", "keys", "vox", "siren", "perc",
    "bongo",
];
/// 「数拍ベースだけ」の場面で抜く打楽器
const DRUMS: &[&str] = &["kick", "kick_sc", "clap", "snare", "hat", "ohat", "brk"];

/// 上物のドロップでの音量の倍率 (−3 dB) と主旋律 (−1.5 dB)、ウォブルの音量の倍率 (+1.5 dB)
const UPPER_DROP: f32 = 0.71;
const LEAD_DROP: f32 = 0.84;
const BASS_DROP: f32 = 1.19;

/// `bar` を含む 4 小節の格子の頭の小節 (1・5・9…)
fn block(bar: u32) -> u32 {
    bar - (bar - 1) % 4
}

/// ドロップの中で入力ゲインを閉じる区間: (トラック, 4 小節の格子の頭) → 格子の頭からの [x0, x1) 拍
type Mutes = BTreeMap<(String, u32), Vec<(f64, f64)>>;

fn mute(m: &mut Mutes, track: &str, bar: u32, x0: f64, x1: f64) {
    let blk = block(bar);
    let off = ((bar - blk) * 4) as f64;
    m.entry((track.into(), blk))
        .or_default()
        .push((off + x0, off + x1));
}

/// 閉じる区間を 4 小節の格子ごとに 1 つの env (`dub_mute_*`) にして、格子の頭に置く (端は 0.03 拍で繋ぐ。fx の前で
/// 閉じるのでリバーブ・ディレイの余韻は残る)。env は 1 で始まり 1 で終わる (前後の入力ゲインの配置との間を 1 のまま繋ぐ)。
/// ドロップ前のギャップ (`gap_in_*`、全トラックの直接音が止まる) と名前で区別する
fn put_mutes(b: &mut Builder, m: Mutes) {
    let r = |x: f64| (x * 1000.0).round() / 1000.0;
    for ((track, blk), mut iv) in m {
        if !b.has(&track) {
            continue;
        }
        iv.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut pts = vec!["0=1".to_string()];
        let mut name = vec![];
        for (x0, x1) in iv {
            pts.push(format!(
                "{x0}=1 {}=0 {}=0 {x1}=1",
                r(x0 + 0.03),
                r(x1 - 0.03)
            ));
            name.push(format!("{x0}-{x1}"));
        }
        pts.push("16=1".into());
        let c = b.env(
            &format!("dub_mute_{}", name.join("_")),
            &pts.join(" "),
            false,
        );
        b.auto(&track, &c, blk, "input");
    }
}

/// トーキングベースの曲の割合 (推測)
const TALK_SONGS: f64 = 0.5;
/// トーキングベースの音量 (OTT 込みで、応答の間の RMS を FM のグロウルと揃える)
const TALK_VOLUME: f32 = 0.45;

/// トーキングベースの曲 (専用の系列 `dub-talk`) なら、応答のベース `bass2` を写したトラック `talk` を足す
/// (docs/sound_issues_plan.md P14 の B、docs/genres/melodic-dubstep.md 8 章)。ギャップの入力ゲインの配置も写す。
/// 音源の種は譜面の中の順番で決まるので、ほかのトラックの音が変わらないよう最後に足す
fn add_talk(b: &mut Builder, p: &Plan) -> bool {
    let mut rng = Rng::new(p.seed, "dub-talk");
    if !rng.chance(TALK_SONGS) {
        return false;
    }
    let t = b.tracks.iter().find(|t| t.name == "bass2").unwrap();
    let (mut fx, clips) = (t.fx.clone(), t.clips.clone());
    // 歪み (フィルタの後) → OTT → EQ → サイドチェイン
    fx.insert(1, growl::ott(GROWL_OTT));
    let inst = Instrument::Synth(talking::talking_bass(&mut rng));
    b.track("talk", inst, TALK_VOLUME, 0.0, fx, (Follow::Root, -2));
    b.tracks.last_mut().unwrap().clips = clips;
    true
}

/// フィルタを開く入りのベースは元のカットオフ (281 Hz 前後) でなく 1200 Hz まで開き、その後も開いたままにする
/// (フィルタを閉じる終わりも 1200 Hz から)。元へ戻すとこの入りの曲だけ小さくなり、曲ごとの音量のばらつきが上限を超える
fn open_bass(b: &mut Builder, p: &Plan) {
    if p.intro != IntroKind::FilterOpen {
        return;
    }
    for s in &p.secs {
        let (a, n) = (s.at, s.bars);
        let (at, bars, from, to) = match s.part {
            Part::Intro => (a, n, 150.0, 1200.0),
            Part::Outro if p.outro == OutroKind::FilterClose => {
                (a + n / 2, n - n / 2, 1200.0, 150.0)
            }
            _ => continue,
        };
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "bass") {
            t.clips
                .retain(|c| c.param.as_deref() != Some("filter.cutoff") || c.at.bar != at);
        }
        b.sweep("bass", "filter.cutoff", at, bars, from, to);
    }
}

/// ドロップでベースを主役にする (docs/sound_design.md「ダブステップ」のベースを主役に)。全トラックが揃い、ギャップの
/// 入力ゲインを付けた後 (`form::gaps` の後) に呼ぶ。乱数は専用の系列 (`dub-call`・`dub-solo`)。
/// - ミックス: ドロップの間だけ上物 (パッド・コード・鍵盤・重ね) を −3 dB、主旋律を −1.5 dB、ウォブルを +1.5 dB。
///   ウォブルの歪みも少し深く (drive +0.6)
/// - 掛け合い: ウォブル (呼びかけ) と FM のグロウル `bass2` (応答) が交互に鳴る。応答の間はウォブルの入力を閉じる
///   (サブは鳴り続ける)。型 ([`Call`]) はドロップごとに選び、2 回目以降は前のドロップと違う型。最後のドロップは毎小節に
///   応答がある型 (最も厚くする)。1 回目の 16 小節のドロップは 5 小節目から (頭の 4 小節はウォブルだけで主題を示す)。
///   トーキングベースの曲の 2 回目以降のドロップは `bass2` の代わりに `talk` が応答する ([`add_talk`])。
///   グロウルの LFO の速さもドロップごとに変える。応答の clip は 4 小節の格子ごとに 1 つ (`dub_resp_*`)
/// - ベースだけの場面: ドロップごとに 4 小節のまとまりの終わりの 1〜2 小節で上物を抜き、ドラム + ベースだけにする。
///   半分の曲はその最後の 2 拍で打楽器も抜いてベース (+ サブ・応答) だけにする (ベースとサブは閉じないので、全部の
///   直接音が止まることは無い)。展開直前のリズム変化・キメ・ドロップの最後の小節は避ける
pub fn bass_lead(b: &mut Builder, p: &Plan) {
    open_bass(b, p);
    let mut crng = Rng::new(p.seed, "dub-call");
    let mut srng = Rng::new(p.seed, "dub-solo");
    let skip = accent_bars(b);
    let drive = b
        .tracks
        .iter()
        .find(|t| t.name == "bass")
        .and_then(|t| {
            t.fx.iter().find_map(|f| match f {
                FxSpec::Drive(d) => Some(d.amount),
                _ => None,
            })
        })
        .unwrap_or(2.4);
    let peaks: Vec<&crate::compose::Sec> = p
        .secs
        .iter()
        .filter(|s| matches!(s.part, Part::Drop | Part::Riff))
        .collect();
    // ドロップが 1 回だけの曲では出番が無いので足さない
    let talk = peaks.len() > 1 && add_talk(b, p);
    let mut mutes = Mutes::new();
    // (4 小節の格子の頭, トラック) → 小節ごとの応答
    let mut resp: BTreeMap<(u32, &str), [char; 4]> = BTreeMap::new();
    let mut prev: Option<Call> = None;
    for (i, s) in peaks.iter().enumerate() {
        let (a, n, e) = (s.at, s.bars, s.end());
        let first = i == 0;
        let last = i + 1 == peaks.len();
        let back = e <= p.bars;
        // ミックス (セクションの頭で効いている音量に掛け、終わりで元に戻す)
        for t in UPPERS
            .iter()
            .copied()
            .filter(|t| !matches!(*t, "siren" | "perc" | "bongo" | "wall"))
            .chain(["bass"])
        {
            let f = match t {
                "bass" => BASS_DROP,
                "lead" => LEAD_DROP,
                _ => UPPER_DROP,
            };
            let (Some(v), Some(after)) = (vol_at(b, t, a), vol_at(b, t, e)) else {
                continue;
            };
            b.hold(t, "volume", a, (v * f * 1000.0).round() / 1000.0);
            if back {
                b.hold(t, "volume", e, after);
            }
        }
        b.hold("bass", "fx.drive.amount", a, drive + 0.6);
        if back {
            b.hold("bass", "fx.drive.amount", e, drive);
        }
        // 掛け合い
        let w: &[(Call, f64)] = if first {
            &[(Call::Half, 0.6), (Call::Bar, 0.4)]
        } else {
            &[(Call::Half, 0.3), (Call::Bar, 0.3), (Call::Beat, 0.4)]
        };
        let w: Vec<(Call, f64)> = w.iter().copied().filter(|x| Some(x.0) != prev).collect();
        let call = *crng.weighted(&w);
        // 最後のドロップ (2 回目以降) は毎小節に応答 (他のドロップより応答の小節が少なくならない)
        let call = match (last && !first, prev) {
            (true, Some(Call::Beat)) => Call::Both,
            (true, _) => Call::Beat,
            _ => call,
        };
        prev = Some(call);
        let sync = *crng.pick(&[0.25, 1.0 / 6.0, 0.125]);
        // トーキングベースの曲の 2 回目以降のドロップは、FM のグロウルの代わりに `talk` が応答する
        let answer = if talk && !first { "talk" } else { "bass2" };
        if answer == "bass2" {
            b.hold(answer, "lfo1.sync", a, sync);
        }
        let from = if first && n >= 16 { a + 4 } else { a };
        let mut half = 0;
        for bar in from..e - 1 {
            let k = bar - a;
            let code = match call {
                Call::Half | Call::Both if k % 2 == 1 => {
                    half += 1;
                    if half % 2 == 1 { 'h' } else { 'H' }
                }
                Call::Bar if k % 4 == 3 => 'b',
                Call::Beat | Call::Both => 't',
                _ => continue,
            };
            if skip.contains(&bar) || p.kime == Some(bar) {
                continue;
            }
            resp.entry((block(bar), answer)).or_insert(['-'; 4])[((bar - 1) % 4) as usize] = code;
            mute(&mut mutes, "bass", bar, response(code).0, 4.0);
        }
        // ベースだけの場面 (4 小節のまとまりの終わり。ドロップの最後の小節は除く)
        let cands: Vec<u32> = (a + 3..e - 1)
            .step_by(4)
            .filter(|k| !skip.contains(k) && p.kime != Some(*k))
            .collect();
        if cands.is_empty() {
            continue;
        }
        let k = *srng.pick(&cands);
        let two = srng.chance(0.4) && !skip.contains(&(k - 1)) && p.kime != Some(k - 1);
        let bare = srng.chance(0.5);
        let (at, len) = if two { (k - 1, 8.0) } else { (k, 4.0) };
        for t in UPPERS {
            mute(&mut mutes, t, at, 0.0, len);
        }
        if bare {
            for t in DRUMS {
                mute(&mut mutes, t, k, 2.0, 4.0);
            }
        }
    }
    // 応答の clip (4 小節の格子ごと)
    for ((blk, answer), codes) in resp {
        let name = format!("dub_resp_{}", codes.iter().collect::<String>());
        let text: Vec<&str> = codes.iter().map(|&c| response(c).1).collect();
        b.notes(&name, &text.join(" | "));
        b.put(answer, &name, blk, 4);
    }
    put_mutes(b, mutes);
}

/// (長さ (拍), 値) の段を並べた env の clip (段の境目は同じ時刻の 2 点で跳ぶ)
fn steps(b: &mut Builder, segs: &[(f32, f32)]) -> String {
    let (mut text, mut name, mut t) = (vec![], vec![], 0.0);
    for &(len, v) in segs {
        text.push(format!("{t}={v} {}={v}", t + len));
        name.push(format!("{v:.3}x{len}"));
        t += len;
    }
    b.env(&format!("wob_{}", name.join("_")), &text.join(" "), false)
}

/// ビルドなどのロングトーン (`vox`) の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/melodic-dubstep.md「vox と lead2」)
const VOXES: &[crate::compose::sound::Alt] = &[
    (Preset::DubPad, 0.5, 0.15, |s| {
        (s.voices, s.attack, s.release) = (4, 0.12, 0.5);
        (s.filter.cutoff, s.filter.lfo_depth) = (1800.0, 0.2);
    }),
    (Preset::ChoirPad, 0.28, 0.146, |s| {
        (s.voices, s.attack, s.release) = (4, 0.15, 0.5);
        (s.filter.cutoff, s.osc2_level) = (900.0, 0.2);
    }),
    (Preset::StringPad, 0.22, 0.139, |s| {
        (s.voices, s.attack, s.release) = (4, 0.18, 0.5);
        s.filter.cutoff = 2400.0;
    }),
];

/// オクターブ上の重ね (`lead2`) の候補 (並びは [`VOXES`] と同じ)
const LEAD2S: &[crate::compose::sound::Alt] = &[
    (Preset::DubKeys, 0.5, 0.1, |s| {
        (s.decay, s.sustain) = (0.7, 0.0);
    }),
    (Preset::DubBellKeys, 0.28, 0.1, |s| {
        (s.decay, s.sustain) = (0.9, 0.0);
    }),
    (Preset::Pluck, 0.22, 0.2, |s| {
        (s.decay, s.release, s.voices) = (0.4, 0.2, 4);
        (s.filter.cutoff, s.filter.env) = (800.0, 2.2);
    }),
];

/// 7 割の曲 (推測) は、ブレイクの主題を物理モデルのピアノで弾く (docs/genres/melodic-dubstep.md 16 章)。
/// アルペジオが物理モデルの曲は除く (同じ音色・同じ高さで主題が紛れる)
fn finish(s: &mut Draft, p: &Plan) {
    let ks =
        |i: &Instrument| matches!(i, Instrument::Synth(x) if x.preset == Some(Preset::KsPluck));
    let arp = s.tracks.iter().find(|t| t.name == "arp");
    if arp.is_some_and(|t| !ks(&t.inst)) && piano::chosen(p, "arp", ARP_PIANO) {
        return;
    }
    piano::move_breaks(s, p, 0.7, 1.0);
}

/// ダブステップの音程のあるパートのトラック
pub fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "dubstep-sound");
    // 鍵盤 (コード・主題) の音色: dub_keys かベルの鍵盤 (専用の乱数。倍率はソロの RMS を揃える音量)
    let (keys_p, keys_g) = *Rng::new(p.seed, "preset:dubstep").pick(&[
        (Preset::DubKeys, 1.0),
        (Preset::DubBellKeys, BELL_KEYS_GAIN),
    ]);
    let lo = p.lead_oct;
    let beat_ms = 60_000.0 / crate::compose::SOUND_BPM as f32;

    // ウォブルベース: 中低域 (110 Hz〜4 kHz) を持ち、200 Hz〜2 kHz の「うなり」を前に出す (レゾナンス 0.6 の山が
    // 開閉で中音域を通る + ドライブの倍音)。最低域はサブ。刺さる帯域 (2.5 kHz) は少し削るが高域は抑えすぎない
    // (5 kHz の高域シェルフ -3 dB・LP 5 kHz)。3 曲に 1 曲はリース (デチューンした saw のうなり) にする。
    // 中央 (モノ) に置き、キックで軽く下げる
    let reese = Rng::new(p.seed, "dub-reese").chance(0.3);
    let cut = (260.0 + 40.0 * rng.f()).round() as f32;
    let (preset, cut) = if reese {
        (Preset::DubReese, cut + 140.0)
    } else {
        (Preset::DubWobble, cut)
    };
    // レゾナンスはウォブル 0.6 → 0.7・リース 0.35 → 0.45 (開閉の山の「うなり」を強く)、800 Hz を +2 dB (中域を前へ。
    // トラックの EQ)
    let inst = synth(preset, |s| {
        s.filter.cutoff = cut;
        s.filter.reso = ((s.filter.reso + 0.1) * 100.0).round() / 100.0;
    });
    let mut bass_fx = vec![
        fx!(Drive {
            amount: 2.4,
            mix: 0.45
        }),
        fx!(Eq {
            hp: 110.0,
            lp: 5000.0,
            mid: 2.0,
            mid_freq: 800.0,
            mid2: -2.0,
            mid2_freq: 2500.0,
            high: -3.0,
            high_freq: 5000.0
        }),
        sidechain(6.0, 4.0, 1.0, (0.3 * beat_ms).round()),
    ];
    if reese {
        b.track("bass", inst, 0.37, 0.0, bass_fx, (Follow::Root, -2));
    } else {
        // ウォブルの曲は主のオシレータに表 growl を差したグロウルベース (docs/sound_issues_plan.md P14 の A、
        // docs/genres/melodic-dubstep.md 7 章)。フィルタのウォブルはそのまま、ドロップだけ位置を lfo1 で動かす ([`growl`])。
        // 後段は歪み → OTT (浅く) → EQ (HP 150 Hz。最低域はサブのトラック)。リースの曲 (3 割) は今のまま
        bass_fx.insert(1, growl::ott(GROWL_OTT));
        // 2.5 kHz の谷は -2 → -6 dB、LP は 5 → 4 kHz (位置の高い所の倍音と OTT の持ち上げが、リードの 1〜5 kHz に被るので)
        if let FxSpec::Eq(e) = &mut bass_fx[2] {
            (e.hp, e.mid2, e.lp) = (150.0, -6.0, 4000.0);
        }
        growl::growl_bass(
            b,
            "bass",
            inst,
            GROWL_CALM.0,
            0.0,
            GROWL_VOLUME,
            bass_fx,
            (Follow::Root, -2),
        );
    }

    // 応答のベース (ドロップの掛け合い。`bass_lead` が置く): FM のグロウル。テンポ同期の LFO1 で変調指数 (うなり) と
    // カットオフを揺らし、バンドパス (レゾナンス強め) をフィルタの LFO で動かして母音のように (yoi / yai)。
    // 歪ませてから 4.5 kHz のローパスで尖りを取る。最低域はサブが持つので 150 Hz から上。中央 (モノ)
    b.track(
        "bass2",
        synth(Preset::FmBass, |s| {
            (s.fm_ratio, s.fm_index, s.sub) = (1.0, 2.0, 0.0);
            (s.glide, s.decay, s.sustain, s.release) = (0.03, 0.3, 0.85, 0.06);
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
        0.34,
        0.0,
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
            sidechain(6.0, 4.0, 1.0, (0.3 * beat_ms).round()),
        ],
        (Follow::Root, -2),
    );

    // サブベース: ウォブルの配置を写す (compose::layer_low)。サインで 150 Hz まで、キックの頭で深く下げる (中央・ドライ)
    b.track(
        "sub",
        synth(Preset::DubSub, |_| {}),
        0.25,
        0.0,
        vec![
            fx!(Eq {
                hp: 28.0,
                lp: 150.0
            }),
            duck("kick", 0.8, 0.6),
        ],
        (Follow::Root, -2),
    );

    // パッド: 柔らかく広い。キックでゆっくりうねらせる (ハーフタイムなので 2 拍で戻す)
    // (または息のパッド。候補の乱数は役割ごとの専用の系列)
    let (pad_p, pad_g) = *Rng::new(p.seed, "preset:dubstep:pad")
        .pick(&[(Preset::DubPad, 1.0), (Preset::DubAirPad, AIR_PAD_GAIN)]);
    b.track(
        "pad",
        synth(pad_p, |_| {}),
        0.12 * pad_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                high: -2.0, // -3 → -2 (高域の戻し)
                high_freq: 6000.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.3,
                phase: 0.5
            }),
            fx!(Reverb {
                size: 0.85,
                mix: 0.3,
                predelay: 30.0,
                lowcut: 250.0,
                highcut: 6000.0
            }),
            duck("kick", 0.4, 2.0),
            fx!(Width { amount: 1.9 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ブレイク・落ちサビ): 同じ音色を 1 オクターブ上で薄く (リバーブは足さない)
    b.track(
        "pad2",
        synth(Preset::DubPad, |s| s.filter.cutoff = 2500.0),
        0.06,
        0.1,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -4.0,
                high_freq: 6000.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.3,
                phase: 0.5
            }),
            duck("kick", 0.3, 2.0),
            fx!(Width { amount: 1.9 }),
        ],
        (Follow::ChordNear, 1),
    );

    // まばらなコード: 鍵盤の和音を 1 拍目 (+ 2 拍目の裏) に置き、付点 8 分のディレイで余韻を伸ばす
    b.track(
        "chords",
        synth(keys_p, |s| s.decay = 1.2),
        0.14 * keys_g,
        -0.15,
        vec![
            fx!(Eq {
                hp: 220.0,
                mid2: -2.0,
                mid2_freq: 3000.0,
                high: -2.0, // -3 → -2 (高域の戻し)
                high_freq: 6000.0
            }),
            sidechain(4.0, 4.0, 2.0, 150.0),
            delay(0.75, 0.35, 0.22, 400.0),
        ],
        (Follow::ChordNear, 0),
    );

    // ドロップの壁 (docs/genres/melodic-dubstep.md 2 章): デチューンしたスーパーソーの和音 (ユニゾン 7。uk-hardcore・
    // future-bass の和音と同じ上限) を白玉で鳴らし続け、キック (1 拍目) とスネア (3 拍目) の深いダッキングでうねらせる。
    // 主旋律の帯域 (2.5〜3.5 kHz) を空ける。大きめのホール (減衰 2〜3 秒) を掛け、その後ろでキックとスネアで強くダッキングして
    // 残響ごと拍で引かせる (回答 6。big-room の `stab_hall` と同じ並び。曲の上限 7 本は brk のルームを外して回す)。
    // ドロップの間だけの上物なので `bass_lead` のミックスの倍率は掛けない
    b.track(
        "wall",
        synth(Preset::Supersaw, |s| {
            (s.unison, s.detune, s.spread, s.uni_mix) = (7, 0.24, 0.85, 0.8);
            (s.voices, s.attack, s.decay, s.sustain, s.release) = (6, 0.01, 0.6, 0.85, 0.3);
            s.filter.cutoff = 4000.0;
        }),
        0.09,
        0.0,
        vec![
            fx!(Eq {
                hp: 220.0,
                mid2: -3.0,
                mid2_freq: 3000.0,
                high: -2.0,
                high_freq: 7000.0
            }),
            // 帰還 0.7 + 0.28 × size: size 0.8 で減衰 2.5〜3 秒ほど [推測。Freeverb のコムの長さからの見積もり]
            fx!(Reverb {
                size: 0.8,
                mix: WALL_HALL,
                width: 0.7,
                predelay: 20.0,
                lowcut: 300.0,
                highcut: 7000.0
            }),
            duck("kick", 0.7, 1.5),
            duck("clap", 0.5, 1.0),
            fx!(Width { amount: 1.8 }),
        ],
        (Follow::ChordNear, 0),
    );

    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.8,
            mix: mix,
            predelay: 25.0,
            lowcut: 300.0,
            highcut: 6500.0
        })
    };
    // ブレイクのアルペジオ (`break_arp`。鳴らす曲だけ): ピアノかギター風のプラック (Karplus-Strong) を半々 (専用の系列)。
    // 音ごとに左右へ振り、付点 8 分のディレイで広げる (リバーブは曲の上限 7 本 (`sound_chains`) に掛かるので足さない)。音量は憶測 (gabber の鍵盤のピアノ・共通の KS のアルペジオから)
    if arp_on(p) {
        let piano = Rng::new(p.seed, "preset:dubstep:arp").chance(0.5);
        let (inst, vol) = if piano {
            let i = synth(Preset::GrandPiano, |s| {
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 1.2, 0.0, 0.4);
                s.voices = 8;
            });
            (i, 0.3)
        } else {
            let i = synth(Preset::KsPluck, |s| {
                (s.attack, s.decay, s.sustain, s.release) = (0.001, 0.6, 1.0, 0.2);
                (s.ks_damp, s.voices) = (0.3, 4);
                (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, ARP_CUT);
            });
            (i, 0.17)
        };
        b.track(
            "arp",
            inst,
            vol,
            0.0,
            vec![
                fx!(Eq {
                    hp: 250.0,
                    mid2: -2.0,
                    mid2_freq: 3000.0
                }),
                fx!(Notepan {
                    mode: crate::fx::NotepanMode::Alternate,
                    depth: 0.6
                }),
                sidechain(6.0, 4.0, 2.0, 140.0),
                delay(0.75, 0.4, 0.3, 400.0),
            ],
            (Follow::Chord, 0),
        );
        // ピアノの曲のうち 7 割は物理モデルのピアノ (割合は推測。docs/physical_piano.md 1.2)
        if piano {
            piano::swap(b, p, "arp", ARP_PIANO, 0.70);
        }
    }
    // リード: 歌うような saw のリード。付点 8 分 / 4 分のディレイとホール
    let dly = *rng.pick(&[0.75, 0.75, 1.0]);
    b.track(
        "lead",
        synth(Preset::DubLead, |_| {}),
        0.26,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3500.0,
                // 6 kHz から上のシェルフ (-4 dB) は外した (高域の戻し)
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dly, 0.35, 0.2, 400.0),
            hall(0.22),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): 鍵盤の音で薄く短く (リバーブ無し)
    let (inst, vol) = crate::compose::sound::pick_alt(p, "lead2", LEAD2S);
    b.track(
        "lead2",
        inst,
        vol,
        0.25,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -4.0,
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.5, 0.3, 0.2, 500.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (イントロの予告・落ちサビの主題)
    b.track(
        "keys",
        synth(keys_p, |_| {}),
        0.28 * keys_g,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 3000.0,
                high: -2.0, // -3 → -2 (高域の戻し)
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.22, 400.0),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ビルド・ブリッジのロングトーン: パッドの音色を速く立ち上げ、少し明るく
    let (inst, vol) = crate::compose::sound::pick_alt(p, "vox", VOXES);
    b.track(
        "vox",
        inst,
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                high: -2.0, // -3 → -2 (高域の戻し)
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
        ],
        (Follow::None, lo),
    );

    // --- ジャングル・ダブの要素 (`jungle`・`dub_fx` が置く) ---
    let none = (Follow::None, 0);
    // ブレイクのスネア: キット dub のスネアを高く短く明るく (ブレイクビーツの乾いたスネア)。ゴーストノート・フィル・
    // ブレイクビーツ寄りの刻みをこのトラックで鳴らす (3 拍目の太いスネアは clap のまま)
    b.track(
        "brk",
        drum(DrumKind::Snare, |d| {
            (d.kit, d.tune, d.decay, d.tone) = (DrumKit::Dub, 4.0, 0.45, 0.55)
        }),
        0.22,
        0.1,
        vec![
            // ノイズの 4〜6 kHz の山を削る (刺さらせない。8 kHz より上は残す)
            fx!(Eq {
                hp: 180.0,
                mid2: -5.0,
                mid2_freq: 5000.0
            }),
            // 小さいルーム (size 0.3・mix 0.12) は外した: 曲のリバーブ 7 本の枠をドロップの壁 (`wall`) のホールに回す
            // (ユーザーの仕様 2026-12-16 回答 6、docs/genres/melodic-dubstep.md 3 章)
        ],
        none,
    );
    // コンガ / ボンゴ風: キット dub のタムを高く短く (16 分のシャッフル)。ノートごとにパンを散らす
    b.track(
        "bongo",
        drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay, d.tone) = (DrumKit::Dub, 14.0, 0.35, 0.3)
        }),
        0.13,
        0.0,
        vec![fx!(Eq { hp: 200.0 }), fx!(Notepan { depth: 0.5 })],
        none,
    );
    // ダブサイレン: 深いディレイ (付点 8 分、帰還 0.6) で飛ばす (リバーブは足さない)。控えめな音量で左へ
    b.track(
        "siren",
        synth(Preset::DubSiren, |_| {}),
        0.06,
        -0.3,
        vec![
            fx!(Eq {
                hp: 300.0,
                high: -3.0,
                high_freq: 5000.0
            }),
            crate::compose::sound::tape(
                delay(0.75, 0.6, 0.45, 500.0),
                crate::compose::sound::TAPE_MID,
                0.65,
            ),
        ],
        (Follow::None, lo),
    );
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

/// ジャングル・ダブの要素のパターン (16 分の位置。8 = 3 拍目は clap の太いスネア)
const PATTERNS: &[(&str, &str)] = &[
    // スネアのゴーストノート (弱い 16 分の裏。3 拍目には置かない) 2 種
    (
        "dub_ghost",
        ".:16 . . x@38 . . x@32 . . . . . . x@42 . x@30",
    ),
    (
        "dub_ghost2",
        ".:16 . x@34 . . . . x@30 . . . . x@40 . . x@34",
    ),
    // ブレイクビーツ寄りの密な刻み (アーメン風に 16 分で刻むが、強いのは 3 拍目だけ。倍のテンポには聞かせない)
    (
        "dub_brk",
        ".:16 x@35 x@55 . x@45 . x@60 x@35 x@95 . x@50 x@70 . x@45 x@60 x@40",
    ),
    // 4・8 小節目のブレイクビーツ風のフィル (後半 2 拍を 16 分で刻み、最後を強く。名前の fill_ は 4 小節の格子の検査で飾り扱い)
    (
        "fill_dub_brk",
        ".:2 x:16@60 x@40 x@85 x@45 x@70 x@95 x@80 x@115",
    ),
    // 16 分のシャッフル (8 分の 3 連の 1・3 つ目 = 長短の 16 分) / まっすぐな 16 分の裏
    (
        "dub_shuffle",
        "x:8t@55 . x@35 x@65 . x@35 x@50 . x@35 x@65 . x@40",
    ),
    (
        "dub_bongo",
        ".:16 . x@45 . . x@40 . x@55 . . x@40 . . x@50 . .",
    ),
    // 16 分のシャッフルのハット (8 分の 3 連の 1・3 つ目)
    (
        "dub_hat_shuf",
        "x:8t@90 . x@55 x@80 . x@55 x@90 . x@55 x@80 . x@60",
    ),
    // ドロップの壁: 4 声の和音を 1 小節の白玉で (follow: chord_near)
    ("dub_wall", "[1 3 5 8]:1"),
    // スカンク: ハーフタイムの裏拍 (2・4 拍目) の短い和音 (follow: chord)
    (
        "dchord_skank",
        ".:4 [1 3 5 8]:16 .:16 .:8 .:4 [1 3 5 8]:16 .:16 .:8",
    ),
    // ダブサイレン (2 拍鳴らしてディレイで飛ばす。名前の fx_ は変わり目の FX と同じ飾り扱い)
    ("fx_dub_siren", "8:2 .:2"),
];

/// ブレイクのアルペジオを鳴らす曲の割合 (仕様 2「8〜9 割の曲」の中ほど)
pub const ARP_SONGS: f64 = 0.85;

/// ピアノのアルペジオを物理モデルにする割合 (推測)
const ARP_PIANO: f64 = 0.7;

/// ブレイクのアルペジオを鳴らす曲か (専用の系列)
fn arp_on(p: &Plan) -> bool {
    Rng::new(p.seed, "dub-arp").chance(ARP_SONGS)
}

/// ブレイクのアルペジオ (docs/genres/melodic-dubstep.md 2.3): ピアノかギター風のプラック (`tracks`) で、ブレイク・落ちサビ・
/// ブリッジの頭から鳴らし、続くビルドでもフィルタを開きながら鳴らし続けてドロップの壁へなだれ込む (ドロップでは止める)。
/// 静かなセクションの無い曲は最後のビルドだけ。型は 16 分 3 種・8 分 1 種 (専用の系列)。ビルドでは同じ型を 8 分で
pub fn break_arp(b: &mut Builder, p: &Plan) {
    if !arp_on(p) {
        return;
    }
    let mut r = Rng::new(p.seed, "dub-arp-shape");
    let (cycle, rate): (&[&str], u32) = *r.pick(&[
        (&["1", "3", "5", "8"][..], 16),
        (&["1", "5", "8", "10", "8", "5"][..], 16),
        (&["1", "5", "8", "5", "10", "5", "8", "5"][..], 16),
        (&["1", "3", "5", "8", "10", "8", "5", "3"][..], 8),
    ]);
    b.notes("dub_arp", &crate::compose::backing::arp_text(cycle, rate));
    // ビルドは 8 分 (スネアのロールと重なるので、ドロップより音数を多くしない: 「ドロップが最も厚い」`melody_quality`)
    b.notes(
        "dub_arp_build",
        &crate::compose::backing::arp_text(cycle, 8),
    );
    let calm = |x: Part| matches!(x, Part::Break | Part::Quiet | Part::Bridge);
    let mut builds: Vec<&Sec> = vec![];
    for (i, s) in p.secs.iter().enumerate() {
        if calm(s.part) {
            b.put("arp", "dub_arp", s.at, s.bars);
            b.hold("arp", "filter.cutoff", s.at, ARP_CUT);
        } else if s.part == Part::Build && i > 0 && calm(p.secs[i - 1].part) {
            builds.push(s);
        }
    }
    // 静かなセクションが無い曲は最後のビルドだけ
    if !p.secs.iter().any(|s| calm(s.part)) {
        builds.extend(p.secs.iter().rfind(|s| s.part == Part::Build));
    }
    for s in builds {
        b.put("arp", "dub_arp_build", s.at, s.bars);
        b.sweep("arp", "filter.cutoff", s.at, s.bars, ARP_CUT, 7000.0);
    }
    // シネマティック・イントロ (表のピアノ / プラック。ドラムとベースを抜いた行): 後半からフィルタを閉じ気味に (issue #8)
    for s in p.secs.iter().filter(|s| s.part == Part::Intro) {
        let a = s.at + s.bars / 2;
        b.put("arp", "dub_arp", a, s.end() - a);
        b.hold("arp", "filter.cutoff", a, ARP_CUT / 2.0);
    }
}

/// シネマティック・イントロの豊かなパッド和音 (表。issue #8): 高域のパッドを重ねる (ブレイクと同じ重ね方)
fn cinema_pad(b: &mut Builder, p: &Plan) {
    if !b.has("pad2") {
        return;
    }
    for s in p.secs.iter().filter(|s| s.part == Part::Intro) {
        b.put("pad2", "pad", s.at, s.bars);
    }
}

/// アルペジオのフィルタ (ブレイク。ビルドで 7 kHz まで開く)
const ARP_CUT: f32 = 3500.0;

/// 4 つ打ちで組んだ後、展開直前のリズム変化 (acc_*) を残してハーフタイムに差し替える (`Hooks::rework`)
fn rework(b: &mut Builder, p: &Plan) {
    half_time(b, p);
    bass_form(b, p);
    wobble(b, p);
    growl(b, p);
    jungle(b, p);
    dub_fx(b, p);
    break_arp(b, p);
    cinema_pad(b, p);
}

/// ダブステップ: 暗いパッドを敷いて、まばらなコードは後半から (8 小節のヴァースは頭から) (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    let half = n / 2;
    let pad = "pad";
    b.put("pad", pad, a, n);
    b.hold("pad", "filter.cutoff", a, 1200.0);
    let ca = if n > 8 { a + half } else { a };
    b.put("chords", k.chords, ca, e - ca);
}

/// ドロップの壁 (`wall`) のホールの量 (憶測)
pub const WALL_HALL: f32 = 0.25;

/// ドロップ: スーパーソーの和音の壁 (`wall`) を白玉で頭から鳴らし続ける (鍵盤のまばらな和音は置かない。
/// docs/genres/melodic-dubstep.md 2 章)。
/// パッドは少し暗く (山のブロックだけ climax_block が開く) (`Hooks::drop`)
fn drop(b: &mut Builder, _p: &Plan, s: &Sec, cb: Option<u32>) {
    let (a, n) = (s.at, s.bars);
    b.put("wall", "dub_wall", a, n);
    if cb != Some(a) {
        b.hold("pad", "filter.cutoff", a, 2000.0);
    }
}

/// ダブステップ (メロディック): ペンタトニックと共通音
const DUB_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Chord, 0.3),
    (crate::compose::melody::Motion::Penta, 0.25),
    (crate::compose::melody::Motion::Tension, 0.2),
    (crate::compose::melody::Motion::Common, 0.25),
];

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章): FX なしの境界が入れる前から 30% を下回るので
/// 空いている境界には足さず (`at` は空)、既存の短いリバースシンバルの置き換え (`swap`) とリバーブのスローだけ。型の表は控えめの土台
/// からリバースキックを除く (低域が足されて曲ごとの音量のばらつきが `melodicdubstep_loudness` の 1.5 dB を超えた)
const SPACE: SpaceDef = SpaceDef {
    at: &[],
    up: &[
        (Fx::RiserShort, 1.5),
        (Fx::RevClap, 1.0),
        (Fx::RevCrash, 0.5),
    ],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Half, Role, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// ドロップ 2 のグロウルベース主体の重い区間: ドラムとベース (ウォブル・サブ・グロウルの応答 `bass2`) と効果音だけ
/// (和音の壁・パッド・鍵盤・主旋律を抜く)
const HEAVY: &[Role] = &[Kick, Bass, Hat, Clap, Fx];

/// シネマティック・イントロ: キック抜き。豊かなパッド和音・ピアノ / プラック・環境 FX (表。ドラムとベースを抜く。issue #8)
const CINEMA: &[Role] = &[Chords, Lead, Arp, Fx];

/// アウトロ: ドラムとベースを抜き、ピアノ (鍵盤) の響きで閉じる (表。issue #8)
const PIANO_OUT: &[Role] = &[Chords, Lead, Fx];

/// 構成の雛形 (構成の回答 5 回目「3. Melodic Dubstep」の表。docs/genres/melodic-dubstep.md 4 章)。型 1 (約 85 %) だけなので
/// 100 % に正規化。ドロップ 2 の小節数 (32 が 7 割、16 が 3 割) で 2 つの雛形に分け、32 小節のときだけ前半 16 小節をグロウル中心に、
/// 後半 16 小節をメロディックに全部鳴らす形にする (原文の前半 / 後半は 16 小節ずつ。16 小節のドロップ 2 は作り変えない。「またはその逆」は
/// 入れていない: 回答 3 章で人気が高いとされるのはこの順。docs/genres/melodic-dubstep.md 4 章の問)。
/// ビルド 2 の「4 小節 (2 割)」は 4 小節のセクション (段 C) まで 8 小節だけ。イントロ・アウトロは表のとおりドラムとベースを
/// 抜く (`plays`。issue #8、ユーザーの決定 2026-12-19。セットアップも続く行に合わせる `setup_follow`)
macro_rules! md_form {
    ($drop2:expr) => {
        &[
            // 表はキック抜きのエネルギー 2
            FormSec {
                part: Part::Intro,
                name: "シネマティック・イントロ",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 2),
                plays: Some(CINEMA),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ヴァース (切ないメロディ)",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                ..S
            },
            // ドロップ頭の 1〜2 拍の無音 (確率は今の 0.25)
            FormSec {
                part: Part::Build,
                name: "ビルドアップ",
                bars: &[(8, 0.8), (16, 0.2)],
                energy: (4, 4),
                gap: 0.25,
                gap_beats: &[(1, 0.5), (2, 0.5)],
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "ドロップ 1 (メロディック + 重低音)",
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイクダウン (ピアノ / パッド)",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 2),
                ..S
            },
            // 無音ストップ 1 小節
            FormSec {
                part: Part::Build,
                name: "ビルドアップ 2",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (4, 4),
                gap: 1.0,
                gap_beats: &[(4, 1.0)],
                ..S
            },
            $drop2,
            // 表ではドラムとベースを外してピアノの響きで終える。エネルギー 2
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (2, 2),
                plays: Some(PIANO_OUT),
                ..S
            },
        ]
    };
}

const FORMS: &[FormTemplate] = &[
    // ドロップ 2 (32 小節): 前半 グロウル主体 → 後半 全開のメロディック
    FormTemplate {
        weight: 0.5,
        arc: Arc::Two,
        secs: md_form!(FormSec {
            part: Part::Drop,
            name: "ドロップ 2 (ヘビー・スイッチ → 全開)",
            bars: &[(32, 1.0)],
            energy: (5, 5),
            plays: Some(HEAVY),
            half: Some(Half { plays: None }),
            ..S
        }),
    },
    // ドロップ 2 (32 小節) の逆: 前半 全開のメロディック → 後半 グロウル主体 (表「またはその逆」。ユーザーの決定 2026-12-17 で
    // 2〜3 割、狙い 0.25。曲の長さで引き直される分を見て重み 0.2 = 200 曲で 0.225)
    FormTemplate {
        weight: 0.2,
        arc: Arc::Two,
        secs: md_form!(FormSec {
            part: Part::Drop,
            name: "ドロップ 2 (全開 → ヘビー・スイッチ)",
            bars: &[(32, 1.0)],
            energy: (5, 5),
            half: Some(Half { plays: Some(HEAVY) }),
            ..S
        }),
    },
    // ドロップ 2 (16 小節): 作り変えない (表の 3 割を、32 小節の雛形が曲の長さで引き直される分だけ減らす)
    FormTemplate {
        weight: 0.25,
        arc: Arc::Two,
        secs: md_form!(FormSec {
            part: Part::Drop,
            name: "ドロップ 2",
            bars: &[(16, 1.0)],
            energy: (5, 5),
            ..S
        }),
    },
];
