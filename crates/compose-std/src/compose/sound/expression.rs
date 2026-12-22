//! 強弱とフィルタの動き (docs/sound_design.md「強弱とフィルタの動き」): 打ち込みが平板に聞こえないよう、
//! 音符の位置・音程・長さは変えずに、ベロシティとフィルタのオートメーションだけを足す。
//!
//! - ベロシティ: 役割 (`vary::role`) ごとの拍の中の位置の強弱 (小節頭 / 拍頭 / 8 分の裏 / 16 分)、主旋律・アルペジオの
//!   高い音・長い音を少し強く、ベースのオクターブ上を弱く、人が弾くような小さな揺らぎ。既にベロシティを書いた clip
//!   (ハットの型・アシッドのアクセント・フィル・ロール・ハモリ) は型を保ち、揺らぎだけ足す。clip ごとに強弱を付けた後で
//!   2 乗平均を元に戻す (トラックの音量・ミックスのバランスを変えない)
//! - ベロシティ → カットオフ: フィルタのある音源に足し、ベロシティ 100 で元のカットオフになるよう補う
//!   (カットオフのオートメーションがあるトラックには足さない。その値がずれるため)
//! - フィルタの LFO: パッド・コード・アルペジオ・ベースに拍に同期したゆっくりの LFO (`filter.lfo_depth` を
//!   セクションの頭で切り替える)。カットオフを既に動かすセクション (ビルド・イントロのスイープ) と、LFO を持つ音源は除く
//! - 型として残すもの: キック (サイドチェインの検出元)・サブ・ダブステップのベース (ウォブル)・トランスのコード (ゲート)・
//!   ユーロビートのリード (punch)。チップチューンは 2A03 の音量の 16 段に丸め、揺らぎとフィルタの動きは無し。
//!   シンセウェーブはレトロさが型なので強弱を半分にし、フィルタの動きは足さない
//! - 乱数は専用の系列 (`expression`。ドラムの刻みの変種は `expression-groove`)。既存の乱数の並びは変わらない

use super::vary::{Role, role};
use crate::GenreDef;
use crate::compose::{Builder, Family, Part, Plan, Rng};
use crate::score::{Instrument, Pitch, Token};
use crate::synth::{FilterMode, ModDst, ModRoute, ModSrc};
use std::collections::{BTreeMap, BTreeSet};

/// 主旋律のアクセント (docs/melody_issues_plan.md M8。ユーザーの決定 +10〜15 %): フックの頭 (主題の単位の clip の最初の音)・
/// 食い (拍の頭の 16 分前に始まり拍の頭をまたぐ音)・頂点 (トラックの最高音) を強くする割合。強弱の深さ
/// (`SoundDef::expression`) を掛けるので、synthwave・chiptune (深さ 0.5) は半分。2 乗平均は clip ごとに戻す
const LEAD_ACCENT: f64 = 0.12;

/// ベロシティ → カットオフの深さ (オクターブ、ベロシティ 1.0 あたり)
const VEL_CUTOFF: f32 = 0.6;
const VEL_CUTOFF_BASS: f32 = 0.4;

