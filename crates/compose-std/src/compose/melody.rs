//! メロディ生成。
//!
//! 1. リズム骨格: ジャンルのリズム型 (16 分グリッドのセル) からモチーフ 1 個分を選び、
//!    分割・結合・食い (シンコペーション) で変異させる。最後の小節は長音で終わる型から選ぶ
//! 2. 骨格音: 強拍・長い音・最後の音をコードトーンにする。輪郭 (アーチ / 上行 / 下行 / 波) の
//!    目標の高さ、直前の骨格音からの跳躍幅、コードトーンの種類 (3 度 > 5 度 > 根音) で選ぶ
//! 3. 弱拍: モチーフごとに音型 ([`Figure`]: 順次 / 分散和音 / ペダル / 同音連打) を選んで骨格音の間を
//!    埋める。どの音型でも、同じ向きの順次は 3 音程まで、5 度以上の跳躍の後は反対向きの順次で受ける。
//!    強拍の倚音 (2 度上か下から解決) を確率で入れる
//! 4. フレーズ: モチーフを反復・変形 (シーケンス、末尾変化、リズム保持で音高変更、反行、対照) して並べ、
//!    問い (半終止) と答え (主音で終止)、跳躍後の反行、音階の連続の切断、最高音の位置、同音連打の上限を整える。
//!    末尾変化・対照 (答え) は原型と違う音型にする
//! 5. アウフタクト: セクションの入り (と時々 8 小節フレーズの頭) の前に 1〜5 音の音型を置き、小節の 1 拍目の頭の音へ入る
//!
//! 音型の比率などの根拠は docs/melody.md。
//!
//! 音高はキーの主音からのスケール段数 (0 = 主音、7 = 1 オクターブ上) と臨時記号で扱う。
//! 譜面の度数表記 (follow: none) にそのまま変換でき、転調しても書き換えなくて済む。

// 前後の音を見比べる処理が多いので、添字のループの方が読みやすい
#![allow(clippy::needless_range_loop)]

use super::{Harm, Rng};
use crate::score::{NoteSeq, Pitch, Token};
use std::f64::consts::PI;

// 主旋律の報告 (ibgm-compose の `melody_hook_report`) が仕上げの前後を数えるための取り出し口。
// feature `probe` のときだけ、`PROBE_ON` を立てた間の線を写して残す。乱数も線も変えない (出力は同じ)
#[cfg(feature = "probe")]
thread_local! {
    pub static PROBE_ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// (印, モチーフの小節数, 線)。印は 0 = `phrase` の仕上げ前、1 = 仕上げ後、2 = `theme` の主題の 8 小節の後、3 = `theme` の出口
    pub static PROBE: std::cell::RefCell<Vec<(u8, i32, Vec<Note>)>> = const { std::cell::RefCell::new(vec![]) };
}
#[cfg(feature = "probe")]
fn probe(tag: u8, bars: i32, v: &[Note]) {
    if PROBE_ON.with(|p| p.get()) {
        PROBE.with(|p| p.borrow_mut().push((tag, bars, v.to_vec())));
    }
}
#[cfg(not(feature = "probe"))]
fn probe(_: u8, _: i32, _: &[Note]) {}

/// メロディの時間の単位: 1 拍 = 12 (16 分 = 3、8 分 3 連 = 4、16 分 3 連 = 2)。16 分音符 1 つの長さ。
/// `Style` の値 (リズムの型の 1 文字・`strong`・`pickup_unit`・`pickup_lens`) は 16 分で書き、使うときにこれを掛ける
pub const S16: i32 = 3;
/// 1 小節の長さ (4/4 のみ)
pub const BAR: i32 = 16 * S16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// 骨格音 (コードトーン)
    Chord,
    Passing,
    Neighbor,
    /// 強拍の非和声音。次の音で 2 度進行して解決する
    Appoggiatura,
    /// アウフタクト
    Pickup,
    /// 意図したテンション (コードトーンでないが、構成音と半音でぶつからない 9・11・13 度など)。動きの型
    /// ([`Motion`]) が骨格音やペンタトニックの弱拍に置く。仕上げ (`tidy`) は、そのときのコードと半音でぶつからない限り残す
    Tension,
    /// キメ・最高潮の音に置いたコードの 7 度・9 度 ([`peak_tensions`]。docs/melody.md 6.22)。次の音で 2 度下の
    /// コードトーンへ解決する。仕上げ (`tidy`) は [`Role::Tension`] と同じく、ぶつからない限り残す
    Peak,
    /// 長い音を 16 分の連打に刻んだ 2 打目以降 (ユーロビートのサビと A / B / C メロ。`chop_euro`)
    Repeat,
    /// ビルドのロールの最後の段: 16 分の枠を 32 分 2 打で鳴らす (`build_roll`・`to_seq`)
    Roll32,
    /// スケール外の装飾音 ([`chroma`]。docs/melody_issues_plan.md M6-1): 次の音 (コードトーン) へ半音で解決する 16 分の音
    /// (半音下からのアプローチと、長三和音の 3 度の頭の短 3 度のすり上げ)。仕上げ (`tidy`) は、次の音へ半音で繋がる限り
    /// 臨時記号ごと残す
    Chroma,
}

/// 連打 (`Role::Repeat`) のベロシティ (半小節 8 つの 16 分の位置ごと)。3+3+2 の頭 (0・3・6) を強く、
/// 8 分の表をやや強く、16 分の裏を弱くして、機械的な均一の連打にしない。音の変わり目 (連打の 1 打目) は既定の強さ
pub const REPEAT_VEL: [u8; 8] = [96, 70, 80, 92, 76, 70, 92, 74];
/// 16 分裏の短い音 (経過音など) のベロシティ ([`REPEAT_VEL`] に無い値。旋律の指標は連打の打と区別する)
pub const SHORT_VEL: u8 = 82;
/// コードに縛らない経過音・刺繍音の長さの上限 (付点 8 分。コードトーンと半音でぶつかる音は 8 分まで。
/// docs/melody.md 6.21)。これより長い非和声音は従来どおり前後のコードトーンで説明が付くものだけ
pub const PASSING_MAX: i32 = 3 * S16;

/// コードに縛らない経過音・刺繍音にしてよい長さか ([`PASSING_MAX`])
fn free_len(h: &Harm, t: i32, step: i32, len: i32) -> bool {
    len <= 2 * S16 || (len <= PASSING_MAX && !h.rubs(t, step))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// 曲頭からの位置 ([`S16`] の単位。生成中は絶対位置、素材としては区間先頭からの相対位置)
    pub start: i32,
    pub len: i32,
    pub step: i32,
    pub acc: i32,
    pub role: Role,
    /// 弱拍の埋め方 (モチーフごとに選ぶ。変形後の埋め直しでも同じ型を使う)
    pub fig: Figure,
}

/// 弱拍の音型 (docs/melody.md 3 章)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Figure {
    /// 経過音・刺繍音で順次に繋ぐ (時々コードトーンへ跳ぶ)
    Line,
    /// コードトーンを渡り歩く (分散和音)。時々オクターブ跳躍
    Arp,
    /// 弱拍は固定の音 (ペダル) に戻り、強拍の音だけが動く
    Pedal,
    /// 弱拍で直前の強拍の音を連打する (リズムのフック)
    Repeat,
}

impl Note {
    pub fn end(&self) -> i32 {
        self.start + self.len
    }
    /// 弱拍の埋め直しで動かさない音
    fn anchor(&self) -> bool {
        !matches!(self.role, Role::Passing | Role::Neighbor)
    }
}

/// メロディの「コードに対する動き方」の型 (docs/melody.md 6.16)。素材 (主題・リフ・A メロなど) ごとに、
/// ジャンルの重み ([`Style::motions`]) で専用の乱数 (`melody-motion`) から 1 つ選ぶ。骨格音 (強拍・長い音) の選び方を変える
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Motion {
    /// コードトーン着地 (従来): 骨格音は三和音の構成音 (3 度 > 5 度 > 根音)
    Chord,
    /// ガイドトーン: 骨格音は 3 度と 7 度 (7 度はぶつからなければ三和音の上でも) を好み、コードが変わっても順次か同音で繋ぐ
    Guide,
    /// 共通音保持 (ペダル): コードが変わっても、ぶつからない限り骨格音の高さを保つ (1 音のフックを進行の上で鳴らし続ける)
    Common,
    /// テンション着地: 骨格音に 9・11・13 度 (構成音と半音でぶつからないもの) を多く使う。終止音はコードトーン
    Tension,
    /// ペンタトニック: 骨格音も弱拍もキーの 5 音音階 (長調系は 4・7 度、短調系は 2・6 度を抜く) の音だけ
    Penta,
}

impl Motion {
    /// テンション (コードトーンでない骨格音) を使うか
    fn tensions(self) -> bool {
        self != Motion::Chord
    }
}

/// ペンタトニックの音か (キーのスケールの 3 度が長 3 度なら 1・2・3・5・6 度、そうでなければ 1・3・4・5・7 度)
pub fn penta(h: &Harm, step: i32) -> bool {
    let s = step.rem_euclid(7);
    if h.scale.semis(2) == 4 {
        matches!(s, 0 | 1 | 2 | 4 | 5)
    } else {
        matches!(s, 0 | 2 | 3 | 4 | 6)
    }
}

/// コードトーンでないが置いてよい音 (テンション): スケールの音で、そのときのコードの構成音と半音でぶつからない。
/// スケール外の構成音を持つ彩りの和音 (借用和音など) の上では使わない
pub fn tension_ok(h: &Harm, t: i32, step: i32) -> bool {
    // 根音から 9 度・11 度・13 度・短 7 度だけ (3 度は sus のコードで sus の音を打ち消すので使わない)
    !h.is_ct(t, step)
        && !h.rubs(t, step)
        && !h.color(t)
        && h.alt(t, step) == 0
        && matches!(h.rel(t, step), 2 | 5 | 9 | 10)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Contour {
    Arch,
    Rise,
    Descend,
    Wave,
    /// 逆アーチ (谷): 高く始めて中ほどで下がり、また上がる
    Valley,
}

impl Contour {
    /// フレーズ内の位置 x (0〜1) での目標の高さ (音域の下端 0 〜 上端 1)
    fn height(self, x: f64) -> f64 {
        match self {
            Contour::Arch => 0.3 + 0.55 * (PI * x).sin(),
            Contour::Rise => 0.25 + 0.6 * x,
            Contour::Descend => 0.8 - 0.55 * x,
            Contour::Wave => 0.5 + 0.25 * (2.0 * PI * x).sin(),
            Contour::Valley => 0.75 - 0.5 * (PI * x).sin(),
        }
    }
}

/// フレーズ形式の 1 単位 (モチーフ 1 個分) の作り方
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// 原型 (コードが変わっていれば強拍だけ最寄りのコードトーンへ直す)
    Same,
    /// シーケンス: コードに最も合う度数だけずらす
    Seq,
    /// 指定の度数だけずらす (B メロの上行シーケンス用)
    Up(i32),
    /// 末尾変化: 後半のリズムと音高を作り直す
    Tail,
    /// リズムを保ったまま音高を作り直す
    Keep,
    /// 反行 (最初の音を軸に上下反転)
    Invert,
    /// 対照: リズムも音高も新しく作る
    Contrast,
    /// フック: 原型を同じ音のまま繰り返す。コードが変わっても、ぶつからない音 (コードトーンか、構成音と半音で
    /// ぶつからないテンション) は動かさない (`Same` はコードトーンへ直す)
    Hook,
    /// リズムフェイク: 原型の音高の並びを保ち、リズムだけ変える
    Fake,
}

/// ジャンル (パート) ごとのメロディの語法。値は docs/genres.md 7.3 の表を元にしている。
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// 1 小節のリズム型。`x` = 発音、`-` = 伸ばす、`.` = 休符 (16 分 × 16)
    pub cells: &'static [&'static str],
    /// モチーフ最後の小節用 (長音で息継ぎする型)
    pub tails: &'static [&'static str],
    /// フレーズ末 (問い・答えの終止の単位) を末尾変化で作り直すときの最後の小節の型。空なら `tails`。
    /// `tails` を短い音で終わる型にして、長く伸ばすのはフレーズ末だけにするジャンル (ユーロビートのサビ) 用
    pub ends: &'static [&'static str],
    /// 1 小節の音数の範囲
    pub notes: (usize, usize),
    /// 強拍 (小節内の 16 分位置)。ここに来る音はコードトーンにする
    pub strong: &'static [i32],
    /// 骨格音どうしの最大跳躍 (スケール段数)
    pub max_leap: i32,
    /// 音域 (主音からの段数)
    pub lo: i32,
    pub hi: i32,
    /// 倚音の確率
    pub p_app: f64,
    /// 弱拍で和音の跳躍 (アルペジオ) を使う確率
    pub p_skip: f64,
    /// 弱拍で同音を許す確率 (同音連打が語法のジャンル用)
    pub p_repeat: f64,
    /// 同音の連続の上限
    pub max_run: usize,
    /// リズムを変異させる確率
    pub mutate: f64,
    /// モチーフの長さ (小節)
    pub bars: i32,
    /// 主要な入り (サビ・ドロップ・主題の頭) にアウフタクトを付ける確率と、その 1 音の基本の長さ (16 分単位)。
    /// 副次的な入り (ヴァース・ブレイク・リフ・A/B メロ) はこの 6 割
    pub pickup: f64,
    pub pickup_unit: i32,
    /// アウフタクト全体の長さ (16 分単位) の重み。8 分 1 つ〜1 拍半を中心に、時々 2〜3 拍
    pub pickup_lens: &'static [(i32, f64)],
    /// セクション頭に加えて、8 小節フレーズの頭 (16 小節の主題の 9 小節目) にも付ける確率。
    /// 4 小節ごと・モチーフごとには付けない (使いすぎると特別な瞬間にならない)
    pub pickup_mid: f64,
    pub contours: &'static [Contour],
    /// 最高音を置く位置 (フレーズ内の割合)
    pub climax: (f64, f64),
    /// フレーズ形式の候補
    pub forms: &'static [&'static [Op]],
    /// 弱拍の音型の重み (モチーフごとに 1 つ選ぶ)
    pub figures: &'static [(Figure, f64)],
    /// 分散和音 (Arp) でオクターブ跳躍する確率
    pub p_oct: f64,
    /// 「短い音は順次、長い音は跳躍」の強さ (0〜1。0 は音価で動きを変えない)。長い骨格音の次の骨格音は
    /// 3〜5 度の跳躍を好み、短い骨格音の次は跳躍を避け、弱拍の和音の跳躍 (`step_toward`) を減らす
    pub leap_long: f64,
    /// 順次 (2 度) の強さ (0〜1。docs/melody.md 6.21)。骨格音は前の音から 2 度の音 (ぶつからないテンションを含む) と、
    /// 跳躍のあとの反対向きの 2 度・2 度のあとの同じ向きの 2 度 (慣性) に加点し、跳躍に減点する。弱拍は和音の跳躍
    /// (3 度で埋める・刺繍音の代わりの 3 度) を減らし、2 度が続いていれば同じ向きへ続ける
    pub step: f64,
    /// 動きの型 ([`Motion`]) の重み (素材ごとに 1 つ選ぶ)
    pub motions: &'static [(Motion, f64)],
    /// 選んだ動きの型 (静的な定義では `Motion::Chord`。素材を作るときに [`Style::with_motion`] で差し替える)
    pub motion: Motion,
}

impl Style {
    /// 動きの型を専用の乱数で選んだ写し (主の乱数は引かない)
    pub fn with_motion(&self, rng: &mut Rng) -> Style {
        let motion = *rng.weighted(self.motions);
        // 輪郭の候補も型に合わせる (ガイドトーンは下行・波・谷、共通音は波と下行、テンションは上行・谷・山)。
        // 輪郭が 1 つに決まっているスタイル (ユーロビートのサビ・B メロ) はジャンルの型なので変えない
        let contours: &'static [Contour] = match motion {
            _ if self.contours.len() < 2 => self.contours,
            Motion::Guide => &[Contour::Descend, Contour::Wave, Contour::Valley],
            Motion::Common => &[Contour::Wave, Contour::Wave, Contour::Descend],
            Motion::Tension => &[Contour::Rise, Contour::Valley, Contour::Arch],
            Motion::Chord | Motion::Penta => self.contours,
        };
        Style {
            motion,
            contours,
            ..*self
        }
    }
}

use Op::*;

/// 終止音: 主音で終わる (答え)
pub const CAD_TONIC: &[i32] = &[0];
/// 半終止: 5 度・2 度・3 度で終わる (問い)
pub const CAD_HALF: &[i32] = &[4, 1, 2];
/// 開いた終止 (ハウスのリフ向き: 5 度・7 度・3 度)
pub const CAD_OPEN: &[i32] = &[4, 6, 2];

/// 主題 (ダンス系のドロップ・ユーロビートのサビ・チップチューンの主題 A) の作り方 (docs/genre_character.md 5.1 の (1))。
/// 主題は 8 小節のフレーズ (`style.forms` の反復の構造) と、その末尾だけを変えた 8 小節の 16 小節 ([`theme`])。
/// モチーフの長さは選んだ反復の構造の単位の数で決まる (8 単位 = 1 小節、4 単位 = 2 小節、2 単位 = 4 小節)
#[derive(Clone, Copy, Debug)]
pub struct ThemeDef {
    /// 旋律の語法: リズムの語彙 (`cells`・`tails`・`ends`)、反復の構造 (`forms`)、開始の仕方 (`pickup*`)、
    /// 音域・輪郭・音型・動きの型
    pub style: &'static Style,
    /// 前半 8 小節の終止の音 (度数の候補。[`CAD_HALF`] など)
    pub mid: &'static [i32],
    /// 後半 (主題の最後) の終止の音
    pub end: &'static [i32],
    /// 問いと答えの向き: 4 小節ごとのフレーズ末を、奇数番目 (問い) は上行、偶数番目 (答え) は下行で終える確率
    /// (フレーズ末ごと。0 は向きを決めない)
    pub qa: f64,
    /// 旋律の線の規則の強さ (docs/melody.md 6.20)
    pub line: Line,
    /// 2 小節のモチーフ (4 単位の反復の構造) の反復を、同じ高さへ戻さず単位ごとに階段状にずらす確率 (主題ごと。
    /// docs/bar_head_contour.md)。0 は掛けない (同じ高さで繰り返すフックが語法のジャンル)
    pub stair: f64,
    /// 頂点 (最高音) を置く位置 (8 小節のフレーズ内の割合) の候補。主題ごとに 1 つ選び、`style.climax` の代わりに使う。
    /// 空なら `style.climax` のまま (docs/bar_head_contour.md)
    pub climaxes: &'static [(f64, f64)],
    /// 句の語尾の飾り ([`flourish`]): 主題の 4 小節ごとの句末で、語尾を 1 オクターブ上へ跳ねさせるか 16 分の順次で駆け上がる確率
    /// (句末ごと)。0 は掛けない
    pub flourish: f64,
    /// 語尾の飾りでオクターブ跳躍を先に試す割合 (残りは 16 分の駆け上がりを先に試す。できなければもう片方)
    pub flourish_oct: f64,
    /// 反復の形を保つ ([`keep_shape`]。docs/melody_issues_plan.md M1) 確率 (主題ごと。系列 `melody-shape`)。0 は掛けない
    pub keep_shape: f64,
    /// 呼びかけと応えの呼吸 ([`breathe`]。docs/melody_issues_plan.md M3): 4 小節の句の 2 小節目の 4 拍目以降を空ける確率 (句ごと。
    /// 系列 `melody-respond`)。0 は掛けない
    pub respond: f64,
    /// 呼吸のうち、休符でなく長い音で空ける割合
    pub respond_long: f64,
    /// 主題の後半の展開の型 ([`Second`]) の重み (主題ごとに 1 つ選ぶ。系列 `melody-second`。docs/melody_issues_plan.md M4)。
    /// 空なら選ばない (今までどおり)
    pub second: &'static [(Second, f64)],
    /// 2 回目以降のドロップの変奏の型 ([`DropVary`]) の重み (ドロップの 8 小節ごとに 1 つ選ぶ。系列 `melody-drop-vary`。
    /// docs/melody_issues_plan.md M5)。空なら変えない (今までどおり)
    pub drop_vary: &'static [(DropVary, f64)],
    /// 強拍・長い音の色のテンション ([`color_tones`]。docs/melody_issues_plan.md M6-2): 1・3 拍目の頭か 4 分以上のコードトーンを、
    /// 9 度・6 度か sus4 → 3 度 (倚音) にする確率 (音ごと。系列 `melody-color`)。0 は掛けない
    pub color: f64,
    /// 色のテンションで sus4 → 3 度 (音を 2 つに割る倚音) も使うか。false は 9 度・6 度への置き換えだけ (音の位置と長さを変えない。
    /// リズムの型を保つジャンル: future-bass)
    pub color_sus: bool,
    /// スケール外の装飾音 ([`chroma`]。docs/melody_issues_plan.md M6-1) を置く確率 (拍の頭のコードトーンごと。系列 `melody-chroma`)。
    /// 0 は掛けない
    pub chroma: f64,
    /// 頭のルートを 3 度か 5 度に置き換える確率 ([`turn_start`]。素材ごと。系列 `melody-start`)。0 は掛けない
    pub off_root: f64,
    /// 頭の置き換えを、キーの主音から始まるときにも掛けるか (コードは動くのに頭がいつも主音になるジャンル: eurobeat)
    pub off_tonic: bool,
    /// 頭の音を抜いて休符のあとから入る確率 ([`rest_in`]。素材ごと。系列 `melody-enter`)。0 は掛けない
    pub rest_in: f64,
    /// 小節の頭の音を 16 分か 8 分早めて、小節線をまたいで伸ばす (先取り。[`super::anticipate`]) 確率 (曲ごと。系列 `melody-ahead`)。
    /// 0 は掛けない
    pub ahead: f64,
    /// 主題の頭の小節のリズムを置き換える型 ([`regrid`]。docs/melody.md 6.25。書き方は [`Style::cells`]。系列 `melody-grid`)。
    /// 空なら置き換えない
    pub grids: &'static [&'static str],
    /// 小節の中の音の動きの型 ([`moves`]。docs/melody.md 6.27) の重み。曲ごとに主な型を 2 つと、5・6 小節目だけの型を 1 つ選ぶ。
    /// 歌ものの A メロにも掛ける。系列 `melody-moves`。空なら掛けない (掛けるなら 3 つ以上)
    pub moves: &'static [(Move, f64)],
    /// 16 小節の大きな流れ: 4 小節の句ごとの高さのずらし (段) と重み。`moves` と一緒に曲ごとに 1 つ選ぶ。空ならずらさない
    pub arcs: &'static [([i32; 4], f64)],
    /// 型の引き直しの何回目か (作曲の途中で使う。定義では 0)
    pub take: u64,
    /// ドロップの主題の句の終わりを空けて、別の楽器が短く返す確率 (曲ごと。[`super::reply`]。系列 `melody-reply`)。0 は返さない
    pub reply: f64,
    /// 返す楽器 (トラック名)・重み・強さ (velocity。主旋律は 100)。曲ごとに 1 つ選ぶ
    pub reply_by: &'static [(&'static str, f64, u8)],
    /// 2 小節の区切りの息継ぎの置き方 ([`Breath`]) の重み (主題ごとに 1 つ選ぶ。系列 `melody-breath`)。空なら変えない
    pub breath: &'static [(Breath, f64)],
    /// 息継ぎを変えない小節 (16 小節の中の 0 からの番号)。別の楽器が句末を返す曲では、その句末 ([`super::reply::ends`]) に置き換わる
    pub keep_ends: &'static [u32],
    /// 刻む主旋律 (ユーロビート) の息継ぎ: `Land` は 4 小節の区切り、`Through` は 2・4 小節の両方に掛け、弱起の前の音は 8 分で切る
    pub dense: bool,
    /// 息継ぎをずらす音の、最後の拍の刻み (1 拍 = 12): [2 小節目, 4 小節目] の終わり。4 つ打ちでないキックに合わせるジャンルだけ。
    /// 空なら置き方の型のまま (docs/melody.md 6.29)
    pub last_beat: [&'static [i32]; 2],
    /// 歌もの型の A メロの `last_beat`
    pub verse_last_beat: [&'static [i32]; 2],
    /// セクションの終わりの 1〜2 小節で、主旋律が高い方へ上がって次へつなぐ確率 (区切りごと。[`super::lift::edges`])。0 は掛けない
    pub lift_edge: f64,
    /// 最後のドロップの最後の 8 小節で、主旋律が最大 1 オクターブ上の頂点へ向かって上がる確率 (曲ごと。[`super::lift::peak`])。
    /// 0 は掛けない
    pub lift_peak: f64,
}

impl ThemeDef {
    /// 既定値 (項目を足すときの既定。`style` は置き場所の値で、ジャンルは必ず書く)。置き場所の値は共通の側の型
    /// ([`EURO_A`]) にする (以前は genre/synthwave.rs の `SYNTHWAVE` を指していた逆向きの参照。組み込みの 30 ジャンルは
    /// どれも `style` を書き、データのジャンルは組み込みの `theme` を借りるので、この値は曲に出ない)
    pub const DEFAULT: ThemeDef = ThemeDef {
        style: &EURO_A,
        mid: CAD_HALF,
        end: CAD_TONIC,
        qa: 0.0,
        line: Line::NONE,
        stair: 0.0,
        climaxes: &[],
        flourish: 0.0,
        flourish_oct: 0.65,
        keep_shape: 0.0,
        respond: 0.0,
        respond_long: 0.5,
        second: &[],
        drop_vary: &[],
        color: 0.0,
        color_sus: true,
        chroma: 0.0,
        off_root: 0.65,
        off_tonic: false,
        rest_in: 0.0,
        ahead: 0.0,
        grids: &[],
        moves: &[],
        arcs: &[],
        take: 0,
        reply: 0.0,
        reply_by: &[],
        breath: &[],
        keep_ends: &[],
        dense: false,
        last_beat: [&[]; 2],
        verse_last_beat: [&[]; 2],
        lift_edge: 0.0,
        lift_peak: 0.0,
    };
}

/// 旋律の線の規則 (docs/melody.md 6.20) の強さ。主題を作った後の仕上げとして掛け、リズム・反復の構造・アウフタクトは
/// 変えない
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// 主題の 8 小節ごとに大きな向き ([`ARCS`]) を持たせる確率。原型の反復 (`Same`・`Hook`・`Fake`) の単位を、
    /// その向きに沿った高さへ平行移動 (シーケンス) し、主題の最後を順次の下降で着地させる
    pub arc: f64,
    /// 4 度以上の跳躍の直後を反対向きの順次で受ける直し ([`fill_gaps`]) を掛ける確率
    pub gap_fill: f64,
}

impl Line {
    pub const NONE: Line = Line {
        arc: 0.0,
        gap_fill: 0.0,
    };
}

/// フレーズの大きな向きの候補 ([`Line::arc`]): 山 (高揚して下がる)・上昇・下降・谷
const ARCS: &[(Contour, f64)] = &[
    (Contour::Arch, 0.35),
    (Contour::Rise, 0.3),
    (Contour::Descend, 0.2),
    (Contour::Valley, 0.15),
];

// ---------------------------------------------------------------------------
// リズム
// ---------------------------------------------------------------------------

pub(super) fn parse_cell(s: &str, at: i32, from: i32) -> Vec<Note> {
    let mut v: Vec<Note> = vec![];
    let mut sounding = false;
    for (i, c) in s.bytes().enumerate().skip((from / S16) as usize) {
        match c {
            b'x' => {
                v.push(Note {
                    start: at + i as i32 * S16,
                    len: S16,
                    step: 0,
                    acc: 0,
                    role: Role::Chord,
                    fig: Figure::Line,
                });
                sounding = true;
            }
            b'-' if sounding => v.last_mut().unwrap().len += S16,
            _ => sounding = false,
        }
    }
    v
}

