//! 組み込みのシンセとドラム (合成の内側。docs/plugins.md 4.1.30)。
//!
//! 譜面の型 (ibgm-core の `SynthParams`・`DrumParams`・プリセット・キット) からは切り離してあり、パラメータは
//! 第三者の音源と同じ平らな [`ParamDesc`] の並び ([`InstrumentKind`]) で受け取る。本体は譜面の型をこの並びに写して渡す
//! (プリセット・キットの解決、YAML の読み書きは本体の仕事)。依存は SDK と共有の部品 (ibgm-dsp・ibgm-osc) だけ。
//!
//! 計算の順番は PCM を決めるので、変えると既存の曲の音が変わる (`scripts/baseline.sh` で確かめる)。

mod drum;
mod env;
mod params;

use env::{Env, EnvC, Stage};
use ibgm_dsp::{FilterMode, Lfo, LfoWave, Svf, rand};
use ibgm_sdk::{
    CTRL, Ctx, Instrument, InstrumentKind, MAX_BLOCK, Osc, OscIn, OscKind, Param, ParamDesc,
    ParamMap, Registry,
};
use params::{choice, int, nums, pick, read_nums};
use std::f32::consts::TAU;
use std::sync::LazyLock;

pub use drum::{CHIME_DIRS, DRUM, DRUM_KINDS, DrumInst, NOISE_KINDS};

/// シンセ (`synth`) とドラム (`drum`) を登録簿に足す (組み込みの WASM 用)
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_instrument(&SYNTH)?;
    r.add_instrument(&DRUM)
}

/// オシレータの名前 (譜面の `osc:`・`osc2:`・`sub_wave:` の綴り。ibgm-osc の `KINDS` と同じ並び)
pub const WAVES: &[&str] = &[
    "sine", "saw", "square", "pulse", "triangle", "noise", "lfsr", "fm", "ks", "tri4",
];
/// 変調の入力 (譜面の `mods[].src`)。`none` は割り当ての無い欄
pub const MOD_SRCS: &[&str] = &[
    "none", "lfo1", "lfo2", "env2", "velocity", "keytrack", "random",
];
/// 変調の行き先 (譜面の `mods[].dst`)
pub const MOD_DSTS: &[&str] = &[
    "pitch", "pw", "cutoff", "amp", "pan", "fm", "decay", "detune",
];
/// 変調の割り当ての欄の数 (`mods.<i>.src`・`dst`・`depth`)
pub const MAX_MODS: usize = 16;
/// エンベロープのカーブ (譜面の `curve:`)
pub const CURVES: &[&str] = &["exp", "lin"];

const MAX_UNI: usize = 16;

/// 変調の入力
#[derive(Debug, Clone, Copy, PartialEq)]
enum Src {
    Lfo1,
    Lfo2,
    Env2,
    Velocity,
    Keytrack,
    Random,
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

/// 数値でないパラメータの数 (並びの頭。数値のパラメータの番号はこの後ろから)
const FIXED: usize = 11;

/// シンセのパラメータの並び: 数値でないもの (`FIXED` 個)、数値 (`NUMS`。オートメーションできる)、
/// 変調の欄 `mods.<i>.src`・`dst`・`depth` (`MAX_MODS` 組。使う欄は頭から詰め、残りの src は `none`)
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
            ][pick(m, &format!("mods.{i}.dst"), MOD_DSTS)?];
            let depth = m.num(&format!("mods.{i}.depth"))?;
            mods.push(Mod { src, dst, depth });
        }
        let mut p = Params {
            osc: pick(m, "osc", WAVES)?,
            pw_steps: count("pw_steps")?,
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
        Ok(p)
    }
}

/// オートメーション: パラメータの並びの番号 index の値を v にする (数値のものだけ。それ以外・使っていない変調の欄は何もしない)
fn set_index(p: &mut Params, index: usize, v: f32) {
    let Some(i) = index.checked_sub(FIXED) else {
        return;
    };
    if let Some(x) = num_mut(p, i) {
        *x = v;
    } else if let Some(k) = i.checked_sub(NUMS.len())
        && k % 3 == 2
        && let Some(m) = p.mods.get_mut(k / 3)
    {
        m.depth = v;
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
        let per_voice = |w: usize| (0..n).map(|_| kind(w).create(sr)).collect::<Vec<_>>();
        // osc2・サブは位相だけで決まる波形のときだけ鳴る (osc2・sub_wave は変更できない)
        let side = |w: usize| if phase_only(w) { per_voice(w) } else { vec![] };
        let mut s = Synth {
            kind: kind(p.osc),
            oscs: per_voice(p.osc),
            osc2: side(p.osc2),
            subs: side(p.sub_wave),
            oparams: vec![],
            buf: Box::new(Bufs {
                inc: [0.0; MAX_UNI * MAX_BLOCK],
                base: [0.0; MAX_BLOCK],
                duty: [0.0; MAX_BLOCK],
                fm: [0.0; MAX_BLOCK],
                half: [0.5; MAX_BLOCK],
                side: [[0.0; MAX_BLOCK]; 3],
                o: [[0.0; MAX_BLOCK]; 2],
            }),
            vbuf: (0..n)
                .map(|_| VoiceBuf {
                    m: 0,
                    l: [0.0; MAX_BLOCK],
                    r: [0.0; MAX_BLOCK],
                    amp: [0.0; MAX_BLOCK],
                })
                .collect(),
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
            nz_c: 1.0,
            p,
        };
        s.load_oparams();
        Ok(Box::new(s))
    }
}

struct Synth {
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
    /// ノイズの減衰の 1 サンプルあたりの係数 (noise_decay > 0 のとき)
    nz_c: f32,
}

