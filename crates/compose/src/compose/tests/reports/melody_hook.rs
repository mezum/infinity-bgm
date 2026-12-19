//! 主旋律の追加案 (issue #32〜#34) の計測: フックの形・呼吸・展開・テンション・表情 (docs/melody_issues_plan.md 2 章・M0)。
//! M1〜M8 の前後の表を同じコマンドで出す:
//! `cargo test --release -p ibgm-compose --features reports -- --ignored melody_hook --nocapture`
//! (`MELODY_SEEDS` で seed の数 (既定 30。ベロシティは 5 まで)、`IBGM_GENRES` でジャンルを絞る)

use super::super::common::*;
use crate::compose::*;
use melody::{Note, Role};

fn main_notes(v: &[Note]) -> Vec<Note> {
    let mut v: Vec<Note> = v
        .iter()
        .filter(|n| !matches!(n.role, Role::Repeat | Role::Roll32 | Role::Pickup))
        .copied()
        .collect();
    v.sort_by_key(|n| n.start);
    v
}

fn ivs(v: &[Note]) -> Vec<i32> {
    v.windows(2).map(|w| w[1].step - w[0].step).collect()
}

/// 跳躍 (段 >= k) の割合
fn leap_rate(v: &[Note], k: i32) -> (usize, usize) {
    let iv = ivs(v);
    (iv.iter().filter(|d| d.abs() >= k).count(), iv.len())
}

/// 単位 u ごとに単位 0 と比べる: (リズムが同じ単位, うち音程も同じ, 比べた単位, (リズムが同じ単位の音程のうち原型と同じもの, その音程の数))
fn unit_keep(v: &[Note], at: i32, u: i32, units: i32) -> (usize, usize, usize, (usize, usize)) {
    let unit = |k: i32| -> Vec<Note> {
        v.iter()
            .filter(|n| (at + k * u..at + (k + 1) * u).contains(&n.start))
            .map(|n| Note {
                start: n.start - at - k * u,
                ..*n
            })
            .collect()
    };
    let u0 = unit(0);
    let (mut rs, mut is, mut all, mut ivk) = (0, 0, 0, (0, 0));
    for k in 1..units {
        let x = unit(k);
        all += 1;
        // 単位の最後の音の長さは次の単位で切られることがあるので頭の位置だけ
        let rr = |x: &[Note]| x.iter().map(|n| n.start).collect::<Vec<_>>();
        if rr(&x) == rr(&u0) && !x.is_empty() {
            rs += 1;
            let (a, b) = (ivs(&x), ivs(&u0));
            ivk.0 += a.iter().zip(&b).filter(|(p, q)| p == q).count();
            ivk.1 += b.len();
            if a == b {
                is += 1;
            }
        }
    }
    (rs, is, all, ivk)
}

/// 4 音 (3 音程) の窓のうち、同じ音程の並びが主題の別の位置 (重ならない) にもある割合
fn cell_cover(v: &[Note]) -> (usize, usize) {
    let iv = ivs(v);
    if iv.len() < 3 {
        return (0, 0);
    }
    let w: Vec<&[i32]> = iv.windows(3).collect();
    let mut hit = 0;
    for i in 0..w.len() {
        if w.iter().enumerate().any(|(j, x)| {
            (j as i64 - i as i64).abs() >= 3 && *x == w[i] && w[i].iter().any(|d| *d != 0)
        }) {
            hit += 1;
        }
    }
    (hit, w.len())
}

#[derive(Default, Clone)]
struct Acc {
    c: std::collections::BTreeMap<&'static str, (f64, f64)>,
}
impl Acc {
    fn add(&mut self, k: &'static str, (a, b): (usize, usize)) {
        let e = self.c.entry(k).or_default();
        e.0 += a as f64;
        e.1 += b as f64;
    }
    fn addf(&mut self, k: &'static str, a: f64, b: f64) {
        let e = self.c.entry(k).or_default();
        e.0 += a;
        e.1 += b;
    }
}

