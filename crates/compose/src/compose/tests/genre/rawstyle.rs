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
/// スクリーチの系統のプリセット (`SCREECHES`。docs/genres/rawstyle.md 15 章)
fn is_screech(p: Option<crate::synth::Preset>) -> bool {
    crate::compose::genre::rawstyle::SCREECHES
        .iter()
        .any(|x| Some(x.0) == p)
}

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
/// ロール、3 連のキックのフィル (euphoric) は無い。クライマックスなしの曲があり、そのドロップはスクリーチとキックの変化が主役。同じ seed で同じ譜面、書き出し → 読み込みで同じ
#[test]
fn rawstyle_shape() {
    use crate::score::{Instrument, Score};
    use crate::synth::DrumKit;
    let g = Genre::Rawstyle;
    let mut bad = vec![];
    let (mut rolls, mut pitched, mut no_climax) = (0, 0, 0);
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
        if !matches!(&lead.inst, Instrument::Synth(x) if is_screech(x.preset)) {
            bad.push(format!("{seed}: 主旋律がスクリーチでない"));
        }
        let drops: Vec<_> = s.sections.iter().filter(|x| real_drop(x)).collect();
        for (i, d) in drops.iter().enumerate() {
            for name in ["chords", "pad", "pad2"] {
                if on(&s, name, d) {
                    bad.push(format!("{seed}: {} 小節のドロップに {name}", d.at));
                }
            }
            // ドロップは主旋律のリフ (クライマックス) か、旋律の無いキック + スクリーチ (アンチクライマックス) のどちらか。
            // すぐ続くドロップ (ダブルドロップ) は同じ扱い (docs/genres/rawstyle.md 11 章)
            let climax = on(&s, "lead", d);
            if on(&s, "screech", d) == climax {
                bad.push(format!(
                    "{seed}: {} 小節のドロップ (クライマックス {climax}) の lead・screech",
                    d.at
                ));
            }
            if !climax && ["lead2", "arp", "keys", "vox"].iter().any(|n| on(&s, n, d)) {
                bad.push(format!("{seed}: {} 小節のアンチクライマックスに旋律", d.at));
            }
            if let Some(n) = drops.get(i + 1)
                && d.at + d.bars == n.at
                && on(&s, "lead", n) != climax
            {
                bad.push(format!("{seed}: {} 小節のダブルドロップの扱いが違う", d.at));
            }
        }
        // クライマックスなしの曲 (docs/genres/rawstyle.md 11.6): どのドロップもスクリーチ (上で確かめた) とキックの変化
        // (4 つ打ちでない小節) が主役
        if drops.iter().all(|d| !on(&s, "lead", d)) {
            no_climax += 1;
            // スクリーチの定位 (ユーザーの回答 2 通目。docs/genres/rawstyle.md 12 章): 芯は中央寄り (ユニゾンの広がり 1 未満・
            // Width 2 以下)、広がりは低域を切ったディレイで足す (mix 0.4 以上・lowcut 400 Hz 以上)
            let t = s.tracks.iter().find(|t| t.name == "screech").unwrap();
            let spread = match &t.inst {
                crate::score::Instrument::Synth(x) => x.spread,
                _ => 0.0,
            };
            let ok = spread < 1.0
                && t.fx.iter().all(|f| match f {
                    crate::fx::FxSpec::Width(w) => w.amount <= 2.0,
                    crate::fx::FxSpec::Delay(d) => d.mix >= 0.4 && d.lowcut >= 400.0,
                    _ => true,
                });
            if !ok {
                bad.push(format!("{seed}: クライマックスなしのスクリーチの広げ方"));
            }
            for d in &drops {
                let fill = kick.clips.iter().any(|c| {
                    c.param.is_none()
                        && c.clip != "four"
                        && c.at.bar >= d.at
                        && c.at.bar < d.at + d.bars
                });
                if !fill {
                    bad.push(format!(
                        "{seed}: {} 小節のドロップにキックの変化が無い",
                        d.at
                    ));
                }
            }
        }
        let y = s.to_yaml().unwrap();
        let back = Score::from_yaml(&y).unwrap();
        if back != s || back.to_yaml().unwrap() != y {
            bad.push(format!("{seed}: 譜面の往復で変わる"));
        }
    }
    println!("キックのロール {rolls}、ドロップのキックの音程のオートメーション (4 小節) {pitched}");
    if rolls < n as usize || pitched < 4 * n as usize || no_climax == 0 {
        bad.push(format!(
            "ロール {rolls}・音程 {pitched}・クライマックスなし {no_climax}"
        ));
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
        .filter(|t| matches!(&t.inst, Instrument::Synth(x) if is_screech(x.preset)))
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

/// 本場との照合 (30 曲、同じ seed の euphoric と。docs/genres/rawstyle.md 10 章・11 章): 本当のドロップの 4 割以上が主旋律の無い
/// アンチクライマックスで euphoric より多く (euphoric は 3 曲に 1 曲が 1 回目をアンチクライマックスに。docs/genres/euphoric.md 16 章)、ドロップで旋律の鳴る小節が euphoric の 0.75 倍以下、曲全体で旋律の鳴る小節が 0.8 倍以下、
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
        // euphoric の構成の雛形で 1 回目のドロップが全曲アンチクライマックスだった時 (docs/genres/euphoric.md 14 章) に、
        // 以前の「euphoric は 1/4 以下」「旋律の小節 0.6 倍以下」を「rawstyle のほうが多い / 0.75 倍以下」にした (rawstyle.md 14 章)。
        // いまは 3 曲に 1 曲 (euphoric.md 16 章)
        (
            "アンチクライマックスの割合",
            r.anti / r.drops >= 0.4 && r.anti / r.drops > e.anti / e.drops,
        ),
        ("ドロップの旋律の小節", r.drop_mel <= e.drop_mel * 0.75),
        ("曲全体の旋律の小節", r.song_mel <= e.song_mel * 0.8),
        ("ドロップのスクリーチ", r.screech >= 0.99),
        ("キックのロール", r.rolls >= 2.0),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {r:?} / {e:?}");
}

