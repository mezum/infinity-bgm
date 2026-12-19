//! 計測の検査 (docs/osc_plugin.md 7.1 の段 4 の「実装の記録」に数を写す): 折り返し・既存の saw との比べ・表ごとの直流とピーク・
//! 位置のオートメーションのクリック・表ごとの狙いの特徴。`--nocapture` で数を出す。

use super::*;
use ibgm_dsp::os::Down4;
use ibgm_sdk::wt::{OVERSAMPLE, fft};
use ibgm_sdk::{BlockEvent, MAX_BLOCK, NodeIo, NodeKind, OscIn, ParamMap, Value};

const SR: f32 = 48_000.0;
/// 解析の長さと、頭の捨てる長さ
const N: usize = 16384;
const SKIP: usize = 4096;

fn hz(midi: f32) -> f32 {
    440.0 * ((midi - 69.0) / 12.0).exp2()
}

/// 表 `table` を f0 Hz で 1 声・ユニゾン 1 として描き、Down4 で 48 kHz に落とした左の音。
/// `pos(s)` は出力のサンプル s の `mod1` (位置。パラメータは 0)、`set` は (s, 位置のパラメータ) のオートメーション
fn render(
    table: &str,
    f0: f32,
    len: usize,
    pos: &dyn Fn(usize) -> f32,
    set: &[(usize, f32)],
) -> Vec<f32> {
    let mut p = ParamMap::defaults(WAVETABLE.params());
    p.0[0].1 = Value::Text(table.into());
    let mut node = WAVETABLE.create(&p, SR, 1).unwrap();
    let inc = f0 / (SR * OVERSAMPLE as f32);
    let mut down = Down4::default();
    let mut y = vec![0.0; len];
    let mut s0 = 0;
    while s0 < len {
        let n = MAX_BLOCK.min(len - s0);
        let consts = [1.0, inc, inc, 0.0, 1.0, 1.0];
        let ins_v: Vec<Vec<f32>> = consts
            .iter()
            .map(|c| vec![*c; n])
            .chain([(0..n).map(|i| pos(s0 + i)).collect()])
            .collect();
        let ins: Vec<&[f32]> = ins_v.iter().map(|v| &v[..]).collect();
        let mut outs_v = vec![vec![0.0; n]; 8];
        let mut outs: Vec<&mut [f32]> = outs_v.iter_mut().map(|v| &mut v[..]).collect();
        let notes: Vec<(u32, BlockEvent)> = if s0 == 0 {
            vec![(
                0,
                BlockEvent::NoteOn {
                    id: 7,
                    midi: None,
                    vel: 1.0,
                    legato: false,
                    len: 0,
                },
            )]
        } else {
            vec![]
        };
        let ev: Vec<(u32, BlockEvent)> = set
            .iter()
            .filter(|(s, _)| (s0..s0 + n).contains(s))
            .map(|(s, v)| ((s - s0) as u32, BlockEvent::Set(1, *v)))
            .collect();
        let mut ev_out = vec![vec![]; 1];
        let mut io = NodeIo {
            n,
            ins: &ins,
            outs: &mut outs,
            ev_in: &[&notes[..]],
            ev_out: &mut ev_out,
        };
        node.run(&mut io, &ev);
        for i in 0..n {
            y[s0 + i] = down.push([0, 2, 4, 6].map(|c| outs_v[c][i]));
        }
        s0 += n;
    }
    y
}

/// 既存の 4 倍の saw (PolyBLEP) を同じ道で
fn saw_ref(f0: f32, len: usize) -> Vec<f32> {
    let kind = ibgm_osc::KINDS.iter().find(|k| k.name() == "saw").unwrap();
    let mut o = kind.create(SR * 4.0);
    o.start(&[0.0], 0);
    let inc = f0 / (SR * 4.0);
    let mut down = Down4::default();
    let (mut l, mut r) = (vec![0.0; 4 * len], vec![0.0; 4 * len]);
    let v = vec![inc; 4 * len];
    let z = vec![0.0; 4 * len];
    let m = OscIn {
        unison: 1,
        inc: &v,
        base: &v,
        duty: &z,
        stepped: false,
        fm: &z,
        gain: &[[1.0, 1.0]],
        params: &[],
    };
    o.render(&mut l, &mut r, &m);
    (0..len)
        .map(|s| down.push([l[4 * s], l[4 * s + 1], l[4 * s + 2], l[4 * s + 3]]))
        .collect()
}

