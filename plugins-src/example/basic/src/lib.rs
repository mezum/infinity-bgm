//! 第三者の WASM プラグインの見本。普通の Rust で `ibgm-sdk` の trait を実装し、`export_plugin!` の 1 行で WASM の入口を作る。
//! - 音量を変えるだけのエフェクト (`type: example/basic/gain`)。`fail` は本体の失敗の扱いを確かめるためのもの
//!   (panic = トラップ、hang = 時間切れ)
//! - 複数の出力を持つノード (`type: example/basic/split`): 入力の中央 (`mid`) と、音量を番号ごとに変えた写し (`copy[0]`〜)
//! - bundle (`type: example/basic/amps`): 音量のノード `example/basic/amp` を 3 段 (a → mid → b)。真ん中は差し込み口 `mid`。
//!   まとめたノードは 3 段を 1 つにした `example/basic/amp3` (同じ順番で掛けるので 1 ビット同じ)
//! - シンセの差し込み口 (`osc`・`osc2`・`sub`) に指すオシレータ (`type: example/basic/sine`): 声ごと・ユニゾンごとのサイン波。
//!   口の形は docs/osc_plugin.md 2.3 (入力は位相の増分、出力は声 × 4 本の内側のサンプル)

use ibgm_sdk::{
    BlockEvent, BundleDesc, Channels, Count, Ctx, Effect, EffectKind, Node, NodeIo, NodeKind,
    Param, ParamDesc, ParamMap, PortDesc, PortType, Registry, Slot,
};

pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Gain)?;
    r.add_node(&Split)?;
    r.add_node(&Amp("example/basic/amp", 1))?;
    r.add_node(&Amp("example/basic/amp3", 3))?;
    r.add_node(&Sine)?;
    r.add_bundle(&AMPS)
}

const AUDIO: &[PortDesc] = &[PortDesc::stereo("audio")];
const GAIN: &[ParamDesc] = &[ParamDesc {
    name: "gain",
    default: Param::Num(1.0),
}];

/// 音量を 3 段。真ん中 (`mid`) は差し込み口
static AMPS: BundleDesc = BundleDesc {
    name: "example/basic/amps",
    params: GAIN,
    inputs: AUDIO,
    outputs: AUDIO,
    nodes: &[
        ("a", "example/basic/amp"),
        ("mid", "example/basic/amp"),
        ("b", "example/basic/amp"),
    ],
    wires: &[
        ("a:audio", "in:audio"),
        ("mid:audio", "a:audio"),
        ("b:audio", "mid:audio"),
        ("out:audio", "b:audio"),
    ],
    slots: &[Slot {
        port: "mid",
        node: "mid",
    }],
    fast: Some("example/basic/amp3"),
    inst_seed: false,
};

/// 音量を `.1` 回掛けるノード (オートメーションは次の制御ブロックから)
struct Amp(&'static str, usize);

impl NodeKind for Amp {
    fn name(&self) -> &str {
        self.0
    }
    fn params(&self) -> &[ParamDesc] {
        GAIN
    }
    fn inputs(&self) -> &[PortDesc] {
        AUDIO
    }
    fn outputs(&self) -> &[PortDesc] {
        AUDIO
    }
    fn create(&self, p: &ParamMap, _: f32, _: u32) -> Result<Box<dyn Node>, String> {
        Ok(Box::new(AmpRt {
            times: self.1,
            gain: p.num("gain")?,
            next: p.num("gain")?,
        }))
    }
}

struct AmpRt {
    times: usize,
    gain: f32,
    next: f32,
}

impl Node for AmpRt {
    fn set(&mut self, _: usize, v: f32) {
        self.next = v;
    }
    fn control(&mut self, _: &Ctx) {
        self.gain = self.next;
    }
    fn run(&mut self, io: &mut NodeIo, ev: &[(u32, BlockEvent)]) {
        let mut k = 0;
        for i in 0..io.n {
            while let Some(&(at, e)) = ev.get(k)
                && at as usize <= i
            {
                match e {
                    BlockEvent::Set(j, v) => self.set(j as usize, v),
                    BlockEvent::Control(c) => self.control(&c),
                    _ => {}
                }
                k += 1;
            }
            for c in 0..2 {
                let mut x = io.ins[c][i];
                for _ in 0..self.times {
                    x *= self.gain;
                }
                io.outs[c][i] = x;
            }
        }
    }
}

/// サインのオシレータ。`voices`・`lanes` (= 声 × ユニゾン) は bundle がつなぐ相手から決める
struct Sine;

const fn port(name: &'static str, channels: Channels, count: &'static str) -> PortDesc {
    PortDesc {
        name,
        ty: PortType::Value { channels },
        count: Count::Param(count),
        required: false,
    }
}

const SINE_IN: &[PortDesc] = &[
    PortDesc {
        name: "notes",
        ty: PortType::Events,
        count: Count::Param("voices"),
        required: false,
    },
    port("on", Channels::Mono, "voices"),
    port("inc", Channels::Mono, "lanes"),
    port("gain", Channels::Stereo, "lanes"),
];
const SINE_OUT: &[PortDesc] = &[port("audio", Channels::Stereo, "voices*4")];
const SINE_PARAMS: &[ParamDesc] = &[
    ParamDesc {
        name: "voices",
        default: Param::Int(1),
    },
    ParamDesc {
        name: "lanes",
        default: Param::Int(1),
    },
];

impl NodeKind for Sine {
    fn name(&self) -> &str {
        "example/basic/sine"
    }
    fn params(&self) -> &[ParamDesc] {
        SINE_PARAMS
    }
    fn inputs(&self) -> &[PortDesc] {
        SINE_IN
    }
    fn outputs(&self) -> &[PortDesc] {
        SINE_OUT
    }
    fn create(&self, p: &ParamMap, _: f32, _: u32) -> Result<Box<dyn Node>, String> {
        let (v, l) = (p.int("voices")? as usize, p.int("lanes")? as usize);
        Ok(Box::new(SineRt {
            voices: v,
            phase: vec![0.0; l],
        }))
    }
}

struct SineRt {
    voices: usize,
    /// ユニゾンごとの位相 (周期)
    phase: Vec<f32>,
}

impl Node for SineRt {
    fn set(&mut self, _: usize, _: f32) {}
    /// 内側のサンプル 4 つを出力の 1 サンプルに並べる (声の始まり (`NoteOn` の `legato: false`) で位相を 0 に)
    fn run(&mut self, io: &mut NodeIo, _: &[(u32, BlockEvent)]) {
        let (v, l) = (self.voices, self.phase.len());
        let u = l / v;
        let (on, inc, gain) = (0, v, v + l);
        let mut j = vec![0; v];
        for s in 0..io.n {
            for vi in 0..v {
                while let Some(&(at, e)) = io.ev_in[vi].get(j[vi])
                    && at as usize <= s
                {
                    if let BlockEvent::NoteOn { legato: false, .. } = e {
                        self.phase[vi * u..(vi + 1) * u].fill(0.0);
                    }
                    j[vi] += 1;
                }
                let sounding = io.ins[on + vi][s] != 0.0;
                for p in 0..4 {
                    let (mut x, mut y) = (0.0, 0.0);
                    for k in vi * u..(vi + 1) * u {
                        if sounding {
                            let a = (self.phase[k] * std::f32::consts::TAU).sin();
                            x += a * io.ins[gain + 2 * k][s];
                            y += a * io.ins[gain + 2 * k + 1][s];
                            self.phase[k] = (self.phase[k] + io.ins[inc + k][s]).fract();
                        }
                    }
                    io.outs[(vi * 4 + p) * 2][s] = x;
                    io.outs[(vi * 4 + p) * 2 + 1][s] = y;
                }
            }
        }
    }
}

ibgm_sdk::export_plugin!(register);

struct Gain;

const PARAMS: &[ParamDesc] = &[
    ParamDesc {
        name: "gain",
        default: Param::Num(1.0),
    },
    ParamDesc {
        name: "fail",
        default: Param::Choice("none", &["none", "panic", "hang"]),
    },
];

impl EffectKind for Gain {
    fn name(&self) -> &str {
        "example/basic/gain"
    }
    fn params(&self) -> &[ParamDesc] {
        PARAMS
    }
    fn create(&self, p: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(Run {
            gain: p.num("gain")?,
            fail: p.text("fail")?.to_string(),
        }))
    }
}

