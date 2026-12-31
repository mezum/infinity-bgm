//! ジャンル synthwave の値 (登録簿の項目。docs/plugins.md 3.4)
//!
//! シンセウェーブ (アウトラン / レトロウェーブ) の音色・ビート・メロディの語法 (docs/genres.md「シンセウェーブ」、
//! docs/sound_design.md「シンセウェーブ」)。
//!
//! テクノ・ディープハウス・ダブステップと同じ形: 音程のあるパート (ベース・パッド・スタブ・アルペジオ・リード・重ね・
//! 鍵盤・ロングトーン) とシンセタムはここで作る。ドラム・変わり目の FX は sound.rs の共通の作り方にキット `retro`
//! (ゲートリバーブのスネア) を当てる。編曲は 4 つ打ちの `dance_section` で組み、[`verse_beat`] がヴァースのキックを
//! 1・3 拍 + 最後の 16 分に、16 分のハットを 2 小節目の終わりにフリックの付いた型に、スネアのフィルの半分を
//! タムのフィルに替える。ドロップ (サビ)・ビルド・セットアップ・イントロ・アウトロは 4 つ打ちのまま (DJ の繋ぎ)。

use super::{
    Arc, ArrangeDef, BACK, Backbeat, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HarmonyDef, Hooks, IntroKind, KEEP, KickTune, Lift, Mo, OFF2,
    OutroKind, Perc, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex, TransitionDef, Valley, VaryDef,
    lead_layers,
};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::sound::{
    POLY_PAD_GAIN, POLY_STAB_GAIN, SAW_BASS_GAIN, SQUARE_LEAD_GAIN, delay, drum, duck, fx,
    gain_bars, move_secs, sidechain, synth, vibrato,
};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Placement};
use crate::synth::{DrumKind, DrumKit, EnvParams, ModDst, ModRoute, ModSrc, Preset, Wave};

/// 歌もの型 (A メロ → B メロ → サビ)。器楽型の割合 (`INST_P`) で、構成だけ漸進型に替えた [`INST`] で作る
pub const DEF: GenreDef = GenreDef {
    variant: Some((&INST, INST_P)),
    ..SONG
};

/// 器楽型の曲の割合。雛形のジャンルでは引かない: 器楽型は雛形の型 1 (`Trick::Variant`) を選んだ曲 (重み 0.65。構成の回答の
/// 「型 1: インスト・ドライビング型 約 65 %」。以前の 4 割を上書き。docs/genres/synthwave.md 14 章)
pub const INST_P: f64 = 0.65;

/// 器楽型 (ユーザーの仕様 3): リフとアルペジオの反復でパートを積み上げる漸進型の構成 (form.rs の `progressive`。テクノ・
/// サイケデリックトランスと同じ)。ヴァースは A メロではなく、パッド・アルペジオ・ベースを積む区間 (旋律を置かない)。
/// 谷は 8 小節のブレイク (長い溜めは 16 小節) だけにして、最後のサビの前のブレイクにリードのソロ (`sax_solo`) を置けるように。
/// 構成以外は歌もの型と同じ
const INST: GenreDef = GenreDef {
    form: FormDef {
        shape: super::Shape::Progressive,
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.35),
                (Arc::Three, 0.25),
                (Arc::Rising, 0.15),
                (Arc::Epic, 0.25),
            ],
            verse16: 0.0,
            build16: 0.0,
            fake: 0.0,
            double: 0.15,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            valleys: &[(Valley::Br8, 1.0)],
        }),
        ..SONG.form
    },
    // 32 小節のヴァース (表の「ビート & テーマ A」) の後半 16 小節に主題の頭の断片を鍵盤で (issue #15。
    // docs/genres/synthwave.md 16.3)
    arrange: ArrangeDef {
        verse_tease: Tease::Long,
        ..SONG.arrange
    },
    ..SONG
};

