//! jcore の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// J-core の曲全体の音量: 10 曲を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.35 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn jcore_loudness() {
    loudness(
        Genre::JCore,
        SEEDS.iter().copied().chain([4, 5, 6, 7, 8]),
        Loud {
            // 先読みのリミッタは天井の 0.3 dB 下を狙うので、山がちょうど -1.3 に揃う曲がある (euphoric と同じ)
            peak_min: |_| -1.35,
            ..LOUD
        },
    );
}

/// キックとベースの低域 (<120 Hz) の重なり: (濁り, ぶつかり) (dB)。ドロップの 4 つ打ちのキック (次のキックまで 3/4 拍以上) ごとに、
/// 濁り = 裏 (キックの 1/2 拍後〜次のキック) のキックの低域 / ベースの低域、ぶつかり = 頭 (キックから 1/4 拍) のベースの低域 /
/// キックの低域。キックとベースだけを描画する (ベースはキックを検出元にしたサイドチェイン込み)
pub(in super::super) fn low_overlap(s: &crate::score::Score) -> (f64, f64) {
    use crate::score::SectionKind;
    let fpb = 48_000.0 * 60.0 / s.tempo[0].bpm;
    let drops: Vec<(f64, f64)> = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Drop)
        .map(|x| ((x.at - 1) as f64 * 4.0, (x.at - 1 + x.bars) as f64 * 4.0))
        .collect();
    let kicks: Vec<f64> = crate::compose::stats::expand(s, "kick")
        .iter()
        .map(|e| e.beat)
        .collect();
    let only = |name: &str, mute_kick: bool| {
        let mut x = s.clone();
        x.tracks.retain(|t| t.name == "kick" || t.name == name);
        x.prune_buses();
        for t in x.tracks.iter_mut() {
            if t.name == "kick" && mute_kick {
                t.volume = 0.0;
                // 音量のオートメーション (ブレイク明けのフェードインの戻し) が残ると、消したキックが鳴り直す
                t.clips.retain(|c| c.param.as_deref() != Some("volume"));
            }
        }
        // ドロップの中だけを見るので、最後のドロップの終わりまで描く
        let pcm = render_until(&x, last_drop_end(s));
        let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        super::super::super::common::lowpass(&mono, 120.0)
    };
    let (k, b) = (only("kick", false), only("bass", true));
    let e = |x: &[f32], a: f64, z: f64| {
        let (a, z) = ((a * fpb) as usize, ((z * fpb) as usize).min(x.len()));
        x[a.min(z)..z]
            .iter()
            .map(|v| (*v as f64).powi(2))
            .sum::<f64>()
    };
    let (mut kt, mut bt, mut bh, mut kh) = (0.0, 0.0, 0.0, 0.0);
    for w in kicks.windows(2) {
        let (a, n) = (w[0], w[1]);
        if n - a < 0.75 || !drops.iter().any(|d| a >= d.0 && n <= d.1) {
            continue;
        }
        kt += e(&k, a + 0.5, n);
        bt += e(&b, a + 0.5, n);
        kh += e(&k, a, a + 0.25);
        bh += e(&b, a, a + 0.25);
    }
    let db = |x: f64, y: f64| 10.0 * (x.max(1e-12) / y.max(1e-12)).log10();
    (db(kt, bt), db(bh, kh))
}

/// ベースの候補ごとの低域 ([`low_overlap`]): seed 1〜80 に出るベースの音色 ([`track_timbres_fine`]) ごとに最初の `n` 曲を描画し、
/// 濁り (キックの尾 / ベース) が `mud` の範囲、頭のぶつかり (ベース / キック) が `clash` dB 以下。候補は `want` 種以上出る。
/// ベースの候補を足したジャンルは、専用のテストから呼ぶ
///
/// [`track_timbres_fine`]: crate::compose::fingerprint::track_timbres_fine
pub(super) fn bass_low_ends(
    g: Genre,
    n: usize,
    want: usize,
    mud: std::ops::RangeInclusive<f64>,
    clash: f64,
) {
    if skip_genre(g) {
        return;
    }
    // 音色 → (出た曲数, 描画する曲)
    let mut by: std::collections::BTreeMap<String, (usize, Vec<(u64, crate::score::Score)>)> =
        Default::default();
    for seed in 1..=80 {
        let s = generate(g, seed, &Options::default());
        let i = s.tracks.iter().position(|t| t.name == "bass").unwrap();
        let name = crate::compose::internals::fingerprint::track_timbres_fine(&s).swap_remove(i);
        let (count, v) = by.entry(name).or_default();
        *count += 1;
        if v.len() < n {
            v.push((seed, s));
        }
    }
    for (k, (count, _)) in &by {
        println!("{k}: {count} / 80 曲");
    }
    assert!(by.len() >= want, "ベースの音色 {:?}", by.keys());
    let res: Vec<(String, u64, (f64, f64))> = std::thread::scope(|sc| {
        let hs: Vec<_> = by
            .into_iter()
            .flat_map(|(k, (_, v))| v.into_iter().map(move |(seed, s)| (k.clone(), seed, s)))
            .map(|(k, seed, s)| crate::test_jobs::spawn(sc, move || (k, seed, low_overlap(&s))))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for (k, seed, (m, c)) in res {
        let line = format!("{k} seed {seed}: 濁り {m:.1} dB / ぶつかり {c:.1} dB");
        println!("{line}");
        if !mud.contains(&m) || c > clash {
            bad.push(line);
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// J-core の低域 (ガバキック・ブレイクのキックとベース。`low_overlap`): 6 曲で、裏の濁り (キックの尾の低域 / ベースの低域) が
/// +7 dB 以下 (キット bigroom の頃は +5〜+8 dB)、頭のぶつかり (ベース / キック) が -6 dB 以下
#[test]
fn jcore_low_end() {
    low_ends(Genre::JCore, 7.0, -6.0);
}

/// seed 1〜6 の低域 ([`low_overlap`]): 裏の濁りが `mud` dB 以下、頭のぶつかりが `clash` dB 以下
pub(super) fn low_ends(g: Genre, mud: f64, clash: f64) {
    if skip_genre(g) {
        return;
    }
    let res: Vec<(f64, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = (1..=6)
            .map(|seed| {
                crate::test_jobs::spawn(sc, move || {
                    low_overlap(&generate(g, seed, &Options::default()))
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for (seed, (m, c)) in (1..).zip(res) {
        let line = format!("seed {seed}: 濁り {m:.1} dB / ぶつかり {c:.1} dB");
        println!("{line}");
        if m > mud || c > clash {
            bad.push(line);
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
