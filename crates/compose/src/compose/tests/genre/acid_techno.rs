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

/// トラックの `param` のオートメーションの点 (配置の小節, 小節の位置 (1 始まり、小数), 値)。時刻順
fn auto_points(s: &Score, track: &str, param: &str) -> Vec<(u32, f64, f32)> {
    let t = s.tracks.iter().find(|t| t.name == track).unwrap();
    let mut v: Vec<(u32, f64, f32)> = t
        .clips
        .iter()
        .filter(|c| c.param.as_deref() == Some(param))
        .flat_map(|c| {
            s.clips[&c.clip]
                .env
                .as_ref()
                .unwrap()
                .0
                .iter()
                .map(move |&(b, x)| (c.at.bar, c.at.bar as f64 + b / 4.0, x))
        })
        .collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v
}

/// アシッドテクノの形と決め手 (20 曲、docs/genres/acid-techno.md): 132〜144 BPM、2:00〜5:00、転調しない。主旋律 `lead` は
/// 303 (`techno_acid`、レゾナンス 0.75 以上) を drive で歪ませ、ステップ型 LFO (`step` → カットオフ・レゾナンス) を掛ける。
/// 主旋律とドロップの主役の 303 (`acid_main`) の音の 2 割以上にアクセント、カットオフの掃引は 600 Hz 以下から 2 kHz 以上まで。2 本目の 303 (`arp`) はモノ
/// (glide あり) の 16 分のパターンで、音の 1 割以上がスライド。同じ seed の peaktime より和音 (chords・pad) の発音が少ない (20 曲の平均)。
/// 16 小節以上のドロップがある曲は、主役の 303 の型の差し替えと歪みの量の変化がある
#[test]
fn acid_techno_shape() {
    let mut bad = vec![];
    let n = 20;
    let (mut sum, mut pt) = ([0.0; 3], 0.0);
    for seed in 1..=n {
        let s = generate(Genre::AcidTechno, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(132.0..=144.0).contains(&bpm) {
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
        // ユーザーの仕様 3: 16 小節以上のドロップがある曲は、主役の 303 の型の差し替え (`acid_main_var`) と歪みの量の変化がある
        let long = s
            .sections
            .iter()
            .any(|x| x.kind == SectionKind::Drop && x.bars >= 16);
        let main = s.tracks.iter().find(|t| t.name == "acid_main").unwrap();
        let var = main.clips.iter().any(|c| c.clip == "acid_main_var");
        let drive: std::collections::BTreeSet<u32> = main
            .clips
            .iter()
            .filter(|c| c.param.as_deref() == Some("fx.drive.amount"))
            .flat_map(|c| &s.clips[&c.clip].env.as_ref().unwrap().0)
            .map(|&(_, v)| (v * 100.0).round() as u32)
            .collect();
        if long && (!var || drive.len() < 2) {
            bad.push(format!("{seed}: 型の差し替え {var}・歪みの値 {drive:?}"));
        }
        // ユーザーの仕様 (回答 2 通目の 1): 16 小節以上の最後のドロップは、終わりの 8 小節の前はフィルタを絞り (主題の 303・主役の 303 の
        // カットオフ 1.5 kHz 以下)、主題を小さく。終わりの 8 小節の頭で一気に開く (2.4 kHz 以上) と主題が元の音量に戻る
        if let Some(d) = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .filter(|x| x.bars >= 16)
        {
            let e8 = d.at + d.bars - 8;
            for name in ["lead", "acid_main"] {
                let pts = auto_points(&s, name, "filter.cutoff");
                let pre = pts
                    .iter()
                    .filter(|x| (d.at..e8).contains(&x.0))
                    .fold(0f32, |m, x| m.max(x.2));
                let at8 = pts
                    .iter()
                    .filter(|x| x.1 == e8 as f64)
                    .fold(0f32, |m, x| m.max(x.2));
                if pre > 1500.0 || at8 < 2400.0 {
                    bad.push(format!(
                        "{seed}: 最後のドロップの {name} のカットオフ 前 {pre:.0}・終わりの 8 小節の頭 {at8:.0}"
                    ));
                }
            }
            let vol = auto_points(&s, "lead", "volume");
            let at = |bar: u32| {
                vol.iter()
                    .rfind(|x| x.1 <= bar as f64)
                    .map(|x| x.2)
                    .unwrap_or(lead.volume)
            };
            if at(d.at) >= at(e8) * 0.8 {
                bad.push(format!(
                    "{seed}: 最後のドロップの主題の音量 {:.3} → {:.3}",
                    at(d.at),
                    at(e8)
                ));
            }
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
    /// ドロップの小節あたりに鳴る 303 (`techno_acid`) のトラックの数、303 が 1 本だけの小節・3 本以上の小節の割合
    n303: f64,
    one: f64,
    three: f64,
    /// ドロップの小節のうち主題 (`lead`) が鳴る割合
    lead: f64,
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
    let lead_bars = bars(&expand_hits(s, "lead"));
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
        for b in range.clone() {
            let k = acid.iter().filter(|t| t.contains(&b)).count();
            r.n303 += k as f64;
            r.one += (k == 1) as u32 as f64;
            r.three += (k >= 3) as u32 as f64;
            r.lead += lead_bars.contains(&b) as u32 as f64;
        }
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
            // 8 小節ごとの区切りの中で探す (型を 8 小節ごとに差し替えるので。ユーザーの仕様 3)
            let blocks = x.bars.div_ceil(8) as i64;
            let mut sum = 0.0;
            for k in 0..blocks {
                let (lo, hi) = (k * 128, ((k + 1) * 128).min(x.bars as i64 * 16));
                let len = hi - lo;
                let set: BTreeSet<(i64, i32)> = set
                    .iter()
                    .filter(|v| (lo..hi).contains(&v.0))
                    .map(|v| (v.0 - lo, v.1))
                    .collect();
                let p = [1, 2, 4]
                    .into_iter()
                    .filter(|&p| p * 16 < len)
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
                    .unwrap_or(len / 16);
                sum += p as f64;
            }
            r.drop_loop += sum / blocks as f64;
        }
    }
    let f = db.max(1) as f64;
    for v in [
        &mut r.drop_npb,
        &mut r.harm,
        &mut r.n303,
        &mut r.one,
        &mut r.three,
        &mut r.lead,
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

/// 本場との照合とユーザーの仕様 (30 曲、同じ seed の acid-house・hard-techno と同じ指標。docs/genres/acid-techno.md 11・12・13 章):
/// ドロップの上モノの主役は 4 小節で頭に戻る 303 のパターン (16 分の段・スライドあり。8 小節ごとに型を差し替える) で、伸ばす音 5 % 以下・
/// スライド 1 割以上。主題は最後のドロップだけ (3 本になるのはその終わりの 8 小節)。303 は 1〜2 本が中心で 3 本は一部。ドロップの 303 でない上モノ・ベースは一部。
/// `--nocapture` で値と旋法の分布を出す
#[test]
fn acid_techno_source() {
    let n = 30;
    let mut sums = vec![];
    for g in [
        Genre::AcidTechno,
        Genre::AcidHouse,
        Genre::HardTechno,
        // peak-time は外した: ドロップの主役が 1〜2 小節のリフになり、主題が前半に無いドロップがある (docs/genres/peak-time.md)
    ] {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        let f = n as f64;
        // 主役の音程・繰り返し・長い音を測れるドロップのある曲の数 (hard-techno の主題の無い曲は 0 で平均を下げないよう外す。
        // 長い音は構成の雛形の型 2 (主題なし 25 %) で主題の無い曲が増えて当たったので同じく外す。docs/genres/hard-techno.md 14 章)
        let mut k = 0.0;
        // 303 でない上モノは、構成の雛形でどのドロップも和音を抜く曲 (hard-techno の型 2。スタブ・和音・アルペジオを使わない。
        // ユーザーの決定 2026-12-17) を除いて平均
        let mut ko = 0.0;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            m.drops += x.drops;
            m.no_lead += x.no_lead;
            let p = plan_for(g.def(), seed, &Options::default());
            let drops: Vec<usize> = (0..p.secs.len())
                .filter(|&i| p.secs[i].part == Part::Drop)
                .collect();
            let no_chords = !drops.is_empty()
                && drops
                    .iter()
                    .all(|&i| super::super::common::tpl_cuts(&p, i, form::Role::Chords));
            if !no_chords {
                ko += 1.0;
                m.other += x.other;
            }
            if x.drop_loop > 0.0 {
                k += 1.0;
                m.drop_pcs += x.drop_pcs;
                m.drop_loop += x.drop_loop;
                m.long += x.long;
            }
            for (a, b) in [
                (&mut m.drop_npb, x.drop_npb),
                (&mut m.slide, x.slide),
                (&mut m.harm, x.harm),
                (&mut m.n303, x.n303),
                (&mut m.one, x.one),
                (&mut m.three, x.three),
                (&mut m.lead, x.lead),
                (&mut m.bass, x.bass),
            ] {
                *a += b / f;
            }
        }
        m.drop_pcs /= f64::max(k, 1.0);
        m.drop_loop /= f64::max(k, 1.0);
        m.long /= f64::max(k, 1.0);
        m.other /= f64::max(ko, 1.0);
        println!("{g:?}: {m:.2?} 旋法 {scales:?}");
        sums.push(m);
    }
    let (at, others) = (sums[0], &sums[1..]);
    let all = |f: &dyn Fn(&Src) -> bool| others.iter().all(f);
    let checks = [
        // 単純な反復 (1 小節の型 + 飾り、か 12・14・15 段の型。4 小節で頭に戻る)。8 小節の区切りごとに型を差し替えるので、区切りの中で見る。
        // ほかは主題で区切りの中に繰り返しが見つからない (acid-house は回答 2 通目でドロップのリフを後半だけにし、区切りの半分が空なので比べない)
        (
            "ドロップの主役の繰り返し",
            at.drop_loop <= 4.5
                && others[1..]
                    .iter()
                    .all(|o| o.drop_loop >= 1.8 * at.drop_loop),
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
        // ユーザーの仕様 2: 主題 (長い旋律) は最後のドロップだけ (ドロップの小節の 5.5 割以下。acid-house は自身の
        // 回答 2 通目でドロップの上モノを減らしたので比べない)
        ("主題の鳴るドロップの小節", at.lead > 0.0 && at.lead <= 0.55),
        // ユーザーの仕様 5: 303 は 1〜2 本が中心。1 本だけの小節も、3 本の小節 (クライマックスの短い区間) も一部
        (
            "303 の本数",
            (1.2..=2.2).contains(&at.n303)
                && at.one >= 0.2
                && at.three > 0.0
                && at.three <= 0.3
                && all(&|o| o.n303 <= 1.0 && o.three == 0.0),
        ),
        // ユーザーの仕様 2: ドロップの 303 でない上モノは「ほとんど無い〜ときどき」(単発のスタブと最後のドロップの終わりの 8 小節の重ねだけ)。
        // hard-techno は全部の小節 (acid-house は自身の回答 2 通目で減らしたので比べない)
        (
            "ドロップの 303 でない上モノ",
            at.other <= 0.35 && others[1..].iter().all(|o| o.other >= 0.9),
        ),
        // ユーザーの仕様 1: 低域は 303 + キックが基本。サブベースを足す曲は一部 (acid-house は全部の小節にベース。hard-techno は
        // 自身の仕様でドロップのベースを減らしたので比べない)
        (
            "ドロップのベース",
            at.bass > 0.0 && at.bass <= 0.5 && others[0].bass >= 0.9,
        ),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {at:?} / {others:?}");
}
