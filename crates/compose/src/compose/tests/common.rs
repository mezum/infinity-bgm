//! 複数の領域のテスト・レポートで使う補助: シード、帯域の計測 (`measure`)、1 トラックの描画、「暗さ・奇抜さ」の指標 (`mood`)

use crate::compose::*;
use std::collections::BTreeSet;

pub(super) const SEEDS: [u64; 5] = [1, 2, 3, 42, 20261210];

/// ミックスの計測値 (帯域ごとのエネルギー比、L/R 相関、モノラル化での低下)
pub(super) struct Mix {
    pub(super) rms_db: f64,
    /// <120 / 120–500 / 500–2k / 2k–8k / >8k Hz の割合 (dB、全体比)
    pub(super) bands: [f64; 5],
    /// L/R の相関係数
    pub(super) corr: f64,
    /// (L+R)/2 の RMS とステレオ RMS の差 (dB、0 に近いほどモノラル互換)
    pub(super) mono_db: f64,
}

pub(super) const BAND_EDGES: [f32; 4] = [120.0, 500.0, 2000.0, 8000.0];

/// 2 段の Butterworth ローパス (24 dB/oct、48 kHz のモノ信号)
pub(super) fn lowpass(x: &[f32], fc: f32) -> Vec<f32> {
    let w = std::f32::consts::TAU * fc / 48_000.0;
    let (s, c) = w.sin_cos();
    let al = s / std::f32::consts::SQRT_2;
    let a0 = 1.0 + al;
    let (b0, b1, a1, a2) = (
        (1.0 - c) / 2.0 / a0,
        (1.0 - c) / a0,
        -2.0 * c / a0,
        (1.0 - al) / a0,
    );
    let mut y = x.to_vec();
    for _ in 0..2 {
        let (mut x1, mut x2, mut y1, mut y2) = (0f32, 0f32, 0f32, 0f32);
        for v in y.iter_mut() {
            let out = b0 * *v + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, *v, y1, out);
            *v = out;
        }
    }
    y
}

/// 2 段の Butterworth ローパス (24 dB/oct) を通したエネルギーの差で帯域ごとのエネルギーを近似する
pub(super) fn measure(pcm: &[f32]) -> Mix {
    let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    let energy = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let total = energy(&mono).max(1e-12);
    let below: Vec<f64> = BAND_EDGES
        .iter()
        .map(|&f| energy(&lowpass(&mono, f)))
        .collect();
    let mut bands = [0.0; 5];
    let mut prev = 0.0;
    for (i, b) in below.iter().chain([total].iter()).enumerate() {
        bands[i] = 10.0 * ((b - prev).max(1e-12) / total).log10();
        prev = *b;
    }
    let (mut ll, mut rr, mut lr) = (0f64, 0f64, 0f64);
    for f in pcm.chunks(2) {
        let (l, r) = (f[0] as f64, f[1] as f64);
        (ll, rr, lr) = (ll + l * l, rr + r * r, lr + l * r);
    }
    let n = pcm.len() as f64;
    Mix {
        rms_db: 10.0 * (energy(pcm) / n).log10(),
        bands,
        corr: lr / (ll * rr).sqrt().max(1e-12),
        mono_db: 10.0 * (total / (n / 2.0) / (energy(pcm) / n)).log10(),
    }
}

/// 1 トラックだけの短い譜面を描画する (master は素通し・音量 1)。`clip` は clips の 1 行 (`{ notes: ... }`)
pub(super) fn render_one(
    inst: &str,
    clip: &str,
    at: &str,
    follow: &str,
    bars: u32,
) -> crate::Rendered {
    let y = format!(
        r#"
title: t
genre: trance
bars: {bars}
tempo: [{{at: 1, bpm: 145}}]
key: [{{at: 1, root: A3, scale: minor}}]
chords: [{{at: 1, prog: "1"}}]
clips:
  c: {clip}
tracks:
  - name: p
    volume: 0.25
    inst: {inst}
    clips: [{{clip: c, at: "{at}", follow: {follow}}}]
master: {{volume: 1.0}}
"#
    );
    let s = Score::from_yaml(&y).unwrap_or_else(|e| panic!("{inst}: {e}"));
    crate::render(&s).unwrap()
}

