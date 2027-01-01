//! ジャンル deep-house の値 (登録簿の項目。docs/plugins.md 3.4)
//!
//! ディープハウスの音色とメロディの語法 (docs/genres.md「ディープハウス」、docs/sound_design.md「ディープハウス」)。
//!
//! テクノ (techno.rs) と同じ形: 音程のあるパート (ベース・パッド・スタブ・鍵盤のリード・重ね・ロングトーン) は
//! ここで全部作る (ジャンル間で音源を共有しない)。ドラム・変わり目の FX は sound.rs の共通の作り方にキット
//! `deep` を当てる。スウィングは sound.rs の `groove` (ジャンルの表) で、ハット・シェイカー・パーカッション・
//! ベース・スタブに掛ける。

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, Inversion, KEEP, KickTune,
    Lift, Mo, Motion, OFF, OutroKind, Part, Perc, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex,
    TransitionDef, Valley, VaryDef, Voice, lead_layers,
};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::parts::deephouse::safe_ninths;
use crate::compose::sound::{
    Alt, CHORD_STAB_GAIN, STRING_PAD_GAIN, delay, duck, fx, pick_alt, sidechain, synth, vibrato,
};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Instrument};
use crate::synth::{DrumKind, DrumKit, Preset, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("deep-house"),
    label: "Deep House",
    blurb: "落ち着いた、暖かいハウス (118〜125 BPM)\n・7 度・9 度の和音のスタブが主役\n・丸いサブベースと控えめなドラム\n・旋律は少なく、和音の響きで聴かせる",
    aliases: &["deephouse"],
    genre: Some(Genre::DeepHouse),
    group: super::Group::House,
    seed_salt: 7,
    bpm: (118.0, 125.0),
    family: Family::Dance,
    // 短調・ドリアの m7 の響きが主 (docs/genres.md「ディープハウス」)
    scales: &[
        (Scale::Minor, 0.4),
        (Scale::Dorian, 0.4),
        (Scale::Major, 0.2),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 1.15,
    // 夜の都会・くつろぎ・時間 (深夜のクラブ・ラウンジ)
    themes: &[("city", 2.5), ("cozy", 2.0), ("time", 2.0), ("nature", 1.0)],
    // 落ち着いた曲 (勢いは低め)
    feel_energy: -0.8,
    theme: crate::compose::melody::ThemeDef {
        style: &DEEP,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_OPEN,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.7,
        },
        climaxes: &[(0.0, 0.45), (0.25, 0.6), (0.5, 0.85)],
        // 反復の単位を原型の形のまま写す (docs/melody_issues_plan.md M1)
        keep_shape: 0.8,
        // 句の 2 小節目の 4 拍目以降を、休符か長い音で空ける (呼びかけと応え。docs/melody_issues_plan.md M3)
        respond: 0.6,
        respond_long: 0.5,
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
            (crate::compose::melody::DropVary::Push, 0.5),
            (crate::compose::melody::DropVary::Answer, 0.3),
        ],
        // 半音下からのアプローチ・短 3 度のすり上げ (スケール外の装飾音。docs/melody_issues_plan.md M6-1)
        chroma: 0.2,
        // 頭の小節のリズムを散らす型 (docs/melody.md 6.25): 付点 4 分の 3+3+2 とその並べ替え・キックを避けた裏の形。長めの音で少なく。類推
        grids: &[
            "x-----x-----x---",
            "..x---x--x------",
            "x--x--x-------x-",
            "..x--x---x--x---",
            ".x--x---x--x----",
            "x-----x--x----x-",
            "x-----x---x-----",
            "x--x------x-----",
        ],
        // 句の終わりを空けて返す楽器 (docs/melody.md 6.26): 和音のスタブ (オルガン寄り)。主旋律のエレピと違う音で短く返す。スタブの長短の掛け合いからの類推
        reply: 0.9,
        reply_by: &[("chords", 1.0, 120)],
        // 2 小節の区切りの息継ぎの置き方 (docs/melody.md 6.29)
        breath: crate::compose::melody::Breath::MIX,
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Groove,
        // DJ 向けにイントロを長めに (ミックスの間に溶け込ませる)
        intro: (0.1, 0.5, 0.4),
        gap: 0.25,
        gap_fills: &[
            (GapFill::Snare, 0.35),
            (GapFill::Kick, 0.35),
            (GapFill::Swell, 0.3),
        ],
        long_swell: false,
        // グルーヴ型: グルーヴを長く保つ。谷は 16 小節のヴァース (前半でベース・コードを抜く) が主
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.4),
                (Arc::Early, 0.1),
                (Arc::Rising, 0.2),
            ],
            verse16: 0.8,
            build16: 0.0,
            fake: 0.0,
            double: 0.2,
            // 最後の山の後の余韻: グルーヴに戻してからアウトロ
            tail_verse: 0.3,
            outro16: 0.7,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.25,
            valleys: &[
                (Valley::Groove16, 0.45),
                (Valley::Br8, 0.35),
                (Valley::Groove8, 0.2),
            ],
        }),
        intros: &[
            (IntroKind::Standard, 0.3),
            (IntroKind::DrumsFirst, 0.25),
            (IntroKind::FilterOpen, 0.25),
            (IntroKind::Teaser, 0.2),
        ],
        outros: &[
            (OutroKind::Strip, 0.2),
            (OutroKind::BeatOnly, 0.25),
            (OutroKind::FilterClose, 0.25),
            (OutroKind::Motif, 0.15),
            (OutroKind::Ambient, 0.15),
        ],
        valleys: &[Part::Break],
    },
    rhythm: RhythmDef {
        // ディープハウス: サブ寄りのベースが主。キックの間だけでなく、1 拍目と 4 拍目の頭にも置き 4 拍目から次の 1 拍目へ
        // 食い込む型 (bass_deep_on。ベースのサイドチェインでキックの直後に持ち上がる。ユーザーの回答 6 通目、
        // docs/genres/deep-house.md 12 章)。3 割はテックハウス寄りのローリング
        bass: &[
            "bass_deep_on",
            "bass_deep_on",
            "bass_deep_on",
            "bass_funk",
            "bass_tech",
            "bass_tech",
            "bass_off16",
        ],
        sparse: &["bass_off", "bass_deep_on", "bass_off16"],
        dense: ("bass_tech", "bass_deep_on"),
        fill: 0.5,
        // ディープハウスは 4 つ打ちを崩さない (リズムの変化は控えめ)
        accent_scale: 0.5,
        // 区切りのフィル: 控えめ (推測): タムは使わず、最後の 2 打とキック抜きを多めに
        fills: &[
            ("fill", 0.2),
            ("fill_cut", 0.8),
            ("fill_1", 0.2),
            ("fill_2", 0.5),
            ("fill_332", 0.3),
        ],
        accents: &[("half332", 0.4), ("stop", 0.35), ("332", 0.25)],
        drums: Some([HAT16, HAT8, CLAP, OFF, KEEP]),
        setup_bass: "bass_off",
        // ディープハウス: 9 度を積んだスタブ (裏・付点 8 分・頭の手前の 16 分)。アルペジオは使わない
        chords: &["dstab_off", "dstab_dot", "dstab_push"],
        arp: &[""],
        perc: &["perc_deep", "perc_house"],
        intro_bass: &[
            ("bass_off", 0.5),
            ("bass_off16", 0.3),
            ("bass_gallop16", 0.2),
        ],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.7), ("slow", 0.3)],
        // ディープハウス: 短調系のサブドミナント (ドリアの IV・借用の iv) の色が主。属和音の副次和音は少なめ
        colors: &[
            ("dorian IV", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        dim: 0.1,
        sus: 0.35,
        // ディープハウス: ヴァンプを崩さない (ドロップのループ・1 和音・IV に留まる) が主
        builds: &[
            ("drop loop", 0.25),
            ("hold", 0.15),
            ("subdominant hold", 0.2),
            ("short loop", 0.15),
            ("tonic pedal", 0.1),
            ("fifths", 0.1),
            ("rising", 0.05),
        ],
        inversion: Some(Inversion {
            p: 0.3,
            cap: 2,
            only: &[],
            skip: &[],
        }),
        hook_colors: 0.4,
        // 転調しない (同じキーの反復とフィルタの開閉で展開する)
        lift: Lift::Never,
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: false,
        iv_over_v: true,
        build_no_dim: true,
        sus_seven: false,
    },
    progs: ProgDef {
        // ディープハウス: 4 和音 (9 度を積む) の 2 小節ずつのヴァンプ (i7–iv7、i7–VII7、ii7–V7–Imaj7–vi7)。
        // 9 度が根音の半音上 (短 9 度) になる和音 (長調の iii・短調の ii と v) は使わない (スタブの 9 度が濁る)
        minor: &[
            ("1(7) | 1(7) | 4(7) | 4(7)", "1(7) | 1(7) | 4(7) | 4(7)"),
            ("1(7) | 1(7) | 7(7) | 7(7)", "1(7) | 1(7) | 6(7) | 6(7)"),
            ("1(7) | 4(7) | 1(7) | 4(7)", "6(7) | 7(7) | 1(7) | 1(7)"),
            ("1(7) | 1(7) | 6(7) | 7(7)", "1(7) | 1(7) | 4(7) | 4(7)"),
            // i7–IIImaj7–iv7 (上がっていくヴァンプ)
            ("1(7) | 3(7) | 4(7) | 4(7)", "1(7) | 3(7) | 6(7) | 7(7)"),
        ],
        major: &[
            ("2(7) | 5(7) | 1(7) | 6(7)", "2(7) | 5(7) | 1(7) | 1(7)"),
            ("1(7) | 1(7) | 4(7) | 4(7)", "1(7) | 1(7) | 4(7) | 4(7)"),
            ("1(7) | 6(7) | 2(7) | 5(7)", "1(7) | 6(7) | 4(7) | 1(7)"),
            // Imaj7–ii7 の 2 コードのヴァンプ
            ("1(7) | 1(7) | 2(7) | 2(7)", "1(7) | 1(7) | 4(7) | 4(7)"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Deep,
        // 定番と、909・707 (docs/genres/deep-house.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    Some((DrumKit::House, 1.0)),
                    Some((DrumKit::House, 0.74)),
                    Some((DrumKit::House, 1.07)),
                    Some((DrumKit::House, 1.38)),
                    Some((DrumKit::House, 1.22)),
                ],
            ),
            (
                0.25,
                [
                    Some((DrumKit::Tr707, 1.04)),
                    Some((DrumKit::Tr707, 0.76)),
                    Some((DrumKit::Tr707, 0.97)),
                    Some((DrumKit::Tr707, 1.45)),
                    Some((DrumKit::Tr707, 1.43)),
                ],
            ),
        ],
        // ディープハウスは少し低め (丸く深い)
        kick_tune: KickTune::Pick(&[-2.0, -1.0, -1.0, 0.0]),
        chimes: (9, 16.0, -8.0, 1.1, 0.3),
        // 柔らかいリム / コンガ / クラベス風の高いリム
        percs: [
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-2.0),
                tone: Some(0.35),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(3.0),
                decay: Some(0.8),
                tone: Some(0.2),
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(5.0),
                decay: Some(1.3),
                tone: Some(0.15),
                ..Perc::NONE
            },
        ],
        lead_db: &[
            (Preset::DeepKeys, -8.8),
            (Preset::HouseOrgan, -5.3),
            (Preset::SynthLead, -8.8),
            (Preset::TechnoVox, -6.1),
            (Preset::FmBell, -7.3),
            (Preset::Rhodes, -8.7),
            (Preset::Wurli, -10.7),
        ],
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
            // スタブは全曲で付点 8 分のディレイ (ユーザーの回答 4 通目では、付点 8 分のステレオのディレイで左右に広げるのは欠かせない扱い。
            // 前は 8 分・付点 8 分・なしを曲ごとに選んでいた。docs/genres/deep-house.md 11 章)
            chord_echoes: &[Echo::Dotted],
            pad_textures: &[Tex::Clean, Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm, Tex::Dark],
        },
        lead_layers: Some(&lead_layers::DEEP),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            // 金属音が増えて重心が下がる分を、フィルタを開けて戻す (前は 0.45)
            hat_tone: 0.56,
            hat_vol: 0.3,
            hat_lp: 11000.0,
            // 0.2 → 0.22: 4 小節のスネアロール (HPF を開いていく高域) を外して `master_highs` の 4〜22 kHz が seed 2 で基準 −15.9 dB を
            // わずかに下回ったので、裏拍のオープンハットで戻す (issue #2。マスターでは持ち上げない)
            ohat_vol: 0.22,
            notch: false,
        },
        // ディープハウス: 強め (59.4 / 60.9 %)。ベース・パーカッション (リム・コンガ)・スタブにも同じグルーヴを掛ける
        swing: Some((&[38.0, 39.0], &["hat", "shaker", "perc", "bass", "chords"])),
        ghost: false,
        // 生演奏の録音のスネア・ハットを使うジャンル (docs/sound_issues_plan.md「P8b」)
        live: &[
            DrumKind::Snare,
            DrumKind::Tom,
            DrumKind::Hat,
            DrumKind::OpenHat,
            DrumKind::Crash,
            DrumKind::Ride,
        ],
        drum_clash: &[],
        lead_alt: &[
            Voice::Fn(alt_rhodes),
            Voice::Fn(alt_wurli),
            Voice::Fn(alt_vibes),
        ],
        classic: None,
        lead_harm: None,
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        step: STEP,
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)。
        // スタブの付点 8 分のディレイ (ユーザーの決定) は自前のまま。
        share: Some(&crate::compose::sound::space::ShareDef {
            own: &[("chords", "delay")],
            // 残響ごと沈むパッドも共有に (返りのダッキング)
            pump: 1.5,
            ..crate::compose::sound::space::ShareDef::HOUSE
        }),
        bass_len: 0.4,
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: true,
        build_arp: false,
        fall: false,
        bridge_arp: false,
        break_hat: true,
        build_lead: true,
        verse_tease: Tease::None,
        climax_shaker: false,
        // イントロ (グルーヴ・イン) は表どおりクラップ無し (`FORMS` の plays)。フィルタを開く入りのセットアップの後半にもクラップを
        // 置かない (以前はセットアップの後半で鳴り始めたクラップがイントロの 16 小節で消え、ヴァースで戻っていた。issue #2)
        intro_backbeat: false,
        lead_loops: false,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.5,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.7,
        rev_kick: 0.35,
        uplift: false,
        impact: (0.25, 0.0),
        downlift: true,
        chimes: (0.35, 0.45),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: None,
        arranged: Some(arranged),
        mixed: Some(mixed),
        finish: Some(finish),
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        // 鍵盤・スタブは deephouse.rs の合成の音色で作る
        instruments: None,
        orch: None,
    },
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.6),
            (("tech_one", super::Block), 0.4),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.6),
            (("push2", super::Block), 0.4),
        ],
        answer: 0.2,
        anticipate: 0.3,
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 1.0,
    // 構成は表の雛形 (構成の回答 1 回目「1. Deep House」。docs/genres/deep-house.md 13 章)。ドロップ前の無音は使わない
    // (表では全休止も基本は使わない)
    form_templates: FORMS,
    // ベース・イン → ドロップの 4 小節のスネアロールを置かない (表に「スネアロールによる急激なビルドアップ」は無い。最後の 1 小節の
    // フィルだけ。issue #2)
    groove_roll: false,
    // セットアップの後半に薄いパッド (表のグルーヴ・インの「薄いパッド」。ユーザーの決定 1)
    setup: crate::compose::ending::SetupDef {
        pad: true,
        bass: false,
    },
    space: Some(&SPACE),
    ..GenreDef::DEFAULT
};

