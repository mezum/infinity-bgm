//! melodicdubstep の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// ダブステップの曲全体の音量 (docs/sound_design.md「ダブステップ」): 10 曲を描画し、RMS が -18〜-14 dBFS (導入・アウトロのドラムを抜いたので下限 -18。`rms_floor`)、peak が
/// リミッタの天井 (-1 dBFS) の近く (-1.5 dBFS 以上。ウォブル・サブの持続音が主で波高率の小さい短い曲は天井に届く手前で
/// RMS の上限に近づくので、他のジャンルの -1.3 より 0.2 dB 緩い)。ウォブルとサブで曲ごとにばらつきやすいので、
/// 最大 − 最小を 1.5 dB 以内に
#[test]
fn melodicdubstep_loudness() {
    if skip_genre(Genre::MelodicDubstep) {
        return;
    }
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([4, 6, 10, 12, 17]).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (Genre::MelodicDubstep, s)).collect();
    let res: Vec<(u64, f64, f64)> = seeds
        .iter()
        .zip(songs(&jobs))
        .map(|(&seed, x)| (seed, x.rms_db, x.peak_db))
        .collect();
    let mut bad = vec![];
    for &(seed, rms, peak) in &res {
        println!("seed {seed}: RMS {rms:.1} / peak {peak:.1} dBFS");
        if !(rms_floor(Genre::MelodicDubstep)..=-14.0).contains(&rms) || peak < -1.5 {
            bad.push(format!("seed {seed}: RMS {rms:.1} / peak {peak:.1}"));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 1.5 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// グロウルベース (docs/sound_issues_plan.md P14 の A、docs/genres/melodic-dubstep.md 7 章。リースの曲は除く) を数える (ドロップの間):
/// lfo1 の周期の時間の割合 (譜面)、ベースの倍音の重心 (100 Hz〜8 kHz、43 ms ごと) の p10・p50・p90、ベース・サブ・リードの RMS
/// (マスター前、ドロップの全体の出力比。ベースは 200 Hz〜2 kHz も)、出力の 120 Hz 以下のサイド / ミッド、120 Hz 以下のミッドの小節ごとの RMS のばらつき。
/// 重心が動くこと (p90 / p10 が 1 オクターブ以上) と、120 Hz 以下がモノ (サイド / ミッド −20 dB 以下。ウォブルの頃は −13〜−15 dB) を確かめる
#[test]
fn melodicdubstep_growl() {
    use super::super::super::sound::{by_input, synth_name};
    use crate::score::SectionKind as K;
    if skip_genre(Genre::MelodicDubstep) {
        return;
    }
    const N: usize = 2048;
    let db = |x: f64| 10.0 * x.max(1e-20).log10();
    let mut bad = vec![];
    let seeds: Vec<u64> = (1..=8)
        .filter(|&seed| {
            let s = generate(Genre::MelodicDubstep, seed, &Options::default());
            synth_name(&s, "bass").as_deref() != Some("DubReese")
        })
        .take(4)
        .collect();
    let rows = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                sc.spawn(move || {
                    let s = generate(Genre::MelodicDubstep, seed, &Options::default());
                    // 周期の割合 (ドロップの小節の数で)
                    let mut rates: BTreeMap<String, u32> = BTreeMap::new();
                    let t = s.tracks.iter().find(|t| t.name == "bass").unwrap();
                    let drops: Vec<(u32, u32)> = s
                        .sections
                        .iter()
                        .filter(|x| x.kind == K::Drop)
                        .map(|x| (x.at, x.at + x.bars))
                        .collect();
                    let in_drop = |bar: u32| drops.iter().any(|d| (d.0..d.1).contains(&bar));
                    for d in &drops {
                        for bar in d.0..d.1 {
                            let r = t
                                .clips
                                .iter()
                                .filter(|c| {
                                    c.param.as_deref() == Some("lfo1.sync") && c.at.bar <= bar
                                })
                                .max_by_key(|c| c.at.bar)
                                .map(|c| s.clips[&c.clip].env.as_ref().unwrap().0[0].1);
                            *rates.entry(format!("{r:?}")).or_default() += 1;
                        }
                    }
                    let names = ["bass", "sub", "lead"];
                    let group: Vec<usize> = s
                        .tracks
                        .iter()
                        .map(|t| {
                            names
                                .iter()
                                .position(|n| *n == t.name)
                                .unwrap_or(usize::MAX)
                        })
                        .collect();
                    let group = by_input(&s, &group);
                    let mut r = crate::render::Renderer::new(&s).unwrap();
                    let meta = r.meta().clone();
                    let mut out = vec![0.0; N * 2];
                    let mut st = vec![vec![0.0; N * 2]; names.len()];
                    let (mut pos, mut cents) = (0u64, vec![]);
                    let mut e = [0f64; 4];
                    let (mut lo_mid, mut lo_side) = (0f64, 0f64);
                    // ベースの 200 Hz〜2 kHz・出力の全体 (どちらもスペクトルの和)
                    let (mut b_mid, mut m_all) = (0f64, 0f64);
                    let mut per_bar: BTreeMap<u32, f64> = BTreeMap::new();
                    let hann: Vec<f64> = (0..N)
                        .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos())
                        .collect();
                    let spec = |x: Vec<f64>| -> Vec<f64> {
                        let mut re: Vec<f64> = x.iter().zip(&hann).map(|(a, w)| a * w).collect();
                        let mut im = vec![0.0; N];
                        fft(&mut re, &mut im);
                        (0..N / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect()
                    };
                    let hz = 48_000.0 / N as f64;
                    loop {
                        for x in st.iter_mut() {
                            x.fill(0.0);
                        }
                        let k = r.render_stems(&mut out, &group, &mut st);
                        if k < N {
                            break;
                        }
                        let bar = meta.bar_at(pos + N as u64 / 2);
                        pos += k as u64;
                        if !in_drop(bar) {
                            continue;
                        }
                        let en = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
                        e[0] += en(&out);
                        for i in 0..3 {
                            e[i + 1] += en(&st[i]);
                        }
                        let b = spec(
                            st[0]
                                .chunks(2)
                                .map(|f| 0.5 * (f[0] + f[1]) as f64)
                                .collect(),
                        );
                        let (lo, hi) = ((100.0 / hz) as usize, (8000.0 / hz) as usize);
                        let p: f64 = b[lo..hi].iter().sum();
                        if p > 1e-6 {
                            cents.push((lo..hi).map(|i| i as f64 * hz * b[i]).sum::<f64>() / p);
                        }
                        let m = spec(out.chunks(2).map(|f| 0.5 * (f[0] + f[1]) as f64).collect());
                        let sd = spec(out.chunks(2).map(|f| 0.5 * (f[0] - f[1]) as f64).collect());
                        let top = (120.0 / hz) as usize + 1;
                        let (mm, ss): (f64, f64) = (m[..top].iter().sum(), sd[..top].iter().sum());
                        lo_mid += mm;
                        b_mid += b[(200.0 / hz) as usize..(2000.0 / hz) as usize]
                            .iter()
                            .sum::<f64>();
                        m_all += m.iter().sum::<f64>();
                        lo_side += ss;
                        *per_bar.entry(bar).or_default() += mm;
                    }
                    cents.sort_by(|a, b| a.total_cmp(b));
                    let q = |f: f64| cents[((cents.len() - 1) as f64 * f) as usize];
                    let bars: Vec<f64> = per_bar.values().map(|v| db(*v)).collect();
                    let mean = bars.iter().sum::<f64>() / bars.len() as f64;
                    let sd_db = (bars.iter().map(|v| (v - mean).powi(2)).sum::<f64>()
                        / bars.len() as f64)
                        .sqrt();
                    (
                        seed,
                        rates,
                        [q(0.1), q(0.5), q(0.9)],
                        [db(e[1] / e[0]), db(e[2] / e[0]), db(e[3] / e[0])],
                        db(lo_side / lo_mid),
                        sd_db,
                        db(b_mid / m_all),
                    )
                })
            })
            .collect();
        hs.into_iter()
            .map(|h| h.join().unwrap())
            .collect::<Vec<_>>()
    });
    for (seed, rates, c, lv, side, sd, bm) in rows {
        println!(
            "seed {seed}: 周期 {rates:?} / 重心 p10 {:.0} p50 {:.0} p90 {:.0} Hz ({:.2} oct) / bass {:+.1} (200 Hz〜2 kHz {bm:+.1}) sub {:+.1} lead {:+.1} dB / <120 Hz サイド {side:.1} dB・小節ごとのばらつき {sd:.2} dB",
            c[0],
            c[1],
            c[2],
            (c[2] / c[0]).log2(),
            lv[0],
            lv[1],
            lv[2],
        );
        if (c[2] / c[0]).log2() < 1.0 || side > -20.0 {
            bad.push(format!("seed {seed}: 重心 {c:?}、サイド {side:.1}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// トーキングベース (docs/sound_issues_plan.md P14 の B、docs/genres/melodic-dubstep.md 8 章): 使う曲の最初の 4 曲で、`talk` の
/// 音の 16 分ごとに母音の山の偏りを数える (後段・サイドチェイン込みのトラックの音、頭の 50 ms から 43 ms)。
/// 開き = 550〜900 / 200〜500 Hz (アで大きい)、前寄り = 1.5〜2.2 k / 700〜1300 Hz (イで大きい)。
/// 同じ音符を前の応答の音色 (`bass2` の FM のグロウル) で鳴らした値と並べる。母音の差と、音量が前と揃うことを確かめる
#[test]
fn melodicdubstep_talking_bass() {
    use super::super::super::sound::by_input;
    use crate::score::{Instrument, Score};
    if skip_genre(Genre::MelodicDubstep) {
        return;
    }
    const N: usize = 2048;
    let make = |seed| generate(Genre::MelodicDubstep, seed, &Options::default());
    let has = |s: &Score| s.tracks.iter().any(|t| t.name == "talk");
    let all: Vec<u64> = (1..=30).filter(|&x| has(&make(x))).collect();
    println!("使う曲 (seed 1〜30): {all:?}");
    // 音の高さは前の応答 (`bass2`。1 回目のドロップ) と同じベースの範囲
    let top = |n: &str| {
        let mut v: Vec<i64> = all
            .iter()
            .flat_map(|&x| stats::expand(&make(x), n))
            .map(|e| e.midi as i64)
            .collect();
        v.sort();
        println!(
            "{n}: MIDI {}〜{} (中央 {})",
            v[0],
            v[v.len() - 1],
            v[v.len() / 2]
        );
        v[v.len() / 2]
    };
    assert!((top("talk") - top("bass2")).abs() <= 3);
    // 1 曲の (母音, 開き dB, 前寄り dB) の列と、音の間の RMS (dB)
    let measure = |s: &Score| -> (Vec<(u8, f64, f64)>, f64) {
        let vowels: Vec<u8> = {
            let s = make(s.seed);
            let t = s.tracks.iter().find(|t| t.name == "talk").unwrap();
            let Instrument::Synth(p) = &t.inst else {
                unreachable!()
            };
            p.step
                .values
                .iter()
                .map(|v| (v * 4.0).round() as u8)
                .collect()
        };
        // `talk` と、そのサイドチェインの検出元だけを描く
        let keep: Vec<String> = s
            .tracks
            .iter()
            .filter(|t| t.name == "talk")
            .flat_map(|t| t.fx.iter().filter_map(|f| f.source().map(String::from)))
            .chain(["talk".into()])
            .collect();
        let s = &{
            let mut x = s.clone();
            // トラックの並びは変えない (音源の乱数がトラックの番号で変わる)
            for t in x.tracks.iter_mut().filter(|t| !keep.contains(&t.name)) {
                t.clips.clear();
                t.fx.clear();
            }
            x.oscs.retain(|o| keep.contains(&o.track));
            for b in &mut x.buses {
                b.from.retain(|t| keep.contains(t));
                b.sends.retain(|s| keep.contains(&s.track));
            }
            x.prune_buses();
            x
        };
        let group: Vec<usize> = s
            .tracks
            .iter()
            .map(|t| if t.name == "talk" { 0 } else { usize::MAX })
            .collect();
        let group = by_input(s, &group);
        let mut r = crate::render::Renderer::new(s).unwrap();
        let meta = r.meta().clone();
        let mut out = vec![0.0; N * 2];
        let mut st = vec![vec![0.0; N * 2]];
        let mut x: Vec<f64> = vec![];
        loop {
            st[0].fill(0.0);
            let k = r.render_stems(&mut out, &group, &mut st);
            if k == 0 {
                break;
            }
            x.extend(st[0][..k * 2].chunks(2).map(|f| 0.5 * (f[0] + f[1]) as f64));
        }
        let hz = 48_000.0 / N as f64;
        let db = |a: f64, b: f64| 10.0 * (a.max(1e-20) / b.max(1e-20)).log10();
        let (mut v, mut e, mut n) = (vec![], 0.0, 0usize);
        for ev in stats::expand(s, "talk") {
            for q in 0..(ev.dur * 4.0).round() as usize {
                let beat = ev.beat + q as f64 * 0.25;
                let bar = (beat / 4.0).floor() as usize;
                let len = (meta.bars[bar + 1] - meta.bars[bar]) as f64 / 4.0;
                let a = meta.bars[bar] as usize + ((beat % 4.0) * len) as usize + 2400;
                let w = &x[a..a + N];
                e += w.iter().map(|v| v * v).sum::<f64>();
                n += N;
                let mut re: Vec<f64> = w
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        v * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos())
                    })
                    .collect();
                let mut im = vec![0.0; N];
                fft(&mut re, &mut im);
                let band = |lo: f64, hi: f64| -> f64 {
                    ((lo / hz) as usize..(hi / hz) as usize)
                        .map(|k| re[k] * re[k] + im[k] * im[k])
                        .sum()
                };
                v.push((
                    vowels[((beat % 4.0) * 2.0 + 0.01) as usize],
                    db(band(550.0, 900.0), band(200.0, 500.0)),
                    db(band(1500.0, 2200.0), band(700.0, 1300.0)),
                ));
            }
        }
        (v, db(e / n as f64, 1.0))
    };
    let med = |v: &[(u8, f64, f64)], vs: &[u8], g: fn(&(u8, f64, f64)) -> f64| -> f64 {
        let mut v: Vec<f64> = v.iter().filter(|n| vs.contains(&n.0)).map(g).collect();
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
    };
    let mut bad = vec![];
    let (mut old, mut new, mut gain) = (vec![], vec![], 0.0);
    for &seed in all.iter().take(4) {
        let s = make(seed);
        let mut fm = s.clone();
        let b2 = fm
            .tracks
            .iter()
            .find(|t| t.name == "bass2")
            .unwrap()
            .clone();
        let t = fm.tracks.iter_mut().find(|t| t.name == "talk").unwrap();
        (t.inst, t.fx, t.volume) = (b2.inst, b2.fx, b2.volume);
        let ((a, la), (b, lb)) = std::thread::scope(|sc| {
            let h = crate::test_jobs::spawn(sc, || measure(&fm));
            let b = crate::test_jobs::spawn(sc, || measure(&s));
            (h.join().unwrap(), b.join().unwrap())
        });
        println!("seed {seed}: 応答の RMS {la:.1} → {lb:.1} dB");
        if (lb - la).abs() > 3.0 {
            bad.push(format!("seed {seed}: 応答の RMS {la:.1} → {lb:.1} dB"));
        }
        gain += (lb - la) / 4.0;
        old.extend(a);
        new.extend(b);
    }
    println!("応答の RMS の差の平均 {gain:+.1} dB");
    if gain.abs() > 1.5 {
        bad.push(format!("応答の RMS の差の平均 {gain:+.1} dB"));
    }
    let mut diff = (0.0, 0.0);
    for (name, v) in [("FM のグロウル", &old), ("トーキング", &new)] {
        for (k, w) in [(0, "A"), (2, "I"), (3, "O")] {
            println!(
                "{name} {w}: {} 個、開き {:+.1} dB、前寄り {:+.1} dB",
                v.iter().filter(|n| n.0 == k).count(),
                med(v, &[k], |n| n.1),
                med(v, &[k], |n| n.2)
            );
        }
        diff = (
            med(v, &[0], |n| n.1) - med(v, &[2, 3], |n| n.1),
            med(v, &[2], |n| n.2) - med(v, &[0, 3], |n| n.2),
        );
        println!(
            "{name}: ア − イ・オ (開き) {:+.1} dB、イ − ア・オ (前寄り) {:+.1} dB",
            diff.0, diff.1
        );
    }
    if diff.0.is_nan() || diff.1.is_nan() || diff.0 < 6.0 || diff.1 < 6.0 {
        bad.push(format!("母音の差 {diff:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
