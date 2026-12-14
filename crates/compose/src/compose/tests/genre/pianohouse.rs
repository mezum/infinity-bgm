//! pianohouse 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 長調系を半分以上 (ニューディスコと同じ)
    minor_max: 0.55,
    // キックのキレ: -6.0 → -7.9、-9.3 → -6.2、315 → 245
    kick: Some((-7.0, -7.6, 275.0)),
    ..Limits::DEFAULT
};

/// ハウスらしさ (docs/sound_design.md「ハウス」): ハット・シェイカーは 16 分のスウィング 54〜58 % (キック・クラップ・
/// ベースはストレート)、909 風のキック (頭 120 Hz 以上から 120 ms で 45〜60 Hz、-20 dB まで 200〜450 ms)、ハットは
/// 少し暗く (重心 10.5 kHz 以下)、シェイカーは柔らかい立ち上がりで少し長い。ベースはオルガン / FM が主 (鋸歯状波は 3 割以下)、
/// パッド・リードのリバーブは短め (size 0.75 以下)
#[test]
fn pianohouse_sound() {
    use crate::fx::FxSpec;
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let mut bass: BTreeMap<String, usize> = BTreeMap::new();
    for &seed in &seeds {
        let s = generate(Genre::PianoHouse, seed, &Options::default());
        for t in ["hat", "shaker"] {
            let sw = swing_of(&s, t).unwrap_or(50.0);
            if !(54.0..=58.0).contains(&sw) {
                bad.push(format!("{seed} {t}: スウィング {sw:.1}%"));
            }
        }
        for t in ["kick", "clap", "bass"] {
            if swing_of(&s, t).is_some_and(|x| (x - 50.0).abs() > 0.1) {
                bad.push(format!("{seed} {t}: ストレートでない"));
            }
        }
        *bass.entry(synth_name(&s, "bass").unwrap()).or_default() += 1;
        for t in s
            .tracks
            .iter()
            .filter(|t| matches!(t.name.as_str(), "pad" | "lead"))
        {
            for f in &t.fx {
                if let FxSpec::Reverb(r) = f
                    && r.size > 0.75
                {
                    bad.push(format!("{seed} {}: リバーブ {}", t.name, r.size));
                }
            }
        }
        if seed != seeds[0] {
            continue;
        }
        let one = |t: &str| hit_feats(&solo_pcm(&s, t, "x:1 | .:1", Follow::None, 0).unwrap());
        let (k, h, sh) = (one("kick"), one("hat"), one("shaker"));
        println!("kick {k:?}\nhat {h:?}\nshaker {sh:?}");
        if k.f0[0] < 120.0
            || !(45.0..=60.0).contains(&k.f0[3])
            || !(200.0..=450.0).contains(&k.t20_ms)
        {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
        if h.centroid > 10_500.0 {
            bad.push(format!("ハットの重心 {:.0} Hz", h.centroid));
        }
        if sh.attack_ms < 1.0 || sh.t20_ms < 60.0 || sh.centroid > h.centroid {
            bad.push(format!("シェイカー {sh:?}"));
        }
    }
    let saw = bass.get("osc Saw").copied().unwrap_or(0);
    let main = bass.get("HouseOrganBass").copied().unwrap_or(0)
        + bass.get("HouseFmBass").copied().unwrap_or(0);
    println!("ベース {bass:?}");
    if saw * 10 > seeds.len() * 3 || main * 2 < seeds.len() {
        bad.push(format!("ベース {bass:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
