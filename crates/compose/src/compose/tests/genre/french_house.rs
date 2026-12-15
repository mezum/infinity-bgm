//! french-house 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use crate::compose::*;
use crate::fx::FxSpec;
use crate::score::Score;

pub(super) const LIMITS: Limits = Limits {
    // 短調系 (ドリア・短調) が 6 割、長調が 4 割の設計 + 余裕
    minor_max: 0.7,
    ..Limits::DEFAULT
};

/// ループ (和音のチョップ) の計測: (曲の小節のうち chords が鳴る割合, chords の型の種類数,
/// ループのトラック (chords・gtr・pad・bass) のうちチェーンのフィルタのカットオフが 5 オクターブ以上動くトラックの数,
/// chords のダッキングの深さ (無ければ 0), chords にフェイザーとビットクラッシュの両方がある)
fn loop_feats(s: &Score) -> (f64, usize, usize, f32, bool) {
    let chords = s.tracks.iter().find(|t| t.name == "chords").unwrap();
    let mut bars = std::collections::BTreeSet::new();
    let mut kinds = std::collections::BTreeSet::new();
    for c in chords.clips.iter().filter(|c| c.param.is_none()) {
        let len = (s.clips[&c.clip].body_len() / 4.0).ceil().max(1.0) as u32;
        for b in c.at.bar..c.at.bar + c.loops.max(1) * len {
            bars.insert(b);
        }
        kinds.insert(c.clip.trim_end_matches("_sw").trim_end_matches('7'));
    }
    let swept = ["chords", "gtr", "pad", "bass"]
        .iter()
        .filter_map(|n| s.tracks.iter().find(|t| t.name == *n))
        .filter(|t| {
            let (mut lo, mut hi) = (f32::MAX, 0.0f32);
            for c in t
                .clips
                .iter()
                .filter(|c| c.param.as_deref() == Some("fx.filter.cutoff"))
            {
                for &(_, v) in &s.clips[&c.clip].env.as_ref().unwrap().0 {
                    (lo, hi) = (lo.min(v), hi.max(v));
                }
            }
            hi > 0.0 && (hi / lo).log2() >= 5.0
        })
        .count();
    let duck = chords
        .fx
        .iter()
        .find_map(|f| match f {
            FxSpec::Duck(d) => Some(d.depth),
            _ => None,
        })
        .unwrap_or(0.0);
    let tex = chords.fx.iter().any(|f| matches!(f, FxSpec::Phaser(_)))
        && chords.fx.iter().any(|f| matches!(f, FxSpec::Crush(_)));
    (
        bars.len() as f64 / s.bars as f64,
        kinds.len(),
        swept,
        duck,
        tex,
    )
}

/// フレンチハウスの形と決め手 (20 曲、docs/genres/french-house.md): 120〜126 BPM、2:00〜5:00、同じ seed で同じ譜面。
/// ループのチョップ (chords) が曲の 5 割以上で鳴り、型は 1 曲 1 つ (7 度の版を除く)。ループのトラックの 3 本以上で
/// チェーンのローパスが 5 オクターブ以上動く。chords は深くダッキングし (depth 0.75 以上)、フェイザーとビットクラッシュを通す。
/// 同じ seed の nudisco と比べて (20 曲の平均) ループの鳴る割合が 1.2 倍以上、chords の型の種類が少なく、掃引するトラックが多い
#[test]
fn french_house_shape() {
    let mut bad = vec![];
    let n = 20;
    let (mut cover, mut nd_cover, mut swept, mut nd_swept) = (0.0, 0.0, 0.0, 0.0);
    let (mut kinds, mut nd_kinds) = (0.0, 0.0);
    for seed in 1..=n {
        let s = generate(Genre::FrenchHouse, seed, &Options::default());
        if s != generate(Genre::FrenchHouse, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(120.0..=126.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        let (c, k, w, d, t) = loop_feats(&s);
        if c < 0.5 || k > 1 || w < 3 || d < 0.75 || !t {
            bad.push(format!(
                "{seed}: ループ {c:.2}・型 {k}・掃引 {w} 本・ダッキング {d}・質感 {t}"
            ));
        }
        let (nc, nk, nw, _, _) = loop_feats(&generate(Genre::NuDisco, seed, &Options::default()));
        cover += c / n as f64;
        kinds += k as f64 / n as f64;
        nd_kinds += nk as f64 / n as f64;
        swept += w as f64 / n as f64;
        nd_cover += nc / n as f64;
        nd_swept += nw as f64 / n as f64;
    }
    println!(
        "ループの鳴る割合 {cover:.2} / {nd_cover:.2}、型の種類 {kinds:.2} / {nd_kinds:.2}、5 オクターブ以上の掃引 {swept:.2} / {nd_swept:.2} 本 (french / nu-disco)"
    );
    if cover < nd_cover * 1.2 || kinds >= nd_kinds || swept <= nd_swept {
        bad.push(format!(
            "nu-disco との差: ループ {cover:.2} / {nd_cover:.2}、掃引 {swept:.2} / {nd_swept:.2}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
