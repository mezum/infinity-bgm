//! 時間伸縮: 描画済みのステレオ PCM を、音程を保ったまま 0.92〜1.08 倍のテンポで読む。
//!
//! 方式は WSOLA の変形 (docs/tempo_stretch.md)。曲の PCM は全部メモリにあるので、入力を溜めるバッファは要らず、
//! 呼ぶ側が毎フレーム渡す「公称の位置」p (伸縮しない読み出しなら読むはずの曲のフレーム) の近くを直接読む。
//!
//! - 読み出し位置 r は 1 フレームに q = v / s (v は p の進み、s は伸縮の倍率) ずつ進む。通常は q = 1 で、
//!   元の音程のまま読む。p との差 (ずれ) が [`DEV_MAX`] を超えたら、ずれを戻す向きに [`SEEK`] の範囲で
//!   波形が最もよく続く位置を相互相関で探し、[`XF`] フレームのクロスフェードで継ぐ (継ぎ目)
//! - 立ち上がり (オンセット、曲ごとに [`onsets`] で前もって求める) の直前では、新しい読み出しが公称位置と
//!   同時に立ち上がりへ来るように継ぎ、クロスフェードを立ち上がりの手前で終える。立ち上がりは 1 回だけ鳴り、
//!   低域の立ち上がり (キック) は伸縮しない場合と同じ時刻ちょうど (二重にならず、拍がずれない)、それ以外 (ハイハット
//!   など) は低域の位相が続く位置を ±[`RESET_TOL`] の範囲で選ぶ。普通の継ぎ目は立ち上がりの近くに作らない
//! - 倍率がちょうど 1 で、ずれが 0 の間は「固定」状態で、出力は伸縮しない読み出し ([`read`]) そのもの (ビット一致)。
//!   倍率が 1 に戻ったら、次の立ち上がり (無ければ [`CONVERGE_WAIT`] 後) でずれを 0 に戻して固定に戻る
//! - p が飛んだ (ループ・スクラッチの弾き) ら、飛ぶ前の続きから新しい位置へクロスフェードする
//! - 確保・ロックはしない。相関の計算はスタック上の配列で行う

use std::f32::consts::PI;

/// 伸縮器が対応する範囲 (倍率 1 ± 8%)。DJ が実際に使うのはこれより狭い [`crate::dj::MAX_DJ_STRETCH`] (± 5%)
pub const MAX_STRETCH: f64 = 0.08;
/// 継ぎ目のクロスフェードの長さ (フレーム、約 8 ms)
pub const XF: usize = 384;
/// 継ぎ目を探す範囲 (フレーム、約 10 ms)。ずれを戻す向きにこの幅、反対向きに 1/4
pub const SEEK: usize = 480;
/// 公称位置からのずれ (フレーム) がこれを超えたら継ぐ (約 10 ms)
pub const DEV_MAX: f64 = 480.0;
/// 立ち上がりの何フレーム前までにクロスフェードを終えるか
const MARGIN: f64 = 64.0;
/// 低域でない立ち上がり (ハイハット・スネアなど) で合わせるときに、波形の続きを優先して公称位置から
/// 動かしてよい幅 (フレーム、5 ms)。低域の立ち上がり (キック) は公称位置ちょうどに合わせる。
/// 0 にするとベースの位相が立ち上がりごとに飛んで低域が痩せ、広げると拍がずれる (docs/tempo_stretch.md)
const RESET_TOL: usize = 240;
/// 立ち上がりでのずれがこれ以下なら継がない (フレーム、0.33 ms。継ぎ目を減らす)
const RESET_MIN: f64 = 16.0;
/// 倍率が 1 に戻ってから、立ち上がりを待たずにずれを 0 に戻すまでのフレーム数 (0.5 秒)
const CONVERGE_WAIT: u32 = 24_000;
/// 1 フレームの p の進みがこれ以上変わったら「飛んだ」とみなす
const JUMP: f64 = 0.5;
/// 継ぎ目を作るのは q がこの範囲 (1 ± 0.25) のとき。スクラッチのような大きな可変速の間は作らない
const SPLICE_Q: f64 = 0.25;

