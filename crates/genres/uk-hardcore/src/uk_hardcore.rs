//! ジャンル uk-hardcore (UK Hardcore) の値 (登録簿の項目。docs/genres/uk-hardcore.md)
//!
//! 168〜176 BPM。トランス寄りのスーパーソーのアンセム (長めの音価で上向きの旋律) と、長い感情的なブレイクダウン
//! (パッド + 主題の提示、最大 16 小節) → 大きいスネアロールとライザーのビルド → ドロップ。キックはキット hardcore を
//! ハードクリップで硬く歪ませ ([`mixed`])、ベースは 8 分裏・16 分のオフビート / ローリング (リバースベース風は 1〜2 割)。短調が多め。
//! happy-hardcore (長調・ピアノのスタブ・歌もの型) とは、調・主役の音色 (スーパーソー、ピアノのスタブ無し)・構成
//! (drop_break の長いブレイク) で分ける。ブレイクビーツは使わない (4 つ打ちだけ)。
//! 借りた部品: rawstyle の `hardclip`、キット hardcore (happy-hardcore)

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley,
    VaryDef,
};
use crate::compose::chord_turn::{Turn, TurnDef};
use crate::compose::melody::{Contour, Figure, Motion as M, Op::*, Style};
use crate::compose::parts::piano;
use crate::compose::parts::rawstyle::{grind_bass, grind_kick, hardclip};
use crate::compose::sound::{adsr, duck, fx, sidechain, synth};
use crate::compose::transition::{SPACE_BUSY, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Draft;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Instrument};
use crate::synth::{DrumKind, DrumKit, Preset, SynthParams, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("uk-hardcore"),
    label: "UK Hardcore",
    blurb: "スーパーソーのアンセムが主役の速いハードコア (168〜176 BPM)\n・トランス寄りの、長めの音で上がっていく主旋律\n・パッドと主題で聴かせる長いブレイクから、スネアロールで落とす\n・硬く歪んだキックと裏拍のベース、短調が多め",
    aliases: &["ukhardcore"],
    genre: Some(Genre::UkHardcore),
    group: super::Group::Hardcore,
    seed_salt: 28,
    // 約 170 (docs/new_genres.md N3.14)。happy-hardcore・jcore・gabber の下端と重ねて繋がる
    bpm: (168.0, 176.0),
    family: Family::Dance,
    // 短調が多め (happy-hardcore の長調 8 割との違い)。明るさの設定では長調系も残す
    scales: &[
        (Scale::Minor, 0.6),
        (Scale::Major, 0.3),
        (Scale::Dorian, 0.1),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 0.95,
    themes: &[
        ("festival", 2.0),
        ("space", 2.0),
        ("fantasy", 1.5),
        ("adventure", 1.5),
    ],
    feel_energy: 0.7,
    theme: crate::compose::melody::ThemeDef {
        // 小節の頭を食う先取り (割り当ては類推。docs/melody.md 6.24)
        ahead: 0.6,
        // 半分ほどの曲は休符のあとから入る (docs/melody.md 6.23)
        rest_in: 0.7,
        style: &UK,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.7,
        line: crate::compose::melody::Line {
            arc: 0.9,
            gap_fill: 0.85,
        },
        stair: 0.85,
        climaxes: &[(0.5, 0.85), (0.5, 0.85), (0.25, 0.5)],
        // 句末の語尾の飾りは J-core より少なく、オクターブ跳躍が中心 (8 小節に 0.5 回以下。docs/genres/uk-hardcore.md 13 章、
        // 回答 7 通目)。跳躍できない句末だけ 16 分の駆け上がりに回る
        flourish: 0.2,
        flourish_oct: 1.0,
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
        // 2 小節の区切りの息継ぎの置き方 (docs/melody.md 6.29)
        breath: crate::compose::melody::Breath::MIX,
        // 区切りの前と最後のサビの山で、高い方へ広げる (docs/melody.md 6.30。割合は推測)
        lift_edge: 0.6,
        lift_peak: 0.9,
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::DropBreak,
        intro: (0.2, 0.5, 0.3),
        gap: 0.4,
        // ドロップの前はスネアロール + ライザーの吸い込みが主
        gap_fills: &[
            (GapFill::Snare, 0.6),
            (GapFill::Swell, 0.3),
            (GapFill::Kick, 0.1),
        ],
        long_swell: false,
        // 長いブレイクダウン (主題の提示、16 小節が主) → 長いビルド → アンセムのドロップ
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.15),
                (Arc::Rising, 0.1),
                (Arc::Epic, 0.45),
            ],
            verse16: 0.5,
            build16: 0.5,
            fake: 0.0,
            double: 0.35,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
            // ブレイクは最大 16 小節 (ユーザーの決定)
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            valleys: &[(Valley::Br16, 0.8), (Valley::Br8, 0.2)],
        }),
        intros: &[
            (IntroKind::DrumsFirst, 0.4),
            (IntroKind::Standard, 0.3),
            (IntroKind::FilterOpen, 0.3),
        ],
        outros: &[
            (OutroKind::BeatOnly, 0.4),
            (OutroKind::Strip, 0.3),
            (OutroKind::FilterClose, 0.3),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // ユーザーの仕様 (docs/genres/uk-hardcore.md 12 章): 8 分裏・16 分のローリングかオクターブの型が中心で、拍の裏で音が膨らむ
        // リバースベース風 (bass_rev2) は 1〜2 割。8 分裏のオクターブ跳躍 (bass_off_oct)・16 分のローリング (bass_roll)・
        // 16 分の裏の 2 連 (bass_techno)。4 分間隔だけの型 (bass_off_oct) は 1 つまで、16 分の裏 (bass_off16) は gabber・
        // happy-hardcore と分布を離すため主には使わない (bass_pattern_distribution)
        // (リバースベース風はヴァースの 4 回に 1 回・2 回目以降のドロップの密な型・イントロの 2 割だけ)
        bass: &["bass_off_oct", "bass_roll", "bass_techno", "bass_roll"],
        sparse: &["bass_roll", "bass_techno", "bass_roll", "bass_rev2"],
        dense: ("bass_rev2", "bass_roll"),
        fill: 0.4,
        accent_scale: 0.9,
        // 区切りのフィル: 推測: タムは使わない
        fills: &[
            ("fill", 0.45),
            ("fill_cut", 0.55),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("8th", 0.3), ("332", 0.35), ("stop", 0.35)],
        drums: Some([HAT16, HAT8, CLAP, OFF, &["perc_trance", "perc_trance2"]]),
        setup_bass: "bass_roll",
        // スーパーソーの和音: 2 分の再打 / 3+3+2 の付点 4 分 (ピアノのスタブは置かない)
        chords: &["uk_saw_hold", "uk_saw_332"],
        arp: &["arp_updown", "arp_up"],
        perc: &["perc_trance"],
        intro_bass: &[("bass_roll", 0.4), ("bass_off16", 0.4), ("bass_rev2", 0.2)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.55), ("slow", 0.3), ("push", 0.15)],
        colors: &[
            ("borrowed bVI-bVII", 0.4),
            ("secondary dominant", 0.3),
            ("dorian IV", 0.3),
        ],
        dim: 0.05,
        sus: 0.4,
        builds: &[
            // 1 つの型が 3 割以下 (build_progressions。drop loop は重みより多く出る)
            ("rising", 0.15),
            ("drop loop", 0.1),
            ("tonic pedal", 0.15),
            ("hold", 0.12),
            ("short loop", 0.12),
            ("accel", 0.12),
            ("subdominant hold", 0.12),
            ("descending", 0.12),
        ],
        inversion: None,
        hook_colors: 0.3,
        // 最後のドロップの前で半音・全音上げる (セクションの頭。happy-hardcore より少なく)
        lift: Lift::Chance(0.25),
        lift_semis: &[1, 2],
        lift_m3: false,
        away: 0.0,
        diatonic: false,
        iv_over_v: false,
        build_no_dim: true,
        sus_seven: false,
    },
    progs: ProgDef {
        // i–VI–III–VII ほか、トランス寄りの短調の循環 (docs/new_genres.md N3.14)
        minor: &[
            ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
            ("6 | 7 | 1 | 1", "6 | 7 | 5(maj) | 1"),
            ("1 | 7 | 6 | 7", "1 | 7 | 6 5(maj) | 1"),
            ("6 | 4 | 1 | 7", "6 | 4 | 7 | 1"),
        ],
        // vi–IV–I–V ほか
        major: &[
            ("6 | 4 | 1 | 5", "6 | 4 | 5 | 1"),
            ("1 | 5 | 6 | 4", "1 | 5 | 4 5 | 1"),
            ("4 | 1 | 5 | 6", "4 | 5 | 1 | 1"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Hardcore,
        // 定番のほかは、break と 909 のスネア・ハット (キックは主音に合わせるので替えない。docs/genres/uk-hardcore.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    None,
                    Some((DrumKit::Break, 1.15)),
                    Some((DrumKit::Break, 1.02)),
                    Some((DrumKit::Break, 1.02)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    Some((DrumKit::House, 1.26)),
                    Some((DrumKit::House, 0.85)),
                    Some((DrumKit::House, 0.85)),
                ],
            ),
        ],
        // キット hardcore の終点 56 Hz (MIDI 33.3) から主音へ (happy-hardcore と同じ)
        kick_tune: KickTune::Root(33.3),
        chimes: (12, 26.0, -2.0, 0.9, 0.35),
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(3.0),
                decay: Some(0.45),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(0.0),
                tone: Some(0.5),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Hat,
                kit: true,
                decay: Some(0.6),
                tone: Some(0.85),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser)],
            chord_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Phaser), Mo::Off],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Warm],
            textures: &[Tex::Clean, Tex::Clean, Tex::Warm],
        },
        lead_layers: None,
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.8,
            hat_vol: 0.15,
            hat_lp: 0.0,
            ohat_vol: 0.17,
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
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7、docs/genres/uk-hardcore.md の末尾の章)
        share: Some(&SHARE),
        chord_turn: Some(TurnDef {
            share: 0.7,
            track: "chords",
            bar4: &[(Turn::Push, 0.5), (Turn::Add, 0.5)],
            bar8: &[(Turn::Add, 0.4), (Turn::Push, 0.2), (Turn::Cut, 0.4)],
        }),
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
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.0,
        // 長いライザー (16 小節) を多めに
        long_rev: &[(16.0, 0.5), (8.0, 0.35), (4.0, 0.15)],
        rev_crash: 0.8,
        rev_kick: 0.3,
        uplift: true,
        impact: (0.7, 0.5),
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
        instruments: None,
        orch: None,
    },
    peak_tension: 1.0,
    space: Some(&SPACE),
    // 構成は表の雛形 (構成の回答 4 回目「1. UK Hardcore」。docs/genres/uk-hardcore.md 14 章)。ドロップ前の無音は 2 拍まで
    // (表では 1〜2 拍の無音)
    form_templates: FORMS,
    ..GenreDef::DEFAULT
};

