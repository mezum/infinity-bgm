//! 連続再生の選び直し ([`Endless`]、docs/variety.md 10 章) の回帰テストと、その模擬 (描画なしで曲順だけ回す)

use crate::compose::public::*;
use crate::score::Score;
use std::time::Instant;

/// 連続再生の模擬の結果
pub(super) struct Run {
    pub fps: Vec<Fingerprint>,
    pub titles: Vec<String>,
    pub rerolls: Vec<usize>,
    /// 作曲 (選び直しを含む) の合計と最大 (1 曲あたり、秒)
    pub secs: f64,
    pub max_secs: f64,
}

/// `seed` から `n` 曲続けて作る (前の曲に重ねる繋ぎ = [`After::of`])。`max_rerolls` = 0 は選び直さない
pub(super) fn simulate(seed: u64, genres: &[Genre], n: usize, max_rerolls: usize) -> Run {
    let mut e = Endless::new(seed);
    e.max_rerolls = max_rerolls;
    let mut after: Option<After> = None;
    let mut r = Run {
        fps: vec![],
        titles: vec![],
        rerolls: vec![],
        secs: 0.0,
        max_secs: 0.0,
    };
    for _ in 0..n {
        let t = Instant::now();
        let ids: Vec<_> = genres.iter().map(|g| g.id()).collect();
        let s = e.next(&ids, after.as_ref(), None);
        let dt = t.elapsed().as_secs_f64();
        r.secs += dt;
        r.max_secs = r.max_secs.max(dt);
        r.fps.push(Fingerprint::of(&s));
        r.titles.push(s.title.clone());
        r.rerolls.push(e.rerolls);
        after = Some(After::of(&s));
    }
    r
}

/// 直近 [`REROLL_RECENT`] 曲に同じ値の曲がある割合 (2 曲目以降)
pub(super) fn recent_rate(fps: &[Fingerprint], key: impl Fn(&Fingerprint) -> &str) -> f64 {
    let hit = (1..fps.len())
        .filter(|&i| {
            fps[i.saturating_sub(REROLL_RECENT)..i]
                .iter()
                .any(|r| key(r) == key(&fps[i]))
        })
        .count();
    hit as f64 / (fps.len() - 1).max(1) as f64
}

/// ドラムの型が直近の曲と同じ割合。選び直しが比べる範囲 ([`drums_recent`]: チップチューンは比べない、ユーロビートは
/// 直近 2 曲) だけを数える (おまかせの並びにそれらのジャンルが多いと、選び直しが効かない一致で割合が決まってしまう)
fn drums_rate(fps: &[Fingerprint]) -> f64 {
    let hit = (1..fps.len())
        .filter(|&i| {
            let n = crate::compose::internals::fingerprint::drums_recent(fps[i].genre)
                .min(REROLL_RECENT);
            fps[i.saturating_sub(n)..i]
                .iter()
                .any(|r| r.drums == fps[i].drums)
        })
        .count();
    hit as f64 / (fps.len() - 1).max(1) as f64
}

/// 各曲の、直近 [`REROLL_RECENT`] 曲との一致度の最大 (2 曲目以降)
pub(super) fn recent_sims(fps: &[Fingerprint]) -> Vec<f64> {
    (1..fps.len())
        .map(|i| fps[i].closeness(&fps[i.saturating_sub(REROLL_RECENT)..i]).1)
        .collect()
}

/// 選び直すと直近の曲と同じ主旋律の音色・ドラムの型・進行が減り、選び直しの平均は上限よりずっと少ない
/// (ジャンル固定 house・おまかせ、30 曲)
#[test]
fn reroll_avoids_recent_sameness() {
    for genres in [&[Genre::PianoHouse][..], &[]] {
        let off = simulate(5, genres, 30, 0);
        let on = simulate(5, genres, 30, REROLL_TRIES - 1);
        let rate = |r: &Run| {
            recent_rate(&r.fps, |f| &f.lead) + drums_rate(&r.fps) + recent_rate(&r.fps, |f| &f.prog)
        };
        assert!(
            // おまかせはジャンルの上限 (GENRE_CAP) だけで 0 になることがある
            rate(&on) <= rate(&off) * 0.2,
            "{genres:?}: {} → {}",
            rate(&off),
            rate(&on)
        );
        assert!(off.rerolls.iter().all(|&k| k == 0));
        let mean = on.rerolls.iter().sum::<usize>() as f64 / on.rerolls.len() as f64;
        assert!(mean <= 2.0, "{genres:?}: 選び直しの平均 {mean:.2}");
        // 1 曲目は直近の曲が無いので選び直さない (同じ seed で従来と同じ曲から始まる)
        assert_eq!(on.rerolls[0], 0);
        assert_eq!(on.titles[0], off.titles[0]);
    }
}

/// 同じ開始 seed・同じ呼び出し列なら選び直しを含めて同じ曲順。[`Endless::note`] で知らせた曲も避ける
#[test]
fn reroll_is_deterministic() {
    let a = simulate(11, &[Genre::PeakTime], 8, REROLL_TRIES - 1);
    let b = simulate(11, &[Genre::PeakTime], 8, REROLL_TRIES - 1);
    assert_eq!(a.titles, b.titles);
    assert_eq!(a.rerolls, b.rerolls);
    // 知らせた曲 (再開した曲) と同じ主旋律の音色・ドラムの型・進行は、選び直せる限り避ける
    let s = generate(Genre::PeakTime, 3, &Options::default());
    let mut e = Endless::new(11);
    e.note(&s);
    let f = Fingerprint::of(&s);
    let next = Fingerprint::of(&e.next(&[Genre::PeakTime.id()], Some(&After::of(&s)), None));
    assert!(e.rerolls > 0 || next.closeness(std::slice::from_ref(&f)).0 == 0);
    assert!(next.closeness(std::slice::from_ref(&f)).0 == 0 || e.rerolls == REROLL_TRIES - 1);
}

/// `generate` は選び直さない (同じ seed で同じ譜面)。指紋は同じ譜面から同じ値で、自分との一致度は 1
#[test]
fn fingerprint_is_a_pure_function_of_the_score() {
    let a = generate(Genre::Uplifting, 42, &Options::default());
    let b = generate(Genre::Uplifting, 42, &Options::default());
    assert_eq!(a.to_yaml().unwrap(), b.to_yaml().unwrap());
    let f = Fingerprint::of(&a);
    assert_eq!(f, Fingerprint::of(&b));
    assert_eq!(f.similarity(&f), 1.0);
    assert!(f.lead.starts_with("lead "), "{}", f.lead);
    assert!(!f.drums.is_empty() && !f.kit.is_empty() && !f.prog.is_empty());
    // YAML を読み直しても同じ指紋 (再開した曲・譜面ファイルの曲を知らせるとき)
    let y = Score::from_yaml(&a.to_yaml().unwrap()).unwrap();
    assert_eq!(Fingerprint::of(&y), f);
}
