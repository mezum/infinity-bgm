//! infinity-bgm のプラグインの SDK (docs/plugins.md 2.1)。第三者のプラグインはこのクレートだけに依存し、本体のソースを触らずに書く。
//!
//! いまあるのはエフェクトだけ ([`EffectKind`]・[`Effect`])。書き方は docs/plugins.md の「エフェクトプラグインの書き方」。
//!
//! 守ること (決定性と、将来 WASM へ移すときにそのまま写せる形のため):
//! - 時刻・`HashMap` の列挙順・大域の可変状態を使わない。テンポ・位置は [`Ctx`] で受け取る。
//! - 失敗は `Result<_, String>` で返す (パニックに頼らない)。

/// この SDK の版。0.x の間は minor の違いを破壊的変更とみなす
pub const SDK_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 制御ブロックの長さ (サンプル)。本体は `CTRL` サンプルごと (曲頭からの位置が `CTRL` の倍数) に
/// [`Effect::control`] を呼び、[`Effect::process`] のブロックは制御ブロックの境目をまたがない
pub const CTRL: usize = 32;

/// [`Effect::process`] に渡すブロックの長さの上限。いまの本体は `CTRL` 以下で呼ぶ
/// (オシレータの trait と同じ考え方。docs/plugins.md 3.2.1)
pub const MAX_BLOCK: usize = 256;

/// 制御レートで音源・エフェクトに渡す状態
#[derive(Debug, Clone, Copy)]
pub struct Ctx {
    /// サンプルレート (Hz)
    pub sr: f32,
    /// 1 拍 (4 分音符) のサンプル数
    pub spb: f32,
    /// 曲頭からの拍位置 (4 分音符単位。制御ブロックの先頭の値)
    pub beat: f64,
    /// いまのブロックの先頭のサンプル位置 (曲頭から)。制御ブロックの中の位置は `frame % CTRL`
    pub frame: u64,
}

