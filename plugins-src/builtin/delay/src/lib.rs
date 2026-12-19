//! 組み込みのエフェクト `delay` (`cargo xtask wasm` が plugins/builtin/delay/delay.wasm に置く)。
//! パラメータの並び (`ParamDesc`) は譜面の書き出しの順、処理の計算の順番は PCM を決める (変えると既存の曲の音が変わる)

use ibgm_dsp::flush;
use ibgm_dsp::params::num;
use ibgm_sdk::{Ctx, Effect, EffectKind, Param, ParamDesc, ParamMap, Registry};
use std::f32::consts::TAU;

/// テンポ同期ディレイ。time は拍 (0.75 = 付点 8 分)。帰還路に damp (ローパス) と lowcut (Hz、0 で無効)。
/// dry は元の音の量 (1 で従来どおり、0 でエコーだけ。共有のバスに置くとき)
pub struct Delay;

struct DelayFx {
    time: f32,
    feedback: f32,
    mix: f32,
    pingpong: bool,
    damp: f32,
    lowcut: f32,
    dry: f32,
    buf: [Vec<f32>; 2],
    w: usize,
    lp: [f32; 2],
    /// lowcut の 1 次ハイパス (x1, y1)
    hp: [[f32; 2]; 2],
}

impl EffectKind for Delay {
    fn name(&self) -> &str {
        "delay"
    }
    fn params(&self) -> &[ParamDesc] {
        const P: &[ParamDesc] = &[
            num("time", 0.75),
            num("feedback", 0.4),
            num("mix", 0.3),
            ParamDesc {
                name: "pingpong",
                default: Param::Bool(true),
            },
            num("damp", 0.3),
            num("lowcut", 0.0),
            num("dry", 1.0),
        ];
        P
    }
    fn create(&self, p: &ParamMap, sr: f32) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(DelayFx {
            time: p.num("time")?,
            feedback: p.num("feedback")?,
            mix: p.num("mix")?,
            pingpong: p.flag("pingpong")?,
            damp: p.num("damp")?,
            lowcut: p.num("lowcut")?,
            dry: p.num("dry")?,
            // 最大 4 秒
            buf: [
                vec![0.0; (sr * 4.0) as usize],
                vec![0.0; (sr * 4.0) as usize],
            ],
            w: 0,
            lp: [0.0; 2],
            hp: [[0.0; 2]; 2],
        }))
    }
}

impl Effect for DelayFx {
    fn set(&mut self, i: usize, v: f32) {
        *match i {
            0 => &mut self.time,
            1 => &mut self.feedback,
            2 => &mut self.mix,
            4 => &mut self.damp,
            5 => &mut self.lowcut,
            _ => &mut self.dry,
        } = v;
    }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, ctx: &Ctx) {
        let sr = ctx.sr;
        let (buf, w, lp, hp) = (&mut self.buf, &mut self.w, &mut self.lp, &mut self.hp);
        let len = buf[0].len();
        let d = ((self.time * ctx.spb) as usize).clamp(1, len - 1);
        let damp = self.damp.clamp(0.0, 0.99);
        let fb = self.feedback.clamp(0.0, 0.95);
        let hc = (self.lowcut > 0.0).then(|| (-TAU * self.lowcut.min(sr * 0.45) / sr).exp());
        for i in 0..l.len() {
            let ri = (*w + len - d) % len;
            let (yl, yr) = (buf[0][ri], buf[1][ri]);
            lp[0] += (yl - lp[0]) * (1.0 - damp);
            lp[1] += (yr - lp[1]) * (1.0 - damp);
            let mut f = *lp;
            if let Some(a) = hc {
                for ch in 0..2 {
                    let [x1, y1] = hp[ch];
                    let y = flush(a * (y1 + f[ch] - x1));
                    hp[ch] = [f[ch], y];
                    f[ch] = y;
                }
            }
            if self.pingpong {
                // 入力は左へ、帰還は左右を交差
                buf[0][*w] = (l[i] + r[i]) * 0.5 + f[1] * fb;
                buf[1][*w] = f[0] * fb;
            } else {
                buf[0][*w] = l[i] + f[0] * fb;
                buf[1][*w] = r[i] + f[1] * fb;
            }
            if self.dry != 1.0 {
                l[i] *= self.dry;
                r[i] *= self.dry;
            }
            l[i] += yl * self.mix;
            r[i] += yr * self.mix;
            *w = (*w + 1) % len;
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Delay)
}

ibgm_sdk::export_plugin!(register);
