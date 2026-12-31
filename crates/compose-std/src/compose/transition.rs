//! 展開の変わり目の FX: リバースシンバル・リバースキック・リバースクラップ・アップリフター (小節頭に向けて膨らみ、
//! 小節頭でちょうど切れる)、インパクト・サブドロップ・ダウンリフター・オーケストラヒット (小節頭から鳴る)。
//!
//! - 音源とチェーンは `sound::fx_tracks` が定義する (トラック名 = [`Fx::track`])。曲で使わなかったトラックは消える
//! - 「この小節頭に向けて FX を置く」汎用の関数 [`fx_at`] を、セクション境界の配置 [`transitions`] から使う。
//!   転調の前兆など、他の箇所からも同じ関数で置ける (ジャンルに無い FX は何もしない)
//! - 小節頭で終わる FX は clip 全体を pickup にして (`{ pickup: 4, notes: "x:4b" }`)、配置位置 = 終わる位置にする。
//!   ドラム音源の `reverse: true` は音長ぶんを合成して後ろから読むので、音長の終わりのサンプルでちょうど切れる
//! - clip 名は `fx_` で始める (4 小節グリッドの検査では飾りとして扱う)

use super::form::Shape;
use super::{Builder, Family, Part, Plan, Rng};
use crate::GenreDef;
use crate::score::{Clip, Curve, Follow, NoteSeq, Placement, Pos, Token};

/// 変わり目の FX の種類
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fx {
    /// リバースシンバル (小節頭で終わる)
    RevCrash,
    /// リバースキック (吸い込むような立ち上がり、小節頭で終わる)
    RevKick,
    /// リバースクラップ (小節頭で終わる)
    RevClap,
    /// アップリフター (ノイズ + 上昇するトーン、小節頭で終わる)
    Uplift,
    /// インパクト (低域のヒット + ノイズの尾、小節頭から)
    Impact,
    /// サブドロップ (下降するサイン、小節頭から)
    SubDrop,
    /// ダウンリフター (ノイズ + 下降するトーン、小節頭から)
    Downlift,
    /// オーケストラヒット (ユーロビート、小節頭に 1 発)
    OrchHit,
    /// チップチューンのノイズスイープ (LFSR、小節頭で終わる)
    ChipSweep,
    /// チップチューンの下降ノイズ (LFSR、小節頭から)
    ChipFall,
    /// ウインドチャイムの上昇グリッサンド (最後の棒が小節頭に来る)
    ChimeUp,
    /// ウインドチャイムの下降グリッサンド (小節頭から)
    ChimeDown,
    /// 短いノイズの上昇スイープ (1 小節、高めの帯域。小節頭で終わる。空いている境界用 [`space`])
    RiserShort,
    /// 短いノイズの下降スイープ (1 小節、小節頭から。空いている境界用 [`space`])
    FallShort,
}

impl Fx {
    pub fn track(self) -> &'static str {
        match self {
            Fx::RevCrash => "rev_crash",
            Fx::RevKick => "rev_kick",
            Fx::RevClap => "rev_clap",
            Fx::Uplift => "uplift",
            Fx::Impact => "impact",
            Fx::SubDrop => "subdrop",
            Fx::Downlift => "downlift",
            Fx::OrchHit => "orch",
            Fx::ChipSweep => "chip_sweep",
            Fx::ChipFall => "chip_fall",
            Fx::ChimeUp => "chime_up",
            Fx::ChimeDown => "chime_down",
            Fx::RiserShort => "riser_short",
            Fx::FallShort => "fall_short",
        }
    }

    /// 小節頭で終わる (配置位置より前に鳴る) 種類か
    pub fn lead_in(self) -> bool {
        matches!(
            self,
            Fx::RevCrash
                | Fx::RevKick
                | Fx::RevClap
                | Fx::Uplift
                | Fx::ChipSweep
                | Fx::ChimeUp
                | Fx::RiserShort
        )
    }
}

/// オーケストラヒットの 1 発 (follow: chord の度数で和音を 2 オクターブ半に重ねる。1 オクターブ下の根音が
/// 低弦・ティンパニの重さ、上の 3 度が金管・高弦の輝き。docs/sound_design.md「オーケストラヒット」)
pub const ORCH_HIT: &str = "[1, 1 5 8 10]:4 .:2.";
/// 小節の 4 拍目の 1 発 (リフの 4 小節のモチーフの終わりの音に重ねる合いの手)
const ORCH_BEAT4: &str = ".:2. [1, 1 5 8 10]:4";
/// キメの小節の 3+3+2 (キック・ベース・パッドの `kime` と同じリズム)
const ORCH_KIME: &str = "[1, 1 5 8 10]:8 .:4 [1, 1 5 8 10]:8 .:4 [1, 1 5 8 10]:8 .:8";
/// 使いどころごとの確率 (ドロップ頭の 1 発は `boundary` の 0.7)
const P_ORCH_KIME: f64 = 0.6;
const P_ORCH_PHRASE: f64 = 0.3;
const P_ORCH_RIFF: f64 = 0.4;

/// ドロップ頭以外のオーケストラヒット (orch トラックのある曲だけ。今はユーロビート): キメの小節の 3+3+2、サビの途中の
/// 8 小節フレーズの頭、シンセリフの 4・8 小節目の 4 拍目 (モチーフの終わりの音への合いの手)。乱数は専用の系列
pub fn orch_hits(b: &mut Builder, p: &Plan) {
    // big room・トランス・ニューディスコの orch トラックは合いの手 (`orch_fills`) とその後の頭の 1 発だけ
    if !b.has(Fx::OrchHit.track()) || p.genre.family != Family::Euro {
        return;
    }
    let mut rng = Rng::new(p.seed, "orch");
    if let Some(k) = p.kime
        && rng.chance(P_ORCH_KIME)
    {
        // 全休止・タム回しの型は頭の 1 発だけ (キック・ベース・パッドの頭に重ねる)
        match p.kime_kind {
            super::Kime::Hits => orch_clip(b, "fx_orch_kime", ORCH_KIME, k),
            _ => orch_clip(b, "fx_orch_hold_kime", ORCH_HIT, k),
        }
    }
    for s in &p.secs {
        match s.part {
            Part::Drop => {
                for bar in (s.at + 8..s.end()).step_by(8) {
                    if p.kime != Some(bar) && rng.chance(P_ORCH_PHRASE) {
                        fx_at(b, Fx::OrchHit, bar, 1.0);
                    }
                }
            }
            Part::Riff if rng.chance(P_ORCH_RIFF) => {
                for bar in (s.at + 3..s.end()).step_by(4) {
                    if p.kime != Some(bar) {
                        orch_clip(b, "fx_orch_beat4", ORCH_BEAT4, bar);
                    }
                }
            }
            _ => {}
        }
    }
}