/// ユーザーの仕様 (docs/genres/rawstyle.md 11 章) の項目ごとの数 (1 曲分。割合は呼ぶ側で足して割る)
#[derive(Default, Debug, Clone)]
struct SpecCount {
    /// 構成の型: クライマックスなし / 後半にクライマックス (最初はアンチ) / 前半がクライマックスで最後がアンチ (前半型) /
    /// 最初と最後がクライマックスであいだにアンチ (前後型) / 全部クライマックス
    form: [u32; 5],
    /// アンチクライマックスの長さ (8 / 16 / 32 小節)
    anti_len: [u32; 3],
    /// 16 小節以上のアンチクライマックスの数と、後半でキック・スクリーチの型が前半と変わる数
    anti_long: u32,
    anti_var_kick: u32,
    anti_var_scr: u32,
    /// ミッドイントロ (16 小節のヴァースの後半) の数・スクリーチが鳴る数・キックが変わる (前半に無い型か音程の動き) 数
    mid: u32,
    mid_scr: u32,
    mid_kick: u32,
    /// アンチクライマックスのスクリーチの打点: キックと同時 / 8 分裏 / それ以外 (あいだ)
    scr_hit: [u32; 3],
    /// アンチクライマックスの 2 拍の窓 (キックが鳴る) と、そのうちスクリーチが鳴らない窓 (コール&レスポンスの「レスポンス」)
    win: u32,
    win_rest: u32,
    /// スクリーチの音程の動き: 全部 / 短 2 度 / 短 3 度 / オクターブ / 同音。音の高さの種類 (曲ごとの最大)
    scr_iv: [u32; 5],
    scr_pitches: u32,
    /// アンチクライマックスのキックの尾: 拍の数・値が変わる拍・4 小節の最後の拍で変わる (繋ぎ) ブロック / ブロック
    tune_beats: u32,
    tune_moves: u32,
    tune_link: u32,
    tune_blocks: u32,
    /// ドロップの中のキックの変化 (4 つ打ちでない小節): 全部 / 4・8 小節の終わり (4 の倍数の小節) /
    /// 音程つき (小節の中で尾が動く) / リバースキック (ドロップの頭以外の吸い込み)
    kchg: u32,
    kchg_end: u32,
    kchg_pitch: u32,
    rev_mid: u32,
    /// クライマックスの主旋律: 小節・音数・1〜2 小節前と同じ (リズムと高さ) 小節・音域 (半音) の和とドロップ数
    cl_bars: u32,
    cl_notes: u32,
    cl_rep: u32,
    cl_range: u32,
    cl_drops: u32,
}

