//! psytrance 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use std::collections::BTreeSet;

pub(super) const LIMITS: Limits = Limits {
    // サイケデリックトランスは短調・フリギアが主 (docs/genres.md「サイケデリックトランス」)。長調は 1.5 割
    minor_max: 0.92,
    // キックのキレ: 新しいキット psy (短いキック): 変種 0〜2 で <60 -10.4〜-7.3、100–2k -6.8〜-5.0、余韻 130〜175 ms
    kick: Some((-7.0, -7.3, 190.0)),
    ..Limits::DEFAULT
};

/// サイケデリックトランスらしい音 (docs/sound_design.md「サイケデリックトランス」): ドロップのキックは 4 つ打ち、クラップは 2・4 拍、
/// オープンハットはキックの間の 8 分裏。ドロップのベースはキックの拍 (16 分の 0・4・8・12) に音が無い (キックとベースが重ならない)。
/// キット `psy` のキックは 8 分以内 (-20 dB まで) で切れる。主のシーケンス (arp) はフィルタのオートメーションがある
#[test]
fn psytrance_sound() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    for &seed in &SEEDS {
        let s = generate(Genre::Psytrance, seed, &Options::default());
        let real = |x: &crate::score::Section| x.kind == K::Drop && !x.name.contains("fake");
        let (kick, n) = beat_hist_where(&s, "kick", real);
        if [0, 4, 8]
            .iter()
            .any(|b| kick.get(b).is_none_or(|&c| c + 1 < n))
        {
            bad.push(format!("{seed}: ドロップのキック {kick:?} / {n} 小節"));
        }
        let (clap, n) = beat_hist_where(&s, "clap", real);
        if clap.get(&4) != Some(&n) || clap.get(&12) != Some(&n) {
            bad.push(format!("{seed}: ドロップのクラップ {clap:?} / {n} 小節"));
        }
        let (ohat, n) = beat_hist_where(&s, "ohat", real);
        if [2, 6, 10, 14].iter().any(|b| ohat.get(b) != Some(&n)) {
            bad.push(format!(
                "{seed}: ドロップのオープンハット {ohat:?} / {n} 小節"
            ));
        }
        let (bass, _) = beat_hist_where(&s, "bass", real);
        if [0, 4, 8, 12].iter().any(|b| bass.contains_key(b)) {
            bad.push(format!(
                "{seed}: ドロップのベースがキックの拍にある {bass:?}"
            ));
        }
        let arp = s.tracks.iter().find(|t| t.name == "arp").unwrap();
        if !arp
            .clips
            .iter()
            .any(|c| c.param.as_deref() == Some("filter.cutoff"))
        {
            bad.push(format!("{seed}: シーケンスのフィルタが動かない"));
        }
    }
    // キックの長さ: 1 発のピークから -20 dB まで (143 BPM の 8 分 = 210 ms 以内)
    let x = render_one(
        "{type: drum, kind: kick, kit: psy}",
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
    if ms > 210.0 {
        bad.push(format!("キックが長い {ms:.0} ms"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// サイケデリックトランスの形 (20 曲、docs/genres.md「サイケデリックトランス」): 136〜145 BPM、フリギアが 2 割以上、長調は
/// 3 割以下、セットアップ 8 小節と 8 小節単位のセクション、曲の長さ 2:00〜5:00、ブレイクがある曲が 8 割以上。ドロップのベースは
/// サイの型 (KBBB・KBB・8 分裏) で、16 分で転がる型 (KBBB・KBB) が半分以上。ドロップの 16 小節の中のコードの種類は 3 以下
/// (1 和音の持続)。最後のドロップにリード・2 本のシーケンス・パッドが揃う
#[test]
fn psytrance_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let (mut phr, mut major, mut brk, mut roll, mut drops) = (0, 0, 0, 0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::Psytrance, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(136.0..=145.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        phr += (s.key[0].scale.semis(1) == 1) as u64;
        major += (s.key[0].scale.semis(2) == 4) as u64;
        brk += s.sections.iter().any(|x| x.kind == SectionKind::Break) as u64;
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        for c in s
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
        {
            let c = c.clip.trim_end_matches("_f");
            drops += 1;
            roll += matches!(c, "bass_psy" | "bass_psy_prog") as u64;
            if !["bass_psy", "bass_psy_prog", "bass_off"].contains(&c) {
                bad.push(format!("{seed}: ドロップのベース {c}"));
            }
        }
        for x in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
            // 和音の根音 (度数・臨時記号) の種類
            let kinds: BTreeSet<(i32, i32)> = (x.at..x.at + x.bars.min(16))
                .filter_map(|bar| {
                    let cp = s.chords.iter().rfind(|c| c.at <= bar)?;
                    cp.prog.0.get((bar - cp.at) as usize).cloned()
                })
                .flatten()
                .map(|c| (c.degree, c.acc))
                .collect();
            if kinds.len() > 3 {
                bad.push(format!(
                    "{seed}: {} 小節目のドロップのコード {kinds:?}",
                    x.at
                ));
            }
        }
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .unwrap();
        for t in ["lead", "chords", "arp", "pad"] {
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
    println!(
        "フリギア {phr} / {n}、長調 {major} / {n}、ブレイク {brk} / {n}、転がるベース {roll} / {drops} (ドロップの頭)"
    );
    if phr * 5 < n || major * 10 > n * 3 || brk * 10 < n * 8 || roll * 2 < drops {
        bad.push(format!(
            "フリギア {phr}、長調 {major}、ブレイク {brk}、転がる {roll} / {drops}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// サイケデリックトランスの音色の候補 (既存のプリセットを含む) は、作曲の音量の倍率を掛けると同じフレーズのソロの RMS が
/// 先頭の候補と ±1.5 dB 以内 (曲ごとに音色が替わっても音量が揃う)
#[test]
fn psytrance_presets_level_matched() {
    use crate::compose::genre::psytrance as ps;
    let mut bad = vec![];
    for (p, base, g) in [
        ("dark_pad", "techno_drone", ps::PAD_DARK_GAIN),
        ("dub_air_pad", "techno_drone", ps::PAD_AIR_GAIN),
        ("psy_fm", "psy_acid", ps::SEQ_FM_GAIN),
        ("techno_fm_pluck", "psy_acid", ps::SEQ_FM_PLUCK_GAIN),
        ("dub_bell_keys", "techno_keys", ps::KEYS_BELL_GAIN),
    ] {
        let d = rms_db(&phrase(p, 0)) + 20.0 * (g as f64).log10() - rms_db(&phrase(base, 0));
        println!("{p}: {base} との差 {d:+.2} dB (倍率 {g})");
        if d.abs() > 1.5 {
            bad.push(format!("{p}: {base} との差 {d:+.1} dB"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
