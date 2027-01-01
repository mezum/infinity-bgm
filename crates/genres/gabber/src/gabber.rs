//! ジャンル gabber (ガバ) の値 (登録簿の項目。docs/genres/gabber.md)
//!
//! 175〜190 BPM。主役は歪んだガバキック (キット `gabber`): 胴の tanh の後にハードクリップ → 中域を削り低域を上げる EQ →
//! もう一度ハードクリップ → 軽いビットクラッシュ ([`mixed`])。キックの尾は音程を持ってベースを兼ね、ドロップでは
//! コードの根音を追う (小節の途中では動かさない。docs/genres/gabber.md 11 章)。尾の長さはテンポに合わせて
//! 次のキックの手前で落とす ([`kick_decay`])。ビルドの終わりは 16 分のキックのロール (rawstyle の型を写す)。
//! 上物は旋律が少なく暗い (短調・フリギア): 主題はフーバー (または mainstream のスーパーソー) の短いリフ。ドロップは和音・パッドを
//! 置かず、キック + リフ + 裏のオープンハット。土台は rawstyle.rs (構成・`tracks` の形)、キットと終点は jcore.rs のガバ

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HarmonyDef, Hooks, IntroKind, KickTune, Lift, Mo, Motion, OFF,
    OutroKind, Perc, ProgDef, RhythmDef, SoundDef, Tease, Tex, TransitionDef, Valley, VaryDef,
};
use crate::compose::melody::{self, Contour, Figure, Op::*, Style};
use crate::compose::parts::rawstyle::{
    PITCH_PATTERNS, climax_layer, grind_bass, grind_kick, hardclip,
};
use crate::compose::sound::{adsr, drum, duck, fx, sidechain, step, synth};
use crate::compose::transition::{SPACE_BUSY, SpaceDef};
use crate::compose::{Builder, Part, Plan, Rng, Sec};
use crate::fx::FxSpec;
use crate::score::Follow;
use crate::score::Instrument;
use crate::score::Scale::{self, *};
use crate::synth::{DrumKind, DrumKit, Preset, SynthParams, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("gabber"),
    label: "Gabber",
    blurb: "歪んだキックで押し切る速いハードコア (175〜190 BPM)\n・矩形に近い歪んだキックの尾が、コードの根音を追ってベースを兼ねる\n・暗い短調で、フーバー (またはスーパーソー) の 2〜4 小節で回るリフ。ドロップの頭はリフを休ませキックだけで押すことも\n・裏のオープンハットに、盛り上げでライドと 16 分。短いブレイクは暗いパッドから、終わりにリフの予兆",
    aliases: &[],
    genre: Some(Genre::Gabber),
    group: super::Group::Hardcore,
    seed_salt: 25,
    // ユーザーの決定: gabber だけ 175〜190 (happy-hardcore 166〜176・jcore 164〜174 より速い。docs/new_genres.md N3.11)
    bpm: (175.0, 190.0),
    family: Family::Dance,
    // 暗い短調とフリギアだけ (peaktime・rawstyle と同じ暗いジャンルの例外。LIMITS)
    scales: &[(Scale::Minor, 0.5), (Scale::Phrygian, 0.5)],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor, Phrygian],
    // 1.02 → 1.08 (キックを 0.34 → 0.27 に下げた分の peak を戻す。RMS は約 0.5 dB 下がる。docs/genres/gabber.md 9 章)
    master_volume: 1.08,
    themes: &[("action", 3.0), ("space", 1.0), ("race", 1.0)],
    feel_energy: 0.8,
    theme: crate::compose::melody::ThemeDef {
        style: &GABBER,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        // 反復を向きに沿って平行移動しない (arc 0。リフは 2 小節・4 小節の同じ高さの繰り返し。ユーザーの仕様 2026-12-16 の 7)
        line: crate::compose::melody::Line {
            arc: 0.0,
            gap_fill: 0.7,
        },
        // 頭の小節のリズムを散らす型 (docs/melody.md 6.25): 3+3+2 とその並べ替えを、4 分の押しか隙間と組む。ジャンル固有の出典は無く類推
        grids: &[
            "x---x---.x-.x-x-",
            "x-.x-x-.x-x-....",
            "x-x-.x-.x---x---",
            "x-x-.x-.x-x-....",
            "x---x-x-.x-.x---",
            "x-----x-x-.x-...",
            "x---x---..x-x---",
            "x---x-.x-...x---",
        ],
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::DropBreak,
        intro: (0.2, 0.5, 0.3),
        gap: 0.4,
        // ドロップの前の溜めはスネアのロールとキックのロール
        gap_fills: &[
            (GapFill::Snare, 0.5),
            (GapFill::Kick, 0.4),
            (GapFill::Swell, 0.1),
        ],
        // ギャップが短い (1 拍以下) ので、吸い込みのリバースシンバルは半拍以上に
        long_swell: true,
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.4),
                (Arc::Three, 0.3),
                (Arc::Rising, 0.15),
                (Arc::Epic, 0.15),
            ],
            verse16: 0.4,
            build16: 0.25,
            fake: 0.0,
            double: 0.4,
            tail_verse: 0.2,
            outro16: 0.5,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.0,
            // 短いブレイク → キックのドロップ。キックを残す谷を多めに
            valleys: &[(Valley::Br8, 0.55), (Valley::Groove8, 0.45)],
        }),
        intros: &[
            (IntroKind::DrumsFirst, 0.6),
            (IntroKind::Standard, 0.2),
            (IntroKind::FilterOpen, 0.2),
        ],
        outros: &[
            (OutroKind::BeatOnly, 0.5),
            (OutroKind::Strip, 0.25),
            (OutroKind::FilterClose, 0.25),
        ],
        valleys: &[],
    },
    rhythm: RhythmDef {
        // ベースは補助 (低域の主役はキックの尾): 16 分の裏・ギャロップ。裏拍で膨らむリバースベース風 (`bass_rev2`) は
        // 変化を付けるギミックとして、ヴァースの 4 曲に 1 曲・イントロの 15 % だけ (ユーザーの仕様 2026-12-16 の 1。割合は憶測。
        // docs/genres/gabber.md 12 章)
        // (ギャロップを 3 曲に 1 曲にすると happy-hardcore の分布に近づく: 共通の検査 `bass_pattern_distribution`)
        bass: &["bass_off16", "bass_off16", "bass_off16", "bass_gallop16"],
        sparse: &["bass_off16", "bass_off16", "bass_off16", "bass_rev2"],
        // 2 回目以降のドロップで時々: 8 分の根音の連打で押す (ギャロップにすると happy-hardcore の分布に近づく)
        dense: ("bass_pump", "bass_off16"),
        fill: 0.3,
        accent_scale: 0.8,
        // 区切りのフィル: 推測: タムは使わない (キックの連打がフィルを兼ねる)
        fills: &[
            ("fill", 0.5),
            ("fill_cut", 0.5),
            ("fill_1", 0.5),
            ("fill_2", 0.2),
            ("fill_332", 0.3),
        ],
        accents: &[("stop", 0.5), ("8th", 0.3), ("332", 0.2)],
        // ハットは 8 分 (16 分の刻みは置かない)、裏のオープンハットが主
        drums: Some([HAT8, HAT8, CLAP, OFF, &["perc_tribal", "perc_tribal2"]]),
        setup_bass: "bass_off16",
        // 和音は 1 和音の暗い短いスタブだけ (ドロップには置かない)
        chords: &[STAB, STAB_OFF],
        arp: &["arp_updown", "arp_up"],
        perc: &["perc_tribal"],
        intro_bass: &[("bass_off16", 0.85), ("bass_rev2", 0.15)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.5), ("slow", 0.5)],
        colors: &[
            ("dorian IV", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        dim: 0.0,
        sus: 0.3,
        builds: &[
            ("tonic pedal", 0.2),
            ("drop loop", 0.22),
            ("short loop", 0.2),
            ("accel", 0.15),
            ("hold", 0.13),
            ("rising", 0.1),
        ],
        inversion: None,
        hook_colors: 0.4,
        // 転調しない (キックの音程の追従を単純に保つ)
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
        // 和音の停滞 (1 和音が長い。i のペダルに iv・VI・VII が時々)
        minor: &[
            ("1 | 1 | 1 | 1", "1 | 4 | 4 | 1"),
            ("1 | 1 | 6 | 6", "1 | 1 | 7 | 7"),
            ("1 | 4 | 4 | 1", "1 | 1 | 6 | 7"),
            ("1 | 1 | 3 | 3", "1 | 1 | 7 | 7"),
            ("1 | 6 | 1 | 6", "1 | 1 | 7 | 7"),
        ],
        major: &[
            ("1 | 1 | 4 | 4", "6 | 6 | 5 | 5"),
            ("6 | 6 | 4 | 4", "1 | 1 | 5 | 5"),
        ],
        // フリギア: 1 → ♭2 の往復 (不穏)
        phrygian: Some(&[
            ("1 | 1 | 1 | 2", "1 | 1 | 2 | 1"),
            ("1 | 2 | 1 | 2", "1 | 1 | 7 | 1"),
            ("1 | 1 | 2 | 2", "1 | 4 | 4 | 1"),
        ]),
        mixolydian: Some(&[
            ("1 | 1 | 7 | 7", "1 | 1 | 4 | 4"),
            ("1 | 7 | 4 | 1", "1 | 7 | 4 | 4"),
        ]),
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        kit: DrumKit::Gabber,
        // 定番 (gabber) のほかは、今あるキットの一部の部品に替える (docs/genres/gabber.md)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::House, 0.89)),
                    None,
                    Some((DrumKit::House, 0.81)),
                    Some((DrumKit::House, 0.8)),
                ],
            ),
        ],
        // キックの尾を曲の主音に (キットの終点 62 Hz から最短で)
        kick_tune: KickTune::Root(KIT_END_MIDI),
        chimes: (8, 18.0, -8.0, 1.0, 0.3),
        // タムは高め (キット gabber のタム 100 Hz を 4・7 半音上げて、120 Hz 未満をキックの尾に空ける)
        percs: [
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(4.0),
                decay: Some(0.4),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(-2.0),
                tone: Some(0.4),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(7.0),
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
            textures: &[Tex::Clean, Tex::Dark, Tex::Warm],
        },
        // リフのジャンルは主旋律の層を足さない
        lead_layers: None,
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            // キックが全体のエネルギーのほとんど。中央のキックが大きいと横の広がり (S/M) が足りないので rawstyle (0.4) より小さく。
            // 0.34 → 0.27: 潰したキックは RMS の大半で peak の 2〜3 割なので、キックを下げてマスターを上げると peak を保ったまま RMS が下がる
            kick: 0.27,
            backbeat: Backbeat::Clap,
            // ハットを明るくして高域 (master_highs) を保つ
            hat_tone: 0.85,
            hat_vol: 0.18,
            hat_lp: 0.0,
            // 裏のオープンハットが主 (ハットより大きく)
            ohat_vol: 0.3,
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
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7、docs/genres/gabber.md の末尾の章)
        share: Some(&SHARE),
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
        long_rev: &[(8.0, 0.5), (4.0, 0.5)],
        rev_crash: 0.6,
        rev_kick: 0.4,
        uplift: true,
        // サブドロップは少なく (低域はキックの尾が占める)
        impact: (0.8, 0.3),
        downlift: true,
        chimes: (0.05, 0.1),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: Some(rework),
        arranged: None,
        mixed: Some(mixed),
        finish: None,
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        instruments: None,
        orch: None,
    },
    space: Some(&SPACE),
    // 構成は表の雛形 (構成の回答 3 回目「5. Gabber」。docs/genres/gabber.md 14 章)。セットアップはドラムのまま
    // (キックで始まるジャンル)。ドロップ前の無音は 2 拍まで (表に 1 小節の無音は無い)
    form_templates: FORMS,
    ..GenreDef::DEFAULT
};

