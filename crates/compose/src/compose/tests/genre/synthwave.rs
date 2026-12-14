//! synthwave 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use std::collections::BTreeSet;

pub(super) const LIMITS: Limits = Limits {
    // シンセウェーブは短調の哀愁が主 (docs/genres.md「シンセウェーブ」)。長調・ミクソリディアは 4.5 割
    minor_max: 0.8,
    // キックのキレ: -6.4 → -8.1、-9.1 → -6.2、245 → 225
    kick: Some((-7.3, -7.5, 232.0)),
    ..Limits::DEFAULT
};

/// シンセウェーブらしい音 (docs/sound_design.md「シンセウェーブ」): ヴァース (落ちサビを除く) のキックは 1・3 拍 + 小節の最後の 16 分
/// (毎小節の 1 拍目、2・4 拍目の頭には無い)、ドロップ (サビ) は 4 つ打ち。2・4 拍のスネア (clap のトラック) は
/// ドロップの毎小節で他の拍には無い。スネアはゲートリバーブ: 1 発の 100〜180 ms がまだ頭の -20 dB 以内 (尾が残る) で、
/// 300 ms 以降は -40 dB 以下 (ゲートで切れる)。ハットはストレート (スウィング無し) で、2 小節周期のフリックの型を使う。
/// リードはモノのグライドのアナログリード。ベース・リード・アルペジオ・スタブの 3.2〜8 kHz に刺さる山が無く、
/// ベース・リードの 4 kHz 以上は全体の -12 dB 以下。ドロップのうちフェイクドロップ (ハーフタイム) は除く
#[test]
fn synthwave_sound() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    for &seed in &SEEDS {
        let s = generate(Genre::Synthwave, seed, &Options::default());
        // 落ちサビ (種類は verse。キック無し) は除く。歌もの型 (2026-12-14) で大サビの前に入るようになった
        let (kick, n) = beat_hist_where(&s, "kick", |x| {
            x.kind == K::Verse && !x.name.starts_with("quiet")
        });
        if n > 0
            && (kick.get(&0) != Some(&n)
                || kick.contains_key(&4)
                || kick.contains_key(&12)
                || kick.keys().any(|k| ![0, 8, 15].contains(k)))
        {
            bad.push(format!("{seed}: ヴァースのキック {kick:?} / {n} 小節"));
        }
        // フェイクドロップ (ハーフタイム) は除く
        let real = |x: &crate::score::Section| x.kind == K::Drop && !x.name.contains("fake");
        let (kick, n) = beat_hist_where(&s, "kick", real);
        if [0, 4, 8, 12].iter().any(|b| kick.get(b) != Some(&n)) {
            bad.push(format!("{seed}: ドロップのキック {kick:?} / {n} 小節"));
        }
        let (snare, n) = beat_hist_where(&s, "clap", real);
        if snare.get(&4) != Some(&n) || snare.get(&12) != Some(&n) || snare.len() != 2 {
            bad.push(format!("{seed}: ドロップのスネア {snare:?} / {n} 小節"));
        }
        // スウィングは clip を `<名前>_sw` に差し替える (sound::groove)
        let hat = s.tracks.iter().find(|t| t.name == "hat").unwrap();
        if hat.clips.iter().any(|c| c.clip.ends_with("_sw")) {
            bad.push(format!("{seed}: ハットがスウィング"));
        }
        if !hat.clips.iter().any(|c| c.clip == "sw_hat") {
            bad.push(format!("{seed}: フリックのハットが無い"));
        }
        match &s.tracks.iter().find(|t| t.name == "lead").unwrap().inst {
            crate::score::Instrument::Synth(p)
                if matches!(
                    p.preset,
                    Some(crate::synth::Preset::SynthLead | crate::synth::Preset::SynthSquareLead)
                ) && p.voices == 1
                    && p.glide > 0.0 => {}
            _ => bad.push(format!("{seed}: リードがモノのグライドでない")),
        }
    }
    // ゲートリバーブのスネア 1 発 (145 BPM の 2 小節)
    let x = render_one(
        "{type: drum, kind: snare, kit: retro, tone: 0.55}",
        "{ notes: \"x:1\" }",
        "1",
        "none",
        2,
    )
    .pcm;
    let win = |a: f64, b: f64| {
        let (i, j) = ((a * 48.0) as usize * 2, (b * 48.0) as usize * 2);
        rms_db(&x[i.min(x.len())..j.min(x.len())])
    };
    let (head, body, tail) = (win(0.0, 30.0), win(100.0, 180.0), win(300.0, 1000.0));
    println!("ゲートのスネア: 頭 {head:.1} / 100〜180 ms {body:.1} / 300 ms〜 {tail:.1} dB");
    if body < head - 20.0 || tail > head - 40.0 {
        bad.push(format!("ゲート {head:.1} / {body:.1} / {tail:.1}"));
    }
    let s = generate(Genre::Synthwave, SEEDS[0], &Options::default());
    let (idx, hf) = track_hf(&s, &["bass", "lead", "arp", "chords", "clap", "hat"]);
    for (&i, h) in idx.iter().zip(&hf) {
        let t = s.tracks[i].name.as_str();
        let r4 = h.ratio_db(4000.0);
        println!("{t}: >4k {r4:.1} / 3.2〜8k の山 {:+.1} dB", h.peak_3k8k());
        // ハット・スネアのノイズは元から高域が主なので見るだけ (音程のあるパートを検査する)
        let tonal = !matches!(t, "clap" | "hat");
        if tonal && (h.peak_3k8k() > 0.0 || (matches!(t, "bass" | "lead") && r4 > -12.0)) {
            bad.push(format!(
                "{t}: 4 kHz 以上 {r4:.1} dB、山 {:+.1} dB",
                h.peak_3k8k()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// シンセウェーブの形 (20 曲、docs/genres.md「シンセウェーブ」): 104〜116 BPM、短調系 (3 度が短い) が 4 割以上、
/// セットアップ 8 小節と 8 小節単位のセクション、曲の長さ 2:00〜5:00。ドロップのベースは 16 分の連打かオクターブ
/// (`bass_sw16`・`bass_oct`・`bass_oct16`) で、連打の型は強弱が無い。最後のドロップにリード・スタブ・パッド・
/// アルペジオが揃う。タムのフィルは 15 曲以上
#[test]
fn synthwave_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let (mut minor, mut toms) = (0, 0);
    let n = 20;
    let even = rhythm::BASS.iter().find(|x| x.0 == "bass_sw16").unwrap();
    if even.1.contains('@') {
        bad.push("bass_sw16 に強弱がある".into());
    }
    for seed in 1..=n {
        let s = generate(Genre::Synthwave, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(104.0..=116.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        minor += (s.key[0].scale.semis(2) == 3) as u64;
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        let bass: BTreeSet<String> = s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none())
            .filter(|c| {
                s.sections
                    .iter()
                    .any(|x| x.kind == SectionKind::Drop && x.at == c.at.bar)
            })
            .map(|c| c.clip.trim_end_matches("_f").to_string())
            .collect();
        if bass
            .iter()
            .any(|c| !["bass_sw16", "bass_oct", "bass_oct16"].contains(&c.as_str()))
        {
            bad.push(format!("{seed}: ドロップのベース {bass:?}"));
        }
        toms += s
            .tracks
            .iter()
            .filter(|t| t.name == "toms")
            .any(|t| !t.clips.is_empty()) as u64;
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .unwrap();
        for t in ["lead", "chords", "pad", "arp"] {
            let lo = (last.at - 1) as f64 * 4.0;
            let hi = lo + last.bars as f64 * 4.0;
            if !stats::expand(&s, t)
                .iter()
                .any(|e| (lo..hi).contains(&e.beat))
            {
                bad.push(format!("{seed}: 最後のドロップに {t} が無い"));
            }
        }
    }
    println!("短調系 {minor} / {n}、タムのフィル {toms} / {n}");
    if minor * 10 < n * 4 || toms < 15 {
        bad.push(format!("短調系 {minor}、タム {toms}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
