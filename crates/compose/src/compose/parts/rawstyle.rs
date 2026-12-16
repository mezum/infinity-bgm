//! rawstyle から上げた部品。使うジャンル: rawstyle・gabber・uk-hardcore (`hardclip`)

use crate::compose::{Builder, Part, Plan};
use crate::fx::FxSpec;

/// ドロップのキックの音程の型 (2 小節 × 4 拍。コードの根音からのスケールの段)。曲ごとに 1 つ
pub(crate) const PITCH_PATTERNS: &[[i32; 8]] = &[
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 2],
    [0, 0, 0, 2, 0, 0, -1, 0],
    [0, 0, 2, 0, 0, 0, 4, 2],
    [0, 0, 0, 0, 0, 0, 1, 2],
    [0, 2, 0, 0, 0, 2, 4, 0],
];

/// `{type: hardclip, …}` (段 2 のエフェクトプラグイン)
pub(crate) fn hardclip(drive: f32, ceiling: f32, bias: f32) -> FxSpec {
    serde_saphyr::from_str(&format!(
        "{{type: hardclip, drive: {drive}, ceiling: {ceiling}, bias: {bias}}}"
    ))
    .expect("hardclip は組み込みのプラグイン")
}

/// 最後でない 16 小節のドロップで、主旋律の最高音が前半にあるとき、オクターブ上の重ね (`lead2`。共通の処理は後半に置く)
/// を前半へ移す (リフの主題は前半と後半が同じ型なので、最高音は前半に来る。山を最高音のブロックに揃える)
pub(crate) fn climax_layer(b: &mut Builder, p: &Plan) {
    let last = p.secs.iter().rfind(|x| x.part == Part::Drop).map(|x| x.at);
    for s in &p.secs {
        let (a, n, e) = (s.at, s.bars, s.end());
        let h = a + n / 2;
        if s.part != Part::Drop
            || n < 16
            || Some(a) == last
            || p.peaks.get(&a).is_none_or(|&c| c >= h)
        {
            continue;
        }
        let in_half = |bar: u32, from: u32, to: u32| bar >= from && bar < to;
        let lead: Vec<crate::score::Placement> = b
            .tracks
            .iter()
            .find(|t| t.name == "lead")
            .map(|t| {
                t.clips
                    .iter()
                    .filter(|c| {
                        c.param.is_none()
                            && in_half(c.at.bar, a, h)
                            && !crate::compose::stats::is_harm(&c.clip)
                            && !crate::compose::stats::is_under(&c.clip)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let copies: Vec<crate::score::Placement> = lead
            .into_iter()
            .filter_map(|mut c| {
                let len = (b.clips[&c.clip].body_len() / 4.0).round() as u32;
                if len == 0 {
                    return None;
                }
                // 後半へまたぐ繰り返しは前半の分だけ
                c.loops = c.loops.min((h - c.at.bar) / len);
                c.octave += 1;
                (c.loops > 0).then_some(c)
            })
            .collect();
        let Some(t) = b.tracks.iter_mut().find(|t| t.name == "lead2") else {
            continue;
        };
        t.clips
            .retain(|c| c.param.is_some() || !in_half(c.at.bar, h, e));
        t.clips.extend(copies);
        t.clips.sort_by(|x, y| {
            (x.at.bar, x.at.beat)
                .partial_cmp(&(y.at.bar, y.at.beat))
                .unwrap()
        });
    }
}
