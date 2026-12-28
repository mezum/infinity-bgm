//! ジャンル acid-house の値 (登録簿の項目。docs/genres/acid-house.md)
//!
//! アシッドハウス: 303 がベース (16 分のライン、スライドとアクセント、レゾナンスの高いローパスの開閉 + 16 分のステップ型 LFO) が
//! 曲の中心。ドロップの 303 は 1 小節 (か 12 段) の型の繰り返し (本場との照合。docs/genres/acid-house.md 11 章)。その上にハウスの
//! 和音 (ピアノ / オルガンの 7 度のスタブ)、スウィングする 808 風のドラム (キット `808`。クラップ・オープンハット)、音数は少なめ。土台は tech_house.rs (groove の構成・スウィング・`tracks` で全トラックを作る形)。
//! 303 のパターン・音色は共通の部品 `sound::acid` (値 `acid::HOUSE`)、ステップ型 LFO は `sound::step`。

use super::{
    Arc, ArrangeDef, Backbeat, CLAP, ChainDef, DanceForm, DrumMix, Echo, Family, FormDef, GapFill,
    Genre, GenreDef, GenreId, HAT8, HAT16, HarmonyDef, Hooks, IntroKind, KEEP, KickTune, Lift, Mo,
    Motion, OFF, OutroKind, Part, Perc, ProgDef, RhythmDef, Sec, SoundDef, Tease, Tex,
    TransitionDef, Valley, VaryDef,
};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::sound::{acid, cut, delay, duck, fx, sidechain, step, synth};
use crate::compose::transition::{SPACE_CALM, SpaceDef};
use crate::compose::{Builder, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::Scale::{self, *};
use crate::score::{Follow, Instrument, Placement, Pos};
use crate::synth::{DrumKind, DrumKit, ModDst, ModSrc, Preset, Wave};

pub const DEF: GenreDef = GenreDef {
    id: GenreId::new("acid-house"),
    label: "Acid House",
    blurb: "303 のベースが主役のハウス (118〜125 BPM)\n・ドロップは、うねる 303 のベースの 1 小節の型をスライドさせて繰り返し、フィルターの開閉で回す\n・ドロップは 303 とドラムが主。ピアノやオルガンの 7 度の和音はときどき差し込む\n・跳ねる 808 風のドラム、音数は少なめ",
    aliases: &["acidhouse"],
    genre: Some(Genre::AcidHouse),
    group: super::Group::House,
    seed_salt: 24,
    bpm: (118.0, 125.0),
    family: Family::Dance,
    // 短調 0.4・ドリア 0.3・長調 0.3 (docs/new_genres.md N3.10)
    scales: &[
        (Scale::Minor, 0.4),
        (Scale::Dorian, 0.3),
        (Scale::Major, 0.3),
    ],
    mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
    master_volume: 1.2,
    themes: &[("city", 2.5), ("time", 2.0), ("nature", 0.5)],
    feel_energy: 0.0,
    theme: crate::compose::melody::ThemeDef {
        style: &ACIDH,
        mid: crate::compose::melody::CAD_HALF,
        end: crate::compose::melody::CAD_TONIC,
        qa: 0.0,
        line: crate::compose::melody::Line {
            arc: 0.8,
            gap_fill: 0.7,
        },
        stair: 0.85,
        climaxes: &[(0.0, 0.45), (0.25, 0.6), (0.5, 0.85)],
        ..crate::compose::melody::ThemeDef::DEFAULT
    },
    form: FormDef {
        shape: super::Shape::Groove,
        intro: (0.1, 0.4, 0.5),
        gap: 0.15,
        gap_fills: &[
            (GapFill::Kick, 0.4),
            (GapFill::Snare, 0.35),
            (GapFill::Swell, 0.25),
        ],
        long_swell: false,
        // グルーヴ型: 1 つのパターンを掃引と抜き差しで回す。谷は 16 小節のヴァースが主
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.35),
                (Arc::Three, 0.4),
                (Arc::Early, 0.1),
                (Arc::Rising, 0.15),
            ],
            verse16: 0.8,
            build16: 0.0,
            fake: 0.0,
            double: 0.3,
            tail_verse: 0.3,
            outro16: 0.7,
            half_draw: true,
            break32: false,
            epic_bridge: false,
            quiet: 0.15,
            valleys: &[
                (Valley::Groove16, 0.5),
                (Valley::Br8, 0.3),
                (Valley::Groove8, 0.2),
            ],
        }),
        // 閉じた 303 を開いていく入りが多い
        intros: &[
            (IntroKind::FilterOpen, 0.4),
            (IntroKind::DrumsFirst, 0.3),
            (IntroKind::Standard, 0.2),
            (IntroKind::Teaser, 0.1),
        ],
        outros: &[
            (OutroKind::FilterClose, 0.4),
            (OutroKind::BeatOnly, 0.3),
            (OutroKind::Strip, 0.3),
        ],
        valleys: &[Part::Break],
    },
    rhythm: RhythmDef {
        // 303 のライン (曲ごとに `tracks` で作る 2 小節の 16 分のパターン)。ヴァースは音の少ない版、2 回目以降のドロップは別のライン
        bass: &[ACID_BASS],
        sparse: &[ACID_BASS_LO],
        dense: (ACID_BASS2, ACID_BASS),
        fill: 0.0,
        accent_scale: 0.5,
        // 区切りのフィル: 初期のハウスの 16 分のスネア [F1] とキック抜き [F2]。軽い型は推測 (docs/structure.md 3.16)
        fills: &[
            ("fill", 0.4),
            ("fill_cut", 0.6),
            ("fill_1", 0.4),
            ("fill_2", 0.3),
            ("fill_332", 0.3),
        ],
        accents: &[("stop", 0.45), ("half332", 0.35), ("332", 0.2)],
        drums: Some([HAT16, HAT8, CLAP, OFF, KEEP]),
        // セットアップ (曲頭の 8 小節) は 303 の音色で簡素なリズムを主音だけ (`BASS` の表の型)
        setup_bass: "bass_tech_half",
        // ピアノ / オルガンの 7 度のスタブ (`tracks` で登録)
        chords: &["ahstab_charl", "ahstab_off", "ahstab_332"],
        arp: &[""],
        perc: &["perc_house", "perc_deep"],
        intro_bass: &[(ACID_BASS_LO, 1.0)],
    },
    harmony: HarmonyDef {
        hook_shapes: &[],
        colors: &[
            ("dorian IV", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        dim: 0.1,
        sus: 0.3,
        builds: &[
            ("tonic pedal", 0.3),
            ("hold", 0.25),
            ("drop loop", 0.25),
            ("short loop", 0.2),
        ],
        inversion: None,
        hook_colors: 0.4,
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
        // 1〜2 和音のヴァンプ (各和音 2 小節以上)。7 度はスタブの積み方 `[1 3 5 7]` で鳴らす (進行の記号を 4 和音に
        // すると sus・ドリアの IV の彩りが入らない)
        minor: &[
            ("1 | 1 | 1 | 1", "1 | 1 | 4 | 4"),
            ("1 | 1 | 4 | 4", "1 | 1 | 4 | 4"),
            ("1 | 1 | 7 | 7", "1 | 1 | 6 | 6"),
            ("1 | 1 | 6 | 6", "1 | 1 | 7 | 7"),
        ],
        major: &[
            ("1 | 1 | 4 | 4", "1 | 1 | 4 | 4"),
            ("1 | 1 | 2 | 2", "1 | 1 | 4 | 4"),
            ("1 | 1 | 1 | 1", "6 | 6 | 4 | 4"),
        ],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    },
    sound: SoundDef {
        // 808 風 (ユーザーの決定。低い正弦波の長い尾のキックは `mixed` で 1 拍の 8 割ほどに縮める)
        kit: DrumKit::Tr808,
        // キックは 808 のまま (909・707 のキックは低域が薄く、曲ごとの音量がばらつく)。残りの部品を 909・707 に替える曲がある
        // (docs/genres/acid-house.md 4 章)
        kits: &[
            (0.5, [None; 5]),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::House, 1.03)),
                    Some((DrumKit::House, 1.1)),
                    Some((DrumKit::House, 0.85)),
                    Some((DrumKit::House, 0.82)),
                ],
            ),
            (
                0.25,
                [
                    None,
                    Some((DrumKit::Tr707, 1.1)),
                    Some((DrumKit::Tr707, 1.03)),
                    Some((DrumKit::Tr707, 0.94)),
                    Some((DrumKit::Tr707, 0.94)),
                ],
            ),
        ],
        kick_tune: KickTune::Pick(&[-1.0, 0.0, 0.0, 1.0]),
        chimes: (9, 15.0, -8.0, 1.0, 0.3),
        // リム / カウベル風の高いリム / コンガ風のタム
        percs: [
            Perc {
                kind: DrumKind::Rim,
                tune: Some(0.0),
                tone: Some(0.3),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Rim,
                tune: Some(7.0),
                decay: Some(1.2),
                tone: Some(0.2),
                ..Perc::NONE
            },
            Perc {
                kind: DrumKind::Tom,
                kit: true,
                tune: Some(5.0),
                decay: Some(0.6),
                tone: Some(0.25),
            },
        ],
        lead_db: &[],
        chains: ChainDef {
            lead_motions: &[Mo::Keep],
            pad_motions: &[Mo::M(Motion::Chorus), Mo::Keep],
            chord_motions: &[Mo::M(Motion::Chorus), Mo::M(Motion::Tremolo), Mo::Off],
            chord_echoes: &[Echo::Dotted, Echo::Eighth, Echo::Off],
            pad_textures: &[Tex::Clean, Tex::Dark],
            textures: &[Tex::Clean, Tex::Warm],
        },
        // リフのジャンルは主旋律の層を足さない
        lead_layers: None,
        expression: 1.0,
        filter_lfo: true,
        steady: &[],
        drum_mix: DrumMix {
            kick: 0.55,
            backbeat: Backbeat::Clap,
            hat_tone: 0.55,
            hat_vol: 0.3,
            hat_lp: 12000.0,
            ohat_vol: 0.24,
            notch: false,
        },
        // スウィング 54.7 / 56.3 / 57.8 %。ハット・シェイカー・パーカッション・303・スタブに掛ける (キック・クラップはストレート)
        swing: Some((
            &[35.0, 36.0, 37.0],
            &["hat", "shaker", "perc", "bass", "chords"],
        )),
        ghost: false,
        // キット 808 の変種の相性: キック 2 (高く短い) とスネア 2 は、キックの長い尾にスネアが重なって peak が上がる (`drum_var_combos`)
        drum_clash: &[((0, 2), (2, 2))],
        lead_alt: &[],
        classic: None,
        lead_harm: None,
        vary: VaryDef {
            keep_bass: false,
            keep_env: &[],
            hall: &[],
        },
        // 残響の共有 (3 系統のバス。docs/node_graph.md 段 7)。
        // ブレイクの 303 の返し (`acid_echo`) は音作りの一部なので自前のまま。
        share: Some(&crate::compose::sound::space::ShareDef {
            own: &[("acid_echo", "delay"), ("acid_echo", "reverb")],
            // 残響ごと沈むパッドも共有に (返りのダッキング)
            pump: 1.5,
            ..crate::compose::sound::space::ShareDef::HOUSE
        }),
        cut: (0.3, &["chords"]),
        ..SoundDef::DEFAULT
    },
    arrange: ArrangeDef {
        house: true,
        build_arp: false,
        fall: false,
        bridge_arp: false,
        break_hat: true,
        build_lead: false,
        verse_tease: Tease::None,
        climax_shaker: false,
        intro_backbeat: true,
        lead_loops: true,
        climax_grid: crate::compose::grid::Grid::Straight,
    },
    transition: TransitionDef {
        orch_fill: 0.5,
        long_rev: &[(8.0, 0.5), (4.0, 0.5)],
        rev_crash: 0.6,
        rev_kick: 0.3,
        uplift: false,
        impact: (0.2, 0.0),
        downlift: true,
        chimes: (0.25, 0.35),
    },
    hooks: Hooks {
        tracks: Some(tracks),
        rework: None,
        arranged: Some(drop_line),
        mixed: Some(mixed),
        finish: None,
        verse: Some(verse),
        drop: Some(drop),
        build: None,
        instruments: None,
        orch: None,
    },
    // 構成は表の雛形 (構成の回答 1 回目「3. Acid House」。docs/genres/acid-house.md 14 章)。ドロップ前の無音は使わない
    // (表にある明確なビルドアップは無い)
    form_templates: FORMS,
    space: Some(&SPACE),
    // ヴァース / ブレイク → ドロップの 4 小節のスネアロールを置かない (表に明確なビルドアップは無い。最後の 1 小節のフィルだけ。issue #1)
    groove_roll: false,
    ..GenreDef::DEFAULT
};

