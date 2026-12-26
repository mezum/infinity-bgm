//! future-bass の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// フューチャーベースの曲全体の音量: seed 1〜12 を描画し、RMS が -18〜-14 dBFS (導入・アウトロのドラムを抜いたので下限 -18。`rms_floor`)、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn future_bass_loudness() {
    if skip_genre(Genre::FutureBass) {
        return;
    }
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(4..=12).collect();
    let jobs: Vec<(Genre, u64)> = seeds.iter().map(|&s| (Genre::FutureBass, s)).collect();
    let res: Vec<(u64, f64, f64, f64, usize)> = seeds
        .iter()
        .zip(songs(&jobs))
        .map(|(&seed, x)| (seed, x.rms_db, x.peak_db, x.mono_db, x.nan))
        .collect();
    let mut bad = vec![];
    for &(seed, rms, peak, mono, nan) in &res {
        println!(
            "seed {seed}: RMS {rms:.2} / peak {peak:.2} dBFS / モノラル化 {mono:.2} dB / NaN {nan}"
        );
        if !(rms_floor(Genre::FutureBass)..=-14.0).contains(&rms)
            || peak < -1.3
            || mono < -1.5
            || nan > 0
        {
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

/// ボーカルチョップ風のリード (docs/sound_issues_plan.md P14 の C、docs/genres/future-bass.md 22 章) を数える (使う曲の最初の
/// 4 曲)。母音 (譜面のステップ型 LFO の段) ごとに、リードだけをエフェクト無しで描いた 1 音ずつ (ドロップの半拍以上の音、頭の
/// 60 ms の後の 85 ms) のスペクトルを、高さに連れて動く分を割り戻した帯で見る:
/// 開き = 550〜900 Hz / 200〜500 Hz (アの第 1 フォルマントは 650 Hz、ほかは 290〜400 Hz)、
/// 前寄り = 1.5〜2.2 kHz / 700〜1300 Hz (エ・イの第 2 フォルマントは 1.7〜1.9 kHz、ア・オ・ウは 0.6〜1.1 kHz)。
/// どちらの差も 6 dB 以上 (母音が聞き分けられ、音ごとに動く)。最初のドロップの主役 − 伴奏・1k–5k は `lead_stands_out` と同じ
/// 基準 (あちらが描くのは seed 1・2 だけなので、使う曲をここで見る)
#[test]
fn future_bass_vocal_chop() {
    use super::super::super::sound::{balance, stems};
    use crate::compose::parts::vocal_chop::TRACK;
    use crate::score::{Instrument, SectionKind as K};
    use crate::synth::FilterMode;
    if skip_genre(Genre::FutureBass) {
        return;
    }
    const N: usize = 4096;
    let make = |seed| generate(Genre::FutureBass, seed, &Options::default());
    let uses = |s: &crate::score::Score| {
        s.tracks.iter().any(|t| {
            t.name == "lead"
                && matches!(&t.inst, Instrument::Synth(p) if p.filter.mode == FilterMode::Formant)
        })
    };
    let all: Vec<u64> = (1..=30).filter(|&x| uses(&make(x))).collect();
    println!("使う曲 (seed 1〜30): {all:?}");
    let seeds: Vec<u64> = all.iter().copied().take(4).collect();
    let mut bad = vec![];
    // (母音, 第 1 フォルマントの開き (dB), 第 2 フォルマントの前寄り (dB))
    let mut notes: Vec<(u8, f64, f64)> = vec![];
    for &seed in &seeds {
        let s = make(seed);
        let meta = crate::render::Renderer::new(&s).unwrap().meta().clone();
        let end = s
            .sections
            .iter()
            .find(|x| x.kind == K::Drop)
            .map(|x| x.at + x.bars)
            .unwrap();
        let st = stems(&s, Some(meta.bars[end as usize - 1]));
        for b in balance(&s, &st) {
            println!(
                "seed {seed} {} ({}): 主役 − 伴奏 {:+.1} dB、1k–5k {:+.1} dB",
                b.label, b.main, b.d_acc, b.bands[3]
            );
            if b.main == "lead" && (b.d_acc < 2.0 || b.bands[3] < -4.5) {
                bad.push(format!("seed {seed} {}: {b:?}", b.label));
            }
        }
        let mut solo = s.clone();
        solo.tracks.retain(|t| t.name == "lead");
        solo.prune_buses();
        for t in &mut solo.tracks {
            t.fx.clear();
            t.clips
                .retain(|c| !c.param.as_deref().is_some_and(|p| p.starts_with("fx.")));
        }
        solo.master.fx.clear();
        solo.master.clips.clear();
        let vowels: Vec<u8> = match &solo.tracks[0].inst {
            Instrument::Synth(p) => p
                .step
                .values
                .iter()
                .map(|v| (v * 4.0).round() as u8)
                .collect(),
            _ => unreachable!(),
        };
        let mut r = crate::render::Renderer::new(&solo).unwrap();
        let meta = r.meta().clone();
        let mut buf = vec![0f32; meta.total_frames as usize * 2];
        r.render_block(&mut buf);
        let hann: Vec<f64> = (0..N)
            .map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos())
            .collect();
        for e in crate::compose::stats::expand(&s, "lead") {
            let bar = (e.beat / 4.0).floor() as usize;
            let drop = s
                .sections
                .iter()
                .any(|x| x.kind == K::Drop && (x.at..x.at + x.bars).contains(&(bar as u32 + 1)));
            if !drop || e.dur < 0.5 || bar + 1 >= meta.bars.len() {
                continue;
            }
            let beat = (meta.bars[bar + 1] - meta.bars[bar]) as f64 / 4.0;
            let a = (meta.bars[bar] as f64 + (e.beat - bar as f64 * 4.0) * beat) as usize + 2880;
            if (a + N) * 2 > buf.len() {
                continue;
            }
            let mut re: Vec<f64> = (0..N)
                .map(|i| 0.5 * (buf[(a + i) * 2] + buf[(a + i) * 2 + 1]) as f64 * hann[i])
                .collect();
            let mut im = vec![0.0; N];
            fft(&mut re, &mut im);
            let hz = 48_000.0 / N as f64;
            let p: Vec<f64> = (0..N / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect();
            // 高さに連れて動く分 (`TRACK`) を割り戻し、表 (テナー) の周波数の帯で見る
            let shift = 2f64.powf(TRACK as f64 * (e.midi as f64 - 60.0) / 12.0);
            let band = |a: f64, b: f64| -> f64 {
                p[(a * shift / hz) as usize..(b * shift / hz) as usize]
                    .iter()
                    .sum()
            };
            let db = |a: f64, b: f64| 10.0 * (a.max(1e-20) / b.max(1e-20)).log10();
            let f1 = db(band(550.0, 900.0), band(200.0, 500.0));
            let f2 = db(band(1500.0, 2200.0), band(700.0, 1300.0));
            let v = vowels[((e.beat * 4.0).round() as usize + 1) % 16];
            notes.push((v, f1, f2));
        }
    }
    let med = |vs: &[u8], g: fn(&(u8, f64, f64)) -> f64| -> f64 {
        let mut v: Vec<f64> = notes.iter().filter(|n| vs.contains(&n.0)).map(g).collect();
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
    };
    for (v, name) in ["A", "E", "I", "O", "U"].iter().enumerate() {
        let v = [v as u8];
        println!(
            "{name}: {} 音、開き {:+.1} dB、前寄り {:+.1} dB",
            notes.iter().filter(|n| n.0 == v[0]).count(),
            med(&v, |n| n.1),
            med(&v, |n| n.2)
        );
    }
    let open = med(&[0], |n| n.1) - med(&[1, 2, 3, 4], |n| n.1);
    let front = med(&[1, 2], |n| n.2) - med(&[0, 3, 4], |n| n.2);
    println!("ア − ほか (開き) {open:+.1} dB、エ・イ − ア・オ・ウ (前寄り) {front:+.1} dB");
    if notes.is_empty() || open < 6.0 || front < 6.0 {
        bad.push(format!("母音の差 {open:+.1} / {front:+.1} dB"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// サブの候補ごとの低域: 頭のぶつかり -6 dB 以下。裏の濁り (キックの尾がベースより大きいか) は定番でも基準を持たないので出すだけ
#[test]
fn future_bass_bass_low_ends() {
    super::jcore::bass_low_ends(Genre::FutureBass, 2, 3, f64::MIN..=f64::MAX, -6.0);
}
