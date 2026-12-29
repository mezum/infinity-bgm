//! アナログ風の歪み (`saturate`) をベースと主旋律に掛けたときの前後 (docs/sound_design.md「ベースと主旋律のアナログ風の歪み」)

use super::super::common::*;
use super::super::sound::*;
use crate::compose::internals::sound::saturate::BASS_BUS;
use crate::compose::*;
use crate::fx::FxSpec;

/// `track` だけを、空間系・サイドチェインを外し、fader の後の大きさで鳴らす譜面。`sat` でなければ歪みも外す
fn dry(s: &Score, track: &str, sat: bool) -> Score {
    let mut s = s.clone();
    s.tracks.retain(|t| t.name == track);
    let t = &mut s.tracks[0];
    t.pan = 0.0;
    t.fx.retain(|f| {
        f.source().is_none_or(|x| x.is_empty())
            && !matches!(f, FxSpec::Delay(_) | FxSpec::Reverb(_))
            && (sat || f.name() != "saturate")
    });
    t.clips.retain(|c| {
        c.param
            .as_deref()
            .is_none_or(|p| p.starts_with("filter.") || p.starts_with("fx.filter."))
    });
    s.buses.retain(|b| sat && b.name == BASS_BUS);
    s.prune_buses();
    s.master.fx.clear();
    s.master.clips.clear();
    s.master.volume = 0.1;
    s
}

/// `track` が鳴る最初のドロップの終わりまで (マスターの音量を戻した PCM)
fn head(s: &Score) -> Vec<f32> {
    let end = s
        .sections
        .iter()
        .filter(|x| matches!(sec_label(&x.name).as_str(), "drop" | "sabi" | "theme A"))
        .find(|x| {
            let bars = note_bars(s, &s.tracks[0].name);
            bars.range(x.at..x.at + x.bars).next().is_some()
        })
        .map_or(s.bars, |x| x.at + x.bars - 1);
    let mut r = crate::render::Renderer::new(s).unwrap();
    let n = r.meta().bars.get(end as usize).copied();
    let mut pcm = vec![0.0; n.unwrap_or(r.meta().total_frames) as usize * 2];
    r.render_block(&mut pcm);
    pcm.iter_mut().for_each(|x| *x *= 10.0);
    pcm
}

const EDGES: [f32; 6] = [100.0, 150.0, 300.0, 1000.0, 4000.0, 8000.0];

/// (ラウドネス, ピーク − RMS, 帯域ごとの大きさ [dB])
fn feats(pcm: &[f32]) -> (f64, f64, [f64; 7]) {
    let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    let db = |x: f64| 10.0 * x.max(1e-12).log10();
    let e = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64;
    let mut low = 0.0;
    let mut b = [0.0; 7];
    for (i, v) in b.iter_mut().enumerate() {
        let x = EDGES
            .get(i)
            .map_or_else(|| e(&mono), |&f| e(&lowpass(&mono, f)));
        *v = db(x - low);
        low = x;
    }
    let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs())) as f64;
    (loudness(pcm), 20.0 * peak.log10() - rms_db(pcm), b)
}

/// 伸ばした 1 音の 2〜6 次の倍音 (一番強い 1〜2 次に対する dB)
fn harmonics(s: &Score, track: &str) -> [f64; 6] {
    let (_, _, follow, oct) = *TIMBRE_PARTS.iter().find(|p| p.0 == track).unwrap();
    let pcm = solo_pcm(s, track, "1:1 | 1:1", follow, oct).unwrap();
    const N: usize = 32_768;
    let mut re: Vec<f64> = (0..N)
        .map(|i| {
            let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos();
            w * pcm[(9_600 + i) * 2] as f64
        })
        .collect();
    let mut im = vec![0.0; N];
    fft(&mut re, &mut im);
    let p: Vec<f64> = (0..N / 2).map(|i| re[i].powi(2) + im[i].powi(2)).collect();
    // 主音は曲のキーから
    let key = s.key[0].root.midi as f64;
    let mut f0 = 440.0 * 2f64.powf((key + 12.0 * oct as f64 - 69.0) / 12.0);
    while f0 < 30.0 {
        f0 *= 2.0;
    }
    std::array::from_fn(|k| {
        let c = f0 * (k + 1) as f64 * N as f64 / 48_000.0;
        let (a, b) = (
            (c * 0.975).floor() as usize - 1,
            (c * 1.025).ceil() as usize + 1,
        );
        10.0 * p[a..=b].iter().sum::<f64>().max(1e-12).log10()
    })
}

/// 下のハモリの付いた音の数の割合
fn chordal(s: &Score, track: &str) -> f64 {
    stats::expand_harm(s, track).len() as f64 / stats::expand(s, track).len().max(1) as f64
}

/// `SAT_GENRES` (コンマ区切り)・`SAT_SEEDS` (既定 6 曲) のベースと主旋律の、歪みを外した音と今の音 (ソロ)。どちらも `trim` を掛けた音量なので、
/// ラウドネスの差の符号を逆にした値が、差を消す `trim` になる。
/// `SAT_GENRES=synthwave cargo test --release -p ibgm-compose --features reports -- --ignored saturate_report --nocapture`
#[test]
#[ignore]
fn saturate_report() {
    let gs = std::env::var("SAT_GENRES").expect("SAT_GENRES を指定");
    let n: u64 = std::env::var("SAT_SEEDS").map_or(6, |x| x.parse().unwrap());
    let jobs: Vec<(Genre, u64, &str)> = gs
        .split(',')
        .map(|g| g.parse::<Genre>().unwrap())
        .flat_map(|g| (1..=n).flat_map(move |s| ["bass", "lead"].map(|t| (g, s, t))))
        .collect();
    let rows: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed, track)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate_draft(g, seed, &Options::default());
                    if note_bars(&s, track).is_empty() {
                        return format!("{g:?} {seed} {track}: 音が無い");
                    }
                    let run = |sat| {
                        let x = dry(&s, track, sat);
                        (feats(&head(&x)), harmonics(&x, track))
                    };
                    let (((l0, c0, b0), h0), ((l, c, b), h)) = (run(false), run(true));
                    let f = |v: &[f64]| {
                        v.iter().map(|x| format!("{x:+.1}")).collect::<Vec<_>>().join(" / ")
                    };
                    let rel = |h: [f64; 6]| h.map(|x| (x - h[0].max(h[1])).max(-99.0));
                    format!(
                        "| {g:?} | {seed} | {track} {} | {:.2} | {:+.2} | {:+.1} | {} | {} | {} | {} |",
                        synth_name(&s, track).unwrap_or_default(),
                        chordal(&s, track),
                        l - l0,
                        c - c0,
                        f(&b0.map(|x| x - l0)),
                        f(&std::array::from_fn::<_, 7, _>(|i| b[i] - b0[i])),
                        f(&rel(h0)[1..]),
                        f(&rel(h)[1..]),
                    )
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "帯域は <100 / 100–150 / 150–300 / 300–1k / 1–4k / 4–8k / >8k Hz。前は全体のラウドネスに対する dB\n\
         | ジャンル | seed | 音色 | ハモリ | ラウドネスの差 | 波高率の差 | 帯域 (前) | 帯域の差 | 2〜6 次 (前) | 2〜6 次 (後) |\n\
         |---|---|---|---|---|---|---|---|---|---|"
    );
    for r in rows {
        println!("{r}");
    }
}
