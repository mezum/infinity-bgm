//! 音源の改善の前後を比べる基準 (docs/sound_baseline.md)。指標の定義・目安・結果は文書の側に書く。
//! `scripts/heavy.sh cargo test --release -p ibgm-compose --features reports -- --ignored sound_baseline --nocapture`
//! (`IBGM_GENRES` で全ジャンルの表のジャンルを絞れる。3 系統の表は絞らない)

use super::super::common::*;
use super::super::sound::*;
use super::sound::inst_key;
use crate::compose::*;
use crate::fx::FxSpec;
use crate::score::{Follow, Instrument, Placement, Pos, Score, Track};
use crate::synth::{ModDst, ModSrc};
use std::collections::BTreeSet;

/// 3 系統の代表 (hardstyle 系は euphoric と rawstyle。単独の hardstyle のジャンルは無い。旧 hardstyle は euphoric)
const FOCUS: [Genre; 4] = [
    Genre::Eurobeat,
    Genre::Uplifting,
    Genre::Euphoric,
    Genre::Rawstyle,
];
/// 曲間の音色の種類を数える曲数 (譜面だけ見るので軽い)
const VARIETY_SEEDS: u64 = 20;
/// 単独で描くまとまり: リード (主旋律とその層・リフ)、ベース、キック (hardstyle 系はドロップの低域をキックの尾が担う)
const STEMS: [&str; 3] = ["lead", "bass", "kick"];

fn stem_of(name: &str) -> Option<usize> {
    if name == "lead" || name == "riff" || LAYERS.contains(&name) || LEAD_LAYERS.contains(&name) {
        Some(0)
    } else if BASSES.contains(&name) {
        Some(1)
    } else if name == "kick" {
        Some(2)
    } else {
        None
    }
}

/// ローパスの境目 (Hz): オクターブ帯 (44〜11360 の倍々) と、割合の境目 (120・300・600・4k・8k)
const EDGES: [f64; 14] = [
    44.0, 88.0, 120.0, 177.0, 300.0, 355.0, 600.0, 710.0, 1420.0, 2840.0, 4000.0, 5680.0, 8000.0,
    11360.0,
];
fn edge(f: f64) -> usize {
    EDGES.iter().position(|&x| x == f).unwrap()
}

/// 4 倍のオーバーサンプリングで見るサンプル間のピーク (BS.1770 のトゥルーピークの近似)。16 タップの窓付き sinc
struct TruePeak {
    h: [[f64; 16]; 3],
    x: [[f64; 16]; 2],
    peak: f64,
}

impl TruePeak {
    fn new() -> TruePeak {
        let h = std::array::from_fn(|p| {
            std::array::from_fn(|j| {
                let d = j as f64 - 7.0 - (p + 1) as f64 / 4.0;
                let w = 0.5 + 0.5 * (std::f64::consts::PI * d / 8.0).cos();
                let s = std::f64::consts::PI * d;
                w * s.sin() / s
            })
        });
        TruePeak {
            h,
            x: [[0.0; 16]; 2],
            peak: 0.0,
        }
    }
    fn push(&mut self, v: [f64; 2]) {
        for (x, v) in self.x.iter_mut().zip(v) {
            x.copy_within(1.., 0);
            x[15] = v;
            self.peak = self.peak.max(v.abs());
            for h in &self.h {
                let y: f64 = h.iter().zip(x.iter()).map(|(a, b)| a * b).sum();
                self.peak = self.peak.max(y.abs());
            }
        }
    }
}

/// ステレオの 1 系統 (マスター、またはトラックのまとまりのマスター前の寄与) を流しながら解析する
struct Ana {
    lp: [[Bq; 4]; 14],
    below: [f64; 14],
    /// モノ ((L+R)/2) のエネルギー
    total: f64,
    lo: [[Bq; 4]; 2],
    /// [LL, RR, LR] (全帯域と 150 Hz 未満)
    st: [f64; 3],
    st150: [f64; 3],
    side: f64,
    peak: f64,
    sq: f64,
    n: usize,
    /// 10 ms ごとの L² + R²
    fr: Vec<f64>,
    cur: f64,
    /// マスターだけ: K 特性 (L/R)、100 ms ごとの平均二乗 (L + R)、トゥルーピーク
    k: Option<[[Bq; 2]; 2]>,
    kacc: f64,
    kblk: Vec<f64>,
    tp: Option<TruePeak>,
}

/// 解析の結果 (dB は全体比。帯域・傾き・重心はモノ)
#[derive(Clone, Copy, Default)]
struct Sum {
    rms: f64,
    /// 鳴っている 10 ms (最大の -40 dB 以上) だけの RMS
    rms_act: f64,
    peak: f64,
    tp: f64,
    lufs: f64,
    /// 傾き (dB/oct): パワースペクトル密度の換算 (オクターブ帯の傾き − 3。ピンクノイズで −3)
    slope: f64,
    centroid: f64,
    lo120: f64,
    mid: f64,
    mud: f64,
    hi4k: f64,
    hi8k: f64,
    corr: f64,
    corr150: f64,
    sm: f64,
}

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-20).log10()
}