/// 鍵盤の短いフレーズ: 音数は少なめで、拍の裏から入る長めの音 (レイドバック)
pub static DEEP: Style = Style {
    cells: &[
        "...x--x-x-------",
        "...x--x-..x-x---",
        "x--x---xx-------",
        "x--x---x..x-----",
        "x------x--x-----",
        "..x-----x---x---",
    ],
    tails: &["x--x---x--------", "...x--x---------", "x---------------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 5,
    p_app: 0.05,
    p_skip: 0.2,
    p_repeat: 0.15,
    max_run: 2,
    mutate: 0.5,
    bars: 2,
    pickup: 0.4,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.4), (4, 0.4), (6, 0.2)],
    pickup_mid: 0.0,
    contours: &[Contour::Wave, Contour::Arch, Contour::Wave],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Same, Keep],
        &[Same, Hook, Hook, Tail],
        &[Same, Fake, Same, Tail],
    ],
    figures: &[
        (Figure::Line, 0.45),
        (Figure::Repeat, 0.25),
        (Figure::Arp, 0.2),
        (Figure::Pedal, 0.1),
    ],
    p_oct: 0.05,
    leap_long: 0.0,
    step: 0.5,
    motions: DEEP_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

/// マスター音量の補正 (倍率)。サブ寄りのベースはキックの間を長い音で埋めるので、テックハウスのローリング
/// (短い音・キックと同じ拍) の曲より RMS が 0.7 dB ほど大きい (リミッタの手前の音量はほぼ同じ)。ローリングの曲を
/// その分上げて揃える
pub fn master_trim(p: &Plan) -> f32 {
    if p.kit.bass == "bass_tech" { 1.08 } else { 1.0 }
}

