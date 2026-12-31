//! 構成・セクション・DJ の繋ぎに関わる作曲の回帰テスト (YAML 往復、テンポ、4 / 8 小節グリッド、構成の種類と長さ、イントロ / アウトロ / セットアップ、エネルギーカーブ、前の曲に合わせた作曲)

use super::common::*;
use crate::compose::internals::*;
use crate::compose::public::*;
use crate::score::{Clip, Follow, KeyChange, Placement, Pos, Score, SectionKind, Token, Track};
use std::collections::BTreeSet;

/// アウトロの小節数が 4 の倍数で、曲はその後ろに終わりの小節 (`ending::TAIL`) だけ続き、終わりの合図 (クラッシュの
/// 最後の 1 発) がアウトロの次の小節の頭 (4 小節の塊の頭) に来る (docs/endings.md 4.1)
#[test]
fn outro_ends_on_phrase() {
    for g in heavy_genres() {
        for seed in 1..=5 {
            let s = generate(g, seed, &Options::default());
            let o = s.sections.last().unwrap();
            let next = o.at + o.bars;
            assert_eq!(o.kind, SectionKind::Outro, "{g:?} {seed}");
            assert_eq!(o.bars % 4, 0, "{g:?} {seed}: アウトロ {} 小節", o.bars);
            assert_eq!(next % 4, 1, "{g:?} {seed}: アウトロの次の小節 {next}");
            assert_eq!(s.bars, next - 1 + ending::TAIL, "{g:?} {seed}");
            let hit = s
                .tracks
                .iter()
                .filter(|t| t.name == "crash")
                .flat_map(|t| &t.clips)
                .filter(|c| c.param.is_none())
                .map(|c| c.at)
                .next_back();
            assert_eq!(hit, Some(Pos::bar(next)), "{g:?} {seed}: 合図の位置");
        }
    }
}

/// 生成 → YAML → 再読込が一致し、構成が要件を満たす
#[test]
fn generate_roundtrip_and_structure() {
    for g in heavy_genres() {
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let y = s.to_yaml().unwrap();
            let back = Score::from_yaml(&y).unwrap_or_else(|e| panic!("{g:?} {seed}: {e}"));
            assert_eq!(back, s, "{g:?} {seed}: YAML 往復で変わった");
            // 決定的
            assert_eq!(generate(g, seed, &Options::default()), s);
            let bpm = s.tempo[0].bpm;
            let (lo, hi) = bpm_range(g);
            assert!((lo..=hi).contains(&bpm), "{g:?} {seed}: bpm {bpm}");
            let secs = s.bars as f64 * 240.0 / bpm;
            assert!((120.0..=300.0).contains(&secs), "{g:?} {seed}: {secs} 秒");
            // DJ 用の setup (8 小節。雛形の `Trick::Setup` の型は宣言の長さか無し) / outro が先頭と末尾にあり、
            // セクションが隙間なく並ぶ
            let first = &s.sections[0];
            let last = s.sections.last().unwrap();
            match setup_len(g, seed) {
                0 => assert_eq!((first.kind, first.at), (SectionKind::Intro, 1)),
                n => assert_eq!(
                    (first.kind, first.at, first.bars, first.name.as_str()),
                    (SectionKind::Setup, 1, n, "setup")
                ),
            }
            assert_eq!(last.kind, SectionKind::Outro);
            assert!((4..=16).contains(&last.bars));
            // アウトロの後ろは終わりの小節 (どのセクションにも入らない。outro_ends_on_phrase)
            assert_eq!(last.at + last.bars - 1 + ending::TAIL, s.bars);
            for w in s.sections.windows(2) {
                assert_eq!(w[0].at + w[0].bars, w[1].at);
            }
            // intro の頭からキックが鳴る (ビートが明確)。セットアップを続く行に合わせてキックを抜くジャンル (`setup_follow`。
            // issue #7〜#9・#15) は除く
            let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
            if !form::setup_cuts(
                &plan_for(g.def(), seed, &Options::default()),
                form::Role::Kick,
            ) {
                assert_eq!(kick.clips[0].at, Pos::START);
            }
            // clip の使い回し: 配置数に比べて clip が少なく、巨大な clip が無い
            let placements: usize = s.tracks.iter().map(|t| t.clips.len()).sum();
            assert!(s.clips.len() < placements, "{g:?} {seed}");
            for (name, c) in &s.clips {
                if c.notes.is_some() {
                    assert!(
                        c.len() <= 32.0 + 2.0,
                        "{g:?} {seed}: clip {name} が長すぎる"
                    );
                }
            }
            assert!(
                s.tracks
                    .iter()
                    .flat_map(|t| &t.clips)
                    .any(|p| matches!(p.follow, Follow::Chord | Follow::ChordNear))
            );
            assert!(
                s.tracks
                    .iter()
                    .flat_map(|t| &t.clips)
                    .any(|p| p.follow == Follow::Root)
            );
        }
    }
}

#[test]
fn bpm_option_and_genre_parse() {
    let s = generate(
        Genre::Uplifting,
        7,
        &Options {
            bpm: Some(150.0),
            title: Some("t".into()),
            after: None,
            avoid_words: vec![],
            avoid_titles: vec![],
            mood: None,
        },
    );
    assert_eq!(s.tempo[0].bpm, 150.0);
    assert_eq!(s.title, "t");
    assert_eq!("euro-beat".parse::<Genre>(), Ok(Genre::Eurobeat));
    assert!("polka".parse::<Genre>().is_err());
}

/// 展開 (セクション・パートの入りと抜け・メロディの入り・転調・コード進行の切り替え) が 4 小節グリッド
/// (1, 5, 9, … 小節目の頭) に乗っている。展開の直前を飾る要素 (フィル・スネアロール・ライザー・
/// キックを止める 1 小節・ディレイを投げる 1 小節・曲の最後の 1 発) と、アウフタクト (配置位置より前に
/// 鳴る pickup)、チップチューンのエコー (3 ステップ遅れの写し) は除く
#[test]
fn four_bar_grid() {
    let on_grid = |beat: f64| (beat / 16.0 - (beat / 16.0).round()).abs() < 1e-9;
    let mut bad = vec![];
    for g in heavy_genres() {
        for seed in SEEDS.iter().copied().chain(100..120) {
            let s = generate(g, seed, &Options::default());
            let id = format!("{g:?} {seed}");
            // アウトロの終わりの小節 (その後ろは終わりの合図と余韻の ending::TAIL 小節)。4 小節のセクション (雛形の宣言。
            // docs/form_per_genre.md 9 章) の分を除いて 8 の倍数
            let end = s.bars - ending::TAIL;
            let fours = s.sections.iter().filter(|x| x.bars == 4).count() as u32;
            assert_eq!(
                (end - 4 * fours) % 8,
                0,
                "{id}: アウトロの終わり {end} 小節"
            );
            for sec in &s.sections {
                if (sec.at - 1) % 4 != 0 || sec.bars % 4 != 0 {
                    bad.push(format!(
                        "{id}: section {} at {} bars {}",
                        sec.name, sec.at, sec.bars
                    ));
                }
            }
            for k in &s.key {
                if !on_grid(beat_of(k.at)) {
                    bad.push(format!("{id}: 転調 {:?}", k.at));
                }
            }
            for c in &s.chords {
                if (c.at - 1) % 4 != 0 {
                    bad.push(format!("{id}: コード進行 at {}", c.at));
                }
            }
            assert!(s.tempo.len() == 1 && s.meter.len() == 1);
            for t in &s.tracks {
                // 配置を時刻順に並べ、隙間なく続く配置をまとめた「連なり」の頭と終わりを見る
                // (頭, 終わり, 1 発だけの打撃 = 終わりを見ない)
                let mut runs: Vec<(f64, f64, bool)> = vec![];
                let mut ps: Vec<&Placement> = t.clips.iter().collect();
                ps.sort_by(|a, b| beat_of(a.at).total_cmp(&beat_of(b.at)));
                for p in ps {
                    let clip = &s.clips[&p.clip];
                    let mut at = beat_of(p.at);
                    if let Some(param) = &p.param {
                        // ディレイの投げとギャップ (セクションの最後の小節) のオートメーションは小節単位。
                        // ダブステップのコードの飛ばし (`dub_throw_*`) は 4 小節の区切りの最後の小節の後半で上げ、
                        // 次の区切りの頭 (格子の上) の hold で戻す 4 小節目の中の装飾
                        // リバーブスロー (`throw_*`、transition::throws) はドロップの最後の 1 音の頭から次のセクションの 1 小節目まで
                        let throw = p.clip.starts_with("delay_throw")
                            || p.clip.starts_with("throw_")
                            || (p.clip.starts_with("dub_throw_") && on_grid(at + 4.0))
                            // 刻んだオケヒの合いの手のリリース (parts/orch_chop.rs) は区切りの最後の小節の中で元に戻す
                            || (p.clip.starts_with("orch_choke") && on_grid(at + 4.0))
                            // テープストップ (sound/tape.rs) はドロップの直前の 2 小節の中で始まる
                            || (p.clip.starts_with("tape_")
                                && (1..=8).any(|i| on_grid(at + i as f64)))
                            // future-bass のピアノは、ビルドのロールが 32 分に詰まった拍 (最後の 2 小節の中) でリリースを切る
                            || (g == Genre::FutureBass
                                && t.name == "keys"
                                && ["damper", "bright", "fx.delay.mix", "send.echo"].contains(&param.as_str())
                                && (1..=8).any(|i| on_grid(at + i as f64)));
                        if !throw && !p.clip.starts_with("gap_") && !on_grid(at) {
                            bad.push(format!("{id}: {} の {param} が {:?}", t.name, p.at));
                        }
                        continue;
                    }
                    // ハモリ (主旋律の数音に重ねた音)・下支え (主旋律の下の和音の音)・分散和音はリードの配置に重ねた飾り
                    if stats::is_harm(&p.clip)
                        || stats::is_under(&p.clip)
                        || stats::is_spread(&p.clip)
                    {
                        continue;
                    }
                    let deco = p.clip.starts_with("fill")
                        || p.clip.starts_with("roll")
                        || p.clip.starts_with("riser")
                        // 変わり目の FX (リバースシンバル・インパクト等、transition.rs)
                        || p.clip.starts_with("fx_")
                        // ギャップのフィル (form.rs)
                        || p.clip.starts_with("gap_fill")
                        || p.clip == "four_stop"
                        // 転調の直前の小節のベース (ビルドの後半・落ちサビ、transition.rs)・ユーロビートのキメ
                        || p.clip == "mod_bass"
                        || p.clip.ends_with("kime")
                        // アウトロの最後の小節のキメと、その次の小節の終わりの合図 (アウトロの終わり方)
                        || (p.at.bar >= end
                            && (p.clip.ends_with("hit") || p.clip.ends_with("kime")));
                    if t.name == "pulse2" && p.at.beat != 1.0 {
                        at -= 0.75; // エコー
                    }
                    let end = at + p.loops as f64 * clip.body_len();
                    match runs.last_mut() {
                        Some(r) if (r.1 - at).abs() < 1e-9 => r.1 = end,
                        _ if deco => {}
                        _ => runs.push((at, end, p.clip.ends_with("hit"))),
                    }
                }
                // 4 小節のセクション (雛形の宣言) は真ん中 (2 小節目の終わり) でも切り替える (ビルドの後半のハット・前半のベース)
                let mid = |x: f64| {
                    s.sections
                        .iter()
                        .any(|y| y.bars == 4 && ((y.at - 1) as f64 * 4.0 + 8.0 - x).abs() < 1e-9)
                };
                let on = |x: f64| on_grid(x) || mid(x);
                for (a, e, oneshot) in runs {
                    // 抜けは展開の 1 小節前 (ドロップ前のブレイク・キメ) までと、アウトロの最後の 2 小節 (アウトロの
                    // 終わり方) では許す
                    let tail = e >= (end as f64 - 2.0) * 4.0 - 1e-9;
                    if !on(a) || !(oneshot || tail || on(e) || on(e + 4.0)) {
                        bad.push(format!(
                            "{id}: {} の連なり {}〜{} 小節",
                            t.name,
                            a / 4.0 + 1.0,
                            e / 4.0 + 1.0
                        ));
                    }
                }
            }
        }
    }
    let n = bad.len();
    bad.truncate(40);
    assert!(n == 0, "{n} 件\n{}", bad.join("\n"));
}

