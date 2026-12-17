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
pub const KINDS: &[&dyn TransitionKind] = &[
    &Cut,
    &LongMix,
    &FilterSweep,
    &EchoOut,
    &ReverbOut,
    &Scratch,
    &Roll,
];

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

/// 重ねる種類の開始: ミックスアウト位置までに len 小節を終えるフレーズ (8 小節。[`Bars::phrase`] から数える) の頭
fn phrase_start(q: &Bars, len: usize) -> usize {
    q.phrase_floor(q.mix_out.min(q.bars.saturating_sub(len)))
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

/// カットイン: 小節頭で即座に切り替える
pub struct Cut;

impl TransitionKind for Cut {
    fn name(&self) -> &str {
        "cut"
    }
    fn label(&self) -> &str {
        "カット"
    }
    fn link(&self) -> Link {
        Link::Clean
    }
    fn auto(&self) -> bool {
        true
    }
    fn weight(&self, _f: &Fit) -> f64 {
        0.7
    }
    fn start(&self, q: &Bars, _len: usize) -> usize {
        q.mix_out
    }
    fn fits(&self, q: &Bars, s: usize, _len: usize) -> bool {
        s <= q.bars
    }
    fn span(&self, _bl: f64, _len: usize, _overlap: f64, _hold: f64) -> (f64, f64) {
        (0.0, 2.0 * FADE)
    }
    fn automation(&self, p: &Pos, u: &mut Automation) {
        u.g[0] = 1.0 - ramp(p.x, p.enter, p.enter + FADE);
    }
}

/// ロングミックス: 8〜16 小節ビートマッチしたまま 3 バンドアイソレータで帯域を入れ替える
pub struct LongMix;

/// ロングミックスの低域の入れ替えの長さ (拍)。中間点の頭から (旧 1 拍)
const LONG_MIX_LOW_BEATS: f64 = 0.5;
/// 高域の入れ替えの中心と長さ (進み p の単位。中心は旧と同じ、長さは旧 0.125 の半分)
const LONG_MIX_HIGH_AT: f64 = 0.6875;
const LONG_MIX_HIGH_LEN: f64 = 0.0625;
/// 中域の入れ替えの長さ (p の単位。旧 0.125 の 1.5 倍)。終わりは p = 1
const LONG_MIX_MID_LEN: f64 = 0.1875;
/// 中域の最後の何拍を、それまでの何倍の傾きで入れ替えるか
const LONG_MIX_MID_LAST_BEATS: f64 = 1.0;
const LONG_MIX_MID_LAST_RATE: f64 = 2.5;

/// 中域の入れ替えの進み (0〜1)。傾き r の直線で進み、最後の LONG_MIX_MID_LAST_BEATS 拍だけ傾き
/// LONG_MIX_MID_LAST_RATE × r で残りを入れ替えて p = 1 で終わる。折れ目はデッキの追従 (約 1 ms) が均す
fn long_mix_mid(p: f64, sw: f64) -> f32 {
    let (len, last) = (
        LONG_MIX_MID_LEN,
        (LONG_MIX_MID_LAST_BEATS * sw).min(LONG_MIX_MID_LEN),
    );
    let r = 1.0 / (len - last + LONG_MIX_MID_LAST_RATE * last);
    let t = (p - (1.0 - len)).clamp(0.0, len);
    let slow = t.min(len - last);
    (r * (slow + LONG_MIX_MID_LAST_RATE * (t - slow))).min(1.0) as f32
}

/// ロングミックスのアイソレータ (A, B) の [低, 中, 高] の倍率。p = 進み (0〜1)、sw = 1 拍の長さ (p の単位)。
/// 入れ替えは 低 → 高 → 中 の順 (8 小節のときの位置。16 小節なら拍数は倍、低域だけ同じ拍数):
/// - 開始〜p 0.5: B は低域と中域を切り、高域を 1/4 で入る (2 曲のキック・ベースが重ならない)
/// - p 0.5 (8 小節なら 5 小節目の頭): 半拍で低域を入れ替える (キックの受け渡し。作曲側もこの位置を前提にしている)
/// - p 0.65625〜0.71875 (22 拍目を中心に 2 拍): 高域を入れ替える
/// - p 0.8125〜1 (最後の 6 拍): 中域 (メロディ) をゆっくり入れ替え、最後の 1 拍で 2.5 倍の速さで残りを入れ替えて終わる。
///   A はこの時点で中域しか残っていないので、A の中域はフェーダー (戻り値の 2 つ目) で下げる
///   (2 曲が重なる間のヘッドルームもフェーダーに合わせて戻る)
pub fn long_mix_eq(p: f64, sw: f64) -> ([[f32; 3]; 2], f32) {
    let s = |a: f64, b: f64| smooth(ramp(p, a, b));
    let h = LONG_MIX_HIGH_LEN / 2.0;
    let (lo, hi, mid) = (
        s(0.5, 0.5 + LONG_MIX_LOW_BEATS * sw),
        s(LONG_MIX_HIGH_AT - h, LONG_MIX_HIGH_AT + h),
        long_mix_mid(p, sw),
    );
    (
        [[1.0 - lo, 1.0, 1.0 - hi], [lo, mid, 0.25 + 0.75 * hi]],
        1.0 - mid,
    )
}

impl TransitionKind for LongMix {
    fn name(&self) -> &str {
        "long_mix"
    }
    fn label(&self) -> &str {
        "ロングミックス"
    }
    fn link(&self) -> Link {
        Link::Overlap
    }
    fn auto(&self) -> bool {
        true
    }
    fn weight(&self, f: &Fit) -> f64 {
        let mut w = 3.6;
        // 倍テンポで重ねるのは控えめに
        if f.double_time {
            w *= 0.5;
        }
        // キーが合わないと長く重ねたときに濁る
        if !f.key_ok {
            w *= 0.6;
        }
        // 半音の間で 30 セント以上ずれると、和音が合っていてもうなりが目立つ
        if f.cents.abs() > 30.0 {
            w *= 0.25;
        }
        w
    }
    fn fallback(&self, _f: &Fit) -> &str {
        "reverb_out"
    }
    fn lens(&self, q: &Bars) -> Vec<usize> {
        if q.skip {
            skip_lens(q)
        } else if q.bars >= 48 && q.b_intro >= 16 {
            // B の setup + intro より長くは重ねない (setup だけなら 8 小節)
            vec![16, 8]
        } else {
            vec![8]
        }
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
    fn automation(&self, p: &Pos, u: &mut Automation) {
        let pr = p.x / p.end;
        // 1 拍の長さ (進みの単位。A の拍なので伸縮しても拍に合う)
        let sw = 1.0 / p.end.max(1.0);
        u.g[1] = smooth(ramp(pr, 0.0, 0.25));
        (u.iso, u.g[0]) = long_mix_eq(pr, sw);
    }
    fn band_headroom(&self) -> bool {
        true
    }
}

/// リバーブアウト: A をリバーブに沈めて切り、B を入れる
pub struct ReverbOut;

/// reverb_out の音量の釣り合い (docs/dj_engine.md「リバーブアウトの音量」)。
/// 残響は A の最後の拍を溜めて A 自身より大きくなり、そこへ B がフル音量で入ると繋ぎの前より数 dB 上がって
/// リミッタに当たっていた。ウェットの上限を下げ、上げる間にドライを下げ (DJ がウェットを上げながら
/// チャンネルフェーダーを下げるのと同じ)、余韻が鳴っている間は B を下げて余韻のフェードに合わせて戻す
const REVERB_WET: f32 = 0.3;
const REVERB_DRY_CUT: f32 = 0.5;
const REVERB_DUCK: f32 = 0.2;

impl TransitionKind for ReverbOut {
    fn name(&self) -> &str {
        "reverb_out"
    }
    fn label(&self) -> &str {
        "リバーブアウト"
    }
    fn link(&self) -> Link {
        Link::Tail
    }
    fn auto(&self) -> bool {
        true
    }
    fn weight(&self, f: &Fit) -> f64 {
        let mut w = 1.4;
        // テンポ差が大きいとき、エコーよりリバーブで抜く方を優先
        if !f.tempo_ok {
            w *= 1.5;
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
            kind: "reverb",
            params: &[
                ("size", Num(0.92)),
                ("damp", Num(0.3)),
                ("mix", Num(0.0)),
                ("width", Num(1.0)),
            ],
        })
    }
    fn automation(&self, p: &Pos, u: &mut Automation) {
        let cut = 1.0 - ramp(p.x, p.enter, p.enter + FADE);
        let q = ramp(p.x, 0.0, p.bl);
        u.g[0] = cut;
        u.wet = q * q * REVERB_WET;
        u.cut[0] = 20.0 * 30f32.powf(q);
        u.post = 1.0 - ramp(p.x, p.enter + 0.5 * p.bl, p.end);
        u.dry = 1.0 - REVERB_DRY_CUT * q * q;
        u.g[1] *= 1.0 - REVERB_DUCK * u.post;
    }
}

/// スクラッチ: A の最後の 1 小節をスクラッチ (可変速の前後再生) して B を落とす
pub struct Scratch;

/// スクラッチの最後の回転 (逆に弾いたレコードが止まるまで) の長さ (A の拍)。
/// 16 分のこすりの山 (速度 0) から始まるように 1/32 拍単位で 1.1 拍に近い値
pub const SPIN: f64 = 1.125;
/// 最後の回転の弾いた瞬間の速さ (倍、負 = 逆回転)。ここから 0 まで落ちる
pub const SPIN_SPEED: f64 = -3.0;

/// スクラッチの動き。x = 掴んでからの A の拍、bl = 1 小節の拍数。戻り値は掴んだ位置からのずれ (拍)。
/// 小節の最後の [`SPIN`] 拍が最後の回転で、それより前はこすり ([`rub`]) をそのまま使う
pub fn scratch(x: f64, bl: f64) -> f64 {
    let rub = |x: f64| rub(x * 4.0 / bl) * bl / 4.0;
    let s = (bl - SPIN).max(0.0);
    if x < s {
        rub(x)
    } else {
        rub(s) + SPIN * spin((x - s) / SPIN)
    }
}

/// こすり (4/4 の 1 小節を u = 0〜4 拍で表す)。戻り値は掴んだ位置からのずれ (拍)
pub fn rub(u: f64) -> f64 {
    use std::f64::consts::TAU;
    if u < 2.0 {
        // 8 分ごとのベイビースクラッチ (前後に 1/4 拍、最大 1.6 倍速)
        0.25 * (1.0 - (TAU * u / 0.5).cos()) / 2.0
    } else {
        // 16 分で細かく
        0.125 * (1.0 - (TAU * u / 0.25).cos()) / 2.0
    }
}

/// 最後の回転の進み (p = 0〜1 は回転の中の割合、戻り値は SPIN 拍あたりの拍)。
/// 速さは SPIN_SPEED から 0 へ直線で落ちる (一定の摩擦で止まるターンテーブルの減速。音程も直線で下がる)
pub fn spin(p: f64) -> f64 {
    let p = p.clamp(0.0, 1.0);
    SPIN_SPEED * (p - p * p / 2.0)
}

impl TransitionKind for Scratch {
    fn name(&self) -> &str {
        "scratch"
    }
    fn label(&self) -> &str {
        "スクラッチ"
    }
    fn link(&self) -> Link {
        Link::Clean
    }
    fn auto(&self) -> bool {
        true
    }
    fn weight(&self, _f: &Fit) -> f64 {
        1.3
    }
    fn start(&self, q: &Bars, _len: usize) -> usize {
        q.mix_out - 1
    }
    fn fits(&self, q: &Bars, s: usize, _len: usize) -> bool {
        s < q.bars
    }
    fn span(&self, bl: f64, _len: usize, _overlap: f64, _hold: f64) -> (f64, f64) {
        (bl, bl + 2.0 * FADE)
    }
    fn automation(&self, p: &Pos, u: &mut Automation) {
        let cut = 1.0 - ramp(p.x, p.enter, p.enter + FADE);
        u.g[0] = cut * (1.0 - 0.5 * ramp(p.x, 0.75 * p.bl, p.bl));
    }
    fn moves(&self) -> bool {
        true
    }
    fn a_pos(&self, p: &Pos) -> f64 {
        let (x, bl) = (p.x, p.bl);
        if x < p.enter {
            // 掴む瞬間に速度が 1 → 0 へ飛ぶと、小節頭のアタックが 1 サンプルで止まってクリックになる。
            // 最初の GRAB 拍で等速からスクラッチの動きへ滑らかに移す
            const GRAB: f64 = 0.1;
            let w = smooth(ramp(x, 0.0, GRAB)) as f64;
            p.a0 + x * (1.0 - w) + w * scratch(x, bl)
        } else {
            p.a0 + x
        }
    }
}

/// ループロール: A の直前の 1 / 2 / 4 小節をループし、ループ長を半分ずつ詰めて B へ。
/// 本体は次の曲が間に合わないときにも、この種類で A をループして待つ
pub struct Roll;

/// ループロールの段階 (ループ長 (小節), 回数)。L 小節 → L/2 → … → 1/16 小節とループの頭を保ったまま詰める。
/// 1 小節以上は 1 回ずつ、その先は 1 小節分 (1/2, 1/4, 1/8 ×1, 1/16 ×2)。合計は 2L 小節 (L=1: 2, 2: 4, 4: 8) で、
/// B はセットアップの最後の 2L 小節を無音で走らせた位置 (= 9 小節目の 2L 小節前) にいて、ロールの終わりに 9 小節目の頭が来る。
/// `waited` なら待ちのループで L 小節を聞かせ済みなので L/2 から
/// (確保しない: roll の `a_pos` からサンプルごとに呼ぶため)
pub fn roll_phases(l: usize, waited: bool) -> impl Iterator<Item = (f64, f64)> {
    std::iter::successors(Some(l as f64), |len| Some(len / 2.0))
        .take_while(|&len| len >= 1.0)
        .map(|len| (len, 1.0))
        .chain([(0.5, 1.0), (0.25, 1.0), (0.125, 1.0), (0.0625, 2.0)])
        .skip(usize::from(waited))
}

impl TransitionKind for Roll {
    fn name(&self) -> &str {
        "roll"
    }
    fn label(&self) -> &str {
        "ロール"
    }
    fn link(&self) -> Link {
        Link::Clean
    }
    fn auto(&self) -> bool {
        true
    }
    fn weight(&self, _f: &Fit) -> f64 {
        1.0
    }
    fn lens(&self, q: &Bars) -> Vec<usize> {
        // ループ長 (小節): 2 小節 (2 → 1 → 1/2 → … と詰める)。1 小節ループ (1 → 1/2 → …) は急に変わって聞こえるので、
        // 2 小節が取れない位置 (スキップで奇数小節から・B のセットアップが短い) だけ。`--loop-bars` の固定は最優先
        q.loop_bars.into_iter().chain([2, 1]).collect()
    }
    fn start(&self, q: &Bars, _len: usize) -> usize {
        q.mix_out
    }
    fn fits(&self, q: &Bars, s: usize, n: usize) -> bool {
        // ループする区間 (開始小節からの n 小節) がフレーズ境界に揃い、ロール全体 (2n 小節) が
        // B のセットアップに収まる (B は 9 小節目の 2n 小節前から無音で走らせたことにする)
        let room = q.b_setup;
        s.is_multiple_of(n) && s + n <= q.bars && (room == 0 || 2 * n <= room)
    }
    fn span(&self, bl: f64, len: usize, _overlap: f64, hold: f64) -> (f64, f64) {
        let n: f64 = roll_phases(len.max(1), hold > 0.0)
            .map(|(l, r)| l * r)
            .sum();
        let enter = hold + n * bl;
        (enter, enter + 2.0 * FADE)
    }
    fn holds(&self) -> bool {
        true
    }
    fn filters(&self) -> [Option<FxReq>; 2] {
        [Some(HP), None]
    }
    fn automation(&self, p: &Pos, u: &mut Automation) {
        u.g[0] = 1.0 - ramp(p.x, p.enter, p.enter + FADE);
        u.cut[0] = 20.0 * 30f32.powf(ramp(p.x, p.hold, p.enter));
    }
    fn moves(&self) -> bool {
        true
    }
    fn a_pos(&self, p: &Pos) -> f64 {
        // 開始小節 (次のセクションの頭) から len 小節をループ。hold 以降はループの頭を保ったまま長さを半分ずつ詰める
        let (x, bl) = (p.x, p.bl);
        let lb = p.len as f64;
        let ls = p.a0;
        if x < p.hold {
            return ls + x.rem_euclid(lb * bl);
        }
        let mut y = x - p.hold;
        for (len, rep) in roll_phases(p.len, p.hold > 0.0) {
            let len = len * bl;
            if y < len * rep {
                return ls + y.rem_euclid(len);
            }
            y -= len * rep;
        }
        ls + y
    }
}
