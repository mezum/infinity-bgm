//! french-house 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use crate::compose::*;
use crate::fx::FxSpec;
use crate::score::Score;

pub(super) const LIMITS: Limits = Limits {
    // 短調系 (ドリア・短調) が 6 割、長調が 4 割の設計 + 余裕
    minor_max: 0.7,
    ..Limits::DEFAULT
};

/// ループ (和音のチョップ) の計測: (曲の小節のうち chords が鳴る割合, chords の型の種類数,
/// ループのトラック (chords・gtr・pad・bass) のうちチェーンのフィルタのカットオフが 5 オクターブ以上動くトラックの数,
/// chords のダッキングの深さ (無ければ 0), chords にフェイザーとビットクラッシュの両方がある)
fn loop_feats(s: &Score) -> (f64, usize, usize, f32, bool) {
    let chords = s.tracks.iter().find(|t| t.name == "chords").unwrap();
    let mut bars = std::collections::BTreeSet::new();
    let mut kinds = std::collections::BTreeSet::new();
    for c in chords.clips.iter().filter(|c| c.param.is_none()) {
        let len = (s.clips[&c.clip].body_len() / 4.0).ceil().max(1.0) as u32;
        for b in c.at.bar..c.at.bar + c.loops.max(1) * len {
            bars.insert(b);
        }
        kinds.insert(c.clip.trim_end_matches("_sw").trim_end_matches('7'));
    }
    let swept = ["chords", "gtr", "pad", "bass"]
        .iter()
        .filter_map(|n| s.tracks.iter().find(|t| t.name == *n))
        .filter(|t| {
            let (mut lo, mut hi) = (f32::MAX, 0.0f32);
            for c in t
                .clips
                .iter()
                .filter(|c| c.param.as_deref() == Some("fx.filter.cutoff"))
            {
                for &(_, v) in &s.clips[&c.clip].env.as_ref().unwrap().0 {
                    (lo, hi) = (lo.min(v), hi.max(v));
                }
            }
            hi > 0.0 && (hi / lo).log2() >= 5.0
        })
        .count();
    let duck = chords
        .fx
        .iter()
        .find_map(|f| match f {
            FxSpec::Duck(d) => Some(d.depth),
            _ => None,
        })
        .unwrap_or(0.0);
    let tex = chords.fx.iter().any(|f| matches!(f, FxSpec::Phaser(_)))
        && chords.fx.iter().any(|f| matches!(f, FxSpec::Crush(_)));
    (
        bars.len() as f64 / s.bars as f64,
        kinds.len(),
        swept,
        duck,
        tex,
    )
}