/// ブレイクの鍵盤を FM のピアノ (エレピ / ベル) にする曲の割合 (12 章の仕様ではピアノありを 2〜3 割)
const PIANO: f64 = 0.25;

/// キックのハードクリップ (drive, ceiling, bias): rawstyle (3.0, 0.5, 0.1) より少し強く、gabber (4.0, 0.5, 0.08) より弱い
const KICK_CLIP: (f32, f32, f32) = (3.5, 0.5, 0.08);

/// キックの音作り (`Hooks::mixed`): キット hardcore (happy-hardcore と同じ軽いキック) をハードクリップで硬く潰し、
/// 胴 (≒ 150 Hz) と 2 kHz より上の歪みの倍音を持ち上げる (クリップだけでは低域が増えて 2〜8 kHz の割合はむしろ下がる)
fn mixed(b: &mut Builder, _: &Plan) {
    let t = b.tracks.iter_mut().find(|t| t.name == "kick").unwrap();
    t.fx.push(hardclip(KICK_CLIP.0, KICK_CLIP.1, KICK_CLIP.2));
    // 中域をもう 1 段歪ませる。1.8 kHz は主旋律の帯域なので引く (docs/genres/uk-hardcore.md 22 章)
    t.fx.extend(grind_kick(-1.0, -3.0, 1800.0));
    t.fx.push(fx!(Eq {
        mid: 2.0,
        mid_freq: 150.0,
        mid_q: 0.8,
        high: 10.0,
        high_freq: 2500.0
    }));
    // EQ で伸びた山を、フェーダーの後で -1.7 dBFS に切る (マスターのリミッタで曲ごと潰さない。docs/genres/uk-hardcore.md 21 章)
    t.fx.push(hardclip(1.0, 0.82 / t.volume, 0.0));
}

