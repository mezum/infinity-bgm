//! rawstyle 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 短調・フリギアだけ (暗いジャンルの例外。peaktime・acid-techno と同じ)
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

/// ロウスタイルらしい形 (20 曲、docs/genres/rawstyle.md): 150〜158 BPM、2:00〜5:00、セットアップ 8 小節と 8 小節単位の
/// セクション、転調しない。キックはキット raw でハードクリップ・ビットクラッシュを通り、ドロップで音程 (`tune`) が動く。
/// 主旋律はスクリーチ (`hard_screech`)。ドロップ (フェイクを除く) に和音・パッドが無い。ビルドの終わりに 16 分のキックの
/// ロール、3 連のキックのフィル (euphoric) は無い。同じ seed で同じ譜面、書き出し → 読み込みで同じ
#[test]
fn rawstyle_shape() {
    use crate::score::{Instrument, Score};
    use crate::synth::{DrumKit, Preset};
    let g = Genre::Rawstyle;
    let mut bad = vec![];
    let (mut rolls, mut pitched) = (0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(150.0..=158.0).contains(&bpm) {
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
        let raw = matches!(&kick.inst, Instrument::Drum(d) if d.kit == DrumKit::Raw);
        if !raw
            || !["hardclip", "crush"]
                .iter()
                .all(|n| kick.fx.iter().any(|f| f.name() == *n))
        {
            bad.push(format!(
                "{seed}: キックがキット raw + hardclip + crush でない"
            ));
        }
        rolls += kick
            .clips
            .iter()
            .filter(|c| c.clip == "raw_kick_roll")
            .count();
        if kick.clips.iter().any(|c| c.clip == "hs_kick_trip") {
            bad.push(format!("{seed}: 3 連のキックのフィル"));
        }
        pitched += kick
            .clips
            .iter()
            .filter(|c| {
                c.param.as_deref() == Some("tune")
                    && c.clip.starts_with("raw_tune_")
                    && !c.clip.starts_with("raw_tune_roll")
            })
            .count();
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        if !matches!(&lead.inst, Instrument::Synth(x) if x.preset == Some(Preset::HardScreech)) {
            bad.push(format!("{seed}: 主旋律がスクリーチでない"));
        }
        let drops: Vec<_> = s.sections.iter().filter(|x| real_drop(x)).collect();
        for (i, d) in drops.iter().enumerate() {
            for name in ["chords", "pad", "pad2"] {
                if on(&s, name, d) {
                    bad.push(format!("{seed}: {} 小節のドロップに {name}", d.at));
                }
            }
            // 最後のドロップとそこへ続くダブルドロップはクライマックス (主旋律のリフ)、ほかはアンチクライマックス
            // (旋律の無いキック + スクリーチ)
            let climax = drops[i..]
                .windows(2)
                .all(|w| w[0].at + w[0].bars == w[1].at);
            if on(&s, "lead", d) != climax || on(&s, "screech", d) == climax {
                bad.push(format!(
                    "{seed}: {} 小節のドロップ (クライマックス {climax}) の lead・screech",
                    d.at
                ));
            }
            if !climax && ["lead2", "arp", "keys", "vox"].iter().any(|n| on(&s, n, d)) {
                bad.push(format!("{seed}: {} 小節のアンチクライマックスに旋律", d.at));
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
    (notes as f64 / n as f64, harm as f64 / n as f64)
}

/// 決め手が計測に出ている (30 曲、同じ seed の euphoric と比べる): 短調系の曲が 9 割以上 (euphoric は長調 2.5 割)、
/// ドロップの主旋律の音数 / 小節が euphoric の 0.8 倍以下、ドロップで和音・パッドの鳴る小節が 0 (euphoric は 9 割以上)、
/// ドロップのキックの音程が曲の中で 2 つ以上の高さに動く曲が 8 割以上。`--nocapture` で値を出す
#[test]
fn rawstyle_character() {
    let n = 30;
    let (mut minor, mut moving) = (0, 0);
    let (mut raw_notes, mut eu_notes, mut raw_harm, mut eu_harm) = (0.0, 0.0, 0.0, 0.0);
    for seed in 1..=n {
        let s = generate(Genre::Rawstyle, seed, &Options::default());
        let e = generate(Genre::Euphoric, seed, &Options::default());
        minor += (s.key[0].scale.semis(2) == 3) as u32;
        let tunes: std::collections::BTreeSet<&str> = s
            .tracks
            .iter()
            .filter(|t| t.name == "kick")
            .flat_map(|t| &t.clips)
            .filter(|c| {
                c.param.as_deref() == Some("tune")
                    && c.clip.starts_with("raw_tune_")
                    && !c.clip.starts_with("raw_tune_roll")
            })
            .map(|c| c.clip.as_str())
            .collect();
        moving += (tunes.len() >= 2) as u32;
        let (a, b) = (drop_stats(&s), drop_stats(&e));
        raw_notes += a.0;
        raw_harm += a.1;
        eu_notes += b.0;
        eu_harm += b.1;
    }
    let f = n as f64;
    let (minor, moving) = (minor as f64 / f, moving as f64 / f);
    let (rn, en, rh, eh) = (raw_notes / f, eu_notes / f, raw_harm / f, eu_harm / f);
    println!(
        "短調系 {minor:.2}、キックの音程が動く曲 {moving:.2}、ドロップの主旋律の音数 / 小節 {rn:.2} (euphoric {en:.2})、\
         ドロップの和音・パッドの小節 {rh:.2} (euphoric {eh:.2})"
    );
    assert!(
        minor >= 0.9 && moving >= 0.8 && rn <= en * 0.8 && rh == 0.0 && eh >= 0.9,
        "短調系 {minor:.2}、音程 {moving:.2}、音数 {rn:.2} / {en:.2}、和音 {rh:.2} / {eh:.2}"
    );
}

/// ロウスタイルの部品 (スクリーチ・キット raw) を単体で描画: スクリーチは NaN 無し・クリップしない (peak 0.88 以下)・
/// 同じ役割の既存の音色 (`euro_lead`) と ±6 dB。キット raw の部品は basic と ±5 dB (タム ±7 dB)。キックは hard より
/// 尾が 1.3 倍以上長く (120 Hz 未満 -20 dB まで) 158 BPM の 1 拍 (380 ms) 以内、クレストファクタが hard より小さい (強く潰した胴)
#[test]
fn rawstyle_parts() {
    use super::super::sound::{kick_feats, phrase};
    let mut bad = vec![];
    let (x, xb) = (phrase("hard_screech", 0), phrase("euro_lead", 0));
    let (r, rb) = (rms_db(&x), rms_db(&xb));
    let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
    println!("hard_screech: RMS {r:.1} (euro_lead {rb:.1}) peak {peak:.2}");
    if !x.iter().all(|v| v.is_finite()) || peak > 0.88 || (r - rb).abs() > 6.0 {
        bad.push(format!(
            "hard_screech: RMS {r:.1} (euro_lead {rb:.1}) peak {peak:.2}"
        ));
    }
    let hit = |kind: &str, kit: &str| {
        let inst = format!("{{type: drum, kind: {kind}, kit: {kit}}}");
        render_one(&inst, "{ notes: \"x:1\" }", "1", "none", 2).pcm
    };
    for kind in [
        "kick", "snare", "clap", "hat", "open_hat", "tom", "crash", "ride",
    ] {
        let x = hit(kind, "raw");
        let (r, rb) = (rms_db(&x), rms_db(&hit(kind, "basic")));
        let lim = if kind == "tom" { 7.0 } else { 5.0 };
        if !x.iter().all(|v| v.is_finite()) || (r - rb).abs() > lim {
            bad.push(format!("キット raw の {kind}: RMS {r:.1} (basic {rb:.1})"));
        }
    }
    let kick = |kit: &str| {
        let pcm = hit("kick", kit);
        let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        kick_feats(&mono)
    };
    let (raw, hard) = (kick("raw"), kick("hard"));
    println!(
        "キック raw 余韻 {:.0} ms・クレスト {:.1} dB・帯域 {:?} / hard {:.0} ms・{:.1} dB・{:?}",
        raw.low_t20,
        raw.crest,
        raw.bands.map(|v| (v * 10.0).round() / 10.0),
        hard.low_t20,
        hard.crest,
        hard.bands.map(|v| (v * 10.0).round() / 10.0),
    );
    if raw.low_t20 <= hard.low_t20 * 1.3 || raw.low_t20 > 380.0 {
        bad.push(format!(
            "余韻 {:.0} (hard {:.0})",
            raw.low_t20, hard.low_t20
        ));
    }
    // 歪みの量: 強く潰した胴はピークと平均の差 (クレストファクタ) が小さい
    if raw.crest >= hard.crest {
        bad.push(format!(
            "クレスト {:.1} >= hard {:.1}",
            raw.crest, hard.crest
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標 (docs/genres/rawstyle.md 10 章)
#[derive(Default, Debug, Clone, Copy)]
struct Raw {
    /// 本当のドロップの数と、主旋律 (lead) の無いドロップ (アンチクライマックス) の数
    drops: f64,
    anti: f64,
    /// 本当のドロップの小節あたりの主旋律の音数と、旋律 (lead・lead2・keys・vox・arp) が鳴る小節の割合
    drop_npb: f64,
    drop_mel: f64,
    /// 曲全体で旋律が鳴る小節の割合と、主旋律の音があるセクションの割合
    song_mel: f64,
    mel_secs: f64,
    /// 本当のドロップでスクリーチ (hard_screech のトラック) が鳴る小節の割合と、その音のうち主旋律でないもの
    screech: f64,
    /// キックのロールの小節数と、ドロップのキックの音程の高さの種類
    rolls: f64,
    tunes: f64,
}

fn raw_metrics(s: &crate::score::Score) -> Raw {
    use crate::score::{Instrument, SectionKind};
    use crate::synth::Preset;
    use std::collections::BTreeSet;
    let bars_of = |name: &str| -> BTreeSet<u32> {
        crate::compose::stats::expand(s, name)
            .iter()
            .map(|v| (v.beat / 4.0).floor() as u32 + 1)
            .collect()
    };
    let mel: BTreeSet<u32> = ["lead", "lead2", "keys", "vox", "arp"]
        .iter()
        .flat_map(|n| bars_of(n))
        .collect();
    let lead_bars = bars_of("lead");
    let lead = crate::compose::stats::expand(s, "lead");
    let scr: BTreeSet<u32> = s
        .tracks
        .iter()
        .filter(
            |t| matches!(&t.inst, Instrument::Synth(x) if x.preset == Some(Preset::HardScreech)),
        )
        .flat_map(|t| bars_of(&t.name))
        .collect();
    let mut r = Raw::default();
    let mut db = 0;
    for x in s.sections.iter().filter(|x| real_drop(x)) {
        let range = x.at..x.at + x.bars;
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let n = lead.iter().filter(|v| v.beat >= a && v.beat < e).count();
        r.drops += 1.0;
        r.anti += (n as f64 / x.bars as f64 <= 0.5) as u32 as f64;
        r.drop_npb += n as f64;
        r.drop_mel += range.clone().filter(|b| mel.contains(b)).count() as f64;
        r.screech += range.filter(|b| scr.contains(b)).count() as f64;
        db += x.bars;
    }
    r.drop_npb /= db as f64;
    r.drop_mel /= db as f64;
    r.screech /= db as f64;
    r.song_mel = mel.len() as f64 / s.bars as f64;
    let secs: Vec<_> = s
        .sections
        .iter()
        .filter(|x| x.kind != SectionKind::Setup)
        .collect();
    r.mel_secs = secs
        .iter()
        .filter(|x| (x.at..x.at + x.bars).any(|b| lead_bars.contains(&b)))
        .count() as f64
        / secs.len() as f64;
    let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
    r.rolls = kick
        .clips
        .iter()
        .filter(|c| c.param.is_none() && c.clip.contains("roll"))
        .map(|c| c.loops.max(1) as f64)
        .sum();
    let mut tv = BTreeSet::new();
    for c in kick
        .clips
        .iter()
        .filter(|c| c.param.as_deref() == Some("tune"))
    {
        if let Some(e) = s.clips.get(&c.clip).and_then(|c| c.env.as_ref()) {
            for p in &e.0 {
                tv.insert((p.1 * 100.0).round() as i32);
            }
        }
    }
    r.tunes = tv.len() as f64;
    r
}

/// 本場との照合 (30 曲、同じ seed の euphoric と。docs/genres/rawstyle.md 10 章): 本当のドロップの 4 割以上が主旋律の無い
/// アンチクライマックス (ダブルドロップは続けてクライマックスにするので 5 割に届かない) (euphoric は 0)、ドロップで旋律の鳴る小節が euphoric の 0.6 倍以下、曲全体で旋律の鳴る小節が 0.8 倍以下、
/// ドロップの全小節でスクリーチが鳴り、キックのロールが 1 曲に 2 小節以上。`--nocapture` で値と旋法の分布を出す
#[test]
fn rawstyle_source() {
    let n = 30;
    let mut sums = vec![];
    for g in [Genre::Rawstyle, Genre::Euphoric] {
        let mut sum = Raw::default();
        let mut scales = std::collections::BTreeMap::new();
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            let m = raw_metrics(&s);
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            sum.drops += m.drops;
            sum.anti += m.anti;
            let f = n as f64;
            sum.drop_npb += m.drop_npb / f;
            sum.drop_mel += m.drop_mel / f;
            sum.song_mel += m.song_mel / f;
            sum.mel_secs += m.mel_secs / f;
            sum.screech += m.screech / f;
            sum.rolls += m.rolls / f;
            sum.tunes += m.tunes / f;
        }
        println!(
            "{g:?}: アンチクライマックス {}/{} ({:.2})、ドロップの主旋律 {:.2} 音/小節、ドロップで旋律の鳴る小節 {:.2}、\
             曲全体 {:.2}、主旋律のあるセクション {:.2}、ドロップのスクリーチ {:.2}、ロール {:.1} 小節/曲、\
             キックの高さ {:.1} 種、旋法 {scales:?}",
            sum.anti,
            sum.drops,
            sum.anti / sum.drops,
            sum.drop_npb,
            sum.drop_mel,
            sum.song_mel,
            sum.mel_secs,
            sum.screech,
            sum.rolls,
            sum.tunes
        );
        sums.push(sum);
    }
    let (r, e) = (sums[0], sums[1]);
    let checks = [
        (
            "アンチクライマックスの割合",
            r.anti / r.drops >= 0.4 && e.anti == 0.0,
        ),
        ("ドロップの旋律の小節", r.drop_mel <= e.drop_mel * 0.6),
        ("曲全体の旋律の小節", r.song_mel <= e.song_mel * 0.8),
        ("ドロップのスクリーチ", r.screech >= 0.99),
        ("キックのロール", r.rolls >= 2.0),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {r:?} / {e:?}");
}
