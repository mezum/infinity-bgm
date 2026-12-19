//! 4 オペレータ FM 音源 (`inst: {type: fm4}`)。最初の音源プラグイン (docs/plugins.md の段 3 区切り C)。
//! 第三者が書くのと同じ形で、`ibgm-sdk` (と共有の DSP の部品 `ibgm-dsp`) だけに依存する。
//!
//! - オペレータ 4 つ。繋ぎ方 (`algo`) は 8 種 (OPM・OPN と同じ並び。下の `ALGOS`)。op1 は自己フィードバック付き
//! - オペレータごとに周波数の比率・レベル・ADSR。レベルとベロシティを掛けたものが、モジュレータなら変調の深さ、キャリアなら音量
//! - エイリアシング: ナイキストの 0.45 倍を超えるオペレータは鳴らさず、変調の深さは側帯波がそこを超えない量までに抑える
//!   (Carson の帯域の目安)。フィードバックは高い音ほど弱める
//! - キースケール (`key_scale`): C4 より高い音ほど変調を浅くする (ベル・エレピの高音が硬くなりすぎない)。
//!   ビブラート (`vib_depth`・`vib_rate`): 全オペレータの音高を揺らす。どちらも既定 0 (足す前と同じ出力)
//! - オペレータの波形 (`op*_wave`: sine・triangle・saw・square)。sine 以外が 1 つでもあれば声を 4 倍のレートで回し
//!   (出口で `Down4`。出力は `DOWN4_DELAY` 遅れる)、saw・square の段差は瞬時の位相の進み (変調込み) で PolyBLEP を掛ける
//! - オペレータごとのデチューン (`op*_detune`、セント) とパン (`op*_pan`、キャリアだけ効く)。出力はステレオ
//! - 後段のフィルタ (`filter_*`。声ごと・左右別の `Svf`、専用の ADSR とキー追従。係数は制御ブロックごと)
//! - パラメータは平らな並び (`op1_ratio` など)。数値のものはオートメーションでき、次の制御ブロックから効く。
//!   足したものは末尾にあり、既定値では足す前と 1 ビットも同じ出力

use ibgm_dsp::os::{DOWN4_DELAY, Down4};
use ibgm_dsp::{FilterMode, Svf};
use ibgm_sdk::{
    CTRL, Ctx, Instrument, InstrumentKind, MAX_BLOCK, Param, ParamDesc, ParamMap, Registry,
};

/// 本体の登録簿に足す (本体が起動時に 1 回呼ぶ)
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_instrument(&Fm4)
}

ibgm_sdk::export_plugin!(register);

struct Fm4;

macro_rules! wave {
    ($n:literal) => {
        ParamDesc {
            name: $n,
            default: Param::Choice("sine", WAVES),
        }
    };
}

macro_rules! num {
    ($n:literal, $v:expr) => {
        ParamDesc {
            name: $n,
            default: Param::Num($v),
        }
    };
}

/// 並びは `Voice` の計算で使う番号と同じ: 0 algo、1 feedback、2 voices、3 + 6 × (op − 1) + k (k は `OP_PARAMS`)、
/// 27 から全体の値 (足したものは末尾に。番号はオートメーションの添字)
const PARAMS: &[ParamDesc] = &[
    // 繋ぎ方 (1〜8)
    ParamDesc {
        name: "algo",
        default: Param::Int(5),
    },
    // op1 の自己フィードバック (0〜1)
    num!("feedback", 0.0),
    // 同時発音数 (1〜32)
    ParamDesc {
        name: "voices",
        default: Param::Int(8),
    },
    // 比率 (倍)・レベル (0〜1)・アタック (秒)・ディケイ (秒、-35 dB まで)・サステイン (0〜1)・リリース (秒)
    num!("op1_ratio", 1.0),
    num!("op1_level", 0.5),
    num!("op1_attack", 0.002),
    num!("op1_decay", 0.6),
    num!("op1_sustain", 0.3),
    num!("op1_release", 0.3),
    num!("op2_ratio", 1.0),
    num!("op2_level", 1.0),
    num!("op2_attack", 0.002),
    num!("op2_decay", 1.5),
    num!("op2_sustain", 0.5),
    num!("op2_release", 0.4),
    num!("op3_ratio", 1.0),
    num!("op3_level", 0.5),
    num!("op3_attack", 0.002),
    num!("op3_decay", 0.6),
    num!("op3_sustain", 0.3),
    num!("op3_release", 0.3),
    num!("op4_ratio", 1.0),
    num!("op4_level", 1.0),
    num!("op4_attack", 0.002),
    num!("op4_decay", 1.5),
    num!("op4_sustain", 0.5),
    num!("op4_release", 0.4),
    // キースケール (0〜1): C4 より上で変調の深さに (周波数 / C4)^(−key_scale) を掛ける
    num!("key_scale", 0.0),
    // ビブラート: 深さ (半音)・速さ (Hz)
    num!("vib_depth", 0.0),
    num!("vib_rate", 5.5),
    // ここから足したもの (2026-12、issue #26-4)。既定値なら足す前と同じ出力
    // オペレータの波形 (sine 以外が 1 つでもあれば声を 4 倍のレートで回す)
    wave!("op1_wave"),
    wave!("op2_wave"),
    wave!("op3_wave"),
    wave!("op4_wave"),
    // デチューン (セント。比率に 2^(セント / 1200) を掛ける)
    num!("op1_detune", 0.0),
    num!("op2_detune", 0.0),
    num!("op3_detune", 0.0),
    num!("op4_detune", 0.0),
    // パン (-1 左〜1 右。キャリアの出力にだけ効く。モジュレータの値は無視)
    num!("op1_pan", 0.0),
    num!("op2_pan", 0.0),
    num!("op3_pan", 0.0),
    num!("op4_pan", 0.0),
    // 後段のフィルタ (声ごと・左右別): 種類・カットオフ (Hz)・レゾナンス (0〜1)・エンベロープの量 (オクターブ)・
    // エンベロープの ADSR (秒 / 秒 / 0〜1 / 秒)・キー追従 (0〜1。1 で音高に比例)
    ParamDesc {
        name: "filter_mode",
        default: Param::Choice("off", FilterMode::SVF_NAMES),
    },
    num!("filter_cutoff", 20000.0),
    num!("filter_reso", 0.0),
    num!("filter_env", 0.0),
    num!("filter_attack", 0.002),
    num!("filter_decay", 0.3),
    num!("filter_sustain", 0.0),
    num!("filter_release", 0.3),
    num!("filter_key", 0.0),
];