/// FM のピアノの曲の 8 割 (推測) は、ブレイクの主題を物理モデルのピアノで弾く (docs/genres/uk-hardcore.md 20 章)。
/// 倍率は元の音色と同じラウドネスになる値
fn finish(s: &mut Draft, p: &Plan) {
    let keys = s.tracks.iter().find(|t| t.name == "keys");
    let gain = match keys.map(|t| &t.inst) {
        Some(Instrument::Synth(x)) if x.preset == Some(Preset::FmEpiano) => 1.2,
        Some(Instrument::Synth(x)) if x.preset == Some(Preset::FmBell) => 1.05,
        _ => return,
    };
    piano::move_breaks(s, p, 0.8, gain);
}

/// 主旋律: スーパーソーのアンセム (1 小節 3〜6 音、4 分・2 分の長めの音が多い、上向きの弧)。
/// happy-hardcore の `HAPPY` (8 分が主) より音価が長く、2 小節の句を 4 つ組で返す
static UK: Style = Style {
    cells: &[
        "x---x---x---x-x-",
        "x-------x---x-x-",
        "x---x-x-x-------",
        "x--x--x---x-----",
        "x-x-x-------x---",
        "x-----x---x-x---",
    ],
    tails: &["x-------x-------", "x---x---x-------", "x--x--x---------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 5,
    lo: -3,
    hi: 7,
    p_app: 0.2,
    p_skip: 0.15,
    p_repeat: 0.08,
    max_run: 3,
    mutate: 0.25,
    bars: 2,
    pickup: 0.6,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.4), (4, 0.4), (6, 0.2)],
    // 8 小節目の終わりに 9 小節目へのアウフタクト (フィル・折り返し) を、主題にアウフタクトを付けるときは必ず置く
    // (12 章の仕様: 8 小節目は次の句へ盛り上げ、16 小節目は主音で解決する。前は 0.2 で、8 小節目はほぼ全部が
    // 5・2・3 度の長い音で止まっていた)
    pickup_mid: 1.0,
    contours: &[
        Contour::Arch,
        Contour::Rise,
        Contour::Wave,
        Contour::Descend,
        Contour::Valley,
    ],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Seq, Same, Tail],
        &[Same, Hook, Seq, Tail],
        &[Same, Tail],
    ],
    figures: &[
        (Figure::Line, 0.7),
        (Figure::Arp, 0.15),
        (Figure::Pedal, 0.05),
        (Figure::Repeat, 0.1),
    ],
    p_oct: 0.08,
    leap_long: 0.6,
    step: 0.75,
    motions: &[
        (M::Chord, 0.4),
        (M::Guide, 0.2),
        (M::Tension, 0.15),
        (M::Penta, 0.25),
    ],
    motion: M::Chord,
};

