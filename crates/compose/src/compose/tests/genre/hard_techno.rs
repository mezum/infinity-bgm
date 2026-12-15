//! hard-techno 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use crate::score::{Score, SectionKind as K};
use crate::synth::{ModDst, ModSrc};

pub(super) const LIMITS: Limits = Limits {
    // 暗いジャンルの例外 (peaktime と同じ): スケールは短調・フリギア・ドリアだけ (短調系 10 割。明るさの設定では長調系も)
    minor_max: 1.0,
    ..Limits::DEFAULT
};

/// 展開の区切りの計測: (ヴァース・ビルド・ドロップ・ブレイクのうち 8 小節以下の割合, 最初のドロップの小節)
fn sections(s: &Score) -> (f64, u32) {
    let body: Vec<_> = s
        .sections
        .iter()
        .filter(|x| matches!(x.kind, K::Verse | K::Build | K::Drop | K::Break))
        .collect();
    let short = body.iter().filter(|x| x.bars <= 8).count() as f64 / body.len().max(1) as f64;
    let first = s
        .sections
        .iter()
        .find(|x| x.kind == K::Drop)
        .map_or(0, |x| x.at);
    (short, first)
}

/// ハードテクノの形と決め手 (20 曲、docs/genres/hard-techno.md): 145〜155 BPM、2:00〜5:00、転調しない、同じ seed で同じ譜面。
/// キックのチェーンに drive (キットの techno を歪ませる)、ランブルは全部の曲。主旋律 `lead` は 303 でないリフの音色を drive で
/// 歪ませ、ステップ型 LFO (`step` → カットオフ・レゾナンス・音量) を掛ける。同じ seed の peaktime より 8 小節以下の区切りが多い (20 曲の平均)
#[test]
fn hard_techno_shape() {
    let g = Genre::HardTechno;
    let mut bad = vec![];
    let n = 20;
    let (mut short, mut first, mut pt_short, mut pt_first) = (0.0, 0.0, 0.0, 0.0);
    for seed in 1..=n {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(145.0..=155.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        let track = |name: &str| s.tracks.iter().find(|t| t.name == name);
        if !track("kick").is_some_and(|t| t.fx.iter().any(|f| f.name() == "drive")) {
            bad.push(format!("{seed}: キックが歪んでいない"));
        }
        if !track("rumble").is_some_and(|t| t.fx.iter().any(|f| f.name() == "drive")) {
            bad.push(format!("{seed}: 歪んだランブルが無い"));
        }
        let lead = track("lead").unwrap();
        let steps = match &lead.inst {
            crate::score::Instrument::Synth(p) => p
                .mods
                .iter()
                .filter(|m| m.src == ModSrc::Step)
                .map(|m| m.dst)
                .collect::<Vec<_>>(),
            _ => vec![],
        };
        let name = synth_name(&s, "lead").unwrap_or_default();
        if name == "TechnoAcid"
            || steps != [ModDst::Cutoff, ModDst::Reso, ModDst::Amp]
            || !lead.fx.iter().any(|f| f.name() == "drive")
        {
            bad.push(format!("{seed}: lead が {name} {steps:?}"));
        }
        let (a, b) = sections(&s);
        short += a / n as f64;
        first += b as f64 / n as f64;
        let (a, b) = sections(&generate(Genre::PeakTime, seed, &Options::default()));
        pt_short += a / n as f64;
        pt_first += b as f64 / n as f64;
    }
    println!(
        "8 小節以下の区切り {short:.2} (peak-time {pt_short:.2})、最初のドロップ {first:.1} 小節目 (peak-time {pt_first:.1})"
    );
    if short < pt_short + 0.1 {
        bad.push(format!(
            "8 小節以下の区切り {short:.2} / peak-time {pt_short:.2}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 早いドロップ (docs/genres/hard-techno.md 2 章): seed 1〜60 のうち 4〜6 割は、セットアップ 8 小節と 8 小節のあと 17 小節目に
/// 最初のドロップ。最初のドロップの小節の分布 (17 小節目の割合・平均・最頻) と長さの範囲を出す
#[test]
fn hard_techno_early_drop() {
    let n = 60;
    let mut firsts = vec![];
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for seed in 1..=n {
        let s = generate(Genre::HardTechno, seed, &Options::default());
        firsts.push(sections(&s).1);
        let sec = s.bars as f64 * 240.0 / s.tempo[0].bpm;
        (lo, hi) = (lo.min(sec), hi.max(sec));
    }
    let at17 = firsts.iter().filter(|&&b| b == 17).count() as f64 / n as f64;
    let mean = firsts.iter().sum::<u32>() as f64 / n as f64;
    let mut hist = std::collections::BTreeMap::new();
    for b in &firsts {
        *hist.entry(*b).or_insert(0) += 1;
    }
    let mode = hist.iter().rev().max_by_key(|x| x.1).unwrap().0;
    println!(
        "最初のドロップ: 17 小節目 {at17:.2}、平均 {mean:.1}、最頻 {mode} {hist:?}、長さ {lo:.0}〜{hi:.0} 秒"
    );
    assert!(
        (0.4..=0.6).contains(&at17),
        "17 小節目の最初のドロップ {at17:.2}"
    );
}

/// 本場との照合の指標 (docs/genres/hard-techno.md 10 章)。peak-time・rawstyle・gabber にも同じ物差しを当てる
#[derive(Default, Debug, Clone, Copy)]
struct Src {
    /// 本当のドロップの数と、そのうち主題 (lead) が小節あたり 0.5 音以下のもの
    drops: f64,
    no_lead: f64,
    /// ドロップの上モノの主役 (hard-techno はリフ `stab_loop`、無ければ主題 `lead`) の小節あたりの音数と、
    /// 旋律 (lead・lead2・keys・vox・arp・stab_loop) の鳴る小節の割合
    drop_npb: f64,
    drop_mel: f64,
    /// ドロップの上モノの主役の音程の種類 (ピッチクラス。音のあるドロップの平均) と、繰り返しの長さ (小節。同じ)
    drop_pcs: f64,
    drop_loop: f64,
    /// 曲全体で旋律の鳴る小節の割合と、主題 (lead) のあるセクションの割合
    song_mel: f64,
    mel_secs: f64,
    /// ドロップの小節のうち ランブル・ベース・裏のオープンハット (拍の裏) が鳴る割合
    rumble: f64,
    bass: f64,
    ohat: f64,
    /// ドロップの中の和音の根音の種類 (平均)
    roots: f64,
    /// ブレイクの数と小節数 (1 曲あたり)
    breaks: f64,
    break_bars: f64,
    /// フィルタのカットオフのオートメーションの数 (8 小節あたり)
    filt: f64,
}

fn src_metrics(s: &Score) -> Src {
    use crate::compose::stats::expand;
    use std::collections::BTreeSet;
    let bars_of = |name: &str| -> BTreeSet<u32> {
        expand(s, name)
            .iter()
            .map(|v| (v.beat / 4.0).floor() as u32 + 1)
            .collect()
    };
    let mel: BTreeSet<u32> = ["lead", "lead2", "keys", "vox", "arp", "stab_loop"]
        .iter()
        .flat_map(|n| bars_of(n))
        .collect();
    let lead_bars = bars_of("lead");
    let lead = expand(s, "lead");
    let riff = expand(s, "stab_loop");
    let (rumble, bass) = (bars_of("rumble"), bars_of("bass"));
    let ohat: BTreeSet<u32> = expand(s, "ohat")
        .iter()
        .filter(|v| (v.beat.rem_euclid(1.0) - 0.5).abs() < 0.01)
        .map(|v| (v.beat / 4.0).floor() as u32 + 1)
        .collect();
    // 小節ごとの最初の和音の根音 (度数, 臨時記号)
    let mut root = std::collections::BTreeMap::new();
    for c in &s.chords {
        for (i, bar) in c.prog.0.iter().enumerate() {
            root.insert(c.at + i as u32, (bar[0].degree, bar[0].acc));
        }
    }
    let mut r = Src::default();
    let (mut db, mut with_lead) = (0, 0.0f64);
    for x in s
        .sections
        .iter()
        .filter(|x| x.kind == K::Drop && !x.name.contains("fake"))
    {
        let range = x.at..x.at + x.bars;
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let inside = |v: &&crate::compose::stats::Ev| v.beat >= a && v.beat < e;
        let theme = lead.iter().filter(inside).count();
        r.drops += 1.0;
        r.no_lead += (theme as f64 / x.bars as f64 <= 0.5) as u32 as f64;
        let mut ev: Vec<_> = riff.iter().filter(inside).collect();
        if ev.is_empty() {
            ev = lead.iter().filter(inside).collect();
        }
        r.drop_npb += ev.len() as f64;
        r.drop_mel += range.clone().filter(|b| mel.contains(b)).count() as f64;
        r.rumble += range.clone().filter(|b| rumble.contains(b)).count() as f64;
        r.bass += range.clone().filter(|b| bass.contains(b)).count() as f64;
        r.ohat += range.clone().filter(|b| ohat.contains(b)).count() as f64;
        r.roots += range
            .clone()
            .filter_map(|b| root.get(&b))
            .collect::<BTreeSet<_>>()
            .len() as f64;
        db += x.bars;
        if ev.len() as f64 / x.bars as f64 > 0.5 {
            with_lead += 1.0;
            r.drop_pcs += ev
                .iter()
                .map(|v| v.midi.rem_euclid(12))
                .collect::<BTreeSet<_>>()
                .len() as f64;
            // 繰り返しの長さ: 16 分の格子で (位置, 高さ) が p 小節ずらして重なる最小の p (1・2・4・8。無ければドロップの長さ)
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
    let db = db.max(1) as f64;
    for v in [
        &mut r.drop_npb,
        &mut r.drop_mel,
        &mut r.rumble,
        &mut r.bass,
        &mut r.ohat,
    ] {
        *v /= db;
    }
    r.roots /= r.drops.max(1.0);
    r.drop_pcs /= with_lead.max(1.0);
    r.drop_loop /= with_lead.max(1.0);
    r.song_mel = mel.len() as f64 / s.bars as f64;
    let secs: Vec<_> = s.sections.iter().filter(|x| x.kind != K::Setup).collect();
    r.mel_secs = secs
        .iter()
        .filter(|x| (x.at..x.at + x.bars).any(|b| lead_bars.contains(&b)))
        .count() as f64
        / secs.len() as f64;
    let br: Vec<_> = s.sections.iter().filter(|x| x.kind == K::Break).collect();
    r.breaks = br.len() as f64;
    r.break_bars = br.iter().map(|x| x.bars as f64).sum();
    r.filt = s
        .tracks
        .iter()
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.as_deref() == Some("filter.cutoff"))
        .count() as f64
        / (s.bars as f64 / 8.0);
    r
}

/// 本場との照合 (30 曲、同じ seed の peak-time・rawstyle・gabber と同じ指標。docs/genres/hard-techno.md 10 章): ドロップの上モノの
/// 主役は主音 (とオクターブ) の 1 小節のリフの繰り返しで、音程の種類と繰り返しの長さがほかの 3 つの 1/3・1/4 以下、音数は
/// peak-time・gabber より少ない。主題はドロップの半分以下にしか無い (ほかの 3 つより少ない)。ドロップの全小節にランブルと
/// 裏のオープンハット (ほかはランブルが 8 割以下)。`--nocapture` で値と旋法の分布を出す
#[test]
fn hard_techno_source() {
    let n = 30;
    let mut sums = vec![];
    for g in [
        Genre::HardTechno,
        Genre::PeakTime,
        Genre::Rawstyle,
        Genre::Gabber,
    ] {
        let mut sum = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        let f = n as f64;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let m = src_metrics(&s);
            sum.drops += m.drops;
            sum.no_lead += m.no_lead;
            for (a, b) in [
                (&mut sum.drop_npb, m.drop_npb),
                (&mut sum.drop_mel, m.drop_mel),
                (&mut sum.drop_pcs, m.drop_pcs),
                (&mut sum.drop_loop, m.drop_loop),
                (&mut sum.song_mel, m.song_mel),
                (&mut sum.mel_secs, m.mel_secs),
                (&mut sum.rumble, m.rumble),
                (&mut sum.bass, m.bass),
                (&mut sum.ohat, m.ohat),
                (&mut sum.roots, m.roots),
                (&mut sum.breaks, m.breaks),
                (&mut sum.break_bars, m.break_bars),
                (&mut sum.filt, m.filt),
            ] {
                *a += b / f;
            }
        }
        println!(
            "{g:?}: 主題の無いドロップ {}/{} ({:.2})、ドロップの上モノの主役 {:.2} 音/小節・音程 {:.1} 種・繰り返し {:.1} 小節、\
             ドロップで旋律の鳴る小節 {:.2}、曲全体 {:.2}、主題のあるセクション {:.2}、ドロップのランブル {:.2}・ベース {:.2}・\
             裏のオープンハット {:.2}、ドロップの根音 {:.1} 種、ブレイク {:.1} 個 {:.1} 小節、フィルタの動き {:.2} / 8 小節、旋法 {scales:?}",
            sum.no_lead,
            sum.drops,
            sum.no_lead / sum.drops,
            sum.drop_npb,
            sum.drop_pcs,
            sum.drop_loop,
            sum.drop_mel,
            sum.song_mel,
            sum.mel_secs,
            sum.rumble,
            sum.bass,
            sum.ohat,
            sum.roots,
            sum.breaks,
            sum.break_bars,
            sum.filt,
        );
        sums.push(sum);
    }
    let (h, others) = (sums[0], &sums[1..]);
    let all = |f: &dyn Fn(&Src) -> bool| others.iter().all(f);
    let checks = [
        // 主題を最後のドロップまで取っておく (ほかは主題が全部のドロップか、rawstyle は 4 割が無い)
        (
            "主題の無いドロップ",
            h.no_lead / h.drops >= 0.4 && all(&|o| o.no_lead / o.drops < h.no_lead / h.drops),
        ),
        // 主音とオクターブだけのリフ (ほかは 16 小節の主題で 5〜7 種)
        (
            "ドロップの上モノの主役の音程",
            h.drop_pcs <= 1.5 && all(&|o| o.drop_pcs >= 3.0 * h.drop_pcs),
        ),
        // 1 小節の型の繰り返し (ほかは繰り返しが見つからず 15〜16 小節)
        (
            "ドロップの上モノの主役の繰り返し",
            h.drop_loop <= 2.0 && all(&|o| o.drop_loop >= 4.0 * h.drop_loop),
        ),
        // 旋律を句読点に: peak-time・gabber (16 小節の主題) より音が少ない
        (
            "ドロップの上モノの主役の音数",
            h.drop_npb < sums[1].drop_npb && h.drop_npb < sums[3].drop_npb,
        ),
        // 低域の芯はキック + ランブル (全部のドロップ。peak-time は一部、rawstyle・gabber は無し)
        (
            "ドロップのランブル",
            h.rumble >= 0.99 && all(&|o| o.rumble <= 0.8),
        ),
        ("ドロップの裏のオープンハット", h.ohat >= 0.99),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {h:?} / {others:?}");
}
