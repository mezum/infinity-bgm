//! 物理モデルのピアノの検査と、既存のプリセット `grand_piano` も含めた比べの表 (docs/physical_piano.md)。
//! 表: `cargo test --release -p inst-piano -- --ignored --nocapture`

use ibgm_sdk::{BlockEvent, CTRL, Ctx, InstrumentKind, MAX_BLOCK, ParamMap, Value};
use inst_piano::Kind;
use std::f64::consts::TAU;

const SR: f64 = 48_000.0;

/// (打つ時刻 秒, 離す時刻 秒, MIDI 番号, ベロシティ 0〜1)
type Hit = (f64, f64, f32, f32);

/// 音源を描く (左右)。block はブロックの長さ (`CTRL` の倍数)
fn play(hits: &[Hit], secs: f64, pedal: bool, block: usize) -> [Vec<f32>; 2] {
    let mut p = ParamMap::defaults(Kind.params());
    p.0[0].1 = Value::Num(pedal as u8 as f32);
    play_with(p, hits, secs, block)
}

fn play_with(p: ParamMap, hits: &[Hit], secs: f64, block: usize) -> [Vec<f32>; 2] {
    play_auto(p, hits, &[], secs, block)
}

/// sets はオートメーション (秒, パラメータの番号, 値)
fn play_auto(
    p: ParamMap,
    hits: &[Hit],
    sets: &[(f64, u32, f32)],
    secs: f64,
    block: usize,
) -> [Vec<f32>; 2] {
    let mut inst = Kind.create(&p, SR as f32, 1).unwrap();
    let n = (secs * SR) as usize;
    let mut out = [vec![0f32; n], vec![0f32; n]];
    let [l, r] = &mut out;
    let at = |t: f64| (t * SR) as usize;
    for (b, (l, r)) in l.chunks_mut(block).zip(r.chunks_mut(block)).enumerate() {
        let from = b * block;
        let mut ev = vec![];
        for k in (0..l.len()).step_by(CTRL) {
            let frame = (from + k) as u64;
            let now = sets
                .iter()
                .filter(|x| (from + k..from + k + CTRL).contains(&at(x.0)));
            ev.extend(now.map(|x| (k as u32, BlockEvent::Set(x.1, x.2))));
            ev.push((
                k as u32,
                BlockEvent::Control(Ctx {
                    sr: SR as f32,
                    spb: 24000.0,
                    beat: 0.0,
                    frame,
                }),
            ));
        }
        for (id, h) in hits.iter().enumerate() {
            let id = id as u32;
            for (t, on) in [(at(h.0), true), (at(h.1), false)] {
                if (from..from + l.len()).contains(&t) {
                    let e = if on {
                        BlockEvent::NoteOn {
                            id,
                            midi: Some(h.2),
                            vel: h.3,
                            legato: false,
                            len: 1,
                        }
                    } else {
                        BlockEvent::NoteOff(id)
                    };
                    ev.push(((t - from) as u32, e));
                }
            }
        }
        ev.sort_by_key(|e| e.0);
        inst.run(l, r, &ev);
    }
    out
}

fn mono(x: &[Vec<f32>; 2]) -> Vec<f64> {
    x[0].iter()
        .zip(&x[1])
        .map(|(l, r)| 0.5 * (l + r) as f64)
        .collect()
}

fn one(midi: f32, vel: f32, secs: f64) -> Vec<f64> {
    mono(&play(&[(0.0, 1e9, midi, vel)], secs, false, MAX_BLOCK))
}

/// 平均律の音程 (Hz)
fn hz(midi: f32) -> f64 {
    440.0 * 2f64.powf((midi as f64 - 69.0) / 12.0)
}

/// 周波数 f の成分の強さ (ハン窓)
fn level(x: &[f64], f: f64) -> f64 {
    let (mut re, mut im, n) = (0.0, 0.0, x.len() as f64);
    for (i, v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (TAU * i as f64 / n).cos();
        let (s, c) = (TAU * f * i as f64 / SR).sin_cos();
        re += v * w * c;
        im += v * w * s;
    }
    4.0 * re.hypot(im) / n
}

