//! シンセを分けた形 (docs/osc_plugin.md 2.3・7.1 の段 3): 前半 `synth/ctl` → オシレータ `synth/osc`・`synth/osc2`・`synth/sub` →
//! 後半 `synth/out` と、それを 1 つのノードとして置く bundle `synth/bundle` (差し込み口 `osc`・`osc2`・`sub`)、
//! まとめたノード `synth/whole` (今のシンセをノードの形にしたもの)。
//!
//! 計算はまとめた形 (lib.rs の `Synth`) と同じ [`Ctl`]・[`Bank`]・[`Post`] の関数を呼ぶ (式を二重に持たない)。
//! 違うのは受け渡しだけ: まとめた形は声ごとに直に渡し、分けた形は 1 サンプルごとの値のポートで渡す。
//!
//! オシレータの口 (3 つとも同じ。第三者のオシレータもこの形で差し込む):
//! - 入力: `notes` (声ごとの出来事。`NoteOn` の `legato: false` = 止まっていた声の始まり、`true` = 奪い直し。`id` = 発音の種)、
//!   `on` (鳴っている間 1)、`inc` (声 × ユニゾンの位相の増分。周期 / 内側のサンプル)、`base`・`duty`・`fm` (声ごと)、
//!   `gain` (声 × ユニゾンの左右の音量)、`mod1`〜`mod4` (変調の行き先 `osc1`〜`osc4` の値)。番号の長さは `voices`・`lanes` (= 声 × ユニゾン)
//!   の整数のパラメータで、bundle の展開がつなぐ相手から決める
//! - 出力: `audio` (声 × 4 本。番号 `声 × 4 + p` が、出力の 1 サンプルの中の p 番目の内側のサンプル。内側のレートが 1 倍なら p = 0 だけ使い、残りは 0)

use super::*;
use ibgm_sdk::{
    BlockEvent, BundleDesc, Channels, Count, Node, NodeIo, NodeKind, PortDesc, PortType, Slot,
    Value,
};

pub(crate) const fn port(name: &'static str, ty: PortType, count: &'static str) -> PortDesc {
    PortDesc {
        name,
        ty,
        count: Count::Param(count),
        required: false,
    }
}
pub(crate) const fn mono(name: &'static str, count: &'static str) -> PortDesc {
    port(
        name,
        PortType::Value {
            channels: Channels::Mono,
        },
        count,
    )
}
pub(crate) const fn stereo(name: &'static str, count: &'static str) -> PortDesc {
    port(
        name,
        PortType::Value {
            channels: Channels::Stereo,
        },
        count,
    )
}

/// 声の数・声 × ユニゾン・オシレータの番号の長さ・オシレータの出力 (声 × 4 本)
const V: &str = "voices";
const VU: &str = "voices*unison";
const LANES: &str = "lanes";
const V4: &str = "voices*4";

const NOTES: &[PortDesc] = &[PortDesc::events("notes")];
const AUDIO: &[PortDesc] = &[PortDesc::stereo("audio")];

/// 前半の出力 (docs/osc_plugin.md 2.3 の表)。番号は下の定数
const CTL_OUT: &[PortDesc] = &[
    port("notes", PortType::Events, V),
    mono("on", V),
    mono("amp", V),
    stereo("pan_gain", V),
    mono("cutoff", V),
    mono("reso", V),
    mono("vowel", V),
    mono("inc", VU),
    mono("base", V),
    mono("duty", V),
    mono("fm", V),
    stereo("gain", VU),
    mono("mod1", V),
    mono("mod2", V),
    mono("mod3", V),
    mono("mod4", V),
    mono("o2_on", V),
    mono("o2_inc", V),
    mono("o2_base", V),
    mono("o2_duty", V),
    mono("o2_fm", V),
    stereo("o2_gain", V),
    mono("sub_on", V),
    mono("sub_inc", V),
    mono("sub_base", V),
    mono("sub_duty", V),
    mono("sub_fm", V),
    stereo("sub_gain", V),
];
const ON: usize = 1;
const AMP: usize = 2;
const PG: usize = 3;
const CUT: usize = 4;
const INC: usize = 7;
const GAIN: usize = 11;
const MOD: usize = 12;
const O2: usize = 16;
const SUB: usize = 22;

/// オシレータの口 (入力)。番号は CTL_OUT の on 以降と同じ並びの部分を使う
const OSC_IN: &[PortDesc] = &[
    port("notes", PortType::Events, V),
    mono("on", V),
    mono("inc", LANES),
    mono("base", V),
    mono("duty", V),
    mono("fm", V),
    stereo("gain", LANES),
    mono("mod1", V),
    mono("mod2", V),
    mono("mod3", V),
    mono("mod4", V),
];
const OSC_OUT: &[PortDesc] = &[stereo("audio", V4)];
const I_ON: usize = 1;
const I_INC: usize = 2;
const I_BASE: usize = 3;
const I_DUTY: usize = 4;
const I_FM: usize = 5;
const I_GAIN: usize = 6;

/// 後半の入力
const OUT_IN: &[PortDesc] = &[
    port("notes", PortType::Events, V),
    mono("on", V),
    mono("amp", V),
    stereo("pan_gain", V),
    mono("cutoff", V),
    mono("reso", V),
    mono("vowel", V),
    stereo("osc", V4),
    stereo("osc2", V4),
    stereo("sub", V4),
];
const P_ON: usize = 1;
const P_AMP: usize = 2;
const P_PG: usize = 3;
const P_CUT: usize = 4;
const P_OSC: usize = 7;