/// Blackman-Harris 窓の振幅スペクトル (ビンの幅 SR / N)
fn spectrum(y: &[f32]) -> Vec<f64> {
    let (mut re, mut im) = (vec![0.0; N], vec![0.0; N]);
    for (i, r) in re.iter_mut().enumerate() {
        let a = std::f64::consts::TAU * i as f64 / N as f64;
        let w = 0.35875 - 0.48829 * a.cos() + 0.14128 * (2.0 * a).cos() - 0.01168 * (3.0 * a).cos();
        *r = y[SKIP + i] as f64 * w;
    }
    fft(&mut re, &mut im, false);
    (0..N / 2).map(|k| re[k].hypot(im[k])).collect()
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-30).log10()
}

/// k 本目の倍音の振幅 (近くのビンの最大)
fn harm(sp: &[f64], f0: f32, k: usize) -> f64 {
    let c = (k as f32 * f0 / SR * N as f32).round() as usize;
    sp[c.saturating_sub(4)..(c + 5).min(sp.len())]
        .iter()
        .cloned()
        .fold(0.0, f64::max)
}

/// 倍音から `guard` Hz より離れた 20 kHz 以下のビンの最大 (基音比 dB)
fn alias(sp: &[f64], f0: f32, guard: f32) -> f64 {
    let df = SR / N as f32;
    let fund = harm(sp, f0, 1);
    let mut m: f64 = 0.0;
    for (k, x) in sp.iter().enumerate().take((20_000.0 / df) as usize).skip(2) {
        let f = k as f32 * df;
        let near = (f / f0).round() * f0;
        if (f - near).abs() > guard && f > guard {
            m = m.max(*x);
        }
    }
    db(m / fund)
}

/// 折り返し: 高い音 (C6〜C8) で、basic の saw の位置と既存の 4 倍の saw、位置を 8 Hz で 0〜1 を往復させたとき (6 つの表)
#[test]
fn aliasing() {
    let saw_pos = 2.0 / 3.0;
    for midi in [84.0, 96.0, 103.0, 108.0] {
        let f = hz(midi);
        let a = alias(
            &spectrum(&render("basic", f, SKIP + N, &|_| saw_pos, &[])),
            f,
            30.0,
        );
        let b = alias(&spectrum(&saw_ref(f, SKIP + N)), f, 30.0);
        eprintln!(
            "折り返し midi {midi} ({f:.0} Hz): 表 basic の saw {a:.1} dB / 既存の 4 倍の saw {b:.1} dB"
        );
        assert!(a < -78.0 && a < b + 3.0, "{midi}: {a} {b}");
    }
    // 位置を速く動かす (8 Hz のサインで 0〜1 を往復)。変調の側帯と折り返しを分けるため、同じ表を同じ段の選び方で
    // 16 倍のレートで読んで落としたもの (4 倍で読む分の折り返しが無い) を基準にし、差のスペクトルを測る
    for (i, (name, _)) in WAVETABLE_TABLES.iter().enumerate() {
        let t = WAVETABLE.table(i);
        let mut worst: f64 = -300.0;
        for midi in [96.0, 103.0] {
            let f = hz(midi);
            let a = direct(&t, f, 4);
            let b = direct(&t, f, 16);
            let fund = harm(&spectrum(&a), f, 1);
            let d: Vec<f32> = a.iter().zip(&b[8..]).map(|(x, y)| x - y).collect();
            let e = spectrum(&d);
            let m = e[..(20_000.0 / SR * N as f32) as usize]
                .iter()
                .cloned()
                .fold(0.0, f64::max);
            worst = worst.max(db(m / fund));
        }
        eprintln!(
            "折り返し (位置を 8 Hz で往復、C7・G7。16 倍で読んだものとの差): {name} {worst:.1} dB"
        );
        assert!(worst < -78.0, "{name}: {worst}");
    }
}

/// 表 t を f0 Hz・位置 0.5 − 0.5 cos(2π 8 t) で、`over` 倍のレートで読み、Down4 を重ねて 48 kHz にした音 (段の選び方は 4 倍のときの増分)
fn direct(t: &Table, f0: f32, over: usize) -> Vec<f32> {
    let len = SKIP + N + 16;
    let inc4 = f0 / (SR * 4.0);
    // 位相は f64 で (f32 で足し続けると 4 倍と 16 倍で丸めがずれる)
    let inc = f0 as f64 / (SR as f64 * over as f64);
    let mut ph = 0.0f64;
    let mut d16 = Down4::default();
    let mut d4 = Down4::default();
    let mut q = [0.0; 4];
    let mut z = [0.0; 4];
    let mut y = vec![];
    for n in 0..len * over {
        let sec = n as f64 / (SR as f64 * over as f64);
        let pos = (0.5 - 0.5 * (std::f64::consts::TAU * 8.0 * sec).cos()) as f32;
        let x = t.read(pos, ph as f32, inc4);
        ph += inc;
        if ph >= 1.0 {
            ph -= 1.0;
        }
        if over == 16 {
            q[n % 4] = x;
            if n % 4 == 3 {
                z[(n / 4) % 4] = d16.push(q);
            }
        } else {
            z[n % 4] = x;
        }
        if (n + 1) % over == 0 {
            y.push(d4.push(z));
        }
    }
    y
}

