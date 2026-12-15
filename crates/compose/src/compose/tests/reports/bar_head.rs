//! 小節の頭の音の輪郭 (docs/bar_head_contour.md): 主題 (最初のドロップ・サビ・主題 A) の主旋律 `lead` の頭 8 小節で、
//! 各小節の頭に最も近い音 (拍 1 で鳴っている音。前の小節からのタイ・食いで伸びている音は区別する。無ければその小節で
//! 最初に鳴る音) の高さを小節順に並べ、隣どうしの差 (半音・スケールの段数・向き) と和音に対する度数の列が、同じジャンルの
//! 曲どうし・別のジャンルの曲どうしでどれだけ同じになるか (一致率・最頻の型・種類・エントロピー) を数える。各小節の最高音・
//! 2 小節ごとの最後の音・和音の根音の動きも同じ形で数え、同じ音域で一様に選んだ乱数 (と、和音の音から一様に選んだ乱数) の
//! 一致率を基準として並べる。譜面の作曲だけ (描画しない)。
//! `IBGM_TEST_JOBS=4 cargo test --release -p ibgm-compose bar_head_contour_report -- --ignored --nocapture`
//! (曲数は `BAR_HEAD_SEEDS`、既定 40)

use crate::compose::*;
use crate::score::Scale;
use std::collections::BTreeMap;

/// 最初の 14 ジャンル (synthwave〜jcore) の数。これより後 (electro-house 以降) が新しいジャンル
const EARLY: usize = 14;
/// 乱数の基準の繰り返しの数
const REPS: u64 = 20;

/// 1 小節の頭の音
#[derive(Clone, Copy)]
pub(crate) struct Head {
    /// 鳴っている音 (MIDI)。無ければ None
    midi: Option<i32>,
    /// 'O' 拍 1 で発音 / 'T' 前から伸びている (タイ・食い) / 'L' 拍 1 には無く小節の途中で最初に鳴る / '-' 音が無い
    kind: char,
}

/// 小節ごとの文脈 (小節頭の時点のキーと和音)
#[derive(Clone)]
pub(crate) struct BarCx {
    key_root: i32,
    scale: Scale,
    /// 和音の根音 (主音からの半音 0〜11) と構成音 (根音からの半音)
    root: i32,
    tones: Vec<i32>,
}

/// 1 つの主題 (8 小節) から取った値
#[derive(Clone)]
pub(crate) struct Theme {
    sec: String,
    at: u32,
    heads: Vec<Head>,
    /// 各小節の最高音 (発音した音)
    tops: Vec<Option<i32>>,
    /// 2 小節ごとの最後に発音した音
    ends: Vec<Option<i32>>,
    /// 頂点 (8 小節の最高音) が最初に出る小節 (0 始まり)
    peak_bar: Option<usize>,
    cx: Vec<BarCx>,
    /// 2 小節ごとの最後の音の時点の文脈
    end_cx: Vec<BarCx>,
}

fn deg(midi: i32, c: &BarCx) -> i32 {
    let r = midi - c.key_root;
    // 半音で一致する段。無ければ (スケールの外) その下の段
    (-40..60)
        .rev()
        .find(|&s| c.scale.semis(s) <= r)
        .unwrap_or(0)
}

fn chord_label(midi: i32, c: &BarCx) -> &'static str {
    let rel = (midi - c.key_root - c.root).rem_euclid(12);
    if let Some(i) = c.tones.iter().position(|&t| t.rem_euclid(12) == rel) {
        return ["R", "3", "5", "7", "9", "11"][i.min(5)];
    }
    match rel {
        2 => "9",
        5 => "11",
        9 => "13",
        10 | 11 => "7",
        _ => "他",
    }
}

