//! uplifting 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    minor_max: 0.9,
    // キックのキレ: -5.0 → -7.5、-10.5 → -7.2、380 → 315
    kick: Some((-6.3, -8.7, 345.0)),
    ..Limits::DEFAULT
};

/// トランスゲート (16 分の刻み) の深さ: `pattern` の 16 分のマス (x / .) ごとの RMS から、鳴るマスと休むマスの平均の差 (dB)
fn gate_depth(pcm: &[f32], pattern: &str) -> f64 {
    let step = (60.0 / 145.0 / 4.0 * 48000.0) as usize * 2;
    let (mut on, mut off) = (vec![], vec![]);
    for (i, c) in pattern.chars().filter(|c| !c.is_whitespace()).enumerate() {
        let Some(x) = pcm.get(i * step..(i + 1) * step) else {
            break;
        };
        if c == 'x' {
            on.push(rms_db(x))
        } else {
            off.push(rms_db(x))
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    mean(&on) - mean(&off)
}

/// トランスらしい音 (docs/sound_design.md「トランス」): コードはゲート (16 分) で刻んだ supersaw が主 (6 割以上) で、
/// 刻みの深さ (鳴るマスと休むマスの差) が 15 dB 以上。キックは頭 150 Hz 以上から 120 ms で 40〜56 Hz、-20 dB まで
/// 280〜500 ms (長めのテール)。リードは 7 本以上のユニゾンで、大きいホール (0.78 以上) と付点 8 分のディレイが半分以上
#[test]
fn uplifting_sound() {
    use crate::fx::FxSpec;
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let (mut saw, mut dot8) = (0, 0);
    let gate = "x.xx.xx.x.xx.x.x";
    for &seed in &seeds {
        let s = generate(Genre::Uplifting, seed, &Options::default());
        saw += (synth_name(&s, "chords").as_deref() == Some("TranceGate")) as usize;
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        if let crate::score::Instrument::Synth(p) = &lead.inst
            && p.unison < 7
        {
            bad.push(format!("{seed} リードのユニゾン {}", p.unison));
        }
        // 共有の空間 (ホール・ディレイのバス) への送りはインサートとして見る
        for f in &with_space(&s, "lead").unwrap().fx {
            match f {
                // 共有のホール (FDN) は size の尺度が違う (0.6 で RT60 3 秒)。ホールへ送っていればよい
                FxSpec::Reverb(r) if r.algo != crate::fx::ReverbAlgo::Hall && r.size < 0.78 => {
                    bad.push(format!("{seed} リバーブ {}", r.size))
                }
                FxSpec::Delay(d) if d.time == 0.75 => dot8 += 1,
                _ => {}
            }
        }
        let text: String = gate
            .chars()
            .enumerate()
            .map(|(i, c)| {
                let x = if c == 'x' { "[1 3 5]" } else { "." };
                if i == 0 {
                    format!("{x}:16")
                } else {
                    format!(" {x}")
                }
            })
            .collect();
        let d = gate_depth(
            &solo_pcm(&s, "chords", &text, Follow::Chord, 0).unwrap(),
            gate,
        );
        println!(
            "{seed} {:?} ゲートの深さ {d:.1} dB",
            synth_name(&s, "chords")
        );
        if d < 15.0 {
            bad.push(format!("{seed} ゲートの深さ {d:.1} dB"));
        }
        if seed != seeds[0] {
            continue;
        }
        let k = hit_feats(&solo_pcm(&s, "kick", "x:1 | .:1", Follow::None, 0).unwrap());
        println!("kick {k:?}\ngate {d:.1} dB");
        if k.f0[0] < 150.0
            || !(40.0..=56.0).contains(&k.f0[3])
            || !(280.0..=500.0).contains(&k.t20_ms)
        {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
    }
    println!(
        "supersaw のゲート {saw} / {}、付点 8 分のディレイ {dot8}",
        seeds.len()
    );
    if saw * 10 < seeds.len() * 6 || dot8 * 2 < seeds.len() {
        bad.push(format!("ゲート {saw}、付点 8 分 {dot8}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標 (docs/genres/uplifting.md の照合の章。1 曲の値)
#[derive(Debug, Default, Clone, Copy)]
struct Src {
    /// テンポ、長調系か、曲の長さ (秒)
    bpm: f64,
    major: f64,
    secs: f64,
    /// 最初のドロップまでの小節、ドロップの数・平均の長さ (小節)
    intro: f64,
    drops: f64,
    drop_len: f64,
    /// ブレイクの数・平均の長さ・キックの鳴る割合・主題 (lead か keys) の鳴るブレイクの割合
    breaks: f64,
    brk_len: f64,
    brk_kick: f64,
    brk_theme: f64,
    /// 主旋律 (lead) の音のうち、最初のブレイクより前にある割合 (ブレイクの無い曲は 0)
    lead_pre: f64,
    /// 最初・最後のドロップで lead の鳴る小節の割合
    lead_first: f64,
    lead_last: f64,
    /// ドロップの主旋律の音数 / 小節、平均の音価 (拍)、反復の周期 (小節。1・2・4・8、どれでもなければ 16)
    drop_npb: f64,
    drop_dur: f64,
    period: f64,
    /// ドロップで和音 (chords) の鳴る小節、キックが 4 つ打ちの小節
    chords: f64,
    four: f64,
    /// ベースの発音 (ヴァース・ドロップ): 拍の頭 / 8 分裏 / 16 分の裏、キックと同じ拍の割合
    bass_on: [f64; 3],
    bass_on_kick: f64,
    /// ドロップのクラップが 2・4 拍の割合、オープンハットが 8 分裏の割合、16 分のハットの小節 (12 打以上)
    clap24: f64,
    ohat_off: f64,
    hat16: f64,
    /// ドロップの直前の小節にスネアロールがある割合
    roll: f64,
}

fn src_metrics(s: &crate::score::Score) -> Src {
    use crate::compose::stats;
    use crate::score::SectionKind as K;
    use std::collections::{BTreeMap, BTreeSet};
    let bar_of = |b: f64| (b / 4.0).floor() as u32 + 1;
    let bars_of = |name: &str| -> BTreeSet<u32> {
        stats::expand_hits(s, name)
            .iter()
            .map(|v| bar_of(v.beat))
            .collect()
    };
    let in_sec = |x: &crate::score::Section, b: u32| (x.at..x.at + x.bars).contains(&b);
    let real = |x: &&crate::score::Section| x.kind == K::Drop;
    let mut r = Src {
        bpm: s.tempo[0].bpm,
        major: (s.key[0].scale.semis(2) == 4) as u32 as f64,
        secs: s.bars as f64 * 240.0 / s.tempo[0].bpm,
        ..Src::default()
    };
    let drops: Vec<_> = s.sections.iter().filter(real).collect();
    let lead = stats::expand(s, "lead");
    let lead_bars: BTreeSet<u32> = lead.iter().map(|v| bar_of(v.beat)).collect();
    // 物理モデルのピアノに移したブレイクの主題 (`keys_pno`。docs/genres/uplifting.md 20 章) も鍵盤
    let mut keys_bars = bars_of("keys");
    keys_bars.extend(bars_of("keys_pno"));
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
    let chords = bars_of("chords");
    let in_drop = |beat: f64| drops.iter().any(|x| in_sec(x, bar_of(beat)));
    let (mut db, mut ln, mut ld) = (0u32, 0.0, 0.0);
    for x in &drops {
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
            r.chords += chords.contains(&b) as u32 as f64;
            r.four += four(b) as u32 as f64;
        }
        db += x.bars;
    }
    let frac = |x: &crate::score::Section| {
        (x.at..x.at + x.bars)
            .filter(|b| lead_bars.contains(b))
            .count() as f64
            / x.bars as f64
    };
    if let (Some(f), Some(l)) = (drops.first(), drops.last()) {
        r.lead_first = frac(f);
        r.lead_last = frac(l);
        r.intro = (f.at - 1) as f64;
    }
    let nd = drops.len().max(1) as f64;
    let dbf = db.max(1) as f64;
    r.drops = drops.len() as f64;
    r.drop_len = db as f64 / nd;
    r.drop_npb = ln / dbf;
    r.drop_dur = ld / ln.max(1.0);
    r.period /= nd;
    r.chords /= dbf;
    r.four /= dbf;
    // ブレイクより前の主旋律
    let theme = |b: &u32| lead_bars.contains(b) || keys_bars.contains(b);
    if let Some(x) = s.sections.iter().find(|x| x.kind == K::Break) {
        let a = (x.at - 1) as f64 * 4.0;
        r.lead_pre = lead.iter().filter(|v| v.beat < a).count() as f64 / lead.len().max(1) as f64;
    }
    // ベース (ヴァース・ドロップ)
    let groove = |b: f64| {
        s.sections
            .iter()
            .any(|x| matches!(x.kind, K::Verse | K::Drop) && in_sec(x, bar_of(b)))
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
    // ドラムの位置 (ドロップ)
    let ratio = |name: &str, ok: &dyn Fn(f64) -> bool| {
        let v: Vec<f64> = stats::expand_hits(s, name)
            .iter()
            .map(|v| v.beat)
            .filter(|&b| in_drop(b))
            .collect();
        v.iter().filter(|&&b| ok(b)).count() as f64 / v.len().max(1) as f64
    };
    r.clap24 = ratio("clap", &|b| {
        let x = b.rem_euclid(4.0);
        (x - 1.0).abs() < 0.01 || (x - 3.0).abs() < 0.01
    });
    r.ohat_off = ratio("ohat", &|b| (b.rem_euclid(1.0) - 0.5).abs() < 0.01);
    let mut hat: BTreeMap<u32, u32> = BTreeMap::new();
    for v in stats::expand_hits(s, "hat") {
        *hat.entry(bar_of(v.beat)).or_default() += 1;
    }
    r.hat16 = drops
        .iter()
        .flat_map(|x| x.at..x.at + x.bars)
        .filter(|b| hat.get(b).is_some_and(|&n| n >= 12))
        .count() as f64
        / dbf;
    // ブレイク
    let kick = bars_of("kick");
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
    r.brk_theme = brk
        .iter()
        .filter(|x| (x.at..x.at + x.bars).any(|b| theme(&b)))
        .count() as f64
        / brk.len().max(1) as f64;
    // ドロップの直前の小節のスネアロール (16 分以下の間隔の連打が 4 つ以上)
    let snare = stats::expand_hits(s, "snare");
    let (mut pre, mut rolls) = (0.0, 0.0);
    for (i, x) in s.sections.iter().enumerate().skip(1) {
        if !real(&x) || s.sections[i - 1].kind == K::Drop {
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
    r
}

/// 本場との照合 (30 曲、同じ seed の uk-hardcore・eurobeat・tech-house と同じ指標。docs/genres/uplifting.md 11 章): 主題 (lead) は
/// 最初のブレイクより前に鳴らず (近い 3 つは 15 % 以上が前)、最後のドロップでは全小節、ブレイクはキック無しで鍵盤が主題を弾く、
/// ドロップはゲートの和音・4 つ打ち・2・4 拍のクラップ・裏のオープンハット・16 分のハット、ベースはキックの間、ドロップの前に
/// スネアロール、138 BPM 前後で短調が主、山は 7 割以上が 16 + 16 小節で 17 小節目から打楽器が足される (12 章)。`--nocapture` で
/// 値と旋法の分布を出す
#[test]
fn uplifting_source() {
    let n = 30;
    let gs = [
        Genre::Uplifting,
        Genre::UkHardcore,
        Genre::Eurobeat,
        Genre::TechHouse,
    ];
    let mut sums = vec![];
    // (16 + 16 小節の山の曲, そのうち 17 小節目から打楽器が足される曲, シェイカーも 17 小節目からの曲,
    //  前半 16 小節の全小節に 16 分のクローズドハット (12 打以上) がある曲, 17 小節目からライドが 8 分裏で鳴り前半に無い曲)
    let mut double = (0u32, 0u32, 0u32, 0u32, 0u32);
    for g in gs {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        let f = n as f64;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            if g == Genre::Uplifting {
                // 16 + 16 小節の山: 続けて鳴るドロップ。1 つ目はパーカッション (perc・shaker) 無し、2 つ目は perc が頭から、shaker も鳴る
                use crate::score::SectionKind;
                let bars = |t: &str, a: u32, e: u32| -> std::collections::BTreeSet<u32> {
                    stats::expand(&s, t)
                        .iter()
                        .map(|v| (v.beat / 4.0) as u32 + 1)
                        .filter(|b| (a..e).contains(b))
                        .collect()
                };
                if let Some(w) = s.sections.windows(2).find(|w| {
                    w[0].kind == SectionKind::Drop
                        && w[1].kind == SectionKind::Drop
                        && w[0].at + w[0].bars == w[1].at
                }) {
                    let (a, m, e) = (w[0].at, w[1].at, w[1].at + w[1].bars);
                    double.0 += 1;
                    let first = bars("perc", a, m).len() + bars("shaker", a, m).len();
                    // パーカッションは後半の頭から (ギャップ・キメの抜けを許して 4 分の 3 以上)、シェイカーは後半の主旋律の
                    // 最高音のブロックから
                    let perc = bars("perc", m, e).len() as u32 * 4 >= (e - m) * 3;
                    let shaker = !bars("shaker", m, e).is_empty();
                    double.1 += (first == 0 && perc && shaker) as u32;
                    double.2 += bars("shaker", m, e).contains(&m) as u32;
                    let mut hat = std::collections::BTreeMap::<u32, u32>::new();
                    for v in stats::expand_hits(&s, "hat") {
                        *hat.entry((v.beat / 4.0) as u32 + 1).or_default() += 1;
                    }
                    double.3 += (a..m).all(|b| hat.get(&b).is_some_and(|&n| n >= 12)) as u32;
                    let ride = stats::expand_hits(&s, "ride");
                    let off = ride.iter().all(|v| (v.beat.fract() - 0.5).abs() < 1e-6);
                    double.4 += (off
                        && bars("ride", a, m).is_empty()
                        && bars("ride", m, e).contains(&m)
                        && bars("ride", m, e).len() as u32 * 4 >= (e - m) * 3)
                        as u32;
                }
            }
            for (a, b) in [
                (&mut m.bpm, x.bpm),
                (&mut m.major, x.major),
                (&mut m.secs, x.secs),
                (&mut m.intro, x.intro),
                (&mut m.drops, x.drops),
                (&mut m.drop_len, x.drop_len),
                (&mut m.breaks, x.breaks),
                (&mut m.brk_len, x.brk_len),
                (&mut m.brk_kick, x.brk_kick),
                (&mut m.brk_theme, x.brk_theme),
                (&mut m.lead_pre, x.lead_pre),
                (&mut m.lead_first, x.lead_first),
                (&mut m.lead_last, x.lead_last),
                (&mut m.drop_npb, x.drop_npb),
                (&mut m.drop_dur, x.drop_dur),
                (&mut m.period, x.period),
                (&mut m.chords, x.chords),
                (&mut m.four, x.four),
                (&mut m.bass_on_kick, x.bass_on_kick),
                (&mut m.clap24, x.clap24),
                (&mut m.ohat_off, x.ohat_off),
                (&mut m.hat16, x.hat16),
                (&mut m.roll, x.roll),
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
    let (up, th) = (sums[0], sums[3]);
    // 近いジャンルのうち、雛形の宣言でブレイクがあり、その前にドロップの行がある型が重みの半分以上のもの (雛形の無いジャンルは
    // 含める)。uk-hardcore の型 1 (8 割) はイントロ → ヴァース → ブレイクダウンで初めて主題を出す (docs/genres/uk-hardcore.md 14 章)
    let early = |g: Genre| {
        let d = g.def();
        let total: f64 = d.form_templates.iter().map(|t| t.weight).sum();
        let w: f64 = d
            .form_templates
            .iter()
            .filter(|t| {
                let b = t.secs.iter().position(|x| x.part == Part::Break);
                let d = t.secs.iter().position(|x| x.part == Part::Drop);
                // ブレイクの行の無い型 (eurobeat の表。ブレイクより前を数えられない) は数えない
                d.is_some_and(|d| b.is_some_and(|b| d < b))
            })
            .map(|t| t.weight)
            .sum();
        w * 2.0 >= total
    };
    let near_pre = (1..gs.len())
        .filter(|&i| early(gs[i]))
        .map(|i| sums[i].lead_pre)
        .fold(f64::INFINITY, f64::min);
    let checks = [
        // 主題はブレイクダウンで初めて出る (前のドロップは和音・アルペジオ・ベース)。近いジャンルはブレイクの前から鳴る
        (
            "ブレイクの前の主題",
            up.lead_pre <= 0.01 && near_pre >= 0.15,
        ),
        // ブレイク明けの最後のドロップは主題が全小節
        ("最後のドロップの主題", up.lead_last >= 0.95),
        // ブレイクはキックが止まり、主題 (鍵盤) が鳴る
        ("ブレイク", up.brk_kick == 0.0 && up.brk_theme >= 0.9),
        // ドロップはゲートの和音が全小節
        ("ドロップの和音", up.chords >= 0.95),
        // ベースはキックの間 (8 分裏・16 分のローリング)
        (
            "ベースの位置",
            up.bass_on_kick <= 0.15 && up.bass_on_kick * 3.0 < th.bass_on_kick,
        ),
        // 4 つ打ち・2・4 拍のクラップ・裏のオープンハット・16 分のハット
        (
            "ドラム",
            up.four >= 0.9 && up.clap24 >= 0.7 && up.ohat_off >= 0.95 && up.hat16 >= 0.9,
        ),
        // ドロップの前のスネアロール
        ("スネアロール", up.roll >= 0.9),
        // 138 BPM 前後、短調が主
        (
            "テンポと調",
            (136.0..=140.0).contains(&up.bpm) && up.major <= 0.4,
        ),
        // 山は 16 + 16 小節が 7 割以上 (ユーザーの仕様。割合は憶測)、どれも前半 16 小節は 16 分のクローズドハットで押し、
        // 17 小節目から主軸のライド (8 分裏) とパーカッション・シェイカーが足される (13 章)
        (
            "16 + 16 小節の山",
            double.0 * 10 >= n as u32 * 7
                && double.1 == double.0
                && double.3 == double.0
                && double.4 == double.0,
        ),
    ];
    println!(
        "16 + 16 小節の山 {}/{n} 曲、17 小節目から打楽器 {} (シェイカーも 17 小節目から {})、前半に 16 分のハット {}、17 小節目からライド {}",
        double.0, double.1, double.2, double.3, double.4
    );
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {sums:?}");
}

/// リード・ベースの系統 (docs/genres/uplifting.md 15 章): リードは系統ごとの音量で同じフレーズのソロの RMS が今までの音
/// (supersaw) と ±1.5 dB 以内 (曲ごとに系統が替わっても大きさが揃う)。ベースの表の値は今までのベースの音量に掛ける倍率で、
/// 大きさは実際の譜面で見る `timbre_levels_matched` に任せる (`UpliftPluckBass` は `KNOWN_OFF`)。ここでは実際に鳴る音量
/// (ローリングの 0.27 × 倍率) の peak を見る。どちらも NaN なし・peak 0.9 未満
#[test]
fn uplifting_families_level() {
    use crate::compose::genre::uplifting::{BASSES, LEADS};
    use crate::compose::sound::{adsr, synth};
    use crate::score::Instrument;
    use crate::synth::{ModDst, ModRoute, ModSrc, Preset};
    let vel = |s: &mut crate::synth::SynthParams, d: f32| {
        s.mods.push(ModRoute {
            src: ModSrc::Velocity,
            dst: ModDst::Cutoff,
            depth: d,
        })
    };
    let solo = |inst: Instrument, vol: f32, notes: &str| {
        let mut x = one_score("{type: synth}", notes, 3);
        (x.tracks[0].inst, x.tracks[0].volume) = (inst, vol);
        crate::render(&x).unwrap().pcm
    };
    let bass_notes = ". 1,,:16 1,, 1,, . 1,, 1,, 1,, . 1,, 1,, 1,, . 1,, 1,, 1,, | . 1,, 1,, 1,, . 1,, 1,, 1,, . 1,, 1,, 1,, . 1,, 1,, 1,, | .:1";
    let old_lead = synth(Some(Preset::Supersaw), |s| {
        adsr(s, 0.005, 0.4, 0.75, 0.3);
        (s.voices, s.filter.cutoff, s.detune_shape) = (4, 6750.0, 1.45);
        vel(s, 0.5);
    });
    let cases: Vec<(Instrument, f32, Option<&Instrument>, &str)> = LEADS
        .iter()
        .map(|&(f, v)| (f(), v, Some(&old_lead), LEAD_PHRASE))
        .chain(
            BASSES
                .iter()
                .flatten()
                .map(|&(f, v)| (f(), 0.27 * v, None, bass_notes)),
        )
        .collect();
    let mut bad = vec![];
    for (inst, v, base, notes) in cases {
        let name = match &inst {
            Instrument::Synth(s) => format!("{:?}", s.preset),
            _ => unreachable!(),
        };
        let x = solo(inst, v, notes);
        let d = base.map_or(0.0, |b| rms_db(&x) - rms_db(&solo(b.clone(), 0.2, notes)));
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        println!("{name}: {d:+.2} dB / peak {peak:.2}");
        if d.abs() > 1.5 || peak >= 0.9 || !x.iter().all(|v| v.is_finite()) {
            bad.push(format!("{name}: {d:+.1} dB / peak {peak:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
