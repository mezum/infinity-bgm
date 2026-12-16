//! 小節の頭の音の輪郭 (docs/bar_head_contour.md): 主題 (最初のドロップ・サビ・主題 A) の主旋律 `lead` の頭 8 小節の、各小節の頭の音の
//! 上下の形が曲どうしで同じになりすぎない (「上・下・上・下」のジグザグに偏らない) こと、頂点 (最高音) の小節が 5〜7 小節目に
//! 集まらないことを見る。主題と頭の音の取り出し・指標は計測のレポート (`reports/bar_head.rs`) と共通
use crate::compose::internals::*;
use crate::compose::public::*;
use crate::score::Scale;
use std::collections::BTreeMap;

/// 最初の 14 ジャンル (synthwave〜jcore) の数。これより後 (electro-house 以降) が新しいジャンル
pub(crate) const EARLY: usize = 14;
/// 乱数の基準の繰り返しの数
pub(crate) const REPS: u64 = 20;

/// 1 小節の頭の音
#[derive(Clone, Copy)]
pub(crate) struct Head {
    /// 鳴っている音 (MIDI)。無ければ None
    pub(crate) midi: Option<i32>,
    /// 'O' 拍 1 で発音 / 'T' 前から伸びている (タイ・食い) / 'L' 拍 1 には無く小節の途中で最初に鳴る / '-' 音が無い
    pub(crate) kind: char,
}

/// 小節ごとの文脈 (小節頭の時点のキーと和音)
#[derive(Clone)]
pub(crate) struct BarCx {
    pub(crate) key_root: i32,
    pub(crate) scale: Scale,
    /// 和音の根音 (主音からの半音 0〜11) と構成音 (根音からの半音)
    pub(crate) root: i32,
    pub(crate) tones: Vec<i32>,
}

/// 1 つの主題 (8 小節) から取った値
#[derive(Clone)]
pub(crate) struct Theme {
    pub(crate) sec: String,
    pub(crate) at: u32,
    pub(crate) heads: Vec<Head>,
    /// 各小節の最高音 (発音した音)
    pub(crate) tops: Vec<Option<i32>>,
    /// 2 小節ごとの最後に発音した音
    pub(crate) ends: Vec<Option<i32>>,
    /// 頂点 (8 小節の最高音) が最初に出る小節 (0 始まり)
    pub(crate) peak_bar: Option<usize>,
    pub(crate) cx: Vec<BarCx>,
    /// 2 小節ごとの最後の音の時点の文脈
    pub(crate) end_cx: Vec<BarCx>,
}

pub(crate) fn deg(midi: i32, c: &BarCx) -> i32 {
    let r = midi - c.key_root;
    // 半音で一致する段。無ければ (スケールの外) その下の段
    (-40..60)
        .rev()
        .find(|&s| c.scale.semis(s) <= r)
        .unwrap_or(0)
}

pub(crate) fn chord_label(midi: i32, c: &BarCx) -> &'static str {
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