impl Ana {
    fn new(master: bool) -> Ana {
        Ana {
            lp: EDGES.map(|f| [Bq::lp(f); 4]),
            below: [0.0; 14],
            total: 0.0,
            lo: [[Bq::lp(150.0); 4]; 2],
            st: [0.0; 3],
            st150: [0.0; 3],
            side: 0.0,
            peak: 0.0,
            sq: 0.0,
            n: 0,
            fr: vec![],
            cur: 0.0,
            k: master.then(|| [k_weight(), k_weight()]),
            kacc: 0.0,
            kblk: vec![],
            tp: master.then(TruePeak::new),
        }
    }

    fn push(&mut self, l: f32, r: f32) {
        let (l, r) = (l as f64, r as f64);
        let m = 0.5 * (l + r);
        self.total += m * m;
        for (f, b) in self.lp.iter_mut().zip(&mut self.below) {
            let y = f.iter_mut().fold(m, |y, q| q.run(y));
            *b += y * y;
        }
        let a = self.lo[0].iter_mut().fold(l, |y, q| q.run(y));
        let c = self.lo[1].iter_mut().fold(r, |y, q| q.run(y));
        for (acc, (x, y)) in [(&mut self.st, (l, r)), (&mut self.st150, (a, c))] {
            acc[0] += x * x;
            acc[1] += y * y;
            acc[2] += x * y;
        }
        self.side += (0.5 * (l - r)).powi(2);
        self.peak = self.peak.max(l.abs()).max(r.abs());
        let e = l * l + r * r;
        self.sq += e;
        self.cur += e;
        self.n += 1;
        if self.n.is_multiple_of(BAL_FRAME) {
            self.fr.push(self.cur);
            self.cur = 0.0;
        }
        if let Some(k) = &mut self.k {
            let kl = k[0].iter_mut().fold(l, |y, q| q.run(y));
            let kr = k[1].iter_mut().fold(r, |y, q| q.run(y));
            self.kacc += kl * kl + kr * kr;
            if self.n.is_multiple_of(4800) {
                self.kblk.push(self.kacc / 4800.0);
                self.kacc = 0.0;
            }
        }
        if let Some(t) = &mut self.tp {
            t.push([l, r]);
        }
    }

    /// 鳴っていなければ None
    fn sum(&self) -> Option<Sum> {
        if self.total <= 1e-12 {
            return None;
        }
        let t = self.total;
        let b = |f: f64| self.below[edge(f)];
        // 177〜11360 Hz の 1 オクターブ帯 6 つ (master_bands の傾きと同じ帯)
        let oct = [177.0, 355.0, 710.0, 1420.0, 2840.0, 5680.0, 11360.0];
        let ys: Vec<f64> = oct
            .windows(2)
            .map(|w| db((b(w[1]) - b(w[0])) / t))
            .collect();
        let mx = (ys.len() as f64 - 1.0) / 2.0;
        let my = ys.iter().sum::<f64>() / ys.len() as f64;
        let (num, den) = ys.iter().enumerate().fold((0.0, 0.0), |a, (i, y)| {
            let dx = i as f64 - mx;
            (a.0 + dx * (y - my), a.1 + dx * dx)
        });
        // 重心: オクターブ帯 (<44、44〜88、…、5680〜11360、>11360) のエネルギーで中心周波数を重みづけた平均
        let cuts = [
            44.0, 88.0, 177.0, 355.0, 710.0, 1420.0, 2840.0, 5680.0, 11360.0,
        ];
        let (mut prev, mut cen) = (0.0, 0.0);
        for (i, &f) in cuts.iter().chain([f64::INFINITY].iter()).enumerate() {
            let x = if f.is_finite() { b(f) } else { t };
            cen += (x - prev).max(0.0) * 31.25 * 2f64.powi(i as i32);
            prev = x;
        }
        let corr = |a: &[f64; 3]| a[2] / (a[0] * a[1]).sqrt().max(1e-20);
        let act: Vec<f64> = {
            let mx = self.fr.iter().cloned().fold(0.0, f64::max);
            self.fr.iter().cloned().filter(|&x| x > mx * 1e-4).collect()
        };
        let rms_act = db(act.iter().sum::<f64>() / (act.len().max(1) * BAL_FRAME * 2) as f64);
        let lufs = (!self.kblk.is_empty()).then(|| {
            let z: Vec<f64> = self
                .kblk
                .windows(4)
                .map(|w| w.iter().sum::<f64>() / 4.0)
                .collect();
            let l = |x: f64| -0.691 + db(x);
            let gate = |th: f64| -> Vec<f64> { z.iter().cloned().filter(|&x| l(x) > th).collect() };
            let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
            let rel = l(mean(&gate(-70.0))) - 10.0;
            l(mean(&gate(rel.max(-70.0))))
        });
        Some(Sum {
            rms: db(self.sq / (2 * self.n) as f64),
            rms_act,
            peak: 20.0 * self.peak.max(1e-10).log10(),
            tp: self
                .tp
                .as_ref()
                .map_or(f64::NAN, |x| 20.0 * x.peak.max(1e-10).log10()),
            lufs: lufs.unwrap_or(f64::NAN),
            slope: num / den - 3.0,
            centroid: cen / t,
            lo120: db(b(120.0) / t),
            mid: db((b(4000.0) - b(120.0)) / t),
            mud: db((b(600.0) - b(300.0)) / t),
            hi4k: db((t - b(4000.0)) / t),
            hi8k: db((t - b(8000.0)) / t),
            corr: corr(&self.st),
            corr150: corr(&self.st150),
            // モノ (Side が 0) は −60 にそろえる
            sm: db(self.side / t).max(-60.0),
        })
    }
}

