//! 先読みのブリックウォール・リミッタ。マスターの `limiter` ノードの `lookahead: true` (ibgm-core) と、
//! トラック・バスに挿すプラグイン `maximizer` (plugins-src/builtin/maximizer) が同じものを使う。
//! [`LookaheadLimiter::new`] はマスターの値 (先読み 5 ms・リリース 100 ms) で、計算はもとの ibgm-core のものと同じ (マスターの音は 1 ビットも変わらない)

use ibgm_dsp::os::{UP4_DELAY, Up4};
use std::collections::VecDeque;

/// 先読みリミッタ。4 倍に補間したトゥルーピークから要るゲインを求め、先読み (既定 5 ms) の窓の
/// 最小を取り、リリース (既定 100 ms) を掛けてから同じ窓の移動平均で滑らかにして、その分だけ遅らせた音に掛ける。
/// 移動平均の窓は全部がピークの要るゲイン以下なので、ピークの時刻のゲインは必ず足りる (潰す前に下げ始める)。
/// 出力は `delay()` サンプル遅れる (48 kHz・5 ms で 271 サンプル = 5.6 ms)。最後に標本値を ceiling で切る (保険)
pub struct LookaheadLimiter {
    up: [Up4; 2],
    /// 遅らせる音の輪
    delay: Vec<[f32; 2]>,
    at: usize,
    /// 先読みの窓の中の要るゲインの最小 (番号と値の単調な列)
    mins: VecDeque<(u64, f32)>,
    /// リリースを掛けたゲインの移動平均の窓 (輪) と和
    hold: Vec<f32>,
    sum: f64,
    gain: f32,
    rel: f32,
    n: u64,
}

impl LookaheadLimiter {
    /// マスターの値 (先読み 5 ms・リリース 100 ms)
    pub fn new(sr: f32) -> LookaheadLimiter {
        LookaheadLimiter::with(sr, 0.005, 0.1)
    }

    /// 先読み `lookahead` 秒 (1 サンプル以上)・リリース `release` 秒
    pub fn with(sr: f32, lookahead: f32, release: f32) -> LookaheadLimiter {
        let w = ((lookahead * sr).round() as usize).max(1);
        LookaheadLimiter {
            up: Default::default(),
            delay: vec![[0.0; 2]; UP4_DELAY + w - 1],
            at: 0,
            mins: VecDeque::new(),
            hold: vec![1.0; w],
            sum: w as f64,
            gain: 1.0,
            rel: 1.0 - (-1.0 / (release * sr)).exp(),
            n: 0,
        }
    }

    /// 出力の遅れ (サンプル数)
    pub fn delay(&self) -> usize {
        self.delay.len()
    }

    #[inline]
    pub fn process(&mut self, l: &mut f32, r: &mut f32, ceiling: f32) {
        let up = [self.up[0].push(*l), self.up[1].push(*r)];
        let peak = up.iter().flatten().fold(0f32, |m, v| m.max(v.abs()));
        // 0.3 dB 下を狙う: 4 倍の補間の点の間の山と、補間の帯域 (21 kHz) より上の成分は見えないので、曲 (ユーロビートの
        // 5 曲) を 8 倍の補間で測ると狙いより 0.1〜0.2 dB 高かった
        let target = ceiling * 0.966;
        let need = if peak > target { target / peak } else { 1.0 };
        let w = self.hold.len();
        while self.mins.back().is_some_and(|b| b.1 >= need) {
            self.mins.pop_back();
        }
        self.mins.push_back((self.n, need));
        while self.mins[0].0 + (w as u64) <= self.n {
            self.mins.pop_front();
        }
        self.gain = self.mins[0].1.min(self.gain + (1.0 - self.gain) * self.rel);
        let i = (self.n % w as u64) as usize;
        self.sum += (self.gain - self.hold[i]) as f64;
        self.hold[i] = self.gain;
        self.n += 1;
        let g = ((self.sum / w as f64) as f32).min(1.0);
        let [dl, dr] = std::mem::replace(&mut self.delay[self.at], [*l, *r]);
        self.at = (self.at + 1) % self.delay.len();
        *l = (dl * g).clamp(-ceiling, ceiling);
        *r = (dr * g).clamp(-ceiling, ceiling);
    }
}