const SONG: GenreDef = GenreDef {
    id: GenreId::new("synthwave"),
    label: "Synthwave",
    blurb: "80 年代風のレトロなシンセ (104〜116 BPM)\n・ゲートリバーブのスネアと 16 分で刻むベース\n・のこぎり波のリードの歌うような旋律と、サックス風のソロ\n・短調が多く、夜のドライブの雰囲気",
    aliases: &["outrun", "retrowave"],
    genre: Some(Genre::Synthwave),
    group: super::Group::Retro,
    seed_salt: 9,
    // 本来 80〜118 (Wikipedia・Mode Audio)。DJ で繋ぐため速めの帯に。上端 115〜116 は
    // ディープハウス (118〜) と OVERLAP_STEP 以内で重なる (docs/genres.md「シンセウェーブ」)
    bpm: (104.0, 116.0),
    family: Family::Dance,
    // 短調の哀愁が主。長調 (シンセポップ寄り) と bVII のミクソリディアも
    scales: &[
        (Scale::Minor, 0.55),
        (Scale::Major, 0.3),
        (Scale::Mixolydian, 0.15),
    ],
    // リディアは使わない。暗い側は短調まで (フリギアの不穏さは合わない)
    mood_scales: &[Major, Mixolydian, Dorian, Minor],
    // 1.0 から上げた: パッドの幅を狭めて小さくなった分 (docs/loudness_sweep.md 3 章)
    master_volume: 1.04,
    // 80 年代の懐かしさ (レトロ)・夜の都会・ネオン・時間
    themes: &[
        ("retro", 3.0),
        ("city", 1.5),
        ("cyber", 1.0),
        ("time", 1.0),
        ("race", 0.4),
    ],
    // 中くらいのテンポで流す曲 (勢いは少し低め)
    feel_energy: -0.3,
    theme: crate::compose::melody::ThemeDef {
        // 小節の頭を食う先取り (割り当ては類推。docs/melody.md 6.24)
        ahead: 0.75,
        // 半分ほどの曲は休符のあとから入る (docs/melody.md 6.23)
        rest_in: 0.7,
        style: &SYNTHWAVE,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.8,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.9,
        },
        // 反復の単位を原型の形のまま写す (docs/melody_issues_plan.md M1)
        keep_shape: 0.8,
        // 句の 2 小節目の 4 拍目以降を、休符か長い音で空ける (呼びかけと応え。docs/melody_issues_plan.md M3)
        respond: 0.8,
        respond_long: 0.6,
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
        // 強拍・長い音の 9 度・6 度・sus4 → 3 度 (docs/melody_issues_plan.md M6-2)
        color: 0.3,
        // 句の終わりを空けて返す楽器 (docs/melody.md 6.26): DX 風のエレピかブラスのスタブ。類推
        reply: 0.75,
        reply_by: &[("keys", 0.6, 52), ("chords", 0.4, 120)],
        // 2 小節の区切りの息継ぎの置き方 (docs/melody.md 6.29)
        breath: crate::compose::melody::Breath::MIX,
        // ヴァースのキック (`sw_kick`) は最後の 16 分を踏む
        verse_last_beat: [&[6, 3, 3]; 2],
        // 区切りの前と最後の山で、高い方へ最大 1 オクターブ広げる (割合は推測。docs/melody.md 6.30)
        lift_edge: 0.6,
        lift_peak: 0.9,
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Song,
        // 遅いので 16 小節のイントロは少なめ (8 小節で約 17 秒)
        intro: (0.25, 0.6, 0.15),
        gap: 0.25,
        // ゲートリバーブのスネア / タムで埋める (Snare のフィル)
        gap_fills: &[
            (GapFill::Snare, 0.45),
            (GapFill::Kick, 0.2),
            (GapFill::Swell, 0.35),
        ],
        // 16 分のリバースシンバルは吸い込みに聞こえないので半拍以上に (他のジャンルの譜面を変えないためシンセウェーブだけ)
        long_swell: true,
        // 歌もの型: A メロは 8 小節が主 (遅いので 5:00 に収める)。間奏は 6 割、大サビへは落ちサビ・C メロ・間奏 → B メロ
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.2),
                (Arc::Early, 0.2),
                (Arc::Epic, 0.3),
            ],
            verse16: 0.3,
            build16: 0.0,
            fake: 0.0,
            double: 0.15,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            break32: false,
            epic_bridge: true,
            quiet: 0.0,
            valleys: &[(Valley::Br8, 0.6), (Valley::Groove8, 0.4)],
        }),
        // イントロはドラムを抜く (雛形の `plays`。issue #15) ので、ドラムから始める型 (パッドが後半だけ) は使わない
        intros: &[
            (IntroKind::Standard, 0.3),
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
        // シンセウェーブ: 16 分の同音連打が主。8 分のオクターブ交互も
        bass: &[
            "bass_sw16",
            "bass_sw16",
            "bass_sw16",
            "bass_oct",
            "bass_oct16",
        ],
        // シンセウェーブのヴァース: 8 分の連打 / 8 分のオクターブ
        sparse: &["bass_sw8", "bass_sw8", "bass_oct"],
        dense: ("bass_oct16", "bass_sw16"),
        fill: 0.4,
        accent_scale: 1.0,
        // シンセウェーブ: 後半抜き・8 分 (タムのフィルと重ねる)
        // 区切りのフィル: タムのフィルは `verse_beat` が半分に置く。残りの型は推測。キックは抜かない (サビは全部の拍にキック)
        fills: &[
            ("fill", 0.6),
            ("fill_1", 0.4),
            ("fill_2", 0.2),
            ("fill_332", 0.4),
        ],
        accents: &[("stop", 0.4), ("8th", 0.35), ("332", 0.25)],
        // 2・4 拍だけのゲートのスネアが型 (`synthwave_sound`)。16 分は 2 小節周期のフリック付き
        // (`synthwave::verse_beat` の `sw_hat`) が型なので、8 分 + 16 分の型を 1/3 だけ
        drums: Some([&["sw_hat", "sw_hat", "sw_hat_8_16"], HAT8, BACK, OFF2, KEEP]),
        setup_bass: "bass_sw16",
        // シンセウェーブ: ブラス / ポリシンセのスタブ、4 音の上行 / 8 分のアルペジオ、2・4 拍のタンバリン
        chords: &["swstab_push", "swstab_eight", "brass"],
        arp: &["arp_up", "arp_up", "arp_sw8"],
        perc: &["perc_sw", "perc_sw2"],
        intro_bass: &[
            ("bass_off", 0.5),
            ("bass_off16", 0.3),
            ("bass_gallop16", 0.2),
        ],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.5), ("slow", 0.25), ("push", 0.25)],
        // シンセウェーブ: 借用の bVI–bVII (80 年代の映画・ポップの明るい陰り) が主
        colors: &[
            ("borrowed bVI-bVII", 0.45),
            ("borrowed iv", 0.25),
            ("secondary dominant", 0.3),
        ],
        dim: 0.08,
        sus: 0.35,
        // シンセウェーブ: プリコーラスらしく上がる・下がる進行が主 (歌もの風)。ドロップのループの引き継ぎも
        builds: &[
            ("rising", 0.3),
            ("drop loop", 0.2),
            ("descending", 0.15),
            ("subdominant hold", 0.15),
            ("contrast", 0.1),
            ("hold", 0.1),
        ],
        inversion: None,
        hook_colors: 0.4,
        // 転調はほとんどしない (ユーザーの仕様 2026-12-16: 1 割未満。docs/genres/synthwave.md 11 章)。盛り上げは同じキーのまま
        // ゲートリバーブのタムのフィルとサックス風のソロで。最後のサビで上げるのは 5 % (明るさの設定で 0〜7.5 %)、一時転調は無し
        lift: Lift::Chance(0.05),
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: false,
        iv_over_v: false,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        // シンセウェーブ: 短調の i–bVII–bVI–bVII・アンダルシア終止 (i–VII–VI–V)、長調の I–V–vi–IV・50 年代進行 (I–vi–IV–V)
        minor: &[
            ("1 | 7 | 6 | 7", "1 | 7 | 6 7 | 1"),
            ("1 | 7 | 6 | 5(maj)", "1 | 7 | 6 5(maj) | 1"),
            ("6 | 7 | 1 | 3", "6 | 7 | 4 | 1"),
            ("1 | 3 | 7 | 6", "1 | 3 | 7 6 | 1"),
            ("1 | 6 | 1 | 7", "1 | 6 | 4 7 | 1"),
        ],
        major: &[
            ("1 | 5 | 6 | 4", "1 | 5 | 4 | 1"),
            ("1 | 6 | 4 | 5", "1 | 6 | 4 5 | 1"),
            ("1 | 4 | 6 | 5", "1 | 4 | 5 | 1"),
            ("4 | 1 | 5 | 5", "4 | 1 | 5 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Retro,
        // LinnDrum 風が定番。707 のキックとハット、808 のハット。ゲートリバーブのスネアは型なので替えない (docs/genres/synthwave.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    Some((DrumKit::Tr707, 1.03)),
                    None,
                    None,
                    Some((DrumKit::Tr707, 1.14)),
                    Some((DrumKit::Tr707, 1.11)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    None,
                    Some((DrumKit::Tr808, 1.18)),
                    Some((DrumKit::Tr808, 1.18)),
                ],
            ),
        ],
        kick_tune: KickTune::Pick(&[-1.0, 0.0, 0.0, 1.0]),
        chimes: (12, 20.0, -5.0, 1.0, 0.3),
        // タンバリン風 (金属音の多いハットを長めに)
        percs: [
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(1.6),
                tone: Some(0.8),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(1.6),
                tone: Some(0.8),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(1.6),
                tone: Some(0.8),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            // 主旋律はジャンルで組んだまま (揺れ物を足すと伴奏との差が減った: techno seed 2 のドロップで 2 dB を割った。
            // ユーロビートはフェイザーをコーラスに替えるとサビの頭 − 胴が 3.5 dB を割った: seed 2)
            lead_motions: &[Mo::Keep],
            // パッド・コードのコーラスはジャンルの型
            pad_motions: &[Mo::Keep],
            chord_motions: &[Mo::Keep],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm, Tex::Dark],
        },
        lead_layers: Some(&lead_layers::SYNTHWAVE),
        expression: 0.5,
        filter_lfo: false,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::GatedSnare,
            hat_tone: 0.7,
            hat_vol: 0.16,
            hat_lp: 0.0,
            ohat_vol: 0.17,
            notch: false,
        },
        swing: None,
        ghost: false,
        // LinnDrum・DrumTraks (生ドラムの録音) のスネアとハットの型。タムは Simmons (合成) の型なので替えない (docs/sound_issues_plan.md「P8b」)
        live: &[
            DrumKind::Snare,
            DrumKind::Hat,
            DrumKind::OpenHat,
            DrumKind::Crash,
            DrumKind::Ride,
        ],
        drum_clash: &[],
        lead_alt: &[],
        classic: None,
        lead_harm: None,
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (docs/node_graph.md 段 7)。部屋の返りと送りの倍率は、残響の比を前のトラックごとのリバーブに揃えた値
        // リフのエコーは自前
        // パッドのホールも自前 (後ろのダッキングで残響ごと拍で沈む。共有すると返りが沈まない)
        share: Some(&crate::compose::sound::space::ShareDef {
            ret: (0.58, 0.7),
            scale: &[
                ("lead", 0.75, 1.0),
                ("sax", 0.85, 1.0),
                ("vox", 1.0, 1.4),
                ("chords", 1.0, 1.55),
            ],
            own: &[("pad", "reverb"), ("stab_loop", "delay")],
            // ブレイクのパッドの上の空気 (docs/genres/synthwave.md の末尾)
            shimmer: &[("pad", 1.2, &[crate::compose::Part::Break])],
            ..crate::compose::sound::space::ShareDef::STD
        }),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: true,
        fall: false,
        bridge_arp: false,
        break_hat: false,
        build_lead: true,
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
        rework: Some(verse_beat),
        arranged: None,
        mixed: Some(mixed),
        finish: Some(finish),
        verse: Some(verse),
        drop: None,
        build: None,
        // 鍵盤・ブラスは synthwave.rs の合成の音色で作る。サックス風のソロ (`sax_solo`) はここで
        instruments: Some(sax_solo),
        orch: None,
    },
    backing: Some(&super::BackingDef {
        drop: &[
            ((super::SAME, super::Block), 0.6),
            (("dot8", super::Block), 0.4),
        ],
        answer: 0.2,
        arp: &[
            (("up", 8), 0.4),
            (("updown", 8), 0.2),
            (("up", 16), 0.2),
            (("wide", 8), 0.2),
        ],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 1.0,
    space: Some(&SPACE),
    // 構成の雛形 (docs/genres/synthwave.md 14 章)。器楽型 (`INST`) も同じ一覧
    form_templates: FORMS,
    // セットアップの後半に薄いパッド (ユーザーの決定 1。表の注では、温かいパッドから入るのがよくある形とある)
    setup: crate::compose::ending::SetupDef {
        pad: true,
        bass: false,
    },
    // セットアップは続くイントロの行に合わせる (4 つ打ちのキックとハットを鳴らさず、パッドを頭から。型 1 は 16 分のベースも。
    // issue #15、ユーザーの決定 2026-12-19)。アウトロは今のまま (issue の修正方針はセットアップとイントロ)
    setup_follow: true,
    ..GenreDef::DEFAULT
};

use crate::compose::form::{FormSec, FormTemplate, Role, Trick};

/// 型 1 のイントロ (アルペジオ): 16 分のベースとアルペジオ・薄いパッド・FX (表。ドラムを抜く。issue #15)。主旋律は予告の断片
const ARP_INTRO: &[Role] = &[Role::Bass, Role::Chords, Role::Arp, Role::Lead, Role::Fx];
/// 型 2 のイントロ: アルペジオ・パッド・ゲートスネア (表。キック・ハット・ベースを抜く)
const SNARE_INTRO: &[Role] = &[Role::Clap, Role::Chords, Role::Arp, Role::Lead, Role::Fx];

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 5 回目「4. Synthwave」の表のとおり)。型 1 (インスト・ドライビング型) を選んだ曲は器楽型の定義
/// [`INST`] (漸進型の Part の読み方: ヴァースに A メロを置かない・ビルドはロール。`Trick::Variant`)、型 2 (歌もの型) は歌もの型の
/// 読み方 (ヴァース = A メロ、ビルド = B メロ)。32 小節のサビは 16 + 16。中身は以前の実装のまま (ゲートリバーブのスネア・タムの
/// フィル・サックス風のソロ・器楽型のサビのリフ)。表では 1 拍の無音ストップは無いので、ドロップ前の無音は置かない
const FORMS: &[FormTemplate] = &[
    // 型 1: インスト・ドライビング型 (約 65 %)
    FormTemplate {
        weight: 0.65,
        arc: Arc::Two,
        secs: &[
            // ドラム無しのアルペジオの導入 (表。issue #15。アルペジオは `intro_arp`)
            FormSec {
                part: Part::Intro,
                name: "イントロ (アルペジオ)",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 2),
                plays: Some(ARP_INTRO),
                tricks: &[Trick::Variant],
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ビート & テーマ A",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (3, 4),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・テーマ (サビ)",
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイク (ベース & パッド)",
                bars: &[(8, 0.6), (16, 0.4)],
                energy: (2, 2),
                ..S
            },
            // スネアロールの代わりにゲートリバーブのタムロール (`verse_beat`。issue #15)
            FormSec {
                part: Part::Build,
                name: "ビルド (タムロール)",
                bars: &[(8, 0.6), (4, 0.4)],
                energy: (4, 4),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・テーマ 2 (ソロ含む)",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (2, 3),
                ..S
            },
        ],
    },
    // 型 2: 歌もの (ボーカルシンセ代用) 型 (約 35 %)
    FormTemplate {
        weight: 0.35,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (2, 3),
                plays: Some(SNARE_INTRO),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "A メロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                ..S
            },
            // 表は 8 が 8 割・16 が 2 割だが 8 だけ (j-core と同じ。16 小節の B メロは共通の `pre_chorus` のロングトーンが
            // 同じ高さに並ぶ。docs/form_per_genre.md 14.3)
            FormSec {
                part: Part::Build,
                name: "B メロ",
                bars: &[(8, 1.0)],
                energy: (4, 4),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "サビ",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "間奏 (ブレイク)",
                bars: &[(8, 0.6), (16, 0.4)],
                energy: (2, 3),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "大サビ",
                bars: &[(32, 0.6), (16, 0.4)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (2, 3),
                ..S
            },
        ],
    },
];

