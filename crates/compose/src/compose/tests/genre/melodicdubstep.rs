//! melodicdubstep 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;
use std::collections::BTreeSet;

pub(super) const LIMITS: Limits = Limits {
    // ダブステップ (メロディック寄り) は短調が主 (docs/genres.md「ダブステップ」)。長調は 3 割
    minor_max: 0.85,
    // キックのキレ: 控えめ: -6.3 → -6.4、-10.4 → -9.2、415 → 340
    kick: Some((-3.0, -9.9, 355.0)),
    ..Limits::DEFAULT
};

/// ダブステップらしい音 (docs/sound_design.md「ダブステップ」): ドロップのキックはハーフタイム (1 拍目は毎小節、2・4 拍目の
/// 頭には無い)、3 拍目のスネア (clap のトラック) は毎小節で他の拍には無い。ビルドは 4 つ打ち (全拍にキック) のまま。
/// ウォブルベースのフィルタの LFO の周期は 1/4・1/4T・1/8・1/8T・1/16・1/16T・1/32 だけで、ドロップでは 2 種類以上を
/// 切り替え、3 連を含む。周期の切り替えはどれも前後の周期で割り切れる拍位置 (LFO の位相が飛ばない)。5 曲のドロップで
/// 3 連・1/16 以下がそれぞれ時間の 3 割以上、小節の途中 (半小節・1 拍) の切り替えがある。ヴァースのウォブルは
/// 1/4・1/4T・1/8 だけで、時間で平均した周期はドロップの 1.5 倍以上 (ドロップで速くなる)。
/// ウォブル・リードの 4 kHz 以上は全体の -12 dB 以下 (中高域を刺さらせない)
#[test]
fn melodicdubstep_sound() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    let mut share: BTreeMap<i32, f64> = BTreeMap::new();
    let mut unit: BTreeMap<&str, usize> = BTreeMap::new();
    let mut vshare: BTreeMap<i32, f64> = BTreeMap::new();
    for &seed in &SEEDS {
        let s = generate(Genre::MelodicDubstep, seed, &Options::default());
        // 後半を 4 つ打ちにしたドロップ (仕様 5。`melodicdubstep_spec`) は除く
        let four = four_drops(&s);
        let half = |x: &crate::score::Section| x.kind == K::Drop && !four.contains(&x.at);
        let (kick, n) = beat_hist_where(&s, "kick", half);
        if kick.get(&0) != Some(&n) || kick.contains_key(&4) || kick.contains_key(&12) {
            bad.push(format!("{seed}: ドロップのキック {kick:?} / {n} 小節"));
        }
        let (snare, n) = beat_hist_where(&s, "clap", half);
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
    for pat in crate::compose::genre::melodicdubstep::DROP_RATES {
        let segs = crate::compose::genre::melodicdubstep::segments(pat);
        if segs.iter().map(|x| x.0).sum::<f32>() != 16.0 {
            bad.push(format!("{pat}: 4 小節でない"));
        }
    }
    let s = generate(Genre::MelodicDubstep, SEEDS[0], &Options::default());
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
/// セットアップ 8 小節と 8 小節単位のセクション (雛形の 4 小節のビルドは 4)。他ジャンル用のハーフタイムの演出 (ドロップの half time・アウトロの half time)
/// は使わない。ドロップのベースはウォブルのパターン、最後のドロップ (宣言で主旋律を抜く区間を除く) にリード・和音の壁 (`wall`)・パッド・サブが揃う。
/// ジャングル・ダブの要素: どの曲もドロップにスネアのゴーストノート、ブレイクビーツ風のフィル・ボンゴは 15 曲以上、
/// コードの飛ばし (ヴァースの鍵盤) は 10 曲以上、確率で入る要素 (密な刻み・シャッフル・スカンク・サイレン・リース) は 2 曲以上。
/// 曲構造 (docs/structure.md 3.13): ヴァースのベースは呼びかけと応答のウォブル (`dub_wob_call*`、深さ 2 oct 未満) で
/// 15 曲以上に鳴り、16 小節のドロップは前半と後半でベースの型が違う
#[test]
fn melodicdubstep_shape() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let mut minor = 0;
    let mut seen: BTreeMap<&str, u64> = BTreeMap::new();
    let n = 20;
    for seed in 1..=n {
        let s = generate(Genre::MelodicDubstep, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(136.0..=144.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        minor += (s.key[0].scale.semis(2) == 3) as u64;
        if s.key.len() != 1 {
            bad.push(format!("{seed}: 転調 {}", s.key.len() - 1));
        }
        // 4 小節のビルド (雛形の宣言。docs/genres/melodic-dubstep.md 5 章) は 4 の倍数
        let unit = if tpl_four(Genre::MelodicDubstep) {
            4
        } else {
            8
        };
        if s.sections[0].bars != 8 || s.sections.iter().any(|x| x.bars % unit != 0) {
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
            .any(|x| x.clip.starts_with("dub_throw_mix"));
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
        // 最後のドロップの区間のうち、雛形の宣言で主旋律を抜く区間 (「全開 → ヘビー・スイッチ」の後半) は除く
        let p = plan_for(Genre::MelodicDubstep.def(), seed, &Options::default());
        let last = (0..s.sections.len())
            .rev()
            .find(|&i| {
                s.sections[i].kind == SectionKind::Drop
                    && !tpl_cuts(&p, i, crate::compose::form::Role::Lead)
            })
            .map(|i| &s.sections[i])
            .unwrap();
        for t in ["lead", "wall", "pad", "sub"] {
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
    // 確率で入る要素は 20 曲のうち 2 曲以上 (フィル・ボンゴはほぼ毎曲、飛ばしは半分以上)
    println!("{seen:?}");
    for (k, &c) in &seen {
        let lo = match *k {
            "フィル" | "ボンゴ" | "ヴァースのウォブル" => 15,
            // 鍵盤の和音はドロップに置かなくなった (スーパーソーの壁。docs/genres/melodic-dubstep.md 2.2) ので、
            // 飛ばしはヴァースの鍵盤だけ (20 曲中 12 曲)
            "飛ばし" => 10,
            _ => 2,
        };
        if c < lo {
            bad.push(format!("{k} {c} / {n} 曲"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ダブステップのベースを主役に (docs/sound_design.md「ダブステップ」の「ベースを主役に」、12 曲): ドロップのウォブルの
/// 深さは 3 oct 以上。どのドロップにも応答のベース (`bass2` か、トーキングベースの `talk`) の音があり、応答の音がある拍ではウォブルの入力ゲインを
/// 閉じている。2 回目以降のドロップの応答の型 (小節の中の応答の頭の拍の組) は直前のドロップと違う。どのドロップにも
/// ベースだけの場面 (主旋律 lead の入力ゲインを 1 小節以上閉じる) があり、ドロップの頭からの位置は曲によって 3 通り以上。
/// ドロップの中で入力ゲインを閉じる演出 (`dub_mute_*`) はサブに掛けず、サブはドロップのどの小節でも鳴っている
/// (打楽器を閉じる拍でも直接音が全部止まることは無い)
#[test]
fn melodicdubstep_bass_lead() {
    use crate::score::SectionKind;
    let mut bad = vec![];
    let mut spots = BTreeSet::new();
    for seed in 1..=12 {
        let s = generate(Genre::MelodicDubstep, seed, &Options::default());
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
        let resp: Vec<stats::Ev> = ["bass2", "talk"]
            .iter()
            .filter(|n| track(n).is_some())
            .flat_map(|n| stats::expand(&s, n))
            .collect();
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

/// 本場との照合で数える値 (曲の平均。docs/genres/melodic-dubstep.md 1.2 の表)
#[derive(Debug, Default, Clone, Copy)]
struct Src {
    bpm: f64,
    /// テンポの変化 (譜面のテンポの数 − 1)。ハーフタイムをテンポで作っていないこと
    tempo_changes: f64,
    minor: f64,
    drops: f64,
    drop_bars: f64,
    /// 最初のドロップの前の小節
    first_drop: f64,
    /// 前半 8 小節に主題 (`lead`) があるドロップの割合・ドロップの主題の音数 / 小節・前半の繰り返しの長さ (小節)・音程の種類
    lead_head: f64,
    lead_npb: f64,
    lead_loop: f64,
    lead_pcs: f64,
    /// ドロップのキックの数 / 小節・そのうち 2・4 拍目の頭 (4 つ打ちの位置)・クラップのうち 3 拍目
    kick_pb: f64,
    kick_24: f64,
    clap_3: f64,
    /// ハットのシャッフルがある曲
    shuffle: f64,
    /// ドロップの和音の壁 (`wall`) の鳴る拍 / 小節・声部・パッドが鳴る小節の割合
    chord_beats: f64,
    voices: f64,
    pad: f64,
    /// 壁の 1 発の長さ (拍)・壁が鳴る小節の割合・鍵盤のまばらな和音 (`chords`) の鳴る拍 / 小節 (いずれもドロップ)
    wall_len: f64,
    wall_bars: f64,
    keys_beats: f64,
    /// 曲あたりのブレイク・アルペジオの音
    breaks: f64,
    arp: f64,
}

/// 1 曲の [`Src`]
fn src_row(s: &crate::score::Score) -> Src {
    use super::minimal_techno::loop_len;
    use crate::score::SectionKind as K;
    // 構成の雛形のドロップ 2 のグロウル主体の前半 (主旋律・和音の壁・パッドを抜いた区間。docs/genres/melodic-dubstep.md 4 章) は、
    // メロディックなドロップの値に数えない (「ヘビー・スイッチ → 全開」は行の 1 つ目、逆の「全開 → ヘビー・スイッチ」は 2 つ目のセクション)
    let heavy = |i: usize| {
        let x = &s.sections[i];
        let first = i == 0 || s.sections[i - 1].label != x.label;
        (x.label.contains("ヘビー・スイッチ →") && first)
            || (x.label.contains("→ ヘビー・スイッチ") && !first)
    };
    let drops: Vec<&crate::score::Section> = s
        .sections
        .iter()
        .enumerate()
        .filter(|&(i, x)| x.kind == K::Drop && !x.name.contains("fake") && !heavy(i))
        .map(|x| x.1)
        .collect();
    let span =
        |x: &crate::score::Section| ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
    let in_drop = |b: f64| {
        drops.iter().any(|x| {
            let (a, e) = span(x);
            a <= b + 1e-9 && b < e - 1e-9
        })
    };
    let db: f64 = drops.iter().map(|x| x.bars as f64).sum::<f64>().max(1.0);
    let nd = (drops.len() as f64).max(1.0);
    let lead = stats::expand(s, "lead");
    let mut v = Src::default();
    for x in &drops {
        let bars = x.bars.min(8);
        let a = span(x).0;
        let ev: Vec<&stats::Ev> = lead
            .iter()
            .filter(|e| e.beat >= a - 1e-6 && e.beat < a + bars as f64 * 4.0 - 1e-6)
            .collect();
        v.lead_head += (ev.len() as f64 / bars as f64 > 0.5) as u32 as f64 / nd;
        v.lead_loop += loop_len(&ev, a, bars) / nd;
        v.lead_pcs += ev
            .iter()
            .map(|e| e.midi.rem_euclid(12))
            .collect::<BTreeSet<_>>()
            .len() as f64
            / nd;
    }
    v.lead_npb = lead.iter().filter(|e| in_drop(e.beat)).count() as f64 / db;
    // ハーフタイムの数え方は、後半を 4 つ打ちにしたドロップ (仕様 5) を除く
    let four: Vec<(f64, f64)> = {
        let at = four_drops(s);
        s.sections
            .iter()
            .filter(|x| at.contains(&x.at))
            .map(|x| ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0))
            .collect()
    };
    let in_half = |b: f64| in_drop(b) && !four.iter().any(|r| (r.0..r.1).contains(&b));
    let kicks: Vec<f64> = stats::kick_beats(s)
        .into_iter()
        .filter(|&b| in_half(b))
        .collect();
    let on = |b: f64, r: f64| (b.rem_euclid(4.0) - r).abs() < 1e-6;
    let hb = db - four.iter().map(|r| r.1 - r.0).sum::<f64>() / 4.0;
    v.kick_pb = kicks.len() as f64 / hb.max(1.0);
    v.kick_24 = kicks.iter().filter(|&&b| on(b, 1.0) || on(b, 3.0)).count() as f64
        / (kicks.len() as f64).max(1.0);
    let clap: Vec<f64> = stats::expand_hits(s, "clap")
        .into_iter()
        .filter(|e| in_half(e.beat))
        .map(|e| e.beat)
        .collect();
    v.clap_3 = clap.iter().filter(|&&b| on(b, 2.0)).count() as f64 / (clap.len() as f64).max(1.0);
    v.shuffle =
        s.tracks
            .iter()
            .find(|t| t.name == "hat")
            .is_some_and(|t| t.clips.iter().any(|c| c.clip.contains("shuf"))) as u32 as f64;
    let hits = |track: &str| -> Vec<(f64, f64, Vec<i32>)> {
        stats::chord_hits(s, track)
            .into_iter()
            .filter(|c| in_drop(c.0))
            .collect()
    };
    let ch = hits("wall");
    v.chord_beats = ch.iter().map(|c| c.1).sum::<f64>() / db;
    v.voices = ch.iter().map(|c| c.2.len() as f64).sum::<f64>() / (ch.len() as f64).max(1.0);
    v.wall_len = ch.iter().map(|c| c.1).sum::<f64>() / (ch.len() as f64).max(1.0);
    v.keys_beats = hits("chords").iter().map(|c| c.1).sum::<f64>() / db;
    let bars_with = |track: &str| {
        let ev = stats::expand(s, track);
        drops
            .iter()
            .flat_map(|x| (0..x.bars).map(move |i| span(x).0 + i as f64 * 4.0))
            .filter(|&a| ev.iter().any(|e| e.beat < a + 4.0 && a < e.beat + e.dur))
            .count() as f64
            / db
    };
    v.pad = bars_with("pad");
    v.wall_bars = bars_with("wall");
    v.bpm = s.tempo[0].bpm;
    v.tempo_changes = (s.tempo.len() - 1) as f64;
    v.minor = (s.key[0].scale.semis(2) == 3) as u32 as f64;
    v.drops = drops.len() as f64;
    v.drop_bars = db / nd;
    v.first_drop = drops.first().map_or(0.0, |x| (x.at - 1) as f64);
    v.breaks = s.sections.iter().filter(|x| x.kind == K::Break).count() as f64;
    v.arp = stats::expand(s, "arp").len() as f64;
    v
}

/// [`src_row`] の n 曲の平均
fn src_mean(g: Genre, n: u64) -> Src {
    let mut m = Src::default();
    let f = n as f64;
    for seed in 1..=n {
        let x = src_row(&generate(g, seed, &Options::default()));
        for (a, b) in [
            (&mut m.bpm, x.bpm),
            (&mut m.tempo_changes, x.tempo_changes),
            (&mut m.minor, x.minor),
            (&mut m.drops, x.drops),
            (&mut m.drop_bars, x.drop_bars),
            (&mut m.first_drop, x.first_drop),
            (&mut m.lead_head, x.lead_head),
            (&mut m.lead_npb, x.lead_npb),
            (&mut m.lead_loop, x.lead_loop),
            (&mut m.lead_pcs, x.lead_pcs),
            (&mut m.kick_pb, x.kick_pb),
            (&mut m.kick_24, x.kick_24),
            (&mut m.clap_3, x.clap_3),
            (&mut m.shuffle, x.shuffle),
            (&mut m.chord_beats, x.chord_beats),
            (&mut m.voices, x.voices),
            (&mut m.pad, x.pad),
            (&mut m.wall_len, x.wall_len),
            (&mut m.wall_bars, x.wall_bars),
            (&mut m.keys_beats, x.keys_beats),
            (&mut m.breaks, x.breaks),
            (&mut m.arp, x.arp),
        ] {
            *a += b / f;
        }
    }
    m
}

/// セクションの種類ごとの、4 つ打ち (キックが 4 拍とも頭にある) の小節の割合 (n 曲)。ハーフタイムの持ち方を数える
fn four_floor_share(g: Genre, n: u64) -> BTreeMap<String, f64> {
    let mut c: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for seed in 1..=n {
        let s = generate(g, seed, &Options::default());
        let kicks = stats::kick_beats(&s);
        for x in s.sections.iter().filter(|x| !x.name.contains("fake")) {
            for i in 0..x.bars {
                let a = (x.at - 1 + i) as f64 * 4.0;
                let four = (0..4).all(|k| kicks.iter().any(|&b| (b - a - k as f64).abs() < 1e-6));
                let e = c.entry(format!("{:?}", x.kind)).or_default();
                e.0 += four as u32 as f64;
                e.1 += 1.0;
            }
        }
    }
    c.into_iter().map(|(k, (a, b))| (k, a / b)).collect()
}

/// 本場との照合 (30 曲、同じ seed の future-bass・trap・big-room と同じ指標。docs/genres/melodic-dubstep.md 1 章):
/// テンポは 140 前後で曲の中で変えない (ハーフタイムはテンポではなくドラムの置き方: ドロップのキックは 2・4 拍目の頭に
/// ほぼ無く、クラップ / スネアは 3 拍目)。短調系が 7 割以上。最初のドロップは 16〜40 小節の後。ドロップは頭から長い
/// 主題が鳴る (メロディックの決め手。9 割以上のドロップで前半 8 小節に主題、繰り返しは 6 小節以上で big-room より長く、
/// 音程は 5 種以上)。ドロップに和音 (3 声以上) とパッド。ハットのシャッフルの曲は 3 割以下 (まっすぐが 8〜9 割。仕様 4)。
/// ブレイクが曲に 0.5 個以上。`--nocapture` で値と、セクションごとの 4 つ打ちの小節の割合を出す
#[test]
fn melodicdubstep_source() {
    let n = 30;
    let gs = [
        Genre::MelodicDubstep,
        Genre::FutureBass,
        Genre::Trap,
        Genre::Bigroom,
    ];
    let rows: Vec<Src> = gs.iter().map(|&g| src_mean(g, n)).collect();
    for (g, m) in gs.iter().zip(&rows) {
        println!("{g:?}: {m:.2?}");
    }
    println!(
        "4 つ打ちの小節の割合 (melodic-dubstep): {:.2?}",
        four_floor_share(Genre::MelodicDubstep, n)
    );
    let (d, tr, br) = (rows[0], rows[2], rows[3]);
    let checks = [
        (
            "テンポ",
            (138.0..=142.0).contains(&d.bpm) && d.tempo_changes == 0.0,
        ),
        ("短調系", d.minor >= 0.7),
        // 構成の雛形 (docs/genres/melodic-dubstep.md 4 章): セットアップ 8 + イントロ 8/16 + ヴァース 8/16 + ビルド 8/16
        // (以前の 16〜40 は本場の調べ [MD1] の「16 か 32 小節目の後」。並び・小節数は今回の回答を優先)
        ("最初のドロップまで", (32.0..=56.0).contains(&d.first_drop)),
        (
            "ドロップの頭の主題",
            d.lead_head >= 0.9
                && d.lead_loop >= 6.0
                && d.lead_loop > br.lead_loop
                && d.lead_pcs >= 5.0,
        ),
        (
            "ハーフタイム",
            d.kick_24 <= 0.05 && d.kick_24 < tr.kick_24 && d.kick_pb <= 3.0 && d.clap_3 >= 0.95,
        ),
        (
            "ドロップの和音とパッド",
            d.voices >= 3.0 && d.chord_beats > 0.0 && d.pad >= 0.9,
        ),
        // ユーザーの仕様 (docs/genres/melodic-dubstep.md 2.5): まっすぐが 8〜9 割 (2026-12-16 に「4 割以上」から。
        // 割合は melodicdubstep_spec が 100 曲で見る。ここは 30 曲の見本のぶれを見込んで 3 割以下)
        ("シャッフル", d.shuffle <= 0.3),
        ("ブレイク", d.breaks >= 0.5),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {rows:?}");
}

/// 後半を 4 つ打ちにしたドロップ (2 つ続くドロップの 2 つ目で、半分以上の小節でキックが 4 拍とも頭にある) の開始小節
fn four_drops(s: &crate::score::Score) -> BTreeSet<u32> {
    use crate::score::SectionKind as K;
    let kicks = stats::kick_beats(s);
    // 後半 (2 つ続くドロップの 2 つ目は全体が 4 つ打ちなので、後半を見れば足りる) の小節の半分以上が 4 つ打ちのドロップ
    s.sections
        .iter()
        .filter(|x| x.kind == K::Drop)
        .filter(|x| {
            let half = x.bars / 2..x.bars;
            let four = half
                .clone()
                .filter(|i| {
                    let a = (x.at - 1 + i) as f64 * 4.0;
                    (0..4).all(|k| kicks.iter().any(|&b| (b - a - k as f64).abs() < 1e-6))
                })
                .count();
            four * 2 >= half.len()
        })
        .map(|x| x.at)
        .collect()
}

/// どれかのドロップの頭 4 小節の和音 (小節の頭の度数) が vi–IV–I–V の循環か (短調は平行調の長調から見た同じ和音
/// i–VI–III–VII。回転も同じ循環に数える)
fn emo_loop(s: &crate::score::Score) -> bool {
    use crate::score::SectionKind as K;
    let target: [i32; 4] = if s.key[0].scale.semis(2) == 3 {
        [1, 6, 3, 7]
    } else {
        [6, 4, 1, 5]
    };
    s.sections.iter().filter(|x| x.kind == K::Drop).any(|x| {
        let Some(c) = s.chords.iter().rfind(|c| c.at <= x.at) else {
            return false;
        };
        let off = (x.at - c.at) as usize;
        let d: Vec<i32> = (0..4)
            .filter_map(|i| {
                c.prog
                    .0
                    .get(off + i)
                    .and_then(|b| b.first())
                    .map(|ch| ch.degree)
            })
            .collect();
        d.len() == 4 && (0..4).any(|r| (0..4).all(|i| d[i] == target[(i + r) % 4]))
    })
}

/// ユーザーの仕様 (回答 5 通目。docs/genres/melodic-dubstep.md 2 章) の固定 (30 曲。`--nocapture` で値を出す)。
/// 1. ドロップの和音: スーパーソー (`wall`) の 4 声以上の和音を白玉 (1 発 4 拍以上) で、ドロップの 9 割以上の小節で
///    鳴らし続ける。鍵盤のまばらな和音 (`chords`) はドロップに置かない。壁には大きめのホールを掛け、その後ろでキックと
///    スネアで強くダッキングする (回答 6)
/// 2. ブレイクのアルペジオ (`arp`、ピアノかギター風のプラック): 75〜95 % の曲にあり、その曲ではブレイクのある曲のブレイクと、
///    どれかのドロップの直前 4 小節で鳴り、ドロップでは鳴らない
/// 3. 平行長調との間を往復する進行 (vi–IV–I–V の繰り返し) のドロップがある曲が 2 曲以上 (候補に足した。直す前は 0)
/// 4. ハットのシャッフル (`dub_hat_shuf`) の曲は 100 曲で 8〜22 % (まっすぐが 8〜9 割)
/// 5. ドロップの後半 (2 つ続くドロップの 2 つ目、17 小節目から) を 4 つ打ちにする曲が 100 曲で 15〜35 %、2 つ続く
///    ドロップの無い曲で 16 小節のドロップの 9 小節目から 4 つ打ちにする曲が 5〜16 % (回答 6)。その区間のクラップは 2・4 拍目 (ほかのドロップのハーフタイムは `melodicdubstep_sound`・`melodicdubstep_source` が見る)
#[test]
fn melodicdubstep_spec() {
    use crate::score::SectionKind as K;
    let n = 30;
    let mut bad = vec![];
    let mut arp_songs = 0;
    let mut presets: BTreeMap<String, u32> = BTreeMap::new();
    for seed in 1..=n {
        let s = generate(Genre::MelodicDubstep, seed, &Options::default());
        if synth_name(&s, "wall").as_deref() != Some("Supersaw") {
            bad.push(format!("{seed}: wall が {:?}", synth_name(&s, "wall")));
        }
        // 回答 6: 壁に大きめのホール (size 0.75 以上) を掛け、その後ろでキックとスネア (clap) で強く (0.5 以上) ダッキングする
        {
            use crate::fx::FxSpec;
            let fx = &s.tracks.iter().find(|t| t.name == "wall").unwrap().fx;
            let rev = fx
                .iter()
                .position(|f| matches!(f, FxSpec::Reverb(r) if r.size >= 0.75));
            let duck_after = |src: &str| {
                fx.iter().enumerate().any(|(i, f)| {
                    matches!(f, FxSpec::Duck(d) if d.source == src && d.depth >= 0.5)
                        && rev.is_some_and(|r| r < i)
                })
            };
            if !(duck_after("kick") && duck_after("clap")) {
                bad.push(format!("{seed}: 壁のホールとダッキング {fx:?}"));
            }
        }
        let arp = stats::expand(&s, "arp");
        if arp.is_empty() {
            continue;
        }
        arp_songs += 1;
        *presets
            .entry(synth_name(&s, "arp").unwrap_or_default())
            .or_default() += 1;
        let span =
            |x: &crate::score::Section| ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        let any_in = |a: f64, e: f64| arp.iter().any(|x| x.beat >= a - 1e-6 && x.beat < e - 1e-6);
        let drops: Vec<_> = s.sections.iter().filter(|x| x.kind == K::Drop).collect();
        if drops.iter().any(|x| {
            let (a, e) = span(x);
            any_in(a, e)
        }) {
            bad.push(format!("{seed}: ドロップにアルペジオ"));
        }
        if !drops.iter().any(|x| {
            let a = span(x).0;
            any_in(a - 16.0, a)
        }) {
            bad.push(format!("{seed}: ドロップの直前にアルペジオが無い"));
        }
        for x in s.sections.iter().filter(|x| x.kind == K::Break) {
            let (a, e) = span(x);
            if !any_in(a, e) {
                bad.push(format!("{seed}: ブレイク {} にアルペジオが無い", x.at));
            }
        }
    }
    println!("アルペジオ {arp_songs} / {n} 曲 {presets:?}");
    let emo = (1..=n)
        .filter(|&seed| emo_loop(&generate(Genre::MelodicDubstep, seed, &Options::default())))
        .count() as u64;
    println!("平行調と行き来する進行 (vi–IV–I–V の循環) のドロップがある曲 {emo} / {n}");
    if emo < 2 {
        bad.push(format!("平行調と行き来する進行 {emo} / {n} 曲"));
    }
    if !(n * 75..=n * 95).contains(&(arp_songs * 100)) {
        bad.push(format!("アルペジオ {arp_songs} / {n} 曲"));
    }
    let d = src_mean(Genre::MelodicDubstep, n);
    println!("{d:.2?}");
    let checks = [(
        "ドロップのスーパーソーの壁",
        d.voices >= 3.99 && d.wall_len >= 3.99 && d.wall_bars >= 0.9 && d.keys_beats == 0.0,
    )];
    // シャッフルは曲ごとの確率なので 100 曲で数える (30 曲だと見本のぶれが大きい: seed 1〜30 は 8 曲)
    // 5. ドロップの後半 (2 つ続くドロップの 2 つ目) を 4 つ打ちにする曲 (100 曲で 15〜35 %)。2 つ続くドロップの無い曲で
    //    16 小節のドロップの 9 小節目から 4 つ打ちにする曲 (回答 6。100 曲で 5〜16 %)。その区間はクラップが 2・4 拍目
    let (mut doubles, mut fours, mut halves) = (0, 0, 0);
    for seed in 1..=100 {
        let s = generate(Genre::MelodicDubstep, seed, &Options::default());
        let double = s
            .sections
            .windows(2)
            .any(|w| w[0].kind == K::Drop && w[1].kind == K::Drop);
        doubles += double as u32;
        let four = four_drops(&s);
        if !four.is_empty() {
            if double {
                fours += 1;
            } else {
                halves += 1;
            }
        }
        // 4 つ打ちにした区間 (2 つ続くドロップの 2 つ目は全体、それ以外は後半) の小節ごとのクラップ
        let clap = stats::expand_hits(&s, "clap");
        for x in s.sections.iter().filter(|x| four.contains(&x.at)) {
            let from = if double { 0 } else { x.bars / 2 };
            let (mut ok, mut n) = (0, 0);
            for i in from..x.bars {
                let a = (x.at - 1 + i) as f64 * 4.0;
                let hit = |b: f64| clap.iter().any(|e| (e.beat - a - b).abs() < 1e-6);
                n += 1;
                ok += (hit(1.0) && hit(3.0)) as u32;
            }
            if ok + 2 < n {
                bad.push(format!(
                    "{seed}: 4 つ打ちのドロップ {} のクラップが 2・4 拍目 {ok} / {n} 小節",
                    x.at
                ));
            }
            // 1 つだけのドロップは前半がハーフタイム (9 小節目からの切り替え)
            if !double {
                let kicks = stats::kick_beats(&s);
                let a = (x.at - 1) as f64 * 4.0;
                if kicks.iter().any(|&b| (b - a - 1.0).abs() < 1e-6) {
                    bad.push(format!("{seed}: ドロップ {} の前半が 4 つ打ち", x.at));
                }
            }
        }
    }
    println!(
        "2 つ続くドロップの曲 {doubles} / 100、その後半を 4 つ打ちにした曲 {fours} / 100、1 つのドロップの 9 小節目から 4 つ打ちにした曲 {halves} / 100"
    );
    if !(15..=35).contains(&fours) {
        bad.push(format!("後半を 4 つ打ちにした曲 {fours} / 100"));
    }
    if !(5..=16).contains(&halves) {
        bad.push(format!(
            "1 つのドロップの 9 小節目から 4 つ打ちにした曲 {halves} / 100"
        ));
    }
    let shuf = src_mean(Genre::MelodicDubstep, 100).shuffle;
    println!("ハットのシャッフルの曲 {shuf:.2} (100 曲)");
    if !(0.08..=0.22).contains(&shuf) {
        bad.push(format!(
            "ハットのシャッフルの曲 {shuf:.2} (まっすぐが 8〜9 割)"
        ));
    }
    bad.extend(checks.iter().filter(|c| !c.1).map(|c| c.0.to_string()));
    assert!(bad.is_empty(), "{bad:?}: {d:?}");
}
