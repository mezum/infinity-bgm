//! hard-techno から上げた部品。使うジャンル: hard-techno・electro-house・future-house・prog-house・psytrance

use crate::compose::Builder;
use crate::score::Pos;

/// トラック `track` のノートの配置のうち、`from`〜`to` 小節に始まるものを外す。`to` をまたいで続く配置 (小節の整数倍の
/// clip) は `to` 以降の分を残す
pub(crate) fn clear_notes(b: &mut Builder, track: &str, from: u32, to: u32) {
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) else {
        return;
    };
    let mut rest = vec![];
    t.clips.retain(|pl| {
        if pl.param.is_some() || pl.at.bar < from || pl.at.bar >= to {
            return true;
        }
        let body = b.clips[&pl.clip].body_len() / 4.0;
        if pl.at.beat == 1.0 && body.fract() == 0.0 && body >= 1.0 {
            let body = body as u32;
            let skip = (to - pl.at.bar).div_ceil(body);
            if skip < pl.loops {
                let mut x = pl.clone();
                x.at = Pos::bar(pl.at.bar + skip * body);
                x.loops -= skip;
                rest.push(x);
            }
        }
        false
    });
    t.clips.extend(rest);
}