/// 中の配線 (つなぐ先, 相手)。番号の長さが 1 より大きいポートどうしは、本体が番号ごとにつなぐ
const WIRES: &[(&str, &str)] = &[
    ("ctl:notes", "in:notes"),
    ("osc:notes", "ctl:notes"),
    ("osc:on", "ctl:on"),
    ("osc:inc", "ctl:inc"),
    ("osc:base", "ctl:base"),
    ("osc:duty", "ctl:duty"),
    ("osc:fm", "ctl:fm"),
    ("osc:gain", "ctl:gain"),
    ("osc:mod1", "ctl:mod1"),
    ("osc:mod2", "ctl:mod2"),
    ("osc:mod3", "ctl:mod3"),
    ("osc:mod4", "ctl:mod4"),
    ("osc2:notes", "ctl:notes"),
    ("osc2:on", "ctl:o2_on"),
    ("osc2:inc", "ctl:o2_inc"),
    ("osc2:base", "ctl:o2_base"),
    ("osc2:duty", "ctl:o2_duty"),
    ("osc2:fm", "ctl:o2_fm"),
    ("osc2:gain", "ctl:o2_gain"),
    ("osc2:mod1", "ctl:mod1"),
    ("osc2:mod2", "ctl:mod2"),
    ("osc2:mod3", "ctl:mod3"),
    ("osc2:mod4", "ctl:mod4"),
    ("sub:notes", "ctl:notes"),
    ("sub:on", "ctl:sub_on"),
    ("sub:inc", "ctl:sub_inc"),
    ("sub:base", "ctl:sub_base"),
    ("sub:duty", "ctl:sub_duty"),
    ("sub:fm", "ctl:sub_fm"),
    ("sub:gain", "ctl:sub_gain"),
    ("sub:mod1", "ctl:mod1"),
    ("sub:mod2", "ctl:mod2"),
    ("sub:mod3", "ctl:mod3"),
    ("sub:mod4", "ctl:mod4"),
    ("post:notes", "ctl:notes"),
    ("post:on", "ctl:on"),
    ("post:amp", "ctl:amp"),
    ("post:pan_gain", "ctl:pan_gain"),
    ("post:cutoff", "ctl:cutoff"),
    ("post:reso", "ctl:reso"),
    ("post:vowel", "ctl:vowel"),
    ("post:osc", "osc:audio"),
    ("post:osc2", "osc2:audio"),
    ("post:sub", "sub:audio"),
    ("out:audio", "post:audio"),
];

/// シンセの bundle。譜面の `type: synth` (音源) は、差し込み口に指したとき (と `IBGM_EXPAND=1`) に本体がこれに置き換える
static BUNDLE: LazyLock<BundleDesc> = LazyLock::new(|| BundleDesc {
    name: "synth/bundle",
    params: synth_params(),
    inputs: NOTES,
    outputs: AUDIO,
    nodes: &[
        ("ctl", "synth/ctl"),
        ("osc", "synth/osc"),
        ("osc2", "synth/osc2"),
        ("sub", "synth/sub"),
        ("post", "synth/out"),
    ],
    wires: WIRES,
    slots: &[
        Slot {
            port: "osc",
            node: "osc",
        },
        Slot {
            port: "osc2",
            node: "osc2",
        },
        Slot {
            port: "sub",
            node: "sub",
        },
    ],
    fast: Some("synth/whole"),
    inst_seed: true,
});

static WHOLE: Whole = Whole;
static CTL: CtlKind = CtlKind;
static OUT: OutKind = OutKind;
static OSCS: [OscRole; 3] = [
    OscRole {
        name: "synth/osc",
        wave: "osc",
        default: "saw",
        side: false,
    },
    OscRole {
        name: "synth/osc2",
        wave: "osc2",
        default: "saw",
        side: true,
    },
    OscRole {
        name: "synth/sub",
        wave: "sub_wave",
        default: "sine",
        side: true,
    },
];

pub(crate) fn register(r: &mut Registry) -> Result<(), String> {
    r.add_node(&WHOLE)?;
    r.add_node(&CTL)?;
    for o in &OSCS {
        r.add_node(o)?;
    }
    r.add_node(&OUT)?;
    r.add_bundle(&BUNDLE)
}

/// ポートの並びの、ポートごとの値の頭のチャンネル ([`NodeIo`] の `ins`・`outs` の位置。イベントのポートは 0 本)
fn offsets(ports: &[PortDesc], p: &ParamMap) -> Result<Vec<usize>, String> {
    let mut v = vec![];
    let mut at = 0;
    for d in ports {
        v.push(at);
        at += ibgm_sdk::count(p, d)? as usize * ibgm_sdk::channels(d.ty);
    }
    Ok(v)
}

/// 区間の切れ目: 0、ev (set・control) とポートのイベントの位置、n (昇順・重複なし)
fn cuts(n: usize, ev: &[(u32, BlockEvent)], ports: &[&[(u32, BlockEvent)]]) -> Vec<usize> {
    let mut c: Vec<usize> = ev
        .iter()
        .chain(ports.iter().flat_map(|p| p.iter()))
        .map(|e| (e.0 as usize).min(n))
        .collect();
    c.extend([0, n]);
    c.sort_unstable();
    c.dedup();
    c
}

/// 分けた形は声・ユニゾンの数がポートの番号の長さになるので、まとめた形が丸める値 (0・33 以上など) を受けない
fn check_shape(p: &Params) -> Result<(), String> {
    if !(1..=32).contains(&p.voices) || !(1..=MAX_UNI as u32).contains(&p.unison) {
        return Err(format!(
            "シンセを分けた形では voices は 1〜32、unison は 1〜{MAX_UNI} にしてください (voices {}、unison {})",
            p.voices, p.unison
        ));
    }
    Ok(())
}

/// 1 サンプルごとの値の長さ m の頭 (鳴っている声の `on` が 0 でない所)
fn sounding(on: &[f32]) -> usize {
    on.iter().take_while(|x| **x != 0.0).count()
}

// ---------------------------------------------------------------------------
// まとめたノード
// ---------------------------------------------------------------------------

/// `synth/whole`: 今のシンセ (音源) をノードの形にしたもの。音源のノードと同じ順番 (制御ブロックの頭に set → control → ノート) で渡す
struct Whole;

impl NodeKind for Whole {
    fn name(&self) -> &str {
        "synth/whole"
    }
    fn params(&self) -> &[ParamDesc] {
        synth_params()
    }
    fn inputs(&self) -> &[PortDesc] {
        NOTES
    }
    fn outputs(&self) -> &[PortDesc] {
        AUDIO
    }
    fn create(&self, p: &ParamMap, sr: f32, seed: u32) -> Result<Box<dyn Node>, String> {
        Ok(Box::new(WholeNode {
            s: Synth::new(Params::from_map(p)?, sr, seed),
            ev: vec![],
        }))
    }
}

