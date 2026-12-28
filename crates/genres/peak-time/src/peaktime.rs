//! ジャンル techno の値 (登録簿の項目。docs/plugins.md 3.4)
//!
//! テクノの音色とメロディの語法 (docs/genres.md「テクノ」、docs/sound_design.md「テクノ」)。
//!
//! ジャンル間で音源を共有しない方針なので、音程のあるパート (ベース・ランブル・ドローン・スタブ・アルペジオ・
//! リード・鍵盤・ロングトーン) はここで全部作る。ドラム・変わり目の FX は sound.rs の共通の作り方にキット
//! `techno` を当てる。新しいジャンルを足すときも、このファイルと同じ形 (`tracks` と `Style`) にすると、
//! sound.rs の各関数に腕を足さずに済む。

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KEEP, KickTune, Lift, Mo,
    Motion, OFF2, OutroKind, Perc, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex, TransitionDef,
    Valley, VaryDef, lead_layers,
};
use crate::compose::Part;
use crate::compose::backing::turn_riff;
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::parts::peaktime::level_rumble;
use crate::compose::sound::{
    FM_PLUCK_GAIN, PERC_STAB_GAIN, PSY_ACID_GAIN, PULSE_DRONE_GAIN, delay, duck, fx, sidechain,
    synth,
};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Draft, Follow, Instrument, Placement, Pos};
use crate::synth::{DrumKind, DrumKit, Preset};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("peak-time"),
    label: "Peak Time Techno",
    blurb: "硬く暗い、フロア向けのテクノ (128〜135 BPM)\n・重いキックと低いランブル\n・ドロップは 16 分で転がる 1〜2 小節のリフと短いスタブの反復\n・長い旋律は 3 曲に 1 曲ほど。リフのフィルタ・歪み・残響の変化で押す",
    aliases: &["peaktime"],
    genre: Some(Genre::PeakTime),
    group: super::Group::Techno,
    seed_salt: 6,
    // ユーザーの仕様で 128〜135 (中心 130〜132。124〜127 はテックハウス・メロディックハウスの域。docs/genres/peak-time.md 2 章)
    bpm: (128.0, 135.0),
    family: Family::Dance,
    // 短調系が基本 (docs/genres.md「テクノ」)。フリギアは暗すぎるので 1 割、ミクソリディアで少し明るい曲も
    scales: &[
        (Scale::Minor, 0.5),
        (Scale::Dorian, 0.3),
        (Scale::Phrygian, 0.1),
        (Scale::Mixolydian, 0.1),
    ],
    // 長調系はミクソリディアと長調まで (リディアの浮遊感は合わない)
    mood_scales: &[Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.21,
    themes: &[],
    feel_energy: 0.0,
    theme: crate::compose::melody::ThemeDef {
        style: &TECHNO,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.7,
        },
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Progressive,
        // DJ 向けにイントロを長めに (16 小節が多い)
        intro: (0.1, 0.4, 0.5),
        gap: 0.2,
        gap_fills: &[
            (GapFill::Kick, 0.3),
            (GapFill::Snare, 0.3),
            (GapFill::Swell, 0.4),
        ],
        long_swell: false,
        // 漸進型: 山 2〜3 つ。谷はキックを残すヴァースが主 (8 小節のブレイクは短く)、ビルドは最後の山の前だけ (長め)
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.45),
                (Arc::Three, 0.25),
                (Arc::Rising, 0.15),
                (Arc::Epic, 0.15),
            ],
            verse16: 0.7,
            build16: 0.5,
            fake: 0.0,
            double: 0.3,
            tail_verse: 0.15,
            outro16: 0.6,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            valleys: &[
                (Valley::Groove16, 0.45),
                (Valley::Br8, 0.3),
                (Valley::Groove8, 0.25),
            ],
        }),
        // テクノ・サイケデリックトランス: フィルタを開いていく入りとドラムから積む入りが多い (レイヤーの出入りとフィルタで展開する)
        intros: &[
            (IntroKind::Standard, 0.2),
            (IntroKind::DrumsFirst, 0.35),
            (IntroKind::FilterOpen, 0.35),
            (IntroKind::Teaser, 0.1),
        ],
        outros: &[
            (OutroKind::Strip, 0.25),
            (OutroKind::FilterClose, 0.3),
            (OutroKind::BeatOnly, 0.3),
            (OutroKind::Motif, 0.15),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // テクノ: 裏打ち・ローリング (16 分の裏)、時々アシッド
        bass: &[
            "bass_off",
            "bass_techno",
            "bass_techno",
            "bass_roll",
            "bass_acid",
            "bass_acid",
            "bass_off16",
        ],
        sparse: &["bass_techno", "bass_off", "bass_off16"],
        dense: ("bass_techno", "bass_acid"),
        // テクノはベースの動きを少なく (反復が主体)
        fill: 0.3,
        // テクノ・サイケデリックトランスは 4 つ打ちを崩さない (リズムの変化は控えめ)
        accent_scale: 0.5,
        // 区切りのフィル: 16 分のスネア [F1] とキック抜き [F2]。軽い型は推測 (docs/structure.md 3.16)
        fills: &[
            ("fill", 0.4),
            ("fill_cut", 0.6),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("stop", 0.5), ("332", 0.3), ("8th", 0.2)],
        drums: Some([HAT16, HAT8, CLAP, OFF2, KEEP]),
        setup_bass: "bass_off",
        chords: &["tstab_dub", "tstab_off", "tstab_332"],
        arp: &["arp_pedal", "arp_techno", "arp_oct"],
        perc: &["perc_techno", "ride_eighths", "perc_psy"],
        // 16 分の裏のローリング (4 分間隔にならない)
        intro_bass: &[("bass_off", 0.4), ("bass_off16", 0.3), ("bass_techno", 0.3)],
    },
    harmony: HarmonyDef {
        // テクノ・サイケデリックトランスは各和音 2 小節以上の停滞が型なので変えない
        hook_shapes: &[],
        // テクノはサビの素材に彩りを入れない (plan の n_hook が 0)。ビルドの素材 (rising でしか使わない) 用
        colors: &[("dorian IV", 0.5), ("borrowed iv", 0.5)],
        // テクノはスタブ・アルペジオをスケール内の音だけにするので減和音を入れない
        dim: 0.0,
        sus: 0.35,
        // テクノ: ドロップの頭まで和音を動かさない (ペダル・1 和音) か、ドロップのループを引き継ぐ
        builds: &[
            // 属音のペダル (dominant pedal) は短調で長三和音の V になりスケール外の音が出るので使わない
            ("tonic pedal", 0.26),
            ("hold", 0.24),
            ("drop loop", 0.2),
            ("subdominant hold", 0.15),
            ("short loop", 0.15),
        ],
        inversion: None,
        // 借用和音を入れない (和音の停滞と、シーケンスをスケール内の音だけにする)
        hook_colors: 0.0,
        // 転調しない (同じキーの反復とフィルタの開閉で展開する)
        lift: Lift::Never,
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: true,
        iv_over_v: false,
        build_no_dim: false,
        sus_seven: false,
    },
    progs: ProgDef {
        minor: &[
            ("1 | 1 | 6 | 6", "1 | 1 | 4 | 4"),
            ("1 | 1 | 7 | 7", "1 | 1 | 7 | 7"),
            ("1 | 1 | 1 | 1", "6 | 6 | 7 | 7"),
            ("1 | 1 | 4 | 4", "1 | 1 | 4 | 4"),
            ("1 | 1 | 6 | 6", "7 | 7 | 1 | 1"),
        ],
        major: &[
            ("1 | 1 | 4 | 4", "1 | 1 | 4 | 4"),
            ("1 | 1 | 7 | 7", "1 | 1 | 4 | 4"),
            ("1 | 1 | 6 | 6", "4 | 4 | 1 | 1"),
        ],
        // テクノ: 1〜2 和音の停滞 (各和音 2 小節以上)。頭は主和音、答えの最後はドロップの頭 (主和音) へ自然に入る和音
        phrygian: Some(&[
            ("1 | 1 | 2 | 2", "1 | 1 | 2 | 1"),
            ("1 | 1 | 1 | 1", "2 | 2 | 1 | 1"),
            ("1 | 1 | 7 | 7", "1 | 1 | 2 | 2"),
        ]),
        // ミクソリディアも長調系の表
        mixolydian: Some(&[
            ("1 | 1 | 4 | 4", "1 | 1 | 4 | 4"),
            ("1 | 1 | 7 | 7", "1 | 1 | 4 | 4"),
            ("1 | 1 | 6 | 6", "4 | 4 | 1 | 1"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Techno,
        // 定番 (techno) のほかは、今あるキットの一部の部品に替える (docs/genres/peak-time.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::House, 0.79)),
                    None,
                    Some((DrumKit::House, 0.94)),
                    Some((DrumKit::House, 0.9)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    None,
                    Some((DrumKit::Tr808, 1.07)),
                    Some((DrumKit::Tr808, 1.08)),
                ],
            ),
        ],
        // テクノも主音に合わせる (ランブルが同じ高さで鳴る)
        kick_tune: KickTune::Root(31.35),
        chimes: (8, 14.0, -9.0, 1.0, 0.35),
        // 8 分のライド / 低いリム / 短い低いタム
        percs: [
            Perc {
                kind: DrumKind::Ride,
                kit: true,
                decay: Some(0.7),
                tone: Some(0.45),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-4.0),
                tone: Some(0.3),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-5.0),
                decay: Some(0.35),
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
            pad_textures: &[Tex::Clean, Tex::Warm, Tex::Dark],
            textures: &[Tex::Clean, Tex::Warm, Tex::Crush, Tex::Dark],
        },
        lead_layers: Some(&lead_layers::TECHNO),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.45,
            hat_vol: 0.23,
            hat_lp: 9000.0,
            ohat_vol: 0.25,
            notch: true,
        },
        swing: None,
        ghost: true,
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
        // 残響の共有 (docs/node_graph.md 段 7)。部屋の返りと送りの倍率は、残響の比を前のトラックごとのリバーブに揃えた値
        // 主役のリフ・ダブのスタブ・ベースのエコーはフレーズの一部なので自前
        // パッドのホールも自前 (後ろのダッキングで残響ごと拍で沈む。共有すると返りが沈まない)
        share: Some(&crate::compose::sound::space::ShareDef {
            ret: (0.58, 0.7),
            scale: &[("lead", 0.85, 1.0)],
            own: &[
                ("pad", "reverb"),
                ("stab_loop", "delay"),
                ("chords", "delay"),
                ("bass", "delay"),
            ],
            ..crate::compose::sound::space::ShareDef::STD
        }),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: false,
        build_arp: true,
        fall: false,
        bridge_arp: false,
        break_hat: true,
        build_lead: false,
        verse_tease: Tease::None,
        climax_shaker: true,
        intro_backbeat: true,
        lead_loops: true,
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
        rework: None,
        arranged: Some(arranged),
        mixed: Some(mixed),
        finish: Some(finish),
        verse: Some(verse),
        drop: Some(drop),
        build: Some(build),
        // 合成の音だけ (楽器系は足さない)
        instruments: None,
        orch: None,
    },
    backing: Some(&super::BackingDef {
        verse: &[
            ((super::SAME, super::Block), 0.5),
            (("tech_one", super::Block), 0.5),
        ],
        drop: &[
            ((super::SAME, super::Block), 0.6),
            (("call2", super::Block), 0.4),
        ],
        kime: 0.1,
        arp: &[
            (("pedal", 16), 0.3),
            (("oct", 16), 0.2),
            (("three", 16), 0.3),
            (("random", 16), 0.2),
        ],
        ..super::BackingDef::DEFAULT
    }),
    space: Some(&SPACE),
    // 構成は表の雛形 (構成の回答 2 回目「4. Peak Time Techno」。docs/genres/peak-time.md 3 章)。ドロップ前の無音は 1 小節まで
    // (表では 1 拍〜1 小節を無音か残響だけにして、そこへ大きなキックを戻す。ユーザーの決定 2)
    form_templates: FORMS,
    silence_max: 4,
    ..GenreDef::DEFAULT
};

