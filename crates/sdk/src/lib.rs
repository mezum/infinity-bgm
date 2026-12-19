//! infinity-bgm のプラグインの SDK (docs/plugins.md 2.1)。第三者のプラグインはこのクレートだけに依存し、本体のソースを触らずに書く。
//!
//! エフェクト ([`EffectKind`]・[`Effect`]。書き方は docs/plugins.md の「エフェクトプラグインの書き方」) と、
//! シンセのオシレータ ([`OscKind`]・[`Osc`]。docs/plugins.md 3.2.1)、実行時の音源 ([`Instrument`])。
//!
//! 守ること (決定性と、将来 WASM へ移すときにそのまま写せる形のため):
//! - 時刻・`HashMap` の列挙順・大域の可変状態を使わない。テンポ・位置は [`Ctx`] で受け取る。
//! - 失敗は `Result<_, String>` で返す (パニックに頼らない)。

pub mod dj;
pub mod guest;
pub mod wt;

/// この SDK の版。0.x の間は minor の違いを破壊的変更とみなす
pub const SDK_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 制御ブロックの長さ (サンプル)。本体は `CTRL` サンプルごと (曲頭からの位置が `CTRL` の倍数) に
/// [`Effect::control`] を呼び、[`Effect::process`] のブロックは制御ブロックの境目をまたがない
pub const CTRL: usize = 32;

/// [`Effect::process`] に渡すブロックの長さの上限。本体は [`Effect::run`]・[`Instrument::run`] を `MAX_BLOCK` ずつ呼び、
/// 既定の `run` が制御ブロック・ノートの境目で区切って `process`・`render` を呼ぶ (docs/plugins.md 4.1.28)
pub const MAX_BLOCK: usize = 256;

/// 制御レートで音源・エフェクトに渡す状態
#[derive(Debug, Clone, Copy, Default, PartialEq)]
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

/// 値ストリームのチャンネルの組 (docs/node_graph.md 2.1)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channels {
    /// `left`・`right`
    Stereo,
    /// `value`
    Mono,
}

/// ポートの型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortType {
    Value {
        channels: Channels,
    },
    /// `(at, 出来事)` の並び (ノートの `NoteOn`・`NoteOff`)
    Events,
}

/// 番号の長さ (セマンティック内番号 0〜長さ-1)。固定か、整数のパラメータで決まる (声の数など)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Fixed(u32),
    /// 整数のパラメータの名前。`*` でつないだ積も書ける (`voices*unison`・`voices*4`。因子は整数のパラメータか整数)
    Param(&'static str),
}

/// 入力ポート・出力の宣言 (docs/node_graph.md 7.2)。名前はセマンティック名
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortDesc {
    pub name: &'static str,
    pub ty: PortType,
    pub count: Count,
    /// つないでいないとエラーにする入力 (出力では使わない)
    pub required: bool,
}

impl PortDesc {
    /// 番号 1 つの、つながなくてもよい入力 (`required` は偽)
    pub const fn one(name: &'static str, ty: PortType) -> PortDesc {
        PortDesc {
            name,
            ty,
            count: Count::Fixed(1),
            required: false,
        }
    }

    /// ステレオの値 1 本 (comp の `sidechain` など)
    pub const fn stereo(name: &'static str) -> PortDesc {
        PortDesc::one(
            name,
            PortType::Value {
                channels: Channels::Stereo,
            },
        )
    }

    /// イベント 1 本 (duck・notepan の `triggers` など)
    pub const fn events(name: &'static str) -> PortDesc {
        PortDesc::one(name, PortType::Events)
    }
}

