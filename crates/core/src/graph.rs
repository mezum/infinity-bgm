//! 配線のエンジン (docs/node_graph.md 5 章) と、段 1a のノード (9.2)。
//!
//! ノードは入力ポートと出力を宣言し、配線は描画の開始時に確定する ([`Graph::new`])。チャンクごとに、入力が全部描き終わった
//! ノードから描く (2 スレッド以上なら空いたスレッドで)。ノードはチャンクの全部を 1 回で描く (音源・エフェクトは中で `MAX_BLOCK` ずつ)。
//!
//! 揃えの規則 (5.5。段 1b):
//! - 入力ポートは全部揃える (音の主の入力・mixer の入力・サイドチェイン・パラメータのポート)。入力の遅れの最大 + 宣言の遅れが出力の遅れ。
//! - `Ctx` と制御ブロックの頭は、ノードごとに音楽の時刻に揃える (N4): 入力の遅れが L のノードには、描画の位置 f で
//!   音楽の時刻 f − L の `Ctx` を渡し、制御ブロックの頭も音楽の時刻で `CTRL` の倍数の所にする。L は `CTRL` の倍数に切り上げる
//!   (足りない分は Lag で遅らせる) ので、制御ブロックの頭は `MAX_BLOCK` の区切りと重なる。f < L (音楽の時刻 0 より前) も描き、
//!   Ctx は音楽の時刻 0 のもの (線形位相の FIR の前の揺れ・クラップの前打ちなど、時刻 0 より前に出る音も後ろのノードを通す)。
//! - 揃えの遅れは、エンジンが辺に `Lag` のノードを挟んで入れる。
//!
//! wasmtime には依存しない (音源・エフェクトは `Fx`・`Instrument` の trait の向こう)。スレッド数 1 ならスレッドを起動しない。

use crate::fx::{BandLimit, Fx, Limiter, LookaheadLimiter};
use crate::render::{CTRL, Ctx, Event, Events, FtzGuard, Lane, SEG, SUB, balance};
use ibgm_sdk::{BlockEvent, Instrument as InstrumentRt, MAX_BLOCK};
use std::collections::{HashMap, VecDeque};
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, RwLock};
use std::thread::JoinHandle;

// ---------------------------------------------------------------------------
// 型
// ---------------------------------------------------------------------------

/// 信号の型 (値ストリームのチャンネルの組か、イベント)
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    /// `[left, right]`
    Stereo,
    /// `[value]`
    Mono,
    Events,
}

impl Kind {
    /// チャンネルの名前 (イベントは無し)
    fn chans(self) -> &'static [&'static str] {
        match self {
            Kind::Stereo => &["left", "right"],
            Kind::Mono => &["value"],
            Kind::Events => &[],
        }
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Stereo => "値 [left, right]",
            Kind::Mono => "値 [value]",
            Kind::Events => "イベント",
        }
    }
}

/// 入力ポートの宣言
pub(crate) struct Port {
    pub name: String,
    pub kind: Kind,
}

impl Port {
    pub(crate) fn new(name: impl Into<String>, kind: Kind) -> Port {
        Port {
            name: name.into(),
            kind,
        }
    }
}

/// 出力 1 本のチャンクの長さのバッファ
pub(crate) enum Buf {
    /// チャンネルごとの値ストリーム (`[left, right]` か `[value]`)
    Value(Vec<Vec<f32>>),
    /// (チャンクの頭からの位置, 出来事) の昇順の列
    Events(Events),
}

impl Buf {
    /// 値の置き場はまだ持たない (描く前にプールから借りる。5.9)
    fn new(kind: Kind) -> Buf {
        match kind {
            Kind::Events => Buf::Events(vec![]),
            _ => Buf::Value(vec![]),
        }
    }

    pub(crate) fn value(&self) -> &[Vec<f32>] {
        match self {
            Buf::Value(v) => v,
            Buf::Events(_) => unreachable!("型は配線の確定で確かめてある"),
        }
    }

    pub(crate) fn value_mut(&mut self) -> &mut [Vec<f32>] {
        match self {
            Buf::Value(v) => v,
            Buf::Events(_) => unreachable!("型は配線の確定で確かめてある"),
        }
    }

    pub(crate) fn events(&self) -> &[(u32, BlockEvent)] {
        match self {
            Buf::Events(e) => e,
            Buf::Value(_) => unreachable!("型は配線の確定で確かめてある"),
        }
    }
}

/// ノードに渡す、いま描くチャンク
pub(crate) struct Chunk<'a> {
    /// 頭の描画の位置 (曲頭から、詰める前)
    pub p0: u64,
    pub n: usize,
    /// 制御ブロックの頭ごとの Ctx (チャンクの頭から。音楽の時刻で、0 より前は 0 のもの。N4)
    pub ctxs: &'a [Ctx],
}

/// 配線の 1 つの箱
pub(crate) trait Node: Send {
    /// 入力ポート (並びが `run` の `ins` の並び)
    fn inputs(&self) -> Vec<Port>;
    /// 出力 (セマンティック名, 型)。先頭が既定の出力。並びが `run` の `outs` の並び
    fn outputs(&self) -> Vec<(String, Kind)>;
    /// 入力に対して出力を遅らせるサンプル数 (作った後は変わらない)
    fn latency(&self) -> usize {
        0
    }
    /// 曲の出力のノードか (renderer。配線にちょうど 1 つ)
    fn is_renderer(&self) -> bool {
        false
    }
    /// loopback-receive なら、読む loopback-send のノード ID (配線の辺ではない。順序づけ・遅れ・届かないノードの除外に使う)
    fn loop_from(&self) -> Option<&str> {
        None
    }
    /// チャンクを描く。`ins` は入力ポートの並び (つないでいないポートは None)
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]);
}

/// 入力ポートにつなぐ相手 (出力ノードの ID + セマンティック名 + 番号。名前を省くと既定の出力。docs/node_graph.md 3.2)
#[derive(Clone)]
pub(crate) struct Ref {
    pub node: String,
    pub out: Option<String>,
    pub index: u32,
    /// 相手のチャンネル (省くとポートのチャンネル名に合わせる。3.3)
    pub ch: Option<String>,
    /// 譜面の `auto:` に書いたもの (エラーの場所の表示だけに使う)
    pub auto: bool,
}

#[cfg(test)]
impl Ref {
    pub fn to(node: impl Into<String>) -> Ref {
        Ref {
            node: node.into(),
            out: None,
            index: 0,
            ch: None,
            auto: false,
        }
    }

    pub fn out(node: impl Into<String>, out: impl Into<String>) -> Ref {
        Ref {
            out: Some(out.into()),
            ..Ref::to(node)
        }
    }
}

impl From<&crate::score::PortRef> for Ref {
    fn from(r: &crate::score::PortRef) -> Ref {
        Ref {
            node: r.node.clone(),
            out: r.out.clone(),
            index: r.index,
            ch: r.ch.clone(),
            auto: false,
        }
    }
}

impl std::fmt::Display for Ref {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.node)?;
        if let Some(o) = &self.out {
            write!(f, ":{o}")?;
        }
        if self.index != 0 {
            write!(f, "[{}]", self.index)?;
        }
        Ok(())
    }
}

/// 配線のノード 1 つの定義
pub(crate) struct NodeDef {
    pub id: String,
    /// 譜面の番号 (エラーの `nodes[番号]`。bundle の中のノードは bundle の番号で、ID が `<bundle>#<中の ID>`)
    pub at: usize,
    pub node: Box<dyn Node>,
    /// (入力ポートの名前, 相手)
    pub ins: Vec<(String, Ref)>,
}

// ---------------------------------------------------------------------------
// エンジン
// ---------------------------------------------------------------------------

/// (ノードの番号, 出力の番号)
type Wire = (usize, usize);

/// ポートのチャンネルごとの (相手, 相手のチャンネル)。イベントは 1 つ
type ChanMap = Vec<Option<(Wire, usize)>>;

/// 出力のバッファ (全部の出力のチャンネル × チャンクの長さ × 4 バイト) の予算。超えるならチャンクを短くする
/// (docs/node_graph.md 5.4。D12 の撤廃)。Web 版 (wasm32) はブラウザのメモリが先に効くので小さめ
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const BUDGET: usize = 128 << 20;
#[cfg(target_arch = "wasm32")]
pub(crate) const BUDGET: usize = 32 << 20;

/// 同時に要る出力のチャンネルの見積もり (5.9): 1 スレッドで描く順 ([`Task::work`] と同じ、描き終えたノードの使い手を続けて描く)
/// をなぞった最大に、ほかのスレッドが同時に描くノード (段の幅 − 1 個) の出力の最大を足す。全部の合計は超えない
fn peak_chans(
    kinds: &[Vec<Kind>],
    users: &[Vec<usize>],
    deps: &[usize],
    sources: &[usize],
    pinned: usize,
    width: usize,
) -> usize {
    let ch = |i: usize| -> usize { kinds[i].iter().map(|k| k.chans().len()).sum() };
    let total: usize = (0..kinds.len()).map(ch).sum();
    let mut deps = deps.to_vec();
    let mut left: Vec<usize> = users.iter().map(Vec::len).collect();
    let mut ready: VecDeque<usize> = sources.iter().copied().collect();
    let (mut live, mut peak, mut next) = (0, 0, None);
    let mut srcs: Vec<Vec<usize>> = vec![vec![]; kinds.len()];
    for (s, us) in users.iter().enumerate() {
        for &u in us {
            srcs[u].push(s);
        }
    }
    while let Some(i) = next.take().or_else(|| ready.pop_front()) {
        live += ch(i);
        peak = peak.max(live);
        for &s in &srcs[i] {
            left[s] -= 1;
            if left[s] == 0 && s != pinned {
                live -= ch(s);
            }
        }
        if users[i].is_empty() && i != pinned {
            live -= ch(i);
        }
        for &u in &users[i] {
            deps[u] -= 1;
            if deps[u] == 0 {
                if next.is_none() {
                    next = Some(u);
                } else {
                    ready.push_back(u);
                }
            }
        }
    }
    let most = (0..kinds.len()).map(ch).max().unwrap_or(0);
    (peak + width.saturating_sub(1) * most).min(total)
}

