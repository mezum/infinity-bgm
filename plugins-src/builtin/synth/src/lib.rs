//! 組み込みのシンセ `synth` (合成の内側。docs/plugins.md 4.1.30。`cargo xtask wasm` が plugins/builtin/synth/synth.wasm に置く)。
//!
//! 譜面の型 (ibgm-core の `SynthParams`・プリセット) からは切り離してあり、パラメータは
//! 第三者の音源と同じ平らな [`ParamDesc`] の並び ([`InstrumentKind`]) で受け取る。本体は譜面の型をこの並びに写して渡す
//! (プリセット・キットの解決、YAML の読み書きは本体の仕事)。依存は SDK と共有の部品 (ibgm-dsp・ibgm-osc) だけ。
//!
//! 計算の順番は PCM を決めるので、変えると既存の曲の音が変わる (`scripts/baseline.sh` で確かめる)。

mod env;
mod io;
mod split;

use env::{Env, EnvC, Stage};
use ibgm_dsp::os::{DOWN4_DELAY, Down4};
use ibgm_dsp::params::{choice, flag, int, pick, read_nums};
use ibgm_dsp::{FilterMode, Lfo, LfoWave, Svf, nums, rand, read_frac};
use ibgm_sdk::{
    CTRL, Ctx, Instrument, InstrumentKind, MAX_BLOCK, Osc, OscIn, OscKind, Param, ParamDesc,
    ParamMap, Registry,
};
use std::f32::consts::TAU;
use std::sync::LazyLock;

/// オシレータの名前 (譜面の `osc:`・`osc2:`・`sub_wave:` の綴り。ibgm-osc の `KINDS` と同じ並び)
const WAVES: &[&str] = &[
    "sine", "saw", "square", "pulse", "triangle", "noise", "lfsr", "fm", "ks", "tri4",
];
/// 変調の入力 (譜面の `mods[].src`)。`none` は割り当ての無い欄
const MOD_SRCS: &[&str] = &[
    "none", "lfo1", "lfo2", "env2", "velocity", "keytrack", "random", "step",
];
/// 変調の行き先 (譜面の `mods[].dst`)
/// (`osc1`〜`osc4` はオシレータのノードへ渡す汎用の行き先。組み込みのオシレータは使わない。docs/osc_plugin.md O4)
const MOD_DSTS: &[&str] = &[
    "pitch", "pw", "cutoff", "amp", "pan", "fm", "decay", "detune", "reso", "vowel", "osc1",
    "osc2", "osc3", "osc4",
];
/// 変調の割り当ての欄の数 (`mods.<i>.src`・`dst`・`depth`)
const MAX_MODS: usize = 16;
/// ステップ型 LFO の段の数の上限 (`step.v0`〜`step.v15`)
const MAX_STEPS: usize = 16;
/// 段の切り替えを均す最短の長さ (秒)。glide 0 でも段差でクリックが出ないように
const STEP_MIN_RAMP: f32 = 0.004;
/// エンベロープのカーブ (譜面の `curve:`)
const CURVES: &[&str] = &["exp", "lin"];

const MAX_UNI: usize = 16;
/// `oversample: true` のときの声の内側のレートの倍率 (発振器・フィルタ・音量を 4 倍で回し、出口で [`Down4`] で落とす)
const OS: usize = 4;

/// 変調の入力
#[derive(Debug, Clone, Copy, PartialEq)]
enum Src {
    Lfo1,
    Lfo2,
    Env2,
    Velocity,
    Keytrack,
    Random,
    /// ステップ型 LFO (`step`)
    Step,
}

/// 変調の行き先 (`MOD_DSTS` の並び。`m[dst as usize]` の位置)
#[derive(Debug, Clone, Copy, PartialEq)]
enum Dst {
    Pitch,
    Pw,
    Cutoff,
    Amp,
    Pan,
    Fm,
    Decay,
    Detune,
    Reso,
    /// フォルマントの母音の位置 (`filter.vowel` に加算)
    Vowel,
    /// オシレータのノードの変調 `osc1`〜`osc4` (組み込みのオシレータは使わない)
    Osc1,
    Osc2,
    Osc3,
    Osc4,
}

#[derive(Debug, Clone)]
struct Mod {
    src: Src,
    dst: Dst,
    depth: f32,
}

#[derive(Debug, Clone, Default)]
struct Filter {
    mode: FilterMode,
    cutoff: f32,
    reso: f32,
    env: f32,
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    lfo_depth: f32,
    lfo_period: f32,
    /// フィルタの前の tanh の入力の倍率 (0 = 掛けない)
    drive: f32,
    /// フォルマントの母音の位置 (0 = A・1 = E・2 = I・3 = O・4 = U、間は連続)
    vowel: f32,
}

#[derive(Debug, Clone, Default)]
struct Adsr {
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
}

/// ステップ型 LFO: 段の値 `v` を、曲頭からの拍で 1 段 `rate` 拍ずつ読む (`len` 段で一巡)。
/// `glide` は段の頭で前の段の値から移る長さ (段の長さに対する割合)
#[derive(Debug, Clone, Default)]
struct StepP {
    v: [f32; MAX_STEPS],
    rate: f32,
    glide: f32,
    len: f32,
}

impl StepP {
    /// 拍 beat (制御ブロックの頭) の値。spb は 1 拍のサンプル数
    fn at(&self, beat: f64, spb: f32, sr: f32) -> f32 {
        let rate = self.rate.max(1.0 / 64.0);
        let len = (self.len.round() as i64).clamp(1, MAX_STEPS as i64);
        let pos = beat / rate as f64;
        let k = pos.floor();
        let i = (k as i64).rem_euclid(len) as usize;
        let prev = (i as i64 - 1).rem_euclid(len) as usize;
        let frac = (pos - k) as f32;
        // 均す長さ (段の長さに対する割合): glide と、クリックの出ない最短 (STEP_MIN_RAMP 秒) の大きい方
        let min = STEP_MIN_RAMP * sr / (spb.max(1.0) * rate);
        let g = self.glide.max(min).min(1.0);
        let (a, b) = (self.v[prev], self.v[i]);
        if frac < g { a + (b - a) * frac / g } else { b }
    }
}

#[derive(Debug, Clone, Default)]
struct LfoP {
    rate: f32,
    sync: f32,
    wave: LfoWave,
    delay: f32,
}

/// シンセの値 (意味は ibgm-core の `SynthParams`。オシレータは `WAVES` の位置)
#[derive(Debug, Clone, Default)]
struct Params {
    osc: usize,
    pw_steps: u32,
    /// オシレータの波形の量子化のビット数 (0 = 掛けない)
    osc_bits: u32,
    /// 音量のエンベロープの量子化のビット数 (0 = 掛けない)
    env_bits: u32,
    unison: u32,
    sub_wave: usize,
    voices: u32,
    arp: Vec<i32>,
    osc2: usize,
    /// エンベロープのカーブが直線
    lin: bool,
    duty: f32,
    detune: f32,
    detune_shape: f32,
    spread: f32,
    sub: f32,
    glide: f32,
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    arp_rate: f32,
    uni_mix: f32,
    /// 中央以外の音量を外側ほど下げる割合 (並びの末尾の `uni_taper`。オートメーションは `set_index` の頭)
    uni_taper: f32,
    /// 声を 4 倍のレートで回す (発振器の折り返しを減らす。出力は `DOWN4_DELAY` 遅れる)
    oversample: bool,
    osc2_level: f32,
    osc2_pitch: f32,
    noise: f32,
    noise_decay: f32,
    noise_floor: f32,
    fm_ratio: f32,
    fm_index: f32,
    ks_damp: f32,
    filter: Filter,
    env2: Adsr,
    lfo1: LfoP,
    lfo2: LfoP,
    mods: Vec<Mod>,
    step: StepP,
    /// osc2・サブのパン (-1〜1) と減衰 (秒、0 = 一定)
    osc2_pan: f32,
    osc2_decay: f32,
    sub_pan: f32,
    sub_decay: f32,
}

nums!(Params {
    "duty" => duty = 0.5,
    "detune" => detune = 0.15,
    "detune_shape" => detune_shape = 1.0,
    "spread" => spread = 0.8,
    "sub" => sub = 0.0,
    "glide" => glide = 0.0,
    "attack" => attack = 0.005,
    "decay" => decay = 0.2,
    "sustain" => sustain = 0.7,
    "release" => release = 0.15,
    "arp_rate" => arp_rate = 30.0,
    "uni_mix" => uni_mix = 1.0,
    "osc2_level" => osc2_level = 0.0,
    "osc2_pitch" => osc2_pitch = 0.0,
    "noise" => noise = 0.0,
    "noise_decay" => noise_decay = 0.0,
    "noise_floor" => noise_floor = 0.0,
    "fm_ratio" => fm_ratio = 1.0,
    "fm_index" => fm_index = 1.0,
    "ks_damp" => ks_damp = 0.5,
    "filter.cutoff" => filter.cutoff = 8000.0,
    "filter.reso" => filter.reso = 0.2,
    "filter.env" => filter.env = 0.0,
    "filter.attack" => filter.attack = 0.002,
    "filter.decay" => filter.decay = 0.3,
    "filter.sustain" => filter.sustain = 0.0,
    "filter.release" => filter.release = 0.2,
    "filter.lfo_depth" => filter.lfo_depth = 0.0,
    "filter.lfo_period" => filter.lfo_period = 1.0,
    "env2.attack" => env2.attack = 0.002,
    "env2.decay" => env2.decay = 0.3,
    "env2.sustain" => env2.sustain = 0.0,
    "env2.release" => env2.release = 0.2,
    "lfo1.rate" => lfo1.rate = 5.0,
    "lfo1.sync" => lfo1.sync = 0.0,
    "lfo1.delay" => lfo1.delay = 0.0,
    "lfo2.rate" => lfo2.rate = 5.0,
    "lfo2.sync" => lfo2.sync = 0.0,
    "lfo2.delay" => lfo2.delay = 0.0,
});

/// ステップ型 LFO の数値のパラメータ (並びの末尾、変調の欄の後ろ。既存の番号を動かさない)
const STEP_NUMS: &[(&str, f32)] = &[
    ("step.v0", 0.0),
    ("step.v1", 0.0),
    ("step.v2", 0.0),
    ("step.v3", 0.0),
    ("step.v4", 0.0),
    ("step.v5", 0.0),
    ("step.v6", 0.0),
    ("step.v7", 0.0),
    ("step.v8", 0.0),
    ("step.v9", 0.0),
    ("step.v10", 0.0),
    ("step.v11", 0.0),
    ("step.v12", 0.0),
    ("step.v13", 0.0),
    ("step.v14", 0.0),
    ("step.v15", 0.0),
    ("step.rate", 0.25),
    ("step.glide", 0.0),
    ("step.len", 16.0),
];

/// 並びの末尾に後から足した数値のパラメータ (名前で引く。既存の番号を動かさない)
const TAIL_NUMS: &[(&str, f32)] = &[
    ("filter.drive", 0.0),
    ("filter.vowel", 0.0),
    ("osc2_pan", 0.0),
    ("osc2_decay", 0.0),
    ("sub_pan", 0.0),
    ("sub_decay", 0.0),
];

/// 名前 → 末尾の数値のパラメータ (`uni_taper` と `TAIL_NUMS`)
fn tail_mut<'a>(p: &'a mut Params, name: &str) -> Option<&'a mut f32> {
    Some(match name {
        "uni_taper" => &mut p.uni_taper,
        "filter.drive" => &mut p.filter.drive,
        "filter.vowel" => &mut p.filter.vowel,
        "osc2_pan" => &mut p.osc2_pan,
        "osc2_decay" => &mut p.osc2_decay,
        "sub_pan" => &mut p.sub_pan,
        "sub_decay" => &mut p.sub_decay,
        _ => return None,
    })
}