/// エフェクトの種類 (譜面の `type:` に書く名前ごとに 1 つ)
pub trait EffectKind: Send + Sync {
    /// 譜面の `type:` に書く名前。第三者は `作者/名前`、組み込みは接頭辞なし
    fn name(&self) -> &str;
    /// パラメータの一覧 (この並びで書き出す)
    fn params(&self) -> &[ParamDesc];
    /// `audio` と数値のパラメータのほかの入力ポート。単純な形 (この trait) では、ステレオの値 1 本 ([`PortDesc::stereo`]。
    /// [`Effect::process`] の `sc` で受ける。comp の `sidechain`) か、イベント 1 本 ([`PortDesc::events`]。
    /// [`Effect::event`] で受ける。duck・notepan の `triggers`) のどちらか 1 つまで。それより多く要るものは [`NodeKind`] で書く
    fn inputs(&self) -> &[PortDesc] {
        &[]
    }
    /// 実行時のエフェクトを作る
    fn create(&self, p: &ParamMap, sr: f32) -> Result<Box<dyn Effect>, String>;
}

/// [`Effect::run`]・[`Instrument::run`] のブロックの途中の出来事。`(at, 出来事)` の `at` はブロックの頭からのサンプル数
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BlockEvent {
    /// [`Effect::set`]・[`Instrument::set`]
    Set(u32, f32),
    /// [`Effect::control`]・[`Instrument::control`]。本体は制御ブロックの頭ごとに (その前に `Set` を) 送る
    Control(Ctx),
    /// [`Instrument::note_on`] (エフェクトは [`Effect::event`])
    NoteOn {
        id: u32,
        midi: Option<f32>,
        vel: f32,
        legato: bool,
        len: u32,
    },
    /// [`Instrument::note_off`] (エフェクトは [`Effect::event`])
    NoteOff(u32),
}

/// [`Effect::run`] の既定の中身: 出来事の位置で区切り、`set`・`control` を呼んでから区間ごとに `process` を呼ぶ。
/// `process` の Ctx は直前の `Control` のもので、frame だけ区間の頭に進める
pub fn run_effect<E: Effect + ?Sized>(
    e: &mut E,
    l: &mut [f32],
    r: &mut [f32],
    sc: Option<[&[f32]; 2]>,
    ev: &[(u32, BlockEvent)],
) {
    let (mut i, mut k) = (0, 0);
    let (mut c_at, mut ctx) = (0, Ctx::default());
    while i < l.len() {
        let (k2, end) = next_span(l.len(), ev, i, k);
        for &(at, x) in &ev[k..k2] {
            match x {
                BlockEvent::Set(j, v) => e.set(j as usize, v),
                BlockEvent::Control(c) => {
                    e.control(&c);
                    (c_at, ctx) = (at as usize, c);
                }
                _ => e.event(&x),
            }
        }
        let c = Ctx {
            frame: ctx.frame + (i - c_at) as u64,
            ..ctx
        };
        let s = sc.map(|[a, b]| [&a[i..end], &b[i..end]]);
        e.process(&mut l[i..end], &mut r[i..end], s, &c);
        (i, k) = (end, k2);
    }
}

/// [`Instrument::run`] の既定の中身 ([`run_effect`] と同じ区切り方。ノートのイベントでも区切る)
pub fn run_instrument<I: Instrument + ?Sized>(
    x: &mut I,
    l: &mut [f32],
    r: &mut [f32],
    ev: &[(u32, BlockEvent)],
) {
    let (mut i, mut k) = (0, 0);
    while i < l.len() {
        let (k2, end) = next_span(l.len(), ev, i, k);
        for &(_, e) in &ev[k..k2] {
            match e {
                BlockEvent::Set(j, v) => x.set(j as usize, v),
                BlockEvent::Control(c) => x.control(&c),
                BlockEvent::NoteOn {
                    id,
                    midi,
                    vel,
                    legato,
                    len,
                } => x.note_on(id, midi, vel, legato, len),
                BlockEvent::NoteOff(id) => x.note_off(id),
            }
        }
        x.render(&mut l[i..end], &mut r[i..end]);
        (i, k) = (end, k2);
    }
}

