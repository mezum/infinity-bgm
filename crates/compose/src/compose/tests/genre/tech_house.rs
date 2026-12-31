//! tech-house 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::song::{lowpass, rms_db};
use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use crate::score::{Instrument, Score, SectionKind};

pub(super) const LIMITS: Limits = Limits {
    // 短調・ドリアが 9 割 (ミクソリディア 1 割)。実測 + 0.05 の余裕
    minor_max: 0.95,
    ..Limits::DEFAULT
};

/// 曲の決め手の計測 (ドロップ・ヴァースの小節あたり): (ベースの 16 分の位置ごとの発音数, ベースの発音数,
/// 和音 (chords・pad) の発音数, パーカッション (perc・shaker) の発音数, ハットのスウィング %)
pub(crate) struct Groove {
    pub(crate) bass_pos: [usize; 16],
    pub(crate) bass: f64,
    pub(crate) chords: f64,
    pub(crate) stabs: f64,
    pub(crate) perc: f64,
    pub(crate) swing: Option<f64>,
}

pub(crate) fn groove(s: &Score) -> Groove {
    groove_in(s, &[SectionKind::Drop, SectionKind::Verse])
}

/// [`groove`] を `kinds` のセクションだけで
pub(crate) fn groove_in(s: &Score, kinds: &[SectionKind]) -> Groove {
    let spans: Vec<(f64, f64)> = s
        .sections
        .iter()
        .filter(|x| kinds.contains(&x.kind))
        .map(|x| ((x.at - 1) as f64 * 4.0, (x.at - 1 + x.bars) as f64 * 4.0))
        .collect();
    let bars = spans
        .iter()
        .map(|x| (x.1 - x.0) / 4.0)
        .sum::<f64>()
        .max(1.0);
    let inside = |b: f64| spans.iter().any(|x| (x.0..x.1).contains(&b));
    // 和音は同じ拍の音を 1 発と数える
    let onsets = |tracks: &[&str]| -> Vec<f64> {
        let mut v: Vec<f64> = tracks
            .iter()
            .flat_map(|t| stats::expand(s, t))
            .map(|e| e.beat)
            .filter(|&b| inside(b))
            .collect();
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        v
    };
    let mut bass_pos = [0; 16];
    let bass = onsets(&["bass"]);
    for b in &bass {
        bass_pos[((b.rem_euclid(4.0) * 4.0).round() as usize) % 16] += 1;
    }
    Groove {
        bass_pos,
        bass: bass.len() as f64 / bars,
        chords: onsets(&["chords", "pad", "pad2"]).len() as f64 / bars,
        stabs: onsets(&["chords"]).len() as f64 / bars,
        perc: (onsets(&["perc"]).len() + onsets(&["shaker"]).len()) as f64 / bars,
        swing: swing_of(s, "hat"),
    }
}