fn song(g: Genre, seed: u64, acc: &mut Acc) {
    let p = plan_for(g.def(), seed, &Options::default());
    // リズムの型 (16 分の文字) の休符 '.' の割合。ジャンルの値なので seed によらない
    let st = g.def().theme.style;
    let rest = |cs: &[&str]| {
        let all: usize = cs.iter().map(|c| c.len()).sum();
        (
            cs.iter()
                .map(|c| c.bytes().filter(|&b| b == b'.').count())
                .sum(),
            all,
        )
    };
    acc.add("S cells の休符", rest(st.cells));
    acc.add("S tails の休符", rest(st.tails));
    let h = Harm::new(p.scale, &p.chords);
    melody::PROBE.with(|x| x.borrow_mut().clear());
    melody::PROBE_ON.with(|x| x.set(true));
    let mut mel = compose_melody(&p, &h, &mut Rng::new(mixed_seed(g.def(), seed), "melody"));
    melody::PROBE_ON.with(|x| x.set(false));
    let probes = melody::PROBE.with(|x| x.borrow().clone());
    let part = if p.genre.family == Family::Chip {
        ThemeA
    } else {
        Drop
    };
    let s = p.secs.iter().find(|s| s.part == part).unwrap();
    let at = s.t();
    // 仕上げの前後 (主題の前半 8 小節のフレーズ)
    let i2 = probes.iter().position(|x| x.0 == 2);
    if let Some(i2) = i2 {
        let i1 = probes[..i2].iter().rposition(|x| x.0 == 1);
        let i0 = probes[..i2].iter().rposition(|x| x.0 == 0);
        if let (Some(i0), Some(i1)) = (i0, i1) {
            let (pre, post) = (main_notes(&probes[i0].2), main_notes(&probes[i1].2));
            let bars = probes[i1].1;
            acc.add("A 跳躍>=4度 仕上げ前", leap_rate(&pre, 3));
            acc.add("A 跳躍>=4度 仕上げ後", leap_rate(&post, 3));
            acc.add("A 跳躍>=5度 仕上げ前", leap_rate(&pre, 4));
            acc.add("A 跳躍>=5度 仕上げ後", leap_rate(&post, 4));
            if pre.len() == post.len() {
                let (a, b) = (ivs(&pre), ivs(&post));
                let n = a.iter().filter(|d| d.abs() >= 3).count();
                let kept = a
                    .iter()
                    .zip(&b)
                    .filter(|(x, y)| x.abs() >= 3 && y.abs() >= 3)
                    .count();
                acc.add("A 4度以上の跳躍が仕上げで残る", (kept, n));
                let ch = pre
                    .iter()
                    .zip(&post)
                    .filter(|(x, y)| x.step != y.step)
                    .count();
                acc.add("A 仕上げで音高が変わる音", (ch, pre.len()));
                // 頂点を仕上げで上げたか
                let mx = |v: &[Note]| v.iter().map(|n| n.step).max().unwrap_or(0);
                acc.add(
                    "I 仕上げで最高音が上がった (8小節)",
                    ((mx(&post) > mx(&pre)) as usize, 1),
                );
            }
            let u = bars * BAR;
            let units = 8 / bars;
            let k0 = unit_keep(&pre, at, u, units);
            let k1 = unit_keep(&post, at, u, units);
            acc.add("B リズムが原型と同じ単位", (k0.0, k0.2));
            acc.add("B うち音程も同じ (仕上げ前)", (k0.1, k0.0));
            acc.add("B うち音程も同じ (仕上げ後)", (k1.1, k1.0));
            acc.addf("B モチーフの長さ (小節) 平均", bars as f64, 1.0);
        }
    }
    // 仕上げ後の主題 16 小節 (tidy の後)
    let mut notes = mel.tracks.get("lead").map_or(vec![], |mt| mt.notes.clone());
    melody::tidy(&h, &mut notes);
    let all16: Vec<Note> = notes
        .iter()
        .filter(|n| (at..at + 16 * BAR).contains(&n.start))
        .copied()
        .collect();
    let th = main_notes(&all16);
    // 仕上げ後の主題 16 小節で、単位 0 とリズムが同じ単位のうち音程も同じ割合 (主題の線の規則・頂点・問いと答えの後。聞こえる形)
    if let Some(i1) = probes.iter().position(|x| x.0 == 2) {
        let bars = probes[i1].1;
        let k = unit_keep(&th, at, bars * BAR, 16 / bars);
        acc.add("B リズムが同じ単位 (主題16小節の最終)", (k.0, k.2));
        acc.add("B うち音程も同じ (主題16小節の最終)", (k.1, k.0));
        acc.add("B 音程ごとの一致 (主題16小節の最終)", k.3);
    }
    if let Some(i3) = probes.iter().position(|x| x.0 == 3) {
        let bars = probes[i3].1;
        let v = main_notes(&probes[i3].2);
        let k = unit_keep(&v, at, bars * BAR, 16 / bars);
        acc.add("B うち音程も同じ (theme の出口)", (k.1, k.0));
    }
    acc.add("A 跳躍>=4度 主題16小節 (最終)", leap_rate(&th, 3));
    acc.add("C 3音程のセルが主題の別の所にもある", cell_cover(&th));
    // 休符・長い音
    let mut sound = vec![false; 16 * 16];
    for n in &all16 {
        for t in (n.start.max(at)..(n.end()).min(at + 16 * BAR)).step_by(S16 as usize) {
            sound[((t - at) / S16) as usize] = true;
        }
    }
    let slots = |f: &dyn Fn(usize) -> bool| (0..256).filter(|&i| f(i)).count();
    let mid = |i: usize| (i / 16) % 4 != 3;
    acc.add("D 休符 (16分の枠) 全体", (slots(&|i| !sound[i]), 256));
    acc.add(
        "D 休符 4小節の1〜3小節目",
        (slots(&|i| mid(i) && !sound[i]), slots(&mid)),
    );
    // 4 小節の 1〜3 小節目にある 8 分以上の休符の数 (16 小節あたり)
    let mut gaps = 0;
    for w in th.windows(2) {
        let g0 = w[0].end();
        if w[1].start - g0 >= 2 * S16 && ((g0 - at) / BAR) % 4 != 3 {
            gaps += 1;
        }
    }
    acc.addf("D 途中の8分以上の休符 (16小節あたりの数)", gaps as f64, 1.0);
    let longs = th
        .iter()
        .filter(|n| n.len >= 6 * S16 && ((n.start - at) / BAR) % 4 != 3)
        .count();
    acc.addf("D 途中の付点4分以上の音 (16小節あたり)", longs as f64, 1.0);
    acc.addf("D 音数 (16小節)", th.len() as f64, 1.0);
    // 前半と後半の一致
    let first: std::collections::BTreeSet<(i32, i32)> = th
        .iter()
        .filter(|n| n.start < at + 8 * BAR)
        .map(|n| (n.start - at, n.step))
        .collect();
    let second: Vec<&Note> = th.iter().filter(|n| n.start >= at + 8 * BAR).collect();
    let same = second
        .iter()
        .filter(|n| first.contains(&(n.start - at - 8 * BAR, n.step)))
        .count();
    acc.add("E 後半の音が前半と同じ (位置と高さ)", (same, second.len()));
    let bar_same = (0..8)
        .filter(|&b| {
            let f = |o: i32| -> Vec<(i32, i32, i32)> {
                th.iter()
                    .filter(|n| (at + (o + b) * BAR..at + (o + b + 1) * BAR).contains(&n.start))
                    .map(|n| (n.start - at - o * BAR, n.len, n.step))
                    .collect()
            };
            f(0) == f(8)
        })
        .count();
    acc.add("E 後半の小節が前半と同じ (8小節中)", (bar_same, 8));
    // 主題 16 小節の最高音 (最初に現れた所) が後半 8 小節にある
    if let Some(top) = th.iter().map(|n| n.step).max() {
        let t = th.iter().find(|n| n.step == top).unwrap().start;
        acc.add("E 主題の頂点が後半", ((t >= at + 8 * BAR) as usize, 1));
    }
    // テンション: 強拍 (1・3 拍目) か 4 分以上の音
    let mut strong = 0;
    let mut cnt = [0usize; 6];
    for n in &th {
        // スケール外の装飾音 (M6-1) は段で見ると 9 度などに見えるので、下の「スケール外の装飾」で別に数える
        if (n.start % (8 * S16) != 0 && n.len < 4 * S16) || n.role == Role::Chroma {
            continue;
        }
        strong += 1;
        if h.is_ct(n.start, n.step) {
            cnt[0] += 1;
            continue;
        }
        match h.rel(n.start, n.step) {
            2 => cnt[1] += 1,
            5 => cnt[2] += 1,
            9 => cnt[3] += 1,
            10 | 11 => cnt[4] += 1,
            _ => cnt[5] += 1,
        }
    }
    acc.add("F 強拍・長い音: コードトーン", (cnt[0], strong));
    acc.add("F 強拍・長い音: 9th", (cnt[1], strong));
    acc.add("F 強拍・長い音: 11th/sus4", (cnt[2], strong));
    acc.add("F 強拍・長い音: 6th/13th", (cnt[3], strong));
    acc.add("F 強拍・長い音: 7th", (cnt[4], strong));
    acc.add("F 強拍・長い音: ほか", (cnt[5], strong));
    acc.add(
        "F 臨時記号の音 (スケール外)",
        (th.iter().filter(|n| n.acc != 0).count(), th.len()),
    );
    // スケール外の装飾音 (M6-1) の数 (16 小節あたり): 1・3 拍目の頭 (すり上げ) とそれ以外 (半音下からのアプローチ)
    let chroma = |strong: bool| {
        th.iter()
            .filter(|n| n.role == Role::Chroma && (n.start % (8 * S16) == 0) == strong)
            .count() as f64
    };
    acc.addf("F スケール外の装飾 強拍 (16小節あたり)", chroma(true), 1.0);
    acc.addf("F スケール外の装飾 弱拍 (16小節あたり)", chroma(false), 1.0);
    // ドロップどうし
    let _ = climb_last_drop(&p, &h, &mut mel);
    let drops: Vec<&Sec> = p.secs.iter().filter(|s| s.part == part).collect();
    if drops.len() >= 2 {
        let notes = mel
            .tracks
            .get("lead")
            .map_or(vec![], |mt| main_notes(&mt.notes));
        let win = |s: &Sec, len: i32| -> Vec<(i32, i32, i32)> {
            notes
                .iter()
                .filter(|n| (s.t()..s.t() + len).contains(&n.start))
                .map(|n| (n.start - s.t(), n.len, n.step))
                .collect()
        };
        for w in drops.windows(2) {
            let len = (w[0].bars.min(w[1].bars).min(16)) as i32 * BAR;
            let (a, b) = (win(w[0], len), win(w[1], len));
            acc.add(
                "G 隣のドロップ (主題) が lead で同一",
                ((a == b) as usize, 1),
            );
            // フックの頭 (各 8 小節の最初の 2 小節) が同じ (M5 は変えない所)
            let head = |v: &[(i32, i32, i32)], o: i32| -> Vec<(i32, i32, i32)> {
                v.iter()
                    .filter(|x| (o * BAR..(o + 2) * BAR).contains(&x.0))
                    .copied()
                    .collect()
            };
            for o in (0..len / BAR).step_by(8) {
                acc.add(
                    "G フックの頭 2 小節が前のドロップと同じ",
                    ((head(&a, o) == head(&b, o)) as usize, 1),
                );
            }
            // 各 8 小節の後半 4 小節 (M5 で変える所) の音が前と同じ
            let back: Vec<_> = b.iter().filter(|x| (x.0 / BAR) % 8 >= 4).collect();
            let sa: std::collections::BTreeSet<_> = a.iter().collect();
            acc.add(
                "G 後半4小節の音が前と同じ",
                (back.iter().filter(|x| sa.contains(*x)).count(), back.len()),
            );
            acc.add(
                "G 後のドロップの音が前と同じ",
                (b.iter().filter(|x| sa.contains(x)).count(), b.len()),
            );
        }
    }
}

