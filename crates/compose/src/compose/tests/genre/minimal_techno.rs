//! minimal-techno 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::song::{lowpass, rms_db};
use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use crate::score::{Instrument, Score, SectionKind};
use std::collections::BTreeSet;

pub(super) const LIMITS: Limits = Limits {
    // 短調系 (短調 5 割・ドリア 3 割) が 8 割。ミクソリディア 2 割
    minor_max: 0.85,
    ..Limits::DEFAULT
};

/// 決め手の計測 (1 曲): ドロップの小節で鳴るトラックの数の平均、谷 (ヴァース・ブレイク) の小節で鳴るトラックの数の平均、
/// 1 小節あたりの発音数 (全トラック。同じ拍の和音は 1 発)、和音 (chords・pad) の 1 発の音の数 (ピッチクラス) の平均
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Minimal {
    pub(crate) drop_tracks: f64,
    pub(crate) valley_tracks: f64,
    pub(crate) notes_per_bar: f64,
    pub(crate) voices: f64,
}

impl Minimal {
    /// 山と谷の編成の差 (トラックの数)
    pub(crate) fn rise(&self) -> f64 {
        self.drop_tracks - self.valley_tracks
    }
}

pub(crate) fn minimal(s: &Score) -> Minimal {
    // 小節ごとに鳴っているトラックの集合と、全体の発音数
    let mut bars: Vec<BTreeSet<&str>> = vec![BTreeSet::new(); s.bars as usize + 2];
    let mut hits = 0usize;
    for t in &s.tracks {
        let beats: BTreeSet<i64> = stats::expand_hits(s, &t.name)
            .iter()
            .map(|e| (e.beat * 48.0).round() as i64)
            .collect();
        hits += beats.len();
        for b in beats {
            if let Some(x) = bars.get_mut((b / 192) as usize + 1) {
                x.insert(t.name.as_str());
            }
        }
    }
    let mean = |kinds: &[SectionKind]| {
        let v: Vec<usize> = s
            .sections
            .iter()
            .filter(|x| kinds.contains(&x.kind))
            .flat_map(|x| x.at..x.at + x.bars)
            .filter_map(|b| bars.get(b as usize).map(|x| x.len()))
            .collect();
        v.iter().sum::<usize>() as f64 / v.len().max(1) as f64
    };
    let (mut n, mut pcs) = (0usize, 0usize);
    for t in ["chords", "pad"] {
        for (_, v) in stats::chord_voicings(s, t) {
            n += 1;
            pcs += v
                .iter()
                .fold(0u16, |m, &x| m | 1 << x.rem_euclid(12))
                .count_ones() as usize;
        }
    }
    Minimal {
        drop_tracks: mean(&[SectionKind::Drop]),
        valley_tracks: mean(&[SectionKind::Verse, SectionKind::Break]),
        notes_per_bar: hits as f64 / s.bars as f64,
        voices: pcs as f64 / n.max(1) as f64,
    }
}

/// `n` 曲の平均
pub(crate) fn minimal_mean(g: Genre, n: u64) -> Minimal {
    let mut m = Minimal::default();
    for seed in 1..=n {
        let d = minimal(&generate(g, seed, &Options::default()));
        let k = 1.0 / n as f64;
        m.drop_tracks += d.drop_tracks * k;
        m.valley_tracks += d.valley_tracks * k;
        m.notes_per_bar += d.notes_per_bar * k;
        m.voices += d.voices * k;
    }
    m
}