/// 予算に入るチャンクの長さ (`MAX_BLOCK` の倍数で `max` 以下)。`MAX_BLOCK` でも入らなければ None
fn fit_chunk(max: usize, chans: usize, budget: usize) -> Option<usize> {
    let n = (budget / (chans.max(1) * 4) / MAX_BLOCK * MAX_BLOCK).min(max);
    (n >= MAX_BLOCK).then_some(n)
}

/// 打ち間違いの候補: 編集距離が 2 以下でいちばん近い名前
fn near<'a>(name: &str, all: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let dist = |a: &str, b: &str| {
        let b: Vec<char> = b.chars().collect();
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, ca) in a.chars().enumerate() {
            let mut prev = row[0];
            row[0] = i + 1;
            for (j, &cb) in b.iter().enumerate() {
                let cur = row[j + 1];
                row[j + 1] = (prev + (ca != cb) as usize).min(row[j] + 1).min(cur + 1);
                prev = cur;
            }
        }
        row[b.len()]
    };
    all.map(|c| (dist(name, c), c))
        .filter(|&(d, _)| d <= (name.len() / 3).clamp(1, 2) && d < name.len())
        .min_by_key(|&(d, _)| d)
        .map(|x| x.1)
}

/// 確定した配線
pub(crate) struct Graph {
    sh: Arc<Shared>,
    /// ノードの ID (計測の口 `wires` が引く)
    #[cfg_attr(not(any(test, feature = "test-util")), allow(dead_code))]
    ids: Vec<String>,
    /// ノードごとの入力のノードの数 (重複なし)
    deps: Vec<usize>,
    /// 入力の無いノード
    sources: Vec<usize>,
    /// renderer の入力
    out: Wire,
    /// renderer の入力の遅れ
    head: usize,
    /// ノードの入力の遅れの最大 (チャンクの Ctx をこれだけ前から求める)
    lmax: usize,
    /// 同時に描けるノードの数 (入力からの段の幅の最大)
    width: usize,
    /// 1 回に描く長さ (ループバックがあれば `MAX_BLOCK`。5.6)
    step: usize,
    /// チャンクの長さ (予算に合わせて短くしたもの)
    chunk: usize,
    pool: Option<Pool>,
    nonfinite: u64,
}

/// 描画のワーカーと共有するもの
struct Shared {
    slots: Vec<Slot>,
    /// 値の置き場 (チャンネル 1 本 = チャンクの長さの f32) の使い回し (5.9)
    spare: Mutex<Vec<Vec<f32>>>,
    /// 作った置き場の数 (計測用)
    made: AtomicUsize,
    /// チャンクの長さ (置き場の長さ)
    chunk: usize,
    /// 置き場を返さないノード (renderer の入力・計測の口が読むもの)
    pinned: Vec<AtomicBool>,
    /// 借りた置き場を NaN で汚す (古い中身に頼っていないかの検査。テストか環境変数 IBGM_DIRTY=1)
    dirty: bool,
    /// ノードごと・入力ポートごとの相手
    wires: Vec<Vec<Option<Wire>>>,
    /// ノードごとの入力のノード (重複なし、昇順)
    srcs: Vec<Vec<usize>>,
    /// ノードごとの出力の型
    kinds: Vec<Vec<Kind>>,
    /// ノードごとの、それを入力に持つノード (重複なし)
    users: Vec<Vec<usize>>,
    /// ノードごとの入力の遅れ (`CTRL` の倍数。Ctx を音楽の時刻に揃える量。Lag と renderer は 0)
    lin: Vec<usize>,
}

