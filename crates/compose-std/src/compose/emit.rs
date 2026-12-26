//! 旋律を clip に切り出して置く: メロディの配置・ドロップの山・重ねるトラック

use super::Part::*;
use super::{
    BAR, Builder, Family, HARM_TRACKS, HARM_VEL, Harm, Mel, Note, Plan, ROLL_MATERIAL, ROLL_TRACKS,
    ROLL_VEL, ROLL_VOX_VEL, S16, SPREAD_TRACKS, SPREAD_VEL, Sec, UNDER_TRACKS, UNDER_VEL, beat_of,
    harmony, mel_pitch, melody, pos, respell, rhythm, stats,
};
use crate::score::{Clip, Curve, Follow, Placement, SectionKind};
use std::collections::BTreeMap;

/// ドロップ (開始小節) ごとのメロディの最高音の小節 (同じ高さなら最初)
pub(super) fn peaks(p: &Plan, mel: &Mel) -> BTreeMap<u32, u32> {
    let mut out = BTreeMap::new();
    for s in p.secs.iter().filter(|s| s.kind() == SectionKind::Drop) {
        let range = s.t()..s.t() + s.bars as i32 * BAR;
        let top = mel
            .tracks
            .values()
            .flat_map(|mt| mt.notes.iter().map(move |n| (mt, n)))
            .filter(|(_, n)| range.contains(&n.start) && n.role != melody::Role::Pickup)
            .max_by_key(|(mt, n)| (mel_pitch(p, mt, n), -n.start));
        if let Some((_, n)) = top {
            out.insert(s.at, (n.start / BAR) as u32 + 1);
        }
    }
    out
}

/// ドロップの山: メロディの最高音を含む 8 小節ブロック (セクションは 8 / 16 / 32 小節なので展開の区切りに揃う) を厚くする (高域のパッドを重ね、パッドの
/// フィルタを開き、ブロックの頭にクラッシュ、その前の小節にフィル)。ブロックの頭を返す
pub(super) fn climax_block(b: &mut Builder, p: &Plan, s: &Sec) -> Option<u32> {
    let peak = *p.peaks.get(&s.at)?;
    let cb = s.at + (peak - s.at) / 8 * 8;
    let end = (cb + 8).min(s.end());
    if cb > s.at && cb != s.at + 8 {
        b.put("crash", "hit", cb, 1);
        // 8 小節の区切りの前は fills() が置く
        if !(cb - s.at).is_multiple_of(8) {
            b.put("snare", "fill", cb - 1, 1);
        }
    }
    if b.has("pad2") {
        b.put("pad2", "pad", cb, end - cb);
    }
    // テクノ・サイケデリックトランスは高域のパッドの代わりにシェイカーの 16 分を足す
    if p.genre.arrange.climax_shaker {
        b.put("shaker", "shaker", cb, end - cb);
    }
    if p.genre.family != Family::Chip {
        let (open, back) = if p.genre.family == Family::Euro {
            (6500.0, 4000.0)
        } else {
            (5500.0, 3000.0)
        };
        b.hold("pad", "filter.cutoff", cb, open);
        if end < s.end() {
            b.hold("pad", "filter.cutoff", end, back);
        }
    }
    Some(cb)
}