/// リズムの変異: 分割 / 結合 / 食い (拍頭の音を 16 分前へ)
fn mutate(rng: &mut Rng, v: &mut Vec<Note>) {
    if v.len() < 2 {
        return;
    }
    match rng.below(3) {
        0 => {
            let c: Vec<usize> = (0..v.len())
                .filter(|&i| v[i].len % (2 * S16) == 0)
                .collect();
            if !c.is_empty() {
                let i = *rng.pick(&c);
                let h = v[i].len / 2;
                v[i].len = h;
                let n = Note {
                    start: v[i].start + h,
                    ..v[i]
                };
                v.insert(i + 1, n);
            }
        }
        1 => {
            let c: Vec<usize> = (0..v.len() - 2)
                .filter(|&i| v[i].end() == v[i + 1].start && v[i].len + v[i + 1].len <= 6 * S16)
                .collect();
            if !c.is_empty() {
                let i = *rng.pick(&c);
                v[i].len += v[i + 1].len;
                v.remove(i + 1);
            }
        }
        _ => {
            let c: Vec<usize> = (1..v.len())
                .filter(|&i| {
                    v[i].start % (4 * S16) == 0
                        && v[i].start % BAR != 0
                        && v[i - 1].start < v[i].start - S16
                })
                .collect();
            if !c.is_empty() {
                let i = *rng.pick(&c);
                v[i].start -= S16;
                v[i].len += S16;
                let s = v[i].start;
                v[i - 1].len = v[i - 1].len.min(s - v[i - 1].start);
            }
        }
    }
}

/// `bars` 小節分のリズム骨格 (音高は未定)
fn rhythm(rng: &mut Rng, st: &Style, at: i32, bars: i32) -> Vec<Note> {
    let mut best = vec![];
    for _ in 0..20 {
        let mut v = vec![];
        for b in 0..bars {
            let pool = if b == bars - 1 && st.bars > 1 {
                st.tails
            } else {
                st.cells
            };
            v.extend(parse_cell(rng.pick(pool), at + b * BAR, 0));
        }
        for _ in 0..2 {
            if rng.chance(st.mutate) {
                mutate(rng, &mut v);
            }
        }
        let ok = (0..bars).all(|b| {
            let n = v.iter().filter(|n| (n.start - at) / BAR == b).count();
            let tail = b == bars - 1 && st.bars > 1;
            n <= st.notes.1 && n >= if tail { 1 } else { st.notes.0 }
        });
        best = v;
        if ok {
            break;
        }
    }
    best
}

// ---------------------------------------------------------------------------
// 音高
// ---------------------------------------------------------------------------

fn is_strong(st: &Style, t: i32) -> bool {
    let r = t.rem_euclid(BAR);
    r % S16 == 0 && st.strong.contains(&(r / S16))
}

fn structural(st: &Style, n: &Note, last: bool) -> bool {
    is_strong(st, n.start) || n.len >= 4 * S16 || last
}

/// 骨格音の候補 `c` の加点 (動きの型ごとの、コード内の位置の好み)
fn motion_bonus(mo: Motion, h: &Harm, t: i32, c: i32) -> f64 {
    let ti = h.tone_index(t, c);
    let rel = h.rel(t, c);
    match mo {
        Motion::Chord | Motion::Common | Motion::Penta => match ti {
            Some(1) => 0.6,
            Some(2) => 0.4,
            Some(0) => 0.3,
            Some(_) => 0.1,
            // テンション (ペンタトニック・共通音で使うときだけ。コードトーンより控えめ)
            None => 0.0,
        },
        // 3 度と 7 度 (三和音の上の 7 度はテンションとして)
        Motion::Guide => match (ti, rel) {
            (Some(1), _) | (Some(3), _) => 0.8,
            (None, 10 | 11) => 0.7,
            (Some(2), _) => 0.15,
            (Some(0), _) => 0.0,
            (Some(_), _) => 0.1,
            (None, _) => -0.3,
        },
        // 9 度 > 11 度 > 13 度
        Motion::Tension => match (ti, rel) {
            (None, 2) => 1.0,
            (None, 5) => 0.8,
            (None, 9) => 0.7,
            (None, _) => 0.3,
            (Some(3), _) => 0.4,
            (Some(1), _) => 0.3,
            (Some(2), _) => 0.1,
            _ => 0.0,
        },
    }
}

/// コードトーンを 1 つ選ぶ。cad が指定されていれば、そのスケール度数 (0 始まり) に限る
#[allow(clippy::too_many_arguments)]
fn pick_ct(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    t: i32,
    prev: i32,
    target: f64,
    cad: Option<&[i32]>,
    repeat_ok: bool,
    pedal: Option<i32>,
    prev_len: i32,
    (prev_iv, gap): (i32, i32),
) -> i32 {
    let mo = st.motion;
    // 順次の規則 (`step`): 間の弱拍 (`gap` 音) を 2 度で埋めて届く音に加点 (間が無ければ 2 度、1 音なら 3 度)、届かない
    // 跳躍に減点。直前が跳躍なら反対向きの 2 度、直前が 2 度なら同じ向きの 2 度 (慣性) にさらに加点し、同じ向きの跳躍の
    // 連続に減点する。音域 (`lo`〜`hi`) の外へ出る音には加点しない (順次の加点で線が音域の外へ流れない)
    let step_w = |c: i32, d: i32| {
        let a = d.abs();
        let mut w = if a == gap + 1 {
            0.8
        } else if a > gap + 1 {
            -0.4 * (a - gap - 1) as f64
        } else if a == 0 && gap == 0 {
            // 隣の骨格音と同じ高さ (同音の連続) は 3 度と同じだけ減点 (2 度の加点で同音が 3 度より有利にならない)
            -0.4
        } else {
            0.0
        };
        if prev_iv.abs() >= 3 {
            if a == 1 && d.signum() == -prev_iv.signum() {
                w += 0.8;
            } else if a >= 2 && d.signum() == prev_iv.signum() {
                w -= 1.0;
            }
        } else if prev_iv.abs() == 1 && d == prev_iv {
            w += 0.5;
        }
        if !(st.lo..=st.hi).contains(&c) {
            w = w.min(0.0);
        }
        st.step * w
    };
    // 音価と動きの対応 (`leap_long`): 直前の音が長い (付点 4 分以上。骨格音) なら 3〜5 度の跳躍に加点、短い (8 分未満) なら
    // 4 度以上に減点 (間の短い音が跳躍で繋ぐことになる)
    let leap_w = |d: i32| {
        if prev_len >= 6 * S16 && (2..=4).contains(&d) {
            st.leap_long
        } else if prev_len > 0 && prev_len < 2 * S16 {
            -st.leap_long * 0.5 * (d - 2).max(0) as f64
        } else {
            0.0
        }
    };
    // コードが変わった直後か (前の骨格音の高さを保つと共通音になる)
    let changed = t > 0 && h.chord_id(t) != h.chord_id(t - S16);
    for pass in 0..3 {
        let mut best: Option<(f64, i32)> = None;
        for c in (st.lo - 2)..=(st.hi + 2) {
            let ct = h.is_ct(t, c);
            // 終止音 (cad) はコードトーンだけ。テンションを使わない型でも、拍の頭以外では、前の音から 2 度のぶつからない音を
            // 順次の規則 (`step`) で使う (拍の頭はハモリを重ねる骨格音なのでコードトーン)
            let tension = !ct
                && cad.is_none()
                && tension_ok(h, t, c)
                && (mo.tensions()
                    || (st.step > 0.0 && (c - prev).abs() == 1 && t % (4 * S16) != 0));
            if !ct && !tension {
                continue;
            }
            if pass < 2 && mo == Motion::Penta && !penta(h, c) {
                continue;
            }
            if pass < 2 && (c - prev).abs() > st.max_leap {
                continue;
            }
            if pass == 0
                && let Some(cd) = cad
                && !cd.contains(&c.rem_euclid(7))
            {
                continue;
            }
            let bonus = motion_bonus(mo, h, t, c);
            // ガイドトーンは順次で繋ぐので跳躍を強く減点する
            let w = if mo == Motion::Guide { 0.6 } else { 0.28 };
            // 共通音保持は輪郭の目標より高さを保つことを優先する
            let tw = if mo == Motion::Common { 0.5 } else { 1.0 };
            let mut s = -tw * (c as f64 - target).abs() - w * (c - prev).abs() as f64
                + bonus
                + rng.f() * 0.9;
            s += leap_w((c - prev).abs());
            // 1・3 拍目の頭は順次の加点をコードトーンにだけ付ける (強拍のコードトーンの割合を変えない)
            let sw = step_w(c, c - prev);
            s += if ct || t % (8 * S16) != 0 {
                sw
            } else {
                sw.min(0.0)
            };
            let hold = match mo {
                Motion::Common => c == pedal.unwrap_or(prev),
                Motion::Guide => c == prev && changed,
                _ => false,
            };
            if hold {
                s += if mo == Motion::Common { 2.4 } else { 0.3 };
            } else if c == prev && !repeat_ok {
                s -= 1.2;
            }
            if c < st.lo || c > st.hi {
                s -= 1.5;
            }
            if best.is_none_or(|b| s > b.0) {
                best = Some((s, c));
            }
        }
        if let Some(b) = best {
            return b.1;
        }
    }
    prev
}

/// 弱拍の音 (アンカーでない音) を、前後のアンカーの間の経過音・刺繍音で埋め直す
fn fill_weak(rng: &mut Rng, st: &Style, h: &Harm, ns: &mut [Note], prev: Option<i32>) {
    let n = ns.len();
    let mut left = prev;
    let mut i = 0;
    while i < n {
        if ns[i].anchor() {
            left = Some(ns[i].step);
            i += 1;
            continue;
        }
        let j = (i..n).find(|&k| ns[k].anchor()).unwrap_or(n);
        let right = if j < n { Some(ns[j].step) } else { None };
        let mut c = match (left, right) {
            (Some(l), _) => l,
            (None, Some(r)) => r + if rng.chance(0.5) { 2 } else { -2 },
            (None, None) => (st.lo + st.hi) / 2,
        };
        // 同音連打の長さ (左のアンカーを 1 と数える)
        let mut run = 1;
        // 分散和音の向き
        let mut dir = match right {
            Some(r) if r != c => (r - c).signum(),
            _ => {
                if rng.chance(0.5) {
                    1
                } else {
                    -1
                }
            }
        };
        for k in i..j {
            let remaining = (j - k) as i32;
            let t = ns[k].start;
            // 直前の音程 (慣性: 2 度で動いていれば同じ向きへ続ける)
            let pd = if k >= 2 && ns[k - 1].step == c {
                c - ns[k - 2].step
            } else {
                0
            };
            let line = |rng: &mut Rng, c: i32| match right {
                Some(r) => step_toward(rng, st, h, t, c, r, remaining, pd),
                // 右のアンカーが無い (区間末尾) ときは下行気味に順次進行
                None => c + if rng.chance(0.65) { -1 } else { 1 },
            };
            // 音価と動きの対応: 長い (付点 4 分以上の) 骨格音の直後の弱拍は、次の骨格音の方へ 3〜5 度のコードトーンへ跳ぶ
            let leap = (k == i && i > 0 && ns[i - 1].len >= 6 * S16 && st.leap_long > 0.0)
                .then(|| {
                    let d = right.map_or(1, |r| if r < c { -1 } else { 1 });
                    (2..=4).map(|x| c + d * x).find(|&x| {
                        h.is_ct(t, x) && right.is_none_or(|r| (r - x).abs() <= remaining)
                    })
                })
                .flatten()
                .filter(|_| rng.chance(st.leap_long));
            let next = match ns[k].fig {
                _ if let Some(x) = leap => x,
                Figure::Line => line(rng, c),
                // ペダル: 音高は assign で決めた固定の音のまま
                Figure::Pedal if left.is_some() => ns[k].step,
                Figure::Repeat if left.is_some() => {
                    // 連打の後は、遠ければ次の強拍へ跳躍か順次で向かう
                    let far = right.is_some_and(|r| (r - c).abs() > 2);
                    if run < st.max_run && !(far && remaining == 1) {
                        c
                    } else {
                        line(rng, c)
                    }
                }
                Figure::Arp => arp_next(rng, st, h, t, c, &mut dir, right, remaining),
                _ => line(rng, c),
            };
            // 同じ向きの順次が 3 音程続いた後なら、3 度に跳ぶか同音で切る (音階をなぞらない)
            let d = next - c;
            let scale = d.abs() == 1
                && k >= 4
                && ns[k - 1].step == c
                && ns[k - 4..k].windows(2).all(|w| w[1].step - w[0].step == d);
            let next = if scale {
                let skip = c + 2 * d;
                if h.is_ct(t, skip) && right != Some(skip) {
                    skip
                } else {
                    c
                }
            } else {
                next
            };
            // 跳躍の直後は反対向きの順次で受ける (gap-fill)。順次の規則 (`step`) が半分以上のスタイルは 4 度以上、ほかは 5 度以上。
            // 分散和音の音型は 4 度の往復が型なので 5 度以上
            let leap = pd;
            let gap = if st.step >= 0.5 && ns[k].fig != Figure::Arp {
                3
            } else {
                4
            };
            let next = if leap.abs() >= gap && (next - c).signum() != -leap.signum() {
                c - leap.signum()
            } else {
                next
            };
            run = if next == c { run + 1 } else { 1 };
            let next = next.clamp(st.lo - 2, st.hi + 1);
            ns[k].role = match right {
                Some(r) if (next - c).signum() == (r - c).signum() && next != r => Role::Passing,
                _ => Role::Neighbor,
            };
            ns[k].step = next;
            ns[k].acc = h.alt(ns[k].start, next);
            c = next;
        }
        left = Some(c);
        i = j;
    }
}

/// 分散和音の次の音: 向き `dir` の最寄りのコードトーン (3〜4 度)。時々オクターブ跳躍。
/// 次の強拍 `right` を越えそうなとき・音域の端では向きを変える
#[allow(clippy::too_many_arguments)]
fn arp_next(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    t: i32,
    c: i32,
    dir: &mut i32,
    right: Option<i32>,
    remaining: i32,
) -> i32 {
    let ct = |from: i32, d: i32| (1..=4).map(|k| from + d * k).find(|&x| h.is_ct(t, x));
    if remaining == 1
        && let Some(r) = right
    {
        // 最後の弱拍: 次の強拍の隣のコードトーンから入る (同音と 2 度の往復は避ける)
        let mut best = None;
        for x in c - 4..=c + 4 {
            if x != c && x != r && h.is_ct(t, x) {
                let s = (x - r).abs() * 2 + (x - c).abs();
                if best.is_none_or(|(b, _)| s < b) {
                    best = Some((s, x));
                }
            }
        }
        if let Some((_, x)) = best {
            return x;
        }
    }
    if rng.chance(st.p_oct) {
        let o = c + 7 * *dir;
        if o >= st.lo && o <= st.hi {
            *dir = -*dir;
            return o;
        }
    }
    let mut x = ct(c, *dir).unwrap_or(c + *dir * 2);
    let overshoot = right.is_some_and(|r| (r - x).signum() == -*dir && r != x);
    if overshoot || x > st.hi + 2 || x < st.lo - 2 {
        *dir = -*dir;
        x = ct(c, *dir).unwrap_or(c + *dir * 2);
    }
    x
}

/// 弱拍 1 音分の進行: 遠ければ順次 (時々和音の跳躍) で近づき、近ければ刺繍音。`pd` は直前の音程 (慣性)
#[allow(clippy::too_many_arguments)]
fn step_toward(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    t: i32,
    c: i32,
    r: i32,
    remaining: i32,
    pd: i32,
) -> i32 {
    let d = r - c;
    if d.abs() > 2 * remaining + 1 {
        // 残りの音数では順次で届かない: 和音の跳躍で近づく
        let want = c + d.signum() * ((d.abs() - 1) / remaining).clamp(2, 4);
        return (want - 1..=want + 1)
            .filter(|&x| h.is_ct(t, x))
            .min_by_key(|&x| (x - want).abs())
            .unwrap_or(want);
    }
    if d.abs() >= 2 {
        if d.abs() >= 3 && rng.chance(st.p_skip.max(0.4 * (1.0 - st.leap_long)) * (1.0 - st.step)) {
            // 和音の跳躍 (アルペジオ)。目標を越えない範囲のコードトーン
            if let Some(x) = (2..d.abs())
                .map(|k| c + d.signum() * k)
                .find(|&x| h.is_ct(t, x))
            {
                return x;
            }
        }
        return c + d.signum();
    }
    if rng.chance(st.p_repeat) && c != r {
        return c;
    }
    if d == 0 {
        // 刺繍音 (2 度の往復) ばかりにならないよう、4 割は 3 度上下のコードトーンに跳んで戻る
        let d = if rng.chance(0.6) { 1 } else { -1 };
        if rng.chance(0.4 * (1.0 - st.step)) && h.is_ct(t, c + 2 * d) {
            return c + 2 * d;
        }
        // 半音の刺繍音より全音の刺繍音 (暗い音階で半音の進行が増えすぎない)
        let pit = |x: i32| h.scale.semis(x) + h.alt(t, x);
        let semi = |x: i32| (pit(x) - pit(c)).abs() == 1;
        return if semi(c + d) && !semi(c - d) {
            c - d
        } else {
            c + d
        };
    }
    if remaining == 1 {
        // 目標の隣 (c と反対側) から入るか、c の反対側の刺繍音
        return if rng.chance(0.5) {
            r + d.signum()
        } else {
            c - d.signum()
        };
    }
    let opts = [c + 1, c - 1];
    let ok: Vec<i32> = opts
        .into_iter()
        .filter(|&x| x != r && (x - r).abs() <= remaining)
        .collect();
    // 2 度で動いてきたなら同じ向きを優先する (慣性)
    let same = c + pd;
    // (音域の外へは続けない)
    if pd.abs() == 1
        && ok.contains(&same)
        && (st.lo..=st.hi).contains(&same)
        && rng.chance(0.5 + 0.4 * st.step)
    {
        return same;
    }
    if ok.is_empty() { c - d } else { *rng.pick(&ok) }
}

/// リズム骨格に音高を付ける
#[allow(clippy::too_many_arguments)]
fn assign(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    ns: &mut [Note],
    prev: Option<i32>,
    contour: Contour,
    cad: Option<&[i32]>,
    span: (i32, i32),
    avoid: Option<Figure>,
) {
    let n = ns.len();
    if n == 0 {
        return;
    }
    let len = (span.1 - span.0).max(1) as f64;
    let mut last = prev.unwrap_or_else(|| {
        let x = contour.height(0.0);
        (st.lo as f64 + (st.hi - st.lo) as f64 * x).round() as i32
    });
    // 共通音保持の型で保つ高さ: モチーフの骨格音の位置で最も多く置ける音 (コードトーンかぶつからないテンション)。
    // 同じ数なら輪郭の始まりの高さに近い音
    let pedal = (st.motion == Motion::Common).then(|| {
        let heads: Vec<i32> = (0..n)
            .filter(|&i| structural(st, &ns[i], i == n - 1))
            .map(|i| ns[i].start)
            .collect();
        let want = prev.unwrap_or(last);
        (st.lo..=st.hi)
            .max_by_key(|&c| {
                let fit = heads
                    .iter()
                    .filter(|&&t| h.is_ct(t, c) || tension_ok(h, t, c))
                    .count() as i32;
                (fit, -(c - want).abs())
            })
            .unwrap_or(want)
    });
    // 直前の骨格音への音程 (順次の規則。モチーフの最初は前の素材の最後の音程を知らないので 0)
    let mut last_iv = 0;
    let mut last_i = -1;
    for i in 0..n {
        let s = structural(st, &ns[i], i == n - 1);
        ns[i].role = if s { Role::Chord } else { Role::Passing };
        if !s {
            continue;
        }
        let x = (ns[i].start - span.0) as f64 / len;
        let target = st.lo as f64 + (st.hi - st.lo) as f64 * contour.height(x);
        let repeat_ok = rng.chance(st.p_repeat);
        let c = pick_ct(
            rng,
            st,
            h,
            ns[i].start,
            last,
            target,
            cad.filter(|_| i == n - 1),
            repeat_ok,
            pedal,
            // 直前の音の長さ (音価と動きの対応。モチーフの最初の音は 0 = 見ない)
            if i > 0 { ns[i - 1].len } else { 0 },
            (last_iv, i as i32 - last_i - 1),
        );
        ns[i].step = c;
        ns[i].acc = h.alt(ns[i].start, c);
        if tension_ok(h, ns[i].start, c) {
            ns[i].role = Role::Tension;
        }
        last_iv = c - last;
        last_i = i as i32;
        last = c;
    }
    // 応答 (末尾変化・対照) は原型と違う音型にして、問いと答えの対比を付ける
    let mut fig = *rng.weighted(st.figures);
    for _ in 0..4 {
        if Some(fig) != avoid {
            break;
        }
        fig = *rng.weighted(st.figures);
    }
    // 共通音保持は骨格音が同じ高さに留まるので、弱拍は連打でなく動く声部 (順次) にする
    if st.motion == Motion::Common && fig == Figure::Repeat {
        fig = Figure::Line;
    }
    // 骨格音の間ごとに、3 割は別の音型を混ぜる (分散和音と順次の混合。1 つの音型だけだと
    // 3 度ばかり・2 度ばかりの単調な線になる)
    let n = ns.len();
    let mut k = 0;
    while k < n {
        if ns[k].anchor() {
            ns[k].fig = fig;
            k += 1;
            continue;
        }
        let j = (k..n).find(|&x| ns[x].anchor()).unwrap_or(n);
        let f = if rng.chance(0.3) {
            match *rng.weighted(st.figures) {
                Figure::Pedal => Figure::Line,
                Figure::Repeat if st.motion == Motion::Common => Figure::Line,
                f => f,
            }
        } else {
            fig
        };
        for x in &mut ns[k..j] {
            x.fig = f;
        }
        k = j;
    }
    if fig == Figure::Pedal {
        set_pedal(rng, st, h, ns);
    }
    fill_weak(rng, st, h, ns, prev);
    add_appoggiaturas(rng, st, h, ns);
}

/// ペダルの音を決めて弱拍に置く: 弱拍の時点で最も多くコードトーンになる音を、骨格音の上 (多め) か下に取る
fn set_pedal(rng: &mut Rng, st: &Style, h: &Harm, ns: &mut [Note]) {
    let weak: Vec<usize> = (0..ns.len()).filter(|&i| !ns[i].anchor()).collect();
    let anchors: Vec<i32> = ns
        .iter()
        .filter(|n| n.role == Role::Chord)
        .map(|n| n.step)
        .collect();
    let (Some(&lo), Some(&hi)) = (anchors.iter().min(), anchors.iter().max()) else {
        return;
    };
    let above = rng.chance(0.65);
    let range = if above {
        hi + 1..=hi + 5
    } else {
        lo - 5..=lo - 1
    };
    let best = range
        // どの骨格音からも 6 度以内 (7 度以上の往復は無意味な乱高下に聞こえる)
        .filter(|&c| c >= st.lo - 3 && c <= st.hi + 3 && c - lo <= 5 && hi - c <= 5)
        .max_by_key(|&c| {
            let fit = weak.iter().filter(|&&i| h.is_ct(ns[i].start, c)).count() as i32;
            // 主音と 5 度を好む
            let home = matches!(c.rem_euclid(7), 0 | 4) as i32;
            (fit * 2 + home, -(c - if above { hi } else { lo }).abs())
        });
    match best {
        Some(p) => {
            for &i in &weak {
                ns[i].step = p;
            }
        }
        // 置ける音が無い (骨格音の幅が広い) ときは分散和音で埋める
        None => {
            for n in ns.iter_mut() {
                n.fig = Figure::Arp;
            }
        }
    }
}

/// 強拍のコードトーンの一部を 2 度上 (か下) の非和声音にし、次の弱拍で元の音へ解決させる
/// 小節頭は和声を決める位置なので避け、モチーフ 1 個につき 1 回まで
fn add_appoggiaturas(rng: &mut Rng, st: &Style, h: &Harm, ns: &mut [Note]) {
    for i in 0..ns.len().saturating_sub(1) {
        let (a, b) = (ns[i], ns[i + 1]);
        if a.role != Role::Chord
            || !is_strong(st, a.start)
            || a.start % BAR == 0
            || a.end() != b.start
            || a.len > 4 * S16
            || b.role == Role::Chord
            || !rng.chance(st.p_app)
        {
            continue;
        }
        let s = a.step + if rng.chance(0.7) { 1 } else { -1 };
        if h.is_ct(a.start, s) || !h.is_ct(b.start, a.step) {
            continue;
        }
        if ns.get(i + 2).is_some_and(|c| c.step == a.step) {
            continue;
        }
        ns[i + 1].step = a.step;
        ns[i + 1].acc = h.alt(b.start, a.step);
        ns[i + 1].role = Role::Chord;
        ns[i].step = s;
        ns[i].acc = h.alt(a.start, s);
        ns[i].role = Role::Appoggiatura;
        return;
    }
}

/// 変形後の音をコードに合わせ直す。骨格音が非和声音になっていれば最寄りのコードトーンへ動かし、
/// 動いた場合は弱拍を埋め直す
fn refit(rng: &mut Rng, st: &Style, h: &Harm, ns: &mut [Note], prev: Option<i32>) {
    refit_with(rng, st, h, ns, prev, false);
}

/// [`refit`]。`hold` (同じ音のまま繰り返すフック・リズムフェイク) は、テンションを使わない動きの型でも、強拍以外の
/// ぶつからない音 (テンション) は動かさない
fn refit_with(rng: &mut Rng, st: &Style, h: &Harm, ns: &mut [Note], prev: Option<i32>, hold: bool) {
    let mut moved = false;
    for i in 0..ns.len() {
        let n = ns[i];
        // テンションを使う型は、同じ音形を別のコードの上に置いたときぶつからない音ならテンションとして保つ
        // (同じ音形を進行の上で繰り返す)。テンションが移した先でコードトーンかぶつかる音なら骨格音として扱う
        let keep = (st.motion.tensions() || (hold && !is_strong(st, n.start)))
            && tension_ok(h, n.start, n.step)
            && (st.motion != Motion::Penta || penta(h, n.step));
        if n.role == Role::Tension && !keep {
            ns[i].role = Role::Chord;
        }
        if ns[i].role == Role::Chord && !h.is_ct(n.start, n.step) && keep {
            ns[i].role = Role::Tension;
        } else if ns[i].role == Role::Chord && !h.is_ct(n.start, n.step) {
            let up = rng.chance(0.5);
            let ds: [i32; 4] = if up { [1, -1, 2, -2] } else { [-1, 1, -2, 2] };
            if let Some(d) = ds.iter().find(|&&d| h.is_ct(n.start, n.step + d)) {
                ns[i].step += d;
                moved = true;
            }
        }
        ns[i].acc = h.alt(ns[i].start, ns[i].step);
    }
    // 倚音は解決音の 2 度上に置き直す (和声音になってしまうなら骨格音扱い)
    for i in 0..ns.len().saturating_sub(1) {
        if ns[i].role == Role::Appoggiatura {
            let s = ns[i + 1].step + 1;
            ns[i].step = s;
            ns[i].acc = h.alt(ns[i].start, s);
            if h.is_ct(ns[i].start, s) {
                ns[i].role = Role::Chord;
            }
        }
    }
    if moved {
        fill_weak(rng, st, h, ns, prev);
    }
}

pub fn shift(ns: &[Note], dt: i32, ds: i32) -> Vec<Note> {
    ns.iter()
        .map(|n| Note {
            start: n.start + dt,
            step: n.step + ds,
            ..*n
        })
        .collect()
}

/// 音域から大きくはみ出したらオクターブ単位で戻す
fn fit_range(st: &Style, ns: &mut [Note]) {
    let (Some(lo), Some(hi)) = (
        ns.iter().map(|n| n.step).min(),
        ns.iter().map(|n| n.step).max(),
    ) else {
        return;
    };
    let d = if hi > st.hi + 2 && lo - 7 >= st.lo - 3 {
        -7
    } else if lo < st.lo - 2 && hi + 7 <= st.hi + 3 {
        7
    } else {
        0
    };
    for n in ns.iter_mut() {
        n.step = (n.step + d).clamp(st.lo - 3, st.hi + 3);
    }
}

// ---------------------------------------------------------------------------
// モチーフとフレーズ
// ---------------------------------------------------------------------------