/// 位置 i で先に渡す出来事 (`ev[k..k2]`、at が i 以前のもの) と、次の区間の終わり (次の出来事か n)
fn next_span(n: usize, ev: &[(u32, BlockEvent)], i: usize, k: usize) -> (usize, usize) {
    let k2 = k + ev[k..]
        .iter()
        .take_while(|(at, _)| *at as usize <= i)
        .count();
    (k2, ev.get(k2).map_or(n, |(at, _)| (*at as usize).min(n)))
}

/// 実行時のエフェクト (パラメータと状態)。入力が同じなら、ブロックの区切り方に関係なく同じ出力にする
pub trait Effect: Send {
    /// オートメーション: `params()[index]` (`Param::Num` のもの) を v にする。反映は次の `control` から
    fn set(&mut self, index: usize, v: f32);
    /// 制御ブロックの先頭で呼ぶ (係数・LFO の更新)
    fn control(&mut self, _ctx: &Ctx) {}
    /// イベントの入力ポート ([`EffectKind::inputs`] の [`PortDesc::events`]) の出来事。次の `process` はその位置から始まる
    fn event(&mut self, _e: &BlockEvent) {}
    /// 入力に対して出力を遅らせるサンプル数。作った時に決まり、曲の途中で変わらない (エンジンが揃える。docs/node_graph.md 5.5)
    fn latency(&self) -> u32 {
        0
    }
    /// l・r をその場で処理する (長さは同じで `MAX_BLOCK` 以下)。`sc` はステレオの入力ポート ([`EffectKind::inputs`]) の
    /// 同じ区間の信号 (つないでいなければ None)
    fn process(&mut self, l: &mut [f32], r: &mut [f32], sc: Option<[&[f32]; 2]>, ctx: &Ctx);
    /// ブロック (長さ `MAX_BLOCK` 以下) を、途中の出来事 (`at` の順) を挟みながら処理する。本体の描画はこれを呼ぶ。
    /// 普通は書かない (既定の [`run_effect`] が `set`・`control`・`process` に分ける)
    fn run(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
        sc: Option<[&[f32]; 2]>,
        ev: &[(u32, BlockEvent)],
    ) {
        run_effect(self, l, r, sc, ev);
    }
}

/// ユニゾンの本数の上限
pub const MAX_UNISON: usize = 16;

/// オシレータの種類 (シンセの `osc:`・`osc2:`・`sub_wave:` に書く名前ごとに 1 つ)。
/// 本体のシンセがボイスごとに 1 つ作り、ブロックごとに [`Osc::render`] を呼ぶ (docs/plugins.md 3.2.1)
pub trait OscKind: Send + Sync {
    /// 譜面に書く名前。第三者は `作者/名前`、組み込みは接頭辞なし
    fn name(&self) -> &str;
    /// 種類のパラメータ (シンセの数値のプロパティの名前と既定値)。値は [`OscIn::params`] でこの並びで受け取る
    fn params(&self) -> &[ParamDesc] {
        &[]
    }
    /// 1 ボイスぶんの実行時のオシレータを作る (遅延線などの確保はここで)
    fn create(&self, sr: f32) -> Box<dyn Osc>;
}

/// 1 ボイス・1 ブロックぶんのオシレータの入力。スライスの長さはどれもブロックの長さ n (`MAX_BLOCK` 以下)。
/// 変調 (音程・デューティ比・FM の深さ) はサンプルごとの値で渡す。本体は制御ブロック (`CTRL`) ごとに値を変える
pub struct OscIn<'a> {
    /// ユニゾンの本数 (1〜`MAX_UNISON`)。ユニゾンを使わない種類は 1 本目だけ見ればよい
    pub unison: usize,
    /// サンプル s のユニゾン i 本目の位相の増分 (周期 / サンプル) は `inc[s * unison + i]` (長さ n × unison)
    pub inc: &'a [f32],
    /// 基音の位相の増分 (ユニゾンのデチューンを含まない)
    pub base: &'a [f32],
    /// デューティ比 (0.05〜0.95)
    pub duty: &'a [f32],
    /// 真なら duty の変化を 1 本目の周期の頭で反映する (段階的なデューティ。途中で幅が跳ぶとクリックになるため)
    pub stepped: bool,
    /// FM の変調指数 (ラジアン)
    pub fm: &'a [f32],
    /// ユニゾンごとの左右の音量 (長さ unison)
    pub gain: &'a [[f32; 2]],
    /// [`OscKind::params`] の値 (この呼び出しの間は一定)
    pub params: &'a [f32],
}