/// 1 曲の [`SpecCount`]。ドロップは主旋律 (lead) が 0.5 音 / 小節を超えるものをクライマックスとして数える
fn spec_count(s: &crate::score::Score) -> SpecCount {
    use crate::compose::stats::{expand, expand_hits};
    use std::collections::{BTreeMap, BTreeSet};
    let mut c = SpecCount::default();
    let lead = expand(s, "lead");
    let notes_in = |v: &[crate::compose::stats::Ev], a: u32, e: u32| -> Vec<(f64, i32)> {
        let (a, e) = ((a - 1) as f64 * 4.0, (e - 1) as f64 * 4.0);
        v.iter()
            .filter(|n| n.beat >= a - 1e-9 && n.beat < e - 1e-9)
            .map(|n| (n.beat, n.midi))
            .collect()
    };
    let kick_hits: BTreeSet<i64> = expand_hits(s, "kick")
        .iter()
        .map(|n| (n.beat * 4.0).round() as i64)
        .collect();
    let scr = expand_hits(s, "screech");
    let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
    // 拍 (曲頭から 0 始まり) ごとのキックの尾の音程
    let mut tune: BTreeMap<i64, f32> = BTreeMap::new();
    for p in kick
        .clips
        .iter()
        .filter(|p| p.param.as_deref() == Some("tune"))
    {
        if let Some(env) = s.clips.get(&p.clip).and_then(|c| c.env.as_ref()) {
            let at = (p.at.bar as i64 - 1) * 4;
            for &(t, v) in &env.0 {
                if (t - t.round()).abs() < 1e-9 {
                    tune.insert(at + t.round() as i64, v);
                }
            }
        }
    }
    let tune_at = |beat: i64| tune.range(..=beat).next_back().map(|x| *x.1);
    // 小節 (1 始まり) ごとのキックの clip
    let mut kclip: BTreeMap<u32, &str> = BTreeMap::new();
    for p in kick.clips.iter().filter(|p| p.param.is_none()) {
        let len = (s.clips[&p.clip].body_len() / 4.0).round().max(1.0) as u32;
        for k in 0..p.loops.max(1) * len {
            kclip.insert(p.at.bar + k, p.clip.as_str());
        }
    }
    // 小節ごとのスクリーチの clip
    let mut sclip: BTreeMap<u32, &str> = BTreeMap::new();
    for p in s
        .tracks
        .iter()
        .filter(|t| t.name == "screech")
        .flat_map(|t| &t.clips)
        .filter(|p| p.param.is_none())
    {
        let len = (s.clips[&p.clip].body_len() / 4.0).round().max(1.0) as u32;
        for k in 0..p.loops.max(1) * len {
            sclip.insert(p.at.bar + k, p.clip.as_str());
        }
    }
    let scr_clips = |a: u32, e: u32| -> BTreeSet<&str> {
        (a..e).filter_map(|b| sclip.get(&b).copied()).collect()
    };
    // 拍の中で尾の音程が動く拍 (音程つきの連打。曲頭から 0 始まりの拍)
    let mut glide: BTreeSet<i64> = BTreeSet::new();
    for p in kick
        .clips
        .iter()
        .filter(|p| p.param.as_deref() == Some("tune"))
    {
        if let Some(env) = s.clips.get(&p.clip).and_then(|c| c.env.as_ref()) {
            let at = (p.at.bar as i64 - 1) * 4;
            for w in env.0.windows(2) {
                if w[0].0.floor() == w[1].0.floor() && w[0].1 != w[1].1 {
                    glide.insert(at + w[0].0.floor() as i64);
                }
            }
        }
    }
    let rev: Vec<u32> = s
        .tracks
        .iter()
        .filter(|t| t.name == "rev_kick")
        .flat_map(|t| &t.clips)
        .map(|p| p.at.bar)
        .collect();
    let drops: Vec<_> = s.sections.iter().filter(|x| real_drop(x)).collect();
    let climax: Vec<bool> = drops
        .iter()
        .map(|d| notes_in(&lead, d.at, d.at + d.bars).len() as f64 / d.bars as f64 > 0.5)
        .collect();
    let ty = if !climax.iter().any(|&x| x) {
        0
    } else if climax.iter().all(|&x| x) {
        4
    } else if !climax[0] {
        1
    } else if !climax[climax.len() - 1] {
        2
    } else {
        3
    };
    c.form[ty] += 1;
    let mut pitches = BTreeSet::new();
    for (d, &cl) in drops.iter().zip(&climax) {
        let (a, e) = (d.at, d.at + d.bars);
        // キックの変化 (ドロップの中の 4 つ打ちでない小節)
        for bar in a..e {
            let k = kclip.get(&bar).copied().unwrap_or("");
            if k != "four" {
                c.kchg += 1;
                c.kchg_end += ((bar - a + 1) % 4 == 0) as u32;
                let b0 = (bar as i64 - 1) * 4;
                c.kchg_pitch += glide.range(b0..b0 + 4).next().is_some() as u32;
            }
        }
        c.rev_mid += rev.iter().filter(|&&r| r > a && r < e).count() as u32;
        if cl {
            let v = notes_in(&lead, a, e);
            c.cl_bars += d.bars;
            c.cl_notes += v.len() as u32;
            c.cl_drops += 1;
            if let (Some(lo), Some(hi)) = (v.iter().map(|x| x.1).min(), v.iter().map(|x| x.1).max())
            {
                c.cl_range += (hi - lo) as u32;
            }
            let bar_of = |bar: u32| -> Vec<(i64, i32)> {
                notes_in(&lead, bar, bar + 1)
                    .iter()
                    .map(|&(b, m)| (((b - (bar - 1) as f64 * 4.0) * 4.0).round() as i64, m))
                    .collect()
            };
            // 1 小節か 2 小節前と同じ (1〜2 小節のモチーフの反復)
            for bar in a + 1..e {
                let x = bar_of(bar);
                c.cl_rep += (!x.is_empty()
                    && (x == bar_of(bar - 1) || (bar >= a + 2 && x == bar_of(bar - 2))))
                    as u32;
            }
            continue;
        }
        // アンチクライマックス
        c.anti_len[match d.bars {
            8 => 0,
            16 => 1,
            _ => 2,
        }] += 1;
        if d.bars >= 16 {
            let h = a + d.bars / 2;
            c.anti_long += 1;
            let ks = |x: u32, y: u32| -> BTreeSet<&str> {
                (x..y).filter_map(|b| kclip.get(&b).copied()).collect()
            };
            let rv = |x: u32, y: u32| rev.iter().filter(|&&r| r > x && r < y).count();
            // 後半に、前半に無いキックの型・リバースキック・スクリーチの型がある
            let (k1, k2) = (ks(a, h), ks(h, e));
            c.anti_var_kick += (!k2.is_subset(&k1) || rv(h - 1, e) > rv(a, h - 1)) as u32;
            c.anti_var_scr += !scr_clips(h, e).is_subset(&scr_clips(a, h)) as u32;
        }
        let v: Vec<_> = scr
            .iter()
            .filter(|n| n.beat >= (a - 1) as f64 * 4.0 && n.beat < (e - 1) as f64 * 4.0)
            .collect();
        for n in &v {
            let q = (n.beat * 4.0).round() as i64;
            c.scr_hit[if kick_hits.contains(&q) {
                0
            } else if q % 4 == 2 {
                1
            } else {
                2
            }] += 1;
            pitches.insert(n.midi);
        }
        for w in v.windows(2) {
            let iv = (w[1].midi - w[0].midi).abs();
            c.scr_iv[0] += 1;
            match iv {
                1 => c.scr_iv[1] += 1,
                3 => c.scr_iv[2] += 1,
                12 => c.scr_iv[3] += 1,
                0 => c.scr_iv[4] += 1,
                _ => {}
            }
        }
        for w in ((a - 1) as i64 * 2)..((e - 1) as i64 * 2) {
            let (x, y) = (w * 8, w * 8 + 8);
            if kick_hits.range(x..y).next().is_some() {
                c.win += 1;
                let hit = v.iter().any(|n| {
                    let q = (n.beat * 4.0).round() as i64;
                    q >= x && q < y
                });
                c.win_rest += !hit as u32;
            }
        }
        for blk in (a..e).step_by(4) {
            c.tune_blocks += 1;
            let b0 = (blk as i64 - 1) * 4;
            for beat in b0 + 1..b0 + 16 {
                c.tune_beats += 1;
                let moved = tune_at(beat) != tune_at(beat - 1);
                c.tune_moves += moved as u32;
                if beat == b0 + 15 && moved {
                    c.tune_link += 1;
                }
            }
        }
    }
    c.scr_pitches = pitches.len() as u32;
    // ミッドイントロ (16 小節以上のヴァースの後半)
    for x in s
        .sections
        .iter()
        .filter(|x| x.kind == crate::score::SectionKind::Verse && x.bars >= 16)
    {
        let (a, h, e) = (x.at, x.at + x.bars / 2, x.at + x.bars);
        c.mid += 1;
        c.mid_scr += !scr_clips(h, e).is_empty() as u32;
        let first: BTreeSet<&str> = (a..h).filter_map(|b| kclip.get(&b).copied()).collect();
        let tv: BTreeSet<i32> = ((h as i64 - 1) * 4..(e as i64 - 1) * 4)
            .filter_map(tune_at)
            .map(|v| (v * 100.0).round() as i32)
            .collect();
        let new = (h..e).any(|b| kclip.get(&b).is_some_and(|k| !first.contains(k)));
        c.mid_kick += (new || tv.len() > 1) as u32;
    }
    c
}