/// メロディを clip に切り出して配置する。同じ形 (移調で一致するものを含む) の clip は使い回す
pub(super) fn emit_melody(b: &mut Builder, p: &Plan, h: &Harm, mut mel: Mel) {
    // アウフタクトの区間 (頭の前) で鳴っている他の音 (同じトラックの前のフレーズの末尾、別のメロディ
    // トラックの音) は、アウフタクトの手前で切る
    let mut spans: Vec<(i32, i32)> = vec![];
    for mt in mel.tracks.values() {
        let mut ps: Vec<&Note> = mt
            .notes
            .iter()
            .filter(|n| n.role == melody::Role::Pickup)
            .collect();
        ps.sort_by_key(|n| n.start);
        for n in ps {
            match spans.last_mut() {
                Some(sp) if sp.1 == n.start => sp.1 = n.start + n.len,
                _ => spans.push((n.start, n.start + n.len)),
            }
        }
    }
    for mt in mel.tracks.values_mut() {
        mt.notes.retain(|n| {
            n.role == melody::Role::Pickup || !spans.iter().any(|&(a, e)| (a..e).contains(&n.start))
        });
        for n in mt
            .notes
            .iter_mut()
            .filter(|n| n.role != melody::Role::Pickup)
        {
            for &(a, _) in &spans {
                if n.start < a && n.start + n.len > a {
                    n.len = a - n.start;
                }
            }
        }
    }
    // ロールのあるビルドの区間。そこでは vox のロングトーンを弱めてロールを主役にする
    let rolled: Vec<(i32, i32)> = p
        .secs
        .iter()
        .map(|x| (x.t(), x.t() + x.bars as i32 * BAR))
        .filter(|&(a, e)| {
            ROLL_TRACKS.iter().any(|r| {
                mel.tracks
                    .get(r.0)
                    .is_some_and(|mt| mt.notes.iter().any(|n| (a..e).contains(&n.start)))
            })
        })
        .collect();
    // 分散和音の音の位置 (鳴らすトラック, 16 分)
    let spread_at: Vec<(&str, i32)> = SPREAD_TRACKS
        .iter()
        .filter_map(|&(m, t)| mel.tracks.get(m).map(|mt| (t, mt)))
        .flat_map(|(t, mt)| mt.notes.iter().map(move |n| (t, n.start)))
        .collect();
    for (track, mut mt) in mel.tracks {
        // ハモリはリードのトラックに、弱い音で重ねる
        let harm = HARM_TRACKS.iter().position(|&x| x == track);
        // 下支え (underpin) は元の主旋律のトラックに、ハモリより弱い音で重ねる
        let under = UNDER_TRACKS.iter().find(|u| u.0 == track).map(|u| u.1);
        // 分散和音 (spread_euro) も元の主旋律のトラックに置く
        let spread = SPREAD_TRACKS.iter().find(|u| u.0 == track).map(|u| u.1);
        let under = under.or(spread);
        let track = match ROLL_TRACKS.iter().find(|r| r.0 == track) {
            Some(r) => r.1,
            None if harm.is_some() => "lead",
            None => under.unwrap_or(track),
        };
        for &harmony::Mod {
            bar, semis, kind, ..
        } in &p.mods
        {
            // 転調するセクションへのアウフタクトは旧キーの区間で鳴るので、新しいキーの高さになるよう書き直す
            let m = (bar as i32 - 1) * BAR;
            // 一時転調 (行き・戻り) のセクションには弱起を付けない (下がる転調・戻りの弱起は前のセクションの音域の外へ
            // 跳ぶ。準備の和音の後、転調の頭で入る)
            if kind != harmony::ModKind::Lift {
                mt.notes.retain(|n| {
                    !(n.role == melody::Role::Pickup && (m - BAR..m).contains(&n.start))
                });
                continue;
            }
            for n in mt
                .notes
                .iter_mut()
                .filter(|n| n.role == melody::Role::Pickup && (m - BAR..m).contains(&n.start))
            {
                // 準備のコード (新しいキーの V など) の上でコードトーンから外れたら、新しいキーのスケールの
                // 近くの構成音へ (浮いた音を残さない)。強拍か長い音で無ければ、構成音と半音でぶつからない音へ
                let mask = h.chord(n.start).mask;
                let pc = |(s, a): (i32, i32)| (p.scale.semis(s) + a).rem_euclid(12);
                let rub = |x| [1, 11].iter().any(|d| mask >> ((pc(x) + d) % 12) & 1 == 1);
                let ct = |x| mask >> pc(x) & 1 == 1;
                let orig = respell(p.scale, n.step, n.acc, semis);
                let cands = [0, -1, 1, -2, 2].map(|d| respell(p.scale, n.step + d, 0, semis));
                let loud = n.start % (8 * S16) == 0 || n.len >= 4 * S16;
                (n.step, n.acc) = *Some(&orig)
                    .filter(|&&x| ct(x))
                    .or_else(|| cands.iter().find(|&&x| ct(x)))
                    .or_else(|| cands.iter().find(|&&x| loud && !rub(x)))
                    .unwrap_or(&cands[0]);
            }
            // ユーロビートの駆け上がり (`euro_lift_run`) は、構成音へ寄せて同じ高さが続いたら、前の音より上の構成音
            // (新しいキーの音階の音) へ。ほかの系統は変えない
            if p.genre.family == Family::Euro {
                let semi = |(s, a): (i32, i32)| p.scale.semis(s) + a;
                let mut idx: Vec<usize> = (0..mt.notes.len())
                    .filter(|&i| {
                        let n = &mt.notes[i];
                        n.role == melody::Role::Pickup && (m - BAR..m).contains(&n.start)
                    })
                    .collect();
                idx.sort_by_key(|&i| mt.notes[i].start);
                for w in idx.windows(2) {
                    let (a, b) = (mt.notes[w[0]], mt.notes[w[1]]);
                    if semi((b.step, b.acc)) != semi((a.step, a.acc)) {
                        continue;
                    }
                    let mask = h.chord(b.start).mask;
                    let cands: Vec<(i32, i32)> = (1..=6)
                        .flat_map(|d| [0, 1, -1].map(|x| (a.step + d, x)))
                        .filter(|&x| {
                            semi(x) > semi((a.step, a.acc))
                                && (0..7).any(|k| {
                                    (p.scale.semis(k) + semis - semi(x)).rem_euclid(12) == 0
                                })
                        })
                        .collect();
                    let pc = |x: (i32, i32)| semi(x).rem_euclid(12);
                    // 構成音、無ければ構成音と半音でぶつからない音
                    let up = cands
                        .iter()
                        .find(|&&x| mask >> pc(x) & 1 == 1)
                        .or_else(|| {
                            cands.iter().find(|&&x| {
                                ![1, 11].iter().any(|d| mask >> ((pc(x) + d) % 12) & 1 == 1)
                            })
                        })
                        .copied();
                    // どちらも無ければそのまま (同じ高さの 2 打)
                    if let Some(x) = up {
                        (mt.notes[w[1]].step, mt.notes[w[1]].acc) = x;
                    }
                }
            }
        }
        mt.notes.sort_by_key(|n| n.start);
        // 重なり (アウフタクトが前のフレーズの末尾に食い込む等) は前の音を切り詰める
        for i in 1..mt.notes.len() {
            let s = mt.notes[i].start;
            let prev = &mut mt.notes[i - 1];
            if prev.start + prev.len > s {
                prev.len = s - prev.start;
            }
        }
        mt.notes.retain(|n| n.len > 0);
        let mut seen: Vec<(&str, melody::Shape, String, i32)> = vec![];
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for &(start, len, material, oct) in &mt.units {
            let (pickup, notes) = melody::cut(&mt.notes, start, len);
            // 単位の音が全部消えた (キメの小節と、スケールの音を含まない転調の準備の和音の上で休ませた音)
            // ときは、ユーロビートでは休符だけの clip を置いて、パートの連なりを 4 小節グリッドで切る
            // (B メロの最後の 2 小節が丸ごと抜けると、サビの 2 小節前で旋律が途切れる)
            if notes.is_empty() && (p.genre.family != Family::Euro || pickup > 0 || track != "vox")
            {
                continue;
            }
            let (key, s0) = melody::shape(pickup, &notes);
            // ロールは位置で強さが変わるので使い回さない
            let reuse = material != ROLL_MATERIAL;
            let (name, transpose) = match seen
                .iter()
                .find(|x| reuse && x.0 == material && x.1 == key)
            {
                Some(x) => (x.2.clone(), s0 - x.3),
                None => {
                    // 名前はトラックをまたいで一意にする (イントロ・アウトロの tease とヴァースの tease など)
                    // 16 分の連打に刻んだ clip (chop_euro) は名前の末尾で区別する (指標は連打を 1 音にまとめて数える)
                    let chop = notes.iter().any(|n| n.role == melody::Role::Repeat);
                    // 連打の一部を分散和音に移した主旋律の clip は末尾 `_arp_rep` (指標は休符をまたいで同じ高さの音をまとめる)
                    let holed = harm.is_none()
                        && under.is_none()
                        && spread_at
                            .iter()
                            .any(|&(t, x)| t == track && (start..start + len).contains(&x));
                    let suffix = match (chop, holed) {
                        (true, true) => stats::SPREAD_CHOP_SUFFIX,
                        (true, false) => stats::CHOP_SUFFIX,
                        _ => "",
                    };
                    let c = count.entry(material).or_insert(0);
                    let name = loop {
                        *c += 1;
                        let name = format!("{material}{c}{suffix}");
                        if !b.clips.contains_key(&name) {
                            break name;
                        }
                    };
                    let mut seq = melody::to_seq(pickup, &notes, len);
                    let v = match (harm, spread, under) {
                        (Some(k), ..) => Some(HARM_VEL[k]),
                        (_, Some(_), _) => Some(SPREAD_VEL),
                        (_, _, Some(_)) => Some(UNDER_VEL),
                        _ => None,
                    };
                    if let Some(v) = v {
                        for t in &mut seq.0 {
                            if let crate::score::Token::Note { vel, .. } = t {
                                *vel = Some(v);
                            }
                        }
                    }
                    if track == "vox" && rolled.iter().any(|&(a, e)| (a..e).contains(&start)) {
                        for t in &mut seq.0 {
                            if let crate::score::Token::Note { vel, .. } = t {
                                *vel = Some(ROLL_VOX_VEL);
                            }
                        }
                    }
                    // ロールはビルドの頭から終わりへ強くする (スネアロールのクレッシェンドに合わせる)
                    if material == ROLL_MATERIAL
                        && let Some(sec) = p
                            .secs
                            .iter()
                            .find(|x| (x.t()..x.t() + x.bars as i32 * BAR).contains(&start))
                    {
                        let (a, l) = (
                            (start - sec.t()) as f64 / (4 * S16) as f64,
                            sec.bars as f64 * 4.0,
                        );
                        let mut b = 0.0;
                        for t in &mut seq.0 {
                            match t {
                                crate::score::Token::Note { vel, dur, .. } => {
                                    let x = (a + b) / l;
                                    *vel = Some((ROLL_VEL.0 + (ROLL_VEL.1 - ROLL_VEL.0) * x) as u8);
                                    b += *dur;
                                }
                                crate::score::Token::Rest { dur } => b += *dur,
                                crate::score::Token::Bar => {}
                            }
                        }
                    }
                    b.clips.insert(
                        name.clone(),
                        Clip {
                            pickup: pickup as f64 / (4 * S16) as f64,
                            notes: Some(seq),
                            env: None,
                            curve: Curve::Lin,
                        },
                    );
                    seen.push((material, key, name.clone(), s0));
                    (name, 0)
                }
            };
            b.place(
                track,
                Placement {
                    clip: name,
                    at: pos(start as f64 / (4 * S16) as f64),
                    loops: 1,
                    transpose,
                    octave: oct,
                    follow: Follow::None,
                    param: None,
                    ahead: 0.0,
                },
            );
        }
    }
}

