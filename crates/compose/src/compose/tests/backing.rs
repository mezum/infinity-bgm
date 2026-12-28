//! バッキングの型・生成器 (backing.rs、docs/backing.md) の一般の検査。ジャンルに割り当てた結果の検査は
//! `tests/genre/<名前>.rs` と既存の和声・音量の検査が見る。ここでは全部の機能を入れた試験用の定義を既存のジャンルに
//! 足して作曲する

use crate::compose::internals::backing::*;
use crate::compose::internals::stats;
use crate::compose::public::*;
use crate::score::{Clip, Curve, NoteSeq, Pos, Score, Token};
use std::collections::BTreeSet;

/// 全部の機能を入れた試験用の定義
const TEST: BackingDef = BackingDef {
    verse: &[
        (("off8", Voicing::Block), 0.4),
        (("stab332", Voicing::Spread), 0.3),
        (("push2", Voicing::Block), 0.3),
    ],
    drop: &[
        (("call2", Voicing::Block), 0.4),
        (("stride8", Voicing::Stride), 0.3),
        (("dot8", Voicing::Block), 0.3),
    ],
    brk: &[(("stride", Voicing::Stride), 1.0)],
    kime: 0.5,
    answer: 0.5,
    anticipate: 0.6,
    arp: &[(("three", 16), 0.5), (("random", 12), 0.5)],
    swing: &["chords"],
    ..BackingDef::DEFAULT
};

const BASES: &[Genre] = &[
    Genre::PianoHouse,
    Genre::JCore,
    Genre::Uplifting,
    Genre::DeepHouse,
    Genre::PeakTime,
];

