//! tech-house 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use crate::score::SectionKind;

pub(super) const LIMITS: Limits = Limits {
    // 短調・ドリアが 9 割 (ミクソリディア 1 割)。実測 + 0.05 の余裕
    minor_max: 0.95,
    ..Limits::DEFAULT
};

/// 曲の決め手の計測 (ドロップ・ヴァースの小節あたり): (ベースの 16 分の位置ごとの発音数, ベースの発音数,
/// 和音 (chords・pad) の発音数, パーカッション (perc・shaker) の発音数, ハットのスウィング %)
pub(crate) struct Groove {
    pub(crate) bass_pos: [usize; 16],
    pub(crate) bass: f64,
    pub(crate) chords: f64,
    pub(crate) stabs: f64,
    pub(crate) perc: f64,
    pub(crate) swing: Option<f64>,
}

pub(crate) fn groove(s: &Score) -> Groove {
    let spans: Vec<(f64, f64)> = s
        .sections
        .iter()
        .filter(|x| matches!(x.kind, SectionKind::Drop | SectionKind::Verse))
        .map(|x| ((x.at - 1) as f64 * 4.0, (x.at - 1 + x.bars) as f64 * 4.0))
        .collect();
    let bars = spans
        .iter()
        .map(|x| (x.1 - x.0) / 4.0)
        .sum::<f64>()
        .max(1.0);
    let inside = |b: f64| spans.iter().any(|x| (x.0..x.1).contains(&b));
    // 和音は同じ拍の音を 1 発と数える
    let onsets = |tracks: &[&str]| -> Vec<f64> {
        let mut v: Vec<f64> = tracks
            .iter()
            .flat_map(|t| stats::expand(s, t))
            .map(|e| e.beat)
            .filter(|&b| inside(b))
            .collect();
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        v
    };
    let mut bass_pos = [0; 16];
    let bass = onsets(&["bass"]);
    for b in &bass {
        bass_pos[((b.rem_euclid(4.0) * 4.0).round() as usize) % 16] += 1;
    }
    Groove {
        bass_pos,
        bass: bass.len() as f64 / bars,
        chords: onsets(&["chords", "pad", "pad2"]).len() as f64 / bars,
        stabs: onsets(&["chords"]).len() as f64 / bars,
        perc: (onsets(&["perc"]).len() + onsets(&["shaker"]).len()) as f64 / bars,
        swing: swing_of(s, "hat"),
    }
}

/// テックハウスの形と決め手 (20 曲、docs/genres/tech-house.md): 123〜128 BPM、転調しない、セットアップ 8 小節と 8 小節単位の
/// セクション。ドロップ・ヴァースのベースの 8 割以上が 16 分の 1・5・9・12・15 番目、ハットのスウィングが 54〜58 %、キック・
/// クラップはストレート。同じ seed のディープハウスと比べて、スタブ (chords) の発音数が 0.55 倍以下、和音 (chords・pad・pad2) が 0.7 倍以下、ベースとパーカッションの
/// 発音数が多い (20 曲の平均)
#[test]
fn tech_house_shape() {
    let mut bad = vec![];
    let n = 20;
    let (mut th, mut dh) = ([0.0; 4], [0.0; 4]);
    let mut pos = [0usize; 16];
    for seed in 1..=n {
        let s = generate(Genre::TechHouse, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(123.0..=128.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        let g = groove(&s);
        match g.swing {
            Some(sw) if (54.0..=58.0).contains(&sw) => {}
            sw => bad.push(format!("{seed}: ハットのスウィング {sw:?}")),
        }
        for t in ["kick", "clap"] {
            if swing_of(&s, t).is_some_and(|x| (x - 50.0).abs() > 0.1) {
                bad.push(format!("{seed} {t}: ストレートでない"));
            }
        }
        let d = groove(&generate(Genre::DeepHouse, seed, &Options::default()));
        for (acc, x) in [(&mut th, &g), (&mut dh, &d)] {
            acc[0] += x.bass / n as f64;
            acc[1] += x.chords / n as f64;
            acc[2] += x.perc / n as f64;
            acc[3] += x.stabs / n as f64;
        }
        for (a, b) in pos.iter_mut().zip(g.bass_pos) {
            *a += b;
        }
    }
    let total = pos.iter().sum::<usize>().max(1);
    let main = [0, 4, 8, 11, 14].iter().map(|&i| pos[i]).sum::<usize>();
    println!(
        "ベースの 16 分の位置 (%): {:?}",
        pos.map(|x| (x * 100 + total / 2) / total)
    );
    println!(
        "小節あたり (tech-house / deep-house): ベース {:.2} / {:.2}、和音 {:.2} / {:.2} (うちスタブ {:.2} / {:.2})、パーカッション {:.2} / {:.2}",
        th[0], dh[0], th[1], dh[1], th[3], dh[3], th[2], dh[2]
    );
    if main * 10 < total * 8 {
        bad.push(format!("1・5・9・12・15 の割合 {main} / {total}"));
    }
    if th[3] > dh[3] * 0.55 || th[1] > dh[1] * 0.7 || th[0] <= dh[0] || th[2] <= dh[2] {
        bad.push(format!("deep-house との差 {th:?} / {dh:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
