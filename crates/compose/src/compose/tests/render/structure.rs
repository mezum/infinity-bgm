//! ギャップの余韻・フィルを描画で見るテスト (structure.rs から移した)

use super::super::common::*;
use super::super::structure::*;
use crate::compose::genre::SoundDef;
use crate::compose::internals::*;
use crate::compose::public::*;
use crate::score::{Clip, Curve, Pos, Score};
use std::collections::BTreeSet;

/// ドロップ前のギャップ (form.rs の `gaps`)。ギャップの直前の 1 拍の音量 (pre) に対して:
/// - 直接音が止まる: リバーブ・ディレイを外して描画すると、ギャップ (フィルの前) は pre より 40 dB 以上小さい
/// - 余韻が残る: 普通に描画すると、ギャップは外した描画より 6 dB 以上大きく、pre より 45 dB 以内。「間」として pre より 6 dB 以上小さい
/// - フィル: リバーブ・ディレイを外した描画で、最後の 16 分はギャップより 20 dB 以上大きい (フィルか弱起が鳴る)
/// - ドロップの頭が濁らない: 入力を閉じたままドロップ以降の配置を除いて描画すると、ドロップの 2 拍目 (頭の半拍の後) の余韻は
///   pre より 30 dB 以上小さい
#[test]
fn gap_keeps_tail_and_fills() {
    // ギャップのあるセクション (頭の小節, 終わりの次の小節, ギャップの拍数)
    let gap = |g: Genre, seed: u64| {
        let p = plan_for(g.def(), seed, &Options::default());
        let x = p
            .secs
            .iter()
            .find(|x| matches!(x.var, form::Var::Gap(_)) && p.kime != Some(x.end() - 1))?;
        let form::Var::Gap(beats) = x.var else {
            unreachable!()
        };
        Some((x.at, x.end(), beats))
    };
    // 各ジャンルでギャップのある最初の 2 曲 (作曲だけなので直列)。描画は曲ごとに並列
    let mut jobs = vec![];
    // 漸進型・グルーヴ型はギャップを使わない (form.rs の `variations`)。構成の雛形のジャンルは、無音を宣言する行のあるものだけ
    // (synthwave の表では 1 拍の無音ストップは無い)
    for g in heavy_genres().into_iter().filter(|g| {
        let d = g.def();
        !matches!(d.form.shape, form::Shape::Progressive | form::Shape::Groove)
            && d.form_templates
                .iter()
                .any(|t| t.secs.iter().any(|x| x.gap > 0.0))
    }) {
        let seeds: Vec<u64> = (1..=60u64)
            .filter(|&s| gap(g, s).is_some())
            .take(2)
            .collect();
        assert_eq!(seeds.len(), 2, "{g:?}: ギャップのある曲が足りない");
        jobs.extend(seeds.into_iter().map(|s| (g, s)));
    }
    let res: Vec<(bool, Vec<&str>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || gap_one(g, seed, gap(g, seed).unwrap()))
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let checked = res.iter().filter(|r| r.0).count();
    let kinds: BTreeSet<&str> = res.into_iter().flat_map(|r| r.1).collect();
    // 全ジャンルを合わせた数の判定は、IBGM_GENRES で絞ったときは飛ばす
    if !all_heavy() {
        println!(
            "IBGM_GENRES で絞ったので、フィルの種類・余韻の区間の曲数 ({checked}) の判定は飛ばした"
        );
        return;
    }
    assert!(!kinds.is_empty(), "{kinds:?}");
    assert!(checked >= 6, "余韻の区間がある曲 {checked}");
}