struct Run {
    gain: f32,
    fail: String,
}

impl Effect for Run {
    fn set(&mut self, _: usize, v: f32) {
        self.gain = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        match self.fail.as_str() {
            "panic" => panic!("見本の失敗"),
            #[allow(clippy::empty_loop)]
            "hang" => loop {},
            _ => {}
        }
        for x in l.iter_mut().chain(r.iter_mut()) {
            *x *= self.gain;
        }
    }
}

struct Split;

impl NodeKind for Split {
    fn name(&self) -> &str {
        "example/basic/split"
    }
    fn params(&self) -> &[ParamDesc] {
        &[
            ParamDesc {
                name: "gain",
                default: Param::Num(1.0),
            },
            ParamDesc {
                name: "copies",
                default: Param::Int(2),
            },
        ]
    }
    fn inputs(&self) -> &[PortDesc] {
        const I: &[PortDesc] = &[PortDesc::stereo("audio")];
        I
    }
    fn outputs(&self) -> &[PortDesc] {
        const O: &[PortDesc] = &[
            PortDesc::one(
                "mid",
                PortType::Value {
                    channels: Channels::Mono,
                },
            ),
            PortDesc {
                count: Count::Param("copies"),
                ..PortDesc::stereo("copy")
            },
        ];
        O
    }
    fn create(&self, p: &ParamMap, _: f32, _: u32) -> Result<Box<dyn Node>, String> {
        Ok(Box::new(SplitRt {
            gain: p.num("gain")?,
            next: p.num("gain")?,
        }))
    }
}

struct SplitRt {
    /// いまの音量と、次の制御ブロックからの音量
    gain: f32,
    next: f32,
}

impl Node for SplitRt {
    fn set(&mut self, _: usize, v: f32) {
        self.next = v;
    }
    fn control(&mut self, _: &Ctx) {
        self.gain = self.next;
    }
    /// io.ins = [left, right]、io.outs = [mid, copy[0] の left, right, copy[1] の left, right, …]
    fn run(&mut self, io: &mut NodeIo, ev: &[(u32, BlockEvent)]) {
        let mut k = 0;
        for i in 0..io.n {
            // 出来事 (set・control) はその位置で
            while let Some(&(at, e)) = ev.get(k)
                && at as usize <= i
            {
                match e {
                    BlockEvent::Set(j, v) => self.set(j as usize, v),
                    BlockEvent::Control(c) => self.control(&c),
                    _ => {}
                }
                k += 1;
            }
            let (l, r) = (io.ins[0][i], io.ins[1][i]);
            io.outs[0][i] = (l + r) * 0.5;
            for (c, o) in io.outs[1..].chunks_mut(2).enumerate() {
                let g = self.gain * (c + 1) as f32;
                o[0][i] = l * g;
                o[1][i] = r * g;
            }
        }
    }
}