/// 短いモチーフの反復 (スタブのリズム・2 小節のリフ)。音数は少なく、同音とペダルが多い
pub static TECHNO: Style = Style {
    cells: &[
        "x-x-....x-x-....",
        "x-x-......x-x-..",
        "..x-.x-...x-.x-.",
        "..x-.x-.x-......",
        "....x-x-....x-x-",
        "....x-x-x-......",
        "x-xx-...x-xx-...",
    ],
    tails: &["x-x-....x-------", "..x-.x-.x-------", "....x-x-x-------"],
    ends: &[],
    notes: (2, 5),
    strong: &[0, 8],
    max_leap: 4,
    lo: -2,
    hi: 5,
    p_app: 0.0,
    p_skip: 0.2,
    p_repeat: 0.12,
    max_run: 2,
    mutate: 0.55,
    bars: 2,
    // 弱起はセクションの頭だけ (pickup_mid 0)
    pickup: 0.3,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.0,
    contours: &[Contour::Wave, Contour::Wave, Contour::Arch],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Fake, Hook],
        &[Same, Hook, Hook, Tail],
        &[Same, Hook, Hook, Hook, Fake, Hook, Hook, Tail],
    ],
    figures: &[
        (Figure::Pedal, 0.1),
        (Figure::Repeat, 0.05),
        (Figure::Line, 0.6),
        (Figure::Arp, 0.25),
    ],
    p_oct: 0.1,
    leap_long: 0.0,
    step: 0.5,
    motions: TECHNO_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

