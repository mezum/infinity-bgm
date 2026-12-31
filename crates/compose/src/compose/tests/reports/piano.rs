//! 物理モデルのピアノのペダルと煌びやかさの前後 (docs/physical_piano.md 5.4)

use super::super::common::*;
use super::super::song::{loudness, measure, rms_db};
use super::super::sound::is_piano;
use super::super::stems::note_bars;
use crate::compose::internals::parts::piano::rings;
use crate::compose::*;
use crate::score::{Instrument, SectionKind as K};
use std::collections::{BTreeMap, BTreeSet};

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
/// 48 kHz・ステレオ・16 bit の PCM の 16 進で出す (`WAV before`・`WAV after` の行の次)。`PIANO_SWAP=1` で前を元の音色に。その区間から
/// 次のドロップの頭 4 小節まで続けて出す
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
    let swap = std::env::var("PIANO_SWAP").is_ok();
    let next = s
        .sections
        .iter()
        .find(|x| x.at > sec.at && x.kind == K::Drop);
    let end = match next {
        Some(x) if swap => x.at + 4,
        _ => sec.at + sec.bars + 1,
    };
    println!("{} ({} 小節目から {end} 小節目の前まで)", sec.name, sec.at);
    let old = match swap {
        true => original(heavy_genres()[0], seed).unwrap().0,
        false => before(&s),
    };
    for (name, x) in [("before", old), ("after", s.clone())] {
        let r = crate::render(&x).unwrap();
        let at = |bar: u32| 2 * r.meta.bars[bar as usize - 1] as usize;
        println!("WAV {name}");
        for v in &r.pcm[at(sec.at)..at(end)] {
            print!("{:04x}", ((v * 32767.0) as i16) as u16);
        }
        println!();
    }
}

/// 鍵盤の音色 (ピアノ・エレピ・ベル・オルガン) がどの区間で、どれだけの長さで弾くか (docs/physical_piano.md 1.2 の、使う所を選ぶ表)。
/// `cargo test --release -p ibgm-compose --features reports -- --ignored keys_census --nocapture`
#[test]
#[ignore]
fn keys_census() {
    const WORDS: &[&str] = &["piano", "rhodes", "keys", "bell", "organ", "marimba"];
    let n = 60;
    for g in heavy_genres() {
        // (トラック, 音源, 区間) → (曲, 音の長さ)
        let mut rows: BTreeMap<String, (BTreeSet<u64>, Vec<f64>)> = BTreeMap::new();
        for seed in 1..=n {
            let s = generate_draft(g, seed, &Options::default());
            for t in &s.tracks {
                let inst = match &t.inst {
                    Instrument::Synth(x) => format!("{:?}", x.preset),
                    Instrument::Plugin(p) => p.kind.name().to_string(),
                    _ => continue,
                };
                let keys = ["keys", "ep", "pno"].contains(&t.name.as_str());
                if !keys && !WORDS.iter().any(|w| inst.to_lowercase().contains(w)) {
                    continue;
                }
                for e in stats::expand(&s, &t.name) {
                    let bar = (e.beat / 4.0) as u32 + 1;
                    let mut secs = s.sections.iter();
                    if let Some(x) = secs.find(|x| (x.at..x.at + x.bars).contains(&bar)) {
                        let key = format!("{} {inst} {:?}", t.name, x.kind);
                        let r = rows.entry(key).or_default();
                        r.0.insert(seed);
                        r.1.push(e.dur);
                    }
                }
            }
        }
        println!("== {g:?}");
        for (key, (songs, mut d)) in rows {
            d.sort_by(f64::total_cmp);
            let mean = d.iter().sum::<f64>() / d.len() as f64;
            let long = d.iter().filter(|x| **x >= 1.0).count() as f64 / d.len() as f64;
            println!(
                "{key}: {} / {n} 曲、1 曲 {} 音、長さ 平均 {mean:.2}・中央 {:.2} 拍、1 拍以上 {long:.2}",
                songs.len(),
                d.len() / songs.len(),
                d[d.len() / 2]
            );
        }
    }
}

/// 物理モデルのピアノに替える前の曲 (元の音色)。替えていない曲は None。`parts::piano::move_part` の曲は `keys_pno`・`ep_pno` を元のトラックの音源・
/// 音量・エフェクトに戻し、`swap` の曲は候補の 0 番を強制して作り直す
fn original(g: Genre, seed: u64) -> Option<(Score, String)> {
    use crate::compose::internals::sound::TIMBRE_FORCE;
    let mut s = generate(g, seed, &Options::default());
    let has = |n: &str| s.tracks.iter().find(|t| t.name == n).cloned();
    let to = match g {
        Genre::PianoHouse => "ep_pno",
        _ => "keys_pno",
    };
    if has(to).is_none() {
        if g == Genre::PianoHouse {
            return None;
        }
        let part = ["keys", "arp"]
            .into_iter()
            .find(|n| has(n).as_ref().is_some_and(is_piano))?;
        // j-core の候補の表では、明るいグランドピアノが 2 番
        let old = if g == Genre::JCore { 2 } else { 0 };
        TIMBRE_FORCE.set(Some((part.into(), old)));
        // `generate` は作った曲を使い回すので、作り直す
        s = generate_draft(g, seed, &Options::default());
        TIMBRE_FORCE.set(None);
        return Some((s, part.into()));
    }
    let from = match g {
        Genre::PianoHouse => has("ep").or_else(|| has("chords")),
        Genre::DeepHouse => has("lead_alt").or_else(|| has("lead")),
        _ => has("keys"),
    }
    .unwrap();
    let t = s.tracks.iter_mut().find(|t| t.name == to).unwrap();
    let gain = t.volume / from.volume;
    (t.inst, t.volume, t.fx) = (from.inst, from.volume, from.fx);
    t.clips.retain(|c| c.param.as_deref() != Some("pedal"));
    // 音量のオートメーション (倍率を掛けた写し) も戻す
    let lanes = t.clips.iter();
    let lanes = lanes.filter(|c| c.param.as_deref() == Some("volume"));
    for clip in lanes.map(|c| c.clip.clone()).collect::<BTreeSet<_>>() {
        for x in &mut s.clips.get_mut(&clip).unwrap().env.as_mut().unwrap().0 {
            x.1 /= gain;
        }
    }
    Some((s, to.into()))
}

