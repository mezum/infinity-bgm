//! ジャンル nu-disco の値 (登録簿の項目。docs/plugins.md 3.4)
//!
//! ニューディスコ (ディスコ・ハウス / フレンチ・タッチ寄り) の音色・編曲・メロディの語法 (docs/genres.md「ニューディスコ」、
//! docs/sound_design.md「ニューディスコ」)。
//!
//! ディープハウス・シンセウェーブと同じ形: 音程のあるパート (ベース・ストリングス・鍵盤の刻み・ギターのカッティング・
//! ストリングスの駆け上がり・ボーカルチョップ風のリード・重ね・鍵盤・ロングトーン) はここで作る。ドラム・変わり目の FX は
//! sound.rs の共通の作り方にキット `disco` を当てる。スウィングは sound.rs の `groove` (ハット・パーカッション・ギター)。
//! 編曲は 4 つ打ちの `dance_section` で組み、ヴァースとドロップの上物だけ [`verse`]・[`drop`] で置く。鍵盤の刻みと
//! ギターはチェーンの頭のローパス (`fx.filter.cutoff`) をヴァースで開いていき、ドロップで開き切る (フレンチ・タッチの
//! フィルタのループ)

use super::{
    Arc, ArrangeDef, BACK, Backbeat, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, Inversion, KEEP, KickTune,
    Lift, Mo, Motion, OFF, OutroKind, Part, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex,
    TransitionDef, Valley, VaryDef, lead_layers,
};
use crate::compose::backing::turn_riff;
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::sound::{SYNTH_STAB_GAIN, delay, duck, fx, sidechain, synth, tail};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Placement, Pos};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::{FilterMode, Preset};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("nu-disco"),
    label: "Nu-Disco",
    blurb: "ディスコを現代風にしたハウス (112〜122 BPM)\n・オクターブで跳ねるファンキーなベース\n・裏拍のスタブとストリングスの短いリフ\n・7 度・9 度の入った明るい和音",
    aliases: &["nudisco", "disco"],
    genre: Some(Genre::NuDisco),
    group: super::Group::House,
    seed_salt: 10,
    // 本来 110〜124 (例は 115・121)。シンセウェーブとディープハウスの間を埋める帯にした。
    // 下端 112〜119 はシンセウェーブ、上端 115〜122 はディープハウス、117〜122 はハウスと OVERLAP_STEP 以内で重なる
    // (docs/genres.md「ニューディスコ」)
    bpm: (112.0, 122.0),
    family: Family::Dance,
    // 明るい長調が主 (長調系を半分以上)。ドリアの m7 の響き (ファンク) と短調も
    scales: &[
        (Scale::Major, 0.55),
        (Scale::Dorian, 0.3),
        (Scale::Minor, 0.15),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 1.15,
    // 夜の都会のダンスフロア (祝祭)・夜・くつろぎ
    themes: &[
        ("city", 2.5),
        ("festival", 2.0),
        ("time", 1.2),
        ("cozy", 0.8),
    ],
    feel_energy: 0.0,
    theme: crate::compose::melody::ThemeDef {
        style: &DISCO,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.8,
        },
        climaxes: &[(0.0, 0.45), (0.25, 0.6), (0.5, 0.85)],
        // 小節の頭を食う先取り (割り当ては類推。docs/melody.md 6.24)
        ahead: 0.6,
        // 反復の単位を原型の形のまま写す (docs/melody_issues_plan.md M1)
        keep_shape: 0.8,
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
        // 強拍・長い音の 9 度・6 度・sus4 → 3 度 (docs/melody_issues_plan.md M6-2)
        color: 0.25,
        // 半音下からのアプローチ・短 3 度のすり上げ (スケール外の装飾音。docs/melody_issues_plan.md M6-1)
        chroma: 0.2,
        // 句の終わりを空けて返す楽器 (docs/melody.md 6.26): ストリングス (ディスコはストリングスとホーンが合間を埋める)、時々エレピ (類推)
        reply: 0.6,
        reply_by: &[("arp", 0.7, 105), ("keys", 0.3, 65)],
        // 小節の動きの型: 跳んで戻る形・和音をなぞる形を主に、隣の音へ動く形は控えめ (割り当ては類推。docs/melody.md 6.27)
        moves: &[
            (crate::compose::melody::Move::Up, 0.8),
            (crate::compose::melody::Move::Down, 0.8),
            (crate::compose::melody::Move::Hill, 1.0),
            (crate::compose::melody::Move::Dip, 1.0),
            (crate::compose::melody::Move::Leap, 1.5),
            (crate::compose::melody::Move::Dive, 1.5),
            (crate::compose::melody::Move::PedalDown, 0.8),
            (crate::compose::melody::Move::PedalUp, 0.8),
            (crate::compose::melody::Move::ArpUp, 1.0),
            (crate::compose::melody::Move::ArpDown, 1.0),
            (crate::compose::melody::Move::FallThirds, 0.8),
            (crate::compose::melody::Move::ClimbThirds, 0.8),
        ],
        // 2 小節の区切りの息継ぎの置き方 (docs/melody.md 6.29)
        breath: crate::compose::melody::Breath::MIX,
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Groove,
        // DJ で繋ぐディスコ・ハウスなので 8 / 16 小節のイントロ (フィルタで開いていく入りが多い)。イントロ無し (セットアップから
        // 直接) は 1 割未満 (ユーザーの仕様。サビ頭の型は無しの重みが 3 倍になるので、曲全体で 1 割未満に収まる値。docs/genres/nu-disco.md 11 章)
        intro: (0.05, 0.55, 0.3),
        gap: 0.25,
        gap_fills: &[
            (GapFill::Snare, 0.35),
            (GapFill::Kick, 0.35),
            (GapFill::Swell, 0.3),
        ],
        long_swell: false,
        // グルーヴ型: フックが戻る山が多め (サビ頭も)。谷は 8 小節のブレイクかヴァース
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.25),
                (Arc::Three, 0.35),
                (Arc::Early, 0.25),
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
            quiet: 0.2,
            valleys: &[
                (Valley::Br8, 0.45),
                (Valley::Groove8, 0.35),
                (Valley::Groove16, 0.2),
            ],
        }),
        // ニューディスコ: ドラム (キックとハット) とベースから始め 8 小節ごとに足す入りが 55 %、フィルタを閉じた全体を開く入りが
        // 30 % (ユーザーの仕様。docs/genres/nu-disco.md 12 章)。残り 15 % の分け方は憶測
        intros: &[
            (IntroKind::Standard, 0.1),
            (IntroKind::DrumsFirst, 0.55),
            (IntroKind::FilterOpen, 0.3),
            (IntroKind::Teaser, 0.05),
        ],
        // テクノ: ビートを保って抜いていく (キメ・ハーフタイムで終わらない。DJ が次の曲を重ねやすい)
        // ニューディスコ: フィルタを閉じていく終わりが主 (4 つ打ちを保つ。キメ・ハーフタイムで終わらない)
        outros: &[
            (OutroKind::Strip, 0.2),
            (OutroKind::FilterClose, 0.35),
            (OutroKind::BeatOnly, 0.2),
            (OutroKind::Motif, 0.1),
            (OutroKind::Ambient, 0.15),
        ],
        valleys: // 主題を鍵盤が弾く落ちサビもブレイクと同じ役 (主題・ストリングスの白玉)。山 2 つの型の唯一の谷が落ちサビになる曲を捨てない
        &[Part::Break, Part::Quiet],
    },
    rhythm: RhythmDef {
        // ニューディスコ: オクターブを跳ねるベースが主 (8 分の交互・16 分のシンコペーション・スラップ風)、時々ファンク
        bass: &[
            "bass_oct",
            "bass_oct",
            "bass_disco",
            "bass_disco",
            "bass_disco_slap",
            "bass_funk",
        ],
        // ニューディスコのヴァース: 8 分のオクターブ / ファンク / 8 分裏
        sparse: &["bass_oct", "bass_oct", "bass_funk", "bass_off"],
        dense: ("bass_disco_slap", "bass_disco"),
        fill: 0.5,
        accent_scale: 1.0,
        // 区切りのフィル: 高い方から下りるタム [F3]。軽い型は推測。キックは抜かない (サビは全部の拍にキック) (docs/structure.md 3.16)
        fills: &[
            ("fill", 0.2),
            ("fill_snt", 0.25),
            ("fill_tom", 0.35),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[
            ("332", 0.3),
            ("8th", 0.3),
            ("stop", 0.25),
            ("half332", 0.15),
        ],
        // 2・4 拍だけのクラップが型 (`nudisco_sound`)
        drums: Some([HAT16, HAT8, BACK, OFF, KEEP]),
        setup_bass: "bass_oct",
        // ニューディスコ: クラビ / エレピの刻み (裏・16 分・9 度の押し)、ストリングスの駆け上がり、コンガ / タンバリン
        chords: &["nd_comp_off", "nd_comp_16", "nd9_push"],
        arp: &["fill_nd_run", "fill_nd_run32"],
        perc: &["perc_disco", "perc_disco2", "perc_house"],
        intro_bass: &[
            ("bass_off", 0.5),
            ("bass_off16", 0.3),
            ("bass_gallop16", 0.2),
        ],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("push", 0.4)],
        // ニューディスコ: セカンダリードミナント (ii–V の連鎖) とドリアの IV・借用の iv (ファンクの m7 の色)
        colors: &[
            ("secondary dominant", 0.4),
            ("dorian IV", 0.3),
            ("borrowed iv", 0.3),
        ],
        dim: 0.1,
        sus: 0.35,
        // ニューディスコ: ii–V の連鎖 (5 度圏)・ドロップのループ・上昇・下降・クリシェ。ビルドでも和音を動かす
        // (IV に留まる型は 16 小節のビルドでロングトーンが同じ音に張り付く)
        builds: &[
            ("fifths", 0.25),
            ("drop loop", 0.2),
            ("rising", 0.25),
            ("descending", 0.1),
            ("short loop", 0.1),
            ("cliche", 0.1),
        ],
        inversion: Some(Inversion {
            p: 0.3,
            cap: 2,
            only: &[],
            skip: &[],
        }),
        hook_colors: 0.4,
        // 最後のドロップで時々上げる (ディスコの転調)
        lift: Lift::Chance(0.15),
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.15,
        diatonic: false,
        iv_over_v: false,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        // ニューディスコ: 7 度の和音を主にした 1 小節ずつの循環 (ii7–V–Imaj7、i7–iv のヴァンプ)。彩りの入る小節は
        // 三和音 (借用和音・副次和音に替えられる)。短調・ドリアでは vi (ドリアで減三和音) を使わない
        minor: &[
            ("1(7) | 4 | 1(7) | 4(7)", "1(7) | 4 | 7 | 1(7)"),
            ("1(7) | 7 | 4 | 7", "1(7) | 7 | 4 | 1(7)"),
            ("4(7) | 4 | 1(7) | 1(7)", "4(7) | 7 | 1(7) | 1(7)"),
            ("1(7) | 3 | 4 | 7", "1(7) | 3 | 4 7 | 1(7)"),
        ],
        major: &[
            ("2(7) | 5 | 1(7) | 6", "2(7) | 5 | 1(7) | 1(7)"),
            ("1(7) | 6 | 4 | 5", "1(7) | 6 | 4 5 | 1(7)"),
            ("4(7) | 3 | 2(7) | 1(7)", "4(7) | 3 | 2 5 | 1(7)"),
            ("1(7) | 4 | 1(7) | 4", "6(7) | 4 | 5 | 1(7)"),
            // Just the Two of Us 進行 / 丸サ進行の頭 (IVmaj7–III7–vi7。シティポップ・ファンク)。III7 は問いの 1 回だけにし、
            // 答えはダイアトニック (v7–I7 まで入れると非ダイアトニックの和音が増えすぎる)
            ("4(7) | 3(dom7) | 6(7) | 6(7)", "4(7) | 5 | 1(7) | 1(7)"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Disco,
        // 生寄りが定番。707 と、生のスネア + 808 のクラップ・ハット (docs/genres/nu-disco.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    Some((DrumKit::Tr707, 1.01)),
                    Some((DrumKit::Tr707, 0.97)),
                    Some((DrumKit::Tr707, 1.07)),
                    Some((DrumKit::Tr707, 1.12)),
                    Some((DrumKit::Tr707, 1.1)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::Tr808, 0.88)),
                    None,
                    Some((DrumKit::Tr808, 1.16)),
                    Some((DrumKit::Tr808, 1.16)),
                ],
            ),
        ],
        kick_tune: KickTune::Pick(&[-1.0, 0.0, 0.0, 1.0]),
        chimes: (11, 18.0, -4.0, 1.0, 0.3),
        // コンガ / タンバリン風 (金属音の多いハットを長めに) / カウベル
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(2.0),
                decay: Some(0.8),
                tone: Some(0.2),
            },
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(1.8),
                tone: Some(0.75),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Cowbell,
                tune: Some(-2.0),
                decay: Some(0.7),
                ..Perc::NONE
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
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm, Tex::Dark],
        },
        lead_layers: Some(&lead_layers::DISCO),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.7,
            hat_vol: 0.22,
            hat_lp: 0.0,
            // 0.21 → 0.23: 4 小節のスネアロール (HPF を開いていく高域) とドラム & ベース・ブレイクのギターを外して `master_highs` の
            // 4〜22 kHz が seed 2 で基準 −15.9 dB をわずかに下回ったので、裏拍のオープンハットで戻す (issue #4。マスターでは持ち上げない)
            ohat_vol: 0.23,
            notch: false,
        },
        // ニューディスコ: 軽め (54.7 / 56.3 %)。16 分のハット・パーカッション・ギターのカッティング (ベースとキックは
        // ストレート)
        swing: Some((&[35.0, 36.0], &["hat", "perc", "gtr"])),
        ghost: false,
        // 生のドラム (70 年代のディスコの録音) が元なので、キックとクラップ以外の全部を生ドラム寄りに (docs/sound_issues_plan.md「P8b」)
        live: &[
            DrumKind::Snare,
            DrumKind::Tom,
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
        step: STEP,
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)。
        // リフの付点 8 分は自前のまま (主旋律が 8 分の曲で崩れる)。
        share: Some(&crate::compose::sound::space::ShareDef {
            own: &[("stab_loop", "delay")],
            // 残響ごと沈むパッドも共有に (返りのダッキング)
            pump: 1.25,
            ..crate::compose::sound::space::ShareDef::HOUSE
        }),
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
        orch_fill: 0.6,
        long_rev: &[(16.0, 0.3), (8.0, 0.4), (4.0, 0.3)],
        rev_crash: 0.6,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.4, 0.0),
        downlift: false,
        chimes: (0.35, 0.45),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: None,
        arranged: Some(arranged),
        mixed: Some(drop_riff),
        finish: Some(finish),
        verse: Some(verse),
        drop: Some(drop),
        build: Some(build),
        // 鍵盤・ギター・ストリングスは nudisco.rs の合成の音色で作る
        instruments: None,
        orch: Some(orch),
    },
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.6),
            (("offpush", super::Block), 0.4),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.6),
            (("dot8", super::Block), 0.4),
        ],
        answer: 0.25,
        anticipate: 0.2,
        swing: &["chords"],
        ..super::BackingDef::DEFAULT
    }),
    peak_tension: 1.0,
    // 構成は表の雛形 (構成の回答 1 回目「5. Nu-Disco」と 2 回目の型 2。docs/genres/nu-disco.md 13 章)。ドロップ前の無音は使わない
    form_templates: FORMS,
    // ヴァース (型 2 のドラム & ベース・ブレイクも) → コーラスの 4 小節のスネアロールを置かない (ディスコ由来の 1 小節のフィル・
    // ドロップ頭のクラッシュ・ストリングスの駆け上がりで繋ぐ。issue #4)
    groove_roll: false,
    // セットアップの後半に薄いパッド (型 2 のグルーヴ・イントロの「薄いパッド」。ユーザーの決定 1)
    setup: crate::compose::ending::SetupDef {
        pad: true,
        bass: false,
    },
    space: Some(&SPACE),
    ..GenreDef::DEFAULT
};

