//! メロディのレポート (指標の平均、非和声音の分類)

use super::super::common::*;
use crate::compose::*;

/// メロディ指標のジャンル別平均を表にする (改善前後の比較用:
/// `cargo test --release -- --ignored melody_report --nocapture`)
#[test]
#[ignore]
fn melody_report() {
    println!(
        "| genre | 同音 | 2 度 | 3 度 | 4〜5 度 | 6 度以上 | 音階の連続 最長 | 連続の割合 | 音価の種類 | 最高音の位置 | 強拍 CT | リズムの種類 | 最頻リズム | 弱起 (回/曲) | 弱起 (4 小節頭) | 弱起 (モチーフ) | セクション頭の弱起 | サビ相当の頭の弱起 | それ以外の 4 小節頭の弱起 | 弱起の長さ [≤8分 ≤1拍 ≤1.5拍 ≤2拍 >2拍] |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..105).collect();
    for g in GENRES {
        let ms: Vec<MelodyStats> = seeds
            .iter()
            .map(|&seed| analyze(&generate(g, seed, &Options::default())))
            .collect();
        let n = ms.len() as f64;
        let avg = |f: &dyn Fn(&MelodyStats) -> f64| ms.iter().map(f).sum::<f64>() / n;
        let mut lens = [0; 5];
        for m in &ms {
            for (a, b) in lens.iter_mut().zip(m.pickup_lens) {
                *a += b;
            }
        }
        println!(
            "| {g:?} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.1} (最大 {}) | {:.2} | {:.1} | {:.2} | {:.2} | {:.1} | {:.2} | {:.1} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {lens:?} |",
            avg(&|m| m.intervals[0]),
            avg(&|m| m.intervals[1]),
            avg(&|m| m.intervals[2]),
            avg(&|m| m.intervals[3]),
            avg(&|m| m.intervals[4]),
            avg(&|m| m.max_scale_run as f64),
            ms.iter().map(|m| m.max_scale_run).max().unwrap(),
            avg(&|m| m.scale_run_ratio),
            avg(&|m| m.dur_kinds as f64),
            avg(&|m| m.climax_pos),
            avg(&|m| m.strong_chord_tone),
            avg(&|m| m.distinct_rhythms as f64),
            avg(&|m| m.top_rhythm_share),
            avg(&|m| m.pickup_count as f64),
            avg(&|m| m.pickup_ratio),
            avg(&|m| m.pickup_motif_ratio),
            avg(&|m| m.entry_pickup_ratio),
            avg(&|m| m.main_entry_pickup_ratio),
            avg(&|m| m.inner_pickup_ratio),
        );
    }
}

/// 非和声音の分類のジャンル別の合計 (`cargo test --release -- --ignored nct_report --nocapture`)。
/// `NCT_DEBUG=house,1` で、その曲の説明できない音を前後の音と生成時の役割つきで表示する
#[test]
#[ignore]
fn nct_report() {
    println!(
        "| genre | 音数 | CT | 経過 | 強拍/長い経過 | 刺繍 | 倚音 | 掛留 | 先取 | 逸音 | 浮いた音 | 浮いた音の割合 | 伸ばした音の衝突 | 跳躍の連続 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for g in GENRES {
        let mut t = Nct::default();
        for seed in 1..=20 {
            t.add(&nct(&generate(g, seed, &Options::default())));
        }
        println!(
            "| {g:?} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.3} | {} | {} |",
            t.total(),
            t.chord_tone,
            t.passing,
            t.accented_passing,
            t.neighbor,
            t.appoggiatura,
            t.suspension,
            t.anticipation,
            t.escape,
            t.floating,
            t.floating as f64 / t.total() as f64,
            t.held_clash,
            t.leap_chain
        );
    }
    // 浮いた音の内訳 (前後の音の形と、生成時の音型・役割)
    let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
    for g in GENRES {
        for seed in 1..=20 {
            let s = generate(g, seed, &Options::default());
            let p = plan_for(g, seed, &Options::default());
            let h = Harm::new(p.scale, &p.chords);
            let mel = compose_melody(&p, &h, &mut Rng::new(mixed_seed(g, seed), "melody"));
            for &name in MELODY_TRACKS {
                let ev = stats::expand(&s, name);
                for i in 0..ev.len() {
                    if stats::classify(&ev, i) != NctKind::Floating {
                        continue;
                    }
                    let e = ev[i];
                    let joined = |a: &stats::Ev, b: &stats::Ev| b.beat - (a.beat + a.dur) <= 0.5;
                    let pv = i.checked_sub(1).map(|k| ev[k]).filter(|x| joined(x, &e));
                    let nx = ev.get(i + 1).copied().filter(|x| joined(&e, x));
                    let shape = match (pv, nx) {
                        (_, None) => "解決しないまま休符・フレーズの終わり",
                        (Some(a), _) if a.midi == e.midi => {
                            "同じ高さのままコードが変わった (連打・ペダル・伸ばし)"
                        }
                        (_, Some(b)) if !stats_ct(&b) => {
                            "解決先も非和声音 (2 度の連なりがコードトーンに着かない)"
                        }
                        (Some(a), Some(b))
                            if (e.midi - a.midi).abs() > 2 && (b.midi - e.midi).abs() > 2 =>
                        {
                            "跳躍で入って跳躍で出る"
                        }
                        _ => "その他 (順次で入り跳躍で出る等)",
                    };
                    let t = (e.beat * 4.0).round() as i32;
                    let role = mel
                        .tracks
                        .get(name)
                        .and_then(|mt| mt.notes.iter().find(|n| n.start == t))
                        .map_or("?".to_string(), |n| format!("{:?}/{:?}", n.role, n.fig));
                    *kinds.entry(format!("形: {shape}")).or_default() += 1;
                    *kinds.entry(format!("生成時: {role}")).or_default() += 1;
                }
            }
        }
    }
    for (k, n) in &kinds {
        println!("{k}: {n}");
    }
    if let Ok(v) = std::env::var("NCT_DEBUG") {
        let (g, seed) = v.split_once(',').unwrap();
        let (g, seed): (Genre, u64) = (g.parse().unwrap(), seed.parse().unwrap());
        let s = generate(g, seed, &Options::default());
        // 生成時の役割 (骨格音・経過音・倚音・アウフタクト) を引けるように作り直す
        let p = plan_for(g, seed, &Options::default());
        let h = Harm::new(p.scale, &p.chords);
        let mel = compose_melody(&p, &h, &mut Rng::new(mixed_seed(g, seed), "melody"));
        for &name in MELODY_TRACKS {
            let ev = stats::expand(&s, name);
            for i in 0..ev.len() {
                let k = stats::classify(&ev, i);
                if k != NctKind::Floating && std::env::var("NCT_ALL").is_err() {
                    continue;
                }
                let t = (ev[i].beat * 4.0).round() as i32;
                let role = mel
                    .tracks
                    .get(name)
                    .and_then(|mt| mt.notes.iter().find(|n| n.start == t))
                    .map(|n| format!("{:?}/{:?}", n.role, n.fig));
                let ctx: Vec<String> = ev[i.saturating_sub(2)..(i + 3).min(ev.len())]
                    .iter()
                    .map(|e| format!("{}{}", e.midi, if stats_ct(e) { "" } else { "*" }))
                    .collect();
                println!(
                    "{name} 小節 {} 拍 {:.2} {:?} {} [{}] chord {:?}",
                    t / 16 + 1,
                    (t % 16) as f64 / 4.0 + 1.0,
                    k,
                    role.unwrap_or_default(),
                    ctx.join(" "),
                    p.chords[(t / 16) as usize]
                );
            }
        }
    }
}

fn stats_ct(e: &stats::Ev) -> bool {
    e.mask >> e.midi.rem_euclid(12) & 1 == 1
}
