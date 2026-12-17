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
    fn new(name: impl Into<String>, kind: Kind) -> Port {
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
    fn new(kind: Kind, chunk: usize) -> Buf {
        match kind {
            Kind::Stereo => Buf::Value(vec![vec![0.0; chunk]; 2]),
            Kind::Mono => Buf::Value(vec![vec![0.0; chunk]]),
            Kind::Events => Buf::Events(vec![]),
        }
    }

    fn value(&self) -> &[Vec<f32>] {
        match self {
            Buf::Value(v) => v,
            Buf::Events(_) => unreachable!("型は配線の確定で確かめてある"),
        }
    }

    fn value_mut(&mut self) -> &mut [Vec<f32>] {
        match self {
            Buf::Value(v) => v,
            Buf::Events(_) => unreachable!("型は配線の確定で確かめてある"),
        }
    }

    fn events(&self) -> &[(u32, BlockEvent)] {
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
    /// チャンクを描く。`ins` は入力ポートの並び (つないでいないポートは None)
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]);
}

/// 入力ポートにつなぐ相手 (出力ノードの ID + セマンティック名。名前を省くと既定の出力)
pub(crate) struct Ref {
    pub node: String,
    pub out: Option<String>,
}

impl Ref {
    pub fn to(node: impl Into<String>) -> Ref {
        Ref {
            node: node.into(),
            out: None,
        }
    }

    pub fn out(node: impl Into<String>, out: impl Into<String>) -> Ref {
        Ref {
            node: node.into(),
            out: Some(out.into()),
        }
    }
}

/// 配線のノード 1 つの定義
pub(crate) struct NodeDef {
    pub id: String,
    pub node: Box<dyn Node>,
    /// (入力ポートの名前, 相手)
    pub ins: Vec<(String, Ref)>,
}

// ---------------------------------------------------------------------------
// エンジン
// ---------------------------------------------------------------------------

/// (ノードの番号, 出力の番号)
type Wire = (usize, usize);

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
    pool: Option<Pool>,
    nonfinite: u64,
}