fn with(g: Genre, d: &'static BackingDef) -> &'static GenreDef {
    Box::leak(Box::new(GenreDef {
        backing: Some(d),
        ..g.def().clone()
    }))
}

fn songs() -> Vec<(String, Score)> {
    let mut v = vec![];
    for &g in BASES {
        let def = with(g, &TEST);
        for seed in 1..=8 {
            v.push((
                format!("{g:?} {seed}"),
                generate(def, seed, &Options::default()),
            ));
        }
    }
    v
}

/// `bar` 小節のセクションが、雛形の行の `plays` でベースを抜く行か (呼び名 `label` で引く)
fn cuts_bass(s: &Score, bar: u32) -> bool {
    use crate::compose::internals::form::Role;
    s.sections
        .iter()
        .find(|x| x.at <= bar && bar < x.at + x.bars)
        .is_some_and(|x| {
            !x.label.is_empty()
                && BASES
                    .iter()
                    .flat_map(|g| g.def().form_templates)
                    .flat_map(|t| t.secs)
                    .any(|r| r.name == x.label && r.plays.is_some_and(|p| !p.contains(&Role::Bass)))
        })
}

/// clip の音の (頭の拍, 長さ, 音の数)
fn notes(s: &Score, clip: &str) -> Vec<(f64, f64, usize)> {
    let (mut t, mut v) = (0.0, vec![]);
    for tok in &s.clips[clip].notes.as_ref().unwrap().0 {
        match tok {
            Token::Note { pitches, dur, .. } => {
                v.push((t, *dur, pitches.len()));
                t += dur;
            }
            Token::Rest { dur } => t += dur,
            Token::Bar => {}
        }
    }
    v
}

/// 型の表はどれも 1 小節 16 個の 16 分で、伸ばす記号は音の後だけ。どの鳴らし方でも 1 小節の clip になる。
/// 既存のアルペジオの名前は前と同じ音符の列 (段 1 の下地)
#[test]
fn backing_types_fit() {
    for (name, t) in TYPES {
        for bar in t.split('|') {
            assert_eq!(bar.len(), 16, "{name}: {bar}");
            assert!(bar.chars().all(|c| "x-.".contains(c)), "{name}");
            assert!(!bar.starts_with('-') && !bar.contains(".-"), "{name}");
            let v: Vec<String> = ["1", "3", "5", "7"].map(String::from).to_vec();
            for mode in [Voicing::Block, Voicing::Spread, Voicing::Stride] {
                let seq = NoteSeq::parse(&bar_text(bar, mode, &v, 0)).unwrap();
                let len: f64 = seq
                    .0
                    .iter()
                    .map(|t| match t {
                        Token::Note { dur, .. } | Token::Rest { dur } => *dur,
                        Token::Bar => 0.0,
                    })
                    .sum();
                assert!((len - 4.0).abs() < 1e-9, "{name} {mode:?}: {len}");
            }
        }
    }
    let old = [
        ("arp_up", "1:16 3 5 8 1 3 5 8 1 3 5 8 1 3 5 8"),
        ("arp_updown", "1:16 3 5 8 5 3 1 3 5 8 5 3 1 3 5 8"),
        ("arp_pedal", "1:16 5 1 8 1 5 1 3 1 5 1 8 1 5 1 3"),
        ("arp_oct", "1:16 8 5 8 1 8 5 8 1 8 5 8 1 8 5 8"),
        ("harp", "1:16 5 8 10 8 5 1 5 8 10 8 5 1 5 8 10"),
        ("arp_techno", "1:16 8 5 3 1 8 5 3 1 8 5 3 1 8 5 3"),
        ("arp_sw8", "1:8 3 5 8 10 8 5 3"),
    ];
    for (name, text) in old {
        let (_, cycle, rate) = ARPS.iter().find(|a| a.0 == name).unwrap();
        assert_eq!(arp_text(cycle, *rate), text, "{name}");
    }
    // ストライド: 1・3 拍の頭は低音 (単音)、それ以外は和音
    let (lo, hi) = stride_split("x-x-x-x-x-x-x-x-");
    assert_eq!(
        (lo.as_str(), hi.as_str()),
        ("x-......x-......", "..x-x-x-..x-x-x-")
    );
    assert_eq!(
        bar_text(&lo, Voicing::Stride, &[], 0),
        "1:0.5b .:1.5b 5,:0.5b .:1.5b"
    );
}

/// 試験用の定義で作曲すると: 作り直した和音は拍の外 (8 分の裏・16 分) にも頭があり、ストライドは低音と和音を交互に
/// 鳴らしてその小節のベースを止め、食いの音は次の小節のコードで鳴り、キメ・合いの手は和音の小節の 1〜2 割、
/// スウィングは曲の量で掛かり、同じ seed からは同じ譜面になる
#[test]
fn backing_generator() {
    let all = songs();
    let (mut off, mut onsets, mut ant, mut ant_moved, mut stride_bars) = (0, 0, 0, 0, 0);
    let (mut mel_bars, mut chord_bars) = (0usize, 0usize);
    let mut swung = 0;
    let mut bad = vec![];
    for (id, s) in &all {
        let chords = s.tracks.iter().find(|t| t.name == "chords").unwrap();
        let mut song_mel = 0;
        let mut song_bars = BTreeSet::new();
        for pl in chords.clips.iter().filter(|p| p.param.is_none()) {
            let c = pl.clip.as_str();
            if !c.starts_with("fill") {
                for k in 0..pl.loops {
                    song_bars.insert(pl.at.bar + k);
                }
            }
            if c.starts_with("bk_kime_") || c.starts_with("bk_ans_") {
                song_mel += pl.loops as usize;
            }
            if c.starts_with("bk_") {
                for (t, ..) in notes(s, c) {
                    onsets += 1;
                    off += (t.fract() != 0.0) as usize;
                }
                if c.ends_with("_sw") {
                    // 8 分の中の 1 つ目の 16 分が 35 / 128 か 36 / 128 拍 (ハウスのジャンルの表、または既定の量)
                    swung += 1;
                    let firsts: BTreeSet<i64> = notes(s, c)
                        .iter()
                        .filter(|n| n.0 * 2.0 == (n.0 * 2.0).floor() && n.1 < 0.5)
                        .map(|n| (n.1 * 128.0).round() as i64)
                        .collect();
                    if firsts.iter().any(|k| !(35..=39).contains(k)) {
                        bad.push(format!("{id}: {c} のスウィング {firsts:?}"));
                    }
                }
            }
            if c.contains("_t_") {
                // ストライド: 和音は 1・3 拍の頭を空け、そこはベースのトラックの低音 (根音・5 度) だけが鳴る
                for (t, ..) in notes(s, c) {
                    if t % 2.0 == 0.0 {
                        bad.push(format!("{id}: {c} の {t} 拍に和音"));
                    }
                }
                for k in 0..pl.loops {
                    let bar = pl.at.bar + k;
                    // 雛形の行の `plays` がベースを抜くセクション (deep-house のミニ・ブレイク) では、ストライドの低音も抜ける
                    if cuts_bass(s, bar) {
                        continue;
                    }
                    stride_bars += 1;
                    for t in s
                        .tracks
                        .iter()
                        .filter(|t| t.name == "bass" || t.name == "sub")
                    {
                        let here: Vec<&str> = t
                            .clips
                            .iter()
                            .filter(|p| p.param.is_none())
                            .filter(|bp| {
                                let bb = (s.clips[&bp.clip].body_len() / 4.0).max(1.0) as u32;
                                bp.at.bar <= bar && bar < bp.at.bar + bp.loops * bb
                            })
                            .map(|bp| bp.clip.as_str())
                            .collect();
                        if here.len() != 1 || !here[0].contains("_low") {
                            bad.push(format!(
                                "{id}: ストライドの {bar} 小節の {} が {here:?}",
                                t.name
                            ));
                        }
                    }
                }
            }
            if c.starts_with("fill_ant") {
                ant += 1;
                // 食いの音の和音 = 同じ積み方を次の小節の頭に置いたときの和音
                let got = stats::chord_voicings(&iso(s, pl, None), "chords");
                let want = stats::chord_voicings(&iso(s, pl, Some(pl.at.bar + 1)), "chords");
                let here = stats::chord_voicings(&iso(s, pl, Some(pl.at.bar)), "chords");
                let same = |a: &[(f64, Vec<i32>)], b: &[(f64, Vec<i32>)]| {
                    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.1 == y.1)
                };
                if got.is_empty() || !same(&got, &want) {
                    bad.push(format!(
                        "{id}: {} 小節の食い {got:?} / 次 {want:?}",
                        pl.at.bar
                    ));
                }
                ant_moved += !same(&here, &got) as usize;
            }
        }
        mel_bars += song_mel;
        chord_bars += song_bars.len();
    }
    let share = mel_bars as f64 / chord_bars as f64;
    eprintln!(
        "拍の外 {off}/{onsets}、食い {ant} (今の小節と違う和音 {ant_moved})、ストライド {stride_bars} 小節、\
         キメ・合いの手 {mel_bars}/{chord_bars} = {share:.3}、スウィングの clip {swung}"
    );
    assert!(bad.is_empty(), "{}", bad[..bad.len().min(20)].join("\n"));
    assert!(off * 4 > onsets, "拍の外の頭 {off}/{onsets}");
    assert!(ant >= 10 && ant_moved * 2 > ant, "食い {ant} / {ant_moved}");
    assert!(stride_bars >= 8, "ストライド {stride_bars}");
    // 和音の小節にはキメ・合いの手を作れない小節 (ストライド・メロディが無い) も含むので、下限は少し緩める
    assert!(
        (0.07..=0.2).contains(&share),
        "キメ・合いの手の割合 {share}"
    );
    assert!(swung > 0);
    // 同じ seed で同じ譜面
    let def = with(Genre::PianoHouse, &TEST);
    let a = serde_saphyr::to_string(&generate(def, 3, &Options::default())).unwrap();
    let b = serde_saphyr::to_string(&generate(def, 3, &Options::default())).unwrap();
    assert!(a == b);
}

