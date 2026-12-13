//! 組み込みの繋ぎ方 (docs/plugins.md の段 6)。第三者のプラグインと同じく `ibgm-sdk` の trait で書く
//! (組み込みが SDK だけで書けることをコンパイラで確かめる)。
//!
//! 曲線・重みの計算の順番は PCM と自動選択の結果を決めるので、変えると既存の繋ぎの音・並びが変わる
//! (`scripts/baseline.sh` の mix と `play` の繋ぎの列で確かめる)。

use ibgm_sdk::Registry;
use ibgm_sdk::dj::{Automation, Bars, FADE, Fit, FxReq, Link, Pos, TransitionKind, ramp, smooth};
use ibgm_sdk::{Param, Param::Num};

/// 組み込みの繋ぎ方を登録簿に足す (第三者のプラグインの `register` と同じ形)
pub fn register(r: &mut Registry) -> Result<(), String> {
    KINDS.iter().try_for_each(|k| r.add_transition(*k))
}

/// 組み込みの繋ぎ方 (並びは自動選択の候補の順。変えると自動選択の結果が変わる)
pub const KINDS: &[&dyn TransitionKind] = &[&FilterSweep, &EchoOut];

/// A のデッキのハイパス (20 Hz から上げる)
const HP: FxReq = FxReq {
    kind: "filter",
    params: &[
        ("mode", Param::Text("hp")),
        ("cutoff", Num(20.0)),
        ("reso", Num(0.25)),
    ],
};
/// B のデッキのローパス (250 Hz から開く)
const LP: FxReq = FxReq {
    kind: "filter",
    params: &[
        ("mode", Param::Text("lp")),
        ("cutoff", Num(250.0)),
        ("reso", Num(0.25)),
    ],
};

/// 重ねる種類の長さの候補: スキップは指定なら 8 小節 (取れなければ 4)、自動なら 4 小節
fn skip_lens(q: &Bars) -> Vec<usize> {
    if q.forced { vec![8, 4] } else { vec![4] }
}

/// 重ねる種類の開始: ミックスアウト位置までに len 小節を終えるフレーズ (8 小節) の頭
fn phrase_start(q: &Bars, len: usize) -> usize {
    q.mix_out.min(q.bars.saturating_sub(len)) / 8 * 8
}

/// 重ねる種類が A に収まるか (スキップでなければミックスアウト位置までに始める)
fn overlap_fits(q: &Bars, s: usize, len: usize) -> bool {
    s + len <= q.bars && (s <= q.mix_out || q.skip)
}

/// フィルタスイープ: A をハイパスで細らせ、B をローパスから開く (8 小節、ビートマッチ)
pub struct FilterSweep;

impl TransitionKind for FilterSweep {
    fn name(&self) -> &str {
        "filter_sweep"
    }
    fn label(&self) -> &str {
        "フィルタースイープ"
    }
    fn link(&self) -> Link {
        Link::Overlap
    }
    fn auto(&self) -> bool {
        true
    }
    fn weight(&self, f: &Fit) -> f64 {
        let mut w = 2.5;
        // 倍テンポで重ねるのは控えめに
        if f.double_time {
            w *= 0.5;
        }
        // 半音の間で 30 セント以上ずれると、和音が合っていてもうなりが目立つ (片方が細いのでロングミックスほど下げない)
        if f.cents.abs() > 30.0 {
            w *= 0.6;
        }
        w
    }
    fn fallback(&self, f: &Fit) -> &str {
        // テンポが離れていれば (重ねられない理由がテンポ)、A のテンポで刻むエコーより、リバーブで抜く
        if f.tempo_ok { "echo_out" } else { "reverb_out" }
    }
    fn lens(&self, q: &Bars) -> Vec<usize> {
        if q.skip { skip_lens(q) } else { vec![8] }
    }
    fn start(&self, q: &Bars, len: usize) -> usize {
        phrase_start(q, len)
    }
    fn fits(&self, q: &Bars, s: usize, len: usize) -> bool {
        overlap_fits(q, s, len)
    }
    fn span(&self, _bl: f64, _len: usize, overlap: f64, _hold: f64) -> (f64, f64) {
        (0.0, overlap)
    }
    fn filters(&self) -> [Option<FxReq>; 2] {
        [Some(HP), Some(LP)]
    }
    fn automation(&self, p: &Pos, u: &mut Automation) {
        let pr = p.x / p.end;
        let s = |a: f64, b: f64| smooth(ramp(pr, a, b));
        // ベーススワップは 1 拍で
        let sw = 1.0 / p.end.max(1.0);
        u.g[1] = s(0.0, 0.25);
        u.cut[0] = 20.0 * 75f32.powf(pr as f32);
        u.cut[1] = 250.0 * 80f32.powf(ramp(pr, 0.0, 0.75));
        u.fw[1] = 1.0 - s(0.75, 0.9);
        u.iso[1][0] = s(0.5, 0.5 + sw);
        u.iso[0][0] = 1.0 - s(0.5, 0.5 + sw);
        u.g[0] = 1.0 - s(0.75, 1.0);
    }
}

/// エコーアウト: A にテンポ同期ディレイを掛けて切り、残響の上に B を入れる
pub struct EchoOut;

impl TransitionKind for EchoOut {
    fn name(&self) -> &str {
        "echo_out"
    }
    fn label(&self) -> &str {
        "エコーアウト"
    }
    fn link(&self) -> Link {
        Link::Tail
    }
    fn auto(&self) -> bool {
        true
    }
    fn weight(&self, f: &Fit) -> f64 {
        let mut w = 1.6;
        // テンポ差が大きいと、A のテンポで刻むエコーが B の拍とずれて 1〜2 小節鳴る。リバーブで抜く方を優先
        if !f.tempo_ok {
            w *= 0.4;
        }
        w
    }
    fn start(&self, q: &Bars, _len: usize) -> usize {
        q.mix_out - 1
    }
    fn fits(&self, q: &Bars, s: usize, _len: usize) -> bool {
        s < q.bars
    }
    fn span(&self, bl: f64, _len: usize, _overlap: f64, _hold: f64) -> (f64, f64) {
        (bl, 3.0 * bl)
    }
    fn filters(&self) -> [Option<FxReq>; 2] {
        [Some(HP), None]
    }
    fn send(&self) -> Option<FxReq> {
        Some(FxReq {
            kind: "delay",
            params: &[
                ("time", Num(0.75)),
                ("feedback", Num(0.55)),
                ("mix", Num(0.0)),
                ("pingpong", Param::Bool(true)),
                ("damp", Num(0.35)),
            ],
        })
    }
    fn automation(&self, p: &Pos, u: &mut Automation) {
        let cut = 1.0 - ramp(p.x, p.enter, p.enter + FADE);
        let q = ramp(p.x, 0.0, p.bl);
        u.g[0] = cut;
        u.wet = q * q * 0.6;
        u.cut[0] = 20.0 * 20f32.powf(q);
        u.post = 1.0 - ramp(p.x, p.enter + 0.5 * p.bl, p.end);
    }
}
