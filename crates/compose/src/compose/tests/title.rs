//! 曲名の回帰テスト

use crate::compose::internals::*;
use crate::compose::public::*;
use crate::score::Scale;
use std::collections::BTreeSet;

/// 連続再生の 1000 曲の曲名と、その集計 (曲名の重複率、最頻の単語の割合、レース系の単語を含む割合、型の数)
pub(super) fn title_stats(n: usize) -> (Vec<String>, f64, (String, f64), f64) {
    use std::collections::BTreeMap;
    let mut next = endless(2026);
    let titles: Vec<String> = (0..n).map(|_| next(&[], None, None).title).collect();
    let uniq: BTreeSet<&String> = titles.iter().collect();
    let dup = 1.0 - uniq.len() as f64 / n as f64;
    let mut words: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0;
    for t in &titles {
        for w in title::words(t) {
            *words.entry(w).or_default() += 1;
            total += 1;
        }
    }
    let top = words.iter().max_by_key(|x| x.1).unwrap();
    let top = (top.0.clone(), *top.1 as f64 / total as f64);
    // レース系: レースのテーマにしか無い単語
    let of = |race: bool| -> BTreeSet<String> {
        title::vocab()
            .iter()
            .filter(|w| (w.theme == "race") == race)
            .flat_map(|w| title::words(w.text))
            .collect()
    };
    let others = of(false);
    let race: BTreeSet<String> = of(true)
        .into_iter()
        .filter(|w| !others.contains(w))
        .collect();
    let race = titles
        .iter()
        .filter(|t| title::words(t).iter().any(|w| race.contains(w)))
        .count() as f64
        / n as f64;
    (titles, dup, top, race)
}

/// 曲名 (1000 曲の連続再生): 重複 5% 以下、最頻の単語が全単語の 2% 以下、レース系の単語を含む曲名 15% 以下、
/// 直近 4 曲と単語が被らない、実在の作品名・不適切な語が無い。`--title` は優先
#[test]
fn title_variety() {
    let (titles, dup, top, race) = title_stats(1000);
    println!("重複 {dup:.3} 最頻の単語 {top:?} レース系 {race:.3}");
    assert!(dup <= 0.05, "{dup}");
    assert!(top.1 <= 0.02, "{top:?}");
    assert!(race <= 0.15, "{race}");
    for (i, t) in titles.iter().enumerate() {
        let ws = title::words(t);
        for p in &titles[i.saturating_sub(4)..i] {
            assert!(!title::words(p).iter().any(|w| ws.contains(w)), "{p} / {t}");
        }
        let lower = t.to_ascii_lowercase();
        const BAD: &[&str] = &[
            "kill", "blood", "death", "dead", "gun", "war", "hell", "drug", "sex", "nazi", "hate",
            "slave", "terror", "bomb", "murder", "suicide", "demon", "satan", "drunk", "weed",
            "porn", "gore",
        ];
        // 不適切な語は単語の一致 (warm の war などを誤検出しない)、作品名は部分一致
        assert!(
            !ws.iter()
                .any(|w| BAD.iter().any(|b| w.trim_end_matches('s') == *b))
                && !title::BLOCKED.iter().any(|b| lower.contains(b)),
            "{t}"
        );
    }
    let opts = Options {
        title: Some("Fixed".into()),
        ..Options::default()
    };
    assert_eq!(generate(Genre::PianoHouse, 5, &opts).title, "Fixed");
}

/// 曲名と曲の明暗: 長調の曲の曲名に暗い語が無く、短調の曲の曲名に明るい語が無い。勢いのある曲に穏やかな語、
/// 穏やかな曲に勢いのある語も無い。曲名は曲の中身を変えない (曲名を固定しても曲は同じ)
#[test]
fn title_matches_mood() {
    // ジャンルごとに並列。返すのは (長調, 短調) の曲数
    let check = |g: Genre| {
        let (mut major, mut minor) = (0, 0);
        for seed in 0..40 {
            let s = generate(g, seed, &Options::default());
            let (t, parts) = title::make_parts(&s, crate::GenreDef::of_score(&s), &[], &[]);
            assert_eq!(t, s.title);
            let feel = title::Feel::of(&s, crate::GenreDef::of_score(&s));
            let sc = s.key[0].scale;
            for w in &parts {
                match sc {
                    Scale::Major => assert!(w.mood >= 0, "{g:?} {seed} {sc:?} {t}"),
                    Scale::Minor => assert!(w.mood <= 0, "{g:?} {seed} {sc:?} {t}"),
                    _ => {}
                }
                assert!(
                    w.energy as i32 * feel.energy >= 0,
                    "{g:?} {seed} {feel:?} {t}"
                );
            }
            major += (sc == Scale::Major) as usize;
            minor += (sc == Scale::Minor) as usize;
            if seed % 10 == 0 {
                let opts = Options {
                    title: Some("Fixed".into()),
                    ..Options::default()
                };
                let mut f = generate(g, seed, &opts);
                f.title = s.title.clone();
                assert!(f == s, "{g:?} {seed}");
            }
        }
        (major, minor)
    };
    let (mut major, mut minor) = (0, 0);
    std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .iter()
            .map(|&g| crate::test_jobs::spawn(sc, move || check(g)))
            .collect();
        for h in hs {
            let (a, b) = h.join().unwrap();
            major += a;
            minor += b;
        }
    });
    assert!(major >= 40 && minor >= 40, "{major} {minor}");
}