/// 303 のベースの clip の名前 (曲ごとに `tracks` で作る): 主 / ヴァース・イントロの音の少ない版 / 2 回目以降のドロップの別のライン
const ACID_BASS: &str = "acid_bass";
const ACID_BASS_LO: &str = "acid_bass_lo";
const ACID_BASS2: &str = "acid_bass2";

/// ドロップの 303 の 4 小節の clip (曲ごとに `arranged` で作る。本場との照合。docs/genres/acid-house.md 11 章)。名前を `bass_acid` で
/// 始めて、主旋律のハモリがこのセクションでは和音の根音を重ねないようにする (303 は根音の半音下の 7 度を通る。compose/finish.rs の `harmonize`)
const DROP_LINE: &str = "bass_acid_drop";
/// 12 段 (4 つ打ちに対してずれていく型) にする曲の割合 (憶測。出典は「定番の技」とだけ)
const ODD_STEPS: f64 = 0.3;
/// 303 のラインをコードに付けて移さず、曲の主音の軸で回す曲の割合 (ユーザーの回答 2 通目の 1。割合は憶測。docs/genres/acid-house.md 13 章)
const AXIS_SHARE: f64 = 0.5;
/// 最後でなく、すぐ後にドロップが続かないドロップを「303 + ドラムだけ」にする割合 (回答 2 通目の 2。残りは「ときどき差し込む」。割合は憶測)
const BARE_SHARE: f64 = 0.5;

