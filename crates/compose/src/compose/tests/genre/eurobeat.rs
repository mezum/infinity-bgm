//! eurobeat 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use std::collections::BTreeMap;

pub(super) const LIMITS: Limits = Limits {
    minor_max: 0.8,
    // キックのキレ: -7.1 → -8.8、-9.8 → -7.6、255 → 205
    kick: Some((-8.0, -8.6, 225.0)),
    ..Limits::DEFAULT
};

/// ユーロビートの伴奏 (リード以外。docs/sound_design.md「ユーロビート (リード以外)」): キックは硬く短い (頭 200 Hz 以上、
/// −20 dB まで 320 ms 以内)、オープンハットは 16 分 1 つで切れる (150 ms 以内)、ベースは FM が半分以上で 8 分を短く切る
/// (1 発が −20 dB まで 700 ms 以内)、ブラスのヒットは立ち上がり 10.5 ms 以内 (揺れ物込み。平均は 6.6 ms)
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
    if fm * 2 < seeds.len() {
        bad.push(format!("FM ベース {fm}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーロビートの形 (25 曲): サビ・リフのハットは C C O - の基本形、ベースは裏打ちが主でオクターブ系も残る、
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
        ("裏打ちベース", b("bass_off") >= 0.5),
        (
            "オクターブ系のベース",
            b("bass_oct") > 0.0 && b("bass_gallop") > 0.0 && b("bass_oct16") > 0.0,
        ),
        (
            "リフの 16 分",
            r.riff_len.get("16 分").copied().unwrap_or(0.0) >= 0.75,
        ),
        ("サビの 16 分", r.sabi16 >= 0.8),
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

/// サビ・リフの 4 小節ごとのオケヒの合いの手 (`transition::orch_calls`。docs/sound_design.md「オーケストラヒット」) の 30 曲:
/// サビ (ドロップ)・リフの 4 小節の塊のうち、4 小節目に合いの手 (この合いの手か変わり目の合いの手) がある割合が 0.55〜0.85、
/// 合いの手は塊の 4 小節目の 3・4 拍目と次の小節の頭だけで鳴り (頭の 1 発を付けないのは次の小節の頭に既にオケヒがあるとき)、
/// A メロ・B メロ・ブレイクなどの中には置かず、主旋律・リフと半音でぶつかる音が 0。`--nocapture` で割合・形を出す
#[test]
fn eurobeat_orch_calls() {
    use crate::score::Token;
    let prefix = transition::ORCH_CALL_PREFIX;
    let mut bad = vec![];
    let (mut blocks, mut calls, mut fills, mut thinned) = (0, 0, 0, 0);
    let mut shapes: BTreeMap<String, usize> = BTreeMap::new();
    for seed in 1..=30 {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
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
                        b += dur;
                    }
                    Token::Bar => {}
                }
            }
            if heads == 0 && !at(q + 1, "") {
                bad.push(format!("{seed}: {q} 小節の次の頭の 1 発が無い"));
            }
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
        "塊 {blocks}・合いの手 {calls} (うち半音の音を抜いたもの {thinned})・変わり目の合いの手 {fills}・割合 {rate:.2} / 形 {shapes:?}"
    );
    if !(0.55..=0.85).contains(&rate) {
        bad.push(format!("割合 {rate:.2}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