/// `gap_keeps_tail_and_fills` の 1 曲 (余韻の区間を見たか, 鳴っているギャップのフィルのトラック)
fn gap_one(g: Genre, seed: u64, (first, end, beats): (u32, u32, u8)) -> (bool, Vec<&'static str>) {
    let mut checked = false;
    let mut kinds = vec![];
    let s = generate(g, seed, &Options::default());
    // 次のセクションのメロディの弱起 (ギャップの中で鳴るのでフィルの役をする) の長さ (拍)
    let pk = s
        .tracks
        .iter()
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.is_none() && c.at == Pos::bar(end) && !c.clip.starts_with("fx_"))
        .map(|c| s.clips[&c.clip].pickup)
        .fold(0.0, f64::max);
    // 描画を速くするため、ギャップのあるセクションの頭からドロップの 2 小節目までに切る
    let s = excerpt(&s, first, end + 1);
    let drop = end - first + 1;
    let spb = 60.0 / s.tempo[0].bpm * 48_000.0;
    // 小節 drop の頭からの拍 → サンプル (ステレオのインターリーブ)
    let at = |beat: f64| (((drop - 1) as f64 * 4.0 + beat) * spb) as usize * 2;
    let win = |pcm: &[f32], a: f64, b: f64| rms_db(&pcm[at(a)..at(b)]);
    let start = -(beats as f64);
    // 余韻はギャップの頭から 16 分の後、フィルの少し前 (フィルは最後の 1 拍、1 拍のギャップは最後の 8 分 / 16 分。開ける直線の分を除く) まで
    // (弱起があればその前まで)
    let tail_end: f64 = if beats == 1 { -0.55 } else { -1.05 };
    let tail_end = if pk > 0.0 {
        tail_end.min(-pk - 0.05)
    } else {
        tail_end
    };
    let gap_heard = tail_end > start + 0.35;
    let tail_end = tail_end.max(start + 0.35);
    let pcm = crate::render(&s).unwrap().pcm;
    let pre = win(&pcm, start - 1.0, start);
    let tail = win(&pcm, start + 0.25, tail_end);
    // リバーブ・ディレイを外す
    let mut dry = s.clone();
    for t in &mut dry.tracks {
        for f in &mut t.fx {
            if matches!(f.name(), "reverb" | "delay") {
                f.set("mix", 0.0);
            }
        }
        t.clips.retain(|c| {
            !c.param.as_deref().is_some_and(|q| {
                q.starts_with("fx.reverb") || q.starts_with("fx.delay") || q.starts_with("send.")
            })
        });
    }
    // 共有の空間 (段 7) のバスも外す
    dry.buses.retain(|b| {
        !b.fx.iter().any(|f| matches!(f.name(), "reverb" | "delay")) || !b.from.is_empty()
    });
    let pcm1 = crate::render(&dry).unwrap().pcm;
    let dry_tail = win(&pcm1, start + 0.25, tail_end);
    let dry_last = win(&pcm1, -0.25, 0.0);
    // 入力ゲインを閉じたまま、ドロップ以降の配置 (弱起を含む) を除いて描画する (fx の余韻だけが残る)
    let mut cut = s.clone();
    let closed = format!("0=1 {}=1 {}=0 8=0", 4 - beats, 4 - beats);
    cut.clips.insert(
        "closed".into(),
        Clip {
            pickup: 0.0,
            notes: None,
            env: Some(crate::score::Envelope::parse(&closed).unwrap()),
            curve: Curve::Lin,
        },
    );
    for t in &mut cut.tracks {
        for c in &mut t.clips {
            if c.param.as_deref() == Some("input") && c.at.bar == drop - 1 {
                c.clip = "closed".into();
            }
        }
        // ドロップ以降の入力ゲインの配置 (melodicdubstep のドロップの中で閉じる区間 `dub_mute_*`。1 で始まる) も除く。
        // 残すと閉じたままのはずの入力がドロップの頭で開き、ギャップの間も伸ばしていた音の続きが余韻に数えられる
        t.clips
            .retain(|c| c.at.bar < drop || c.param.as_deref().is_some_and(|q| q != "input"));
    }
    let pcm2 = crate::render(&cut).unwrap().pcm;
    let bleed = win(&pcm2, 1.0, 1.5);
    let name = &s.sections[0].name;
    println!(
        "{g:?} {seed} {name}: 直前 {pre:.1} / 余韻 {tail:.1} (直接音 {dry_tail:.1}) / 最後の 16 分の直接音 {dry_last:.1} / ドロップの頭の余韻 {bleed:.1} dB"
    );
    // 弱起がギャップのほとんどを埋める曲は、余韻の区間が無いのでフィル (弱起) とドロップの頭だけ見る
    if gap_heard {
        checked = true;
        assert!(
            dry_tail < pre - 40.0,
            "{g:?} {seed}: 直接音が止まっていない"
        );
        assert!(
            tail > dry_tail + 6.0 && tail > pre - 45.0,
            "{g:?} {seed}: 余韻が無い"
        );
        assert!(tail < pre - 6.0, "{g:?} {seed}: 間が無い");
        assert!(dry_last > dry_tail + 20.0, "{g:?} {seed}: フィルが無い");
    } else {
        assert!(dry_last > pre - 30.0, "{g:?} {seed}: 弱起が鳴っていない");
    }
    assert!(bleed < pre - 30.0, "{g:?} {seed}: ドロップの頭に余韻が残る");
    for t in ["gap_snare", "gap_kick"] {
        if s.tracks.iter().any(|x| x.name == t) {
            kinds.push(t);
        }
    }
    (checked, kinds)
}