/// `STEP_NUMS` の i 番目の値
fn step_mut(s: &mut StepP, i: usize) -> Option<&mut f32> {
    match i {
        0..MAX_STEPS => Some(&mut s.v[i]),
        16 => Some(&mut s.rate),
        17 => Some(&mut s.glide),
        18 => Some(&mut s.len),
        _ => None,
    }
}

/// 数値でないパラメータの数 (並びの頭。数値のパラメータの番号はこの後ろから)
const FIXED: usize = 11;

/// シンセのパラメータの並び: 数値でないもの (`FIXED` 個)、数値 (`NUMS`。オートメーションできる)、
/// 変調の欄 `mods.<i>.src`・`dst`・`depth` (`MAX_MODS` 組。使う欄は頭から詰め、残りの src は `none`)、
/// ステップ型 LFO (`STEP_NUMS`)
fn synth_params() -> &'static [ParamDesc] {
    static D: LazyLock<Vec<ParamDesc>> = LazyLock::new(|| {
        let mut v = vec![
            choice("osc", "saw", WAVES),
            int("pw_steps", 0),
            int("unison", 1),
            choice("sub_wave", "sine", WAVES),
            int("voices", 8),
            // アルペジオ (半音の整数をカンマで区切る。空なら無効)
            ParamDesc {
                name: "arp",
                default: Param::Text(""),
            },
            choice("osc2", "saw", WAVES),
            choice("curve", "exp", CURVES),
            choice("filter.mode", "off", FilterMode::NAMES),
            choice("lfo1.wave", "sine", LfoWave::NAMES),
            choice("lfo2.wave", "sine", LfoWave::NAMES),
        ];
        assert_eq!(v.len(), FIXED);
        v.extend(NUMS.iter().map(|&(name, d)| ParamDesc {
            name,
            default: Param::Num(d),
        }));
        for i in 0..MAX_MODS {
            let leak = |f: &str| -> &'static str { Box::leak(format!("mods.{i}.{f}").into()) };
            v.push(choice(leak("src"), "none", MOD_SRCS));
            v.push(choice(leak("dst"), "pitch", MOD_DSTS));
            v.push(ParamDesc {
                name: leak("depth"),
                default: Param::Num(0.0),
            });
        }
        v.extend(STEP_NUMS.iter().map(|&(name, d)| ParamDesc {
            name,
            default: Param::Num(d),
        }));
        // 波形の量子化 (並びの末尾。既存の番号を動かさない)
        v.push(int("osc_bits", 0));
        // 音量のエンベロープの量子化 (同じく末尾)
        v.push(int("env_bits", 0));
        // ユニゾンの音量を外側ほど下げる割合 (同じく末尾)
        v.push(ParamDesc {
            name: "uni_taper",
            default: Param::Num(0.0),
        });
        // 4 倍のレートで回す (同じく末尾)
        v.push(flag("oversample", false));
        // フィルタの前の歪み・フォルマントの母音、osc2・サブのパンと減衰 (同じく末尾)
        v.extend(TAIL_NUMS.iter().map(|&(name, d)| ParamDesc {
            name,
            default: Param::Num(d),
        }));
        v
    });
    &D
}

impl Params {
    fn from_map(m: &ParamMap) -> Result<Params, String> {
        let count = |name: &str| -> Result<u32, String> {
            u32::try_from(m.int(name)?).map_err(|_| format!("{name}: 0 以上の整数を書いてください"))
        };
        let arp = m.text("arp")?;
        let arp = if arp.is_empty() {
            vec![]
        } else {
            arp.split(',')
                .map(|x| {
                    x.trim()
                        .parse::<i32>()
                        .map_err(|_| format!("arp: '{x}' は整数ではありません"))
                })
                .collect::<Result<_, _>>()?
        };
        let mut mods = vec![];
        for i in 0..MAX_MODS {
            let src = match pick(m, &format!("mods.{i}.src"), MOD_SRCS)? {
                0 => break,
                k => [
                    Src::Lfo1,
                    Src::Lfo2,
                    Src::Env2,
                    Src::Velocity,
                    Src::Keytrack,
                    Src::Random,
                    Src::Step,
                ][k - 1],
            };
            let dst = [
                Dst::Pitch,
                Dst::Pw,
                Dst::Cutoff,
                Dst::Amp,
                Dst::Pan,
                Dst::Fm,
                Dst::Decay,
                Dst::Detune,
                Dst::Reso,
                Dst::Vowel,
                Dst::Osc1,
                Dst::Osc2,
                Dst::Osc3,
                Dst::Osc4,
            ][pick(m, &format!("mods.{i}.dst"), MOD_DSTS)?];
            let depth = m.num(&format!("mods.{i}.depth"))?;
            mods.push(Mod { src, dst, depth });
        }
        let mut p = Params {
            osc: pick(m, "osc", WAVES)?,
            pw_steps: count("pw_steps")?,
            osc_bits: count("osc_bits")?,
            env_bits: count("env_bits")?,
            unison: count("unison")?,
            sub_wave: pick(m, "sub_wave", WAVES)?,
            voices: count("voices")?,
            arp,
            osc2: pick(m, "osc2", WAVES)?,
            lin: pick(m, "curve", CURVES)? == 1,
            filter: Filter {
                mode: FilterMode::ALL[pick(m, "filter.mode", FilterMode::NAMES)?],
                ..Filter::default()
            },
            lfo1: LfoP {
                wave: LfoWave::ALL[pick(m, "lfo1.wave", LfoWave::NAMES)?],
                ..LfoP::default()
            },
            lfo2: LfoP {
                wave: LfoWave::ALL[pick(m, "lfo2.wave", LfoWave::NAMES)?],
                ..LfoP::default()
            },
            mods,
            ..Params::default()
        };
        read_nums(m, &mut p, NUMS, num_mut)?;
        for name in std::iter::once("uni_taper").chain(TAIL_NUMS.iter().map(|x| x.0)) {
            *tail_mut(&mut p, name).unwrap() = m.num(name)?;
        }
        p.oversample = m.flag("oversample")?;
        for (i, (name, _)) in STEP_NUMS.iter().enumerate() {
            *step_mut(&mut p.step, i).unwrap() = m.num(name)?;
        }
        Ok(p)
    }
}

/// オートメーション: パラメータの並びの番号 index の値を v にする (数値のものだけ。それ以外・使っていない変調の欄は何もしない)
fn set_index(p: &mut Params, index: usize, v: f32) {
    if let Some(x) = synth_params().get(index).and_then(|d| tail_mut(p, d.name)) {
        *x = v;
        return;
    }
    let Some(i) = index.checked_sub(FIXED) else {
        return;
    };
    if let Some(x) = num_mut(p, i) {
        *x = v;
    } else if let Some(k) = i.checked_sub(NUMS.len()) {
        if let Some(j) = k.checked_sub(3 * MAX_MODS) {
            if let Some(x) = step_mut(&mut p.step, j) {
                *x = v;
            }
        } else if k % 3 == 2
            && let Some(m) = p.mods.get_mut(k / 3)
        {
            m.depth = v;
        }
    }
}

/// 名前で数値のパラメータを読む (オシレータの種類のパラメータ `fm_ratio`・`ks_damp`)
fn num(p: &mut Params, name: &str) -> Option<f32> {
    let i = NUMS.iter().position(|(n, _)| *n == name)?;
    num_mut(p, i).map(|x| *x)
}

/// osc2・サブに使える (位相だけで決まる波形)。それ以外を osc2・サブに書くと無音 (従来どおり)
fn phase_only(wave: usize) -> bool {
    !matches!(WAVES[wave], "noise" | "lfsr" | "fm" | "ks")
}

fn midi_to_hz(m: f32) -> f32 {
    440.0 * ((m - 69.0) / 12.0).exp2()
}

/// オシレータの出力を bits ビットの階段にする (`round(x * 2^(bits-1)) / 2^(bits-1)`。-1〜1 で 2^bits + 1 段)。
/// 0 なら何もしない (値も計算の順番も変えない)
fn quantize(x: &mut [f32], bits: u32) {
    if bits == 0 {
        return;
    }
    let q = (1u32 << (bits.min(24) - 1)) as f32;
    x.iter_mut().for_each(|v| *v = (*v * q).round() / q);
}

/// 音量のエンベロープの値 (0〜1) を bits ビットの階段 (`round(e * (2^bits − 1)) / (2^bits − 1)`。4 で 16 段) にする。
/// 段の変わり目は均さない (2A03 の音量レジスタ風)。0 なら値を変えない
fn env_quantize(e: f32, bits: u32) -> f32 {
    if bits == 0 {
        return e;
    }
    let q = ((1u32 << bits.min(24)) - 1) as f32;
    (e * q).round() / q
}

/// 組み込みのシンセ (譜面の `inst: {type: synth}`)
pub struct SynthInst;
/// 組み込みのシンセの種類
pub static SYNTH: SynthInst = SynthInst;

/// 声の内側のレートの倍率 (oversample か、フィルタの前の歪みを使うとき 4 倍。撥弦の長さ・デューティの均しの時間がこのレートで決まる)
fn rate(p: &Params) -> usize {
    rate_of(p.oversample, p.filter.drive)
}

fn rate_of(oversample: bool, drive: f32) -> usize {
    if oversample || drive > 0.0 { OS } else { 1 }
}

/// 声の数 (0 は 1、上限 32)
fn voice_count(p: &Params) -> usize {
    if p.voices == 0 {
        1
    } else {
        p.voices.min(32) as usize
    }
}

/// `WAVES` の位置の組み込みのオシレータ
fn osc_kind(w: usize) -> &'static dyn OscKind {
    *ibgm_osc::KINDS
        .iter()
        .find(|k| k.name() == WAVES[w])
        .expect("組み込みのオシレータ")
}

/// amp / pan への割り当てがあるか (mods の構成は途中で変わらない)
fn has_amp_pan(p: &Params) -> bool {
    p.mods.iter().any(|m| matches!(m.dst, Dst::Amp | Dst::Pan))
}

/// ユニゾンの初期位相 (n 本。2 本以上のときだけ声の種の系列から引く) と、引いた後の系列 (オシレータの `start` の種と、ノイズの続き)
fn phases(seed: u32, n: usize) -> ([f32; MAX_UNI], u32) {
    let (mut ph, mut s) = ([0.0; MAX_UNI], seed);
    if n > 1 {
        ph[..n]
            .iter_mut()
            .for_each(|x| *x = rand(&mut s) * 0.5 + 0.5);
    }
    (ph, s)
}

impl InstrumentKind for SynthInst {
    fn name(&self) -> &str {
        "synth"
    }
    fn params(&self) -> &[ParamDesc] {
        synth_params()
    }
    fn create(&self, m: &ParamMap, sr: f32, seed: u32) -> Result<Box<dyn Instrument>, String> {
        Ok(Box::new(Synth::new(Params::from_map(m)?, sr, seed)))
    }
}

/// 組み込みのシンセ: 前半 [`Ctl`] → オシレータ ([`Bank`] 3 つ) → 後半 [`Post`] を声ごとに直に呼ぶ (まとめた形。
/// 分けた形 (split.rs) は同じ 3 つをポートでつなぐ)
struct Synth {
    ctl: Ctl,
    main: Bank,
    /// osc2・サブ (位相だけで決まる波形のときだけ。それ以外は空で、鳴らない)
    osc2: Bank,
    subs: Bank,
    post: Post,
    buf: Box<Bufs>,
}