/// ノード 1 つと出力のバッファ。描くスレッドが両方を書き込みでロックし、後のノードが出力を読み出しでロックする
/// (読み手は書き手が描き終えてから動くので取り合わない)
struct Slot {
    node: Mutex<Box<dyn Node>>,
    out: RwLock<Vec<Buf>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Graph {
    /// 配線を確定する: 参照を解決し、型・重複・循環を調べ (見つけたものを全部並べて返す)、揃えの遅れを入れる。
    /// `chunk` は 1 回に描く長さの上限 (`MAX_BLOCK` の倍数、`SEG` 以下)。出力のバッファが予算 [`BUDGET`] を超えるなら短くする
    #[cfg(test)]
    pub fn new(mut defs: Vec<NodeDef>, chunk: usize) -> Result<Graph, String> {
        for (i, d) in defs.iter_mut().enumerate() {
            d.at = i;
        }
        Self::with_budget(defs, chunk, BUDGET)
    }

    /// [`Graph::new`] の予算 (バイト) を決めた形
    #[cfg_attr(target_arch = "wasm32", optimize(size))]
    pub fn with_budget(defs: Vec<NodeDef>, chunk: usize, budget: usize) -> Result<Graph, String> {
        assert!(chunk > 0 && chunk <= SEG && chunk.is_multiple_of(MAX_BLOCK));
        let mut errs = vec![];
        let mut index = HashMap::new();
        for (i, d) in defs.iter().enumerate() {
            if let Some(j) = index.insert(d.id.as_str(), i) {
                errs.push(format!(
                    "nodes[{}]: ID '{}' は nodes[{}] と重複しています",
                    d.at, d.id, defs[j].at
                ));
            }
        }
        let mut ports: Vec<Vec<Port>> = defs.iter().map(|d| d.node.inputs()).collect();
        let outs: Vec<Vec<(String, Kind)>> = defs.iter().map(|d| d.node.outputs()).collect();
        let mut wires: Vec<Vec<Option<Wire>>> = ports.iter().map(|p| vec![None; p.len()]).collect();
        // チャンネルを付け替える所 (ノード, ポート, ポートのチャンネルごとの (相手, 相手のチャンネル))
        let mut adapters: Vec<(usize, usize, ChanMap)> = vec![];
        for (i, d) in defs.iter().enumerate() {
            let at = format!("nodes[{}] ({})", d.at, d.id);
            // ポートごとの (ポートのチャンネル (None = 全部), 相手, 書いた名前)
            let mut by_port: Vec<Vec<(Option<usize>, &Ref, &str)>> = vec![vec![]; ports[i].len()];
            for (name, r) in &d.ins {
                let sect = if r.auto { "auto" } else { "in" };
                // `ポート.チャンネル` (ポートの名前そのものに `.` を含むパラメータ (`filter.cutoff`) はそのまま)
                let (base, ch) = match name.rsplit_once('.') {
                    Some((a, b)) if !ports[i].iter().any(|p| &p.name == name) => (a, Some(b)),
                    _ => (name.as_str(), None),
                };
                let Some(pi) = ports[i].iter().position(|p| p.name == base) else {
                    let all: Vec<_> = ports[i].iter().map(|p| p.name.as_str()).collect();
                    errs.push(format!(
                        "{at}.{sect}: ポート '{name}' はありません (ポート: {})",
                        all.join(", ")
                    ));
                    continue;
                };
                let chans = ports[i][pi].kind.chans();
                let ch = match ch {
                    None => None,
                    Some(c) => match chans.iter().position(|x| *x == c) {
                        Some(k) => Some(k),
                        None => {
                            errs.push(format!(
                                "{at}.{sect}.{name}: ポート '{base}' にチャンネル '{c}' はありません (チャンネル: {})",
                                if chans.is_empty() { "無し".into() } else { chans.join(", ") }
                            ));
                            continue;
                        }
                    },
                };
                by_port[pi].push((ch, r, name));
            }
            for (pi, refs) in by_port.into_iter().enumerate() {
                let want = ports[i][pi].kind;
                let chans = want.chans();
                let mut map: ChanMap = vec![None; chans.len().max(1)];
                let mut ok = !refs.is_empty();
                for (pch, r, name) in refs {
                    let at = format!("{at}.{}.{name}", if r.auto { "auto" } else { "in" });
                    let Some(&s) = index.get(r.node.as_str()) else {
                        let near = near(&r.node, defs.iter().map(|d| d.id.as_str()))
                            .map_or(String::new(), |n| format!(" (近い名前: {n})"));
                        errs.push(format!("{at}: ノード '{}' がありません{near}", r.node));
                        ok = false;
                        continue;
                    };
                    // 番号のある出力は `名前[番号]` (番号の長さが 1 なら `名前`)。名前を省くと既定の出力 (先頭) の名前
                    let base = |x: &str| x.split('[').next().unwrap_or("").to_string();
                    let name = r
                        .out
                        .clone()
                        .or_else(|| outs[s].first().map(|x| base(&x.0)));
                    let oi = name.as_ref().and_then(|o| {
                        let find = |k: &str| outs[s].iter().position(|x| x.0 == k);
                        (if r.index == 0 { find(o) } else { None })
                            .or_else(|| find(&format!("{o}[{}]", r.index)))
                    });
                    let len = name
                        .as_ref()
                        .map_or(0, |o| outs[s].iter().filter(|x| base(&x.0) == *o).count());
                    if oi.is_none() && len > 0 {
                        errs.push(format!("{at}: '{r}': 番号は 0〜{} です", len - 1));
                        ok = false;
                        continue;
                    }
                    let Some(oi) = oi else {
                        let all: Vec<_> = outs[s].iter().map(|x| x.0.as_str()).collect();
                        errs.push(format!(
                            "{at}: '{}' に出力 '{}' はありません (出力: {})",
                            r.node,
                            r.out.as_deref().unwrap_or(""),
                            if all.is_empty() {
                                "無し".into()
                            } else {
                                all.join(", ")
                            }
                        ));
                        ok = false;
                        continue;
                    };
                    let got = outs[s][oi].1;
                    if (want == Kind::Events) != (got == Kind::Events) {
                        errs.push(format!(
                            "{at}: '{r}' は{}です (このポートは{})",
                            got.name(),
                            want.name()
                        ));
                        ok = false;
                        continue;
                    }
                    if want == Kind::Events {
                        if r.ch.is_some() {
                            errs.push(format!("{at}: イベントにチャンネル (ch) はありません"));
                            ok = false;
                        } else if map[0].replace(((s, oi), 0)).is_some() {
                            errs.push(format!(
                                "{at}: 1 つのポートに 2 つ以上つないでいます (合わせるなら merge を通してください)"
                            ));
                            ok = false;
                        }
                        continue;
                    }
                    let have = got.chans();
                    let targets: Vec<usize> = pch.map_or((0..chans.len()).collect(), |c| vec![c]);
                    for t in targets {
                        let c = r.ch.as_deref().unwrap_or(chans[t]);
                        let Some(sc) = have.iter().position(|x| *x == c) else {
                            errs.push(match (&r.ch, got) {
                                (None, Kind::Mono) => format!(
                                    "{at}: '{r}' に {} はありません (value だけ)。モノを両方に入れるなら {{ node: {}, ch: value }} と書いてください",
                                    chans.join("・"),
                                    r.node
                                ),
                                (None, _) => format!(
                                    "{at}: '{r}' に value はありません (left・right)。片方を入れるなら {{ node: {}, ch: left }} と書いてください",
                                    r.node
                                ),
                                (Some(_), _) => format!(
                                    "{at}: '{r}' にチャンネル '{c}' はありません (チャンネル: {})",
                                    have.join(", ")
                                ),
                            });
                            ok = false;
                            break;
                        };
                        if map[t].replace(((s, oi), sc)).is_some() {
                            errs.push(format!(
                                "{at}: 1 つのポート (チャンネル) に 2 つ以上つないでいます (合わせるなら mixer を通してください)"
                            ));
                            ok = false;
                        }
                    }
                }
                if !ok {
                    continue;
                }
                // そのまま (相手 1 つ・同じ型・同じチャンネルの並び) なら直につなぐ
                let w = map[0].map(|x| x.0);
                let direct = map.iter().enumerate().all(|(t, x)| {
                    x.is_some_and(|(sw, c)| Some(sw) == w && c == t && outs[sw.0][sw.1].1 == want)
                });
                if direct {
                    wires[i][pi] = w;
                } else {
                    adapters.push((i, pi, map));
                }
            }
        }
        // ループバックの辺 (receive → 読む send)
        let mut back: Vec<Option<usize>> = vec![None; defs.len()];
        for (i, d) in defs.iter().enumerate() {
            if let Some(f) = d.node.loop_from() {
                match index.get(f) {
                    Some(&s) if outs[s].is_empty() && ports[s].len() == 1 => back[i] = Some(s),
                    _ => errs.push(format!(
                        "nodes[{}] ({}).from: loopback-send のノード '{f}' がありません",
                        d.at, d.id
                    )),
                }
            }
        }
        let renderers: Vec<usize> = (0..defs.len())
            .filter(|&i| defs[i].node.is_renderer())
            .collect();
        if renderers.len() != 1 {
            errs.push(format!(
                "renderer は 1 つだけ置いてください ({} 個あります)",
                renderers.len()
            ));
        } else if wires[renderers[0]][0].is_none() && !adapters.iter().any(|a| a.0 == renderers[0])
        {
            let r = renderers[0];
            errs.push(format!(
                "nodes[{}] ({}).in.audio: renderer の audio をつないでください",
                defs[r].at, defs[r].id
            ));
        }
        if !errs.is_empty() {
            return Err(errs.join("\n"));
        }
        let mut ids: Vec<String> = vec![];
        let mut nodes: Vec<Box<dyn Node>> = vec![];
        let mut kinds: Vec<Vec<Kind>> = outs
            .iter()
            .map(|o| o.iter().map(|x| x.1).collect())
            .collect();
        for d in defs {
            ids.push(d.id);
            nodes.push(d.node);
        }
        // チャンネルの付け替えは、相手ごとの入力を持つ小さなノードを挟む
        for (i, pi, map) in adapters {
            let mut srcs: Vec<Wire> = map.iter().flatten().map(|x| x.0).collect();
            srcs.sort_unstable();
            srcs.dedup();
            let kind = ports[i][pi].kind;
            let src_kinds = srcs.iter().map(|w| kinds[w.0][w.1]).collect();
            let map = map
                .iter()
                .map(|x| x.map(|(w, c)| (srcs.binary_search(&w).unwrap(), c)))
                .collect();
            ids.push(format!("{}/ch:{}", ids[i], ports[i][pi].name));
            let a = Chans {
                srcs: src_kinds,
                map,
                kind,
            };
            ports.push(a.inputs());
            nodes.push(Box::new(a));
            kinds.push(vec![kind]);
            back.push(None);
            wires.push(srcs.into_iter().map(Some).collect());
            wires[i][pi] = Some((nodes.len() - 1, 0));
        }
        // renderer から逆にたどって届かないノードは描かない (D19)
        let r = renderers[0];
        let mut keep = vec![false; nodes.len()];
        let mut stack = vec![r];
        while let Some(i) = stack.pop() {
            if !std::mem::replace(&mut keep[i], true) {
                stack.extend(wires[i].iter().flatten().map(|w| w.0));
                stack.extend(back[i]);
            }
        }
        let mut renum = vec![usize::MAX; nodes.len()];
        let mut k = 0;
        for (i, &kp) in keep.iter().enumerate() {
            if kp {
                renum[i] = k;
                k += 1;
            }
        }
        fn filter<T>(v: &mut Vec<T>, keep: &[bool]) {
            let mut i = 0;
            v.retain(|_| (keep[i], i += 1).0);
        }
        filter(&mut ids, &keep);
        filter(&mut nodes, &keep);
        filter(&mut ports, &keep);
        filter(&mut kinds, &keep);
        filter(&mut wires, &keep);
        filter(&mut back, &keep);
        for w in wires.iter_mut().flatten().flatten() {
            w.0 = renum[w.0];
        }
        for b in back.iter_mut().flatten() {
            *b = renum[*b];
        }
        let r = renum[r];
        topo(&wires).map_err(|cyc| {
            let path: Vec<_> = cyc.iter().map(|&i| ids[i].as_str()).collect();
            format!(
                "配線が循環しています: {} (ループは loopback-send / loopback-receive を通してください)",
                path.join(" → ")
            )
        })?;
        // 遅れ: 入力の遅れ L = 入力の遅れの最大 (renderer 以外は CTRL の倍数に切り上げ)、出力の遅れ = L + 宣言の遅れ。
        // 入力の遅れの足りない分は Lag を挟む。receive の出力の遅れは読む send の入力の遅れ (曲の時刻で `delay` 遅れた写し)。
        // ループの部分 (ループバックの辺を戻すと循環する所。5.5 の 5) はひとまとまりで、外から入る辺の遅れの最大 E に揃え、
        // 中の辺には Lag を入れず、中のノードの宣言の遅れは数えない (出力の遅れは全部 E。D9)
        let n0 = nodes.len();
        let mut lat: Vec<usize> = vec![0; n0];
        let mut lin = vec![0; n0];
        for comp in scc(&wires, &back) {
            let inside = |s: usize| s < n0 && comp.contains(&s);
            let mut max = comp
                .iter()
                .flat_map(|&i| {
                    let w = wires[i].iter().flatten().map(|w| w.0);
                    w.chain(back[i]).filter(|&s| !inside(s) || comp.len() == 1)
                })
                .map(|s| lat[s])
                .max()
                .unwrap_or(0);
            if !nodes[comp[0]].is_renderer() {
                max = max.next_multiple_of(CTRL);
            }
            for &i in &comp {
                if !nodes[i].is_renderer() {
                    lin[i] = max;
                }
                for p in 0..ports[i].len() {
                    let Some((s, o)) = wires[i][p] else { continue };
                    if comp.len() > 1 && inside(s) {
                        continue;
                    }
                    let need = max - lat[s];
                    if need == 0 {
                        continue;
                    }
                    let kind = ports[i][p].kind;
                    ids.push(format!("{}/lag:{}", ids[i], ports[i][p].name));
                    nodes.push(Box::new(Lag::new(kind, need)));
                    kinds.push(vec![kind]);
                    wires.push(vec![Some((s, o))]);
                    lat.push(max);
                    lin.push(0);
                    wires[i][p] = Some((nodes.len() - 1, 0));
                }
                lat[i] = max
                    + if comp.len() > 1 {
                        0
                    } else {
                        nodes[i].latency()
                    };
            }
        }
        let out = wires[r][0].expect("renderer の audio は確かめてある");
        let head = lat[out.0];
        let lmax = lin.iter().copied().max().unwrap_or(0);
        // 入力の数・使い手・段の幅
        let mut users = vec![vec![]; nodes.len()];
        let mut deps = vec![0; nodes.len()];
        for (i, w) in wires.iter().enumerate() {
            let mut srcs: Vec<usize> = w.iter().flatten().map(|x| x.0).collect();
            srcs.sort_unstable();
            srcs.dedup();
            deps[i] = srcs.len();
            for s in srcs {
                users[s].push(i);
            }
        }
        let sources: Vec<usize> = (0..nodes.len()).filter(|&i| deps[i] == 0).collect();
        let width = {
            let mut level = vec![0usize; nodes.len()];
            for i in topo(&wires).expect("Lag を挟んでも循環しない") {
                level[i] = wires[i]
                    .iter()
                    .flatten()
                    .map(|w| level[w.0] + 1)
                    .max()
                    .unwrap_or(0);
            }
            let mut count = vec![0; nodes.len()];
            level.iter().for_each(|&l| count[l] += 1);
            count.into_iter().max().unwrap_or(0)
        };
        // チャンクの長さ: 同時に要る出力のバッファが予算に入るように (チャンクの長さで音は変わらない。5.4・5.9)
        let chans = peak_chans(&kinds, &users, &deps, &sources, out.0, width);
        let chunk = fit_chunk(chunk, chans, budget).ok_or_else(|| {
            format!(
                "同時に要る出力のチャンネルが {chans} 本あり、いちばん短いチャンク ({MAX_BLOCK} サンプル) でも出力のバッファが予算 {:.1} MiB を超えます (番号の長さ・ノードの数を見直してください)",
                budget as f64 / (1 << 20) as f64
            )
        })?;
        let n = nodes.len();
        let mut srcs = vec![vec![]; n];
        for (s, us) in users.iter().enumerate() {
            for &u in us {
                srcs[u].push(s);
            }
        }
        let slots = nodes
            .into_iter()
            .zip(kinds.clone())
            .map(|(node, k)| Slot {
                node: Mutex::new(node),
                out: RwLock::new(k.into_iter().map(Buf::new).collect()),
            })
            .collect();
        Ok(Graph {
            sh: Arc::new(Shared {
                slots,
                spare: Mutex::new(vec![]),
                made: AtomicUsize::new(0),
                chunk,
                pinned: (0..n).map(|i| AtomicBool::new(i == out.0)).collect(),
                dirty: cfg!(test) || std::env::var("IBGM_DIRTY").is_ok_and(|v| v == "1"),
                srcs,
                kinds,
                wires,
                users,
                lin,
            }),
            ids,
            deps,
            sources,
            out,
            head,
            lmax,
            width,
            // ponytail: ループバックがあれば配線の全部を MAX_BLOCK ごとに回す (ループの部分だけを細かく回すのは、重さが問題になったら)
            step: if back.iter().any(Option::is_some) {
                MAX_BLOCK
            } else {
                chunk
            },
            chunk,
            pool: None,
            nonfinite: 0,
        })
    }

    /// チャンクの長さ (予算に合わせて短くしたもの。`run` の n はこれ以下)
    pub fn chunk(&self) -> usize {
        self.chunk
    }

    /// renderer の入力の遅れ (描いた頭のこの長さを捨てる)
    pub fn head(&self) -> usize {
        self.head
    }

    pub fn nonfinite(&self) -> u64 {
        self.nonfinite
    }

    /// ノード `id` の入力ポートの並びの相手 (揃えの Lag を挟んだ後)
    #[cfg(any(test, feature = "test-util"))]
    pub fn wires(&self, id: &str) -> Vec<Option<Wire>> {
        let i = self.ids.iter().position(|x| x == id).expect("ノードがある");
        self.sh.wires[i].clone()
    }

    /// 作った値の置き場 (チャンネル 1 本 = チャンクの長さ) の数
    #[cfg(any(test, feature = "test-util"))]
    pub fn buffers(&self) -> usize {
        self.sh.made.load(Ordering::Relaxed)
    }

    /// 全部の出力のチャンネルの合計 (使い回す前の置き場の数)
    #[cfg(test)]
    pub fn total_chans(&self) -> usize {
        self.sh
            .kinds
            .iter()
            .flatten()
            .map(|k| k.chans().len())
            .sum()
    }

    /// ノード `id` の入力の相手の出力を、チャンクの間ずっと持たせる (計測の口が描いた後で読むため)
    #[cfg(any(test, feature = "test-util"))]
    pub fn pin_inputs(&self, id: &str) {
        for w in self.wires(id).into_iter().flatten() {
            self.sh.pinned[w.0].store(true, Ordering::Relaxed);
        }
    }

    /// ノードの ID (確定した並び。揃えの Lag なども含む)
    #[cfg(test)]
    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// 起動したワーカーの数
    #[cfg(test)]
    pub fn workers(&self) -> usize {
        self.pool.as_ref().map_or(0, |p| p.handles.len())
    }

    /// 出力 `w` のいまのチャンクの値ストリームを読む
    #[cfg(any(test, feature = "test-util"))]
    pub fn read(&self, w: Wire, f: impl FnOnce(&[Vec<f32>])) {
        let out = self.sh.slots[w.0]
            .out
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        f(out[w.1].value());
    }

    /// 描画のスレッド数 (呼び出し側を含む)。1 ならスレッドを起動しない。同時に描けるノードの数より多くは立てない
    pub fn set_threads(&mut self, n: usize, init: impl Fn() + Send + Sync + 'static) {
        self.pool = None;
        let n = n.min(self.width);
        if n <= 1 {
            return;
        }
        let init = Arc::new(init);
        let (done_tx, done) = mpsc::channel();
        let (mut tx, mut handles) = (vec![], vec![]);
        for i in 1..n {
            let (jtx, jrx) = mpsc::channel::<Arc<Task>>();
            let (sh, init, done_tx) = (self.sh.clone(), init.clone(), done_tx.clone());
            let h = std::thread::Builder::new()
                .name(format!("infinity-bgm render {i}"))
                .spawn(move || {
                    init();
                    while let Ok(t) = jrx.recv() {
                        let ok = std::panic::catch_unwind(AssertUnwindSafe(|| t.work(&sh)));
                        drop(t);
                        let _ = done_tx.send(ok.is_ok());
                    }
                })
                .expect("描画のワーカーを起動できません");
            tx.push(jtx);
            handles.push(h);
        }
        self.pool = Some(Pool { tx, done, handles });
    }

    /// 描画の位置 `p0` から `n` フレームのチャンクを描き、renderer の入力を `pcm` (インターリーブ) に書く。
    /// `ctx(frame)` は音楽の時刻 `frame` (`CTRL` の倍数) の Ctx。NaN・無限大は 0 にして数える (N1)
    pub fn run(&mut self, p0: u64, n: usize, ctx: impl Fn(u64) -> Ctx, pcm: &mut [f32]) {
        let mut i = 0;
        while i < n {
            let k = (n - i).min(self.step);
            self.run_step(p0 + i as u64, k, &ctx, &mut pcm[i * 2..]);
            i += k;
        }
    }

    fn run_step(&mut self, p0: u64, n: usize, ctx: &impl Fn(u64) -> Ctx, pcm: &mut [f32]) {
        let lmax = self.lmax;
        let task = Arc::new(Task {
            p0,
            n,
            lmax,
            ctxs: (0..(lmax + n).div_ceil(CTRL))
                .map(|j| ctx((p0 + (j * CTRL) as u64).saturating_sub(lmax as u64)))
                .collect(),
            q: Mutex::new(Queue {
                ready: self.sources.iter().copied().collect(),
                deps: self.deps.clone(),
                uses: self.sh.users.iter().map(Vec::len).collect(),
                left: self.deps.len(),
                failed: false,
            }),
            cv: Condvar::new(),
        });
        let helpers = match &self.pool {
            Some(p) => &p.tx[..],
            None => &[],
        };
        for tx in helpers {
            tx.send(task.clone())
                .expect("描画のワーカーが止まっています");
        }
        task.work(&self.sh);
        let mut ok = !lock(&task.q).failed;
        for _ in helpers {
            ok &= self.pool.as_ref().unwrap().done.recv() == Ok(true);
        }
        assert!(ok, "描画のワーカーが panic しました");
        let out = self.sh.slots[self.out.0]
            .out
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let [l, r] = out[self.out.1].value() else {
            unreachable!("renderer の入力はステレオ")
        };
        for i in 0..n {
            for (c, x) in [l[i], r[i]].into_iter().enumerate() {
                pcm[i * 2 + c] = if x.is_finite() {
                    x
                } else {
                    self.nonfinite += 1;
                    0.0
                };
            }
        }
    }
}

/// 強連結成分 (Tarjan)。辺は入力 (`wires`) とループバックの辺 (`back`: receive → send)。入力の成分が先の並びで返す
fn scc(wires: &[Vec<Option<Wire>>], back: &[Option<usize>]) -> Vec<Vec<usize>> {
    struct St<'a> {
        wires: &'a [Vec<Option<Wire>>],
        back: &'a [Option<usize>],
        index: Vec<usize>,
        low: Vec<usize>,
        on: Vec<bool>,
        stack: Vec<usize>,
        next: usize,
        out: Vec<Vec<usize>>,
    }
    fn visit(st: &mut St, i: usize) {
        (st.index[i], st.low[i]) = (st.next, st.next);
        st.next += 1;
        st.stack.push(i);
        st.on[i] = true;
        let deps: Vec<usize> = st.wires[i]
            .iter()
            .flatten()
            .map(|w| w.0)
            .chain(st.back[i])
            .collect();
        for j in deps {
            if st.index[j] == usize::MAX {
                visit(st, j);
                st.low[i] = st.low[i].min(st.low[j]);
            } else if st.on[j] {
                st.low[i] = st.low[i].min(st.index[j]);
            }
        }
        if st.low[i] == st.index[i] {
            let mut c = vec![];
            while let Some(j) = st.stack.pop() {
                st.on[j] = false;
                c.push(j);
                if j == i {
                    break;
                }
            }
            c.sort_unstable();
            st.out.push(c);
        }
    }
    let n = wires.len();
    let mut st = St {
        wires,
        back,
        index: vec![usize::MAX; n],
        low: vec![0; n],
        on: vec![false; n],
        stack: vec![],
        next: 0,
        out: vec![],
    };
    for i in 0..n {
        if st.index[i] == usize::MAX {
            visit(&mut st, i);
        }
    }
    st.out
}