/// 展開の直前の合いの手の形 (1 小節の clip。`H` を和音 `[1, 1 5 8 10]` に置き換える): 8 分 × 4 (後半の 2 拍)、
/// 付点 8 分 × 2 + 8 分 (後半の 2 拍の 3+3+2)、付点 4 分 × 2 + 4 分 (1 小節の 3+3+2) と重み
const ORCH_FILLS: &[(&str, &str, f64)] = &[
    ("fx_orch_fill8", ".:2 H:8 H H H", 0.4),
    ("fx_orch_filldot", ".:2 H:8. H H:8", 0.35),
    ("fx_orch_fill332", "H:8 .:4 H:8 .:4 H:8 .:8", 0.25),
];

/// ジャンルごとの変わり目の FX の確率 ([`super::GenreDef::transition`])
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransitionDef {
    /// オーケストラヒットの合いの手を入れる曲の割合 (曲ごとに 2〜4 か所)
    pub orch_fill: f64,
    /// ドロップの頭へのリバースシンバルの長さ (拍) と重み (直前が 16 小節以上のとき)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub long_rev: &'static [(f64, f64)],
    /// ドロップの頭: リバースシンバルの確率 (外れたらリバースクラップ)
    pub rev_crash: f64,
    /// ドロップの頭: ビルドの最後の 1 拍をリバースキックで埋める確率
    pub rev_kick: f64,
    /// ドロップの頭: 4 割でアップリフターを重ねる
    pub uplift: bool,
    /// ドロップの頭: (インパクト, サブドロップ) の確率
    pub impact: (f64, f64),
    /// ブレイクの入り: 6 割でダウンリフター (外れたら 3 割でインパクト)
    pub downlift: bool,
    /// ウインドチャイムの確率 (ブレイクの入りの下降, 落ちサビの頭の上昇)
    pub chimes: (f64, f64),
}

impl TransitionDef {
    /// 既定値 (変わり目の FX を使わない)
    pub const DEFAULT: TransitionDef = TransitionDef {
        orch_fill: 0.0,
        long_rev: &[],
        rev_crash: 0.0,
        rev_kick: 0.0,
        uplift: false,
        impact: (0.0, 0.0),
        downlift: false,
        chimes: (0.0, 0.0),
    };
}

/// 吸い込み系の FX・スネアのフィルと同じ小節になる候補の重みの倍率
const P_ORCH_SOFT: f64 = 0.5;

/// `x` 小節で鳴っている配置か (アウフタクト込み)
fn sounds_in(b: &Builder, pl: &Placement, x: u32) -> bool {
    let c = &b.clips[&pl.clip];
    let at = super::beat_of(pl.at);
    let (s, e) = (at - c.pickup, at + c.body_len() * pl.loops as f64);
    s < (x * 4) as f64 && e > ((x - 1) * 4) as f64
}

/// `x` 小節で鳴っている配置 (オートメーションを除く) のうち `f(トラック, clip)` に当たるものがあるか
fn sounding_in(b: &Builder, x: u32, f: &dyn Fn(&str, &str) -> bool) -> bool {
    b.tracks.iter().any(|t| {
        t.clips
            .iter()
            .any(|pl| pl.param.is_none() && sounds_in(b, pl, x) && f(&t.name, &pl.clip))
    })
}

/// 小節 `a` の直前の 1 小節に合いの手を入れない所: ギャップ (無音を壊す)・キメ・ロール (濁る)・インパクトなどの FX・
/// チャイム・既存のオケヒ・後半を抜くリズム変化
fn orch_busy(b: &Builder, p: &Plan, a: u32) -> bool {
    let fx_tracks = [
        Fx::Impact,
        Fx::SubDrop,
        Fx::Downlift,
        Fx::OrchHit,
        Fx::ChimeUp,
        Fx::ChimeDown,
    ]
    .map(Fx::track);
    let gap = p
        .secs
        .iter()
        .any(|s| s.end() == a && matches!(s.var, super::form::Var::Gap(_)));
    gap || p.kime == Some(a - 1)
        || sounding_in(b, a - 1, &|t, c| {
            fx_tracks.contains(&t)
                || super::stats::is_roll(c)
                || (t == "snare" && c.starts_with("roll"))
                || (t == "kick" && c == "acc_stop")
        })
}

/// 展開の直前の合いの手のオーケストラヒット (orch トラックのある曲: ユーロビート・big room・トランス・ニューディスコ)。
/// セクションの変わり目 (と、サビ・リフの途中の 8 小節フレーズの頭) の直前の 1 小節で、ギャップ・キメ・ロール・
/// チャイム・既存のオケヒ・後半を抜くリズム変化 (`acc_stop`) の無いところから曲ごとに 2〜4 か所を選び (吸い込み系の FX・
/// スネアのフィルのある所は重みを下げる)、最後の打を次の小節の頭の 1 発に繋ぐ。キックのリズム変化 (`acc_*`) がある小節は同じ
/// リズムにする。主旋律・ロールを置いた後 (`emit_melody` の後) に呼ぶ。乱数は専用の系列 (既存のオケヒは変わらない)
///
/// ユーロビートは続けて、サビ・リフの 4 小節ごとの合いの手 ([`orch_calls`]) も置く
pub fn orch_fills(b: &mut Builder, p: &Plan) {
    fills_at_changes(b, p);
    orch_calls(b, p);
}

/// `bar` 小節のキックのリズム変化 (`acc_*`) の clip 名
fn kick_acc(b: &Builder, bar: u32) -> Option<String> {
    b.tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .find(|pl| pl.at == Pos::bar(bar) && pl.clip.starts_with("acc_"))
        .map(|pl| pl.clip.clone())
}

fn fills_at_changes(b: &mut Builder, p: &Plan) {
    use Part::*;
    if !b.has(Fx::OrchHit.track()) {
        return;
    }
    let mut rng = Rng::new(p.seed, "orch_fill");
    if !rng.chance(p.genre.transition.orch_fill) {
        return;
    }
    let sounding = |a: u32, f: &dyn Fn(&str, &str) -> bool| sounding_in(b, a - 1, f);
    let busy = |a: u32| orch_busy(b, p, a);
    // 避けたい (重みを下げる): 吸い込み系の FX (リバースシンバル・キック・クラップ、アップリフター) とスネアのフィル。
    // ユーロビートのリフ・サビの頭の前はほぼ必ずどちらかがあるので、外さずに重みだけ下げる
    let soft = |a: u32| {
        sounding(a, &|t, c| {
            t.starts_with("rev_") || t == "uplift" || (t == "snare" && c.starts_with("fill"))
        })
    };
    // 候補 (変わり目の小節, 重み): ドロップ・リフの頭を重く、サビ・リフの途中のフレーズの頭を軽く
    let mut cand: Vec<(u32, f64)> = vec![];
    for (i, s) in p.secs.iter().enumerate().skip(1) {
        let prev = p.secs[i - 1].part;
        if !matches!(prev, Setup | Break | Quiet)
            && matches!(s.part, Drop | Riff | AMelo | BMelo | Verse | Build)
        {
            cand.push((
                s.at,
                if matches!(s.part, Drop | Riff) {
                    3.0
                } else {
                    2.0
                },
            ));
        }
        if matches!(s.part, Drop | Riff) {
            cand.extend((s.at + 8..s.end()).step_by(8).map(|a| (a, 1.0)));
        }
    }
    cand.retain(|&(a, _)| !busy(a));
    for c in &mut cand {
        if soft(c.0) {
            c.1 *= P_ORCH_SOFT;
        }
    }
    let n = 2 + rng.below(3);
    for _ in 0..n.min(cand.len()) {
        let a = *rng.weighted(&cand);
        cand.retain(|c| c.0 != a);
        // キックのリズム変化がある小節は同じリズムに (3-3-2 → 1 小節の 3+3+2、後半の 3-3-2・付点 8 分 → 付点 8 分 × 2 + 8 分、
        // 後半の 8 分 → 8 分 × 4)
        let acc = kick_acc(b, a - 1);
        let w: Vec<(usize, f64)> = ORCH_FILLS.iter().map(|f| f.2).enumerate().collect();
        let pick = *rng.weighted(&w);
        let k = match acc.as_deref() {
            Some("acc_332") => 2,
            Some("acc_half332" | "acc_dot8") => 1,
            Some("acc_8th") => 0,
            _ => pick,
        };
        let (name, text, _) = ORCH_FILLS[k];
        orch_clip(b, name, &text.replace('H', "[1, 1 5 8 10]"), a - 1);
        let hit = b
            .tracks
            .iter()
            .filter(|t| t.name == Fx::OrchHit.track())
            .flat_map(|t| &t.clips)
            .any(|pl| pl.at == Pos::bar(a));
        if !hit {
            fx_at(b, Fx::OrchHit, a, 1.0);
        }
    }
}

