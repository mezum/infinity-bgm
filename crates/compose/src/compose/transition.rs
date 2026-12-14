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
pub(super) enum Fx {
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
}

impl Fx {
    pub(super) fn track(self) -> &'static str {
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
        }
    }

    /// 小節頭で終わる (配置位置より前に鳴る) 種類か
    pub(super) fn lead_in(self) -> bool {
        matches!(
            self,
            Fx::RevCrash | Fx::RevKick | Fx::RevClap | Fx::Uplift | Fx::ChipSweep | Fx::ChimeUp
        )
    }
}

/// オーケストラヒットの 1 発 (follow: chord の度数で和音を 2 オクターブ半に重ねる。1 オクターブ下の根音が
/// 低弦・ティンパニの重さ、上の 3 度が金管・高弦の輝き。docs/sound_design.md「オーケストラヒット」)
pub(super) const ORCH_HIT: &str = "[1, 1 5 8 10]:4 .:2.";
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
pub(super) fn orch_hits(b: &mut Builder, p: &Plan) {
    // big room・トランス・ニューディスコの orch トラックは合いの手 (`orch_fills`) とその後の頭の 1 発だけ
    if !b.has(Fx::OrchHit.track()) || p.genre.family != Family::Euro {
        return;
    }
    let mut rng = Rng::new(p.seed, "orch");
    if let Some(k) = p.kime
        && rng.chance(P_ORCH_KIME)
    {
        orch_clip(b, "fx_orch_kime", ORCH_KIME, k);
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
pub(crate) struct TransitionDef {
    /// オーケストラヒットの合いの手を入れる曲の割合 (曲ごとに 2〜4 か所)
    pub(crate) orch_fill: f64,
    /// ドロップの頭へのリバースシンバルの長さ (拍) と重み (直前が 16 小節以上のとき)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub(crate) long_rev: &'static [(f64, f64)],
    /// ドロップの頭: リバースシンバルの確率 (外れたらリバースクラップ)
    pub(crate) rev_crash: f64,
    /// ドロップの頭: ビルドの最後の 1 拍をリバースキックで埋める確率
    pub(crate) rev_kick: f64,
    /// ドロップの頭: 4 割でアップリフターを重ねる
    pub(crate) uplift: bool,
    /// ドロップの頭: (インパクト, サブドロップ) の確率
    pub(crate) impact: (f64, f64),
    /// ブレイクの入り: 6 割でダウンリフター (外れたら 3 割でインパクト)
    pub(crate) downlift: bool,
    /// ウインドチャイムの確率 (ブレイクの入りの下降, 落ちサビの頭の上昇)
    pub(crate) chimes: (f64, f64),
}

impl TransitionDef {
    /// 既定値 (変わり目の FX を使わない)
    pub(crate) const DEFAULT: TransitionDef = TransitionDef {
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

/// 展開の直前の合いの手のオーケストラヒット (orch トラックのある曲: ユーロビート・big room・トランス・ニューディスコ)。
/// セクションの変わり目 (と、サビ・リフの途中の 8 小節フレーズの頭) の直前の 1 小節で、ギャップ・キメ・ロール・
/// チャイム・既存のオケヒ・後半を抜くリズム変化 (`acc_stop`) の無いところから曲ごとに 2〜4 か所を選び (吸い込み系の FX・
/// スネアのフィルのある所は重みを下げる)、最後の打を次の小節の頭の 1 発に繋ぐ。キックのリズム変化 (`acc_*`) がある小節は同じ
/// リズムにする。主旋律・ロールを置いた後 (`emit_melody` の後) に呼ぶ。乱数は専用の系列 (既存のオケヒは変わらない)
pub(super) fn orch_fills(b: &mut Builder, p: &Plan) {
    use Part::*;
    if !b.has(Fx::OrchHit.track()) {
        return;
    }
    let mut rng = Rng::new(p.seed, "orch_fill");
    if !rng.chance(p.genre.transition.orch_fill) {
        return;
    }
    let fx_tracks = [
        Fx::Impact,
        Fx::SubDrop,
        Fx::Downlift,
        Fx::OrchHit,
        Fx::ChimeUp,
        Fx::ChimeDown,
    ]
    .map(Fx::track);
    // 変わり目の直前の小節 `a - 1` で鳴っているものが `f(トラック, clip)` に当たるか
    let sounding = |a: u32, f: &dyn Fn(&str, &str) -> bool| {
        b.tracks.iter().any(|t| {
            t.clips
                .iter()
                .any(|pl| pl.param.is_none() && sounds_in(b, pl, a - 1) && f(&t.name, &pl.clip))
        })
    };
    // 入れない: ギャップ (無音を壊す)・キメ・ロール (濁る)・チャイム・既存のオケヒ・後半を抜くリズム変化
    let busy = |a: u32| {
        let gap = p
            .secs
            .iter()
            .any(|s| s.end() == a && matches!(s.var, super::form::Var::Gap(_)));
        gap || p.kime == Some(a - 1)
            || sounding(a, &|t, c| {
                fx_tracks.contains(&t)
                    || super::stats::is_roll(c)
                    || (t == "snare" && c.starts_with("roll"))
                    || (t == "kick" && c == "acc_stop")
            })
    };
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
        let acc = b
            .tracks
            .iter()
            .filter(|t| t.name == "kick")
            .flat_map(|t| &t.clips)
            .find(|pl| pl.at == Pos::bar(a - 1) && pl.clip.starts_with("acc_"))
            .map(|pl| pl.clip.clone());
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
pub(super) fn fx_at(b: &mut Builder, fx: Fx, bar: u32, beats: f64) {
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
pub(super) fn transitions(b: &mut Builder, p: &Plan) {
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
        b.put("kick", "kime", m - 1, 1);
        b.put("bass", "bass_kime", m - 1, 1);
        b.put("pad", "chord_kime", m - 1, 1);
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