impl Synth {
    fn new(p: Params, sr: f32, seed: u32) -> Synth {
        let n = voice_count(&p);
        let fsr = sr * rate(&p) as f32;
        let side = |w: usize| Bank::new(osc_kind(w), if phase_only(w) { n } else { 0 }, fsr);
        let mut s = Synth {
            main: Bank::new(osc_kind(p.osc), n, fsr),
            osc2: side(p.osc2),
            subs: side(p.sub_wave),
            post: Post::new(p.clone(), sr),
            ctl: Ctl::new(p, sr, seed),
            buf: Box::new(Bufs {
                inc: [0.0; MAX_UNI * OS * MAX_BLOCK],
                base: [0.0; OS * MAX_BLOCK],
                duty: [0.0; OS * MAX_BLOCK],
                fm: [0.0; OS * MAX_BLOCK],
                half: [0.5; OS * MAX_BLOCK],
                side: [[0.0; OS * MAX_BLOCK]; 3],
                o2: [[0.0; OS * MAX_BLOCK]; 2],
                sub: [[0.0; OS * MAX_BLOCK]; 2],
            }),
        };
        s.load_oparams();
        s
    }

    /// 主オシレータの種類のパラメータを、同じ名前のシンセの数値のプロパティから読み直す
    fn load_oparams(&mut self) {
        let p = &mut self.ctl.p;
        self.main.load(|name| num(p, name));
    }
}

/// 声ごとのオシレータ (部品 8・10)。内側のレートで作る
struct Bank {
    kind: &'static dyn OscKind,
    oscs: Vec<Box<dyn Osc>>,
    /// 種類のパラメータ (`kind.params()` の数値の並び) の今の値
    params: Vec<f32>,
}

impl Bank {
    fn new(kind: &'static dyn OscKind, n: usize, sr: f32) -> Bank {
        Bank {
            kind,
            oscs: (0..n).map(|_| kind.create(sr)).collect(),
            params: vec![],
        }
    }

    /// 種類のパラメータを get (名前 → 値。無ければ既定値) から読み直す
    fn load(&mut self, mut get: impl FnMut(&str) -> Option<f32>) {
        self.params.clear();
        for d in self.kind.params() {
            if let Param::Num(def) = d.default {
                self.params.push(get(d.name).unwrap_or(def));
            }
        }
    }
}

/// osc2・サブのオシレータの入力: 中央定位・ユニゾンなし (位相だけで決まる波形なので音程とデューティ比だけ渡す)
fn side_in<'a>(inc: &'a [f32], base: &'a [f32], duty: &'a [f32], fm: &'a [f32]) -> OscIn<'a> {
    OscIn {
        unison: 1,
        inc,
        base,
        duty,
        stepped: false,
        fm,
        gain: &[[1.0; 2]],
        params: &[],
    }
}
/// コムのカットオフの下限 (Hz。遅れの線の長さを決める)
const COMB_MIN: f32 = 20.0;

/// 帰還のコム (`filter.mode: comb`): `y = x + fb · y[n − d]` を `(1 − fb)` 倍して出す (山の高さが 1)。
/// 山はカットオフ (= 1 / d) の整数倍
#[derive(Debug, Clone, Default)]
struct Comb {
    buf: Vec<f32>,
    /// 次に書く位置
    w: usize,
    /// 遅れ (内側のレートのサンプル、小数)
    d: f32,
    fb: f32,
}

impl Comb {
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = x + self.fb * read_frac(&self.buf, self.w, self.d);
        self.buf[self.w] = y;
        self.w = (self.w + 1) % self.buf.len();
        y * (1.0 - self.fb)
    }
}

/// フォルマントの数 (並列のバンドパス)
const FORMANTS: usize = 5;
/// 母音 A・E・I・O・U の第 1〜5 フォルマントの (周波数 Hz, 帯域幅 Hz, 音量 dB)。Csound のマニュアルの表 (テナー)
const VOWELS: [[[f32; 3]; FORMANTS]; 5] = [
    [
        [650.0, 80.0, 0.0],
        [1080.0, 90.0, -6.0],
        [2650.0, 120.0, -7.0],
        [2900.0, 130.0, -8.0],
        [3250.0, 140.0, -22.0],
    ],
    [
        [400.0, 70.0, 0.0],
        [1700.0, 80.0, -14.0],
        [2600.0, 100.0, -12.0],
        [3200.0, 120.0, -14.0],
        [3580.0, 120.0, -20.0],
    ],
    [
        [290.0, 40.0, 0.0],
        [1870.0, 90.0, -15.0],
        [2800.0, 100.0, -18.0],
        [3250.0, 120.0, -20.0],
        [3540.0, 120.0, -30.0],
    ],
    [
        [400.0, 40.0, 0.0],
        [800.0, 80.0, -10.0],
        [2600.0, 100.0, -12.0],
        [2800.0, 120.0, -12.0],
        [3000.0, 120.0, -26.0],
    ],
    [
        [350.0, 40.0, 0.0],
        [600.0, 60.0, -20.0],
        [2700.0, 100.0, -17.0],
        [2900.0, 120.0, -14.0],
        [3300.0, 120.0, -26.0],
    ],
];
/// フォルマントの出力の持ち上げ (帯域が狭く音量が下がる分。saw を通して lp と近い音量になるように)
const FORMANT_GAIN: f32 = 4.0;

/// 母音の位置 pos (0〜4) のフォルマントを、周波数を shift 倍・帯域幅を bw 倍して svf に設定し、各帯の出力の倍率を返す
fn set_formants(
    svf: &mut [[Svf; FORMANTS]; 2],
    pos: f32,
    shift: f32,
    bw: f32,
    sr: f32,
) -> [f32; FORMANTS] {
    let pos = pos.clamp(0.0, 4.0);
    let i = (pos as usize).min(3);
    let t = pos - i as f32;
    let mut g = [0.0; FORMANTS];
    for j in 0..FORMANTS {
        let [a, b] = [VOWELS[i][j], VOWELS[i + 1][j]];
        let at = |c: usize| a[c] + (b[c] - a[c]) * t;
        let fc = (at(0) * shift).clamp(10.0, sr * 0.45);
        // 正規化したバンドパス (k · bp) の山は 1。k = 帯域幅 / 中心 (Svf の reso の範囲 0〜1 = k 2〜0.1)
        let k = (at(1) * shift * bw / fc).clamp(0.1, 2.0);
        for f in svf.iter_mut() {
            f[j].set(fc, (2.0 - k) / 1.9, sr);
        }
        g[j] = k * 10f32.powf(at(2) / 20.0) * FORMANT_GAIN;
    }
    g
}

/// 並列のバンドパスの和
#[inline]
fn formant(f: &mut [Svf; FORMANTS], g: &[f32; FORMANTS], x: f32) -> f32 {
    let mut y = 0.0;
    for (f, g) in f.iter_mut().zip(g) {
        y += g * f.process(x, FilterMode::Bp);
    }
    y
}

/// osc2・サブの出力 x を、音量 level・パン pan・減衰 (e を 1 サンプルごとに c 倍。c が 1 なら一定) で声に足す
fn add_side(l: &mut [f32], r: &mut [f32], x: &[f32], level: f32, pan: f32, e: &mut f32, c: f32) {
    let pan = pan.clamp(-1.0, 1.0);
    let g = [(1.0 - pan).min(1.0) * level, (1.0 + pan).min(1.0) * level];
    for ((l, r), x) in l.iter_mut().zip(r.iter_mut()).zip(x) {
        let x = x * *e;
        *e *= c;
        *l += x * g[0];
        *r += x * g[1];
    }
}

/// ユニゾンの i 本目 (n 本中) の音程のずれ (半音)。detune_shape で内側のボイスを中央に寄せる
fn uni_off(p: &Params, i: usize, n: usize, detune: f32) -> f32 {
    if n < 2 {
        return 0.0;
    }
    let x = 2.0 * i as f32 / (n - 1) as f32 - 1.0;
    let x = if p.detune_shape != 1.0 {
        x.signum() * x.abs().powf(p.detune_shape)
    } else {
        x
    };
    detune * x
}

/// まとめた形の描画の作業領域 (ボイスごとに使い回す)
struct Bufs {
    /// オシレータに渡す変調 (ユニゾンごとの位相の増分、基音の増分、デューティ比、FM の深さ)。長さは内側のレートで数える
    inc: [f32; MAX_UNI * OS * MAX_BLOCK],
    base: [f32; OS * MAX_BLOCK],
    duty: [f32; OS * MAX_BLOCK],
    fm: [f32; OS * MAX_BLOCK],
    /// サブのデューティ比 (0.5 で一定)
    half: [f32; OS * MAX_BLOCK],
    /// osc2 の位相の増分とデューティ比、サブの位相の増分
    side: [[f32; OS * MAX_BLOCK]; 3],
    /// osc2・サブの出力 (L・R)
    o2: [[f32; OS * MAX_BLOCK]; 2],
    sub: [[f32; OS * MAX_BLOCK]; 2],
}

/// ボイスごとのブロック描画の結果 (後半の入力)
struct VoiceBuf {
    /// 鳴っているサンプル数 (この後ろは鳴り終わっている)
    m: usize,
    /// フィルタ前の音 (オシレータ・osc2・ノイズ・サブの和。内側のレート)
    l: [f32; OS * MAX_BLOCK],
    r: [f32; OS * MAX_BLOCK],
    /// 音量エンベロープ × ベロシティ (出力のレート。内側では k サンプルずつ同じ値)
    amp: [f32; MAX_BLOCK],
    /// amp / pan の変調の左右のゲイン (出力のレート。傾きを進めた後の値。割り当てが無ければ使わない)
    pg: [[f32; 2]; MAX_BLOCK],
}

/// 前半の声 (部品 1〜7・15: 声の割り当て・包絡・変調・音の高さ・ユニゾンの音量・amp / pan のゲイン)
#[derive(Debug, Clone, Default)]
struct Voice {
    id: u32,
    age: u64,
    held: bool,
    midi: f32,
    target: f32,
    vel: f32,
    /// ノートごとの乱数 (-1〜1)
    rnd: f32,
    t: u32,
    /// ユニゾンごとの位相の増分 (出力のレート。制御レートで更新してオシレータに渡す)
    inc: [f32; MAX_UNI],
    /// ユニゾンごとの左右の音量
    gain: [[f32; 2]; MAX_UNI],
    /// モジュレーション後のデューティ比・FM 変調指数。pw_steps のときは duty_next を渡し、オシレータが周期の頭で切り替える
    duty: f32,
    duty_next: f32,
    fm_idx: f32,
    /// 基音・osc2・サブの位相の増分
    base_inc: f32,
    inc2: f32,
    sub_inc: f32,
    /// amp / pan モジュレーションの左右ゲイン (制御ブロック内で直線補間)
    mg: [f32; 2],
    mgs: [f32; 2],
    amp: Env,
    fenv: Env,
    env2: Env,
    /// ボイスごとの音量エンベロープの係数 (decay への割り当てがあるとき)
    amp_c: EnvC,
    /// フィルタの値: カットオフの変調 (オクターブ)・レゾナンス・母音の位置 (変調込み。係数は後半が作る)
    filt: [f32; 3],
    /// 変調の行き先 osc1〜osc4 の値 (オシレータへ)
    omod: [f32; 4],
}

/// 声の始まり ([`Ctl::note_on`] が返す)。fresh は止まっていた声 (オシレータ・フィルタを戻す)、seed は発音ごとの乱数の種
struct Start {
    vi: usize,
    fresh: bool,
    seed: u32,
}

/// 前半 (`synth/ctl`。docs/osc_plugin.md 2.3): ノート・声の割り当て・包絡・LFO・変調から、声ごとの制御の値を決める
struct Ctl {
    p: Params,
    /// 声の内側のレートの倍率 (1 か `OS`)
    k: usize,
    voices: Vec<Voice>,
    amp_c: EnvC,
    filt_c: EnvC,
    env2_c: EnvC,
    /// フィルタ LFO の値
    lfo: f32,
    /// モジュレーション用 LFO 1 / 2 と、いまの制御ブロックの値
    lfos: [Lfo; 2],
    lv: [f32; 2],
    ratios: [f32; MAX_UNI],
    sr: f32,
    clock: u64,
    rng: u32,
    /// amp / pan への割り当てがあるか、env2 を使うか (mods の構成は途中で変わらない)
    amp_pan: bool,
    env2: bool,
    /// decay への割り当てがある (ボイスごとの音量エンベロープの係数 `Voice::amp_c` を使う)
    decay_mod: bool,
    /// step を入力にする割り当てがあるか (無ければ段の値を計算しない)と、いまの段の値 (全ボイス共通)
    step_on: bool,
    step: f32,
}