/// ユーザーの仕様 (docs/genres/rawstyle.md 11 章) の照合 (30 曲、euphoric と): 項目ごとの数を数えて基準 (下の `checks`) を見る。
/// `--nocapture` で数を出す
#[test]
fn rawstyle_spec() {
    let n = 30;
    let mut t = SpecCount::default();
    let (mut eu_bars, mut eu_notes, mut eu_rep, mut eu_range, mut eu_drops) = (0, 0, 0, 0, 0);
    for seed in 1..=n {
        let c = spec_count(&generate(Genre::Rawstyle, seed, &Options::default()));
        for i in 0..5 {
            t.form[i] += c.form[i];
        }
        for i in 0..3 {
            t.anti_len[i] += c.anti_len[i];
            t.scr_hit[i] += c.scr_hit[i];
        }
        for i in 0..5 {
            t.scr_iv[i] += c.scr_iv[i];
        }
        t.anti_long += c.anti_long;
        t.anti_var_kick += c.anti_var_kick;
        t.anti_var_scr += c.anti_var_scr;
        t.mid += c.mid;
        t.mid_scr += c.mid_scr;
        t.mid_kick += c.mid_kick;
        t.win += c.win;
        t.win_rest += c.win_rest;
        t.scr_pitches = t.scr_pitches.max(c.scr_pitches);
        t.tune_beats += c.tune_beats;
        t.tune_moves += c.tune_moves;
        t.tune_link += c.tune_link;
        t.tune_blocks += c.tune_blocks;
        t.kchg += c.kchg;
        t.kchg_end += c.kchg_end;
        t.kchg_pitch += c.kchg_pitch;
        t.rev_mid += c.rev_mid;
        t.cl_bars += c.cl_bars;
        t.cl_notes += c.cl_notes;
        t.cl_rep += c.cl_rep;
        t.cl_range += c.cl_range;
        t.cl_drops += c.cl_drops;
        let e = spec_count(&generate(Genre::Euphoric, seed, &Options::default()));
        eu_bars += e.cl_bars;
        eu_notes += e.cl_notes;
        eu_rep += e.cl_rep;
        eu_range += e.cl_range;
        eu_drops += e.cl_drops;
    }
    let r = |a: u32, b: u32| a as f64 / b.max(1) as f64;
    let sh = t.scr_hit.iter().sum::<u32>();
    println!(
        "構成の型 (なし / 後半 / 前半 / 前後 / 全部) {:?}\n\
         アンチクライマックスの長さ (8 / 16 / 32) {:?}、16 小節以上 {} のうち後半でキックが変わる {} ・スクリーチが変わる {}\n\
         ミッドイントロ {}: スクリーチ {}・キックが変わる {}\n\
         スクリーチの打点 キックと同時 {:.2} / 裏 {:.2} / あいだ {:.2}、2 拍の窓でスクリーチが休む {:.2}\n\
         スクリーチの音程 (音の種類の最大 {}) 短 2 度 {:.2}・短 3 度 {:.2}・オクターブ {:.2}・同音 {:.2}\n\
         アンチのキックの尾 拍ごとに変わる {:.3} (平均 {:.1} 拍で変わる)、4 小節の最後の拍で変わる {:.2}\n\
         ドロップのキックの変化 {} 小節: 4 の倍数の小節 {:.2}・拍の中で音程が動く {:.2}、ドロップ途中のリバースキック {}\n\
         クライマックスの主旋律 {:.2} 音/小節・1〜2 小節前と同じ {:.2}・音域 {:.1} 半音 (euphoric {:.2}・{:.2}・{:.1})",
        t.form,
        t.anti_len,
        t.anti_long,
        t.anti_var_kick,
        t.anti_var_scr,
        t.mid,
        t.mid_scr,
        t.mid_kick,
        r(t.scr_hit[0], sh),
        r(t.scr_hit[1], sh),
        r(t.scr_hit[2], sh),
        r(t.win_rest, t.win),
        t.scr_pitches,
        r(t.scr_iv[1], t.scr_iv[0]),
        r(t.scr_iv[2], t.scr_iv[0]),
        r(t.scr_iv[3], t.scr_iv[0]),
        r(t.scr_iv[4], t.scr_iv[0]),
        r(t.tune_moves, t.tune_beats),
        1.0 / r(t.tune_moves, t.tune_beats).max(1e-9),
        r(t.tune_link, t.tune_blocks),
        t.kchg,
        r(t.kchg_end, t.kchg),
        r(t.kchg_pitch, t.kchg),
        t.rev_mid,
        r(t.cl_notes, t.cl_bars),
        r(t.cl_rep, t.cl_bars),
        r(t.cl_range, t.cl_drops),
        r(eu_notes, eu_bars),
        r(eu_rep, eu_bars),
        r(eu_range, eu_drops),
    );
    let mut many = [0u32; 5];
    for seed in 1..=300 {
        let c = spec_count(&generate(Genre::Rawstyle, seed, &Options::default()));
        for (m, x) in many.iter_mut().zip(c.form) {
            *m += x;
        }
    }
    println!("構成の型 (なし / 後半 / 前半 / 前後 / 全部) {many:?} (300 曲)");
    let checks = [
        // 1: 構成の型 (構成の雛形。docs/genres/rawstyle.md 14 章。以前の 11.6 の型の重みは上書き): 1 回目のドロップは必ず
        // アンチクライマックスで、2 回目はメロディック (後半型) かアンチクライマックス 2 (クライマックスなし。仮に 2 割)。
        // 前半型・前後型・全部クライマックスは無い
        // 割合は 300 曲で見る (30 曲では揺れが大きい)
        (
            "構成の型",
            (0.15..=0.25).contains(&r(many[0], 300)) && many[0] + many[1] == 300,
        ),
        // 3: 16 小節以上のアンチクライマックスは後半でキックとスクリーチが変わる
        (
            "アンチクライマックスの後半の変化",
            t.anti_long > 0 && t.anti_var_kick == t.anti_long && t.anti_var_scr == t.anti_long,
        ),
        // 4: ミッドイントロはスクリーチが鳴り、後半でキックが変わる
        (
            "ミッドイントロ",
            t.mid > 0 && t.mid_scr == t.mid && t.mid_kick == t.mid,
        ),
        // 5: 打点はキックと同時・裏・あいだのどれも 1 割以上、2 拍の窓の 2.5 割以上でスクリーチが休む (掛け合い)
        (
            "スクリーチの打点",
            t.scr_hit.iter().all(|&x| r(x, sh) >= 0.1) && r(t.win_rest, t.win) >= 0.25,
        ),
        // 6: 短 2 度か短 3 度の動きがある (スケール内で取れる分だけ)
        (
            "スクリーチの音型",
            r(t.scr_iv[1] + t.scr_iv[2], t.scr_iv[0]) >= 0.05,
        ),
        // 7: アンチクライマックスのキックの尾は 4 拍以上同じ高さが続き (根音に合わせる)、フレーズ末の 4 割以上で動く
        (
            "アンチクライマックスのキックの音程",
            r(t.tune_moves, t.tune_beats) <= 0.25 && r(t.tune_link, t.tune_blocks) >= 0.4,
        ),
        // 8: キックの変化は全部 4 の倍数の小節、3 割以上は拍の中で音程が動き、ドロップの途中にリバースキック
        (
            "キックの変化",
            t.kchg > 0
                && t.kchg_end == t.kchg
                && r(t.kchg_pitch, t.kchg) >= 0.3
                && t.rev_mid >= t.anti_long,
        ),
        // 9: クライマックスの主旋律は euphoric の 0.8 倍以下の音数、1〜2 小節前と同じ小節が 1 割以上で euphoric の 3 倍以上、
        // 音域は euphoric より狭い
        (
            "クライマックスの主旋律",
            r(t.cl_notes, t.cl_bars) <= r(eu_notes, eu_bars) * 0.8
                && r(t.cl_rep, t.cl_bars) >= 0.1
                && r(t.cl_rep, t.cl_bars) >= r(eu_rep, eu_bars) * 3.0
                && r(t.cl_range, t.cl_drops) < r(eu_range, eu_drops),
        ),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}");
}