/// ドロップの主旋律 (ボーカルチョップ風): 1 拍目から入り、16 分の裏へ食う短い音の反復。句末だけ少し伸ばす
pub static DISCO: Style = Style {
    cells: &[
        "x-xx..x-x---x---",
        "x-xx..x-..x-x---",
        "x-..x-xx..x-x---",
        "xx-.x-x-..x-----",
        "..xx-.x-x---x---",
    ],
    tails: &["x-x-x-----------", "..x-x-x---------", "x-xx..x---------"],
    ends: &[],
    notes: (3, 7),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 7,
    p_app: 0.1,
    p_skip: 0.2,
    p_repeat: 0.12,
    max_run: 2,
    mutate: 0.3,
    bars: 2,
    pickup: 0.7,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.4), (4, 0.4), (6, 0.2)],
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
        &[Same, Fake, Same, Tail],
        &[Same, Hook, Fake, Contrast],
    ],
    figures: &[
        (Figure::Line, 0.5),
        (Figure::Repeat, 0.2),
        (Figure::Arp, 0.3),
    ],
    p_oct: 0.05,
    leap_long: 0.0,
    step: 0.5,
    motions: DISCO_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

/// 鍵盤の刻み・ギターのループを開閉するローパス (チェーンの頭。開き切った値)
const LOOP_OPEN: f32 = 16000.0;

