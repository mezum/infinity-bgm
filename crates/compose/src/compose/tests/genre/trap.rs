//! trap 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use crate::compose::*;
use crate::score::SectionKind as K;
use crate::score::{Score, Token};

pub(super) const LIMITS: Limits = Limits {
    // 短調・フリギア・ドリアで 9.5 割 (暗いジャンルの例外。peaktime・rawstyle と同じ。docs/new_genres.md N3.13)
    minor_max: 1.0,
    ..Limits::DEFAULT
};

/// `bar` を含むセクション
fn sec_of(s: &Score, bar: u32) -> Option<&crate::score::Section> {
    s.sections
        .iter()
        .find(|x| (x.at..x.at + x.bars).contains(&bar))
}

/// トラックの 1 小節ごとの clip (小節, clip)
fn bars_of(s: &Score, track: &str) -> Vec<(u32, String)> {
    let t = s.tracks.iter().find(|t| t.name == track).unwrap();
    t.clips
        .iter()
        .filter(|c| c.param.is_none())
        .flat_map(|c| (c.at.bar..c.at.bar + c.loops).map(move |b| (b, c.clip.clone())))
        .collect()
}

/// ハーフタイムの区間 (ドロップ・ヴァース・ブレイク) か
fn half(k: K) -> bool {
    matches!(k, K::Drop | K::Verse | K::Break)
}

