//! ジャンル psytrance の値 (登録簿の項目。docs/plugins.md 3.4)
//!
//! サイケデリックトランス (プログレッシブ寄り) の音色・編曲・メロディの語法 (docs/genres.md「サイケデリックトランス」、
//! docs/sound_design.md「サイケデリックトランス」)。
//!
//! テクノ・ニューディスコと同じ形: 音程のあるパート (転がるベース・パッド・16 分のシーケンス 2 本・リード・重ね・鍵盤・
//! ロングトーン・効果音) はここで作る。ドラム・変わり目の FX は sound.rs の共通の作り方にキット `psy` を当てる。
//! 編曲は 4 つ打ちの `dance_section` で組み、ヴァースとドロップの上物だけ [`verse`]・[`drop`] で置く。
//! 1 和音の持続の上で、16 分のシーケンスのフィルタを開閉して展開する (和声ではなく音色で動かす)

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KEEP, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef, lead_layers,
};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::parts::piano::attack;
use crate::compose::sound::{Alt, delay, duck, fx, pick_alt, sidechain, synth, tail};
use crate::compose::transition::{Fx, SPACE_BUSY, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Instrument};
use crate::synth::DrumKind;
use crate::synth::DrumKit;
use crate::synth::{Preset, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("psytrance"),
    label: "Psytrance",
    blurb: "速く催眠的なトランス (138〜145 BPM)\n・16 分で転がるベースが途切れず続く\n・フリギアなどの暗い音階\n・短いリフと効果音の変化で展開する",
    aliases: &["psy", "psy-trance"],
    genre: Some(Genre::Psytrance),
    group: super::Group::Trance,
    seed_salt: 11,
    // ユーザーの仕様で 138〜145 (中心 140〜142。136 はプログレッシブ寄りで遅い。docs/genres/psytrance.md 2 章)。
    // トランス・ダブステップ・チップチューンと OVERLAP_STEP 以内で重なる (docs/genres.md「サイケデリックトランス」)
    bpm: (138.0, 145.0),
    family: Family::Dance,
    // 短調とフリギア (bII の不穏さ) が主。ゴアの明るい曲として長調も少し
    scales: &[
        (Scale::Minor, 0.5),
        (Scale::Phrygian, 0.35),
        (Scale::Major, 0.15),
    ],
    // 長調まで (リディアの浮遊感は合わない。docs/new_genres.md 7 の 8)
    mood_scales: &[Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.30,
    // 宇宙・幻想・自然 (ゴアの森と浜)・電脳
    themes: &[
        ("space", 2.5),
        ("fantasy", 1.8),
        ("nature", 1.5),
        ("cyber", 1.2),
    ],
    feel_energy: 0.0,
    theme: crate::compose::melody::ThemeDef {
        style: &PSY,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        // 同じ高さで回り続けるリフが型なので、大きな向き (平行移動) は掛けない (掛けると とても暗い の半音進行が増える)
        line: crate::compose::melody::Line {
            arc: 0.0,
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
        // 漸進型: 山 3 つが多い (8 小節ごとに層が変わる)。谷は 8 小節のブレイクとヴァース、長い溜めの最後の谷は 16 小節
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.4),
                (Arc::Rising, 0.1),
                (Arc::Epic, 0.2),
            ],
            verse16: 0.7,
            build16: 0.35,
            fake: 0.0,
            double: 0.3,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            valleys: &[
                (Valley::Br8, 0.3),
                (Valley::Br16, 0.2),
                (Valley::Groove16, 0.3),
                (Valley::Groove8, 0.2),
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
        valleys: &[Part::Break],
    },
    rhythm: RhythmDef {
        // サイケデリックトランス: KBBB と KBB (プログレッシブ寄り)、時々 8 分裏 (プログレッシブ・サイ)。どれもキックの拍を空ける
        bass: &[
            "bass_psy",
            "bass_psy",
            "bass_psy_prog",
            "bass_psy_prog",
            "bass_off",
        ],
        // サイケデリックトランスのヴァース: 8 分裏 / KBB / 裏の 16 分 2 つ
        sparse: &["bass_off", "bass_psy_prog", "bass_off16"],
        dense: ("bass_psy", "bass_psy_prog"),
        // サイケデリックトランスもベースの動きを少なく (1 和音の上の反復)
        fill: 0.3,
        // テクノ・サイケデリックトランスは 4 つ打ちを崩さない (リズムの変化は控えめ)
        accent_scale: 0.5,
        // 区切りのフィル: 推測: タムは使わず、キックも抜かない (山は全部の拍にキック)
        fills: &[
            ("fill", 0.4),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("stop", 0.5), ("8th", 0.3), ("332", 0.2)],
        // ドロップのキックの間の 8 分裏のオープンハットが型 (Bonedo)。パーカッションは Kit で選ぶ
        drums: Some([HAT16, HAT8, CLAP, OFF, KEEP]),
        setup_bass: "bass_psy",
        // サイケデリックトランス: 16 分のシーケンス (主: アルペジオ・副: コードのトラック)、トライバルのパーカッション
        chords: &["psy_call", "psy_call2", "psy_gallop"],
        arp: &["psy_seq", "psy_seq2", "psy_seq3"],
        perc: &["perc_psy", "perc_psy2", "perc_techno"],
        intro_bass: &[
            ("bass_off", 0.5),
            ("bass_off16", 0.3),
            ("bass_gallop16", 0.2),
        ],
    },
    harmony: HarmonyDef {
        // テクノ・サイケデリックトランスは各和音 2 小節以上の停滞が型なので変えない
        hook_shapes: &[],
        // テクノはサビの素材に彩りを入れない (plan の n_hook が 0)。ビルドの素材 (rising でしか使わない) 用
        colors: &[("dorian IV", 0.5), ("borrowed iv", 0.5)],
        // テクノはスタブ・アルペジオをスケール内の音だけにするので減和音を入れない
        dim: 0.0,
        sus: 0.35,
        // サイケデリックトランス: 1 和音で溜める型が主。主題が 1 和音の持続なので、ドロップのループは少なめ
        // (引き継ぐと 1 和音のままで「hold」と同じ形になる)
        builds: &[
            ("tonic pedal", 0.3),
            ("subdominant hold", 0.1),
            ("short loop", 0.25),
            ("hold", 0.2),
            ("drop loop", 0.15),
        ],
        inversion: None,
        // 借用和音を入れない (和音の停滞と、シーケンスをスケール内の音だけにする)
        hook_colors: 0.0,
        lift: Lift::Never,
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: true,
        iv_over_v: false,
        build_no_dim: false,
        sus_seven: true,
    },
    progs: ProgDef {
        minor: &[
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
            ("1 | 1 | 6 | 6", "1 | 1 | 7 | 7"),
            ("1 | 1 | 7 | 7", "6 | 6 | 7 | 7"),
            ("1 | 1 | 1 | 1", "6 | 6 | 1 | 1"),
            ("1 | 1 | 4 | 4", "1 | 1 | 7 | 7"),
        ],
        major: &[
            ("1 | 1 | 1 | 1", "4 | 4 | 1 | 1"),
            ("1 | 1 | 6 | 6", "4 | 4 | 5 | 5"),
            ("1 | 1 | 4 | 4", "1 | 1 | 5 | 5"),
        ],
        // サイケデリックトランス: 1 和音の持続 (主和音のペダル) が主。動くときは bII (フリギア)・bVII・bVI へ 2 小節以上
        phrygian: Some(&[
            ("1 | 1 | 1 | 1", "1 | 1 | 2 | 1"),
            ("1 | 1 | 2 | 2", "1 | 1 | 2 | 1"),
            ("1 | 1 | 7 | 7", "1 | 1 | 2 | 2"),
            ("1 | 1 | 1 | 1", "6 | 6 | 2 | 2"),
        ]),
        // ミクソリディアも長調系の表
        mixolydian: Some(&[
            ("1 | 1 | 1 | 1", "4 | 4 | 1 | 1"),
            ("1 | 1 | 6 | 6", "4 | 4 | 5 | 5"),
            ("1 | 1 | 4 | 4", "1 | 1 | 5 | 5"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Psy,
        // 定番 (psy) のほかは、今あるキットの一部の部品に替える (docs/genres/psytrance.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    None,
                    None,
                    Some((DrumKit::Techno, 0.82)),
                    Some((DrumKit::Techno, 0.82)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    None,
                    Some((DrumKit::Trance, 0.67)),
                    Some((DrumKit::Trance, 0.67)),
                ],
            ),
        ],
        // サイケデリックトランス: キックとベースを同じキーに (キットのキックの終点 52 Hz ≒ MIDI 32.0 から主音へ最短で)
        kick_tune: KickTune::Root(32.0),
        chimes: (12, 22.0, -5.0, 1.0, 0.35),
        // トライバルのタム (中くらい) / 高いリム / 短い低いタム
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(5.0),
                decay: Some(0.5),
                tone: Some(0.25),
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(3.0),
                tone: Some(0.4),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-3.0),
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
        lead_layers: Some(&lead_layers::PSY),
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.7,
            hat_vol: 0.16,
            hat_lp: 0.0,
            ohat_vol: 0.17,
            notch: false,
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
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7、docs/genres/psytrance.md の末尾の章)
        share: Some(&SHARE),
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
        climax_shaker: true,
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
        rework: None,
        arranged: None,
        mixed: Some(mixed),
        finish: Some(finish),
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        // 合成の音だけ (楽器系は足さない)
        instruments: None,
        orch: Some(orch),
    },
    // 構成の雛形 (構成の回答 3 回目の表。docs/genres/psytrance.md 4 章)。型 1・型 2 の割合 (約 80 / 20 %)
    form_templates: FORMS,
    // セットアップのベースを頭から薄く (回答 3 回目の注では、フィルタで絞ったローリングベースを小さく入れる。ユーザーの決定 1)
    setup: crate::compose::ending::SetupDef {
        pad: false,
        bass: true,
    },
    // ストップ & ビルドの最後の 1 小節の無音 (ユーザーの決定 2)
    silence_max: 4,

    space: Some(&SPACE),
    ..GenreDef::DEFAULT
};