/// 循環の無い並び (入力が先)。循環があればその道 (最初と最後が同じノード) を返す
fn topo(wires: &[Vec<Option<Wire>>]) -> Result<Vec<usize>, Vec<usize>> {
    // 0 = 未訪問, 1 = 訪問中, 2 = 済み
    fn visit(
        i: usize,
        wires: &[Vec<Option<Wire>>],
        mark: &mut [u8],
        stack: &mut Vec<usize>,
        out: &mut Vec<usize>,
    ) -> Result<(), Vec<usize>> {
        match mark[i] {
            2 => return Ok(()),
            1 => {
                let k = stack.iter().position(|&x| x == i).unwrap();
                let mut cyc = stack[k..].to_vec();
                cyc.push(i);
                cyc.reverse(); // 信号の流れの向き (入力 → 出力) にする
                return Err(cyc);
            }
            _ => {}
        }
        mark[i] = 1;
        stack.push(i);
        for w in wires[i].iter().flatten() {
            visit(w.0, wires, mark, stack, out)?;
        }
        stack.pop();
        mark[i] = 2;
        out.push(i);
        Ok(())
    }
    let mut mark = vec![0u8; wires.len()];
    let (mut stack, mut out) = (vec![], vec![]);
    for i in 0..wires.len() {
        visit(i, wires, &mut mark, &mut stack, &mut out)?;
    }
    Ok(out)
}

