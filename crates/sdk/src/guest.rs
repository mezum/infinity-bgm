//! WASM プラグインのゲスト側の糊 (docs/plugins.md 「WASM プラグインの書き方」)。プラグインのクレートは
//! `ibgm_sdk::export_plugin!(register);` と書くだけで、`register` が登録した種類 (エフェクト・音源) を本体から呼べる形で公開する。
//!
//! 境界 (ABI。インポートは無し、関数は全部ゲストが公開する):
//! - `ibgm_init() -> u64`: 登録簿を作り、マニフェスト (下) の (ptr << 32 | len) を返す
//! - `ibgm_alloc(n) -> ptr`: 本体が書くバッファ (パラメータ・トリガー) を確保する
//! - `ibgm_create(kind, sr, seed, pp, pn) -> u64`: 種類の番号 (マニフェストの並び) の実行時のものを作る。
//!   パラメータは `params()` の並びで (`pp`, `pn` バイト。符号化は [`decode_params`])。
//!   成功は `CREATED | 遅れ` (遅れはサンプル数。[`CREATED`])、失敗はエラー文の (ptr << 32 | len)
//! - `ibgm_io() -> ptr`: 入出力のバッファ `[f32; 4 * MAX_BLOCK]` (l, r, sc の l, sc の r) と、その後ろに出来事の欄
//!   `[[u32; 8]; MAX_EVENTS]` (符号化は [`encode_event`])
//! - `ibgm_run(n, flags, nev)`: 本体の描画はこれだけを呼ぶ。出来事の欄の nev 個を挟みながら n サンプルを
//!   `Effect::run` (io の l・r をその場で) か `Instrument::run` (io の l・r に書く) に渡す。flags の 1 = sc あり。
//!   エフェクトのイベントの入力ポート (`triggers`) の出来事も、同じ欄に `NoteOn`・`NoteOff` で入る
//! - `ibgm_set(i, v)`・`ibgm_control(sr, spb, beat, frame)`
//! - エフェクト: `ibgm_process(n, flags, sr, spb, beat, frame, cframe)` (io の l・r をその場で)
//! - `ibgm_note_on(id, midi (NaN なら None), vel, legato, len)`・`ibgm_note_off(id)` (エフェクトは `Effect::event` に渡す)
//! - 音源:
//!   `ibgm_render(n, flags, sr, spb, beat, cframe)` (io の l・r に書く)
//! - ノード (`NodeKind`): `ibgm_node_io() -> ptr` は `create` の後の置き場の位置 `[u32; 4]` = [値の入力, 値の出力,
//!   イベントの入力, イベントの出力]。値はポート × 番号 × チャンネルごとに `MAX_BLOCK` 個の f32、イベントはどちらも
//!   `[[u32; 8]; MAX_EVENTS]` (8 語目がポート × 番号の通し番号。ノートオン・オフだけで、ほかは捨てる)。`ibgm_node_run(n, nev, nin) -> nout` は io の出来事の欄の
//!   nev 個 (`Set`・`Control`) と入力のイベント nin 個で n サンプルを `Node::run` に渡し、出力のイベントの数を返す
//! - flags: 1 = sc あり、2 = 先に `control` を呼ぶ (その Ctx の frame は cframe)。呼び出しの回数を半分にするため、
//!   本体は `control` を次の `process`・`render` に載せて送る
//!
//! 1 つの WASM のインスタンスが持つ実行時のものは 1 つだけ (本体はエフェクト・音源ごとにインスタンスを作る)。
//!
//! マニフェスト (UTF-8、1 行 1 項目、タブ区切り):
//! `sdk <版>` / `effect <名前>` / `instrument <名前>` / `node <名前>` /
//! `param <名前> <num|int|bool|text|choice> <既定値> [<選択肢>…]` / `in <名前> <value2|value1|events> <番号の長さ|param:名前> [required]`
//! / `out <名前> …` (param・in・out は直前の種類のもの。effect の in は `audio`・数値のパラメータのほかの入力ポート。out は node・bundle だけ)
//! / `bundle <名前>` (種類の番号を取らない。`param`・`in`・`out` と、`bnode <中のID> <種類>`・`bwire <つなぐ先> <相手>`・
//! `bslot <ポート> <中のID>`・`bfast <種類>`・`binst` (音源として数える) が続く。[`crate::BundleDesc`])

