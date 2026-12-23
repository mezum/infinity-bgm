//! トーキングベース (docs/sound_issues_plan.md P14 の B)。使うジャンル: melodic-dubstep (2 回目以降のドロップの応答のベース)。
//! のこぎり波を母音のフォルマント (`filter.mode: formant`) に通し、ステップ型 LFO で母音を 8 分ごとに切り替える ([`VOWELS`])。
//! 音源は `vocal_chop` の細いパルスではない: ベースの高さ (中央 110 Hz) では幅 8 % のパルスの倍音の谷 (12.5 倍音) が
//! 第 2 フォルマントの辺りに来て、イの前寄りの差が縮む。表 `vowel` のウェーブテーブルはさらに縮む (数は計画の文書)。
//! 発音の頭は `env2` で母音の表の 2 つ先から開く (ア ← イ = 「ヤ」、イ ← オ ← ウ = 「ヨイ」の「イ」)。
//! ここを変えると使っているジャンルの曲が変わる

use crate::compose::Rng;
use crate::compose::sound::adsr;
use crate::synth::{
    EnvParams, FilterMode, ModDst, ModRoute, ModSrc, StepParams, SynthParams, Wave,
};

/// 1 小節の母音 (8 分 × 8。0 = A・2 = I・3 = O)。表の並び (A E I O U) で近い母音どうしを行き来する
/// (間の母音を通るので、A → O や U → A のように遠いと別の母音が挟まって聞こえる)
pub const VOWELS: &[[u8; 8]] = &[
    [0, 2, 0, 2, 0, 2, 0, 2],
    [3, 2, 0, 2, 3, 2, 0, 2],
    [2, 0, 2, 0, 2, 0, 2, 0],
];

/// トーキングベースのシンセ。母音の並びは [`VOWELS`] から `rng` (呼ぶ側の専用の系列) で 1 つ
pub fn talking_bass(rng: &mut Rng) -> SynthParams {
    let vowels = rng.pick(VOWELS);
    let mut s = SynthParams {
        osc: Wave::Saw,
        voices: 1,
        glide: 0.03,
        unison: 3,
        detune: 0.1,
        ..Default::default()
    };
    adsr(&mut s, 0.003, 0.3, 0.85, 0.06);
    (s.filter.mode, s.filter.reso) = (FilterMode::Formant, 0.5);
    s.step = StepParams {
        rate: 0.5,
        len: 8,
        values: vowels.iter().map(|&v| v as f32 / 4.0).collect(),
        glide: 0.3,
    };
    s.env2 = EnvParams {
        attack: 0.001,
        decay: 0.07,
        sustain: 0.0,
        release: 0.05,
    };
    for (src, depth) in [(ModSrc::Step, 4.0), (ModSrc::Env2, 2.0)] {
        s.mods.push(ModRoute {
            src,
            dst: ModDst::Vowel,
            depth,
        });
    }
    s
}