/// 曲ごとのベースの中域 (docs/genres/deep-house.md 23 章): 定番・1 オクターブ上の四角波・オルガン風 (3 倍音のサイン)。サブと基音の
/// 大きさはどれも同じで、違うのは 2 倍音から上だけ。定番のほかは `preset` を外し、カットオフを動かす型 (`sound::uppers`) を掛けない
const SUB_BASSES: &[Alt] = &[
    (Preset::DeepSubBass, 0.5, 0.34, |_| {}),
    (Preset::DeepSubBass, 0.3, 0.323, |s| {
        s.preset = None;
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.35, 12.0);
    }),
    (Preset::DeepSubBass, 0.2, 0.323, |s| {
        s.preset = None;
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.4, 19.02);
        s.filter.cutoff *= 2.0;
    }),
];

/// [`SUB_BASSES`] のローリング版。定番の saw は 2・3 倍音を持っていて足した音が埋もれる (2 倍音は打ち消し合う) ので、主オシレータを
/// 三角波にする。三角波の基音は saw の 1.27 倍なので、音量を下げ、サブを上げて揃える
const ROLL_BASSES: &[Alt] = &[
    (Preset::DeepRollBass, 0.5, 0.37, |_| {}),
    (Preset::DeepRollBass, 0.3, 0.29, |s| {
        s.preset = None;
        (s.osc, s.sub) = (Wave::Triangle, 0.51);
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.35, 12.0);
    }),
    (Preset::DeepRollBass, 0.2, 0.29, |s| {
        s.preset = None;
        (s.osc, s.sub) = (Wave::Triangle, 0.51);
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.5, 19.02);
        s.filter.cutoff *= 1.5;
    }),
];

