//! WASM のエフェクト・音源 (docs/plugins.md 4.1.26 と「WASM プラグインの書き方」)。ランタイムは wasmtime。
//!
//! 境界 (ABI) はゲスト側の糊 `ibgm_sdk::guest` の説明のとおり。インポートは与えない (WASI なし。ファイル・時刻・乱数に触れない)。
//! 1 つのエフェクト・音源ごとに WASM のインスタンス (`Store`) を 1 つ作る (状態は互いに見えない)。
//!
//! 失敗の扱い:
//! - 読み込み (コンパイル・マニフェスト・SDK の版・名前) の失敗はエラーの文にして返す (読み込み側が標準エラーと GUI の赤い行に出す)。
//! - 実行中のトラップ (パニック・範囲外のメモリ・時間切れ・メモリの上限) は、そのエフェクト・音源をその後ずっと無音にして、1 回だけ標準エラーに知らせる。
//! - 第三者のものだけ、1 回の呼び出しに時間の上限 (epoch。約 1 秒) を掛ける。組み込みは掛けない (掛けると遅くなるため)。
//! - メモリの上限はインスタンスごとに 64 MiB。

use ibgm_sdk::guest::{CREATED, MAX_EVENTS, decode_event, encode_event, encode_params, is_note};
use ibgm_sdk::{
    BlockEvent, BundleDesc, CTRL, Channels, Count, Ctx, Effect, EffectKind, Instrument,
    InstrumentKind, MAX_BLOCK, Node, NodeIo, NodeKind, Param, ParamDesc, ParamMap, PortDesc,
    PortType, SDK_VERSION, Slot, port_sizes,
};
use std::sync::{Arc, LazyLock};
use wasmtime::{
    Engine, InstancePre, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder, TypedFunc,
};

/// インスタンスごとのメモリの上限
const MAX_MEMORY: usize = 64 << 20;
/// io の大きさ (音声 4 本と出来事の欄。`ibgm_sdk::guest` の `Io`)
const IO_BYTES: usize = 4 * MAX_BLOCK * 4 + MAX_EVENTS * 32;
/// 第三者のものの 1 回の呼び出しの時間の上限 (epoch の刻み 10 ms × 100)
const DEADLINE_TICKS: u64 = 100;

fn engine(third_party: bool) -> &'static Engine {
    static BUILTIN: LazyLock<Engine> = LazyLock::new(Engine::default);
    static THIRD: LazyLock<Engine> = LazyLock::new(|| {
        let mut c = wasmtime::Config::new();
        c.epoch_interruption(true);
        let e = Engine::new(&c).expect("wasmtime の設定");
        let weak = e.weak();
        // 時間の上限の刻み (プロセスの終わりまで回る。第三者の WASM を読んだときだけ起動する)
        std::thread::Builder::new()
            .name("wasm-epoch".into())
            .spawn(move || {
                while let Some(e) = weak.upgrade() {
                    e.increment_epoch();
                    drop(e);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            })
            .expect("wasm-epoch のスレッド");
        e
    });
    if third_party { &THIRD } else { &BUILTIN }
}

/// 読み込んだ 1 つの WASM (種類はみなこれを共有する)
struct Plugin {
    pre: InstancePre<StoreLimits>,
    third_party: bool,
}

/// 読み込んだ WASM の種類
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Fx(&'static dyn EffectKind),
    Inst(&'static dyn InstrumentKind),
    Node(&'static dyn NodeKind),
    Bundle(&'static BundleDesc),
}

impl Kind {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Kind::Fx(k) => k.name(),
            Kind::Inst(k) => k.name(),
            Kind::Node(k) => k.name(),
            Kind::Bundle(b) => b.name,
        }
    }
}

/// マニフェストの種類の行
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Fx,
    Inst,
    Node,
    Bundle,
}

/// マニフェストの種類 1 つ (bundle の行は bundle のときだけ)
struct Entry {
    form: Form,
    name: String,
    params: Vec<ParamDesc>,
    inputs: Vec<PortDesc>,
    outputs: Vec<PortDesc>,
    nodes: Vec<(&'static str, &'static str)>,
    wires: Vec<(&'static str, &'static str)>,
    slots: Vec<Slot>,
    fast: Option<&'static str>,
    inst_seed: bool,
}

impl Entry {
    fn new(form: Form, name: &str) -> Entry {
        Entry {
            form,
            name: name.into(),
            params: vec![],
            inputs: vec![],
            outputs: vec![],
            nodes: vec![],
            wires: vec![],
            slots: vec![],
            fast: None,
            inst_seed: false,
        }
    }
}

/// 組み込みの音源で、登録簿には入れないもの (譜面の `type: synth` は本体が譜面の型から作る。docs/plugins.md 4.1.30)
pub(crate) const HIDDEN: &[&str] = &["synth", "drum"];

/// 組み込みの音源 (`plugins/builtin/{名前}/{名前}.wasm`。元のソースは plugins-src/builtin/{名前}/、`cargo xtask wasm` が作る)。
/// 見つからなければ main が起動時に止めるので、ここに来るのはテストだけ
fn builtin_inst(name: &str) -> &'static dyn InstrumentKind {
    crate::plugins::wasm_kinds()
        .iter()
        .find_map(|k| match k {
            Kind::Inst(i) if i.name() == name => Some(*i),
            _ => None,
        })
        .expect("組み込みの WASM の音源 (plugins/builtin/{名前}/)")
}

/// 組み込みの WASM のシンセ
pub(crate) fn synth() -> &'static dyn InstrumentKind {
    builtin_inst("synth")
}

/// 組み込みの WASM のドラム
pub(crate) fn drum() -> &'static dyn InstrumentKind {
    builtin_inst("drum")
}

