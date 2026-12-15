//! happy-hardcore 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 長調 8 割 (スケールの重みの短調 0.1 に余裕を見て)
    minor_max: 0.2,
    ..Limits::DEFAULT
};

/// ハッピーハードコアらしい形 (20 曲、docs/genres/happy-hardcore.md): 166〜176 BPM、2:00〜5:00、セットアップ 8 小節と
/// 8 小節単位のセクション。fm4 を使わない (jcore との違い)。キットは hardcore で、キックは 4 つ打ちのまま (jcore の
/// ブレイクビーツのキックの型を使わない。ブレイクビーツは上に重ねる層 `brk`: `happy_hardcore_source`)。サビ (ドロップ) のすべてにピアノのスタブ (chords) とスーパーソーのスタブ (stab) があり、最後のサビには
/// アルペジオとリードもある。ブレイクのある曲が 7 割以上。同じ seed で同じ譜面、書き出し → 読み込みで同じ
#[test]
fn happy_hardcore_shape() {
    use crate::score::{Instrument, Score, SectionKind as K};
    use crate::synth::DrumKit;
    let g = Genre::HappyHardcore;
    let mut bad = vec![];
    let mut brk = 0;
    let n = 20;
    for seed in 1..=n {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(166.0..=176.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        brk += s.sections.iter().any(|x| x.kind == K::Break) as u64;
        for t in &s.tracks {
            match &t.inst {
                Instrument::Plugin(p) if p.kind.name() == "fm4" => {
                    bad.push(format!("{seed}: {} が fm4", t.name))
                }
                Instrument::Drum(d) if t.name == "kick" && d.kit != DrumKit::Hardcore => {
                    bad.push(format!("{seed}: {} がキット {:?}", t.name, d.kit))
                }
                _ => {}
            }
        }
        let on = |name: &str, x: &crate::score::Section| {
            s.tracks.iter().filter(|t| t.name == name).any(|t| {
                t.clips
                    .iter()
                    .any(|c| c.param.is_none() && c.at.bar >= x.at && c.at.bar < x.at + x.bars)
            })
        };
        for d in s.sections.iter().filter(|x| x.kind == K::Drop) {
            for name in ["chords", "stab"] {
                if !on(name, d) {
                    bad.push(format!("{seed}: {} 小節のサビに {name} が無い", d.at));
                }
            }
        }
        let last = s.sections.iter().rfind(|x| x.kind == K::Drop).unwrap();
        for name in ["arp", "lead"] {
            if !on(name, last) {
                bad.push(format!("{seed}: 最後のサビに {name} が無い"));
            }
        }
        // キックはキットの 4 つ打ち (`four`) と展開の変わり目の型だけ (jcore のブレイクビーツの型は無い)
        if s.tracks
            .iter()
            .filter(|t| t.name == "kick")
            .flat_map(|t| &t.clips)
            .any(|c| c.clip.starts_with("jc_brk"))
        {
            bad.push(format!("{seed}: ブレイクビーツのキック"));
        }
        let y = s.to_yaml().unwrap();
        let back = Score::from_yaml(&y).unwrap();
        if back != s || back.to_yaml().unwrap() != y {
            bad.push(format!("{seed}: 譜面の往復で変わる"));
        }
    }
    println!("ブレイク {brk} / {n}");
    if brk * 10 < n * 7 {
        bad.push(format!("ブレイク {brk} / {n}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 決め手が計測に出ている (40 曲): 長調系の曲が 8 割以上、サビの小節のうちピアノのスタブ (chords) が鳴る小節が 8 割以上、
/// サビ・ヴァースのキックが 4 分の 4 つ打ち (1 小節 4 発、拍の頭) の小節が 9 割以上。`--nocapture` で値を出す
#[test]
fn happy_hardcore_character() {
    use crate::score::SectionKind as K;
    let g = Genre::HappyHardcore;
    let n = 40;
    let (mut major, mut drop_bars, mut piano_bars, mut kick_bars, mut four_bars) = (0, 0, 0, 0, 0);
    for seed in 1..=n {
        let s = generate(g, seed, &Options::default());
        major += (s.key[0].scale.semis(2) == 4) as u32;
        let chords: std::collections::HashSet<u32> = crate::compose::stats::expand(&s, "chords")
            .iter()
            .map(|e| (e.beat / 4.0) as u32 + 1)
            .collect();
        let mut kicks: std::collections::HashMap<u32, Vec<f64>> = Default::default();
        for e in crate::compose::stats::expand(&s, "kick") {
            kicks
                .entry((e.beat / 4.0) as u32 + 1)
                .or_default()
                .push(e.beat % 4.0);
        }
        for x in &s.sections {
            for bar in x.at..x.at + x.bars {
                if x.kind == K::Drop {
                    drop_bars += 1;
                    piano_bars += chords.contains(&bar) as u32;
                }
                if matches!(x.kind, K::Drop | K::Verse) {
                    kick_bars += 1;
                    let k = kicks.get(&bar).map_or(&[][..], |v| v.as_slice());
                    four_bars += (k.len() == 4 && k.iter().all(|b| b.fract() == 0.0)) as u32;
                }
            }
        }
    }
    let (maj, pno, four) = (
        major as f64 / n as f64,
        piano_bars as f64 / drop_bars as f64,
        four_bars as f64 / kick_bars as f64,
    );
    println!("長調系 {maj:.2}、サビのピアノ {pno:.2}、4 つ打ち {four:.2}");
    assert!(
        maj >= 0.8 && pno >= 0.8 && four >= 0.9,
        "長調系 {maj:.2}、サビのピアノ {pno:.2}、4 つ打ち {four:.2}"
    );
}

/// ハードコア系の共通の部品 (フーバー・スーパーソーのスタブ・キット hardcore) を単体で描画: NaN 無し・クリップしない
/// (peak 0.88 以下)・同じ役割の既存の音色と ±6 dB (フーバーは euro_lead、スタブは stab)。キット hardcore の
/// キットの部品は basic と ±5 dB (タム ±7 dB)、キックは gabber より余韻が短い (120 Hz 未満 -20 dB まで)
#[test]
fn happy_hardcore_parts() {
    use super::super::sound::{kick_feats, phrase};
    let mut bad = vec![];
    for (p, base) in [("hard_hoover", "euro_lead"), ("hard_saw_stab", "stab")] {
        let (x, xb) = (phrase(p, 0), phrase(base, 0));
        let (r, rb) = (rms_db(&x), rms_db(&xb));
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        println!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2}");
        if !x.iter().all(|v| v.is_finite()) || peak > 0.88 || (r - rb).abs() > 6.0 {
            bad.push(format!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2}"));
        }
    }
    let hit = |kind: &str, kit: &str| {
        let inst = format!("{{type: drum, kind: {kind}, kit: {kit}}}");
        render_one(&inst, "{ notes: \"x:1\" }", "1", "none", 2).pcm
    };
    // キットの各部品は basic と ±5 dB (タムは ±7 dB)。`new_sounds_sane` と同じ基準
    for kind in [
        "kick", "snare", "clap", "hat", "open_hat", "tom", "crash", "ride",
    ] {
        let x = hit(kind, "hardcore");
        let (r, rb) = (rms_db(&x), rms_db(&hit(kind, "basic")));
        let lim = if kind == "tom" { 7.0 } else { 5.0 };
        if !x.iter().all(|v| v.is_finite()) || (r - rb).abs() > lim {
            bad.push(format!(
                "キット hardcore の {kind}: RMS {r:.1} (basic {rb:.1})"
            ));
        }
    }
    let kick = |kit: &str| {
        let pcm = hit("kick", kit);
        let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        kick_feats(&mono)
    };
    let (h, gb) = (kick("hardcore"), kick("gabber"));
    println!(
        "キック hardcore 余韻 {:.0} ms / gabber {:.0} ms",
        h.low_t20, gb.low_t20
    );
    if h.low_t20 >= gb.low_t20 {
        bad.push(format!("余韻 {:.0} >= gabber {:.0}", h.low_t20, gb.low_t20));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標 (docs/genres/happy-hardcore.md 11 章)。30 曲の合計
#[derive(Default)]
struct Source {
    /// 長調系の曲 / 曲数
    major: u32,
    songs: u32,
    /// ヴァース・サビの小節 / そのうちブレイクビーツの層 (`brk`) が鳴る小節 / キックが 4 つ打ちの小節
    groove_bars: u32,
    brk_bars: u32,
    four_bars: u32,
    /// ヴァース・サビ・ブレイクの小節と、そのうちピアノのスタブ (`chords`) が鳴る小節
    verse_bars: u32,
    verse_pno: u32,
    drop_bars: u32,
    drop_pno: u32,
    /// ピアノのスタブの発音: 拍の頭 / 8 分裏 / 16 分の裏
    pno_on: [u32; 3],
    /// ピアノの和音の小節ごとの音域 (最高音 - 最低音、半音) の合計と小節数
    pno_span: u32,
    pno_span_bars: u32,
    /// ベースの発音: 拍の頭 / 8 分裏 / 16 分の裏
    bass_on: [u32; 3],
    /// サビの主旋律 (lead) の音数と小節数
    lead_notes: u32,
    lead_bars: u32,
    /// ブレイクの数と小節数、鍵盤 (keys) の鳴るブレイク
    breaks: u32,
    break_bars: u32,
    break_keys: u32,
}

impl Source {
    fn add(&mut self, s: &crate::score::Score) {
        use crate::score::SectionKind as K;
        use std::collections::{HashMap, HashSet};
        self.songs += 1;
        self.major += (s.key[0].scale.semis(2) == 4) as u32;
        let bars_of = |name: &str| -> HashSet<u32> {
            crate::compose::stats::expand(s, name)
                .iter()
                .map(|e| (e.beat / 4.0) as u32 + 1)
                .collect()
        };
        let (brk, pno, keys) = (bars_of("brk"), bars_of("chords"), bars_of("keys"));
        let lead = crate::compose::stats::expand(s, "lead");
        let mut kicks: HashMap<u32, Vec<f64>> = Default::default();
        for e in crate::compose::stats::expand(s, "kick") {
            kicks
                .entry((e.beat / 4.0) as u32 + 1)
                .or_default()
                .push(e.beat % 4.0);
        }
        let pos = |b: f64| match ((b % 1.0) * 4.0).round() as u32 % 4 {
            0 => 0,
            2 => 1,
            _ => 2,
        };
        let in_kind = |b: f64, k: &[K]| {
            let bar = (b / 4.0) as u32 + 1;
            s.sections
                .iter()
                .any(|x| k.contains(&x.kind) && (x.at..x.at + x.bars).contains(&bar))
        };
        let groove = [K::Verse, K::Drop];
        let mut span: HashMap<u32, (i32, i32)> = Default::default();
        for (b, _, v) in crate::compose::stats::chord_hits(s, "chords") {
            if !in_kind(b, &groove) {
                continue;
            }
            self.pno_on[pos(b)] += 1;
            let e = span
                .entry((b / 4.0) as u32 + 1)
                .or_insert((i32::MAX, i32::MIN));
            *e = (e.0.min(v[0]), e.1.max(*v.last().unwrap()));
        }
        for (lo, hi) in span.values() {
            self.pno_span += (hi - lo) as u32;
            self.pno_span_bars += 1;
        }
        for e in crate::compose::stats::expand(s, "bass") {
            if in_kind(e.beat, &groove) {
                self.bass_on[pos(e.beat)] += 1;
            }
        }
        for x in &s.sections {
            let r = x.at..x.at + x.bars;
            match x.kind {
                K::Verse => {
                    self.verse_bars += x.bars;
                    self.verse_pno += r.clone().filter(|b| pno.contains(b)).count() as u32;
                }
                K::Drop => {
                    self.drop_bars += x.bars;
                    self.drop_pno += r.clone().filter(|b| pno.contains(b)).count() as u32;
                    self.lead_bars += x.bars;
                    self.lead_notes += lead
                        .iter()
                        .filter(|e| r.contains(&((e.beat / 4.0) as u32 + 1)))
                        .count() as u32;
                }
                K::Break => {
                    self.breaks += 1;
                    self.break_bars += x.bars;
                    self.break_keys += r.clone().any(|b| keys.contains(&b)) as u32;
                }
                _ => {}
            }
            if groove.contains(&x.kind) {
                for bar in r {
                    self.groove_bars += 1;
                    self.brk_bars += brk.contains(&bar) as u32;
                    let k = kicks.get(&bar).map_or(&[][..], |v| v.as_slice());
                    self.four_bars += (k.len() == 4 && k.iter().all(|b| b.fract() == 0.0)) as u32;
                }
            }
        }
    }

    fn row(&self, name: &str) -> String {
        let f = |a: u32, b: u32| a as f64 / b.max(1) as f64;
        let on = |v: [u32; 3]| {
            let t = v.iter().sum::<u32>();
            format!("{:.2}/{:.2}/{:.2}", f(v[0], t), f(v[1], t), f(v[2], t))
        };
        format!(
            "{name}: 長調系 {:.2} | 4 つ打ち {:.2} | ブレイクビーツの層 {:.2} | ピアノ ヴァース {:.2} サビ {:.2} | \
             ピアノの発音 頭/8 分裏/16 分裏 {} | ピアノの音域 {:.1} 半音 | ベースの発音 {} | サビの主旋律 {:.1} 音/小節 | \
             ブレイク {} 個 平均 {:.1} 小節 鍵盤 {:.2}",
            f(self.major, self.songs),
            f(self.four_bars, self.groove_bars),
            f(self.brk_bars, self.groove_bars),
            f(self.verse_pno, self.verse_bars),
            f(self.drop_pno, self.drop_bars),
            on(self.pno_on),
            f(self.pno_span, self.pno_span_bars),
            on(self.bass_on),
            f(self.lead_notes, self.lead_bars),
            self.breaks,
            f(self.break_bars, self.breaks),
            f(self.break_keys, self.breaks),
        )
    }
}

/// 本場との照合 (docs/genres/happy-hardcore.md 11 章、30 曲)。`--nocapture` で近いジャンルと同じ指標を出す。
/// happy-hardcore: 4 つ打ちのキック (9 割以上) の上にブレイクビーツの層 (ヴァース・サビの小節の 45 % 以上。曲の 7 割に置く設計で実測 0.57)、長調系 8 割以上、
/// ピアノのスタブがサビの 9 割・ヴァースの 7 割以上の小節で鳴り、発音の 6 割以上が拍の頭でない (裏・16 分の食い)、
/// ベースは拍の頭に置かない (5 % 以下)。近いジャンルとは同じ指標で離れる: jcore はブレイクビーツでキックを替える
/// (4 つ打ち 0.8 未満)、uk-hardcore・eurobeat・gabber はブレイクビーツの層が無く、ヴァースにピアノが無いか長調系が半分未満
#[test]
fn happy_hardcore_source() {
    let gs = [
        Genre::HappyHardcore,
        Genre::UkHardcore,
        Genre::JCore,
        Genre::Eurobeat,
        Genre::Gabber,
    ];
    let mut ms = vec![];
    for g in gs {
        let mut m = Source::default();
        for seed in 1..=30 {
            m.add(&generate(g, seed, &Options::default()));
        }
        println!("{}", m.row(&format!("{g:?}")));
        ms.push(m);
    }
    let f = |a: u32, b: u32| a as f64 / b.max(1) as f64;
    let h = &ms[0];
    let mut bad = vec![];
    let off = 1.0 - f(h.pno_on[0], h.pno_on.iter().sum());
    let checks = [
        ("4 つ打ち", f(h.four_bars, h.groove_bars) >= 0.9),
        ("ブレイクビーツの層", f(h.brk_bars, h.groove_bars) >= 0.45),
        ("長調系", f(h.major, h.songs) >= 0.8),
        ("サビのピアノ", f(h.drop_pno, h.drop_bars) >= 0.9),
        ("ヴァースのピアノ", f(h.verse_pno, h.verse_bars) >= 0.7),
        ("ピアノの裏・食い", off >= 0.6),
        (
            "ベースの拍の頭",
            f(h.bass_on[0], h.bass_on.iter().sum()) <= 0.05,
        ),
    ];
    for (name, ok) in checks {
        if !ok {
            bad.push(format!("happy-hardcore の{name}"));
        }
    }
    for (g, m) in gs.iter().zip(&ms).skip(1) {
        let sep = if *g == Genre::JCore {
            f(m.four_bars, m.groove_bars) < 0.8
        } else {
            f(m.brk_bars, m.groove_bars) < 0.05
                && (f(m.verse_pno, m.verse_bars) < 0.2 || f(m.major, m.songs) < 0.5)
        };
        if !sep {
            bad.push(format!("{g:?} と同じ指標で離れていない"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