/// ブロック描画の作業領域 (ボイスごとに使い回す)
struct Bufs {
    /// オシレータに渡す変調 (ユニゾンごとの位相の増分、基音の増分、デューティ比、FM の深さ)
    inc: [f32; MAX_UNI * MAX_BLOCK],
    base: [f32; MAX_BLOCK],
    duty: [f32; MAX_BLOCK],
    fm: [f32; MAX_BLOCK],
    /// サブのデューティ比 (0.5 で一定)
    half: [f32; MAX_BLOCK],
    /// osc2 の位相の増分とデューティ比、サブの位相の増分
    side: [[f32; MAX_BLOCK]; 3],
    /// osc2・サブの出力 (L・R)
    o: [[f32; MAX_BLOCK]; 2],
}

/// ボイスごとのブロック描画の結果
struct VoiceBuf {
    /// 鳴っているサンプル数 (この後ろは鳴り終わっている)
    m: usize,
    /// フィルタ前の音 (オシレータ・osc2・ノイズ・サブの和)
    l: [f32; MAX_BLOCK],
    r: [f32; MAX_BLOCK],
    /// 音量エンベロープ × ベロシティ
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
            ..
        } = self;
        let p = &*p;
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
                vb.amp[m] = v.amp.next(&c) * v.vel;
                v.t += 1;
                m += 1;
                if v.amp.stage == Stage::Idle {
                    break;
                }
            }
            vb.m = m;
            // 変調 (いまは制御ブロックの中で一定)
            if n == 1 {
                b.inc[..m].fill(v.inc[0]);
            } else {
                // 短いので 1 つずつ写す (copy_from_slice だとサンプルごとに memcpy の呼び出しになる)
                let src = &v.inc[..n];
                for (k, d) in b.inc[..n * m].iter_mut().enumerate() {
                    *d = src[k % n];
                }
            }
            b.base[..m].fill(v.base_inc);
            b.duty[..m].fill(if stepped { v.duty_next } else { v.duty });
            b.fm[..m].fill(v.fm_idx);
            let io = OscIn {
                unison: n,
                inc: &b.inc[..n * m],
                base: &b.base[..m],
                duty: &b.duty[..m],
                stepped,
                fm: &b.fm[..m],
                gain: &v.gain[..n],
                params: oparams,
            };
            let (l, r) = (&mut vb.l[..m], &mut vb.r[..m]);
            oscs[vi].render(l, r, &io);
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
                b.side[0][..m].fill(v.inc2);
                b.side[1][..m].fill(v.duty);
                osc2[vi].render(
                    &mut sl[..m],
                    &mut sr[..m],
                    &side(&b.side[0][..m], &b.side[1][..m]),
                );
                for ((l, r), x) in l.iter_mut().zip(r.iter_mut()).zip(&sl[..m]) {
                    let x = x * p.osc2_level;
                    *l += x;
                    *r += x;
                }
            }
            if p.noise > 0.0 {
                for (l, r) in l.iter_mut().zip(r.iter_mut()) {
                    let mut x = rand(&mut v.noise) * p.noise;
                    if p.noise_decay > 0.0 {
                        x *= if p.noise_floor > 0.0 {
                            p.noise_floor + (1.0 - p.noise_floor) * v.nz
                        } else {
                            v.nz
                        };
                        v.nz *= self.nz_c;
                    }
                    *l += x;
                    *r += x;
                }
            }
            if sub {
                b.side[2][..m].fill(v.sub_inc);
                subs[vi].render(
                    &mut sl[..m],
                    &mut sr[..m],
                    &side(&b.side[2][..m], &b.half[..m]),
                );
                for ((l, r), x) in l.iter_mut().zip(r.iter_mut()).zip(&sl[..m]) {
                    let x = x * p.sub;
                    *l += x;
                    *r += x;
                }
            }
        }
        let fm = p.filter.mode;
        for s in 0..len {
            let (mut ol, mut or) = (0.0, 0.0);
            for (v, vb) in voices.iter_mut().zip(vbuf.iter()) {
                if s >= vb.m {
                    continue;
                }
                let (mut l, mut r) = (vb.l[s], vb.r[s]);
                if fm != FilterMode::Off {
                    l = v.fl.process(l, fm);
                    r = v.fr.process(r, fm);
                }
                if self.amp_pan {
                    v.mg[0] += v.mgs[0];
                    v.mg[1] += v.mgs[1];
                    l *= v.mg[0];
                    r *= v.mg[1];
                }
                ol += l * vb.amp[s];
                or += r * vb.amp[s];
            }
            out_l[s] = ol;
            out_r[s] = or;
        }
    }

    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool, _: u32, _: u32) {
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
        let uni_mix = self.p.uni_mix;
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
            let pan = if n > 1 {
                spread * (2.0 * i as f32 / (n - 1) as f32 - 1.0)
            } else {
                0.0
            };
            // 奇数ユニゾンの中央以外は uni_mix 倍
            let m = if n > 1 && 2 * i + 1 != n {
                uni_mix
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
            // モジュレーション: [pitch, pw, cutoff, amp, pan, fm, decay, detune]
            let mut m = [0f32; 8];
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
                v.fl.set(fc, f.reso, sr);
                v.fr.set(fc, f.reso, sr);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 譜面のオシレータの名前の並びが ibgm-osc の組み込みと同じ
    #[test]
    fn waves_match_osc_kinds() {
        let names: Vec<&str> = ibgm_osc::KINDS.iter().map(|k| k.name()).collect();
        assert_eq!(names, WAVES);
    }
}
