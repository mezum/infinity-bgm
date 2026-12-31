//! 曲全体の描画の指標 (`song`) と、その持ち越し (`carried`。docs/compose_parallel.md 5 章)。指標の計算はこのファイルに集める:
//! 持ち越しの鍵にこのファイルの中身が入るので、ここの外の補助を呼ばないこと (呼ぶなら [`MATERIALS`] にそのファイルを足す)

use crate::compose::public::*;
use crate::score::{Score, SectionKind};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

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

pub(super) fn rms_db(x: &[f32]) -> f64 {
    10.0 * (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64)
        .max(1e-20)
        .log10()
}

/// マスターの帯域の境目 (Hz)。帯の名前は `sound::MASTER_BANDS`
pub(super) const MASTER_EDGES: [f64; 8] =
    [20.0, 120.0, 500.0, 2000.0, 4000.0, 8000.0, 12000.0, 22000.0];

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

/// ミックス全体のステレオの指標
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Stereo {
    /// Side / Mid のエネルギー比 (dB)。M = (L+R)/2、S = (L-R)/2。-∞ がモノラル、0 で M と S が同じ
    pub(super) sm_db: f64,
    /// 帯域別の L/R 相関 (<150 Hz / 150 Hz〜2 kHz / >2 kHz)
    pub(super) corr: [f64; 3],
    /// L と R の RMS の差 (dB、正 = 左が大きい)。曲全体
    pub(super) bal_db: f64,
    /// セクション単位の L/R の差の絶対値の最大 (dB) とそのセクションの名前
    pub(super) bal_sec_db: f64,
    pub(super) bal_sec: String,
    /// モノラル (M) にしたときの RMS の変化 (dB、ステレオの RMS 比。0 に近いほどモノラル互換)
    pub(super) mono_db: f64,
    /// 時間方向の動き: 1 拍ごとの L/R の差 (dB) の標準偏差
    pub(super) move_db: f64,
    /// セクションの種類別の Side / Mid (dB): ヴァース系 (verse / build / break) とドロップ
    pub(super) sm_verse: f64,
    pub(super) sm_drop: f64,
}

pub(super) fn stereo_of(r: &crate::Rendered) -> Stereo {
    let pcm = &r.pcm;
    let (l, rr): (Vec<f32>, Vec<f32>) = pcm.chunks(2).map(|f| (f[0], f[1])).unzip();
    let e = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| *x as f64 * *y as f64)
            .sum::<f64>()
    };
    let corr = |a: &[f32], b: &[f32]| e(a, b) / (e(a, a) * e(b, b)).sqrt().max(1e-20);
    let (l150, r150) = (lowpass(&l, 150.0), lowpass(&rr, 150.0));
    let (l2k, r2k) = (lowpass(&l, 2000.0), lowpass(&rr, 2000.0));
    let sub = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<f32>>();
    let (lm, rm) = (sub(&l2k, &l150), sub(&r2k, &r150));
    let (lh, rh) = (sub(&l, &l2k), sub(&rr, &r2k));
    let sm = |a: usize, b: usize| {
        let (mut m, mut s) = (0.0, 0.0);
        for i in a..b {
            let (x, y) = (l[i] as f64, rr[i] as f64);
            m += (x + y).powi(2);
            s += (x - y).powi(2);
        }
        10.0 * (s.max(1e-20) / m.max(1e-20)).log10()
    };
    let bal = |a: usize, b: usize| {
        10.0 * (e(&l[a..b], &l[a..b]).max(1e-20) / e(&rr[a..b], &rr[a..b]).max(1e-20)).log10()
    };
    let n = l.len();
    let (ee_l, ee_r) = (e(&l, &l), e(&rr, &rr));
    let mono = l
        .iter()
        .zip(&rr)
        .map(|(x, y)| (0.5 * (*x as f64 + *y as f64)).powi(2))
        .sum::<f64>();
    let mut st = Stereo {
        sm_db: sm(0, n),
        corr: [corr(&l150, &r150), corr(&lm, &rm), corr(&lh, &rh)],
        bal_db: bal(0, n),
        mono_db: 10.0 * (mono / (0.5 * (ee_l + ee_r))).log10(),
        ..Default::default()
    };
    let (mut vs, mut ds) = ((0.0, 0.0), (0.0, 0.0));
    for sec in &r.meta.sections {
        let (a, b) = (sec.start as usize, (sec.end as usize).min(n));
        if b <= a {
            continue;
        }
        if bal(a, b).abs() > st.bal_sec_db {
            st.bal_sec_db = bal(a, b).abs();
            st.bal_sec = sec.name.clone();
        }
        let (m, s) = l[a..b]
            .iter()
            .zip(&rr[a..b])
            .fold((0.0, 0.0), |acc, (x, y)| {
                let (x, y) = (*x as f64, *y as f64);
                (acc.0 + (x + y).powi(2), acc.1 + (x - y).powi(2))
            });
        match sec.kind {
            SectionKind::Drop => (ds.0, ds.1) = (ds.0 + m, ds.1 + s),
            SectionKind::Verse | SectionKind::Build | SectionKind::Break => {
                (vs.0, vs.1) = (vs.0 + m, vs.1 + s)
            }
            _ => {}
        }
    }
    let db = |x: (f64, f64)| 10.0 * (x.1.max(1e-20) / x.0.max(1e-20)).log10();
    (st.sm_verse, st.sm_drop) = (db(vs), db(ds));
    let beats: Vec<f64> = r
        .meta
        .beats
        .windows(2)
        .filter(|w| (w[1] as usize) <= n && w[1] > w[0])
        .map(|w| bal(w[0] as usize, w[1] as usize))
        .filter(|b| b.abs() < 30.0)
        .collect();
    let mean = beats.iter().sum::<f64>() / beats.len().max(1) as f64;
    st.move_db =
        (beats.iter().map(|b| (b - mean).powi(2)).sum::<f64>() / beats.len().max(1) as f64).sqrt();
    st
}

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