/// 音源 `inst` (音量 `vol`、チェーン `fx`) で `notes` を `oct` オクターブ上 (A3 から) で 1 回鳴らしたソロ
pub(super) fn solo(
    inst: crate::score::Instrument,
    vol: f32,
    fx: Vec<crate::fx::FxSpec>,
    notes: &str,
    oct: i32,
) -> Vec<f32> {
    use crate::score::{Follow, Placement, Pos, Track};
    let mut x = super::super::sound::one_score("{type: synth}", notes, 3);
    x.tracks = vec![Track {
        name: "p".into(),
        inst,
        volume: vol,
        pan: 0.0,
        fx,
        clips: vec![Placement {
            clip: "c".into(),
            at: Pos::START,
            loops: 1,
            transpose: 0,
            octave: oct,
            follow: Follow::None,
            param: None,
            ahead: 0.0,
        }],
    }];
    crate::render(&x).unwrap().pcm
}

/// 同じ RMS に揃えた系統の検査: NaN なし・peak 0.95 未満・基準 (先頭) との RMS の差が ±1.5 dB
pub(super) fn level_matched(what: &str, xs: &[(String, Vec<f32>)]) {
    let base = rms_db(&xs[0].1);
    let mut bad = vec![];
    for (name, x) in xs {
        let r = rms_db(x);
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        println!(
            "{what} {name}: RMS {r:.1} ({:+.1}) peak {peak:.2}",
            r - base
        );
        if !x.iter().all(|v| v.is_finite()) || peak >= 0.95 || (r - base).abs() > 1.5 {
            bad.push(format!(
                "{name}: RMS {r:.1} ({:+.1}) peak {peak:.2}",
                r - base
            ));
        }
    }
    assert!(bad.is_empty(), "{what}\n{}", bad.join("\n"));
}

