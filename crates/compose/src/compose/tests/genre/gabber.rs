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
/// 音程 (`tune`) が動く。主旋律はフーバーかスクリーチ。ドロップ (フェイクを除く) に和音・パッドが無い。ビルドの終わりに 16 分の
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
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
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
            if matches!(x.preset, Some(Preset::HardHoover | Preset::HardScreech)))
        {
            bad.push(format!("{seed}: 主旋律がフーバー / スクリーチでない"));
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
/// ドロップで和音・パッドの鳴る小節が 0 (jcore・happy-hardcore は 9 割以上)、ドロップのキックの音程が曲の中で 2 つ以上の
/// 高さに動く曲が 8 割以上。`--nocapture` で値を出す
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
