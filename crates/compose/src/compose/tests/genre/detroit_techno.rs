//! detroit-techno 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::song::{lowpass, rms_db};
use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use crate::score::{Instrument, Scale};
use crate::synth::DrumKind;

pub(super) const LIMITS: Limits = Limits {
    // 短調系 (ドリア 5 割・短調 3 割) が 8 割。長調 2 割
    minor_max: 0.85,
    ..Limits::DEFAULT
};

/// 決め手の計測 (1 曲): 4 音以上 (7 度・9 度を含む) の和音 (chords・pad) の鳴る小節の割合、和音の 1 発の音の数 (ピッチクラス) の平均、
/// 4 音以上 (7 度・9 度を含む) の和音の割合、ドリアか、perc がライドか、ハット・perc のスウィング (%)
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Detroit {
    pub(crate) chord_bars: f64,
    pub(crate) voices: f64,
    pub(crate) ext: f64,
    pub(crate) dorian: f64,
    pub(crate) ride: f64,
    pub(crate) swing: f64,
}

pub(crate) fn detroit(s: &Score) -> Detroit {
    let mut bars = std::collections::BTreeSet::new();
    let (mut n, mut pcs, mut ext) = (0usize, 0usize, 0usize);
    for t in ["chords", "pad"] {
        for (beat, v) in stats::chord_voicings(s, t) {
            let k = v
                .iter()
                .fold(0u16, |m, &x| m | 1 << x.rem_euclid(12))
                .count_ones() as usize;
            n += 1;
            pcs += k;
            ext += (k >= 4) as usize;
            if k >= 4 {
                bars.insert((beat / 4.0).floor() as i64);
            }
        }
    }
    let ride = s
        .tracks
        .iter()
        .find(|t| t.name == "perc")
        .is_some_and(|t| matches!(&t.inst, Instrument::Drum(d) if d.kind == DrumKind::Ride));
    Detroit {
        chord_bars: bars.len() as f64 / s.bars as f64,
        voices: pcs as f64 / n.max(1) as f64,
        ext: ext as f64 / n.max(1) as f64,
        dorian: (s.key[0].scale == Scale::Dorian) as u8 as f64,
        ride: ride as u8 as f64,
        swing: swing_of(s, "hat").unwrap_or(50.0),
    }
}

/// `n` 曲の平均
pub(crate) fn detroit_mean(g: Genre, n: u64) -> Detroit {
    let mut m = Detroit::default();
    for seed in 1..=n {
        let d = detroit(&generate(g, seed, &Options::default()));
        let k = 1.0 / n as f64;
        m.chord_bars += d.chord_bars * k;
        m.voices += d.voices * k;
        m.ext += d.ext * k;
        m.dorian += d.dorian * k;
        m.ride += d.ride * k;
        m.swing += d.swing * k;
    }
    m
}

