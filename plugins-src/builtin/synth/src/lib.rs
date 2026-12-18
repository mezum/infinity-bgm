//! 組み込みのシンセ `synth` (合成の内側。docs/plugins.md 4.1.30。`cargo xtask wasm` が plugins/builtin/synth/synth.wasm に置く)。
//!
//! 譜面の型 (ibgm-core の `SynthParams`・プリセット) からは切り離してあり、パラメータは
//! 第三者の音源と同じ平らな [`ParamDesc`] の並び ([`InstrumentKind`]) で受け取る。本体は譜面の型をこの並びに写して渡す
//! (プリセット・キットの解決、YAML の読み書きは本体の仕事)。依存は SDK と共有の部品 (ibgm-dsp・ibgm-osc) だけ。
//!
//! 計算の順番は PCM を決めるので、変えると既存の曲の音が変わる (`scripts/baseline.sh` で確かめる)。

mod env;

use env::{Env, EnvC, Stage};
use ibgm_dsp::os::{DOWN4_DELAY, Down4};
use ibgm_dsp::params::{choice, flag, int, pick, read_nums};
use ibgm_dsp::{FilterMode, Lfo, LfoWave, Svf, nums, rand};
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
const MOD_DSTS: &[&str] = &[
    "pitch", "pw", "cutoff", "amp", "pan", "fm", "decay", "detune", "reso",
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
        p.uni_taper = m.num("uni_taper")?;
        p.oversample = m.flag("oversample")?;
        for (i, (name, _)) in STEP_NUMS.iter().enumerate() {
            *step_mut(&mut p.step, i).unwrap() = m.num(name)?;
        }
        Ok(p)
    }
}