/// キット gabber のキックの終点 (62 Hz) の MIDI の高さ (jcore の `GABBER_END` と同じ)
pub const KIT_END_MIDI: f32 = 35.1;

/// キックの 2 段のハードクリップ (drive, ceiling, bias): 1 段目は rawstyle より強く潰し、EQ の後の 2 段目で矩形に近づける
const KICK_CLIP: (f32, f32, f32) = (4.0, 0.5, 0.08);
const KICK_CLIP2: (f32, f32, f32) = (2.0, 0.6, 0.0);

/// 暗いスタブの clip の名前 (2 小節に 1 発 / 8 分裏の 2 発。follow: chord)
const STAB: &str = "gb_stab";
const STAB_OFF: &str = "gb_stab_off";

/// 終点 `end` (MIDI) のキットで、主音 `root` から `semis` 半音の高さにキックの尾を合わせる音程 (半音、-6〜+5)。
/// rawstyle の `kick_tune` の終点を引数にしたもの (uk-hardcore はキット hardcore の終点で使う)
pub fn kick_tune_at(end: f32, root: i32, semis: i32) -> f32 {
    ((root + semis) as f32 - end + 6.0).rem_euclid(12.0).round() - 6.0
}

/// テンポに合わせたキックの減衰の倍率: キット gabber の尾 (120 Hz 未満 -20 dB まで 270 ms) を 1.1 倍に伸ばし (尾がベースを兼ねる)、
/// 速いテンポほど短くして 1 拍の 8〜9 割に収める (尾が次のキックに重なって低域が飽和しない。`gabber_kick_tail`)
pub fn kick_decay(bpm: f64) -> f32 {
    (1.1 * 175.0 / bpm * 100.0).round() as f32 / 100.0
}