/// 曲を最後まで描画し、マスターの出力と `STEMS` のまとまりの寄与 (volume / pan 後・マスター前) を解析する
fn analyze(s: &Score, stems: bool) -> (Sum, Vec<Option<Sum>>) {
    // 寄与を測るときは、共有の空間 (段 7) をトラックのインサートに戻す (残響をそれぞれのまとまりに数える。
    // ギャップの尾のバスのオートメーションは外れるので、マスターの値もこの譜面で測る)
    let s = &if stems { inline_space(s) } else { s.clone() };
    let mut r = crate::render::Renderer::new(s).unwrap();
    let total = r.meta().total_frames as usize;
    let k = if stems { STEMS.len() } else { 0 };
    let group: Vec<usize> = s
        .tracks
        .iter()
        .map(|t| stem_of(&t.name).filter(|_| stems).unwrap_or(usize::MAX))
        .collect();
    let group = by_input(s, &group);
    let block = BAL_FRAME * 20;
    let mut out = vec![0.0; block * 2];
    let mut st = vec![vec![0.0; block * 2]; k];
    let mut master = Ana::new(true);
    let mut ana: Vec<Ana> = (0..k).map(|_| Ana::new(false)).collect();
    let mut done = 0;
    while done < total {
        let n = r.render_stems(&mut out[..block.min(total - done) * 2], &group, &mut st);
        if n == 0 {
            break;
        }
        for f in out[..n * 2].chunks(2) {
            master.push(f[0], f[1]);
        }
        for (a, x) in ana.iter_mut().zip(&st) {
            for f in x[..n * 2].chunks(2) {
                a.push(f[0], f[1]);
            }
        }
        done += n;
    }
    (master.sum().unwrap(), ana.iter().map(Ana::sum).collect())
}

/// 曲のトラック `name` (音源とチェーン。サイドチェインと、`keep` が偽のエフェクトは外す) だけで `notes` を鳴らす。
/// 度数 1 は A3 (220 Hz)、`octave` はそこからのオクターブ。`buses` なら、そのトラックが送るバス (共有の残響) も鳴らす
/// (チェーンに `keep` が偽のエフェクトのあるバスは外す。バスのオートメーションは外す)
fn solo(
    s: &Score,
    name: &str,
    notes: &str,
    bars: u32,
    octave: i32,
    buses: bool,
    keep: impl Fn(&FxSpec) -> bool,
) -> Option<Vec<f32>> {
    let mut x = one_score("{type: synth}", notes, bars);
    let mut t = s.tracks.iter().find(|t| t.name == name)?.clone();
    if matches!(t.inst, Instrument::Drum(_)) {
        return None;
    }
    t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()) && keep(f));
    t.pan = 0.0;
    t.clips = vec![Placement {
        clip: "c".into(),
        at: Pos::START,
        loops: 1,
        transpose: 0,
        octave,
        follow: Follow::None,
        param: None,
        ahead: 0.0,
    }];
    x.tracks = vec![t];
    if buses {
        x.buses = s.buses.clone();
        x.buses.retain(|b| b.fx.iter().all(&keep));
        for b in &mut x.buses {
            b.clips.clear();
        }
    }
    x.prune_buses();
    Some(crate::render(&x).unwrap().pcm)
}

/// 窓 (4 項の Blackman-Harris、サイドローブ −92 dB) を掛けたパワースペクトル (長さは 2 の冪)
fn spectrum(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let tau = std::f64::consts::TAU;
    let mut re: Vec<f64> = x
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let p = tau * i as f64 / (n - 1) as f64;
            v * (0.35875 - 0.48829 * p.cos() + 0.14128 * (2.0 * p).cos()
                - 0.01168 * (3.0 * p).cos())
        })
        .collect();
    let mut im = vec![0.0; n];
    super::super::common::fft(&mut re, &mut im);
    (0..=n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect()
}

