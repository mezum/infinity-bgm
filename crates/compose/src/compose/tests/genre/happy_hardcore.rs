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
        // 4 小節は構成の雛形に 4 小節の行がある (ビルド) ときだけ (docs/form_per_genre.md 12 章)
        let four = tpl_four(Genre::HappyHardcore);
        if s.sections[0].bars != 8
            || s.sections
                .iter()
                .any(|x| x.bars % 8 != 0 && !(four && x.bars == 4))
        {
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

/// 本場との照合の指標 (docs/genres/happy-hardcore.md 11・12 章)。30 曲の合計。breakbeat-hardcore の検査も使う
#[derive(Default)]
pub(super) struct Source {
    /// 長調系の曲 / 曲数
    pub(super) major: u32,
    pub(super) songs: u32,
    /// ヴァース・サビの小節 / そのうちブレイクビーツの層 (`brk`) が鳴る小節 / キックが 4 つ打ちの小節
    pub(super) groove_bars: u32,
    pub(super) brk_bars: u32,
    pub(super) four_bars: u32,
    /// ブレイクビーツ (`brk`) のある曲
    pub(super) brk_songs: u32,
    /// ヴァースの小節と、そのうちピアノ・ブレイクビーツが鳴る小節・キックが 4 つ打ちの小節
    pub(super) verse_bars: u32,
    pub(super) verse_pno: u32,
    pub(super) verse_brk: u32,
    pub(super) verse_four: u32,
    /// サビの小節と、そのうちピアノ・ブレイクビーツが鳴る小節・4 つ打ちだけ (ブレイクビーツ無し) の小節
    pub(super) drop_bars: u32,
    pub(super) drop_pno: u32,
    pub(super) drop_brk: u32,
    pub(super) drop_pure: u32,
    /// サビの小節のうち、4 つ打ちのキックの上にブレイクビーツの層が鳴る小節 (jcore はブレイクビーツでキックを替える)
    pub(super) drop_layer: u32,
    /// サビの直前のセクションの数と、その最後の小節にブレイクビーツ (フィル) があるもの
    pub(super) fills: u32,
    pub(super) fill_brk: u32,
    /// ピアノ (`chords`) の和音の発音: 拍の頭 / 8 分裏 / 16 分の裏
    pub(super) pno_on: [u32; 3],
    /// ピアノの鳴るヴァース・サビの小節と、そのうち 1 拍目に発音がある小節
    pub(super) pno_bars: u32,
    pub(super) pno_head: u32,
    /// 小節の頭でコードが変わる小節 (ピアノあり) と、そのうち 1 拍目に発音がある小節
    pub(super) chg: u32,
    pub(super) chg_head: u32,
    /// ヴァース・サビの 4 小節の組 (頭から) と、2 小節のループ (1≠2 かつ 1=3) の組・4 小節目が 2 小節目と違う組
    /// (発音の位置で比べる)
    pub(super) groups: u32,
    pub(super) two_bar: u32,
    pub(super) var4: u32,
    /// ピアノの小節ごとの音域 (最高音 - 最低音、単音を含む) の合計と小節数
    pub(super) pno_span: u32,
    pub(super) pno_span_bars: u32,
    /// ピアノの小節ごとの最高音 (MIDI) の合計と小節数: ヴァース / サビ
    pub(super) verse_top: i64,
    pub(super) verse_top_n: u32,
    pub(super) drop_top: i64,
    pub(super) drop_top_n: u32,
    /// ヴァース・サビの 8 小節の組 (頭から) と、そのうち 1〜3 小節目のコードが 5〜7 小節目と同じで 8 小節目だけ
    /// 4 小節目と違う組 (最終小節のターンアラウンド)
    pub(super) units: u32,
    pub(super) turn: u32,
    /// ベースの発音: 拍の頭 / 8 分裏 / 16 分の裏
    pub(super) bass_on: [u32; 3],
    /// サビの主旋律 (lead) の音数と小節数
    pub(super) lead_notes: u32,
    pub(super) lead_bars: u32,
    /// ブレイクの数と小節数、鍵盤 (keys) の鳴るブレイク
    pub(super) breaks: u32,
    pub(super) break_bars: u32,
    pub(super) break_keys: u32,
    /// スーパーソー (`supersaw`・`hard_saw_stab`) の鳴る曲 / レイヴ・スタブ (`house_organ`・`synth_brass`・
    /// `house_stab`) の鳴る曲 / fm4 を使う曲
    pub(super) saw_songs: u32,
    pub(super) rave_songs: u32,
    pub(super) fm_songs: u32,
}

impl Source {
    pub(super) fn add(&mut self, s: &crate::score::Score) {
        use crate::score::{Instrument, SectionKind as K};
        use crate::synth::Preset;
        use std::collections::{BTreeMap, HashMap, HashSet};
        self.songs += 1;
        self.major += (s.key[0].scale.semis(2) == 4) as u32;
        let bar_of = |b: f64| (b / 4.0) as u32 + 1;
        let bars_of = |name: &str| -> HashSet<u32> {
            crate::compose::stats::expand(s, name)
                .iter()
                .map(|e| bar_of(e.beat))
                .collect()
        };
        let (brk, pno, keys) = (bars_of("brk"), bars_of("chords"), bars_of("keys"));
        self.brk_songs += !brk.is_empty() as u32;
        let has = |ps: &[Preset]| {
            s.tracks.iter().any(|t| {
                !t.clips.is_empty()
                    && matches!(&t.inst, Instrument::Synth(x) if x.preset.is_some_and(|p| ps.contains(&p)))
            })
        };
        self.saw_songs += has(&[Preset::Supersaw, Preset::HardSawStab]) as u32;
        self.rave_songs += has(&[Preset::HouseOrgan, Preset::SynthBrass, Preset::HouseStab]) as u32;
        self.fm_songs += s
            .tracks
            .iter()
            .any(|t| matches!(&t.inst, Instrument::Plugin(p) if p.kind.name() == "fm4"))
            as u32;
        let lead = crate::compose::stats::expand(s, "lead");
        let mut kicks: HashMap<u32, Vec<f64>> = Default::default();
        for e in crate::compose::stats::expand(s, "kick") {
            kicks.entry(bar_of(e.beat)).or_default().push(e.beat % 4.0);
        }
        let four = |bar: u32| {
            let k = kicks.get(&bar).map_or(&[][..], |v| v.as_slice());
            k.len() == 4 && k.iter().all(|b| b.fract() == 0.0)
        };
        let pos = |b: f64| match ((b % 1.0) * 4.0).round() as u32 % 4 {
            0 => 0,
            2 => 1,
            _ => 2,
        };
        let in_kind = |b: f64, k: &[K]| {
            let bar = bar_of(b);
            s.sections
                .iter()
                .any(|x| k.contains(&x.kind) && (x.at..x.at + x.bars).contains(&bar))
        };
        let groove = [K::Verse, K::Drop];
        for (b, _, _) in crate::compose::stats::chord_hits(s, "chords") {
            if in_kind(b, &groove) {
                self.pno_on[pos(b)] += 1;
            }
        }
        // 小節ごとのピアノの発音の位置 (16 分) と音高 (和音は全部の音、単音を含む)
        let mut sig: BTreeMap<u32, Vec<u32>> = Default::default();
        let mut notes: HashMap<u32, Vec<i32>> = Default::default();
        for e in crate::compose::stats::expand(s, "chords") {
            let p = ((e.beat % 4.0) * 4.0).round() as u32;
            let v = sig.entry(bar_of(e.beat)).or_default();
            if !v.contains(&p) {
                v.push(p);
            }
            notes.entry(bar_of(e.beat)).or_default().push(e.midi);
        }
        for (b, _, v) in crate::compose::stats::chord_hits(s, "chords") {
            notes.entry(bar_of(b)).or_default().extend(v);
        }
        // 小節ごとのコード (根音と構成音の並び)
        let mut chords: HashMap<u32, Vec<(i32, Vec<i32>)>> = Default::default();
        for (bar, r, t, _) in crate::compose::stats::chord_seq(s) {
            chords.entry(bar).or_default().push((r, t));
        }
        for e in crate::compose::stats::expand(s, "bass") {
            if in_kind(e.beat, &groove) {
                self.bass_on[pos(e.beat)] += 1;
            }
        }
        for (i, x) in s.sections.iter().enumerate() {
            let r = x.at..x.at + x.bars;
            let count = |set: &HashSet<u32>| r.clone().filter(|b| set.contains(b)).count() as u32;
            match x.kind {
                K::Verse => {
                    self.verse_bars += x.bars;
                    self.verse_pno += count(&pno);
                    self.verse_brk += count(&brk);
                    self.verse_four += r.clone().filter(|&b| four(b)).count() as u32;
                }
                K::Drop => {
                    self.drop_bars += x.bars;
                    self.drop_pno += count(&pno);
                    self.drop_brk += count(&brk);
                    self.drop_pure +=
                        r.clone().filter(|&b| four(b) && !brk.contains(&b)).count() as u32;
                    self.drop_layer +=
                        r.clone().filter(|&b| four(b) && brk.contains(&b)).count() as u32;
                    self.lead_bars += x.bars;
                    self.lead_notes +=
                        lead.iter().filter(|e| r.contains(&bar_of(e.beat))).count() as u32;
                }
                K::Break => {
                    self.breaks += 1;
                    self.break_bars += x.bars;
                    self.break_keys += r.clone().any(|b| keys.contains(&b)) as u32;
                }
                _ => {}
            }
            if s.sections.get(i + 1).is_some_and(|n| n.kind == K::Drop) && x.kind != K::Drop {
                self.fills += 1;
                self.fill_brk += brk.contains(&(x.at + x.bars - 1)) as u32;
            }
            if !groove.contains(&x.kind) {
                continue;
            }
            for bar in r.clone() {
                self.groove_bars += 1;
                self.brk_bars += brk.contains(&bar) as u32;
                self.four_bars += four(bar) as u32;
                let Some(v) = sig.get(&bar) else { continue };
                self.pno_bars += 1;
                self.pno_head += v.contains(&0) as u32;
                let prev = chords.get(&(bar - 1)).and_then(|c| c.last());
                let cur = chords.get(&bar).and_then(|c| c.first());
                if prev.is_some() && cur.is_some() && prev != cur {
                    self.chg += 1;
                    self.chg_head += v.contains(&0) as u32;
                }
                let n = &notes[&bar];
                let (lo, hi) = (*n.iter().min().unwrap(), *n.iter().max().unwrap());
                self.pno_span += (hi - lo) as u32;
                self.pno_span_bars += 1;
                if x.kind == K::Drop {
                    (self.drop_top, self.drop_top_n) =
                        (self.drop_top + hi as i64, self.drop_top_n + 1);
                } else {
                    (self.verse_top, self.verse_top_n) =
                        (self.verse_top + hi as i64, self.verse_top_n + 1);
                }
            }
            let empty = vec![];
            let at = |b: u32| sig.get(&b).unwrap_or(&empty);
            for g in r.clone().step_by(4).filter(|&g| g + 4 <= x.at + x.bars) {
                if (g..g + 4).any(|b| !sig.contains_key(&b)) {
                    continue;
                }
                self.groups += 1;
                self.two_bar += (at(g) != at(g + 1) && at(g) == at(g + 2)) as u32;
                self.var4 += (at(g + 3) != at(g + 1)) as u32;
            }
            for u in r.clone().step_by(8).filter(|&u| u + 8 <= x.at + x.bars) {
                let c = |b: u32| chords.get(&b);
                self.units += 1;
                self.turn +=
                    ((0..3).all(|k| c(u + k) == c(u + 4 + k)) && c(u + 3) != c(u + 7)) as u32;
            }
        }
    }

    pub(super) fn f(a: u32, b: u32) -> f64 {
        a as f64 / b.max(1) as f64
    }

    pub(super) fn row(&self, name: &str) -> String {
        let f = Source::f;
        let on = |v: [u32; 3]| {
            let t = v.iter().sum::<u32>();
            format!("{:.2}/{:.2}/{:.2}", f(v[0], t), f(v[1], t), f(v[2], t))
        };
        format!(
            "{name}: 長調系 {:.2} | 4 つ打ち {:.2} | ブレイクビーツ 曲 {:.2} ヴァース {:.2} サビ {:.2} フィル {:.2} | \
             ヴァースの 4 つ打ち {:.2} | サビが 4 つ打ちだけ {:.2} 4 つ打ち + 層 {:.2} | スーパーソー {:.2} レイヴ・スタブ {:.2} fm4 {:.2} | \
             ピアノ ヴァース {:.2} サビ {:.2} | ピアノの発音 頭/8 分裏/16 分裏 {} | 1 拍目の着地 {:.2} 変わり目 {:.2} | \
             2 小節のループ {:.2} 4 小節目の変化 {:.2} | ピアノの音域 {:.1} 半音 | 最高音 ヴァース {:.1} サビ {:.1} | \
             ターンアラウンド {:.2} | ベースの発音 {} | サビの主旋律 {:.1} 音/小節 | ブレイク {} 個 平均 {:.1} 小節 鍵盤 {:.2}",
            f(self.major, self.songs),
            f(self.four_bars, self.groove_bars),
            f(self.brk_songs, self.songs),
            f(self.verse_brk, self.verse_bars),
            f(self.drop_brk, self.drop_bars),
            f(self.fill_brk, self.fills),
            f(self.verse_four, self.verse_bars),
            f(self.drop_pure, self.drop_bars),
            f(self.drop_layer, self.drop_bars),
            f(self.saw_songs, self.songs),
            f(self.rave_songs, self.songs),
            f(self.fm_songs, self.songs),
            f(self.verse_pno, self.verse_bars),
            f(self.drop_pno, self.drop_bars),
            on(self.pno_on),
            f(self.pno_head, self.pno_bars),
            f(self.chg_head, self.chg),
            f(self.two_bar, self.groups),
            f(self.var4, self.groups),
            f(self.pno_span, self.pno_span_bars),
            self.verse_top as f64 / self.verse_top_n.max(1) as f64,
            self.drop_top as f64 / self.drop_top_n.max(1) as f64,
            f(self.turn, self.units),
            on(self.bass_on),
            f(self.lead_notes, self.lead_bars),
            self.breaks,
            f(self.break_bars, self.breaks),
            f(self.break_keys, self.breaks),
        )
    }

    /// ジャンルの 30 曲の指標
    pub(super) fn of(g: Genre) -> Source {
        let mut m = Source::default();
        for seed in 1..=30 {
            m.add(&generate(g, seed, &Options::default()));
        }
        m
    }
}

/// 本場との照合とユーザーの仕様 (docs/genres/happy-hardcore.md 11・12 章、30 曲)。`--nocapture` で近いジャンルと同じ指標を出す。
/// happy-hardcore (90 年代後半): 4 つ打ちのキック (9 割以上)、ブレイクビーツは曲の 2〜4 割だけ (仕様 1) でヴァースとサビの前の
/// フィルに置き、サビには置かない (サビの 9 割以上が 4 つ打ちだけ)。長調系 8 割以上、ピアノがサビの 9 割・ヴァースの 7 割以上の
/// 小節で鳴る。ピアノ (仕様 2・3): 和音の発音の 6 割以上が拍の頭でない、どの小節も 1 拍目・コードの変わり目に着地 (9.5 割以上)、
/// 4 小節の組の 9 割以上が 2 小節のループで 4 小節目が変わる、8 小節の組の半分以上で最後の小節だけコードが変わる
/// (ターンアラウンド)、サビの最高音がヴァースより 4 半音以上高い。リード (仕様 4 の折衷): スーパーソーとレイヴ・スタブの
/// アクセントが 9 割以上の曲で鳴る。ベースは拍の頭に置かない (5 % 以下)。近いジャンルとは同じ指標で離れる: jcore は
/// ブレイクビーツでキックを替える (4 つ打ち 0.8 未満)、uk-hardcore・eurobeat・gabber はブレイクビーツが無く、ヴァースに
/// ピアノが無いか長調系が半分未満
#[test]
fn happy_hardcore_source() {
    let gs = [
        Genre::HappyHardcore,
        Genre::UkHardcore,
        Genre::JCore,
        Genre::Eurobeat,
        Genre::Gabber,
    ];
    let ms: Vec<Source> = gs.iter().map(|&g| Source::of(g)).collect();
    for (g, m) in gs.iter().zip(&ms) {
        println!("{}", m.row(&format!("{g:?}")));
    }
    let f = Source::f;
    let h = &ms[0];
    let mut bad = vec![];
    let checks = [
        ("4 つ打ち", f(h.four_bars, h.groove_bars) >= 0.9),
        (
            "ブレイクビーツの曲 2〜4 割",
            (0.2..=0.4).contains(&f(h.brk_songs, h.songs)),
        ),
        ("ヴァースのブレイクビーツ", h.verse_brk > 0),
        ("フィルのブレイクビーツ", h.fill_brk > 0),
        ("サビにブレイクビーツが無い", h.drop_brk == 0),
        ("サビが 4 つ打ちだけ", f(h.drop_pure, h.drop_bars) >= 0.9),
        ("長調系", f(h.major, h.songs) >= 0.8),
        ("サビのピアノ", f(h.drop_pno, h.drop_bars) >= 0.9),
        ("ヴァースのピアノ", f(h.verse_pno, h.verse_bars) >= 0.7),
        (
            "ピアノの裏・食い",
            1.0 - f(h.pno_on[0], h.pno_on.iter().sum()) >= 0.6,
        ),
        ("1 拍目の着地", f(h.pno_head, h.pno_bars) >= 0.95),
        ("コードの変わり目の着地", f(h.chg_head, h.chg) >= 0.95),
        ("2 小節のループ", f(h.two_bar, h.groups) >= 0.9),
        ("4 小節目の変化", f(h.var4, h.groups) >= 0.9),
        ("ターンアラウンド", f(h.turn, h.units) >= 0.5),
        (
            "サビの最高音",
            h.drop_top as f64 / h.drop_top_n.max(1) as f64
                - h.verse_top as f64 / h.verse_top_n.max(1) as f64
                >= 4.0,
        ),
        ("スーパーソー", f(h.saw_songs, h.songs) >= 0.9),
        (
            "レイヴ・スタブのアクセント",
            f(h.rave_songs, h.songs) >= 0.9,
        ),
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