/// ドロップの 303 以外の上モノの置き方 (回答 2 通目の 2)
#[derive(Clone, Copy, PartialEq)]
enum Mix {
    /// 303 + ドラムだけ
    Bare,
    /// ときどき差し込む: スタブは 4 小節おき (2・4 つ目の 4 小節)、リフ・パッドなどは後半だけ
    Sparse,
    /// 最後のドロップ (山): スタブは 4 小節おき、リフ・パッド・重ねは全体 (前のドロップより厚く、主旋律の山を残す)
    Climax,
}

/// ドロップ `s` の上モノの置き方。雛形の行ごと (32 小節の行は 16 + 16 を 1 つの山として): 最後の行は `Climax`、すぐ後にドロップの行が
/// 続く行 (主題の続きが浮かないように) は `Sparse`
fn mix(p: &Plan, s: &Sec) -> Mix {
    let (row, last, next) = row_of(p, s);
    if last {
        Mix::Climax
    } else if !next && Rng::new(p.seed, &format!("acid-house-mix:{}", row.0)).chance(BARE_SHARE) {
        Mix::Bare
    } else {
        Mix::Sparse
    }
}

/// ドロップ `s` の行 (始まり, 終わり) と、それが最後の行か、すぐ後にドロップの行が続くか ([`crate::compose::form::drop_rows_any`])
fn row_of(p: &Plan, s: &Sec) -> ((u32, u32), bool, bool) {
    let rows = crate::compose::form::drop_rows_any(p);
    let i = rows
        .iter()
        .position(|r| (r.0..r.1).contains(&s.at))
        .unwrap_or(rows.len() - 1);
    let next = rows.get(i + 1).is_some_and(|r| r.0 == rows[i].1);
    (rows[i], i + 1 == rows.len(), next)
}

/// `Sparse` のドロップの行で後半が始まる小節 (4 小節の格子の上)
fn late(row: (u32, u32)) -> u32 {
    row.0 + ((row.1 - row.0) / 2) / 4 * 4
}

/// ドロップの 303 でない上モノ (スタブは `drop` が置く) を、`mix` に合わせて外す (`Hooks::mixed`)。
/// `Bare` は全部、`Sparse` は前半を外す (ループの配置は後半の頭まで詰める)。`Climax` はスタブだけ
fn thin_drops(b: &mut Builder, p: &Plan) {
    let cuts: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop)
        .filter_map(|s| match mix(p, s) {
            Mix::Bare => Some((s.at, s.end())),
            Mix::Sparse => Some((s.at, late(row_of(p, s).0).min(s.end()))).filter(|x| x.0 < x.1),
            Mix::Climax => None,
        })
        .collect();
    let clips = &b.clips;
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| ["pad", "pad2", "lead", "lead2", "keys", "vox"].contains(&t.name.as_str()))
    {
        t.clips.retain_mut(|c| {
            if c.param.is_some() {
                return true;
            }
            let Some(&(_, e)) = cuts.iter().find(|&&(a, e)| (a..e).contains(&c.at.bar)) else {
                return true;
            };
            // 小節の長さのループなら、切る区間の終わりまで頭を詰める
            let body = clips[&c.clip].body_len() / 4.0;
            if body.fract() != 0.0 || body < 1.0 {
                return false;
            }
            let k = ((e - c.at.bar) as f64 / body).ceil() as u32;
            if k >= c.loops {
                return false;
            }
            c.at = Pos::bar(c.at.bar + k * body as u32);
            c.loops -= k;
            true
        });
    }
}