/// 曲ごとの主旋律 (docs/genres/deep-house.md 24 章): 定番のエレピ・M1 風のオルガン・丸めたアナログ (saw)・笛 (遅い立ち上がりと息)。
/// 後ろのローパスで高い倍音は聞こえないので、違いは 2〜5 倍音と立ち上がりで作る。
/// 倍音の少ない伸びる音は、揺らさないとブレイクの深い残響で左右が片寄る (ビブラートで散らす)
const LEADS: &[Alt] = &[
    (Preset::DeepKeys, 0.55, 0.3, |_| {}),
    (Preset::HouseOrgan, 0.15, 0.2, |s| {
        s.voices = 6;
        vibrato(s, 6.0, 0.0, 0.2);
    }),
    (Preset::SynthLead, 0.15, 0.3, |s| {
        (s.voices, s.glide, s.osc2_level) = (6, 0.0, 0.0);
        s.filter.cutoff = 2000.0;
    }),
    // 立ち上がりは `finish` で遅くする
    (Preset::TechnoVox, 0.15, 0.22, |s| {
        (s.voices, s.attack, s.sustain, s.release) = (6, 0.004, 0.85, 0.15);
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Sine, 0.35, 12.0);
        vibrato(s, 5.0, 0.3, 0.2);
    }),
];

