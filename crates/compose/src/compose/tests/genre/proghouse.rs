//! proghouse 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // プログレッシブハウスは短調・ドリアが 6.5 割 (docs/genres.md「プログレッシブハウス」)
    minor_max: 0.75,
    ..Limits::DEFAULT
};

/// プログレッシブハウスの形 (20 曲、docs/genres.md「プログレッシブハウス」): 122〜128 BPM、曲の長さ 2:00〜5:00、
/// セットアップ 8 小節と 8 小節単位のセクション、フェイクドロップ無し、セットアップ + イントロが 16 小節以上の曲が半分以上。
/// プラックのコード (chords) のカットオフのスイープが、ヴァース → ビルド → ドロップと前の終点から続けて開く
/// (間は 1 小節まで)。続けて開く区間が全曲で 24 小節以上、半分以上の曲で 32 小節以上。最後のドロップにリード・
/// コード・アルペジオ・パッドが揃う
#[test]
fn proghouse_shape() {
    let mut bad = vec![];
    let (mut long_intro, mut long_open) = (0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::ProgHouse, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(122.0..=128.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        if s.sections.iter().any(|x| x.name.contains("fake")) {
            bad.push(format!("{seed}: フェイクドロップ"));
        }
        long_intro += (s.sections[1].kind == crate::score::SectionKind::Intro
            && s.sections[1].bars >= 8) as u64;
        // (開始小節, 小節数, 始点, 終点) のスイープを小節順に並べ、前の終点から 1 小節以内に続くものを繋ぐ
        let mut sw: Vec<(u32, u32, f32, f32)> = s
            .tracks
            .iter()
            .filter(|t| t.name == "chords")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.as_deref() == Some("filter.cutoff"))
            .filter_map(|c| {
                let v: Vec<&str> = c.clip.strip_prefix("sweep_")?.split('_').collect();
                Some((
                    c.at.bar,
                    v[2].parse().ok()?,
                    v[0].parse().ok()?,
                    v[1].parse().ok()?,
                ))
            })
            .collect();
        sw.sort_by_key(|x| x.0);
        let (mut best, mut run) = (0, None::<(u32, u32, f32)>);
        for &(at, bars, from, to) in &sw {
            run = match run {
                Some((st, end, last)) if at <= end + 1 && from == last => Some((st, at + bars, to)),
                _ => Some((at, at + bars, to)),
            };
            let (st, end, _) = run.unwrap();
            best = best.max(end - st);
        }
        println!("seed {seed}: 続けて開く {best} 小節 {sw:?}");
        if best < 24 {
            bad.push(format!("{seed}: 続けて開く区間 {best} 小節"));
        }
        long_open += (best >= 32) as u64;
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == crate::score::SectionKind::Drop)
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
    println!("長いイントロ {long_intro} / {n}、32 小節以上開く {long_open} / {n}");
    if long_intro * 2 < n || long_open * 2 < n {
        bad.push(format!(
            "長いイントロ {long_intro}、32 小節以上開く {long_open}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