/// パッドの幅 (`Width`)。共通のステレオの配置 (`sound::stereo`) がパッド・高域のパッドを 1.7 倍に広げるが、シンセウェーブの
/// パッドは Juno 風のコーラス (左右逆相) とユニゾンですでに左右に広く、主旋律の出ている間は中央だけを下げる
/// (`sound::balance`) ので、ほぼ左右の差だけになる。パッドの変種 (`sound::uppers`。音量 0.67〜1.42 倍) が大きい曲で
/// モノラル化の落ち込みが 1.5 dB に届いた (seed 104)。パッドは 1.1 倍に、高域のパッドはこのファイルで書いた 1.5 倍に戻す
/// (docs/loudness_sweep.md 3 章)
const PAD_WIDTH: [(&str, f32); 2] = [("pad", 1.1), ("pad2", 1.5)];

/// サビのパッドの音量の倍率 (同じ和音を 2 回重ねて鳴らしていた頃の大きさに揃えた)
const DROP_PAD: f32 = 1.4;

/// 編曲の後の調整 (`Hooks::mixed`): サビのリフと、サビのパッドの音量、パッドの幅の戻し
fn mixed(b: &mut Builder, p: &Plan) {
    drop_riff(b, p);
    for s in p
        .secs
        .iter()
        .filter(|s| matches!(s.part, Part::Drop | Part::Riff))
    {
        gain_bars(b, "pad", s.at, s.end(), DROP_PAD);
    }
    for (name, w) in PAD_WIDTH {
        let fx = b
            .tracks
            .iter_mut()
            .find(|t| t.name == name)
            .map(|t| &mut t.fx);
        if let Some(FxSpec::Width(x)) =
            fx.and_then(|f| f.iter_mut().find(|f| matches!(f, FxSpec::Width(_))))
        {
            x.amount = w;
        }
    }
}

