//! eurobeat 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    minor_max: 0.8,
    // キックのキレ: -7.1 → -8.8、-9.8 → -7.6、255 → 205
    kick: Some((-8.0, -8.6, 225.0)),
    ..Limits::DEFAULT
};

/// ユーロビートの伴奏 (リード以外。docs/sound_design.md「ユーロビート (リード以外)」): キックは硬く短い (頭 200 Hz 以上、
/// −20 dB まで 320 ms 以内)、オープンハットは 16 分 1 つで切れる (150 ms 以内)、ベースは FM が半分以上で 8 分を短く切る
/// (1 発が −20 dB まで 700 ms 以内)、ブラスのヒットは立ち上がり 10.5 ms 以内 (揺れ物込み。平均は 6.6 ms)
#[test]
fn eurobeat_backing_sound() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let mut fm = 0;
    for &seed in &seeds {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let is_fm = synth_name(&s, "bass").as_deref() == Some("FmBass");
        fm += is_fm as usize;
        let pcm = |t: &str, text: &str, f: Follow, o: i32| solo_pcm(&s, t, text, f, o).unwrap();
        if is_fm {
            let b = hit_feats(&pcm("bass", "1:8 .:8 .:4 .:2 | .:1", Follow::Root, -2));
            if b.t20_ms > 700.0 {
                bad.push(format!("{seed} FM ベースの -20 dB {} ms", b.t20_ms));
            }
        }
        let br = hit_feats(&pcm("chords", "[1 3 5]:4 .:4 .:2 | .:1", Follow::Chord, 0));
        if br.attack_ms > 10.5 {
            bad.push(format!("{seed} ブラスの立ち上がり {} ms", br.attack_ms));
        }
        if seed != seeds[0] {
            continue;
        }
        let one = |t: &str| hit_feats(&pcm(t, "x:1 | .:1", Follow::None, 0));
        let (k, o) = (one("kick"), one("ohat"));
        println!("kick {k:?}\nohat {o:?}\nbrass {br:?}");
        if k.f0[0] < 200.0 || k.t20_ms > 320.0 {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
        if o.t20_ms > 150.0 {
            bad.push(format!("オープンハット {} ms", o.t20_ms));
        }
    }
    println!("FM ベース {fm} / {}", seeds.len());
    if fm * 2 < seeds.len() {
        bad.push(format!("FM ベース {fm}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーロビートの形 (25 曲): サビ・リフのハットは C C O - の基本形、ベースは裏打ちが主でオクターブ系も残る、
/// リフは 16 分主体、サビも長い音を同じ高さの連打にして 16 分主体 (鳴っている粒の 8 割以上。docs/melody.md 6.12)、リードは既定の厚いリード (euro_thick_lead) が多数で、
/// 従来のシンセリフ用 (euro_hyper_saw) ほかも使う
#[test]
fn eurobeat_shape() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..120).collect();
    let r = euro_shape(&seeds);
    let b = |k: &str| r.bass.get(k).copied().unwrap_or(0.0);
    let thick = r.lead.get("EuroThickLead").copied().unwrap_or(0);
    let hyper = r.lead.get("EuroHyperSaw").copied().unwrap_or(0);
    let others = seeds.len() - thick;
    let checks = [
        ("ハットの基本形", r.hat_basic >= 0.9),
        ("裏打ちベース", b("bass_off") >= 0.5),
        (
            "オクターブ系のベース",
            b("bass_oct") > 0.0 && b("bass_gallop") > 0.0 && b("bass_oct16") > 0.0,
        ),
        (
            "リフの 16 分",
            r.riff_len.get("16 分").copied().unwrap_or(0.0) >= 0.75,
        ),
        ("サビの 16 分", r.sabi16 >= 0.8),
        (
            "厚いリードの使用率",
            thick * 2 > seeds.len() && hyper >= 2 && others >= 5,
        ),
    ];
    let bad: Vec<_> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(
        bad.is_empty(),
        "{bad:?}: hat {:.2} bass {:?} riff {:?} sabi16 {:.2} lead {:?}",
        r.hat_basic,
        r.bass,
        r.riff_len,
        r.sabi16,
        r.lead
    );
}