impl Ctl {
    fn new(p: Params, sr: f32, seed: u32) -> Ctl {
        Ctl {
            k: rate(&p),
            voices: vec![Voice::default(); voice_count(&p)],
            amp_c: EnvC::default(),
            filt_c: EnvC::default(),
            env2_c: EnvC::default(),
            lfo: 0.0,
            // S&H の種はトラックの種から (lfo1 と lfo2 で別の系列)
            lfos: [0x2545_f491u32, 0x6c8e_9cf5].map(|x| Lfo {
                seed: seed ^ x,
                ..Lfo::default()
            }),
            lv: [0.0; 2],
            ratios: [1.0; MAX_UNI],
            sr,
            clock: 0,
            rng: seed,
            amp_pan: has_amp_pan(&p),
            env2: p.mods.iter().any(|m| m.src == Src::Env2),
            decay_mod: p.mods.iter().any(|m| m.dst == Dst::Decay),
            step_on: p.mods.iter().any(|m| m.src == Src::Step),
            step: 0.0,
            p,
        }
    }

    fn unison(&self) -> usize {
        (self.p.unison as usize).clamp(1, MAX_UNI)
    }

    fn note_off(&mut self, id: u32) {
        for v in self.voices.iter_mut().filter(|v| v.id == id) {
            v.held = false;
            v.amp.release();
            v.fenv.release();
            v.env2.release();
        }
    }

    /// 声を割り当てて鳴らし始める (モノのレガートでは音の高さだけ移り、None)
    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool) -> Option<Start> {
        let midi = midi.unwrap_or(60.0);
        self.clock += 1;
        let mono = self.voices.len() == 1;
        let vi = if mono {
            0
        } else {
            // 空きボイス、無ければ最も古いボイスを奪う
            self.voices
                .iter()
                .position(|v| v.amp.stage == Stage::Idle)
                .unwrap_or_else(|| {
                    (0..self.voices.len())
                        .min_by_key(|&i| self.voices[i].age)
                        .unwrap()
                })
        };
        let n = self.unison();
        let spread = self.p.spread;
        let (uni_mix, uni_taper) = (self.p.uni_mix, self.p.uni_taper);
        let seed = self
            .rng
            .wrapping_add((self.clock as u32).wrapping_mul(0x9E37_79B9))
            | 1;
        let duty = self.p.duty;
        let v = &mut self.voices[vi];
        let was_held = v.held && v.amp.stage != Stage::Idle;
        v.id = id;
        v.held = true;
        v.target = midi;
        if mono && legato && was_held {
            return None; // レガート: エンベロープを再トリガーせずピッチだけ移る
        }
        v.age = self.clock;
        let fresh = v.amp.stage == Stage::Idle;
        v.vel = vel;
        v.t = 0;
        v.amp_c = self.amp_c;
        if !(mono && was_held && self.p.glide > 0.0) {
            v.midi = midi;
        }
        if fresh {
            v.duty = duty;
            v.duty_next = duty;
            v.mg = [1.0; 2];
            v.mgs = [0.0; 2];
        }
        // ノートごとの乱数は専用の系列から (既存のノイズ系列を変えないため)
        let mut r = seed ^ 0x5bd1_e995;
        v.rnd = rand(&mut r);
        let norm = 1.0 / (n as f32).sqrt();
        for (i, g) in v.gain[..n].iter_mut().enumerate() {
            let x = if n > 1 {
                2.0 * i as f32 / (n - 1) as f32 - 1.0
            } else {
                0.0
            };
            let pan = spread * x;
            // 奇数ユニゾンの中央以外は uni_mix 倍。uni_taper (0〜1) で、中央 1 → 両端 uni_mix の直線 (並びの位置 |x| に
            // 比例して外側ほど小さい) へ寄せる
            let m = if n > 1 && 2 * i + 1 != n {
                uni_mix + (1.0 - uni_mix) * (1.0 - x.abs()) * uni_taper
            } else {
                1.0
            };
            *g = [
                (1.0 - pan).min(1.0) * norm * m,
                (1.0 + pan).min(1.0) * norm * m,
            ];
        }
        v.amp.trigger();
        v.fenv.trigger();
        v.fenv.level = 0.0; // フィルタエンベロープは毎回 0 から (プラック感を出す)
        v.env2.trigger();
        v.env2.level = 0.0;
        // 制御の値はこの声の始まりの値で決める (次の制御ブロックの頭を待つと、それまでフィルタの係数が 0 のまま
        // (lp なら無音・hp なら素通し) で、音の高さも前のノート (初めての声なら増分 0) のままになる)
        self.voice_control(vi, 0.0, fresh);
        Some(Start { vi, fresh, seed })
    }

    /// 制御ブロックの頭: 係数・LFO を更新し、鳴っている声の制御の値を決め直す
    fn control(&mut self, ctx: &Ctx) {
        let p = &self.p;
        let sr = self.sr;
        self.amp_c = EnvC::new(p.attack, p.decay, p.sustain, p.release, sr, p.lin);
        let f = &p.filter;
        self.filt_c = EnvC::new(f.attack, f.decay, f.sustain, f.release, sr, p.lin);
        let e = &p.env2;
        self.env2_c = EnvC::new(e.attack, e.decay, e.sustain, e.release, sr, p.lin);
        self.lfo = if f.lfo_depth != 0.0 {
            (TAU * (ctx.beat / f.lfo_period.max(0.01) as f64).fract() as f32).sin()
        } else {
            0.0
        };
        self.lfos[0].control(p.lfo1.rate, p.lfo1.sync, ctx);
        self.lfos[1].control(p.lfo2.rate, p.lfo2.sync, ctx);
        self.lv = [
            self.lfos[0].at(p.lfo1.wave, 0.0, 0.0),
            self.lfos[1].at(p.lfo2.wave, 0.0, 0.0),
        ];
        if self.step_on {
            self.step = p.step.at(ctx.beat, ctx.spb, sr);
        }
        let n = self.unison();
        for (i, r) in self.ratios.iter_mut().enumerate().take(n) {
            *r = (uni_off(p, i, n, p.detune) / 12.0).exp2();
        }
        let glide_c = if p.glide > 0.0 {
            1.0 - (-(CTRL as f32) / (p.glide * sr)).exp()
        } else {
            1.0
        };
        for vi in 0..self.voices.len() {
            if self.voices[vi].amp.stage != Stage::Idle {
                self.voice_control(vi, glide_c, false);
            }
        }
    }

    /// 声 vi の制御の値 (音の高さ・デューティ・FM・音量の包絡の係数・フィルタの値・amp / pan のゲイン・osc1〜4) を、
    /// いまの包絡・LFO・変調から決める。制御ブロックの頭 (鳴っている声) と声の始まり (`note_on`) で呼ぶ。
    /// glide_c はグライドを進める割合 (声の始まりでは 0)。fresh は止まっていた声の始まり (amp / pan のゲインを傾けずに置く)
    fn voice_control(&mut self, vi: usize, glide_c: f32, fresh: bool) {
        let n = self.unison();
        let Ctl {
            p,
            voices,
            lfo,
            lv,
            step,
            ratios,
            sr,
            decay_mod,
            amp_pan,
            ..
        } = self;
        let (p, sr, step, lv, f) = (&*p, *sr, *step, *lv, &p.filter);
        let osc2_ratio = (p.osc2_pitch / 12.0).exp2();
        let v = &mut voices[vi];
        v.midi += (v.target - v.midi) * glide_c;
        let arp = if p.arp.is_empty() {
            0
        } else {
            p.arp[(v.t as f32 / sr * p.arp_rate) as usize % p.arp.len()]
        };
        // モジュレーション: `MOD_DSTS` の並び
        let mut m = [0f32; MOD_DSTS.len()];
        for r in &p.mods {
            let fade = |l: &LfoP| {
                if l.delay > 0.0 {
                    (v.t as f32 / (l.delay * sr)).min(1.0)
                } else {
                    1.0
                }
            };
            let x = match r.src {
                Src::Lfo1 => lv[0] * fade(&p.lfo1),
                Src::Lfo2 => lv[1] * fade(&p.lfo2),
                Src::Env2 => v.env2.level,
                Src::Velocity => v.vel,
                Src::Keytrack => (v.midi - 60.0) / 12.0,
                Src::Random => v.rnd,
                Src::Step => step,
            };
            m[r.dst as usize] += x * r.depth;
        }
        let hz = midi_to_hz(v.midi + arp as f32 + m[0]);
        if m[7] != 0.0 {
            let d = p.detune * (1.0 + m[7]).max(0.0);
            for (i, inc) in v.inc.iter_mut().enumerate().take(n) {
                *inc = (hz * (uni_off(p, i, n, d) / 12.0).exp2() / sr).min(0.45);
            }
        } else {
            for i in 0..n {
                v.inc[i] = (hz * ratios[i] / sr).min(0.45);
            }
        }
        v.base_inc = (hz / sr).min(0.45);
        v.inc2 = (hz * osc2_ratio / sr).min(0.45);
        v.sub_inc = hz * 0.5 / sr;
        let duty = if m[1] != 0.0 {
            (p.duty + m[1]).clamp(0.05, 0.95)
        } else {
            p.duty
        };
        if p.pw_steps > 0 {
            let k = p.pw_steps as f32;
            v.duty_next = ((duty * k).round() / k)
                .clamp(1.0 / k, 1.0 - 1.0 / k)
                .clamp(0.05, 0.95);
        } else {
            v.duty = duty;
        }
        v.fm_idx = (p.fm_index + m[5]).max(0.0);
        if *decay_mod {
            let d = p.decay * m[6].clamp(-6.0, 6.0).exp2();
            v.amp_c = EnvC::new(p.attack, d, p.sustain, p.release, sr, p.lin);
        }
        if f.mode != FilterMode::Off {
            // カットオフの変調 (オクターブ)。reso の変調が無ければ m[8] は 0 で、値は前と同じ (Svf::set が 0〜1 に制限する)
            v.filt = [
                f.env * v.fenv.level + f.lfo_depth * *lfo + m[2],
                f.reso + m[8],
                f.vowel + m[9],
            ];
        }
        v.omod = [m[10], m[11], m[12], m[13]];
        if *amp_pan {
            let a = (1.0 + m[3]).max(0.0);
            let pan = m[4].clamp(-1.0, 1.0);
            let tg = [a * (1.0 - pan).min(1.0), a * (1.0 + pan).min(1.0)];
            if fresh {
                v.mg = tg;
                v.mgs = [0.0; 2];
            } else {
                for c in 0..2 {
                    v.mgs[c] = (tg[c] - v.mg[c]) / CTRL as f32;
                }
            }
        }
    }

    /// 声 vi の包絡を最大 len サンプル進め、amp (音量のエンベロープ × ベロシティ) と pg (amp / pan のゲイン。割り当てがあるときだけ) を書く。
    /// 鳴っているサンプル数 (鳴り終わったらそこまで。止まっている声は 0) を返す
    fn env(&mut self, vi: usize, len: usize, amp: &mut [f32], pg: &mut [[f32; 2]]) -> usize {
        let v = &mut self.voices[vi];
        if v.amp.stage == Stage::Idle {
            return 0;
        }
        // エンベロープは音に依らないので先に進め、鳴り終わるまでの長さ m を決める
        let c = if self.decay_mod { v.amp_c } else { self.amp_c };
        let mut m = 0;
        while m < len {
            v.fenv.next(&self.filt_c);
            if self.env2 {
                v.env2.next(&self.env2_c);
            }
            amp[m] = env_quantize(v.amp.next(&c), self.p.env_bits) * v.vel;
            v.t += 1;
            // 音量の変調の傾きは出力のレートで 1 サンプルに 1 回進める
            if self.amp_pan {
                v.mg[0] += v.mgs[0];
                v.mg[1] += v.mgs[1];
                pg[m] = v.mg;
            }
            m += 1;
            if v.amp.stage == Stage::Idle {
                break;
            }
        }
        m
    }
}

