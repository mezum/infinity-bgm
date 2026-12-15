//! trap 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use crate::compose::*;
use crate::score::SectionKind as K;
use crate::score::{Score, Token};

pub(super) const LIMITS: Limits = Limits {
    // 短調・フリギア・ドリアで 9.5 割 (暗いジャンルの例外。peaktime・rawstyle と同じ。docs/new_genres.md N3.13)
    minor_max: 1.0,
    ..Limits::DEFAULT
};

/// `bar` を含むセクション
fn sec_of(s: &Score, bar: u32) -> Option<&crate::score::Section> {
    s.sections
        .iter()
        .find(|x| (x.at..x.at + x.bars).contains(&bar))
}

/// トラックの 1 小節ごとの clip (小節, clip)
fn bars_of(s: &Score, track: &str) -> Vec<(u32, String)> {
    let t = s.tracks.iter().find(|t| t.name == track).unwrap();
    t.clips
        .iter()
        .filter(|c| c.param.is_none())
        .flat_map(|c| (c.at.bar..c.at.bar + c.loops).map(move |b| (b, c.clip.clone())))
        .collect()
}

/// ハーフタイムの区間 (ドロップ・ヴァース・ブレイク) か
fn half(k: K) -> bool {
    matches!(k, K::Drop | K::Verse | K::Break)
}

