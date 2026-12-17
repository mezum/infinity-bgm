//! 配線の描画と、配線にする前の描画 (`ibgm_core::legacy`) の PCM の比べ (docs/node_graph.md 9 章の段 1a。段 1b の最初で消す)。
//! 重いので `--ignored` で流す: `cargo test --release -p ibgm-compose -- --ignored tests::render::legacy`

use super::super::common::*;
use crate::compose::public::*;

/// 全ジャンル × seed 1・2・42 で、新旧の PCM が 1 ビットも変わらない
#[test]
#[ignore]
fn legacy_pcm() {
    let jobs: Vec<(Genre, u64)> = heavy_genres()
        .into_iter()
        .flat_map(|g| [1, 2, 42].map(|s| (g, s)))
        .collect();
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let new = crate::render::render(&s).unwrap().pcm;
                    let old = ibgm_core::legacy::render(&s).unwrap();
                    let diff = new
                        .iter()
                        .zip(&old)
                        .position(|(a, b)| a.to_bits() != b.to_bits());
                    (new.len() != old.len() || diff.is_some()).then(|| {
                        format!(
                            "{g:?} seed {seed}: 最初の違い {diff:?} (長さ {} / {})",
                            new.len(),
                            old.len()
                        )
                    })
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().unwrap()).collect()
    });
    println!("比べた曲: {}", jobs.len());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