/// WASM を読み、マニフェストの種類を返す。prefix (第三者の `作者名/プラグイン名/`) があれば、種類の名前はみな `prefix名前`
pub(crate) fn load(bytes: &[u8], prefix: Option<&str>) -> Result<Vec<Kind>, String> {
    let third_party = prefix.is_some();
    let engine = engine(third_party);
    let module = Module::new(engine, bytes).map_err(|e| format!("WASM を読めません: {e}"))?;
    if let Some(i) = module.imports().next() {
        return Err(format!(
            "インポート ({}::{}) は使えません (WASI も含め、本体は何も渡しません)",
            i.module(),
            i.name()
        ));
    }
    let pre = Linker::new(engine)
        .instantiate_pre(&module)
        .map_err(|e| e.to_string())?;
    let plugin = Arc::new(Plugin { pre, third_party });
    // 版を先に見る (版が違うと関数の形も違うことがあるので、`ibgm_init` とメモリだけで読む)
    let text = {
        let mut store = Store::new(
            engine,
            StoreLimitsBuilder::new().memory_size(MAX_MEMORY).build(),
        );
        store.limiter(|s| s);
        if third_party {
            store.set_epoch_deadline(DEADLINE_TICKS);
        }
        let i = plugin
            .pre
            .instantiate(&mut store)
            .map_err(|e| e.to_string())?;
        let mem = i
            .get_memory(&mut store, "memory")
            .ok_or("メモリ (memory) を公開していません")?;
        let init: TypedFunc<(), u64> = i
            .get_typed_func(&mut store, "ibgm_init")
            .map_err(|e| format!("ibgm_init: {e}"))?;
        let m = init.call(&mut store, ()).map_err(|e| e.to_string())?;
        let (p, n) = ((m >> 32) as usize, (m & 0xffff_ffff) as usize);
        mem.data(&store)
            .get(p..p + n)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .ok_or("文字列の位置がメモリの外です")?
    };
    let mut lines = text.lines().map(|l| l.split('\t').collect::<Vec<_>>());
    match lines.next().as_deref() {
        Some(["sdk", v]) if same_minor(v, SDK_VERSION) => {}
        Some(["sdk", v]) => {
            return Err(format!(
                "SDK の版 {v} は使えません (本体は {SDK_VERSION}。0.x の間は minor まで合わせる)"
            ));
        }
        Some(["error", e]) => return Err(format!("登録に失敗しました: {e}")),
        _ => return Err("マニフェストの頭が `sdk` ではありません".into()),
    }
    // 関数がそろっているか
    Rt::new(&plugin, "(読み込み)")?;
    let mut kinds: Vec<Entry> = vec![];
    for l in lines {
        let leak = |s: &str| -> &'static str { Box::leak(s.into()) };
        fn bundle<'a>(kinds: &'a mut [Entry], what: &str) -> Result<&'a mut Entry, String> {
            match kinds.last_mut() {
                Some(k) if k.form == Form::Bundle => Ok(k),
                _ => Err(format!("bundle の前に {what} があります")),
            }
        }
        match l.as_slice() {
            ["effect", name] => kinds.push(Entry::new(Form::Fx, name)),
            ["instrument", name] => kinds.push(Entry::new(Form::Inst, name)),
            ["node", name] => kinds.push(Entry::new(Form::Node, name)),
            ["bundle", name] => kinds.push(Entry::new(Form::Bundle, name)),
            ["bnode", id, k] => bundle(&mut kinds, "bnode")?.nodes.push((leak(id), leak(k))),
            ["bwire", to, from] => bundle(&mut kinds, "bwire")?
                .wires
                .push((leak(to), leak(from))),
            ["bslot", port, node] => bundle(&mut kinds, "bslot")?.slots.push(Slot {
                port: leak(port),
                node: leak(node),
            }),
            ["bfast", k] => bundle(&mut kinds, "bfast")?.fast = Some(leak(k)),
            ["binst"] => bundle(&mut kinds, "binst")?.inst_seed = true,
            [io @ ("in" | "out"), name, rest @ ..] => {
                let port = PortDesc {
                    name: leak(name),
                    ..port_line(name, rest)?
                };
                let Some(k) = kinds.last_mut() else {
                    return Err(format!("種類の前に {io} があります"));
                };
                // 単純な形 (Effect) は、ステレオの値 1 本かイベント 1 本の、番号 1 つの入力を 1 つまで (SDK の `EffectKind::inputs`)
                let simple = matches!(
                    port.ty,
                    PortType::Value {
                        channels: Channels::Stereo
                    } | PortType::Events
                ) && port.count == Count::Fixed(1)
                    && !port.required;
                match (k.form, *io) {
                    (Form::Node | Form::Bundle, "in") => k.inputs.push(port),
                    (Form::Node | Form::Bundle, _) => k.outputs.push(port),
                    (Form::Fx, "in") if k.inputs.is_empty() && simple => k.inputs.push(port),
                    _ => {
                        return Err(format!(
                            "'{}' の {io} '{name}' は単純な形の種類では使えません (エフェクトの入力のステレオの値 1 本かイベント 1 本を 1 つまで)",
                            k.name
                        ));
                    }
                }
            }
            ["param", name, ty, rest @ ..] => {
                let bad = || format!("パラメータ '{name}' の既定値が読めません");
                let v = rest.first().copied().unwrap_or("");
                let default = match *ty {
                    "num" => Param::Num(v.parse().map_err(|_| bad())?),
                    "int" => Param::Int(v.parse().map_err(|_| bad())?),
                    "bool" => Param::Bool(v.parse().map_err(|_| bad())?),
                    "text" => Param::Text(leak(v)),
                    "choice" => {
                        let all: Vec<&'static str> = rest[1..].iter().map(|s| leak(s)).collect();
                        if !all.contains(&v) {
                            return Err(bad());
                        }
                        Param::Choice(leak(v), Box::leak(all.into_boxed_slice()))
                    }
                    t => return Err(format!("パラメータの型 '{t}' は知りません")),
                };
                let Some(k) = kinds.last_mut() else {
                    return Err("種類の前に param があります".into());
                };
                k.params.push(ParamDesc {
                    name: leak(name),
                    default,
                });
            }
            _ => return Err(format!("マニフェストの行が読めません: {}", l.join(" "))),
        }
    }
    let mut out = vec![];
    // bundle は後で (中のノードの種類がこのファイルのものか、ノードを全部作ってから確かめる)
    let mut bundles = vec![];
    for (index, e) in kinds.into_iter().enumerate() {
        if let Some(p) = prefix
            && !e
                .name
                .strip_prefix(p)
                .is_some_and(crate::plugins::valid_part)
        {
            return Err(format!(
                "'{}' は名前が `{p}名前` (名前は英小文字・数字・_・-) ではありません",
                e.name
            ));
        }
        if e.form == Form::Bundle {
            bundles.push(e);
            continue;
        }
        let Entry {
            form,
            name,
            params,
            inputs,
            outputs,
            ..
        } = e;
        // ノードの出来事の欄 (MAX_EVENTS) に 1 ブロックの set・control が入る数のパラメータまで
        let nums = params
            .iter()
            .filter(|p| matches!(p.default, Param::Num(_)))
            .count();
        if form == Form::Node && (nums + 1) * (MAX_BLOCK / CTRL) > MAX_EVENTS {
            return Err(format!(
                "'{name}' の数値のパラメータは {} 個までにしてください",
                MAX_EVENTS / (MAX_BLOCK / CTRL) - 1
            ));
        }
        let k = WasmKind {
            name: Box::leak(name.into()),
            params: Box::leak(params.into_boxed_slice()),
            inputs: Box::leak(inputs.into_boxed_slice()),
            outputs: Box::leak(outputs.into_boxed_slice()),
            plugin: plugin.clone(),
            index: index as u32,
        };
        let k: &'static WasmKind = Box::leak(Box::new(k));
        out.push(match form {
            Form::Fx => Kind::Fx(k),
            Form::Inst => Kind::Inst(k),
            _ => Kind::Node(k),
        });
    }
    // bundle の中のノード・まとめたノードは、このファイルのノードの種類だけ
    let nodes: Vec<&dyn NodeKind> = out
        .iter()
        .filter_map(|k| match k {
            Kind::Node(n) => Some(*n),
            _ => None,
        })
        .collect();
    for e in bundles {
        let b = BundleDesc {
            name: Box::leak(e.name.into()),
            params: Box::leak(e.params.into_boxed_slice()),
            inputs: Box::leak(e.inputs.into_boxed_slice()),
            outputs: Box::leak(e.outputs.into_boxed_slice()),
            nodes: Box::leak(e.nodes.into_boxed_slice()),
            wires: Box::leak(e.wires.into_boxed_slice()),
            slots: Box::leak(e.slots.into_boxed_slice()),
            fast: e.fast,
            inst_seed: e.inst_seed,
        };
        b.check(&nodes)?;
        out.push(Kind::Bundle(Box::leak(Box::new(b))));
    }
    Ok(out)
}

