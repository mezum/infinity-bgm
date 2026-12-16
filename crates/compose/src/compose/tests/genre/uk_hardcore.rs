//! uk-hardcore 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 短調系 7 割 (短調 0.6 + ドリア 0.1) に余裕を見て
    minor_max: 0.8,
    ..Limits::DEFAULT
};

/// ドロップ (フェイクを除く) の区間か
fn real_drop(x: &crate::score::Section) -> bool {
    x.kind == crate::score::SectionKind::Drop && !x.name.contains("fake")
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
/// 主旋律・和音はスーパーソー系 (フーバー・ピアノを使わない)。ドロップ (フェイクを除く) に lead・chords がある。ブレイクのある曲が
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
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        if s.sections.iter().any(|x| x.kind == K::Break && x.bars > 16) {
            bad.push(format!("{seed}: 16 小節を超えるブレイク"));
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
                && matches!(
                    x.preset,
                    Some(Preset::GrandPiano | Preset::HousePiano | Preset::SoftPiano)
                )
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

/// 本場との照合の指標 (docs/genres/uk-hardcore.md 11 章。1 曲の値、ドロップはフェイクを除く)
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
    /// 最初のドロップまでの小節、ドロップ (フェイクを除く) の数、曲の長さ (秒)、長調系か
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
    for x in s
        .sections
        .iter()
        .filter(|x| x.kind == K::Drop && !x.name.contains("fake"))
    {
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
    let (keys, pad) = (bars_of("keys"), bars_of("pad"));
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
        if x.kind != K::Drop || x.name.contains("fake") || s.sections[i - 1].kind == K::Drop {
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
        // 4 つ打ちのキック (ブレイクビーツに替えない。jcore は替える)
        ("4 つ打ち", uk.four >= 0.9 && jc.four < 0.8),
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
