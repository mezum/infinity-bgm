//! bigroom 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // big room は短調が主 (docs/genres.md 3.1。2026-12-14 に長調 5.5 割 → 2.5 割)
    minor_max: 0.85,
    // キックのキレ: 控えめ (big room は主音の聞こえる長い尾が型。`bigroom_sound` が 450 ms 以上を見る): -2.5 → -2.6、-13.5 → -12.4、520 → 470
    kick: Some((-2.1, -12.9, 560.0)),
    ..Limits::DEFAULT
};

/// big room らしい音 (docs/sound_design.md「big room」): キックは頭 200 Hz 以上から 120 ms で終点に落ち
/// (曲の主音に合わせて ±6 半音。36〜65 Hz)、−20 dB まで 450 ms 以上の長いテール (主音に合わせた音程が聞こえる)。ドロップのリードは big room のリード
/// (頭のピッチのダイブ) が 6 割以上、ブレイクの鍵盤はピアノが半分以上
#[test]
fn bigroom_sound() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let (mut big, mut piano) = (0, 0);
    for &seed in &seeds {
        let s = generate(Genre::Bigroom, seed, &Options::default());
        big += (synth_name(&s, "lead").as_deref() == Some("BigroomLead")) as usize;
        piano += (synth_name(&s, "keys").as_deref() == Some("GrandPiano")) as usize;
        if seed != seeds[0] {
            continue;
        }
        let k = hit_feats(&solo_pcm(&s, "kick", "x:1 | .:1", Follow::None, 0).unwrap());
        println!("kick {k:?}");
        if k.f0[0] < 200.0 || !(36.0..=65.0).contains(&k.f0[3]) || k.t20_ms < 450.0 {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
    }
    println!("big room のリード {big} / {}、ピアノ {piano}", seeds.len());
    if big * 10 < seeds.len() * 6 || piano * 2 < seeds.len() {
        bad.push(format!("リード {big}、ピアノ {piano}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
