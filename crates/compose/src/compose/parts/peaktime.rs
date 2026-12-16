//! peak-time から上げた部品 (作曲の中の描画。docs/compose_split_plan.md 1.6)。使うジャンル: peak-time・hard-techno

use crate::score::{ChordBars, ChordProg, Clip, Follow, NoteSeq, Placement, Pos, Score};

/// ランブルの大きさの目標 (8 小節の 4 つ打ちをランブルだけで鳴らした後半 4 小節の RMS、dBFS。マスターを通さない)
const RUMBLE_RMS: f64 = -27.0;

/// ランブルの音量を、試しに鳴らして測った大きさで決める。ランブルは長く伸ばしたキックをリバーブで重ねるので、
/// 前の拍の余韻と次の拍が同じ高さで干渉し、キックの高さ (主音に合わせた tune)・テンポ・リバーブの大きさの
/// 組み合わせで大きさが 9 dB ほど変わる (計算で予測しにくい)。曲のテンポで 8 小節だけ描画して揃える (数十 ms)
pub(crate) fn level_rumble(s: &mut Score) {
    let Some(ri) = s.tracks.iter().position(|t| t.name == "rumble") else {
        return;
    };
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
    // キックは duck のトリガーにだけ使う (音量 0)
    x.tracks.retain(|t| t.name == "kick" || t.name == "rumble");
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
        if t.name == "kick" {
            t.volume = 0.0;
        }
    }
    x.master.fx.clear();
    x.master.clips.clear();
    x.master.volume = 1.0;
    let pcm = crate::render(&x).unwrap().pcm;
    let tail = &pcm[pcm.len() / 2..];
    let ms = tail.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / tail.len() as f64;
    let db = 10.0 * ms.max(1e-20).log10();
    let v = s.tracks[ri].volume as f64 * 10f64.powf((RUMBLE_RMS - db) / 20.0);
    s.tracks[ri].volume = ((v * 1000.0).round() / 1000.0) as f32;
}
