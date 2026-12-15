//! acid-techno 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use crate::score::{SectionKind, Token};
use crate::synth::{ModSrc, Wave};

pub(super) const LIMITS: Limits = Limits {
    // 暗いジャンルの例外 (peaktime と同じ): スケールは短調・フリギア・ドリアだけ (短調系 10 割。明るさの設定では長調系も)
    minor_max: 1.0,
    ..Limits::DEFAULT
};

/// 303 の決め手の計測: (主旋律のアクセントの割合, 2 本目の 303 (`acid_line`) のスライドの割合, 主旋律のカットオフのオートメーションの (最小, 最大) Hz,
/// ドロップ・ヴァースの小節あたりの和音 (chords・pad) の発音数)
pub(crate) struct Acid {
    pub(crate) accent: f64,
    pub(crate) slide: f64,
    pub(crate) cutoff: (f32, f32),
    pub(crate) chords: f64,
}

pub(crate) fn acid(s: &Score) -> Acid {
    let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
    let (mut n, mut acc) = (0, 0);
    let mut seen = std::collections::BTreeSet::new();
    for c in lead.clips.iter().filter(|c| c.param.is_none()) {
        if !seen.insert(&c.clip) {
            continue;
        }
        for t in s.clips[&c.clip].notes.iter().flat_map(|x| x.0.iter()) {
            if let Token::Note { vel, .. } = t {
                n += 1;
                // 強弱の揺らぎ (sound::expression) の後なので、アクセント (122) とほか (86) の間で分ける
                acc += vel.is_some_and(|v| v >= 108) as usize;
            }
        }
    }
    let line: Vec<bool> = s
        .clips
        .get("acid_line")
        .and_then(|c| c.notes.as_ref())
        .map_or(vec![], |x| {
            x.0.iter()
                .filter_map(|t| match t {
                    Token::Note { tie, .. } => Some(*tie),
                    _ => None,
                })
                .collect()
        });
    let mut cut = (f32::MAX, f32::MIN);
    for c in lead
        .clips
        .iter()
        .filter(|c| c.param.as_deref() == Some("filter.cutoff"))
    {
        for &(_, v) in &s.clips[&c.clip].env.as_ref().unwrap().0 {
            cut = (cut.0.min(v), cut.1.max(v));
        }
    }
    let spans: Vec<(f64, f64)> = s
        .sections
        .iter()
        .filter(|x| matches!(x.kind, SectionKind::Drop | SectionKind::Verse))
        .map(|x| ((x.at - 1) as f64 * 4.0, (x.at - 1 + x.bars) as f64 * 4.0))
        .collect();
    let bars = spans
        .iter()
        .map(|x| (x.1 - x.0) / 4.0)
        .sum::<f64>()
        .max(1.0);
    let mut on: Vec<f64> = ["chords", "pad"]
        .iter()
        .flat_map(|t| stats::expand(s, t))
        .map(|e| e.beat)
        .filter(|&b| spans.iter().any(|x| (x.0..x.1).contains(&b)))
        .collect();
    on.sort_by(f64::total_cmp);
    on.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    Acid {
        accent: acc as f64 / n.max(1) as f64,
        slide: line.iter().filter(|x| **x).count() as f64 / line.len().max(1) as f64,
        cutoff: cut,
        chords: on.len() as f64 / bars,
    }
}

/// アシッドテクノの形と決め手 (20 曲、docs/genres/acid-techno.md): 130〜138 BPM、2:00〜5:00、転調しない。主旋律 `lead` は
/// 303 (`techno_acid`、レゾナンス 0.75 以上) を drive で歪ませ、ステップ型 LFO (`step` → カットオフ・レゾナンス) を掛ける。
/// 主旋律の音の 2 割以上にアクセント、カットオフの掃引は 600 Hz 以下から 2 kHz 以上まで。2 本目の 303 (`arp`) はモノ
/// (glide あり) の 16 分のパターンで、音の 1 割以上がスライド。同じ seed の peaktime より和音 (chords・pad) の発音が少ない (20 曲の平均)
#[test]
fn acid_techno_shape() {
    let mut bad = vec![];
    let n = 20;
    let (mut sum, mut pt) = ([0.0; 3], 0.0);
    for seed in 1..=n {
        let s = generate(Genre::AcidTechno, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(130.0..=138.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        let ok = match &lead.inst {
            crate::score::Instrument::Synth(p) => {
                matches!(p.osc, Wave::Saw | Wave::Square)
                    && p.filter.reso >= 0.75
                    && p.mods.iter().filter(|m| m.src == ModSrc::Step).count() == 2
            }
            _ => false,
        };
        if synth_name(&s, "lead").as_deref() != Some("TechnoAcid")
            || !ok
            || !lead.fx.iter().any(|f| f.name() == "drive")
        {
            bad.push(format!("{seed}: lead が歪んだ 303 でない"));
        }
        let arp = s.tracks.iter().find(|t| t.name == "arp").unwrap();
        let mono = matches!(&arp.inst, crate::score::Instrument::Synth(p) if p.voices == 1 && p.glide > 0.0);
        if synth_name(&s, "arp").as_deref() != Some("TechnoAcid") || !mono {
            bad.push(format!("{seed}: arp がモノの 303 でない"));
        }
        let a = acid(&s);
        if a.accent < 0.2 || a.slide < 0.1 || a.cutoff.0 > 600.0 || a.cutoff.1 < 2000.0 {
            bad.push(format!(
                "{seed}: アクセント {:.2} スライド {:.2} カットオフ {:?}",
                a.accent, a.slide, a.cutoff
            ));
        }
        sum[0] += a.accent / n as f64;
        sum[1] += a.slide / n as f64;
        sum[2] += a.chords / n as f64;
        pt += acid(&generate(Genre::PeakTime, seed, &Options::default())).chords / n as f64;
    }
    println!(
        "アクセント {:.2}、スライド {:.2}、和音の発音 / 小節 {:.2} (peak-time {pt:.2})",
        sum[0], sum[1], sum[2]
    );
    if sum[2] > pt * 0.7 {
        bad.push(format!("和音の発音 {:.2} / peak-time {pt:.2}", sum[2]));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
