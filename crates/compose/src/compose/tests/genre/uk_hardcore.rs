//! uk-hardcore 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 短調系 7 割 (短調 0.6 + ドリア 0.1) に余裕を見て
    minor_max: 0.8,
    ..Limits::DEFAULT
};

/// ドロップの区間か
fn real_drop(x: &crate::score::Section) -> bool {
    x.kind == crate::score::SectionKind::Drop
}

/// トラック `name` の音の配置が区間 `x` の中にあるか
fn on(s: &crate::score::Score, name: &str, x: &crate::score::Section) -> bool {
    s.tracks.iter().filter(|t| t.name == name).any(|t| {
        t.clips
            .iter()
            .any(|c| c.param.is_none() && c.at.bar >= x.at && c.at.bar < x.at + x.bars)
    })
}

/// UK ハードコアらしい形 (20 曲、docs/genres/uk-hardcore.md): 168〜176 BPM、2:00〜5:00、セットアップ 8 小節と 8 小節単位の
/// セクション、ブレイクは 16 小節まで。キックはキット hardcore + ハードクリップ、4 つ打ちだけ (ブレイクビーツの型が無い)。
/// 主旋律・和音はスーパーソー系 (フーバー・ピアノを使わない。FM のピアノはブレイクの鍵盤 `keys` だけ、12 章)。ドロップに lead・chords がある。ブレイクのある曲が
/// 9 割以上。同じ seed で同じ譜面、書き出し → 読み込みで同じ
#[test]
fn uk_hardcore_shape() {
    use crate::score::{Instrument, Score, SectionKind as K};
    use crate::synth::{DrumKit, Preset};
    let g = Genre::UkHardcore;
    let mut bad = vec![];
    let mut brk = 0;
    let n = 20;
    for seed in 1..=n {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(168.0..=176.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        // 4 小節は構成の雛形に 4 小節の行がある (ビルド) ときだけ (docs/form_per_genre.md 13 章)
        let four = super::super::common::tpl_four(g);
        if s.sections[0].bars != 8
            || s.sections
                .iter()
                .any(|x| x.bars % 8 != 0 && !(four && x.bars == 4))
        {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        // ブレイクの長さは雛形の宣言まで (以前の「16 小節まで」は構成の回答のブレイクダウン 32 小節 (4 割) で上書き。
        // docs/genres/uk-hardcore.md 14 章)
        let brk_max = super::super::common::tpl_max_bars(g, Part::Break).unwrap_or(16);
        if s.sections
            .iter()
            .any(|x| x.kind == K::Break && x.bars > brk_max)
        {
            bad.push(format!("{seed}: {brk_max} 小節を超えるブレイク"));
        }
        brk += s.sections.iter().any(|x| x.kind == K::Break) as u64;
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        if !matches!(&kick.inst, Instrument::Drum(d) if d.kit == DrumKit::Hardcore)
            || !kick.fx.iter().any(|f| f.name() == "hardclip")
        {
            bad.push(format!("{seed}: キックがキット hardcore + hardclip でない"));
        }
        if kick.clips.iter().any(|c| c.clip.starts_with("jc_brk")) {
            bad.push(format!("{seed}: ブレイクビーツのキック"));
        }
        for t in &s.tracks {
            if let Instrument::Synth(x) = &t.inst
                && (matches!(
                    x.preset,
                    Some(Preset::GrandPiano | Preset::HousePiano | Preset::SoftPiano)
                ) || t.name != "keys"
                    && matches!(x.preset, Some(Preset::FmEpiano | Preset::FmBell)))
            {
                bad.push(format!("{seed}: {} がピアノ", t.name));
            }
        }
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        if !matches!(&lead.inst, Instrument::Synth(x)
            if matches!(x.preset, Some(Preset::Supersaw | Preset::TranceLead)))
        {
            bad.push(format!("{seed}: 主旋律がスーパーソー系でない"));
        }
        for d in s.sections.iter().filter(|x| real_drop(x)) {
            for name in ["lead", "chords"] {
                if !on(&s, name, d) {
                    bad.push(format!("{seed}: {} 小節のドロップに {name} が無い", d.at));
                }
            }
        }
        let y = s.to_yaml().unwrap();
        let back = Score::from_yaml(&y).unwrap();
        if back != s || back.to_yaml().unwrap() != y {
            bad.push(format!("{seed}: 譜面の往復で変わる"));
        }
    }
    println!("ブレイク {brk} / {n}");
    if brk * 10 < n * 9 {
        bad.push(format!("ブレイク {brk} / {n}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 1 曲の決め手の値: (短調系か, ブレイクの小節数, ドロップの主旋律の平均の音価 (拍), ブレイクビーツの型の有無)
fn feats(s: &crate::score::Score) -> [f64; 4] {
    use crate::score::SectionKind as K;
    let minor = (s.key[0].scale.semis(2) == 3) as u32 as f64;
    let brk: u32 = s
        .sections
        .iter()
        .filter(|x| x.kind == K::Break)
        .map(|x| x.bars)
        .sum();
    let lead = crate::compose::stats::expand(s, "lead");
    let (mut n, mut dur) = (0, 0.0);
    for x in s.sections.iter().filter(|x| real_drop(x)) {
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        for v in lead.iter().filter(|v| v.beat >= a && v.beat < e) {
            n += 1;
            dur += v.dur;
        }
    }
    let breakbeat = s
        .tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .any(|c| c.clip.starts_with("jc_brk")) as u32 as f64;
    [minor, brk as f64, dur / n.max(1) as f64, breakbeat]
}

/// 決め手が計測に出ている (30 曲、同じ seed の happy-hardcore・jcore・gabber と比べる): 短調系の曲が 5 割以上で
/// happy-hardcore の 2 倍以上、ブレイクの小節数の平均が 3 つより長い、ドロップの主旋律の平均の音価が happy-hardcore・jcore の
/// 1.2 倍以上、ブレイクビーツの型が無い。`--nocapture` で値を出す
#[test]
fn uk_hardcore_character() {
    let n = 30;
    let gs = [
        Genre::UkHardcore,
        Genre::HappyHardcore,
        Genre::JCore,
        Genre::Gabber,
    ];
    let mut sum = [[0.0f64; 4]; 4];
    for seed in 1..=n {
        for (i, &g) in gs.iter().enumerate() {
            let f = feats(&generate(g, seed, &Options::default()));
            for k in 0..4 {
                sum[i][k] += f[k];
            }
        }
    }
    let m: Vec<[f64; 4]> = sum.iter().map(|x| x.map(|v| v / n as f64)).collect();
    for (g, x) in gs.iter().zip(&m) {
        println!(
            "{g:?}: 短調系 {:.2}、ブレイクの小節 {:.1}、ドロップの主旋律の音価 {:.2} 拍、ブレイクビーツ {:.2}",
            x[0], x[1], x[2], x[3]
        );
    }
    let (uk, hh, jc, gb) = (m[0], m[1], m[2], m[3]);
    assert!(
        uk[0] >= 0.5
            && uk[0] >= 2.0 * hh[0]
            && uk[1] > hh[1].max(jc[1]).max(gb[1])
            && uk[2] >= 1.2 * hh[2].max(jc[2])
            && uk[3] == 0.0,
        "{m:?}"
    );
}

/// 本場との照合の指標 (docs/genres/uk-hardcore.md 11 章。1 曲の値)
#[derive(Debug, Default, Clone, Copy)]
struct Src {
    /// lead の音色: スーパーソー系 (`supersaw`・`trance_lead`) / フーバー (`hard_hoover`)
    saw_lead: f64,
    hoover: f64,
    /// ドロップの主旋律の音数 / 小節、平均の音価 (拍)、反復の周期 (小節。1・2・4・8、どれでもなければ 16)
    drop_npb: f64,
    drop_dur: f64,
    period: f64,
    /// ドロップの上モノの層 (lead・lead2・keys・vox・arp・chords・pad・pad2) の 1 小節あたりの数
    layers: f64,
    /// ドロップの小節のうち、和音 (chords) がスーパーソーで鳴る小節
    saw_chords: f64,
    /// ベースの発音 (ヴァース・ドロップ): 拍の頭 / 8 分裏 / 16 分の裏 の割合、キックと同じ拍の割合、リバースベース (`bass_rev`) の小節の割合
    bass_on: [f64; 3],
    bass_on_kick: f64,
    rev_bass: f64,
    /// ドロップでキックが 4 つ打ちの小節
    four: f64,
    /// ブレイクの数・平均の長さ (小節)・キックの鳴る割合・鍵盤 (keys) かパッドの鳴るブレイクの割合
    breaks: f64,
    brk_len: f64,
    brk_kick: f64,
    brk_keys: f64,
    /// ドロップの直前の小節にスネアロール (snare の 16 分以下の連打) がある割合
    roll: f64,
    /// 最初のドロップまでの小節、ドロップの数、曲の長さ (秒)、長調系か
    intro: f64,
    drops: f64,
    secs: f64,
    major: f64,
}

fn src_metrics(s: &crate::score::Score) -> Src {
    use crate::compose::stats;
    use crate::score::{Instrument, SectionKind as K};
    use crate::synth::Preset;
    use std::collections::{BTreeMap, BTreeSet};
    let bar_of = |b: f64| (b / 4.0).floor() as u32 + 1;
    let bars_of = |name: &str| -> BTreeSet<u32> {
        stats::expand_hits(s, name)
            .iter()
            .map(|v| bar_of(v.beat))
            .collect()
    };
    let preset = |name: &str| {
        s.tracks
            .iter()
            .find(|t| t.name == name)
            .and_then(|t| match &t.inst {
                Instrument::Synth(x) => x.preset,
                _ => None,
            })
    };
    let mut r = Src::default();
    let lp = preset("lead");
    r.saw_lead = matches!(lp, Some(Preset::Supersaw | Preset::TranceLead)) as u32 as f64;
    r.hoover = (lp == Some(Preset::HardHoover)) as u32 as f64;
    r.major = (s.key[0].scale.semis(2) == 4) as u32 as f64;
    let upper = [
        "lead", "lead2", "keys", "vox", "arp", "chords", "pad", "pad2",
    ];
    let up: Vec<BTreeSet<u32>> = upper.iter().map(|n| bars_of(n)).collect();
    let chords = bars_of("chords");
    let saw_ch = preset("chords") == Some(Preset::Supersaw);
    let lead = stats::expand(s, "lead");
    let kicks = stats::kick_beats(s);
    let mut kick_bar: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
    for &k in &kicks {
        kick_bar
            .entry(bar_of(k))
            .or_default()
            .push(k.rem_euclid(4.0));
    }
    let four = |b: u32| {
        kick_bar
            .get(&b)
            .is_some_and(|v| v.len() == 4 && v.iter().all(|x| x.fract() == 0.0))
    };
    let (mut db, mut nd, mut ln, mut ld) = (0u32, 0u32, 0.0, 0.0);
    for x in s.sections.iter().filter(|x| x.kind == K::Drop) {
        let range = x.at..x.at + x.bars;
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let ev: Vec<_> = lead.iter().filter(|v| v.beat >= a && v.beat < e).collect();
        ln += ev.len() as f64;
        ld += ev.iter().map(|v| v.dur).sum::<f64>();
        let mut sig: BTreeMap<u32, Vec<(i64, i32)>> = range.clone().map(|b| (b, vec![])).collect();
        for v in &ev {
            sig.entry(bar_of(v.beat))
                .or_default()
                .push((((v.beat % 4.0) * 4.0).round() as i64, v.midi));
        }
        let sig: Vec<_> = sig.into_values().collect();
        r.period += [1usize, 2, 4, 8]
            .into_iter()
            .find(|&p| {
                let n = sig.len().saturating_sub(p);
                n > 0 && (0..n).filter(|&i| sig[i] == sig[i + p]).count() as f64 >= 0.75 * n as f64
            })
            .unwrap_or(16) as f64;
        for b in range {
            r.layers += up.iter().filter(|u| u.contains(&b)).count() as f64;
            r.saw_chords += (saw_ch && chords.contains(&b)) as u32 as f64;
            r.four += four(b) as u32 as f64;
        }
        nd += 1;
        db += x.bars;
    }
    let dbf = db.max(1) as f64;
    r.drop_npb = ln / dbf;
    r.drop_dur = ld / ln.max(1.0);
    r.period /= nd.max(1) as f64;
    r.layers /= dbf;
    r.saw_chords /= dbf;
    r.four /= dbf;
    r.drops = nd as f64;
    // ベース (ヴァース・ドロップ)
    let groove = |b: f64| {
        let bar = bar_of(b);
        s.sections
            .iter()
            .any(|x| matches!(x.kind, K::Verse | K::Drop) && (x.at..x.at + x.bars).contains(&bar))
    };
    let on_kick = |b: f64| {
        let i = kicks.partition_point(|&k| k < b - 0.05);
        kicks.get(i).is_some_and(|&k| (k - b).abs() < 0.05)
    };
    let (mut bn, mut bk) = (0.0, 0.0);
    for v in stats::expand(s, "bass").iter().filter(|v| groove(v.beat)) {
        let i = match ((v.beat % 1.0) * 4.0).round() as u32 % 4 {
            0 => 0,
            2 => 1,
            _ => 2,
        };
        r.bass_on[i] += 1.0;
        bn += 1.0;
        bk += on_kick(v.beat) as u32 as f64;
    }
    r.bass_on = r.bass_on.map(|x| x / f64::max(bn, 1.0));
    r.bass_on_kick = bk / f64::max(bn, 1.0);
    let bass = bars_of("bass");
    let rev: BTreeSet<u32> = s
        .tracks
        .iter()
        .filter(|t| t.name == "bass")
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.is_none() && c.clip.starts_with("bass_rev"))
        .flat_map(|c| c.at.bar..c.at.bar + c.loops.max(1))
        .collect();
    r.rev_bass = bass.iter().filter(|b| rev.contains(b)).count() as f64 / bass.len().max(1) as f64;
    // ブレイク
    let kick = bars_of("kick");
    let (mut keys, pad) = (bars_of("keys"), bars_of("pad"));
    keys.extend(bars_of("keys_pno"));
    let brk: Vec<_> = s.sections.iter().filter(|x| x.kind == K::Break).collect();
    let bb: u32 = brk.iter().map(|x| x.bars).sum();
    r.breaks = brk.len() as f64;
    r.brk_len = bb as f64 / brk.len().max(1) as f64;
    r.brk_kick = brk
        .iter()
        .flat_map(|x| x.at..x.at + x.bars)
        .filter(|b| kick.contains(b))
        .count() as f64
        / bb.max(1) as f64;
    r.brk_keys = brk
        .iter()
        .filter(|x| (x.at..x.at + x.bars).any(|b| keys.contains(&b) || pad.contains(&b)))
        .count() as f64
        / brk.len().max(1) as f64;
    // ドロップの直前の小節のスネアロール (同じ小節に 16 分以下の間隔の連打が 4 つ以上)
    let snare = stats::expand_hits(s, "snare");
    let (mut pre, mut rolls) = (0.0, 0.0);
    for (i, x) in s.sections.iter().enumerate().skip(1) {
        if x.kind != K::Drop || s.sections[i - 1].kind == K::Drop {
            continue;
        }
        pre += 1.0;
        let a = (x.at - 2) as f64 * 4.0;
        let v: Vec<f64> = snare
            .iter()
            .map(|v| v.beat)
            .filter(|&b| b >= a && b < a + 4.0)
            .collect();
        rolls += (v.windows(2).filter(|w| w[1] - w[0] <= 0.26).count() >= 3) as u32 as f64;
    }
    r.roll = rolls / f64::max(pre, 1.0);
    r.intro = s
        .sections
        .iter()
        .find(|x| x.kind == K::Drop)
        .map_or(0, |x| x.at - 1) as f64;
    r.secs = s.bars as f64 * 240.0 / s.tempo[0].bpm;
    r
}

/// 本場との照合 (30 曲、同じ seed の happy-hardcore・gabber・jcore・euphoric と同じ指標。docs/genres/uk-hardcore.md 11 章):
/// 主旋律はスーパーソー系だけ (フーバー 0)、ドロップの和音はスーパーソー、4 つ打ち、ベースはキックと重ねない、キックの止まる
/// パッドと鍵盤のブレイクが近いジャンルより長い、ドロップの前にスネアロール。`--nocapture` で値と旋法の分布を出す
#[test]
fn uk_hardcore_source() {
    let n = 30;
    let gs = [
        Genre::UkHardcore,
        Genre::HappyHardcore,
        Genre::Gabber,
        Genre::JCore,
        Genre::Euphoric,
    ];
    let mut sums = vec![];
    for g in gs {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        let f = n as f64;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            for (a, b) in [
                (&mut m.saw_lead, x.saw_lead),
                (&mut m.hoover, x.hoover),
                (&mut m.drop_npb, x.drop_npb),
                (&mut m.drop_dur, x.drop_dur),
                (&mut m.period, x.period),
                (&mut m.layers, x.layers),
                (&mut m.saw_chords, x.saw_chords),
                (&mut m.bass_on_kick, x.bass_on_kick),
                (&mut m.rev_bass, x.rev_bass),
                (&mut m.four, x.four),
                (&mut m.breaks, x.breaks),
                (&mut m.brk_len, x.brk_len),
                (&mut m.brk_kick, x.brk_kick),
                (&mut m.brk_keys, x.brk_keys),
                (&mut m.roll, x.roll),
                (&mut m.intro, x.intro),
                (&mut m.drops, x.drops),
                (&mut m.secs, x.secs),
                (&mut m.major, x.major),
            ] {
                *a += b / f;
            }
            for (a, b) in m.bass_on.iter_mut().zip(x.bass_on) {
                *a += b / f;
            }
        }
        println!("{g:?}: {m:.2?} 旋法 {scales:?}");
        sums.push(m);
    }
    let (uk, hh, gb, jc) = (sums[0], sums[1], sums[2], sums[3]);
    let checks = [
        // 主旋律はトランスのスーパーソー系だけ (フーバーは 90 年代のレイヴ・gabber の音。gabber は 5 割以上)
        (
            "主旋律の音色",
            uk.saw_lead >= 0.99 && uk.hoover == 0.0 && gb.hoover >= 0.5,
        ),
        // ドロップの和音はスーパーソー (happy-hardcore・gabber・jcore は使わない)
        (
            "ドロップのスーパーソーの和音",
            uk.saw_chords >= 0.95 && hh.saw_chords.max(gb.saw_chords).max(jc.saw_chords) < 0.05,
        ),
        // 4 つ打ちのキック (ブレイクビーツに替えない。jcore もサビは 4 つ打ち: docs/genres/j-core.md 2 章)
        ("4 つ打ち", uk.four >= 0.9),
        // ベースはキックと重ねない (拍の頭 5 % 以下)
        (
            "ベースの位置",
            uk.bass_on[0] <= 0.05 && uk.bass_on_kick <= 0.05,
        ),
        // トランス風のブレイクダウン: キックが止まり、パッド・鍵盤が鳴る。近いジャンルより長い
        (
            "ブレイク",
            uk.brk_kick == 0.0
                && uk.brk_keys >= 0.95
                && uk.brk_len > hh.brk_len.max(gb.brk_len).max(jc.brk_len),
        ),
        // ドロップの前のスネアロール
        ("スネアロール", uk.roll >= 0.9),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {sums:?}");
}

/// 主題の終止の小節 (8・16 小節目) の値: 発音の位置 (16 分)、最後の発音の主音からの半音、最後の音へ上行で入るか、
/// 後半 2 拍の発音の数 (フィル・折り返し)
#[derive(Debug, Clone, PartialEq)]
struct End {
    sig: Vec<i64>,
    last_pc: i32,
    up: bool,
    late: usize,
    last_dur: f64,
    /// 4 拍目に発音がある (次の句へのフィル・折り返し)
    fill: bool,
}

fn bar_end(s: &crate::score::Score, lead: &[crate::compose::stats::Ev], bar: u32) -> Option<End> {
    let (a, e) = ((bar - 1) as f64 * 4.0, bar as f64 * 4.0);
    let i = lead.iter().rposition(|v| v.beat >= a && v.beat < e)?;
    let ev: Vec<_> = lead.iter().filter(|v| v.beat >= a && v.beat < e).collect();
    let root = s
        .key
        .iter()
        .rfind(|k| k.at.bar <= bar)
        .map_or(0, |k| k.root.midi);
    Some(End {
        sig: ev
            .iter()
            .map(|v| ((v.beat - a) * 4.0).round() as i64)
            .collect(),
        last_pc: (lead[i].midi - root).rem_euclid(12),
        up: i > 0 && lead[i].midi > lead[i - 1].midi,
        late: ev.iter().filter(|v| v.beat >= a + 2.0).count(),
        last_dur: lead[i].dur,
        fill: ev.iter().any(|v| v.beat >= a + 3.0),
    })
}

/// ユーザーの仕様 (docs/genres/uk-hardcore.md 12 章、30 曲) の 5 項目: (1) リバースベース風の型は 1〜2 割、主は 8 分裏・
/// 16 分 (2) 短調系 9 割強のまま (3) 主題の 8 小節目と 16 小節目の終わり方が違う (4) ブレイクのピアノは 2〜3 割の曲
/// (5) ブレイクは 16 小節まで (平均は前のまま)。`--nocapture` で値を出す
#[test]
fn uk_hardcore_spec() {
    use crate::score::{Instrument, SectionKind as K};
    use crate::synth::Preset;
    use std::collections::BTreeMap;
    let n = 30;
    let mut bad: Vec<String> = vec![];
    // (1)
    let (mut rev, mut offbeat) = (0.0, 0.0);
    // (2)
    let (mut minor, mut major_heads) = (0, BTreeMap::<i32, u32>::new());
    // (3) 16 小節の組の数、8・16 小節目が同じリズム、主音で終わる、上行で入る、後半 2 拍の発音の数、最後の音の長さ
    let (mut units, mut same, mut fill, mut differ) = (0u32, 0u32, [0u32; 2], 0u32);
    let (mut tonic, mut up, mut late, mut dur) = ([0u32; 2], [0u32; 2], [0usize; 2], [0.0f64; 2]);
    // (4) ピアノの鳴るブレイクのある曲、そのうちパッドも鳴る曲
    let (mut piano, mut piano_pad, mut piano_secs) = (0, 0, BTreeMap::<String, u32>::new());
    // (5)
    let (mut brks, mut brk_bars, mut brk_max) = (0u32, 0u32, 0u32);
    for seed in 1..=n {
        let s = generate(Genre::UkHardcore, seed, &Options::default());
        rev += src_metrics(&s).rev_bass / n as f64;
        let bass_bars: Vec<(u32, &str)> = s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none() && !c.clip.starts_with("fill_"))
            .flat_map(|c| (c.at.bar..c.at.bar + c.loops.max(1)).map(|b| (b, c.clip.as_str())))
            .collect();
        offbeat += bass_bars
            .iter()
            .filter(|(_, c)| {
                ["bass_off_oct", "bass_roll", "bass_techno", "bass_off16"]
                    .iter()
                    .any(|p| c.starts_with(p))
            })
            .count() as f64
            / bass_bars.len().max(1) as f64
            / n as f64;
        if s.key[0].scale.semis(2) == 3 {
            minor += 1;
        } else {
            let first = s.sections.iter().find(|x| real_drop(x)).map(|x| x.at);
            let head = crate::compose::stats::chord_seq(&s)
                .into_iter()
                .find(|c| Some(c.0) == first)
                .map_or(-1, |c| c.1);
            *major_heads.entry(head).or_default() += 1;
        }
        let lead = crate::compose::stats::expand(&s, "lead");
        // 雛形の 32 小節の行 (16 + 16 のセクション) の前半は数えない: 16 小節目は行の途中で、次の 16 小節への折り返し
        // (アウフタクト) が乗る。行の終わりの 16 小節目だけ見る (docs/genres/uk-hardcore.md 14 章)
        let row_mid = |i: usize| {
            s.sections.get(i + 1).is_some_and(|n| {
                n.kind == K::Drop && !n.label.is_empty() && n.label == s.sections[i].label
            })
        };
        for d in s
            .sections
            .iter()
            .enumerate()
            .filter(|&(i, x)| real_drop(x) && !row_mid(i))
            .map(|x| x.1)
        {
            for u in (0..d.bars / 16).map(|k| d.at + 16 * k) {
                let (Some(e8), Some(e16)) = (bar_end(&s, &lead, u + 7), bar_end(&s, &lead, u + 15))
                else {
                    continue;
                };
                units += 1;
                same += (e8.sig == e16.sig) as u32;
                // 終わり方 (主音で終わるか・4 拍目のフィル・上行で入るか) が違う組
                let kind = |e: &End| (e.last_pc == 0, e.fill, e.up);
                differ += (kind(&e8) != kind(&e16)) as u32;
                for (i, e) in [e8, e16].iter().enumerate() {
                    tonic[i] += (e.last_pc == 0) as u32;
                    up[i] += e.up as u32;
                    late[i] += e.late;
                    dur[i] += e.last_dur;
                    fill[i] += e.fill as u32;
                }
            }
        }
        let preset = |name: &str| {
            s.tracks
                .iter()
                .find(|t| t.name == name)
                .and_then(|t| match &t.inst {
                    Instrument::Synth(x) => x.preset,
                    _ => None,
                })
        };
        let on = |name: &str, x: &crate::score::Section| on(&s, name, x);
        let brk: Vec<_> = s.sections.iter().filter(|x| x.kind == K::Break).collect();
        // ブレイクの主題は、物理モデルのピアノ (`keys_pno`) に移した曲がある (20 章)
        let keys_on = |x: &crate::score::Section| on("keys", x) || on("keys_pno", x);
        let is_piano = matches!(preset("keys"), Some(Preset::FmEpiano | Preset::FmBell));
        if is_piano && brk.iter().any(|x| keys_on(x)) {
            piano += 1;
            piano_pad += brk.iter().all(|x| !keys_on(x) || on("pad", x)) as u32;
        }
        if is_piano {
            for x in s.sections.iter().filter(|x| keys_on(x)) {
                *piano_secs.entry(format!("{:?}", x.kind)).or_default() += 1;
            }
        }
        for x in brk {
            brks += 1;
            brk_bars += x.bars;
            brk_max = brk_max.max(x.bars);
        }
    }
    let u = units.max(1) as f64;
    println!(
        "(1) リバースベース風の小節 {rev:.2}、8 分裏・16 分の型の小節 {offbeat:.2}\n(2) 短調系 {minor} / {n}、長調系の曲の最初のドロップの頭の和音 (主音からの半音) {major_heads:?}\n\
         (3) 16 小節の組 {units}: 8・16 小節目が同じリズム {:.2}、主音で終わる {:.2} / {:.2}、上行で入る {:.2} / {:.2}、\
         後半 2 拍の発音 {:.2} / {:.2}、最後の音の長さ {:.2} / {:.2} 拍、4 拍目のフィル {:.2} / {:.2}、\
         終わり方が違う組 {:.2}\n(4) ピアノのブレイクの曲 {piano} / {n} (どのブレイクもパッドと重なる {piano_pad})、\
         ピアノの鍵盤が鳴るセクション {piano_secs:?}\n\
         (5) ブレイク {brks}、平均 {:.1} 小節、最長 {brk_max}",
        same as f64 / u,
        tonic[0] as f64 / u,
        tonic[1] as f64 / u,
        up[0] as f64 / u,
        up[1] as f64 / u,
        late[0] as f64 / u,
        late[1] as f64 / u,
        dur[0] / u,
        dur[1] / u,
        fill[0] as f64 / u,
        fill[1] as f64 / u,
        differ as f64 / u,
        brk_bars as f64 / brks.max(1) as f64,
    );
    // (1) リバースベース風は 1〜2 割、8 分裏・16 分のローリングかオクターブの型が中心 (6 割以上)
    if !(0.1..=0.2).contains(&rev) || offbeat < 0.6 {
        bad.push(format!(
            "(1) ベース: リバースベース風 {rev:.2}、8 分裏・16 分 {offbeat:.2}"
        ));
    }
    // (2) 短調系 (短調・ドリア) 9 割以上のまま
    if minor * 10 < n * 9 {
        bad.push(format!("(2) 短調系 {minor} / {n}"));
    }
    // (4) ブレイクのピアノ (FM のエレピ / ベル) は 2〜3 割の曲で、パッドの面と重ねる
    if !(0.2..=0.35).contains(&(piano as f64 / n as f64)) || piano_pad != piano {
        bad.push(format!("(4) ピアノ {piano} / {n}、パッドと {piano_pad}"));
    }
    // (5) ブレイクの長さは構成の雛形の宣言から: 最長は宣言の最大、平均は宣言の期待値の ±2.5 小節 (以前の「16 小節まで、平均 12〜16」は
    // 構成の回答のブレイクダウン 32 小節 (4 割) で上書き。docs/genres/uk-hardcore.md 14 章)
    let brk_mean = brk_bars as f64 / brks.max(1) as f64;
    let g = Genre::UkHardcore;
    let want = super::super::common::tpl_mean_bars(g, Part::Break).unwrap_or(14.6);
    let want_max = super::super::common::tpl_max_bars(g, Part::Break).unwrap_or(16);
    println!("(5) 宣言: 平均 {want:.1}、最長 {want_max}");
    if brk_max > want_max || (brk_mean - want).abs() > 2.5 {
        bad.push(format!("(5) ブレイク: 平均 {brk_mean:.1}、最長 {brk_max}"));
    }
    // (3) 8 小節目は次の句へのフィル・折り返し (4 拍目に発音) が 5 割以上、16 小節目は主音の解決が 7 割以上でフィルは 3 割以下、
    // 終わり方 (主音・フィル・上行) が違う組が 8 割以上
    let r = |x: u32| x as f64 / u;
    if r(fill[0]) < 0.5 || r(tonic[1]) < 0.7 || r(fill[1]) > 0.3 || r(differ) < 0.8 {
        bad.push(format!(
            "(3) 終わり方: フィル {:.2} / {:.2}、主音 {:.2}、違う組 {:.2}",
            r(fill[0]),
            r(fill[1]),
            r(tonic[1]),
            r(differ)
        ));
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// 主旋律の 4 小節の句 (区間 `drop` の中) の数と、語尾の飾りのある句: 1 オクターブ上への跳躍 / 最後の 4 音が 16 分の順次の上行
/// (数え方は `jcore_spec` と同じ)
fn end_flourish(
    s: &crate::score::Score,
    drop: impl Fn(&crate::score::Section) -> bool,
) -> [u32; 3] {
    let bar_of = |b: f64| (b / 4.0) as u32 + 1;
    let lead = crate::compose::stats::expand(s, "lead");
    let mut m = [0u32; 3];
    for x in s.sections.iter().filter(|x| drop(x)) {
        for g in (x.at..x.at + x.bars).step_by(4) {
            let ph: Vec<_> = lead
                .iter()
                .filter(|e| (g..g + 4).contains(&bar_of(e.beat)))
                .collect();
            if ph.len() < 2 {
                continue;
            }
            m[0] += 1;
            m[1] += (ph[ph.len() - 1].midi - ph[ph.len() - 2].midi == 12) as u32;
            m[2] += (ph.len() >= 4
                && ph[ph.len() - 4..].windows(2).all(|w| {
                    (w[1].beat - w[0].beat - 0.25).abs() < 1e-6
                        && (1..=2).contains(&(w[1].midi - w[0].midi))
                })) as u32;
        }
    }
    m
}

/// ユーザーの回答 7 通目 (docs/genres/uk-hardcore.md 13 章、30 曲): ドロップの主旋律の語尾の飾りは J-core より少なく、
/// 8 小節あたり 0.5 回以下 (0 にはしない)、オクターブ跳躍が中心 (16 分の駆け上がりはごく少なく)。`--nocapture` で値を出す
#[test]
fn uk_hardcore_answers() {
    let count = |g: Genre, drop: fn(&crate::score::Section) -> bool| {
        (1..=30).fold([0u32; 3], |a, seed| {
            let m = end_flourish(&generate(g, seed, &Options::default()), drop);
            [a[0] + m[0], a[1] + m[1], a[2] + m[2]]
        })
    };
    let per8 = |m: [u32; 3]| 2.0 * (m[1] + m[2]) as f64 / m[0].max(1) as f64;
    let uk = count(Genre::UkHardcore, real_drop);
    let jc = count(Genre::JCore, |x| x.kind == crate::score::SectionKind::Drop);
    println!(
        "語尾の飾り 8 小節あたり: uk-hardcore {:.2} (句 {} 跳躍 {} 駆け上がり {}) / j-core {:.2} (句 {} 跳躍 {} 駆け上がり {})",
        per8(uk),
        uk[0],
        uk[1],
        uk[2],
        per8(jc),
        jc[0],
        jc[1],
        jc[2]
    );
    assert!(
        per8(uk) > 0.0 && per8(uk) <= 0.5 && per8(uk) < per8(jc),
        "語尾の飾りの頻度"
    );
    assert!(uk[1] >= 3 * uk[2], "オクターブ跳躍が中心");
}