use crate::{
    BlockEvent, Channels, Count, Ctx, Effect, Instrument, MAX_BLOCK, Node, NodeIo, Param,
    ParamDesc, ParamMap, PortDesc, PortType, Registry, Value, port_sizes,
};
use std::cell::UnsafeCell;

enum Rt {
    Fx(Box<dyn Effect>),
    Inst(Box<dyn Instrument>),
    Node(Box<NodeRt>),
}

/// ノードと、本体とやりとりする置き場
struct NodeRt {
    node: Box<dyn Node>,
    /// 値の入力・出力 (チャンネルごとに `MAX_BLOCK`)
    vin: Vec<f32>,
    vout: Vec<f32>,
    /// イベントの入力・出力の欄 (`MAX_EVENTS`)
    ein: Vec<[u32; 8]>,
    eout: Vec<[u32; 8]>,
    /// イベントの入力・出力の口の数
    nein: usize,
    neout: usize,
    /// [`NodeRt`] の置き場の位置 (`ibgm_node_io` が返す)
    ptrs: [u32; 4],
}

struct Guest {
    reg: Registry,
    /// マニフェストの並びの種類 (エフェクト → 音源)
    kinds: usize,
    rt: Option<Rt>,
    /// 返す文字列 (マニフェスト・エラー) を置いておく
    msg: String,
    ctx: Ctx,
    /// `ibgm_run` の出来事 (読み直した写し)
    ev: Vec<(u32, BlockEvent)>,
}

/// wasm32 はスレッドが無く、本体は呼び出しを重ねないので、可変の大域を直に使う
struct Global<T>(UnsafeCell<T>);
// SAFETY: 上の通り、同時に触るスレッドが無い
unsafe impl<T> Sync for Global<T> {}

static G: Global<Option<Guest>> = Global(UnsafeCell::new(None));
/// `ibgm_run` で 1 回に渡せる出来事の数の上限 (超えるときは本体が `set`・`control`・`process` などに分けて呼ぶ)
pub const MAX_EVENTS: usize = 1024;
/// `ibgm_create` の成功の印 (下位 32 ビットが遅れ。エラー文の位置 (ptr << 32) は 2^63 に届かない)
pub const CREATED: u64 = 1 << 63;

#[repr(C)]
struct Io {
    audio: [f32; 4 * MAX_BLOCK],
    ev: [[u32; 8]; MAX_EVENTS],
}

static IO: Global<Io> = Global(UnsafeCell::new(Io {
    audio: [0.0; 4 * MAX_BLOCK],
    ev: [[0; 8]; MAX_EVENTS],
}));

#[allow(clippy::mut_from_ref)]
fn g() -> &'static mut Guest {
    // SAFETY: 上の通り、同時に 2 つの参照は作られない。init の前に呼ばれたら止める
    unsafe { (*G.0.get()).as_mut().expect("ibgm_init の前") }
}

fn io() -> &'static mut Io {
    // SAFETY: g() と同じ
    unsafe { &mut *IO.0.get() }
}

/// 出来事の符号: 8 語 = [at, 種類, 中身 6 語] (f32 はビット列、f64・u64 は下位・上位の 2 語。音高の None は NaN)
pub fn encode_event(at: u32, e: &BlockEvent) -> [u32; 8] {
    let lo_hi = |x: u64| [x as u32, (x >> 32) as u32];
    match *e {
        BlockEvent::Set(i, v) => [at, 0, i, v.to_bits(), 0, 0, 0, 0],
        BlockEvent::Control(c) => {
            let [b0, b1] = lo_hi(c.beat.to_bits());
            let [f0, f1] = lo_hi(c.frame);
            [at, 1, c.sr.to_bits(), c.spb.to_bits(), b0, b1, f0, f1]
        }
        BlockEvent::NoteOn {
            id,
            midi,
            vel,
            legato,
            len,
        } => {
            let m = midi.unwrap_or(f32::NAN).to_bits();
            [at, 2, id, m, vel.to_bits(), legato as u32, len, 0]
        }
        BlockEvent::NoteOff(id) => [at, 3, id, 0, 0, 0, 0, 0],
    }
}