struct WholeNode {
    s: Synth,
    ev: Vec<(u32, BlockEvent)>,
}

impl Node for WholeNode {
    fn set(&mut self, index: usize, v: f32) {
        self.s.set(index, v);
    }
    fn control(&mut self, ctx: &Ctx) {
        self.s.control(ctx);
    }
    fn latency(&self) -> u32 {
        self.s.latency()
    }
    fn run(&mut self, io: &mut NodeIo, ev: &[(u32, BlockEvent)]) {
        let notes = io.ev_in.first().copied().unwrap_or(&[]);
        // 同じ位置では set・control を先に (音源のノードと同じ)
        self.ev.clear();
        let mut j = 0;
        for &e in ev {
            while let Some(&x) = notes.get(j)
                && x.0 < e.0
            {
                self.ev.push(x);
                j += 1;
            }
            self.ev.push(e);
        }
        self.ev.extend_from_slice(&notes[j..]);
        let n = io.n;
        let (l, r) = io.outs.split_at_mut(1);
        l[0][..n].fill(0.0);
        r[0][..n].fill(0.0);
        self.s.run(&mut l[0][..n], &mut r[0][..n], &self.ev);
    }
}

// ---------------------------------------------------------------------------
// 前半
// ---------------------------------------------------------------------------

/// `synth/ctl`: ノート → 声ごとの制御の値 (CTL_OUT)
struct CtlKind;

impl NodeKind for CtlKind {
    fn name(&self) -> &str {
        "synth/ctl"
    }
    fn params(&self) -> &[ParamDesc] {
        synth_params()
    }
    fn inputs(&self) -> &[PortDesc] {
        NOTES
    }
    fn outputs(&self) -> &[PortDesc] {
        CTL_OUT
    }
    fn create(&self, m: &ParamMap, sr: f32, seed: u32) -> Result<Box<dyn Node>, String> {
        let p = Params::from_map(m)?;
        check_shape(&p)?;
        Ok(Box::new(CtlNode {
            off: offsets(CTL_OUT, m)?,
            c: Ctl::new(p, sr, seed),
            amp: [0.0; MAX_BLOCK],
            pg: [[1.0; 2]; MAX_BLOCK],
        }))
    }
}

struct CtlNode {
    c: Ctl,
    off: Vec<usize>,
    amp: [f32; MAX_BLOCK],
    pg: [[f32; 2]; MAX_BLOCK],
}

impl CtlNode {
    /// 区間 a..b の出力を書く (包絡を進める)
    fn write(&mut self, outs: &mut [&mut [f32]], a: usize, b: usize) {
        let CtlNode { c, off, amp, pg } = self;
        let o = &*off;
        let (u, osf) = (c.unison(), c.k as f32);
        let stepped = c.p.pw_steps > 0;
        let amp_pan = c.amp_pan;
        let (o2_level, sub_level) = (c.p.osc2_level, c.p.sub);
        for vi in 0..c.voices.len() {
            let m = c.env(vi, b - a, amp, pg);
            let v = &c.voices[vi];
            outs[o[ON] + vi][a..a + m].fill(1.0);
            outs[o[ON] + vi][a + m..b].fill(0.0);
            outs[o[AMP] + vi][a..a + m].copy_from_slice(&amp[..m]);
            outs[o[AMP] + vi][a + m..b].fill(0.0);
            for ch in 0..2 {
                let x = &mut outs[o[PG] + vi * 2 + ch][a..b];
                x.fill(1.0);
                if amp_pan {
                    for (x, g) in x.iter_mut().zip(&pg[..m]) {
                        *x = g[ch];
                    }
                }
            }
            let mut fill = |ch: usize, x: f32| outs[ch][a..b].fill(x);
            for (q, x) in v.filt.iter().enumerate() {
                fill(o[CUT + q] + vi, *x);
            }
            for i in 0..u {
                fill(o[INC] + vi * u + i, v.inc[i] / osf);
                fill(o[GAIN] + (vi * u + i) * 2, v.gain[i][0]);
                fill(o[GAIN] + (vi * u + i) * 2 + 1, v.gain[i][1]);
            }
            fill(o[INC + 1] + vi, v.base_inc / osf);
            fill(o[INC + 2] + vi, if stepped { v.duty_next } else { v.duty });
            fill(o[INC + 3] + vi, v.fm_idx);
            for (q, x) in v.omod.iter().enumerate() {
                fill(o[MOD + q] + vi, *x);
            }
            // osc2・サブの口 (ユニゾンなし・中央): 鳴らすのは音量が 0 でない間だけ (まとめた形は音量 0 の間は描かず、位相も進めない)。
            // 増分 = 基音 × osc2_pitch / 基音の半分、base = 同じ増分、デューティ = 主の (段階の前の) 値 / 0.5、FM = 0、音量 = 1・1
            for (at, level, inc, duty) in [
                (O2, o2_level, v.inc2, v.duty),
                (SUB, sub_level, v.sub_inc, 0.5),
            ] {
                let x = &mut outs[o[at] + vi][a..b];
                x.fill(0.0);
                if level > 0.0 {
                    x[..m].fill(1.0);
                }
                let mut fill = |ch: usize, x: f32| outs[ch][a..b].fill(x);
                fill(o[at + 1] + vi, inc / osf);
                fill(o[at + 2] + vi, inc / osf);
                fill(o[at + 3] + vi, duty);
                fill(o[at + 4] + vi, 0.0);
                fill(o[at + 5] + vi * 2, 1.0);
                fill(o[at + 5] + vi * 2 + 1, 1.0);
            }
        }
    }
}