/// トラップの形 (20 曲、docs/genres/trap.md): 140〜150 BPM、2:00〜5:00、ドロップとヴァースはハーフタイム
/// (4 つ打ちのキック `four` が無い)、ビルドは 4 つ打ちのまま、セットアップ・イントロ・アウトロにキックは無い (issue #7・#9)。ドロップのベースは 808 の型で、
/// ハットのロールがある。同じ seed で同じ譜面
#[test]
fn trap_shape() {
    let g = Genre::Trap;
    let mut bad = vec![];
    for seed in 1..=20 {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(140.0..=150.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        for (bar, clip) in bars_of(&s, "kick") {
            let Some(x) = sec_of(&s, bar) else { continue };
            let four = x.kind == K::Build;
            if matches!(x.kind, K::Setup | K::Intro | K::Outro) {
                bad.push(format!("{seed}: {} の {bar} 小節にキック {clip}", x.name));
            }
            // ドロップの後半はダブルタイム (4 つ打ち) にしてよい (ユーザーの仕様 11 章の 4。`trap_spec`)
            let late = x.kind == K::Drop && bar >= x.at + x.bars / 2;
            if matches!(x.kind, K::Drop | K::Verse) && clip == "four" && !late {
                bad.push(format!("{seed}: {} の {bar} 小節が 4 つ打ち", x.name));
            }
            if four && clip != "four" && !clip.starts_with("acc_") && !clip.contains("four") {
                bad.push(format!("{seed}: {} の {bar} 小節が {clip}", x.name));
            }
        }
        let bass = bars_of(&s, "bass");
        // セットアップの直後のセクションは組んだ型のまま (セットアップのベースの予告を保つ)
        for d in s.sections.iter().skip(1).filter(|x| x.kind == K::Drop) {
            if !bass
                .iter()
                .any(|(b, c)| (d.at..d.at + d.bars).contains(b) && c.starts_with("tr808_"))
            {
                bad.push(format!("{seed}: ドロップ {} に 808 が無い", d.at));
            }
        }
        if !bars_of(&s, "hat").iter().any(|(_, c)| c.contains("roll_")) {
            bad.push(format!("{seed}: ハットのロールが無い"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 決め手の値 (1 曲): [短調系か, ドロップで和音が鳴っている拍の割合, ドロップの 808 の 1 音の長さ (拍),
/// ドロップの 808 のスライド (違う高さへのタイ) の音の割合 (同じ高さへのタイは 1 音), ハーフタイムの区間でロールのある小節の割合]
fn character(s: &Score) -> [f64; 5] {
    let minor = (s.key[0].scale.semis(2) == 3) as u32 as f64;
    let drops: Vec<(u32, u32)> = s
        .sections
        .iter()
        .filter(|x| x.kind == K::Drop)
        .map(|x| (x.at, x.at + x.bars))
        .collect();
    let in_drop = |bar: u32| drops.iter().any(|&(a, e)| (a..e).contains(&bar));
    // 和音の鳴っている拍 (16 分ごとに見る)
    let ev = crate::compose::stats::expand(s, "chords");
    let (mut beats, mut on) = (0.0, 0.0);
    for &(a, e) in &drops {
        let (a, e) = ((a - 1) as f64 * 4.0, (e - 1) as f64 * 4.0);
        beats += e - a;
        let mut t = a;
        while t < e {
            if ev.iter().any(|x| x.beat <= t + 1e-6 && t < x.beat + x.dur) {
                on += 0.25;
            }
            t += 0.25;
        }
    }
    // 808: ドロップの音の長さとスライド (clip のトークンで数える。同じ高さへのタイは 1 音)
    let (mut n, mut len, mut slide) = (0.0, 0.0, 0.0);
    for x in notes_of(s, "bass")
        .into_iter()
        .filter(|x| in_drop((x.beat / 4.0) as u32 + 1))
    {
        n += 1.0;
        len += x.dur;
        slide += x.slide as u32 as f64;
    }
    // ハットのロール: ハーフタイムの区間の小節のうちロールの小節
    let hats = bars_of(s, "hat");
    let (mut hb, mut rb) = (0.0, 0.0);
    for (bar, clip) in &hats {
        if sec_of(s, *bar).is_some_and(|x| half(x.kind)) {
            hb += 1.0;
            rb += clip.contains("roll_") as u32 as f64;
        }
    }
    [
        minor,
        on / f64::max(beats, 1.0),
        len / f64::max(n, 1.0),
        slide / f64::max(n, 1.0),
        rb / f64::max(hb, 1.0),
    ]
}

/// ドロップで和音が鳴っている拍・主旋律が鳴っている 16 分の割合の、1 曲ごとの上限 (seed 1〜30 の最大は 0.370・0.426)。
/// 前は future-bass との比で見ていた (future-bass が音を 16 分で切るようになり、比べられない。docs/genres/future-bass.md 28 章)
const MAX_STAB: f64 = 0.4;
const MAX_LEAD: f64 = 0.45;

/// 決め手が計測に出ている (30 曲、同じ seed の future-bass・melodicdubstep と比べる。`--nocapture` で値を出す):
/// 短調系の曲が 8 割以上で両方より多い、ドロップで和音が鳴っている拍が 1 曲ごとに [`MAX_STAB`] 以下 (和音が薄い)、
/// 808 の 1 音が 1.2 拍以上でスライドの音が 5 % 以上 (相手は 0。スライドは句末だけなので少ない。`trap_source`)、ロールの小節が future-bass の 1.3 倍以上
#[test]
fn trap_character() {
    let n = 30;
    let gs = [Genre::Trap, Genre::FutureBass, Genre::MelodicDubstep];
    let mut v = [[0.0; 5]; 3];
    // 和音の鳴る拍の割合の、trap の 1 曲ごとの最大
    let mut most = 0f64;
    for (i, g) in gs.into_iter().enumerate() {
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            let c = character(&s);
            if i == 0 {
                most = most.max(c[1]);
            }
            for (a, b) in v[i].iter_mut().zip(c) {
                *a += b / n as f64;
            }
        }
    }
    let [t, f, d] = v;
    println!(
        "短調系 {:.2} / {:.2} / {:.2}、ドロップで和音の鳴る拍 {:.2} / {:.2} / {:.2}、ベースの 1 音 {:.2} / {:.2} / {:.2} 拍、\
         スライド {:.2} / {:.2} / {:.2}、ロールの小節 {:.2} / {:.2} / {:.2} (trap / future-bass / melodicdubstep)",
        t[0], f[0], d[0], t[1], f[1], d[1], t[2], f[2], d[2], t[3], f[3], d[3], t[4], f[4], d[4]
    );
    let mut bad = vec![];
    if t[0] < 0.8 || t[0] <= f[0] || t[0] <= d[0] {
        bad.push(format!("短調系 {:.2}", t[0]));
    }
    println!("和音の鳴る拍 (trap の 1 曲の最大) {most:.3}");
    if most > MAX_STAB {
        bad.push(format!("和音の鳴る拍 {most:.3}"));
    }
    if t[2] < 1.2 {
        bad.push(format!("808 の 1 音 {:.2} 拍", t[2]));
    }
    if t[3] < 0.05 || t[3] <= f[3] || t[3] <= d[3] {
        bad.push(format!("スライド {:.2}", t[3]));
    }
    if t[4] < f[4] * 1.3 {
        bad.push(format!("ロール {:.2} (future-bass {:.2})", t[4], f[4]));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// clip のトークンから並べた 1 音
struct N {
    beat: f64,
    dur: f64,
    /// 度数 (deg + 7×oct。和音は一番上の音)
    deg: i32,
    /// 違う高さへのタイで次の音へ滑る
    slide: bool,
    /// 発音する (前の音から滑ってきた音でない)
    attack: bool,
}

/// 1 トラックの音を clip のトークンから並べる。同じ高さへのタイは 1 音にまとめる。拍子は 4/4 (このジャンルは 4/4 だけ)
fn notes_of(s: &Score, track: &str) -> Vec<N> {
    use crate::score::Pitch;
    let Some(t) = s.tracks.iter().find(|t| t.name == track) else {
        return vec![];
    };
    let deg = |p: &Pitch| match p {
        Pitch::Degree { deg, oct, .. } => deg + 7 * oct,
        Pitch::Hit => 0,
    };
    let mut v: Vec<N> = vec![];
    for c in t.clips.iter().filter(|c| c.param.is_none()) {
        let clip = &s.clips[&c.clip];
        let Some(seq) = &clip.notes else { continue };
        let at = (c.at.bar - 1) as f64 * 4.0 + c.at.beat - 1.0 - clip.pickup;
        for k in 0..c.loops {
            let mut b = at + k as f64 * clip.body_len();
            // 直前の音がタイで続いているか
            let mut tied = false;
            for tok in &seq.0 {
                match tok {
                    Token::Note {
                        pitches, dur, tie, ..
                    } => {
                        let d = pitches.iter().map(deg).max().unwrap_or(0);
                        match v.last_mut() {
                            Some(l) if tied && l.deg == d => l.dur += dur,
                            Some(l) if tied => {
                                l.slide = true;
                                v.push(N {
                                    beat: b,
                                    dur: *dur,
                                    deg: d,
                                    slide: false,
                                    attack: false,
                                });
                            }
                            _ => v.push(N {
                                beat: b,
                                dur: *dur,
                                deg: d,
                                slide: false,
                                attack: true,
                            }),
                        }
                        tied = *tie;
                        b += dur;
                    }
                    Token::Rest { dur } => {
                        tied = false;
                        b += dur;
                    }
                    Token::Bar => {}
                }
            }
        }
    }
    v.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    v
}

/// 本場の作り方 (docs/genres/trap.md 10 章) で数える値 (数えた曲の合計)
#[derive(Default, Debug)]
struct Src {
    drop_bars: f64,
    /// ドロップの主旋律 (lead) の発音・鳴っている 16 分・音の長さの合計・半拍以下の音
    lead_on: f64,
    lead_sixteenths: f64,
    lead_len: f64,
    lead_short: f64,
    /// ドロップの主旋律で 1 小節以上の休み (リードの鳴らない小節)
    lead_silent_bars: f64,
    /// ドロップの和音 (スタブ) の発音・そのうち主旋律が鳴っていない所 (答え)・2 小節の掛け合いの 1 小節目 (呼びかけ) の発音
    stab_on: f64,
    stab_answer: f64,
    stab_call: f64,
    /// 2 小節の掛け合いの 2 小節目 (答え) の 2 拍目以降で主旋律が鳴っている 16 分
    lead_answer: f64,
    /// ドロップの 4 小節の句・そのうち 4 小節の掛け合い (3・4 小節目にリードの音の頭が無く、3 小節目でスタブが答える。回答 2 通目)
    phrases: f64,
    call4: f64,
    /// ドロップの 808: 発音 (スライドの行き先を除く)・長さ (同じ高さへのタイは 1 音)・スライド・句末 (4 小節目) のスライド・
    /// オクターブ / 5 度のスライド・キックと同じ拍の発音
    b_on: f64,
    b_len: f64,
    b_slide: f64,
    b_slide_end: f64,
    b_slide_oct5: f64,
    /// 下向きのスライド
    b_slide_down: f64,
    b_on_kick: f64,
    kicks: f64,
    kicks_with_bass: f64,
    /// ハーフタイムの区間の小節・ロールの小節・32 分を含むロール・3 連を含むロール
    half_bars: f64,
    roll_bars: f64,
    /// ドロップのハーフタイムの小節・そのうちクラップが 3 拍目 (`on3`)
    clap_bars: f64,
    clap3: f64,
    /// ドロップ・ドロップの直前の無音の数
    drops: f64,
    gaps: f64,
    songs: f64,
    minor: f64,
}

fn source(s: &Score, v: &mut Src) {
    use crate::compose::stats;
    v.songs += 1.0;
    v.minor += (s.key[0].scale.semis(2) == 3) as u32 as f64;
    let drops: Vec<(f64, f64, u32)> = s
        .sections
        .iter()
        .filter(|x| x.kind == K::Drop)
        .map(|x| {
            (
                (x.at - 1) as f64 * 4.0,
                (x.at + x.bars - 1) as f64 * 4.0,
                x.at,
            )
        })
        .collect();
    let in_drop = |b: f64| drops.iter().find(|d| d.0 <= b + 1e-9 && b < d.1 - 1e-9);
    for d in &drops {
        v.drop_bars += (d.1 - d.0) / 4.0;
        v.drops += 1.0;
        // 直前のセクションに全体の無音 (名前の `gap N beats`)
        if s.sections
            .iter()
            .any(|x| x.at + x.bars == d.2 && x.name.contains("gap"))
        {
            v.gaps += 1.0;
        }
    }
    // 主旋律
    let lead = stats::expand(s, "lead");
    for e in lead.iter().filter(|e| in_drop(e.beat).is_some()) {
        v.lead_on += 1.0;
        v.lead_len += e.dur;
        v.lead_short += (e.dur <= 0.5 + 1e-9) as u32 as f64;
    }
    for d in &drops {
        let mut t = d.0;
        while t < d.1 {
            if lead
                .iter()
                .any(|e| e.beat <= t + 1e-6 && t < e.beat + e.dur - 1e-6)
            {
                v.lead_sixteenths += 1.0;
            }
            t += 0.25;
        }
        let mut t = d.0 + 4.0;
        while t < d.1 {
            if (t - d.0) % 8.0 >= 5.0 - 1e-9
                && lead
                    .iter()
                    .any(|e| e.beat <= t + 1e-6 && t < e.beat + e.dur - 1e-6)
            {
                v.lead_answer += 1.0;
            }
            t += 0.25;
        }
        let mut b = d.0;
        while b < d.1 {
            if !lead
                .iter()
                .any(|e| e.beat < b + 4.0 - 1e-6 && b < e.beat + e.dur - 1e-6)
            {
                v.lead_silent_bars += 1.0;
            }
            b += 4.0;
        }
    }
    let chords = stats::expand(s, "chords");
    let mut last = f64::NEG_INFINITY;
    for e in chords.iter().filter(|e| in_drop(e.beat).is_some()) {
        // 和音は構成音ごとに展開されるので、同じ拍は 1 打と数える
        if (e.beat - last).abs() < 1e-6 {
            continue;
        }
        last = e.beat;
        v.stab_on += 1.0;
        let d = in_drop(e.beat).unwrap();
        // 呼びかけの小節 (2 小節の 1 小節目) のうち、リードが鳴っている小節 (4 小節の掛け合いの答えの 1 小節目はリードが休む)
        let bar = (e.beat / 4.0).floor() * 4.0;
        v.stab_call += ((e.beat - d.0) % 8.0 < 4.0 - 1e-9
            && lead
                .iter()
                .any(|l| l.beat < bar + 4.0 - 1e-6 && bar < l.beat + l.dur - 1e-6))
            as u32 as f64;
        v.stab_answer += !lead
            .iter()
            .any(|l| l.beat <= e.beat + 1e-6 && e.beat < l.beat + l.dur - 1e-6)
            as u32 as f64;
    }
    for d in &drops {
        let mut ph = d.0;
        while ph + 16.0 <= d.1 + 1e-9 {
            v.phrases += 1.0;
            // 次の句への弱起 (最後の 1 拍) は数えない
            let quiet = !lead.iter().any(|l| (ph + 8.0..ph + 15.0).contains(&l.beat));
            let answer = chords
                .iter()
                .any(|c| (ph + 8.0..ph + 12.0).contains(&c.beat));
            v.call4 += (quiet && answer) as u32 as f64;
            ph += 16.0;
        }
    }
    // 808 とキック
    // ダブルタイムの小節 (キックが 4 つ打ち。ユーザーの仕様 11 章の 4) は 808 とキックの照合から外す
    let four: Vec<u32> = bars_of(s, "kick")
        .into_iter()
        .filter(|(_, c)| c == "four")
        .map(|(b, _)| b)
        .collect();
    let kicks: Vec<f64> = stats::kick_beats(s)
        .into_iter()
        .filter(|&b| in_drop(b).is_some() && !four.contains(&((b / 4.0) as u32 + 1)))
        .collect();
    let bass = notes_of(s, "bass");
    let mut bass_on = vec![];
    for (i, x) in bass.iter().enumerate() {
        let Some(d) = in_drop(x.beat) else { continue };
        if x.attack && !four.contains(&((x.beat / 4.0) as u32 + 1)) {
            v.b_on += 1.0;
            bass_on.push(x.beat);
            v.b_on_kick += kicks.iter().any(|k| (k - x.beat).abs() < 1e-6) as u32 as f64;
        }
        v.b_len += x.dur;
        if x.slide {
            v.b_slide += 1.0;
            let end = x.beat + x.dur;
            v.b_slide_end += ((((end - 1e-6 - d.0) / 4.0).floor() as u32) % 4 == 3) as u32 as f64;
            let iv = bass.get(i + 1).map_or(0, |y| y.deg - x.deg);
            v.b_slide_oct5 += [7, 4, -3].contains(&iv) as u32 as f64;
            v.b_slide_down += (iv < 0) as u32 as f64;
        }
    }
    v.kicks += kicks.len() as f64;
    v.kicks_with_bass += kicks
        .iter()
        .filter(|k| bass_on.iter().any(|b| (b - *k).abs() < 1e-6))
        .count() as f64;
    // ハット・クラップ
    for (bar, clip) in bars_of(s, "hat") {
        if sec_of(s, bar).is_some_and(|x| half(x.kind)) {
            v.half_bars += 1.0;
            v.roll_bars += clip.contains("roll_") as u32 as f64;
        }
    }
    // クラップ: ハーフタイムの小節 (ダブルタイムの小節を除く) のうち 3 拍目
    for (bar, clip) in bars_of(s, "clap") {
        if in_drop((bar - 1) as f64 * 4.0).is_some() && !four.contains(&bar) {
            v.clap_bars += 1.0;
            v.clap3 += (clip == "on3") as u32 as f64;
        }
    }
}

/// 本場の作り方との照合 (30 曲、同じ指標で future-bass も。`--nocapture` で値を出す。docs/genres/trap.md 10 章)
#[test]
fn trap_source() {
    let n = 30;
    let mut out = vec![];
    // 主旋律の鳴る 16 分の割合の、trap の 1 曲ごとの最大
    let mut most = 0f64;
    for g in [Genre::Trap, Genre::FutureBass] {
        let mut v = Src::default();
        for seed in 1..=n {
            let (bars, on) = (v.drop_bars, v.lead_sixteenths);
            source(&generate(g, seed, &Options::default()), &mut v);
            if g == Genre::Trap {
                most = most.max((v.lead_sixteenths - on) / ((v.drop_bars - bars).max(1.0) * 16.0));
            }
        }
        let db = v.drop_bars.max(1.0);
        println!(
            "{g:?}: ドロップ {:.0} 小節。主旋律 発音/小節 {:.2}・鳴る 16 分 {:.2}・1 音 {:.2} 拍・半拍以下 {:.2}・鳴らない小節 {:.2}・スタブが休みに答える {:.2}・スタブが呼びかけの小節 {:.2}・答えの小節の 2 拍目以降の主旋律 {:.2}\n  \
             808 発音/小節 {:.2}・1 音 {:.2} 拍・スライド/4 小節 {:.2}・句末のスライド {:.2}・オクターブ/5 度 {:.2}・下向き {:.2}・キックと同じ拍 {:.2}・\
             キックに 808 {:.2}\n  ロールの小節 {:.2}・ドロップのクラップ 3 拍目 {:.2}・直前の無音 {:.2}・短調系 {:.2}・4 小節の掛け合いの句 {:.2}",
            v.drop_bars,
            v.lead_on / db,
            v.lead_sixteenths / (db * 16.0),
            v.lead_len / v.lead_on.max(1.0),
            v.lead_short / v.lead_on.max(1.0),
            v.lead_silent_bars / db,
            v.stab_answer / v.stab_on.max(1.0),
            v.stab_call / v.stab_on.max(1.0),
            v.lead_answer / (db / 2.0 * 12.0),
            v.b_on / db,
            v.b_len / v.b_on.max(1.0),
            v.b_slide / db * 4.0,
            v.b_slide_end / v.b_slide.max(1.0),
            v.b_slide_oct5 / v.b_slide.max(1.0),
            v.b_slide_down / v.b_slide.max(1.0),
            v.b_on_kick / v.b_on.max(1.0),
            v.kicks_with_bass / v.kicks.max(1.0),
            v.roll_bars / v.half_bars.max(1.0),
            v.clap3 / v.clap_bars.max(1.0),
            v.gaps / v.drops.max(1.0),
            v.minor / v.songs,
            v.call4 / v.phrases.max(1.0),
        );
        out.push(v);
    }
    let r = |v: &Src| {
        let db = v.drop_bars.max(1.0);
        [
            v.lead_on / db,
            v.lead_sixteenths / (db * 16.0),
            v.stab_answer / v.stab_on.max(1.0),
            v.b_on_kick / v.b_on.max(1.0),
            v.kicks_with_bass / v.kicks.max(1.0),
            v.b_slide / db * 4.0,
            v.b_slide_end / v.b_slide.max(1.0),
            v.b_slide_oct5 / v.b_slide.max(1.0),
            v.clap3 / v.clap_bars.max(1.0),
            v.gaps / v.drops.max(1.0),
            v.b_slide_down / v.b_slide.max(1.0),
            v.stab_call / v.stab_on.max(1.0),
            v.lead_answer / (db / 2.0 * 12.0),
            v.call4 / v.phrases.max(1.0),
        ]
    };
    let (t, f) = (r(&out[0]), r(&out[1]));
    let mut bad = vec![];
    let mut check = |ok: bool, what: &str, i: usize| {
        if !ok {
            bad.push(format!(
                "{what}: trap {:.2} / future-bass {:.2}",
                t[i], f[i]
            ));
        }
    };
    // 主旋律は音数が少なく休符が多い (呼びかけ)、スタブがその休みに答える
    check(
        t[0] <= 4.0 && t[0] < f[0] * 0.8,
        "ドロップの主旋律の発音 / 小節",
        0,
    );
    println!("主旋律の鳴る 16 分 (trap の 1 曲の最大) {most:.3}");
    check(most <= MAX_LEAD, "主旋律の鳴る 16 分 (1 曲の最大)", 1);
    check(
        t[2] >= 0.8 && t[2] > f[2] + 0.5,
        "スタブが主旋律の休みに答える",
        2,
    );
    // 掛け合いは 2 小節単位 (ユーザーの仕様 11 章の 2): 1 小節目はリードだけ (スタブは休む)、2 小節目は 2 拍目からスタブだけ
    check(t[11] <= 0.05, "スタブが呼びかけの小節で鳴る", 11);
    check(t[12] <= 0.1, "答えの小節の 2 拍目以降の主旋律", 12);
    // 4 小節単位 (呼びかけ 2 小節 → 答え 2 小節) を 2〜3 割混ぜる (ユーザーの回答 2 通目。docs/genres/trap.md 13 章)
    check((0.15..=0.4).contains(&t[13]), "4 小節の掛け合いの句", 13);
    // 808 はキックと同じ拍で鳴り (キックとベースが 1 つ)。スライドは句末 (4 小節目) が主で、句の途中にも混ぜる。
    // 行き先はオクターブ・5 度の上と、下の 5 度 (下向き。ユーザーの仕様 11 章の 1)
    check(
        t[3] >= 0.9 && t[3] > f[3] + 0.3,
        "808 の発音のうちキックと同じ拍",
        3,
    );
    check(t[4] >= 0.85, "キックのうち 808 も鳴る拍", 4);
    check(
        (1.0..=1.6).contains(&t[5]) && t[5] > f[5],
        "808 のスライド / 4 小節",
        5,
    );
    check((0.65..=0.9).contains(&t[6]), "808 のスライドのうち句末", 6);
    check(t[7] >= 0.95, "808 のスライドのうちオクターブ・5 度", 7);
    check(
        (0.2..=0.5).contains(&t[10]),
        "808 のスライドのうち下向き",
        10,
    );
    // クラップ (スネア) は 3 拍目、ドロップの前はほぼ毎回の全体の無音
    check(t[8] >= 0.95, "ドロップのクラップが 3 拍目", 8);
    check(t[9] >= 0.6, "ドロップ直前の全体の無音", 9);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーザーの仕様 (docs/genres/trap.md 11 章) の 3・4: 2 回目以降のドロップは 1 回目から変える (808 のオクターブの跳ね・
/// ハットのロールを細かく)、ドロップの後半 (最後の 4 / 8 小節) を確率でダブルタイム (4 つ打ち・2 拍目と 4 拍目のクラップ)。
/// 30 曲。`--nocapture` で値を出す
#[test]
fn trap_spec() {
    let (mut drops, mut later, mut dt_first, mut dt_later, mut dt_early, mut dt_clap) =
        (0.0_f64, 0.0_f64, 0.0, 0.0, 0, 0);
    let (mut roll_first, mut roll_later, mut bounce_first, mut bounce_later) =
        (vec![], vec![], 0, 0);
    let mut dt_bars = 0.0;
    let mut bright_bad = vec![];
    for seed in 1..=30 {
        let s = generate(Genre::Trap, seed, &Options::default());
        let (kick, clap, hat, bass) = (
            bars_of(&s, "kick"),
            bars_of(&s, "clap"),
            bars_of(&s, "hat"),
            bars_of(&s, "bass"),
        );
        let ds: Vec<_> = s.sections.iter().filter(|x| x.kind == K::Drop).collect();
        // リードのカットオフを開いたドロップ (頭に元の値の 1.3 倍以上を置く。回答 2 通目: 2 回目以降は音色を明るく)
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        let crate::score::Instrument::Synth(sp) = &lead.inst else {
            panic!("seed {seed}: リードがシンセでない")
        };
        let bright = |bar: u32| {
            lead.clips.iter().any(|c| {
                c.param.as_deref() == Some("filter.cutoff")
                    && c.at.bar == bar
                    && c.clip.split('_').nth(1).and_then(|v| v.parse::<f32>().ok())
                        >= Some(sp.filter.cutoff * 1.3)
            })
        };
        for (i, d) in ds.iter().enumerate() {
            if bright(d.at) != (i > 0) {
                bright_bad.push(format!("{seed}: {} 小節のドロップ ({} 回目)", d.at, i + 1));
            }
            let inside = |b: &u32| (d.at..d.at + d.bars).contains(b);
            let four: Vec<u32> = kick
                .iter()
                .filter(|(b, c)| inside(b) && c == "four")
                .map(|x| x.0)
                .collect();
            dt_bars += four.len() as f64;
            dt_early += four.iter().filter(|&&b| b < d.at + d.bars / 2).count();
            dt_clap += four
                .iter()
                .filter(|b| !clap.iter().any(|(x, c)| x == *b && c == "backbeat"))
                .count();
            let rolls = hat
                .iter()
                .filter(|(b, c)| inside(b) && !four.contains(b) && c.contains("roll_"))
                .count() as f64
                / hat
                    .iter()
                    .filter(|(b, _)| inside(b) && !four.contains(b))
                    .count()
                    .max(1) as f64;
            let bounce = bass.iter().any(|(b, c)| inside(b) && c.ends_with("_b"));
            drops += 1.0;
            if i == 0 {
                dt_first += !four.is_empty() as u32 as f64;
                roll_first.push(rolls);
                bounce_first += bounce as usize;
            } else {
                later += 1.0;
                dt_later += !four.is_empty() as u32 as f64;
                roll_later.push(rolls);
                bounce_later += bounce as usize;
            }
        }
    }
    let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let (first, rest) = (drops - later, later.max(1.0));
    println!(
        "ドロップ {drops} (2 回目以降 {later})。ダブルタイム: 最初 {:.2}・2 回目以降 {:.2}・小節 {dt_bars}・前半 {dt_early}・\
         クラップが 2/4 拍目でない {dt_clap}。ロールの小節: 最初 {:.2}・2 回目以降 {:.2}。808 の跳ね: 最初 {bounce_first}・2 回目以降 {bounce_later}",
        dt_first / first,
        dt_later / rest,
        avg(&roll_first),
        avg(&roll_later),
    );
    let mut bad = vec![];
    if !(0.05..=0.4).contains(&(dt_first / first)) || !(0.4..=0.8).contains(&(dt_later / rest)) {
        bad.push("ダブルタイムの割合".to_string());
    }
    if dt_early > 0 || dt_clap > 0 {
        bad.push(format!(
            "ダブルタイムが前半 {dt_early}・クラップが違う {dt_clap}"
        ));
    }
    if avg(&roll_later) < avg(&roll_first) + 0.1 {
        bad.push("2 回目以降のドロップのロールが増えていない".to_string());
    }
    if bounce_first > 0 || (bounce_later as f64) < later {
        bad.push(format!(
            "808 の跳ね: 最初 {bounce_first}・2 回目以降 {bounce_later}"
        ));
    }
    if !bright_bad.is_empty() {
        bad.push(format!(
            "リードのカットオフ (2 回目以降だけ開く): {}",
            bright_bad.join(", ")
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーザーの仕様 (docs/genres/trap.md 11 章) の 5: リードはモノで、句の終わり (4 小節の 3・4 小節目) だけグライドを入れる
/// (毎音にはかけない)。続けて弾く違う高さの音の組のうち、グライドの時間が 0 より大きい小節のものを「滑る音」と数える。30 曲
#[test]
fn trap_glide() {
    use crate::compose::stats;
    use crate::score::Instrument;
    let (mut bars, mut notes, mut glides, mut glides_out) = (0.0, 0.0, 0.0, 0.0);
    for seed in 1..=30 {
        let s = generate(Genre::Trap, seed, &Options::default());
        let t = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        let Instrument::Synth(sp) = &t.inst else {
            panic!("リードがシンセでない")
        };
        assert_eq!(sp.voices, 1, "{seed}: リードがモノでない");
        // 小節ごとのグライドの有無: 4 小節の `trap_glide` (3 小節目から 0 より大きく、次の配置まで続く) と、0 に戻す `hold_0`
        let mut holds: Vec<(u32, bool)> = t
            .clips
            .iter()
            .filter(|c| c.param.as_deref() == Some("glide"))
            .flat_map(|c| {
                let on = c.clip == "trap_glide";
                let a = c.at.bar;
                if on {
                    vec![(a, false), (a + 2, true)]
                } else {
                    vec![(a, false)]
                }
            })
            .collect();
        holds.sort_by_key(|h| h.0);
        let glide = |bar: u32| holds.iter().rfind(|h| h.0 <= bar).is_some_and(|h| h.1);
        let ds: Vec<(f64, f64, u32)> = s
            .sections
            .iter()
            .filter(|x| x.kind == K::Drop)
            .map(|x| {
                (
                    (x.at - 1) as f64 * 4.0,
                    (x.at + x.bars - 1) as f64 * 4.0,
                    x.at,
                )
            })
            .collect();
        bars += ds.iter().map(|d| (d.1 - d.0) / 4.0).sum::<f64>();
        let lead = stats::expand(&s, "lead");
        for w in lead.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            let Some(d) = ds.iter().find(|d| d.0 <= b.beat && b.beat < d.1) else {
                continue;
            };
            let bar = (b.beat / 4.0) as u32 + 1;
            if (a.beat + a.dur - b.beat).abs() < 1e-6 && a.midi != b.midi && glide(bar) {
                glides += 1.0;
                glides_out += ((bar - d.2) % 4 < 2) as u32 as f64;
            }
        }
        notes += lead
            .iter()
            .filter(|e| ds.iter().any(|d| d.0 <= e.beat && e.beat < d.1))
            .count() as f64;
    }
    let (per4, share) = (glides / bars * 4.0, glides / notes.max(1.0));
    println!(
        "ドロップ {bars} 小節: グライド / 4 小節 {per4:.2}・主旋律の音のうち {share:.2}・句の前半 {glides_out}"
    );
    assert!(
        (0.4..=2.5).contains(&per4) && share <= 0.3 && glides_out == 0.0,
        "グライド / 4 小節 {per4:.2}・割合 {share:.2}・句の前半 {glides_out}"
    );
}
