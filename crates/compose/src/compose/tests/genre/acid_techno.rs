//! acid-techno 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use crate::score::{Score, SectionKind, Token};
use crate::synth::{ModSrc, Wave};

pub(super) const LIMITS: Limits = Limits {
    // 暗いジャンルの例外 (peaktime と同じ): スケールは短調・フリギア・ドリアだけ (短調系 10 割。明るさの設定では長調系も)
    minor_max: 1.0,
    ..Limits::DEFAULT
};

/// 303 の決め手の計測: (主旋律とドロップの主役の 303 のアクセントの割合, 2 本目の 303 (`acid_line`) のスライドの割合, 主旋律のカットオフのオートメーションの (最小, 最大) Hz,
/// ドロップ・ヴァースの小節あたりの和音 (chords・pad) の発音数)
pub(crate) struct Acid {
    pub(crate) accent: f64,
    pub(crate) slide: f64,
    pub(crate) cutoff: (f32, f32),
    pub(crate) chords: f64,
}

pub(crate) fn acid(s: &Score) -> Acid {
    let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
    let (mut n, mut acc) = (0, 0);
    let mut seen = std::collections::BTreeSet::new();
    // 主題の 303 (lead) とドロップの主役の 303 (acid_main。主題は最後のドロップまで取っておくので、両方で数える)
    for c in s
        .tracks
        .iter()
        .filter(|t| ["lead", "acid_main"].contains(&t.name.as_str()))
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.is_none())
    {
        if !seen.insert(&c.clip) {
            continue;
        }
        for t in s.clips[&c.clip].notes.iter().flat_map(|x| x.0.iter()) {
            if let Token::Note { vel, .. } = t {
                n += 1;
                // 強弱の揺らぎ (sound::expression) の後なので、アクセント (122) とほか (86) の間で分ける
                acc += vel.is_some_and(|v| v >= 108) as usize;
            }
        }
    }
    let line: Vec<bool> = s
        .clips
        .get("acid_line")
        .and_then(|c| c.notes.as_ref())
        .map_or(vec![], |x| {
            x.0.iter()
                .filter_map(|t| match t {
                    Token::Note { tie, .. } => Some(*tie),
                    _ => None,
                })
                .collect()
        });
    let mut cut = (f32::MAX, f32::MIN);
    for c in lead
        .clips
        .iter()
        .filter(|c| c.param.as_deref() == Some("filter.cutoff"))
    {
        for &(_, v) in &s.clips[&c.clip].env.as_ref().unwrap().0 {
            cut = (cut.0.min(v), cut.1.max(v));
        }
    }
    let spans: Vec<(f64, f64)> = s
        .sections
        .iter()
        .filter(|x| matches!(x.kind, SectionKind::Drop | SectionKind::Verse))
        .map(|x| ((x.at - 1) as f64 * 4.0, (x.at - 1 + x.bars) as f64 * 4.0))
        .collect();
    let bars = spans
        .iter()
        .map(|x| (x.1 - x.0) / 4.0)
        .sum::<f64>()
        .max(1.0);
    let mut on: Vec<f64> = ["chords", "pad"]
        .iter()
        .flat_map(|t| stats::expand(s, t))
        .map(|e| e.beat)
        .filter(|&b| spans.iter().any(|x| (x.0..x.1).contains(&b)))
        .collect();
    on.sort_by(f64::total_cmp);
    on.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    Acid {
        accent: acc as f64 / n.max(1) as f64,
        slide: line.iter().filter(|x| **x).count() as f64 / line.len().max(1) as f64,
        cutoff: cut,
        chords: on.len() as f64 / bars,
    }
}

