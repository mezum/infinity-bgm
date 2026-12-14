//! uplifting 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    minor_max: 0.9,
    // キックのキレ: -5.0 → -7.5、-10.5 → -7.2、380 → 315
    kick: Some((-6.3, -8.7, 345.0)),
    ..Limits::DEFAULT
};

/// トランスゲート (16 分の刻み) の深さ: `pattern` の 16 分のマス (x / .) ごとの RMS から、鳴るマスと休むマスの平均の差 (dB)
fn gate_depth(pcm: &[f32], pattern: &str) -> f64 {
    let step = (60.0 / 145.0 / 4.0 * 48000.0) as usize * 2;
    let (mut on, mut off) = (vec![], vec![]);
    for (i, c) in pattern.chars().filter(|c| !c.is_whitespace()).enumerate() {
        let Some(x) = pcm.get(i * step..(i + 1) * step) else {
            break;
        };
        if c == 'x' {
            on.push(rms_db(x))
        } else {
            off.push(rms_db(x))
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    mean(&on) - mean(&off)
}

/// トランスらしい音 (docs/sound_design.md「トランス」): コードはゲート (16 分) で刻んだ supersaw が主 (6 割以上) で、
/// 刻みの深さ (鳴るマスと休むマスの差) が 15 dB 以上。キックは頭 150 Hz 以上から 120 ms で 40〜56 Hz、-20 dB まで
/// 280〜500 ms (長めのテール)。リードは 7 本以上のユニゾンで、大きいホール (0.78 以上) と付点 8 分のディレイが半分以上
#[test]
fn uplifting_sound() {
    use crate::fx::FxSpec;
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let (mut saw, mut dot8) = (0, 0);
    let gate = "x.xx.xx.x.xx.x.x";
    for &seed in &seeds {
        let s = generate(Genre::Uplifting, seed, &Options::default());
        saw += (synth_name(&s, "chords").as_deref() == Some("TranceGate")) as usize;
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        if let crate::score::Instrument::Synth(p) = &lead.inst
            && p.unison < 7
        {
            bad.push(format!("{seed} リードのユニゾン {}", p.unison));
        }
        for f in &lead.fx {
            match f {
                FxSpec::Reverb(r) if r.size < 0.78 => {
                    bad.push(format!("{seed} リバーブ {}", r.size))
                }
                FxSpec::Delay(d) if d.time == 0.75 => dot8 += 1,
                _ => {}
            }
        }
        let text: String = gate
            .chars()
            .enumerate()
            .map(|(i, c)| {
                let x = if c == 'x' { "[1 3 5]" } else { "." };
                if i == 0 {
                    format!("{x}:16")
                } else {
                    format!(" {x}")
                }
            })
            .collect();
        let d = gate_depth(
            &solo_pcm(&s, "chords", &text, Follow::Chord, 0).unwrap(),
            gate,
        );
        println!(
            "{seed} {:?} ゲートの深さ {d:.1} dB",
            synth_name(&s, "chords")
        );
        if d < 15.0 {
            bad.push(format!("{seed} ゲートの深さ {d:.1} dB"));
        }
        if seed != seeds[0] {
            continue;
        }
        let k = hit_feats(&solo_pcm(&s, "kick", "x:1 | .:1", Follow::None, 0).unwrap());
        println!("kick {k:?}\ngate {d:.1} dB");
        if k.f0[0] < 150.0
            || !(40.0..=56.0).contains(&k.f0[3])
            || !(280.0..=500.0).contains(&k.t20_ms)
        {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
    }
    println!(
        "supersaw のゲート {saw} / {}、付点 8 分のディレイ {dot8}",
        seeds.len()
    );
    if saw * 10 < seeds.len() * 6 || dot8 * 2 < seeds.len() {
        bad.push(format!("ゲート {saw}、付点 8 分 {dot8}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
