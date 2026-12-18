//! proghouse 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // プログレッシブハウスは短調・ドリアが 5 割 (長調 5・短調 4・ドリア 1。docs/genres/prog-house.md 11 章。200 曲で 0.49)
    minor_max: 0.6,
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
/// 17 % 以下。`--nocapture` で値と旋法を出す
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
        // 17 %: 最後の山の前のブレイクを増やして (11 章) 30 曲の主題が入れ替わり、13.3 → 16.7 % (1 曲分)。150 曲では
        // 19.3 → 16.0 % で増えていない (30 曲は 1 曲で 3.3 % 動く)
        ("ジグザグ", t[8] <= 0.17),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {rows:?}");
}

/// 1 曲の最後の山の前の谷 (最後のドロップの塊の前のビルドの、さらに前のセクション) が、キック抜きのブレイクなら (頭の小節, 小節数)
fn peak_break(s: &crate::score::Score) -> Option<(u32, u32)> {
    use crate::score::SectionKind as K;
    let secs = &s.sections;
    let mut i = secs.iter().rposition(|x| x.kind == K::Drop)?;
    while i > 0 && secs[i - 1].kind == K::Drop {
        i -= 1;
    }
    while i > 0 && secs[i - 1].kind == K::Build {
        i -= 1;
    }
    let v = secs.get(i.checked_sub(1)?)?;
    // 無音のゴーストキック (kick_sc) は数えない
    let (a, e) = ((v.at - 1) as f64 * 4.0, (v.at + v.bars - 1) as f64 * 4.0);
    let kick = stats::expand(s, "kick");
    (v.kind == K::Break && !kick.iter().any(|k| k.beat >= a && k.beat < e))
        .then_some((v.at, v.bars))
}

/// ブレイク明けのビルドのキックの型
enum BuildKick {
    None,
    Late,
    Other(String),
}

/// 1 曲の最後の山の前の、ブレイク明けのビルドのキックの型: 鳴らない (`None`)、後半から鳴り最後の 2 拍に無い (`Late`)、それ以外
fn build_kick(s: &crate::score::Score) -> Option<BuildKick> {
    use crate::score::SectionKind as K;
    let i = s
        .sections
        .windows(2)
        .rposition(|w| w[0].kind == K::Break && w[1].kind == K::Build)?;
    let x = &s.sections[i + 1];
    let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
    let half = a + (x.bars / 2) as f64 * 4.0;
    let k: Vec<f64> = stats::expand(s, "kick")
        .iter()
        .map(|v| v.beat)
        .filter(|&t| t >= a && t < e)
        .collect();
    Some(if k.is_empty() {
        BuildKick::None
    } else if k.iter().all(|&t| t >= half && t < e - 2.0) && k.iter().any(|&t| t < half + 4.0) {
        BuildKick::Late
    } else {
        BuildKick::Other(format!("{k:?}"))
    })
}

/// ドロップの中で、次の小節で和音の根音が変わる小節の数と、そのうち小節の最後のベースの音が、その小節の最低音より 5 度以上
/// 上 (5 度・オクターブへ跳ねる) の数
fn bass_jumps(s: &crate::score::Score) -> (u32, u32) {
    use crate::score::SectionKind as K;
    let line = stats::bass_line(s);
    // 小節ごとの (最初の根音, 最後の根音) の音の種類
    let mut roots = std::collections::BTreeMap::<u32, (i32, i32)>::new();
    for b in &line {
        let e = roots
            .entry(b.bar)
            .or_insert((b.midi.rem_euclid(12), b.midi.rem_euclid(12)));
        e.1 = b.midi.rem_euclid(12);
    }
    let bass = stats::expand(s, "bass");
    let (mut n, mut j) = (0, 0);
    for x in s
        .sections
        .iter()
        .filter(|x| x.kind == K::Drop && !x.name.contains("fake"))
    {
        for bar in x.at..x.at + x.bars - 1 {
            let (Some(c), Some(d)) = (roots.get(&bar), roots.get(&(bar + 1))) else {
                continue;
            };
            if c.1 == d.0 {
                continue;
            }
            let lo = (bar - 1) as f64 * 4.0;
            let v: Vec<&stats::Ev> = bass
                .iter()
                .filter(|v| v.beat >= lo && v.beat < lo + 4.0)
                .collect();
            let (Some(last), Some(min)) = (v.last(), v.iter().map(|v| v.midi).min()) else {
                continue;
            };
            n += 1;
            j += (last.midi - min >= 7) as u32;
        }
    }
    (n, j)
}

