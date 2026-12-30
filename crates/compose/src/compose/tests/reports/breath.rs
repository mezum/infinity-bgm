//! 主旋律の息継ぎ (句の切れ目) の位置の材料: 主題の頭 16 小節と A メロの音の位置を書き出す。数えるのは scripts/breath.py
//! `cargo test --release -p ibgm-compose --features reports breath_dump -- --ignored --nocapture` (`BREATH_SEEDS` で曲数、既定 60)

use super::super::common::*;
use super::super::melody::with_theme;
use crate::compose::*;
use melody::{Breath, ThemeDef};

type Change = (&'static str, fn(&mut ThemeDef));
/// 比べる作り方
const KINDS: &[Change] = &[
    ("keep", |t| t.breath = &[]),
    ("mix", |_| {}),
    ("pickup", |t| t.breath = &[(Breath::Pickup, 1.0)]),
    ("land", |t| t.breath = &[(Breath::Land, 1.0)]),
    ("through", |t| t.breath = &[(Breath::Through, 1.0)]),
];
/// (最初のドロップの主旋律の頭 16 小節, A メロの頭 8 小節) を「16 分の位置:長さ:高さ」で
fn line(def: &'static GenreDef, seed: u64, parts: &[Part], track: &str, bars: u32) -> String {
    let s = generate_draft(def, seed, &Options::default());
    let p = plan_for(def, seed, &Options::default());
    let ev = stats::expand(&s, track);
    for x in p.secs.iter().filter(|x| parts.contains(&x.part)) {
        let a = (x.at - 1) as f64 * 4.0;
        let len = x.bars.min(bars);
        let v: Vec<String> = (ev.iter())
            .map(|e| (e.beat - a, e))
            .filter(|(t, _)| *t > -3.01 && *t < len as f64 * 4.0 - 0.01)
            .map(|(t, e)| format!("{:.0}:{:.0}:{}", t * 4.0, (e.dur * 4.0).ceil(), e.midi))
            .collect();
        // 主題が抜けたドロップ (リフが主役の行など) は飛ばす
        if v.len() >= 2 * len as usize {
            return v.join(" ");
        }
    }
    String::new()
}

#[test]
#[ignore]
fn breath_dump() {
    let n: u64 = (std::env::var("BREATH_SEEDS").ok()).map_or(60, |x| x.parse().unwrap());
    let new: Vec<Genre> = (GENRES.into_iter())
        .filter(|g| !g.def().theme.breath.is_empty())
        .collect();
    let mut jobs: Vec<(Genre, Change)> = vec![];
    for g in heavy_genres() {
        jobs.push((g, KINDS[0]));
        if new.contains(&g) {
            jobs.extend(KINDS[1..].iter().map(|&k| (g, k)));
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..8 {
            sc.spawn(|| {
                while let Some(&(g, (name, f))) =
                    jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let def = with_theme(g.def(), f);
                    let mut out = String::new();
                    for seed in 1..=n {
                        let hook = line(def, seed, &[Part::Drop, Part::ThemeA], "lead", 16);
                        out += &format!("BREATH {} {name} {seed} {hook}\n", g.def().id);
                        if ["keep", "mix"].contains(&name) {
                            let a = line(def, seed, &[Part::Verse, Part::AMelo], "vox", 8);
                            out += &format!("BREATH {}:A {name} {seed} {a}\n", g.def().id);
                        }
                    }
                    print!("{out}");
                }
            });
        }
    });
}