impl Node for CtlNode {
    fn set(&mut self, index: usize, v: f32) {
        set_index(&mut self.c.p, index, v);
    }
    fn control(&mut self, ctx: &Ctx) {
        self.c.control(ctx);
    }
    fn run(&mut self, io: &mut NodeIo, ev: &[(u32, BlockEvent)]) {
        let notes = io.ev_in.first().copied().unwrap_or(&[]);
        let pos = cuts(io.n, ev, &[notes]);
        let (mut k, mut j) = (0, 0);
        for w in pos.windows(2) {
            let (a, b) = (w[0], w[1]);
            // 同じ位置では set・control を先に、ノートは後に (音源のノードと同じ)
            while let Some(&(at, e)) = ev.get(k)
                && at as usize <= a
            {
                match e {
                    BlockEvent::Set(i, v) => self.set(i as usize, v),
                    BlockEvent::Control(c) => self.c.control(&c),
                    _ => {}
                }
                k += 1;
            }
            while let Some(&(at, e)) = notes.get(j)
                && at as usize <= a
            {
                match e {
                    BlockEvent::NoteOn {
                        id,
                        midi,
                        vel,
                        legato,
                        len,
                    } => {
                        if let Some(s) = self.c.note_on(id, midi, vel, legato) {
                            io.ev_out[s.vi].push((
                                a as u32,
                                BlockEvent::NoteOn {
                                    id: s.seed,
                                    midi: Some(self.c.voices[s.vi].target),
                                    vel,
                                    legato: !s.fresh,
                                    len,
                                },
                            ));
                        }
                    }
                    BlockEvent::NoteOff(id) => self.c.note_off(id),
                    _ => {}
                }
                j += 1;
            }
            self.write(io.outs, a, b);
        }
    }
}

// ---------------------------------------------------------------------------
// オシレータ
// ---------------------------------------------------------------------------

/// オシレータのノード (組み込みの 10 種を `wave` のパラメータで選ぶ)。主 (`synth/osc`) と osc2・サブ (`side`) の役
struct OscRole {
    name: &'static str,
    /// 波形を選ぶパラメータの名前 (シンセの `osc`・`osc2`・`sub_wave` と同じ名前なので、bundle の値がそのまま入る)
    wave: &'static str,
    default: &'static str,
    side: bool,
}

impl OscRole {
    fn desc(&self) -> &'static [ParamDesc] {
        static D: LazyLock<[Vec<ParamDesc>; 3]> = LazyLock::new(|| {
            OSCS.each_ref().map(|r| {
                let mut v = vec![choice(r.wave, r.default, WAVES)];
                if !r.side {
                    v.push(int("pw_steps", 0));
                }
                // 内側のレートはシンセと同じ決まり。差し込んだもの (bundle の値を受けない) は 4 倍 (docs/osc_plugin.md O14)
                v.push(flag("oversample", true));
                v.push(ParamDesc {
                    name: "filter.drive",
                    default: Param::Num(0.0),
                });
                if !r.side {
                    // 組み込みのオシレータの種類のパラメータ (シンセの同じ名前の数値)
                    for d in ibgm_osc::KINDS.iter().flat_map(|k| k.params()) {
                        if !v.iter().any(|x| x.name == d.name) {
                            v.push(*d);
                        }
                    }
                }
                v.push(int("voices", 1));
                v.push(int("lanes", 1));
                v
            })
        });
        &D[OSCS.iter().position(|r| r.name == self.name).unwrap()]
    }
}

impl NodeKind for OscRole {
    fn name(&self) -> &str {
        self.name
    }
    fn params(&self) -> &[ParamDesc] {
        self.desc()
    }
    fn inputs(&self) -> &[PortDesc] {
        OSC_IN
    }
    fn outputs(&self) -> &[PortDesc] {
        OSC_OUT
    }
    fn create(&self, m: &ParamMap, sr: f32, _: u32) -> Result<Box<dyn Node>, String> {
        let w = pick(m, self.wave, WAVES)?;
        let k = rate_of(m.flag("oversample")?, m.num("filter.drive")?);
        let (voices, lanes) = (m.int("voices")?, m.int("lanes")?);
        if voices < 1 || lanes % voices != 0 || !(1..=MAX_UNI as i64).contains(&(lanes / voices)) {
            return Err(format!(
                "{}: lanes ({lanes}) は voices ({voices}) の 1〜{MAX_UNI} 倍にしてください",
                self.name
            ));
        }
        let (voices, u) = (voices as usize, (lanes / voices) as usize);
        // osc2・サブは位相だけで決まる波形のときだけ鳴る (今のシンセと同じ)
        let silent = self.side && !phase_only(w);
        let desc = self.desc();
        let nums = desc
            .iter()
            .map(|d| match (d.default, m.get(d.name)) {
                (Param::Num(_), Some(Value::Num(x))) => Some(*x),
                _ => None,
            })
            .collect();
        let mut x = OscNode {
            bank: Bank::new(osc_kind(w), if silent { 0 } else { voices }, sr * k as f32),
            side: self.side,
            silent,
            k,
            voices,
            u,
            stepped: !self.side && m.int("pw_steps")? > 0,
            desc,
            nums,
            off: offsets(OSC_IN, m)?,
            buf: Box::new(OscBufs {
                inc: [0.0; MAX_UNI * OS * MAX_BLOCK],
                base: [0.0; OS * MAX_BLOCK],
                duty: [0.0; OS * MAX_BLOCK],
                fm: [0.0; OS * MAX_BLOCK],
                l: [0.0; OS * MAX_BLOCK],
                r: [0.0; OS * MAX_BLOCK],
            }),
        };
        x.load();
        Ok(Box::new(x))
    }
}

/// オシレータに渡す内側のレートの入力と、その出力
struct OscBufs {
    inc: [f32; MAX_UNI * OS * MAX_BLOCK],
    base: [f32; OS * MAX_BLOCK],
    duty: [f32; OS * MAX_BLOCK],
    fm: [f32; OS * MAX_BLOCK],
    l: [f32; OS * MAX_BLOCK],
    r: [f32; OS * MAX_BLOCK],
}

struct OscNode {
    bank: Bank,
    /// osc2・サブの役: 止まっていた声の始まりで `start(&[0.0], 0)` だけ (trigger を呼ばない)。段階的なデューティ・種類のパラメータなし
    side: bool,
    silent: bool,
    k: usize,
    voices: usize,
    /// ユニゾンの本数 (lanes / voices)
    u: usize,
    stepped: bool,
    desc: &'static [ParamDesc],
    /// パラメータの番号ごとの数値 (数値のものだけ)
    nums: Vec<Option<f32>>,
    off: Vec<usize>,
    buf: Box<OscBufs>,
}

