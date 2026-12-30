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
/// (4 つ打ちのキック `four` が無い)、ビルドは 4 つ打ちのまま、セットアップ・イントロ・アウトロにキックは無い (issue #7・#9)。和音のトラックはスーパーソーで、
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
            let four = x.kind == K::Build;
            if matches!(x.kind, K::Setup | K::Intro | K::Outro) {
                bad.push(format!("{seed}: {} の {bar} 小節にキック {clip}", x.name));
            }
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
        for d in s.sections.iter().filter(|x| x.kind == K::Drop) {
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
            .filter(|c| c.param.is_none() && c.clip.starts_with("fbr_"))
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

/// melodic-dubstep のドロップの和音はスーパーソーの白玉の壁 `wall` が担う (鍵盤の `chords` はドロップに無い。
/// docs/genres/melodic-dubstep.md 2 章) ので、比べるときは `wall` を `chords` として読む。ほかのジャンルはそのまま
fn drop_chords(mut s: crate::score::Score) -> crate::score::Score {
    if s.tracks.iter().any(|t| t.name == "wall") {
        s.tracks.retain(|t| t.name != "chords");
        for t in s.tracks.iter_mut().filter(|t| t.name == "wall") {
            t.name = "chords".into();
        }
    }
    s
}

/// 決め手が計測に出ている (30 曲、同じ seed の melodicdubstep と比べる。`--nocapture` で値を出す):
/// 長調系の曲が melodicdubstep より多く 5 割以上、和音の声部が平均 4 以上、和音のトラックのうねりの深さが melodicdubstep の
/// 2 倍以上 (melodicdubstep はドロップの壁 `wall` を和音として読む)。**ドロップの旋律を和音が担う**: 主旋律の発音のうち、和音の上の音が同じ音 (音名) で鳴っている割合が 0.6 以上で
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
            let s = drop_chords(generate(g, seed, &Options::default()));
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
    // melodic-dubstep の和音は LFO の無いスーパーソーの白玉 (残りはユニゾンのデチューンのうなり。2026-12-16 に 3 倍から
    // 2 倍に。docs/genres/melodic-dubstep.md 2 章)
    if f[3] < d[3] * 2.0 {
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
        for x in s.sections.iter().filter(|x| x.kind == K::Drop) {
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

/// ドロップの和音のリズム (seed 1〜30、`--nocapture` で値を出す。docs/genres/future-bass.md 11 章): 8 分の格子だけの小節が
/// 3.5 割以下、ベースの打点の
/// 9 割以上が和音の打点と同じ位置。1 小節あたりの付点の間隔の数が trap の 1.5 倍以上・melodic-dubstep の 5 倍以上
/// (2026-12-18 に主な型を 4+4+3+3+2 にしたので、付点の割合と型の種類の基準は外し、`future_bass_main_rhythm` が型を見張る。20 章)。
/// 伸ばさずに刻む: 和音の休符が 6〜8 割 (主な型は 1 小節に 16 分 5 つだけ鳴るので 0.69。28 章)。旋律を和音が担う: 主旋律の発音の 6 割以上で和音の上の音が同じ音名 (trap の
/// 3 倍以上)、上の音が小節の中で動く小節が 8 割以上で melodic-dubstep (白玉の壁 `wall`) より 0.5 以上多い、単音のリードだけの小節が 1 割以下
#[test]
fn future_bass_drop_rhythm() {
    let mut out = vec![];
    let mut r = vec![];
    for g in [Genre::FutureBass, Genre::Trap, Genre::MelodicDubstep] {
        let mut x = DropRhythm::default();
        for seed in 1..=30 {
            x.add(&drop_chords(generate(g, seed, &Options::default())));
        }
        out.push(x.report(&format!("{g:?}")));
        r.push(x);
    }
    println!("{}", out.join("\n"));
    let [f, t, d] = &r[..] else { unreachable!() };
    let mut bad = vec![];
    if f.straight() > 0.35 {
        bad.push(format!("8 分の格子だけの小節 {:.2}", f.straight()));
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
    if !(0.6..=0.8).contains(&f.rests()) {
        bad.push(format!("休符 {:.2}", f.rests()));
    }
    // melodic-dubstep の和音は白玉の壁 (上の音が小節の中で動かない) なので、旋律を和音が担うかは trap とだけ比べ、
    // melodic-dubstep とは「上の音が動く小節」の差で比べる (docs/genres/melodic-dubstep.md 2 章)
    if f.carry() < 0.6 || f.carry() < 3.0 * t.carry() || f.line() < d.line() + 0.5 {
        bad.push(format!(
            "旋律を和音が担う {:.2} (trap {:.2})、上の音が動く小節 {:.2} (melodic-dubstep {:.2})",
            f.carry(),
            t.carry(),
            f.line(),
            d.line()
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

/// ドロップの主なリズム (ユーザーの指摘 2026-12-18、docs/genres/future-bass.md 20 章。seed 1〜30、`--nocapture` で値を出す):
/// 和音・ベース・主旋律の 1 小節の発音の型 (16 分) で `x...x...x..x..x.` (4+4+3+3+2) がいちばん多く、和音とベースは 5 割以上、
/// 主旋律は 3 割以上。崩し (句の終わり・主旋律の動き) があり、どれも 9 割以下。スネア・クラップはドロップで 3 拍目の頭だけ
/// (8 小節の句の終わり・区間の最後の小節の、3 拍目からのロールは除く)。
/// キック (ヴァース・ドロップ。ユーザーの指摘 2026-12-18、20.7): 連打の小節を除き、9 割以上が主旋律の発音 (主旋律の無い小節は
/// 和音、それも無ければ主な型) と同じ 16 分。どの小節も 1 拍目にあり、3 拍目の頭 (スネア) は 2 % 以下、1 小節 3.3 個以下 (合わせる前は 3.1〜3.3 個)
#[test]
fn future_bass_main_rhythm() {
    const MAIN: &str = "x...x...x..x..x.";
    let names = ["chords", "bass", "lead"];
    let mut bars: [std::collections::BTreeMap<String, usize>; 3] = Default::default();
    let mut drum = std::collections::BTreeMap::new();
    // キック (ヴァース / ドロップ): 小節, キック, 主旋律 (無い小節は和音、それも無ければ主な型) と同じ 16 分のキック,
    // 主旋律の発音, キックのある発音, 1 拍目のキック, 3 拍目の頭のキック, 連打 (フィル) の小節
    let mut kst = [[0usize; 8]; 2];
    for seed in 1..=30 {
        let s = generate(Genre::FutureBass, seed, &Options::default());
        let ev: Vec<_> = names
            .iter()
            .map(|t| crate::compose::stats::expand(&s, t))
            .collect();
        let hits: Vec<_> = ["snare", "clap"].iter().map(|t| drum_hits(&s, t)).collect();
        let kick = drum_hits(&s, "kick");
        for d in s
            .sections
            .iter()
            .filter(|x| matches!(x.kind, K::Verse | K::Drop))
        {
            let st = &mut kst[(d.kind == K::Drop) as usize];
            for b in 0..d.bars {
                let t0 = (d.at - 1 + b) as f64 * 4.0;
                let steps = |v: &mut dyn Iterator<Item = f64>| -> Vec<usize> {
                    let mut x: Vec<usize> = v
                        .filter(|&t| t >= t0 - 1e-6 && t < t0 + 4.0 - 1e-6)
                        .map(|t| (t - t0) * 4.0)
                        .filter(|q| (q - q.round()).abs() < 1e-6)
                        .map(|q| q.round() as usize)
                        .collect();
                    x.sort();
                    x.dedup();
                    x
                };
                let k = steps(&mut kick.iter().map(|h| h.0));
                if k.windows(3).any(|w| w[2] - w[0] <= 2) {
                    st[7] += 1;
                    continue;
                }
                let mut r = steps(&mut ev[2].iter().map(|e| e.beat));
                if r.is_empty() && d.kind == K::Drop {
                    r = steps(&mut ev[0].iter().map(|e| e.beat));
                }
                if r.is_empty() {
                    r = vec![0, 4, 8, 11, 14];
                }
                st[0] += 1;
                st[1] += k.len();
                st[2] += k.iter().filter(|x| r.contains(x)).count();
                st[3] += r.len();
                st[4] += r.iter().filter(|x| k.contains(x)).count();
                st[5] += k.contains(&0) as usize;
                st[6] += k.contains(&8) as usize;
            }
        }
        for d in s.sections.iter().filter(|x| x.kind == K::Drop) {
            for b in 0..d.bars {
                let t0 = (d.at - 1 + b) as f64 * 4.0;
                for (i, e) in ev.iter().enumerate() {
                    let pat: String = (0..16)
                        .map(|j| {
                            let t = t0 + j as f64 * 0.25;
                            if e.iter().any(|x| (x.beat - t).abs() < 1e-6) {
                                'x'
                            } else {
                                '.'
                            }
                        })
                        .collect();
                    if pat.contains('x') {
                        *bars[i].entry(pat).or_default() += 1;
                    }
                }
                let mut ps: Vec<u32> = hits
                    .iter()
                    .flatten()
                    .filter(|h| h.0 >= t0 - 1e-6 && h.0 < t0 + 4.0 - 1e-6)
                    .map(|h| ((h.0 - t0) * 4.0).round() as u32)
                    .collect();
                ps.sort();
                ps.dedup();
                // 8 小節の句の終わり・区間の最後の小節の 3 拍目からのロール (次の句へのフィル) は別に数える
                let key = if ps == [8] {
                    "3 拍目だけ"
                } else if (b + 1 == d.bars || (b + 1) % 8 == 0) && ps.len() >= 4 && ps[0] == 8 {
                    "句の終わりのロール"
                } else {
                    "ほか"
                };
                *drum.entry(key).or_insert(0usize) += 1;
            }
        }
    }
    let mut bad = vec![];
    for (i, m) in bars.iter().enumerate() {
        let all: usize = m.values().sum();
        let mut top: Vec<(&String, &usize)> = m.iter().collect();
        top.sort_by(|a, b| b.1.cmp(a.1));
        let main = *m.get(MAIN).unwrap_or(&0) as f64 / all.max(1) as f64;
        println!(
            "{}: {all} 小節、主な型 {main:.2}、型 {} 種、上位 {:?}",
            names[i],
            m.len(),
            &top[..top.len().min(5)]
        );
        let min = if i == 2 { 0.3 } else { 0.5 };
        if top.first().map(|x| x.0.as_str()) != Some(MAIN) || main < min || main > 0.9 {
            bad.push(format!(
                "{}: 主な型 {main:.2} (最多 {:?})",
                names[i],
                top.first()
            ));
        }
    }
    println!("ドロップのスネア・クラップの小節 {drum:?}");
    for (i, st) in kst.iter().enumerate() {
        let n = st[0].max(1) as f64;
        let (on, cover) = (
            st[2] as f64 / st[1].max(1) as f64,
            st[4] as f64 / st[3].max(1) as f64,
        );
        println!(
            "キック ({}): {} 小節 (連打の小節 {} は除く)、1 小節 {:.2} 個、主旋律と同じ 16 分 {on:.2}、主旋律の発音のうちキックあり \
             {cover:.2}、1 拍目 {:.2}、3 拍目の頭 {:.2}",
            ["ヴァース", "ドロップ"][i],
            st[0],
            st[7],
            st[1] as f64 / n,
            st[5] as f64 / n,
            st[6] as f64 / n,
        );
        if on < 0.9 || st[5] < st[0] || st[6] * 50 > st[0] || st[1] as f64 > 3.3 * n {
            bad.push(format!("キック ({i}): {st:?}"));
        }
    }
    if drum.contains_key("ほか") {
        bad.push(format!("スネア・クラップの位置 {drum:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// kawaii future bass の上物とベース (docs/genres/future-bass.md 20 章。seed 1〜30、`--nocapture` で値を出す): きらきらの上物
/// (`sparkle`、グロッケン風のベル) がイントロ・ブレイクの全部と、ドロップの 8 小節の句の後半だけで鳴る (前半は鳴らない)。
/// 水滴の音 (`drip`) がイントロ・ブレイクの最後の小節にある。アルペジオの音色が 3 種 (曲ごと)、鍵盤は全曲ピアノ (29 章)。ドロップの
/// サブの打点はどれも高いベースの重ね (`bass_hi`) と同じ。ドロップの上物 (アルペジオ・きらきら・lead2・pad2・鍵盤) が同時に
/// 鳴る数は 1 小節に 4 つまで
#[test]
fn future_bass_kawaii() {
    use std::collections::{BTreeMap, BTreeSet};
    let mut bad = vec![];
    let mut arp = BTreeMap::new();
    let mut layers: BTreeMap<usize, usize> = BTreeMap::new();
    let (mut sp_bars, mut sp_front) = ([0usize; 2], 0usize);
    for seed in 1..=30 {
        let s = generate(Genre::FutureBass, seed, &Options::default());
        *arp.entry(synth_name(&s, "arp").unwrap_or_default())
            .or_insert(0) += 1;
        let keys = s.tracks.iter().find(|t| t.name == "keys");
        if keys.is_some_and(|t| !super::super::sound::is_piano(t)) {
            bad.push(format!("{seed}: 鍵盤がピアノでない"));
        }
        let bars_of = |t: &str| -> BTreeSet<u32> {
            crate::compose::stats::expand(&s, t)
                .iter()
                .map(|e| (e.beat / 4.0).floor() as u32 + 1)
                .collect()
        };
        let sp = bars_of("sparkle");
        let drip = bars_of("drip");
        let ups: Vec<BTreeSet<u32>> = [
            "arp", "sparkle", "lead2", "pad2", "keys", "coin", "hop", "squeak", "chop",
        ]
        .iter()
        .map(|t| bars_of(t))
        .collect();
        for x in &s.sections {
            match x.kind {
                K::Intro | K::Break => {
                    if !(x.at..x.at + x.bars).all(|b| sp.contains(&b)) {
                        bad.push(format!("{seed}: {} にきらきらが無い小節", x.name));
                    }
                    if !drip.contains(&(x.at + x.bars - 1)) {
                        bad.push(format!("{seed}: {} の最後に水滴が無い", x.name));
                    }
                }
                K::Drop => {
                    for b in x.at..x.at + x.bars {
                        let back = (b - x.at) % 8 >= 4;
                        if sp.contains(&b) {
                            sp_bars[back as usize] += 1;
                        }
                        sp_front += (!back && sp.contains(&b)) as usize;
                        let n = ups.iter().filter(|u| u.contains(&b)).count();
                        *layers.entry(n).or_insert(0) += 1;
                    }
                }
                _ => {}
            }
        }
        let on = |t: &str| -> BTreeSet<i64> {
            crate::compose::stats::expand(&s, t)
                .iter()
                .map(|e| (e.beat * 4.0).round() as i64)
                .collect()
        };
        let (sub, hi) = (on("bass"), on("bass_hi"));
        for d in s.sections.iter().filter(|x| x.kind == K::Drop) {
            let (a, e) = (
                (d.at as i64 - 1) * 16,
                (d.at as i64 - 1 + d.bars as i64) * 16,
            );
            let miss = sub
                .iter()
                .filter(|&&t| t >= a && t < e && !hi.contains(&t))
                .count();
            if miss > 0 {
                bad.push(format!(
                    "{seed}: {} のサブの打点のうち高いベースに無い {miss}",
                    d.name
                ));
            }
        }
    }
    println!(
        "アルペジオ {arp:?}\nドロップのきらきら (句の前半 / 後半の小節) {:?}、上物の同時の数 (小節) {layers:?}",
        sp_bars
    );
    if arp.len() < 3 {
        bad.push(format!("音色の種類 アルペジオ {}", arp.len()));
    }
    if sp_front > 0 || sp_bars[1] == 0 {
        bad.push(format!("ドロップのきらきら {sp_bars:?}"));
    }
    if layers.keys().any(|&n| n > 4) {
        bad.push(format!("上物の同時の数 {layers:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// kawaii 型 (docs/genres/future-bass.md 31 章。seed 1〜100): 明るさ 0 未満は無し、0 で 2 割、+2 で 10 割の直線。対象外の曲には
/// 替えた音色もコインもテープストップも無く、一部にだけ跳ねる音と、`chop` かキュッ (明るい曲だけ) のどちらか 1 つが 8 小節の句の終わりに入る
/// (31.2。kawaii 型と合わせて 8〜9 割の曲)。対象の曲は 4 つの音が揃い、コインと跳ねる音はスケールの音だけで、鍵盤はピアノのまま。
/// 同時の数は `future_bass_kawaii` が見る。半分強の曲に「キュッ」が 3 種のどれかで入る。差し込む音 (コイン・キュッ・跳ねる音) の
/// 4〜6 割は 16 分の歯抜けの刻みで、粒は主旋律の打点と 3 拍目のスネアを避け、間隔が均等でない (31.1)
#[test]
fn future_bass_kawaii_songs() {
    use crate::compose::genre::future_bass::kawaii_share;
    use crate::compose::stats::expand;
    for (b, want) in [
        (-2.0, 0.0),
        (-0.01, 0.0),
        (0.0, 0.2),
        (1.0, 0.6),
        (2.0, 1.0),
    ] {
        assert!((kawaii_share(b) - want).abs() < 1e-9, "明るさ {b}");
    }
    let mut bad = vec![];
    let (mut n, mut taped, mut want) = (0, 0, 0.0);
    let mut squeaks = std::collections::BTreeMap::new();
    // [kawaii 型, ほかの曲]
    let (mut cuts, mut puts, mut chopped) = ([0; 2], [0; 2], 0);
    let mut chops = std::collections::BTreeSet::new();
    for seed in 1..=100 {
        let s = generate(Genre::FutureBass, seed, &Options::default());
        let bright = s.mood.as_ref().unwrap().brightness;
        want += kawaii_share(bright);
        let square = synth_name(&s, "lead").is_some_and(|x| x == "ChipSquare");
        let has = |t: &str| !expand(&s, t).is_empty();
        let tape = (s.tracks.iter().flat_map(|t| &t.clips)).any(|c| c.clip.starts_with("tape_"));
        let (root, scale) = (s.key[0].root.midi, s.key[0].scale);
        // 切った和音は、和音の構成音なのでスケールの外の音もある
        let stab = synth_name(&s, "chop").is_some_and(|x| x == "Supersaw");
        let single = ["coin", "hop", if stab { "coin" } else { "chop" }];
        for e in single.iter().flat_map(|t| expand(&s, t)) {
            if !(0..7).any(|d| (root + scale.semis(d) - e.midi).rem_euclid(12) == 0) {
                bad.push(format!("{seed}: スケールの外 {}", e.midi));
            }
        }
        let lead = expand(&s, "lead");
        let grid = |x: f64| (x * 4.0).round() as i64;
        for t in s.tracks.iter() {
            if !["coin", "hop", "squeak", "chop"].contains(&t.name.as_str()) {
                continue;
            }
            let ev = expand(&s, &t.name);
            for c in t.clips.iter().filter(|c| c.param.is_none()) {
                let from = (c.at.bar - 1) as f64 * 4.0;
                let sec = sec_of(&s, c.at.bar).unwrap();
                if !square && t.name != "hop" && (c.at.bar - sec.at) % 8 != 4 {
                    bad.push(format!("{seed}: 句の終わりでない {}", t.name));
                }
                let mut on: Vec<f64> = (ev.iter().map(|e| e.beat))
                    .filter(|b| (from..from + 16.0).contains(b))
                    .collect();
                // コインの 2 音目 (32 分あと) は 1 つ目と合わせて 1 粒
                on.dedup_by(|b, a| *b - *a < 0.2);
                // 1 発ずつは 1 拍以上あく。粒の間が 1 拍未満の所が刻み
                let runs: Vec<_> = (on.chunk_by(|a, b| b - a < 1.0 - 1e-6))
                    .filter(|r| r.len() > 1)
                    .collect();
                puts[!square as usize] += 1;
                cuts[!square as usize] += !runs.is_empty() as usize;
                for r in runs {
                    let even = r
                        .windows(3)
                        .all(|w| (w[2] - 2.0 * w[1] + w[0]).abs() < 1e-6);
                    let hit = |b: &f64| {
                        grid(*b) % 16 == 8 || lead.iter().any(|e| grid(e.beat) == grid(*b))
                    };
                    if even || r.iter().any(hit) {
                        bad.push(format!("{seed}: {} の刻み {r:?}", t.name));
                    }
                }
            }
        }
        if !square {
            let end = has("chop") as usize + has("squeak") as usize;
            if tape || has("lead_pluck") || has("coin") || end > 1 || (end == 1) != has("hop") {
                bad.push(format!("{seed}: 対象外の曲の音"));
            }
            if has("squeak") && bright < 0.0 {
                bad.push(format!("{seed}: 暗い曲 ({bright}) にキュッ"));
            }
            if has("chop") {
                chops.insert(synth_name(&s, "chop"));
            }
            chopped += has("hop") as usize;
            continue;
        }
        n += 1;
        taped += tape as usize;
        if bright < 0.0 {
            bad.push(format!("{seed}: 暗い曲 ({bright}) が kawaii"));
        }
        let plugin = |t: &str| {
            let t = s.tracks.iter().find(|x| x.name == t);
            matches!(t.map(|t| &t.inst), Some(crate::score::Instrument::Plugin(x)) if x.kind.name() == "fm4")
        };
        if !plugin("lead_pluck") || !plugin("sparkle") || !has("coin") || !has("hop") {
            bad.push(format!("{seed}: 揃っていない"));
        }
        if !plugin("arp") && synth_name(&s, "arp").is_none_or(|x| x != "ChipSquare") {
            bad.push(format!("{seed}: アルペジオ"));
        }
        if has("squeak") {
            let osc = s.tracks.iter().find(|t| t.name == "squeak");
            let osc = osc.map(|t| match &t.inst {
                crate::score::Instrument::Synth(x) => format!("{:?}", x.osc),
                _ => String::new(),
            });
            *squeaks.entry(osc).or_insert(0) += 1;
        }
    }
    println!(
        "kawaii {n} / 100 曲 (期待 {want:.1})、テープストップ {taped} 曲、キュッ {squeaks:?}、刻み {cuts:?} / {puts:?}\nほかの曲の差し込み {chopped} 曲 {chops:?}"
    );
    let squeaked: usize = squeaks.values().sum();
    if squeaks.len() != 3 || !(n / 2..n * 3 / 4).contains(&squeaked) {
        bad.push("キュッの割合".into());
    }
    if (0..2).any(|k| !(0.4..0.6).contains(&(cuts[k] as f64 / puts[k] as f64))) {
        bad.push("刻みの割合".into());
    }
    if !(80..=93).contains(&(n + chopped)) || chops.len() != 3 {
        bad.push("ほかの曲の差し込みの割合・種類".into());
    }
    if (n as f64 - want).abs() > 12.0 || !(n / 5..n).contains(&taped) {
        bad.push("割合".into());
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ピアノ (docs/genres/future-bass.md 29 章。seed 1〜60): 鍵盤は、主旋律のロールの打つ間隔が 32 分以下の所だけリリースを
/// 切り (`damper`)、音の後ろに隙間があり、ディレイが止まる。粗い所とほかは普通のダンパーで残響がある。切り替わりは 1 つのロールに 1 回。約半分の曲で、ドロップの和音にリリースを切ったピアノ (`pno`) が重なる: 打点・長さは
/// 和音と同じ、高さは和音の上の 3 音まで、ドロップの外では鳴らない
#[test]
fn future_bass_piano() {
    use crate::compose::stats::{expand, expand_roll};
    use std::collections::{BTreeMap, BTreeSet};
    let mut bad = vec![];
    let (mut layered, mut rolls, mut range) = (0, 0, (127, 0));
    // ロールの打点の数・隙間の無い音の数 [伸びる, 切る] と、切り替わる (seed, 小節, 拍)
    let (mut hits, mut long, mut from, mut echoes) = ([0; 2], [0; 2], vec![], [0; 2]);
    for seed in 1..=60 {
        let s = generate(Genre::FutureBass, seed, &Options::default());
        if let Some(t) = s.tracks.iter().find(|t| t.name == "keys") {
            // 切り替わる拍ごとの値
            let lane = |param: &str| -> Vec<(f64, f32)> {
                let cs = t.clips.iter().filter(|c| c.param.as_deref() == Some(param));
                let at =
                    |c: &crate::score::Placement| (c.at.bar - 1) as f64 * 4.0 + c.at.beat - 1.0;
                let mut v: Vec<_> = cs
                    .map(|c| (at(c), s.clips[&c.clip].env.as_ref().unwrap().0[0].1))
                    .collect();
                v.sort_by(|a, b| a.0.total_cmp(&b.0));
                v
            };
            // ディレイは、トラックの中か、共有のバスへの送り
            let sent = |b: &crate::score::Bus| {
                b.name == "echo" && b.sends.iter().any(|x| x.track == "keys")
            };
            let bus = s.buses.iter().any(sent);
            let echo = bus || t.fx.iter().any(|f| f.name() == "delay");
            echoes[bus as usize] += echo as usize;
            let (damper, mix) = (
                lane("damper"),
                lane(if bus { "send.echo" } else { "fx.delay.mix" }),
            );
            let at = |v: &[(f64, f32)], x: f64| {
                let v = v.iter().rfind(|p| p.0 <= x + 1e-6);
                v.map(|p| p.1)
            };
            // その拍で切っているか (ダンパーとディレイが揃っていなければ None)
            let cut = |x: f64| {
                let d = at(&damper, x).unwrap_or(40.0) > 40.0;
                let dry = at(&mix, x) == Some(0.0);
                (!echo || d == dry).then_some(d)
            };
            for e in expand(&s, "keys") {
                if cut(e.beat) != Some(false) {
                    bad.push(format!("{seed}: 鍵盤の {} 拍目を切っている", e.beat));
                }
            }
            let roll = expand_roll(&s, "keys");
            rolls += (!roll.is_empty()) as usize;
            let mut fine = false;
            for (i, e) in roll.iter().enumerate() {
                // 最後の打点は前の間隔で見る
                let gap = roll.get(i + 1).map(|n| n.beat - e.beat);
                let was = fine;
                fine = gap.map_or(fine, |g| g <= 0.125 + 1e-6);
                hits[fine as usize] += 1;
                if fine && !was {
                    let x = e.beat + 1e-6;
                    from.push((
                        seed,
                        (x / 4.0) as u32 + 1,
                        1.0 + (x % 4.0 * 4.0).floor() / 4.0,
                    ));
                }
                if let Some(g) = gap {
                    long[fine as usize] += (e.dur > 0.9 * g) as usize;
                }
                if cut(e.beat) != Some(fine) {
                    bad.push(format!(
                        "{seed}: ロールの {} 拍目 (間隔 {gap:?}) の切り方",
                        e.beat
                    ));
                }
            }
            let sent = s
                .buses
                .iter()
                .any(|b| b.sends.iter().any(|x| x.track == "keys"));
            if !sent && !t.fx.iter().any(|f| f.name() == "reverb") {
                bad.push(format!("{seed}: 鍵盤に残響が無い"));
            }
        }
        let Some(t) = s.tracks.iter().find(|t| t.name == "pno") else {
            continue;
        };
        layered += 1;
        if !super::super::sound::is_piano(t) {
            bad.push(format!("{seed}: pno がピアノでない"));
        }
        // 打点 → (長さ, 和音の全部の高さ)。`expand` は和音の先頭の音だけを出すので、1 音ずつに減らして集める
        let chord_hits = |t: &str| {
            let mut m: BTreeMap<i64, (i64, BTreeSet<_>)> = BTreeMap::new();
            for k in 0..8 {
                let mut one = s.clone();
                for n in one.clips.values_mut().filter_map(|c| c.notes.as_mut()) {
                    for tok in &mut n.0 {
                        if let crate::score::Token::Note { pitches, .. } = tok {
                            *pitches = vec![pitches[k.min(pitches.len() - 1)]];
                        }
                    }
                }
                for e in expand(&one, t) {
                    let x = m.entry((e.beat * 96.0).round() as i64).or_default();
                    x.0 = (e.dur * 96.0).round() as i64;
                    x.1.insert(e.midi);
                }
            }
            m
        };
        let (pno, mut chords) = (chord_hits("pno"), chord_hits("chords"));
        let drop = |x: i64| {
            let bar = (x / 384) as u32 + 1;
            let d = |d: &&crate::score::Section| d.kind == K::Drop;
            let mut d = s.sections.iter().filter(d);
            d.any(|d| (d.at..d.at + d.bars).contains(&bar))
        };
        chords.retain(|&x, _| drop(x));
        for v in chords.values_mut() {
            v.1 = v.1.iter().rev().take(3).copied().collect();
        }
        for m in pno.values().flat_map(|v| &v.1) {
            range = (range.0.min(*m), range.1.max(*m));
        }
        if pno != chords {
            let diff = pno.iter().find(|(k, v)| chords.get(k) != Some(v));
            let want = diff.map(|x| chords.get(x.0));
            bad.push(format!(
                "{seed}: pno が和音の打点・長さ・上の 3 音と違う {} / {} {diff:?} {want:?}",
                pno.len(),
                chords.len()
            ));
        }
    }
    println!("重ねた曲 {layered} / 60、鍵盤のロール {rolls}、重ねた音域 {range:?}");
    println!(
        "ロールの打点 [伸びる, 切る] {hits:?}、隙間の無い音 {long:?}、ディレイ [トラックの中, 共有] {echoes:?}、切り替わり {from:?}"
    );
    if from.len() != rolls || long[1] > 0 || long[0] == 0 {
        bad.push(format!(
            "ロール {rolls}、切り替わり {}、隙間の無い音 {long:?}",
            from.len()
        ));
    }
    if !(20..=40).contains(&layered) || rolls == 0 {
        bad.push(format!("重ねた曲 {layered} / 60、ロール {rolls}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ドラムのトラックの発音 (拍。曲頭 = 0) とベロシティ
fn drum_hits(s: &crate::score::Score, track: &str) -> Vec<(f64, u8)> {
    use crate::score::Token;
    let Some(t) = s.tracks.iter().find(|t| t.name == track) else {
        return vec![];
    };
    let mut out = vec![];
    for pl in t.clips.iter().filter(|c| c.param.is_none()) {
        let Some(clip) = s.clips.get(&pl.clip) else {
            continue;
        };
        let Some(seq) = &clip.notes else { continue };
        let body = clip.body_len();
        let t0 = (pl.at.bar - 1) as f64 * 4.0 + pl.at.beat - 1.0 - clip.pickup;
        for k in 0..pl.loops {
            let mut x = t0 + k as f64 * body;
            for tok in &seq.0 {
                match tok {
                    Token::Note { dur, vel, .. } => {
                        out.push((x, vel.unwrap_or(crate::score::DEFAULT_VEL)));
                        x += dur;
                    }
                    Token::Rest { dur } => x += dur,
                    Token::Bar => {}
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// 和音のトラックを沈める (サイドチェイン・ダッキングの) 検出元のトラック名
fn chord_duckers(s: &crate::score::Score) -> Vec<String> {
    use crate::fx::FxSpec;
    let t = s.tracks.iter().find(|t| t.name == "chords").unwrap();
    t.fx.iter()
        .filter_map(|f| match f {
            FxSpec::Comp(c) if !c.source.is_empty() => Some(c.source.clone()),
            FxSpec::Duck(d) => Some(d.source.clone()),
            _ => None,
        })
        .collect()
}

/// ユーザーの仕様 (docs/genres/future-bass.md 12 章) の項目を数える。セクションの小節 (16 分 × 16) ごとに集める
#[derive(Default, Debug)]
struct Spec {
    /// ドロップの小節数
    bars: usize,
    /// キックが 1 拍目にある小節 / ステップ 7〜8 / ステップ 11 / ステップ 14〜16 にある小節 / 裏拍のキックがある小節
    k1: usize,
    k78: usize,
    k11: usize,
    k1416: usize,
    ksync: usize,
    /// キックの連打 (16 分以下の間隔で 3 つ以上) がある小節: ドロップの中 / ドロップの直前の小節の数と全体
    kfill: usize,
    kfill_pre: (usize, usize),
    /// 1 小節のキックの型 (16 文字) の種類
    kpats: std::collections::BTreeSet<String>,
    /// クラップの発音の 16 分の位置
    clap_pos: [usize; 16],
    /// 3 拍目でクラップとスネアが重なる小節
    layer: usize,
    /// 後半 (ステップ 12〜16) に弱いスネア・リムがある小節
    ghost: usize,
    /// ハット (クローズ) が 16 分の裏 (奇数のステップ) で鳴る小節、16 分より細かい (32 分・3 連) 発音がある小節
    hat16: usize,
    hat_fine: usize,
    /// ハット (クローズ・オープン) の発音が無い 16 分の数、1 小節の最長の連続の合計
    hat_rest: usize,
    hat_run: usize,
    /// ハットの発音の数 (ドロップ / ビルド) とビルドの小節数
    hat_n: usize,
    build_hat: (usize, usize),
    /// オープンハットの発音の数
    ohat: usize,
    /// パーカッションの発音の数と、そのうち 16 分の裏 (奇数のステップ)
    perc: (usize, usize),
    /// ハットのベロシティ (和・二乗和・数)
    vel: (f64, f64, usize),
    /// キックとクラップの発音の数と、そのうち和音を沈める (検出元の) もの
    dips: (usize, usize),
    /// 和音がキック (ゴーストキックも) で沈む曲の数
    kduck: usize,
    /// 沈む位置 (キック・クラップ) の間が 4 (16 分) 以下の組がある小節 (1 拍に 2 回)、沈む位置の型の種類
    dip2: usize,
    dpats: std::collections::BTreeSet<String>,
    /// 和音が鳴っていない 16 分 / 和音とベースが両方鳴っていない 16 分 / 全体
    crest: usize,
    both: usize,
    n16: usize,
    /// 1 拍目に和音の発音がある小節
    c1: usize,
    /// 主旋律の発音の数と、そのうちキック・クラップと同じ 16 分
    lead: (usize, usize),
    /// 1 拍目の頭以外の主旋律の発音の数と、そのうちキック・クラップと同じ 16 分
    lead_off: (usize, usize),
    /// テンポ (最小, 最大)
    bpm: (f64, f64),
}

impl Spec {
    fn add(&mut self, s: &crate::score::Score) {
        let bpm = s.tempo[0].bpm;
        if self.bpm == (0.0, 0.0) {
            self.bpm = (bpm, bpm);
        }
        self.bpm = (self.bpm.0.min(bpm), self.bpm.1.max(bpm));
        let kick = drum_hits(s, "kick");
        let mut pre = kick.clone();
        pre.extend(drum_hits(s, "gap_kick"));
        pre.sort_by(|a, b| a.0.total_cmp(&b.0));
        let clap = drum_hits(s, "clap");
        let snare = drum_hits(s, "snare");
        let hat = drum_hits(s, "hat");
        let ohat = drum_hits(s, "ohat");
        let perc = drum_hits(s, "perc");
        let chords = crate::compose::stats::expand(s, "chords");
        let bass = crate::compose::stats::expand(s, "bass");
        let lead = crate::compose::stats::expand(s, "lead");
        let duck = chord_duckers(s);
        self.kduck += duck.iter().any(|d| d.starts_with("kick")) as usize;
        let eps = 1e-6;
        let pos = |h: &[(f64, u8)], a: f64| -> Vec<(f64, u8)> {
            h.iter()
                .filter(|x| x.0 >= a - eps && x.0 < a + 4.0 - eps)
                .map(|x| ((x.0 - a) * 4.0, x.1))
                .collect()
        };
        let pat = |v: &[(f64, u8)]| -> String {
            (0..16)
                .map(|i| {
                    if v.iter().any(|x| (x.0 - i as f64).abs() < eps) {
                        'x'
                    } else {
                        '.'
                    }
                })
                .collect()
        };
        let fill = |v: &[(f64, u8)]| {
            v.windows(3)
                .any(|w| w[1].0 - w[0].0 <= 1.0 + eps && w[2].0 - w[1].0 <= 1.0 + eps)
        };
        for (i, x) in s.sections.iter().enumerate() {
            let next_drop = s.sections.get(i + 1).is_some_and(|y| y.kind == K::Drop);
            if next_drop {
                let a = (x.at + x.bars - 2) as f64 * 4.0;
                self.kfill_pre.1 += 1;
                self.kfill_pre.0 += fill(&pos(&pre, a)) as usize;
            }
            if x.kind == K::Build {
                for b in 0..x.bars {
                    let a = (x.at + b - 1) as f64 * 4.0;
                    self.build_hat.0 += pos(&hat, a).len() + pos(&ohat, a).len();
                    self.build_hat.1 += 1;
                }
            }
            if x.kind != K::Drop {
                continue;
            }
            for b in 0..x.bars {
                let a = (x.at + b - 1) as f64 * 4.0;
                self.bars += 1;
                let k = pos(&kick, a);
                let has = |v: &[(f64, u8)], r: std::ops::Range<usize>| {
                    v.iter().any(|x| r.contains(&(x.0.round() as usize)))
                };
                self.k1 += has(&k, 0..1) as usize;
                self.k78 += has(&k, 6..8) as usize;
                self.k11 += has(&k, 10..11) as usize;
                self.k1416 += has(&k, 13..16) as usize;
                self.ksync += k
                    .iter()
                    .any(|x| !(x.0.round() as usize).is_multiple_of(4) && x.0 > eps)
                    as usize;
                self.kfill += fill(&k) as usize;
                self.kpats.insert(pat(&k));
                let c = pos(&clap, a);
                for h in &c {
                    if (h.0 - h.0.round()).abs() < eps {
                        self.clap_pos[h.0.round() as usize % 16] += 1;
                    }
                }
                let sn = pos(&snare, a);
                let at8 = |v: &[(f64, u8)]| v.iter().any(|x| (x.0 - 8.0).abs() < eps);
                self.layer += (at8(&c) && at8(&sn)) as usize;
                let pc = pos(&perc, a);
                self.ghost += sn.iter().chain(&pc).any(|x| x.0 >= 11.0 - eps && x.1 <= 80) as usize;
                let h = pos(&hat, a);
                let o = pos(&ohat, a);
                self.hat16 += h
                    .iter()
                    .any(|x| (x.0 - x.0.round()).abs() < eps && x.0.round() as usize % 2 == 1)
                    as usize;
                self.hat_fine += h.iter().any(|x| (x.0 - x.0.round()).abs() > eps) as usize;
                let mut run = 0;
                let mut best = 0;
                for j in 0..16 {
                    let any = h
                        .iter()
                        .chain(&o)
                        .any(|x| x.0 >= j as f64 - eps && x.0 < j as f64 + 1.0 - eps);
                    if any {
                        run = 0;
                    } else {
                        run += 1;
                        best = best.max(run);
                        self.hat_rest += 1;
                    }
                }
                self.hat_run += best;
                self.hat_n += h.len() + o.len();
                self.ohat += o.len();
                self.perc.0 += pc.len();
                self.perc.1 += pc
                    .iter()
                    .filter(|x| (x.0 - x.0.round()).abs() < eps && x.0.round() as usize % 2 == 1)
                    .count();
                for x in &h {
                    let v = x.1 as f64;
                    self.vel.0 += v;
                    self.vel.1 += v * v;
                    self.vel.2 += 1;
                }
                self.dips.0 += k.len() + c.len();
                self.dips.1 += if duck.iter().any(|d| d == "kick") {
                    k.len()
                } else {
                    0
                } + if duck.iter().any(|d| d == "clap") {
                    c.len()
                } else {
                    0
                };
                let mut d: Vec<f64> = vec![];
                if duck.iter().any(|d| d == "kick") {
                    d.extend(k.iter().map(|x| x.0));
                }
                if duck.iter().any(|d| d == "clap") {
                    d.extend(c.iter().map(|x| x.0));
                }
                d.sort_by(f64::total_cmp);
                self.dip2 += d.windows(2).any(|w| w[1] - w[0] <= 2.0 + eps) as usize;
                self.dpats
                    .insert(pat(&d.iter().map(|&x| (x, 0)).collect::<Vec<_>>()));
                let sounding = |ev: &[crate::compose::stats::Ev], t: f64| {
                    ev.iter()
                        .any(|e| e.beat <= t + eps && t + eps < e.beat + e.dur)
                };
                for j in 0..16 {
                    let t = a + j as f64 * 0.25;
                    let cs = sounding(&chords, t);
                    self.crest += !cs as usize;
                    self.both += (!cs && !sounding(&bass, t)) as usize;
                    self.n16 += 1;
                }
                self.c1 += chords.iter().any(|e| (e.beat - a).abs() < eps) as usize;
                let drums: Vec<f64> = k.iter().chain(&c).map(|x| x.0).collect();
                for m in lead
                    .iter()
                    .filter(|m| m.beat >= a - eps && m.beat < a + 4.0 - eps)
                {
                    let p = (m.beat - a) * 4.0;
                    let hit = drums.iter().any(|&d| (d - p).abs() < 0.5) as usize;
                    self.lead.0 += 1;
                    self.lead.1 += hit;
                    // 1 拍目 (仕様で和音の発音とキックが重なる所) と 3 拍目の頭 (主な型 4+4+3+3+2 の打点。20 章) を除く
                    if p > 0.5 && (p - 8.0).abs() > 0.5 {
                        self.lead_off.0 += 1;
                        self.lead_off.1 += hit;
                    }
                }
            }
        }
    }

    fn report(&self) -> String {
        let n = self.bars.max(1) as f64;
        let r = |x: usize| x as f64 / n;
        let vm = self.vel.0 / self.vel.2.max(1) as f64;
        let vs = (self.vel.1 / self.vel.2.max(1) as f64 - vm * vm)
            .max(0.0)
            .sqrt();
        let drop_hat = self.hat_n as f64 / n;
        let build_hat = self.build_hat.0 as f64 / self.build_hat.1.max(1) as f64;
        format!(
            "ドロップ {} 小節、BPM {:.0}〜{:.0}\n\
             キック 1 拍目 {:.2} / ステップ 7〜8 {:.2} / 11 {:.2} / 14〜16 {:.2} / 裏拍のどれか {:.2}、型 {} 種、連打の小節 {:.2}、ドロップ直前の連打 {}/{}\n\
             クラップの位置 {:?}、3 拍目の重ね {:.2}、後半のゴースト {:.2}\n\
             ハット: 16 分の裏 {:.2}、32 分・3 連 {:.2}、休符の 16 分 {:.2}、1 小節の最長の休符 {:.2}、オープン {:.2}/小節、密度 ビルド {:.1} / ドロップ {:.1} (比 {:.2})\n\
             パーカッション {:.2}/小節、16 分の裏 {:.2}、ハットのベロシティ 平均 {:.0} 標準偏差 {:.1}\n\
             沈む: キック・クラップのうち {:.2}、1 拍に 2 回の小節 {:.2}、型 {} 種\n\
             和音の休符 {:.2}、和音とベースが両方止まる {:.2}、1 拍目の和音 {:.2}、主旋律の発音がキック・クラップと重なる {:.2} (1 拍目と 3 拍目の頭を除くと {:.2})",
            self.bars,
            self.bpm.0,
            self.bpm.1,
            r(self.k1),
            r(self.k78),
            r(self.k11),
            r(self.k1416),
            r(self.ksync),
            self.kpats.len(),
            r(self.kfill),
            self.kfill_pre.0,
            self.kfill_pre.1,
            self.clap_pos,
            r(self.layer),
            r(self.ghost),
            r(self.hat16),
            r(self.hat_fine),
            self.hat_rest as f64 / self.n16.max(1) as f64,
            r(self.hat_run),
            r(self.ohat),
            build_hat,
            drop_hat,
            build_hat / drop_hat.max(1e-9),
            r(self.perc.0),
            self.perc.1 as f64 / self.perc.0.max(1) as f64,
            vm,
            vs,
            self.dips.1 as f64 / self.dips.0.max(1) as f64,
            r(self.dip2),
            self.dpats.len(),
            self.crest as f64 / self.n16.max(1) as f64,
            self.both as f64 / self.n16.max(1) as f64,
            r(self.c1),
            self.lead.1 as f64 / self.lead.0.max(1) as f64,
            self.lead_off.1 as f64 / self.lead_off.0.max(1) as f64,
        )
    }
}

/// 和音の並び (拍, 根音の音名 0〜11, 構成音 (根音からの半音))。1 小節に 2 つあれば小節を等分する
fn chord_roots(s: &crate::score::Score) -> Vec<(f64, i32, Vec<i32>)> {
    let seq = crate::compose::stats::chord_seq(s);
    seq.iter()
        .enumerate()
        .map(|(i, (bar, r, tones, _))| {
            let n = seq.iter().filter(|x| x.0 == *bar).count();
            let k = seq[..i].iter().filter(|x| x.0 == *bar).count();
            let tonic = s
                .key
                .iter()
                .rfind(|k| k.at.bar <= *bar)
                .unwrap_or(&s.key[0])
                .root
                .midi;
            (
                (*bar - 1) as f64 * 4.0 + 4.0 * k as f64 / n as f64,
                (tonic + r).rem_euclid(12),
                tones.clone(),
            )
        })
        .collect()
}

/// 時刻 `t` の和音 (根音の音名, 構成音) と、次の和音の頭の拍
fn chord_at(roots: &[(f64, i32, Vec<i32>)], t: f64) -> Option<(i32, &[i32], f64)> {
    let i = roots.partition_point(|c| c.0 <= t + 1e-6).checked_sub(1)?;
    let next = roots.get(i + 1).map_or(f64::MAX, |c| c.0);
    Some((roots[i].1, &roots[i].2, next))
}

/// 根音 `root` の上の鳴っている音 `v` の和音の種類 (仕様 15 章の分け方): sus4・sus2・maj7 (maj9 を含む)・m9・m7・7・
/// add9・triad (三和音だけ)
fn chord_kind(root: i32, v: &[i32]) -> &'static str {
    let has = |x: i32| v.iter().any(|m| (m - root).rem_euclid(12) == x);
    let third = has(3) || has(4);
    match () {
        _ if !third && has(5) => "sus4",
        _ if !third && has(2) => "sus2",
        _ if has(4) && has(11) => "maj7",
        _ if has(3) && has(10) && has(2) => "m9",
        _ if has(3) && has(10) => "m7",
        _ if has(10) => "7",
        _ if has(2) => "add9",
        _ => "triad",
    }
}

/// ユーザーの追加の説明 (docs/genres/future-bass.md 15 章) の項目を数える (和声と旋律・リズムの細部)
#[derive(Default, Debug)]
struct Spec2 {
    /// 和音のトラックの発音の種類 (ドロップ / それ以外)
    kinds: [std::collections::BTreeMap<&'static str, usize>; 2],
    /// 和音のある小節と、そのうち三和音だけの小節 (ドロップ / それ以外)
    triad_bars: [(usize, usize); 2],
    /// ボイシング: 発音の数・音域の幅の合計・オクターブを超える (幅 13 以上) 数・隣が 2 半音以下の組がある数・
    /// 隣り合う音の間隔の合計と数 (ドロップ)
    voicing: (usize, i32, usize, usize, i32, usize),
    /// 主旋律の発音の数・ペンタトニックの音の数・ペンタトニックの外の音の和音の根音からの音程ごとの数 (ドロップ)
    penta: (usize, usize),
    outside: std::collections::BTreeMap<i32, usize>,
    /// ドロップの前の和音の種類 / ドロップの頭の和音の種類
    pre_drop: std::collections::BTreeMap<&'static str, usize>,
    drop_head: std::collections::BTreeMap<&'static str, usize>,
    /// ドロップの数と、頭の発音が sus4 で次の発音で 3 度のある和音に解決するドロップの数
    sus_head: (usize, usize),
    /// ドロップの頭からベース・和音の最初の発音までの拍の合計と数
    late: (f64, f64, usize),
    /// 曲のスケール
    modes: std::collections::BTreeMap<String, usize>,
    /// ドロップの小節: キックが 16 分の 10 番目 / 14 番目 (0 始まり)
    k10: usize,
    k14: usize,
    bars: usize,
    /// ハーフタイムの小節 (ドロップ・ヴァース)、ロールのある小節、ロールが 4 拍目にかかる小節、ロールの数、
    /// ロールの中でベロシティが上がる (最後 > 最初) 数、ロールの 1 打あたりのベロシティの増分の合計、64 分のある小節
    hbars: usize,
    roll_bars: usize,
    roll_end: usize,
    rolls: usize,
    roll_up: usize,
    roll_slope: f64,
    roll64: usize,
    /// ロールの型 (`fbr_*`) の小節と、そのうちハットの音程 (`tune`) を動かす小節
    fbr_bars: usize,
    roll_tune: usize,
    /// 和音のうねりの型 (ステップ型 LFO の段の値) を切り替える小節の数の合計と曲数、切り替えのある曲
    lfo: (usize, usize, usize),
    /// ドロップの和音の変わり目の数と、そのうち次の和音の音を 16 分〜半拍先に鳴らす (先取り) 数
    changes: usize,
    antic: usize,
}

impl Spec2 {
    fn add(&mut self, s: &crate::score::Score) {
        use crate::score::Scale as Sc;
        let eps = 1e-6;
        let roots = chord_roots(s);
        let hits = crate::compose::stats::chord_hits(s, "chords");
        let lead = crate::compose::stats::expand(s, "lead");
        let bass = crate::compose::stats::expand(s, "bass");
        *self
            .modes
            .entry(format!("{:?}", s.key[0].scale))
            .or_default() += 1;
        let scale = s.key[0].scale;
        let penta: &[i32] = match scale {
            Sc::Minor | Sc::Dorian | Sc::Phrygian | Sc::HarmonicMinor => &[0, 3, 5, 7, 10],
            _ => &[0, 2, 4, 7, 9],
        };
        let tonic = s.key[0].root.midi;
        let drops: Vec<&crate::score::Section> =
            s.sections.iter().filter(|x| x.kind == K::Drop).collect();
        let in_drop = |t: f64| {
            drops.iter().any(|x| {
                t >= (x.at - 1) as f64 * 4.0 - eps && t < (x.at + x.bars - 1) as f64 * 4.0 - eps
            })
        };
        // 和音の種類・三和音だけの小節
        let mut bar_kinds: std::collections::BTreeMap<(usize, u32), bool> = Default::default();
        for (t, _, v) in &hits {
            let Some((root, _, _)) = chord_at(&roots, *t) else {
                continue;
            };
            let k = chord_kind(root, v);
            let d = (!in_drop(*t)) as usize;
            *self.kinds[d].entry(k).or_default() += 1;
            let e = bar_kinds.entry((d, (*t / 4.0) as u32)).or_insert(true);
            *e &= k == "triad";
            if d == 0 {
                let span = v.last().unwrap() - v[0];
                self.voicing.0 += 1;
                self.voicing.1 += span;
                self.voicing.2 += (span >= 13) as usize;
                self.voicing.3 += v.windows(2).any(|w| w[1] - w[0] <= 2) as usize;
                self.voicing.4 += span;
                self.voicing.5 += v.len() - 1;
            }
        }
        for ((d, _), triad) in bar_kinds {
            self.triad_bars[d].0 += 1;
            self.triad_bars[d].1 += triad as usize;
        }
        // 旋律のペンタトニック
        for m in lead.iter().filter(|m| in_drop(m.beat)) {
            self.penta.0 += 1;
            if penta.contains(&(m.midi - tonic).rem_euclid(12)) {
                self.penta.1 += 1;
            } else if let Some((root, _, _)) = chord_at(&roots, m.beat) {
                *self
                    .outside
                    .entry((m.midi - root).rem_euclid(12))
                    .or_default() += 1;
            }
        }
        // ドロップの前後の和音・遅らせる解決
        for x in &drops {
            let a = (x.at - 1) as f64 * 4.0;
            if let Some((r, tones, _)) = chord_at(&roots, a - 0.5) {
                let v: Vec<i32> = tones.iter().map(|t| r + t).collect();
                *self.pre_drop.entry(chord_kind(r, &v)).or_default() += 1;
            }
            if let Some((r, tones, _)) = chord_at(&roots, a) {
                let v: Vec<i32> = tones.iter().map(|t| r + t).collect();
                *self.drop_head.entry(chord_kind(r, &v)).or_default() += 1;
            }
            let head: Vec<&'static str> = hits
                .iter()
                .filter(|h| h.0 >= a - eps)
                .take(2)
                .filter_map(|h| chord_at(&roots, h.0).map(|c| chord_kind(c.0, &h.2)))
                .collect();
            self.sus_head.0 += 1;
            self.sus_head.1 += (head.len() == 2
                && head[0] == "sus4"
                && !["sus4", "sus2"].contains(&head[1])) as usize;
            let first = |ev: &[(f64, f64)]| {
                ev.iter()
                    .map(|e| e.0)
                    .find(|&b| b >= a - eps)
                    .map_or(0.0, |b| b - a)
            };
            let bv: Vec<(f64, f64)> = bass.iter().map(|e| (e.beat, e.dur)).collect();
            let cv: Vec<(f64, f64)> = hits.iter().map(|e| (e.0, e.1)).collect();
            self.late.0 += first(&bv);
            self.late.1 += first(&cv);
            self.late.2 += 1;
        }
        // キックの 10・14 番目
        let kick = drum_hits(s, "kick");
        let hat = drum_hits(s, "hat");
        for x in &drops {
            for b in 0..x.bars {
                let a = (x.at + b - 1) as f64 * 4.0;
                self.bars += 1;
                let at = |st: f64| kick.iter().any(|k| (k.0 - a - st / 4.0).abs() < eps);
                self.k10 += at(10.0) as usize;
                self.k14 += at(14.0) as usize;
            }
        }
        // ハットのロール (ドロップ・ヴァース): 16 分より細かい間隔で 3 打以上続く塊
        for x in s
            .sections
            .iter()
            .filter(|x| matches!(x.kind, K::Drop | K::Verse))
        {
            for b in 0..x.bars {
                let a = (x.at + b - 1) as f64 * 4.0;
                self.hbars += 1;
                let h: Vec<(f64, u8)> = hat
                    .iter()
                    .filter(|h| h.0 >= a - eps && h.0 < a + 4.0 - eps)
                    .map(|h| ((h.0 - a) * 4.0, h.1))
                    .collect();
                let mut runs: Vec<Vec<(f64, u8)>> = vec![];
                for w in h.windows(2) {
                    if w[1].0 - w[0].0 < 1.0 - eps {
                        match runs.last_mut() {
                            Some(r) if (r.last().unwrap().0 - w[0].0).abs() < eps => r.push(w[1]),
                            _ => runs.push(vec![w[0], w[1]]),
                        }
                    }
                }
                runs.retain(|r| r.len() >= 3);
                let bar = x.at + b;
                let hat_t = s.tracks.iter().filter(|t| t.name == "hat");
                let fbr = hat_t.clone().any(|t| {
                    t.clips.iter().any(|c| {
                        c.param.is_none()
                            && c.clip.starts_with("fbr_")
                            && (c.at.bar..c.at.bar + c.loops.max(1)).contains(&bar)
                    })
                });
                self.fbr_bars += fbr as usize;
                self.roll_tune += (fbr
                    && hat_t.clone().any(|t| {
                        t.clips.iter().any(|c| {
                            c.param.as_deref() == Some("tune")
                                && (c.at.bar..c.at.bar + 4).contains(&bar)
                                && c.clip
                                    .split('_')
                                    .skip(3)
                                    .any(|k| k == (bar - c.at.bar).to_string())
                        })
                    })) as usize;
                self.roll_bars += !runs.is_empty() as usize;
                self.roll_end += runs.iter().any(|r| r.last().unwrap().0 >= 12.0 - eps) as usize;
                self.roll64 += h.windows(2).any(|w| w[1].0 - w[0].0 < 0.5 - eps) as usize;
                for r in &runs {
                    let (f, l) = (r[0].1 as f64, r.last().unwrap().1 as f64);
                    self.rolls += 1;
                    self.roll_up += (l > f) as usize;
                    self.roll_slope += (l - f) / (r.len() - 1) as f64;
                }
            }
        }
        // 和音のうねりの型の切り替え (段の値・速さ `step.*` のオートメーションのある小節)
        let n_pats = s
            .tracks
            .iter()
            .filter(|t| t.name == "chords")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.as_deref().is_some_and(|p| p.starts_with("step.")))
            .map(|c| c.at.bar)
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        self.lfo.0 += n_pats;
        self.lfo.1 += 1;
        self.lfo.2 += (n_pats >= 1) as usize;
        // 先取り: ドロップの和音の変わり目 (根音か構成音が変わる所) の 16 分〜半拍前に、次の和音の構成音 (+9 度) だけの発音
        for w in roots.windows(2) {
            let t = w[1].0;
            if !in_drop(t) || !in_drop(t - 0.5) || (w[0].1 == w[1].1 && w[0].2 == w[1].2) {
                continue;
            }
            self.changes += 1;
            let fits = |r: i32, tones: &[i32], v: &[i32]| {
                v.iter().all(|m| {
                    let x = (m - r).rem_euclid(12);
                    tones.contains(&x) || x == 2
                })
            };
            self.antic += hits.iter().any(|h| {
                h.0 >= t - 0.5 - eps
                    && h.0 <= t - 0.25 + eps
                    && fits(w[1].1, &w[1].2, &h.2)
                    && !fits(w[0].1, &w[0].2, &h.2)
            }) as usize;
        }
    }

    fn report(&self) -> String {
        let pct = |m: &std::collections::BTreeMap<&str, usize>| {
            let all: usize = m.values().sum();
            m.iter()
                .map(|(k, v)| format!("{k} {:.2}", *v as f64 / all.max(1) as f64))
                .collect::<Vec<_>>()
                .join(" / ")
        };
        let v = &self.voicing;
        let n = self.bars.max(1) as f64;
        let hb = self.hbars.max(1) as f64;
        format!(
            "和音の種類 ドロップ: {}\n和音の種類 ほか: {}\n三和音だけの小節 ドロップ {}/{} ほか {}/{}\n\
             ボイシング (ドロップ): 幅 {:.1} 半音、オクターブを超える {:.2}、2 半音以下の隣がある {:.2}、隣の間隔 {:.1}\n\
             旋律のペンタトニック {:.2} ({} 音)、外の音 (和音の根音から) {:?}\n\
             ドロップの頭の sus4 → 解決 {}/{}、ドロップの前の和音 {:?}、ドロップの頭の和音 {:?}、頭からの遅れ ベース {:.2} 拍 / 和音 {:.2} 拍\n\
             スケール {:?}\n\
             キック 10 番目 {:.2} / 14 番目 {:.2}\n\
             ハット: ロールのある小節 {:.2}、4 拍目にかかる {:.2}、64 分 {:.2}、ロール {} 個のうち上がる {:.2}、1 打の増分 {:.1}、ロールの型の小節のうち音程を動かす {:.2}\n\
             うねりの型の切り替え 1 曲 {:.2} 回、切り替えのある曲 {}/{}\n\
             先取り {}/{} ({:.2})",
            pct(&self.kinds[0]),
            pct(&self.kinds[1]),
            self.triad_bars[0].1,
            self.triad_bars[0].0,
            self.triad_bars[1].1,
            self.triad_bars[1].0,
            v.1 as f64 / v.0.max(1) as f64,
            v.2 as f64 / v.0.max(1) as f64,
            v.3 as f64 / v.0.max(1) as f64,
            v.4 as f64 / v.5.max(1) as f64,
            self.penta.1 as f64 / self.penta.0.max(1) as f64,
            self.penta.0,
            self.outside,
            self.sus_head.1,
            self.sus_head.0,
            self.pre_drop,
            self.drop_head,
            self.late.0 / self.late.2.max(1) as f64,
            self.late.1 / self.late.2.max(1) as f64,
            self.modes,
            self.k10 as f64 / n,
            self.k14 as f64 / n,
            self.roll_bars as f64 / hb,
            self.roll_end as f64 / hb,
            self.roll64 as f64 / hb,
            self.rolls,
            self.roll_up as f64 / self.rolls.max(1) as f64,
            self.roll_slope / self.rolls.max(1) as f64,
            self.roll_tune as f64 / self.fbr_bars.max(1) as f64,
            self.lfo.0 as f64 / self.lfo.1.max(1) as f64,
            self.lfo.2,
            self.lfo.1,
            self.antic,
            self.changes,
            self.antic as f64 / self.changes.max(1) as f64,
        )
    }
}

/// ユーザーの仕様 (docs/genres/future-bass.md 12 章) の照合 (seed 1〜30 のドロップ、`--nocapture` で値を出す。表は 13 章):
/// キックは 1 拍目 (裏拍の位置は数えて出すだけ。主旋律に合わせる: `future_bass_main_rhythm`)、区切りの連打があり、ドロップ直前の 7 割以上で連打。
/// クラップは 3 拍目の頭だけで、スネアと重なり、後半に弱いゴースト (パーカッション。スネアのゴーストは 20 章でやめた)。ハットは 16 分の裏・32 分 / 3 連があり、休符の 16 分が
/// 3〜6 割・1 小節の最長の休符が平均 2 以上、ベロシティの標準偏差 10 以上。オープンハットは短く (減衰 0.3 以下)。パーカッションは
/// 16 分の裏。和音はクラップでだけ沈む (キックでは沈めない。20.7)。和音とベースが両方止まる 16 分が 1 割以上。
/// 1 拍目に和音の発音。主旋律とキックの重なりは数えて出すだけ。ビルドのハットはドロップの
/// 1.15 倍以上。130〜170 BPM。
/// ユーザーの追加の説明 (15 章、`Spec2`。表は 16 章): ドロップの和音に 7 度・9 度 (三和音は 15 % 以下)、オープンボイシング、
/// 旋律の 7 割以上がペンタトニック、ドロップの頭の sus4 → 解決、小節の終わりのロール (64 分・だんだん強く・
/// 音程が上がる)、うねりの周期の切り替え、先取り 25 % 以上
#[test]
fn future_bass_spec() {
    let mut x = Spec::default();
    let mut y = Spec2::default();
    let mut ohat = 0.0f32;
    for seed in 1..=30 {
        let s = generate(Genre::FutureBass, seed, &Options::default());
        y.add(&s);
        if let Some(crate::score::Instrument::Drum(d)) =
            s.tracks.iter().find(|t| t.name == "ohat").map(|t| &t.inst)
        {
            ohat = ohat.max(d.decay);
        }
        x.add(&s);
    }
    println!(
        "{}\nオープンハットの減衰 {ohat:.2}\n{}",
        x.report(),
        y.report()
    );
    let n = x.bars.max(1) as f64;
    let r = |v: usize| v as f64 / n;
    let n16 = x.n16.max(1) as f64;
    let mut bad = vec![];
    let mut want = |ok: bool, what: &str| {
        if !ok {
            bad.push(what.to_string());
        }
    };
    want(r(x.k1) >= 0.95, "キックの 1 拍目");
    want(r(x.kfill) >= 0.03, "区切りのキックの連打");
    want(
        x.kfill_pre.0 as f64 >= 0.7 * x.kfill_pre.1 as f64,
        "ドロップ直前のキックの連打",
    );
    let claps: usize = x.clap_pos.iter().sum();
    want(
        x.clap_pos[8] as f64 >= 0.95 * claps as f64,
        "クラップの位置",
    );
    want(r(x.layer) >= 0.9, "スネアとクラップの重ね");
    want(r(x.ghost) >= 0.9, "後半のゴースト");
    want(
        r(x.hat16) >= 0.9 && r(x.hat_fine) >= 0.3,
        "ハットの 16 分・32 分・3 連",
    );
    let rest = x.hat_rest as f64 / n16;
    want(
        (0.3..=0.6).contains(&rest) && r(x.hat_run) >= 2.0,
        "ハットの休符",
    );
    want(ohat <= 0.3 && r(x.ohat) >= 0.9, "短いオープンハット");
    want(
        x.perc.1 as f64 >= 0.9 * x.perc.0 as f64,
        "パーカッションの 16 分の裏",
    );
    let vm = x.vel.0 / x.vel.2.max(1) as f64;
    want(
        (x.vel.1 / x.vel.2.max(1) as f64 - vm * vm).sqrt() >= 10.0,
        "ハットのベロシティの変化",
    );
    want(
        x.kduck == 0 && x.dips.1 > 0,
        "和音はクラップでだけ沈む (キックでは沈めない)",
    );
    want(x.both as f64 / n16 >= 0.1, "和音とベースが止まる");
    want(r(x.c1) >= 0.95, "1 拍目の和音");
    let hat_ratio = x.build_hat.0 as f64 / x.build_hat.1.max(1) as f64 / (x.hat_n as f64 / n);
    want(hat_ratio >= 1.15, "ビルドの刻み");
    want(x.bpm.0 >= 130.0 && x.bpm.1 <= 170.0, "BPM");
    // 15 章 (ユーザーの追加の説明): 和声
    let all: usize = y.kinds[0].values().sum();
    let k = |n: &str| *y.kinds[0].get(n).unwrap_or(&0) as f64 / all.max(1) as f64;
    want(
        k("triad") <= 0.15 && y.triad_bars[0].1 * 20 <= y.triad_bars[0].0,
        "ドロップの和音に 7 度・9 度",
    );
    want(
        k("maj7") >= 0.15 && k("m9") >= 0.08 && k("add9") >= 0.08,
        "maj7・m9・add9",
    );
    let v = &y.voicing;
    want(
        v.1 as f64 >= 13.0 * v.0 as f64 && v.2 * 10 >= v.0 * 8 && v.3 * 20 <= v.0,
        "オープンボイシング",
    );
    want(y.penta.1 * 10 >= y.penta.0 * 7, "旋律のペンタトニック");
    want(
        y.sus_head.1 * 4 >= y.sus_head.0,
        "ドロップの頭の sus4 → 解決",
    );
    // リズム
    // キックの 10・14 番目は数えて出すだけ (キックは主旋律に合わせる。`future_bass_main_rhythm`。20.7)
    let hb = y.hbars.max(1) as f64;
    want(
        y.roll_bars as f64 >= 0.4 * hb
            && y.roll_end as f64 >= 0.3 * hb
            && y.roll64 as f64 >= 0.03 * hb
            && y.roll_up * 10 >= y.rolls * 9,
        "ハットのロール (小節の終わり・64 分・だんだん強く)",
    );
    want(y.roll_tune * 10 >= y.fbr_bars * 9, "ロールのハットの音程");
    want(y.lfo.2 * 10 >= y.lfo.1 * 9, "うねりの周期の切り替え");
    want(y.antic * 4 >= y.changes, "先取り");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーザーの回答 7 通目 (docs/genres/future-bass.md 17 章):
/// - ドリアは曲の 5〜15 % (200 曲)。短調の一部をドリアに替えた分だけで、長調・リディアの割合は変えない
/// - ドリアの曲の和音: ♭6 を含む和音は経過の減七だけ (ドリアの vi° は IV に置き換わる)。半分以上の曲で ♮6 を含む IV の長三和音
/// - 定番どおりと確認された 2 点を固定: ドロップの頭の sus4 → 次の発音で解決 (25 % 以上、`future_bass_spec` と同じ数え方)、
///   先取りは和音だけで、サブベースは変わり目の前に次の和音の根音へ移らない (16 分〜半拍前に移るのは 2 % 以下)
#[test]
fn future_bass_answers() {
    use crate::score::Scale as Sc;
    let mut modes: std::collections::BTreeMap<String, usize> = Default::default();
    let (mut dorian, mut iv_major) = (0, 0);
    let mut bad = vec![];
    for seed in 1..=200 {
        let s = generate(Genre::FutureBass, seed, &Options::default());
        let scale = s.key[0].scale;
        *modes.entry(format!("{scale:?}")).or_default() += 1;
        if scale != Sc::Dorian {
            continue;
        }
        dorian += 1;
        let tonic = s.key[0].root.midi.rem_euclid(12);
        let roots = chord_roots(&s);
        let mut iv = false;
        for (t, r, tones) in &roots {
            let has = |x: i32| tones.iter().any(|&m| (r + m - tonic).rem_euclid(12) == x);
            let dim7 = tones.contains(&3) && tones.contains(&6) && tones.contains(&9);
            if has(8) && !dim7 {
                bad.push(format!("{seed}: 拍 {t} の和音 {r} {tones:?} に ♭6"));
            }
            iv |= (r - tonic).rem_euclid(12) == 5 && tones.contains(&4);
        }
        iv_major += iv as usize;
    }
    // 先取りとベース (seed 1〜30 のドロップ)
    let (mut changes, mut bass_ahead) = (0, 0);
    let mut y = Spec2::default();
    for seed in 1..=30 {
        let s = generate(Genre::FutureBass, seed, &Options::default());
        y.add(&s);
        let eps = 1e-6;
        let roots = chord_roots(&s);
        let bass = crate::compose::stats::expand(&s, "bass");
        let in_drop = |t: f64| {
            s.sections.iter().any(|x| {
                x.kind == K::Drop
                    && t >= (x.at - 1) as f64 * 4.0 - eps
                    && t < (x.at + x.bars - 1) as f64 * 4.0 - eps
            })
        };
        for w in roots.windows(2) {
            let t = w[1].0;
            if !in_drop(t) || !in_drop(t - 0.5) || w[0].1 == w[1].1 {
                continue;
            }
            changes += 1;
            bass_ahead += bass.iter().any(|e| {
                e.beat >= t - 0.5 - eps
                    && e.beat <= t - 0.25 + eps
                    && e.midi.rem_euclid(12) == w[1].1
            }) as usize;
        }
    }
    let n = modes.values().sum::<usize>() as f64;
    println!(
        "スケール {modes:?}・ドリア {:.3}・♮6 の IV の長三和音のある曲 {iv_major}/{dorian}\n\
         ドロップの頭の sus4 → 解決 {}/{}・先取り {}/{}・根音の変わり目の前にベースが移る {bass_ahead}/{changes}",
        dorian as f64 / n,
        y.sus_head.1,
        y.sus_head.0,
        y.antic,
        y.changes
    );
    if !(0.05..=0.15).contains(&(dorian as f64 / n)) {
        bad.push(format!("ドリア {dorian} / {n}"));
    }
    if iv_major * 2 < dorian {
        bad.push(format!("♮6 の IV の長三和音のある曲 {iv_major}/{dorian}"));
    }
    if y.sus_head.1 * 4 < y.sus_head.0 {
        bad.push(format!("ドロップの頭の sus4 → 解決 {:?}", y.sus_head));
    }
    if y.antic * 4 < y.changes || bass_ahead * 50 > changes {
        bad.push(format!(
            "先取り {}/{}・ベースが先に移る {bass_ahead}/{changes}",
            y.antic, y.changes
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ドロップの和音・ベース・主旋律とその重ねは、打点は型のまま、音を 16 分で切る (docs/genres/future-bass.md 28 章。seed 1〜30):
/// どの音も 16 分以下。ベースの 1 小節の打点は主な型か句の終わりの崩しのどれかで、和音はその全部で鳴る。ドロップの外の和音は
/// 伸ばしたまま
#[test]
fn future_bass_staccato() {
    const PATS: [&[usize]; 4] = [
        &[0, 4, 8, 11, 14],
        &[0, 4, 8],
        &[0, 4, 8, 11],
        &[0, 4, 8, 11, 13, 15],
    ];
    let mut bad = vec![];
    for seed in 1..=30 {
        let s = generate(Genre::FutureBass, seed, &Options::default());
        let ev = |t: &str| crate::compose::stats::expand(&s, t);
        let drops: Vec<_> = s.sections.iter().filter(|x| x.kind == K::Drop).collect();
        let in_drop = |t: f64| {
            let bar = (t / 4.0 + 1e-6).floor() as u32 + 1;
            drops.iter().any(|d| (d.at..d.at + d.bars).contains(&bar))
        };
        for t in ["chords", "bass", "bass_hi", "lead", "lead2"] {
            let harm = crate::compose::stats::expand_harm(&s, t);
            let long = |e: &&crate::compose::stats::Ev| in_drop(e.beat) && e.dur > 0.25 + 1e-6;
            if let Some(e) = ev(t).iter().chain(&harm).find(long) {
                bad.push(format!("{seed}: {t} の {} 拍目が {} 拍", e.beat, e.dur));
            }
        }
        let (chords, bass) = (ev("chords"), ev("bass"));
        if !chords.iter().any(|e| !in_drop(e.beat) && e.dur >= 1.0) {
            bad.push(format!("{seed}: ドロップの外の和音が短い"));
        }
        for bar in drops.iter().flat_map(|d| d.at..d.at + d.bars) {
            let steps = |v: &[crate::compose::stats::Ev]| -> Vec<usize> {
                let t0 = (bar - 1) as f64 * 4.0;
                let mut x: Vec<usize> = v
                    .iter()
                    .map(|e| ((e.beat - t0) * 4.0).round())
                    .filter(|q| (0.0..16.0).contains(q))
                    .map(|q| q as usize)
                    .collect();
                x.dedup();
                x
            };
            let (c, b) = (steps(&chords), steps(&bass));
            if !PATS.contains(&&b[..]) || b.iter().any(|x| !c.contains(x)) {
                bad.push(format!("{seed}: {bar} 小節の打点 ベース {b:?} 和音 {c:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