/// ユーザーの回答 4 通目 (docs/genres/prog-house.md 11 章) の数え (30 曲): 最後の山の前にキック抜きのブレイク (長さは構成の雛形の
/// 表。14 章で回答 4・7 通目の長さを上書き)、曲は 2:00〜5:00、旋法は長調 5・短調 4・ドリア 1 に近い、ドロップで和音が変わる直前の小節の最後の
/// ベースが 5 度・オクターブへ跳ねる割合。`--nocapture` で値を出す
#[test]
fn proghouse_answers() {
    use std::collections::BTreeMap;
    let n = 30u32;
    let (mut lens, mut scales) = (BTreeMap::<u32, u32>::new(), BTreeMap::<String, u32>::new());
    let (mut with, mut ch, mut jumps, mut secs) = (0, 0, 0, vec![]);
    let (mut theme, mut pluck) = (0, 0);
    let (mut valleys, mut kickless, mut mids) = (0, 0, 0);
    let (mut kick_none, mut kick_late, mut kick_bad) = (0, 0, vec![]);
    let mut downlifts = 0;
    let (mut swells, mut mid_builds) = (vec![], 0);
    for seed in 1..=n as u64 {
        let s = generate(Genre::ProgHouse, seed, &Options::default());
        *scales.entry(format!("{:?}", s.key[0].scale)).or_default() += 1;
        if let Some((at, b)) = peak_break(&s) {
            with += 1;
            *lens.entry(b).or_default() += 1;
            // ブレイクで主題 (鍵盤か主旋律) とプラックのコードが鳴る
            let (a, e) = ((at - 1) as f64 * 4.0, (at + b - 1) as f64 * 4.0);
            let has = |t: &str| {
                stats::expand(&s, t)
                    .iter()
                    .any(|v| v.beat >= a && v.beat < e)
            };
            // 主旋律を抜く行 (型 2 のミニ・ブレイク) は主題を見ない
            let p = plan_for(Genre::ProgHouse.def(), seed, &Options::default());
            let i = p.secs.iter().position(|x| x.at == at).unwrap();
            theme += (has("keys")
                || has("lead")
                || super::super::common::tpl_cuts(&p, i, form::Role::Lead))
                as u32;
            pluck += has("chords") as u32;
        }
        // ドロップとドロップの間の谷 (回答 6 通目の 3): 最初のドロップから最後のドロップの塊までのドロップ以外のセクションに
        // ブレイク (キック抜き) が 1 つはあり、ヴァース (キックあり) は無い
        {
            use crate::score::SectionKind as K;
            let d: Vec<usize> = (0..s.sections.len())
                .filter(|&i| s.sections[i].kind == K::Drop)
                .collect();
            let kick = stats::expand(&s, "kick");
            let gaps: Vec<_> = d.windows(2).filter(|w| w[1] > w[0] + 1).collect();
            // 途中の谷 = 最後の山の前のもの以外 (山 3 つの曲)
            mids += gaps.len().saturating_sub(1) as u32;
            for w in gaps {
                valleys += 1;
                let mid = &s.sections[w[0] + 1..w[1]];
                let brk = mid.iter().any(|x| {
                    let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
                    x.kind == K::Break && !kick.iter().any(|k| k.beat >= a && k.beat < e)
                });
                kickless += (brk && !mid.iter().any(|x| x.kind == K::Verse)) as u32;
            }
            // 途中の谷 (最後の山の前以外) はビルド無しで次のドロップへ (回答 7 通目の 3)
            // 最後のドロップの塊の頭
            let last = d
                .iter()
                .rfind(|&&i| i == 0 || s.sections[i - 1].kind != K::Drop)
                .copied()
                .unwrap_or(0);
            for w in d.windows(2).filter(|w| w[1] > w[0] + 1 && w[1] < last) {
                mid_builds += s.sections[w[0] + 1..w[1]]
                    .iter()
                    .filter(|x| x.kind == K::Build)
                    .count() as u32;
            }
        }
        // ブレイク → ビルドの境目に吸い込み (リバースのキック・クラップ・シンバル) を置かない (回答 7 通目の 2。転調する境目は除く)
        {
            use crate::score::SectionKind as K;
            for w in s.sections.windows(2) {
                if w[0].kind != K::Break
                    || w[1].kind != K::Build
                    || s.key.iter().skip(1).any(|k| k.at.bar == w[1].at)
                {
                    continue;
                }
                let head = (w[1].at - 1) as f64 * 4.0;
                for t in ["rev_kick", "rev_clap", "rev_crash"] {
                    if stats::expand(&s, t)
                        .iter()
                        .any(|v| v.beat < head && (v.beat + v.dur - head).abs() < 0.01)
                    {
                        swells.push(format!("{seed}: {t}"));
                    }
                }
            }
        }
        // ブレイクの入りのダウンリフター (回答 6 通目の 2): ドロップ (構成の雛形ではヴァース) → ブレイクのすべての境界の頭に 2〜4 小節
        {
            use crate::score::SectionKind as K;
            let dl: Vec<_> = s
                .tracks
                .iter()
                .filter(|t| t.name == "downlift")
                .flat_map(|t| &t.clips)
                .filter(|pl| pl.param.is_none())
                .map(|pl| (pl.at.bar, s.clips[&pl.clip].body_len()))
                .collect();
            let entries: Vec<u32> = s
                .sections
                .windows(2)
                .filter(|w| matches!(w[0].kind, K::Drop | K::Verse) && w[1].kind == K::Break)
                .map(|w| w[1].at)
                .collect();
            let hit = entries
                .iter()
                .filter(|&&a| {
                    dl.iter()
                        .any(|&(b, len)| b == a && (8.0..=16.0).contains(&len))
                })
                .count();
            if hit == entries.len() && hit > 0 {
                downlifts += 1;
            } else if hit > 0 {
                kick_bad.push(format!("{seed}: ダウンリフター {hit} / {}", entries.len()));
            }
        }
        // ブレイク明けのビルドのキック (回答 6 通目の 1)
        match build_kick(&s) {
            Some(BuildKick::None) => kick_none += 1,
            Some(BuildKick::Late) => kick_late += 1,
            Some(BuildKick::Other(x)) => kick_bad.push(format!("{seed}: {x}")),
            None => {}
        }
        let (c, j) = bass_jumps(&s);
        (ch, jumps) = (ch + c, jumps + j);
        secs.push(s.bars as f64 * 240.0 / s.tempo[0].bpm);
    }
    let (lo, hi) = secs
        .iter()
        .fold((f64::MAX, 0.0f64), |m, &x| (m.0.min(x), m.1.max(x)));
    println!(
        "最後の山の前のキック抜きのブレイク {with} / {n} (小節数ごと {lens:?}、主題が鳴る {theme}・プラックが鳴る {pluck})、曲 {lo:.0}〜{hi:.0} 秒、旋法 {scales:?}、\
         ドロップで和音が変わる直前の小節 {ch}・うち最後のベースが 5 度以上跳ねる {jumps} ({:.0} %)、\
         ドロップの間の谷 {valleys} (うち途中 {mids})・キック抜きのブレイク {kickless}、\
         ブレイク明けのビルドのキック: 無し {kick_none}・後半から {kick_late}、ブレイクの入りのダウンリフター {downlifts} 曲",
        100.0 * jumps as f64 / ch.max(1) as f64
    );
    let mut bad = vec![];
    // ブレイクの長さは雛形の行の候補 (`form_templates_followed`)。回答 4・7 通目 (16〜32 小節が 8〜9 割で、8 小節は短めの曲に限る) には
    // 構成の雛形の表で上書き (docs/genres/prog-house.md 14 章)
    if lens.keys().any(|&b| ![8, 16, 32].contains(&b)) {
        bad.push(format!("最後の山の前のブレイク {with} {lens:?}"));
    }
    // ドロップの間の谷はどれもキック抜きのブレイク (回答 6 通目の 3)
    if kickless != valleys || with != n {
        bad.push(format!(
            "ドロップの間の谷 {valleys}・キック抜きのブレイク {kickless}・最後の山の前 {with}"
        ));
    }
    // 旋法: 長調 5・短調 4・ドリア 1 (30 曲で長調 12〜19・短調 8〜16・ドリア 6 以下)
    let c = |k: &str| scales.get(k).copied().unwrap_or(0);
    if !(12..=19).contains(&c("Major")) || !(8..=16).contains(&c("Minor")) || c("Dorian") > 6 {
        bad.push(format!("旋法 {scales:?}"));
    }
    // 和音が変わる直前の小節の 7 割以上でベースが跳ねる (直す前 57 %: 3+3+2・付点 8 分の型の分)
    if jumps * 10 < ch * 7 {
        bad.push(format!("ベースの跳ね {jumps} / {ch}"));
    }
    // ビルドのキック: 無し 6 割・後半から 4 割 (ブレイク明けのビルドのある曲の 4〜8 割が無し)。後半からの型は前半と最後の 2 拍に無い
    let builds = kick_none + kick_late;
    if !(builds * 4..=builds * 8).contains(&(kick_none * 10)) || builds == 0 || !kick_bad.is_empty()
    {
        bad.push(format!(
            "ビルドのキック 無し {kick_none}・後半から {kick_late} / {with} {kick_bad:?}"
        ));
    }
    // ダウンリフター: 8〜9 割の曲 (30 曲で 22〜29)
    if !(22..=29).contains(&downlifts) {
        bad.push(format!("ダウンリフター {downlifts} / {n}"));
    }
    // 回答 7 通目 (docs/genres/prog-house.md 13 章): (2) ブレイク → ビルドの境目に吸い込みが無い。(3) 途中の谷にビルドが無い。
    // (1) の「8 小節のブレイクは短い曲だけ」は構成の雛形の表で上書き (14 章)
    println!("(7) 外れ {swells:?}、途中の谷のビルド {mid_builds}");
    if !swells.is_empty() || mid_builds > 0 {
        bad.push(format!(
            "回答 7: 外れ {swells:?}・途中の谷のビルド {mid_builds}"
        ));
    }
    if theme < with || pluck < with {
        bad.push(format!("ブレイクの主題 {theme}・プラック {pluck} / {with}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 雛形の行が `Arp` を鳴らす型 1 のイントロ (イントロ・ビルド) と型 2 のミニ・ブレイクで、アルペジオがどの小節にも鳴り、
/// 型 1 のイントロの後のヴァースも頭の小節から鳴り続ける (以前は共通のイントロ・ブレイクがアルペジオを置かず空振り。issue #5)
#[test]
fn proghouse_arp_rows() {
    if super::super::common::skip_genre(Genre::ProgHouse) {
        return;
    }
    let mut bad = vec![];
    let mut seen = [0u32; 2];
    for seed in 1..=30 {
        let s = generate(Genre::ProgHouse, seed, &Options::default());
        let bars: std::collections::BTreeSet<u32> = stats::expand(&s, "arp")
            .iter()
            .map(|e| (e.beat / 4.0) as u32 + 1)
            .collect();
        for (i, x) in s.sections.iter().enumerate() {
            let k = match x.label.as_str() {
                "イントロ・ビルド" => 0,
                "ミニ・ブレイク" => 1,
                _ => continue,
            };
            seen[k] += 1;
            let mut want: Vec<u32> = (x.at..x.at + x.bars).collect();
            if k == 0 {
                want.extend(s.sections.get(i + 1).map(|v| v.at));
            }
            if let Some(m) = want.iter().find(|b| !bars.contains(b)) {
                bad.push(format!("{seed}: {} の {m} 小節にアルペジオが無い", x.name));
            }
        }
    }
    println!("イントロ・ビルド {} / ミニ・ブレイク {}", seen[0], seen[1]);
    assert!(seen.iter().all(|&n| n > 0), "型が出ない {seen:?}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