pub(super) fn rms_db(x: &[f32]) -> f64 {
    10.0 * (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64)
        .max(1e-20)
        .log10()
}

/// 1 曲の「暗さ・奇抜さ」の指標 (docs/metrics.md)。`mood_report` と `mood_limits` で使う
pub(super) struct Mood {
    pub(super) minor: bool,
    pub(super) bars: u32,
    pub(super) secs: f64,
    pub(super) cc: ChordColors,
    pub(super) sus_out: usize,
    pub(super) mods: usize,
    pub(super) method: Option<&'static str>,
    pub(super) m: MelodyStats,
    pub(super) nct: Nct,
    pub(super) clash: f64,
    pub(super) last_highest: bool,
    pub(super) form: String,
    pub(super) off_grid: usize,
    /// 展開の直前 (4 つ打ちのセクションの最後の小節) の数と、そのうちキックのリズムが変わる数
    pub(super) accents: (usize, usize),
}

pub(super) fn mood(g: Genre, seed: u64) -> Mood {
    let p = plan_for(g.def(), seed, &Options::default());
    let s = generate(g, seed, &Options::default());
    let acc: BTreeSet<u32> =
        s.tracks
            .iter()
            .find(|t| t.name == "kick")
            .map_or(BTreeSet::new(), |t| {
                t.clips
                    .iter()
                    .filter(|c| c.clip.starts_with("acc_"))
                    .map(|c| c.at.bar)
                    .collect()
            });
    let mut accents = (0, 0);
    for w in s.sections.windows(2) {
        let four = matches!(w[0].kind, SectionKind::Verse | SectionKind::Drop)
            && !w[0].name.starts_with("quiet");
        if four && w[1].kind != SectionKind::Outro {
            accents.0 += 1;
            accents.1 += acc.contains(&(w[0].at + w[0].bars - 1)) as usize;
        }
    }
    let form: Vec<String> = p
        .secs
        .iter()
        .map(|x| format!("{:?}{}", x.part, x.bars))
        .collect();
    Mood {
        minor: s.key[0].scale.semis(2) == 3,
        bars: s.bars,
        secs: s.bars as f64 * 240.0 / s.tempo[0].bpm,
        cc: chord_colors(&s),
        sus_out: sus_places(&s)[4],
        mods: s.key.len() - 1,
        method: p.mods.last().map(|m| m.method.label()),
        m: analyze(&s),
        nct: nct(&s),
        clash: clashes(&s).rate(),
        last_highest: climax(&s).last_highest,
        form: form.join(" "),
        off_grid: s
            .sections
            .iter()
            .filter(|x| ![8, 16, 32].contains(&x.bars))
            .count(),
        accents,
    }
}

pub(super) fn moods(n: u64) -> Vec<(Genre, Vec<Mood>)> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .iter()
            .map(|&g| {
                crate::test_jobs::spawn(sc, move || {
                    (g, (1..=n).map(|s| mood(g, s)).collect::<Vec<_>>())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

pub(super) fn mood_sum(v: &[Mood], f: impl Fn(&Mood) -> f64) -> f64 {
    v.iter().map(f).sum()
}

pub(super) fn mood_avg(v: &[Mood], f: impl Fn(&Mood) -> f64) -> f64 {
    mood_sum(v, f) / v.len() as f64
}

/// 8 小節あたりの数
pub(super) fn per8(v: &[Mood], f: impl Fn(&Mood) -> usize) -> f64 {
    mood_sum(v, |x| f(x) as f64) * 8.0 / mood_sum(v, |x| x.bars as f64)
}
