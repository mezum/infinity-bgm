//! 物理モデルのピアノのペダルと煌びやかさの前後 (docs/physical_piano.md 5.4)

use super::super::common::*;
use super::super::song::{loudness, measure, rms_db};
use super::super::sound::is_piano;
use crate::compose::internals::parts::piano::rings;
use crate::compose::*;
use crate::score::{Instrument, SectionKind as K};

/// ペダルを踏まず、`bright` も 0 にした譜面 (2026-12-30 より前の音)。音量は今のまま
fn before(s: &Score) -> Score {
    let mut s = s.clone();
    for t in s.tracks.iter_mut().filter(|t| rings(t)) {
        t.clips
            .retain(|c| !matches!(c.param.as_deref(), Some("pedal" | "bright")));
        t.inst = Instrument::plugin("piano", &[]);
    }
    s
}

/// ピアノのトラックだけ (サイドチェインとマスターのエフェクトは外し、残響は残す)
fn solo(s: &Score) -> Score {
    let mut s = s.clone();
    s.tracks.retain(is_piano);
    for t in &mut s.tracks {
        t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
    }
    for b in &mut s.buses {
        b.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
    }
    s.prune_buses();
    s.master.fx.clear();
    s.master.clips.clear();
    s.master.volume = 0.1;
    s
}

/// ジャンルごとに、普通に伸びるピアノの鳴る曲 (`PIANO_SEEDS` 曲。既定 4) のソロを前と今で描き、踏む区間 (ビルドとドロップのほか) の
/// ラウドネス・帯域の割合と、次のビルド / ドロップの頭 1 拍に残る大きさを比べる。`PIANO_MIX=1` で曲全体の区間のラウドネスも。
/// `IBGM_GENRES=piano-house cargo test --release -p ibgm-compose --features reports -- --ignored piano_pedal_report --nocapture`
#[test]
#[ignore]
fn piano_pedal_report() {
    let n: usize = std::env::var("PIANO_SEEDS").map_or(4, |x| x.parse().unwrap());
    let mix = std::env::var("PIANO_MIX").is_ok();
    println!("区間の (ラウドネス, 2〜8 kHz, >8 kHz, 次の頭 1 拍の RMS) 前 → 今");
    let jobs: Vec<(Genre, u64)> = heavy_genres()
        .into_iter()
        .flat_map(|g| {
            let used = |s: &u64| {
                generate(g, *s, &Options::default())
                    .tracks
                    .iter()
                    .any(rings)
            };
            (1..=40)
                .filter(used)
                .take(n)
                .map(move |s| (g, s))
                .collect::<Vec<_>>()
        })
        .collect();
    let rows: Vec<(Genre, [f64; 4], String)> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .into_iter()
            .map(|(g, seed)| crate::test_jobs::spawn(sc, move || one(g, seed, mix)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for g in heavy_genres() {
        let v: Vec<_> = rows.iter().filter(|r| r.0 == g).collect();
        if v.is_empty() {
            continue;
        }
        let m = |i: usize| v.iter().map(|r| r.1[i]).sum::<f64>() / v.len() as f64;
        v.iter().for_each(|r| println!("{}", r.2));
        println!(
            "== {g:?}: ラウドネス {:+.2}、2〜8 kHz {:+.1}、>8 kHz {:+.1}、次の頭 {:+.1} dB",
            m(0),
            m(1),
            m(2),
            m(3)
        );
    }
}

fn one(g: Genre, seed: u64, mix: bool) -> (Genre, [f64; 4], String) {
    let s = generate(g, seed, &Options::default());
    let feats = |x: &Score, full: bool| {
        let r = crate::render(x).unwrap();
        let at = |bar: u32| {
            let b = r.meta.bars.get(bar as usize - 1).copied();
            2 * (b.unwrap_or(r.meta.total_frames) as usize).min(r.pcm.len() / 2)
        };
        let (mut body, mut head) = (vec![], vec![]);
        for w in s.sections.windows(2) {
            let quiet = |k| !matches!(k, K::Build | K::Drop);
            if quiet(w[0].kind) {
                body.extend_from_slice(&r.pcm[at(w[0].at)..at(w[1].at)]);
                if !quiet(w[1].kind) {
                    let a = at(w[1].at);
                    head.extend_from_slice(&r.pcm[a..a + (at(w[1].at + 1) - a) / 8 * 2]);
                }
            }
        }
        let b = measure(&body).bands;
        let up = if full { 0.0 } else { 20.0 };
        [loudness(&body) + up, b[3], b[4], rms_db(&head) + up]
    };
    let old = before(&s);
    let (a, b) = (feats(&solo(&old), false), feats(&solo(&s), false));
    let mut text = format!("{g:?} {seed}: {a:.1?} → {b:.1?}");
    if mix {
        let (a, b) = (feats(&old, true), feats(&s, true));
        text += &format!("、曲 {a:.1?} → {b:.1?}");
    }
    (g, std::array::from_fn(|i| b[i] - a[i]), text)
}

/// 前と今の音 (`PIANO_WAV=<seed>`、1 ジャンル): 普通に伸びるピアノの音が一番多い静かな区間 (次の 1 小節まで) を、曲全体の描画から切り出し、
/// 48 kHz・ステレオ・16 bit の PCM の 16 進で出す (`WAV before`・`WAV after` の行の次)
#[test]
#[ignore]
fn piano_wav() {
    let seed = std::env::var("PIANO_WAV").unwrap().parse().unwrap();
    let s = generate(heavy_genres()[0], seed, &Options::default());
    let d = generate_draft(heavy_genres()[0], seed, &Options::default());
    let ev: Vec<f64> = d
        .tracks
        .iter()
        .filter(|t| rings(t))
        .flat_map(|t| stats::sounding(&d, &t.name))
        .map(|n| n.0 / 4.0 + 1.0)
        .collect();
    let quiet = s
        .sections
        .iter()
        .filter(|x| !matches!(x.kind, K::Build | K::Drop));
    let sec = quiet
        .max_by_key(|x| {
            let bars = x.at as f64..(x.at + x.bars) as f64;
            ev.iter().filter(|b| bars.contains(b)).count()
        })
        .unwrap();
    println!("{} ({} 小節目から {} 小節)", sec.name, sec.at, sec.bars);
    for (name, x) in [("before", before(&s)), ("after", s.clone())] {
        let r = crate::render(&x).unwrap();
        let at = |bar: u32| 2 * r.meta.bars[bar as usize - 1] as usize;
        println!("WAV {name}");
        for v in &r.pcm[at(sec.at)..at(sec.at + sec.bars + 1)] {
            print!("{:04x}", ((v * 32767.0) as i16) as u16);
        }
        println!();
    }
}
