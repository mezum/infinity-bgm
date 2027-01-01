//! psytrance 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::song::{lowpass, rms_db};
use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use std::collections::BTreeSet;

pub(super) const LIMITS: Limits = Limits {
    // サイケデリックトランスは短調・フリギアが主 (docs/genres.md「サイケデリックトランス」)。長調は 1.5 割
    minor_max: 0.92,
    // キックのキレ: 新しいキット psy (短いキック): 変種 0〜2 で <60 -10.4〜-7.3、100–2k -6.8〜-5.0、余韻 130〜175 ms
    kick: Some((-7.0, -7.3, 190.0)),
    ..Limits::DEFAULT
};

/// サイケデリックトランスらしい音 (docs/sound_design.md「サイケデリックトランス」): ドロップのキックは 4 つ打ち、クラップは 2・4 拍、
/// オープンハットはキックの間の 8 分裏。ドロップのベースはキックの拍 (16 分の 0・4・8・12) に音が無い (キックとベースが重ならない)。
/// キット `psy` のキックは 8 分以内 (-20 dB まで) で切れる。主のシーケンス (arp) はフィルタのオートメーションがある
#[test]
fn psytrance_sound() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    for &seed in &SEEDS {
        let s = generate(Genre::Psytrance, seed, &Options::default());
        let real = |x: &crate::score::Section| x.kind == K::Drop;
        let (kick, n) = beat_hist_where(&s, "kick", real);
        if [0, 4, 8]
            .iter()
            .any(|b| kick.get(b).is_none_or(|&c| c + 1 < n))
        {
            bad.push(format!("{seed}: ドロップのキック {kick:?} / {n} 小節"));
        }
        // 最後でないドロップの頭の 8 小節はクラップ・オープンハットを抜く (docs/genres/psytrance.md 2 章)。残りの小節で見る
        let last = s.sections.iter().rfind(|x| real(x)).map(|x| x.at);
        let full = |x: &crate::score::Section| real(x) && (Some(x.at) == last || x.bars <= 8);
        let (clap, n) = beat_hist_where(&s, "clap", full);
        if clap.get(&4) != Some(&n) || clap.get(&12) != Some(&n) {
            bad.push(format!("{seed}: ドロップのクラップ {clap:?} / {n} 小節"));
        }
        let (ohat, n) = beat_hist_where(&s, "ohat", full);
        if [2, 6, 10, 14].iter().any(|b| ohat.get(b) != Some(&n)) {
            bad.push(format!(
                "{seed}: ドロップのオープンハット {ohat:?} / {n} 小節"
            ));
        }
        let (bass, _) = beat_hist_where(&s, "bass", real);
        if [0, 4, 8, 12].iter().any(|b| bass.contains_key(b)) {
            bad.push(format!(
                "{seed}: ドロップのベースがキックの拍にある {bass:?}"
            ));
        }
        let arp = s.tracks.iter().find(|t| t.name == "arp").unwrap();
        if !arp
            .clips
            .iter()
            .any(|c| c.param.as_deref() == Some("filter.cutoff"))
        {
            bad.push(format!("{seed}: シーケンスのフィルタが動かない"));
        }
    }
    // キックの長さ: 1 発のピークから -20 dB まで (143 BPM の 8 分 = 210 ms 以内)
    let x = render_one(
        "{type: drum, kind: kick, kit: psy}",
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
    if ms > 210.0 {
        bad.push(format!("キックが長い {ms:.0} ms"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// サイケデリックトランスの形 (20 曲、docs/genres.md「サイケデリックトランス」): 138〜145 BPM、フリギアが 2 割以上、長調は
/// 3 割以下、セットアップ 8 小節と 8 小節単位のセクション、曲の長さ 2:00〜5:00、ブレイクがある曲が 8 割以上。ドロップのベースは
/// サイの型 (KBBB・KBB・8 分裏) で、16 分で転がる型 (KBBB・KBB) が半分以上。ドロップの 16 小節の中のコードの種類は 3 以下
/// (1 和音の持続)。最後のドロップにリード・2 本のシーケンス・パッドが揃う
#[test]
fn psytrance_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let (mut phr, mut major, mut brk, mut roll, mut drops) = (0, 0, 0, 0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::Psytrance, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(138.0..=145.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        phr += (s.key[0].scale.semis(1) == 1) as u64;
        major += (s.key[0].scale.semis(2) == 4) as u64;
        brk += s.sections.iter().any(|x| x.kind == SectionKind::Break) as u64;
        // 4 小節は構成の雛形の 4 小節の行 (ストップ & ビルドの 2 割) だけ (docs/genres/psytrance.md 4 章)
        let four = super::super::common::tpl_four(Genre::Psytrance);
        if s.sections[0].bars != 8
            || s.sections
                .iter()
                .any(|x| x.bars % 8 != 0 && !(four && x.bars == 4))
        {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        for c in s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none())
            .filter(|c| {
                s.sections
                    .iter()
                    .any(|x| x.kind == SectionKind::Drop && x.at == c.at.bar)
            })
        {
            let c = c.clip.trim_end_matches("_f");
            drops += 1;
            roll += matches!(c, "bass_psy" | "bass_psy_prog") as u64;
            if !["bass_psy", "bass_psy_prog", "bass_off"].contains(&c) {
                bad.push(format!("{seed}: ドロップのベース {c}"));
            }
        }
        for x in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
            // 和音の根音 (度数・臨時記号) の種類
            let kinds: BTreeSet<(i32, i32)> = (x.at..x.at + x.bars.min(16))
                .filter_map(|bar| {
                    let cp = s.chords.iter().rfind(|c| c.at <= bar)?;
                    cp.prog.0.get((bar - cp.at) as usize).cloned()
                })
                .flatten()
                .map(|c| (c.degree, c.acc))
                .collect();
            if kinds.len() > 3 {
                bad.push(format!(
                    "{seed}: {} 小節目のドロップのコード {kinds:?}",
                    x.at
                ));
            }
        }
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .unwrap();
        for t in ["lead", "chords", "arp", "pad"] {
            let lo = (last.at - 1) as f64 * 4.0;
            let hi = lo + last.bars as f64 * 4.0;
            if !stats::expand(&s, t)
                .iter()
                .any(|e| (lo..hi).contains(&e.beat))
            {
                bad.push(format!("{seed}: 最後のドロップに {t} が無い"));
            }
        }
    }
    println!(
        "フリギア {phr} / {n}、長調 {major} / {n}、ブレイク {brk} / {n}、転がるベース {roll} / {drops} (ドロップの頭)"
    );
    if phr * 5 < n || major * 10 > n * 3 || brk * 10 < n * 8 || roll * 2 < drops {
        bad.push(format!(
            "フリギア {phr}、長調 {major}、ブレイク {brk}、転がる {roll} / {drops}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// サイケデリックトランスの音色の候補 (既存のプリセットを含む) は、作曲の音量の倍率を掛けると同じフレーズのソロの RMS が
/// 先頭の候補と ±1.5 dB 以内 (曲ごとに音色が替わっても音量が揃う)
#[test]
fn psytrance_presets_level_matched() {
    use crate::compose::genre::psytrance as ps;
    let mut bad = vec![];
    for (p, base, g) in [
        ("dark_pad", "techno_drone", ps::PAD_DARK_GAIN),
        ("dub_air_pad", "techno_drone", ps::PAD_AIR_GAIN),
        ("psy_fm", "psy_acid", ps::SEQ_FM_GAIN),
        ("techno_fm_pluck", "psy_acid", ps::SEQ_FM_PLUCK_GAIN),
        ("dub_bell_keys", "techno_keys", ps::KEYS_BELL_GAIN),
    ] {
        let d = rms_db(&phrase(p, 0)) + 20.0 * (g as f64).log10() - rms_db(&phrase(base, 0));
        println!("{p}: {base} との差 {d:+.2} dB (倍率 {g})");
        if d.abs() > 1.5 {
            bad.push(format!("{p}: {base} との差 {d:+.1} dB"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 照合の追加の指標 (1 曲): ドロップで主のシーケンス (arp) の鳴る小節の割合、ブレイクのうち旋律 (lead・keys) が鳴るものの割合、
/// 最長のブレイクの長さと位置 (曲の中の割合)、ドロップの数
#[derive(Debug, Default, Clone, Copy)]
struct PsySrc {
    seq_bars: f64,
    melodic_breaks: f64,
    long_break: f64,
    break_pos: f64,
    drops: f64,
    /// ドロップの主のシーケンス (arp) の音数 / 小節・音程の種類 (ピッチクラス)・繰り返しの長さ (小節)
    seq_npb: f64,
    seq_pcs: f64,
    seq_loop: f64,
    /// 前半 8 小節にオープンハット・クラップの無いドロップの数と、そのうち 8 小節目にスネアのフィルがあり 9 小節目から
    /// オープンハットとクラップが揃って入るものの数、前半 8 小節の全小節に音量を下げたクローズドハットが鳴るものの数
    bare_drums: f64,
    bare_cue: f64,
    bare_hat: f64,
    /// 山 (すぐ続くドロップの連なり。32 小節の山は 16 + 16) の数
    peaks: f64,
}

fn psy_metrics(s: &crate::score::Score) -> PsySrc {
    use crate::score::SectionKind;
    let bars_of = |name: &str| -> BTreeSet<u32> {
        stats::expand(s, name)
            .iter()
            .map(|v| (v.beat / 4.0).floor() as u32 + 1)
            .collect()
    };
    let arp = bars_of("arp");
    let arp_ev = stats::expand(s, "arp");
    let mel: BTreeSet<u32> = bars_of("lead").union(&bars_of("keys")).copied().collect();
    let mut r = PsySrc::default();
    let (mut db, mut nb) = (0.0, 0.0);
    let (hats, snare) = (["hat", "ohat", "clap"].map(bars_of), bars_of("snare"));
    let mut drop_end = 0;
    for x in &s.sections {
        let range = x.at..x.at + x.bars;
        if x.kind == SectionKind::Drop {
            r.peaks += (drop_end != x.at) as u32 as f64;
            drop_end = x.at + x.bars;
            r.drops += 1.0;
            db += x.bars as f64;
            r.seq_bars += range.filter(|b| arp.contains(b)).count() as f64;
            let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
            let ev: Vec<&stats::Ev> = arp_ev
                .iter()
                .filter(|v| v.beat >= a - 1e-6 && v.beat < e - 1e-6)
                .collect();
            r.seq_npb += ev.len() as f64;
            r.seq_pcs += ev
                .iter()
                .map(|v| v.midi.rem_euclid(12))
                .collect::<BTreeSet<_>>()
                .len() as f64;
            r.seq_loop += super::tech_house::loop_len(&ev, a, x.bars);
            let a8 = x.at + 8;
            if x.bars > 8
                && hats[1..]
                    .iter()
                    .all(|h| !(x.at..a8).any(|b| h.contains(&b)))
            {
                r.bare_drums += 1.0;
                r.bare_cue += (snare.contains(&(a8 - 1))
                    && hats[1].contains(&a8)
                    && hats[2].contains(&a8)) as u32 as f64;
                let vol = |b| param_vals(s, "hat", "volume", b, b + 1);
                let soft =
                    matches!((&vol(x.at)[..], &vol(a8)[..]), (&[lo], &[hi]) if lo < hi * 0.75);
                r.bare_hat += ((x.at..a8).all(|b| hats[0].contains(&b)) && soft) as u32 as f64;
            }
        } else if x.kind == SectionKind::Break {
            nb += 1.0;
            r.melodic_breaks += range.clone().any(|b| mel.contains(&b)) as u32 as f64;
            if x.bars as f64 > r.long_break {
                r.long_break = x.bars as f64;
                r.break_pos = (x.at - 1) as f64 / s.bars as f64;
            }
        }
    }
    r.seq_npb /= f64::max(db, 1.0);
    r.seq_pcs /= f64::max(r.drops, 1.0);
    r.seq_loop /= f64::max(r.drops, 1.0);
    r.seq_bars /= f64::max(db, 1.0);
    r.melodic_breaks /= f64::max(nb, 1.0);
    r
}

/// トラック `track` の `param` のオートメーション (clip の名前 `sweep_<始め>_<終わり>_..`・`hold_<値>_..`) のうち `a`〜`e` 小節に
/// 始まるものの値 (sweep は終わりの値)
pub(super) fn param_vals(
    s: &crate::score::Score,
    track: &str,
    param: &str,
    a: u32,
    e: u32,
) -> Vec<f64> {
    s.tracks
        .iter()
        .filter(|t| t.name == track)
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.as_deref() == Some(param) && (a..e).contains(&c.at.bar))
        .filter_map(|c| {
            let v: Vec<&str> = c.clip.split('_').collect();
            match v[0] {
                "sweep" => v.get(2)?.parse().ok(),
                "hold" => v.get(1)?.parse().ok(),
                // ストップ & ビルドの無音の後半拍から山の帰還へ戻す env (psytrance の `gap_feedback`)
                "gap" if v.get(2) == Some(&"psy") => v.last()?.parse().ok(),
                _ => None,
            }
        })
        .collect()
}

/// [`param_vals`] の最大値
pub(super) fn param_peak(
    s: &crate::score::Score,
    track: &str,
    param: &str,
    a: u32,
    e: u32,
) -> Option<f64> {
    param_vals(s, track, param, a, e)
        .into_iter()
        .reduce(f64::max)
}

/// 山ごとの変化 (仕様 2 通目の 4。docs/genres/psytrance.md 2 章): 本当のドロップが 2 つ以上ある曲のうち、最後のドロップが最初の
/// ドロップより「主のシーケンスのカットオフの開きの上限が高い」「主のシーケンスのディレイの帰還が多い」「オクターブ上の重ね
/// (`lead2`) の音が多い」曲の数と、ドロップが 2 つ以上ある曲の数
fn drop_growth(s: &crate::score::Score) -> Option<[bool; 3]> {
    use crate::score::SectionKind;
    let drops: Vec<(u32, u32)> = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Drop)
        .map(|x| (x.at, x.at + x.bars))
        .collect();
    let (&(a0, e0), &(a1, e1)) = (drops.first()?, drops.last()?);
    if a0 == a1 {
        return None;
    }
    let up = |param: &str, base: f64| {
        // 無音の後の山は、帰還を直前の小節 (無音) の env が受け持つ (docs/genres/psytrance.md 4 章)
        let v = |a: u32, e| param_peak(s, "arp", param, a - 1, e).unwrap_or(base);
        v(a1, e1) > v(a0, e0) + 1e-6
    };
    // 主題のディレイの帰還の伸びは共有のバス (段 7) に移る: 配置の終わりの値の最大
    let echo = s.buses.iter().find(|b| b.name == "echo").is_none_or(|b| {
        let v = |a: u32, e: u32| {
            b.clips
                .iter()
                .filter(|c| c.param.as_deref() == Some("fx.delay.feedback"))
                .filter(|c| (a - 1..e).contains(&c.at.bar))
                .filter_map(|c| s.clips[&c.clip].env.as_ref()?.0.last().map(|p| p.1))
                .fold(0.0, f32::max)
        };
        v(a1, e1) > v(a0, e0) + 1e-6
    });
    let oct = stats::expand(s, "lead2");
    let n = |a: u32, e: u32| {
        let (a, e) = ((a - 1) as f64 * 4.0, (e - 1) as f64 * 4.0);
        oct.iter().filter(|v| v.beat >= a && v.beat < e).count()
    };
    Some([
        up("filter.cutoff", 0.0),
        up("fx.delay.feedback", 0.4) && echo,
        n(a1, e1) > n(a0, e0),
    ])
}

/// 本場との照合 (30 曲、同じ seed の acid-techno・tech-house・minimal-techno と同じ指標。docs/genres/psytrance.md 1 章):
/// ドロップの頭はキック・転がるベース・16 分のシーケンスで、4 割以上のドロップで前半 8 小節に主題が無い。主のシーケンスは
/// ドロップの全小節で 16 分 (12 音 / 小節以上、ほかより多い)、ベースはキックの拍に置かずほかより多く刻む、ドロップは 1 曲 2〜3 個。
/// 前半 8 小節がキックと控えめな 16 分のクローズドハットだけのドロップが半分より多く、8 小節目のフィルから揃って入る。山が進むと主のシーケンスの
/// 開きとディレイの帰還が増える (ドロップが 2 つ以上の全曲)。`--nocapture` で値と旋法を出す
#[test]
fn psytrance_source() {
    use super::tech_house::{Src, src_metrics};
    let n = 30;
    let mut sums = vec![];
    let mut grows = vec![];
    for g in [
        Genre::Psytrance,
        Genre::AcidTechno,
        Genre::TechHouse,
        Genre::MinimalTechno,
    ] {
        let (mut m, mut p) = (Src::default(), PsySrc::default());
        let mut scales = std::collections::BTreeMap::new();
        let f = n as f64;
        let mut with_break = 0.0;
        let mut growth = [0; 4];
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            m.drops += x.drops;
            m.no_lead += x.no_lead;
            for (a, b) in [
                (&mut m.lead_npb, x.lead_npb),
                (&mut m.lead_pcs, x.lead_pcs),
                (&mut m.lead_loop, x.lead_loop),
                (&mut m.layers, x.layers),
                (&mut m.mel_bars, x.mel_bars),
                (&mut m.bass_npb, x.bass_npb),
                (&mut m.bass_pcs_bar, x.bass_pcs_bar),
                (&mut m.bass_loop, x.bass_loop),
                (&mut m.bass_on_kick, x.bass_on_kick),
                (&mut m.bass_off8, x.bass_off8),
                (&mut m.perc, x.perc),
                (&mut m.stabs, x.stabs),
                (&mut m.intro, x.intro),
                (&mut m.outro, x.outro),
                (&mut m.drop_len, x.drop_len),
                (&mut m.peak_len, x.peak_len),
                (&mut m.breaks, x.breaks),
                (&mut m.secs, x.secs),
            ] {
                *a += b / f;
            }
            if let Some(x) = drop_growth(&s) {
                growth[3] += 1;
                for i in 0..3 {
                    growth[i] += x[i] as usize;
                }
            }
            let y = psy_metrics(&s);
            p.seq_bars += y.seq_bars / f;
            p.drops += y.drops / f;
            p.seq_npb += y.seq_npb / f;
            p.seq_pcs += y.seq_pcs / f;
            p.seq_loop += y.seq_loop / f;
            p.bare_drums += y.bare_drums;
            p.bare_cue += y.bare_cue;
            p.bare_hat += y.bare_hat;
            p.peaks += y.peaks;
            if y.long_break > 0.0 {
                with_break += 1.0;
                p.melodic_breaks += y.melodic_breaks;
                p.long_break += y.long_break;
                p.break_pos += y.break_pos;
            }
        }
        let wb = f64::max(with_break, 1.0);
        p.melodic_breaks /= wb;
        p.long_break /= wb;
        p.break_pos /= wb;
        println!(
            "{g:?}: 前半に主題の無いドロップ {}/{}、主題 {:.2} 音/小節・音程 {:.1} 種・繰り返し {:.1} 小節、上モノの層 {:.2}、\
             ベース {:.2} 音/小節・1 小節の音程 {:.2}・繰り返し {:.1}・キックと同じ拍 {:.2}・8 分の裏 {:.2}、パーカッション {:.1}、スタブ {:.2}、\
             最初のドロップまで {:.1}・アウトロ {:.1}・ドロップ {:.1}・最長の山 {:.1}・ブレイク {:.1} 個・曲 {:.0} 秒、\
             シーケンスの小節 {:.2}・{:.1} 音/小節・音程 {:.1} 種・繰り返し {:.1} 小節、ドロップ {:.1} 個、ブレイクのある曲 {with_break}・旋律のあるブレイク {:.2}・最長のブレイク {:.1} 小節・位置 {:.2}、\
             頭にドラムの無いドロップ {}・うち 8 小節目のフィルから揃って入る {}・頭に控えめなクローズドハット {}、\
             最後の山が最初の山より (シーケンスのカットオフ・ディレイの帰還・オクターブ上の重ね) {:?} / {} 曲、旋法 {scales:?}",
            m.no_lead,
            m.drops,
            m.lead_npb,
            m.lead_pcs,
            m.lead_loop,
            m.layers,
            m.bass_npb,
            m.bass_pcs_bar,
            m.bass_loop,
            m.bass_on_kick,
            m.bass_off8,
            m.perc,
            m.stabs,
            m.intro,
            m.outro,
            m.drop_len,
            m.peak_len,
            m.breaks,
            m.secs,
            p.seq_bars,
            p.seq_npb,
            p.seq_pcs,
            p.seq_loop,
            p.drops,
            p.melodic_breaks,
            p.long_break,
            p.break_pos,
            p.bare_drums,
            p.bare_cue,
            p.bare_hat,
            &growth[..3],
            growth[3],
        );
        sums.push((m, p));
        grows.push(growth);
    }
    let ((t, tp), others) = (sums[0], &sums[1..]);
    let all = |f: &dyn Fn(&(Src, PsySrc)) -> bool| others.iter().all(f);
    let checks = [
        // 山 (ドロップの連なり) ごとに数える: 構成の雛形 (docs/genres/psytrance.md 4 章) で 32 小節の山が 16 + 16 の 2 セクションに
        // なったので、セクションごとの割合ではなく山ごと
        ("前半に主題の無い山", t.no_lead / tp.peaks >= 0.4),
        (
            "16 分のシーケンス",
            tp.seq_bars >= 0.99 && tp.seq_npb >= 12.0 && all(&|o| o.1.seq_npb < tp.seq_npb / 2.0),
        ),
        (
            "転がるベース",
            t.bass_on_kick < 0.01 && all(&|o| o.0.bass_npb < t.bass_npb),
        ),
        ("ドロップの数", (2.0..=3.5).contains(&tp.drops)),
        (
            "頭にキックと控えめなクローズドハットだけのドロップ (半分以上、8 小節目のフィルから揃って入る)",
            tp.bare_drums * 2.0 > tp.peaks
                && tp.bare_cue == tp.bare_drums
                && tp.bare_hat == tp.bare_drums,
        ),
        (
            "最後の山でシーケンスが開き、ディレイの帰還が多い",
            grows[0][0] == grows[0][3] && grows[0][1] == grows[0][3],
        ),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {t:?} {tp:?}");
}

/// 曲ごとのベース (docs/genres/psytrance.md 10 章): 200 曲で定番・四角波・四角波の重ねが狙いの割合 ±1 割、候補を替えても
/// ほかのトラックは変わらない。同じフレーズのソロの 120 Hz より下の大きさは定番と ±1 dB で、どれもモノラル
#[test]
fn psytrance_bass_mid_varies() {
    use crate::compose::internals::sound::TIMBRE_FORCE;
    use crate::score::{Instrument, Score};
    use crate::synth::Wave;
    let bass = |s: &Score| s.tracks.iter().position(|t| t.name == "bass").unwrap();
    let mut n = [0f64; 3];
    for seed in 1..=200 {
        let s = generate(Genre::Psytrance, seed, &Options::default());
        let Instrument::Synth(x) = &s.tracks[bass(&s)].inst else {
            panic!("ベースがシンセでない")
        };
        let k = match (x.preset, x.osc) {
            (Some(_), _) => 0,
            (None, Wave::Pulse) => 1,
            _ => 2,
        };
        n[k] += 1.0 / 200.0;
    }
    println!("定番・四角波・四角波の重ね: {n:.2?}");
    for (x, want) in n.iter().zip([0.7, 0.15, 0.15]) {
        assert!((x - want).abs() <= 0.1, "割合 {n:.2?}");
    }
    // どれも、定番に型 (`sound::uppers`) が掛からない曲
    for seed in [4, 6, 8, 10, 13, 17] {
        let forced = [0, 1, 2].map(|k| {
            TIMBRE_FORCE.set(Some(("bass".into(), k)));
            let mut s = generate_draft(Genre::Psytrance, seed, &Options::default());
            TIMBRE_FORCE.set(None);
            let &(_, text, follow, oct) = TIMBRE_PARTS.iter().find(|p| p.0 == "bass").unwrap();
            let pcm = solo_pcm(&s, "bass", text, follow, oct).unwrap();
            assert!(
                pcm.chunks(2).all(|f| f[0] == f[1]),
                "seed {seed} 候補 {k}: モノラルでない"
            );
            let mono: Vec<f32> = pcm.chunks(2).map(|f| f[0]).collect();
            s.tracks.remove(bass(&s));
            (s.tracks, rms_db(&lowpass(&mono, 120.0)))
        });
        for (k, x) in forced.iter().enumerate() {
            let d = x.1 - forced[0].1;
            println!("seed {seed} 候補 {k}: 120 Hz より下 {d:+.2} dB");
            assert!(
                x.0 == forced[0].0,
                "seed {seed} 候補 {k}: ほかのトラックが変わる"
            );
            assert!(d.abs() <= 1.0, "seed {seed} 候補 {k}: 低域 {d:+.2} dB");
        }
    }
}