/// フレンチハウスの形と決め手 (20 曲、docs/genres/french-house.md): 120〜126 BPM、2:00〜5:00、同じ seed で同じ譜面。
/// ループのチョップ (chords) が曲の 5 割以上で鳴り、型は 1 曲 1 つ (7 度の版を除く)。ループのトラックの 3 本以上で
/// チェーンのローパスが 5 オクターブ以上動く。chords は深くダッキングし (depth 0.75 以上)、フェイザーとビットクラッシュを通す。
/// 同じ seed の nudisco と比べて (20 曲の平均) ループの鳴る割合が 1.2 倍以上、chords の型の種類が少なく、掃引するトラックが多い
#[test]
fn french_house_shape() {
    let mut bad = vec![];
    let n = 20;
    let (mut cover, mut nd_cover, mut swept, mut nd_swept) = (0.0, 0.0, 0.0, 0.0);
    let (mut kinds, mut nd_kinds) = (0.0, 0.0);
    for seed in 1..=n {
        let s = generate(Genre::FrenchHouse, seed, &Options::default());
        if s != generate(Genre::FrenchHouse, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(120.0..=126.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        let (c, k, w, d, t) = loop_feats(&s);
        if c < 0.5 || k > 1 || w < 3 || d < 0.75 || !t {
            bad.push(format!(
                "{seed}: ループ {c:.2}・型 {k}・掃引 {w} 本・ダッキング {d}・質感 {t}"
            ));
        }
        let (nc, nk, nw, _, _) = loop_feats(&generate(Genre::NuDisco, seed, &Options::default()));
        cover += c / n as f64;
        kinds += k as f64 / n as f64;
        nd_kinds += nk as f64 / n as f64;
        swept += w as f64 / n as f64;
        nd_cover += nc / n as f64;
        nd_swept += nw as f64 / n as f64;
    }
    println!(
        "ループの鳴る割合 {cover:.2} / {nd_cover:.2}、型の種類 {kinds:.2} / {nd_kinds:.2}、5 オクターブ以上の掃引 {swept:.2} / {nd_swept:.2} 本 (french / nu-disco)"
    );
    if cover < nd_cover * 1.2 || kinds >= nd_kinds || swept <= nd_swept {
        bad.push(format!(
            "nu-disco との差: ループ {cover:.2} / {nd_cover:.2}、掃引 {swept:.2} / {nd_swept:.2}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標 (docs/genres/french-house.md 10 章。1 曲の値、ドロップはフェイクを除く)
#[derive(Debug, Default, Clone, Copy)]
struct Src {
    /// ドロップの主題 (lead) の音数 / 小節、鳴る小節の割合、音程の種類、繰り返しの長さ (小節)
    lead_npb: f64,
    lead_bars: f64,
    lead_pcs: f64,
    lead_loop: f64,
    /// 主題の無いドロップの前半 8 小節の上モノ全体 (lead・lead2・keys・vox・arp・chords・gtr・pad・pad2) の繰り返しの長さ (小節。ループで回っているか)
    upper_loop: f64,
    /// 全部のドロップの前半 8 小節の上モノ全体の繰り返しの長さ (小節)
    head_loop: f64,
    /// ドロップの数と、そのうち前半 8 小節に主題 (lead) が小節あたり 0.5 音以下のもの
    drops: f64,
    no_lead: f64,
    /// ドロップの上モノ (旋律系 lead・lead2・keys・vox・arp) の層 / 小節
    mel_layers: f64,
    /// ドロップのループ (chords) の発音 / 小節、繰り返しの長さ
    chords_npb: f64,
    chords_loop: f64,
    /// ドロップのベースの 1 小節の音程、繰り返し
    bass_pcs_bar: f64,
    bass_loop: f64,
    /// カットオフを掃引するトラックのうち、打楽器 (kick・clap・hat・ohat・perc・shaker) の数
    drum_swept: f64,
    /// ハットのスウィング %
    swing: f64,
    /// 最初のドロップまで、ブレイクの数、ドロップの平均の長さ、曲の長さ (秒)
    intro: f64,
    breaks: f64,
    drop_len: f64,
    secs: f64,
}

/// 16 分の格子で (位置, 高さ) が p 小節ずらして重なる最小の p (1・2・4・8。無ければ区間の長さ)
fn loop_len(ev: &[stats::Ev], a: f64, bars: u32) -> f64 {
    use std::collections::BTreeSet;
    let set: BTreeSet<(i64, i32)> = ev
        .iter()
        .map(|v| (((v.beat - a) * 4.0).round() as i64, v.midi))
        .collect();
    let len = bars as i64 * 16;
    [1, 2, 4, 8]
        .into_iter()
        .filter(|&p| (p as u32) < bars)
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
        .unwrap_or(bars as i64) as f64
}

fn src_metrics(s: &Score) -> Src {
    use crate::score::SectionKind;
    use std::collections::BTreeSet;
    let ex = |n: &str| stats::expand(s, n);
    let upper = [
        "lead", "lead2", "keys", "vox", "arp", "chords", "gtr", "pad", "pad2",
    ];
    let up: Vec<Vec<stats::Ev>> = upper.iter().map(|n| ex(n)).collect();
    let (lead, chords, bass) = (&up[0], &up[5], ex("bass"));
    let pcs = |v: &[stats::Ev]| {
        v.iter()
            .map(|e| e.midi.rem_euclid(12))
            .collect::<BTreeSet<_>>()
            .len() as f64
    };
    let mut r = Src::default();
    let (mut nd, mut db, mut wl, mut bb) = (0.0f64, 0.0f64, 0.0, 0.0);
    for x in s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Drop && !x.name.contains("fake"))
    {
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let inside = |v: &[stats::Ev]| -> Vec<stats::Ev> {
            v.iter()
                .filter(|v| v.beat >= a - 1e-6 && v.beat < e - 1e-6)
                .copied()
                .collect()
        };
        nd += 1.0;
        db += x.bars as f64;
        let l = inside(lead);
        r.lead_npb += l.len() as f64;
        if l.len() as f64 / x.bars as f64 > 0.5 {
            wl += 1.0;
            r.lead_pcs += pcs(&l);
            r.lead_loop += loop_len(&l, a, x.bars);
        }
        let h = x.bars.min(8);
        let head: Vec<stats::Ev> = up
            .iter()
            .flat_map(|v| inside(v))
            .filter(|v| v.beat < a + 4.0 * h as f64 - 1e-6)
            .collect();
        r.drops += 1.0;
        r.head_loop += loop_len(&head, a, h);
        let theme = l
            .iter()
            .filter(|v| v.beat < a + 4.0 * h as f64 - 1e-6)
            .count();
        if theme as f64 / h as f64 <= 0.5 {
            r.no_lead += 1.0;
            r.upper_loop += loop_len(&head, a, h);
        }
        let c = inside(chords);
        r.chords_npb += c.len() as f64;
        r.chords_loop += loop_len(&c, a, x.bars);
        let bv = inside(&bass);
        r.bass_loop += loop_len(&bv, a, x.bars);
        for b in x.at..x.at + x.bars {
            let in_bar = |v: &stats::Ev| (v.beat / 4.0).floor() as u32 + 1 == b;
            r.lead_bars += l.iter().any(in_bar) as u32 as f64;
            r.mel_layers += up[..5].iter().filter(|v| v.iter().any(in_bar)).count() as f64;
            let bs: Vec<stats::Ev> = bv.iter().filter(|v| in_bar(v)).copied().collect();
            if !bs.is_empty() {
                bb += 1.0;
                r.bass_pcs_bar += pcs(&bs);
            }
        }
        r.drop_len += x.bars as f64;
    }
    let (nd, db) = (nd.max(1.0), db.max(1.0));
    r.lead_npb /= db;
    r.lead_bars /= db;
    r.mel_layers /= db;
    r.chords_npb /= db;
    r.lead_pcs /= f64::max(wl, 1.0);
    r.lead_loop /= f64::max(wl, 1.0);
    r.upper_loop /= f64::max(r.no_lead, 1.0);
    r.chords_loop /= nd;
    r.head_loop /= nd;
    r.bass_loop /= nd;
    r.drop_len /= nd;
    r.bass_pcs_bar /= f64::max(bb, 1.0);
    r.drum_swept = ["kick", "clap", "hat", "ohat", "perc", "shaker"]
        .iter()
        .filter(|n| {
            s.tracks.iter().any(|t| {
                t.name == **n
                    && t.clips
                        .iter()
                        .any(|c| c.param.as_deref() == Some("fx.filter.cutoff"))
            })
        })
        .count() as f64;
    r.swing = super::super::sound::swing_of(s, "hat").unwrap_or(50.0);
    r.intro = s
        .sections
        .iter()
        .find(|x| x.kind == SectionKind::Drop)
        .map_or(0, |x| x.at - 1) as f64;
    r.breaks = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Break)
        .count() as f64;
    r.secs = s.bars as f64 * 240.0 / s.tempo[0].bpm;
    r
}

/// 本場との照合 (30 曲、同じ seed の nu-disco・deep-house と同じ指標。docs/genres/french-house.md 10 章): ドロップの 4 割以上で前半 8 小節に
/// 主題が無く、その頭は上モノ全体が 4 小節以下のループで回る。ループの和音のチョップは 2 小節で繰り返す。イントロ・ブレイク・アウトロで
/// 打楽器もループと一緒にローパスで閉じる。`--nocapture` で値と旋法を出す
#[test]
fn french_house_source() {
    let n = 30;
    let mut sums = vec![];
    for g in [Genre::FrenchHouse, Genre::NuDisco, Genre::DeepHouse] {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            let f = n as f64;
            for (a, b) in [
                (&mut m.drops, x.drops * f),
                (&mut m.no_lead, x.no_lead * f),
                (&mut m.lead_npb, x.lead_npb),
                (&mut m.lead_bars, x.lead_bars),
                (&mut m.lead_pcs, x.lead_pcs),
                (&mut m.lead_loop, x.lead_loop),
                (&mut m.upper_loop, x.upper_loop * x.no_lead * f),
                (&mut m.mel_layers, x.mel_layers),
                (&mut m.head_loop, x.head_loop),
                (&mut m.chords_npb, x.chords_npb),
                (&mut m.chords_loop, x.chords_loop),
                (&mut m.bass_pcs_bar, x.bass_pcs_bar),
                (&mut m.bass_loop, x.bass_loop),
                (&mut m.drum_swept, x.drum_swept),
                (&mut m.swing, x.swing),
                (&mut m.intro, x.intro),
                (&mut m.breaks, x.breaks),
                (&mut m.drop_len, x.drop_len),
                (&mut m.secs, x.secs),
            ] {
                *a += b / f;
            }
        }
        m.upper_loop /= m.no_lead.max(1.0);
        println!("{g:?}: {m:?} 旋法 {scales:?}");
        sums.push(m);
    }
    let (t, others) = (sums[0], &sums[1..]);
    let all = |f: &dyn Fn(&Src) -> bool| others.iter().all(f);
    let checks = [
        // ドロップはループで始める: 4 割以上のドロップで前半 8 小節に主題が無い (nu-disco は主題が全部のドロップの頭から。deep-house は
        // スタブで始めるドロップがあるので比べない: docs/genres/deep-house.md)
        (
            "前半に主題の無いドロップ",
            t.no_lead / t.drops >= 0.4 && others[0].no_lead / others[0].drops < 0.2,
        ),
        // 主題の無いドロップの頭は上モノ全体が 2〜4 小節のループで回る
        ("主題の無いドロップの上モノの繰り返し", t.upper_loop <= 4.0),
        // ドロップの頭の上モノの繰り返しがほか (主題で 8 小節) より短い
        (
            "ドロップの頭の上モノの繰り返し",
            all(&|o| t.head_loop < 0.8 * o.head_loop),
        ),
        // ループの和音のチョップは 2 小節以下で繰り返す (ほかの和音は 14 小節以上)
        (
            "ループの繰り返し",
            t.chords_loop <= 2.5 && all(&|o| o.chords_loop >= 4.0 * t.chords_loop),
        ),
        // 打楽器もループと一緒にフィルタで閉じる
        (
            "打楽器のフィルタ",
            t.drum_swept >= 4.0 && all(&|o| o.drum_swept < 1.0),
        ),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {t:?} / {others:?}");
}