/// マニフェストの `in`・`out` の行の残り (`<value2|value1|events> <番号の長さ|param:名前> [required]`)。名前は呼び出し側が付ける
fn port_line(name: &str, rest: &[&str]) -> Result<PortDesc, String> {
    let bad = || format!("ポート '{name}' の行が読めません: {}", rest.join(" "));
    let ty = match rest.first() {
        Some(&"value2") => PortType::Value {
            channels: Channels::Stereo,
        },
        Some(&"value1") => PortType::Value {
            channels: Channels::Mono,
        },
        Some(&"events") => PortType::Events,
        _ => return Err(bad()),
    };
    let count = match rest.get(1).map(|c| c.strip_prefix("param:")) {
        Some(Some(p)) => Count::Param(Box::leak(p.into())),
        Some(None) => Count::Fixed(rest[1].parse().map_err(|_| bad())?),
        None => return Err(bad()),
    };
    let required = match rest.get(2..) {
        Some([]) => false,
        Some(["required"]) => true,
        _ => return Err(bad()),
    };
    Ok(PortDesc {
        name: "",
        ty,
        count,
        required,
    })
}

/// "0.1.0" と "0.1.3" は同じ (0.x の間は minor の違いを破壊的変更とみなす。1.x からは major)
fn same_minor(a: &str, b: &str) -> bool {
    let key = |s: &str| {
        let v: Vec<&str> = s.split('.').collect();
        if v.first() == Some(&"0") {
            v.get(..2).map(|x| x.join("."))
        } else {
            v.first().map(|x| x.to_string())
        }
    };
    key(a).is_some() && key(a) == key(b)
}

struct WasmKind {
    name: &'static str,
    params: &'static [ParamDesc],
    inputs: &'static [PortDesc],
    outputs: &'static [PortDesc],
    plugin: Arc<Plugin>,
    /// マニフェストの並びの番号 (`ibgm_create` に渡す)
    index: u32,
}

impl WasmKind {
    fn create(&self, p: &ParamMap, sr: f32, seed: u32) -> Result<Rt, String> {
        let mut rt = Rt::new(&self.plugin, self.name)?;
        rt.manifest()?;
        rt.create(self.index, p, sr, seed)?;
        Ok(rt)
    }
}

impl EffectKind for WasmKind {
    fn name(&self) -> &str {
        self.name
    }
    fn params(&self) -> &[ParamDesc] {
        self.params
    }
    fn inputs(&self) -> &[PortDesc] {
        self.inputs
    }
    fn create(&self, p: &ParamMap, sr: f32) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(WasmKind::create(self, p, sr, 1)?))
    }
}