/// hardstyle 系のベースの 6 系統 (`HS_BASSES`、docs/genres/euphoric.md 15 章): リバースベースの拍の裏の型をチェーン (サイドチェインを除く)
/// 込みで鳴らし、音量の倍率を掛けた RMS がリバースベースと ±1.5 dB。どの系統もモノ (広がり 0)
#[test]
fn hs_bass_families() {
    use crate::fx::{Eq, FxSpec};
    use ibgm_compose_std::compose::parts::rawstyle::{HS_BASSES, hardclip_os};
    let xs: Vec<(String, Vec<f32>)> = HS_BASSES
        .iter()
        .map(|b| {
            let inst = crate::compose::internals::sound::synth(Some(b.preset), |_| {});
            if let crate::score::Instrument::Synth(s) = &inst {
                assert_eq!(s.spread, 0.0, "{:?}", b.preset);
            }
            let chain = vec![
                FxSpec::Eq(Eq {
                    hp: 35.0,
                    mid: -2.0,
                    mid_freq: 300.0,
                    ..Default::default()
                }),
                hardclip_os(b.drive, 0.6, 0.0),
                FxSpec::Eq(Eq {
                    lp: b.lp,
                    ..Default::default()
                }),
            ];
            let notes = ".:8 1:8 .:8 1:8 .:8 1:8 .:8 1:8 | .:8 5:8 .:8 5:8 .:8 1:8 .:8 1:8";
            (
                format!("{:?}", b.preset),
                solo(inst, 0.36 * b.gain, chain, notes, -1),
            )
        })
        .collect();
    level_matched("ベース", &xs);
}

