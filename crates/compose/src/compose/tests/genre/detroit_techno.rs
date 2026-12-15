//! detroit-techno 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use crate::score::{Instrument, Scale};
use crate::synth::DrumKind;

pub(super) const LIMITS: Limits = Limits {
    // 短調系 (ドリア 5 割・短調 3 割) が 8 割。長調 2 割
    minor_max: 0.85,
    ..Limits::DEFAULT
};

/// 決め手の計測 (1 曲): 4 音以上 (7 度・9 度を含む) の和音 (chords・pad) の鳴る小節の割合、和音の 1 発の音の数 (ピッチクラス) の平均、
/// 4 音以上 (7 度・9 度を含む) の和音の割合、ドリアか、perc がライドか、ハット・perc のスウィング (%)
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Detroit {
    pub(crate) chord_bars: f64,
    pub(crate) voices: f64,
    pub(crate) ext: f64,
    pub(crate) dorian: f64,
    pub(crate) ride: f64,
    pub(crate) swing: f64,
}

pub(crate) fn detroit(s: &Score) -> Detroit {
    let mut bars = std::collections::BTreeSet::new();
    let (mut n, mut pcs, mut ext) = (0usize, 0usize, 0usize);
    for t in ["chords", "pad"] {
        for (beat, v) in stats::chord_voicings(s, t) {
            let k = v
                .iter()
                .fold(0u16, |m, &x| m | 1 << x.rem_euclid(12))
                .count_ones() as usize;
            n += 1;
            pcs += k;
            ext += (k >= 4) as usize;
            if k >= 4 {
                bars.insert((beat / 4.0).floor() as i64);
            }
        }
    }
    let ride = s
        .tracks
        .iter()
        .find(|t| t.name == "perc")
        .is_some_and(|t| matches!(&t.inst, Instrument::Drum(d) if d.kind == DrumKind::Ride));
    Detroit {
        chord_bars: bars.len() as f64 / s.bars as f64,
        voices: pcs as f64 / n.max(1) as f64,
        ext: ext as f64 / n.max(1) as f64,
        dorian: (s.key[0].scale == Scale::Dorian) as u8 as f64,
        ride: ride as u8 as f64,
        swing: swing_of(s, "hat").unwrap_or(50.0),
    }
}

/// `n` 曲の平均
pub(crate) fn detroit_mean(g: Genre, n: u64) -> Detroit {
    let mut m = Detroit::default();
    for seed in 1..=n {
        let d = detroit(&generate(g, seed, &Options::default()));
        let k = 1.0 / n as f64;
        m.chord_bars += d.chord_bars * k;
        m.voices += d.voices * k;
        m.ext += d.ext * k;
        m.dorian += d.dorian * k;
        m.ride += d.ride * k;
        m.swing += d.swing * k;
    }
    m
}

/// デトロイトテクノの形 (20 曲、docs/genres/detroit-techno.md): 122〜130 BPM、2:00〜5:00、転調しない、同じ seed で同じ譜面。
/// 4 音以上 (7 度・9 度) の和音 (chords・pad) が曲の 6 割以上の小節で鳴り、和音の 5 割以上が 4 音以上、perc はライド、ハットに 52〜56 % の
/// シャッフル。同じ seed の peaktime・deephouse・acid-techno と比べて (20 曲の平均): 4 音以上の和音の鳴る小節が peaktime の 2 倍以上、
/// 4 音以上の和音の割合が peaktime の 2 倍以上、ドリアの曲が peaktime より多い、ライドの曲が peaktime より多い
#[test]
fn detroit_techno_shape() {
    let mut bad = vec![];
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::DetroitTechno, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(122.0..=130.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        if s != generate(Genre::DetroitTechno, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が違う"));
        }
        let d = detroit(&s);
        if d.chord_bars < 0.6 || d.ext < 0.5 || d.ride < 1.0 || !(52.0..=56.0).contains(&d.swing) {
            bad.push(format!("{seed}: {d:?}"));
        }
    }
    let me = detroit_mean(Genre::DetroitTechno, n);
    let pt = detroit_mean(Genre::PeakTime, n);
    println!("detroit-techno {me:?}\npeaktime {pt:?}");
    println!("deep-house {:?}", detroit_mean(Genre::DeepHouse, n));
    println!("acid-techno {:?}", detroit_mean(Genre::AcidTechno, n));
    if me.chord_bars < pt.chord_bars * 2.0
        || me.ext < pt.ext * 2.0
        || me.dorian <= pt.dorian
        || me.ride <= pt.ride
    {
        bad.push(format!("peak-time と分かれない: {me:?} / {pt:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
