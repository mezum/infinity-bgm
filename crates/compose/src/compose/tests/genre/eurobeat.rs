//! eurobeat 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::parts::orch_chop;
use crate::compose::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const LIMITS: Limits = Limits {
    minor_max: 0.8,
    // キックのキレ: -7.1 → -8.8、-9.8 → -7.6、255 → 205
    kick: Some((-8.0, -8.6, 225.0)),
    ..Limits::DEFAULT
};

/// ユーロビートの伴奏 (リード以外。docs/sound_design.md「ユーロビート (リード以外)」): キックは硬く短い (頭 200 Hz 以上、
/// −20 dB まで 320 ms 以内)、オープンハットは 16 分 1 つで切れる (150 ms 以内)、ベースは FM が 2 割以上 (6 系統のうち
/// 定番の FM だけ 2 倍の重み。docs/genres/eurobeat.md 6 章) で 8 分を短く切る (1 発が −20 dB まで 700 ms 以内)、ブラスのヒットは立ち上がり 10.5 ms 以内 (揺れ物込み。平均は 6.6 ms)
#[test]
fn eurobeat_backing_sound() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let mut fm = 0;
    for &seed in &seeds {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let is_fm = synth_name(&s, "bass").as_deref() == Some("FmBass");
        fm += is_fm as usize;
        let pcm = |t: &str, text: &str, f: Follow, o: i32| solo_pcm(&s, t, text, f, o).unwrap();
        if is_fm {
            let b = hit_feats(&pcm("bass", "1:8 .:8 .:4 .:2 | .:1", Follow::Root, -2));
            if b.t20_ms > 700.0 {
                bad.push(format!("{seed} FM ベースの -20 dB {} ms", b.t20_ms));
            }
        }
        let br = hit_feats(&pcm("chords", "[1 3 5]:4 .:4 .:2 | .:1", Follow::Chord, 0));
        if br.attack_ms > 10.5 {
            bad.push(format!("{seed} ブラスの立ち上がり {} ms", br.attack_ms));
        }
        if seed != seeds[0] {
            continue;
        }
        let one = |t: &str| hit_feats(&pcm(t, "x:1 | .:1", Follow::None, 0));
        let (k, o) = (one("kick"), one("ohat"));
        println!("kick {k:?}\nohat {o:?}\nbrass {br:?}");
        if k.f0[0] < 200.0 || k.t20_ms > 320.0 {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
        if o.t20_ms > 150.0 {
            bad.push(format!("オープンハット {} ms", o.t20_ms));
        }
    }
    println!("FM ベース {fm} / {}", seeds.len());
    if fm * 5 < seeds.len() {
        bad.push(format!("FM ベース {fm}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーロビートの形 (25 曲): サビ・リフのハットは C C O - の基本形、ベースは 8 分のオクターブが主で、裏打ち・ギャロップ・
/// 16 分のオクターブも使う (サビ・リフと A メロの割合は `eurobeat_spec`)、
/// リフは 16 分主体、サビも長い音を同じ高さの連打にして 16 分主体 (鳴っている粒の 8 割以上。docs/melody.md 6.12)、リードは既定の厚いリード (euro_thick_lead) が多数で、
/// 従来のシンセリフ用 (euro_hyper_saw) ほかも使う
#[test]
fn eurobeat_shape() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..120).collect();
    let r = euro_shape(&seeds);
    let b = |k: &str| r.bass.get(k).copied().unwrap_or(0.0);
    let thick = r.lead.get("EuroThickLead").copied().unwrap_or(0);
    let hyper = r.lead.get("EuroHyperSaw").copied().unwrap_or(0);
    let others = seeds.len() - thick;
    let checks = [
        ("ハットの基本形", r.hat_basic >= 0.9),
        (
            "ベースの型",
            b("bass_oct") >= 0.3
                && b("bass_off") > 0.1
                && b("bass_gallop") > 0.0
                && b("bass_oct16") > 0.0,
        ),
        (
            "リフの 16 分",
            r.riff_len.get("16 分").copied().unwrap_or(0.0) >= 0.75,
        ),
        // 16 分に付点を混ぜる (docs/genres/eurobeat.md 8.8・8.9。全部を刻んでいた頃は 0.8 以上、8.8 の後 0.76、8.9 の後 0.58)
        ("サビの 16 分", r.sabi16 >= 0.55),
        (
            "厚いリードの使用率",
            thick * 2 > seeds.len() && hyper >= 2 && others >= 5,
        ),
    ];
    let bad: Vec<_> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(
        bad.is_empty(),
        "{bad:?}: hat {:.2} bass {:?} riff {:?} sabi16 {:.2} lead {:?}",
        r.hat_basic,
        r.bass,
        r.riff_len,
        r.sabi16,
        r.lead
    );
}

/// 頭 30 ms の 4〜10 kHz の下限 (dB)。層を組み直す前は −12〜−13 dB
const ORCH_METAL_DB: f64 = -10.5;

/// オケヒの層 (docs/genres/eurobeat.md 7 章): 中域の核の orch に、低域 (`orch_low`)・中域の芯 (`orch_tp`)・高域 (`orch_hi`)・
/// 頭の打撃 (`orch_air`) の 4 層がそろい、どの層も orch と同じ所で鳴る。曲の最初のドロップ頭の 1 発を層だけで描くと、
/// 200 Hz より下が全体の −9 dB 以上 (重さ)、頭 30 ms の 4〜10 kHz が頭 30 ms 全体の ORCH_METAL_DB 以上 (金属的なアタック)
#[test]
fn euro_orch_layers() {
    let layers = ["orch_low", "orch_tp", "orch_hi", "orch_air"];
    let mut bad = vec![];
    for seed in [1, 2, 3] {
        let mut s = generate(Genre::Eurobeat, seed, &Options::default());
        let at = |name: &str| -> Vec<_> {
            s.tracks
                .iter()
                .filter(|t| t.name == name)
                .flat_map(|t| t.clips.iter().filter(|p| p.param.is_none()).map(|p| p.at))
                .collect()
        };
        let want = at("orch");
        for l in layers {
            if at(l) != want {
                bad.push(format!("seed {seed}: {l} の打が orch と違う"));
            }
        }
        let Some(bar) = s
            .tracks
            .iter()
            .filter(|t| t.name == "orch")
            .flat_map(|t| &t.clips)
            .find(|p| p.clip == "fx_orch_hit")
            .map(|p| p.at.bar)
        else {
            continue;
        };
        s.tracks
            .retain(|t| t.name == "orch" || t.name.starts_with("orch_"));
        s.prune_buses();
        for t in &mut s.tracks {
            t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
            t.clips.retain(|p| p.at.bar == bar && p.param.is_none());
        }
        (s.master.fx, s.master.clips) = (vec![], vec![]);
        // マスターのリミッタに当てない (当たると大きさの前後が比べられない)
        s.master.volume = 0.25;
        let pcm = crate::render(&s).unwrap().pcm;
        // 小節の頭の 20 ms 前から (層は頭より最大 10 ms 早く鳴る)
        let st = ((bar - 1) as f64 * 4.0 * 60.0 / s.tempo[0].bpm * 48_000.0) as usize - 960;
        let mono: Vec<f32> = pcm
            .chunks(2)
            .skip(st)
            .take(48_000)
            .map(|f| 0.5 * (f[0] + f[1]))
            .collect();
        let e = |x: &[f32]| {
            x.iter()
                .map(|v| (*v as f64).powi(2))
                .sum::<f64>()
                .max(1e-12)
        };
        let low = 10.0 * (e(&lowpass(&mono, 200.0)) / e(&mono)).log10();
        let on = mono.iter().position(|v| v.abs() > 1e-4).unwrap_or(0);
        let head = &mono[on..(on + 1440).min(mono.len())];
        let metal = 10.0
            * ((e(&lowpass(head, 10_000.0)) - e(&lowpass(head, 4000.0))).max(1e-12) / e(head))
                .log10();
        let db = |x: &[f32]| 10.0 * (e(x) / x.len() as f64).log10();
        println!(
            "seed {seed}: <200 Hz {low:.1} dB / 頭 4〜10 kHz {metal:.1} dB / 頭 30 ms {:.1} dB / ピーク {:.1} dB / RMS {:.1} dB / 立ち上がり {} ms",
            db(head),
            20.0 * mono.iter().fold(0f32, |a, v| a.max(v.abs())).log10(),
            db(&mono),
            hit_feats(&pcm[st * 2..]).attack_ms
        );
        if low < -9.0 {
            bad.push(format!("seed {seed}: <200 Hz {low:.1} dB"));
        }
        if metal < ORCH_METAL_DB {
            bad.push(format!("seed {seed}: 頭 4〜10 kHz {metal:.1} dB"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// オケヒの層の発音のずれ (`eurobeat::ORCH_LAYERS`): 層の打は芯の打のそばで同じ和音を鳴らし、ずれは中域・高域が ±10 ms、
/// 低域が ±3 ms、頭の打撃は 0。同じずれが続かず、曲の頭より前に出ず、同じ seed で同じ
#[test]
fn euro_orch_spread() {
    // (拍, 鳴る音)。`chord_hits` は 2 音以上だけなので、1 音の打は `expand` で足す
    let onsets = |s: &Score, t: &str| -> Vec<(f64, Vec<i32>)> {
        let mut v: Vec<_> = stats::chord_hits(s, t)
            .into_iter()
            .map(|(b, _, v)| (b, v))
            .collect();
        for e in stats::expand(s, t) {
            if v.iter().all(|x| x.0 != e.beat) {
                v.push((e.beat, vec![e.midi]));
            }
        }
        v.sort_by(|x, y| x.0.total_cmp(&y.0));
        v
    };
    for seed in 1..=20 {
        let song = || generate(Genre::Eurobeat, seed, &Options::default());
        let (s, again) = (song(), song());
        let ms = 60_000.0 / s.tempo[0].bpm;
        let core = onsets(&s, "orch");
        for (name, max) in [
            ("orch_low", 3.0),
            ("orch_tp", 10.0),
            ("orch_hi", 10.0),
            ("orch_air", 0.0),
        ] {
            let l = onsets(&s, name);
            assert_eq!(l, onsets(&again, name), "seed {seed} {name}");
            let d: Vec<f64> = l
                .iter()
                .map(|(b, v)| {
                    // いちばん近い芯の打。層の音は芯の和音の音 (オクターブ違い)
                    let c = core
                        .iter()
                        .min_by(|x, y| (x.0 - b).abs().total_cmp(&(y.0 - b).abs()))
                        .unwrap();
                    assert!(
                        v.iter()
                            .all(|n| c.1.iter().any(|m| (n - m).rem_euclid(12) == 0)),
                        "seed {seed} {name}: {b} 拍の和音が芯と違う"
                    );
                    assert!(*b >= 0.0);
                    (b - c.0) * ms
                })
                .collect();
            assert!(
                d.iter().all(|x| x.abs() <= max + 1e-6),
                "seed {seed} {name}: {d:?}"
            );
            if max > 0.0 && d.len() > 1 {
                let same = d.windows(2).filter(|w| w[0] == w[1]).count();
                assert!(same * 10 <= d.len(), "seed {seed} {name}: {d:?}");
                assert!(d.iter().any(|x| *x > 0.0) && d.iter().any(|x| *x < 0.0));
            }
        }
    }
}

/// サビ・リフの 4 小節ごとのオケヒの合いの手 (`transition::orch_calls`。docs/sound_design.md「オーケストラヒット」) の 30 曲:
/// サビ (ドロップ)・リフの 4 小節の塊のうち、4 小節目に合いの手 (この合いの手か変わり目の合いの手) がある割合が 0.55〜0.85、
/// 合いの手は塊の 4 小節目の 3・4 拍目と次の小節の頭だけで鳴り (頭の 1 発を付けないのは次の小節の頭に既にオケヒがあるとき)、
/// A メロ・B メロ・ブレイクなどの中には置かず、主旋律・リフと半音でぶつかる音が 0。
/// 合いの手の 2〜4 割は 16 分の歯抜けの刻み (`parts::orch_chop::vary_calls`)。`--nocapture` で割合・形を出す
#[test]
fn eurobeat_orch_calls() {
    use crate::score::Token;
    let prefix = transition::ORCH_CALL_PREFIX;
    let mut bad = vec![];
    let (mut blocks, mut calls, mut fills, mut thinned) = (0, 0, 0, 0);
    let mut shapes: BTreeMap<String, usize> = BTreeMap::new();
    let mut chops = 0;
    for seed in 1..=30 {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let mut motifs = BTreeSet::new();
        let mut last_chop = false;
        let gate = stats::chord_hits(&s, "orch_gate");
        let p = plan_for(Genre::Eurobeat.def(), seed, &Options::default());
        let orch: Vec<_> = s
            .tracks
            .iter()
            .filter(|t| t.name == "orch")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none())
            .collect();
        let at = |bar: u32, pre: &str| {
            orch.iter()
                .any(|c| c.at == Pos::bar(bar) && c.clip.starts_with(pre))
        };
        for sec in p
            .secs
            .iter()
            .filter(|x| matches!(x.part, Part::Drop | Part::Riff))
        {
            for k in (sec.at..sec.end())
                .step_by(4)
                .filter(|k| k + 4 <= sec.end())
            {
                blocks += 1;
                if at(k + 3, prefix) {
                    calls += 1;
                } else if at(k + 3, "fx_orch_fill") {
                    fills += 1;
                }
            }
        }
        for c in orch.iter().filter(|c| c.clip.starts_with(prefix)) {
            *shapes
                .entry(c.clip.split("_q").next().unwrap().to_string())
                .or_default() += 1;
            thinned += c.clip.contains("_q") as usize;
            let q = c.at.bar;
            let sec = p.secs.iter().rfind(|x| x.at <= q).unwrap();
            if !matches!(sec.part, Part::Drop | Part::Riff)
                || (q - sec.at) % 4 != 3
                || c.at.beat != 1.0
            {
                bad.push(format!(
                    "{seed}: {q} 小節 ({:?}) は塊の 4 小節目でない",
                    sec.part
                ));
            }
            // サビの 4・12 小節目は、主旋律がつながない方 (`call_end`) だけ
            let k = (q - sec.at) % 16;
            if sec.part == Part::Drop && k % 8 == 3 && !transition::call_end(&p).contains(&k) {
                bad.push(format!(
                    "{seed}: {q} 小節の合いの手が主旋律のつなぐ区切りにある"
                ));
            }
            // 刻み: 続かず、フィル・返し・キックのリズム変化のある小節に無く、残響は打の 0.25 拍後 (次の頭の 1 発は 0.75 拍後) に切る
            let chop = orch_chop::is_chop(&c.clip);
            if chop {
                chops += 1;
                let b0 = beat_of(c.at);
                let clash = s.tracks.iter().any(|t| {
                    t.clips.iter().any(|x| {
                        let a = beat_of(x.at);
                        let e = a + s.clips[&x.clip].body_len() * x.loops as f64;
                        let fill = x.clip.starts_with("fill")
                            && !matches!(t.name.as_str(), "bass" | "sub");
                        x.param.is_none()
                            && a < b0 + 4.0
                            && e > b0
                            && (fill || t.name == "kick" && x.clip.starts_with("acc_"))
                    })
                });
                if last_chop || clash {
                    bad.push(format!(
                        "{seed}: {q} 小節の刻み (続く {last_chop}・重なる {clash})"
                    ));
                }
                let hits = stats::chord_hits(&s, "orch");
                let own = c.clip.contains("_hit");
                for h in hits
                    .iter()
                    .filter(|h| (b0..b0 + 4.0).contains(&h.0) || own && h.0 == b0 + 4.0)
                {
                    let after = if h.0 == b0 + 4.0 { 0.75 } else { 0.25 };
                    if !gate.iter().any(|x| (x.0 - h.0 - after).abs() < 1e-6) {
                        bad.push(format!("{seed}: {q} 小節の打 {} の残響の鍵が無い", h.0));
                    }
                }
            }
            last_chop = chop;
            let mut at16 = vec![];
            let mut b = 0.0;
            let mut heads = 0;
            for t in &s.clips[&c.clip].notes.as_ref().unwrap().0 {
                match t {
                    Token::Rest { dur } => b += dur,
                    Token::Note { dur, .. } => {
                        if b == 4.0 {
                            heads += 1;
                        } else if !(2.0..4.0).contains(&b) {
                            bad.push(format!("{seed}: {q} 小節 {}: {b} 拍目の打", c.clip));
                        }
                        if b < 4.0 {
                            at16.push(((b - 2.0) * 4.0).round() as i32);
                        }
                        b += dur;
                    }
                    Token::Bar => {}
                }
            }
            if chop && !c.clip.contains("_q") {
                motifs.insert(at16);
            }
            if heads == 0 && !at(q + 1, "") {
                bad.push(format!("{seed}: {q} 小節の次の頭の 1 発が無い"));
            }
        }
        // 型は曲に 1 つ (変わり目の刻みとも同じ)
        for c in orch
            .iter()
            .filter(|c| c.clip.starts_with(orch_chop::PREFIX))
        {
            let b0 = beat_of(c.at) + if c.clip.contains("_front") { 0.0 } else { 2.0 };
            let hits = stats::chord_hits(&s, "orch");
            let on = hits.iter().filter(|h| (b0..b0 + 2.0).contains(&h.0));
            motifs.insert(on.map(|h| ((h.0 - b0) * 4.0).round() as i32).collect());
        }
        if motifs.len() > 1 {
            bad.push(format!("{seed}: 刻みの型が 2 つ以上 {motifs:?}"));
        }
        for (i, notes) in transition::orch_call_rubs(&s) {
            bad.push(format!(
                "{seed}: {} 小節の合いの手の {notes:?} 番目が主旋律と半音でぶつかる",
                orch[i].at.bar
            ));
        }
    }
    let rate = (calls + fills) as f64 / blocks as f64;
    println!(
        "塊 {blocks}・合いの手 {calls} (うち半音の音を抜いたもの {thinned})・変わり目の合いの手 {fills}・割合 {rate:.2}・刻み {chops} / 形 {shapes:?}"
    );
    let chop = chops as f64 / calls as f64;
    if !(0.2..=0.4).contains(&chop) {
        bad.push(format!("刻みの割合 {chop:.2}"));
    }
    if !(0.55..=0.85).contains(&rate) {
        bad.push(format!("割合 {rate:.2}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合 (docs/genres/eurobeat.md 1 章) の 30 曲。同じ seed の happy-hardcore・big-room (いま動いていない隣のジャンル) と
/// 同じ指標で比べる: 歌もの (B メロ → サビ) が 2 周以上ある、最後のサビの頭で転調する曲は 2〜5 割、サビ (シンセリフを除く) は頭から主旋律が
/// 鳴る (歌の旋律をリードが担う)。ユーロビートだけ: 1 回目のサビの後にシンセリフが続き、そのリフはサビと同じ進行 (度数で 6/8 小節以上)、
/// 短調が多数、150〜160 BPM。`--nocapture` で値を出す
#[test]
fn eurobeat_source() {
    use crate::score::SectionKind;
    let n = 30;
    let mut rows = vec![];
    for g in [Genre::Eurobeat, Genre::HappyHardcore, Genre::Bigroom] {
        let (mut cycles2, mut lift, mut heads, mut drops) = (0, 0, 0, 0);
        let (mut riff_after, mut sabi_mid, mut same_prog, mut minor, mut bpm_ok) = (0, 0, 0, 0, 0);
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            let secs = &s.sections;
            let is_riff = |x: &crate::score::Section| x.name.starts_with("synth riff");
            let sabi: Vec<_> = secs
                .iter()
                .filter(|x| x.kind == SectionKind::Drop && !is_riff(x))
                .collect();
            let cycles = secs
                .windows(2)
                .filter(|w| w[0].kind == SectionKind::Build && w[1].kind == SectionKind::Drop)
                .count();
            cycles2 += (cycles >= 2) as usize;
            if let Some(last) = sabi.last() {
                lift += s
                    .key
                    .iter()
                    .any(|k| k.at.bar == last.at && k.at.beat == 1.0)
                    as usize;
            }
            let lead = stats::expand(&s, "lead");
            for x in &sabi {
                drops += 1;
                let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + 1) as f64 * 4.0);
                heads += lead.iter().any(|v| v.beat >= a && v.beat < e) as usize;
            }
            minor += matches!(s.key[0].scale, crate::score::Scale::Minor) as usize;
            bpm_ok += (150.0..=160.0).contains(&s.tempo[0].bpm) as usize;
            // サビの後のシンセリフとその進行 (度数と変化記号だけ。転回形・オクターブは見ない)
            let mut bars: Vec<Vec<(i32, i32)>> = vec![vec![]; s.bars as usize + 2];
            for c in &s.chords {
                for (i, b) in c.prog.0.iter().enumerate() {
                    if let Some(x) = bars.get_mut(c.at as usize + i) {
                        *x = b.iter().map(|c| (c.degree, c.acc)).collect();
                    }
                }
            }
            // 1 回目のサビ (2 回目の後はブリッジ・落ちサビに進む曲がある)
            if let Some((i, x)) = secs
                .iter()
                .enumerate()
                .find(|(_, x)| Some(x) == sabi.first())
                .filter(|_| sabi.len() > 1)
            {
                sabi_mid += 1;
                if let Some(r) = secs.get(i + 1).filter(|r| is_riff(r)) {
                    riff_after += 1;
                    let k = (0..8)
                        .filter(|&j| bars[(x.at + j) as usize] == bars[(r.at + j) as usize])
                        .count();
                    same_prog += (k >= 6) as usize;
                }
            }
        }
        let f = |a: usize, b: usize| a as f64 / b.max(1) as f64;
        let row = (
            f(cycles2, n as usize),
            f(lift, n as usize),
            f(heads, drops),
            f(riff_after, sabi_mid),
            f(same_prog, riff_after),
            f(minor, n as usize),
            f(bpm_ok, n as usize),
        );
        println!(
            "{g:?}: 歌もの 2 周以上 {:.2}・最後のサビの頭で転調 {:.2}・サビの頭に主旋律 {:.2}・サビの後のリフ {:.2}・リフがサビと同じ進行 {:.2}・短調 {:.2}・150〜160 BPM {:.2}",
            row.0, row.1, row.2, row.3, row.4, row.5, row.6
        );
        rows.push(row);
    }
    let (e, others) = (rows[0], &rows[1..]);
    let mut bad = vec![];
    // happy-hardcore も歌もの型でサビの頭から主旋律が鳴る (同じ値でよい)。big-room より多い (big-room の構成の雛形が
    // ビルド → ドロップを 2 回宣言していれば比べない。docs/form_per_genre.md 11 章)
    let two_cycles = Genre::Bigroom.def().form_templates.iter().all(|t| {
        t.secs
            .windows(2)
            .filter(|w| w[0].part == Part::Build && w[1].part == Part::Drop)
            .count()
            >= 2
    });
    if e.0 < 0.9 || (others[1].0 >= e.0 && !two_cycles) {
        bad.push("歌もの (B メロ → サビ) の 2 周");
    }
    // 最後のサビの転調は 3〜4 割の曲だけ (ユーザーの仕様。docs/genres/eurobeat.md 2 章。`eurobeat_spec` でも見る)
    if !(0.2..=0.5).contains(&e.1) {
        bad.push("最後のサビの転調");
    }
    if e.2 < 0.95 || others[1].2 >= e.2 {
        bad.push("サビの頭の主旋律");
    }
    if e.3 < 0.8 || e.4 < 0.7 {
        bad.push("サビの後のシンセリフとその進行");
    }
    if !(0.55..=0.85).contains(&e.5) || e.6 < 1.0 {
        bad.push("短調の割合・テンポ");
    }
    assert!(bad.is_empty(), "{bad:?}: {rows:?}");
}

/// ユーザーの仕様 (docs/genres/eurobeat.md 2・3 章、回答 5・6 通目) の 100 曲:
/// - シンセリフはどのリフの区間 (イントロの後・サビの後) も同じ旋律 (区間の頭と最後の 1 拍の繋ぎを除く)
/// - サビ・シンセリフのベースは、8 分のオクターブ 4〜6 割、16 分のオクターブ / ギャロップ 2.5〜4.5 割、裏打ち 0.07〜0.23。
///   A メロは裏打ちが主 (5 割以上)
/// - 最後のサビの上げる転調は 2.5〜4.5 割の曲だけで、幅は +1 か +2 半音だけ
/// - 最後のサビの直前のキメは、転調する曲は全部、転調しない曲は 3〜7 割
///
/// `--nocapture` で値を出す
#[test]
fn eurobeat_spec() {
    use crate::compose::harmony::ModKind;
    let n = 100;
    let mut bad = vec![];
    let (mut drop_bars, mut amelo_bars): (BTreeMap<String, f64>, BTreeMap<String, f64>) =
        Default::default();
    let (mut lifts, mut semis, mut riff_same) = (0, BTreeMap::<i32, usize>::new(), 0);
    let (mut lift_kime, mut plain_kime) = ((0, 0), (0, 0));
    for seed in 1..=n {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let p = plan_for(Genre::Eurobeat.def(), seed, &Options::default());
        let sec_at = |bar: u32| p.secs.iter().rfind(|x| x.at <= bar).unwrap();
        // リフの旋律: リフの区間ごとの (区間の頭からの拍, その時点の主音からの半音) の並びが、どの区間も同じ
        // (アウトロは除く。転調の後は主音からの高さで比べる)。区間の頭の 1 拍 (前の区間からの繋ぎで音を寄せる) と最後の
        // 1 拍 (次の区間への弱起) は除く
        let riff = stats::expand_hits(&s, "riff");
        let root_at = |beat: f64| {
            s.key
                .iter()
                .rfind(|k| (k.at.bar - 1) as f64 * 4.0 <= beat + 1e-6)
                .map_or(0, |k| k.root.midi)
        };
        let lines: Vec<Vec<(i64, i32)>> = p
            .secs
            .iter()
            .filter(|x| x.part == Part::Riff)
            .map(|x| {
                let (a, e) = ((x.at - 1) as f64 * 4.0, (x.end() - 1) as f64 * 4.0);
                riff.iter()
                    .filter(|v| v.beat >= a + 1.0 - 1e-6 && v.beat < e - 1.0 - 1e-6)
                    .map(|v| {
                        (
                            ((v.beat - a) * 4.0).round() as i64,
                            v.midi - root_at(v.beat),
                        )
                    })
                    .collect()
            })
            .collect();
        // 同じ位置で高さが食い違う音が無い (ギャップ・キメで抜けた音はよい)
        let mut at: BTreeMap<i64, i32> = BTreeMap::new();
        let mut same = lines.len() >= 2;
        for &(k, m) in lines.iter().flatten() {
            same &= *at.entry(k).or_insert(m) == m;
        }
        riff_same += same as usize;
        if !same {
            println!("{seed}: リフの旋律が区間で違う {lines:?}");
        }
        let bass = s.tracks.iter().find(|t| t.name == "bass").unwrap();
        for c in bass.clips.iter().filter(|c| c.param.is_none()) {
            if c.clip.starts_with("fill_") {
                continue;
            }
            let name = c
                .clip
                .trim_end_matches("_f")
                .trim_end_matches("_setup")
                .to_string();
            let bars = c.loops as f64 * s.clips[&c.clip].body_len() / 4.0;
            match sec_at(c.at.bar).part {
                Part::Drop | Part::Riff => *drop_bars.entry(name).or_default() += bars,
                Part::AMelo => *amelo_bars.entry(name).or_default() += bars,
                _ => {}
            }
        }
        let mut lifted = false;
        for m in p.mods.iter().filter(|m| m.kind == ModKind::Lift) {
            lifts += 1;
            lifted = true;
            *semis.entry(p.key_off(m.bar)).or_default() += 1;
        }
        // 最後のサビの直前のキメ: 転調する曲は全部、しない曲は半分ほど
        let last = p.secs.iter().rfind(|x| x.part == Part::Drop).unwrap();
        let kimed = p.kime == Some(last.at - 1);
        if p.kime.is_some() && !kimed {
            bad.push(format!("{seed}: キメが最後のサビの直前でない"));
        }
        if lifted {
            lift_kime.0 += kimed as usize;
            lift_kime.1 += 1;
        } else {
            plain_kime.0 += kimed as usize;
            plain_kime.1 += 1;
        }
    }
    let share = |m: &BTreeMap<String, f64>, ks: &[&str]| {
        ks.iter()
            .map(|k| m.get(*k).copied().unwrap_or(0.0))
            .sum::<f64>()
            / m.values().sum::<f64>()
    };
    let oct8 = share(&drop_bars, &["bass_oct"]);
    let oct16 = share(&drop_bars, &["bass_gallop", "bass_oct16"]);
    let off = share(&drop_bars, &["bass_off"]);
    let a_off = share(&amelo_bars, &["bass_off"]);
    let lift = lifts as f64 / n as f64;
    println!("リフが区間で同じ旋律 {riff_same} / {n}");
    if riff_same < n as usize {
        bad.push(format!(
            "リフの旋律が区間で違う曲 {}",
            n as usize - riff_same
        ));
    }
    println!(
        "サビ・リフのベース: 8 分のオクターブ {oct8:.2}・16 分のオクターブ / ギャロップ {oct16:.2}・裏打ち {off:.2} {drop_bars:?}\nA メロ: 裏打ち {a_off:.2} {amelo_bars:?}\n上げる転調 {lift:.2} {semis:?}"
    );
    // 仕様 (回答 6): 8 分のオクターブ 5 割・16 分のオクターブ / ギャロップ 3.5 割・裏打ち 1.5 割 (100 曲の見本のぶれを見込む)
    if !(0.4..=0.6).contains(&oct8)
        || !(0.25..=0.45).contains(&oct16)
        || !(0.07..=0.23).contains(&off)
    {
        bad.push(format!(
            "サビ・リフのベース: 8 分のオクターブ {oct8:.2}・16 分 / ギャロップ {oct16:.2}・裏打ち {off:.2}"
        ));
    }
    if a_off < 0.5 {
        bad.push(format!("A メロの裏打ち {a_off:.2}"));
    }
    let plain = plain_kime.0 as f64 / plain_kime.1 as f64;
    println!("キメ: 転調する曲 {lift_kime:?}・しない曲 {plain_kime:?} ({plain:.2})");
    if lift_kime.0 < lift_kime.1 || !(0.3..=0.7).contains(&plain) {
        bad.push(format!(
            "最後のサビの前のキメ: 転調する曲 {lift_kime:?}・しない曲 {plain:.2}"
        ));
    }
    if !(0.25..=0.45).contains(&lift) || semis.keys().any(|k| !matches!(k, 1 | 2)) {
        bad.push(format!("上げる転調 {lift:.2} {semis:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーザーの回答 7 通目 (docs/genres/eurobeat.md 4 章、200 曲): 最後のサビの前のキメは 3 つの型 (3+3+2 の打ち込み・
/// 全休止・タム回し) から曲ごとに選び、どれも出て偏りすぎない (どれも 2〜5 割)。全休止は最後の 1〜2 拍 (ドロップ直前の
/// 全体の無音は最長 2 拍)、タム回しはその小節にスネアが無くタムが鳴る。`--nocapture` で値を出す
#[test]
fn eurobeat_answers() {
    use crate::compose::Kime;
    let n = 200;
    let (mut kinds, mut bad) = ([0u32; 3], vec![]);
    for seed in 1..=n {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let p = plan_for(Genre::Eurobeat.def(), seed, &Options::default());
        let Some(k) = p.kime else { continue };
        let on = |name: &str| {
            stats::expand(&s, name)
                .iter()
                .any(|e| (e.beat / 4.0) as u32 + 1 == k)
        };
        let clip_at = |name: &str, clip: &str| {
            s.tracks
                .iter()
                .filter(|t| t.name == name)
                .flat_map(|t| &t.clips)
                .any(|c| c.param.is_none() && c.at.bar == k && c.clip == clip)
        };
        // キメの小節の入力ゲインを閉じている長さ (拍)
        let closed: Vec<f64> = s
            .tracks
            .iter()
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.as_deref() == Some("input") && c.at.bar == k)
            .filter(|c| c.clip != "gap_fill_cut")
            .filter_map(|c| {
                let pts = &s.clips[&c.clip].env.as_ref()?.0;
                let a = pts.iter().find(|p| p.1 == 0.0)?.0;
                let e = pts.iter().rfind(|p| p.1 == 0.0)?.0;
                Some(e - a)
            })
            .collect();
        let rest = closed.iter().copied().fold(0.0, f64::max);
        match p.kime_kind {
            Kime::Hits => {
                kinds[0] += 1;
                if !clip_at("kick", "kime") || !clip_at("pad", "chord_kime") || rest > 0.0 {
                    bad.push(format!("{seed}: 3+3+2 の型"));
                }
            }
            Kime::Rest(b) => {
                kinds[1] += 1;
                if !clip_at("kick", "hold_kime")
                    || !(0.9..=2.0).contains(&rest)
                    || rest > b as f64 + 1e-6
                {
                    bad.push(format!("{seed}: 全休止 {b} 拍 (閉じた長さ {rest})"));
                }
            }
            Kime::Toms => {
                kinds[2] += 1;
                if !on("toms") || on("snare") || rest > 0.0 {
                    bad.push(format!(
                        "{seed}: タム回し {} {} {rest}",
                        on("toms"),
                        on("snare")
                    ));
                }
            }
        }
    }
    let all = kinds.iter().sum::<u32>();
    println!("キメの型 (3+3+2・全休止・タム回し) {kinds:?} / {all}");
    if kinds
        .iter()
        .any(|&c| !(0.2..=0.5).contains(&(c as f64 / all as f64)))
    {
        bad.push(format!("型の割合 {kinds:?} / {all}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// リード・ベースの系統 (docs/genres/eurobeat.md 6 章) の 40 曲: A・B メロの主旋律 (`vox`。8.7 でサビの芯から移した) と
/// ベースの系統がそれぞれ 6 つ以上出る、
/// 系統ごとの同じフレーズのソロ (残響・ディレイを外す) の RMS が今までの音 (厚いリード・オクターブのベース) と ±1.5 dB (今までの FM のベースは除く)、
/// 歪みは全部 4 倍のオーバーサンプリング、マスターは先読みのリミッタ。`--nocapture` で系統ごとの数と差を出す
#[test]
fn eurobeat_sound_families() {
    use crate::compose::internals::sound::lead_layers::sig;
    use crate::fx::FxSpec;
    let mut bad = vec![];
    // 系統 → (曲数, 最初の曲)
    let mut leads: BTreeMap<String, (usize, Score)> = BTreeMap::new();
    let mut basses = leads.clone();
    // サビの芯 (`lead`) の候補: 重ねる波形・その高さ・変調の数で見分ける
    let mut cores: BTreeMap<String, usize> = BTreeMap::new();
    for seed in 1..=40 {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let inst = |t: &str| &s.tracks.iter().find(|x| x.name == t).unwrap().inst;
        leads.entry(sig(inst("vox"))).or_insert((0, s.clone())).0 += 1;
        basses.entry(sig(inst("bass"))).or_insert((0, s.clone())).0 += 1;
        if let Instrument::Synth(p) = inst("lead") {
            let key = format!("{:?} {:+} 変調 {}", p.osc2, p.osc2_pitch, p.mods.len());
            *cores.entry(key).or_default() += 1;
        }
        // 歪みの 4 倍は空気の層だけ、主旋律のシンセは内側 4 倍 (docs/sound_baseline.md「発振器の折り返し」)
        let raw = s.tracks.iter().any(|t| {
            t.fx.iter()
                .any(|f| matches!(f, FxSpec::Drive(d) if d.oversample != (t.name == "lead_air")))
                || matches!(&t.inst, Instrument::Synth(p) if t.name == "lead" && !p.oversample)
        });
        if raw || !s.master.lookahead {
            bad.push(format!("{seed}: oversample か lookahead が無い"));
        }
    }
    println!("サビの芯 {cores:?}");
    if cores.len() != 4 {
        bad.push(format!("サビの芯 {cores:?}"));
    }
    let level = |s: &Score, t: &str, text: &str, oct: i32| {
        let mut s = s.clone();
        for x in s.tracks.iter_mut().filter(|x| x.name == t) {
            x.fx.retain(|f| !matches!(f, FxSpec::Reverb(_) | FxSpec::Delay(_)));
        }
        rms_db(&solo_pcm(&s, t, text, Follow::None, oct).unwrap())
    };
    for (name, fams, base, t, text, oct) in [
        ("リード", &leads, "EuroThickLead", "vox", LEAD_PHRASE, 0),
        (
            "ベース",
            &basses,
            "EuroBass",
            "bass",
            "1:8 1' 1 1' 1 1' 1 1' | 1:8 1' 1 1' 1 1' 1 1'",
            -2,
        ),
    ] {
        let Some(b) = fams.iter().find(|x| x.0.starts_with(base)).map(|x| x.1) else {
            bad.push(format!("{name}: 今までの音 {base} が無い"));
            continue;
        };
        let b = level(&b.1, t, text, oct);
        for (k, (n, s)) in fams {
            let d = level(s, t, text, oct) - b;
            println!("{name} {k}: {n} 曲、RMS {d:+.1} dB");
            // FM のベースは今までの音量のまま (オクターブより大きい)
            if d.abs() > 1.5 && !k.starts_with("FmBass") {
                bad.push(format!("{name} {k}: RMS {d:+.1} dB"));
            }
        }
        if fams.len() < 6 {
            bad.push(format!("{name}の系統 {}", fams.len()));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// B メロのアルペジオ (docs/genres/eurobeat.md 8.8): どの B メロにも `arp` があり、16 分の密度 (1 小節 12 音以上) で、
/// 中央値が B メロの主旋律 (`vox`) の中央値より 5 半音以上上
#[test]
fn eurobeat_b_arp() {
    use crate::compose::internals::stats::expand_hits;
    let med = |mut v: Vec<i32>| {
        v.sort();
        v.get(v.len() / 2).copied()
    };
    let mut bad = vec![];
    for seed in 1..=10u64 {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let (arp, vox) = (expand_hits(&s, "arp"), expand_hits(&s, "vox"));
        for x in s.sections.iter().filter(|x| sec_label(&x.name) == "B melo") {
            let r = (x.at - 1) as f64 * 4.0..(x.at + x.bars - 1) as f64 * 4.0;
            let inside = |e: &[crate::compose::internals::stats::Ev]| -> Vec<i32> {
                e.iter()
                    .filter(|e| r.contains(&e.beat))
                    .map(|e| e.midi)
                    .collect()
            };
            let a = inside(&arp);
            let per_bar = a.len() as f64 / x.bars as f64;
            match (med(a), med(inside(&vox))) {
                (Some(ma), Some(mv)) if per_bar >= 12.0 && ma >= mv + 5 => {}
                (ma, mv) => bad.push(format!(
                    "seed {seed} {}: {per_bar:.1} 音/小節、中央値 アルペジオ {ma:?} / 主旋律 {mv:?}",
                    x.name
                )),
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 主旋律のリズム (docs/genres/eurobeat.md 8.8・8.9): A メロ・B メロ (`vox`)・サビ (`lead`) の 10 曲で、打の間隔 (次の打まで)
/// を数える。曲ごとに A メロとサビで付点 8 分 + 16 分が 1 回以上、どの区間も 4 分以上の間隔が 1 回以上。10 曲の合計で、
/// 16 分の割合が `SIXTEENTH` の範囲、16 分で続く 2 打のうち同じ高さの割合が `MAX_SAME` 以下、サビの 2 小節ごとの発音の
/// 位置の型が同じ区間の前の 2 小節のどれかと同じ割合 (動機の繰り返し) が `MIN_MOTIF` 以上 (曲ごとは刻める音の数で振れる)。
/// 手本のサブリフ (`riff`) は 16 分 0.69・8 分 0.30・同じ高さ 0.13。8.8 の後 (A メロは 8 分だけ、B メロは伸ばすだけ) は
/// A メロの 16 分 0.06・B メロ 0、8.8 の前 (全部を刻んでいた) はサビの同じ高さ 0.5 前後
#[test]
fn eurobeat_melody_rhythm() {
    use crate::compose::internals::stats::{Ev, expand_hits};
    const MAX_SAME: f64 = 0.35;
    const MIN_MOTIF: f64 = 0.3;
    let sixteenth = |lab: &str| match lab {
        "A melo" => (0.25, 0.5),
        "B melo" => (0.1, 0.4),
        _ => (0.45, 0.75),
    };
    let mut bad = vec![];
    let songs: Vec<_> = (1..=10u64)
        .map(|seed| (seed, generate(Genre::Eurobeat, seed, &Options::default())))
        .collect();
    for (lab, track) in [("A melo", "vox"), ("B melo", "vox"), ("sabi", "lead")] {
        let (mut n, mut six, mut pairs, mut same, mut units, mut rep) = (0, 0, 0, 0, 0, 0);
        for (seed, s) in &songs {
            let hits = expand_hits(s, track);
            let (mut dot, mut long) = (0, 0);
            for x in s.sections.iter().filter(|x| sec_label(&x.name) == lab) {
                let a = (x.at - 1) as f64 * 4.0;
                let r = a..a + x.bars as f64 * 4.0;
                let h: Vec<&Ev> = hits.iter().filter(|e| r.contains(&e.beat)).collect();
                let ioi: Vec<f64> = h.windows(2).map(|w| w[1].beat - w[0].beat).collect();
                n += ioi.len();
                six += ioi.iter().filter(|&&d| d < 0.26).count();
                long += ioi.iter().filter(|&&d| d > 0.99).count();
                dot += ioi
                    .windows(2)
                    .filter(|w| (w[0] - 0.75).abs() < 0.01 && (w[1] - 0.25).abs() < 0.01)
                    .count();
                for w in h.windows(2).filter(|w| w[1].beat - w[0].beat < 0.26) {
                    pairs += 1;
                    same += (w[0].midi == w[1].midi) as usize;
                }
                let mut seen: Vec<BTreeSet<i64>> = vec![];
                for k in 0..x.bars / 2 {
                    let b = a + k as f64 * 8.0;
                    let on: BTreeSet<i64> = h
                        .iter()
                        .filter(|e| e.beat >= b && e.beat < b + 8.0)
                        .map(|e| ((e.beat - b) * 4.0).round() as i64)
                        .collect();
                    if k > 0 {
                        units += 1;
                        rep += seen.contains(&on) as usize;
                    }
                    seen.push(on);
                }
            }
            if (lab != "B melo" && dot == 0) || long == 0 {
                bad.push(format!("seed {seed} {lab}: 付点 {dot} / 4 分以上 {long}"));
            }
        }
        let (six, same, motif) = (
            six as f64 / n.max(1) as f64,
            same as f64 / pairs.max(1) as f64,
            rep as f64 / units.max(1) as f64,
        );
        let msg = format!("{lab}: 16 分 {six:.2} / 同じ高さ {same:.2} / 動機 {motif:.2}");
        println!("{msg}");
        let (lo, hi) = sixteenth(lab);
        if !(lo..=hi).contains(&six) || same > MAX_SAME || (lab == "sabi" && motif < MIN_MOTIF) {
            bad.push(msg);
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A メロ・B メロの主旋律はリフのような短い刻み (docs/genres/eurobeat.md 15 章): 8 分より長い音は 8 小節の句の最後だけ。
/// `--nocapture` で区間ごとの表 (リフ・サビも) を出す
#[test]
fn eurobeat_verse_riff() {
    use crate::compose::internals::stats::{Ev, expand_hits};
    let mut bad = vec![];
    let songs: Vec<_> = (1..=40u64)
        .map(|seed| (seed, generate(Genre::Eurobeat, seed, &Options::default())))
        .collect();
    for (lab, track) in [
        ("synth riff", "riff"),
        ("A melo", "vox"),
        ("B melo", "vox"),
        ("sabi", "lead"),
    ] {
        // 打の数・8 分より長い打 (うち句の最後でないもの)・小節・鳴っている拍・休まない拍・続く 2 打と同じ高さ
        let (mut n, mut long, mut mid, mut bars) = (0, 0, 0, 0);
        let (mut on, mut pairs, mut same) = (0.0, 0, 0);
        for (seed, s) in &songs {
            let hits = expand_hits(s, track);
            for x in s.sections.iter().filter(|x| sec_label(&x.name) == lab) {
                let a = (x.at - 1) as f64 * 4.0;
                let r = a - 1e-6..a + x.bars as f64 * 4.0 - 1e-6;
                let h: Vec<&Ev> = hits.iter().filter(|e| r.contains(&e.beat)).collect();
                n += h.len();
                bars += x.bars;
                on += h.iter().map(|e| e.dur).sum::<f64>();
                pairs += h.len().saturating_sub(1);
                same += h.windows(2).filter(|w| w[0].midi == w[1].midi).count();
                for e in h.iter().filter(|e| e.dur > 0.51) {
                    long += 1;
                    // 8 小節の最後の 2 小節の外
                    if (e.beat - a) % 32.0 < 24.0 - 1e-6 {
                        mid += 1;
                        if track == "vox" {
                            bad.push(format!(
                                "seed {seed} {lab}: {} 拍目から {} 拍",
                                e.beat, e.dur
                            ));
                        }
                    }
                }
            }
        }
        let f = |x: usize, y: usize| 100.0 * x as f64 / y.max(1) as f64;
        println!(
            "{lab}: 8 分より長い音 {:.1} % (句の途中 {:.1} %) / 1 小節 {:.1} 打 / 鳴っている時間 {:.0} % / 平均の長さ {:.2} 拍 / 同じ高さ {:.0} %",
            f(long, n),
            f(mid, n),
            n as f64 / bars as f64,
            100.0 * on / (bars as f64 * 4.0),
            on / n as f64,
            f(same, pairs)
        );
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 上げる転調の前のキメの小節 (準備の和音。docs/genres/eurobeat.md 8.8) で主旋律 (`lead`) が鳴る: 40 曲の転調のどれも、
/// その小節に 4 打以上 (直す前は 0〜3 打で、ほとんど旋律が無かった)
#[test]
fn eurobeat_lift_pickup() {
    use crate::compose::internals::stats::expand_hits;
    let mut bad = vec![];
    for seed in 1..=40u64 {
        let p = plan_for(Genre::Eurobeat.def(), seed, &Options::default());
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let lead = expand_hits(&s, "lead");
        for m in p.mods.iter().filter(|m| p.kime == Some(m.bar - 1)) {
            let a = (m.bar - 2) as f64 * 4.0;
            let n = lead
                .iter()
                .filter(|e| (a..a + 4.0).contains(&e.beat))
                .count();
            if n < 4 {
                bad.push(format!("seed {seed} 小節 {}: {n} 打", m.bar - 1));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 転調しない曲の最後のサビの前半 8 小節は落ちサビ (docs/genres/eurobeat.md 12 章、issue #14 の指摘 2): キック・ベース・ブラスが
/// 無く、主旋律とパッドは鳴り、最後の 4 小節にスネアロール。後半 8 小節はキック・ベース・ブラスが戻る。上げる転調のある曲は
/// 落ちサビにせず、最後のサビの頭からキック・ベースが鳴る。40 曲。`--nocapture` で数を出す
#[test]
fn eurobeat_quiet_last_sabi() {
    use crate::compose::genre::eurobeat::quiet_last_sabi_bars;
    use crate::compose::harmony::ModKind;
    let mut bad = vec![];
    let (mut quiet, mut lifted) = (0, 0);
    for seed in 1..=40 {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let p = plan_for(Genre::Eurobeat.def(), seed, &Options::default());
        let last = p.secs.iter().rfind(|x| x.part == Part::Drop).unwrap();
        let lift = p.mods.iter().any(|m| m.kind == ModKind::Lift);
        // 小節 [a, e) に頭のある音の数
        let hits = |t: &str, a: u32, e: u32| {
            let (a, e) = ((a - 1) as f64 * 4.0, (e - 1) as f64 * 4.0);
            stats::expand(&s, t)
                .iter()
                .filter(|v| v.beat >= a - 1e-6 && v.beat < e - 1e-6)
                .count()
        };
        let q = quiet_last_sabi_bars(&p);
        lifted += lift as usize;
        quiet += q.is_some() as usize;
        match (lift, q) {
            (false, Some((a, m))) => {
                if a != last.at || m != a + 8 {
                    bad.push(format!(
                        "{seed}: 落ちサビの位置 {a}..{m} (最後のサビ {})",
                        last.at
                    ));
                }
                for t in ["kick", "bass", "chords", "hat"] {
                    if hits(t, a, m) > 0 {
                        bad.push(format!("{seed}: 落ちサビに {t}"));
                    }
                }
                for t in ["kick", "bass", "chords"] {
                    if hits(t, m, last.end()) == 0 {
                        bad.push(format!("{seed}: 後半に {t} が無い"));
                    }
                }
                if hits("lead", a, m) == 0 || hits("pad", a, m) == 0 {
                    bad.push(format!("{seed}: 落ちサビに主旋律・パッドが無い"));
                }
                // 4 分 → 32 分のロール (4 + 8 + 16 + 32 打)
                if hits("snare", m - 4, m) < 60 {
                    bad.push(format!(
                        "{seed}: 戻る前のロール {}",
                        hits("snare", m - 4, m)
                    ));
                }
            }
            (true, None) => {
                for t in ["kick", "bass"] {
                    if hits(t, last.at, last.at + 8) == 0 {
                        bad.push(format!("{seed}: 転調する曲の最後のサビの頭に {t} が無い"));
                    }
                }
            }
            _ => bad.push(format!("{seed}: 転調 {lift} と落ちサビ {q:?} が合わない")),
        }
    }
    println!("落ちサビ {quiet} / 40・転調する曲 {lifted}");
    if quiet == 0 || lifted == 0 {
        bad.push(format!("落ちサビ {quiet}・転調する曲 {lifted}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