impl OscNode {
    fn load(&mut self) {
        let (desc, nums) = (self.desc, &self.nums);
        self.bank.load(|name| {
            let i = desc.iter().position(|d| d.name == name)?;
            nums[i]
        });
    }

    /// 声 vi の出来事 (`legato` が偽なら止まっていた声の始まり)
    fn event(&mut self, vi: usize, seed: u32, legato: bool) {
        let Some(o) = self.bank.oscs.get_mut(vi) else {
            return;
        };
        if self.side {
            if !legato {
                o.start(&[0.0], 0);
            }
            return;
        }
        if !legato {
            let (ph, noise) = phases(seed, self.u);
            o.start(&ph[..self.u], noise);
        }
        o.trigger(seed);
    }

    /// 区間 a..b: 声ごとに鳴っている頭 m サンプルを、内側のレートに引き延ばした入力で描き、声 × 4 本に並べて書く
    fn render(&mut self, io: &mut NodeIo, a: usize, b: usize) {
        let (k, u, o) = (self.k, self.u, &self.off);
        let f = &mut *self.buf;
        for vi in 0..self.voices {
            let m = if self.silent {
                0
            } else {
                sounding(&io.ins[o[I_ON] + vi][a..b])
            };
            let mk = m * k;
            if m > 0 {
                for s in 0..m {
                    for p in 0..k {
                        let t = s * k + p;
                        for i in 0..u {
                            f.inc[t * u + i] = io.ins[o[I_INC] + vi * u + i][a + s];
                        }
                        f.base[t] = io.ins[o[I_BASE] + vi][a + s];
                        f.duty[t] = io.ins[o[I_DUTY] + vi][a + s];
                        f.fm[t] = io.ins[o[I_FM] + vi][a + s];
                    }
                }
                // ユニゾンの音量は声の出来事の間で一定 (前半が発音ごとに決める)
                let mut gain = [[0.0; 2]; MAX_UNI];
                for (i, g) in gain[..u].iter_mut().enumerate() {
                    let ch = o[I_GAIN] + (vi * u + i) * 2;
                    *g = [io.ins[ch][a], io.ins[ch + 1][a]];
                }
                let x = OscIn {
                    unison: u,
                    inc: &f.inc[..mk * u],
                    base: &f.base[..mk],
                    duty: &f.duty[..mk],
                    stepped: self.stepped,
                    fm: &f.fm[..mk],
                    gain: &gain[..u],
                    params: if self.side { &[] } else { &self.bank.params },
                };
                self.bank.oscs[vi].render(&mut f.l[..mk], &mut f.r[..mk], &x);
            }
            for p in 0..OS {
                let ch = (vi * OS + p) * 2;
                for (c, src) in [&f.l, &f.r].into_iter().enumerate() {
                    let y = &mut io.outs[ch + c][a..b];
                    y.fill(0.0);
                    if p < k {
                        for (s, y) in y[..m].iter_mut().enumerate() {
                            *y = src[s * k + p];
                        }
                    }
                }
            }
        }
    }
}

impl Node for OscNode {
    fn set(&mut self, index: usize, v: f32) {
        if let Some(Some(x)) = self.nums.get_mut(index) {
            *x = v;
            self.load();
        }
    }
    fn run(&mut self, io: &mut NodeIo, ev: &[(u32, BlockEvent)]) {
        let pos = cuts(io.n, ev, io.ev_in);
        let mut k = 0;
        let mut j = vec![0; self.voices];
        for w in pos.windows(2) {
            let (a, b) = (w[0], w[1]);
            while let Some(&(at, e)) = ev.get(k)
                && at as usize <= a
            {
                if let BlockEvent::Set(i, v) = e {
                    self.set(i as usize, v);
                }
                k += 1;
            }
            for (vi, j) in j.iter_mut().enumerate() {
                let notes = io.ev_in[vi];
                while let Some(&(at, e)) = notes.get(*j)
                    && at as usize <= a
                {
                    if let BlockEvent::NoteOn { id, legato, .. } = e {
                        self.event(vi, id, legato);
                    }
                    *j += 1;
                }
            }
            self.render(io, a, b);
        }
    }
}

// ---------------------------------------------------------------------------
// 後半
// ---------------------------------------------------------------------------

/// `synth/out`: 声ごとの制御の値とオシレータの音 → ステレオ
struct OutKind;

impl NodeKind for OutKind {
    fn name(&self) -> &str {
        "synth/out"
    }
    fn params(&self) -> &[ParamDesc] {
        synth_params()
    }
    fn inputs(&self) -> &[PortDesc] {
        OUT_IN
    }
    fn outputs(&self) -> &[PortDesc] {
        AUDIO
    }
    fn create(&self, m: &ParamMap, sr: f32, _: u32) -> Result<Box<dyn Node>, String> {
        let p = Params::from_map(m)?;
        check_shape(&p)?;
        Ok(Box::new(OutNode {
            u: p.unison as usize,
            off: offsets(OUT_IN, m)?,
            o: Post::new(p, sr),
            x2: Box::new([0.0; OS * MAX_BLOCK]),
            xs: Box::new([0.0; OS * MAX_BLOCK]),
        }))
    }
}

struct OutNode {
    o: Post,
    /// ユニゾンの本数 (ノイズの系列は初期位相を引いた後から)
    u: usize,
    off: Vec<usize>,
    /// osc2・サブの音 (左右の平均。内側のレート)
    x2: Box<[f32; OS * MAX_BLOCK]>,
    xs: Box<[f32; OS * MAX_BLOCK]>,
}

impl OutNode {
    /// 声 vi の位置 s のフィルタの値
    fn filt(&self, ins: &[&[f32]], vi: usize, s: usize) -> [f32; 3] {
        std::array::from_fn(|q| ins[self.off[P_CUT + q] + vi][s])
    }