/// オペレータの波形の名前 (`Wave` の順)
const WAVES: &[&str] = &["sine", "triangle", "saw", "square"];

#[derive(Clone, Copy, Default, PartialEq)]
enum Wave {
    #[default]
    Sine,
    Triangle,
    Saw,
    Square,
}

/// 全体の値の番号 (PARAMS の位置)
const KEY_SCALE: usize = 27;
const VIB_DEPTH: usize = 28;
const VIB_RATE: usize = 29;
const WAVE0: usize = 30;
const DETUNE0: usize = 34;
const PAN0: usize = 38;
const F_CUTOFF: usize = 43;
const F_RESO: usize = 44;
const F_ENV: usize = 45;
const F_ATTACK: usize = 46;
const F_KEY: usize = 50;
/// パラメータの数 (`Fm::p` の長さ)
const N: usize = 51;
/// キースケール・フィルタのキー追従の基準 (C4)
const KEY_BASE: f32 = 261.63;
/// 波形が sine でないときの内側のレートの倍率
const OS: usize = 4;

/// 先頭の 3 つ (algo・feedback・voices) の後ろがオペレータ
const OP0: usize = 3;

/// 繋ぎ方: (各オペレータを変調するオペレータのビット, キャリアのビット)。変調は番号の小さい方から大きい方へだけ
const ALGOS: [([u8; 4], u8); 8] = [
    // 1: 1→2→3→4
    ([0, 0b0001, 0b0010, 0b0100], 0b1000),
    // 2: (1+2)→3→4
    ([0, 0, 0b0011, 0b0100], 0b1000),
    // 3: (1 + (2→3))→4
    ([0, 0, 0b0010, 0b0101], 0b1000),
    // 4: ((1→2) + 3)→4
    ([0, 0b0001, 0, 0b0110], 0b1000),
    // 5: (1→2) + (3→4)
    ([0, 0b0001, 0, 0b0100], 0b1010),
    // 6: 1→(2, 3, 4)
    ([0, 0b0001, 0b0001, 0b0001], 0b1110),
    // 7: (1→2) + 3 + 4
    ([0, 0b0001, 0, 0], 0b1110),
    // 8: 1 + 2 + 3 + 4
    ([0, 0, 0, 0], 0b1111),
];

/// レベル 1 の変調の深さ (周期。2π ラジアン)
const MOD_DEPTH: f32 = 1.0;
/// オペレータの周波数と側帯波の上限 (サンプルレートに対する割合。ナイキスト 0.5 の少し下)
const MAX_FREQ: f32 = 0.45;

impl InstrumentKind for Fm4 {
    fn name(&self) -> &str {
        "fm4"
    }

    fn params(&self) -> &[ParamDesc] {
        PARAMS
    }

    fn create(&self, p: &ParamMap, sr: f32, _seed: u32) -> Result<Box<dyn Instrument>, String> {
        let algo = p.int("algo")?;
        if !(1..=8).contains(&algo) {
            return Err(format!("algo は 1〜8 ({algo})"));
        }
        let voices = p.int("voices")?.clamp(1, 32) as usize;
        let mut v = [0.0; N];
        for (i, d) in PARAMS.iter().enumerate() {
            if matches!(d.default, Param::Num(_)) {
                v[i] = p.num(d.name)?;
            }
        }
        let wave: [Wave; 4] = std::array::from_fn(|o| {
            let n = p.text(PARAMS[WAVE0 + o].name).unwrap_or("sine");
            [Wave::Sine, Wave::Triangle, Wave::Saw, Wave::Square]
                [WAVES.iter().position(|w| *w == n).unwrap_or(0)]
        });
        let fmode = p.text("filter_mode")?;
        let fmode = FilterMode::from_name(fmode)
            .filter(|_| FilterMode::SVF_NAMES.contains(&fmode))
            .ok_or_else(|| {
                format!(
                    "filter_mode は {:?} のどれか ({fmode})",
                    FilterMode::SVF_NAMES
                )
            })?;
        let os = if wave.iter().any(|w| *w != Wave::Sine) {
            OS
        } else {
            1
        };
        let mut fm = Fm {
            algo: algo as usize - 1,
            p: v,
            wave,
            os,
            fmode,
            sr,
            env: [[0.0; 4]; 4],
            fenv: [0.0; 4],
            pan: [[1.0; 2]; 4],
            voices: vec![Voice::default(); voices],
            age: 0,
            vib: 1.0,
            buf: if os > 1 {
                vec![0.0; 2 * OS * MAX_BLOCK]
            } else {
                Vec::new()
            },
            down: Default::default(),
        };
        fm.update();
        Ok(Box::new(fm))
    }
}

/// オペレータ・フィルタの ADSR の段
#[derive(Clone, Copy, Default, PartialEq)]
enum Stage {
    #[default]
    Idle,
    Attack,
    Decay,
    Release,
}

