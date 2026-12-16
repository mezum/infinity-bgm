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

/// 本場との照合の指標 (docs/genres/euphoric.md 10 章。1 曲分)
#[derive(Default, Debug, Clone, Copy)]
struct Src {
    /// 本当のドロップの数と、主旋律 (lead) が 0.5 音 / 小節を超えるドロップ (メロディのあるクライマックス) の数
    drops: f64,
    mel_drops: f64,
    /// ブレイクの数と、旋律 (keys・lead・vox) が鳴るブレイクの数
    breaks: f64,
    mel_breaks: f64,
    /// ビルドの数と、スネアのロールがあるビルドの数
    builds: f64,
    roll_builds: f64,
    /// ヴァース (ミッドイントロ) の数と、主旋律 (lead) が鳴るヴァースの数
    verses: f64,
    lead_verses: f64,
    /// 本当のドロップのベースの音のうち、そのときのキックの尾と同じピッチクラスの割合
    agree: f64,
    /// 本当のドロップのキックの尾の高さの種類
    heights: f64,
    /// ドロップの 3 連のキックのフィル (`hs_kick_trip`) の数
    trip: f64,
}

/// 譜面の拍 `t` (曲頭から 0 始まり) のキックの `tune` (オートメーションが無ければ音色の値)
fn kick_tune_at(s: &crate::score::Score, t: f64) -> f32 {
    let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
    let base = match &kick.inst {
        crate::score::Instrument::Drum(d) => d.tune,
        _ => 0.0,
    };
    let start = |c: &crate::score::Placement| (c.at.bar - 1) as f64 * 4.0 + c.at.beat - 1.0;
    let Some(c) = kick
        .clips
        .iter()
        .filter(|c| c.param.as_deref() == Some("tune") && start(c) <= t + 1e-9)
        .max_by(|a, b| start(a).total_cmp(&start(b)))
    else {
        return base;
    };
    let e = s.clips[&c.clip].env.as_ref().unwrap();
    e.0.iter()
        .rev()
        .find(|p| p.0 <= t - start(c) + 1e-9)
        .map_or(e.0[0].1, |p| p.1)
}

/// `end`: キットのキックの尾の終点 (MIDI)
fn src_metrics(s: &crate::score::Score, end: f32) -> Src {
    use crate::compose::stats::expand;
    use crate::score::SectionKind as K;
    let mut r = Src::default();
    let notes_in = |name: &str, x: &crate::score::Section| {
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        expand(s, name)
            .iter()
            .filter(|v| v.beat >= a && v.beat < e)
            .count()
    };
    let mut heights = std::collections::BTreeSet::new();
    let (mut agree, mut bass_n) = (0, 0);
    let bass = expand(s, "bass");
    for x in &s.sections {
        match x.kind {
            K::Drop if !x.name.contains("fake") => {
                r.drops += 1.0;
                r.mel_drops += (notes_in("lead", x) as f64 / x.bars as f64 > 0.5) as u32 as f64;
                for b in 0..x.bars * 4 {
                    let t = (x.at - 1 + b / 4) as f64 * 4.0 + (b % 4) as f64;
                    heights.insert((kick_tune_at(s, t) * 100.0).round() as i32);
                }
                let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
                for v in bass.iter().filter(|v| v.beat >= a && v.beat < e) {
                    let pc = (end + kick_tune_at(s, v.beat)).round() as i32;
                    agree += ((pc - v.midi).rem_euclid(12) == 0) as u32;
                    bass_n += 1;
                }
            }
            K::Break => {
                r.breaks += 1.0;
                r.mel_breaks +=
                    (["keys", "lead", "vox"].iter().any(|n| notes_in(n, x) > 0)) as u32 as f64;
            }
            K::Build => {
                r.builds += 1.0;
                let snare = s.tracks.iter().filter(|t| t.name == "snare");
                r.roll_builds += snare.flat_map(|t| &t.clips).any(|c| {
                    c.param.is_none()
                        && c.clip.starts_with("roll")
                        && c.at.bar >= x.at
                        && c.at.bar < x.at + x.bars
                }) as u32 as f64;
            }
            K::Verse => {
                r.verses += 1.0;
                r.lead_verses += (notes_in("lead", x) > 0) as u32 as f64;
            }
            _ => {}
        }
    }
    r.agree = agree as f64 / bass_n.max(1) as f64;
    r.heights = heights.len() as f64;
    r.trip = s
        .tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .filter(|c| c.clip == "hs_kick_trip")
        .count() as f64;
    r
}

/// 本場との照合 (30 曲、同じ seed の rawstyle と同じ指標。docs/genres/euphoric.md 10 章): 本当のドロップのほとんどが
/// 主旋律のあるクライマックス (rawstyle より多い)、ブレイクで旋律 (ピアノ・リード・合唱) が鳴る、ビルドにスネアのロール、
/// ドロップのキックの尾がコードの根音 (= リバースベースの音) をなぞり 1 曲で 2 つ以上の高さに動く、ドロップに 3 連の
/// キックのフィル。`--nocapture` で値と旋法の分布を出す
#[test]
fn euphoric_source() {
    let n = 30;
    let mut sums = vec![];
    for (g, end) in [(Genre::Euphoric, 31.35), (Genre::Rawstyle, 30.64)] {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        let mut bpm = 0.0;
        let f = n as f64;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            bpm += s.tempo[0].bpm / f;
            let x = src_metrics(&s, end);
            m.drops += x.drops;
            m.mel_drops += x.mel_drops;
            m.breaks += x.breaks;
            m.mel_breaks += x.mel_breaks;
            m.builds += x.builds;
            m.roll_builds += x.roll_builds;
            m.verses += x.verses;
            m.lead_verses += x.lead_verses;
            m.agree += x.agree / f;
            m.heights += x.heights / f;
            m.trip += x.trip / f;
        }
        println!(
            "{g:?}: {bpm:.1} BPM、メロディのあるドロップ {}/{}、旋律のあるブレイク {}/{}、スネアのロールのあるビルド {}/{}、\
             主旋律のあるヴァース {}/{}、ドロップのベースとキックの尾が同じ音 {:.2}、ドロップのキックの高さ {:.1} 種/曲、\
             3 連のキックのフィル {:.1} /曲、旋法 {scales:?}",
            m.mel_drops,
            m.drops,
            m.mel_breaks,
            m.breaks,
            m.roll_builds,
            m.builds,
            m.lead_verses,
            m.verses,
            m.agree,
            m.heights,
            m.trip
        );
        sums.push(m);
    }
    let (e, r) = (sums[0], sums[1]);
    let checks = [
        (
            "メロディのあるクライマックス",
            e.mel_drops / e.drops >= 0.95 && e.mel_drops / e.drops > r.mel_drops / r.drops,
        ),
        ("ブレイクの旋律", e.mel_breaks / e.breaks >= 0.9),
        ("ビルドのスネアのロール", e.roll_builds / e.builds >= 0.9),
        (
            "キックの尾がコードの根音",
            e.agree >= 0.9 && e.heights >= 2.5,
        ),
        ("3 連のキックのフィル", e.trip >= 1.0),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {e:?} / {r:?}");
}
