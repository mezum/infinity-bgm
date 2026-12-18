//! ハードクリップの歪み (`type: hardclip`)。最初のエフェクトプラグイン (docs/plugins.md の段 2a)。
//! 第三者が書くのと同じ形 (依存は `ibgm-sdk` と、4 倍オーバーサンプリングの部品の `ibgm-dsp`)。
//!
//! y = clamp(x × drive + bias, −ceiling, ceiling) − clamp(bias, −ceiling, ceiling) を mix の割合で混ぜる。
//! bias を 0 以外にすると片側だけ先に潰れる非対称の歪み (偶数次の倍音) になる。bias の分は引き戻すので、無音は無音のまま。
//! `oversample: true` で 4 倍のレートで処理する (折り返しが減る。64 サンプル遅れる)

use ibgm_dsp::os::{OS4_DELAY, Os4};
use ibgm_sdk::{Ctx, Effect, EffectKind, Param, ParamDesc, ParamMap, Registry};

/// 本体の登録簿に足す (本体が起動時に 1 回呼ぶ)
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&HardClip)
}

ibgm_sdk::export_plugin!(register);

struct HardClip;

/// 並びは [`Clip::set`] の番号と同じ
const PARAMS: &[ParamDesc] = &[
    // 入力ゲイン (倍)
    ParamDesc {
        name: "drive",
        default: Param::Num(1.0),
    },
    // クリップする高さ (線形、0 より大きい)
    ParamDesc {
        name: "ceiling",
        default: Param::Num(1.0),
    },
    // クリップの前に足す直流 (非対称にする)
    ParamDesc {
        name: "bias",
        default: Param::Num(0.0),
    },
    // 歪ませた音の割合 (0〜1)
    ParamDesc {
        name: "mix",
        default: Param::Num(1.0),
    },
    // 4 倍オーバーサンプリング
    ParamDesc {
        name: "oversample",
        default: Param::Bool(false),
    },
];

impl EffectKind for HardClip {
    fn name(&self) -> &str {
        "hardclip"
    }

    fn params(&self) -> &[ParamDesc] {
        PARAMS
    }

    fn create(&self, p: &ParamMap, _sr: f32) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(Clip {
            v: [
                p.num("drive")?,
                p.num("ceiling")?,
                p.num("bias")?,
                p.num("mix")?,
            ],
            os: p.flag("oversample")?.then(Default::default),
        }))
    }
}

/// v は [drive, ceiling, bias, mix]。状態は `oversample` のときのフィルタだけ
struct Clip {
    v: [f32; 4],
    os: Option<[Os4; 2]>,
}

impl Effect for Clip {
    /// `oversample` の 4 倍の往復の分
    fn latency(&self) -> u32 {
        if self.os.is_some() {
            OS4_DELAY as u32
        } else {
            0
        }
    }
    fn set(&mut self, index: usize, v: f32) {
        self.v[index] = v;
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {
        let [drive, ceiling, bias, mix] = self.v;
        let c = ceiling.max(1e-6);
        let mix = mix.clamp(0.0, 1.0);
        let off = bias.clamp(-c, c);
        let f = move |x: f32| x + ((x * drive + bias).clamp(-c, c) - off - x) * mix;
        match &mut self.os {
            None => l.iter_mut().chain(r.iter_mut()).for_each(|x| *x = f(*x)),
            Some([ol, or]) => {
                l.iter_mut().for_each(|x| *x = ol.run(*x, f));
                r.iter_mut().for_each(|x| *x = or.run(*x, f));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::{CTRL, Value};

    fn run(set: &[(&'static str, f32)], x: &[f32]) -> Vec<f32> {
        let mut p = ParamMap::defaults(PARAMS);
        for (n, v) in set {
            p.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = Value::Num(*v);
        }
        let mut fx = HardClip.create(&p, 48_000.0).unwrap();
        let (mut l, mut r) = (x.to_vec(), x.to_vec());
        for (i, (bl, br)) in l.chunks_mut(CTRL).zip(r.chunks_mut(CTRL)).enumerate() {
            let ctx = Ctx {
                sr: 48_000.0,
                spb: 24_000.0,
                beat: 0.0,
                frame: (i * CTRL) as u64,
            };
            fx.control(&ctx);
            fx.process(bl, br, None, &ctx);
        }
        assert_eq!(l, r);
        l
    }

    #[test]
    fn clips_at_ceiling_after_drive() {
        let x: Vec<f32> = (0..200).map(|i| (i as f32 * 0.1).sin() * 0.8).collect();
        let y = run(&[("drive", 2.0), ("ceiling", 0.5)], &x);
        for (a, b) in x.iter().zip(&y) {
            assert_eq!(*b, (a * 2.0).clamp(-0.5, 0.5));
        }
        // 既定値 (drive 1・ceiling 1) は ±1 に収まる信号を変えない
        assert_eq!(run(&[], &x), x);
        // mix 0.5 は元の音と半々
        let h = run(&[("drive", 2.0), ("ceiling", 0.5), ("mix", 0.5)], &x);
        for ((a, b), c) in x.iter().zip(&y).zip(&h) {
            assert!((c - (a + b) / 2.0).abs() < 1e-6);
        }
    }

    #[test]
    fn bias_clips_one_side_first() {
        // bias 0.3・ceiling 0.5: 正側は 0.2 で、負側は −0.8 で潰れる (その間はそのまま)
        let y = run(&[("ceiling", 0.5), ("bias", 0.3)], &[0.6, -0.6, 0.1, -0.9]);
        let want = [0.2, -0.6, 0.1, -0.8];
        for (a, b) in y.iter().zip(want) {
            assert!((a - b).abs() < 1e-6, "{y:?}");
        }
    }

    #[test]
    fn silence_stays_silent() {
        let y = run(
            &[("drive", 8.0), ("ceiling", 0.3), ("bias", 0.2)],
            &[0.0; 100],
        );
        assert!(y.iter().all(|v| *v == 0.0), "{y:?}");
    }
}