fn theme_of(
    s: &crate::score::Score,
    ev: &[stats::Ev],
    pick: &dyn Fn(&str) -> bool,
) -> Option<Theme> {
    let mut bs = vec![];
    let (mut b, mut mi) = (0.0, 0);
    for bar in 1..=s.bars + 1 {
        if mi + 1 < s.meter.len() && s.meter[mi + 1].at == bar {
            mi += 1;
        }
        bs.push(b);
        b += s.meter[mi].sig.beats();
    }
    // 主旋律が鳴っている最初のセクション (チップチューンの 1 回目の主題 A は lead 以外で鳴ることがある)
    let sec = s.sections.iter().find(|x| {
        pick(&x.name) && {
            let (a, b) = (bs[x.at as usize - 1], bs[(x.at + x.bars) as usize - 1]);
            ev.iter().any(|e| e.beat >= a && e.beat < b)
        }
    })?;
    let seq = stats::chord_seq(s);
    let key_at = |bar: u32| {
        let k = s
            .key
            .iter()
            .rev()
            .find(|k| k.at.bar <= bar)
            .unwrap_or(&s.key[0]);
        (k.root.midi, k.scale)
    };
    let cx_at = |t: f64| -> BarCx {
        let bar = bs.partition_point(|&x| x <= t + 1e-9).max(1) as u32;
        let (key_root, scale) = key_at(bar);
        let in_bar: Vec<_> = seq.iter().filter(|c| c.0 == bar).collect();
        let c = if in_bar.is_empty() {
            seq.iter().rev().find(|c| c.0 < bar)
        } else {
            let len = bs[bar as usize] - bs[bar as usize - 1];
            let k = (((t - bs[bar as usize - 1]) / len * in_bar.len() as f64 + 1e-9) as usize)
                .min(in_bar.len() - 1);
            Some(in_bar[k])
        };
        BarCx {
            key_root,
            scale,
            root: c.map_or(0, |c| c.1),
            tones: c.map_or(vec![0, 4, 7], |c| c.2.clone()),
        }
    };
    let bars = 8.min(sec.bars);
    let mut t = Theme {
        sec: sec.name.clone(),
        at: sec.at,
        heads: vec![],
        tops: vec![],
        ends: vec![],
        peak_bar: None,
        cx: vec![],
        end_cx: vec![],
    };
    for k in 0..bars {
        let bar = sec.at + k;
        let (t0, t1) = (bs[bar as usize - 1], bs[bar as usize]);
        let held = ev
            .iter()
            .filter(|e| e.beat <= t0 + 1e-6 && e.beat + e.dur > t0 + 1e-6)
            .max_by(|a, b| a.beat.total_cmp(&b.beat));
        let head = match held {
            Some(e) if (e.beat - t0).abs() < 1e-6 => Head {
                midi: Some(e.midi),
                kind: 'O',
            },
            Some(e) => Head {
                midi: Some(e.midi),
                kind: 'T',
            },
            None => match ev.iter().find(|e| e.beat > t0 && e.beat < t1 - 1e-9) {
                Some(e) => Head {
                    midi: Some(e.midi),
                    kind: 'L',
                },
                None => Head {
                    midi: None,
                    kind: '-',
                },
            },
        };
        t.heads.push(head);
        t.cx.push(cx_at(t0));
        let on: Vec<&stats::Ev> = ev
            .iter()
            .filter(|e| e.beat >= t0 - 1e-9 && e.beat < t1 - 1e-9)
            .collect();
        t.tops.push(on.iter().map(|e| e.midi).max());
        if k % 2 == 1 {
            let p0 = bs[bar as usize - 2];
            let last = ev
                .iter()
                .rfind(|e| e.beat >= p0 - 1e-9 && e.beat < t1 - 1e-9);
            t.ends.push(last.map(|e| e.midi));
            t.end_cx.push(cx_at(last.map_or(t0, |e| e.beat)));
        }
    }
    let top = t.tops.iter().flatten().max().copied();
    t.peak_bar = top.and_then(|m| t.tops.iter().position(|x| *x == Some(m)));
    Some(t)
}

/// 曲の主題 (1 つ目) と 2 つ目の主題 (ユーロビートのシンセリフ (`riff` のトラック)・チップチューンの主題 B)
fn themes(g: Genre, seed: u64) -> (Option<Theme>, Option<Theme>) {
    let s = generate(g, seed, &Options::default());
    let ev = stats::expand(&s, "lead");
    let first = theme_of(&s, &ev, &|n| {
        n.starts_with("drop") || n.starts_with("sabi") || n.starts_with("theme A")
    });
    // ユーロビートのシンセリフは `riff` のトラックで鳴る
    let pick2 = |n: &str| n.starts_with("synth riff") || n.starts_with("theme B");
    let second =
        theme_of(&s, &ev, &pick2).or_else(|| theme_of(&s, &stats::expand(&s, "riff"), &pick2));
    (first, second)
}

fn diffs(v: &[Option<i32>]) -> Vec<Option<i32>> {
    v.windows(2).map(|w| Some(w[1]? - w[0]?)).collect()
}

fn fmt_num(v: &[Option<i32>]) -> String {
    v.iter()
        .map(|d| d.map_or("?".into(), |d| format!("{d:+}")))
        .collect::<Vec<_>>()
        .join(",")
}

fn fmt_sign(v: &[Option<i32>]) -> String {
    v.iter()
        .map(|d| match d.map(|d| d.signum()) {
            Some(1) => '+',
            Some(-1) => '-',
            Some(_) => '=',
            None => '?',
        })
        .collect()
}