/// f の近く (±span セント) の山の (周波数, 強さ)
fn peak(x: &[f64], f: f64, span: f64) -> (f64, f64) {
    let at = |c: f64| level(x, f * 2f64.powf(c / 1200.0));
    // 主ローブより細かい刻みで探し、山の周りを詰める
    let bin = 1200.0 * (1.0 + SR / x.len() as f64 / f).log2();
    let step = (bin * 0.5).min(span / 4.0);
    let k = (span / step).ceil() as i32;
    let best = (-k..=k)
        .map(|i| (i as f64 * step, at(i as f64 * step)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
        .0;
    let (mut lo, mut hi) = (best - step, best + step);
    for _ in 0..12 {
        let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if at(a) < at(b) { lo = a } else { hi = b }
    }
    let c = 0.5 * (lo + hi);
    (f * 2f64.powf(c / 1200.0), at(c))
}

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-12).log10()
}

fn peak_abs(x: &[f64]) -> f64 {
    x.iter().fold(0.0, |a, v| a.max(v.abs()))
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
}

/// 発散しない・NaN が無い・ピークが収まる: 全鍵盤の最強打、同じ鍵の連打、ペダルを踏んだ厚い和音、声の奪い合い
#[test]
fn stays_finite() {
    for m in 21..=108 {
        let x = one(m as f32, 1.0, 1.0);
        let p = peak_abs(&x);
        assert!(p.is_finite() && (0.02..4.0).contains(&p), "{m}: {p}");
        let (a, b) = (rms(&x[..12000]), rms(&x[36000..]));
        assert!(b < a, "{m}: 減らない {a} {b}");
    }
    let hits: Vec<Hit> = (0..200)
        .map(|i| {
            (
                i as f64 * 0.02,
                i as f64 * 0.02 + 0.05,
                [28.0, 60.0, 100.0, 21.0 + (i % 88) as f32][i % 4],
                1.0,
            )
        })
        .collect();
    let x = mono(&play(&hits, 6.0, true, MAX_BLOCK));
    let p = peak_abs(&x);
    assert!(p.is_finite() && p < 16.0, "{p}");
    assert!(rms(&x[264_000..]) < rms(&x[180_000..204_000]));
}

/// 全鍵盤で基音が平均律から ±2 セント、低・中・高の部分音が f0·n·√(1+Bn²) に合う
#[test]
fn pitch_and_inharmonicity() {
    for m in 21..=108 {
        let x = one(m as f32, 0.6, 1.2);
        let c = cents(peak(&x[4800..], hz(m as f32), 30.0).0, hz(m as f32));
        assert!(c.abs() < 2.0, "{m}: {c}");
    }
    for (m, n, b, tol) in [
        (36.0, 20, 5.09e-5, 5.0),
        (60.0, 12, 3.134e-4, 5.0),
        (84.0, 4, 2.73e-3, 5.0),
    ] {
        let x = one(m, 0.8, 1.1);
        let f = |n: f64| hz(m) * n * ((1.0 + b * n * n) / (1.0f64 + b)).sqrt();
        let c = cents(peak(&x[2400..], f(n as f64), 25.0).0, f(n as f64));
        assert!(c.abs() < tol, "{m} の {n} 番目: {c}");
    }
}

/// 強く打つほど明るい、ダンパーで止まる、ペダルで伸びる
#[test]
fn behaves_like_a_piano() {
    for m in [36.0, 48.0, 60.0, 72.0, 84.0, 90.0, 96.0, 102.0, 108.0] {
        let c = [0.3, 0.6, 1.0].map(|v| centroid(&one(m, v, 0.5), m));
        assert!(c[0] < c[1] && c[1] < c[2], "{m}: {c:?}");
    }
    let h = [(0.0, 0.5, 60.0, 0.8)];
    let [dry, wet] = [false, true].map(|p| mono(&play(&h, 1.5, p, MAX_BLOCK)));
    let tail = |x: &[f64]| db(rms(&x[48_000..]) / rms(&x[12_000..24_000]));
    assert!(
        tail(&dry) < -40.0 && tail(&wet) > -20.0,
        "{} {}",
        tail(&dry),
        tail(&wet)
    );
}