const WAVETABLE_TABLES: [(&str, ()); 6] = [
    ("basic", ()),
    ("pwm", ()),
    ("growl", ()),
    ("vowel", ()),
    ("sync", ()),
    ("clip", ()),
];

/// basic の saw の位置 (2/3) は、既存の saw と倍音の並び (基音比) が近い (C2・C4、18 kHz 以下の倍音)
#[test]
fn basic_saw_matches_existing() {
    for midi in [36.0, 60.0] {
        let f = hz(midi);
        let a = spectrum(&render("basic", f, SKIP + N, &|_| 2.0 / 3.0, &[]));
        let b = spectrum(&saw_ref(f, SKIP + N));
        let (fa, fb) = (harm(&a, f, 1), harm(&b, f, 1));
        let mut worst: f64 = 0.0;
        for k in 1..=(18_000.0 / f) as usize {
            worst = worst.max((db(harm(&a, f, k) / fa) - db(harm(&b, f, k) / fb)).abs());
        }
        eprintln!(
            "basic の saw と既存の saw の倍音の差 (midi {midi}): 最大 {worst:.2} dB、基音の音量の差 {:.2} dB",
            db(fa / fb)
        );
        assert!(worst < 0.5, "{midi}: {worst}");
    }
}

/// 表ごと: 位置 0・0.5・1 で直流が無い・ピークが揃う・位置のオートメーション (0 → 1 → 0 の段) でクリックが出ない
#[test]
fn per_table_dc_peak_click() {
    // 周期がちょうど 256 サンプル (解析の長さに 64 周期)
    let f = SR / 256.0;
    let len = SKIP + N;
    for (name, _) in WAVETABLE_TABLES {
        let mut peaks = vec![];
        let mut steady: f32 = 0.0;
        for pos in [0.0, 0.5, 1.0] {
            let y = &render(name, f, len, &|_| pos, &[])[SKIP..];
            let dc = y.iter().sum::<f32>() / y.len() as f32;
            let peak = y.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(dc.abs() < 1e-3 * peak, "{name} {pos}: 直流 {dc}");
            peaks.push(peak);
            steady = steady.max(d2(y));
        }
        let spread = 20.0
            * (peaks.iter().cloned().fold(0.0, f32::max)
                / peaks.iter().cloned().fold(9.0, f32::min))
            .log10();
        // オートメーション: 位置のパラメータを 1 拍ごとに 0 と 1 で切り替える (制御ブロックの頭の段)
        let set: Vec<(usize, f32)> = (1..8).map(|i| (SKIP + i * 2048, (i % 2) as f32)).collect();
        let y = &render(name, f, len, &|_| 0.0, &set)[SKIP..];
        let jump = d2(y);
        eprintln!(
            "{name}: ピーク (位置 0・0.5・1) {:.3}・{:.3}・{:.3} (差 {spread:.2} dB)、二階差分の最大 定常 {steady:.4} / 位置を跳ばしたとき {jump:.4}",
            peaks[0], peaks[1], peaks[2]
        );
        assert!(spread < 3.0, "{name}: ピークの差 {spread}");
        assert!(jump < 1.2 * steady, "{name}: クリック {jump} {steady}");
    }
}

/// 二階差分の絶対値の最大 (段差・角の大きさの目安)
fn d2(y: &[f32]) -> f32 {
    y.windows(3)
        .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
        .fold(0.0, f32::max)
}

