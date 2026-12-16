//! deep-house から上げた部品。使うジャンル: deep-house・french-house・future-bass・nu-disco

use crate::compose::{Builder, Plan};
use crate::score::Chord;

/// 和音の 9 度 (根音の 1 つ上のスケールの音) が根音の半音上 (短 9 度) にならないか
fn ninth_ok(p: &Plan, chord: &str) -> bool {
    chord.split_whitespace().all(|c| {
        let rc = Chord::parse(c).unwrap().resolve(p.scale);
        p.scale.semis(rc.root_step + 1) - p.scale.semis(rc.root_step) != 1
    })
}

/// 9 度を積んだスタブ (名前が `prefix` で始まる clip。ディープハウスは `dstab_*`、ニューディスコは `nd9_*`) の配置のうち、
/// 鳴る小節に短 9 度になる和音 (長調の iii・短調の v や V など) を含むものを 4 和音の版 (`<名前>7`) に差し替える。
/// 編曲の後に呼ぶ (乱数は使わない)
pub(crate) fn safe_ninths(b: &mut Builder, p: &Plan, prefix: &str) {
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "chords") else {
        return;
    };
    for pl in t.clips.iter_mut().filter(|c| c.param.is_none()) {
        if !pl.clip.starts_with(prefix) || pl.clip.ends_with('7') {
            continue;
        }
        let bars = (pl.at.bar..pl.at.bar + pl.loops.max(1)).map(|bar| bar as usize - 1);
        if bars
            .filter_map(|i| p.chords.get(i))
            .any(|c| !ninth_ok(p, c))
        {
            pl.clip = format!("{}7", pl.clip);
        }
    }
}