    fn render(&mut self, io: &mut NodeIo, a: usize, b: usize) {
        let (o, k, post) = (&self.off, self.o.k, &mut self.o);
        for vi in 0..post.voices.len() {
            let m = sounding(&io.ins[o[P_ON] + vi][a..b]);
            let vb = &mut post.vbuf[vi];
            vb.m = m;
            if m == 0 {
                continue;
            }
            vb.amp[..m].copy_from_slice(&io.ins[o[P_AMP] + vi][a..a + m]);
            if post.amp_pan {
                for (s, g) in vb.pg[..m].iter_mut().enumerate() {
                    *g = [0, 1].map(|c| io.ins[o[P_PG] + vi * 2 + c][a + s]);
                }
            }
            let mk = m * k;
            // オシレータの音 (声 × 4 本の p 番目 = 内側の s × k + p 番目)
            let lanes = |port: usize, t: usize, c: usize| {
                io.ins[o[P_OSC + port] + (vi * OS + t % k) * 2 + c][a + t / k]
            };
            for t in 0..mk {
                vb.l[t] = lanes(0, t, 0);
                vb.r[t] = lanes(0, t, 1);
            }
            let side = |port: usize, x: &mut [f32; OS * MAX_BLOCK]| {
                for (t, x) in x[..mk].iter_mut().enumerate() {
                    *x = (lanes(port, t, 0) + lanes(port, t, 1)) * 0.5;
                }
            };
            let x2 = (post.p.osc2_level > 0.0).then(|| {
                side(1, &mut self.x2);
                &mut self.x2[..mk]
            });
            let xs = (post.p.sub > 0.0).then(|| {
                side(2, &mut self.xs);
                &mut self.xs[..mk]
            });
            post.pre(vi, mk, x2, xs);
        }
        let (l, r) = io.outs.split_at_mut(1);
        post.mix(&mut l[0][a..b], &mut r[0][a..b]);
    }
}