/// ビルドなどのロングトーン (`vox`) の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/peak-time.md「vox と lead2」)
const VOXES: &[crate::compose::sound::Alt] = &[
    (Preset::TechnoVox, 0.5, 0.13, |_| {}),
    (Preset::StringPad, 0.27, 0.171, |s| {
        (s.voices, s.attack, s.release) = (4, 0.15, 0.5);
        s.filter.cutoff = 1700.0;
    }),
    (Preset::ChoirPad, 0.23, 0.145, |s| {
        (s.voices, s.attack, s.release) = (4, 0.15, 0.5);
        (s.filter.cutoff, s.osc2_level) = (750.0, 0.15);
    }),
];

/// オクターブ上の重ね (`lead2`) の候補 (並びは [`VOXES`] と同じ)
const LEAD2S: &[crate::compose::sound::Alt] = &[
    (Preset::TechnoPluck, 0.6, 0.1, |s| {
        s.filter.cutoff = 2400.0;
        s.decay = 0.25;
    }),
    (Preset::TechnoFmPluck, 0.4, 0.1, |s| {
        s.filter.cutoff = 2400.0;
        s.decay = 0.25;
    }),
];

/// テクノの音程のあるパートのトラック。`kick_tune` はキックの音程 (ランブルを同じ高さにする)、`ghost` はゴーストキックの有無
pub fn tracks(b: &mut Builder, p: &Plan, ghost: bool) {
    let kick_tune = kick_tune(p);
    let mut rng = Rng::new(p.seed, "techno-sound");
    let lo = p.lead_oct;
    let src = if ghost { "kick_sc" } else { "kick" };
    // ディレイ: 3/16 (0.75 拍) が基本、時々 8 分
    let dt = *rng.pick(&[0.75, 0.75, 0.5]);

    // ベース: アシッドのパターンなら 303 風、それ以外は saw + サブの短いベース。キックと重ならない裏の音なので浅めのサイドチェイン
    let acid = p.kit.bass == "bass_acid";
    let bass_cut = (220.0 + 80.0 * rng.f()).round() as f32;
    let (inst, vol, fx) = if acid {
        (
            synth(Preset::TechnoAcid, |s| {
                s.sub = 0.35;
                s.filter.cutoff = bass_cut + 60.0;
            }),
            0.22,
            vec![
                fx!(Drive {
                    amount: 2.5,
                    mix: 0.4
                }),
                fx!(Eq {
                    hp: 40.0,
                    mid: -3.0,
                    mid_freq: 300.0
                }),
                sidechain(9.0, 8.0, 1.0, 90.0),
                delay(0.75, 0.3, 0.1, 500.0),
            ],
        )
    } else {
        (
            synth(Preset::TechnoBass, |s| s.filter.cutoff = bass_cut),
            0.3,
            vec![
                fx!(Drive {
                    amount: 1.6,
                    mix: 0.25
                }),
                fx!(Eq {
                    hp: 38.0,
                    mid: -3.0,
                    mid_freq: 300.0
                }),
                sidechain(6.0, 8.0, 1.0, 90.0),
            ],
        )
    };
    let vol = if crate::compose::rhythm::legato(p.kit.bass) {
        vol * 0.8
    } else {
        vol
    };
    b.track("bass", inst, vol, 0.0, fx, (Follow::Root, -2));

    // ランブル: 減衰の長いキックをリバーブに通して残響だけ (dry 0) を低域で鳴らし、キックで深く下げて裏で膨らませる。
    // リバーブの幅 0 でモノラル (低域は中央)。曲の 3/4 で使う
    if rng.chance(0.75) {
        let size = ((0.82 + 0.1 * rng.f()) * 100.0).round() as f32 / 100.0;
        let lp = (110.0 + 50.0 * rng.f()).round() as f32;
        b.track(
            "rumble",
            Instrument::Drum(crate::synth::DrumParams {
                kind: DrumKind::Kick,
                kit: DrumKit::Techno,
                tune: kick_tune,
                decay: 2.5,
                tone: 0.0,
                ..Default::default()
            }),
            0.11,
            0.0,
            vec![
                fx!(Reverb {
                    size: size,
                    damp: 0.7,
                    mix: 1.0,
                    width: 0.0,
                    predelay: 10.0,
                    dry: 0.0
                }),
                fx!(Eq {
                    hp: 32.0,
                    lp: lp,
                    low: 2.0,
                    low_freq: 70.0
                }),
                duck("kick", 0.92, 0.45),
            ],
            (Follow::None, 0),
        );
    }

    // ドローン / パッド: 暗いローパスを 16 拍でゆっくり揺らし、キックで軽くポンピング。
    // 音色の候補は専用の乱数 (既存の乱数の並びは変えない)。倍率はソロの RMS を揃える音量
    let mut alt = Rng::new(p.seed, "preset:techno");
    let (drone_p, drone_g) = *alt.pick(&[
        (Preset::TechnoDrone, 1.0),
        (Preset::TechnoPulseDrone, PULSE_DRONE_GAIN),
    ]);
    let (arp_p, arp_g) = *alt.pick(&[
        (Preset::TechnoPluck, 1.0),
        (Preset::TechnoFmPluck, FM_PLUCK_GAIN),
        (Preset::PsyAcid, PSY_ACID_GAIN),
    ]);
    b.track(
        "pad",
        synth(drone_p, |s| {
            s.filter.lfo_period = *rng.pick(&[16.0, 16.0, 8.0]);
        }),
        0.1 * drone_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 180.0,
                low: -3.0,
                low_freq: 250.0,
                lp: 6000.0
            }),
            fx!(Reverb {
                size: 0.85,
                mix: 0.28,
                predelay: 30.0,
                lowcut: 200.0,
                highcut: 6000.0
            }),
            duck(src, 0.5, 0.9),
            fx!(Width { amount: 1.3 }),
        ],
        (Follow::ChordNear, 0),
    );

    // スタブ: 短いマイナーコードのヒットを 3/16 のディレイで飛ばす (帰還多め)。カットオフは曲ごとに
    let stab_cut = (750.0 + 450.0 * rng.f()).round() as f32;
    // (またはパーカッシブな FM のスタブ。候補の乱数は役割ごとの専用の系列。曲ごとのカットオフは techno_stab の 950 Hz 比で)
    let (stab_p, stab_g) = *Rng::new(p.seed, "preset:techno:chords").pick(&[
        (Preset::TechnoStab, 1.0),
        (Preset::TechnoStab, 1.0),
        (Preset::TechnoPercStab, PERC_STAB_GAIN),
    ]);
    b.track(
        "chords",
        synth(stab_p, |s| {
            s.filter.cutoff = (s.filter.cutoff * stab_cut / 950.0).round()
        }),
        0.13 * stab_g,
        -0.15,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            // リバーブは使わない (1 曲のリバーブの本数を抑える。空間はディレイで)
            delay(dt, 0.5, 0.28, 400.0),
        ],
        (Follow::Chord, 0),
    );

    // アルペジオ: プラック + ディレイ (セクションでフィルタを開く)
    b.track(
        "arp",
        synth(arp_p, |_| {}),
        0.12 * arp_g,
        0.0,
        vec![
            fx!(Eq { hp: 250.0 }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.35
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            delay(dt, 0.45, 0.25, 400.0),
        ],
        (Follow::Chord, 0),
    );

    // リード: 曲ごとにパルスのリード / アシッドのリフ / スタブの単音
    let presence = |hp: f32| {
        fx!(Eq {
            hp: hp,
            mid2: 2.0,
            mid2_freq: 3000.0
        })
    };
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.8,
            mix: mix,
            predelay: 20.0,
            lowcut: 250.0,
            highcut: 7000.0
        })
    };
    let (inst, vol, drive) = match rng.below(3) {
        0 => (synth(Preset::TechnoLead, |_| {}), 0.3, 0.0),
        1 => (
            synth(Preset::TechnoAcid, |s| {
                (s.voices, s.glide) = (2, 0.0);
                (s.filter.cutoff, s.filter.reso, s.filter.env) = (700.0, 0.6, 2.5);
                s.release = 0.1;
            }),
            0.26,
            2.0,
        ),
        _ => (
            synth(Preset::TechnoStab, |s| {
                s.voices = 2;
                (s.decay, s.sustain, s.release) = (0.3, 0.35, 0.15);
                s.filter.cutoff = 1500.0;
            }),
            0.3,
            0.0,
        ),
    };
    let themed = themed(p);
    let mut fx = vec![presence(220.0)];
    if drive > 0.0 {
        fx.push(fx!(Drive {
            amount: drive,
            mix: 0.35
        }));
    }
    // ドロップのリフ (`stab_loop`、[`mixed`]): 主題と同じ音色・歪みの 1〜2 小節の型。ディレイで飛ばす。tech-house・minimal-techno の
    // `stab_loop` と同じ。主題と重なる区間は音量ではなくカットオフを下げる ([`mixed`]) ので、音量は主題と同じ。
    // 主題の無い曲 ([`themed`]) はリフが主役: 歪み (無ければ足す) と、主題のリバーブ (1 曲 7 本までなので主題から移す) をリフに
    // 付け、ドロップごとに開いていく
    let mut riff_fx = fx.clone();
    if !themed && drive == 0.0 {
        riff_fx.push(fx!(Drive {
            amount: RIFF_DRIVE,
            mix: 0.35
        }));
    }
    riff_fx.extend([
        sidechain(3.0, 3.0, 5.0, 150.0),
        delay(dt, 0.35, 0.25, 400.0),
    ]);
    if !themed {
        riff_fx.push(hall(RIFF_HALL));
    }
    b.track(
        "stab_loop",
        inst.clone(),
        vol,
        0.0,
        riff_fx,
        (Follow::None, lo),
    );
    fx.extend([sidechain(3.0, 3.0, 5.0, 150.0), delay(dt, 0.35, 0.2, 400.0)]);
    if themed {
        fx.push(hall(0.16));
    }
    b.track("lead", inst, vol, 0.0, fx, (Follow::None, lo));

    // オクターブ上のレイヤー (最後のドロップ): 明るいプラックを薄く
    let (inst, vol) = crate::compose::sound::pick_alt(p, "lead2", LEAD2S);
    b.track(
        "lead2",
        inst,
        vol,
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

    // 鍵盤 (ブレイクの主題・予告)
    b.track(
        "keys",
        synth(Preset::TechnoKeys, |_| {}),
        0.3,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.4, 0.25, 400.0),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ビルドのロングトーン
    let (inst, vol) = crate::compose::sound::pick_alt(p, "vox", VOXES);
    b.track(
        "vox",
        inst,
        vol,
        0.0,
        vec![
            presence(250.0),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
            fx!(Reverb {
                size: 0.7,
                damp: 0.3,
                mix: 0.2,
                predelay: 10.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, lo),
    );
}

/// テクノのキック (とランブル) の音程: キットのキックの終点 50 Hz から主音の音名へ最短で (±6 半音)
fn kick_tune(p: &Plan) -> f32 {
    ((p.root as f32 - 31.35 + 6.0).rem_euclid(12.0) - 6.0).round()
}

/// ランブルの大きさを揃える (`Hooks::finish`)。主題の無い曲 ([`themed`]) は、ドロップの中 (最後の小節を除く) の sus を三和音に戻す
/// (sus は主題の頂点に合わせて置いたもの。主題を外すと頂点の無い所に残る)
fn finish(s: &mut Draft, p: &Plan) {
    use crate::score::Quality as Q;
    if !themed(p) {
        let inside: Vec<u32> = p
            .secs
            .iter()
            .filter(|x| x.part == Part::Drop)
            .flat_map(|x| x.at..x.end() - 1)
            .collect();
        for prog in &mut s.chords {
            for (i, bar) in prog.prog.0.iter_mut().enumerate() {
                if inside.contains(&(prog.at + i as u32)) {
                    for c in bar {
                        if matches!(c.quality, Some(Q::Sus2 | Q::Sus4 | Q::Dom7Sus4)) {
                            c.quality = None;
                        }
                    }
                }
            }
        }
    }
    level_rumble(s);
}

/// テクノ: ドローンのフィルタを開きながら、後半からスタブを足す (レイヤーの出入りとフィルタで展開) (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    let half = n / 2;
    let pad = "pad";
    b.put("pad", pad, a, n);
    b.sweep("pad", "filter.cutoff", a, n, 500.0, 2200.0);
    b.put("chords", k.chords, a + half, n - half);
    b.sweep("chords", "filter.cutoff", a + half, n - half, 500.0, 1300.0);
}

/// テクノ: スタブは頭から。アルペジオは後半から (最後のドロップは頭から)、フィルタを開いていく。
/// アシッドのベースはドロップの間に少しずつ開く (`Hooks::drop`)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, cb: Option<u32>) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    let half = n / 2;
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == super::Part::Drop)
        .is_some_and(|x| x.at == a);
    b.put("chords", k.chords, a, n);
    b.hold("chords", "filter.cutoff", a, 1600.0);
    let ca = if last {
        a
    } else if bare_drops(p).iter().any(|x| x.0 == a) {
        a + half
    } else {
        cb.map_or(a + half, |c| c.min(a + half))
    };
    b.put("arp", k.arp, ca, e - ca);
    b.sweep("arp", "filter.cutoff", ca, e - ca, 1200.0, 4500.0);
    if k.bass == "bass_acid" {
        b.sweep("bass", "filter.cutoff", a, n, 300.0, 1100.0);
        if e <= p.bars {
            b.hold("bass", "filter.cutoff", e, 300.0);
        }
    }
}