/// 隣の鍵との大きさの差、減衰の速さ、ペダルでの大きさの変化
#[test]
fn levels_and_decay() {
    let v: Vec<f64> = (36..=84)
        .map(|m| db(rms(&one(m as f32, 0.7, 0.5))))
        .collect();
    for (i, a) in v.windows(2).enumerate() {
        assert!((a[1] - a[0]).abs() < 2.5, "{}: {a:?}", 36 + i);
    }
    // Fletcher 1962 の図 6 の T20 (C6 の 0.21 秒は前後の鍵から外れるので合わせない)
    for (m, want) in [
        (24.0, 2.8),
        (36.0, 1.26),
        (48.0, 1.26),
        (60.0, 1.24),
        (72.0, 1.1),
        (96.0, 0.8),
    ] {
        let t = time_to(&envelope(&one(m, 0.8, 5.0)), -20.0);
        assert!((t / want - 1.0).abs() < 0.2, "{m}: T20 {t} (実測 {want})");
    }
    for m in [36.0, 48.0, 60.0] {
        let (early, late) = slopes(&one(m, 0.8, 12.0));
        assert!(early > 1.5 * late, "{m}: {early} {late}");
    }
    for m in [36.0, 48.0, 60.0, 72.0, 84.0] {
        let [a, b] = [false, true]
            .map(|p| rms(&mono(&play(&[(0.0, 2.0, m, 0.8)], 1.0, p, MAX_BLOCK))[..48_000]));
        assert!(db(b / a).abs() < 4.0, "{m}: ペダルで {} dB", db(b / a));
    }
}

/// ペダルの踏み直し (0.12 秒上げる): 離した和音は、踏み直した直後に −25 dB 以下、その 0.25 秒後に −40 dB 以下
/// (響板の低い余韻が少し残る)。押さえている音は続く
#[test]
fn pedal_change_clears() {
    let sets = [(0.12, 0, 1.0), (1.0, 0, 0.0), (1.12, 0, 1.0)];
    for chord in [[48.0, 52.0, 55.0, 60.0], [60.0, 64.0, 67.0, 72.0]] {
        let run = |end: f64| {
            let h = chord.map(|m| (0.0, end, m, 0.7));
            let p = ParamMap::defaults(Kind.params());
            let x = mono(&play_auto(p, &h, &sets, 1.5, MAX_BLOCK));
            let lv = |t: f64| db(rms(&x[(t * SR) as usize..][..4800]));
            [lv(1.15) - lv(0.9), lv(1.4) - lv(0.9)]
        };
        let (gone, held) = (run(0.9), run(9.0));
        println!("{chord:?}: 離した {gone:.1?}、押さえた {held:.1?} dB");
        assert!(gone[0] < -25.0 && gone[1] < -40.0, "{chord:?}: {gone:?}");
        assert!(held[0] > -12.0, "{chord:?}: {held:?}");
    }
}

/// 出力はブロックの長さで変わらない
#[test]
fn block_size_does_not_change_output() {
    let h = [
        (0.0, 0.3, 40.0, 0.9),
        (0.1, 0.25, 76.0, 0.5),
        (0.4, 0.6, 40.0, 1.0),
    ];
    assert_eq!(play(&h, 1.0, false, MAX_BLOCK), play(&h, 1.0, false, CTRL));
}