/// 作曲の最後 (`form::gaps` の後、`finish` の前) に呼ぶ
pub fn apply(b: &mut Builder, p: &Plan) {
    let g = p.genre;
    let chip = g.family == Family::Chip;
    // 強弱の深さ (1 = 既定)
    let k = g.sound.expression;
    let mut r = Rng::new(p.seed, "expression");
    // ドラムの刻みの変種 (`rhythm::DRUMS`) の揺らぎは別の系列で付け、`expression` の系列は変種に替える前の clip
    // (`groove_origin`) で引いた時と同じだけ進める (曲ごとの刻みの選び方でほかのトラックの揺らぎが変わらない)
    let mut rg = Rng::new(p.seed, "expression-groove");
    // バッキングを定義したジャンル (backing.rs) の和音・アルペジオは別の系列 (型の選び方でほかのトラックの揺らぎが変わらない)
    let mut rb = Rng::new(p.seed, "expression-backing");
    // 長いヴァースの主題の断片 (`Tease::Long`) も別の系列 (足した clip でほかのトラックの揺らぎが変わらない)
    let mut rv = Rng::new(p.seed, "expression-verse-tease");
    // 複数のトラックで使う clip (重ねの写し・ゴーストキック) は、使うトラックの付け方が揃うときだけ
    let mut uses: BTreeMap<String, BTreeSet<Option<Shape>>> = BTreeMap::new();
    for t in &b.tracks {
        for c in t.clips.iter().filter(|c| c.param.is_none()) {
            let o = groove_origin(b, &c.clip).unwrap_or(c.clip.clone());
            uses.entry(o).or_default().insert(shape(g, &t.name));
        }
    }
    let mut done: BTreeSet<String> = uses
        .into_iter()
        .filter(|u| u.1.len() > 1)
        .map(|u| u.0.to_string())
        .collect();
    // ただし主旋律 (lead) の clip は、付け方の違うトラック (主旋律の層・ドロップの重ね・旋律をなぞるベース) が写して
    // 鳴らしても lead の付け方で付ける (同じ clip なので写した側も同じ強弱で鳴る。飛ばすと主旋律の強弱が消える)。
    // 乱数は専用の系列 (ほかのトラックの揺らぎが変わらない)
    let lead_shape = shape(g, "lead");
    // トラックごとの最高音 (主旋律のアクセントの頂点)
    let tops: Vec<Option<f64>> = b
        .tracks
        .iter()
        .map(|t| {
            t.clips
                .iter()
                .filter(|c| c.param.is_none())
                .filter_map(|c| b.clips.get(&c.clip)?.notes.as_ref())
                .flat_map(|s| &s.0)
                .filter_map(|t| match t {
                    Token::Note { pitches, .. } => height(pitches),
                    _ => None,
                })
                .reduce(f64::max)
        })
        .collect();
    let lead_top = b
        .tracks
        .iter()
        .position(|t| t.name == "lead")
        .and_then(|i| tops[i]);
    let mut rl = Rng::new(p.seed, "expression-lead");
    let relead: BTreeSet<String> = b
        .tracks
        .iter()
        .filter(|t| t.name == "lead" && lead_shape.is_some())
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.is_none() && done.remove(&c.clip))
        .map(|c| c.clip.clone())
        .collect();
    for ti in 0..b.tracks.len() {
        let name = b.tracks[ti].name.clone();
        let Some(shape) = shape(g, &name) else {
            continue;
        };
        let own = g.backing.is_some() && matches!(name.as_str(), "chords" | "arp");
        let own_top = if shape == Shape::Lead { tops[ti] } else { None };
        let names: Vec<(String, f64)> = b.tracks[ti]
            .clips
            .iter()
            .filter(|c| c.param.is_none())
            .map(|c| (c.clip.clone(), c.at.beat - 1.0))
            .collect();
        for (clip, off) in names {
            let relead = relead.contains(&clip);
            let shape = if relead { lead_shape.unwrap() } else { shape };
            let origin = groove_origin(b, &clip);
            // 変種に替える前ならここで元の clip を付けていた: 元の clip があれば付け、無ければ (スウィングの写しが
            // 作られていない) 音の数だけ系列を進める
            if let Some(o) = &origin
                && done.insert(o.clone())
            {
                if let Some(c) = b.clips.get_mut(o) {
                    let pickup = c.pickup;
                    if let Some(seq) = &mut c.notes
                        && !keeps_shape(o, &seq.0)
                    {
                        let r = if own { &mut rb } else { &mut r };
                        velocity(&mut seq.0, off - pickup, pickup, shape, k, chip, None, r);
                    }
                } else if let Some(seq) = b
                    .clips
                    .get(o.trim_end_matches("_sw"))
                    .and_then(|c| c.notes.as_ref())
                    && !keeps_shape(o, &seq.0)
                {
                    let n = seq
                        .0
                        .iter()
                        .filter(|t| matches!(t, Token::Note { .. }))
                        .count();
                    let r = if own { &mut rb } else { &mut r };
                    for _ in 0..n {
                        r.f();
                    }
                }
            }
            if !done.insert(clip.clone()) {
                continue;
            }
            let c = b.clips.get_mut(&clip).unwrap();
            let pickup = c.pickup;
            if let Some(seq) = &mut c.notes
                && !keeps_shape(&clip, &seq.0)
            {
                let r = if own {
                    &mut rb
                } else if relead {
                    &mut rl
                } else if clip.starts_with(crate::compose::VERSE_TEASE) {
                    &mut rv
                } else if origin.is_some() {
                    &mut rg
                } else {
                    &mut r
                };
                let top = if relead { lead_top } else { own_top };
                velocity(&mut seq.0, off - pickup, pickup, shape, k, chip, top, r);
            }
        }
    }
    if chip {
        return;
    }
    vel_cutoff(b, g);
    if g.sound.filter_lfo {
        filter_lfo(b, p);
    }
}

