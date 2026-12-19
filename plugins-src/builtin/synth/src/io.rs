//! bundle の外でオシレータのノードを使うための変換のノード (docs/osc_plugin.md 2.6、O17):
//! - `osc-in`: `voices` の出力 (声ごとの `notes`・`pitch` (MIDI 番号)・`gate`・`velocity`) → オシレータの口
//!   (`notes`・`on`・`inc`・`base`・`duty`・`fm`・`gain`) と、声ごとの音量 `amp` (直線のアタック・リリース × ベロシティ)。内側のレートは 4 倍に固定 (O14)
//! - `osc-out`: オシレータの出力 (声 × 4 本の内側のサンプル) に声ごとの `amp` を掛け、声の番号の順に足して [`Down4`] で出力のレートのステレオに戻す
//!
//! 包絡を `osc-out` で声ごとに掛けるのは、声の頭と尾のクリックを消すため (声を足した後では声ごとに掛けられない)。
//! フィルタなどは `osc-out` の後ろに今ある配線のノードをつなぐ。

use super::split::{mono, port, stereo};
use super::*;
use ibgm_sdk::{BlockEvent, Node, NodeIo, NodeKind, PortDesc, PortType};

const V: &str = "voices";
const VU: &str = "voices*unison";

static OSC_IN: OscInKind = OscInKind;
static OSC_OUT: OscOutKind = OscOutKind;

pub(crate) fn register(r: &mut Registry) -> Result<(), String> {
    r.add_node(&OSC_IN)?;
    r.add_node(&OSC_OUT)
}

const fn num(name: &'static str, v: f32) -> ParamDesc {
    ParamDesc {
        name,
        default: Param::Num(v),
    }
}

const IN_PARAMS: &[ParamDesc] = &[
    ParamDesc {
        name: "voices",
        default: Param::Int(1),
    },
    ParamDesc {
        name: "unison",
        default: Param::Int(1),
    },
    num("detune", 0.15),
    num("spread", 0.8),
    num("duty", 0.5),
    num("fm", 0.0),
    num("attack", 0.005),
    num("release", 0.15),
];
const IN_IN: &[PortDesc] = &[
    port("notes", PortType::Events, V),
    mono("pitch", V),
    mono("gate", V),
    mono("velocity", V),
];
const IN_OUT: &[PortDesc] = &[
    port("notes", PortType::Events, V),
    mono("on", V),
    mono("amp", V),
    mono("inc", VU),
    mono("base", V),
    mono("duty", V),
    mono("fm", V),
    stereo("gain", VU),
];

struct OscInKind;

impl NodeKind for OscInKind {
    fn name(&self) -> &str {
        "osc-in"
    }
    fn params(&self) -> &[ParamDesc] {
        IN_PARAMS
    }
    fn inputs(&self) -> &[PortDesc] {
        IN_IN
    }
    fn outputs(&self) -> &[PortDesc] {
        IN_OUT
    }
    fn create(&self, m: &ParamMap, sr: f32, seed: u32) -> Result<Box<dyn Node>, String> {
        let (v, u) = (m.int("voices")?, m.int("unison")?);
        if !(1..=MAX_UNI as i64).contains(&u) || v < 1 {
            return Err(format!(
                "osc-in: unison は 1〜{MAX_UNI}、voices は 1 以上にしてください"
            ));
        }
        let (v, u) = (v as usize, u as usize);
        // ユニゾンの音程のずれ (半音) と左右の音量 (シンセの detune_shape 1・uni_mix 1 と同じ式)
        let (detune, spread) = (m.num("detune")?, m.num("spread")?);
        let norm = 1.0 / (u as f32).sqrt();
        let lanes: Vec<(f32, [f32; 2])> = (0..u)
            .map(|i| {
                let x = if u > 1 {
                    2.0 * i as f32 / (u - 1) as f32 - 1.0
                } else {
                    0.0
                };
                let pan = spread * x;
                (
                    (detune * x / 12.0).exp2(),
                    [(1.0 - pan).min(1.0) * norm, (1.0 + pan).min(1.0) * norm],
                )
            })
            .collect();
        let step = |s: f32| 1.0 / (s * sr).max(1.0);
        Ok(Box::new(OscIn {
            lanes,
            duty: m.num("duty")?,
            fm: m.num("fm")?,
            up: step(m.num("attack")?),
            down: step(m.num("release")?),
            sr,
            env: vec![0.0; v],
            seed,
            count: 0,
        }))
    }
}