/// ミニマルテクノの形 (20 曲、docs/genres/minimal-techno.md): 124〜130 BPM、2:00〜5:00、転調しない、同じ seed で同じ譜面、
/// 和音の 1 発の音の数の平均は 2.1 以下 (1 音・空虚 5 度。sus などで 3 音になる和音が少しある)。同じ seed の peaktime・tech-house と比べて (20 曲の平均): ドロップで鳴るトラックの数・
/// 1 小節あたりの発音数・和音の音の数・山と谷の編成の差がどれよりも小さい。detroit-techno はドロップの頭で主題を休ませるようになり
/// (docs/genres/detroit-techno.md 10 章) トラックの数の差が 1 を切るので、ここでは比べない (要素の数は `minimal_techno_source` で比べる)
#[test]
fn minimal_techno_shape() {
    let mut bad = vec![];
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::MinimalTechno, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(124.0..=130.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        if s != generate(Genre::MinimalTechno, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が違う"));
        }
        let d = minimal(&s);
        if d.voices > 2.1 {
            bad.push(format!("{seed}: {d:?}"));
        }
    }
    let me = minimal_mean(Genre::MinimalTechno, n);
    println!("minimal-techno {me:?} (山と谷の差 {:.2})", me.rise());
    for g in [Genre::PeakTime, Genre::TechHouse] {
        let o = minimal_mean(g, n);
        println!("{} {o:?} (山と谷の差 {:.2})", g.def().id, o.rise());
        if me.drop_tracks >= o.drop_tracks - 1.0
            || me.notes_per_bar >= o.notes_per_bar * 0.8
            || me.voices >= o.voices
            || me.rise() >= o.rise()
        {
            bad.push(format!("{} と分かれない: {me:?} / {o:?}", g.def().id));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標 (docs/genres/minimal-techno.md 10 章。1 曲の値)
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Src {
    /// ドロップの数と、そのうち前半 8 小節に主題 (lead) が小節あたり 0.5 音以下のもの
    pub(crate) drops: f64,
    pub(crate) no_lead: f64,
    /// ドロップの上モノの主役 (ループ `stab_loop`、無ければ主題 `lead`) の音数 / 小節、音程の種類、繰り返しの長さ (小節)
    pub(crate) lead_npb: f64,
    pub(crate) lead_pcs: f64,
    pub(crate) lead_loop: f64,
    /// ドロップで鳴るトラックの数 / 小節、全トラックの発音 / 小節
    pub(crate) tracks: f64,
    pub(crate) hits: f64,
    /// ドロップのベースの音数 / 小節、1 小節の音程の種類、繰り返しの長さ、キックと同じ拍・8 分の裏の割合
    pub(crate) bass_npb: f64,
    pub(crate) bass_pcs_bar: f64,
    pub(crate) bass_loop: f64,
    pub(crate) bass_on_kick: f64,
    pub(crate) bass_off8: f64,
    /// ドロップのハット / クラップ / パーカッション / スタブの発音 / 小節、裏のオープンハットの小節の割合
    pub(crate) hat: f64,
    pub(crate) clap: f64,
    pub(crate) perc: f64,
    pub(crate) stabs: f64,
    pub(crate) ohat: f64,
    /// 最初のドロップまで (小節)、ブレイクの数・小節、最長の山、アウトロ、曲 (秒)、フィルタのオートメーション / 8 小節
    pub(crate) intro: f64,
    pub(crate) breaks: f64,
    pub(crate) break_bars: f64,
    pub(crate) peak_len: f64,
    pub(crate) outro: f64,
    pub(crate) secs: f64,
    pub(crate) filt: f64,
}

/// 16 分の格子で (位置, 高さ) が p 小節ずらして重なる最小の p (1・2・4・8。無ければ区間の長さ。tech_house.rs と同じ)
pub(crate) fn loop_len(ev: &[&stats::Ev], a: f64, bars: u32) -> f64 {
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
    let pcs = |ev: &[&stats::Ev]| {
        ev.iter()
            .map(|v| v.midi.rem_euclid(12))
            .collect::<BTreeSet<_>>()
            .len() as f64
    };
    let lead = stats::expand(s, "lead");
    let hook = stats::expand(s, "stab_loop");
    let bass = stats::expand(s, "bass");
    let kicks = stats::kick_beats(s);
    let on_kick = |b: f64| {
        let i = kicks.partition_point(|&k| k < b - 0.05);
        kicks.get(i).is_some_and(|&k| (k - b).abs() < 0.05)
    };
    let count = |name: &str, a: f64, e: f64| {
        stats::expand(s, name)
            .iter()
            .filter(|v| v.beat >= a - 1e-6 && v.beat < e - 1e-6)
            .count() as f64
    };
    let ohat: BTreeSet<u32> = stats::expand(s, "ohat")
        .iter()
        .filter(|v| (v.beat.rem_euclid(1.0) - 0.5).abs() < 0.1)
        .map(|v| (v.beat / 4.0).floor() as u32 + 1)
        .collect();
    // 小節ごとに鳴っているトラックの数と発音 (同じ拍は 1 発)
    let mut per_bar: Vec<(BTreeSet<&str>, usize)> = vec![Default::default(); s.bars as usize + 2];
    for t in &s.tracks {
        let beats: BTreeSet<i64> = stats::expand_hits(s, &t.name)
            .iter()
            .map(|e| (e.beat * 48.0).round() as i64)
            .collect();
        for b in beats {
            if let Some(x) = per_bar.get_mut((b / 192) as usize + 1) {
                x.0.insert(t.name.as_str());
                x.1 += 1;
            }
        }
    }
    let mut r = Src::default();
    let (mut db, mut with_lead, mut bass_bars, mut bass_n) = (0u32, 0.0, 0.0, 0.0);
    let (mut bk, mut b8) = (0.0, 0.0);
    for x in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let inside = |v: &&stats::Ev| v.beat >= a - 1e-6 && v.beat < e - 1e-6;
        db += x.bars;
        r.drops += 1.0;
        let h8 = a + 4.0 * x.bars.min(8) as f64;
        let theme = lead
            .iter()
            .filter(|v| v.beat >= a - 1e-6 && v.beat < h8 - 1e-6)
            .count();
        r.no_lead += (theme as f64 / x.bars.min(8) as f64 <= 0.5) as u32 as f64;
        let mut ev: Vec<&stats::Ev> = hook.iter().filter(inside).collect();
        if ev.is_empty() {
            ev = lead.iter().filter(inside).collect();
        }
        r.lead_npb += ev.len() as f64;
        if ev.len() as f64 / x.bars as f64 > 0.5 {
            with_lead += 1.0;
            r.lead_pcs += pcs(&ev);
            r.lead_loop += loop_len(&ev, a, x.bars);
        }
        for b in x.at..x.at + x.bars {
            let (set, n) = &per_bar[b as usize];
            r.tracks += set.len() as f64;
            r.hits += *n as f64;
            r.ohat += ohat.contains(&b) as u32 as f64;
            let bb: Vec<&stats::Ev> = bass
                .iter()
                .filter(|v| (v.beat / 4.0).floor() as u32 + 1 == b)
                .collect();
            if !bb.is_empty() {
                bass_bars += 1.0;
                r.bass_pcs_bar += pcs(&bb);
            }
        }
        let bv: Vec<&stats::Ev> = bass.iter().filter(inside).collect();
        r.bass_loop += loop_len(&bv, a, x.bars);
        for v in &bv {
            bass_n += 1.0;
            bk += on_kick(v.beat) as u32 as f64;
            b8 += ((v.beat.rem_euclid(1.0) - 0.5).abs() < 0.1) as u32 as f64;
        }
        r.hat += count("hat", a, e);
        r.clap += count("clap", a, e);
        r.perc += count("perc", a, e) + count("shaker", a, e);
        r.stabs += count("chords", a, e);
    }
    let dbf = db.max(1) as f64;
    for v in [
        &mut r.lead_npb,
        &mut r.tracks,
        &mut r.hits,
        &mut r.ohat,
        &mut r.hat,
        &mut r.clap,
        &mut r.perc,
        &mut r.stabs,
    ] {
        *v /= dbf;
    }
    r.bass_npb = bass_n / dbf;
    r.bass_pcs_bar /= f64::max(bass_bars, 1.0);
    r.bass_loop /= r.drops.max(1.0);
    r.bass_on_kick = bk / f64::max(bass_n, 1.0);
    r.bass_off8 = b8 / f64::max(bass_n, 1.0);
    r.lead_pcs /= f64::max(with_lead, 1.0);
    r.lead_loop /= f64::max(with_lead, 1.0);
    r.intro = s
        .sections
        .iter()
        .find(|x| x.kind == SectionKind::Drop)
        .map_or(0, |x| x.at - 1) as f64;
    let br: Vec<_> = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Break)
        .collect();
    r.breaks = br.len() as f64;
    r.break_bars = br.iter().map(|x| x.bars as f64).sum();
    let mut run = 0;
    for (i, x) in s.sections.iter().enumerate() {
        if x.kind == SectionKind::Drop {
            run = if i > 0 && s.sections[i - 1].kind == SectionKind::Drop {
                run + x.bars
            } else {
                x.bars
            };
            r.peak_len = r.peak_len.max(run as f64);
        }
    }
    r.outro = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Outro)
        .map(|x| x.bars)
        .sum::<u32>() as f64;
    r.secs = s.bars as f64 * 240.0 / s.tempo[0].bpm;
    r.filt = s
        .tracks
        .iter()
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.as_deref() == Some("filter.cutoff"))
        .count() as f64
        / (s.bars as f64 / 8.0);
    r
}