/// サビ (ドロップ) の主旋律: 8 分と 4 分が主の歌うような線。句末は長く伸ばす (リードのビブラートが掛かる)
pub static SYNTHWAVE: Style = Style {
    cells: &[
        "x-x-x---x---x---",
        "x-x-x---x-x-----",
        "x-x-x-------x---",
        "x---x---x-x-x---",
        "x---x---x-------",
        "x---x-----x-x---",
    ],
    tails: &["x-x-x-----------", "x---x-----------", "x-----x---------"],
    ends: &[],
    notes: (3, 7),
    strong: &[0, 8],
    max_leap: 5,
    lo: -3,
    hi: 7,
    p_app: 0.15,
    p_skip: 0.1,
    p_repeat: 0.15,
    max_run: 1,
    mutate: 0.3,
    bars: 2,
    // 0.4 → 0.55: 動きの型 (docs/melody.md 6.16) を入れた後、進行の候補が増えた main と合わせて入りの弱起が 0.12 まで減ったので戻す
    pickup: 0.55,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.4), (4, 0.4), (6, 0.2)],
    pickup_mid: 0.15,
    contours: &[Contour::Arch, Contour::Arch, Contour::Rise, Contour::Wave],
    climax: (0.5, 0.85),
    forms: &[&[Same, Seq], &[Same, Tail], &[Same, Keep]],
    figures: &[
        (Figure::Line, 0.75),
        (Figure::Arp, 0.1),
        (Figure::Repeat, 0.05),
        (Figure::Pedal, 0.1),
    ],
    p_oct: 0.1,
    leap_long: 0.6,
    step: 0.8,
    motions: SYNTHWAVE_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

/// Juno 風のコーラス (左右の位相をずらした遅いコーラス)
fn juno(mix: f32) -> FxSpec {
    fx!(Chorus {
        sync: 4.0,
        mix: mix,
        phase: 0.5
    })
}

/// ヴァースのビート (編曲の最後、`rhythm::accents` の後に呼ぶ):
/// - ヴァースの 1 小節のキック `four` を 1・3 拍 + 最後の 16 分 (`sw_kick`) に
/// - 16 分のハット `sixteenths` (偶数小節の配置) を 2 小節目の終わりに 32 分のフリックの付いた `sw_hat` に
/// - スネアのフィル `fill` の半分をシンセタムの下行のフィル (`fill_sw_tom`) に (転調の直前の小節は除く)
///
/// 展開直前のリズム変化 (`acc_*`) の小節はそのまま残る
pub fn verse_beat(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "synthwave-beat");
    let verse: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Verse)
        .map(|s| (s.at, s.end()))
        .collect();
    // 後半 2 拍に主旋律の音の頭が 3 つ以上
    let busy = |bar: u32| {
        let a = bar as f64 * 4.0 - 2.0;
        let on = |x: &&(f64, f64)| (a - 1e-6..a + 2.0 - 1e-6).contains(&x.0);
        p.melody.iter().filter(on).count() >= 3
    };
    let mut toms = vec![];
    for t in b.tracks.iter_mut() {
        for pl in t.clips.iter_mut().filter(|c| c.param.is_none()) {
            let bar = pl.at.bar;
            match (t.name.as_str(), pl.clip.as_str()) {
                ("kick", "four") if verse.iter().any(|&(a, e)| (a..e).contains(&bar)) => {
                    pl.clip = "sw_kick".into();
                }
                ("hat", "sixteenths") if pl.loops % 2 == 0 => {
                    pl.clip = "sw_hat".into();
                    pl.loops /= 2;
                }
                // 転調の直前の小節はスネアのフィルのまま (転調をドラムで知らせる)。別の楽器が返す句末も (タムと重ねない)。
                // 主旋律が混む小節も (短い型に替わる。fills.rs)
                ("snare", "fill")
                    if rng.chance(0.5)
                        && !p.mods.iter().any(|m| m.bar == bar + 1)
                        && !p.replies.contains(&bar)
                        && !busy(bar) =>
                {
                    toms.push(bar)
                }
                _ => {}
            }
        }
    }
    let snare = b.tracks.iter_mut().find(|t| t.name == "snare").unwrap();
    snare
        .clips
        .retain(|c| !(c.param.is_none() && c.clip == "fill" && toms.contains(&c.at.bar)));
    for bar in toms {
        b.put("toms", "fill_sw_tom", bar, 1);
    }
    // 器楽型のビルドはタムロール (構成の回答の型 1「ビルド (タムロール)」。issue #15): 共通のビルドのスネアロール (32 分まで
    // 詰めてピッチを 7 半音上げる EDM 式) とその音量・フィルタ・ピッチのランプを外し、同じ長さ (最後の 8 小節まで) の
    // タムロールに替える。ライザーはそのまま。転調の直前ならスネアのフィル (転調をドラムで知らせる) も残す
    if p.genre.form.shape == super::Shape::Progressive {
        for s in p.secs.iter().filter(|s| s.part == Part::Build) {
            let (a, e) = (s.at, s.end());
            let snare = b.tracks.iter_mut().find(|t| t.name == "snare").unwrap();
            snare.clips.retain(|c| !(a..e).contains(&c.at.bar));
            let n = s.bars.min(8);
            tom_roll(b, p, e - n, n);
            if p.mods.iter().any(|m| m.bar == e) {
                b.put("snare", "fill", e - 1, 1);
            }
        }
    }
    // 歌もの型 (型 2) の間奏 → 大サビ: ドラムの無い間奏から何も無しで入っていたので、最後の 2 小節にゲートリバーブのタムの
    // フィル、最後の 4 小節にライザー (ノイズのスイープ) を必ず置く (表の行は足さない。issue #15)
    if p.genre.form.shape == super::Shape::Song {
        for w in p.secs.windows(2) {
            if w[0].part == Part::Break && w[1].part == Part::Drop {
                let e = w[0].end();
                tom_roll(b, p, e - 2, 2);
                let r = crate::compose::riser(b, 4);
                b.put("riser", &r, e - 4, 1);
                b.sweep("riser", "fx.phaser.freq", e - 4, 4, 400.0, 6000.0);
            }
        }
    }
    intro_arp(b, p);
}

