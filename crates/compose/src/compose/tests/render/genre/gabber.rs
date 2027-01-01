//! gabber の曲全体の音量と、低域のキックの割合 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// ガバの曲全体の音量: seed 1〜12 を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く
/// (-1.3 dBFS 以上。キック・ロールのビルドだけの曲は -1.6)、モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn gabber_loudness() {
    loudness(
        Genre::Gabber,
        1..=12,
        Loud {
            // 構成の雛形でビルドがどれもクラップ・スネアを抜く曲 (型 1 のキック・ロール。docs/genres/gabber.md 14 章) は -1.6 dBFS
            // から: 以前の曲の天井はスネアロールとライザーで膨らむ 8〜16 小節のビルドの終わりで届いていた (seed 3 は以前 -1.00、
            // キック・ロールの 4 小節のビルドで -1.46)
            peak_min: |seed| {
                let p = plan_for(Genre::Gabber.def(), seed, &Options::default());
                let builds: Vec<usize> = (0..p.secs.len())
                    .filter(|&i| p.secs[i].part == Part::Build)
                    .collect();
                let kick_roll =
                    !builds.is_empty() && builds.iter().all(|&i| tpl_cuts(&p, i, form::Role::Clap));
                if kick_roll { -1.6 } else { -1.3 }
            },
            ..LOUD
        },
    );
}

/// 低域 (120 Hz 未満) のうちキックが占める割合: キックの系統 (kick・gap_kick・rev_kick) の音量を 0 にして描画し直し、`1 - 外したときの低域のエネルギー / 全体の低域`
/// (マスターを 12 dB 下げ、マスターのコンプ・リミッタの利得の変化を除く)。
/// seed 1・2 の平均で、gabber が jcore・happy-hardcore より大きい (キックの尾がベースを兼ねる)
#[test]
fn gabber_kick_low_share() {
    if skip_genre(Genre::Gabber) {
        return;
    }
    let low = |s: &crate::score::Score| {
        crate::test_jobs::with_slot(|| {
            let pcm = crate::render(s).unwrap().pcm;
            let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
            lowpass(&mono, 120.0)
                .iter()
                .map(|v| (*v as f64).powi(2))
                .sum::<f64>()
        })
    };
    let gs = [Genre::Gabber, Genre::JCore, Genre::HappyHardcore];
    let shares: Vec<f64> =
        std::thread::scope(|sc| {
            let hs: Vec<_> =
                gs.iter()
                    .flat_map(|&g| [(g, 1u64), (g, 2)])
                    .map(|(g, seed)| {
                        sc.spawn(move || {
                            // マスターを 12 dB 下げて、コンプとリミッタが掛からない (線形の和の) 状態で比べる
                            let mut s = generate(g, seed, &Options::default());
                            s.master.volume *= 0.25;
                            // キックの系統 (キック・ギャップのキック・リバースキック) の音量だけ 0 に (サイドチェインの検出元としては残す)
                            let mut dry = s.clone();
                            for t in dry.tracks.iter_mut().filter(|t| {
                                ["kick", "gap_kick", "rev_kick"].contains(&t.name.as_str())
                            }) {
                                // 音量のオートメーション (ビルドのフェード) も外す
                                t.volume = 0.0;
                                t.clips.retain(|c| c.param.as_deref() != Some("volume"));
                            }
                            1.0 - low(&dry) / low(&s).max(1e-20)
                        })
                    })
                    .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
    let share: Vec<f64> = shares.chunks(2).map(|v| (v[0] + v[1]) / 2.0).collect();
    for (g, x) in gs.iter().zip(&share) {
        println!("{g:?}: 低域のキックの割合 {x:.2}");
    }
    assert!(
        share[0] > share[1].max(share[2]),
        "低域のキックの割合 {share:?}"
    );
}

/// ベースの候補ごとの低域
#[test]
fn gabber_bass_low_ends() {
    super::jcore::bass_low_ends(Genre::Gabber, 2, 5, 10.0..=f64::MAX, -6.0);
}

/// ハードコアの歪みは音色の側に付く (docs/genres/uk-hardcore.md 22 章・gabber.md 18 章): seed 1・3 の歪みの成分 ([`grit`]) が狙いの範囲。
/// uk-hardcore はキックとベースだけで、主旋律は歪ませない
#[test]
fn hardcore_grit() {
    let want: [(Genre, &str, std::ops::Range<f64>); 6] = [
        (Genre::UkHardcore, "kick", -7.0..-4.0),
        (Genre::UkHardcore, "bass", -7.0..-3.0),
        (Genre::UkHardcore, "lead", f64::MIN..-20.0),
        (Genre::Gabber, "kick", -6.5..-3.5),
        (Genre::Gabber, "bass", -5.0..-1.5),
        (Genre::Gabber, "lead", -6.0..-3.0),
    ];
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = want
            .iter()
            .filter(|x| !skip_genre(x.0))
            .flat_map(|x| [(x, 1), (x, 3)])
            .map(|((g, t, r), seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let v = grit(&generate(*g, seed, &Options::default()), t);
                    let line = format!("{g:?} {seed} {t}: 歪みの成分 {v:.1} dB");
                    println!("{line}");
                    (!r.contains(&v)).then_some(line)
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
