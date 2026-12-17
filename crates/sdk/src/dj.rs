//! DJ の繋ぎ方 ([`TransitionKind`]。docs/plugins.md 3.3)。
//!
//! 種類は「繋ぎの設計図」だけを返し、状態を持たない: いつ始めるか・長さ ([`TransitionKind::lens`]・`start`・`fits`)、
//! B が入る拍・終わる拍 (`span`)、各デッキのゲイン・アイソレータ・フィルタ・送りの曲線 (`automation`、制御レートで呼ぶ)、
//! A の再生位置の動き (`a_pos`、スクラッチ・ロールのような種類だけ)。
//! デッキの読み出し・伸縮・歩み寄り・ヘッドルーム・リミッタ・帯域制限・抽選 (重み付き・同じ種類を続けない) は本体が受け持つ。
//!
//! 位置 x はトランジションの開始からの A の拍数。小節番号は 0 始まり。

use crate::Param;

/// 短いフェードの長さ (拍)。カットで前の曲を消す・ループの継ぎ目のクロスフェード
pub const FADE: f64 = 0.03;

/// 繋ぎの区分 (作曲で次の曲のテンポ・キーをどこまで合わせるか)。本体の扱いもこれで決まる:
/// - `Overlap`: 2 曲を重ねる (テンポを寄せる)。B は setup の頭から入り、開始位置を過ぎていれば次のフレーズ (8 小節) から。
///   成立には本体がテンポ差・B の長さを確かめる
/// - `Tail`: A の余韻 (エコー・リバーブ) に B が重なる。B は setup の頭から
/// - `Clean`: 切り替える。B は打楽器だけの setup を飛ばして次のセクションの頭から
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    Overlap,
    Tail,
    Clean,
}

/// 繋ぎの位置を決めるときの状況 (曲の小節数・位置。A の小節番号)
#[derive(Debug, Clone, Copy)]
pub struct Bars {
    /// A の小節数
    pub bars: usize,
    /// A のミックスアウト位置 (outro の頭)
    pub mix_out: usize,
    /// A のフレーズ (8 小節) の起点の小節: outro の終わり (outro が無ければ 0)。フレーズの頭はここから 8 小節おき。
    /// 4 小節のセクションのある曲は outro が 8 の倍数の小節から始まるとは限らない (docs/form_per_genre.md 8 章)
    pub phrase: usize,
    /// スキップ (今すぐ繋ぐ)。開始は本体が次の小節頭にする
    pub skip: bool,
    /// 種類を固定している (`--transition` / GUI)
    pub forced: bool,
    /// B のミックスイン位置から続く setup と intro の小節数 (重ねてよい長さ)
    pub b_intro: usize,
    /// B の打楽器だけの setup の小節数 (`Clean` の種類が飛ばす分。無ければ 0)
    pub b_setup: usize,
    /// 検証用: ループ長 (小節) の固定 (`--loop-bars`)
    pub loop_bars: Option<usize>,
}

/// 自動選択の重みと代わりの種類を決めるときの、2 曲の相性
#[derive(Debug, Clone, Copy)]
pub struct Fit {
    /// 倍 / 半テンポの関係で重ねる
    pub double_time: bool,
    /// 重ねたときに同じキー (相対調含む) か 5 度関係で、音程のずれが 20 セント以内
    pub key_ok: bool,
    /// 両方を伸縮で寄せた後のテンポ差が小さい (8% 以内)
    pub tempo_ok: bool,
    /// 重ねたときの音程のずれの、半音に丸めた残り (セント、-50〜50)
    pub cents: f64,
}

/// トランジション中の位置 (拍)
#[derive(Debug, Clone, Copy)]
pub struct Pos {
    /// 開始からの A の拍数
    pub x: f64,
    /// 開始小節の頭の A の拍位置 (曲頭から)
    pub a0: f64,
    /// A の 1 小節の拍数
    pub bl: f64,
    /// B が入る x、A が消えて終わる x
    pub enter: f64,
    pub end: f64,
    /// [`TransitionKind::holds`] の種類だけ: B を待って延長したループの終わりの x (待たなければ 0、B が届くまでは非常に大きい値)
    pub hold: f64,
    /// 長さ (重ねる種類は小節数、ループする種類はループ長)
    pub len: usize,
    /// B が入った (B が届いていて x が enter 以上)
    pub entered: bool,
}

/// 制御レートで決めるミキサーの目標値 (本体がサンプルごとに約 1 ms で追従する)
#[derive(Debug, Clone, Copy)]
pub struct Automation {
    /// デッキ A / B のフェーダー
    pub g: [f32; 2],
    /// アイソレータ (低 / 中 / 高) の倍率
    pub iso: [[f32; 3]; 2],
    /// デッキのフィルタ ([`TransitionKind::filters`]) のカットオフ (Hz) と掛かり具合 (0〜1)
    pub cut: [f32; 2],
    pub fw: [f32; 2],
    /// A の送り ([`TransitionKind::send`]) のウェット量と、その出力のフェーダー
    pub wet: f32,
    pub post: f32,
    /// A の送りのドライの量 (ウェットを上げる間に下げて、合計の音量を保つ)
    pub dry: f32,
}

impl Automation {
    /// 何もしない値 (A は 1、B は 0)
    pub const UNITY: Automation = Automation {
        g: [1.0, 0.0],
        iso: [[1.0; 3]; 2],
        cut: [20.0, 20000.0],
        fw: [1.0; 2],
        wet: 0.0,
        post: 1.0,
        dry: 1.0,
    };
}