/// ギターのカッティングの型 (曲ごとに 1 つ。専用の乱数なので他の判断は変わらない)
fn gtr_pattern(p: &Plan) -> &'static str {
    Rng::new(p.seed, "nudisco-gtr").pick(&["nd_gtr16", "nd_gtr16", "nd_gtr_skank"])
}

/// ヴァース: ストリングスの白玉を薄く敷き、鍵盤の刻みを頭から、ギターを後半から (8 小節のヴァースは頭から) 置いて、
/// どちらもチェーンのローパスを開いていく (フレンチ・タッチのフィルタのループ)
pub fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad7", a, n);
    b.hold("pad", "filter.cutoff", a, 1800.0);
    b.put("chords", p.kit.chords, a, n);
    b.sweep("chords", "fx.filter.cutoff", a, n, 700.0, 9000.0);
    let ga = if n > 8 { a + n / 2 } else { a };
    b.put("gtr", gtr_pattern(p), ga, e - ga);
    b.sweep("gtr", "fx.filter.cutoff", ga, e - ga, 900.0, 9000.0);
}

/// ドロップ: 鍵盤の刻みとギターを開き切ったローパスで頭から。ストリングスの駆け上がりは 8 小節目の後半
/// (最後のドロップは 4 小節ごと。最も厚くする)。パッド (ストリングスの白玉) は共通の編曲が置く
pub fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n) = (s.at, s.bars);
    b.put("chords", p.kit.chords, a, n);
    b.hold("chords", "fx.filter.cutoff", a, LOOP_OPEN);
    b.put("gtr", gtr_pattern(p), a, n);
    b.hold("gtr", "fx.filter.cutoff", a, LOOP_OPEN);
    if climax != Some(a) {
        b.hold("pad", "filter.cutoff", a, 2400.0);
    }
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == Part::Drop)
        .is_some_and(|x| x.at == a);
    let step = if last { 4 } else { 8 };
    let mut bar = a + step - 1;
    while bar < s.end() {
        b.put("arp", p.kit.arp, bar, 1);
        bar += step;
    }
}

