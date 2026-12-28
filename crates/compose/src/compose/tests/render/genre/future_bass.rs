//! future-bass の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// フューチャーベースの曲全体の音量: seed 1〜12 を描画し、RMS が -18〜-14 dBFS (導入・アウトロのドラムを抜いたので下限 -18。`rms_floor`)、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、
/// モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn future_bass_loudness() {
    loudness(
        Genre::FutureBass,
        SEEDS.iter().copied().chain(4..=12),
        Loud {
            rms_min: rms_floor(Genre::FutureBass),
            ..LOUD
        },
    );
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
        // 音は 16 分で切れて母音を測る長さが無いので、伸ばした譜面で描く
        let s = uncut(s);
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

/// ドロップの和音・ベース・主旋律の角 (docs/genres/future-bass.md 28 章。seed 1〜4): この 5 本だけを描き、次の打点まで 8 分以上
/// 空く所で、打点の頭 60 ms と次の打点の直前 (50〜10 ms 前) の音量の差の中央値。残響・ディレイ無しで 40 dB 以上 (16 分で切る前は
/// 3〜13 dB)、残響ありで 9 dB 以上
#[test]
fn future_bass_edges() {
    use crate::fx::FxSpec;
    use crate::score::SectionKind as K;
    const HITS: [&str; 5] = ["chords", "bass", "bass_hi", "lead", "lead2"];
    if skip_genre(Genre::FutureBass) {
        return;
    }
    let edge = |s: &crate::score::Score, wet: bool| -> f64 {
        let mut x = s.clone();
        // 沈める検出元 (キック・クラップ) は音を消して残す
        x.tracks.retain(|t| {
            HITS.contains(&t.name.as_str()) || ["kick", "clap"].contains(&t.name.as_str())
        });
        for t in &mut x.tracks {
            if !HITS.contains(&t.name.as_str()) {
                t.volume = 0.0;
                t.clips.retain(|c| c.param.as_deref() != Some("volume"));
            }
            if !wet {
                t.fx.retain(|f| !matches!(f, FxSpec::Reverb(_) | FxSpec::Delay(_)));
                t.clips
                    .retain(|c| !c.param.as_deref().is_some_and(|p| p.starts_with("send.")));
            }
        }
        if !wet {
            x.buses.clear();
        }
        x.prune_buses();
        x.master.fx.clear();
        x.master.clips.clear();
        let bars = crate::render::Renderer::new(&x)
            .unwrap()
            .meta()
            .bars
            .clone();
        let pcm = crate::render(&x).unwrap().pcm;
        let at = |b: f64| {
            let i = (b / 4.0 + 1e-9).floor() as usize;
            (bars[i] as f64 + (b / 4.0 - i as f64) * (bars[i + 1] - bars[i]) as f64) as usize
        };
        let level = |a: usize, e: usize| rms_db(&pcm[a * 2..e * 2]);
        let mut v = vec![];
        for d in s.sections.iter().filter(|x| x.kind == K::Drop) {
            let (a, e) = ((d.at - 1) as f64 * 4.0, (d.at - 1 + d.bars) as f64 * 4.0);
            let mut on: Vec<f64> = HITS
                .iter()
                .flat_map(|t| crate::compose::stats::expand(s, t))
                .map(|x| x.beat)
                .filter(|b| (a - 1e-6..e - 1e-6).contains(b))
                .collect();
            on.sort_by(f64::total_cmp);
            for w in on.windows(2).filter(|w| w[1] - w[0] >= 0.5 - 1e-6) {
                let (h, n) = (at(w[0]), at(w[1]));
                v.push(level(h, h + 2880) - level(n - 2400, n - 480));
            }
        }
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let mut bad = vec![];
    let res: Vec<(f64, f64)> = std::thread::scope(|sc| {
        let hs: Vec<_> = (1..=4)
            .map(|seed| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(Genre::FutureBass, seed, &Options::default());
                    (edge(&s, false), edge(&s, true))
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (seed, (dry, wet)) in (1..).zip(res) {
        let line = format!("seed {seed}: 打点 − 隙間 残響なし {dry:.1} dB / 残響あり {wet:.1} dB");
        println!("{line}");
        if dry < 40.0 || wet < 9.0 {
            bad.push(line);
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
