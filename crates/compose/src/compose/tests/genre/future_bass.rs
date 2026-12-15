//! future-bass 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use crate::score::SectionKind as K;

pub(super) const LIMITS: Limits = Limits {
    // 短調 4 割・長調系 6 割の設計 + 余裕 (docs/new_genres.md N3.9)
    minor_max: 0.6,
    ..Limits::DEFAULT
};

/// `bar` を含むセクション
fn sec_of(s: &crate::score::Score, bar: u32) -> Option<&crate::score::Section> {
    s.sections
        .iter()
        .find(|x| (x.at..x.at + x.bars).contains(&bar))
}

/// キックの 1 小節の clip の配置 (小節, clip)
fn kick_bars(s: &crate::score::Score) -> Vec<(u32, String)> {
    let t = s.tracks.iter().find(|t| t.name == "kick").unwrap();
    t.clips
        .iter()
        .filter(|c| c.param.is_none())
        .flat_map(|c| (c.at.bar..c.at.bar + c.loops).map(move |b| (b, c.clip.clone())))
        .collect()
}

/// フューチャーベースの形 (20 曲、docs/genres/future-bass.md): 140〜152 BPM、2:00〜5:00。ドロップとヴァースはハーフタイム
/// (4 つ打ちのキック `four` が無い)、ビルド・セットアップ・イントロは 4 つ打ちのまま。和音のトラックはスーパーソーで、
/// ステップ型 LFO → 音量の深さがドロップで 0.5 以上・ヴァースで 0。ドロップに和音があり、パッドは無い。
/// ハーフタイムの区間にハットのロールがある。同じ seed で同じ譜面
#[test]
fn future_bass_shape() {
    let g = Genre::FutureBass;
    let mut bad = vec![];
    let mut rolls = 0;
    for seed in 1..=20 {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(140.0..=152.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if synth_name(&s, "chords").as_deref() != Some("Supersaw") {
            bad.push(format!("{seed}: chords が {:?}", synth_name(&s, "chords")));
        }
        for (bar, clip) in kick_bars(&s) {
            let Some(x) = sec_of(&s, bar) else { continue };
            let half = matches!(x.kind, K::Drop | K::Verse);
            let four = matches!(x.kind, K::Build | K::Setup | K::Intro);
            if half && clip == "four" {
                bad.push(format!("{seed}: {} の {bar} 小節が 4 つ打ち", x.name));
            }
            if four && clip != "four" && !clip.starts_with("acc_") && !clip.contains("four") {
                bad.push(format!("{seed}: {} の {bar} 小節が {clip}", x.name));
            }
        }
        let chords = s.tracks.iter().find(|t| t.name == "chords").unwrap();
        let pad = s.tracks.iter().find(|t| t.name == "pad").unwrap();
        let depth = chords
            .clips
            .iter()
            .find_map(|c| c.param.clone().filter(|p| p.starts_with("mods.")))
            .unwrap();
        // フェイクドロップ (谷の FakeBuild) はドラムだけの別の型なので除く
        for d in s
            .sections
            .iter()
            .filter(|x| x.kind == K::Drop && !x.name.contains("fake"))
        {
            if !chords
                .clips
                .iter()
                .any(|c| c.param.is_none() && (d.at..d.at + 2).contains(&c.at.bar))
            {
                bad.push(format!("{seed}: ドロップ {} に和音が無い", d.at));
            }
            if pad
                .clips
                .iter()
                .any(|c| c.param.is_none() && c.at.bar == d.at)
            {
                bad.push(format!("{seed}: ドロップ {} にパッド", d.at));
            }
            match auto_at(&s, "chords", &depth, d.at) {
                Some((v, _)) if v >= 0.5 => {}
                x => bad.push(format!("{seed}: ドロップ {} のうねり {x:?}", d.at)),
            }
        }
        for v in s.sections.iter().filter(|x| x.kind == K::Verse) {
            if auto_at(&s, "chords", &depth, v.at).is_some_and(|x| x.0 > 0.0) {
                bad.push(format!("{seed}: ヴァース {} でうねる", v.at));
            }
        }
        let hat = s.tracks.iter().find(|t| t.name == "hat").unwrap();
        rolls += hat
            .clips
            .iter()
            .filter(|c| c.param.is_none() && c.clip.starts_with("roll_"))
            .count();
    }
    if rolls < 20 {
        bad.push(format!("ハットのロール {rolls}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ドロップの和音の 1 発の音の数の平均。音の数は clip の和音のトークンから数える
fn drop_voices(s: &crate::score::Score) -> f64 {
    use crate::score::Token;
    let t = s.tracks.iter().find(|t| t.name == "chords").unwrap();
    let drops: Vec<(u32, u32)> = s
        .sections
        .iter()
        .filter(|x| x.kind == K::Drop)
        .map(|x| (x.at, x.at + x.bars))
        .collect();
    let (mut hits, mut notes) = (0usize, 0usize);
    for c in t.clips.iter().filter(|c| c.param.is_none()) {
        if !drops.iter().any(|&(a, e)| (a..e).contains(&c.at.bar)) {
            continue;
        }
        let Some(seq) = &s.clips[&c.clip].notes else {
            continue;
        };
        for tok in &seq.0 {
            if let Token::Note { pitches, .. } = tok {
                hits += c.loops as usize;
                notes += pitches.len() * c.loops as usize;
            }
        }
    }
    notes as f64 / hits.max(1) as f64
}

/// 和音のトラックの発音ごとの (頭, 長さ, 一番上の音 (MIDI))。和音の k 番目の音だけにした譜面を k ごとに展開して
/// 同じ頭の音の最大を取る
fn chord_tops(s: &crate::score::Score) -> Vec<(f64, f64, i32)> {
    use crate::score::Token;
    let names: std::collections::BTreeSet<String> = s
        .tracks
        .iter()
        .filter(|t| t.name == "chords")
        .flat_map(|t| {
            t.clips
                .iter()
                .filter(|c| c.param.is_none())
                .map(|c| c.clip.clone())
        })
        .collect();
    let mut top: std::collections::BTreeMap<i64, (f64, f64, i32)> = Default::default();
    for k in 0..6 {
        let mut x = s.clone();
        for n in &names {
            if let Some(seq) = x.clips.get_mut(n).and_then(|c| c.notes.as_mut()) {
                for tok in &mut seq.0 {
                    if let Token::Note { pitches, .. } = tok {
                        let p = pitches[k.min(pitches.len() - 1)];
                        *pitches = vec![p];
                    }
                }
            }
        }
        for e in crate::compose::stats::expand(&x, "chords") {
            let key = (e.beat * 48.0).round() as i64;
            let v = top.entry(key).or_insert((e.beat, e.dur, e.midi));
            v.2 = v.2.max(e.midi);
        }
    }
    top.into_values().collect()
}

/// 和音のトラックのうねりの深さ (dB): ドロップの値のステップ型 LFO で 1 和音を 2 小節伸ばしてソロで描画し、
/// 2 小節目の 32 分ごとの RMS (dB) の隣り合う差の平均 (周期的な刻み・うねりほど大きい。減衰だけなら小さい)。
/// あわせて 1 小節目の音の帯域 (`hit_feats`)
fn chord_wobble(s: &crate::score::Score) -> (f64, Hit) {
    let mut x = s.clone();
    let depth = x
        .tracks
        .iter()
        .find(|t| t.name == "chords")
        .unwrap()
        .clips
        .iter()
        .find_map(|c| c.param.clone().filter(|p| p.starts_with("mods.")));
    if let Some(param) = depth {
        let d = x
            .sections
            .iter()
            .find(|y| y.kind == K::Drop)
            .and_then(|y| auto_at(s, "chords", &param, y.at))
            .map_or(0.0, |v| v.0);
        let i: usize = param
            .trim_start_matches("mods.")
            .trim_end_matches(".depth")
            .parse()
            .unwrap();
        let t = x.tracks.iter_mut().find(|t| t.name == "chords").unwrap();
        if let crate::score::Instrument::Synth(p) = &mut t.inst {
            p.mods[i].depth = d;
        }
    }
    let pcm = solo_pcm(
        &x,
        "chords",
        "[1 3 5 7]:1 | [1 3 5 7]:1 | .:1",
        Follow::Chord,
        0,
    )
    .unwrap();
    let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    // 1/48 拍の窓の RMS (dB、最大の -40 dB で下を切る) から 1 拍の移動平均 (減衰・サイドチェインの無い全体の形) を
    // 引いた残りの RMS
    let bar = (4.0 * 60.0 / 145.0 * 48000.0) as usize;
    let w = bar / 192;
    let db: Vec<f64> = mono[bar..2 * bar]
        .chunks(w)
        .filter(|c| c.len() == w)
        .map(|c| 10.0 * (c.iter().map(|&v| (v * v) as f64).sum::<f64>() / w as f64 + 1e-12).log10())
        .collect();
    let top = db.iter().copied().fold(f64::MIN, f64::max);
    let db: Vec<f64> = db.iter().map(|&x| x.max(top - 40.0)).collect();
    let (h, n) = (24, db.len());
    let res: Vec<f64> = (h..n - h)
        .map(|i| db[i] - db[i - h..i + h].iter().sum::<f64>() / (2 * h) as f64)
        .collect();
    let wob = (res.iter().map(|x| x * x).sum::<f64>() / res.len() as f64).sqrt();
    (wob, hit_feats(&pcm[..2 * bar]))
}

/// 決め手が計測に出ている (30 曲、同じ seed の melodicdubstep と比べる。`--nocapture` で値を出す):
/// 長調系の曲が melodicdubstep より多く 5 割以上、和音の声部が平均 4 以上、和音のトラックのうねりの深さが melodicdubstep の
/// 3 倍以上。**ドロップの旋律を和音が担う**: 主旋律の発音のうち、和音の上の音が同じ音 (音名) で鳴っている割合が 0.6 以上で
/// melodicdubstep の 2 倍以上 (2026-12-16 に「和音が鳴っている拍の割合」から置き換えた。ユーザーの言葉「和音が鳴り続けて
/// いる、というのはメロディが和音で構成され続けているという意味で、休符なしで鳴り続けるという意味じゃない」。
/// docs/genres/future-bass.md 11.6)
#[test]
fn future_bass_character() {
    let n = 30;
    let mut v = [[0.0; 5]; 2];
    for (i, g) in [Genre::FutureBass, Genre::MelodicDubstep]
        .into_iter()
        .enumerate()
    {
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            let voices = drop_voices(&s);
            let mut r = DropRhythm::default();
            r.add(&s);
            let major = matches!(s.key[0].scale.semis(2), 4) as u32 as f64;
            let (wob, h) = chord_wobble(&s);
            for (a, b) in v[i]
                .iter_mut()
                .zip([major, voices, r.carry(), wob, h.centroid])
            {
                *a += b / n as f64;
            }
        }
    }
    let [f, d] = v;
    println!(
        "長調系 {:.2} / {:.2}、ドロップの和音の声部 {:.2} / {:.2}、旋律を和音が担う {:.2} / {:.2}、うねり {:.2} / {:.2} dB、和音の重心 {:.0} / {:.0} Hz (future-bass / melodic-dubstep)",
        f[0], d[0], f[1], d[1], f[2], d[2], f[3], d[3], f[4], d[4]
    );
    let mut bad = vec![];
    if f[0] < 0.5 || f[0] <= d[0] {
        bad.push(format!("長調系 {:.2} (dubstep {:.2})", f[0], d[0]));
    }
    if f[1] < 4.0 {
        bad.push(format!("声部 {:.2}", f[1]));
    }
    if f[2] < 0.6 || f[2] < d[2] * 2.0 {
        bad.push(format!(
            "旋律を和音が担う {:.2} (dubstep {:.2})",
            f[2], d[2]
        ));
    }
    if f[3] < d[3] * 3.0 {
        bad.push(format!("うねり {:.2} dB (dubstep {:.2})", f[3], d[3]));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ドロップの和音のリズム (16 分の格子)。和音の発音と、ステップ型 LFO → 音量の刻み (段の移りが速い型で、
/// ドロップの深さが 0.5 以上のとき) を合わせた「聞こえる打点」で数える
#[derive(Default, Debug)]
struct DropRhythm {
    /// 小節の中の位置 (16 分) ごとの打点の数
    hist: [usize; 16],
    /// 隣り合う打点の間隔 (16 分) の数
    gaps: std::collections::BTreeMap<u32, usize>,
    /// 1 小節の打点の型 (16 文字) ごとの小節数
    bars: std::collections::BTreeMap<String, usize>,
    /// 鳴っている塊の長さ (16 分) の合計と数
    len: (usize, usize),
    /// ベースの打点の数と、そのうち和音の打点と同じ位置の数。和音の打点のうちベースと同じ位置の数
    bass: (usize, usize, usize),
    /// ドロップのキックの clip
    kicks: std::collections::BTreeMap<String, usize>,
    /// 和音の音の長さ (16 分、譜面の音符) ごとの数
    lens: std::collections::BTreeMap<u32, usize>,
    /// 和音が鳴っていない 16 分の数と全体
    rest: (usize, usize),
    /// 主旋律の発音の数と、そのうち和音の上の音が同じ音名で鳴っている数
    carry: (usize, usize),
    /// ドロップの小節の数、和音の上の音が小節の中で 2 つ以上の高さを取る小節の数、主旋律があって和音が 1 音も
    /// 担っていない (単音のリードだけの) 小節の数
    line: (usize, usize, usize),
}

impl DropRhythm {
    fn add(&mut self, s: &crate::score::Score) {
        use crate::score::Instrument;
        let t = s.tracks.iter().find(|t| t.name == "chords").unwrap();
        let gate = match &t.inst {
            Instrument::Synth(p) => p
                .mods
                .iter()
                .position(|m| {
                    m.src == crate::synth::ModSrc::Step && m.dst == crate::synth::ModDst::Amp
                })
                .filter(|_| p.step.glide < 0.5)
                .map(|i| (format!("mods.{i}.depth"), p.step.clone())),
            _ => None,
        };
        let ev = crate::compose::stats::expand(s, "chords");
        let bass = crate::compose::stats::expand(s, "bass");
        let tops = chord_tops(s);
        let mel = crate::compose::stats::expand(s, "lead");
        for x in s
            .sections
            .iter()
            .filter(|x| x.kind == K::Drop && !x.name.contains("fake"))
        {
            let depth = gate
                .as_ref()
                .and_then(|(prm, _)| auto_at(s, "chords", prm, x.at))
                .map_or(0.0, |v| v.0);
            let n = x.bars as usize * 16;
            let t0 = (x.at - 1) as f64 * 4.0;
            let mut on = vec![false; n];
            let mut onset = vec![false; n];
            let mut bon = vec![false; n];
            for i in 0..n {
                let t = t0 + i as f64 * 0.25;
                let open = match &gate {
                    Some((_, st)) if depth >= 0.5 => {
                        let k =
                            ((t + 1e-6) / st.rate as f64).floor() as usize % st.len.max(1) as usize;
                        1.0 + depth as f64 * st.values[k] as f64 > 0.5
                    }
                    _ => true,
                };
                let sounding = ev
                    .iter()
                    .any(|e| e.beat <= t + 1e-6 && t + 1e-6 < e.beat + e.dur);
                let hit = ev.iter().any(|e| (e.beat - t).abs() < 1e-6);
                on[i] = sounding && open;
                onset[i] = on[i] && (hit || i == 0 || !on[i - 1]);
                bon[i] = bass.iter().any(|e| (e.beat - t).abs() < 1e-6);
            }
            let idx: Vec<usize> = (0..n).filter(|&i| onset[i]).collect();
            for w in idx.windows(2) {
                *self.gaps.entry((w[1] - w[0]) as u32).or_default() += 1;
            }
            for b in 0..x.bars as usize {
                let pat: String = (0..16)
                    .map(|j| if onset[b * 16 + j] { 'x' } else { '.' })
                    .collect();
                *self.bars.entry(pat).or_default() += 1;
            }
            for &i in &idx {
                self.hist[i % 16] += 1;
                let run = (i..n)
                    .take_while(|&j| on[j] && (j == i || !onset[j]))
                    .count();
                self.len.0 += run;
                self.len.1 += 1;
                if bon[i] {
                    self.bass.2 += 1;
                }
            }
            for i in 0..n {
                if bon[i] {
                    self.bass.0 += 1;
                    if onset[i] {
                        self.bass.1 += 1;
                    }
                }
            }
            self.rest.0 += on.iter().filter(|&&x| !x).count();
            self.rest.1 += n;
            let (ta, te) = (t0, t0 + x.bars as f64 * 4.0);
            for e in ev
                .iter()
                .filter(|e| e.beat >= ta - 1e-6 && e.beat < te - 1e-6)
            {
                *self.lens.entry((e.dur * 4.0).round() as u32).or_default() += 1;
            }
            for b in 0..x.bars {
                let (ba, be) = (t0 + b as f64 * 4.0, t0 + b as f64 * 4.0 + 4.0);
                let hs: std::collections::BTreeSet<i32> = tops
                    .iter()
                    .filter(|h| h.0 >= ba - 1e-6 && h.0 < be - 1e-6)
                    .map(|h| h.2)
                    .collect();
                let ms: Vec<_> = mel
                    .iter()
                    .filter(|m| m.beat >= ba - 1e-6 && m.beat < be - 1e-6)
                    .collect();
                let carried = ms
                    .iter()
                    .filter(|m| {
                        tops.iter().any(|h| {
                            h.0 <= m.beat + 1e-6
                                && m.beat + 1e-6 < h.0 + h.1
                                && (h.2 - m.midi).rem_euclid(12) == 0
                        })
                    })
                    .count();
                self.carry.0 += ms.len();
                self.carry.1 += carried;
                self.line.0 += 1;
                self.line.1 += (hs.len() >= 2) as usize;
                self.line.2 += (!ms.is_empty() && carried == 0) as usize;
            }
            let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
            for c in kick
                .clips
                .iter()
                .filter(|c| c.param.is_none() && (x.at..x.at + x.bars).contains(&c.at.bar))
            {
                *self.kicks.entry(c.clip.clone()).or_default() += c.loops as usize;
            }
        }
    }

    /// 主旋律の発音のうち、和音の上の音が同じ音名で鳴っている割合
    fn carry(&self) -> f64 {
        self.carry.1 as f64 / self.carry.0.max(1) as f64
    }

    /// 和音の上の音が小節の中で動く小節の割合
    fn line(&self) -> f64 {
        self.line.1 as f64 / self.line.0.max(1) as f64
    }

    /// 単音のリードだけが旋律を担う小節の割合
    fn mono(&self) -> f64 {
        self.line.2 as f64 / self.line.0.max(1) as f64
    }

    /// 和音が鳴っていない 16 分の割合
    fn rests(&self) -> f64 {
        self.rest.0 as f64 / self.rest.1.max(1) as f64
    }

    /// 付点の間隔 (3・6 の 16 分) の割合
    fn dotted(&self) -> f64 {
        let all: usize = self.gaps.values().sum();
        let d = self.gaps.get(&3).unwrap_or(&0) + self.gaps.get(&6).unwrap_or(&0);
        d as f64 / all.max(1) as f64
    }

    /// 1 小節あたりの付点の間隔の数
    fn dotted_per_bar(&self) -> f64 {
        let d = self.gaps.get(&3).unwrap_or(&0) + self.gaps.get(&6).unwrap_or(&0);
        d as f64 / self.bars.values().sum::<usize>().max(1) as f64
    }

    /// 最も多い 1 小節の型の割合
    fn top(&self) -> f64 {
        let all: usize = self.bars.values().sum();
        *self.bars.values().max().unwrap_or(&0) as f64 / all.max(1) as f64
    }

    /// 8 分の格子 (偶数番目の 16 分) だけの小節の割合
    fn straight(&self) -> f64 {
        let all: usize = self.bars.values().sum();
        let s: usize = self
            .bars
            .iter()
            .filter(|(p, _)| p.char_indices().all(|(i, c)| c == '.' || i % 2 == 0))
            .map(|x| x.1)
            .sum();
        s as f64 / all.max(1) as f64
    }

    fn report(&self, name: &str) -> String {
        let all: usize = self.bars.values().sum();
        let mut top: Vec<(&String, &usize)> = self.bars.iter().collect();
        top.sort_by(|a, b| b.1.cmp(a.1));
        let gaps: usize = self.gaps.values().sum();
        format!(
            "{name}: 位置 {:?}\n  間隔 {:?} (全 {gaps})\n  付点の間隔 {:.2} (1 小節に {:.2})、8 分の格子だけの小節 {:.2}、型 {} 種 (最多 {:.2}: {})、塊の長さ {:.2} (16 分)\n  ベースの打点のうち和音と同じ {:.2}、和音の打点のうちベースと同じ {:.2}\n  旋律を和音が担う {:.2}、上の音が動く小節 {:.2}、単音のリードだけの小節 {:.2}、休符 {:.2}、音の長さ {:?}\n  上位の型 {:?}\n  キック {:?}",
            self.hist,
            self.gaps,
            self.dotted(),
            self.dotted_per_bar(),
            self.straight(),
            self.bars.len(),
            *top[0].1 as f64 / all as f64,
            top[0].0,
            self.len.0 as f64 / self.len.1.max(1) as f64,
            self.bass.1 as f64 / self.bass.0.max(1) as f64,
            self.bass.2 as f64 / self.len.1.max(1) as f64,
            self.carry(),
            self.line(),
            self.mono(),
            self.rests(),
            self.lens,
            &top[..top.len().min(6)],
            self.kicks
        )
    }
}

/// ドロップの和音のリズム (seed 1〜30、`--nocapture` で値を出す。docs/genres/future-bass.md 11 章): 打点の間隔の 5 割以上が
/// 付点 (3・6 の 16 分)、8 分の格子だけの小節が 3.5 割以下、1 小節の型が 6 種以上で最多が 3 割以下、ベースの打点の
/// 9 割以上が和音の打点と同じ位置。1 小節あたりの付点の間隔の数が trap の 1.5 倍以上・melodic-dubstep の 5 倍以上。
/// 伸ばさずに刻む: 和音の休符が 1〜4 割。旋律を和音が担う: 主旋律の発音の 6 割以上で和音の上の音が同じ音名 (trap・
/// melodic-dubstep の 3 倍以上)、上の音が小節の中で動く小節が 8 割以上、単音のリードだけの小節が 1 割以下
#[test]
fn future_bass_drop_rhythm() {
    let mut out = vec![];
    let mut r = vec![];
    for g in [Genre::FutureBass, Genre::Trap, Genre::MelodicDubstep] {
        let mut x = DropRhythm::default();
        for seed in 1..=30 {
            x.add(&generate(g, seed, &Options::default()));
        }
        out.push(x.report(&format!("{g:?}")));
        r.push(x);
    }
    println!("{}", out.join("\n"));
    let [f, t, d] = &r[..] else { unreachable!() };
    let mut bad = vec![];
    if f.dotted() < 0.5 {
        bad.push(format!("付点の間隔 {:.2}", f.dotted()));
    }
    if f.straight() > 0.35 {
        bad.push(format!("8 分の格子だけの小節 {:.2}", f.straight()));
    }
    if f.bars.len() < 6 || f.top() > 0.3 {
        bad.push(format!("型 {} 種、最多 {:.2}", f.bars.len(), f.top()));
    }
    let bass = f.bass.1 as f64 / f.bass.0.max(1) as f64;
    if bass < 0.9 {
        bad.push(format!("ベースの打点のうち和音と同じ {bass:.2}"));
    }
    if f.dotted_per_bar() < 1.5 * t.dotted_per_bar()
        || f.dotted_per_bar() < 5.0 * d.dotted_per_bar()
    {
        bad.push(format!(
            "1 小節の付点 {:.2} (trap {:.2}、melodic-dubstep {:.2})",
            f.dotted_per_bar(),
            t.dotted_per_bar(),
            d.dotted_per_bar()
        ));
    }
    if !(0.1..=0.4).contains(&f.rests()) {
        bad.push(format!("休符 {:.2}", f.rests()));
    }
    if f.carry() < 0.6 || f.carry() < 3.0 * t.carry() || f.carry() < 3.0 * d.carry() {
        bad.push(format!(
            "旋律を和音が担う {:.2} (trap {:.2}、melodic-dubstep {:.2})",
            f.carry(),
            t.carry(),
            d.carry()
        ));
    }
    if f.line() < 0.8 || f.mono() > 0.1 {
        bad.push(format!(
            "上の音が動く小節 {:.2}、単音のリードだけの小節 {:.2}",
            f.line(),
            f.mono()
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