/// サビ・リフの 4 小節ごとの合いの手の確率 (ユーロビート。塊ごと)
const P_ORCH_CALL: f64 = 0.7;
/// サビの 8・16 小節目の終わり (主旋律が必ず息を継ぐ所) の合いの手の確率。4・12 小節目は [`call_end`] の片方だけ [`P_ORCH_CALL_END`]
/// で入れるので、合わせて [`P_ORCH_CALL`] ほどになる
const P_ORCH_CALL_REST: f64 = 0.95;
const P_ORCH_CALL_END: f64 = 0.9;

/// サビの 16 小節の 4・12 小節目のうち、オケヒの合いの手が返す方 (0 からの番号。曲ごと)。主旋律はそこで息を継ぎ (`ThemeDef::keep_ends`)、
/// もう片方は主旋律がつなげられるように合いの手を入れない (docs/genres/eurobeat.md 16 章)
pub fn call_end(p: &Plan) -> &'static [u32] {
    *Rng::new(super::mixed_seed(p.genre, p.seed), "orch-call-end").pick(&[&[3], &[11]])
}

/// サビ・リフの 4 小節ごとの合いの手の形 (2 小節の clip: 4 小節目の 3・4 拍目 + 次の小節の頭の 1 発。`H` は
/// [`ORCH_FILLS`] と同じ和音): 8 分 × 4、付点 8 分 × 2 + 8 分 (3+3+2) と重み
const ORCH_CALLS: &[(&str, &str, f64)] = &[
    ("fx_orch_call8", ".:2 H:8 H H H", 0.5),
    ("fx_orch_calldot", ".:2 H:8. H H:8", 0.5),
];
/// サビ・リフの 4 小節ごとの合いの手の clip 名の接頭辞 (頭の 1 発込みの 1 つの clip。変わり目の合いの手 `fx_orch_fill*` とは別に数える)
pub const ORCH_CALL_PREFIX: &str = "fx_orch_call";
/// 合いの手の音のベロシティ (既定 100 よりやや控えめ。4 小節ごとに鳴るので、変わり目の合いの手より一歩引く)
pub const ORCH_CALL_VEL: u8 = 88;

