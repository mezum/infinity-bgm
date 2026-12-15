//! uk-hardcore 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 短調系 7 割 (短調 0.6 + ドリア 0.1) に余裕を見て
    minor_max: 0.8,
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

/// UK ハードコアらしい形 (20 曲、docs/genres/uk-hardcore.md): 168〜176 BPM、2:00〜5:00、セットアップ 8 小節と 8 小節単位の
/// セクション、ブレイクは 16 小節まで。キックはキット hardcore + ハードクリップ、4 つ打ちだけ (ブレイクビーツの型が無い)。
/// 主旋律・和音はスーパーソー系 (ピアノを使わない)。ドロップ (フェイクを除く) に lead・chords がある。ブレイクのある曲が
/// 9 割以上。同じ seed で同じ譜面、書き出し → 読み込みで同じ
#[test]
fn uk_hardcore_shape() {
    use crate::score::{Instrument, Score, SectionKind as K};
    use crate::synth::{DrumKit, Preset};
    let g = Genre::UkHardcore;
    let mut bad = vec![];
    let mut brk = 0;
    let n = 20;
    for seed in 1..=n {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(168.0..=176.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        if s.sections.iter().any(|x| x.kind == K::Break && x.bars > 16) {
            bad.push(format!("{seed}: 16 小節を超えるブレイク"));
        }
        brk += s.sections.iter().any(|x| x.kind == K::Break) as u64;
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        if !matches!(&kick.inst, Instrument::Drum(d) if d.kit == DrumKit::Hardcore)
            || !kick.fx.iter().any(|f| f.name() == "hardclip")
        {
            bad.push(format!("{seed}: キックがキット hardcore + hardclip でない"));
        }
        if kick.clips.iter().any(|c| c.clip.starts_with("jc_brk")) {
            bad.push(format!("{seed}: ブレイクビーツのキック"));
        }
        for t in &s.tracks {
            if let Instrument::Synth(x) = &t.inst
                && matches!(
                    x.preset,
                    Some(Preset::GrandPiano | Preset::HousePiano | Preset::SoftPiano)
                )
            {
                bad.push(format!("{seed}: {} がピアノ", t.name));
            }
        }
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        if !matches!(&lead.inst, Instrument::Synth(x)
            if matches!(x.preset, Some(Preset::Supersaw | Preset::TranceLead | Preset::HardHoover)))
        {
            bad.push(format!("{seed}: 主旋律がスーパーソー / フーバーでない"));
        }
        for d in s.sections.iter().filter(|x| real_drop(x)) {
            for name in ["lead", "chords"] {
                if !on(&s, name, d) {
                    bad.push(format!("{seed}: {} 小節のドロップに {name} が無い", d.at));
                }
            }
        }
        let y = s.to_yaml().unwrap();
        let back = Score::from_yaml(&y).unwrap();
        if back != s || back.to_yaml().unwrap() != y {
            bad.push(format!("{seed}: 譜面の往復で変わる"));
        }
    }
    println!("ブレイク {brk} / {n}");
    if brk * 10 < n * 9 {
        bad.push(format!("ブレイク {brk} / {n}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 1 曲の決め手の値: (短調系か, ブレイクの小節数, ドロップの主旋律の平均の音価 (拍), ブレイクビーツの型の有無)
fn feats(s: &crate::score::Score) -> [f64; 4] {
    use crate::score::SectionKind as K;
    let minor = (s.key[0].scale.semis(2) == 3) as u32 as f64;
    let brk: u32 = s
        .sections
        .iter()
        .filter(|x| x.kind == K::Break)
        .map(|x| x.bars)
        .sum();
    let lead = crate::compose::stats::expand(s, "lead");
    let (mut n, mut dur) = (0, 0.0);
    for x in s.sections.iter().filter(|x| real_drop(x)) {
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        for v in lead.iter().filter(|v| v.beat >= a && v.beat < e) {
            n += 1;
            dur += v.dur;
        }
    }
    let breakbeat = s
        .tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .any(|c| c.clip.starts_with("jc_brk")) as u32 as f64;
    [minor, brk as f64, dur / n.max(1) as f64, breakbeat]
}

/// 決め手が計測に出ている (30 曲、同じ seed の happy-hardcore・jcore・gabber と比べる): 短調系の曲が 5 割以上で
/// happy-hardcore の 2 倍以上、ブレイクの小節数の平均が 3 つより長い、ドロップの主旋律の平均の音価が happy-hardcore・jcore の
/// 1.2 倍以上、ブレイクビーツの型が無い。`--nocapture` で値を出す
#[test]
fn uk_hardcore_character() {
    let n = 30;
    let gs = [
        Genre::UkHardcore,
        Genre::HappyHardcore,
        Genre::JCore,
        Genre::Gabber,
    ];
    let mut sum = [[0.0f64; 4]; 4];
    for seed in 1..=n {
        for (i, &g) in gs.iter().enumerate() {
            let f = feats(&generate(g, seed, &Options::default()));
            for k in 0..4 {
                sum[i][k] += f[k];
            }
        }
    }
    let m: Vec<[f64; 4]> = sum.iter().map(|x| x.map(|v| v / n as f64)).collect();
    for (g, x) in gs.iter().zip(&m) {
        println!(
            "{g:?}: 短調系 {:.2}、ブレイクの小節 {:.1}、ドロップの主旋律の音価 {:.2} 拍、ブレイクビーツ {:.2}",
            x[0], x[1], x[2], x[3]
        );
    }
    let (uk, hh, jc, gb) = (m[0], m[1], m[2], m[3]);
    assert!(
        uk[0] >= 0.5
            && uk[0] >= 2.0 * hh[0]
            && uk[1] > hh[1].max(jc[1]).max(gb[1])
            && uk[2] >= 1.2 * hh[2].max(jc[2])
            && uk[3] == 0.0,
        "{m:?}"
    );
}