/// ヴァース: パッドを閉じ気味に、後半にアルペジオをフィルタで開いていく (和音のスタブは置かない)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 1200.0);
    if n > 8 {
        let h = a + n / 2;
        b.put("arp", p.kit.arp, h, e - h);
        b.sweep("arp", "filter.cutoff", h, e - h, 600.0, 3000.0);
    }
}

/// ドロップ: スーパーソーの和音を頭から、アルペジオは後半から (山のブロックがあればそこ。最後は頭から)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("chords", p.kit.chords, a, n);
    if climax != Some(a) {
        b.hold("pad", "filter.cutoff", a, 3000.0);
    }
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == Part::Drop)
        .is_some_and(|x| x.at == a);
    let la = if last {
        a
    } else {
        climax.map_or(a + n / 2, |c| c.min(a + n / 2))
    };
    b.put("arp", p.kit.arp, la, e - la);
    b.hold("arp", "filter.cutoff", la, 3500.0);
    // 最後のドロップは高域のパッドを山のブロック (共通の処理が置く 8 小節) の外にも重ね、全体で最も厚くする
    // (12.4 の 8 小節目のフィルで山の位置と繋ぎの FX の数が動き、共通の検査 climax_alignment の「最後のドロップが最も厚い」が
    // 17 / 20 → 15 / 20 になったため。前は FX の 1〜2 小節の差で決まっていた)
    if last && b.has("pad2") {
        let cb = climax.filter(|c| (a..e).contains(c)).unwrap_or(e);
        if cb > a {
            b.put("pad2", "pad", a, cb - a);
        }
        let ce = (cb + 8).min(e);
        if ce < e {
            b.put("pad2", "pad", ce, e - ce);
        }
    }
}