/// 合いの手の形の `H` を和音 (ベロシティ [`ORCH_CALL_VEL`]) にする
fn call_text(text: &str) -> String {
    text.split(' ')
        .map(|t| match t.strip_prefix('H') {
            Some(dur) => format!("[1, 1 5 8 10]{dur}@{ORCH_CALL_VEL}"),
            None => t.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// ユーロビートのサビ (ドロップ)・リフの 4 小節の塊ごとに、4 小節目の 3・4 拍目に 8 分か付点のオケヒの合いの手を入れ、
/// 次の小節 (次の塊の 1 小節目) の頭に 1 発を置く。塊ごとに [`P_ORCH_CALL`] の確率 (サビは [`call_end`] で主旋律と分け合う)。変わり目の合いの手・キメ・ギャップ・
/// ロール・FX・既存のオケヒのある所 ([`orch_busy`]) には入れない (二重に鳴らさない)。シンセリフの 4 拍目の 1 発
/// (`fx_orch_beat4`) は合いの手に置き換える。次の小節の頭に既にオケヒがあれば頭の 1 発は付けない。キックのリズム変化が
/// 8 分・付点のときは同じリズムに、1 小節の 3-3-2 のときは入れない。次がブレイク・落ちサビ・曲の終わりなら入れない。
/// 主旋律と半音でぶつかるものは譜面にしてから外す (`eurobeat::finish`)。乱数は専用の系列 (塊ごとに 2 回引く)
fn orch_calls(b: &mut Builder, p: &Plan) {
    use Part::*;
    if !b.has(Fx::OrchHit.track()) || p.genre.family != Family::Euro {
        return;
    }
    let mut rng = Rng::new(p.seed, "orch_call");
    let end = call_end(p);
    let w: Vec<(usize, f64)> = ORCH_CALLS.iter().map(|f| f.2).enumerate().collect();
    for (i, s) in p.secs.iter().enumerate() {
        if !matches!(s.part, Drop | Riff) {
            continue;
        }
        let next_part = p.secs.get(i + 1).map(|x| x.part);
        for k in (s.at..s.end()).step_by(4) {
            let (q, a) = (k + 3, k + 4);
            let on = rng.chance(match (s.part, (q - s.at) % 16) {
                (Drop, 7 | 15) => P_ORCH_CALL_REST,
                (Drop, x) if end.contains(&x) => P_ORCH_CALL_END,
                (Drop, _) => 0.0,
                _ => P_ORCH_CALL,
            });
            let pick = *rng.weighted(&w);
            let last = a >= s.end();
            if !on
                || a > s.end()
                || (last
                    && !matches!(
                        next_part,
                        Some(Drop | Riff | AMelo | BMelo | Verse | Build | Outro)
                    ))
            {
                continue;
            }
            // シンセリフの 4 拍目の 1 発は合いの手に置き換える (同じ 4 拍目を二重に鳴らさない)。入れないなら戻す
            let ti = b
                .tracks
                .iter()
                .position(|t| t.name == Fx::OrchHit.track())
                .unwrap();
            let held = b.tracks[ti]
                .clips
                .iter()
                .position(|pl| pl.clip == "fx_orch_beat4" && pl.at == Pos::bar(q))
                .map(|j| (j, b.tracks[ti].clips.remove(j)));
            let k = match kick_acc(b, q).as_deref() {
                _ if orch_busy(b, p, a) => None,
                // 1 小節の 3-3-2 のキックとは 4 拍目の打を揃える (8 分 × 4)
                Some("acc_332") => Some(0),
                Some("acc_half332" | "acc_dot8") => Some(1),
                Some("acc_8th") => Some(0),
                _ => Some(pick),
            };
            let Some(k) = k else {
                if let Some((j, pl)) = held {
                    b.tracks[ti].clips.insert(j, pl);
                }
                continue;
            };
            let (name, text, _) = ORCH_CALLS[k];
            let (mut name, mut text) = (name.to_string(), call_text(text));
            // 次の小節の頭に既にオケヒ (セクション頭・フレーズ頭の 1 発、キメ、1 小節の 3+3+2) があれば頭の 1 発は付けない
            let head = b
                .tracks
                .iter()
                .filter(|t| t.name == Fx::OrchHit.track())
                .flat_map(|t| &t.clips)
                .any(|pl| pl.at == Pos::bar(a));
            if !head {
                text += &format!(" | {}", call_text("H:4 .:2."));
                name += "_hit";
            }
            orch_clip(b, &name, &text, q);
        }
    }
}

/// 4 小節ごとの合いの手 ([`orch_calls`]) の音のうち、主旋律・リフ (ハモリ・ロール込み) の同時に鳴る音と半音
/// (短 2 度・長 7 度。オクターブ違いも) でぶつかるもの: (orch トラックの配置の番号, [(clip の中のトークンの番号,
/// 和音の中の音の番号 (低い順) の列)])
pub type CallRubs = Vec<(usize, Vec<(usize, Vec<usize>)>)>;

pub fn orch_call_rubs(s: &crate::score::Draft) -> CallRubs {
    use super::stats;
    let mel: Vec<_> = stats::MELODY_TRACKS
        .iter()
        .flat_map(|&t| {
            stats::expand(s, t)
                .into_iter()
                .chain(stats::expand_harm(s, t))
                .chain(stats::expand_roll(s, t))
        })
        .collect();
    let hits = stats::chord_hits(s, Fx::OrchHit.track());
    let Some(t) = s.tracks.iter().find(|t| t.name == Fx::OrchHit.track()) else {
        return vec![];
    };
    let mut out = vec![];
    for (i, pl) in t.clips.iter().enumerate() {
        if pl.param.is_some() || !pl.clip.starts_with(ORCH_CALL_PREFIX) {
            continue;
        }
        let mut b = super::beat_of(pl.at);
        let mut bad = vec![];
        for (j, tok) in s.clips[&pl.clip]
            .notes
            .as_ref()
            .unwrap()
            .0
            .iter()
            .enumerate()
        {
            let (Token::Note { dur, .. } | Token::Rest { dur }) = tok else {
                continue;
            };
            if matches!(tok, Token::Note { .. })
                && let Some((_, hd, v)) = hits.iter().find(|h| (h.0 - b).abs() < 1e-9)
            {
                let voices: Vec<usize> = (0..v.len())
                    .filter(|&k| {
                        mel.iter().any(|e| {
                            e.beat < b + hd - 1e-9
                                && e.beat + e.dur > b + 1e-9
                                && matches!((e.midi - v[k]).rem_euclid(12), 1 | 11)
                        })
                    })
                    .collect();
                if !voices.is_empty() {
                    bad.push((j, voices));
                }
            }
            b += dur;
        }
        if !bad.is_empty() {
            out.push((i, bad));
        }
    }
    out
}

/// 4 小節ごとの合いの手の音のうち主旋律・リフと半音でぶつかるもの ([`orch_call_rubs`]) を抜く (譜面にしてから。
/// 曲の音高は譜面にしないと決まらないため)。clip を複製して (`<名前>_q<番号>`) その音だけを和音から抜き (和音
/// `[1, 1 5 8 10]` は低い順なので、音の番号 = 度数の並びの番号)、全部抜けた打は休符にする。4 小節目の打が 2 つ未満に
/// なったら合いの手ごと外す
pub fn drop_orch_call_rubs(s: &mut crate::score::Draft) {
    let rubs = orch_call_rubs(s);
    let Some(ti) = s.tracks.iter().position(|t| t.name == Fx::OrchHit.track()) else {
        return;
    };
    let mut gone = vec![];
    for (n, (i, bad)) in rubs.into_iter().enumerate() {
        let pl = &s.tracks[ti].clips[i];
        let mut c = s.clips[&pl.clip].clone();
        let seq = c.notes.as_mut().unwrap();
        for (j, voices) in bad {
            if let Token::Note { pitches, dur, .. } = &mut seq.0[j] {
                let mut k = 0;
                pitches.retain(|_| {
                    k += 1;
                    !voices.contains(&(k - 1))
                });
                if pitches.is_empty() {
                    seq.0[j] = Token::Rest { dur: *dur };
                }
            }
        }
        // 4 小節目 (clip の 1 小節目) に残る打の数
        let mut b = 0.0;
        let mut left = 0;
        for tok in &seq.0 {
            if let Token::Note { dur, .. } | Token::Rest { dur } = tok {
                left += (matches!(tok, Token::Note { .. }) && b < 4.0) as usize;
                b += dur;
            }
        }
        if left < 2 {
            gone.push(i);
            continue;
        }
        let name = format!("{}_q{n}", pl.clip);
        s.clips.insert(name.clone(), c);
        s.tracks[ti].clips[i].clip = name;
    }
    let mut i = 0;
    s.tracks[ti].clips.retain(|_| {
        i += 1;
        !gone.contains(&(i - 1))
    });
}

fn orch_clip(b: &mut Builder, name: &str, text: &str, bar: u32) {
    b.clips.entry(name.into()).or_insert_with(|| Clip {
        pickup: 0.0,
        notes: Some(NoteSeq::parse(text).unwrap()),
        env: None,
        curve: Curve::Lin,
    });
    b.place(
        Fx::OrchHit.track(),
        Placement {
            clip: name.into(),
            at: Pos::bar(bar),
            loops: 1,
            transpose: 0,
            octave: 0,
            follow: Follow::Chord,
            param: None,
            ahead: 0.0,
        },
    );
}

/// `bar` 小節の頭に FX を置く。lead-in 系は `beats` 拍かけて膨らみ `bar` の頭でちょうど終わる。
/// それ以外は `bar` の頭から `beats` 拍鳴る。曲にそのトラックが無ければ (ジャンルに合わない FX) 何もしない
pub fn fx_at(b: &mut Builder, fx: Fx, bar: u32, beats: f64) {
    if !b.has(fx.track()) || bar == 0 {
        return;
    }
    let (name, text, pickup, follow) = match fx {
        Fx::OrchHit => (
            "fx_orch_hit".to_string(),
            ORCH_HIT.to_string(),
            0.0,
            Follow::Chord,
        ),
        _ if fx.lead_in() => (
            format!("fx_in_{beats}"),
            format!("x:{beats}b"),
            beats,
            Follow::None,
        ),
        _ => (
            format!("fx_hit_{beats}"),
            format!("x:{beats}b"),
            0.0,
            Follow::None,
        ),
    };
    if fx.lead_in() && bar == 1 {
        return; // 曲頭より前には鳴らせない
    }
    b.clips.entry(name.clone()).or_insert_with(|| Clip {
        pickup,
        notes: Some(NoteSeq::parse(&text).unwrap()),
        env: None,
        curve: Curve::Lin,
    });
    b.place(
        fx.track(),
        Placement {
            clip: name,
            at: Pos::bar(bar),
            loops: 1,
            transpose: 0,
            octave: 0,
            follow,
            param: None,
            ahead: 0.0,
        },
    );
}

/// 境界の重要度: 3 = ドロップ (サビ) の頭、2 = ブレイクの入り・ブレイク明け、1 = その他のセクション頭、
/// 0 = セクション内の 8 小節フレーズの頭
fn importance(prev: Option<Part>, cur: Part) -> u8 {
    match (prev, cur) {
        (_, Part::Drop | Part::Riff) => 3,
        (_, Part::Break) | (Some(Part::Break), _) => 2,
        _ => 1,
    }
}

/// セクションの境界に、重要度・ジャンル・シードで種類と有無を変えて FX を置く (配置の一覧は docs/sound_design.md)
pub fn transitions(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "transition");
    let g = p.genre;
    for (i, s) in p.secs.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| p.secs[j].part);
        let a = s.at;
        // キメ (全休止) の直後には吸い込み系を置かない
        let after_kime = p.kime == Some(a - 1);
        if g.family == Family::Chip {
            chip(b, &mut rng, s.part, s.idx, a);
            continue;
        }
        if i > 0 {
            let mut imp = importance(prev, s.part);
            // 漸進型・グルーヴ型の山はビルドの後 (漸進型の最後の山) だけ大きく迎え、他はブレイク明けと同じ短い吸い込み
            // (リバースキック・クラップ・シンバルのどれか。インパクト・サブドロップ・アップリフターは使わない)
            if s.part == Part::Drop
                && matches!(g.form.shape, Shape::Progressive | Shape::Groove)
                && prev != Some(Part::Build)
            {
                imp = 2;
            }
            let prev_bars = p.secs[i - 1].bars;
            boundary(b, &mut rng, g, imp, s.part, a, after_kime, prev_bars);
        }
        // ドロップ内の 8 小節フレーズの頭: 短いリバースシンバルかリバースクラップを時々
        if matches!(s.part, Part::Drop | Part::Riff) {
            let mut bar = a + 8;
            while bar < s.end() {
                match rng.below(10) {
                    0..=2 => fx_at(b, Fx::RevCrash, bar, 2.0),
                    3 | 4 if g.family != Family::Euro => fx_at(b, Fx::RevClap, bar, 1.0),
                    _ => {}
                }
                bar += 8;
            }
        }
    }
    chimes(b, p);
    // 転調 (上げる転調・一時転調の行きと戻り) ごとに予兆の編曲を置く
    for m in p.mods.iter().map(|x| x.bar) {
        herald(b, p, g, m);
    }
    // 転調しないキメ (ユーロビートの最後のサビの直前): キメの打ち込みだけ
    if let Some(k) = p.kime
        && !p.mods.iter().any(|x| x.bar == k + 1)
    {
        herald(b, p, g, k + 1);
    }
}

