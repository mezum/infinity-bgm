//! chiptune 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    minor_max: 0.32,
    // キックのキレ: 変更なし (2A03 の三角波のキック)
    kick: Some((-10.2, -7.0, 240.0)),
    ..Limits::DEFAULT
};

/// チップチューンの制約 (docs/sound_design.md「チップチューン」): 音程のあるパートは 2A03 のチャンネル (パルス 2 本 + 三角波、
/// ユニゾン無し)、リバーブ・サイドチェインは使わない、リードのエコーはこもらせない、キックは DPCM 風 (7 bit 前後・サンプルホールド)
#[test]
fn chiptune_sound() {
    use crate::fx::FxSpec;
    use crate::synth::Wave;
    let mut bad = vec![];
    for seed in SEEDS.iter().copied().chain(100..105) {
        let s = generate(Genre::Chiptune, seed, &Options::default());
        for t in &s.tracks {
            for f in &t.fx {
                let side = f.source().is_some_and(|x| !x.is_empty());
                if matches!(f, FxSpec::Reverb(_)) || side {
                    bad.push(format!("{seed} {}: {f:?}", t.name));
                }
                if let FxSpec::Delay(d) = f
                    && (d.damp > 0.0 || d.pingpong)
                {
                    bad.push(format!("{seed} {}: エコー {d:?}", t.name));
                }
            }
            if let crate::score::Instrument::Synth(p) = &t.inst {
                let wave = if t.name == "tri" {
                    Wave::Tri4
                } else {
                    Wave::Pulse
                };
                if p.osc != wave || p.unison > 1 || p.osc2_level > 0.0 {
                    bad.push(format!("{seed} {}: {:?} × {}", t.name, p.osc, p.unison));
                }
                // 音量は 2A03 の 4 bit (16 段)。三角波は音量の制御が無いので掛けない
                let bits = if wave == Wave::Tri4 { 0 } else { 4 };
                if p.env_bits != bits {
                    bad.push(format!("{seed} {}: env_bits {}", t.name, p.env_bits));
                }
            }
        }
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        if !kick
            .fx
            .iter()
            .any(|f| matches!(f, FxSpec::Crush(c) if c.downsample >= 2.0 && c.bits <= 8.0))
        {
            bad.push(format!("{seed} キックが DPCM 風でない"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 2A03 の制約の指標 (docs/genres/chiptune.md。1 曲の値。16 分の格子で数える。セットアップ・イントロを含む曲全体)
#[derive(Debug, Default, Clone, Copy)]
struct Src {
    bpm: f64,
    /// 鳴っているパルス (矩形波のトラック) の声の数の平均と、2 声を超える格子の割合・最大
    pulse_avg: f64,
    pulse_over2: f64,
    pulse_max: f64,
    /// パルスの 1 トラックの中で 2 音以上が同時に鳴る格子の割合 (1 チャンネルに和音)
    pulse_poly: f64,
    /// 三角波が 2 音以上の格子の割合
    tri_poly: f64,
    /// 音程のある声 (パルス + 三角波) が 3 声を超える格子の割合
    tonal_over3: f64,
    /// ノイズの打楽器 (kick 以外のドラム) が同じ 16 分に 2 つ以上鳴る割合 (ノイズの発音のうち)
    noise_clash: f64,
    /// アルペジオ (arp) が鳴る小節の割合と、その 16 分あたりの発音
    arp_bars: f64,
    /// パルスのトラックの数 (曲に出てくる名前)
    pulse_tracks: f64,
}

fn src_metrics(s: &crate::score::Score) -> Src {
    use crate::score::Instrument;
    use crate::synth::Wave;
    use std::collections::BTreeMap;
    let steps = s.bars as usize * 16;
    let mut pulse = vec![0u32; steps];
    let mut tri = vec![0u32; steps];
    let mut poly = vec![false; steps];
    let mut names = std::collections::BTreeSet::new();
    let mut noise: BTreeMap<i64, u32> = BTreeMap::new();
    for t in &s.tracks {
        match &t.inst {
            Instrument::Synth(p) => {
                let mut own = vec![0u32; steps];
                // 主旋律に重ねたハモリ・ビルドのロールも同じチャンネルの声として数える
                let ev = [
                    stats::expand(s, &t.name),
                    stats::expand_harm(s, &t.name),
                    stats::expand_roll(s, &t.name),
                ];
                for e in ev.iter().flatten() {
                    let a = (e.beat * 4.0).round() as usize;
                    let b = ((e.beat + e.dur) * 4.0).round().max(a as f64 + 1.0) as usize;
                    for x in own.iter_mut().take(b.min(steps)).skip(a) {
                        *x += 1;
                    }
                }
                let dst = if p.osc == Wave::Tri4 {
                    &mut tri
                } else {
                    &mut pulse
                };
                if p.osc != Wave::Tri4 && own.iter().any(|&x| x > 0) {
                    names.insert(t.name.clone());
                }
                for i in 0..steps {
                    dst[i] += own[i];
                    poly[i] |= p.osc != Wave::Tri4 && own[i] >= 2;
                }
            }
            Instrument::Drum(_) if t.name != "kick" => {
                for e in stats::expand(s, &t.name) {
                    *noise.entry((e.beat * 4.0).round() as i64).or_insert(0) += 1;
                }
            }
            _ => {}
        }
    }
    let n = steps.max(1) as f64;
    let frac = |f: &dyn Fn(usize) -> bool| (0..steps).filter(|&i| f(i)).count() as f64 / n;
    let arp_bars: std::collections::BTreeSet<u32> = stats::expand(s, "arp")
        .iter()
        .map(|e| (e.beat / 4.0) as u32)
        .collect();
    let hits: u32 = noise.values().sum();
    Src {
        bpm: s.tempo[0].bpm,
        pulse_avg: pulse.iter().sum::<u32>() as f64 / n,
        pulse_over2: frac(&|i| pulse[i] > 2),
        pulse_max: *pulse.iter().max().unwrap_or(&0) as f64,
        pulse_poly: frac(&|i| poly[i]),
        tri_poly: frac(&|i| tri[i] >= 2),
        tonal_over3: frac(&|i| pulse[i] + tri[i] > 3),
        noise_clash: noise
            .values()
            .filter(|&&c| c >= 2)
            .map(|&c| c as f64)
            .sum::<f64>()
            / hits.max(1) as f64,
        arp_bars: arp_bars.len() as f64 / s.bars as f64,
        pulse_tracks: names.len() as f64,
    }
}

/// 本場との照合 (30 曲。docs/genres/chiptune.md の照合の章): 2A03 のチャンネルの制約 (パルス 2 声 + 三角波 1 声 + ノイズ)。
/// パルスの声は主旋律・pulse2 (エコー / ハモリ)・アルペジオ・主旋律に重ねたハモリを足した数。`--nocapture` で値と旋法を出す
#[test]
fn chiptune_source() {
    let n = 30;
    let mut m = Src::default();
    let mut scales = std::collections::BTreeMap::new();
    for seed in 1..=n {
        let s = generate(Genre::Chiptune, seed, &Options::default());
        *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
        let x = src_metrics(&s);
        for (a, b) in [
            (&mut m.bpm, x.bpm),
            (&mut m.pulse_avg, x.pulse_avg),
            (&mut m.pulse_over2, x.pulse_over2),
            (&mut m.pulse_poly, x.pulse_poly),
            (&mut m.tri_poly, x.tri_poly),
            (&mut m.tonal_over3, x.tonal_over3),
            (&mut m.noise_clash, x.noise_clash),
            (&mut m.arp_bars, x.arp_bars),
            (&mut m.pulse_tracks, x.pulse_tracks),
        ] {
            *a += b / n as f64;
        }
        m.pulse_max = m.pulse_max.max(x.pulse_max);
    }
    println!("Chiptune: {m:?} 旋法 {scales:?}");
    // 主旋律の休む隙間 (1 拍以上続く主旋律の休みで、前後 2 小節以内に主旋律があるもの。16 分の格子) で 2 本目のパルスが
    // 鳴らすもの: [隙間, アルペジオ, pulse2 (エコー / ハモリ)]
    let mut gap = [0usize; 3];
    for seed in 1..=n {
        let s = generate(Genre::Chiptune, seed, &Options::default());
        let steps = s.bars as usize * 16;
        let on = |names: &[&str]| {
            let mut v = vec![false; steps];
            for e in names.iter().flat_map(|t| stats::expand(&s, t)) {
                let a = (e.beat * 4.0).round() as usize;
                let b = ((e.beat + e.dur) * 4.0).round().max(a as f64 + 1.0) as usize;
                v.iter_mut()
                    .take(b.min(steps))
                    .skip(a)
                    .for_each(|x| *x = true);
            }
            v
        };
        let (lead, p2, arp) = (on(&["lead", "lead_alt"]), on(&["pulse2"]), on(&["arp"]));
        for i in (0..steps).filter(|&i| !lead[i]) {
            let near = lead[i.saturating_sub(32)..i].contains(&true)
                && lead[i..(i + 32).min(steps)].contains(&true);
            let run = (0..i).rev().take_while(|&j| !lead[j]).count()
                + (i..steps).take_while(|&j| !lead[j]).count();
            if near && run >= 4 {
                gap[0] += 1;
                gap[1] += arp[i] as usize;
                gap[2] += (!arp[i] && p2[i]) as usize;
            }
        }
    }
    println!(
        "主旋律の休む隙間 {} 格子: アルペジオ {}、pulse2 {}",
        gap[0], gap[1], gap[2]
    );
    // パルスは 2 声まで (例外は曲の最後の和音のヒットだけ。直す前は 45 % の格子で 3〜4 声)、三角波は単音、
    // アルペジオはパルス 2 本目の空いた所に残る、テンポ 140〜160、主旋律の休む隙間の 4 割以上でアルペジオ・2 本目が鳴る
    let checks = [
        ("パルス 2 声まで", m.pulse_over2 < 0.005),
        ("三角波は単音", m.tri_poly == 0.0),
        ("音程のある声は 3 声まで", m.tonal_over3 < 0.005),
        ("アルペジオ", m.arp_bars >= 0.05),
        ("テンポ", (140.0..=160.0).contains(&m.bpm)),
        // 主旋律が休む隙間は 2 本目が埋める (ユーザーの仕様: 隙間でアルペジオに切り替える。いまは半分がアルペジオ)
        ("隙間のアルペジオ", gap[1] * 5 >= gap[0] * 2),
        // 4 割以上: 上げる転調を 3 割の曲にした (docs/genres/chiptune.md 13 章) ので、転調の前のブリッジの終わりで主旋律が
        // 休みアルペジオが鳴る隙間が減った (5 割 → 4 割台)
        ("隙間の 2 本目", (gap[1] + gap[2]) * 5 >= gap[0] * 2),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {m:?}");
}

/// 主題 (A・B) のキックの型 (docs/genres/chiptune.md 13.2): 曲ごとに 4 つ打ち・1・3 拍・8 ビートのどれか 1 つで、4 つ打ち以外も
/// 出る (以前は全曲 4 つ打ち)。`--nocapture` で型ごとの曲の割合を出す
#[test]
fn chiptune_beats() {
    let n = 200;
    let mut kicks: std::collections::BTreeMap<String, usize> = Default::default();
    let mut bad = vec![];
    // 4 つ打ちでない曲のうち、展開の直前の小節のキックの変化 (`rhythm::accents`) がある曲
    let (mut other, mut accented) = (0, 0);
    for seed in 1..=n {
        let p = plan_for(Genre::Chiptune.def(), seed, &Options::default());
        let s = generate(Genre::Chiptune, seed, &Options::default());
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        let theme: std::collections::BTreeSet<&str> = p
            .secs
            .iter()
            .filter(|x| matches!(x.part, Part::ThemeA | Part::ThemeB))
            .flat_map(|x| {
                kick.clips
                    .iter()
                    // 展開の直前の小節の変化 (`rhythm::accents` の acc_*・転調の前の four_stop) は除く
                    .filter(move |pl| {
                        pl.param.is_none()
                            && (x.at..x.end()).contains(&pl.at.bar)
                            && !pl.clip.starts_with("acc_")
                            && pl.clip != "four_stop"
                    })
                    // フィルでキックを抜いた小節 (`fill_cut`) は、元の型の名前に `_y<番号>` が付く
                    .map(|pl| pl.clip.split("_y").next().unwrap())
            })
            .collect();
        if !theme.contains("four") {
            other += 1;
            accented += kick.clips.iter().any(|pl| pl.clip.starts_with("acc_")) as usize;
        }
        if theme.len() != 1 {
            bad.push(format!("{seed}: 主題のキック {theme:?}"));
        }
        for c in theme {
            *kicks.entry(c.to_string()).or_default() += 1;
        }
    }
    println!(
        "主題のキックの型 ({n} 曲): {kicks:?} / 4 つ打ちでない {other} 曲のうちキックの変化のある曲 {accented}"
    );
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(accented * 3 >= other, "{accented} / {other}");
    for k in ["four", "chip_kick13", "chip_kick8"] {
        let r = kicks.get(k).copied().unwrap_or(0) as f64 / n as f64;
        assert!((0.15..=0.55).contains(&r), "{k}: {r:.2} {kicks:?}");
    }
}

/// 歌もの型 (型 2) の B メロ (docs/genres/chiptune.md 13.3): ハーフタイム (キックが 1 拍目だけ・スネアが 3 拍目だけ) でなく、
/// ビートを保つ (キックが小節に 2 つ以上・スネアの 2・4 拍・ハット) プリコーラスで、ビルドとして数える
#[test]
fn chiptune_bmelo_keeps_beat() {
    let mut bad = vec![];
    let mut songs = 0;
    for seed in 1..=200 {
        let p = plan_for(Genre::Chiptune.def(), seed, &Options::default());
        let pre: Vec<_> = p
            .secs
            .iter()
            .filter(|x| x.tpl.is_some_and(|t| t.has(form::Trick::PreChorus)))
            .collect();
        if pre.is_empty() {
            continue;
        }
        songs += 1;
        let s = generate(Genre::Chiptune, seed, &Options::default());
        let clips = |track: &str, x: &Sec| -> Vec<String> {
            s.tracks
                .iter()
                .filter(|t| t.name == track)
                .flat_map(|t| &t.clips)
                .filter(|pl| pl.param.is_none() && (x.at..x.end()).contains(&pl.at.bar))
                .map(|pl| pl.clip.clone())
                .collect()
        };
        for x in pre {
            let (kick, snare, hat) = (clips("kick", x), clips("snare", x), clips("hat", x));
            let kicks_per_bar = kick.iter().all(|c| {
                s.clips[c].notes.as_ref().is_some_and(|n| {
                    n.0.iter()
                        .filter(|t| matches!(t, crate::score::Token::Note { .. }))
                        .count() as f64
                        / (s.clips[c].body_len() / 4.0)
                        >= 2.0
                })
            });
            if x.part != Part::Bridge
                || x.kind() != crate::score::SectionKind::Build
                || kick.is_empty()
                || !kicks_per_bar
                || !snare.iter().any(|c| c == "backbeat")
                || hat.is_empty()
            {
                bad.push(format!(
                    "{seed} bar {}: kick {kick:?} snare {snare:?} hat {hat:?}",
                    x.at
                ));
            }
        }
    }
    println!("B メロのある曲 (200 曲): {songs}");
    assert!(songs >= 20, "{songs}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