/// 主題を前半から外すドロップ (始まり, 終わり): 最後でなく、すぐ後にドロップが続かないもの (ダブルドロップの前を
/// 外すと続けて作った主題の頭が浮く)。detroit-techno・minimal-techno と同じ規則
fn bare_drops(p: &Plan) -> Vec<(u32, u32)> {
    let drops: Vec<&Sec> = p.secs.iter().filter(|s| s.part == Part::Drop).collect();
    drops
        .windows(2)
        .filter(|w| w[0].end() != w[1].at)
        .map(|w| (w[0].at, w[0].end()))
        .collect()
}

/// リフの出だしの度数の重み ([`turn_riff`]。型の中の度数だけ。配分は推測)
const RIFF_START: &[(i32, f64)] = &[(1, 0.4), (3, 0.2), (5, 0.2), (7, 0.1), (8, 0.2)];

/// ドロップのリフの型 (16 分の格子。度数は主音から 1・2・3・5・7・8 (スケールの度数。2 はフリギアで♭2、ほかは全音上。3 は短調系で
/// 短 3 度)。キックの拍を避けて 16 分の裏を転がす。1 小節に 5〜8 音、音程は 2〜3 種。1 小節の型と 2 小節の型 (2 小節目の終わりだけ
/// 変える)。王道の往復「主音と半音 / 全音上」「5 度と短 7 度」はユーザーの仕様 (docs/genres/peak-time.md 2 章)
const RIFF: &[(&str, &str, u32)] = &[
    // 主音と 2 度上の往復 (フリギアなら半音上)
    ("pt_riff_step", ".:16 . 1 2 . . 1 2 . . 1 2 . . 2 1", 1),
    // 5 度と短 7 度の往復の 2 小節。2 小節目の最後を主音・オクターブに
    (
        "pt_riff_57",
        ".:16 . 5 7 . . 5 7 . . 5 7 . . 5 . . . 5 7 . . 5 7 . . 5 7 . 1 . 8",
        2,
    ),
    // 主音・短 3 度・5 度の転がり
    ("pt_riff_m3", ".:16 . 1 1 . . 3 1 . . 1 5 . . 3 1", 1),
    // 各拍の 3・4 つ目の 16 分 (ローリング)
    ("pt_riff_roll", ".:16 . 1 1 . . 1 8 . . 1 1 . . 5 1", 1),
    // 16 分の裏を全部 (ギャロップ)
    ("pt_riff_gallop", ".:16 1 . 1 . 1 . 8 . 1 . 1 . 5 . 7", 1),
    // 3+3+... の食いの 2 小節。2 小節目の最後を 7・5 度に
    (
        "pt_riff_33",
        ".:16 . 1 . . 1 . . 1 . . 1 . 8 . . . . 1 . . 1 . . 1 . . 1 . 7 . 5",
        2,
    ),
    // 主音とオクターブを跳ねる 2 小節。2 小節目の最後を 5・7 度に
    (
        "pt_riff_oct",
        ".:16 1 8 . . 1 8 . . 1 8 . . 1 8 . . 1 8 . . 1 8 . . 1 8 . . 5 7 .",
        2,
    ),
];

