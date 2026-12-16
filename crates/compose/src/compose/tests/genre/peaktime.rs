//! peaktime 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // テクノは短調系が基本 (docs/genres.md「テクノ」)。長調系はミクソリディアの 1 割
    minor_max: 0.9,
    // キックのキレ: 控えめ: -10.9 → -10.8、-8.6 → -8.1、295 → 265
    kick: Some((-8.2, -8.4, 280.0)),
    ..Limits::DEFAULT
};

/// テクノらしい音 (docs/sound_design.md「テクノ」): キックは頭 100 Hz 以上から 120 ms で主音に合わせた 35〜75 Hz、
/// -20 dB まで 120〜450 ms。ランブルは 120 Hz 以下が主 (-3 dB 以上) で長く (-20 dB まで 300 ms 以上) 尾を引き、
/// 左右が同じ (モノラル)。ハットは暗め (重心 9 kHz 以下)。スタブは中域 (重心 400〜4000 Hz)
#[test]
fn peaktime_sound() {
    let mut bad = vec![];
    let seed = (1..=20)
        .find(|&x| {
            generate(Genre::PeakTime, x, &Options::default())
                .tracks
                .iter()
                .any(|t| t.name == "rumble")
        })
        .unwrap();
    let s = generate(Genre::PeakTime, seed, &Options::default());
    let pcm = |t: &str, text: &str, f: Follow| solo_pcm(&s, t, text, f, 0).unwrap();
    let one = |t: &str| hit_feats(&pcm(t, "x:1 | .:1", Follow::None));
    let (k, h) = (one("kick"), one("hat"));
    let r = pcm("rumble", "x:1 | .:1", Follow::None);
    let rf = hit_feats(&r);
    let st = hit_feats(&pcm("chords", "[1 3 5]:16 .:8. .:2 | .:1", Follow::Chord));
    println!("kick {k:?}\nhat {h:?}\nrumble {rf:?}\nstab {st:?}");
    if k.f0[0] < 100.0 || !(35.0..=75.0).contains(&k.f0[3]) || !(120.0..=450.0).contains(&k.t20_ms)
    {
        bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
    }
    // 減衰 (−20 dB まで) は 280 ms 以上 (300 から緩めた。出力の帯域制限の 20 Hz のハイパスでランブルの 20 Hz 未満の尾が
    // 削れて 300 → 290 ms)
    if rf.bands[0] < -3.0 || rf.t20_ms < 280.0 {
        bad.push(format!("ランブル {:?} / {} ms", rf.bands, rf.t20_ms));
    }
    let side = r
        .chunks(2)
        .map(|f| (f[0] - f[1]).abs())
        .fold(0f32, f32::max);
    if side > 1e-6 {
        bad.push(format!("ランブルの左右差 {side}"));
    }
    if h.centroid > 9_000.0 {
        bad.push(format!("ハットの重心 {:.0} Hz", h.centroid));
    }
    if !(400.0..=4000.0).contains(&st.centroid) {
        bad.push(format!("スタブの重心 {:.0} Hz", st.centroid));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// テクノの形 (20 曲、docs/genres.md「テクノ」): 128〜135 BPM、短調系 (3 度が短い) が 8 割以上、転調しない、
/// セットアップ 8 小節と 8 小節単位のセクション、ベース・スタブ・アルペジオはスケール内の音だけ、
/// ランブルはヴァース・ビルド・ドロップだけ (前後の曲と重ねるセットアップ・イントロ・アウトロには無い)、
/// 最後のドロップにスタブとアルペジオが揃う
#[test]
fn peaktime_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let mut minor = 0;
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::PeakTime, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(128.0..=135.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        minor += (s.key[0].scale.semis(2) == 3) as u64;
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        let (root, iv) = (s.key[0].root.midi, s.key[0].scale.intervals());
        for t in ["bass", "chords", "arp"] {
            let out = stats::expand(&s, t)
                .iter()
                .filter(|e| !iv.contains(&((e.midi - root).rem_euclid(12))))
                .count();
            if out > 0 {
                bad.push(format!("{seed} {t}: スケール外 {out} 音"));
            }
        }
        let sec_of = |beat: f64| {
            let bar = (beat / 4.0) as u32 + 1;
            s.sections
                .iter()
                .find(|x| x.at <= bar && bar < x.at + x.bars)
                .map(|x| x.kind)
        };
        for e in stats::expand(&s, "rumble") {
            let k = sec_of(e.beat);
            if !matches!(
                k,
                Some(SectionKind::Verse | SectionKind::Build | SectionKind::Drop)
            ) {
                bad.push(format!("{seed}: ランブルが {k:?} に"));
                break;
            }
        }
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .unwrap();
        for t in ["chords", "arp"] {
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
    println!("短調系 {minor} / {n}");
    if minor * 10 < n * 8 {
        bad.push(format!("短調系 {minor} / {n}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合 (30 曲、同じ seed の minimal-techno・tech-house・detroit-techno と同じ指標。docs/genres/peak-time.md 1 章):
/// ドロップの上モノの主役は 16 分を転がす 1〜2 小節のリフ (`stab_loop`)。音程は 2〜3 種 (minimal-techno の主音だけより多い)、
/// 1 小節に 5 音以上 (minimal-techno・tech-house より多い)、4 割以上のドロップで前半 8 小節に主題が無く、長い主題は最後の
/// ドロップの頭に残る (9 割以上の曲)。ベースは 16 分でキックの間 (キックと同じ拍は 2 割未満)、裏のオープンハット。
/// `--nocapture` で値と旋法を出す
#[test]
fn peaktime_source() {
    let n = 30;
    let mut rows = vec![];
    for g in [
        Genre::PeakTime,
        Genre::MinimalTechno,
        Genre::TechHouse,
        Genre::DetroitTechno,
    ] {
        let (m, scales) = super::minimal_techno::src_mean(g, n);
        let last = (1..=n)
            .filter(|&seed| {
                super::electro_house::drop_heads(&generate(g, seed, &Options::default())).4
            })
            .count();
        println!("{g:?}: {m:?}\n  最後のドロップの頭に主題 {last}/{n}、旋法 {scales:?}");
        rows.push((m, last));
    }
    // リフの音使い (ユーザーの仕様の 1): 主音の 2 度上 (フリギアは♭2) か短 3 度を使う曲
    let step = (1..=n)
        .filter(|&seed| {
            let s = generate(Genre::PeakTime, seed, &Options::default());
            let root = s.key[0].root.midi;
            stats::expand(&s, "stab_loop")
                .iter()
                .any(|e| (1..=3).contains(&(e.midi - root).rem_euclid(12)))
        })
        .count();
    println!("リフに 2 度・短 3 度 {step}/{n}");
    let ((t, last), mt, th) = (rows[0], rows[1].0, rows[2].0);
    let checks = [
        ("前半に主題の無いドロップ", t.no_lead / t.drops >= 0.4),
        ("最後のドロップの頭の主題", last * 10 >= n as usize * 9),
        ("ドロップの主役の繰り返し", t.lead_loop <= 2.0),
        (
            "ドロップの主役の音程",
            (2.0..=3.0).contains(&t.lead_pcs) && t.lead_pcs > mt.lead_pcs,
        ),
        (
            "ドロップの主役の音数",
            t.lead_npb >= 5.0 && t.lead_npb > mt.lead_npb && t.lead_npb > th.lead_npb,
        ),
        ("ベース", t.bass_on_kick < 0.2 && t.bass_npb >= 6.0),
        ("裏のオープンハット", t.ohat >= 0.99),
        ("リフの 2 度・短 3 度", step * 5 >= n as usize),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {rows:?}");
}