/// ドラムの刻みの変種 (`rhythm::DRUMS`。スウィングの写し `_sw` も) なら、替える前の clip の名前 (スウィングの写しは、
/// 元の clip に 16 分があって `sound::groove` が写しを作る時だけ `_sw` を付ける)
fn groove_origin(b: &Builder, clip: &str) -> Option<String> {
    let (base, sw) = match clip.strip_suffix("_sw") {
        Some(b) => (b, true),
        None => (clip, false),
    };
    let o = crate::compose::rhythm::DRUMS
        .iter()
        .find(|d| d.0 == base)?
        .2;
    let sixteenth = b
        .clips
        .get(o)
        .and_then(|c| c.notes.as_ref())
        .is_some_and(|s| {
            s.0.iter().any(
                |t| matches!(t, Token::Note { dur, .. } | Token::Rest { dur } if *dur < 0.5 - 1e-9),
            )
        });
    Some(if sw && sixteenth {
        format!("{o}_sw")
    } else {
        o.to_string()
    })
}

/// 強弱の形そのものが意味を持つ clip (揺らぎも掛けない): ビルドのロール・ハモリ・連打 (`_rep`)・主旋律の下支え
/// (`under*`)・フィル・ロール・ギャップのフィル・変わり目の FX と、書いたベロシティが単調に増える / 減る clip
/// (クレッシェンド・フェードイン)。ハモリ・連打・下支えは旋律との強さの順 (旋律 > 連打 > ハモリ > 下支え) を保つため
fn keeps_shape(name: &str, toks: &[Token]) -> bool {
    use crate::compose::stats::{is_chop, is_harm, is_roll};
    let named = is_roll(name)
        || is_harm(name)
        || is_chop(name)
        || ["under", "fill", "roll", "gap_fill", "fx_"]
            .iter()
            .any(|p| name.starts_with(p));
    let v: Vec<u8> = toks
        .iter()
        .filter_map(|t| match t {
            Token::Note { vel, .. } => *vel,
            _ => None,
        })
        .collect();
    let distinct = v.iter().collect::<BTreeSet<_>>().len();
    let mono =
        distinct >= 3 && (v.windows(2).all(|w| w[0] <= w[1]) || v.windows(2).all(|w| w[0] >= w[1]));
    named || mono
}

/// 強弱の付け方
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Shape {
    /// 揺らぎだけ (クラップ・スネア)
    Humanize,
    Hat,
    Perc,
    Bass,
    Chords,
    Arp,
    Lead,
}

fn shape(g: &'static GenreDef, name: &str) -> Option<Shape> {
    let (r, _) = role(name);
    Some(match r {
        Role::Kick | Role::Pad | Role::Fixed => return None,
        Role::Cymbal if matches!(name, "crash" | "ohat") => Shape::Humanize,
        Role::Cymbal => Shape::Hat,
        Role::Drum if name == "perc" => Shape::Perc,
        Role::Drum => Shape::Humanize,
        _ if g.sound.steady.contains(&name) => return None,
        Role::Bass => Shape::Bass,
        Role::Chords => Shape::Chords,
        Role::Keys => Shape::Chords,
        Role::Arp => Shape::Arp,
        Role::Lead if g.family == Family::Euro && matches!(name, "lead" | "riff") => return None,
        Role::Lead => Shape::Lead,
    })
}

/// 拍の中の位置: 0 = 小節頭、1 = 拍頭、2 = 8 分の裏、3 = 16 分ほか
fn grid(beat: f64) -> usize {
    let on = |q: f64| ((beat / q) - (beat / q).round()).abs() < 1e-6;
    if on(4.0) {
        0
    } else if on(1.0) {
        1
    } else if on(0.5) {
        2
    } else {
        3
    }
}

/// 音の高さの目安 (スケールの段数。和音は最高音)
fn height(ps: &[Pitch]) -> Option<f64> {
    ps.iter()
        .filter_map(|p| match *p {
            Pitch::Degree { deg, oct, .. } => Some((deg + 7 * oct) as f64),
            Pitch::Hit => None,
        })
        .reduce(f64::max)
}