impl NodeKind for WasmKind {
    fn name(&self) -> &str {
        self.name
    }
    fn params(&self) -> &[ParamDesc] {
        self.params
    }
    fn inputs(&self) -> &[PortDesc] {
        self.inputs
    }
    fn outputs(&self) -> &[PortDesc] {
        self.outputs
    }
    fn create(&self, p: &ParamMap, sr: f32, seed: u32) -> Result<Box<dyn Node>, String> {
        let mut rt = WasmKind::create(self, p, sr, seed)?;
        let (cin, nein) = port_sizes(p, self.inputs)?;
        let (cout, _) = port_sizes(p, self.outputs)?;
        let at = rt.call(|f, s| f.node_io.call(s, ()))? as usize;
        let d = rt.mem.data(&rt.store);
        let word = |k: usize| {
            d.get(at + 4 * k..at + 4 * k + 4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
        };
        let ptrs = (0..4).map(word).collect::<Option<Vec<_>>>();
        let Some([vin, vout, ein, eout]) = ptrs.as_deref().map(|p| [p[0], p[1], p[2], p[3]]) else {
            return Err("ibgm_node_io の位置がメモリの外です".into());
        };
        let fits = |p: usize, bytes: usize| p + bytes <= d.len();
        let vb = MAX_BLOCK * 4;
        if at == 0
            || !(fits(vin, cin * vb)
                && fits(vout, cout * vb)
                && fits(ein, MAX_EVENTS * 32)
                && fits(eout, MAX_EVENTS * 32))
        {
            return Err("ibgm_node_io の置き場がメモリの外です".into());
        }
        rt.node = Some(NodeBufs {
            vin,
            vout,
            ein,
            eout,
            cin,
            cout,
            nein,
        });
        Ok(Box::new(rt))
    }
}

impl InstrumentKind for WasmKind {
    fn name(&self) -> &str {
        self.name
    }
    fn params(&self) -> &[ParamDesc] {
        self.params
    }
    fn create(&self, p: &ParamMap, sr: f32, seed: u32) -> Result<Box<dyn Instrument>, String> {
        Ok(Box::new(WasmKind::create(self, p, sr, seed)?))
    }
}

/// 1 つのインスタンス (実行時のエフェクト・音源 1 つ)
struct Rt {
    store: Store<StoreLimits>,
    mem: Memory,
    /// 入出力のバッファ (l, r, sc の l, sc の r。各 MAX_BLOCK) の位置
    io: usize,
    name: &'static str,
    third_party: bool,
    /// トラップしたら以後は無音
    dead: bool,
    /// 次の process・render に載せて送る control (呼び出しを減らす)
    pending: Option<Ctx>,
    /// `ibgm_create` が返した遅れ
    latency: u32,
    /// ノードの置き場 (ノードのときだけ)
    node: Option<NodeBufs>,
    f: Funcs,
}

/// ノードの置き場の位置 (ゲストのメモリ) と大きさ
struct NodeBufs {
    vin: usize,
    vout: usize,
    ein: usize,
    eout: usize,
    /// 値のチャンネルの数
    cin: usize,
    cout: usize,
    /// イベントの入力の口の数
    nein: usize,
}

/// `ibgm_create` の引数 (kind, sr, seed, pp, pn)
type CreateArgs = (u32, f32, u32, u32, u32);
/// `ibgm_process` の引数 (n, flags, sr, spb, beat, frame, cframe)
type ProcessArgs = (u32, u32, f32, f32, f64, u64, u64);
/// `ibgm_run` の引数 (n, flags, nev)
type RunArgs = (u32, u32, u32);

/// ゲストが公開する関数
struct Funcs {
    init: TypedFunc<(), u64>,
    alloc: TypedFunc<u32, u32>,
    create: TypedFunc<CreateArgs, u64>,
    set: TypedFunc<(u32, f32), ()>,
    control: TypedFunc<(f32, f32, f64, u64), ()>,
    process: TypedFunc<ProcessArgs, ()>,
    note_on: TypedFunc<(u32, f32, f32, u32, u32), ()>,
    note_off: TypedFunc<u32, ()>,
    render: TypedFunc<(u32, u32, f32, f32, f64, u64), ()>,
    run: TypedFunc<RunArgs, ()>,
    node_io: TypedFunc<(), u32>,
    node_run: TypedFunc<(u32, u32, u32), u32>,
}

impl Rt {
    fn new(p: &Plugin, name: &'static str) -> Result<Rt, String> {
        let limits = StoreLimitsBuilder::new().memory_size(MAX_MEMORY).build();
        let mut store = Store::new(p.pre.module().engine(), limits);
        store.limiter(|s| s);
        if p.third_party {
            store.set_epoch_deadline(DEADLINE_TICKS);
        }
        let i = p.pre.instantiate(&mut store).map_err(|e| e.to_string())?;
        let mem = i
            .get_memory(&mut store, "memory")
            .ok_or("メモリ (memory) を公開していません")?;
        macro_rules! f {
            ($n:literal) => {
                i.get_typed_func(&mut store, $n)
                    .map_err(|e| format!("{}: {e}", $n))?
            };
        }
        let io: TypedFunc<(), u32> = f!("ibgm_io");
        let f = Funcs {
            init: f!("ibgm_init"),
            alloc: f!("ibgm_alloc"),
            create: f!("ibgm_create"),
            set: f!("ibgm_set"),
            control: f!("ibgm_control"),
            process: f!("ibgm_process"),
            note_on: f!("ibgm_note_on"),
            note_off: f!("ibgm_note_off"),
            render: f!("ibgm_render"),
            run: f!("ibgm_run"),
            node_io: f!("ibgm_node_io"),
            node_run: f!("ibgm_node_run"),
        };
        let mut rt = Rt {
            f,
            store,
            mem,
            io: 0,
            name,
            third_party: p.third_party,
            dead: false,
            pending: None,
            latency: 0,
            node: None,
        };
        rt.io = rt.call(|_, s| io.call(s, ()))? as usize;
        if rt.io + IO_BYTES > rt.mem.data_size(&rt.store) {
            return Err("ibgm_io の位置がメモリの外です".into());
        }
        Ok(rt)
    }

    /// 呼び出し (第三者は時間の上限を掛け直す)。トラップはエラーの文に
    fn call<T>(
        &mut self,
        f: impl FnOnce(&Funcs, &mut Store<StoreLimits>) -> wasmtime::Result<T>,
    ) -> Result<T, String> {
        if self.third_party {
            self.store.set_epoch_deadline(DEADLINE_TICKS);
        }
        f(&self.f, &mut self.store).map_err(|e| match e.downcast_ref::<wasmtime::Trap>() {
            // バックトレースは長いので、トラップの種類だけ (1 行)
            Some(t) => t.to_string(),
            None => format!("{e:#}"),
        })
    }

    /// 実行中の呼び出し。トラップしたら以後は無音にして 1 回だけ知らせる
    fn exec<T>(
        &mut self,
        f: impl FnOnce(&Funcs, &mut Store<StoreLimits>) -> wasmtime::Result<T>,
    ) -> bool {
        self.exec_val(f).is_some()
    }

    /// [`Rt::exec`] の、返り値を受け取る形
    fn exec_val<T>(
        &mut self,
        f: impl FnOnce(&Funcs, &mut Store<StoreLimits>) -> wasmtime::Result<T>,
    ) -> Option<T> {
        if self.dead {
            return None;
        }
        match self.call(f) {
            Ok(v) => Some(v),
            Err(e) => {
                self.dead = true;
                eprintln!(
                    "WASM の '{}' が止まりました ({e})。以後は無音にします",
                    self.name
                );
                None
            }
        }
    }

    /// ゲストのメモリの (ptr << 32 | len) の文字列
    fn string(&self, packed: u64) -> Result<String, String> {
        let (p, n) = ((packed >> 32) as usize, (packed & 0xffff_ffff) as usize);
        self.mem
            .data(&self.store)
            .get(p..p + n)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .ok_or_else(|| "文字列の位置がメモリの外です".into())
    }

    fn manifest(&mut self) -> Result<String, String> {
        let m = self.call(|f, s| f.init.call(s, ()))?;
        self.string(m)
    }

    /// ゲストに確保させたバッファに書く
    fn put(&mut self, b: &[u8]) -> Result<u32, String> {
        let p = self.call(|f, s| f.alloc.call(s, b.len() as u32))?;
        self.mem
            .data_mut(&mut self.store)
            .get_mut(p as usize..p as usize + b.len())
            .ok_or("ibgm_alloc の位置がメモリの外です")?
            .copy_from_slice(b);
        Ok(p)
    }