/// 長い旋律 (主題) がドロップに出る曲の割合 (ユーザーの仕様で全曲の 3〜4 割。0.35 は憶測)
const THEME_SHARE: f64 = 0.35;
/// 主題の無い曲のリフの歪み (元の音色に歪みが無いとき) とリバーブの返しの元の値 (憶測)
const RIFF_DRIVE: f32 = 1.0;
const RIFF_HALL: f32 = 0.08;

/// 主題 (長い旋律) がドロップに出る曲か (専用の乱数 `peak-time-theme`)。出ない曲は短いリフの反復と音色の変化で押す
/// (docs/genres/peak-time.md 2 章)。共通の旋律・山の検査は、主題の無い曲ではリフ (`stab_loop`) を主役として見る
/// (`tests/common.rs` の `RIFF_LEAD`)
pub fn themed(p: &Plan) -> bool {
    Rng::new(p.seed, "peak-time-theme").chance(THEME_SHARE)
}

/// ドロップのリフ (`Hooks::mixed`): ドロップの全小節に、曲ごとに 1 つ選んだ 1〜2 小節の型 ([`RIFF`]) を主音から
/// 繰り返す (トラック `stab_loop`)。
/// - 主題のある曲 ([`themed`]): 最後のドロップ (と、そこへ続くダブルドロップ) 以外では、主題 (`lead` と重ね `lead_*`) を前半 8 小節から
///   外して後半 8 小節で足し、オクターブ上の `lead2` は外す (tech-house の `drop_hook`・minimal-techno の `drop_loop` と同じ形)。
///   主題が鳴る区間はリフのカットオフを下げて中低域のうねりだけを受け持たせる (音量は下げない)。
/// - 主題の無い曲: どのドロップからも主題 (`lead`・`lead2`・`lead_*`) を外す (ビルド・ブレイクの断片は残る)。ドロップごとにリフの
///   カットオフの開き・歪み・リバーブの返しを上げていく。
///
/// docs/genres/peak-time.md
fn mixed(b: &mut Builder, p: &Plan) {
    peak_ride(b, p);
    let (name, text, len) = *Rng::new(p.seed, "peak-time-riff").pick(RIFF);
    let (name, text) = &turn_riff(p, name, text, RIFF_START);
    let riff = b.notes(name, text);
    let themed = themed(p);
    let drops: Vec<&Sec> = p.secs.iter().filter(|s| s.part == Part::Drop).collect();
    let bare = if themed {
        bare_drops(p)
    } else {
        drops.iter().map(|s| (s.at, s.end())).collect()
    };
    let clips = &b.clips;
    for t in b.tracks.iter_mut().filter(|t| t.name.starts_with("lead")) {
        // 主題のある曲の `lead` と重ねは後半を残す。`lead2` と主題の無い曲は全部外す
        let half = themed && t.name != "lead2";
        // 同じモチーフの繰り返し (`lead_loops`) が後半の頭をまたぐなら、後半の分だけ残す (`lead2` の重ねと同じ切り方)
        if half {
            for c in t
                .clips
                .iter_mut()
                .filter(|c| c.param.is_none() && c.loops > 1)
            {
                let len = (clips[&c.clip].body_len() / 4.0).round() as u32;
                let Some(&(a, _)) = bare.iter().find(|&&(a, _)| (a..a + 8).contains(&c.at.bar))
                else {
                    continue;
                };
                let skip = (a + 8 - c.at.bar).div_ceil(len.max(1));
                if len > 0 && skip < c.loops && c.at.bar + skip * len == a + 8 {
                    (c.at.bar, c.loops) = (a + 8, c.loops - skip);
                }
            }
        }
        t.clips.retain(|c| {
            c.param.is_some()
                || !bare
                    .iter()
                    .any(|&(a, e)| (a..if half { e.min(a + 8) } else { e }).contains(&c.at.bar))
        });
    }
    let (cut, drive) = b
        .tracks
        .iter()
        .find(|t| t.name == "stab_loop")
        .map(|t| {
            let cut = match &t.inst {
                Instrument::Synth(s) => s.filter.cutoff,
                _ => 1500.0,
            };
            let drive = t.fx.iter().find_map(|f| match f {
                FxSpec::Drive(d) => Some(d.amount),
                _ => None,
            });
            (cut, drive.unwrap_or(RIFF_DRIVE))
        })
        .unwrap_or((1500.0, RIFF_DRIVE));
    for (k, s) in drops.iter().enumerate() {
        let (a, n, e) = (s.at, s.bars, s.end());
        b.place(
            "stab_loop",
            Placement {
                clip: riff.clone(),
                at: Pos::bar(a),
                loops: n / len,
                transpose: 0,
                octave: p.lead_oct,
                follow: Follow::None,
                param: None,
                ahead: 0.0,
            },
        );
        if themed {
            // 主題が鳴る区間 (前半を外したドロップは後半、ほかは頭から) はリフをこもらせる (値は憶測)
            let from = if bare.iter().any(|x| x.0 == a) {
                a + 8
            } else {
                a
            };
            if from > a {
                b.hold("stab_loop", "filter.cutoff", a, cut);
            }
            if from < e {
                b.hold("stab_loop", "filter.cutoff", from, cut * RIFF_UNDER);
            }
        } else {
            // 何個目のドロップか (3 で頭打ち) でカットオフの開きの上限・歪み・リバーブの返しを上げる (値は憶測)
            let k = k.min(3) as f32;
            b.sweep(
                "stab_loop",
                "filter.cutoff",
                a,
                n.min(8),
                cut * 0.6,
                cut * (1.0 + 0.4 * k),
            );
            b.hold("stab_loop", "fx.drive.amount", a, drive + 0.6 * k);
            b.hold("stab_loop", "fx.reverb.mix", a, RIFF_HALL + 0.06 * k);
        }
    }
}

