//! 旋律の出だしの音 (調査用): 素材 (主題・2 つ目の主題・ブレイク・歌・溜め) と主題の 4・8 小節の句の頭の最初の音の、
//! 和音に対する度数・主音に対する度数・出だしのリズム・最初の 4 音の動きを数える。譜面の作曲だけ (描画しない)。
//! `IBGM_TEST_JOBS=4 scripts/heavy.sh cargo test --release -p ibgm-compose --features reports melody_start_report -- --ignored --nocapture`
//! (`MELODY_SEEDS` で seed の数、既定 30)

use super::super::bar_head::{BarCx, chord_label, collision, deg};
use crate::compose::*;
use melody::Role;
use std::collections::BTreeMap;

#[derive(Clone)]
struct Row {
    g: Genre,
    what: &'static str,
    /// 和音に対する度数 (R・3・5・7・他)
    ch: &'static str,
    /// 主音に対する度数 (1〜7)
    key: i32,
    /// 鳴っている和音が主和音か
    tonic: bool,
    /// 弱起 / 拍 1 / 食い / 休符のあと
    on: &'static str,
    /// 続く 2 小節の最低音から始まるか (主音と、その 1 オクターブ上を分ける)
    low: bool,
    /// 弱起の最初の音の主音に対する度数
    pick: Option<i32>,
    /// 最初の 4 音の動き (段)
    iv: Vec<i32>,
    /// 最初の 4 音の間隔 (16 分)
    rh: Vec<i32>,
    motion: String,
    /// 仕上げ前・仕上げ後・主題の出口の最初の音の和音に対する度数
    raw: Vec<bool>,
    /// theme の出口の最初の音の段 (主音 = 0、オクターブを畳まない) とモチーフの拍 1 始まり
    step: Option<i32>,
    /// lead の音 (比べる用)
    dump: String,
}

fn class(midi: i32, c: &BarCx) -> &'static str {
    let rel = (midi - c.key_root - c.root).rem_euclid(12);
    match rel {
        0 => "R",
        3 | 4 => "3",
        7 => "5",
        6 | 8 if chord_label(midi, c) == "5" => "5",
        10 | 11 => "7",
        _ => "他",
    }
}