/// 後半の声の状態 (部品 9・11〜14: フィルタ・ノイズ・osc2 / サブの減衰)
#[derive(Debug, Clone, Default)]
struct PostVoice {
    fl: Svf,
    fr: Svf,
    /// コム (L・R。`filter.mode: comb` のときだけ線を持つ)
    cb: [Comb; 2],
    /// フォルマントのバンドパス (L・R) と各帯の倍率
    ff: [[Svf; FORMANTS]; 2],
    fg: [f32; FORMANTS],
    /// ノイズの乱数 (声の種の系列の、ユニゾンの初期位相を引いた後の続き)
    noise: u32,
    /// ノイズの音量 (noise_decay > 0 のとき発音ごとに 1 から減衰)
    nz: f32,
    /// osc2・サブの音量 (osc2_decay・sub_decay > 0 のとき発音ごとに 1 から減衰)
    side_e: [f32; 2],
}

/// 後半 (`synth/out`。docs/osc_plugin.md 2.3): 量子化・osc2 / ノイズ / サブの和・歪み・フィルタ・amp / pan・音量・声の和・4 倍の落とし
struct Post {
    p: Params,
    k: usize,
    sr: f32,
    voices: Vec<PostVoice>,
    vbuf: Vec<VoiceBuf>,
    /// 4 倍のときの、間引く前の声の和 (L・R)
    o: Box<[[f32; OS * MAX_BLOCK]; 2]>,
    down: [Down4; 2],
    amp_pan: bool,
    /// ノイズの減衰の 1 サンプルあたりの係数 (noise_decay > 0 のとき)
    nz_c: f32,
    /// osc2・サブの減衰の内側のレートの 1 サンプルあたりの係数 (osc2_decay・sub_decay > 0 のとき)
    side_c: [f32; 2],
}

impl Post {
    fn new(p: Params, sr: f32) -> Post {
        let (n, k) = (voice_count(&p), rate(&p));
        let mut v = PostVoice::default();
        if p.filter.mode == FilterMode::Comb {
            // カットオフの下限 (COMB_MIN Hz) の 1 周期が入る長さ
            let len = (sr * k as f32 / COMB_MIN) as usize + 4;
            v.cb = std::array::from_fn(|_| Comb {
                buf: vec![0.0; len],
                ..Comb::default()
            });
        }
        Post {
            k,
            sr,
            voices: vec![v; n],
            vbuf: (0..n)
                .map(|_| VoiceBuf {
                    m: 0,
                    l: [0.0; OS * MAX_BLOCK],
                    r: [0.0; OS * MAX_BLOCK],
                    amp: [0.0; MAX_BLOCK],
                    pg: [[1.0; 2]; MAX_BLOCK],
                })
                .collect(),
            o: Box::new([[0.0; OS * MAX_BLOCK]; 2]),
            down: Default::default(),
            amp_pan: has_amp_pan(&p),
            nz_c: 1.0,
            side_c: [1.0; 2],
            p,
        }
    }

    /// `oversample` の出口の間引きの分
    fn latency(&self) -> u32 {
        if self.k == OS { DOWN4_DELAY as u32 } else { 0 }
    }

    fn control(&mut self) {
        let (p, sr) = (&self.p, self.sr);
        if p.noise_decay > 0.0 {
            self.nz_c = (-4.0 / (p.noise_decay * sr)).exp();
        }
        // osc2・サブの減衰は内側のレートで進める (noise_decay と同じ -35 dB までの秒数)
        for (c, d) in self.side_c.iter_mut().zip([p.osc2_decay, p.sub_decay]) {
            *c = if d > 0.0 {
                (-4.0 / (d * sr * self.k as f32)).exp()
            } else {
                1.0
            };
        }
    }

    /// 止まっていた声の始まり: フィルタを戻し、ノイズの系列を noise (ユニゾンの初期位相を引いた後) から
    fn start(&mut self, vi: usize, noise: u32) {
        let v = &mut self.voices[vi];
        v.noise = noise;
        v.fl = Svf::default();
        v.fr = Svf::default();
        v.ff = Default::default();
        for c in v.cb.iter_mut() {
            c.buf.fill(0.0);
        }
    }

    /// 発音ごと (止まっていた声の始まりと奪い直し): ノイズ・osc2・サブの減衰を 1 に戻す
    fn trigger(&mut self, vi: usize) {
        let v = &mut self.voices[vi];
        v.nz = 1.0;
        v.side_e = [1.0; 2];
    }

    /// 声 vi のフィルタの係数を、前半が決めた値 [カットオフの変調 (オクターブ), レゾナンス, 母音の位置] から作る
    /// (前半が声の制御の値を決めた所 = 制御ブロックの頭の鳴っている声と、声の始まり)
    fn filter(&mut self, vi: usize, [oct, q, vowel]: [f32; 3]) {
        let f = &self.p.filter;
        // フィルタは声の内側のレートで回す
        let fsr = self.sr * self.k as f32;
        let v = &mut self.voices[vi];
        match f.mode {
            FilterMode::Off => {}
            FilterMode::Comb => {
                let fc = (f.cutoff * oct.exp2()).clamp(COMB_MIN, fsr * 0.45);
                for c in v.cb.iter_mut() {
                    c.d = fsr / fc;
                    c.fb = q.clamp(0.0, 1.0) * 0.98;
                }
            }
            // 母音の位置は vowel + 変調、カットオフの変調は全部のフォルマントをずらし、reso は帯域幅 (0.5 で表のまま)
            FilterMode::Formant => {
                v.fg = set_formants(&mut v.ff, vowel, oct.exp2(), (1.5 - q).max(0.1), fsr);
            }
            _ => {
                let fc = f.cutoff * oct.exp2();
                v.fl.set(fc, q, fsr);
                v.fr.set(fc, q, fsr);
            }
        }
    }

    /// 声 vi のフィルタ前の音 (`vbuf[vi]` の l・r。主オシレータの音が入っている) を、量子化し、osc2 (o2)・ノイズ・サブ (sub) を足して作る。
    /// mk は内側のレートのサンプル数。o2・sub は鳴らすときだけ (その場で量子化する。左だけ使う)
    fn pre(&mut self, vi: usize, mk: usize, o2: Option<&mut [f32]>, sub: Option<&mut [f32]>) {
        let (p, os) = (&self.p, self.k);
        let (vb, v) = (&mut self.vbuf[vi], &mut self.voices[vi]);
        let (l, r) = (&mut vb.l[..mk], &mut vb.r[..mk]);
        // ponytail: ユニゾン 2 本以上は混ぜたあとに掛かる (ボイスごとに掛けるならオシレータの側に渡す)
        quantize(l, p.osc_bits);
        quantize(r, p.osc_bits);
        // osc2・サブ: 量子化し、音量 level・パン pan・減衰 (decay 秒、e を 1 サンプルごとに c 倍) で足す
        #[allow(clippy::too_many_arguments)]
        fn side(
            l: &mut [f32],
            r: &mut [f32],
            x: &mut [f32],
            bits: u32,
            level: f32,
            pan: f32,
            decay: f32,
            e: &mut f32,
            c: f32,
        ) {
            quantize(x, bits);
            if pan == 0.0 && decay <= 0.0 {
                for ((l, r), x) in l.iter_mut().zip(r.iter_mut()).zip(&*x) {
                    let x = x * level;
                    *l += x;
                    *r += x;
                }
            } else {
                add_side(l, r, x, level, pan, e, c);
            }
        }
        if let Some(x) = o2 {
            side(
                l,
                r,
                x,
                p.osc_bits,
                p.osc2_level,
                p.osc2_pan,
                p.osc2_decay,
                &mut v.side_e[0],
                self.side_c[0],
            );
        }
        if p.noise > 0.0 {
            // 内側のレートでは、出力のレートの 1 サンプルの値を os サンプル続ける (ノイズの量と色を変えない)
            for (l, r) in l.chunks_exact_mut(os).zip(r.chunks_exact_mut(os)) {
                let mut x = rand(&mut v.noise) * p.noise;
                if p.noise_decay > 0.0 {
                    x *= if p.noise_floor > 0.0 {
                        p.noise_floor + (1.0 - p.noise_floor) * v.nz
                    } else {
                        v.nz
                    };
                    v.nz *= self.nz_c;
                }
                l.iter_mut().for_each(|l| *l += x);
                r.iter_mut().for_each(|r| *r += x);
            }
        }
        if let Some(x) = sub {
            side(
                l,
                r,
                x,
                p.osc_bits,
                p.sub,
                p.sub_pan,
                p.sub_decay,
                &mut v.side_e[1],
                self.side_c[1],
            );
        }
    }

    /// サンプルごと・ボイスごとに歪み・フィルタ・amp / pan・音量を掛けて声の番号の順に足し (フィルタの帰還はボイスをまたいで並べた方が速い)、
    /// 4 倍なら出口で落とす。各サンプルの演算の順番は 1 サンプルずつ作っていたときと同じ
    fn mix(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let len = out_l.len();
        let os = self.k;
        let fm = self.p.filter.mode;
        // フィルタの前の歪み: tanh(g · x) / tanh(g) (振幅 1 の入力は 1 のまま)
        let drive = self.p.filter.drive;
        let dn = if drive > 0.0 { 1.0 / drive.tanh() } else { 0.0 };
        // os が 1 なら出力へ直接、OS なら間引く前の和 (o) へ
        let [wl, wr] = &mut *self.o;
        let (dl, dr) = if os == 1 {
            (&mut *out_l, &mut *out_r)
        } else {
            (&mut wl[..len * os], &mut wr[..len * os])
        };
        for s in 0..len * os {
            let (mut ol, mut or) = (0.0, 0.0);
            let s1 = s / os;
            for (v, vb) in self.voices.iter_mut().zip(self.vbuf.iter()) {
                if s1 >= vb.m {
                    continue;
                }
                let (mut l, mut r) = (vb.l[s], vb.r[s]);
                if drive > 0.0 {
                    l = (l * drive).tanh() * dn;
                    r = (r * drive).tanh() * dn;
                }
                match fm {
                    FilterMode::Off => {}
                    FilterMode::Comb => {
                        l = v.cb[0].process(l);
                        r = v.cb[1].process(r);
                    }
                    FilterMode::Formant => {
                        l = formant(&mut v.ff[0], &v.fg, l);
                        r = formant(&mut v.ff[1], &v.fg, r);
                    }
                    _ => {
                        l = v.fl.process(l, fm);
                        r = v.fr.process(r, fm);
                    }
                }
                if self.amp_pan {
                    l *= vb.pg[s1][0];
                    r *= vb.pg[s1][1];
                }
                ol += l * vb.amp[s1];
                or += r * vb.amp[s1];
            }
            dl[s] = ol;
            dr[s] = or;
        }
        if os != 1 {
            for (i, (l, r)) in out_l.iter_mut().zip(out_r.iter_mut()).enumerate() {
                let w = i * OS..(i + 1) * OS;
                *l = self.down[0].push(wl[w.clone()].try_into().unwrap());
                *r = self.down[1].push(wr[w].try_into().unwrap());
            }
        }
    }
}