/// 実行時のオシレータ (1 ボイスぶんの状態)。入力が同じなら、ブロックの区切り方に関係なく同じ出力にする
pub trait Osc: Send {
    /// 鳴っていないボイスに音を割り当てたとき。phase はユニゾンごとの初期位相 (長さ unison)、
    /// seed はボイスの乱数の種 (ノイズ系の初期値)
    fn start(&mut self, phase: &[f32], seed: u32);
    /// 発音ごと (`start` の後と、鳴っているボイスの奪い直し。レガートでは呼ばない)。seed は発音ごとの乱数の種
    fn trigger(&mut self, _seed: u32) {}
    /// l・r に足す (長さ n)
    fn render(&mut self, l: &mut [f32], r: &mut [f32], m: &OscIn);
}

/// 実行時の音源 (トラックに 1 つ。パラメータと状態)。本体はトラックごとに 1 つ持ち、制御ブロックの頭で `control`、
/// ノートのイベントの位置で `note_on`・`note_off` を呼び、その間を `render` で描く。
/// 入力が同じなら、ブロックの区切り方に関係なく同じ出力にする
pub trait Instrument: Send {
    /// midi が None なら音高なしの打撃。len はノートの長さ (サンプル)
    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool, len: u32);
    fn note_off(&mut self, _id: u32) {}
    /// ノートに対して音を遅らせるサンプル数 (クラップの前打ち・オーバーサンプリングの往復など)。作った時に決まり、
    /// 曲の途中で変わらない (エンジンがほかの音と揃える。docs/node_graph.md 4.2)
    fn latency(&self) -> u32 {
        0
    }
    /// オートメーション: パラメータ index (番号の付け方は音源の種類が決める) を v にする。反映は次の `control` から
    fn set(&mut self, index: usize, v: f32);
    /// 制御ブロックの先頭で呼ぶ
    fn control(&mut self, _ctx: &Ctx) {}
    /// l・r に書く (長さは同じで `MAX_BLOCK` 以下。制御ブロックの境目とノートのイベントをまたがない)
    fn render(&mut self, l: &mut [f32], r: &mut [f32]);
    /// ブロックを、途中の出来事を挟みながら描く ([`Effect::run`] と同じ。既定は [`run_instrument`])
    fn run(&mut self, l: &mut [f32], r: &mut [f32], ev: &[(u32, BlockEvent)]) {
        run_instrument(self, l, r, ev);
    }
}

/// 音源の種類 (譜面の `inst: {type: <名前>}` ごとに 1 つ)。パラメータは平らな [`ParamDesc`] の並びで、
/// オートメーションの番号 ([`Instrument::set`] の index) は `params()` の中の位置
pub trait InstrumentKind: Send + Sync {
    /// 譜面の `type:` に書く名前。第三者は `作者/名前`、組み込みは接頭辞なし
    fn name(&self) -> &str;
    /// パラメータの一覧 (この並びで書き出す)
    fn params(&self) -> &[ParamDesc];
    /// 実行時の音源を作る (トラックに 1 つ)。seed はトラックごとの乱数の種
    fn create(&self, p: &ParamMap, sr: f32, seed: u32) -> Result<Box<dyn Instrument>, String>;
}