fn song(g: Genre, seed: u64) -> Vec<Row> {
    let s = generate_draft(g.def(), seed, &Options::default());
    let p = plan_for(g.def(), seed, &Options::default());
    let h = Harm::new(p.scale, &p.chords);
    melody::PROBE.with(|x| x.borrow_mut().clear());
    melody::PROBE_ON.with(|x| x.set(true));
    let mel = compose_melody(&p, &h, &mut Rng::new(mixed_seed(g.def(), seed), "melody"));
    melody::PROBE_ON.with(|x| x.set(false));
    let probes = melody::PROBE.with(|x| x.borrow().clone());
    let picks: Vec<f64> = mel
        .tracks
        .values()
        .flat_map(|t| &t.notes)
        .filter(|n| n.role == Role::Pickup)
        .map(|n| n.start as f64 / 12.0)
        .collect();
    let mut bs = vec![];
    let (mut b, mut mi) = (0.0, 0);
    for bar in 1..=s.bars + 1 {
        if mi + 1 < s.meter.len() && s.meter[mi + 1].at == bar {
            mi += 1;
        }
        bs.push(b);
        b += s.meter[mi].sig.beats();
    }
    assert!(bs.windows(2).all(|w| w[1] - w[0] == 4.0));
    let seq = stats::chord_seq(&s);
    let cx = |t: f64| -> BarCx {
        let bar = (t / 4.0 + 1e-9) as u32 + 1;
        let k = s
            .key
            .iter()
            .rev()
            .find(|k| k.at.bar <= bar)
            .unwrap_or(&s.key[0]);
        let ib: Vec<_> = seq.iter().filter(|c| c.0 == bar).collect();
        let c = if ib.is_empty() {
            seq.iter().rev().find(|c| c.0 < bar).unwrap()
        } else {
            ib[(((t / 4.0).fract() * ib.len() as f64 + 1e-9) as usize).min(ib.len() - 1)]
        };
        BarCx {
            key_root: k.root.midi,
            scale: k.scale,
            root: c.1,
            tones: c.2.clone(),
        }
    };
    let evs: BTreeMap<&str, Vec<stats::Ev>> =
        ["lead", "vox", "keys", "keys_pno", "riff", "stab_loop"]
            .into_iter()
            .map(|t| (t, stats::expand(&s, t)))
            .chain([("arp", stats::expand_chord_mono(&s, "arp"))])
            .collect();
    let raw: Vec<bool> = {
        let i2 = probes.iter().position(|x| x.0 == 2);
        i2.map_or(vec![], |i2| {
            let last = |tag: u8| probes[..i2].iter().rfind(|x| x.0 == tag);
            [last(0), last(1), probes.iter().find(|x| x.0 == 3)]
                .into_iter()
                .flatten()
                .filter_map(|x| {
                    let n = x.2.iter().find(|n| n.role != Role::Pickup)?;
                    Some(h.rel(n.start, n.step) == 0)
                })
                .collect()
        })
    };
    let exit = probes
        .iter()
        .find(|x| x.0 == 3)
        .and_then(|x| x.2.iter().find(|n| n.role != Role::Pickup).map(|n| n.step));
    let mut out = vec![];
    let mut head = |what: &'static str, ev: &[stats::Ev], t0: f64, t1: f64, entry: bool| {
        let held = ev
            .iter()
            .position(|e| e.beat < t0 - 1e-6 && e.beat + e.dur > t0 + 1e-6);
        let first = ev
            .iter()
            .position(|e| e.beat >= t0 - 1e-6 && e.beat < t1 - 1e-6);
        let on1 = first.is_some_and(|i| (ev[i].beat - t0).abs() < 1e-6);
        let Some(i) = (if on1 { first } else { held.or(first) }) else {
            return;
        };
        let e = &ev[i];
        let pk: Vec<&stats::Ev> = ev
            .iter()
            .filter(|e| e.beat >= t0 - 3.0 - 1e-6 && e.beat < t0 - 1e-6)
            .filter(|e| picks.iter().any(|x| (x - e.beat).abs() < 1e-6))
            .collect();
        let on = if on1 && !pk.is_empty() {
            "弱起"
        } else if on1 {
            "拍1"
        } else if e.beat < t0 {
            "食い"
        } else {
            "休符後"
        };
        let c = cx(e.beat.max(t0));
        let w = &ev[i..(i + 4).min(ev.len())];
        out.push(Row {
            g,
            what,
            ch: class(e.midi, &c),
            key: deg(e.midi, &c).rem_euclid(7) + 1,
            tonic: c.root == 0,
            on,
            low: ev[i..]
                .iter()
                .take_while(|x| x.beat < e.beat + 8.0)
                .all(|x| x.midi >= e.midi),
            pick: pk
                .first()
                .map(|e| deg(e.midi, &cx(e.beat)).rem_euclid(7) + 1),
            iv: w
                .windows(2)
                .map(|x| deg(x[1].midi, &cx(x[1].beat)) - deg(x[0].midi, &cx(x[0].beat)))
                .collect(),
            rh: w
                .windows(2)
                .map(|x| ((x[1].beat - x[0].beat) * 4.0).round() as i32)
                .collect(),
            motion: format!(
                "{:?}",
                if g == Genre::Eurobeat && what != "サビ/主題" {
                    mel.motions[0]
                } else {
                    *mel.motions.last().unwrap()
                }
            ),
            step: if entry && what == "主題" {
                exit
            } else {
                None
            },
            dump: String::new(),
            raw: if entry && what == "主題" {
                raw.clone()
            } else {
                vec![]
            },
        });
    };
    let bar_t = |b: u32| (b - 1) as f64 * 4.0;
    // 素材の最初の鳴る小節 (主旋律が後半から入るドロップがある)
    let start = |parts: &[Part], tracks: &[&'static str]| -> Option<(&'static str, u32, u32)> {
        p.secs
            .iter()
            .filter(|x| parts.contains(&x.part))
            .find_map(|x| {
                let (a, b) = (x.at, x.at + x.bars);
                tracks
                    .iter()
                    .map(|t| {
                        (
                            *t,
                            evs[t]
                                .iter()
                                .filter(|e| e.beat >= bar_t(a) - 1e-6 && e.beat < bar_t(b))
                                .collect::<Vec<_>>(),
                        )
                    })
                    .filter(|x| !x.1.is_empty())
                    .max_by_key(|x| x.1.len())
                    .map(|(t, v)| (t, (v[0].beat / 4.0 + 1e-9) as u32 + 1, b))
            })
    };
    if let Some((t, a, b)) = start(&[Drop, ThemeA], &["lead"]) {
        head("主題", &evs[t], bar_t(a), bar_t(a + 1), true);
        for k in (4..16).step_by(4).filter(|k| a + k < b) {
            head(
                if k == 8 { "8小節頭" } else { "4小節頭" },
                &evs[t],
                bar_t(a + k),
                bar_t(a + k + 1),
                false,
            );
        }
    }
    for (what, parts, tracks) in [
        ("主題2", vec![Riff, ThemeB], vec!["riff", "lead"]),
        ("ブレイク", vec![Break], vec!["keys", "keys_pno", "lead"]),
        ("歌", vec![Verse, AMelo], vec!["vox"]),
        ("溜め", vec![Build, BMelo, Bridge], vec!["vox"]),
        ("固定リフ", vec![Drop], vec!["stab_loop"]),
        (
            "アルペジオ",
            vec![Setup, Intro, Verse, Build, Break, Drop],
            vec!["arp"],
        ),
    ] {
        if let Some((t, a, _)) = start(&parts, &tracks) {
            head(what, &evs[t], bar_t(a), bar_t(a + 1), true);
        }
    }
    if let Some(r) = out.first_mut() {
        r.dump = evs["lead"]
            .iter()
            .map(|e| {
                format!(
                    "{} {seed} {:.3} {:.3} {}\n",
                    g.def().id,
                    e.beat,
                    e.dur,
                    e.midi
                )
            })
            .collect();
    }
    out
}

