//! ジャンル hard-techno の値 (登録簿の項目。docs/genres/hard-techno.md)
//!
//! ハードテクノ: 速い (145〜155 BPM)、歪んだ硬いキックと歪んだランブルが主役、鋭い裏のオープンハット、短く区切った展開
//! (ドロップ・ブレイクの短い区切り)。主題はレイヴのスタブ / フーバーのリフ (303 は使わない) を歪ませ、16 分のステップ型 LFO で
//! カットオフ・レゾナンスと歪みの掛かり (歪みの前の音量) を刻む。ドロップの主役は主音の 1 小節のスタブのループ (`stab_loop`) で、
//! 主題は最後のドロップまで取っておく (本場との照合。docs/genres/hard-techno.md 10 章)。
//! 土台は peaktime.rs (テクノのキット・ランブル・`tracks` で全トラックを作る形) と acid_techno.rs (ステップ型 LFO の深さの書き方)。
//! キックの歪みはキットを足さず、共通のキックのトラックのチェーンに drive と EQ を足す (`tracks`)

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KEEP, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Part, Perc, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex,
    TransitionDef, Valley, VaryDef,
};
use crate::compose::backing::turn_riff;
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::parts::hard_techno::clear_notes;
use crate::compose::sound::{delay, duck, fx, sidechain, step, synth};
use crate::compose::transition::{SPACE_BUSY, SpaceDef};
use crate::compose::{Builder, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{
    ChordBars, ChordProg, Clip, Draft, Follow, Instrument, NoteSeq, Placement, Pos,
};
use crate::synth::{DrumKind, DrumKit, ModDst, ModRoute, ModSrc, Preset};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("hard-techno"),
    label: "Hard Techno",
    blurb: "速く硬いテクノ (145〜155 BPM)\n・歪んだキックと、うなる低音のランブルが主役\n・鋭い裏拍のハットと、主音を短く刻む歪んだスタブの 1〜2 小節のループ (ディレイで飛ばす。旋律は少ない)\n・和音は主音にとどまり、ベースはドロップの後半から足す\n・8 小節ごとの短い区切りと、フィルターの開閉で展開する",
    aliases: &["hardtechno"],
    genre: Some(Genre::HardTechno),
    group: super::Group::Techno,
    seed_salt: 22,
    // docs/new_genres.md N3.8 の案どおり (出典は 145〜160 / 140〜160)
    bpm: (145.0, 155.0),
    family: Family::Dance,
    // 短調系だけ (N3.8)。明るさの設定ではリディア・長調・ミクソリディアも
    scales: &[
        (Scale::Minor, 0.5),
        (Scale::Phrygian, 0.4),
        (Scale::Dorian, 0.1),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor, Phrygian],
    // 1.2 から上げた: キックとランブルの組を揃えて下げた分 (`level_low`)、ビルドの終わりの山 (キック・スネアのロール・パッド) が
    // リミッタに届かない曲 (seed 52 で -1.64 dBFS) が出たので、マスターで戻す (docs/genres/hard-techno.md 9.5)。
    // 1.31 → 1.33: ドラムのキックを 4 倍のレートにして (docs/sound_issues_plan.md の P7)、seed 9 の山が -1.29 → -1.42 dBFS に下がった分
    master_volume: 1.33,
    themes: &[],
    feel_energy: 0.6,
    theme: crate::compose::melody::ThemeDef {
        // 頭のルートは置き換えない (4 度以上の動きが少ないジャンルで、`melody_quality` の下限を割る。docs/melody.md 6.23)
        off_root: 0.0,
        style: &HARD,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.7,
        },
        // 頭の小節のリズムを散らす型 (docs/melody.md 6.25): 3+3+3+3+4・拍の間の 3 連打・16 分の裏・3 つ組の間に 4 や 2 を挟む形。類推
        grids: &[
            "x-.x-.x-.x-.x-..",
            ".xxx....x-.x-...",
            ".xxx.x-.x-..x-..",
            "x.xx.x-..x-.x-..",
            ".x-.x-.x-..x-.x-",
            "x-x-.x-.x-..x-x-",
            "..x-.x-.x-..x-x-",
            "x-..x-.x-.x-x-..",
        ],
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        // 短い区切りの drop_break (区切りは 8 小節が主、最初のドロップは早い。N3.8)
        shape: super::Shape::DropBreak,
        // 曲としてのイントロはほぼ必ず置く (8 小節が主)。イントロ無しで 8 小節のヴァースの直後にビルドが来ると、セットアップの
        // ベースが予告する 2 つ目の根音 (次の 16 小節で主音と違う最初の根音) がビルドの IV・VI になり、次の頭の主音へ順次で
        // 戻らない (setup_bass_leads_into_next。ヴァースが 1 和音のペダルなので、ビルドの和音しか候補が無い)。
        // 無しは少しだけ (サビ頭で無しだと 9 小節目にドロップが来る。0 にすると共通の forms_variety_and_length の「イントロの長さ 3 通り」が落ちる)
        intro: (0.03, 0.77, 0.2),
        gap: 0.3,
        gap_fills: &[
            (GapFill::Kick, 0.5),
            (GapFill::Snare, 0.3),
            (GapFill::Swell, 0.2),
        ],
        long_swell: false,
        dance: Some(DanceForm {
            // 早いドロップ: サビ頭 (セットアップ 8 + イントロ 8 → 17 小節目に最初のドロップ) を 6 割。8 小節のイントロと合わせて
            // seed 1〜60 の 5 割強 (tests/genre/hard_techno.rs の hard_techno_early_drop)。残りはいまの形 (25 小節目以降)
            arcs: &[
                (Arc::Two, 0.12),
                (Arc::Three, 0.18),
                (Arc::Early, 0.6),
                (Arc::Rising, 0.1),
            ],
            verse16: 0.3,
            build16: 0.1,
            fake: 0.0,
            double: 0.35,
            tail_verse: 0.0,
            outro16: 0.5,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            // 落ちサビ (最後の山の前の静かな谷) を少し
            quiet: 0.1,
            // 谷は 8 小節 (キックを抜く短いブレイクか、キックを残すヴァース)。サビ頭の最初の谷はいつもヴァースなので、ほかの谷は
            // ブレイクを多めに (ヴァースばかりの曲は大きく、seed 1〜12 の音量のばらつきが 1.61 dB になった。基準 1.5)
            valleys: &[
                (Valley::Br8, 0.55),
                (Valley::Groove8, 0.25),
                (Valley::Br16, 0.2),
            ],
        }),
        intros: &[
            (IntroKind::DrumsFirst, 0.45),
            (IntroKind::Standard, 0.25),
            (IntroKind::FilterOpen, 0.2),
            (IntroKind::Teaser, 0.1),
        ],
        outros: &[
            (OutroKind::BeatOnly, 0.4),
            (OutroKind::Strip, 0.25),
            (OutroKind::FilterClose, 0.2),
            (OutroKind::Motif, 0.15),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // 低域はランブルが主役。ベースは 16 分のローリング (4 分間隔の型は使わない)
        bass: &["bass_roll16", "bass_roll16", "bass_off16", "bass_tech_roll"],
        sparse: &["bass_off16", "bass_roll16"],
        dense: ("bass_tech_roll", "bass_roll16"),
        fill: 0.2,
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
        // 鋭い裏のオープンハットは固定 (OFF)
        drums: Some([HAT16, HAT8, CLAP, OFF, KEEP]),
        setup_bass: "bass_off",
        // 和音のトラックはほぼ鳴らさない (2 小節に 1 発の短いスタブ。`tracks` で登録)
        chords: &[STAB],
        arp: &["arp_techno", "arp_oct", "arp_pedal"],
        perc: &["perc_techno", "perc_psy", "ride_eighths"],
        intro_bass: &[("bass_off", 0.5), ("bass_off16", 0.5)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[],
        colors: &[
            ("dorian IV", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        dim: 0.0,
        sus: 0.3,
        builds: &[
            ("tonic pedal", 0.26),
            ("hold", 0.24),
            ("drop loop", 0.2),
            ("short loop", 0.15),
            ("descending", 0.15),
        ],
        inversion: None,
        hook_colors: 0.4,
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
        // ドロップ (サビの素材 8 小節) は主音にとどまり、要所 (8 小節の最後の 1〜2 小節) だけ少し動かす (ユーザーの仕様
        // 2026-12-16 の 4)。主音から最初に離れる先は VII が主 (セットアップのベースが予告する 2 つ目の音が主音の 2 度下になり、
        // 次のセクションの頭の主音へ順次で戻る。共通の検査 setup_bass_leads_into_next)
        minor: &[
            ("1 | 1 | 1 | 1", "1 | 1 | 1 | 1"),
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
            ("1 | 1 | 1 | 1", "1 | 1 | 1 | 7"),
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 6"),
            ("1 | 1 | 1 | 1", "1 | 1 | 6 | 7"),
            ("1 | 1 | 1 | 1", "1 | 1 | 4 | 4"),
            ("1 | 1 | 1 | 7", "1 | 1 | 1 | 1"),
            ("1 | 1 | 1 | 1", "1 | 1 | 6 | 6"),
        ],
        major: &[
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
            ("1 | 1 | 1 | 1", "1 | 1 | 4 | 4"),
        ],
        // フリギア: 主音にとどまり、最後に b2 へ触れる (不穏な往復)
        phrygian: Some(&[
            ("1 | 1 | 1 | 1", "1 | 1 | 2 | 2"),
            ("1 | 1 | 1 | 1", "1 | 1 | 1 | 2"),
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
        ]),
        mixolydian: Some(&[
            ("1 | 1 | 1 | 1", "1 | 1 | 7 | 7"),
            ("1 | 1 | 1 | 1", "1 | 1 | 1 | 7"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Techno,
        // 定番 (techno) のほかは、今あるキットの一部の部品に替える (docs/genres/hard-techno.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::House, 0.78)),
                    None,
                    Some((DrumKit::House, 0.9)),
                    Some((DrumKit::House, 0.9)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    None,
                    None,
                    Some((DrumKit::Tr808, 1.08)),
                    Some((DrumKit::Tr808, 1.08)),
                ],
            ),
        ],
        kick_tune: KickTune::Root(31.35),
        // 余韻は 0.7 (他のジャンルは 1.0 前後): 速いテンポでは次のセクションの 2 拍目までの秒数が短く、上昇のチャイムの尾が残る
        // (wind_chime_is_smooth の「次の頭 -8 dB 以下」。1.0 では seed 14・75・115 が -6.3〜-7.7 dB)
        chimes: (8, 14.0, -9.0, 0.7, 0.3),
        // 最小限のパーカッション: 明るいライド / 低いリム / 短い低いタム
        percs: [
            Perc {
                kind: DrumKind::Ride,
                kit: true,
                decay: Some(0.6),
                tone: Some(0.6),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-3.0),
                tone: Some(0.4),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(-6.0),
                decay: Some(0.3),
                ..Perc::NONE
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[Mo::M(Motion::Phaser), Mo::M(Motion::Flanger), Mo::Off],
            chord_echoes: &[Echo::Eighth, Echo::Dotted, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Crush, Tex::Dark],
        },
        lead_layers: None,
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        // 鋭いハット: 明るく、裏のオープンハットを大きめ
        drum_mix: DrumMix {
            kick: 0.5,
            backbeat: Backbeat::Clap,
            hat_tone: 0.7,
            hat_vol: 0.25,
            hat_lp: 15000.0,
            ohat_vol: 0.3,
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
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7、docs/genres/hard-techno.md の末尾の章)
        share: Some(&SHARE),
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
        climax_shaker: true,
        intro_backbeat: true,
        lead_loops: true,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.5,
        long_rev: &[(4.0, 0.6), (8.0, 0.4)],
        rev_crash: 0.6,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.5, 0.0),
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
    space: Some(&SPACE),
    // 構成は表の雛形 (構成の回答 2 回目「6. Hard Techno」。docs/genres/hard-techno.md 14 章)。ヴァースは無い。
    // ドロップ前の無音は 2 拍まで (表では 1〜2 拍のキック抜きで、1 小節の無音は無い)
    form_templates: FORMS,
    ..GenreDef::DEFAULT
};

/// 2 小節に 1 発の短いスタブ (follow: chord。4 度を積んだ空虚な響き)
const STAB: &str = "ht_stab";

/// 主題のリフ (レイヴのスタブ / フーバーで弾く): 16 分の 3+3+2 や裏の食いを混ぜた 1 小節の型、音域は狭く (主音の 1 つ下から 6 度)。
/// 拍の頭の 8 分以上の音を 1 つは入れる (強拍の和音の音)
pub static HARD: Style = Style {
    cells: &[
        "x-.x-.x-..x-.x-.",
        "x-x-..x-.x-.x-..",
        ".x-.x-..x-.x-.x-",
        "x--.x--.x-.x-.x-",
        "x-..x-x-..x-x-..",
        "x-.xx-..x-.xx-..",
    ],
    tails: &["x-.x-.x-x-------", "x-x-..x-x-------", ".x-.x-..x-------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 5,
    p_app: 0.0,
    p_skip: 0.15,
    p_repeat: 0.15,
    max_run: 2,
    mutate: 0.5,
    bars: 2,
    pickup: 0.6,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.1,
    contours: &[Contour::Wave, Contour::Arch],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Same, Tail],
        &[Same, Same, Hook, Tail],
        &[Same, Hook, Fake, Hook],
    ],
    figures: &[
        (Figure::Pedal, 0.1),
        (Figure::Repeat, 0.05),
        (Figure::Line, 0.5),
        (Figure::Arp, 0.35),
    ],
    p_oct: 0.2,
    leap_long: 0.0,
    step: 0.5,
    motions: HARD_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

const HARD_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Chord, 0.4),
    (crate::compose::melody::Motion::Common, 0.3),
    (crate::compose::melody::Motion::Guide, 0.3),
];

/// 組み込みのプラグイン `hardclip` (electro_house.rs と同じ書き方)
fn hardclip(drive: f32, ceiling: f32) -> FxSpec {
    crate::compose::parts::rawstyle::hardclip(drive, ceiling, 0.0)
}

/// リフのステップ型 LFO の深さ (カットオフ オクターブ, レゾナンス, 歪みの前の音量)。ドロップで全開、最後のビルドで 0 から開く
const STEP_CUT: f32 = 1.0;
const STEP_RESO: f32 = 0.2;
const STEP_AMP: f32 = 0.5;

/// ドロップのリフ (`stab_loop`) のディレイの帰還と返しの量
const STAB_FB: f32 = 0.4;
const STAB_MIX: f32 = 0.3;

/// リフの音色の候補 (プリセット, 音量, 歪みの量): レイヴのスタブ / フーバー / パルスのリード
const RIFFS: &[(Preset, f32, f32)] = &[
    (Preset::TechnoStab, 0.26, 3.5),
    (Preset::HardHoover, 0.17, 2.5),
    (Preset::TechnoLead, 0.24, 3.0),
];

/// ビルドのロングトーン (`vox`) の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番 (docs/genres/hard-techno.md「vox と lead2」)
const VOXES: &[crate::compose::sound::Alt] = &[
    (Preset::TechnoVox, 0.5, 0.12, |s| {
        s.attack *= 1.3;
    }),
    (Preset::StringPad, 0.27, 0.188, |s| {
        (s.voices, s.attack, s.release) = (4, 0.12, 0.5);
        s.filter.cutoff = 1200.0;
    }),
    (Preset::ChoirPad, 0.23, 0.124, |s| {
        (s.voices, s.attack, s.release) = (4, 0.12, 0.5);
        (s.filter.cutoff, s.osc2_level) = (550.0, 0.08);
    }),
];

/// ハードテクノの音程のあるパートのトラックと、キックの歪み
pub fn tracks(b: &mut Builder, p: &Plan, ghost: bool) {
    let mut rng = Rng::new(p.seed, "hard-techno-sound");
    let lo = p.lead_oct;
    let src = if ghost { "kick_sc" } else { "kick" };
    let dt = *rng.pick(&[0.75, 0.75, 0.5]);
    let kick_tune = ((p.root as f32 - 31.35 + 6.0).rem_euclid(12.0) - 6.0).round();

    b.notes(STAB, "[1 4 8]:16 .:16 .:8 .:4 .:2 .:1");

    // キック: 共通のキック (キット techno) を drive で歪ませる (硬い頭)。曲ごとに歪みの量。2〜8 kHz が peaktime より 7 dB 前後大きい
    // (genre_sound_report のキック単体)。クリップで平らになる分、音量を下げる
    let kick_drive = (6.0 + 1.0 * rng.f()) as f32;
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "kick") {
        t.fx.push(fx!(Drive {
            amount: kick_drive,
            mix: 0.6
        }));
        // 頭を潰して矩形に近づけ (高い倍音)、3 kHz を持ち上げる
        t.fx.push(hardclip(1.5, 0.6));
        t.fx.push(fx!(Eq {
            mid2: 6.0,
            mid2_freq: 3000.0
        }));
        t.volume *= 0.65;
    }

    // ベース: 短いローリング (saw + サブを低いローパスで)。低域の芯はランブル
    b.track(
        "bass",
        synth(Preset::TechnoBass, |s| s.filter.cutoff = 260.0),
        0.18,
        0.0,
        vec![
            fx!(Drive {
                amount: 2.0,
                mix: 0.35
            }),
            fx!(Eq {
                hp: 38.0,
                mid: -3.0,
                mid_freq: 300.0
            }),
            sidechain(10.0, 8.0, 1.0, 80.0),
        ],
        (Follow::Root, -2),
    );

    // ランブル (peaktime と同じ作り: 長いキックのリバーブの残響だけ) を歪ませて低域の主役に。キックで深く下げて裏で膨らむ。
    // 全部の曲で使う。モノラル (リバーブの幅 0)
    let size = ((0.8 + 0.1 * rng.f()) * 100.0).round() as f32 / 100.0;
    let lp = (140.0 + 40.0 * rng.f()).round() as f32;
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
            fx!(Drive {
                amount: 3.0,
                mix: 0.8
            }),
            fx!(Eq {
                hp: 32.0,
                lp: lp,
                low: 2.0,
                low_freq: 70.0
            }),
            duck("kick", 0.95, 0.4),
        ],
        (Follow::None, 0),
    );

    // リフ (主旋律): 曲ごとにレイヴのスタブ / フーバー / パルスのリード。2 声 (ドロップのハモリ)。歪ませて、16 分のステップ型 LFO で
    // カットオフ・レゾナンスと歪みの前の音量 (歪みの掛かり) を刻む。303 は使わない
    // ponytail: 30 曲で TechnoLead 57 % (目安の 50 % をわずかに超える)。専用の系列に分けると 40 % になるが seed 1〜12 の音量のばらつきが
    // 1.5 dB を超えた (1.69)。この系列のまま
    let mut alt = Rng::new(p.seed, "preset:hard-techno");
    let (riff_p, riff_v, riff_d) = *alt.pick(RIFFS);
    let mut s = Preset::base(Some(riff_p));
    s.preset = Some(riff_p);
    s.voices = s.voices.max(2);
    if riff_p != Preset::HardHoover {
        (s.decay, s.sustain, s.release) = (0.25, 0.3, 0.1);
        // ユニゾンを左右に開いて厚く (レイヴのスタブの幅。トラックは中央のまま)
        (s.unison, s.detune, s.spread) = (3, 0.12, 0.8);
    }
    s.filter.reso = s.filter.reso.max(0.35);
    let (cut, _) = step::apply(
        &mut s,
        &mut Rng::new(p.seed, "step:lead"),
        STEP_CUT,
        STEP_RESO,
    );
    // 歪みの 16 分の刻み: 同じ段の値で音量 (歪みの前) を動かす。番号はカットオフ・レゾナンスの次
    debug_assert_eq!(cut + 2, s.mods.len());
    s.mods.push(ModRoute {
        src: ModSrc::Step,
        dst: ModDst::Amp,
        depth: STEP_AMP,
    });
    let mut chain = vec![fx!(Eq {
        hp: 180.0,
        mid2: 2.0,
        mid2_freq: 2500.0
    })];
    chain.push(fx!(Drive {
        amount: riff_d * (0.85 + 0.3 * alt.f() as f32),
        mix: 0.55
    }));
    // 左右逆相のコーラスで横に広げる (主役が中央だけだと曲の Side が足りない。stereo_width_and_mono)
    chain.push(fx!(Chorus {
        mix: 0.65,
        phase: 0.5
    }));
    chain.extend([
        fx!(Eq {
            lp: 11000.0,
            mid: -2.0,
            mid_freq: 400.0
        }),
        sidechain(4.0, 3.0, 5.0, 150.0),
        delay(dt, 0.35, 0.25, 400.0),
        fx!(Reverb {
            size: 0.75,
            mix: 0.15,
            predelay: 20.0,
            lowcut: 300.0,
            highcut: 6000.0
        }),
    ]);
    // ドロップのリフ (`stab_loop`、[`drop_riff`]): 主題と同じ音色・歪み・ステップ型 LFO。リバーブは付けない (共通の `sound_chains` の
    // リバーブの本数。主題と同時に鳴るのは最後のドロップだけ)。空間はピンポンのディレイで飛ばす: 付点 8 分か 16 分
    // (ユーザーの仕様 2026-12-16 の 1。曲ごとに専用の系列で選ぶ)、主題より少し多めに返す
    let stab_dt = *Rng::new(p.seed, "hard-techno-stab-delay").pick(&[0.75, 0.75, 0.25]);
    let riff_chain: Vec<FxSpec> = chain
        .iter()
        .filter(|f| f.name() != "reverb")
        .map(|f| {
            if f.name() == "delay" {
                delay(stab_dt, STAB_FB, STAB_MIX, 400.0)
            } else {
                f.clone()
            }
        })
        .collect();
    b.track(
        "stab_loop",
        Instrument::Synth(s.clone()),
        riff_v,
        0.0,
        riff_chain,
        (Follow::None, lo),
    );
    b.track(
        "lead",
        Instrument::Synth(s),
        riff_v,
        0.0,
        chain,
        (Follow::None, lo),
    );

    // アルペジオ (トランス風の 16 分のシーケンス): 金属的なプラック / FM のプラック / スタブ。左右に振る
    let (arp_p, arp_g) = *alt.pick(&[
        (Preset::TechnoFmPluck, crate::compose::sound::FM_PLUCK_GAIN),
        (Preset::TechnoPluck, 1.0),
        (
            Preset::TechnoPercStab,
            crate::compose::sound::PERC_STAB_GAIN,
        ),
    ]);
    b.track(
        "arp",
        synth(arp_p, |_| {}),
        0.12 * arp_g,
        0.0,
        vec![
            fx!(Eq { hp: 300.0 }),
            fx!(Drive {
                amount: 1.8,
                mix: 0.3
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 1.0
            }),
            sidechain(5.0, 4.0, 2.0, 120.0),
            delay(dt, 0.45, 0.25, 400.0),
        ],
        (Follow::Chord, 0),
    );

    // ドローン / パッド (広がり。暗いローパスをゆっくり揺らし、キックでポンプ)
    let (drone_p, drone_g) = *alt.pick(&[
        (Preset::TechnoDrone, 1.0),
        (
            Preset::TechnoPulseDrone,
            crate::compose::sound::PULSE_DRONE_GAIN,
        ),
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
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0,
                lp: 6000.0
            }),
            fx!(Reverb {
                size: 0.85,
                mix: 0.3,
                predelay: 30.0,
                lowcut: 200.0,
                highcut: 6000.0
            }),
            duck(src, 0.6, 0.9),
            fx!(Width { amount: 2.0 }),
        ],
        (Follow::ChordNear, 0),
    );

    // スタブ (2 小節に 1 発・ドロップの山の 1 発。歪ませた空虚な 4 度)
    let (stab_p, stab_g) = *Rng::new(p.seed, "preset:hard-techno:chords").pick(&[
        (Preset::TechnoStab, 1.0),
        (
            Preset::TechnoPercStab,
            crate::compose::sound::PERC_STAB_GAIN,
        ),
    ]);
    b.track(
        "chords",
        synth(stab_p, |_| {}),
        0.12 * stab_g,
        -0.15,
        vec![
            fx!(Eq {
                hp: 220.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            fx!(Drive {
                amount: 2.0,
                mix: 0.4
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            delay(dt, 0.5, 0.28, 400.0),
            fx!(Width { amount: 2.0 }),
        ],
        (Follow::Chord, 0),
    );

    // オクターブ上の重ね (最後のドロップ): プラック / FM のプラックを薄く
    let (l2_p, l2_g) = *Rng::new(p.seed, "preset:hard-techno:lead2").pick(&[
        (Preset::TechnoPluck, 1.0),
        (Preset::TechnoFmPluck, crate::compose::sound::FM_PLUCK_GAIN),
    ]);
    b.track(
        "lead2",
        synth(l2_p, |s| {
            s.filter.cutoff = 3000.0;
            s.decay = 0.2;
        }),
        0.16 * l2_g,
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
        synth(Preset::TechnoKeys, |s| s.filter.cutoff *= 0.8),
        0.28,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.4, 0.25, 400.0),
            fx!(Width { amount: 2.0 }),
            fx!(Reverb {
                size: 0.8,
                mix: 0.3,
                predelay: 20.0,
                lowcut: 250.0,
                highcut: 7000.0
            }),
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
            fx!(Eq {
                hp: 250.0,
                mid2: 2.0,
                mid2_freq: 3000.0
            }),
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

/// ランブルの大きさを揃え (peaktime と同じ基準。上げると中央の低域が増えて曲の Side / Mid が足りない)、そのあとキックと
/// ランブルの組の大きさを揃える (`Hooks::finish`)
fn finish(s: &mut Draft, _: &Plan) {
    crate::compose::parts::peaktime::level_rumble(s);
    level_low(s);
}

/// キックとランブルの組の大きさの目標 (`low_probe_db` + 曲の中でキックの鳴る割合 (dB)、dBFS)。
/// seed 1〜80 で曲全体の RMS が -15.4〜-14.4 dBFS になる値 (docs/genres/hard-techno.md 9.5)
const LOW_RMS: f64 = -18.1;

/// 低域の芯 (同じ tune で鳴るキックとランブル)
const LOW: [&str; 2] = ["kick", "rumble"];

/// キックとランブルだけを曲のテンポで 8 小節の 4 つ打ちで鳴らした後半 4 小節の RMS (dBFS。マスターを通さない)
fn low_probe_db(s: &Draft) -> Option<f64> {
    s.tracks.iter().find(|t| t.name == "kick")?;
    let bars = 8;
    let mut x = s.clone();
    x.bars = bars;
    x.tempo.truncate(1);
    x.meter.truncate(1);
    x.key.truncate(1);
    x.sections.clear();
    x.chords = vec![ChordProg {
        at: 1,
        prog: ChordBars::parse(&vec!["1"; bars as usize].join(" | ")).unwrap(),
    }];
    x.clips = [(
        "probe".to_string(),
        Clip {
            pickup: 0.0,
            notes: Some(NoteSeq::parse("x x x x").unwrap()),
            env: None,
            curve: Default::default(),
        },
    )]
    .into();
    x.tracks.retain(|t| LOW.contains(&t.name.as_str()));
    for t in &mut x.tracks {
        t.clips = vec![Placement {
            clip: "probe".into(),
            at: Pos::START,
            loops: bars,
            transpose: 0,
            octave: 0,
            follow: Follow::None,
            param: None,
            ahead: 0.0,
        }];
    }
    x.master.fx.clear();
    x.master.clips.clear();
    x.master.volume = 1.0;
    let pcm = crate::render(&x.lower().unwrap()).unwrap().pcm;
    let tail = &pcm[pcm.len() / 2..];
    let ms = tail.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / tail.len() as f64;
    Some(10.0 * ms.max(1e-20).log10())
}

/// 曲の中でキックの鳴る拍の割合 (0.5〜1)
fn kick_share(s: &Draft) -> f64 {
    let Some(k) = s.tracks.iter().find(|t| t.name == "kick") else {
        return 1.0;
    };
    let beats: f64 = k
        .clips
        .iter()
        .filter(|c| c.param.is_none())
        .filter_map(|c| Some(c.loops as f64 * s.clips.get(&c.clip)?.len()))
        .sum();
    (beats / (s.bars as f64 * 4.0)).clamp(0.5, 1.0)
}

/// キックとランブルの音量を、同じ倍率で、試しに鳴らして測った大きさで揃える (2 つの釣り合いは変えない)。
/// キックとランブルは主音に合わせた同じ tune (-6〜+6 半音) で鳴り、ランブルはキックの残響なので、2 つの重なりが tune・テンポ・
/// リバーブの組み合わせで強め合ったり打ち消し合ったりして、組の大きさが 4 dB ほど変わる (キック単体はクリップで揃っていて 1 dB ほど)。
/// これが曲全体の RMS のばらつきのいちばん大きな原因だった (D・E♭ の曲が小さく、G・B・C の曲が大きい)。次に大きいのはキックの
/// 鳴る割合 (ブレイクの長さ) なので、その分も目標に入れる。音量のオートメーション (ブレイク明けの立ち上がりなど) も同じ倍率に
fn level_low(s: &mut Draft) {
    let Some(db) = low_probe_db(s) else {
        return;
    };
    let db = db + 10.0 * kick_share(s).log10();
    let g = 10f32.powf(((LOW_RMS - db) / 20.0) as f32);
    let r4 = |v: f32| (v * 10000.0).round() / 10000.0;
    let mut scaled = vec![];
    for t in s
        .tracks
        .iter_mut()
        .filter(|t| LOW.contains(&t.name.as_str()))
    {
        t.volume = r4(t.volume * g);
        for pl in t
            .clips
            .iter_mut()
            .filter(|c| c.param.as_deref() == Some("volume"))
        {
            let name = format!("{}_{}", t.name, pl.clip);
            if let Some(c) = s.clips.get(&pl.clip)
                && !scaled.iter().any(|(n, _)| *n == name)
            {
                let mut c = c.clone();
                if let Some(e) = &mut c.env {
                    for p in &mut e.0 {
                        p.1 = r4(p.1 * g);
                    }
                }
                scaled.push((name.clone(), c));
            }
            pl.clip = name;
        }
    }
    s.clips.extend(scaled);
}

/// トラックの `step` → カットオフの mods の番号 (レゾナンス・音量はその次)
fn step_route(b: &Builder, track: &str) -> Option<usize> {
    let t = b.tracks.iter().find(|t| t.name == track)?;
    let Instrument::Synth(s) = &t.inst else {
        return None;
    };
    s.mods
        .iter()
        .position(|m| m.src == ModSrc::Step && m.dst == ModDst::Cutoff)
}

/// トラック `track` (主題 `lead` かリフ `stab_loop`) のステップ型 LFO の深さを `at` から `bars` 小節で from → to 倍 (0〜1) に。
/// `bars` 0 は `at` で固定
fn step_depth(b: &mut Builder, track: &str, at: u32, bars: u32, from: f32, to: f32) {
    let Some(i) = step_route(b, track) else {
        return;
    };
    let r3 = |x: f32| (x * 1000.0).round() / 1000.0;
    for (j, d) in [(i, STEP_CUT), (i + 1, STEP_RESO), (i + 2, STEP_AMP)] {
        let param = format!("mods.{j}.depth");
        if bars == 0 {
            b.hold(track, &param, at, r3(d * to));
        } else {
            b.ramp(track, &param, at, bars, r3(d * from), r3(d * to), false);
        }
    }
}

/// ヴァース: ドローンを開き、後半からアルペジオを閉じたフィルタから入れる (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let (a, n) = (s.at, s.bars);
    let half = n / 2;
    b.put("pad", "pad", a, n);
    b.sweep("pad", "filter.cutoff", a, n, 500.0, 2200.0);
    b.put("arp", k.arp, a + half, n - half);
    b.sweep("arp", "filter.cutoff", a + half, n - half, 600.0, 1800.0);
}

/// ドロップ: 16 小節のドロップは後半からアルペジオを足して開いていく (8 小節ごとに要素を足す。8 小節のドロップはキックと
/// ランブルとリフだけ)。主旋律の山 (最高音) が前半にあれば、その 8 小節から足す (共通の編曲のパーカッションと同じ。山の
/// ブロックを厚く: 共通の検査 climax_alignment。docs/genres/hard-techno.md 13 章)。山の頭に 1 発のスタブ (`Hooks::drop`)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, cb: Option<u32>) {
    let k = &p.kit;
    let e = s.end();
    let h = s.at + s.bars / 2;
    let h = p
        .peaks
        .get(&s.at)
        .map_or(h, |&c| h.min(s.at + (c - s.at) / 8 * 8));
    if s.bars >= 16 {
        b.put("arp", k.arp, h, e - h);
        b.sweep("arp", "filter.cutoff", h, e - h, 1500.0, 5000.0);
    }
    if let Some(c) = cb {
        b.put("chords", "chord_hit", c, 1);
    }
}

/// リフの出だしの度数の重み ([`turn_riff`]。型の中の度数だけ。配分は推測)
const RIFF_START: &[(i32, f64)] = &[(1, 0.4), (5, 0.3), (8, 0.3)];

/// ドロップのリフ (曲の主音とそのオクターブが主。和音が動いても主音のまま)。本場は旋律が少なく、短いスタブを句読点のように
/// 1〜2 小節で繰り返す (docs/genres/hard-techno.md 10 章、ユーザーの仕様 2026-12-16 の 1)。(名前, 譜面, 小節数)。
/// 1 小節の型: 16 分の 3+3 / 裏の 8 分 / 3+3+4 / 頭の 2 連 / 16 分の裏の食い (4 音) / 拍の裏の 2 発。
/// 2 小節の型: 2 小節目の前半は 1 小節目と同じで、後半だけ音程 (5 度・オクターブ) かリズムを変える。どれも 1 小節に 2〜4 音
const RIFF: &[(&str, &str, u32)] = &[
    ("ht_riff_33", "1:16 . . 1 . . 1 . . . . . . . . .", 1),
    ("ht_riff_off", ".:8 1 . . . 1 . 8", 1),
    ("ht_riff_334", "1:16 . . . . . 1 . . . 8 . . . . .", 1),
    ("ht_riff_pair", "1:16 1 . . . . . . 8 . . . . . . .", 1),
    ("ht_riff_sync", ".:16 . 1 . . 1 . . 1 . . 1 . . . .", 1),
    ("ht_riff_two", ".:16 . . 1 . . . . . . . 8 . . . .", 1),
    (
        "ht_riff_33_2",
        "1:16 . . 1 . . 1 . . . . . . . . . 1 . . 1 . . 1 . . . 5 . . . . .",
        2,
    ),
    ("ht_riff_off_2", ".:8 1 . . . 1 . 8 . 1 . . . 5 8 .", 2),
    (
        "ht_riff_pair_2",
        "1:16 1 . . . . . . 8 . . . . . . . 1 1 . . . . . . . . 8 . . 8 . .",
        2,
    ),
    (
        "ht_riff_sync_2",
        ".:16 . 1 . . 1 . . 1 . . 1 . . . . . . 1 . . 1 . . . 5 . . 1 . . .",
        2,
    ),
];

/// ブレイクの頭で 1 回だけ鳴らすスタブ (ディレイの残響を聴かせる)。後ろの 3 小節は休み (配置を 4 小節の区切りに揃える。
/// 共通の検査 four_bar_grid)
const ECHO: (&str, &str) = ("ht_stab_echo", "1:8 . . 8 . . . . .:1 . .");

/// ドロップのベース (`bass` の 16 分のローリング) の入れ方 (ユーザーの仕様 2026-12-16 の 3: 全ドロップで鳴らし続けず緩急を)
#[derive(Clone, Copy, PartialEq, Debug)]
enum DropBass {
    /// キック + ランブルだけ
    Off,
    /// 後半だけ足す
    Late,
    /// 全部
    Full,
}

/// ドロップのベースの入れ方の重み (最初のドロップ, 2 つ目以降)。割合は仕様に無いので仮の値 (憶測)
const BASS_FIRST: &[(DropBass, f64)] = &[(DropBass::Off, 0.4), (DropBass::Late, 0.6)];
const BASS_LATER: &[(DropBass, f64)] = &[
    (DropBass::Off, 0.2),
    (DropBass::Late, 0.5),
    (DropBass::Full, 0.3),
];

/// 主題 (長い旋律) をどのドロップに出すか (ユーザーの仕様 2026-12-16 の 2)。割合は仕様に無いので仮の値 (憶測)。
/// どのドロップにも出さない曲は構成の雛形の型 2 ([`no_theme`])
#[derive(Clone, Copy, PartialEq, Debug)]
enum Theme {
    /// 最後のドロップ (と、そこへ続くダブルドロップ) だけ
    Last,
    /// 最後のドロップと、ブレイク明けのドロップ
    AfterBreak,
}

const THEMES: &[(Theme, f64)] = &[(Theme::Last, 0.6), (Theme::AfterBreak, 0.4)];

/// 主題 (長い旋律) がどのドロップにも出ない曲 (ユーザーの仕様 2026-12-16 夜の 2「旋律なしを混ぜる」): 構成の雛形の型 2
/// (インダストリアル・パウンド型、約 25 %。ドロップの行の `plays` に主旋律が無い。docs/genres/hard-techno.md 14 章)。以前は
/// 専用の乱数で 3 割 (憶測) だった。主題はイントロ・アウトロの断片だけになり、ドロップはスタブのリフも鳴らさずキック・ランブル・
/// パーカッション・ノイズで押し切る ([`industrial_drops`])。共通の旋律・山の検査はこの曲を外す (`tests/common.rs` の `ANTI_END`)
fn no_theme(p: &Plan) -> bool {
    p.secs.iter().any(|s| {
        s.part == Part::Drop
            && s.tpl
                .and_then(|t| t.plays)
                .is_some_and(|x| !x.contains(&Lead))
    })
}

/// ドロップのリフ (`Hooks::mixed`): ドロップの全小節に、曲ごとに 1 つ選んだ 1〜2 小節のリフ ([`RIFF`]) を主音で
/// 繰り返す (トラック `stab_loop`)。主題 (`lead`・ハモリ・オクターブ上の `lead2`) は [`Theme`] で選んだドロップにだけ残す
/// (要素を後まで取っておく)。主題はビルド・ブレイクなどドロップ以外にも残る。ベースはドロップごとに [`DropBass`] で緩急を付ける
fn drop_riff(b: &mut Builder, p: &Plan) {
    let (name, text, len) = *Rng::new(p.seed, "hard-techno-riff").pick(RIFF);
    let (name, text) = &turn_riff(p, name, text, RIFF_START);
    let riff = b.notes(name, text);
    let drops: Vec<&Sec> = p.secs.iter().filter(|s| s.part == Part::Drop).collect();
    // 主題を残すドロップ: 最後のドロップと、そこへ続くダブルドロップ。ブレイク明け (ブレイクの後、ビルドを挟んでもよい) の
    // ドロップも残す型がある。残すドロップの直前に続くドロップも残す (ダブルドロップの前だけ外すと、続けて作った主題の
    // 後ろの頭が前の音を失って浮く。rawstyle の `anti_drops` と同じ理由)
    let theme = *Rng::new(p.seed, "hard-techno-theme").weighted(THEMES);
    let mut keep = vec![false; drops.len()];
    if let Some(l) = keep.last_mut() {
        *l = !no_theme(p);
    }
    if theme == Theme::AfterBreak && !no_theme(p) {
        for (i, d) in drops.iter().enumerate() {
            let j = p.secs.iter().position(|x| x.at == d.at).unwrap();
            let before = p.secs[..j]
                .iter()
                .rev()
                .find(|x| x.part != Part::Build)
                .map(|x| x.part);
            keep[i] |= before == Some(Part::Break);
        }
    }
    for i in (0..drops.len().saturating_sub(1)).rev() {
        if drops[i].end() == drops[i + 1].at && keep[i + 1] {
            keep[i] = true;
        }
    }
    let bare: Vec<(u32, u32)> = drops
        .iter()
        .zip(&keep)
        .filter(|x| !x.1)
        .map(|(d, _)| (d.at, d.end()))
        .collect();
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| ["lead", "lead2"].contains(&t.name.as_str()))
    {
        t.clips.retain(|c| {
            c.param.is_some() || !bare.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
    // 主題を外したドロップの直後のビルド (構成の雛形の型 1 のキック抜き) の主旋律のロール (直前の主旋律の断片を詰めたもの) も
    // 外す (鳴っていない主旋律の続きになる。docs/genres/hard-techno.md 14 章)
    let after: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|x| x.part == Part::Build && bare.iter().any(|&(_, e)| e == x.at))
        .map(|x| (x.at, x.end()))
        .collect();
    for t in &mut b.tracks {
        t.clips.retain(|c| {
            !crate::compose::stats::is_roll(&c.clip)
                || !after.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
    // ベース: セットアップの直後のドロップ (イントロ無し) と、ドロップに続くドロップは全部 (セットアップのベースの繋がり・
    // ダブルドロップの途中でベースが消えない)
    let mut rng = Rng::new(p.seed, "hard-techno-bass");
    for (i, s) in drops.iter().enumerate() {
        let w = if i == 0 { BASS_FIRST } else { BASS_LATER };
        let mode = *rng.weighted(w);
        let after_drop = i > 0 && drops[i - 1].end() == s.at;
        if p.secs.get(1).is_some_and(|x| x.at == s.at) || after_drop {
            continue;
        }
        match mode {
            DropBass::Off => {
                clear_notes(b, "bass", s.at, s.end());
                // 直後のビルド (型 1 のキック抜き) もベースを入れない (直前にベースの無いビルドはロールの間も鳴らさない。
                // 共通の編曲の決まり。ビルドの作曲はこのフックより前なので、ここで外す)
                if let Some(x) = p
                    .secs
                    .iter()
                    .find(|x| x.at == s.end() && x.part == Part::Build)
                {
                    clear_notes(b, "bass", x.at, x.end());
                }
            }
            DropBass::Late => clear_notes(b, "bass", s.at, s.at + s.bars / 2),
            DropBass::Full => {}
        }
    }
    // 型 2 (インダストリアル・パウンド) のドロップにはリフを置かない ([`industrial`])
    for s in drops.into_iter().filter(|s| !industrial(s)) {
        b.place(
            "stab_loop",
            Placement {
                clip: riff.clone(),
                at: Pos::bar(s.at),
                loops: s.bars / len,
                transpose: 0,
                octave: p.lead_oct,
                follow: Follow::None,
                param: None,
                ahead: 0.0,
            },
        );
    }
}

/// ブレイクの中身 (`Hooks::mixed`。ユーザーの仕様 2026-12-16 の 5): 共通のパッド (フィルタを開いていく) と後半の裏のハットに、
/// 頭のスタブ 1 発のディレイの残響 (帰還を上げる)、後半のライザー (ノイズ)、後半にキック無しのランブルを薄く残す「溜め」を足す
fn break_fill(b: &mut Builder, p: &Plan) {
    let echo = b.notes(ECHO.0, ECHO.1);
    for s in p.secs.iter().filter(|s| s.part == Part::Break) {
        let (a, n, e) = (s.at, s.bars, s.end());
        let h = a + n / 2;
        b.place(
            "stab_loop",
            Placement {
                clip: echo.clone(),
                at: Pos::bar(a),
                loops: 1,
                transpose: 0,
                octave: p.lead_oct,
                follow: Follow::None,
                param: None,
                ahead: 0.0,
            },
        );
        b.hold("stab_loop", "filter.cutoff", a, 1800.0);
        b.hold("stab_loop", "fx.delay.feedback", a, 0.7);
        b.hold("stab_loop", "fx.delay.mix", a, 0.45);
        // 頭のスタブ 1 発の残響だけテープ風に揺らす (リフのディレイは変えない。`drive` は途中から入れられないので無し)
        let (wow, flutter) = crate::compose::sound::TAPE_WEAK;
        b.hold("stab_loop", "fx.delay.wow", a, wow);
        b.hold("stab_loop", "fx.delay.flutter", a, flutter);
        let r = crate::compose::riser(b, n - n / 2);
        b.put("riser", &r, h, 1);
        b.sweep("riser", "fx.phaser.freq", h, e - h, 400.0, 6000.0);
        // ランブルはキックの残響なので、キックの無いブレイクでは押されずに伸びる。入力を絞って薄く
        b.put("rumble", "four", h, e - h);
        b.hold("rumble", "input", h, RUMBLE_HOLD);
        if e <= p.bars {
            b.hold("rumble", "input", e, 1.0);
            b.hold("stab_loop", "fx.delay.feedback", e, STAB_FB);
            b.hold("stab_loop", "fx.delay.mix", e, STAB_MIX);
            b.hold("stab_loop", "fx.delay.wow", e, 0.0);
            b.hold("stab_loop", "fx.delay.flutter", e, 0.0);
        }
    }
}

/// ブレイクの後半のランブルの入力の大きさ (仮の値。憶測)
const RUMBLE_HOLD: f32 = 0.35;

/// 主題とリフのカットオフとステップ型 LFO の深さ (`Hooks::mixed`): ドロップで開いて刻みを全開、ビルドで開いていき、谷は閉じて
/// 刻みを止める。リフ (ドロップだけで鳴る) はドロップの前半 (8 小節) でカットオフを開いていく (フィルタの開閉で展開する)
fn mixed(b: &mut Builder, p: &Plan) {
    drop_riff(b, p);
    industrial_drops(b, p);
    break_fill(b, p);
    for s in &p.secs {
        let (a, n) = (s.at, s.bars);
        match s.part {
            Part::Drop | Part::Riff => {
                b.hold("lead", "filter.cutoff", a, 2600.0);
                step_depth(b, "lead", a, 0, 1.0, 1.0);
                b.sweep("stab_loop", "filter.cutoff", a, n.min(8), 1300.0, 2600.0);
                step_depth(b, "stab_loop", a, 0, 1.0, 1.0);
            }
            Part::Build => {
                b.sweep("lead", "filter.cutoff", a, n, 700.0, 2600.0);
                step_depth(b, "lead", a, n, 0.0, 1.0);
            }
            _ => {
                b.hold("lead", "filter.cutoff", a, 1200.0);
                step_depth(b, "lead", a, 0, 0.0, 0.0);
            }
        }
    }
}

/// 構成の雛形の型 2 (インダストリアル・パウンド型) のドロップ: 行の `plays` が和音 (スタブ) を抜く。表では旋律や目立つ
/// スタブを避け、金属的なノイズと歪んだキック、打楽器の出し入れだけで進む形。(docs/genres/hard-techno.md 14 章)
fn industrial(s: &Sec) -> bool {
    s.part == Part::Drop
        && s.tpl
            .and_then(|t| t.plays)
            .is_some_and(|x| !x.contains(&Chords))
}

/// 型 2 のドロップの中身 (表にある細かい不規則なパーカッションと高域のノイズ FXを既存の部品で): パーカッションを 16 分の裏の
/// 不規則な型 (psytrance の `perc_psy` と同じ型) に替え、8 小節ごとの後半 4 小節にノイズのライザーを足す (4 小節の格子の上。
/// セクションの終わりに届くものは置かない: 境界の FX は共通の `space` に任せる)
fn industrial_drops(b: &mut Builder, p: &Plan) {
    let irr = b.notes("ht_perc_irr", ".:16 . x . . x@70 . x . . x . x@70 . x .");
    let riser = crate::compose::riser(b, 4);
    for s in p.secs.iter().filter(|s| industrial(s)) {
        let (a, e) = (s.at, s.end());
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "perc") {
            t.clips
                .retain(|c| c.param.is_some() || !(a..e).contains(&c.at.bar));
        }
        b.put("perc", &irr, a, e - a);
        for h in (a..e).step_by(8).map(|x| x + 4).filter(|&h| h + 4 < e) {
            b.put("riser", &riser, h, 1);
            b.sweep("riser", "fx.phaser.freq", h, 4, 400.0, 6000.0);
        }
    }
}

/// 残響の共有で自前に残すもの: スタブのピンポンのディレイ (曲ごとの専用の時間と、ブレイク・ドロップの後半で上げる帰還・返しがジャンルの音作り)
/// `scale` は前のトラックのリバーブと残響の大きさを揃える倍率 (クラップ・スネアのような短い打音と、速いテンポのリード・鍵盤は、同じ量だと共有の方が 2〜5 dB 大きい)
const SHARE: crate::compose::sound::space::ShareDef = crate::compose::sound::space::ShareDef {
    scale: &[
        ("clap", 0.58, 1.0),
        ("snare", 0.71, 1.0),
        ("lead", 0.7, 1.0),
        ("keys", 0.66, 1.0),
        ("chords", 1.0, 1.6),
    ],
    own: &[("stab_loop", "delay")],
    // 残響ごと沈むパッドも共有に (返りのダッキング)
    pump: 1.25,
    ..crate::compose::sound::space::ShareDef::STD
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 10 章)。型の表は 多めの土台 (`SPACE_BUSY`)
const SPACE: SpaceDef = SpaceDef {
    at: &[
        (Part::Intro, 0.4),
        (Part::Verse, 0.4),
        (Part::Outro, 0.4),
        (Part::Build, 0.4),
        (Part::Break, 0.4),
    ],
    ..SPACE_BUSY
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 型 2 のドロップの行で鳴らす役: キック・ベース (ランブル)・ハット・パーカッション・クラップ・FX だけ (表では旋律や目立つ
/// スタブを避ける。主旋律・スタブのリフ・和音・アルペジオを抜く。ユーザーの決定 2026-12-17。[`industrial`])
const NO_LEAD: &[crate::compose::form::Role] = &[Kick, Bass, Hat, Clap, Fx];

/// 構成の雛形 (構成の回答 2 回目「6. Hard Techno」の表のとおり)。32 小節のドロップは 16 + 16。各セクションの中身は以前の
/// 実装のまま (ドロップのスタブのループ・ブレイクのスタブの残響とライザー)。谷 → ドロップの無音は以前の `FormDef::gap` (0.3) の確率
const FORMS: &[FormTemplate] = &[
    // 型 1: レイヴ・ドライブ型 (約 75 %)
    FormTemplate {
        weight: 0.75,
        arc: Arc::Three,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ・パンピング",
                bars: &[(16, 0.7), (8, 0.3)],
                energy: (3, 4),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "レイヴ・リフ導入",
                bars: &[(16, 0.6), (32, 0.4)],
                energy: (4, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ショート・ブレイク",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (2, 3),
                // ドロップ前の無音はビルドの後だけ (以前の文法と同じ。静かなブレイクの後の無音は残響に埋もれて間にならない。
                // 共通の gap_keeps_tail_and_fills。docs/genres/hard-techno.md 14 章)
                gap: 0.0,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・レイヴ A",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            // キックを 4 小節抜いて、FX と主旋律の連打で盛り上げる: ビルド (スネアのロール・ライザー・主旋律のロール) からキックだけ抜く
            FormSec {
                part: Part::Build,
                name: "キック抜き (フェイク)",
                bars: &[(4, 0.6), (8, 0.4)],
                energy: (3, 3),
                plays: Some(&[Bass, Hat, Clap, Chords, Lead, Arp, Fx]),
                gap: 0.3,
                // 無音は 2 拍 (キックの無い上モノの残響が 1 拍では消えず間にならない。共通の gap_keeps_tail_and_fills)
                gap_beats: &[(2, 1.0)],
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・レイヴ B",
                bars: &[(32, 0.7), (16, 0.3)],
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
    // 型 2: インダストリアル・パウンド型 (約 25 %)。主旋律の無い曲 ([`no_theme`])
    FormTemplate {
        weight: 0.25,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "インダストリアル・イン",
                bars: &[(16, 0.8), (32, 0.2)],
                energy: (3, 3),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "ノイズ & パーカッション A",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (4, 5),
                plays: Some(NO_LEAD),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "テクスチャ・ブレイク",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (2, 2),
                // ドロップ前の無音はビルドの後だけ (ショート・ブレイクと同じ)
                gap: 0.0,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "フル・パウンド",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                plays: Some(NO_LEAD),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 1.0)],
                energy: (3, 3),
                ..S
            },
        ],
    },
];
