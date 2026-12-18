//! euphoric 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // ハードスタイルは短調のユーフォリックが主 (docs/genres.md「ハードスタイル」)。長調は 2.5 割
    minor_max: 0.9,
    ..Limits::DEFAULT
};

/// ハードスタイルらしい音と形 (20 曲、docs/genres.md「ハードスタイル」): 147〜153 BPM、2:00〜5:00、セットアップ 8 小節と
/// 8 小節単位のセクション。キックのトラックはキット hard でハードクリップを通る。ドロップ (クライマックス) にベースは無く
/// (低域はキックの尾。docs/genres/euphoric.md 11 章)、ヴァース (ミッドイントロ) のベースはリバースベース (`bass_rev*`)。ドロップは 4 小節ごとに 2 小節目の終わりが 3 連の 8 分・
/// 4 小節目の終わりが 8 分のキックのフィル。ブレイクがある曲が 8 割以上。キット hard のキックは尾が長い (-20 dB まで
/// 250 ms 以上 = 150 BPM の 4 分の 6 割) が 1 拍 (400 ms) の中で切れる
#[test]
fn euphoric_shape() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    let (mut brk, mut trip, mut eight) = (0, 0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::Euphoric, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(147.0..=153.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        brk += s.sections.iter().any(|x| x.kind == K::Break) as u64;
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        let hard = matches!(&kick.inst, crate::score::Instrument::Drum(d) if d.kit == crate::synth::DrumKit::Hard);
        if !hard || !kick.fx.iter().any(|f| f.name() == "hardclip") {
            bad.push(format!("{seed}: キックがキット hard + hardclip でない"));
        }
        trip += kick
            .clips
            .iter()
            .filter(|c| c.clip == "hs_kick_trip")
            .count();
        eight += kick.clips.iter().filter(|c| c.clip == "hs_kick_8").count();
        let real = |x: &crate::score::Section| x.kind == K::Drop && !x.name.contains("fake");
        let (bass, _) = beat_hist_where(&s, "bass", real);
        if !bass.is_empty() {
            bad.push(format!("{seed}: ドロップにベースがある {bass:?}"));
        }
        let verse = |x: &crate::score::Section| x.kind == K::Verse;
        for c in s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none() && !c.clip.starts_with("fill_"))
            .filter(|c| s.sections.iter().any(|x| verse(x) && x.at == c.at.bar))
        {
            if !c.clip.starts_with("bass_rev") {
                bad.push(format!("{seed}: ヴァースのベース {}", c.clip));
            }
        }
    }
    println!("ブレイク {brk} / {n}、キックのフィル 3 連 {trip}・8 分 {eight}");
    if brk * 10 < n * 8 || trip < n as usize || eight < n as usize {
        bad.push(format!("ブレイク {brk}、フィル {trip} / {eight}"));
    }
    // キックの長さ: 1 発のピークから -20 dB まで
    let x = render_one(
        "{type: drum, kind: kick, kit: hard}",
        "{ notes: \"x:1\" }",
        "1",
        "none",
        2,
    )
    .pcm;
    let mono: Vec<f32> = x.chunks(2).map(|f| f[0].abs()).collect();
    let pk = mono.iter().cloned().fold(0f32, f32::max);
    let at = mono.iter().position(|&v| v == pk).unwrap();
    let end = mono.len() - mono.iter().rev().position(|&v| v > pk * 0.1).unwrap();
    let ms = (end - at) as f64 / 48.0;
    println!("キック -20 dB まで {ms:.0} ms");
    if !(250.0..=400.0).contains(&ms) {
        bad.push(format!("キックの尾 {ms:.0} ms"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標 (docs/genres/euphoric.md 10 章。1 曲分)
#[derive(Default, Debug, Clone, Copy)]
struct Src {
    /// 本当のドロップの数と、主旋律 (lead) が 0.5 音 / 小節を超えるドロップ (メロディのあるクライマックス) の数
    drops: f64,
    mel_drops: f64,
    /// ブレイクの数と、旋律 (keys・lead・vox) が鳴るブレイクの数
    breaks: f64,
    mel_breaks: f64,
    /// ビルドの数と、スネアのロールがあるビルドの数
    builds: f64,
    roll_builds: f64,
    /// ヴァース (ミッドイントロ) の数と、主旋律 (lead) が鳴るヴァースの数
    verses: f64,
    lead_verses: f64,
    /// 本当のドロップの和音のうち、その頭のキックの尾が和音の根音と同じピッチクラスの割合
    agree: f64,
    /// 本当のドロップのキックの尾の高さの種類
    heights: f64,
    /// ドロップの 3 連のキックのフィル (`hs_kick_trip`) の数
    trip: f64,
}

/// 譜面の拍 `t` (曲頭から 0 始まり) のキックの `tune` (オートメーションが無ければ音色の値)
fn kick_tune_at(s: &crate::score::Score, t: f64) -> f32 {
    let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
    let base = match &kick.inst {
        crate::score::Instrument::Drum(d) => d.tune,
        _ => 0.0,
    };
    let start = |c: &crate::score::Placement| (c.at.bar - 1) as f64 * 4.0 + c.at.beat - 1.0;
    let Some(c) = kick
        .clips
        .iter()
        .filter(|c| c.param.as_deref() == Some("tune") && start(c) <= t + 1e-9)
        .max_by(|a, b| start(a).total_cmp(&start(b)))
    else {
        return base;
    };
    let e = s.clips[&c.clip].env.as_ref().unwrap();
    e.0.iter()
        .rev()
        .find(|p| p.0 <= t - start(c) + 1e-9)
        .map_or(e.0[0].1, |p| p.1)
}

/// `end`: キットのキックの尾の終点 (MIDI)
fn src_metrics(s: &crate::score::Score, end: f32) -> Src {
    use crate::compose::stats::expand;
    use crate::score::SectionKind as K;
    let mut r = Src::default();
    let notes_in = |name: &str, x: &crate::score::Section| {
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        expand(s, name)
            .iter()
            .filter(|v| v.beat >= a && v.beat < e)
            .count()
    };
    let mut heights = std::collections::BTreeSet::new();
    for x in &s.sections {
        match x.kind {
            K::Drop if !x.name.contains("fake") => {
                r.drops += 1.0;
                r.mel_drops += (notes_in("lead", x) as f64 / x.bars as f64 > 0.5) as u32 as f64;
                for b in 0..x.bars * 4 {
                    let t = (x.at - 1 + b / 4) as f64 * 4.0 + (b % 4) as f64;
                    heights.insert((kick_tune_at(s, t) * 100.0).round() as i32);
                }
            }
            K::Break => {
                r.breaks += 1.0;
                r.mel_breaks +=
                    (["keys", "lead", "vox"].iter().any(|n| notes_in(n, x) > 0)) as u32 as f64;
            }
            K::Build => {
                r.builds += 1.0;
                let snare = s.tracks.iter().filter(|t| t.name == "snare");
                r.roll_builds += snare.flat_map(|t| &t.clips).any(|c| {
                    c.param.is_none()
                        && c.clip.starts_with("roll")
                        && c.at.bar >= x.at
                        && c.at.bar < x.at + x.bars
                }) as u32 as f64;
            }
            K::Verse => {
                r.verses += 1.0;
                r.lead_verses += (notes_in("lead", x) > 0) as u32 as f64;
            }
            _ => {}
        }
    }
    r.heights = heights.len() as f64;
    // 和音の頭の拍 (小節の中の和音の数で等分。kick_pitch と同じ)
    let line = crate::compose::stats::bass_line(s);
    let (mut agree, mut n) = (0, 0);
    for (i, c) in line.iter().enumerate() {
        let k = line[..i]
            .iter()
            .rev()
            .take_while(|x| x.bar == c.bar)
            .count();
        let per = line.iter().filter(|x| x.bar == c.bar).count();
        let t = (c.bar - 1) as f64 * 4.0 + 4.0 * k as f64 / per as f64;
        let real = s.sections.iter().any(|x| {
            x.kind == K::Drop && !x.name.contains("fake") && (x.at..x.at + x.bars).contains(&c.bar)
        });
        if real {
            let pc = (end + kick_tune_at(s, t + 0.1)).round() as i32;
            agree += ((pc - c.midi).rem_euclid(12) == 0) as u32;
            n += 1;
        }
    }
    r.agree = agree as f64 / n.max(1) as f64;
    r.trip = s
        .tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .filter(|c| c.clip == "hs_kick_trip")
        .count() as f64;
    r
}

/// 本場との照合 (30 曲、同じ seed の rawstyle と同じ指標。docs/genres/euphoric.md 10 章): 本当のドロップの 3/4 以上が
/// 主旋律のあるクライマックス (rawstyle より多い。残りは 11 章のアンチクライマックス)、ブレイクで旋律 (ピアノ・リード・合唱) が鳴る、ビルドにスネアのロール、
/// ドロップのキックの尾がコードの根音をなぞり 1 曲で 2 つ以上の高さに動く、ドロップに 3 連のキックのフィル。`--nocapture` で値と旋法の分布を出す
#[test]
fn euphoric_source() {
    let n = 30;
    let mut sums = vec![];
    for (g, end) in [(Genre::Euphoric, 31.35), (Genre::Rawstyle, 30.64)] {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        let mut bpm = 0.0;
        let f = n as f64;
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            bpm += s.tempo[0].bpm / f;
            let x = src_metrics(&s, end);
            m.drops += x.drops;
            m.mel_drops += x.mel_drops;
            m.breaks += x.breaks;
            m.mel_breaks += x.mel_breaks;
            m.builds += x.builds;
            m.roll_builds += x.roll_builds;
            m.verses += x.verses;
            m.lead_verses += x.lead_verses;
            m.agree += x.agree / f;
            m.heights += x.heights / f;
            m.trip += x.trip / f;
        }
        println!(
            "{g:?}: {bpm:.1} BPM、メロディのあるドロップ {}/{}、旋律のあるブレイク {}/{}、スネアのロールのあるビルド {}/{}、\
             主旋律のあるヴァース {}/{}、ドロップのキックの尾が和音の根音 {:.2}、ドロップのキックの高さ {:.1} 種/曲、3 連のキックのフィル {:.1} /曲、旋法 {scales:?}",
            m.mel_drops,
            m.drops,
            m.mel_breaks,
            m.breaks,
            m.roll_builds,
            m.builds,
            m.lead_verses,
            m.verses,
            m.agree,
            m.heights,
            m.trip
        );
        sums.push(m);
    }
    let (e, r) = (sums[0], sums[1]);
    let checks = [
        (
            "メロディのあるクライマックス",
            // 1 回目のドロップは 3 曲に 1 曲がアンチクライマックス (構成の雛形。16 章。30 曲で 81/98)。基準は全曲がアンチクライマックスだった
            // 時 (14 章) の 5 割のまま
            e.mel_drops / e.drops >= 0.5 && e.mel_drops / e.drops > r.mel_drops / r.drops,
        ),
        ("ブレイクの旋律", e.mel_breaks / e.breaks >= 0.9),
        ("ビルドのスネアのロール", e.roll_builds / e.builds >= 0.9),
        (
            "キックの尾がコードの根音",
            e.agree >= 0.9 && e.heights >= 2.5,
        ),
        ("3 連のキックのフィル", e.trip >= 1.0),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {e:?} / {r:?}");
}

/// ドロップのキックの尾 (ユーザーの仕様 4。docs/genres/euphoric.md 11 章): ドロップの減衰 (`drop_decay`) で、低域 (120 Hz 未満) が
/// -20 dB に落ちるまでが 1 拍の 0.85〜1.0 (次のキックまで低域が途切れない・重なりすぎない)。147・150・153 BPM。
/// キットのまま (減衰 1.0) は 1 拍の約半分
#[test]
fn euphoric_kick_tail() {
    use super::super::sound::kick_feats;
    let mut bad = vec![];
    for bpm in [147.0, 150.0, 153.0] {
        let dec = crate::compose::genre::euphoric::drop_decay(bpm);
        for d in [1.0, dec] {
            let inst = format!("{{type: drum, kind: kick, kit: hard, decay: {d}}}");
            let pcm = render_one(&inst, "{ notes: \"x:1\" }", "1", "none", 2).pcm;
            let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
            let k = kick_feats(&mono);
            let r = k.low_t20 / (60_000.0 / bpm);
            println!(
                "{bpm} BPM: 減衰 {d}、尾 {:.0} ms (1 拍の {r:.2})、クレスト {:.1} dB",
                k.low_t20, k.crest
            );
            if d == dec && !(0.85..=1.0).contains(&r) {
                bad.push(format!("{bpm} BPM: 尾 {:.0} ms ({r:.2} 拍)", k.low_t20));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーザーの仕様 (回答 4 通目。docs/genres/euphoric.md 11 章) の数 (1 曲分)
#[derive(Default, Debug, Clone, Copy)]
struct Spec {
    /// (4) 本当のドロップのベースの音の数
    drop_bass: u32,
    /// (4) ヴァース (ミッドイントロ) の数と、ベースが鳴るヴァースの数
    verses: u32,
    bass_verses: u32,
    /// (3) スクリーチが後半に鳴るヴァースの数、ヴァースの前半に鳴るヴァースの数
    scr_verses: u32,
    scr_first: u32,
    /// (3) 最初のドロップの前のヴァース (ミッドイントロ) の数と、うち後半にスクリーチが鳴る数
    mids: u32,
    scr_mids: u32,
    /// (2) ドロップの連なり (すぐ続く本当のドロップ) が 2 つ以上の曲か、アンチクライマックス (主旋律が 0.5 音 / 小節以下の本当の
    /// ドロップ) のある曲か、それが最初の連なりだけで最後のドロップがクライマックスか
    multi: u32,
    anti_song: u32,
    anti_first: u32,
    /// (2) アンチクライマックスの小節と、うちスクリーチ・旋律 (lead*・arp・keys・vox。最後の小節を除く)・supersaw の和音 (chords。下に敷くパッドは残す) の鳴る小節
    anti_bars: u32,
    anti_scr: u32,
    anti_mel: u32,
    anti_harm: u32,
    /// (2) 最初の連なりがクライマックス (主旋律のある本当のドロップ) の曲と、その連なりの小節・うち主旋律 (lead)・supersaw の和音 (chords) の鳴る小節
    climax_first: u32,
    c1_bars: u32,
    c1_lead: u32,
    c1_harm: u32,
    /// (3) ヴァースのスクリーチの音の数と、うちキックの拍 (4 分の頭) の音
    scr_notes: u32,
    scr_on_kick: u32,
    /// (6-1) アンチクライマックスの小節のうちパッド (pad・pad2) が鳴る小節、パッドの配置の度数の種類の最大 (主音に固定した
    /// 配置 (follow: none) の 1 度・5 度なら 2。和音の積み・根音を追う配置 (follow: chord_near・root など) は 3 度を含むとみなす)、
    /// パッドのカットオフ (pad の filter.cutoff の固定・スイープの値) の最大
    anti_pad: u32,
    anti_pad_pcs: u32,
    anti_pad_cut: f64,
    /// (7-1) アンチクライマックスのパッドの音の数と、うちその時のキーの主音・5 度でない音
    anti_pad_notes: u32,
    anti_pad_off: u32,
    /// (7-2) 16 小節以上のビルドのある曲・うちサブの持続音 (`build_sub`) のある曲、サブの音の数と、うち長いビルドの最後の
    /// 8 小節の外・主音でない・ドロップ前のギャップに掛かる音、ビルドの最後の小節まで鳴る音
    long_build: u32,
    sub_song: u32,
    sub_notes: u32,
    sub_bad: u32,
    sub_to_end: u32,
    /// (6-3) ヴァースの後半の 4 小節の区切りの数と、うちスクリーチが 2 小節以上で鳴る区切りの数
    scr_blocks: u32,
    scr_dense: u32,
    /// (6-4) ビルドのベースの音の数、ベースが鳴るイントロ・アウトロの数
    build_bass: u32,
    edge_bass: u32,
}

fn spec_count(s: &crate::score::Score) -> Spec {
    use crate::compose::stats::expand;
    use crate::score::SectionKind as K;
    let mut c = Spec::default();
    let bass = expand(s, "bass");
    let scr = expand(s, "screech");
    let notes_in = |v: &[crate::compose::stats::Ev], x: &crate::score::Section| {
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        v.iter().filter(|v| v.beat >= a && v.beat < e).count() as u32
    };
    let bars_of = |pred: &dyn Fn(&str) -> bool| -> std::collections::BTreeSet<u32> {
        s.tracks
            .iter()
            .filter(|t| pred(&t.name))
            .flat_map(|t| expand(s, &t.name))
            .map(|v| (v.beat / 4.0).floor() as u32 + 1)
            .collect()
    };
    let scr_bars = bars_of(&|n| n == "screech");
    let mel_bars = bars_of(&|n| n.starts_with("lead") || ["arp", "keys", "vox"].contains(&n));
    let harm_bars = bars_of(&|n| n == "chords");
    let lead_bars = bars_of(&|n| n == "lead");
    let lead = expand(s, "lead");
    let drops: Vec<&crate::score::Section> = s
        .sections
        .iter()
        .filter(|x| x.kind == K::Drop && !x.name.contains("fake"))
        .collect();
    // 連なりごとの (アンチクライマックスか) の並び
    let mut chains: Vec<Vec<bool>> = vec![];
    for (i, x) in drops.iter().enumerate() {
        let anti = notes_in(&lead, x) as f64 / x.bars as f64 <= 0.5;
        if anti {
            c.anti_bars += x.bars;
            for b in x.at..x.at + x.bars {
                c.anti_scr += scr_bars.contains(&b) as u32;
                // 最後の小節は次のセクション (ブレイクの主題) の弱起が入ることがあるので見ない
                c.anti_mel += (mel_bars.contains(&b) && b + 1 < x.at + x.bars) as u32;
                c.anti_harm += harm_bars.contains(&b) as u32;
            }
        }
        match chains.last_mut() {
            Some(ch) if drops[i - 1].at + drops[i - 1].bars == x.at => ch.push(anti),
            _ => chains.push(vec![anti]),
        }
    }
    // (6-1) アンチクライマックスのパッド
    let pads: Vec<crate::compose::stats::Ev> = expand(s, "pad")
        .into_iter()
        .chain(expand(s, "pad2"))
        .collect();
    for x in drops
        .iter()
        .filter(|x| notes_in(&lead, x) as f64 / x.bars as f64 <= 0.5)
    {
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let inside: Vec<_> = pads.iter().filter(|v| v.beat >= a && v.beat < e).collect();
        // (7-1) 主音 (+5 度) のペダル: その時のキー (転調した区間はその調) の主音・5 度だけ
        for v in &inside {
            let bar = (v.beat / 4.0).floor() as u32 + 1;
            let k = s
                .key
                .iter()
                .rev()
                .find(|k| k.at.bar <= bar)
                .unwrap_or(&s.key[0]);
            c.anti_pad_notes += 1;
            c.anti_pad_off += ![0, 7].contains(&(v.midi - k.root.midi).rem_euclid(12)) as u32;
        }
        c.anti_pad += inside
            .iter()
            .map(|v| (v.beat / 4.0).floor() as u32)
            .collect::<std::collections::BTreeSet<_>>()
            .len() as u32;
        // パッドの配置の度数 (follow: none 以外は和音の積み・根音を追う配置として 3 度扱い)
        for t in s
            .tracks
            .iter()
            .filter(|t| t.name == "pad" || t.name == "pad2")
        {
            for p in t
                .clips
                .iter()
                .filter(|p| p.param.is_none() && (x.at..x.at + x.bars).contains(&p.at.bar))
            {
                let mut degs = std::collections::BTreeSet::new();
                for tok in &s.clips[&p.clip].notes.as_ref().unwrap().0 {
                    if let crate::score::Token::Note { pitches, .. } = tok {
                        for pt in pitches {
                            if let crate::score::Pitch::Degree { deg, .. } = pt {
                                degs.insert((deg - 1).rem_euclid(7));
                            }
                        }
                    }
                }
                if p.follow != crate::score::Follow::None {
                    degs.insert(2);
                }
                c.anti_pad_pcs = c.anti_pad_pcs.max(degs.len() as u32);
            }
        }
        for v in super::psytrance::param_vals(s, "pad", "filter.cutoff", x.at, x.at + x.bars) {
            c.anti_pad_cut = c.anti_pad_cut.max(v);
        }
    }
    // (7-2) 長いビルドの最後のサブの持続音
    let long: Vec<&crate::score::Section> = s
        .sections
        .iter()
        .filter(|x| x.kind == K::Build && x.bars >= 16)
        .collect();
    let sub = expand(s, "build_sub");
    c.long_build = !long.is_empty() as u32;
    c.sub_song = !sub.is_empty() as u32;
    for v in &sub {
        c.sub_notes += 1;
        let bar = (v.beat / 4.0).floor() as u32 + 1;
        let k = s
            .key
            .iter()
            .rev()
            .find(|k| k.at.bar <= bar)
            .unwrap_or(&s.key[0]);
        let end = v.beat + v.dur;
        let ok = long.iter().any(|x| {
            let e = (x.at + x.bars - 1) as f64 * 4.0;
            v.beat >= e - 32.0 - 1e-6 && end <= e + 1e-6 && {
                // ドロップ前のギャップ (入力ゲインを絞る) の頭より前で止める
                let gap = s.tracks.iter().flat_map(|t| &t.clips).find(|pl| {
                    pl.param.as_deref() == Some("input") && pl.at.bar == x.at + x.bars - 1
                });
                gap.is_none() || end <= e - 0.25 + 1e-6
            }
        });
        c.sub_bad += (!ok || (v.midi - k.root.midi).rem_euclid(12) != 0) as u32;
        c.sub_to_end += long
            .iter()
            .any(|x| end >= (x.at + x.bars - 1) as f64 * 4.0 - 4.0) as u32;
    }
    // 最初の連なりの小節
    if chains.first().is_some_and(|ch| ch.iter().all(|&a| !a)) {
        c.climax_first = 1;
        let mut end = 0;
        for x in &drops {
            if end != 0 && x.at != end {
                break;
            }
            end = x.at + x.bars;
            for b in x.at..end {
                c.c1_bars += 1;
                c.c1_lead += lead_bars.contains(&b) as u32;
                c.c1_harm += harm_bars.contains(&b) as u32;
            }
        }
    }
    c.multi = (chains.len() >= 2) as u32;
    c.anti_song = chains.iter().flatten().any(|&a| a) as u32;
    c.anti_first = (c.anti_song == 1
        && chains[0].iter().all(|&a| a)
        && chains[1..].iter().flatten().all(|&a| !a)) as u32;
    for x in &s.sections {
        match x.kind {
            K::Drop if !x.name.contains("fake") => c.drop_bass += notes_in(&bass, x),
            K::Build => c.build_bass += notes_in(&bass, x),
            K::Intro | K::Outro => c.edge_bass += (notes_in(&bass, x) > 0) as u32,
            K::Verse => {
                c.verses += 1;
                c.bass_verses += (notes_in(&bass, x) > 0) as u32;
                let (a, h, e) = (
                    (x.at - 1) as f64 * 4.0,
                    (x.at - 1 + x.bars / 2) as f64 * 4.0,
                    (x.at + x.bars - 1) as f64 * 4.0,
                );
                let first = scr.iter().filter(|v| v.beat >= a && v.beat < h).count();
                let late: Vec<_> = scr.iter().filter(|v| v.beat >= h && v.beat < e).collect();
                c.scr_first += (first > 0) as u32;
                c.scr_verses += !late.is_empty() as u32;
                let mid = s.sections.iter().all(|y| y.kind != K::Drop || y.at > x.at);
                c.mids += mid as u32;
                c.scr_mids += (mid && !late.is_empty()) as u32;
                c.scr_notes += late.len() as u32;
                c.scr_on_kick += late.iter().filter(|v| v.beat.fract() < 1e-6).count() as u32;
                // 後半の 4 小節の区切りごとに、スクリーチの鳴る小節の数
                for blk in (x.at + x.bars / 2..x.at + x.bars).step_by(4) {
                    let bars: std::collections::BTreeSet<u32> = late
                        .iter()
                        .map(|v| (v.beat / 4.0).floor() as u32 + 1)
                        .filter(|b| (blk..blk + 4).contains(b))
                        .collect();
                    c.scr_blocks += 1;
                    c.scr_dense += (bars.len() >= 2) as u32;
                }
            }
            _ => {}
        }
    }
    c
}

/// ユーザーの仕様 (回答 4 通目。docs/genres/euphoric.md 11 章) の照合 (30 曲): (4) ドロップにベースが無く (低域はキックの尾。
/// 尾の長さは `euphoric_kick_tail`)、ヴァース (ミッドイントロ) の 9 割以上でリバースベースが鳴る。(3) 最初のドロップの前のヴァース
/// (ミッドイントロ) は全部、ヴァース全体の 8 割以上で、後半にだけ短いスクリーチが鳴り、キックの拍に音が無い
/// (ブレイクの後の 8 小節のヴァースは、スクリーチを置く最後の小節がドロップの前のギャップ (無音) になることがある)。
/// (2) アンチクライマックスは 1 回目 (最初の連なり) のドロップだけ (旋律・和音が無く、全小節でスクリーチ)、ほかは
/// クライマックス (最後は必ずクライマックス)。型の割合は 300 曲で、ドロップ 1 からクライマックスの曲 0.62〜0.73 (ユーザーの決定 65〜70 %。
/// 16 章)、その曲のドロップ 1 は全小節で supersaw の和音・9 割以上の小節で主旋律。
/// 回答 6 通目 (12 章): (6-1) アンチクライマックスの全小節にパッドが残り、主音と 5 度のドローン (follow: none の 1・5 度) で、
/// カットオフは 1500 Hz 以下。(6-3) ヴァースの後半の 4 小節の区切りの 9 割以上で、スクリーチが 2 小節以上で鳴る (2 小節ごと /
/// 3・4 小節目。最後の小節がギャップになる区切りは 1 小節)。(6-4) ビルドにベースが無く、曲数の 9 割以上のイントロ・アウトロで
/// ベースが鳴る (雛形にイントロの行は無いので、ほぼアウトロ)。
/// 回答 7 通目 (13 章): (7-1) アンチクライマックスのパッドの音は、その時のキー (転調した区間はその調) の主音か 5 度だけ。
/// (7-2) 16 小節以上のビルドのある曲の 3〜7 割 (300 曲) で、そのビルドの最後の 8 小節の中にサブの持続音 (主音) があり、ビルドの最後の小節まで
/// 続き、ドロップ前のギャップの頭で止まる (ベースのトラックは (6-4) でビルドに無いまま)。
/// `--nocapture` で数を出す
#[test]
fn euphoric_spec() {
    let n = 30;
    let mut t = Spec::default();
    for seed in 1..=n {
        let c = spec_count(&generate(Genre::Euphoric, seed, &Options::default()));
        t.drop_bass += c.drop_bass;
        t.verses += c.verses;
        t.bass_verses += c.bass_verses;
        t.scr_verses += c.scr_verses;
        t.scr_first += c.scr_first;
        t.mids += c.mids;
        t.scr_mids += c.scr_mids;
        t.multi += c.multi;
        t.anti_song += c.anti_song;
        t.anti_first += c.anti_first;
        t.anti_bars += c.anti_bars;
        t.anti_scr += c.anti_scr;
        t.anti_mel += c.anti_mel;
        t.anti_harm += c.anti_harm;
        t.scr_notes += c.scr_notes;
        t.scr_on_kick += c.scr_on_kick;
        t.anti_pad += c.anti_pad;
        t.anti_pad_pcs = t.anti_pad_pcs.max(c.anti_pad_pcs);
        t.anti_pad_cut = t.anti_pad_cut.max(c.anti_pad_cut);
        t.anti_pad_notes += c.anti_pad_notes;
        t.anti_pad_off += c.anti_pad_off;
        t.long_build += c.long_build;
        t.sub_song += c.sub_song;
        t.sub_notes += c.sub_notes;
        t.sub_bad += c.sub_bad;
        t.sub_to_end += c.sub_to_end;
        t.scr_blocks += c.scr_blocks;
        t.scr_dense += c.scr_dense;
        t.build_bass += c.build_bass;
        t.edge_bass += c.edge_bass;
    }
    println!(
        "(4) ドロップのベースの音 {}、ベースの鳴るヴァース {}/{}\n\
         (3) 後半にスクリーチのあるヴァース {}/{} (最初のドロップの前 {}/{}、前半にある {})、スクリーチの音 {} のうちキックの拍 {}\n\
         (2) アンチクライマックスのある曲 {}/{n} (ドロップの連なりが 2 つ以上 {})、うち最初の連なりだけ {}、\
         アンチクライマックス {} 小節: スクリーチ {}・旋律 {}・和音 {}",
        t.drop_bass,
        t.bass_verses,
        t.verses,
        t.scr_verses,
        t.verses,
        t.scr_mids,
        t.mids,
        t.scr_first,
        t.scr_notes,
        t.scr_on_kick,
        t.anti_song,
        t.multi,
        t.anti_first,
        t.anti_bars,
        t.anti_scr,
        t.anti_mel,
        t.anti_harm
    );
    println!(
        "(6-1) アンチクライマックスのパッドの小節 {}/{}、度数の種類 最大 {}、カットオフ 最大 {}\n\
         (6-3) ヴァースの後半の 4 小節の区切り {}、うちスクリーチが 2 小節以上 {}\n\
         (6-4) ビルドのベースの音 {}、ベースの鳴るイントロ・アウトロ {}\n\
         (7-1) アンチクライマックスのパッドの音 {}、うち主音・5 度でない音 {}\n\
         (7-2) 16 小節以上のビルドのある曲 {}、うちサブの持続音のある曲 {}、サブの音 {} (最後の 8 小節の外・主音でない・ギャップに掛かる {}、ビルドの最後の小節まで {})",
        t.anti_pad,
        t.anti_bars,
        t.anti_pad_pcs,
        t.anti_pad_cut,
        t.scr_blocks,
        t.scr_dense,
        t.build_bass,
        t.edge_bass,
        t.anti_pad_notes,
        t.anti_pad_off,
        t.long_build,
        t.sub_song,
        t.sub_notes,
        t.sub_bad,
        t.sub_to_end
    );
    let checks = [
        (
            "(4) ドロップの低域",
            t.drop_bass == 0 && t.bass_verses * 10 >= t.verses * 9,
        ),
        // 後半の節目だけに短く (前半には置かない)、キックの拍を避ける
        (
            "(3) ミッドイントロのスクリーチ",
            t.scr_mids == t.mids
                && t.scr_verses * 10 >= t.verses * 8
                && t.scr_first == 0
                && t.scr_on_kick == 0
                && t.scr_notes <= t.verses * 24,
        ),
        // 1 回目 (最初の連なり) だけ、スクリーチとキックだけ (割合は下で 300 曲)
        (
            "(2) アンチクライマックス",
            t.anti_song > 0
                && t.anti_first == t.anti_song
                && t.anti_scr == t.anti_bars
                && t.anti_mel == 0
                && t.anti_harm == 0,
        ),
        // 回答 6 通目の 1: パッド 2 枚は残し、根音と 5 度のドローンに、ローパスで高域を削る (docs/genres/euphoric.md 12 章)
        (
            "(6-1) アンチクライマックスのパッド",
            t.anti_pad == t.anti_bars && t.anti_pad_pcs <= 2 && t.anti_pad_cut <= 1500.0,
        ),
        // 回答 6 通目の 3: 後半は 2 小節ごと / 3・4 小節目に連続 (前半に無いのは (3) で見る)
        (
            "(6-3) ミッドイントロのスクリーチの頻度",
            t.scr_dense * 10 >= t.scr_blocks * 9,
        ),
        // 回答 6 通目の 4: ビルドからリバースベースを抜く (イントロ・ミッドイントロ・アウトロは残す)。構成の雛形 (14 章) に
        // イントロの行は無い (セットアップの後はミッドイントロ) ので、アウトロ (全曲に 1 つ) の 9 割以上
        (
            "(6-4) ビルドのリバースベース",
            t.build_bass == 0 && t.edge_bass * 10 >= n as u32 * 9,
        ),
        // 回答 7 通目の 1: ドローンは和音の根音を追わず、キーの主音 (+5 度) に固定 (docs/genres/euphoric.md 13 章)
        (
            "(7-1) アンチクライマックスのドローンの主音",
            t.anti_pad_notes > 0 && t.anti_pad_off == 0,
        ),
    ];
    // 割合は 300 曲で見る (30 曲では揺れが大きい。長いビルドは雛形でビルド 1 の 2 割だけ)
    let many = 300;
    let mut m = Spec::default();
    for seed in 1..=many {
        let c = spec_count(&generate(Genre::Euphoric, seed, &Options::default()));
        m.anti_song += c.anti_song;
        m.anti_first += c.anti_first;
        m.climax_first += c.climax_first;
        m.c1_bars += c.c1_bars;
        m.c1_lead += c.c1_lead;
        m.c1_harm += c.c1_harm;
        m.long_build += c.long_build;
        m.sub_song += c.sub_song;
        m.sub_notes += c.sub_notes;
        m.sub_bad += c.sub_bad;
        m.sub_to_end += c.sub_to_end;
    }
    println!(
        "(2) アンチクライマックスのある曲 {}/{many} (うち最初の連なりだけ {})、最初の連なりがクライマックスの曲 {}/{many}、\
         その連なりの小節 {}: 主旋律 {}・和音 {}\n\
         (7-2) 16 小節以上のビルドのある曲 {}、うちサブの持続音のある曲 {}、サブの音 {} (最後の 8 小節の外・主音でない・ギャップに掛かる {}、ビルドの最後の小節まで {}) ({many} 曲)",
        m.anti_song,
        m.anti_first,
        m.climax_first,
        m.c1_bars,
        m.c1_lead,
        m.c1_harm,
        m.long_build,
        m.sub_song,
        m.sub_notes,
        m.sub_bad,
        m.sub_to_end
    );
    let late = [
        // 構成の雛形 (docs/genres/euphoric.md 16 章。ユーザーの決定 2026-12-19): ドロップ 1 からクライマックスの型 65〜70 %
        // (300 曲で 0.62〜0.73)、残りは「アンチクライマックス → クライマックス」(最初の連なりだけ)。クライマックスから始まる曲の
        // ドロップ 1 は全小節で supersaw の和音、9 割以上の小節で主旋律
        (
            "(2) 型の割合",
            m.climax_first + m.anti_song == many as u32
                && m.anti_first == m.anti_song
                && (62..=73).contains(&(m.climax_first * 100 / many as u32)),
        ),
        (
            "(2) クライマックスから始まる型のドロップ 1",
            m.c1_bars > 0 && m.c1_harm == m.c1_bars && m.c1_lead * 10 >= m.c1_bars * 9,
        ),
        // 回答 7 通目の 2: 長いビルドの曲の半分ほどで、最後の 4〜8 小節に薄いサブの持続音 (主音)。リバースベースは (6-4) で無いまま
        (
            "(7-2) ビルドのサブの持続音",
            m.sub_song * 10 >= m.long_build * 3
                && m.sub_song * 10 <= m.long_build * 7
                && m.sub_notes > 0
                && m.sub_bad == 0
                && m.sub_to_end == m.sub_notes,
        ),
    ];
    let bad: Vec<&str> = checks
        .iter()
        .chain(&late)
        .filter(|c| !c.1)
        .map(|c| c.0)
        .collect();
    assert!(bad.is_empty(), "{bad:?}: {t:?}");
}

/// euphoric の主旋律の芯の候補 (`lead_layers` の `cores`、docs/genres/euphoric.md 15 章): 主旋律のチェーン (サイドチェイン・残響を除く) で
/// 同じフレーズを鳴らし、音量 (`Core::vol`) の RMS がスーパーソーの芯 (音量 0.2) と ±1.5 dB
#[test]
fn euphoric_lead_families() {
    use super::rawstyle::{level_matched, solo};
    let t = Genre::Euphoric.def().sound.lead_layers.unwrap();
    let s = generate(Genre::Euphoric, 1, &Options::default());
    let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
    let mut chain = lead.fx.clone();
    chain.retain(|f| {
        f.source().is_none_or(|x| x.is_empty()) && !matches!(f.name(), "reverb" | "delay")
    });
    let saw = crate::compose::internals::sound::synth(Some(crate::synth::Preset::Supersaw), |s| {
        crate::compose::internals::sound::adsr(s, 0.004, 0.4, 0.8, 0.25);
        (s.unison, s.detune) = (11, 0.32);
        crate::compose::genre::euphoric::uneven(s);
        s.filter.cutoff = 6500.0;
    });
    let mut xs = vec![(
        "Supersaw".to_string(),
        solo(saw, 0.2, chain.clone(), LEAD_PHRASE, 1),
    )];
    for c in t.cores {
        let inst = (c.inst)();
        xs.push((
            crate::compose::internals::sound::lead_layers::sig(&inst),
            solo(inst, c.vol, chain.clone(), LEAD_PHRASE, 1),
        ));
    }
    level_matched("euphoric のリード", &xs);
}