fn pct(v: &[&Row], f: impl Fn(&Row) -> bool) -> f64 {
    100.0 * v.iter().filter(|r| f(r)).count() as f64 / v.len().max(1) as f64
}

fn line(name: &str, v: &[&Row]) {
    let c = |x: &'static str| pct(v, move |r| r.ch == x);
    let k = |x: i32| pct(v, move |r| r.key == x);
    let o = |x: &'static str| pct(v, move |r| r.on == x);
    println!(
        "| {name} | {} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} |",
        v.len(),
        c("R"),
        c("3"),
        c("5"),
        c("7"),
        c("他"),
        (1..=7)
            .map(|x| format!("{:.0}", k(x)))
            .collect::<Vec<_>>()
            .join("/"),
        pct(v, |r| r.ch == "R" && r.key == 1),
        pct(v, |r| r.tonic),
        o("弱起"),
        o("拍1"),
        o("食い"),
        o("休符後"),
        pct(v, |r| r.low),
    );
}

fn top(name: &str, v: &[String]) {
    let mut m: BTreeMap<&str, usize> = BTreeMap::new();
    for x in v {
        *m.entry(x).or_default() += 1;
    }
    let mut c: Vec<_> = m.into_iter().collect();
    c.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let n = v.len().max(1) as f64;
    let sh = |k: usize| 100.0 * c.iter().take(k).map(|x| x.1).sum::<usize>() as f64 / n;
    println!(
        "| {name} | {} | {} | {:.1} | {:.0} | {:.0} | {:.0} | {} |",
        v.len(),
        c.len(),
        100.0 * collision(&v.iter().map(|x| x.as_str()).collect::<Vec<_>>()),
        sh(1),
        sh(3),
        sh(5),
        c.iter()
            .take(5)
            .map(|x| format!("`{}` {:.0}", x.0, 100.0 * x.1 as f64 / n))
            .collect::<Vec<_>>()
            .join(" / ")
    );
}

