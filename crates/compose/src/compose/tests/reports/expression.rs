//! 強弱とフィルタの動きのレポート (docs/sound_design.md「強弱とフィルタの動き」)

use super::super::expression::*;
use crate::compose::*;
use std::collections::{BTreeMap, BTreeSet};

/// ジャンル × seed (既定 1〜3、`EXPR_SEEDS=1,2`) で、トラックごとのベロシティの種類の数・幅・拍の中の位置ごとの平均
/// (小節頭 / 拍頭 / 8 分の裏 / 16 分)、フィルタが時間で動く小節の割合、ベロシティ → カットオフの有無。
/// 描画しないので速い。`cargo test --release -p ibgm-compose --features reports -- --ignored expression_report --nocapture`
#[test]
#[ignore]
fn expression_report() {
    use crate::compose::sound::vary::{Role, role};
    let seeds: Vec<u64> = std::env::var("EXPR_SEEDS").map_or(vec![1, 2, 3], |v| {
        v.split(',').map(|x| x.trim().parse().unwrap()).collect()
    });
    let extra = ["sub", "tri", "bongo", "toms"];
    let mut total = (0.0, 0.0, 0usize, 0usize);
    for g in GENRES {
        // トラック → (曲数, 種類の数の和, 最小, 最大, 位置ごとの (和, 数), 動く小節, 全小節, vel→cutoff の曲数)
        type Row = (usize, usize, u8, u8, [(f64, usize); 4], f64, f64, usize);
        let mut m: BTreeMap<String, Row> = BTreeMap::new();
        for &seed in &seeds {
            let s = generate(g, seed, &Options::default());
            for t in &s.tracks {
                if role(&t.name).0 == Role::Fixed && !extra.contains(&t.name.as_str()) {
                    continue;
                }
                let v = velocities(&s, &t.name);
                if v.is_empty() {
                    continue;
                }
                let e =
                    m.entry(t.name.clone())
                        .or_insert((0, 0, 127, 0, [(0.0, 0); 4], 0.0, 0.0, 0));
                e.0 += 1;
                e.1 += v.iter().map(|x| x.1).collect::<BTreeSet<_>>().len();
                for &(b, x) in &v {
                    e.2 = e.2.min(x);
                    e.3 = e.3.max(x);
                    let c = grid_class(b);
                    e.4[c].0 += x as f64;
                    e.4[c].1 += 1;
                }
                let mb = filter_motion_bars(&s, &t.name);
                e.5 += mb;
                e.6 += s.bars as f64;
                e.7 += vel_cutoff(&s, &t.name) as usize;
                if matches!(&t.inst, crate::score::Instrument::Synth(_)) {
                    total.0 += mb;
                    total.1 += s.bars as f64;
                    total.2 += (mb > 0.0) as usize;
                    total.3 += 1;
                }
            }
        }
        println!(
            "\n### {g:?}\n| track | 曲数 | 種類 (平均) | 幅 | 小節頭 / 拍頭 / 8 分裏 / 16 分 | フィルタが動く小節 | vel→cutoff |"
        );
        println!("|---|---|---|---|---|---|---|");
        for (name, e) in m {
            let pos: Vec<String> =
                e.4.iter()
                    .map(|(s, n)| {
                        if *n == 0 {
                            "-".into()
                        } else {
                            format!("{:.0}", s / *n as f64)
                        }
                    })
                    .collect();
            println!(
                "| {name} | {} | {:.1} | {}〜{} | {} | {:.0}% | {}/{} |",
                e.0,
                e.1 as f64 / e.0 as f64,
                e.2,
                e.3,
                pos.join(" / "),
                100.0 * e.5 / e.6.max(1.0),
                e.7,
                e.0
            );
        }
    }
    println!(
        "\n全ジャンル: シンセのトラックのうちフィルタが動くもの {}/{}、動く小節の割合 {:.0}%",
        total.2,
        total.3,
        100.0 * total.0 / total.1.max(1.0)
    );
}