/// 曲構成の種類と長さ (docs/structure.md): 60 シードでジャンルごとに 15 種以上 (雛形のジャンルは宣言の組み合わせの 3/4 まで) の並びが出て、変奏 (ギャップ・
/// 引き算) も付く。長さは 2〜5 分の間にばらつく (最短が 2:30 未満、最長が 4:00 超)。先頭はセットアップ
/// 8 小節、イントロは無いか 8 / 16 小節 (3 通りとも出る)、アウトロは 8 か 16 小節、セクションは 8 / 16 / 32 小節
#[test]
fn forms_variety_and_length() {
    let mut durs = vec![];
    let mut vars = BTreeSet::new();
    for g in GENRES {
        let mut kinds = BTreeSet::new();
        for seed in 1..=60 {
            let p = plan_for(g.def(), seed, &Options::default());
            let v: Vec<(Part, u32)> = p.secs.iter().map(|s| (s.part, s.bars)).collect();
            // セットアップを省く型 (`Trick::Setup(0)`) はイントロから
            let body = match setup_len(g, seed) {
                0 => &v[..],
                n => {
                    assert_eq!(v[0], (Setup, n), "{g:?} {seed}: {v:?}");
                    &v[1..]
                }
            };
            assert!(body[1..].iter().all(|x| !matches!(x.0, Setup | Intro)));
            assert!(
                matches!(v.last(), Some((Outro, 8 | 16))),
                "{g:?} {seed}: {v:?}"
            );
            // 4 小節は雛形で宣言したジャンルだけ (docs/form_per_genre.md 9 章)
            assert!(
                v.iter()
                    .all(|x| [8, 16, 32].contains(&x.1) || (x.1 == 4 && tpl_four(g))),
                "{v:?}"
            );
            vars.extend(
                p.secs
                    .iter()
                    .map(|s| format!("{:?}", s.var).chars().take(3).collect::<String>()),
            );
            kinds.insert(v);
            // 曲の長さはアウトロの後ろの終わりの小節も含める
            let d = (p.bars + ending::TAIL) as f64 * 240.0 / p.bpm;
            assert!((120.0..=300.0).contains(&d), "{g:?} {seed}: {d} 秒");
            durs.push(d);
        }
        // 雛形のジャンルは、宣言 (型の重み × 行の小節数の割合) から 60 曲で出る並びの数の期待値の 3/4 まで下げる (表の型が少なく
        // 候補の偏るジャンル: deep-house・acid-house・french-house は 4〜8 通り、tech-house は型 2 の 2 割の候補。
        // docs/form_per_genre.md 13 章)
        let ts = g.def().form_templates;
        let total: f64 = ts.iter().map(|t| t.weight).sum();
        let mut expect = 0.0;
        for t in ts {
            let mut ps = vec![t.weight / total];
            for x in t.secs {
                ps = ps
                    .iter()
                    .flat_map(|p| x.bars.iter().map(move |b| p * b.1))
                    .collect();
            }
            expect += ps.iter().map(|p| 1.0 - (1.0 - p).powi(60)).sum::<f64>();
        }
        let likely = (expect * 0.75) as usize;
        // 雛形のジャンルは、宣言した小節数の組み合わせのうちいちばん遅いテンポで 2:00〜5:00 に入るもの (どのテンポの曲でも
        // 引ける組) の数 (15 まで) を求める (piano-house の表は小節数がほぼ 1 つずつで、長い組は速い曲でしか入らない。
        // docs/form_per_genre.md 12 章)
        let d = g.def();
        assert!(!d.form_templates.is_empty(), "{g:?}: 構成の雛形が無い");
        let want = {
            let bpm = d.bpm.0;
            let fits = |t: &form::FormTemplate| {
                let mut sums = vec![8 + ending::TAIL];
                for r in t.secs {
                    sums = sums
                        .iter()
                        .flat_map(|x| r.bars.iter().map(move |b| x + b.0))
                        .collect();
                }
                sums.iter()
                    .filter(|&&n| (120.0..=300.0).contains(&(n as f64 * 240.0 / bpm)))
                    .count()
            };
            // 宣言の期待値 (上) とのどちらか小さいほう (deep-house・french-house・acid-house・tech-house は候補の割合が偏る)
            d.form_templates
                .iter()
                .map(fits)
                .sum::<usize>()
                .min(15)
                .min(likely)
        };
        println!("{g:?}: 構成 {} 種 (下限 {want})", kinds.len());
        assert!(kinds.len() >= want, "{g:?}: 構成 {} 種", kinds.len());
    }
    // フェイクドロップ (Fake) は雛形に無い (雛形の無いジャンルだけ。`data_genre_forms`)。本物のドロップのハーフタイムは廃止
    // (docs/structure.md 3.10)
    assert!(vars.iter().eq(["Gap", "Pla", "Str"]), "変奏の種類 {vars:?}");
    let (lo, hi) = durs
        .iter()
        .fold((f64::MAX, 0f64), |(a, b), &d| (a.min(d), b.max(d)));
    println!("長さ {lo:.0}〜{hi:.0} 秒");
    assert!(lo < 150.0 && hi > 240.0, "{lo} {hi}");
}

