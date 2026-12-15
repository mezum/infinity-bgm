//! minimal-techno 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use crate::compose::*;
use crate::score::SectionKind;
use std::collections::BTreeSet;

pub(super) const LIMITS: Limits = Limits {
    // 短調系 (短調 5 割・ドリア 3 割) が 8 割。ミクソリディア 2 割
    minor_max: 0.85,
    ..Limits::DEFAULT
};

/// 決め手の計測 (1 曲): ドロップの小節で鳴るトラックの数の平均、谷 (ヴァース・ブレイク) の小節で鳴るトラックの数の平均、
/// 1 小節あたりの発音数 (全トラック。同じ拍の和音は 1 発)、和音 (chords・pad) の 1 発の音の数 (ピッチクラス) の平均
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Minimal {
    pub(crate) drop_tracks: f64,
    pub(crate) valley_tracks: f64,
    pub(crate) notes_per_bar: f64,
    pub(crate) voices: f64,
}

impl Minimal {
    /// 山と谷の編成の差 (トラックの数)
    pub(crate) fn rise(&self) -> f64 {
        self.drop_tracks - self.valley_tracks
    }
}

pub(crate) fn minimal(s: &Score) -> Minimal {
    // 小節ごとに鳴っているトラックの集合と、全体の発音数
    let mut bars: Vec<BTreeSet<&str>> = vec![BTreeSet::new(); s.bars as usize + 2];
    let mut hits = 0usize;
    for t in &s.tracks {
        let beats: BTreeSet<i64> = stats::expand_hits(s, &t.name)
            .iter()
            .map(|e| (e.beat * 48.0).round() as i64)
            .collect();
        hits += beats.len();
        for b in beats {
            if let Some(x) = bars.get_mut((b / 192) as usize + 1) {
                x.insert(t.name.as_str());
            }
        }
    }
    let mean = |kinds: &[SectionKind]| {
        let v: Vec<usize> = s
            .sections
            .iter()
            .filter(|x| kinds.contains(&x.kind))
            .flat_map(|x| x.at..x.at + x.bars)
            .filter_map(|b| bars.get(b as usize).map(|x| x.len()))
            .collect();
        v.iter().sum::<usize>() as f64 / v.len().max(1) as f64
    };
    let (mut n, mut pcs) = (0usize, 0usize);
    for t in ["chords", "pad"] {
        for (_, v) in stats::chord_voicings(s, t) {
            n += 1;
            pcs += v
                .iter()
                .fold(0u16, |m, &x| m | 1 << x.rem_euclid(12))
                .count_ones() as usize;
        }
    }
    Minimal {
        drop_tracks: mean(&[SectionKind::Drop]),
        valley_tracks: mean(&[SectionKind::Verse, SectionKind::Break]),
        notes_per_bar: hits as f64 / s.bars as f64,
        voices: pcs as f64 / n.max(1) as f64,
    }
}

/// `n` 曲の平均
pub(crate) fn minimal_mean(g: Genre, n: u64) -> Minimal {
    let mut m = Minimal::default();
    for seed in 1..=n {
        let d = minimal(&generate(g, seed, &Options::default()));
        let k = 1.0 / n as f64;
        m.drop_tracks += d.drop_tracks * k;
        m.valley_tracks += d.valley_tracks * k;
        m.notes_per_bar += d.notes_per_bar * k;
        m.voices += d.voices * k;
    }
    m
}

/// ミニマルテクノの形 (20 曲、docs/genres/minimal-techno.md): 124〜130 BPM、2:00〜5:00、転調しない、同じ seed で同じ譜面、
/// 和音の 1 発の音の数の平均は 2.1 以下 (1 音・空虚 5 度。sus などで 3 音になる和音が少しある)。同じ seed の peaktime・detroit-techno・tech-house と比べて (20 曲の平均): ドロップで鳴るトラックの数・
/// 1 小節あたりの発音数・和音の音の数・山と谷の編成の差がどれよりも小さい
#[test]
fn minimal_techno_shape() {
    let mut bad = vec![];
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::MinimalTechno, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(124.0..=130.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        if s != generate(Genre::MinimalTechno, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が違う"));
        }
        let d = minimal(&s);
        if d.voices > 2.1 {
            bad.push(format!("{seed}: {d:?}"));
        }
    }
    let me = minimal_mean(Genre::MinimalTechno, n);
    println!("minimal-techno {me:?} (山と谷の差 {:.2})", me.rise());
    for g in [Genre::PeakTime, Genre::DetroitTechno, Genre::TechHouse] {
        let o = minimal_mean(g, n);
        println!("{} {o:?} (山と谷の差 {:.2})", g.def().id, o.rise());
        if me.drop_tracks >= o.drop_tracks - 1.0
            || me.notes_per_bar >= o.notes_per_bar * 0.8
            || me.voices >= o.voices
            || me.rise() >= o.rise()
        {
            bad.push(format!("{} と分かれない: {me:?} / {o:?}", g.def().id));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
