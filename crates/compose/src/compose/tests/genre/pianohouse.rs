//! pianohouse 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 長調系を半分以上 (ニューディスコと同じ)
    minor_max: 0.55,
    // キックのキレ: -6.0 → -7.9、-9.3 → -6.2、315 → 245
    kick: Some((-7.0, -7.6, 275.0)),
    ..Limits::DEFAULT
};

/// ハウスらしさ (docs/sound_design.md「ハウス」): ハット・シェイカーは 16 分のスウィング 54〜58 % (キック・クラップ・
/// ベースはストレート)、909 風のキック (頭 120 Hz 以上から 120 ms で 45〜60 Hz、-20 dB まで 200〜450 ms)、ハットは
/// 少し暗く (重心 10.5 kHz 以下)、シェイカーは柔らかい立ち上がりで少し長い。ベースはオルガン / FM が主 (鋸歯状波は 3 割以下)、
/// パッド・リードのリバーブは短め (size 0.75 以下)
#[test]
fn pianohouse_sound() {
    use crate::fx::FxSpec;
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let mut bass: BTreeMap<String, usize> = BTreeMap::new();
    for &seed in &seeds {
        let s = generate(Genre::PianoHouse, seed, &Options::default());
        for t in ["hat", "shaker"] {
            let sw = swing_of(&s, t).unwrap_or(50.0);
            if !(54.0..=58.0).contains(&sw) {
                bad.push(format!("{seed} {t}: スウィング {sw:.1}%"));
            }
        }
        for t in ["kick", "clap", "bass"] {
            if swing_of(&s, t).is_some_and(|x| (x - 50.0).abs() > 0.1) {
                bad.push(format!("{seed} {t}: ストレートでない"));
            }
        }
        *bass.entry(synth_name(&s, "bass").unwrap()).or_default() += 1;
        for t in s
            .tracks
            .iter()
            .filter(|t| matches!(t.name.as_str(), "pad" | "lead"))
        {
            for f in &t.fx {
                if let FxSpec::Reverb(r) = f
                    && r.size > 0.75
                {
                    bad.push(format!("{seed} {}: リバーブ {}", t.name, r.size));
                }
            }
        }
        // 共有のホール (FDN。docs/node_graph.md 段 7) は size 0.45 = RT60 2.25 秒が Freeverb の 0.75 と同じ長さ
        for f in s.buses.iter().flat_map(|b| &b.fx) {
            if let FxSpec::Reverb(r) = f
                && r.size > 0.45
            {
                bad.push(format!("{seed} 共有のリバーブ {}", r.size));
            }
        }
        if seed != seeds[0] {
            continue;
        }
        let one = |t: &str| hit_feats(&solo_pcm(&s, t, "x:1 | .:1", Follow::None, 0).unwrap());
        let (k, h, sh) = (one("kick"), one("hat"), one("shaker"));
        println!("kick {k:?}\nhat {h:?}\nshaker {sh:?}");
        if k.f0[0] < 120.0
            || !(45.0..=60.0).contains(&k.f0[3])
            || !(200.0..=450.0).contains(&k.t20_ms)
        {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
        if h.centroid > 10_500.0 {
            bad.push(format!("ハットの重心 {:.0} Hz", h.centroid));
        }
        if sh.attack_ms < 1.0 || sh.t20_ms < 60.0 || sh.centroid > h.centroid {
            bad.push(format!("シェイカー {sh:?}"));
        }
    }
    let saw = bass.get("osc Saw").copied().unwrap_or(0);
    let main = bass.get("HouseOrganBass").copied().unwrap_or(0)
        + bass.get("HouseFmBass").copied().unwrap_or(0);
    println!("ベース {bass:?}");
    if saw * 10 > seeds.len() * 3 || main * 2 < seeds.len() {
        bad.push(format!("ベース {bass:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合 (30 曲、同じ seed の deep-house・prog-house と同じ指標。docs/genres/piano-house.md 10 章): ドロップの 4 割以上で
/// 前半 8 小節に主題が無く (prog-house は主題が頭から。deep-house も照合で頭から外したので比べない)、ドロップの頭の主役はピアノのリフ (和音の 2 小節の型の繰り返し。和音の発音のリズムが 2 小節以下で
/// 繰り返し、ほかの主題のリズムは 8 小節を超える)。和音の刻み (`chords`) はドロップでリフに替わる。最後のドロップは頭から主題が
/// 鳴る。構成の雛形の 32 小節の行 (16 + 16) は、前半に主題の無いドロップの数では 1 つに数える。`--nocapture` で値と旋法を出す
#[test]
fn pianohouse_source() {
    use super::tech_house::{loop_len, src_metrics};
    use crate::score::SectionKind;
    let n = 30;
    let f = n as f64;
    let mut rows = vec![];
    for g in [Genre::PianoHouse, Genre::DeepHouse, Genre::ProgHouse] {
        let mut scales = std::collections::BTreeMap::new();
        let (mut drops, mut no_lead, mut rhythm, mut rn, mut chords, mut last_theme) =
            (0.0, 0.0, 0.0, 0.0f64, 0.0, 0);
        let (mut intro, mut drop_len, mut secs, mut nsec) = (0.0, 0.0, 0.0, 0.0);
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            nsec += x.drops;
            // 前半 8 小節に主題の無いドロップ: 構成の雛形の 32 小節の行 (16 + 16 の同じ呼び名) は行の頭 8 小節で 1 つに数える
            let lead = stats::expand(&s, "lead");
            for (i, x) in s.sections.iter().enumerate() {
                if x.kind != SectionKind::Drop
                    || (!x.label.is_empty() && s.sections[i - 1].label == x.label)
                {
                    continue;
                }
                let a = (x.at - 1) as f64 * 4.0;
                let h = x.bars.min(8);
                let theme = lead
                    .iter()
                    .filter(|v| v.beat >= a - 1e-6 && v.beat < a + 4.0 * h as f64 - 1e-6)
                    .count();
                drops += 1.0;
                no_lead += (theme as f64 / h as f64 <= 0.5) as u32 as f64;
            }
            intro += x.intro / f;
            drop_len += x.drop_len / f;
            secs += x.secs / f;
            // 主役 (リフ `stab_loop`、無ければ主題 `lead`) の発音のリズムだけの繰り返し
            let main = if s.tracks.iter().any(|t| t.name == "stab_loop") {
                "stab_loop"
            } else {
                "lead"
            };
            let ev = stats::expand(&s, main);
            let ch = stats::expand(&s, "chords");
            let ds: Vec<_> = s
                .sections
                .iter()
                .filter(|x| x.kind == SectionKind::Drop)
                .collect();
            for x in &ds {
                let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
                let v: Vec<stats::Ev> = ev
                    .iter()
                    .filter(|v| v.beat >= a - 1e-6 && v.beat < e - 1e-6)
                    .map(|v| stats::Ev { midi: 0, ..*v })
                    .collect();
                if !v.is_empty() {
                    rhythm += loop_len(&v.iter().collect::<Vec<_>>(), a, x.bars);
                    rn += 1.0;
                }
                chords +=
                    ch.iter().filter(|v| v.beat >= a && v.beat < e).count() as f64 / x.bars as f64;
            }
            if let Some(x) = ds.last() {
                let a = (x.at - 1) as f64 * 4.0;
                last_theme += (stats::expand(&s, "lead")
                    .iter()
                    .filter(|v| v.beat >= a && v.beat < a + 32.0)
                    .count()
                    > 8) as u32;
            }
        }
        let rhythm = rhythm / rn.max(1.0);
        let chords = chords / nsec;
        println!(
            "{g:?}: 前半に主題の無いドロップ {no_lead}/{drops}、ドロップの主役のリズムの繰り返し {rhythm:.1} 小節、ドロップの和音の刻み {chords:.2} 音/小節、\
             最後のドロップの頭の主題 {last_theme}/{n}、最初のドロップまで {intro:.1} 小節・ドロップの長さ {drop_len:.1}・曲 {secs:.0} 秒、旋法 {scales:?}"
        );
        rows.push((no_lead / drops, rhythm, chords, last_theme));
    }
    let (t, others) = (rows[0], &rows[1..]);
    let checks = [
        (
            "前半に主題の無いドロップ",
            // deep-house も照合で頭から外した (prog-house だけと比べる)
            t.0 >= 0.4 && others[1].0 < 0.2,
        ),
        (
            "ドロップの主役のリズムの繰り返し",
            t.1 <= 2.0 && others.iter().all(|o| o.1 >= 4.0 * t.1),
        ),
        ("ドロップの和音の刻みがリフに替わる", t.2 < 0.05),
        ("最後のドロップの頭の主題", t.3 == n as u32),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {t:?} / {others:?}");
}

/// ミニ・ブレイクのピアノソロ (docs/genres/piano-house.md 18 章。seed 1〜60): 狙いの割合の曲で、ミニ・ブレイクの主旋律と和音を
/// 物理モデルのピアノ (`keys`・`pno`) だけが弾き、ほかの区間では鳴らない。リリースは切らず、残響がある。
/// 和音がリリースカットの曲は全部替え、縮めた音も元の長さで伸びる。ドロップとピアノ・ブレイクのリフはどの曲も M1 風のピアノのまま
#[test]
fn pianohouse_solo() {
    use crate::score::{Instrument, SectionKind};
    let mut bad = vec![];
    let (mut used, mut released, mut lens) = (0, 0, [vec![], vec![]]);
    for seed in 1..=60 {
        let s = generate(Genre::PianoHouse, seed, &Options::default());
        let track = |n: &str| s.tracks.iter().find(|t| t.name == n);
        let riff = |t: &crate::score::Track| matches!(&t.inst, Instrument::Synth(x) if x.preset == Some(crate::synth::Preset::HousePiano));
        if !track("stab_loop").is_some_and(riff) {
            bad.push(format!("{seed}: リフが M1 風のピアノでない"));
        }
        let cut = track("chords").is_some_and(|t| t.fx.iter().any(|f| f.name() == "ott"));
        released += cut as usize;
        let pianos: Vec<&str> = s
            .tracks
            .iter()
            // ヴァースのピアノ (`ep_pno`) は `piano_only_in_breaks` が見る
            .filter(|t| is_piano(t) && t.name != "ep_pno")
            .map(|t| t.name.as_str())
            .collect();
        if pianos.is_empty() && !cut {
            continue;
        }
        used += !cut as usize;
        let x = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Break)
            .unwrap();
        let plays = |n: &str| {
            let bars = note_bars(&s, n);
            let (mut inside, mut outside) = (0, 0);
            for b in bars {
                // 小節頭へ向かうアウフタクトは前の小節から
                match (x.at..x.at + x.bars).contains(&b) {
                    true => inside += 1,
                    false if b + 1 != x.at => outside += 1,
                    false => {}
                }
            }
            (inside, outside)
        };
        if pianos != ["keys", "pno"] {
            bad.push(format!("{seed}: ピアノ {pianos:?}、和音のカット {cut}"));
            continue;
        }
        for t in pianos {
            if plays(t).0 == 0 || plays(t).1 > 0 {
                bad.push(format!("{seed}: {t} の小節 (中, 外) {:?}", plays(t)));
            }
            let wet = s.buses.iter().any(|b| b.sends.iter().any(|x| x.track == t));
            let lane = |p: &str| p == "damper";
            let t = track(t).unwrap();
            if !wet || t.clips.iter().any(|c| c.param.as_deref().is_some_and(lane)) {
                bad.push(format!("{seed}: {} の残響・リリース", t.name));
            }
        }
        lens[cut as usize].extend(stats::expand(&s, "pno").iter().map(|e| e.dur));
        let first = (x.at - 1) as f64 * 4.0;
        for t in ["lead", "lead_alt", "chords"] {
            let ev = stats::expand(&s, t);
            if ev
                .iter()
                .any(|e| (first..first + x.bars as f64 * 4.0 - 4.0).contains(&e.beat))
            {
                bad.push(format!("{seed}: ミニ・ブレイクに {t} が残っている"));
            }
        }
    }
    println!("ピアノソロ {used} / 60 曲、和音がリリースカットの曲 {released}");
    let share = used as f64 / (60 - released) as f64;
    let mean = |v: &Vec<f64>| v.iter().sum::<f64>() / v.len() as f64;
    let len = [mean(&lens[0]), mean(&lens[1])];
    println!(
        "和音の長さ (拍): 普通の曲 {:.2}、リリースカットの曲 {:.2}",
        len[0], len[1]
    );
    if len[1] < 0.8 * len[0] {
        bad.push(format!("リリースカットの曲の和音が短い {len:?}"));
    }
    if !(0.6..=1.0).contains(&share) {
        bad.push(format!("割合 {share:.2}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
