//! 音作り (チェーン・プリセット・楽器系の音源・変わり目の FX・ジャンル固有の音色) の回帰テスト

use super::common::*;
use crate::compose::internals::sound::REV_SWELL;
use crate::compose::internals::*;
use crate::compose::public::*;
use crate::score::{
    ChordBars, ChordProg, Clip, Curve, Follow, Instrument, NoteSeq, Placement, Pos, Score, Section,
    SectionKind, TempoChange, Track,
};
use crate::synth::DRUM_VARS;
use std::collections::{BTreeMap, BTreeSet};

/// 音作り: チェーンとオートメーションの参照が描画側で解決でき、役割どおりのチェーンが書かれている
#[test]
fn sound_chains() {
    use crate::fx::FxSpec;
    let mut leads = BTreeSet::new();
    for g in heavy_genres() {
        for seed in SEEDS.iter().copied().chain(100..110) {
            let s = generate(g, seed, &Options::default());
            // オートメーション先 (fx.reverb.mix など) とサイドチェインの参照を描画側で検証する
            crate::render::Renderer::new(&s).unwrap_or_else(|e| panic!("{g:?} {seed}: {e}"));
            // テクノのランブルのリバーブ (100% wet でキックを伸ばす音作り。空間ではない) と、変わり目に 1 回鳴るだけの
            // ウインドチャイムのリバーブは数えない
            // 共有の空間 (段 7) は送るトラックごとに 1 本と数え (インサートの頃と同じ数え方)、オケヒのバスのリバーブも数える
            // シマーのバス (`ShareDef::shimmer`) は本数に数えない (ユーザーの決定 2026-12-24)。代わりに 1 曲 1 本まで
            let shim =
                |b: &crate::score::Bus| b.name == crate::compose::internals::sound::space::SHIMMER;
            assert!(
                s.buses.iter().filter(|b| shim(b)).count() <= 1,
                "{g:?} {seed}: シマーのバスが 2 本以上"
            );
            let mut base = s.clone();
            base.buses.retain(|b| !shim(b));
            base.prune_buses();
            let flat = inline_space(&base);
            let reverbs = flat
                .tracks
                .iter()
                .filter(|t| t.name != "rumble" && !t.name.starts_with("chime_"))
                .flat_map(|t| &t.fx)
                .chain(flat.buses.iter().flat_map(|b| &b.fx))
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
                // ユーロビートはリフ (`riff`) とサビの主旋律 (lead) を分けた分 1 本多い (同時には鳴らない)
                // future-bass はきらきらの上物 (`sparkle`) と水滴の音 (`drip`) の分 2 本多い (kawaii の上物。
                // docs/genres/future-bass.md 20.6)。ドロップの和音に重ねるピアノ (`pno`) の分もう 1 本 (同 29 章。どれも共有の
                // バスへの送りで、残響の数は増えない)
                // piano-house はミニ・ブレイクのピアノ (`keys`・`pno`) の分 2 本 (その間、元の主旋律・和音は休む。docs/genres/piano-house.md
                // 18 章)
                // prog-house・uk-hardcore・uplifting・melodic-dubstep はブレイクの主題を移したピアノ (`keys_pno`) の分 1 本 (その間 `keys` は休む)
                let max = match g {
                    Genre::Eurobeat
                    | Genre::ProgHouse
                    | Genre::UkHardcore
                    | Genre::Uplifting
                    | Genre::MelodicDubstep => 8,
                    Genre::PianoHouse => 9,
                    Genre::FutureBass => 10,
                    _ => 7,
                };
                assert!(
                    // ダンス系はビルドのメロディ (vox) のリバーブで 1 本増えた
                    (3..=max).contains(&reverbs),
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
                    // ユーロビートのオケヒの残響を切る鍵 (音量 0、ノートだけを使う)
                    "orch_gate" => assert_eq!(t.volume, 0.0, "{g:?} {seed}"),
                    _ if g != Genre::Chiptune => {
                        assert!(
                            has("eq") || has("filter"),
                            "{g:?} {seed}: {} に eq が無い",
                            t.name
                        )
                    }
                    _ => {}
                }
                // future-bass の和音 (パッド・スーパーソー) はキックで沈めない (キックが和音の打点に合う。
                // docs/genres/future-bass.md 20.7)
                let chord_free =
                    g == Genre::FutureBass && matches!(t.name.as_str(), "pad" | "pad2" | "chords");
                if g != Genre::Chiptune
                    && !chord_free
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
    // 曲ごとの個性: シードによってリードの音色が変わる (チップチューンは矩形波だけ、j-core は FM でプリセットが無い)
    for g in heavy_genres() {
        if matches!(g, Genre::Chiptune | Genre::JCore) {
            continue;
        }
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
        ("orch_hit", 0, "stab"),
        ("euro_bass", 2, "fm_bass"),
        ("euro_lead", 0, "supersaw"),
        ("chip_tri", 1, "chip_square"),
        ("chip_pulse12", 0, "chip_square"),
        ("techno_bass", 2, "fm_bass"),
        ("techno_acid", 2, "acid"),
        ("techno_stab", 0, "stab"),
        ("techno_drone", 0, "pad"),
        ("techno_pluck", 0, "pluck"),
        ("techno_lead", 0, "supersaw"),
        ("techno_keys", 0, "fm_epiano"),
        ("techno_vox", 0, "pad"),
        ("deep_keys", 0, "fm_epiano"),
        ("deep_stab", 0, "stab"),
        ("deep_sub_bass", 2, "fm_bass"),
        ("deep_roll_bass", 2, "fm_bass"),
        ("deep_pad", 0, "pad"),
        ("dub_wobble", 2, "reese"),
        ("dub_sub", 2, "fm_bass"),
        ("dub_pad", 0, "pad"),
        ("dub_lead", 0, "supersaw"),
        ("dub_keys", 0, "fm_epiano"),
        ("dub_reese", 2, "reese"),
        ("dub_siren", 0, "chip_square"),
        ("synth_bass", 2, "fm_bass"),
        ("synth_pad", 0, "pad"),
        ("synth_brass", 0, "supersaw"),
        ("synth_arp", 0, "pluck"),
        ("synth_lead", 0, "supersaw"),
        ("synth_keys", 0, "fm_epiano"),
        ("disco_bass", 2, "fm_bass"),
        ("disco_strings", 0, "pad"),
        ("disco_clav", 0, "stab"),
        ("disco_keys", 0, "fm_epiano"),
        ("disco_gtr", 0, "pluck"),
        ("disco_vox", 0, "supersaw"),
        // サステイン 0 の短いベース・効果音は同じく減衰だけの音と比べる
        ("psy_bass", 2, "techno_acid"),
        ("psy_acid", 1, "acid"),
        ("psy_fm", 0, "pluck"),
        ("psy_lead", 0, "supersaw"),
        ("psy_zap", 0, "orch_hit"),
        // 候補が 1 つだった役割の追加は `new_presets_level_matched` (`NEW_PRESETS`) で見る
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
        for kit in [
            "house", "trance", "bigroom", "euro", "chip", "techno", "deep", "dub", "retro",
            "disco", "psy", "hard", "gabber", "break", "live", "hardcore", "raw", "808",
        ] {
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

/// (追加したプリセット, オクターブ下げ, 比べる既存のプリセット = 同じトラックのもう一方の候補)
pub(super) const NEW_PRESETS: &[(&str, i32, &str)] = &[
    ("synth_saw_bass", 2, "synth_bass"),
    ("synth_poly_pad", 0, "synth_pad"),
    ("synth_square_lead", 0, "synth_lead"),
    ("deep_string_pad", 0, "deep_pad"),
    ("techno_pulse_drone", 0, "techno_drone"),
    ("techno_fm_pluck", 0, "techno_pluck"),
    ("dub_bell_keys", 0, "dub_keys"),
    ("synth_poly_stab", 0, "synth_brass"),
    ("disco_synth_stab", 0, "disco_clav"),
    ("techno_perc_stab", 0, "techno_stab"),
    ("deep_chord_stab", 0, "deep_stab"),
    ("dub_air_pad", 0, "dub_pad"),
    // サイの音色を他のジャンルの候補に (テクノのアルペジオ・トランスのベースとアルペジオ)
    ("psy_acid", 0, "techno_pluck"),
    ("psy_bass", 2, "trance_rolling_bass"),
    ("psy_fm", 0, "trance_pluck"),
];

/// 1 音色のソロ (`new_sounds_sane` と同じフレーズ: 8 分の上下 + 全音符の和音)
pub(super) fn phrase(preset: &str, down: i32) -> Vec<f32> {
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
}

/// (RMS dB, スペクトルの重心の目安 Hz, アタック ms, 和音の減衰 ms, 広がり = 1 − L/R 相関)
pub(super) fn traits(x: &[f32]) -> (f64, f64, f64, f64, f64) {
    let m = measure(x);
    // `MASTER_BANDS` の 20 Hz 以上の 8 帯の中心 (Hz、対数の中点) を帯のエネルギーで重み付けした対数の平均
    let centers = [
        49.0f64, 245.0, 1000.0, 2830.0, 5660.0, 9800.0, 15500.0, 22000.0,
    ];
    let w: Vec<f64> = master_bands(x).0[1..]
        .iter()
        .map(|b| 10f64.powf(b / 10.0))
        .collect();
    let c =
        (w.iter().zip(centers).map(|(w, c)| w * c.ln()).sum::<f64>() / w.iter().sum::<f64>()).exp();
    // 5 ms ごとの RMS の包絡
    let hop = 240;
    let env: Vec<f64> = x
        .chunks(hop * 2)
        .map(|f| (f.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / f.len() as f64).sqrt())
        .collect();
    let ms = |i: usize| i as f64 * 5.0;
    // 最初の音: 頭から 1 音 (8 分 = 0.207 秒) の中の最大の -3 dB に届くまで
    let first = &env[..41];
    let pk = first.iter().cloned().fold(0.0, f64::max);
    let att = first.iter().position(|&v| v >= pk * 0.708).map_or(0.0, ms);
    // 和音 (2 小節目の頭 = 1.655 秒) の最大から -20 dB まで (小節の終わりまでに落ちなければ小節の長さ)
    let (a, e) = (331, 662.min(env.len()));
    let ch = &env[a..e];
    let (ip, cp) = ch
        .iter()
        .enumerate()
        .fold((0, 0.0), |m, (i, &v)| if v > m.1 { (i, v) } else { m });
    let dec = ch[ip..]
        .iter()
        .position(|&v| v < cp * 0.1)
        .map_or(ms(e - a - ip), ms);
    (m.rms_db, c, att, dec, 1.0 - m.corr)
}

/// 追加したプリセット (候補が 1 つだった役割の別案) は、作曲の音量の倍率を掛けると同じフレーズのソロの RMS が
/// もう一方の候補と ±1.5 dB 以内 (曲の中で音色が替わっても音量が揃う)。倍率なしでも `new_sounds_sane` と同じ
/// 無音でない (-45 dB 以上)・クリップしない (peak 0.88 以下)・NaN なし・もう一方の候補と ±6 dB 以内
#[test]
fn new_presets_level_matched() {
    let gain = |p: &str| match p {
        "synth_poly_stab" => crate::compose::internals::sound::POLY_STAB_GAIN,
        "disco_synth_stab" => crate::compose::internals::sound::SYNTH_STAB_GAIN,
        "techno_perc_stab" => crate::compose::internals::sound::PERC_STAB_GAIN,
        "deep_chord_stab" => crate::compose::internals::sound::CHORD_STAB_GAIN,
        "dub_air_pad" => crate::compose::internals::sound::AIR_PAD_GAIN,
        "synth_saw_bass" => crate::compose::internals::sound::SAW_BASS_GAIN,
        "synth_poly_pad" => crate::compose::internals::sound::POLY_PAD_GAIN,
        "synth_square_lead" => crate::compose::internals::sound::SQUARE_LEAD_GAIN,
        "deep_string_pad" => crate::compose::internals::sound::STRING_PAD_GAIN,
        "techno_pulse_drone" => crate::compose::internals::sound::PULSE_DRONE_GAIN,
        "techno_fm_pluck" => crate::compose::internals::sound::FM_PLUCK_GAIN,
        "dub_bell_keys" => crate::compose::internals::sound::BELL_KEYS_GAIN,
        "psy_acid" => crate::compose::internals::sound::PSY_ACID_GAIN,
        "psy_bass" => crate::compose::internals::sound::PSY_ROLL_GAIN,
        "psy_fm" => crate::compose::internals::sound::PSY_FM_ARP_GAIN,
        _ => unreachable!(),
    };
    let mut bad = vec![];
    for &(p, down, base) in NEW_PRESETS {
        let x = phrase(p, down);
        let (r, rb) = (rms_db(&x), rms_db(&phrase(base, down)));
        let d = r + 20.0 * (gain(p) as f64).log10() - rb;
        let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        if d.abs() > 1.5 {
            bad.push(format!("{p}: {base} との差 {d:+.1} dB"));
        }
        if !x.iter().all(|v| v.is_finite()) || r < -45.0 || peak > 0.88 || (r - rb).abs() > 6.0 {
            bad.push(format!("{p}: RMS {r:.1} ({base} {rb:.1}) peak {peak:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 上物の型 (`sound::uppers`) を当てたソロ (`phrase` と同じフレーズ。ベースは 2 オクターブ下)。`shape` が None なら元の音
pub(super) fn shape_phrase(
    track: &str,
    preset: crate::synth::Preset,
    shape: Option<&crate::compose::internals::sound::uppers::Shape>,
) -> Vec<f32> {
    let o = if matches!(track, "bass" | "sub") {
        ",,"
    } else {
        ""
    };
    let notes = format!("1{o}:8 3{o} 5{o} 8{o} 5{o} 3{o} 1{o}:4 | [1{o} 3{o} 5{o}]:1");
    let mut sc = one_score("{type: synth, preset: pad}", &notes, 3);
    let mut sp = crate::synth::Preset::base(Some(preset));
    sp.preset = Some(preset);
    if let Some(x) = shape {
        (x.f)(&mut sp);
    }
    sc.tracks[0].inst = crate::score::Instrument::Synth(sp);
    crate::render(&sc).unwrap().pcm
}

/// 上物の型 (`sound::uppers::TABLE`) をすべて 1 回ずつ描画: NaN なし・無音でない・倍率後の peak が 0.88 か元の音 (素) の peak の大きい方以下・
/// 型の音量の倍率を掛けると同じフレーズのソロの RMS が元の音 (素) と ±1.5 dB 以内 (曲ごとに型が替わっても音量が揃う)
#[test]
fn upper_shapes_sane() {
    use crate::compose::internals::sound::uppers::TABLE;
    // 元の音 (素) は (トラック, プリセット) ごとに 1 回だけ描画する
    let bases: Vec<Vec<f32>> = std::thread::scope(|sc| {
        let hs: Vec<_> = TABLE
            .iter()
            .map(|&(t, p, _)| crate::test_jobs::spawn(sc, move || shape_phrase(t, p, None)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = TABLE
            .iter()
            .zip(&bases)
            .flat_map(|((t, p, xs), z)| xs.iter().map(move |x| (*t, *p, x, z)))
            .map(|(t, p, x, z)| {
                crate::test_jobs::spawn(sc, move || {
                    let y = shape_phrase(t, p, Some(x));
                    let r = rms_db(&y) + 20.0 * (x.gain as f64).log10();
                    let base = rms_db(z);
                    let pk = |v: &[f32]| v.iter().fold(0f32, |m, v| m.max(v.abs()));
                    let (peak, bp) = (pk(&y) * x.gain, pk(z));
                    let ok = y.iter().all(|v| v.is_finite())
                        && r > -45.0
                        && peak <= bp.max(0.88)
                        && (r - base).abs() <= 1.5;
                    (!ok).then(|| {
                        format!(
                            "{t} {p:?} {}: RMS {r:.1} (素 {base:.1}) peak {peak:.2} (素 {bp:.2})",
                            x.name
                        )
                    })
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 逆再生: 配置位置 (小節頭) で終わる clip (pickup = 長さ) に置いた reverse のドラムが、小節頭のサンプルで
/// ちょうど切れ、後半ほど大きい (膨らむ)。リバースシンバルの膨らみのカーブ (`REV_SWELL`) は 2 拍〜4 小節で同じ形 (前半はほぼ聞こえず、
/// 中盤からなめらかに大きくなる。`--nocapture` で全長を 10 等分した各点の大きさ)。ブロックサイズに依らず同じ PCM になる
#[test]
fn reverse_ends_on_bar() {
    for (kind, beats, swell) in [
        ("crash", 4.0f64, 0.0),
        ("kick", 1.0, 0.0),
        ("clap", 2.0, 0.0),
        ("snare", 0.5, 0.0),
        // 膨らみのカーブ付き (リバースシンバルの rev_crash)。4 小節も同じ形で小節頭に終わる
        ("crash", 16.0, REV_SWELL),
        ("crash", 8.0, REV_SWELL),
        ("crash", 4.0, REV_SWELL),
        ("crash", 2.0, REV_SWELL),
    ] {
        let inst = format!("{{type: drum, kind: {kind}, reverse: true, decay: 3, swell: {swell}}}");
        let clip = format!("{{ pickup: {beats}, notes: \"x:{beats}b\" }}");
        // 配置 (終わる位置) は弱起が曲頭より後になる小節 (4 拍までは 3 小節目の頭)
        let at = 2 + (beats / 4.0).ceil() as usize;
        let r = render_one(&inst, &clip, &at.to_string(), "none", at as u32 + 1);
        let end = r.meta.bars[at - 1] as usize; // 配置の小節の頭
        let start = end - (beats * 48_000.0 * 60.0 / 145.0).round() as usize;
        let mono: Vec<f32> = r.pcm.chunks(2).map(|f| f[0].abs()).collect();
        // 最初の音は配置の開始以降、小節頭で切れる: 切れ目の後の 10 ms は前の 10 ms より 15 dB 以上小さい。出力の帯域制限
        // (fx::BandLimit の 20 Hz のハイパス) の尾が切れ目の後に残るので、サンプル単位の一致では見ない (逆再生のキックは
        // ピークの −40 dB を下回るまで 14 ms 掛かり、後の 10 ms は −19 dB。クラッシュは −29 dB)
        let first = mono.iter().position(|v| *v > 1e-6).unwrap();
        let en = |a: usize, b: usize| mono[a..b].iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
        let cut = 10.0 * (en(end, end + 480) / en(end - 480, end).max(1e-20)).log10();
        println!("{kind} {beats} 拍: 切れ目の後 {cut:.1} dB");
        assert!(cut < -15.0, "{kind}: 切れ目の後 {cut:.1} dB");
        assert!(first + 1 >= start, "{kind}: 開始より前に鳴った");
        let half = (start + end) / 2;
        let e = |a: usize, b: usize| mono[a..b].iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
        assert!(
            e(half, end) > e(start, half),
            "{kind}: 後半が前半より小さい"
        );
        // 膨らみのカーブ: 全長を 10 等分した各点 (その点で終わる 20 ms) の大きさ (最大との差 dB)
        if swell > 0.0 {
            let w = 960;
            let pts: Vec<f64> = (1..=10)
                .map(|i| {
                    let b = start + (end - start) * i / 10;
                    10.0 * (e(b - w, b) / w as f64).max(1e-20).log10()
                })
                .collect();
            let mx = pts.iter().cloned().fold(-200.0, f64::max);
            let prof: Vec<String> = pts.iter().map(|v| format!("{:.1}", v - mx)).collect();
            println!("{kind} {beats} 拍 swell {swell}: {}", prof.join(" / "));
            // 感想「前半もう少し小さくして中盤はもう少しなだらかに大きく」: 全長の 30% の点は最大の -20 dB 以下、単調に増え、
            // -30 dB より上では隣り合う点の差が 8 dB 以内 (急に聞こえ始める点が無い)、80% の点で -10 dB 以上 (最後の 2 割で最大へ)
            let d: Vec<f64> = pts.iter().map(|v| v - mx).collect();
            let steep = d
                .windows(2)
                .any(|w| w[1] > -30.0 && w[1] - w[0].max(-30.0) > 8.0);
            assert!(
                d[2] <= -20.0 && d.windows(2).all(|w| w[1] > w[0]) && !steep && d[7] >= -10.0,
                "{kind} {beats} 拍: 膨らみの形 {prof:?}"
            );
        }
        // 膨らみのカーブ: 長さに依らず前半は後半より 9 dB 以上小さい (間延びしない)
        if swell > 0.0 {
            assert!(
                e(half, end) > 8.0 * e(start, half),
                "{kind} {beats} 拍: 前半が大きすぎる"
            );
        }
        // ブロックサイズ非依存
        let s = Score::from_yaml(&format!(
            "title: t\ngenre: uplifting\nbars: {}\ntempo: [{{at: 1, bpm: 145}}]\nkey: [{{at: 1, root: A3, scale: minor}}]\nclips:\n  c: {clip}\ntracks:\n  - name: p\n    inst: {inst}\n    clips: [{{clip: c, at: {at}}}]\n",
            at + 1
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

/// リバースシンバルの長さ (docs/sound_design.md「変わり目の FX」): 2 拍・1 小節・2 小節・4 小節 (ギャップのフィルは半拍・1 拍) のどれかで、曲頭より前から
/// 鳴らない。2 小節以上はドロップ (サビ) の頭かブレイク明けだけ、4 小節は直前のセクションが 16 小節以上のときだけ、
/// 長さは直前のセクションを超えない。ジャンルごとに 2 小節以上が出る。音源は膨らみのカーブ付き (swell)
#[test]
fn rev_crash_lengths() {
    use crate::score::Instrument;
    let mut bad = vec![];
    for g in heavy_genres().into_iter().filter(|&g| g != Genre::Chiptune) {
        let mut long = 0;
        for seed in SEEDS.iter().copied().chain(100..110) {
            let p = plan_for(g.def(), seed, &Options::default());
            let s = generate(g, seed, &Options::default());
            let Some(t) = s.tracks.iter().find(|t| t.name == "rev_crash") else {
                continue;
            };
            if !matches!(&t.inst, Instrument::Drum(d) if d.reverse && d.swell > 0.0) {
                bad.push(format!("{g:?} {seed}: swell が無い"));
            }
            for pl in t.clips.iter().filter(|c| c.param.is_none()) {
                let beats = s.clips[&pl.clip].len();
                let bar = pl.at.bar;
                let id = format!("{g:?} {seed}: {beats} 拍 → {bar}");
                if ![0.5, 1.0, 2.0, 4.0, 8.0, 16.0].contains(&beats)
                    || (bar - 1) as f64 * 4.0 < beats
                {
                    bad.push(id.clone());
                }
                if beats < 8.0 {
                    continue;
                }
                long += 1;
                let i = p.secs.iter().position(|x| x.at == bar);
                let ok = i.filter(|&i| i > 0).is_some_and(|i| {
                    let prev = &p.secs[i - 1];
                    let big = matches!(p.secs[i].part, Part::Drop | Part::Riff)
                        || prev.part == Part::Break;
                    big && prev.bars as f64 * 4.0 >= beats && (beats < 16.0 || prev.bars >= 16)
                });
                if !ok {
                    bad.push(format!("{id}: 長いリバースシンバルの置き場所"));
                }
            }
        }
        if long == 0 {
            bad.push(format!("{g:?}: 2 小節以上のリバースシンバルが無い"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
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
    for g in heavy_genres() {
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
                // オートメーションと、オーケストラヒットの編曲上の使いどころ (キメの 3+3+2・リフの 4 拍目の合いの手。
                // 変わり目の FX ではないので小節の途中にある) は数えない
                let arranged = |c: &str| c.starts_with("fx_orch_") && c != "fx_orch_hit";
                for p in t
                    .clips
                    .iter()
                    .filter(|p| p.param.is_none() && !arranged(&p.clip))
                {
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

/// オーケストラヒット (docs/sound_design.md「オーケストラヒット」): 1 発 (曲の orch トラック、チェーン込み) は低弦・ティンパニの
/// 重さがあり (<120 Hz が全体の −20 dB 以上。旧 euro_orch_hit は −21〜−31)、4 kHz より上は −13 dB 以下 (旧 −11〜−14、
/// ベル系の高音の指摘)、立ち上がり 10 ms 以内 (帯域制限の前は 3 ms。下の注)・−20 dB まで (20 ms の窓で) 360 ms 以内。使いどころ (25 曲): ドロップ頭のほかにキメの 3+3+2・
/// サビの途中のフレーズ頭・リフの 4 拍目の合いの手がどれも出て、1 曲 20 発以内 (やりすぎない。25 曲の平均 10 発。展開の直前の
/// 合いの手の連打とサビ・リフの 4 小節ごとの合いの手は数えない)
#[test]
fn orch_hit_sound() {
    let mut bad = vec![];
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for seed in SEEDS.iter().copied().chain(100..120) {
        let mut s = generate(Genre::Eurobeat, seed, &Options::default());
        // 1 発のソロには残響を切る鍵 (`orch_gate`) のノートが無いので、残響のバスを外して芯とまとめの処理だけを測る
        s.buses.retain(|b| b.name != "orch_verb");
        let Some(t) = s.tracks.iter().find(|t| t.name == "orch") else {
            continue;
        };
        let mut n = 0;
        for p in t.clips.iter().filter(|p| p.param.is_none()) {
            let hits = s.clips[&p.clip].notes.as_ref().map_or(0, |q| {
                q.0.iter()
                    .filter(|x| matches!(x, crate::score::Token::Note { .. }))
                    .count()
            });
            // 展開の直前の合いの手 (1 曲 4 か所以下) は orch_fill_places、サビ・リフの 4 小節ごとの合いの手は
            // eurobeat_orch_calls で数える
            if !p.clip.starts_with("fx_orch_fill")
                && !p.clip.starts_with(transition::ORCH_CALL_PREFIX)
            {
                n += hits;
            }
            let mid = p.at.bar > 1
                && s.sections
                    .iter()
                    .all(|x| x.at != p.at.bar || p.clip != "fx_orch_hit");
            let kind = match p.clip.as_str() {
                "fx_orch_hit" if mid => "フレーズ頭",
                "fx_orch_hit" => "セクション頭",
                k => k,
            };
            *kinds.entry(kind.into()).or_default() += 1;
        }
        if n > 20 {
            bad.push(format!("seed {seed}: {n} 発"));
        }
        if SEEDS.contains(&seed) {
            let pcm = solo_pcm(&s, "orch", transition::ORCH_HIT, Follow::Chord, 0).unwrap();
            let h = hit_feats(&pcm);
            let mut hf = Hf::new();
            hf.push_stereo(&pcm);
            // 立ち上がりは 10 ms 以内 (3 ms から緩めた): 出力の帯域制限 (20 Hz のハイパス) で頭の直流・サブソニックの段差が
            // 消えてピークが下がり、発音の検出 (ピークの −40 dB) が手前の小さい音に掛かって seed 1 が 1 → 9 ms になった
            // (他の 4 曲は 1 ms のまま)
            // 4 kHz より上は -11 dB まで (-13 から緩めた): 輪郭を立てるためにコンプで頭を通して胴を押さえたので、
            // 明るい頭の割合が増える
            // -20 dB までは 20 ms の窓で測る (`hit_feats` の 5 ms の窓は、1 オクターブ下げた低い打 (C1 で 1 周期 30 ms) の
            // 周期より短く、窓ごとに ±2 dB 揺れる。最初に -20 dB を割った谷 1 つで値が決まり、声の頭の位相が変わっただけで
            // seed 1 が 245 → 285 ms に跳んだ。20 ms の窓では前後とも 340 ms、減衰の形は 0.5 dB 以内で同じ)
            let t20 = {
                let e: Vec<f64> = pcm
                    .chunks(960 * 2)
                    .map(|c| c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>())
                    .collect();
                let (pi, pk) = e
                    .iter()
                    .enumerate()
                    .fold((0, 0.0), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
                e[pi..]
                    .iter()
                    .position(|v| *v < pk * 0.01)
                    .unwrap_or(e.len() - pi) as f64
                    * 20.0
            };
            // -20 dB までは 360 ms まで: ユーザーの指摘で余韻を 0.15 秒伸ばした (eurobeat の `ORCH_TAIL`) 音で、20 ms の窓では
            // 5 曲が 240〜340 ms (余韻を伸ばした時の 5 ms の窓で決めた 260 ms は、谷で短く出た値に合わせていた)
            if h.bands[0] < -20.0
                || hf.ratio_db(4000.0) > -11.0
                || h.attack_ms > 10.0
                || t20 > 360.0
            {
                bad.push(format!(
                    "seed {seed}: <120 {:.1} dB / >4k {:.1} dB / 立ち上がり {} ms / -20 dB {t20} ms",
                    h.bands[0],
                    hf.ratio_db(4000.0),
                    h.attack_ms,
                ));
            }
        }
    }
    println!("{kinds:?}");
    for k in [
        "セクション頭",
        "フレーズ頭",
        "fx_orch_kime",
        "fx_orch_beat4",
    ] {
        if !kinds.contains_key(k) {
            bad.push(format!("{k} が無い: {kinds:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 展開の直前の合いの手のオーケストラヒット (`transition::orch_fills`。docs/sound_design.md「オーケストラヒット」): ユーロビート・
/// big room・トランス・ニューディスコの 20 曲で、合いの手は変わり目 (セクションの頭か、サビ・リフの途中の 8 小節フレーズの頭) の
/// 直前の 1 小節に収まり、1 曲 4 か所以下、次の小節の頭に 1 発があり、ロール・ギャップ・チャイム・キメ・既存のオケヒと
/// 同じ小節に無い (吸い込み系の FX・スネアのフィルと同じ小節の数は表に出す)。出る曲の割合はユーロビート 6 割・他 3 割以上。対象外のジャンルには
/// orch トラックが無い。`--nocapture` で表 (割合・か所数・形・変わり目・同じ小節の効果) を出す
#[test]
fn orch_fill_places() {
    let mut bad = vec![];
    for g in heavy_genres() {
        let target = matches!(
            g,
            Genre::Eurobeat
                | Genre::Bigroom
                | Genre::Uplifting
                | Genre::NuDisco
                | Genre::Psytrance
                | Genre::Euphoric
        );
        let (mut songs, mut places) = (0, 0);
        let mut shapes: BTreeMap<String, usize> = BTreeMap::new();
        let mut wheres: BTreeMap<String, usize> = BTreeMap::new();
        let mut with: BTreeMap<&str, usize> = BTreeMap::new();
        for seed in 1..=20 {
            let s = generate(g, seed, &Options::default());
            let Some(t) = s.tracks.iter().find(|t| t.name == "orch") else {
                continue;
            };
            if !target {
                bad.push(format!("{g:?} {seed}: orch トラックがある"));
                continue;
            }
            let p = plan_for(g.def(), seed, &Options::default());
            let sounds = |pl: &crate::score::Placement, x: u32| {
                let c = &s.clips[&pl.clip];
                let at = beat_of(pl.at);
                let (a, e) = (at - c.pickup, at + c.body_len() * pl.loops as f64);
                pl.param.is_none() && a < (x * 4) as f64 && e > ((x - 1) * 4) as f64
            };
            let fills: Vec<_> = t
                .clips
                .iter()
                .filter(|c| c.clip.starts_with("fx_orch_fill"))
                .collect();
            if fills.is_empty() {
                continue;
            }
            songs += 1;
            places += fills.len();
            if fills.len() > 4 {
                bad.push(format!("{g:?} {seed}: {} か所", fills.len()));
            }
            for f in fills {
                *shapes.entry(f.clip.clone()).or_default() += 1;
                let (x, a) = (f.at.bar, f.at.bar + 1);
                let i = p.secs.iter().rposition(|x| x.at <= a).unwrap();
                let sec = &p.secs[i];
                let at = if sec.at == a {
                    format!("{:?} → {:?}", p.secs[i - 1].part, sec.part)
                } else if matches!(sec.part, Part::Drop | Part::Riff)
                    && (a - sec.at).is_multiple_of(8)
                {
                    format!("{:?} の途中", sec.part)
                } else {
                    bad.push(format!("{g:?} {seed}: 変わり目でない {x} 小節"));
                    "?".into()
                };
                *wheres.entry(at).or_default() += 1;
                if f.at.beat != 1.0 || !t.clips.iter().any(|c| c.at == Pos::bar(a)) {
                    bad.push(format!("{g:?} {seed}: {x} 小節の後の頭の 1 発が無い"));
                }
                // 吸い込み系の FX・スネアのフィルは数えるだけ (重みを下げて避ける)
                let mut hit = |k: &'static str, on: bool| {
                    if on {
                        *with.entry(k).or_default() += 1;
                        if !matches!(k, "フィル" | "吸い込み") {
                            bad.push(format!("{g:?} {seed}: {x} 小節に {k}"));
                        }
                    }
                };
                let on = |pred: &dyn Fn(&str, &str) -> bool| {
                    s.tracks.iter().any(|t| {
                        t.clips
                            .iter()
                            .any(|c| pred(&t.name, &c.clip) && sounds(c, x))
                    })
                };
                hit(
                    "ロール",
                    on(&|t, c| (t == "snare" && c.starts_with("roll")) || stats::is_roll(c)),
                );
                hit("フィル", on(&|t, c| t == "snare" && c.starts_with("fill")));
                hit(
                    "吸い込み",
                    on(&|t, _| t.starts_with("rev_") || t == "uplift"),
                );
                hit("チャイム", on(&|t, _| t.starts_with("chime_")));
                hit(
                    "既存のオケヒ",
                    on(&|t, c| t == "orch" && !c.starts_with("fx_orch_fill")),
                );
                hit(
                    "ギャップ",
                    p.secs
                        .iter()
                        .any(|s| s.end() == a && matches!(s.var, form::Var::Gap(_))),
                );
                hit("キメ", p.kime == Some(x));
            }
        }
        if !target {
            continue;
        }
        println!(
            "{g:?}: 曲 {songs}/20・1 曲 {:.1} か所 / 形 {shapes:?} / 変わり目 {wheres:?} / 同じ小節 {with:?}",
            places as f64 / songs.max(1) as f64
        );
        let min = if g == Genre::Eurobeat { 12 } else { 6 };
        if songs < min {
            bad.push(format!("{g:?}: 合いの手のある曲 {songs}/20"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 小節の中の拍位置 (0〜4) ごとの、`track` の発音の有無を、`kinds` のセクションの小節について集める (拍位置 → 回数, 小節数)
/// 展開直前のリズム変化 (キックの `acc_*`) の小節は除く
pub(super) fn beat_hist(
    s: &Score,
    track: &str,
    kinds: &[crate::score::SectionKind],
) -> (BTreeMap<u32, usize>, usize) {
    beat_hist_where(s, track, |x| kinds.contains(&x.kind))
}

/// [`beat_hist`] の、セクションを条件で選ぶ版
pub(super) fn beat_hist_where(
    s: &Score,
    track: &str,
    pick: impl Fn(&crate::score::Section) -> bool,
) -> (BTreeMap<u32, usize>, usize) {
    let acc: BTreeSet<u32> = s
        .tracks
        .iter()
        .filter(|t| t.name == "kick")
        .flat_map(|t| &t.clips)
        .filter(|c| c.clip.starts_with("acc_"))
        .map(|c| c.at.bar)
        .collect();
    let bars: BTreeSet<u32> = s
        .sections
        .iter()
        .filter(|x| pick(x))
        .flat_map(|x| x.at..x.at + x.bars)
        .filter(|b| !acc.contains(b))
        .collect();
    let mut h = BTreeMap::new();
    for e in stats::expand(s, track) {
        let bar = (e.beat / 4.0) as u32 + 1;
        if bars.contains(&bar) {
            // 16 分単位の位置
            *h.entry(((e.beat % 4.0) * 4.0).round() as u32).or_insert(0) += 1;
        }
    }
    (h, bars.len())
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
    /// サビ (lead) の鳴っている粒のうち 16 分の割合 (連打は 1 打ずつ数える)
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
        // サビの連打を 1 打ずつ数える
        // リフは `riff` トラック (euro_split_riff)
        let mut lead = stats::expand_hits(&s, "lead");
        lead.extend(stats::expand_hits(&s, "riff"));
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
        // リードの音源の選択はリフ (`riff`。サビの lead は層にした厚いリードで固定) で見る
        let l = s.tracks.iter().find(|t| t.name == "riff").unwrap();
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

/// 句の終わりの返し (`reply`。docs/melody.md 6.26) は主旋律より前に出ない: 同じフレーズを、返しの強さで返す楽器で、
/// 主旋律の強さでリードで鳴らすと、返しの方が小さい。小さすぎて聞こえない音にもしない
#[test]
fn replies_stay_behind() {
    use crate::compose::reply::REPLY;
    let mut bad = vec![];
    for g in heavy_genres() {
        if g.def().theme.reply == 0.0 {
            continue;
        }
        let mut by = BTreeMap::<String, Vec<f64>>::new();
        for seed in 1..=32 {
            let s = generate(g, seed, &Options::default());
            let Some((track, oct)) = s.tracks.iter().find_map(|t| {
                let c = t.clips.iter().find(|c| c.clip.starts_with(REPLY))?;
                Some((t.name.clone(), c.octave))
            }) else {
                continue;
            };
            let vel = g
                .def()
                .theme
                .reply_by
                .iter()
                .find(|x| x.0 == track)
                .unwrap()
                .2;
            let level = |track: &str, vel: u8| {
                let text = format!("5:8@{vel} 3:8@{vel} 1:8@{vel} 5,:8@{vel}");
                let pcm = solo_pcm(&s, track, &text, Follow::None, oct).unwrap();
                rms_db(&pcm[..(2.0 * 60.0 / 145.0 * 48000.0) as usize * 2])
            };
            by.entry(track.clone())
                .or_default()
                .push(level(&track, vel) - level("lead", 100));
        }
        for (t, v) in by {
            let avg = v.iter().sum::<f64>() / v.len() as f64;
            let (lo, hi) = v
                .iter()
                .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(*x), a.1.max(*x)));
            println!(
                "{g:?} {t}: 主旋律比 {avg:.1} dB ({lo:.1}〜{hi:.1}、{} 曲)",
                v.len()
            );
            if hi > 0.0 || avg > -3.0 || avg < -14.0 {
                bad.push(format!("{g:?} {t}: {avg:.1} dB ({lo:.1}〜{hi:.1})"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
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
        ahead: 0.0,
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
    x.prune_buses();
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

/// keys / lead2 / vox はジャンルごとに別の音源 (同一音源を共有するジャンルの組が 0。物理モデルのピアノは除く) で、音量は基準と ±6 dB 以内。
/// 基準は keys: トランス、lead2: big room (音色を変えていないジャンル)、vox: ダンス系のジャンルの中央値 (ユーロビート
/// 1 つを基準にすると、ユーロビートの音作りで全ジャンルの基準が動く)。ダンス系の vox は元からユーロビートより 3 dB
/// 小さい (0.12 / 0.17) ので、ダンス系でないジャンル (ユーロビートなど) は中央値 + 3 dB と比べる
#[test]
fn melody_parts_per_genre() {
    let mut bad = vec![];
    let dance_vox = 20.0 * (0.12f64 / 0.17).log10();
    let dance: Vec<Genre> = GENRES
        .into_iter()
        .filter(|g| g.def().family == Family::Dance)
        .collect();
    for (part, refs, offset) in [
        ("keys", vec![Genre::Uplifting], 0.0),
        ("lead2", vec![Genre::Bigroom], 0.0),
        ("vox", dance, -dance_vox),
    ] {
        let mut insts: Vec<(Genre, BTreeSet<String>)> = vec![];
        let mut rms: Vec<(Genre, f64)> = vec![];
        // IBGM_GENRES で絞ったときは、絞ったジャンルと基準のジャンルどうしだけ比べる
        for g in GENRES
            .into_iter()
            .filter(|g| refs.contains(g) || heavy_genres().contains(g))
        {
            let mut set = BTreeSet::new();
            for seed in SEEDS {
                let s = generate(g, seed, &Options::default());
                if let Some(t) = s.tracks.iter().find(|t| t.name == part) {
                    // 物理モデルのピアノは 1 台を何ジャンルかで使う (docs/physical_piano.md 1.2)。音量だけ見る
                    if !is_piano(t) {
                        set.insert(format!("{:?}", t.inst));
                    }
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
        // 基準: refs のうちパートのあるジャンルの中央値 (1 つならその値)
        let mut v: Vec<f64> = rms
            .iter()
            .filter(|r| refs.contains(&r.0))
            .map(|r| r.1)
            .collect();
        v.sort_by(f64::total_cmp);
        let r0 = (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0;
        println!("{part}: 基準 {r0:.1} dB {rms:.1?}");
        for (g, r) in &rms {
            let want = if g.def().family == Family::Dance {
                r0
            } else {
                r0 + offset
            };
            if (r - want).abs() > 6.0 {
                bad.push(format!("{part}: {g:?} {r:.1} dB (基準 {want:.1} dB)"));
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

/// キック 1 発の特徴 (docs/sound_design.md「キックのキレ」)。モノラル 48 kHz、発音から 1 秒を見る
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct KickFeats {
    /// <60 / 60–120 / 120–500 / 500–2k / >2k Hz のエネルギーの全体比 (dB)
    pub(super) bands: [f64; 5],
    /// 発音からピーク (|x| の最大) までの時間 (ms)
    pub(super) peak_ms: f64,
    /// 最初の 10 / 30 ms のエネルギーの全体比 (%)
    pub(super) e10: f64,
    pub(super) e30: f64,
    /// 最初の 30 ms の 100 Hz〜2 kHz のエネルギーの全体比 (dB)。打った瞬間の「ドッ」の量
    pub(super) mid30: f64,
    /// 120 Hz 未満の 5 ms 窓のエネルギーが、そのピークから -20 dB に落ちるまで (ms)
    pub(super) low_t20: f64,
    /// 基音 (Hz、600 Hz のローパスの上向きのゼロ交差の間隔): 発音から 3 / 10 / 100 ms
    pub(super) f0: [f64; 3],
    /// 基音が 100 ms の値の 1.2 倍まで下がるまで (ms)
    pub(super) fall_ms: f64,
    /// クレストファクタ (peak / RMS、dB、発音から 500 ms)
    pub(super) crest: f64,
    /// (発音から 500 ms) DJ の繋ぎで低域を切ったとき (入力 − LP 220 Hz、`dj::Iso` の低域 0) に残るエネルギー / ピーク (dB、元との比)
    pub(super) dj: (f64, f64),
}

/// <60 / 60–120 / 120–500 / 500–2k / >2k Hz のエネルギーの全体比 (dB。24 dB/oct のローパスの差)
pub(super) fn kick_bands(x: &[f32]) -> [f64; 5] {
    let total = rms_lin(x).powi(2).max(1e-20);
    let mut b = [0.0; 5];
    let mut prev = 0.0;
    for (i, f) in [60.0, 120.0, 500.0, 2000.0, f32::INFINITY]
        .into_iter()
        .enumerate()
    {
        let e = if f.is_finite() {
            rms_lin(&lowpass(x, f)).powi(2)
        } else {
            total
        };
        b[i] = 10.0 * ((e - prev).max(1e-20) / total).log10();
        prev = e;
    }
    b
}

/// クレストファクタ (dB) と、DJ の低域カット (入力 − LP 220 Hz) で残るエネルギー / ピーク (dB)
pub(super) fn kick_crest_dj(x: &[f32]) -> (f64, (f64, f64)) {
    let peak = |y: &[f32]| y.iter().fold(0f32, |m, v| m.max(v.abs())) as f64;
    let mut lp = crate::synth::Svf::default();
    lp.set(220.0, 0.0, 48_000.0);
    let cut: Vec<f32> = x
        .iter()
        .map(|&v| v - lp.process(v, crate::synth::FilterMode::Lp))
        .collect();
    let db = |a: f64, b: f64| 20.0 * (a / b.max(1e-12)).log10();
    (
        db(peak(x), rms_lin(x)),
        (db(rms_lin(&cut), rms_lin(x)), db(peak(&cut), peak(x))),
    )
}

/// キック 1 発 (モノラル) の特徴。先頭の無音は飛ばす
pub(super) fn kick_feats(x: &[f32]) -> KickFeats {
    let pk = x.iter().fold(0f32, |m, v| m.max(v.abs()));
    let on = x.iter().position(|v| v.abs() > pk * 1e-3).unwrap_or(0);
    let x = &x[on..(on + 48_000).min(x.len())];
    let e = |y: &[f32]| y.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let total = e(x).max(1e-20);
    let pct = |n: usize| 100.0 * e(&x[..n.min(x.len())]) / total;
    let peak_i = x
        .iter()
        .enumerate()
        .fold(
            (0, 0f32),
            |a, (i, v)| if v.abs() > a.1 { (i, v.abs()) } else { a },
        )
        .0;
    // 100 Hz〜2 kHz: 2 kHz のローパスに 100 Hz の 2 次のハイパス (Butterworth) を 2 段
    let mut mid = lowpass(x, 2000.0);
    let w0 = std::f32::consts::TAU * 100.0 / 48_000.0;
    let (sn, cs) = w0.sin_cos();
    let al = sn / std::f32::consts::SQRT_2;
    let a0 = 1.0 + al;
    let (b0, b1, a1, a2) = (
        (1.0 + cs) / 2.0 / a0,
        -(1.0 + cs) / a0,
        -2.0 * cs / a0,
        (1.0 - al) / a0,
    );
    for _ in 0..2 {
        let (mut x1, mut x2, mut y1, mut y2) = (0f32, 0f32, 0f32, 0f32);
        for v in mid.iter_mut() {
            let out = b0 * *v + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, *v, y1, out);
            *v = out;
        }
    }
    let low = lowpass(x, 120.0);
    let w: Vec<f64> = low.chunks(240).map(e).collect();
    let (wi, wp) = w
        .iter()
        .enumerate()
        .fold((0, 0.0), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
    let t20 = w[wi..]
        .iter()
        .position(|v| *v < wp * 0.01)
        .unwrap_or(w.len() - wi) as f64
        * 5.0;
    let lo6 = lowpass(x, 600.0);
    let mut cross = vec![];
    for i in 1..lo6.len() {
        if lo6[i - 1] < 0.0 && lo6[i] >= 0.0 {
            let fr = lo6[i - 1] / (lo6[i - 1] - lo6[i]);
            cross.push((i as f64 - 1.0 + fr as f64) / 48.0);
        }
    }
    let f_at = |ms: f64| {
        cross
            .windows(2)
            .find(|w| w[1] >= ms)
            .map_or(0.0, |w| 1000.0 / (w[1] - w[0]))
    };
    let f0 = [f_at(3.0), f_at(10.0), f_at(100.0)];
    let fall_ms = cross
        .windows(2)
        .find(|w| 1000.0 / (w[1] - w[0]) <= f0[2] * 1.2)
        .map_or(0.0, |w| w[1]);
    let (crest, dj) = kick_crest_dj(&x[..24_000.min(x.len())]);
    KickFeats {
        bands: kick_bands(x),
        peak_ms: peak_i as f64 / 48.0,
        e10: pct(480),
        e30: pct(1440),
        mid30: 10.0 * (e(&mid[..1440.min(mid.len())]) / total).max(1e-20).log10(),
        low_t20: t20,
        f0,
        fall_ms,
        crest,
        dj,
    }
}

pub(super) use crate::compose::internals::sound::DRUM_PARTS;
use crate::compose::internals::sound::TIMBRE_FORCE;

/// 曲の 5 部品に合う `SoundDef::kits` の行
fn kit_row(g: Genre, s: &Score) -> Option<usize> {
    let d = &g.def().sound;
    d.kits.iter().position(|(_, row)| {
        DRUM_PARTS.iter().zip(row).all(|(name, part)| {
            s.tracks
                .iter()
                .filter(|t| t.name == *name)
                .all(|t| match &t.inst {
                    Instrument::Drum(x) => x.kit == part.map_or(d.kit, |p| p.0),
                    _ => false,
                })
        })
    })
}

/// キットを曲ごとに選ぶジャンル (docs/sound_design.md「曲ごとのキット」): どの行も出て、定番 (先頭) が一番多い。
/// 大きさは `timbre_levels_matched` が部品ごとに見る
#[test]
fn kits_vary_by_song() {
    for g in GENRES {
        let kits = g.def().sound.kits;
        if kits.is_empty() {
            continue;
        }
        let mut n = vec![0; kits.len()];
        for seed in 1..=40 {
            let s = generate_draft(g, seed, &Options::default());
            n[kit_row(g, &s).unwrap_or_else(|| panic!("{g:?} {seed}: 表に無いキットの組"))] += 1;
        }
        println!("{g:?}: {n:?}");
        assert!(
            n[1..].iter().all(|&x| x > 0 && x < n[0]),
            "{g:?}: キットごとの曲数 {n:?}"
        );
    }
}

/// `vox` と `lead2` の音色を曲ごとに選ぶジャンル (`sound::pick_alt`。docs/sound_design.md「曲ごとの vox と lead2」): 40 曲でどの候補も出て、
/// 定番 (先頭) が一番多い。候補を替えても、ほかのトラックは 1 つも変わらない。大きさは `timbre_levels_matched` が見る
#[test]
fn vox_and_lead2_vary_by_song() {
    use crate::compose::internals::sound::TIMBRE_SEEN;
    let preset = |s: &Score, track: &str| match &s.tracks.iter().find(|t| t.name == track)?.inst {
        // big room の定番の lead2 はプリセット無し (`Some(None)`)
        Instrument::Synth(x) => Some(x.preset),
        _ => None,
    };
    // nu-disco の vox は 40 曲で鳴らないので選ばない
    for (g, tracks) in [
        (Genre::Psytrance, &["vox", "lead2"][..]),
        (Genre::Synthwave, &["vox", "lead2"]),
        (Genre::PeakTime, &["vox", "lead2"]),
        (Genre::MelodicDubstep, &["vox", "lead2"]),
        (Genre::NuDisco, &["lead2"]),
        (Genre::AcidTechno, &["vox"]),
        (Genre::HardTechno, &["vox"]),
        (Genre::Bigroom, &["vox", "lead2"]),
        (Genre::PianoHouse, &["vox", "lead2"]),
        (Genre::Euphoric, &["vox", "lead2"]),
        (Genre::Rawstyle, &["vox"]),
    ] {
        for &track in tracks {
            let seed = (1..=24)
                .find(|&x| preset(&generate_draft(g, x, &Options::default()), track).is_some())
                .unwrap();
            let len = TIMBRE_SEEN.with_borrow(|m| m[track].len());
            let forced: Vec<Score> = (0..len)
                .map(|k| {
                    TIMBRE_FORCE.set(Some((track.into(), k)));
                    let s = generate_draft(g, seed, &Options::default());
                    TIMBRE_FORCE.set(None);
                    s
                })
                .collect();
            let rest = |s: &Score| {
                let mut t = s.tracks.clone();
                t.retain(|t| t.name != track);
                t
            };
            for s in &forced {
                assert!(
                    rest(s) == rest(&forced[0]),
                    "{g:?} {seed} {track}: ほかのトラックが変わる"
                );
            }
            let names: Vec<_> = forced.iter().map(|s| preset(s, track)).collect();
            let mut n = vec![0; len];
            for seed in 1..=40 {
                let s = generate_draft(g, seed, &Options::default());
                if let Some(x) = preset(&s, track) {
                    n[names.iter().position(|y| *y == Some(x)).unwrap()] += 1;
                }
            }
            println!("{g:?} {track}: {n:?} {names:?}");
            assert!(
                len > 1 && n[1..].iter().all(|&x| x > 0 && x < n[0]),
                "{g:?} {track}: 音色ごとの曲数 {n:?}"
            );
        }
    }
}

/// 物理モデルのピアノのトラックか
pub(super) fn is_piano(t: &crate::score::Track) -> bool {
    matches!(&t.inst, Instrument::Plugin(p) if p.kind.name() == "piano")
}

/// 物理モデルのピアノへの差し替え (`parts::piano`。docs/physical_piano.md 1.2): 元の音色に強制した曲と比べて、選ばれなかった曲は
/// 何も変わらず、選ばれた曲も鍵盤 (とその写し・同じ音色のアルペジオ) のほかは変わらない。選ばれる割合は狙いの ±2 割。
/// C6 より上の音の割合 (この音源は高い音が暗い) も `--nocapture` で出す。大きさは `timbre_levels_matched` が見る
#[test]
fn physical_piano_touches_only_keys() {
    use crate::synth::Preset;
    let mut bad = vec![];
    // (ジャンル, トラック, 元の音色の候補の番号, 割合)
    for (g, track, old, share) in [
        (Genre::Euphoric, "keys", 0, 0.7),
        (Genre::Rawstyle, "keys", 0, 0.7),
        (Genre::Gabber, "keys", 0, 0.7),
        (Genre::Bigroom, "keys", 0, 0.7),
        (Genre::JCore, "keys", 2, 0.5),
        (Genre::MelodicDubstep, "arp", 0, 0.5),
        (Genre::Uplifting, "keys", 0, 0.5),
        (Genre::HappyHardcore, "keys", 0, 0.5),
    ] {
        let grand = |s: &Score| {
            s.tracks.iter().any(|t| {
                t.name == track
                    && matches!(&t.inst, Instrument::Synth(x)
                        if matches!(x.preset, Some(Preset::GrandPiano | Preset::SoftPiano)))
            })
        };
        let (mut used, mut all, mut notes, mut high) = (0, 0, 0, 0);
        let mut worst = (0.0, 0);
        for seed in 1..=60 {
            let s = generate_draft(g, seed, &Options::default());
            let physical = s.tracks.iter().any(|t| t.name == track && is_piano(t));
            if !physical {
                all += grand(&s) as u32;
                // エレピの曲のブレイクだけの差し替え (`keys_pno`) は `piano_only_in_breaks` が見る
                let other = |t: &crate::score::Track| is_piano(t) && t.name != "keys_pno";
                assert!(!s.tracks.iter().any(other), "{g:?} {seed}");
                continue;
            }
            (used, all) = (used + 1, all + 1);
            TIMBRE_FORCE.set(Some((track.into(), old)));
            let mut a = generate_draft(g, seed, &Options::default());
            TIMBRE_FORCE.set(None);
            let ev = stats::expand(&s, track);
            let up = ev.iter().filter(|e| e.midi > 84).count();
            (notes, high) = (notes + ev.len(), high + up);
            let r = up as f64 / ev.len().max(1) as f64;
            if r > worst.0 {
                worst = (r, seed);
            }
            let mut b = s;
            // クリップは名前でなく中身で比べる (名前は鍵盤のオートメーションの値で変わる)
            let mut bodies = vec![];
            let keys = |n: &str| ["keys", "rkeys", "keys_arp", "arp"].contains(&n);
            for s in [&mut a, &mut b] {
                s.tracks.retain(|t| !keys(&t.name));
                let clips = std::mem::take(&mut s.clips);
                let placed = s.tracks.iter_mut().flat_map(|t| &mut t.clips);
                let placed = placed.chain(s.buses.iter_mut().flat_map(|b| &mut b.clips));
                bodies.push(
                    placed
                        .map(|c| clips[&std::mem::take(&mut c.clip)].clone())
                        .collect::<Vec<_>>(),
                );
            }
            if a != b || bodies[0] != bodies[1] {
                bad.push(format!("{g:?} {seed}: ほかの所が変わった"));
            }
        }
        let got = used as f64 / all as f64;
        println!(
            "{g:?} {track}: {used} / {all} 曲 ({got:.2})、C6 より上 {high} / {notes} 音、最多 {:.2} (seed {})",
            worst.0, worst.1
        );
        if (got - share).abs() > 0.2 {
            bad.push(format!("{g:?}: 割合 {got:.2} (狙い {share})"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// エレピの曲のブレイクだけを物理モデルのピアノにする差し替え (`parts::piano::move_breaks`): `keys_pno` はブレイク (とそこへ入る
/// アウフタクト) だけで鳴り、その曲のブレイクに `keys` は残らず、ビルドの刻みは元の音色のまま。割合は狙いの ±1 割。
/// 短い音しか無い trap には入れない
#[test]
fn piano_only_in_breaks() {
    use crate::score::SectionKind as K;
    use crate::synth::Preset;
    let mut bad = vec![];
    for (g, old, share) in [
        (
            Genre::UkHardcore,
            &[Preset::FmEpiano, Preset::FmBell][..],
            0.5,
        ),
        (Genre::ProgHouse, &[Preset::Rhodes][..], 0.3),
        (Genre::Uplifting, &[Preset::FmEpiano][..], 0.4),
        (
            Genre::MelodicDubstep,
            &[Preset::DubKeys, Preset::DubBellKeys][..],
            0.4,
        ),
        (Genre::Trap, &[][..], 0.0),
    ] {
        let (mut used, mut all) = (0, 0);
        for seed in 1..=400 {
            let s = generate_draft(g, seed, &Options::default());
            let brk = |bar: u32| {
                let mut secs = s.sections.iter().filter(|x| x.kind == K::Break);
                secs.any(|x| (x.at..x.at + x.bars).contains(&bar))
            };
            // 音の数: (ブレイク, ブレイクの最後の小節を除く分, ブレイクとその前の小節のほか)。最後の小節には次の区間へのアウフタクトが入る
            let count = |name: &str| {
                let ev = stats::expand(&s, name);
                let bar = |e: &&stats::Ev| (e.beat / 4.0) as u32 + 1;
                let inside = ev.iter().filter(|e| brk(bar(e))).count();
                let deep = ev.iter().filter(|e| brk(bar(e)) && brk(bar(e) + 1)).count();
                let near = ev.iter().filter(|e| brk(bar(e)) || brk(bar(e) + 1));
                (inside, deep, ev.len() - near.count())
            };
            let roll = |name: &str| stats::expand_roll(&s, name).len();
            let (keys, pno) = (count("keys"), count("keys_pno"));
            let epiano = s.tracks.iter().any(|t| {
                t.name == "keys"
                    && matches!(&t.inst, Instrument::Synth(x)
                        if x.preset.is_some_and(|p| old.contains(&p)))
            });
            let physical = s.tracks.iter().any(|t| t.name == "keys_pno");
            // アルペジオが物理モデルの曲 (melodic-dubstep) は主題を替えない
            let arp = s.tracks.iter().any(|t| t.name == "arp" && is_piano(t));
            all += (epiano && !arp && keys.0 + pno.0 > 0) as u32;
            used += physical as u32;
            let rolls = (roll("keys"), roll("keys_pno"));
            // melodic-dubstep はビルドにロールを置かない
            let roll_ok = (rolls.0 > 0) != (g == Genre::MelodicDubstep) && rolls.1 == 0;
            if physical && (!epiano || arp || keys.1 > 0 || pno.0 == 0 || pno.2 > 0 || !roll_ok) {
                bad.push(format!(
                    "{g:?} {seed}: keys {keys:?}、pno {pno:?}、刻み {rolls:?}"
                ));
            }
        }
        let got = used as f64 / all.max(1) as f64;
        println!("{g:?}: {used} / {all} 曲 ({got:.2})");
        if (got - share).abs() > 0.1 || (share > 0.0) != (used > 0) {
            bad.push(format!("{g:?}: 割合 {got:.2} (狙い {share})"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 曲のドラムのトラック `track` を変種 `var` に替えて 1 発だけソロで描画したステレオ (チェーン・音量込み、145 BPM)
/// (トラックが無ければ None)
pub(super) fn var_hit(s: &Score, track: &str, var: u8) -> Option<Vec<f32>> {
    var_pcm(s, track, var, "x:1 | .:1")
}

/// `var_hit` の音符を `text` にしたもの
pub(super) fn var_pcm(s: &Score, track: &str, var: u8, text: &str) -> Option<Vec<f32>> {
    let mut s = s.clone();
    let t = s.tracks.iter_mut().find(|t| t.name == track)?;
    if let Instrument::Drum(d) = &mut t.inst {
        d.var = var;
    }
    solo_pcm(&s, track, text, Follow::None, 0)
}

/// ドラムの部品の変種の全通り (docs/sound_design.md「ドラムの部品の変種」): ジャンルごとに seed 1 のドラムの 5 トラックを
/// 変種ごとに 2 小節のループ (kick 4 つ打ち・clap 2/4 拍・snare 4 拍目の裏 2 つ・hat 8 分・ohat 裏) でソロで描画し、
/// 3^5 通りの和 (トラックは独立に足されるので和が全体のミックス) を見る: 有限・peak が標準の組 (全部 0) + 1 dB 以下・8 kHz より上の割合が
/// 標準 + 2 dB 以下 (ハットが刺さらない)・clap の RMS とミックスの差が標準 − 1.5 dB 以上 (2/4 拍が埋もれない)。
/// 相性の表 (`SoundDef::drum_clash`) で弾く組は除く。キットを曲ごとに選ぶジャンルは、同じ曲のドラムをキットごとに替えて見る
#[test]
fn drum_var_combos() {
    const LOOP: [(&str, &str); 5] = [
        ("kick", "x:4 x x x x x x x"),
        ("clap", ".:4 x . x . x . x"),
        ("snare", ".:8 . . . . . x x . . . . . . x x"),
        ("hat", "x:8 x x x x x x x x x x x x x x x"),
        ("ohat", ".:8 x . x . x . x . x . x . x . x"),
    ];
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = heavy_genres()
            .into_iter()
            .flat_map(|g| (0..g.def().sound.kits.len().max(1)).map(move |k| (g, k)))
            .map(|(g, k)| {
                crate::test_jobs::spawn(sc, move || {
                    let mut s = generate(g, 1, &Options::default());
                    if !g.def().sound.kits.is_empty() {
                        for part in DRUM_PARTS {
                            TIMBRE_FORCE.set(Some((part.into(), k)));
                            // `generate` は曲を取っておくので、強制が効く `generate_draft` で作る
                            let x = generate_draft(g, 1, &Options::default());
                            let new = x.tracks.into_iter().find(|t| t.name == part);
                            if let (Some(t), Some(new)) =
                                (s.tracks.iter_mut().find(|t| t.name == part), new)
                            {
                                *t = new;
                            }
                        }
                        TIMBRE_FORCE.set(None);
                    }
                    let n = 3 * 4 * 60 * 48_000 / 145 * 2;
                    // [部品][変種] の PCM (トラックが無ければ無音)
                    let pcm: Vec<Vec<Vec<f32>>> = LOOP
                        .iter()
                        .map(|(t, text)| {
                            (0..DRUM_VARS)
                                .map(|v| {
                                    let mut x = var_pcm(&s, t, v, text).unwrap_or_default();
                                    x.resize(n, 0.0);
                                    x
                                })
                                .collect()
                        })
                        .collect();
                    let feats = |c: &[usize; 5]| {
                        let mix: Vec<f32> =
                            (0..n).map(|i| (0..5).map(|k| pcm[k][c[k]][i]).sum()).collect();
                        // `measure` の >8k の割合 (bands[4]) と RMS だけを同じ式で (使わない帯域のローパスを省く。243 通り × ジャンルで重い)
                        let mono: Vec<f32> = mix.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
                        let energy = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
                        let total = energy(&mono).max(1e-12);
                        let below = energy(&lowpass(&mono, BAND_EDGES[3]));
                        let hi = 10.0 * ((total - below).max(1e-12) / total).log10();
                        let rms = 10.0 * (energy(&mix) / mix.len() as f64).log10();
                        let peak = mix.iter().fold(0f32, |a, x| a.max(x.abs()));
                        (mix.iter().all(|x| x.is_finite()), peak, hi, rms_db(&pcm[1][c[1]]) - rms)
                    };
                    let (_, peak0, hi0, clap0) = feats(&[0; 5]);
                    let mut bad = vec![];
                    for i in 0..3usize.pow(5) {
                        let c: [usize; 5] = std::array::from_fn(|k| i / 3usize.pow(k as u32) % 3);
                        // 相性の表で弾く組は作曲で出ない
                        if g.def().sound.drum_clash.iter().any(|&((a, va), (b, vb))| {
                            c[a] == va as usize && c[b] == vb as usize
                        }) {
                            continue;
                        }
                        let (ok, peak, hi, clap) = feats(&c);
                        if !ok || peak > peak0 * 1.122 || hi > hi0 + 2.0 || clap < clap0 - 1.5 {
                            bad.push(format!(
                                "{g:?} キット {k} {c:?}: peak {peak:.3} (標準 {peak0:.3})、>8k {hi:.1} (標準 {hi0:.1})、clap {clap:.1} (標準 {clap0:.1})"
                            ));
                        }
                    }
                    bad
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 曲 (generate の既定) の kick トラックを変種 `var` で 1 発だけソロで描画したモノラル (トラックのチェーン・音量込み、145 BPM)
pub(super) fn kick_hit(g: Genre, seed: u64, var: u8) -> Vec<f32> {
    let pcm = var_hit(&generate(g, seed, &Options::default()), "kick", var).unwrap();
    pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect()
}

/// キックのキレ (docs/sound_design.md「キックのキレ」): ジャンルごとに seed 1〜3 の kick トラックの 1 発で、
/// 60 Hz 未満の割合が上限以下・最初の 30 ms の 100 Hz〜2 kHz が下限以上・120 Hz 未満の余韻 (-20 dB まで) が上限以下。
/// 基準は変更前と変更後の間 (重低音を戻す・アタックを削ると落ちる)
#[test]
fn kick_punch() {
    // 基準はジャンルごとのファイル (tests/genre/<名前>.rs の `LIMITS.kick`): (<60 Hz の上限 dB, 30 ms の 100 Hz〜2 kHz の下限 dB,
    // 余韻の上限 ms)。big room・ダブステップの <60 は主音に合わせた tune で曲ごとに大きく違う
    let mut bad = vec![];
    for g in heavy_genres() {
        let Some((sub, mid, t20)) = super::genre::limits(g).kick else {
            continue;
        };
        for (seed, var) in (1..=3).flat_map(|s| (0..DRUM_VARS).map(move |v| (s, v))) {
            let k = kick_feats(&kick_hit(g, seed, var));
            println!(
                "{g:?} {seed} 変種 {var}: <60 {:.1} dB、30 ms の 100–2k {:.1} dB、余韻 {:.0} ms",
                k.bands[0], k.mid30, k.low_t20
            );
            if k.bands[0] > sub || k.mid30 < mid || k.low_t20 > t20 {
                bad.push(format!(
                    "{g:?} {seed} 変種 {var}: <60 {:.1} (上限 {sub})、100–2k {:.1} (下限 {mid})、余韻 {:.0} (上限 {t20})",
                    k.bands[0], k.mid30, k.low_t20
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---------------------------------------------------------------------------
// 楽器系の音源 (鍵盤・ストリングス・ギター・ウインドチャイム)
// ---------------------------------------------------------------------------

/// 追加した楽器系のプリセットと、比べる同じ役割の既存プリセット
pub(super) const INSTRUMENT_PRESETS: &[(&str, &str)] = &[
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
        "title: t\ngenre: uplifting\nbars: {bars}\ntempo: [{{at: 1, bpm: 145}}]\nkey: [{{at: 1, root: A3, scale: minor}}]\nchords: [{{at: 1, prog: \"1\"}}]\nclips:\n  c: {{ notes: \"{notes}\" }}\ntracks:\n  - name: p\n    volume: 0.25\n    inst: {inst}\n    clips: [{{clip: c, at: 1}}]\nmaster: {{volume: 1.0}}\n"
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
    for &(p, base) in INSTRUMENT_PRESETS {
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
        // 比べる音との RMS の差は 6.5 dB まで (6 から緩めた。出力の帯域制限で string_pizz の直流 (撥弦の KS の偏り) が
        // 消えて RMS が下がり、pluck との差が 6.1 dB になった)
        if !finite(&x) || peak(&x) > 0.88 || (r - rb).abs() > 6.5 {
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

/// 曲の中のウインドチャイム 1 回の音量の形 (`chime_shape`)
#[derive(Debug, Clone, Copy)]
pub(super) struct ChimeShape {
    /// 最初の粒が 1 ms ごとのパワーの最大に届くまで (ms、頭の 20 ms のうち。粒の間隔は 20 ms より広い)。粒の頭の硬さ
    pub(super) grain_ms: f64,
    /// 最初の粒の大きさ (全体の最大との差 dB、20 ms 窓)。0 に近いほど急に鳴り始める
    pub(super) first_db: f64,
    /// 鳴り始めから全体の最大の -6 dB に届くまで (拍)
    pub(super) rise_beats: f64,
    /// 最後の粒の大きさ (全体の最大との差 dB)。0 に近いほど急に終わる
    pub(super) last_db: f64,
    /// 最後の粒 (音長の終わり) から全体の最大の -20 dB / -60 dB に落ちるまで (秒)
    pub(super) t20: f64,
    pub(super) t60: f64,
    /// リバーブ・ディレイを外したときの -60 dB までの時間 (秒) と、終わりの 0.3〜1.5 秒後の大きさの差 (チェーンありの方が大きい dB)
    pub(super) dry_t60: f64,
    pub(super) wet_db: f64,
    /// 次のセクションの頭の 2 拍目 (上昇は音長の終わり = セクションの頭の 1 拍後から 1 拍、下降は鳴り始めから 8 小節後の 1 拍) の大きさ (最大との差 dB)
    pub(super) next_db: f64,
    /// 4 kHz 以上と 3〜8 kHz のエネルギーの割合 (全体比 dB。鳴り始めから終わりの 1 秒後まで)
    pub(super) hi4: f64,
    pub(super) mid38: f64,
    /// 同じ区間の RMS (dBFS。帯域の絶対量は これ + 割合)
    pub(super) rms: f64,
    /// 10 ms ごとの包絡 (感想「0.5 拍以内に鳴らし始めて残響音を 1 小節分ほど響かせる」): 鳴り始め (ノートオン) から最大の -6 dB に届くまでと
    /// 最大の位置 (拍)、粒の終わり (音長の終わり) から最大の -20 / -40 dB に落ちるまで (小節)
    pub(super) on6_beats: f64,
    pub(super) peak_beats: f64,
    pub(super) tail20_bars: f64,
    pub(super) tail40_bars: f64,
    pub(super) bpm: f64,
}

/// 曲 `s` のチャイムのトラック `track` の最初の 1 回を、そのトラックだけ (チェーン込み・マスター素通し) で描画して形を測る
pub(super) fn chime_shape(s: &Score, track: &str) -> Option<ChimeShape> {
    let t = s.tracks.iter().find(|t| t.name == track)?;
    let pl = t.clips.iter().find(|c| c.param.is_none())?.clone();
    let clip = &s.clips[&pl.clip];
    let beats = clip.len();
    let up = clip.pickup > 0.0;
    // 3 小節目の頭に置いて (上昇はその前の拍から鳴る)、下降は 8 小節後まで描画する
    let mut x = s.clone();
    let at = 3;
    let bars = at + 9;
    x.tracks = vec![Track {
        clips: vec![Placement {
            at: Pos::bar(at),
            ..pl
        }],
        ..t.clone()
    }];
    x.prune_buses();
    x.master.fx.clear();
    x.master.clips.clear();
    x.master.volume = 1.0;
    x.bars = bars;
    x.sections = vec![Section {
        kind: SectionKind::Drop,
        name: "x".into(),
        label: String::new(),
        at: 1,
        bars,
    }];
    x.tempo.truncate(1);
    x.key.truncate(1);
    x.chords.retain(|c| c.at + 8 <= bars + 1);
    let pcm = crate::render(&x).ok()?.pcm;
    // リバーブ・ディレイを外した描画 (残響の寄与を測る)
    for f in &mut x.tracks[0].fx {
        if matches!(f.name(), "reverb" | "delay") {
            f.set("mix", 0.0);
        }
    }
    let dry = crate::render(&x).ok()?.pcm;
    let spb = 60.0 / x.tempo[0].bpm * 48_000.0;
    let bar_s = ((at - 1) as f64 * 4.0 * spb) as usize;
    let len = (beats * spb) as usize;
    let (on, end) = if up {
        (bar_s - len, bar_s)
    } else {
        (bar_s, bar_s + len)
    };
    // 1 ms と 20 ms ごとのパワー (dB)
    let env = |win: usize| -> Vec<f64> { pcm.chunks(2 * win).map(rms_db).collect() };
    let (e1, e20) = (env(48), env(960));
    let max = e20.iter().cloned().fold(-200.0, f64::max);
    let first = &e1[on / 48..on / 48 + 20];
    let gmax = first.iter().cloned().fold(-200.0, f64::max);
    let grain_ms = first.iter().position(|&v| v >= gmax - 1.0).unwrap() as f64;
    // a サンプル目からの 20 ms
    let w = |a: usize| rms_db(&pcm[2 * a..2 * (a + 960)]);
    let rise = (on / 960..).find(|&i| e20[i] >= max - 6.0).unwrap();
    let after = |e20: &[f64], db: f64| {
        let last = (end / 960..e20.len())
            .rfind(|&i| e20[i] >= max - db)
            .unwrap_or(end / 960);
        ((last + 1) * 960).saturating_sub(end) as f64 / 48_000.0
    };
    let dry20: Vec<f64> = dry.chunks(2 * 960).map(rms_db).collect();
    // 終わりの 0.3〜1.5 秒後
    let (ta, tb) = (2 * (end + 14_400), 2 * (end + 72_000));
    let next = if up {
        end + spb as usize
    } else {
        on + (32.0 * spb) as usize
    };
    // 鳴り始めから終わりの 1 秒後までの帯域 (4 kHz 以上・3〜8 kHz のエネルギー比 dB)
    let mono: Vec<f32> = pcm[2 * on..2 * (end + 48_000).min(pcm.len() / 2)]
        .chunks(2)
        .map(|f| 0.5 * (f[0] + f[1]))
        .collect();
    let energy = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let total = energy(&mono).max(1e-20);
    let (l3, l4, l8) = (
        energy(&lowpass(&mono, 3000.0)),
        energy(&lowpass(&mono, 4000.0)),
        energy(&lowpass(&mono, 8000.0)),
    );
    let db = |x: f64| 10.0 * (x.max(1e-20) / total).log10();
    // 10 ms ごと (鳴り始めから)
    let e10: Vec<f64> = pcm[2 * on..].chunks(2 * 480).map(rms_db).collect();
    let (pk, max10) = e10
        .iter()
        .enumerate()
        .fold((0, -200.0), |a, (i, &v)| if v > a.1 { (i, v) } else { a });
    let w10 = 480.0 / spb;
    let tail = |d: f64| {
        let last = e10.iter().rposition(|&v| v >= max10 - d).unwrap_or(0);
        ((last + 1) as f64 * w10 - beats).max(0.0) / 4.0
    };
    Some(ChimeShape {
        grain_ms,
        first_db: w(on) - max,
        rise_beats: (rise * 960).saturating_sub(on) as f64 / spb,
        last_db: w(end) - max,
        t20: after(&e20, 20.0),
        t60: after(&e20, 60.0),
        dry_t60: after(&dry20, 60.0),
        wet_db: rms_db(&pcm[ta..tb]) - rms_db(&dry[ta..tb]),
        next_db: rms_db(&pcm[2 * next..2 * (next + spb as usize)]) - max,
        hi4: db(total - l4),
        mid38: db(l8 - l3),
        rms: 10.0 * (total / mono.len() as f64).log10(),
        on6_beats: e10.iter().position(|&v| v >= max10 - 6.0).unwrap() as f64 * w10,
        peak_beats: pk as f64 * w10,
        tail20_bars: tail(20.0),
        tail40_bars: tail(40.0),
        bpm: x.tempo[0].bpm,
    })
}

/// ウインドチャイムの鳴り方 (感想「もう少しなだらかに鳴らしたい。残響音もあるともっと良い」→「0.5 拍以内に鳴らし始めて残響音を
/// 1 小節分ほど響かせる」)。チャイムを使うジャンルの上昇 / 下降を曲から 1 つずつ取り出して描画し、`chime_shape` を測る (`--nocapture` で表示)。
/// 鳴り始めから 0.5 拍以内に最大の -6 dB に届き、粒の終わりから最大の -40 dB に落ちるまでが 0.75〜1.5 小節 (10 ms ごと)。
/// なだらかさは保つ: 粒の頭が 4 ms 以上かけて立ち上がり、最初の粒は全体の最大より 10 dB 以上小さい。リバーブの残響が足されている
/// (終わりの 0.3〜1.5 秒後が残響なしより 0.5 dB 以上大きい)、上昇の次のセクションの頭の 2 拍目は最大より 8 dB 以上小さい (尾は控えめ)、
/// 4 kHz 以上のエネルギーは全体の -4 dB 以下 (耳に痛い高域を抑える)
#[test]
fn wind_chime_is_smooth() {
    let mut bad = vec![];
    // 曲を探して測るのは (ジャンル, 上昇 / 下降) ごとに並列に、判定と表示は下でジャンルの順に
    let jobs: Vec<(Genre, &str)> = heavy_genres()
        .into_iter()
        .filter(|&g| g != Genre::Chiptune)
        .flat_map(|g| ["chime_up", "chime_down"].map(|t| (g, t)))
        .collect();
    let found: Vec<Option<(u64, ChimeShape)>> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, track)| {
                crate::test_jobs::spawn(sc, move || {
                    // ユーロビートはブレイクが無いので下降は出ない。上昇は落ちサビ・ブリッジの頭だけなので、漸進型 (どちらも
                    // 使わない) には無く、グルーヴ型 (2 割前後の落ちサビだけ) は 120 曲まで探す
                    let (seed, s) = (1..=120u64)
                        .map(|seed| (seed, generate(g, seed, &Options::default())))
                        .find(|(_, s)| s.tracks.iter().any(|t| t.name == track))?;
                    Some((seed, chime_shape(&s, track).unwrap()))
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (&(g, track), x) in jobs.iter().zip(found) {
        let Some((seed, c)) = x else {
            // 構成の雛形のジャンルは、宣言に落ちサビ・ブリッジの行が無ければ上昇は出ない (melodic-dubstep。docs/form_per_genre.md 8 章)
            let d = g.def();
            let no_up = !d
                .form_templates
                .iter()
                .flat_map(|t| t.secs)
                .any(|x| matches!(x.part, Part::Quiet | Part::Bridge));
            // 下降はブレイクの頭だけなので、宣言にブレイクの行が無い雛形のジャンルにも無い (minimal-techno。
            // docs/form_per_genre.md 13 章)
            let no_down = !d
                .form_templates
                .iter()
                .flat_map(|t| t.secs)
                .any(|x| x.part == Part::Break);
            assert!(
                (g == Genre::Eurobeat && track == "chime_down")
                    || (track == "chime_down" && no_down)
                    || (track == "chime_up" && no_up),
                "{g:?}: {track} が無い"
            );
            continue;
        };
        println!(
            "{g:?} {seed} {track} {:.0} BPM: -6 dB まで {:.2} 拍 / 最大 {:.2} 拍 / 粒の終わりから -20 dB {:.2} 小節・-40 dB {:.2} 小節",
            c.bpm, c.on6_beats, c.peak_beats, c.tail20_bars, c.tail40_bars
        );
        println!(
            "{g:?} {seed} {track}: 粒の頭 {:.0} ms / 最初の粒 {:.1} dB / -6 dB まで {:.2} 拍 / 最後の粒 {:.1} dB / 終わりから -20 dB {:.2} 秒・-60 dB {:.2} 秒 (残響なしで {:.2} 秒、0.3〜1.5 秒後の残響の寄与 {:+.1} dB) / 次の頭 {:.1} dB / 4 kHz 以上 {:.1} dB・3〜8 kHz {:.1} dB (RMS {:.1} dBFS)",
            c.grain_ms,
            c.first_db,
            c.rise_beats,
            c.last_db,
            c.t20,
            c.t60,
            c.dry_t60,
            c.wet_db,
            c.next_db,
            c.hi4,
            c.mid38,
            c.rms
        );
        // 以前 (粒を 4〜8 拍に広げていたとき) は -6 dB まで 0.95〜3.34 拍、-40 dB まで 0.54〜1.33 小節
        if c.grain_ms < 4.0
            || c.first_db > -10.0
            || c.on6_beats > 0.5
            || !(0.75..=1.5).contains(&c.tail40_bars)
            || c.wet_db < 0.5
            || c.t60 < c.dry_t60 - 0.1
            || (track == "chime_up" && c.next_db > -8.0)
            || c.hi4 > -4.0
        {
            bad.push(format!("{g:?} {seed} {track}: {c:?}"));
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
    let df = 48000.0 / n as f64;
    let tau = std::f64::consts::TAU;
    let mut re: Vec<f64> = mono[at..at + n]
        .iter()
        .enumerate()
        .map(|(i, &x)| x as f64 * (0.5 - 0.5 * (tau * i as f64 / n as f64).cos()))
        .collect();
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    let mags: Vec<f64> = ((100.0 / df) as usize..(8000.0 / df) as usize)
        .map(|k| re[k] * re[k] + im[k] * im[k])
        .collect();
    let mx = mags.iter().cloned().fold(0.0, f64::max);
    let density = mags.iter().filter(|&&p| p > mx * 1e-4).count() as f64 * df;
    LeadFeats {
        rms: m.rms_db,
        body: db(below(1000.0) - below(200.0)),
        air: db(below(8000.0) - below(2000.0)),
        density,
        corr: m.corr,
        mono_db: m.mono_db,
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

// ---------------------------------------------------------------------------
// リードのアタック (docs/sound_design.md「ユーロビートのリード」のアタック)
// ---------------------------------------------------------------------------

/// 16 分のリフ 2 小節 + 休み 1 小節 (145 BPM で 1 音 103 ms)
pub(super) const RIFF16: &str = "1':16 3' 5' 8' 5' 3' 1' 3' 5' 3' 1' 3' 5' 8' 5' 3' | 1':16 3' 5' 8' 5' 3' 1' 3' 5' 3' 1' 3' 5' 8' 5' 3' | .:1";

/// アタックの指標 (16 分の各音の平均。最初の音は除く)
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Attack {
    /// 頭 0〜25 ms と 25〜80 ms の RMS の差 (dB)。大きいほど頭が立つ
    pub(super) head_db: f64,
    /// 発音から、1 ms の RMS が頭 40 ms の最大の -3 dB に届くまで (ms)
    pub(super) rise_ms: f64,
    /// 鳴っている 2 小節の RMS (dBFS)
    pub(super) rms: f64,
}

pub(super) fn attack_of(pcm: &[f32]) -> Attack {
    let mono: Vec<f64> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1]) as f64).collect();
    let step = 60.0 / 145.0 / 4.0 * 48000.0;
    let ms = 48usize;
    let pow = |a: usize, b: usize| {
        mono[a..b.min(mono.len())]
            .iter()
            .map(|v| v * v)
            .sum::<f64>()
            / (b - a) as f64
    };
    let (mut head, mut rise, mut n) = (0.0, 0.0, 0);
    for k in 1..32 {
        let on = (k as f64 * step) as usize;
        head += 10.0 * (pow(on, on + 25 * ms) / pow(on + 25 * ms, on + 80 * ms).max(1e-20)).log10();
        let w: Vec<f64> = (0..40)
            .map(|i| pow(on + i * ms, on + (i + 1) * ms))
            .collect();
        let mx = w.iter().cloned().fold(0.0, f64::max);
        rise += w.iter().position(|&p| p >= mx * 0.5).unwrap_or(40) as f64;
        n += 1;
    }
    let end = (32.0 * step) as usize;
    Attack {
        head_db: head / n as f64,
        rise_ms: rise / n as f64,
        rms: 10.0 * pow(0, end).max(1e-20).log10(),
    }
}

/// 曲のトラック `names` (音源・チェーン・音量。複数なら重ねて。オクターブはそれぞれの配置のまま) で `RIFF16` を 145 BPM で
/// 描画する。`kick` なら 4 つ打ちのキック (音量 0、サイドチェインの検出元) を置いてサイドチェインを効かせ、そうでなければ
/// サイドチェインを外す
pub(super) fn track_riff(s: &Score, names: &[&str], kick: bool) -> Option<Vec<f32>> {
    let mut x = s.clone();
    let mut leads = vec![];
    for name in names {
        let mut lead = x.tracks.iter().find(|t| t.name == *name)?.clone();
        if !kick {
            lead.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
        }
        lead.pan = 0.0;
        // 下支え・ハモリの配置は見ない (層は lead の配置 + 層のオクターブ)
        let octave = lead
            .clips
            .iter()
            .find(|c| {
                c.param.is_none()
                    && !crate::compose::internals::stats::is_under(&c.clip)
                    && !crate::compose::internals::stats::is_harm(&c.clip)
            })?
            .octave;
        lead.clips = vec![Placement {
            clip: "riff".into(),
            at: Pos::START,
            loops: 1,
            transpose: 0,
            octave,
            follow: Follow::None,
            param: None,
            ahead: 0.0,
        }];
        leads.push(lead);
    }
    let mut tracks = vec![];
    if kick {
        let mut k = x.tracks.iter().find(|t| t.name == "kick")?.clone();
        k.volume = 0.0;
        k.clips = vec![Placement {
            clip: "four".into(),
            at: Pos::START,
            loops: 3,
            transpose: 0,
            octave: 0,
            follow: Follow::None,
            param: None,
            ahead: 0.0,
        }];
        tracks.push(k);
    }
    tracks.extend(leads);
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
    let clip = |t: &str| Clip {
        pickup: 0.0,
        notes: Some(NoteSeq::parse(t).unwrap()),
        env: None,
        curve: Curve::Lin,
    };
    x.clips = BTreeMap::from([
        ("riff".to_string(), clip(RIFF16)),
        ("four".to_string(), clip("x:4 x x x")),
    ]);
    x.tracks = tracks;
    x.prune_buses();
    x.master.fx.clear();
    x.master.clips.clear();
    x.master.volume = 1.0;
    Some(crate::render(&x).unwrap().pcm)
}

/// 曲のトラック (音源・チェーン・音量。サイドチェインは外す。複数なら重ねて) で `LEAD_PHRASE` をソロ描画した厚みの指標
pub(super) fn track_feats(s: &Score, names: &[&str]) -> Option<LeadFeats> {
    Some(lead_feats(&track_pcm(s, names)?))
}

/// `track_feats` の描画 (`LEAD_PHRASE` のソロの PCM)
pub(super) fn track_pcm(s: &Score, names: &[&str]) -> Option<Vec<f32>> {
    let mut x = one_score("{type: synth}", LEAD_PHRASE, 3);
    x.tracks.clear();
    // オクターブは最初のトラックとの配置のオクターブの差 (層の 1 オクターブ上など。下支え・ハモリの配置は見ない)
    let oct = |t: &crate::score::Track| {
        t.clips
            .iter()
            .find(|c| {
                c.param.is_none()
                    && !crate::compose::internals::stats::is_under(&c.clip)
                    && !crate::compose::internals::stats::is_harm(&c.clip)
            })
            .map_or(0, |c| c.octave)
    };
    let base = oct(s.tracks.iter().find(|t| t.name == names[0])?);
    for name in names {
        let mut t = s.tracks.iter().find(|t| t.name == *name)?.clone();
        let o = oct(&t) - base;
        t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
        t.pan = 0.0;
        t.clips = vec![Placement {
            clip: "c".into(),
            at: Pos::START,
            loops: 1,
            transpose: 0,
            octave: o,
            follow: Follow::None,
            param: None,
            ahead: 0.0,
        }];
        x.tracks.push(t);
    }
    Some(crate::render(&x).unwrap().pcm)
}

/// 曲中のトラック (複数なら合計) の寄与を、名前が `label` のセクション (`sec_label`) で合計する:
/// (曲 (マスター前) との K 特性の差 dB、帯域 <200 / 200–500 / 500–1k / 1k–5k / >5k の割合 dB、Side − Mid dB)。
/// 複数のトラックはエネルギーの和で近似する (相関は無視)
pub(super) fn track_in_secs(
    s: &Score,
    st: &Stems,
    names: &[&str],
    label: &str,
) -> Option<(f64, [f64; 5], f64)> {
    let ts: Vec<usize> = names
        .iter()
        .filter_map(|n| st.names.iter().position(|x| x == n))
        .collect();
    let (mut acc, mut all) = ([0f64; 7], 0f64);
    for sec in s.sections.iter().filter(|x| sec_label(&x.name) == label) {
        let fr = |bar: u32| st.meta.bars[bar as usize - 1] as usize / BAL_FRAME;
        let (a, b) = (fr(sec.at), fr(sec.at + sec.bars).min(st.pre.len()));
        for i in a..b {
            for &t in &ts {
                for (k, v) in acc.iter_mut().enumerate() {
                    *v += st.e[t][i][k] as f64;
                }
            }
            all += st.pre[i][5] as f64;
        }
    }
    if acc[4] <= 0.0 {
        return None;
    }
    let db = |x: f64| 10.0 * x.max(1e-20).log10();
    let mut bands = [0f64; 5];
    for (i, b) in bands.iter_mut().enumerate() {
        let x = match i {
            0 => acc[0],
            _ => (acc[i] - acc[i - 1]).max(0.0),
        };
        *b = db(x / acc[4]);
    }
    Some((db(acc[5] / all), bands, db(acc[6] / acc[4])))
}

/// ユーロビートのリフとサビの主旋律 (docs/sound_design.md「ユーロビートのサビの主旋律」): リフ (synth riff・アウトロ) は
/// `riff` トラック、サビは `lead` (+ 主旋律の層 `lead_*`) で、音源が違う。lead はリフの区間にノートが無い。
/// 厚み (docs/genres/eurobeat.md 8.6・8.7): `LEAD_PHRASE` をディレイ・リバーブとノイズ無しで描いた音の埋まり (`fill_db`) が、
/// サビの層の合計でリフ以上 (A・B メロは 8.7 から曲ごとの系統の芯だけで、細い系統はリフより埋まらないので見ない)。B メロだけに
/// 二重がある。サビの重ねの持続の 200〜500 Hz の割合が B メロ + `SABI_OVER_B` 以上 (中低域で重い)。
/// サビの芯とアタックの層の合計の 16 分のリフでの頭 − 胴が 3.5 dB 以上・立ち上がりがリフ + 0.3 ms 以内 (サビの芯は
/// 曲ごとに太い音の 4 種から選ぶ。docs/genres/eurobeat.md 8.7)。
/// リフ (曲の riff。チェーン・サイドチェイン込み) 自体も、16 分のリフで頭 25 ms が 25〜80 ms より 3.5 dB 以上大きく (最初の修正前
/// 1.0〜1.8 dB、`punch` の D 80 ms・S 0.45 で音源ごとの平均 3.2〜3.7、D 50 ms・S 0.35・リリース 40 ms で 4.3〜5.2)、
/// 立ち上がり 2 ms 以内、RMS が -26.5 dBFS 以上 (修正前は音源ごとの平均で -25.2〜-25.9。短い音でも音量が保たれる)。
/// (この 3 つは seed 1〜12)。seed 1〜12 でリフの音源が 3 種以上出る。対象は seed 1〜40 (`SABI_SEEDS` で変えられる。曲ごとに並列)
#[test]
fn euro_sabi_vs_riff() {
    let n: u64 = std::env::var("SABI_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = (1..=n)
            .map(|seed| crate::test_jobs::spawn(sc, move || sabi_vs_riff(seed)))
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let kinds: BTreeSet<String> = (1..=12)
        .map(|seed| {
            let s = generate(Genre::Eurobeat, seed, &Options::default());
            synth_name(&s, "riff").unwrap_or_default()
        })
        .collect();
    assert!(kinds.len() >= 3, "{kinds:?}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// サビの重ねの持続の 200〜500 Hz の割合が B メロより多い幅 (dB)
const SABI_OVER_B: f64 = 0.5;

fn sabi_vs_riff(seed: u64) -> Vec<String> {
    use std::collections::BTreeSet;
    let mut bad = vec![];
    let s = generate(Genre::Eurobeat, seed, &Options::default());
    let inst = |n: &str| {
        s.tracks
            .iter()
            .find(|t| t.name == n)
            .map(|t| format!("{:?}", t.inst))
    };
    let (Some(lead), Some(riff)) = (inst("lead"), inst("riff")) else {
        bad.push(format!("seed {seed}: lead / riff が無い"));
        return bad;
    };
    if lead == riff {
        bad.push(format!("seed {seed}: lead と riff が同じ音源"));
    }
    let riff_bars: BTreeSet<u32> = s
        .sections
        .iter()
        .filter(|x| sec_label(&x.name) == "synth riff")
        .flat_map(|x| x.at..x.at + x.bars)
        .collect();
    let lead_bars = note_bars(&s, "lead");
    if !note_bars(&s, "riff").iter().any(|b| riff_bars.contains(b))
        || riff_bars.iter().any(|b| lead_bars.contains(b))
    {
        bad.push(format!(
            "seed {seed}: リフの区間のノートが riff に移っていない"
        ));
    }
    // 厚み (docs/genres/eurobeat.md 8.6): ディレイ・リバーブとノイズを外した音の埋まり (`fill_db`)。主旋律の息のノイズは区間で
    // 同じ (`EURO_BREATH`)、リフは持続のノイズが埋まりの大半なので、ノイズは比べない
    let q = no_noise(&euro_dry(&s));
    let stack = lead_stack(&s);
    let fs = fill_db(&track_pcm(&q, &stack).unwrap());
    let fr = fill_db(&track_pcm(&q, &["riff"]).unwrap());
    // 頭は芯とアタックの層 (`lead_pluck` / `lead_click`) の合計で測る (立ち上がりの遅い芯はアタックの層で頭を作る)
    let head: Vec<&str> = lead_stack(&s)
        .into_iter()
        .filter(|n| matches!(*n, "lead" | "lead_pluck" | "lead_click"))
        .collect();
    let a = attack_of(&track_riff(&s, &head, true).unwrap());
    let ar = attack_of(&track_riff(&s, &["riff"], true).unwrap());
    // A・B メロの主旋律の系統 (`lead_layers::euro_core`)
    let core = crate::compose::internals::sound::lead_layers::sig(
        &s.tracks.iter().find(|t| t.name == "vox").unwrap().inst,
    );
    println!(
        "seed {seed} {core:?} {:?} {:?}: 埋まり {:.1} / {:.1} dB、頭 − 胴 {:.1} / {:.1}、立ち上がり {:.1} / {:.1}",
        synth_name(&s, "riff"),
        stack,
        fs,
        fr,
        a.head_db,
        ar.head_db,
        a.rise_ms,
        ar.rise_ms
    );
    let bmelo: BTreeSet<u32> = s
        .sections
        .iter()
        .filter(|x| sec_label(&x.name) == "B melo")
        .flat_map(|x| x.at..x.at + x.bars)
        .collect();
    let dbl = note_bars(&s, "vox_dbl");
    if dbl.is_empty() || !dbl.is_subset(&bmelo) {
        bad.push(format!("seed {seed}: vox_dbl が B メロだけに無い"));
    }
    // B メロは vox の B メロの配置だけで描く (`track_pcm` は最初の配置の高さに揃える。A メロは 8.8 から 1 オクターブ上)
    let mut qb = q.clone();
    for t in qb.tracks.iter_mut().filter(|t| t.name == "vox") {
        t.clips
            .retain(|c| c.param.is_some() || bmelo.contains(&c.at.bar));
    }
    let fa = fill_db(&track_pcm(&q, &["vox"]).unwrap());
    let fb = fill_db(&track_pcm(&qb, &["vox", "vox_dbl"]).unwrap());
    // 重さ: 持続の 200〜500 Hz の割合 (サビは胴で B メロより中低域が多い)
    let low = |q: &Score, n: &[&str]| {
        let pcm = track_pcm(q, n).unwrap();
        10.0 * (sustain_band(&pcm, 200.0, 500.0) / sustain_band(&pcm, 20.0, 20000.0)).log10()
    };
    let (ls, lb) = (low(&q, &stack), low(&qb, &["vox", "vox_dbl"]));
    println!(
        "seed {seed}: 埋まり A メロ {fa:.1} / B メロ {fb:.1} dB、200–500 サビ {ls:.1} / B メロ {lb:.1} dB"
    );
    if ls < lb + SABI_OVER_B {
        bad.push(format!(
            "seed {seed}: 200–500 サビ {ls:.1} / B メロ {lb:.1} dB"
        ));
    }
    if fs < fr || a.head_db < 3.5 || a.rise_ms > ar.rise_ms + 0.3 {
        bad.push(format!(
            "seed {seed}: サビ {fs:?} {a:?} / リフ {fr:?} {ar:?}"
        ));
    }
    // リフ自体の検査は seed 1〜12 (以前の `euro_lead_attack` の曲。13 以降は RMS が -26.5 を少し下回る曲がある: 25・31 で -26.7)
    if seed <= 12 && (ar.head_db < 3.5 || ar.rise_ms > 2.0 || ar.rms < -26.5) {
        bad.push(format!(
            "seed {seed} リフ {:?}: {ar:?}",
            synth_name(&s, "riff")
        ));
    }
    bad
}

/// 音の埋まり具合 (厚みの指標): `LEAD_PHRASE` の全音符 (2 小節目) の頭から 0.2 秒後から 4 窓 (8192 サンプルずつ) の、
/// 200 Hz〜5 kHz のパワースペクトルの平坦さ (幾何平均 / 算術平均、dB) の平均。倍音の間が埋まるほど 0 に近い
/// (ユニゾンのデチューン・オクターブの重ね・広がりの層で上がる。1 本の波形は倍音の間が空いて低い)
pub(super) fn fill_db(pcm: &[f32]) -> f64 {
    let ws = sustain_power(pcm, 200.0, 5000.0);
    ws.iter()
        .map(|p| {
            let gm = p.iter().map(|v| v.ln()).sum::<f64>() / p.len() as f64;
            let am = p.iter().sum::<f64>() / p.len() as f64;
            10.0 * (gm.exp() / am).log10()
        })
        .sum::<f64>()
        / ws.len() as f64
}

/// `LEAD_PHRASE` の全音符の持続 (頭から 0.2 秒あと) の 4 窓 (8192 サンプル、Hann) の `lo`〜`hi` Hz のパワー (窓ごと、ビンごと)
pub(super) fn sustain_power(pcm: &[f32], lo: f64, hi: f64) -> Vec<Vec<f64>> {
    let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    let n = 8192;
    let at = (4.0 * 60.0 / 145.0 * 48000.0 + 0.2 * 48000.0) as usize;
    let df = 48000.0 / n as f64;
    let tau = std::f64::consts::TAU;
    (0..4)
        .map(|w| {
            let mut re: Vec<f64> = mono[at + w * n..at + (w + 1) * n]
                .iter()
                .enumerate()
                .map(|(i, &x)| x as f64 * (0.5 - 0.5 * (tau * i as f64 / n as f64).cos()))
                .collect();
            let mut im = vec![0.0; n];
            fft(&mut re, &mut im);
            ((lo / df) as usize..(hi / df) as usize)
                .map(|k| (re[k] * re[k] + im[k] * im[k]).max(1e-30))
                .collect()
        })
        .collect()
}

/// 全音符の持続の `lo`〜`hi` Hz のパワーの合計 (4 窓)
pub(super) fn sustain_band(pcm: &[f32], lo: f64, hi: f64) -> f64 {
    sustain_power(pcm, lo, hi).iter().flatten().sum()
}

/// 全音符の持続の 6 kHz より上でノイズが占める割合 (%): ノイズを外した音 (`no_noise`) と比べる (ノイズと鋸波は無相関なのでパワーが足し算)
pub(super) fn noise_share(s: &Score, names: &[&str]) -> f64 {
    let a = sustain_band(&track_pcm(s, names).unwrap(), 6000.0, 20000.0);
    let b = sustain_band(&track_pcm(&no_noise(s), names).unwrap(), 6000.0, 20000.0);
    100.0 * (1.0 - b / a).max(0.0)
}

/// 音源のノイズを全部外す (厚みを鋸波などの重ねだけで数える。ノイズは倍音の間を埋めて `fill_db` を上げるが、聴いて厚くはならない)
pub(super) fn no_noise(s: &Score) -> Score {
    let mut q = s.clone();
    for t in &mut q.tracks {
        if let Instrument::Synth(p) = &mut t.inst {
            p.noise = 0.0;
        }
    }
    q
}

/// 曲のトラックからディレイ・リバーブを外す (音源と歪み・EQ だけの厚みを測る。前の音の残響が倍音の密度に混ざらない)
pub(super) fn euro_dry(s: &Score) -> Score {
    use crate::fx::FxSpec;
    let mut x = s.clone();
    for t in &mut x.tracks {
        t.fx.retain(|f| !matches!(f, FxSpec::Delay(_) | FxSpec::Reverb(_)));
    }
    x
}

/// 主旋律の一時的な音色替え (docs/sound_design.md「主旋律の一時的な音色替え」): ハウス・ディープハウス・チップチューン
/// × 20 曲で `lead_alt` の入る曲が 5〜15 曲、lead_alt の音源は lead と違い、ノートはドロップ / サビ (kind drop) と
/// アウトロで始まる配置が無い (曲の顔の音色は lead のまま)、`LEAD_PHRASE` のソロの RMS が lead と ±2.5 dB 以内
/// (揺らぎ (vary) は lead と lead_alt で別々に掛かるので、音色ごとの合わせの残りと合わせて ±2.5)。
/// ほかのジャンルには入らない
#[test]
fn lead_alt_switch() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    for g in heavy_genres() {
        let mut n = 0;
        for seed in 1..=20u64 {
            let s = generate(g, seed, &Options::default());
            let Some(alt) = s.tracks.iter().find(|t| t.name == "lead_alt") else {
                continue;
            };
            n += 1;
            let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
            if format!("{:?}", alt.inst) == format!("{:?}", lead.inst) {
                bad.push(format!("{g:?} {seed}: lead と同じ音源"));
            }
            let face: BTreeSet<u32> = s
                .sections
                .iter()
                .filter(|x| matches!(x.kind, K::Drop | K::Outro))
                .flat_map(|x| x.at..x.at + x.bars)
                .collect();
            // 配置の頭で見る (ビルドの終わりのロールはドロップの頭へ向かうアウフタクトを含む)
            if alt
                .clips
                .iter()
                .any(|pl| pl.param.is_none() && face.contains(&pl.at.bar))
            {
                bad.push(format!(
                    "{g:?} {seed}: ドロップ / サビ・アウトロに lead_alt"
                ));
            }
            let (a, l) = (
                track_feats(&s, &["lead_alt"]).unwrap(),
                track_feats(&s, &["lead"]).unwrap(),
            );
            if (a.rms - l.rms).abs() > 2.5 {
                bad.push(format!(
                    "{g:?} {seed}: RMS lead_alt {:.1} / lead {:.1}",
                    a.rms, l.rms
                ));
            }
        }
        println!("{g:?}: lead_alt {n} / 20 曲");
        let want = matches!(g, Genre::PianoHouse | Genre::DeepHouse | Genre::Chiptune);
        if want && !(5..=15).contains(&n) || !want && n > 0 {
            bad.push(format!("{g:?}: lead_alt {n} / 20 曲"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ---------------------------------------------------------------------------
// 主役と伴奏のバランス (docs/sound_design.md「主役の聞き取りやすさ」)
// ---------------------------------------------------------------------------

/// 計測のフレーム (10 ms)
pub(super) const BAL_FRAME: usize = 480;
/// 帯域の境目 (Hz): <200 / 200–500 / 500–1k / 1k–5k / >5k
pub(super) const BAL_EDGES: [f64; 4] = [200.0, 500.0, 1000.0, 5000.0];
/// 主役の候補 (この順に、セクションの半分以上の小節でノートがあるトラックを主役とみなす) と、主旋律の層
/// (`sound::lead_layers`。ドロップ / サビの lead と同じ音符)。曲の指紋 (`fingerprint`) と同じ並び
pub(super) use crate::compose::internals::fingerprint::{LEAD_LAYERS, MAIN_ORDER};
/// 主旋律と同じ旋律を重ねるレイヤー (伴奏にもマスキングにも数えず、主役との差だけ見る)
pub(super) const LAYERS: &[&str] = &[
    "lead2",
    "gtr_lead",
    "lead_oct",
    "lead_dbl",
    "lead_wide",
    "lead_pluck",
    "lead_click",
    "lead_5th",
    "lead_air",
];

/// lead と、曲にある主旋律の層
pub(super) fn lead_stack(s: &Score) -> Vec<&'static str> {
    std::iter::once("lead")
        .chain(
            LEAD_LAYERS
                .iter()
                .copied()
                .filter(|n| s.tracks.iter().any(|t| t.name == *n)),
        )
        .collect()
}
/// 伴奏 (ドラム・ベース・変わり目の FX を除く上物。主役になったトラックは除いて数える)
pub(super) const ACCOMP: &[&str] = &[
    "lead", "keys", "keys_pno", "vox", "arp", "pizz", "chords", "ep", "str", "pno", "gtr", "gtr2",
    "pad", "pad2", "pulse2",
    // melodic-dubstep のドロップのスーパーソーの壁 (docs/genres/melodic-dubstep.md 2.2)
    "wall",
];
pub(super) const BASSES: &[&str] = &["bass", "sub", "tri"];
/// 打楽器。変わり目の FX (ライザー・インパクトなど) は伴奏にもドラムにも数えない
pub(super) const DRUMS: &[&str] = &[
    "kick", "clap", "snare", "hat", "ohat", "perc", "shaker", "crash", "ride",
];

/// 2 次の IIR (転置直接形 II)
#[derive(Clone, Copy)]
pub(super) struct Bq([f64; 5], f64, f64);

impl Bq {
    pub(super) fn run(&mut self, x: f64) -> f64 {
        let [b0, b1, b2, a1, a2] = self.0;
        let y = b0 * x + self.1;
        self.1 = b1 * x - a1 * y + self.2;
        self.2 = b2 * x - a2 * y;
        y
    }
    /// Butterworth のローパス (Q = 1/√2、48 kHz)
    pub(super) fn lp(fc: f64) -> Bq {
        let w = std::f64::consts::TAU * fc / 48_000.0;
        let (s, c) = w.sin_cos();
        let al = s / std::f64::consts::SQRT_2;
        let a0 = 1.0 + al;
        let b = (1.0 - c) / 2.0 / a0;
        Bq([b, 2.0 * b, b, -2.0 * c / a0, (1.0 - al) / a0], 0.0, 0.0)
    }
}

/// ITU-R BS.1770 の K 特性 (48 kHz の係数): 高域のシェルフ (+4 dB) + 38 Hz のハイパス
pub(super) fn k_weight() -> [Bq; 2] {
    [
        Bq(
            [
                1.535_124_859_586_97,
                -2.691_696_189_406_38,
                1.198_392_810_852_85,
                -1.690_659_293_182_41,
                0.732_480_774_215_85,
            ],
            0.0,
            0.0,
        ),
        Bq(
            [1.0, -2.0, 1.0, -1.990_047_454_833_98, 0.990_072_250_366_21],
            0.0,
            0.0,
        ),
    ]
}

/// 100 ms ごとの K 特性の平均二乗 (L + R) から統合ラウドネス (LUFS): 400 ms の窓を 100 ms ずつ、絶対 −70 と相対 −10 LU のゲート
pub(super) fn lufs(blk: &[f64]) -> f64 {
    let z: Vec<f64> = blk
        .windows(4)
        .map(|w| w.iter().sum::<f64>() / 4.0)
        .collect();
    let l = |x: f64| -0.691 + 10.0 * x.max(1e-20).log10();
    let gate = |th: f64| -> Vec<f64> { z.iter().cloned().filter(|&x| l(x) > th).collect() };
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let rel = l(mean(&gate(-70.0))) - 10.0;
    l(mean(&gate(rel.max(-70.0))))
}

/// ステレオ PCM の統合ラウドネス (LUFS)
pub(super) fn loudness(pcm: &[f32]) -> f64 {
    let mut k = [k_weight(), k_weight()];
    let blk: Vec<f64> = pcm
        .as_chunks::<9600>()
        .0
        .iter()
        .map(|b| {
            let e: f64 = b
                .iter()
                .enumerate()
                .map(|(i, &x)| k[i % 2].iter_mut().fold(x as f64, |y, q| q.run(y)).powi(2))
                .sum();
            e / 4800.0
        })
        .collect();
    lufs(&blk)
}

/// 1 系統の解析: 10 ms ごとに [<200, <500, <1k, <5k を通したエネルギー, 全体, K 特性, Side] (Mid = (L+R)/2)
#[derive(Clone)]
struct Chan {
    lp: [[Bq; 2]; 4],
    k: [Bq; 2],
    acc: [f64; 7],
}

impl Chan {
    fn new() -> Chan {
        Chan {
            lp: BAL_EDGES.map(|f| [Bq::lp(f); 2]),
            k: k_weight(),
            acc: [0.0; 7],
        }
    }
    fn push(&mut self, l: f32, r: f32) {
        let (m, s) = (0.5 * (l + r) as f64, 0.5 * (l - r) as f64);
        for (i, f) in self.lp.iter_mut().enumerate() {
            let y = f[0].run(m);
            let y = f[1].run(y);
            self.acc[i] += y * y;
        }
        self.acc[4] += m * m;
        let k = self.k[0].run(m);
        let k = self.k[1].run(k);
        self.acc[5] += k * k;
        self.acc[6] += s * s;
    }
    fn take(&mut self) -> [f32; 7] {
        let v = self.acc.map(|x| x as f32);
        self.acc = [0.0; 7];
        v
    }
}

/// 帯域 (0: <200, 1: 200–500, 2: 500–1k, 3: 1k–5k, 4: >5k) のエネルギー。5: K 特性、6: Side
pub(super) fn bal_band(v: &[f32; 7], i: usize) -> f64 {
    match i {
        1..=4 => (v[i] as f64 - v[i - 1] as f64).max(0.0),
        _ => v[i] as f64,
    }
}

/// 高域の解析の境目 (Hz、1/3 オクターブ刻み)。`Hf::above` の添字に対応
pub(super) const HF_EDGES: [f64; 9] = [
    2000.0, 2520.0, 3175.0, 4000.0, 5040.0, 6350.0, 8000.0, 10080.0, 12700.0,
];

/// 高域の量の解析 (モノラル): 境目ごとに 8 次の Butterworth ローパス (2 次 × 4) を通し、全体 − 通過分 = 境目より上のエネルギー
#[derive(Clone)]
pub(super) struct Hf {
    lp: [[Bq; 4]; 9],
    pub(super) above: [f64; 9],
    /// 200 Hz より下のエネルギー (中音域 200 Hz〜2 kHz の量を出すため)
    lo: [Bq; 4],
    pub(super) below200: f64,
    pub(super) total: f64,
    /// 鳴っている 10 ms (トラックの最大の -40 dB 以上) のエネルギーの平均 (`track_hf` が埋める)
    pub(super) active: f64,
}

impl Hf {
    pub(super) fn new() -> Hf {
        Hf {
            lp: HF_EDGES.map(|f| [Bq::lp(f); 4]),
            above: [0.0; 9],
            lo: [Bq::lp(200.0); 4],
            below200: 0.0,
            total: 0.0,
            active: 0.0,
        }
    }
    pub(super) fn push(&mut self, x: f64) {
        self.total += x * x;
        for (f, a) in self.lp.iter_mut().zip(&mut self.above) {
            let y = f.iter_mut().fold(x, |y, b| b.run(y));
            *a += x * x - y * y;
        }
        let y = self.lo.iter_mut().fold(x, |y, b| b.run(y));
        self.below200 += y * y;
    }
    /// 200 Hz〜2 kHz のエネルギー
    pub(super) fn mid(&self) -> f64 {
        (self.total - self.below200 - self.above[0]).max(0.0)
    }
    pub(super) fn push_stereo(&mut self, pcm: &[f32]) {
        for f in pcm.chunks(2) {
            self.push(0.5 * (f[0] + f[1]) as f64);
        }
    }
    pub(super) fn total(&self) -> f64 {
        self.total
    }
    /// `f` Hz (HF_EDGES のどれか) より上のエネルギーの全体比 (dB)
    pub(super) fn ratio_db(&self, f: f64) -> f64 {
        let i = HF_EDGES.iter().position(|&e| e == f).unwrap();
        db_ratio(self.above[i].max(0.0), self.total)
    }
    /// 1/3 オクターブ帯 (HF_EDGES の隣り合う 2 つの間) のエネルギーの全体比 (dB)
    pub(super) fn bands_db(&self) -> [f64; 8] {
        std::array::from_fn(|i| db_ratio((self.above[i] - self.above[i + 1]).max(0.0), self.total))
    }
    /// 3.2〜8 kHz の帯 (3175〜8000 Hz の 4 帯) のうち、下の帯 (2.5〜3.2 kHz) より大きい帯の最大の差 (dB、0 以下なら山なし)
    pub(super) fn peak_3k8k(&self) -> f64 {
        let b = self.bands_db();
        b[2..6].iter().map(|x| x - b[1]).fold(f64::MIN, f64::max)
    }
}

/// 曲を最後まで描画し、名前が `names` のトラックの寄与 (volume / pan 後・マスター前) の高域を解析する。
/// 戻り値は (トラックの添字, 解析) の組
pub(super) fn track_hf(s: &Score, names: &[&str]) -> (Vec<usize>, Vec<Hf>) {
    let idx: Vec<usize> = (0..s.tracks.len())
        .filter(|&i| names.contains(&s.tracks[i].name.as_str()))
        .collect();
    let mut r = crate::render::Renderer::new(s).unwrap();
    let total = r.meta().total_frames as usize;
    let group: Vec<usize> = (0..s.tracks.len())
        .map(|i| idx.iter().position(|&j| j == i).unwrap_or(usize::MAX))
        .collect();
    let group = by_input(s, &group);
    let block = BAL_FRAME * 20;
    let mut out = vec![0.0; block * 2];
    let mut st = vec![vec![0.0; block * 2]; idx.len()];
    // 解析 (`Hf`) は描画より重いので、トラックごとのスレッドで描画と並べて回す (ブロックの順に足すので値は 1 本で回すのと同じ)。
    // 呼ぶ側が test_jobs の枠を持っていることがあるので、枠は取らない
    let hf = std::thread::scope(|sc| {
        let (txs, hs): (Vec<_>, Vec<_>) = (0..idx.len())
            .map(|_| {
                let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(8);
                let h = sc.spawn(move || {
                    let (mut h, mut fr) = (Hf::new(), vec![]);
                    for x in rx {
                        h.push_stereo(&x);
                        for c in x.chunks(BAL_FRAME * 2) {
                            fr.push(c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>());
                        }
                    }
                    let mx = fr.iter().cloned().fold(0.0, f64::max);
                    let a: Vec<f64> = fr.iter().cloned().filter(|x| *x > mx * 1e-4).collect();
                    h.active = a.iter().sum::<f64>() / a.len().max(1) as f64;
                    h
                });
                (tx, h)
            })
            .unzip();
        let mut done = 0;
        while done < total {
            let k = r.render_stems(&mut out[..block.min(total - done) * 2], &group, &mut st);
            if k == 0 {
                break;
            }
            for (tx, x) in txs.iter().zip(&st) {
                tx.send(x[..k * 2].to_vec()).unwrap();
            }
            done += k;
        }
        drop(txs);
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    (idx, hf)
}

/// マスターの帯域の境目 (Hz): <120 / 120–500 / 500–2k / 2–4k / 4–8k / 8–12k / >12k
pub(super) const MASTER_EDGES: [f64; 8] =
    [20.0, 120.0, 500.0, 2000.0, 4000.0, 8000.0, 12000.0, 22000.0];

/// `MASTER_EDGES` の帯の名前 (<20 / 20–120 / … / 12–22k / >22k)。上の境目を 22 kHz にしたのは、解析のローパスの肩 (20 kHz で −12 dB) で 16〜20 kHz の音が「超音波」に数えられないようにするため (18 kHz の漏れ 4 %)
pub(super) const MASTER_BANDS: [&str; 9] = [
    "<20",
    "20–120",
    "120–500",
    "500–2k",
    "2–4k",
    "4–8k",
    "8–12k",
    "12–20k",
    ">20k",
];

/// マスター (ステレオの PCM) の帯域ごとのエネルギーの全体比 (dB、`MASTER_BANDS` の 9 帯) と、355 Hz〜11.4 kHz の
/// 1 オクターブ帯 (6 帯) のエネルギーの傾き (dB/oct、最小二乗。ピンクノイズで 0)。ローパスは 48 dB/oct の Butterworth の
/// 4 段 (20 Hz の極は f32 だと丸めが効くので f64)
pub(super) fn master_bands(pcm: &[f32]) -> ([f64; 9], f64) {
    let mono: Vec<f64> = pcm
        .chunks(2)
        .map(|f| 0.5 * (f[0] as f64 + f[1] as f64))
        .collect();
    let lp = |fc: f64| -> f64 {
        let w = std::f64::consts::TAU * fc / 48_000.0;
        let (s, c) = w.sin_cos();
        let al = s * std::f64::consts::FRAC_1_SQRT_2;
        let a0 = 1.0 + al;
        let (b0, b1, a1, a2) = (
            (1.0 - c) / 2.0 / a0,
            (1.0 - c) / a0,
            -2.0 * c / a0,
            (1.0 - al) / a0,
        );
        let mut y = mono.clone();
        for _ in 0..4 {
            let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
            for v in y.iter_mut() {
                let out = b0 * *v + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2;
                (x2, x1, y2, y1) = (x1, *v, y1, out);
                *v = out;
            }
        }
        y.iter().map(|v| v * v).sum()
    };
    let total = mono.iter().map(|v| v * v).sum::<f64>().max(1e-12);
    let bands = |edges: &[f64]| -> Vec<f64> {
        let mut prev = 0.0;
        let mut v = vec![];
        for &f in edges {
            let b = lp(f);
            v.push(10.0 * ((b - prev).max(1e-12) / total).log10());
            prev = b;
        }
        v.push(10.0 * ((total - prev).max(1e-12) / total).log10());
        v
    };
    let b = bands(&MASTER_EDGES);
    let o = bands(&[177.0, 355.0, 710.0, 1420.0, 2840.0, 5680.0, 11360.0]);
    let ys = &o[1..7];
    let mx = (ys.len() as f64 - 1.0) / 2.0;
    let my = ys.iter().sum::<f64>() / ys.len() as f64;
    let (num, den) = ys.iter().enumerate().fold((0.0, 0.0), |a, (i, y)| {
        let dx = i as f64 - mx;
        (a.0 + dx * (y - my), a.1 + dx * dx)
    });
    (std::array::from_fn(|i| b[i]), num / den)
}

/// 4〜22 kHz (聞こえる高域。帯域制限で 20 kHz から上はほぼ無い) のエネルギーの全体比 (dB)
pub(super) fn audible_highs(b: &[f64; 9]) -> f64 {
    10.0 * b[5..8]
        .iter()
        .map(|x| 10f64.powf(x / 10.0))
        .sum::<f64>()
        .log10()
}

/// マスターの EQ はブーストしない (docs/sound_design.md「高域の戻し」): 作曲が書くマスターのチェーンの eq の
/// low / mid / mid2 / high が 0 dB 以下 (明るさはトラック側のカットを緩めて出す)
#[test]
fn master_eq_no_boost() {
    for g in heavy_genres() {
        let s = generate(g, 1, &Options::default());
        for f in &s.master.fx {
            if let crate::fx::FxSpec::Eq(e) = f {
                for (name, v) in [
                    ("low", e.low),
                    ("mid", e.mid),
                    ("mid2", e.mid2),
                    ("high", e.high),
                ] {
                    assert!(v <= 0.0, "{g:?}: マスターの eq の {name} が +{v} dB");
                }
            }
        }
    }
}

/// 曲ごとの音色の揺らぎ (docs/sound_design.md「曲ごとの音色の揺らぎ」): seed が違えば
/// pad・lead の音源かチェーンの値が違う
#[test]
fn timbre_varies_per_seed() {
    let key = |s: &Score, name: &str| {
        s.tracks
            .iter()
            .find(|t| t.name == name)
            .map(|t| format!("{:?}{:?}", t.inst, t.fx))
    };
    for g in heavy_genres() {
        let a = generate(g, 1, &Options::default());
        let b = generate(g, 2, &Options::default());
        for name in ["pad", "lead"] {
            if let (Some(x), Some(y)) = (key(&a, name), key(&b, name)) {
                assert_ne!(x, y, "{g:?} {name}: seed 1 と 2 で同じ値");
            }
        }
    }
}

/// トラックごとのまとまり (`group[トラック]`) を、`render_stems` が受けるマスターの入力ごとに並べ替える。マスターの入力は
/// バスへ送らないトラック → バスの順。バスの出力は最初に受けるトラック (from、無ければ送りの最初) のまとまりに足す
/// (オケヒのバスなら芯の `orch` に、層と残響をまとめて数える)
pub(super) fn by_input(s: &Score, group: &[usize]) -> Vec<usize> {
    let of = |name: &str| {
        s.tracks
            .iter()
            .position(|t| t.name == name)
            .map_or(usize::MAX, |i| group[i])
    };
    s.tracks
        .iter()
        .filter(|t| !s.buses.iter().any(|b| b.from.contains(&t.name)))
        .map(|t| of(&t.name))
        .chain(s.buses.iter().map(|b| {
            b.from
                .first()
                .or(b.sends.first().map(|x| &x.track))
                .map_or(usize::MAX, |t| of(t))
        }))
        .collect()
}

/// 1 曲をトラックごとに解析した結果 (10 ms ごと)
pub(super) struct Stems {
    pub(super) names: Vec<String>,
    /// [トラック][フレーム] (`Chan` の 7 値)
    pub(super) e: Vec<Vec<[f32; 7]>>,
    /// マスター前の合計とマスター後の出力
    pub(super) pre: Vec<[f32; 7]>,
    pub(super) out: Vec<[f32; 7]>,
    pub(super) meta: crate::render::RenderMeta,
    pub(super) peak: f32,
    /// 描画した区間の RMS (dBFS)
    pub(super) rms_db: f64,
}

/// 返りのダッキング (`ShareDef::pump`) のあるホールを、送るトラックごとの同じバスに分ける。返りの沈みはインサートでは表せず、外して
/// 測ると、沈む分だけ多く送っているパッドの残響を実際より大きく数えるため。送り手が 1 つなので [`by_input`] がそのトラックに数え、
/// リバーブもダッキングも線形なので、足すと元のバスの出力と同じ
fn split_pumped(s: &Score) -> Score {
    let mut x = s.clone();
    for b in std::mem::take(&mut x.buses) {
        if b.name == crate::compose::internals::sound::space::HALL
            && b.fx.iter().any(|f| f.name() == "duck")
        {
            for snd in &b.sends {
                let name = format!("{}_{}", b.name, snd.track);
                let (from, to) = (format!("send.{}", b.name), format!("send.{name}"));
                for t in x.tracks.iter_mut().filter(|t| t.name == snd.track) {
                    for c in &mut t.clips {
                        if c.param.as_ref() == Some(&from) {
                            c.param = Some(to.clone());
                        }
                    }
                }
                let sends = vec![snd.clone()];
                x.buses.push(crate::score::Bus {
                    name,
                    sends,
                    ..b.clone()
                });
            }
        } else {
            x.buses.push(b);
        }
    }
    x
}

/// 曲を `until` フレームまで描画し、トラックごとの寄与 (volume / pan 後・マスター前) を 10 ms ごとに解析する。
/// 共有の空間のバスは [`inline_space`] でインサートに戻して描く (ギャップの尾のバスのオートメーションは外れる)。返りのダッキングの
/// あるバスは [`split_pumped`] で送り手ごとに分ける
pub(super) fn stems(s: &Score, until: Option<u64>) -> Stems {
    // 共有の空間 (段 7) はトラックのインサートに戻して、残響をそれぞれのトラックの寄与に数える
    let s = &inline_space(&split_pumped(s));

    let mut r = crate::render::Renderer::new(s).unwrap();
    let meta = r.meta().clone();
    let total = until.unwrap_or(meta.total_frames).min(meta.total_frames) as usize;
    let n = s.tracks.len();
    let group = by_input(s, &(0..n).collect::<Vec<_>>());
    let block = BAL_FRAME * 20;
    let mut out = vec![0.0; block * 2];
    let mut st = vec![vec![0.0; block * 2]; n];
    // トラックごとの解析は重いので、トラックごとのスレッドで描画と並べて回す (`track_hf` と同じ。サンプルの順に足し、10 ms の
    // 区切りも同じなので値は 1 本で回すのと同じ)。呼ぶ側が test_jobs の枠を持っていることがあるので、枠は取らない
    let (e, [pre, out_e], peak, sq, done) = std::thread::scope(|sc| {
        let (txs, hs): (Vec<_>, Vec<_>) = (0..n)
            .map(|_| {
                let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(8);
                let h = sc.spawn(move || {
                    let (mut c, mut v, mut f) = (Chan::new(), vec![], 0usize);
                    for x in rx {
                        for p in x.chunks(2) {
                            c.push(p[0], p[1]);
                            f += 1;
                            if f % BAL_FRAME == 0 {
                                v.push(c.take());
                            }
                        }
                    }
                    v
                });
                (tx, h)
            })
            .unzip();
        let mut ch = [Chan::new(), Chan::new()];
        let mut res = [vec![], vec![]];
        let (mut peak, mut sq, mut done) = (0f32, 0f64, 0usize);
        while done < total {
            let want = block.min(total - done);
            let k = r.render_stems(&mut out[..want * 2], &group, &mut st);
            if k == 0 {
                break;
            }
            for (tx, x) in txs.iter().zip(&st) {
                tx.send(x[..k * 2].to_vec()).unwrap();
            }
            for i in 0..k {
                let (mut pl, mut pr) = (0f32, 0f32);
                for x in &st {
                    pl += x[i * 2];
                    pr += x[i * 2 + 1];
                }
                let (l, rr) = (out[i * 2], out[i * 2 + 1]);
                ch[0].push(pl, pr);
                ch[1].push(l, rr);
                peak = peak.max(l.abs()).max(rr.abs());
                sq += (l as f64).powi(2) + (rr as f64).powi(2);
                if (done + i + 1) % BAL_FRAME == 0 {
                    for (c, v) in ch.iter_mut().zip(res.iter_mut()) {
                        v.push(c.take());
                    }
                }
            }
            done += k;
        }
        drop(txs);
        let e: Vec<Vec<[f32; 7]>> = hs.into_iter().map(|h| h.join().unwrap()).collect();
        (e, res, peak, sq, done)
    });
    Stems {
        names: s.tracks.iter().map(|t| t.name.clone()).collect(),
        e,
        pre,
        out: out_e,
        meta,
        peak,
        rms_db: 10.0 * (sq / (2 * done.max(1)) as f64).max(1e-20).log10(),
    }
}

/// トラックのノートがある小節 (1 始まり。小節頭に向けたアウフタクトは前の小節から)
pub(super) fn note_bars(s: &Score, track: &str) -> BTreeSet<u32> {
    let mut bars = BTreeSet::new();
    let Some(t) = s.tracks.iter().find(|t| t.name == track) else {
        return bars;
    };
    for pl in t.clips.iter().filter(|p| p.param.is_none()) {
        let c = &s.clips[&pl.clip];
        let pk = (c.pickup / 4.0).ceil() as u32;
        let n = ((pl.loops as f64 * c.body_len() + c.pickup) / 4.0).ceil() as u32;
        let a = pl.at.bar.saturating_sub(pk).max(1);
        bars.extend(a..a + n.max(1));
    }
    bars
}

/// セクションの種類の名前 (セクション名の数字の前まで: "drop"・"synth riff"・"sabi"・"theme A" など)
pub(super) fn sec_label(name: &str) -> String {
    name.split(|c: char| c.is_ascii_digit() || c == '(')
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

/// 1 セクションの主役と伴奏のバランス
#[derive(Clone, Debug, Default)]
pub(super) struct SecBal {
    pub(super) label: String,
    pub(super) bar: u32,
    pub(super) main: String,
    /// 主役 − 伴奏 (ドラム・ベース・レイヤー・FX を除く上物の合計) の K 特性のエネルギー (dB、主役が鳴っている 10 ms)
    pub(super) d_acc: f64,
    /// 主役 − ドラムとベースの合計 (dB、K 特性)
    pub(super) d_db: f64,
    /// 帯域ごとの主役 − それ以外 (伴奏 + ドラム + ベース) (dB)。3 が 1k–5k (明瞭度の帯域)
    pub(super) bands: [f64; 5],
    /// 1k–5k で主役がそれ以外より小さい 50 ms の割合
    pub(super) masked: f64,
    /// 主役の Side / Mid (dB)
    pub(super) side: f64,
    /// トラックごとの主役との差 (dB、K 特性。ドラム・FX を含む全トラック)
    pub(super) rel: Vec<(String, f64)>,
    /// キックの鳴っている 10 ms のマスターのゲインの落ち (dB、キックの無い 10 ms との差)
    pub(super) master_gr: f64,
}

pub(super) fn db_ratio(a: f64, b: f64) -> f64 {
    (10.0 * (a.max(1e-20) / b.max(1e-20)).log10()).clamp(-60.0, 60.0)
}

/// 曲のセクションごとに主役を決めてバランスを測る (主役のいないセクション・描画していないセクションは飛ばす)
pub(super) fn balance(s: &Score, st: &Stems) -> Vec<SecBal> {
    let idx = |n: &str| st.names.iter().position(|x| x == n);
    let frames = st.pre.len();
    let fr_of = |f: u64| (f as usize / BAL_FRAME).min(frames);
    let mut out = vec![];
    for sec in &st.meta.sections {
        // 次のセクションの弱起 (主旋律のパートがセクションの終わりから先に入る拍) は次のセクションの主役なので、
        // このセクションの伴奏に数えない (歌もの型の B メロの vox の終わりに入るドロップの主題の弱起など)
        let next = Pos::bar(sec.bar + sec.bars);
        let pk = s
            .tracks
            .iter()
            .filter(|t| MAIN_ORDER.contains(&t.name.as_str()))
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none() && c.at == next)
            .map(|c| s.clips[&c.clip].pickup)
            .fold(0.0, f64::max);
        let beat = st.meta.bars.get(sec.bar as usize).map_or(0.0, |&x| {
            (x - st.meta.bars[sec.bar as usize - 1]) as f64 / 4.0
        });
        let end = sec.end.saturating_sub((pk * beat) as u64);
        let (a, e) = (fr_of(sec.start), fr_of(end));
        if e < a + 100 || (sec.end as usize) > frames * BAL_FRAME + BAL_FRAME {
            continue;
        }
        let in_sec = |bars: &BTreeSet<u32>| bars.range(sec.bar..sec.bar + sec.bars).count();
        let Some(main) = MAIN_ORDER
            .iter()
            .filter(|n| idx(n).is_some())
            .find(|n| in_sec(&note_bars(s, n)) * 2 >= sec.bars as usize)
        else {
            continue;
        };
        let mi = idx(main).unwrap();
        let mb = note_bars(s, main);
        // 主役のノートがある小節の 10 ms のうち、主役が最大の -30 dB 以上で鳴っているもの
        let bar_of = |f: usize| st.meta.bar_at((f * BAL_FRAME) as u64);
        let cand: Vec<usize> = (a..e).filter(|&f| mb.contains(&bar_of(f))).collect();
        let mx = cand.iter().map(|&f| st.e[mi][f][5]).fold(0f32, f32::max);
        let act: Vec<usize> = cand
            .into_iter()
            .filter(|&f| st.e[mi][f][5] > mx * 1e-3)
            .collect();
        if act.len() < 50 {
            continue;
        }
        let of = |names: &[&str], k: usize, f: usize| -> f64 {
            st.names
                .iter()
                .enumerate()
                .filter(|(t, n)| *t != mi && names.contains(&n.as_str()))
                .map(|(t, _)| bal_band(&st.e[t][f], k))
                .sum()
        };
        let others = |k: usize, f: usize| of(ACCOMP, k, f) + of(DRUMS, k, f) + of(BASSES, k, f);
        let sum = |g: &dyn Fn(usize) -> f64| act.iter().map(|&f| g(f)).sum::<f64>();
        let me = |k: usize| sum(&|f| bal_band(&st.e[mi][f], k));
        let mut b = SecBal {
            label: sec_label(&sec.name),
            bar: sec.bar,
            main: main.to_string(),
            d_acc: db_ratio(me(5), sum(&|f| of(ACCOMP, 5, f))),
            d_db: db_ratio(me(5), sum(&|f| of(DRUMS, 5, f) + of(BASSES, 5, f))),
            side: db_ratio(me(6), sum(&|f| st.e[mi][f][4] as f64)),
            ..Default::default()
        };
        for (k, band) in b.bands.iter_mut().enumerate() {
            *band = db_ratio(me(k), sum(&|f| others(k, f)));
        }
        let (mut win, mut masked) = (0usize, 0usize);
        for w in act.chunks(5) {
            let m: f64 = w.iter().map(|&f| bal_band(&st.e[mi][f], 3)).sum();
            let o: f64 = w.iter().map(|&f| others(3, f)).sum();
            win += 1;
            masked += (m < o) as usize;
        }
        b.masked = masked as f64 / win.max(1) as f64;
        for (t, n) in st.names.iter().enumerate() {
            let x = sum(&|f| st.e[t][f][5] as f64);
            if t != mi && x > 0.0 {
                b.rel.push((n.clone(), db_ratio(x, me(5))));
            }
        }
        // マスターのコンプ / リミッタのゲイン (出力 / マスター前) の、キックが鳴っている 10 ms とそれ以外の差
        if let Some(k) = idx("kick") {
            let kmax = (a..e).map(|f| st.e[k][f][4]).fold(0f32, f32::max);
            let g = |f: usize| db_ratio(st.out[f][4] as f64, st.pre[f][4] as f64);
            let (mut on, mut off) = ((0.0, 0), (0.0, 0));
            for f in (a..e).filter(|&f| st.pre[f][4] > 0.0) {
                if st.e[k][f][4] > kmax * 0.1 {
                    on = (on.0 + g(f), on.1 + 1);
                } else if st.e[k][f][4] < kmax * 1e-3 {
                    off = (off.0 + g(f), off.1 + 1);
                }
            }
            if on.1 > 0 && off.1 > 0 {
                b.master_gr = on.0 / on.1 as f64 - off.0 / off.1 as f64;
            }
        }
        out.push(b);
    }
    out
}

/// ステップ型 LFO の 1 曲の使い方 (sound/step.rs): (掛けたトラックと行き先, 区間 (開始拍, 終了拍) の外で深さ・drive が 0 でない所, 制約の外)
pub(super) struct StepUse {
    pub(super) parts: Vec<String>,
    outside: Vec<String>,
    bad: Vec<String>,
}

pub(super) fn step_use(s: &crate::score::Score) -> StepUse {
    use crate::score::{Instrument, SectionKind};
    use crate::synth::ModSrc;
    // 掛ける区間: ドロップと、曲の後半に始まるビルド (拍)。後半はアウトロの終わりまでで数える (後ろの終わりの小節を除く)
    let bars = s.bars - crate::compose::internals::ending::TAIL;
    let spans: Vec<(f64, f64)> = s
        .sections
        .iter()
        .filter(|x| {
            x.kind == SectionKind::Drop || (x.kind == SectionKind::Build && (x.at - 1) * 2 >= bars)
        })
        .map(|x| ((x.at - 1) as f64 * 4.0, (x.at - 1 + x.bars) as f64 * 4.0))
        .collect();
    let inside = |b: f64| spans.iter().any(|&(a, e)| (a..=e).contains(&b));
    let mut u = StepUse {
        parts: vec![],
        outside: vec![],
        bad: vec![],
    };
    for t in &s.tracks {
        // レーンの点 (拍, 値)。最初の点より前は既定値 (深さ 0・mix 0)
        let lane = |param: &str| {
            let mut pts = vec![];
            for c in t.clips.iter().filter(|c| c.param.as_deref() == Some(param)) {
                let clip = &s.clips[&c.clip];
                let at = (c.at.bar - 1) as f64 * 4.0 + c.at.beat - 1.0;
                for k in 0..c.loops {
                    for &(x, v) in &clip.env.as_ref().unwrap().0 {
                        pts.push((at + k as f64 * clip.body_len() + x, v));
                    }
                }
            }
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            pts
        };
        let check = |param: String, u: &mut StepUse| {
            let pts = lane(&param);
            // 隣り合う点の間を 1/16 拍ごとに見る (直線で結ぶ)
            for w in pts.windows(2) {
                let ((x0, v0), (x1, v1)) = (w[0], w[1]);
                let n = ((x1 - x0) * 16.0).ceil().max(1.0) as usize;
                for i in 0..=n {
                    let x = x0 + (x1 - x0) * i as f64 / n as f64;
                    let v = if x1 > x0 {
                        v0 + (v1 - v0) * ((x - x0) / (x1 - x0)) as f32
                    } else {
                        v1
                    };
                    if v.abs() > 1e-6 && !inside(x) {
                        u.outside
                            .push(format!("{} {param} 拍 {x:.2} = {v}", t.name));
                        return;
                    }
                }
            }
            if pts
                .last()
                .is_some_and(|p| p.1 != 0.0 && p.0 < s.bars as f64 * 4.0)
            {
                u.outside
                    .push(format!("{} {param} が 0 に戻らない", t.name));
            }
        };
        let Instrument::Synth(p) = &t.inst else {
            continue;
        };
        if t.clips.iter().any(|c| c.clip.starts_with("step_depth_")) {
            for (i, m) in p
                .mods
                .iter()
                .enumerate()
                .filter(|(_, m)| m.src == ModSrc::Step)
            {
                u.parts.push(format!("{}:{:?}", t.name, m.dst));
                if m.depth != 0.0 {
                    u.bad
                        .push(format!("{} mods.{i} の既定の深さ {}", t.name, m.depth));
                }
                check(format!("mods.{i}.depth"), &mut u);
            }
            let st = &p.step;
            if st.values.len() > 16
                || st.values.iter().any(|v| !(-1.0..=1.0).contains(v))
                || !(1..=16).contains(&st.len)
                || ![0.25, 0.5].contains(&st.rate)
                || !(0.0..=1.0).contains(&st.glide)
                || p.mods.len() > 16
            {
                u.bad
                    .push(format!("{}: step {st:?} mods {}", t.name, p.mods.len()));
            }
        }
        if t.clips.iter().any(|c| c.clip.starts_with("step_drive_")) {
            u.parts.push(format!("{}:Drive", t.name));
            check("fx.drive.mix".into(), &mut u);
        }
    }
    u
}

/// ステップ型 LFO (sound/step.rs、docs/preset_plan.md 5.6): 使い方を持つジャンル (peaktime・psytrance・uplifting・proghouse・
/// deephouse・nudisco) だけが使い、40 曲のうち使う曲は 3〜5 割。掛けるのはドロップと後半のビルドだけ (区間の外では深さ・drive の
/// mix が 0)。段の値・rate は音源の制約の内、既定の深さは 0
#[test]
fn step_lfo_usage() {
    let six = [
        Genre::PeakTime,
        Genre::Psytrance,
        Genre::Uplifting,
        Genre::ProgHouse,
        Genre::DeepHouse,
        Genre::NuDisco,
    ];
    let jobs: Vec<(Genre, u64)> = heavy_genres()
        .iter()
        .flat_map(|&g| (1..=if six.contains(&g) { 40 } else { 8 }).map(move |seed| (g, seed)))
        .collect();
    let res: Vec<(Genre, u64, StepUse)> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    (g, seed, step_use(&s))
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for (g, seed, u) in &res {
        let share = g.def().sound.step.share;
        if share == 0.0 && !u.parts.is_empty() {
            bad.push(format!(
                "{g:?} {seed}: 使わないジャンルが使った {:?}",
                u.parts
            ));
        }
        bad.extend(
            u.outside
                .iter()
                .chain(&u.bad)
                .map(|x| format!("{g:?} {seed}: {x}")),
        );
    }
    for g in six {
        if skip_genre(g) {
            continue;
        }
        assert!(g.def().sound.step.share > 0.0, "{g:?}");
        let n = res
            .iter()
            .filter(|(x, _, u)| *x == g && !u.parts.is_empty())
            .count();
        // 4 割 (seed × 黄金比の刻みで決めるので、続きの 40 曲で 16 曲前後。実測は 6 ジャンルとも 16)
        if !(12..=20).contains(&n) {
            bad.push(format!("{g:?}: 使った曲 {n} / 40"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 曲の中の区間で、トラックの 5 kHz より上でノイズが占める割合 (%)。`groups` = (トラック, `sec_label` の区間)。実際のフレーズ
/// (8 分・16 分の連打の頭のノイズを含む) で測る。ノイズを外した曲 (`no_noise`) と比べる
pub(super) fn noise_in_secs(s: &Score, groups: &[(Vec<&str>, &str)]) -> Vec<f64> {
    let hi = |x: &Score| -> Vec<f64> {
        let st = stems(x, None);
        groups
            .iter()
            .map(|(names, label)| {
                let ts: Vec<usize> = names
                    .iter()
                    .filter_map(|n| st.names.iter().position(|x| x == n))
                    .collect();
                let mut e = 0f64;
                for sec in x.sections.iter().filter(|x| sec_label(&x.name) == *label) {
                    let fr = |bar: u32| st.meta.bars[bar as usize - 1] as usize / BAL_FRAME;
                    let (a, b) = (fr(sec.at), fr(sec.at + sec.bars).min(st.pre.len()));
                    for &t in &ts {
                        e += st.e[t][a..b]
                            .iter()
                            .map(|x| (x[4] - x[3]) as f64)
                            .sum::<f64>();
                    }
                }
                e
            })
            .collect()
    };
    let (a, b) = (hi(s), hi(&no_noise(s)));
    a.iter()
        .zip(&b)
        .map(|(a, b)| 100.0 * (1.0 - b / a).max(0.0))
        .collect()
}

/// リリースカットピアノ (sound/cut.rs) を使うジャンルと、元のリリース (秒)
const CUT_GENRES: [(Genre, f32); 3] = [
    (Genre::PianoHouse, 0.2),
    (Genre::AcidHouse, 0.12),
    (Genre::FutureHouse, 0.3),
];

/// 切ったトラック (ピアノの音色で OTT が差さっている)
fn cut_tracks(s: &Score) -> Vec<&Track> {
    use crate::compose::internals::sound::cut::PIANOS;
    s.tracks
        .iter()
        .filter(|t| ["chords", "stab_loop", "keys"].contains(&t.name.as_str()))
        .filter(|t| t.fx.iter().any(|f| f.name() == "ott"))
        .filter(|t| {
            matches!(&t.inst, Instrument::Synth(x) if PIANOS.iter().any(|p| Some(p.0) == x.preset))
        })
        .collect()
}

/// リリースカットピアノ: 使う曲は 3 割前後、残響・ディレイ (送りも) が無い、リリースの値、後ろの隙間
#[test]
fn release_cut_piano() {
    use crate::compose::internals::sound::cut::RELEASE;
    let mut bad = vec![];
    for (g, _) in CUT_GENRES {
        if skip_genre(g) {
            continue;
        }
        let (mut songs, mut notes, mut gaps) = (0, 0, 0);
        for seed in 1..=80 {
            let s = generate(g, seed, &Options::default());
            let cuts = cut_tracks(&s);
            songs += !cuts.is_empty() as usize;
            for t in cuts {
                let id = format!("{g:?} {seed} {}", t.name);
                let wet = |n: &str| n.contains("reverb") || n.contains("delay");
                if t.fx.iter().any(|f| wet(f.name()))
                    || t.clips.iter().any(|c| c.param.as_deref().is_some_and(wet))
                    || s.buses
                        .iter()
                        .any(|b| b.sends.iter().any(|x| x.track == t.name))
                {
                    bad.push(format!("{id}: 残響・ディレイが残っている"));
                }
                if !matches!(&t.inst, Instrument::Synth(x) if x.release == RELEASE) {
                    bad.push(format!("{id}: リリースが違う"));
                }
                crate::render::Renderer::new(&s).unwrap_or_else(|e| panic!("{id}: {e}"));
                // 音が終わってから次の音の頭まで (同時に鳴る和音は 1 つに数える)
                let mut ev = stats::expand(&s, &t.name);
                ev.sort_by(|a, b| a.beat.total_cmp(&b.beat));
                for w in ev.windows(2).filter(|w| w[1].beat - w[0].beat > 1e-6) {
                    notes += 1;
                    let gap = (w[1].beat - w[0].beat - w[0].dur) * 60.0 / s.tempo[0].bpm;
                    gaps += (gap >= 0.06) as usize;
                }
            }
        }
        let open = gaps as f64 / notes.max(1) as f64;
        println!("{g:?}: {songs} / 80 曲、60 ms 以上空く音 {open:.2} ({notes} 音)");
        if !(14..=34).contains(&songs) || open < 0.5 {
            bad.push(format!("{g:?}: {songs} / 80 曲、隙間 {open:.2}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// リリースカットピアノの音: 音が終わって 30 ms で −40 dB 以下、切れ際の 2 kHz より上の跳ねが元のリリースの +10 dB 以内、
/// 大きさは元の音色 (残響なし) の ±1.5 dB
#[test]
fn release_cut_piano_sound() {
    const SR: f64 = 48000.0;
    // 8 分の単音と 8 分の休符 (145 BPM) を 12 音
    let scale = "1:8 . 2 . 3 . 4 . | 5 . 6 . 7 . 1' . | 2' . 3' . 4' . 5' .";
    let stab = "[1 3 5]:8 . . [1 3 5] . . [1 3 5] . | [1 3 5] . . [1 3 5] . . [1 3 5] .";
    let step = 60.0 / 145.0 * SR;
    let mut bad = vec![];
    for (g, release) in CUT_GENRES {
        if skip_genre(g) {
            continue;
        }
        let mut seen = BTreeSet::new();
        for seed in 1..=80 {
            let s = generate(g, seed, &Options::default());
            for t in cut_tracks(&s) {
                let Instrument::Synth(x) = &t.inst else {
                    unreachable!()
                };
                // 音色ごとに 2 曲
                let key = (t.name.clone(), x.preset.map(|p| format!("{p:?}")));
                let n = (0..2).find(|&n| !seen.contains(&(key.clone(), n)));
                let Some(n) = n else { continue };
                seen.insert((key.clone(), n));
                let gain = crate::compose::internals::sound::cut::PIANOS
                    .iter()
                    .find(|p| Some(p.0) == x.preset)
                    .unwrap()
                    .1;
                let mut old = s.clone();
                let o = old.tracks.iter_mut().find(|o| o.name == t.name).unwrap();
                o.fx.retain(|f| f.name() != "ott");
                o.volume /= gain;
                if let Instrument::Synth(x) = &mut o.inst {
                    x.release = release;
                    // 切った曲だけのユニゾン (広がり) と、その音量の埋め合わせ
                    if g == Genre::FutureHouse {
                        o.volume /= 1.5;
                        x.unison = 1;
                    }
                }
                let solo =
                    |s: &Score, text: &str, follow| solo_pcm(s, &t.name, text, follow, 0).unwrap();
                let mono = |s: &Score| -> Vec<f32> {
                    let p = solo(s, scale, Follow::None);
                    p.as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| (c[0] + c[1]) / 2.0)
                        .collect()
                };
                // 2 kHz より上 (1 次の高域通過を 4 段)
                let high = |x: &[f32]| {
                    let k = (-2.0 * std::f64::consts::PI * 2000.0 / SR).exp() as f32;
                    let mut y = x.to_vec();
                    for _ in 0..4 {
                        let (mut px, mut py) = (0.0, 0.0);
                        for v in &mut y {
                            py = k * (py + *v - px);
                            px = std::mem::replace(v, py);
                        }
                    }
                    y
                };
                let ms = |t: f64| (t * SR / 1000.0) as usize;
                // (30 ms 後の大きさ, 2 kHz より上の切れ際の跳ね) の 12 音の最悪値。どちらも終わる直前の 20 ms との差
                let edge = |x: &[f32]| {
                    let h = high(x);
                    (0..12).fold((f64::MIN, f64::MIN), |w, i| {
                        let off = ((i as f64 + 0.5) * step) as usize;
                        let tail = rms_db(&x[off + ms(30.0)..off + ms(35.0)])
                            - rms_db(&x[off - ms(20.0)..off]);
                        let before = rms_db(&h[off - ms(20.0)..off]);
                        let pop = (0..15)
                            .map(|k| rms_db(&h[off + ms(k as f64)..off + ms(k as f64 + 2.0)]))
                            .fold(f64::MIN, f64::max);
                        (w.0.max(tail), w.1.max(pop - before))
                    })
                };
                let (new, was) = (edge(&mono(&s)), edge(&mono(&old)));
                let rms = |s: &Score| rms_db(&solo(s, stab, Follow::ChordNear));
                let level = rms(&s) - rms(&old);
                let line = format!(
                    "{g:?} {seed} {key:?}: 30 ms 後 {:.1} dB (元 {:.1})、跳ね {:.1} dB (元 {:.1})、大きさ {level:+.2} dB",
                    new.0, was.0, new.1, was.1
                );
                println!("{line}");
                if new.0 > -40.0 || new.1 > was.1 + 10.0 || level.abs() > 1.5 {
                    bad.push(line);
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