/// 1 チャンクの仕事: 入力の描き終わったノードを、手の空いたスレッドから順に取って描く
struct Task {
    /// チャンクの頭の描画の位置と長さ
    p0: u64,
    n: usize,
    /// ノードの入力の遅れの最大
    lmax: usize,
    /// 音楽の時刻 p0 − lmax から、制御ブロックの頭ごとの Ctx (0 より前は 0 のもの)
    ctxs: Vec<Ctx>,
    q: Mutex<Queue>,
    cv: Condvar,
}

struct Queue {
    ready: VecDeque<usize>,
    /// ノードごとの、まだ描き終わっていない入力のノードの数
    deps: Vec<usize>,
    /// ノードごとの、まだ描き終わっていない使い手の数 (0 になったら出力の置き場を返す)
    uses: Vec<usize>,
    /// まだ描き終わっていないノードの数
    left: usize,
    /// どれかのスレッドが panic した
    failed: bool,
}

impl Task {
    fn work(&self, sh: &Shared) {
        /// panic したら待っているスレッドを起こす
        struct Fail<'a>(&'a Task);
        impl Drop for Fail<'_> {
            fn drop(&mut self) {
                if std::thread::panicking() {
                    lock(&self.0.q).failed = true;
                    self.0.cv.notify_all();
                }
            }
        }
        let _ftz = FtzGuard::new();
        let mut q = lock(&self.q);
        // 描き終えたノードの使い手のうち 1 つは、同じスレッドで続けて描く (トラックの中の直列のつながりが 1 つのスレッドで回り、
        // 出力の置き場がすぐ返る。5.9)。ほかは待ち行列へ (空いたスレッドが取る)
        let mut next = None;
        let mut free = vec![];
        loop {
            if q.failed || q.left == 0 {
                return;
            }
            let i = match next.take() {
                Some(i) => i,
                None => match q.ready.pop_front() {
                    Some(i) => i,
                    None => {
                        q = self.cv.wait(q).unwrap_or_else(PoisonError::into_inner);
                        continue;
                    }
                },
            };
            drop(q);
            let fail = Fail(self);
            sh.run_node(i, self);
            std::mem::forget(fail);
            q = lock(&self.q);
            q.left -= 1;
            for &s in &sh.srcs[i] {
                q.uses[s] -= 1;
                if q.uses[s] == 0 {
                    free.push(s);
                }
            }
            if sh.users[i].is_empty() {
                free.push(i);
            }
            let mut woke = false;
            for &u in &sh.users[i] {
                q.deps[u] -= 1;
                if q.deps[u] == 0 {
                    if next.is_none() {
                        next = Some(u);
                    } else {
                        q.ready.push_back(u);
                        woke = true;
                    }
                }
            }
            if woke || q.left == 0 {
                self.cv.notify_all();
            }
            if !free.is_empty() {
                drop(q);
                free.drain(..).for_each(|s| sh.release(s));
                q = lock(&self.q);
            }
        }
    }
}

impl Shared {
    /// ノード `s` の出力の置き場を返す (使い手が全部描き終えた。計測の口などが読むものは返さない)
    fn release(&self, s: usize) {
        if self.pinned[s].load(Ordering::Relaxed) {
            return;
        }
        let mut out = self.slots[s]
            .out
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let mut spare = lock(&self.spare);
        for b in out.iter_mut() {
            if let Buf::Value(v) = b {
                spare.append(v);
            }
        }
    }

    fn run_node(&self, i: usize, t: &Task) {
        let srcs = &self.srcs[i];
        let guards: Vec<_> = srcs
            .iter()
            .map(|&s| {
                self.slots[s]
                    .out
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
            })
            .collect();
        let ins: Vec<Option<&Buf>> = self.wires[i]
            .iter()
            .map(|w| w.map(|(s, o)| &guards[srcs.binary_search(&s).unwrap()][o]))
            .collect();
        // 入力の遅れ L のノードの Ctx は、音楽の時刻 p0 − L から (`ctxs` は p0 − lmax から)
        let k = (t.lmax - self.lin[i]) / CTRL;
        let ch = Chunk {
            p0: t.p0,
            n: t.n,
            ctxs: &t.ctxs[k..k + t.n.div_ceil(CTRL)],
        };
        let s = &self.slots[i];
        let mut out = s.out.write().unwrap_or_else(PoisonError::into_inner);
        // 値の置き場を借りる (前に持っていたもの・使い回しのもの・新しいもの)。中身は決まっていないことにする: ノードは
        // 0..n を全部書く約束なので 0 で埋めるのは保険 (第三者の書き漏らしでもスレッド数で音が変わらない)、検査では NaN で汚す
        let fill = if self.dirty { f32::NAN } else { 0.0 };
        for (b, k) in out.iter_mut().zip(&self.kinds[i]) {
            let Buf::Value(v) = b else { continue };
            while v.len() < k.chans().len() {
                let x = lock(&self.spare).pop().unwrap_or_else(|| {
                    self.made.fetch_add(1, Ordering::Relaxed);
                    vec![0.0; self.chunk]
                });
                v.push(x);
            }
            v.iter_mut().for_each(|x| x[..t.n].fill(fill));
        }
        lock(&s.node).run(&ch, &ins, &mut out);
    }
}

/// 描画のワーカー (曲の描画のあいだ生かしておき、drop で止める)。呼び出し側のスレッドも 1 本として働く
struct Pool {
    tx: Vec<Sender<Arc<Task>>>,
    /// 仕事を終えた知らせ (false = panic した)
    done: Receiver<bool>,
    handles: Vec<JoinHandle<()>>,
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.tx.clear();
        for h in self.handles.drain(..) {
            let _ = h.join();
        }
    }
}

// ---------------------------------------------------------------------------
// ノード (段 1a: 今の譜面を下ろすのに要るものだけ。docs/node_graph.md 4.13)
// ---------------------------------------------------------------------------

/// パラメータのポート: (ポートの名前 = パラメータ名, `set` の番号)
pub(crate) type Params = Vec<(String, u32)>;

fn param_ports(params: &Params) -> impl Iterator<Item = Port> + '_ {
    params.iter().map(|(n, _)| Port::new(n, Kind::Mono))
}

/// 制御ブロックの頭 (チャンクの中の位置 `pos`) のパラメータの値を `set` にして積む (ブロックの中の位置 `at`)。
/// NaN は「まだ値が無い」で送らない
fn push_sets(ev: &mut Events, params: &Params, ins: &[Option<&Buf>], pos: usize, at: u32) {
    for ((_, k), b) in params.iter().zip(ins) {
        if let Some(b) = b {
            let v = b.value()[0][pos];
            if !v.is_nan() {
                ev.push((at, BlockEvent::Set(*k, v)));
            }
        }
    }
}

/// イベントの入力 (チャンクの頭からの位置) のうち end より前のものを、ブロックの頭 b0 からの位置にして積む (`ni` は次に読む番号)
fn push_notes(ev: &mut Events, notes: &[(u32, BlockEvent)], ni: &mut usize, b0: usize, end: usize) {
    while let Some(&(t, e)) = notes.get(*ni)
        && (t as usize) < end
    {
        ev.push((t - b0 as u32, e));
        *ni += 1;
    }
}

/// track: 音符のイベント (`notes`) と、env clip のレーンごとの値ストリーム (名前は配置の `out:`。制御ブロックごとの階段。
/// 最初の点より前は NaN = 値なしで、受け手は譜面の値のまま)
pub(crate) struct Track {
    /// 描画の位置の昇順
    pub events: Vec<Event>,
    pub ei: usize,
    pub lanes: Vec<Lane>,
}

impl Node for Track {
    fn inputs(&self) -> Vec<Port> {
        vec![]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        let mut o = vec![("notes".to_string(), Kind::Events)];
        o.extend(self.lanes.iter().map(|l| (l.param.clone(), Kind::Mono)));
        o
    }
    fn run(&mut self, ch: &Chunk, _: &[Option<&Buf>], outs: &mut [Buf]) {
        let (notes, autos) = outs.split_first_mut().unwrap();
        let Buf::Events(e) = notes else {
            unreachable!()
        };
        e.clear();
        let end = ch.p0 + ch.n as u64;
        while let Some(x) = self.events.get(self.ei)
            && x.frame < end
        {
            e.push(((x.frame - ch.p0) as u32, x.ev.block()));
            self.ei += 1;
        }
        for (lane, out) in self.lanes.iter_mut().zip(autos) {
            let y = &mut out.value_mut()[0];
            for (j, c) in ch.ctxs.iter().enumerate() {
                let v = lane.value(c.frame).unwrap_or(f32::NAN);
                y[j * CTRL..((j + 1) * CTRL).min(ch.n)].fill(v);
            }
        }
    }
}