/// デトロイトテクノの形 (20 曲、docs/genres/detroit-techno.md): 120〜126 BPM、2:00〜5:00、転調しない、同じ seed で同じ譜面。
/// 4 音以上 (7 度・9 度) の和音 (chords・pad) が曲の 6 割以上の小節で鳴り、和音の 5 割以上が 4 音以上、perc はライド、ハットは
/// 50〜52 % か 56〜58 % (11 章)。同じ seed の peaktime・deephouse・acid-techno と比べて (20 曲の平均): 4 音以上の和音の鳴る小節が peaktime の 2 倍以上、
/// 4 音以上の和音の割合が peaktime の 2 倍以上、ドリアの曲が peaktime より多い、ライドの曲が peaktime より多い
#[test]
fn detroit_techno_shape() {
    let mut bad = vec![];
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::DetroitTechno, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(120.0..=126.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        if s != generate(Genre::DetroitTechno, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が違う"));
        }
        let d = detroit(&s);
        if d.chord_bars < 0.6
            || d.ext < 0.5
            || d.ride < 1.0
            || !((50.0..=52.0).contains(&d.swing) || (56.0..=58.0).contains(&d.swing))
        {
            bad.push(format!("{seed}: {d:?}"));
        }
    }
    let me = detroit_mean(Genre::DetroitTechno, n);
    let pt = detroit_mean(Genre::PeakTime, n);
    println!("detroit-techno {me:?}\npeaktime {pt:?}");
    println!("deep-house {:?}", detroit_mean(Genre::DeepHouse, n));
    println!("acid-techno {:?}", detroit_mean(Genre::AcidTechno, n));
    if me.chord_bars < pt.chord_bars * 2.0
        || me.ext < pt.ext * 2.0
        || me.dorian <= pt.dorian
        || me.ride <= pt.ride
    {
        bad.push(format!("peak-time と分かれない: {me:?} / {pt:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標のうち detroit-techno で足すもの (1 曲): BPM、ドロップのスタブ (`chords`) の繰り返しの長さ (小節)、
/// ドロップの前半 8 小節の主題 (`lead`) とスタブの発音 / 小節
#[derive(Debug, Default, Clone, Copy)]
struct DtSrc {
    bpm: f64,
    stab_loop: f64,
    head_lead: f64,
    head_stab: f64,
}

fn dt_src(s: &Score) -> DtSrc {
    use crate::score::SectionKind;
    let stab = stats::expand(s, "chords");
    let lead = stats::expand(s, "lead");
    let mut r = DtSrc {
        bpm: s.tempo[0].bpm,
        ..DtSrc::default()
    };
    let (mut nd, mut hb) = (0.0, 0.0);
    for x in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let h = a + 4.0 * x.bars.min(8) as f64;
        let ev: Vec<&stats::Ev> = stab
            .iter()
            .filter(|v| v.beat >= a - 1e-6 && v.beat < e - 1e-6)
            .collect();
        nd += 1.0;
        r.stab_loop += super::minimal_techno::loop_len(&ev, a, x.bars);
        let head = |ev: &[stats::Ev]| {
            ev.iter()
                .filter(|v| v.beat >= a - 1e-6 && v.beat < h - 1e-6)
                .map(|v| (v.beat * 48.0).round() as i64)
                .collect::<std::collections::BTreeSet<_>>()
                .len() as f64
        };
        r.head_lead += head(&lead);
        r.head_stab += head(&stab);
        hb += x.bars.min(8) as f64;
    }
    r.stab_loop /= f64::max(nd, 1.0);
    r.head_lead /= f64::max(hb, 1.0);
    r.head_stab /= f64::max(hb, 1.0);
    r
}

fn dt_src_mean(g: Genre, n: u64) -> DtSrc {
    let mut m = DtSrc::default();
    for seed in 1..=n {
        let x = dt_src(&generate(g, seed, &Options::default()));
        let k = 1.0 / n as f64;
        m.bpm += x.bpm * k;
        m.stab_loop += x.stab_loop * k;
        m.head_lead += x.head_lead * k;
        m.head_stab += x.head_stab * k;
    }
    m
}

/// 本場との照合 (30 曲、同じ seed の minimal-techno・peak-time・deep-house・tech-house と同じ指標。docs/genres/detroit-techno.md 10 章)。
/// ドロップの 3 割以上は前半 8 小節が 7 度・9 度のスタブのリフで主題が無い (deep-house は主題が頭から。peak-time も前半に主題の無い
/// ドロップを持つようになったので比べない: docs/genres/peak-time.md)、ドロップの頭のスタブの発音は 2 発 / 小節以上、BPM は 120〜126 で peak-time より遅い、裏のオープンハット、
/// 4 音以上の和音・ライド (`detroit_techno_shape` と同じ値)。`--nocapture` で値と旋法を出す
#[test]
fn detroit_techno_source() {
    let n = 30;
    let mut rows = vec![];
    for g in [
        Genre::DetroitTechno,
        Genre::MinimalTechno,
        Genre::PeakTime,
        Genre::DeepHouse,
        Genre::TechHouse,
    ] {
        let (m, scales) = super::minimal_techno::src_mean(g, n);
        let d = dt_src_mean(g, n);
        let c = detroit_mean(g, n);
        println!("{g:?}: {m:?}\n  {d:?}\n  {c:?}\n  旋法 {scales:?}");
        rows.push((m, d, c));
    }
    let (t, pt, dh) = (rows[0], rows[2], rows[3]);
    let checks = [
        (
            "前半に主題の無いドロップ",
            // deep-house・peak-time もスタブやリフで始めるドロップがあるので比べない (docs/genres/deep-house.md・peak-time.md)
            t.0.no_lead / t.0.drops >= 0.3,
        ),
        ("ドロップの頭はスタブのリフ", t.1.head_stab >= 2.0),
        (
            "BPM",
            (120.0..=126.0).contains(&t.1.bpm) && t.1.bpm < pt.1.bpm,
        ),
        ("裏のオープンハット", t.0.ohat >= 0.99),
        ("和音とライド", t.2.ext >= 0.9 && t.2.ride >= 0.99),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {t:?} / {pt:?} / {dh:?}");
}

/// ユーザーの仕様 (docs/genres/detroit-techno.md 11 章、40 曲): ハットのスウィングは曲ごとにストレート (50〜52 %) か
/// シャッフル (56〜58 %) で、どちらも 3〜7 割。perc は全曲ライドのまま、約半数 (3〜7 割) の曲でドロップにリムショットの
/// シンコペーション (キックの拍の頭に置かない) かシェイカーの 16 分 (ドロップの 9 割以上の小節) を足す。旋法・BPM・ドロップの頭は変えない
/// (`detroit_techno_shape`・`detroit_techno_source`)
#[test]
fn detroit_techno_spec() {
    use crate::score::SectionKind;
    let n = 40;
    let (mut straight, mut shuffle, mut rim, mut shaker) = (0, 0, 0, 0);
    let mut bad = vec![];
    for seed in 1..=n {
        let s = generate(Genre::DetroitTechno, seed, &Options::default());
        let d = detroit(&s);
        if (50.0..=52.0).contains(&d.swing) {
            straight += 1;
        } else if (56.0..=58.0).contains(&d.swing) {
            shuffle += 1;
        } else {
            bad.push(format!("{seed}: スウィング {:.1} %", d.swing));
        }
        if d.ride < 1.0 {
            bad.push(format!("{seed}: perc がライドでない"));
        }
        let drops: Vec<(f64, f64)> = s
            .sections
            .iter()
            .filter(|x| x.kind == SectionKind::Drop)
            .map(|x| ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0))
            .collect();
        let in_drop = |b: f64| drops.iter().any(|&(a, e)| b >= a - 1e-6 && b < e - 1e-6);
        let rims: Vec<f64> = stats::expand(&s, "rim")
            .iter()
            .map(|e| e.beat)
            .filter(|&b| in_drop(b))
            .collect();
        if rims.iter().any(|b| (b % 1.0) < 0.01) {
            bad.push(format!("{seed}: リムショットがキックの拍の頭にある"));
        }
        let bars = |t: &str| {
            stats::expand(&s, t)
                .iter()
                .filter(|e| in_drop(e.beat))
                .map(|e| (e.beat / 4.0).floor() as i64)
                .collect::<std::collections::BTreeSet<_>>()
                .len() as f64
        };
        let drop_bars: f64 = drops.iter().map(|&(a, e)| (e - a) / 4.0).sum();
        let (has_rim, has_shaker) = (!rims.is_empty(), bars("shaker") >= drop_bars * 0.9);
        if has_rim && has_shaker {
            bad.push(format!("{seed}: リムショットとシェイカーの両方"));
        }
        rim += has_rim as u32;
        shaker += has_shaker as u32;
    }
    println!(
        "ストレート系 {straight}・シャッフル系 {shuffle} / {n}、リムショット {rim}・シェイカー {shaker}"
    );
    let share = |k: u32| (0.3..=0.7).contains(&(k as f64 / n as f64));
    if !share(straight) || !share(shuffle) {
        bad.push(format!("スウィングのモードの割合 {straight} / {shuffle}"));
    }
    if !share(rim + shaker) || rim == 0 || shaker == 0 {
        bad.push(format!(
            "足すパーカッションの割合 リム {rim}・シェイカー {shaker}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 曲ごとのベース (docs/genres/detroit-techno.md 18 章): 200 曲で定番・四角波・リース風が狙いの割合 ±1 割、候補を替えても
/// ほかのトラックは変わらない。同じフレーズのソロの 120 Hz より下の大きさは定番と ±1 dB で、どれもモノラル
#[test]
fn detroit_techno_bass_mid_varies() {
    use crate::compose::internals::sound::TIMBRE_FORCE;
    use crate::synth::Wave;
    let bass = |s: &Score| s.tracks.iter().position(|t| t.name == "bass").unwrap();
    let mut n = [0f64; 3];
    for seed in 1..=200 {
        let s = generate(Genre::DetroitTechno, seed, &Options::default());
        let Instrument::Synth(x) = &s.tracks[bass(&s)].inst else {
            panic!("ベースがシンセでない")
        };
        let k = match (x.preset, x.osc) {
            (Some(_), _) => 0,
            (None, Wave::Pulse) => 1,
            _ => 2,
        };
        n[k] += 1.0 / 200.0;
    }
    println!("定番・四角波・リース風: {n:.2?}");
    for (x, want) in n.iter().zip([0.5, 0.3, 0.2]) {
        assert!((x - want).abs() <= 0.1, "割合 {n:.2?}");
    }
    // どれも、定番に型 (`sound::uppers`) が掛からない曲
    for seed in [4, 6, 8] {
        let forced = [0, 1, 2].map(|k| {
            TIMBRE_FORCE.set(Some(("bass".into(), k)));
            let mut s = generate_draft(Genre::DetroitTechno, seed, &Options::default());
            TIMBRE_FORCE.set(None);
            let &(_, text, follow, oct) = TIMBRE_PARTS.iter().find(|p| p.0 == "bass").unwrap();
            let pcm = solo_pcm(&s, "bass", text, follow, oct).unwrap();
            assert!(
                pcm.chunks(2).all(|f| f[0] == f[1]),
                "seed {seed} 候補 {k}: モノラルでない"
            );
            let mono: Vec<f32> = pcm.chunks(2).map(|f| f[0]).collect();
            s.tracks.remove(bass(&s));
            (s.tracks, rms_db(&lowpass(&mono, 120.0)))
        });
        for (k, x) in forced.iter().enumerate() {
            let d = x.1 - forced[0].1;
            println!("seed {seed} 候補 {k}: 120 Hz より下 {d:+.2} dB");
            assert!(
                x.0 == forced[0].0,
                "seed {seed} 候補 {k}: ほかのトラックが変わる"
            );
            assert!(d.abs() <= 1.0, "seed {seed} 候補 {k}: 低域 {d:+.2} dB");
        }
    }
}