impl Synth {
    /// 声の始まりをオシレータと後半に伝える ([`Ctl::note_on`] の後)
    fn started(&mut self, s: Start) {
        let vi = s.vi;
        if s.fresh {
            let n = self.ctl.unison();
            let (ph, noise) = phases(s.seed, n);
            self.main.oscs[vi].start(&ph[..n], noise);
            for b in [&mut self.osc2, &mut self.subs] {
                if let Some(o) = b.oscs.get_mut(vi) {
                    o.start(&[0.0], 0);
                }
            }
            self.post.start(vi, noise);
        }
        self.main.oscs[vi].trigger(s.seed);
        self.post.trigger(vi);
        self.post.filter(vi, self.ctl.voices[vi].filt);
    }
}

impl Instrument for Synth {
    /// `oversample` の出口の間引きの分
    fn latency(&self) -> u32 {
        self.post.latency()
    }
    fn note_off(&mut self, id: u32) {
        self.ctl.note_off(id);
    }

    fn set(&mut self, index: usize, v: f32) {
        set_index(&mut self.ctl.p, index, v);
        set_index(&mut self.post.p, index, v);
        self.load_oparams();
    }

    /// ボイスごとにブロックで エンベロープ → オシレータ → 量子化・osc2・ノイズ・サブを足す、のあと、
    /// 後半がサンプルごと・ボイスごとにフィルタ・音量を掛けて足す
    fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let len = out_l.len();
        let Synth {
            ctl,
            main,
            osc2,
            subs,
            post,
            buf: b,
        } = self;
        let n = ctl.unison();
        // 内側のレートの倍率と、その長さ
        let (os, osf) = (ctl.k, ctl.k as f32);
        let stepped = ctl.p.pw_steps > 0;
        let o2 = post.p.osc2_level > 0.0 && !osc2.oscs.is_empty();
        let sub = post.p.sub > 0.0 && !subs.oscs.is_empty();
        for vi in 0..ctl.voices.len() {
            let vb = &mut post.vbuf[vi];
            vb.m = ctl.env(vi, len, &mut vb.amp, &mut vb.pg);
            if vb.m == 0 {
                continue;
            }
            let v = &ctl.voices[vi];
            // ここから内側のレートで mk サンプル (増分は 1/os。os が 1 なら値は変わらない)
            let mk = vb.m * os;
            // 変調 (いまは制御ブロックの中で一定)
            if n == 1 {
                b.inc[..mk].fill(v.inc[0] / osf);
            } else {
                // 短いので 1 つずつ写す (copy_from_slice だとサンプルごとに memcpy の呼び出しになる)
                let mut src = [0.0; MAX_UNI];
                for (d, x) in src.iter_mut().zip(&v.inc[..n]) {
                    *d = x / osf;
                }
                for (k, d) in b.inc[..n * mk].iter_mut().enumerate() {
                    *d = src[k % n];
                }
            }
            b.base[..mk].fill(v.base_inc / osf);
            b.duty[..mk].fill(if stepped { v.duty_next } else { v.duty });
            b.fm[..mk].fill(v.fm_idx);
            let io = OscIn {
                unison: n,
                inc: &b.inc[..n * mk],
                base: &b.base[..mk],
                duty: &b.duty[..mk],
                stepped,
                fm: &b.fm[..mk],
                gain: &v.gain[..n],
                params: &main.params,
            };
            main.oscs[vi].render(&mut vb.l[..mk], &mut vb.r[..mk], &io);
            let x2 = if o2 {
                b.side[0][..mk].fill(v.inc2 / osf);
                b.side[1][..mk].fill(v.duty);
                let [l, r] = &mut b.o2;
                let (inc, duty) = (&b.side[0][..mk], &b.side[1][..mk]);
                osc2.oscs[vi].render(&mut l[..mk], &mut r[..mk], &side_in(inc, inc, duty, duty));
                Some(&mut l[..mk])
            } else {
                None
            };
            let xs = if sub {
                b.side[2][..mk].fill(v.sub_inc / osf);
                let [l, r] = &mut b.sub;
                let (inc, half) = (&b.side[2][..mk], &b.half[..mk]);
                subs.oscs[vi].render(&mut l[..mk], &mut r[..mk], &side_in(inc, inc, half, half));
                Some(&mut l[..mk])
            } else {
                None
            };
            post.pre(vi, mk, x2, xs);
        }
        post.mix(out_l, out_r);
    }

    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool, _: u32) {
        if let Some(s) = self.ctl.note_on(id, midi, vel, legato) {
            self.started(s);
        }
    }

    fn control(&mut self, ctx: &Ctx) {
        self.ctl.control(ctx);
        self.post.control();
        for vi in 0..self.ctl.voices.len() {
            if self.ctl.voices[vi].amp.stage != Stage::Idle {
                self.post.filter(vi, self.ctl.voices[vi].filt);
            }
        }
    }
}

/// 本体の登録簿に足す: 音源 `synth` と、分けた形のノード・bundle (split.rs)
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_instrument(&SYNTH)?;
    split::register(r)?;
    io::register(r)
}