/// 単音 (発音の 0.5 秒後から 16384 サンプル、モノ) の 40 Hz〜20 kHz で、倍音の格子 (`grid` の整数倍) から外れた成分:
/// (外れた成分のエネルギーの全体比 dB, いちばん強い成分に対する外れた成分の最大 dB)。格子からの許容は
/// 25 Hz + 周波数 × (デチューン `cents` の 1.5 倍 + 5 セント) (ユニゾンの広がりとビブラートを倍音に数えるため)
fn inharmonic(pcm: &[f32], grid: f64, cents: f64) -> (f64, f64) {
    let at = 24_000;
    let n = 16_384;
    let x: Vec<f64> = pcm[at * 2..(at + n) * 2]
        .chunks(2)
        .map(|f| 0.5 * (f[0] + f[1]) as f64)
        .collect();
    let p = spectrum(&x);
    let df = 48_000.0 / n as f64;
    let r = 2f64.powf((1.5 * cents + 5.0) / 1200.0) - 1.0;
    let (mut all, mut off, mut top, mut off_top) = (0.0, 0.0, 0f64, 0f64);
    for (k, &v) in p.iter().enumerate() {
        let f = k as f64 * df;
        if !(40.0..=20_000.0).contains(&f) {
            continue;
        }
        let h = (f / grid).round().max(1.0) * grid;
        all += v;
        top = top.max(v);
        if (f - h).abs() > 25.0 + h * r {
            off += v;
            off_top = off_top.max(v);
        }
    }
    (db(off / all), db(off_top / top))
}

/// 曲のトラック `name` で A3 から `octave` 上の単音を鳴らした非調波成分 (トラックが無い・ドラムなら None)
/// 音程を動かす変調 (ビブラート・発音の頭の音程の落とし) とノイズの混ぜ込みは外す (揺れと息を折り返しに数えないため)。
/// 時間で動くもの (空間系・揺れ系のエフェクト、LFO・ステップ型 LFO の変調) も外す ([`steady`]。docs/sound_baseline.md「発振器の折り返し」)
fn alias_of(s: &Score, name: &str, octave: i32) -> Option<(f64, f64)> {
    alias_with(s, name, octave, steady)
}

/// 単音の間に時間で動いて倍音の格子の外に側帯波や残響を出すもの (折り返しではない) を外す: リバーブ・ディレイ・
/// コーラスなどの揺れ系のエフェクトと、LFO・ステップ型 LFO の変調、フィルタの LFO
fn steady(t: &mut Track) {
    t.fx.retain(|f| {
        !matches!(
            f.name(),
            "reverb" | "delay" | "chorus" | "phaser" | "flanger" | "autopan" | "tremolo"
        )
    });
    if let Instrument::Synth(p) = &mut t.inst {
        p.mods
            .retain(|m| !matches!(m.src, ModSrc::Lfo1 | ModSrc::Lfo2 | ModSrc::Step));
        p.filter.lfo_depth = 0.0;
    }
}

/// [`alias_of`] の前に、トラックを `edit` で書き換える (段を外して測る `alias_stages` 用)
fn alias_with(s: &Score, name: &str, octave: i32, edit: impl Fn(&mut Track)) -> Option<(f64, f64)> {
    let mut x = s.clone();
    let t = x.tracks.iter_mut().find(|t| t.name == name)?;
    edit(t);
    // 格子を f0/2 にする音: サブ、オクターブ上以外の osc2 (1 オクターブ下・5 度上は f0/2 の整数倍に乗る)
    let (cents, half) = match &mut t.inst {
        Instrument::Synth(p) => {
            p.mods.retain(|m| m.dst != ModDst::Pitch);
            p.noise = 0.0;
            let o2 = p.osc2_level > 0.0 && !(p.osc2_pitch >= 0.0 && p.osc2_pitch % 12.0 == 0.0);
            (p.detune as f64 * 100.0, p.sub > 0.0 || o2)
        }
        _ => (0.0, false),
    };
    let pcm = solo(&x, name, "1:1 | .:1", 2, octave, false, |_| true)?;
    // ponytail: 格子は f0 か f0/2 だけ。arp・非整数比の FM・ノイズは外れた成分に数える
    let f0 = 220.0 * 2f64.powi(octave);
    Some(inharmonic(&pcm, if half { f0 / 2.0 } else { f0 }, cents))
}

/// リードの残響の比: `LEAD_PHRASE` をリバーブ・ディレイ込みと抜きで描画した差のエネルギーの、抜きに対する比 (dB)。
/// 込みは共有のバスへの送りも含む
fn wet_of(s: &Score) -> Option<f64> {
    let a = solo(s, "lead", LEAD_PHRASE, 3, 1, true, |_| true)?;
    let b = solo(s, "lead", LEAD_PHRASE, 3, 1, true, |f| {
        !matches!(f.name(), "reverb" | "delay")
    })?;
    let e = |v: &mut dyn Iterator<Item = f64>| v.map(|x| x * x).sum::<f64>();
    let d = e(&mut a.iter().zip(&b).map(|(x, y)| (x - y) as f64));
    Some(db(d / e(&mut b.iter().map(|x| *x as f64))))
}