/// オクターブ上の重ね (`lead2`) の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/nu-disco.md 18 章)
const LEAD2S: &[crate::compose::sound::Alt] = &[
    (Preset::DiscoKeys, 0.6, 0.1, |s| {
        (s.decay, s.sustain) = (0.6, 0.0);
    }),
    (Preset::DiscoClav, 0.4, 0.091, |s| {
        s.voices = 4;
    }),
];

/// ニューディスコの音程のあるパートのトラック
pub fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "nudisco-sound");
    let lo = p.lead_oct;
    let beat_ms = 60_000.0 / crate::compose::SOUND_BPM as f32;
    let lp = || crate::compose::filter(FilterMode::Lp, LOOP_OPEN);

    // ベース: オクターブを跳ねるファンクのベース。キックでうねらせる (ディスコ・ハウスのポンプ)
    let cut = (420.0 + 100.0 * rng.f()).round() as f32;
    b.track(
        "bass",
        synth(Preset::DiscoBass, |s| s.filter.cutoff = cut),
        0.36,
        0.0,
        vec![
            fx!(Eq {
                hp: 35.0,
                mid: -2.0,
                mid_freq: 300.0
            }),
            sidechain(7.0, 6.0, 1.0, (0.3 * beat_ms).round()),
        ],
        (Follow::Root, -2),
    );

    // パッド: ストリングスの白玉。キックで深めにうねらせる
    b.track(
        "pad",
        synth(Preset::DiscoStrings, |_| {}),
        0.12,
        0.0,
        vec![
            fx!(Eq {
                hp: 220.0,
                low: -2.0,
                low_freq: 300.0
            }),
            fx!(Reverb {
                size: 0.7,
                mix: 0.22,
                predelay: 25.0,
                lowcut: 300.0,
                highcut: 7000.0
            }),
            duck("kick", 0.5, 0.9),
            fx!(Width { amount: 1.3 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ブレイク・落ちサビ): 同じストリングスを 1 オクターブ上で薄く (リバーブは足さない)
    b.track(
        "pad2",
        synth(Preset::DiscoStrings, |s| s.filter.cutoff = 4000.0),
        0.05,
        0.1,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -3.0,
                high_freq: 7000.0
            }),
            duck("kick", 0.3, 0.9),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::ChordNear, 1),
    );

    // 鍵盤の刻み: クラビ風。ローパス (ループの開閉) → フェイザー (フレンチ・タッチ) → サイドチェイン → 薄いディレイ
    // (またはフレンチタッチの saw のスタブ。候補の乱数は役割ごとの専用の系列)
    let (stab_p, stab_g) = *Rng::new(p.seed, "preset:nudisco:chords").pick(&[
        (Preset::DiscoClav, 1.0),
        (Preset::DiscoClav, 1.0),
        (Preset::DiscoSynthStab, SYNTH_STAB_GAIN),
    ]);
    b.track(
        "chords",
        synth(stab_p, |_| {}),
        0.13 * stab_g,
        -0.15,
        vec![
            lp(),
            fx!(Eq {
                hp: 200.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            fx!(Phaser {
                freq: 800.0,
                depth: 0.4,
                feedback: 0.3,
                sync: 8.0,
                mix: 0.25
            }),
            sidechain(6.0, 4.0, 2.0, 150.0),
            delay(0.75, 0.25, 0.15, 400.0),
        ],
        (Follow::ChordNear, 0),
    );

    // ギターのカッティング: 撥弦のプラックをワウ (バンドパスの LFO) に通し、ローパス (ループの開閉) と 8 分のディレイ
    b.track(
        "gtr",
        synth(Preset::DiscoGtr, |_| {}),
        0.12,
        0.0,
        vec![
            lp(),
            fx!(Eq {
                hp: 300.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            delay(0.5, 0.2, 0.12, 500.0),
        ],
        (Follow::ChordNear, 1),
    );

    // ストリングスの駆け上がり (ビルドの終わり・ドロップの 8 小節目): 立ち上がりの速いストリングス
    b.track(
        "arp",
        synth(Preset::DiscoStrings, |s| {
            (s.attack, s.release) = (0.01, 0.25);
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

    // ドロップのリフ (`stab_loop`、[`drop_riff`]): ストリングスを短いスタッカートにして、2 小節の型をオクターブで跳ねて繰り返す
    // (ディスコのストリングスのリフ)。ストリングスのヒット (`orch`) と同じ音色の作り
    b.track(
        "stab_loop",
        synth(Preset::DiscoStrings, |s| {
            (s.attack, s.decay, s.sustain, s.release) = (0.005, 0.18, 0.0, 0.12);
        }),
        0.2,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(3.0, 4.0, 2.0, 120.0),
            delay(0.75, 0.25, 0.15, 400.0),
            fx!(Width { amount: 1.4 }),
        ],
        (Follow::None, lo),
    );

    // リード: ボーカルチョップ風 (バンドパスのワウ)。ディスコはドライなので小さいルームと 8 分 / 付点 8 分のディレイ
    let dly = *rng.pick(&[0.5, 0.75, 0.75]);
    b.track(
        "lead",
        synth(Preset::DiscoVox, |_| {}),
        0.26,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 4000.0,
                lp: 5000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dly, 0.3, 0.18, 400.0),
            fx!(Reverb {
                size: 0.55,
                mix: 0.15,
                predelay: 15.0,
                lowcut: 300.0,
                highcut: 7000.0
            }),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): エレピを薄く短く (リバーブ無し)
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

    // 鍵盤 (イントロの予告・ブレイクと落ちサビの主題): エレピ
    b.track(
        "keys",
        synth(Preset::DiscoKeys, |_| {}),
        0.28,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.2, 400.0),
            fx!(Reverb {
                size: 0.6,
                mix: 0.25,
                predelay: 20.0,
                lowcut: 250.0,
                highcut: 7000.0
            }),
        ],
        (Follow::None, lo),
    );

    // ビルド・ブリッジのロングトーン: ストリングスを柔らかく伸ばす (空間はディレイで)
    b.track(
        "vox",
        synth(Preset::DiscoStrings, |s| {
            (s.voices, s.attack, s.release) = (4, 0.3, 0.6);
            s.filter.cutoff = 2200.0;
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
            delay(0.75, 0.3, 0.2, 400.0),
        ],
        (Follow::None, lo),
    );
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // 鍵盤の刻み (follow: chord_near): 8 分裏のスカンク + 2 拍目の裏の 16 分 2 つ / 16 分のシンコペーション /
    // 9 度を積んだ押し (短 9 度になる小節は 4 和音の版 `nd9_push7`。deephouse::safe_ninths)
    (
        "nd_comp_off",
        ".:8 [1 3 5 7]:8 .:8 [1 3 5 7]:16 [1 3 5 7]:16 .:8 [1 3 5 7]:8 .:8 [1 3 5 7]:8",
    ),
    (
        "nd_comp_16",
        "[1 3 5 7]:16 . [1 3 5 7] . . . [1 3 5 7] . . [1 3 5 7] . . [1 3 5 7] . . .",
    ),
    (
        "nd9_push",
        "[1 2 3 5 7]:8. [1 2 3 5 7]:16 .:4 .:8 [1 2 3 5 7]:8 .:4",
    ),
    (
        "nd9_push7",
        "[1 3 5 7]:8. [1 3 5 7]:16 .:4 .:8 [1 3 5 7]:8 .:4",
    ),
    // ギターのカッティング: 16 分の刻み (弱いミュートと 8 分裏のアクセント) / 8 分裏の 16 分 2 つ (チキンスクラッチ)
    (
        "nd_gtr16",
        "[3 5 8]:16@45 [3 5 8]@45 [3 5 8]@110 [3 5 8]@45 [3 5 8]@45 [3 5 8]@45 [3 5 8]@110 [3 5 8]@60 \
         [3 5 8]@45 [3 5 8]@45 [3 5 8]@110 [3 5 8]@45 [3 5 8]@45 [3 5 8]@60 [3 5 8]@110 [3 5 8]@45",
    ),
    (
        "nd_gtr_skank",
        ".:8 [3 5 8]:16 [3 5 8]@60 .:8 [3 5 8]:16 [3 5 8]@60 .:8 [3 5 8]:16 [3 5 8]@60 .:8 [3 5 8]:16 [3 5 8]@60",
    ),
    // ストリングスの駆け上がり (小節の後半、構成音だけ。follow: chord → 単音なので chord_scale): 16 分 / 32 分。
    // 名前の fill_ は 4 小節の格子の検査で飾り扱い
    ("fill_nd_run", ".:2 1:16 3 5 8 10 12 15 17"),
    ("fill_nd_run32", ".:2. 1:32 3 5 8 10 12 15 17"),
    // パーカッション: コンガ (16 分のシンコペーション) / タンバリン (16 分の裏、2・4 拍を強く)
    ("perc_disco", ".:16 . x x@80 . . x . . x . x@80 . . x ."),
    (
        "perc_disco2",
        ".:16 . x@70 x . . x@70 x@90 . . x@70 x . . x@70 x@90",
    ),
];

/// リフの出だしの度数の重み ([`turn_riff`]。型の中の度数だけ。配分は推測)
const RIFF_START: &[(i32, f64)] = &[(1, 0.3), (5, 0.3), (8, 0.4)];

/// ドロップのリフの型 (2 小節、16 分 32 個。度数は主音から 1・5・8 だけ: 7 度の和音が 1 小節ずつ動いても半音でぶつからない。
/// 低い主音と上のオクターブを跳ねるディスコのリフ。2 小節に 5〜7 音、16 分の短い音)
const RIFF: &[(&str, &str)] = &[
    // 8 分の裏でオクターブを跳ねる / 2 小節目の最後は 5 度
    (
        "nd_riff_oct",
        ".:16 . 8 . . . 8 . 1 . . . 8 . . . . . 8 . . . 8 . 1 . . . . . 5 .",
    ),
    // 3+3+2 の食い (1 拍目・2 拍目の 4 つ目・3 拍目の 3 つ目) とオクターブの答え
    (
        "nd_riff_332",
        "1:16 . . 8 . . 8 . . . . . . . . . 1 . . 8 . . 8 . . . 5 . 8 . . .",
    ),
    // 呼びかけ (1 小節目の前半の 16 分 3 打) と答え (2 小節目の後半)
    (
        "nd_riff_call",
        "8:16 . 8 . 8 . . . . . . . . . . . . . . . . . . . 5 . 8 . 1 . . .",
    ),
];

/// ドロップのリフ (`Hooks::mixed`): ドロップの全小節に、曲ごとに 1 つ選んだ 2 小節の型 ([`RIFF`]) を主音から繰り返す (トラック
/// `stab_loop`。共通の旋律の検査の対象外)。最後のドロップ (と、そこへ続くダブルドロップ) 以外では、ボーカルチョップ風の主題
/// (`lead` と音色の重ね `lead_*`) を前半 8 小節から外して後半 8 小節で足し、オクターブ上の `lead2` も外す (ドロップの頭はリフとギター・鍵盤の刻み・
/// ストリングスのループ。主題が頭から鳴るのは最後のドロップ)。tech-house の `drop_hook` と同じ形。docs/genres/nu-disco.md 10 章
fn drop_riff(b: &mut Builder, p: &Plan) {
    let (name, text) = *Rng::new(p.seed, "nudisco-riff").pick(RIFF);
    let (name, text) = &turn_riff(p, name, text, RIFF_START);
    let riff = b.notes(name, text);
    let drops: Vec<&Sec> = p.secs.iter().filter(|s| s.part == Part::Drop).collect();
    // (雛形の行ごと: 32 小節の行は 16 + 16 を 1 つの山として、行の頭 8 小節)
    let bare = crate::compose::form::bare_rows(p);
    for t in b.tracks.iter_mut().filter(|t| t.name.starts_with("lead")) {
        // 主題とその音色の重ね (`lead_dbl`・`lead_pluck` など。共通の編曲が主題と同じ位置に写す) は後半から、オクターブ上は外す
        let half = t.name != "lead2";
        t.clips.retain(|c| {
            c.param.is_some()
                || !bare
                    .iter()
                    .any(|&(a, e)| (a..if half { e.min(a + 8) } else { e }).contains(&c.at.bar))
        });
    }
    for s in drops {
        b.place(
            "stab_loop",
            Placement {
                clip: riff.clone(),
                at: Pos::bar(s.at),
                loops: s.bars / 2,
                transpose: 0,
                octave: p.lead_oct,
                follow: Follow::None,
                param: None,
                ahead: 0.0,
            },
        );
    }
}

/// 9 度の押しのスタブを、ぶつかる小節だけ 7 度に替える (ディープハウスと同じ。`Hooks::arranged`)
fn arranged(b: &mut Builder, p: &Plan) {
    crate::compose::parts::deephouse::safe_ninths(b, p, "nd9_");
}

/// ビルドの最後の小節の後半でストリングスが駆け上がってドロップへ (`Hooks::build`)
fn build(b: &mut Builder, p: &Plan, s: &Sec) {
    b.put("arp", p.kit.arp, s.end() - 1, 1);
}

/// 譜面にした後 (`Hooks::finish`): 変わり目の合いの手の一部を 16 分の歯抜けで刻む (docs/sound_design.md「合いの手の刻み」)。
/// ブレイクの主題をエレピが弾く曲の 5 割 (推測) は、そこを物理モデルのピアノで弾く (docs/genres/nu-disco.md 19 章)。
/// 大きさはエレピと揃っていた (倍率 1)
fn finish(s: &mut crate::score::Draft, p: &Plan) {
    crate::compose::parts::piano::move_breaks(s, p, 0.5, 1.0);
    crate::compose::parts::orch_chop::vary(s, p, ORCH_CHOP);
    crate::compose::parts::orch_chop::choke(s);
}

/// 変わり目の合いの手のうち、刻めるもの (`parts::orch_chop`) を刻む割合
const ORCH_CHOP: f64 = 0.5;

/// 合いの手の音 (`Hooks::orch`)
fn orch(b: &mut Builder) {
    // ニューディスコ: ストリングスのヒット (ディスコの定番のスタブ)。パッドと同じストリングスマシンを立ち上がり 5 ms・
    // 減衰 0.15 秒・サステイン 0 の短いスタッカートにし、1 オクターブ下の根音の濁りはハイパスで抜く。1 発の RMS は
    // ユーロビートのオケヒと揃える (0.12 では 6 dB 小さく、合いの手の小節の帯域がほぼ増えなかった)
    b.track(
        "orch",
        synth(Preset::DiscoStrings, |s| {
            (s.attack, s.decay, s.sustain, s.release) = (0.005, 0.15, 0.0, 0.12);
        }),
        0.22,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(3.0, 4.0, 2.0, 100.0),
            tail(0.75, 0.15),
        ],
        (Follow::Chord, 0),
    );
}

/// ニューディスコ: ガイドトーン (コード進行をなぞる歌メロ風) とペンタトニック
const DISCO_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Chord, 0.3),
    (crate::compose::melody::Motion::Guide, 0.3),
    (crate::compose::melody::Motion::Penta, 0.2),
    (crate::compose::melody::Motion::Tension, 0.2),
];