/// 30 曲の平均と旋法の分布
pub(crate) fn src_mean(g: Genre, n: u64) -> (Src, std::collections::BTreeMap<String, u32>) {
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
            (&mut m.lead_npb, x.lead_npb),
            (&mut m.lead_pcs, x.lead_pcs),
            (&mut m.lead_loop, x.lead_loop),
            (&mut m.tracks, x.tracks),
            (&mut m.hits, x.hits),
            (&mut m.bass_npb, x.bass_npb),
            (&mut m.bass_pcs_bar, x.bass_pcs_bar),
            (&mut m.bass_loop, x.bass_loop),
            (&mut m.bass_on_kick, x.bass_on_kick),
            (&mut m.bass_off8, x.bass_off8),
            (&mut m.hat, x.hat),
            (&mut m.clap, x.clap),
            (&mut m.perc, x.perc),
            (&mut m.stabs, x.stabs),
            (&mut m.ohat, x.ohat),
            (&mut m.intro, x.intro),
            (&mut m.breaks, x.breaks),
            (&mut m.break_bars, x.break_bars),
            (&mut m.peak_len, x.peak_len),
            (&mut m.outro, x.outro),
            (&mut m.secs, x.secs),
            (&mut m.filt, x.filt),
        ] {
            *a += b / f;
        }
    }
    (m, scales)
}