/// リリースカット (`damper` 200): 離してから 20 ms で −20 dB、45 ms で −40 dB 以下 (打ってから離すまでの大きさとの差)、切れ際の
/// 2 kHz より上が離す直前の +3 dB 以内 (プツッと鳴らない)。離すまでの音は既定と同じ
#[test]
fn damper_cuts_without_click() {
    let mut bad = vec![];
    for m in [52.0, 60.0, 67.0, 76.0, 84.0, 93.0] {
        let hit = [(0.0, 0.1, m, 0.8)];
        let run = |d: Option<f32>| {
            let mut p = ParamMap::defaults(Kind.params());
            if let Some(d) = d {
                p.0[2].1 = Value::Num(d);
            }
            mono(&play_with(p, &hit, 1.0, MAX_BLOCK))
        };
        let (was, x) = (run(None), run(Some(200.0)));
        let at = |ms: f64| (ms * SR / 1000.0) as usize;
        assert_eq!(was[..at(100.0)], x[..at(100.0)], "{m}: 離す前が違う");
        // 窓は低い音の 1 周期より長く
        let lv = |x: &[f64], ms: f64| db(rms(&x[at(ms)..at(ms + 10.0)]));
        let fall = |x: &[f64], to: f64| {
            let top = lv(x, 88.0);
            (100..900)
                .find(|&t| lv(x, t as f64) < top - to)
                .map(|t| t - 100)
        };
        // 2 kHz より上 (1 次の高域通過を 4 段)
        let k = (-TAU * 2000.0 / SR).exp();
        let mut h = x.clone();
        for _ in 0..4 {
            let (mut px, mut py) = (0.0, 0.0);
            for v in &mut h {
                py = k * (py + *v - px);
                px = std::mem::replace(v, py);
            }
        }
        let hi = |ms: f64| db(rms(&h[at(ms)..at(ms + 2.0)]));
        let before = (90..98).map(|t| hi(t as f64)).fold(f64::MIN, f64::max);
        let pop = (100..130).map(|t| hi(t as f64)).fold(f64::MIN, f64::max) - before;
        println!(
            "MIDI {m}: −20 / −40 dB まで 既定 {:?} / {:?} ms、切る {:?} / {:?} ms、跳ね {pop:+.1} dB",
            fall(&was, 20.0),
            fall(&was, 40.0),
            fall(&x, 20.0),
            fall(&x, 40.0)
        );
        if fall(&x, 20.0).is_none_or(|t| t > 20)
            || fall(&x, 40.0).is_none_or(|t| t > 45)
            || pop > 3.0
        {
            bad.push(m);
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// 余韻が消えきったら出力はちょうど 0 になる (非正規化数を計算し続けると、FTZ の無いブラウザで桁違いに遅い)。その後の音はまた鳴る
#[test]
fn rests_at_exact_zero() {
    let h = [(0.0, 0.3, 60.0, 0.8), (19.0, 19.5, 60.0, 0.8)];
    let x = mono(&play(&h, 20.0, false, MAX_BLOCK));
    assert!(x[18 * 48_000..19 * 48_000].iter().all(|v| *v == 0.0));
    assert!(peak_abs(&x[19 * 48_000..]) > 0.02);
}

/// 部分音のスペクトルの重心 (Hz。振幅の 2 乗で重み付け。基音より下の響板の打撃音は除く)
fn centroid(x: &[f64], midi: f32) -> f64 {
    let p = power(&x[..16384]);
    let (mut a, mut b) = (0.0, 0.0);
    let from = (0.8 * hz(midi) * 16384.0 / SR) as usize;
    for (i, v) in p.iter().enumerate().skip(from) {
        a += v * i as f64 * SR / 16384.0;
        b += v;
    }
    a / b
}

/// パワースペクトル (4 項の Blackman-Harris。長さは 2 の冪)
fn power(x: &[f64]) -> Vec<f64> {
    let n = x.len() as f64;
    let mut re: Vec<f64> = x
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let t = TAU * i as f64 / n;
            v * (0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos()
                - 0.01168 * (3.0 * t).cos())
        })
        .collect();
    let mut im = vec![0.0; x.len()];
    ibgm_sdk::wt::fft(&mut re, &mut im, false);
    (0..x.len() / 2)
        .map(|i| re[i] * re[i] + im[i] * im[i])
        .collect()
}

/// 50 ms ごとの大きさ (dB。頭を 0 に揃える)
fn envelope(x: &[f64]) -> Vec<f64> {
    let e: Vec<f64> = x.as_chunks::<2400>().0.iter().map(|c| db(rms(c))).collect();
    let top = e.iter().copied().fold(f64::MIN, f64::max);
    e.iter().map(|v| v - top).collect()
}

/// 頭から初めて v dB を下回る時刻 (秒)
fn time_to(e: &[f64], v: f64) -> f64 {
    e.iter()
        .position(|x| *x < v)
        .map_or(f64::NAN, |i| i as f64 * 0.05)
}

/// (−2〜−12 dB の間, −25〜−40 dB の間) の減る速さ (dB/s)
fn slopes(x: &[f64]) -> (f64, f64) {
    let e = envelope(x);
    let s = |a: f64, b: f64| (a - b) / (time_to(&e, b) - time_to(&e, a)).max(0.05);
    (s(-2.0, -12.0), s(-25.0, -40.0))
}

/// 既存のプリセットを同じ条件で描く (シンセは譜面からしか鳴らせないので本体の描画を通す)
fn preset(notes: &str, octave: i32, bars: u32) -> Vec<f64> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins");
    let e = ibgm_core::plugins::load(&[dir]);
    assert!(e.is_empty(), "{e:?}");
    let y = format!(
        "title: t\ngenre: pianohouse\nbars: {bars}\ntempo: [{{ at: 1, bpm: 120 }}]\nkey: [{{ at: 1, root: C, scale: major }}]\n\
         clips: {{ n: {{ notes: \"{notes}\" }} }}\ntracks:\n\
         - {{ name: a, inst: {{ type: synth, preset: grand_piano }}, clips: [{{ clip: n, at: 1, octave: {octave} }}] }}\n"
    );
    let s = ibgm_core::draft::Draft::from_yaml(&y)
        .unwrap()
        .lower()
        .unwrap();
    let pcm = ibgm_core::render(&s).unwrap().pcm;
    pcm.as_chunks::<2>()
        .0
        .iter()
        .map(|c| 0.5 * (c[0] + c[1]) as f64)
        .collect()
}

