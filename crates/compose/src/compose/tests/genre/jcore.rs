//! jcore 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    minor_max: 0.7,
    ..Limits::DEFAULT
};

/// J-core らしい音と形 (20 曲、docs/genres.md「J-core」): 164〜174 BPM、2:00〜5:00、セットアップ 8 小節と 8 小節単位の
/// セクション。音程のあるパートの主役 (bass・chords・arp・lead2・keys) は fm4、リードも fm4。ブレイクがある曲が 7 割以上、
/// 最後のドロップにコード・アルペジオ・リードがある。譜面は書き出し → 読み込みで同じ (fm4 の値も往復する)
#[test]
fn jcore_shape() {
    use crate::score::{Instrument, Score, SectionKind as K};
    let mut bad = vec![];
    let mut brk = 0;
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::JCore, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(164.0..=174.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        brk += s.sections.iter().any(|x| x.kind == K::Break) as u64;
        for name in ["bass", "chords", "arp", "lead", "lead2", "keys"] {
            let fm = s
                .tracks
                .iter()
                .find(|t| t.name == name)
                .map(|t| matches!(&t.inst, Instrument::Plugin(p) if p.kind.name() == "fm4"));
            if fm == Some(false) {
                bad.push(format!("{seed}: {name} が fm4 でない"));
            }
        }
        let last = s.sections.iter().rfind(|x| x.kind == K::Drop).unwrap();
        for name in ["chords", "arp", "lead"] {
            let on = s.tracks.iter().filter(|t| t.name == name).any(|t| {
                t.clips.iter().any(|c| {
                    c.param.is_none() && c.at.bar >= last.at && c.at.bar < last.at + last.bars
                })
            });
            if !on {
                bad.push(format!("{seed}: 最後のドロップに {name} が無い"));
            }
        }
        let y = s.to_yaml().unwrap();
        let back = Score::from_yaml(&y).unwrap();
        if back != s || back.to_yaml().unwrap() != y {
            bad.push(format!("{seed}: 譜面の往復で変わる"));
        }
    }
    println!("ブレイク {brk} / {n}");
    if brk * 10 < n * 7 {
        bad.push(format!("ブレイク {brk} / {n}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// J-core の FM の音色 (fm4。`jcore::fm_*`): 高い音で基音より下に折り返す成分 (エイリアシング) の量と、1 音の RMS。
/// 単音 (A5・A6・A7、ベースは A1・A2・A3) を 0.5 秒描画し、ハン窓の DFT で 20 Hz〜いちばん低い成分 (基音。ベースは
/// 1 オクターブ下) の 0.9 倍の帯域のパワーの全体比を出す。
/// どの音色・音域でも -40 dB 以下、NaN 無し。`--nocapture` で表を出す
#[test]
fn jcore_fm_presets() {
    use crate::compose::genre::jcore::{fm_bass, fm_bell, fm_brass, fm_epiano, fm_lead};
    use crate::score::Score;
    type Make = fn() -> crate::score::Instrument;
    let presets: [(&str, Make, [i32; 3], f64); 5] = [
        ("epiano", fm_epiano, [2, 3, 4], 1.0),
        ("bell", fm_bell, [2, 3, 4], 1.0),
        ("brass", fm_brass, [2, 3, 4], 1.0),
        ("lead", fm_lead, [2, 3, 4], 1.0),
        // ベースは 1 オクターブ下のサインを重ねるので、その下から
        ("bass", fm_bass, [-2, -1, 0], 0.5),
    ];
    let mut bad = vec![];
    for (name, inst, ups, low) in presets {
        let mut row = format!("{name}:");
        for oct in ups {
            let midi = 57 + 12 * oct;
            let y = format!(
                "title: t\ngenre: uplifting\nbars: 1\ntempo: [{{at: 1, bpm: 120}}]\n\
                 key: [{{at: 1, root: A3, scale: minor}}]\nchords: [{{at: 1, prog: \"1\"}}]\n\
                 clips:\n  c: {{ notes: \"1:1\" }}\ntracks:\n  - name: p\n    volume: 0.25\n\
                 \x20   inst: {{type: synth}}\n    clips: [{{clip: c, at: 1, octave: {oct}}}]\n\
                 master: {{volume: 1.0}}\n"
            );
            let mut s = Score::from_yaml(&y).unwrap();
            s.tracks[0].inst = inst();
            let pcm = crate::render(&s).unwrap().pcm;
            let x: Vec<f64> = pcm.chunks(2).map(|f| f[0] as f64).take(24000).collect();
            let n = x.len();
            let w: Vec<f64> = (0..n)
                .map(|i| {
                    let h = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
                    x[i] * h
                })
                .collect();
            let total: f64 = w.iter().map(|v| v * v).sum::<f64>() * n as f64;
            let f0 = 440.0 * 2f64.powf((midi - 69) as f64 / 12.0);
            let df = 48000.0 / n as f64;
            let mut band = 0.0;
            for k in (20.0 / df).ceil() as usize..(0.9 * low * f0 / df) as usize {
                let (mut re, mut im) = (0.0, 0.0);
                let step = std::f64::consts::TAU * k as f64 / n as f64;
                for (i, v) in w.iter().enumerate() {
                    let a = step * i as f64;
                    re += v * a.cos();
                    im -= v * a.sin();
                }
                band += 2.0 * (re * re + im * im);
            }
            let alias = 10.0 * (band / total).max(1e-30).log10();
            let rms = rms_db(&pcm[..48000.min(pcm.len())]);
            row += &format!(" MIDI {} 折り返し {alias:.1} dB RMS {rms:.1} /", midi);
            if alias > -40.0 || pcm.iter().any(|v| !v.is_finite()) {
                bad.push(format!("{name} MIDI {}: {alias:.1} dB", midi));
            }
        }
        println!("{row}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