/// ピーク B (最後のドロップの行) にライドの 16 分の連打を重ねる (表では 2 回目のピークでライドの刻みを加え、ピーク B は
/// 全部のパートに高音のノイズやアルペジオを加える形。docs/genres/peak-time.md 3 章)。トラック `ride` は並びの最後 (描画の乱数がトラックの
/// 番号で決まるので、ほかのトラックの音を変えない)。音量・ハイパスは憶測
fn peak_ride(b: &mut Builder, p: &Plan) {
    let Some(s) = p.secs.iter().rfind(|s| s.part == Part::Drop) else {
        return;
    };
    let (a, _, e) = crate::compose::form::row_span(p, s).unwrap_or((s.at, s.at, s.end()));
    let (name, text) = crate::compose::parts::detroit_techno::RIDES[2];
    let clip = b.notes(name, text);
    b.track(
        "ride",
        crate::compose::sound::drum(DrumKind::Ride, |d| d.kit = DrumKit::Techno),
        0.08,
        0.3,
        vec![fx!(Eq { hp: 3000.0 })],
        (Follow::None, 0),
    );
    b.put("ride", &clip, a, e - a);
}

/// 主題と重なる区間のリフのカットオフの倍率 (憶測)
const RIFF_UNDER: f32 = 0.4;