struct OscIn {
    /// ユニゾンごとの (増分の倍率, 左右の音量)
    lanes: Vec<(f32, [f32; 2])>,
    duty: f32,
    fm: f32,
    /// 包絡の 1 サンプルの上がり・下がり
    up: f32,
    down: f32,
    sr: f32,
    /// 声ごとの包絡 (0〜1)
    env: Vec<f32>,
    seed: u32,
    /// 発音の数 (種を作る)
    count: u32,
}

impl Node for OscIn {
    fn set(&mut self, index: usize, v: f32) {
        match IN_PARAMS[index].name {
            "duty" => self.duty = v,
            "fm" => self.fm = v,
            _ => {}
        }
    }
    fn run(&mut self, io: &mut NodeIo, _: &[(u32, BlockEvent)]) {
        let (v, u) = (self.env.len(), self.lanes.len());
        let (pitch, gate, vel) = (0, v, 2 * v);
        let (on, amp, inc, base, duty, fm, gain) = (
            0,
            v,
            2 * v,
            2 * v + v * u,
            3 * v + v * u,
            4 * v + v * u,
            5 * v + v * u,
        );
        let mut j = vec![0; v];
        for s in 0..io.n {
            for vi in 0..v {
                while let Some(&(at, e)) = io.ev_in[vi].get(j[vi])
                    && at as usize <= s
                {
                    if let BlockEvent::NoteOn { midi, vel, len, .. } = e {
                        // 鳴っている声 (包絡が 0 でない) なら位相を続ける (奪い直し・レガート)
                        let legato = self.env[vi] > 0.0;
                        self.count = self.count.wrapping_add(1);
                        let id = self.seed.wrapping_add(self.count.wrapping_mul(0x9E37_79B9)) | 1;
                        io.ev_out[vi].push((
                            s as u32,
                            BlockEvent::NoteOn {
                                id,
                                midi,
                                vel,
                                legato,
                                len,
                            },
                        ));
                    }
                    j[vi] += 1;
                }
                let g = io.ins[gate + vi][s] > 0.0;
                let e = &mut self.env[vi];
                *e = if g {
                    (*e + self.up).min(1.0)
                } else {
                    (*e - self.down).max(0.0)
                };
                io.outs[on + vi][s] = (g || *e > 0.0) as u8 as f32;
                io.outs[amp + vi][s] = *e * io.ins[vel + vi][s];
                let hz = 440.0 * ((io.ins[pitch + vi][s] - 69.0) / 12.0).exp2();
                let b = (hz / (self.sr * OS as f32)).min(0.45);
                io.outs[base + vi][s] = b;
                io.outs[duty + vi][s] = self.duty;
                io.outs[fm + vi][s] = self.fm;
                for (i, (r, g)) in self.lanes.iter().enumerate() {
                    let k = vi * u + i;
                    io.outs[inc + k][s] = (b * r).min(0.45);
                    io.outs[gain + 2 * k][s] = g[0];
                    io.outs[gain + 2 * k + 1][s] = g[1];
                }
            }
        }
    }
}

const OUT_PARAMS: &[ParamDesc] = &[ParamDesc {
    name: "voices",
    default: Param::Int(1),
}];
const OUT_IN: &[PortDesc] = &[
    stereo("audio", "voices*4"),
    PortDesc {
        required: true,
        ..mono("amp", V)
    },
];
const OUT_OUT: &[PortDesc] = &[PortDesc::stereo("audio")];

struct OscOutKind;

impl NodeKind for OscOutKind {
    fn name(&self) -> &str {
        "osc-out"
    }
    fn params(&self) -> &[ParamDesc] {
        OUT_PARAMS
    }
    fn inputs(&self) -> &[PortDesc] {
        OUT_IN
    }
    fn outputs(&self) -> &[PortDesc] {
        OUT_OUT
    }
    fn create(&self, m: &ParamMap, _: f32, _: u32) -> Result<Box<dyn Node>, String> {
        Ok(Box::new(OscOut {
            voices: m.int("voices")?.max(1) as usize,
            down: [Down4::default(), Down4::default()],
        }))
    }
}

struct OscOut {
    voices: usize,
    down: [Down4; 2],
}

impl Node for OscOut {
    fn set(&mut self, _: usize, _: f32) {}
    fn latency(&self) -> u32 {
        DOWN4_DELAY as u32
    }
    fn run(&mut self, io: &mut NodeIo, _: &[(u32, BlockEvent)]) {
        let v = self.voices;
        let amp = 2 * v * OS;
        for s in 0..io.n {
            for c in 0..2 {
                let mut z = [0.0; OS];
                for vi in 0..v {
                    let a = io.ins[amp + vi][s];
                    for (p, z) in z.iter_mut().enumerate() {
                        *z += io.ins[(vi * OS + p) * 2 + c][s] * a;
                    }
                }
                io.outs[c][s] = self.down[c].push(z);
            }
        }
    }
}