/// テックハウスの形と決め手 (20 曲、docs/genres/tech-house.md): 123〜128 BPM、転調しない、セットアップ 8 小節と 8 小節単位の
/// セクション。ドロップ・ヴァースのベースの 8 割以上が 16 分の 1・5・9・12・15 番目、ハットのスウィングが 54〜58 %、キック・
/// クラップはストレート。同じ seed のディープハウスとドロップで比べて、スタブ (chords) の発音数が 0.55 倍以下、和音 (chords・pad・pad2) が 0.7 倍以下、ベースとパーカッションの
/// 発音数が多い (20 曲の平均)
#[test]
fn tech_house_shape() {
    let mut bad = vec![];
    let n = 20;
    let (mut th, mut dh) = ([0.0; 4], [0.0; 4]);
    let mut pos = [0usize; 16];
    for seed in 1..=n {
        let s = generate(Genre::TechHouse, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(123.0..=128.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        let g = groove(&s);
        match g.swing {
            Some(sw) if (54.0..=58.0).contains(&sw) => {}
            sw => bad.push(format!("{seed}: ハットのスウィング {sw:?}")),
        }
        for t in ["kick", "clap"] {
            if swing_of(&s, t).is_some_and(|x| (x - 50.0).abs() > 0.1) {
                bad.push(format!("{seed} {t}: ストレートでない"));
            }
        }
        // deep-house との比べはドロップだけで (構成の雛形の後、ヴァースの小節の割合は表で決まり、tech-house の型 1 にはヴァースが
        // 無い。ドロップとヴァースを合わせた平均では、和音の少ない tech-house のヴァースが減った分を数えてしまう。docs/genres/tech-house.md 12 章)
        let drop = [SectionKind::Drop];
        let gd = groove_in(&s, &drop);
        let d = groove_in(
            &generate(Genre::DeepHouse, seed, &Options::default()),
            &drop,
        );
        for (acc, x) in [(&mut th, &gd), (&mut dh, &d)] {
            acc[0] += x.bass / n as f64;
            acc[1] += x.chords / n as f64;
            acc[2] += x.perc / n as f64;
            acc[3] += x.stabs / n as f64;
        }
        for (a, b) in pos.iter_mut().zip(g.bass_pos) {
            *a += b;
        }
    }
    let total = pos.iter().sum::<usize>().max(1);
    let main = [0, 4, 8, 11, 14].iter().map(|&i| pos[i]).sum::<usize>();
    println!(
        "ベースの 16 分の位置 (%): {:?}",
        pos.map(|x| (x * 100 + total / 2) / total)
    );
    println!(
        "小節あたり (tech-house / deep-house): ベース {:.2} / {:.2}、和音 {:.2} / {:.2} (うちスタブ {:.2} / {:.2})、パーカッション {:.2} / {:.2}",
        th[0], dh[0], th[1], dh[1], th[3], dh[3], th[2], dh[2]
    );
    if main * 10 < total * 8 {
        bad.push(format!("1・5・9・12・15 の割合 {main} / {total}"));
    }
    if th[3] > dh[3] * 0.55 || th[1] > dh[1] * 0.7 || th[0] <= dh[0] || th[2] <= dh[2] {
        bad.push(format!("deep-house との差 {th:?} / {dh:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標 (docs/genres/tech-house.md 10 章。1 曲の値)
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Src {
    /// ドロップの数と、そのうち前半 8 小節に主題 (lead) が小節あたり 0.5 音以下のもの
    pub(super) drops: f64,
    pub(super) no_lead: f64,
    /// 主題を頭から外すドロップの行の数: 雛形の行 (同じ呼び名 `label` の続くドロップ。32 小節の行は 16 + 16) のうち、最後の行でも、
    /// すぐ後にドロップの行が続く行でもないもの (ジャンルのフックの `form::bare_rows` と同じ数え方。呼び名の無い曲はセクションごと)
    pub(super) heads: f64,
    /// ドロップの上モノの主役 (フック `stab_loop`、無ければ主題 `lead`) の音数 / 小節、音程の種類 (ピッチクラス)、
    /// 繰り返しの長さ (小節)
    pub(super) lead_npb: f64,
    pub(super) lead_pcs: f64,
    pub(super) lead_loop: f64,
    /// ドロップの上モノの層 (lead・lead2・keys・vox・arp・stab_loop・chords・pad・pad2) の 1 小節あたりの数
    pub(super) layers: f64,
    /// ドロップの上モノ (旋律系: lead・lead2・keys・vox・arp・stab_loop) の鳴る小節の割合
    pub(super) mel_bars: f64,
    /// ドロップのベースの音数 / 小節、1 小節の中の音程の種類 (ピッチクラス)、ドロップの中の音程の種類、繰り返しの長さ (小節)
    pub(super) bass_npb: f64,
    pub(super) bass_pcs_bar: f64,
    pub(super) bass_pcs: f64,
    pub(super) bass_loop: f64,
    /// ドロップのベースの発音のうちキックと同じ拍の割合 / 8 分の裏の割合
    pub(super) bass_on_kick: f64,
    pub(super) bass_off8: f64,
    /// ドロップのパーカッション (perc・shaker) の発音 / 小節、裏のオープンハットの小節の割合
    pub(super) perc: f64,
    pub(super) ohat: f64,
    /// ドロップでライドの鳴る小節の割合
    pub(super) ride: f64,
    /// ドロップのスタブ (chords) の発音 / 小節
    pub(super) stabs: f64,
    /// 最初のドロップまでの小節 (セットアップを含む)、アウトロの小節、ドロップの平均の長さ、ブレイクの数、曲の長さ (秒)
    pub(super) intro: f64,
    pub(super) outro: f64,
    pub(super) drop_len: f64,
    /// 続けて鳴るドロップ (ダブルドロップは 1 つ) の最長の長さ (小節)
    pub(super) peak_len: f64,
    pub(super) breaks: f64,
    pub(super) secs: f64,
}

/// 16 分の格子で (位置, 高さ) が p 小節ずらして重なる最小の p (1・2・4・8。無ければ区間の長さ)
pub(super) fn loop_len(ev: &[&stats::Ev], a: f64, bars: u32) -> f64 {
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

/// 主題を頭から外すドロップの行の数 ([`Src::heads`])
pub(super) fn bare_heads(s: &Score) -> f64 {
    let mut rows: Vec<(u32, u32, &str)> = vec![];
    for x in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
        match rows.last_mut() {
            Some(w) if w.1 == x.at && !x.label.is_empty() && w.2 == x.label => w.1 += x.bars,
            _ => rows.push((x.at, x.at + x.bars, &x.label)),
        }
    }
    rows.windows(2).filter(|w| w[0].1 != w[1].0).count() as f64
}

pub(super) fn src_metrics(s: &Score) -> Src {
    use std::collections::BTreeSet;
    let bars_of = |name: &str| -> BTreeSet<u32> {
        stats::expand(s, name)
            .iter()
            .map(|v| (v.beat / 4.0).floor() as u32 + 1)
            .collect()
    };
    let upper = [
        "lead",
        "lead2",
        "keys",
        "vox",
        "arp",
        "stab_loop",
        "chords",
        "pad",
        "pad2",
    ];
    let up_bars: Vec<BTreeSet<u32>> = upper.iter().map(|n| bars_of(n)).collect();
    let mel: BTreeSet<u32> = up_bars[..6].iter().flatten().copied().collect();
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
            .filter(|v| v.beat >= a && v.beat < e)
            .count()
    };
    let ohat: BTreeSet<u32> = stats::expand(s, "ohat")
        .iter()
        .filter(|v| (v.beat.rem_euclid(1.0) - 0.5).abs() < 0.1)
        .map(|v| (v.beat / 4.0).floor() as u32 + 1)
        .collect();
    let ride = bars_of("ride");
    let mut r = Src {
        heads: bare_heads(s),
        ..Default::default()
    };
    let (mut db, mut nd, mut with_lead, mut bass_bars) = (0u32, 0.0, 0.0, 0.0);
    let (mut bass_n, mut bk, mut b8) = (0.0, 0.0, 0.0);
    for x in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let range = x.at..x.at + x.bars;
        nd += 1.0;
        db += x.bars;
        let inside = |v: &&stats::Ev| v.beat >= a - 1e-6 && v.beat < e - 1e-6;
        let h8 = a + 4.0 * x.bars.min(8) as f64;
        let theme = lead
            .iter()
            .filter(|v| v.beat >= a - 1e-6 && v.beat < h8 - 1e-6)
            .count();
        r.drops += 1.0;
        r.no_lead += (theme as f64 / x.bars.min(8) as f64 <= 0.5) as u32 as f64;
        let mut ev: Vec<&stats::Ev> = hook.iter().filter(inside).collect();
        if ev.is_empty() {
            ev = lead.iter().filter(inside).collect();
        }
        r.lead_npb += ev.len() as f64;
        if ev.len() as f64 / x.bars as f64 > 0.5 {
            with_lead += 1.0;
            r.lead_pcs += ev
                .iter()
                .map(|v| v.midi.rem_euclid(12))
                .collect::<BTreeSet<_>>()
                .len() as f64;
            r.lead_loop += loop_len(&ev, a, x.bars);
        }
        for b in range.clone() {
            r.layers += up_bars.iter().filter(|s| s.contains(&b)).count() as f64;
            r.mel_bars += mel.contains(&b) as u32 as f64;
            r.ohat += ohat.contains(&b) as u32 as f64;
            r.ride += ride.contains(&b) as u32 as f64;
            let bb: Vec<&stats::Ev> = bass
                .iter()
                .filter(|v| (v.beat / 4.0).floor() as u32 + 1 == b)
                .collect();
            if !bb.is_empty() {
                bass_bars += 1.0;
                r.bass_pcs_bar += bb
                    .iter()
                    .map(|v| v.midi.rem_euclid(12))
                    .collect::<BTreeSet<_>>()
                    .len() as f64;
            }
        }
        let bv: Vec<&stats::Ev> = bass.iter().filter(inside).collect();
        r.bass_pcs += bv
            .iter()
            .map(|v| v.midi.rem_euclid(12))
            .collect::<BTreeSet<_>>()
            .len() as f64;
        r.bass_loop += loop_len(&bv, a, x.bars);
        for v in &bv {
            bass_n += 1.0;
            bk += on_kick(v.beat) as u32 as f64;
            b8 += ((v.beat.rem_euclid(1.0) - 0.5).abs() < 0.1) as u32 as f64;
        }
        r.perc += (count("perc", a, e) + count("shaker", a, e)) as f64;
        r.stabs += count("chords", a, e) as f64;
        r.drop_len += x.bars as f64;
    }
    let dbf = (db.max(1)) as f64;
    for v in [
        &mut r.lead_npb,
        &mut r.layers,
        &mut r.mel_bars,
        &mut r.ohat,
        &mut r.ride,
        &mut r.perc,
        &mut r.stabs,
    ] {
        *v /= dbf;
    }
    r.bass_npb = bass_n / dbf;
    r.bass_pcs_bar /= f64::max(bass_bars, 1.0);
    r.bass_pcs /= f64::max(nd, 1.0);
    r.bass_loop /= f64::max(nd, 1.0);
    r.bass_on_kick = bk / f64::max(bass_n, 1.0);
    r.bass_off8 = b8 / f64::max(bass_n, 1.0);
    r.lead_pcs /= f64::max(with_lead, 1.0);
    r.lead_loop /= f64::max(with_lead, 1.0);
    r.drop_len /= f64::max(nd, 1.0);
    r.intro = s
        .sections
        .iter()
        .find(|x| x.kind == SectionKind::Drop)
        .map_or(0, |x| x.at - 1) as f64;
    r.outro = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Outro)
        .map(|x| x.bars)
        .sum::<u32>() as f64;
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
    r.breaks = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Break)
        .count() as f64;
    r.secs = s.bars as f64 * 240.0 / s.tempo[0].bpm;
    r
}

/// 本場との照合 (30 曲、同じ seed の deep-house・future-house と同じ指標。minimal-techno は照合でドロップの主役がループになったので比べない。docs/genres/tech-house.md 10 章):
/// ドロップの上モノの主役は 2 小節の短いフックの繰り返し (音程 3 種以下・音数 3 / 小節以下)、ドロップの 4 割以上で前半 8 小節に主題が無い、
/// ベースは 1 小節に 1〜2 音、パーカッションが多くスタブが少ない、裏のオープンハットとライド、
/// 最初のドロップまで 24 小節以上、最長の山 (ダブルドロップ) が 24 小節以上でほかより長い。`--nocapture` で値と旋法を出す
/// 構成の雛形が 32 小節のドロップを宣言しているか
fn drop32(g: Genre) -> bool {
    g.def().form_templates.iter().any(|t| {
        t.secs
            .iter()
            .any(|r| r.part == Part::Drop && r.bars.iter().any(|b| b.0 == 32))
    })
}

#[test]
fn tech_house_source() {
    let n = 30;
    let mut sums = vec![];
    for g in [Genre::TechHouse, Genre::DeepHouse, Genre::FutureHouse] {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        let f = n as f64;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            m.drops += x.drops;
            m.no_lead += x.no_lead;
            m.heads += x.heads;
            for (a, b) in [
                (&mut m.lead_npb, x.lead_npb),
                (&mut m.lead_pcs, x.lead_pcs),
                (&mut m.lead_loop, x.lead_loop),
                (&mut m.layers, x.layers),
                (&mut m.mel_bars, x.mel_bars),
                (&mut m.bass_npb, x.bass_npb),
                (&mut m.bass_pcs_bar, x.bass_pcs_bar),
                (&mut m.bass_pcs, x.bass_pcs),
                (&mut m.bass_loop, x.bass_loop),
                (&mut m.bass_on_kick, x.bass_on_kick),
                (&mut m.bass_off8, x.bass_off8),
                (&mut m.perc, x.perc),
                (&mut m.ohat, x.ohat),
                (&mut m.ride, x.ride),
                (&mut m.stabs, x.stabs),
                (&mut m.intro, x.intro),
                (&mut m.outro, x.outro),
                (&mut m.drop_len, x.drop_len),
                (&mut m.peak_len, x.peak_len),
                (&mut m.breaks, x.breaks),
                (&mut m.secs, x.secs),
            ] {
                *a += b / f;
            }
        }
        println!(
            "{g:?}: 前半に主題の無いドロップ {}/{}、ドロップの上モノの主役 {:.2} 音/小節・音程 {:.1} 種・繰り返し {:.1} 小節、上モノの層 {:.2}・旋律の鳴る小節 {:.2}、\
             ベース {:.2} 音/小節・1 小節の音程 {:.2} 種・ドロップの音程 {:.1} 種・繰り返し {:.1} 小節・キックと同じ拍 {:.2}・8 分の裏 {:.2}、\
             パーカッション {:.1}/小節、裏のオープンハット {:.2}、ライド {:.2}、スタブ {:.2}/小節、最初のドロップまで {:.1} 小節・アウトロ {:.1}・\
             ドロップの長さ {:.1}・最長の山 {:.1}・ブレイク {:.1} 個・曲 {:.0} 秒、旋法 {scales:?}",
            m.no_lead,
            m.drops,
            m.lead_npb,
            m.lead_pcs,
            m.lead_loop,
            m.layers,
            m.mel_bars,
            m.bass_npb,
            m.bass_pcs_bar,
            m.bass_pcs,
            m.bass_loop,
            m.bass_on_kick,
            m.bass_off8,
            m.perc,
            m.ohat,
            m.ride,
            m.stabs,
            m.intro,
            m.outro,
            m.drop_len,
            m.peak_len,
            m.breaks,
            m.secs,
        );
        sums.push(m);
    }
    let (t, others) = (sums[0], &sums[1..]);
    let all = |f: &dyn Fn(&Src) -> bool| others.iter().all(f);
    let checks = [
        // ドロップはフックで始める: 4 割以上のドロップで前半 8 小節に主題が無い (future-house は主題が全部のドロップの頭から。deep-house は
        // スタブで始めるドロップがあるので、これと下の音数は比べない: docs/genres/deep-house.md)
        // (構成の雛形の後: 割合はドロップの行の数と長さで決まるので、宣言どおりに数えた「頭から外す行」の 9 割以上で見る。
        // docs/genres/tech-house.md 12 章)
        (
            "前半に主題の無いドロップ",
            t.heads > 0.0
                && t.no_lead >= 0.9 * t.heads
                && others[1].no_lead / others[1].drops < 0.2,
        ),
        // ドロップの主役は主音・5 度・7 度・オクターブの短いフック (ほかは 16 小節の主題で 5〜7 種)
        (
            "ドロップの上モノの主役の音程",
            t.lead_pcs <= 3.0 && all(&|o| o.lead_pcs >= 2.0 * t.lead_pcs),
        ),
        // 2 小節の型の繰り返し (ほかは繰り返しが見つからず 15〜16 小節)
        (
            "ドロップの上モノの主役の繰り返し",
            t.lead_loop <= 2.0 && all(&|o| o.lead_loop >= 4.0 * t.lead_loop),
        ),
        // フックは短い (future-house の主題より音が少ない)
        (
            "ドロップの上モノの主役の音数",
            t.lead_npb <= 3.0 && others[1].lead_npb > t.lead_npb,
        ),
        // ベースは 1 小節に 1〜2 音 (ほぼ根音とオクターブだけ)
        ("ベースの 1 小節の音程", t.bass_pcs_bar <= 1.2),
        // パーカッションが多く、和音のスタブが少ない (deep-house・minimal-techno と比べて)
        (
            "パーカッション",
            t.perc > others[0].perc && t.perc > 2.0 * others[1].perc,
        ),
        ("スタブ", t.stabs < 0.6 * others[0].stabs),
        ("裏のオープンハット", t.ohat >= 0.99),
        // 拍の頭のライド (ドロップの全小節)
        ("ライド", t.ride >= 0.99),
        // DJ 向けの長いイントロ (最初のドロップまで 24 小節以上) と、最後の山 (ダブルドロップ) が長い
        ("イントロ", t.intro >= 24.0),
        // 構成の雛形で 32 小節のドロップを宣言したジャンル (future-house。docs/form_per_genre.md 11 章) とは比べない
        (
            "最長の山",
            t.peak_len >= 24.0
                && others
                    .iter()
                    .zip([Genre::DeepHouse, Genre::FutureHouse])
                    .all(|(o, g)| o.peak_len < t.peak_len || drop32(g)),
        ),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {t:?} / {others:?}");
}

/// 曲ごとのベース (docs/genres/tech-house.md 17 章): 200 曲で定番・四角波・四角波の重ねが狙いの割合 ±1 割、候補を替えても
/// ほかのトラックは変わらない。同じフレーズのソロの 120 Hz より下の大きさは定番と ±1 dB で、どれもモノラル
#[test]
fn tech_house_bass_mid_varies() {
    use crate::compose::internals::sound::TIMBRE_FORCE;
    use crate::synth::Wave;
    let bass = |s: &Score| s.tracks.iter().position(|t| t.name == "bass").unwrap();
    let mut n = [0f64; 3];
    for seed in 1..=200 {
        let s = generate(Genre::TechHouse, seed, &Options::default());
        let Instrument::Synth(x) = &s.tracks[bass(&s)].inst else {
            panic!("ベースがシンセでない")
        };
        let k = match (x.preset, x.osc) {
            (Some(_), _) => 0,
            (None, Wave::Pulse) => 1,
            _ => 2,
        };
        n[k] += 1.0 / 200.0;
    }
    println!("定番・四角波・四角波の重ね: {n:.2?}");
    for (x, want) in n.iter().zip([0.5, 0.3, 0.2]) {
        assert!((x - want).abs() <= 0.1, "割合 {n:.2?}");
    }
    for seed in 1..=12 {
        let forced = [0, 1, 2].map(|k| {
            TIMBRE_FORCE.set(Some(("bass".into(), k)));
            let mut s = generate_draft(Genre::TechHouse, seed, &Options::default());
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
