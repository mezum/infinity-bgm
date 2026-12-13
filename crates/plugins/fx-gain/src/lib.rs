//! 音量を変えるだけのエフェクト (`type: example/basic/gain`)。第三者の WASM プラグインの見本。
//! 普通の Rust で `ibgm-sdk` の trait を実装し、最後の 1 行 (`export_plugin!`) で WASM の入口を作る。
//! `fail` は本体の失敗の扱いを確かめるためのもの (panic = トラップ、hang = 時間切れ)

use ibgm_sdk::{Ctx, Effect, EffectKind, Param, ParamDesc, ParamMap, Registry};

pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Gain)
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
    fn create(&self, p: &ParamMap, _: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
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