/// 譜面から読むリード (`lead`) の音色: (ユニゾン数, デチューン (セント、片側), 配分, 広がり, 中央以外の音量) か音源の名前
fn lead_patch(s: &Score) -> String {
    match s.tracks.iter().find(|t| t.name == "lead").map(|t| &t.inst) {
        Some(Instrument::Synth(p)) => format!(
            "{} | {:.0} | {:.2} | {:.2} | {:.2}",
            p.unison,
            p.detune * 100.0,
            p.detune_shape,
            p.spread,
            p.uni_mix
        ),
        Some(i) => format!("{} | | | |", inst_key(i)),
        None => "- | | | |".into(),
    }
}

fn mean(v: &[f64]) -> f64 {
    let v: Vec<f64> = v.iter().cloned().filter(|x| x.is_finite()).collect();
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

const MASTER_HEAD: &str = "| LUFS | TP | peak − RMS | 傾き | 重心 Hz | <120 | 120–4k | 300–600 | >4k | >8k | 相関 | 相関 <150 | S − M |";

fn master_row(m: &[Sum]) -> String {
    let f = |g: fn(&Sum) -> f64| mean(&m.iter().map(g).collect::<Vec<_>>());
    format!(
        "| {:.1} | {:.1} | {:.1} | {:.2} | {:.0} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.2} | {:.2} | {:.1} |",
        f(|x| x.lufs),
        f(|x| x.tp),
        f(|x| x.peak - x.rms),
        f(|x| x.slope),
        f(|x| x.centroid),
        f(|x| x.lo120),
        f(|x| x.mid),
        f(|x| x.mud),
        f(|x| x.hi4k),
        f(|x| x.hi8k),
        f(|x| x.corr),
        f(|x| x.corr150),
        f(|x| x.sm),
    )
}

/// 3 系統の代表 4 ジャンル × `SEEDS` の曲 (マスター・リード / ベース / キックの寄与・単音の非調波成分・残響・音色の値) と、
/// 全ジャンルの曲全体の指標・曲間の音色の種類。表は docs/sound_baseline.md に写す
#[test]
#[ignore]
fn sound_baseline() {
    type Focus = (Sum, Vec<Option<Sum>>, [Option<(f64, f64)>; 3], Option<f64>);
    let focus: Vec<(Genre, u64)> = FOCUS
        .into_iter()
        .flat_map(|g| SEEDS.map(|x| (g, x)))
        .collect();
    let others: Vec<(Genre, u64)> = heavy_genres()
        .into_iter()
        .filter(|g| !FOCUS.contains(g))
        .flat_map(|g| SEEDS.map(|x| (g, x)))
        .collect();
    let (fr, or): (Vec<Focus>, Vec<Sum>) = std::thread::scope(|sc| {
        let fh: Vec<_> = focus
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let (m, st) = analyze(&s, true);
                    let al = [
                        alias_of(&s, "lead", 2),
                        alias_of(&s, "lead", 3),
                        alias_of(&s, "bass", 1),
                    ];
                    (m, st, al, wet_of(&s))
                })
            })
            .collect();
        let oh: Vec<_> = others
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    analyze(&generate(g, seed, &Options::default()), false).0
                })
            })
            .collect();
        (
            fh.into_iter().map(|h| h.join().unwrap()).collect(),
            oh.into_iter().map(|h| h.join().unwrap()).collect(),
        )
    });

    println!("\n## 3 系統: マスター (曲ごと)\n\n| genre | seed {MASTER_HEAD}");
    println!("|---|---|{}", "---|".repeat(13));
    for ((g, seed), r) in focus.iter().zip(&fr) {
        println!("| {} | {seed} {}", g.id(), master_row(&[r.0]));
    }
    println!("\n## 3 系統: マスター (ジャンルの平均)\n\n| genre {MASTER_HEAD}");
    println!("|---|{}", "---|".repeat(13));
    for g in FOCUS {
        let m: Vec<Sum> = focus
            .iter()
            .zip(&fr)
            .filter(|x| x.0.0 == g)
            .map(|x| x.1.0)
            .collect();
        println!("| {} {}", g.id(), master_row(&m));
    }

    println!(
        "\n## 3 系統: 寄与 (マスター前、ジャンルの平均)\n\n| genre | まとまり | 鳴る所の RMS | peak − 鳴る所の RMS | 傾き | 重心 Hz | <120 | 120–4k | 300–600 | >4k | >8k | 相関 | 相関 <150 | S − M |"
    );
    println!("|---|---|{}", "---|".repeat(12));
    for g in FOCUS {
        for (i, name) in STEMS.iter().enumerate() {
            let v: Vec<Sum> = focus
                .iter()
                .zip(&fr)
                .filter(|x| x.0.0 == g)
                .filter_map(|x| x.1.1[i])
                .collect();
            if v.is_empty() {
                println!("| {} | {name} (無し) |{}", g.id(), " |".repeat(12));
                continue;
            }
            let f = |h: fn(&Sum) -> f64| mean(&v.iter().map(h).collect::<Vec<_>>());
            println!(
                "| {} | {name} ({}) | {:.1} | {:.1} | {:.2} | {:.0} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.2} | {:.2} | {:.1} |",
                g.id(),
                v.len(),
                f(|x| x.rms_act),
                f(|x| x.peak - x.rms_act),
                f(|x| x.slope),
                f(|x| x.centroid),
                f(|x| x.lo120),
                f(|x| x.mid),
                f(|x| x.mud),
                f(|x| x.hi4k),
                f(|x| x.hi8k),
                f(|x| x.corr),
                f(|x| x.corr150),
                f(|x| x.sm),
            );
        }
    }

    println!(
        "\n## 3 系統: リードの音色と非調波成分 (曲ごと)\n\n| genre | seed | リードの音源 | ユニゾン | デチューン (セント) | 配分 | 広がり | 外側の音量 | 層 | 非調波 A5 (比 / 最大) | A6 | ベース A4 | 残響の比 | リバーブの本数 | ディレイの本数 |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for ((g, seed), r) in focus.iter().zip(&fr) {
        let s = generate(*g, *seed, &Options::default());
        let inst = s
            .tracks
            .iter()
            .find(|t| t.name == "lead")
            .map_or("-".into(), |t| inst_key(&t.inst));
        let layers = s
            .tracks
            .iter()
            .filter(|t| stem_of(&t.name) == Some(0))
            .count();
        // トラックとバス (共有の残響) の数
        let count = |n: &str| {
            let has = |fx: &[FxSpec]| fx.iter().any(|f| f.name() == n);
            s.tracks.iter().filter(|t| has(&t.fx)).count()
                + s.buses.iter().filter(|b| has(&b.fx)).count()
        };
        let a = |x: Option<(f64, f64)>| x.map_or("-".into(), |(r, m)| format!("{r:.1} / {m:.1}"));
        println!(
            "| {} | {seed} | {inst} | {} | {layers} | {} | {} | {} | {} | {} | {} |",
            g.id(),
            lead_patch(&s),
            a(r.2[0]),
            a(r.2[1]),
            a(r.2[2]),
            r.3.map_or("-".into(), |x| format!("{x:.1}")),
            count("reverb"),
            count("delay"),
        );
    }

    println!("\n## 全ジャンル: マスター (ジャンルの平均)\n\n| genre {MASTER_HEAD}");
    println!("|---|{}", "---|".repeat(13));
    for g in heavy_genres() {
        let m: Vec<Sum> = if FOCUS.contains(&g) {
            focus
                .iter()
                .zip(&fr)
                .filter(|x| x.0.0 == g)
                .map(|x| x.1.0)
                .collect()
        } else {
            others
                .iter()
                .zip(&or)
                .filter(|x| x.0.0 == g)
                .map(|x| *x.1)
                .collect()
        };
        println!("| {} {}", g.id(), master_row(&m));
    }

    // 曲間・曲内の音色の種類 (譜面だけ)
    println!(
        "\n## 全ジャンル: 音色の種類 ({VARIETY_SEEDS} 曲)\n\n| genre | リードの系統 | リードの値の組 | ベースの系統 | ベースの値の組 | 曲内のリードの系統 (平均) |"
    );
    println!("|---|---|---|---|---|---|");
    for g in heavy_genres() {
        let (mut lk, mut lv, mut bk, mut bv, mut inner) = (
            BTreeSet::new(),
            BTreeSet::new(),
            BTreeSet::new(),
            BTreeSet::new(),
            0usize,
        );
        for seed in 1..=VARIETY_SEEDS {
            let s = generate(g, seed, &Options::default());
            for t in &s.tracks {
                match t.name.as_str() {
                    "lead" => {
                        lk.insert(inst_key(&t.inst));
                        lv.insert(format!("{:?}", t.inst));
                    }
                    "bass" => {
                        bk.insert(inst_key(&t.inst));
                        bv.insert(format!("{:?}", t.inst));
                    }
                    _ => {}
                }
            }
            inner += s
                .tracks
                .iter()
                .filter(|t| stem_of(&t.name) == Some(0))
                .map(|t| inst_key(&t.inst))
                .collect::<BTreeSet<_>>()
                .len();
        }
        println!(
            "| {} | {} | {} | {} | {} | {:.1} |",
            g.id(),
            lk.len(),
            lv.len(),
            bk.len(),
            bv.len(),
            inner as f64 / VARIETY_SEEDS as f64
        );
    }
}