/// 主旋律: 16 分の短いリフの反復 (同じ高さを刻んで強弱と休符で動かす)。音域は狭く、句末だけ少し伸ばす
pub static PSY: Style = Style {
    cells: &[
        "xx-xx-x-x-..x-x-",
        "xx-xx-x-xx-x....",
        "x--xx-xxx-x-x...",
        "xxx-xxx-x-..x...",
        ".xx-xx-xx-x-x...",
    ],
    tails: &["xx-xx-x---------", "x--xx-xx--------", "xxx-xxx---------"],
    ends: &[],
    notes: (4, 9),
    strong: &[0, 8],
    max_leap: 4,
    lo: -2,
    hi: 5,
    p_app: 0.0,
    p_skip: 0.2,
    p_repeat: 0.15,
    max_run: 3,
    mutate: 0.5,
    bars: 2,
    // 弱起はセクションの頭だけ (pickup_mid 0)
    pickup: 0.35,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.0,
    contours: &[Contour::Wave, Contour::Wave, Contour::Arch],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Hook, Fake, Same, Hook, Hook, Tail],
        &[Same, Hook, Fake, Hook, Same, Hook, Fake, Tail],
        &[Same, Hook, Hook, Hook],
    ],
    figures: &[
        (Figure::Pedal, 0.25),
        (Figure::Repeat, 0.1),
        (Figure::Line, 0.45),
        (Figure::Arp, 0.2),
    ],
    p_oct: 0.1,
    leap_long: 0.0,
    step: 0.2,
    motions: PSY_MOTIONS,
    motion: crate::compose::melody::Motion::Common,
};