/// 元の音色と物理モデルのピアノの前後 (`PIANO_SEEDS` 曲。既定 4): ピアノの弾く静かな区間ごとに、ソロのラウドネス、区間全体のラウドネスと
/// peak、一番大きいドロップとの差。最後に音色ごとの、今の倍率に掛けると揃う値を出す。`PIANO_SOLO=1` でソロだけ。
/// `IBGM_GENRES=nu-disco cargo test --release -p ibgm-compose --features reports -- --ignored piano_swap_report --nocapture`
#[test]
#[ignore]
fn piano_swap_report() {
    let n: usize = std::env::var("PIANO_SEEDS").map_or(4, |x| x.parse().unwrap());
    let jobs: Vec<(Genre, u64)> = heavy_genres()
        .into_iter()
        .flat_map(|g| {
            let seeds = (1..=80).filter(move |s| original(g, *s).is_some());
            seeds.take(n).map(move |s| (g, s))
        })
        .collect();
    let rows: Vec<_> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .into_iter()
            .map(|(g, seed)| crate::test_jobs::spawn(sc, move || swapped(g, seed)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut by: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for (key, d, text) in rows {
        print!("{text}");
        by.entry(key).or_default().push(d);
    }
    for (key, d) in by {
        let m = d.iter().sum::<f64>() / d.len() as f64;
        let k = 10f64.powf(-m / 20.0);
        println!(
            "== {key}: {} 曲、ソロの差 {m:+.2} dB、倍率に掛ける値 {k:.3}",
            d.len()
        );
    }
}

fn swapped(g: Genre, seed: u64) -> (String, f64, String) {
    let new = generate(g, seed, &Options::default());
    let (old, track) = original(g, seed).unwrap();
    let inst = &old.tracks.iter().find(|t| t.name == track).unwrap().inst;
    let key = match inst {
        Instrument::Synth(x) => format!("{g:?} {track} {:?}", x.preset),
        _ => format!("{g:?} {track}"),
    };
    let bars = note_bars(&new, &track);
    // ピアノがほとんどの小節で弾く区間 (次の区間へのアウフタクトだけの所は除く)
    let on = |x: &crate::score::Section| {
        let n = (x.at..x.at + x.bars).filter(|b| bars.contains(b)).count();
        !matches!(x.kind, K::Build | K::Drop) && n * 2 >= x.bars as usize
    };
    let one = |s: &Score, only: bool| {
        let mut s = s.clone();
        if only {
            s.tracks.retain(|t| t.name == track);
            for fx in (s.tracks.iter_mut().map(|t| &mut t.fx))
                .chain(s.buses.iter_mut().map(|b| &mut b.fx))
            {
                fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
            }
            s.prune_buses();
            s.master.fx.clear();
            s.master.clips.clear();
            s.master.volume = 0.1;
        }
        let r = crate::render(&s).unwrap();
        let at = |bar: u32| {
            let b = r.meta.bars.get(bar as usize - 1).copied();
            2 * (b.unwrap_or(r.meta.total_frames) as usize).min(r.pcm.len() / 2)
        };
        let of = |x: &crate::score::Section| {
            let pcm = &r.pcm[at(x.at)..at(x.at + x.bars)];
            let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs())) as f64;
            [loudness(pcm), rms_db(pcm), 20.0 * peak.max(1e-6).log10()]
        };
        let quiet: Vec<[f64; 3]> = s.sections.iter().filter(|x| on(x)).map(of).collect();
        let drops = s.sections.iter().filter(|x| x.kind == K::Drop);
        let drop = drops.map(|x| of(x)[0]).fold(-99.0, f64::max);
        (quiet, drop, rms_db(&r.pcm))
    };
    let ((sa, ..), (sb, ..)) = (one(&old, true), one(&new, true));
    let d = sa.iter().zip(&sb).map(|(a, b)| b[0] - a[0]).sum::<f64>() / sa.len().max(1) as f64;
    if std::env::var("PIANO_SOLO").is_ok() {
        return (key.clone(), d, format!("{key} {seed}: {d:+.1}\n"));
    }
    let ((a, da, ra), (b, db, rb)) = (one(&old, false), one(&new, false));
    let mut text = format!("{key} {seed}: 曲の RMS {ra:.2} → {rb:.2}\n");
    for (i, x) in new.sections.iter().filter(|x| on(x)).enumerate() {
        text += &format!(
            "  {} {}+{}: ソロ {:.1} → {:.1}、全体 {:.1} → {:.1} (RMS {:.1} → {:.1})、peak {:.1} → {:.1}、ドロップとの差 {:+.1} → {:+.1}\n",
            x.name,
            x.at,
            x.bars,
            sa[i][0] + 20.0,
            sb[i][0] + 20.0,
            a[i][0],
            b[i][0],
            a[i][1],
            b[i][1],
            a[i][2],
            b[i][2],
            a[i][0] - da,
            b[i][0] - db
        );
    }
    (key, d, text)
}