pub(crate) fn theme_of(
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
    // 主題はセクションの中で主旋律が最初に鳴る小節から (tech-house・minimal-techno のドロップは前半がループで、主題は後半から)
    let k0 = (0..sec.bars)
        .find(|&k| {
            let (a, b) = (bs[(sec.at + k) as usize - 1], bs[(sec.at + k) as usize]);
            ev.iter().any(|e| e.beat >= a && e.beat < b)
        })
        .unwrap_or(0);
    let sec_at = sec.at + k0;
    let bars = 8.min(sec.bars - k0);
    let mut t = Theme {
        sec: sec.name.clone(),
        at: sec_at,
        heads: vec![],
        tops: vec![],
        ends: vec![],
        peak_bar: None,
        cx: vec![],
        end_cx: vec![],
    };
    for k in 0..bars {
        let bar = sec_at + k;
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
pub(crate) fn themes(g: Genre, seed: u64) -> (Option<Theme>, Option<Theme>) {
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

pub(crate) fn diffs(v: &[Option<i32>]) -> Vec<Option<i32>> {
    v.windows(2).map(|w| Some(w[1]? - w[0]?)).collect()
}

pub(crate) fn fmt_num(v: &[Option<i32>]) -> String {
    v.iter()
        .map(|d| d.map_or("?".into(), |d| format!("{d:+}")))
        .collect::<Vec<_>>()
        .join(",")
}

pub(crate) fn fmt_sign(v: &[Option<i32>]) -> String {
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
pub(crate) fn dims(t: &Theme) -> BTreeMap<&'static str, String> {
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
pub(crate) fn random_copy(t: &Theme, rng: &mut Rng, chord: bool) -> Theme {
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
pub(crate) fn collision(v: &[&str]) -> f64 {
    let mut c: BTreeMap<&str, f64> = BTreeMap::new();
    for x in v {
        *c.entry(x).or_default() += 1.0;
    }
    let n = v.len() as f64;
    c.values().map(|k| k * (k - 1.0)).sum::<f64>() / (n * (n - 1.0)).max(1.0)
}

/// 主題の次元 → 値 (一致を数える型)
pub(crate) type Dims = BTreeMap<&'static str, String>;

pub(crate) fn mean(x: impl Iterator<Item = f64>) -> f64 {
    let v: Vec<f64> = x.collect();
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

/// 目標の指標 (docs/bar_head_contour.md の「直した結果」): 頭 4 小節の向きの一致率、ジグザグ (頭 8 小節の向きが
/// `+-+-+-+`・`-+-+-+-`) の割合、頭 4 小節が `+-+`・`-+-` の割合、頂点が 5〜7 小節目の割合、頂点の小節の一致率と分布
#[derive(Clone, Copy, Default)]
pub(crate) struct Metric {
    pub(crate) dir4: f64,
    pub(crate) zig8: f64,
    pub(crate) zig4: f64,
    pub(crate) peak57: f64,
    pub(crate) peak_coll: f64,
    pub(crate) peaks: [f64; 8],
    /// 1・3・5 小節目の頭が同じ高さ (2 小節のモチーフを同じ高さで繰り返す) の割合
    pub(crate) same135: f64,
}

pub(crate) fn metric(ts: &[&Theme]) -> Metric {
    let ds: Vec<Dims> = ts.iter().map(|t| dims(t)).collect();
    let col = |k: &str| ds.iter().map(|m| m[k].as_str()).collect::<Vec<_>>();
    let n = ds.len().max(1) as f64;
    let share =
        |k: &str, pats: &[&str]| col(k).iter().filter(|x| pats.contains(x)).count() as f64 / n;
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
        same135: ts
            .iter()
            .filter(|t| {
                let m = |i: usize| t.heads.get(i).and_then(|h| h.midi);
                m(0).is_some() && m(0) == m(2) && m(0) == m(4)
            })
            .count() as f64
            / n,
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
        same135: m(&|x| x.same135),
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

/// 値を入れたジャンル (階段状の反復か頂点の位置の候補を持つ。docs/bar_head_contour.md の「直した結果」)
pub(crate) fn tuned(g: Genre) -> bool {
    let th = g.def().theme;
    th.stair > 0.0 || !th.climaxes.is_empty()
}

/// 目標 (docs/bar_head_contour.md の「直した結果」、seed 1〜30): 値を入れたジャンルの平均で、頭 4 小節の上下の形の一致 (ジャンル内)
/// は 10% 以下、頂点が 5〜7 小節目の曲は 60% 以下。ジグザグ (頭 8 小節が `+-+-+-+`・`-+-+-+-`) は階段状の反復を掛けるジャンルの
/// 平均で 8% 以下 (乱数の基準 3%)。直す前の値は文書の表
#[test]
fn bar_head_contour() {
    let all = first_themes(30);
    let ms: Vec<(Genre, Metric)> = all
        .iter()
        .filter(|(g, _)| tuned(*g))
        .map(|(g, v)| (*g, metric(&v.iter().collect::<Vec<_>>())))
        .collect();
    let avg = |f: &dyn Fn(&Metric) -> f64, stair: bool| {
        mean(
            ms.iter()
                .filter(|(g, _)| !stair || g.def().theme.stair > 0.0)
                .map(|(_, m)| f(m) * 100.0),
        )
    };
    let (dir4, zig, peak) = (
        avg(&|m| m.dir4, false),
        avg(&|m| m.zig8, true),
        avg(&|m| m.peak57, false),
    );
    assert!(dir4 <= 10.0, "頭 4 小節の向きの一致 {dir4:.1}%");
    assert!(zig <= 8.0, "ジグザグ {zig:.1}%");
    assert!(peak <= 60.0, "頂点が 5〜7 小節目 {peak:.0}%");
}