/// 表の音色: 0 = 物理モデル、1 = 既存
const NAMES: [&str; 2] = ["モード", "grand_piano"];

/// C1〜C7 の B (STRINGS と同じ)
const BS: [f64; 7] = [
    6.77e-5, 5.09e-5, 1.039e-4, 3.134e-4, 8.97e-4, 2.73e-3, 7.72e-3,
];

/// 表の音色 w で単音を鳴らす
fn note(w: usize, m: i32, vel: f32, secs: f64) -> Vec<f64> {
    if w == 0 {
        return one(m as f32, vel, secs);
    }
    let bars = (secs / 2.0).ceil() as u32;
    let mut x = preset(
        &format!("1:{}b@{}", bars * 4, (vel * 127.0) as i32),
        (m - 60) / 12,
        bars,
    );
    x.truncate((secs * SR) as usize);
    x
}

#[test]
#[ignore = "比べの表 (docs/physical_piano.md)"]
#[allow(clippy::needless_range_loop)]
fn report_partials() {
    println!("## 部分音のずれ (セント、式 n·f0·√(1+Bn²) から)・基音・当てはめた B");
    for w in 0..2 {
        for (i, b) in BS.iter().enumerate() {
            let m = 24 + 12 * i as i32;
            let x = note(w, m, 0.8, 1.6);
            let x = &x[2400..];
            let f = |n: f64, b: f64| hz(m as f32) * n * ((1.0 + b * n * n) / (1.0 + b)).sqrt();
            let top = level(x, hz(m as f32)).max(1e-9);
            let mut worst = (0.0f64, 0);
            let (mut sxy, mut sxx, mut used) = (0.0, 0.0, 0);
            for n in 1..=40 {
                let want = f(n as f64, *b);
                if want > 8000.0 {
                    break;
                }
                // 既存は整数倍に並ぶので、式の値からのずれの幅を含めて探す
                let near = if w == 1 {
                    hz(m as f32) * n as f64
                } else {
                    want
                };
                let (g, a) = peak(x, near, (600.0 / n as f64).min(35.0));
                if db(a / top) < -60.0 {
                    continue;
                }
                used += 1;
                let c = cents(g, want);
                if c.abs() > worst.0.abs() {
                    worst = (c, n);
                }
                // (f/n f1)² (1+B) = 1 + B n² → 傾き
                let y = (g / (n as f64 * hz(m as f32))).powi(2) - 1.0;
                let q = (n * n) as f64 - 1.0;
                sxy += q * y;
                sxx += q * q;
            }
            let c1 = cents(peak(x, hz(m as f32), 30.0).0, hz(m as f32));
            println!(
                "{:12} C{} 基音 {c1:+.2}  最大のずれ {:+.1} ({} 番目) / {used} 本  B {:.2e} (目標 {b:.2e})",
                NAMES[w],
                i + 1,
                worst.0,
                worst.1,
                sxy / sxx.max(1e-12)
            );
        }
    }
}