/// ドロップ直前の 1 音残し (`SoundDef::last_note`): 使う曲は 15〜35 % で 1 か所だけ、使わない曲は譜面が変わらない。その小節に
/// ほかのフィル・テープストップは無い。描画すると、残した音は直前の残響より大きく、ドロップの頭の音量は変わらない
#[test]
fn last_note_before_drop() {
    const N: u64 = 200;
    let mut jobs = vec![];
    for g in heavy_genres() {
        let d = g.def();
        if d.sound.last_note.0 == 0.0 {
            continue;
        }
        let old: &'static GenreDef = Box::leak(Box::new(GenreDef {
            sound: SoundDef {
                last_note: (0.0, &[]),
                ..d.sound.clone()
            },
            ..d.clone()
        }));
        let (mut used, mut drawn) = (0, 0);
        for seed in 1..=N {
            let (a, b) = (
                generate(old, seed, &Options::default()),
                generate(g, seed, &Options::default()),
            );
            let clips = |head: &str| -> Vec<Pos> {
                (b.tracks.iter().flat_map(|t| &t.clips))
                    .filter(|c| c.param.is_none() && c.clip.starts_with(head))
                    .map(|c| c.at)
                    .collect()
            };
            let one = clips("gap_fill_one_");
            let Some(&at) = one.first() else {
                assert_eq!(a.tracks, b.tracks, "{g:?} {seed}: 使わない曲が変わった");
                continue;
            };
            assert_eq!(one.len(), 1, "{g:?} {seed}: 1 曲に 1 か所");
            assert!(
                clips("gap_fill_")
                    .iter()
                    .filter(|x| x.bar == at.bar)
                    .count()
                    == 1
                    && (b.tracks.iter().flat_map(|t| &t.clips))
                        .filter(|c| c.clip.starts_with("tape_"))
                        .all(|c| !(at.bar - 1..=at.bar).contains(&c.at.bar)),
                "{g:?} {seed}: ほかの仕掛けと重なった"
            );
            used += 1;
            // 描画の比べる相手は、テープストップが同じ曲だけ (譲って無くなると、ベースのドロップの頭の鳴り方も変わる)
            let tapes = |s: &Score| {
                (s.tracks.iter().flat_map(|t| &t.clips))
                    .filter(|c| c.clip.starts_with("tape_"))
                    .count()
            };
            if tapes(&a) == tapes(&b) && drawn < 3 {
                drawn += 1;
                jobs.push((g, seed, at, a, b));
            }
        }
        println!("{g:?}: {used}/{N} 曲");
        assert!(
            (N * 15 / 100..=N * 35 / 100).contains(&used),
            "{g:?}: {used}/{N}"
        );
    }
    std::thread::scope(|sc| {
        for (g, seed, at, a, b) in jobs {
            crate::test_jobs::spawn(sc, move || {
                let from = (b.sections.iter().rfind(|x| x.at <= at.bar).unwrap().at)
                    .max(at.bar.saturating_sub(7));
                let spb = 60.0 / b.tempo[0].bpm * 48_000.0;
                let bar = (at.bar - from) as f64 * 4.0;
                let (note, drop) = (bar + at.beat - 1.0, bar + 4.0);
                let run = |s: &Score| crate::render(&excerpt(s, from, at.bar + 2)).unwrap().pcm;
                let win = |v: &[f32], a: f64, b: f64| {
                    rms_db(&v[(a * spb) as usize * 2..(b * spb) as usize * 2])
                };
                let (x, y) = (run(&a), run(&b));
                let over = win(&y, note, note + 0.3) - win(&y, note - 0.2, note - 0.02);
                let head = win(&y, drop, drop + 1.0) - win(&x, drop, drop + 1.0);
                println!("{g:?} {seed}: 直前の残響より {over:+.1} dB、ドロップの頭 {head:+.1} dB");
                assert!(
                    over > 5.0,
                    "{g:?} {seed}: 1 音が残響に埋もれる ({over:.1} dB)"
                );
                assert!(head.abs() < 0.5, "{g:?} {seed}: ドロップの頭 {head:+.1} dB");
            });
        }
    });
}