/// ゲートリバーブのタムロール (`n` 小節、`at` から): 4 分 → 8 分 → 16 分と詰め、最後の小節は 16 分で高い方から
/// 下りる (80 年代のタムのフィル)。音量を上げていき、次のセクションの頭で戻す
fn tom_roll(b: &mut Builder, p: &Plan, at: u32, n: u32) {
    let bars: Vec<&str> = (0..n)
        .map(|i| match (i + 1 == n, i * 4 / n) {
            (true, _) => "8:16 8 8 8 5 5 5 5 3 3 3 3 1 1 1 1@120",
            (_, 0) => "8:4 5 8 5",
            (_, 1) => "8:8 5 8 5 8 5 8 5",
            _ => "8:16 8 5 5 8 8 5 5 8 8 5 5 8 8 5 5",
        })
        .collect();
    // 名前の fill_ は 4 小節の格子の検査で飾り扱い
    let clip = b.notes(&format!("fill_sw_tom_roll{n}"), &bars.join(" | "));
    b.put("toms", &clip, at, n);
    // 音量のランプは 4 小節の格子から (2 小節のフィルは最後の 4 小節のランプの後半で鳴る)
    let (e, r) = (at + n, n.max(4));
    b.ramp("toms", "volume", e - r, r, 0.12, 0.26, false);
    if e <= p.bars {
        b.hold("toms", "volume", e, 0.2);
    }
}

/// ドラムを抜いたイントロ (雛形の `plays` にアルペジオのある行。表の「アルペジオ」の導入。issue #15): イントロの頭から
/// アルペジオ (曲の型。フィルタは音色のまま)
fn intro_arp(b: &mut Builder, p: &Plan) {
    for s in p.secs.iter().filter(|s| {
        s.part == Part::Intro
            && s.tpl
                .and_then(|t| t.plays)
                .is_some_and(|x| x.contains(&Role::Arp))
    }) {
        b.put("arp", p.kit.arp, s.at, s.bars);
    }
}

/// ビルドなどのロングトーン (`vox`) の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/synthwave.md「vox と lead2」)
const VOXES: &[crate::compose::sound::Alt] = &[
    (Preset::SynthBrass, 0.5, 0.15, |s| {
        (s.voices, s.attack, s.release) = (4, 0.15, 0.5);
        s.filter.cutoff = 1400.0;
    }),
    (Preset::ChoirPad, 0.27, 0.123, |s| {
        (s.voices, s.attack, s.release) = (4, 0.15, 0.5);
    }),
    (Preset::StringPad, 0.23, 0.138, |s| {
        (s.voices, s.attack, s.release) = (4, 0.18, 0.5);
        s.filter.cutoff = 2200.0;
    }),
];

/// オクターブ上の重ね (`lead2`) の候補 (並びは [`VOXES`] と同じ)
const LEAD2S: &[crate::compose::sound::Alt] = &[
    (Preset::SynthKeys, 0.6, 0.1, |s| {
        (s.decay, s.sustain) = (0.7, 0.0);
    }),
    (Preset::FmBell, 0.4, 0.152, |s| {
        (s.decay, s.sustain, s.release) = (0.5, 0.0, 0.25);
        s.filter.cutoff = 2600.0;
        s.fm_index *= 0.6;
    }),
];