/// 和音のトラックを、食いの配置 `pl` 1 つだけにした譜面 (`at` を指定すると、同じ積み方の和音を 1 発その小節の頭に置く)
fn iso(s: &Score, pl: &crate::score::Placement, at: Option<u32>) -> Score {
    let mut s = s.clone();
    let mut q = pl.clone();
    if let Some(bar) = at {
        let chord = s.clips[&pl.clip]
            .notes
            .as_ref()
            .unwrap()
            .0
            .iter()
            .find_map(|t| match t {
                Token::Note { pitches, .. } => Some(format!(
                    "[{}]",
                    pitches
                        .iter()
                        .map(|p| p.to_string())
                        .collect::<Vec<_>>()
                        .join(" ")
                )),
                _ => None,
            })
            .unwrap();
        s.clips.insert(
            "probe".into(),
            Clip {
                pickup: 0.0,
                notes: Some(NoteSeq::parse(&format!("{chord}:16 .:8. .:2.")).unwrap()),
                env: None,
                curve: Curve::Lin,
            },
        );
        q.clip = "probe".into();
        q.at = Pos::bar(bar);
        q.ahead = 0.0;
    }
    let t = s.tracks.iter_mut().find(|t| t.name == "chords").unwrap();
    t.clips = vec![q];
    s
}