/// 新しいモチーフ (`at` から st.bars 小節) を作る
#[allow(clippy::too_many_arguments)]
fn motif(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    at: i32,
    prev: Option<i32>,
    contour: Contour,
    cad: Option<&[i32]>,
    avoid: Option<Figure>,
) -> Vec<Note> {
    let mut v = rhythm(rng, st, at, st.bars);
    assign(
        rng,
        st,
        h,
        &mut v,
        prev,
        contour,
        cad,
        (at, at + st.bars * BAR),
        avoid,
    );
    v
}

/// フレーズ (`bars` 小節) を作る。`base` は原型モチーフ (相対位置)。None なら新しく作る。
/// 返り値は (フレーズの音 (絶対位置), 原型モチーフ (相対位置))
#[allow(clippy::too_many_arguments)]
pub fn phrase(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    at: i32,
    bars: i32,
    form: &[Op],
    base: Option<&[Note]>,
    cadence: &[i32],
    prev: Option<i32>,
) -> (Vec<Note>, Vec<Note>) {
    let u = st.bars * BAR;
    let units = (bars * BAR / u).max(1);
    let contour = *rng.pick(st.contours);
    // 2 単位 (4 小節のモチーフ) のフレーズは、原型の終わりが問い (半終止)
    let base_cad = (units == 2).then_some(CAD_HALF);
    let base: Vec<Note> = match base {
        Some(b) => b.to_vec(),
        None => shift(
            &motif(rng, st, h, at, prev, contour, base_cad, None),
            -at,
            0,
        ),
    };
    let mut line: Vec<Note> = vec![];
    let mut last = prev;
    let avoid = base.first().map(|n| n.fig);
    for k in 0..units {
        let t = at + k * u;
        let op = form[k as usize % form.len()];
        let cad = if k == units - 1 {
            Some(cadence)
        } else if units >= 2 && k == units / 2 - 1 {
            Some(CAD_HALF)
        } else {
            None
        };
        let other = *rng.pick(&[
            Contour::Arch,
            Contour::Descend,
            Contour::Wave,
            Contour::Rise,
        ]);
        let mut v = match op {
            Same => {
                let mut v = shift(&base, t, 0);
                refit(rng, st, h, &mut v, last);
                v
            }
            Seq | Up(_) => {
                let v0 = shift(&base, t, 0);
                let k = match op {
                    Up(k) => k,
                    _ => best_transpose(st, h, &v0),
                };
                let mut v = shift(&v0, 0, k);
                fit_range(st, &mut v);
                refit(rng, st, h, &mut v, last);
                v
            }
            Invert => {
                let mut v = shift(&base, t, 0);
                let p0 = v[0].step;
                for n in &mut v {
                    n.step = 2 * p0 - n.step;
                }
                fit_range(st, &mut v);
                refit(rng, st, h, &mut v, last);
                v
            }
            Keep => {
                let mut v = shift(&base, t, 0);
                assign(rng, st, h, &mut v, last, other, cad, (t, t + u), avoid);
                v
            }
            Tail => tail_change(rng, st, h, &base, t, last, cad),
            Contrast => motif(rng, st, h, t, last, other, cad, avoid),
            Hook => {
                let mut v = shift(&base, t, 0);
                refit_with(rng, st, h, &mut v, last, true);
                v
            }
            Fake => fake(rng, st, h, &base, t, last),
        };
        if let Some(cd) = cad
            && matches!(op, Same | Seq | Up(_) | Invert | Hook | Fake)
            && k == units - 1
        {
            // 最後の単位が原型の反復でも終止音だけは合わせる
            set_cadence(st, h, &mut v, cd);
        }
        last = v.last().map(|n| n.step).or(last);
        line.extend(v);
    }
    probe(0, st.bars, &line);
    polish(rng, st, h, &mut line, at, bars * BAR);
    probe(1, st.bars, &line);
    (line, base)
}

/// リズムフェイク: 原型の音高の並びを保ち、リズムだけ変える。同じ音数でリズムの違う型を選び、無ければ
/// 拍頭の音を 16 分前へ食わせる。音はコードに合わせ直すが、ぶつからない音は保つ
fn fake(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    base: &[Note],
    t: i32,
    prev: Option<i32>,
) -> Vec<Note> {
    let src = shift(base, t, 0);
    let starts = |v: &[Note]| v.iter().map(|n| n.start).collect::<Vec<_>>();
    let mut v = (0..10)
        .map(|_| rhythm(rng, st, t, st.bars))
        .find(|r| r.len() == src.len() && starts(r) != starts(&src))
        .unwrap_or_else(|| {
            let mut v = src.clone();
            let c: Vec<usize> = (1..v.len())
                .filter(|&i| {
                    v[i].start % (4 * S16) == 0
                        && v[i].start % BAR != 0
                        && v[i - 1].start < v[i].start - S16
                })
                .collect();
            if !c.is_empty() {
                let i = *rng.pick(&c);
                v[i].start -= S16;
                v[i].len += S16;
                v[i - 1].len = v[i - 1].len.min(v[i].start - v[i - 1].start);
            }
            v
        });
    let n = v.len();
    for (i, (x, s)) in v.iter_mut().zip(&src).enumerate() {
        let strong = structural(st, x, i == n - 1);
        *x = Note {
            start: x.start,
            len: x.len,
            role: match s.role {
                _ if strong => Role::Chord,
                Role::Chord | Role::Tension | Role::Appoggiatura => Role::Passing,
                r => r,
            },
            ..*s
        };
    }
    refit_with(rng, st, h, &mut v, prev, true);
    v
}

/// 単位の後半を作り直す (末尾変化)
fn tail_change(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    base: &[Note],
    t: i32,
    prev: Option<i32>,
    cad: Option<&[i32]>,
) -> Vec<Note> {
    let u = st.bars * BAR;
    let split = if st.bars == 1 { 8 * S16 } else { u - BAR };
    let mut v: Vec<Note> = shift(base, t, 0)
        .into_iter()
        .filter(|n| n.start < t + split)
        .collect();
    for n in &mut v {
        n.len = n.len.min(t + split - n.start);
    }
    refit(rng, st, h, &mut v, prev);
    let old: Vec<(i32, i32)> = shift(base, t, 0)
        .iter()
        .filter(|n| n.start >= t + split)
        .map(|n| (n.start, n.step))
        .collect();
    let mut tail = vec![];
    for _ in 0..4 {
        let pool = if cad.is_some() && !st.ends.is_empty() {
            st.ends
        } else {
            st.tails
        };
        let cell = rng.pick(pool);
        tail = parse_cell(cell, t + split - split % BAR, split % BAR);
        if rng.chance(st.mutate) {
            mutate(rng, &mut tail);
        }
        let last = v.last().map(|n| n.step).or(prev);
        let c = *rng.pick(&[Contour::Descend, Contour::Arch, Contour::Rise]);
        let avoid = base.first().map(|n| n.fig);
        assign(
            rng,
            st,
            h,
            &mut tail,
            last,
            c,
            cad,
            (t + split, t + u),
            avoid,
        );
        let new: Vec<(i32, i32)> = tail.iter().map(|n| (n.start, n.step)).collect();
        if new != old && !tail.is_empty() {
            break;
        }
    }
    v.extend(tail);
    v
}

/// コードトーンが最も多く強拍に来る移調量 (0 以外)
fn best_transpose(st: &Style, h: &Harm, v: &[Note]) -> i32 {
    let mut best = (i32::MIN, 1);
    for k in [-3, -2, -1, 1, 2, 3] {
        let fit: i32 = v
            .iter()
            .filter(|n| n.role == Role::Chord && h.is_ct(n.start, n.step + k))
            .count() as i32
            * 4
            - k.abs()
            - v.iter()
                .filter(|n| n.step + k > st.hi + 2 || n.step + k < st.lo - 2)
                .count() as i32
                * 3;
        if fit > best.0 {
            best = (fit, k);
        }
    }
    best.1
}

/// 最後の音を終止音 (cad の度数) のうち最寄りのコードトーンにする
fn set_cadence(st: &Style, h: &Harm, v: &mut [Note], cad: &[i32]) {
    let Some(n) = v.last_mut() else { return };
    if cad.contains(&n.step.rem_euclid(7)) && h.is_ct(n.start, n.step) {
        return;
    }
    let cand = (st.lo - 1..=st.hi + 1)
        .filter(|&c| cad.contains(&c.rem_euclid(7)) && h.is_ct(n.start, c))
        .min_by_key(|&c| (c - n.step).abs());
    if let Some(c) = cand
        && (c - n.step).abs() <= 3
    {
        n.step = c;
        n.acc = h.alt(n.start, c);
        n.role = Role::Chord;
    }
}

/// フレーズ全体の仕上げ: 最高音の位置、跳躍後の反行、同音連打の上限
fn polish(rng: &mut Rng, st: &Style, h: &Harm, line: &mut [Note], at: i32, len: i32) {
    soften(h, line);
    recover_leaps(st, h, line);
    break_scales(h, line);
    place_climax(rng, st, h, line, at, len);
    limit_runs(st, h, line);
    snap_penta(st, h, line);
    connect(st, h, line);
}

/// 経過音で繋ぐ (docs/melody.md 6.21): 弱拍の 8 分以下の順次の音型 (`Figure::Line`) の音の並び (前後の音の間) を、
/// 前後と 2 度で繋がる高さへ選び直す。音はコードトーン・ぶつからないテンション・前後と 2 度で繋がる音 (経過音・刺繍音。
/// コードに縛らない) のどれか。2 度に加点、3 度・跳躍・同音に減点、跳躍のあとの反対向きの 2 度と 2 度のあとの同じ向きの
/// 2 度 (慣性) に加点、同じ向きの跳躍の連続に減点し、元の高さから離れるほど減点する (強さは `Style::step`)。
/// 強拍・長い音・アウフタクト・倚音・連打・分散和音・ペダルの音は動かさない。乱数は使わない
fn connect(st: &Style, h: &Harm, line: &mut [Note]) {
    if st.step <= 0.0 {
        return;
    }
    let joined = |a: &Note, b: &Note| b.start - a.end() <= 2 * S16;
    // 最高音 (頂点) は動かさず、それを超える高さも選ばない (`place_climax` の頂点の位置を保つ)
    let top = line
        .iter()
        .filter(|n| n.role != Role::Pickup)
        .map(|n| n.step)
        .max()
        .unwrap_or(i32::MAX);
    // 動かす音: 1・3 拍目の頭 (とスタイルの強拍) 以外の 4 分以下の音。8 分 (付点 8 分) を超える音はコードトーンか
    // ぶつからないテンションだけ
    let free = |i: usize| {
        let n = &line[i];
        i > 0
            && i + 1 < line.len()
            && n.start % (8 * S16) != 0
            && !is_strong(st, n.start)
            && n.len <= 4 * S16
            && n.step < top
            && n.fig == Figure::Line
            && matches!(
                n.role,
                Role::Passing | Role::Neighbor | Role::Chord | Role::Tension
            )
            && joined(&line[i - 1], n)
            && joined(n, &line[i + 1])
    };
    let free: Vec<bool> = (0..line.len()).map(free).collect();
    let pit = |t: i32, x: i32| h.scale.semis(x) + h.alt(t, x);
    // 半音の 2 度は全音より少し減点 (暗い音階で半音の進行が増えすぎない)
    let semi = |ta: i32, a: i32, tb: i32, b: i32| {
        if (pit(tb, b) - pit(ta, a)).abs() == 1 {
            0.4
        } else {
            0.0
        }
    };
    let iv = |d: i32| match d.abs() {
        0 => 1.2,
        1 => 0.0,
        2 => 1.0,
        a => 1.6 + 0.6 * (a - 3) as f64,
    };
    let turn = |d1: i32, d2: i32| {
        if d1 == 0 || d2 == 0 {
            0.0
        } else if d1.abs() >= 3 {
            if d1.signum() == d2.signum() {
                1.5
            } else if d2.abs() == 1 {
                -0.6
            } else {
                0.0
            }
        } else if d1.signum() != d2.signum() {
            0.2
        } else {
            0.0
        }
    };
    // 慣性: 同じ向きの 2 度が続くのに加点。ただし音階を 5 音以上なぞる (同じ向きの 2 度が 4 つ以上続く) のは減点
    // (`run` は d1 までに続いた同じ向きの 2 度の数)
    let inertia = |run: i32, d1: i32, d2: i32| {
        if d1.abs() == 1 && d2 == d1 {
            if run >= 3 { 2.0 } else { -0.3 }
        } else {
            0.0
        }
    };
    let run_of = |run: i32, d1: i32, d2: i32| {
        if d2.abs() != 1 {
            0
        } else if d2 == d1 {
            run + 1
        } else {
            1
        }
    };
    let mut i = 1;
    while i + 1 < line.len() {
        if !free[i] {
            i += 1;
            continue;
        }
        let a = i;
        let mut b = i;
        while b < line.len() && free[b] {
            b += 1;
        }
        i = b;
        // 並び line[a..b]、前 l = line[a - 1]、後 r = line[b] (固定)
        let (l, r) = (line[a - 1], line[b]);
        let ll = (a >= 2 && joined(&line[a - 2], &l)).then(|| line[a - 2].step);
        // l までに続いている同じ向きの 2 度の数
        let mut run0 = 0;
        let mut k = a - 1;
        while k >= 1 && joined(&line[k - 1], &line[k]) {
            let d = line[k].step - line[k - 1].step;
            if d.abs() != 1 || (k + 1 < a && line[k + 1].step - line[k].step != d) {
                break;
            }
            run0 += 1;
            k -= 1;
        }
        let n = b - a;
        let cands: Vec<Vec<i32>> = (a..b)
            .map(|k| {
                let o = line[k].step;
                let lo = o.min(l.step).min(r.step) - 2;
                let hi = o.max(l.step).max(r.step) + 2;
                // 音域の外へは、元の音より広げない
                let lo = lo.max((st.lo - 2).min(o));
                let hi = hi.min((st.hi + 2).max(o)).min(top - 1);
                (lo..=hi).collect()
            })
            .collect();
        // x (並びの k 番目の音) をその前後 p・q の間に置けるか
        let ok = |k: usize, p: i32, x: i32, q: i32| {
            let t = line[a + k].start;
            let tq = if k + 1 < n {
                line[a + k + 1].start
            } else {
                r.start
            };
            let tp = if k > 0 {
                line[a + k - 1].start
            } else {
                l.start
            };
            // 4 分の音は拍の頭ならコードトーンだけ (ハモリを重ねる骨格音。`harmonize`)
            let long = line[a + k].len >= 4 * S16;
            h.is_ct(t, x)
                || (tension_ok(h, t, x) && !(long && t % (4 * S16) == 0))
                || (free_len(h, t, x, line[a + k].len)
                    && (x - p).abs() == 1
                    && (q - x).abs() == 1
                    && (1..=2).contains(&(pit(t, x) - pit(tp, p)).abs())
                    && (1..=2).contains(&(pit(tq, q) - pit(t, x)).abs()))
        };
        let dev = |k: usize, x: i32| {
            0.35 * (x - line[a + k].step).abs() as f64
                + if h.is_ct(line[a + k].start, x) {
                    0.0
                } else {
                    0.05
                }
        };
        // 動的計画法: 状態 (直前の音, いまの音, 続いている同じ向きの 2 度の数)。k 番目の音の妥当性は次の音を決めたときに
        // 確かめる
        type St = (i32, i32, i32);
        let d0 = ll.map_or(0, |p| l.step - p);
        let mut layer: Vec<(St, f64, Vec<i32>)> = cands[0]
            .iter()
            .map(|&x| {
                let d = x - l.step;
                let c = st.step
                    * (iv(d)
                        + semi(l.start, l.step, line[a].start, x)
                        + turn(d0, d)
                        + inertia(run0, d0, d))
                    + dev(0, x);
                ((l.step, x, run_of(run0, d0, d)), c, vec![x])
            })
            .collect();
        for k in 0..n {
            let nexts: Vec<i32> = if k + 1 < n {
                cands[k + 1].clone()
            } else {
                vec![r.step]
            };
            let mut out: Vec<(St, f64, Vec<i32>)> = vec![];
            for ((p, x, run), c, path) in &layer {
                for &q in &nexts {
                    if !ok(k, *p, *x, q) {
                        continue;
                    }
                    let (d1, d2) = (x - p, q - x);
                    let tq = if k + 1 < n {
                        line[a + k + 1].start
                    } else {
                        r.start
                    };
                    let mut c = c + st.step
                        * (iv(d2)
                            + semi(line[a + k].start, *x, tq, q)
                            + turn(d1, d2)
                            + inertia(*run, d1, d2));
                    if k + 1 < n {
                        c += dev(k + 1, q);
                    }
                    let key = (*x, q, run_of(*run, d1, d2));
                    match out.iter_mut().find(|e| e.0 == key) {
                        Some(e) if e.1 <= c => {}
                        Some(e) => {
                            e.1 = c;
                            e.2 = path.clone();
                            e.2.push(q);
                        }
                        None => {
                            let mut path = path.clone();
                            path.push(q);
                            out.push((key, c, path));
                        }
                    }
                }
            }
            layer = out;
        }
        let Some((_, _, path)) = layer.into_iter().min_by(|x, y| x.1.total_cmp(&y.1)) else {
            continue;
        };
        for k in 0..n {
            let x = path[k];
            let t = line[a + k].start;
            let (p, q) = (if k == 0 { l.step } else { path[k - 1] }, path[k + 1]);
            line[a + k].step = x;
            line[a + k].acc = h.alt(t, x);
            // 骨格音 (コードトーン・テンション) はそのまま骨格音として、経過音になった音と弱拍の音は経過音・刺繍音にする
            let anchor = line[a + k].anchor();
            line[a + k].role = if anchor && h.is_ct(t, x) {
                Role::Chord
            } else if anchor && tension_ok(h, t, x) {
                Role::Tension
            } else if (x - p).signum() == (q - x).signum() {
                Role::Passing
            } else {
                Role::Neighbor
            };
        }
    }
}

/// コードに縛らない経過音・刺繍音を置ける音か (docs/melody.md 6.21): 1・3 拍目の頭でなく短い ([`free_len`])、弱拍を埋める音
fn passing_slot(h: &Harm, n: &Note) -> bool {
    n.start % (8 * S16) != 0
        && free_len(h, n.start, n.step, n.len)
        && matches!(n.role, Role::Passing | Role::Neighbor)
}

/// ペンタトニックの型 ([`Motion::Penta`]): 5 音音階に無い音を隣の 5 音音階の音 (次の音の向きを優先。コードトーンか、
/// 構成音と半音でぶつからない音) へ動かす。コードトーンでない音はテンションとして残す (仕上げで寄せ直さない)。
/// アウフタクト・倚音は動かさない
fn snap_penta(st: &Style, h: &Harm, line: &mut [Note]) {
    if st.motion != Motion::Penta {
        return;
    }
    for i in 0..line.len() {
        let n = line[i];
        if matches!(n.role, Role::Pickup | Role::Appoggiatura) {
            continue;
        }
        let t = n.start;
        // 前後と 2 度で繋がる弱拍の短い音 (経過音・刺繍音) は 5 音音階の外でも残す (docs/melody.md 6.21)
        let near = |k: Option<usize>| {
            k.and_then(|k| line.get(k))
                .is_some_and(|x| (x.step - n.step).abs() == 1)
        };
        if passing_slot(h, &n) && near(i.checked_sub(1)) && near(Some(i + 1)) {
            continue;
        }
        let usable = |c: i32| penta(h, c) && (h.is_ct(t, c) || tension_ok(h, t, c));
        let s = if usable(n.step) {
            n.step
        } else {
            let d = line
                .get(i + 1)
                .map_or(1, |x| if x.step < n.step { -1 } else { 1 });
            // 前の音と同じ高さに寄せると同音が増えるので、できれば避ける
            let before = i.checked_sub(1).map(|k| line[k].step);
            let cands = [n.step + d, n.step - d];
            match cands
                .iter()
                .find(|&&c| usable(c) && Some(c) != before)
                .or_else(|| cands.iter().find(|&&c| usable(c)))
            {
                Some(&c) => c,
                None => continue,
            }
        };
        line[i].step = s;
        line[i].acc = h.alt(t, s);
        line[i].role = if h.is_ct(t, s) {
            if n.role == Role::Tension {
                Role::Chord
            } else {
                n.role
            }
        } else {
            Role::Tension
        };
    }
}

/// 4 分音符以上の長さの非和声音がコードトーンと半音でぶつかるなら、近くのコードトーンへ動かす
/// (伴奏が持続音を鳴らすので、短 2 度・長 7 度で濁り続ける)。倚音とアウフタクトは意図した非和声音なので除く
fn soften(h: &Harm, line: &mut [Note]) {
    for i in 0..line.len() {
        let n = line[i];
        if n.len < 4 * S16
            || matches!(n.role, Role::Appoggiatura | Role::Pickup)
            || h.is_ct(n.start, n.step)
            || !h.rubs(n.start, n.step)
        {
            continue;
        }
        let toward = line.get(i + 1).map_or(0, |x| (x.step - n.step).signum());
        let cand = [toward, -toward, 1, -1, 2, -2]
            .into_iter()
            .filter(|&d| d != 0)
            .map(|d| n.step + d)
            .find(|&c| h.is_ct(n.start, c));
        if let Some(c) = cand {
            line[i].step = c;
            line[i].acc = h.alt(n.start, c);
            line[i].role = Role::Chord;
        }
    }
}

/// 最高音をフレーズ内の st.climax の範囲に 1 回だけ置く
fn place_climax(rng: &mut Rng, st: &Style, h: &Harm, line: &mut [Note], at: i32, len: i32) {
    // 範囲の端は 16 分に切り捨てる
    let w0 = at + (st.climax.0 * (len / S16) as f64) as i32 * S16;
    let w1 = at + (st.climax.1 * (len / S16) as f64) as i32 * S16;
    let cands: Vec<usize> = (0..line.len())
        .filter(|&i| line[i].role == Role::Chord && line[i].start >= w0 && line[i].start < w1)
        .collect();
    let Some(&top) = cands.iter().max_by_key(|&&i| (line[i].step, rng.below(4))) else {
        return;
    };
    let others = |top: usize| {
        line.iter()
            .enumerate()
            .filter(|&(i, _)| i != top)
            .map(|(_, n)| n.step)
            .max()
            .unwrap_or(i32::MIN)
    };
    if line[top].step > others(top) {
        return;
    }
    // 上に置けるコードトーンがある候補 (最も高い候補から順に)。メロディはスケールの音だけなので、
    // 短調の V の上などでは最も高い候補の上にコードトーンが無いことがある
    // 上げた音と前後の音の間にオクターブを超える跳躍を新しく作らない (反行形などで低く下りた線の直後の頂点。docs/melody.md 6.21)
    let raise = |i: usize| {
        let t = line[i].start;
        let near = |j: Option<usize>, c: i32| {
            j.and_then(|j| line.get(j))
                .is_none_or(|n| (c - n.step).abs() <= 7.max((line[i].step - n.step).abs()))
        };
        (others(i) + 1..=st.hi + 1)
            .find(|&c| h.is_ct(t, c))
            .filter(|&c| near(i.checked_sub(1), c) && near(Some(i + 1), c))
    };
    let mut order = cands.clone();
    order.sort_by_key(|&i| (i != top, -line[i].step));
    let Some((top, c)) = order.into_iter().find_map(|i| raise(i).map(|c| (i, c))) else {
        // 上に置けないときは、他の最高音を下げる
        let m = line[top].step;
        for i in 0..line.len() {
            if i != top && line[i].step >= m {
                let s = (line[i].step - 3..line[i].step)
                    .rev()
                    .find(|&c| line[i].role != Role::Chord || h.is_ct(line[i].start, c))
                    .unwrap_or(line[i].step - 1);
                line[i].step = s;
                line[i].acc = h.alt(line[i].start, s);
            }
        }
        return;
    };
    line[top].step = c;
    line[top].acc = h.alt(line[top].start, c);
    // 頂点の直前の弱拍は下から順次で近づける (その前の音から跳躍になるなら近づけない)
    let c = line[top].step;
    let mut k = top;
    let mut s = c;
    while k > 0
        && !line[k - 1].anchor()
        && line[top].start - line[k - 1].start <= 4 * S16
        && (k < 2 || (s - 1 - line[k - 2].step).abs() <= 3)
    {
        k -= 1;
        s -= 1;
        line[k].step = s;
        line[k].acc = h.alt(line[k].start, s);
        line[k].role = Role::Passing;
    }
}