/// 主題の次元 → 値 (一致を数える型)
fn dims(t: &Theme) -> BTreeMap<&'static str, String> {
    let mut m = BTreeMap::new();
    let hm: Vec<Option<i32>> = t.heads.iter().map(|h| h.midi).collect();
    let hd: Vec<Option<i32>> = hm
        .iter()
        .zip(&t.cx)
        .map(|(x, c)| x.map(|x| deg(x, c)))
        .collect();
    let td: Vec<Option<i32>> = t
        .tops
        .iter()
        .zip(&t.cx)
        .map(|(x, c)| x.map(|x| deg(x, c)))
        .collect();
    let ed: Vec<Option<i32>> = t
        .ends
        .iter()
        .zip(&t.end_cx)
        .map(|(x, c)| x.map(|x| deg(x, c)))
        .collect();
    let n4 = hm.len().min(4);
    m.insert("a 頭 半音 8", fmt_num(&diffs(&hm)));
    m.insert("b 頭 段 8", fmt_num(&diffs(&hd)));
    m.insert("c 頭 向き 8", fmt_sign(&diffs(&hd)));
    m.insert("a 頭 半音 4", fmt_num(&diffs(&hm[..n4])));
    m.insert("b 頭 段 4", fmt_num(&diffs(&hd[..n4])));
    m.insert("c 頭 向き 4", fmt_sign(&diffs(&hd[..n4])));
    let lab: Vec<&str> = hm
        .iter()
        .zip(&t.cx)
        .map(|(x, c)| x.map_or("?", |x| chord_label(x, c)))
        .collect();
    m.insert("d 頭 和音の度数 8", lab.join(" "));
    m.insert("d 頭 和音の度数 4", lab[..n4].join(" "));
    m.insert(
        "e 頭 主音からの段 8",
        hd.iter()
            .map(|d| d.map_or("?".into(), |d| (d.rem_euclid(7) + 1).to_string()))
            .collect::<Vec<_>>()
            .join(""),
    );
    m.insert(
        "f 頭 鳴り方 8",
        t.heads.iter().map(|h| h.kind).collect::<String>(),
    );
    m.insert("g 最高音 段 8", fmt_num(&diffs(&td)));
    m.insert("g 最高音 向き 8", fmt_sign(&diffs(&td)));
    m.insert("h 2 小節末 段", fmt_num(&diffs(&ed)));
    m.insert("h 2 小節末 向き", fmt_sign(&diffs(&ed)));
    m.insert(
        "i 頂点の小節",
        t.peak_bar.map_or("?".into(), |b| (b + 1).to_string()),
    );
    // 和音の根音の動き (スケールの段。-3〜+3 に畳む) と根音の段の並び
    let rd: Vec<Option<i32>> =
        t.cx.iter()
            .map(|c| Some(deg(c.key_root + c.root, c)))
            .collect();
    let rmv: Vec<Option<i32>> = diffs(&rd)
        .into_iter()
        .map(|d| d.map(|d| (d + 3).rem_euclid(7) - 3))
        .collect();
    m.insert("j 根音の動き 8", fmt_num(&rmv));
    m.insert(
        "j 根音の段 8",
        rd.iter()
            .map(|d| (d.unwrap().rem_euclid(7) + 1).to_string())
            .collect::<String>(),
    );
    m
}

/// 頭の音を乱数で置き換えた写し。`chord` なら小節頭の和音の構成音 (段) だけから、そうでなければスケールの段から、
/// 曲の実際の頭の音の範囲 (最低〜最高の段) で一様に選ぶ。最高音・2 小節末も同じ範囲の作り方で置き換える
fn random_copy(t: &Theme, rng: &mut Rng, chord: bool) -> Theme {
    let mut r = t.clone();
    let redo = |v: &[Option<i32>], cx: &[BarCx], rng: &mut Rng| -> Vec<Option<i32>> {
        let ds: Vec<i32> = v
            .iter()
            .zip(cx)
            .filter_map(|(x, c)| x.map(|x| deg(x, c)))
            .collect();
        let (Some(&lo), Some(&hi)) = (ds.iter().min(), ds.iter().max()) else {
            return v.to_vec();
        };
        v.iter()
            .zip(cx)
            .map(|(x, c)| {
                x.map(|_| {
                    let cand: Vec<i32> = (lo..=hi)
                        .filter(|&d| {
                            !chord || {
                                let rel = (c.scale.semis(d) - c.root).rem_euclid(12);
                                c.tones.iter().any(|&t| t.rem_euclid(12) == rel)
                            }
                        })
                        .collect();
                    let d = if cand.is_empty() {
                        rng.range(lo, hi)
                    } else {
                        *rng.pick(&cand)
                    };
                    c.key_root + c.scale.semis(d)
                })
            })
            .collect()
    };
    let hm: Vec<Option<i32>> = t.heads.iter().map(|h| h.midi).collect();
    for (h, m) in r.heads.iter_mut().zip(redo(&hm, &t.cx, rng)) {
        h.midi = m;
    }
    r.tops = redo(&t.tops, &t.cx, rng);
    r.ends = redo(&t.ends, &t.end_cx, rng);
    let top = r.tops.iter().flatten().max().copied();
    r.peak_bar = top.and_then(|m| r.tops.iter().position(|x| *x == Some(m)));
    r
}