    fn create(&mut self, index: u32, p: &ParamMap, sr: f32, seed: u32) -> Result<(), String> {
        let pb = encode_params(p);
        let pp = self.put(&pb)?;
        let pn = pb.len() as u32;
        match self.call(|f, s| f.create.call(s, (index, sr, seed, pp, pn)))? {
            r if r & CREATED != 0 => {
                self.latency = r as u32;
                Ok(())
            }
            e => Err(self.string(e)?),
        }
    }

    fn note(&mut self, e: &BlockEvent) {
        self.flush();
        match *e {
            BlockEvent::NoteOn {
                id,
                midi,
                vel,
                legato,
                len,
            } => {
                let m = midi.unwrap_or(f32::NAN);
                self.exec(|f, s| f.note_on.call(s, (id, m, vel, legato as u32, len)));
            }
            BlockEvent::NoteOff(id) => {
                self.exec(|f, s| f.note_off.call(s, id));
            }
            _ => {}
        }
    }

    /// l・r (と sc) を io に書く
    fn write_io(&mut self, bufs: &[&[f32]]) {
        self.write_at(self.io, bufs);
    }

    /// 列を base から `MAX_BLOCK` ごとに書く
    fn write_at(&mut self, base: usize, bufs: &[&[f32]]) {
        let d = self.mem.data_mut(&mut self.store);
        for (k, b) in bufs.iter().enumerate() {
            let at = base + k * MAX_BLOCK * 4;
            for (dst, x) in d[at..at + b.len() * 4]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(*b)
            {
                dst.copy_from_slice(&x.to_le_bytes());
            }
        }
    }

    fn read_io(&self, l: &mut [f32], r: &mut [f32]) {
        let d = self.mem.data(&self.store);
        for (k, b) in [l, r].into_iter().enumerate() {
            let at = self.io + k * MAX_BLOCK * 4;
            for (x, src) in b.iter_mut().zip(d[at..].as_chunks::<4>().0) {
                *x = f32::from_le_bytes(*src);
            }
        }
    }

    /// 載せ損ねた control を先に送る (control の後の set・ノートは、control の後に届かないといけない)
    fn flush(&mut self) {
        if let Some(c) = self.pending.take() {
            self.exec(|f, s| f.control.call(s, (c.sr, c.spb, c.beat, c.frame)));
        }
    }

    /// flags の「先に control」と、その Ctx の frame
    fn take_ctl(&mut self) -> (u32, u64) {
        self.pending.take().map_or((0, 0), |c| (2, c.frame))
    }

    fn set_param(&mut self, index: usize, v: f32) {
        self.flush();
        self.exec(|f, s| f.set.call(s, (index as u32, v)));
    }

    /// 出来事を at から書く (8 語目を slot にするなら Some)。書いた数
    fn write_events<'e>(
        &mut self,
        at: usize,
        ev: impl Iterator<Item = (&'e (u32, BlockEvent), Option<u32>)>,
    ) -> u32 {
        let d = &mut self.mem.data_mut(&mut self.store)[at..at + MAX_EVENTS * 32];
        let mut k = 0;
        for (w, ((t, e), slot)) in d.as_chunks_mut::<32>().0.iter_mut().zip(ev) {
            let mut x = encode_event(*t, e);
            if let Some(s) = slot {
                x[7] = s;
            }
            for (b, x) in w.as_chunks_mut::<4>().0.iter_mut().zip(x) {
                *b = x.to_le_bytes();
            }
            k += 1;
        }
        k
    }

    /// 出来事を挟んだブロックを 1 回の呼び出し (`ibgm_run`) で。input なら l・r (と sc) を io に書く (音源は書かない)。
    /// 出来事が欄に入らなければ何もせず false (呼び出し側が分けて呼ぶ)
    fn run_block(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
        input: bool,
        sc: Option<[&[f32]; 2]>,
        ev: &[(u32, BlockEvent)],
    ) -> bool {
        if ev.len() > MAX_EVENTS {
            return false;
        }
        self.flush();
        let n = l.len().min(MAX_BLOCK);
        match (input, sc) {
            (true, Some([a, b])) => self.write_io(&[&l[..n], &r[..n], a, b]),
            (true, None) => self.write_io(&[&l[..n], &r[..n]]),
            _ => {}
        }
        self.write_events(
            self.io + 4 * MAX_BLOCK * 4,
            ev.iter().zip(std::iter::repeat(None)),
        );
        let (n, sc) = (n as u32, sc.is_some() as u32);
        if self.exec(|f, s| f.run.call(s, (n, sc, ev.len() as u32))) {
            self.read_io(l, r);
        } else {
            l.fill(0.0);
            r.fill(0.0);
        }
        true
    }
}

impl Effect for Rt {
    fn set(&mut self, index: usize, v: f32) {
        self.set_param(index, v);
    }
    fn event(&mut self, e: &BlockEvent) {
        self.note(e);
    }
    fn latency(&self) -> u32 {
        self.latency
    }
    fn control(&mut self, c: &Ctx) {
        self.flush();
        self.pending = Some(*c);
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], sc: Option<[&[f32]; 2]>, c: &Ctx) {
        let n = l.len().min(MAX_BLOCK);
        match sc {
            Some([a, b]) => self.write_io(&[&l[..n], &r[..n], a, b]),
            None => self.write_io(&[&l[..n], &r[..n]]),
        }
        // 載せて送れるのは Ctx が frame 以外同じときだけ (本体の描画はいつもそう)
        if self
            .pending
            .is_some_and(|p| (p.sr, p.spb, p.beat) != (c.sr, c.spb, c.beat))
        {
            self.flush();
        }
        let (flags, cf) = self.take_ctl();
        let flags = flags | sc.is_some() as u32;
        if self.exec(|f, s| {
            f.process
                .call(s, (n as u32, flags, c.sr, c.spb, c.beat, c.frame, cf))
        }) {
            self.read_io(l, r);
        } else {
            l.fill(0.0);
            r.fill(0.0);
        }
    }
    fn run(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
        sc: Option<[&[f32]; 2]>,
        ev: &[(u32, BlockEvent)],
    ) {
        if !self.run_block(l, r, true, sc, ev) {
            ibgm_sdk::run_effect(self, l, r, sc, ev);
        }
    }
}