/// 本場との照合 (30 曲、同じ seed の tech-house・detroit-techno・deep-house と同じ指標。docs/genres/minimal-techno.md 10 章):
/// ドロップの上モノの主役は主音 (とオクターブ) の 1 小節のループ (tech-house の 2 小節のフックとも分かれる)、ドロップの 4 割以上で
/// 前半 8 小節に主題が無い、要素が少ない、ベースはキックの間、ブレイクはほぼ無い、裏のオープンハット。`--nocapture` で値と旋法を出す
#[test]
fn minimal_techno_source() {
    let n = 30;
    let mut sums = vec![];
    for g in [
        Genre::MinimalTechno,
        Genre::TechHouse,
        Genre::DetroitTechno,
        Genre::DeepHouse,
        // peak-time は外した: ドロップの主役が 1〜2 小節のリフになり、前半に主題の無いドロップがある (docs/genres/peak-time.md)
    ] {
        let (m, scales) = src_mean(g, n);
        println!(
            "{g:?}: 前半に主題の無いドロップ {}/{}、主役 {:.2} 音/小節・音程 {:.1} 種・繰り返し {:.1} 小節、トラック {:.1}・発音 {:.1}/小節、\
             ベース {:.2} 音/小節・1 小節の音程 {:.2}・繰り返し {:.1}・キックと同じ拍 {:.2}・8 分の裏 {:.2}、ハット {:.1}・クラップ {:.2}・\
             パーカッション {:.1}・スタブ {:.2}/小節、裏のオープンハット {:.2}、最初のドロップまで {:.1}・ブレイク {:.1} 個 {:.1} 小節・\
             最長の山 {:.1}・アウトロ {:.1}・曲 {:.0} 秒、フィルタの動き {:.2}/8 小節、旋法 {scales:?}",
            m.no_lead,
            m.drops,
            m.lead_npb,
            m.lead_pcs,
            m.lead_loop,
            m.tracks,
            m.hits,
            m.bass_npb,
            m.bass_pcs_bar,
            m.bass_loop,
            m.bass_on_kick,
            m.bass_off8,
            m.hat,
            m.clap,
            m.perc,
            m.stabs,
            m.ohat,
            m.intro,
            m.breaks,
            m.break_bars,
            m.peak_len,
            m.outro,
            m.secs,
            m.filt,
        );
        sums.push(m);
    }
    let (t, th, others) = (sums[0], sums[1], &sums[2..]);
    let all = |f: &dyn Fn(&Src) -> bool| others.iter().all(f);
    let checks = [
        // ドロップはループで始める: 4 割以上のドロップで前半 8 小節に主題が無い (detroit-techno・deep-house・peak-time も
        // スタブやリフで始めるドロップがあるので、ほかとは比べない: docs/genres/detroit-techno.md 10 章・deep-house.md・peak-time.md)
        ("前半に主題の無いドロップ", t.no_lead / t.drops >= 0.4),
        // ドロップの主役は主音 (とオクターブ) だけ: tech-house のフック (1・5・7・8 度) より少なく、ほかの主題 (5〜7 種) の 1/3 以下
        (
            "ドロップの上モノの主役の音程",
            t.lead_pcs <= 1.5
                && th.lead_pcs > t.lead_pcs
                && all(&|o| o.lead_pcs >= 3.0 * t.lead_pcs),
        ),
        // 1 小節の型の繰り返し: tech-house のフック (2 小節) の半分、ほかの主題 (15〜16 小節) の 1/8 以下
        (
            "ドロップの上モノの主役の繰り返し",
            t.lead_loop <= 1.0
                && th.lead_loop >= 2.0 * t.lead_loop
                && all(&|o| o.lead_loop >= 8.0 * t.lead_loop),
        ),
        // 要素が少ない: ドロップで鳴るトラックの数と発音がどれよりも少ない
        (
            "ドロップの要素の数",
            t.tracks < th.tracks
                && all(&|o| o.tracks > t.tracks)
                && t.hits < th.hits
                && all(&|o| o.hits > t.hits),
        ),
        // ベースはキックの間 (キックと同じ拍は 3 割未満)、1 小節に 1〜2 音程
        ("ベース", t.bass_on_kick < 0.3 && t.bass_pcs_bar <= 1.2),
        // ブレイク (ビートの抜ける谷) はほとんど無い
        ("ブレイク", t.breaks <= 0.3 && t.breaks < th.breaks),
        ("裏のオープンハット", t.ohat >= 0.99),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {t:?} / {th:?} / {others:?}");
    // 拍からずれるループ (ユーザーの回答 3。12 章): 全曲・全ドロップのパーカッションと 1 打おきのシンセのクリックに奇数拍の周期のループがあり、周期は曲で変わる (13 章)
    // (主軸の `stab_loop` が 1 小節のままなのは上の「繰り返し」で見る)
    let mut lens = BTreeSet::new();
    for seed in 1..=n {
        let s = generate(Genre::MinimalTechno, seed, &Options::default());
        let n = odd_loop_beats(&s);
        assert!(!n.is_empty(), "seed {seed}: ドロップに奇数長のループが無い");
        for &(at, b, bars) in &n {
            assert!(
                b % 2 == 1 && b >= 3,
                "seed {seed}: {at} 小節のループの周期 {b} 拍"
            );
            // 7 拍は 8 小節で位相を戻す (ずれを長く。回答 2 通目の 2)、3・5 拍は 4 小節
            assert_eq!(
                bars,
                if b == 7 { 8 } else { 4 },
                "seed {seed}: {at} 小節の {b} 拍のループの長さ"
            );
        }
        lens.extend(n.iter().map(|x| x.1));
    }
    println!("奇数長のループの周期 (拍): {lens:?}");
    assert!(lens.len() >= 2, "周期が曲で変わらない: {lens:?}");
}

/// ドロップごとの、拍からずれるループ (パーカッションの clip `mt_poly…` と、1 打おきに混ぜるシンセのクリックの
/// `chords` の clip `mt_polys…`) の周期 (拍) と clip の長さ (小節)。ドロップの頭から両方が置かれていないドロップがあれば空を返す
fn odd_loop_beats(s: &Score) -> Vec<(u32, u32, u32)> {
    use crate::score::Token;
    let mut out = vec![];
    for x in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
        // 打つ位置 (拍)。パーカッションとシンセを合わせる (パーカッションはスウィングの clip `…_sw` なので 16 分に丸める)
        let (mut on, mut len) = (vec![], 0.0);
        for track in ["perc", "chords"] {
            let Some(p) = s.tracks.iter().find(|t| t.name == track).and_then(|t| {
                t.clips.iter().find(|c| {
                    c.param.is_none() && c.at.bar == x.at && c.clip.starts_with("mt_poly")
                })
            }) else {
                return vec![];
            };
            let mut at = 0.0;
            for tok in &s.clips[&p.clip].notes.as_ref().unwrap().0 {
                match tok {
                    Token::Note { dur, .. } => {
                        on.push((at * 4.0_f64).round() / 4.0);
                        at += dur;
                    }
                    Token::Rest { dur } => at += dur,
                    Token::Bar => {}
                }
            }
            len = at;
        }
        on.sort_by(f64::total_cmp);
        let gap = on.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>();
        if gap.is_empty() || gap.iter().any(|g| (g - gap[0]).abs() > 1e-6) {
            return vec![];
        }
        out.push((x.at, gap[0].round() as u32, (len / 4.0).round() as u32));
    }
    out
}