/// 転調の予兆: 転調する小節 `m` の頭に向けて 1 小節の吸い込み (キメの直後は除く)。境界の FX で既に
/// 置いたものがあればそのまま。チップはノイズのスイープ。直前の小節のスネアのフィルとキックの抜き (下)
fn herald(b: &mut Builder, p: &Plan, g: &'static GenreDef, m: u32) {
    if p.kime != Some(m - 1) {
        let fx = if g.family == Family::Chip {
            Fx::ChipSweep
        } else {
            Fx::RevCrash
        };
        let placed = b
            .tracks
            .iter()
            .filter(|t| t.name == fx.track())
            .flat_map(|t| &t.clips)
            .any(|pl| pl.at == Pos::bar(m));
        if !placed {
            fx_at(b, fx, m, 4.0);
        }
        // 直前の小節: スネアのロール・フィルが無ければ最後の 2 拍にフィルを足し、キックの 4 拍目を抜く
        // (ダンス系のビルドは元からロールと four_stop。ユーロビートはキメがあるのでここに来ない)
        let rolled = b.tracks.iter().filter(|t| t.name == "snare").any(|t| {
            t.clips.iter().any(|pl| {
                let len = (b.clips[&pl.clip].body_len() / 4.0).ceil() as u32 * pl.loops;
                pl.param.is_none()
                    && (pl.clip.starts_with("roll") || pl.clip.starts_with("fill"))
                    && pl.at.bar < m
                    && pl.at.bar + len >= m
            })
        });
        if !rolled && b.has("snare") {
            b.put("snare", "fill", m - 1, 1);
        }
        b.replace_bar("kick", m - 1, "four_stop", &["four"]);
        // ベースが抜けている (ビルドの後半・落ちサビ) なら、直前の小節で準備の和音の根音を最後の拍まで鳴らして
        // 新しいキーの頭へ繋ぐ (ベースが鳴っていないと転調が唐突に聞こえる)
        let bass = if g.family == Family::Chip {
            "tri"
        } else {
            "bass"
        };
        let playing = b.tracks.iter().filter(|t| t.name == bass).any(|t| {
            t.clips.iter().any(|pl| {
                let len = (b.clips[&pl.clip].body_len() / 4.0).ceil() as u32 * pl.loops;
                pl.param.is_none() && pl.at.bar < m && pl.at.bar + len >= m
            })
        });
        if !playing && b.has(bass) {
            b.put(bass, "mod_bass", m - 1, 1);
        }
        // 鳴っているパターンが休符で終わる (ドロップのグルーヴの後の一時転調など) なら、最後の 8 分に準備の和音の 5 度を足して
        // 転調の頭まで繋ぐ (rhythm::approach)
        let rest_end = b.tracks.iter().filter(|t| t.name == bass).any(|t| {
            t.clips.iter().any(|pl| {
                let c = &b.clips[&pl.clip];
                let len = (c.body_len() / 4.0).ceil() as u32 * pl.loops;
                pl.param.is_none()
                    && pl.at.bar < m
                    && pl.at.bar + len == m
                    && c.notes.as_ref().is_some_and(|n| {
                        matches!(
                            n.0.iter().rfind(|x| !matches!(x, Token::Bar)),
                            Some(Token::Rest { .. })
                        )
                    })
            })
        });
        let filled = b.tracks.iter().filter(|t| t.name == bass).any(|t| {
            t.clips
                .iter()
                .any(|pl| pl.at.bar == m - 1 && pl.clip.starts_with("fill_bass"))
        });
        if playing && rest_end && !filled {
            super::rhythm::approach(b, p, bass, m - 1, None);
        }
    } else {
        // ユーロビートのキメ: 全休止にせず、キック・ベース・パッドが同じリズム (3+3+2) で準備の和音 (新しいキーの V) を
        // 打ち、ベースが最後の拍まで鳴る
        // 型は 3 つ (docs/genres/eurobeat.md 4 章): 3+3+2 の打ち込み / 頭の 1 発で和音を伸ばして最後の 1〜2 拍を全休止
        // (無音は `form::gaps` がギャップと同じく入力を閉じて作る) / 頭の 1 発の後にタム回し (スネアのフィルの代わり)
        let k = m - 1;
        match p.kime_kind {
            super::Kime::Hits => {
                b.put("kick", "kime", k, 1);
                b.put("bass", "bass_kime", k, 1);
                b.put("pad", "chord_kime", k, 1);
            }
            super::Kime::Rest(_) | super::Kime::Toms => {
                b.put("kick", "hold_kime", k, 1);
                b.put("bass", "bass_hold_kime", k, 1);
                b.put("pad", "chord_hold_kime", k, 1);
            }
        }
        if p.kime_kind == super::Kime::Toms {
            super::form::cut(b, "snare", k, m);
            toms(b, k);
        }
    }
}