/// [`encode_event`] の逆 (知らない種類は None)
pub fn decode_event(w: &[u32; 8]) -> Option<(u32, BlockEvent)> {
    let f = f32::from_bits;
    let u64_of = |lo: u32, hi: u32| lo as u64 | (hi as u64) << 32;
    let e = match w[1] {
        0 => BlockEvent::Set(w[2], f(w[3])),
        1 => BlockEvent::Control(Ctx {
            sr: f(w[2]),
            spb: f(w[3]),
            beat: f64::from_bits(u64_of(w[4], w[5])),
            frame: u64_of(w[6], w[7]),
        }),
        2 => BlockEvent::NoteOn {
            id: w[2],
            midi: Some(f(w[3])).filter(|m| !m.is_nan()),
            vel: f(w[4]),
            legato: w[5] != 0,
            len: w[6],
        },
        3 => BlockEvent::NoteOff(w[2]),
        _ => return None,
    };
    Some((w[0], e))
}

fn pack(s: &str) -> u64 {
    ((s.as_ptr() as u64) << 32) | s.len() as u64
}

pub fn init(register: fn(&mut Registry) -> Result<(), String>) -> u64 {
    let mut reg = Registry::new();
    let mut m = format!("sdk\t{}\n", crate::SDK_VERSION);
    if let Err(e) = register(&mut reg) {
        m = format!("error\t{e}\n");
    }
    let mut kinds = 0;
    let param_lines = |m: &mut String, ps: &[ParamDesc]| {
        for p in ps {
            let (t, v) = match p.default {
                Param::Num(v) => ("num", v.to_string()),
                Param::Int(v) => ("int", v.to_string()),
                Param::Bool(v) => ("bool", v.to_string()),
                Param::Text(s) => ("text", s.to_string()),
                Param::Choice(s, all) => ("choice", format!("{s}\t{}", all.join("\t"))),
            };
            m.push_str(&format!("param\t{}\t{t}\t{v}\n", p.name));
        }
    };
    for k in reg.effects() {
        m.push_str(&format!("effect\t{}\n", k.name()));
        param_lines(&mut m, k.params());
        m.push_str(&port_lines("in", k.inputs()));
        kinds += 1;
    }
    for k in reg.instruments() {
        m.push_str(&format!("instrument\t{}\n", k.name()));
        param_lines(&mut m, k.params());
        kinds += 1;
    }
    for k in reg.nodes() {
        m.push_str(&format!("node\t{}\n", k.name()));
        param_lines(&mut m, k.params());
        m.push_str(&port_lines("in", k.inputs()));
        m.push_str(&port_lines("out", k.outputs()));
        kinds += 1;
    }
    // bundle は作るものではない (本体が中のノードへ展開する) ので、種類の番号を取らない
    for b in reg.bundles() {
        m.push_str(&format!("bundle\t{}\n", b.name));
        param_lines(&mut m, b.params);
        m.push_str(&port_lines("in", b.inputs));
        m.push_str(&port_lines("out", b.outputs));
        for (id, k) in b.nodes {
            m.push_str(&format!("bnode\t{id}\t{k}\n"));
        }
        for (to, from) in b.wires {
            m.push_str(&format!("bwire\t{to}\t{from}\n"));
        }
        for s in b.slots {
            m.push_str(&format!("bslot\t{}\t{}\n", s.port, s.node));
        }
        if let Some(f) = b.fast {
            m.push_str(&format!("bfast\t{f}\n"));
        }
        if b.inst_seed {
            m.push_str("binst\n");
        }
    }
    let ctx = Ctx {
        sr: 48_000.0,
        spb: 24_000.0,
        beat: 0.0,
        frame: 0,
    };
    // SAFETY: g() と同じ
    unsafe {
        *G.0.get() = Some(Guest {
            reg,
            kinds,
            rt: None,
            msg: m,
            ctx,
            ev: vec![],
        })
    };
    pack(&g().msg)
}

