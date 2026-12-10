//! 音作り (チェーン・プリセット・楽器系の音源・変わり目の FX・ジャンル固有の音色) の回帰テスト

use super::common::*;
use crate::compose::*;
use std::collections::BTreeSet;

/// 音作り: チェーンとオートメーションの参照が描画側で解決でき、役割どおりのチェーンが書かれている
#[test]
fn sound_chains() {
    use crate::fx::FxSpec;
    let mut leads = BTreeSet::new();
    for g in GENRES {
        for seed in SEEDS.iter().copied().chain(100..110) {
            let s = generate(g, seed, &Options::default());
            // オートメーション先 (fx.reverb.mix など) とサイドチェインの参照を描画側で検証する
            crate::render::Renderer::new(&s).unwrap_or_else(|e| panic!("{g:?} {seed}: {e}"));
            let reverbs = s
                .tracks
                .iter()
                .flat_map(|t| &t.fx)
                .filter(|f| matches!(f, FxSpec::Reverb(_)))
                .count();
            let haas = s
                .tracks
                .iter()
                .flat_map(|t| &t.fx)
                .any(|f| matches!(f, FxSpec::Haas(_)));
            assert!(!haas, "{g:?} {seed}: haas は使わない (モノラル互換)");
            let y = s.to_yaml().unwrap();
            if g == Genre::Chiptune {
                assert_eq!(reverbs, 0, "{g:?} {seed}: チップチューンにリバーブ");
            } else {
                assert!(
                    // ダンス系はビルドのメロディ (vox) のリバーブで 1 本増えた
                    (3..=7).contains(&reverbs),
                    "{g:?} {seed}: リバーブ {reverbs} 本"
                );
            }
            for t in &s.tracks {
                let has = |name: &str| t.fx.iter().any(|f| f.name() == name);
                let sidechained = t.fx.iter().any(|f| {
                    matches!(f, FxSpec::Comp(c) if c.source.starts_with("kick"))
                        || matches!(f, FxSpec::Duck(d) if d.source.starts_with("kick"))
                });
                match t.name.as_str() {
                    // 低域 (キック・ベース) は中央・ドライ。他のパートは eq か filter で低域を切る
                    "kick" | "kick_sc" | "bass" | "sub" | "tri" => {
                        assert!(!has("reverb") && t.pan == 0.0, "{g:?} {seed}: {}", t.name)
                    }
                    _ if g != Genre::Chiptune => {
                        assert!(
                            has("eq") || has("filter"),
                            "{g:?} {seed}: {} に eq が無い",
                            t.name
                        )
                    }
                    _ => {}
                }
                if g != Genre::Chiptune
                    && matches!(
                        t.name.as_str(),
                        "bass" | "sub" | "pad" | "pad2" | "chords" | "lead"
                    )
                {
                    assert!(
                        sidechained,
                        "{g:?} {seed}: {} にサイドチェインが無い",
                        t.name
                    );
                }
                if t.name == "lead"
                    && let crate::score::Instrument::Synth(p) = &t.inst
                {
                    leads.insert((g as u8, format!("{:?}{:?}", p.preset, p.osc2_level)));
                }
            }
            // ADSR は譜面に明示される
            assert!(
                y.contains("attack:") && y.contains("release:"),
                "{g:?} {seed}"
            );
        }
    }
    // 曲ごとの個性: チップチューン以外はシードによってリードの音色が変わる
    for g in [Genre::House, Genre::Trance, Genre::Edm, Genre::Eurobeat] {
        let n = leads.iter().filter(|x| x.0 == g as u8).count();
        assert!(n >= 2, "{g:?}: リードの音色が 1 種類しかない");
    }
}