/// 音源 (SDK の `Instrument` を包む): `notes` を受けて `audio` を出す。遅れは音源が返す (クラップの前打ち・oversample。D7)
pub(crate) struct Inst {
    pub inst: Box<dyn InstrumentRt>,
    pub params: Params,
    pub ev: Events,
}

impl Node for Inst {
    fn inputs(&self) -> Vec<Port> {
        let mut p = vec![Port::new("notes", Kind::Events)];
        p.extend(param_ports(&self.params));
        p
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Stereo)]
    }
    fn latency(&self) -> usize {
        self.inst.latency() as usize
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let notes = ins[0].map_or(&[][..], Buf::events);
        let mut ni = 0;
        let [ol, or] = outs[0].value_mut() else {
            unreachable!()
        };
        for (c, ctxs) in ch.ctxs.chunks(SUB).enumerate() {
            let b0 = c * MAX_BLOCK;
            let n = (ch.n - b0).min(MAX_BLOCK);
            // 制御ブロックごとに、オートメーション (set)・control・その中のノートのイベントの順に積む
            self.ev.clear();
            for (j, cx) in ctxs.iter().enumerate() {
                let at = j * CTRL;
                push_sets(&mut self.ev, &self.params, &ins[1..], b0 + at, at as u32);
                self.ev.push((at as u32, BlockEvent::Control(*cx)));
                let end = (b0 + at + CTRL).min(b0 + n);
                push_notes(&mut self.ev, notes, &mut ni, b0, end);
            }
            let (bl, br) = (&mut ol[b0..b0 + n], &mut or[b0..b0 + n]);
            bl.fill(0.0);
            br.fill(0.0);
            self.inst.run(bl, br, &self.ev);
        }
    }
}

/// エフェクト (SDK の `Effect` を包む): `audio` を受けて `audio` を出す。種類が宣言したほかの入力ポートを 1 つまで受ける
/// (ステレオの値は `process` の `sc` に (comp の `sidechain`)、イベントは出来事の欄に (duck・notepan の `triggers`))
pub(crate) struct Effect {
    pub fx: Fx,
    /// ほかの入力ポート (名前, 型)
    pub extra: Option<(String, Kind)>,
    pub params: Params,
    pub ev: Events,
}

impl Node for Effect {
    fn inputs(&self) -> Vec<Port> {
        let mut p = vec![Port::new("audio", Kind::Stereo)];
        if let Some((name, kind)) = &self.extra {
            p.push(Port::new(name.clone(), *kind));
        }
        p.extend(param_ports(&self.params));
        p
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Stereo)]
    }
    fn latency(&self) -> usize {
        self.fx.latency()
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let x = self.extra.as_ref().and_then(|_| ins[1]);
        let (sc, notes) = match x {
            Some(Buf::Events(e)) => (None, &e[..]),
            x => (x, &[][..]),
        };
        let mut ni = 0;
        let params = &ins[1 + self.extra.is_some() as usize..];
        let [xl, xr] = stereo(ins[0], ch.n);
        let [ol, or] = outs[0].value_mut() else {
            unreachable!()
        };
        for (c, ctxs) in ch.ctxs.chunks(SUB).enumerate() {
            let b0 = c * MAX_BLOCK;
            let n = (ch.n - b0).min(MAX_BLOCK);
            self.ev.clear();
            for (j, cx) in ctxs.iter().enumerate() {
                let at = j * CTRL;
                push_sets(&mut self.ev, &self.params, params, b0 + at, at as u32);
                self.ev.push((at as u32, BlockEvent::Control(*cx)));
                let end = (b0 + at + CTRL).min(b0 + n);
                push_notes(&mut self.ev, notes, &mut ni, b0, end);
            }
            let (bl, br) = (&mut ol[b0..b0 + n], &mut or[b0..b0 + n]);
            bl.copy_from_slice(&xl[b0..b0 + n]);
            br.copy_from_slice(&xr[b0..b0 + n]);
            let key = sc.map(|b| {
                let [l, r] = b.value() else { unreachable!() };
                [&l[b0..b0 + n], &r[b0..b0 + n]]
            });
            self.fx.run_sc(bl, br, key, &self.ev);
        }
    }
}

/// 登録簿のノード (SDK の `Node` を包む)。入力ポートは宣言の並びのポート × 番号 (番号の長さが 1 なら `名前`、ほかは `名前[番号]`) と
/// 数値のパラメータ、出力も同じ名前の付け方
pub(crate) struct PluginNode {
    pub node: Box<dyn ibgm_sdk::Node>,
    pub name: String,
    pub ins: Vec<(String, Kind)>,
    pub outs: Vec<(String, Kind)>,
    pub params: Params,
    /// 出力を検査するか (第三者のもの)。検査で無音にしたことは 1 回だけ知らせる
    pub guard: bool,
    pub warned: bool,
    pub ev: Events,
}

impl Node for PluginNode {
    fn inputs(&self) -> Vec<Port> {
        let mut p: Vec<Port> = self.ins.iter().map(|(n, k)| Port::new(n, *k)).collect();
        p.extend(param_ports(&self.params));
        p
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        self.outs.clone()
    }
    fn latency(&self) -> usize {
        self.node.latency() as usize
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        static ZERO: [f32; MAX_BLOCK] = [0.0; MAX_BLOCK];
        let (sig, params) = ins.split_at(self.ins.len());
        for o in outs.iter_mut() {
            if let Buf::Events(e) = o {
                e.clear();
            }
        }
        for (c, ctxs) in ch.ctxs.chunks(SUB).enumerate() {
            let b0 = c * MAX_BLOCK;
            let n = (ch.n - b0).min(MAX_BLOCK);
            self.ev.clear();
            for (j, cx) in ctxs.iter().enumerate() {
                let at = j * CTRL;
                push_sets(&mut self.ev, &self.params, params, b0 + at, at as u32);
                self.ev.push((at as u32, BlockEvent::Control(*cx)));
            }
            let mut vin: Vec<&[f32]> = vec![];
            let mut ein: Vec<Events> = vec![];
            for ((_, kind), x) in self.ins.iter().zip(sig) {
                match (kind, x) {
                    (Kind::Events, x) => ein.push(
                        x.map_or(&[][..], Buf::events)
                            .iter()
                            .filter(|(t, _)| (b0..b0 + n).contains(&(*t as usize)))
                            .map(|&(t, e)| (t - b0 as u32, e))
                            .collect(),
                    ),
                    (_, Some(x)) => vin.extend(x.value().iter().map(|v| &v[b0..b0 + n])),
                    (k, None) => vin.extend(k.chans().iter().map(|_| &ZERO[..n])),
                }
            }
            let ein: Vec<&[(u32, BlockEvent)]> = ein.iter().map(|v| &v[..]).collect();
            let n_ev = self.outs.iter().filter(|o| o.1 == Kind::Events).count();
            let mut eout = vec![vec![]; n_ev];
            let mut vout: Vec<&mut [f32]> = outs
                .iter_mut()
                .filter_map(|o| match o {
                    Buf::Value(v) => Some(v),
                    Buf::Events(_) => None,
                })
                .flat_map(|v| v.iter_mut().map(|v| &mut v[b0..b0 + n]))
                .collect();
            self.node.run(
                &mut ibgm_sdk::NodeIo {
                    n,
                    ins: &vin,
                    outs: &mut vout,
                    ev_in: &ein,
                    ev_out: &mut eout,
                },
                &self.ev,
            );
            // NaN は比較が偽になるので、`<=` で NaN・無限大・過大をまとめて弾く
            let lim = crate::fx::GUARD_LIMIT;
            if self.guard && !vout.iter().all(|v| v.iter().all(|x| x.abs() <= lim)) {
                vout.iter_mut().for_each(|v| v.fill(0.0));
                if !self.warned {
                    self.warned = true;
                    eprintln!(
                        "ノード '{}' の出力が NaN か過大 (±{lim} を超える) なので、そのブロックを無音にしました",
                        self.name
                    );
                }
            }
            let evs = outs.iter_mut().filter_map(|o| match o {
                Buf::Events(e) => Some(e),
                Buf::Value(_) => None,
            });
            for (e, v) in evs.zip(eout) {
                e.extend(v.into_iter().map(|(t, x)| (t + b0 as u32, x)));
            }
        }
    }
}

/// 音量を掛ける (`gain`: 制御ブロックの頭の値へ係数 0.004 で追従)。トラックの `input` (`snap`: 差が 1e-4 未満で揃える) と
/// マスターの `volume` (揃えない)
pub(crate) struct Gain {
    /// 目標 (パラメータの値か、`gain` のポートの値)
    pub gain: f32,
    /// いまの値 (追従の初期値)
    pub g: f32,
    pub snap: bool,
}

impl Node for Gain {
    fn inputs(&self) -> Vec<Port> {
        vec![
            Port::new("audio", Kind::Stereo),
            Port::new("gain", Kind::Mono),
        ]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Stereo)]
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let [xl, xr] = stereo(ins[0], ch.n);
        let [yl, yr] = outs[0].value_mut() else {
            unreachable!()
        };
        let ys = yl[..ch.n].chunks_mut(CTRL).zip(yr[..ch.n].chunks_mut(CTRL));
        let xs = xl.chunks(CTRL).zip(xr.chunks(CTRL));
        for (j, ((yl, yr), (xl, xr))) in ys.zip(xs).enumerate() {
            if let Some(v) = ins[1]
                .map(|b| b.value()[0][j * CTRL])
                .filter(|v| !v.is_nan())
            {
                self.gain = v;
            }
            let (t, mut g) = (self.gain, self.g);
            for ((yl, yr), (xl, xr)) in yl.iter_mut().zip(yr).zip(xl.iter().zip(xr)) {
                // 1 のまま (今のトラックの入力の大半) は掛けない (x × 1 = x なので同じ PCM)
                if g != 1.0 || t != 1.0 {
                    g += (t - g) * 0.004;
                    if self.snap && (g - t).abs() < 1e-4 {
                        g = t;
                    }
                    (*yl, *yr) = (xl * g, xr * g);
                } else {
                    (*yl, *yr) = (*xl, *xr);
                }
            }
            self.g = g;
        }
    }
}