/// 曲頭から小節 `bar` の終わり (曲が先に終わるなら曲の終わり) までの PCM。曲全体の描画の先頭と同じ値なので、曲の一部しか見ない
/// 検査は後ろを描かずに済む
pub(super) fn render_until(s: &Score, bar: u32) -> Vec<f32> {
    let mut r = crate::render::Renderer::new(s).unwrap();
    let m = r.meta();
    let n = m
        .bars
        .get(bar as usize)
        .map_or(m.total_frames, |&b| b.min(m.total_frames));
    let mut pcm = vec![0.0; n as usize * 2];
    r.render_block(&mut pcm);
    pcm
}

/// セクションの種類の名前 (セクション名の数字の前まで: "drop"・"synth riff"・"sabi"・"theme A" など)
pub(super) fn sec_label(name: &str) -> String {
    name.split(|c: char| c.is_ascii_digit() || c == '(')
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

/// 最初のドロップ相当 (drop / sabi / theme A) の終わりの小節
pub(super) fn first_drop_end(s: &Score) -> u32 {
    let drop = |x: &&crate::score::Section| {
        matches!(sec_label(&x.name).as_str(), "drop" | "sabi" | "theme A")
    };
    s.sections
        .iter()
        .find(drop)
        .map(|x| x.at + x.bars - 1)
        .unwrap()
}

/// 最後のドロップの終わりの小節
pub(super) fn last_drop_end(s: &Score) -> u32 {
    let drops = s.sections.iter().filter(|x| x.kind == SectionKind::Drop);
    drops.map(|x| x.at + x.bars - 1).max().unwrap_or(s.bars)
}

/// 曲頭からの一部の指標 ([`levels`])
#[derive(PartialEq, Serialize, Deserialize)]
pub(super) struct Levels {
    /// [`measure`] の値
    pub(super) rms_db: f64,
    pub(super) mono_db: f64,
    pub(super) bands: [f64; 5],
    /// [`loudness`] (LUFS)
    pub(super) loud: f64,
    /// peak (絶対値)
    pub(super) peak: f64,
    /// NaN・無限大が無い
    pub(super) finite: bool,
}

/// 曲頭から小節 `bar` の終わりまでの PCM ([`render_until`]) を `div` で割ったものの指標。[`carried`] で持ち越す
pub(super) fn levels(s: &Score, bar: u32, div: f32) -> Levels {
    carried(&format!("levels {bar} {div}"), s, || {
        let mut pcm = render_until(s, bar);
        pcm.iter_mut().for_each(|x| *x /= div);
        let m = measure(&pcm);
        Levels {
            rms_db: m.rms_db,
            mono_db: m.mono_db,
            bands: m.bands,
            loud: loudness(&pcm),
            peak: pcm.iter().fold(0f32, |m, x| m.max(x.abs())) as f64,
            finite: pcm.iter().all(|x| x.is_finite()),
        }
    })
}

/// 曲全体 (`generate(g, seed, 既定)` を `crate::render`) の指標。PCM は持たない (1 曲 4 分で約 90 MB)
#[derive(PartialEq, Serialize, Deserialize)]
pub(super) struct Song {
    pub(super) rms_db: f64,
    /// peak (dBFS)
    pub(super) peak_db: f64,
    /// NaN・無限大のサンプルの数
    pub(super) nan: usize,
    /// `measure` の `mono_db` と同じ値
    pub(super) mono_db: f64,
    /// `master_bands` (seed 1〜3 だけ。`master_highs` の曲)
    pub(super) bands: Option<([f64; 9], f64)>,
    /// `stereo_of` (seed 2 だけ。`stereo_width_and_mono` の曲)
    pub(super) stereo: Option<Stereo>,
    /// 最初のドロップ相当の終わりまでの RMS・モノラル化 (`measure` と同じ値)・有限か (seed 1 だけ。`chain_types_sane` の元の曲)
    pub(super) head: Option<(f64, f64, bool)>,
    /// [`squash`]
    pub(super) squash: (f64, f64),
}

/// マスターのリミッタの潰し方: 音量を下げた分 (1 ms ごと) の 95 パーセンタイル (dB) と、3 dB より大きい時間の割合 (%)。
/// ドロップ (無ければ全部のセクション) ごとに測り、それぞれ一番大きい値。`lin` はリミッタに入る音
fn squash(s: &Score, bars: &[u64], lin: &[f32], out: &[f32]) -> (f64, f64) {
    /// リミッタの遅れ (`ibgm_limiter`。48 kHz・先読み 5 ms)
    const DELAY: usize = 271;
    let gr: Vec<f64> = lin[..lin.len() - DELAY * 2]
        .chunks(96)
        .zip(out[DELAY * 2..].chunks(96))
        .map(|(x, y)| {
            let dot = |a: &[f32]| a.iter().zip(x).map(|(a, b)| (a * b) as f64).sum::<f64>();
            let e = dot(x);
            if e < 1e-6 {
                0.0
            } else {
                -20.0 * (dot(y) / e).max(1e-3).log10()
            }
        })
        .collect();
    let has = s.sections.iter().any(|x| x.kind == SectionKind::Drop);
    let drops = s
        .sections
        .iter()
        .filter(|x| !has || x.kind == SectionKind::Drop);
    drops.fold((0.0, 0.0), |(p, o), x| {
        let at = |bar: u32| (bars[bar as usize] as usize / 48).min(gr.len());
        let mut v = gr[at(x.at - 1)..at(x.at + x.bars - 1)].to_vec();
        v.sort_by(f64::total_cmp);
        let over = v.iter().filter(|&&x| x > 3.0).count() as f64 / v.len() as f64;
        (v[v.len() * 95 / 100].max(p), (over * 100.0).max(o))
    })
}

type SongCell = std::sync::Arc<std::sync::OnceLock<std::sync::Arc<Song>>>;
static SONGS: std::sync::Mutex<Vec<((Genre, u64), SongCell)>> = std::sync::Mutex::new(vec![]);

/// 曲全体の指標を、プロセスの中で (ジャンル, seed) ごとに 1 回だけ描画して共有する (`*_loudness`・`master_highs`・
/// `stereo_width_and_mono`・`break_build_kick_fade`)。同じ曲を描画中なら終わるまで待つ。描画は `test_jobs` の枠の中で
/// するので、呼ぶ側は枠を取らずに (`test_jobs::spawn` ではなく `sc.spawn` で) 呼ぶこと (枠を持ったまま待つと詰まる)
pub(super) fn song(g: Genre, seed: u64) -> std::sync::Arc<Song> {
    let cell = {
        let mut v = SONGS.lock().unwrap_or_else(|e| e.into_inner());
        match v.iter().find(|x| x.0 == (g, seed)) {
            Some(x) => x.1.clone(),
            None => {
                v.push(((g, seed), SongCell::default()));
                v.last().unwrap().1.clone()
            }
        }
    };
    cell.get_or_init(|| {
        crate::test_jobs::with_slot(|| {
            let s = generate(g, seed, &Options::default());
            let measure_song = || {
                // `crate::render` と同じ出力と、リミッタに入る音
                let mut r = crate::render::Renderer::new(&s).unwrap();
                let mut lin = vec![vec![0.0; r.total_frames() as usize * 2]];
                let mut pcm = lin[0].clone();
                r.render_inputs("master/limit", &mut pcm, &[0], &mut lin);
                let squash = squash(&s, &r.meta().bars, &lin[0], &pcm);
                drop(lin);
                let r = crate::render::Rendered {
                    pcm,
                    nonfinite: r.nonfinite(),
                    warnings: vec![],
                    meta: r.meta().clone(),
                };
                let pcm = &r.pcm;
                let energy = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
                let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
                let n = pcm.len() as f64;
                Song {
                    rms_db: rms_db(pcm),
                    peak_db: 20.0 * (pcm.iter().fold(0f32, |m, x| m.max(x.abs())) as f64).log10(),
                    nan: pcm.iter().filter(|x| !x.is_finite()).count(),
                    mono_db: 10.0
                        * (energy(&mono).max(1e-12) / (n / 2.0) / (energy(pcm) / n)).log10(),
                    bands: (seed <= 3).then(|| master_bands(pcm)),
                    stereo: (seed == 2).then(|| stereo_of(&r)),
                    head: (seed == 1).then(|| {
                        let n = r.meta.bars[first_drop_end(&s) as usize] as usize * 2;
                        let m = measure(&pcm[..n]);
                        (m.rms_db, m.mono_db, pcm[..n].iter().all(|x| x.is_finite()))
                    }),
                    squash,
                }
            };
            // 測る値は seed で違う
            std::sync::Arc::new(carried(&format!("song {seed}"), &s, measure_song))
        })
    })
    .clone()
}

/// `song` を並列に (結果は `jobs` の順)
pub(super) fn songs(jobs: &[(Genre, u64)]) -> Vec<std::sync::Arc<Song>> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| sc.spawn(move || song(g, seed)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

/// 持ち越しの鍵に入れる材料 (リポジトリの根から)。`crates/core` の依存は Cargo.toml から辿って足す ([`carry`])
const MATERIALS: &[&str] = &[
    "crates/core",
    "crates/dsp",
    "crates/limiter",
    "crates/osc",
    "crates/sdk",
    "crates/xover",
    "crates/compose/src/lib.rs",
    "crates/compose/src/compose/tests/song.rs",
    "crates/compose/src/compose/tests/stems.rs",
    "plugins",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    ".cargo/config.toml",
];

/// 持ち越しの期限。これより古いものは消す
const KEEP: Duration = Duration::from_secs(14 * 86_400);

/// 持ち越しの置き場所と、材料のハッシュ。環境変数 `IBGM_SONG_CACHE` (フォルダ) が無い・空なら持ち越さない。
/// 描画の値を左右するものを実行時に確かめられない環境 (Linux 以外) でも持ち越さない
fn carry() -> &'static Option<(PathBuf, String)> {
    static CARRY: std::sync::OnceLock<Option<(PathBuf, String)>> = std::sync::OnceLock::new();
    let init = || -> Option<(PathBuf, String)> {
        let dir = PathBuf::from(std::env::var_os("IBGM_SONG_CACHE").filter(|v| !v.is_empty())?);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut src: Vec<String> = MATERIALS.iter().map(|x| x.to_string()).collect();
        let read = |p: &str| std::fs::read_to_string(root.join(p)).ok();
        xtask::deps(
            &root,
            &read("Cargo.toml")?,
            &read("crates/core/Cargo.toml")?,
            &mut src,
        )
        .ok()?;
        // 実行ファイルより新しいソースがあれば、動いているコードと鍵が合わないかもしれない (流している間に送り直したときなど)。
        // `osc`・`xover` は wasm にだけ入り、変えてもテストは作り直されないので見ない
        let exe = std::env::current_exe().ok()?;
        let built = exe.metadata().and_then(|m| m.modified()).ok()?;
        let code = |p: &&String| *p != "crates/osc" && *p != "crates/xover";
        if src.iter().filter(code).any(|p| newer(&root.join(p), built)) {
            println!("持ち越しは使わない: 描画のソースがテストの実行ファイルより新しい");
            return None;
        }
        // コンパイラの版、数学関数 (libm) の中身、CPU (wasmtime が機械語を選ぶ)、描画とビルドを変える環境変数
        let rustc = std::process::Command::new("rustc")
            .arg("-vV")
            .output()
            .ok()?
            .stdout;
        let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
        let libm = maps.split_whitespace().find(|x| x.contains("/libm."))?;
        let cpu = std::fs::read_to_string("/proc/cpuinfo").ok()?;
        let cpu: Vec<&str> = cpu
            .lines()
            .filter(|l| l.starts_with("model name") || l.starts_with("flags"))
            .take(2)
            .collect();
        let mut env: Vec<String> = std::env::vars()
            .filter(|(k, _)| {
                k.starts_with("IBGM_")
                    || k.starts_with("CARGO_PROFILE_")
                    || k.ends_with("RUSTFLAGS")
            })
            .filter(|(k, _)| {
                ![
                    "IBGM_SONG_CACHE",
                    "IBGM_GENRES",
                    "IBGM_TEST_JOBS",
                    "IBGM_BLESS",
                ]
                .contains(&k.as_str())
            })
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        env.sort();
        let key = format!(
            "{} {} {:016x} {cpu:?} {env:?} {} {}",
            xtask::src_hash(&root, &src).ok()?,
            String::from_utf8_lossy(&rustc),
            fnv(&std::fs::read(libm).ok()?),
            cfg!(debug_assertions),
            cfg!(feature = "static-builtin"),
        );
        std::fs::create_dir_all(&dir).ok()?;
        // 期限の過ぎたものを消す (このフォルダには持ち越しだけを置く)
        for e in std::fs::read_dir(&dir).ok()?.flatten() {
            let old = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok());
            if old.is_some_and(|t| t > KEEP) && e.path().extension().is_some_and(|x| x == "song") {
                let _ = std::fs::remove_file(e.path());
            }
        }
        Some((dir, key))
    };
    CARRY.get_or_init(init)
}