impl Instrument for Rt {
    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool, len: u32) {
        self.note(&BlockEvent::NoteOn {
            id,
            midi,
            vel,
            legato,
            len,
        });
    }
    fn note_off(&mut self, id: u32) {
        self.note(&BlockEvent::NoteOff(id));
    }
    fn latency(&self) -> u32 {
        self.latency
    }
    fn set(&mut self, index: usize, v: f32) {
        self.set_param(index, v);
    }
    fn control(&mut self, c: &Ctx) {
        self.flush();
        self.pending = Some(*c);
    }
    fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(MAX_BLOCK);
        // 音源の render は Ctx を受けないので、control の Ctx をそのまま送る
        let c = self.pending.unwrap_or(Ctx {
            sr: 0.0,
            spb: 0.0,
            beat: 0.0,
            frame: 0,
        });
        let (flags, cf) = self.take_ctl();
        if self.exec(|f, s| f.render.call(s, (n as u32, flags, c.sr, c.spb, c.beat, cf))) {
            self.read_io(l, r);
        } else {
            l.fill(0.0);
            r.fill(0.0);
        }
    }
    fn run(&mut self, l: &mut [f32], r: &mut [f32], ev: &[(u32, BlockEvent)]) {
        if !self.run_block(l, r, false, None, ev) {
            ibgm_sdk::run_instrument(self, l, r, ev);
        }
    }
}