/// キメ・最高潮の 7 度・9 度 (docs/melody.md 6.22): 区間 `a..e` (ドロップの 8 小節) の主旋律の最高音 (頂点) と、1・3 拍目の
/// 頭の付点 4 分以上の音 (キメ) を、確率 `w` で、そのときのコードの 9 度か短 7 度 (短調系の曲の頂点は 11 度と 13 度も)
/// へ動かす。動かす先はスケールの音で、構成音と半音でぶつからず、3 度と 5 度を持つ和音 (7th 付きを含む。sus・dim・
/// aug・借用和音は除く) の上だけ。頂点は 1〜2 段上 (短調系の曲は前後を含めた音域が 2 オクターブに収まれば 3 段上まで。`ok` が許す高さまで)、キメは頂点より低い 1〜2 段上か下。次の音 (8 分以内に続く) が 2 度下のコードトーンか、同じ高さで
/// 次のコードのコードトーンなら解決しているので、そのまま置く。そうでなければ、次の音が弱拍の 4 分以下の音なら 2 度下の
/// コードトーンへ直し (コードトーンからコードトーンへ)、それも無理なら 4 分以上の音を割って後半を 2 度下のコードトーンに
/// する (倚音の解決)。
/// 4 小節の最後の音 (フレーズの終止) と、元がコードトーンでない音と、前に動かした音の解決先の音は動かさない
pub fn peak_tensions(
    rng: &mut Rng,
    h: &Harm,
    line: &mut Vec<Note>,
    (a, e): (i32, i32),
    w: f64,
    ok: &dyn Fn(&Note) -> bool,
) {
    let mut idx: Vec<usize> = (0..line.len())
        .filter(|&i| {
            (a..e).contains(&line[i].start)
                && !matches!(line[i].role, Role::Pickup | Role::Repeat | Role::Roll32)
        })
        .collect();
    idx.sort_by_key(|&i| line[i].start);
    let Some(top) = idx
        .iter()
        .copied()
        .max_by_key(|&i| (line[i].step, -line[i].start))
    else {
        return;
    };
    let phrase = |t: i32| (t - a) / (4 * BAR);
    let joined = |x: &Note, y: &Note| y.start - x.end() <= 2 * S16;
    // 短調系の曲 (スケールの 3 度が短 3 度) の頂点では、短 3 度の和音の上の 11 度 (根音から 5 半音。2 度下の 3 度へ解決する) と
    // 13 度 (9 半音。2 度下の 5 度へ解決する) も使う。短 3 度の和音の上の 9 度は 3 度と半音でぶつかる (長 3 度の和音の上の
    // 11 度も同じ) ので、ぶつからないテンションで補う。キメ (強拍) には使わない (強拍のコードトーンを減らしすぎる。docs/melody.md 6.22)
    let minor = h.scale.semis(2) == 3;
    let good = |t: i32, c: i32, climax: bool| {
        let ch = h.chord(t);
        h.alt(t, c) == 0
            && !h.color(t)
            && !h.rubs(t, c)
            && match h.rel(t, c) {
                2 | 10 => true,
                5 => minor && climax && ch.tones.contains(&3),
                9 => minor && climax,
                _ => false,
            }
            && ch.tones.contains(&7)
            && ch.tones.iter().any(|&x| x == 3 || x == 4)
    };
    let mut split: Vec<Note> = vec![];
    // 前に動かした音の解決先 (動かすと解決が崩れる)
    let mut res_to = None;
    for k in 0..idx.len() {
        let i = idx[k];
        let n = line[i];
        let climax = i == top;
        if !climax && !(n.start % (8 * S16) == 0 && n.len >= 6 * S16) {
            continue;
        }
        if !rng.chance(w) || res_to == Some(i) {
            continue;
        }
        // スケール外の装飾音 (`Role::Chroma`) の解決先は動かさない (半音で解決しなくなる)
        if i > 0 && line[i - 1].role == Role::Chroma && line[i - 1].end() == n.start {
            continue;
        }
        // 4 小節の最後の音 (フレーズの終止) は動かさない
        let Some(&j) = idx.get(k + 1) else { continue };
        let q = line[j];
        if j == top || phrase(q.start) != phrase(n.start) || !h.is_ct(n.start, n.step) {
            continue;
        }
        // 直前の音 (区間の前のアウフタクトを含む)
        let prev = line
            .iter()
            .filter(|x| x.start < n.start)
            .max_by_key(|x| x.start)
            .copied();
        let after = idx.get(k + 2).map(|&x| line[x]).filter(|r| joined(&q, r));
        // 長い音を割るときの前半 (4 分以上の音の半分を 8 分に切り捨てる。8 分以上)
        let head = (n.len / 2 / (2 * S16) * (2 * S16)).max(2 * S16);
        // 3 段上げるときは、前後 8 小節を含めた音域を 2 オクターブに収める (セクション内の音域)
        let low = line
            .iter()
            .filter(|x| (a - 8 * BAR..e + 8 * BAR).contains(&x.start))
            .map(|x| semi(h, x))
            .min();
        // 短調系の曲の頂点は 3 段上まで (短 3 度の和音の根音 → 11 度、長 3 度の和音の 3 度 → 13 度。1〜2 段上はぶつかるか構成音)
        let ds: &[i32] = match (climax, minor) {
            (true, false) => &[1, 2],
            (true, true) => &[1, 2, 3],
            _ => &[1, 2, -1, -2],
        };
        // (段, 解決の仕方)。次の音がそのまま解決する > 次の音を直す > 音を割る の順
        let mut pick: Option<(i32, Res)> = None;
        for &d in ds {
            let c = n.step + d;
            let m = Note {
                step: c,
                acc: 0,
                role: Role::Peak,
                ..n
            };
            // 伸ばしている間にコードが変わっても、構成音と半音でぶつからない (コードトーンになるのはよい)
            let held = |len: i32| {
                (n.start..n.start + len)
                    .step_by(S16 as usize)
                    .all(|t| h.is_ct(t, c) || !h.rubs(t, c))
            };
            // 解決の音 (2 度下) も `ok` が許す高さ (音を直す・割るときに置く)
            if !good(n.start, c, climax)
                || !ok(&m)
                || !ok(&Note { step: c - 1, ..m })
                || (d == 3 && low.is_none_or(|l| h.scale.semis(c) - l > 24))
                || (!climax && c >= line[top].step)
                || prev.is_some_and(|p| p.step == c || (p.step - c).abs() > 7)
                // 前の非和声音 (経過音・刺繍音) は 2 度で繋がったままにする (浮かせない)
                || prev.is_some_and(|p| {
                    joined(&p, &n) && !h.is_ct(p.start, p.step) && (p.step - c).abs() != 1
                })
            {
                continue;
            }
            // 5 度以上の跳躍で入るなら、跳躍の後は反対向きへ動く (上へ跳んで 2 度下へ解決する形だけ)
            let leap = prev.filter(|p| joined(p, &n)).map_or(0, |p| c - p.step);
            if leap <= -4 {
                continue;
            }
            let res = if !held(n.len) || !joined(&n, &q) {
                None
            } else if (q.step == c - 1 || (q.step == c && leap < 4)) && h.is_ct(q.start, q.step) {
                Some(Res::Next)
            } else if q.len <= 4 * S16
                && matches!(
                    q.role,
                    Role::Chord | Role::Passing | Role::Neighbor | Role::Tension
                )
                && h.is_ct(q.start, c - 1)
                // 直した音の次は、コードトーンなら 4 度以内 (5 度以上の跳躍を新しく作らない)、そうでなければ 2 度 (経過音・刺繍音を浮かせない)
                && after.is_none_or(|r| {
                    let d = (r.step - (c - 1)).abs();
                    d != 0 && (d == 1 || (d <= 3 && h.is_ct(r.start, r.step)))
                })
            {
                Some(Res::Fix)
            } else {
                None
            };
            // 割る: 前半を 7 度・9 度、後半を 2 度下のコードトーン (倚音の解決)
            let res = res.or_else(|| {
                (n.len >= 4 * S16
                    && held(head)
                    && (n.start + head..n.end())
                        .step_by(S16 as usize)
                        .all(|t| h.is_ct(t, c - 1)))
                .then_some(Res::Split)
            });
            if let Some(r) = res
                && pick.is_none_or(|x| r < x.1)
            {
                pick = Some((c, r));
            }
        }
        let Some((c, res)) = pick else { continue };
        res_to = (res != Res::Split).then_some(j);
        line[i].step = c;
        line[i].acc = 0;
        line[i].role = Role::Peak;
        match res {
            Res::Next => {}
            Res::Fix => {
                line[j].step = c - 1;
                line[j].acc = h.alt(q.start, c - 1);
                line[j].role = Role::Chord;
            }
            Res::Split => {
                line[i].len = head;
                split.push(Note {
                    start: n.start + head,
                    len: n.len - head,
                    step: c - 1,
                    acc: h.alt(n.start + head, c - 1),
                    role: Role::Chord,
                    ..n
                });
            }
        }
    }
    line.extend(split);
    line.sort_by_key(|n| n.start);
}

/// [`peak_tensions`] の 7 度・9 度の解決の仕方 (先にあるものほど優先)
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Res {
    /// 次の音が 2 度下のコードトーンか、同じ高さで次のコードのコードトーン
    Next,
    /// 次の音 (4 分以下) を 2 度下のコードトーンへ直す
    Fix,
    /// 長い音を割り、後半を 2 度下のコードトーンにする
    Split,
}

fn semi(h: &Harm, n: &Note) -> i32 {
    h.scale.semis(n.step) + n.acc
}

/// 5 度以上の跳躍の次の音は反対方向へ動かす
fn recover_leaps(st: &Style, h: &Harm, line: &mut [Note]) {
    for i in 1..line.len().saturating_sub(1) {
        let a = semi(h, &line[i]) - semi(h, &line[i - 1]);
        if a.abs() < 7 || line[i + 1].start - line[i].end() > 4 * S16 {
            continue;
        }
        let b = line[i + 1].step - line[i].step;
        if b != 0 && b.signum() != a.signum() {
            continue;
        }
        let dir = -a.signum();
        let t = line[i + 1].start;
        let base = line[i].step;
        let s = if line[i + 1].anchor() {
            (1..=3).map(|k| base + dir * k).find(|&c| h.is_ct(t, c))
        } else {
            Some(base + dir)
        };
        if let Some(s) = s.filter(|&s| s >= st.lo - 3) {
            line[i + 1].step = s;
            line[i + 1].acc = h.alt(t, s);
        }
    }
}

/// 跳躍のあとの反対向きの順次 (docs/melody.md 6.20 の規則 1): 4 度以上の跳躍の後、次に動く音 (同音の連打は飛ばす。
/// 2 拍以内・小節頭でない) が反対向きの順次でなければ、跳躍の着いた音から反対向きに 2 度の音へ直す。直す音は弱拍の音か、
/// 直した先がコードトーン (テンションを使う型はぶつからないテンション) の骨格音だけ。その後の弱拍も、次の骨格音が
/// 同じ向きの先にあれば順次で降りて (登って) 繋ぐ。次の骨格音へ 4 度以上の跳躍が残るなら直さない。原型の反復どうしで
/// 同じ直し方になるよう、乱数は使わない
fn fill_gaps(st: &Style, h: &Harm, line: &mut [Note]) {
    for i in 1..line.len() {
        let a = line[i].step - line[i - 1].step;
        // モチーフの頭へ跳ぶ跳躍 (反復の継ぎ目) は見ない: 直すと原型の頭の音形が反復ごとに変わる
        if a.abs() < 3
            || line[i].start - line[i - 1].end() > 2 * S16
            || line[i].start % (st.bars * BAR) == 0
        {
            continue;
        }
        let Some(j) = (i + 1..line.len()).find(|&j| line[j].step != line[i].step) else {
            continue;
        };
        let n = line[j];
        // 8 小節の終わりの音 (終止) は直さない (主題は 8 小節の境目から始まる)
        let cadence = line[j + 1..]
            .iter()
            .find(|x| x.role != Role::Pickup)
            .is_none_or(|x| x.start / (8 * BAR) != n.start / (8 * BAR));
        if cadence {
            continue;
        }
        let b = n.step - line[i].step;
        if (b.signum() == -a.signum() && b.abs() == 1)
            || n.start - line[i].end() > 8 * S16
            || n.start % BAR == 0
            || n.start - line[j - 1].end() > 2 * S16
            || matches!(n.role, Role::Pickup | Role::Appoggiatura)
        {
            continue;
        }
        let d = -a.signum();
        let mut s = line[i].step + d;
        // テンションを使う型と、順次の規則 (`step`) のあるスタイルの拍の頭以外は、ぶつからないテンションでも受ける
        let tens = st.motion.tensions() || (st.step > 0.0 && n.start % (4 * S16) != 0);
        let fits = !n.anchor() || h.is_ct(n.start, s) || (tens && tension_ok(h, n.start, s));
        if !fits || s < st.lo - 3 || s > st.hi + 3 {
            continue;
        }
        // 直す音の列: j と、その後の弱拍 (次の骨格音がまだ同じ向きに 2 段以上先なら順次で続ける)
        let mut set = vec![(j, s)];
        let mut k = j + 1;
        while k < line.len()
            && !line[k].anchor()
            && line[k].start - line[k - 1].end() <= 2 * S16
            && line[k].role != Role::Pickup
        {
            let r = (k..line.len())
                .find(|&x| line[x].anchor())
                .map(|x| line[x].step);
            if r.is_none_or(|r| (r - s) * d < 2) {
                break;
            }
            s += d;
            set.push((k, s));
            k += 1;
        }
        if line.get(k).is_some_and(|x| (x.step - s).abs() >= 3) {
            continue;
        }
        // 仕上げ (`tidy`) で戻されないよう、コードトーンでない音は次の音へ 2 度で進む (経過音・刺繍音) ものだけ
        let after = |m: usize| set.get(m + 1).map(|x| x.1).or(line.get(k).map(|x| x.step));
        let explained = set.iter().enumerate().all(|(m, &(x, v))| {
            h.is_ct(line[x].start, v)
                || (tens && tension_ok(h, line[x].start, v))
                || (free_len(h, line[x].start, v, line[x].len)
                    && after(m).is_some_and(|y| (y - v).abs() == 1))
        });
        if !explained {
            continue;
        }
        for (x, v) in set {
            let t = line[x].start;
            line[x].step = v;
            line[x].acc = h.alt(t, v);
            if !h.is_ct(t, v) && tens && tension_ok(h, t, v) {
                line[x].role = Role::Tension;
            }
        }
    }
}

/// 同音の連続を st.max_run までにする (弱拍を刺繍音に変える)
pub fn limit_runs(st: &Style, h: &Harm, line: &mut [Note]) {
    let mut run = 1;
    for i in 1..line.len() {
        let same = line[i].step == line[i - 1].step && line[i].acc == line[i - 1].acc;
        run = if same { run + 1 } else { 1 };
        if run > st.max_run {
            let t = line[i].start;
            let up = line[i].step + 1;
            let s = if line[i].role == Role::Chord {
                (1..=2)
                    .flat_map(|k| [line[i].step + k, line[i].step - k])
                    .find(|&c| h.is_ct(t, c))
                    .unwrap_or(up)
            } else {
                up
            };
            line[i].step = s;
            line[i].acc = h.alt(t, s);
            run = 1;
        }
    }
}

/// 同じ向きの順次進行が 4 音程続いたら、次の弱拍を同音にして音階の上り下りを切る
/// (ポップスの旋律では順次進行が同じ向きに続く傾向がほぼ無い。docs/melody.md 1 章)
fn break_scales(h: &Harm, line: &mut [Note]) {
    let mut run = (0, 0);
    for i in 1..line.len() {
        let d = line[i].step - line[i - 1].step;
        run = if d.abs() == 1 && d == run.1 {
            (run.0 + 1, d)
        } else if d.abs() == 1 {
            (1, d)
        } else {
            (0, 0)
        };
        if run.0 > 3 && !line[i].anchor() {
            line[i].step = line[i - 1].step;
            line[i].acc = h.alt(line[i].start, line[i].step);
            run = (0, 0);
        }
    }
}

/// アウフタクトの音の選び方 (頭の音へどう入るか)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PickKind {
    /// 下から順次で駆け上がる (最も多い)
    StepUp,
    /// 上から順次で降りる
    StepDown,
    /// その時点の (= 前の小節の) コードトーンの分散で駆け上がる
    Arp,
    /// 同音連打で入る (頭の音の先取り)
    Repeat,
    /// 回り込み (上 → 下 → 頭)
    Turn,
}

/// フレーズ 1 つ分のアウフタクトの型。8 小節目の頭でも同じ型 (長さ・リズム・音の選び方) を使う
#[derive(Clone, Debug)]
pub struct PickupPlan {
    /// 音価の列 ([`S16`] の単位、合計がアウフタクトの長さ)
    pub rhythm: Vec<i32>,
    pub kind: PickKind,
    /// セクション頭に加えて 8 小節ごとの頭にも付けるか
    pub mid: bool,
}

/// 長さ L (16 分単位) のアウフタクトのリズム候補。pickup_unit = 2 (8 分基調) なら 16 分を避ける
fn pickup_rhythms(len: i32, unit: i32) -> &'static [&'static [i32]] {
    match (len, unit) {
        (2, 1) => &[&[2], &[1, 1]],
        (2, _) => &[&[2]],
        (3, _) => &[&[1, 2], &[1, 1, 1]],
        (4, 1) => &[&[2, 2], &[1, 1, 1, 1], &[2, 1, 1]],
        (4, _) => &[&[2, 2], &[4]],
        (6, 1) => &[&[2, 2, 2], &[2, 1, 1, 2]],
        (6, _) => &[&[2, 2, 2], &[4, 2]],
        (8, _) => &[&[2, 2, 2, 2], &[4, 2, 2]],
        _ => &[&[4, 2, 2, 2, 2], &[4, 4, 2, 2]],
    }
}

/// セクションの入りのアウフタクトの型を選ぶ。付けないなら None。`main` はサビ・ドロップ・主題の入り
/// (st.pickup の確率)、それ以外の入りは 6 割の確率にする
/// `beats` は、弱起の間に来る拍の頭 (キック) を必ず踏む型にする (docs/melody.md 6.29)
pub fn plan_pickup(rng: &mut Rng, st: &Style, main: bool, beats: bool) -> Option<PickupPlan> {
    let p = if main { st.pickup } else { st.pickup * 0.6 };
    if !rng.chance(p) {
        return None;
    }
    let len = *rng.weighted(st.pickup_lens);
    let rhythm: &[i32] = match *rng.pick(pickup_rhythms(len, st.pickup_unit)) {
        // 3 拍目の裏から 4 分伸ばすと、4 拍目の頭をまたぐ
        [4, 2] if beats => &[2, 4],
        r => r,
    };
    let rhythm = rhythm.iter().map(|d| d * S16).collect();
    let kind = *rng.weighted(&[
        (PickKind::StepUp, 0.35),
        (PickKind::StepDown, 0.15),
        (PickKind::Arp, 0.25),
        (PickKind::Repeat, 0.15),
        (PickKind::Turn, 0.1),
    ]);
    let mid = rng.chance(st.pickup_mid);
    Some(PickupPlan { rhythm, kind, mid })
}

/// `line` (`at` から `bars` 小節) に、型 `plan` でアウフタクトを付ける。付ける頭はセクションの頭 (`at`) と、
/// `plan.mid` なら 8 小節ごとの頭だけ (どれも小節の 1 拍目)。前の音とは重ならないようにし、入る余地が
/// 足りない頭では短くするか付けない
pub fn pickups(st: &Style, h: &Harm, line: &mut Vec<Note>, at: i32, bars: i32, plan: &PickupPlan) {
    let every = if plan.mid { 8 * BAR } else { bars * BAR };
    let mut t = at;
    while t < at + bars * BAR {
        add_pickup(st, h, line, t, plan);
        t += every;
    }
    // 駆け上がりがそのまま頭の後の順次に続くと長い音階になるので切る
    break_scales(h, line);
}

/// 頭 `head` の前にアウフタクトを 1 つ付ける
fn add_pickup(st: &Style, h: &Harm, line: &mut Vec<Note>, head: i32, plan: &PickupPlan) {
    let Some(first) = line
        .iter()
        .find(|n| n.start == head && n.role != Role::Pickup)
        .copied()
    else {
        return;
    };
    // 前の骨格音 (頭より前で最後に発音するコードトーン・倚音) は 8 分以上残す。その後の経過音・刺繍音は
    // アウフタクトに置き換えてよい。足りなければアウフタクトを短くする
    let prev = line
        .iter()
        .filter(|n| n.start < head && n.role != Role::Pickup && n.anchor())
        .map(|n| n.start)
        .max();
    let room = prev.map_or(12 * S16, |p| (head - p - 2 * S16).min(12 * S16));
    let mut rhythm = plan.rhythm.clone();
    while rhythm.iter().sum::<i32>() > room && !rhythm.is_empty() {
        rhythm.remove(0);
    }
    if rhythm.is_empty() {
        return;
    }
    let len: i32 = rhythm.iter().sum();
    let start = head - len;
    let times: Vec<i32> = rhythm
        .iter()
        .scan(start, |t, &d| {
            let x = *t;
            *t += d;
            Some(x)
        })
        .collect();
    let n = times.len();
    // 頭から逆向きに音を決める。最後の 3 音までは型どおり、それより前はコードトーンを下へ分散
    let mut steps = vec![0; n];
    // 分散和音は 3 度以上下のコードトーンへ (2 度だと音階の連続になる)
    let below_ct = |t: i32, from: i32| (2..=4).map(|k| from - k).find(|&c| h.is_ct(t, c));
    // 頭の同音連続 (連打の上限を超えないように)
    let run = line
        .iter()
        .filter(|x| x.start >= head && x.role != Role::Pickup)
        .take_while(|x| x.step == first.step)
        .count();
    // 頭の後が順次で同じ向きに続くなら、順次のアウフタクトは長い音階になるので分散和音で入る
    let after = line
        .iter()
        .find(|x| x.start > head && x.role != Role::Pickup)
        .map_or(0, |x| x.step - first.step);
    let kind = match plan.kind {
        PickKind::StepUp if after == 1 => PickKind::Arp,
        PickKind::StepDown if after == -1 => PickKind::Arp,
        k => k,
    };
    let mut next = first.step;
    for k in (0..n).rev() {
        let d = (n - k) as i32; // 頭までの音数
        let t = times[k];
        let s = match kind {
            PickKind::StepUp if d <= 2 => first.step - d,
            PickKind::StepDown if d <= 2 => first.step + d,
            PickKind::Repeat if d <= 2 && run + d as usize <= st.max_run.max(2) => first.step,
            PickKind::Repeat if d <= 2 => below_ct(t, first.step).unwrap_or(first.step - 2),
            PickKind::Turn if d <= 3 => first.step + [-1, 1, 0][d as usize - 1],
            _ => below_ct(t, next).unwrap_or(next - 2),
        };
        steps[k] = s;
        next = s;
    }
    // 強拍 (1・3 拍目) に来る音はそのコードのコードトーンへ寄せる
    for k in 0..n {
        let t = times[k];
        if t.rem_euclid(8 * S16) == 0
            && !h.is_ct(t, steps[k])
            && let Some(c) = [-1, 1, -2, 2]
                .iter()
                .map(|d| steps[k] + d)
                .find(|&c| h.is_ct(t, c))
        {
            steps[k] = c;
        }
    }
    // 頭の音がテンション (コードトーンでない) なら、直前のアウフタクトの音は倚音として解決しないので、
    // そのコードと半音でぶつかる音を避ける (2 度上か、近いコードトーンへ)
    if let Some(k) = n.checked_sub(1)
        && !h.is_ct(head, first.step)
        && h.rubs(times[k], steps[k])
        && let Some(c) = [2 * first.step - steps[k], steps[k] - 1, steps[k] + 1]
            .into_iter()
            .find(|&c| c != first.step && !h.rubs(times[k], c))
    {
        steps[k] = c;
    }
    // 音域とフレーズの最高音を越えず、頭の音から 6 度より下へ離れない (外れるなら下から順次に切り替える)
    let top = line.iter().map(|x| x.step).max().unwrap_or(first.step);
    if steps
        .iter()
        .any(|&s| s > top.max(first.step + 1) || s < st.lo - 3 || s < first.step - 5)
    {
        for k in 0..n {
            steps[k] = first.step - (n - k).min(3) as i32;
        }
    }
    // 前の音を切り詰める (余裕があれば 16 分の息継ぎを空ける)
    for x in line.iter_mut() {
        if x.start < start && x.end() > start {
            let gap = if start - x.start >= 5 * S16 { S16 } else { 0 };
            x.len = start - gap - x.start;
        }
    }
    line.retain(|x| x.start < start || x.start >= head);
    for k in 0..n {
        line.push(Note {
            start: times[k],
            len: rhythm[k],
            step: steps[k],
            acc: h.alt(times[k], steps[k]),
            role: Role::Pickup,
            fig: first.fig,
        });
    }
    line.sort_by_key(|x| x.start);
}

/// 拡大 (音価を factor 倍)。アウフタクトは除く。`from` を起点に `to` に置く
pub fn augment(line: &[Note], factor: i32, from: i32, to: i32, max_len: i32) -> Vec<Note> {
    line.iter()
        .filter(|n| n.role != Role::Pickup && n.start >= from)
        .map(|n| Note {
            start: to + (n.start - from) * factor,
            len: n.len * factor,
            // 拡大で 1・3 拍目に来た弱拍の音は、refit でコードトーンに直す対象にする
            role: if (n.start - from) * factor % (8 * S16) == 0 && !n.anchor() {
                Role::Chord
            } else {
                n.role
            },
            ..*n
        })
        .filter(|n| n.start - to < max_len)
        .collect()
}

/// 予告用の断片: 原型の最初の `frag` ([`S16`] の単位) を、`bars` 小節の中で 2 小節ごとに置き、コードに合わせる
pub fn tease(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    base: &[Note],
    frag: i32,
    at: i32,
    bars: i32,
) -> Vec<Note> {
    let mut out = vec![];
    for b in (0..bars).step_by(2) {
        let mut v: Vec<Note> = base
            .iter()
            .filter(|n| n.start >= 0 && n.start < frag)
            .map(|n| Note {
                start: n.start + at + b * BAR,
                len: n.len.min(frag - n.start),
                ..*n
            })
            .collect();
        if let Some(l) = v.last_mut() {
            l.len = l.len.max(4 * S16); // 断片の最後は少し伸ばす
            l.role = Role::Chord;
        }
        refit(rng, st, h, &mut v, None);
        snap_penta(st, h, &mut v);
        out.extend(v);
    }
    out
}

/// ビルドのメロディのロール (docs/melody.md 6.9): 直前のセクションの主旋律の最後の 2 小節から断片を取り、
/// ビルドの最後の 8 小節で繰り返しの単位を 1 小節 (2 小節分) → 2 拍 (2 小節) → 1 拍 (1 小節) → 半拍 (1 小節と 1 拍) →
/// 16 分 (1 小節) → 32 分 (空ける最後の 1 拍の直前の 2 拍) とスネアロールのように詰める (4 小節のビルドは各段が半分、32 分は 1 拍)。
/// 16 小節のビルドの前半 (ロール無しの溜め) は 2 小節の断片をそのまま繰り返す。最後の 1 拍はドロップの弱起と
/// フィルのために空ける。音はビルドのコードに合わせ、すべて近いコードトーン (±3 段) へ寄せる (無ければ休む。
/// 速い反復の中の経過音は和声的に浮くので残さない)。断片が無ければ空
pub fn build_roll(h: &Harm, src: &[Note], src_end: i32, at: i32, bars: i32) -> Vec<Note> {
    let frag = |from: i32, len: i32| -> Vec<Note> {
        src.iter()
            .filter(|n| n.role != Role::Pickup && (from..from + len).contains(&n.start))
            .map(|n| Note {
                start: n.start - from,
                len: n.len.min(from + len - n.start),
                ..*n
            })
            .collect()
    };
    let last2 = src_end - 2 * BAR;
    let (b1, b2) = (frag(last2, BAR), frag(last2 + BAR, BAR));
    // 音数の多い方の小節 (同じなら前。最後の小節は終止の長い音のことが多い)。最初の音の頭から切り出す
    let one = if b2.len() > b1.len() { b2 } else { b1 };
    let Some(o) = one.first().map(|n| n.start) else {
        return vec![];
    };
    let mut one = shift(&one, -o, 0);
    // 直前と同じ高さの音は 3 度上へ (詰めたロールが 1 音の連打になると残響が溜まり、ドロップ前のギャップの間を埋める。
    // 共通音保持などの動きの型は同じ高さを続けやすい。下でコードトーンへ寄せ直す)
    for i in 1..one.len() {
        if one[i].step == one[i - 1].step {
            one[i].step += 2;
        }
    }
    let two = frag(last2, 2 * BAR);
    let rb = bars.min(8);
    let end = at + bars * BAR - 4 * S16;
    let head = at + (bars - rb) * BAR;
    let mut stages = vec![(at, head, &two, 2 * BAR, Role::Chord)];
    // ロールの区間 (8 小節) の割り振り: 1 小節 2 小節分 → 2 拍 2 小節 → 1 拍 1 小節 → 半拍 1 小節と 1 拍 → 16 分 1 小節 →
    // 32 分 2 拍 (空ける最後の 1 拍の直前)。4 小節のビルドは半分ずつで、32 分は 1 拍 (2 拍より短いのでそのまま)。
    // 32 分は以前は最後の小節 (3 拍) だったのを、長く感じるという感想で 2 拍までにし、余りは半拍の段に回した。
    // 32 分の段は 16 分の枠に `Role::Roll32` を置き、`to_seq` が 2 打にする
    let roll_end = head + rb * BAR - 4 * S16;
    let r32 = (2 * rb - 4).min(8) * S16;
    let r16 = 2 * rb * S16;
    let r8 = roll_end - r32 - r16 - (head + 5 * rb * BAR / 8);
    let mut s = head;
    for (unit, w) in [
        (BAR, 2 * rb * 2 * S16),
        (8 * S16, 2 * rb * 2 * S16),
        (4 * S16, 2 * rb * S16),
        (2 * S16, r8),
        (S16, r16),
        (S16, r32),
    ] {
        let e = s + w;
        let role = if e >= roll_end {
            Role::Roll32
        } else {
            Role::Chord
        };
        stages.push((s, e.min(end), &one, unit, role));
        s = e;
    }
    let mut out = vec![];
    for (s, e, piece, unit, role) in stages {
        let mut t = s;
        while t < e {
            for n in piece.iter().filter(|n| n.start < unit && t + n.start < e) {
                let start = t + n.start;
                out.push(Note {
                    start,
                    len: n.len.min(unit - n.start).min(e - start),
                    role,
                    ..*n
                });
            }
            t += unit;
        }
    }
    out.retain_mut(|n| {
        let Some(d) = [0, 1, -1, 2, -2, 3, -3]
            .into_iter()
            .find(|&d| h.is_ct(n.start, n.step + d))
        else {
            return false;
        };
        n.step += d;
        n.acc = h.alt(n.start, n.step);
        true
    });
    out
}

/// `line` (`from` から長さ `len`) を `to` へ写し、最後の単位だけ末尾変化させる (2 周目のフレーズ用)
#[allow(clippy::too_many_arguments)]
pub fn vary_tail(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    line: &[Note],
    from: i32,
    to: i32,
    len: i32,
    cad: &[i32],
) -> Vec<Note> {
    let cut = to + len - st.bars * BAR;
    let moved: Vec<Note> = shift(line, to - from, 0)
        .into_iter()
        .filter(|n| n.role != Role::Pickup)
        .collect();
    let mut v: Vec<Note> = moved.iter().filter(|n| n.start < cut).copied().collect();
    let base: Vec<Note> = moved
        .iter()
        .filter(|n| n.start >= cut)
        .map(|n| Note {
            start: n.start - cut,
            ..*n
        })
        .collect();
    let prev = v.last().map(|n| n.step);
    v.extend(tail_change(rng, st, h, &base, cut, prev, Some(cad)));
    soften(h, &mut v);
    recover_leaps(st, h, &mut v);
    break_scales(h, &mut v);
    place_climax(rng, st, h, &mut v, to, len);
    limit_runs(st, h, &mut v);
    snap_penta(st, h, &mut v);
    connect(st, h, &mut v);
    v
}