/// 音色の候補の音量の倍率 (同じフレーズのソロの RMS を先頭の候補に揃える。`psytrance_presets_level_matched`)
pub const PAD_DARK_GAIN: f32 = 0.84;
pub const PAD_AIR_GAIN: f32 = 0.86;
pub const SEQ_FM_GAIN: f32 = 1.13;
pub const SEQ_FM_PLUCK_GAIN: f32 = 1.18;
pub const KEYS_BELL_GAIN: f32 = 1.0;

/// 主のシーケンスのカットオフを開閉する範囲 (Hz。ヴァースで開いていき、ドロップで開いたまま揺らす)
const SEQ_LO: f32 = 350.0;
const SEQ_HI: f32 = 2400.0;
/// 主のシーケンス・主題のディレイの帰還 (山で上げる値の元)
const ARP_FB: f32 = 0.4;
const LEAD_FB: f32 = 0.4;

/// ヴァース: 暗いパッドを敷き、主のシーケンスのフィルタを開いていく。副のシーケンス (掛け合い) は後半から
/// (8 小節のヴァースは置かない)
pub fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 1200.0);
    b.put("arp", p.kit.arp, a, n);
    b.sweep("arp", "filter.cutoff", a, n, SEQ_LO, SEQ_HI);
    if n > 8 {
        let ca = a + n / 2;
        b.put("chords", p.kit.chords, ca, e - ca);
    }
}

/// ドロップ: 主のシーケンスを頭から (8 小節ごとにフィルタを閉じて開き直す)、副のシーケンスは後半から (最後のドロップと
/// 山のブロックは頭から)。副のシーケンスが入った後の 8 小節ごとの 4 小節目の終わりに効果音 (ズワップ) を時々
pub fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("arp", p.kit.arp, a, n);
    // 山ごとに同じ旋律を深める (docs/genres/psytrance.md 2 章): 何個目の山かで、主のシーケンスの開きの上限と、主のシーケンスと
    // 主題のディレイの帰還を上げる (値は憶測)。次のセクションで元の帰還に戻す
    let nth = p
        .secs
        .iter()
        .filter(|x| x.part == Part::Drop && x.at < a)
        .count()
        .min(3) as f32;
    let hi = SEQ_HI * (1.1 + 0.3 * nth);
    let mut k = a;
    while k < e {
        let m = (e - k).min(8);
        b.sweep("arp", "filter.cutoff", k, m, SEQ_LO * 1.5, hi);
        k += m;
    }
    for (t, fb) in [("arp", ARP_FB), ("lead", LEAD_FB)] {
        b.hold(t, "fx.delay.feedback", a, fb + 0.08 * nth);
        if e <= p.bars {
            b.hold(t, "fx.delay.feedback", e, fb);
        }
    }
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == Part::Drop)
        .is_some_and(|x| x.at == a);
    let ca = if last {
        a
    } else {
        climax.map_or(a + n / 2, |c| c.min(a + n / 2))
    };
    b.put("chords", p.kit.chords, ca, e - ca);
    if climax != Some(a) {
        b.hold("pad", "filter.cutoff", a, 1800.0);
    }
    let mut rng = Rng::new(p.seed, &format!("psy-zap{a}"));
    let mut bar = a + 3;
    while bar < e {
        // 副のシーケンスが入った後だけ (山のブロックより前を厚くしない)
        if rng.chance(0.5) && bar >= ca {
            b.put("zap", "fx_psy_zap", bar, 1);
        }
        bar += 8;
    }
}

/// ドロップの頭はキック・転がるベース・16 分のシーケンスで始める (`Hooks::mixed`): 最後でなく、すぐ後にドロップが続かない
/// ドロップでは、主題 (`lead` とその重ね `lead_*`・`lead2`) を前半 8 小節から外し、後半 8 小節で足す (8 小節ごとに層を足す)。
/// 最後のドロップ (とダブルドロップ) は頭から主題。tech-house の `drop_hook` と同じ規則。docs/genres/psytrance.md 1 章。
/// 最後でないドロップは前半 8 小節でキック以外のドラムも抜く (2 章)
/// `Hooks::mixed`: 山の頭の抜き ([`lead_late`]) と、無音の後のディレイの帰還 ([`gap_feedback`])
fn mixed(b: &mut Builder, p: &Plan) {
    lead_late(b, p);
    gap_feedback(b, p);
    texture(b, p);
}