/// シンセウェーブの音程のあるパートとシンセタムのトラック
pub fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "synthwave-sound");
    let lo = p.lead_oct;
    let beat_ms = 60_000.0 / crate::compose::SOUND_BPM as f32;
    // 音色の候補 (専用の乱数。既存の乱数の並びは変えない)。倍率は同じフレーズのソロの RMS を揃える音量
    let mut alt = Rng::new(p.seed, "preset:synthwave");
    let (bass_p, bass_g) = *crate::compose::sound::pick_timbre(
        &mut alt,
        "bass",
        &[
            (Preset::SynthBass, 1.0),
            // ソロの RMS で揃えた値だと山がマスターのリミッタを引くので、ここでは 1.5 dB 下げる (docs/genres/synthwave.md 25 章)
            (Preset::SynthSawBass, SAW_BASS_GAIN * 0.84),
        ],
    );
    let (pad_p, pad_g) = *alt.pick(&[
        (Preset::SynthPad, 1.0),
        (Preset::SynthPolyPad, POLY_PAD_GAIN),
    ]);
    let (lead_p, lead_g) = *crate::compose::sound::pick_timbre(
        &mut alt,
        "lead",
        &[
            (Preset::SynthLead, 1.0),
            (Preset::SynthSquareLead, SQUARE_LEAD_GAIN),
        ],
    );

    // ベース: 16 分のシーケンスベース。キックで深めにうねらせる (サイドチェインのポンプ)
    let cut = (600.0 + 200.0 * rng.f()).round() as f32;
    b.track(
        "bass",
        // 曲ごとのカットオフ (600〜800 Hz) は synth_bass の 700 Hz に対する比で掛ける
        synth(bass_p, |s| {
            s.filter.cutoff = (s.filter.cutoff * cut / 700.0).round()
        }),
        0.36 * bass_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 35.0,
                mid: -2.0,
                mid_freq: 300.0
            }),
            sidechain(8.0, 6.0, 1.0, (0.3 * beat_ms).round()),
        ],
        (Follow::Root, -2),
    );

    // パッド: Juno 風のコーラスで広げ、ホールを薄く。キックでうねらせる
    b.track(
        "pad",
        synth(pad_p, |_| {}),
        0.12 * pad_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -2.0,
                low_freq: 300.0
            }),
            juno(0.45),
            fx!(Reverb {
                size: 0.8,
                mix: 0.28,
                predelay: 30.0,
                lowcut: 250.0,
                highcut: 7000.0
            }),
            duck("kick", 0.45, 0.9),
            fx!(Width { amount: 1.3 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ブレイク・落ちサビ): 同じ音色を 1 オクターブ上で薄く (リバーブは足さない)
    b.track(
        "pad2",
        synth(Preset::SynthPad, |s| s.filter.cutoff = 3500.0),
        0.06,
        0.1,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -3.0,
                high_freq: 7000.0
            }),
            juno(0.45),
            duck("kick", 0.3, 0.9),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::ChordNear, 1),
    );

    // スタブ: ポリシンセのブラス (または Juno 風の saw のスタブ)。付点 8 分のディレイを薄く。
    // 候補の乱数は役割ごとの専用の系列 (上の `preset:synthwave` の並びを変えない)
    // リフが主役の曲 ([`riff_song`]) は厚いブラスに決める (回答 6)
    let (stab_p, stab_g) = *Rng::new(p.seed, "preset:synthwave:chords").pick(&[
        (Preset::SynthBrass, 1.0),
        (Preset::SynthBrass, 1.0),
        (Preset::SynthPolyStab, POLY_STAB_GAIN),
    ]);
    let (stab_p, stab_g) = if riff_song(p) {
        (Preset::SynthBrass, RIFF_BRASS_GAIN)
    } else {
        (stab_p, stab_g)
    };
    b.track(
        "chords",
        synth(stab_p, |_| {}),
        0.13 * stab_g,
        -0.15,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            juno(0.3),
            sidechain(5.0, 4.0, 2.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
        ],
        (Follow::ChordNear, 0),
    );

    // アルペジオ: パルスのプラックを付点 8 分のディレイ (帰還多め) で飛ばす。左右に交互に振る
    b.track(
        "arp",
        synth(Preset::SynthArp, |_| {}),
        0.12,
        0.0,
        vec![
            fx!(Eq {
                hp: 300.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.3
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            delay(0.75, 0.45, 0.25, 400.0),
        ],
        (Follow::Chord, 0),
    );

    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.85,
            mix: mix,
            predelay: 25.0,
            lowcut: 300.0,
            highcut: 7000.0
        })
    };
    // リード: アナログのモノのリード (グライド・遅れたビブラート)。大きいホールと 4 分 / 付点 8 分のディレイ
    let dly = *rng.pick(&[0.75, 0.75, 1.0]);
    b.track(
        "lead",
        synth(lead_p, |_| {}),
        0.24 * lead_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dly, 0.35, 0.2, 400.0),
            hall(0.25),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): DX 風のエレピを薄く短く (リバーブ無し)
    let (inst, vol) = crate::compose::sound::pick_alt(p, "lead2", LEAD2S);
    b.track(
        "lead2",
        inst,
        vol,
        0.25,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -3.0,
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.5, 0.3, 0.2, 500.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (イントロの予告・落ちサビの主題): DX 風のエレピ + コーラス
    b.track(
        "keys",
        synth(Preset::SynthKeys, |_| {}),
        0.26,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            juno(0.3),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.22, 400.0),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ビルド・ブリッジのロングトーン: ブラスを柔らかく伸ばす
    let (inst, vol) = crate::compose::sound::pick_alt(p, "vox", VOXES);
    b.track(
        "vox",
        inst,
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                high: -2.0,
                high_freq: 6000.0
            }),
            juno(0.35),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
        ],
        (Follow::None, lo),
    );

    // ドロップのシンセリフ (リフが主役の曲だけ。[`drop_riff`]): 角の立った矩形波のリードを短く切って、和音の構成音を
    // 刻む。付点 8 分のディレイ (リバーブは曲の上限 7 本に掛かるので足さない)。音量は憶測 (リードの音量から)
    if riff_song(p) {
        b.track(
            "stab_loop",
            synth(Preset::SynthSquareLead, |s| {
                (s.attack, s.decay, s.sustain, s.release) = (0.003, 0.22, 0.35, 0.12);
                s.voices = 4;
            }),
            0.24 * SQUARE_LEAD_GAIN,
            0.0,
            vec![
                fx!(Eq {
                    hp: 250.0,
                    mid2: -2.0,
                    mid2_freq: 3500.0
                }),
                sidechain(3.0, 3.0, 5.0, 150.0),
                delay(0.75, 0.35, 0.22, 400.0),
            ],
            (Follow::Chord, 1),
        );
    }

    // シンセタム (フィル): キット retro のタム。音高はノートの度数で (下行)。ルームを深めに
    b.track(
        "toms",
        drum(DrumKind::Tom, |d| {
            (d.kit, d.tune, d.decay, d.tone) = (DrumKit::Retro, -12.0, 1.0, 0.4)
        }),
        0.2,
        0.0,
        vec![
            fx!(Eq { hp: 70.0 }),
            fx!(Notepan { depth: 0.4 }),
            fx!(Reverb {
                size: 0.5,
                damp: 0.5,
                mix: 0.2,
                predelay: 10.0,
                lowcut: 200.0,
                highcut: 8000.0
            }),
        ],
        (Follow::None, 0),
    );
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // タムの下行のフィル (後半 2 拍。名前の fill_ は 4 小節の格子の検査で飾り扱い)
    ("fill_sw_tom", ".:2 8:16 8 5 5 3 3 1 1@115"),
];

/// 落ちサビの主題を DX 風のエレピが弾く曲の 4 割 (推測) は、そこを物理モデルのピアノで弾く (`Hooks::finish`。docs/genres/synthwave.md 24 章)。
/// 倍率はエレピより 1 dB 小さくなる値 (エレピのままだと、落ちサビがサビとほとんど同じ大きさ)
fn finish(s: &mut crate::score::Draft, p: &Plan) {
    crate::compose::parts::piano::move_breaks(s, p, 0.4, 1.7);
}

/// シンセウェーブ: コーラスのパッドとアルペジオ (フィルタを開いていく) を敷く (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    // ヴァースは歌もの型の A メロ。vox が主役なので、コードを置かず薄くする (パッドとアルペジオだけ)
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 2200.0);
    b.put("arp", k.arp, a, n);
    b.sweep("arp", "filter.cutoff", a, n, 900.0, 3500.0);
}

/// シンセウェイヴ: 長音が進行の上でテンションや共通音になる型を多めに
const SYNTHWAVE_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Chord, 0.25),
    (crate::compose::melody::Motion::Guide, 0.25),
    (crate::compose::melody::Motion::Tension, 0.25),
    (crate::compose::melody::Motion::Common, 0.25),
];

/// サックス風のソロが入る曲の割合 (憶測。ユーザーの仕様 5 は「大定番」で割合の指定は無い)
pub const SAX_P: f64 = 0.7;