/// ポートの宣言のマニフェストの行 (`in`・`out`)
pub fn port_lines(head: &str, ports: &[PortDesc]) -> String {
    let mut m = String::new();
    for p in ports {
        let ty = match p.ty {
            PortType::Value {
                channels: Channels::Stereo,
            } => "value2",
            PortType::Value {
                channels: Channels::Mono,
            } => "value1",
            PortType::Events => "events",
        };
        let count = match p.count {
            Count::Fixed(n) => n.to_string(),
            Count::Param(s) => format!("param:{s}"),
        };
        let req = if p.required { "\trequired" } else { "" };
        m.push_str(&format!("{head}\t{}\t{ty}\t{count}{req}\n", p.name));
    }
    m
}

pub fn alloc(n: u32) -> *mut u8 {
    // 作るときに 1 回だけ使う (インスタンスごとに数百バイト) ので解放しない
    Vec::<u8>::with_capacity(n as usize).leak().as_mut_ptr()
}

/// パラメータの符号化 (本体が書く): 項目ごとに型の 1 バイト (0 数値・1 整数・2 真偽・3 文字列) と値
/// (f32 LE 4 バイト / i64 LE 8 バイト / 1 バイト / u32 LE の長さ + UTF-8)
pub fn decode_params(desc: &[ParamDesc], mut b: &[u8]) -> Result<ParamMap, String> {
    let mut take = |n: usize| -> Result<&[u8], String> {
        if b.len() < n {
            return Err("パラメータの符号が途中で切れています".into());
        }
        let (h, t) = b.split_at(n);
        b = t;
        Ok(h)
    };
    let mut out = vec![];
    for d in desc {
        let v = match take(1)?[0] {
            0 => Value::Num(f32::from_le_bytes(take(4)?.try_into().unwrap())),
            1 => Value::Int(i64::from_le_bytes(take(8)?.try_into().unwrap())),
            2 => Value::Bool(take(1)?[0] != 0),
            3 => {
                let n = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
                Value::Text(String::from_utf8_lossy(take(n)?).into_owned())
            }
            t => return Err(format!("パラメータの型 {t} は知りません")),
        };
        out.push((d.name, v));
    }
    Ok(ParamMap(out))
}

/// [`decode_params`] の逆 (本体が使う)
pub fn encode_params(p: &ParamMap) -> Vec<u8> {
    let mut b = vec![];
    for (_, v) in &p.0 {
        match v {
            Value::Num(x) => {
                b.push(0);
                b.extend(x.to_le_bytes());
            }
            Value::Int(x) => {
                b.push(1);
                b.extend(x.to_le_bytes());
            }
            Value::Bool(x) => b.extend([2, *x as u8]),
            Value::Text(s) => {
                b.push(3);
                b.extend((s.len() as u32).to_le_bytes());
                b.extend(s.as_bytes());
            }
        }
    }
    b
}

/// # Safety
/// pp は本体が `alloc` で確保して書いた範囲
pub unsafe fn create(kind: u32, sr: f32, seed: u32, pp: *const u8, pn: u32) -> u64 {
    let g = g();
    // SAFETY: 呼び出し側の約束
    let pb = unsafe { std::slice::from_raw_parts(pp, pn as usize) };
    let kind = kind as usize;
    let n_fx = g.reg.effects().count();
    let n_inst = g.reg.instruments().count();
    let r = if kind < n_fx {
        let k = g.reg.effects().nth(kind).unwrap();
        decode_params(k.params(), pb)
            .and_then(|p| k.create(&p, sr))
            .map(Rt::Fx)
    } else if kind < n_fx + n_inst {
        let k = g.reg.instruments().nth(kind - n_fx).unwrap();
        decode_params(k.params(), pb)
            .and_then(|p| k.create(&p, sr, seed))
            .map(Rt::Inst)
    } else if kind < g.kinds {
        let k = g.reg.nodes().nth(kind - n_fx - n_inst).unwrap();
        decode_params(k.params(), pb).and_then(|p| {
            let (cin, nein) = port_sizes(&p, k.inputs())?;
            let (cout, neout) = port_sizes(&p, k.outputs())?;
            let mut x = Box::new(NodeRt {
                node: k.create(&p, sr, seed)?,
                vin: vec![0.0; cin * MAX_BLOCK],
                vout: vec![0.0; cout * MAX_BLOCK],
                ein: vec![[0; 8]; MAX_EVENTS],
                eout: vec![[0; 8]; MAX_EVENTS],
                nein,
                neout,
                ptrs: [0; 4],
            });
            x.ptrs = [
                x.vin.as_ptr() as u32,
                x.vout.as_ptr() as u32,
                x.ein.as_ptr() as u32,
                x.eout.as_ptr() as u32,
            ];
            Ok(Rt::Node(x))
        })
    } else {
        Err(format!("種類の番号 {kind} がありません"))
    };
    match r {
        Ok(rt) => {
            let lat = match &rt {
                Rt::Fx(f) => f.latency(),
                Rt::Inst(x) => x.latency(),
                Rt::Node(x) => x.node.latency(),
            };
            g.rt = Some(rt);
            CREATED | lat as u64
        }
        Err(e) => {
            g.msg = e;
            pack(&g.msg)
        }
    }
}