#[derive(Clone, Default)]
struct Voice {
    id: u32,
    /// 発音の順 (いちばん古いものを奪う)
    age: u64,
    freq: f32,
    vel: f32,
    phase: [f32; 4],
    /// 直前のサンプルの位相 (変調込み。saw・square の PolyBLEP の進みの幅)
    last: [f32; 4],
    env: [f32; 4],
    stage: [Stage; 4],
    /// op1 の直前 2 サンプルの出力 (フィードバック)
    fb: [f32; 2],
    /// 制御ブロックごとに決める: 位相の増分・振幅 (レベル × ベロシティ、鳴らさないなら 0)・変調の深さ
    inc: [f32; 4],
    amp: [f32; 4],
    depth: [f32; 4],
    fb_amt: f32,
    /// 後段のフィルタ (左右) と、その包絡の値・段 (制御ブロックごとに進める)
    svf: [Svf; 2],
    fe: f32,
    fstage: Stage,
}

struct Fm {
    algo: usize,
    /// PARAMS の数値の値 (PARAMS と同じ番号。数値でないものの位置は使わない)
    p: [f32; N],
    wave: [Wave; 4],
    /// 内側のレートの倍率 (1 か `OS`)
    os: usize,
    fmode: FilterMode,
    sr: f32,
    /// オペレータごとの [アタックの増分, ディケイの係数, サステイン, リリースの係数] (内側のレートの 1 サンプルあたり)
    env: [[f32; 4]; 4],
    /// フィルタの包絡の [アタックの増分, ディケイの係数, サステイン, リリースの係数] (制御ブロック 1 つあたり)
    fenv: [f32; 4],
    /// オペレータごとの左右の音量 (パン。中央で 1・1)
    pan: [[f32; 2]; 4],
    voices: Vec<Voice>,
    age: u64,
    /// いまの制御ブロックのビブラートの周波数の倍率 (曲頭からの位置で決まる。全声で共通)
    vib: f32,
    /// 4 倍のレートの左右の作業場所 (`os` が 1 なら空)
    buf: Vec<f32>,
    down: [Down4; 2],
}

impl Fm {
    fn g(&self, i: usize) -> f32 {
        self.p[i]
    }

    fn op(&self, o: usize, k: usize) -> f32 {
        self.p[OP0 + 6 * o + k]
    }

    /// 内側のレート
    fn sr_in(&self) -> f32 {
        self.sr * self.os as f32
    }

    /// パラメータから包絡の係数を決め、鳴っている声の周波数・深さを決め直す
    fn update(&mut self) {
        let sr = self.sr_in();
        for o in 0..4 {
            let (a, d, s, r) = (self.op(o, 2), self.op(o, 3), self.op(o, 4), self.op(o, 5));
            self.env[o] = [
                1.0 / (a.max(0.0005) * sr),
                1.0 - (-4.0 / (d.max(0.001) * sr)).exp(),
                s.clamp(0.0, 1.0),
                1.0 - (-4.0 / (r.max(0.001) * sr)).exp(),
            ];
            let pan = self.g(PAN0 + o).clamp(-1.0, 1.0);
            self.pan[o] = [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)];
        }
        let n = CTRL as f32 / self.sr;
        let [a, d, s, r] = std::array::from_fn(|k| self.g(F_ATTACK + k));
        self.fenv = [
            n / a.max(0.0005),
            1.0 - (-4.0 * n / d.max(0.001)).exp(),
            s.clamp(0.0, 1.0),
            1.0 - (-4.0 * n / r.max(0.001)).exp(),
        ];
        for i in 0..self.voices.len() {
            if self.voices[i].stage.iter().any(|s| *s != Stage::Idle) {
                self.voice_params(i);
            }
        }
    }

    /// 1 声の増分・振幅・変調の深さ (エイリアシングを避ける量に抑える)
    fn voice_params(&mut self, i: usize) {
        let (mods, _) = ALGOS[self.algo];
        // 上限は出口のレートで決める (4 倍のレートでも、出口のナイキストを超える側帯波は Down4 が削るだけで役に立たない)
        let lim = MAX_FREQ * self.sr;
        let v = &self.voices[i];
        let f: [f32; 4] = std::array::from_fn(|o| {
            v.freq
                * self.vib
                * self.op(o, 0).clamp(0.0, 64.0)
                * (self.g(DETUNE0 + o) / 1200.0).exp2()
        });
        let level = |o: usize| self.op(o, 1).clamp(0.0, 1.0) * v.vel;
        let ks = self.g(KEY_SCALE).clamp(0.0, 1.0);
        let key = if ks > 0.0 && v.freq > KEY_BASE {
            (v.freq / KEY_BASE).powf(-ks)
        } else {
            1.0
        };
        let amp: [f32; 4] = std::array::from_fn(|o| if f[o] > lim { 0.0 } else { level(o) });
        let depth: [f32; 4] = std::array::from_fn(|o| {
            // 変調する側の最高の周波数と深さの合計 (ラジアン) から、側帯波が上限を超えない深さの倍率
            let (mut fm, mut idx) = (0f32, 0f32);
            for m in 0..4 {
                if mods[o] & (1 << m) != 0 {
                    fm = fm.max(f[m]);
                    idx += amp[m] * MOD_DEPTH * std::f32::consts::TAU;
                }
            }
            if idx == 0.0 {
                return MOD_DEPTH;
            }
            let allowed = ((lim - f[o]) / fm.max(1.0) - 1.0).max(0.0);
            MOD_DEPTH * (allowed / idx).min(key)
        });
        let fb = self.p[1].clamp(0.0, 1.0) * ((lim - f[0]) / lim).clamp(0.0, 1.0).powi(2);
        let sr = self.sr_in();
        let v = &mut self.voices[i];
        v.inc = f.map(|x| x / sr);
        v.amp = amp;
        v.depth = depth;
        v.fb_amt = fb * 0.5;
    }

    /// 1 声のフィルタの係数 (いまの包絡の値から)
    fn filter_coefs(&mut self, i: usize) {
        let v = &self.voices[i];
        let key = (v.freq / KEY_BASE).powf(self.g(F_KEY).clamp(0.0, 1.0));
        let cutoff = self.g(F_CUTOFF) * key * (self.g(F_ENV) * v.fe).exp2();
        let (reso, sr) = (self.g(F_RESO), self.sr_in());
        for f in &mut self.voices[i].svf {
            f.set(cutoff, reso, sr);
        }
    }
}