/// 80 年代のシンセ・サックス風のソロ (ユーザーの仕様 5。docs/genres/synthwave.md 11 章、`Hooks::instruments`): 少しレゾナンスを
/// 効かせたノコギリ波に、音の頭のピッチのしゃくり上げ (env2 → ピッチ。1.5 半音下から 90 ms で戻る)、強めのビブラート
/// (5.5 Hz ±0.4 半音、0.12 秒後から)、深めのホール。曲の `SAX_P` で、C メロ (ブリッジ。vox の線)・最後のサビの直前のブレイク
/// (鍵盤の主題の拡大)・アウトロのモチーフ (lead) をこのトラックに移す (旋律は変えない。乱数は "instruments" の系列から 1 回)。
/// その曲の鍵盤はホールを外す (リバーブの本数)
fn sax_solo(b: &mut Builder, p: &Plan, rng: &mut Rng) {
    if !rng.chance(SAX_P) {
        return;
    }
    // 最後のサビ (続けて 2 回あれば 1 回目)
    let last_drop = p
        .secs
        .iter()
        .rposition(|s| s.part == Part::Drop)
        .map(|mut i| {
            while i > 0 && p.secs[i - 1].part == Part::Drop {
                i -= 1;
            }
            i
        });
    // 最後のサビの直前 (B メロ・ビルドを挟んでよい) のブレイクだけ (落ちサビの曲の 1 番の後の間奏は使わない)
    let brk = last_drop.and_then(|i| {
        let j = if i >= 2 && p.secs[i - 1].part == Part::Build {
            i - 2
        } else {
            i.checked_sub(1)?
        };
        (p.secs[j].part == Part::Break).then_some(p.secs[j].at)
    });
    let lo = p.lead_oct;
    let beat_ms = 60_000.0 / crate::compose::SOUND_BPM as f32;
    b.track(
        "sax",
        synth(Preset::SynthLead, |s| {
            // 矩形波の重ねは外し、ノコギリ波 1 本に。レゾナンスを少し、フィルタの開きは控えめ
            (s.osc, s.osc2_level) = (Wave::Saw, 0.0);
            (s.attack, s.decay, s.sustain, s.release) = (0.03, 0.5, 0.8, 0.25);
            (s.filter.cutoff, s.filter.reso, s.filter.env) = (2200.0, 0.35, 0.3);
            // しゃくり上げ: env2 (頭で 1 → 90 ms で 0) をピッチへ -1.5 半音
            s.env2 = EnvParams {
                attack: 0.001,
                decay: 0.09,
                sustain: 0.0,
                release: 0.05,
            };
            s.mods.push(ModRoute {
                src: ModSrc::Env2,
                dst: ModDst::Pitch,
                depth: -1.5,
            });
            vibrato(s, 5.5, 0.12, 0.4);
        }),
        0.2,
        0.05,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid: 2.0,
                mid_freq: 1200.0,
                high: -3.0,
                high_freq: 6000.0
            }),
            sidechain(3.0, 3.0, 5.0, (0.3 * beat_ms).round()),
            delay(0.75, 0.3, 0.18, 400.0),
            fx!(Reverb {
                size: 0.9,
                mix: 0.38,
                predelay: 30.0,
                lowcut: 300.0,
                highcut: 6500.0
            }),
        ],
        (Follow::None, lo),
    );
    // リバーブは 1 曲 7 本まで (`sound_chains`)。サックスのホールの分、鍵盤 (DX 風のエレピ。イントロの予告・落ちサビ) の
    // ホールを外す (コーラスと付点 8 分のディレイは残る)
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "keys") {
        t.fx.retain(|f| !matches!(f, FxSpec::Reverb(_)));
        t.clips.retain(|c| {
            !c.param
                .as_ref()
                .is_some_and(|x| x.starts_with("fx.reverb."))
        });
    }
    move_secs(b, p, "vox", "sax", false, |s| s.part == Part::Bridge);
    move_secs(b, p, "keys", "sax", false, |s| Some(s.at) == brk);
    move_secs(b, p, "lead", "sax", false, |s| s.part == Part::Outro);
    sax_outro(b, p, last_drop);
    // アウトロの後半は休符を増やす (回答 7。docs/genres/synthwave.md 13.1): 後半で始まる写した句を 1 つおきに休む
    if let Some(o) = p.secs.iter().find(|s| s.part == Part::Outro) {
        let half = o.at + o.bars / 2;
        let mut k = 0;
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "sax") {
            t.clips.retain(|pl| {
                if pl.param.is_some() || pl.at.bar < half || pl.at.bar >= o.end() {
                    return true;
                }
                k += 1;
                k % 2 == 1
            });
        }
    }
}

/// アウトロのサックス (回答 6。docs/genres/synthwave.md 12.1)
fn sax_outro(b: &mut Builder, p: &Plan, last_drop: Option<usize>) {
    // ほかのアウトロ (主題の無いアウトロ) でも、`SAX_OUTRO` の曲 (専用の系列) で最後のサビの頭の主題をサックスで繰り返し、
    // フェードアウトの間も鳴らす (ユーザーの仕様 2026-12-16 回答 6: アウトロで鳴り続ける曲を全体の 2〜3 割に。
    // docs/genres/synthwave.md 12.1)。アウトロに収まり、和音がサビと同じ小節の配置だけ写す
    let Some((o, d)) = p
        .secs
        .iter()
        .find(|s| s.part == Part::Outro)
        .zip(last_drop.map(|i| &p.secs[i]))
    else {
        return;
    };
    let bars = |b: &Builder, pl: &Placement| {
        (b.clips[&pl.clip].body_len() * pl.loops as f64 / 4.0).ceil() as u32
    };
    let in_outro = |pl: &Placement| pl.param.is_none() && (o.at..o.end()).contains(&pl.at.bar);
    let has = b
        .tracks
        .iter()
        .filter(|t| t.name == "sax")
        .any(|t| t.clips.iter().any(in_outro));
    if has || !Rng::new(p.seed, "sax-outro").chance(SAX_OUTRO) {
        return;
    }
    // 和音がサビの頭と同じ小節が続く間だけ (アウトロの進行が違うと、写した主題が和音から浮く: `mood_levels_keep_limits`)
    let span = (0..o.bars.min(d.bars))
        .take_while(|&i| p.chords[(o.at + i - 1) as usize] == p.chords[(d.at + i - 1) as usize])
        .count() as u32;
    let theme: Vec<Placement> = b
        .tracks
        .iter()
        .filter(|t| t.name == "lead")
        .flat_map(|t| &t.clips)
        .filter(|pl| {
            pl.param.is_none() && pl.at.bar >= d.at && pl.at.bar + bars(b, pl) <= d.at + span
        })
        .cloned()
        .collect();
    if !theme.is_empty() {
        for mut pl in theme {
            pl.at.bar += o.at - d.at;
            b.place("sax", pl);
        }
        return;
    }
    // 和音が違う (多くのアウトロは 1 と 6 / 3 を 2 小節ずつ行き来する) なら、その和音の構成音を伸ばす 4 小節の線
    // (`SAX_TAIL`、`follow: chord`) をアウトロの頭から繰り返す。臨時記号・括弧の付いた和音 (短調の V など) のある
    // アウトロには置かない (構成音がスケールの外に出る)
    let n = o.bars / 4 * 4;
    if n == 0 || !(o.at..o.at + n).all(|bar| plain(p, bar)) {
        return;
    }
    // 後半 (4 小節単位) は構成音を 1 つ上げ、休符を足した線 (回答 7: 音域を少し上げて休符を増やし、余韻に)
    let half = n / 8 * 4;
    for (at, loops, (name, text)) in [
        (o.at, n - half, SAX_TAIL),
        (o.at + n - half, half, SAX_TAIL_HI),
    ] {
        if loops == 0 {
            continue;
        }
        let clip = b.notes(name, text);
        b.place(
            "sax",
            Placement {
                clip,
                at: crate::score::Pos::bar(at),
                loops: loops / 4,
                transpose: 0,
                octave: 1,
                follow: Follow::Chord,
                param: None,
                ahead: 0.0,
            },
        );
    }
}