/// トラップの形 (20 曲、docs/genres/trap.md): 140〜150 BPM、2:00〜5:00、ドロップとヴァースはハーフタイム
/// (4 つ打ちのキック `four` が無い)、ビルド・セットアップ・イントロは 4 つ打ちのまま。ドロップのベースは 808 の型で、
/// ハットのロールがある。同じ seed で同じ譜面
#[test]
fn trap_shape() {
    let g = Genre::Trap;
    let mut bad = vec![];
    for seed in 1..=20 {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(140.0..=150.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        for (bar, clip) in bars_of(&s, "kick") {
            let Some(x) = sec_of(&s, bar) else { continue };
            let four = matches!(x.kind, K::Build | K::Setup | K::Intro);
            if matches!(x.kind, K::Drop | K::Verse) && clip == "four" {
                bad.push(format!("{seed}: {} の {bar} 小節が 4 つ打ち", x.name));
            }
            if four && clip != "four" && !clip.starts_with("acc_") && !clip.contains("four") {
                bad.push(format!("{seed}: {} の {bar} 小節が {clip}", x.name));
            }
        }
        let bass = bars_of(&s, "bass");
        // セットアップの直後のセクションは組んだ型のまま (セットアップのベースの予告を保つ)
        for d in s.sections.iter().skip(2).filter(|x| x.kind == K::Drop) {
            if !bass
                .iter()
                .any(|(b, c)| (d.at..d.at + d.bars).contains(b) && c.starts_with("tr808_"))
            {
                bad.push(format!("{seed}: ドロップ {} に 808 が無い", d.at));
            }
        }
        if !bars_of(&s, "hat").iter().any(|(_, c)| c.contains("roll_")) {
            bad.push(format!("{seed}: ハットのロールが無い"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 決め手の値 (1 曲): [短調系か, ドロップで和音が鳴っている拍の割合, ドロップの 808 の 1 音の長さ (拍),
/// ドロップの 808 のスライド (違う高さへのタイ) の音の割合, ハーフタイムの区間でロールのある小節の割合]
fn character(s: &Score) -> [f64; 5] {
    let minor = (s.key[0].scale.semis(2) == 3) as u32 as f64;
    let drops: Vec<(u32, u32)> = s
        .sections
        .iter()
        .filter(|x| x.kind == K::Drop)
        .map(|x| (x.at, x.at + x.bars))
        .collect();
    let in_drop = |bar: u32| drops.iter().any(|&(a, e)| (a..e).contains(&bar));
    // 和音の鳴っている拍 (16 分ごとに見る)
    let ev = crate::compose::stats::expand(s, "chords");
    let (mut beats, mut on) = (0.0, 0.0);
    for &(a, e) in &drops {
        let (a, e) = ((a - 1) as f64 * 4.0, (e - 1) as f64 * 4.0);
        beats += e - a;
        let mut t = a;
        while t < e {
            if ev.iter().any(|x| x.beat <= t + 1e-6 && t < x.beat + x.dur) {
                on += 0.25;
            }
            t += 0.25;
        }
    }
    // 808: ドロップの音の長さとスライド (clip のトークンで数える)
    let (mut n, mut len, mut slide) = (0.0, 0.0, 0.0);
    let bass = s.tracks.iter().find(|t| t.name == "bass").unwrap();
    for c in bass
        .clips
        .iter()
        .filter(|c| c.param.is_none() && in_drop(c.at.bar))
    {
        let Some(seq) = &s.clips[&c.clip].notes else {
            continue;
        };
        let notes: Vec<_> = seq
            .0
            .iter()
            .filter_map(|t| match t {
                Token::Note {
                    pitches, dur, tie, ..
                } => Some((pitches.clone(), *dur, *tie)),
                _ => None,
            })
            .collect();
        for (i, (p, d, tie)) in notes.iter().enumerate() {
            n += c.loops as f64;
            len += d * c.loops as f64;
            if *tie && notes.get(i + 1).is_some_and(|x| x.0 != *p) {
                slide += c.loops as f64;
            }
        }
    }
    // ハットのロール: ハーフタイムの区間の小節のうちロールの小節
    let hats = bars_of(s, "hat");
    let (mut hb, mut rb) = (0.0, 0.0);
    for (bar, clip) in &hats {
        if sec_of(s, *bar).is_some_and(|x| half(x.kind)) {
            hb += 1.0;
            rb += clip.contains("roll_") as u32 as f64;
        }
    }
    [
        minor,
        on / f64::max(beats, 1.0),
        len / f64::max(n, 1.0),
        slide / f64::max(n, 1.0),
        rb / f64::max(hb, 1.0),
    ]
}

/// 決め手が計測に出ている (30 曲、同じ seed の future-bass・melodicdubstep と比べる。`--nocapture` で値を出す):
/// 短調系の曲が 8 割以上で両方より多い、ドロップで和音が鳴っている拍が future-bass の半分未満 (和音が薄い)、
/// 808 の 1 音が 1.2 拍以上でスライドの音が 1 割以上 (相手は 0)、ロールの小節が future-bass の 1.3 倍以上
#[test]
fn trap_character() {
    let n = 30;
    let gs = [Genre::Trap, Genre::FutureBass, Genre::MelodicDubstep];
    let mut v = [[0.0; 5]; 3];
    for (i, g) in gs.into_iter().enumerate() {
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            for (a, b) in v[i].iter_mut().zip(character(&s)) {
                *a += b / n as f64;
            }
        }
    }
    let [t, f, d] = v;
    println!(
        "短調系 {:.2} / {:.2} / {:.2}、ドロップで和音の鳴る拍 {:.2} / {:.2} / {:.2}、ベースの 1 音 {:.2} / {:.2} / {:.2} 拍、\
         スライド {:.2} / {:.2} / {:.2}、ロールの小節 {:.2} / {:.2} / {:.2} (trap / future-bass / melodicdubstep)",
        t[0], f[0], d[0], t[1], f[1], d[1], t[2], f[2], d[2], t[3], f[3], d[3], t[4], f[4], d[4]
    );
    let mut bad = vec![];
    if t[0] < 0.8 || t[0] <= f[0] || t[0] <= d[0] {
        bad.push(format!("短調系 {:.2}", t[0]));
    }
    if t[1] >= f[1] * 0.5 {
        bad.push(format!(
            "和音の鳴る拍 {:.2} (future-bass {:.2})",
            t[1], f[1]
        ));
    }
    if t[2] < 1.2 {
        bad.push(format!("808 の 1 音 {:.2} 拍", t[2]));
    }
    if t[3] < 0.1 || t[3] <= f[3] || t[3] <= d[3] {
        bad.push(format!("スライド {:.2}", t[3]));
    }
    if t[4] < f[4] * 1.3 {
        bad.push(format!("ロール {:.2} (future-bass {:.2})", t[4], f[4]));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