/// 低域とサイドチェインのレイヤー: ゴーストキック (kick_sc) にキックの配置を写し、サブベース (sub) に
/// ベースの配置を写す。サブは、ベースが裏拍だけのパターンなら持続音 (bass_sus) にしてキックでうねらせる
pub(super) fn layer_low(b: &mut Builder, p: &Plan) {
    let copy = |b: &Builder, from: &str| -> Vec<Placement> {
        b.tracks
            .iter()
            .find(|t| t.name == from)
            .map(|t| {
                t.clips
                    .iter()
                    .filter(|c| c.param.is_none())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    };
    if b.has("kick_sc") {
        for pl in copy(b, "kick") {
            b.place("kick_sc", pl);
        }
    }
    // テクノのランブル: ベースの鳴るヴァース・ビルド・ドロップだけ、キックの配置を写す (セットアップ・イントロ・
    // アウトロは前後の曲と重ねるので低域を薄く保つ)
    if b.has("rumble") {
        let on = |bar: u32| {
            p.secs
                .iter()
                .any(|s| matches!(s.part, Verse | Build | Drop) && s.at <= bar && bar < s.end())
        };
        for pl in copy(b, "kick") {
            if on(pl.at.bar) {
                b.place("rumble", pl);
            }
        }
    }
    if b.has("sub") {
        for mut pl in copy(b, "bass") {
            // 裏拍だけのパターン (4 小節版も) は持続音にする。ループ回数は小節数が同じになるように直す
            if pl.clip.starts_with("bass_") && !rhythm::on_kick(&pl.clip) {
                pl.loops = (pl.loops as f64 * b.clips[&pl.clip].body_len() / 4.0).round() as u32;
                pl.clip = "bass_sus".into();
            }
            b.place("sub", pl);
        }
    }
}

/// メロディのレイヤー: オクターブ上の重ね (ドロップ後半)、チップチューンのエコーと 3 度下のハーモニー
pub(super) fn layer_copies(b: &mut Builder, p: &Plan) {
    let lead: Vec<Placement> = b
        .tracks
        .iter()
        .find(|t| t.name == "lead")
        .map(|t| {
            t.clips
                .iter()
                .filter(|c| {
                    c.param.is_none() && !stats::is_harm(&c.clip) && !stats::is_under(&c.clip)
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let in_range = |pl: &Placement, from: u32, to: u32| pl.at.bar >= from && pl.at.bar < to;
    for s in &p.secs {
        match (p.genre.family, s.part) {
            (Family::Chip, ThemeA | ThemeB) => {
                // 2A03 の Pulse2: 前半はハーモニー (3 度下) / エコー (3 ステップ遅れ) を区間ごとに切り替える (docs 5.6)
                let (from, to) = if s.idx == 0 {
                    (s.at + s.bars / 2, s.end())
                } else {
                    (s.at, s.end())
                };
                let echo = (s.part == ThemeA) == (s.idx > 0);
                for pl in lead.iter().filter(|pl| in_range(pl, from, to)) {
                    let mut c = pl.clone();
                    // 転調するセクションへのアウフタクトは旧キーの区間で新しいキーの高さに書き直してある
                    // (emit_melody) ので、遅らせて転調の後に鳴るエコーは高さがずれ、3 度下のハモリは準備の和音と
                    // ぶつかる。どちらも重ねない
                    if p.mod_at(pl.at.bar).is_some() && b.clips[&pl.clip].pickup > 0.0 {
                        c.clip = no_pickup(b, &pl.clip);
                    }
                    if echo {
                        c.at = pos(beat_of(c.at) + 0.75);
                    } else {
                        c.transpose -= 2;
                    }
                    b.place("pulse2", c);
                }
            }
            (Family::Chip, _) => {}
            // 8 小節のドロップ (フェイク・右肩上がりの最初の山) は 4 小節目で変わらないよう重ねない
            (_, Drop) if s.bars >= 16 => {
                // ドロップ後半 8 小節 (最後のドロップは全体) で 1 オクターブ上を重ねる (docs 2.8 / 3.8)
                let last = p.secs.iter().rposition(|x| x.part == Drop)
                    == p.secs.iter().position(|x| std::ptr::eq(x, s));
                let from = if last { s.at } else { s.at + s.bars / 2 };
                // 同じモチーフを繰り返し (loop) で置くジャンル (テクノと、主題に同じ音のままの反復 `Op::Hook` があるジャンル) は、
                // 後半の頭をまたぐ繰り返しの後半の分だけ重ねる
                let hooks = p
                    .genre
                    .theme
                    .style
                    .forms
                    .iter()
                    .any(|f| f.contains(&melody::Op::Hook));
                if p.genre.arrange.lead_loops || hooks {
                    for pl in lead.iter().filter(|pl| pl.at.bar < from && pl.loops > 1) {
                        let len = (b.clips[&pl.clip].body_len() / 4.0).round() as u32;
                        let skip = (from - pl.at.bar).div_ceil(len.max(1));
                        if len > 0 && skip < pl.loops && pl.at.bar + skip * len == from {
                            let mut c = pl.clone();
                            (c.at.bar, c.loops, c.octave) = (from, pl.loops - skip, c.octave + 1);
                            b.place("lead2", c);
                        }
                    }
                }
                for pl in lead.iter().filter(|pl| in_range(pl, from, s.end())) {
                    let mut c = pl.clone();
                    c.octave += 1;
                    b.place("lead2", c);
                }
            }
            (Family::Euro, Riff) if s.idx > 0 => {
                for pl in lead.iter().filter(|pl| in_range(pl, s.at, s.end())) {
                    let mut c = pl.clone();
                    c.octave += 1;
                    b.place("lead2", c);
                }
            }
            _ => {}
        }
    }
}

/// アウフタクト (最初の小節線より前の音) を除いた clip の複製の名前 (`<名前>_np`)
fn no_pickup(b: &mut Builder, name: &str) -> String {
    let np = format!("{name}_np");
    let mut c = b.clips[name].clone();
    if let Some(seq) = &mut c.notes
        && let Some(i) = seq
            .0
            .iter()
            .position(|t| matches!(t, crate::score::Token::Bar))
    {
        seq.0.drain(..=i);
    }
    c.pickup = 0.0;
    b.clips.insert(np.clone(), c);
    np
}