impl Node for OutNode {
    fn set(&mut self, index: usize, v: f32) {
        set_index(&mut self.o.p, index, v);
    }
    fn control(&mut self, _: &Ctx) {
        self.o.control();
    }
    fn latency(&self) -> u32 {
        self.o.latency()
    }
    fn run(&mut self, io: &mut NodeIo, ev: &[(u32, BlockEvent)]) {
        let pos = cuts(io.n, ev, io.ev_in);
        let n = self.o.voices.len();
        let mut k = 0;
        let mut j = vec![0; n];
        for w in pos.windows(2) {
            let (a, b) = (w[0], w[1]);
            let mut head = false;
            while let Some(&(at, e)) = ev.get(k)
                && at as usize <= a
            {
                match e {
                    BlockEvent::Set(i, v) => self.set(i as usize, v),
                    BlockEvent::Control(_) => {
                        self.o.control();
                        head = true;
                    }
                    _ => {}
                }
                k += 1;
            }
            // 声の始まり (前半がその声の制御の値を決め直した所)
            for (vi, j) in j.iter_mut().enumerate() {
                let notes = io.ev_in[vi];
                while let Some(&(at, e)) = notes.get(*j)
                    && at as usize <= a
                {
                    if let BlockEvent::NoteOn { id, legato, .. } = e {
                        if !legato {
                            self.o.start(vi, phases(id, self.u).1);
                        }
                        self.o.trigger(vi);
                        let f = self.filt(io.ins, vi, a);
                        self.o.filter(vi, f);
                    }
                    *j += 1;
                }
            }
            // 制御ブロックの頭: 鳴っている声のフィルタの係数 (前半が決め直した値)
            if head {
                for vi in 0..n {
                    if io.ins[self.off[P_ON] + vi][a] != 0.0 {
                        let f = self.filt(io.ins, vi, a);
                        self.o.filter(vi, f);
                    }
                }
            }
            self.render(io, a, b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::{CTRL, port_sizes};

    const SR: f32 = 48_000.0;

    fn text(s: &str) -> Value {
        Value::Text(s.into())
    }

    /// desc の既定値に、synth の表の同じ名前・同じ型の値と more を上書きした表
    fn fill(desc: &[ParamDesc], synth: &ParamMap, more: &[(&'static str, Value)]) -> ParamMap {
        let mut m = ParamMap::defaults(desc);
        for (k, v) in m.0.iter_mut() {
            if let Some(x) = synth.get(k)
                && std::mem::discriminant(x) == std::mem::discriminant(v)
            {
                *v = x.clone();
            }
            if let Some((_, x)) = more.iter().find(|(n, _)| n == k) {
                *v = x.clone();
            }
        }
        m
    }

    /// 中のノード 1 つ (種類・表・出力のチャンネルの頭・出力の置き場)
    struct Inner {
        id: &'static str,
        kind: &'static dyn NodeKind,
        map: ParamMap,
        node: Box<dyn Node>,
        off: Vec<usize>,
        outs: Vec<Vec<f32>>,
        ev: Vec<Vec<(u32, BlockEvent)>>,
    }

    /// 出来事 (曲頭からの位置): ノート、または名前で引く数値のオートメーション
    #[derive(Clone, Copy)]
    enum Ev {
        Note(BlockEvent),
        Set(&'static str, f32),
    }

    /// 本体の描画と同じ形 (ブロックごとに、制御ブロックの頭に set → Control、ノートは別の口) で、まとめた形と
    /// 分けた形 (WIRES のとおりにつないだ 5 つ) を描き、左右を返す
    fn render(
        set: &[(&'static str, Value)],
        evs: &[(usize, Ev)],
        len: usize,
        blocks: &[usize],
    ) -> [Vec<f32>; 4] {
        let mut sm = ParamMap::defaults(synth_params());
        for (n, v) in set {
            sm.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = v.clone();
        }
        let voices = sm.int("voices").unwrap();
        let lanes = voices * sm.int("unison").unwrap();
        let mut whole = WHOLE.create(&sm, SR, 7).unwrap();
        let mut inner: Vec<Inner> = BUNDLE
            .nodes
            .iter()
            .map(|&(id, k)| {
                let kind: &'static dyn NodeKind = match k {
                    "synth/ctl" => &CTL,
                    "synth/out" => &OUT,
                    _ => OSCS.iter().find(|o| o.name == k).unwrap(),
                };
                let l = if id == "osc" { lanes } else { voices };
                let map = fill(
                    kind.params(),
                    &sm,
                    &[("voices", Value::Int(voices)), ("lanes", Value::Int(l))],
                );
                let (ch, ne) = port_sizes(&map, kind.outputs()).unwrap();
                Inner {
                    id,
                    kind,
                    node: kind.create(&map, SR, 7).unwrap(),
                    off: offsets(kind.outputs(), &map).unwrap(),
                    outs: vec![vec![0.0; MAX_BLOCK]; ch],
                    ev: vec![vec![]; ne],
                    map,
                }
            })
            .collect();
        let mut out = [vec![], vec![], vec![], vec![]];
        let (mut t, mut bi) = (0, 0);
        while t < len {
            let n = blocks[bi % blocks.len()].min(len - t);
            bi += 1;
            // ノート (このブロックの中) と、ノードごとの set・control
            let notes: Vec<(u32, BlockEvent)> = evs
                .iter()
                .filter(|e| (t..t + n).contains(&e.0))
                .filter_map(|&(at, e)| match e {
                    Ev::Note(x) => Some(((at - t) as u32, x)),
                    _ => None,
                })
                .collect();
            let ctl_ev = |desc: &[ParamDesc]| {
                let mut v = vec![];
                for at in (0..n).step_by(CTRL) {
                    // 制御ブロックの頭に、その制御ブロックの中のオートメーションを set で
                    for &(a, e) in evs {
                        if let Ev::Set(name, x) = e
                            && a / CTRL == (t + at) / CTRL
                            && let Some(i) = desc.iter().position(|d| d.name == name)
                        {
                            v.push((at as u32, BlockEvent::Set(i as u32, x)));
                        }
                    }
                    let frame = (t + at) as u64;
                    v.push((
                        at as u32,
                        BlockEvent::Control(Ctx {
                            sr: SR,
                            spb: SR / 2.0,
                            beat: frame as f64 / (SR / 2.0) as f64,
                            frame,
                        }),
                    ));
                }
                v
            };
            let mut l = vec![0.0; n];
            let mut r = vec![0.0; n];
            {
                let ein: [&[(u32, BlockEvent)]; 1] = [&notes];
                let mut o: Vec<&mut [f32]> = vec![&mut l, &mut r];
                whole.run(
                    &mut NodeIo {
                        n,
                        ins: &[],
                        outs: &mut o,
                        ev_in: &ein,
                        ev_out: &mut [],
                    },
                    &ctl_ev(synth_params()),
                );
            }
            out[0].extend_from_slice(&l);
            out[1].extend_from_slice(&r);
            for i in 0..inner.len() {
                let (done, rest) = inner.split_at_mut(i);
                let x = &mut rest[0];
                // 入力: WIRES のつなぐ先がこのノードのもの
                let mut vin: Vec<&[f32]> = vec![];
                let mut ein: Vec<&[(u32, BlockEvent)]> = vec![];
                for d in x.kind.inputs() {
                    let k = ibgm_sdk::count(&x.map, d).unwrap() as usize;
                    let to = format!("{}:{}", x.id, d.name);
                    let from = WIRES.iter().find(|w| w.0 == to).map(|w| w.1);
                    let (sid, sp) = from.unwrap().split_once(':').unwrap();
                    if sid == "in" {
                        ein.push(&notes);
                        continue;
                    }
                    let s = done.iter().find(|y| y.id == sid).unwrap();
                    let si = s.kind.outputs().iter().position(|p| p.name == sp).unwrap();
                    let sd = &s.kind.outputs()[si];
                    assert_eq!(
                        ibgm_sdk::count(&s.map, sd).unwrap() as usize,
                        k,
                        "{to} ← {sp}"
                    );
                    assert_eq!(sd.ty, d.ty, "{to}");
                    if d.ty == PortType::Events {
                        let e0: usize = s.kind.outputs()[..si]
                            .iter()
                            .filter(|p| p.ty == PortType::Events)
                            .map(|p| ibgm_sdk::count(&s.map, p).unwrap() as usize)
                            .sum();
                        ein.extend(s.ev[e0..e0 + k].iter().map(|v| &v[..]));
                    } else {
                        let c = s.off[si];
                        vin.extend(
                            s.outs[c..c + k * ibgm_sdk::channels(d.ty)]
                                .iter()
                                .map(|v| &v[..n]),
                        );
                    }
                }
                let ev = ctl_ev(x.kind.params());
                x.ev.iter_mut().for_each(|v| v.clear());
                let mut o: Vec<&mut [f32]> = x.outs.iter_mut().map(|v| &mut v[..n]).collect();
                x.node.run(
                    &mut NodeIo {
                        n,
                        ins: &vin,
                        outs: &mut o,
                        ev_in: &ein,
                        ev_out: &mut x.ev,
                    },
                    &ev,
                );
            }
            let post = inner.last().unwrap();
            out[2].extend_from_slice(&post.outs[0][..n]);
            out[3].extend_from_slice(&post.outs[1][..n]);
            t += n;
        }
        out
    }

    fn on(at: usize, id: u32, midi: f32, legato: bool) -> (usize, Ev) {
        (
            at,
            Ev::Note(BlockEvent::NoteOn {
                id,
                midi: Some(midi),
                vel: 0.4 + (id % 5) as f32 * 0.12,
                legato,
                len: 4000,
            }),
        )
    }

    fn off(at: usize, id: u32) -> (usize, Ev) {
        (at, Ev::Note(BlockEvent::NoteOff(id)))
    }

    /// 重なるノート (声を奪う)・ブロックの頭と途中・同じ位置の離して押す・オートメーション
    fn score() -> Vec<(usize, Ev)> {
        let mut v = vec![];
        for i in 0..14u32 {
            let at = i as usize * 1500 + (i as usize % 3) * 37;
            v.push(on(at, i + 1, 48.0 + (i * 5 % 19) as f32, i % 4 == 3));
            v.push(off(at + 2600 + (i as usize % 2) * 4100, i + 1));
        }
        v.push(on(9000, 100, 60.0, false));
        v.push(off(9000, 99));
        v.push((3000, Ev::Set("filter.cutoff", 900.0)));
        v.push((7011, Ev::Set("filter.cutoff", 3000.0)));
        v.push((5000, Ev::Set("fm_ratio", 2.5)));
        v.push((6100, Ev::Set("osc2_level", 0.3)));
        v.push((6500, Ev::Set("noise", 0.05)));
        v.sort_by_key(|e| e.0);
        v
    }

    fn mods(list: &[(&'static str, &'static str, f32)]) -> Vec<(&'static str, Value)> {
        const S: [&str; 6] = [
            "mods.0.src",
            "mods.1.src",
            "mods.2.src",
            "mods.3.src",
            "mods.4.src",
            "mods.5.src",
        ];
        const D: [&str; 6] = [
            "mods.0.dst",
            "mods.1.dst",
            "mods.2.dst",
            "mods.3.dst",
            "mods.4.dst",
            "mods.5.dst",
        ];
        const P: [&str; 6] = [
            "mods.0.depth",
            "mods.1.depth",
            "mods.2.depth",
            "mods.3.depth",
            "mods.4.depth",
            "mods.5.depth",
        ];
        let mut v = vec![];
        for (i, (s, d, x)) in list.iter().enumerate() {
            v.push((S[i], text(s)));
            v.push((D[i], text(d)));
            v.push((P[i], Value::Num(*x)));
        }
        v
    }

    /// まとめた形と分けた形が 1 ビット同じ (シンセの機能を一通り: ユニゾン・osc2・サブ・FM・ノイズ・フィルタの全部の型・
    /// 歪みの 4 倍・グライド・声の奪い合い・LFO・ステップ・量子化・amp / pan の変調)。ブロックの区切り方にも依らない
    #[test]
    fn whole_and_split_match() {
        let n = |x: f32| Value::Num(x);
        let i = |x: i64| Value::Int(x);
        let mut cases: Vec<Vec<(&'static str, Value)>> = vec![];
        for (k, mode) in FilterMode::NAMES.iter().enumerate() {
            let mut c = vec![
                (
                    "osc",
                    text(
                        [
                            "saw", "square", "pulse", "triangle", "fm", "ks", "saw", "sine",
                        ][k % 8],
                    ),
                ),
                ("filter.mode", text(mode)),
                ("filter.cutoff", n(1800.0)),
                ("filter.reso", n(0.5)),
                ("filter.env", n(2.0)),
                ("filter.lfo_depth", n(0.5)),
                ("filter.vowel", n(1.3)),
                ("unison", i([7, 1, 3, 2][k % 4])),
                ("voices", i([3, 4, 8, 2][k % 4])),
                ("osc2_level", n(0.4)),
                ("osc2", text(["square", "saw", "noise", "sine"][k % 4])),
                ("osc2_pitch", n(7.03)),
                ("osc2_pan", n([0.0, 0.3][k % 2])),
                ("osc2_decay", n([0.0, 0.2, 0.0][k % 3])),
                ("sub", n(0.5)),
                ("sub_wave", text(["sine", "square", "lfsr"][k % 3])),
                ("sub_pan", n([0.0, -0.4][k % 2])),
                ("sub_decay", n([0.3, 0.0][k % 2])),
                ("noise", n(0.08)),
                ("noise_decay", n([0.0, 0.1][k % 2])),
                ("noise_floor", n(0.2)),
                ("fm_index", n(2.0)),
                ("pw_steps", i([0, 8][k % 2])),
                ("filter.drive", n([0.0, 1.5, 0.0, 0.0][k % 4])),
                ("oversample", Value::Bool(k % 3 == 1)),
                ("osc_bits", i([0, 0, 6][k % 3])),
                ("env_bits", i([0, 4][k % 2])),
                ("uni_taper", n(0.5)),
                ("uni_mix", n(0.6)),
                ("step.v0", n(0.5)),
                ("step.v1", n(-0.3)),
                ("step.v3", n(0.8)),
                ("lfo1.rate", n(3.0)),
                ("lfo2.wave", text("random")),
                ("lfo2.rate", n(7.0)),
                ("lfo1.delay", n(0.05)),
            ];
            c.extend(mods(&[
                ("lfo1", "pitch", 0.2),
                ("lfo2", ["pan", "amp", "cutoff", "pw"][k % 4], 0.5),
                ("env2", ["pw", "fm", "detune", "decay"][k % 4], 0.4),
                ("step", ["reso", "vowel", "cutoff", "amp"][k % 4], 0.6),
                ("velocity", "amp", -0.3),
                (["random", "keytrack"][k % 2], "decay", 0.5),
            ]));
            cases.push(c);
        }
        // モノ (レガートでグライド)・アルペジオ
        cases.push(vec![
            ("voices", i(1)),
            ("glide", n(0.08)),
            ("unison", i(5)),
            ("detune", n(0.3)),
            ("detune_shape", n(1.45)),
            ("filter.mode", text("lp24")),
            ("filter.drive", n(0.8)),
        ]);
        cases.push(vec![
            ("voices", i(2)),
            ("arp", text("0,4,7")),
            ("arp_rate", n(20.0)),
        ]);
        let ev = score();
        let len = 24_000;
        for (ci, c) in cases.iter().enumerate() {
            let a = render(c, &ev, len, &[MAX_BLOCK]);
            let b = render(c, &ev, len, &[96, 32, 256, 160, 64]);
            let bits = |x: &[f32]| x.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
            assert!(a[0].iter().any(|x| *x != 0.0), "case {ci}: 無音");
            for (j, (x, y)) in a.iter().zip(&b).enumerate() {
                assert_eq!(bits(x), bits(y), "case {ci}: 区切り方 ({j})");
            }
            for c in 0..2 {
                let p = a[c]
                    .iter()
                    .zip(&a[c + 2])
                    .position(|(x, y)| x.to_bits() != y.to_bits());
                assert_eq!(p, None, "case {ci}: まとめた形と分けた形 (ch {c})");
            }
        }
    }
}