/// 曲ごとのベース (docs/genres/minimal-techno.md 20 章): 200 曲で定番・四角波の重ね・FMが狙いの割合 ±1 割、候補を替えても
/// ほかのトラックは変わらない。同じフレーズのソロの 120 Hz より下の大きさは定番と ±1 dB で、どれもモノラル
#[test]
fn minimal_techno_bass_mid_varies() {
    use crate::compose::internals::sound::TIMBRE_FORCE;
    use crate::synth::Wave;
    let bass = |s: &Score| s.tracks.iter().position(|t| t.name == "bass").unwrap();
    let mut n = [0f64; 3];
    for seed in 1..=200 {
        let s = generate(Genre::MinimalTechno, seed, &Options::default());
        let Instrument::Synth(x) = &s.tracks[bass(&s)].inst else {
            panic!("ベースがシンセでない")
        };
        let k = match (x.preset, x.osc2) {
            (Some(_), _) => 0,
            (None, Wave::Square) => 1,
            _ => 2,
        };
        n[k] += 1.0 / 200.0;
    }
    println!("定番・四角波の重ね・FM: {n:.2?}");
    for (x, want) in n.iter().zip([0.5, 0.3, 0.2]) {
        assert!((x - want).abs() <= 0.1, "割合 {n:.2?}");
    }
    // どれも、定番に型 (`sound::uppers`) が掛からない曲
    for seed in [4, 6, 8, 10, 13, 17] {
        let forced = [0, 1, 2].map(|k| {
            TIMBRE_FORCE.set(Some(("bass".into(), k)));
            let mut s = generate_draft(Genre::MinimalTechno, seed, &Options::default());
            TIMBRE_FORCE.set(None);
            let &(_, text, follow, oct) = TIMBRE_PARTS.iter().find(|p| p.0 == "bass").unwrap();
            let pcm = solo_pcm(&s, "bass", text, follow, oct).unwrap();
            assert!(
                pcm.chunks(2).all(|f| f[0] == f[1]),
                "seed {seed} 候補 {k}: モノラルでない"
            );
            let mono: Vec<f32> = pcm.chunks(2).map(|f| f[0]).collect();
            s.tracks.remove(bass(&s));
            (s.tracks, rms_db(&lowpass(&mono, 120.0)))
        });
        for (k, x) in forced.iter().enumerate() {
            let d = x.1 - forced[0].1;
            println!("seed {seed} 候補 {k}: 120 Hz より下 {d:+.2} dB");
            assert!(
                x.0 == forced[0].0,
                "seed {seed} 候補 {k}: ほかのトラックが変わる"
            );
            assert!(d.abs() <= 1.0, "seed {seed} 候補 {k}: 低域 {d:+.2} dB");
        }
    }
}
