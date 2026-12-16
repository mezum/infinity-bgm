//! 強弱とフィルタの動き (docs/sound_design.md「強弱とフィルタの動き」) の回帰テストと計測の補助

use super::common::heavy_genres;
use crate::compose::internals::*;
use crate::compose::public::*;
use crate::score::{Instrument, Score, Token};
use crate::synth::{FilterMode, ModDst, ModSrc};

/// 展開した 1 音 (拍、ベロシティ)
pub(super) fn velocities(s: &Score, track: &str) -> Vec<(f64, u8)> {
    let Some(t) = s.tracks.iter().find(|t| t.name == track) else {
        return vec![];
    };
    let mut out = vec![];
    for p in t.clips.iter().filter(|p| p.param.is_none()) {
        let clip = &s.clips[&p.clip];
        let Some(seq) = &clip.notes else { continue };
        for k in 0..p.loops {
            let mut b = beat_of(p.at) + k as f64 * clip.body_len() - clip.pickup;
            for tok in &seq.0 {
                match tok {
                    Token::Note { dur, vel, .. } => {
                        out.push((b, vel.unwrap_or(crate::score::DEFAULT_VEL)));
                        b += dur;
                    }
                    Token::Rest { dur } => b += dur,
                    Token::Bar => {}
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// 拍の中の位置の区分: 0 = 小節頭、1 = 拍頭、2 = 8 分の裏、3 = 16 分 (ほか)
pub(super) fn grid_class(beat: f64) -> usize {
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

/// フィルタが時間で動く区間 (小節数、曲全体の小節数を上限)。音源のフィルタの LFO、LFO → カットオフの mods、
/// 値が変わるカットオフ・LFO の深さのオートメーション (hold は動きに数えない) を見る。フィルタの無い音源は 0
pub(super) fn filter_motion_bars(s: &Score, track: &str) -> f64 {
    let Some(t) = s.tracks.iter().find(|t| t.name == track) else {
        return 0.0;
    };
    let Instrument::Synth(p) = &t.inst else {
        return 0.0;
    };
    if p.filter.mode == FilterMode::Off {
        return 0.0;
    }
    let lfo_mod = p.mods.iter().any(|m| {
        m.dst == ModDst::Cutoff && matches!(m.src, ModSrc::Lfo1 | ModSrc::Lfo2) && m.depth != 0.0
    });
    let mut bars = vec![false; s.bars as usize];
    let mut lfo_on = vec![p.filter.lfo_depth != 0.0 || lfo_mod; s.bars as usize];
    let mut lfo_lane = vec![];
    for pl in &t.clips {
        let Some(param) = &pl.param else { continue };
        let clip = &s.clips[&pl.clip];
        let Some(env) = &clip.env else { continue };
        let at = beat_of(pl.at);
        let len = clip.len() * pl.loops as f64;
        if param == "filter.lfo_depth" {
            lfo_lane.push((at, env.0.iter().any(|x| x.1 != 0.0)));
            continue;
        }
        let moves = env.0.iter().any(|x| x.1 != env.0[0].1);
        if moves && (param == "filter.cutoff" || param.ends_with("lfo_depth")) {
            for b in (at / 4.0) as usize..((at + len) / 4.0).ceil() as usize {
                if b < bars.len() {
                    bars[b] = true;
                }
            }
        }
    }
    // LFO の深さのオートメーション: 配置の頭から次の配置の頭まで、その値 (0 以外なら動く)
    lfo_lane.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (i, &(at, on)) in lfo_lane.iter().enumerate() {
        let end = lfo_lane.get(i + 1).map_or(s.bars as f64 * 4.0, |x| x.0);
        for b in (at / 4.0) as usize..(end / 4.0).ceil() as usize {
            if b < lfo_on.len() {
                lfo_on[b] = on;
            }
        }
    }
    bars.iter().zip(&lfo_on).filter(|(a, b)| **a || **b).count() as f64
}

/// ベロシティ → カットオフの mods がある (フィルタのある音源)
pub(super) fn vel_cutoff(s: &Score, track: &str) -> bool {
    s.tracks.iter().find(|t| t.name == track).is_some_and(|t| {
        matches!(&t.inst, Instrument::Synth(p) if p.filter.mode != FilterMode::Off
            && p.mods.iter().any(|m| m.src == ModSrc::Velocity && m.dst == ModDst::Cutoff && m.depth > 0.0))
    })
}

/// 強弱 (`sound::expression`): 各ジャンル 2 曲で、ハットはベロシティを 3 種類以上・幅 10 以上持ち、ハット・ベース・コード・
/// 鍵盤・アルペジオ・主旋律のうち 3 本以上が同じく強弱を持つ (ダブステップはベースのウォブルを除くので 3 本)。チップチューンはアルペジオが 2A03 の音量の 16 段に乗る
#[test]
fn velocity_has_dynamics() {
    let mut bad = vec![];
    for g in heavy_genres() {
        for seed in [1, 2] {
            let s = generate(g, seed, &Options::default());
            let mut n = 0;
            for t in &s.tracks {
                let v = velocities(&s, &t.name);
                if g == Genre::Chiptune {
                    let step = |x: u8| x as f64 / 127.0 * 15.0;
                    let off = v
                        .iter()
                        .filter(|x| (step(x.1) - step(x.1).round()).abs() > 0.06);
                    if t.name == "arp" && off.count() > 0 {
                        bad.push(format!("{g:?} {seed}: arp に 16 段でない音量"));
                    }
                    continue;
                }
                let set: std::collections::BTreeSet<u8> = v.iter().map(|x| x.1).collect();
                let wide = set.len() >= 3 && set.last().unwrap() - set.first().unwrap() >= 10;
                let part = ["hat", "bass", "chords", "keys", "arp", "lead", "lead2"];
                n += (part.contains(&t.name.as_str()) && wide) as usize;
                if t.name == "hat" && !wide {
                    bad.push(format!("{g:?} {seed}: hat {set:?}"));
                }
            }
            if g != Genre::Chiptune && n < 3 {
                bad.push(format!("{g:?} {seed}: 強弱のあるトラック {n} 本"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// フィルタの動き (`sound::expression`): チップチューン・シンセウェーブ・J-core 以外の各ジャンル 2 曲で、フィルタが時間で動く
/// シンセのトラックが 3 本以上あり、うち 2 本以上は曲の半分以上の小節で動く
#[test]
fn filter_moves_in_songs() {
    let mut bad = vec![];
    for g in heavy_genres() {
        // J-core は音程のあるパートの主役が fm4 (フィルタが無く、明るさは変調の包絡とベロシティで動く)
        if matches!(g, Genre::Chiptune | Genre::Synthwave | Genre::JCore) {
            continue;
        }
        for seed in [1, 2] {
            let s = generate(g, seed, &Options::default());
            let m: Vec<f64> = s
                .tracks
                .iter()
                .map(|t| filter_motion_bars(&s, &t.name) / s.bars as f64)
                .filter(|&x| x > 0.0)
                .collect();
            let half = m.iter().filter(|&&x| x >= 0.5).count();
            if m.len() < 3 || half < 2 {
                bad.push(format!(
                    "{g:?} {seed}: 動くトラック {} 本、半分以上 {half} 本",
                    m.len()
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