/// 展開 (セクション) は 8 / 16 / 32 小節で、全セクションの開始小節と転調の小節が「8 の倍数 + 1」。
/// DJ で繋いだとき 2 曲のフレーズ (8 小節) が揃うように。4 小節のセクション (雛形の宣言) のある曲は 4 の格子で、
/// アウトロの 16 小節前からはアウトロの頭から数えた 8 の格子 (プレイヤーの重ねる繋ぎはアウトロの頭から 8 小節ずつ
/// 戻った位置で始める。docs/form_per_genre.md 9 章)
#[test]
fn sections_on_eight_bar_grid() {
    let mut bad = vec![];
    for g in heavy_genres() {
        for seed in 1..=60 {
            let s = generate(g, seed, &Options::default());
            // 4 小節のセクション (雛形の宣言) のある曲は、フレーズの格子をアウトロの頭から数える (プレイヤーの重ねる繋ぎは
            // アウトロの頭から 8 小節ずつ戻った位置で始める。docs/form_per_genre.md 9 章)。4 小節のセクションはアウトロの
            // 16 小節より前 (ロングミックスが重なる範囲は 8 小節のフレーズのまま)
            let outro = s.sections.last().unwrap().at;
            let four = s.sections.iter().any(|x| x.bars == 4);
            for sec in &s.sections {
                let ok = if four {
                    (sec.at - 1) % 4 == 0
                        && ([8, 16, 32].contains(&sec.bars)
                            || sec.bars == 4 && sec.at + 20 <= outro)
                        && (sec.at + 16 < outro || (outro - sec.at) % 8 == 0)
                } else {
                    (sec.at - 1) % 8 == 0 && [8, 16, 32].contains(&sec.bars)
                };
                if !ok {
                    bad.push(format!(
                        "{g:?} {seed}: {} at {} bars {}",
                        sec.name, sec.at, sec.bars
                    ));
                }
            }
            let grid = if four { 4 } else { 8 };
            for k in s.key.iter().skip(1) {
                if k.at.beat != 1.0 || (k.at.bar - 1) % grid != 0 {
                    bad.push(format!("{g:?} {seed}: 転調 {:?}", k.at));
                }
            }
            if !four {
                assert_eq!((s.bars - ending::TAIL) % 8, 0);
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 最後のドロップの行の頭の小節 (同じ呼び名 `label` の続くドロップ。呼び名の無い曲は最後のドロップ)
fn last_drop_row(s: &Score) -> u32 {
    let drops: Vec<_> = s
        .sections
        .iter()
        .filter(|x| x.kind == crate::score::SectionKind::Drop)
        .collect();
    let mut row = drops.last().map_or(0, |x| x.at);
    for w in drops.windows(2).rev() {
        if w[1].at == row
            && w[0].at + w[0].bars == w[1].at
            && !w[1].label.is_empty()
            && w[0].label == w[1].label
        {
            row = w[0].at;
        }
    }
    row
}

/// ドロップの山がメロディの最高音に揃う: 最高音の 4 小節ブロックはドロップの平均以上に厚く、
/// 最後のドロップが最も厚く、(ハウス / トランス / big room は) 最も高い
#[test]
fn climax_alignment() {
    for g in heavy_genres() {
        let (mut ratio, mut hi, mut thick) = (0.0, 0, 0);
        // メロディの動きの型 (docs/melody.md 6.16) で最高音の位置が曲ごとに振れるので 20 曲で見る
        let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..115).collect();
        // 最後のドロップに主旋律の無い曲 (rawstyle のクライマックスなし・前半型。`anti_end`) は外す (半分まで)
        let mut skip = 0;
        for &seed in &seeds {
            let s = melody_view(g, generate(g, seed, &Options::default()));
            if anti_end(g, &s) {
                skip += 1;
                continue;
            }
            let c = climax(&s);
            ratio += c.block_ratio();
            hi += c.last_highest as usize;
            // 雛形の 32 小節の山 (同じ呼び名の 16 + 16 のドロップ) は 1 つの山としても比べる: 最後のドロップが最も厚いか、最後の行の
            // 厚みの平均が、それより前のどのドロップ以上 (行の前半と後半の差は山の中の起伏。docs/form_per_genre.md 13 章)
            let row = last_drop_row(&s);
            let (last, before): (Vec<&(i32, usize, f64, f64)>, Vec<_>) =
                c.drops.iter().partition(|d| d.1 >= row as usize);
            let m = last.iter().map(|d| d.2).sum::<f64>() / last.len().max(1) as f64;
            // ユーロビートの落ちサビのある最後のサビは、フル編成の後半の厚みが前のどのドロップ (リフを含む) 以上
            if let Some(full) = quiet_sabi_full_density(g, seed, &s) {
                let d = section_density(&s);
                let drops: Vec<usize> = (0..d.len())
                    .filter(|&i| s.sections[i].kind == SectionKind::Drop)
                    .collect();
                let (_, before) = drops.split_last().unwrap();
                thick += before.iter().all(|&i| full >= d[i]) as usize;
                continue;
            }
            thick +=
                (c.last_thickest || last.len() > 1 && before.iter().all(|d| m >= d.2)) as usize;
        }
        assert!(skip * 2 <= seeds.len(), "{g:?}: 外した曲 {skip}");
        let n = seeds.len() - skip;
        // melodic-dubstep は構成の雛形でドロップ 2 の前半が主旋律の無いグロウル主体になり、比の 1 以上になりやすい最後の山の前半が
        // 数に入らない (主旋律の無いドロップは数えない) ので 0.98 (雛形の前 1.01、後 0.998。docs/form_per_genre.md 8 章)
        let lo = if g == Genre::MelodicDubstep {
            0.98
        } else {
            1.0
        };
        assert!(ratio / n as f64 >= lo, "{g:?}: {:.3}", ratio / n as f64);
        assert!(
            thick * 5 >= n * 4,
            "{g:?}: 最後のドロップが最も厚い {thick}/{n}"
        );
        // ユーロビート (リフ・B メロ) とチップチューン (B') は最後のサビより高い部分があり、
        // 3 段以内で届かないことがある (lift_last_drop)
        if !matches!(g, Genre::Eurobeat | Genre::Chiptune) {
            assert!(hi * 5 >= n * 4, "{g:?}: 最後のドロップが最高音 {hi}/{n}");
        }
    }
}

/// 長い曲 (3:45 以上でドロップ相当 2 回以上) の最後のドロップだけ、最後の 8 小節フレーズの 5〜7 小節目を上へ移して主題を崩し、
/// 曲の最高音へ上がる (docs/melody.md 6.11)。長くない曲では起きない。起きた曲では移したのはその 3 小節の主旋律だけで
/// リズム (発音の位置と長さ) は主題のまま、その 3 小節の最高音が上がり (弱拍は同じ音型で埋め直す)、
/// 最後のドロップが曲の最高音になる。長い曲の 4〜8 割で起きる
#[test]
fn last_drop_climbs() {
    let mut bad = vec![];
    let (mut long, mut climbed, mut top_after) = (0, 0, 0);
    for g in heavy_genres() {
        let (mut gl, mut gc) = (0, 0);
        for seed in 1..=30 {
            let opts = Options::default();
            let plan = plan_for(g.def(), seed, &opts);
            let harm = Harm::new(plan.scale, &plan.chords);
            let mut mel = compose_melody(
                &plan,
                &harm,
                &mut Rng::new(mixed_seed(g.def(), seed), "melody"),
            );
            let before: Vec<melody::Note> = mel.tracks["lead"].notes.clone();
            climb_last_drop(&plan, &harm, &mut mel);
            let after = &mel.tracks["lead"].notes;
            let drops = plan
                .secs
                .iter()
                .filter(|s| s.kind() == SectionKind::Drop && s.part != Riff)
                .count();
            let is_long = plan.bars as f64 * 240.0 / plan.bpm >= 225.0 && drops >= 2;
            let changed: Vec<(melody::Note, melody::Note)> = before
                .iter()
                .zip(after)
                .filter(|(a, b)| {
                    (a.step, a.acc) != (b.step, b.acc) || a.start != b.start || a.len != b.len
                })
                .map(|(a, b)| (*a, *b))
                .collect();
            let id = format!("{g:?} {seed}");
            gl += is_long as usize;
            if changed.is_empty() {
                continue;
            }
            gc += 1;
            if !is_long {
                bad.push(format!("{id}: 長くない曲で崩した"));
            }
            let last = plan
                .secs
                .iter()
                .rev()
                .find(|s| s.kind() == SectionKind::Drop)
                .unwrap();
            let ph = last.t() + (last.bars as i32 - 8) * BAR;
            println!(
                "{id}: {} 小節 {}〜{}",
                last.name(g.def()),
                ph / BAR + 5,
                ph / BAR + 7
            );
            for (a, b) in &changed {
                if !(ph + 4 * BAR..ph + 7 * BAR).contains(&a.start) {
                    bad.push(format!("{id}: 5〜7 小節目の外 ({})", a.start));
                }
                if (a.start, a.len) != (b.start, b.len) {
                    bad.push(format!("{id}: {a:?} → {b:?}"));
                }
            }
            let top = |v: &[melody::Note]| {
                v.iter()
                    .filter(|n| (ph + 4 * BAR..ph + 7 * BAR).contains(&n.start))
                    .map(|n| n.step)
                    .max()
            };
            if top(after) <= top(&before) {
                bad.push(format!("{id}: 5〜7 小節目の最高音が上がっていない"));
            }
            top_after += stats::climax(&generate(g, seed, &opts)).last_highest as usize;
        }
        println!("{g:?}: 長い曲 {gl} / 30、崩した曲 {gc}");
        (long, climbed) = (long + gl, climbed + gc);
    }
    let r = climbed as f64 / long as f64;
    println!(
        "長い曲 {long}、崩した曲 {climbed} ({r:.2})、そのうち最後のドロップが最高音 {top_after}"
    );
    // 全ジャンルを合わせた割合の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!((0.4..=0.8).contains(&r), "{r}");
        assert!(top_after * 10 >= climbed * 9, "{top_after} / {climbed}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// イントロ・アウトロの型がシードとジャンルで複数出る。DJ のミックスのため、イントロは 1 小節目から、
/// アウトロは最後の 2 小節を除いてキックが毎拍鳴る (最後の 2 小節だけはキメ・残響で抜けてよい。雛形の 4 つ打ちでない行は除く)。
/// ハーフタイムの型は後半のキックが 1 拍目だけなので、前半だけ毎拍を見る
#[test]
fn intro_outro_kinds() {
    use std::collections::BTreeMap;
    let mut kinds: BTreeMap<u8, (BTreeSet<&str>, BTreeSet<&str>)> = BTreeMap::new();
    let mut bad = vec![];
    for g in heavy_genres() {
        for seed in SEEDS.iter().copied().chain(100..125) {
            let p = plan_for(g.def(), seed, &Options::default());
            let k = kinds.entry(g as u8).or_default();
            k.0.insert(p.intro.label());
            k.1.insert(p.outro.label());
            if seed >= 110 {
                continue;
            }
            let s = generate(g, seed, &Options::default());
            let kicks: BTreeSet<i64> = stats::expand(&s, "kick")
                .iter()
                .map(|e| (e.beat * 4.0).round() as i64)
                .collect();
            for sec in &s.sections {
                // 構成の雛形で 4 つ打ちでない行 (`Trick::Breaks`。breakbeat-hardcore のイントロ・アウトロ。ユーザーの決定
                // 2026-12-17) と、キックを抜く行 (`plays`) は毎拍を見ない。セットアップは続く行に合わせるとき
                // (`setup_follow` でキックを抜く・続く行が `Breaks`。issue #7〜#9・#11・#15、ユーザーの決定 2026-12-19) は見ない
                let Some(i) = p.secs.iter().position(|x| x.at == sec.at) else {
                    continue;
                };
                let breaks = |i: usize| {
                    p.secs
                        .get(i)
                        .and_then(|x| x.tpl)
                        .is_some_and(|t| t.has(form::Trick::Breaks))
                };
                let setup_free = i == 0 && (form::setup_cuts(&p, form::Role::Kick) || breaks(1));
                // チップチューンの導入・イントロのキックは主題の型 (4 つ打ち / 1・3 拍 / 8 ビート。docs/genres/chiptune.md 14 章)
                let chip_lead_in = g == Genre::Chiptune && matches!(p.secs[i].part, Setup | Intro);
                if breaks(i) || tpl_cuts(&p, i, form::Role::Kick) || setup_free || chip_lead_in {
                    continue;
                }
                let a = (sec.at as i64 - 1) * 4;
                let n = sec.bars as i64 * 4;
                let check = match sec.kind {
                    crate::score::SectionKind::Setup | crate::score::SectionKind::Intro => a..a + n,
                    crate::score::SectionKind::Outro if p.outro == ending::OutroKind::HalfTime => {
                        a..a + n / 2
                    }
                    crate::score::SectionKind::Outro => a..a + n - 8,
                    _ => continue,
                };
                if let Some(b) = check.clone().find(|b| !kicks.contains(&(b * 4))) {
                    bad.push(format!("{g:?} {seed} {}: 拍 {b} にキックが無い", sec.name));
                }
            }
        }
    }
    for (g, (i, o)) in &kinds {
        println!("{g}: イントロ {i:?} / アウトロ {o:?}");
    }
    let outros: BTreeSet<&str> = kinds.values().flat_map(|k| k.1.iter().copied()).collect();
    let intros: BTreeSet<&str> = kinds.values().flat_map(|k| k.0.iter().copied()).collect();
    // 全ジャンルを合わせた種類の数の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!(
            outros.len() >= 7 && intros.len() >= 4,
            "{intros:?} {outros:?}"
        );
    }
    for (g, (_, o)) in &kinds {
        assert!(o.len() >= 3, "{g}: {o:?}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 4 つ打ちでない導入のジャンル (issue #7〜#9・#11・#15、ユーザーの決定 2026-12-19): セットアップ・イントロ (synthwave
/// 以外はアウトロも) に、4 拍とも拍頭にキックのある小節が無い。`cargo test --release lead_in_not_four_floor -- --nocapture`
/// で区間ごとのキックのある小節の数を出す
#[test]
fn lead_in_not_four_floor() {
    use Genre::*;
    let mut bad = vec![];
    for g in [
        FutureBass,
        MelodicDubstep,
        Trap,
        BreakbeatHardcore,
        Synthwave,
    ] {
        if !heavy_genres().contains(&g) {
            continue;
        }
        // (区間の小節, キックのある小節, 4 つ打ちの小節) をセットアップ・イントロ・アウトロごとに
        let mut n = [(0, 0, 0); 3];
        for seed in 1..=30 {
            let s = generate(g, seed, &Options::default());
            let kicks: BTreeSet<i64> = stats::expand(&s, "kick")
                .iter()
                .map(|e| (e.beat * 4.0).round() as i64)
                .collect();
            for sec in &s.sections {
                let k = match sec.kind {
                    SectionKind::Setup => 0,
                    SectionKind::Intro => 1,
                    SectionKind::Outro if g != Synthwave => 2,
                    _ => continue,
                };
                for bar in sec.at..sec.at + sec.bars {
                    let a = (bar as i64 - 1) * 16;
                    let any = kicks.range(a..a + 16).next().is_some();
                    let four = (0..4).all(|b| kicks.contains(&(a + b * 4)));
                    n[k].0 += 1;
                    n[k].1 += any as u32;
                    n[k].2 += four as u32;
                    if four {
                        bad.push(format!(
                            "{g:?} {seed}: {} の {bar} 小節が 4 つ打ち",
                            sec.name
                        ));
                    }
                }
            }
        }
        println!(
            "{g:?}: (小節, キックのある小節, 4 つ打ち) セットアップ {:?} / イントロ {:?} / アウトロ {:?}",
            n[0], n[1], n[2]
        );
    }
    assert!(bad.is_empty(), "{}", bad[..bad.len().min(20)].join("\n"));
}

/// 導入のベースが出たり消えたりしない (issue #5・#6): セットアップを続く行に合わせるジャンル (`setup_follow`) で、
/// セットアップ → 次のセクション → その次のセクションのベースの有無が「有 → 無 → 有」にならない
#[test]
fn lead_in_bass_steady() {
    let mut bad = vec![];
    for g in heavy_genres().into_iter().filter(|g| g.def().setup_follow) {
        let mut seen = [0usize; 2];
        for seed in 1..=60 {
            let s = generate(g, seed, &Options::default());
            let ev: Vec<f64> = ["bass", "sub", "tri"]
                .iter()
                .flat_map(|t| stats::expand(&s, t))
                .map(|e| e.beat)
                .collect();
            let has = |i: usize| {
                let x = &s.sections[i];
                let a = (x.at - 1) as f64 * 4.0;
                ev.iter()
                    .any(|&b| (a..a + x.bars as f64 * 4.0).contains(&b))
            };
            let v = [has(0), has(1), has(2)];
            seen[v[0] as usize] += 1;
            if v == [true, false, true] {
                bad.push(format!(
                    "{g:?} {seed}: ベースが セットアップ → {} で消え、{} で戻る",
                    s.sections[1].name, s.sections[2].name
                ));
            }
        }
        println!(
            "{g:?}: セットアップのベース 無 {} / 有 {}",
            seen[0], seen[1]
        );
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 前の曲に重ねて作ると、ジャンルは前の曲のテンポの近くを範囲に含むものになり ([`next_genre`])、テンポ差は
/// 3 BPM 以内でジャンルの範囲に収まる。キーは同じキー (相対調含む) か 5 度関係
/// (テンポ差による音程のずれを半音に丸めて含める)
#[test]
fn follows_previous_song() {
    // 相対長調の主音 (フリギアは +8・リディアは +7。作曲側・DJ と同じ [`class_offset`])
    let class = |k: &KeyChange| (k.root.midi + class_offset(k.scale)).rem_euclid(12);
    let mut prev = generate(Genre::PianoHouse, 1, &Options::default());
    for i in 0..30u64 {
        let after = After::of(&prev);
        let g = next_genre(&GENRES, Some(&after), &[], (i as f64 * 0.618).fract());
        let opts = Options {
            after: Some(after),
            ..Options::default()
        };
        let s = generate(g, i + 100, &opts);
        let (ta, tb) = (prev.tempo[0].bpm, s.tempo[0].bpm);
        let (lo, hi) = bpm_range(g);
        assert!(
            (tb - ta).abs() <= OVERLAP_STEP && (lo..=hi).contains(&tb),
            "{g:?}: {ta} → {tb}"
        );
        let sh = (12.0 * (ta / tb).log2()).round() as i32;
        let rel = (class(&s.key[0]) - class(prev.key.last().unwrap()) + sh).rem_euclid(12);
        assert!(matches!(rel, 0 | 5 | 7), "{g:?}: キーの関係 {rel}");
        prev = s;
    }
}

/// 同じジャンルは続く [`GENRE_SPAN`] 曲のうち [`GENRE_CAP`] 曲まで (重ねる繋ぎで近いジャンルが上限でも守る)。
/// 有効なジャンルが少なくて守れないときは止まらずに選ぶ
#[test]
fn genre_cap_in_recent_songs() {
    let mut after = After::of(&generate(Genre::PianoHouse, 1, &Options::default()));
    after.link = Link::Overlap;
    for (pool, capped) in [(&GENRES[..], true), (&GENRES[..3], false)] {
        let mut seq: Vec<Genre> = Vec::new();
        for i in 0..2000u64 {
            let recent = &seq[seq.len().saturating_sub(10)..];
            // 重ねる繋ぎ (前の曲は house のテンポ) と重ねない繋ぎを混ぜる
            let a = (i % 3 != 0).then_some(&after);
            seq.push(next_genre(pool, a, recent, (i as f64 * 0.618).fract()));
        }
        if capped {
            for w in seq.windows(GENRE_SPAN) {
                for g in w {
                    assert!(w.iter().filter(|&x| x == g).count() <= GENRE_CAP, "{w:?}");
                }
            }
        }
    }
}

/// セクションごとの密度: 1 小節あたりの鳴っているトラック数 (音量 0・メロディ・変わり目の FX は除く。4/4 拍子の譜面用)
pub(super) fn section_density(s: &Score) -> Vec<f64> {
    let layers = bar_layers(s);
    s.sections
        .iter()
        .map(|x| {
            let r = x.at as usize - 1..(x.at + x.bars) as usize - 1;
            layers[r.clone()].iter().sum::<usize>() as f64 / r.len() as f64
        })
        .collect()
}

/// ユーロビートの転調しない曲の最後のサビは前半が落ちサビ (docs/genres/eurobeat.md 12 章)。山はフル編成に戻った後半なので、
/// 最後のサビの厚みは後半 [m, 終わり) の小節で量る (`section_density` と同じ数え方)。落ちサビの無い曲は None
fn quiet_sabi_full_density(g: Genre, seed: u64, s: &Score) -> Option<f64> {
    if g != Genre::Eurobeat {
        return None;
    }
    let p = plan_for(g.def(), seed, &Options::default());
    let (a, m) = crate::compose::genre::eurobeat::quiet_last_sabi_bars(&p)?;
    let end = p.secs.iter().find(|x| x.at == a)?.end();
    let layers = bar_layers(s);
    let r = m as usize - 1..end as usize - 1;
    Some(layers[r.clone()].iter().sum::<usize>() as f64 / r.len() as f64)
}

/// 小節ごとの鳴っているトラック数 (`section_density` の数え方)
fn bar_layers(s: &Score) -> Vec<usize> {
    let nb = s.bars as usize;
    let mut layers = vec![0usize; nb];
    let fx = [
        "rev_", "uplift", "impact", "subdrop", "downlift", "orch", "chip_", "riser", "fall",
        "crash",
    ];
    for t in &s.tracks {
        if t.volume <= 0.0
            || MELODY_TRACKS.contains(&t.name.as_str())
            || fx.iter().any(|p| t.name.starts_with(p))
        {
            continue;
        }
        let mut on = vec![false; nb];
        for e in stats::expand(s, &t.name) {
            let a = ((e.beat.max(0.0) / 4.0) as usize).min(nb - 1);
            let b = (((e.beat + e.dur - 1e-3).max(0.0) / 4.0) as usize).min(nb - 1);
            for x in &mut on[a..=b] {
                *x = true;
            }
        }
        for (l, o) in layers.iter_mut().zip(on) {
            *l += o as usize;
        }
    }
    layers
}

/// エネルギーカーブ (docs/structure.md): ジャンルごとにカーブの型が 4 種以上 (チップは 3 種以上) 出る。
/// 最後の山 (kind: drop の最後) の密度が他の山以上 (差 0.25 トラックまでは同じとみなす) の曲が 9 割以上、
/// フェイクドロップは最後の山より薄い。
/// ギャップはトラックの入力ゲイン (`input`) のオートメーションで、ドロップの直前の小節に置かれる
#[test]
fn form_energy_curve() {
    let mut bad = vec![];
    for g in heavy_genres() {
        let mut arcs = BTreeSet::new();
        let (mut ok, mut n, mut skip) = (0, 0, 0);
        // 雛形のジャンル: 宣言のエネルギーの順に密度が並ぶ曲 (下限が別の行の上限より高い組で、密度が 0.25 トラック以上逆転しない)
        let (mut order_ok, mut order_n) = (0, 0);
        for seed in 1..=60 {
            let p = plan_for(g.def(), seed, &Options::default());
            let s = generate(g, seed, &Options::default());
            arcs.insert(format!("{:?}", p.arc));
            let mut d = section_density(&s);
            // ユーロビートの落ちサビのある最後のサビ: 前半は意図して薄いので、山の厚みはフル編成の後半で量る
            // (docs/genres/eurobeat.md 12 章)
            if let Some(full) = quiet_sabi_full_density(g, seed, &s) {
                let i = (0..d.len())
                    .rfind(|&i| s.sections[i].kind == SectionKind::Drop)
                    .unwrap();
                d[i] = full;
            }

            let e: Vec<Option<(u8, u8)>> = p.secs.iter().map(|x| x.tpl.map(|t| t.energy)).collect();
            // 宣言で鳴らす役を絞った区間 (`plays`。melodic-dubstep のドロップ 2 のグロウル主体の前半など) を含むセクションは、
            // トラックの数がエネルギーの目安にならない (役を抜いて重さを出す) ので、高い側としては比べない
            let thin: Vec<bool> = p
                .secs
                .iter()
                .map(|x| {
                    let Some(t) = x.tpl else { return false };
                    let mid = form::half_of(&p, x).map_or(x.end(), |h| h.1);
                    (t.plays.is_some() && x.at < mid)
                        || (t.half.is_some_and(|h| h.plays.is_some()) && x.end() > mid)
                })
                .collect();
            // ビルドの主役のロングトーン・ロール (主旋律のトラック) は `section_density` が数えないので、高い側として比べるときは
            // 鳴る小節の割合を 1 本分まで足す (イントロのパッドと打楽器の数に負けて見える。docs/structure.md 3.17)
            let sung: Vec<f64> = s
                .sections
                .iter()
                .map(|x| {
                    if x.kind != SectionKind::Build {
                        return 0.0;
                    }
                    let bars: BTreeSet<u32> = MELODY_TRACKS
                        .iter()
                        .flat_map(|t| stats::expand(&s, t))
                        .map(|e| (e.beat / 4.0) as u32 + 1)
                        .filter(|b| (x.at..x.at + x.bars).contains(b))
                        .collect();
                    bars.len() as f64 / x.bars as f64
                })
                .collect();
            let flip = (0..d.len()).find_map(|i| {
                // 密度 (鳴るトラックの数) はエネルギーの粗い目安なので、2 段以上の差だけ比べる (ビルドのロール・落ちサビの主題は
                // トラックの数に出ない)
                let j = (0..d.len()).find(|&j| match (e[i], e[j]) {
                    (Some(a), Some(b)) => {
                        !thin[i] && a.0 >= b.1 + 2 && d[i] + sung[i] + 0.25 < d[j]
                    }
                    _ => false,
                })?;
                Some(format!(
                    "{} {:.2} < {} {:.2}",
                    s.sections[i].name, d[i], s.sections[j].name, d[j]
                ))
            });
            order_n += 1;
            match flip {
                None => order_ok += 1,
                Some(f) => println!("{g:?} {seed}: エネルギーの順 {f}"),
            }

            let peaks: Vec<usize> = (0..s.sections.len())
                .filter(|&i| s.sections[i].kind == SectionKind::Drop)
                .collect();
            let last = *peaks.last().unwrap();
            // 最後のドロップに主旋律の無い曲 (rawstyle のクライマックスなし・前半型。`anti_end`) と、雛形の宣言で最後のドロップの
            // 区間が主旋律を抜く曲 (melodic-dubstep の「全開 → ヘビー・スイッチ」の後半) は「最後の山が最も厚い」から外し (半分まで)、
            // フェイクドロップは本当のドロップの最も厚い山と比べる
            let end = anti_end(g, &s) || tpl_cuts(&p, last, form::Role::Lead);
            let top = if end {
                skip += 1;
                peaks
                    .iter()
                    .filter(|&&i| p.secs[i].var != form::Var::Fake)
                    .map(|&i| d[i])
                    .fold(0.0, f64::max)
            } else {
                d[last]
            };
            n += !end as usize;
            // 0.25 トラックの差 (フィル 1 つ程度) は同じとみなす
            let fine = end || peaks.iter().all(|&i| d[last] + 0.25 >= d[i]);
            ok += (fine && !end) as usize;
            if !fine {
                let v: Vec<String> = peaks
                    .iter()
                    .map(|&i| format!("{} {:.2}", s.sections[i].name, d[i]))
                    .collect();
                println!("{g:?} {seed}: {}", v.join(" / "));
            }
            for (i, x) in p.secs.iter().enumerate() {
                match x.var {
                    form::Var::Fake if d[i] >= top => bad.push(format!(
                        "{g:?} {seed}: {} {:.1} >= {:.1}",
                        s.sections[i].name, d[i], top
                    )),
                    form::Var::Gap(_) => {
                        let next = &p.secs[i + 1];
                        assert!(matches!(next.part, Drop | ThemeA | ThemeB), "{g:?} {seed}");
                        let at = |c: &Placement| c.at.bar;
                        assert!(
                            s.tracks.iter().flat_map(|t| &t.clips).any(
                                |c| at(c) == x.end() - 1 && c.param.as_deref() == Some("input")
                            ),
                            "{g:?} {seed}: ギャップが無い"
                        );
                        // DJ の繋ぎ区間に掛からない: B として重なる最初の 16 小節 (イントロ + 続き) と、A として重なる
                        // アウトロとその前の 8 小節 (ロングミックス 16 小節・エコー系の 1 小節前) より外
                        let outro = p.secs.last().unwrap().at;
                        let bar = x.end() - 1;
                        assert!(
                            bar > 16 && bar + 8 < outro,
                            "{g:?} {seed}: ギャップが繋ぎの区間 ({bar} 小節、アウトロ {outro})"
                        );
                    }
                    _ => {}
                }
            }
        }
        // 雛形のジャンルは宣言した雛形のカーブの型がどれも出る (型の数は宣言から)
        let declared: BTreeSet<String> = g
            .def()
            .form_templates
            .iter()
            .map(|t| format!("{:?}", t.arc))
            .collect();

        assert_eq!(arcs, declared, "{g:?}");
        assert!(
            order_ok * 10 >= order_n * 9,
            "{g:?}: エネルギーの順 {order_ok}/{order_n}"
        );

        assert!(ok * 10 >= n * 9, "{g:?}: 最後の山が最も厚い {ok}/{n}");
        assert!(skip * 2 <= 60, "{g:?}: 外した曲 {skip}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// キックがハーフタイム (`downbeat`) の小節の一覧
pub(super) fn half_time_bars(s: &Score) -> BTreeSet<u32> {
    let mut bars = BTreeSet::new();
    for c in s
        .tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
    {
        if c.param.is_none() && c.clip == "downbeat" {
            let body = (s.clips[&c.clip].body_len() / 4.0).ceil().max(1.0) as u32;
            bars.extend(c.at.bar..c.at.bar + c.loops * body);
        }
    }
    bars
}

/// 入力ゲイン (`input`) のオートメーションで直接音を止めている長さ (拍) の一覧 (ギャップ 1 つにつき トラック数ぶん)
pub(super) fn gap_lengths(s: &Score) -> Vec<f64> {
    s.tracks
        .iter()
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.as_deref() == Some("input"))
        // ダブステップのドロップの中の演出 (上物・ウォブル・打楽器の一部だけを閉じる `dub_mute_*`。ベースとサブは
        // 閉じないので全体の無音にはならない。`melodicdubstep_bass_lead`) はギャップではない
        .filter(|c| !c.clip.starts_with("dub_mute_"))
        // ギャップのフィル専用のトラックの尾をドロップの頭で切る `gap_fill_cut` (form.rs。フィルの後は鳴らない) もギャップではない
        .filter(|c| c.clip != "gap_fill_cut")
        .filter_map(|c| {
            let pts = &s.clips[&c.clip].env.as_ref()?.0;
            let a = pts.iter().find(|p| p.1 == 0.0)?.0;
            let e = pts.iter().rfind(|p| p.1 == 0.0)?.0;
            Some(e - a)
        })
        .collect()
}

/// ドロップ前のギャップは最長 2 拍 (感想「1 小節の無音演出はちょっと長い。1, 2 拍までに」) で、1 回以上出る。ドロップにハーフタイムは
/// 無い (感想「本物の drop に繋げるなら half time を無くしたい」。フェイクドロップは `data_genre_forms`)。全ジャンル × 60 シード
#[test]
fn gaps_and_half_time_are_short() {
    let mut gaps = 0;
    for g in heavy_genres() {
        for seed in 1..=60 {
            let p = plan_for(g.def(), seed, &Options::default());
            for x in &p.secs {
                // 上限はジャンルの宣言 (既定 2 拍、1 小節の無音のあるジャンルは 4 拍。docs/form_per_genre.md 0 章の決定 2)
                if let form::Var::Gap(n) = x.var {
                    assert!(n <= g.def().silence_max, "{g:?} {seed}: ギャップ {n} 拍");
                    gaps += 1;
                }
            }
            let s = generate(g, seed, &Options::default());
            for len in gap_lengths(&s) {
                assert!(
                    len <= g.def().silence_max as f64 + 1e-6,
                    "{g:?} {seed}: 入力を {len} 拍閉じている"
                );
            }
            // ドロップ (ビルドから入るものも) は頭から通常のビート
            let half = half_time_bars(&s);
            for x in p.secs.iter().filter(|x| x.part == Part::Drop) {
                let n = (x.at..x.end()).filter(|b| half.contains(b)).count();
                assert_eq!(n, 0, "{g:?} {seed}: ドロップ {} にハーフタイム", x.at);
            }
        }
    }
    // 全ジャンルを合わせた数の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!(gaps > 0, "ギャップが無い");
    }
}

/// 重ねない繋ぎのキー: 余韻が残る繋ぎ (Link::Tail) の余韻 (2 小節) は次の曲のセットアップ (和声無し、ベースは後半 4 小節から)
/// の上に乗るので、余韻の小節と次の曲の最初の 2 小節の半音の組は 0。キーは前の曲に合わせない (主音の差が 10 通り以上)
#[test]
fn tail_link_avoids_semitone_clash() {
    let mut z = 99u64;
    let mut next = || {
        z = z
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (GENRES[(z >> 33) as usize % GENRES.len()], z >> 40)
    };
    for link in [Link::Tail, Link::Clean] {
        let (mut total, mut diffs) = (0, BTreeSet::new());
        for _ in 0..60 {
            let (ga, sa) = next();
            let (gb, sb) = next();
            let a = generate(ga, sa, &Options::default());
            let after = After {
                link,
                ..After::of(&a)
            };
            let b = generate(
                gb,
                sb,
                &Options {
                    after: Some(after.clone()),
                    ..Options::default()
                },
            );
            let m = bar_masks(&b);
            total += rubs(after.tail, m[0]) + rubs(after.tail, m[1]);
            diffs.insert((b.key[0].root.midi - a.key.last().unwrap().root.midi).rem_euclid(12));
        }
        assert!(diffs.len() >= 10, "{link:?}: {diffs:?}");
        // 切る種類 (Clean) は B のセットアップを飛ばして入るので、余韻と重なるのは Tail だけ
        if link == Link::Tail {
            assert_eq!(total, 0, "{link:?}");
        }
    }
}

/// 導入の短縮 (`Trick::Setup`。issue #13・#16、docs/form_per_genre.md 21 章): chiptune (両方の型) と j-core の歌もの型は、
/// 単独で作った曲 (最初の曲) にセットアップが無く、曲頭から主題 (チップは主題 A・B、j-core は A メロ) までがイントロの小節数だけ
/// (以前はセットアップの 8 小節を足した長さ)。前の曲に重ねて入るなら 8 小節、余韻が残る繋ぎなら 4 小節、切る繋ぎなら無し。
/// ほかのジャンルと j-core のクラブ型は 8 小節のまま。`--nocapture` で主題までの小節数の平均を出す
#[test]
fn short_setup_by_template() {
    let mut bad = vec![];
    for g in GENRES {
        for seed in 1..=20 {
            let n = setup_len(g, seed);
            let target = matches!(g, Genre::Chiptune | Genre::JCore);
            if !target && n != 8 {
                bad.push(format!("{g:?} {seed}: セットアップ {n} 小節"));
            }
        }
    }
    for g in [Genre::Chiptune, Genre::JCore] {
        let (mut waits, mut kept) = (vec![], 0);
        for seed in 1..=60 {
            let s = generate(g, seed, &Options::default());
            let main = |k: &crate::score::Section| match g {
                Genre::Chiptune => matches!(k.kind, SectionKind::Verse | SectionKind::Drop),
                _ => k.kind == SectionKind::Verse,
            };
            // j-core のクラブ型 (A メロが無い) は 8 小節のまま
            let Some(m) = s.sections.iter().find(|x| main(x)) else {
                kept += 1;
                if (s.sections[0].kind, s.sections[0].bars) != (SectionKind::Setup, 8) {
                    bad.push(format!("{g:?} {seed}: クラブ型のセットアップ"));
                }
                continue;
            };
            let first = &s.sections[0];
            if first.kind != SectionKind::Intro || first.at + first.bars != m.at {
                bad.push(format!(
                    "{g:?} {seed}: 曲頭 {:?} → 主題 {}",
                    first.kind, m.at
                ));
            }
            waits.push(m.at - 1);
            // 繋ぎの区分ごとのセットアップの長さ
            let a = generate(g, seed + 100, &Options::default());
            for (link, want) in [(Link::Overlap, 8), (Link::Tail, 4), (Link::Clean, 0)] {
                let after = After {
                    link,
                    ..After::of(&a)
                };
                let b = generate(
                    g,
                    seed,
                    &Options {
                        after: Some(after),
                        ..Options::default()
                    },
                );
                let got = match &b.sections[0] {
                    x if x.kind == SectionKind::Setup => x.bars,
                    _ => 0,
                };
                // 前の曲の後では型が変わりうる (曲の長さの判定)。型が同じ (主題までの並びがある) 曲だけ見る
                if b.sections.iter().any(&main) && got != want {
                    bad.push(format!("{g:?} {seed} {link:?}: セットアップ {got} 小節"));
                }
            }
        }
        let mean = waits.iter().sum::<u32>() as f64 / waits.len().max(1) as f64;
        println!(
            "{g:?}: 曲頭から主題まで 平均 {mean:.1} 小節 (最短 {:?}・最長 {:?}、{} 曲)、8 小節のまま {kept} 曲",
            waits.iter().min(),
            waits.iter().max(),
            waits.len()
        );
        // イントロの行は chiptune 4〜16 小節、j-core 8〜16 小節
        if waits.is_empty() || waits.iter().any(|&w| w > 16) {
            bad.push(format!("{g:?}: 主題まで {waits:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// セットアップ (曲頭の 8 小節、DJ のミックスイン用): 全ジャンル × 60 シードで先頭のセクションが `setup` でちょうど 8 小節、
/// 鳴るのは打楽器 (キック・サイドチェイン用のゴーストキック・ハット・クラップ / スネア・パーカッション)、変わり目の FX
/// (リバースのクラッシュ / キック / クラップ・アップリフター)、ベース (チップチューンは三角波) だけ。ベースは続くセクションの
/// 進行の根音をなぞる (セットアップの k 小節目のコードの根音が次のセクションの k 小節目のどれかの和音の根音。docs/structure.md 3.15) ので、
/// 鳴らすのはその小節のコードの根音 (とオクターブ)。写した進行が 1 つの根音のままの曲だけ 4・8 小節目に続く区間のベースに
/// 同じ高さで出てくる 2 つ目の音、最後の 8 分は次のコードへのアプローチの音も許す。ベースが 2 種類以上の音を鳴らす曲が 9 割以上。
/// コード楽器 (パッド・コード・アルペジオ) は鳴らない。メロディ (lead / keys / vox) は次のセクションへのアウフタクトとして
/// 最後の小節 (29 拍目以降) だけ許す
#[test]
fn setup_percussion_and_bass() {
    const PERC: &[&str] = &[
        // brk: ブレイクビーツの層 (breakbeat-hardcore のセットアップ。issue #11)
        "kick", "kick_sc", "hat", "ohat", "clap", "snare", "perc", "shaker", "crash", "brk",
    ];
    let mut bad = vec![];
    let (mut pickups, mut basses, mut seconds, mut cut, mut none) = (0, 0, 0, 0, 0);
    for g in heavy_genres() {
        for seed in 1..=60 {
            let s = generate(g, seed, &Options::default());
            // 続く行に合わせて抜く役 (`setup_follow`。issue #5〜#9・#15)
            let plan = plan_for(g.def(), seed, &Options::default());
            let cuts = |r: form::Role| form::setup_cuts(&plan, r);
            let first = &s.sections[0];
            // セットアップを省く型 (`Trick::Setup(0)`) は見ない
            if setup_len(g, seed) == 0 {
                assert_ne!(first.kind, SectionKind::Setup, "{g:?} {seed}");
                none += 1;
                continue;
            }
            assert_eq!(
                (first.kind, first.at, first.bars, first.name.as_str()),
                (SectionKind::Setup, 1, 8, "setup"),
                "{g:?} {seed}"
            );
            assert!(s.meter.iter().all(|m| m.sig == s.meter[0].sig));
            let end = 32.0;
            // 小節 (1 始まり) のコードの根音のピッチクラス
            let roots = |bar: u32| -> Vec<i32> {
                let cp = s.chords.iter().rfind(|c| c.at <= bar).unwrap();
                let k = &s.key[0];
                cp.prog.0[(bar - cp.at) as usize]
                    .iter()
                    .map(|c| {
                        let rc = c.resolve(k.scale);
                        (k.root.midi + k.scale.semis(rc.root_step) + rc.acc).rem_euclid(12)
                    })
                    .collect()
            };
            // 次のセクションの小節には後から sus・経過的な減七・IV/5 が入ることがあるので、セットアップの根音がその中にあればよい
            let next_at = s.sections[1].at;
            for k in 0..8 {
                let nr = roots(next_at + k % s.sections[1].bars);
                if !roots(1 + k).iter().all(|r| nr.contains(r)) {
                    bad.push(format!(
                        "{g:?} {seed}: セットアップの {} 小節目の根音 {:?} が次のセクションの {:?} と違う",
                        k + 1,
                        roots(1 + k),
                        nr
                    ));
                }
            }
            let still = (1..=8).flat_map(&roots).collect::<BTreeSet<_>>().len() == 1;
            let mut has_bass = false;
            for t in &s.tracks {
                let notes: Vec<_> = stats::expand(&s, &t.name)
                    .into_iter()
                    .filter(|e| e.beat < end)
                    .collect();
                let ev: Vec<f64> = notes.iter().map(|e| e.beat).collect();
                if ev.is_empty() {
                    continue;
                }
                let name = t.name.as_str();
                // 抜いた役のトラックは鳴らない
                if form::Role::of(name).is_some_and(cuts) {
                    bad.push(format!("{g:?} {seed}: 抜いた役の {name} が鳴る"));
                }
                if matches!(name, "bass" | "sub" | "tri") {
                    has_bass = true;
                    // 根音が動かない曲だけ 4・8 小節目 (13〜16・29〜32 拍目) に続く区間のベースに出てくる 2 つ目の音、
                    // 最後の 8 分は次のセクションの最初のコードのルートへのアプローチを許す。それ以外はその小節の根音 (とオクターブ)
                    let x_bar =
                        |b: f64| still && ((12.0..16.0).contains(&b) || (28.0..31.5).contains(&b));
                    let root_ok = |e: &stats::Ev| {
                        roots((e.beat / 4.0) as u32 + 1).contains(&e.midi.rem_euclid(12))
                    };
                    if notes
                        .iter()
                        .any(|e| !root_ok(e) && !x_bar(e.beat) && e.beat < 31.5)
                    {
                        bad.push(format!("{g:?} {seed}: {name} がコードの根音以外"));
                    }
                    if name == "sub" {
                        continue;
                    }
                    let pcs: BTreeSet<i32> = notes
                        .iter()
                        .filter(|e| e.beat < 31.5)
                        .map(|e| e.midi.rem_euclid(12))
                        .collect();
                    seconds += (pcs.len() >= 2) as usize;
                    let xs: Vec<i32> = notes
                        .iter()
                        .filter(|e| x_bar(e.beat) && !root_ok(e))
                        .map(|e| e.midi)
                        .collect();
                    let Some(&low) = xs.iter().min() else {
                        continue;
                    };
                    // 2 つ目の音は 1 種類で、続く 16 小節のベースに同じ高さで出てくる
                    let later: BTreeSet<i32> = stats::expand(&s, name)
                        .into_iter()
                        .filter(|e| (32.0..96.0).contains(&e.beat))
                        .map(|e| e.midi)
                        .collect();
                    if xs.iter().any(|x| (x - low) % 12 != 0) || !later.contains(&low) {
                        bad.push(format!("{g:?} {seed}: 2 つ目の音 {xs:?} が続く区間に無い"));
                    }
                    continue;
                }
                // セットアップの中身をジャンルが決める (docs/form_per_genre.md 0 章の決定 1): パッドは後半 4 小節だけ
                // (パッドの無いチップチューンの系統は矩形波のアルペジオ)。キックを抜いたセットアップは頭から
                let pad = g.def().setup.pad
                    && (matches!(name, "pad" | "pad7")
                        || name == "arp" && g.def().family == Family::Chip)
                    && (cuts(form::Role::Kick) || ev.iter().all(|&b| b >= 16.0));
                let ok = pad
                    || PERC.contains(&name)
                    || name.starts_with("rev_")
                    || name == "uplift"
                    // 空いている境界の短いスイープ (transition::space) も小節頭へ向けた吸い込み
                    || name == "riser_short"
                    // 主旋律の層 (lead_oct など) は lead のアウフタクトをそのまま写す
                    || ((matches!(name, "lead" | "riff" | "keys" | "keys_pno" | "vox") || name.starts_with("lead_"))
                        && ev.iter().all(|&b| b >= 28.0));
                if !ok {
                    bad.push(format!("{g:?} {seed}: {name} {:?}", &ev[..ev.len().min(4)]));
                } else if !pad
                    && !PERC.contains(&name)
                    && !name.starts_with("rev_")
                    && !matches!(name, "uplift" | "riser_short")
                {
                    pickups += 1;
                }
            }
            // ベースは鳴る (続く行がベースを抜くセットアップは鳴らないので、その曲も数に入れる)
            basses += (has_bass || cuts(form::Role::Bass)) as usize;
            cut += cuts(form::Role::Bass) as usize;
        }
    }
    let n = heavy_genres().len() * 60 - none;
    println!(
        "セットアップの無い曲 {none}、セットアップの最後の小節のアウフタクト: {pickups} / {n} 曲、ベース {basses} / {n} 曲、2 種類以上の音 {seconds} / {n} 曲"
    );
    assert_eq!(basses, n);
    // 全ジャンルを合わせた割合の判定は、IBGM_GENRES で絞ったときは飛ばす。ベースを抜いたセットアップ (`setup_cuts`) は数えない
    if all_heavy() {
        let m = n - cut;
        assert!(seconds * 10 >= m * 9, "2 種類以上の音 {seconds} / {m}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// セットアップの後半で鳴るパッドとクラップは、次のセクションの頭 4 小節でも鳴り続ける (次の頭で楽器が減って聞こえない。
/// docs/structure.md 3.6)
#[test]
fn setup_layers_carry_over() {
    let mut bad = vec![];
    let mut n = 0;
    for g in heavy_genres() {
        for seed in 1..=60 {
            let s = generate(g, seed, &Options::default());
            if s.sections[0].kind != SectionKind::Setup {
                continue;
            }
            let at = s.sections[1].at;
            for t in ["pad", "clap"] {
                let ev = stats::expand(&s, t);
                let on = |bar: u32| {
                    let a = (bar - 1) as f64 * 4.0;
                    ev.iter()
                        .any(|e| e.beat < a + 4.0 - 1e-6 && e.beat + e.dur > a + 1e-6)
                };
                if !(at - 4..at).all(on) {
                    continue;
                }
                n += 1;
                if !(at..at + 4).all(on) {
                    bad.push(format!("{g:?} {seed}: {t} が次の頭で消える"));
                }
            }
        }
    }
    println!("セットアップの後半のパッド・クラップ {n}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// イントロが早くから厚くなる (docs/structure.md 3.18): 9〜12 小節目にはセットアップの後半より 1 本以上多く、次の頭では減らない
#[test]
fn intro_grows() {
    let mut bad = vec![];
    for g in [Genre::DeepHouse, Genre::Uplifting, Genre::ProgHouse] {
        if !heavy_genres().contains(&g) {
            continue;
        }
        for seed in 1..=60 {
            let s = generate(g, seed, &Options::default());
            let layers = bar_layers(&s);
            let mean = |from: u32, n: u32| {
                let v = &layers[from as usize - 1..(from + n) as usize - 1];
                v.iter().sum::<usize>() as f64 / n as f64
            };
            let (a, e) = (s.sections[1].at, s.sections[2].at);
            let (setup, grown) = (mean(a - 4, 3), mean(a + 8, 4));
            let (end, next) = (mean(e - 4, 3), mean(e + 1, 3));
            if grown < setup + 0.9 || next < end - 0.4 {
                bad.push(format!(
                    "{g:?} {seed}: セットアップ {setup:.1} → 9 小節目 {grown:.1}、終わり {end:.1} → 次 {next:.1}"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 譜面の [from, to] 小節を 1 小節目からの譜面にする (テストの描画を速くするため)。`from` はセクションの頭
/// (配置はセクションをまたいで合流しないので、`from` 以降に始まる配置だけ残せばよい。`from` の弱起は除く)
pub(super) fn excerpt(s: &Score, from: u32, to: u32) -> Score {
    let mut s = s.clone();
    let off = from - 1;
    let keep = |p: &mut Placement, clips: &std::collections::BTreeMap<String, Clip>| {
        if p.at.bar < from || p.at.bar > to || (p.at.bar == from && clips[&p.clip].pickup > 0.0) {
            return false;
        }
        p.at.bar -= off;
        true
    };
    let clips = s.clips.clone();
    for t in &mut s.tracks {
        t.clips.retain_mut(|p| keep(p, &clips));
    }
    s.master.clips.retain_mut(|p| keep(p, &clips));
    for b in &mut s.buses {
        b.clips.retain_mut(|p| keep(p, &clips));
    }
    s.bars = to - off;
    s.sections.retain(|y| y.at >= from && y.at <= to);
    for y in &mut s.sections {
        y.at -= off;
        y.bars = y.bars.min(s.bars + 1 - y.at);
    }
    s.chords.retain(|c| c.at >= from && c.at + 8 <= to + 1);
    for c in &mut s.chords {
        c.at -= off;
    }
    let k0 = s.key.iter().rfind(|k| k.at.bar <= from).unwrap().clone();
    s.key.retain(|k| k.at.bar > from && k.at.bar <= to);
    for k in &mut s.key {
        k.at.bar -= off;
    }
    s.key.insert(
        0,
        crate::score::KeyChange {
            at: Pos::START,
            ..k0
        },
    );
    s
}

/// setup → 次のセクション (intro、無ければ verse / drop / 主題) の境目のベースの繋がり
/// (`cargo test --release setup_bass_leads_into_next -- --nocapture` で集計を表示)。
/// setup の最後の 2 小節と次のセクションの最初の 2 小節のベース (チップチューンは三角波) の有無・パターン・音域・音高・
/// 音量とフィルタを比べる
#[test]
fn setup_bass_leads_into_next() {
    // 配置の clip 名からパターン名 (長さの強弱の `_len`・スウィングを掛けた `_sw`・4 小節版の `_f`・setup の簡素版の `_setup` を除く)
    let base = |c: &str| {
        c.trim_end_matches("_len")
            .trim_end_matches("_sw")
            .trim_end_matches("_f")
            .trim_end_matches("_setup")
            .to_string()
    };
    // `beat` に鳴っている (配置の範囲に入る) ノートの clip
    let clip_at = |s: &Score, t: &Track, beat: f64| {
        t.clips
            .iter()
            .filter(|p| p.param.is_none())
            .find(|p| {
                let at = (p.at.bar - 1) as f64 * 4.0 + p.at.beat - 1.0;
                let len = s.clips[&p.clip].body_len() * p.loops as f64;
                at <= beat && beat < at + len
            })
            .map(|p| base(&p.clip))
    };
    // オートメーションの値 (最初の点より前は None = 既定値)
    let auto_at = |s: &Score, t: &Track, param: &str, beat: f64| {
        let mut pts = vec![];
        for p in t.clips.iter().filter(|p| p.param.as_deref() == Some(param)) {
            let c = &s.clips[&p.clip];
            let at = (p.at.bar - 1) as f64 * 4.0 + p.at.beat - 1.0;
            for k in 0..p.loops {
                for &(b, v) in &c.env.as_ref().unwrap().0 {
                    pts.push((at + k as f64 * c.body_len() + b, v));
                }
            }
        }
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let i = pts.partition_point(|p| p.0 <= beat + 1e-9);
        if i == 0 {
            return None;
        }
        let (b0, v0) = pts[i - 1];
        Some(pts.get(i).map_or(v0, |&(b1, v1)| {
            if b1 - b0 < 1e-9 {
                v1
            } else {
                v0 + (v1 - v0) * ((beat - b0) / (b1 - b0)) as f32
            }
        }))
    };
    let mut bad = vec![];
    println!(
        "| ジャンル | 曲 | 次が intro | (a) 次の頭でベースが消える | (b) パターンが替わる | (b) 最低音が 1 オクターブ以上飛ぶ | \
         (c) 根音が変わる | (c) うちアプローチ無し | (d) 音量・フィルタの段差 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");
    for g in heavy_genres() {
        let n = 80;
        let mut c = [0usize; 7];
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            let id = format!("{g:?} {seed}");
            // セットアップを省く型 (`Trick::Setup(0)`) は見ない
            if s.sections[0].kind != SectionKind::Setup {
                continue;
            }
            let next = &s.sections[1];
            // ドロップの低域がキックの尾だけのジャンルは、setup から直接ドロップへ入る曲を見ない (`KICK_BASS`)
            if KICK_BASS.contains(&g) && next.kind == SectionKind::Drop {
                continue;
            }
            // 雛形の行がベースを抜くセクション (prog-house・minimal-techno のベースの無いイントロ) へは繋がない
            if tpl_cuts(
                &plan_for(g.def(), seed, &Options::default()),
                1,
                form::Role::Bass,
            ) {
                continue;
            }
            let e = (next.at - 1) as f64 * 4.0;
            let name = if g == Genre::Chiptune { "tri" } else { "bass" };
            let t = s.tracks.iter().find(|t| t.name == name).unwrap();
            let notes = stats::expand(&s, name);
            let win = |from: f64, to: f64| -> Vec<&stats::Ev> {
                notes
                    .iter()
                    .filter(|x| x.beat >= from - 1e-9 && x.beat < to - 1e-9)
                    .collect()
            };
            let (before, after) = (win(e - 8.0, e), win(e, e + 8.0));
            c[0] += (next.kind == SectionKind::Intro) as usize;
            if before.is_empty() {
                bad.push(format!("{id}: setup の最後の 2 小節にベースが無い"));
                continue;
            }
            // (a) 次のセクションの最初の小節にベースが無い
            if win(e, e + 4.0).is_empty() {
                c[1] += 1;
                bad.push(format!("{id}: 次のセクションの頭でベースが消える"));
                continue;
            }
            // (b) パターン (setup の 7 小節目と次の 1 小節目) と音域 (最低音)
            let (pa, pb) = (clip_at(&s, t, e - 8.0), clip_at(&s, t, e));
            if pa != pb {
                c[2] += 1;
                bad.push(format!("{id}: パターン {pa:?} → {pb:?}"));
            }
            let lo = |v: &[&stats::Ev]| v.iter().map(|x| x.midi).min().unwrap();
            if (lo(&before) - lo(&after)).abs() >= 12 {
                c[3] += 1;
                bad.push(format!("{id}: 最低音 {} → {}", lo(&before), lo(&after)));
            }
            // (c) setup の最後の小節の最初の音と次の最初の音のピッチクラス。setup の最後の音が次の音の 2 半音以内
            // (アプローチ、または 2 度上への順次進行) か同じピッチクラス (setup はイントロの進行をなぞるので、最後の小節の後半の
            // 和音が次の頭と同じ根音のことがある。docs/structure.md 3.15) なら繋がっている
            let held = win(e - 4.0, e).first().map_or(before[0].midi, |x| x.midi);
            let first = after[0].midi;
            let last = before.last().unwrap().midi;
            if held.rem_euclid(12) != first.rem_euclid(12) {
                c[4] += 1;
                if (last - first).abs() > 2 && last.rem_euclid(12) != first.rem_euclid(12) {
                    c[5] += 1;
                    bad.push(format!("{id}: 根音 {held} → {first} (最後の音 {last})"));
                }
            }
            // (d) 境目の直前と直後の音量・カットオフ (1.5 倍以上の差。未設定は既定値 = 音量はトラックの値、カットオフは開放)
            let mut step = false;
            for param in ["volume", "filter.cutoff"] {
                let (x, y) = (auto_at(&s, t, param, e - 0.05), auto_at(&s, t, param, e));
                let dflt = if param == "volume" { t.volume } else { 20000.0 };
                let (x, y) = (x.unwrap_or(dflt), y.unwrap_or(dflt));
                if x.max(y) / x.min(y) >= 1.5 {
                    step = true;
                    bad.push(format!("{id}: {param} {x} → {y}"));
                }
            }
            c[6] += step as usize;
        }
        let pc = |k: usize| format!("{} ({:.0}%)", c[k], 100.0 * c[k] as f64 / n as f64);
        println!(
            "| {g:?} | {n} | {} | {} | {} | {} | {} | {} | {} |",
            pc(0),
            pc(1),
            pc(2),
            pc(3),
            pc(4),
            pc(5),
            pc(6)
        );
    }
    // 修正前 (setup はジャンルの定番を主音で、intro のベースは独立) は (a) 0〜38%・(b) 9〜64%・(c) 0〜29%・(d) 0〜25%
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ドラムの刻みの変種 (docs/sound_design.md「ドラムの刻みの変種」) がジャンルの型を崩さず、曲ごとに変わる:
/// ダブステップ・チップチューン以外の全ジャンル × 20 曲のドロップの小節 (セクションの最後の小節はフィルがあるので除く) で、
/// クラップ (ユーロビートはスネア) が 2 発以上鳴る小節は 2・4 拍に音がある・裏のオープンハットが型のジャンルはオープンハットが
/// 8 分の裏だけ (キックは差し替えない)。最初のドロップのハット・クラップ・オープンハット・パーカッションの
/// clip の組が 20 曲で 4 通り以上
#[test]
fn drum_grooves_keep_type() {
    let mut bad = vec![];
    for g in heavy_genres() {
        if matches!(g, Genre::MelodicDubstep | Genre::Chiptune) {
            continue;
        }
        let backbeat = if g == Genre::Eurobeat {
            "snare"
        } else {
            "clap"
        };
        let off = matches!(
            g,
            Genre::PianoHouse
                | Genre::DeepHouse
                | Genre::NuDisco
                | Genre::Uplifting
                | Genre::Eurobeat
        );
        let mut kinds = BTreeSet::new();
        for seed in 1..=20 {
            let s = generate(g, seed, &Options::default());
            let drops: Vec<(f64, f64)> = s
                .sections
                .iter()
                .filter(|x| x.kind == SectionKind::Drop)
                .map(|x| ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 2) as f64 * 4.0))
                .collect();
            let in_drop = |b: f64| drops.iter().any(|d| b >= d.0 - 1e-9 && b < d.1 - 1e-9);
            // 小節ごとの、小節の中の位置
            let bars = |track: &str| {
                let mut m: std::collections::BTreeMap<i64, Vec<f64>> = Default::default();
                for e in stats::expand_hits(&s, track) {
                    if in_drop(e.beat) {
                        let bar = (e.beat / 4.0 + 1e-9).floor();
                        m.entry(bar as i64).or_default().push(e.beat - bar * 4.0);
                    }
                }
                m
            };
            let has = |v: &[f64], x: f64| v.iter().any(|y| (y - x).abs() < 1e-6);
            for (bar, v) in bars(backbeat) {
                // 1 発だけの小節は従来の変化 (ハーフタイムの 3 拍目だけ等)
                if v.len() >= 2 && (!has(&v, 1.0) || !has(&v, 3.0)) {
                    bad.push(format!("{g:?} {seed}: {backbeat} {} 小節目 {v:?}", bar + 1));
                }
            }
            if off {
                for (bar, v) in bars("ohat") {
                    // スウィングで 8 分の裏は動かない (16 分の裏だけ遅れる)
                    if v.iter().any(|x| (x.fract() - 0.5).abs() > 1e-6) {
                        bad.push(format!("{g:?} {seed}: ohat {} 小節目 {v:?}", bar + 1));
                    }
                }
            }
            let first = s
                .sections
                .iter()
                .find(|x| x.kind == SectionKind::Drop)
                .unwrap();
            let names = ["hat", backbeat, "ohat", "perc"];
            let tracks = || {
                names
                    .iter()
                    .filter_map(|n| s.tracks.iter().find(|t| t.name == *n))
                    .flat_map(|t| t.clips.iter().filter(|c| c.param.is_none()))
            };
            // 刻みが入る小節 (psytrance は山の頭の 8 小節でドラムを抜く。docs/genres/psytrance.md 2 章)
            let (a, e) = (first.at, first.at + first.bars);
            let head = tracks()
                .map(|c| c.at.bar)
                .filter(|b| (a..e).contains(b))
                .min()
                .unwrap_or(a);
            let clips: Vec<String> = tracks()
                .filter(|c| c.at.bar == head)
                .map(|c| c.clip.clone())
                .collect();
            kinds.insert(clips.join(" "));
        }
        if kinds.len() < 4 {
            bad.push(format!("{g:?}: 最初のドロップの刻みの組 {kinds:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ビルドのベース (感想 2026-12「スネアロールで急にベースが無くなる」): 直前のセクションの最後の小節にベースの音がある
/// ビルドは、ロールの区間 (後半。最後の小節は転調の準備の音があり得るので除く) もベースが鳴り続け、無いビルドは鳴らない
#[test]
fn build_keeps_bass() {
    let mut bad = vec![];
    let (mut with, mut without) = (0, 0);
    for g in heavy_genres() {
        for seed in 1..=12 {
            let s = generate(g, seed, &Options::default());
            let bass = stats::expand(&s, "bass");
            let any = |a: u32, e: u32| {
                let (a, e) = ((a - 1) as f64 * 4.0, (e - 1) as f64 * 4.0);
                bass.iter()
                    .any(|x| x.beat < e - 1e-6 && x.beat + x.dur > a + 1e-6)
            };
            for (i, sec) in s.sections.iter().enumerate() {
                if !sec.name.starts_with("build") {
                    continue;
                }
                let prev = &s.sections[i - 1];
                let last = prev.at + prev.bars - 1;
                // 転調の準備の根音 (`mod_bass`。ベースが無い所に足す) と、ブレイクのピアノのストライドの左手 (`bk_*_low`。伴奏が
                // 編曲の後にベースのトラックへ置く。happy-hardcore のピアノ・ブレイク) はベースが鳴っていたことに数えない
                let herald = s.tracks.iter().filter(|t| t.name == "bass").any(|t| {
                    t.clips.iter().any(|pl| {
                        (pl.clip == "mod_bass"
                            || (pl.clip.starts_with("bk_") && pl.clip.ends_with("_low")))
                            && (pl.at.bar..pl.at.bar + pl.loops).contains(&last)
                    })
                });
                let had = !herald && any(last, last + 1);
                let has = any(sec.at + sec.bars / 2, sec.at + sec.bars - 1);
                if had {
                    with += 1
                } else {
                    without += 1
                }
                if had != has && !(KICK_BASS.contains(&g) && !has) {
                    bad.push(format!(
                        "{g:?} {seed} {}: 直前 {had}・ロール中 {has}",
                        sec.name
                    ));
                }
            }
        }
    }
    println!("直前にベースのあるビルド {with}・無いビルド {without}");
    // 全ジャンルを合わせた数の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!(with >= 10 && without >= 10, "{with} {without}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// euphoric のクライマックス (最後の山のドロップ) は全トラックが 8 分 3 連の格子に乗る (grid.rs): 3 連のセクションに頭の
/// ある音は 1/3 拍の倍数で、拍の中の 3 連の音がある。ほかのジャンルに 3 連のセクションは無い
#[test]
fn euphoric_climax_triplet() {
    for g in GENRES {
        let p = plan_for(g.def(), 1, &Options::default());
        let n = p
            .secs
            .iter()
            .filter(|s| s.grid == grid::Grid::Triplet)
            .count();
        assert_eq!(n > 0, g == Genre::Euphoric, "{g:?}: 3 連のセクション {n}");
    }
    for seed in 1..=40 {
        let p = plan_for(Genre::Euphoric.def(), seed, &Options::default());
        let s = generate(Genre::Euphoric, seed, &Options::default());
        let secs: Vec<&Sec> = p
            .secs
            .iter()
            .filter(|s| s.grid == grid::Grid::Triplet)
            .collect();
        let last = p.secs.iter().rfind(|s| s.part == Drop).unwrap();
        assert!(
            secs.iter().any(|x| x.at == last.at),
            "{seed}: 最後のドロップが 3 連でない"
        );
        let mut off = vec![];
        let mut trip = 0;
        for t in &s.tracks {
            for pl in t.clips.iter().filter(|c| c.param.is_none()) {
                let c = &s.clips[&pl.clip];
                let Some(seq) = &c.notes else { continue };
                for k in 0..pl.loops {
                    let mut b = beat_of(pl.at) + k as f64 * c.body_len() - c.pickup;
                    for tok in &seq.0 {
                        let (d, note) = match tok {
                            Token::Note { dur, .. } => (*dur, true),
                            Token::Rest { dur } => (*dur, false),
                            Token::Bar => continue,
                        };
                        let inside = secs.iter().any(|x| {
                            ((x.at - 1) as f64 * 4.0..(x.end() - 1) as f64 * 4.0)
                                .contains(&(b + 1e-9))
                        });
                        if note && inside {
                            let f = (b * 3.0 - (b * 3.0).round()).abs();
                            if f > 1e-6 {
                                off.push(format!("{} {} 拍 {b:.3}", t.name, pl.clip));
                            } else if (b - b.round()).abs() > 1e-6 {
                                trip += 1;
                            }
                        }
                        b += d;
                    }
                }
            }
        }
        assert!(off.is_empty(), "{seed}: 3 連の格子に乗らない音 {off:?}");
        assert!(trip > 100, "{seed}: 拍の中の 3 連の音 {trip}");
    }
}

/// 構成の雛形 (docs/form_per_genre.md): 回答 1 回目の deep-house の型 1 をそのまま書いた試験用の雛形
mod form_template {
    use super::*;
    use form::{FormSec, FormTemplate, Role::*};

    const S: FormSec = FormSec::DEFAULT;
    pub(super) const DEEP: &[FormTemplate] = &[FormTemplate {
        weight: 0.8,
        arc: form::Arc::Two,
        secs: &[
            FormSec {
                part: Intro,
                name: "groove in",
                bars: &[(16, 1.0)],
                energy: (2, 2),
                plays: Some(&[Kick, Hat, Chords]),
                ..S
            },
            FormSec {
                part: Verse,
                name: "bass in",
                bars: &[(16, 0.5), (32, 0.5)],
                energy: (3, 3),
                plays: Some(&[Kick, Bass, Hat, Clap, Chords]),
                ..S
            },
            FormSec {
                part: Drop,
                name: "elements in",
                bars: &[(16, 0.5), (32, 0.5)],
                energy: (4, 4),
                plays: Some(&[Kick, Bass, Hat, Clap, Chords, Arp, Lead]),
                ..S
            },
            FormSec {
                part: Break,
                name: "mini break",
                bars: &[(8, 0.5), (16, 0.5)],
                energy: (2, 2),
                plays: Some(&[Chords, Fx]),
                ..S
            },
            FormSec {
                part: Drop,
                name: "groove B",
                bars: &[(32, 1.0)],
                energy: (4, 5),
                plays: None,
                ..S
            },
            FormSec {
                part: Outro,
                name: "strip out",
                bars: &[(16, 1.0)],
                energy: (2, 3),
                plays: Some(&[Kick, Bass, Hat, Clap]),
                ..S
            },
        ],
    }];

    fn deep() -> &'static GenreDef {
        Box::leak(Box::new(GenreDef {
            form_templates: DEEP,
            ..Genre::DeepHouse.def().clone()
        }))
    }

    /// 組み込みのジャンルの雛形は検査を通る (今は 0 個)、試験用の雛形も通り、壊した雛形は弾く
    #[test]
    fn form_templates_check() {
        for g in genres() {
            assert_eq!(
                form::check_templates(g),
                Vec::<String>::new(),
                "{}",
                g.id.as_str()
            );
        }
        assert_eq!(form::check_templates(deep()), Vec::<String>::new());
        let bad = Box::leak(Box::new(GenreDef {
            form_templates: &[FormTemplate {
                weight: 1.0,
                arc: form::Arc::Two,
                secs: &[FormSec {
                    part: Drop,
                    bars: &[(4, 1.0)],
                    energy: (0, 6),
                    gap: 0.5,
                    ..S
                }],
            }],
            ..Genre::DeepHouse.def().clone()
        }));
        let e = form::check_templates(bad);
        // 最後がアウトロでない・4 小節のドロップ (4 小節はドロップ以外だけ)・エネルギー・次がドロップでない gap・短すぎる
        assert!(e.len() >= 5, "{e:?}");
    }

    /// 雛形のジャンルは雛形の並びどおりに構成ができ (先頭にセットアップ 8 小節)、譜面として通る
    #[test]
    fn form_template_compose() {
        let g = deep();
        let mut lens = BTreeSet::new();
        for seed in 1..=8 {
            let p = plan_for(g, seed, &Options::default());
            assert_eq!((p.secs[0].part, p.secs[0].bars), (Setup, 8));
            assert!(p.secs[0].tpl.is_none());
            // 雛形の行ごとにまとめる (32 小節のドロップは 16 + 16 の 2 セクション)
            let mut rows: Vec<(&str, Part, u32)> = vec![];
            for s in &p.secs[1..] {
                let t = s.tpl.unwrap();
                match rows.last_mut() {
                    Some(r) if r.0 == t.name && s.part == Drop && r.2 == 16 && s.bars == 16 => {
                        r.2 += 16
                    }
                    _ => rows.push((t.name, s.part, s.bars)),
                }
            }
            assert_eq!(rows.len(), DEEP[0].secs.len(), "{seed}: {rows:?}");
            for (r, t) in rows.iter().zip(DEEP[0].secs) {
                assert_eq!((r.0, r.1), (t.name, t.part), "{seed}");
                assert!(t.bars.iter().any(|b| b.0 == r.2), "{seed}: {}", t.name);
            }
            assert!(p.secs.iter().all(|s| s.part != Drop || s.bars == 16));
            lens.insert(p.bars);
            let s = generate(g, seed, &Options::default());
            let secs = s.bars as f64 * 240.0 / s.tempo[0].bpm;
            assert!((120.0..=300.0).contains(&secs), "{seed}: {secs} 秒");
            assert_eq!(Score::from_yaml(&s.to_yaml().unwrap()).unwrap(), s);
            assert_eq!(generate(g, seed, &Options::default()), s);
        }
        // 小節数の候補を引いている
        assert!(lens.len() > 1, "{lens:?}");
    }
}

/// 雛形を宣言したジャンル (docs/form_per_genre.md): 60 曲の構成がどれも宣言した雛形のどれかの並び (32 小節のドロップは 16 + 16)・
/// 候補の小節数で、譜面のセクションに呼び名 (`label`) が載り、`plays` (`half` の後半は `Half::plays`) に無い役のトラックが鳴らず、
/// 雛形の割合が重みから 0.15 以内。`--nocapture` で雛形の割合・行ごとの
/// 小節数の分布・曲の長さを出す
#[test]
fn form_templates_followed() {
    use std::collections::BTreeMap;
    let mut bad = vec![];
    for g in heavy_genres() {
        let d = g.def();
        let n = 60;
        let mut used = vec![0u32; d.form_templates.len()];
        let mut lens: BTreeMap<(usize, &str), BTreeMap<u32, u32>> = BTreeMap::new();
        let mut secs = vec![];
        for seed in 1..=n {
            let p = plan_for(d, seed, &Options::default());
            let s = generate(g, seed, &Options::default());
            secs.push(s.bars as f64 * 240.0 / s.tempo[0].bpm);
            let mut rows: Vec<(&form::FormSec, u32)> = vec![];
            // セットアップ (雛形の行の無いセクション) は雛形の行に数えない (`Trick::Setup(0)` の型は無い)
            for x in p.secs.iter().filter(|x| x.part != Setup) {
                let t = x.tpl.unwrap();
                // 1 行を分けたセクション (32 小節の山は 16 + 16、ユーロビートの 16 小節のリフ・A / B メロは 8 + 8) は 1 行
                match rows.last_mut() {
                    Some(r) if std::ptr::eq(r.0, t) => r.1 += x.bars,
                    _ => rows.push((t, x.bars)),
                }
            }
            let k = d.form_templates.iter().position(|t| {
                t.secs.len() == rows.len()
                    && t.secs
                        .iter()
                        .zip(&rows)
                        .all(|(a, r)| std::ptr::eq(a, r.0) && a.bars.iter().any(|b| b.0 == r.1))
            });
            let Some(k) = k else {
                bad.push(format!("{g:?} {seed}: 雛形どおりでない"));
                continue;
            };
            used[k] += 1;
            for r in &rows {
                *lens
                    .entry((k, r.0.name))
                    .or_default()
                    .entry(r.1)
                    .or_default() += 1;
            }
            // `Trick::Lift` の行は頭で上げる転調 (キーが上がる)
            if let Some(x) = p
                .secs
                .iter()
                .find(|x| x.tpl.is_some_and(|t| t.has(form::Trick::Lift)))
            {
                let key = |bar: u32| s.key.iter().rfind(|k| k.at.bar <= bar).unwrap().root.midi;
                if !(1..=3).contains(&(key(x.at) - key(x.at - 1)).rem_euclid(12)) {
                    bad.push(format!("{g:?} {seed}: {} 小節で上げる転調が無い", x.at));
                }
            }
            for (x, y) in p.secs.iter().zip(&s.sections) {
                if y.label != x.tpl.map_or("", |t| t.name) {
                    bad.push(format!("{g:?} {seed}: 呼び名 {}", y.label));
                }
                // `plays` (`half` の行の後半は `Half::plays`) に無い役のトラックは、その区間で音の配置を始めない
                let Some(t) = x.tpl else { continue };
                let mid = form::half_of(&p, x).map_or(x.end(), |h| h.1.clamp(x.at, x.end()));
                for (a, e, plays) in [
                    (x.at, mid, t.plays),
                    (mid, x.end(), t.half.and_then(|h| h.plays)),
                ] {
                    let Some(plays) = plays else { continue };
                    for tr in &s.tracks {
                        if form::Role::of(&tr.name).is_none_or(|r| plays.contains(&r)) {
                            continue;
                        }
                        if let Some(c) = tr.clips.iter().find(|c| {
                            c.param.is_none()
                                && (a..e).contains(&c.at.bar)
                                && s.clips[&c.clip].notes.is_some()
                        }) {
                            bad.push(format!(
                                "{g:?} {seed}: {} の {}〜{} 小節に {} ({})",
                                t.name, a, e, tr.name, c.clip
                            ));
                        }
                    }
                }
            }
        }
        let total: f64 = d.form_templates.iter().map(|t| t.weight).sum();
        for (k, t) in d.form_templates.iter().enumerate() {
            let share = used[k] as f64 / n as f64;
            println!(
                "{g:?} 雛形 {} ({:?}): {share:.2} (重み {:.2})",
                k + 1,
                t.arc,
                t.weight / total
            );
            if (share - t.weight / total).abs() > 0.15 {
                bad.push(format!("{g:?} 雛形 {}: {share:.2}", k + 1));
            }
        }
        for ((k, name), m) in &lens {
            println!("{g:?} 雛形 {} {name}: {m:?}", k + 1);
        }
        secs.sort_by(f64::total_cmp);
        println!(
            "{g:?} 曲の長さ: 最短 {:.0} 秒・中央 {:.0} 秒・最長 {:.0} 秒",
            secs[0],
            secs[secs.len() / 2],
            secs[secs.len() - 1]
        );
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 雛形の行の `Trick::Build` (歌もの型でもビルドの編曲) のビルドは、ブレイク明けならキックのフェードイン (`fx.eq.hp`) とスネアロールが
/// あり、譜面のセクション名は "build"。`Trick::Roll` の行 (落ちサビ) は次が山なら最後の 4 小節にスネアロールがある
/// (happy-hardcore・breakbeat-hardcore・j-core。docs/form_per_genre.md 9 章)
#[test]
fn song_build_roll() {
    let mut bad = vec![];
    for g in heavy_genres() {
        let d = g.def();
        let has = |t| {
            d.form_templates
                .iter()
                .any(|x| x.secs.iter().any(|r| r.has(t)))
        };
        let (want_build, want_roll) = (has(form::Trick::Build), has(form::Trick::Roll));
        if !want_build && !want_roll {
            continue;
        }
        let (mut builds, mut faded, mut rolled, mut quiets, mut q_rolled) = (0, 0, 0, 0, 0);
        for seed in SEEDS.iter().copied().chain(100..120) {
            let p = plan_for(d, seed, &Options::default());
            let s = generate(g, seed, &Options::default());
            let roll_in = |a: u32, e: u32| {
                s.tracks
                    .iter()
                    .filter(|t| t.name == "snare")
                    .flat_map(|t| &t.clips)
                    .any(|c| {
                        c.param.is_none()
                            && c.clip.starts_with("roll")
                            && (a..e).contains(&c.at.bar)
                    })
            };
            let trick = |x: &Sec, t| x.tpl.is_some_and(|r| r.has(t));
            for w in p.secs.windows(2) {
                let (x, y) = (&w[0], &w[1]);
                if x.part == Break && trick(y, form::Trick::Build) {
                    builds += 1;
                    let name = s
                        .sections
                        .iter()
                        .find(|z| z.at == y.at)
                        .map(|z| z.name.as_str());
                    if !name.is_some_and(|n| n.starts_with("build")) {
                        bad.push(format!("{g:?} {seed} {}: セクション名 {name:?}", y.at));
                    }
                    if super::sound::auto_at(&s, "kick", "fx.eq.hp", y.at).is_some() {
                        faded += 1;
                    } else {
                        bad.push(format!("{g:?} {seed} {}: キックのフェードインが無い", y.at));
                    }
                    if roll_in(y.at, y.end()) {
                        rolled += 1;
                    } else {
                        bad.push(format!("{g:?} {seed} {}: ビルドにスネアロールが無い", y.at));
                    }
                }
                if trick(x, form::Trick::Roll) && y.part == Drop && x.bars >= 8 {
                    quiets += 1;
                    if roll_in(x.end() - 4, x.end()) {
                        q_rolled += 1;
                    } else {
                        bad.push(format!(
                            "{g:?} {seed} {}: 最後の 4 小節にスネアロールが無い",
                            x.at
                        ));
                    }
                }
            }
        }
        println!(
            "{g:?}: ブレイク明けのビルド {builds} (フェード {faded}・ロール {rolled})、ロールの行 → 山 {quiets} (ロール {q_rolled})"
        );
        if want_build && builds == 0 {
            bad.push(format!(
                "{g:?}: ブレイク明けの `Trick::Build` のビルドが無い"
            ));
        }
        if want_roll && quiets == 0 {
            bad.push(format!("{g:?}: 山の前の `Trick::Roll` の行が無い"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 漸進型・グルーヴ型の、ビルドを通らない山の前 (ヴァース / ブレイク → ドロップ) の最後 4 小節のスネアロール (4 分 → 32 分):
/// ロールを使わないジャンル (`GenreDef::groove_roll` が false。acid-house・deep-house・french-house・nu-disco) は、どのドロップの
/// 前にもスネアのロールが 0 件。ほかの漸進型・グルーヴ型は今まで通り入る (行の `plays` がクラップの役を抜く所を除き、境界の全部)
#[test]
fn groove_roll_into_drop() {
    let mut bad = vec![];
    for g in heavy_genres() {
        let d = g.def();
        if !matches!(d.form.shape, form::Shape::Progressive | form::Shape::Groove) {
            continue;
        }
        let (mut want, mut got) = (0, 0);
        for seed in 1..=20 {
            let p = plan_for(d, seed, &Options::default());
            let s = generate(g, seed, &Options::default());
            let rolls: Vec<u32> = s
                .tracks
                .iter()
                .filter(|t| t.name == "snare")
                .flat_map(|t| &t.clips)
                .filter(|c| c.param.is_none() && c.clip.starts_with("roll"))
                .map(|c| c.at.bar)
                .collect();
            for w in p.secs.windows(2) {
                let (x, y) = (&w[0], &w[1]);
                if y.part != Part::Drop {
                    continue;
                }
                let before = rolls.iter().filter(|&&r| x.at <= r && r < x.end()).count();
                if !d.groove_roll {
                    if before > 0 {
                        bad.push(format!("{g:?} {seed}: {} 小節の前にスネアのロール", y.at));
                    }
                    continue;
                }
                let clap = x
                    .tpl
                    .is_none_or(|t| t.plays.is_none_or(|r| r.contains(&form::Role::Clap)));
                if matches!(x.part, Part::Verse | Part::Break) && x.bars >= 8 && clap {
                    want += 1;
                    got += rolls.contains(&(x.end() - 4)) as usize;
                }
            }
        }
        println!(
            "{g:?}: 4 小節のロール {got} / {want} (groove_roll {})",
            d.groove_roll
        );
        if d.groove_roll && got != want {
            bad.push(format!("{g:?}: ロール {got} / {want}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 共通の編曲が動かす音量・フィルタ・残響・幅は、動かした後にトラックの静的な値へ戻る。編曲は音色を選ぶ前に走るので、
/// 戻し先を数字で書くと、後の段 (`swap_inst`・`vary`・`stereo` など) が変えた静的な値が最初の点より後で一度も鳴らない
/// (`compose::REST`)。ジャンルが曲を通して自分の掃引で持つもの (`OWN`) は除く
#[test]
fn automation_rests_at_static() {
    use crate::fx::FxSpec;
    use crate::score::Instrument;
    let mut bad = std::collections::BTreeMap::<String, (usize, String)>::new();
    for g in heavy_genres() {
        for seed in 1..=24 {
            let d = generate_draft(g, seed, &Options::default());
            for t in &d.tracks {
                let fx = |f: fn(&FxSpec) -> Option<f32>| t.fx.iter().find_map(f);
                let low = matches!(t.name.as_str(), "bass" | "tri" | "kick" | "snare");
                let rests = [
                    ("volume", low.then_some(t.volume)),
                    (
                        "filter.cutoff",
                        match &t.inst {
                            Instrument::Synth(s) if t.name == "bass" => Some(s.filter.cutoff),
                            _ => None,
                        },
                    ),
                    (
                        "fx.reverb.mix",
                        fx(|f| match f {
                            FxSpec::Reverb(r) => Some(r.mix),
                            _ => None,
                        }),
                    ),
                    (
                        "fx.delay.mix",
                        fx(|f| match f {
                            FxSpec::Delay(d) => Some(d.mix),
                            _ => None,
                        }),
                    ),
                    (
                        "fx.width.amount",
                        fx(|f| match f {
                            FxSpec::Width(w) => Some(w.amount),
                            _ => None,
                        }),
                    ),
                ];
                for (param, rest) in rests {
                    let Some(rest) = rest else { continue };
                    if OWN.contains(&(g.name(), t.name.as_str(), param)) {
                        continue;
                    }
                    let vals: Vec<f32> = t
                        .clips
                        .iter()
                        .filter(|c| c.param.as_deref() == Some(param))
                        .flat_map(|c| d.clips[&c.clip].env.iter().flat_map(|e| &e.0))
                        .map(|x| x.1)
                        .collect();
                    if !vals.is_empty() && !vals.iter().any(|v| (v - rest).abs() <= 0.005 * rest) {
                        let e = bad
                            .entry(format!("{} {} {param}", g.name(), t.name))
                            .or_insert((0, format!("seed {seed}: 静的 {rest}、動き {vals:?}")));
                        e.0 += 1;
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "静的な値へ戻らない: {bad:#?}");
}

/// ジャンルが曲を通して自分の掃引で持つもの (ジャンル, トラック, param)
const OWN: &[(&str, &str, &str)] = &[
    // 303 のつまみ
    ("acid-house", "bass", "filter.cutoff"),
    ("peak-time", "bass", "filter.cutoff"),
    // フィルタを開く入りの後も 1200 Hz のまま (戻すと曲ごとの音量のばらつきが上限を超える)
    ("melodic-dubstep", "bass", "filter.cutoff"),
];

/// 同じトラックに、同じ時刻に始まる同じ高さの音が 2 つ無い (同じ clip を 2 回置くと 3 dB ほど大きく鳴る)
#[test]
fn no_doubled_notes() {
    let mut bad = std::collections::BTreeMap::<String, (BTreeSet<u64>, usize, String)>::new();
    // 意図した重なり (ジャンル, トラック): 周期が拍とずれるループを元のパーカッションに重ね、たまに同じ打点に来る
    const LAYERED: &[(&str, &str)] = &[("minimal-techno", "perc")];
    for g in heavy_genres() {
        for seed in 1..=24 {
            let d = generate_draft(g, seed, &Options::default());
            for t in &d.tracks {
                if LAYERED.contains(&(g.name(), t.name.as_str())) {
                    continue;
                }
                for (b, m, x, y) in stats::doubled(&d, &t.name) {
                    let e = bad
                        .entry(format!("{} {}", g.name(), t.name))
                        .or_insert_with(|| {
                            let bar = b / 4.0 + 1.0;
                            (
                                BTreeSet::new(),
                                0,
                                format!("seed {seed} 小節 {bar} 高さ {m}: {x} / {y}"),
                            )
                        });
                    e.0.insert(seed);
                    e.1 += 1;
                }
            }
        }
    }
    let bad: Vec<String> = bad
        .iter()
        .map(|(k, v)| format!("{k}: {} 曲 {} 音、例 {}", v.0.len(), v.1, v.2))
        .collect();
    assert!(bad.is_empty(), "同じ音が 2 つ鳴る:\n{}", bad.join("\n"));
}

/// 編曲が固定したカットオフ (`Builder::hold`) にも曲ごとの揺らぎ (`sound::vary`) が掛かる: パッド・コード・アルペジオで固定の値を
/// 持つ曲が 12 曲以上あるトラックは、最初に固定した値が曲によって違う (数字のままだと 1〜数種しか出ない)
#[test]
fn held_cutoffs_vary() {
    let mut bad = vec![];
    for g in heavy_genres() {
        let mut vals = std::collections::BTreeMap::<String, Vec<u32>>::new();
        for seed in 1..=24 {
            let d = generate_draft(g, seed, &Options::default());
            for t in &d.tracks {
                if !["pad", "chords", "arp"].contains(&t.name.as_str()) {
                    continue;
                }
                let held = t
                    .clips
                    .iter()
                    .filter(|c| c.param.as_deref() == Some("filter.cutoff"))
                    .find_map(|c| {
                        let e = &d.clips[&c.clip].env.as_ref()?.0;
                        e.iter().all(|x| x.1 == e[0].1).then_some(e[0].1)
                    });
                if let Some(v) = held {
                    vals.entry(t.name.clone()).or_default().push(v as u32);
                }
            }
        }
        for (t, v) in vals.iter().filter(|x| x.1.len() >= 12) {
            let n = v.iter().collect::<BTreeSet<_>>().len();
            if n < 10 {
                bad.push(format!("{} {t}: {} 曲で {n} 種", g.name(), v.len()));
            }
        }
    }
    assert!(bad.is_empty(), "固定した値が揺れない:\n{}", bad.join("\n"));
}

/// 主旋律が 1 音も鳴らないドロップでは、主旋律に場所を空ける伴奏の下げ幅 (`sound::balance`) が dB で半分になっている
/// (`sound::ease_bare_drops`)。後半から主旋律が入るドロップは下げたまま
#[test]
fn bare_drop_backing_eased() {
    let mut bad = vec![];
    let mut seen = BTreeSet::new();
    for g in heavy_genres() {
        for seed in 1..=12 {
            let d = generate_draft(g, seed, &Options::default());
            let bars = |t: &crate::score::Track| -> BTreeSet<u32> {
                t.clips
                    .iter()
                    .filter(|c| c.param.is_none() && !stats::is_roll(&c.clip))
                    .flat_map(|c| {
                        let n = (c.loops as f64 * d.clips[&c.clip].body_len() / 4.0).ceil() as u32;
                        c.at.bar..c.at.bar + n.max(1)
                    })
                    .collect()
            };
            let sung: BTreeSet<u32> = d
                .tracks
                .iter()
                .filter(|t| {
                    ["lead", "riff", "lead_alt", "keys", "keys_pno", "vox"]
                        .contains(&t.name.as_str())
                })
                .flat_map(bars)
                .collect();
            for s in d.sections.iter().filter(|s| s.kind == SectionKind::Drop) {
                let on = sung.range(s.at..s.at + s.bars).count();
                for t in &d.tracks {
                    // 主旋律のあるドロップの下げ幅 (dB。和音はハウス以外)
                    let full = match t.name.as_str() {
                        "pad" => 7.0,
                        "pad2" => 4.0,
                        "arp" => 3.0,
                        "chords" if !g.def().arrange.house => 2.0,
                        _ => continue,
                    };
                    if bars(t).range(s.at..s.at + s.bars).next().is_none() {
                        continue;
                    }
                    let at = |param: &dyn Fn(&str) -> bool| {
                        t.clips
                            .iter()
                            .filter(|c| c.at.bar <= s.at && c.param.as_deref().is_some_and(param))
                            .max_by_key(|c| c.at.bar)
                            .map(|c| d.clips[&c.clip].env.as_ref().unwrap().0[0].1)
                    };
                    // 下げている間の幅 (最後の `width`) は下げ幅の逆数
                    let n = t.fx.iter().filter(|f| f.name() == "width").count();
                    let last = format!("fx.width{n}.amount");
                    let wide = at(&|x| x == last).map_or(0.0, |w| 20.0 * w.log10());
                    // 構成の行 (`plays`) が主旋律を抜くドロップなどは、もともと下げていない
                    if wide < 0.2 {
                        continue;
                    }
                    let want = match on {
                        0 => full / 2.0,
                        _ if on * 2 >= s.bars as usize => full,
                        _ => continue,
                    };
                    let mut dbs = vec![wide];
                    if on == 0 {
                        seen.insert(g.name());
                        // パッドはドロップの音量を自分で上げ直すジャンルがある
                        if !t.name.starts_with("pad") {
                            dbs.push(
                                at(&|x| x == "volume")
                                    .map_or(0.0, |v| -20.0 * (v / t.volume).log10()),
                            );
                        }
                    }
                    if dbs.iter().any(|x| (x - want).abs() > 0.2) {
                        bad.push(format!(
                            "{} {seed} {} ({} 小節目) {}: 幅・音量 {dbs:.1?} dB ({want} dB のはず)",
                            g.name(),
                            s.name,
                            s.at,
                            t.name
                        ));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(
        !all_heavy() || seen.len() >= 6,
        "対象のジャンルが少ない: {seen:?}"
    );
}

/// 区切りのドラムのフィル (`fills::vary`): 同じ型ばかりにならない、1 曲で何種類か使う、主旋律が混む小節では短い型か
/// キック抜き、タムは表に書いたジャンルだけ。型はキックのリズム変化も 1 種類と数える (4 小節ごとに必ず入るキックの刻み `hs_kick_8`・`gb_kick_8` は除く)
#[test]
fn drum_fill_variety() {
    use crate::compose::fills::FILLS;
    const N: u64 = 48;
    let mut bad = vec![];
    for g in heavy_genres() {
        let table = g.def().rhythm.fills;
        let mut count = std::collections::BTreeMap::<String, u32>::new();
        let (mut kinds, mut busy) = (0, (0, 0));
        for seed in 1..=N {
            let p = plan_for(g.def(), seed, &Options::default());
            let d = generate_draft(g, seed, &Options::default());
            let mut song = BTreeSet::new();
            let mel: Vec<f64> = ["lead", "riff", "lead_alt", "keys", "keys_pno", "vox"]
                .iter()
                .flat_map(|t| stats::expand(&d, t))
                .map(|e| e.beat)
                .collect();
            for t in &d.tracks {
                for c in t.clips.iter().filter(|c| c.param.is_none()) {
                    // `_t3` は 3 連のセクションの版
                    let name = c.clip.trim_end_matches("_t3");
                    let kind = match t.name.as_str() {
                        "snare" | "toms" if name.starts_with("fill") => name.trim_end_matches("_t"),
                        "brk" if name.contains("fill") => "brk",
                        "kick"
                            if ["acc_", "roll", "stop", "suck", "pitch"]
                                .iter()
                                .any(|x| name.contains(x)) =>
                        {
                            name.split("_y").next().unwrap()
                        }
                        _ => continue,
                    };
                    let bar = c.at.bar;
                    let Some(s) = p.secs.iter().find(|s| s.at <= bar && bar < s.end()) else {
                        continue;
                    };
                    if !matches!(
                        s.part,
                        Part::Drop
                            | Part::Verse
                            | Part::AMelo
                            | Part::Riff
                            | Part::ThemeA
                            | Part::ThemeB
                    ) {
                        continue;
                    }
                    *count.entry(kind.to_string()).or_default() += 1;
                    song.insert(kind.to_string());
                    let at = bar as f64 * 4.0 - 2.0;
                    let on: BTreeSet<i64> = mel
                        .iter()
                        .filter(|&&b| b >= at - 1e-6 && b < at + 2.0 - 1e-6)
                        .map(|b| (b * 4.0).round() as i64)
                        .collect();
                    // スネアの 16 分のまま残す小節 (キメ・転調の直前・ギャップ) は除く
                    let kept = p.kime == Some(bar)
                        || p.mod_at(bar + 1).is_some()
                        || (bar + 1 == s.end() && matches!(s.var, form::Var::Gap(_)));
                    if t.name != "kick" && on.len() >= 3 && kind.starts_with("fill") && !kept {
                        busy.1 += 1;
                        busy.0 +=
                            ["fill_cut", "fill_1", "fill_2", "fill_332"].contains(&kind) as u32;
                    }
                }
            }
            let tom = table
                .iter()
                .any(|(n, _)| ["fill_snt", "fill_tom"].contains(n))
                || [Genre::Synthwave, Genre::Eurobeat].contains(&g);
            if !tom && d.tracks.iter().any(|t| t.name == "toms") {
                bad.push(format!("{} {seed}: タムのトラックがある", g.name()));
            }
            kinds += song.len();
        }
        let all: u32 = count.values().sum();
        let (top, n) = count.iter().max_by_key(|x| x.1).unwrap();
        let share = *n as f64 / all as f64;
        let per = kinds as f64 / N as f64;
        println!(
            "{}: 一番多い型 {top} {share:.2}、1 曲 {per:.1} 種、主旋律が混む小節の短い型 {}/{} {count:?}",
            g.name(),
            busy.0,
            busy.1
        );
        assert!(
            table
                .iter()
                .all(|(n, _)| FILLS.iter().any(|f| f.name == *n))
        );
        // 区切りのフィルそのものが少ない (1 曲に 4 回前後) ジャンル
        let few = [Genre::MinimalTechno, Genre::TechHouse].contains(&g);
        if share > 0.4 || per < if few { 3.5 } else { 4.0 } || busy.0 != busy.1 {
            bad.push(format!("{}: {share:.2} {per:.1} {busy:?}", g.name()));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
