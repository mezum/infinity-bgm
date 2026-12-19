//! 作曲の側からシンセの差し込み口にオシレータを差す (`Draft::oscs`・`sound::wavetable`。docs/osc_plugin.md 7.1 の段 5)。
//! melodic-dubstep のウォブルの曲は bass に差す (`parts::growl`)。ここではリースの曲 (seed 1。差さない) に検査の中でだけ差す

use crate::compose::internals::sound::wavetable;
use crate::compose::public::*;
use crate::score::{Osc, Placement, Pos, Section};

/// テスト用の音色 (グロウルベース: 表 growl、lfo1 → osc1、位置のオートメーション) を melodic-dubstep の bass に差す。
/// 下ろして戻すと同じ、差さない曲は譜面に `oscs` が出ない、bass だけ描くと鳴り、差さないとき・オートメーションが無いときと違う音
#[test]
fn growl_insert_from_draft() {
    let g = find_genre("melodic-dubstep").unwrap();
    let s = generate(g, 1, &Options::default());
    assert!(s.oscs.is_empty() && !s.to_yaml().unwrap().contains("oscs"));
    let mut x = s.clone();
    x.oscs = vec![Osc {
        track: "bass".into(),
        osc: Some(wavetable("growl", 0.4)),
        ..Osc::default()
    }];
    let lowered = x.lower().unwrap();
    assert_eq!(
        crate::score::Draft::lift(&lowered)
            .unwrap()
            .lower()
            .unwrap(),
        lowered
    );
    // bass だけを、最初の音符の小節から 8 小節まで描く
    let one = |auto: bool, osc: bool| {
        let mut y = x.clone();
        y.tracks.retain(|t| t.name == "bass");
        let t = &mut y.tracks[0];
        let first = t
            .clips
            .iter()
            .filter(|c| c.param.is_none())
            .map(|c| c.at.bar)
            .min()
            .unwrap();
        if let crate::score::Instrument::Synth(p) = &mut t.inst {
            p.mods
                .push(serde_saphyr::from_str("{src: lfo1, dst: osc1, depth: 0.5}").unwrap());
            p.lfo1.sync = 0.5;
        }
        if auto {
            y.clips.insert(
                "wt".into(),
                serde_saphyr::from_str("{env: 0=0 32=1}").unwrap(),
            );
            t.clips.push(Placement {
                clip: "wt".into(),
                at: Pos::bar(first),
                param: Some("osc.position".into()),
                ..t.clips[0].clone()
            });
        }
        if !osc {
            y.oscs.clear();
        }
        y.prune_buses();
        y.bars = first + 7;
        let bars = y.bars;
        y.tracks[0].clips.retain(|c| c.at.bar <= bars);
        y.master.clips.clear();
        y.tracks[0].fx.clear();
        y.chords.retain(|c| c.at <= y.bars);
        y.sections = vec![Section {
            at: 1,
            bars: y.bars,
            ..y.sections[0].clone()
        }];
        y.tempo.retain(|c| c.at.bar <= y.bars);
        y.key.retain(|c| c.at.bar <= y.bars);
        crate::render(&y).unwrap().pcm
    };
    let a = one(true, true);
    assert!(a.iter().all(|v| v.is_finite()) && a.iter().any(|v| v.abs() > 0.01));
    assert!(a != one(false, true) && a != one(false, false));
}