/// 主題 (16 小節): 8 小節のフレーズと、その最後の単位だけ末尾変化させた 8 小節 (docs 2.6 / 4.6)。モチーフの長さは
/// 選んだ反復の構造の単位の数で決まる ([`ThemeDef`])。`cad` は前半・後半の終止、`qa` は問いと答えの向き
/// ([`ThemeDef::qa`])。返り値は (主題 (`at` からの相対位置), 原型モチーフ, 掛かった息継ぎの置き方と、
/// 息継ぎをずらして足した音の相対位置)
pub fn theme(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    at: i32,
    cad: (&[i32], &[i32]),
    th: &ThemeDef,
) -> (Vec<Note>, Vec<Note>, (Breath, Vec<i32>)) {
    // 線の規則は専用の乱数で掛ける (主の乱数の進み方と、主題のリズム・構造は規則の有無で変わらない)
    let mut own = Rng::new(rng.0, "melody-line");
    // 頂点の位置と階段状の反復 (docs/bar_head_contour.md) も専用の乱数で選ぶ
    let mut cr = Rng::new(rng.0, "melody-climax");
    let mut sr = Rng::new(rng.0, "melody-stair");
    let st = &Style {
        climax: if th.climaxes.is_empty() {
            st.climax
        } else {
            *cr.pick(th.climaxes)
        },
        ..*st
    };
    let stair = (th.stair > 0.0 && sr.chance(th.stair)).then_some(&mut sr);
    let (mut line, mut base, form) = theme_base(rng, st, h, at, cad, th);
    probe(2, (8 / form.len() as i32).max(1), &line);
    shape_line(&mut own, st, h, &mut line, at, form, th.line, stair);
    connect(st, h, &mut line);
    if th.keep_shape > 0.0 && Rng::new(rng.0, "melody-shape").chance(th.keep_shape) {
        keep_shape(st, h, &mut line, at, form);
    }
    if !th.second.is_empty() {
        let mut r = Rng::new(rng.0, "melody-second");
        let kind = *r.weighted(th.second);
        second_half(&mut r, st, h, &mut line, at, kind);
    }
    if th.flourish > 0.0 {
        flourish(
            &mut Rng::new(rng.0, "melody-flourish"),
            h,
            &mut line,
            at,
            th.flourish,
            th.flourish_oct,
        );
    }
    if th.respond > 0.0 {
        breathe(
            &mut Rng::new(rng.0, "melody-respond"),
            h,
            &mut line,
            at,
            th.respond,
            th.respond_long,
        );
    }
    if !th.grids.is_empty() {
        let mut r = Rng::new(rng.0, "melody-grid");
        regrid(&mut r, st, h, &mut line, at, th.grids);
    }
    let (kind, added) = start_breath(rng, st, h, &mut line, at, form, th, th.breath);
    if !th.moves.is_empty() {
        // 予告 (`tease`) に使う原型の 1 小節目も、できた主題の高さにする (頭の音を抜いた主題は後ろから対応させる)
        let head = |n: &&Note| n.role != Role::Pickup && (at..at + BAR).contains(&n.start);
        let old = base.iter_mut().filter(|n| (0..BAR).contains(&n.start));
        for (b, n) in old.rev().zip(line.iter().filter(head).rev()) {
            (b.step, b.acc, b.role, b.fig) = (n.step, n.acc, n.role, n.fig);
        }
    }
    if th.color > 0.0 {
        color_tones(
            &mut Rng::new(rng.0, "melody-color"),
            h,
            &mut line,
            at,
            th.color,
            th.color_sus,
        );
    }
    if th.chroma > 0.0 {
        chroma(
            &mut Rng::new(rng.0, "melody-chroma"),
            h,
            &mut line,
            at,
            th.chroma,
        );
    }
    unjump(h, &mut line, at, &added);
    probe(3, (8 / form.len() as i32).max(1), &line);
    let kind = if added.is_empty() { Breath::Keep } else { kind };
    let added = added.iter().map(|t| t - at).collect();
    (shift(&line, -at, 0), base, (kind, added))
}

/// 主題の頭の小節のリズムを型 `grids` に置き換える確率 (主題ごと)
const REGRID: f64 = 0.7;
/// 型を引き直す回数
const TRIES: usize = 24;

/// 主題の頭の小節と、それと同じリズムの小節のリズムを、型 `grids` から引いた同じ音数のリズム ([`rhythm`]) に置き換える
/// (docs/melody.md 6.25)。音の順と高さは変えない。同じリズムの小節は全部同じ型にするので、曲の中の反復は減らない。
/// アウフタクトに重なる型・アウフタクトの後に休符が来る型・強拍のコードトーンが減る型・仕上げ (`tidy`) の後の高さの並びか
/// 跳躍と受けのつながりが変わる型は引き直し、どれも駄目なら置き換えない
fn regrid(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    line: &mut Vec<Note>,
    at: i32,
    grids: &'static [&'static str],
) {
    // `b` 小節目の (アウフタクト以外の音の番号, 頭からの位置)
    let bar = |b: i32| -> (Vec<usize>, Vec<i32>) {
        let t = at + b * BAR;
        (0..line.len())
            .filter(|&i| line[i].role != Role::Pickup && (t..t + BAR).contains(&line[i].start))
            .map(|i| (i, line[i].start - t))
            .unzip()
    };
    let old = bar(0).1;
    if old.is_empty() || !rng.chance(REGRID) {
        return;
    }
    let same: Vec<(i32, Vec<usize>)> = (0..16)
        .map(|b| (at + b * BAR, bar(b)))
        .filter(|(_, x)| x.1 == old)
        .map(|(t, x)| (t, x.0))
        .collect();
    let off = |v: &[Note]| {
        v.iter()
            .filter(|n| n.role != Role::Pickup && is_strong(st, n.start - at))
            .filter(|n| !h.is_ct(n.start, n.step))
            .count()
    };
    // 音数を元の小節と同じに限った、型 `grids` だけの語法 (変異は元のまま)
    let st1 = Style {
        cells: grids,
        bars: 1,
        notes: (old.len(), old.len()),
        ..*st
    };
    let tidied = |v: &[Note]| {
        let mut v = v.to_vec();
        tidy(h, &mut v);
        // 5 度以上の跳躍とその受けが、1 拍を超える休符で切れるかどうかも変えない
        let near = |a: &Note, b: &Note| b.start - a.end() <= 4 * S16;
        let leaps: Vec<bool> = v
            .windows(3)
            .filter(|w| (semi(h, &w[1]) - semi(h, &w[0])).abs() >= 7)
            .map(|w| near(&w[0], &w[1]) && near(&w[1], &w[2]))
            .collect();
        let steps: Vec<_> = v.iter().map(|n| (n.step, n.acc)).collect();
        (steps, leaps)
    };
    let steps = tidied(line);
    for _ in 0..TRIES {
        let c = rhythm(rng, &st1, 0, 1);
        if c.len() != old.len() || c.iter().map(|n| n.start).eq(old.iter().copied()) {
            continue;
        }
        let mut v = line.clone();
        let fits = same.iter().all(|(t, idx)| {
            // 次の小節へのアウフタクトの頭までに収める
            let end = (line.iter())
                .filter(|n| n.role == Role::Pickup && (*t..t + BAR).contains(&n.start))
                .map(|n| n.start)
                .min()
                .unwrap_or(t + BAR);
            for (&i, n) in idx.iter().zip(&c) {
                v[i].start = t + n.start;
                v[i].len = n.len.min(end - v[i].start);
            }
            let led = idx[0] > 0 && line[idx[0] - 1].role == Role::Pickup;
            idx.iter().all(|&i| v[i].len > 0) && !(led && c[0].start > 0)
        });
        if fits && off(&v) <= off(line) && no_worse(h, line, &v) && tidied(&v) == steps {
            *line = v;
            return;
        }
    }
}

/// 素材 (`at` からの、反復の構造 `form` の線。絶対位置) の仕上げ: 出だしを変え ([`rest_in`]・[`turn_start`]。docs/melody.md
/// 6.23)、その間で小節の動きの型を掛ける ([`moves`])。音の位置を変える処理は全部この前に終わっているので、型の有無で主題の
/// リズムは変わらない。乱数は専用の系列
pub fn start(
    rng: &Rng,
    st: &Style,
    h: &Harm,
    line: &mut Vec<Note>,
    at: i32,
    form: &[Op],
    th: &ThemeDef,
) {
    if th.rest_in > 0.0 {
        rest_in(
            &mut Rng::new(rng.0, "melody-enter"),
            h,
            line,
            at,
            form,
            th.rest_in,
        );
    }
    if !th.moves.is_empty() {
        moves(
            &mut Rng::new(rng.0 ^ th.take, "melody-moves"),
            st,
            h,
            line,
            at,
            th,
        );
    }
    if th.off_root > 0.0 {
        turn_start(&mut Rng::new(rng.0, "melody-start"), h, line, at, th);
    }
}

/// 小節の中の音の動きの型 (docs/melody.md 6.27)。`at` の値は小節の頭の音からの段
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// 順に上る・下りる
    Up,
    Down,
    /// 山・谷
    Hill,
    Dip,
    /// 上へ跳んで順に下りる・下へ跳んで順に上る
    Leap,
    Dive,
    /// 動かない音と、下りる・上る線の往復
    PedalDown,
    PedalUp,
    /// 和音をなぞる (上・下)
    ArpUp,
    ArpDown,
    /// 3 度ずつ折れながら下りる・上る
    FallThirds,
    ClimbThirds,
}

impl Move {
    /// `n` 音のうち `i` 番目
    fn at(self, i: i32, n: i32) -> i32 {
        let hill = i.min(n - 1 - i);
        let top = (n - 1).clamp(3, 4);
        match self {
            Move::Up => i,
            Move::Down => -i,
            Move::Hill => hill,
            Move::Dip => -hill,
            Move::Leap => (i > 0) as i32 * (top + 1 - i),
            Move::Dive => (i > 0) as i32 * -(top + 1 - i),
            Move::PedalDown => (i % 2) * (4 - i / 2),
            Move::PedalUp => (i % 2) * (2 + i / 2),
            Move::ArpUp => [0, 2, 4, 2][(i % 4) as usize],
            Move::ArpDown => [0, -2, -4, -2][(i % 4) as usize],
            Move::FallThirds => -(i / 2) - (i % 2) * 2,
            Move::ClimbThirds => i / 2 + (i % 2) * 2,
        }
    }
    /// `n` 音の小節の段の並び。6 音以上なら半分ずつ同じ型にし、後ろ半分を `d` 段ずらす (反復進行)
    pub fn bar(self, n: usize, d: i32) -> Vec<i32> {
        let half = if n >= 6 { n.div_ceil(2) } else { n };
        (0..n)
            .map(|i| {
                let k = i / half;
                self.at((i % half) as i32, half.min(n - k * half) as i32) + k as i32 * d
            })
            .collect()
    }
}

/// 型を引いて比べる回数
const MOVE_TRIES: usize = 48;
/// 16 小節の大きな流れ ([`ThemeDef::arcs`]) も付けるときの回数 (合う引きが減るので多めに)
const ARC_TRIES: usize = 240;

/// 線 (`at` から) の小節ごとの高さを、曲ごとに選んだ動きの型 ([`Move`]) に沿って選び直す (docs/melody.md 6.27)。リズムと小節の
/// 平均の高さは変えない。主な型 2 つを小節の偶数・奇数に割り当て (同じリズムの小節は同じ型)、5・6 小節目は別の型にする。
/// 4 小節の句の最後の 2 拍 (終止・問いと答え・語尾の飾り) と、アウフタクトの付いた頭は動かさない。
/// 型に沿って置けない小節と、置くと強拍のコードトーンでない音・仕上げが直す音・大きな跳躍が増えるか音域が広がりすぎる小節は、
/// 元のまま残す。それが 4 分の 1 を超える引きと、音階をなぞる音・小節の頭のジグザグが増えるか、仕上げの後に同じ高さの反復が
/// 減るか句の終わりが変わる引きは捨てる。残りのうち、反復 (同じ高さと、高さをずらした同じ形) が最も多い引きを使う。
/// 全部捨てたら元の線のまま。[`ThemeDef::arcs`] があれば、4 小節の句ごとの高さも動かす (docs/melody.md 6.28)
fn moves(rng: &mut Rng, st: &Style, h: &Harm, line: &mut Vec<Note>, at: i32, th: &ThemeDef) {
    let n = line.last().map_or(0, |n| (n.start - at) / BAR + 1);
    // 小節ごとの (アウフタクト以外の音の番号, 頭からの位置)
    let bars: Vec<(Vec<usize>, Vec<i32>)> = (0..n)
        .map(|b| {
            let t = at + b * BAR;
            (0..line.len())
                .filter(|&i| line[i].role != Role::Pickup && (t..t + BAR).contains(&line[i].start))
                .map(|i| (i, line[i].start - t))
                .unzip()
        })
        .collect();
    let third = |b: usize| (4..6).contains(&(b % 8));
    // 同じリズムの最初の小節 (5・6 小節目どうし、それ以外どうし)
    let first = |b: usize| {
        let same = |&a: &usize| third(a) == third(b) && bars[a].1 == bars[b].1;
        (0..b).find(same).unwrap_or(b)
    };
    let mean = |v: &[i32]| v.iter().sum::<i32>() as f64 / v.len() as f64;
    let steps =
        |v: &[Note], b: usize| -> Vec<i32> { bars[b].0.iter().map(|&i| v[i].step).collect() };
    // 4 小節の句の最後の 2 拍
    let tail = |n: &Note| (n.start - at).rem_euclid(4 * BAR) >= 4 * BAR - 8 * S16;
    let main = |v: &[Note]| -> Vec<Note> {
        (v.iter().filter(|n| n.role != Role::Pickup).copied()).collect()
    };
    let off = |v: &[Note]| {
        (main(v).iter())
            .filter(|n| n.start % (8 * S16) == 0 && !h.is_ct(n.start, n.step))
            .count()
    };
    let span = |v: &[Note]| {
        let v = main(v);
        let x = || v.iter().map(|n| n.step);
        x().max().zip(x().min()).map_or(0, |(a, b)| a - b)
    };
    // 1 オクターブを超える跳躍 (弱起の前後を含む)。息継ぎをずらすジャンルは増やさない
    let wide = |v: &[Note]| {
        (v.windows(2))
            .filter(|w| !th.breath.is_empty() && (w[1].step - w[0].step).abs() > 7)
            .count()
    };
    let good = |v: &[Note]| {
        off(v) <= off(line)
            && no_worse(h, line, v)
            && span(v) <= span(line).max(12)
            && wide(v) <= wide(line)
    };
    // 音階をなぞる音 (5 音以上続く順次) は 6 分の 1 まで
    let scales = scale_run_len(line).max(line.len() / 6);
    // 小節の頭の高さが 8 小節のあいだ上下を繰り返す (docs/bar_head_contour.md)
    let zigzag = |v: &[Note]| {
        let x: Vec<i32> = (0..8).filter_map(|b| bar_head(v, at + b * BAR)).collect();
        let d: Vec<i32> = x.windows(2).map(|w| (w[1] - w[0]).signum()).collect();
        d.len() == 7 && d.windows(2).all(|w| w[0] * w[1] < 0)
    };
    let tidied = |v: &[Note]| {
        let mut v = v.to_vec();
        tidy(h, &mut v);
        main(&v)
    };
    let ends = |v: &[Note]| -> Vec<_> {
        (v.iter().filter(|n| tail(n)))
            .map(|n| (n.start, n.step))
            .collect()
    };
    let pat = |v: &[Note], b: i32| -> Vec<(i32, i32)> {
        let t = at + b * BAR;
        (v.iter().filter(|n| (t..t + BAR).contains(&n.start)))
            .map(|n| (n.start - t, n.step))
            .collect()
    };
    // 前の小節と (同じ高さ, 同じ形) で繰り返す小節の数 (句ごとに高さをずらすなら、前の 4 小節までと比べる)
    let back = if th.arcs.is_empty() { usize::MAX } else { 4 };
    let repeats = |v: &[Note]| -> (usize, usize) {
        let p: Vec<_> = (0..n).map(|b| pat(v, b)).filter(|p| p.len() >= 3).collect();
        let rel = |p: &[(i32, i32)]| -> Vec<_> { p.iter().map(|x| (x.0, x.1 - p[0].1)).collect() };
        let count = |f: &dyn Fn(usize, usize) -> bool| {
            (0..p.len())
                .filter(|&i| (i.saturating_sub(back)..i).any(|j| f(i, j)))
                .count()
        };
        (
            count(&|i, j| p[i] == p[j]),
            count(&|i, j| rel(&p[i]) == rel(&p[j])),
        )
    };
    let finished = tidied(line);
    let old = repeats(&finished);
    let mut best: Option<(usize, Vec<Note>)> = None;
    // 元の線で同じ高さだった小節の組のうち、同じ高さのままの後ろの小節の数
    let kept = |v: &[Note]| {
        (1..n)
            .filter(|&i| {
                let (x, y) = (pat(&finished, i), pat(v, i));
                x.len() >= 3
                    && ((i - 4).max(0)..i).any(|j| pat(&finished, j) == x && pat(v, j) == y)
            })
            .count()
    };
    // 4 小節の句ごとの平均の高さが 2 段以上動く (大きな流れが出ている)
    let flows = |v: &[Note]| {
        let q = [0, 1, 2, 3].map(|k| {
            let t = at + 4 * k * BAR;
            let x: Vec<i32> = (v.iter().filter(|n| (t..t + 4 * BAR).contains(&n.start)))
                .map(|n| n.step)
                .collect();
            mean(&x)
        });
        q.iter().any(|a| q.iter().any(|b| a - b >= 2.0))
    };
    let tries = if th.arcs.is_empty() {
        MOVE_TRIES
    } else {
        ARC_TRIES
    };
    // 置けた小節は置けない小節の何倍以上か。大きな流れも付けるジャンルは 1 小節の音が多く置きにくいので緩める
    let most = if th.arcs.is_empty() { 3 } else { 2 };
    for k in 0..tries {
        let mut ms: Vec<Move> = vec![];
        while ms.len() < 3 {
            let m = *rng.weighted(th.moves);
            if !ms.contains(&m) {
                ms.push(m);
            }
        }
        let d = *rng.pick(&[-2, -1, 1, 2]);
        // 3 回に 1 回は大きな流れ無しで試す (どの流れも合わない曲にも型は掛ける)
        let arc = if th.arcs.is_empty() || k % 3 == 2 {
            [0; 4]
        } else {
            *rng.weighted(th.arcs)
        };
        let lift = |b: usize| arc[b / 4 % 4] as f64;
        let mut v = line.clone();
        let (mut done, mut left) = (vec![], 0);
        for (b, (idx, _)) in bars.iter().enumerate() {
            let led = idx.first().is_some_and(|&i| i > 0) && line[idx[0] - 1].role == Role::Pickup;
            let fixed: Vec<bool> = (idx.iter().enumerate())
                .map(|(k, &i)| (k == 0 && led) || tail(&line[i]))
                .collect();
            if idx.len() < 3 || fixed.iter().filter(|x| !**x).count() < 2 {
                continue;
            }
            // 前に置いた同じリズムの小節があれば、その形を元の線の高さの差だけずらして写す (曲の中の反復を保つ)
            let a = first(b);
            let was = mean(&steps(line, b));
            let (want, base) = if done.contains(&a) {
                (
                    steps(&v, a),
                    was + lift(b) - mean(&steps(line, a)) - lift(a),
                )
            } else {
                let want = ms[if third(b) { 2 } else { a % 2 }].bar(idx.len(), d);
                let base = was + lift(b) - mean(&want);
                (want, base)
            };
            let mut w = v.clone();
            if fit_move(st, h, &mut w, idx, &want, base, &fixed) && good(&w) {
                v = w;
                done.push(b);
            } else {
                left += 1;
            }
        }
        if done.is_empty() || done.len() < most * left {
            continue;
        }
        for t in (at..at + n * BAR).step_by((8 * BAR) as usize) {
            let r = |t: i32| v.partition_point(|n| n.start < t);
            // 句の終わりは外して頂点を決める (語尾の飾りは頂点より高くてよい)
            let ix: Vec<usize> = (r(t)..r(t + 8 * BAR)).filter(|&i| !tail(&v[i])).collect();
            let mut part: Vec<Note> = ix.iter().map(|&i| v[i]).collect();
            place_climax(rng, st, h, &mut part, t, 8 * BAR);
            for (&i, n) in ix.iter().zip(part) {
                v[i] = n;
            }
        }
        limit_runs(st, h, &mut v);
        if good(&v) && scale_run_len(&v) <= scales && (!zigzag(&v) || zigzag(line)) {
            let t = tidied(&v);
            let r = repeats(&t);
            // 大きな流れを付けるジャンルは、元の線で繰り返していた小節が繰り返しのままかも見る
            let score = if th.arcs.is_empty() {
                r.0 + r.1
            } else {
                3 * kept(&t) + 2 * r.1 + 10 * flows(&t) as usize
            };
            if r.0 >= old.0
                && ends(&t) == ends(&finished)
                && best.as_ref().is_none_or(|b| score > b.0)
            {
                best = Some((score, v));
            }
        }
    }
    if let Some((_, v)) = best {
        *line = v;
    }
}

/// 小節の音 (`idx`。`fixed` は動かさない) を、段の並び `want` を `base` 段ずらした高さに近づける。1・3 拍目の頭と長い音は
/// コードトーンかテンション、ほかは前後と 2 度で繋がる経過音も使う。段の並びから離れすぎるなら変えずに false
fn fit_move(
    st: &Style,
    h: &Harm,
    v: &mut [Note],
    idx: &[usize],
    want: &[i32],
    base: f64,
    fixed: &[bool],
) -> bool {
    let n = idx.len();
    let pit = |t: i32, x: i32| h.scale.semis(x) + h.alt(t, x);
    let tens = |t: i32, s: i32| tension_ok(h, t, s) && (st.motion.tensions() || t % (4 * S16) != 0);
    let step = |a: (i32, i32), b: (i32, i32)| {
        (a.1 - b.1).abs() == 1 && (1..=2).contains(&(pit(a.0, a.1) - pit(b.0, b.1)).abs())
    };
    let mut best: Option<(f64, Vec<i32>)> = None;
    for sh in -2..=2 {
        let sh = base.round() as i32 + sh;
        // 最後の音の高さごとに、費用が最小の並びを残す
        let mut layer = vec![(0.8 * (sh as f64 - base).abs(), vec![])];
        for (k, &i) in idx.iter().enumerate() {
            let x = v[i];
            let tgt = want[k] + sh;
            let strong = x.start % (8 * S16) == 0 || x.len >= 4 * S16 || is_strong(st, x.start);
            let cands = if fixed[k] {
                x.step..=x.step
            } else {
                (tgt - 2).max(st.lo - 2)..=(tgt + 2).min(st.hi + 2)
            };
            let mut out: Vec<(f64, Vec<i32>)> = vec![];
            for s in cands {
                let stable = fixed[k] || h.is_ct(x.start, s) || tens(x.start, s);
                let passing = !strong && k > 0 && k + 1 < n && free_len(h, x.start, s, x.len);
                if !stable && !passing {
                    continue;
                }
                let mut top: Option<(f64, &Vec<i32>)> = None;
                for (c, p) in &layer {
                    let mut c = c + (s - tgt).abs() as f64;
                    if let Some(&q) = p.last() {
                        let t0 = v[idx[k - 1]].start;
                        // 経過音は前後とも 2 度で繋ぐ
                        let loose = !fixed[k - 1] && !h.is_ct(t0, q) && !tens(t0, q);
                        if (loose || !stable) && !step((t0, q), (x.start, s)) {
                            continue;
                        }
                        let (a, b) = (s - q, want[k] - want[k - 1]);
                        c += 0.6 * (a - b).abs() as f64;
                        if a.signum() != b.signum() {
                            c += 3.0;
                        }
                    }
                    if top.is_none_or(|t| c < t.0) {
                        top = Some((c, p));
                    }
                }
                if let Some((c, p)) = top {
                    out.push((c, p.iter().copied().chain([s]).collect()));
                }
            }
            layer = out;
        }
        for e in layer {
            if best.as_ref().is_none_or(|b| e.0 < b.0) {
                best = Some(e);
            }
        }
    }
    let Some((_, p)) = best.filter(|b| b.0 <= 1.6 * n as f64) else {
        return false;
    };
    for ((&i, s), _) in idx.iter().zip(p).zip(fixed).filter(|x| !x.1) {
        let x = &mut v[i];
        x.step = s;
        x.acc = h.alt(x.start, s);
        x.fig = Figure::Arp;
        x.role = if h.is_ct(x.start, s) {
            Role::Chord
        } else if tension_ok(h, x.start, s) {
            Role::Tension
        } else {
            Role::Passing
        };
    }
    true
}

/// 頭の音を抜いて、休符のあと (1 拍半以内) から入る。原型の反復の単位の頭も同じように抜く (対照 `Contrast` と、弱起が
/// 付いた 9 小節目などは残す)。弱起のある素材は弱起ごと抜くので、弱起が減りすぎないよう確率を半分にする。
/// 残った最初の音がコードトーンでなければ、抜いた音の高さにする。頭の小節が 2 音以下になる型・仕上げが直す音や跳躍が
/// 増える型では抜かない
fn rest_in(rng: &mut Rng, h: &Harm, line: &mut Vec<Note>, at: i32, form: &[Op], p: f64) {
    let u = (8 / form.len() as i32).max(1) * BAR;
    let picked = line.iter().any(|n| n.role == Role::Pickup && n.start < at);
    if !rng.chance(if picked { p / 2.0 } else { p }) {
        return;
    }
    let old = line.clone();
    line.retain(|n| n.start >= at);
    let end = line.last().map_or(at, |n| n.start + 1);
    for (k, t) in (at..end).step_by(u as usize).enumerate() {
        let Some(i) = line.iter().position(|n| n.start == t) else {
            continue;
        };
        let lead_in = i > 0 && line[i - 1].role == Role::Pickup;
        let bar = line[i..].iter().filter(|n| n.start < t + BAR).count();
        if lead_in || form[k % form.len()] == Contrast || bar < 3 || line[i + 1].start > t + 6 * S16
        {
            continue;
        }
        let mut v = line.clone();
        let cut = v.remove(i);
        let n = &mut v[i];
        if !h.is_ct(n.start, n.step) {
            if !h.is_ct(n.start, cut.step) {
                continue;
            }
            (n.step, n.acc, n.role) = (cut.step, h.alt(n.start, cut.step), Role::Chord);
        }
        if no_worse(h, line, &v) {
            *line = v;
        }
    }
    // 素材の頭を抜けなかったら、弱起も反復も元のまま
    if line.first().is_some_and(|n| n.start == at) {
        *line = old;
    }
}