/// 番号の長さの上限。設計の上の上限ではなく、桁違いの値 (打ち間違い・パラメータの取り違え) が本体の配線の確定 (メモリの予算の検査)
/// より前に大きく確保するのを防ぐだけ。値 1 チャンネルの置き場は `MAX_BLOCK` × 4 = 1 KiB なので、WASM の 1 インスタンスの
/// メモリの上限 (64 MiB) に入るのがこの数まで。チャンネルの合計の上限は無い (docs/node_graph.md 10 章 D12。2026-12-19 に撤廃)
pub const MAX_COUNT: u32 = 1 << 16;

/// 複数の入出力ポートを持つノードの種類 (docs/node_graph.md 7.2。譜面の `type:` に書く名前ごとに 1 つ)。
/// `audio` を受けて `audio` を出すだけのものは [`EffectKind`]、`notes` を受けて `audio` を出すだけのものは
/// [`InstrumentKind`] で書く (本体がノードに包む)
pub trait NodeKind: Send + Sync {
    /// 譜面の `type:` に書く名前。第三者は `作者/名前`
    fn name(&self) -> &str;
    /// パラメータの一覧 (この並びで書き出す)。数値のパラメータは宣言しなくても入力ポートになり、制御ブロックの頭の値を `set` で受ける
    fn params(&self) -> &[ParamDesc];
    /// 入力ポート (この並びが [`NodeIo`] の並び)
    fn inputs(&self) -> &[PortDesc];
    /// 出力 (先頭が既定の出力。この並びが [`NodeIo`] の並び)
    fn outputs(&self) -> &[PortDesc];
    /// 実行時のノードを作る。seed はノードごとの乱数の種
    fn create(&self, p: &ParamMap, sr: f32, seed: u32) -> Result<Box<dyn Node>, String>;
}

/// [`Node::run`] の入出力 (長さはどれも n、`MAX_BLOCK` 以下)。値は宣言の並びのポート × 番号 × チャンネル (`left`・`right` か
/// `value`) の順に平らに並べた列、イベントはポート × 番号の順 (`at` はブロックの頭から、昇順)。つないでいない入力は無音・空
pub struct NodeIo<'a, 'b> {
    pub n: usize,
    pub ins: &'a [&'b [f32]],
    /// 全部を書く (書く前の中身は決まっていない)
    pub outs: &'a mut [&'b mut [f32]],
    pub ev_in: &'a [&'b [(u32, BlockEvent)]],
    /// 出力のイベントの置き場 (空で渡す。`at` の昇順に積む)
    pub ev_out: &'a mut [Vec<(u32, BlockEvent)>],
}

/// 実行時のノード。入力が同じなら、ブロックの区切り方に関係なく同じ出力にする
pub trait Node: Send {
    /// オートメーション: `params()[index]` (`Param::Num` のもの) を v にする
    fn set(&mut self, index: usize, v: f32);
    /// 制御ブロックの先頭で呼ぶ
    fn control(&mut self, _ctx: &Ctx) {}
    /// 入力に対して出力を遅らせるサンプル数。作った時に決まり、曲の途中で変わらない
    fn latency(&self) -> u32 {
        0
    }
    /// 1 ブロックを描く。ev は `Set`・`Control` (制御ブロックの頭ごと。`at` の順)。区間に分けるのはノードの仕事
    fn run(&mut self, io: &mut NodeIo, ev: &[(u32, BlockEvent)]);
}

/// ポートの値のチャンネルの数 (イベントは 0)
pub fn channels(ty: PortType) -> usize {
    match ty {
        PortType::Value {
            channels: Channels::Stereo,
        } => 2,
        PortType::Value {
            channels: Channels::Mono,
        } => 1,
        PortType::Events => 0,
    }
}

/// 番号の長さを決める (`Count::Param` はその整数のパラメータ。1〜[`MAX_COUNT`] でなければエラー)
pub fn count(p: &ParamMap, d: &PortDesc) -> Result<u32, String> {
    let n = match d.count {
        Count::Fixed(n) => n as i64,
        Count::Param(expr) => {
            let mut n = 1i64;
            for f in expr.split('*') {
                n = n.saturating_mul(match f.parse::<i64>() {
                    Ok(k) => k,
                    Err(_) => p.int(f)?,
                });
            }
            n
        }
    };
    if !(1..=MAX_COUNT as i64).contains(&n) {
        return Err(format!(
            "ポート '{}' の番号の長さ {n} は 1〜{MAX_COUNT} にしてください",
            d.name
        ));
    }
    Ok(n as u32)
}