/// その小節の和音がどれも臨時記号・括弧の無い度数だけ (スケールの中の三和音。短調の V などは外れる)
fn plain(p: &Plan, bar: u32) -> bool {
    p.chords[(bar - 1) as usize]
        .split_whitespace()
        .all(|c| c.chars().all(|ch| ch.is_ascii_digit()))
}

/// アウトロのサックスの伸ばす線 (4 小節。基本形の和音の構成音の度数。憶測)
const SAX_TAIL: (&str, &str) = ("sw_sax_tail", "5:4. 8:8 8:2 5:1 3:4. 5:8 5:2 3:1");

/// アウトロの後半の線: [`SAX_TAIL`] を構成音 1 つ分上げ (5 → 8、8 → 10、3 → 5)、2・4 小節目の後半を休む (憶測)
const SAX_TAIL_HI: (&str, &str) = ("sw_sax_tail_hi", "8:2. 10:4 8:2 r:2 5:2. 8:4 5:2 r:2");

/// 主題の無いアウトロでもサックスで主題を繰り返す曲の割合 (サックスの曲のうち。曲全体でアウトロのサックスが 2〜3 割になる値)
pub const SAX_OUTRO: f64 = 0.3;

/// 器楽型のうち、サビ (ドロップ) の主役を長い旋律でなく短いシンセのリフの繰り返し + 厚いブラスの和音にする曲の割合
/// (ユーザーの仕様 2026-12-16 回答 6 では器楽型の 3〜4 割。docs/genres/synthwave.md 12.2)
pub const RIFF_P: f64 = 0.35;

/// リフが主役の曲で、ブラスの和音を厚くする音量の倍率 (憶測)
const RIFF_BRASS_GAIN: f32 = 1.3;

/// リフが主役の曲か: 器楽型 (構成が漸進型) の [`RIFF_P`] (専用の系列 `synthwave-riff`)
pub fn riff_song(p: &Plan) -> bool {
    p.genre.form.shape == super::Shape::Progressive
        && Rng::new(p.seed, "synthwave-riff").chance(RIFF_P)
}

/// ドロップのシンセリフの型 (基本形の和音に追従する度数 (`follow: chord`)。1 小節 16 分 16 個、または 2 小節)。キックの頭を避けた食いで、和音の根音・5 度・
/// オクターブだけを跳ねる短いフック (3 度は使わない: 短調の V の長 3 度 (導音) がスケールの外に出て、旋律の検査
/// `melody_stays_in_scale`・`mood_levels_keep_limits` に当たった)。型は憶測 (peak-time のリフ・piano-house の `stab_loop` を手本に)
const RIFF: &[(&str, &str, u32)] = &[
    // 3+3+2 の食い: 8 . . 8 . . 5 . / 8 . . 5 . . 1 .
    ("sw_riff_332", "8:16 . . 8 . . 5 . 8 . . 5 . . 1 .", 1),
    // 16 分の裏の転がり
    ("sw_riff_roll", ".:16 5 8 . . 5 8 . . 5 8 . . 8 5 1", 1),
    // 2 小節: 上ってオクターブで伸ばし、2 小節目で下りる
    (
        "sw_riff_rise",
        "1:16 . 5 . 8 . 5 . 8:8 . 5:16 . 1 . 5 . 8 . 5 . 1 . 5 . 1 . 5 . . .",
        2,
    ),
];

/// サビのシンセリフ ([`mixed`]、リフが主役の曲だけ): ドロップの主題 (`lead`・`lead2`・重ね `lead_*`) を外し、
/// 曲ごとに 1 つ選んだ短いリフ ([`RIFF`]、トラック `stab_loop`) をドロップの全小節で繰り返す。和音はブラスの厚い和音 (`chords`)
/// とパッドのまま。ビルド・ブレイクの主題の断片、アウトロ・ブレイクのサックスは残る
fn drop_riff(b: &mut Builder, p: &Plan) {
    if !riff_song(p) {
        return;
    }
    let (name, text, len) = *Rng::new(p.seed, "synthwave-riff-shape").pick(RIFF);
    let riff = b.notes(name, text);
    // 4 小節に 1 回、最後の小節で和音の 3 度をアクセントに挿す (回答 7。docs/genres/synthwave.md 13.2)。
    // その小節の和音がスケールの中の三和音のときだけ (短調の V の 3 度 = 導音はスケールの外)
    let (accent, ahead) = RIFF_ACCENT
        .iter()
        .find(|a| a.0 == name)
        .map(|a| (a.1, a.2))
        .unwrap();
    let four = b.notes(
        &format!("{name}_3rd"),
        &format!("{} {accent}", vec![text; ahead as usize].join(" ")),
    );
    let drops: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop)
        .map(|s| (s.at, s.end()))
        .collect();
    for t in b.tracks.iter_mut().filter(|t| t.name.starts_with("lead")) {
        t.clips.retain(|c| {
            c.param.is_some() || !drops.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
    let place = |b: &mut Builder, clip: &String, at: u32, loops: u32| {
        b.place(
            "stab_loop",
            Placement {
                clip: clip.clone(),
                at: crate::score::Pos::bar(at),
                loops,
                transpose: 0,
                octave: 1,
                // 基本形の和音に追従 (chord_near だと転回した和音の度数になり、短調の V の 3 度 (導音) に当たった)
                follow: Follow::Chord,
                param: None,
                ahead: 0.0,
            },
        )
    };
    for (a, e) in drops {
        let mut at = a;
        while at + 4 <= e {
            if plain(p, at + 3) {
                place(b, &four, at, 1);
            } else {
                place(b, &riff, at, 4 / len);
            }
            at += 4;
        }
        if at < e {
            place(b, &riff, at, (e - at) / len);
        }
    }
}

/// リフの 4 小節目 (3 度のアクセント入り) と、その前に繰り返す元のリフの数 ([`RIFF`] と同じ順。憶測):
/// 3+3+2 と転がりは小節の後半の 5 度を 1 つオクターブ上の 3 度 (10) に、2 小節の型は下りの 5 度を 3 度に
const RIFF_ACCENT: &[(&str, &str, u32)] = &[
    ("sw_riff_332", "8:16 . . 8 . . 5 . 8 . . 10 . . 1 .", 3),
    ("sw_riff_roll", ".:16 5 8 . . 5 8 . . 5 10 . . 8 5 1", 3),
    (
        "sw_riff_rise",
        "1:16 . 5 . 8 . 5 . 8:8 . 5:16 . 1 . 5 . 8 . 5 . 1 . 3 . 1 . 5 . . .",
        1,
    ),
];

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章)。型の表は控えめの土台 (`SPACE_CALM`)。
/// 入れる前から FX なしの境界が 33% と範囲 (30〜40%) の下の方なので、足すのはアウトロの頭だけ
const SPACE: SpaceDef = SpaceDef {
    at: &[(Part::Outro, 0.1)],
    ..SPACE_CALM
};