/// パッド (ストリングス) の音量と幅。ドロップの上モノを減らした (回答 2 通目の 2) ので、曲の広がりはパッドが作る: 0.13・1.6 のままでは
/// 共通の検査 `stereo_width_and_mono` の S/M が −12.3 dB、0.16・2.0 で −10.9 dB (基準 −10.5。docs/genres/acid-house.md 13 章)
const PAD_VOL: f32 = 0.18;
const PAD_WIDTH: f32 = 2.0;

/// 303 の歪み (`drive` の amount, mix) を曲ごとに (回答 2 通目の 5 ではクリーン〜軽いオーバードライブ。上限は acid-techno の 3.0・0.55 より弱い。値は憶測)
fn drive(seed: u64) -> (f32, f32) {
    let mut r = Rng::new(seed, "acid-house-drive");
    let k = r.f() as f32;
    (
        ((1.0 + 1.4 * k) * 100.0).round() / 100.0,
        ((0.05 + 0.3 * k) * 100.0).round() / 100.0,
    )
}

/// ドロップの 303 の 4 小節のパターン (16 分 × 64 段、度数は `acid::HOUSE`)。16 段の型: 1 小節の型を 3 回 + 4 小節目の後ろ 4 段だけ
/// 別の型 (「単純な反復に 1〜2 か所の飾り」)。12 段の型: 12 段を繰り返して 4 小節ごとに頭へ戻る。小節の終わりと型の終わりは
/// スライドしない (和音の変わり目を越えて繋がらない)。作り方は acid_techno.rs の `main_line` と同じ (値だけ違う)
fn drop_pattern(rng: &mut Rng) -> String {
    let toks = |rng: &mut Rng| -> Vec<String> {
        acid::pattern(rng, &acid::HOUSE, 1)
            .split(' ')
            .map(String::from)
            .collect()
    };
    let unslide = |t: &str| t.trim_end_matches('~').to_string();
    let odd = rng.chance(ODD_STEPS);
    // 主の型はアクセントが音の 2〜4.5 割・スライドが 1 つ以上のものを引き直して選ぶ (1 小節の型を繰り返すので、引いた 1 本の偏りが曲全体に出る)
    let accent = format!("@{}", acid::ACCENT_VEL);
    let ok = |t: &[String]| {
        let notes = t[..12]
            .iter()
            .filter(|x| !x.starts_with('.'))
            .count()
            .max(1);
        let acc = t[..12].iter().filter(|x| x.contains(&accent)).count();
        (0.2..=0.45).contains(&(acc as f64 / notes as f64))
            && t[..11].iter().any(|x| x.ends_with('~'))
    };
    let mut a = toks(rng);
    for _ in 0..16 {
        if ok(&a) {
            break;
        }
        a = toks(rng);
    }
    let b = toks(rng);
    let mut out: Vec<String> = if odd {
        let mut cell = a[..12].to_vec();
        cell[11] = unslide(&cell[11]);
        cell.iter().cycle().take(64).cloned().collect()
    } else {
        let mut last = a[..12].to_vec();
        last[11] = unslide(&last[11]);
        last.extend(b[12..].iter().cloned());
        [a.clone(), a.clone(), a, last].concat()
    };
    for i in (15..64).step_by(16) {
        out[i] = unslide(&out[i]);
    }
    // 先頭の音長の書き方 (`1:16@..`) は 1 つ目の音にだけ残す (以降の段は 16 分のまま)
    for t in out.iter_mut().skip(1) {
        *t = t.replacen(":16", "", 1);
    }
    if !out[0].contains(":16") {
        out[0] = if out[0] == "." {
            ".:16".into()
        } else {
            out[0].replacen('@', ":16@", 1)
        };
    }
    out.join(" ")
}

/// ドロップの 303 (`Hooks::arranged`。ハモリ・スウィング・強弱の前に置く): ドロップの `bass` を、曲ごとの 4 小節のパターン ([`drop_pattern`]) の繰り返しに
/// 置き換える (和音の根音に付いて移る読み方 (`Follow::Root`) は今までのまま)。ほかのセクションの 303 (2 小節のライン) は変えない
fn drop_line(b: &mut Builder, p: &Plan) {
    let clip = b.notes(
        DROP_LINE,
        &drop_pattern(&mut Rng::new(p.seed, "acid-house-drop")),
    );
    let (follow, octave) = b.defaults.get("bass").copied().unwrap_or_default();
    // 主音の軸の曲 (ユーザーの回答 2 通目の 1): 303 のラインを和音に付けて移さず、曲の主音から読む (ドロップ以外のラインも)
    // ストリップ・ブレイク (構成の雛形の表): キックが抜けて 303 だけが残り、カットオフの開閉で暴れる (`mixed`)。以前のブレイクは 303 を置かない
    for x in p.secs.iter().filter(|x| x.part == Part::Break) {
        b.put("bass", ACID_BASS, x.at, x.bars);
    }
    let axis = Rng::new(p.seed, "acid-house-axis").chance(AXIS_SHARE);
    let follow = if axis { Follow::None } else { follow };
    if axis {
        for c in b
            .tracks
            .iter_mut()
            .filter(|t| t.name == "bass")
            .flat_map(|t| t.clips.iter_mut())
            .filter(|c| {
                c.param.is_none()
                    && [ACID_BASS, ACID_BASS_LO, ACID_BASS2].contains(&c.clip.as_str())
            })
        {
            c.follow = Follow::None;
        }
    }
    let drops: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Drop)
        .map(|s| (s.at, s.bars))
        .collect();
    for t in b.tracks.iter_mut().filter(|t| t.name == "bass") {
        t.clips.retain(|c| {
            c.param.is_some() || !drops.iter().any(|&(a, n)| (a..a + n).contains(&c.at.bar))
        });
    }
    for (at, bars) in drops {
        b.place(
            "bass",
            Placement {
                clip: clip.clone(),
                at: Pos::bar(at),
                loops: (bars / 4).max(1),
                transpose: 0,
                octave,
                follow,
                param: None,
                ahead: 0.0,
            },
        );
    }
}