/// ディープハウスの音程のあるパートのトラック
pub fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "deephouse-sound");
    let lo = p.lead_oct;
    let beat_ms = 60_000.0 / crate::compose::SOUND_BPM as f32;

    // ベース: テックハウスのローリング (bass_tech) は saw の短いベース、それ以外は丸いサブ寄りのベース (キックの間)。
    // 中域は曲ごと ([`SUB_BASSES`]・[`ROLL_BASSES`])
    let (inst, vol, fx) = if p.kit.bass == "bass_tech" {
        let cut = (280.0 + 60.0 * rng.f()).round() as f32;
        let (mut inst, vol) = pick_alt(p, "bass", ROLL_BASSES);
        if let Instrument::Synth(s) = &mut inst {
            // `deep_roll_bass` の 300 Hz 比
            s.filter.cutoff = (s.filter.cutoff * cut / 300.0).round();
        }
        (
            inst,
            vol,
            vec![
                fx!(Drive {
                    amount: 1.5,
                    mix: 0.2
                }),
                fx!(Eq {
                    hp: 35.0,
                    mid: -3.0,
                    mid_freq: 300.0
                }),
                // キックと同じ拍に音があるので深め
                sidechain(10.0, 8.0, 1.0, (0.35 * beat_ms).round()),
            ],
        )
    } else {
        let (inst, vol) = pick_alt(p, "bass", SUB_BASSES);
        (
            inst,
            vol,
            vec![
                fx!(Eq {
                    hp: 32.0,
                    lp: 2500.0,
                    mid: -2.0,
                    mid_freq: 300.0
                }),
                // キックと同じ拍 (1・4 拍目の頭) にも音がある (bass_deep_on) ので強め: キックの頭で約 8 dB 下がり、半拍で
                // -3 dB まで持ち上がる (`pump_report` の低域。ユーザーの回答 6 通目。前は 6 dB・0.25 拍で頭 -3 dB、
                // docs/genres/deep-house.md 12 章)
                sidechain(12.0, 8.0, 1.0, (0.3 * beat_ms).round()),
            ],
        )
    };
    b.track("bass", inst, vol, 0.0, fx, (Follow::Root, -2));

    // パッド: 暗いローパス (セクションで少し開く) を 16 拍の LFO で揺らし、キックで軽くうねらせる。
    // 音色は deep_pad かストリングマシン風 (専用の乱数。倍率はソロの RMS を揃える音量)
    let (pad_p, pad_g) = *Rng::new(p.seed, "preset:deephouse").pick(&[
        (Preset::DeepPad, 1.0),
        (Preset::DeepStringPad, STRING_PAD_GAIN),
    ]);
    b.track(
        "pad",
        synth(pad_p, |s| {
            s.filter.lfo_period = *rng.pick(&[16.0, 16.0, 8.0]);
        }),
        0.13 * pad_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 180.0,
                low: -3.0,
                low_freq: 250.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.3,
                phase: 0.5
            }),
            fx!(Reverb {
                size: 0.7,
                mix: 0.28,
                predelay: 30.0,
                lowcut: 200.0,
                highcut: 6000.0
            }),
            duck("kick", 0.4, 0.9),
            fx!(Width { amount: 1.3 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ブレイク・落ちサビ・ドロップの山の 8 小節に重ねる): 同じ音色を 1 オクターブ上で明るく薄く。
    // リバーブの本数を増やさないよう、コーラスと幅で広げる
    b.track(
        "pad2",
        synth(Preset::DeepPad, |s| {
            (s.filter.cutoff, s.filter.lfo_depth) = (2400.0, 0.3);
        }),
        0.07,
        0.1,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.3,
                phase: 0.5
            }),
            duck("kick", 0.3, 0.9),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::ChordNear, 1),
    );

    // スタブ: m9 / maj9 のオルガン寄りのヒットを付点 8 分のディレイで飛ばす (リバーブは使わない。空間はディレイで)
    let stab_cut = (950.0 + 300.0 * rng.f()).round() as f32;
    // (またはコードメモリー風の saw のスタブ。候補の乱数は役割ごとの専用の系列。曲ごとのカットオフは deep_stab の
    // 1.1 kHz 比で)
    let (stab_p, stab_g) = *Rng::new(p.seed, "preset:deephouse:chords").pick(&[
        (Preset::DeepStab, 1.0),
        (Preset::DeepStab, 1.0),
        (Preset::DeepChordStab, CHORD_STAB_GAIN),
    ]);
    b.track(
        "chords",
        synth(stab_p, |s| {
            s.filter.cutoff = (s.filter.cutoff * stab_cut / 1100.0).round()
        }),
        0.15 * stab_g,
        -0.15,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            crate::compose::sound::tape(
                delay(0.75, 0.4, 0.25, 400.0),
                crate::compose::sound::TAPE_MID,
                0.23,
            ),
        ],
        (Follow::Chord, 0),
    );

    // リード: 曲ごと ([`LEADS`])。エレピだけ左右に揺れるトレモロを深く
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.66,
            mix: mix,
            predelay: 20.0,
            lowcut: 250.0,
            highcut: 7000.0
        })
    };
    let (inst, vol) = pick_alt(p, "lead", LEADS);
    let keys = matches!(&inst, Instrument::Synth(s) if s.preset == Some(Preset::DeepKeys));
    b.track(
        "lead",
        inst,
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: 2.0,
                mid2_freq: 2500.0
            }),
            fx!(Tremolo {
                depth: if keys { 0.3 } else { 0.15 },
                sync: 1.0,
                phase: 0.5
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.2, 400.0),
            hall(0.2),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): エレピを薄く短く (リバーブ無し)
    b.track(
        "lead2",
        synth(Preset::DeepKeys, |s| {
            (s.decay, s.sustain) = (0.8, 0.0);
            s.filter.cutoff = 5000.0;
        }),
        0.1,
        0.25,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.5, 0.3, 0.2, 500.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (イントロの予告): エレピ
    b.track(
        "keys",
        synth(Preset::DeepKeys, |_| {}),
        0.28,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            fx!(Tremolo {
                depth: 0.3,
                sync: 1.0,
                phase: 0.5
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.22, 400.0),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ビルド・ブリッジのロングトーン: パッドの音色を速く立ち上げ、少し明るく
    b.track(
        "vox",
        synth(Preset::DeepPad, |s| {
            (s.voices, s.attack, s.release) = (4, 0.12, 0.5);
            (s.filter.cutoff, s.filter.lfo_depth) = (1600.0, 0.2);
        }),
        0.16,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: 2.0,
                mid2_freq: 3000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
            fx!(Reverb {
                size: 0.6,
                damp: 0.3,
                mix: 0.2,
                predelay: 10.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, lo),
    );
}

/// イントロを 8 小節ごとに 1 つずつ厚くする (docs/genres/deep-house.md 22 章): シェイカーを頭から、後半にフィルタを閉じた
/// スタブかパーカッションを足す。スタブは曲の約半分 (割合は推測)。パーカッションが頭から鳴る入り (`DrumsFirst`) は後半でスタブに
/// 入れ替え (足すとヴァースの頭より厚くなり、次で減って聞こえる)、予告の入り (`Teaser`) は後半に鍵盤が入るので足さない
fn intro_grow(b: &mut Builder, p: &Plan) {
    let Some(s) = p.secs.iter().find(|s| s.part == Part::Intro) else {
        return;
    };
    b.put("shaker", "shaker", s.at, s.bars);
    let (h, n) = (s.at + s.bars / 2, s.bars - s.bars / 2);
    let stab = Rng::new(p.seed, "deephouse-intro-grow").chance(0.45);
    match p.intro {
        IntroKind::Teaser => {}
        IntroKind::Standard | IntroKind::FilterOpen if !stab => b.put("perc", p.kit.perc, h, n),
        _ => {
            crate::compose::form::cut(b, "perc", h, s.end());
            b.put("chords", p.kit.chords, h, n);
            // 音源のカットオフを動かすと、曲全体で強弱 → カットオフ (`vel_cutoff`) が外れるので、EQ のローパスで閉じる (0 で無効)
            b.sweep("chords", "fx.eq.lp", h, n, 500.0, 1000.0);
            b.hold("chords", "fx.eq.lp", s.end(), 0.0);
        }
    }
}

/// 9 度を積んだスタブを、主旋律・ベースとぶつかる小節だけ 7 度に替える (`Hooks::arranged`)
fn arranged(b: &mut Builder, p: &Plan) {
    intro_grow(b, p);
    safe_ninths(b, p, "dstab_");
}

/// ドロップの頭はスタブのヴァンプ (`Hooks::mixed`): 最後でなく、すぐ後にドロップが続かないドロップ では、主題 (`lead`
/// と重ねの層 `lead_*`) を前半 8 小節から外して後半から足し、オクターブ上の `lead2` は外す (ドロップの頭は 9 度のスタブ・パッド・ベース・
/// リズム。「短いスタブの繰り返しが主役で、柔らかい旋律は後から」)。最後のドロップ (とダブルドロップ) は頭から主題が揃う。
/// detroit-techno の `mixed` と同じ規則を雛形の行ごとに (構成の雛形では、行の長さが 16〜32 小節あるので、該当する行が 1 つでも主題の音数は
/// 足りる。以前の「該当が 1 つだけの曲は減らさない」は外した)。docs/genres/deep-house.md
fn mixed(b: &mut Builder, p: &Plan) {
    // 雛形の行ごと (32 小節の行は 16 + 16 を 1 つ): 最後のドロップの行 (グルーヴ B) 以外の行の頭 8 小節
    let bare = crate::compose::form::bare_rows(p);
    for t in b.tracks.iter_mut().filter(|t| t.name.starts_with("lead")) {
        let whole = t.name == "lead2";
        t.clips.retain(|c| {
            c.param.is_some()
                || !bare
                    .iter()
                    .any(|&(a, e)| (a..if whole { e } else { e.min(a + 8) }).contains(&c.at.bar))
        });
    }
}

/// ブレイクの主題をエレピ (`lead` か、その替えの `lead_alt`) が弾く曲の 3 割 (推測) は、そこを物理モデルのピアノで弾く (docs/genres/deep-house.md 20 章)。
/// エレピはこのジャンルの顔なので控えめにし、ドロップと、オルガン・ビブラフォン風のブレイクは替えない。
/// 倍率は元の音色と同じラウドネスになる値
fn piano_break(s: &mut crate::score::Draft, p: &Plan) {
    let alt = s.tracks.iter().any(|t| t.name == "lead_alt");
    let from = if alt { "lead_alt" } else { "lead" };
    let gain = match s.tracks.iter().find(|t| t.name == from).map(|t| &t.inst) {
        Some(Instrument::Synth(x)) => match x.preset {
            Some(Preset::DeepKeys) => 1.21,
            Some(Preset::Rhodes | Preset::Wurli) => 1.0,
            _ => return,
        },
        _ => return,
    };
    let part = crate::compose::Part::Break;
    crate::compose::parts::piano::move_part(s, p, (from, "keys_pno"), part, 0.3, gain);
}

/// ブレイクのピアノ・笛の立ち上がりと、ベースの種類で変わる曲の大きさを揃える (`Hooks::finish`)
fn finish(s: &mut crate::score::Draft, p: &Plan) {
    piano_break(s, p);
    // 笛の立ち上がり。音源の段で遅くすると、揺らぎ (`sound::vary`) の引く乱数の数が変わり、ほかのパートと共有のディレイまで変わる
    for t in &mut s.tracks {
        if let Instrument::Synth(x) = &mut t.inst
            && (t.name.as_str(), x.preset) == ("lead", Some(Preset::TechnoVox))
        {
            x.attack = 0.04;
        }
    }
    s.master.volume *= master_trim(p);
}

/// ディープハウス: 暗いパッドを敷いて開いていき、スタブは後半から (8 小節のヴァースは頭から) (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    let half = n / 2;
    let pad = "pad7";
    b.put("pad", pad, a, n);
    // フィルター・オープン (表の固有のセクション): 和音のパッドのローパスをヴァースの 16〜32 小節かけて開き、ドロップの値 (1.4 kHz) へ繋ぐ。
    // 以前は 900 Hz で固定。始まりの 500 Hz は憶測
    b.sweep("pad", "filter.cutoff", a, n, 500.0, 1400.0);
    let ca = if n > 8 { a + half } else { a };
    b.put("chords", k.chords, ca, e - ca);
}

/// ディープハウス: スタブは頭から。パッドは暗いまま (山のブロックだけ climax_block が開く) (`Hooks::drop`)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, cb: Option<u32>) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    b.put("chords", k.chords, a, n);
    if cb != Some(a) {
        b.hold("pad", "filter.cutoff", a, 1400.0);
    }
}

/// 主旋律の替え (`SoundDef::lead_alt`): エレピ
fn alt_rhodes() -> Instrument {
    synth(Preset::Rhodes, |s| s.voices = 6)
}

/// 主旋律の替え: ウーリッツァー
fn alt_wurli() -> Instrument {
    synth(Preset::Wurli, |s| s.voices = 6)
}

/// 主旋律の替え: ビブラフォン風 (ベルの FM を浅く、減衰を長く)
fn alt_vibes() -> Instrument {
    synth(Preset::FmBell, |s| {
        s.filter.cutoff = crate::compose::sound::BELL_LP;
        s.fm_index *= 0.5;
        (s.attack, s.decay, s.sustain, s.release) = (0.001, 1.8, 0.0, 1.0);
        s.voices = 6;
    })
}

/// ディープハウス: 9 度・11 度の響きとガイドトーン
const DEEP_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Tension, 0.3),
    (crate::compose::melody::Motion::Guide, 0.25),
    (crate::compose::melody::Motion::Common, 0.25),
    (crate::compose::melody::Motion::Chord, 0.2),
];

