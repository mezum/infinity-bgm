//! breakbeat-hardcore 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use super::happy_hardcore::Source;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 長調が主 (スケールの重みの短調 0.35 に余裕を見て)
    minor_max: 0.45,
    ..Limits::DEFAULT
};

/// 形 (20 曲、docs/genres/breakbeat-hardcore.md): 155〜165 BPM、2:00〜5:00、セットアップ 8 小節と 8 小節単位のセクション
/// (構成の雛形の 4 小節の行を除く)。
/// キックはキット hardcore、fm4 とスーパーソーを使わない。セットアップのキックはブレイクビーツの型に替えず (DJ の繋ぎ)、イントロ・アウトロは
/// ブレイクビーツ (構成の雛形の表。docs/genres/breakbeat-hardcore.md 12 章)。
/// 同じ seed で同じ譜面、書き出し → 読み込みで同じ
#[test]
fn breakbeat_hardcore_shape() {
    use crate::score::{Instrument, Score, SectionKind as K};
    use crate::synth::{DrumKit, Preset};
    let g = Genre::BreakbeatHardcore;
    let mut bad = vec![];
    for seed in 1..=20 {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(155.0..=165.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        // 4 小節は構成の雛形に 4 小節の行がある (型 1 のドラム・ビルド) ときだけ (docs/genres/breakbeat-hardcore.md 12 章)
        let four = super::super::common::tpl_four(g);
        if s.sections[0].bars != 8
            || s.sections
                .iter()
                .any(|x| x.bars % 8 != 0 && !(four && x.bars == 4))
        {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        for t in &s.tracks {
            match &t.inst {
                Instrument::Plugin(p) if p.kind.name() == "fm4" => {
                    bad.push(format!("{seed}: {} が fm4", t.name))
                }
                Instrument::Synth(p)
                    if matches!(p.preset, Some(Preset::Supersaw | Preset::HardSawStab)) =>
                {
                    bad.push(format!("{seed}: {} がスーパーソー", t.name))
                }
                Instrument::Drum(d) if t.name == "kick" && d.kit != DrumKit::Hardcore => {
                    bad.push(format!("{seed}: {} がキット {:?}", t.name, d.kit))
                }
                _ => {}
            }
        }
        let edges: Vec<_> = s.sections.iter().filter(|x| x.kind == K::Setup).collect();
        for c in s
            .tracks
            .iter()
            .filter(|t| t.name == "kick")
            .flat_map(|t| &t.clips)
        {
            if c.clip.starts_with("bh_brk")
                && edges
                    .iter()
                    .any(|x| (x.at..x.at + x.bars).contains(&c.at.bar))
            {
                bad.push(format!(
                    "{seed}: {} 小節のセットアップのキックがブレイクビーツ",
                    c.at.bar
                ));
            }
        }
        for x in s
            .sections
            .iter()
            .filter(|x| matches!(x.kind, K::Intro | K::Outro))
        {
            let brk = s
                .tracks
                .iter()
                .filter(|t| t.name == "kick")
                .flat_map(|t| &t.clips)
                .any(|c| c.clip.starts_with("bh_brk") && (x.at..x.at + x.bars).contains(&c.at.bar));
            if !brk {
                bad.push(format!("{seed}: {} のキックがブレイクビーツでない", x.name));
            }
        }
        let y = s.to_yaml().unwrap();
        let back = Score::from_yaml(&y).unwrap();
        if back != s || back.to_yaml().unwrap() != y {
            bad.push(format!("{seed}: 譜面の往復で変わる"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 年代で分けた 3 つのハードコア (docs/genres/happy-hardcore.md 12 章、ユーザーの仕様) が同じ指標で分かれる (30 曲ずつ。
/// `--nocapture` で表を出す)。ブレイクビーツのある曲: breakbeat-hardcore 9 割以上 > happy-hardcore 2〜4 割 > uk-hardcore 0。
/// サビが 4 つ打ちだけの小節: breakbeat-hardcore 1 割以下 (4 つ打ち + ブレイクの層は構成の雛形の 4 つ打ちのドロップの行の
/// 割合から ±0.15、残りはキックごとブレイクビーツ)、ほかの 2 つは 9 割以上。
/// ヴァースのキック: breakbeat-hardcore はブレイクビーツ (4 つ打ち 1 割以下)、happy-hardcore は 4 つ打ち (7 割以上)。
/// リード: スーパーソーの曲が breakbeat-hardcore 0・ほか 9 割以上、レイヴ・スタブの曲が uk-hardcore 0・ほか 9 割以上。
/// 長調系: uk-hardcore < breakbeat-hardcore < happy-hardcore。jcore (ヴァースのキックをブレイクビーツに替え、サビは後半だけ
/// 層を重ねる。docs/genres/j-core.md 2 章) とは、サビの「4 つ打ち + ブレイクの層」(jcore 5 割以下)・fm4 (breakbeat-hardcore 0)・
/// ヴァースのピアノ (jcore 2 割未満。breakbeat-hardcore は雛形のヴァースの行がピアノを抜くなら 1 割以下、抜かないなら 7 割以上) で分かれる
#[test]
fn hardcore_eras_apart() {
    let gs = [
        Genre::BreakbeatHardcore,
        Genre::HappyHardcore,
        Genre::UkHardcore,
        Genre::JCore,
    ];
    let ms: Vec<Source> = gs.iter().map(|&g| Source::of(g)).collect();
    for (g, m) in gs.iter().zip(&ms) {
        println!("{}", m.row(&format!("{g:?}")));
    }
    let f = Source::f;
    let (bh, hh, uk, jc) = (&ms[0], &ms[1], &ms[2], &ms[3]);
    let major = |m: &Source| f(m.major, m.songs);
    use crate::compose::form::{Role, Trick};
    let ts = Genre::BreakbeatHardcore.def().form_templates;
    let w: f64 = ts.iter().map(|t| t.weight).sum();
    let layer_want = ts
        .iter()
        .map(|t| {
            let d: Vec<_> = t.secs.iter().filter(|x| x.part == Part::Drop).collect();
            let four = d.iter().filter(|x| !x.has(Trick::Breaks)).count();
            t.weight * four as f64 / d.len().max(1) as f64
        })
        .sum::<f64>()
        / w;
    let verse_cut = ts
        .iter()
        .flat_map(|t| t.secs)
        .filter(|x| x.part == Part::Verse)
        .all(|x| x.plays.is_some_and(|p| !p.contains(&Role::Chords)));
    let checks = [
        ("ブレイクビーツの曲 bh", f(bh.brk_songs, bh.songs) >= 0.9),
        (
            "ブレイクビーツの曲 hh",
            (0.2..=0.4).contains(&f(hh.brk_songs, hh.songs)),
        ),
        ("ブレイクビーツの曲 uk", uk.brk_songs == 0),
        (
            "サビが 4 つ打ちだけ bh",
            f(bh.drop_pure, bh.drop_bars) <= 0.1,
        ),
        (
            "サビが 4 つ打ちだけ hh",
            f(hh.drop_pure, hh.drop_bars) >= 0.9,
        ),
        (
            "サビが 4 つ打ちだけ uk",
            f(uk.drop_pure, uk.drop_bars) >= 0.9,
        ),
        // サビの 4 つ打ち + ブレイクの層は、構成の雛形でブレイクビーツにしない (`Trick::Breaks` の無い) ドロップの行の
        // 割合 (型 2 の約 2 割) から ±0.15。型 1 のサビはキックごとブレイクビーツ (docs/genres/breakbeat-hardcore.md 12 章)
        (
            "サビの 4 つ打ち + 層 bh",
            (f(bh.drop_layer, bh.drop_bars) - layer_want).abs() <= 0.15,
        ),
        (
            "ヴァースのキック bh",
            f(bh.verse_four, bh.verse_bars) <= 0.1,
        ),
        (
            "ヴァースのキック hh",
            f(hh.verse_four, hh.verse_bars) >= 0.7,
        ),
        ("スーパーソー bh", bh.saw_songs == 0),
        ("スーパーソー hh", f(hh.saw_songs, hh.songs) >= 0.9),
        ("スーパーソー uk", f(uk.saw_songs, uk.songs) >= 0.9),
        ("レイヴ・スタブ bh", f(bh.rave_songs, bh.songs) >= 0.9),
        ("レイヴ・スタブ hh", f(hh.rave_songs, hh.songs) >= 0.9),
        ("レイヴ・スタブ uk", uk.rave_songs == 0),
        ("長調系", major(uk) < major(bh) && major(bh) < major(hh)),
        (
            "jcore のサビの 4 つ打ち + 層",
            f(jc.drop_layer, jc.drop_bars) <= 0.5,
        ),
        ("fm4 bh", bh.fm_songs == 0),
        // ヴァースの行がどれもピアノ (和音) を抜く雛形 (サブ & ドラム・ストリップ・ブレイクビーツ・セクション) は 1 割以下
        (
            "ヴァースのピアノ bh",
            if verse_cut {
                f(bh.verse_pno, bh.verse_bars) <= 0.1
            } else {
                f(bh.verse_pno, bh.verse_bars) >= 0.7
            },
        ),
        (
            "ヴァースのピアノ jcore",
            f(jc.verse_pno, jc.verse_bars) < 0.2,
        ),
        ("1 拍目の着地 bh", f(bh.pno_head, bh.pno_bars) >= 0.95),
        ("2 小節のループ bh", f(bh.two_bar, bh.groups) >= 0.9),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}");
}