/// リードの候補: (重み, 音量)。スーパーソー / トランスのリード (スーパーソー + 1 オクターブ下)。
/// フーバー (90 年代のレイヴ・gabber の音) は使わない: 2000 年代はトランスのスーパーソーがレイヴの音に代わった
/// (docs/genres/uk-hardcore.md 11 章)
const LEADS: &[(Preset, f64, f32)] = &[
    // 雛形の型 2 (イントロの直後にリフのメイン) で 1k–5k の主役の差が基準ちょうど (-4.51 dB) になった曲があり、1 % 上げた
    // (lead_stands_out。docs/genres/uk-hardcore.md 14 章)。残響の共有で同じ曲が -4.82 dB になり、さらに 5 % (0.4 dB) 上げた (15 章)。
    // ドロップのディレイが元の値 (小さめ) で鳴るようになった分、もう 2 % 上げた
    (Preset::Supersaw, 0.5, 0.216),
    (Preset::TranceLead, 0.35, 0.202),
];

/// ベースの候補: (プリセット, 重み, 音量, 変え方)。先頭が定番。どれもチェーン (歪み・サイドチェイン) は同じで、
/// サインのサブを持つ。定番以外は低域を濁らせないよう 1 声・広がり 0 (docs/genres/uk-hardcore.md 18 章)
type Bass = (Preset, f64, f32, fn(&mut SynthParams));
const BASSES: &[Bass] = &[
    // 歪んだ saw 2 本のうなり (立ち上がり 15 ms)
    (Preset::Reese, 0.35, 0.3, |s| {
        adsr(s, 0.015, 0.1, 1.0, 0.015);
        (s.sub, s.filter.cutoff) = (0.4, BASS_CUT);
    }),
    // 裏の硬い saw: 頭を弾いてすぐ引く
    (Preset::HsOffBass, 0.25, 0.32, |_| {}),
    // ローリング: 暗い saw をフィルタの包絡で弾く (型「丸い / 硬い」も曲ごとに付く。`sound::uppers`)
    (Preset::TranceRollingBass, 0.2, 0.265, |_| {}),
    // 矩形: 中空で短い
    (Preset::HsOffBass, 0.1, 0.265, |s| {
        s.osc = Wave::Square;
        (s.sub, s.sustain) = (0.4, 0.3);
        (s.filter.cutoff, s.filter.env, s.filter.decay) = (600.0, 1.5, 0.05);
    }),
    // アシッド: レゾナンスで鳴く (歪ませると鳴きが前へ出て低域が下がるので、サインは多め)
    (Preset::TechnoAcid, 0.1, 0.3, |s| s.sub = 0.56),
];
/// ベースのカットオフ (曲ごとに 600〜900 Hz) の中央。候補のカットオフは同じ比で動かす
const BASS_CUT: f32 = 750.0;
/// 歪み ([`grind_bass`]) で増えた大きさを戻す倍率
const BASS_TRIM: f32 = 0.84;

const PATTERNS: &[(&str, &str)] = &[
    // スーパーソーの和音: 2 分の再打 (キックのポンプでうねる)
    ("uk_saw_hold", "[1 3 5 8]:2 [1 3 5 8]:2"),
    // 3+3+2 の付点 4 分
    ("uk_saw_332", "[1 3 5]:4. [1 3 5]:4. [1 3 5]:4"),
];

