//! 和声 (転調・借用和音・dim / sus・ビルドの進行) の回帰テスト

use super::common::*;
use crate::compose::internals::*;
use crate::compose::public::*;
use crate::score::{Follow, Scale, Score, SectionKind};
use std::collections::{BTreeMap, BTreeSet};

/// 転調の手法・借用和音の種類がシードとジャンルで複数出て、その箇所で各パートの音がコードとぶつからない
/// (同時に鳴る持続音どうしの半音の衝突の割合。彩りの小節が全体より極端に多くない)
#[test]
fn harmony_variety_and_clashes() {
    use std::collections::BTreeMap;
    let mut methods: BTreeMap<u8, BTreeSet<&str>> = BTreeMap::new();
    let mut colors: BTreeMap<u8, BTreeMap<&str, usize>> = BTreeMap::new();
    let mut bad = vec![];
    let mut total = Clashes::default();
    let mut places: BTreeMap<u8, [usize; 5]> = BTreeMap::new();
    for g in heavy_genres() {
        for seed in SEEDS.iter().copied().chain(100..130) {
            let p = plan_for(g.def(), seed, &Options::default());
            for m in &p.mods {
                methods.entry(g as u8).or_default().insert(m.method.label());
            }
            for c in &p.colors {
                *colors.entry(g as u8).or_default().entry(c).or_default() += 1;
            }
            if !SEEDS.contains(&seed) && seed >= 110 {
                continue; // 衝突の計測は 15 シードまで (時間短縮)
            }
            let s = generate(g, seed, &Options::default());
            for (a, b) in places
                .entry(g as u8)
                .or_default()
                .iter_mut()
                .zip(color_places(&s))
            {
                *a += b;
            }
            let c = clashes(&s);
            for (a, b) in [
                (&mut total.steps, c.steps),
                (&mut total.clashes, c.clashes),
                (&mut total.colored_steps, c.colored_steps),
                (&mut total.colored_clashes, c.colored_clashes),
            ] {
                *a += b;
            }
            if c.rate() > 0.12 || (c.colored_steps >= 64 && c.colored_rate() > 0.15) {
                bad.push(format!(
                    "{g:?} {seed}: 衝突 {:.3} (彩りの小節 {:.3}, {} 16 分)",
                    c.rate(),
                    c.colored_rate(),
                    c.colored_steps
                ));
            }
        }
    }
    println!(
        "衝突: 全体 {:.3} / 彩りの小節 {:.3}",
        total.rate(),
        total.colored_rate()
    );
    for (g, m) in &methods {
        println!("転調 {g}: {m:?}");
    }
    for (g, c) in &colors {
        println!("彩り {g}: {c:?}");
    }
    // sus / dim の場所と量は dim_and_sus_places で確かめる
    for (g, p) in &places {
        println!(
            "sus/dim の場所 {g}: 直前 {} / 頂点 {} / 末尾 {} / 転調 {} / それ以外 {}",
            p[0], p[1], p[2], p[3], p[4]
        );
    }
    // 全ジャンルを合わせた数・割合の判定は、IBGM_GENRES で絞ったときは飛ばす
    let all_methods: BTreeSet<&str> = methods.values().flatten().copied().collect();
    if all_heavy() {
        assert!(all_methods.len() >= 5, "{all_methods:?}");
        for g in [Genre::Eurobeat, Genre::Chiptune] {
            assert!(methods[&(g as u8)].len() >= 2, "{g:?}");
        }
    }
    for g in heavy_genres() {
        // テクノ・サイケデリックトランスは借用和音を入れない (和音の停滞と、スタブ・アルペジオをスケール内の音だけにする。
        // docs/genres.md「テクノ」) ので、彩りは場所で決める sus / dim だけ
        // サイケデリックトランスも同じ (1 和音の持続)。フレンチハウスは同じ 2 小節のループの和音をビルドも含めて曲の最初から
        // 最後まで回す (ユーザーの仕様。docs/genres/french-house.md 11 章) ので、彩りが無くてよい
        // 構成の雛形でドロップの直後のブレイク (sus2 の場所) が無く、ドロップの前が V で終わらないジャンルは場所が無いので 0
        // (psytrance。docs/genres/psytrance.md 4 章)
        let post_drop_break = g.def().form_templates.is_empty()
            || g.def().form_templates.iter().any(|t| {
                t.secs
                    .windows(2)
                    .any(|w| w[0].part == Drop && w[1].part == Break)
            });
        // 構成の雛形で、ドロップの前のビルドがどれもドロップの直後 (またはビルドが無い) のジャンルは、サビ前の sus4
        // (ビルドの終わりの V。ヴァースの進行は V で終わるとは限らない) の置き場が無いので 1 種少なく (hard-techno・
        // minimal-techno・detroit-techno・acid-techno。docs/genres/hard-techno.md 14 章、docs/form_per_genre.md 13 章)
        let pre_climax = g.def().form_templates.is_empty()
            || g.def().form_templates.iter().any(|t| {
                t.secs
                    .windows(3)
                    .any(|w| w[1].part == Build && w[0].part != Drop && w[2].part == Drop)
            });
        let min = if matches!(g, Genre::PeakTime | Genre::Psytrance) {
            post_drop_break as usize
        } else if g == Genre::FrenchHouse {
            0
        } else if !pre_climax {
            2
        } else {
            3
        };
        let c = colors.get(&(g as u8)).cloned().unwrap_or_default();
        assert!(c.len() >= min, "{g:?}: {c:?}");
    }
    let kinds: BTreeSet<&str> = colors.values().flat_map(|c| c.keys().copied()).collect();
    if all_heavy() {
        assert!(kinds.len() >= harmony::COLORS.len() - 1, "{kinds:?}");
        assert!(total.rate() < 0.03 && total.colored_rate() < total.rate() * 2.0 + 0.02);
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// dim と sus の場所と量 (docs/harmony.md 8 章): 減三和音を含むコードは 4 小節ブロックの最後の小節の後半 2 拍で
/// 次のコードの根音へ半音で繋ぐものだけ、1 曲に 2 個まで。dim の無い曲が全体の 85% 以上 (ジャンルごとに 8 割以上)。
/// sus は 1 曲に 3 個まで、続くのは 2 小節まで、sus の無い曲が全体の半分以上。ダイアトニックでないコードは全体の 12% 以下
#[test]
fn dim_and_sus_places() {
    let mut bad = vec![];
    let (mut no_dim_all, mut no_sus_all, mut total) = (0, 0, 0);
    let (mut chords, mut chromatic) = (0, 0);
    for g in heavy_genres() {
        let mut no_dim = 0;
        let n = 40;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            let c = chord_colors(&s);
            let id = format!("{g:?} {seed}");
            if c.dims_misplaced > 0 || c.dims > 2 {
                bad.push(format!(
                    "{id}: dim {} (場所外 {})",
                    c.dims, c.dims_misplaced
                ));
            }
            if c.sus > 3 || c.sus_run > 2 {
                bad.push(format!("{id}: sus {} (続く {} 小節)", c.sus, c.sus_run));
            }
            no_dim += (c.dims == 0) as usize;
            no_sus_all += (c.sus == 0) as usize;
            chords += c.chords;
            chromatic += c.chromatic;
        }
        if no_dim * 10 < n as usize * 8 {
            bad.push(format!("{g:?}: dim の無い曲 {no_dim}/{n}"));
        }
        no_dim_all += no_dim;
        total += n as usize;
    }
    println!(
        "dim の無い曲 {no_dim_all}/{total}、sus の無い曲 {no_sus_all}/{total}、非ダイアトニック {:.3}",
        chromatic as f64 / chords as f64
    );
    // 全ジャンルを合わせた数・割合の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!(
            no_dim_all * 100 >= total * 85,
            "dim の無い曲 {no_dim_all}/{total}"
        );
        assert!(no_sus_all * 2 >= total, "sus の無い曲 {no_sus_all}/{total}");
        assert!(chromatic as f64 / chords as f64 <= 0.12);
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 転調する曲では、転調の 2 小節以上前から予兆 (新しいキーへ近づく和音・ライザー) があり、予兆の手法が複数出る。
/// 転調は 4 小節グリッド上
#[test]
fn modulation_is_foreshadowed() {
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    let mut leads: BTreeMap<u32, usize> = BTreeMap::new();
    let mut places = [0; 2];
    let mut bad = vec![];
    for g in GENRES {
        for seed in 1..=40 {
            let p = plan_for(g.def(), seed, &Options::default());
            if p.mods.is_empty() {
                continue;
            }
            let s = generate(g, seed, &Options::default());
            for (k, x) in p.mods.iter().enumerate() {
                let m = x.bar;
                assert_eq!(
                    (m - 1) % 4,
                    0,
                    "{g:?} {seed}: 転調が 4 小節グリッドの外 ({m})"
                );
                places[p.secs.iter().any(|x| x.at == m) as usize] += 1;
                for f in &x.fore {
                    *kinds.entry(f).or_default() += 1;
                }
                let lead = foreshadow_lead(&s, k + 1).unwrap_or(0);
                *leads.entry(lead).or_default() += 1;
                if lead < 2 || x.fore.is_empty() {
                    bad.push(format!(
                        "{g:?} {seed}: bar {m} 予兆 {lead} 小節前 {:?}",
                        x.fore
                    ));
                }
            }
        }
    }
    println!("予兆の手法: {kinds:?}");
    println!("予兆の始まり (転調の何小節前: 曲数): {leads:?}");
    println!(
        "転調の位置: サビの途中 {} / セクションの頭 {}",
        places[0], places[1]
    );
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    let harmonic = ["dominant pedal", "ii-V", "rising", "hint"];
    assert!(
        harmonic.iter().filter(|k| kinds.contains_key(*k)).count() >= 3,
        "{kinds:?}"
    );
    // 転調はセクションの頭だけ (以前はダンス系の 16 小節のサビの 9 小節目もあった)
    assert!(places[0] == 0 && places[1] > 0, "{places:?}");
}

/// `track` の `bar` 小節に掛かる音の配置の clip 名 (オートメーションを除く)
pub(super) fn clips_over(s: &Score, track: &str, bar: u32) -> Vec<String> {
    let Some(t) = s.tracks.iter().find(|t| t.name == track) else {
        return vec![];
    };
    t.clips
        .iter()
        .filter(|p| p.param.is_none())
        .filter(|p| {
            let c = &s.clips[&p.clip];
            let len = c.body_len() / 4.0 * p.loops as f64;
            let a = p.at.bar as f64 + (p.at.beat - 1.0) / 4.0 - c.pickup / 4.0;
            a < bar as f64 + 1.0 && a + len + c.pickup / 4.0 > bar as f64
        })
        .map(|p| p.clip.clone())
        .collect()
}

/// 転調はセクションの境界 (新しい展開の頭) でだけ起き、直前のセクションの最後の 1〜2 小節に予兆がある:
/// 和音 (新しいキーの V を根音にするか、新しいキーにしか無い音を含むコード)、ドラム (最後の小節のスネアのロール・フィルか
/// ユーロビートのキメ)、吸い込み (転調の小節頭へ向かうライザー・リバースシンバル・ノイズのスイープか、キメ)。
/// 和音はトラックドライバー (準備なしで上げる手法) では問わない。
/// ダンス系はダブルドロップの 2 つ目では上げない (最初のドロップの頭)。チップチューンは最後の主題 A
#[test]
fn modulation_at_section_head_with_herald() {
    let mut bad = vec![];
    let mut n = 0;
    for g in GENRES {
        for seed in 1..=40 {
            let p = plan_for(g.def(), seed, &Options::default());
            if p.mods.is_empty() {
                continue;
            }
            let s = generate(g, seed, &Options::default());
            for x in &p.mods {
                let (m, semis) = (x.bar, x.semis);
                n += 1;
                let id = format!("{g:?} {seed}: bar {m}");
                let Some(i) = p.secs.iter().position(|x| x.at == m) else {
                    bad.push(format!("{id}: セクションの途中"));
                    continue;
                };
                let prev = &p.secs[i - 1];
                let lift = x.kind == harmony::ModKind::Lift;
                if lift
                    && matches!(g, Genre::PianoHouse | Genre::Uplifting | Genre::Bigroom)
                    && prev.part == Drop
                {
                    bad.push(format!("{id}: ダブルドロップの 2 つ目"));
                }
                // (雛形の 1 行を分けたセクション (32 小節の主題 A は 16 + 16) は行の頭)
                let last_a = p.secs.iter().rfind(|x| x.part == ThemeA);
                let head = last_a.map(|x| form::row_span(&p, x).map_or(x.at, |r| r.0));
                if lift && g == Genre::Chiptune && head != Some(m) {
                    bad.push(format!("{id}: 最後の主題 A ではない"));
                }
                let kime = p.kime == Some(m - 1);
                // 和音: 直前 2 小節 (旧キーの度数) に新しいキーの V の根音か、新しいキーにしか無い音
                let v_root = (semis + 7).rem_euclid(12);
                let in_scale = |pc: i32, t: i32| {
                    (0..7).any(|d| (p.scale.semis(d) + t - pc).rem_euclid(12) == 0)
                };
                let chord = (m - 2..m).any(|b| {
                    p.chords[b as usize - 1].split_whitespace().any(|c| {
                        let rc = crate::score::Chord::parse(c).unwrap().resolve(p.scale);
                        let r = p.scale.semis(rc.root_step) + rc.acc;
                        r.rem_euclid(12) == v_root
                            || rc.tones[..rc.len]
                                .iter()
                                .any(|&x| !in_scale(r + x, 0) && in_scale(r + x, semis))
                    })
                });
                // 雛形の行がドラムを抜く (`plays` にクラップの役が無い。piano-house のミニ・ブレイク) ときは、ドラムの予兆を問わない
                let no_drums = prev
                    .tpl
                    .and_then(|t| t.plays)
                    .is_some_and(|r| !r.contains(&form::Role::Clap));
                let drums = kime
                    || no_drums
                    || clips_over(&s, "snare", m - 1)
                        .iter()
                        .any(|c| c.starts_with("roll") || c.starts_with("fill"));
                let fx = kime
                    || ["riser", "rev_crash", "chip_sweep", "uplift"]
                        .iter()
                        .any(|t| !clips_over(&s, t, m - 1).is_empty());
                // トラックドライバー (準備なしの転調) は和音の予兆を持たない (ダンス系の 1 割)。ドラムと吸い込みで知らせる
                let truck = x.method == harmony::ModMethod::TruckDriver;
                if !((chord || truck) && drums && fx) {
                    bad.push(format!("{id}: 和音 {chord} ドラム {drums} 吸い込み {fx}"));
                }
            }
        }
    }
    assert!(n > 100, "転調する曲 {n}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 転調の直前の小節ではベースを止めない (docs/harmony.md 7.6): ドロップ前のギャップ (入力ゲインを絞る) が無く、
/// ベース (bass / sub / チップは tri) の音が小節の最後の 16 分まで鳴っている (ビルドの後半・落ちサビ・ユーロビートの
/// キメでも、準備の和音の根音が新しいキーの頭へ繋がる)
#[test]
fn modulation_keeps_bass_to_the_end() {
    let mut bad = vec![];
    let mut n = 0;
    for g in GENRES {
        for seed in 1..=30 {
            let p = plan_for(g.def(), seed, &Options::default());
            if p.mods.is_empty() {
                continue;
            }
            let s = generate(g, seed, &Options::default());
            for m in p.mods.iter().map(|x| x.bar) {
                // ドロップの低域がキックの尾だけのジャンル (`KICK_BASS`) は、ドロップの最後の小節 (キックが 4 拍目で止まる) と、
                // ベースを鳴らさないビルドの最後の小節を見ない
                if KICK_BASS.contains(&g)
                    && s.sections.iter().any(|x| {
                        (x.kind == crate::score::SectionKind::Drop && !x.name.contains("fake")
                            || x.kind == crate::score::SectionKind::Build)
                            && x.at + x.bars == m
                    })
                {
                    continue;
                }
                // 雛形の行がベースを抜く (`plays` にベースの役が無い。piano-house のピアノ・ブレイク) 直後の転調は見ない
                if p.secs.iter().any(|x| {
                    x.end() == m
                        && x.tpl
                            .and_then(|t| t.plays)
                            .is_some_and(|r| !r.contains(&form::Role::Bass))
                }) {
                    continue;
                }
                n += 1;
                let gated = s.tracks.iter().any(|t| {
                    t.clips
                        .iter()
                        .any(|c| c.param.as_deref() == Some("input") && c.at.bar == m - 1)
                });
                let end = (m - 1) as f64 * 4.0;
                let sounding = ["bass", "sub", "tri"].iter().any(|t| {
                    stats::expand(&s, t)
                        .iter()
                        .any(|e| e.beat < end && e.beat + e.dur >= end - 0.25)
                });
                if gated || !sounding {
                    bad.push(format!(
                        "{g:?} {seed}: bar {m} ギャップ {gated} ベース {sounding}"
                    ));
                }
            }
        }
    }
    assert!(n > 60, "転調する曲 {n}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---------------------------------------------------------------------------
// 転調の型 (docs/modulation.md)
// ---------------------------------------------------------------------------

/// 転調の型ごとの出現率: テクノ・ディープハウス・ダブステップは転調しない。上げる転調 (lift) は 1 回まで、一時転調 (away) は
/// 1 回までで、必ず次のセクションの頭で戻る (home) か上げる転調へ繋がる。一時転調はダンス系 (pianohouse / uplifting / bigroom)・
/// ユーロビート・チップチューンで出て、行き先が 3 種以上 (上下とも) ある。上げる転調の短 3 度上 (+3) も出る。
/// スケールは変えず、転調後の主音はベース・リードの範囲 (57 以上、メロディ用トラックのオクターブ込みで 77 以下) に収まる。
/// 曲の終わりのキーは上げる転調の後のキー (無ければ曲頭のキー)
#[test]
fn modulation_kinds_and_rates() {
    use crate::compose::internals::harmony::ModKind;
    use std::collections::BTreeMap;
    let n = 200;
    let mut bad = vec![];
    let mut rates: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    let mut offs: BTreeSet<i32> = BTreeSet::new();
    let mut lifts: BTreeSet<i32> = BTreeSet::new();
    // (ジャンル, 型, 曲頭からの半音) ごとの (曲数, 最初の例 (seed, 小節, 区間))
    let mut kinds: BTreeMap<(String, &str, i32), (usize, String)> = BTreeMap::new();
    for g in GENRES {
        for seed in 1..=n {
            let p = plan_for(g.def(), seed, &Options::default());
            let id = format!("{g:?} {seed}");
            let count = |k: ModKind| p.mods.iter().filter(|x| x.kind == k).count();
            let (lift, away, home) = (
                count(ModKind::Lift),
                count(ModKind::Away),
                count(ModKind::Home),
            );
            let r = rates.entry(format!("{g:?}")).or_default();
            r[0] += 1;
            r[1] += lift;
            r[2] += away;
            if matches!(
                g,
                Genre::PeakTime | Genre::DeepHouse | Genre::MelodicDubstep
            ) && !p.mods.is_empty()
            {
                bad.push(format!("{id}: 転調しないジャンルで転調"));
            }
            if lift > 1 || away > 1 || home > away {
                bad.push(format!("{id}: lift {lift} away {away} home {home}"));
            }
            for (i, x) in p.mods.iter().enumerate() {
                let off = p.key_off(x.bar);
                let sec = p.secs.iter().find(|s| s.at == x.bar).unwrap();
                let e = kinds
                    .entry((format!("{g:?}"), x.kind.label(), off))
                    .or_insert((
                        0,
                        format!("seed {seed} bar {}-{} {:?}", x.bar, sec.end() - 1, sec.part),
                    ));
                e.0 += 1;
                if x.semis == 0 || p.root + off < 57 || p.root + 12 * p.lead_oct + off > 77 {
                    bad.push(format!(
                        "{id}: bar {} {:+} (曲頭から {off:+})",
                        x.bar, x.semis
                    ));
                }
                match x.kind {
                    ModKind::Away => {
                        offs.insert(off);
                        // 次の転調 (戻り・上げる転調) は次のセクションの頭
                        let sec = p.secs.iter().find(|s| s.at == x.bar).unwrap();
                        if p.mods.get(i + 1).is_none_or(|y| y.bar != sec.end()) {
                            bad.push(format!("{id}: bar {} の一時転調が戻らない", x.bar));
                        }
                    }
                    ModKind::Home if off != 0 => bad.push(format!("{id}: 戻りが元のキーでない")),
                    ModKind::Lift => {
                        lifts.insert(off);
                    }
                    _ => {}
                }
            }
            let end = p.key_off(p.bars);
            let want = p
                .mods
                .iter()
                .find(|x| x.kind == ModKind::Lift)
                .map_or(0, |x| p.key_off(x.bar));
            if end != want {
                bad.push(format!("{id}: 終わりのキー {end:+} (上げる転調 {want:+})"));
            }
        }
    }
    println!("転調 (曲数, lift, away): {rates:?}");
    println!("一時転調の行き先: {offs:?} / 上げる転調: {lifts:?}");
    for ((g, k, off), (c, ex)) in &kinds {
        println!("{g} {k} {off:+}: {c} 曲 (例 {ex})");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    for g in [
        Genre::PianoHouse,
        Genre::Uplifting,
        Genre::Bigroom,
        Genre::Eurobeat,
        Genre::Chiptune,
    ] {
        // 一時転調の置き場 (ダンス系はブレイク、ユーロビートは C メロ・落ちサビ、チップチューンは主題 B) の行を宣言しない
        // 雛形のジャンルは見ない (eurobeat の構成の表には C メロ・落ちサビが無い。docs/genres/eurobeat.md 5 章)
        let d = g.def();
        let spot = |x: Part| match d.family {
            Family::Euro => matches!(x, Bridge | Quiet),
            Family::Chip => x == ThemeB,
            Family::Dance => x == Break,
        };
        if !d.form_templates.is_empty()
            && !d
                .form_templates
                .iter()
                .flat_map(|t| t.secs)
                .any(|x| spot(x.part))
        {
            continue;
        }
        let g = format!("{g:?}");
        let r = rates[g.as_str()];
        let rate = r[2] as f64 / r[0] as f64;
        assert!((0.05..=0.4).contains(&rate), "{g}: 一時転調 {rate:.2}");
    }
    // チップチューンの上げる転調は一部の曲だけ (`Lift::Chance(0.3)`。以前は全曲。docs/genres/chiptune.md 13 章)
    let r = rates["Chiptune"];
    let rate = r[1] as f64 / r[0] as f64;
    assert!(
        (0.2..=0.4).contains(&rate),
        "Chiptune: 上げる転調 {rate:.2}"
    );
    assert!(
        offs.len() >= 3 && offs.iter().any(|&x| x < 0) && offs.iter().any(|&x| x > 0),
        "{offs:?}"
    );
    assert!(lifts.contains(&3), "{lifts:?}");
}

/// 一時転調する曲: 譜面のキーの並びが計画どおりで (スケールは全て同じ)、旋律・伴奏はその時点のキーのスケールの音だけ
/// (dim / sus の構成音を除く)、曲の終わり (アウトロ) のキーが繋ぎのキー ([`After::of`]) に渡る。明るさの設定が
/// 暗い側なら下へ、明るい側なら上へだけ行く
#[test]
fn away_modulation_in_scale_and_end_key() {
    use crate::compose::internals::harmony::ModKind;
    let mut bad = vec![];
    let mut n = 0;
    let genres = [
        Genre::PianoHouse,
        Genre::Uplifting,
        Genre::Bigroom,
        Genre::Eurobeat,
        Genre::Chiptune,
    ];
    for g in genres {
        let mut k = 0;
        for seed in 1..=80 {
            let p = plan_for(g.def(), seed, &Options::default());
            if !p.mods.iter().any(|x| x.kind == ModKind::Away) || k >= 5 {
                continue;
            }
            k += 1;
            n += 1;
            let s = generate(g, seed, &Options::default());
            let id = format!("{g:?} {seed}");
            if s.key.len() != p.mods.len() + 1 || s.key.iter().any(|k| k.scale != p.scale) {
                bad.push(format!("{id}: キー {:?}", s.key));
            }
            for (k, x) in s.key.iter().skip(1).zip(&p.mods) {
                if k.at.bar != x.bar || k.root.midi != p.root + p.key_off(x.bar) {
                    bad.push(format!("{id}: bar {} {}", k.at.bar, k.root.name));
                }
            }
            let outro = s
                .sections
                .iter()
                .rfind(|x| x.kind == SectionKind::Outro)
                .unwrap();
            let last = s.key.last().unwrap();
            if last.at.bar > outro.at {
                bad.push(format!("{id}: アウトロの途中で転調"));
            }
            let a = After::of(&s);
            let want = (p.root + p.key_off(s.bars) + class_offset(p.scale)).rem_euclid(12);
            if a.key_class != want {
                bad.push(format!("{id}: 繋ぎのキー {} (計画 {want})", a.key_class));
            }
            let (mut outs, _, _) = stats::scale_outs(&s, stats::LINE_TRACKS);
            outs.extend(stats::chord_mono_outs(&s, &stats::chord_follow_tracks(&s)).0);
            for o in outs {
                // スケール外の装飾音 (docs/melody_issues_plan.md M6-1) は値を入れたジャンルだけ許す
                if !(matches!(o.kind, stats::OutKind::Dim | stats::OutKind::Sus) && o.chord_tone)
                    && !chroma_ornament(&s, g, &o)
                {
                    bad.push(format!(
                        "{id}: {} 拍 {} の {} がスケール外 ({:?})",
                        o.track, o.beat, o.midi, o.kind
                    ));
                }
            }
        }
    }
    assert!(n >= 20, "一時転調する曲 {n}");
    // 明るさ: とても暗い・暗いは下へ、明るい・とても明るいは上へだけ
    for (mood, down) in [(-2i8, true), (-1, true), (1, false), (2, false)] {
        for g in [Genre::Uplifting, Genre::Eurobeat, Genre::Chiptune] {
            for seed in 1..=60 {
                let opts = Options {
                    mood: Some(mood),
                    ..Options::default()
                };
                let p = plan_for(g.def(), seed, &opts);
                for x in p.mods.iter().filter(|x| x.kind == ModKind::Away) {
                    if (x.semis < 0) != down {
                        bad.push(format!("{g:?} mood {mood} {seed}: 一時転調 {:+}", x.semis));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---------------------------------------------------------------------------
// ビルド (サビ / ドロップ直前の盛り上げ区間) のコード進行 (docs/harmony.md 9 章)
// ---------------------------------------------------------------------------

/// ビルド相当のセクション: ダンス系のビルド、ユーロビートの B メロ、チップチューンのブリッジ (主題 A の再現の前)
pub(super) fn build_like(g: Genre, s: &Sec) -> bool {
    matches!(s.part, Build | BMelo) || (g == Genre::Chiptune && s.part == Bridge)
}

/// コードの根音 (主音からの半音、0〜11)
pub(super) fn chord_root(scale: Scale, c: &str) -> i32 {
    let rc = crate::score::Chord::parse(c).unwrap().resolve(scale);
    (scale.semis(rc.root_step) + rc.acc).rem_euclid(12)
}

/// 1 つのビルドのコードとその分類
pub(super) struct BuildObs {
    /// 進行の型 (harmony::BUILD_KINDS)
    pub(super) kind: &'static str,
    /// 小節ごとのコード (計画のまま)
    pub(super) bars: Vec<String>,
    /// 根音の列 (経過的な減七を除き、同じ根音が続くものはまとめる)
    pub(super) roots: Vec<i32>,
    /// 根音の動きの型: static (1 つの根音) / rising / falling / fifths / mixed
    pub(super) contour: &'static str,
    /// 最後のコードの種類 (V / sus4 / IV / bVII / I / other)
    pub(super) last: &'static str,
    /// 次のセクションの最初のコードの根音 − 最後のコードの根音 (半音、0〜11)。転調する場合は None
    pub(super) link: Option<i32>,
    /// 1 小節あたりのコードの数 (経過和音を除く) の前半 / 後半
    pub(super) rate: (f64, f64),
    /// メロディ (ダンス系・ユーロビートは vox、チップチューンは lead) とベース (チップチューンは tri) の音の高さの種類
    pub(super) mel: usize,
    pub(super) bass: usize,
}

/// `track` の [from, to) 小節 (1 始まり) の音の高さの種類
pub(super) fn pitches(score: &Score, track: &str, from: u32, to: u32) -> usize {
    let r = (from - 1) as f64 * 4.0..(to - 1) as f64 * 4.0;
    stats::expand(score, track)
        .iter()
        .filter(|e| r.contains(&e.beat))
        .map(|e| e.midi)
        .collect::<BTreeSet<_>>()
        .len()
}

pub(super) fn observe_builds(g: Genre, seed: u64) -> Vec<BuildObs> {
    let p = plan_for(g.def(), seed, &Options::default());
    let score = generate(g, seed, &Options::default());
    let (mel_track, bass_track) = if g == Genre::Chiptune {
        ("lead", "tri")
    } else {
        ("vox", "bass")
    };
    let mut out = vec![];
    for (i, s) in p.secs.iter().enumerate() {
        let Some(next) = p.secs.get(i + 1) else {
            continue;
        };
        if !build_like(g, s) {
            continue;
        }
        let bars: Vec<String> = p.chords[s.at as usize - 1..(s.end() - 1) as usize].to_vec();
        let toks = |b: &str| -> Vec<String> {
            b.split_whitespace()
                .filter(|c| !c.contains("(dim7)"))
                .map(String::from)
                .collect()
        };
        let mut roots: Vec<i32> = vec![];
        for b in &bars {
            for c in toks(b) {
                let r = chord_root(p.scale, &c);
                if roots.last() != Some(&r) {
                    roots.push(r);
                }
            }
        }
        let moves: Vec<i32> = roots
            .windows(2)
            .map(|w| {
                let d = (w[1] - w[0]).rem_euclid(12);
                if d > 6 { d - 12 } else { d }
            })
            .collect();
        let (up, down) = (
            moves.iter().filter(|&&d| (1..=2).contains(&d)).count(),
            moves.iter().filter(|&&d| (-2..=-1).contains(&d)).count(),
        );
        let fifths = moves.iter().filter(|&&d| d.abs() >= 5).count();
        let m = moves.len();
        let contour = if m == 0 {
            "static"
        } else if 2 * up >= m && up > down {
            "rising"
        } else if 2 * down >= m && down > up {
            "falling"
        } else if 2 * fifths >= m {
            "fifths"
        } else {
            "mixed"
        };
        let last_bar = toks(bars.last().unwrap());
        let lc = last_bar.last().unwrap().clone();
        let lr = chord_root(p.scale, &lc);
        let last = if lc.contains("sus") {
            "sus4"
        } else {
            match lr {
                7 => "V",
                5 => "IV",
                10 => "bVII",
                0 => "I",
                _ => "other",
            }
        };
        let modulated = p.mod_at(next.at).is_some();
        let head = p.chords[next.at as usize - 1]
            .split_whitespace()
            .next()
            .unwrap()
            .to_string();
        let link = (!modulated).then(|| (chord_root(p.scale, &head) - lr).rem_euclid(12));
        let n = bars.len();
        let count = |r: std::ops::Range<usize>| {
            let mut c = 0;
            let mut prev: Option<String> = None;
            for b in &bars[r.clone()] {
                for x in toks(b) {
                    if prev.as_ref() != Some(&x) {
                        c += 1;
                    }
                    prev = Some(x);
                }
            }
            c as f64 / r.len() as f64
        };
        let kind = p.build_kinds[if g == Genre::Eurobeat {
            0
        } else {
            s.idx.min(1)
        }];
        out.push(BuildObs {
            mel: pitches(&score, mel_track, s.at, s.end()),
            bass: pitches(&score, bass_track, s.at, s.end()),
            kind,
            rate: (count(0..n / 2), count(n / 2..n)),
            bars,
            roots,
            contour,
            last,
            link,
        });
    }
    out
}

/// ビルドの進行が上昇系に偏らず、型が十分にばらけ、ドロップ (次のセクション) の頭へ自然に繋がる (docs/harmony.md 9 章)
#[test]
fn build_progressions() {
    let mut bad = vec![];
    for g in heavy_genres() {
        // グルーヴ型はビルドを使わない。漸進型はビルドが最後の山の前の 1 回だけなので、曲数を増やして同じ数ほど見る
        // 雛形のジャンルは、宣言からの 1 曲あたりのビルドの数で、漸進型と同じ数ほど (150 個) 見る
        let d = g.def();
        let per_song = d
            .form_templates
            .iter()
            .map(|t| t.weight * t.secs.iter().filter(|x| x.part == Build).count() as f64)
            .sum::<f64>()
            / d.form_templates.iter().map(|t| t.weight).sum::<f64>();
        let seeds = match d.form.shape {
            // ビルドを宣言しない雛形のジャンル (detroit-techno・minimal-techno) は見ない (0 で割ると曲数が尽きない)
            _ if !d.form_templates.is_empty() && per_song == 0.0 => continue,
            _ if !d.form_templates.is_empty() => 1..=(150.0 / per_song).ceil() as u64,
            form::Shape::Groove => continue,
            form::Shape::Progressive => 1..=150,
            _ => 1..=60,
        };
        let obs: Vec<BuildObs> = seeds.flat_map(|s| observe_builds(g, s)).collect();
        let n = obs.len() as f64;
        let share = |f: &dyn Fn(&BuildObs) -> bool| obs.iter().filter(|o| f(o)).count() as f64 / n;
        let kinds: BTreeSet<&str> = obs.iter().map(|o| o.kind).collect();
        let shapes: BTreeSet<&Vec<i32>> = obs.iter().map(|o| &o.roots).collect();
        let (rising_kind, rising) = (
            share(&|o| o.kind == "rising"),
            share(&|o| o.contour == "rising"),
        );
        println!(
            "{g:?}: 型 {} 種・根音の列 {} 種、rising の型 {rising_kind:.2}・上昇の動き {rising:.2}",
            kinds.len(),
            shapes.len()
        );
        assert!(kinds.iter().all(|k| harmony::BUILD_KINDS.contains(k)));
        if rising_kind > 0.4 || rising > 0.45 {
            bad.push(format!(
                "{g:?}: 上昇系 (型 {rising_kind:.2} / 動き {rising:.2})"
            ));
        }
        // テクノは和音の停滞 (1〜2 コード) が様式なので、根音の列の種類は少なくてよい (docs/genres.md「テクノ」)
        // 雛形でビルドが 8 小節以下だけのジャンル (psytrance の 8 / 4 小節) は根音の列が短いので peak-time と同じ 15
        // (docs/genres/psytrance.md 4 章。4 小節のビルドは段 C で足した。docs/form_per_genre.md 9 章)
        let only8 = !d.form_templates.is_empty()
            && d.form_templates
                .iter()
                .flat_map(|t| t.secs)
                .filter(|x| x.part == Build)
                .all(|x| x.bars.iter().all(|b| b.0 <= 8));
        let min_shapes = if g == Genre::PeakTime || only8 {
            15
        } else {
            25
        };
        // ビルドの型を 5 つ未満しか宣言しないジャンル (`HarmonyDef::builds`。tech-house 4・french-house 2。どちらもグルーヴ型で、構成の
        // 雛形で初めてビルドを持った。docs/form_per_genre.md 13 章) は、宣言した型が全部出ることと、1 つの型が宣言の重みの割合 + 0.05 を
        // 超えないことだけ見る (根音の列の種類は宣言した型の数で決まる)
        let declared = d.harmony.builds;
        let few = declared.len() < 5;
        let total_w: f64 = declared.iter().map(|x| x.1).sum();
        let cap = |k: &str| {
            declared
                .iter()
                .find(|x| x.0 == k)
                .filter(|_| few)
                .map_or(0.3, |x| f64::max(0.3, x.1 / total_w + 0.05))
        };
        if few {
            if kinds.len() < declared.len() {
                bad.push(format!(
                    "{g:?}: 型 {} 種 (宣言 {})",
                    kinds.len(),
                    declared.len()
                ));
            }
        } else if kinds.len() < 5 || shapes.len() < min_shapes {
            bad.push(format!(
                "{g:?}: 型 {} 種・根音の列 {} 種",
                kinds.len(),
                shapes.len()
            ));
        }
        // 1 つの型が 3 割を超えない
        for k in &kinds {
            let x = share(&|o| o.kind == *k);
            if x > cap(k) && *k != "rising" {
                bad.push(format!("{g:?}: {k} {x:.2}"));
            }
        }
        // ドロップの頭への繋がり (転調するものは準備の和音なので除く)
        for o in &obs {
            if let Some(d) = o.link {
                let to = (o.roots.last().unwrap() + d).rem_euclid(12);
                if !harmony::links(*o.roots.last().unwrap(), to) {
                    bad.push(format!("{g:?}: {} → 頭 (+{d})", o.bars.join(" | ")));
                }
            }
        }
    }
    // 2 回目以降のビルド: 同じ型と変奏の両方が出る
    let (mut same, mut all) = (0, 0);
    for g in [Genre::PianoHouse, Genre::Uplifting, Genre::Bigroom] {
        for s in 1..=60 {
            let p = plan_for(g.def(), s, &Options::default());
            if p.secs.iter().filter(|x| x.part == Build).count() > 1 {
                all += 1;
                same += (p.build_kinds[0] == p.build_kinds[1]) as usize;
            }
        }
    }
    let r = same as f64 / all as f64;
    println!("2 回目のビルドが同じ型: {same} / {all}");
    if !(0.3..=0.8).contains(&r) {
        bad.push(format!("2 回目のビルドが同じ型 {r:.2}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 曲ごとの dim / sus (全ジャンル × SPICE_SEEDS (既定 60) シード)
pub(super) fn spice_songs(n: u64) -> Vec<(Genre, Vec<Vec<stats::Spice>>)> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = heavy_genres()
            .iter()
            .map(|&g| {
                crate::test_jobs::spawn(sc, move || {
                    let v = (1..=n)
                        .map(|s| stats::spices(&generate(g, s, &Options::default())))
                        .collect();
                    (g, v)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

/// dim / sus は「スパイス」として効く形だけ (docs/harmony.md 10 章): sus は次の和音で 3 度へ解決し、鳴っている間に
/// メロディが 3 度を鳴らさない。減七は前の和音の根音から半音上がり、次の和音の根音へ半音上がる経過和音。
/// dim のある曲はジャンルごとに 2 割以下 (ユーロビートは 1 割以下)、dim も sus も無い曲が 45% 以上 (全体で半分以上)
#[test]
fn spice_rules() {
    let mut bad = vec![];
    let (mut zero_all, mut total) = (0, 0);
    for (g, songs) in spice_songs(60) {
        let n = songs.len();
        for (i, v) in songs.iter().enumerate() {
            for x in v {
                let id = format!("{g:?} {} 小節 {} {}", i + 1, x.bar, x.kind);
                if x.kind.contains("sus") {
                    if !x.resolved {
                        bad.push(format!("{id}: 解決しない sus"));
                    }
                    if x.melody_third {
                        bad.push(format!("{id}: メロディの 3 度とぶつかる sus"));
                    }
                } else if !(x.to_next_semitone && x.from_prev_step) {
                    bad.push(format!("{id}: 半音で繋がらない減七"));
                }
            }
            let dims = v.iter().filter(|x| !x.kind.contains("sus")).count();
            if dims > 2 || v.len() - dims > 3 {
                bad.push(format!(
                    "{g:?} {}: dim {dims}・sus {}",
                    i + 1,
                    v.len() - dims
                ));
            }
        }
        let with_dim = songs
            .iter()
            .filter(|v| v.iter().any(|x| !x.kind.contains("sus")))
            .count() as f64
            / n as f64;
        let zero = songs.iter().filter(|v| v.is_empty()).count();
        println!(
            "{g:?}: dim のある曲 {with_dim:.2}、dim も sus も無い曲 {:.2}",
            zero as f64 / n as f64
        );
        let hi = if g == Genre::Eurobeat { 0.1 } else { 0.2 };
        if with_dim > hi {
            bad.push(format!("{g:?}: dim のある曲 {with_dim:.2} > {hi}"));
        }
        if zero * 100 < n * 45 {
            bad.push(format!("{g:?}: dim も sus も無い曲 {zero}/{n}"));
        }
        zero_all += zero;
        total += n;
    }
    // 全ジャンルを合わせた数・割合の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() && zero_all * 2 < total {
        bad.push(format!("dim も sus も無い曲 {zero_all}/{total}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---------------------------------------------------------------------------
// ベースライン と分数コード (docs/harmony.md 12 章)
// ---------------------------------------------------------------------------

/// 1 曲のベース音の並び (`stats::bass_line`)。セットアップ (和声楽器・コードの無い区間) は除く
pub(super) fn bass_songs(n: u64) -> Vec<(Genre, Vec<Vec<stats::BassNote>>)> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = heavy_genres()
            .iter()
            .map(|&g| {
                crate::test_jobs::spawn(sc, move || {
                    let v = (1..=n)
                        .map(|s| {
                            stats::bass_line(&generate(g, s, &Options::default()))
                                .into_iter()
                                .filter(|b| b.kind != SectionKind::Setup)
                                .collect()
                        })
                        .collect();
                    (g, v)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

/// 隣り合うベース音の音程 (半音、絶対値) を [同音, 1〜2, 3〜4, 5, 6〜7, 8 以上] に分ける
pub(super) fn leap_class(d: i32) -> usize {
    match d.abs() {
        0 => 0,
        1..=2 => 1,
        3..=4 => 2,
        5 => 3,
        6..=7 => 4,
        _ => 5,
    }
}

/// 転回形 (分数コード) は「ベースが順次進行か保留になる」ところだけ (docs/harmony.md 12 章):
/// 前後のベースとの音程が 2 半音以内、セクションの頭・4 小節ブロックの頭・セクションの最後の和音はルート位置、
/// ベースはコードの構成音。使う量はジャンルの文法どおり (ユーロビート・チップチューン > ハウス・トランス > big room、
/// 1 曲 6 個以下)。ベースの 4 度を超える跳躍の割合は上限以下 (ルート位置のベースも直前に寄せた後の実測 + 余裕。
/// docs/harmony.md 12.6)。ルート位置のベースは音域の帯 (`inversion::BAND`) の中、セクションの頭以外で
/// 「この和音だけオクターブを変えれば前後とも 4 度以内になる」跳躍は残らない
#[test]
fn inversions_smooth_the_bass() {
    use super::super::inversion::BAND;
    let mut bad = vec![];
    let mut per_song = BTreeMap::new();
    // 4 度超の跳躍の割合の上限 (bass_range_report、100 シード。分数コードを入れる前 (3ca423f) は 0.26 / 0.32 / 0.26 / 0.38 / 0.32、
    // ルート位置を直前に寄せた後の実測は 0.112 / 0.111 / 0.103 / 0.106 / 0.114)。ユーロビートはサビの進行に 5 度圏の連鎖
    // (VI–VII–III–VI) と問いの終わりの押し出し (4 度上行で答えへ入る和音。docs/harmony.md 14 章) を足して 4 度上行が増え、
    // 音域の帯で 5 度下行になる分が増えた (進行の候補で 0.122、押し出しも足して 0.130) ので 0.135。構成の雛形
    // (docs/genres/eurobeat.md 5 章) で C メロ・落ちサビ (別の進行) が無くなり、サビ・リフ (5 度圏の連鎖) の小節が増えて
    // 0.141 になったので 0.145
    let before = |g: Genre| match g {
        Genre::PianoHouse => 0.13,
        Genre::Uplifting => 0.13,
        Genre::Bigroom => 0.12,
        Genre::Eurobeat => 0.145,
        _ => 0.13,
    };
    for (g, songs) in bass_songs(100) {
        let (mut moves, mut leaps, mut slash) = (0, 0, 0);
        for (si, v) in songs.iter().enumerate() {
            // 転回形 (ベースが構成音で、前後のどちらかへ動く) の数。ペダル (前後とも同じベース)・IV/5 (構成音でないベース) は数えない
            let k = v
                .iter()
                .enumerate()
                .filter(|&(i, b)| {
                    b.slash.is_some_and(|x| b.tones[1..b.len].contains(&x))
                        && (i == 0 || v[i - 1].slash != b.slash || v[i - 1].midi != b.midi)
                        && !(i > 0
                            && v[i - 1].midi == b.midi
                            && v.get(i + 1).is_some_and(|c| c.midi == b.midi))
                })
                .count();
            slash += k;
            if k > 6 {
                bad.push(format!("{g:?} {}: 分数コード {k} 個", si + 1));
            }
            for (i, b) in v.iter().enumerate() {
                let id = format!("{g:?} {} 小節 {}", si + 1, b.bar);
                if i > 0 {
                    moves += 1;
                    leaps += ((b.midi - v[i - 1].midi).abs() > 5) as usize;
                }
                if !b.head && b.slash.is_none() {
                    if !(BAND.0..=BAND.1).contains(&b.midi) {
                        bad.push(format!("{id}: ベース {} が帯の外", b.midi));
                    }
                    // この和音だけオクターブを変えれば (帯の中で) 前後とも 4 度以内になる跳躍。直後の分数コードはこの和音に
                    // 寄り直す (一緒に動く) ので、その先の和音への動きで数える
                    let mut j = i + 1;
                    while v.get(j).is_some_and(|c| c.slash.is_some() && !c.head) {
                        j += 1;
                    }
                    let (p, end, n) =
                        (i.checked_sub(1).map(|k| v[k].midi), v[j - 1].midi, v.get(j));
                    let count = |sh: i32| {
                        p.is_some_and(|p| (b.midi + sh - p).abs() > 5) as usize
                            + n.is_some_and(|n| (n.midi - end - sh).abs() > 5) as usize
                    };
                    if [-12, 12]
                        .iter()
                        .any(|&sh| (BAND.0..=BAND.1).contains(&(b.midi + sh)) && count(sh) == 0)
                        && count(0) > 0
                    {
                        bad.push(format!("{id}: オクターブを変えれば避けられる跳躍"));
                    }
                }
                let Some(x) = b.slash else { continue };
                let near = |o: Option<&stats::BassNote>, d: i32| {
                    o.is_some_and(|c| (c.midi - b.midi).abs() <= d)
                };
                // ペダル (前後ともベースが同じ) は 4 小節ブロックの頭にかかってもよい (ベースは動かない)
                let pedal = near(i.checked_sub(1).map(|j| &v[j]), 0) && near(v.get(i + 1), 0);
                if b.head || (b.strong && !pedal) || v.get(i + 1).is_none_or(|c| c.head) {
                    bad.push(format!("{id}: セクション・ブロックの頭か最後の和音"));
                }
                if b.tones[1..b.len].contains(&x) {
                    // 転回形: 前後とも順次進行か保留
                    if !near(i.checked_sub(1).map(|j| &v[j]), 2) || !near(v.get(i + 1), 2) {
                        bad.push(format!("{id}: 前後のベースが順次でも保留でもない"));
                    }
                } else if !near(v.get(i + 1), 0) {
                    // 構成音でないベース (ペダルの上の IV、サビ前の IV/5) は次の和音までベースを保つ
                    bad.push(format!("{id}: ペダルが次の和音へ続かない"));
                }
            }
        }
        let r = leaps as f64 / moves as f64;
        let per = slash as f64 / songs.len() as f64;
        println!(
            "{g:?}: 4 度超の跳躍 {r:.3} (前 {}) 分数コード/曲 {per:.2}",
            before(g)
        );
        if r > before(g) {
            bad.push(format!("{g:?}: 4 度超の跳躍 {r:.3} > {}", before(g)));
        }
        per_song.insert(g as u8, per);
    }
    let p = |g: Genre| per_song[&(g as u8)];
    // ジャンルどうしを比べる判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy()
        && !(p(Genre::Eurobeat).min(p(Genre::Chiptune))
            > p(Genre::PianoHouse).max(p(Genre::Uplifting))
            && p(Genre::PianoHouse).min(p(Genre::Uplifting)) > p(Genre::Bigroom)
            && p(Genre::Bigroom) <= 0.5)
    {
        bad.push(format!("ジャンルごとの量: {per_song:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---------------------------------------------------------------------------
// コードのパートの和音の並べ方 (ボイスリーディング。docs/harmony.md 13 章)
// ---------------------------------------------------------------------------

/// コードのパートの、和音の変わり目 (構成音のピッチクラスの集合が変わるところ) ごとの
/// (拍, トップノートの跳躍 (半音、絶対値), 各声部の移動量の平均 (後の和音の各音から前の和音の最も近い音まで))
pub(super) fn voice_moves(s: &Score, track: &str) -> Vec<(f64, i32, f64)> {
    let v = stats::chord_voicings(s, track);
    let pcs = |x: &[i32]| x.iter().fold(0u16, |m, &n| m | 1 << n.rem_euclid(12));
    v.windows(2)
        .filter(|w| pcs(&w[0].1) != pcs(&w[1].1))
        .map(|w| {
            let (a, b) = (&w[0].1, &w[1].1);
            let mv = b
                .iter()
                .map(|&n| a.iter().map(|&m| (n - m).abs()).min().unwrap())
                .sum::<i32>() as f64
                / b.len() as f64;
            (w[1].0, (b[b.len() - 1] - a[a.len() - 1]).abs(), mv)
        })
        .collect()
}

/// 和音を弾くパート (`follow: chord_near`) は、和音の変わり目でトップノートの跳躍が小さい (転調の前後も含む):
/// ジャンルごとに平均 3 半音以下・最大 8 半音以下 (voicing_report、20 シード。前 (follow: chord) は平均 4.9〜6.3・
/// 最大 10〜14、後は平均 1.1〜2.6・最大 3〜8)。ハウスのスタブ・ユーロのブラスなど平行に動かすのが型のパートは
/// follow: chord のまま。和音のパートのある曲は全部 chord_near を使う (チップチューン以外)
#[test]
fn chord_parts_move_smoothly() {
    let mut bad = vec![];
    for g in heavy_genres() {
        let (mut sum, mut k, mut max) = (0, 0, 0);
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let near: Vec<&str> = s
                .tracks
                .iter()
                .filter(|t| t.clips.iter().any(|p| p.follow == Follow::ChordNear))
                .map(|t| t.name.as_str())
                .collect();
            if near.is_empty() && g != Genre::Chiptune {
                bad.push(format!("{g:?} {seed}: chord_near のトラックが無い"));
            }
            for t in near {
                for (beat, top, _) in voice_moves(&s, t) {
                    if top > 8 {
                        bad.push(format!(
                            "{g:?} {seed} {t} 拍 {beat}: トップノート {top} 半音"
                        ));
                    }
                    (sum, k, max) = (sum + top, k + 1, max.max(top));
                }
            }
        }
        let mean = sum as f64 / k.max(1) as f64;
        println!("{g:?}: 変わり目 {k} トップノートの跳躍 平均 {mean:.2} 最大 {max}");
        if mean > 3.0 {
            bad.push(format!("{g:?}: 平均 {mean:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
