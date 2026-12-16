//! proghouse 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // プログレッシブハウスは短調・ドリアが 6.5 割 (docs/genres.md「プログレッシブハウス」)
    minor_max: 0.75,
    ..Limits::DEFAULT
};

/// プログレッシブハウスの形 (20 曲、docs/genres.md「プログレッシブハウス」): 122〜128 BPM、曲の長さ 2:00〜5:00、
/// セットアップ 8 小節と 8 小節単位のセクション、フェイクドロップ無し、セットアップ + イントロが 16 小節以上の曲が半分以上。
/// プラックのコード (chords) のカットオフのスイープが、ヴァース → ビルド → ドロップと前の終点から続けて開く
/// (間は 1 小節まで)。続けて開く区間が全曲で 24 小節以上、半分以上の曲で 32 小節以上。最後のドロップにリード・
/// コード・アルペジオ・パッドが揃う
#[test]
fn proghouse_shape() {
    let mut bad = vec![];
    let (mut long_intro, mut long_open) = (0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::ProgHouse, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(122.0..=128.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        if s.sections.iter().any(|x| x.name.contains("fake")) {
            bad.push(format!("{seed}: フェイクドロップ"));
        }
        long_intro += (s.sections[1].kind == crate::score::SectionKind::Intro
            && s.sections[1].bars >= 8) as u64;
        // (開始小節, 小節数, 始点, 終点) のスイープを小節順に並べ、前の終点から 1 小節以内に続くものを繋ぐ
        let mut sw: Vec<(u32, u32, f32, f32)> = s
            .tracks
            .iter()
            .filter(|t| t.name == "chords")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.as_deref() == Some("filter.cutoff"))
            .filter_map(|c| {
                let v: Vec<&str> = c.clip.strip_prefix("sweep_")?.split('_').collect();
                Some((
                    c.at.bar,
                    v[2].parse().ok()?,
                    v[0].parse().ok()?,
                    v[1].parse().ok()?,
                ))
            })
            .collect();
        sw.sort_by_key(|x| x.0);
        let (mut best, mut run) = (0, None::<(u32, u32, f32)>);
        for &(at, bars, from, to) in &sw {
            run = match run {
                Some((st, end, last)) if at <= end + 1 && from == last => Some((st, at + bars, to)),
                _ => Some((at, at + bars, to)),
            };
            let (st, end, _) = run.unwrap();
            best = best.max(end - st);
        }
        println!("seed {seed}: 続けて開く {best} 小節 {sw:?}");
        if best < 24 {
            bad.push(format!("{seed}: 続けて開く区間 {best} 小節"));
        }
        long_open += (best >= 32) as u64;
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == crate::score::SectionKind::Drop)
            .unwrap();
        for t in ["lead", "chords", "arp", "pad"] {
            let lo = (last.at - 1) as f64 * 4.0;
            let hi = lo + last.bars as f64 * 4.0;
            if !stats::expand(&s, t)
                .iter()
                .any(|e| (lo..hi).contains(&e.beat))
            {
                bad.push(format!("{seed}: 最後のドロップに {t} が無い"));
            }
        }
    }
    println!("長いイントロ {long_intro} / {n}、32 小節以上開く {long_open} / {n}");
    if long_intro * 2 < n || long_open * 2 < n {
        bad.push(format!(
            "長いイントロ {long_intro}、32 小節以上開く {long_open}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の 1 曲の値 (docs/genres/prog-house.md): (ブレイクの数, うちキックの無いブレイク, ドロップの小節,
/// うちアルペジオ・主題 (lead)・プラックのコード (chords) の鳴る小節)
fn prog_parts(s: &crate::score::Score) -> [f64; 6] {
    use crate::score::SectionKind as K;
    use std::collections::BTreeSet;
    let bars = |t: &str| -> BTreeSet<u32> {
        stats::expand(s, t)
            .iter()
            .map(|v| (v.beat / 4.0).floor() as u32 + 1)
            .collect()
    };
    let (kick, arp, lead, chords) = (bars("kick"), bars("arp"), bars("lead"), bars("chords"));
    let mut r = [0.0; 6];
    for x in &s.sections {
        let range = x.at..x.at + x.bars;
        match x.kind {
            K::Break => {
                r[0] += 1.0;
                r[1] += range.clone().all(|b| !kick.contains(&b)) as u32 as f64;
            }
            K::Drop if !x.name.contains("fake") => {
                for b in range {
                    r[2] += 1.0;
                    r[3] += arp.contains(&b) as u32 as f64;
                    r[4] += lead.contains(&b) as u32 as f64;
                    r[5] += chords.contains(&b) as u32 as f64;
                }
            }
            _ => {}
        }
    }
    r
}

/// 本場との照合 (30 曲、同じ seed の electro-house・future-house・tech-house と同じ指標。docs/genres/prog-house.md 10 章):
/// ドロップは頭から主題 (lead) が鳴り (前半 8 小節に主題の無いドロップが 1 割未満)、16 分のアルペジオとプラックのコードを重ねる
/// (ドロップの 8 割以上の小節にアルペジオ、全小節にプラック。ほかの 3 つはアルペジオ無し)。上モノの層はほかより多い (積み上げ)。
/// ブレイクはキック抜き、裏のオープンハット、最初のドロップまで 24 小節以上。主題の頭 8 小節のジグザグ (`+-+-+-+`・`-+-+-+-`) は
/// 15 % 以下。`--nocapture` で値と旋法を出す
#[test]
fn proghouse_source() {
    use super::tech_house::src_metrics;
    use crate::compose::tests::bar_head;
    let n = 30;
    // (前半に主題の無いドロップの割合, 上モノの層, 裏のオープンハット, 最初のドロップまで, キックの無いブレイクの割合,
    // ドロップのアルペジオ・主題・プラックの小節の割合, ジグザグ)
    let mut rows: Vec<[f64; 9]> = vec![];
    for g in [
        Genre::ProgHouse,
        Genre::ElectroHouse,
        Genre::FutureHouse,
        Genre::TechHouse,
    ] {
        let mut scales = std::collections::BTreeMap::new();
        let mut v = [0.0; 16];
        let mut p = [0.0; 6];
        let mut ths = vec![];
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            for (a, b) in v.iter_mut().zip([
                x.no_lead / x.drops.max(1.0),
                x.lead_npb,
                x.lead_pcs,
                x.lead_loop,
                x.layers,
                x.bass_npb,
                x.bass_pcs_bar,
                x.bass_on_kick,
                x.bass_off8,
                x.perc,
                x.ohat,
                x.intro,
                x.drop_len,
                x.peak_len,
                x.breaks,
                x.secs,
            ]) {
                *a += b / n as f64;
            }
            for (a, b) in p.iter_mut().zip(prog_parts(&s)) {
                *a += b;
            }
            ths.extend(bar_head::themes(g, seed).0);
        }
        let m = bar_head::metric(&ths.iter().collect::<Vec<_>>());
        println!(
            "{g:?}: 前半に主題の無いドロップ {:.2}、主役 {:.2} 音/小節・音程 {:.1}・繰り返し {:.1} 小節、層 {:.2}、\
             ベース {:.2} 音/小節・1 小節の音程 {:.2}・キックと同じ拍 {:.2}・8 分の裏 {:.2}、パーカッション {:.1}、裏のオープンハット {:.2}、\
             最初のドロップまで {:.1}・ドロップ {:.1}・最長の山 {:.1}・ブレイク {:.1}・曲 {:.0} 秒、\
             キックの無いブレイク {}/{}、ドロップのアルペジオ {:.2}・主題 {:.2}・プラック {:.2}、ジグザグ {:.1} %・頭 4 小節の一致 {:.1} %、旋法 {scales:?}",
            v[0],
            v[1],
            v[2],
            v[3],
            v[4],
            v[5],
            v[6],
            v[7],
            v[8],
            v[9],
            v[10],
            v[11],
            v[12],
            v[13],
            v[14],
            v[15],
            p[1],
            p[0],
            p[3] / p[2],
            p[4] / p[2],
            p[5] / p[2],
            m.zig8 * 100.0,
            m.dir4 * 100.0,
        );
        rows.push([
            v[0],
            v[4],
            v[10],
            v[11],
            p[1] / p[0].max(1.0),
            p[3] / p[2],
            p[4] / p[2],
            p[5] / p[2],
            m.zig8,
        ]);
    }
    let (t, others) = (rows[0], &rows[1..]);
    let checks = [
        ("前半に主題の無いドロップ", t[0] < 0.1),
        ("上モノの層", others.iter().all(|o| o[1] < t[1])),
        ("裏のオープンハット", t[2] >= 0.99),
        ("最初のドロップまで", t[3] >= 24.0),
        ("キックの無いブレイク", t[4] >= 0.99),
        (
            "ドロップのアルペジオ",
            t[5] >= 0.8 && others.iter().all(|o| o[5] < 0.1),
        ),
        ("ドロップの主題", t[6] >= 0.95),
        ("ドロップのプラック", t[7] >= 0.99),
        ("ジグザグ", t[8] <= 0.15),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {rows:?}");
}