/// 頭の音がコードのルート ([`ThemeDef::off_tonic`] ならキーの主音も) なら、確率 [`ThemeDef::off_root`] で近くの 3 度か 5 度
/// (`off_tonic` ならルートも。ただし主音以外) に置き換える。同じ高さから始まる 4 小節の句の頭も揃える。ほかの音とリズムは
/// 変えない。最高音には届かせず、仕上げが直す音や跳躍が増える・同じ高さが 5 つ続くなら置き換えない ([`no_worse`])
fn turn_start(rng: &mut Rng, h: &Harm, line: &mut Vec<Note>, at: i32, th: &ThemeDef) {
    let main = |n: &Note| n.role != Role::Pickup;
    // 3 度を先に試すか、5 度を先に試すか (割合は推測)
    let order: &[usize] = match (rng.chance(th.off_root), rng.chance(0.55), th.off_tonic) {
        (false, ..) => return,
        (_, true, false) => &[1, 2],
        (_, false, false) => &[2, 1],
        (_, true, true) => &[1, 2, 0],
        (_, false, true) => &[2, 1, 0],
    };
    let tonic = |x: i32| th.off_tonic && x.rem_euclid(7) == 0;
    let head = |v: &[Note], t: i32| {
        v.iter()
            .position(|n| main(n) && (t..t + BAR).contains(&n.start))
    };
    let Some(first) = head(line, at).map(|i| line[i].step) else {
        return;
    };
    let top = line.iter().filter(|n| main(n)).map(|n| n.step).max();
    for t in (0..4).map(|k| at + 4 * k * BAR) {
        let Some(i) = head(line, t) else { continue };
        let n = line[i];
        let tone = h.tone_index(n.start, n.step);
        if n.step != first || !(tone == Some(0) || tonic(n.step)) {
            continue;
        }
        let near = order
            .iter()
            .flat_map(|&k| [-1, 1, -2, 2, -3, 3, -4, 4].map(|d| (k, n.step + d)))
            .filter(|&(k, c)| h.tone_index(n.start, c) == Some(k) && !tonic(c) && Some(c) < top);
        for (_, c) in near {
            let mut v = line.clone();
            (v[i].step, v[i].acc) = (c, h.alt(n.start, c));
            if no_worse(h, line, &v) {
                *line = v;
                break;
            }
        }
    }
}

/// 句の語尾の飾り (J-core の手癖。docs/genres/j-core.md 3 章): 主題 (`at` からの 16 小節。絶対位置) の 4 小節ごとの句末で、
/// 確率 `p` で最後の音 (終止の音) を後ろ半分で 1 オクターブ上へ跳ねさせるか、最後の 1 拍を 16 分の順次の駆け上がり
/// (語尾の近くから 2〜6 段上のコードトーンへ上がる 4 音) にする。跳躍 `oct` (J-core は 6.5 割)・駆け上がり残りで選び (駆け上がりは半音を含みやすい)、できなければもう片方。前半 (8 小節) は頂点
/// (`place_climax`) を超えず、後半は頂点の 2 段上まで (曲の山を後半へ寄せる)。主題の音域は 12 段 (1 オクターブ半強) まで
fn flourish(rng: &mut Rng, h: &Harm, line: &mut Vec<Note>, at: i32, p: f64, oct: f64) {
    let main = |n: &&Note| n.role != Role::Pickup;
    let top = |v: &[Note], a: i32, b: i32| {
        v.iter()
            .filter(main)
            .filter(|n| (a..b).contains(&n.start))
            .map(|n| n.step)
            .max()
    };
    for k in 1..=4 {
        // 判断ごとに必ず 2 回引く (できなかった句末でも系列を揃える)
        let (go, oct) = (rng.chance(p), rng.chance(oct));
        let end = at + 4 * k * BAR;
        let Some(l) = line.iter().rposition(|n| n.start < end && main(&n)) else {
            continue;
        };
        let n = line[l];
        // 終止の音の後ろに次の句のアウフタクトなどが重ならない
        if !go || n.end() > end || line.get(l + 1).is_some_and(|x| x.start < n.end()) {
            continue;
        }
        let half_top = if k <= 2 {
            top(line, at, at + 8 * BAR)
        } else {
            top(line, at, at + 16 * BAR).map(|t| t + 2)
        };
        let lo = line.iter().filter(main).map(|x| x.step).min();
        let fits = |s: i32| half_top.is_some_and(|t| s <= t) && lo.is_some_and(|m| s - m <= 12);
        let leap = || {
            let half = (n.len / 2 / S16 * S16).max(2 * S16);
            let s = n.step + 7;
            (n.len >= 4 * S16 && fits(s)).then(|| {
                let t = n.start + half;
                (
                    half,
                    vec![Note {
                        start: t,
                        len: n.len - half,
                        step: s,
                        acc: h.alt(t, s),
                        role: Role::Chord,
                        ..n
                    }],
                )
            })
        };
        let run = || {
            let t0 = n.end() - 4 * S16;
            let last = t0 + 3 * S16;
            // 半音の少ない 4 音を選ぶ (同じなら 4・3・5・6・2 段上の順)。短 3 度の旋法 (短調・ドリア) は半音を含まないものだけ
            // (短調の旋律は半音進行がもともと多い。mood の上限 0.15 に当たる)。主題の終わり (16 小節目) だけは半音 1 つまで許す
            let minor = h.scale.semis(2) == 3;
            let pitch = |i: i32, s: i32| {
                let t = t0 + i * S16;
                h.scale.semis(s) + h.alt(t, s)
            };
            let semis = |top: i32| {
                (0..3)
                    .filter(|&i| pitch(i + 1, top - 2 + i) - pitch(i, top - 3 + i) == 1)
                    .count()
            };
            let target = [4, 3, 5, 6, 2]
                .iter()
                .map(|d| n.step + d)
                .filter(|&s| {
                    h.is_ct(last, s) && fits(s) && (!minor || semis(s) <= (k == 4) as usize)
                })
                .min_by_key(|&s| semis(s))?;
            (n.len >= 6 * S16).then(|| {
                let v = (0..4)
                    .map(|i| {
                        let (t, s) = (t0 + i * S16, target - 3 + i);
                        Note {
                            start: t,
                            len: S16,
                            step: s,
                            acc: h.alt(t, s),
                            role: if i == 3 { Role::Chord } else { Role::Passing },
                            fig: Figure::Line,
                        }
                    })
                    .collect();
                (n.len - 4 * S16, v)
            })
        };
        let got = if oct {
            leap().or_else(run)
        } else {
            run().or_else(leap)
        };
        if let Some((len, add)) = got {
            line[l].len = len;
            line.splice(l + 1..l + 1, add);
        }
    }
}

/// 主題の後半 8 小節の展開の型 (docs/melody_issues_plan.md M4。[`ThemeDef::second`])
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Second {
    /// 今までどおり (前半の写しの最後の単位だけ末尾変化)
    Tail,
    /// 持ち上げ: 後半の頂点の位置を含む小節を 2〜4 段か 1 オクターブ上へ移し、主題の頂点を後半に置く
    Lift,
    /// 応答: 9〜12 小節目を、1〜4 小節目の反行 (最初の音を軸に上下反転) にする
    Answer,
    /// 応答と持ち上げの両方
    Both,
}

/// 主題 (`at` からの 16 小節。絶対位置) の後半を展開の型 `kind` で作り変える。移した音はコードに合わせ直す (`refit_line`)。
/// 仕上げ (`tidy`) の後に同じ高さが 5 つ続く、`lo - 3` より下がる、主題の音域 (アウフタクトも含む) が 20 半音 (と今の音域。後で頂点の 7 度・9 度が乗ってもセクション内の 2 オクターブに収める) を超える、
/// 1・3 拍目の頭のコードトーンでない音が増える作り変えはしない。
/// - 応答: 9〜12 小節目を 1〜4 小節目の反行にする。句の終わりの音 (12 小節目の最後の音) は今のまま
/// - 持ち上げ: 後半の頂点の位置 (`st.climax`。主題ごとに選んだ候補) を含む小節 (16 小節目の終止は除く) を、2〜4 段か 1 オクターブ上へ、
///   移した音の最高音が前半の最高音より高くなる最小の幅で移す
fn second_half(rng: &mut Rng, st: &Style, h: &Harm, line: &mut Vec<Note>, at: i32, kind: Second) {
    let main = |n: &Note| n.role != Role::Pickup;
    let span = |v: &[Note]| {
        let ss = || v.iter().map(|n| semi(h, n));
        ss().max().zip(ss().min()).map_or(0, |(x, y)| x - y)
    };
    let off = |v: &[Note]| {
        v.iter()
            .filter(|n| n.start % (8 * S16) == 0 && !h.is_ct(n.start, n.step))
            .count()
    };
    // `a..b` の主な音を `v` に置き換えた線 (置けないなら None)
    let put = |line: &[Note], a: i32, b: i32, v: &[Note]| {
        let old: Vec<Note> = line
            .iter()
            .filter(|n| main(n) && (a..b).contains(&n.start))
            .copied()
            .collect();
        let mut out: Vec<Note> = line
            .iter()
            .filter(|n| !(main(n) && (a..b).contains(&n.start)))
            .copied()
            .collect();
        out.extend_from_slice(v);
        out.sort_by_key(|n| n.start);
        let mut t = out.clone();
        tidy(h, &mut t);
        let runs = t
            .windows(5)
            .any(|w| w.iter().all(|n| (n.step, n.acc) == (w[0].step, w[0].acc)));
        let ok = !runs
            && v.iter().all(|n| n.step >= st.lo - 3)
            && span(&out) <= span(line).max(20)
            && off(v) <= off(&old);
        ok.then_some(out)
    };
    if matches!(kind, Second::Answer | Second::Both) {
        let (a, b) = (at + 8 * BAR, at + 12 * BAR);
        let src: Vec<Note> = line
            .iter()
            .filter(|n| main(n) && (at..at + 4 * BAR).contains(&n.start))
            .copied()
            .collect();
        let end = line
            .iter()
            .rfind(|n| main(n) && (a..b).contains(&n.start))
            .copied();
        let mut v = shift(&src, 8 * BAR, 0);
        if let Some(p0) = v.first().map(|n| n.step) {
            for n in &mut v {
                n.step = 2 * p0 - n.step;
            }
            fit_range(st, &mut v);
            refit_line(rng, st, h, &mut v);
            if let (Some(l), Some(e)) = (v.last_mut(), end)
                && l.start == e.start
            {
                *l = e;
            }
            if let Some(out) = put(line, a, b, &v) {
                *line = out;
            }
        }
    }
    if matches!(kind, Second::Lift | Second::Both) {
        let b0 = ((st.climax.0 * 8.0).floor() as i32).clamp(0, 6);
        let b1 = ((st.climax.1 * 8.0).ceil() as i32).clamp(b0 + 1, 7);
        let (a, b) = (at + (8 + b0) * BAR, at + (8 + b1) * BAR);
        let first_top = line
            .iter()
            .filter(|n| main(n) && n.start < at + 8 * BAR)
            .map(|n| n.step)
            .max();
        let src: Vec<Note> = line
            .iter()
            .filter(|n| main(n) && (a..b).contains(&n.start))
            .copied()
            .collect();
        for d in [2, 3, 4, 7] {
            let mut v = shift(&src, 0, d);
            refit_line(rng, st, h, &mut v);
            if v.iter().map(|n| n.step).max() > first_top
                && let Some(out) = put(line, a, b, &v)
            {
                *line = out;
                break;
            }
        }
    }
}

/// 2 回目以降のドロップの変奏の型 (docs/melody_issues_plan.md M5。[`ThemeDef::drop_vary`])
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DropVary {
    /// 変えない
    Keep,
    /// 食い: 6〜8 小節目の頭の音を 16 分前へ食わせる (音の高さはそのまま)
    Push,
    /// 応答: 5〜7 小節目を反行 (最初の音を軸に上下反転) にして、コードに合わせ直す
    Answer,
}

/// 2 回目以降のドロップの主題 (`at` に置いた絶対位置の `line`) の、8 小節ごとの後半 4 小節を、型の重み `kinds` から選んだ形で
/// 変奏した写しを返す。最初の 2 小節 (フックの頭) と 8 小節目の終止の音の高さは変えない。`upto` より後ろの 8 小節は変えない
/// (最後のドロップの登り `climb_last_drop` と重ねない)。`fixed` (息継ぎをずらして足した音の位置) と、その着地の小節の頭は食わせない。型は先に 8 小節 2 つ分を引く (変えない所も引く)。
/// 仕上げ (`tidy`) が直す音が増える・同じ高さが 5 つ続く・主題の音域を出る (曲の山は最後のドロップに残す。セクション内の音域も広げない)・1・3 拍目の頭のコードトーンでない音が増える・5 段以上の跳躍が増える変奏はしない
#[allow(clippy::too_many_arguments)]
pub fn vary_drop(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    line: &[Note],
    at: i32,
    upto: i32,
    kinds: &[(DropVary, f64)],
    fixed: &[i32],
) -> Vec<Note> {
    let main = |n: &Note| n.role != Role::Pickup;
    let top = line.iter().filter(|n| main(n)).map(|n| n.step).max();
    let low = line.iter().filter(|n| main(n)).map(|n| n.step).min();
    let off = |v: &[Note]| {
        v.iter()
            .filter(|n| main(n) && n.start % (8 * S16) == 0 && !h.is_ct(n.start, n.step))
            .count()
    };
    // 足した音か、その着地
    let led =
        |t: i32| (fixed.iter()).any(|&f| f == t || (t % BAR == 0 && (t - BAR..t).contains(&f)));
    let ks = [*rng.weighted(kinds), *rng.weighted(kinds)];
    let mut out = line.to_vec();
    for (half, kind) in (0..).zip(ks) {
        let h0 = at + half * 8 * BAR;
        if h0 + 8 * BAR > upto {
            continue;
        }
        // 候補を順に試し、最初に通るものを使う
        let mut cands: Vec<Vec<Note>> = vec![];
        match kind {
            DropVary::Keep => {}
            DropVary::Push => {
                // 6〜8 小節目の、拍の頭の最初の音を 16 分前へ (前の 16 分でも同じコードか、そのコードの構成音のときだけ)
                let mut v = out.clone();
                for b in 5..8 {
                    let t = h0 + b * BAR;
                    let Some(i) = (1..v.len())
                        .find(|&i| {
                            let n = v[i];
                            main(&n)
                                && n.role != Role::Chroma
                                && (t..t + BAR).contains(&n.start)
                                && n.start % (4 * S16) == 0
                                && v[i - 1].start < n.start - S16
                                && (h.chord_id(n.start - S16) == h.chord_id(n.start)
                                    || h.is_ct(n.start - S16, n.step))
                        })
                        .filter(|&i| !led(v[i].start))
                    else {
                        continue;
                    };
                    v[i].start -= S16;
                    v[i].len += S16;
                    v[i - 1].len = v[i - 1].len.min(v[i].start - v[i - 1].start);
                }
                cands.push(v);
            }
            DropVary::Answer => {
                // 5〜7 小節目を反行に。合わなければ 1〜2 段ずらした反行も試す
                let (a, b) = (h0 + 4 * BAR, h0 + 7 * BAR);
                let idx: Vec<usize> = (0..out.len())
                    .filter(|&i| main(&out[i]) && (a..b).contains(&out[i].start))
                    .collect();
                if let Some(p0) = idx.first().map(|&i| out[i].step) {
                    for d in [0, -1, 1, -2, 2] {
                        let mut w: Vec<Note> = idx
                            .iter()
                            .map(|&i| Note {
                                step: 2 * p0 - out[i].step + d,
                                ..out[i]
                            })
                            .collect();
                        fit_range(st, &mut w);
                        refit_line(rng, st, h, &mut w);
                        let mut v = out.clone();
                        for (&i, n) in idx.iter().zip(w) {
                            v[i] = n;
                        }
                        cands.push(v);
                    }
                }
            }
        }
        let ok = |v: &Vec<Note>| {
            *v != out
                && no_worse(h, &out, v)
                && v.iter().filter(|n| main(n)).map(|n| n.step).max() <= top
                && v.iter().filter(|n| main(n)).map(|n| n.step).min() >= low
                && off(v) <= off(&out)
        };
        if let Some(v) = cands.into_iter().find(ok) {
            out = v;
        }
    }
    out
}

/// 作り変えた線 `v` が元の線 `old` より悪くならない: 仕上げ (`tidy`) が直す音と 5 段以上の跳躍が増えず、仕上げの後に同じ高さが
/// 5 つ続かない
pub fn no_worse(h: &Harm, old: &[Note], v: &[Note]) -> bool {
    let main = |n: &&Note| n.role != Role::Pickup;
    let leaps = |v: &[Note]| {
        let m: Vec<&Note> = v.iter().filter(main).collect();
        m.windows(2)
            .filter(|w| (w[1].step - w[0].step).abs() >= 5)
            .count()
    };
    let mut t = v.to_vec();
    let moved = tidy(h, &mut t);
    let runs = t
        .windows(5)
        .any(|w| w.iter().all(|n| (n.step, n.acc) == (w[0].step, w[0].acc)));
    !runs && moved <= tidy(h, &mut old.to_vec()) && leaps(v) <= leaps(old)
}

/// スケール外の装飾音 `e` が、次の音 `q` (コードトーン) へすぐ続いて半音で解決する (8 分まで)
fn chroma_ok(h: &Harm, e: &Note, q: Option<&Note>) -> bool {
    q.is_some_and(|q| {
        q.start == e.end()
            && e.len <= 2 * S16
            && h.is_ct(q.start, q.step)
            && (semi(h, q) - semi(h, e)).abs() == 1
    })
}

/// 強拍・長い音の色のテンション (docs/melody_issues_plan.md M6-2。ユーザーの決定で「sus はスパイス」と強拍のコードトーンの
/// 規則を、値を入れたジャンルでだけ上書きする): 主題 (`at` からの 16 小節。絶対位置) の、1・3 拍目の頭か 4 分以上のコードトーンを、
/// 確率 `p` で次のどれかにする。音ごとに必ず 2 回引く
/// - 9 度・6 度 (13 度): 隣の段の、構成音と半音でぶつからない音 (`tension_ok`)。解決しない色の音 (add9・6 の響き) として残す
/// - sus4 → 3 度: 長三和音・短三和音の 3 度で 4 分以上の音を割り、前半 (8 分単位) を 1 段上の 4 度 (倚音)、後半を元の 3 度にする。
///   3 度の音は 6 割で sus4 を先に試す (残りは 9 度・6 度を先に)
///   `sus_ok` が false なら使わない ([`ThemeDef::color_sus`])
///
/// 句の終わりの音 (4 小節ごとの最後の音)・主題の最高音は変えず、主題の音域 (最高音は除く) の外にもしない。彩りの和音 (借用など) の上は使わない。
/// 仕上げが直す音や跳躍が増える・同じ高さが 5 つ続くなら置かない
fn color_tones(rng: &mut Rng, h: &Harm, line: &mut Vec<Note>, at: i32, p: f64, sus_ok: bool) {
    let main = |n: &Note| n.role != Role::Pickup;
    let Some(top) = line.iter().filter(|n| main(n)).map(|n| n.step).max() else {
        return;
    };
    let low = line
        .iter()
        .filter(|n| main(n))
        .map(|n| n.step)
        .min()
        .unwrap_or(top);
    let cad: Vec<i32> = (1..=4)
        .filter_map(|k| {
            line.iter()
                .rfind(|n| main(n) && n.start < at + 4 * k * BAR)
                .map(|n| n.start)
        })
        .collect();
    let starts: Vec<i32> = line
        .iter()
        .filter(|n| {
            main(n)
                && (at..at + 16 * BAR).contains(&n.start)
                && n.role == Role::Chord
                && (n.start % (8 * S16) == 0 || n.len >= 4 * S16)
        })
        .map(|n| n.start)
        .collect();
    for t in starts {
        let (go, sus_first) = (rng.chance(p), rng.chance(0.6));
        let Some(i) = line.iter().position(|n| main(n) && n.start == t) else {
            continue;
        };
        let n = line[i];
        if !go || cad.contains(&t) || n.step == top || !h.is_ct(t, n.step) || h.color(t) {
            continue;
        }
        let sus = (sus_ok
            && h.tone_index(t, n.step) == Some(1)
            && h.rel(t, n.step + 1) == 5
            && h.alt(t, n.step + 1) == 0
            && n.step + 1 < top
            && n.len >= 4 * S16)
            .then(|| {
                let a = (n.len / 2 / (2 * S16) * (2 * S16)).max(2 * S16);
                let mut v = line.clone();
                v[i] = Note {
                    len: a,
                    step: n.step + 1,
                    acc: 0,
                    role: Role::Appoggiatura,
                    ..n
                };
                v.insert(
                    i + 1,
                    Note {
                        start: t + a,
                        len: n.len - a,
                        ..n
                    },
                );
                v
            });
        let colors = [n.step + 1, n.step - 1]
            .into_iter()
            .filter(|&c| {
                (low..top).contains(&c) && tension_ok(h, t, c) && matches!(h.rel(t, c), 2 | 9)
            })
            .map(|c| {
                let mut v = line.clone();
                v[i] = Note {
                    step: c,
                    acc: 0,
                    role: Role::Tension,
                    ..n
                };
                v
            });
        let cands: Vec<Vec<Note>> = if sus_first {
            sus.into_iter().chain(colors).collect()
        } else {
            colors.chain(sus).collect()
        };
        if let Some(v) = cands.into_iter().find(|v| no_worse(h, line, v)) {
            *line = v;
        }
    }
}

/// スケール外の装飾音 (docs/melody_issues_plan.md M6-1。ユーザーの決定で「メロディはスケールの音だけ」(docs/melody.md 6.6) を、
/// 値を入れたジャンルでだけ上書きする): 主題 (`at` からの 16 小節。絶対位置) の拍の頭のコードトーンに、確率 `p` で次のどちらかを
/// 置く (1 小節に 1 つまで)。どちらも 16 分で、次の音へ半音で解決する ([`Role::Chroma`])。音ごとに必ず 2 回引く
/// - 拍の頭のすり上げ (ブルーノート): 長三和音の 3 度で始まる、拍の頭の 8 分以上の音の頭の 16 分を短 3 度にする (倚音。短 3 度は
///   必ず長 3 度の前に置き、逆にはしない)
/// - 半音下からのアプローチ: 前の音 (すぐ続く 8 分以上の音) の最後の 16 分を、拍の頭の音の半音下にする (弱拍の経過音)
///
/// 半音下がスケールの音のとき (3 度 → 4 度・7 度 → 主音など) は置かない。仕上げが直す音や跳躍が増える・同じ高さが 5 つ続くなら置かない
fn chroma(rng: &mut Rng, h: &Harm, line: &mut Vec<Note>, at: i32, p: f64) {
    let main = |n: &Note| n.role != Role::Pickup;
    let targets: Vec<i32> = line
        .iter()
        .filter(|n| main(n) && (at..at + 16 * BAR).contains(&n.start) && n.start % (4 * S16) == 0)
        .map(|n| n.start)
        .collect();
    let mut used = None;
    for t in targets {
        let (go, blue_first) = (rng.chance(p), rng.chance(0.5));
        let Some(i) = line.iter().position(|n| main(n) && n.start == t) else {
            continue;
        };
        let n = line[i];
        if !go || used == Some(t / BAR) || !h.is_ct(t, n.step) || h.color(t) {
            continue;
        }
        // 半音下の音 (段は 1 つ下、臨時記号で半音上げる)。スケールの音なら None
        let below = |s: i32| {
            let acc = semi(h, &n) - 1 - h.scale.semis(s - 1);
            (acc != 0).then_some((s - 1, acc))
        };
        let blue =
            (n.len >= 2 * S16 && h.tone_index(t, n.step) == Some(1) && h.rel(t, n.step) == 4)
                .then(|| below(n.step))
                .flatten()
                .map(|(s, acc)| {
                    let mut v = line.clone();
                    v[i] = Note {
                        start: t + S16,
                        len: n.len - S16,
                        ..n
                    };
                    v.insert(
                        i,
                        Note {
                            start: t,
                            len: S16,
                            step: s,
                            acc,
                            role: Role::Chroma,
                            fig: Figure::Line,
                        },
                    );
                    v
                });
        let approach =
            (i > 0 && main(&line[i - 1]) && line[i - 1].end() == t && line[i - 1].len >= 2 * S16)
                .then(|| below(n.step))
                .flatten()
                .filter(|&(s, acc)| {
                    let d = semi(h, &line[i - 1]) - (h.scale.semis(s) + acc);
                    d != 0 && d.abs() <= 3
                })
                .map(|(s, acc)| {
                    let mut v = line.clone();
                    v[i - 1].len -= S16;
                    v.insert(
                        i,
                        Note {
                            start: t - S16,
                            len: S16,
                            step: s,
                            acc,
                            role: Role::Chroma,
                            fig: Figure::Line,
                        },
                    );
                    v
                });
        let cands: Vec<Vec<Note>> = if blue_first {
            blue.into_iter().chain(approach).collect()
        } else {
            approach.into_iter().chain(blue).collect()
        };
        if let Some(v) = cands.into_iter().find(|v| no_worse(h, line, v)) {
            *line = v;
            used = Some(t / BAR);
        }
    }
}

/// 呼吸 (docs/melody_issues_plan.md M3。呼びかけと応え): 主題 (`at` からの 16 小節。絶対位置) の 4 小節の句ごとに、確率 `p` で
/// 2 小節目 (1 小節目の呼びかけへの応え) の 4 拍目から小節の終わりまでを空ける。型は 2 つで、長い音の割合 `long`:
/// - 休符: 4 拍目以降の音を消し、4 拍目にかかる音を 4 拍目で切る
/// - 長い音: 2 拍目〜3 拍目の裏に鳴り始める最後の音 (コードトーン) を小節の終わりまで伸ばす (付点 4 分以上)。置けなければ休符
///
/// 主題の最高音 (頂点) は消さない。乱数は専用の系列で、句ごとに必ず 2 回引く
fn breathe(rng: &mut Rng, h: &Harm, line: &mut Vec<Note>, at: i32, p: f64, long: f64) {
    let main = |n: &Note| n.role != Role::Pickup;
    let top = line.iter().filter(|n| main(n)).map(|n| n.step).max();
    for q in 0..4 {
        let (go, lt) = (rng.chance(p), rng.chance(long));
        let bar = at + (4 * q + 1) * BAR;
        let (r, e) = (bar + 12 * S16, bar + BAR);
        let hold = (0..line.len())
            .rfind(|&i| main(&line[i]) && (bar + 4 * S16..=bar + 10 * S16).contains(&line[i].start))
            .filter(|&i| {
                let n = line[i];
                lt && h.is_ct(n.start, n.step)
                    && (n.start..e)
                        .step_by(S16 as usize)
                        .all(|t| h.is_ct(t, n.step) || !h.rubs(t, n.step))
            });
        let from = hold.map_or(r, |i| line[i].start + 1);
        let gone: Vec<usize> = (0..line.len())
            .filter(|&i| (from..e).contains(&line[i].start) && main(&line[i]))
            .collect();
        // 空ける音: 4 拍目以降に鳴り始める音か、4 拍目にかかって鳴っている音 (休符の型で切る)
        let crossing = line
            .iter()
            .any(|n| main(n) && n.start < r && n.end() > r + S16);
        let busy = gone.iter().any(|&i| line[i].start >= r) || (hold.is_none() && crossing);
        if !go || !busy || gone.iter().any(|&i| Some(line[i].step) == top) {
            continue;
        }
        match hold {
            Some(i) => {
                line[i].len = e - line[i].start;
                line[i].role = Role::Chord;
            }
            None => {
                for n in line.iter_mut().filter(|n| n.start < r && n.end() > r) {
                    n.len = r - n.start;
                }
            }
        }
        let mut k = 0;
        line.retain(|_| {
            k += 1;
            !gone.contains(&(k - 1))
        });
    }
}

/// 2 小節の区切りの息継ぎの置き方 ([`ThemeDef::breath`])。リズムの型は 2 小節の最後を長い音で止めるので
/// ([`Style::tails`])、そのままだと息継ぎがいつも 2 小節の区切りの直前に来る
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breath {
    /// 変えない
    Keep,
    /// 弱起: 次の句を区切りの 1 拍半ほど前から始める (息継ぎは区切りの前の小節の中)
    Pickup,
    /// 着地: 句を伸ばして次の小節の 1 拍目で終え、そのあとで息を継ぐ (4 小節の途中の区切り。無ければ 8 小節の途中)
    Land,
    /// 通す: 着地と同じ区切りを音で埋め、息を継がずに次の句へ続ける
    Through,
}

