//! jcore 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    minor_max: 0.7,
    ..Limits::DEFAULT
};

/// J-core らしい音と形 (20 曲、docs/genres.md「J-core」): 172〜180 BPM、2:00〜5:00、セットアップ 8 小節と 8 小節単位の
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
        if !(172.0..=180.0).contains(&bpm) {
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

/// J-core の FM の音色 (fm4。`jcore::fm_*` と候補の表 `BASS`・`CHORDS`・`BELLS`・`KEYS`): 高い音で基音より下に折り返す成分
/// (エイリアシング) の量と、1 音の RMS。単音 (A5・A6・A7、ベースは A1・A2・A3) を 0.5 秒描画し、ハン窓の DFT で
/// 20 Hz〜いちばん低い成分 (基音。ベースは 1 オクターブ下) の 0.9 倍の帯域のパワーの全体比を出す。
/// どの音色・音域でも -40 dB 以下、NaN 無し。候補の表の音色は、パートの刻み (ベル・マリンバは 16 分、ほかは 8 分) の
/// 1 小節の RMS の 3 音域の平均 (表の音量の倍率込み) が同じ表の先頭 (今までの音色) と ±1.5 dB 以内 (矩形に近いリードは
/// `fm_lead` と)。`--nocapture` で表を出す
#[test]
fn jcore_fm_presets() {
    use crate::compose::genre::jcore::*;
    use crate::score::Score;
    type Make = fn() -> crate::score::Instrument;
    // (名前, 候補の表, 音域 (A3 からのオクターブ), 下端の倍率)
    let up = [2, 3, 4];
    let low = [-2, -1, 0];
    let lead: &[Cand] = &[(fm_lead, 1.0, 1.0), (fm_square_lead, 1.0, SQUARE_GAIN)];
    let brass: &[Cand] = &[(fm_brass, 1.0, 1.0)];
    let tables: [(&str, &[Cand], [i32; 3], f64); 6] = [
        ("bass", BASS, low, 0.5),
        ("chords", CHORDS, up, 1.0),
        ("bells", BELLS, up, 1.0),
        ("keys", KEYS, up, 1.0),
        ("lead", lead, up, 1.0),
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
                if alias > -40.0 || pcm.iter().any(|v| !v.is_finite()) {
                    bad.push(format!("{name}[{i}] MIDI {midi}: {alias:.1} dB"));
                }
            }
            let avg = sum / 3.0 + 20.0 * (gain as f64).log10();
            let b = *base.get_or_insert(avg);
            println!(
                "{row} 平均 (倍率込み) {avg:.1} dB (先頭との差 {:+.1})",
                avg - b
            );
            if (avg - b).abs() > 1.5 {
                bad.push(format!("{name}[{i}]: 先頭との音量の差 {:+.1} dB", avg - b));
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
        let i = match (kit, brk && syncop) {
            (Some(DrumKit::Gabber), false) => 0,
            (Some(DrumKit::Break), true) => 1,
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
        ("スーパーソーが無い", jc.saw_songs == 0),
        (
            "ブレイクビーツの曲 5 割以上",
            f(jc.brk_songs, jc.songs) >= 0.5,
        ),
        (
            "サビの 4 つ打ちだけ 6 割以上",
            f(jc.drop_pure, jc.drop_bars) >= 0.6,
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
