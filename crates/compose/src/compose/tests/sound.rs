//! 音作り (チェーン・プリセット・楽器系の音源・変わり目の FX・ジャンル固有の音色) の回帰テスト

use super::common::*;
use crate::compose::sound::REV_SWELL;
use crate::compose::*;
use crate::synth::DRUM_VARS;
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
            // テクノのランブルのリバーブ (100% wet でキックを伸ばす音作り。空間ではない) と、変わり目に 1 回鳴るだけの
            // ウインドチャイムのリバーブは数えない
            let reverbs = s
                .tracks
                .iter()
                .filter(|t| t.name != "rumble" && !t.name.starts_with("chime_"))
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
                // ユーロビートはリフ (`riff`) とサビの主旋律 (lead) を分けた分 1 本多い (同時には鳴らない)
                let max = if g == Genre::Eurobeat { 8 } else { 7 };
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
        // 候補が 1 つだった役割の追加 (同じトラックのもう一方の候補と比べる)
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
            "disco", "psy", "hard",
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
pub(super) const NEW_PRESETS: [(&str, i32, &str); 15] = [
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
/// もう一方の候補と ±1.5 dB 以内 (曲の中で音色が替わっても音量が揃う)
#[test]
fn new_presets_level_matched() {
    use crate::compose::genre::{deephouse, dubstep, nudisco, synthwave, techno};
    let gain = |p: &str| match p {
        "synth_poly_stab" => synthwave::POLY_STAB_GAIN,
        "disco_synth_stab" => nudisco::SYNTH_STAB_GAIN,
        "techno_perc_stab" => techno::PERC_STAB_GAIN,
        "deep_chord_stab" => deephouse::CHORD_STAB_GAIN,
        "dub_air_pad" => dubstep::AIR_PAD_GAIN,
        "synth_saw_bass" => synthwave::SAW_BASS_GAIN,
        "synth_poly_pad" => synthwave::POLY_PAD_GAIN,
        "synth_square_lead" => synthwave::SQUARE_LEAD_GAIN,
        "deep_string_pad" => deephouse::STRING_PAD_GAIN,
        "techno_pulse_drone" => techno::PULSE_DRONE_GAIN,
        "techno_fm_pluck" => techno::FM_PLUCK_GAIN,
        "dub_bell_keys" => dubstep::BELL_KEYS_GAIN,
        "psy_acid" => techno::PSY_ACID_GAIN,
        "psy_bass" => crate::compose::sound::PSY_ROLL_GAIN,
        "psy_fm" => crate::compose::sound::PSY_FM_ARP_GAIN,
        _ => unreachable!(),
    };
    let mut bad = vec![];
    for (p, down, base) in NEW_PRESETS {
        let d = rms_db(&phrase(p, down)) + 20.0 * (gain(p) as f64).log10()
            - rms_db(&phrase(base, down));
        if d.abs() > 1.5 {
            bad.push(format!("{p}: {base} との差 {d:+.1} dB"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 上物の型 (`sound::uppers`) を当てたソロ (`phrase` と同じフレーズ。ベースは 2 オクターブ下)。`shape` が None なら元の音
pub(super) fn shape_phrase(
    track: &str,
    preset: crate::synth::Preset,
    shape: Option<&crate::compose::sound::uppers::Shape>,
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
    use crate::compose::sound::uppers::TABLE;
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = TABLE
            .iter()
            .flat_map(|(t, p, xs)| xs.iter().map(move |x| (*t, *p, x)))
            .map(|(t, p, x)| {
                crate::test_jobs::spawn(sc, move || {
                    let y = shape_phrase(t, p, Some(x));
                    let r = rms_db(&y) + 20.0 * (x.gain as f64).log10();
                    let z = shape_phrase(t, p, None);
                    let base = rms_db(&z);
                    let pk = |v: &[f32]| v.iter().fold(0f32, |m, v| m.max(v.abs()));
                    let (peak, bp) = (pk(&y) * x.gain, pk(&z));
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

/// エフェクトのチェーンの型 (`sound::chains`) をすべて 1 回ずつ、9 ジャンル (チップチューンは対象外) の seed 1 の曲の上物の
/// 全トラックに当てて描画: 描画側で解決でき、NaN なし・曲の RMS が元の曲 ±1 dB・peak 1.0 以下・モノラル化 -1.5 dB 以内
#[test]
fn chain_types_sane() {
    use crate::compose::sound::chains::{KINDS, force};
    let jobs: Vec<(Genre, Option<usize>)> = GENRES
        .into_iter()
        .filter(|&g| g != Genre::Chiptune)
        .flat_map(|g| {
            std::iter::once(None)
                .chain((0..KINDS).map(Some))
                .map(move |k| (g, k))
        })
        .collect();
    let rows: Vec<(Genre, Option<usize>, f64, f32, f64, bool)> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, k)| {
                crate::test_jobs::spawn(sc, move || {
                    let mut s = generate(g, 1, &Options::default());
                    if let Some(k) = k {
                        force(&mut s.tracks, k);
                    }
                    let pcm = crate::render(&s).unwrap().pcm;
                    let m = measure(&pcm);
                    let peak = pcm.iter().fold(0f32, |a, x| a.max(x.abs()));
                    (
                        g,
                        k,
                        m.rms_db,
                        peak,
                        m.mono_db,
                        pcm.iter().all(|x| x.is_finite()),
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for &(g, k, rms, peak, mono, finite) in &rows {
        let base = rows.iter().find(|r| r.0 == g && r.1.is_none()).unwrap().2;
        println!("{g:?} 型 {k:?}: RMS {rms:.2} (元 {base:.2}) peak {peak:.3} モノラル化 {mono:.2}");
        if !finite || (rms - base).abs() > 1.0 || peak > 1.0 || mono < -1.5 {
            bad.push(format!(
                "{g:?} 型 {k:?}: RMS {rms:.2} (元 {base:.2}) peak {peak:.3} モノラル化 {mono:.2}"
            ));
        }
    }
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
            "title: t\ngenre: trance\nbars: {}\ntempo: [{{at: 1, bpm: 145}}]\nkey: [{{at: 1, root: A3, scale: minor}}]\nclips:\n  c: {clip}\ntracks:\n  - name: p\n    inst: {inst}\n    clips: [{{clip: c, at: {at}}}]\n",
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
    for g in GENRES.into_iter().filter(|&g| g != Genre::Chiptune) {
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

/// テクノらしい音 (docs/sound_design.md「テクノ」): キックは頭 100 Hz 以上から 120 ms で主音に合わせた 35〜75 Hz、
/// -20 dB まで 120〜450 ms。ランブルは 120 Hz 以下が主 (-3 dB 以上) で長く (-20 dB まで 300 ms 以上) 尾を引き、
/// 左右が同じ (モノラル)。ハットは暗め (重心 9 kHz 以下)。スタブは中域 (重心 400〜4000 Hz)
#[test]
fn techno_sound() {
    let mut bad = vec![];
    let seed = (1..=20)
        .find(|&x| {
            generate(Genre::Techno, x, &Options::default())
                .tracks
                .iter()
                .any(|t| t.name == "rumble")
        })
        .unwrap();
    let s = generate(Genre::Techno, seed, &Options::default());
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

/// トランスゲート (16 分の刻み) の深さ: `pattern` の 16 分のマス (x / .) ごとの RMS から、鳴るマスと休むマスの平均の差 (dB)
fn gate_depth(pcm: &[f32], pattern: &str) -> f64 {
    let step = (60.0 / 145.0 / 4.0 * 48000.0) as usize * 2;
    let (mut on, mut off) = (vec![], vec![]);
    for (i, c) in pattern.chars().filter(|c| !c.is_whitespace()).enumerate() {
        let Some(x) = pcm.get(i * step..(i + 1) * step) else {
            break;
        };
        if c == 'x' {
            on.push(rms_db(x))
        } else {
            off.push(rms_db(x))
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    mean(&on) - mean(&off)
}

/// トランスらしい音 (docs/sound_design.md「トランス」): コードはゲート (16 分) で刻んだ supersaw が主 (6 割以上) で、
/// 刻みの深さ (鳴るマスと休むマスの差) が 15 dB 以上。キックは頭 150 Hz 以上から 120 ms で 40〜56 Hz、-20 dB まで
/// 280〜500 ms (長めのテール)。リードは 7 本以上のユニゾンで、大きいホール (0.78 以上) と付点 8 分のディレイが半分以上
#[test]
fn trance_sound() {
    use crate::fx::FxSpec;
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let (mut saw, mut dot8) = (0, 0);
    let gate = "x.xx.xx.x.xx.x.x";
    for &seed in &seeds {
        let s = generate(Genre::Trance, seed, &Options::default());
        saw += (synth_name(&s, "chords").as_deref() == Some("TranceGate")) as usize;
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        if let crate::score::Instrument::Synth(p) = &lead.inst
            && p.unison < 7
        {
            bad.push(format!("{seed} リードのユニゾン {}", p.unison));
        }
        for f in &lead.fx {
            match f {
                FxSpec::Reverb(r) if r.size < 0.78 => {
                    bad.push(format!("{seed} リバーブ {}", r.size))
                }
                FxSpec::Delay(d) if d.time == 0.75 => dot8 += 1,
                _ => {}
            }
        }
        let text: String = gate
            .chars()
            .enumerate()
            .map(|(i, c)| {
                let x = if c == 'x' { "[1 3 5]" } else { "." };
                if i == 0 {
                    format!("{x}:16")
                } else {
                    format!(" {x}")
                }
            })
            .collect();
        let d = gate_depth(
            &solo_pcm(&s, "chords", &text, Follow::Chord, 0).unwrap(),
            gate,
        );
        println!(
            "{seed} {:?} ゲートの深さ {d:.1} dB",
            synth_name(&s, "chords")
        );
        if d < 15.0 {
            bad.push(format!("{seed} ゲートの深さ {d:.1} dB"));
        }
        if seed != seeds[0] {
            continue;
        }
        let k = hit_feats(&solo_pcm(&s, "kick", "x:1 | .:1", Follow::None, 0).unwrap());
        println!("kick {k:?}\ngate {d:.1} dB");
        if k.f0[0] < 150.0
            || !(40.0..=56.0).contains(&k.f0[3])
            || !(280.0..=500.0).contains(&k.t20_ms)
        {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
    }
    println!(
        "supersaw のゲート {saw} / {}、付点 8 分のディレイ {dot8}",
        seeds.len()
    );
    if saw * 10 < seeds.len() * 6 || dot8 * 2 < seeds.len() {
        bad.push(format!("ゲート {saw}、付点 8 分 {dot8}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// EDM (big room) らしい音 (docs/sound_design.md「EDM」): キックは頭 200 Hz 以上から 120 ms で終点に落ち
/// (曲の主音に合わせて ±6 半音。36〜65 Hz)、−20 dB まで 450 ms 以上の長いテール (主音に合わせた音程が聞こえる)。ドロップのリードは big room のリード
/// (頭のピッチのダイブ) が 6 割以上、ブレイクの鍵盤はピアノが半分以上
#[test]
fn edm_sound() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let (mut big, mut piano) = (0, 0);
    for &seed in &seeds {
        let s = generate(Genre::Edm, seed, &Options::default());
        big += (synth_name(&s, "lead").as_deref() == Some("BigroomLead")) as usize;
        piano += (synth_name(&s, "keys").as_deref() == Some("GrandPiano")) as usize;
        if seed != seeds[0] {
            continue;
        }
        let k = hit_feats(&solo_pcm(&s, "kick", "x:1 | .:1", Follow::None, 0).unwrap());
        println!("kick {k:?}");
        if k.f0[0] < 200.0 || !(36.0..=65.0).contains(&k.f0[3]) || k.t20_ms < 450.0 {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
    }
    println!("big room のリード {big} / {}、ピアノ {piano}", seeds.len());
    if big * 10 < seeds.len() * 6 || piano * 2 < seeds.len() {
        bad.push(format!("リード {big}、ピアノ {piano}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// チップチューンの制約 (docs/sound_design.md「チップチューン」): 音程のあるパートは 2A03 のチャンネル (パルス 2 本 + 三角波、
/// ユニゾン無し)、リバーブ・サイドチェインは使わない、リードのエコーはこもらせない、キックは DPCM 風 (7 bit 前後・サンプルホールド)
#[test]
fn chiptune_sound() {
    use crate::fx::FxSpec;
    use crate::synth::Wave;
    let mut bad = vec![];
    for seed in SEEDS.iter().copied().chain(100..105) {
        let s = generate(Genre::Chiptune, seed, &Options::default());
        for t in &s.tracks {
            for f in &t.fx {
                let side = f.source().is_some_and(|x| !x.is_empty());
                if matches!(f, FxSpec::Reverb(_)) || side {
                    bad.push(format!("{seed} {}: {f:?}", t.name));
                }
                if let FxSpec::Delay(d) = f
                    && (d.damp > 0.0 || d.pingpong)
                {
                    bad.push(format!("{seed} {}: エコー {d:?}", t.name));
                }
            }
            if let crate::score::Instrument::Synth(p) = &t.inst {
                let wave = if t.name == "tri" {
                    Wave::Tri4
                } else {
                    Wave::Pulse
                };
                if p.osc != wave || p.unison > 1 || p.osc2_level > 0.0 {
                    bad.push(format!("{seed} {}: {:?} × {}", t.name, p.osc, p.unison));
                }
            }
        }
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        if !kick
            .fx
            .iter()
            .any(|f| matches!(f, FxSpec::Crush(c) if c.downsample >= 2.0 && c.bits <= 8.0))
        {
            bad.push(format!("{seed} キックが DPCM 風でない"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// オーケストラヒット (docs/sound_design.md「オーケストラヒット」): 1 発 (曲の orch トラック、チェーン込み) は低弦・ティンパニの
/// 重さがあり (<120 Hz が全体の −20 dB 以上。旧 euro_orch_hit は −21〜−31)、4 kHz より上は −13 dB 以下 (旧 −11〜−14、
/// ベル系の高音の指摘)、立ち上がり 10 ms 以内 (帯域制限の前は 3 ms。下の注)・−20 dB まで 200 ms 以内。使いどころ (25 曲): ドロップ頭のほかにキメの 3+3+2・
/// サビの途中のフレーズ頭・リフの 4 拍目の合いの手がどれも出て、1 曲 20 発以内 (やりすぎない。25 曲の平均 10 発。展開の直前の
/// 合いの手の連打は数えない)
#[test]
fn orch_hit_sound() {
    let mut bad = vec![];
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for seed in SEEDS.iter().copied().chain(100..120) {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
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
            // 展開の直前の合いの手 (1 曲 4 か所以下) は orch_fill_places で数える
            if !p.clip.starts_with("fx_orch_fill") {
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
            if h.bands[0] < -20.0
                || hf.ratio_db(4000.0) > -13.0
                || h.attack_ms > 10.0
                || h.t20_ms > 200.0
            {
                bad.push(format!(
                    "seed {seed}: <120 {:.1} dB / >4k {:.1} dB / 立ち上がり {} ms / -20 dB {} ms",
                    h.bands[0],
                    hf.ratio_db(4000.0),
                    h.attack_ms,
                    h.t20_ms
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
/// EDM・トランス・ニューディスコの 20 曲で、合いの手は変わり目 (セクションの頭か、サビ・リフの途中の 8 小節フレーズの頭) の
/// 直前の 1 小節に収まり、1 曲 4 か所以下、次の小節の頭に 1 発があり、ロール・ギャップ・チャイム・キメ・既存のオケヒと
/// 同じ小節に無い (吸い込み系の FX・スネアのフィルと同じ小節の数は表に出す)。出る曲の割合はユーロビート 6 割・他 3 割以上。対象外のジャンルには
/// orch トラックが無い。`--nocapture` で表 (割合・か所数・形・変わり目・同じ小節の効果) を出す
#[test]
fn orch_fill_places() {
    let mut bad = vec![];
    for g in GENRES {
        let target = matches!(
            g,
            Genre::Eurobeat
                | Genre::Edm
                | Genre::Trance
                | Genre::NuDisco
                | Genre::Psytrance
                | Genre::Hardstyle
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

/// ユーロビートの伴奏 (リード以外。docs/sound_design.md「ユーロビート (リード以外)」): キックは硬く短い (頭 200 Hz 以上、
/// −20 dB まで 320 ms 以内)、オープンハットは 16 分 1 つで切れる (150 ms 以内)、ベースは FM が半分以上で 8 分を短く切る
/// (1 発が −20 dB まで 700 ms 以内)、ブラスのヒットは立ち上がり 10.5 ms 以内 (揺れ物込み。平均は 6.6 ms)
#[test]
fn eurobeat_backing_sound() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let mut fm = 0;
    for &seed in &seeds {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        let is_fm = synth_name(&s, "bass").as_deref() == Some("FmBass");
        fm += is_fm as usize;
        let pcm = |t: &str, text: &str, f: Follow, o: i32| solo_pcm(&s, t, text, f, o).unwrap();
        if is_fm {
            let b = hit_feats(&pcm("bass", "1:8 .:8 .:4 .:2 | .:1", Follow::Root, -2));
            if b.t20_ms > 700.0 {
                bad.push(format!("{seed} FM ベースの -20 dB {} ms", b.t20_ms));
            }
        }
        let br = hit_feats(&pcm("chords", "[1 3 5]:4 .:4 .:2 | .:1", Follow::Chord, 0));
        if br.attack_ms > 10.5 {
            bad.push(format!("{seed} ブラスの立ち上がり {} ms", br.attack_ms));
        }
        if seed != seeds[0] {
            continue;
        }
        let one = |t: &str| hit_feats(&pcm(t, "x:1 | .:1", Follow::None, 0));
        let (k, o) = (one("kick"), one("ohat"));
        println!("kick {k:?}\nohat {o:?}\nbrass {br:?}");
        if k.f0[0] < 200.0 || k.t20_ms > 320.0 {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
        if o.t20_ms > 150.0 {
            bad.push(format!("オープンハット {} ms", o.t20_ms));
        }
    }
    println!("FM ベース {fm} / {}", seeds.len());
    if fm * 2 < seeds.len() {
        bad.push(format!("FM ベース {fm}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// テクノの形 (20 曲、docs/genres.md「テクノ」): 124〜132 BPM、短調系 (3 度が短い) が 8 割以上、転調しない、
/// セットアップ 8 小節と 8 小節単位のセクション、ベース・スタブ・アルペジオはスケール内の音だけ、
/// ランブルはヴァース・ビルド・ドロップだけ (前後の曲と重ねるセットアップ・イントロ・アウトロには無い)、
/// 最後のドロップにスタブとアルペジオが揃う
#[test]
fn techno_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let mut minor = 0;
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::Techno, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(124.0..=132.0).contains(&bpm) {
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

/// テクノの曲全体の音量 (docs/sound_design.md「テクノ」): ランブルのある曲と無い曲を混ぜた 8 曲 (`SEEDS` と、
/// 以前に外れた 14・40、ランブルの無い静かな 22) を描画し、RMS が -17〜-14 dBFS (`render_all` と同じ基準)、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)。ランブルの大きさは曲ごとに試し描画で揃えている
/// (`techno::level_rumble`) ので、ランブルの有無で平均が 1 dB 以上違わない
#[test]
fn techno_loudness() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([14, 22, 40]).collect();
    let res: Vec<(u64, bool, f64, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(Genre::Techno, seed, &Options::default());
                    let rumble = s.tracks.iter().any(|t| t.name == "rumble");
                    let pcm = crate::render(&s).unwrap().pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    (seed, rumble, rms_db(&pcm), 20.0 * (peak as f64).log10())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for &(seed, rumble, rms, peak) in &res {
        println!("seed {seed}: ランブル {rumble} / RMS {rms:.1} / peak {peak:.1} dBFS");
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 {
            bad.push(format!("seed {seed}: RMS {rms:.1} / peak {peak:.1}"));
        }
    }
    let mean = |on: bool| {
        let v: Vec<f64> = res.iter().filter(|x| x.1 == on).map(|x| x.2).collect();
        assert!(!v.is_empty(), "ランブル {on} の曲が無い");
        v.iter().sum::<f64>() / v.len() as f64
    };
    let d = mean(true) - mean(false);
    println!("ランブルの有無による平均の差 {d:+.2} dB");
    if d.abs() > 1.0 {
        bad.push(format!("ランブルの有無で {d:+.2} dB"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ディープハウスらしい音 (docs/sound_design.md「ディープハウス」): ハット・シェイカー・ベース・パーカッション・スタブは 16 分の
/// スウィング 58〜62 % (house の 54〜58 % より強い)、キック・クラップはストレート。キックは柔らかく丸い (頭 80 Hz 以上から
/// 120 ms で 40〜58 Hz、−20 dB まで 200〜500 ms、クリックが house より弱い = 2k〜8 kHz の割合が house より低い)、
/// ハットは暗め (重心 10.5 kHz 以下)。スタブは中域 (重心 300〜3000 Hz)、サブ寄りのベースは 120 Hz 以下が主。
/// パッド・リードのリバーブは短め (size 0.75 以下)
#[test]
fn deephouse_sound() {
    use crate::fx::FxSpec;
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let mut swung_bass = 0;
    for &seed in &seeds {
        let s = generate(Genre::DeepHouse, seed, &Options::default());
        for t in ["hat", "shaker", "bass", "perc", "chords"] {
            let Some(sw) = swing_of(&s, t) else {
                if matches!(t, "hat" | "shaker") {
                    bad.push(format!("{seed} {t}: 16 分の裏が無い"));
                }
                continue;
            };
            swung_bass += (t == "bass") as usize;
            if !(58.0..=62.0).contains(&sw) {
                bad.push(format!("{seed} {t}: スウィング {sw:.1}%"));
            }
        }
        for t in ["kick", "clap"] {
            if swing_of(&s, t).is_some_and(|x| (x - 50.0).abs() > 0.1) {
                bad.push(format!("{seed} {t}: ストレートでない"));
            }
        }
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
    }
    println!("ベースにスウィング {swung_bass} / {}", seeds.len());
    if swung_bass * 2 < seeds.len() {
        bad.push(format!("ベースにスウィング {swung_bass}"));
    }
    let s = generate(Genre::DeepHouse, seeds[0], &Options::default());
    let house = generate(Genre::House, seeds[0], &Options::default());
    let one =
        |s: &Score, t: &str| hit_feats(&solo_pcm(s, t, "x:1 | .:1", Follow::None, 0).unwrap());
    let (k, hk, h) = (one(&s, "kick"), one(&house, "kick"), one(&s, "hat"));
    let st = hit_feats(
        &solo_pcm(
            &s,
            "chords",
            "[1 3 5 7 9]:8 .:8 .:4 .:2 | .:1",
            Follow::Chord,
            0,
        )
        .unwrap(),
    );
    let sub = generate(
        Genre::DeepHouse,
        (1..40)
            .find(|&x| {
                plan_for(Genre::DeepHouse.def(), x, &Options::default())
                    .kit
                    .bass
                    != "bass_tech"
            })
            .unwrap(),
        &Options::default(),
    );
    let b = hit_feats(&solo_pcm(&sub, "bass", "1:4 .:4 .:2 | .:1", Follow::Root, -2).unwrap());
    println!("kick {k:?}\nhouse kick {hk:?}\nhat {h:?}\nstab {st:?}\nbass {b:?}");
    if k.f0[0] < 80.0
        || !(40.0..=58.0).contains(&k.f0[3])
        || !(200.0..=500.0).contains(&k.t20_ms)
        || k.bands[3] >= hk.bands[3]
    {
        bad.push(format!(
            "キック {:?} / {} ms / {:?}",
            k.f0, k.t20_ms, k.bands
        ));
    }
    if h.centroid > 10_500.0 {
        bad.push(format!("ハットの重心 {:.0} Hz", h.centroid));
    }
    if !(300.0..=3000.0).contains(&st.centroid) {
        bad.push(format!("スタブの重心 {:.0} Hz", st.centroid));
    }
    if b.bands[0] < -3.0 {
        bad.push(format!("サブ寄りのベース {:?}", b.bands));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// コードのトラック (1 小節の clip を前提) の和音のトークンを、鳴る小節のコードで読んだ MIDI の組にする (小節, 音)。
/// 転調しない曲用 (キーは曲頭のもの)
fn stab_chords(s: &Score) -> Vec<(u32, Vec<i32>)> {
    use crate::score::{Token, Transform, degree_to_midi};
    let (root, scale) = (s.key[0].root.midi, s.key[0].scale);
    let chord_at = |bar: u32, beat: f64| {
        let cp = s.chords.iter().rfind(|c| c.at <= bar)?;
        let cs = cp.prog.0.get((bar - cp.at) as usize)?;
        Some(cs[((beat / 4.0 * cs.len() as f64) as usize).min(cs.len() - 1)].resolve(scale))
    };
    let mut out = vec![];
    let Some(t) = s.tracks.iter().find(|t| t.name == "chords") else {
        return out;
    };
    for p in t.clips.iter().filter(|p| p.param.is_none()) {
        let Some(seq) = &s.clips[&p.clip].notes else {
            continue;
        };
        let tf = Transform {
            transpose: p.transpose,
            octave: p.octave,
            follow: p.follow,
        };
        for k in 0..p.loops {
            let bar = p.at.bar + k;
            let mut pos = 0.0;
            for tok in &seq.0 {
                match tok {
                    Token::Note { pitches, dur, .. } => {
                        if pitches.len() > 1
                            && let Some(c) = chord_at(bar, pos)
                        {
                            let v = pitches
                                .iter()
                                .map(|&x| degree_to_midi(x, root, scale, Some(&c), tf))
                                .collect();
                            out.push((bar, v));
                        }
                        pos += dur;
                    }
                    Token::Rest { dur } => pos += dur,
                    Token::Bar => {}
                }
            }
        }
    }
    out
}

/// ディープハウスの形 (20 曲、docs/genres.md「ディープハウス」): 118〜125 BPM、短調系 (3 度が短い) が 6 割以上、
/// 転調しない、セットアップ 8 小節と 8 小節単位のセクション、ブレイクがある。コードのスタブは 4 和音以上 (7 度・9 度) が
/// 8 割以上で、9 度は根音の半音上 (短 9 度) にならない。最後のドロップにスタブとパッドが揃う。
/// テックハウス寄り (ベースが bass_tech) の曲が 1〜5 割
#[test]
fn deephouse_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let (mut minor, mut tech, mut four, mut stabs) = (0, 0, 0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::DeepHouse, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(118.0..=125.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        minor += (s.key[0].scale.semis(2) == 3) as u64;
        tech += (plan_for(Genre::DeepHouse.def(), seed, &Options::default())
            .kit
            .bass
            == "bass_tech") as u64;
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        if !s.sections.iter().any(|x| x.kind == SectionKind::Break) {
            bad.push(format!("{seed}: ブレイクが無い"));
        }
        // スタブの和音ごとに、音の種類の数と最低音 (根音) からの短 9 度
        for (bar, v) in stab_chords(&s) {
            let lo = *v.iter().min().unwrap();
            let pcs: BTreeSet<i32> = v.iter().map(|m| m.rem_euclid(12)).collect();
            stabs += 1;
            four += (pcs.len() >= 4) as u64;
            if v.iter().any(|m| m - lo == 13) {
                bad.push(format!("{seed}: {bar} 小節目のスタブに短 9 度 {v:?}"));
                break;
            }
        }
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .unwrap();
        for t in ["chords", "pad"] {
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
    println!("短調系 {minor} / {n}、テックハウス寄り {tech}、4 和音以上のスタブ {four} / {stabs}");
    if minor * 10 < n * 6 || !(2..=10).contains(&tech) || four * 10 < stabs * 8 {
        bad.push(format!(
            "短調系 {minor}、テック {tech}、4 和音 {four} / {stabs}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ディープハウスの曲全体の音量 (docs/sound_design.md「ディープハウス」): ベースの種類 (サブ寄り / テックハウスの
/// ローリング) を混ぜた 10 曲を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)。
/// 曲ごとのばらつき (最大 − 最小) は 1.5 dB 以内、ベースの種類による平均の差は 0.5 dB 以内 (`deephouse::master_trim`)
#[test]
fn deephouse_loudness() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([4, 6, 10, 12, 17]).collect();
    let res: Vec<(u64, bool, f64, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                crate::test_jobs::spawn(sc, move || {
                    let o = Options::default();
                    let tech = plan_for(Genre::DeepHouse.def(), seed, &o).kit.bass == "bass_tech";
                    let pcm = crate::render(&generate(Genre::DeepHouse, seed, &o))
                        .unwrap()
                        .pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    (seed, tech, rms_db(&pcm), 20.0 * (peak as f64).log10())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for &(seed, tech, rms, peak) in &res {
        println!("seed {seed}: テック {tech} / RMS {rms:.1} / peak {peak:.1} dBFS");
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 {
            bad.push(format!("seed {seed}: RMS {rms:.1} / peak {peak:.1}"));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.2), a.1.max(x.2)));
    let mean = |on: bool| {
        let v: Vec<f64> = res.iter().filter(|x| x.1 == on).map(|x| x.2).collect();
        assert!(!v.is_empty(), "テック {on} の曲が無い");
        v.iter().sum::<f64>() / v.len() as f64
    };
    let d = mean(true) - mean(false);
    println!(
        "ばらつき {:.2} dB、ベースの種類による平均の差 {d:+.2} dB",
        hi - lo
    );
    if hi - lo > 1.5 || d.abs() > 0.5 {
        bad.push(format!("ばらつき {:.2} dB、差 {d:+.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 小節の中の拍位置 (0〜4) ごとの、`track` の発音の有無を、`kinds` のセクションの小節について集める (拍位置 → 回数, 小節数)
/// 展開直前のリズム変化 (キックの `acc_*`) の小節は除く
fn beat_hist(
    s: &Score,
    track: &str,
    kinds: &[crate::score::SectionKind],
) -> (BTreeMap<u32, usize>, usize) {
    beat_hist_where(s, track, |x| kinds.contains(&x.kind))
}

/// [`beat_hist`] の、セクションを条件で選ぶ版
fn beat_hist_where(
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

/// ダブステップらしい音 (docs/sound_design.md「ダブステップ」): ドロップのキックはハーフタイム (1 拍目は毎小節、2・4 拍目の
/// 頭には無い)、3 拍目のスネア (clap のトラック) は毎小節で他の拍には無い。ビルドは 4 つ打ち (全拍にキック) のまま。
/// ウォブルベースのフィルタの LFO の周期は 1/4・1/4T・1/8・1/8T・1/16・1/16T・1/32 だけで、ドロップでは 2 種類以上を
/// 切り替え、3 連を含む。周期の切り替えはどれも前後の周期で割り切れる拍位置 (LFO の位相が飛ばない)。5 曲のドロップで
/// 3 連・1/16 以下がそれぞれ時間の 3 割以上、小節の途中 (半小節・1 拍) の切り替えがある。ヴァースのウォブルは
/// 1/4・1/4T・1/8 だけで、時間で平均した周期はドロップの 1.5 倍以上 (ドロップで速くなる)。
/// ウォブル・リードの 4 kHz 以上は全体の -12 dB 以下 (中高域を刺さらせない)
#[test]
fn dubstep_sound() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    let mut share: BTreeMap<i32, f64> = BTreeMap::new();
    let mut unit: BTreeMap<&str, usize> = BTreeMap::new();
    let mut vshare: BTreeMap<i32, f64> = BTreeMap::new();
    for &seed in &SEEDS {
        let s = generate(Genre::Dubstep, seed, &Options::default());
        let (kick, n) = beat_hist(&s, "kick", &[K::Drop]);
        if kick.get(&0) != Some(&n) || kick.contains_key(&4) || kick.contains_key(&12) {
            bad.push(format!("{seed}: ドロップのキック {kick:?} / {n} 小節"));
        }
        let (snare, n) = beat_hist(&s, "clap", &[K::Drop]);
        if snare.get(&8) != Some(&n) || snare.len() != 1 {
            bad.push(format!("{seed}: ドロップのスネア {snare:?} / {n} 小節"));
        }
        let (bk, n) = beat_hist(&s, "kick", &[K::Build]);
        if n > 0
            && [0, 4, 8]
                .iter()
                .any(|b| bk.get(b).is_none_or(|&c| c + 1 < n))
        {
            bad.push(format!("{seed}: ビルドのキック {bk:?} / {n} 小節"));
        }
        // ウォブルの周期の env (ドロップは 4 小節ごとの段)。切り替えの位置は前後の周期で割り切れる (位相が飛ばない)
        let mut rates = BTreeSet::new();
        let t = s.tracks.iter().find(|t| t.name == "bass").unwrap();
        for c in t
            .clips
            .iter()
            .filter(|c| c.param.as_deref() == Some("filter.lfo_period"))
        {
            let env = &s.clips[&c.clip].env.as_ref().unwrap().0;
            let at = (c.at.bar - 1) as f64 * 4.0 + c.at.beat - 1.0;
            for w in env.windows(2) {
                let (x, y) = (w[0], w[1]);
                let whole = |q: f32| {
                    let r = (at + x.0) / q as f64;
                    (r - r.round()).abs() < 1e-3
                };
                if x.0 == y.0 && x.1 != y.1 && !(whole(x.1) && whole(y.1)) {
                    bad.push(format!(
                        "{seed}: 拍 {} で {} → {} (位相が飛ぶ)",
                        at + x.0,
                        x.1,
                        y.1
                    ));
                }
            }
            let drop = s
                .sections
                .iter()
                .any(|x| x.kind == K::Drop && (x.at..x.at + x.bars).contains(&c.at.bar));
            let verse = s.sections.iter().any(|x| {
                // (落ちサビもヴァースの種類なので名前で分ける)
                x.kind == K::Verse
                    && x.name.starts_with("verse")
                    && (x.at..x.at + x.bars).contains(&c.at.bar)
            });
            if verse {
                for w in env.windows(2).filter(|w| w[1].0 > w[0].0) {
                    let r = (w[0].1 * 1000.0).round() as i32;
                    *vshare.entry(r).or_insert(0.0) += w[1].0 - w[0].0;
                }
            }
            if drop {
                for w in env.windows(2).filter(|w| w[1].0 > w[0].0) {
                    let r = (w[0].1 * 1000.0).round() as i32;
                    rates.insert(r);
                    *share.entry(r).or_insert(0.0) += w[1].0 - w[0].0;
                }
                for w in env.windows(2).filter(|w| w[1].0 == w[0].0) {
                    let pos = (at + w[0].0) % 4.0;
                    *unit
                        .entry(if pos == 0.0 {
                            "小節"
                        } else if pos == 2.0 {
                            "半小節"
                        } else {
                            "1 拍"
                        })
                        .or_insert(0) += 1;
                }
            }
        }
        let ok = [1000, 667, 500, 333, 250, 167, 125];
        if rates.len() < 2
            || rates.iter().any(|r| !ok.contains(r))
            || !rates.iter().any(|r| [667, 333, 167].contains(r))
        {
            bad.push(format!("{seed}: ドロップのウォブルの周期 {rates:?}"));
        }
    }
    // ドロップのレートの分布 (時間の割合): 3 連 (1/4T・1/8T・1/16T) と 1/16 以下がそれぞれ 3 割以上、
    // 小節の途中 (半小節・1 拍) の切り替えがある
    let total: f64 = share.values().sum();
    let pct = |rs: &[i32]| rs.iter().map(|r| share.get(r).unwrap_or(&0.0)).sum::<f64>() / total;
    let names = [
        (1000, "1/4"),
        (667, "1/4T"),
        (500, "1/8"),
        (333, "1/8T"),
        (250, "1/16"),
        (167, "1/16T"),
        (125, "1/32"),
    ];
    for (r, name) in names {
        print!(
            "{name}: {:.1} % ",
            share.get(&r).unwrap_or(&0.0) / total * 100.0
        );
    }
    println!("\n切り替え {unit:?}");
    // ヴァースのウォブル: 遅いレート (1/4・1/4T・1/8) だけで、時間で平均した周期はドロップより長い (ドロップで速くなる)
    let vtotal: f64 = vshare.values().sum();
    let mean = |m: &BTreeMap<i32, f64>| {
        m.iter().map(|(r, t)| *r as f64 * t).sum::<f64>() / m.values().sum::<f64>().max(1e-9)
    };
    print!("ヴァース: ");
    for (r, name) in names {
        print!(
            "{name}: {:.1} % ",
            vshare.get(&r).unwrap_or(&0.0) / vtotal.max(1e-9) * 100.0
        );
    }
    println!(
        "\n平均の周期 ヴァース {:.0} / ドロップ {:.0} (1/1000 拍)",
        mean(&vshare),
        mean(&share)
    );
    if vtotal == 0.0
        || vshare.keys().any(|r| ![1000, 667, 500].contains(r))
        || mean(&vshare) < mean(&share) * 1.5
    {
        bad.push(format!("ヴァースのウォブル {vshare:?}"));
    }
    let (trip, fast) = (pct(&[667, 333, 167]), pct(&[250, 167, 125]));
    println!(
        "3 連 {:.1} %、1/16 以下 {:.1} %",
        trip * 100.0,
        fast * 100.0
    );
    if trip < 0.3 || fast < 0.3 || !unit.contains_key("半小節") || !unit.contains_key("1 拍") {
        bad.push(format!(
            "3 連 {trip:.2}、1/16 以下 {fast:.2}、切り替え {unit:?}"
        ));
    }
    for pat in crate::compose::genre::dubstep::DROP_RATES {
        let segs = crate::compose::genre::dubstep::segments(pat);
        if segs.iter().map(|x| x.0).sum::<f32>() != 16.0 {
            bad.push(format!("{pat}: 4 小節でない"));
        }
    }
    let s = generate(Genre::Dubstep, SEEDS[0], &Options::default());
    let (idx, hf) = track_hf(
        &s,
        &[
            "bass", "sub", "lead", "brk", "bongo", "chords", "clap", "hat",
        ],
    );
    let of = |t: &str| &hf[idx.iter().position(|&i| s.tracks[i].name == t).unwrap()];
    let (bass, sub) = (of("bass"), of("sub"));
    println!(
        "bass: 200 Hz〜2 kHz {:.1} dB (全体比)、sub との比 {:+.1} dB、<200 {:.1} dB",
        db_ratio(bass.mid(), bass.total),
        db_ratio(bass.mid(), sub.total),
        db_ratio(bass.below200, bass.total)
    );
    // ウォブルの中音域 (うなり) はサブの全体より 5 dB 以上小さくしない (前は -7.4 dB)
    if db_ratio(bass.mid(), sub.total) < -5.0 {
        bad.push(format!(
            "bass の中音域 {:.1} dB",
            db_ratio(bass.mid(), sub.total)
        ));
    }
    for t in ["brk", "bongo", "chords", "clap", "hat"] {
        let h = of(t);
        println!(
            "{t}: >4k {:.1} / 3.2〜8k の山 {:+.1} dB",
            h.ratio_db(4000.0),
            h.peak_3k8k()
        );
    }
    for t in ["bass", "lead"] {
        let h = of(t);
        let r4 = h.ratio_db(4000.0);
        println!(
            "{t}: >4k {r4:.1} / >2k {:.1} / 3.2〜8k の山 {:+.1} dB",
            h.ratio_db(2000.0),
            h.peak_3k8k()
        );
        if r4 > -12.0 || h.peak_3k8k() > 0.0 {
            bad.push(format!(
                "{t}: 4 kHz 以上 {r4:.1} dB、山 {:+.1} dB",
                h.peak_3k8k()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ダブステップの形 (20 曲、docs/genres.md「ダブステップ」): 136〜144 BPM、短調系 (3 度が短い) が 5 割以上、転調しない、
/// セットアップ 8 小節と 8 小節単位のセクション。他ジャンル用のハーフタイムの演出 (ドロップの half time・アウトロの half time)
/// は使わない。ドロップのベースはウォブルのパターン、最後のドロップにリード・コード・パッド・サブが揃う。
/// ジャングル・ダブの要素: どの曲もドロップにスネアのゴーストノート、ブレイクビーツ風のフィル・ボンゴ・コードの飛ばしは
/// 15 曲以上、確率で入る要素 (密な刻み・シャッフル・スカンク・サイレン・リース) は 2 曲以上。
/// 曲構造 (docs/structure.md 3.13): ヴァースのベースは呼びかけと応答のウォブル (`dub_wob_call*`、深さ 2 oct 未満) で
/// 15 曲以上に鳴り、16 小節のドロップは前半と後半でベースの型が違う
#[test]
fn dubstep_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let mut minor = 0;
    let mut seen: BTreeMap<&str, u64> = BTreeMap::new();
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::Dubstep, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(136.0..=144.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        minor += (s.key[0].scale.semis(2) == 3) as u64;
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        if let Some(x) = s.sections.iter().find(|x| x.name.contains("half time")) {
            bad.push(format!("{seed}: ハーフタイムの演出 {}", x.name));
        }
        let wob: BTreeSet<String> = s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none())
            .filter(|c| {
                s.sections
                    .iter()
                    .any(|x| x.kind == SectionKind::Drop && x.at == c.at.bar)
            })
            .map(|c| c.clip.clone())
            .collect();
        if wob
            .iter()
            .any(|c| !c.starts_with("bass_wob") && c != "dub_wob_chop")
        {
            bad.push(format!("{seed}: ドロップのベース {wob:?}"));
        }
        // 曲構造に合わせたベースの型: ヴァースは呼びかけと応答のウォブル、16 小節のドロップは前半と後半で型が違う。
        // ヴァースの深さはドロップより浅い
        let bass_at = |bar: u32| -> Vec<String> {
            s.tracks
                .iter()
                .filter(|t| t.name == "bass")
                .flat_map(|t| &t.clips)
                .filter(|c| c.param.is_none() && c.at.bar == bar)
                .map(|c| c.clip.clone())
                .collect()
        };
        let depth_at = |bar: u32| -> Option<f32> {
            s.tracks
                .iter()
                .filter(|t| t.name == "bass")
                .flat_map(|t| &t.clips)
                .find(|c| c.param.as_deref() == Some("filter.lfo_depth") && c.at.bar == bar)
                .map(|c| s.clips[&c.clip].env.as_ref().unwrap().0[0].1)
        };
        for x in &s.sections {
            match x.kind {
                SectionKind::Verse => {
                    let v = bass_at(x.at);
                    if !v.iter().all(|c| c.starts_with("dub_wob_call")) {
                        bad.push(format!("{seed}: {} のベース {v:?}", x.name));
                    }
                    *seen.entry("ヴァースのウォブル").or_insert(0) += !v.is_empty() as u64;
                    if depth_at(x.at).is_none_or(|d| d >= 2.0) {
                        bad.push(format!("{seed}: {} の深さ {:?}", x.name, depth_at(x.at)));
                    }
                }
                SectionKind::Drop if x.bars >= 16 => {
                    let (h1, h2) = (bass_at(x.at), bass_at(x.at + 8));
                    if h1.is_empty() || h2.is_empty() || h1 == h2 {
                        bad.push(format!("{seed}: {} の前半 {h1:?} / 後半 {h2:?}", x.name));
                    }
                }
                _ => {}
            }
        }
        // ジャングル・ダブの要素の clip (トラック, clip の名前の頭) → 曲数
        let used = |t: &str, c: &str| {
            s.tracks
                .iter()
                .filter(|x| x.name == t)
                .flat_map(|x| &x.clips)
                .any(|x| x.param.is_none() && x.clip.starts_with(c))
        };
        let in_drop = |t: &str, c: &str| {
            s.tracks
                .iter()
                .filter(|x| x.name == t)
                .flat_map(|x| &x.clips)
                .filter(|x| x.param.is_none() && x.clip == c)
                .any(|x| {
                    s.sections.iter().any(|d| {
                        d.kind == SectionKind::Drop && (d.at..d.at + d.bars).contains(&x.at.bar)
                    })
                })
        };
        if !in_drop("brk", "dub_ghost") && !in_drop("brk", "dub_ghost2") {
            bad.push(format!("{seed}: ドロップにゴーストノートが無い"));
        }
        let throw = s
            .tracks
            .iter()
            .filter(|x| x.name == "chords")
            .flat_map(|x| &x.clips)
            .any(|x| x.clip == "dub_throw_mix");
        let reese = synth_name(&s, "bass").as_deref() == Some("DubReese");
        for (k, on) in [
            ("フィル", in_drop("brk", "fill_dub_brk")),
            ("密な刻み", in_drop("brk", "dub_brk")),
            ("シャッフル", used("hat", "dub_hat_shuf")),
            (
                "ボンゴ",
                in_drop("bongo", "dub_shuffle") || in_drop("bongo", "dub_bongo"),
            ),
            ("スカンク", used("chords", "dchord_skank")),
            ("飛ばし", throw),
            ("サイレン", used("siren", "fx_dub_siren")),
            ("リース", reese),
        ] {
            *seen.entry(k).or_insert(0) += on as u64;
        }
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .unwrap();
        for t in ["lead", "chords", "pad", "sub"] {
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
    if minor * 10 < n * 5 {
        bad.push(format!("短調系 {minor} / {n}"));
    }
    // 確率で入る要素は 20 曲のうち 2 曲以上 (フィル・ボンゴ・飛ばしはほぼ毎曲)
    println!("{seen:?}");
    for (k, &c) in &seen {
        let lo = match *k {
            "フィル" | "ボンゴ" | "飛ばし" | "ヴァースのウォブル" => 15,
            _ => 2,
        };
        if c < lo {
            bad.push(format!("{k} {c} / {n} 曲"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ダブステップのベースを主役に (docs/sound_design.md「ダブステップ」の「ベースを主役に」、12 曲): ドロップのウォブルの
/// 深さは 3 oct 以上。どのドロップにも応答のベース (`bass2`) の音があり、応答の音がある拍ではウォブルの入力ゲインを
/// 閉じている。2 回目以降のドロップの応答の型 (小節の中の応答の頭の拍の組) は直前のドロップと違う。どのドロップにも
/// ベースだけの場面 (主旋律 lead の入力ゲインを 1 小節以上閉じる) があり、ドロップの頭からの位置は曲によって 3 通り以上。
/// ドロップの中で入力ゲインを閉じる演出 (`dub_mute_*`) はサブに掛けず、サブはドロップのどの小節でも鳴っている
/// (打楽器を閉じる拍でも直接音が全部止まることは無い)
#[test]
fn dubstep_bass_lead() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let mut spots = BTreeSet::new();
    for seed in 1..=12 {
        let s = generate(Genre::Dubstep, seed, &Options::default());
        let track = |n: &str| s.tracks.iter().find(|t| t.name == n);
        // (トラック, param) の env の配置 → (頭の拍, 閉じている区間 [x0, x1) の拍の列)
        let closed = |n: &str| -> Vec<(f64, f64)> {
            track(n).map_or(vec![], |t| {
                t.clips
                    .iter()
                    .filter(|c| {
                        c.param.as_deref() == Some("input") && c.clip.starts_with("dub_mute")
                    })
                    .flat_map(|c| {
                        let at = (c.at.bar - 1) as f64 * 4.0;
                        let pts = &s.clips[&c.clip].env.as_ref().unwrap().0;
                        let mut v = vec![];
                        let mut from = None;
                        for w in pts.windows(2) {
                            if w[0].1 == 1.0 && w[1].1 == 0.0 {
                                from = Some(w[0].0);
                            }
                            if w[0].1 == 0.0 && w[1].1 == 1.0 {
                                v.push((at + from.unwrap(), at + w[1].0));
                            }
                        }
                        v
                    })
                    .collect()
            })
        };
        let resp = stats::expand(&s, "bass2");
        let sub = stats::expand(&s, "sub");
        let bass_closed = closed("bass");
        let lead_closed = closed("lead");
        if !closed("sub").is_empty() {
            bad.push(format!("{seed}: サブを閉じている"));
        }
        let depth: Vec<(u32, f32)> = track("bass").map_or(vec![], |t| {
            t.clips
                .iter()
                .filter(|c| c.param.as_deref() == Some("filter.lfo_depth"))
                .map(|c| (c.at.bar, s.clips[&c.clip].env.as_ref().unwrap().0[0].1))
                .collect()
        });
        let mut prev: Option<BTreeSet<i64>> = None;
        for x in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
            let (lo, hi) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
            let id = format!("{seed} {}", x.name);
            let d = depth.iter().find(|c| c.0 == x.at).map(|c| c.1);
            if d.is_none_or(|d| d < 3.0) {
                bad.push(format!("{id}: ウォブルの深さ {d:?}"));
            }
            let mine: Vec<&stats::Ev> = resp
                .iter()
                .filter(|e| lo <= e.beat && e.beat < hi)
                .collect();
            if mine.is_empty() {
                bad.push(format!("{id}: 応答のベースが無い"));
            }
            for e in &mine {
                if !bass_closed
                    .iter()
                    .any(|c| c.0 - 0.1 <= e.beat && e.beat < c.1)
                {
                    bad.push(format!(
                        "{id}: 拍 {} の応答でウォブルが閉じていない",
                        e.beat
                    ));
                }
            }
            // 応答の区間の頭 (小節の中の拍) の組 = 型
            let kinds: BTreeSet<i64> = bass_closed
                .iter()
                .filter(|c| lo <= c.0 && c.0 < hi)
                .map(|c| ((c.0 % 4.0) * 10.0).round() as i64)
                .collect();
            if prev.as_ref().is_some_and(|p| *p == kinds) {
                bad.push(format!("{id}: 掛け合いの型が前のドロップと同じ {kinds:?}"));
            }
            prev = Some(kinds);
            match lead_closed
                .iter()
                .find(|c| lo <= c.0 && c.0 < hi && c.1 - c.0 >= 3.9)
            {
                Some(c) => {
                    spots.insert(((c.0 - lo) / 4.0).round() as i64);
                }
                None => bad.push(format!("{id}: ベースだけの場面が無い")),
            }
            for bar in 0..x.bars as usize {
                let (a, e) = (lo + bar as f64 * 4.0, lo + bar as f64 * 4.0 + 4.0);
                if !sub.iter().any(|n| n.beat < e && n.beat + n.dur > a) {
                    bad.push(format!("{id}: {} 小節目にサブが無い", bar + 1));
                }
            }
        }
    }
    println!("ベースだけの場面の位置 (ドロップの頭から) {spots:?}");
    if spots.len() < 3 {
        bad.push(format!("位置 {spots:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ダブステップの曲全体の音量 (docs/sound_design.md「ダブステップ」): 10 曲を描画し、RMS が -17〜-14 dBFS、peak が
/// リミッタの天井 (-1 dBFS) の近く (-1.5 dBFS 以上。ウォブル・サブの持続音が主で波高率の小さい短い曲は天井に届く手前で
/// RMS の上限に近づくので、他のジャンルの -1.3 より 0.2 dB 緩い)。ウォブルとサブで曲ごとにばらつきやすいので、
/// 最大 − 最小を 1.5 dB 以内に
#[test]
fn dubstep_loudness() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([4, 6, 10, 12, 17]).collect();
    let res: Vec<(u64, f64, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(Genre::Dubstep, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    (seed, rms_db(&pcm), 20.0 * (peak as f64).log10())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for &(seed, rms, peak) in &res {
        println!("seed {seed}: RMS {rms:.1} / peak {peak:.1} dBFS");
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.5 {
            bad.push(format!("seed {seed}: RMS {rms:.1} / peak {peak:.1}"));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 1.5 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// シンセウェーブらしい音 (docs/sound_design.md「シンセウェーブ」): ヴァースのキックは 1・3 拍 + 小節の最後の 16 分
/// (毎小節の 1 拍目、2・4 拍目の頭には無い)、ドロップ (サビ) は 4 つ打ち。2・4 拍のスネア (clap のトラック) は
/// ドロップの毎小節で他の拍には無い。スネアはゲートリバーブ: 1 発の 100〜180 ms がまだ頭の -20 dB 以内 (尾が残る) で、
/// 300 ms 以降は -40 dB 以下 (ゲートで切れる)。ハットはストレート (スウィング無し) で、2 小節周期のフリックの型を使う。
/// リードはモノのグライドのアナログリード。ベース・リード・アルペジオ・スタブの 3.2〜8 kHz に刺さる山が無く、
/// ベース・リードの 4 kHz 以上は全体の -12 dB 以下。ドロップのうちフェイクドロップ (ハーフタイム) は除く
#[test]
fn synthwave_sound() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    for &seed in &SEEDS {
        let s = generate(Genre::Synthwave, seed, &Options::default());
        let (kick, n) = beat_hist(&s, "kick", &[K::Verse]);
        if n > 0
            && (kick.get(&0) != Some(&n)
                || kick.contains_key(&4)
                || kick.contains_key(&12)
                || kick.keys().any(|k| ![0, 8, 15].contains(k)))
        {
            bad.push(format!("{seed}: ヴァースのキック {kick:?} / {n} 小節"));
        }
        // フェイクドロップ (ハーフタイム) は除く
        let real = |x: &crate::score::Section| x.kind == K::Drop && !x.name.contains("fake");
        let (kick, n) = beat_hist_where(&s, "kick", real);
        if [0, 4, 8, 12].iter().any(|b| kick.get(b) != Some(&n)) {
            bad.push(format!("{seed}: ドロップのキック {kick:?} / {n} 小節"));
        }
        let (snare, n) = beat_hist_where(&s, "clap", real);
        if snare.get(&4) != Some(&n) || snare.get(&12) != Some(&n) || snare.len() != 2 {
            bad.push(format!("{seed}: ドロップのスネア {snare:?} / {n} 小節"));
        }
        // スウィングは clip を `<名前>_sw` に差し替える (sound::groove)
        let hat = s.tracks.iter().find(|t| t.name == "hat").unwrap();
        if hat.clips.iter().any(|c| c.clip.ends_with("_sw")) {
            bad.push(format!("{seed}: ハットがスウィング"));
        }
        if !hat.clips.iter().any(|c| c.clip == "sw_hat") {
            bad.push(format!("{seed}: フリックのハットが無い"));
        }
        match &s.tracks.iter().find(|t| t.name == "lead").unwrap().inst {
            crate::score::Instrument::Synth(p)
                if matches!(
                    p.preset,
                    Some(crate::synth::Preset::SynthLead | crate::synth::Preset::SynthSquareLead)
                ) && p.voices == 1
                    && p.glide > 0.0 => {}
            _ => bad.push(format!("{seed}: リードがモノのグライドでない")),
        }
    }
    // ゲートリバーブのスネア 1 発 (145 BPM の 2 小節)
    let x = render_one(
        "{type: drum, kind: snare, kit: retro, tone: 0.55}",
        "{ notes: \"x:1\" }",
        "1",
        "none",
        2,
    )
    .pcm;
    let win = |a: f64, b: f64| {
        let (i, j) = ((a * 48.0) as usize * 2, (b * 48.0) as usize * 2);
        rms_db(&x[i.min(x.len())..j.min(x.len())])
    };
    let (head, body, tail) = (win(0.0, 30.0), win(100.0, 180.0), win(300.0, 1000.0));
    println!("ゲートのスネア: 頭 {head:.1} / 100〜180 ms {body:.1} / 300 ms〜 {tail:.1} dB");
    if body < head - 20.0 || tail > head - 40.0 {
        bad.push(format!("ゲート {head:.1} / {body:.1} / {tail:.1}"));
    }
    let s = generate(Genre::Synthwave, SEEDS[0], &Options::default());
    let (idx, hf) = track_hf(&s, &["bass", "lead", "arp", "chords", "clap", "hat"]);
    for (&i, h) in idx.iter().zip(&hf) {
        let t = s.tracks[i].name.as_str();
        let r4 = h.ratio_db(4000.0);
        println!("{t}: >4k {r4:.1} / 3.2〜8k の山 {:+.1} dB", h.peak_3k8k());
        // ハット・スネアのノイズは元から高域が主なので見るだけ (音程のあるパートを検査する)
        let tonal = !matches!(t, "clap" | "hat");
        if tonal && (h.peak_3k8k() > 0.0 || (matches!(t, "bass" | "lead") && r4 > -12.0)) {
            bad.push(format!(
                "{t}: 4 kHz 以上 {r4:.1} dB、山 {:+.1} dB",
                h.peak_3k8k()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// シンセウェーブの形 (20 曲、docs/genres.md「シンセウェーブ」): 104〜116 BPM、短調系 (3 度が短い) が 4 割以上、
/// セットアップ 8 小節と 8 小節単位のセクション、曲の長さ 2:00〜5:00。ドロップのベースは 16 分の連打かオクターブ
/// (`bass_sw16`・`bass_oct`・`bass_oct16`) で、連打の型は強弱が無い。最後のドロップにリード・スタブ・パッド・
/// アルペジオが揃う。タムのフィルは 15 曲以上
#[test]
fn synthwave_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let (mut minor, mut toms) = (0, 0);
    let n = 20;
    let even = rhythm::BASS.iter().find(|x| x.0 == "bass_sw16").unwrap();
    if even.1.contains('@') {
        bad.push("bass_sw16 に強弱がある".into());
    }
    for seed in 1..=n {
        let s = generate(Genre::Synthwave, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(104.0..=116.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        minor += (s.key[0].scale.semis(2) == 3) as u64;
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        let bass: BTreeSet<String> = s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none())
            .filter(|c| {
                s.sections
                    .iter()
                    .any(|x| x.kind == SectionKind::Drop && x.at == c.at.bar)
            })
            .map(|c| c.clip.trim_end_matches("_f").to_string())
            .collect();
        if bass
            .iter()
            .any(|c| !["bass_sw16", "bass_oct", "bass_oct16"].contains(&c.as_str()))
        {
            bad.push(format!("{seed}: ドロップのベース {bass:?}"));
        }
        toms += s
            .tracks
            .iter()
            .filter(|t| t.name == "toms")
            .any(|t| !t.clips.is_empty()) as u64;
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .unwrap();
        for t in ["lead", "chords", "pad", "arp"] {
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
    println!("短調系 {minor} / {n}、タムのフィル {toms} / {n}");
    if minor * 10 < n * 4 || toms < 15 {
        bad.push(format!("短調系 {minor}、タム {toms}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// シンセウェーブの曲全体の音量 (docs/sound_design.md「シンセウェーブ」): 10 曲を描画し、RMS が -17〜-14 dBFS、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)。曲ごとのばらつき (最大 − 最小) は 1.5 dB 以内
#[test]
fn synthwave_loudness() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([4, 6, 10, 12, 17]).collect();
    let res: Vec<(u64, f64, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(Genre::Synthwave, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    (seed, rms_db(&pcm), 20.0 * (peak as f64).log10())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for &(seed, rms, peak) in &res {
        println!("seed {seed}: RMS {rms:.1} / peak {peak:.1} dBFS");
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 {
            bad.push(format!("seed {seed}: RMS {rms:.1} / peak {peak:.1}"));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 1.5 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ニューディスコらしい音 (docs/sound_design.md「ニューディスコ」): ドロップ (フェイクドロップを除く) は 4 つ打ち (ブレイクの前の
/// `four_stop` の 4 拍目を除く)、
/// 2・4 拍のクラップ、8 分裏のオープンハットが毎小節で、クラップ・オープンハットは他の位置に無い。16 分のハットと
/// ギターのカッティングにスウィングが掛かる (clip が `_sw`)。鍵盤の刻みとギターはチェーンの頭がローパスで、ヴァースの
/// ある曲はそのカットオフを開くオートメーションがある (フィルタのループ)。リードはボーカルチョップ風の音色。
/// ベース・リード・鍵盤・ギター・駆け上がりの 3.2〜8 kHz に刺さる山が無く、ベース・リードの 4 kHz 以上は全体の -12 dB 以下
#[test]
fn nudisco_sound() {
    use crate::fx::FxSpec;
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    for &seed in &SEEDS {
        let s = generate(Genre::NuDisco, seed, &Options::default());
        let real = |x: &crate::score::Section| x.kind == K::Drop && !x.name.contains("fake");
        // ブレイクの前の最後の小節は 4 拍目のキックを抜く (`four_stop`)
        let stops = s
            .tracks
            .iter()
            .filter(|t| t.name == "kick")
            .flat_map(|t| &t.clips)
            .filter(|c| {
                c.clip == "four_stop"
                    && s.sections
                        .iter()
                        .any(|x| real(x) && (x.at..x.at + x.bars).contains(&c.at.bar))
            })
            .count();
        let (kick, n) = beat_hist_where(&s, "kick", real);
        if [0, 4, 8].iter().any(|b| kick.get(b) != Some(&n)) || kick.get(&12) != Some(&(n - stops))
        {
            bad.push(format!("{seed}: ドロップのキック {kick:?} / {n} 小節"));
        }
        let (clap, n) = beat_hist_where(&s, "clap", real);
        if clap.get(&4) != Some(&n) || clap.get(&12) != Some(&n) || clap.len() != 2 {
            bad.push(format!("{seed}: ドロップのクラップ {clap:?} / {n} 小節"));
        }
        let (ohat, n) = beat_hist_where(&s, "ohat", real);
        if [2, 6, 10, 14].iter().any(|b| ohat.get(b) != Some(&n)) || ohat.len() != 4 {
            bad.push(format!(
                "{seed}: ドロップのオープンハット {ohat:?} / {n} 小節"
            ));
        }
        for t in ["hat", "gtr"] {
            let tr = s.tracks.iter().find(|x| x.name == t).unwrap();
            if !tr.clips.iter().any(|c| c.clip.ends_with("_sw")) {
                bad.push(format!("{seed}: {t} にスウィングが無い"));
            }
        }
        let verse = s.sections.iter().any(|x| x.kind == K::Verse);
        for t in ["chords", "gtr"] {
            let tr = s.tracks.iter().find(|x| x.name == t).unwrap();
            if !matches!(tr.fx.first(), Some(FxSpec::Filter(_))) {
                bad.push(format!("{seed}: {t} のチェーンの頭がローパスでない"));
            }
            let open = tr
                .clips
                .iter()
                .any(|c| c.param.as_deref() == Some("fx.filter.cutoff"));
            if verse && !open {
                bad.push(format!("{seed}: {t} のフィルタのループが無い"));
            }
        }
        match &s.tracks.iter().find(|t| t.name == "lead").unwrap().inst {
            crate::score::Instrument::Synth(p)
                if p.preset == Some(crate::synth::Preset::DiscoVox) => {}
            _ => bad.push(format!("{seed}: リードがボーカルチョップ風でない")),
        }
    }
    let s = generate(Genre::NuDisco, SEEDS[0], &Options::default());
    let (idx, hf) = track_hf(&s, &["bass", "lead", "chords", "gtr", "arp", "hat"]);
    for (&i, h) in idx.iter().zip(&hf) {
        let t = s.tracks[i].name.as_str();
        let r4 = h.ratio_db(4000.0);
        println!("{t}: >4k {r4:.1} / 3.2〜8k の山 {:+.1} dB", h.peak_3k8k());
        // ハットのノイズは元から高域が主なので見るだけ (音程のあるパートを検査する)
        if t != "hat" && (h.peak_3k8k() > 0.0 || (matches!(t, "bass" | "lead") && r4 > -12.0)) {
            bad.push(format!(
                "{t}: 4 kHz 以上 {r4:.1} dB、山 {:+.1} dB",
                h.peak_3k8k()
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ニューディスコの形 (20 曲、docs/genres.md「ニューディスコ」): 112〜122 BPM、長調系 (3 度が長い) が 4 割以上、
/// セットアップ 8 小節と 8 小節単位のセクション、曲の長さ 2:00〜5:00、ブレイクか落ちサビが必ずある。ドロップのベースは
/// ニューディスコの型 (オクターブ・シンコペーション・スラップ風・ファンク) で、オクターブを跳ねる型が半分以上。
/// 最後のドロップにリード・鍵盤の刻み・ギター・ストリングス (白玉と駆け上がり) が揃う
#[test]
fn nudisco_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let (mut major, mut oct, mut drops) = (0, 0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::NuDisco, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(112.0..=122.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        major += (s.key[0].scale.semis(2) == 4) as u64;
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        if !s
            .sections
            .iter()
            .any(|x| x.kind == SectionKind::Break || x.name.starts_with("quiet drop"))
        {
            bad.push(format!("{seed}: ブレイクも落ちサビも無い"));
        }
        for c in s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none())
            .filter(|c| {
                s.sections
                    .iter()
                    .any(|x| x.kind == SectionKind::Drop && x.at == c.at.bar)
            })
        {
            let c = c.clip.trim_end_matches("_f");
            drops += 1;
            oct += matches!(c, "bass_oct" | "bass_disco" | "bass_disco_slap") as u64;
            if ![
                "bass_oct",
                "bass_disco",
                "bass_disco_slap",
                "bass_funk",
                "bass_pump",
            ]
            .contains(&c)
            {
                bad.push(format!("{seed}: ドロップのベース {c}"));
            }
        }
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
            .unwrap();
        for t in ["lead", "chords", "gtr", "pad", "arp"] {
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
    println!("長調系 {major} / {n}、オクターブを跳ねるベース {oct} / {drops} (ドロップの頭)");
    if major * 10 < n * 4 || oct * 2 < drops {
        bad.push(format!("長調系 {major}、オクターブ {oct} / {drops}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ニューディスコの曲全体の音量 (docs/sound_design.md「ニューディスコ」): 10 曲を描画し、RMS が -17〜-14 dBFS、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)。曲ごとのばらつき (最大 − 最小) は 1.5 dB 以内
#[test]
fn nudisco_loudness() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([4, 6, 10, 12, 17]).collect();
    let res: Vec<(u64, f64, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(Genre::NuDisco, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    (seed, rms_db(&pcm), 20.0 * (peak as f64).log10())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for &(seed, rms, peak) in &res {
        println!("seed {seed}: RMS {rms:.1} / peak {peak:.1} dBFS");
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 {
            bad.push(format!("seed {seed}: RMS {rms:.1} / peak {peak:.1}"));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 1.5 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// サイケデリックトランスらしい音 (docs/sound_design.md「サイケデリックトランス」): ドロップのキックは 4 つ打ち、クラップは 2・4 拍、
/// オープンハットはキックの間の 8 分裏。ドロップのベースはキックの拍 (16 分の 0・4・8・12) に音が無い (キックとベースが重ならない)。
/// キット `psy` のキックは 8 分以内 (-20 dB まで) で切れる。主のシーケンス (arp) はフィルタのオートメーションがある
#[test]
fn psytrance_sound() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    for &seed in &SEEDS {
        let s = generate(Genre::Psytrance, seed, &Options::default());
        let real = |x: &crate::score::Section| x.kind == K::Drop && !x.name.contains("fake");
        let (kick, n) = beat_hist_where(&s, "kick", real);
        if [0, 4, 8]
            .iter()
            .any(|b| kick.get(b).is_none_or(|&c| c + 1 < n))
        {
            bad.push(format!("{seed}: ドロップのキック {kick:?} / {n} 小節"));
        }
        let (clap, n) = beat_hist_where(&s, "clap", real);
        if clap.get(&4) != Some(&n) || clap.get(&12) != Some(&n) {
            bad.push(format!("{seed}: ドロップのクラップ {clap:?} / {n} 小節"));
        }
        let (ohat, n) = beat_hist_where(&s, "ohat", real);
        if [2, 6, 10, 14].iter().any(|b| ohat.get(b) != Some(&n)) {
            bad.push(format!(
                "{seed}: ドロップのオープンハット {ohat:?} / {n} 小節"
            ));
        }
        let (bass, _) = beat_hist_where(&s, "bass", real);
        if [0, 4, 8, 12].iter().any(|b| bass.contains_key(b)) {
            bad.push(format!(
                "{seed}: ドロップのベースがキックの拍にある {bass:?}"
            ));
        }
        let arp = s.tracks.iter().find(|t| t.name == "arp").unwrap();
        if !arp
            .clips
            .iter()
            .any(|c| c.param.as_deref() == Some("filter.cutoff"))
        {
            bad.push(format!("{seed}: シーケンスのフィルタが動かない"));
        }
    }
    // キックの長さ: 1 発のピークから -20 dB まで (143 BPM の 8 分 = 210 ms 以内)
    let x = render_one(
        "{type: drum, kind: kick, kit: psy}",
        "{ notes: \"x:1\" }",
        "1",
        "none",
        2,
    )
    .pcm;
    let mono: Vec<f32> = x.chunks(2).map(|f| f[0].abs()).collect();
    let pk = mono.iter().cloned().fold(0f32, f32::max);
    let at = mono.iter().position(|&v| v == pk).unwrap();
    let end = mono.len() - mono.iter().rev().position(|&v| v > pk * 0.1).unwrap();
    let ms = (end - at) as f64 / 48.0;
    println!("キック -20 dB まで {ms:.0} ms");
    if ms > 210.0 {
        bad.push(format!("キックが長い {ms:.0} ms"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// サイケデリックトランスの形 (20 曲、docs/genres.md「サイケデリックトランス」): 136〜145 BPM、フリギアが 2 割以上、長調は
/// 3 割以下、セットアップ 8 小節と 8 小節単位のセクション、曲の長さ 2:00〜5:00、ブレイクがある曲が 8 割以上。ドロップのベースは
/// サイの型 (KBBB・KBB・8 分裏) で、16 分で転がる型 (KBBB・KBB) が半分以上。ドロップの 16 小節の中のコードの種類は 3 以下
/// (1 和音の持続)。最後のドロップにリード・2 本のシーケンス・パッドが揃う
#[test]
fn psytrance_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let (mut phr, mut major, mut brk, mut roll, mut drops) = (0, 0, 0, 0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::Psytrance, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(136.0..=145.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        phr += (s.key[0].scale.semis(1) == 1) as u64;
        major += (s.key[0].scale.semis(2) == 4) as u64;
        brk += s.sections.iter().any(|x| x.kind == SectionKind::Break) as u64;
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        for c in s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none())
            .filter(|c| {
                s.sections
                    .iter()
                    .any(|x| x.kind == SectionKind::Drop && x.at == c.at.bar)
            })
        {
            let c = c.clip.trim_end_matches("_f");
            drops += 1;
            roll += matches!(c, "bass_psy" | "bass_psy_prog") as u64;
            if !["bass_psy", "bass_psy_prog", "bass_off"].contains(&c) {
                bad.push(format!("{seed}: ドロップのベース {c}"));
            }
        }
        for x in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
            // 和音の根音 (度数・臨時記号) の種類
            let kinds: BTreeSet<(i32, i32)> = (x.at..x.at + x.bars.min(16))
                .filter_map(|bar| {
                    let cp = s.chords.iter().rfind(|c| c.at <= bar)?;
                    cp.prog.0.get((bar - cp.at) as usize).cloned()
                })
                .flatten()
                .map(|c| (c.degree, c.acc))
                .collect();
            if kinds.len() > 3 {
                bad.push(format!(
                    "{seed}: {} 小節目のドロップのコード {kinds:?}",
                    x.at
                ));
            }
        }
        let last = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Drop)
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
    println!(
        "フリギア {phr} / {n}、長調 {major} / {n}、ブレイク {brk} / {n}、転がるベース {roll} / {drops} (ドロップの頭)"
    );
    if phr * 5 < n || major * 10 > n * 3 || brk * 10 < n * 8 || roll * 2 < drops {
        bad.push(format!(
            "フリギア {phr}、長調 {major}、ブレイク {brk}、転がる {roll} / {drops}"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// サイケデリックトランスの曲全体の音量 (docs/sound_design.md「サイケデリックトランス」): 10 曲を描画し、RMS が -17〜-14 dBFS、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化 -1.5 dB 以内。曲ごとのばらつきは 1.5 dB 以内
#[test]
fn psytrance_loudness() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([4, 5, 6, 7, 8]).collect();
    let res: Vec<(u64, f64, f64, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(Genre::Psytrance, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    (
                        seed,
                        rms_db(&pcm),
                        20.0 * (peak as f64).log10(),
                        measure(&pcm).mono_db,
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for &(seed, rms, peak, mono) in &res {
        println!("seed {seed}: RMS {rms:.1} / peak {peak:.1} dBFS / モノラル化 {mono:.2} dB");
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 || mono < -1.5 {
            bad.push(format!(
                "seed {seed}: RMS {rms:.1} / peak {peak:.1} / モノ {mono:.2}"
            ));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 1.5 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// サイケデリックトランスの音色の候補 (既存のプリセットを含む) は、作曲の音量の倍率を掛けると同じフレーズのソロの RMS が
/// 先頭の候補と ±1.5 dB 以内 (曲ごとに音色が替わっても音量が揃う)
#[test]
fn psytrance_presets_level_matched() {
    use crate::compose::genre::psytrance as ps;
    let mut bad = vec![];
    for (p, base, g) in [
        ("dark_pad", "techno_drone", ps::PAD_DARK_GAIN),
        ("dub_air_pad", "techno_drone", ps::PAD_AIR_GAIN),
        ("psy_fm", "psy_acid", ps::SEQ_FM_GAIN),
        ("techno_fm_pluck", "psy_acid", ps::SEQ_FM_PLUCK_GAIN),
        ("dub_bell_keys", "techno_keys", ps::KEYS_BELL_GAIN),
    ] {
        let d = rms_db(&phrase(p, 0)) + 20.0 * (g as f64).log10() - rms_db(&phrase(base, 0));
        println!("{p}: {base} との差 {d:+.2} dB (倍率 {g})");
        if d.abs() > 1.5 {
            bad.push(format!("{p}: {base} との差 {d:+.1} dB"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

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

/// プログレッシブハウスの曲全体の音量 (docs/sound_design.md「プログレッシブハウス」): 10 曲を描画し、RMS が -17〜-14 dBFS、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 1.5 dB 以内
#[test]
fn proghouse_loudness() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([4, 5, 6, 7, 8]).collect();
    let res: Vec<(u64, f64, f64, f64, usize)> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(Genre::ProgHouse, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    (
                        seed,
                        rms_db(&pcm),
                        20.0 * (peak as f64).log10(),
                        measure(&pcm).mono_db,
                        pcm.iter().filter(|x| !x.is_finite()).count(),
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for &(seed, rms, peak, mono, nan) in &res {
        println!(
            "seed {seed}: RMS {rms:.2} / peak {peak:.2} dBFS / モノラル化 {mono:.2} dB / NaN {nan}"
        );
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 || mono < -1.5 || nan > 0 {
            bad.push(format!(
                "seed {seed}: RMS {rms:.1} / peak {peak:.1} / モノ {mono:.2} / NaN {nan}"
            ));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    // 長いブレイク (32 小節) の有無で曲ごとの差がサイケデリックトランスより出るので 2 dB まで
    if hi - lo > 2.0 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ハードスタイルらしい音と形 (20 曲、docs/genres.md「ハードスタイル」): 147〜153 BPM、2:00〜5:00、セットアップ 8 小節と
/// 8 小節単位のセクション。キックのトラックはキット hard でハードクリップを通る。ドロップ (クライマックス) のベースは
/// リバースベース (`bass_rev*`) でキックの拍 (16 分の 0・4・8・12) に音が無く、4 小節ごとに 2 小節目の終わりが 3 連の 8 分・
/// 4 小節目の終わりが 8 分のキックのフィル。ブレイクがある曲が 8 割以上。キット hard のキックは尾が長い (-20 dB まで
/// 250 ms 以上 = 150 BPM の 4 分の 6 割) が 1 拍 (400 ms) の中で切れる
#[test]
fn hardstyle_shape() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    let (mut brk, mut trip, mut eight) = (0, 0, 0);
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::Hardstyle, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(147.0..=153.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        brk += s.sections.iter().any(|x| x.kind == K::Break) as u64;
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        let hard = matches!(&kick.inst, crate::score::Instrument::Drum(d) if d.kit == crate::synth::DrumKit::Hard);
        if !hard || !kick.fx.iter().any(|f| f.name() == "hardclip") {
            bad.push(format!("{seed}: キックがキット hard + hardclip でない"));
        }
        trip += kick
            .clips
            .iter()
            .filter(|c| c.clip == "hs_kick_trip")
            .count();
        eight += kick.clips.iter().filter(|c| c.clip == "hs_kick_8").count();
        let real = |x: &crate::score::Section| x.kind == K::Drop && !x.name.contains("fake");
        let (bass, _) = beat_hist_where(&s, "bass", real);
        if [0, 4, 8, 12].iter().any(|b| bass.contains_key(b)) {
            bad.push(format!(
                "{seed}: ドロップのベースがキックの拍にある {bass:?}"
            ));
        }
        for c in s
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none())
            .filter(|c| s.sections.iter().any(|x| real(x) && x.at == c.at.bar))
        {
            if !c.clip.starts_with("bass_rev") {
                bad.push(format!("{seed}: ドロップのベース {}", c.clip));
            }
        }
    }
    println!("ブレイク {brk} / {n}、キックのフィル 3 連 {trip}・8 分 {eight}");
    if brk * 10 < n * 8 || trip < n as usize || eight < n as usize {
        bad.push(format!("ブレイク {brk}、フィル {trip} / {eight}"));
    }
    // キックの長さ: 1 発のピークから -20 dB まで
    let x = render_one(
        "{type: drum, kind: kick, kit: hard}",
        "{ notes: \"x:1\" }",
        "1",
        "none",
        2,
    )
    .pcm;
    let mono: Vec<f32> = x.chunks(2).map(|f| f[0].abs()).collect();
    let pk = mono.iter().cloned().fold(0f32, f32::max);
    let at = mono.iter().position(|&v| v == pk).unwrap();
    let end = mono.len() - mono.iter().rev().position(|&v| v > pk * 0.1).unwrap();
    let ms = (end - at) as f64 / 48.0;
    println!("キック -20 dB まで {ms:.0} ms");
    if !(250.0..=400.0).contains(&ms) {
        bad.push(format!("キックの尾 {ms:.0} ms"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ハードスタイルの曲全体の音量: 12 曲を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn hardstyle_loudness() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(4..=10).collect();
    let res: Vec<(u64, f64, f64, f64, usize)> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(Genre::Hardstyle, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    (
                        seed,
                        rms_db(&pcm),
                        20.0 * (peak as f64).log10(),
                        measure(&pcm).mono_db,
                        pcm.iter().filter(|x| !x.is_finite()).count(),
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for &(seed, rms, peak, mono, nan) in &res {
        println!(
            "seed {seed}: RMS {rms:.2} / peak {peak:.2} dBFS / モノラル化 {mono:.2} dB / NaN {nan}"
        );
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 || mono < -1.5 || nan > 0 {
            bad.push(format!(
                "seed {seed}: RMS {rms:.1} / peak {peak:.1} / モノ {mono:.2} / NaN {nan}"
            ));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 2.0 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// J-core らしい音と形 (20 曲、docs/genres.md「J-core」): 164〜174 BPM、2:00〜5:00、セットアップ 8 小節と 8 小節単位の
/// セクション。音程のあるパートの主役 (bass・chords・arp・lead2・keys) は fm4、リードも fm4。ブレイクがある曲が 7 割以上、
/// 最後のドロップにコード・アルペジオ・リードがある。譜面は書き出し → 読み込みで同じ (fm4 の値も往復する)
#[test]
fn jcore_shape() {
    use crate::score::{Instrument, Score, SectionKind as K};
    let mut bad = vec![];
    let mut brk = 0;
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::JCore, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(164.0..=174.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % 8 != 0) {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        brk += s.sections.iter().any(|x| x.kind == K::Break) as u64;
        for name in ["bass", "chords", "arp", "lead", "lead2", "keys"] {
            let fm = s
                .tracks
                .iter()
                .find(|t| t.name == name)
                .map(|t| matches!(&t.inst, Instrument::Plugin(p) if p.kind.name() == "fm4"));
            if fm == Some(false) {
                bad.push(format!("{seed}: {name} が fm4 でない"));
            }
        }
        let last = s.sections.iter().rfind(|x| x.kind == K::Drop).unwrap();
        for name in ["chords", "arp", "lead"] {
            let on = s.tracks.iter().filter(|t| t.name == name).any(|t| {
                t.clips.iter().any(|c| {
                    c.param.is_none() && c.at.bar >= last.at && c.at.bar < last.at + last.bars
                })
            });
            if !on {
                bad.push(format!("{seed}: 最後のドロップに {name} が無い"));
            }
        }
        let y = s.to_yaml().unwrap();
        let back = Score::from_yaml(&y).unwrap();
        if back != s || back.to_yaml().unwrap() != y {
            bad.push(format!("{seed}: 譜面の往復で変わる"));
        }
    }
    println!("ブレイク {brk} / {n}");
    if brk * 10 < n * 7 {
        bad.push(format!("ブレイク {brk} / {n}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// J-core の曲全体の音量: 10 曲を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn jcore_loudness() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain([4, 5, 6, 7, 8]).collect();
    let res: Vec<(u64, f64, f64, f64, usize)> = std::thread::scope(|sc| {
        let hs: Vec<_> = seeds
            .iter()
            .map(|&seed| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(Genre::JCore, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
                    (
                        seed,
                        rms_db(&pcm),
                        20.0 * (peak as f64).log10(),
                        measure(&pcm).mono_db,
                        pcm.iter().filter(|x| !x.is_finite()).count(),
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for &(seed, rms, peak, mono, nan) in &res {
        println!(
            "seed {seed}: RMS {rms:.2} / peak {peak:.2} dBFS / モノラル化 {mono:.2} dB / NaN {nan}"
        );
        if !(-17.0..=-14.0).contains(&rms) || peak < -1.3 || mono < -1.5 || nan > 0 {
            bad.push(format!(
                "seed {seed}: RMS {rms:.1} / peak {peak:.1} / モノ {mono:.2} / NaN {nan}"
            ));
        }
    }
    let (lo, hi) = res
        .iter()
        .fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x.1), a.1.max(x.1)));
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > 2.0 {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// J-core の FM の音色 (fm4。`jcore::fm_*`): 高い音で基音より下に折り返す成分 (エイリアシング) の量と、1 音の RMS。
/// 単音 (A5・A6・A7、ベースは A1・A2・A3) を 0.5 秒描画し、ハン窓の DFT で 20 Hz〜いちばん低い成分 (基音。ベースは
/// 1 オクターブ下) の 0.9 倍の帯域のパワーの全体比を出す。
/// どの音色・音域でも -40 dB 以下、NaN 無し。`--nocapture` で表を出す
#[test]
fn jcore_fm_presets() {
    use super::super::genre::jcore::{fm_bass, fm_bell, fm_brass, fm_epiano, fm_lead};
    use crate::score::Score;
    type Make = fn() -> crate::score::Instrument;
    let presets: [(&str, Make, [i32; 3], f64); 5] = [
        ("epiano", fm_epiano, [2, 3, 4], 1.0),
        ("bell", fm_bell, [2, 3, 4], 1.0),
        ("brass", fm_brass, [2, 3, 4], 1.0),
        ("lead", fm_lead, [2, 3, 4], 1.0),
        // ベースは 1 オクターブ下のサインを重ねるので、その下から
        ("bass", fm_bass, [-2, -1, 0], 0.5),
    ];
    let mut bad = vec![];
    for (name, inst, ups, low) in presets {
        let mut row = format!("{name}:");
        for oct in ups {
            let midi = 57 + 12 * oct;
            let y = format!(
                "title: t\ngenre: trance\nbars: 1\ntempo: [{{at: 1, bpm: 120}}]\n\
                 key: [{{at: 1, root: A3, scale: minor}}]\nchords: [{{at: 1, prog: \"1\"}}]\n\
                 clips:\n  c: {{ notes: \"1:1\" }}\ntracks:\n  - name: p\n    volume: 0.25\n\
                 \x20   inst: {{type: synth}}\n    clips: [{{clip: c, at: 1, octave: {oct}}}]\n\
                 master: {{volume: 1.0}}\n"
            );
            let mut s = Score::from_yaml(&y).unwrap();
            s.tracks[0].inst = inst();
            let pcm = crate::render(&s).unwrap().pcm;
            let x: Vec<f64> = pcm.chunks(2).map(|f| f[0] as f64).take(24000).collect();
            let n = x.len();
            let w: Vec<f64> = (0..n)
                .map(|i| {
                    let h = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
                    x[i] * h
                })
                .collect();
            let total: f64 = w.iter().map(|v| v * v).sum::<f64>() * n as f64;
            let f0 = 440.0 * 2f64.powf((midi - 69) as f64 / 12.0);
            let df = 48000.0 / n as f64;
            let mut band = 0.0;
            for k in (20.0 / df).ceil() as usize..(0.9 * low * f0 / df) as usize {
                let (mut re, mut im) = (0.0, 0.0);
                let step = std::f64::consts::TAU * k as f64 / n as f64;
                for (i, v) in w.iter().enumerate() {
                    let a = step * i as f64;
                    re += v * a.cos();
                    im -= v * a.sin();
                }
                band += 2.0 * (re * re + im * im);
            }
            let alias = 10.0 * (band / total).max(1e-30).log10();
            let rms = rms_db(&pcm[..48000.min(pcm.len())]);
            row += &format!(" MIDI {} 折り返し {alias:.1} dB RMS {rms:.1} /", midi);
            if alias > -40.0 || pcm.iter().any(|v| !v.is_finite()) {
                bad.push(format!("{name} MIDI {}: {alias:.1} dB", midi));
            }
        }
        println!("{row}");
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

/// ユーロビートの形 (25 曲): サビ・リフのハットは C C O - の基本形、ベースは裏打ちが主でオクターブ系も残る、
/// リフは 16 分主体、サビも長い音を同じ高さの連打にして 16 分主体 (鳴っている粒の 8 割以上。docs/melody.md 6.12)、リードは既定の厚いリード (euro_thick_lead) が多数で、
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
        ("サビの 16 分", r.sabi16 >= 0.8),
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

/// ブレイク (キック無し) の直後のビルド: ダンス系の全ジャンル (ハウス・ディープハウス・テクノ・トランス・EDM) で、キックがハイパス
/// (+ 音量) で少しずつ入り、次のセクション (ドロップ) の頭で元のハイパス・音量・ダッキングの深さに戻る (docs/structure.md 3.9)。
/// ブレイクの後でないビルドには付けない。ユーロビート・チップチューンにはブレイク明けのビルドが無い。
/// `--nocapture` で該当する曲の割合と、ジャンルごとに 1 曲描画したキックの小節ごとの RMS・曲の RMS / peak を出す
#[test]
fn break_build_kick_fade() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..120).collect();
    let mut bad = vec![];
    let mut samples = vec![];
    for g in GENRES {
        let (mut builds, mut faded, mut with_vol, mut songs) = (0, 0, 0, 0);
        let mut sample = None;
        for &seed in &seeds {
            let s = generate(g, seed, &Options::default());
            let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
            let hp0 = kick
                .fx
                .iter()
                .find_map(|f| match f {
                    crate::fx::FxSpec::Eq(q) => Some(q.hp),
                    _ => None,
                })
                .unwrap_or(30.0);
            let mut any = false;
            for w in s.sections.windows(2) {
                let fade = auto_at(&s, "kick", "fx.eq.hp", w[1].at);
                if !(w[0].name.starts_with("break") && w[1].name.starts_with("build")) {
                    if w[1].name.starts_with("build") && fade.is_some() {
                        bad.push(format!(
                            "{g:?} {seed} {}: ブレイクの後でないのにフェード",
                            w[1].name
                        ));
                    }
                    continue;
                }
                builds += 1;
                any = true;
                let (a, e) = (w[1].at, w[1].at + w[1].bars);
                let Some((from, to)) = fade else {
                    bad.push(format!("{g:?} {seed} {}: フェードが無い", w[1].name));
                    continue;
                };
                faded += 1;
                sample.get_or_insert(seed);
                if from < 300.0 || (to - hp0).abs() > 1e-3 {
                    bad.push(format!("{g:?} {seed}: ハイパス {from} → {to}"));
                }
                if auto_at(&s, "kick", "fx.eq.hp", e) != Some((hp0, hp0)) {
                    bad.push(format!("{g:?} {seed}: {e} 小節目でハイパスが戻らない"));
                }
                if auto_at(&s, "kick", "volume", a).is_some() {
                    with_vol += 1;
                    if auto_at(&s, "kick", "volume", e) != Some((kick.volume, kick.volume)) {
                        bad.push(format!("{g:?} {seed}: {e} 小節目で音量が戻らない"));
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
                        bad.push(format!("{g:?} {seed}: パッドのダッキングが戻らない"));
                    }
                }
            }
            songs += any as usize;
        }
        println!(
            "{g:?}: 該当する曲 {songs} / {} ({:.0}%)、ブレイク明けのビルド {builds}、フェード {faded} (音量も {with_vol})",
            seeds.len(),
            100.0 * songs as f64 / seeds.len() as f64
        );
        if g.def().family == Family::Dance && builds == 0 {
            bad.push(format!("{g:?}: ブレイク明けのビルドが無い"));
        }
        samples.extend(sample.map(|seed| (g, seed)));
    }
    // フェードした曲をジャンルごとに 1 曲、並列に描画する
    let rendered: Vec<Vec<String>> = std::thread::scope(|sc| {
        let hs: Vec<_> = samples
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let mut bad = vec![];
                    // フェードした曲を描画: NaN なし・RMS -17〜-14 dBFS。キックだけの小節ごとの RMS (ビルドの頭 → 終わり → ドロップ)
                    let s = generate(g, seed, &Options::default());
                    let pcm = crate::render(&s).unwrap().pcm;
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
                    let rms = rms_db(&pcm);
                    let peak = 20.0 * pcm.iter().fold(0f32, |m, x| m.max(x.abs())).log10();
                    println!(
                        "  {g:?} seed {seed} {} ({a}〜{} 小節): キックの RMS 1 小節目 {:.1} / {} 小節目 {:.1} / 最後の 1 つ前 {:.1} / ドロップ頭 {:.1} dB、曲 RMS {rms:.1} dBFS・peak {peak:.1} dBFS",
                        w[1].name,
                        e - 1,
                        bar_rms(a),
                        a + w[1].bars / 2,
                        bar_rms(a + w[1].bars / 2),
                        bar_rms(e - 2),
                        bar_rms(e)
                    );
                    if bar_rms(a) >= bar_rms(e) - 3.0 {
                        bad.push(format!("{g:?} {seed}: キックがビルドの頭で小さくない"));
                    }
                    if !pcm.iter().all(|v| v.is_finite()) || !(-17.0..=-14.0).contains(&rms) || peak > -0.9 {
                        bad.push(format!("{g:?} {seed}: RMS {rms:.1} peak {peak:.1}"));
                    }

                    bad
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    bad.extend(rendered.into_iter().flatten());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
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

/// 部品の変種を選ぶドラムのトラック (`sound::drum_vars` の並び)
pub(super) const DRUM_PARTS: [&str; 5] = ["kick", "clap", "snare", "hat", "ohat"];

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
/// 相性の表 (`SoundDef::drum_clash`) で弾く組は除く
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
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, 1, &Options::default());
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
                        let m = measure(&mix);
                        let peak = mix.iter().fold(0f32, |a, x| a.max(x.abs()));
                        let hi = m.bands[4];
                        (mix.iter().all(|x| x.is_finite()), peak, hi, rms_db(&pcm[1][c[1]]) - m.rms_db)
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
                                "{g:?} {c:?}: peak {peak:.2}、>8k {hi:.1} (標準 {hi0:.1})、clap {clap:.1} (標準 {clap0:.1})"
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
    // (ジャンル, <60 Hz の上限 dB, 30 ms の 100 Hz〜2 kHz の下限 dB, 余韻の上限 ms)。
    // 変更前 → 後 (seed 1): <60 / 100–2k / 余韻 はコメントの値。EDM・ダブステップの <60 は主音に合わせた tune で曲ごとに大きく違う
    const LIMITS: [(Genre, f64, f64, f64); 11] = [
        // -6.4 → -8.1、-9.1 → -6.2、245 → 225
        (Genre::Synthwave, -7.3, -7.5, 232.0),
        // -5.1 → -6.2、-10.3 → -7.5、270 → 245
        (Genre::DeepHouse, -5.7, -8.8, 258.0),
        // -6.0 → -7.9、-9.3 → -6.2、315 → 245
        (Genre::House, -7.0, -7.6, 275.0),
        // 控えめ: -10.9 → -10.8、-8.6 → -8.1、295 → 265
        (Genre::Techno, -8.2, -8.4, 280.0),
        // 控えめ (big room は主音の聞こえる長い尾が型。`edm_sound` が 450 ms 以上を見る): -2.5 → -2.6、-13.5 → -12.4、520 → 470
        (Genre::Edm, -2.1, -12.9, 560.0),
        // -5.0 → -7.5、-10.5 → -7.2、380 → 315
        (Genre::Trance, -6.3, -8.7, 345.0),
        // 控えめ: -6.3 → -6.4、-10.4 → -9.2、415 → 340
        (Genre::Dubstep, -3.0, -9.9, 355.0),
        // 変更なし (2A03 の三角波のキック)
        (Genre::Chiptune, -10.2, -7.0, 240.0),
        // -7.1 → -8.8、-9.8 → -7.6、255 → 205
        (Genre::Eurobeat, -8.0, -8.6, 225.0),
        // キレの考え方を部品の変種と一緒に当てた (`disco`): 変種 0 は -8.5、-5.8、220
        (Genre::NuDisco, -7.5, -7.0, 245.0),
        // 新しいキット psy (短いキック): 変種 0〜2 で <60 -10.4〜-7.3、100–2k -6.8〜-5.0、余韻 130〜175 ms
        (Genre::Psytrance, -7.0, -7.3, 190.0),
    ];
    let mut bad = vec![];
    for (g, sub, mid, t20) in LIMITS {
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
    x.master.fx.clear();
    x.master.clips.clear();
    x.master.volume = 1.0;
    x.bars = bars;
    x.sections = vec![Section {
        kind: SectionKind::Drop,
        name: "x".into(),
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
    for g in GENRES.into_iter().filter(|&g| g != Genre::Chiptune) {
        for track in ["chime_up", "chime_down"] {
            // ユーロビートはブレイクが無いので下降は出ない
            let Some((seed, s)) = (1..=40u64)
                .map(|seed| (seed, generate(g, seed, &Options::default())))
                .find(|(_, s)| s.tracks.iter().any(|t| t.name == track))
            else {
                assert!(
                    g == Genre::Eurobeat && track == "chime_down",
                    "{g:?}: {track} が無い"
                );
                continue;
            };
            let c = chime_shape(&s, track).unwrap();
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

/// 曲のトラック `name` (音源・チェーン・音量) で `RIFF16` を 145 BPM で描画する。`kick` なら 4 つ打ちのキック
/// (音量 0、サイドチェインの検出元) を置いてサイドチェインを効かせ、そうでなければサイドチェインを外す
pub(super) fn track_riff(s: &Score, name: &str, kick: bool) -> Option<Vec<f32>> {
    let mut x = s.clone();
    let mut lead = x.tracks.iter().find(|t| t.name == name)?.clone();
    if !kick {
        lead.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
    }
    lead.pan = 0.0;
    lead.clips = vec![Placement {
        clip: "riff".into(),
        at: Pos::START,
        loops: 1,
        transpose: 0,
        octave: s
            .tracks
            .iter()
            .find(|t| t.name == name)?
            .clips
            .iter()
            .find(|c| c.param.is_none())?
            .octave,
        follow: Follow::None,
        param: None,
    }];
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
        }];
        tracks.push(k);
    }
    tracks.push(lead);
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
    x.master.fx.clear();
    x.master.clips.clear();
    x.master.volume = 1.0;
    Some(crate::render(&x).unwrap().pcm)
}

/// 曲のトラック (音源・チェーン・音量。サイドチェインは外す。複数なら重ねて) で `LEAD_PHRASE` をソロ描画した厚みの指標
pub(super) fn track_feats(s: &Score, names: &[&str]) -> Option<LeadFeats> {
    let mut x = one_score("{type: synth}", LEAD_PHRASE, 3);
    x.tracks.clear();
    // オクターブは最初のトラックとの配置のオクターブの差 (層の 1 オクターブ上など。下支え・ハモリの配置は見ない)
    let oct = |t: &crate::score::Track| {
        t.clips
            .iter()
            .find(|c| {
                c.param.is_none()
                    && !crate::compose::stats::is_under(&c.clip)
                    && !crate::compose::stats::is_harm(&c.clip)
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
        }];
        x.tracks.push(t);
    }
    Some(lead_feats(&crate::render(&x).unwrap().pcm))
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

/// ユーロビートのリフ・主旋律のアタック: 曲の lead (チェーン・サイドチェイン込み) で 16 分のリフを描画し、頭 25 ms が
/// 25〜80 ms より 3.5 dB 以上大きく (最初の修正前 1.0〜1.8 dB、`punch` の D 80 ms・S 0.45 で音源ごとの平均 3.2〜3.7、
/// D 50 ms・S 0.35・リリース 40 ms で 4.3〜5.2)、立ち上がり 2 ms 以内、RMS が -26.5 dBFS 以上 (修正前は音源ごとの平均で -25.2〜-25.9。
/// 短い音でも音量が保たれる)。リードの音源 4 種がどれも出る 12 曲で見る
#[test]
fn euro_lead_attack() {
    let mut bad = vec![];
    let mut kinds = BTreeSet::new();
    for seed in 1..=12 {
        let s = generate(Genre::Eurobeat, seed, &Options::default());
        kinds.insert(synth_name(&s, "riff").unwrap_or_default());
        let a = attack_of(&track_riff(&s, "riff", true).unwrap());
        if a.head_db < 3.5 || a.rise_ms > 2.0 || a.rms < -26.5 {
            bad.push(format!("seed {seed} {:?}: {a:?}", synth_name(&s, "riff")));
        }
    }
    assert!(kinds.len() >= 3, "{kinds:?}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーロビートのリフとサビの主旋律 (docs/sound_design.md「ユーロビートのサビの主旋律」): リフ (synth riff・アウトロ) は
/// `riff` トラック、サビは `lead` (+ 主旋律の層 `lead_*`) で、音源が違う。lead はリフの区間にノートが無い。サビの層は
/// `LEAD_PHRASE` の倍音の密度がリフ以上 (厚い)、16 分のリフでの頭 − 胴が 3.5 dB 以上・立ち上がりがリフ + 0.3 ms 以内
/// 対象は seed 1〜40 (`SABI_SEEDS` で変えられる。曲ごとに並列)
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
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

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
    let fs = track_feats(&s, &lead_stack(&s)).unwrap();
    let fr = track_feats(&s, &["riff"]).unwrap();
    let a = attack_of(&track_riff(&s, "lead", true).unwrap());
    let ar = attack_of(&track_riff(&s, "riff", true).unwrap());
    println!(
        "seed {seed} {:?} {:?} {:?}: 密度 {:.0} / {:.0}、頭 − 胴 {:.1} / {:.1}、立ち上がり {:.1} / {:.1}",
        crate::compose::sound::lead_layers::sig(
            &s.tracks.iter().find(|t| t.name == "lead").unwrap().inst
        ),
        synth_name(&s, "riff"),
        lead_stack(&s),
        fs.density,
        fr.density,
        a.head_db,
        ar.head_db,
        a.rise_ms,
        ar.rise_ms
    );
    if fs.density < fr.density || a.head_db < 3.5 || a.rise_ms > ar.rise_ms + 0.3 {
        bad.push(format!(
            "seed {seed}: サビ {fs:?} {a:?} / リフ {fr:?} {ar:?}"
        ));
    }
    bad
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
    for g in GENRES {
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
        let want = matches!(g, Genre::House | Genre::DeepHouse | Genre::Chiptune);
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
pub(super) use crate::compose::fingerprint::{LEAD_LAYERS, MAIN_ORDER};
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
    "lead", "keys", "vox", "arp", "pizz", "chords", "ep", "str", "pno", "gtr", "gtr2", "pad",
    "pad2", "pulse2",
];
pub(super) const BASSES: &[&str] = &["bass", "sub", "tri"];
/// 打楽器。変わり目の FX (ライザー・インパクトなど) は伴奏にもドラムにも数えない
pub(super) const DRUMS: &[&str] = &[
    "kick", "clap", "snare", "hat", "ohat", "perc", "shaker", "crash", "ride",
];

/// 2 次の IIR (転置直接形 II)
#[derive(Clone, Copy)]
struct Bq([f64; 5], f64, f64);

impl Bq {
    fn run(&mut self, x: f64) -> f64 {
        let [b0, b1, b2, a1, a2] = self.0;
        let y = b0 * x + self.1;
        self.1 = b1 * x - a1 * y + self.2;
        self.2 = b2 * x - a2 * y;
        y
    }
    /// Butterworth のローパス (Q = 1/√2、48 kHz)
    fn lp(fc: f64) -> Bq {
        let w = std::f64::consts::TAU * fc / 48_000.0;
        let (s, c) = w.sin_cos();
        let al = s / std::f64::consts::SQRT_2;
        let a0 = 1.0 + al;
        let b = (1.0 - c) / 2.0 / a0;
        Bq([b, 2.0 * b, b, -2.0 * c / a0, (1.0 - al) / a0], 0.0, 0.0)
    }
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
            // ITU-R BS.1770 の K 特性 (48 kHz の係数): 高域のシェルフ (+4 dB) + 38 Hz のハイパス
            k: [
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
            ],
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
    total: f64,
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
    let block = BAL_FRAME * 20;
    let mut out = vec![0.0; block * 2];
    let mut st = vec![vec![0.0; block * 2]; idx.len()];
    let mut hf = vec![Hf::new(); idx.len()];
    let mut fr: Vec<Vec<f64>> = vec![vec![]; idx.len()];
    let mut done = 0;
    while done < total {
        let k = r.render_stems(&mut out[..block.min(total - done) * 2], &group, &mut st);
        if k == 0 {
            break;
        }
        for (t, x) in st.iter().enumerate() {
            hf[t].push_stereo(&x[..k * 2]);
            for c in x[..k * 2].chunks(BAL_FRAME * 2) {
                fr[t].push(c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>());
            }
        }
        done += k;
    }
    for (h, v) in hf.iter_mut().zip(&fr) {
        let mx = v.iter().cloned().fold(0.0, f64::max);
        let a: Vec<f64> = v.iter().cloned().filter(|x| *x > mx * 1e-4).collect();
        h.active = a.iter().sum::<f64>() / a.len().max(1) as f64;
    }
    (idx, hf)
}

/// ベル系の高音が耳に痛くない (docs/sound_design.md「ベル系の高音」): FM ベル (fm_bell) を使うトラック
/// (ハウスの lead2・ベルのリード、EDM の keys、トランスのベルのアルペジオ) と ユーロビートの keys (euro_piano)・高い pad2
/// (glass_pad) を曲の中で描画し、4 kHz より上が全体の `MAX_4K` dB 以下、8 kHz より上が `MAX_8K` dB 以下、
/// 3.2〜8 kHz に 2.5〜3.2 kHz の帯より `MAX_PEAK` dB 以上大きい山が無い。リード (saw 系 −7〜−12 dB) の明るい側と同程度が目安。
/// 高域の戻し (docs/sound_design.md「高域の戻し」) でベルのローパスを 2.5 → 3.5 kHz (トランスのアルペジオのチェーンは 3 → 4 kHz) に
/// 開いたので、上限を −7 → −5.5 dB・−15 → −14 dB に (以前の痛い状態は −0.8〜−3.5 dB・−1.2〜−8.4 dB。山の上限 0 dB はそのまま)
#[test]
fn bell_highs() {
    const MAX_4K: f64 = -5.5;
    const MAX_8K: f64 = -14.0;
    const MAX_PEAK: f64 = 0.0;
    let jobs = [
        (Genre::House, 1, "lead2"),
        (Genre::House, 103, "lead"),
        (Genre::Edm, 1, "keys"),
        (Genre::Trance, 2, "arp"),
        (Genre::Trance, 42, "pad2"),
        (Genre::Eurobeat, 2, "keys"),
    ];
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed, t)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let (_, hf) = track_hf(&s, &[t]);
                    let h = &hf[0];
                    let (r4, r8, pk) = (h.ratio_db(4000.0), h.ratio_db(8000.0), h.peak_3k8k());
                    let id = format!(
                        "{g:?} {seed} {t} ({}): >4k {r4:.1} / >8k {r8:.1} / 山 {pk:+.1} dB",
                        synth_name(&s, t).unwrap_or_default()
                    );
                    // 鳴っているセクション (聴き比べる場所の目安)
                    let bars = note_bars(&s, t);
                    let secs: Vec<String> = s
                        .sections
                        .iter()
                        .filter(|x| (x.at..x.at + x.bars).any(|b| bars.contains(&b)))
                        .map(|x| format!("{} {}–{}", x.name, x.at, x.at + x.bars - 1))
                        .collect();
                    println!("{id} | {}", secs.join(", "));
                    (r4 > MAX_4K || r8 > MAX_8K || pk > MAX_PEAK).then_some(id)
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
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

/// 高域が抑えられすぎていない・可聴域の外が出ていない (docs/sound_design.md「高域の戻し」): 8 ジャンル × 3 曲 (seed 1〜3) の
/// マスターで、4〜22 kHz のエネルギーが全体の `MIN_4K` dB 以上、22 kHz より上が `MAX_ULTRA` dB 以下 (出力の帯域制限)。
/// 値はレポート `master_spectrum_report` を参照。耳に痛い側の検査はトラック単位の `bell_highs` (山の有無) に残す
#[test]
fn master_highs() {
    const MIN_4K: f64 = -15.9;
    const MAX_ULTRA: f64 = -25.0;
    let jobs: Vec<(Genre, u64)> = GENRES
        .into_iter()
        .flat_map(|g| [1, 2, 3].map(|s| (g, s)))
        .collect();
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let pcm = crate::render(&generate(g, seed, &Options::default()))
                        .unwrap()
                        .pcm;
                    let (b, slope) = master_bands(&pcm);
                    let hi = audible_highs(&b);
                    println!(
                        "{g:?} {seed}: 4–22k {hi:.1} dB、>22k {:.1} dB、傾き {slope:.2} dB/oct",
                        b[8]
                    );
                    (hi < MIN_4K || b[8] > MAX_ULTRA)
                        .then(|| format!("{g:?} {seed}: 4–22k {hi:.1} dB、>22k {:.1} dB", b[8]))
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// マスターの EQ はブーストしない (docs/sound_design.md「高域の戻し」): 作曲が書くマスターのチェーンの eq の
/// low / mid / mid2 / high が 0 dB 以下 (明るさはトラック側のカットを緩めて出す)
#[test]
fn master_eq_no_boost() {
    for g in GENRES {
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

/// 曲ごとの音色の揺らぎ (docs/sound_design.md「曲ごとの音色の揺らぎ」): 同じ seed なら同じ値、seed が違えば
/// pad・lead の音源かチェーンの値が違う
#[test]
fn timbre_varies_per_seed() {
    let key = |s: &Score, name: &str| {
        s.tracks
            .iter()
            .find(|t| t.name == name)
            .map(|t| format!("{:?}{:?}", t.inst, t.fx))
    };
    for g in GENRES {
        let a = generate(g, 1, &Options::default());
        let a2 = generate(g, 1, &Options::default());
        let b = generate(g, 2, &Options::default());
        for name in ["pad", "lead"] {
            assert_eq!(
                key(&a, name),
                key(&a2, name),
                "{g:?} {name}: 同じ seed で値が違う"
            );
            if let (Some(x), Some(y)) = (key(&a, name), key(&b, name)) {
                assert_ne!(x, y, "{g:?} {name}: seed 1 と 2 で同じ値");
            }
        }
    }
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

/// 曲を `until` フレームまで描画し、トラックごとの寄与 (volume / pan 後・マスター前) を 10 ms ごとに解析する
pub(super) fn stems(s: &Score, until: Option<u64>) -> Stems {
    let mut r = crate::render::Renderer::new(s).unwrap();
    let meta = r.meta().clone();
    let total = until.unwrap_or(meta.total_frames).min(meta.total_frames) as usize;
    let n = s.tracks.len();
    let group: Vec<usize> = (0..n).collect();
    let block = BAL_FRAME * 20;
    let mut out = vec![0.0; block * 2];
    let mut st = vec![vec![0.0; block * 2]; n];
    let mut ch = vec![Chan::new(); n + 2];
    let mut res = vec![vec![]; n + 2];
    let (mut peak, mut sq, mut done) = (0f32, 0f64, 0usize);
    while done < total {
        let want = block.min(total - done);
        let k = r.render_stems(&mut out[..want * 2], &group, &mut st);
        if k == 0 {
            break;
        }
        for i in 0..k {
            let (mut pl, mut pr) = (0f32, 0f32);
            for (t, x) in st.iter().enumerate() {
                let (l, rr) = (x[i * 2], x[i * 2 + 1]);
                ch[t].push(l, rr);
                pl += l;
                pr += rr;
            }
            let (l, rr) = (out[i * 2], out[i * 2 + 1]);
            ch[n].push(pl, pr);
            ch[n + 1].push(l, rr);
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
    let out_e = res.pop().unwrap();
    let pre = res.pop().unwrap();
    Stems {
        names: s.tracks.iter().map(|t| t.name.clone()).collect(),
        e: res,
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
        let (a, e) = (fr_of(sec.start), fr_of(sec.end));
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

/// 主役が伴奏に埋もれない (docs/sound_design.md「主役の聞き取りやすさ」の基準): 5 ジャンル × 2 曲を最初のドロップ相当
/// (drop / sabi / theme A) の終わりまで描画し、主旋律 (lead・keys) が主役のセクションで
/// 主役 − 伴奏 ≥ `MIN_ACC` dB、1k–5k の主役 − それ以外 (ドラム・ベース込み) ≥ `MIN_PRESENCE` dB、伴奏のどのトラックも
/// 主役より 4 dB 以上小さく、主旋律の重ね (lead2・gtr_lead) は 2.5 dB 以上小さい。vox (ビルドのロングトーン) が主役の
/// セクションは 主役 − 伴奏 ≥ 0 dB、伴奏のどのトラックも 2 dB 以上小さい
#[test]
fn lead_stands_out() {
    const MIN_ACC: f64 = 2.0;
    const MIN_PRESENCE: f64 = -4.5;
    let jobs: Vec<(Genre, u64)> = GENRES.into_iter().flat_map(|g| [(g, 1), (g, 2)]).collect();
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let end = s
                        .sections
                        .iter()
                        .find(|x| {
                            matches!(sec_label(&x.name).as_str(), "drop" | "sabi" | "theme A")
                        })
                        .map(|x| x.at + x.bars)
                        .unwrap();
                    let meta = crate::render::Renderer::new(&s).unwrap().meta().clone();
                    let st = stems(&s, Some(meta.bars[end as usize - 1]));
                    let mut bad = vec![];
                    for b in balance(&s, &st) {
                        let id = format!("{g:?} {seed} {} ({}): {b:?}", b.label, b.main);
                        let melody =
                            matches!(b.main.as_str(), "lead" | "riff" | "lead_alt" | "keys");
                        if melody && (b.d_acc < MIN_ACC || b.bands[3] < MIN_PRESENCE) {
                            bad.push(id.clone());
                        }
                        if b.main == "vox" && b.d_acc < 0.0 {
                            bad.push(id.clone());
                        }
                        if melody || b.main == "vox" {
                            for (t, x) in &b.rel {
                                let lim = match (LAYERS.contains(&t.as_str()), melody) {
                                    (true, _) => -2.5,
                                    (false, true) => -4.0,
                                    (false, false) => -2.0,
                                };
                                if (ACCOMP.contains(&t.as_str()) || LAYERS.contains(&t.as_str()))
                                    && *x > lim
                                {
                                    bad.push(format!("{g:?} {seed} {}: {t} {x:+.1} dB", b.label));
                                }
                            }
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
