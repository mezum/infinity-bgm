//! hard-techno 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use crate::score::{Score, SectionKind as K};
use crate::synth::{ModDst, ModSrc};

pub(super) const LIMITS: Limits = Limits {
    // 暗いジャンルの例外 (peaktime と同じ): スケールは短調・フリギア・ドリアだけ (短調系 10 割。明るさの設定では長調系も)
    minor_max: 1.0,
    ..Limits::DEFAULT
};

/// 展開の区切りの計測: (ヴァース・ビルド・ドロップ・ブレイクのうち 8 小節以下の割合, 最初のドロップの小節)
fn sections(s: &Score) -> (f64, u32) {
    let body: Vec<_> = s
        .sections
        .iter()
        .filter(|x| matches!(x.kind, K::Verse | K::Build | K::Drop | K::Break))
        .collect();
    let short = body.iter().filter(|x| x.bars <= 8).count() as f64 / body.len().max(1) as f64;
    let first = s
        .sections
        .iter()
        .find(|x| x.kind == K::Drop)
        .map_or(0, |x| x.at);
    (short, first)
}

/// ハードテクノの形と決め手 (20 曲、docs/genres/hard-techno.md): 145〜155 BPM、2:00〜5:00、転調しない、同じ seed で同じ譜面。
/// キックのチェーンに drive (キットの techno を歪ませる)、ランブルは全部の曲。主旋律 `lead` は 303 でないリフの音色を drive で
/// 歪ませ、ステップ型 LFO (`step` → カットオフ・レゾナンス・音量) を掛ける。同じ seed の peaktime より 8 小節以下の区切りが多い (20 曲の平均)
#[test]
fn hard_techno_shape() {
    let g = Genre::HardTechno;
    let mut bad = vec![];
    let n = 20;
    let (mut short, mut first, mut pt_short, mut pt_first) = (0.0, 0.0, 0.0, 0.0);
    for seed in 1..=n {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(145.0..=155.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        let track = |name: &str| s.tracks.iter().find(|t| t.name == name);
        if !track("kick").is_some_and(|t| t.fx.iter().any(|f| f.name() == "drive")) {
            bad.push(format!("{seed}: キックが歪んでいない"));
        }
        if !track("rumble").is_some_and(|t| t.fx.iter().any(|f| f.name() == "drive")) {
            bad.push(format!("{seed}: 歪んだランブルが無い"));
        }
        let lead = track("lead").unwrap();
        let steps = match &lead.inst {
            crate::score::Instrument::Synth(p) => p
                .mods
                .iter()
                .filter(|m| m.src == ModSrc::Step)
                .map(|m| m.dst)
                .collect::<Vec<_>>(),
            _ => vec![],
        };
        let name = synth_name(&s, "lead").unwrap_or_default();
        if name == "TechnoAcid"
            || steps != [ModDst::Cutoff, ModDst::Reso, ModDst::Amp]
            || !lead.fx.iter().any(|f| f.name() == "drive")
        {
            bad.push(format!("{seed}: lead が {name} {steps:?}"));
        }
        let (a, b) = sections(&s);
        short += a / n as f64;
        first += b as f64 / n as f64;
        let (a, b) = sections(&generate(Genre::PeakTime, seed, &Options::default()));
        pt_short += a / n as f64;
        pt_first += b as f64 / n as f64;
    }
    println!(
        "8 小節以下の区切り {short:.2} (peaktime {pt_short:.2})、最初のドロップ {first:.1} 小節目 (peaktime {pt_first:.1})"
    );
    if short < pt_short + 0.1 {
        bad.push(format!(
            "8 小節以下の区切り {short:.2} / peaktime {pt_short:.2}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 早いドロップ (docs/genres/hard-techno.md 2 章): seed 1〜60 のうち 4〜6 割は、セットアップ 8 小節と 8 小節のあと 17 小節目に
/// 最初のドロップ。最初のドロップの小節の分布 (17 小節目の割合・平均・最頻) と長さの範囲を出す
#[test]
fn hard_techno_early_drop() {
    let n = 60;
    let mut firsts = vec![];
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for seed in 1..=n {
        let s = generate(Genre::HardTechno, seed, &Options::default());
        firsts.push(sections(&s).1);
        let sec = s.bars as f64 * 240.0 / s.tempo[0].bpm;
        (lo, hi) = (lo.min(sec), hi.max(sec));
    }
    let at17 = firsts.iter().filter(|&&b| b == 17).count() as f64 / n as f64;
    let mean = firsts.iter().sum::<u32>() as f64 / n as f64;
    let mode = (1..=200)
        .max_by_key(|b| (firsts.iter().filter(|&x| x == b).count(), std::cmp::Reverse(*b)))
        .unwrap();
    let mut hist = std::collections::BTreeMap::new();
    for b in &firsts {
        *hist.entry(*b).or_insert(0) += 1;
    }
    println!(
        "最初のドロップ: 17 小節目 {at17:.2}、平均 {mean:.1}、最頻 {mode} {hist:?}、長さ {lo:.0}〜{hi:.0} 秒"
    );
    assert!((0.4..=0.6).contains(&at17), "17 小節目の最初のドロップ {at17:.2}");
}