/// リバースシンバルの長さ (拍) の候補と重み。向かう先の重要度 `imp` と直前のセクションの小節数 `prev` で決める:
/// ドロップ (サビ) の頭へは長め (直前が 16 小節以上なら 4 小節もある)、ブレイク明けは 1〜2 小節、小さな変わり目は
/// 2 拍〜1 小節。候補が 1 つのときは乱数を引かない (境界の FX の乱数系列を変えない)。
/// 長くても間延びしないよう、音源の `swell` で後半に立ち上がる形にする (sound.rs の rev_crash)
fn rev_lens(g: &'static GenreDef, imp: u8, prev: u32) -> &'static [(f64, f64)] {
    match (imp, prev) {
        (3, 16..) => g.transition.long_rev,
        (3, 8..) => &[(8.0, 0.5), (4.0, 0.4), (2.0, 0.1)],
        (3, _) => &[(4.0, 0.7), (2.0, 0.3)],
        (2, 16..) => &[(8.0, 1.0)],
        (2, _) => &[(4.0, 1.0)],
        (_, 16..) => &[(4.0, 1.0)],
        _ => &[(2.0, 1.0)],
    }
}

#[allow(clippy::too_many_arguments)]
fn boundary(
    b: &mut Builder,
    rng: &mut Rng,
    g: &'static GenreDef,
    imp: u8,
    part: Part,
    a: u32,
    after_kime: bool,
    prev_bars: u32,
) {
    let lens = rev_lens(g, imp, prev_bars);
    let d = &g.transition;
    let lead_ok = !after_kime;
    match imp {
        3 => {
            // ドロップの頭: 直前にリバースシンバル (長さはジャンル・シードで)、頭にインパクト・サブドロップ
            if lead_ok {
                if rng.chance(d.rev_crash) {
                    fx_at(b, Fx::RevCrash, a, *rng.weighted(lens));
                } else {
                    fx_at(b, Fx::RevClap, a, 2.0);
                }
                // ビルドの最後の 1 拍 (キックが止まる) をリバースキックで埋める
                if rng.chance(d.rev_kick) {
                    fx_at(b, Fx::RevKick, a, 1.0);
                }
                if d.uplift && rng.chance(0.4) {
                    fx_at(b, Fx::Uplift, a, 16.0);
                }
            }
            let (p_imp, p_sub) = d.impact;
            if rng.chance(p_imp) {
                fx_at(b, Fx::Impact, a, 4.0);
            }
            if rng.chance(p_sub) {
                fx_at(b, Fx::SubDrop, a, 4.0);
            }
            if g.family == Family::Euro && rng.chance(0.7) {
                fx_at(b, Fx::OrchHit, a, 1.0);
            }
        }
        2 => {
            if part == Part::Break {
                // ドロップの終わり (ブレイクの入り): ダウンリフター (トランス・big room は既存の fall がある)
                if d.downlift && rng.chance(0.6) {
                    fx_at(b, Fx::Downlift, a, 8.0);
                } else if rng.chance(0.3) {
                    fx_at(b, Fx::Impact, a, 4.0);
                }
            } else if lead_ok {
                // ブレイク明け: リバースキックかリバースクラップで吸い込む
                match rng.below(3) {
                    0 => fx_at(b, Fx::RevKick, a, 1.0),
                    1 => fx_at(b, Fx::RevClap, a, 1.0),
                    _ => fx_at(b, Fx::RevCrash, a, lens[0].0),
                }
            }
        }
        _ => {
            if part == Part::Outro {
                if rng.chance(0.5) {
                    fx_at(b, Fx::Downlift, a, 8.0);
                }
            } else if lead_ok && rng.chance(0.4) {
                fx_at(b, Fx::RevCrash, a, lens[0].0);
            }
        }
    }
}

/// チップチューン: 現代的な FX は使わず、LFSR ノイズのスイープ (山の主題の前) と下降 (ブリッジの頭) だけ
fn chip(b: &mut Builder, rng: &mut Rng, part: Part, idx: usize, a: u32) {
    match part {
        Part::ThemeA | Part::ThemeB if idx > 0 => {
            if rng.chance(0.7) {
                fx_at(b, Fx::ChipSweep, a, 4.0);
            }
        }
        Part::ThemeB => {
            if rng.chance(0.3) {
                fx_at(b, Fx::ChipSweep, a, 2.0);
            }
        }
        Part::Bridge if rng.chance(0.6) => {
            fx_at(b, Fx::ChipFall, a, 4.0);
        }
        _ => {}
    }
}

/// ウインドチャイムの粒を鳴らす長さ (拍)。粒の連なりを短くまとめ、0.5 拍以内にはっきり鳴らし始めて、後はリバーブの尾を
/// 約 1 小節響かせる (感想「0.5 拍以内に鳴らし始めて残響音を 1 小節分ほど響かせる」。以前は下降 8 拍・上昇 4 拍)
const CHIME_BEATS: f64 = 0.75;

/// ウインドチャイム (別の乱数系列なので他の FX の配置は変わらない): ブレイクの入りは下降 (頭から)、落ちサビと
/// ブリッジ (静かなセクション) の頭には上昇 (頭に向けて)。毎回ではなく、重要度とジャンルで確率を変える
fn chimes(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "chime");
    let d = &p.genre.transition;
    for s in p.secs.iter().skip(1) {
        let after_kime = p.kime == Some(s.at - 1);
        let (fx, beats, prob) = match s.part {
            Part::Break => (Fx::ChimeDown, CHIME_BEATS, d.chimes.0),
            Part::Quiet => (Fx::ChimeUp, CHIME_BEATS, d.chimes.1),
            Part::Bridge => (Fx::ChimeUp, CHIME_BEATS, 0.25),
            _ => continue,
        };
        // 判断ごとに必ず 1 回引く
        if rng.chance(prob) && !(fx.lead_in() && after_kime) {
            fx_at(b, fx, s.at, beats);
        }
    }
}