#[test]
#[ignore]
fn melody_start_report() {
    let n: u64 = std::env::var("MELODY_SEEDS")
        .ok()
        .and_then(|x| x.parse().ok())
        .unwrap_or(30);
    let all: Vec<Row> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || {
                    (1..=n).flat_map(|s| song(g, s)).collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let sel = |f: &dyn Fn(&Row) -> bool| all.iter().filter(|r| f(r)).collect::<Vec<_>>();
    let whats = [
        "主題",
        "4小節頭",
        "8小節頭",
        "主題2",
        "ブレイク",
        "歌",
        "溜め",
        "固定リフ",
        "アルペジオ",
    ];
    println!(
        "| | n | R | 3 | 5 | 7 | 他 | 主音から 1/2/3/4/5/6/7 | R かつ 1 | 主和音の上 | 弱起 | 拍1 | 食い | 休符後 | 最低音から |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for w in whats {
        line(w, &sel(&|r| r.what == w));
    }
    if std::env::var("BRIEF").is_err() {
        for w in whats {
            println!("\n## {w}");
            for g in GENRES {
                let v = sel(&|r| r.what == w && r.g == g);
                if !v.is_empty() {
                    line(&g.def().id.to_string(), &v);
                }
            }
        }
    }
    if let Ok(f) = std::env::var("DUMP") {
        std::fs::write(f, all.iter().map(|r| r.dump.as_str()).collect::<String>()).unwrap();
    }
    println!("\n## theme の出口: 最初の音の段 (-4..7) の割合・根音の割合");
    for g in GENRES {
        let v = sel(&|r| r.what == "主題" && r.g == g && r.step.is_some());
        println!(
            "| {} | {} | {:.0} | {} |",
            g.def().id,
            v.len(),
            pct(&v, |r| r.raw.get(2) == Some(&true)),
            (-4..=7)
                .map(|k| format!("{k}:{:.0}", pct(&v, |r| r.step == Some(k))))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    let v = sel(&|r| r.what == "主題" && r.step.is_some());
    println!(
        "| 全体 | {} |",
        (-4..=7)
            .map(|k| format!("{k}:{:.0}", pct(&v, |r| r.step == Some(k))))
            .collect::<Vec<_>>()
            .join(" ")
    );
    println!("\n## 主題: 動きの型ごと");
    for m in ["Chord", "Guide", "Common", "Tension", "Penta"] {
        line(m, &sel(&|r| r.what == "主題" && r.motion == m));
    }
    println!("\n## 主題: 主和音の上 / それ以外");
    line("主和音", &sel(&|r| r.what == "主題" && r.tonic));
    line("ほか", &sel(&|r| r.what == "主題" && !r.tonic));
    println!("\n## 主題: 最初の音が根音の割合 (仕上げ前 / 仕上げ後 / theme の出口 / 最終)");
    let v = sel(&|r| r.what == "主題" && r.raw.len() == 3);
    println!(
        "{:.0} / {:.0} / {:.0} / {:.0}",
        pct(&v, |r| r.raw[0]),
        pct(&v, |r| r.raw[1]),
        pct(&v, |r| r.raw[2]),
        pct(&v, |r| r.ch == "R")
    );
    let v = sel(&|r| r.what == "主題" && r.pick.is_some());
    println!(
        "弱起の最初の音 主音から 1..7: {:?}",
        (1..=7)
            .map(|k| pct(&v, |r| r.pick == Some(k)).round())
            .collect::<Vec<_>>()
    );
    println!("\n## 主題の最初の 4 音 (| | n | 種類 | 一致率 | 上位1 | 上位3 | 上位5 | 型 |)");
    let sg = |r: &Row| {
        r.iv.iter()
            .map(|d| ["-", "=", "+"][(d.signum() + 1) as usize])
            .collect::<String>()
    };
    let ivs = |r: &Row| {
        r.iv.iter()
            .map(|d| format!("{d:+}"))
            .collect::<Vec<_>>()
            .join(",")
    };
    let v = sel(&|r| r.what == "主題" && r.iv.len() == 3);
    let c = |f: &dyn Fn(&Row) -> String| v.iter().map(|r| f(r)).collect::<Vec<_>>();
    top("向き", &c(&sg));
    top("幅 (段)", &c(&ivs));
    top("最初の度数 + 向き", &c(&|r| format!("{} {}", r.key, sg(r))));
    top("最初の度数 + 幅", &c(&|r| format!("{} {}", r.key, ivs(r))));
    top("リズム (16 分)", &c(&|r| format!("{:?}", r.rh)));
    top("リズム + 向き", &c(&|r| format!("{:?} {}", r.rh, sg(r))));
    println!("\n## ジャンルごと: 最初の度数 + 向き / 幅 / リズム");
    for g in GENRES {
        let v = sel(&|r| r.what == "主題" && r.iv.len() == 3 && r.g == g);
        top(
            &format!("{} 度数+向き", g.def().id),
            &v.iter()
                .map(|r| format!("{} {}", r.key, sg(r)))
                .collect::<Vec<_>>(),
        );
        top(
            &format!("{} リズム", g.def().id),
            &v.iter().map(|r| format!("{:?}", r.rh)).collect::<Vec<_>>(),
        );
    }
}