#[test]
#[ignore = "比べの表 (docs/physical_piano.md)"]
#[allow(clippy::needless_range_loop)]
fn report() {
    println!("## 減衰: 速さ dB/s (−2〜−12 dB / −25〜−40 dB)、−20 dB・−60 dB までの秒");
    for w in 0..2 {
        for i in 0..7 {
            let x = note(w, 24 + 12 * i, 0.8, 30.0);
            let (a, b) = slopes(&x);
            let e = envelope(&x);
            println!(
                "{:12} C{} {a:6.1} {b:6.1}  T20 {:.2} T60 {:.2}",
                NAMES[w],
                i + 1,
                time_to(&e, -20.0),
                time_to(&e, -60.0)
            );
        }
    }
    println!("## 強弱: 重心 Hz と RMS dB (ベロシティ 0.3 / 0.6 / 1.0)、ピーク (1.0)");
    for w in 0..2 {
        for i in [0, 1, 3, 5, 6] {
            let x = [0.3, 0.6, 1.0].map(|v| note(w, 24 + 12 * i, v, 0.5));
            println!(
                "{:12} C{} 重心 {:5.0} {:5.0} {:5.0}  RMS {:6.1} {:6.1} {:6.1}  ピーク {:.3}",
                NAMES[w],
                i + 1,
                centroid(&x[0], (24 + 12 * i) as f32),
                centroid(&x[1], (24 + 12 * i) as f32),
                centroid(&x[2], (24 + 12 * i) as f32),
                db(rms(&x[0])),
                db(rms(&x[1])),
                db(rms(&x[2])),
                peak_abs(&x[2])
            );
        }
    }
    println!("## 部分音でない成分 (dB。部分音の ±1 % と ±25 Hz の外、100 ms の後、1.5 kHz より上)");
    for w in 0..2 {
        for i in [4, 5, 6] {
            let m = 24 + 12 * i as i32;
            let x = note(w, m, 1.0, 1.0);
            let p = power(&x[4800..4800 + 32768]);
            let b = if w == 1 { 0.0 } else { BS[i] };
            let (mut off, mut all) = (0.0, 0.0);
            for (k, v) in p.iter().enumerate() {
                let f = k as f64 * SR / 32768.0;
                if f < 1500.0f64.min(hz(m as f32) * 0.8) {
                    continue;
                }
                all += v;
                let on = (1..80).any(|n| {
                    let n = n as f64;
                    let g = hz(m as f32) * n * ((1.0 + b * n * n) / (1.0 + b)).sqrt();
                    (f - g).abs() < 25.0 + 0.01 * g
                });
                if !on {
                    off += v;
                }
            }
            println!(
                "{:12} C{} {:.1}",
                NAMES[w],
                i + 1,
                10.0 * (off / all).log10()
            );
        }
    }
    println!("## 和音 C3 E3 G3 C4 (0.8) を 0.5 秒で離す: ピーク、離した 0.5 秒後 / 離す直前 dB");
    for pedal in [false, true] {
        let h = [48.0, 52.0, 55.0, 60.0].map(|m| (0.0, 0.5, m, 0.8));
        let x = mono(&play(&h, 2.0, pedal, MAX_BLOCK));
        println!(
            "モード ペダル {pedal}: ピーク {:.3}  {:.1}",
            peak_abs(&x),
            db(rms(&x[48000..52800]) / rms(&x[19200..24000]))
        );
    }
    for m in [36.0, 48.0, 60.0, 72.0, 84.0] {
        let [a, b] = [false, true].map(|p| mono(&play(&[(0.0, 9.0, m, 0.8)], 4.0, p, MAX_BLOCK)));
        let d = |t: usize| db(rms(&b[t * 48..(t + 500) * 48]) / rms(&a[t * 48..(t + 500) * 48]));
        println!(
            "{m} を押さえたままペダル: 0 / 0.5 / 1.5 / 3 秒から 0.5 秒 {:+.1} {:+.1} {:+.1} {:+.1} dB",
            d(0),
            d(500),
            d(1500),
            d(3000)
        );
    }
    let x = preset("[1 3 5 8]:4@102 .:4 .:2", -1, 1);
    println!(
        "{:12} ピーク {:.3}  {:.1}",
        NAMES[1],
        peak_abs(&x),
        db(rms(&x[48000..52800]) / rms(&x[19200..24000]))
    );
    println!("## 部分音の強さ (dB、いちばん強いもの = 0。C1 / C4 の 1〜16 番目、0.8、頭の 0.3 秒)");
    for w in 0..2 {
        for i in [0usize, 1, 3] {
            let m = 24 + 12 * i as i32;
            let x = note(w, m, 0.8, 0.4);
            let v: Vec<f64> = (1..=16)
                .map(|n| {
                    let (n, b) = (n as f64, if w == 1 { 0.0 } else { BS[i] });
                    let f = hz(m as f32) * n * ((1.0 + b * n * n) / (1.0 + b)).sqrt();
                    db(peak(&x[2400..], f, 15.0).1)
                })
                .collect();
            let top = v.iter().copied().fold(f64::MIN, f64::max);
            let v: Vec<String> = v.iter().map(|x| format!("{:.0}", x - top)).collect();
            println!("{:12} C{} {}", NAMES[w], i + 1, v.join(" "));
        }
    }
    println!("## 音ごとの大きさのばらつき (C2〜C6 の 49 音、0.7、0.5 秒の RMS)");
    for w in 0..2 {
        let v: Vec<f64> = (36..=84)
            .map(|m| match w {
                0 => db(rms(&one(m as f32, 0.7, 0.5))),
                _ => {
                    let n = format!("1{}:1@89", "#".repeat(m % 12));
                    db(rms(&preset(&n, (m / 12) as i32 - 5, 1)[..24000]))
                }
            })
            .collect();
        let step = v
            .windows(2)
            .map(|a| (a[1] - a[0]).abs())
            .fold(0.0, f64::max);
        let (lo, hi) = v
            .iter()
            .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(*x), a.1.max(*x)));
        println!(
            "{:12} {lo:.1}〜{hi:.1} dB (幅 {:.1})、隣の鍵との差の最大 {step:.1} dB",
            NAMES[w],
            hi - lo
        );
        println!("{v:.1?}");
    }
    println!("## 重心 Hz (0.3 / 0.6 / 1.0) を C2 から 1 鍵ずつ");
    for m in 36..=108 {
        let c = [0.3, 0.6, 1.0].map(|v| centroid(&one(m as f32, v, 0.5), m as f32));
        println!(
            "{m} {c:.0?} {}",
            if c[0] < c[1] && c[1] < c[2] {
                ""
            } else {
                "<-- 逆転"
            }
        );
    }
}