/// 空いている境界の FX の値 ([`crate::GenreDef::space`]。docs/space_fx_plan.md 10 章)。None のジャンルは何もしない (出力不変)
#[derive(Debug, Clone)]
pub struct SpaceDef {
    /// 向かう先のセクションと確率: 前後 2 小節に変わり目の FX が無い境界にだけ置く (ここに無いセクションには置かない)
    pub at: &'static [(Part, f64)],
    /// 盛り上がる境界 (ドロップ以外から) の型と重み。小節頭で終わる吸い込みの型 ([`Fx::lead_in`])
    pub up: &'static [(Fx, f64)],
    /// 落ち着く境界 (ドロップから) の型と重み。小節頭から鳴る型
    pub down: &'static [(Fx, f64)],
    /// 既存の短いリバースシンバル (2・4 拍。ドロップの頭と転調の予兆以外) を `up` の別の型に替える確率 (rev_crash への偏りを減らす)
    pub swap: f64,
    /// スロー: ドロップの終わりで、主旋律の最後の 1 音にだけリバーブを深く掛ける確率 ([`throws`])
    pub throw: f64,
}

/// 空いている境界の FX の長さ (拍)
fn space_beats(fx: Fx) -> f64 {
    match fx {
        Fx::RevKick => 1.0,
        Fx::RevClap => 2.0,
        Fx::Uplift | Fx::Downlift => 8.0,
        _ => 4.0,
    }
}

/// 変わり目の FX のトラック (空いているかの判定。docs/space_fx_plan.md 2.1 と同じ 14 種 + 短いスイープ)
pub(crate) fn is_fx_track(t: &str) -> bool {
    matches!(t, "riser" | "fall" | "orch")
        || [
            Fx::RevCrash,
            Fx::RevKick,
            Fx::RevClap,
            Fx::Uplift,
            Fx::Impact,
            Fx::SubDrop,
            Fx::Downlift,
            Fx::ChipSweep,
            Fx::ChipFall,
            Fx::ChimeUp,
            Fx::ChimeDown,
            Fx::RiserShort,
            Fx::FallShort,
        ]
        .iter()
        .any(|f| f.track() == t)
}

/// 空いている境界 (前後 2 小節に変わり目の FX が無いセクションの境界) に、ジャンルの値 ([`SpaceDef`]) で既存・短いスイープの
/// FX を置き、既存の短いリバースシンバルの一部を別の型に替える。同じ型が続かないよう直前に置いた型を避ける。ギャップ・キメ・
/// ロール・既存の合いの手のある所 ([`orch_busy`]) と、吸い込みの型はスネアのフィルの小節には置かない。合いの手・ロールを
/// 置いた後 (`orch_fills` の後) に呼ぶ。乱数は専用の系列 (他の配置は変わらない)
pub fn space(b: &mut Builder, p: &Plan) {
    let Some(d) = p.genre.space else {
        return;
    };
    if p.genre.family == Family::Chip {
        return;
    }
    let mut rng = Rng::new(p.seed, "space-fx");
    let mut last: Option<Fx> = None;
    let pick = |rng: &mut Rng, xs: &'static [(Fx, f64)], last: Option<Fx>| {
        let c: Vec<(Fx, f64)> = xs.iter().copied().filter(|x| Some(x.0) != last).collect();
        (!c.is_empty()).then(|| *rng.weighted(&c))
    };
    // 既存の短いリバースシンバルを替える (ドロップの頭・転調の予兆は残す)
    let heads: Vec<u32> = p
        .secs
        .iter()
        .filter(|s| matches!(s.part, Part::Drop | Part::Riff))
        .map(|s| s.at)
        .chain(p.mods.iter().map(|m| m.bar))
        .collect();
    let swaps: Vec<u32> = b
        .tracks
        .iter()
        .filter(|t| t.name == Fx::RevCrash.track())
        .flat_map(|t| &t.clips)
        .filter(|pl| {
            pl.param.is_none()
                && matches!(pl.clip.as_str(), "fx_in_2" | "fx_in_4")
                && !heads.contains(&pl.at.bar)
        })
        .map(|pl| pl.at.bar)
        .collect();
    for a in swaps {
        let on = rng.chance(d.swap);
        let Some(fx) = pick(&mut rng, d.up, Some(Fx::RevCrash)) else {
            continue;
        };
        if !on || !b.has(fx.track()) {
            continue;
        }
        for t in b
            .tracks
            .iter_mut()
            .filter(|t| t.name == Fx::RevCrash.track())
        {
            t.clips.retain(|pl| {
                !(pl.param.is_none() && pl.at.bar == a && pl.clip.starts_with("fx_in_"))
            });
        }
        fx_at(b, fx, a, space_beats(fx));
    }
    for w in p.secs.windows(2) {
        let a = w[1].at;
        let prob = d.at.iter().find(|x| x.0 == w[1].part).map_or(0.0, |x| x.1);
        let down = w[0].kind() == crate::score::SectionKind::Drop;
        // 判断ごとに同じ回数引く
        let on = rng.chance(prob);
        let Some(fx) = pick(&mut rng, if down { d.down } else { d.up }, last) else {
            continue;
        };
        let near =
            (a.saturating_sub(2).max(1)..=a + 1).any(|x| sounding_in(b, x, &|t, _| is_fx_track(t)));
        let fill =
            fx.lead_in() && sounding_in(b, a - 1, &|t, c| t == "snare" && c.starts_with("fill"));
        if !on || near || fill || orch_busy(b, p, a) || !b.has(fx.track()) {
            continue;
        }
        fx_at(b, fx, a, space_beats(fx));
        last = Some(fx);
    }
}

/// スローのリバーブの mix と、次のセクションに入ってから戻し始めるまでの拍
const THROW: f32 = 0.5;
const THROW_HOLD: f64 = 4.0;
/// スローの後で元の値に戻す長さ (拍。尾を急に切らない)
const THROW_BACK: f64 = 2.0;

