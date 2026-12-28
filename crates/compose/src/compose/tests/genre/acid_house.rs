//! acid-house 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use crate::score::Token;
use crate::synth::ModSrc;

pub(super) const LIMITS: Limits = Limits {
    // 短調 0.4・ドリア 0.3 (短調系 7 割)。実測 + 0.05 の余裕
    minor_max: 0.75,
    ..Limits::DEFAULT
};

/// 303 のベースの弾き方: (アクセントの割合, スライドの割合)。曲ごとに作る 3 つのライン (`acid_bass*`) の音で数える
fn articulation(s: &Score) -> (f64, f64) {
    let (mut n, mut acc, mut tie) = (0, 0, 0);
    // スウィングを掛けた clip は `_sw` の名前になる。使われなかったラインは譜面に残らない
    let lines = s.clips.iter().filter(|(k, _)| {
        ["acid_bass", "acid_bass_lo", "acid_bass2"].contains(&k.trim_end_matches("_sw"))
    });
    for (_, c) in lines {
        for t in c.notes.iter().flat_map(|x| x.0.iter()) {
            if let Token::Note { vel, tie: ti, .. } = t {
                n += 1;
                acc += vel.is_some_and(|v| v >= 108) as usize;
                tie += *ti as usize;
            }
        }
    }
    (acc as f64 / n.max(1) as f64, tie as f64 / n.max(1) as f64)
}

/// トラックの `filter.cutoff` のオートメーションの (最小, 最大) Hz
fn cutoff_range(s: &Score, track: &str) -> (f32, f32) {
    let t = s.tracks.iter().find(|t| t.name == track).unwrap();
    let mut cut = (f32::MAX, f32::MIN);
    for c in t
        .clips
        .iter()
        .filter(|c| c.param.as_deref() == Some("filter.cutoff"))
    {
        for &(_, v) in &s.clips[&c.clip].env.as_ref().unwrap().0 {
            cut = (cut.0.min(v), cut.1.max(v));
        }
    }
    cut
}

/// 音の高さの平均 (MIDI)
fn mean_midi(s: &Score, track: &str) -> f64 {
    let v = stats::expand(s, track);
    v.iter().map(|e| e.midi as f64).sum::<f64>() / v.len().max(1) as f64
}

