//! electro-house の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// エレクトロハウスの曲全体の音量: seed 1〜12 を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn electro_house_loudness() {
    if skip_genre(Genre::ElectroHouse) {
        return;
    }
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(4..=12).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (Genre::ElectroHouse, s)).collect();
    let res: Vec<(u64, f64, f64, f64, usize)> = seeds
        .iter()
        .zip(songs(&jobs))
        .map(|(&seed, x)| (seed, x.rms_db, x.peak_db, x.mono_db, x.nan))
        .collect();
    let mut bad = vec![];
    for &(seed, rms, peak, mono, nan) in &res {
        println!(
            "seed {seed}: RMS {rms:.2} / peak {peak:.2} dBFS / モノラル化 {mono:.2} dB / NaN {nan}"
        );
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 || mono < -1.5 || nan > 0 {
            bad.push(format!(
                "seed {seed}: RMS {rms:.1} / peak {peak:.1} / モノ {mono:.2} / NaN {nan}"
            ));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 2.0 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ハードシンクのプラック (docs/sound_issues_plan.md P14 の D、docs/genres/electro-house.md 15 章): 切り替えのある曲の最初の
/// 4 曲で、リフの `stab_pluck` の主音とオクターブ上の単音 (後段込み、サイドチェイン無し) の、いちばん強い成分が基音の何倍か
/// (21 ms の窓) を発音から 3・30・60・120 ms で数え、同じ後段で前の音色 (big room のプラック) を鳴らした値と並べる。
/// 主音はシンクの山が頭で上の倍音 (2.5 倍以上) にあり、2.5 倍以下へ下りる。短い減衰のままで、曲の中のトラックの音量は前と揃う
#[test]
fn electro_house_sync_pluck() {
    use super::super::super::sound::{by_input, hit_feats, solo_pcm};
    use crate::compose::sound::{adsr, synth};
    use crate::score::{Follow, Score};
    use crate::synth::Preset;
    if skip_genre(Genre::ElectroHouse) {
        return;
    }
    const T: &str = "stab_pluck";
    let make = |seed| generate(Genre::ElectroHouse, seed, &Options::default());
    let all: Vec<u64> = (1..=30)
        .filter(|&x| !stats::expand(&make(x), T).is_empty())
        .collect();
    println!("使う曲 (seed 1〜30): {all:?}");
    // 前の音色 (このトラックだけ)
    let before = |s: &Score| -> Score {
        let mut s = s.clone();
        let t = s.tracks.iter_mut().find(|t| t.name == T).unwrap();
        t.inst = synth(Some(Preset::BigroomPluck), |s| {
            adsr(s, 0.001, 0.25, 0.0, 0.1);
            (s.unison, s.detune, s.spread) = (2, 0.06, 1.0);
        });
        t.volume = 0.25;
        s.oscs.retain(|o| o.track != T);
        s
    };
    // 曲の中のトラックの、音の鳴る間の RMS (dB。最初の 8 小節の区間だけ描く)
    let level = |s: &Score| -> f64 {
        let group: Vec<usize> = s
            .tracks
            .iter()
            .map(|t| if t.name == T { 0 } else { usize::MAX })
            .collect();
        let group = by_input(s, &group);
        let mut r = crate::render::Renderer::new(s).unwrap();
        let bars = r.meta().bars.clone();
        let mut ev = stats::expand(s, T);
        let end = (ev[0].beat / 4.0) as usize + 8;
        ev.retain(|e| e.beat < end as f64 * 4.0);
        let (mut out, mut st) = (vec![0.0; 8192], vec![vec![0.0; 8192]]);
        let mut x: Vec<f32> = vec![];
        while x.len() < bars[end] as usize * 2 {
            st[0].fill(0.0);
            let k = r.render_stems(&mut out, &group, &mut st);
            x.extend(&st[0][..k * 2]);
        }
        let (mut e, mut n) = (0.0, 0);
        for v in &ev {
            let bar = (v.beat / 4.0) as usize;
            let beat = (bars[bar + 1] - bars[bar]) as f64 / 4.0;
            let a = bars[bar] as usize + (v.beat % 4.0 * beat) as usize;
            let w = &x[a * 2..(a + (v.dur * beat) as usize) * 2];
            e += w.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
            n += w.len();
        }
        10.0 * (e / n as f64).log10()
    };
    // 発音から `ms` の、いちばん強い成分の周波数 (Hz)
    let peak = |mono: &[f64], ms: usize| -> f64 {
        const N: usize = 1024;
        let mut re = vec![0.0; 4096];
        for (i, v) in mono[ms * 48..][..N].iter().enumerate() {
            re[i] = v * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos());
        }
        let mut im = vec![0.0; 4096];
        fft(&mut re, &mut im);
        let p = |k: usize| re[k] * re[k] + im[k] * im[k];
        let k = (8..1024).max_by(|&a, &b| p(a).total_cmp(&p(b))).unwrap();
        k as f64 * 48_000.0 / 4096.0
    };
    let check = |seed: u64| -> (String, Vec<String>) {
        let (s, mut log, mut bad) = (make(seed), String::new(), vec![]);
        let old = before(&s);
        let low = stats::expand(&s, T).iter().map(|e| e.midi).min().unwrap();
        let t = s.tracks.iter().find(|t| t.name == T).unwrap();
        let oct = t.clips.iter().find(|c| c.param.is_none()).unwrap().octave;
        for (deg, up) in [("1", 0), ("8", 12)] {
            let f0 = 440.0 * 2f64.powf((low as f64 + up as f64 - 69.0) / 12.0);
            for (name, x) in [("前", &old), ("シンク", &s)] {
                let text = format!("{deg}:4 .:4 .:2 | .:1");
                let pcm = solo_pcm(x, T, &text, Follow::None, oct).unwrap();
                let mono: Vec<f64> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1]) as f64).collect();
                let on = mono.iter().position(|v| v.abs() > 1e-3).unwrap();
                let h = hit_feats(&pcm);
                let v = [3, 30, 60, 120].map(|ms| peak(&mono[on..], ms) / f0);
                log += &format!(
                    "seed {seed} {f0:.0} Hz {name}: 山 {v:.1?} 倍、-20 dB まで {:.0} ms、RMS {:.1}、帯域 {:.1?}\n",
                    h.t20_ms, h.rms, h.bands
                );
                if name == "シンク" && (h.t20_ms > 250.0 || up == 0 && (v[0] < 2.5 || v[3] > 2.5))
                {
                    bad.push(format!(
                        "seed {seed} {deg}: 山 {v:?}、減衰 {:.0} ms",
                        h.t20_ms
                    ));
                }
            }
        }
        let (a, b) = (level(&old), level(&s));
        log += &format!("seed {seed}: 曲の中の RMS {a:.1} → {b:.1} dB\n");
        if (b - a).abs() > 2.0 {
            bad.push(format!("seed {seed}: 音量 {a:.1} → {b:.1} dB"));
        }
        (log, bad)
    };
    let mut bad = vec![];
    std::thread::scope(|sc| {
        let hs: Vec<_> = all
            .iter()
            .take(4)
            .map(|&x| {
                sc.spawn({
                    let check = &check;
                    move || check(x)
                })
            })
            .collect();
        for h in hs {
            let (log, b) = h.join().unwrap();
            print!("{log}");
            bad.extend(b);
        }
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// サブの候補ごとの低域
#[test]
fn electro_house_bass_low_ends() {
    super::jcore::bass_low_ends(Genre::ElectroHouse, 3, 3, f64::MIN..=1.0, -6.0);
}