/// キックの音作り: 胴の tanh → ハードクリップ → 中域 (≒ 600 Hz) を削り低域を上げる EQ → もう一度ハードクリップ →
/// 中域を歪ませる段 ([`grind_kick`]) → ビットクラッシュ (ガバの「909 を潰して中域を削り、もう一度歪ませる」の縮小版)。尾の長さ ([`kick_decay`])・音程 ([`kick_pitch`])
fn mixed(b: &mut Builder, p: &Plan) {
    let t = b.tracks.iter_mut().find(|t| t.name == "kick").unwrap();
    if let Instrument::Drum(d) = &mut t.inst {
        d.decay = kick_decay(p.bpm);
    }
    t.fx.push(hardclip(KICK_CLIP.0, KICK_CLIP.1, KICK_CLIP.2));
    t.fx.push(fx!(Eq {
        low: 3.0,
        low_freq: 90.0,
        mid: -4.0,
        mid_freq: 600.0,
        mid_q: 0.8
    }));
    t.fx.push(hardclip(KICK_CLIP2.0, KICK_CLIP2.1, KICK_CLIP2.2));
    // 中域をもう 1 段歪ませる (docs/genres/gabber.md 18 章)
    t.fx.extend(grind_kick(2.0, 2.0, 1200.0));
    t.fx.push(fx!(Crush {
        bits: 8.0,
        downsample: 1.0,
        mix: 0.25
    }));
    kick_pitch(b, p, KIT_END_MIDI, "gb_tune");
    climax_layer(b, p);
    let bare = bare_heads(p);
    let mut entry = Rng::new(p.seed, "gabber-entry");
    for &(a, z) in &bare {
        strip(b, a, z);
        // リフが戻る直前の 4 小節にノイズのライザー (声ネタの代わりの FX。声は作らない)
        let r = b.notes("riser4", "x:15b");
        b.put("riser", &r, z - 4, 1);
        b.sweep("riser", "fx.phaser.freq", z - 4, 4, 400.0, 6000.0);
        entry_cue(b, z, &mut entry);
    }
    // ブレイク: パッドと環境音 (落ちるノイズ) が中心で、旋律 (鍵盤の主題) は最後の 4 小節だけ (リフの予兆)
    for s in p
        .secs
        .iter()
        .filter(|s| s.part == Part::Break && s.bars > 4)
    {
        strip(b, s.at, s.end() - 4);
    }
    drop_hats(b, p, &bare);
}

/// リフが戻る小節 `z` の直前の合図 (ユーザーの仕様 2026-12-16 夜の 1。ライザーと併用): 直前の 1〜2 拍のキック抜き、
/// 1 小節前の低い予告音 (リフの音色でコードの根音 → オクターブか 5 度の 2 音、2・3 拍目。4 拍目はリフの弱起と重ならないよう空ける)、または両方。キックを抜く拍も
/// ライザー・ハット・ベースは鳴るので全体は無音にならない。割合は憶測。乱数は専用の系列 (ドロップごとに必ず 3 回引く)
fn entry_cue(b: &mut Builder, z: u32, rng: &mut Rng) {
    let (k, gap2, fifth) = (rng.f(), rng.chance(0.5), rng.chance(0.5));
    let (kick, mut tease) = (k < 0.65, k >= 0.35);
    if kick {
        let gap = if gap2 {
            b.notes("gb_kick_gap2", "x:4 x .:2")
        } else {
            b.notes("gb_kick_gap1", "x:4 x x .:4")
        };
        // 4 つ打ちでない小節 (アクセントなど) は抜かずに予告音へ
        tease |= !b.replace_bar("kick", z - 1, &gap, &["four", "gb_kick_8"]);
    }
    if tease {
        let c = if fifth {
            b.notes("gb_tease5", ".:1 .:1 .:1 .:4 1:8 .:8 5:8 .:8 .:4")
        } else {
            b.notes("gb_tease8", ".:1 .:1 .:1 .:4 1:8 .:8 8:8 .:8 .:4")
        };
        let lo = b.defaults.get("lead").map_or(0, |d| d.1);
        b.place(
            "lead",
            crate::score::Placement {
                clip: c,
                // 4 小節の clip (3 小節の休み + 予告音) を区間の最後の 4 小節に置く (配置の連なりを 4 小節の格子に揃える:
                // 共通の検査 four_bar_grid)
                at: crate::score::Pos::bar(z - 4),
                loops: 1,
                transpose: 0,
                octave: lo - 1,
                follow: Follow::Chord,
                param: None,
                ahead: 0.0,
            },
        );
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "lead") {
            t.clips.sort_by(|x, y| {
                (x.at.bar, x.at.beat)
                    .partial_cmp(&(y.at.bar, y.at.beat))
                    .unwrap()
            });
        }
    }
}