/// ピアノ / オルガンのリフ: 8 分の頭・裏が主の短い句 (スウィングが乗る)、拍の頭の 4 分以上の音を 1 つは入れる
pub static ACIDH: Style = Style {
    cells: &[
        "x---..x-..x-x---",
        "x-..x---..x-....",
        "..x-x---x-..x-..",
        "x---x-..x-......",
        "..x-..x-x---....",
        "x-..x-..x---x-..",
    ],
    tails: &["x---..x-x-------", "..x-x---x-------", "x-..x-..x-------"],
    ends: &[],
    notes: (3, 5),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 5,
    p_app: 0.0,
    p_skip: 0.15,
    p_repeat: 0.1,
    max_run: 2,
    mutate: 0.6,
    bars: 2,
    pickup: 0.85,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.2,
    contours: &[Contour::Wave, Contour::Arch, Contour::Wave],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Hook, Same, Tail],
        &[Same, Fake, Same, Tail],
        &[Same, Hook, Fake, Contrast],
    ],
    figures: &[
        (Figure::Pedal, 0.05),
        (Figure::Repeat, 0.05),
        (Figure::Line, 0.55),
        (Figure::Arp, 0.35),
    ],
    p_oct: 0.1,
    leap_long: 0.0,
    step: 0.5,
    motions: ACIDH_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

const ACIDH_MOTIONS: &[(crate::compose::melody::Motion, f64)] = &[
    (crate::compose::melody::Motion::Chord, 0.4),
    (crate::compose::melody::Motion::Common, 0.3),
    (crate::compose::melody::Motion::Guide, 0.3),
];

/// ハウスの 7 度のスタブ (follow: chord。16 分と 8 分の頭だけで書く): 1 拍目 + 2 拍目の裏 (チャールストン) / 8 分の裏 2 発 / 3-3-2
const STABS: &[(&str, &str)] = &[
    ("ahstab_charl", "[1 3 5 7]:8 .:8 .:8 [1 3 5 7]:8 .:2"),
    ("ahstab_off", ".:8 [1 3 5 7]:8 .:4 .:8 [1 3 5 7]:8 .:4"),
    (
        "ahstab_332",
        "[1 3 5 7]:16 . . [1 3 5 7] . . [1 3 5 7] . .:2",
    ),
];

/// 303 のステップ型 LFO の深さ (カットオフ オクターブ, レゾナンス)。カットオフの開き具合に合わせて 0.2〜1 倍する
const STEP_CUT: f32 = 1.0;
const STEP_RESO: f32 = 0.12;
/// キックの減衰の倍率 (キット 808 の 120 Hz 未満 -20 dB まで 655 ms → 約 400 ms)
const KICK_DECAY: f32 = 0.6;
/// 303 の音色の候補 (変種, 重み, 音量の倍率)。先頭が基準 (docs/genres/acid-house.md 18 章)
const BASS_303: &[(acid::Kind, f64, f32)] = &[
    (acid::Kind::Saw, 0.4, 1.0),
    (acid::Kind::Square, 0.25, 0.601),
    (acid::Kind::Sub, 0.2, 0.589),
    (acid::Kind::Steep, 0.15, 1.018),
];
/// 303 の音量 (倍率 1 のとき)
const BASS_VOL: f32 = 0.32;
/// 303 の閉じたときのカットオフ (Hz。音色の既定・ヴァース)
const CLOSED: f32 = 380.0;