/// 追加したプリセット・ドラムキット・FX 音源を単体で描画して、無音でない・クリップしない・NaN なし・
/// 音量が揃っている (同じ役割の既存の音色やキットとの差) を確かめる
#[test]
fn new_sounds_sane() {
    let mut bad = vec![];
    // (プリセット, オクターブ下げ, 比べる既存プリセット)
    let presets = [
        ("house_piano", 0, "fm_epiano"),
        ("house_organ", 0, "organ"),
        ("house_organ_bass", 2, "fm_bass"),
        ("house_stab", 0, "stab"),
        ("house_fm_bass", 2, "fm_bass"),
        ("trance_rolling_bass", 2, "fm_bass"),
        ("trance_pluck", 0, "pluck"),
        ("trance_gate", 0, "supersaw"),
        ("trance_lead", 0, "supersaw"),
        ("bigroom_lead", 0, "supersaw"),
        ("bigroom_pluck", 0, "pluck"),
        ("bigroom_growl", 2, "reese"),
        ("euro_brass", 0, "supersaw"),
        ("euro_orch_hit", 0, "stab"),
        ("euro_bass", 2, "fm_bass"),
        ("euro_lead", 0, "supersaw"),
        ("chip_tri", 1, "chip_square"),
        ("chip_pulse12", 0, "chip_square"),
    ];
    let synth = |preset: &str, down: i32| {
        let o = ",".repeat(down as usize);
        let clip =
            format!("{{ notes: \"1{o}:8 3{o} 5{o} 8{o} 5{o} 3{o} 1{o}:4 | [1{o} 3{o} 5{o}]:1\" }}");
        render_one(
            &format!("{{type: synth, preset: {preset}}}"),
            &clip,
            "1",
            "none",
            3,
        )
        .pcm
    };
    for (p, down, base) in presets {
        let x = synth(p, down);
        let r = rms_db(&x);
        let rb = rms_db(&synth(base, down));
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        if !x.iter().all(|v| v.is_finite()) || r < -45.0 || peak > 0.88 || (r - rb).abs() > 6.0 {
            bad.push(format!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2}"));
        }
    }
    // ドラム: キットごとに 1 発。basic との差が ±5 dB 以内 (タムはコンガ風などで音域が変わるので ±7 dB)
    let hit = |inst: String| render_one(&inst, "{ notes: \"x:1\" }", "1", "none", 2).pcm;
    for kind in [
        "kick", "snare", "clap", "hat", "open_hat", "tom", "crash", "ride",
    ] {
        let base = rms_db(&hit(format!("{{type: drum, kind: {kind}}}")));
        for kit in ["house", "trance", "bigroom", "euro", "chip"] {
            let noise = if kit == "chip" { "lfsr" } else { "white" };
            let x = hit(format!(
                "{{type: drum, kind: {kind}, kit: {kit}, noise: {noise}}}"
            ));
            let r = rms_db(&x);
            let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
            let tol = if kind == "tom" { 7.0 } else { 5.0 };
            if !x.iter().all(|v| v.is_finite()) || peak > 0.88 || (r - base).abs() > tol {
                bad.push(format!(
                    "{kind}/{kit}: RMS {r:.1} (basic {base:.1}) peak {peak:.2}"
                ));
            }
        }
    }
    // 新しい種類 (長さのある FX は 1 小節)
    for kind in [
        "rim",
        "cowbell",
        "impact",
        "sub_drop",
        "uplifter",
        "downlifter",
    ] {
        let x = render_one(
            &format!("{{type: drum, kind: {kind}}}"),
            "{ notes: \"x:1\" }",
            "1",
            "none",
            2,
        )
        .pcm;
        let r = rms_db(&x);
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        if !x.iter().all(|v| v.is_finite()) || r < -50.0 || peak > 0.88 {
            bad.push(format!("{kind}: RMS {r:.1} peak {peak:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 逆再生: 配置位置 (小節頭) で終わる clip (pickup = 長さ) に置いた reverse のドラムが、小節頭のサンプルで
/// ちょうど切れ、後半ほど大きい (膨らむ)。ブロックサイズに依らず同じ PCM になる
#[test]
fn reverse_ends_on_bar() {
    for (kind, beats) in [
        ("crash", 4.0f64),
        ("kick", 1.0),
        ("clap", 2.0),
        ("snare", 0.5),
    ] {
        let inst = format!("{{type: drum, kind: {kind}, reverse: true, decay: 3}}");
        let clip = format!("{{ pickup: {beats}, notes: \"x:{beats}b\" }}");
        let y_at = "3";
        let r = render_one(&inst, &clip, y_at, "none", 4);
        let end = r.meta.bars[2] as usize; // 3 小節目の頭
        let start = end - (beats * 48_000.0 * 60.0 / 145.0).round() as usize;
        let mono: Vec<f32> = r.pcm.chunks(2).map(|f| f[0].abs()).collect();
        let last = mono.iter().rposition(|v| *v > 1e-6).unwrap();
        let first = mono.iter().position(|v| *v > 1e-6).unwrap();
        // 最後の音は小節頭の 1 サンプル前 (誤差 0)、最初の音は配置の開始以降
        assert_eq!(
            last + 1,
            end,
            "{kind}: 終わりが {} サンプルずれた",
            last as i64 + 1 - end as i64
        );
        assert!(first + 1 >= start, "{kind}: 開始より前に鳴った");
        let half = (start + end) / 2;
        let e = |a: usize, b: usize| mono[a..b].iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
        assert!(
            e(half, end) > e(start, half),
            "{kind}: 後半が前半より小さい"
        );
        // ブロックサイズ非依存
        let s = Score::from_yaml(&format!(
            "title: t\ngenre: trance\nbars: 4\ntempo: [{{at: 1, bpm: 145}}]\nkey: [{{at: 1, root: A3, scale: minor}}]\nclips:\n  c: {clip}\ntracks:\n  - name: p\n    inst: {inst}\n    clips: [{{clip: c, at: 3}}]\n"
        ))
        .unwrap();
        let a = crate::render(&s).unwrap().pcm;
        let mut rr = crate::render::Renderer::new(&s).unwrap();
        let mut b = vec![];
        let mut buf = vec![0.0; 2 * 77];
        while let n @ 1.. = rr.render_block(&mut buf) {
            b.extend_from_slice(&buf[..n * 2]);
        }
        assert!(a == b, "{kind}: ブロックサイズで結果が変わった");
    }
}

/// 変わり目の FX トラック
pub(super) const FX_TRACKS: [&str; 10] = [
    "rev_crash",
    "rev_kick",
    "rev_clap",
    "uplift",
    "impact",
    "subdrop",
    "downlift",
    "orch",
    "chip_sweep",
    "chip_fall",
];

/// 変わり目の FX: ジャンルごとに種類が偏らず (4 種類以上、1 種類が 6 割以下)、チップチューンは LFSR の
/// スイープだけ。小節頭で終わる FX は配置位置 (小節頭) で終わり、どれもセクション頭か 8 小節フレーズの頭にある。
/// `--nocapture` で配置の一覧 (ジャンル × 種類 × 境界) を出す
#[test]
fn transition_fx_variety() {
    let mut bad = vec![];
    for g in GENRES {
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        let mut at_kind: BTreeMap<(&str, String), usize> = BTreeMap::new();
        for seed in SEEDS.iter().copied().chain(100..120) {
            let s = generate(g, seed, &Options::default());
            for t in s
                .tracks
                .iter()
                .filter(|t| FX_TRACKS.contains(&t.name.as_str()))
            {
                // オートメーション (ギャップの入力ゲイン) は数えない
                for p in t.clips.iter().filter(|p| p.param.is_none()) {
                    let name = FX_TRACKS.iter().find(|n| **n == t.name).unwrap();
                    *count.entry(name).or_default() += 1;
                    let sec = s.sections.iter().rfind(|x| x.at <= p.at.bar).unwrap();
                    let head = if sec.at == p.at.bar {
                        format!("{:?} 頭", sec.kind)
                    } else {
                        format!("{:?} 内", sec.kind)
                    };
                    *at_kind.entry((name, head)).or_default() += 1;
                    if p.at.beat != 1.0 || (p.at.bar - 1) % 4 != 0 {
                        bad.push(format!("{g:?} {seed}: {} at {}", t.name, p.at));
                    }
                    let c = &s.clips[&p.clip];
                    if t.name.starts_with("rev_") && c.pickup != c.len() {
                        bad.push(format!("{g:?} {seed}: {} が小節頭で終わらない", p.clip));
                    }
                }
            }
        }
        let total: usize = count.values().sum();
        println!("{g:?}: {count:?}");
        for ((k, h), n) in &at_kind {
            println!("  {k} @ {h}: {n}");
        }
        if g == Genre::Chiptune {
            if count.keys().any(|k| !k.starts_with("chip_")) || total == 0 {
                bad.push(format!("{g:?}: {count:?}"));
            }
        } else if count.len() < 4 || count.values().any(|&n| n * 10 > total * 6) {
            bad.push(format!("{g:?}: 偏り {count:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 音色の比較に使うパートと、そのパートに鳴らす決まったフレーズ (clip, follow, octave)
pub(super) const TIMBRE_PARTS: &[(&str, &str, Follow, i32)] = &[
    ("kick", "x:1 | .:1", Follow::None, 0),
    ("clap", "x:1 | .:1", Follow::None, 0),
    ("snare", "x:1 | .:1", Follow::None, 0),
    ("hat", "x:1 | .:1", Follow::None, 0),
    ("ohat", "x:1 | .:1", Follow::None, 0),
    ("perc", "x:1 | .:1", Follow::None, 0),
    ("crash", "x:1 | .:1", Follow::None, 0),
    (
        "bass",
        "1:8 1 1 1 1 1 1 1 | 1:8 1 1 1 1 1 1 1",
        Follow::Root,
        -2,
    ),
    ("chords", "[1 3 5]:2 .:2 | [1 3 5]:2 .:2", Follow::Chord, 0),
    ("pad", "[1 3 5]:1 | [1 3 5]:1", Follow::Chord, 0),
    (
        "arp",
        "1:16 3 5 8 1 3 5 8 1 3 5 8 1 3 5 8",
        Follow::Chord,
        0,
    ),
    ("lead", "1:8 3 5 8 5 3 1 . | 5:4 3 1:2", Follow::None, 1),
    ("lead2", "1:8 3 5 8 5 3 1 . | 5:4 3 1:2", Follow::None, 1),
    ("keys", "1:8 3 5 8 5 3 1 . | 5:4 3 1:2", Follow::None, 1),
    ("vox", "1:8 3 5 8 5 3 1 . | 5:4 3 1:2", Follow::None, 1),
];

/// 曲のトラックの音源の呼び名 (プリセット、無ければ波形)
pub(super) fn synth_name(s: &Score, track: &str) -> Option<String> {
    match &s.tracks.iter().find(|t| t.name == track)?.inst {
        crate::score::Instrument::Synth(p) => Some(
            p.preset
                .map_or(format!("osc {:?}", p.osc), |x| format!("{x:?}")),
        ),
        _ => None,
    }
}

/// ハウスらしさ (docs/sound_design.md「ハウス」): ハット・シェイカーは 16 分のスウィング 54〜58 % (キック・クラップ・
/// ベースはストレート)、909 風のキック (頭 120 Hz 以上から 120 ms で 45〜60 Hz、-20 dB まで 200〜450 ms)、ハットは
/// 少し暗く (重心 10.5 kHz 以下)、シェイカーは柔らかい立ち上がりで少し長い。ベースはオルガン / FM が主 (鋸歯状波は 3 割以下)、
/// パッド・リードのリバーブは短め (size 0.75 以下)
#[test]
fn house_sound() {
    use crate::fx::FxSpec;
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let mut bass: BTreeMap<String, usize> = BTreeMap::new();
    for &seed in &seeds {
        let s = generate(Genre::House, seed, &Options::default());
        for t in ["hat", "shaker"] {
            let sw = swing_of(&s, t).unwrap_or(50.0);
            if !(54.0..=58.0).contains(&sw) {
                bad.push(format!("{seed} {t}: スウィング {sw:.1}%"));
            }
        }
        for t in ["kick", "clap", "bass"] {
            if swing_of(&s, t).is_some_and(|x| (x - 50.0).abs() > 0.1) {
                bad.push(format!("{seed} {t}: ストレートでない"));
            }
        }
        *bass.entry(synth_name(&s, "bass").unwrap()).or_default() += 1;
        for t in s
            .tracks
            .iter()
            .filter(|t| matches!(t.name.as_str(), "pad" | "lead"))
        {
            for f in &t.fx {
                if let FxSpec::Reverb(r) = f
                    && r.size > 0.75
                {
                    bad.push(format!("{seed} {}: リバーブ {}", t.name, r.size));
                }
            }
        }
        if seed != seeds[0] {
            continue;
        }
        let one = |t: &str| hit_feats(&solo_pcm(&s, t, "x:1 | .:1", Follow::None, 0).unwrap());
        let (k, h, sh) = (one("kick"), one("hat"), one("shaker"));
        println!("kick {k:?}\nhat {h:?}\nshaker {sh:?}");
        if k.f0[0] < 120.0
            || !(45.0..=60.0).contains(&k.f0[3])
            || !(200.0..=450.0).contains(&k.t20_ms)
        {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
        if h.centroid > 10_500.0 {
            bad.push(format!("ハットの重心 {:.0} Hz", h.centroid));
        }
        if sh.attack_ms < 1.0 || sh.t20_ms < 60.0 || sh.centroid > h.centroid {
            bad.push(format!("シェイカー {sh:?}"));
        }
    }
    let saw = bass.get("osc Saw").copied().unwrap_or(0);
    let main = bass.get("HouseOrganBass").copied().unwrap_or(0)
        + bass.get("HouseFmBass").copied().unwrap_or(0);
    println!("ベース {bass:?}");
    if saw * 10 > seeds.len() * 3 || main * 2 < seeds.len() {
        bad.push(format!("ベース {bass:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーロビートの形の集計: ハットの基本形・ベースのパターン・リフの音価・リードの音色
#[derive(Default)]
pub(super) struct EuroShape {
    /// サビ・リフの拍のうち、ハットが 16 分の 1・2 つ目、オープンが 3 つ目、4 つ目が休みの拍の割合
    pub(super) hat_basic: f64,
    /// ベースが鳴る小節のパターン別の割合
    pub(super) bass: BTreeMap<String, f64>,
    /// リフ (lead のシンセリフ区間) の音価別の音数の割合
    pub(super) riff_len: BTreeMap<String, f64>,
    /// リード (lead トラック) の音色別の曲数
    pub(super) lead: BTreeMap<String, usize>,
    /// サビ (lead) の 16 分音符の割合 (歌メロ相当は 16 分主体にしない)
    pub(super) sabi16: f64,
}

pub(super) fn euro_shape(seeds: &[u64]) -> EuroShape {
    use crate::score::Instrument;
    let mut r = EuroShape::default();
    let (mut beats, mut basic) = (0usize, 0usize);
    let (mut sabi_n, mut sabi16, mut riff_n) = (0usize, 0usize, 0usize);
    for &seed in seeds {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let hat = stats::expand(&s, "hat");
        let ohat = stats::expand(&s, "ohat");
        let lead = stats::expand(&s, "lead");
        let at_beat = |v: &[stats::Ev], b: f64| -> Vec<f64> {
            v.iter()
                .filter(|e| e.beat >= b - 1e-6 && e.beat < b + 1.0 - 1e-6)
                .map(|e| ((e.beat - b) * 4.0).round())
                .collect()
        };
        for sec in &s.sections {
            let riff = sec.name.starts_with("synth riff");
            let sabi = sec.name.starts_with("sabi");
            if !riff && !sabi {
                continue;
            }
            let b0 = (sec.at - 1) as f64 * 4.0;
            let b1 = b0 + sec.bars as f64 * 4.0;
            for k in 0..sec.bars * 4 {
                let b = b0 + k as f64;
                let (h, o) = (at_beat(&hat, b), at_beat(&ohat, b));
                if h.is_empty() && o.is_empty() {
                    continue; // キメ
                }
                beats += 1;
                basic += (h == [0.0, 1.0] && o == [2.0]) as usize;
            }
            for e in lead.iter().filter(|e| e.beat >= b0 && e.beat < b1) {
                let q = (e.dur * 4.0).round() as i32;
                if riff {
                    riff_n += 1;
                    let k = match q {
                        1 => "16 分",
                        2 => "8 分",
                        3 => "付点 8 分",
                        4 => "4 分",
                        _ => "それより長い",
                    };
                    *r.riff_len.entry(k.into()).or_default() += 1.0;
                } else {
                    sabi_n += 1;
                    sabi16 += (q == 1) as usize;
                }
            }
        }
        let t = s.tracks.iter().find(|t| t.name == "bass").unwrap();
        for p in t.clips.iter().filter(|p| p.param.is_none()) {
            if p.clip.starts_with("fill_") {
                continue;
            }
            let name = p.clip.strip_suffix("_f").unwrap_or(&p.clip).to_string();
            *r.bass.entry(name).or_default() += p.loops as f64 * s.clips[&p.clip].body_len() / 4.0;
        }
        let l = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        let name = match &l.inst {
            Instrument::Synth(p) => p.preset.map_or("(なし)".into(), |x| format!("{x:?}")),
            _ => "?".into(),
        };
        *r.lead.entry(name).or_default() += 1;
    }
    r.hat_basic = basic as f64 / beats.max(1) as f64;
    let tb: f64 = r.bass.values().sum();
    r.bass.values_mut().for_each(|v| *v /= tb);
    r.riff_len
        .values_mut()
        .for_each(|v| *v /= riff_n.max(1) as f64);
    r.sabi16 = sabi16 as f64 / sabi_n.max(1) as f64;
    r
}

/// ユーロビートの形 (25 曲): サビ・リフのハットは C C O - の基本形、ベースは裏打ちが主でオクターブ系も残る、
/// リフは 16 分主体でサビ (歌メロ相当) は 16 分主体にしない、リードは既定の厚いリード (euro_thick_lead) が多数で、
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
        ("サビの 16 分", r.sabi16 <= 0.2),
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

/// トラックを決まったフレーズ (TIMBRE_PARTS) でソロ描画した RMS (dBFS)。トラックの音量は残し、サイドチェインは外す
pub(super) fn solo_rms(s: &Score, track: &str) -> Option<f64> {
    let &(_, text, follow, octave) = TIMBRE_PARTS.iter().find(|p| p.0 == track)?;
    let pcm = solo_pcm(s, track, text, follow, octave)?;
    // 鳴っている 2 小節の RMS
    let n = (2.0 * 4.0 * 60.0 / 145.0 * 48000.0) as usize * 2;
    Some(rms_db(&pcm[..n.min(pcm.len())]))
}

/// 曲のトラック (音源・チェーン・音量) で `text` を 145 BPM・3 小節 (コード 1 | 6 | 1) でソロ描画したステレオ PCM。
/// サイドチェイン (他トラックを参照する comp / duck) とパンは外し、マスターは素通し
pub(super) fn solo_pcm(
    s: &Score,
    track: &str,
    text: &str,
    follow: Follow,
    octave: i32,
) -> Option<Vec<f32>> {
    let mut t = s.tracks.iter().find(|t| t.name == track)?.clone();
    t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
    t.pan = 0.0;
    t.clips = vec![Placement {
        clip: "c".into(),
        at: Pos::START,
        loops: 1,
        transpose: 0,
        octave,
        follow,
        param: None,
    }];
    let mut x = s.clone();
    x.bars = 3;
    x.tempo = vec![TempoChange {
        at: Pos::START,
        bpm: 145.0,
    }];
    x.key.truncate(1);
    x.chords = vec![ChordProg {
        at: 1,
        prog: ChordBars::parse("1 | 6 | 1").unwrap(),
    }];
    x.sections.clear();
    x.clips = BTreeMap::from([(
        "c".to_string(),
        Clip {
            pickup: 0.0,
            notes: Some(NoteSeq::parse(text).unwrap()),
            env: None,
            curve: Curve::Lin,
        },
    )]);
    x.tracks = vec![t];
    x.master.fx.clear();
    x.master.clips.clear();
    x.master.volume = 1.0;
    Some(crate::render(&x).unwrap().pcm)
}

/// 1 発 (または 1 フレーズの頭の音) の特徴量 (docs/sound_design.md「ジャンル別の音源の現状」)
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Hit {
    /// 描画した区間全体の RMS (dBFS、トラックの音量込み)
    pub(super) rms: f64,
    /// <120 / 120–500 / 500–2k / 2k–8k / >8k Hz のエネルギー比 (dB、全体比)
    pub(super) bands: [f64; 5],
    /// スペクトル重心の近似 (Hz。帯域の中心の log2 をエネルギーで重み付け)
    pub(super) centroid: f64,
    /// 発音 (1 ms 窓でピークの -40 dB を超えた所) から、最初の音 (150 ms 以内) のピークの -6 dB に達するまで (ms)
    pub(super) attack_ms: f64,
    /// ピークから -20 dB / -40 dB に落ちるまで (ms、5 ms 窓)
    pub(super) t20_ms: f64,
    pub(super) t40_ms: f64,
    /// 600 Hz 以下の基音の周波数 (Hz): 発音から 5 / 20 / 60 / 120 ms の位置 (上向きのゼロ交差の間隔から。キック用)
    pub(super) f0: [f64; 4],
}

pub(super) fn hit_feats(pcm: &[f32]) -> Hit {
    let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    let m = measure(pcm);
    let centers = [60.0f64, 250.0, 1000.0, 4000.0, 12000.0];
    let w: Vec<f64> = m.bands.iter().map(|d| 10f64.powf(d / 10.0)).collect();
    let centroid = 2f64.powf(
        w.iter()
            .zip(centers)
            .map(|(w, c)| w * c.log2())
            .sum::<f64>()
            / w.iter().sum::<f64>().max(1e-12),
    );
    let pw = |n: usize| -> Vec<f64> {
        mono.chunks(n)
            .map(|c| c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / c.len() as f64)
            .collect()
    };
    let ms1 = pw(48);
    let pk1 = ms1.iter().cloned().fold(0.0, f64::max);
    let on = ms1.iter().position(|v| *v > pk1 * 1e-4).unwrap_or(0);
    // 最初の音のピーク (発音から 150 ms 以内) の -6 dB まで
    let first = &ms1[on..(on + 150).min(ms1.len())];
    let pk = first.iter().cloned().fold(0.0, f64::max);
    let half = first.iter().position(|v| *v > pk * 0.25).unwrap_or(0);
    let ms5 = pw(240);
    let (pi, pk) = ms5
        .iter()
        .enumerate()
        .fold((0, 0.0), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
    let below = |r: f64| {
        ms5[pi..]
            .iter()
            .position(|v| *v < pk * r)
            .unwrap_or(ms5.len() - pi) as f64
            * 5.0
    };
    // 基音: 600 Hz のローパス (クリック・ノイズを除く) の上向きのゼロ交差 (線形補間) の間隔
    let lo = lowpass(&mono, 600.0);
    let start = on * 48;
    let mut cross = vec![];
    for i in start.max(1)..lo.len() {
        if lo[i - 1] < 0.0 && lo[i] >= 0.0 {
            let fr = lo[i - 1] / (lo[i - 1] - lo[i]);
            cross.push((i as f64 - 1.0 + fr as f64 - start as f64) / 48.0);
        }
    }
    let f_at = |ms: f64| {
        cross
            .windows(2)
            .find(|w| w[1] >= ms)
            .map_or(0.0, |w| 1000.0 / (w[1] - w[0]))
    };
    Hit {
        rms: m.rms_db,
        bands: m.bands,
        centroid,
        attack_ms: half as f64,
        t20_ms: below(0.01),
        t40_ms: below(1e-4),
        f0: [f_at(5.0), f_at(20.0), f_at(60.0), f_at(120.0)],
    }
}

/// トラックの 16 分の裏 (拍の 1/4・3/4) の音が、8 分の中のどこに来るか (%、50 = ストレート、66.7 = 3 連のシャッフル)。
/// 16 分の裏の音が無ければ None
pub(super) fn swing_of(s: &Score, track: &str) -> Option<f64> {
    let v: Vec<f64> = stats::expand(s, track)
        .iter()
        .map(|e| (e.beat * 2.0).fract())
        .filter(|x| (0.3..0.8).contains(x))
        .collect();
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64 * 100.0)
}

/// keys / lead2 / vox はジャンルごとに別の音源 (同一音源を共有するジャンルの組が 0) で、音量は音色を変えていない
/// ジャンル (keys: トランス、lead2: EDM、vox: ユーロビート) の同じパートと ±6 dB 以内。vox はダンス系を元から
/// ユーロビートより 3 dB 小さく (0.12 / 0.17) しているので、その差を引いた値と比べる
#[test]
fn melody_parts_per_genre() {
    let mut bad = vec![];
    let dance_vox = 20.0 * (0.12f64 / 0.17).log10();
    for (part, reference, offset) in [
        ("keys", Genre::Trance, 0.0),
        ("lead2", Genre::Edm, 0.0),
        ("vox", Genre::Eurobeat, dance_vox),
    ] {
        let mut insts: Vec<(Genre, BTreeSet<String>)> = vec![];
        let mut rms: Vec<(Genre, f64)> = vec![];
        for g in GENRES {
            let mut set = BTreeSet::new();
            for seed in SEEDS {
                let s = generate(g, seed, &Options::default());
                if let Some(t) = s.tracks.iter().find(|t| t.name == part) {
                    set.insert(format!("{:?}", t.inst));
                    if rms.iter().all(|r| r.0 != g) {
                        rms.push((g, solo_rms(&s, part).unwrap()));
                    }
                }
            }
            insts.push((g, set));
        }
        for i in 0..insts.len() {
            for j in i + 1..insts.len() {
                if !insts[i].1.is_disjoint(&insts[j].1) {
                    bad.push(format!(
                        "{part}: {:?} と {:?} が同じ音源",
                        insts[i].0, insts[j].0
                    ));
                }
            }
        }
        let r0 = rms.iter().find(|r| r.0 == reference).unwrap().1;
        println!("{part}: {rms:.1?}");
        for (g, r) in &rms {
            let want = if *g == reference { r0 } else { r0 + offset };
            if (r - want).abs() > 6.0 {
                bad.push(format!(
                    "{part}: {g:?} {r:.1} dB ({reference:?} {r0:.1} dB)"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 追加したプリセット (euro_hyper_saw / euro_piano) を単体で描画: 無音でない・クリップしない・NaN なし・
/// 同じ役割の既存の音色と ±6 dB 以内
#[test]
fn euro_presets_sane() {
    let mut bad = vec![];
    let one = |preset: &str| {
        render_one(
            &format!("{{type: synth, preset: {preset}}}"),
            "{ notes: \"1:16 3 5 8 5 3 1 3 5:8 3 1:4 | [1 3 5]:1\" }",
            "1",
            "none",
            3,
        )
        .pcm
    };
    for (p, base) in [("euro_hyper_saw", "supersaw"), ("euro_piano", "fm_epiano")] {
        let x = one(p);
        let (r, rb) = (rms_db(&x), rms_db(&one(base)));
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        println!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2}");
        if !x.iter().all(|v| v.is_finite()) || r < -45.0 || peak > 0.88 || (r - rb).abs() > 6.0 {
            bad.push(format!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// チップチューンの PWM のプリセット: NaN なし・既存の chip 系と ±6 dB・ブロックサイズ非依存・幅の変化でクリックが
/// 出ない (隣り合うサンプルの差の最大が、幅を変えないパルス (chip_square) の 1.1 倍以内)
#[test]
fn chip_pwm_presets() {
    let mut bad = vec![];
    let clip = "{ notes: \"1:16 3 5 8 5 3 1 3 5:8 3 1:4 | 1:2. 5:4\" }";
    let yaml = |preset: &str| {
        format!(
            "title: t\ngenre: chiptune\nbars: 3\ntempo: [{{at: 1, bpm: 145}}]\nkey: [{{at: 1, root: A3, scale: minor}}]\nclips:\n  c: {clip}\ntracks:\n  - name: p\n    volume: 0.25\n    inst: {{type: synth, preset: {preset}}}\n    clips: [{{clip: c, at: 1}}]\nmaster: {{volume: 1.0}}\n"
        )
    };
    let jump = |x: &[f32]| {
        x.chunks(2)
            .map(|f| f[0])
            .collect::<Vec<_>>()
            .windows(2)
            .fold(0f32, |m, w| m.max((w[1] - w[0]).abs()))
    };
    let square = crate::render(&Score::from_yaml(&yaml("chip_square")).unwrap())
        .unwrap()
        .pcm;
    for (p, base) in [
        ("chip_pwm_lead", "chip_lead"),
        ("chip_pwm_sweep", "chip_pulse12"),
        ("chip_duty_cycle", "chip_square"),
    ] {
        let s = Score::from_yaml(&yaml(p)).unwrap();
        let x = crate::render(&s).unwrap().pcm;
        let xb = crate::render(&Score::from_yaml(&yaml(base)).unwrap())
            .unwrap()
            .pcm;
        let (r, rb) = (rms_db(&x), rms_db(&xb));
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        println!(
            "{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2} 最大の段差 {:.3} (chip_square {:.3})",
            jump(&x),
            jump(&square)
        );
        if !x.iter().all(|v| v.is_finite()) || peak > 0.88 || (r - rb).abs() > 6.0 {
            bad.push(format!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2}"));
        }
        if jump(&x) > jump(&square) * 1.1 {
            bad.push(format!("{p}: クリック {:.3}", jump(&x)));
        }
        let mut rr = crate::render::Renderer::new(&s).unwrap();
        let mut y = vec![];
        let mut buf = vec![0.0; 2 * 77];
        while let n @ 1.. = rr.render_block(&mut buf) {
            y.extend_from_slice(&buf[..n * 2]);
        }
        if x != y {
            bad.push(format!("{p}: ブロックサイズで結果が変わった"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// チップチューンの作曲で PWM の変種を使う割合 (25 曲): リード・アルペジオ・Pulse2 のそれぞれで PWM 版も従来の音色も使う
#[test]
fn chip_pwm_usage() {
    use crate::score::Instrument;
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..120).collect();
    let mut count: BTreeMap<(&str, String), usize> = BTreeMap::new();
    for &seed in &seeds {
        let s = generate(Genre::Chiptune, seed, &Options::default());
        for name in ["lead", "arp", "pulse2"] {
            if let Some(Instrument::Synth(p)) =
                s.tracks.iter().find(|t| t.name == name).map(|t| &t.inst)
            {
                *count
                    .entry((name, format!("{:?}", p.preset.unwrap())))
                    .or_default() += 1;
            }
        }
    }
    println!("{count:?}");
    let n = |t: &str, p: &str| count.get(&(t, p.to_string())).copied().unwrap_or(0);
    let total = seeds.len();
    for (t, pwm, old) in [
        ("lead", "ChipPwmLead", "ChipLead"),
        ("arp", "ChipPwmSweep", "ChipPulse12"),
        ("pulse2", "ChipDutyCycle", "ChipSquare"),
    ] {
        assert!(
            n(t, pwm) * 5 >= total && n(t, old) * 5 >= total,
            "{t}: {pwm} {} / {old} {}",
            n(t, pwm),
            n(t, old)
        );
    }
}

/// 配置した track の param のオートメーションの、`bar` 小節目の頭から始まる env の (最初の値, 最後の値)
pub(super) fn auto_at(s: &Score, track: &str, param: &str, bar: u32) -> Option<(f32, f32)> {
    let t = s.tracks.iter().find(|t| t.name == track)?;
    let p = t
        .clips
        .iter()
        .find(|c| c.param.as_deref() == Some(param) && c.at == Pos::bar(bar))?;
    let env = s.clips[&p.clip].env.as_ref()?;
    Some((env.0.first()?.1, env.0.last()?.1))
}

/// トランスのブレイク明けのビルド: 多くはキックがハイパス (+ 音量) でフェードインし、次のセクションの頭で元の
/// ハイパス・音量・ダッキングの深さに戻る。ハウス・EDM には入れない。
/// `--nocapture` で型の数と、フェードした曲の描画の RMS を出す
#[test]
fn trance_kick_fade() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..120).collect();
    let (mut builds, mut faded, mut with_vol) = (0, 0, 0);
    let mut bad = vec![];
    let mut sample = None;
    for &seed in &seeds {
        let s = generate(Genre::Trance, seed, &Options::default());
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        let hp0 = kick
            .fx
            .iter()
            .find_map(|f| match f {
                crate::fx::FxSpec::Eq(q) => Some(q.hp),
                _ => None,
            })
            .unwrap();
        for w in s.sections.windows(2) {
            if !(w[0].name.starts_with("break") && w[1].name.starts_with("build")) {
                continue;
            }
            builds += 1;
            let (a, e) = (w[1].at, w[1].at + w[1].bars);
            let Some((from, to)) = auto_at(&s, "kick", "fx.eq.hp", a) else {
                continue;
            };
            faded += 1;
            sample.get_or_insert(seed);
            if from < 300.0 || (to - hp0).abs() > 1e-3 {
                bad.push(format!("{seed}: ハイパス {from} → {to}"));
            }
            if auto_at(&s, "kick", "fx.eq.hp", e) != Some((hp0, hp0)) {
                bad.push(format!("{seed}: {e} 小節目でハイパスが戻らない"));
            }
            if auto_at(&s, "kick", "volume", a).is_some() {
                with_vol += 1;
                if auto_at(&s, "kick", "volume", e) != Some((kick.volume, kick.volume)) {
                    bad.push(format!("{seed}: {e} 小節目で音量が戻らない"));
                }
            }
            if let Some(pad) = s.tracks.iter().find(|t| t.name == "pad") {
                let d = pad.fx.iter().find_map(|f| match f {
                    crate::fx::FxSpec::Duck(d) => Some(d.depth),
                    _ => None,
                });
                if let Some(d) = d
                    && auto_at(&s, "pad", "fx.duck.depth", e).map(|x| x.1) != Some(d)
                {
                    bad.push(format!("{seed}: パッドのダッキングが戻らない"));
                }
            }
        }
    }
    println!("ブレイク明けのビルド {builds}、フェード {faded} (音量も {with_vol})");
    if builds == 0 || faded * 10 < builds * 6 || faded == builds {
        bad.push(format!("フェードの割合 {faded}/{builds}"));
    }
    for g in [Genre::House, Genre::Edm] {
        for seed in SEEDS {
            let s = generate(g, seed, &Options::default());
            let k = s.tracks.iter().find(|t| t.name == "kick").unwrap();
            if k.clips
                .iter()
                .any(|c| c.param.as_deref() == Some("fx.eq.hp"))
            {
                bad.push(format!("{g:?} {seed}: キックのフェードがある"));
            }
        }
    }
    // フェードした曲を描画: NaN なし・RMS -17〜-14 dBFS
    let s = generate(Genre::Trance, sample.unwrap(), &Options::default());
    let pcm = crate::render(&s).unwrap().pcm;
    // キックだけの小節ごとの RMS (ビルドの頭 → 終わり → ドロップ)
    let mut k = s.clone();
    k.tracks.retain(|t| t.name == "kick");
    let r = crate::render(&k).unwrap();
    let w = s
        .sections
        .windows(2)
        .find(|w| {
            w[0].name.starts_with("break")
                && w[1].name.starts_with("build")
                && auto_at(&s, "kick", "fx.eq.hp", w[1].at).is_some()
        })
        .unwrap();
    let bar_rms = |bar: u32| {
        let (a, b) = (r.meta.bars[bar as usize - 1], r.meta.bars[bar as usize]);
        rms_db(&r.pcm[a as usize * 2..b as usize * 2])
    };
    let (a, e) = (w[1].at, w[1].at + w[1].bars);
    println!(
        "キックの RMS: ビルド 1 小節目 {:.1} / {} 小節目 {:.1} / 最後の 1 つ前 {:.1} / ドロップ頭 {:.1} dB",
        bar_rms(a),
        a + w[1].bars / 2,
        bar_rms(a + w[1].bars / 2),
        bar_rms(e - 2),
        bar_rms(e)
    );
    let r = rms_db(&pcm);
    println!("seed {}: RMS {r:.1} dBFS", sample.unwrap());
    if !pcm.iter().all(|v| v.is_finite()) || !(-17.0..=-14.0).contains(&r) {
        bad.push(format!("RMS {r:.1}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---------------------------------------------------------------------------
// 楽器系の音源 (鍵盤・ストリングス・ギター・ウインドチャイム)
// ---------------------------------------------------------------------------

/// 追加した楽器系のプリセットと、比べる同じ役割の既存プリセット
pub(super) const INSTRUMENT_PRESETS: [(&str, &str); 12] = [
    ("rhodes", "fm_epiano"),
    ("wurli", "fm_epiano"),
    ("grand_piano", "house_piano"),
    ("soft_piano", "fm_epiano"),
    ("string_stac", "stab"),
    ("string_legato", "string_pad"),
    ("string_pizz", "pluck"),
    ("string_trem", "string_pad"),
    ("gtr_power", "ks_pluck"),
    ("gtr_mute", "pluck"),
    ("gtr_lead", "ks_pluck"),
    ("gtr_clean", "ks_pluck"),
];

pub(super) const INST_PHRASE: &str = "1:8 3 5 8 5 3 1:4 | [1 3 5]:1";

/// 音域の両端 (2 オクターブ下の和音と 2〜3 オクターブ上の速い音)
pub(super) const INST_EXTREMES: &str = "[1,, 5,,]:2 1,,:2 | 1'':16 3'' 5'' 1''' 5'' 3'' 1'':8 .:4.";

/// 譜面をブロックサイズ block で描画する
pub(super) fn render_blocks(s: &Score, block: usize) -> Vec<f32> {
    let mut rr = crate::render::Renderer::new(s).unwrap();
    let mut y = vec![];
    let mut buf = vec![0.0; 2 * block];
    while let n @ 1.. = rr.render_block(&mut buf) {
        y.extend_from_slice(&buf[..n * 2]);
    }
    y
}

pub(super) fn one_score(inst: &str, notes: &str, bars: u32) -> Score {
    let y = format!(
        "title: t\ngenre: trance\nbars: {bars}\ntempo: [{{at: 1, bpm: 145}}]\nkey: [{{at: 1, root: A3, scale: minor}}]\nchords: [{{at: 1, prog: \"1\"}}]\nclips:\n  c: {{ notes: \"{notes}\" }}\ntracks:\n  - name: p\n    volume: 0.25\n    inst: {inst}\n    clips: [{{clip: c, at: 1}}]\nmaster: {{volume: 1.0}}\n"
    );
    Score::from_yaml(&y).unwrap_or_else(|e| panic!("{inst}: {e}"))
}

pub(super) fn rms_lin(x: &[f32]) -> f64 {
    (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

/// 楽器系のプリセットとウインドチャイムを単体で描画: NaN/Inf なし・クリップしない・同じ役割の既存の音色と ±6 dB・
/// ブロックサイズ非依存・音域の両端で破綻しない (有限・無音でない・ピーク 0.95 以下)。チャイムは左右に広がる
#[test]
fn instrument_presets_sane() {
    let mut bad = vec![];
    let peak = |x: &[f32]| x.iter().fold(0f32, |m, v| m.max(v.abs()));
    let finite = |x: &[f32]| x.iter().all(|v| v.is_finite());
    for (p, base) in INSTRUMENT_PRESETS {
        let inst = format!("{{type: synth, preset: {p}}}");
        let s = one_score(&inst, INST_PHRASE, 3);
        let x = crate::render(&s).unwrap().pcm;
        let xb = crate::render(&one_score(
            &format!("{{type: synth, preset: {base}}}"),
            INST_PHRASE,
            3,
        ))
        .unwrap()
        .pcm;
        let (r, rb) = (rms_db(&x), rms_db(&xb));
        println!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {:.2}", peak(&x));
        if !finite(&x) || peak(&x) > 0.88 || (r - rb).abs() > 6.0 {
            bad.push(format!(
                "{p}: RMS {r:.1} ({base} {rb:.1}) peak {:.2}",
                peak(&x)
            ));
        }
        if render_blocks(&s, 77) != x {
            bad.push(format!("{p}: ブロックサイズで結果が変わった"));
        }
        let e = crate::render(&one_score(&inst, INST_EXTREMES, 3))
            .unwrap()
            .pcm;
        let half = e.len() / 3;
        let (lo, hi) = (rms_db(&e[..half]), rms_db(&e[half..2 * half]));
        println!(
            "  両端: 低音 {lo:.1} / 高音 {hi:.1} dB, peak {:.2}",
            peak(&e)
        );
        if !finite(&e) || peak(&e) > 0.95 || lo < -60.0 || hi < -60.0 {
            bad.push(format!(
                "{p}: 両端 低音 {lo:.1} 高音 {hi:.1} peak {:.2}",
                peak(&e)
            ));
        }
    }
    // ウインドチャイム: 向き・粒の数・ばらつき・逆再生
    let crash = rms_db(
        &crate::render(&one_score("{type: drum, kind: crash}", "x:1", 3))
            .unwrap()
            .pcm,
    );
    for inst in [
        "{type: drum, kind: wind_chime}",
        "{type: drum, kind: wind_chime, dir: down, grains: 20, jitter: 0.8}",
        "{type: drum, kind: wind_chime, dir: random, tune: 7, decay: 2}",
        "{type: drum, kind: wind_chime, reverse: true}",
    ] {
        let s = one_score(inst, "x:1", 3);
        let x = crate::render(&s).unwrap().pcm;
        let r = rms_db(&x);
        let (l, rr): (Vec<f32>, Vec<f32>) = x.chunks(2).map(|f| (f[0], f[1])).unzip();
        let corr = l.iter().zip(&rr).map(|(a, b)| (a * b) as f64).sum::<f64>()
            / (rms_lin(&l) * rms_lin(&rr) * l.len() as f64).max(1e-20);
        println!(
            "{inst}: RMS {r:.1} (crash {crash:.1}) peak {:.2} 左右の相関 {corr:.2}",
            peak(&x)
        );
        if !finite(&x) || peak(&x) > 0.88 || (r - crash).abs() > 6.0 || corr > 0.9 {
            bad.push(format!(
                "{inst}: RMS {r:.1} peak {:.2} corr {corr:.2}",
                peak(&x)
            ));
        }
        if render_blocks(&s, 77) != x {
            bad.push(format!("{inst}: ブロックサイズで結果が変わった"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// リードの厚みの指標 (docs/metrics.md)。`LEAD_PHRASE` (16 分のリフ 1 小節 + 全音符 1 小節 (A5) + 休み 1 小節) を
/// 描画したステレオ PCM から測る
#[derive(Debug, Clone, Copy)]
pub(super) struct LeadFeats {
    pub(super) rms: f64,
    /// 200 Hz〜1 kHz (胴) と 2〜8 kHz (輝き) のエネルギー (全体比 dB)
    pub(super) body: f64,
    pub(super) air: f64,
    /// 倍音の密度: 全音符の持続部 (8192 サンプル) のスペクトルで、100 Hz〜8 kHz のうち最大の -40 dB 以上の帯域幅 (Hz)
    pub(super) density: f64,
    /// L/R の相関と、モノラル化での低下 (dB)
    pub(super) corr: f64,
    pub(super) mono_db: f64,
    /// 最初の音の立ち上がり (1 ms ごとのパワーが最初の 60 ms の最大の半分に届くまでの ms)
    pub(super) rise_ms: f64,
}

pub(super) const LEAD_PHRASE: &str =
    "1':16 3' 5' 8' 5' 3' 1' 3' 5' 3' 1' 3' 5' 8' 5' 3' | 1'':1 | .:1";

pub(super) fn lead_feats(pcm: &[f32]) -> LeadFeats {
    let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    let e = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let total = e(&mono).max(1e-12);
    let below = |f: f32| e(&lowpass(&mono, f));
    let db = |x: f64| 10.0 * (x.max(1e-12) / total).log10();
    let m = measure(pcm);
    // 全音符 (2 小節目) の頭から 0.4 秒後
    let at = (4.0 * 60.0 / 145.0 * 48000.0 + 0.4 * 48000.0) as usize;
    let n = 8192;
    let seg = &mono[at..at + n];
    let df = 48000.0 / n as f64;
    let tau = std::f64::consts::TAU;
    let mags: Vec<f64> = ((100.0 / df) as usize..(8000.0 / df) as usize)
        .map(|k| {
            let w = tau * k as f64 / n as f64;
            let (mut re, mut im) = (0f64, 0f64);
            for (i, &x) in seg.iter().enumerate() {
                let h = 0.5 - 0.5 * (tau * i as f64 / n as f64).cos();
                let (s, c) = (w * i as f64).sin_cos();
                re += x as f64 * h * c;
                im -= x as f64 * h * s;
            }
            re * re + im * im
        })
        .collect();
    let mx = mags.iter().cloned().fold(0.0, f64::max);
    let density = mags.iter().filter(|&&p| p > mx * 1e-4).count() as f64 * df;
    let fr: Vec<f64> = mono[..48 * 60].chunks(48).map(e).collect();
    let pk = fr.iter().cloned().fold(0.0, f64::max);
    let rise = fr.iter().position(|&p| p >= pk * 0.5).unwrap_or(0) as f64;
    LeadFeats {
        rms: m.rms_db,
        body: db(below(1000.0) - below(200.0)),
        air: db(below(8000.0) - below(2000.0)),
        density,
        corr: m.corr,
        mono_db: m.mono_db,
        rise_ms: rise,
    }
}

/// 厚いリード (euro_thick_lead): NaN なし・音域の両端で破綻しない・ブロックサイズによらず同じ PCM・
/// 厚みの指標 (胴・倍音の密度) が従来のシンセリフ用 (euro_hyper_saw) より上で、芯は中央 (左右の相関 0.8 以上・モノラル化で -1 dB 以内。曲のモノラル互換の余裕を食わない)
#[test]
fn euro_thick_lead() {
    let peak = |x: &[f32]| x.iter().fold(0f32, |m, v| m.max(v.abs()));
    let one = |p: &str, notes: &str| one_score(&format!("{{type: synth, preset: {p}}}"), notes, 3);
    let s = one("euro_thick_lead", LEAD_PHRASE);
    let x = crate::render(&s).unwrap().pcm;
    let old = crate::render(&one("euro_hyper_saw", LEAD_PHRASE))
        .unwrap()
        .pcm;
    let (t, h) = (lead_feats(&x), lead_feats(&old));
    println!("thick {t:?}\nhyper {h:?}");
    assert!(x.iter().all(|v| v.is_finite()) && peak(&x) < 0.88);
    assert!(render_blocks(&s, 77) == x, "ブロックサイズで結果が変わった");
    let ex = crate::render(&one("euro_thick_lead", INST_EXTREMES))
        .unwrap()
        .pcm;
    let half = ex.len() / 3;
    assert!(ex.iter().all(|v| v.is_finite()) && peak(&ex) < 0.95);
    assert!(rms_db(&ex[..half]) > -60.0 && rms_db(&ex[half..2 * half]) > -60.0);
    assert!(
        (t.rms - h.rms).abs() < 6.0,
        "音量 {:.1} / {:.1}",
        t.rms,
        h.rms
    );
    assert!(t.body > h.body + 1.5, "胴 {:.1} / {:.1}", t.body, h.body);
    assert!(
        t.density > h.density * 1.2,
        "密度 {} / {}",
        t.density,
        h.density
    );
    assert!(t.mono_db > -1.0 && t.corr > 0.8, "{t:?}");
}