/// 音程のあるパートのトラック (`Hooks::tracks`)
fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "uk-sound");
    let lo = p.lead_oct;
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.85,
            mix: mix,
            predelay: 20.0,
            lowcut: 300.0,
            highcut: 8000.0
        })
    };
    let width = |amount: f32| fx!(Width { amount: amount });

    // ベース: 候補 ([`BASSES`]) から専用の乱数で選ぶ。
    // 定番は歪んだ saw の短いオフビート / ローリング (12 章の仕様。立ち上がりは前の 60 ms (リバースベース風に膨らむ) から 15 ms に。bass_rev2 の膨らみは強弱で付く)。1 オクターブ下のサインで胴
    let cut = (600.0 + 300.0 * rng.f()).round() as f32;
    let ws: Vec<(usize, f64)> = BASSES.iter().enumerate().map(|(i, c)| (i, c.1)).collect();
    let (pre, _, vol, shape) = *crate::compose::sound::timbre(
        "bass",
        BASSES,
        *Rng::new(p.seed, "preset:uk-hardcore:bass").weighted(&ws),
        |c| c.2,
    );
    b.track(
        "bass",
        synth(Some(pre), |s| {
            shape(s);
            s.glide = 0.0;
            s.filter.cutoff = (s.filter.cutoff * cut / BASS_CUT).round();
        }),
        vol * BASS_TRIM,
        0.0,
        [
            vec![
                fx!(Eq {
                    hp: 35.0,
                    mid: -2.0,
                    mid_freq: 300.0
                }),
                hardclip(2.5, 0.6, 0.0),
            ],
            grind_bass(4.0, 2.0, 700.0).into(),
            vec![fx!(Eq { lp: 4000.0 }), sidechain(4.0, 8.0, 1.0, 60.0)],
        ]
        .concat(),
        (Follow::Root, -2),
    );

    // パッド: 広いパッド (ブレイクの面・ドロップの下)
    let pad = *rng.pick(&[Preset::WarmPad, Preset::Pad]);
    b.track(
        "pad",
        synth(Some(pad), |_| {}),
        0.1,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0
            }),
            hall(0.35),
            duck("kick", 0.6, 0.6),
            width(1.9),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (山のブロックで重ねる)
    b.track(
        "pad2",
        synth(Some(Preset::AirPad), |s| s.voices = 6),
        0.065,
        0.1,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            duck("kick", 0.4, 0.6),
            width(1.9),
        ],
        (Follow::ChordNear, 1),
    );

    // 和音: スーパーソー (ユニゾン 7 まで。描画の負荷)。キックで深くポンプ
    b.track(
        "chords",
        synth(Some(Preset::Supersaw), |s| {
            adsr(s, 0.01, 0.5, 0.7, 0.2);
            (s.unison, s.detune) = (7, 0.24);
            s.filter.cutoff = 4000.0;
        }),
        0.075,
        -0.1,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            sidechain(8.0, 6.0, 1.0, 170.0),
            width(2.0),
        ],
        (Follow::ChordNear, 0),
    );

    // アルペジオ: トランスのプラック / プラック
    let (arp, arp_vol) = *rng.pick(&[(Preset::TrancePluck, 0.1f32), (Preset::Pluck, 0.11)]);
    b.track(
        "arp",
        synth(Some(arp), |s| {
            adsr(s, 0.001, 0.22, 0.0, 0.12);
            s.voices = 4;
        }),
        arp_vol,
        0.0,
        vec![
            fx!(Eq { hp: 350.0 }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.7
            }),
            sidechain(6.0, 4.0, 2.0, 140.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.35,
                mix: 0.2,
                lowcut: 400.0
            }),
        ],
        (Follow::Chord, 0),
    );

    // リード: スーパーソーのアンセム (専用の系列)
    let mut r = Rng::new(p.seed, "uk-lead");
    let ws: Vec<(usize, f64)> = LEADS.iter().enumerate().map(|(i, c)| (i, c.1)).collect();
    let (pre, _, vol) = *crate::compose::sound::timbre("lead", LEADS, *r.weighted(&ws), |c| c.2);
    let inst = synth(Some(pre), |s| {
        if pre == Preset::Supersaw {
            adsr(s, 0.004, 0.5, 0.8, 0.3);
            (s.unison, s.detune) = (7, 0.3);
            s.filter.cutoff = 6000.0;
        }
    });
    let chain = vec![
        fx!(Eq {
            hp: 250.0,
            mid2: 2.0,
            mid2_freq: 3000.0
        }),
        fx!(Drive {
            amount: 1.8,
            mix: 0.25
        }),
        sidechain(5.0, 4.0, 2.0, 150.0),
        fx!(Delay {
            time: 0.75,
            feedback: 0.3,
            mix: 0.18,
            lowcut: 400.0
        }),
        hall(0.2),
    ];
    b.track("lead", inst, vol, 0.0, chain, (Follow::None, lo));

    // オクターブ上の重ね: 細いスーパーソー
    b.track(
        "lead2",
        synth(Some(Preset::Supersaw), |s| {
            adsr(s, 0.006, 0.35, 0.6, 0.25);
            (s.unison, s.voices) = (5, 4);
            s.filter.cutoff = 4200.0;
        }),
        0.11,
        0.2,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            width(2.1),
            sidechain(5.0, 4.0, 2.0, 150.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの主題の提示): 4 曲に 1 曲は FM のピアノ (エレピ / ベル。パッドの面と重ねる。12 章の仕様)、ほかは
    // 柔らかいスーパーソー / ストリングスのレガート。ピアノは専用の系列 (前の `uk-keys` の引き方は変えない)
    // 音量は残響の共有で返りを絞った分 0.6 dB 上げた (melody_parts_per_genre。docs/genres/uk-hardcore.md 15 章)
    let mut pr = Rng::new(p.seed, "uk-piano");
    let (keys, keys_vol) = if !pr.chance(PIANO) {
        let keys = if Rng::new(p.seed, "uk-keys").chance(0.55) {
            synth(Some(Preset::Supersaw), |s| {
                adsr(s, 0.06, 0.8, 0.8, 0.6);
                (s.unison, s.voices) = (5, 6);
                s.filter.cutoff = 2500.0;
            })
        } else {
            synth(Some(Preset::StringLegato), |s| {
                adsr(s, 0.08, 0.6, 0.85, 0.5);
                s.voices = 4;
            })
        };
        (keys, 0.236)
    } else if pr.chance(0.5) {
        (crate::compose::sound::fm_epiano_keys(), 0.258)
    } else {
        let bell = synth(Some(Preset::FmBell), |s| {
            adsr(s, 0.002, 1.2, 0.15, 0.6);
            s.voices = 6;
        });
        (bell, 0.194)
    };
    b.track(
        "keys",
        keys,
        keys_vol,
        -0.1,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -2.0,
                mid2_freq: 2500.0
            }),
            width(1.8),
            fx!(Delay {
                time: 0.75,
                feedback: 0.35,
                mix: 0.2,
                lowcut: 400.0
            }),
            hall(0.4),
        ],
        (Follow::None, lo),
    );

    // ロングトーン: 合唱のパッド (ビルド)
    b.track(
        "vox",
        synth(Some(Preset::ChoirPad), |s| {
            adsr(s, 0.2, 0.7, 0.9, 0.6);
            s.voices = 4;
        }),
        // ブレイクダウン → ビルドでは鍵盤の主題の断片 (ロール) が主役になり、合唱が 4 dB 以内に寄った (lead_stands_out。
        // euphoric と同じ直し方。docs/genres/uk-hardcore.md 14 章)
        0.135,
        0.0,
        vec![fx!(Eq { hp: 300.0 }), hall(0.35)],
        (Follow::None, lo),
    );

    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