/// ポートの並びの (値のチャンネルの合計, イベントの口の数)。番号の長さが範囲の外ならエラー (チャンネルの合計の上限は無い)
pub fn port_sizes(p: &ParamMap, ports: &[PortDesc]) -> Result<(usize, usize), String> {
    let (mut ch, mut ev) = (0, 0);
    for d in ports {
        let n = count(p, d)? as usize;
        ch += n * channels(d.ty);
        ev += if d.ty == PortType::Events { n } else { 0 };
    }
    Ok((ch, ev))
}

/// bundle の差し込み口 (docs/node_graph.md 4.14): 譜面が bundle の `in:` の `port` にノードを指すと、中のノード `node` の代わりにそのノードを置く
/// (中の配線のうち `node` につながるものは、指したノードにつながる)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub port: &'static str,
    pub node: &'static str,
}

/// bundle のひな形 (docs/node_graph.md 4.14)。譜面では 1 つのノード (`type: name`) として置き、本体が配線の確定の前に中のノードへ展開する。
/// 中のノードはふつうのノードとして描く (本体は bundle を特別に扱わない)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BundleDesc {
    /// 譜面の `type:` に書く名前。第三者は `作者/名前`
    pub name: &'static str,
    /// 外から見えるパラメータ。値とオートメーションは、同じ名前・同じ型のパラメータを持つ中のノード (と `fast`) へ配る
    pub params: &'static [ParamDesc],
    /// 外向きの入力・出力 (番号の長さは `Count::Fixed`)
    pub inputs: &'static [PortDesc],
    pub outputs: &'static [PortDesc],
    /// 中のノード (中の ID, 種類の名前)。種類は同じプラグインが [`Registry::add_node`] で登録したもの。中の ID に `in`・`out` は使えない
    pub nodes: &'static [(&'static str, &'static str)],
    /// 中の配線 (つなぐ先, 相手)。つなぐ先は `中のID:入力ポート` か `out:外向きの出力`、相手は `中のID:出力` (`[番号]` 可) か `in:外向きの入力`
    pub wires: &'static [(&'static str, &'static str)],
    pub slots: &'static [Slot],
    /// まとめたノードの種類 (展開した形と 1 ビット同じ音を出すもの。入力・出力の宣言は bundle と同じ)。
    /// 差し込み口が全部空なら、本体は展開せずにこれ 1 つを置く
    pub fast: Option<&'static str>,
    /// 音源として数える (中のノードとまとめたノードの乱数の種を、音源の種の式 (音源の並びの何番目か) で作る。シンセを分けた bundle が
    /// 今の音源と同じ種を使うため。docs/node_graph.md 4.14)
    pub inst_seed: bool,
}