#[inline]
fn hermite(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + y1
}

/// インターリーブのステレオ PCM のフレーム位置 f を 4 点エルミート補間で読む (範囲の外は無音)
#[inline]
pub fn read(pcm: &[f32], f: f64) -> (f32, f32) {
    let fi = f.floor();
    let t = (f - fi) as f32;
    let i = fi as i64;
    let n = (pcm.len() / 2) as i64;
    let s = |k: i64| {
        if (0..n).contains(&k) {
            let k = k as usize * 2;
            (pcm[k], pcm[k + 1])
        } else {
            (0.0, 0.0)
        }
    };
    if t == 0.0 {
        return s(i);
    }
    let (y0, y1, y2, y3) = (s(i - 1), s(i), s(i + 1), s(i + 2));
    (
        hermite(y0.0, y1.0, y2.0, y3.0, t),
        hermite(y0.1, y1.1, y2.1, y3.1, t),
    )
}

/// 立ち上がりの検出のブロック (フレーム、約 2.7 ms)
const BLOCK: usize = 128;

/// 立ち上がり (オンセット): (フレーム位置, 低域の立ち上がり = キックなど)
pub type Onset = (u64, bool);

/// 立ち上がりを求める。128 フレームのブロックのエネルギー (全帯域と、1 次差分 = 高域寄り) が、
/// 2〜4 ブロック前の最大の 4 倍 (+6 dB) を超えたブロックの 1 つ前のブロックの頭 (立ち上がりが始まり得る最も早い位置)。
/// 間隔は 40 ms 以上。低域 (約 150 Hz 以下) のエネルギーもそこから 4 ブロック以内に 4 倍を超えていれば低域の立ち上がり。
/// 曲の読み込み時 (ワーカースレッド) に 1 回だけ求める
pub fn onsets(pcm: &[f32]) -> Vec<Onset> {
    let nb = pcm.len() / 2 / BLOCK;
    let (mut full, mut hf, mut lo) = (vec![0f32; nb], vec![0f32; nb], vec![0f32; nb]);
    let (mut pl, mut pr) = (0f32, 0f32);
    let k1 = 1.0 - (-std::f32::consts::TAU * 150.0 / 48_000.0).exp();
    let (mut y1, mut y2) = (0f32, 0f32);
    for (k, b) in pcm.as_chunks::<{ BLOCK * 2 }>().0.iter().enumerate() {
        for f in b.as_chunks::<2>().0 {
            full[k] += f[0] * f[0] + f[1] * f[1];
            hf[k] += (f[0] - pl).powi(2) + (f[1] - pr).powi(2);
            (pl, pr) = (f[0], f[1]);
            y1 += (f[0] + f[1] - y1) * k1;
            y2 += (y1 - y2) * k1;
            lo[k] += y2 * y2;
        }
    }
    // -50 dBFS (全帯域) / -60 dBFS (差分) / -40 dBFS (低域) 未満は無視する
    let floor = [1e-5, 1e-6, 1e-4].map(|f: f32| f * (2 * BLOCK) as f32);
    const GAP: usize = 15; // 40 ms
    let mut v: Vec<Onset> = vec![];
    let mut last = 0usize;
    for k in 4..nb {
        let base = |e: &[f32]| e[k - 4].max(e[k - 3]).max(e[k - 2]);
        let rise = |e: &[f32], fl: f32| e[k] > fl && e[k] > 4.0 * base(e);
        if (rise(&full, floor[0]) || rise(&hf, floor[1])) && (v.is_empty() || k - last >= GAP) {
            let b = base(&lo);
            let low = lo[k..(k + 4).min(nb)]
                .iter()
                .any(|&e| e > floor[2] && e > 4.0 * b);
            v.push((((k - 1) * BLOCK) as u64, low));
            last = k;
        }
    }
    v
}