/// オートメーション: パラメータの並びの番号 index の値を v にする (数値のものだけ。それ以外・使っていない変調の欄は何もしない)
fn set_index(p: &mut Params, index: usize, v: f32) {
    if synth_params()
        .get(index)
        .is_some_and(|d| d.name == "uni_taper")
    {
        p.uni_taper = v;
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

impl InstrumentKind for SynthInst {
    fn name(&self) -> &str {
        "synth"
    }
    fn params(&self) -> &[ParamDesc] {
        synth_params()
    }
    fn create(&self, m: &ParamMap, sr: f32, seed: u32) -> Result<Box<dyn Instrument>, String> {
        let p = Params::from_map(m)?;
        let n = if p.voices == 0 { 1 } else { p.voices.min(32) } as usize;
        let v = Voice::default();
        let kind = |w: usize| {
            *ibgm_osc::KINDS
                .iter()
                .find(|k| k.name() == WAVES[w])
                .expect("組み込みのオシレータ")
        };
        // 声の内側のレート (oversample のとき 4 倍。撥弦の長さ・デューティの均しの時間がこのレートで決まる)
        let k = if p.oversample { OS } else { 1 };
        let per_voice = |w: usize| {
            (0..n)
                .map(|_| kind(w).create(sr * k as f32))
                .collect::<Vec<_>>()
        };
        // osc2・サブは位相だけで決まる波形のときだけ鳴る (osc2・sub_wave は変更できない)
        let side = |w: usize| if phase_only(w) { per_voice(w) } else { vec![] };
        let mut s = Synth {
            kind: kind(p.osc),
            oscs: per_voice(p.osc),
            osc2: side(p.osc2),
            subs: side(p.sub_wave),
            oparams: vec![],
            buf: Box::new(Bufs {
                inc: [0.0; MAX_UNI * OS * MAX_BLOCK],
                base: [0.0; OS * MAX_BLOCK],
                duty: [0.0; OS * MAX_BLOCK],
                fm: [0.0; OS * MAX_BLOCK],
                half: [0.5; OS * MAX_BLOCK],
                side: [[0.0; OS * MAX_BLOCK]; 3],
                o: [[0.0; OS * MAX_BLOCK]; 2],
            }),
            vbuf: (0..n)
                .map(|_| VoiceBuf {
                    m: 0,
                    l: [0.0; OS * MAX_BLOCK],
                    r: [0.0; OS * MAX_BLOCK],
                    amp: [0.0; MAX_BLOCK],
                })
                .collect(),
            k,
            down: Default::default(),
            voices: vec![v; n],
            amp_c: EnvC::default(),
            filt_c: EnvC::default(),
            env2_c: EnvC::default(),
            lfo: 0.0,
            lfos: [Lfo::default(); 2],
            ratios: [1.0; MAX_UNI],
            sr,
            clock: 0,
            rng: seed,
            amp_pan: p.mods.iter().any(|m| matches!(m.dst, Dst::Amp | Dst::Pan)),
            env2: p.mods.iter().any(|m| m.src == Src::Env2),
            decay_mod: p.mods.iter().any(|m| m.dst == Dst::Decay),
            step_on: p.mods.iter().any(|m| m.src == Src::Step),
            step: 0.0,
            nz_c: 1.0,
            p,
        };
        s.load_oparams();
        Ok(Box::new(s))
    }
}

struct Synth {
    /// 声の内側のレートの倍率 (1 か `OS`) と、`OS` のときの出口の左右の間引き
    k: usize,
    down: [Down4; 2],
    /// 主オシレータの種類と、ボイスごとの実行時のオシレータ (osc2・サブは鳴らせる波形のときだけ。それ以外は空)
    kind: &'static dyn OscKind,
    oscs: Vec<Box<dyn Osc>>,
    osc2: Vec<Box<dyn Osc>>,
    subs: Vec<Box<dyn Osc>>,
    /// 主オシレータの種類のパラメータ (`kind.params()` の並び) の今の値
    oparams: Vec<f32>,
    buf: Box<Bufs>,
    vbuf: Vec<VoiceBuf>,
    p: Params,
    voices: Vec<Voice>,
    amp_c: EnvC,
    filt_c: EnvC,
    env2_c: EnvC,
    /// フィルタ LFO の値
    lfo: f32,
    /// モジュレーション用 LFO 1 / 2
    lfos: [Lfo; 2],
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
    /// ノイズの減衰の 1 サンプルあたりの係数 (noise_decay > 0 のとき)
    nz_c: f32,
}

/// ブロック描画の作業領域 (ボイスごとに使い回す)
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
    /// osc2・サブの出力 (L・R)。oversample のときは、間引く前の声の和にも使う
    o: [[f32; OS * MAX_BLOCK]; 2],
}

/// ボイスごとのブロック描画の結果
struct VoiceBuf {
    /// 鳴っているサンプル数 (この後ろは鳴り終わっている)
    m: usize,
    /// フィルタ前の音 (オシレータ・osc2・ノイズ・サブの和。内側のレート)
    l: [f32; OS * MAX_BLOCK],
    r: [f32; OS * MAX_BLOCK],
    /// 音量エンベロープ × ベロシティ (出力のレート。内側では k サンプルずつ同じ値)
    amp: [f32; MAX_BLOCK],
}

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
    /// ユニゾンごとの位相の増分 (制御レートで更新してオシレータに渡す)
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
    fl: Svf,
    fr: Svf,
    /// ボイスの乱数 (ユニゾンの初期位相とノイズ)
    noise: u32,
    /// ボイスごとの音量エンベロープの係数 (decay への割り当てがあるとき)
    amp_c: EnvC,
    /// ノイズの音量 (noise_decay > 0 のとき発音ごとに 1 から減衰)
    nz: f32,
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

impl Synth {
    fn unison(&self) -> usize {
        (self.p.unison as usize).clamp(1, MAX_UNI)
    }

    /// 主オシレータの種類のパラメータを、同じ名前のシンセの数値のプロパティから読み直す
    fn load_oparams(&mut self) {
        self.oparams.clear();
        for d in self.kind.params() {
            if let Param::Num(def) = d.default {
                self.oparams.push(num(&mut self.p, d.name).unwrap_or(def));
            }
        }
    }
}

impl Instrument for Synth {
    /// `oversample` の出口の間引きの分
    fn latency(&self) -> u32 {
        if self.k == OS { DOWN4_DELAY as u32 } else { 0 }
    }
    fn note_off(&mut self, id: u32) {
        for v in self.voices.iter_mut().filter(|v| v.id == id) {
            v.held = false;
            v.amp.release();
            v.fenv.release();
            v.env2.release();
        }
    }

    fn set(&mut self, index: usize, v: f32) {
        set_index(&mut self.p, index, v);
        self.load_oparams();
    }

    /// ボイスごとにブロックで エンベロープ → オシレータ → osc2・ノイズ・サブを足す、のあと、
    /// サンプルごと・ボイスごとにフィルタ・音量を掛けて足す (フィルタの帰還はボイスをまたいで並べた方が速い)。
    /// 各サンプルの演算の順番は 1 サンプルずつ作っていたときと同じ (ボイスの和もボイスの順)
    fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let len = out_l.len();
        let n = self.unison();
        let Synth {
            p,
            voices,
            oscs,
            osc2,
            subs,
            oparams,
            buf: b,
            vbuf,
            k: os,
            down,
            ..
        } = self;
        let p = &*p;
        // 内側のレートの倍率と、その長さ
        let (os, osf) = (*os, *os as f32);
        let stepped = p.pw_steps > 0;
        let o2 = p.osc2_level > 0.0 && !osc2.is_empty();
        let sub = p.sub > 0.0 && !subs.is_empty();
        for (vi, v) in voices.iter_mut().enumerate() {
            let vb = &mut vbuf[vi];
            vb.m = 0;
            if v.amp.stage == Stage::Idle {
                continue;
            }
            // エンベロープは音に依らないので先に進め、鳴り終わるまでの長さ m を決める
            let c = if self.decay_mod { v.amp_c } else { self.amp_c };
            let mut m = 0;
            while m < len {
                v.fenv.next(&self.filt_c);
                if self.env2 {
                    v.env2.next(&self.env2_c);
                }
                vb.amp[m] = env_quantize(v.amp.next(&c), p.env_bits) * v.vel;
                v.t += 1;
                m += 1;
                if v.amp.stage == Stage::Idle {
                    break;
                }
            }
            vb.m = m;
            // ここから内側のレートで mk サンプル (増分は 1/os。os が 1 なら値は変わらない)
            let mk = m * os;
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
                params: oparams,
            };
            let (l, r) = (&mut vb.l[..mk], &mut vb.r[..mk]);
            oscs[vi].render(l, r, &io);
            // ponytail: ユニゾン 2 本以上は混ぜたあとに掛かる (ボイスごとに掛けるならオシレータの側に渡す)
            quantize(l, p.osc_bits);
            quantize(r, p.osc_bits);
            // osc2・サブ: 中央定位・ユニゾンなし (位相だけで決まる波形なので音程とデューティ比だけ渡す)
            fn side<'a>(inc: &'a [f32], duty: &'a [f32]) -> OscIn<'a> {
                OscIn {
                    unison: 1,
                    inc,
                    base: inc,
                    duty,
                    stepped: false,
                    fm: duty,
                    gain: &[[1.0; 2]],
                    params: &[],
                }
            }
            let [sl, sr] = &mut b.o;
            if o2 {
                b.side[0][..mk].fill(v.inc2 / osf);
                b.side[1][..mk].fill(v.duty);
                osc2[vi].render(
                    &mut sl[..mk],
                    &mut sr[..mk],
                    &side(&b.side[0][..mk], &b.side[1][..mk]),
                );
                quantize(&mut sl[..mk], p.osc_bits);
                for ((l, r), x) in l.iter_mut().zip(r.iter_mut()).zip(&sl[..mk]) {
                    let x = x * p.osc2_level;
                    *l += x;
                    *r += x;
                }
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
            if sub {
                b.side[2][..mk].fill(v.sub_inc / osf);
                subs[vi].render(
                    &mut sl[..mk],
                    &mut sr[..mk],
                    &side(&b.side[2][..mk], &b.half[..mk]),
                );
                quantize(&mut sl[..mk], p.osc_bits);
                for ((l, r), x) in l.iter_mut().zip(r.iter_mut()).zip(&sl[..mk]) {
                    let x = x * p.sub;
                    *l += x;
                    *r += x;
                }
            }
        }
        let fm = p.filter.mode;
        // os が 1 なら出力へ直接、OS なら間引く前の和 (b.o) へ
        let [wl, wr] = &mut b.o;
        let (dl, dr) = if os == 1 {
            (&mut *out_l, &mut *out_r)
        } else {
            (&mut wl[..len * os], &mut wr[..len * os])
        };
        for s in 0..len * os {
            let (mut ol, mut or) = (0.0, 0.0);
            // 出力のレートのサンプルの位置と、その頭か (音量の変調の傾きは出力のレートで 1 サンプルに 1 回進める)
            let (s1, head) = (s / os, s % os == 0);
            for (v, vb) in voices.iter_mut().zip(vbuf.iter()) {
                if s1 >= vb.m {
                    continue;
                }
                let (mut l, mut r) = (vb.l[s], vb.r[s]);
                if fm != FilterMode::Off {
                    l = v.fl.process(l, fm);
                    r = v.fr.process(r, fm);
                }
                if self.amp_pan {
                    if head {
                        v.mg[0] += v.mgs[0];
                        v.mg[1] += v.mgs[1];
                    }
                    l *= v.mg[0];
                    r *= v.mg[1];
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
                *l = down[0].push(wl[w.clone()].try_into().unwrap());
                *r = down[1].push(wr[w].try_into().unwrap());
            }
        }
    }

    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool, _: u32) {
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
            return; // レガート: エンベロープを再トリガーせずピッチだけ移る
        }
        v.age = self.clock;
        v.vel = vel;
        v.t = 0;
        v.nz = 1.0;
        v.amp_c = self.amp_c;
        if !(mono && was_held && self.p.glide > 0.0) {
            v.midi = midi;
        }
        if v.amp.stage == Stage::Idle {
            v.noise = seed;
            v.fl = Svf::default();
            v.fr = Svf::default();
            v.duty = duty;
            v.duty_next = duty;
            v.mg = [1.0; 2];
            v.mgs = [0.0; 2];
            // ユニゾンの初期位相はボイスのノイズの系列から
            let mut ph = [0.0; MAX_UNI];
            if n > 1 {
                ph[..n]
                    .iter_mut()
                    .for_each(|x| *x = rand(&mut v.noise) * 0.5 + 0.5);
            }
            self.oscs[vi].start(&ph[..n], v.noise);
            if let Some(o) = self.osc2.get_mut(vi) {
                o.start(&[0.0], 0);
            }
            if let Some(o) = self.subs.get_mut(vi) {
                o.start(&[0.0], 0);
            }
        }
        // ノートごとの乱数は専用の系列から (既存のノイズ系列を変えないため)
        let mut r = seed ^ 0x5bd1_e995;
        v.rnd = rand(&mut r);
        self.oscs[vi].trigger(seed);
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
    }

    fn control(&mut self, ctx: &Ctx) {
        let amp_pan = self.amp_pan;
        let p = &self.p;
        let sr = self.sr;
        self.amp_c = EnvC::new(p.attack, p.decay, p.sustain, p.release, sr, p.lin);
        if p.noise_decay > 0.0 {
            self.nz_c = (-4.0 / (p.noise_decay * sr)).exp();
        }
        let decay_mod = self.decay_mod;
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
        let lv = [
            self.lfos[0].at(p.lfo1.wave, 0.0, 0.0),
            self.lfos[1].at(p.lfo2.wave, 0.0, 0.0),
        ];
        if self.step_on {
            self.step = p.step.at(ctx.beat, ctx.spb, sr);
        }
        let step = self.step;
        let n = self.unison();
        for (i, r) in self.ratios.iter_mut().enumerate().take(n) {
            *r = (uni_off(p, i, n, p.detune) / 12.0).exp2();
        }
        let glide_c = if p.glide > 0.0 {
            1.0 - (-(CTRL as f32) / (p.glide * sr)).exp()
        } else {
            1.0
        };
        let osc2_ratio = (p.osc2_pitch / 12.0).exp2();
        for v in self
            .voices
            .iter_mut()
            .filter(|v| v.amp.stage != Stage::Idle)
        {
            v.midi += (v.target - v.midi) * glide_c;
            let arp = if p.arp.is_empty() {
                0
            } else {
                p.arp[(v.t as f32 / sr * p.arp_rate) as usize % p.arp.len()]
            };
            // モジュレーション: [pitch, pw, cutoff, amp, pan, fm, decay, detune, reso]
            let mut m = [0f32; 9];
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
                    v.inc[i] = (hz * self.ratios[i] / sr).min(0.45);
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
            if decay_mod {
                let d = p.decay * m[6].clamp(-6.0, 6.0).exp2();
                v.amp_c = EnvC::new(p.attack, d, p.sustain, p.release, sr, p.lin);
            }
            if f.mode != FilterMode::Off {
                let fc = f.cutoff * (f.env * v.fenv.level + f.lfo_depth * self.lfo + m[2]).exp2();
                // reso の変調が無ければ m[8] は 0 で、値は前と同じ (Svf::set が 0〜1 に制限する)
                let q = f.reso + m[8];
                // フィルタは声の内側のレートで回す
                let fsr = sr * self.k as f32;
                v.fl.set(fc, q, fsr);
                v.fr.set(fc, q, fsr);
            }
            if amp_pan {
                let a = (1.0 + m[3]).max(0.0);
                let pan = m[4].clamp(-1.0, 1.0);
                let tg = [a * (1.0 - pan).min(1.0), a * (1.0 + pan).min(1.0)];
                for c in 0..2 {
                    v.mgs[c] = (tg[c] - v.mg[c]) / CTRL as f32;
                }
            }
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_instrument(&SYNTH)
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
        let mut s = SYNTH.create(m, SR, 7).unwrap();
        let spb = SR * 60.0 / bpm;
        s.note_on(1, Some(57.0), 0.8, false, n as u32);
        let mut out = vec![];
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
        }
        out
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
            let n = x.len() as f64;
            let tau = std::f64::consts::TAU;
            let power = |f: u32| {
                let (mut c, mut s) = (0.0, 0.0);
                for (i, v) in x.iter().enumerate() {
                    let p = tau * i as f64 / (n - 1.0);
                    let w = 0.35875 - 0.48829 * p.cos() + 0.14128 * (2.0 * p).cos()
                        - 0.01168 * (3.0 * p).cos();
                    let ph = tau * f as f64 * i as f64 / SR as f64;
                    c += *v as f64 * w * ph.cos();
                    s += *v as f64 * w * ph.sin();
                }
                c * c + s * s
            };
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
}