/// 旋律のトラック (ドロップの頭の旋律の無い区間・ブレイクの前半で外す)
const MELODIC: &[&str] = &["lead", "lead2", "arp", "keys", "vox"];

/// 旋律の無いドロップの頭の区間を入れる割合 (最後でない本当のドロップごと)。ユーザーの仕様 (2026-12-16) の「ときどき〜よくある」を
/// 仮にドロップの半分ほどに (最後のドロップは除くので、最後でないドロップの 8 割) — 憶測
const BARE: f64 = 0.8;

/// ドロップの頭の旋律の無い区間 (開始小節, 終わりの次の小節): 最後でない本当のドロップの 8 割で、頭の 4 小節
/// (8 小節のドロップ)・4 か 8 小節 (16 小節)・4 か 8 小節・まれにその倍 (32 小節)。リフを休ませてキックだけで押し、戻ったときに効かせる。
/// 最後のドロップは主旋律の山 (共通の検査 `climax_alignment`) なので外さない。乱数は専用の系列 (ドロップごとに必ず 3 回引く)
/// 構成の雛形の 32 小節のドロップ (16 + 16 の 2 セクション) は 1 つのドロップとして頭だけ (後半の頭で旋律を切ると、前半の
/// 終わりのリフの音が宙に浮く。docs/genres/gabber.md 14 章)
fn bare_heads(p: &Plan) -> Vec<(u32, u32)> {
    let mut rng = Rng::new(p.seed, "gabber-bare");
    let mut real: Vec<(u32, u32)> = vec![];
    for s in p.secs.iter().filter(|s| s.part == Part::Drop) {
        // 直前のセクションが同じ雛形の行のドロップ (32 小節の後半)
        let half2 = p.secs.iter().any(|x| {
            x.part == Part::Drop
                && x.end() == s.at
                && x.tpl.zip(s.tpl).is_some_and(|(t, u)| std::ptr::eq(t, u))
        });
        match real.last_mut() {
            Some(r) if half2 => r.1 += s.bars,
            _ => real.push((s.at, s.bars)),
        }
    }
    // 最後のドロップ (セクション) だけ外す: 最後の 32 小節の山は前半の頭に区間が入りうる (以前のダブルドロップと同じ)
    let last = p.secs.iter().rfind(|s| s.part == Part::Drop).map(|s| s.at);
    real.iter()
        .filter_map(|&(at, bars)| {
            let (on, long, rare) = (rng.chance(BARE), rng.chance(0.5), rng.chance(0.2));
            let len = match bars {
                0..=7 => return None,
                8..=15 => 4,
                16..=31 => 4 * (1 + long as u32),
                // 32 小節 (雛形の山は多くが 32 小節): 4 か 8 小節、まれにその倍 (docs/genres/gabber.md 14 章。以前は 8 かまれに 16)
                _ => 4 * (1 + long as u32) * (1 + rare as u32),
            };
            (on && Some(at) != last).then_some((at, at + len))
        })
        .collect()
}

/// 区間 [from, to) に頭のある旋律の配置 ([`MELODIC`]) を外す。区間をまたいで繰り返す配置は、区間の後ろから始まるように詰める
fn strip(b: &mut Builder, from: u32, to: u32) {
    let clips = &b.clips;
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| MELODIC.contains(&t.name.as_str()))
    {
        let mut out = vec![];
        for mut c in std::mem::take(&mut t.clips) {
            if c.param.is_some() || c.at.bar < from || c.at.bar >= to {
                out.push(c);
                continue;
            }
            let len = (clips[&c.clip].body_len() / 4.0).round() as u32;
            if len > 0
                && c.at.beat == 1.0
                && (to - c.at.bar).is_multiple_of(len)
                && c.at.bar + c.loops * len > to
            {
                c.loops -= (to - c.at.bar) / len;
                c.at.bar = to;
                out.push(c);
            }
        }
        t.clips = out;
    }
}