/// パラメータの型と既定値
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Param {
    /// 数値。オートメーションできるのはこれだけ
    Num(f32),
    /// 整数 (phaser の段数など。小数は読み込みのエラー)
    Int(i64),
    Bool(bool),
    /// 文字列 (トラック名など)
    Text(&'static str),
    /// 選択肢 (既定値, 選択肢の一覧)
    Choice(&'static str, &'static [&'static str]),
}

/// パラメータの記述。譜面の YAML の検証・書き出しの差分の基準・一覧に使う
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamDesc {
    pub name: &'static str,
    pub default: Param,
}

/// パラメータの値
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Num(f32),
    Int(i64),
    Bool(bool),
    /// `Param::Text` と `Param::Choice` の値
    Text(String),
}

impl Param {
    /// 既定値
    pub fn value(&self) -> Value {
        match *self {
            Param::Num(v) => Value::Num(v),
            Param::Int(v) => Value::Int(v),
            Param::Bool(b) => Value::Bool(b),
            Param::Text(s) | Param::Choice(s, _) => Value::Text(s.into()),
        }
    }
}

/// 譜面に書いたパラメータ。本体が [`EffectKind::params`] の全項目を、その並びで、既定値を埋めて渡す
#[derive(Debug, Clone, PartialEq)]
pub struct ParamMap(pub Vec<(&'static str, Value)>);

impl ParamMap {
    /// 全項目が既定値の表
    pub fn defaults(desc: &[ParamDesc]) -> ParamMap {
        ParamMap(desc.iter().map(|d| (d.name, d.default.value())).collect())
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().find(|(n, _)| *n == name).map(|(_, v)| v)
    }

    /// 文字列 (`Text`・`Choice`) のパラメータ (宣言していない名前・文字列でない型ならエラー)
    pub fn text(&self, name: &str) -> Result<&str, String> {
        match self.get(name) {
            Some(Value::Text(s)) => Ok(s),
            _ => Err(format!("文字列のパラメータ '{name}' がありません")),
        }
    }

    /// 整数のパラメータ (宣言していない名前・整数でない型ならエラー)
    pub fn int(&self, name: &str) -> Result<i64, String> {
        match self.get(name) {
            Some(Value::Int(v)) => Ok(*v),
            _ => Err(format!("整数のパラメータ '{name}' がありません")),
        }
    }

    /// 真偽値のパラメータ (宣言していない名前・真偽値でない型ならエラー)
    pub fn flag(&self, name: &str) -> Result<bool, String> {
        match self.get(name) {
            Some(Value::Bool(v)) => Ok(*v),
            _ => Err(format!("真偽値のパラメータ '{name}' がありません")),
        }
    }

    /// 数値のパラメータ (宣言していない名前・数値でない型ならエラー)
    pub fn num(&self, name: &str) -> Result<f32, String> {
        match self.get(name) {
            Some(Value::Num(v)) => Ok(*v),
            _ => Err(format!("数値のパラメータ '{name}' がありません")),
        }
    }
}

/// 他のトラックを参照するか。参照先のトラック名は `Text` のパラメータ `source` に書く
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// 参照しない
    None,
    /// `source` のトラックの信号 (fx 通過後・volume 前) を [`Effect::process`] の `sc` で受け取る (comp のサイドチェイン)。
    /// `source` が空なら `sc` は None (自分の入力で検出する)
    Signal,
    /// `source` のトラックのノートの開始位置を [`EffectKind::create`] の `triggers` で受け取る (duck・notepan)。
    /// `source` が空のとき、`self_if_empty` ならそのチェーンを持つトラック自身 (マスターではエラー)、でなければ `triggers` は空
    Notes { self_if_empty: bool },
}

/// エフェクトの種類 (譜面の `type:` に書く名前ごとに 1 つ)
pub trait EffectKind: Send + Sync {
    /// 譜面の `type:` に書く名前。第三者は `作者/名前`、組み込みは接頭辞なし
    fn name(&self) -> &str;
    /// パラメータの一覧 (この並びで書き出す)
    fn params(&self) -> &[ParamDesc];
    fn source(&self) -> Source {
        Source::None
    }
    /// 実行時のエフェクトを作る。`triggers` は [`Source::Notes`] のときの参照先のノートの開始位置
    /// (サンプル、昇順、重複なし)。それ以外は空
    fn create(&self, p: &ParamMap, sr: f32, triggers: Vec<u64>) -> Result<Box<dyn Effect>, String>;
}

/// 実行時のエフェクト (パラメータと状態)。入力が同じなら、ブロックの区切り方に関係なく同じ出力にする
pub trait Effect: Send {
    /// オートメーション: `params()[index]` (`Param::Num` のもの) を v にする。反映は次の `control` から
    fn set(&mut self, index: usize, v: f32);
    /// 制御ブロックの先頭で呼ぶ (係数・LFO の更新)
    fn control(&mut self, _ctx: &Ctx) {}
    /// l・r をその場で処理する (長さは同じで `MAX_BLOCK` 以下)。`sc` は [`Source::Signal`] の参照先の同じ区間の信号
    fn process(&mut self, l: &mut [f32], r: &mut [f32], sc: Option<[&[f32]; 2]>, ctx: &Ctx);
}

/// 名前で引く登録簿。プラグインのクレートは `pub fn register(r: &mut Registry) -> Result<(), String>` を公開する
#[derive(Default)]
pub struct Registry {
    effects: Vec<&'static dyn EffectKind>,
}

impl Registry {
    pub fn new() -> Registry {
        Registry::default()
    }

    /// 同じ名前の二重登録はエラー (後勝ちにしない)
    pub fn add_effect(&mut self, kind: &'static dyn EffectKind) -> Result<(), String> {
        if self.effect(kind.name()).is_some() {
            return Err(format!("エフェクト '{}' は登録済みです", kind.name()));
        }
        self.effects.push(kind);
        Ok(())
    }

    pub fn effect(&self, name: &str) -> Option<&'static dyn EffectKind> {
        self.effects.iter().copied().find(|k| k.name() == name)
    }

    /// 登録順
    pub fn effects(&self) -> impl Iterator<Item = &'static dyn EffectKind> + '_ {
        self.effects.iter().copied()
    }
}