/// 折り返しの切り分け: eurobeat・uplifting・hardstyle 系 (euphoric・rawstyle) の `lead` の単音 (A5・A6) を、段を足しながら測る (非調波の最大 dB)。
/// サイン (計器の床) → 発振器 1 本 → ユニゾン → osc2・サブ → フィルタと変調 → エフェクト (= 3.3 の値)、時間で動くものを
/// 外さない前の計器の値。各段をシンセの `oversample` の前後で。docs/sound_baseline.md「発振器の折り返し」
#[test]
#[ignore]
fn alias_stages() {
    use crate::synth::{FilterMode, Wave};
    type Edit = fn(&mut Track);
    fn bare(t: &mut Track, keep: u32) {
        t.fx.clear();
        if let Instrument::Synth(p) = &mut t.inst {
            if keep < 4 {
                p.filter.mode = FilterMode::Off;
                p.mods.clear();
            }
            if keep < 3 {
                (p.osc2_level, p.sub) = (0.0, 0.0);
            }
            if keep < 2 {
                p.unison = 1;
            }
            if keep < 1 {
                p.osc = Wave::Sine;
            }
        }
    }
    let stages: [(&str, Edit); 7] = [
        ("サイン", |t| bare(t, 0)),
        ("発振器", |t| bare(t, 1)),
        ("+ユニゾン", |t| bare(t, 2)),
        ("+osc2・サブ", |t| bare(t, 3)),
        ("+フィルタ・変調", |t| {
            bare(t, 4);
            steady(t);
        }),
        ("+エフェクト (= 3.3 の値)", steady),
        ("時間で動くものも込み (前の計器)", |_| {}),
    ];
    let jobs: Vec<(Genre, u64)> = FOCUS
        .into_iter()
        .flat_map(|g| SEEDS.map(|x| (g, x)))
        .collect();
    let rows: Vec<String> = std::thread::scope(|sc| {
        let h: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let inst = s
                        .tracks
                        .iter()
                        .find(|t| t.name == "lead")
                        .map_or("-".into(), |t| inst_key(&t.inst));
                    let mut row = format!("| {} | {seed} | {inst} |", g.id());
                    // 各段を、シンセの oversample を外して / 付けて
                    for (_, e) in &stages {
                        for oct in [2, 3] {
                            let v = [false, true].map(|on| {
                                alias_with(&s, "lead", oct, |t| {
                                    e(t);
                                    if let Instrument::Synth(p) = &mut t.inst {
                                        p.oversample = on;
                                    }
                                })
                                .map_or("-".into(), |(_, m)| format!("{m:.1}"))
                            });
                            row += &format!(" {} / {} |", v[0], v[1]);
                        }
                    }
                    row
                })
            })
            .collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    print!("\n| genre | seed | リード |");
    for (n, _) in &stages {
        print!(" {n} A5 (前 / 4 倍) | A6 |");
    }
    println!("\n|---|---|---|{}", "---|".repeat(2 * stages.len()));
    for r in rows {
        println!("{r}");
    }
}