/// ドロップのハットとライド: ハットは 8 分 (共通の編曲の 16 分を差し替える)、盛り上げの 16 分 (16 分の裏は弱く。BPM が高いので
/// 詰まらないように) とライドの 8 分 (裏を強く) の入る所はドロップごとに引く (ユーザーの仕様 2026-12-16 夜の 2。割合は憶測):
/// - ライド: 頭に旋律の無い区間 (`bare`) があればリフと同時に入る (ハットの密度がリフと一緒に上がる。仕様の 1)。ほかは
///   最後のドロップは頭から 6 割・後半から 4 割、2 回目以降のドロップは頭から 5 割・残りは 16 小節以上なら後半から、1 回目は後半から
/// - 16 分: 最後のドロップの終盤の 8 小節 (32 小節のドロップでも 8 小節だけ)。最後でない 2 回目以降の 16 小節以上のドロップの 3 割でも
///   終盤の 8 小節 (最後のドロップを 4 小節だけにする型は、曲の peak が下がって `gabber_loudness` に当たった)
///
/// 乱数は専用の系列 `gabber-hats` (ドロップごとに必ず 2 回引く)
fn drop_hats(b: &mut Builder, p: &Plan, bare: &[(u32, u32)]) {
    let mut rng = Rng::new(p.seed, "gabber-hats");
    let h16 = b.notes(
        "gb_hat16",
        "x:16 x@45 x x@45 x x@45 x x@45 x x@45 x x@45 x x@45 x x@45",
    );
    let real: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop)
        .map(|s| (s.at, s.end()))
        .collect();
    let last = real.last().map(|x| x.0);
    let is_hat = |c: &str| {
        c == "sixteenths" || super::HAT8.contains(&c) || crate::compose::rhythm::HAT16.contains(&c)
    };
    for (i, &(a, e)) in real.iter().enumerate() {
        let (x, y) = (rng.f(), rng.f());
        let is_last = Some(a) == last;
        let mid = a + (e - a) / 2;
        let h = if is_last {
            e - 8.min(e - a)
        } else if i > 0 && e - a >= 16 && x < 0.3 {
            e - 8
        } else {
            e
        };
        // 旋律の無い区間がこのドロップで終わるか、前半 (32 小節の山の前半) で終わってこのドロップの頭からリフが戻る
        let r = if let Some(&(_, z)) = bare.iter().find(|q| q.0 == a || q.1 == a) {
            z
        } else if is_last {
            if y < 0.6 { a } else { mid }
        } else if i > 0 && y < 0.5 {
            a
        } else if e - a >= 16 {
            mid
        } else {
            e
        };
        // 差し替える刻みが覆っていた小節
        let mut covered = std::collections::BTreeSet::new();
        let clips = &b.clips;
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "hat") {
            t.clips.retain(|c| {
                let hit = c.param.is_none() && (a..e).contains(&c.at.bar) && is_hat(&c.clip);
                if hit {
                    let len = (clips[&c.clip].body_len() / 4.0).round().max(1.0) as u32;
                    covered.extend(c.at.bar..(c.at.bar + c.loops * len).min(e));
                }
                !hit
            });
        }
        for bar in covered {
            b.put("hat", if bar < h { "eighths" } else { &h16 }, bar, 1);
        }
        b.put("ride", "ride_eighths", r, e - r);
    }
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "hat") {
        t.clips.sort_by(|x, y| {
            (x.at.bar, x.at.beat)
                .partial_cmp(&(y.at.bar, y.at.beat))
                .unwrap()
        });
    }
}

/// キックの尾の音程 (`tune` のオートメーション。clip の名前は `<prefix>_…`): ドロップはコードの根音を追い (ベースラインに
/// 沿って変わる。拍ごとに旋律を弾く rawstyle のクライマックスの型は使わない。docs/genres/gabber.md 11 章)、ビルドの最後の
/// 4 小節は主音から 7 半音上げていく。ほかのセクションは主音。オートメーションは 4 小節の格子の上
pub fn kick_pitch(b: &mut Builder, p: &Plan, end: f32, prefix: &str) {
    let base = kick_tune_at(end, p.root, 0);
    let pat = PITCH_PATTERNS[0];
    let r2 = |x: f32| (x * 100.0).round() / 100.0;
    for s in &p.secs {
        match s.part {
            Part::Drop => {
                for blk in (s.at..s.end()).step_by(4) {
                    let mut v = vec![];
                    for bar in blk..(blk + 4).min(s.end()) {
                        let deg =
                            crate::compose::rhythm::root_degree(&p.chords[(bar - 1) as usize])
                                .unwrap_or(1);
                        let half = ((bar - s.at) % 2 * 4) as usize;
                        v.extend(
                            pat[half..half + 4]
                                .iter()
                                .map(|&st| kick_tune_at(end, p.root, p.scale.semis(deg - 1 + st))),
                        );
                    }
                    let mut text: Vec<String> = v
                        .iter()
                        .enumerate()
                        .map(|(j, x)| format!("{j}={x} {j}.99={x}"))
                        .collect();
                    text.push(format!("{}={}", v.len(), v[v.len() - 1]));
                    let name = format!(
                        "{prefix}_{}",
                        v.iter()
                            .map(|x| x.to_string())
                            .collect::<Vec<_>>()
                            .join("_")
                    );
                    let c = b.env(&name, &text.join(" "), false);
                    b.auto("kick", &c, blk, "tune");
                }
            }
            Part::Build => {
                let from = s.end() - 4.min(s.bars);
                let top = r2(base + 7.0);
                let c = b.env(
                    &format!("{prefix}_roll_{base}"),
                    &format!("0={base} 8={base} 16={top}"),
                    false,
                );
                b.hold("kick", "tune", s.at, base);
                b.auto("kick", &c, from, "tune");
            }
            _ => b.hold("kick", "tune", s.at, base),
        }
    }
}

/// キックのロール (`Hooks::rework`、rawstyle の型を写す): ビルドの最後の 2 小節を 8 分 → 16 分のロールに、ドロップの
/// 8 小節ごとの終わりを 4 分 3 発 + 8 分 2 発に (4 つ打ちのままの小節だけ)。ドロップのパッドを外す
fn rework(b: &mut Builder, p: &Plan) {
    let roll8 = b.notes("gb_kick_roll8", "x:8 x x x x:16 x x x x x x x");
    let roll = b.notes("gb_kick_roll", "x:16 x x x x x x x x x x x .:4");
    let eight = b.notes("gb_kick_8", "x:4 x x x:8 x");
    for s in &p.secs {
        match s.part {
            Part::Build if s.bars >= 2 => {
                b.replace_bar("kick", s.end() - 2, &roll8, &["four"]);
                b.replace_bar("kick", s.end() - 1, &roll, &["four_stop"]);
            }
            Part::Drop => {
                for k in (7..s.bars).step_by(8) {
                    if k + 1 < s.bars {
                        b.replace_bar("kick", s.at + k, &eight, &["four"]);
                    }
                }
            }
            _ => {}
        }
    }
    let drops: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop)
        .map(|s| (s.at, s.end()))
        .collect();
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "pad") {
        t.clips.retain(|c| {
            c.param.is_some() || !drops.iter().any(|&(a, e)| (a..e).contains(&c.at.bar))
        });
    }
}

