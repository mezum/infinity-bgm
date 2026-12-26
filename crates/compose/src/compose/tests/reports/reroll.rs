//! 連続再生の選び直しの効果 (docs/variety.md 10 章): ジャンル固定 × 全ジャンルとおまかせで、連続 N 曲 (既定 100、`REROLL_SONGS`) を
//! 選び直しあり / なしで作り (描画しない)、直近 5 曲に同じ主旋律の音色 / ドラムの型 / 進行がある割合、一致度の分布、
//! 選び直しの回数、作曲の時間を出す。
//! `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose --features reports -- --test-threads=3 --ignored --nocapture reroll_report`

use super::super::reroll::{Run, recent_rate, recent_sims, simulate};
use crate::compose::*;

fn pct(x: f64) -> String {
    format!("{:.0}%", 100.0 * x)
}

fn q(v: &[f64], p: f64) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * p).round() as usize]
}

#[test]
#[ignore]
fn reroll_report() {
    let n: usize = std::env::var("REROLL_SONGS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    let cases: Vec<(String, Vec<Genre>)> = GENRES
        .iter()
        .map(|g| (format!("{g:?}"), vec![*g]))
        .chain([("おまかせ".to_string(), vec![])])
        .collect();
    let runs: Vec<(String, Run, Run)> = std::thread::scope(|sc| {
        let hs: Vec<_> = cases
            .iter()
            .map(|(name, gs)| {
                crate::test_jobs::spawn(sc, move || {
                    (
                        name.clone(),
                        simulate(1, gs, n, 0),
                        simulate(1, gs, n, REROLL_TRIES - 1),
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "\n連続 {n} 曲 (seed 1、前の曲に重ねる繋ぎ)。左 = 選び直しなし → 右 = あり (最大 {} 回、直近 {REROLL_RECENT} 曲、しきい値 {TOO_SIMILAR})\n",
        REROLL_TRIES - 1
    );
    println!(
        "| | 主旋律の音色 | ドラムの型 | 進行 | 似ている (いずれか or ≥しきい値) | 一致度 中央値 | 上位 5% | 選び直し 平均 / 上限まで | 作曲 合計 (なし → あり) / 1 曲の最大 |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    let mut all_off = vec![];
    for (name, off, on) in &runs {
        let rate = |r: &Run, k: fn(&Fingerprint) -> &str| recent_rate(&r.fps, k);
        let similar = |r: &Run| {
            let s = (1..r.fps.len())
                .filter(|&i| {
                    let c = r.fps[i].closeness(&r.fps[i.saturating_sub(REROLL_RECENT)..i]);
                    c.0 > 0 || c.1 >= TOO_SIMILAR
                })
                .count();
            s as f64 / (r.fps.len() - 1) as f64
        };
        let (so, sn) = (recent_sims(&off.fps), recent_sims(&on.fps));
        all_off.extend(so.iter().copied());
        let mean = on.rerolls.iter().sum::<usize>() as f64 / n as f64;
        let maxed = on
            .rerolls
            .iter()
            .filter(|&&k| k == REROLL_TRIES - 1)
            .count();
        println!(
            "| {name} | {} → {} | {} → {} | {} → {} | {} → {} | {:.2} → {:.2} | {:.2} → {:.2} | {mean:.2} / {} | {:.1} s → {:.1} s / {:.0} ms |",
            pct(rate(off, |f| &f.lead)),
            pct(rate(on, |f| &f.lead)),
            pct(rate(off, |f| &f.drums)),
            pct(rate(on, |f| &f.drums)),
            pct(rate(off, |f| &f.prog)),
            pct(rate(on, |f| &f.prog)),
            pct(similar(off)),
            pct(similar(on)),
            q(&so, 0.5),
            q(&sn, 0.5),
            q(&so, 0.95),
            q(&sn, 0.95),
            pct(maxed as f64 / n as f64),
            off.secs,
            on.secs,
            on.max_secs * 1000.0,
        );
    }
    println!(
        "\n選び直しなしの、直近 {REROLL_RECENT} 曲との一致度の最大の分布 (全ケース): 50% {:.2}、75% {:.2}、90% {:.2}、95% {:.2}、99% {:.2}",
        q(&all_off, 0.5),
        q(&all_off, 0.75),
        q(&all_off, 0.9),
        q(&all_off, 0.95),
        q(&all_off, 0.99)
    );
}