ibgm_sdk::export_plugin!(register);

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::Value;

    /// 譜面のオシレータの名前の並びが ibgm-osc の組み込みと同じ
    #[test]
    fn waves_match_osc_kinds() {
        let names: Vec<&str> = ibgm_osc::KINDS.iter().map(|k| k.name()).collect();
        assert_eq!(names, WAVES);
    }

    const SR: f32 = 48_000.0;

    /// 既定値の並びに (名前, 値) を上書きした表
    fn map(set: &[(&str, Value)]) -> ParamMap {
        let mut m = ParamMap::defaults(synth_params());
        for (n, v) in set {
            m.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = v.clone();
        }
        m
    }

    fn text(s: &str) -> Value {
        Value::Text(s.into())
    }

    /// 段の値 vals を step に、変調 (src: step → dst, depth) を 1 本
    fn stepped(osc: &str, vals: &[f32], dst: &str, depth: f32, more: &[(&str, Value)]) -> ParamMap {
        let mut set: Vec<(&str, Value)> = vec![
            ("osc", text(osc)),
            ("mods.0.src", text("step")),
            ("mods.0.dst", text(dst)),
            ("mods.0.depth", Value::Num(depth)),
            ("sustain", Value::Num(1.0)),
        ];
        for (i, v) in vals.iter().enumerate() {
            set.push((STEP_NUMS[i].0, Value::Num(*v)));
        }
        set.extend(more.iter().cloned());
        map(&set)
    }

    /// 1 音 (A3) を n サンプル鳴らした左チャンネル。bpm のテンポ、制御ブロックの中は chunks の長さで区切って描く
    fn play(m: &ParamMap, bpm: f32, n: usize, chunks: &[usize]) -> Vec<f32> {
        play_lr(m, 57.0, 7, bpm, n, chunks).0
    }

    /// 1 音 (音程 midi、種 seed) を n サンプル鳴らした左右
    fn play_lr(
        m: &ParamMap,
        midi: f32,
        seed: u32,
        bpm: f32,
        n: usize,
        chunks: &[usize],
    ) -> (Vec<f32>, Vec<f32>) {
        let mut s = SYNTH.create(m, SR, seed).unwrap();
        let spb = SR * 60.0 / bpm;
        s.note_on(1, Some(midi), 0.8, false, n as u32);
        let (mut out, mut out_r) = (vec![], vec![]);
        let (mut l, mut r) = ([0.0; CTRL], [0.0; CTRL]);
        for b in 0..n / CTRL {
            let frame = (b * CTRL) as u64;
            s.control(&Ctx {
                sr: SR,
                spb,
                beat: frame as f64 / spb as f64,
                frame,
            });
            let mut i = 0;
            for &c in chunks.iter().cycle() {
                let e = (i + c).min(CTRL);
                s.render(&mut l[i..e], &mut r[i..e]);
                i = e;
                if i == CTRL {
                    break;
                }
            }
            out.extend_from_slice(&l);
            out_r.extend_from_slice(&r);
        }
        (out, out_r)
    }

    /// 4 項の Blackman-Harris 窓を掛けた x の、周波数 f Hz の成分のパワー
    fn power(x: &[f32], f: f32) -> f64 {
        let n = x.len() as f64;
        let tau = std::f64::consts::TAU;
        let (mut c, mut s) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let p = tau * i as f64 / (n - 1.0);
            let w =
                0.35875 - 0.48829 * p.cos() + 0.14128 * (2.0 * p).cos() - 0.01168 * (3.0 * p).cos();
            let ph = tau * f as f64 * i as f64 / SR as f64;
            c += *v as f64 * w * ph.cos();
            s += *v as f64 * w * ph.sin();
        }
        c * c + s * s
    }

    fn db(a: f64, b: f64) -> f64 {
        10.0 * (a / b).log10()
    }

    /// 段 k (spb・rate から) の後半の、隣り合うサンプルの差の二乗平均 (高域のエネルギー。段の頭の均しは避ける)
    fn hf(x: &[f32], k: usize, step_len: usize) -> f32 {
        let a = k * step_len + step_len / 2;
        let w = &x[a..(k + 1) * step_len];
        w.windows(2).map(|d| (d[1] - d[0]).powi(2)).sum::<f32>() / w.len() as f32
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// エンジンと同じ順番 (制御ブロックの頭で control → その位置のノート) で、1 つ目の制御ブロックの位置 at に
    /// 音 (A2) を置いて 2 ブロック描いた左チャンネル
    fn head(set: &[(&str, Value)], at: usize) -> Vec<f32> {
        let mut s = SYNTH.create(&map(set), SR, 7).unwrap();
        let ctx = |frame: u64| Ctx {
            sr: SR,
            spb: SR / 2.0,
            beat: frame as f64 / (SR / 2.0) as f64,
            frame,
        };
        let (mut l, mut r) = ([0.0; 2 * CTRL], [0.0; 2 * CTRL]);
        s.control(&ctx(0));
        s.render(&mut l[..at], &mut r[..at]);
        s.note_on(1, Some(45.0), 0.8, false, 1000);
        s.render(&mut l[at..CTRL], &mut r[at..CTRL]);
        s.control(&ctx(CTRL as u64));
        s.render(&mut l[CTRL..], &mut r[CTRL..]);
        l.to_vec()
    }

    /// 声の頭のサンプルからフィルタと音の高さが効く (次の制御ブロックの頭を待たない)。
    /// lp は頭の区間が無音でない、hp は低い音を素通ししない。ノートがブロックの頭でも途中でも同じ
    #[test]
    fn filter_from_voice_start() {
        let e = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
        for at in [0, 11] {
            let lp = head(
                &[
                    ("filter.mode", text("lp")),
                    ("filter.cutoff", Value::Num(2000.0)),
                ],
                at,
            );
            assert!(e(&lp[at + 4..CTRL]) > 1e-3, "lp at {at}: {:?}", &lp[..CTRL]);
            let off = head(&[], at);
            let hp = head(
                &[
                    ("filter.mode", text("hp")),
                    ("filter.cutoff", Value::Num(4000.0)),
                ],
                at,
            );
            let (o, h) = (e(&off[at..CTRL]), e(&hp[at..CTRL]));
            assert!(h < o * 0.3, "hp at {at}: {h} / off {o}");
            if at == 0 {
                // ブロックの頭のノートは、control より先にノートを渡したときと同じ音 (音の高さも頭から効く)
                let set = [
                    ("filter.mode", text("lp")),
                    ("filter.cutoff", Value::Num(2000.0)),
                ];
                let mut s = SYNTH.create(&map(&set), SR, 7).unwrap();
                s.note_on(1, Some(45.0), 0.8, false, 1000);
                s.control(&Ctx {
                    sr: SR,
                    spb: SR / 2.0,
                    beat: 0.0,
                    frame: 0,
                });
                let (mut l, mut r) = ([0.0; CTRL], [0.0; CTRL]);
                s.render(&mut l, &mut r);
                assert_eq!(l[..], lp[..CTRL]);
            }
        }
    }

    /// 譜面の `filter.mode: lp24` が効く (同じカットオフの lp より高域が少ない。2 階差分のエネルギーで比べる)
    #[test]
    fn lp24_from_params() {
        let run = |mode: &str| {
            let m = map(&[
                ("filter.mode", text(mode)),
                ("filter.cutoff", Value::Num(800.0)),
                ("sustain", Value::Num(1.0)),
            ]);
            let x = play(&m, 120.0, 9600, &[CTRL]);
            x[4800..]
                .windows(3)
                .map(|w| (w[2] - 2.0 * w[1] + w[0]).powi(2))
                .sum::<f32>()
        };
        let (lp, lp24) = (run("lp"), run("lp24"));
        assert!(lp24 < lp * 0.5, "{lp} {lp24}");
    }

    /// 16 分ごとに段の値どおりにカットオフが動く (高域のエネルギーが段の値の順に並ぶ)
    #[test]
    fn step_moves_cutoff_per_16th() {
        let vals = [0.0, 1.0, 0.5, 0.0, 1.0, 0.25, 0.75, 0.0];
        let more = [
            ("filter.mode", text("lp")),
            ("filter.cutoff", Value::Num(300.0)),
            ("filter.reso", Value::Num(0.1)),
        ];
        let m = stepped("saw", &vals, "cutoff", 4.0, &more);
        let step_len = (SR * 0.5 * 0.25) as usize; // 120 BPM の 16 分 = 6000 サンプル
        let x = play(&m, 120.0, step_len * 8, &[CTRL]);
        let e: Vec<f32> = (0..8).map(|k| hf(&x, k, step_len)).collect();
        for i in 0..8 {
            for j in 0..8 {
                if vals[i] > vals[j] {
                    assert!(
                        e[i] > e[j] * 1.5,
                        "段 {i} ({}) と {j} ({}): {e:?}",
                        vals[i],
                        vals[j]
                    );
                }
            }
        }
    }

    /// 段の切り替わる位置 (音量のゲートが閉じる最初のサンプル)
    fn first_close(x: &[f32]) -> usize {
        // 1 段目は開き (値 0 → 音量 1)、2 段目で閉じる (値 -1 → 0)。50 サンプルの窓の RMS が開きの 1 割を切る所
        let open = rms(&x[2000..4000]);
        (0..x.len() - 50)
            .find(|&i| i > 2000 && rms(&x[i..i + 50]) < open * 0.1)
            .unwrap()
    }

    /// テンポを変えると段の長さ (サンプル) が追従する
    #[test]
    fn step_length_follows_tempo() {
        let vals = [0.0, -1.0, 0.0, -1.0];
        for bpm in [120.0f32, 150.0] {
            let m = stepped("sine", &vals, "amp", 1.0, &[("step.len", Value::Num(4.0))]);
            let x = play(&m, bpm, 48_000, &[CTRL]);
            let want = SR * 60.0 / bpm * 0.25;
            let got = first_close(&x) as f32;
            // 4 ms の均しの途中で窓が閉じを捉える
            assert!((got - want).abs() < SR * 0.006, "{bpm} BPM: {got} / {want}");
        }
    }

    /// 小節の頭 (4/4 で 4 拍ごと) では必ず 1 段目、len を変えても 1 巡が拍に揃う
    #[test]
    fn step_restarts_at_bar_head() {
        let mut s = StepP {
            rate: 0.25,
            len: 16.0,
            ..StepP::default()
        };
        for (i, v) in s.v.iter_mut().enumerate() {
            *v = i as f32;
        }
        let spb = SR / 2.0;
        for bar in 0..64 {
            let b = bar as f64 * 4.0;
            assert_eq!(s.at(b + 0.01, spb, SR), 0.0);
            assert_eq!(s.at(b + 0.26, spb, SR), 1.0);
            assert_eq!(s.at(b + 3.99, spb, SR), 15.0);
        }
        // 8 分 × 8 段も 1 小節で一巡
        s.rate = 0.5;
        s.len = 8.0;
        assert_eq!(s.at(4.01, spb, SR), 0.0);
        assert_eq!(s.at(7.6, spb, SR), 7.0);
    }

    /// glide 0 で音量を 0 / 1 で刻んでも、隣り合うサンプルの差の最大が刻まない音とほぼ同じ (クリックが無い)
    #[test]
    fn step_gate_has_no_click() {
        let vals: Vec<f32> = (0..16)
            .map(|i| if i % 2 == 0 { 0.0 } else { -1.0 })
            .collect();
        let gated = stepped("sine", &vals, "amp", 1.0, &[]);
        let plain = stepped("sine", &[], "amp", 1.0, &[]);
        let dmax = |x: &[f32]| {
            x.windows(2)
                .map(|d| (d[1] - d[0]).abs())
                .fold(0.0, f32::max)
        };
        // アタックの頭を避ける
        let g = play(&gated, 128.0, 48_000, &[CTRL]);
        let p = play(&plain, 128.0, 48_000, &[CTRL]);
        let (dg, dp) = (dmax(&g[960..]), dmax(&p[960..]));
        assert!(dg < dp * 1.25, "刻み {dg} / なし {dp}");
        // 閉じた段は無音に近い
        let step_len = (SR * 60.0 / 128.0 * 0.25) as usize;
        assert!(rms(&g[step_len + step_len / 2..2 * step_len]) < 1e-3);
    }

    /// reso にも掛かる (レゾナンスの高い段は、カットオフ付近の山で音量が上がる)
    #[test]
    fn step_moves_reso() {
        let vals = [0.0, 1.0, 0.0, 1.0];
        let more = [
            ("filter.mode", text("lp")),
            ("filter.cutoff", Value::Num(800.0)),
            ("filter.reso", Value::Num(0.0)),
            ("step.len", Value::Num(4.0)),
        ];
        let m = stepped("saw", &vals, "reso", 0.95, &more);
        let step_len = (SR * 0.5 * 0.25) as usize;
        let x = play(&m, 120.0, step_len * 4, &[CTRL]);
        let r: Vec<f32> = (0..4)
            .map(|k| rms(&x[k * step_len + step_len / 2..(k + 1) * step_len]))
            .collect();
        assert!(r[1] > r[0] * 1.3 && r[3] > r[2] * 1.3, "{r:?}");
    }

    /// step を入力にしない音は、段の値を書いても書かなくても同じ。同じ譜面は 2 回とも同じ、描画の区切り方に依らない
    #[test]
    fn step_is_inert_deterministic_and_block_invariant() {
        let base = map(&[
            ("filter.mode", text("lp")),
            ("filter.cutoff", Value::Num(900.0)),
        ]);
        let mut with_vals = base.clone();
        for (n, _) in &STEP_NUMS[..16] {
            with_vals.0.iter_mut().find(|(k, _)| k == n).unwrap().1 = Value::Num(1.0);
        }
        let a = play(&base, 128.0, 24_000, &[CTRL]);
        assert_eq!(a, play(&with_vals, 128.0, 24_000, &[CTRL]));
        let m = stepped(
            "saw",
            &[1.0, 0.0, 0.5, -1.0],
            "cutoff",
            2.0,
            &[("filter.mode", text("lp")), ("step.glide", Value::Num(0.1))],
        );
        let x = play(&m, 128.0, 24_000, &[CTRL]);
        assert_eq!(x, play(&m, 128.0, 24_000, &[CTRL]));
        assert_eq!(x, play(&m, 128.0, 24_000, &[5, 27]));
        assert_eq!(x, play(&m, 128.0, 24_000, &[1, 13, 18]));
    }

    /// oversample: A6 (1760 Hz) の saw 1 本で、折り返しの周波数 (48 kHz − 1760k と 1760k − 48 kHz。基音の格子から
    /// 480 Hz・1280 Hz ずれた所) のいちばん大きい成分が 20 dB 以上減り、基音の −60 dB より下になる。基音の大きさの差は 0.1 dB 未満
    #[test]
    fn oversample_reduces_osc_aliasing() {
        // 窓 (4 項の Blackman-Harris) を掛けた 1 秒の、周波数 f (整数 Hz) の成分のパワー
        let measure = |os: bool| {
            let m = map(&[
                ("sustain", Value::Num(1.0)),
                ("oversample", Value::Bool(os)),
            ]);
            let mut s = SYNTH.create(&m, SR, 7).unwrap();
            s.note_on(1, Some(93.0), 0.8, false, 0);
            let (mut x, mut l, mut r) = (vec![], [0.0; CTRL], [0.0; CTRL]);
            for b in 0..(60_000 / CTRL) {
                let frame = (b * CTRL) as u64;
                s.control(&Ctx {
                    sr: SR,
                    spb: SR / 2.0,
                    beat: frame as f64 / 24_000.0,
                    frame,
                });
                s.render(&mut l, &mut r);
                x.extend_from_slice(&l);
            }
            let x = &x[9600..9600 + 48_000];
            let power = |f: u32| power(x, f as f32);
            let fund = power(1760);
            let alias = (0..14)
                .flat_map(|j| [480 + 1760 * j, 1280 + 1760 * j])
                .filter(|f| *f < 24_000)
                .map(power)
                .fold(0.0, f64::max);
            (10.0 * (alias / fund).log10(), fund)
        };
        let ((plain, f0), (over, f1)) = (measure(false), measure(true));
        println!("折り返しの最大: そのまま {plain:.1} dB → 4 倍 {over:.1} dB");
        assert!(over < plain - 20.0 && over < -60.0, "{plain} {over}");
        assert!((10.0 * (f1 / f0).log10()).abs() < 0.1, "{f0} {f1}");
    }

    /// osc_bits: 既定 (0) は値を変えない。4 bit の三角波は 16 段前後の階段 (サンプルの値の種類)
    #[test]
    fn osc_bits_quantizes_waveform() {
        let mut x: Vec<f32> = (0..1000).map(|i| (i as f32 * 0.37).sin() * 0.9).collect();
        let y = x.clone();
        quantize(&mut x, 0);
        assert_eq!(x, y);
        assert_eq!(map(&[]).int("osc_bits").unwrap(), 0);
        let levels = |bits: i64| {
            let m = map(&[
                ("osc", text("triangle")),
                ("sustain", Value::Num(1.0)),
                ("osc_bits", Value::Int(bits)),
            ]);
            let x = play(&m, 120.0, 24_000, &[CTRL]);
            let mut v: Vec<u32> = x[12_000..].iter().map(|v| v.to_bits()).collect();
            v.sort();
            v.dedup();
            v.len()
        };
        let n4 = levels(4);
        assert!((15..=17).contains(&n4), "4 bit: {n4} 段");
        assert!(levels(0) > 200);
    }

    /// env_bits: 既定 (0) は値を変えない。4 bit では減衰・余韻の音量の値が 16 種類以下 (0〜15 の段)
    #[test]
    fn env_bits_quantizes_amp_envelope() {
        assert_eq!(map(&[]).int("env_bits").unwrap(), 0);
        let c = EnvC::new(0.001, 0.12, 0.5, 0.04, SR, false);
        let mut e = Env::default();
        e.trigger();
        let mut raw = vec![];
        for i in 0..24_000 {
            if i == 12_000 {
                e.release();
            }
            raw.push(e.next(&c));
        }
        assert!(
            raw.iter()
                .all(|&x| env_quantize(x, 0).to_bits() == x.to_bits())
        );
        let mut q: Vec<u32> = raw.iter().map(|&x| env_quantize(x, 4).to_bits()).collect();
        q.sort();
        q.dedup();
        assert!(q.len() <= 16 && q.len() >= 10, "4 bit: {} 種類", q.len());
        // シンセを通しても効く (0 と 4 で出力が変わる)
        let m = |bits: i64| {
            map(&[
                ("osc", text("pulse")),
                ("decay", Value::Num(0.12)),
                ("sustain", Value::Num(0.5)),
                ("env_bits", Value::Int(bits)),
            ])
        };
        assert_ne!(
            play(&m(0), 120.0, 12_000, &[CTRL]),
            play(&m(4), 120.0, 12_000, &[CTRL])
        );
    }

    /// コム: A3 の saw をカットオフ 880 Hz に通すと、880 Hz の整数倍 (4・8・12 倍音) が山、その間 (6・10 倍音) が谷。
    /// フィルタなしとの比で 15 dB 以上の差
    #[test]
    fn comb_peaks_at_cutoff_multiples() {
        let run = |mode: &str| {
            let m = map(&[
                ("filter.mode", text(mode)),
                ("filter.cutoff", Value::Num(880.0)),
                ("filter.reso", Value::Num(0.9)),
                ("sustain", Value::Num(1.0)),
            ]);
            let x = play(&m, 120.0, 48_000 + 9600, &[CTRL]);
            let x = &x[9600..];
            [880.0, 1760.0, 2640.0, 1320.0, 2200.0].map(|f| power(x, f))
        };
        let (off, comb) = (run("off"), run("comb"));
        let g: Vec<f64> = (0..5).map(|i| db(comb[i], off[i])).collect();
        println!("コムの利得 (山 880・1760・2640、谷 1320・2200): {g:.1?}");
        for p in &g[..3] {
            for v in &g[3..] {
                assert!(p - v > 15.0, "{g:?}");
            }
        }
    }

    /// ノッチ: カットオフで深い谷、2 オクターブ離れた所はほぼ素通し (dsp の SVF の出力)
    #[test]
    fn notch_dips_at_cutoff() {
        let gain = |f: f32| {
            let mut svf = Svf::default();
            svf.set(1000.0, 0.2, SR);
            let x: Vec<f32> = (0..48_000)
                .map(|i| (TAU * f * i as f32 / SR).sin())
                .collect();
            let y: Vec<f32> = x
                .iter()
                .map(|&v| svf.process(v, FilterMode::Notch))
                .collect();
            20.0 * (rms(&y[24_000..]) / rms(&x[24_000..])).log10()
        };
        let (at, lo, hi) = (gain(1000.0), gain(250.0), gain(4000.0));
        println!("ノッチ: 1 kHz {at:.1} dB、250 Hz {lo:.2} dB、4 kHz {hi:.2} dB");
        assert!(at < -40.0 && lo > -1.0 && hi > -1.0, "{at} {lo} {hi}");
        // シンセの譜面から選べて、off と違う音になる
        let m = |mode: &str| {
            map(&[
                ("filter.mode", text(mode)),
                ("filter.cutoff", Value::Num(660.0)),
            ])
        };
        assert_ne!(
            play(&m("notch"), 120.0, 4800, &[CTRL]),
            play(&m("off"), 120.0, 4800, &[CTRL])
        );
    }

    /// フォルマント: A1 (55 Hz) の saw を母音ごとに通すと、200〜1200 Hz でいちばん強い倍音 (saw の 1/n を戻した値) が
    /// 表の第 1 フォルマントの隣 (±1 倍音) に来る。A・E・I・O は第 2 フォルマントも (U は第 2 が −20 dB で第 1 の裾に埋もれる)
    #[test]
    fn formant_peaks_per_vowel() {
        const F0: f32 = 55.0;
        // 第 2 フォルマントを探す範囲
        let f2_range = [
            (900.0, 2400.0),
            (1000.0, 2400.0),
            (1000.0, 2400.0),
            (650.0, 1500.0),
        ];
        for (v, row) in VOWELS.iter().enumerate() {
            let m = map(&[
                ("osc", text("saw")),
                ("filter.mode", text("formant")),
                ("filter.vowel", Value::Num(v as f32)),
                ("filter.reso", Value::Num(0.5)),
                ("sustain", Value::Num(1.0)),
            ]);
            let (x, _) = play_lr(&m, 33.0, 7, 120.0, 48_000 + 9600, &[CTRL]);
            let x = &x[9600..];
            let peak = |lo: f32, hi: f32| {
                ((lo / F0).ceil() as u32..=(hi / F0) as u32)
                    .map(|n| (n, power(x, n as f32 * F0) * (n * n) as f64))
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap()
                    .0 as f32
                    * F0
            };
            let f1 = peak(200.0, 1200.0);
            println!("母音 {v}: 第 1 の山 {f1} Hz (表 {})", row[0][0]);
            assert!((f1 - row[0][0]).abs() <= F0 * 1.01, "母音 {v}: {f1}");
            if let Some(&(lo, hi)) = f2_range.get(v) {
                let f2 = peak(lo, hi);
                println!("母音 {v}: 第 2 の山 {f2} Hz (表 {})", row[1][0]);
                assert!((f2 - row[1][0]).abs() <= F0 * 1.01, "母音 {v}: {f2}");
            }
        }
    }

    /// フォルマントの音量が lp (カットオフ 8 kHz) と大きく違わない (A3 の saw、母音 A と I で ±6 dB 以内)。
    /// `vowel` の変調 (step 1 × depth 4) は、`filter.vowel: 4` と同じ音
    #[test]
    fn formant_level_and_vowel_mod() {
        let lp = rms(&play(
            &map(&[("filter.mode", text("lp")), ("sustain", Value::Num(1.0))]),
            120.0,
            24_000,
            &[CTRL],
        ));
        for v in [0.0, 2.0] {
            let m = map(&[
                ("filter.mode", text("formant")),
                ("filter.vowel", Value::Num(v)),
                ("sustain", Value::Num(1.0)),
            ]);
            let g = 20.0 * (rms(&play(&m, 120.0, 24_000, &[CTRL])) / lp).log10();
            println!("フォルマント (母音 {v}) の音量: lp との差 {g:.1} dB");
            assert!(g.abs() < 6.0, "{v}: {g}");
        }
        let fixed = map(&[
            ("filter.mode", text("formant")),
            ("filter.vowel", Value::Num(4.0)),
            ("sustain", Value::Num(1.0)),
        ]);
        let moved = stepped(
            "saw",
            &[1.0; 16],
            "vowel",
            4.0,
            &[("filter.mode", text("formant"))],
        );
        assert_eq!(
            play(&fixed, 120.0, 9600, &[CTRL]),
            play(&moved, 120.0, 9600, &[CTRL])
        );
    }

    /// S&H: テンポ同期 (16 分) の lfo1 を音量に掛けると、16 分の中は一定、16 分ごとに値が変わる。
    /// 同じ種では 2 回とも同じ・描画の区切り方に依らず、種を変えると変わる
    #[test]
    fn sample_and_hold_steps_deterministically() {
        let m = map(&[
            ("osc", text("sine")),
            ("sustain", Value::Num(1.0)),
            ("lfo1.wave", text("random")),
            ("lfo1.sync", Value::Num(0.25)),
            ("mods.0.src", text("lfo1")),
            ("mods.0.dst", text("amp")),
            ("mods.0.depth", Value::Num(0.5)),
        ]);
        let step = (SR * 0.5 * 0.25) as usize;
        let (x, _) = play_lr(&m, 57.0, 7, 120.0, step * 8, &[CTRL]);
        // 段の頭の均しの後を 2 つに分けた RMS (A3 の 1 周期の整数倍に近い 2400 サンプル)
        let lv: Vec<[f32; 2]> = (0..8)
            .map(|k| {
                let a = k * step + 1000;
                [rms(&x[a..a + 2400]), rms(&x[a + 2400..a + 4800])]
            })
            .collect();
        println!("S&H の段ごとの音量: {lv:.3?}");
        for [a, b] in &lv[1..] {
            assert!((a - b).abs() < a * 0.02, "{lv:?}");
        }
        let mut v: Vec<f32> = lv.iter().map(|x| x[0]).collect();
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        assert!(v.len() >= 5, "{lv:?}");
        assert_eq!(x, play_lr(&m, 57.0, 7, 120.0, step * 8, &[5, 27]).0);
        assert_ne!(x, play_lr(&m, 57.0, 8, 120.0, step * 8, &[CTRL]).0);
        // 自走 (rate Hz) でも周期ごとに値が変わる (dsp の Lfo)
        let mut lfo = Lfo::default();
        let ctx = Ctx {
            sr: SR,
            spb: SR / 2.0,
            beat: 0.0,
            frame: 0,
        };
        let mut seen = vec![];
        for _ in 0..3000 {
            lfo.control(50.0, 0.0, &ctx);
            seen.push(lfo.at(LfoWave::Random, 0.0, 0.0));
        }
        seen.dedup();
        // 2 秒 × 50 Hz = 100 周期
        assert!((99..=101).contains(&seen.len()), "{}", seen.len());
    }

    /// osc2・サブのパンと減衰: パン 1 で右だけに出る (左は osc2 / サブ無しと 1 ビットも同じ)、減衰で後半は消える
    #[test]
    fn osc2_and_sub_pan_and_decay() {
        for (lv, pan, dec, wave) in [
            ("osc2_level", "osc2_pan", "osc2_decay", "osc2"),
            ("sub", "sub_pan", "sub_decay", "sub_wave"),
        ] {
            let base = [
                ("osc", text("sine")),
                (wave, text("square")),
                ("sustain", Value::Num(1.0)),
            ];
            let with = |set: &[(&str, Value)]| {
                let mut v = base.to_vec();
                v.extend(set.iter().cloned());
                play_lr(&map(&v), 57.0, 7, 120.0, 24_000, &[CTRL])
            };
            let none = with(&[]);
            let right = with(&[(lv, Value::Num(0.5)), (pan, Value::Num(1.0))]);
            assert_eq!(right.0, none.0, "{pan}");
            assert!(rms(&right.1) > rms(&none.1) * 1.2, "{pan}");
            // 中央 (既定) は左右同じ
            let mid = with(&[(lv, Value::Num(0.5))]);
            assert_eq!(mid.0, mid.1);
            // 減衰 30 ms: 頭は右が大きく、0.25 秒より後は左右ほぼ同じ
            let d = with(&[
                (lv, Value::Num(0.5)),
                (pan, Value::Num(1.0)),
                (dec, Value::Num(0.03)),
            ]);
            let diff = |a: usize, b: usize| {
                let v: Vec<f32> = (a..b).map(|i| d.1[i] - d.0[i]).collect();
                rms(&v)
            };
            let (head, tail) = (diff(240, 960), diff(12_000, 24_000));
            assert!(tail < head * 1e-3, "{dec}: {head} {tail}");
        }
    }

    /// フィルタの前の歪み: A6 の sine に drive 8 で 3 倍音が 30 dB 以上増える。声は自動で 4 倍で回るので、
    /// 折り返しの周波数 (oversample の試験と同じ格子) のいちばん大きい成分は基音の −90 dB より下
    #[test]
    fn drive_adds_harmonics_without_aliasing() {
        let run = |drive: f32| {
            let m = map(&[
                ("osc", text("sine")),
                ("sustain", Value::Num(1.0)),
                ("filter.drive", Value::Num(drive)),
            ]);
            let (x, _) = play_lr(&m, 93.0, 7, 120.0, 48_000 + 9600, &[CTRL]);
            let x = &x[9600..];
            let fund = power(x, 1760.0);
            let alias = (0..14)
                .flat_map(|j| [480 + 1760 * j, 1280 + 1760 * j])
                .filter(|f| *f < 24_000)
                .map(|f| power(x, f as f32))
                .fold(0.0, f64::max);
            (db(power(x, 5280.0), fund), db(alias, fund))
        };
        let ((h0, _), (h8, a8)) = (run(0.0), run(8.0));
        println!("drive: 3 倍音 {h0:.1} → {h8:.1} dB、折り返しの最大 {a8:.1} dB");
        assert!(h8 > h0 + 30.0 && a8 < -90.0, "{h0} {h8} {a8}");
        let m = map(&[("filter.drive", Value::Num(1.0))]);
        assert_eq!(
            SYNTH.create(&m, SR, 1).unwrap().latency(),
            DOWN4_DELAY as u32
        );
    }
}
