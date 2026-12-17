//! gabber 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 短調・フリギアだけ (暗いジャンルの例外。peaktime・rawstyle と同じ)
    minor_max: 1.0,
    ..Limits::DEFAULT
};

/// ドロップ (フェイクを除く) の区間か
fn real_drop(x: &crate::score::Section) -> bool {
    x.kind == crate::score::SectionKind::Drop && !x.name.contains("fake")
}

/// トラック `name` の音の配置が区間 `x` の中にあるか
fn on(s: &crate::score::Score, name: &str, x: &crate::score::Section) -> bool {
    s.tracks.iter().filter(|t| t.name == name).any(|t| {
        t.clips
            .iter()
            .any(|c| c.param.is_none() && c.at.bar >= x.at && c.at.bar < x.at + x.bars)
    })
}

/// ドロップのキックの音程のオートメーション (ロールを除く) の clip の名前
fn drop_tunes(s: &crate::score::Score) -> std::collections::BTreeSet<&str> {
    s.tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .filter(|c| {
            c.param.as_deref() == Some("tune")
                && c.clip.starts_with("gb_tune_")
                && !c.clip.starts_with("gb_tune_roll")
        })
        .map(|c| c.clip.as_str())
        .collect()
}

/// ガバらしい形 (20 曲、docs/genres/gabber.md): 175〜190 BPM、2:00〜5:00、セットアップ 8 小節と 8 小節単位のセクション、
/// 転調しない。キックはキット gabber で 2 段のハードクリップ・ビットクラッシュを通り、尾の減衰はテンポで短くなり、ドロップで
/// 音程 (`tune`) が動く。主旋律はフーバーかスーパーソー。ドロップ (フェイクを除く) に和音・パッドが無い。ビルドの終わりに 16 分の
/// キックのロール。同じ seed で同じ譜面、書き出し → 読み込みで同じ
#[test]
fn gabber_shape() {
    use crate::score::{Instrument, Score};
    use crate::synth::{DrumKit, Preset};
    let g = Genre::Gabber;
    let mut bad = vec![];
    let (mut rolls, mut pitched) = (0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(175.0..=190.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        // 4 小節は構成の雛形のビルド (キック・ロール) だけ (docs/genres/gabber.md 14 章)
        if s.sections[0].bars != 8
            || s.sections.iter().any(|x| {
                x.bars % 8 != 0 && !(x.bars == 4 && x.kind == crate::score::SectionKind::Build)
            })
        {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len()));
        }
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        let ok = matches!(&kick.inst, Instrument::Drum(d) if d.kit == DrumKit::Gabber
            && (d.decay - crate::compose::genre::gabber::kick_decay(bpm)).abs() < 1e-6);
        let clips = kick.fx.iter().filter(|f| f.name() == "hardclip").count();
        if !ok || clips != 2 || !kick.fx.iter().any(|f| f.name() == "crush") {
            bad.push(format!(
                "{seed}: キックがキット gabber (テンポの減衰) + hardclip 2 段 + crush でない"
            ));
        }
        rolls += kick
            .clips
            .iter()
            .filter(|c| c.clip == "gb_kick_roll")
            .count();
        pitched += kick
            .clips
            .iter()
            .filter(|c| {
                c.param.as_deref() == Some("tune")
                    && c.clip.starts_with("gb_tune_")
                    && !c.clip.starts_with("gb_tune_roll")
            })
            .count();
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        if !matches!(&lead.inst, Instrument::Synth(x)
            if matches!(x.preset, Some(Preset::HardHoover | Preset::Supersaw)))
        {
            bad.push(format!("{seed}: 主旋律がフーバー / スーパーソーでない"));
        }
        for d in s.sections.iter().filter(|x| real_drop(x)) {
            for name in ["chords", "pad", "pad2"] {
                if on(&s, name, d) {
                    bad.push(format!("{seed}: {} 小節のドロップに {name}", d.at));
                }
            }
            if !on(&s, "lead", d) {
                bad.push(format!("{seed}: {} 小節のドロップに lead が無い", d.at));
            }
        }
        let y = s.to_yaml().unwrap();
        let back = Score::from_yaml(&y).unwrap();
        if back != s || back.to_yaml().unwrap() != y {
            bad.push(format!("{seed}: 譜面の往復で変わる"));
        }
    }
    println!("キックのロール {rolls}、ドロップのキックの音程のオートメーション (4 小節) {pitched}");
    if rolls < n as usize || pitched < 4 * n as usize {
        bad.push(format!("ロール {rolls}・音程 {pitched}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ドロップの小節あたりの主旋律の音数と、ドロップに和音・パッドの鳴る小節の割合
fn drop_stats(s: &crate::score::Score) -> (f64, f64) {
    let lead = crate::compose::stats::expand(s, "lead");
    let mut bars = std::collections::HashSet::new();
    for t in s
        .tracks
        .iter()
        .filter(|t| ["chords", "pad", "pad2"].contains(&t.name.as_str()))
    {
        for c in t.clips.iter().filter(|c| c.param.is_none()) {
            for b in c.at.bar..c.at.bar + c.loops.max(1) {
                bars.insert(b);
            }
        }
    }
    let (mut n, mut notes, mut harm) = (0, 0, 0);
    for x in s.sections.iter().filter(|x| real_drop(x)) {
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        n += x.bars;
        notes += lead.iter().filter(|v| v.beat >= a && v.beat < e).count() as u32;
        harm += (x.at..x.at + x.bars).filter(|b| bars.contains(b)).count() as u32;
    }
    (
        notes as f64 / n.max(1) as f64,
        harm as f64 / n.max(1) as f64,
    )
}

/// 決め手が計測に出ている (30 曲、同じ seed の jcore・happy-hardcore・rawstyle と比べる): テンポの平均が 3 つより速い、
/// 短調系の曲が 9 割以上 (jcore・happy-hardcore より多い)、ドロップの主旋律の音数 / 小節が jcore・happy-hardcore の 0.8 倍以下、
/// ドロップで和音・パッドの鳴る小節が 0 (jcore・happy-hardcore は 9 割以上)、ドロップのキックの音程 (コードの根音を追う) が
/// 曲の中で 2 つ以上の高さに動く曲が 8 割以上 (1 和音のペダルの進行では動かない)。`--nocapture` で値を出す
#[test]
fn gabber_character() {
    let n = 30;
    let others = [Genre::JCore, Genre::HappyHardcore, Genre::Rawstyle];
    // (BPM, 短調系, ドロップの音数 / 小節, ドロップの和音の小節) の和
    let mut sum = [[0.0f64; 4]; 4];
    let mut moving = 0;
    for seed in 1..=n {
        for (i, g) in std::iter::once(Genre::Gabber).chain(others).enumerate() {
            let s = generate(g, seed, &Options::default());
            let (notes, harm) = drop_stats(&s);
            let minor = (s.key[0].scale.semis(2) == 3) as u32 as f64;
            for (k, v) in [s.tempo[0].bpm, minor, notes, harm].into_iter().enumerate() {
                sum[i][k] += v;
            }
            if i == 0 {
                moving += (drop_tunes(&s).len() >= 2) as u32;
            }
        }
    }
    let f = n as f64;
    let m: Vec<[f64; 4]> = sum.iter().map(|x| x.map(|v| v / f)).collect();
    for (g, x) in std::iter::once(Genre::Gabber).chain(others).zip(&m) {
        println!(
            "{g:?}: BPM {:.1}、短調系 {:.2}、ドロップの主旋律の音数 / 小節 {:.2}、ドロップの和音・パッドの小節 {:.2}",
            x[0], x[1], x[2], x[3]
        );
    }
    let moving = moving as f64 / f;
    println!("キックの音程が動く曲 {moving:.2}");
    let (gb, jc, hh, raw) = (m[0], m[1], m[2], m[3]);
    assert!(
        gb[0] > jc[0].max(hh[0]).max(raw[0])
            && gb[1] >= 0.9
            && gb[1] > jc[1].max(hh[1])
            && gb[2] <= jc[2].min(hh[2]) * 0.8
            && gb[3] == 0.0
            && jc[3].min(hh[3]) >= 0.9
            && moving >= 0.8,
        "{m:?}、音程 {moving:.2}"
    );
}

/// キット gabber のキックの尾の長さとテンポ (単体を描画): 減衰の倍率 [`kick_decay`] を掛けた尾 (120 Hz 未満 -20 dB まで) が
/// 175 BPM・190 BPM の 1 拍の 0.7〜0.95 倍 (長い尾がベースを兼ね、次のキックの頭とは重ならない)
///
/// [`kick_decay`]: crate::compose::genre::gabber::kick_decay
#[test]
fn gabber_kick_tail() {
    use super::super::sound::kick_feats;
    let mut bad = vec![];
    for bpm in [175.0, 182.0, 190.0] {
        let dec = crate::compose::genre::gabber::kick_decay(bpm);
        let inst = format!("{{type: drum, kind: kick, kit: gabber, decay: {dec}}}");
        let pcm = render_one(&inst, "{ notes: \"x:1\" }", "1", "none", 2).pcm;
        let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        let k = kick_feats(&mono);
        let beat = 60_000.0 / bpm;
        println!(
            "{bpm} BPM: 減衰 {dec}、尾 {:.0} ms (1 拍 {beat:.0} ms の {:.2})、クレスト {:.1} dB",
            k.low_t20,
            k.low_t20 / beat,
            k.crest
        );
        if !(0.7..=0.95).contains(&(k.low_t20 / beat)) {
            bad.push(format!("{bpm} BPM: 尾 {:.0} ms", k.low_t20));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標 (docs/genres/gabber.md 11 章)
#[derive(Default, Debug, Clone, Copy)]
struct Src {
    /// 本当のドロップの小節のうち旋律 (lead・lead2・keys・vox・arp。rawstyle の根音のスクリーチは除く) が鳴る小節と、小節あたりの主旋律の音数
    drop_mel: f64,
    drop_npb: f64,
    /// ドロップの主旋律の反復の周期 (小節。1・2・4・8、どれでもなければ 16)
    period: f64,
    /// ドロップの主旋律の小節のうち、2 小節前か 4 小節前 (多い方) と同じ小節の割合
    loop_share: f64,
    /// 同、リズムだけで比べた割合
    loop_rhythm: f64,
    /// ドロップのキックの音程が小節の途中 (2〜4 拍目) で変わる回数 / ドロップの小節
    kick_moves: f64,
    /// 曲全体でキックが鳴り、音程のあるパート (ベースを除く) が鳴らない小節の割合
    kick_only: f64,
    /// ベースが鳴る小節のうちリバースベース (`bass_rev`) の小節の割合
    rev_bass: f64,
    /// キックの変化 (ロール・ドロップのフィル) の小節数
    rolls: f64,
    /// ブレイクの小節数の平均と、ブレイクの小節のうちキックが鳴る割合
    brk_len: f64,
    brk_kick: f64,
    /// lead がフーバーか (1)・スクリーチ (rawstyle のスクリーチの系統のどれか) か
    hoover: f64,
    screech: f64,
    /// (作業用) ドロップの主旋律の音の数、頭に旋律の無い区間のあるドロップの数 (`bare_len` はその区間の小節の和。集計の後に平均)
    stacc_n: f64,
    bare_n: f64,
    /// (作業用) ブレイクの数 (`brk_tease` は予兆のあるブレイクの数。集計の後に割合)
    brk_n: f64,
    /// 本当のドロップのうち、頭に旋律の無い 4 小節以上の区間があるものの割合と、その区間の長さの平均 (小節)
    bare: f64,
    bare_len: f64,
    /// ドロップの主旋律の音のうち 8 分以下 (スタッカート) / 4 分以上 (伸ばす音) の割合、旋律の鳴る小節の 16 分のうち
    /// 音の鳴っていない (休符の) 割合
    stacc: f64,
    long: f64,
    rest: f64,
    /// ブレイクのうち、最後の 4 小節の前 (その直前のアウフタクトの 1 小節を除く) に旋律が無く、最後の 4 小節に旋律かキックの
    /// 予兆があるものの割合
    brk_tease: f64,
    /// ドロップの小節のうちハットが 16 分の裏 (16 分の 2・4 つ目) を刻む割合、ライドの鳴る割合
    hat16: f64,
    ride: f64,
}

fn src_metrics(s: &crate::score::Score) -> Src {
    use crate::score::{Instrument, SectionKind};
    use crate::synth::Preset;
    use std::collections::{BTreeMap, BTreeSet};
    let bars_of = |name: &str| -> BTreeSet<u32> {
        crate::compose::stats::expand_hits(s, name)
            .iter()
            .map(|v| (v.beat / 4.0).floor() as u32 + 1)
            .collect()
    };
    let mel: BTreeSet<u32> = ["lead", "lead2", "keys", "vox", "arp"]
        .iter()
        .flat_map(|n| bars_of(n))
        .collect();
    let pitched: BTreeSet<u32> = s
        .tracks
        .iter()
        .filter(|t| matches!(t.inst, Instrument::Synth(_)) && t.name != "bass")
        .flat_map(|t| bars_of(&t.name))
        .collect();
    let kick = bars_of("kick");
    let tease = tease_bars(s);
    let lead: Vec<_> = crate::compose::stats::expand(s, "lead")
        .into_iter()
        .filter(|v| !tease.contains(&((v.beat / 4.0).floor() as u32 + 1)))
        .collect();
    let mut r = Src::default();
    let (mut db, mut drops) = (0u32, 0u32);
    for x in s.sections.iter().filter(|x| real_drop(x)) {
        let range = x.at..x.at + x.bars;
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let ev: Vec<_> = lead.iter().filter(|v| v.beat >= a && v.beat < e).collect();
        r.drop_npb += ev.len() as f64;
        r.drop_mel += range.clone().filter(|b| mel.contains(b)).count() as f64;
        // 小節ごとの (16 分の位置, 音高) の並び
        let mut sig: BTreeMap<u32, Vec<(i64, i32)>> = range.clone().map(|b| (b, vec![])).collect();
        for v in &ev {
            let b = (v.beat / 4.0).floor() as u32 + 1;
            sig.entry(b)
                .or_default()
                .push((((v.beat % 4.0) * 4.0).round() as i64, v.midi));
        }
        // 頭の旋律の無い区間は除く (空の小節どうしは同じに数えてしまう)
        let sig: Vec<_> = sig.into_values().skip_while(|v| v.is_empty()).collect();
        let p = [1usize, 2, 4, 8]
            .into_iter()
            .find(|&p| {
                let n = sig.len().saturating_sub(p);
                n > 0 && (0..n).filter(|&i| sig[i] == sig[i + p]).count() as f64 >= 0.75 * n as f64
            })
            .unwrap_or(16);
        r.period += p as f64;
        // 2 小節・4 小節前と同じ小節の割合 (多い方。末尾変化の小節があっても繰り返しの強さが分かる)
        r.loop_share += [2usize, 4]
            .into_iter()
            .map(|p| {
                let n = sig.len().saturating_sub(p);
                (0..n).filter(|&i| sig[i] == sig[i + p]).count() as f64 / n.max(1) as f64
            })
            .fold(0.0, f64::max);
        // 同、リズム (16 分の位置) だけで比べる (コードに合わせて音高を直した反復も繰り返しに数える)
        let rh: Vec<Vec<i64>> = sig
            .iter()
            .map(|v| v.iter().map(|x| x.0).collect())
            .collect();
        r.loop_rhythm += [2usize, 4]
            .into_iter()
            .map(|p| {
                let n = rh.len().saturating_sub(p);
                (0..n).filter(|&i| rh[i] == rh[i + p]).count() as f64 / n.max(1) as f64
            })
            .fold(0.0, f64::max);
        // 頭の旋律の無い区間
        // (リフの入りの予告音の小節は区間に含める)
        let head = range
            .clone()
            .take_while(|b| !mel.contains(b) || tease.contains(b))
            .count();
        if head >= 4 {
            r.bare += 1.0;
            r.bare_len += head as f64;
        }
        // 音価と休符 (旋律の鳴る小節の 16 分の格子で)
        for v in &ev {
            r.stacc += (v.dur <= 0.5 + 1e-6) as u32 as f64;
            r.long += (v.dur >= 1.0 - 1e-6) as u32 as f64;
        }
        let mut cover = std::collections::BTreeSet::new();
        for v in &ev {
            let a16 = (v.beat * 4.0).round() as i64;
            for k in a16..a16 + ((v.dur * 4.0).round() as i64).max(1) {
                cover.insert(k);
            }
        }
        let mb: Vec<u32> = range.clone().filter(|b| mel.contains(b)).collect();
        let steps = mb.len() as f64 * 16.0;
        let on = mb
            .iter()
            .map(|&b| {
                let a = (b as i64 - 1) * 16;
                (a..a + 16).filter(|k| cover.contains(k)).count()
            })
            .sum::<usize>() as f64;
        r.rest += if steps > 0.0 { 1.0 - on / steps } else { 0.0 };
        r.stacc_n += ev.len() as f64;
        drops += 1;
        db += x.bars;
    }
    let k = s.tracks.iter().find(|t| t.name == "kick").unwrap();
    for c in k
        .clips
        .iter()
        .filter(|c| c.param.as_deref() == Some("tune"))
    {
        let in_drop = s
            .sections
            .iter()
            .any(|x| real_drop(x) && c.at.bar >= x.at && c.at.bar < x.at + x.bars);
        if !in_drop {
            continue;
        }
        if let Some(e) = s.clips.get(&c.clip).and_then(|c| c.env.as_ref()) {
            r.kick_moves +=
                e.0.windows(2)
                    .filter(|w| w[0].1 != w[1].1 && (w[1].0.round() as i64) % 4 != 0)
                    .count() as f64;
        }
    }
    r.rolls = k
        .clips
        .iter()
        .filter(|c| c.param.is_none() && (c.clip.contains("roll") || c.clip.ends_with("kick_8")))
        .map(|c| c.loops.max(1) as f64)
        .sum();
    let f = db.max(1) as f64;
    let nd = drops.max(1) as f64;
    r.bare_n = r.bare;
    r.bare /= nd;
    r.rest /= nd;
    r.stacc /= r.stacc_n.max(1.0);
    r.long /= r.stacc_n.max(1.0);
    // ハット・ライド (ドロップの小節)
    let hat = crate::compose::stats::expand_hits(s, "hat");
    let ride = bars_of("ride");
    let (mut h16, mut rd) = (0u32, 0u32);
    for x in s.sections.iter().filter(|x| real_drop(x)) {
        for b in x.at..x.at + x.bars {
            let a = (b - 1) as f64 * 4.0;
            h16 += hat.iter().any(|v| {
                v.beat >= a && v.beat < a + 4.0 && ((v.beat * 4.0).round() as i64) % 2 == 1
            }) as u32;
            rd += ride.contains(&b) as u32;
        }
    }
    r.hat16 = h16 as f64 / f;
    r.ride = rd as f64 / f;
    r.drop_npb /= f;
    r.drop_mel /= f;
    r.kick_moves /= f;
    r.period /= drops.max(1) as f64;
    r.loop_share /= drops.max(1) as f64;
    r.loop_rhythm /= drops.max(1) as f64;
    r.kick_only = kick.iter().filter(|b| !pitched.contains(b)).count() as f64 / s.bars as f64;
    let bass = bars_of("bass");
    let rev: BTreeSet<u32> = s
        .tracks
        .iter()
        .filter(|t| t.name == "bass")
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.is_none() && c.clip.starts_with("bass_rev"))
        .flat_map(|c| c.at.bar..c.at.bar + c.loops.max(1))
        .collect();
    r.rev_bass = bass.iter().filter(|b| rev.contains(b)).count() as f64 / bass.len().max(1) as f64;
    let brk: Vec<_> = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Break)
        .collect();
    let bb: u32 = brk.iter().map(|x| x.bars).sum();
    r.brk_len = bb as f64 / brk.len().max(1) as f64;
    r.brk_tease = brk
        .iter()
        .filter(|x| {
            let e = x.at + x.bars;
            (x.at..e - 5).all(|b| !mel.contains(&b))
                && (e - 4..e).any(|b| mel.contains(&b) || kick.contains(&b))
        })
        .count() as f64;
    r.brk_n = brk.len() as f64;
    r.brk_kick = brk
        .iter()
        .flat_map(|x| x.at..x.at + x.bars)
        .filter(|b| kick.contains(b))
        .count() as f64
        / bb.max(1) as f64;
    let lp = s
        .tracks
        .iter()
        .find(|t| t.name == "lead")
        .and_then(|t| match &t.inst {
            Instrument::Synth(x) => x.preset,
            _ => None,
        });
    r.hoover = (lp == Some(Preset::HardHoover)) as u32 as f64;
    r.screech = crate::compose::genre::rawstyle::SCREECHES
        .iter()
        .any(|x| Some(x.0) == lp) as u32 as f64;
    r
}

/// リフの入りの予告音 (lead の `gb_tease*`。4 小節の clip の最後の小節だけに音がある) の小節
fn tease_bars(s: &crate::score::Score) -> std::collections::BTreeSet<u32> {
    s.tracks
        .iter()
        .filter(|t| t.name == "lead")
        .flat_map(|t| &t.clips)
        .filter(|c| c.param.is_none() && c.clip.starts_with("gb_tease"))
        .map(|c| c.at.bar + 3)
        .collect()
}

/// リフの入りとハットの順番 (ユーザーの仕様 2026-12-16 夜。docs/genres/gabber.md 13 章)
#[derive(Default, Debug)]
struct Entry {
    /// 頭に旋律の無い区間のあるドロップの数と、そのうちリフの入る直前の小節の 4 拍目のキックが無いもの・予告音のあるもの・
    /// どちらも無いもの・ライドがリフと同時に入るもの
    bare: u32,
    kick_gap: u32,
    tease: u32,
    none: u32,
    ride_riff: u32,
    /// 2 回目以降のドロップの数と、そのうち頭からライドのもの
    later: u32,
    later_ride_head: u32,
    /// 16 小節以上の最後のドロップの数と、そのうち 16 分が終盤の 8 小節からのもの。最後でないドロップのうち 16 分のあるもの
    last: u32,
    last_late8: u32,
    mid_h16: u32,
    /// 曲ごとの「ドロップごとのライド・16 分の入る位置 (ドロップの頭からの小節)」の並び
    sigs: std::collections::BTreeSet<String>,
}

fn entry_metrics(s: &crate::score::Score, m: &mut Entry) {
    use std::collections::BTreeSet;
    // 旋律のある小節。4 拍目だけの音 (リフの弱起) は次の小節の入りとして数えない (構成の雛形でイントロの直後のドロップの頭に
    // 旋律の無い区間が来て、リフの入りに弱起の付く曲が出た。docs/genres/gabber.md 14 章)
    let mel: BTreeSet<u32> = ["lead", "lead2", "keys", "vox", "arp"]
        .iter()
        .flat_map(|n| crate::compose::stats::expand_hits(s, n))
        .filter(|v| v.beat.rem_euclid(4.0) < 3.0 - 1e-9)
        .map(|v| (v.beat / 4.0).floor() as u32 + 1)
        .collect();
    let tease = tease_bars(s);
    let kick = crate::compose::stats::expand_hits(s, "kick");
    let hat = crate::compose::stats::expand_hits(s, "hat");
    let ride: BTreeSet<u32> = crate::compose::stats::expand_hits(s, "ride")
        .iter()
        .map(|v| (v.beat / 4.0).floor() as u32 + 1)
        .collect();
    let drops: Vec<_> = s.sections.iter().filter(|x| real_drop(x)).collect();
    let mut sig = String::new();
    for (i, x) in drops.iter().enumerate() {
        let (a, e) = (x.at, x.at + x.bars);
        let h16 = (a..e).find(|&b| {
            let o = (b - 1) as f64 * 4.0;
            hat.iter().any(|v| {
                v.beat >= o && v.beat < o + 4.0 && ((v.beat * 4.0).round() as i64) % 2 == 1
            })
        });
        let rd = (a..e).find(|b| ride.contains(b));
        sig += &format!("{:?}/{:?} ", rd.map(|b| b - a), h16.map(|b| b - a));
        let head = (a..e)
            .take_while(|b| !mel.contains(b) || tease.contains(b))
            .count() as u32;
        if head >= 4 {
            let z = a + head;
            m.bare += 1;
            let o = (z - 2) as f64 * 4.0 + 3.0;
            let gap = !kick.iter().any(|v| v.beat >= o && v.beat < o + 1.0);
            let t = tease.contains(&(z - 1));
            m.kick_gap += gap as u32;
            m.tease += t as u32;
            m.none += (!gap && !t) as u32;
            m.ride_riff += (rd == Some(z)) as u32;
        }
        if i > 0 {
            m.later += 1;
            m.later_ride_head += (rd == Some(a)) as u32;
        }
        if i + 1 == drops.len() && x.bars >= 16 {
            m.last += 1;
            m.last_late8 += (h16 == Some(e - 8)) as u32;
        }
        if i + 1 < drops.len() {
            m.mid_h16 += h16.is_some() as u32;
        }
    }
    m.sigs.insert(sig);
}

/// 本場との照合 (30 曲、同じ seed の rawstyle・happy-hardcore・uk-hardcore と同じ指標。docs/genres/gabber.md 11 章):
/// 主旋律の音色はフーバーが 5 割以上で 3 つより多く、スクリーチ (rawstyle の音) は無い。ドロップのキックの音程は小節の途中で
/// 動かない (ベースラインのようにコードの根音を追う。rawstyle は拍ごとに動く)。キックの変化 (ロール・フィル) が 1 曲に 3 小節以上
/// (happy-hardcore・uk-hardcore は 0)。ユーザーの仕様 (2026-12-16、docs/genres/gabber.md 12 章) の 1・2・4・5・7 (裏拍のベース・
/// 旋律の無い区間・ブレイク・ハット・リフ。値は下の checks)。`--nocapture` で値と旋法の分布を出す
#[test]
fn gabber_source() {
    let n = 30;
    let gs = [
        Genre::Gabber,
        Genre::Rawstyle,
        Genre::HappyHardcore,
        Genre::UkHardcore,
    ];
    let mut sums = vec![];
    let mut ent = Entry::default();
    for g in gs {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            if g == Genre::Gabber {
                entry_metrics(&s, &mut ent);
            }
            let f = n as f64;
            m.drop_mel += x.drop_mel / f;
            m.drop_npb += x.drop_npb / f;
            m.period += x.period / f;
            m.loop_share += x.loop_share / f;
            m.loop_rhythm += x.loop_rhythm / f;
            m.kick_moves += x.kick_moves / f;
            m.kick_only += x.kick_only / f;
            m.rev_bass += x.rev_bass / f;
            m.rolls += x.rolls / f;
            m.brk_len += x.brk_len / f;
            m.brk_kick += x.brk_kick / f;
            m.hoover += x.hoover / f;
            m.screech += x.screech / f;
            m.bare += x.bare / f;
            m.bare_n += x.bare_n;
            m.bare_len += x.bare_len;
            m.stacc += x.stacc / f;
            m.long += x.long / f;
            m.rest += x.rest / f;
            m.brk_tease += x.brk_tease;
            m.brk_n += x.brk_n;
            m.hat16 += x.hat16 / f;
            m.ride += x.ride / f;
        }
        m.bare_len /= m.bare_n.max(1.0);
        m.brk_tease /= m.brk_n.max(1.0);
        println!("{g:?}: {m:.2?} 旋法 {scales:?}");
        sums.push(m);
    }
    println!("Gabber のリフの入りとハット: {ent:?}");
    let (gb, raw, hh, uk) = (sums[0], sums[1], sums[2], sums[3]);
    let checks = [
        (
            "フーバー",
            gb.hoover >= 0.5 && gb.hoover > raw.hoover.max(hh.hoover).max(uk.hoover),
        ),
        ("スクリーチ", gb.screech == 0.0 && raw.screech >= 0.9),
        (
            "キックの音程",
            gb.kick_moves == 0.0 && raw.kick_moves >= 0.3,
        ),
        // 構成の雛形 (docs/genres/gabber.md 14 章) で山が 1〜2 つ・ビルドが 1 つになり、1 曲の変化の小節は 3.8 (以前は 4 以上)
        (
            "キックの変化",
            gb.rolls >= 3.0 && hh.rolls == 0.0 && uk.rolls == 0.0,
        ),
        // ユーザーの仕様 (2026-12-16) の 1: 裏拍の別のベース (リバースベース風) は変化を付けるギミックだけ。
        // uk-hardcore も仕様で 1〜2 割に下げたので、uk とは大小だけ比べる
        (
            "裏拍のベース",
            gb.rev_bass <= 0.12 && raw.rev_bass >= 0.3 && uk.rev_bass > gb.rev_bass,
        ),
        // 2: ドロップの頭の旋律の無い区間 (キックで押す) が「ときどき〜よくある」、4〜8 小節 (まれに 16)。ドロップの小節の 7 割以上には旋律
        (
            "旋律の無い区間",
            (0.35..=0.7).contains(&gb.bare)
                && (4.0..=8.0).contains(&gb.bare_len)
                && gb.drop_mel >= 0.7
                && hh.bare == 0.0
                && uk.bare == 0.0,
        ),
        // 7: リフは 2 小節か 4 小節の繰り返し (リズム)、1 小節に数音、スタッカートと伸ばす音の両方と休符
        (
            "リフ",
            gb.loop_rhythm >= 0.75
                && (2.0..=12.0).contains(&gb.drop_npb)
                && gb.stacc >= 0.3
                && gb.long >= 0.2
                && gb.rest >= 0.1,
        ),
        // 4: ブレイクは旋律を休ませ、最後の 4 小節で予兆
        ("ブレイク", gb.brk_tease >= 0.9 && raw.brk_tease == 0.0),
        // 5: ドロップのハットは 8 分 + 裏のオープンハットが主、16 分は盛り上げ (最後のドロップの後半) だけ、ライドの刻みが一部に
        (
            "ハット",
            gb.hat16 > 0.0
                && gb.hat16 <= 0.35
                && raw.hat16.min(hh.hat16) >= 0.9
                && gb.ride >= 0.3
                && raw.ride.max(hh.ride).max(uk.ride) == 0.0,
        ),
        // 仕様 2026-12-16 夜の 1: リフの入りはライザーに加えてキック抜きか予告音 (両方の曲も)、ライドがリフと同時に入る
        (
            "リフの入り",
            ent.bare >= 10
                && ent.none == 0
                && ent.kick_gap.min(ent.tease) * 4 >= ent.bare
                && ent.kick_gap + ent.tease > ent.bare
                && ent.ride_riff * 10 >= ent.bare * 9,
        ),
        // 2: ライド・16 分の入る位置がドロップごとに違う (2 回目以降のドロップで頭からのライドとそうでないもの、16 分は最後の
        // ドロップの終盤の 8 小節と、一部の途中のドロップの終盤)。曲ごとの並びが 30 曲で 15 通り以上
        (
            "ハットの順番",
            ent.later_ride_head * 5 >= ent.later
                && ent.later_ride_head * 5 <= ent.later * 4
                && ent.last_late8 == ent.last
                && ent.mid_h16 > 0
                && ent.sigs.len() >= 15,
        ),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {sums:?}");
}