/// `bright` 0 と 1 の、音域別の明るさと大きさ、弾いてすぐ離した和音の余韻 (ペダル無し・あり)
#[test]
#[ignore = "比べの表 (docs/physical_piano.md)"]
fn report_bright() {
    let run = |bright: f32, pedal: f32, hits: &[Hit], secs: f64| {
        let mut p = ParamMap::defaults(Kind.params());
        p.0[0].1 = Value::Num(pedal);
        p.0[3].1 = Value::Num(bright);
        mono(&play_with(p, hits, secs, MAX_BLOCK))
    };
    let share = |x: &[f64], lo: f64, hi: f64| {
        let p = power(&x[..16384]);
        let k = |f: f64| (f * 16384.0 / SR) as usize;
        let v: f64 = p[k(lo)..k(hi)].iter().sum();
        10.0 * (v / p.iter().sum::<f64>().max(1e-20)).log10()
    };
    println!(
        "## 音域別 (0.8、頭の 0.34 秒): 2〜8 kHz・8 kHz より上の割合 (dB)、重心 Hz (0.4 / 0.8)、大きさ (dB)"
    );
    for bright in [0.0, 1.0] {
        for m in [36.0, 48.0, 60.0, 72.0, 84.0, 96.0] {
            let [soft, x] = [0.4, 0.8].map(|v| run(bright, 0.0, &[(0.0, 9.0, m, v)], 0.5));
            println!(
                "bright {bright} C{}: {:.1} {:.1}  {:.0} {:.0}  {:.1}",
                m / 12.0 - 1.0,
                share(&x, 2000.0, 8000.0),
                share(&x, 8000.0, 24000.0),
                centroid(&soft, m),
                centroid(&x, m),
                db(rms(&x))
            );
        }
    }
    println!("## 0.4 秒で離した和音: 0 / 0.6 / 1.5 / 3 秒からの (大きさ dB, 2〜8 kHz の割合 dB)");
    for c in [[48.0, 52.0, 55.0, 60.0], [72.0, 76.0, 79.0, 84.0]] {
        for (pedal, bright) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)] {
            let x = run(bright, pedal, &c.map(|m| (0.0, 0.4, m, 0.7)), 4.0);
            let v = [0.0, 0.6, 1.5, 3.0].map(|t| {
                let x = &x[(t * SR) as usize..];
                (db(rms(&x[..16384])), share(x, 2000.0, 8000.0))
            });
            println!(
                "MIDI {} から、ペダル {pedal}、bright {bright}: {v:.1?}",
                c[0]
            );
        }
    }
}

/// `bright`: どの音域でも 2 kHz より上が増え、C2〜C7 の大きさは ±3 dB 以内。強いほど明るいのは変わらない
#[test]
fn bright_opens_highs() {
    let high = |x: &[f64]| {
        let p = power(&x[..16384]);
        p[683..].iter().sum::<f64>() / p.iter().sum::<f64>()
    };
    for m in [36.0, 48.0, 60.0, 72.0, 84.0] {
        let run = |bright: f32, vel: f32| {
            let mut p = ParamMap::defaults(Kind.params());
            p.0[3].1 = Value::Num(bright);
            mono(&play_with(p, &[(0.0, 9.0, m, vel)], 0.5, MAX_BLOCK))
        };
        let (a, b) = (run(0.0, 0.8), run(1.0, 0.8));
        let up = 10.0 * (high(&b) / high(&a)).log10();
        assert!((3.0..9.0).contains(&up), "{m}: 高域 {up:+.1} dB");
        let d = db(rms(&b) / rms(&a));
        assert!(d.abs() < 3.0, "{m}: 大きさ {d:+.1} dB");
        assert!(centroid(&run(1.0, 0.3), m) < centroid(&b, m), "{m}");
    }
}
