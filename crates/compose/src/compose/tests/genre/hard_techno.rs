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
/// 歪ませ、ステップ型 LFO (`step` → カットオフ・レゾナンス・音量) を掛ける。構成の雛形の 4 小節のキック抜きが出る
#[test]
fn hard_techno_shape() {
    let g = Genre::HardTechno;
    let mut bad = vec![];
    let n = 20;
    let (mut short, mut first, mut pt_short, mut pt_first) = (0.0, 0.0, 0.0, 0.0);
    let mut fours = 0;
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
        fours += s.sections.iter().filter(|x| x.bars == 4).count();
        short += a / n as f64;
        first += b as f64 / n as f64;
        let (a, b) = sections(&generate(Genre::PeakTime, seed, &Options::default()));
        pt_short += a / n as f64;
        pt_first += b as f64 / n as f64;
    }
    println!(
        "8 小節以下の区切り {short:.2} (peak-time {pt_short:.2})、最初のドロップ {first:.1} 小節目 (peak-time {pt_first:.1})"
    );
    // 区切りの長さは構成の雛形の表 (構成の回答の Hard Techno。docs/genres/hard-techno.md 14 章) で決まる。以前の
    // 「peak-time より 8 小節以下が 1 割多い」は雛形の前の文法の決まりなので見ない。表の短い区切り (型 1 のキック抜きの
    // 4 小節) が出ることを見る
    if fours == 0 {
        bad.push("4 小節のキック抜きが出ない".into());
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 早いドロップ (docs/genres/hard-techno.md 2 章・14 章): seed 1〜60 のうち、セットアップ 8 小節と 8 小節のイントロのあと
/// 17 小節目に最初のドロップが来る割合が、構成の雛形の宣言 (最初のドロップの前がイントロだけの型の、8 小節のイントロの
/// 確率の重み付きの和) から ±0.12 に収まる (以前の決まりの 4〜6 割は雛形の前の文法のもの)。最初のドロップの小節の分布
/// (17 小節目の割合・平均・最頻) と長さの範囲を出す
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
    let ts = Genre::HardTechno.def().form_templates;
    let want = ts
        .iter()
        .filter(|t| t.secs.len() > 1 && t.secs[1].part == Part::Drop)
        .map(|t| {
            let all: f64 = t.secs[0].bars.iter().map(|b| b.1).sum();
            let eight: f64 = t.secs[0]
                .bars
                .iter()
                .filter(|b| b.0 == 8)
                .map(|b| b.1)
                .sum();
            t.weight * eight / all
        })
        .sum::<f64>()
        / ts.iter().map(|t| t.weight).sum::<f64>();
    assert!(
        (at17 - want).abs() <= 0.12,
        "17 小節目の最初のドロップ {at17:.2} (宣言 {want:.2})"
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
    /// ドロップの中の和音の根音の種類 (平均) と、ドロップの小節のうち根音が主音の割合
    roots: f64,
    tonic: f64,
    /// ドロップの前半・後半の小節のうちベース (`bass`) が鳴る割合
    bass_a: f64,
    bass_b: f64,
    /// ドロップに主題 (lead) が 1 つも無い曲 (0 か 1)
    themeless: f64,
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
        r.tonic += range
            .clone()
            .filter(|b| root.get(b) == Some(&(1, 0)))
            .count() as f64;
        let h = x.at + x.bars / 2;
        r.bass_a += (x.at..h).filter(|b| bass.contains(b)).count() as f64;
        r.bass_b += (h..x.at + x.bars).filter(|b| bass.contains(b)).count() as f64;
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
        &mut r.tonic,
    ] {
        *v /= db;
    }
    r.bass_a /= db / 2.0;
    r.bass_b /= db / 2.0;
    r.themeless = (r.drops > 0.0 && r.no_lead == r.drops) as u32 as f64;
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

/// 本場との照合とユーザーの仕様 (30 曲、同じ seed の peak-time・rawstyle・gabber と同じ指標。docs/genres/hard-techno.md 10・12 章):
/// ドロップの上モノの主役は主音 (とオクターブ) の 1〜2 小節のリフの繰り返しで、音程の種類と繰り返しの長さがほかの 3 つの
/// 1/3・1/4 以下、音数は 1 小節に 2〜4 音。主題はドロップの半分以下にしか無い (最後のドロップと、曲によってブレイク明け)。
/// ドロップの全小節にランブルと裏のオープンハット、ベースは後半に寄せる。ドロップの和音は主音中心。ブレイクは 2 回まで・
/// 4〜16 小節。`--nocapture` で値と旋法の分布を出す
#[test]
fn hard_techno_source() {
    let n = 30;
    let mut sums = vec![];
    // hard-techno のブレイクの数 (曲あたりの最大) と長さ (最小, 最大)
    let (mut br_max, mut br_len) = (0, (u32::MAX, 0));
    for g in [
        Genre::HardTechno,
        Genre::PeakTime,
        Genre::Rawstyle,
        Genre::Gabber,
    ] {
        let mut sum = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        // ブレイクの数ごとの曲数と、ブレイクの長さごとの数
        let (mut nbr, mut lbr) = (
            std::collections::BTreeMap::new(),
            std::collections::BTreeMap::new(),
        );
        let f = n as f64;
        let mut k = 0.0;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let br: Vec<_> = s.sections.iter().filter(|x| x.kind == K::Break).collect();
            *nbr.entry(br.len()).or_insert(0) += 1;
            if g == Genre::HardTechno {
                br_max = br_max.max(br.len());
                for x in &br {
                    br_len = (br_len.0.min(x.bars), br_len.1.max(x.bars));
                }
            }
            for x in br {
                *lbr.entry(x.bars).or_insert(0) += 1;
            }
            let m = src_metrics(&s);
            // 上モノの主役 (リフか主題) の音数・音程・繰り返しは、主役の鳴るドロップのある曲で平均 (hard-techno の構成の雛形の
            // 型 2 はリフも主題も無い。ユーザーの決定 2026-12-17。docs/genres/hard-techno.md 14 章)
            if m.drop_loop > 0.0 {
                k += 1.0;
                sum.drop_npb += m.drop_npb;
                sum.drop_pcs += m.drop_pcs;
                sum.drop_loop += m.drop_loop;
            }
            sum.drops += m.drops;
            sum.no_lead += m.no_lead;
            for (a, b) in [
                (&mut sum.drop_mel, m.drop_mel),
                (&mut sum.song_mel, m.song_mel),
                (&mut sum.mel_secs, m.mel_secs),
                (&mut sum.rumble, m.rumble),
                (&mut sum.bass, m.bass),
                (&mut sum.ohat, m.ohat),
                (&mut sum.roots, m.roots),
                (&mut sum.tonic, m.tonic),
                (&mut sum.bass_a, m.bass_a),
                (&mut sum.bass_b, m.bass_b),
                (&mut sum.themeless, m.themeless),
                (&mut sum.breaks, m.breaks),
                (&mut sum.break_bars, m.break_bars),
                (&mut sum.filt, m.filt),
            ] {
                *a += b / f;
            }
        }
        for v in [&mut sum.drop_npb, &mut sum.drop_pcs, &mut sum.drop_loop] {
            *v /= f64::max(k, 1.0);
        }
        println!(
            "{g:?}: 主題の無いドロップ {}/{} ({:.2})、ドロップの上モノの主役 {:.2} 音/小節・音程 {:.1} 種・繰り返し {:.1} 小節、\
             ドロップで旋律の鳴る小節 {:.2}、曲全体 {:.2}、主題のあるセクション {:.2}、ドロップのランブル {:.2}・ベース {:.2}・\
             裏のオープンハット {:.2}、ドロップの根音 {:.1} 種・主音の小節 {:.2}、ドロップの前半のベース {:.2}・後半 {:.2}、\
             主題がどのドロップにも無い曲 {:.2}、ブレイク {:.1} 個 {:.1} 小節 (個数ごとの曲数 {nbr:?}・長さごとの数 {lbr:?})、\
             フィルタの動き {:.2} / 8 小節、旋法 {scales:?}",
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
            sum.tonic,
            sum.bass_a,
            sum.bass_b,
            sum.themeless,
            sum.breaks,
            sum.break_bars,
            sum.filt,
        );
        sums.push(sum);
    }
    let (h, others) = (sums[0], &sums[1..]);
    let all = |f: &dyn Fn(&Src) -> bool| others.iter().all(f);
    let checks = [
        // 主題 (長い旋律) を後のドロップまで取っておく (ほかは主題が全部のドロップ)。
        // 主題がどのドロップにも無い曲を 3 割ほど混ぜる (ユーザーの仕様 2026-12-16 夜の 2。割合は憶測。docs/genres/hard-techno.md 13 章)。
        // rawstyle (sums[2]) は比べない: ドロップの多くがアンチクライマックスでクライマックスなしの曲もある (docs/genres/rawstyle.md 11.6。
        // 主題の無いドロップは hard-techno と同じ 5 割)。違いは次の「主題がどのドロップにも無い曲」(rawstyle は 2 割) で見る。
        // peak-time (sums[1]) も比べない: 主題の無い曲が 6〜7 割になった (ユーザーの仕様。docs/genres/peak-time.md 2 章)
        (
            "主題の無いドロップ",
            h.no_lead / h.drops >= 0.4
                && [sums[3]]
                    .iter()
                    .all(|o| o.no_lead / o.drops < h.no_lead / h.drops),
        ),
        (
            "主題がどのドロップにも無い曲",
            (0.15..=0.45).contains(&h.themeless),
        ),
        // 主音とオクターブが主のリフ (2 小節の型の後半だけ 5 度。ほかは 16 小節の主題で 5〜7 種)
        (
            "ドロップの上モノの主役の音程",
            h.drop_pcs <= 1.5 && others[1..].iter().all(|o| o.drop_pcs >= 3.0 * h.drop_pcs),
        ),
        // 1 小節か 2 小節の型の繰り返し (両方ある。ほかは繰り返しが見つからず 15〜16 小節。仕様の 1)
        (
            "ドロップの上モノの主役の繰り返し",
            h.drop_loop > 1.1
                && h.drop_loop < 1.9
                && others[1..].iter().all(|o| o.drop_loop >= 4.0 * h.drop_loop),
        ),
        // 1 小節に 2〜4 音 (仕様の 1)。peak-time・gabber (16 小節の主題) より少ない
        (
            "ドロップの上モノの主役の音数",
            (2.0..=4.0).contains(&h.drop_npb)
                && h.drop_npb < sums[1].drop_npb
                && h.drop_npb < sums[3].drop_npb,
        ),
        // 低域の芯はキック + ランブル (全部のドロップ。peak-time は一部、rawstyle・gabber は無し)
        (
            "ドロップのランブル",
            h.rumble >= 0.99 && all(&|o| o.rumble <= 0.8),
        ),
        ("ドロップの裏のオープンハット", h.ohat >= 0.99),
        // ベースは全ドロップで鳴らし続けず、前半はキック + ランブルだけが多く、後半に足す (仕様の 3。ほかは全部)
        (
            "ドロップのベースの緩急",
            h.bass <= 0.75 && h.bass_a <= 0.5 && h.bass_b >= h.bass_a + 0.3,
        ),
        // ドロップの中は主音を中心に、ところどころで少し動かす (仕様の 4。ほかは主音の小節が 4〜6 割)
        (
            "ドロップの主音の小節",
            h.tonic >= 0.75 && h.roots <= 2.2 && all(&|o| o.tonic < h.tonic - 0.15),
        ),
        // ブレイクは 1 曲に 2 回まで・4〜16 小節 (仕様の 5)
        (
            "ブレイクの数と長さ",
            br_max <= 2 && br_len.0 >= 4 && br_len.1 <= 16,
        ),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {h:?} / {others:?}");
}