pub fn io_ptr() -> *mut f32 {
    io().audio.as_mut_ptr()
}

/// ノードの置き場の位置 `[u32; 4]` (ノードでなければ 0)
pub fn node_io() -> *const u32 {
    match &g().rt {
        Some(Rt::Node(x)) => x.ptrs.as_ptr(),
        _ => std::ptr::null(),
    }
}

/// ノードの 1 ブロック。出力のイベントの数を返す (欄に入らない分は捨てる)
/// ポートのイベントはノートだけ (8 語目をポートに使うので、8 語すべてを使う `Control` は渡せない)
pub fn is_note(e: &BlockEvent) -> bool {
    matches!(e, BlockEvent::NoteOn { .. } | BlockEvent::NoteOff { .. })
}

pub fn node_run(n: u32, nev: u32, nin: u32) -> u32 {
    let g = g();
    let io = io();
    g.ev.clear();
    let nev = (nev as usize).min(MAX_EVENTS);
    g.ev.extend(io.ev[..nev].iter().filter_map(decode_event));
    let Some(Rt::Node(x)) = &mut g.rt else {
        return 0;
    };
    let n = (n as usize).min(MAX_BLOCK);
    let mut ev_in = vec![vec![]; x.nein];
    for w in &x.ein[..(nin as usize).min(MAX_EVENTS)] {
        if let (Some(e), Some(v)) = (decode_event(w), ev_in.get_mut(w[7] as usize))
            && is_note(&e.1)
        {
            v.push(e);
        }
    }
    let ins: Vec<&[f32]> = x.vin.chunks(MAX_BLOCK).map(|c| &c[..n]).collect();
    let mut outs: Vec<&mut [f32]> = x.vout.chunks_mut(MAX_BLOCK).map(|c| &mut c[..n]).collect();
    let ev_in: Vec<&[(u32, BlockEvent)]> = ev_in.iter().map(|v| &v[..]).collect();
    let mut ev_out = vec![vec![]; x.neout];
    x.node.run(
        &mut NodeIo {
            n,
            ins: &ins,
            outs: &mut outs,
            ev_in: &ev_in,
            ev_out: &mut ev_out,
        },
        &g.ev,
    );
    // ponytail: 1 ブロックの出力のイベントは MAX_EVENTS まで (超えた分は捨てる)
    let mut k = 0;
    for (slot, v) in ev_out.iter().enumerate() {
        for (at, e) in v.iter().filter(|e| is_note(&e.1)) {
            if k < MAX_EVENTS {
                x.eout[k] = encode_event(*at, e);
                x.eout[k][7] = slot as u32;
                k += 1;
            }
        }
    }
    k as u32
}