/// 層を積むヴァース ([`layered`]: テクスチャ積層 A・テクスチャ転換・レイヤー A) に、
/// 表にあるスウィープ FX、FM の短いノイズ / クリック、FM プラックやアシッドの断片(構成の回答 3 回目) を左右に散らして足す
/// (ユーザーの決定。docs/genres/psytrance.md 4.4): フィルタが開閉する広いパッド (`sweep`。イントロの後半にも)、1 音ごとに左右へ
/// 振る FM のクリック (`tex`)、8 小節ごとのズワップ。キックと転がるベース (中央) が主のヴァースが曲の半分近くになった構成で、
/// 左右の広がりを以前の構成のヴァース系と同じほどに戻す。トラックは描画の乱数 (トラックの番号) をずらさないよう最後に足す。
/// 音量・広がりの量は憶測
fn texture(b: &mut Builder, p: &Plan) {
    let secs: Vec<&Sec> = p.secs.iter().filter(|s| layered(s)).collect();
    if secs.is_empty() {
        return;
    }
    b.track(
        "tex",
        synth(Preset::TechnoFmPluck, |s| s.filter.cutoff *= 1.4),
        TEX_VOL,
        0.0,
        vec![
            fx!(Eq {
                hp: 700.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.9
            }),
            fx!(Width { amount: 1.5 }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            delay(0.75, 0.45, 0.3, 600.0),
        ],
        (Follow::Chord, 1),
    );
    b.notes(
        "fx_psy_tick",
        ".:16 8@90 . . 5@70 . . 8@90 . . 3@70 . 8@90 . . .",
    );
    // スウィープ: フィルタが 16 拍の周期で開閉する広いパッド (既存の SweepPad) をパッドと同じ和音で
    b.track(
        "sweep",
        synth(Preset::SweepPad, |_| {}),
        SWEEP_VOL,
        0.0,
        vec![
            fx!(Eq {
                hp: 300.0,
                lp: 8000.0
            }),
            duck("kick", 0.5, 0.9),
            fx!(Width { amount: 2.0 }),
        ],
        (Follow::ChordNear, 0),
    );
    // イントロ (表の薄い FX / ドローン) の後半にもスウィープを薄く敷く
    for s in p
        .secs
        .iter()
        .filter(|s| s.part == Part::Intro && s.tpl.is_some())
    {
        let h = s.bars / 2;
        b.put("sweep", "pad", s.at + h, s.bars - h);
    }
    for s in secs {
        b.put("sweep", "pad", s.at, s.bars);
        b.put("tex", "fx_psy_tick", s.at, s.bars);
        for bar in (s.at + 3..s.end()).step_by(8) {
            b.put("zap", "fx_psy_zap", bar, 1);
        }
    }
}

/// 層を積むヴァース: 雛形のエネルギー 4 のヴァース (テクスチャ積層 A・テクスチャ転換・レイヤー A。ディープ・インと収束は除く)
fn layered(s: &Sec) -> bool {
    s.part == Part::Verse && s.tpl.is_some_and(|t| t.energy.0 >= 4)
}

/// テクスチャのスウィープの音量 (憶測)
const SWEEP_VOL: f32 = 0.24;
/// テクスチャの FM のクリックの音量 (憶測)
const TEX_VOL: f32 = 0.12;

fn lead_late(b: &mut Builder, p: &Plan) {
    let drops: Vec<&Sec> = p.secs.iter().filter(|s| s.part == Part::Drop).collect();
    // すぐ続くドロップの連なり (32 小節の山は 16 + 16) ごとに、最後でない連なりの頭の 8 小節から主題を外す
    let mut runs: Vec<Vec<&Sec>> = vec![];
    for &s in &drops {
        match runs.last_mut() {
            Some(r) if r.last().unwrap().end() == s.at => r.push(s),
            _ => runs.push(vec![s]),
        }
    }
    let bare: Vec<(u32, u32)> = runs
        .iter()
        .rev()
        .skip(1)
        .map(|r| (r[0].at, r[0].at + r[0].bars.min(8)))
        .collect();
    for t in b.tracks.iter_mut().filter(|t| t.name.starts_with("lead")) {
        t.clips.retain(|c| {
            c.param.is_some() || !bare.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
    // 最後でないドロップ (ダブルドロップの前のものも) の前半 8 小節はキックと控えめな 16 分のクローズドハットだけ (と転がる
    // ベース・16 分のシーケンス)。8 小節目のスネアのフィルを合図に、9 小節目からオープンハット・クラップ・パーカッションが
    // 一斉に入り、ハットも元の音量に戻る (フィルが無ければ足す)。docs/genres/psytrance.md 2 章・3 章
    let hat_vol = b.tracks.iter().find(|t| t.name == "hat").map(|t| t.volume);
    // 連なりの頭のドロップ (最後の連なりが 1 つだけのドロップなら除く。ダブルドロップの前の山も抜く)
    let heads: Vec<&Sec> = runs
        .iter()
        .enumerate()
        .filter(|(i, r)| *i + 1 < runs.len() || r.len() > 1)
        .map(|(_, r)| r[0])
        .collect();
    for s in heads.into_iter().filter(|s| s.bars > 8) {
        let a8 = s.at + 8;
        for t in DRUM_LATE {
            crate::compose::parts::hard_techno::clear_notes(b, t, s.at, a8);
        }
        if let Some(v) = hat_vol {
            b.hold("hat", "volume", s.at, v * HAT_SOFT);
            b.hold("hat", "volume", a8, v);
        }
        let cue = b.tracks.iter().filter(|t| t.name == "snare").any(|t| {
            t.clips
                .iter()
                .any(|c| c.param.is_none() && c.at.bar == a8 - 1)
        });
        if !cue && b.clips.contains_key("fill") {
            b.put("snare", "fill", a8 - 1, 1);
        }
    }
}

/// ストップ & ビルドの無音 (`form::gaps`) は次の小節の半拍目でディレイの帰還をトラックの値に戻すので、山の帰還
/// ([`drop`] の何個目の山かで上げた値) に直し、山の頭の帰還の hold を外す (docs/genres/psytrance.md 4 章)
fn gap_feedback(b: &mut Builder, p: &Plan) {
    for (i, s) in p.secs.iter().enumerate() {
        let (crate::compose::form::Var::Gap(_), Some(next)) = (s.var, p.secs.get(i + 1)) else {
            continue;
        };
        if next.part != Part::Drop {
            continue;
        }
        let nth = p
            .secs
            .iter()
            .filter(|x| x.part == Part::Drop && x.at < next.at)
            .count()
            .min(3) as f32;
        let bar = s.end() - 1;
        for (t, fb) in [("arp", ARP_FB), ("lead", LEAD_FB)] {
            let to = ((fb + 0.08 * nth) * 1000.0).round() / 1000.0;
            let Some(ti) = b.tracks.iter().position(|x| x.name == t) else {
                continue;
            };
            let Some(pi) = b.tracks[ti].clips.iter().position(|c| {
                c.at.bar == bar
                    && c.param.as_deref() == Some("fx.delay.feedback")
                    && c.clip.starts_with("gap_tail_")
            }) else {
                continue;
            };
            let from = b.tracks[ti].clips[pi]
                .clip
                .rsplit('_')
                .next()
                .unwrap()
                .to_string();
            let c = b.env(
                &format!("gap_tail_psy_{from}_{to}"),
                &format!("0={from} 4={from} 4=0 4.5=0 4.5={to}"),
                false,
            );
            b.tracks[ti].clips[pi].clip = c;
            // 山の頭の帰還は無音の後半拍から上の値が受け持つ (同じ拍に 2 つの値を置かない)
            b.tracks[ti].clips.retain(|c| {
                !(c.at == crate::score::Pos::bar(next.at)
                    && c.param.as_deref() == Some("fx.delay.feedback")
                    && c.clip.starts_with("hold_"))
            });
        }
    }
}

/// ビルドなどのロングトーン (`vox`) の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/psytrance.md「vox と lead2」)
const VOXES: &[crate::compose::sound::Alt] = &[
    (Preset::TechnoVox, 0.5, 0.13, |s| {
        s.filter.cutoff *= 0.85;
    }),
    (Preset::ChoirPad, 0.28, 0.134, |s| {
        (s.voices, s.attack, s.release) = (4, 0.12, 0.5);
        (s.filter.cutoff, s.osc2_level) = (600.0, 0.0);
    }),
    (Preset::GlassPad, 0.22, 0.122, |s| {
        (s.voices, s.attack, s.release) = (4, 0.08, 0.6);
        s.fm_index *= 0.5;
    }),
];

/// オクターブ上の重ね (`lead2`) の候補 (並びは [`VOXES`] と同じ)
const LEAD2S: &[crate::compose::sound::Alt] = &[
    (Preset::PsyLead, 0.5, 0.2, |s| {
        s.filter.cutoff = 2600.0;
        (s.decay, s.sustain) = (0.2, 0.1);
    }),
    (Preset::PsyFm, 0.25, 0.159, |s| {
        (s.filter.cutoff, s.fm_ratio) = (2800.0, 2.0);
    }),
    (Preset::FmBell, 0.25, 0.105, |s| {
        (s.decay, s.sustain, s.release) = (0.5, 0.0, 0.25);
        s.filter.cutoff = crate::compose::sound::BELL_LP;
        s.fm_index *= 0.6;
    }),
];

/// 山の頭で抜くドラム ([`lead_late`])。クローズドハットは残して音量を [`HAT_SOFT`] 倍に下げる
const DRUM_LATE: [&str; 4] = ["ohat", "clap", "perc", "shaker"];
/// 山の頭の 8 小節のクローズドハットの音量の倍率 (控えめに。値は憶測: -6 dB)
pub const HAT_SOFT: f32 = 0.5;

/// 曲ごとのベースの中域 (docs/genres/psytrance.md 10 章): 転がる saw が 7 割、残りは四角波と、三角波 + 1 オクターブ上の四角波。
/// サブと基音の大きさはどれも同じで、違うのは 2 倍音から上だけ。定番のほかは `preset` を外し、フィルタを動かす型 (`sound::uppers`) を
/// 掛けない
const BASSES: &[Alt] = &[
    (Preset::PsyBass, 0.7, 0.55, |_| {}),
    // 四角波の基音は saw の 2 倍なので、音量を半分、サブを 1.8 倍に
    (Preset::PsyBass, 0.15, 0.28, |s| {
        s.preset = None;
        (s.osc, s.sub) = (Wave::Pulse, 0.54);
        s.filter.cutoff *= 1.2;
    }),
    // 三角波の基音は saw の 1.27 倍。saw のまま足すと 2 倍音が打ち消し合う
    (Preset::PsyBass, 0.15, 0.42, |s| {
        s.preset = None;
        (s.osc, s.sub) = (Wave::Triangle, 0.38);
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.5, 12.0);
        s.filter.cutoff *= 1.2;
    }),
];

/// サイケデリックトランスの音程のあるパートのトラック。`ghost` はゴーストキックの有無 (ブレイクでもパッドをうねらせる)
pub fn tracks(b: &mut Builder, p: &Plan, ghost: bool) {
    let mut rng = Rng::new(p.seed, "psytrance-sound");
    let lo = p.lead_oct;
    let src = if ghost { "kick_sc" } else { "kick" };
    // ディレイ: 3/16 (付点 8 分) が基本、時々 8 分
    let dt = *rng.pick(&[0.75, 0.75, 0.5]);

    // ベース: キックの後の 16 分の転がり (KBBB)。キックと重ならないので浅いサイドチェイン (検出の保険)
    let cut = (100.0 + 30.0 * rng.f()).round() as f32;
    let (mut inst, vol) = pick_alt(p, "bass", BASSES);
    if let Instrument::Synth(s) = &mut inst {
        // `psy_bass` の 110 Hz 比
        s.filter.cutoff = (s.filter.cutoff * cut / 110.0).round();
    }
    b.track(
        "bass",
        inst,
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 35.0,
                mid: -2.0,
                mid_freq: 300.0
            }),
            sidechain(3.0, 8.0, 1.0, 60.0),
            // フィルタが開く最初の 2 ms の山だけ抑える (マスターのリミッタを引く。docs/genres/psytrance.md 9 章)
            attack(-4.0, 2.0),
        ],
        (Follow::Root, -2),
    );

    // パッド: 暗いドローン (既存のテクノのドローン・汎用の暗いパッド・ダブステップの息のパッドから。候補の乱数は専用の系列)
    let (pad_p, pad_g) = *Rng::new(p.seed, "preset:psytrance:pad").pick(&[
        (Preset::TechnoDrone, 1.0),
        (Preset::DarkPad, PAD_DARK_GAIN),
        (Preset::DubAirPad, PAD_AIR_GAIN),
    ]);
    b.track(
        "pad",
        synth(pad_p, |_| {}),
        0.1 * pad_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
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

    // 主のシーケンス: 16 分のアシッド / うなる FM / テクノの FM のプラック (既存)。カットオフをセクションで開閉する
    let (seq_p, seq_g) = *Rng::new(p.seed, "preset:psytrance:arp").pick(&[
        (Preset::PsyAcid, 1.0),
        (Preset::PsyAcid, 1.0),
        (Preset::PsyFm, SEQ_FM_GAIN),
        (Preset::TechnoFmPluck, SEQ_FM_PLUCK_GAIN),
    ]);
    b.track(
        "arp",
        synth(seq_p, |_| {}),
        0.12 * seq_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 180.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            delay(dt, ARP_FB, 0.2, 400.0),
        ],
        (Follow::Chord, 0),
    );

    // 副のシーケンス (掛け合い): 主と違う音色 (主がアシッドなら FM、それ以外はアシッド)。左右に振る
    let (call_p, call_g) = if seq_p == Preset::PsyAcid {
        (Preset::PsyFm, SEQ_FM_GAIN)
    } else {
        (Preset::PsyAcid, 1.0)
    };
    b.track(
        "chords",
        synth(call_p, |s| s.filter.cutoff *= 1.5),
        0.1 * call_g,
        -0.2,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.4
            }),
            sidechain(5.0, 4.0, 2.0, 120.0),
            delay(dt, 0.5, 0.28, 400.0),
        ],
        (Follow::Chord, 0),
    );

    // リード: 短いリード / アシッド / FM (曲ごと)
    let presence = |hp: f32| {
        fx!(Eq {
            hp: hp,
            mid2: 2.0,
            mid2_freq: 3000.0
        })
    };
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.82,
            mix: mix,
            predelay: 20.0,
            lowcut: 250.0,
            highcut: 7000.0
        })
    };
    let (inst, vol) = match rng.below(3) {
        0 => (synth(Preset::PsyLead, |_| {}), 0.28),
        1 => (
            synth(Preset::PsyAcid, |s| {
                (s.voices, s.glide) = (2, 0.0);
                (s.filter.cutoff, s.filter.reso) = (900.0, 0.6);
                s.release = 0.1;
            }),
            0.26,
        ),
        _ => (synth(Preset::PsyFm, |_| {}), 0.26),
    };
    b.track(
        "lead",
        inst,
        vol,
        0.0,
        vec![
            presence(220.0),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, LEAD_FB, 0.22, 400.0),
            hall(0.16),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): 短いリードを細く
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

    // 鍵盤 (ブレイクの主題・予告): テクノの鍵盤 / ダブステップのベルの鍵盤 (既存)
    let (keys_p, keys_g) = *Rng::new(p.seed, "preset:psytrance:keys").pick(&[
        (Preset::TechnoKeys, 1.0),
        (Preset::DubBellKeys, KEYS_BELL_GAIN),
    ]);
    b.track(
        "keys",
        // 音源の共有を避けるため少し暗く (`melody_parts_per_genre`)
        synth(keys_p, |s| s.filter.cutoff *= 0.85),
        0.3 * keys_g,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.45, 0.25, 400.0),
            hall(0.32),
        ],
        (Follow::None, lo),
    );

    // ビルドのロングトーン (テクノのもの)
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
                size: 0.75,
                damp: 0.3,
                mix: 0.22,
                predelay: 10.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, lo),
    );

    // 効果音 (ズワップ): 付点 8 分のディレイで飛ばす。控えめな音量で右へ
    b.track(
        "zap",
        synth(Preset::PsyZap, |_| {}),
        0.07,
        0.3,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -3.0,
                high_freq: 6000.0
            }),
            crate::compose::sound::tape(
                delay(0.75, 0.5, 0.3, 500.0),
                crate::compose::sound::TAPE_WEAK,
                0.6,
            ),
        ],
        (Follow::None, 0),
    );
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // 主のシーケンス (follow: chord → 単音なので chord_scale の度数): 主音の 16 分の刻みに 3・5・8 度を挟む /
    // 刻みと休符のゲート / 3 音の周期 (付点 8 分の周期で 4 分とずれる)。強弱でフィルタの開きが変わる
    (
        "psy_seq",
        "1:16@110 1@60 8@85 1@60 1@110 1@60 3@85 1@60 1@110 1@60 5@85 1@60 1@110 8@75 1@60 3@85",
    ),
    (
        "psy_seq2",
        "1:16@110 . 1@80 1@95 . 1@80 1@110 . 8@95 . 1@80 1@95 . 1@80 5@110 .",
    ),
    (
        "psy_seq3",
        "1:16@110 3@70 5@90 1@110 3@70 5@90 1@110 3@70 5@90 1@110 3@70 5@90 1@110 3@70 5@90 8@100",
    ),
    // 副のシーケンス (掛け合い): 後半の短い応答 / 2 拍目の応答 / 16 分のギャロップ
    ("psy_call", ".:2 1:16 8 1 8 5:8 3:8"),
    ("psy_call2", ".:4 8:16 7 5 3 .:2"),
    (
        "psy_gallop",
        "1:16 . 1@80 1 . 1@80 1 . 8 . 8@80 8 . 5@80 5 .",
    ),
    // 効果音: 小節の 4 拍目の頭 (fx_ は 4 小節の格子の検査で飾り扱い)
    ("fx_psy_zap", ".:2. 8:8 ."),
    // パーカッション (perc_psy・perc_psy2) はテクノも使うので compose/arrange.rs の共通の表に
];

