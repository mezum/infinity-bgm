//! electro-house 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 暗いジャンルの例外 (peaktime と同じ): 短調系 (短調・フリギア・ドリア) が 9 割、長調系はミクソリディアの 1 割
    minor_max: 0.95,
    ..Limits::DEFAULT
};

/// エレクトロハウスの形と音 (20 曲、docs/genres/electro-house.md): 126〜130 BPM、2:00〜5:00。主旋律のトラック `lead` は
/// ダーティなミッドベース (`dirty_mid_bass` を drive → hardclip)。ドロップにパッドを置かない。ミッドベースの単体の音は、
/// 出てきた音色ごとに 300 Hz〜2 kHz に重心 (ミッドベースの帯域)。ドロップのリフ `stab_loop` も `lead` と同じ音色。音色は 3 種以上出る
#[test]
fn electro_house_shape() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..=20 {
        let s = generate(Genre::ElectroHouse, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(126.0..=130.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        if synth_name(&s, "lead").as_deref() != Some("DirtyMidBass")
            || !lead.fx.iter().any(|f| f.name() == "hardclip")
            || !lead.fx.iter().any(|f| f.name() == "drive")
        {
            bad.push(format!("{seed}: lead がミッドベースでない"));
        }
        let lo = lead
            .clips
            .iter()
            .find(|c| c.param.is_none())
            .map_or(0, |c| c.octave);
        let pad = s.tracks.iter().find(|t| t.name == "pad").unwrap();
        for d in s.sections.iter().filter(|x| x.kind == K::Drop) {
            if pad
                .clips
                .iter()
                .any(|c| c.param.is_none() && c.at.bar == d.at)
            {
                bad.push(format!("{seed}: ドロップ {} にパッド", d.at));
            }
        }
        let synth_of = |name: &str| match &s.tracks.iter().find(|t| t.name == name)?.inst {
            crate::score::Instrument::Synth(p) => Some(p.clone()),
            _ => None,
        };
        // 音色の見分け: 波形・フィルタの種類・LFO とステップの変調 (ほかの変調は強弱などで `lead` だけに足される)
        let kind = |p: &crate::synth::SynthParams| {
            use crate::synth::ModSrc::{Lfo1, Step};
            let mods: Vec<_> = p
                .mods
                .iter()
                .filter(|m| [Lfo1, Step].contains(&m.src))
                .collect();
            format!("{:?} {:?} {mods:?}", p.osc, p.filter.mode)
        };
        let mid = kind(&synth_of("lead").unwrap());
        if synth_of("stab_loop").is_some_and(|x| kind(&x) != mid) {
            bad.push(format!("{seed}: リフとミッドベースの音色が違う"));
        }
        // 音色ごとに最初の 1 曲だけ描画する
        if seen.insert(mid) {
            let h = hit_feats(
                &solo_pcm(&s, "lead", "1:8 1 8 1 . 1 8 1 | .:1", Follow::None, lo).unwrap(),
            );
            println!("ミッドベース (seed {seed}) {h:?}");
            if !(300.0..=2000.0).contains(&h.centroid) {
                bad.push(format!("{seed}: ミッドベースの重心 {:.0} Hz", h.centroid));
            }
        }
    }
    if seen.len() < 3 {
        bad.push(format!("ミッドベースの音色 {} 種", seen.len()));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// コンプレクストロの切り替えで足す音色のトラック (electro-house 型 1。docs/genres/electro-house.md 14 章)
pub(crate) const SWITCHED: [&str; 2] = ["stab_growl", "stab_pluck"];

/// リフの音 (`stab_loop` と、切り替えの音色のトラック) を拍の順に
pub(crate) fn riff_events(s: &crate::score::Score) -> Vec<stats::Ev> {
    let mut v = stats::expand(s, "stab_loop");
    for t in SWITCHED {
        v.extend(stats::expand(s, t));
    }
    v.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    v
}

/// ドロップの頭 (前半 8 小節) の主役 (リフ `stab_loop` と切り替えの音色、無ければ主題 `lead`) の 1 曲の値: (ドロップの数,
/// 頭が 2 小節以下の繰り返しのドロップの数, その音程の種類の合計, 頭の音数 / 小節の合計, 最後のドロップの頭に主題があるか)。
/// 構成の雛形の 32 小節の行 (16 + 16 の同じ呼び名のドロップ) は 1 つに数える (頭は行の頭)。最後のドロップの頭が音色の切り替えの
/// リフ (electro-house 型 1 のドロップ 2 の前半。14 章) なら、主題はその後の 8 小節で見る
pub(crate) fn drop_heads(s: &crate::score::Score) -> (f64, f64, f64, f64, bool) {
    use super::tech_house::loop_len;
    use crate::score::SectionKind;
    let (riff, lead) = (riff_events(s), stats::expand(s, "lead"));
    let switched: Vec<stats::Ev> = SWITCHED.iter().flat_map(|t| stats::expand(s, t)).collect();
    let (mut n, mut short, mut pcs, mut npb, mut last) = (0.0, 0.0, 0.0, 0.0, false);
    for (_, x) in s.sections.iter().enumerate().filter(|(i, x)| {
        x.kind == SectionKind::Drop
            && !x.name.contains("fake")
            && !(i > &0 && !x.label.is_empty() && s.sections[i - 1].label == x.label)
    }) {
        let bars = x.bars.min(8);
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at - 1 + bars) as f64 * 4.0);
        let head = |v: &[stats::Ev]| -> Vec<stats::Ev> {
            v.iter()
                .filter(|v| v.beat >= a - 1e-6 && v.beat < e - 1e-6)
                .cloned()
                .collect()
        };
        let th = head(&lead);
        last = if head(&switched).is_empty() {
            th.len() as f64 / bars as f64 > 0.5
        } else {
            let (a, e) = (e, e + 4.0 * bars as f64);
            lead.iter()
                .filter(|v| v.beat >= a - 1e-6 && v.beat < e - 1e-6)
                .count() as f64
                / bars as f64
                > 0.5
        };
        let mut ev = head(&riff);
        if ev.is_empty() {
            ev = th;
        }
        let ev: Vec<&stats::Ev> = ev.iter().collect();
        n += 1.0;
        npb += ev.len() as f64 / bars as f64;
        if loop_len(&ev, a, bars) <= 2.0 {
            short += 1.0;
            pcs += ev
                .iter()
                .map(|v| v.midi.rem_euclid(12))
                .collect::<std::collections::BTreeSet<_>>()
                .len() as f64;
        }
    }
    (n, short, pcs, npb, last)
}

/// 仕様 (docs/genres/electro-house.md 12 章) の 1 曲の値: リフ (`stab_loop`) のある小節の (数, そこで鳴る和音のスタブの打点の数,
/// リフの音程のうち主音の半音上 (♭2) があるか)
fn riff_spec(s: &crate::score::Score) -> (f64, f64, bool) {
    use std::collections::BTreeSet;
    let riff = riff_events(s);
    let bars: BTreeSet<i64> = riff.iter().map(|v| (v.beat / 4.0).floor() as i64).collect();
    let hits: BTreeSet<i64> = stats::expand(s, "chords")
        .iter()
        .filter(|v| bars.contains(&((v.beat / 4.0).floor() as i64)))
        .map(|v| (v.beat * 4.0).round() as i64)
        .collect();
    let root = s.key[0].root.midi.rem_euclid(12);
    let b2 = riff.iter().any(|v| (v.midi - root).rem_euclid(12) == 1);
    (bars.len() as f64, hits.len() as f64, b2)
}

/// 本場との照合 (30 曲、同じ seed の bigroom・proghouse と同じ指標。docs/genres/electro-house.md 11 章): ドロップの主役は
/// 短く繰り返すミッドベースのリフ。4 割以上のドロップの頭 8 小節が 2 小節以下の繰り返し (ほかは 2 割未満) で、音程は 4 種以下、長い主題は最後のドロップの頭に残る。`--nocapture` で値と、ベース・構成・スウィング・旋法を出す
#[test]
fn electro_house_source() {
    use super::tech_house::src_metrics;
    let n = 30;
    let mut rows = vec![];
    for g in [
        Genre::ElectroHouse,
        Genre::Bigroom,
        Genre::ProgHouse,
        // peak-time は外した: ドロップの主役が 1〜2 小節のリフになった (docs/genres/peak-time.md)
    ] {
        let mut scales = std::collections::BTreeMap::new();
        let (mut drops, mut short, mut pcs, mut npb, mut last) = (0.0, 0.0, 0.0, 0.0, 0);
        let mut v = [0.0; 9];
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let h = drop_heads(&s);
            drops += h.0;
            short += h.1;
            pcs += h.2;
            npb += h.3;
            last += h.4 as u32;
            let x = src_metrics(&s);
            let sw = swing_of(&s, "hat").unwrap_or(50.0);
            for (a, b) in v.iter_mut().zip([
                x.bass_npb,
                x.bass_pcs_bar,
                x.perc,
                x.stabs,
                x.intro,
                x.drop_len,
                x.peak_len,
                x.secs,
                sw,
            ]) {
                *a += b / n as f64;
            }
        }
        let (pcs, npb) = (pcs / f64::max(short, 1.0), npb / drops);
        println!(
            "{g:?}: 頭が短い繰り返しのドロップ {short}/{drops}・その音程 {pcs:.1} 種、頭の主役 {npb:.2} 音/小節、最後のドロップの頭に主題 {last}/{n}、\
             ベース {:.2} 音/小節・1 小節の音程 {:.2}、パーカッション {:.1}/小節、スタブ {:.2}/小節、最初のドロップまで {:.1} 小節・\
             ドロップ {:.1}・最長の山 {:.1}・曲 {:.0} 秒、ハットのスウィング {:.1} %、旋法 {scales:?}",
            v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8]
        );
        rows.push((short / drops, pcs, npb, last));
    }
    // 仕様 (12 章): リフの頭 8 小節にも和音の短い合いの手が少しある (2 小節に 1 発前後。0.3〜0.7 発 / 小節)。
    // フリギアの曲のリフはつなぎに ♭2 を使い (つなぎの無い型 `eh_riff_push` があるので半分以上)、ほかの旋法では使わない
    let (mut bars, mut hits, mut phr, mut b2, mut b2_other) = (0.0, 0.0, 0, 0, 0);
    for seed in 1..=n {
        let s = generate(Genre::ElectroHouse, seed, &Options::default());
        let (rb, h, has) = riff_spec(&s);
        bars += rb;
        hits += h;
        if s.key[0].scale == crate::score::Scale::Phrygian {
            phr += (rb > 0.0) as u32;
            b2 += (rb > 0.0 && has) as u32;
        } else {
            b2_other += has as u32;
        }
    }
    println!(
        "リフの小節の和音の合いの手 {:.2} 発/小節 ({hits}/{bars})、フリギアのリフに ♭2 {b2}/{phr}、ほかの旋法で ♭2 {b2_other}",
        hits / bars
    );
    let (e, others) = (rows[0], &rows[1..]);
    let mut bad = vec![];
    if !(0.3..=0.7).contains(&(hits / bars)) {
        bad.push("頭 8 小節の和音の合いの手");
    }
    if phr == 0 || b2 * 2 < phr || b2_other > 0 {
        bad.push("フリギアのリフの ♭2");
    }
    if e.0 < 0.4 || others.iter().any(|o| o.0 >= 0.2) {
        bad.push("頭が短い繰り返しのドロップの割合");
    }
    if e.1 > 4.0 {
        bad.push("リフの音程の種類");
    }
    if e.3 < n as u32 * 9 / 10 {
        bad.push("最後のドロップの頭の主題");
    }
    assert!(bad.is_empty(), "{bad:?}: {rows:?}");
}