/// 描画のワーカーと共有するもの
struct Shared {
    slots: Vec<Slot>,
    /// ノードごと・入力ポートごとの相手
    wires: Vec<Vec<Option<Wire>>>,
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
    /// `chunk` は 1 回に描く長さ (`MAX_BLOCK` の倍数、`SEG` 以下)
    pub fn new(defs: Vec<NodeDef>, chunk: usize) -> Result<Graph, String> {
        assert!(chunk > 0 && chunk <= SEG && chunk.is_multiple_of(MAX_BLOCK));
        let mut errs = vec![];
        let mut index = HashMap::new();
        for (i, d) in defs.iter().enumerate() {
            if let Some(j) = index.insert(d.id.as_str(), i) {
                errs.push(format!(
                    "nodes[{i}]: ID '{}' は nodes[{j}] と重複しています",
                    d.id
                ));
            }
        }
        let ports: Vec<Vec<Port>> = defs.iter().map(|d| d.node.inputs()).collect();
        let outs: Vec<Vec<(String, Kind)>> = defs.iter().map(|d| d.node.outputs()).collect();
        let mut wires: Vec<Vec<Option<Wire>>> = ports.iter().map(|p| vec![None; p.len()]).collect();
        for (i, d) in defs.iter().enumerate() {
            let at = format!("nodes[{i}] ({})", d.id);
            for (name, r) in &d.ins {
                let Some(pi) = ports[i].iter().position(|p| &p.name == name) else {
                    let all: Vec<_> = ports[i].iter().map(|p| p.name.as_str()).collect();
                    errs.push(format!(
                        "{at}.in: ポート '{name}' はありません (ポート: {})",
                        all.join(", ")
                    ));
                    continue;
                };
                let Some(&s) = index.get(r.node.as_str()) else {
                    errs.push(format!("{at}.in.{name}: ノード '{}' がありません", r.node));
                    continue;
                };
                let oi = match &r.out {
                    None if outs[s].is_empty() => None,
                    None => Some(0),
                    Some(o) => outs[s].iter().position(|x| &x.0 == o),
                };
                let Some(oi) = oi else {
                    let all: Vec<_> = outs[s].iter().map(|x| x.0.as_str()).collect();
                    errs.push(format!(
                        "{at}.in.{name}: '{}' に出力 '{}' はありません (出力: {})",
                        r.node,
                        r.out.as_deref().unwrap_or(""),
                        all.join(", ")
                    ));
                    continue;
                };
                let (want, got) = (ports[i][pi].kind, outs[s][oi].1);
                if want != got {
                    errs.push(format!(
                        "{at}.in.{name}: '{}' は{}です (このポートは{})",
                        r.node,
                        got.name(),
                        want.name()
                    ));
                    continue;
                }
                if wires[i][pi].replace((s, oi)).is_some() {
                    errs.push(format!(
                        "{at}.in.{name}: 1 つのポートに 2 つ以上つないでいます"
                    ));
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
        }
        if !errs.is_empty() {
            return Err(errs.join("\n"));
        }
        let order = topo(&wires).map_err(|cyc| {
            let path: Vec<_> = cyc.iter().map(|&i| defs[i].id.as_str()).collect();
            format!("配線が循環しています: {}", path.join(" → "))
        })?;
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
        // 遅れ: 入力の遅れ L = 入力の遅れの最大 (renderer 以外は CTRL の倍数に切り上げ)、出力の遅れ = L + 宣言の遅れ。
        // 入力の遅れの足りない分は Lag を挟む
        let mut lat: Vec<usize> = vec![0; nodes.len()];
        let mut lin = vec![0; nodes.len()];
        for &i in &order {
            let mut max = (0..ports[i].len())
                .filter_map(|p| Some(lat[wires[i][p]?.0]))
                .max()
                .unwrap_or(0);
            if !nodes[i].is_renderer() {
                max = max.next_multiple_of(CTRL);
                lin[i] = max;
            }
            for p in 0..ports[i].len() {
                let Some((s, o)) = wires[i][p] else { continue };
                let need = max - lat[s];
                if need == 0 {
                    continue;
                }
                let kind = ports[i][p].kind;
                if kind == Kind::Events {
                    return Err(format!(
                        "{}.in.{}: イベントの遅れの揃えはまだありません",
                        ids[i], ports[i][p].name
                    ));
                }
                ids.push(format!("{}/lag:{}", ids[i], ports[i][p].name));
                nodes.push(Box::new(Lag::new(kind, need)));
                kinds.push(vec![kind]);
                wires.push(vec![Some((s, o))]);
                lat.push(max);
                lin.push(0);
                wires[i][p] = Some((nodes.len() - 1, 0));
            }
            lat[i] = max + nodes[i].latency();
        }
        let r = renderers[0];
        let out = wires[r][0].ok_or("renderer の audio がつながっていません")?;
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
        let sources = (0..nodes.len()).filter(|&i| deps[i] == 0).collect();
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
        let slots = nodes
            .into_iter()
            .zip(kinds)
            .map(|(node, k)| Slot {
                node: Mutex::new(node),
                out: RwLock::new(k.into_iter().map(|k| Buf::new(k, chunk)).collect()),
            })
            .collect();
        Ok(Graph {
            sh: Arc::new(Shared {
                slots,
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
            pool: None,
            nonfinite: 0,
        })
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
        loop {
            if q.failed || q.left == 0 {
                return;
            }
            let Some(i) = q.ready.pop_front() else {
                q = self.cv.wait(q).unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            drop(q);
            let fail = Fail(self);
            sh.run_node(i, self);
            std::mem::forget(fail);
            q = lock(&self.q);
            q.left -= 1;
            for &u in &sh.users[i] {
                q.deps[u] -= 1;
                if q.deps[u] == 0 {
                    q.ready.push_back(u);
                }
            }
            self.cv.notify_all();
        }
    }
}

impl Shared {
    fn run_node(&self, i: usize, t: &Task) {
        let mut srcs: Vec<usize> = self.wires[i].iter().flatten().map(|w| w.0).collect();
        srcs.sort_unstable();
        srcs.dedup();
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

/// track: 音符のイベント (`notes`) と、env clip のレーンごとの値ストリーム (`auto0`〜。制御ブロックごとの階段)
pub(crate) struct Track {
    /// 描画の位置の昇順
    pub events: Vec<Event>,
    pub ei: usize,
    /// (レーン, 最初の点より前の値)
    pub lanes: Vec<(Lane, f32)>,
}

impl Node for Track {
    fn inputs(&self) -> Vec<Port> {
        vec![]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        let mut o = vec![("notes".to_string(), Kind::Events)];
        o.extend((0..self.lanes.len()).map(|k| (format!("auto{k}"), Kind::Mono)));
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
        for ((lane, init), out) in self.lanes.iter_mut().zip(autos) {
            let y = &mut out.value_mut()[0];
            for (j, c) in ch.ctxs.iter().enumerate() {
                let v = lane.value(c.frame).unwrap_or(*init);
                y[j * CTRL..((j + 1) * CTRL).min(ch.n)].fill(v);
            }
        }
    }
}

/// 音源 (今の `Instrument` を包む): `notes` を受けて `audio` を出す
pub(crate) struct Inst {
    pub inst: Box<dyn InstrumentRt>,
    pub params: Params,
    pub latency: usize,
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
        self.latency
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
                while let Some(&(t, e)) = notes.get(ni)
                    && (t as usize) < end
                {
                    self.ev.push((t - b0 as u32, e));
                    ni += 1;
                }
            }
            let (bl, br) = (&mut ol[b0..b0 + n], &mut or[b0..b0 + n]);
            bl.fill(0.0);
            br.fill(0.0);
            self.inst.run(bl, br, &self.ev);
        }
    }
}

/// エフェクト (今の `Fx` を包む): `audio` を受けて `audio` を出す。検出信号の種類は `sidechain` も受ける
/// (duck・notepan のトリガーは作る時に渡してある。音楽の時刻で比べるので、Ctx を揃えれば揃う)
pub(crate) struct Effect {
    pub fx: Fx,
    /// `sidechain` のポートを持つか (`Source::Signal` の種類)
    pub sidechain: bool,
    pub params: Params,
    pub latency: usize,
    pub ev: Events,
}

impl Node for Effect {
    fn inputs(&self) -> Vec<Port> {
        let mut p = vec![Port::new("audio", Kind::Stereo)];
        if self.sidechain {
            p.push(Port::new("sidechain", Kind::Stereo));
        }
        p.extend(param_ports(&self.params));
        p
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Stereo)]
    }
    fn latency(&self) -> usize {
        self.latency
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let sc = if self.sidechain { ins[1] } else { None };
        let params = &ins[1 + self.sidechain as usize..];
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

/// 入力 `in[0]`〜`in[N-1]` の和 (番号の順に 0 から足す。docs/node_graph.md 5.7)
pub(crate) struct Mixer {
    pub n: usize,
}

impl Node for Mixer {
    fn inputs(&self) -> Vec<Port> {
        (0..self.n)
            .map(|k| Port::new(format!("in[{k}]"), Kind::Stereo))
            .collect()
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Stereo)]
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let y = outs[0].value_mut();
        y.iter_mut().for_each(|y| y[..ch.n].fill(0.0));
        for x in ins.iter().flatten() {
            for (y, x) in y.iter_mut().zip(x.value()) {
                y[..ch.n]
                    .iter_mut()
                    .zip(&x[..ch.n])
                    .for_each(|(y, x)| *y += x);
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

/// 純粋な遅れ (エンジンが揃えのために辺に挟む)。曲頭からの `samples` の間は無音 (パラメータは値なし)
struct Lag {
    kind: Kind,
    /// チャンネルごとの輪
    ring: Vec<Vec<f32>>,
    at: usize,
}

impl Lag {
    fn new(kind: Kind, samples: usize) -> Lag {
        let ch = if kind == Kind::Stereo { 2 } else { 1 };
        // パラメータの値 (`[value]`) は「まだ値が無い」(NaN) で始める (受け手は譜面の値のまま)
        let init = if kind == Kind::Mono { f32::NAN } else { 0.0 };
        Lag {
            kind,
            ring: vec![vec![init; samples]; ch],
            at: 0,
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
            node: Box::new(node),
            ins: ins
                .iter()
                .map(|(p, r)| {
                    (
                        p.to_string(),
                        Ref {
                            node: r.node.clone(),
                            out: r.out.clone(),
                        },
                    )
                })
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
        assert_eq!(e, "配線が循環しています: a → b → c → a");
        let e = err(vec![
            def("s", Src, &[]),
            def("s", Src, &[]),
            def(
                "m",
                Mixer { n: 2 },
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
            "nodes[2] (m).in.in[0]: ノード 'x' がありません",
            "nodes[2] (m).in: ポート 'in[2]' はありません (ポート: in[0], in[1])",
            "nodes[3] (g).in.audio: 's' に出力 'pich' はありません (出力: audio, notes)",
            "nodes[3] (g).in.gain: 's' は値 [left, right]です (このポートは値 [value])",
            "nodes[4] (h).in.audio: 's' はイベントです (このポートは値 [left, right])",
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
                    Mixer { n: 2 },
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
        assert_eq!(g.wires("m"), [Some((n - 2, 0)), Some((n - 1, 0))]);
    }
}