impl BundleDesc {
    /// ひな形の検査 (`kinds` は同じプラグインが登録したノードの種類)
    pub fn check(&self, kinds: &[&dyn NodeKind]) -> Result<(), String> {
        let name = self.name;
        let kind = |k: &str| {
            kinds.iter().find(|x| x.name() == k).ok_or_else(|| {
                format!(
                    "bundle '{name}': 種類 '{k}' は同じプラグインのノードとして登録されていません"
                )
            })
        };
        let ids: Vec<&str> = self.nodes.iter().map(|n| n.0).collect();
        for (i, (id, k)) in self.nodes.iter().enumerate() {
            kind(k)?;
            if matches!(*id, "in" | "out") || ids[..i].contains(id) || id.is_empty() {
                return Err(format!(
                    "bundle '{name}': 中の ID '{id}' は使えません (空・in・out・重複)"
                ));
            }
        }
        let ins = |p: &str| self.inputs.iter().any(|d| d.name == p);
        let outs = |p: &str| self.outputs.iter().any(|d| d.name == p);
        for (to, from) in self.wires {
            let bad = || format!("bundle '{name}': 配線 ({to}, {from}) が読めません");
            let (tn, tp) = to.split_once(':').ok_or_else(bad)?;
            let (fnode, fp) = from.split_once(':').ok_or_else(bad)?;
            let fp = fp.split('[').next().unwrap_or("");
            let to_ok = if tn == "out" {
                outs(tp)
            } else {
                ids.contains(&tn)
            };
            let from_ok = if fnode == "in" {
                ins(fp)
            } else {
                ids.contains(&fnode)
            };
            if !to_ok || !from_ok || tp.is_empty() || fp.is_empty() {
                return Err(bad());
            }
        }
        for s in self.slots {
            if !ids.contains(&s.node)
                || ins(s.port)
                || self.slots.iter().filter(|x| x.port == s.port).count() > 1
            {
                return Err(format!(
                    "bundle '{name}': 差し込み口 '{}' (中のノード '{}') が読めません",
                    s.port, s.node
                ));
            }
        }
        if self.nodes.len() <= self.slots.len() {
            return Err(format!(
                "bundle '{name}': 差し込み口でない中のノードが要ります"
            ));
        }
        for p in self.inputs.iter().chain(self.outputs) {
            if !matches!(p.count, Count::Fixed(1)) {
                return Err(format!(
                    "bundle '{name}': 外向きのポート '{}' の番号の長さは 1 にしてください",
                    p.name
                ));
            }
        }
        if let Some(f) = self.fast {
            let k = kind(f)?;
            if k.inputs() != self.inputs || k.outputs() != self.outputs {
                return Err(format!(
                    "bundle '{name}': まとめたノード '{f}' の入力・出力の宣言が bundle と違います"
                ));
            }
        }
        Ok(())
    }
}

/// 名前で引く登録簿。プラグインのクレートは `pub fn register(r: &mut Registry) -> Result<(), String>` を公開する
#[derive(Default)]
pub struct Registry {
    effects: Vec<&'static dyn EffectKind>,
    instruments: Vec<&'static dyn InstrumentKind>,
    nodes: Vec<&'static dyn NodeKind>,
    bundles: Vec<&'static BundleDesc>,
    transitions: Vec<&'static dyn dj::TransitionKind>,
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

    /// 同じ名前の二重登録はエラー (後勝ちにしない)
    pub fn add_instrument(&mut self, kind: &'static dyn InstrumentKind) -> Result<(), String> {
        if self.instrument(kind.name()).is_some() {
            return Err(format!("音源 '{}' は登録済みです", kind.name()));
        }
        self.instruments.push(kind);
        Ok(())
    }