/// 表ごとの狙いの特徴を数で: growl の明るさ、vowel のフォルマント、sync の倍音の山、clip の飽和、pwm の幅
#[test]
fn table_character() {
    let f = VOWEL_F0;
    let len = SKIP + N;
    let harms = |name: &str, pos: f32| -> Vec<f64> {
        let sp = spectrum(&render(name, f, len, &|_| pos, &[]));
        (1..=(20_000.0 / f) as usize)
            .map(|k| harm(&sp, f, k))
            .collect()
    };
    // 倍音の重心 (倍音の番号)
    let centroid = |h: &[f64]| -> f64 {
        let e: f64 = h.iter().map(|x| x * x).sum();
        h.iter()
            .enumerate()
            .map(|(i, x)| (i + 1) as f64 * x * x)
            .sum::<f64>()
            / e
    };
    let c: Vec<f64> = [0.0, 0.25, 0.5, 0.75, 1.0]
        .iter()
        .map(|p| centroid(&harms("growl", *p)))
        .collect();
    eprintln!("growl: 倍音の重心 (位置 0・0.25・0.5・0.75・1) {:.1?}", c);
    assert!(c.windows(2).all(|w| w[1] > w[0]), "{c:?}");
    // vowel: 1000 Hz 以下と 1300〜2600 Hz で、倍音の振幅 × k (鋸歯の傾きを戻した包絡) が最大の倍音の高さ
    let peak_in = |h: &[f64], lo: f32, hi: f32| -> f32 {
        let (mut best, mut at) = (0.0, 0.0);
        for (i, x) in h.iter().enumerate() {
            let fk = (i + 1) as f32 * f;
            let e = x * (i + 1) as f64;
            if (lo..=hi).contains(&fk) && e > best {
                (best, at) = (e, fk);
            }
        }
        at
    };
    for (pos, v) in [(0.0, 0), (0.25, 1), (0.5, 2), (0.75, 3), (1.0, 4)] {
        let h = harms("vowel", pos);
        let t2 = VOWELS[v][1][0];
        let (f1, f2) = (
            peak_in(&h, 150.0, 1000.0),
            peak_in(&h, t2 - 300.0, t2 + 300.0),
        );
        eprintln!(
            "vowel 位置 {pos} ({}): F1 {f1} Hz (表 {})、F2 {f2} Hz (表 {t2})",
            ["A", "E", "I", "O", "U"][v],
            VOWELS[v][0][0]
        );
        assert!((f1 - VOWELS[v][0][0]).abs() <= f, "{pos}: {f1}");
        if v <= 2 {
            assert!((f2 - VOWELS[v][1][0]).abs() <= f, "{pos}: F2 {f2}");
        }
    }
    // sync: 比 r = 1 + 7 × 位置 の近くの倍音が山
    for pos in [0.0, 1.0 / 7.0, 0.5, 5.0 / 7.0, 1.0] {
        let h = harms("sync", pos);
        let k = h
            .iter()
            .enumerate()
            .fold((0, 0.0), |m, (i, x)| if *x > m.1 { (i + 1, *x) } else { m })
            .0;
        let r = 1.0 + 7.0 * pos;
        eprintln!(
            "sync 位置 {pos:.3} (比 {r:.2}): いちばん大きい倍音 {k}、重心 {:.1}",
            centroid(&h)
        );
        assert!((k as f32 - r).abs() < 1.0, "{pos}: {k}");
    }
    // clip: 位置を上げると波高率 (ピーク / RMS) が下がり (潰れて四角に近づく)、3 本目の倍音が増える
    let mut prev = (f32::MAX, -300.0);
    for pos in [0.0, 0.5, 1.0] {
        let y = &render("clip", f, len, &|_| pos, &[])[SKIP..];
        let rms = (y.iter().map(|x| x * x).sum::<f32>() / y.len() as f32).sqrt();
        let crest = y.iter().fold(0.0f32, |m, x| m.max(x.abs())) / rms;
        let h = harms("clip", pos);
        let h3 = db(h[2] / h[0]);
        eprintln!("clip 位置 {pos}: 波高率 {crest:.2}、3 本目 {h3:.1} dB (基音比)");
        assert!(crest < prev.0 && h3 > prev.1, "{pos}");
        prev = (crest, h3);
    }
    // pwm: 幅 5 % (位置 1) は 20 本目が谷、50 % (位置 0) は偶数の倍音が無い
    let (h0, h1) = (harms("pwm", 0.0), harms("pwm", 1.0));
    eprintln!(
        "pwm: 位置 0 の 2 本目 {:.1} dB、位置 1 の 20 本目 {:.1} dB・19 本目 {:.1} dB (基音比)",
        db(h0[1] / h0[0]),
        db(h1[19] / h1[0]),
        db(h1[18] / h1[0])
    );
    assert!(db(h0[1] / h0[0]) < -60.0 && db(h1[19] / h1[0]) < db(h1[18] / h1[0]) - 20.0);
}