impl Breath {
    /// 4 つを混ぜる重み (2026-12-31 の決定)。1 つの型に寄せると、曲どうしの息継ぎの位置がまた揃う
    pub const MIX: &'static [(Breath, f64)] = &[
        (Breath::Keep, 0.2),
        (Breath::Pickup, 0.4),
        (Breath::Land, 0.2),
        (Breath::Through, 0.2),
    ];
    /// 控えめ: もとの主題を多めに残すジャンル (ブレイクビーツ・ハードコア) 用 (割合は推測)
    pub const SOFT: &'static [(Breath, f64)] = &[
        (Breath::Keep, 0.6),
        (Breath::Pickup, 0.2),
        (Breath::Land, 0.1),
        (Breath::Through, 0.1),
    ];
}

/// 息継ぎの置き方を `kinds` から専用の乱数で選んで掛け ([`rebreathe`])、頭の音を決める ([`start`])。選んだ置き方と足した音の位置を
/// 返す (後の処理のあとに [`unjump`] を掛ける)。主題と A メロで使う
#[allow(clippy::too_many_arguments)]
pub fn start_breath(
    rng: &Rng,
    st: &Style,
    h: &Harm,
    line: &mut Vec<Note>,
    at: i32,
    form: &[Op],
    th: &ThemeDef,
    kinds: &[(Breath, f64)],
) -> (Breath, Vec<i32>) {
    let (mut kind, mut added) = (Breath::Keep, vec![]);
    if !kinds.is_empty() {
        let mut r = Rng::new(rng.0, "melody-breath");
        kind = *r.weighted(kinds);
        added = rebreathe(&mut r, st, h, line, at, kind, th);
    }
    start(rng, st, h, line, at, form, th);
    // 弱起の役は、頭を抜く処理 (`rest_in`) と動きの型 (`moves`) が動かさない目印にもなるので、最後に外す
    if matches!(kind, Breath::Land | Breath::Through) {
        for n in line.iter_mut().filter(|n| added.contains(&n.start)) {
            n.role = if h.is_ct(n.start, n.step) {
                Role::Chord
            } else {
                Role::Passing
            };
        }
    }
    (kind, added)
}

/// 息継ぎの置き方 `kind` を主題 (`at` からの 16 小節。絶対位置) か A メロ (8 小節) に掛ける。どの区切りにも同じリズムと入り方を使う (入り方は、大きく跳ぶ区切りだけ替える)。
/// 8 小節の終わりの息継ぎは必ず残す。
/// 仕上げが直す音や跳躍が増える ([`no_worse`])・同じ高さが長く続く区切りは元のまま。置けた区切りが半分に届かなければ何もしない。
/// 足した音 (役は [`Role::Pickup`]) の位置を返す
fn rebreathe(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    line: &mut Vec<Note>,
    at: i32,
    kind: Breath,
    th: &ThemeDef,
) -> Vec<i32> {
    // 直前の 1 拍余りに音の頭が無い区切り (息継ぎのある所) だけを変える。それより狭いと、弱起の前に息継ぎが残らない
    let open = |bars: &[i32]| -> Vec<i32> {
        let gap = |b: &&i32| {
            let t = at + **b * BAR;
            !(line.iter()).any(|n| (t - 5 * S16..t).contains(&n.start))
        };
        // 別の楽器が返す句末と、語尾の飾りを付ける句末 (4 小節ごと) は変えない
        let free = |b: &&i32| {
            !th.keep_ends.contains(&(**b as u32 - 1)) && (th.flourish <= 0.0 || **b % 4 != 0)
        };
        // 線の中の区切りだけ (A メロは 8 小節)
        let last = line.last().map_or(0, |n| (n.start - at) / BAR);
        let inside = |b: &&i32| **b <= last;
        (bars.iter().filter(inside).filter(gap).filter(free))
            .copied()
            .collect()
    };
    let bars = match kind {
        Breath::Keep => return vec![],
        Breath::Pickup => open(&[2, 4, 6, 10, 12, 14]),
        // 4 小節の途中。モチーフが 4 小節で途中に息継ぎが無い主題は、8 小節の途中
        Breath::Land if th.dense => open(&[4, 12]),
        Breath::Through if th.dense => open(&[2, 4, 6, 10, 12, 14]),
        Breath::Land | Breath::Through => match open(&[2, 6, 10, 14]) {
            v if v.len() >= 2 => v,
            _ => open(&[4, 12]),
        },
    };
    // 仕上げの後に同じ高さが続く数
    let tidied = |v: &[Note]| {
        let mut v = v.to_vec();
        tidy(h, &mut v);
        v
    };
    let run = |v: &[Note]| {
        (tidied(v).chunk_by(|a, b| (a.step, a.acc) == (b.step, b.acc)))
            .map(<[Note]>::len)
            .max()
    };
    let mut best: (usize, Vec<Note>) = (0, vec![]);
    for _ in 0..TRIES {
        // どの型も、弱起の間に来るキックを踏む (拍の頭と、ハーフタイムのキックの 3 拍目の裏)
        let rhythms: &[&[i32]] = match (kind, st.pickup_unit) {
            (Breath::Pickup, 1) => &[&[2, 2], &[2, 1, 1], &[1, 1, 2], &[2, 2, 2], &[2, 1, 1, 2]],
            (Breath::Pickup, _) => &[&[2, 2], &[2, 4], &[2, 2, 2]],
            (_, 1) => &[
                &[2, 2, 2, 2],
                &[2, 1, 1, 2, 2],
                &[3, 1, 2, 2],
                &[2, 2, 2],
                &[1, 2, 2],
                &[2, 2],
            ],
            _ => &[&[2, 2, 2, 2], &[2, 2, 4], &[2, 2, 2], &[2, 2]],
        };
        let plan = PickupPlan {
            rhythm: rng.pick(rhythms).iter().map(|d| d * S16).collect(),
            kind: *rng.pick(&[
                PickKind::StepUp,
                PickKind::StepUp,
                PickKind::StepDown,
                PickKind::Arp,
                PickKind::Turn,
            ]),
            mid: false,
        };
        let (mut v, mut n) = (line.clone(), 0);
        for &b in &bars {
            let t = at + b * BAR;
            // 最後の拍をキックの刻みに合わせる
            let fill = th.last_beat[(b % 4 == 0) as usize];
            let (mut len, before) = (
                0,
                plan.rhythm.iter().sum::<i32>() - fill.iter().sum::<i32>(),
            );
            let kept = plan.rhythm.iter().copied().take_while(|d| {
                len += d;
                len <= before
            });
            let rhythm: Vec<i32> = kept.chain(fill.iter().copied()).collect();
            let led = |v: &[Note]| {
                v.iter()
                    .any(|n| n.role == Role::Pickup && (t - 4 * S16..t).contains(&n.start))
            };
            if led(&v) {
                continue;
            }
            // 足した音の前後の段の差
            let jumps = |v: &[Note]| -> Vec<i32> {
                (v.windows(2))
                    .filter(|w| w.iter().any(|n| n.role == Role::Pickup))
                    .filter(|w| w[1].start > t - BAR && w[1].start <= t)
                    .map(|w| w[1].step - w[0].step)
                    .collect()
            };
            // 引いた入り方が 1 オクターブを超えて跳ぶ区切りは、ほかの入り方を試す。長 6 度を超えて落ちる入り方は、ほかに無いときだけ
            let kinds = [
                plan.kind,
                PickKind::StepDown,
                PickKind::Turn,
                PickKind::StepUp,
                PickKind::Arp,
            ];
            let fits: Vec<Vec<Note>> = (kinds.into_iter())
                .filter_map(|k| {
                    let mut w = v.clone();
                    let plan = PickupPlan {
                        rhythm: rhythm.clone(),
                        kind: k,
                        ..plan
                    };
                    add_pickup(st, h, &mut w, t, &plan);
                    break_scales(h, &mut w);
                    // 刻む線は前の音が弱起まで続くと、息継ぎが聞こえない
                    let lead = |n: &Note| n.role == Role::Pickup && (t - BAR..t).contains(&n.start);
                    if th.dense
                        && kind == Breath::Pickup
                        && let Some(i) = w.iter().position(lead).filter(|&i| i > 0)
                    {
                        w[i - 1].len = w[i - 1].len.min(2 * S16);
                    }
                    let ok = led(&w)
                        && (kind != Breath::Land || hold_head(&mut w, t))
                        && [&w, &tidied(&w)]
                            .iter()
                            .all(|w| jumps(w).iter().all(|d| d.abs() <= 7))
                        && no_worse(h, &v, &w)
                        && run(&w) <= run(&v);
                    ok.then_some(w)
                })
                .collect();
            let near = fits.iter().position(|w| jumps(w).iter().all(|&d| d >= -5));
            if let Some(w) = fits.into_iter().nth(near.unwrap_or(0)) {
                (v, n) = (w, n + 1);
            }
        }
        if n > best.0 {
            best = (n, v);
        }
        if n == bars.len() {
            break;
        }
    }
    if best.0 == 0 || best.0 * 2 < bars.len() {
        return vec![];
    }
    let old: Vec<i32> = line.iter().map(|n| n.start).collect();
    *line = best.1;
    (line.iter())
        .filter(|n| n.role == Role::Pickup && n.start > at && !old.contains(&n.start))
        .map(|n| n.start)
        .collect()
}

/// 息継ぎをずらして足した音 (位置 `added`) の前後が、後の処理 (動きの型・テンション) で 1 オクターブを超えて離れた区切りは、
/// 足した音を外し、前の音を次の句の頭まで伸ばす
pub fn unjump(h: &Harm, line: &mut Vec<Note>, at: i32, added: &[i32]) {
    for t in (at + 2 * BAR..at + 16 * BAR).step_by(2 * BAR as usize) {
        let own = |n: &Note| (t - BAR..t).contains(&n.start) && added.contains(&n.start);
        let mut v = line.clone();
        tidy(h, &mut v);
        if !v.windows(2).any(|w| {
            (own(&w[0]) || own(&w[1])) && w[1].start <= t && (w[1].step - w[0].step).abs() > 7
        }) {
            continue;
        }
        line.retain(|n| !own(n));
        if let Some(p) = line.iter_mut().rev().find(|n| n.start < t) {
            p.len = t - p.start;
        }
    }
}

/// 小節の頭 `t` の音で句を終える: 2 拍目の裏までの音を消し、頭の音を 1 拍半まで伸ばす。その小節に次の句の音が残らなければ false
fn hold_head(line: &mut Vec<Note>, t: i32) -> bool {
    let rest = t + 6 * S16;
    line.retain(|n| n.start <= t || n.start >= rest);
    let next = line.iter().find(|n| n.start > t).map(|n| n.start);
    let head = line.iter_mut().find(|n| n.start == t);
    match (head, next) {
        (Some(n), Some(next)) if next < t + BAR => {
            n.len = (next - t - 2 * S16).min(6 * S16);
            true
        }
        _ => false,
    }
}

/// `t` のコードがスケールの音を 1 つも含まない (遠い転調の準備。主旋律は休む。[`tidy`])
pub fn foreign(h: &Harm, t: i32) -> bool {
    h.color(t) && (0..7).all(|s| !h.is_ct(t, s))
}

/// 息継ぎをずらして足した音 (位置 `added`) を外し、前の音を元のように次の句の頭まで伸ばす (主題を拡大するブレイク用)
pub fn unbreathe(line: &[Note], added: &[i32]) -> Vec<Note> {
    let mut v: Vec<Note> = vec![];
    let mut cut = false;
    for n in line {
        if added.contains(&n.start) {
            cut = true;
            continue;
        }
        if let Some(p) = v.last_mut().filter(|_| cut) {
            p.len = n.start - p.start;
        }
        cut = false;
        v.push(*n);
    }
    v
}

/// 線の規則 (docs/melody.md 6.20) を主題 (`at` からの 16 小節。絶対位置) に掛ける
#[allow(clippy::too_many_arguments)]
fn shape_line(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    line: &mut [Note],
    at: i32,
    form: &[Op],
    l: Line,
    stair: Option<&mut Rng>,
) {
    let units = form.len() as i32;
    let u = 8 * BAR / units;
    let st = &Style {
        bars: (8 / units).max(1),
        ..*st
    };
    let arc = (l.arc > 0.0 && rng.chance(l.arc)).then(|| *rng.weighted(ARCS));
    // 階段状の反復 (docs/bar_head_contour.md) は 2 小節のモチーフ (4 単位) だけ。掛けるときは大きな向きの平行移動の代わりにする
    // 階段で 1 つでも単位を移したときは、大きな向きの平行移動を掛けない (移せなかった主題はこれまでどおり)
    let stair = stair
        .filter(|_| units == 4)
        .is_some_and(|sr| stair_line(sr, st, h, line, at, form, u));
    if let Some(a) = arc {
        let x = |k: i32| (k as f64 + 0.5) / units as f64;
        // 各半分 (8 小節) の、最初と最後 (終止) 以外の原型の反復を、向きに沿った高さへ平行移動する
        for half in 0..2 {
            for k in 1..units - 1 {
                let op = form[k as usize];
                let off = (6.0 * (a.height(x(k)) - a.height(x(0)))).round() as i32;
                if stair || off == 0 || !matches!(op, Same | Hook | Fake) {
                    continue;
                }
                let t0 = at + half * 8 * BAR + k * u;
                let idx: Vec<usize> = (0..line.len())
                    .filter(|&i| {
                        (t0..t0 + u).contains(&line[i].start) && line[i].role != Role::Pickup
                    })
                    .collect();
                let v0: Vec<Note> = idx.iter().map(|&i| line[i]).collect();
                // 目標の ±2 (同じ向き) のうち、仕上げ (`tidy`) で直る音が最も少ない移調。2 音以上直るなら
                // (コードに合わず、移した形が崩れて跳躍が増える) 移さない
                let moved = |k: i32| {
                    let mut v = shift(&v0, 0, k);
                    tidy(h, &mut v);
                    let n = v
                        .iter()
                        .zip(&v0)
                        .filter(|(a, b)| a.step != b.step + k)
                        .count();
                    (n, v)
                };
                let Some((n, v)) = (off - 2..=off + 2)
                    .filter(|&k| k * off > 0)
                    .map(|k| (k, moved(k)))
                    .min_by_key(|(k, (n, _))| 4 * *n as i32 + (k - off).abs())
                    .map(|(_, x)| x)
                else {
                    continue;
                };
                let lo_hi = v.iter().all(|n| n.step >= st.lo - 3 && n.step <= st.hi + 3);
                if n > 1 || v.len() != v0.len() || !lo_hi {
                    continue;
                }
                for (&i, n) in idx.iter().zip(v) {
                    line[i] = n;
                }
            }
        }
        // 主題の最後は順次の下降で着地する
        end_dir(h, line, at + 16 * BAR, false, true);
    }
    if l.gap_fill > 0.0 && rng.chance(l.gap_fill) {
        fill_gaps(st, h, line);
    }
    if l != Line::NONE {
        for half in 0..2 {
            let r = |t: i32| line.partition_point(|n| n.start < t);
            let t = at + half * 8 * BAR;
            let (a, b) = (r(t), r(t + 8 * BAR));
            place_climax(rng, st, h, &mut line[a..b], t, 8 * BAR);
        }
        limit_runs(st, h, line);
        snap_penta(st, h, line);
    }
}

/// 階段状の反復 (docs/bar_head_contour.md): 2 小節のモチーフ (`u` = 2 小節) の主題で、原型の 1 小節目の頭から 2 小節目の頭へ
/// 動く (向き `a`) とき、次の単位の頭が前の小節の頭から逆向きへ戻る (頭の並びが「上・下・上・下」の往復になる) 単位を、
/// 戻らない高さ (前の小節の頭と同じか、`a` の向きへ先) まで平行移動する。各半分 (8 小節) の 2・3 番目の単位
/// (最後の単位は終止なので動かさない) のうち、原型の 1 小節目を保つもの (`Same`・`Hook`・`Fake`・`Seq`・`Tail`) が対象。
/// 移した単位は `Seq` と同じく強拍をコードトーンへ直す。直した後に頭が戻る・主題の音域がスタイルの音域より広がる・音階の上り下りが
/// 増えるなら移さない。1 つでも移したら true
fn stair_line(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    line: &mut [Note],
    at: i32,
    form: &[Op],
    u: i32,
) -> bool {
    let Some(a) = bar_head(line, at + BAR)
        .zip(bar_head(line, at))
        .map(|(b, a)| (b - a).signum())
        .filter(|&a| a != 0)
    else {
        return false;
    };
    let mut moved = false;
    for half in 0..2 {
        for k in 1..form.len() as i32 - 1 {
            if !matches!(form[k as usize], Same | Hook | Fake | Seq | Tail) {
                continue;
            }
            let t0 = at + half * 8 * BAR + k * u;
            let (Some(prev), Some(cur)) = (bar_head(line, t0 - BAR), bar_head(line, t0)) else {
                continue;
            };
            // 戻らないのに要る最小の移動 (a の向き)。移した後の音域は下で確かめる
            let need = (prev - cur) * a;
            if need <= 0 {
                continue;
            }
            let idx: Vec<usize> = (0..line.len())
                .filter(|&i| (t0..t0 + u).contains(&line[i].start) && line[i].role != Role::Pickup)
                .collect();
            let v0: Vec<Note> = idx.iter().map(|&i| line[i]).collect();
            let last = line[..idx.first().copied().unwrap_or(0)]
                .last()
                .map(|n| n.step);
            // シーケンス (`Seq`) と同じく、移してから強拍をコードトーンへ直す。直した後も頭が戻らず、主題の音域を
            // スタイルの音域 (`lo`〜`hi`) より広げない (広い主題は後の頂点の上げで 2 オクターブを超える) 最小の移動
            let others = || {
                line.iter()
                    .enumerate()
                    .filter(|(i, n)| !idx.contains(i) && n.role != Role::Pickup)
                    .map(|(_, n)| n.step)
            };
            let (lo, hi) = (others().min(), others().max());
            let best = (need..=need + 2).find_map(|m| {
                let mut v = shift(&v0, 0, m * a);
                refit(rng, st, h, &mut v, last);
                let (vlo, vhi) = (
                    v.iter().map(|x| x.step).min(),
                    v.iter().map(|x| x.step).max(),
                );
                let span = vhi.max(hi).zip(vlo.min(lo)).map_or(0, |(x, y)| x - y);
                // 繋ぎ目で音階の上り下りを増やさない
                let mut after = line.to_vec();
                for (&i, x) in idx.iter().zip(&v) {
                    after[i] = *x;
                }
                let ok = bar_head(&v, t0).is_some_and(|c| (c - prev) * a >= 0)
                    && span <= st.hi - st.lo
                    && scale_run_len(&after) <= scale_run_len(line)
                    && v.iter().all(|x| x.step >= st.lo - 3 && x.step <= st.hi + 3);
                ok.then_some(v)
            });
            if let Some(v) = best {
                for (&i, x) in idx.iter().zip(v) {
                    line[i] = x;
                }
                moved = true;
            }
        }
    }
    moved
}

/// 反復の形を保つ (docs/melody_issues_plan.md M1): 主題 (`at` からの 16 小節。絶対位置) の反復の単位 (`Same`・`Hook`・`Seq`・`Up` と、
/// 後半 8 小節の頭の単位) のうち、原型 (単位 0) と音の頭の位置が同じ単位を、仕上げ後の原型の音程の並びのまま写し直す。
/// 仕上げ (`connect`・`place_climax` など) が単位ごとに前後の文脈で弱拍を選び直し、同じ形の反復が崩れるため。
/// ずらす量は今の単位の高さ (線の規則・階段で移した高さ) から ±3 段まで試す。写した音のうち、コードとぶつかる骨格音は隣のコードトーンへ、
/// 仕上げ (`tidy`) が動かす弱拍の音はその直しのとおりに直し、直した音が最も少ない (単位の音の 4 分の 1 まで) ずらし方を使う。
/// 各半分の最後の単位は終止の音を残す。頂点 (半分の最高音) を持つ単位は単位ごと移して頂点のままにし、ほかの単位は頂点を超えない。
/// 繋ぎ目の跳躍を広げず、音階の上り下りを増やさない。乱数は使わない
fn keep_shape(st: &Style, h: &Harm, line: &mut [Note], at: i32, form: &[Op]) {
    let units = form.len() as i32;
    let u = 8 * BAR / units;
    let unit = |line: &[Note], t0: i32| -> Vec<usize> {
        (0..line.len())
            .filter(|&i| (t0..t0 + u).contains(&line[i].start) && line[i].role != Role::Pickup)
            .collect()
    };
    let tmpl: Vec<Note> = unit(line, at).iter().map(|&i| line[i]).collect();
    if tmpl.len() < 2 {
        return;
    }
    let tensions = st.motion.tensions();
    // 同音の連続の最長と、半音の進行の数 (暗い曲の半音の上限。`mood_levels_keep_limits`)
    let same_run = |v: &[Note]| {
        v.windows(2)
            .fold((1, 1), |(m, r), w| {
                let r = if w[0].step == w[1].step { r + 1 } else { 1 };
                (m.max(r), r)
            })
            .0
    };
    let semitones = |v: &[Note]| {
        v.windows(2)
            .filter(|w| (semi(h, &w[1]) - semi(h, &w[0])).abs() == 1)
            .count()
    };
    for half in 0..2 {
        let (h0, h1) = (at + half * 8 * BAR, at + (half + 1) * 8 * BAR);
        for k in 0..units {
            if !((half == 1 && k == 0) || matches!(form[k as usize], Same | Hook | Seq | Up(_))) {
                continue;
            }
            let t0 = h0 + k * u;
            let idx = unit(line, t0);
            if idx.len() != tmpl.len()
                || idx
                    .iter()
                    .zip(&tmpl)
                    .any(|(&i, n)| line[i].start - t0 != n.start - at)
            {
                continue;
            }
            let diffs: Vec<i32> = idx
                .iter()
                .zip(&tmpl)
                .map(|(&i, n)| line[i].step - n.step)
                .collect();
            if diffs.iter().all(|&d| d == diffs[0]) {
                continue;
            }
            // 今の単位の高さ (ずれの最頻値)
            let d0 = *diffs
                .iter()
                .max_by_key(|&&d| {
                    (
                        diffs.iter().filter(|&&x| x == d).count(),
                        -(d - diffs[0]).abs(),
                    )
                })
                .unwrap();
            let cur_top = idx.iter().map(|&i| line[i].step).max().unwrap();
            let rest_top = (0..line.len())
                .filter(|i| !idx.contains(i))
                .filter(|&i| (h0..h1).contains(&line[i].start) && line[i].role != Role::Pickup)
                .map(|i| line[i].step)
                .max()
                .unwrap_or(i32::MAX);
            // 頂点を持つ単位は、単位ごと移して頂点のまま (1 音だけ上げた頂点を、単位の持ち上げにする)
            let climax = cur_top > rest_top;
            let keep_last = k == units - 1;
            let (a, b) = (idx[0], *idx.last().unwrap());
            let (w0, w1) = (a.saturating_sub(1), (b + 2).min(line.len()));
            // ずらす量 `d` で写した窓と、コードに合わず直した骨格音の数
            let try_d = |d: i32| -> Option<(usize, Vec<Note>)> {
                let mut w: Vec<Note> = line[w0..w1].to_vec();
                let mut fixed = 0;
                for (m, (&i, n)) in idx.iter().zip(&tmpl).enumerate() {
                    if keep_last && m == idx.len() - 1 {
                        continue;
                    }
                    let x = &mut w[i - w0];
                    let t = x.start;
                    let mut s = n.step + d;
                    x.fig = n.fig;
                    x.role = n.role;
                    if matches!(n.role, Role::Chord | Role::Tension | Role::Peak) {
                        // 拍の頭はハモリを重ねる骨格音なので、テンションを使わない型ではコードトーンだけ
                        let tens = tension_ok(h, t, s) && (tensions || t % (4 * S16) != 0);
                        x.role = if h.is_ct(t, s) {
                            Role::Chord
                        } else if tens {
                            Role::Tension
                        } else {
                            // ぶつかる骨格音だけ、隣のコードトーンへ直す
                            fixed += 1;
                            s += [1, -1, 2, -2].into_iter().find(|&e| h.is_ct(t, s + e))?;
                            Role::Chord
                        };
                    }
                    x.step = s;
                    x.acc = h.alt(t, s);
                }
                // 仕上げ (`tidy`) が動かす音 (別のコードの上で説明の付かない弱拍の音) は、その直しも直した数に入れて使う
                let mut tw = w.clone();
                tidy(h, &mut tw);
                if tw.len() != w.len() || tw.iter().zip(&w).any(|(x, y)| x.len != y.len) {
                    return None;
                }
                fixed += tw.iter().zip(&w).filter(|(x, y)| x.step != y.step).count();
                let v: Vec<Note> = idx.iter().map(|&i| tw[i - w0]).collect();
                let top = v.iter().map(|x| x.step).max().unwrap();
                let ok_range = v.iter().all(|x| x.step >= st.lo - 3 && x.step <= st.hi + 3);
                // 繋ぎ目 (前の音 → 単位の頭、単位の最後 → 次の音) の跳躍は、今より広げるなら最大跳躍まで
                let old = &line[w0..w1];
                let join = |i: usize, j: usize| {
                    j < tw.len()
                        && (tw[i].step - tw[j].step).abs()
                            > (old[i].step - old[j].step).abs().max(st.max_leap)
                };
                // 同音の連続は前後 4 音まで含めて見る
                let (c0, c1) = (a.saturating_sub(4), (b + 5).min(line.len()));
                let mut ctx = line[c0..c1].to_vec();
                ctx[w0 - c0..w1 - c0].copy_from_slice(&tw);
                let ok = ok_range
                    && if climax {
                        top > rest_top
                    } else {
                        top <= cur_top.max(rest_top - 1)
                    }
                    && !(a > 0 && join(0, 1))
                    && !join(b - w0, b + 1 - w0)
                    && scale_run_len(&tw) <= scale_run_len(old)
                    && same_run(&ctx) <= same_run(&line[c0..c1]).max(st.max_run)
                    && semitones(&tw) <= semitones(old);
                ok.then_some((fixed, tw))
            };
            // 直す音が最も少ない (同じなら今の高さに近い) ずらし方。直すのは単位の音の 4 分の 1 まで (1 音は許す)
            let best = [0, 1, -1, 2, -2, 3, -3]
                .into_iter()
                .filter_map(|o| try_d(d0 + o))
                .min_by_key(|x| x.0);
            if let Some((_, w)) = best.filter(|x| x.0 <= (idx.len() / 4).max(1)) {
                line[w0..w1].copy_from_slice(&w);
            }
        }
    }
}

/// 同じ向きの順次 (1 段) が 4 音程以上続く所の音程の数 (音階の上り下り。docs/melody.md 1 章)
fn scale_run_len(line: &[Note]) -> usize {
    let (mut all, mut run) = (0, (0, 0));
    for w in line.windows(2) {
        let d = w[1].step - w[0].step;
        run = if d.abs() == 1 && d == run.1 {
            (run.0 + 1, d)
        } else if d.abs() == 1 {
            (1, d)
        } else {
            (0, 0)
        };
        if run.0 == 4 {
            all += 4;
        } else if run.0 > 4 {
            all += 1;
        }
    }
    all
}

/// 時刻 `t` の小節頭の音の高さ (段): `t` で鳴っている音 (アウフタクトを除く)、無ければ `t` から 1 小節の中で最初に鳴る音
fn bar_head(line: &[Note], t: i32) -> Option<i32> {
    let ns = || line.iter().filter(|n| n.role != Role::Pickup);
    ns().filter(|n| n.start <= t && n.end() > t)
        .max_by_key(|n| n.start)
        .or_else(|| {
            ns().filter(|n| n.start > t && n.start < t + BAR)
                .min_by_key(|n| n.start)
        })
        .map(|n| n.step)
}

/// [`theme`] の、線の規則を掛ける前。返り値は (主題 (絶対位置), 原型モチーフ, 反復の構造)
fn theme_base(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    at: i32,
    cad: (&[i32], &[i32]),
    th: &ThemeDef,
) -> (Vec<Note>, Vec<Note>, &'static [Op]) {
    let form = pick_form(rng, st);
    let st = &Style {
        bars: (8 / form.len() as i32).max(1),
        ..*st
    };
    let (mut line, base) = phrase(rng, st, h, at, 8, form, None, cad.0, None);
    let second = vary_tail(rng, st, h, &line, at, at + 8 * BAR, 8 * BAR, cad.1);
    line.extend(second);
    if th.qa > 0.0 {
        for k in 1..=4 {
            if rng.chance(th.qa) {
                end_dir(h, &mut line, at + 4 * k * BAR, k % 2 == 1, false);
            }
        }
    }
    if let Some(pl) = plan_pickup(rng, st, true, !th.breath.is_empty()) {
        pickups(st, h, &mut line, at, 16, &pl);
    }
    (line, base, form)
}