/// ステレオの入力の `[left, right]` の頭から n (つないでいなければ無音)
fn stereo(x: Option<&Buf>, n: usize) -> [&[f32]; 2] {
    static ZERO: [f32; SEG] = [0.0; SEG];
    match x.map(Buf::value) {
        Some([l, r]) => [&l[..n], &r[..n]],
        _ => [&ZERO[..n]; 2],
    }
}

/// 音量とバランス型のパン (今のトラックの `volume`・`pan`)。制御ブロックの頭で係数を求め、1 サンプルごとに係数 0.004 で追従
pub(crate) struct Fader {
    pub volume: f32,
    pub pan: f32,
    pub gl: f32,
    pub gr: f32,
}

impl Fader {
    pub fn new(volume: f32, pan: f32) -> Fader {
        let (gl, gr) = balance(volume, pan);
        Fader {
            volume,
            pan,
            gl,
            gr,
        }
    }
}

impl Node for Fader {
    fn inputs(&self) -> Vec<Port> {
        vec![
            Port::new("audio", Kind::Stereo),
            Port::new("volume", Kind::Mono),
            Port::new("pan", Kind::Mono),
        ]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Stereo)]
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let [xl, xr] = stereo(ins[0], ch.n);
        let [yl, yr] = outs[0].value_mut() else {
            unreachable!()
        };
        let at = |k: usize, i: usize| ins[k].map(|b| b.value()[0][i]).filter(|v| !v.is_nan());
        let ys = yl[..ch.n].chunks_mut(CTRL).zip(yr[..ch.n].chunks_mut(CTRL));
        let xs = xl.chunks(CTRL).zip(xr.chunks(CTRL));
        let (mut gl, mut gr) = (self.gl, self.gr);
        for (j, ((yl, yr), (xl, xr))) in ys.zip(xs).enumerate() {
            self.volume = at(1, j * CTRL).unwrap_or(self.volume);
            self.pan = at(2, j * CTRL).unwrap_or(self.pan);
            let (tl, tr) = balance(self.volume, self.pan);
            for ((yl, yr), (xl, xr)) in yl.iter_mut().zip(yr).zip(xl.iter().zip(xr)) {
                gl += (tl - gl) * 0.004;
                gr += (tr - gr) * 0.004;
                (*yl, *yr) = (xl * gl, xr * gr);
            }
        }
        (self.gl, self.gr) = (gl, gr);
    }
}

/// 入力 `in[0]`〜`in[N-1]` × 重みの和 (番号の順に 0 から足す。docs/node_graph.md 4.4・5.7)。重みは `weight[k]` の値ストリーム
/// (NaN は値なし) か `weights` (空なら全部 1)。重み 1 の入力は掛けずに足す
pub(crate) struct Mixer {
    pub n: usize,
    pub weights: Vec<f32>,
}

impl Node for Mixer {
    fn inputs(&self) -> Vec<Port> {
        let ins = (0..self.n).map(|k| Port::new(format!("in[{k}]"), Kind::Stereo));
        let ws = (0..self.n).map(|k| Port::new(format!("weight[{k}]"), Kind::Mono));
        ins.chain(ws).collect()
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Stereo)]
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let y = outs[0].value_mut();
        y.iter_mut().for_each(|y| y[..ch.n].fill(0.0));
        for k in 0..self.n {
            let Some(x) = ins[k] else { continue };
            let w0 = self.weights.get(k).copied().unwrap_or(1.0);
            let ws = ins[self.n + k].map(|b| &b.value()[0][..ch.n]);
            for (y, x) in y.iter_mut().zip(x.value()) {
                let (y, x) = (&mut y[..ch.n], &x[..ch.n]);
                match ws {
                    None if w0 == 1.0 => y.iter_mut().zip(x).for_each(|(y, x)| *y += x),
                    None => y.iter_mut().zip(x).for_each(|(y, x)| *y += x * w0),
                    Some(ws) => y
                        .iter_mut()
                        .zip(x)
                        .zip(ws)
                        .for_each(|((y, x), w)| *y += x * if w.is_nan() { w0 } else { *w }),
                }
            }
        }
    }
}

/// チャンネルの付け替え (エンジンが `ch:`・`audio.left:` の配線に挟む)。出力のチャンネル t = 入力 `map[t].0` のチャンネル `map[t].1`
/// (つないでいないチャンネルは無音)
struct Chans {
    srcs: Vec<Kind>,
    map: Vec<Option<(usize, usize)>>,
    kind: Kind,
}

impl Node for Chans {
    fn inputs(&self) -> Vec<Port> {
        self.srcs
            .iter()
            .enumerate()
            .map(|(k, &kind)| Port::new(format!("in[{k}]"), kind))
            .collect()
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), self.kind)]
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        for (y, m) in outs[0].value_mut().iter_mut().zip(&self.map) {
            match m {
                Some((k, c)) => y[..ch.n].copy_from_slice(&ins[*k].unwrap().value()[*c][..ch.n]),
                None => y[..ch.n].fill(0.0),
            }
        }
    }
}

/// 帯域制限 (`BandLimit`: 20 Hz のハイパスと 20 kHz のローパス)
pub(crate) struct Band(pub BandLimit);

impl Node for Band {
    fn inputs(&self) -> Vec<Port> {
        vec![Port::new("audio", Kind::Stereo)]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Stereo)]
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let [xl, xr] = stereo(ins[0], ch.n);
        let [yl, yr] = outs[0].value_mut() else {
            unreachable!()
        };
        for ((yl, yr), (xl, xr)) in yl.iter_mut().zip(yr).zip(xl.iter().zip(xr)) {
            (*yl, *yr) = (*xl, *xr);
            self.0.process(yl, yr);
        }
    }
}

/// リミッタ (`Limiter`。`lookahead` なら `LookaheadLimiter` で、その分遅れる)
pub(crate) struct Limit {
    /// 天井 (振幅)
    pub ceiling: f32,
    pub limiter: Limiter,
    pub lookahead: Option<LookaheadLimiter>,
}

impl Node for Limit {
    fn inputs(&self) -> Vec<Port> {
        vec![Port::new("audio", Kind::Stereo)]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Stereo)]
    }
    fn latency(&self) -> usize {
        self.lookahead.as_ref().map_or(0, LookaheadLimiter::delay)
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let [xl, xr] = stereo(ins[0], ch.n);
        let [yl, yr] = outs[0].value_mut() else {
            unreachable!()
        };
        for ((yl, yr), (xl, xr)) in yl.iter_mut().zip(yr).zip(xl.iter().zip(xr)) {
            (*yl, *yr) = (*xl, *xr);
            match &mut self.lookahead {
                Some(la) => la.process(yl, yr, self.ceiling),
                None => self.limiter.process(yl, yr, self.ceiling),
            }
        }
    }
}

/// 曲の出力。入力をそのまま PCM にする (NaN・無限大だけ 0。エンジンが `Graph::run` で読む)
pub(crate) struct Renderer;

impl Node for Renderer {
    fn inputs(&self) -> Vec<Port> {
        vec![Port::new("audio", Kind::Stereo)]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![]
    }
    fn is_renderer(&self) -> bool {
        true
    }
    fn run(&mut self, _: &Chunk, _: &[Option<&Buf>], _: &mut [Buf]) {}
}

/// 純粋な遅れ (エンジンが揃えのために辺に挟む)。曲頭からの `samples` の間は無音 (パラメータは値なし)。イベントはその位置を `samples` だけ遅らせる
struct Lag {
    kind: Kind,
    /// チャンネルごとの輪
    ring: Vec<Vec<f32>>,
    at: usize,
    /// イベントの遅れ (サンプル) と、まだ出していないもの (出す描画の位置, 出来事)
    samples: u64,
    queue: VecDeque<(u64, BlockEvent)>,
}

impl Lag {
    fn new(kind: Kind, samples: usize) -> Lag {
        let ch = if kind == Kind::Stereo { 2 } else { 1 };
        // パラメータの値 (`[value]`) は「まだ値が無い」(NaN) で始める (受け手は譜面の値のまま)
        let init = if kind == Kind::Mono { f32::NAN } else { 0.0 };
        Lag {
            kind,
            ring: match kind {
                Kind::Events => vec![],
                _ => vec![vec![init; samples]; ch],
            },
            at: 0,
            samples: samples as u64,
            queue: VecDeque::new(),
        }
    }
}