impl Node for Rt {
    fn set(&mut self, index: usize, v: f32) {
        self.set_param(index, v);
    }
    fn latency(&self) -> u32 {
        self.latency
    }
    fn run(&mut self, io: &mut NodeIo, ev: &[(u32, BlockEvent)]) {
        let b = self.node.as_ref().expect("ノードとして作った");
        let (vin, vout, ein, eout) = (b.vin, b.vout, b.ein, b.eout);
        let (cin, cout, nein) = (b.cin, b.cout, b.nein);
        let n = io.n.min(MAX_BLOCK);
        assert!(io.ins.len() == cin && io.outs.len() == cout && io.ev_in.len() == nein);
        self.flush();
        self.write_at(vin, io.ins);
        // set・control は欄に入る数 (読み込みでパラメータの数を確かめてある)
        let nev = self.write_events(
            self.io + 4 * MAX_BLOCK * 4,
            ev.iter().zip(std::iter::repeat(None)),
        );
        // ponytail: 入力のイベントは 1 ブロックで MAX_EVENTS まで (超えた分は捨てる)
        let ins = io.ev_in.iter().enumerate().flat_map(|(k, v)| {
            v.iter()
                .filter(|e| is_note(&e.1))
                .map(move |e| (e, Some(k as u32)))
        });
        let nin = self.write_events(ein, ins);
        let args = (n as u32, nev, nin);
        let Some(nout) = self.exec_val(|f, s| f.node_run.call(s, args)) else {
            io.outs.iter_mut().for_each(|o| o.fill(0.0));
            return;
        };
        let d = self.mem.data(&self.store);
        for (k, o) in io.outs.iter_mut().enumerate() {
            let at = vout + k * MAX_BLOCK * 4;
            for (x, src) in o[..n].iter_mut().zip(d[at..].as_chunks::<4>().0) {
                *x = f32::from_le_bytes(*src);
            }
        }
        let words = d[eout..eout + MAX_EVENTS * 32].as_chunks::<4>().0;
        for w in words.chunks(8).take(nout as usize) {
            let w: [u32; 8] = std::array::from_fn(|i| u32::from_le_bytes(w[i]));
            if let (Some(e), Some(v)) = (decode_event(&w), io.ev_out.get_mut(w[7] as usize))
                && is_note(&e.1)
            {
                v.push(e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::{CTRL, Value};

    const GAIN: &[u8] = include_bytes!("../../../examples/plugins/example/basic/gain.wasm");

    fn fx(k: &Kind) -> &'static dyn EffectKind {
        match *k {
            Kind::Fx(f) => f,
            _ => panic!("エフェクトでない"),
        }
    }

    /// 32 サンプルずつ control と process を呼ぶ
    fn run(e: &mut dyn Effect, x: &[f32]) -> Vec<f32> {
        let (mut l, mut r) = (x.to_vec(), x.to_vec());
        for (i, (bl, br)) in l.chunks_mut(CTRL).zip(r.chunks_mut(CTRL)).enumerate() {
            let c = Ctx {
                sr: 48_000.0,
                spb: 24_000.0,
                beat: i as f64 * CTRL as f64 / 24_000.0,
                frame: (i * CTRL) as u64,
            };
            e.control(&c);
            e.process(bl, br, None, &c);
        }
        assert_eq!(l, r);
        l
    }

    fn tone() -> Vec<f32> {
        (0..4800).map(|i| (i as f32 * 0.05).sin() * 0.5).collect()
    }

    /// 組み込みの WASM のマニフェストが、ネイティブの種類と同じ名前・パラメータ・入力ポートを持つ (譜面の綴りと書き出しが変わらない)
    #[test]
    fn wasm_builtin_manifest_matches_native() {
        let w = crate::plugins::wasm_kinds();
        for k in crate::fx::NATIVE {
            let x = fx(w.iter().find(|x| x.name() == k.name()).unwrap());
            assert_eq!(x.params(), k.params(), "{}", k.name());
            assert_eq!(x.inputs(), k.inputs(), "{}", k.name());
        }
        for n in ["hardclip", "fm4"] {
            assert!(w.iter().any(|k| k.name() == n), "{n}");
        }
        assert_eq!(synth().params(), inst_synth::SYNTH.params());
        assert_eq!(drum().params(), inst_drum::DRUM.params());
    }

    /// 組み込みの音源 (シンセは 0.5 秒ごとに 4 音の和音を 0.4 秒、ドラムは 1/8 秒ごとに 1 打) を secs 秒描く
    /// (256 ずつ run。制御ブロックごとに Control)。(L・R の和の列, 描画の時間 ms / 音声 1 秒)
    fn play(k: &dyn InstrumentKind, m: &ParamMap, drum: bool, secs: usize) -> (Vec<f32>, f64) {
        let mut inst = k.create(m, 48_000.0, 7).unwrap();
        let total = secs * 48_000;
        let chords = [[48.0, 55.0, 60.0, 64.0], [45.0, 52.0, 57.0, 60.0]];
        let (mut out, mut l, mut r) = (
            Vec::with_capacity(total),
            [0f32; MAX_BLOCK],
            [0f32; MAX_BLOCK],
        );
        let on = |id, midi, len| BlockEvent::NoteOn {
            id,
            midi,
            vel: 0.8,
            legato: false,
            len,
        };
        let t0 = std::time::Instant::now();
        for b in 0..total / MAX_BLOCK {
            let mut ev = vec![];
            for j in 0..MAX_BLOCK / CTRL {
                let f = b * MAX_BLOCK + j * CTRL;
                let at = (j * CTRL) as u32;
                ev.push((
                    at,
                    BlockEvent::Control(Ctx {
                        sr: 48_000.0,
                        spb: 24_000.0,
                        beat: f as f64 / 24_000.0,
                        frame: f as u64,
                    }),
                ));
                if drum {
                    if f % 6_000 == 96 {
                        ev.push((at, on((f / 6_000) as u32, None, 6_000)));
                    }
                    continue;
                }
                let (k2, pos) = (f / 24_000, f % 24_000);
                for (n, midi) in chords[k2 % 2].iter().enumerate() {
                    let id = (k2 * 4 + n) as u32;
                    if pos == 96 {
                        ev.push((at, on(id, Some(*midi), 19_200)));
                    } else if pos == 96 + 19_200 {
                        ev.push((at, BlockEvent::NoteOff(id)));
                    }
                }
            }
            inst.run(&mut l, &mut r, &ev);
            out.extend(l.iter().zip(&r).map(|(a, b)| a + b));
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / secs as f64;
        (out, ms)
    }

    /// 計測と比べる音源: (名前, WASM の種類, ネイティブの種類, パラメータ, ドラムか)
    fn cases() -> Vec<(
        String,
        &'static dyn InstrumentKind,
        &'static dyn InstrumentKind,
        ParamMap,
        bool,
    )> {
        use crate::synth::{DrumKind as D, DrumKit as K, DrumParams, Preset as P};
        let mut v = vec![];
        for p in [
            P::Supersaw,
            P::Reese,
            P::SubBass,
            P::WarmPad,
            P::Pluck,
            P::FmEpiano,
            P::KsPluck,
            P::ChipSquare,
        ] {
            let m = crate::synth::synth_map(&crate::synth::Preset::base(Some(p))).unwrap();
            v.push((format!("{p:?}"), synth(), &inst_synth::SYNTH as _, m, false));
        }
        for (kit, kind) in [
            (K::House, D::Kick),
            (K::House, D::Snare),
            (K::House, D::Clap),
            (K::House, D::Hat),
            (K::Techno, D::Ride),
            (K::Bigroom, D::Crash),
            (K::Chip, D::Kick),
        ] {
            let p = DrumParams {
                kind,
                kit,
                ..Default::default()
            };
            let m = crate::synth::drum_map(&p, &kit.def());
            v.push((
                format!("drum {} {kind:?}", kit.name()),
                drum(),
                &inst_drum::DRUM as _,
                m,
                true,
            ));
        }
        v
    }

    /// WASM のシンセ・ドラムはネイティブ (plugins-src/builtin/synth・drum) とほぼ同じ音 (数学関数の実装の違いの分だけずれてよい)
    #[test]
    fn wasm_synth_close_to_native() {
        for (name, w, n, m, drum) in cases() {
            let (a, _) = play(w, &m, drum, 2);
            let (b, _) = play(n, &m, drum, 2);
            assert!(a.iter().any(|v| v.abs() > 0.05), "{name}");
            let d = a
                .iter()
                .zip(&b)
                .map(|(x, y)| (x - y).abs())
                .fold(0f32, f32::max);
            assert!(d < 1e-3, "{name}: {d}");
        }
    }

    /// 計測用 (`cargo test --release -p ibgm-core -- --ignored --nocapture synth_speed`): ネイティブと WASM の ms / 音声 1 秒
    #[test]
    #[ignore]
    fn synth_speed() {
        println!("| 音源 | ネイティブ | WASM | WASM / ネイティブ | 最大差 |");
        for (name, w, n, m, drum) in cases() {
            let best = |k: &dyn InstrumentKind| {
                let mut r = play(k, &m, drum, 20);
                for _ in 0..2 {
                    let x = play(k, &m, drum, 20);
                    if x.1 < r.1 {
                        r = x;
                    }
                }
                r
            };
            let (a, wa) = best(w);
            let (b, na) = best(n);
            let d = a
                .iter()
                .zip(&b)
                .map(|(x, y)| (x - y).abs())
                .fold(0f32, f32::max);
            println!("| {name} | {na:.2} | {wa:.2} | {:.2}x | {d:.1e} |", wa / na);
        }
    }

    /// 組み込みと見本の WASM が材料のソースから作り直してある (`.wasm` ごとに、横の `.src` に `cargo xtask wasm` が書いたハッシュと、
    /// 今のソースのハッシュが同じ)。計算の中身の変更も捕まえる
    #[test]
    fn wasm_builtin_matches_source() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut stale = vec![];
        for (_, wasm, src) in xtask::wasm_files(&root).unwrap() {
            let h = xtask::src_hash(&root, &src).unwrap();
            let saved =
                std::fs::read_to_string(root.join(xtask::src_file(&wasm))).unwrap_or_default();
            if saved.trim() != h {
                stale.push(format!("{wasm} (材料: {})", src.join("・")));
            }
        }
        assert!(
            stale.is_empty(),
            "WASM の材料が変わっています。cargo xtask wasm を流して作り直したものをコミットしてください:\n{}",
            stale.join("\n")
        );
    }

    /// 256 ずつ run で (制御ブロックごとに mid_freq の set と control)。many なら出来事を欄 (MAX_EVENTS) より多くして、
    /// 分けて呼ぶ道を通す
    fn run256(e: &mut dyn Effect, x: &[f32], many: bool) -> Vec<f32> {
        let (mut l, mut r) = (x.to_vec(), x.to_vec());
        for (b, (bl, br)) in l
            .chunks_mut(MAX_BLOCK)
            .zip(r.chunks_mut(MAX_BLOCK))
            .enumerate()
        {
            let mut ev = vec![];
            for j in 0..bl.len().div_ceil(CTRL) {
                let (at, frame) = ((j * CTRL) as u32, (b * MAX_BLOCK + j * CTRL) as u64);
                for _ in 0..if many { 140 } else { 1 } {
                    ev.push((at, BlockEvent::Set(4, 300.0 + frame as f32 * 0.1)));
                }
                let ctx = Ctx {
                    sr: 48_000.0,
                    spb: 24_000.0,
                    beat: frame as f64 / 24_000.0,
                    frame,
                };
                ev.push((at, BlockEvent::Control(ctx)));
            }
            assert_eq!(ev.len() > MAX_EVENTS, many && bl.len() == MAX_BLOCK);
            e.run(bl, br, None, &ev);
        }
        assert_eq!(l, r);
        l
    }

    /// WASM の eq はネイティブとほぼ同じ音 (数学関数の実装の違いの分だけずれてよい)。
    /// 32 ずつの control・process でも、256 ずつの run (オートメーションあり、出来事が欄に入らないときも) でも
    #[test]
    fn wasm_eq_close_to_native() {
        let w = crate::plugins::wasm_kinds();
        let k = fx(w.iter().find(|k| k.name() == "eq").unwrap());
        let mut p = ParamMap::defaults(k.params());
        p.0[1].1 = Value::Num(-6.0);
        p.0[10].1 = Value::Num(300.0);
        let native = crate::fx::NATIVE.iter().find(|k| k.name() == "eq").unwrap();
        let close = |a: &[f32], b: &[f32]| {
            assert!(a.iter().any(|v| v.abs() > 0.1));
            let d = a
                .iter()
                .zip(b)
                .map(|(x, y)| (x - y).abs())
                .fold(0f32, f32::max);
            assert!(d < 1e-4, "{d}");
        };
        let a = run(&mut *k.create(&p, 48_000.0).unwrap(), &tone());
        let b = run(&mut *native.create(&p, 48_000.0).unwrap(), &tone());
        close(&a, &b);
        for many in [false, true] {
            let a = run256(&mut *k.create(&p, 48_000.0).unwrap(), &tone(), many);
            let b = run256(&mut *native.create(&p, 48_000.0).unwrap(), &tone(), many);
            close(&a, &b);
        }
    }

    #[test]
    fn wasm_third_party_loads_and_runs() {
        let w = load(GAIN, Some("example/basic/")).unwrap();
        let k = fx(&w[0]);
        assert_eq!(k.name(), "example/basic/gain");
        let mut p = ParamMap::defaults(k.params());
        p.0[0].1 = Value::Num(0.5);
        let y = run(&mut *k.create(&p, 48_000.0).unwrap(), &tone());
        for (a, b) in tone().iter().zip(&y) {
            assert_eq!(a * 0.5, *b);
        }
        // オートメーション (set) が届く
        let mut e = k.create(&p, 48_000.0).unwrap();
        e.set(0, 2.0);
        assert_eq!(run(&mut *e, &[0.25; 40]), vec![0.5; 40]);
    }

    /// 見本のノード (`example/basic/split`): 番号の長さをパラメータで決め、set・control をブロックの途中で受ける
    #[test]
    fn wasm_node_runs() {
        let w = load(GAIN, Some("example/basic/")).unwrap();
        let Some(Kind::Node(k)) = w.into_iter().find(|k| k.name() == "example/basic/split") else {
            panic!("split が無い")
        };
        assert_eq!(k.outputs()[1].count, Count::Param("copies"));
        let mut p = ParamMap::defaults(k.params());
        p.0[1].1 = Value::Int(3);
        let mut x = k.create(&p, 48_000.0, 1).unwrap();
        let l: Vec<f32> = (0..64).map(|i| i as f32 * 0.01).collect();
        let r = vec![0.5; 64];
        // [mid, copy[0] の left・right, copy[1] の …, copy[2] の …]
        let mut outs = vec![vec![0f32; 64]; 7];
        let ev = [
            (0, BlockEvent::Control(Ctx::default())),
            (32, BlockEvent::Set(0, 0.5)),
            (32, BlockEvent::Control(Ctx::default())),
        ];
        {
            let mut o: Vec<&mut [f32]> = outs.iter_mut().map(|v| &mut v[..]).collect();
            let mut io = NodeIo {
                n: 64,
                ins: &[&l[..], &r[..]],
                outs: &mut o,
                ev_in: &[],
                ev_out: &mut [],
            };
            x.run(&mut io, &ev);
        }
        assert_eq!(outs[0][10], (l[10] + 0.5) * 0.5);
        assert_eq!(outs[5][10], l[10] * 3.0);
        assert_eq!((outs[5][40], outs[6][40]), (l[40] * 1.5, 0.5 * 1.5));
        // 番号の長さの外はエラー
        p.0[1].1 = Value::Int(0);
        assert!(k.create(&p, 48_000.0, 1).is_err());
    }

    /// 古い版の SDK で作った WASM は、版のエラーで読まない (見本のマニフェストの版の文字だけを書き換えたもので)
    #[test]
    fn wasm_rejects_old_sdk() {
        let (now, old) = (SDK_VERSION.as_bytes(), b"0.2.0");
        let at: Vec<usize> = (0..GAIN.len() - now.len())
            .filter(|&i| &GAIN[i..i + now.len()] == now)
            .collect();
        assert_eq!(at.len(), 1, "版の文字はちょうど 1 か所");
        let mut w = GAIN.to_vec();
        w[at[0]..at[0] + old.len()].copy_from_slice(old);
        let e = load(&w, Some("example/basic/")).err().unwrap();
        assert!(e.contains("SDK の版 0.2.0 は使えません"), "{e}");
    }

    #[test]
    fn wasm_rejects_bad_modules() {
        // 名前がフォルダの作者・プラグインと合わない
        let e = load(GAIN, Some("other/pk/")).err().unwrap();
        assert!(e.contains("example/basic/gain"), "{e}");
        // WASM でない
        assert!(load(b"not wasm", Some("me/pk/")).is_err());
        // 組み込み (接頭辞なしの名前) を第三者として読むと拒否
        let builtin = include_bytes!("../../../plugins/builtin/eq/eq.wasm");
        assert!(load(builtin, Some("me/pk/")).is_err());
        assert!(
            same_minor("0.1.0", "0.1.7")
                && !same_minor("0.2.0", "0.1.0")
                && same_minor("1.2.0", "1.0.0")
        );
    }

    /// トラップ (パニック・時間切れ) したら、以後は無音
    #[test]
    fn wasm_trap_silences() {
        let w = load(GAIN, Some("example/basic/")).unwrap();
        let k = fx(&w[0]);
        for fail in ["panic", "hang"] {
            let mut p = ParamMap::defaults(k.params());
            p.0[1].1 = Value::Text(fail.into());
            let t = std::time::Instant::now();
            // 作ったのと別のスレッドで動かしても (描画のワーカー) トラップを受け止める
            let mut e = k.create(&p, 48_000.0).unwrap();
            let y = std::thread::scope(|s| s.spawn(|| run(&mut *e, &tone())).join().unwrap());
            assert!(y.iter().all(|v| *v == 0.0), "{fail}");
            // 時間切れは 1 回だけ待つ (以後は呼ばない)
            assert!(t.elapsed().as_secs() < 10, "{fail}");
        }
    }
}