/// 折り返しの切り分け (エフェクト): `lead` の単音 (シンセの `oversample` あり) で、チェーンから 1 段ずつ抜いたときの
/// 非調波の最大 (A5 / A6)
#[test]
#[ignore]
fn alias_fx() {
    let jobs: Vec<(Genre, u64)> = [Genre::Eurobeat, Genre::Uplifting]
        .into_iter()
        .flat_map(|g| SEEDS.map(|x| (g, x)))
        .collect();
    let rows: Vec<String> = std::thread::scope(|sc| {
        let h: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let t = s.tracks.iter().find(|t| t.name == "lead").unwrap();
                    let a = |e: &dyn Fn(&mut Track)| {
                        let e = |t: &mut Track| {
                            if let Instrument::Synth(p) = &mut t.inst {
                                p.oversample = true;
                            }
                            e(t);
                        };
                        let v: Vec<String> = [2, 3]
                            .map(|o| {
                                alias_with(&s, "lead", o, e)
                                    .map_or("-".into(), |x| format!("{:.1}", x.1))
                            })
                            .into();
                        v.join(" / ")
                    };
                    let mut row = format!("| {} | {seed} | full {} |", g.id(), a(&|_| {}));
                    for (i, f) in t.fx.iter().enumerate() {
                        row += &format!(
                            " -{} {} |",
                            f.name(),
                            a(&|t: &mut Track| {
                                t.fx.remove(i);
                            })
                        );
                    }
                    row
                })
            })
            .collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for r in rows {
        println!("{r}");
    }
}