/// ヴァース: キックが主。暗いパッドを閉じ気味に薄く、後半にアルペジオをフィルタで開いていく
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let (a, n, e) = (s.at, s.bars, s.end());
    b.put("pad", "pad", a, n);
    b.hold("pad", "filter.cutoff", a, 700.0);
    if n > 8 {
        let h = a + n / 2;
        b.put("arp", p.kit.arp, h, e - h);
        b.sweep("arp", "filter.cutoff", h, e - h, 500.0, 2000.0);
    }
}

/// ドロップ: 和音・パッドは置かない (キック + リフ + 暗いアルペジオの刻み)。アルペジオは最後のドロップは頭から、
/// ほかは後半から (山のブロックが前ならそこから)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, climax: Option<u32>) {
    let (a, n, e) = (s.at, s.bars, s.end());
    let last = p
        .secs
        .iter()
        .rfind(|x| x.part == Part::Drop)
        .is_some_and(|x| x.at == a);
    let mut la = if last { a } else { a + n / 2 };
    if let Some(&c) = p.peaks.get(&a) {
        la = la.min(a + (c - a) / 8 * 8);
    }
    if let Some(c) = climax {
        la = la.min(c);
    }
    b.put("arp", p.kit.arp, la, e - la);
    b.hold("arp", "filter.cutoff", la, 2200.0);
}

/// リフの音色の候補: (プリセット, 重み, 音量)。early のフーバー (Alpha Juno) / mainstream のデチューンしたスーパーソー。
/// スクリーチ (rawstyle の音) は使わない (docs/genres/gabber.md 11 章)。重みは仮
pub const LEADS: &[(Preset, f64, f32)] = &[
    (Preset::HardHoover, 0.65, 0.187),
    (Preset::Supersaw, 0.35, 0.177),
];
/// リフ (`lead`・`lead2`) の歪み (`filter.drive`)。声ごとに掛かるので、音を重ねても濁らない (docs/genres/gabber.md 18 章)
const LEAD_DRIVE: f32 = 6.0;

/// ベースの候補: (プリセット, 重み, 音量, 変え方)。先頭が定番。低域はキックの尾の役なので、どれもチェーンの 160 Hz の
/// ハイパスを通す。定番以外は 1 声・広がり 0 (docs/genres/gabber.md 16 章)
type Bass = (Preset, f64, f32, fn(&mut SynthParams));
const BASSES: &[Bass] = &[
    // 細い saw 2 本のうなり
    (Preset::Reese, 0.4, 0.22, |s| {
        adsr(s, 0.004, 0.1, 0.8, 0.01);
        s.filter.cutoff = BASS_CUT;
    }),
    // 根音 + 1 オクターブ上の saw: うなりが無く硬い
    (Preset::Reese, 0.2, 0.185, |s| {
        adsr(s, 0.004, 0.1, 0.8, 0.01);
        s.filter.cutoff = BASS_CUT;
        (s.unison, s.spread) = (1, 0.0);
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.4, 12.0);
    }),
    // 裏の短いスタブ: 頭を弾いてすぐ引く
    (Preset::HsOffBass, 0.2, 0.303, |s| {
        adsr(s, 0.002, 0.12, 0.25, 0.01)
    }),
    // アシッド: レゾナンスで鳴く
    (Preset::TechnoAcid, 0.1, 0.26, |s| {
        (s.release, s.filter.reso) = (0.01, 0.6);
    }),
    // フーバー: パルス幅の揺れとしゃくり。1 オクターブ下の saw は抜く (キックの頭とぶつけない)。
    // しゃくりは 16 分の中で音程に届くよう 30 ms に縮める。リフがフーバーの曲では使わない (`tracks`)
    (Preset::HardHoover, 0.25, 0.167, |s| {
        (s.voices, s.unison, s.spread, s.release) = (1, 3, 0.0, 0.01);
        s.osc2_level = 0.0;
        s.filter.cutoff = 800.0;
        s.env2.decay = 0.03;
    }),
];
/// ベースのカットオフ (曲ごとに 450〜600 Hz) の中央。候補のカットオフは同じ比で動かす
const BASS_CUT: f32 = 525.0;