/// 1 デッキ分の伸縮器。[`Stretcher::next`] を出力 1 フレームごとに呼ぶ
#[derive(Debug, Clone)]
pub struct Stretcher {
    /// 固定 (倍率 1 でずれ 0。出力は [`read`] そのもの)
    locked: bool,
    /// まだ 1 度も呼ばれていない (前の p が無い)
    fresh: bool,
    /// 読み出し位置
    r: f64,
    /// 前のフレームの p と、その進み
    prev_p: f64,
    v: f64,
    /// クロスフェード中の古い読み出し (位置, 進んだフレーム数)
    xf: Option<(f64, usize)>,
    /// クロスフェードの途中で飛んだときの、それまでの古い読み出し (位置, 残りの重み)。[`XF`] フレームで消す
    tail: Option<(f64, f32)>,
    /// 前のフレームで飛んだ
    jumped: bool,
    /// 前の継ぎ目からのフレーム数
    since: u32,
    /// 合わせ終えた (または読み終えた) 立ち上がりの位置。これより後の立ち上がりだけを見る
    done: f64,
    /// 計測用: 継ぎ目の数 (立ち上がりでの合わせ、ずれの戻し、飛び)
    pub splices: [u32; 3],
}

impl Default for Stretcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Stretcher {
    pub const fn new() -> Stretcher {
        Stretcher {
            locked: true,
            fresh: true,
            r: 0.0,
            prev_p: 0.0,
            v: 1.0,
            xf: None,
            tail: None,
            jumped: false,
            since: 0,
            done: f64::NEG_INFINITY,
            splices: [0; 3],
        }
    }

    /// 伸縮していない (出力が [`read`] と同じ)
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// 公称位置からの読み出しのずれ (フレーム。固定中は 0)
    pub fn deviation(&self) -> f64 {
        if self.locked {
            0.0
        } else {
            self.r - self.prev_p
        }
    }

    /// 固定中に、呼ぶ側が自分で読んだ位置を知らせる (次に伸縮を始めたときの速さの計算のため)
    pub fn follow(&mut self, p: f64) {
        debug_assert!(self.locked);
        if !self.fresh {
            self.v = p - self.prev_p;
        }
        self.prev_p = p;
        self.fresh = false;
    }

    /// 公称位置 p (曲のフレーム)、伸縮の倍率 s (1 = 伸縮なし。テンポは p の進みで決まり、s はそのうち
    /// 音程を保って伸縮する分) で 1 フレーム読む
    pub fn next(&mut self, pcm: &[f32], onsets: &[Onset], p: f64, s: f64) -> (f32, f32) {
        // 飛んだ次のフレームは、飛ぶ前の速さと比べない (飛んだ量を速さとみなさない)
        let v = if self.fresh { s } else { p - self.prev_p };
        let after_jump = std::mem::take(&mut self.jumped);
        self.fresh = false;
        self.prev_p = p;
        if self.locked {
            if s == 1.0 {
                self.v = v;
                return read(pcm, p);
            }
            // 伸縮を始める: 今の位置から (伸縮しない読み出しとそのまま続く)
            self.locked = false;
            (self.r, self.xf, self.tail) = (p, None, None);
            (self.since, self.done) = (0, f64::NEG_INFINITY);
        } else if !after_jump && (v - self.v).abs() > JUMP {
            // 飛んだ: 飛ぶ前の続きから新しい位置へ。クロスフェードの途中なら、古い方は別に消していく
            let q0 = self.v / s;
            if let Some((ro, k)) = self.xf {
                self.tail = Some((ro + q0, 1.0 - xf_gain(k)));
            }
            self.xf = Some((self.r + q0, 0));
            (self.r, self.since, self.done) = (p, 0, f64::NEG_INFINITY);
            self.splices[2] += 1;
            self.v = v;
            self.jumped = true;
            return self.output(pcm, p, s);
        } else {
            let q = v / s;
            self.r += q;
            if let Some(x) = &mut self.xf {
                x.0 += q;
            }
            if let Some(t) = &mut self.tail {
                t.0 += q;
            }
        }
        self.v = v;
        let q = v / s;
        if self.xf.is_none() && v > 0.0 && (q - 1.0).abs() < SPLICE_Q {
            self.plan(pcm, onsets, p, v, q, s);
        }
        self.output(pcm, p, s)
    }