/// `p` (ファイルかフォルダ) に、`t` より新しい Rust のソースがある (読めなければあるとみなす)
fn newer(p: &Path, t: SystemTime) -> bool {
    if p.is_dir() {
        return std::fs::read_dir(p).map_or(true, |d| d.flatten().any(|e| newer(&e.path(), t)));
    }
    p.extension().is_some_and(|x| x == "rs")
        && p.metadata()
            .and_then(|m| m.modified())
            .map_or(true, |m| m > t)
}

fn fnv(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)
    })
}

/// 譜面 `s` を描いて測る `f` の結果を、前に同じ材料・同じ譜面で測っていればそれで済ませる (`IBGM_SONG_CACHE` のときだけ)。
/// `tag` は測る値の種類
pub(super) fn carried<T: Serialize + DeserializeOwned + PartialEq>(
    tag: &str,
    s: &Score,
    f: impl FnOnce() -> T,
) -> T {
    let Some(((dir, mat), yaml)) = carry().as_ref().zip(serde_saphyr::to_string(s).ok()) else {
        return f();
    };
    let day = SystemTime::UNIX_EPOCH
        .elapsed()
        .map_or(0, |t| t.as_secs() / 86_400);
    carried_in(dir, &format!("{mat}\n{tag}\n{yaml}"), day, f)
}

