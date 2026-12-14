//! euphoric 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // ハードスタイルは短調のユーフォリックが主 (docs/genres.md「ハードスタイル」)。長調は 2.5 割
    minor_max: 0.9,
    ..Limits::DEFAULT
};

/// ハードスタイルらしい音と形 (20 曲、docs/genres.md「ハードスタイル」): 147〜153 BPM、2:00〜5:00、セットアップ 8 小節と
/// 8 小節単位のセクション。キックのトラックはキット hard でハードクリップを通る。ドロップ (クライマックス) のベースは
/// リバースベース (`bass_rev*`) でキックの拍 (16 分の 0・4・8・12) に音が無く、4 小節ごとに 2 小節目の終わりが 3 連の 8 分・
/// 4 小節目の終わりが 8 分のキックのフィル。ブレイクがある曲が 8 割以上。キット hard のキックは尾が長い (-20 dB まで
/// 250 ms 以上 = 150 BPM の 4 分の 6 割) が 1 拍 (400 ms) の中で切れる
#[test]
fn euphoric_shape() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    let (mut brk, mut trip, mut eight) = (0, 0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::Euphoric, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(147.0..=153.0).contains(&bpm) {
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
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        let hard = matches!(&kick.inst, crate::score::Instrument::Drum(d) if d.kit == crate::synth::DrumKit::Hard);
        if !hard || !kick.fx.iter().any(|f| f.name() == "hardclip") {
            bad.push(format!("{seed}: キックがキット hard + hardclip でない"));
        }
        trip += kick
            .clips
            .iter()
            .filter(|c| c.clip == "hs_kick_trip")
            .count();
        eight += kick.clips.iter().filter(|c| c.clip == "hs_kick_8").count();
        let real = |x: &crate::score::Section| x.kind == K::Drop && !x.name.contains("fake");
        let (bass, _) = beat_hist_where(&s, "bass", real);
        if [0, 4, 8, 12].iter().any(|b| bass.contains_key(b)) {
            bad.push(format!(
                "{seed}: ドロップのベースがキックの拍にある {bass:?}"
            ));
        }
        for c in s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none())
            .filter(|c| s.sections.iter().any(|x| real(x) && x.at == c.at.bar))
        {
            if !c.clip.starts_with("bass_rev") {
                bad.push(format!("{seed}: ドロップのベース {}", c.clip));
            }
        }
    }
    println!("ブレイク {brk} / {n}、キックのフィル 3 連 {trip}・8 分 {eight}");
    if brk * 10 < n * 8 || trip < n as usize || eight < n as usize {
        bad.push(format!("ブレイク {brk}、フィル {trip} / {eight}"));
    }
    // キックの長さ: 1 発のピークから -20 dB まで
    let x = render_one(
        "{type: drum, kind: kick, kit: hard}",
        "{ notes: \"x:1\" }",
        "1",
        "none",
        2,
    )
    .pcm;
    let mono: Vec<f32> = x.chunks(2).map(|f| f[0].abs()).collect();
    let pk = mono.iter().cloned().fold(0f32, f32::max);
    let at = mono.iter().position(|&v| v == pk).unwrap();
    let end = mono.len() - mono.iter().rev().position(|&v| v > pk * 0.1).unwrap();
    let ms = (end - at) as f64 / 48.0;
    println!("キック -20 dB まで {ms:.0} ms");
    if !(250.0..=400.0).contains(&ms) {
        bad.push(format!("キックの尾 {ms:.0} ms"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