/// 8 分のスウィング: 拍の頭の 8 分が 35 / 64 か 36 / 64 拍 (ジャンルの表にスウィングが無いときの既定の量) に伸び、
/// 裏の 8 分がその分遅れる。量は曲で 1 つ
#[test]
fn backing_swing8() {
    const EIGHT: BackingDef = BackingDef {
        verse: &[(("eighth", Voicing::Block), 1.0)],
        drop: &[(("eighth", Voicing::Block), 1.0)],
        swing8: &["chords"],
        ..BackingDef::DEFAULT
    };
    let def = with(Genre::Uplifting, &EIGHT);
    let mut n = 0;
    for seed in 1..=6 {
        let s = generate(def, seed, &Options::default());
        let mut ks = BTreeSet::new();
        for pl in &s.tracks.iter().find(|t| t.name == "chords").unwrap().clips {
            if pl.clip.starts_with("bk_eighth") {
                assert!(pl.clip.ends_with("_sw"), "{seed}: {}", pl.clip);
                for (t, d, _) in notes(&s, &pl.clip) {
                    if t.fract() == 0.0 {
                        ks.insert((d * 64.0).round() as i64);
                    }
                }
                n += 1;
            }
        }
        assert!(
            ks.len() <= 1 && ks.iter().all(|k| SWING.contains(&(*k as f64))),
            "{seed}: {ks:?}"
        );
    }
    assert!(n > 0);
}

/// アルペジオがいつも 1 度から始まる偏りが戻らないこと: 全ジャンル × 4 曲で、曲の最初のアルペジオの clip が 1 度から
/// 始まる曲は半分まで (docs/backing.md 9 章。直す前はほぼ全曲)
#[test]
fn arp_starts_vary() {
    use crate::score::Pitch;
    let (mut n, mut root) = (0, 0);
    for g in GENRES {
        for seed in 1..=4 {
            let s = generate(g, seed, &Options::default());
            let first = s
                .tracks
                .iter()
                .filter(|t| t.name == "arp")
                .flat_map(|t| &t.clips)
                .filter(|c| c.param.is_none())
                .min_by_key(|c| c.at.bar)
                .and_then(|c| s.clips[&c.clip].notes.as_ref())
                .and_then(|q| {
                    q.0.iter().find_map(|t| match t {
                        Token::Note { pitches, .. } => Some(pitches[0]),
                        _ => None,
                    })
                });
            if let Some(p) = first {
                n += 1;
                root += matches!(p, Pitch::Degree { deg: 1, .. }) as usize;
            }
        }
    }
    println!("1 度から始まるアルペジオ {root}/{n}");
    assert!(n >= 40 && root * 2 <= n, "{root}/{n}");
}