/// アシッドハウスの形と決め手 (20 曲、docs/genres/acid-house.md): 118〜125 BPM、2:00〜5:00、転調しない。ベース `bass` は
/// モノ (glide あり) の 303 (`techno_acid`、レゾナンス 0.55 以上 (曲ごとの揺らぎ `vary` の後)、ステップ型 LFO の変調 2 本)。303 の音の 1.5 割以上にアクセント (スライドは
/// 20 曲の平均で 1 割以上)、カットオフの掃引が 450 Hz 以下から 1.5 kHz 以上。ハットのスウィング 54〜58 %、キック・クラップはストレート。
/// 同じ seed の acid-techno と比べて (20 曲の平均): 303 (acid-house の bass / acid-techno の lead) の音が 1 オクターブ以上低い、
/// 和音 (chords・pad) の発音が 1.5 倍以上
#[test]
fn acid_house_shape() {
    let mut bad = vec![];
    let n = 20;
    let (mut sum, mut at) = ([0.0; 4], [0.0; 2]);
    let mut drives: Vec<f32> = vec![];
    for seed in 1..=n {
        let s = generate(Genre::AcidHouse, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(118.0..=125.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        let bass = s.tracks.iter().find(|t| t.name == "bass").unwrap();
        let ok = match &bass.inst {
            crate::score::Instrument::Synth(p) => {
                p.voices == 1
                    && p.glide > 0.0
                    && p.filter.reso >= 0.55
                    && p.mods.iter().filter(|m| m.src == ModSrc::Step).count() == 2
            }
            _ => false,
        };
        if synth_name(&s, "bass").as_deref() != Some("TechnoAcid") || !ok {
            bad.push(format!("{seed}: bass がモノの 303 でない"));
        }
        if let Some(d) = bass.fx.iter().find_map(|f| match f {
            crate::fx::FxSpec::Drive(d) => Some(d.amount),
            _ => None,
        }) {
            drives.push(d);
        }
        let (acc, slide) = articulation(&s);
        let cut = cutoff_range(&s, "bass");
        if acc < 0.15 || cut.0 > 450.0 || cut.1 < 1500.0 {
            bad.push(format!(
                "{seed}: アクセント {acc:.2} スライド {slide:.2} カットオフ {cut:?}"
            ));
        }
        let g = super::tech_house::groove(&s);
        match g.swing {
            Some(sw) if (54.0..=58.0).contains(&sw) => {}
            sw => bad.push(format!("{seed}: ハットのスウィング {sw:?}")),
        }
        for t in ["kick", "clap"] {
            if swing_of(&s, t).is_some_and(|x| (x - 50.0).abs() > 0.1) {
                bad.push(format!("{seed} {t}: ストレートでない"));
            }
        }
        let a = generate(Genre::AcidTechno, seed, &Options::default());
        let ga = super::tech_house::groove(&a);
        sum[0] += acc / n as f64;
        sum[1] += slide / n as f64;
        sum[2] += g.chords / n as f64;
        sum[3] += mean_midi(&s, "bass") / n as f64;
        at[0] += ga.chords / n as f64;
        at[1] += mean_midi(&a, "lead") / n as f64;
    }
    println!(
        "アクセント {:.2}、スライド {:.2}、和音の発音 / 小節 {:.2} (acid-techno {:.2})、303 の高さの平均 {:.1} (acid-techno の lead {:.1})",
        sum[0], sum[1], sum[2], at[0], sum[3], at[1]
    );
    // スライドは違う高さの次の音にだけ付くので曲ごとの差が大きい (根音の続く曲は少ない)。20 曲の平均で見る
    if sum[1] < 0.1 {
        bad.push(format!("スライド {:.2}", sum[1]));
    }
    // ユーザーの回答 2 通目の 5: 歪みの量に曲ごとの幅 (クリーン寄り〜軽いオーバードライブ)。上限は acid-techno (3.0〜) より弱い
    let lo = drives.iter().copied().fold(f32::MAX, f32::min);
    let hi = drives.iter().copied().fold(0.0, f32::max);
    println!("303 の歪み {lo:.2}〜{hi:.2} ({} 曲)", drives.len());
    if drives.len() < n as usize || lo > 1.3 || hi < 2.0 || hi >= 3.0 {
        bad.push(format!("303 の歪み {lo:.2}〜{hi:.2}"));
    }
    if sum[2] < at[0] * 1.5 || sum[3] > at[1] - 12.0 {
        bad.push(format!("acid-techno との差 {sum:?} / {at:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ブレイクの 303 の返し (`acid_echo`) は `bass` と同じ開閉 (カットオフとステップ型 LFO の深さ) で動き、残響だけにならない
/// (残響だけだと 16 分の粒が潰れて雑音に聞こえた。docs/genres/acid-house.md 19 章)
#[test]
fn acid_echo_follows_bass() {
    use crate::fx::FxSpec;
    for seed in 1..=12 {
        let s = generate(Genre::AcidHouse, seed, &Options::default());
        let echo = s.tracks.iter().find(|t| t.name == "acid_echo").unwrap();
        let bass = s.tracks.iter().find(|t| t.name == "bass").unwrap();
        let autos: Vec<_> = echo.clips.iter().filter(|c| c.param.is_some()).collect();
        // カットオフ・深さ 2 本を、開く・閉じるの 2 区間ずつ
        assert!(autos.len() >= 6, "{seed}: 返しの開閉 {}", autos.len());
        for c in autos {
            assert!(bass.clips.contains(c), "{seed}: bass に無い動き {c:?}");
        }
        let grain = echo.fx.iter().any(|f| match f {
            FxSpec::Reverb(r) => r.mix < r.dry,
            _ => false,
        });
        assert!(grain, "{seed}: 返しが残響だけ");
    }
}

/// 本場との照合の指標 (docs/genres/acid-house.md 11 章)。acid-techno・deep-house・detroit-techno にも同じ物差しを当てる
#[derive(Default, Debug, Clone, Copy)]
struct Src {
    /// 本当のドロップの数
    drops: f64,
    /// ドロップの 303 (acid-house は `bass`、acid-techno は `acid_main`。303 の無いジャンルはベース `bass`) の繰り返しの長さ (小節。
    /// 譜面の度数の書き方と 16 分の位置が p 小節ずらして重なる最小の p = 1・2・4・8、無ければドロップの長さ。和音で移る分は数えない)
    lp: f64,
    /// 型の長さ (16 分の段。音の 85 % 以上が d 段ずらして重なる最小の d) と、それが 16 の倍数でない (拍とずれていく) ドロップの割合
    cell: f64,
    odd: f64,
    /// 小節あたりの音数・8 分より長い音の割合・違う高さへのスライド (タイ) の割合・音程の種類 (ピッチクラス)
    npb: f64,
    long: f64,
    slide: f64,
    pcs: f64,
    /// ドロップの小節あたりに鳴る 303 (`techno_acid`) のトラックの数
    n303: f64,
    /// ドロップの小節のうち、303 でない上モノ (pad・pad2・chords・lead・lead2・keys・vox) が鳴る割合・主旋律 (`lead`) が鳴る割合
    other: f64,
    lead: f64,
    /// ドロップのうち、303 でない上モノが 1 小節も鳴らない (303 + ドラムだけ) 割合 / スタブ (`chords`) が全部の小節で鳴る割合
    bare: f64,
    full: f64,
    /// 最後のドロップの行 (山。雛形の 32 小節の行は 16 + 16) より前のドロップのうち、303 + ドラムだけの割合と、303 でない上モノが鳴る
    /// 小節の割合 (回答 2 通目の 2 で 303 とドラムだけの区間をときどき差し込むとあるのは最後でないドロップの決まり)
    bare_early: f64,
    other_early: f64,
    /// ドロップのうち、303 の配置がコードに付いて移らない (主音の軸。`follow: none`) 割合
    axis: f64,
}

fn src_metrics(s: &Score) -> Src {
    use crate::compose::stats::{expand_hits, is_harm, is_roll};
    use crate::score::SectionKind;
    use crate::synth::Preset;
    use std::collections::BTreeSet;
    let bars = |ev: &[stats::Ev]| -> BTreeSet<u32> {
        ev.iter()
            .map(|v| (v.beat / 4.0).floor() as u32 + 1)
            .collect()
    };
    let other: BTreeSet<u32> = ["pad", "pad2", "chords", "lead", "lead2", "keys", "vox"]
        .iter()
        .flat_map(|n| bars(&expand_hits(s, n)))
        .collect();
    let lead = bars(&expand_hits(s, "lead"));
    let stab = bars(&expand_hits(s, "chords"));
    let acid: Vec<BTreeSet<u32>> = s
        .tracks
        .iter()
        .filter(|t| matches!(&t.inst, crate::score::Instrument::Synth(p) if p.preset == Some(Preset::TechnoAcid)))
        .map(|t| bars(&expand_hits(s, &t.name)))
        .collect();
    let name = if s.tracks.iter().any(|t| t.name == "acid_main") {
        "acid_main"
    } else {
        "bass"
    };
    let ev = expand_hits(s, name);
    let track = s.tracks.iter().find(|t| t.name == name).unwrap();
    let mut r = Src::default();
    let (mut db, mut nn, mut ties, mut toks) = (0u32, 0.0f64, 0usize, 0usize);
    // 最後のドロップの行の頭 (同じ呼び名 `label` の続くドロップ。呼び名の無い曲は最後のドロップ)
    let drops: Vec<_> = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Drop)
        .collect();
    let mut last_row = drops.last().map_or(0, |x| x.at);
    for w in drops.windows(2).rev() {
        if w[0].at + w[0].bars == w[1].at
            && !w[1].label.is_empty()
            && w[0].label == w[1].label
            && w[1].at == last_row
        {
            last_row = w[0].at;
        }
    }
    let (mut early, mut early_bars) = (0.0, 0u32);
    for x in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
        let range = x.at..x.at + x.bars;
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let mut inn: Vec<&stats::Ev> = ev.iter().filter(|v| v.beat >= a && v.beat < e).collect();
        inn.sort_by(|x, y| x.beat.total_cmp(&y.beat));
        r.drops += 1.0;
        db += x.bars;
        nn += inn.len() as f64;
        r.npb += inn.len() as f64;
        r.long += inn.iter().filter(|v| v.dur > 0.51).count() as f64;
        let k = range.clone().filter(|b| other.contains(b)).count();
        r.other += k as f64;
        r.bare += (k == 0) as u32 as f64;
        if x.at < last_row {
            early += 1.0;
            early_bars += x.bars;
            r.bare_early += (k == 0) as u32 as f64;
            r.other_early += k as f64;
        }
        r.full += range.clone().all(|b| stab.contains(&b)) as u32 as f64;
        let ps: Vec<_> = track
            .clips
            .iter()
            .filter(|c| c.param.is_none() && range.contains(&c.at.bar))
            .collect();
        r.axis += (!ps.is_empty() && ps.iter().all(|c| c.follow == crate::score::Follow::None))
            as u32 as f64;
        r.lead += range.clone().filter(|b| lead.contains(b)).count() as f64;
        r.n303 += range
            .clone()
            .map(|b| acid.iter().filter(|t| t.contains(&b)).count())
            .sum::<usize>() as f64;
        r.pcs += inn
            .iter()
            .map(|v| v.midi.rem_euclid(12))
            .collect::<BTreeSet<_>>()
            .len() as f64;
        for c in track.clips.iter().filter(|c| {
            c.param.is_none() && !is_harm(&c.clip) && !is_roll(&c.clip) && range.contains(&c.at.bar)
        }) {
            for t in s.clips[&c.clip].notes.iter().flat_map(|x| x.0.iter()) {
                if let Token::Note { tie, .. } = t {
                    toks += 1;
                    ties += *tie as usize;
                }
            }
        }
        // 譜面の clip の度数の書き方 (和音に付いて移る前) と 16 分の位置の組。同じ clip のループは同じ型
        let mut set: BTreeSet<(i64, String)> = BTreeSet::new();
        for c in track.clips.iter().filter(|c| {
            c.param.is_none() && !is_harm(&c.clip) && !is_roll(&c.clip) && range.contains(&c.at.bar)
        }) {
            let clip = &s.clips[&c.clip];
            let body = clip.body_len();
            for i in 0..c.loops {
                let off = (c.at.bar - x.at) as f64 * 4.0 + i as f64 * body;
                let mut t = 0.0;
                for tok in clip.notes.iter().flat_map(|n| n.0.iter()) {
                    match tok {
                        Token::Note { pitches, dur, .. } => {
                            set.insert((((off + t) * 4.0).round() as i64, format!("{pitches:?}")));
                            t += dur;
                        }
                        Token::Rest { dur } => t += dur,
                        Token::Bar => {}
                    }
                }
            }
        }
        let len = x.bars as i64 * 16;
        let p = [1, 2, 4, 8]
            .into_iter()
            .filter(|&p| (p as u32) < x.bars)
            .find(|&p| {
                let d = p * 16;
                set.iter()
                    .filter(|v| v.0 + d < len)
                    .all(|v| set.contains(&(v.0 + d, v.1.clone())))
                    && set
                        .iter()
                        .filter(|v| v.0 >= d)
                        .all(|v| set.contains(&(v.0 - d, v.1.clone())))
            })
            .unwrap_or(x.bars as i64);
        r.lp += p as f64;
        // 型の長さ (16 分の段): 音の 85 % 以上が d 段ずらして重なる最小の d (飾りの段は外れてよい)
        let cell = (1..=64)
            .find(|&d| {
                let pairs: Vec<_> = set.iter().filter(|v| v.0 + d < len).collect();
                let hit = pairs
                    .iter()
                    .filter(|v| set.contains(&(v.0 + d, v.1.clone())))
                    .count();
                !pairs.is_empty() && hit as f64 >= 0.85 * pairs.len() as f64
            })
            .unwrap_or(len);
        r.cell += cell as f64;
        r.odd += (cell % 16 != 0) as u32 as f64;
    }
    let f = db.max(1) as f64;
    for v in [&mut r.npb, &mut r.n303, &mut r.other, &mut r.lead] {
        *v /= f;
    }
    r.long /= nn.max(1.0);
    r.slide = ties as f64 / toks.max(1) as f64;
    r.lp /= r.drops.max(1.0);
    r.cell /= r.drops.max(1.0);
    r.odd /= r.drops.max(1.0);
    r.pcs /= r.drops.max(1.0);
    r.bare /= r.drops.max(1.0);
    r.full /= r.drops.max(1.0);
    r.axis /= r.drops.max(1.0);
    r.bare_early /= f64::max(early, 1.0);
    r.other_early /= early_bars.max(1) as f64;
    r
}

/// 本場との照合 (30 曲、同じ seed の acid-techno・deep-house・detroit-techno と同じ指標。docs/genres/acid-house.md 11 章)。
/// ドロップの 303 (`bass`) は 1 小節か 12 段の型の繰り返し (型の長さ 20 段以下、拍とずれていく型が 1 割以上)、長い音 5 % 以下・
/// スライド 15 % 以上。acid-techno とは 303 の本数 (1 本以下 / 2 本以上) とテンポの帯で分かれる。`--nocapture` で値・BPM・旋法の分布を出す
#[test]
fn acid_house_source() {
    let n = 30;
    let mut sums = vec![];
    for g in [
        Genre::AcidHouse,
        Genre::AcidTechno,
        Genre::DeepHouse,
        Genre::DetroitTechno,
    ] {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        let mut bpm = (f64::MAX, f64::MIN);
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            bpm = (bpm.0.min(s.tempo[0].bpm), bpm.1.max(s.tempo[0].bpm));
            let x = src_metrics(&s);
            m.drops += x.drops;
            for (a, b) in [
                (&mut m.lp, x.lp),
                (&mut m.cell, x.cell),
                (&mut m.odd, x.odd),
                (&mut m.npb, x.npb),
                (&mut m.long, x.long),
                (&mut m.slide, x.slide),
                (&mut m.pcs, x.pcs),
                (&mut m.n303, x.n303),
                (&mut m.other, x.other),
                (&mut m.lead, x.lead),
                (&mut m.bare, x.bare),
                (&mut m.full, x.full),
                (&mut m.axis, x.axis),
                (&mut m.bare_early, x.bare_early),
                (&mut m.other_early, x.other_early),
            ] {
                *a += b / n as f64;
            }
        }
        println!("{g:?}: {m:.2?} BPM {bpm:?} 旋法 {scales:?}");
        sums.push((m, bpm));
    }
    let ((at, bpm), (techno, tbpm)) = (sums[0], sums[1]);
    let checks = [
        // ドロップの 303 は 1 小節 (16 段) か 12 段の型の繰り返し (前は 2 小節の型で 32 段)。拍とずれていく型も混ざる
        ("型の長さ", at.cell <= 20.0 && at.odd >= 0.1),
        // 16 分の段 (長い音はスライドで繋ぐだけ)、スライドを選んで置く
        ("長い音とスライド", at.long <= 0.05 && at.slide >= 0.15),
        // acid-techno との区別: 303 は 1 本 (ベース) で acid-techno は平均 1.5 本以上 (acid-techno はユーザーの仕様で最初のドロップが
        // 1 本・ほかは 2 本、30 曲で 1.81)、テンポの帯が重ならない
        (
            "acid-techno との区別",
            at.n303 <= 1.0 && techno.n303 >= 1.5 && bpm.1 < tbpm.0,
        ),
        // ユーザーの回答 2 通目の 1: 主音の軸で回す曲を混ぜる (半分ほど。ほかは根音に付いて移る)
        ("主音の軸", (0.3..=0.7).contains(&at.axis)),
        // 回答 2 通目の 2: 最後でないドロップは 303 + ドラムだけか、ときどき差し込む。スタブが全部の小節で鳴るドロップは無い。
        // (構成の雛形の後: 最後のドロップの行 (クライマックス・ジャム) が表の 32 小節で、全ドロップの半分を超えるので、割合は最後の
        // 行より前のドロップで見る。docs/genres/acid-house.md 14 章)
        (
            "ドロップの 303 以外の音",
            at.bare_early >= 0.2 && at.full == 0.0 && at.other_early <= 0.75,
        ),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {at:?} / {techno:?}");
}

/// キット 808・707 (docs/genres/acid-house.md): 各部品の 1 発の RMS が basic と ±5 dB (タムは ±7)、808 のキックは bigroom より尾が長く
/// (120 Hz 未満 -20 dB まで)、音程の落ちが速く (基音が 100 ms の値の 1.2 倍に下がるまで)、歪みが軽い (2 kHz 以上が bigroom より 10 dB 以上少ない)
#[test]
fn kit_808_parts() {
    let hit = |kind: &str, kit: &str| {
        let inst = format!("{{type: drum, kind: {kind}, kit: {kit}}}");
        super::super::common::render_one(&inst, "{ notes: \"x:1\" }", "1", "none", 2).pcm
    };
    let mut bad = vec![];
    for (kit, kind) in ["808", "707"].into_iter().flat_map(|kit| {
        [
            "kick", "snare", "clap", "hat", "open_hat", "tom", "crash", "ride",
        ]
        .map(|kind| (kit, kind))
    }) {
        let x = hit(kind, kit);
        let rms_db = super::super::common::rms_db;
        let (r, rb) = (rms_db(&x), rms_db(&hit(kind, "basic")));
        println!("{kit} {kind}: RMS {r:.1} (basic {rb:.1})");
        let lim = if kind == "tom" { 7.0 } else { 5.0 };
        if !x.iter().all(|v| v.is_finite()) || (r - rb).abs() > lim {
            bad.push(format!(
                "キット {kit} の {kind}: RMS {r:.1} (basic {rb:.1})"
            ));
        }
    }
    let kick = |kit: &str| {
        let pcm = hit("kick", kit);
        let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        kick_feats(&mono)
    };
    let (k, big) = (kick("808"), kick("bigroom"));
    println!(
        "キック 808 余韻 {:.0} ms・落ち {:.0} ms・クレスト {:.1} dB・帯域 {:?} / bigroom {:.0}・{:.0}・{:.1}・{:?}",
        k.low_t20,
        k.fall_ms,
        k.crest,
        k.bands.map(|v| (v * 10.0).round() / 10.0),
        big.low_t20,
        big.fall_ms,
        big.crest,
        big.bands.map(|v| (v * 10.0).round() / 10.0),
    );
    if k.low_t20 <= big.low_t20 || k.fall_ms >= big.fall_ms || k.bands[4] > big.bands[4] - 10.0 {
        bad.push(format!(
            "余韻 {:.0} (bigroom {:.0})・落ち {:.0} ({:.0})・2 kHz 以上 {:.1} ({:.1})",
            k.low_t20, big.low_t20, k.fall_ms, big.fall_ms, k.bands[4], big.bands[4]
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