/// コンプレクストロの切り替え (docs/genres/electro-house.md 14 章、30 曲): 型 1 の曲 (切り替えの音色のトラックがある曲) は、
/// ドロップ 1 の頭のリフで 2 つ以上の音色のトラックが交互に鳴り (同じ 16 分で重ならない)、32 小節のドロップ 2 は前半の頭 8 小節も
/// 切り替え、その型 (区切りごとの音色の並び) はドロップ 1 と違う (16 小節のドロップ 2 は頭から主題で切り替えない)。型 2 の曲にはトラックが無い。切り替えの単位ごとの曲数を出す
#[test]
fn electro_house_complextro() {
    use std::collections::{BTreeMap, BTreeSet};
    let mut bad = vec![];
    let (mut songs, mut units, mut d2s) = (0, BTreeMap::new(), 0);
    for seed in 1..=30 {
        let p = plan_for(Genre::ElectroHouse.def(), seed, &Options::default());
        let s = generate(Genre::ElectroHouse, seed, &Options::default());
        let type1 = p
            .secs
            .iter()
            .any(|x| x.tpl.is_some_and(|t| t.name.starts_with("ドロップ 1")));
        let has = s.tracks.iter().any(|t| SWITCHED.contains(&t.name.as_str()));
        if type1 != has {
            bad.push(format!("{seed}: 型 1 {type1}・切り替えのトラック {has}"));
        }
        if !type1 {
            continue;
        }
        songs += 1;
        // 16 分ごとの音色 (トラックの番号)
        let mut at: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
        for (k, t) in ["stab_loop", SWITCHED[0], SWITCHED[1]].iter().enumerate() {
            for v in stats::expand(&s, t) {
                at.entry((v.beat * 4.0).round() as i64).or_default().push(k);
            }
        }
        if at.values().any(|v| v.len() > 1) {
            bad.push(format!("{seed}: 同じ 16 分で 2 つの音色"));
        }
        // ドロップの行の頭 8 小節の、2 拍ごとの音色の並び
        let row = |name: &str| {
            p.secs
                .iter()
                .find(|x| x.tpl.is_some_and(|t| t.name.starts_with(name)))
                .map(|x| {
                    let a = (x.at as i64 - 1) * 16;
                    (0..16)
                        .map(|h| {
                            at.range(a + h * 8..a + h * 8 + 8)
                                .flat_map(|(_, v)| v)
                                .copied()
                                .collect::<BTreeSet<usize>>()
                        })
                        .collect::<Vec<_>>()
                })
        };
        let (Some(d1), Some(d2)) = (row("ドロップ 1"), row("ドロップ 2")) else {
            bad.push(format!("{seed}: ドロップ 1 / 2 が無い"));
            continue;
        };
        let used: BTreeSet<usize> = d1.iter().flatten().copied().collect();
        if used.len() < 2 {
            bad.push(format!("{seed}: ドロップ 1 の音色 {used:?}"));
        }
        // ドロップ 2 は 32 小節の行だけ頭 8 小節を切り替える (16 小節の行は頭から主題)
        let long2 = p
            .secs
            .iter()
            .filter(|x| x.tpl.is_some_and(|t| t.name.starts_with("ドロップ 2")))
            .map(|x| x.bars)
            .sum::<u32>()
            >= 32;
        let switched2 = d2.iter().any(|x| x.len() > 1 || x.iter().any(|&k| k > 0));
        if long2 != switched2 {
            bad.push(format!(
                "{seed}: 32 小節のドロップ 2 {long2}・切り替え {switched2}"
            ));
        }
        if long2 && d1 == d2 {
            bad.push(format!("{seed}: ドロップ 2 の前半の型がドロップ 1 と同じ"));
        }
        d2s += long2 as u32;
        // 切り替えの単位: 2 拍の区切りの中で音色が変わらず、隣の 2 拍で変わる所があれば 2 拍、無ければ 1 小節
        let two = d1
            .chunks(2)
            .any(|w| w.len() == 2 && w[0] != w[1] && !w[0].is_empty() && !w[1].is_empty());
        *units
            .entry(if two { "2 拍" } else { "1 小節" })
            .or_insert(0) += 1;
    }
    println!("型 1 {songs}/30 曲、切り替えの単位 {units:?}、ドロップ 2 の前半も切り替える曲 {d2s}");
    if songs < 15 || units.len() < 2 || d2s == 0 {
        bad.push(format!("型 1 {songs} 曲・単位 {units:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