impl Node for Lag {
    fn inputs(&self) -> Vec<Port> {
        vec![Port::new("audio", self.kind)]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), self.kind)]
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        if let Buf::Events(y) = &mut outs[0] {
            let x = ins[0].unwrap().events();
            let end = ch.p0 + ch.n as u64;
            let lag = self.samples;
            self.queue
                .extend(x.iter().map(|&(t, e)| (ch.p0 + t as u64 + lag, e)));
            y.clear();
            while let Some(&(t, e)) = self.queue.front()
                && t < end
            {
                y.push(((t - ch.p0) as u32, e));
                self.queue.pop_front();
            }
            return;
        }
        let x = ins[0].unwrap().value();
        let y = outs[0].value_mut();
        let len = self.ring[0].len();
        // 輪の端までずつ、まとめて写す (読み出しと書き込みは同じ位置)
        let (mut i, mut at) = (0, self.at);
        while i < ch.n {
            let k = (ch.n - i).min(len - at);
            for ((r, x), y) in self.ring.iter_mut().zip(x).zip(y.iter_mut()) {
                y[i..i + k].copy_from_slice(&r[at..at + k]);
                r[at..at + k].copy_from_slice(&x[i..i + k]);
            }
            (i, at) = (i + k, (at + k) % len);
        }
        self.at = at;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 値を出すだけのノード (テスト用)
    struct Src;
    impl Node for Src {
        fn inputs(&self) -> Vec<Port> {
            vec![]
        }
        fn outputs(&self) -> Vec<(String, Kind)> {
            vec![
                ("audio".into(), Kind::Stereo),
                ("notes".into(), Kind::Events),
            ]
        }
        fn run(&mut self, ch: &Chunk, _: &[Option<&Buf>], outs: &mut [Buf]) {
            for y in outs[0].value_mut() {
                y[..ch.n].fill(0.5);
            }
        }
    }

    fn def(id: &str, node: impl Node + 'static, ins: &[(&str, Ref)]) -> NodeDef {
        NodeDef {
            id: id.into(),
            at: 0,
            node: Box::new(node),
            ins: ins
                .iter()
                .map(|(p, r)| (p.to_string(), r.clone()))
                .collect(),
        }
    }

    fn err(defs: Vec<NodeDef>) -> String {
        match Graph::new(defs, MAX_BLOCK) {
            Ok(_) => panic!("エラーにならない"),
            Err(e) => e,
        }
    }

    /// 配線の確定のエラー: 循環 (道を示す)、無いノード・出力・ポート、型の違い、ID の重複、renderer の数。見つけたものを全部並べる
    #[test]
    fn wiring_errors() {
        let gain = || Gain {
            gain: 1.0,
            g: 1.0,
            snap: false,
        };
        let e = err(vec![
            def("a", gain(), &[("audio", Ref::to("c"))]),
            def("b", gain(), &[("audio", Ref::to("a"))]),
            def("c", gain(), &[("audio", Ref::to("b"))]),
            def("out", Renderer, &[("audio", Ref::to("c"))]),
        ]);
        assert_eq!(
            e,
            "配線が循環しています: a → b → c → a (ループは loopback-send / loopback-receive を通してください)"
        );
        let e = err(vec![
            def("s", Src, &[]),
            def("s", Src, &[]),
            def(
                "m",
                Mixer {
                    n: 2,
                    weights: vec![],
                },
                &[("in[0]", Ref::to("x")), ("in[2]", Ref::to("s"))],
            ),
            def(
                "g",
                gain(),
                &[("audio", Ref::out("s", "pich")), ("gain", Ref::to("s"))],
            ),
            def("h", gain(), &[("audio", Ref::out("s", "notes"))]),
        ]);
        let want = [
            "nodes[1]: ID 's' は nodes[0] と重複しています",
            "nodes[2] (m).in: ポート 'in[2]' はありません (ポート: in[0], in[1], weight[0], weight[1])",
            "nodes[2] (m).in.in[0]: ノード 'x' がありません",
            "nodes[3] (g).in.audio: 's' に出力 'pich' はありません (出力: audio, notes)",
            "nodes[3] (g).in.gain: 's' に value はありません (left・right)。片方を入れるなら { node: s, ch: left } と書いてください",
            "nodes[4] (h).in.audio: 's:notes' はイベントです (このポートは値 [left, right])",
            "renderer は 1 つだけ置いてください (0 個あります)",
        ];
        assert_eq!(e, want.join("\n"));
    }

    /// renderer に届いた NaN・無限大はその値だけ 0 にして数える (N1)。有限の値は ±1 を超えてもそのまま
    #[test]
    fn renderer_zeroes_nonfinite() {
        struct Bad;
        impl Node for Bad {
            fn inputs(&self) -> Vec<Port> {
                vec![]
            }
            fn outputs(&self) -> Vec<(String, Kind)> {
                vec![("audio".into(), Kind::Stereo)]
            }
            fn run(&mut self, ch: &Chunk, _: &[Option<&Buf>], outs: &mut [Buf]) {
                let y = outs[0].value_mut();
                y.iter_mut().for_each(|y| y[..ch.n].fill(2.0));
                (y[0][0], y[1][1]) = (f32::NAN, f32::INFINITY);
            }
        }
        let mut g = Graph::new(
            vec![
                def("b", Bad, &[]),
                def("out", Renderer, &[("audio", Ref::to("b"))]),
            ],
            MAX_BLOCK,
        )
        .unwrap();
        let mut pcm = vec![1.0; 2 * MAX_BLOCK];
        g.run(0, MAX_BLOCK, |_| Ctx::default(), &mut pcm);
        assert_eq!(g.nonfinite(), 2);
        assert_eq!(pcm[..4], [0.0, 2.0, 2.0, 0.0]);
        assert!(pcm[4..].iter().all(|&x| x == 2.0));
    }

    /// 幅の広いポート (1 ノードの入力・出力が 400 チャンネル。D12 の 256 は撤廃) を確定・描画でき、出力のバッファが予算を超えると
    /// チャンクを `MAX_BLOCK` の倍数で短くする。短くしても PCM は 1 ビットも変わらない。いちばん短いチャンクでも超えるならエラー
    #[test]
    fn wide_ports_shrink_chunk() {
        const W: usize = 400;
        /// 曲頭からの位置で決まる値を W 本出す
        struct Wide;
        impl Node for Wide {
            fn inputs(&self) -> Vec<Port> {
                vec![]
            }
            fn outputs(&self) -> Vec<(String, Kind)> {
                (0..W).map(|k| (format!("v[{k}]"), Kind::Mono)).collect()
            }
            fn run(&mut self, ch: &Chunk, _: &[Option<&Buf>], outs: &mut [Buf]) {
                for (k, o) in outs.iter_mut().enumerate() {
                    for (i, y) in o.value_mut()[0][..ch.n].iter_mut().enumerate() {
                        *y = ((ch.p0 as usize + i) as f32 * 0.001 * (k + 1) as f32).sin();
                    }
                }
            }
        }
        /// W 本を状態のある和にする (区切り方を変えると壊れる書き方をしていれば違いが出る)
        struct Sum(f32);
        impl Node for Sum {
            fn inputs(&self) -> Vec<Port> {
                (0..W)
                    .map(|k| Port::new(format!("in[{k}]"), Kind::Mono))
                    .collect()
            }
            fn outputs(&self) -> Vec<(String, Kind)> {
                vec![("audio".into(), Kind::Stereo)]
            }
            fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
                let y = outs[0].value_mut();
                for i in 0..ch.n {
                    let x: f32 = ins.iter().map(|b| b.unwrap().value()[0][i]).sum();
                    self.0 = self.0 * 0.9 + x * 0.01;
                    (y[0][i], y[1][i]) = (self.0, -self.0);
                }
            }
        }
        let defs = || {
            let ins: Vec<_> = (0..W)
                .map(|k| {
                    let r = Ref {
                        index: k as u32,
                        ..Ref::out("w", "v")
                    };
                    (format!("in[{k}]"), r)
                })
                .collect();
            let ins: Vec<_> = ins.iter().map(|(p, r)| (p.as_str(), r.clone())).collect();
            vec![
                def("w", Wide, &[]),
                def("s", Sum(0.0), &ins),
                def("out", Renderer, &[("audio", Ref::to("s"))]),
            ]
        };
        let pcm = |g: &mut Graph| {
            let n = 5000;
            let mut pcm = vec![0.0; 2 * n];
            let mut i = 0;
            while i < n {
                let k = (n - i).min(g.chunk());
                g.run(i as u64, k, |_| Ctx::default(), &mut pcm[2 * i..]);
                i += k;
            }
            pcm
        };
        // 出力は W + 2 (renderer の入力のステレオ) チャンネル
        let per = (W + 2) * 4;
        let mut g = Graph::new(defs(), SEG).unwrap();
        assert_eq!(g.chunk(), SEG);
        let base = pcm(&mut g);
        assert!(base.iter().any(|x| *x != 0.0));
        for (budget, want) in [(per * 1000, 3 * MAX_BLOCK), (per * MAX_BLOCK, MAX_BLOCK)] {
            let mut g = Graph::with_budget(defs(), SEG, budget).unwrap();
            assert_eq!(g.chunk(), want);
            assert!(pcm(&mut g) == base, "チャンク {want} で PCM が変わった");
        }
        let e = Graph::with_budget(defs(), SEG, per * MAX_BLOCK - 1)
            .err()
            .unwrap();
        assert!(
            e.starts_with(
                "同時に要る出力のチャンネルが 402 本あり、いちばん短いチャンク (256 サンプル) でも"
            ),
            "{e}"
        );
    }

    /// mixer の入力の遅れを揃える (遅れの少ない入力に Lag を挟む)。renderer の入力の遅れが head
    #[test]
    fn mixer_aligns_latency() {
        let lim = || Limit {
            ceiling: 1.0,
            limiter: Limiter::new(48_000.0),
            lookahead: Some(LookaheadLimiter::new(48_000.0)),
        };
        let g = Graph::new(
            vec![
                def("a", Src, &[]),
                def("la", lim(), &[("audio", Ref::to("a"))]),
                def(
                    "m",
                    Mixer {
                        n: 2,
                        weights: vec![],
                    },
                    &[("in[0]", Ref::to("a")), ("in[1]", Ref::to("la"))],
                ),
                def("out", Renderer, &[("audio", Ref::to("m"))]),
            ],
            MAX_BLOCK,
        )
        .unwrap();
        // 入力の遅れは CTRL の倍数に切り上げるので、遅れの大きい入力にも足りない分の Lag が入る
        let d = LookaheadLimiter::new(48_000.0).delay();
        assert_eq!(g.head(), d.next_multiple_of(CTRL));
        let n = g.ids.len();
        assert_eq!(g.ids[n - 2..], ["m/lag:in[0]", "m/lag:in[1]"]);
        assert_eq!(
            g.wires("m"),
            [Some((n - 2, 0)), Some((n - 1, 0)), None, None]
        );
    }
}