/// 音程のあるパートのトラック (`Hooks::tracks`)
fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    let mut rng = Rng::new(p.seed, "gabber-sound");
    let lo = p.lead_oct;
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.8,
            mix: mix,
            predelay: 15.0,
            lowcut: 350.0,
            highcut: 7000.0
        })
    };

    // リフの音色 (専用の乱数)。ベースの候補がこれを見るので先に選ぶ
    let mut alt = Rng::new(p.seed, "preset:gabber");
    let ws: Vec<(usize, f64)> = LEADS.iter().enumerate().map(|(i, c)| (i, c.1)).collect();
    let (pre, _, vol) = *crate::compose::sound::timbre("lead", LEADS, *alt.weighted(&ws), |c| c.2);

    // ベース: 候補 ([`BASSES`]) から専用の乱数で選ぶ。歪ませた中域の層 (120 Hz 未満はキックの尾に任せて削る)
    let cut = (450.0 + 150.0 * rng.f()).round() as f32;
    let ws: Vec<(usize, f64)> = BASSES
        .iter()
        .enumerate()
        .filter(|(_, c)| c.0 != pre)
        .map(|(i, c)| (i, c.1))
        .collect();
    let (bass, _, bass_vol, shape) = *crate::compose::sound::timbre(
        "bass",
        BASSES,
        *Rng::new(p.seed, "preset:gabber:bass").weighted(&ws),
        |c| c.2,
    );
    b.track(
        "bass",
        synth(Some(bass), |s| {
            shape(s);
            s.glide = 0.0;
            s.filter.cutoff = (s.filter.cutoff * cut / BASS_CUT).round();
        }),
        bass_vol,
        0.0,
        [
            vec![
                fx!(Eq {
                    hp: 160.0,
                    mid: -2.0,
                    mid_freq: 300.0
                }),
                hardclip(3.5, 0.6, 0.0),
            ],
            grind_bass(3.0, 4.0, 1200.0).into(),
            vec![fx!(Eq { lp: 5500.0 }), sidechain(3.0, 8.0, 1.0, 60.0)],
        ]
        .concat(),
        (Follow::Root, -2),
    );

    // パッド: 暗いパッド (ヴァース・ブレイク。ドロップには置かない)
    b.track(
        "pad",
        synth(Some(Preset::DarkPad), |s| s.filter.cutoff = 1200.0),
        0.12,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                low: -3.0,
                low_freq: 250.0
            }),
            hall(0.35),
            duck("kick", 0.6, 0.6),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::ChordNear, 0),
    );

    // スタブ: 暗く短い saw の 1 和音 (ブレイク・アウトロ)
    b.track(
        "chords",
        synth(Some(Preset::TechnoStab), |s| s.filter.cutoff = 1800.0),
        0.1,
        -0.15,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: -2.0,
                mid2_freq: 3000.0
            }),
            sidechain(6.0, 4.0, 2.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.4,
                mix: 0.25,
                lowcut: 400.0
            }),
            fx!(Width { amount: 1.5 }),
        ],
        (Follow::Chord, 0),
    );

    // アルペジオ: 暗いプラック (ヴァースの後半・ビルド・ドロップの後半)
    b.track(
        "arp",
        synth(Some(Preset::Pluck), |s| {
            adsr(s, 0.001, 0.12, 0.0, 0.06);
            s.voices = 4;
            s.filter.cutoff = 1500.0;
        }),
        0.1,
        0.0,
        vec![
            fx!(Eq { hp: 350.0 }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.8
            }),
            sidechain(6.0, 4.0, 2.0, 140.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.35,
                mix: 0.22,
                lowcut: 400.0
            }),
        ],
        (Follow::Chord, 0),
    );

    // リフ (主題): フーバー / スーパーソー。16 分のステップ型 LFO をカットオフへ、ハードクリップで歪ませる。
    // 速いテンポで 16 分が濁らないようリリースを短く
    let mut s = crate::synth::Preset::base(Some(pre));
    s.preset = Some(pre);
    s.release = s.release.min(0.08);
    s.filter.cutoff = (2500.0 + 1500.0 * alt.f()).round() as f32;
    s.filter.drive = LEAD_DRIVE;
    step::apply(&mut s, &mut Rng::new(p.seed, "step:lead"), 0.8, 0.1);
    let drive = (2.5 + 1.5 * alt.f()) as f32;
    b.track(
        "lead",
        Instrument::Synth(s),
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 300.0,
                mid2: 2.0,
                mid2_freq: 2500.0
            }),
            hardclip(drive, 0.55, 0.05),
            fx!(Eq { lp: 12000.0 }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            fx!(Delay {
                time: 0.5,
                feedback: 0.3,
                mix: 0.15,
                lowcut: 500.0
            }),
            hall(0.4),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね: 同じ音色を細く (左右に広げる)
    b.track(
        "lead2",
        synth(Some(pre), |s| {
            s.filter.cutoff = 2900.0;
            s.filter.drive = LEAD_DRIVE;
            s.filter.reso = s.filter.reso.min(0.5);
            s.release = s.release.min(0.08);
            s.spread = 1.0;
        }),
        vol * 0.42,
        0.0,
        vec![
            fx!(Eq {
                hp: 600.0,
                high: -3.0,
                high_freq: 8000.0
            }),
            hardclip(2.0, 0.6, 0.0),
            sidechain(5.0, 4.0, 2.0, 150.0),
            // 横の広がり (S/M。キックが大きいので rawstyle の 1.9 より広く)。リバーブは曲あたり 7 本まで (sound_chains) なので足さない
            fx!(Width { amount: 2.2 }),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (ブレイクの暗く短い主題): 暗めのグランドピアノ
    b.track(
        "keys",
        synth(Some(Preset::GrandPiano), |s| {
            adsr(s, 0.001, 1.5, 0.0, 0.4);
            s.voices = 8;
            s.filter.cutoff *= 0.8;
        }),
        0.4,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -3.0,
                mid2_freq: 2500.0
            }),
            fx!(Delay {
                time: 0.75,
                feedback: 0.4,
                mix: 0.25,
                lowcut: 400.0
            }),
            hall(0.4),
        ],
        (Follow::None, lo),
    );
    // 曲の 8 割は物理モデルのピアノ (割合は推測。docs/physical_piano.md 1.2)
    crate::compose::parts::piano::swap(b, p, "keys", 0.8, 0.71);

    // ロングトーン: 暗い合唱のパッド (ビルド)
    b.track(
        "vox",
        synth(Some(Preset::ChoirPad), |s| {
            adsr(s, 0.25, 0.8, 0.85, 0.5);
            s.voices = 3;
            s.filter.cutoff *= 0.7;
        }),
        0.14,
        0.0,
        vec![fx!(Eq { hp: 300.0 }), hall(0.35)],
        (Follow::None, lo),
    );

    // ライド (ドロップの後半・最後のドロップの 8 分の刻み。`drop_hats`): キット gabber のライドを高域だけ
    b.track(
        "ride",
        drum(DrumKind::Ride, |d| d.kit = DrumKit::Gabber),
        0.1,
        0.3,
        vec![fx!(Eq { hp: 2500.0 })],
        (Follow::None, 0),
    );

    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
}

const PATTERNS: &[(&str, &str)] = &[
    // 2 小節に 1 発の暗いスタブ / 8 分裏の 2 発
    (STAB, "[1 5 8]:8 .:8 .:4 .:2 .:1"),
    (STAB_OFF, ".:8 [1 5 8]:8 .:4 .:8 [1 5 8]:8 .:4"),
];