pub fn run(n: u32, flags: u32, nev: u32) {
    let g = g();
    let io = io();
    g.ev.clear();
    let nev = (nev as usize).min(MAX_EVENTS);
    g.ev.extend(io.ev[..nev].iter().filter_map(decode_event));
    let n = (n as usize).min(MAX_BLOCK);
    let (l, rest) = io.audio.split_at_mut(MAX_BLOCK);
    let (r, sc) = rest.split_at_mut(MAX_BLOCK);
    let (sl, sr) = sc.split_at(MAX_BLOCK);
    let sc = (flags & 1 != 0).then(|| [&sl[..n], &sr[..n]]);
    match &mut g.rt {
        Some(Rt::Fx(f)) => f.run(&mut l[..n], &mut r[..n], sc, &g.ev),
        Some(Rt::Inst(x)) => x.run(&mut l[..n], &mut r[..n], &g.ev),
        _ => {}
    }
}

pub fn set(i: u32, v: f32) {
    match &mut g().rt {
        Some(Rt::Fx(f)) => f.set(i as usize, v),
        Some(Rt::Inst(x)) => x.set(i as usize, v),
        Some(Rt::Node(x)) => x.node.set(i as usize, v),
        None => {}
    }
}

fn ctx(sr: f32, spb: f32, beat: f64, frame: u64) -> Ctx {
    Ctx {
        sr,
        spb,
        beat,
        frame,
    }
}

pub fn control(sr: f32, spb: f32, beat: f64, frame: u64) {
    let g = g();
    g.ctx = ctx(sr, spb, beat, frame);
    match &mut g.rt {
        Some(Rt::Fx(f)) => f.control(&g.ctx),
        Some(Rt::Inst(x)) => x.control(&g.ctx),
        Some(Rt::Node(x)) => x.node.control(&g.ctx),
        None => {}
    }
}

pub fn process(n: u32, flags: u32, sr: f32, spb: f32, beat: f64, frame: u64, cframe: u64) {
    if flags & 2 != 0 {
        control(sr, spb, beat, cframe);
    }
    let has_sc = flags & 1;
    let n = (n as usize).min(MAX_BLOCK);
    let (l, rest) = io().audio.split_at_mut(MAX_BLOCK);
    let (r, sc) = rest.split_at_mut(MAX_BLOCK);
    let (sl, sr_) = sc.split_at(MAX_BLOCK);
    let sc = (has_sc != 0).then(|| [&sl[..n], &sr_[..n]]);
    if let Some(Rt::Fx(f)) = &mut g().rt {
        f.process(&mut l[..n], &mut r[..n], sc, &ctx(sr, spb, beat, frame));
    }
}

pub fn note_on(id: u32, midi: f32, vel: f32, legato: u32, len: u32) {
    let midi = (!midi.is_nan()).then_some(midi);
    match &mut g().rt {
        Some(Rt::Inst(x)) => x.note_on(id, midi, vel, legato != 0, len),
        Some(Rt::Fx(f)) => f.event(&BlockEvent::NoteOn {
            id,
            midi,
            vel,
            legato: legato != 0,
            len,
        }),
        _ => {}
    }
}

pub fn note_off(id: u32) {
    match &mut g().rt {
        Some(Rt::Inst(x)) => x.note_off(id),
        Some(Rt::Fx(f)) => f.event(&BlockEvent::NoteOff(id)),
        _ => {}
    }
}

pub fn render(n: u32, flags: u32, sr: f32, spb: f32, beat: f64, cframe: u64) {
    if flags & 2 != 0 {
        control(sr, spb, beat, cframe);
    }
    let n = (n as usize).min(MAX_BLOCK);
    let (l, rest) = io().audio.split_at_mut(MAX_BLOCK);
    if let Some(Rt::Inst(x)) = &mut g().rt {
        x.render(&mut l[..n], &mut rest[..n]);
    }
}