    /// 今の読み出し (とクロスフェード) の 1 フレーム
    fn output(&mut self, pcm: &[f32], p: f64, s: f64) -> (f32, f32) {
        self.since = self.since.saturating_add(1);
        let (mut l, mut r) = read(pcm, self.r);
        if let Some((ro, k)) = &mut self.xf {
            let w = xf_gain(*k);
            let (ol, or) = read(pcm, *ro);
            l = ol + (l - ol) * w;
            r = or + (r - or) * w;
            *k += 1;
            if *k >= XF {
                self.xf = None;
            }
        }
        if let Some((tp, g)) = &mut self.tail {
            let (tl, tr) = read(pcm, *tp);
            l = tl + (l - tl) * (1.0 - *g);
            r = tr + (r - tr) * (1.0 - *g);
            *g -= 1.0 / XF as f32;
            if *g <= 0.0 {
                self.tail = None;
            }
        }
        if s == 1.0 && self.xf.is_none() && self.tail.is_none() && (self.r - p).abs() < 1e-6 {
            self.locked = true;
        }
        (l, r)
    }

    /// 継ぎ目を作るか決める (クロスフェード中でないとき)
    fn plan(&mut self, pcm: &[f32], onsets: &[Onset], p: f64, v: f64, q: f64, s: f64) {
        let lead = self.r.max(p).max(self.done);
        let i = onsets.partition_point(|&(o, _)| o as f64 <= lead);
        let mut near = false;
        if let Some(&(o, low)) = onsets.get(i) {
            let o = o as f64;
            // 古い読み出し / 公称位置が立ち上がりへ来るまでの出力フレーム数
            let k_old = (o - self.r) / q;
            let k_nom = (o - p) / v;
            if k_old.min(k_nom) <= XF as f64 + MARGIN {
                self.done = o;
                // 新しい読み出しが公称位置と同時に立ち上がりへ来る位置
                let target = o - k_nom * q;
                if s == 1.0 {
                    // 倍率 1 へ戻す: ちょうど公称位置へ (この後は固定に戻る)
                    if self.r != target {
                        self.splice(target, 0);
                    }
                } else if (target - self.r).abs() > RESET_MIN {
                    let o = if low {
                        0
                    } else {
                        best(pcm, self.r, target, RESET_TOL, RESET_TOL)
                    };
                    self.splice(target + o as f64, 0);
                }
                return;
            }
            near = k_old.min(k_nom) <= (XF + SEEK) as f64 + MARGIN;
        }
        let dev = self.r - p;
        if near || dev == 0.0 {
            return;
        }
        if s == 1.0 {
            if self.since > CONVERGE_WAIT {
                self.splice(p, 1);
            }
        } else if dev.abs() > DEV_MAX {
            // ずれと逆向きに広く探す (s > 1 なら読み出しが遅れていくので、公称位置より先へ)
            let (back, ahead) = if dev < 0.0 {
                (SEEK / 4, SEEK)
            } else {
                (SEEK, SEEK / 4)
            };
            let o = best(pcm, self.r, p, back, ahead);
            self.splice(p + o as f64, 1);
        }
    }

    fn splice(&mut self, to: f64, kind: usize) {
        self.xf = Some((self.r, 0));
        self.r = to;
        self.since = 0;
        self.splices[kind] += 1;
    }
}

/// クロスフェードの k フレーム目の新しい読み出しの重み (0 → 1、二乗余弦)
#[inline]
fn xf_gain(k: usize) -> f32 {
    0.5 - 0.5 * (PI * k as f32 / XF as f32).cos()
}

/// 相関を取る長さ (クロスフェードの長さ)
const CORR: usize = XF;

