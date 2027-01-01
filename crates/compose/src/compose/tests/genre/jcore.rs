//! jcore 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::leads_vary;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    minor_max: 0.7,
    ..Limits::DEFAULT
};

/// J-core らしい音と形 (20 曲、docs/genres.md「J-core」): 172〜180 BPM、2:00〜5:00、セットアップ 8 小節と 8 小節単位の
/// セクション。音程のあるパートの主役 (bass・chords・arp・lead2) は fm4、リードも fm4 (鍵盤はピアノが主。2 章)。ブレイクがある曲が 7 割以上、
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
        if !(172.0..=180.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        // 4 小節は構成の雛形に 4 小節の行がある (ビルド) ときだけ (docs/form_per_genre.md 13 章)
        let four = tpl_four(Genre::JCore);
        // 曲頭のセットアップは 8 小節 (歌もの型は無し。`Trick::Setup(0)`)
        let setup = setup_len(Genre::JCore, seed);
        let head = s.sections[0].kind == crate::score::SectionKind::Setup;
        if head != (setup > 0)
            || (head && s.sections[0].bars != setup)
            || s.sections
                .iter()
                .any(|x| x.bars % 8 != 0 && !(four && x.bars == 4))
        {
            bad.push(format!("{seed}: セクションの長さ"));
        }
        brk += s.sections.iter().any(|x| x.kind == K::Break) as u64;
        for name in ["bass", "chords", "arp", "lead", "lead2"] {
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

/// J-core の FM の音色 (fm4。`jcore::fm_*` と候補の表 `BASS`・`CHORDS`・`BELLS`・`KEYS`): 高い音で基音より下に折り返す成分
/// (エイリアシング) の量と、1 音の RMS。単音 (A5・A6・A7、ベースは A1・A2・A3) を 0.5 秒描画し、ハン窓の DFT で
/// 20 Hz〜いちばん低い成分 (基音。ベースは 1 オクターブ下) の 0.9 倍の帯域のパワーの全体比を出す。
/// どの音色・音域でも -40 dB 以下、NaN 無し。候補の表の音色は、パートの刻み (ベル・マリンバは 16 分、ほかは 8 分) の
/// 1 小節の RMS の 3 音域の平均 (表の音量の倍率込み) が同じ表の先頭 (今までの音色) と ±1.5 dB 以内。`--nocapture` で表を出す。鍵盤 (`KEYS`) とリード (`LEADS`) の音量はここでは比べない: 表の倍率は実際の譜面のラウドネス (LUFS) で
/// 揃えていて、短いフレーズの RMS とは数 dB 食い違うので、`timbre_levels_matched` (±1.5 dB) に任せる
#[test]
fn jcore_fm_presets() {
    use crate::compose::genre::jcore::*;
    use crate::score::Score;
    type Make = fn() -> crate::score::Instrument;
    // (名前, 候補の表, 音域 (A3 からのオクターブ), 下端の倍率)
    let up = [2, 3, 4];
    let low = [-2, -1, 0];
    let brass: &[Cand] = &[(fm_brass, 1.0, 1.0)];
    let tables: [(&str, &[Cand], [i32; 3], f64); 6] = [
        ("bass", BASS, low, 0.5),
        ("chords", CHORDS, up, 1.0),
        ("bells", BELLS, up, 1.0),
        ("keys", KEYS, up, 1.0),
        ("lead", LEADS, up, 1.0),
        ("brass", brass, up, 1.0),
    ];
    let mut bad = vec![];
    let one = |inst: Make, oct: i32, notes: &str| {
        let y = format!(
            "title: t\ngenre: uplifting\nbars: 1\ntempo: [{{at: 1, bpm: 120}}]\n\
             key: [{{at: 1, root: A3, scale: minor}}]\nchords: [{{at: 1, prog: \"1\"}}]\n\
             clips:\n  c: {{ notes: \"{notes}\" }}\ntracks:\n  - name: p\n    volume: 0.25\n\
             \x20   inst: {{type: synth}}\n    clips: [{{clip: c, at: 1, octave: {oct}}}]\n\
             master: {{volume: 1.0}}\n"
        );
        let mut s = Score::from_yaml(&y).unwrap();
        s.tracks[0].inst = inst();
        crate::render(&s).unwrap().pcm
    };
    for (name, cands, octs, low) in tables {
        let notes = if name == "bells" {
            "1:16 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1"
        } else {
            "1:8 1 1 1 1 1 1 1"
        };
        let mut base = None;
        for (i, &(inst, _, gain)) in cands.iter().enumerate() {
            let mut row = format!("{name}[{i}]:");
            let mut sum = 0.0;
            for oct in octs {
                let midi = 57 + 12 * oct;
                let pcm = one(inst, oct, "1:1");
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
                let ph = one(inst, oct, notes);
                let rms = rms_db(&ph[..96000.min(ph.len())]);
                sum += rms;
                // 2 kHz より上の割合 (帯域の目安。表に出すだけ)
                let mono: Vec<f32> = ph.chunks(2).map(|f| f[0]).collect();
                let lo = super::super::sound::rms_lin(&lowpass(&mono, 2000.0)).powi(2);
                let hi = 10.0
                    * (1.0 - lo / super::super::sound::rms_lin(&mono).powi(2).max(1e-20))
                        .max(1e-9)
                        .log10();
                row += &format!(" MIDI {midi} 折り返し {alias:.1} dB RMS {rms:.1} >2k {hi:.1} /");
                // 折り返しは fm4 だけ見る (鍵盤のピアノは既存のシンセと物理モデル)
                let fm4 =
                    matches!(inst(), crate::score::Instrument::Plugin(p) if p.kind.name() == "fm4");
                if (fm4 && alias > -40.0) || pcm.iter().any(|v| !v.is_finite()) {
                    bad.push(format!("{name}[{i}] MIDI {midi}: {alias:.1} dB"));
                }
            }
            let avg = sum / 3.0 + 20.0 * (gain as f64).log10();
            let b = *base.get_or_insert(avg);
            println!(
                "{row} 平均 (倍率込み) {avg:.1} dB (先頭との差 {:+.1})",
                avg - b
            );
            if !["keys", "lead"].contains(&name) && (avg - b).abs() > 1.5 {
                bad.push(format!("{name}[{i}]: 先頭との音量の差 {:+.1} dB", avg - b));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// fm4 の共有の音色 (j-core の音色と同じ置き場) のうち issue #30 の 4 番のもの (`compose::parts::fm`、まだジャンルに割り当てていない): 単音を 3 音域で描画し、
/// NaN 無し・ピーク 0.02〜0.95 (無音でなく、割れない)、パンを使う音色は左右が違う。`--nocapture` で表 (RMS・帯域・重心・-20 dB まで・
/// 左右の相関) を出す (ベースは A1・A2・A3、ほかは A3・A4・A5。4 分の 1 音、120 BPM)
#[test]
fn fm4_shared_voices() {
    use ibgm_compose_std::compose::parts::fm::*;
    type Make = fn() -> crate::score::Instrument;
    let voices: [(&str, Make, [i32; 3], bool); 5] = [
        ("fm_donk_bass", fm_donk_bass, [-2, -1, 0], false),
        ("fm_deep_pluck", fm_deep_pluck, [0, 1, 2], true),
        ("fm_crystal_bell", fm_crystal_bell, [0, 1, 2], true),
        ("fm_hard_lead", fm_hard_lead, [0, 1, 2], true),
        ("fm_metallic_stab", fm_metallic_stab, [0, 1, 2], true),
    ];
    let mut bad = vec![];
    println!(
        "| 音色 | 音域 | RMS | 帯域 <120/500/2k/8k/> (dB) | 重心 Hz | -20 dB (秒) | 左右の相関 |"
    );
    println!("|---|---|---|---|---|---|---|");
    for (name, make, octs, wide) in voices {
        for oct in octs {
            let y = format!(
                "title: t\ngenre: uplifting\nbars: 2\ntempo: [{{at: 1, bpm: 120}}]\n\
                 key: [{{at: 1, root: A3, scale: minor}}]\nchords: [{{at: 1, prog: \"1\"}}]\n\
                 clips:\n  c: {{ notes: \"1:4\" }}\ntracks:\n  - name: p\n    volume: 0.25\n\
                 \x20   inst: {{type: synth}}\n    clips: [{{clip: c, at: 1, octave: {oct}}}]\n\
                 master: {{volume: 1.0}}\n"
            );
            let mut s = crate::score::Score::from_yaml(&y).unwrap();
            s.tracks[0].inst = make();
            let pcm = crate::render(&s).unwrap().pcm;
            let m = measure(&pcm);
            let centers = [60.0f64, 250.0, 1000.0, 4000.0, 12000.0];
            let w: Vec<f64> = m.bands.iter().map(|d| 10f64.powf(d / 10.0)).collect();
            let c = 2f64.powf(
                w.iter()
                    .zip(centers)
                    .map(|(w, c)| w * c.log2())
                    .sum::<f64>()
                    / w.iter().sum::<f64>().max(1e-12),
            );
            let fr: Vec<f64> = pcm
                .chunks(960)
                .map(|c| c.iter().map(|v| (*v as f64).powi(2)).sum::<f64>())
                .collect();
            let (pi, pk) = fr
                .iter()
                .enumerate()
                .fold((0, 0.0), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
            let t20 = fr[pi..]
                .iter()
                .position(|v| *v < pk * 0.01)
                .unwrap_or(fr.len() - pi);
            let (mut lr, mut ll, mut rr) = (0.0, 0.0, 0.0);
            for f in pcm.chunks(2) {
                let (l, r) = (f[0] as f64, f[1] as f64);
                lr += l * r;
                ll += l * l;
                rr += r * r;
            }
            let corr = lr / (ll * rr).sqrt().max(1e-20);
            let peak = pcm.iter().fold(0f32, |a, v| a.max(v.abs()));
            println!(
                "| {name} | A{} | {:.1} | {:.0} / {:.0} / {:.0} / {:.0} / {:.0} | {c:.0} | {:.2} | {corr:.2} |",
                3 + oct,
                m.rms_db,
                m.bands[0],
                m.bands[1],
                m.bands[2],
                m.bands[3],
                m.bands[4],
                t20 as f64 * 0.01
            );
            if pcm.iter().any(|v| !v.is_finite()) || !(0.02..=0.95).contains(&peak) {
                bad.push(format!(
                    "{name} A{}: peak {peak} RMS {:.1}",
                    3 + oct,
                    m.rms_db
                ));
            }
            if wide && corr > 0.999 {
                bad.push(format!("{name} A{}: 左右が同じ ({corr:.4})", 3 + oct));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// J-core の高域のパッド・ロングトーンの候補 (`jcore::PAD2`・`VOX`、既存のシンセのパッド): 和音の全音符 (pad2) / 4 分の上下
/// (vox) の RMS が、表の音量の倍率込みで先頭と ±1.5 dB 以内
#[test]
fn jcore_pad_candidates() {
    use crate::compose::genre::jcore::{PAD2, VOX};
    let mut bad = vec![];
    for (name, table, clip) in [
        ("pad2", PAD2, "{ notes: \"[1 3 5]:1 | [1 3 5]:1\" }"),
        ("vox", VOX, "{ notes: \"1:4 3 5 8 | 5:2 3:2\" }"),
    ] {
        let mut base = None;
        for &(p, gain) in table {
            let pn = serde_saphyr::to_string(&p).unwrap().trim().to_string();
            let inst = format!("{{type: synth, preset: {pn}}}");
            let r =
                rms_db(&render_one(&inst, clip, "1", "none", 3).pcm) + 20.0 * (gain as f64).log10();
            let b = *base.get_or_insert(r);
            println!("{name} {pn}: {r:.1} dB (先頭との差 {:+.1})", r - b);
            if (r - b).abs() > 1.5 {
                bad.push(format!("{name} {pn}: {:+.1} dB", r - b));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// J-core のドラムの型 (50 曲): キットは gabber か break だけ (bigroom と共有しない)。ブレイクビーツの曲 (キット break・併用) は
/// ブレイクのスネア `brk` とシンコペーションのキック `jc_brk_kick*` があり、ガバキックだけの曲には無い。3 つの型がどれも 2 割以上。
/// ガバキックは尾が長く (120 Hz 未満が -20 dB まで 250 ms 以上)、ブレイクのキックは短い (250 ms 未満)。
/// 同じ seed で 2 回作ると同じ譜面
#[test]
fn jcore_drums() {
    use super::super::sound::{kick_feats, kick_hit};
    use crate::score::Instrument;
    use crate::synth::DrumKit;
    let n = 50;
    let mut bad = vec![];
    // [ガバのみ, ブレイクビーツ, 併用]
    let mut count = [0; 3];
    for seed in 1..=n {
        let s = generate(Genre::JCore, seed, &Options::default());
        if s != generate(Genre::JCore, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let kit = s
            .tracks
            .iter()
            .find(|t| t.name == "kick")
            .and_then(|t| match &t.inst {
                Instrument::Drum(d) => Some(d.kit),
                _ => None,
            });
        let brk = s.tracks.iter().any(|t| t.name == "brk");
        let syncop = s
            .tracks
            .iter()
            .filter(|t| t.name == "kick")
            .flat_map(|t| &t.clips)
            .any(|c| c.clip.starts_with("jc_brk_kick"));
        // 雛形の型 2 (クラブ寄り) にはキックの鳴る谷 (ヴァース) が無く、ブレイクビーツのキックを置く所が無い (サビのキックは
        // 4 つ打ち)。宣言にヴァースの行の無い曲はブレイクのキットだけで型「ブレイクビーツ」とみなす (docs/genres/j-core.md 4 章)
        let no_verse = plan_for(Genre::JCore.def(), seed, &Options::default())
            .secs
            .iter()
            .all(|x| x.part != Part::Verse);
        let i = match (kit, brk && syncop) {
            (Some(DrumKit::Gabber), false) => 0,
            (Some(DrumKit::Break), true) => 1,
            (Some(DrumKit::Break), false) if no_verse && brk => 1,
            (Some(DrumKit::Gabber), true) => 2,
            x => {
                bad.push(format!("{seed}: キット {:?}、ブレイクビーツ {}", x.0, x.1));
                continue;
            }
        };
        count[i] += 1;
        for t in &s.tracks {
            if let Instrument::Drum(d) = &t.inst
                && d.kit == DrumKit::Bigroom
            {
                bad.push(format!("{seed}: {} がキット bigroom", t.name));
            }
        }
        if seed <= 8 {
            let k = kick_feats(&kick_hit(Genre::JCore, seed, 0));
            println!("{seed} {:?}: 余韻 {:.0} ms", kit.unwrap(), k.low_t20);
            if (i == 1) != (k.low_t20 < 250.0) {
                bad.push(format!("{seed}: キックの余韻 {:.0} ms", k.low_t20));
            }
        }
    }
    println!(
        "ガバのみ {} / ブレイクビーツ {} / 併用 {}",
        count[0], count[1], count[2]
    );
    if count.iter().any(|&c| c * 5 < n) {
        bad.push(format!("型の割合 {count:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合 (docs/genres/j-core.md 1 章、30 曲。happy-hardcore・uk-hardcore・gabber と同じ指標 (`happy_hardcore::Source`) と
/// テンポ)。`--nocapture` で表を出す
#[test]
fn jcore_source() {
    use super::happy_hardcore::Source;
    let gs = [
        Genre::JCore,
        Genre::HappyHardcore,
        Genre::UkHardcore,
        Genre::Gabber,
    ];
    use crate::score::SectionKind as K;
    let mut ms = vec![];
    let mut bpms = vec![];
    let mut loops = vec![];
    for g in gs {
        let mut m = Source::default();
        let (mut bpm, mut secs, mut lp) = (vec![], vec![], vec![]);
        for seed in 1..=30 {
            let s = generate(g, seed, &Options::default());
            bpm.push(s.tempo[0].bpm);
            secs.push(s.bars as f64 * 240.0 / s.tempo[0].bpm);
            let lead = crate::compose::stats::expand(&s, "lead");
            for x in s.sections.iter().filter(|x| x.kind == K::Drop) {
                let a = (x.at - 1) as f64 * 4.0;
                let ev: Vec<_> = lead
                    .iter()
                    .filter(|e| e.beat >= a && e.beat < a + x.bars as f64 * 4.0)
                    .collect();
                if !ev.is_empty() {
                    lp.push(super::tech_house::loop_len(&ev, a, x.bars));
                }
            }
            m.add(&s);
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
        println!(
            "{g:?}: BPM 平均 {:.1} (最小 {:.0} 最大 {:.0}) | 曲 {:.0} 秒 | サビの主旋律の繰り返し {:.1} 小節 | {}",
            mean(&bpm),
            bpm.iter().cloned().fold(f64::MAX, f64::min),
            bpm.iter().cloned().fold(0.0, f64::max),
            mean(&secs),
            mean(&lp),
            m.row("")
        );
        ms.push(m);
        bpms.push(mean(&bpm));
        loops.push(mean(&lp));
    }
    let f = Source::f;
    let jc = &ms[0];
    let mut bad = vec![];
    let checks = [
        (
            "テンポがハッピー・UK より速く、ガバより遅い",
            bpms[0] > bpms[1] && bpms[0] > bpms[2] && bpms[0] < bpms[3],
        ),
        ("テンポの平均 172〜178", (172.0..=178.0).contains(&bpms[0])),
        ("fm4", jc.fm_songs == jc.songs),
        // サビの主旋律にスーパーソーの層 (2 章、ユーザーの仕様。前は「無い」)
        ("スーパーソーの層", jc.saw_songs == jc.songs),
        (
            "ブレイクビーツの曲 5 割以上",
            f(jc.brk_songs, jc.songs) >= 0.5,
        ),
        // サビのキックは 4 つ打ち (後半はブレイクビーツの層つき。2 章、ユーザーの仕様。前は「4 つ打ちだけ 6 割以上」)
        (
            "サビの 4 つ打ち 9 割以上",
            f(jc.drop_pure + jc.drop_layer, jc.drop_bars) >= 0.9,
        ),
        (
            "サビの主旋律が忙しい (5 音 / 小節以上、ハッピー・UK より多い)",
            f(jc.lead_notes, jc.lead_bars) >= 5.0
                && f(jc.lead_notes, jc.lead_bars) > f(ms[1].lead_notes, ms[1].lead_bars)
                && f(jc.lead_notes, jc.lead_bars) > f(ms[2].lead_notes, ms[2].lead_bars),
        ),
        (
            "サビの主旋律が短いループでない (平均 8 小節以上)",
            loops[0] >= 8.0,
        ),
        (
            "ブレイクの鍵盤 7 割以上",
            f(jc.break_keys, jc.breaks) >= 0.7,
        ),
        (
            "ベースの拍の頭 2 割以下",
            f(jc.bass_on[0], jc.bass_on.iter().sum()) <= 0.2,
        ),
    ];
    for (name, ok) in checks {
        if !ok {
            bad.push(name.to_string());
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ユーザーの仕様 (回答 5 通目。docs/genres/j-core.md 2 章) の指標 (30 曲の合計)
#[derive(Default, Debug)]
struct Spec {
    songs: u32,
    /// サビの主旋律にスーパーソーの層 (`lead_wide`) が重なり、芯が fm4 の曲
    saw_fm: u32,
    /// ブレイク (鍵盤が鳴るもの) と、そのうち鍵盤が明るいピアノ (ハウスピアノ・グランドピアノ) のもの
    breaks: u32,
    break_piano: u32,
    /// 8 小節以上のブレイク (前半に鍵盤) のうち、後半が 16 分のピアノのアルペジオ (`keys_arp`) だけ (主題なし) のもの /
    /// 直後のビルドと、そのうちアルペジオが続くもの (回答 6 通目の 2)
    long_breaks: u32,
    arp_breaks: u32,
    builds: u32,
    arp_builds: u32,
    /// サビの小節 / キックが 4 つ打ちの小節 / シンコペーションのキック (`jc_brk_kick*`) の小節
    drop_bars: u32,
    drop_four: u32,
    drop_syncop: u32,
    /// サビの前半・後半の小節と、そのうちブレイクビーツの層 (`brk`)・ライドが鳴る小節
    early: u32,
    early_brk: u32,
    early_ride: u32,
    late: u32,
    late_brk: u32,
    late_ride: u32,
    /// サビの前半・後半でクラップ・閉じたハット (`hat`) が鳴る小節 (回答 6 通目の 1: 後半も残す)
    early_clap: u32,
    early_hat: u32,
    late_clap: u32,
    late_hat: u32,
    /// サビに王道進行・小室進行・カノン進行 (根音の 4 つの並び) がある曲
    prog: [u32; 3],
    prog_any: u32,
    /// サビの主旋律: 4 小節の句の数、語尾 (最後の音) へ 7 半音以上 / 1 オクターブ上へ跳ねる句、
    /// 16 分の 4 音以上の順次の駆け上がりがある 2 小節の単位 / 単位の数
    phrases: u32,
    end_leap: u32,
    end_oct: u32,
    /// 語尾に飾り (1 オクターブ上への跳躍か、最後の 4 音が 16 分の順次の上行) がある句
    end_flourish: u32,
    units: u32,
    runs: u32,
}

impl Spec {
    fn add(&mut self, s: &crate::score::Score) {
        use crate::score::{Instrument, SectionKind as K};
        use crate::synth::Preset;
        use std::collections::{HashMap, HashSet};
        self.songs += 1;
        let bar_of = |b: f64| (b / 4.0) as u32 + 1;
        let bars_of = |name: &str| -> HashSet<u32> {
            crate::compose::stats::expand(s, name)
                .iter()
                .map(|e| bar_of(e.beat))
                .collect()
        };
        let drops: Vec<_> = s.sections.iter().filter(|x| x.kind == K::Drop).collect();
        let in_drop = |b: u32| drops.iter().any(|x| (x.at..x.at + x.bars).contains(&b));
        let track = |n: &str| s.tracks.iter().find(|t| t.name == n);
        let wide = bars_of("lead_wide");
        let saw = track("lead_wide").is_some_and(
            |t| matches!(&t.inst, Instrument::Synth(x) if x.preset == Some(Preset::Supersaw)),
        );
        let fm = track("lead")
            .is_some_and(|t| matches!(&t.inst, Instrument::Plugin(p) if p.kind.name() == "fm4"));
        self.saw_fm += (saw && fm && wide.iter().any(|&b| in_drop(b))) as u32;
        let keys = bars_of("keys");
        let piano = track("keys").is_some_and(|t| {
            matches!(&t.inst, Instrument::Synth(x)
                if matches!(x.preset, Some(Preset::HousePiano | Preset::GrandPiano)))
                || matches!(&t.inst, Instrument::Plugin(x) if x.kind.name() == "piano")
        });
        let karp = bars_of("keys_arp");
        // アルペジオは鍵盤と同じ音色で、鍵盤より小さい (0.75 倍。鍵盤にエフェクトが足されて
        // 0.9 倍になる曲は 0.83 倍)。音色どうしの大きさは `timbre_levels_matched` が揃える
        if let (Some(k), Some(a)) = (track("keys"), track("keys_arp")) {
            assert!(
                a.volume <= 0.85 * k.volume,
                "keys_arp の音量 {} / keys {}",
                a.volume,
                k.volume
            );
        }
        for (i, x) in s.sections.iter().enumerate() {
            let h = x.at + x.bars / 2;
            if x.kind != K::Break || x.bars < 8 || !(x.at..h).any(|b| keys.contains(&b)) {
                continue;
            }
            self.long_breaks += 1;
            let late = h..x.at + x.bars;
            // 次のセクションが鍵盤の主題で始まる (雛形の型 1 の 間奏 → 落ちサビ) なら、最後の小節の鍵盤はその弱起
            let pickup = s
                .sections
                .get(i + 1)
                .is_some_and(|n| keys.contains(&n.at))
                .then_some(x.at + x.bars - 1);
            let arp = late
                .clone()
                .all(|b| karp.contains(&b) && (!keys.contains(&b) || pickup == Some(b)));
            self.arp_breaks += arp as u32;
            if let Some(n) = s.sections.get(i + 1).filter(|n| n.kind == K::Build) {
                self.builds += 1;
                self.arp_builds += (arp && (n.at..n.at + n.bars).all(|b| karp.contains(&b))) as u32;
            }
        }
        for x in s.sections.iter().filter(|x| x.kind == K::Break) {
            if (x.at..x.at + x.bars).any(|b| keys.contains(&b)) {
                self.breaks += 1;
                self.break_piano += piano as u32;
            }
        }
        let mut kicks: HashMap<u32, Vec<f64>> = Default::default();
        for e in crate::compose::stats::expand(s, "kick") {
            kicks.entry(bar_of(e.beat)).or_default().push(e.beat % 4.0);
        }
        let four = |bar: u32| {
            let k = kicks.get(&bar).map_or(&[][..], |v| v.as_slice());
            k.len() == 4 && k.iter().all(|b| b.fract() == 0.0)
        };
        let syncop: HashSet<u32> = s
            .tracks
            .iter()
            .filter(|t| t.name == "kick")
            .flat_map(|t| &t.clips)
            .filter(|c| c.clip.starts_with("jc_brk_kick"))
            .flat_map(|c| c.at.bar..c.at.bar + c.loops)
            .collect();
        let (brk, ride) = (bars_of("brk"), bars_of("ride"));
        let (clap, hat) = (bars_of("clap"), bars_of("hat"));
        let lead = crate::compose::stats::expand(s, "lead");
        let seq = crate::compose::stats::chord_seq(s);
        // 根音の 4 つの並び (長調 / 短調は平行調の長調と同じ並び。カノンは短調の主音から i–v–VI–III も):
        // 王道 IV–V–iii–vi、小室 vi–IV–V–I、カノン I–V–vi–iii
        let progs: [&[[i32; 4]]; 3] = [
            &[[5, 7, 4, 9], [8, 10, 7, 0]],
            &[[9, 5, 7, 0], [0, 8, 10, 3]],
            &[[0, 7, 9, 4], [3, 10, 0, 7], [0, 7, 8, 3]],
        ];
        let mut found = [false; 3];
        for x in &drops {
            let r = x.at..x.at + x.bars;
            self.drop_bars += x.bars;
            self.drop_four += r.clone().filter(|&b| four(b)).count() as u32;
            self.drop_syncop += r.clone().filter(|b| syncop.contains(b)).count() as u32;
            let h = x.at + x.bars / 2;
            for b in r.clone() {
                if b < h {
                    self.early += 1;
                    self.early_brk += brk.contains(&b) as u32;
                    self.early_ride += ride.contains(&b) as u32;
                    self.early_clap += clap.contains(&b) as u32;
                    self.early_hat += hat.contains(&b) as u32;
                } else {
                    self.late += 1;
                    self.late_brk += brk.contains(&b) as u32;
                    self.late_ride += ride.contains(&b) as u32;
                    self.late_clap += clap.contains(&b) as u32;
                    self.late_hat += hat.contains(&b) as u32;
                }
            }
            // 小節の頭のコードの根音の並び (同じ根音の続きは 1 つに。1 和音 2 小節の進行も拾い、小節の後半の
            // 経過和音 (副属和音など) は数えない)
            let mut roots: Vec<i32> = vec![];
            for b in r.clone() {
                let Some(c) = seq
                    .iter()
                    .find(|c| c.0 == b)
                    .or_else(|| seq.iter().rfind(|c| c.0 < b))
                else {
                    continue;
                };
                let x = c.1.rem_euclid(12);
                if roots.last() != Some(&x) {
                    roots.push(x);
                }
            }
            for (i, p) in progs.iter().enumerate() {
                found[i] |= roots.windows(4).any(|w| p.iter().any(|q| w == q));
            }
            // 主旋律の句
            let ev: Vec<_> = lead
                .iter()
                .filter(|e| r.contains(&bar_of(e.beat)))
                .collect();
            for g in r.clone().step_by(4) {
                let ph: Vec<_> = ev
                    .iter()
                    .filter(|e| (g..g + 4).contains(&bar_of(e.beat)))
                    .collect();
                if ph.len() < 2 {
                    continue;
                }
                self.phrases += 1;
                let d = ph[ph.len() - 1].midi - ph[ph.len() - 2].midi;
                self.end_leap += (d >= 7) as u32;
                self.end_oct += (d == 12) as u32;
                let run = ph.len() >= 4
                    && ph[ph.len() - 4..].windows(2).all(|w| {
                        (w[1].beat - w[0].beat - 0.25).abs() < 1e-6
                            && (1..=2).contains(&(w[1].midi - w[0].midi))
                    });
                self.end_flourish += (d == 12 || run) as u32;
            }
            for g in r.clone().step_by(2) {
                let u: Vec<_> = ev
                    .iter()
                    .filter(|e| (g..g + 2).contains(&bar_of(e.beat)))
                    .collect();
                if u.is_empty() {
                    continue;
                }
                self.units += 1;
                let mut run = 1;
                let mut best = 1;
                for w in u.windows(2) {
                    let (gap, d) = (w[1].beat - w[0].beat, w[1].midi - w[0].midi);
                    run = if (gap - 0.25).abs() < 1e-6 && (1..=2).contains(&d) {
                        run + 1
                    } else {
                        1
                    };
                    best = best.max(run);
                }
                self.runs += (best >= 4) as u32;
            }
        }
        for (i, f) in found.iter().enumerate() {
            self.prog[i] += *f as u32;
        }
        self.prog_any += found.iter().any(|&f| f) as u32;
    }
}

/// ユーザーの仕様 (回答 5 通目。docs/genres/j-core.md 2 章、30 曲): サビの主旋律はスーパーソーの層の上に fm4 の芯 (全曲)、
/// ブレイクの鍵盤は明るいピアノ (8 割以上)、サビのキックは 4 つ打ち (シンコペーションのキック 0、4 つ打ち 9 割以上)、
/// サビの後半にブレイクビーツの層とライド (後半の 8 割以上、前半 0)、王道・小室・カノン進行のどれかがサビにある曲 7 割以上。
/// 旋律の語尾の飾り (1 オクターブ上への跳躍か 16 分の駆け上がり) が 8 小節あたり 1〜2 回 (回答 6 通目。3 章)。`--nocapture` で表を出す
#[test]
fn jcore_spec() {
    let mut m = Spec::default();
    for seed in 1..=30 {
        m.add(&generate(Genre::JCore, seed, &Options::default()));
    }
    let f = super::happy_hardcore::Source::f;
    println!("{m:?}");
    println!(
        "スーパーソー + fm4 {:.2} | ブレイクのピアノ {:.2} | サビ 4 つ打ち {:.2} シンコペーション {:.2} | \
         ブレイクビーツの層 前半 {:.2} 後半 {:.2} | ライド 前半 {:.2} 後半 {:.2} | 王道 {:.2} 小室 {:.2} カノン {:.2} どれか {:.2} | \
         語尾の跳躍 {:.2} (オクターブ {:.2}) | 16 分の駆け上がり {:.2} | 語尾の飾り 8 小節あたり {:.2} | クラップ 前半 {:.2} 後半 {:.2} | 閉じたハット 前半 {:.2} 後半 {:.2} | \
         ブレイクの後半のアルペジオ {:.2} ({}) ビルドへ続く {:.2} ({})",
        f(m.saw_fm, m.songs),
        f(m.break_piano, m.breaks),
        f(m.drop_four, m.drop_bars),
        f(m.drop_syncop, m.drop_bars),
        f(m.early_brk, m.early),
        f(m.late_brk, m.late),
        f(m.early_ride, m.early),
        f(m.late_ride, m.late),
        f(m.prog[0], m.songs),
        f(m.prog[1], m.songs),
        f(m.prog[2], m.songs),
        f(m.prog_any, m.songs),
        f(m.end_leap, m.phrases),
        f(m.end_oct, m.phrases),
        f(m.runs, m.units),
        2.0 * f(m.end_flourish, m.phrases),
        f(m.early_clap, m.early),
        f(m.late_clap, m.late),
        f(m.early_hat, m.early),
        f(m.late_hat, m.late),
        f(m.arp_breaks, m.long_breaks),
        m.long_breaks,
        f(m.arp_builds, m.builds),
        m.builds,
    );
    let checks = [
        ("スーパーソー + fm4 の主旋律", m.saw_fm == m.songs),
        (
            "ブレイクの明るいピアノ 8 割以上",
            f(m.break_piano, m.breaks) >= 0.8,
        ),
        ("サビのキックにシンコペーションが無い", m.drop_syncop == 0),
        (
            "サビの 4 つ打ち 9 割以上",
            f(m.drop_four, m.drop_bars) >= 0.9,
        ),
        (
            "サビの前半にブレイクビーツ・ライドが無い",
            m.early_brk + m.early_ride == 0,
        ),
        (
            "サビの後半のブレイクビーツの層 8 割以上",
            f(m.late_brk, m.late) >= 0.8,
        ),
        ("サビの後半のライド 9 割以上", f(m.late_ride, m.late) >= 0.9),
        (
            "王道・小室・カノン進行のどれかがサビにある曲 7 割以上",
            f(m.prog_any, m.songs) >= 0.7,
        ),
        // 回答 6 通目の 1: サビの後半もクラップと閉じたハットを抜かない (前半と同じ割合)
        (
            "サビの後半のクラップ・閉じたハットが前半と同じ",
            m.late_clap >= m.early_clap && m.late_hat >= m.early_hat,
        ),
        // 回答 6 通目の 2: ブレイクの後半は 16 分のピアノのアルペジオ (ビルドへ続く)
        (
            "ブレイクの後半のアルペジオ 9 割以上・ビルドへ続く",
            f(m.arp_breaks, m.long_breaks) >= 0.9 && m.arp_builds == m.builds,
        ),
        // 回答 6 通目の 3 (docs/genres/j-core.md 3 章): 8 小節に 1〜2 回
        (
            "サビの主旋律の語尾の飾り 8 小節あたり 1〜2 回",
            (1.0..=2.0).contains(&(2.0 * f(m.end_flourish, m.phrases))),
        ),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}");
}

/// 曲ごとの主旋律 (docs/genres/j-core.md 11 章): 定番の FM リード・25 % のパルス・細いパルス ([`leads_vary`])
#[test]
fn jcore_leads_vary() {
    leads_vary(Genre::JCore, &[0.55, 0.25, 0.2], 7.0, |s| {
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        let crate::score::Instrument::Plugin(p) = &lead.inst else {
            panic!("主旋律が fm4 でない")
        };
        match (p.params.num("op4_level"), p.params.num("op3_level")) {
            (Ok(1.0), _) => 0,
            (_, Ok(0.0)) => 1,
            _ => 2,
        }
    });
}