/// 一致率 (同じ組の 2 曲が同じ値になる確率)
fn collision(v: &[&str]) -> f64 {
    let mut c: BTreeMap<&str, f64> = BTreeMap::new();
    for x in v {
        *c.entry(x).or_default() += 1.0;
    }
    let n = v.len() as f64;
    c.values().map(|k| k * (k - 1.0)).sum::<f64>() / (n * (n - 1.0)).max(1.0)
}

fn counts<'a>(v: &[&'a str]) -> Vec<(&'a str, usize)> {
    let mut c: BTreeMap<&str, usize> = BTreeMap::new();
    for x in v {
        *c.entry(x).or_default() += 1;
    }
    let mut c: Vec<(&str, usize)> = c.into_iter().collect();
    c.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    c
}

fn entropy(v: &[&str]) -> f64 {
    let n = v.len() as f64;
    counts(v)
        .iter()
        .map(|(_, k)| {
            let p = *k as f64 / n;
            -p * p.log2()
        })
        .sum()
}

/// ジャンル間の一致率: 別のジャンルの曲の組のうち同じ値になる割合
fn cross(per: &[Vec<&str>]) -> f64 {
    let (mut hit, mut all) = (0.0f64, 0.0f64);
    for i in 0..per.len() {
        for j in i + 1..per.len() {
            for a in &per[i] {
                for b in &per[j] {
                    hit += (a == b) as u8 as f64;
                    all += 1.0;
                }
            }
        }
    }
    hit / all.max(1.0)
}

type Dims = BTreeMap<&'static str, String>;
/// 曲ごとの (1 つ目の主題, 2 つ目の主題)
type Pair = (Option<Theme>, Option<Theme>);
/// 同じ型の曲 (ジャンル, seed, 主題)
type Hit<'a> = (Genre, u64, &'a Theme);

/// 次元 `d` の値 (ジャンルごと)
fn vals<'a>(
    all: &'a [(Genre, Vec<Dims>)],
    d: &str,
    r: std::ops::Range<usize>,
) -> Vec<Vec<&'a str>> {
    all[r]
        .iter()
        .map(|(_, v)| {
            v.iter()
                .filter_map(|x| x.get(d).map(|s| s.as_str()))
                .collect()
        })
        .collect()
}