/// 譜面にした後 (`Hooks::finish`): 変わり目の合いの手の一部を 16 分の歯抜けで刻む (docs/sound_design.md「合いの手の刻み」)
fn finish(s: &mut crate::score::Draft, p: &Plan) {
    crate::compose::parts::orch_chop::vary(s, p, ORCH_CHOP);
    crate::compose::parts::orch_chop::choke(s);
}

/// 変わり目の合いの手のうち、刻めるもの (`parts::orch_chop`) を刻む割合
const ORCH_CHOP: f64 = 0.5;

/// 合いの手の音 (`Hooks::orch`)
fn orch(b: &mut Builder) {
    // サイケデリックトランス: 合いの手はズワップ (音程が一気に落ちる効果音) を和音の高さで鳴らす
    b.track(
        "orch",
        synth(Preset::PsyZap, |_| {}),
        0.12,
        0.0,
        vec![
            fx!(Eq {
                hp: 300.0,
                high: -2.0,
                high_freq: 6000.0
            }),
            sidechain(3.0, 4.0, 2.0, 100.0),
            tail(0.75, 0.15),
        ],
        (Follow::Chord, 0),
    );
}

/// サイケデリックトランス: 1 つの音高を保つ (共通音) 型が主。1 和音の持続の上で同じ音を刻んで強弱で動かす
const PSY_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Common, 0.45),
    (crate::compose::melody::Motion::Chord, 0.3),
    (crate::compose::melody::Motion::Penta, 0.15),
    (crate::compose::melody::Motion::Tension, 0.1),
];