/// 和音の刻みの変化 (chord_turn.rs): 使わない曲は譜面が変わらず、使う曲で変わるのはドロップの和音のトラックの 4・8 小節目だけ
/// (ほかの小節は前と同じ刻み)。変わる小節は 8〜25 %、主旋律との半音のぶつかりと 16 分ずれの重なりは増えない
#[test]
fn chord_turns_on_fourth_and_eighth_bars() {
    use crate::compose::genre::SoundDef;
    const N: u64 = 100;
    for g in super::common::heavy_genres() {
        let Some(turn) = g.def().sound.chord_turn else {
            continue;
        };
        let old: &'static GenreDef = Box::leak(Box::new(GenreDef {
            sound: SoundDef {
                chord_turn: None,
                ..g.def().sound.clone()
            },
            ..g.def().clone()
        }));
        // 使う曲、その曲のドロップの和音の小節、変わった小節、(16 分ずれの数, 半音で重なる拍) の (前, 後)
        let (mut used, mut bars, mut turned) = (0, 0, 0);
        let mut rub = [(0.0, 0.0); 2];
        for seed in 1..=N {
            let a = generate(old, seed, &Options::default());
            let b = generate(g, seed, &Options::default());
            if a == b {
                continue;
            }
            used += 1;
            for (x, y) in a.tracks.iter().zip(&b.tracks) {
                assert!(x == y || x.name == turn.track, "{g:?} {seed}: {}", x.name);
            }
            let hits = |s: &Score| -> Vec<(i64, f64, Vec<i32>)> {
                (stats::chord_hits(s, turn.track).into_iter())
                    .map(|(t, d, v)| ((t * 4.0).round() as i64, d, v))
                    .collect()
            };
            let (ha, hb) = (hits(&a), hits(&b));
            let row = |h: &[(i64, f64, Vec<i32>)], bar: u32| -> BTreeSet<i64> {
                let t = (bar as i64 - 1) * 16;
                h.iter()
                    .map(|x| x.0 - t)
                    .filter(|x| (0..16).contains(x))
                    .collect()
            };
            for (i, s) in b.sections.iter().enumerate() {
                let end = b.sections.get(i + 1).map_or(s.at, |x| x.at);
                for bar in s.at..end {
                    let (x, y) = (row(&ha, bar), row(&hb, bar));
                    if s.kind == crate::score::SectionKind::Drop && !x.is_empty() {
                        bars += 1;
                        turned += (x != y) as usize;
                    }
                    if x != y {
                        assert!(
                            s.kind == crate::score::SectionKind::Drop && (bar - s.at) % 4 == 3,
                            "{g:?} {seed}: {bar} 小節目が変わった"
                        );
                        assert!(
                            x.symmetric_difference(&y).count() <= 2,
                            "{g:?} {seed}: {bar} 小節目は別の刻み"
                        );
                    }
                }
            }
            let mel: Vec<_> = MELODY_TRACKS
                .iter()
                .flat_map(|t| stats::expand(&b, t))
                .collect();
            let count = |h: &[(i64, f64, Vec<i32>)]| {
                let (mut flam, mut semi) = (0.0, 0.0);
                for (t, d, v) in h {
                    let at = *t as f64 / 4.0;
                    for m in &mel {
                        if ((m.beat - at).abs() - 0.25).abs() < 0.01 {
                            flam += 1.0;
                        }
                        let over = (m.beat + m.dur).min(at + d) - m.beat.max(at);
                        if v.iter()
                            .any(|n| matches!((n - m.midi).rem_euclid(12), 1 | 11))
                        {
                            semi += over.max(0.0);
                        }
                    }
                }
                [flam, semi]
            };
            for (r, (x, y)) in rub.iter_mut().zip(count(&ha).into_iter().zip(count(&hb))) {
                r.0 += x;
                r.1 += y;
            }
        }
        println!(
            "{g:?}: 使う曲 {used}/{N}、変わった小節 {turned}/{bars}、16 分ずれ {:?}、半音の長さ {:.0?}",
            rub[0], rub[1]
        );
        assert!((55..=80).contains(&used), "{g:?}: {used}/{N}");
        assert!(
            (bars * 8 / 100..=bars / 4).contains(&turned),
            "{g:?}: {turned}/{bars}"
        );
        for (x, y) in rub {
            assert!(y <= x * 1.01, "{g:?}: 主旋律とのぶつかり {x} → {y}");
        }
    }
}