/// フーバーのリフ: 16 分の短い刻みと 3+3+2 の押し、1 小節 2〜5 音。音域は狭く (主音の 3 つ下から 4 つ上)、同じ音・隣の音が
/// 多い。1 小節の型を同じ音のまま返す (rawstyle の `RAW` より刻みが細かく、頭の溜めが短い)
pub static GABBER: Style = Style {
    cells: &[
        "x-.x-.x-x-.x-.x-",
        "x-x-..x-x-x-....",
        "x---x-.x--x-x---",
        "x.x.x---..x-x---",
        "..x-x-..x-x-x---",
        "x-----x-..x-x---",
    ],
    tails: &["x-.x-.x---------", "x-x-x-----------", "x-------x---x---"],
    ends: &[],
    notes: (2, 5),
    strong: &[0, 8],
    max_leap: 5,
    lo: -3,
    hi: 4,
    p_app: 0.05,
    p_skip: 0.1,
    p_repeat: 0.2,
    max_run: 2,
    mutate: 0.3,
    bars: 1,
    pickup: 0.6,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.6), (4, 0.4)],
    pickup_mid: 0.25,
    contours: &[Contour::Wave, Contour::Arch],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Hook, Tail],
        &[Same, Hook, Same, Tail],
        &[Same, Tail],
    ],
    figures: &[
        (Figure::Pedal, 0.3),
        (Figure::Repeat, 0.15),
        (Figure::Line, 0.45),
        (Figure::Arp, 0.1),
    ],
    p_oct: 0.1,
    leap_long: 0.2,
    step: 0.6,
    motions: &[
        (melody::Motion::Chord, 0.5),
        (melody::Motion::Common, 0.2),
        (melody::Motion::Guide, 0.3),
    ],
    motion: melody::Motion::Chord,
};

/// 残響の共有の値。`scale` は前のトラックのリバーブと残響の大きさを揃える倍率 (クラップ・スネアのような短い打音と、速いテンポのリード・鍵盤は、同じ量だと共有の方が 2〜5 dB 大きい)
/// パッドのリバーブは後ろのダッキングで残響ごと沈むので、`own` で自前に残す (共有すると尾が沈まない)
const SHARE: crate::compose::sound::space::ShareDef = crate::compose::sound::space::ShareDef {
    scale: &[
        ("clap", 0.58, 1.0),
        ("snare", 0.68, 1.0),
        // 残響を揃える倍率 0.71 の 0.7 倍 (ユーザーの決定 2026-12-24: 残響が元の音より大きく、キックの隙間を埋めていた)
        ("lead", 0.5, 1.0),
        ("keys", 0.68, 1.0),
        ("chords", 1.0, 1.35),
        // 残響の比を共有の前に揃える (ユーザーの決定 2026-12-24。docs/node_graph.md 段 7)
        ("vox", 0.79, 1.0),
    ],
    own: &[("pad", "reverb")],
    ..crate::compose::sound::space::ShareDef::STD
};

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章)。型の表は多めの土台 (`SPACE_BUSY`)。
/// イントロの頭には置かない (イントロに吸い込むスイープでマスターのコンプが沈み、`gabber_loudness` の peak が −1.3 dBFS を割った)。
/// アウトロは 0.3: 構成の雛形 (docs/genres/gabber.md 14 章) でヴァースの境界が無くなり、空いた境界はセットアップ → イントロと
/// ドロップ → アウトロだけになった (0.5 では FX なしの境界が 9.5 %、基準 10〜20 %)
const SPACE: SpaceDef = SpaceDef {
    at: &[
        (Part::Verse, 0.5),
        (Part::Outro, 0.3),
        (Part::Build, 0.5),
        (Part::Break, 0.5),
    ],
    ..SPACE_BUSY
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 3 回目「5. Gabber」の表のとおり)。32 小節のドロップは 16 + 16。各セクションの中身は以前の実装のまま
/// (ドロップの頭のキックだけの小節・ブレイクの暗いパッドと最後の 4 小節の予兆・ビルドの終わりのキックのロール)。ビルド → ドロップの
/// 無音は以前の `FormDef::gap` (0.4) の確率
const FORMS: &[FormTemplate] = &[
    // 型 1: ノンストップ・パウンド型 (約 80 %)
    FormTemplate {
        weight: 0.8,
        arc: Arc::Two,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "キック・イン",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (4, 4),
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "リフ & スタブ A",
                bars: &[(32, 0.7), (16, 0.3)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイク (短・不穏)",
                bars: &[(8, 0.7), (16, 0.3)],
                energy: (2, 3),
                ..S
            },
            // 歪みキックの連打とライザーだけ (スネアのロール・パッド・ベースを抜く)。キックは 4 分のあと、最後の 2 小節が
            // 以前の実装のロール (8 分 → 16 分)。4 小節なら 4 分 2 小節 → 8 分 → 16 分
            FormSec {
                part: Part::Build,
                name: "ビルド (キック・ロール)",
                bars: &[(4, 0.7), (8, 0.3)],
                energy: (4, 4),
                plays: Some(&[Kick, Fx]),
                gap: 0.4,
                ..S
            },
            FormSec {
                part: Part::Drop,
                name: "メイン・レイヴ B",
                bars: &[(32, 0.8), (16, 0.2)],
                energy: (5, 5),
                ..S
            },
            FormSec {
                part: Part::Outro,
                name: "アウトロ",
                bars: &[(16, 0.8), (8, 0.2)],
                energy: (3, 4),
                ..S
            },
        ],
    },
    // 型 2: ユーフォリック / メロディック・ハードコア寄り (約 20 %)。山は 1 つ (長いブレイクダウンの後)
    FormTemplate {
        weight: 0.2,
        arc: Arc::Epic,
        secs: &[
            FormSec {
                part: Part::Intro,
                name: "イントロ",
                bars: &[(16, 0.8), (32, 0.2)],
                energy: (3, 4),
                ..S
            },
            FormSec {
                part: Part::Break,
                name: "ブレイクダウン",
                bars: &[(16, 0.7), (8, 0.3)],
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
                name: "メイン (メロディ + キック)",
                bars: &[(32, 0.8), (16, 0.2)],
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
];