/// ステップ型 LFO (docs/preset_plan.md 5.6): 曲の 4 割で、ドロップと後半のビルドにクラビ / スタブのカットオフ + drive
const STEP: crate::compose::sound::step::StepDef = crate::compose::sound::step::StepDef {
    share: 0.4,
    parts: &[crate::compose::sound::step::StepPart {
        track: "chords",
        rate: 0.25,
        cutoff: 1.0,
        reso: 0.1,
        amp: 0.0,
        drive: 0.3,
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

/// リード・和音を引いた、ドラムとベース (ドラム & ベース・ブレイク)。ギターのカッティング (`gtr`) も和音の役で抜ける (`Role::of`)
const DRUMS_BASS: &[crate::compose::form::Role] = &[Kick, Bass, Hat, Clap, Fx];

/// アウトロ: リードを引く。和音 (パッド・鍵盤) は共通のアウトロの閉じていくフィルタで引いていく (全部抜くと曲の左右の広がりが
/// stereo_width_and_mono の基準 −10.5 dB を下回った: −10.7)
const OUTRO: &[crate::compose::form::Role] = &[Kick, Bass, Hat, Clap, Chords, Fx];

/// 構成の雛形 (構成の回答 1 回目「5. Nu-Disco」の型 1 (約 70 %) と 2 回目の型 2 (約 30 %))。型 1 の「8 または 16」「16 または 32」は
/// 割合が無いので 5 割ずつ (憶測)。32 小節のコーラス・テーマは 16 + 16。各セクションの中身は以前の実装のまま
/// (ヴァースの鍵盤・ギターのフィルタを開く、ドロップのリフ・ストリングスの駆け上がり)
const FORMS: &[FormTemplate] = &[
    // 型 1: ソング風グルーヴ型 (約 70 %)
    FormTemplate {
        weight: 0.7,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "グルーヴ・イントロ",
                bars: &[(8, 0.5), (16, 0.5)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ヴァース (A セクション)",
                bars: &[(16, 1.0)],
                energy: (3, 3),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "コーラス (メイン・フック)",
                bars: &[(16, 0.5), (32, 0.5)],
                energy: (5, 5),
                ..S
            },
            // キック抜き。一時転調の候補 (少しコード進行を変える)
            FormSec {
                part: Part::Break,
                name: "ブレイク / ブリッジ",
                bars: &[(8, 0.5), (16, 0.5)],
                energy: (2, 3),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ヴァース B",
                bars: &[(8, 0.5), (16, 0.5)],
                energy: (3, 4),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "コーラス 2 (クライマックス)",
                bars: &[(32, 1.0)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(8, 0.5), (16, 0.5)],
                energy: (2, 2),
                plays: Some(OUTRO),
                ..S
            },
        ],
    },
    // 型 2: インスト・ディスコ型 (約 30 %)
    FormTemplate {
        weight: 0.3,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "グルーヴ・イントロ",
                bars: &[(16, 0.6), (8, 0.4)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ベース・グルーヴ A",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (3, 3),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・テーマ A",
                bars: &[(32, 0.6), (16, 0.4)],
                energy: (4, 5),
                ..S
            },
            // 和音・主旋律を抜き、ドラムとベースのソロ風に
            FormSec {
                part: Part::Verse,
                name: "ドラム & ベース・ブレイク",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (3, 3),
                plays: Some(DRUMS_BASS),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・テーマ B (全開)",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 2),
                plays: Some(OUTRO),
                ..S
            },
        ],
    },
];