    pub fn instrument(&self, name: &str) -> Option<&'static dyn InstrumentKind> {
        self.instruments.iter().copied().find(|k| k.name() == name)
    }

    /// 登録順
    pub fn instruments(&self) -> impl Iterator<Item = &'static dyn InstrumentKind> + '_ {
        self.instruments.iter().copied()
    }

    /// 同じ名前の二重登録はエラー (後勝ちにしない)
    pub fn add_node(&mut self, kind: &'static dyn NodeKind) -> Result<(), String> {
        if self.node(kind.name()).is_some() {
            return Err(format!("ノード '{}' は登録済みです", kind.name()));
        }
        self.nodes.push(kind);
        Ok(())
    }

    pub fn node(&self, name: &str) -> Option<&'static dyn NodeKind> {
        self.nodes.iter().copied().find(|k| k.name() == name)
    }

    /// 登録順
    pub fn nodes(&self) -> impl Iterator<Item = &'static dyn NodeKind> + '_ {
        self.nodes.iter().copied()
    }

    /// bundle のひな形 (中のノード・まとめたノードの種類は先に [`Registry::add_node`] で登録しておく)。
    /// 同じ名前の二重登録 (ノードの名前とも) はエラー
    pub fn add_bundle(&mut self, b: &'static BundleDesc) -> Result<(), String> {
        if self.bundle(b.name).is_some() || self.node(b.name).is_some() {
            return Err(format!("bundle '{}' は登録済みです", b.name));
        }
        b.check(&self.nodes)?;
        self.bundles.push(b);
        Ok(())
    }

    pub fn bundle(&self, name: &str) -> Option<&'static BundleDesc> {
        self.bundles.iter().copied().find(|k| k.name == name)
    }

    /// 登録順
    pub fn bundles(&self) -> impl Iterator<Item = &'static BundleDesc> + '_ {
        self.bundles.iter().copied()
    }

    /// 同じ名前の二重登録はエラー (後勝ちにしない)
    pub fn add_transition(&mut self, kind: &'static dyn dj::TransitionKind) -> Result<(), String> {
        if self.transition(kind.name()).is_some() {
            return Err(format!("繋ぎ方 '{}' は登録済みです", kind.name()));
        }
        self.transitions.push(kind);
        Ok(())
    }

    pub fn transition(&self, name: &str) -> Option<&'static dyn dj::TransitionKind> {
        self.transitions.iter().copied().find(|k| k.name() == name)
    }

    /// 登録順
    pub fn transitions(&self) -> impl Iterator<Item = &'static dyn dj::TransitionKind> + '_ {
        self.transitions.iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 呼ばれた順に記録する
    #[derive(Default)]
    struct Log(Vec<String>);
    impl Effect for Log {
        fn set(&mut self, i: usize, v: f32) {
            self.0.push(format!("set {i} {v}"));
        }
        fn control(&mut self, c: &Ctx) {
            self.0.push(format!("control {}", c.frame));
        }
        fn process(&mut self, l: &mut [f32], _: &mut [f32], _: Option<[&[f32]; 2]>, c: &Ctx) {
            self.0.push(format!("process {} {}", c.frame, l.len()));
        }
    }

    /// 既定の run は出来事の位置で区切り、set・control の後に process を呼ぶ (Ctx の frame は区間の頭)
    #[test]
    fn run_effect_splits_at_events() {
        let c = |frame| {
            BlockEvent::Control(Ctx {
                frame,
                ..Ctx::default()
            })
        };
        let ev = [
            (0, BlockEvent::Set(1, 0.5)),
            (0, c(256)),
            (32, c(288)),
            (40, BlockEvent::Set(2, 1.0)),
        ];
        let mut e = Log::default();
        let (mut l, mut r) = ([0.0; 50], [0.0; 50]);
        e.run(&mut l, &mut r, None, &ev);
        assert_eq!(
            e.0,
            [
                "set 1 0.5",
                "control 256",
                "process 256 32",
                "control 288",
                "process 288 8",
                "set 2 1",
                "process 296 10"
            ]
        );
    }

    /// bundle の登録: 中のノードの種類は同じ登録簿 (= 同じプラグイン) に先に登録したものだけ。配線の書式も確かめる
    #[test]
    fn bundle_needs_own_kinds() {
        static B: BundleDesc = BundleDesc {
            name: "me/pk/b",
            params: &[],
            inputs: &[],
            outputs: &[],
            nodes: &[("a", "other/pk/n")],
            wires: &[],
            slots: &[],
            fast: None,
            inst_seed: false,
        };
        let e = Registry::new().add_bundle(&B).unwrap_err();
        assert_eq!(
            e,
            "bundle 'me/pk/b': 種類 'other/pk/n' は同じプラグインのノードとして登録されていません"
        );
        static W: BundleDesc = BundleDesc {
            nodes: &[],
            wires: &[("x:audio", "in:audio")],
            ..B
        };
        assert!(
            W.check(&[])
                .unwrap_err()
                .contains("配線 (x:audio, in:audio) が読めません")
        );
    }
}