/// ステップ型 LFO (docs/preset_plan.md 5.6): 曲の 4 割で、ドロップと後半のビルドに主のシーケンス (arp) と副のシーケンス (chords) のカットオフ + レゾナンス
const STEP: crate::compose::sound::step::StepDef = crate::compose::sound::step::StepDef {
    share: 0.4,
    parts: &[
        crate::compose::sound::step::StepPart {
            track: "arp",
            rate: 0.25,
            cutoff: 1.2,
            reso: 0.2,
            amp: 0.0,
            drive: 0.0,
        },
        crate::compose::sound::step::StepPart {
            track: "chords",
            rate: 0.25,
            cutoff: 1.0,
            reso: 0.15,
            amp: 0.0,
            drive: 0.0,
        },
    ],
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 型 2 の最後の「レイヤー C (収束)」(キック・ベース・残響だけ。32 小節が 8 割) の後半 16 小節。アウトロは 16 小節までなので、
/// 32 小節はヴァース 16 (キック・ベース・効果音だけ) + アウトロ 16 にする
const LAYER_C: FormSec = FormSec {
    part: Part::Outro,
    name: "レイヤー C (収束)",
    bars: &[(16, 1.0)],
    energy: (3, 3),
    ..S
};

/// 型 2 の最後の行より前 (ディープ・イン → レイヤー A → フィルタ・ディップ → レイヤー B)
macro_rules! journey {
    ($($tail:expr),*) => {
        &[
            FormSec {
                part: Part::Verse,
                name: "ディープ・イン",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (3, 3),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "レイヤー A",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (4, 4),
                ..S
            },
            // ベースを HPF で細くして遠ざける短い休み: キックを残したブレイク (ベース抜き・主題を倍の音価で。フィルタの演出は次の段)。
            // 谷が無いと主題がドロップだけになり、旋律のリズムが単調になる (`FormDef::valleys` と同じ理由)
            FormSec {
                part: Part::Break,
                name: "フィルタ・ディップ",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (3, 3),
                plays: Some(&[Kick, Hat, Clap, Chords, Lead, Arp, Fx]),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "レイヤー B (ピーク)",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            $($tail),*
        ]
    };
}

/// 構成の雛形 (構成の回答 3 回目「2. Psytrance」の表のとおり)。32 小節のドロップは 16 + 16 (山の頭のドラム抜きは最後でない山ごと。
/// docs/genres/psytrance.md 2・3 章のまま)。ストップ & ビルドは表のとおり 8 小節 8 割・4 小節 2 割 (4 小節は段 C から)。
/// アウトロの「16 または 32」は共通の決まり (16 小節まで) で 16 だけ
const FORMS: &[FormTemplate] = &[
    // 型 1: Full-on / Progressive Psytrance 型 (約 80 %)
    FormTemplate {
        weight: 0.8,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ・グラインド",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (2, 3),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "テクスチャ積層 A",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (4, 4),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ミニ・ブレイク (ゲート)",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "リエントリー (ドロップ A)",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            // 主旋律の音色をほかのもの (アルペジオや金属的な FM) に替える: 主旋律を抜いてシーケンスを残す (和音・パッドの持続は残す。
            // 表にはリードの差し替えだけで、和音を抜くとは書いていない)
            FormSec {
                part: Part::Verse,
                name: "テクスチャ転換",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (4, 4),
                plays: Some(&[Kick, Bass, Hat, Clap, Chords, Arp, Fx]),
                ..S
            },
            // 最後の 1 小節 (または 2〜4 拍) だけ無音にしてワンショットの FX (重みは憶測)
            FormSec {
                part: Part::Build,
                name: "ストップ & ビルド",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (2, 4),
                gap: 1.0,
                gap_beats: &[(4, 0.5), (3, 0.25), (2, 0.25)],
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "ドロップ B (ピーク)",
                bars: &[(32, 0.8), (16, 0.2)],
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
    },
    // 型 2: サイケデリック・ジャーニー型 (約 20 %)。レイヤー C が 32 小節 (8 割) と 16 小節 (2 割) の 2 つに分ける
    FormTemplate {
        weight: 0.16,
        arc: Arc::Rising,
        secs: journey!(
            FormSec {
                part: Part::Verse,
                bars: &[(16, 1.0)],
                energy: (3, 4),
                plays: Some(&[Kick, Bass, Fx]),
                ..LAYER_C
            },
            LAYER_C
        ),
    },
    FormTemplate {
        weight: 0.04,
        arc: Arc::Rising,
        secs: journey!(LAYER_C),
    },
];

/// 残響の共有で自前に残すもの: 16 分のシーケンス (副のシーケンス・細かい刻み。`arp` と同じ扱い) と効果音のディレイ。perc は、無音の後に帰還を
/// 元へ戻す配置がバスで主題の配置 (山ごとに上げた帰還へ戻す `gap_feedback`) より先に採られて、山の帰還の伸びが消えるため
/// `scale` は前のトラックのリバーブと残響の大きさを揃える倍率 (クラップ・スネアのような短い打音と、速いテンポのリード・鍵盤は、同じ量だと共有の方が 2〜5 dB 大きい)
/// パッドのリバーブは後ろのダッキングで残響ごと沈むので、`own` で自前に残す (共有すると尾が沈まない)
const SHARE: crate::compose::sound::space::ShareDef = crate::compose::sound::space::ShareDef {
    scale: &[
        ("clap", 0.58, 1.0),
        ("snare", 0.72, 1.0),
        // 残響の比を共有の前に揃える (ユーザーの決定 2026-12-24。docs/node_graph.md 段 7)
        ("keys", 0.82, 1.0),
        ("lead", 0.8, 1.0),
    ],
    own: &[
        ("pad", "reverb"),
        ("chords", "delay"),
        ("tex", "delay"),
        ("zap", "delay"),
        ("perc", "delay"),
    ],
    ..crate::compose::sound::space::ShareDef::STD
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章)。型の表は多めの土台 (`SPACE_BUSY`) の `down` と、
/// 吸い込みはリバースクラップ・リバースキック・リバースシンバルだけ (アップリフター・短いライザーを使うと、それまで空だった FX の
/// トラックが曲に加わり、後ろのトラックの音源の乱数 (トラックの番号で決まる) がずれて、`stereo_width_and_mono` の曲で
/// ビルドの左右の差が 2.25 → 2.56 dB (基準 2.5) になった。docs/space_fx_plan.md 11.1)
const SPACE: SpaceDef = SpaceDef {
    at: &[
        (Part::Intro, 0.5),
        (Part::Verse, 0.5),
        (Part::Outro, 0.5),
        (Part::Build, 0.5),
        (Part::Break, 0.5),
    ],
    up: &[(Fx::RevClap, 1.0), (Fx::RevKick, 0.5), (Fx::RevCrash, 0.5)],
    ..SPACE_BUSY
};