/// 古い読み出しの続き [from, from + CORR) と最もよく続く候補 [center + o, center + o + CORR) の o (−back〜ahead)。
/// モノラルの正規化相互相関が最大のもの (同じなら |o| が小さい方)
fn best(pcm: &[f32], from: f64, center: f64, back: usize, ahead: usize) -> i64 {
    let n = (pcm.len() / 2) as i64;
    let mono = |i: i64| {
        if (0..n).contains(&i) {
            pcm[i as usize * 2] + pcm[i as usize * 2 + 1]
        } else {
            0.0
        }
    };
    let mut a = [0f32; CORR];
    let a0 = from.round() as i64;
    for (k, x) in a.iter_mut().enumerate() {
        *x = mono(a0 + k as i64);
    }
    let mut b = [0f32; CORR + 2 * SEEK];
    let b0 = center.round() as i64 - back as i64;
    let len = CORR + back + ahead;
    for (k, x) in b[..len].iter_mut().enumerate() {
        *x = mono(b0 + k as i64);
    }
    let (mut best, mut score) = (0i64, f32::NEG_INFINITY);
    for j in 0..=back + ahead {
        let w = &b[j..j + CORR];
        let (mut ab, mut bb) = (0f32, 0f32);
        for (x, y) in a.iter().zip(w) {
            ab += x * y;
            bb += y * y;
        }
        let sc = ab / (bb + 1e-9).sqrt();
        let o = j as i64 - back as i64;
        if sc > score || (sc == score && o.abs() < best.abs()) {
            (best, score) = (o, sc);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dj::pcm_stats;

    const SR: f64 = 48_000.0;

    /// 和音 (またはサイン波) のステレオ PCM
    fn tones(freqs: &[f64], secs: f64) -> Vec<f32> {
        let n = (secs * SR) as usize;
        let mut v = Vec::with_capacity(n * 2);
        for i in 0..n {
            let t = i as f64 / SR;
            let x: f64 = freqs
                .iter()
                .map(|f| (std::f64::consts::TAU * f * t).sin())
                .sum::<f64>()
                * 0.5
                / freqs.len() as f64;
            v.extend([x as f32, x as f32]);
        }
        v
    }

    /// 倍率の列 s(i) で全体を伸縮する (出力フレーム数 = frames)
    fn run(
        pcm: &[f32],
        ons: &[Onset],
        frames: usize,
        s: impl Fn(usize) -> f64,
    ) -> (Vec<f32>, Stretcher) {
        let mut st = Stretcher::new();
        let mut out = Vec::with_capacity(frames * 2);
        let mut p = 0.0;
        for i in 0..frames {
            let k = s(i);
            let (l, r) = st.next(pcm, ons, p, k);
            out.extend([l, r]);
            p += k;
        }
        (out, st)
    }

    /// 周波数 f 付近 (± 3%) で、Hann 窓を掛けた DTFT のパワーが最大の周波数 (0.02% 刻み)
    fn peak_freq(x: &[f32], f: f64) -> f64 {
        let n = x.len();
        let w: Vec<f64> = (0..n)
            .map(|i| {
                x[i] as f64 * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())
            })
            .collect();
        let power = |g: f64| {
            let k = std::f64::consts::TAU * g / SR;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, &y) in w.iter().enumerate() {
                re += y * (k * i as f64).cos();
                im += y * (k * i as f64).sin();
            }
            re * re + im * im
        };
        (-150..=150)
            .map(|j| f * (1.0 + j as f64 * 0.0002))
            .max_by(|a, b| power(*a).total_cmp(&power(*b)))
            .unwrap()
    }

    fn left(x: &[f32]) -> Vec<f32> {
        x.iter().step_by(2).copied().collect()
    }

    /// 倍率 1 では伸縮の処理を通さず、補間読み出しとビット一致する (小数位置でも)
    #[test]
    fn stretch_unity_is_bit_exact() {
        let pcm = tones(&[220.0, 330.0], 1.0);
        for start in [0.0, 1234.37] {
            let mut st = Stretcher::new();
            for i in 0..20_000 {
                let p = start + i as f64;
                assert_eq!(st.next(&pcm, &[], p, 1.0), read(&pcm, p));
            }
            assert!(st.is_locked());
        }
    }

    /// 倍率を 1 から外して戻すと、ずれを 0 に戻して固定 (ビット一致) に戻る
    #[test]
    fn stretch_returns_to_lock() {
        let pcm = tones(&[220.0], 4.0);
        let mut st = Stretcher::new();
        let mut p = 0.0;
        for i in 0..150_000 {
            let s = if i < 30_000 { 1.06 } else { 1.0 };
            let y = st.next(&pcm, &[], p, s);
            if i > 30_000 + CONVERGE_WAIT as usize + 2 * XF {
                assert!(st.is_locked(), "{i}");
                assert_eq!(y, read(&pcm, p));
            }
            p += s;
        }
    }

    /// 音程が変わらない: サイン波・和音を 0.92〜1.08 倍で伸縮しても各成分の周波数の誤差は 3 セント未満
    /// (可変速なら 8% = 133 セント)
    #[test]
    fn stretch_keeps_pitch() {
        for freqs in [vec![440.0], vec![261.63, 329.63, 392.0], vec![55.0, 110.0]] {
            let pcm = tones(&freqs, 3.0);
            for s in [0.92, 0.96, 1.04, 1.08] {
                let (out, _) = run(&pcm, &[], 100_000, |_| s);
                let x = left(&out[2 * 24_000..2 * (24_000 + 48_000)]);
                for &f in &freqs {
                    let g = peak_freq(&x, f);
                    let cents = 1200.0 * (g / f).log2();
                    assert!(
                        cents.abs() < 3.0,
                        "{freqs:?} x{s}: {f} → {g:.2} ({cents:+.1} セント)"
                    );
                }
            }
        }
    }

    /// 倍率を連続で動かしても (0.92 ↔ 1.08 を 2 秒周期) 段差・クリックが出ない
    #[test]
    fn stretch_continuous_change_is_clean() {
        let pcm = tones(&[110.0, 220.0, 330.0, 440.0], 6.0);
        let src = pcm_stats(&pcm).click;
        let (out, st) = run(&pcm, &[], 240_000, |i| {
            1.0 + MAX_STRETCH * (std::f64::consts::TAU * i as f64 / 96_000.0).sin()
        });
        let s = pcm_stats(&out);
        assert!(
            s.click <= src.max(1.0) * 1.5 && s.non_finite == 0,
            "{s:?} (元 {src})"
        );
        assert!(st.splices[1] > 10, "{:?}", st.splices);
        // 振幅の落ち込み (継ぎ目の打ち消し) が無い: 10 ms ごとの RMS が元の 0.8 倍以上
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let r0 = rms(&pcm[..96_000]);
        for w in out[2 * 4800..].chunks(960) {
            assert!(rms(w) > 0.8 * r0, "{} / {r0}", rms(w));
        }
    }

    /// 基数 2 の FFT (計測用。その場で、x.len() は 2 の累乗)
    fn fft(re: &mut [f64], im: &mut [f64]) {
        let n = re.len();
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let a = -std::f64::consts::TAU / len as f64;
            for s in (0..n).step_by(len) {
                for k in 0..len / 2 {
                    let (c, si) = ((a * k as f64).cos(), (a * k as f64).sin());
                    let (u, w) = (s + k, s + k + len / 2);
                    let (tr, ti) = (re[w] * c - im[w] * si, re[w] * si + im[w] * c);
                    (re[w], im[w]) = (re[u] - tr, im[u] - ti);
                    re[u] += tr;
                    im[u] += ti;
                }
            }
            len <<= 1;
        }
    }

    /// 長時間平均スペクトルの 1/3 オクターブ帯 (40 Hz〜16 kHz) のパワー (dB)
    fn bands(x: &[f32]) -> Vec<f64> {
        const N: usize = 4096;
        let mono: Vec<f64> = x.chunks(2).map(|f| (f[0] + f[1]) as f64 * 0.5).collect();
        let mut acc = vec![0f64; N / 2];
        for c in mono.as_chunks::<N>().0 {
            let mut re: Vec<f64> = c
                .iter()
                .enumerate()
                .map(|(i, v)| v * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos()))
                .collect();
            let mut im = vec![0f64; N];
            fft(&mut re, &mut im);
            for k in 0..N / 2 {
                acc[k] += re[k] * re[k] + im[k] * im[k];
            }
        }
        let mut v = vec![];
        let mut f = 40.0f64;
        while f < 16_000.0 {
            let (lo, hi) = (f / 2f64.powf(1.0 / 6.0), f * 2f64.powf(1.0 / 6.0));
            let k = |g: f64| ((g / SR * N as f64) as usize).clamp(1, N / 2);
            let p: f64 = acc[k(lo)..k(hi).max(k(lo) + 1)].iter().sum();
            v.push(10.0 * (p + 1e-20).log10());
            f *= 2f64.powf(1.0 / 3.0);
        }
        v
    }

    /// 立ち上がりの着地: 元の曲の立ち上がり o の前後 [o − 64, o + 384) の波形が、伸縮後の出力のどこに来たか
    /// (期待位置 o / s からのずれ、フレーム。正規化相互相関が最大の位置。0.5 未満なら None)
    fn landing(src: &[f32], out: &[f32], o: u64, s: f64) -> Option<i64> {
        let mono = |x: &[f32], i: i64| -> f32 {
            let n = (x.len() / 2) as i64;
            if (0..n).contains(&i) {
                x[i as usize * 2] + x[i as usize * 2 + 1]
            } else {
                0.0
            }
        };
        let a: Vec<f32> = (o as i64 - 64..o as i64 + 384)
            .map(|i| mono(src, i))
            .collect();
        let ea: f32 = a.iter().map(|x| x * x).sum();
        if ea < 1e-3 {
            return None;
        }
        let e = (o as f64 / s).round() as i64;
        let (lag, c) = (-960..=960i64)
            .map(|lag| {
                let (mut ab, mut bb) = (0f32, 0f32);
                for (k, x) in a.iter().enumerate() {
                    let y = mono(out, e + lag - 64 + k as i64);
                    ab += x * y;
                    bb += y * y;
                }
                (lag, ab / (ea * bb + 1e-12).sqrt())
            })
            .max_by(|x, y| x.1.total_cmp(&y.1))?;
        (c >= 0.5).then_some(lag)
    }

    /// 出力から検出した立ち上がりのうち、元の曲の立ち上がり (o / s に写したもの) の ±6 ms に無いもの
    /// (余計な立ち上がり) と、そのうち元の立ち上がりの 3〜40 ms 後にあるもの (二重打ち) の数
    fn extra_onsets(src_ons: &[Onset], out: &[f32], s: f64) -> (usize, usize) {
        let mapped: Vec<f64> = src_ons.iter().map(|&(o, _)| o as f64 / s).collect();
        let (mut extra, mut double) = (0, 0);
        for (q, _) in onsets(out) {
            let q = q as f64;
            let i = mapped.partition_point(|&m| m < q);
            let near = |m: Option<&f64>| m.map_or(f64::INFINITY, |m| (m - q).abs());
            if near(mapped.get(i)).min(near(i.checked_sub(1).and_then(|j| mapped.get(j)))) <= 288.0
            {
                continue;
            }
            extra += 1;
            let before = i.checked_sub(1).map_or(f64::INFINITY, |j| q - mapped[j]);
            double += usize::from((144.0..1920.0).contains(&before));
        }
        (extra, double)
    }

    /// 品質と負荷の計測 (docs/tempo_stretch.md)。各ジャンル 1 曲を ±2/4/8% で伸縮する。
    /// `cargo test --release -- --ignored --nocapture stretch_report`
    #[test]
    #[ignore]
    fn stretch_report() {
        use crate::compose::{GENRES, Options, generate};
        let songs: Vec<(String, Vec<f32>)> = std::thread::scope(|sc| {
            let only = std::env::var("ST_GENRES").unwrap_or_default();
            let hs: Vec<_> = GENRES
                .iter()
                .filter(|g| only.is_empty() || only.split(',').any(|o| o == format!("{g:?}")))
                .map(|&g| {
                    crate::test_jobs::spawn(sc, move || {
                        let s = generate(g, 1, &Options::default());
                        (format!("{g:?}"), crate::render(&s).unwrap().pcm)
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        println!(
            "曲 | 倍率 | 立ち上がり 数 (低域 / その他) | 低域のずれ 平均 / 最大 (ms) | その他のずれ 平均 / 最大 (ms) | 1 ms 超 (低域 / その他) | 余計な立ち上がり / うち二重 | スペクトル差 最大 (dB) | クリック (元) | 継ぎ目/秒 (合わせ/戻し) | 実時間比 | 1024 フレームの 99% / 最大 (µs)"
        );
        for (name, pcm) in &songs {
            let ons = onsets(pcm);
            // 曲の 20 秒目から 40 秒分を出す
            let start = 20.0 * SR;
            let frames = (40.0 * SR) as usize;
            let ratios: Vec<f64> = std::env::var("ST_RATIOS")
                .map(|v| v.split(',').map(|x| x.parse().unwrap()).collect())
                .unwrap_or(vec![1.0, 0.92, 0.96, 0.98, 1.02, 1.04, 1.08]);
            for s in ratios {
                let mut st = Stretcher::new();
                let mut out = vec![0f32; frames * 2];
                let t0 = std::time::Instant::now();
                let mut times = vec![];
                for (c, chunk) in out.chunks_mut(2048).enumerate() {
                    let t = std::time::Instant::now();
                    for (k, f) in chunk.chunks_mut(2).enumerate() {
                        let i = c * 1024 + k;
                        (f[0], f[1]) = st.next(pcm, &ons, start + i as f64 * s, s);
                    }
                    times.push(t.elapsed().as_secs_f64() * 1e6);
                }
                times.sort_by(f64::total_cmp);
                let p99 = times[times.len() * 99 / 100];
                let el = t0.elapsed().as_secs_f64();
                // 立ち上がりの着地 (出力の区間に入るもの)
                // [低域の立ち上がり, その他] の (数, 和, 最大, 1 ms 超)
                let mut tm = [(0usize, 0f64, 0f64, 0usize); 2];
                let shifted: Vec<f32> = pcm[(start as usize) * 2..].to_vec();
                let src_ons: Vec<Onset> = onsets(&shifted);
                let (extra, dbl) = extra_onsets(&src_ons, &out, s);
                for &(o, low) in &ons {
                    let o = o as f64 - start;
                    if o < 4800.0 || o / s > frames as f64 - 4800.0 {
                        continue;
                    }
                    if let Some(lag) = landing(&shifted, &out, o as u64, s) {
                        let ms = lag.abs() as f64 / SR * 1000.0;
                        let t = &mut tm[usize::from(!low)];
                        *t = (t.0 + 1, t.1 + ms, t.2.max(ms), t.3 + usize::from(ms > 1.0));
                    }
                }
                let used = (frames as f64 * s) as usize;
                let (b0, b1) = (bands(&shifted[..used * 2]), bands(&out));
                // 差の最大の帯 (帯の中心周波数)。曲全体のパワーより 40 dB 以上小さい帯は除く
                let top = b0.iter().cloned().fold(f64::MIN, f64::max);
                let (sd, sf) = b0
                    .iter()
                    .zip(&b1)
                    .enumerate()
                    .filter(|(_, (a, _))| **a > top - 40.0)
                    .map(|(i, (a, b))| ((a - b).abs(), 40.0 * 2f64.powf(i as f64 / 3.0)))
                    .fold((0.0, 0.0), |m, x| if x.0 > m.0 { x } else { m });
                println!(
                    "{name} | {s} | {} / {} | {:.2} / {:.2} | {:.2} / {:.2} | {} / {} | {extra} / {dbl} | {sd:.2} @{sf:.0} Hz | {:.1} ({:.1}) | {:.1} ({}/{}) | {:.0}x | {p99:.0} / {:.0}",
                    tm[0].0,
                    tm[1].0,
                    tm[0].1 / tm[0].0.max(1) as f64,
                    tm[0].2,
                    tm[1].1 / tm[1].0.max(1) as f64,
                    tm[1].2,
                    tm[0].3,
                    tm[1].3,
                    pcm_stats(&out).click,
                    pcm_stats(&shifted[..used * 2]).click,
                    (st.splices[0] + st.splices[1]) as f64 / 40.0,
                    st.splices[0],
                    st.splices[1],
                    40.0 / el,
                    times.last().unwrap(),
                );
            }
        }
    }
}