/// ジャンル × seed 1〜`MELODY_SEEDS` の主題の指標。表は指標の頭の文字 (A〜G・I) ごとに分けて出す
#[test]
#[ignore]
fn melody_hook_report() {
    let n: u64 = std::env::var("MELODY_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    let all: Vec<(Genre, Acc)> = std::thread::scope(|sc| {
        let hs: Vec<_> = heavy_genres()
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || {
                    let mut a = Acc::default();
                    for s in 1..=n {
                        song(g, s, &mut a);
                    }
                    (g, a)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut keys: Vec<&'static str> = all.iter().flat_map(|(_, a)| a.c.keys().copied()).collect();
    keys.sort();
    keys.dedup();
    let groups: std::collections::BTreeSet<char> =
        keys.iter().map(|k| k.chars().next().unwrap()).collect();
    for grp in groups {
        let ks: Vec<&str> = keys
            .iter()
            .copied()
            .filter(|k| k.starts_with(grp))
            .collect();
        println!(
            "\n| ジャンル | {} |",
            ks.iter().map(|k| &k[2..]).collect::<Vec<_>>().join(" | ")
        );
        println!("|---|{}", "---:|".repeat(ks.len()));
        for (g, a) in &all {
            let row: Vec<String> = ks
                .iter()
                .map(|k| {
                    a.c.get(k).map_or("-".into(), |(x, y)| {
                        if k.contains("平均") || k.contains("あたり") || k.contains("音数") {
                            format!("{:.1}", x / y.max(1.0))
                        } else {
                            format!("{:.0}", x / y.max(1e-9) * 100.0)
                        }
                    })
                })
                .collect();
            println!("| {} | {} |", g.name(), row.join(" | "));
        }
    }
}

/// 主旋律のベロシティ (`generate` の譜面の `lead`、seed 1〜min(`MELODY_SEEDS`, 5))。ハモリとロールを含む
#[test]
#[ignore]
fn melody_hook_vel_report() {
    let n: u64 = std::env::var("MELODY_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30)
        .min(5);
    println!(
        "| ジャンル | 平均 | 標準偏差 | 5 % 点 | 95 % 点 | 最小 | 最大 | アクセントの音 % | アクセントの平均 - ほかの平均 |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for g in heavy_genres() {
        let mut vs = vec![];
        // (ベロシティの和, 音数): [アクセントでない, アクセント]
        let mut acc = [(0.0, 0usize); 2];
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            vs.extend(
                super::super::expression::velocities(&s, "lead")
                    .into_iter()
                    .map(|x| x.1 as f64),
            );
            for (a, v) in lead_accents(&s) {
                acc[a as usize].0 += v as f64;
                acc[a as usize].1 += 1;
            }
        }
        let am = |i: usize| acc[i].0 / acc[i].1.max(1) as f64;
        let share = 100.0 * acc[1].1 as f64 / (acc[0].1 + acc[1].1).max(1) as f64;
        if vs.is_empty() {
            continue;
        }
        let n = vs.len() as f64;
        let m = vs.iter().sum::<f64>() / n;
        let sd = (vs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt();
        vs.sort_by(f64::total_cmp);
        let q = |p: f64| vs[((n - 1.0) * p) as usize];
        println!(
            "| {} | {m:.0} | {sd:.1} | {:.0} | {:.0} | {:.0} | {:.0} | {share:.0} | {:.1} |",
            g.name(),
            q(0.05),
            q(0.95),
            vs[0],
            vs[vs.len() - 1],
            am(1) - am(0)
        );
    }
}

/// `lead` の音ごとの (主旋律のアクセントの位置か, ベロシティ)。位置は `sound/expression.rs` の M8 と同じ数え方: clip の
/// アウフタクトの後の最初の音・拍の頭の 16 分前に始まり拍の頭をまたぐ音・トラックの最高音。ハモリ・ロール・刻みの clip は除く
fn lead_accents(s: &crate::score::Score) -> Vec<(bool, u8)> {
    use crate::score::{Pitch, Token};
    let Some(t) = s.tracks.iter().find(|t| t.name == "lead") else {
        return vec![];
    };
    let h = |ps: &[Pitch]| {
        ps.iter()
            .filter_map(|p| match *p {
                Pitch::Degree { deg, oct, .. } => Some(deg + 7 * oct),
                Pitch::Hit => None,
            })
            .max()
    };
    let clips: Vec<_> = t
        .clips
        .iter()
        .filter(|p| p.param.is_none())
        .filter(|p| {
            !(stats::is_harm(&p.clip) || stats::is_roll(&p.clip) || stats::is_chop(&p.clip))
        })
        .filter_map(|p| Some((p, s.clips.get(&p.clip)?)))
        .filter_map(|(p, c)| Some((p, c, c.notes.as_ref()?)))
        .collect();
    let top = clips
        .iter()
        .flat_map(|x| &x.2.0)
        .filter_map(|t| match t {
            Token::Note { pitches, .. } => h(pitches),
            _ => None,
        })
        .max();
    let mut out = vec![];
    for (p, c, seq) in clips {
        let mut x = p.at.beat - 1.0 - c.pickup;
        let mut head = true;
        for tok in &seq.0 {
            match tok {
                Token::Note {
                    pitches, dur, vel, ..
                } => {
                    let first = head && x >= p.at.beat - 1.0 - 1e-6;
                    head &= !first;
                    let push = (x.rem_euclid(1.0) - 0.75).abs() < 1e-6 && *dur > 0.25 + 1e-6;
                    let a = first || push || (top.is_some() && h(pitches) == top);
                    out.push((a, vel.unwrap_or(crate::score::DEFAULT_VEL)));
                    x += dur;
                }
                Token::Rest { dur } => x += dur,
                Token::Bar => {}
            }
        }
    }
    out
}