/// ステップ型 LFO (docs/preset_plan.md 5.6): 曲の 4 割で、ドロップと後半のビルドにコードのスタブのカットオフ (浅め。スウィングとずれないよう 8 分の段)
const STEP: crate::compose::sound::step::StepDef = crate::compose::sound::step::StepDef {
    share: 0.4,
    parts: &[crate::compose::sound::step::StepPart {
        track: "chords",
        rate: 0.5,
        cutoff: 0.7,
        reso: 0.08,
        amp: 0.0,
        drive: 0.0,
    }],
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章): FX なしの境界が入れる前から 30% を下回るので
/// 空いている境界には足さず (`at` は空)、既存の短いリバースシンバルの置き換え (`swap`) とリバーブのスローだけ。型の表は控えめの土台
const SPACE: SpaceDef = SpaceDef {
    at: &[],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 1 回目「1. Deep House」の型 1。約 80 % の型だけが書かれているので全曲この型 (ユーザーの決定 7))。
/// 「16 または 32」は割合が無いので 5 割ずつ (憶測)。グルーヴ B (32 小節) は 16 + 16。各セクションの中身は以前の実装のまま
/// (ヴァースのスタブは後半から・ドロップの頭はスタブのヴァンプ)。ビルド・ドロップ前の無音は置かない (表の「無いセクション」)
const FORMS: &[FormTemplate] = &[FormTemplate {
    weight: 1.0,
    arc: Arc::Two,
    secs: &[
        // キック・ハット・薄いパッド (主旋律は抜き)。表はベースも抜くが、セットアップのベース (繋ぎ。共通の決まりで全曲) がイントロの頭で
        // 消えて 16 小節後に戻るので、以前どおりベースは残す (setup_bass_leads_into_next。質問)
        FormSec {
            part: Part::Intro,
            name: "グルーヴ・イン",
            bars: &[(16, 1.0)],
            energy: (2, 2),
            plays: Some(&[Kick, Bass, Hat, Chords, Fx]),
            ..S
        },
        // 和音のパッドのローパスを行の長さ (16〜32 小節) かけて開く (`verse`)
        FormSec {
            part: Part::Verse,
            name: "ベース・イン (グルーヴ A)",
            bars: &[(16, 0.5), (32, 0.5)],
            energy: (3, 3),
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "エレメント・イン (展開 A)",
            bars: &[(16, 0.5), (32, 0.5)],
            energy: (4, 4),
            ..S
        },
        // キック・ベース抜き。パッド・和音のスタブ・薄い FX。主題の倍の音価の鍵盤 (以前の中身。主旋律の一時的な音色替え `lead_alt` の
        // 置き場) は残す (表には無い。質問)
        FormSec {
            part: Part::Break,
            name: "ミニ・ブレイク",
            bars: &[(8, 0.5), (16, 0.5)],
            energy: (2, 2),
            plays: Some(&[Chords, Lead, Fx]),
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "グルーヴ B (ピーク)",
            bars: &[(32, 1.0)],
            energy: (4, 5),
            ..S
        },
        // リードとパッドを外して、ドラムとベースのみに
        FormSec {
            part: Part::Outro,
            name: "ストリップ・アウト",
            bars: &[(16, 1.0)],
            energy: (2, 3),
            plays: Some(&[Kick, Bass, Hat, Clap, Fx]),
            ..S
        },
    ],
}];