/// スロー ([`SpaceDef::throw`]、リバーブスロー): ドロップの終わり (次がヴァース・ブレイク・アウトロ) で、主旋律 (lead、無ければ
/// 他の旋律のトラック) の最後の 1 音が最後の 1 小節に始まり、その後 次のセクションの 1 小節目まで鳴らないとき、その音の頭から
/// リバーブの mix を上げ、次のセクションの 1 小節目の終わりから 2 拍で元の値に戻す (オートメーションだけ。プラグインは今のまま。
/// リバーブの入力は常に直接音なので、上げている間に聞こえる残響はほぼ最後の 1 音の尾)。ディレイは既にドロップの最後の 2 拍で
/// 投げている (`dance_section` の `delay_throw`) ので重ねない。前後は既存のオートメーションの線に繋ぐ。リバーブの無いトラックと、
/// スローの間に既存のリバーブの mix の点があるトラックには置かない。譜面にしてから呼ぶ (音の位置は譜面にしないと決まらない)。
/// 乱数は専用の系列
pub fn throws(s: &mut crate::score::Draft, p: &Plan) {
    use crate::fx::FxSpec;
    let Some(d) = p.genre.space else {
        return;
    };
    let mut rng = Rng::new(p.seed, "space-throw");
    for w in p.secs.windows(2) {
        if !(matches!(w[0].part, Part::Drop)
            && matches!(w[1].part, Part::Verse | Part::Break | Part::Outro))
            || !rng.chance(d.throw)
        {
            continue;
        }
        let edge = (w[1].at - 1) as f64 * 4.0;
        for name in super::stats::MELODY_TRACKS {
            let Some(ti) = s.tracks.iter().position(|t| t.name == *name) else {
                continue;
            };
            let t = &s.tracks[ti];
            let Some(rv) = t.fx.iter().find_map(|f| match f {
                FxSpec::Reverb(x) => Some(x.clone()),
                _ => None,
            }) else {
                continue;
            };
            let ev = super::stats::expand(s, name);
            let Some(t0) = ev
                .iter()
                .map(|e| e.beat)
                .filter(|&x| (edge - 4.0..edge).contains(&x))
                .reduce(f64::max)
            else {
                continue;
            };
            if ev
                .iter()
                .any(|e| e.beat > t0 + 1e-9 && e.beat < edge + THROW_HOLD)
            {
                continue;
            }
            let len = edge + THROW_HOLD - t0;
            let end = t0 + len + THROW_BACK;
            let params = [("fx.reverb.mix", THROW, rv.mix)];
            // 既存のオートメーションの点がスローの間にあれば置かない (動きを壊さない)
            let lanes: Vec<_> = params.iter().map(|x| lane(s, ti, x.0)).collect();
            if lanes
                .iter()
                .flatten()
                .any(|&(x, _, _)| x > t0 - 1e-9 && x < end + 1e-9)
            {
                continue;
            }
            let at = Pos {
                bar: (t0 / 4.0) as u32 + 1,
                beat: t0 % 4.0 + 1.0,
            };
            for ((param, hi, base), pts) in params.into_iter().zip(&lanes) {
                // 前後の値は既存のオートメーションの値 (無ければチェーンの値)。頭は段差で上げ、終わりは元の線に戻す
                let (v0, v1) = (
                    lane_at(pts, t0).unwrap_or(base),
                    lane_at(pts, end).unwrap_or(base),
                );
                let hi = hi.max(v0);
                let clip = format!("throw_{v0}_{hi}_{v1}_{len}");
                s.clips.entry(clip.clone()).or_insert_with(|| Clip {
                    pickup: 0.0,
                    notes: None,
                    env: Some(
                        crate::score::Envelope::parse(&format!(
                            "0={v0} 0={hi} {len}={hi} {}={v1}",
                            len + THROW_BACK
                        ))
                        .unwrap(),
                    ),
                    curve: Curve::Lin,
                });
                s.tracks[ti].clips.push(Placement {
                    clip,
                    at,
                    loops: 1,
                    transpose: 0,
                    octave: 0,
                    follow: Follow::None,
                    param: Some(param.into()),
                    ahead: 0.0,
                });
            }
            break;
        }
    }
}

/// トラック `ti` の `param` のオートメーションの点 (拍, 値, 次の点まで指数か)。描画のレーンと同じく配置をまたいで時刻順に並べる
pub(super) fn lane(s: &crate::score::Draft, ti: usize, param: &str) -> Vec<(f64, f32, bool)> {
    let mut pts = vec![];
    for pl in &s.tracks[ti].clips {
        if pl.param.as_deref() != Some(param) {
            continue;
        }
        let c = &s.clips[&pl.clip];
        let Some(env) = &c.env else {
            continue;
        };
        for k in 0..pl.loops {
            let base = super::beat_of(pl.at) + k as f64 * c.body_len() - c.pickup;
            pts.extend(
                env.0
                    .iter()
                    .map(|&(b, v)| (base + b, v, c.curve == Curve::Exp)),
            );
        }
    }
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    pts
}

/// 点の列の `x` 拍での値 (描画の `Lane::value` と同じ補間)。最初の点より前は None
pub(super) fn lane_at(pts: &[(f64, f32, bool)], x: f64) -> Option<f32> {
    let i = pts.iter().rposition(|p| p.0 <= x)?;
    let (x0, v0, exp) = pts[i];
    let Some(&(x1, v1, _)) = pts.get(i + 1) else {
        return Some(v0);
    };
    let r = ((x - x0) / (x1 - x0)) as f32;
    Some(if exp {
        v0 * (v1 / v0).powf(r)
    } else {
        v0 + (v1 - v0) * r
    })
}

/// 空いている境界の FX の値の土台: 控えめ (ハウス・テクノ系。FX なしの境界 30〜40% を目安)
pub const SPACE_CALM: SpaceDef = SpaceDef {
    at: &[(Part::Verse, 0.1), (Part::Outro, 0.1)],
    up: &[
        (Fx::RiserShort, 1.5),
        (Fx::RevClap, 1.0),
        (Fx::RevKick, 0.5),
        (Fx::RevCrash, 0.5),
    ],
    down: &[(Fx::FallShort, 1.5), (Fx::Downlift, 1.0)],
    swap: 0.4,
    throw: 0.5,
};

/// 空いている境界の FX の値の土台: 多め (トランス・ハード系・big room。FX なしの境界 10〜20% を目安)
pub const SPACE_BUSY: SpaceDef = SpaceDef {
    at: &[
        (Part::Intro, 0.3),
        (Part::Verse, 0.3),
        (Part::Outro, 0.3),
        (Part::Build, 0.3),
        (Part::Break, 0.3),
    ],
    up: &[
        (Fx::RiserShort, 1.5),
        (Fx::Uplift, 1.0),
        (Fx::RevClap, 1.0),
        (Fx::RevCrash, 0.5),
    ],
    down: &[(Fx::Downlift, 1.0), (Fx::FallShort, 1.0), (Fx::Impact, 0.5)],
    swap: 0.3,
    throw: 0.6,
};

/// キメの小節 `bar` のタム回し (ユーロビートの最後のサビの前。docs/genres/eurobeat.md 4 章): 2 拍目から 16 分で
/// 高いタムから低いタムへ下りる。タムのトラックはこの型の曲だけ作る (リバーブは付けない。リバーブの本数を増やさない)
fn toms(b: &mut Builder, bar: u32) {
    if !b.has("toms") {
        b.track(
            "toms",
            super::sound::drum(crate::synth::DrumKind::Tom, |d| {
                (d.tune, d.decay, d.tone) = (-5.0, 0.8, 0.5)
            }),
            0.22,
            0.0,
            vec![crate::fx::FxSpec::Eq(crate::fx::Eq {
                hp: 70.0,
                ..Default::default()
            })],
            (Follow::None, 0),
        );
    }
    b.notes(
        "fill_tom_kime",
        ".:4 8:16@90 8@80 8@95 8@85 5@95 5@85 5@100 5@90 3@100 3@95 1@110 1@120",
    );
    b.put("toms", "fill_tom_kime", bar, 1);
}