/// 残響の共有の値。`scale` は前のトラックのリバーブと残響の大きさを揃える倍率 (クラップ・スネアのような短い打音と、速いテンポのリード・鍵盤は、同じ量だと共有の方が 2〜5 dB 大きい)
/// パッドのリバーブは後ろのダッキングで残響ごと沈むので、`own` で自前に残す (共有すると尾が沈まない)
const SHARE: crate::compose::sound::space::ShareDef = crate::compose::sound::space::ShareDef {
    scale: &[
        ("clap", 0.58, 1.0),
        ("snare", 0.74, 1.0),
        ("lead", 0.75, 1.0),
        ("keys", 0.65, 1.0),
        ("keys_pno", 0.65, 1.0),
    ],
    own: &[("pad", "reverb")],
    // ブレイクの鍵盤と、ブレイク + ビルドの歌メロ (歌はビルドで戻る) の上の空気 (docs/genres/uk-hardcore.md の末尾)
    shimmer: &[
        ("keys", 0.4, &[crate::compose::Part::Break]),
        ("keys_pno", 0.4, &[crate::compose::Part::Break]),
        (
            "vox",
            0.4,
            &[crate::compose::Part::Break, crate::compose::Part::Build],
        ),
    ],
    ..crate::compose::sound::space::ShareDef::STD
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章)。型の表は多めの土台 (`SPACE_BUSY`)
const SPACE: SpaceDef = SpaceDef {
    at: &[
        (Part::Intro, 0.2),
        // 雛形 (2 回のブレイクとビルド) で変わり目の FX の付く境界が増えたので、ヴァース・アウトロの頭は控えめに (space_fx_targets)
        (Part::Verse, 0.1),
        (Part::Outro, 0.1),
        (Part::Build, 0.2),
        (Part::Break, 0.2),
    ],
    ..SPACE_BUSY
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 4 回目「1. UK Hardcore」の表のとおり)。32 小節のドロップは 16 + 16。各セクションの中身は以前の
/// 実装のまま (ブレイクのパッド + 主題の倍の音価の鍵盤、スーパーソーの和音、最後のドロップは頭からアルペジオと高域のパッド)。
/// ビルド → ドロップの無音は以前の `FormDef::gap` (0.4) の確率
const FORMS: &[FormTemplate] = &[
    // 型 1: トランス・ユーフォリック型 (約 80 %)
    FormTemplate {
        weight: 0.8,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ・ドライビング",
                bars: &[(16, 0.7), (32, 0.3)],
                energy: (3, 3),
                ..S
            },
            FormSec {
                part: Part::Verse,
                name: "ヴァース (メロディ導入)",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (3, 4),
                ..S
            },
            // キック・ベース抜き。パッドの和音 + 主題の静かな提示 (鍵盤、倍の音価)
            FormSec {
                part: Part::Break,
                name: "ブレイクダウン",
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルドアップ",
                bars: &[(8, 0.8), (16, 0.2)],
                energy: (4, 4),
                gap: 0.4,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            // キック抜き。主題を鍵盤とパッドで再演
            FormSec {
                part: Part::Break,
                name: "セカンド・ブレイク",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (2, 3),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルドアップ",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (4, 4),
                gap: 0.4,
                ..S
            },
            // 高域のアルペジオ・クラッシュの強化は以前の最後のドロップの処理 (頭からアルペジオ・高域のパッド・山のブロック)
            FormSec {
                part: Part::Drop,
                name: "メイン 2 (ラストサビ)",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            // リードを引き、ドラムとベースだけ
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                plays: Some(&[Kick, Bass, Hat, Clap, Fx]),
                ..S
            },
        ],
    },
    // 型 2: クラブ・リフ & ブレイク型 (約 20 %)。長いブレイクを抑え、リフで押し切る
    FormTemplate {
        weight: 0.2,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ",
                bars: &[(16, 0.8), (32, 0.2)],
                energy: (3, 4),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "リフ・セクション A",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイク",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (2, 2),
                ..S
            },
            FormSec {
                part: Part::Build,
                name: "ビルド",
                bars: &[(8, 0.8), (4, 0.2)],
                energy: (4, 4),
                gap: 0.4,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "リフ・セクション B (全開)",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            // キックとベースだけへ
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 3),
                plays: Some(&[Kick, Bass, Fx]),
                ..S
            },
        ],
    },
];
