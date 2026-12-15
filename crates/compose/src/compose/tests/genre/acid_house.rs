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
    if sum[2] < at[0] * 1.5 || sum[3] > at[1] - 12.0 {
        bad.push(format!("acid-techno との差 {sum:?} / {at:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