/// アシッドハウスの音程のあるパートのトラック
fn tracks(b: &mut Builder, p: &Plan, _ghost: bool) {
    for &(name, text) in STABS {
        b.notes(name, text);
    }
    // 303 のライン (2 小節、専用の乱数): 主 / 音の少ない版 / 別のライン
    let mut line = Rng::new(p.seed, "acid-line");
    b.notes(ACID_BASS, &acid::pattern(&mut line, &acid::HOUSE, 2));
    let lo = acid::Line {
        density: 0.38,
        ..acid::HOUSE
    };
    b.notes(ACID_BASS_LO, &acid::pattern(&mut line, &lo, 2));
    b.notes(ACID_BASS2, &acid::pattern(&mut line, &acid::HOUSE, 2));

    let mut rng = Rng::new(p.seed, "acid-house-sound");
    let oct = p.lead_oct;
    let dt = *rng.pick(&[0.75, 0.75, 0.5]);

    // 303 のベース: モノ・スライド、レゾナンスの高いローパス (曲ごとに波形・レゾナンス)。歪みは弱く、ステップ型 LFO を
    // カットオフ + レゾナンスへ (深さは掃引に合わせて `mixed` で書く。既定は閉じた値の深さ)
    let mut alt = Rng::new(p.seed, "preset:acid-house");
    let weights: Vec<(usize, f64)> = (0..BASS_303.len()).map(|i| (i, BASS_303[i].1)).collect();
    let pick = *alt.weighted(&weights);
    let &(kind, _, gain) = crate::compose::sound::timbre("bass", BASS_303, pick, |x| x.2);
    let reso = (0.62 + 0.1 * alt.f()) as f32;
    let mut s = acid::synth(&acid::Voice {
        osc: Wave::Saw,
        cutoff: CLOSED,
        reso,
        env: 2.2,
        decay: 0.22,
        voices: 1,
        glide: 0.06,
        accent: 1.5,
    });
    kind.shape(&mut s);
    let k = depth_k(CLOSED);
    step::apply(
        &mut s,
        &mut Rng::new(p.seed, "step:bass"),
        STEP_CUT * k,
        STEP_RESO * k,
    );
    b.track(
        "bass",
        Instrument::Synth(s),
        BASS_VOL * gain,
        0.0,
        vec![
            fx!(Eq {
                hp: 32.0,
                mid: -2.0,
                mid_freq: 250.0
            }),
            fx!(Drive {
                amount: drive(p.seed).0,
                mix: drive(p.seed).1
            }),
            fx!(Eq { lp: 6000.0 }),
            sidechain(8.0, 8.0, 1.0, 90.0),
        ],
        (Follow::Root, -2),
    );

    // パッド: ストリングス (ブレイク・ヴァースの広がり)
    b.track(
        "pad",
        synth(Preset::StringPad, |s| {
            s.filter.cutoff = 1800.0;
            s.filter.lfo_period = 16.0;
        }),
        PAD_VOL,
        0.0,
        vec![
            fx!(Eq {
                hp: 220.0,
                low: -3.0,
                low_freq: 300.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.3,
                phase: 0.5
            }),
            fx!(Reverb {
                size: 0.7,
                mix: 0.28,
                predelay: 25.0,
                lowcut: 250.0,
                highcut: 6000.0
            }),
            duck("kick", 0.45, 0.9),
            fx!(Width { amount: PAD_WIDTH }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ドロップの山の 8 小節に重ねる)
    b.track(
        "pad2",
        synth(Preset::StringPad, |s| {
            (s.filter.cutoff, s.filter.lfo_depth) = (3000.0, 0.2);
        }),
        0.06,
        -0.1,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.35,
                phase: 0.5
            }),
            duck("kick", 0.35, 0.9),
            fx!(Width { amount: 1.7 }),
        ],
        (Follow::ChordNear, 1),
    );

    // スタブ: ハウスのピアノ / オルガン / スタブの 7 度の和音 (候補の乱数は専用の系列)
    // リリースカットピアノの曲はピアノ
    let piano = (Preset::HousePiano, 0.13);
    let (stab_p, stab_v) = if cut::chosen(p) {
        piano
    } else {
        *Rng::new(p.seed, "preset:acid-house:chords").pick(&[
            piano,
            (Preset::HouseOrgan, 0.08),
            (Preset::HouseStab, 0.12),
        ])
    };
    b.track(
        "chords",
        synth(stab_p, |s| {
            (s.decay, s.sustain, s.release) = (0.3, 0.2, 0.12);
            s.voices = 8;
        }),
        stab_v,
        -0.15,
        vec![
            fx!(Eq {
                hp: 220.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            delay(dt, 0.4, 0.25, 400.0),
            fx!(Width { amount: 1.8 }),
        ],
        (Follow::Chord, 0),
    );

    // リード (リフ): ハウスのオルガン / ピアノの単音 (2 声以上でハモリが付く)
    let (inst, vol) = crate::compose::sound::pick_timbre(
        &mut Rng::new(p.seed, "preset:acid-house:lead"),
        "lead",
        &[
            (
                synth(Preset::HouseOrgan, |s| {
                    s.voices = 4;
                    (s.decay, s.sustain, s.release) = (0.3, 0.5, 0.1);
                }),
                0.17,
            ),
            (
                synth(Preset::HousePiano, |s| {
                    s.voices = 4;
                    (s.decay, s.sustain, s.release) = (0.7, 0.15, 0.25);
                }),
                0.15,
            ),
        ],
    )
    .clone();
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.6,
            mix: mix,
            predelay: 15.0,
            lowcut: 250.0,
            highcut: 7000.0
        })
    };
    b.track(
        "lead",
        inst.clone(),
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: 1.5,
                mid2_freq: 2500.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.4, 0.28, 400.0),
            hall(0.2),
        ],
        (Follow::None, oct),
    );

    // オクターブ上の重ね (最後のドロップ): エレピを薄く短く
    b.track(
        "lead2",
        synth(Preset::DeepKeys, |s| {
            (s.decay, s.sustain) = (0.6, 0.0);
            s.filter.cutoff = 4200.0;
        }),
        0.1,
        0.25,
        vec![
            fx!(Eq {
                hp: 450.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.5, 0.3, 0.2, 500.0),
        ],
        (Follow::None, oct),
    );

    // 鍵盤 (イントロの予告): リードと同じ音色を少し小さく
    b.track(
        "keys",
        inst,
        vol * 0.9,
        -0.1,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -1.5,
                mid2_freq: 700.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.35, 0.22, 400.0),
            hall(0.25),
        ],
        (Follow::None, oct),
    );

    // ビルド・ブリッジのロングトーン: 暖かいパッドを速く立ち上げる
    b.track(
        "vox",
        synth(Preset::WarmPad, |s| {
            (s.voices, s.attack, s.release) = (3, 0.1, 0.4);
            s.filter.cutoff = 1700.0;
        }),
        0.14,
        0.0,
        vec![
            fx!(Eq {
                hp: 260.0,
                mid2: 2.0,
                mid2_freq: 3000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(dt, 0.3, 0.18, 400.0),
            fx!(Reverb {
                size: 0.55,
                damp: 0.35,
                mix: 0.2,
                predelay: 10.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, oct),
    );
}

/// カットオフ (Hz) に合わせたステップ型 LFO の深さの倍率 (250 Hz で 0.2 倍、2 kHz 以上で 1 倍)
fn depth_k(hz: f32) -> f32 {
    ((hz / 250.0).log2() / 3.0).clamp(0.0, 1.0) * 0.8 + 0.2
}

fn r3(x: f32) -> f32 {
    (x * 1000.0).round() / 1000.0
}

/// 303 (`track` は `bass` か返しの `acid_echo`) のカットオフの掃引 (`bars` 小節で from → to Hz) と、それに合わせた
/// ステップ型 LFO の深さ (閉じているほど浅く)
fn acid_sweep(b: &mut Builder, track: &str, at: u32, bars: u32, from: f32, to: f32) {
    if bars == 0 {
        return;
    }
    b.sweep(track, "filter.cutoff", at, bars, from, to);
    let Some(i) = step_route(b, track) else {
        return;
    };
    for (j, d) in [(i, STEP_CUT), (i + 1, STEP_RESO)] {
        let param = format!("mods.{j}.depth");
        let (f, t) = (r3(d * depth_k(from)), r3(d * depth_k(to)));
        b.ramp(track, &param, at, bars, f, t, false);
    }
}

/// カットオフを固定する (と、それに合わせたステップ型 LFO の深さ)。`cutoff` が false なら深さだけ
fn acid_hold(b: &mut Builder, at: u32, hz: f32, cutoff: bool) {
    if cutoff {
        b.hold("bass", "filter.cutoff", at, hz);
    }
    let Some(i) = step_route(b, "bass") else {
        return;
    };
    for (j, d) in [(i, STEP_CUT), (i + 1, STEP_RESO)] {
        b.hold("bass", &format!("mods.{j}.depth"), at, r3(d * depth_k(hz)));
    }
}

/// `track` の `step` → カットオフの mods の番号 (レゾナンスはその次)
fn step_route(b: &Builder, track: &str) -> Option<usize> {
    let t = b.tracks.iter().find(|t| t.name == track)?;
    let Instrument::Synth(s) = &t.inst else {
        return None;
    };
    s.mods
        .iter()
        .position(|m| m.src == ModSrc::Step && m.dst == ModDst::Cutoff)
}

/// ヴァース: スタブは後半から (`Hooks::verse`)
fn verse(b: &mut Builder, p: &Plan, s: &Sec) {
    let k = &p.kit;
    let ca = s.at + s.bars / 2;
    b.put("chords", k.chords, ca, s.end() - ca);
}

/// ドロップ: スタブは `mix` に合わせて (`Bare` は無し、ほかは 4 小節おき。回答 2 通目の 2) (`Hooks::drop`)
fn drop(b: &mut Builder, p: &Plan, s: &Sec, _cb: Option<u32>) {
    if mix(p, s) != Mix::Bare {
        for a in (s.at + 4..s.end()).step_by(8) {
            b.put("chords", p.kit.chords, a, 4.min(s.end() - a));
        }
    }
}

/// 303 のセクションごとのカットオフの掃引 (`Hooks::mixed`): ドロップで開き (最後のドロップは大きく)、ビルドで開いていき、
/// ヴァース・ブレイクは閉じ気味。フィルタを開く入り (150 → 1200 Hz) と閉じる終わり (1500 → 150 Hz) も
/// 自分の値で書く
fn mixed(b: &mut Builder, p: &Plan) {
    thin_drops(b, p);
    break_echo(b, p);
    // キット 808 の長い尾を縮める (303 の低域とぶつからない。サイドチェインの検出元も同じ音)
    for t in b
        .tracks
        .iter_mut()
        .filter(|t| t.name == "kick" || t.name == "kick_sc")
    {
        if let Instrument::Drum(d) = &mut t.inst {
            d.decay = KICK_DECAY;
        }
    }
    let last = p.secs.iter().rfind(|x| x.part == Part::Drop).map(|x| x.at);
    // セットアップは次のセクションの頭の値で固定する (境目でカットオフが跳ねない)。フィルタを開く入りの前は共通の編曲が 150 Hz
    let next = p.secs.get(1).map_or(CLOSED, |s| match s.part {
        Part::Drop | Part::Riff if Some(s.at) == last => 500.0,
        Part::Drop | Part::Riff => 450.0,
        Part::Build => 350.0,
        Part::Break => 300.0,
        _ => CLOSED,
    });
    for s in &p.secs {
        let (a, n) = (s.at, s.bars);
        match s.part {
            Part::Drop | Part::Riff if Some(a) == last => {
                acid_sweep(b, "bass", a, n, 500.0, 2400.0)
            }
            Part::Drop | Part::Riff => acid_sweep(b, "bass", a, n, 450.0, 1600.0),
            Part::Build => acid_sweep(b, "bass", a, n, 350.0, 1500.0),
            // 303 フィルター・ジャム (構成の雛形の表): 和音・旋律を変えず、303 のカットオフ (とステップ型 LFO のカットオフ・レゾナンスの
            // 深さ) を前半で開き、後半で次のドロップの頭の値へ閉じる。開き切る値は憶測
            Part::Verse if n >= 16 => {
                acid_sweep(b, "bass", a, n / 2, CLOSED, OPEN_JAM);
                acid_sweep(b, "bass", a + n / 2, n - n / 2, OPEN_JAM, 450.0);
            }
            Part::Verse => acid_sweep(b, "bass", a, n, CLOSED, 700.0),
            // ストリップ・ブレイクの 303 も前半で開いて後半で閉じる (返しも同じ開閉)
            Part::Break => break_sweep(b, "bass", a, n),
            // 閉じる終わりは後半で 1500 → 150 Hz に掃引する。前半はその頭の値で
            Part::Outro if p.outro == OutroKind::FilterClose => acid_hold(b, a, 1500.0, true),
            Part::Outro => acid_hold(b, a, 500.0, true),
            // (フィルタを開く入りのイントロが続くときは、共通の編曲が 150 Hz で固定する)
            Part::Setup
                if p.intro != IntroKind::FilterOpen
                    || p.secs.get(1).is_none_or(|x| x.part != Part::Intro) =>
            {
                acid_hold(b, a, next, true)
            }
            _ => acid_hold(b, a, CLOSED, false),
        }
        // 開く入り・閉じる終わりの掃引は、共通の編曲の「元の音色との間」でなく 303 を大きく動かす値で
        let own = match s.part {
            Part::Intro if p.intro == IntroKind::FilterOpen => (a, n, 150.0, 1200.0),
            Part::Outro if p.outro == OutroKind::FilterClose => {
                (a + n / 2, n - n / 2, 1500.0, 150.0)
            }
            _ => continue,
        };
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "bass") {
            t.clips
                .retain(|c| c.param.as_deref() != Some("filter.cutoff") || c.at.bar != own.0);
        }
        b.sweep("bass", "filter.cutoff", own.0, own.1, own.2, own.3);
    }
}

/// ストリップ・ブレイクの 303 の返し (issue #1): 表どおりパッド・主旋律を抜いたブレイク (`FORMS`) の左右の広がりを、
/// 303 のディレイ / リバーブの返しのトラック `acid_echo` で作る (表の「アシッドベースと薄いノイズ / ディレイ FX のみが暴れる」)。
/// 303 (`bass`) は低域なので中央・ドライのまま (`sound_chains`)、返しは 250 Hz より上だけ。ブレイクの 303 の配置を写し、カットオフは
/// 同じ開閉 (`break_sweep`)。トラックは並びの最後に足す (描画の乱数を変えない)。303 の粒が前に聞こえるよう、返しは 303 より小さく、
/// こだまの打点を残す
fn break_echo(b: &mut Builder, p: &Plan) {
    let breaks: Vec<(u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Part::Break)
        .map(|s| (s.at, s.end()))
        .collect();
    let Some(t) = b.tracks.iter().find(|t| t.name == "bass") else {
        return;
    };
    if breaks.is_empty() {
        return;
    }
    // 返しの大きさは 303 の音色の音量の倍率に合わせる
    let vol = ECHO_VOL * t.volume / BASS_VOL;
    let inst = t.inst.clone();
    let clips: Vec<_> = t
        .clips
        .iter()
        .filter(|c| c.param.is_none())
        .filter(|c| breaks.iter().any(|&(a, e)| (a..e).contains(&c.at.bar)))
        .cloned()
        .collect();
    b.track(
        "acid_echo",
        inst,
        vol,
        0.0,
        vec![
            fx!(Eq { hp: 250.0 }),
            // こだまだけ (元の 303 は `bass` が鳴らす)。左は付点 8 分・右は 4 分で、左右に違う打点を返して広げる
            crate::compose::sound::tape(
                fx!(Delay {
                    time: 0.75,
                    offset: 0.25,
                    pingpong: false,
                    feedback: 0.3,
                    mix: 1.0,
                    dry: 0.0,
                    lowcut: 300.0
                }),
                crate::compose::sound::TAPE_WEAK,
                0.2,
            ),
            // 残響は薄く: 残響だけにすると 16 分の粒が潰れて雑音に聞こえる (docs/genres/acid-house.md 19 章)
            fx!(Reverb {
                size: 0.5,
                mix: 0.2,
                predelay: 20.0,
                lowcut: 300.0,
                highcut: 6000.0
            }),
        ],
        (Follow::Root, -2),
    );
    b.tracks.last_mut().unwrap().clips = clips;
    for (a, e) in breaks {
        break_sweep(b, "acid_echo", a, e - a);
    }
}

/// ブレイクの 303 の開閉。`bass` と返し (`acid_echo`) で共有する (片方だけだと、同じ音のはずの返しの動きがずれる)
fn break_sweep(b: &mut Builder, track: &str, at: u32, bars: u32) {
    let half = bars / 2;
    acid_sweep(b, track, at, half, 300.0, OPEN_JAM);
    acid_sweep(b, track, at + half, bars - half, OPEN_JAM, 300.0);
}

/// 303 の返しの音量 (`break_echo`)。250 Hz より上で 303 の約 3 dB 下 (seed 1〜12 の平均。docs/genres/acid-house.md 19 章)
const ECHO_VOL: f32 = 0.225;

/// ヴァース・ブレイクの 303 の開閉で開き切るカットオフ (Hz。憶測)
const OPEN_JAM: f32 = 1100.0;

/// 空いている境界の FX (transition.rs の `space`。docs/space_fx_plan.md 11 章): FX なしの境界が入れる前から 30% を下回るので
/// 空いている境界には足さず (`at` は空)、既存の短いリバースシンバルの置き換え (`swap`) とリバーブのスローだけ。型の表は控えめの土台
const SPACE: SpaceDef = SpaceDef {
    at: &[],
    ..SPACE_CALM
};

use crate::compose::form::{FormSec, FormTemplate, Role::*};

const S: FormSec = FormSec::DEFAULT;

/// 構成の雛形 (構成の回答 1 回目「3. Acid House」の型 1。約 85 % の型だけが書かれているので全曲この型 (ユーザーの決定 7))。
/// 「16 または 32」「8 または 16」は割合が無いので 5 割ずつ (憶測)。クライマックス・ジャム (32 小節) は 16 + 16。
/// 303 のカットオフの開閉は `mixed` (フィルター・スウィープ A は開いて閉じる、ストリップ・ブレイクは 303 だけで開閉)
const FORMS: &[FormTemplate] = &[FormTemplate {
    weight: 1.0,
    arc: Arc::Two,
    secs: &[
        FormSec {
            part: Part::Intro,
            name: "ドラム & アシッド・イントロ",
            bars: &[(16, 1.0)],
            energy: (2, 3),
            ..S
        },
        // ドラムと 303 だけ (和音は次の行から)。303 のカットオフを開いて閉じる
        FormSec {
            part: Part::Verse,
            name: "フィルター・スウィープ A",
            bars: &[(32, 1.0)],
            energy: (4, 4),
            plays: Some(&[Kick, Bass, Hat, Clap, Fx]),
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "パーカッション & コード追加",
            bars: &[(16, 0.5), (32, 0.5)],
            energy: (4, 5),
            ..S
        },
        // キック抜け。303 が開閉して暴れる (`drop_line` が 303 を置く)。表どおりパッド・主旋律を抜き、303 と FX
        // (+ 後半のハットと最後の 1 小節のフィル) だけ (issue #1)
        FormSec {
            part: Part::Break,
            name: "ストリップ・ブレイク",
            bars: &[(8, 0.5), (16, 0.5)],
            energy: (2, 2),
            plays: Some(&[Bass, Hat, Clap, Fx]),
            ..S
        },
        FormSec {
            part: Part::Drop,
            name: "クライマックス・ジャム",
            bars: &[(32, 1.0)],
            energy: (5, 5),
            ..S
        },
        // 303 を閉じ、ドラムのみへ (和音・上モノを抜く)
        FormSec {
            part: Part::Outro,
            name: "フェード / ストリップ・アウト",
            bars: &[(16, 1.0)],
            energy: (2, 2),
            plays: Some(&[Kick, Bass, Hat, Clap, Fx]),
            ..S
        },
    ],
}];
