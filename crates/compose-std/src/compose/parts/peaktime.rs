//! peak-time から上げた部品 (作曲の中の描画。docs/compose_split_plan.md 1.6)。使うジャンル: peak-time・hard-techno (`level_rumble`)、
//! peak-time・acid-techno・detroit-techno (`thin_seams`)

use crate::score::{ChordBars, ChordProg, Clip, Draft, Follow, NoteSeq, Placement, Pos};

/// ランブルの大きさの目標 (8 小節の 4 つ打ちをランブルだけで鳴らした後半 4 小節の RMS、dBFS。マスターを通さない)
const RUMBLE_RMS: f64 = -27.0;

/// ランブルの音量を、試しに鳴らして測った大きさで決める。ランブルは長く伸ばしたキックをリバーブで重ねるので、
/// 前の拍の余韻と次の拍が同じ高さで干渉し、キックの高さ (主音に合わせた tune)・テンポ・リバーブの大きさの
/// 組み合わせで大きさが 9 dB ほど変わる (計算で予測しにくい)。曲のテンポで 8 小節だけ描画して揃える (数十 ms)
pub fn level_rumble(s: &mut Draft) {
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
    let pcm = crate::render(&x.lower().unwrap()).unwrap().pcm;
    let tail = &pcm[pcm.len() / 2..];
    let ms = tail.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / tail.len() as f64;
    let db = 10.0 * ms.max(1e-20).log10();
    let v = s.tracks[ri].volume as f64 * 10f64.powf((RUMBLE_RMS - db) / 20.0);
    s.tracks[ri].volume = ((v * 1000.0).round() / 1000.0) as f32;
}

/// 構成の雛形の 32 小節の山 (16 + 16 のセクションに割る) の継ぎ目の変わり目の FX (リバースのシンバル・クラップ・キック、インパクト) を、
/// 継ぎ目ごとに `keep` の確率で残し、残りは外す (表の 1 行の途中なのでセクションの頭ほど迎えない。控えめのジャンルの FX なしの境界
/// 30〜40 % を保つ。docs/form_per_genre.md 13 章)。`Hooks::arranged` から呼ぶ。乱数は専用の系列 `row-seam-fx`。
/// 使うジャンル: peak-time・acid-techno・detroit-techno
pub fn thin_seams(b: &mut crate::compose::Builder, p: &crate::compose::Plan, keep: f64) {
    use crate::compose::Part;
    let mut rng = crate::compose::Rng::new(p.seed, "row-seam-fx");
    for s in p.secs.iter().filter(|s| s.part == Part::Drop) {
        if crate::compose::form::row_span(p, s).is_none_or(|r| r.0 == s.at) || rng.chance(keep) {
            continue;
        }
        for t in b
            .tracks
            .iter_mut()
            .filter(|t| ["rev_crash", "rev_clap", "rev_kick", "impact"].contains(&t.name.as_str()))
        {
            t.clips
                .retain(|pl| pl.param.is_some() || pl.at != Pos::bar(s.at));
        }
    }
}