/// 平均 0・標準偏差 1 にして ±1.5 で切る
fn z(xs: &[f64]) -> Vec<f64> {
    let n = xs.len().max(1) as f64;
    let m = xs.iter().sum::<f64>() / n;
    let sd = (xs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt();
    xs.iter()
        .map(|x| {
            if sd < 1e-9 {
                0.0
            } else {
                ((x - m) / sd).clamp(-1.5, 1.5)
            }
        })
        .collect()
}

/// 1 つの clip のベロシティを付け直す。`start` は clip の頭 (アウフタクト `pickup` を含む) の小節内の位置 (拍)。
/// `top` は主旋律のアクセントの頂点の高さ
#[allow(clippy::too_many_arguments)]
fn velocity(
    toks: &mut [Token],
    start: f64,
    pickup: f64,
    shape: Shape,
    k: f64,
    chip: bool,
    top: Option<f64>,
    r: &mut Rng,
) {
    // (トークンの番号, 小節内の位置, 長さ, 高さ, 元のベロシティ, アクセント)
    let mut ns = vec![];
    let mut t = start;
    let mut head = true;
    let eps = 1e-6;
    for (i, tok) in toks.iter().enumerate() {
        match tok {
            Token::Note {
                pitches, dur, vel, ..
            } => {
                let h = height(pitches);
                let pos = t.rem_euclid(4.0);
                // フックの頭: アウフタクトの後の最初の音
                let first = head && t >= start + pickup - eps;
                head &= !first;
                // 食い: 拍の頭の 16 分前に始まり、拍の頭をまたぐ
                let push = (pos.fract() - 0.75).abs() < eps && *dur > 0.25 + eps;
                let peak = h.is_some() && h == top;
                ns.push((i, pos, *dur, h, *vel, first || push || peak));
                t += dur;
            }
            Token::Rest { dur } => t += dur,
            Token::Bar => {}
        }
    }
    if ns.is_empty() {
        return;
    }
    // 既にベロシティを書いた clip は型を保ち、揺らぎだけ
    let designed = ns.iter().any(|n| n.4.is_some());
    let shape = if designed { Shape::Humanize } else { shape };
    let grid_w: [f64; 4] = match shape {
        Shape::Humanize | Shape::Lead => [1.0; 4],
        Shape::Hat => [1.0, 0.95, 0.8, 0.68],
        Shape::Perc => [1.0, 0.95, 0.85, 0.75],
        Shape::Bass => [1.0, 0.96, 0.88, 0.8],
        Shape::Chords => [1.0, 0.95, 0.88, 0.84],
        Shape::Arp => [1.0, 0.93, 0.86, 0.8],
    };
    let hs: Vec<f64> = ns.iter().map(|n| n.3.unwrap_or(0.0)).collect();
    let zh = z(&hs);
    let zd = z(&ns.iter().map(|n| n.2.ln()).collect::<Vec<_>>());
    let low = hs.iter().copied().fold(f64::INFINITY, f64::min);
    let jitter = match shape {
        _ if chip => 0.0,
        Shape::Hat | Shape::Perc => 0.04,
        _ => 0.03,
    };
    let v0: Vec<f64> = ns
        .iter()
        .map(|n| n.4.unwrap_or(crate::score::DEFAULT_VEL) as f64)
        .collect();
    let mut v1: Vec<f64> = vec![];
    for (j, n) in ns.iter().enumerate() {
        let mut w = grid_w[grid(n.1)];
        match shape {
            // 高い音・長い音を少し強く、小節頭を少し強く
            Shape::Lead => {
                w *= (1.0 + 0.05 * zh[j]) * (1.0 + 0.05 * zd[j]);
                if grid(n.1) == 0 {
                    w *= 1.03;
                }
                if n.5 {
                    w *= 1.0 + LEAD_ACCENT;
                }
            }
            Shape::Arp => w *= 1.0 + 0.04 * zh[j],
            // オクターブ上 (最低音から 7 段以上) を弱く
            Shape::Bass if hs[j] >= low + 7.0 => w *= 0.9,
            _ => {}
        }
        let w = 1.0 - k * (1.0 - w);
        // 乱数は音ごとに必ず引く (系列の長さを形に依らず揃える)
        let x = r.f() * 2.0 - 1.0;
        v1.push(v0[j] * w * (1.0 + jitter * x));
    }
    // 2 乗平均を元に戻す
    let p0: f64 = v0.iter().map(|v| v * v).sum();
    let p1: f64 = v1.iter().map(|v| v * v).sum();
    let g = (p0 / p1.max(1e-9)).sqrt();
    for (j, n) in ns.iter().enumerate() {
        let mut v = (v1[j] * g).clamp(1.0, 127.0);
        if chip {
            // 2A03 の音量は 16 段
            v = ((v / 127.0 * 15.0).round() / 15.0 * 127.0).max(1.0);
        }
        let v = v.round() as u8;
        if let Token::Note { vel, .. } = &mut toks[n.0] {
            *vel = (v != crate::score::DEFAULT_VEL || vel.is_some()).then_some(v);
        }
    }
}

/// フィルタのある音源 (ベース・コード・鍵盤・アルペジオ・主旋律) にベロシティ → カットオフを足す。ベロシティ 100 で
/// 元のカットオフになるよう、カットオフを下げて補う。カットオフのオートメーションがあるトラックと、既にある音源は除く
fn vel_cutoff(b: &mut Builder, g: &'static GenreDef) {
    for t in &mut b.tracks {
        let Some(shape) = shape(g, &t.name) else {
            continue;
        };
        if matches!(shape, Shape::Humanize | Shape::Hat | Shape::Perc) {
            continue;
        }
        if t.clips
            .iter()
            .any(|c| c.param.as_deref() == Some("filter.cutoff"))
        {
            continue;
        }
        let Instrument::Synth(s) = &mut t.inst else {
            continue;
        };
        // フォルマントのフィルタはカットオフの値を使わない (変調だけが山をずらす) ので補えず、強い音ほど声が細くなる
        if matches!(s.filter.mode, FilterMode::Off | FilterMode::Formant)
            || s.mods
                .iter()
                .any(|m| m.src == ModSrc::Velocity && m.dst == ModDst::Cutoff)
        {
            continue;
        }
        let d = if shape == Shape::Bass {
            VEL_CUTOFF_BASS
        } else {
            VEL_CUTOFF
        };
        s.mods.push(ModRoute {
            src: ModSrc::Velocity,
            dst: ModDst::Cutoff,
            depth: d,
        });
        let base = crate::score::DEFAULT_VEL as f32 / 127.0;
        s.filter.cutoff = (s.filter.cutoff * (-d * base).exp2()).round();
    }
}

/// 拍に同期したゆっくりのフィルタの LFO (周期の拍, 深さのオクターブ)
fn lfo_of(name: &str) -> Option<(f32, f32)> {
    match role(name).0 {
        Role::Pad | Role::Chords => Some((32.0, 0.35)),
        Role::Arp => Some((16.0, 0.4)),
        Role::Bass => Some((32.0, 0.2)),
        _ => None,
    }
}

/// パッド・コード・アルペジオ・ベースに、セクションの頭で切り替えるフィルタの LFO を足す。周期はセクションの区切り
/// (4 小節の格子) の倍数で、曲頭に位相を揃えるので、深さを切り替える時点の LFO は 0 (段差が出ない)。
/// ビルドと、カットオフ (音源かチェーンの頭のフィルタ) を動かすオートメーションが始まるセクションは 0 (既存のスイープを揺らさない)
fn filter_lfo(b: &mut Builder, p: &Plan) {
    let g = p.genre;
    let mut puts = vec![];
    for t in &mut b.tracks {
        let Some((period, depth)) = lfo_of(&t.name) else {
            continue;
        };
        if g.sound.steady.contains(&t.name.as_str()) {
            continue;
        }
        let Instrument::Synth(s) = &mut t.inst else {
            continue;
        };
        let lfo_mod = s
            .mods
            .iter()
            .any(|m| m.dst == ModDst::Cutoff && matches!(m.src, ModSrc::Lfo1 | ModSrc::Lfo2));
        let plays = t.clips.iter().any(|c| c.param.is_none());
        if !plays || s.filter.mode == FilterMode::Off || s.filter.lfo_depth != 0.0 || lfo_mod {
            continue;
        }
        // カットオフが動く配置の拍 (音源のフィルタと、チェーンの頭のフィルタ。ニューディスコの鍵盤はヴァースで
        // `fx.filter.cutoff` を開いていくので、そこに LFO を重ねない)
        let sweeps: Vec<f64> = t
            .clips
            .iter()
            .filter(|c| {
                matches!(
                    c.param.as_deref(),
                    Some("filter.cutoff" | "fx.filter.cutoff")
                )
            })
            .filter(|c| {
                b.clips[&c.clip]
                    .env
                    .as_ref()
                    .is_some_and(|e| e.0.iter().any(|x| x.1 != e.0[0].1))
            })
            .map(|c| super::super::beat_of(c.at))
            .collect();
        s.filter.lfo_period = period;
        let mut last = 0.0;
        for sec in &p.secs {
            let (a, e) = (sec.at as f64 * 4.0 - 4.0, sec.end() as f64 * 4.0 - 4.0);
            let busy = sec.part == Part::Build || sweeps.iter().any(|&x| a <= x && x < e);
            let v = if busy { 0.0 } else { depth };
            if v != last {
                puts.push((t.name.clone(), sec.at, v));
                last = v;
            }
        }
    }
    for (name, at, v) in puts {
        b.hold(&name, "filter.lfo_depth", at, v);
    }
}