/// ビルドでスタブのフィルタを開き、アシッドのベースも開いていく (`Hooks::build`)
fn build(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    b.put("chords", k.chords, a, n);
    b.sweep("chords", "filter.cutoff", a, n, 400.0, 2500.0);
    if k.bass == "bass_acid" {
        b.sweep("bass", "filter.cutoff", a, (n / 2).max(1), 250.0, 900.0);
    }
}

/// テクノ: 短いモチーフを進行の上で保つ型が主
const TECHNO_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Common, 0.35),
    (crate::compose::melody::Motion::Penta, 0.2),
    (crate::compose::melody::Motion::Chord, 0.3),
    (crate::compose::melody::Motion::Tension, 0.15),
];

/// ステップ型 LFO (docs/preset_plan.md 5.6): 曲の 4 割で、ドロップと後半のビルドにスタブ (16 分の硬い型、カットオフ + レゾナンス + drive) とアルペジオ
const STEP: crate::compose::sound::step::StepDef = crate::compose::sound::step::StepDef {
    share: 0.4,
    parts: &[
        crate::compose::sound::step::StepPart {
            track: "chords",
            rate: 0.25,
            cutoff: 1.5,
            reso: 0.2,
            amp: 0.0,
            drive: 0.35,
        },
        crate::compose::sound::step::StepPart {
            track: "arp",
            rate: 0.25,
            cutoff: 1.2,
            reso: 0.15,
            amp: 0.0,
            drive: 0.0,
        },
    ],
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 10 章)。型の表は 控えめの土台 (`SPACE_CALM`)
const SPACE: SpaceDef = SpaceDef {
    at: &[(Part::Outro, 0.1)],
    ..SPACE_CALM
};