/// アシッドテクノの形と決め手 (20 曲、docs/genres/acid-techno.md): 130〜138 BPM、2:00〜5:00、転調しない。主旋律 `lead` は
/// 303 (`techno_acid`、レゾナンス 0.75 以上) を drive で歪ませ、ステップ型 LFO (`step` → カットオフ・レゾナンス) を掛ける。
/// 主旋律とドロップの主役の 303 (`acid_main`) の音の 2 割以上にアクセント、カットオフの掃引は 600 Hz 以下から 2 kHz 以上まで。2 本目の 303 (`arp`) はモノ
/// (glide あり) の 16 分のパターンで、音の 1 割以上がスライド。同じ seed の peaktime より和音 (chords・pad) の発音が少ない (20 曲の平均)
#[test]
fn acid_techno_shape() {
    let mut bad = vec![];
    let n = 20;
    let (mut sum, mut pt) = ([0.0; 3], 0.0);
    for seed in 1..=n {
        let s = generate(Genre::AcidTechno, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(130.0..=138.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        let ok = match &lead.inst {
            crate::score::Instrument::Synth(p) => {
                matches!(p.osc, Wave::Saw | Wave::Square)
                    && p.filter.reso >= 0.75
                    && p.mods.iter().filter(|m| m.src == ModSrc::Step).count() == 2
            }
            _ => false,
        };
        if synth_name(&s, "lead").as_deref() != Some("TechnoAcid")
            || !ok
            || !lead.fx.iter().any(|f| f.name() == "drive")
        {
            bad.push(format!("{seed}: lead が歪んだ 303 でない"));
        }
        let arp = s.tracks.iter().find(|t| t.name == "arp").unwrap();
        let mono = matches!(&arp.inst, crate::score::Instrument::Synth(p) if p.voices == 1 && p.glide > 0.0);
        if synth_name(&s, "arp").as_deref() != Some("TechnoAcid") || !mono {
            bad.push(format!("{seed}: arp がモノの 303 でない"));
        }
        let a = acid(&s);
        if a.accent < 0.2 || a.slide < 0.1 || a.cutoff.0 > 600.0 || a.cutoff.1 < 2000.0 {
            bad.push(format!(
                "{seed}: アクセント {:.2} スライド {:.2} カットオフ {:?}",
                a.accent, a.slide, a.cutoff
            ));
        }
        sum[0] += a.accent / n as f64;
        sum[1] += a.slide / n as f64;
        sum[2] += a.chords / n as f64;
        pt += acid(&generate(Genre::PeakTime, seed, &Options::default())).chords / n as f64;
    }
    println!(
        "アクセント {:.2}、スライド {:.2}、和音の発音 / 小節 {:.2} (peak-time {pt:.2})",
        sum[0], sum[1], sum[2]
    );
    if sum[2] > pt * 0.7 {
        bad.push(format!("和音の発音 {:.2} / peak-time {pt:.2}", sum[2]));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標 (docs/genres/acid-techno.md 11 章)。acid-house・hard-techno・peak-time にも同じ物差しを当てる
#[derive(Default, Debug, Clone, Copy)]
struct Src {
    /// 本当のドロップの数と、そのうち主題 (lead) が小節あたり 0.5 音以下のもの
    drops: f64,
    no_lead: f64,
    /// 本当のドロップの小節あたりの上モノの主役 (acid-techno は `acid_main`、無ければ主旋律 `lead`) の音数・音程の種類 (ピッチクラス)・
    /// 繰り返しの長さ (小節。16 分の位置と高さが p 小節ずらして重なる最小の p = 1・2・4・8、無ければドロップの長さ)
    drop_npb: f64,
    drop_pcs: f64,
    drop_loop: f64,
    /// ドロップの上モノの主役の音のうち 8 分より長い音・違う高さへのスライド (タイ) の割合
    long: f64,
    slide: f64,
    /// ドロップの小節のうち主旋律にハモリ (同時の 2 音目) がある割合
    harm: f64,
    /// ドロップの小節あたりに鳴る 303 (`techno_acid`) のトラックの数
    n303: f64,
    /// ドロップの小節のうち 303 でない上モノ (pad・chords・lead2・keys・vox) が鳴る割合、ベース (`bass`) が鳴る割合
    other: f64,
    bass: f64,
}

fn src_metrics(s: &Score) -> Src {
    use crate::compose::stats::{expand, expand_harm, expand_hits};
    use crate::synth::Preset;
    use std::collections::BTreeSet;
    let bars = |ev: &[stats::Ev]| -> BTreeSet<u32> {
        ev.iter()
            .map(|v| (v.beat / 4.0).floor() as u32 + 1)
            .collect()
    };
    let other: BTreeSet<u32> = ["pad", "chords", "lead2", "keys", "vox"]
        .iter()
        .flat_map(|n| bars(&expand_hits(s, n)))
        .collect();
    let bass = bars(&expand_hits(s, "bass"));
    let harm = bars(&expand_harm(s, "lead"));
    let acid: Vec<BTreeSet<u32>> = s
        .tracks
        .iter()
        .filter(|t| matches!(&t.inst, crate::score::Instrument::Synth(p) if p.preset == Some(Preset::TechnoAcid)))
        .map(|t| bars(&expand_hits(s, &t.name)))
        .collect();
    let lead = expand_hits(s, "lead");
    let main = expand_hits(s, "acid_main");
    let main2 = expand(s, "acid_main");
    let lead2 = expand(s, "lead");
    let mut r = Src::default();
    let (mut db, mut nn, mut drops) = (0u32, 0.0f64, 0.0f64);
    let (mut ties, mut toks) = (0usize, 0usize);
    for x in s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Drop && !x.name.contains("fake"))
    {
        let range = x.at..x.at + x.bars;
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let inside = |v: &&stats::Ev| v.beat >= a && v.beat < e;
        r.drops += 1.0;
        r.no_lead +=
            (lead.iter().filter(inside).count() as f64 / x.bars as f64 <= 0.5) as u32 as f64;
        let mut ev: Vec<_> = main.iter().filter(inside).collect();
        let (name, whole) = if ev.is_empty() {
            ev = lead.iter().filter(inside).collect();
            ("lead", &lead2)
        } else {
            ("acid_main", &main2)
        };
        let lt = s.tracks.iter().find(|t| t.name == name).unwrap();
        db += x.bars;
        r.drop_npb += ev.len() as f64;
        nn += ev.len() as f64;
        r.long += ev.iter().filter(|v| v.dur > 0.51).count() as f64;
        r.harm += range.clone().filter(|b| harm.contains(b)).count() as f64;
        r.other += range.clone().filter(|b| other.contains(b)).count() as f64;
        r.bass += range.clone().filter(|b| bass.contains(b)).count() as f64;
        r.n303 += range
            .clone()
            .map(|b| acid.iter().filter(|t| t.contains(&b)).count())
            .sum::<usize>() as f64;
        for c in lt.clips.iter().filter(|c| {
            c.param.is_none()
                && !stats::is_harm(&c.clip)
                && !stats::is_roll(&c.clip)
                && range.contains(&c.at.bar)
        }) {
            for t in s.clips[&c.clip].notes.iter().flat_map(|x| x.0.iter()) {
                if let Token::Note { tie, .. } = t {
                    toks += 1;
                    ties += *tie as usize;
                }
            }
        }
        if ev.len() as f64 / x.bars as f64 > 0.5 {
            drops += 1.0;
            let ev2: Vec<_> = whole.iter().filter(inside).collect();
            r.drop_pcs += ev2
                .iter()
                .map(|v| v.midi.rem_euclid(12))
                .collect::<BTreeSet<_>>()
                .len() as f64;
            let set: BTreeSet<(i64, i32)> = ev
                .iter()
                .map(|v| (((v.beat - a) * 4.0).round() as i64, v.midi))
                .collect();
            let len = x.bars as i64 * 16;
            let p = [1, 2, 4, 8]
                .into_iter()
                .filter(|&p| (p as u32) < x.bars)
                .find(|&p| {
                    let d = p * 16;
                    set.iter()
                        .filter(|v| v.0 + d < len)
                        .all(|v| set.contains(&(v.0 + d, v.1)))
                        && set
                            .iter()
                            .filter(|v| v.0 >= d)
                            .all(|v| set.contains(&(v.0 - d, v.1)))
                })
                .unwrap_or(x.bars as i64);
            r.drop_loop += p as f64;
        }
    }
    let f = db.max(1) as f64;
    for v in [
        &mut r.drop_npb,
        &mut r.harm,
        &mut r.n303,
        &mut r.other,
        &mut r.bass,
    ] {
        *v /= f;
    }
    r.long /= nn.max(1.0);
    r.slide = ties as f64 / toks.max(1) as f64;
    r.drop_pcs /= drops.max(1.0);
    r.drop_loop /= drops.max(1.0);
    r
}

/// 本場との照合 (30 曲、同じ seed の acid-house・hard-techno・peak-time と同じ指標。docs/genres/acid-techno.md 11 章): ドロップの
/// 上モノの主役は 4 小節で頭に戻る 303 のパターン (16 分の段・スライドあり) で、ほかの 3 つ (16 小節の主題) の 1/3 以下の繰り返しの
/// 長さ・伸ばす音 5 % 以下・スライド 1 割以上。主題はドロップの 4 割以上で外す。ドロップに 303 が 2 本以上。`--nocapture` で値と旋法の分布を出す
#[test]
fn acid_techno_source() {
    let n = 30;
    let mut sums = vec![];
    for g in [
        Genre::AcidTechno,
        Genre::AcidHouse,
        Genre::HardTechno,
        Genre::PeakTime,
    ] {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        let f = n as f64;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            m.drops += x.drops;
            m.no_lead += x.no_lead;
            for (a, b) in [
                (&mut m.drop_npb, x.drop_npb),
                (&mut m.drop_pcs, x.drop_pcs),
                (&mut m.drop_loop, x.drop_loop),
                (&mut m.long, x.long),
                (&mut m.slide, x.slide),
                (&mut m.harm, x.harm),
                (&mut m.n303, x.n303),
                (&mut m.other, x.other),
                (&mut m.bass, x.bass),
            ] {
                *a += b / f;
            }
        }
        println!("{g:?}: {m:.2?} 旋法 {scales:?}");
        sums.push(m);
    }
    let (at, others) = (sums[0], &sums[1..]);
    let all = |f: &dyn Fn(&Src) -> bool| others.iter().all(f);
    let checks = [
        // 単純な反復 (1 小節の型 + 飾り、か 12 段の型。4 小節で頭に戻る)。ほかは 16 小節の主題で繰り返しが見つからない
        (
            "ドロップの主役の繰り返し",
            at.drop_loop <= 4.5 && all(&|o| o.drop_loop >= 3.0 * at.drop_loop),
        ),
        // 303 のパターンは 16 分の段 (長い音はスライドで繋ぐだけ)。ほかは主題の伸ばす音が 2 割以上
        (
            "ドロップの主役の長い音",
            at.long <= 0.05 && all(&|o| o.long >= 0.15),
        ),
        // 違う高さへのスライドが 1 割以上 (ほかは主題のタイだけで 0.06 以下)
        (
            "ドロップの主役のスライド",
            at.slide >= 0.1 && all(&|o| o.slide <= 0.06),
        ),
        // 主題を最後のドロップまで取っておく (acid-house・peak-time は全部のドロップに主題)
        (
            "主題の無いドロップ",
            at.no_lead / at.drops >= 0.4 && others[0].no_lead == 0.0 && others[2].no_lead == 0.0,
        ),
        // 303 を重ねる (ドロップの全小節に 2 本以上。ほかは 1 本以下)
        ("303 の本数", at.n303 >= 2.0 && all(&|o| o.n303 <= 1.0)),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {at:?} / {others:?}");
}
