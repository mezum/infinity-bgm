//! ボーカルチョップ風のリード (docs/sound_issues_plan.md P14 の C)。使うジャンル: future-bass (`lead`)。
//! 細いパルス (と 1 オクターブ下の弱いパルス) を母音のフォルマント (`filter.mode: formant`) に通し、ステップ型 LFO で
//! 母音を 16 分の格子で切り替える ([`SYLLABLES`])。声の断片を並べ替えて弾いたように聞こえる。
//!
//! 表 `vowel` のウェーブテーブルは使わない: 山が音の高さと同じ比で動き (基音 110 Hz のときに母音の位置)、リードの高さでは
//! 第 1 フォルマントが 2 kHz を超えて母音に聞こえない。フィルタの山は高さに対して [`TRACK`] の分だけ動く。
//! ここを変えると使っているジャンルの曲が変わる

use crate::compose::sound::{adsr, vibrato};
use crate::compose::{Builder, Rng};
use crate::fx::FxSpec;
use crate::score::{Follow, Instrument};
use crate::synth::{
    EnvParams, FilterMode, ModDst, ModRoute, ModSrc, StepParams, SynthParams, Wave,
};

/// 1 小節の音節 (16 分 × 16 の母音。0 = A・1 = E・2 = I・3 = O・4 = U)。境目は 4+4+3+3+2 の打点 (0・4・8・11・14)。
/// 同じ並びが毎小節戻るので、旋律が動いても「同じ歌詞の断片」に聞こえる。I・U は音量が小さいので短い所だけ
pub const SYLLABLES: &[[u8; 16]] = &[
    [0, 0, 0, 0, 1, 1, 1, 1, 3, 3, 3, 0, 0, 0, 2, 2],
    [3, 3, 3, 3, 0, 0, 0, 0, 1, 1, 1, 3, 3, 3, 0, 0],
    [1, 1, 1, 1, 0, 0, 0, 0, 2, 2, 2, 1, 1, 1, 3, 3],
    [0, 0, 0, 0, 3, 3, 3, 3, 1, 1, 1, 0, 0, 0, 4, 4],
];

/// 高さに対するフォルマントの動き (オクターブ / オクターブ。0 = 止まる、1 = サンプルの速さを変えたときと同じ)。
/// C4 で表 (テナー) のまま、C5 で 1.3 倍 (女声・子供の声の辺り)
pub const TRACK: f32 = 0.4;

/// パルスの幅
const DUTY: f32 = 0.08;

/// ボーカルチョップ風のリードのトラックを作る。母音の並びは [`SYLLABLES`] から `rng` (呼ぶ側の専用の系列) で 1 つ
pub fn vocal_chop(
    b: &mut Builder,
    track: &str,
    rng: &mut Rng,
    volume: f32,
    fx: Vec<FxSpec>,
    def: (Follow, i32),
) {
    let vowels = rng.pick(SYLLABLES);
    let mut s = SynthParams {
        // 声帯の代わりの細いパルス (倍音がほぼ平ら。フォルマントの表の音量は平らな音源が前提で、のこぎり波では
        // 第 2 フォルマントがさらに 10 dB 以上小さくなり、エとイがウに聞こえる)
        osc: Wave::Pulse,
        duty: DUTY,
        voices: 3,
        unison: 3,
        detune: 0.1,
        spread: 0.5,
        // 1 オクターブ下を重ねて倍音の間隔を半分にする (高い音でもフォルマントの山に当たる倍音がある)
        osc2: Wave::Pulse,
        osc2_pitch: -12.0,
        osc2_level: 0.5,
        // 頭の子音代わりの短い息
        noise: 0.25,
        noise_decay: 0.04,
        noise_floor: 0.1,
        ..Default::default()
    };
    // 短く切れる (次の音との間に残らない) が、伸ばす音は声として続く
    adsr(&mut s, 0.006, 0.3, 0.6, 0.06);
    (s.filter.mode, s.filter.reso) = (FilterMode::Formant, 0.0);
    s.step = StepParams {
        rate: 0.25,
        len: 16,
        values: vowels.iter().map(|&v| v as f32 / 4.0).collect(),
        glide: 0.4,
    };
    s.env2 = EnvParams {
        attack: 0.001,
        decay: 0.07,
        sustain: 0.0,
        release: 0.05,
    };
    vibrato(&mut s, 5.5, 0.25, 0.15);
    for (src, dst, depth) in [
        (ModSrc::Step, ModDst::Vowel, 4.0),
        // 発音の頭: 音程を下からしゃくり、口の形も隣の母音から開く (ア ← イ寄り = 「ヤ」、オ ← ウ = 「ヲ」)
        (ModSrc::Env2, ModDst::Pitch, -1.5),
        (ModSrc::Env2, ModDst::Vowel, 1.5),
        (ModSrc::Keytrack, ModDst::Cutoff, TRACK),
        // 同じ音節でも 1 音ごとに少し違う
        (ModSrc::Random, ModDst::Vowel, 0.25),
    ] {
        s.mods.push(ModRoute { src, dst, depth });
    }
    b.track(track, Instrument::Synth(s), volume, 0.0, fx, def);
}