/// デッキに挿すエフェクト (エフェクトの登録簿の名前と、既定値から変えるパラメータ)。
/// デッキのフィルタは数値のパラメータ `cutoff`、送りは `mix` を持つ種類にする (本体が曲線の値を書く)
#[derive(Debug, Clone, Copy)]
pub struct FxReq {
    pub kind: &'static str,
    pub params: &'static [(&'static str, Param)],
}

/// 繋ぎ方の種類。状態を持たない (同じ入力に同じ値を返す)。時刻・乱数・ファイルを使わない
pub trait TransitionKind: Send + Sync {
    /// `--transition` に書く名前。第三者は `作者/名前`、組み込みは接頭辞なし
    fn name(&self) -> &str;
    /// 表示名 (GUI)
    fn label(&self) -> &str;
    fn link(&self) -> Link;

    /// 自動選択の候補に入るか。入らない種類は `--transition` で指定したときだけ使う
    fn auto(&self) -> bool {
        false
    }
    /// 自動選択の重み (相性で補正した値)
    fn weight(&self, _fit: &Fit) -> f64 {
        0.0
    }
    /// 指定された種類が成立しないときに代わりに試す種類の名前。`cut` で終わる
    fn fallback(&self, _fit: &Fit) -> &str {
        "cut"
    }

    /// 長さの候補 (小節。前から順に試す)。長さを持たない種類は `[0]`
    fn lens(&self, _q: &Bars) -> Vec<usize> {
        vec![0]
    }
    /// 長さ len のときの開始小節 (スキップでないとき)
    fn start(&self, q: &Bars, len: usize) -> usize;
    /// 開始小節 s・長さ len で成立するか (`Overlap` のテンポ差・B の長さは本体が別に確かめる)
    fn fits(&self, q: &Bars, s: usize, len: usize) -> bool;

    /// B が入る x と終わる x。bl は A の 1 小節の拍数、overlap は開始小節から len 小節の拍数、
    /// hold は [`Pos::hold`] (B が届いた時点の値。`holds` でない種類は 0)
    fn span(&self, bl: f64, len: usize, overlap: f64, hold: f64) -> (f64, f64);
    /// B が届くまで A をループで延長し、届いたら次のループの頭から繋ぐ種類か (roll)。
    /// そうなら本体は B が届いた時点で [`Pos::hold`] を決めて `span` を呼び直す
    fn holds(&self) -> bool {
        false
    }

    /// A・B のデッキに挿すフィルタ (掛かり具合は [`Automation::fw`])
    fn filters(&self) -> [Option<FxReq>; 2] {
        [None, None]
    }
    /// A の送りのエフェクト (ウェットは [`Automation::wet`])
    fn send(&self) -> Option<FxReq> {
        None
    }
    /// 制御レート (32 サンプルごと) の目標値。u は [`Automation::UNITY`] に B のフェーダー
    /// (入っていれば 1、でなければ 0) を入れたもの
    fn automation(&self, p: &Pos, u: &mut Automation);
    /// 2 曲が重なる間のヘッドルームを、アイソレータで重なっている帯域の割合だけ取る (ロングミックス)。
    /// false なら重なる間は常に取る
    fn band_headroom(&self) -> bool {
        false
    }

    /// A の再生位置が飛ぶ・逆行するか (スクラッチ・ロール)。true なら本体はサンプルごとに `a_pos` を呼ぶ
    fn moves(&self) -> bool {
        false
    }
    /// A の拍位置 (曲頭から)
    fn a_pos(&self, p: &Pos) -> f64 {
        p.a0 + p.x
    }
}

/// v が a → b を進む割合 (0〜1)
pub fn ramp(v: f64, a: f64, b: f64) -> f32 {
    ((v - a) / (b - a)).clamp(0.0, 1.0) as f32
}

/// 0〜1 を滑らかに (smoothstep)
pub fn smooth(p: f32) -> f32 {
    p * p * (3.0 - 2.0 * p)
}

impl Bars {
    /// 小節 `bar` 以前で最も近いフレーズの頭 ([`Bars::phrase`] から 8 小節おき。曲頭より前にはしない)
    pub fn phrase_floor(&self, bar: usize) -> usize {
        bar.saturating_sub((bar + 8 - self.phrase % 8) % 8)
    }

    /// 小節 `bar` 以後で最も近いフレーズの頭
    pub fn phrase_ceil(&self, bar: usize) -> usize {
        bar + (self.phrase % 8 + 8 - bar % 8) % 8
    }
}

#[cfg(test)]
mod tests {
    use super::Bars;

    /// フレーズの頭は outro の終わりから 8 小節おき (outro の終わりが 8 の倍数なら曲頭から数えるのと同じ)
    #[test]
    fn phrase_grid_from_outro_end() {
        let q = |phrase| Bars {
            bars: 120,
            mix_out: 100,
            phrase,
            skip: false,
            forced: false,
            b_intro: 0,
            b_setup: 0,
            loop_bars: None,
        };
        assert_eq!((q(96).phrase_floor(93), q(96).phrase_ceil(93)), (88, 96));
        assert_eq!((q(116).phrase_floor(93), q(116).phrase_ceil(93)), (92, 100));
        assert_eq!(
            (q(116).phrase_floor(92), q(116).phrase_ceil(100)),
            (92, 100)
        );
        assert_eq!(q(116).phrase_floor(3), 0);
    }
}