/// [`carried`] の中身。鍵の漏れを見つけるため、1/16 は (日 `day` ごとに順に) 持ち越しがあっても描き直して比べる
fn carried_in<T: Serialize + DeserializeOwned + PartialEq>(
    dir: &Path,
    key: &str,
    day: u64,
    f: impl FnOnce() -> T,
) -> T {
    let key = fnv(key.as_bytes());
    let path = dir.join(format!("{key:016x}.song"));
    let old = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_saphyr::from_str::<T>(&t).ok());
    if let Some(x) = old {
        if key % 16 == day % 16 {
            assert!(
                f() == x,
                "持ち越した値と描き直した値が違う (鍵に入れていない材料がある): {}",
                path.display()
            );
        }
        return x;
    }
    let new = f();
    // 読み直して同じ値になるものだけを、途中の形を見せずに置く (NaN は同じにならないので残らない)
    if let Ok(text) = serde_saphyr::to_string(&new)
        && serde_saphyr::from_str::<T>(&text).is_ok_and(|x| x == new)
    {
        let tmp = path.with_extension(std::process::id().to_string());
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
    new
}

/// 持ち越し: 同じ鍵なら測り直さず同じ値、鍵が違えば測り直す。NaN のある値は残さない。描き直して比べる日に値が違えば落ちる
#[test]
fn carried_values() {
    let dir = std::env::temp_dir().join(format!("ibgm-carried-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let day = |key: &str, off: u64| fnv(key.as_bytes()) % 16 + off;
    let x = vec![-15.123456789012345, 0.1 + 0.2, f64::NEG_INFINITY];
    let get = |key: &str, off: u64, v: &[f64]| carried_in(&dir, key, day(key, off), || v.to_vec());
    assert_eq!(get("a", 1, &x), x);
    assert_eq!(get("a", 1, &[0.0]), x, "同じ鍵");
    assert_eq!(get("b", 1, &[0.0]), [0.0], "違う鍵");
    assert!(get("nan", 1, &[f64::NAN])[0].is_nan());
    assert_eq!(get("nan", 1, &[1.0]), [1.0], "NaN は残さない");
    let check = |v: &[f64]| std::panic::catch_unwind(|| get("a", 0, v)).is_ok();
    assert!(check(&x) && !check(&[0.0]), "描き直して比べる日");
    std::fs::remove_dir_all(&dir).unwrap();
}