/// PolyBLEP の補正 (位相 t の段差の前後 dt の範囲)
#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// オペレータの波形 (位相 ph、直前の位相 last。どちらも変調込みで周期 1)。sine は足す前と同じ式
#[inline]
fn wave(w: Wave, ph: f32, last: f32) -> f32 {
    if w == Wave::Sine {
        return (std::f32::consts::TAU * ph).sin();
    }
    let t = ph.rem_euclid(1.0);
    // 瞬時の進み (変調で逆向きにも進む。段差の補正は位置の関数なので向きに依らない)
    let d = ph - last;
    let dt = (d - d.round()).abs().clamp(1e-5, 0.5);
    match w {
        // 三角波は倍音が 1/k² で落ちるので、4 倍のレートなら補正なしで足りる (PolyBLAMP を足しても折り返しの最大は 0.2 dB しか下がらなかった)
        Wave::Triangle => 4.0 * ((t + 0.75).rem_euclid(1.0) - 0.5).abs() - 1.0,
        Wave::Saw => 2.0 * t - 1.0 - blep(t, dt),
        _ => {
            let sq = if t < 0.5 { 1.0 } else { -1.0 };
            sq + blep(t, dt) - blep((t + 0.5).rem_euclid(1.0), dt)
        }
    }
}

impl Instrument for Fm {
    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, _: bool, _: u32) {
        // 空いている声、無ければいちばん古い声
        let i = self
            .voices
            .iter()
            .position(|v| v.stage.iter().all(|s| *s == Stage::Idle))
            .unwrap_or_else(|| {
                (0..self.voices.len())
                    .min_by_key(|&i| self.voices[i].age)
                    .unwrap_or(0)
            });
        self.age += 1;
        let m = midi.unwrap_or(60.0);
        let v = &mut self.voices[i];
        if v.stage.iter().all(|s| *s == Stage::Idle) {
            // 空いた声はフィルタも 0 から (奪った声は今の状態から続ける。クリックを避ける)
            v.svf = Default::default();
            v.fe = 0.0;
        }
        v.id = id;
        v.age = self.age;
        v.freq = 440.0 * ((m - 69.0) / 12.0).exp2();
        v.vel = vel.clamp(0.0, 1.0);
        // 奪った声は今の包絡の値から立ち上げる (クリックを避ける)。位相は 0 から
        v.phase = [0.0; 4];
        v.last = [0.0; 4];
        v.fb = [0.0; 2];
        v.stage = [Stage::Attack; 4];
        v.fstage = Stage::Attack;
        self.voice_params(i);
        if self.fmode != FilterMode::Off {
            self.filter_coefs(i);
        }
    }

    fn note_off(&mut self, id: u32) {
        for v in self.voices.iter_mut().filter(|v| v.id == id) {
            for s in v.stage.iter_mut().filter(|s| **s != Stage::Idle) {
                *s = Stage::Release;
            }
            v.fstage = Stage::Release;
        }
    }

    fn latency(&self) -> u32 {
        if self.os > 1 { DOWN4_DELAY as u32 } else { 0 }
    }

    fn set(&mut self, index: usize, v: f32) {
        // 数値のパラメータだけが来る (algo・voices・波形・フィルタの種類は数値でないので来ない)
        if PARAMS
            .get(index)
            .is_some_and(|d| matches!(d.default, Param::Num(_)))
        {
            self.p[index] = v;
        }
    }

    fn control(&mut self, c: &Ctx) {
        let d = self.g(VIB_DEPTH);
        self.vib = if d != 0.0 {
            let t = c.frame as f64 / c.sr as f64;
            let lfo = (std::f64::consts::TAU * self.g(VIB_RATE) as f64 * t).sin() as f32;
            (d * lfo / 12.0).exp2()
        } else {
            1.0
        };
        self.update();
        if self.fmode == FilterMode::Off {
            return;
        }
        // フィルタ: いまの包絡の値で係数を決め、包絡を制御ブロック 1 つ分進める
        let [att, dec, sus, rel] = self.fenv;
        for i in 0..self.voices.len() {
            if self.voices[i].stage.iter().all(|s| *s == Stage::Idle) {
                continue;
            }
            self.filter_coefs(i);
            let v = &mut self.voices[i];
            match v.fstage {
                Stage::Attack => {
                    v.fe += att;
                    if v.fe >= 1.0 {
                        v.fe = 1.0;
                        v.fstage = Stage::Decay;
                    }
                }
                Stage::Decay => v.fe += (sus - v.fe) * dec,
                Stage::Release => v.fe -= v.fe * rel,
                Stage::Idle => {}
            }
        }
    }

    fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        let (mods, car) = ALGOS[self.algo];
        let gain = 0.5 / (car.count_ones() as f32).sqrt();
        let (env, pan, wv, fmode) = (self.env, self.pan, self.wave, self.fmode);
        // 4 倍のレートなら作業場所に描いて、出口で落とす
        let (bl, br) = if self.os > 1 {
            let (a, b) = self.buf.split_at_mut(OS * MAX_BLOCK);
            (&mut a[..OS * n], &mut b[..OS * n])
        } else {
            (&mut *l, &mut *r)
        };
        bl.fill(0.0);
        br.fill(0.0);
        for v in &mut self.voices {
            if v.stage.iter().all(|s| *s == Stage::Idle) {
                continue;
            }
            for (yl, yr) in bl.iter_mut().zip(br.iter_mut()) {
                let mut out = [0f32; 4];
                let (mut sl, mut sr) = (0.0, 0.0);
                for o in 0..4 {
                    // 包絡
                    let [att, dec, sus, rel] = env[o];
                    let e = &mut v.env[o];
                    match v.stage[o] {
                        Stage::Attack => {
                            *e += att;
                            if *e >= 1.0 {
                                *e = 1.0;
                                v.stage[o] = Stage::Decay;
                            }
                        }
                        Stage::Decay => *e += (sus - *e) * dec,
                        Stage::Release => {
                            *e -= *e * rel;
                            if *e < 1e-5 {
                                *e = 0.0;
                                v.stage[o] = Stage::Idle;
                            }
                        }
                        Stage::Idle => {}
                    }
                    let mut m = 0.0;
                    for (k, x) in out.iter().enumerate().take(o) {
                        if mods[o] & (1 << k) != 0 {
                            m += x;
                        }
                    }
                    m *= v.depth[o];
                    if o == 0 {
                        m += v.fb_amt * (v.fb[0] + v.fb[1]);
                    }
                    let ph = v.phase[o] + m;
                    out[o] = wave(wv[o], ph, v.last[o]) * *e * v.amp[o];
                    v.last[o] = ph;
                    v.phase[o] = (v.phase[o] + v.inc[o]).fract();
                    if car & (1 << o) != 0 {
                        sl += out[o] * pan[o][0];
                        sr += out[o] * pan[o][1];
                    }
                }
                v.fb = [out[0], v.fb[0]];
                if fmode != FilterMode::Off {
                    sl = v.svf[0].process(sl, fmode);
                    sr = v.svf[1].process(sr, fmode);
                }
                *yl += sl * gain;
                *yr += sr * gain;
            }
            // キャリアが全部止まったら、モジュレータも止める (声を空ける)
            if (0..4).all(|o| car & (1 << o) == 0 || v.stage[o] == Stage::Idle) {
                v.stage = [Stage::Idle; 4];
                v.env = [0.0; 4];
                v.fstage = Stage::Idle;
            }
        }
        if self.os > 1 {
            let (a, b) = self.buf.split_at(OS * MAX_BLOCK);
            for (i, (yl, yr)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
                let k = OS * i;
                *yl = self.down[0].push([a[k], a[k + 1], a[k + 2], a[k + 3]]);
                *yr = self.down[1].push([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48000.0;

    fn ctx(f: usize) -> Ctx {
        Ctx {
            sr: SR,
            spb: SR / 2.0,
            beat: f as f64 / (SR as f64 / 2.0),
            frame: f as u64,
        }
    }

    fn make(set: &[(&str, ibgm_sdk::Value)]) -> Box<dyn Instrument> {
        let mut p = ParamMap::defaults(PARAMS);
        for (n, v) in set {
            p.0.iter_mut().find(|x| x.0 == *n).unwrap().1 = v.clone();
        }
        Fm4.create(&p, SR, 1).unwrap()
    }

    /// `block` ごとに描く (制御ブロック 32 の境目とイベントの位置で区切る)。ノートは 0 で on、`off` で off。左右が同じこと
    fn run(inst: &mut dyn Instrument, n: usize, block: usize, midi: f32, off: usize) -> Vec<f32> {
        let (l, r) = run2(inst, n, block, midi, off);
        assert_eq!(l, r);
        l
    }

    /// `run` の左右
    fn run2(
        inst: &mut dyn Instrument,
        n: usize,
        block: usize,
        midi: f32,
        off: usize,
    ) -> (Vec<f32>, Vec<f32>) {
        let (mut ol, mut or) = (vec![0.0; n], vec![0.0; n]);
        let mut f = 0;
        while f < n {
            if f % 32 == 0 {
                inst.control(&ctx(f));
            }
            if f == 0 {
                inst.note_on(1, Some(midi), 0.9, false, off as u32);
            }
            if f == off {
                inst.note_off(1);
            }
            let mut end = (f + block).min(n).min(f / 32 * 32 + 32);
            if f < off && end > off {
                end = off;
            }
            let (mut l, mut r) = (vec![0.0; end - f], vec![0.0; end - f]);
            inst.render(&mut l, &mut r);
            ol[f..end].copy_from_slice(&l);
            or[f..end].copy_from_slice(&r);
            f = end;
        }
        (ol, or)
    }

    fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |m, v| m.max(v.abs()))
    }

    #[test]
    fn fm4_sounds_releases_and_stops() {
        let mut inst = make(&[]);
        let x = run(&mut *inst, 96000, 256, 60.0, 12000);
        assert!(peak(&x[..12000]) > 0.05, "鳴る");
        // リリース 0.4 秒 (-35 dB まで) の後、包絡が 1e-5 を下回ると無音 (声が空く)
        assert_eq!(peak(&x[72000..]), 0.0);
        // ノートオフの後は減衰する
        assert!(peak(&x[20000..24000]) < peak(&x[12000..16000]));
        // ノートが無ければ無音
        let mut inst = make(&[]);
        let (mut l, mut r) = ([1.0; 32], [1.0; 32]);
        inst.control(&ctx(0));
        inst.render(&mut l, &mut r);
        assert!(l.iter().chain(&r).all(|v| *v == 0.0));
    }

    #[test]
    fn fm4_block_size_does_not_change_output() {
        for algo in 1..=8 {
            let set = [
                ("algo", ibgm_sdk::Value::Int(algo)),
                ("feedback", ibgm_sdk::Value::Num(0.7)),
            ];
            let a = run(&mut *make(&set), 9000, 256, 64.0, 5000);
            for block in [1, 7, 32] {
                assert_eq!(
                    a,
                    run(&mut *make(&set), 9000, block, 64.0, 5000),
                    "algo {algo} block {block}"
                );
            }
        }
    }

    #[test]
    fn fm4_high_notes_stay_finite() {
        for algo in 1..=8 {
            for midi in [96.0, 120.0, 127.0] {
                let mut set = vec![
                    ("algo", ibgm_sdk::Value::Int(algo)),
                    ("feedback", ibgm_sdk::Value::Num(1.0)),
                ];
                for o in 1..=4 {
                    let n: &'static str =
                        ["op1_ratio", "op2_ratio", "op3_ratio", "op4_ratio"][o - 1];
                    set.push((n, ibgm_sdk::Value::Num(16.0)));
                }
                let x = run(&mut *make(&set), 4800, 256, midi, 2400);
                assert!(
                    x.iter().all(|v| v.is_finite() && v.abs() < 2.0),
                    "algo {algo} midi {midi}"
                );
                // 波形とレゾナンスの強いフィルタを足しても
                set.extend([
                    ("op1_wave", ibgm_sdk::Value::Text("saw".into())),
                    ("op4_wave", ibgm_sdk::Value::Text("square".into())),
                    ("filter_mode", ibgm_sdk::Value::Text("lp".into())),
                    ("filter_reso", ibgm_sdk::Value::Num(1.0)),
                    ("filter_env", ibgm_sdk::Value::Num(8.0)),
                ]);
                let x = run(&mut *make(&set), 4800, 256, midi, 2400);
                assert!(
                    x.iter().all(|v| v.is_finite() && v.abs() < 4.0),
                    "波形 algo {algo} midi {midi}"
                );
            }
        }
    }

    #[test]
    fn fm4_automation_reaches() {
        // op2 (キャリア) のレベルを 0 にすると、次の制御ブロックから (algo 5 の op4 だけが) 小さくなる
        let mut a = make(&[]);
        let mut b = make(&[]);
        let idx = PARAMS.iter().position(|d| d.name == "op2_level").unwrap();
        let xa = run(&mut *a, 960, 32, 60.0, 900);
        b.set(idx, 0.0);
        let xb = run(&mut *b, 960, 32, 60.0, 900);
        assert!(peak(&xb[480..]) < peak(&xa[480..]) * 0.9);
        // 番号は params() の位置。数値でない algo・voices の番号は無視する
        b.set(0, 3.0);
        b.set(2, 3.0);
    }

    /// キースケールは C4 より上の音だけ変える (下は同じ出力)。ビブラートは音を変え、ブロックの長さに依らない
    #[test]
    fn fm4_key_scale_and_vibrato() {
        use ibgm_sdk::Value::Num;
        let ks = [("key_scale", Num(1.0))];
        assert_eq!(
            run(&mut *make(&ks), 4800, 256, 48.0, 4000),
            run(&mut *make(&[]), 4800, 256, 48.0, 4000)
        );
        assert_ne!(
            run(&mut *make(&ks), 4800, 256, 84.0, 4000),
            run(&mut *make(&[]), 4800, 256, 84.0, 4000)
        );
        let vib = [("vib_depth", Num(0.5)), ("vib_rate", Num(6.0))];
        let a = run(&mut *make(&vib), 9000, 256, 64.0, 5000);
        assert_ne!(a, run(&mut *make(&[]), 9000, 256, 64.0, 5000));
        for block in [1, 7, 32] {
            assert_eq!(a, run(&mut *make(&vib), 9000, block, 64.0, 5000));
        }
    }

    #[test]
    fn fm4_param_names_are_flat_and_unique() {
        const OP_PARAMS: [&str; 6] = ["ratio", "level", "attack", "decay", "sustain", "release"];
        for (i, d) in PARAMS.iter().enumerate().take(KEY_SCALE).skip(OP0) {
            let o = (i - OP0) / 6 + 1;
            assert_eq!(d.name, format!("op{o}_{}", OP_PARAMS[(i - OP0) % 6]));
        }
    }
    /// 既定値 (足した項目を書かない) の出力は、足す前の fm4 と 1 ビットも同じ (値は足す前の実装を Mac で描いた FNV-1a)。
    /// 標準の sin の最後のビットは OS ごとに違いうるので Mac だけ (どの OS でも同じになる WASM の描画は scripts/baseline.sh で確かめる)
    #[test]
    #[cfg(target_os = "macos")]
    fn fm4_defaults_match_before_extension() {
        use ibgm_sdk::Value::{Int, Num};
        let hash = |x: &[f32]| {
            x.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, v| {
                (h ^ v.to_bits() as u64).wrapping_mul(0x100_0000_01b3)
            })
        };
        let mut got = Vec::new();
        for algo in 1..=8 {
            let set = [
                ("algo", Int(algo)),
                ("feedback", Num(0.6)),
                ("key_scale", Num(0.4)),
                ("vib_depth", Num(0.2)),
                ("op1_ratio", Num(3.5)),
                ("op3_ratio", Num(7.0)),
            ];
            for midi in [36.0, 69.0, 100.0] {
                got.push(hash(&run(&mut *make(&set), 6000, 77, midi, 3000)));
            }
        }
        got.push(hash(&run(&mut *make(&[]), 6000, 256, 60.0, 3000)));
        const EXPECT: [u64; 25] = [
            0x3e07951fe8f4b542,
            0x90b1ecbe9b2f7349,
            0xf0cc3749c5364e28,
            0x70d0c5b055c5bdb4,
            0xc1944d0d69e0c89e,
            0x60a3c034f24ce7d7,
            0xe571fa6dbc79ce9f,
            0x13b19e4575435cd2,
            0xff4c9ba1921fc74f,
            0xf0f3acef309af61c,
            0xca3e332e15b9f37d,
            0x86adc8ad66b60583,
            0x24a9940cbb8ab894,
            0x8e6f0e5a7f38d36f,
            0xa06f7db4eb99035a,
            0xed775845208200a4,
            0xc46683a127444813,
            0x45aea2ffbc61a1d0,
            0x7437cc9c376ad3d0,
            0x7d06bd6415d0fc45,
            0xb9e89e3a699f3c2,
            0x606f5cd129a98337,
            0x14c364a6d3d3ad19,
            0x11ffb465e6f4ded1,
            0x8c6a4adc13948fb9,
        ];
        assert_eq!(got, EXPECT);
    }

    /// x の周波数 f (窓の中で整数周期) の振幅
    fn tone(x: &[f32], f: f64) -> f64 {
        let w = std::f64::consts::TAU * f / SR as f64;
        let (mut c, mut s) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            c += *v as f64 * (w * i as f64).cos();
            s += *v as f64 * (w * i as f64).sin();
        }
        2.0 * (c * c + s * s).sqrt() / x.len() as f64
    }

    fn db(x: f64) -> f64 {
        20.0 * x.max(1e-12).log10()
    }

    /// op4 だけ鳴らす (algo 8、ほかのレベル 0、包絡は一定)。足す値は `more`
    fn solo(more: &[(&'static str, ibgm_sdk::Value)]) -> Box<dyn Instrument> {
        use ibgm_sdk::Value::{Int, Num};
        let mut set = vec![
            ("algo", Int(8)),
            ("op1_level", Num(0.0)),
            ("op2_level", Num(0.0)),
            ("op3_level", Num(0.0)),
            ("op4_sustain", Num(1.0)),
        ];
        set.extend_from_slice(more);
        make(&set)
    }

    /// 波形ごとの倍音の比 (220 Hz、定常の 0.1 秒): saw は 1/k、square は奇数倍音だけ 1/k、triangle は奇数倍音だけ 1/k²
    #[test]
    fn fm4_waves_have_their_harmonics() {
        use ibgm_sdk::Value::Text;
        let cases: [(&str, [f64; 4]); 3] = [
            ("saw", [1.0, 0.5, 1.0 / 3.0, 0.25]),
            ("square", [1.0, 0.0, 1.0 / 3.0, 0.0]),
            ("triangle", [1.0, 0.0, 1.0 / 9.0, 0.0]),
        ];
        for (w, want) in cases {
            let x = run(
                &mut *solo(&[("op4_wave", Text(w.into()))]),
                19200,
                256,
                57.0,
                19200,
            );
            let seg = &x[9600..14400];
            let a1 = tone(seg, 220.0);
            for (k, r) in want.iter().enumerate() {
                let got = tone(seg, 220.0 * (k + 1) as f64) / a1;
                if *r == 0.0 {
                    assert!(db(got) < -60.0, "{w} {} 倍: {:.1} dB", k + 1, db(got));
                } else {
                    assert!(
                        (db(got) - db(*r)).abs() < 0.3,
                        "{w} {} 倍: {got} (期待 {r})",
                        k + 1
                    );
                }
            }
        }
    }

    /// 折り返し: 高い音 (3520 Hz) の triangle・saw・square で、倍音でない成分 (24 kHz 未満に折り返したもの) の最大が基音より 65 dB 以上小さい
    /// (4 倍のレートと PolyBLEP)。FM で鳴らしても (sine の op3 で saw を変調) 同じ
    #[test]
    fn fm4_waves_alias_little() {
        use ibgm_sdk::Value::{Int, Num, Text};
        // Hann 窓の 0.1 秒で 10 Hz おきに見て、倍音から 100 Hz 以上離れた成分の最大を基音の振幅と比べる (dB)
        let inharmonic = |x: &[f32], f0: f64| {
            let seg: Vec<f32> = x[9600..14400]
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    v * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / 4800.0).cos()) as f32
                })
                .collect();
            let worst = (2..2400)
                .map(|k| k as f64 * 10.0)
                .filter(|f| {
                    let h = (f / f0).round() * f0;
                    (f - h).abs() > 100.0
                })
                .map(|f| tone(&seg, f))
                .fold(0.0, f64::max);
            db(worst / tone(&seg, f0))
        };
        for w in ["triangle", "saw", "square"] {
            let x = run(
                &mut *solo(&[("op4_wave", Text(w.into()))]),
                19200,
                256,
                105.0,
                19200,
            );
            let d = inharmonic(&x, 3520.0);
            assert!(d < -65.0, "{w}: {d:.1} dB");
        }
        // 比率 1 の変調なら側帯波も倍音に乗る
        let fm = [
            ("op3_level", Num(0.6)),
            ("op3_sustain", Num(1.0)),
            ("algo", Int(5)),
            ("op2_level", Num(0.0)),
            ("op4_wave", Text("saw".into())),
        ];
        let x = run(&mut *solo(&fm), 19200, 256, 93.0, 19200);
        let d = inharmonic(&x, 1760.0);
        assert!(d < -65.0, "FM の saw: {d:.1} dB");
    }

    /// パン: キャリアごとに左右へ。中央は左右とも 1 倍 (片側に振ると反対側だけ下がる)。モジュレータのパンは効かない
    #[test]
    fn fm4_pan_per_operator() {
        use ibgm_sdk::Value::Num;
        let (l, r) = run2(&mut *solo(&[("op4_pan", Num(-1.0))]), 4800, 256, 60.0, 4000);
        assert!(peak(&l) > 0.05);
        assert!(r.iter().all(|v| *v == 0.0));
        let (l, r) = run2(&mut *solo(&[("op4_pan", Num(0.5))]), 4800, 256, 60.0, 4000);
        let c = run(&mut *solo(&[]), 4800, 256, 60.0, 4000);
        assert_eq!(r, c);
        assert!(l.iter().zip(&c).all(|(a, b)| (a - 0.5 * b).abs() < 1e-7));
        // algo 5 の op2 と op4 を左右へ: 左右で別の音。モジュレータ (op1・op3) のパンは出力を変えない
        let lr = [
            ("op2_pan", Num(-1.0)),
            ("op4_pan", Num(1.0)),
            ("op3_ratio", Num(3.0)),
        ];
        let (l, r) = run2(&mut *make(&lr), 4800, 256, 60.0, 4000);
        assert_ne!(l, r);
        let mut more = lr.to_vec();
        more.extend([("op1_pan", Num(1.0)), ("op3_pan", Num(-1.0))]);
        assert_eq!(run2(&mut *make(&more), 4800, 256, 60.0, 4000), (l, r));
    }

    /// デチューン 1200 セントは比率 2 倍と同じ音
    #[test]
    fn fm4_detune_is_ratio_in_cents() {
        use ibgm_sdk::Value::Num;
        assert_eq!(
            run(
                &mut *make(&[("op1_detune", Num(1200.0))]),
                4800,
                256,
                60.0,
                4000
            ),
            run(
                &mut *make(&[("op1_ratio", Num(2.0))]),
                4800,
                256,
                60.0,
                4000
            )
        );
        assert_ne!(
            run(
                &mut *make(&[("op2_detune", Num(7.0))]),
                4800,
                256,
                60.0,
                4000
            ),
            run(&mut *make(&[]), 4800, 256, 60.0, 4000)
        );
    }

    /// 後段のフィルタ: lp 500 Hz で saw の 10 倍音 (2.2 kHz) が 25 dB 以上下がり、基音はほぼそのまま。hp は基音を削る。
    /// エンベロープ (4 オクターブ、すぐ減衰) で頭が明るく後ろが暗い。基音は lp で 3 dB 以内 (SVF の傾きの肩)
    #[test]
    fn fm4_filter_cuts_and_sweeps() {
        use ibgm_sdk::Value::{Num, Text};
        let saw = ("op4_wave", Text("saw".into()));
        let open = run(
            &mut *solo(std::slice::from_ref(&saw)),
            19200,
            256,
            57.0,
            19200,
        );
        let lp = [
            saw.clone(),
            ("filter_mode", Text("lp".into())),
            ("filter_cutoff", Num(500.0)),
        ];
        let x = run(&mut *solo(&lp), 19200, 256, 57.0, 19200);
        let (a, b) = (&open[9600..14400], &x[9600..14400]);
        assert!(db(tone(b, 2200.0) / tone(a, 2200.0)) < -25.0);
        assert!(db(tone(b, 220.0) / tone(a, 220.0)).abs() < 3.0);
        let hp = [
            saw.clone(),
            ("filter_mode", Text("hp".into())),
            ("filter_cutoff", Num(2000.0)),
        ];
        let x = run(&mut *solo(&hp), 19200, 256, 57.0, 19200);
        assert!(db(tone(&x[9600..14400], 220.0) / tone(a, 220.0)) < -25.0);
        let env = [
            saw,
            ("filter_mode", Text("lp".into())),
            ("filter_cutoff", Num(300.0)),
            ("filter_env", Num(4.0)),
            ("filter_attack", Num(0.001)),
            ("filter_decay", Num(0.2)),
            ("filter_sustain", Num(0.0)),
        ];
        let x = run(&mut *solo(&env), 19200, 256, 57.0, 19200);
        let early = tone(&x[480..2880], 2200.0);
        let late = tone(&x[14400..16800], 2200.0);
        assert!(db(late / early) < -20.0, "{early} {late}");
    }

    /// 足した機能 (波形・パン・フィルタ) を全部使っても、ブロックの長さで出力が変わらない (左右とも)
    #[test]
    fn fm4_extended_block_size_does_not_change_output() {
        use ibgm_sdk::Value::{Int, Num, Text};
        for algo in [1, 5, 8] {
            let set = [
                ("algo", Int(algo)),
                ("feedback", Num(0.5)),
                ("op1_wave", Text("square".into())),
                ("op4_wave", Text("saw".into())),
                ("op2_pan", Num(-0.5)),
                ("op4_detune", Num(9.0)),
                ("filter_mode", Text("bp".into())),
                ("filter_cutoff", Num(800.0)),
                ("filter_reso", Num(0.5)),
                ("filter_env", Num(3.0)),
                ("filter_key", Num(1.0)),
            ];
            let a = run2(&mut *make(&set), 9000, 256, 64.0, 5000);
            for block in [1, 7, 32] {
                assert_eq!(
                    a,
                    run2(&mut *make(&set), 9000, block, 64.0, 5000),
                    "{algo} {block}"
                );
            }
        }
    }
}