/// rawstyle のスクリーチの 6 系統 (`SCREECHES`): 主旋律のチェーン (hard_screech の歪み、サイドチェインを除く) で同じフレーズを
/// 鳴らし、音量の倍率を掛けた RMS が hard_screech と ±1.5 dB
#[test]
fn rawstyle_screech_families() {
    use crate::compose::genre::rawstyle::SCREECHES;
    let s = generate(Genre::Rawstyle, 1, &Options::default());
    let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
    let mut chain = lead.fx.clone();
    chain.retain(|f| {
        f.source().is_none_or(|x| x.is_empty()) && !matches!(f.name(), "reverb" | "delay")
    });
    let xs: Vec<(String, Vec<f32>)> = SCREECHES
        .iter()
        .map(|&(p, g)| {
            let inst = crate::compose::internals::sound::synth(Some(p), |_| {});
            (
                format!("{p:?}"),
                solo(
                    inst,
                    0.22 * g,
                    chain.clone(),
                    super::super::sound::LEAD_PHRASE,
                    1,
                ),
            )
        })
        .collect();
    level_matched("スクリーチ", &xs);
}

/// 区間の種類ごとの進行の集計 (進行の一巡の和音の列 → 曲数)、明るさスコアの 0.25 刻みの度数、スケール・主音の度数
#[derive(Default)]
pub(super) struct Census {
    pub(super) progs:
        std::collections::BTreeMap<&'static str, std::collections::BTreeMap<String, u32>>,
    pub(super) bright: std::collections::BTreeMap<i32, u32>,
    pub(super) scales: std::collections::BTreeMap<String, u32>,
    pub(super) roots: std::collections::BTreeMap<i32, u32>,
    /// メロディックなドロップの進行が続く seed と同じだった組の数
    pub(super) same_next: u32,
    /// ドロップ (フェイクを除く) の小節のうち根音が主音 (1 度) の小節と、全部の小節
    pub(super) tonic: (u32, u32),
}

/// 小節ごとの和音の列 (オクターブの印は外す) を一巡 (いちばん短い繰り返しの単位) に縮めて `|` で繋ぐ
fn cycle_of(bars: &[String]) -> String {
    let bars: Vec<String> = bars.iter().map(|b| b.replace([',', '\''], "")).collect();
    let n = bars.len();
    let p = (1..=n)
        .find(|&p| n.is_multiple_of(p) && (0..n).all(|i| bars[i] == bars[i % p]))
        .unwrap_or(n);
    bars[..p].join(" | ")
}

/// seed 1〜`n` (明るさ = おまかせ) の集計。区間はメロディックなドロップ (主旋律のあるドロップ)・アンチクライマックス・ブレイク・ビルド
pub(super) fn census(g: Genre, n: u64) -> Census {
    use crate::score::SectionKind as K;
    let mut c = Census::default();
    let mut prev: Option<Vec<String>> = None;
    for seed in 1..=n {
        let s = generate(g, seed, &Options::default());
        let k = &s.key[0];
        *c.scales.entry(format!("{:?}", k.scale)).or_insert(0) += 1;
        *c.roots.entry(k.root.midi.rem_euclid(12)).or_insert(0) += 1;
        let b = s.mood.as_ref().map_or(0.0, |m| m.brightness);
        *c.bright.entry((b * 4.0).floor() as i32).or_insert(0) += 1;
        let mut bars: Vec<String> = vec![];
        for p in &s.chords {
            bars.resize((p.at - 1) as usize, String::new());
            bars.extend(p.prog.0.iter().map(|b| {
                b.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            }));
        }
        let mut mel = vec![];
        for x in s.sections.iter().filter(|x| x.kind != K::Setup) {
            let kind = match x.kind {
                K::Drop if !real_drop(x) => continue,
                K::Drop if on(&s, "lead", x) => "メロディック",
                K::Drop => "アンチクライマックス",
                K::Break => "ブレイク",
                K::Build => "ビルド",
                _ => continue,
            };
            let a = (x.at - 1) as usize;
            let Some(v) = bars.get(a..(a + x.bars as usize).min(bars.len())) else {
                continue;
            };
            if x.kind == K::Drop {
                c.tonic.0 += v
                    .iter()
                    .filter(|b| b.starts_with('1') && !b.starts_with("1b"))
                    .count() as u32;
                c.tonic.1 += v.len() as u32;
            }
            let cy = cycle_of(v);
            if kind == "メロディック" {
                mel.push(cy.clone());
            }
            *c.progs.entry(kind).or_default().entry(cy).or_insert(0) += 1;
        }
        if !mel.is_empty() {
            c.same_next +=
                prev.as_ref()
                    .is_some_and(|p| p.iter().any(|x| mel.contains(x))) as u32;
            prev = Some(mel);
        } else {
            prev = None;
        }
    }
    c
}

