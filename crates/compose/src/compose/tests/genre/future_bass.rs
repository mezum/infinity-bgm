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

/// ドロップの和音の (1 発の音の数の平均, 和音が鳴っている拍の割合)。音の数は clip の和音のトークンから数える
fn drop_chords(s: &crate::score::Score) -> (f64, f64) {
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
    let ev = crate::compose::stats::expand(s, "chords");
    let (mut beats, mut on) = (0.0, 0.0);
    for &(a, e) in &drops {
        let (a, e) = ((a - 1) as f64 * 4.0, (e - 1) as f64 * 4.0);
        beats += e - a;
        let mut t = a;
        while t < e {
            if ev.iter().any(|x| x.beat <= t + 1e-6 && t < x.beat + x.dur) {
                on += 0.25;
            }
            t += 0.25;
        }
    }
    (notes as f64 / hits.max(1) as f64, on / f64::max(beats, 1.0))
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
/// 長調系の曲が melodicdubstep より多く 5 割以上、ドロップの和音が鳴っている拍の割合が melodicdubstep の 2 倍以上
/// (和音が主役)、和音の声部が平均 4 以上、和音のトラックのうねりの深さが melodicdubstep の 3 倍以上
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
            let (voices, cover) = drop_chords(&s);
            let major = matches!(s.key[0].scale.semis(2), 4) as u32 as f64;
            let (wob, h) = chord_wobble(&s);
            for (a, b) in v[i].iter_mut().zip([major, voices, cover, wob, h.centroid]) {
                *a += b / n as f64;
            }
        }
    }
    let [f, d] = v;
    println!(
        "長調系 {:.2} / {:.2}、ドロップの和音の声部 {:.2} / {:.2}、和音の鳴る拍 {:.2} / {:.2}、うねり {:.2} / {:.2} dB、和音の重心 {:.0} / {:.0} Hz (future-bass / melodic-dubstep)",
        f[0], d[0], f[1], d[1], f[2], d[2], f[3], d[3], f[4], d[4]
    );
    let mut bad = vec![];
    if f[0] < 0.5 || f[0] <= d[0] {
        bad.push(format!("長調系 {:.2} (dubstep {:.2})", f[0], d[0]));
    }
    if f[1] < 4.0 {
        bad.push(format!("声部 {:.2}", f[1]));
    }
    if f[2] < d[2] * 2.0 {
        bad.push(format!("和音の鳴る拍 {:.2} (dubstep {:.2})", f[2], d[2]));
    }
    if f[3] < d[3] * 3.0 {
        bad.push(format!("うねり {:.2} dB (dubstep {:.2})", f[3], d[3]));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