/// 歪みの 4 倍の棚卸し: 3 系統の 4 ジャンルの、4 倍 (`oversample: true`) の歪み (drive・hardclip) のあるトラックごとに、
/// 歪みの 4 倍を付けた / 外した単音 (A4・A5) の非調波の最大 (dB) と、歪みの 4 倍に加えてシンセの内側 4 倍も付けた値。
/// ドラム (キック) は単音の格子が無いので、4 小節の 1 拍目の打撃を付けた / 外した描画の差のエネルギーの比 (dB)
#[test]
#[ignore]
fn drive_os_inventory() {
    /// 4 倍 (`oversample: true`) の段か
    fn os(f: &FxSpec) -> bool {
        serde_saphyr::to_string(f)
            .unwrap()
            .contains("oversample: true")
    }
    // 4 倍の段を外す (付いていない段はそのまま)
    fn os_off(t: &mut Track) {
        for f in t.fx.iter_mut().filter(|f| os(f)) {
            let y = serde_saphyr::to_string(&*f).unwrap();
            *f = serde_saphyr::from_str(&y.replace("oversample: true", "oversample: false"))
                .unwrap();
        }
    }
    fn synth_os(t: &mut Track) {
        if let Instrument::Synth(p) = &mut t.inst {
            p.oversample = true;
        }
    }
    // ドラムの打撃を描画する (サイドチェインを外す)
    fn hits(s: &Score, name: &str, edit: fn(&mut Track)) -> Vec<f32> {
        let mut x = one_score("{type: synth}", "x:4 .:4 .:2", 4);
        let mut t = s.tracks.iter().find(|t| t.name == name).unwrap().clone();
        t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
        steady(&mut t);
        edit(&mut t);
        t.pan = 0.0;
        t.clips = vec![Placement {
            clip: "c".into(),
            at: Pos::START,
            loops: 4,
            transpose: 0,
            octave: 0,
            follow: Follow::None,
            param: None,
            ahead: 0.0,
        }];
        x.tracks = vec![t];
        x.prune_buses();
        crate::render(&x).unwrap().pcm
    }
    let jobs: Vec<(Genre, u64)> = FOCUS
        .into_iter()
        .flat_map(|g| SEEDS.map(|x| (g, x)))
        .collect();
    let rows: Vec<Vec<String>> = std::thread::scope(|sc| {
        let h: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| {
                crate::test_jobs::spawn(sc, move || {
                    let s = generate(g, seed, &Options::default());
                    let mut rows = vec![];
                    for t in &s.tracks {
                        let os: Vec<String> =
                            t.fx.iter()
                                .filter(|f| os(f))
                                .map(|f| f.name().to_string())
                                .collect();
                        if os.is_empty() {
                            continue;
                        }
                        let v: Vec<String> = if matches!(t.inst, Instrument::Drum(_)) {
                            let (a, b) = (hits(&s, &t.name, |_| {}), hits(&s, &t.name, os_off));
                            let e =
                                |v: &mut dyn Iterator<Item = f64>| v.map(|x| x * x).sum::<f64>();
                            let d = e(&mut a.iter().zip(&b).map(|(x, y)| (x - y) as f64));
                            vec![format!(
                                "差 {:.1}",
                                db(d / e(&mut a.iter().map(|x| *x as f64)))
                            )]
                        } else {
                            let edits: [fn(&mut Track); 3] = [
                                steady,
                                |t| {
                                    steady(t);
                                    os_off(t);
                                },
                                |t| {
                                    steady(t);
                                    synth_os(t);
                                },
                            ];
                            edits
                                .iter()
                                .flat_map(|e| [1, 2].map(|o| (e, o)))
                                .map(|(e, o)| {
                                    alias_with(&s, &t.name, o, e)
                                        .map_or("-".into(), |x| format!("{:.1}", x.1))
                                })
                                .collect()
                        };
                        rows.push(format!(
                            "| {} | {seed} | {} | {} | {} | {} |",
                            g.id(),
                            t.name,
                            inst_key(&t.inst),
                            os.join("・"),
                            v.join(" | ")
                        ));
                    }
                    rows
                })
            })
            .collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!(
        "| genre | seed | トラック | 音源 | 4 倍の段 | 4 倍 A4 | 4 倍 A5 | 外す A4 | 外す A5 | +内側 4 倍 A4 | +内側 4 倍 A5 |\n|---|---|---|---|---|---|---|---|---|---|---|"
    );
    for r in rows.iter().flatten() {
        println!("{r}");
    }
}

/// 計器の確かめ: 1 kHz・0 dBFS のサインを両チャンネルに入れると 0 LUFS (BS.1770 の定義)。12 kHz (fs/4) のサインを
/// 45° ずらして標本化すると標本の peak は −3 dB、トゥルーピークは 0 dB
#[test]
fn baseline_meters() {
    let mut a = Ana::new(true);
    for i in 0..48_000 * 3 {
        let v = (std::f64::consts::TAU * 1000.0 * i as f64 / 48_000.0).sin() as f32;
        a.push(v, v);
    }
    let lufs = a.sum().unwrap().lufs;
    assert!(lufs.abs() < 0.1, "{lufs}");
    let mut a = Ana::new(true);
    for i in 0..48_000 {
        let v = (std::f64::consts::FRAC_PI_2 * i as f64 + std::f64::consts::FRAC_PI_4).sin() as f32;
        a.push(v, v);
    }
    let x = a.sum().unwrap();
    assert!(
        (x.peak + 3.01).abs() < 0.05 && x.tp.abs() < 0.3,
        "{} {}",
        x.peak,
        x.tp
    );
}