/// フレーズ末 (`end` の前の最後の音) へ、上行 (`up`) か下行で入るように、その前の音を終わりの音の 1〜4 段下 (上) の
/// コードトーンへ動かす (問いは上行で開き、答えは下行で閉じる)。すでにその向きなら動かさない。
/// `step` (線の規則。docs/melody.md 6.20) は、その前の音が 1・3 拍目でなければ終わりの音の隣 (経過音) から入る
fn end_dir(h: &Harm, line: &mut [Note], end: i32, up: bool, step: bool) {
    let Some(l) = line
        .iter()
        .rposition(|n| n.start < end && n.role != Role::Pickup)
    else {
        return;
    };
    if l == 0 || line[l - 1].role == Role::Pickup {
        return;
    }
    let (last, p) = (line[l].step, line[l - 1]);
    let d = if up { -1 } else { 1 };
    let weak = step && p.start % (8 * S16) != 0;
    if (last - p.step) * d < 0 && (!weak || (last - p.step).abs() == 1) {
        return;
    }
    if weak {
        line[l - 1].step = last + d;
        line[l - 1].acc = h.alt(p.start, last + d);
        line[l - 1].role = Role::Passing;
        return;
    }
    if let Some(c) = (1..=4)
        .map(|k| last + d * k)
        .filter(|&c| h.is_ct(p.start, c))
        .min_by_key(|&c| (c - p.step).abs())
    {
        line[l - 1].step = c;
        line[l - 1].acc = h.alt(p.start, c);
        line[l - 1].role = Role::Chord;
    }
}

/// B メロ (A メロ / ヴァースとサビの間) のシンプルなメロディ。音数を絞り、2 分・付点 4 分・全音符を中心に拍頭へ乗せ、
/// コードトーンだけで狭い音域を少しずつ上がって、サビの最初の音 `target` (段数) の手前のコードトーンで止まる。
/// `sparse` (ビルドアップ型のジャンル) はスネアロール・ライザーと共存するよう、全音符のロングトーンだけにする。
/// 最後の小節は 3 拍で切って、サビのアウフタクトとフィルの場所を空ける
pub fn pre_chorus(
    rng: &mut Rng,
    st: &Style,
    h: &Harm,
    at: i32,
    bars: i32,
    target: i32,
    sparse: bool,
) -> Vec<Note> {
    let cells: &[&str] = if sparse {
        &["x---------------"]
    } else {
        &[
            "x-------x-------",
            "x-----------x---",
            "x-----x-x-------",
            "x---x---x-------",
            "x---------------",
        ]
    };
    // 2 小節ごとに同じリズムを繰り返す (問いと答えの形が聞き取れるように)
    let mut v = vec![];
    let mut pair: Vec<&str> = vec![];
    for b in 0..bars {
        let cell = if b == bars - 1 {
            "x-----------...."
        } else if b % 4 >= 2 && pair.len() == 2 {
            pair[(b % 2) as usize]
        } else {
            let c = *rng.pick(cells);
            if b % 4 < 2 {
                if b % 4 == 0 {
                    pair.clear();
                }
                pair.push(c);
            }
            c
        };
        v.extend(parse_cell(cell, at + b * BAR, 0));
    }
    // コードの変わり目をまたぐ音は変わり目で分ける (音高を決めた後、同じ高さならまた繋ぐ)
    let mut k = 0;
    while k < v.len() {
        let n = v[k];
        if let Some(c) = (n.start + 1..n.end()).find(|&t| h.chord_id(t) != h.chord_id(n.start)) {
            v[k].len = c - n.start;
            v.insert(
                k + 1,
                Note {
                    start: c,
                    len: n.end() - c,
                    ..n
                },
            );
        }
        k += 1;
    }
    // 音域: サビの最初の音の 4〜6 段下から、その 1 段以上下まで
    let top = (target - 1).min(st.hi);
    let start = (target - rng.range(4, 6)).max(st.lo - 1).min(top - 2);
    let n = v.len();
    let mut prev = start;
    for i in 0..n {
        let t = v[i].start;
        let x = if n > 1 {
            i as f64 / (n - 1) as f64
        } else {
            1.0
        };
        let want = start as f64 + (top - start) as f64 * x;
        // 上がる向きを保つ (前の音より 1 段を超えて下がらない)。サビの最初の音には届かない。
        // 同じ高さは控えめに、3 回は続けない。最後の音は次のセクションのアウフタクトと同音連続になりやすいので
        // 前の音と同じ高さにしない
        let run2 = (i >= 2 && v[i - 1].step == v[i - 2].step) || (i > 0 && i == n - 1);
        let score = |c: i32| {
            (c as f64 - want).abs()
                + 0.3 * (c - prev).abs() as f64
                + if c < prev - 1 { 3.0 } else { 0.0 }
                + if c > top { 2.0 } else { 0.0 }
                + if c == prev {
                    if run2 { 5.0 } else { 1.0 }
                } else {
                    0.0
                }
        };
        let c = (start - 2..=top + 2)
            .filter(|&c| h.is_ct(t, c))
            .min_by(|&a, &b| score(a).total_cmp(&score(b)))
            .unwrap_or(prev);
        v[i].step = c;
        v[i].acc = h.alt(t, c);
        v[i].role = Role::Chord;
        prev = c;
    }
    // 分けた音が同じ高さで続いていれば繋ぎ直す
    let mut out: Vec<Note> = vec![];
    for n in v {
        match out.last_mut() {
            Some(l)
                if l.end() == n.start
                    && l.step == n.step
                    && l.acc == n.acc
                    && n.start % (4 * S16) != 0 =>
            {
                l.len += n.len
            }
            _ => out.push(n),
        }
    }
    out
}

/// 仕上げ: メロディの音を「その時点のコードの構成音 + それらを繋ぐ経過音」に整理する (docs/melody.md 6.4)。
/// 説明のつく非和声音だけを残し、それ以外 (浮いた音) は近くのコードトーンへ動かす。残すのは
/// - 経過音: 弱拍 (1・3 拍目以外) で 4 分以下 (コードトーンと半音でぶつかる音は 8 分に切り詰める)、前後と同じ向きの 2 度で繋がり、先がコードトーン (2 つ続く経過音も可)
/// - 刺繍音: 経過音と同じ長さの条件で、前のコードトーンから 2 度離れて戻る
/// - 倚音: 生成時に意図して置いたもの (`Role::Appoggiatura`) が 2 度でコードトーンへ解決するとき
/// - 掛留: 前のコードトーンを同じ高さで保ち、2 度下のコードトーンへ解決するとき
///
/// また、1 拍以上伸ばしている音が途中で変わったコードと半音でぶつかるなら、変わり目で分けて後ろを近くの
/// コードトーンへ動かす (掛留の解決の形になる)。動かした音の数を返す
pub fn tidy(h: &Harm, line: &mut Vec<Note>) -> usize {
    line.sort_by_key(|n| n.start);
    for n in line.iter_mut().filter(|n| n.role != Role::Chroma) {
        n.acc = h.alt(n.start, n.step);
    }
    let mut moved = 0;
    let joined = |a: &Note, b: &Note| b.start - a.end() <= 2 * S16;
    for _ in 0..6 {
        let mut changed = 0;
        let n = line.len();
        for i in 0..n {
            // スケール外の装飾音は、次の音 (コードトーン) へ半音で繋がる限り残す。繋がらなければスケールの音に戻して直す
            if line[i].role == Role::Chroma {
                if chroma_ok(h, &line[i], line.get(i + 1)) {
                    continue;
                }
                line[i].acc = h.alt(line[i].start, line[i].step);
                line[i].role = Role::Passing;
            }
            let e = line[i];
            // 動きの型が意図して置いたテンション ([`Role::Tension`]) は、そのときのコードとぶつからなければ残す
            if h.is_ct(e.start, e.step)
                || (matches!(e.role, Role::Tension | Role::Peak) && tension_ok(h, e.start, e.step))
            {
                continue;
            }
            let ct = |x: &Note| h.is_ct(x.start, x.step);
            let p = (i > 0 && joined(&line[i - 1], &e)).then(|| line[i - 1]);
            let q = (i + 1 < n && joined(&e, &line[i + 1])).then(|| line[i + 1]);
            // 弱拍で短い (8 分以下。コードトーンと半音でぶつからない音は 4 分まで)
            let weak = e.start % (8 * S16) != 0 && e.len <= 4 * S16;
            // 経過音・刺繍音はコードに縛らない (docs/melody.md 6.21): 弱拍の 8 分以下の音は、前後と 2 度で繋がっていれば
            // 前後がコードトーンかどうかを問わずに残す
            let free = weak && free_len(h, e.start, e.step, e.len);
            let ok = match (p, q) {
                (Some(p), Some(q)) => {
                    let (d1, d2) = (e.step - p.step, q.step - e.step);
                    // 2 度 (段で 1、半音で 1〜2。和声的短音階の増 2 度は跳躍とみなす)
                    let pit = |x: &Note| h.scale.semis(x.step) + x.acc;
                    let semis_ok = |a: &Note, b: &Note| (1..=2).contains(&(pit(a) - pit(b)).abs());
                    let steps =
                        d1.abs() == 1 && d2.abs() == 1 && semis_ok(&p, &e) && semis_ok(&e, &q);
                    let after = line.get(i + 2).filter(|r| joined(&q, r));
                    let passing = weak
                        && steps
                        && d1 == d2
                        && (free
                            || ct(&q)
                            || after.is_some_and(|r| r.step - q.step == d2 && ct(r)));
                    let neighbor = weak && steps && d1 == -d2 && (free || ct(&p));
                    let app = e.role == Role::Appoggiatura && d2.abs() == 1 && ct(&q);
                    let sus = d1 == 0 && ct(&p) && d2 == -1 && ct(&q);
                    passing || neighbor || app || sus
                }
                (None, Some(q)) => {
                    e.role == Role::Appoggiatura && (q.step - e.step).abs() == 1 && ct(&q)
                }
                _ => false,
            };
            if ok {
                // 経過音・刺繍音でも、コードトーンと半音でぶつかるなら 8 分までに短くする (伴奏と濁り続けない)
                if e.len > 2 * S16 && e.role != Role::Appoggiatura && h.rubs(e.start, e.step) {
                    line[i].len = 2 * S16;
                    changed += 1;
                }
                continue;
            }
            // 近いコードトーンのうち、次の音へ近く、前の音から跳びすぎないもの
            // 直前が 4 段以上の跳躍なら、反対向きに動く音を選ぶ (跳躍後の反行を崩さない)
            let leap = p.and_then(|p| {
                (i >= 2 && joined(&line[i - 2], &p))
                    .then(|| p.step - line[i - 2].step)
                    .filter(|l| l.abs() >= 4)
                    .map(|l| (p.step, l))
            });
            let run = p.is_some_and(|p| i >= 2 && line[i - 2].step == p.step);
            let cost = |c: i32| {
                (c - e.step).abs() * 2
                    + q.map_or(0, |q| (q.step - c).abs())
                    + p.map_or(0, |p| (p.step - c).abs())
                    + leap.map_or(0, |(ps, l)| if (c - ps) * l.signum() >= 0 { 6 } else { 0 })
                    + if p.is_some_and(|p| p.step == c) {
                        if run { 5 } else { 3 }
                    } else {
                        0
                    }
            };
            // 弱拍の短い音で、前後がコードトーンなら経過音 (3 度の間を埋める) か刺繍音 (同じ音の間) に直す。
            // 全部をコードトーンにすると 3 度ばかりになり、2 度の動きが消えるため
            let pit = |x: &Note| h.scale.semis(x.step) + x.acc;
            let fill = match (p, q) {
                (Some(p), Some(q)) if weak && ct(&p) && ct(&q) => {
                    let cands: Vec<i32> = match q.step - p.step {
                        2 | -2 => vec![(p.step + q.step) / 2],
                        0 => vec![p.step + 1, p.step - 1],
                        _ => vec![],
                    };
                    cands.into_iter().find(|&c| {
                        let x = Note {
                            step: c,
                            acc: h.alt(e.start, c),
                            ..e
                        };
                        (1..=2).contains(&(pit(&x) - pit(&p)).abs())
                            && (1..=2).contains(&(pit(&q) - pit(&x)).abs())
                            && !h.rubs(e.start, c)
                    })
                }
                _ => None,
            };
            if let Some(c) = fill.or_else(|| {
                (e.step - 3..=e.step + 3)
                    .filter(|&c| h.is_ct(e.start, c))
                    .min_by_key(|&c| cost(c))
            }) {
                line[i].step = c;
                line[i].acc = h.alt(e.start, c);
                if line[i].role != Role::Pickup {
                    line[i].role = if h.is_ct(e.start, c) {
                        Role::Chord
                    } else {
                        Role::Passing
                    };
                }
                changed += 1;
            }
        }
        // 5 度以上の跳躍の次の音が同じ向き (か同音) なら、反対向きのコードトーンへ (跳躍後の反行)
        let pit = |x: &Note| h.scale.semis(x.step) + x.acc;
        for i in 1..n.saturating_sub(1) {
            let (p, e, q) = (line[i - 1], line[i], line[i + 1]);
            let a = pit(&e) - pit(&p);
            if a.abs() < 7 || !joined(&p, &e) || !joined(&e, &q) {
                continue;
            }
            let b = q.step - e.step;
            if b != 0 && b.signum() != a.signum() {
                continue;
            }
            let dir = -a.signum();
            // 2 度で受けられるなら 2 度 (コードトーンでなくても、次の音へ 2 度で進む弱拍の短い音なら経過音・刺繍音として残る)
            let step = e.step + dir;
            let passing = q.start % (8 * S16) != 0
                && free_len(h, q.start, step, q.len)
                && line
                    .get(i + 2)
                    .is_some_and(|r| joined(&q, r) && (r.step - step).abs() == 1);
            if let Some(c) = (1..=3)
                .map(|k| e.step + dir * k)
                .find(|&c| h.is_ct(q.start, c) || (c == step && passing))
            {
                line[i + 1].step = c;
                line[i + 1].acc = h.alt(q.start, c);
                changed += 1;
            }
        }
        moved += changed;
        if changed == 0 {
            break;
        }
    }
    // 直した結果、同じ高さが 4 つ続いたら 4 つ目を近くの別のコードトーンへ。次の音がコードトーンでなければ、
    // その音へ 2 度で繋がる高さを先に選ぶ (経過音・刺繍音を宙に浮かせない)
    for i in 3..line.len() {
        let st = line[i].step;
        let next = line.get(i + 1).copied();
        let keeps =
            |c: i32| next.is_none_or(|q| h.is_ct(q.start, q.step) || (q.step - c).abs() == 1);
        let cs = [1, -1, 2, -2].map(|d| st + d);
        if line[i - 3..i].iter().all(|x| x.step == st)
            && let Some(c) = cs
                .into_iter()
                .find(|&c| h.is_ct(line[i].start, c) && keeps(c))
                .or_else(|| cs.into_iter().find(|&c| h.is_ct(line[i].start, c)))
        {
            line[i].step = c;
            line[i].acc = h.alt(line[i].start, c);
            moved += 1;
        }
    }
    // 伸ばしている間に変わったコードとの半音の衝突
    let mut i = 0;
    while i < line.len() {
        let e = line[i];
        if e.len >= 4 * S16
            && let Some(c) = (e.start + 1..e.end()).find(|&t| h.chord_id(t) != h.chord_id(e.start))
            && !h.is_ct(c, e.step)
            && h.rubs(c, e.step)
            && let Some(s) = [-1, 1, -2, 2]
                .map(|d| e.step + d)
                .into_iter()
                .find(|&s| h.is_ct(c, s))
        {
            line[i].len = c - e.start;
            line.insert(
                i + 1,
                Note {
                    start: c,
                    len: e.end() - c,
                    step: s,
                    acc: h.alt(c, s),
                    role: Role::Chord,
                    ..e
                },
            );
            moved += 1;
        }
        i += 1;
    }
    // メロディはスケールの音だけ (docs/melody.md 6.6)。スケールの音を 1 つも含まないコード (遠い転調の準備:
    // Eb マイナーの C メジャーなど) の上では休ませ、前から伸ばしている音はそのコードの頭で切る。転調への
    // アウフタクトは新しいキーで書き直す (emit_melody) ので残す
    let foreign = |t: i32| foreign(h, t);
    line.retain(|n| n.role == Role::Pickup || !foreign(n.start));
    for n in line.iter_mut() {
        if let Some(t) = (n.start + S16..n.end()).find(|&t| foreign(t)) {
            n.len = t - n.start;
        }
    }
    // スケール外の構成音を持つコード (dim / sus 以外) の上では、強拍や長い音がスケール外の構成音と半音でぶつかり
    // うる (C メジャーの bVI = Ab の上の G・A など)。近くのコードトーンへ、無ければぶつからないスケールの音へ動かし、
    // それも無ければ休ませる
    let mut i = 0;
    while i < line.len() {
        let e = line[i];
        if !h.color(e.start)
            || e.role == Role::Chroma
            || (e.start % (8 * S16) != 0 && e.len < 4 * S16)
            || h.is_ct(e.start, e.step)
            || !h.rubs(e.start, e.step)
        {
            i += 1;
            continue;
        }
        let near = [-1, 1, -2, 2].map(|d| e.step + d);
        let to = (near.iter().find(|&&s| h.is_ct(e.start, s)))
            .or_else(|| near.iter().find(|&&s| !h.rubs(e.start, s)));
        moved += 1;
        match to {
            Some(&s) => {
                line[i].step = s;
                line[i].acc = h.alt(e.start, s);
                if e.role != Role::Pickup && h.is_ct(e.start, s) {
                    line[i].role = Role::Chord;
                }
                i += 1;
            }
            None => {
                line.remove(i);
            }
        }
    }
    moved
}

/// 別の場所 (コードが違うかもしれない) に置いた音をコードに合わせ直す
pub fn refit_line(rng: &mut Rng, st: &Style, h: &Harm, v: &mut [Note]) {
    refit(rng, st, h, v, None);
    soften(h, v);
    recover_leaps(st, h, v);
    limit_runs(st, h, v);
    snap_penta(st, h, v);
    connect(st, h, v);
}

/// 選んだ形式でフレーズ 1 つ分 (st.forms から 1 つ選ぶ)
pub fn pick_form(rng: &mut Rng, st: &Style) -> &'static [Op] {
    st.forms[rng.below(st.forms.len())]
}

// ---------------------------------------------------------------------------
// 譜面 (clip) への変換
// ---------------------------------------------------------------------------

/// 区間 [start, start+len) を 1 個の clip にする。アウフタクト役の音は次の区間の pickup に回す。
/// 返り値: (pickup の長さ ([`S16`] の単位), 相対位置の音)
pub fn cut(line: &[Note], start: i32, len: i32) -> (i32, Vec<Note>) {
    let mut v: Vec<Note> = line
        .iter()
        .filter(|n| {
            if n.role == Role::Pickup {
                n.start >= start - 12 * S16 && n.start < start
            } else {
                n.start >= start && n.start < start + len
            }
        })
        .map(|n| Note {
            start: n.start - start,
            len: n.len.min(start + len - n.start),
            ..*n
        })
        .collect();
    v.sort_by_key(|n| n.start);
    let pickup = v.first().map_or(0, |n| (-n.start).max(0));
    (pickup, v)
}

/// 長さ ([`S16`] の単位) を、記法で書ける音価の列に分ける
fn pieces(mut len: i32) -> Vec<i32> {
    // 16 分で割り切れない長さは 8 分 3 連 ([`ThemeDef::last_beat`]) を含む
    let mut v = vec![4 * S16 / 3; (len % S16) as usize];
    len -= v.iter().sum::<i32>();
    for p in [16, 12, 8, 6, 4, 3, 2, 1].map(|p| p * S16) {
        while len >= p {
            v.push(p);
            len -= p;
        }
    }
    v
}

/// clip のノート列にする。小節線 `|` を入れ、小節をまたぐ音や半端な長さの音はタイで繋ぐ
pub fn to_seq(pickup: i32, notes: &[Note], len: i32) -> NoteSeq {
    let mut toks = vec![];
    let mut t = -pickup;
    let emit = |toks: &mut Vec<Token>, from: i32, to: i32, n: Option<&Note>| {
        let mut s = from;
        while s < to {
            let bar_end = (s.div_euclid(BAR) + 1) * BAR;
            let seg_end = to.min(bar_end);
            for p in pieces(seg_end - s) {
                if s % BAR == 0 && !toks.is_empty() {
                    toks.push(Token::Bar);
                }
                let dur = p as f64 / (4 * S16) as f64;
                // ロールの 32 分の段: 16 分の枠ごとに 32 分 2 打。音の長さは半分 (64 分 + 64 分休符) にして、
                // 前の打の尾で次の打の頭が埋もれないようにする
                if let Some(n) = n.filter(|n| n.role == Role::Roll32) {
                    let pitches = vec![Pitch::Degree {
                        deg: n.step.rem_euclid(7) + 1,
                        acc: n.acc,
                        oct: n.step.div_euclid(7),
                    }];
                    for _ in 0..2 * p / S16 {
                        toks.push(Token::Note {
                            pitches: pitches.clone(),
                            dur: 1.0 / 16.0,
                            vel: None,
                            tie: false,
                        });
                        toks.push(Token::Rest { dur: 1.0 / 16.0 });
                    }
                    s += p;
                    continue;
                }
                toks.push(match n {
                    Some(n) => Token::Note {
                        pitches: vec![Pitch::Degree {
                            deg: n.step.rem_euclid(7) + 1,
                            acc: n.acc,
                            oct: n.step.div_euclid(7),
                        }],
                        dur,
                        // 16 分裏の短い音 (経過音など) だけ弱く
                        vel: if n.role == Role::Repeat {
                            Some(REPEAT_VEL[(n.start / S16).rem_euclid(8) as usize])
                        } else if (n.start / S16).rem_euclid(2) == 1
                            && n.len == S16
                            && n.role != Role::Pickup
                        {
                            Some(SHORT_VEL)
                        } else {
                            None
                        },
                        tie: s + p < to,
                    },
                    None => Token::Rest { dur },
                });
                s += p;
            }
        }
    };
    for n in notes {
        if n.start > t {
            emit(&mut toks, t, n.start, None);
        }
        emit(&mut toks, n.start, n.end(), Some(n));
        t = n.end();
    }
    if t < len {
        emit(&mut toks, t, len, None);
    }
    NoteSeq(toks)
}

/// 移調で一致する clip を見つけるための形 (先頭音からの相対音高)
pub type Shape = (i32, Vec<(i32, i32, i32, i32)>);

/// 返り値: (pickup と (位置, 長さ, 先頭音からの段数, 臨時記号) の列, 先頭音の段数)
pub fn shape(pickup: i32, notes: &[Note]) -> (Shape, i32) {
    let s0 = notes.first().map_or(0, |n| n.step);
    let v = notes
        .iter()
        // 連打の 2 打目以降は強弱が音の変わり目と違うので、同じ高さの音の変わり目とは別の形にする
        .map(|n| {
            let rep = 100 * (n.role == Role::Repeat) as i32;
            (n.start, n.len, n.step - s0, n.acc + rep)
        })
        .collect();
    ((pickup, v), s0)
}

// ---------------------------------------------------------------------------
// ユーロビートの系統 (`Family::Euro`) の素材: 共通の `compose_melody` の Euro の分岐が使うリフ・A メロ・B メロの型
// (サビは主題 `ThemeDef::style` でジャンルが持つ)。genre/eurobeat.rs から移した (docs/compose_split_plan.md 5.2)
// ---------------------------------------------------------------------------

/// シンセリフ: 16 分の粒を 8 分休符・16 分休符で区切る (docs/genres.md 4.6)。8 分は区切りの前だけ
pub static EURO_RIFF: Style = Style {
    cells: &[
        "xxxx.xx.xx.xxxx.",
        "xxx.xxx.xxx.xx.x",
        "xx.xxx.xxx.xxxx.",
        "xxxxxx.xxx.xxx.x",
        "x.xxx.xxxxxx.xx.",
        "x-xxx.xxxxx.xxx.",
    ],
    tails: &["xxxx.xx.xxx.x---", "xx.xxx.xxxx.x---"],
    ends: &[],
    notes: (10, 16),
    strong: &[0, 4, 8, 12],
    max_leap: 7,
    lo: -4,
    hi: 9,
    p_app: 0.15,
    p_skip: 0.45,
    // 同音連打 (リフのリズムのフック) を少し
    p_repeat: 0.15,
    max_run: 3,
    mutate: 0.15,
    bars: 1,
    pickup: 0.5,
    pickup_unit: 1,
    pickup_lens: &[(2, 0.5), (4, 0.5)],
    pickup_mid: 0.0,
    contours: &[Contour::Rise, Contour::Arch, Contour::Wave],
    climax: (0.4, 0.6),
    forms: &[&[Same, Seq, Same, Tail, Same, Seq, Same, Contrast]],
    figures: &[
        (Figure::Pedal, 0.3),
        (Figure::Arp, 0.3),
        (Figure::Line, 0.25),
        (Figure::Repeat, 0.15),
    ],
    p_oct: 0.3,
    leap_long: 0.0,
    step: 0.8,
    motions: &[
        (Motion::Chord, 0.4),
        (Motion::Common, 0.3),
        (Motion::Penta, 0.3),
    ],
    motion: Motion::Chord,
};

pub static EURO_A: Style = Style {
    cells: &["x-x-x-x-x-x-x---", "x-x-x-x-x---x-x-", "--x-x-x-x-x-x---"],
    tails: &["x-x-x-x-x-------", "--x-x-x-x-------"],
    ends: &[],
    notes: (4, 7),
    strong: &[0, 4, 8, 12],
    max_leap: 3,
    lo: -4,
    hi: 3,
    p_app: 0.1,
    p_skip: 0.1,
    p_repeat: 0.4,
    max_run: 2,
    mutate: 0.4,
    bars: 2,
    pickup: 0.7,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.3), (4, 0.4), (6, 0.3)],
    pickup_mid: 0.0,
    contours: &[Contour::Wave, Contour::Descend],
    climax: (0.2, 0.9),
    forms: &[&[Same, Seq, Same, Tail]],
    figures: &[(Figure::Repeat, 0.5), (Figure::Line, 0.5)],
    p_oct: 0.0,
    leap_long: 0.0,
    step: 0.8,
    motions: &[
        (Motion::Chord, 0.4),
        (Motion::Guide, 0.3),
        (Motion::Penta, 0.3),
    ],
    motion: Motion::Chord,
};

pub static EURO_B: Style = Style {
    cells: &["x-x-x---x-x-x---", "x-x-x-x-x---x---", "x--x--x-x-x-x---"],
    tails: &["x-x-x-x-x-------", "x--x--x-x-------"],
    ends: &[],
    notes: (3, 7),
    strong: &[0, 4, 8, 12],
    max_leap: 4,
    lo: -3,
    hi: 6,
    p_app: 0.15,
    p_skip: 0.2,
    p_repeat: 0.1,
    max_run: 2,
    mutate: 0.3,
    bars: 2,
    pickup: 0.8,
    pickup_unit: 2,
    pickup_lens: &[(4, 0.4), (6, 0.4), (8, 0.2)],
    pickup_mid: 0.0,
    contours: &[Contour::Rise],
    climax: (0.7, 0.95),
    forms: &[&[Same, Up(1), Up(2), Tail]],
    figures: &[
        (Figure::Line, 0.45),
        (Figure::Arp, 0.3),
        (Figure::Repeat, 0.25),
    ],
    p_oct: 0.1,
    leap_long: 0.0,
    step: 0.8,
    // B メロ (`pre_chorus`) は骨格音の選び方を使わない
    motions: &[(Motion::Chord, 1.0)],
    motion: Motion::Chord,
};