/// 32 小節の山の継ぎ目に変わり目の FX を残す割合 (憶測。控えめのジャンルの FX なしの境界 30〜40 % に入る値)
const SEAM_FX: f64 = 0.5;

/// 山の継ぎ目の FX を間引き ([`SEAM_FX`])、ビルドの最後の 1 小節だけキックを抜く (表では、ブレイク後の短いビルドの締めにキックを 1 小節外すのがよくある形) (`Hooks::arranged`)
fn arranged(b: &mut Builder, p: &Plan) {
    crate::compose::parts::peaktime::thin_seams(b, p, SEAM_FX);
    for s in p.secs.iter().filter(|s| s.part == Part::Build) {
        crate::compose::parts::hard_techno::clear_notes(b, "kick", s.end() - 1, s.end());
    }
}

use crate::compose::form::{FormSec, FormTemplate};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 2 回目「4. Peak Time Techno」の表のとおり。型は 1 つ)。32 小節のドロップは 16 + 16。各セクションの
/// 中身は以前の実装のまま (ドロップのリフ・主題のある曲 3.5 割・ランブル)。アウトロの「32 (2 割)」は共通の決まり (16 小節まで) で 16 だけ
const FORMS: &[FormTemplate] = &[FormTemplate {
    weight: 1.0,
    arc: Arc::Two,
    secs: &[
        FormSec {
            part: Part::Intro,
            name: "ランブル・イントロ",
            bars: &[(16, 0.7), (32, 0.3)],
            energy: (3, 3),
            ..S
        },
        FormSec {
            part: Part::Verse,
            name: "ライズ & パーカッション",
            bars: &[(16, 0.6), (32, 0.4)],
            energy: (4, 4),
            ..S
        },
        FormSec {
            part: Part::Break,
            name: "ブレイクダウン",
            bars: &[(16, 0.7), (8, 0.3)],
            energy: (2, 2),
            ..S
        },
        // 最後の 1 小節のキックを抜き ([`arranged`])、1 拍〜1 小節の無音から巨大なキックへ (確率と拍数の重みは憶測)
        FormSec {
            part: Part::Build,
            name: "ビルドアップ",
            bars: &[(8, 0.8), (16, 0.2)],
            energy: (4, 4),
            gap: 0.5,
            gap_beats: &[(1, 0.25), (2, 0.25), (4, 0.5)],
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "メイン・ドロップ",
            bars: &[(32, 0.8), (16, 0.2)],
            energy: (5, 5),
            ..S
        },
        // キックを抜き、FX (最後の 4 小節のスネアロール) で煽る
        FormSec {
            part: Part::Break,
            name: "ミニ・ブレイク",
            bars: &[(8, 0.7), (16, 0.3)],
            energy: (3, 3),
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "ピーク B",
            bars: &[(32, 0.7), (16, 0.3)],
            energy: (5, 5),
            ..S
        },
        FormSec {
            part: Part::Outro,
            name: "アウトロ",
            bars: &[(16, 1.0)],
            energy: (2, 3),
            ..S
        },
    ],
}];