/// プラグインのクレートの `lib.rs` に書く: `ibgm_sdk::export_plugin!(register);`。
/// `wasm32` でビルドしたときだけ、本体から呼ぶ関数 (`ibgm_*`) を公開する (ネイティブのビルドには何も足さない)。
/// この crate の feature `static-builtin` (Web 版。ibgm-core の同名の feature が有効にする) では公開しない
/// (組み込みを 1 つの wasm にまとめると名前がぶつかるため。切り替えはこの crate の中で決まるので、プラグインの crate に feature は要らない)
#[macro_export]
macro_rules! export_plugin {
    ($register:path) => {
        $crate::__exports_unless_static! {
            #[cfg(target_arch = "wasm32")]
            mod __ibgm_exports {
                use super::*;
                use $crate::guest as g;
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_init() -> u64 {
                    g::init($register)
                }
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_alloc(n: u32) -> *mut u8 {
                    g::alloc(n)
                }
                #[unsafe(no_mangle)]
                unsafe extern "C" fn ibgm_create(
                    kind: u32,
                    sr: f32,
                    seed: u32,
                    pp: *const u8,
                    pn: u32,
                ) -> u64 {
                    unsafe { g::create(kind, sr, seed, pp, pn) }
                }
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_io() -> *mut f32 {
                    g::io_ptr()
                }
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_run(n: u32, flags: u32, nev: u32) {
                    g::run(n, flags, nev)
                }
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_node_io() -> *const u32 {
                    g::node_io()
                }
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_node_run(n: u32, nev: u32, nin: u32) -> u32 {
                    g::node_run(n, nev, nin)
                }
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_set(i: u32, v: f32) {
                    g::set(i, v)
                }
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_control(sr: f32, spb: f32, beat: f64, frame: u64) {
                    g::control(sr, spb, beat, frame)
                }
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_process(
                    n: u32,
                    flags: u32,
                    sr: f32,
                    spb: f32,
                    beat: f64,
                    frame: u64,
                    cframe: u64,
                ) {
                    g::process(n, flags, sr, spb, beat, frame, cframe)
                }
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_note_on(id: u32, midi: f32, vel: f32, legato: u32, len: u32) {
                    g::note_on(id, midi, vel, legato, len)
                }
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_note_off(id: u32) {
                    g::note_off(id)
                }
                #[unsafe(no_mangle)]
                extern "C" fn ibgm_render(
                    n: u32,
                    flags: u32,
                    sr: f32,
                    spb: f32,
                    beat: f64,
                    cframe: u64,
                ) {
                    g::render(n, flags, sr, spb, beat, cframe)
                }
            }
        }
    };
}

/// `export_plugin!` の中身を、feature `static-builtin` でなければそのまま置き、そうなら捨てる
#[cfg(not(feature = "static-builtin"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __exports_unless_static {
    ($($t:tt)*) => { $($t)* };
}
#[cfg(feature = "static-builtin")]
#[doc(hidden)]
#[macro_export]
macro_rules! __exports_unless_static {
    ($($t:tt)*) => {};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_roundtrip() {
        const D: &[ParamDesc] = &[
            ParamDesc {
                name: "a",
                default: Param::Num(0.25),
            },
            ParamDesc {
                name: "b",
                default: Param::Int(-3),
            },
            ParamDesc {
                name: "c",
                default: Param::Bool(true),
            },
            ParamDesc {
                name: "d",
                default: Param::Text("日本語"),
            },
            ParamDesc {
                name: "e",
                default: Param::Choice("x", &["x", "y"]),
            },
        ];
        let p = ParamMap::defaults(D);
        let b = encode_params(&p);
        assert_eq!(decode_params(D, &b).unwrap(), p);
        assert!(decode_params(D, &b[..b.len() - 1]).is_err());
    }

    #[test]
    fn events_roundtrip() {
        let ctx = Ctx {
            sr: 48_000.0,
            spb: 22_153.8,
            beat: 1_234.567_890_123,
            frame: (1 << 40) + 7,
        };
        for (at, e) in [
            (0, BlockEvent::Set(3, -0.25)),
            (32, BlockEvent::Control(ctx)),
            (
                40,
                BlockEvent::NoteOn {
                    id: 9,
                    midi: Some(61.5),
                    vel: 0.8,
                    legato: true,
                    len: 4800,
                },
            ),
            (
                41,
                BlockEvent::NoteOn {
                    id: 10,
                    midi: None,
                    vel: 1.0,
                    legato: false,
                    len: 1,
                },
            ),
            (255, BlockEvent::NoteOff(9)),
        ] {
            assert_eq!(decode_event(&encode_event(at, &e)), Some((at, e)));
        }
    }
}