fn mean(x: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = x.collect();
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

/// 小節頭の段の差が和音の根音の段の差と同じ割合・向きが同じ割合 (根音が動く小節だけ)、同じ高さが続く割合、
/// 後半 4 小節の頭が前半と同じ並び (高さまで) の割合
fn follow_rates(t: &Theme) -> [Option<f64>; 6] {
    let hd: Vec<Option<i32>> = t
        .heads
        .iter()
        .zip(&t.cx)
        .map(|(h, c)| h.midi.map(|x| deg(x, c)))
        .collect();
    let rd: Vec<i32> = t.cx.iter().map(|c| deg(c.key_root + c.root, c)).collect();
    let (mut par, mut sgn, mut n, mut same, mut m) = (0, 0, 0, 0, 0);
    for k in 1..hd.len() {
        let (Some(a), Some(b)) = (hd[k - 1], hd[k]) else {
            continue;
        };
        m += 1;
        same += (a == b) as usize;
        let rm = (rd[k] - rd[k - 1] + 3).rem_euclid(7) - 3;
        if rm == 0 {
            continue;
        }
        n += 1;
        let mm = (b - a + 3).rem_euclid(7) - 3;
        par += (mm == rm) as usize;
        sgn += ((b - a).signum() == rm.signum()) as usize;
    }
    let f = |a: usize, b: usize| (b > 0).then(|| a as f64 / b as f64);
    let rep = (hd.len() == 8).then(|| (hd[..4] == hd[4..]) as u8 as f64);
    // k 小節前と同じ段の割合 (反復の周期)
    let per = |k: usize| {
        let v: Vec<bool> = (k..hd.len())
            .filter_map(|i| Some(hd[i]? == hd[i - k]?))
            .collect();
        f(v.iter().filter(|x| **x).count(), v.len())
    };
    [f(par, n), f(sgn, n), f(same, m), rep, per(2), per(4)]
}

/// 目標の指標 (docs/bar_head_contour.md の「直した結果」): 頭 4 小節の向きの一致率、ジグザグ (頭 8 小節の向きが
/// `+-+-+-+`・`-+-+-+-`) の割合、頭 4 小節が `+-+`・`-+-` の割合、頂点が 5〜7 小節目の割合、頂点の小節の一致率と分布
#[derive(Clone, Copy, Default)]
pub(crate) struct Metric {
    pub dir4: f64,
    pub zig8: f64,
    pub zig4: f64,
    pub peak57: f64,
    pub peak_coll: f64,
    pub peaks: [f64; 8],
}

pub(crate) fn metric(ts: &[&Theme]) -> Metric {
    let ds: Vec<Dims> = ts.iter().map(|t| dims(t)).collect();
    let col = |k: &str| ds.iter().map(|m| m[k].as_str()).collect::<Vec<_>>();
    let n = ds.len().max(1) as f64;
    let share = |k: &str, pats: &[&str]| {
        col(k).iter().filter(|x| pats.contains(x)).count() as f64 / n
    };
    let mut peaks = [0.0; 8];
    for t in ts {
        if let Some(b) = t.peak_bar {
            peaks[b] += 1.0 / n;
        }
    }
    Metric {
        dir4: collision(&col("c 頭 向き 4")),
        zig8: share("c 頭 向き 8", &["+-+-+-+", "-+-+-+-"]),
        zig4: share("c 頭 向き 4", &["+-+", "-+-"]),
        peak57: peaks[4] + peaks[5] + peaks[6],
        peak_coll: collision(&col("i 頂点の小節")),
        peaks,
    }
}

/// 乱数の基準 (頭の音をスケールの段から一様に選んだ写し、`REPS` 回の平均)
pub(crate) fn metric_uniform(ts: &[&Theme]) -> Metric {
    let mut rng = Rng::new(3, "bar-head-metric");
    let ms: Vec<Metric> = (0..REPS)
        .map(|_| {
            let r: Vec<Theme> = ts.iter().map(|t| random_copy(t, &mut rng, false)).collect();
            metric(&r.iter().collect::<Vec<_>>())
        })
        .collect();
    let m = |f: &dyn Fn(&Metric) -> f64| mean(ms.iter().map(f));
    Metric {
        dir4: m(&|x| x.dir4),
        zig8: m(&|x| x.zig8),
        zig4: m(&|x| x.zig4),
        peak57: m(&|x| x.peak57),
        peak_coll: m(&|x| x.peak_coll),
        peaks: [0.0; 8],
    }
}

/// 全ジャンル × seed 1..=n の主題 (1 つ目)
pub(crate) fn first_themes(n: u64) -> Vec<(Genre, Vec<Theme>)> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || {
                    (g, (1..=n).filter_map(|s| themes(g, s).0).collect())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

/// 目標の指標の表 (ジャンルごとと、まとめ)。まとめの一致率はジャンル内の一致率のジャンル平均、割合は全曲の割合
#[test]
#[ignore]
fn bar_head_metric_report() {
    let n: u64 = std::env::var("BAR_HEAD_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    let all = first_themes(n);
    println!("# bar_head_metric_report ({n} 曲 / ジャンル)\n");
    println!(
        "| genre | 頭 向き 4 一致 % | 一様 % | ジグザグ 8 % | 一様 % | `+-+`・`-+-` % | 一様 % | 頂点 5〜7 % | 頂点の一致 % | 一様 % | 頂点の小節 1〜8 % |"
    );
    println!("|---|{}---|", "---:|".repeat(10));
    let row = |name: &str, ms: &[(Metric, Metric)], peaks: [f64; 8]| {
        let a = |f: &dyn Fn(&Metric) -> f64, u: bool| {
            mean(ms.iter().map(|(r, b)| f(if u { b } else { r }) * 100.0))
        };
        let ps: Vec<String> = peaks.iter().map(|p| format!("{:.0}", p * 100.0)).collect();
        println!(
            "| {name} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.0} | {:.1} | {:.1} | {} |",
            a(&|m| m.dir4, false),
            a(&|m| m.dir4, true),
            a(&|m| m.zig8, false),
            a(&|m| m.zig8, true),
            a(&|m| m.zig4, false),
            a(&|m| m.zig4, true),
            a(&|m| m.peak57, false),
            a(&|m| m.peak_coll, false),
            a(&|m| m.peak_coll, true),
            ps.join(" ")
        );
    };
    let per: Vec<(Genre, Metric, Metric)> = all
        .iter()
        .map(|(g, v)| {
            let r: Vec<&Theme> = v.iter().collect();
            (*g, metric(&r), metric_uniform(&r))
        })
        .collect();
    for (g, r, u) in &per {
        row(g.name(), &[(*r, *u)], r.peaks);
    }
    let ng = per.len();
    for (name, range) in [("初期 14", 0..EARLY), ("新しい", EARLY..ng), ("全体", 0..ng)] {
        let ms: Vec<(Metric, Metric)> = per[range.clone()].iter().map(|x| (x.1, x.2)).collect();
        let mut pk = [0.0; 8];
        for x in &per[range.clone()] {
            for (p, q) in pk.iter_mut().zip(x.1.peaks) {
                *p += q / range.len() as f64;
            }
        }
        row(&format!("**{name}**"), &ms, pk);
    }
}

#[test]
#[ignore]
fn bar_head_contour_report() {
    let n: u64 = std::env::var("BAR_HEAD_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
    let songs: Vec<(Genre, Vec<Pair>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || (g, (1..=n).map(|s| themes(g, s)).collect()))
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let first: Vec<(Genre, Vec<&Theme>)> = songs
        .iter()
        .map(|(g, v)| (*g, v.iter().filter_map(|x| x.0.as_ref()).collect()))
        .collect();
    let real: Vec<(Genre, Vec<Dims>)> = first
        .iter()
        .map(|(g, v)| (*g, v.iter().map(|t| dims(t)).collect()))
        .collect();
    // 乱数の基準 (REPS 回): スケールの段から一様 / 和音の構成音から一様
    let base = |chord: bool, rep: u64| -> Vec<(Genre, Vec<Dims>)> {
        let mut rng = Rng::new(rep, if chord { "bar-head-ct" } else { "bar-head-uni" });
        first
            .iter()
            .map(|(g, v)| {
                (
                    *g,
                    v.iter()
                        .map(|t| dims(&random_copy(t, &mut rng, chord)))
                        .collect(),
                )
            })
            .collect()
    };
    let uni: Vec<Vec<(Genre, Vec<Dims>)>> = (0..REPS).map(|r| base(false, r)).collect();
    let cts: Vec<Vec<(Genre, Vec<Dims>)>> = (0..REPS).map(|r| base(true, r)).collect();
    let ng = real.len();
    let groups = [
        ("初期 14", 0..EARLY),
        ("新しい", EARLY..ng),
        ("全体", 0..ng),
    ];

    println!("# bar_head_contour_report ({n} 曲 / ジャンル、主題の頭 8 小節の lead)\n");
    let dnames: Vec<&'static str> = real[0].1[0].keys().copied().collect();

    // 1. まとめ: 次元ごとに、ジャンル内の一致率の平均・ジャンル間の一致率 (実際 / 一様乱数 / 和音の音の乱数)
    println!(
        "## 1. まとめ (一致率 %。ジャンル内 = 同じジャンルの 2 曲、ジャンル間 = 別のジャンルの 2 曲)\n"
    );
    println!(
        "乱数の基準は {REPS} 回の平均。「一様」= 曲ごとの実際の頭の音の範囲 (段) から一様、「和音」= その範囲のうち小節頭の和音の構成音から一様。\n"
    );
    print!("| 次元 |");
    for (gn, _) in &groups {
        print!(" {gn} 内 | {gn} 間 | 一様 内 | 和音 内 |");
    }
    println!("\n|---|{}", "---:|".repeat(4 * groups.len()));
    for d in &dnames {
        print!("| {d} |");
        for (_, r) in &groups {
            let within = |a: &[(Genre, Vec<Dims>)]| {
                mean(vals(a, d, r.clone()).iter().map(|v| collision(v) * 100.0))
            };
            let w = within(&real);
            let x = cross(&vals(&real, d, r.clone())) * 100.0;
            let bu = mean(uni.iter().map(|a| within(a)));
            let bc = mean(cts.iter().map(|a| within(a)));
            print!(" {w:.1} | {x:.1} | {bu:.1} | {bc:.1} |");
        }
        println!();
    }

    // 2. 全体の最頻の型
    println!("\n## 2. 全体 (全ジャンル) の上位 5 つの型\n");
    for d in &dnames {
        for (gn, r) in &groups {
            let v: Vec<&str> = vals(&real, d, r.clone()).concat();
            let top: Vec<String> = counts(&v)
                .iter()
                .take(5)
                .map(|(s, k)| format!("`{s}` {:.0}%", *k as f64 / v.len() as f64 * 100.0))
                .collect();
            println!(
                "- {d} ({gn}、{} 種、エントロピー {:.2} bit): {}",
                counts(&v).len(),
                entropy(&v),
                top.join(" / ")
            );
        }
    }

    // 3. ジャンルごと
    println!(
        "\n## 3. ジャンルごと (一致率 % / 種類 / エントロピー bit / 最頻の型 占有 % / 上位 5)\n"
    );
    for d in &dnames {
        println!("\n### {d}\n");
        println!(
            "| genre | 一致 % | 一様 % | 和音 % | 種類 | エントロピー | 最頻の型 | 占有 % | 上位 5 |"
        );
        println!("|---|---:|---:|---:|---:|---:|---|---:|---|");
        for (gi, (g, v)) in real.iter().enumerate() {
            let x: Vec<&str> = v
                .iter()
                .filter_map(|m| m.get(d).map(|s| s.as_str()))
                .collect();
            let c = counts(&x);
            let bu = mean(
                uni.iter()
                    .map(|a| collision(&vals(a, d, gi..gi + 1)[0]) * 100.0),
            );
            let bc = mean(
                cts.iter()
                    .map(|a| collision(&vals(a, d, gi..gi + 1)[0]) * 100.0),
            );
            let top5: Vec<String> = c
                .iter()
                .take(5)
                .map(|(s, k)| format!("`{s}`×{k}"))
                .collect();
            println!(
                "| {} | {:.1} | {bu:.1} | {bc:.1} | {} | {:.2} | `{}` | {:.0} | {} |",
                g.name(),
                collision(&x) * 100.0,
                c.len(),
                entropy(&x),
                c[0].0,
                c[0].1 as f64 / x.len() as f64 * 100.0,
                top5.join(" ")
            );
        }
    }

    // 4. 小節頭の音と和音の関係 (切り分け)
    println!("\n## 4. 小節頭の音と和音の根音の動き (主題の頭 8 小節、ジャンルごとの平均 %)\n");
    println!(
        "「平行」= 根音が動く小節で、頭の音の段の動き (-3〜+3 に畳む) が根音の段の動きと同じ。「同じ向き」= 向きが根音の動きと同じ。"
    );
    println!(
        "「同じ高さ」= 隣の小節の頭が同じ段。「後半 = 前半」= 5〜8 小節の頭が 1〜4 小節と同じ段の並び。度数の分布は頭の音の和音に対する度数。\n"
    );
    println!(
        "| genre | 平行 | 同じ向き | 一様 平行 | 一様 同じ向き | 同じ高さ | 一様 同じ高さ | 後半 = 前半 | 2 小節前と同じ | 一様 | 4 小節前と同じ | 一様 | R | 3 | 5 | 7 | 9 | 11 | 13 | 他 | O | T | L | - |"
    );
    println!("|---|{}", "---:|".repeat(24));
    let avg_rate = |ts: &[&Theme], i: usize| {
        mean(
            ts.iter()
                .filter_map(|t| follow_rates(t)[i])
                .map(|x| x * 100.0),
        )
    };
    for (g, ts) in &first {
        let mut rng = Rng::new(7, "bar-head-follow");
        let rnd: Vec<Theme> = (0..REPS)
            .flat_map(|_| {
                ts.iter()
                    .map(|t| random_copy(t, &mut rng, false))
                    .collect::<Vec<_>>()
            })
            .collect();
        let rr: Vec<&Theme> = rnd.iter().collect();
        let mut lab: BTreeMap<&str, usize> = BTreeMap::new();
        let mut kinds: BTreeMap<char, usize> = BTreeMap::new();
        let mut tot = 0;
        for t in ts {
            for (h, c) in t.heads.iter().zip(&t.cx) {
                *kinds.entry(h.kind).or_default() += 1;
                if let Some(m) = h.midi {
                    *lab.entry(chord_label(m, c)).or_default() += 1;
                    tot += 1;
                }
            }
        }
        let kt: usize = kinds.values().sum();
        let p = |k: usize, n: usize| k as f64 / n.max(1) as f64 * 100.0;
        print!(
            "| {} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} |",
            g.name(),
            avg_rate(ts, 0),
            avg_rate(ts, 1),
            avg_rate(&rr, 0),
            avg_rate(&rr, 1),
            avg_rate(ts, 2),
            avg_rate(&rr, 2),
            avg_rate(ts, 3)
        );
        for i in [4, 5] {
            print!(" {:.0} | {:.0} |", avg_rate(ts, i), avg_rate(&rr, i));
        }
        for l in ["R", "3", "5", "7", "9", "11", "13", "他"] {
            print!(" {:.0} |", p(lab.get(l).copied().unwrap_or(0), tot));
        }
        for k in ['O', 'T', 'L', '-'] {
            print!(" {:.0} |", p(kinds.get(&k).copied().unwrap_or(0), kt));
        }
        println!();
    }

    // 5. 2 つ目の主題 (ユーロビートのシンセリフ・チップチューンの主題 B)
    println!("\n## 5. 2 つ目の主題 (ある曲だけ)\n");
    println!(
        "| genre | 曲数 | 頭 段 8 一致 % | 頭 向き 8 一致 % | 和音の度数 8 一致 % | 1 つ目と頭 段 8 が同じ曲 % | 最頻の向き 8 (占有 %) |"
    );
    println!("|---|---:|---:|---:|---:|---:|---|");
    for (g, v) in &songs {
        let pairs: Vec<(&Theme, &Theme)> = v
            .iter()
            .filter_map(|x| Some((x.0.as_ref()?, x.1.as_ref()?)))
            .collect();
        if pairs.is_empty() {
            continue;
        }
        let d2: Vec<Dims> = pairs.iter().map(|p| dims(p.1)).collect();
        let col =
            |k: &str| collision(&d2.iter().map(|m| m[k].as_str()).collect::<Vec<_>>()) * 100.0;
        let same = pairs
            .iter()
            .filter(|p| dims(p.0)["b 頭 段 8"] == dims(p.1)["b 頭 段 8"])
            .count();
        let dirs: Vec<&str> = d2.iter().map(|m| m["c 頭 向き 8"].as_str()).collect();
        let top = counts(&dirs)[0];
        println!(
            "| {} | {} | {:.1} | {:.1} | {:.1} | {:.0} | `{}` ({:.0}) |",
            g.name(),
            pairs.len(),
            col("b 頭 段 8"),
            col("c 頭 向き 8"),
            col("d 頭 和音の度数 8"),
            same as f64 / pairs.len() as f64 * 100.0,
            top.0,
            top.1 as f64 / dirs.len() as f64 * 100.0
        );
    }

    // 6. 聴いて分かる例: 別のジャンル (初期) で頭の段の動き (8 小節) が同じ曲の組
    println!("\n## 6. 頭の段の動き (8 小節) が同じ曲の組 (別のジャンル。同じ高さだけの型は除く)\n");
    let mut by: BTreeMap<&str, Vec<Hit>> = BTreeMap::new();
    let keyed: Vec<(Genre, u64, &Theme, String)> = songs
        .iter()
        .flat_map(|(g, v)| {
            v.iter().enumerate().filter_map(move |(i, x)| {
                let t = x.0.as_ref()?;
                Some((*g, i as u64 + 1, t, dims(t)["b 頭 段 8"].clone()))
            })
        })
        .collect();
    for k in &keyed {
        if k.3.split(',').all(|x| x == "+0") || k.3.contains('?') {
            continue;
        }
        by.entry(k.3.as_str()).or_default().push((k.0, k.1, k.2));
    }
    let mut groups2: Vec<(&str, Vec<Hit>)> = by
        .into_iter()
        .filter(|(_, v)| {
            let mut gs: Vec<Genre> = v.iter().map(|x| x.0).collect();
            gs.dedup();
            gs.len() >= 2
        })
        .collect();
    groups2.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    for (pat, v) in groups2.iter().take(12) {
        let list: Vec<String> = v
            .iter()
            .take(8)
            .map(|(g, s, t)| {
                let hs: Vec<String> = t
                    .heads
                    .iter()
                    .zip(&t.cx)
                    .map(|(h, c)| {
                        h.midi
                            .map_or("?".into(), |m| format!("{}{}", chord_label(m, c), h.kind))
                    })
                    .collect();
                format!(
                    "{} {s} ({} {} 小節〜、{})",
                    g.name(),
                    t.sec,
                    t.at,
                    hs.join(" ")
                )
            })
            .collect();
        println!("- `{pat}` ({} 曲): {}", v.len(), list.join(" / "));
    }
    // 向き (8 小節) が全体で最も多い 2 つの型の曲 (ジャンルごとに 2 曲まで。小節頭の段 (主音から) と鳴り方)
    println!(
        "\n## 7. 頭の向き (8 小節) の多い型の曲 (ジャンルごとに 2 曲まで、頭の音の段と和音の度数)\n"
    );
    for pat in ["+-+-+-+", "-+-+-+-"] {
        let mut list = vec![];
        for (g, v) in &songs {
            let hit: Vec<String> = v
                .iter()
                .enumerate()
                .filter_map(|(i, x)| {
                    let t = x.0.as_ref()?;
                    let m = dims(t);
                    (m["c 頭 向き 8"] == pat).then(|| {
                        format!(
                            "{} {} ({} {} 小節〜、段 {} / 度数 {})",
                            g.name(),
                            i + 1,
                            t.sec,
                            t.at,
                            m["e 頭 主音からの段 8"],
                            m["d 頭 和音の度数 8"]
                        )
                    })
                })
                .take(2)
                .collect();
            list.extend(hit);
        }
        println!("- `{pat}`: {}", list.join(" / "));
    }
}