/// 一巡の和音の変わり目だけを `–` で繋いだ度数の並び (`1 | 1 | 6 | 7` → `1–6–7`)
pub(super) fn degrees(cycle: &str) -> String {
    let mut v: Vec<&str> = vec![];
    for c in cycle.split(['|', ' ']).filter(|x| !x.is_empty()) {
        if v.last() != Some(&c) {
            v.push(c);
        }
    }
    v.join("–")
}

pub(super) fn print_census(g: Genre, c: &Census) {
    println!("== {g:?}");
    println!(
        "明るさ (0.25 刻みの下端): {:?}",
        c.bright
            .iter()
            .map(|(k, v)| (*k as f64 / 4.0, *v))
            .collect::<Vec<_>>()
    );
    println!("スケール: {:?}", c.scales);
    println!("主音 (0 = C): {:?}", c.roots);
    for (kind, m) in &c.progs {
        let total: u32 = m.values().sum();
        let mut v: Vec<_> = m.iter().collect();
        v.sort_by(|a, b| b.1.cmp(a.1));
        let top3: u32 = v.iter().take(3).map(|x| *x.1).sum();
        let lens: Vec<usize> = v.iter().map(|x| x.0.split('|').count()).collect();
        println!(
            "{kind}: {total} 区間、{} 種類、最多 {:.2}、上位 3 {:.2}、一巡の小節数 {:?}",
            v.len(),
            *v[0].1 as f64 / total as f64,
            top3 as f64 / total as f64,
            lens.iter()
                .fold(std::collections::BTreeMap::new(), |mut m, l| {
                    *m.entry(*l).or_insert(0) += 1;
                    m
                })
        );
        // 和音の変わり目だけの列 (度数の並び。長さ・リズムの違いを無視して聴感の近さを見る)
        let mut seqs = std::collections::BTreeMap::new();
        for (p, n) in &v {
            *seqs.entry(degrees(p)).or_insert(0) += **n;
        }
        let top = seqs.values().max().unwrap();
        let changes: f64 = v
            .iter()
            .map(|(p, n)| {
                let k = p.split('|').count() as f64;
                k / degrees(p).split('–').count().max(1) as f64 * **n as f64
            })
            .sum::<f64>()
            / total as f64;
        println!(
            "    度数の並び {} 種類、最多 {:.2}、和音の変わる間隔 平均 {changes:.1} 小節",
            seqs.len(),
            *top as f64 / total as f64
        );
        for (p, n) in v.iter().take(6) {
            println!("    {n:>3}  {p}");
        }
    }
    println!(
        "続く seed でメロディックなドロップの進行が同じ: {}、ドロップで根音が主音の小節 {:.2}",
        c.same_next,
        c.tonic.0 as f64 / c.tonic.1 as f64
    );
}

/// 進行とスケールのばらつき (明るさ = おまかせ、60 曲。docs/genres/rawstyle.md 16 章): ドロップ (メロディック + アンチクライマックス) の
/// 進行の一巡が 40 種類以上、いちばん多い進行が 0.1 以下 (直す前は 24 種類・0.13)、スケールが 3 種類以上。`--nocapture` で集計を出す
#[test]
fn rawstyle_prog_variety() {
    let c = census(Genre::Rawstyle, 60);
    print_census(Genre::Rawstyle, &c);
    let mut drops = std::collections::BTreeMap::new();
    for k in ["メロディック", "アンチクライマックス"] {
        for (p, n) in c.progs.get(k).into_iter().flatten() {
            *drops.entry(p.as_str()).or_insert(0) += n;
        }
    }
    let total: u32 = drops.values().sum();
    let top = *drops.values().max().unwrap() as f64 / total as f64;
    println!("ドロップの進行 {} 種類・最多 {top:.2}", drops.len());
    assert!(
        drops.len() >= 40 && top <= 0.1 && c.scales.len() >= 3,
        "ドロップの進行 {} 種類・最多 {top:.2}・スケール {:?}",
        drops.len(),
        c.scales
    );
}
