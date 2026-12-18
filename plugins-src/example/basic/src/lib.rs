//! 第三者の WASM プラグインの見本。普通の Rust で `ibgm-sdk` の trait を実装し、`export_plugin!` の 1 行で WASM の入口を作る。
//! - 音量を変えるだけのエフェクト (`type: example/basic/gain`)。`fail` は本体の失敗の扱いを確かめるためのもの
//!   (panic = トラップ、hang = 時間切れ)
//! - 複数の出力を持つノード (`type: example/basic/split`): 入力の中央 (`mid`) と、音量を番号ごとに変えた写し (`copy[0]`〜)

use ibgm_sdk::{
    BlockEvent, Channels, Count, Ctx, Effect, EffectKind, Node, NodeIo, NodeKind, Param, ParamDesc,
    ParamMap, PortDesc, PortType, Registry,
};

pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Gain)?;
    r.add_node(&Split)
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
