//! synthwave 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use std::collections::BTreeSet;

pub(super) const LIMITS: Limits = Limits {
    // シンセウェーブは短調の哀愁が主 (docs/genres.md「シンセウェーブ」)。長調・ミクソリディアは 4.5 割
    minor_max: 0.8,
    // キックのキレ: -6.4 → -8.1、-9.1 → -6.2、245 → 225
    kick: Some((-7.3, -7.5, 232.0)),
    ..Limits::DEFAULT
};

/// シンセウェーブらしい音 (docs/sound_design.md「シンセウェーブ」): ヴァース (落ちサビを除く) のキックは 1・3 拍 + 小節の最後の 16 分
/// (毎小節の 1 拍目、2・4 拍目の頭には無い)、ドロップ (サビ) は 4 つ打ち。2・4 拍のスネア (clap のトラック) は
/// ドロップの毎小節で他の拍には無い。スネアはゲートリバーブ: 1 発の 100〜180 ms がまだ頭の -20 dB 以内 (尾が残る) で、
/// 300 ms 以降は -40 dB 以下 (ゲートで切れる)。ハットはストレート (スウィング無し) で、2 小節周期のフリックの型を使う。
/// リードはモノのグライドのアナログリード。ベース・リード・アルペジオ・スタブの 3.2〜8 kHz に刺さる山が無く、
/// ベース・リードの 4 kHz 以上は全体の -12 dB 以下。ドロップのうちフェイクドロップ (ハーフタイム) は除く
#[test]
fn synthwave_sound() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    for &seed in &SEEDS {
        let s = generate(Genre::Synthwave, seed, &Options::default());
        // 落ちサビ (種類は verse。キック無し) は除く。歌もの型 (2026-12-14) で大サビの前に入るようになった
        let (kick, n) = beat_hist_where(&s, "kick", |x| {
            x.kind == K::Verse && !x.name.starts_with("quiet")
        });
        if n > 0
            && (kick.get(&0) != Some(&n)
                || kick.contains_key(&4)
                || kick.contains_key(&12)
                || kick.keys().any(|k| ![0, 8, 15].contains(k)))
        {
            bad.push(format!("{seed}: ヴァースのキック {kick:?} / {n} 小節"));
        }
        // フェイクドロップ (ハーフタイム) は除く
        let real = |x: &crate::score::Section| x.kind == K::Drop && !x.name.contains("fake");
        let (kick, n) = beat_hist_where(&s, "kick", real);
        if [0, 4, 8, 12].iter().any(|b| kick.get(b) != Some(&n)) {
            bad.push(format!("{seed}: ドロップのキック {kick:?} / {n} 小節"));
        }
        let (snare, n) = beat_hist_where(&s, "clap", real);
        if snare.get(&4) != Some(&n) || snare.get(&12) != Some(&n) || snare.len() != 2 {
            bad.push(format!("{seed}: ドロップのスネア {snare:?} / {n} 小節"));
        }
        // スウィングは clip を `<名前>_sw` に差し替える (sound::groove)
        let hat = s.tracks.iter().find(|t| t.name == "hat").unwrap();
        if hat.clips.iter().any(|c| c.clip.ends_with("_sw")) {
            bad.push(format!("{seed}: ハットがスウィング"));
        }
        if !hat.clips.iter().any(|c| c.clip == "sw_hat") {
            bad.push(format!("{seed}: フリックのハットが無い"));
        }
        match &s.tracks.iter().find(|t| t.name == "lead").unwrap().inst {
            crate::score::Instrument::Synth(p)
                if matches!(
                    p.preset,
                    Some(crate::synth::Preset::SynthLead | crate::synth::Preset::SynthSquareLead)
                ) && p.voices == 1
                    && p.glide > 0.0 => {}
            _ => bad.push(format!("{seed}: リードがモノのグライドでない")),
        }
    }
    // ゲートリバーブのスネア 1 発 (145 BPM の 2 小節)
    let x = render_one(
        "{type: drum, kind: snare, kit: retro, tone: 0.55}",
        "{ notes: \"x:1\" }",
        "1",
        "none",
        2,
    )
    .pcm;
    let win = |a: f64, b: f64| {
        let (i, j) = ((a * 48.0) as usize * 2, (b * 48.0) as usize * 2);
        rms_db(&x[i.min(x.len())..j.min(x.len())])
    };
    let (head, body, tail) = (win(0.0, 30.0), win(100.0, 180.0), win(300.0, 1000.0));
    println!("ゲートのスネア: 頭 {head:.1} / 100〜180 ms {body:.1} / 300 ms〜 {tail:.1} dB");
    if body < head - 20.0 || tail > head - 40.0 {
        bad.push(format!("ゲート {head:.1} / {body:.1} / {tail:.1}"));
    }
    let s = generate(Genre::Synthwave, SEEDS[0], &Options::default());
    let (idx, hf) = track_hf(&s, &["bass", "lead", "arp", "chords", "clap", "hat"]);
    for (&i, h) in idx.iter().zip(&hf) {
        let t = s.tracks[i].name.as_str();
        let r4 = h.ratio_db(4000.0);
        println!("{t}: >4k {r4:.1} / 3.2〜8k の山 {:+.1} dB", h.peak_3k8k());
        // ハット・スネアのノイズは元から高域が主なので見るだけ (音程のあるパートを検査する)
        let tonal = !matches!(t, "clap" | "hat");
        if tonal && (h.peak_3k8k() > 0.0 || (matches!(t, "bass" | "lead") && r4 > -12.0)) {
            bad.push(format!(
                "{t}: 4 kHz 以上 {r4:.1} dB、山 {:+.1} dB",
                h.peak_3k8k()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// シンセウェーブの形 (20 曲、docs/genres.md「シンセウェーブ」): 104〜116 BPM、短調系 (3 度が短い) が 4 割以上、
/// セットアップ 8 小節と 8 小節単位のセクション、曲の長さ 2:00〜5:00。ドロップのベースは 16 分の連打かオクターブ
/// (`bass_sw16`・`bass_oct`・`bass_oct16`) で、連打の型は強弱が無い。最後のドロップにリード・スタブ・パッド・
/// アルペジオが揃う。タムのフィルは 15 曲以上
#[test]
fn synthwave_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let (mut minor, mut toms) = (0, 0);
    let n = 20;
    let even = rhythm::BASS.iter().find(|x| x.0 == "bass_sw16").unwrap();
    if even.1.contains('@') {
        bad.push("bass_sw16 に強弱がある".into());
    }
    for seed in 1..=n {
        let s = generate(Genre::Synthwave, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(104.0..=116.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        minor += (s.key[0].scale.semis(2) == 3) as u64;
        // 4 小節のセクションは雛形の宣言 (器楽型のビルド) だけ
        let unit = if tpl_four(Genre::Synthwave) { 4 } else { 8 };
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % unit != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        let bass: BTreeSet<String> = s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none())
            .filter(|c| {
                s.sections
                    .iter()
                    .any(|x| x.kind == SectionKind::Drop && x.at == c.at.bar)
            })
            .map(|c| c.clip.trim_end_matches("_f").to_string())
            .collect();
        if bass
            .iter()
            .any(|c| !["bass_sw16", "bass_oct", "bass_oct16"].contains(&c.as_str()))
        {
            bad.push(format!("{seed}: ドロップのベース {bass:?}"));
        }
        toms += s
            .tracks
            .iter()
            .filter(|t| t.name == "toms")
            .any(|t| !t.clips.is_empty()) as u64;
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .unwrap();
        // リフが主役の曲 (回答 6) は主旋律の代わりにリフ (stab_loop)
        let lead = if super::super::common::riff_only(Genre::Synthwave, &s) {
            "stab_loop"
        } else {
            "lead"
        };
        for t in [lead, "chords", "pad", "arp"] {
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
    println!("短調系 {minor} / {n}、タムのフィル {toms} / {n}");
    if minor * 10 < n * 4 || toms < 15 {
        bad.push(format!("短調系 {minor}、タム {toms}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標 (docs/genres/synthwave.md。1 曲の値。ドロップ = サビ、フェイクは除く)
#[derive(Debug, Default, Clone, Copy)]
struct Src {
    /// テンポ、曲の長さ (秒)、最初のサビまでの小節、転調のある曲
    bpm: f64,
    secs: f64,
    intro: f64,
    lift: f64,
    /// ヴァースのうちキックが 1・3 拍型 (2・4 拍の頭に無い) の小節の割合、サビのうち 4 つ打ちの小節の割合
    verse_13: f64,
    drop_four: f64,
    /// サビの 2・4 拍のスネア (clap のトラック) の小節の割合、ハットの発音位置 / 小節
    snare24: f64,
    hat_npb: f64,
    /// サビのベースの音数 / 小節、1 小節の音程の種類、和音のベース音 (オクターブ違いを含む) の割合
    bass_npb: f64,
    bass_pcs_bar: f64,
    bass_root: f64,
    /// サビでアルペジオの鳴る小節の割合と発音位置 / 小節 (鳴る小節で)
    arp_bars: f64,
    arp_npb: f64,
    /// サビで主題 (lead) の鳴る小節の割合、和音の数 / 小節 (曲全体)
    lead_bars: f64,
    chord_rate: f64,
    /// タムのフィルのある曲、ヴァースのある曲
    toms: f64,
    verse: f64,
}

fn src_metrics(s: &crate::score::Score) -> Src {
    use crate::score::SectionKind as K;
    use std::collections::{BTreeMap, BTreeSet};
    let mut r = Src {
        bpm: s.tempo[0].bpm,
        secs: s.bars as f64 * 240.0 / s.tempo[0].bpm,
        lift: (s.key.len() > 1) as u32 as f64,
        ..Src::default()
    };
    r.intro = s
        .sections
        .iter()
        .find(|x| x.kind == K::Drop)
        .map_or(0, |x| x.at - 1) as f64;
    r.verse = s.sections.iter().any(|x| x.kind == K::Verse) as u32 as f64;
    r.toms = s
        .tracks
        .iter()
        .any(|t| t.name == "toms" && !t.clips.is_empty()) as u32 as f64;
    // 小節ごとの 16 分の発音位置
    let per_bar = |name: &str| -> BTreeMap<u32, BTreeSet<u32>> {
        let mut m: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for e in stats::expand(s, name) {
            m.entry((e.beat / 4.0) as u32 + 1)
                .or_default()
                .insert(((e.beat % 4.0) * 4.0).round() as u32);
        }
        m
    };
    let (kick, clap, hat) = (per_bar("kick"), per_bar("clap"), per_bar("hat"));
    let bars = |pick: &dyn Fn(&crate::score::Section) -> bool| -> Vec<u32> {
        s.sections
            .iter()
            .filter(|x| pick(x))
            .flat_map(|x| x.at..x.at + x.bars)
            .collect()
    };
    let verse = bars(&|x| x.kind == K::Verse && !x.name.starts_with("quiet"));
    let drop = bars(&|x| x.kind == K::Drop && !x.name.contains("fake"));
    let frac = |v: &[u32], f: &dyn Fn(u32) -> bool| {
        v.iter().filter(|&&b| f(b)).count() as f64 / v.len().max(1) as f64
    };
    let has = |m: &BTreeMap<u32, BTreeSet<u32>>, b: u32, p: u32| {
        m.get(&b).is_some_and(|x| x.contains(&p))
    };
    r.verse_13 = frac(&verse, &|b| {
        has(&kick, b, 0) && has(&kick, b, 8) && !has(&kick, b, 4) && !has(&kick, b, 12)
    });
    r.drop_four = frac(&drop, &|b| [0, 4, 8, 12].iter().all(|&p| has(&kick, b, p)));
    r.snare24 = frac(&drop, &|b| has(&clap, b, 4) && has(&clap, b, 12));
    let nd = drop.len().max(1) as f64;
    r.hat_npb = drop
        .iter()
        .map(|b| hat.get(b).map_or(0, |x| x.len()))
        .sum::<usize>() as f64
        / nd;
    let dset: BTreeSet<u32> = drop.iter().copied().collect();
    let bar_of = |e: &stats::Ev| (e.beat / 4.0) as u32 + 1;
    let bass: Vec<stats::Ev> = stats::expand(s, "bass")
        .into_iter()
        .filter(|e| dset.contains(&bar_of(e)))
        .collect();
    r.bass_npb = bass.len() as f64 / nd;
    let mut pcs: BTreeMap<u32, BTreeSet<i32>> = BTreeMap::new();
    for e in &bass {
        pcs.entry(bar_of(e))
            .or_default()
            .insert(e.midi.rem_euclid(12));
    }
    r.bass_pcs_bar = pcs.values().map(|x| x.len()).sum::<usize>() as f64 / pcs.len().max(1) as f64;
    // その小節の和音のベース音 (小節に 2 つあるときはどちらか)
    let line = stats::bass_line(s);
    r.bass_root = bass
        .iter()
        .filter(|e| {
            line.iter()
                .filter(|c| c.bar == bar_of(e))
                .any(|c| c.midi.rem_euclid(12) == e.midi.rem_euclid(12))
        })
        .count() as f64
        / bass.len().max(1) as f64;
    let arp = per_bar("arp");
    r.arp_bars = frac(&drop, &|b| arp.contains_key(&b));
    let ab: Vec<usize> = drop
        .iter()
        .filter_map(|b| arp.get(b).map(|x| x.len()))
        .collect();
    r.arp_npb = ab.iter().sum::<usize>() as f64 / ab.len().max(1) as f64;
    let lead = per_bar("lead");
    r.lead_bars = frac(&drop, &|b| lead.contains_key(&b));
    r.chord_rate = line.len() as f64 / s.bars as f64;
    r
}

/// 本場との照合 (30 曲。docs/genres/synthwave.md の照合の章): 出典どおりの点を固定する。テンポは 80〜118 の帯の中、
/// ヴァースのキックは 1・3 拍・サビは 4 つ打ち (出典は両方を挙げる)、サビの 2・4 拍のスネア、8 分以上のハット、
/// サビのベースは和音のベース音 (オクターブ違いを含む) の 8 分 / 16 分の連打、アルペジオがサビの大半で鳴る、
/// 1 小節 1 和音前後、タムのフィル、歌もの型 (ヴァースがある)。`--nocapture` で値と旋法を出す (参考に deep-house も)
#[test]
fn synthwave_source() {
    let n = 30;
    let mut sums = vec![];
    for g in [Genre::Synthwave, Genre::DeepHouse] {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            for (a, b) in [
                (&mut m.bpm, x.bpm),
                (&mut m.secs, x.secs),
                (&mut m.intro, x.intro),
                (&mut m.lift, x.lift),
                (&mut m.verse_13, x.verse_13),
                (&mut m.drop_four, x.drop_four),
                (&mut m.snare24, x.snare24),
                (&mut m.hat_npb, x.hat_npb),
                (&mut m.bass_npb, x.bass_npb),
                (&mut m.bass_pcs_bar, x.bass_pcs_bar),
                (&mut m.bass_root, x.bass_root),
                (&mut m.arp_bars, x.arp_bars),
                (&mut m.arp_npb, x.arp_npb),
                (&mut m.lead_bars, x.lead_bars),
                (&mut m.chord_rate, x.chord_rate),
                (&mut m.toms, x.toms),
                (&mut m.verse, x.verse),
            ] {
                *a += b / n as f64;
            }
        }
        println!("{g:?}: {m:?} 旋法 {scales:?}");
        sums.push(m);
    }
    let t = sums[0];
    let checks = [
        ("テンポ", (100.0..=118.0).contains(&t.bpm)),
        ("ヴァースのキック 1・3 拍", t.verse_13 >= 0.9),
        ("サビの 4 つ打ち", t.drop_four >= 0.9),
        ("2・4 拍のスネア", t.snare24 >= 0.95),
        ("ハット 8 分以上", t.hat_npb >= 8.0),
        ("ベースの連打", t.bass_npb >= 8.0 && t.bass_pcs_bar <= 1.3),
        ("ベースは和音のベース音", t.bass_root >= 0.9),
        ("アルペジオ", t.arp_bars >= 0.5),
        ("1 小節 1 和音前後", (0.6..=1.4).contains(&t.chord_rate)),
        ("タムのフィル", t.toms >= 0.6),
        ("ヴァースのある曲", t.verse >= 0.9),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {t:?}");
}

/// ユーザーの仕様 (docs/genres/synthwave.md 11 章、回答 5 通目) の 60 曲:
/// - 転調 (上げる転調・一時転調) のある曲は 1 割以下、同じキーのままの盛り上げのタムのフィルは 8 割以上の曲
/// - サックス風のソロ (`sax`) が 5〜9 割の曲で、曲の後半 (C メロ・最後のサビの直前のブレイク・アウトロ) だけで鳴る。音色は
///   ノコギリ波・レゾナンス 0.3 以上・頭のピッチのしゃくり上げ (env2 → ピッチが負)・ビブラート ±0.3 半音以上・ホールの
///   mix 0.3 以上。リバーブは 1 曲 7 本まで (`sound_chains` と同じ数え方)。アウトロで鳴る曲は 1.5〜3.5 割 (回答 6: 2〜3 割)
/// - 器楽型 (A メロ・B メロの無い漸進型) が雛形の宣言の割合 ±0.15 の曲。器楽型は A メロ (vox) が無く、主題 (lead) はサビ (drop) だけで
///   鳴り、最後のサビの直前 (ビルドを挟む) にブレイクがある。器楽型の 5 割以上の曲で後半にサックスのソロ
/// - 器楽型の 2〜5 割 (回答 6: 3〜4 割) はリフが主役: どのドロップにも主題 (lead) が無く、全小節でリフ (`stab_loop`) が
///   鳴り、和音 (`chords`) はブラス
/// - issue #15: 器楽型のビルドにスネアロール (`roll*`・ピッチのランプ) が無くタムがある。歌もの型の間奏 → 大サビは
///   間奏の最後の 2 小節にタム、最後の 4 小節にライザーがある
///
/// `--nocapture` で値を出す
#[test]
fn synthwave_spec() {
    use crate::fx::FxSpec;
    use crate::score::Instrument;
    use crate::synth::{ModDst, ModSrc, Wave};
    use std::collections::BTreeMap;
    let n = 60;
    let (mut modulated, mut toms, mut sax) = (0, 0, 0);
    let (mut inst, mut inst_sax, mut outro_sax, mut inst_riff) = (0, 0, 0, 0);
    let (mut outro_notes, mut accents) = ((0, 0), (0u32, 0u32));
    let (mut builds, mut breaks) = ((0u32, 0u32), (0u32, 0u32));
    let mut where_: BTreeMap<String, usize> = BTreeMap::new();
    let mut verse32 = (0u32, 0u32);
    let mut silent: BTreeMap<bool, u32> = BTreeMap::new();
    let mut bad = vec![];
    for seed in 1..=n {
        let s = generate(Genre::Synthwave, seed, &Options::default());
        modulated += (s.key.len() > 1) as usize;
        toms += s
            .tracks
            .iter()
            .any(|t| t.name == "toms" && !t.clips.is_empty()) as usize;
        let reverbs = s
            .tracks
            .iter()
            .filter(|t| !t.name.starts_with("chime_"))
            .flat_map(|t| &t.fx)
            .filter(|f| matches!(f, FxSpec::Reverb(_)))
            .count();
        if reverbs > 7 {
            let names: Vec<_> = s
                .tracks
                .iter()
                .filter(|t| t.fx.iter().any(|f| matches!(f, FxSpec::Reverb(_))))
                .map(|t| t.name.as_str())
                .collect();
            bad.push(format!("{seed}: リバーブ {reverbs} 本 {names:?}"));
        }
        // issue #15: 器楽型のビルドはスネアロール (32 分・ピッチ上昇) でなくタムロール、歌もの型の間奏 → 大サビは最後の
        // 2 小節にタムのフィル・4 小節にライザー
        let on = |track: &str, lo: u32, hi: u32, f: &dyn Fn(&crate::score::Placement) -> bool| {
            s.tracks
                .iter()
                .filter(|t| t.name == track)
                .flat_map(|t| &t.clips)
                .any(|c| (lo..hi).contains(&c.at.bar) && f(c))
        };
        let song = s.sections.iter().any(|x| x.name.starts_with("A melo"));
        for w in s.sections.windows(2) {
            let (x, e) = (&w[0], w[0].at + w[0].bars);
            if x.name.starts_with("build") {
                builds.0 += 1;
                let snare_roll = on("snare", x.at, e, &|c| {
                    c.clip.starts_with("roll") || c.param.as_deref() == Some("tune")
                });
                let toms = on("toms", x.at, e, &|c| c.param.is_none());
                builds.1 += (!snare_roll && toms) as u32;
                if snare_roll || !toms {
                    bad.push(format!(
                        "{seed}: ビルド {} (スネアロール {snare_roll}・タム {toms})",
                        x.at
                    ));
                }
            }
            if song && x.name.starts_with("break") && w[1].name.starts_with("drop") {
                breaks.0 += 1;
                let toms = on("toms", e - 2, e, &|c| c.param.is_none());
                let riser = on("riser", e - 4, e, &|c| c.param.is_none());
                breaks.1 += (toms && riser) as u32;
                if !toms || !riser {
                    bad.push(format!(
                        "{seed}: 間奏 {} → 大サビ (タム {toms}・ライザー {riser})",
                        x.at
                    ));
                }
            }
        }
        // issue #15 (docs/genres/synthwave.md 16.3): 器楽型の 32 小節のヴァースは後半 16 小節に主題の断片 (鍵盤)。前半・
        // 16 小節のヴァース・歌もの型の A メロには鍵盤が無い。最初のサビの前の主旋律の無い小節の連なりは 40 (16 小節のヴァース
        // の曲の最長 = セットアップ 8 + イントロ 16 + ヴァース 16) まで
        let bar = |e: &stats::Ev| (e.beat / 4.0) as u32 + 1;
        let keys: Vec<u32> = stats::expand(&s, "keys").iter().map(bar).collect();
        for x in s
            .sections
            .iter()
            .filter(|x| x.name.starts_with("verse") || x.name.starts_with("A melo"))
        {
            let long = !song && x.bars >= 32;
            let h = x.at + if long { x.bars - 16 } else { x.bars };
            let count = |lo: u32, hi: u32| keys.iter().filter(|b| (lo..hi).contains(b)).count();
            let (a, b) = (count(x.at, h), count(h, x.at + x.bars));
            if long {
                verse32.0 += 1;
                verse32.1 += (0..4).all(|k| count(h + 4 * k, h + 4 * k + 4) > 0) as u32;
            }
            if a > 0 || long && (0..4).any(|k| count(h + 4 * k, h + 4 * k + 4) == 0) {
                bad.push(format!(
                    "{seed}: {} ({} 小節) の鍵盤 前半 {a}・後半 {b}",
                    x.name, x.bars
                ));
            }
        }
        if let Some(d) = s.sections.iter().find(|x| x.name.starts_with("drop")) {
            let mel: BTreeSet<u32> = ["lead", "keys", "vox", "sax", "stab_loop"]
                .iter()
                .flat_map(|t| stats::expand(&s, t))
                .map(|e| bar(&e))
                .collect();
            let (mut run, mut most) = (0, 0);
            for b in 1..d.at {
                run = if mel.contains(&b) { 0 } else { run + 1 };
                most = most.max(run);
            }
            let long = !song
                && s.sections
                    .iter()
                    .any(|x| x.name.starts_with("verse") && x.bars >= 32);
            *silent.entry(long).or_default() = silent.get(&long).copied().unwrap_or(0).max(most);
            if most > 40 {
                bad.push(format!(
                    "{seed}: 最初のサビの前に主旋律の無い小節が {most} 続く"
                ));
            }
        }
        let has_sax = s.tracks.iter().any(|t| t.name == "sax");
        if !s.sections.iter().any(|x| x.name.starts_with("A melo")) {
            inst += 1;
            inst_sax += has_sax as usize;
            if stats::expand(&s, "vox").iter().any(|e| {
                let bar = (e.beat / 4.0) as u32 + 1;
                s.sections
                    .iter()
                    .rfind(|x| x.at <= bar)
                    .is_some_and(|x| x.name.starts_with("verse"))
            }) {
                bad.push(format!("{seed}: 器楽型のヴァースに vox"));
            }
            if pre_break(&s).is_none() {
                bad.push(format!("{seed}: 器楽型の最後のサビの直前にブレイクが無い"));
            }
            // 回答 6: リフが主役の曲は、どのドロップにも主題 (lead) が無く、全小節でリフ (stab_loop) が鳴り、和音はブラス
            let riff = stats::expand(&s, "stab_loop");
            if !riff.is_empty() {
                inst_riff += 1;
                let lead = super::super::common::lead_drops(&s);
                let drops: Vec<_> = s
                    .sections
                    .iter()
                    .filter(|x| x.name.starts_with("drop") && !x.name.contains("fake"))
                    .collect();
                let every = drops.iter().all(|x| {
                    (0..x.bars).all(|i| {
                        let a = (x.at - 1 + i) as f64 * 4.0;
                        riff.iter().any(|e| e.beat >= a && e.beat < a + 4.0)
                    })
                });
                if lead.contains(&true)
                    || !every
                    || synth_name(&s, "chords").as_deref() != Some("SynthBrass")
                {
                    bad.push(format!(
                        "{seed}: リフが主役の曲のドロップ (主題 {lead:?}・リフが全小節 {every})"
                    ));
                }
                // 回答 7: 4 小節に 1 回まで、3 度のアクセント入りの 4 小節 (`*_3rd`)。リフの音はどれも和音の構成音
                let t = s.tracks.iter().find(|t| t.name == "stab_loop").unwrap();
                let blocks: u32 = drops.iter().map(|x| x.bars / 4).sum();
                let acc: u32 = t
                    .clips
                    .iter()
                    .filter(|c| c.clip.ends_with("_3rd"))
                    .map(|c| c.loops)
                    .sum();
                accents.0 += acc;
                accents.1 += blocks;
                if acc > blocks
                    || riff
                        .iter()
                        .any(|e| e.mask >> e.midi.rem_euclid(12) & 1 == 0)
                {
                    bad.push(format!(
                        "{seed}: リフの 3 度のアクセント {acc} / {blocks}、または構成音でない音"
                    ));
                }
            }
        }
        let Some(t) = s.tracks.iter().find(|t| t.name == "sax") else {
            continue;
        };
        sax += 1;
        let Instrument::Synth(x) = &t.inst else {
            panic!("sax がシンセでない")
        };
        let scoop = x
            .mods
            .iter()
            .any(|m| m.src == ModSrc::Env2 && m.dst == ModDst::Pitch && m.depth < 0.0);
        let vib = x
            .mods
            .iter()
            .any(|m| m.src == ModSrc::Lfo1 && m.dst == ModDst::Pitch && m.depth >= 0.3);
        // ホールは共有のバスへの送り (残響の共有)
        let hall = s.buses.iter().any(|b| {
            b.name == "verb_hall" && b.sends.iter().any(|x| x.track == "sax" && x.amount >= 0.3)
        });
        if x.osc != Wave::Saw || x.filter.reso < 0.3 || !scoop || !vib || !hall {
            bad.push(format!("{seed}: サックスの音色"));
        }
        let brk = pre_break(&s);
        // アウトロで鳴る曲 (回答 6: 全体の 2〜3 割)。回答 7: 後半は休符を増やす (発音が前半より少ない)
        let ev = stats::expand(&s, "sax");
        if let Some(x) = s.sections.iter().find(|x| x.name.starts_with("outro")) {
            let half = x.at + x.bars / 2;
            let bar = |e: &stats::Ev| (e.beat / 4.0) as u32 + 1;
            let first = ev.iter().filter(|e| (x.at..half).contains(&bar(e))).count();
            let second = ev
                .iter()
                .filter(|e| (half..x.at + x.bars).contains(&bar(e)))
                .count();
            if first + second > 0 {
                outro_sax += 1;
                outro_notes.0 += first;
                outro_notes.1 += second;
                if second >= first {
                    bad.push(format!(
                        "{seed}: アウトロの後半のサックスが前半より少なくない ({first} → {second})"
                    ));
                }
            }
        }
        for c in t.clips.iter().filter(|c| c.param.is_none()) {
            let sec = s.sections.iter().rfind(|x| x.at <= c.at.bar).unwrap();
            let name = sec.name.split(' ').next().unwrap().to_string();
            *where_.entry(name.clone()).or_default() += 1;
            let ok = match name.as_str() {
                "bridge" | "outro" => true,
                "break" => brk == Some(sec.at),
                _ => false,
            };
            if !ok {
                bad.push(format!(
                    "{seed}: {} 小節 ({}) にサックス",
                    c.at.bar, sec.name
                ));
            }
        }
    }
    let f = |x: usize| x as f64 / n as f64;
    println!(
        "転調のある曲 {:.2}・タムのフィル {:.2}・サックスのソロ {:.2} {where_:?}・器楽型 {:.2} (うちサックス {inst_sax})",
        f(modulated),
        f(toms),
        f(sax),
        f(inst)
    );
    println!(
        "アウトロでサックスが鳴る曲 {:.2} (前半 / 後半の発音 {outro_notes:?})・器楽型のうちリフが主役 {inst_riff} / {inst}・3 度のアクセントの 4 小節 {accents:?}",
        f(outro_sax)
    );
    println!(
        "タムロールのビルド (スネアロール無し) {} / {}・タムのフィルとライザーのある間奏 → 大サビ {} / {}",
        builds.1, builds.0, breaks.1, breaks.0
    );
    println!(
        "器楽型の 32 小節のヴァースで後半 16 小節の 4 小節ごとに鍵盤 {} / {}・最初のサビの前に主旋律の無い最長の小節 (32 小節のヴァースの器楽型 / ほか) {:?} / {:?}",
        verse32.1,
        verse32.0,
        silent.get(&true),
        silent.get(&false)
    );
    if verse32.0 == 0 {
        bad.push("器楽型の 32 小節のヴァースが無い".into());
    }
    if builds.0 == 0 || breaks.0 == 0 {
        bad.push(format!(
            "ビルド {builds:?}・間奏 → 大サビ {breaks:?} が無い"
        ));
    }
    // 3 度は 4 小節に 1 回の目安 (和音がスケールの中の三和音の小節だけなので、半分以上)
    if accents.0 * 2 < accents.1 {
        bad.push(format!("リフの 3 度のアクセント {accents:?}"));
    }
    if !(0.2..=0.5).contains(&(inst_riff as f64 / inst as f64)) {
        bad.push(format!("器楽型のうちリフが主役 {inst_riff} / {inst}"));
    }
    if !(0.15..=0.35).contains(&f(outro_sax)) {
        bad.push(format!("アウトロでサックスが鳴る曲 {:.2}", f(outro_sax)));
    }
    // 器楽型の割合は雛形の宣言 (型違いの雛形 `Trick::Variant` の重み) から ±0.15 (以前は 2.5〜5.5 割。docs/genres/synthwave.md 14 章)
    let d = Genre::Synthwave.def();
    let total: f64 = d.form_templates.iter().map(|t| t.weight).sum();
    let want = d
        .form_templates
        .iter()
        .filter(|t| t.secs.iter().any(|x| x.has(form::Trick::Variant)))
        .map(|t| t.weight)
        .sum::<f64>()
        / total;
    if (f(inst) - want).abs() > 0.15 || inst_sax * 2 < inst {
        bad.push(format!("器楽型 {:.2} (うちサックス {inst_sax})", f(inst)));
    }
    if f(modulated) > 0.1 {
        bad.push(format!("転調のある曲 {:.2}", f(modulated)));
    }
    if f(toms) < 0.8 {
        bad.push(format!("タムのフィル {:.2}", f(toms)));
    }
    if !(0.5..=0.9).contains(&f(sax)) {
        bad.push(format!("サックスのソロ {:.2}", f(sax)));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 最後のサビ (ドロップ。続けて 2 回あれば 1 回目) の直前 (ビルド・B メロを挟んでよい) のブレイクの頭の小節
fn pre_break(s: &crate::score::Score) -> Option<u32> {
    use crate::score::SectionKind as K;
    let secs = &s.sections;
    let mut i = secs.iter().rposition(|x| x.kind == K::Drop)?;
    while i > 0 && secs[i - 1].kind == K::Drop {
        i -= 1;
    }
    let j = if i >= 2 && secs[i - 1].kind == K::Build {
        i - 2
    } else {
        i.checked_sub(1)?
    };
    secs[j].name.starts_with("break").then_some(secs[j].at)
}
