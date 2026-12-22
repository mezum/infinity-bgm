//! 合成ドラム (譜面の `inst: {type: drum}`)

use ibgm_dsp::os::{DOWN4_DELAY, Down4};
use ibgm_dsp::params::{choice, flag, int, pick, read_nums};
use ibgm_dsp::{FilterMode, Svf, hash_unit, nums, rand};
use ibgm_sdk::{CTRL, Ctx, Instrument, InstrumentKind, ParamDesc, ParamMap, Registry};
use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum DrumKind {
    #[default]
    Kick,
    Snare,
    Clap,
    Hat,
    OpenHat,
    Tom,
    Crash,
    Ride,
    Riser,
    Fall,
    Rim,
    Cowbell,
    Impact,
    SubDrop,
    Uplifter,
    Downlifter,
    WindChime,
}

/// ドラムの種類の名前 (譜面の `kind:` の綴り。ibgm-core の `DrumKind` と同じ並び)
const DRUM_KINDS: &[&str] = &[
    "kick",
    "snare",
    "clap",
    "hat",
    "open_hat",
    "tom",
    "crash",
    "ride",
    "riser",
    "fall",
    "rim",
    "cowbell",
    "impact",
    "sub_drop",
    "uplifter",
    "downlifter",
    "wind_chime",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum NoiseKind {
    #[default]
    White,
    Lfsr,
    Metal,
}

/// ノイズの種類の名前 (譜面の `noise:`)
const NOISE_KINDS: &[&str] = &["white", "lfsr", "metal"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ChimeDir {
    #[default]
    Up,
    Down,
    Random,
}

/// ウインドチャイムの向きの名前 (譜面の `dir:`)
const CHIME_DIRS: &[&str] = &["up", "down", "random"];

/// キット: キック (意味は ibgm-core の `KickDef`)
#[derive(Debug, Clone, Default)]
struct Kick {
    f: f32,
    sweep: f32,
    pitch: f32,
    decay: f32,
    click: f32,
    click_t: f32,
    drive: f32,
    tri: bool,
    gain: f32,
    punch: f32,
    punch_t: f32,
    split: f32,
}

#[derive(Debug, Clone, Default)]
struct Tom {
    f: f32,
    drop: f32,
    pitch: f32,
    decay: f32,
    noise: f32,
    tri: bool,
    modes: f32,
}

#[derive(Debug, Clone, Default)]
struct Snare {
    f: f32,
    sweep: f32,
    pitch: f32,
    decay: f32,
    body: f32,
    noise: f32,
    noise_t: f32,
    hp: f32,
    tri: bool,
    gate: f32,
    modes: f32,
    wires: f32,
}

#[derive(Debug, Clone, Default)]
struct Clap {
    bp: f32,
    q: f32,
    win: f32,
    gap: f32,
    tail: f32,
    level: f32,
    gain: f32,
}

#[derive(Debug, Clone, Default)]
struct Cymbal {
    filter: f32,
    mix: f32,
    ride_mix: f32,
    metal: f32,
    decay: f32,
    gain: f32,
    ride_gain: f32,
    fm: f32,
}

/// キットの合成の値 (意味は ibgm-core の `KitDef`。本体がキットを解決して値で渡す)
#[derive(Debug, Clone, Default)]
struct Kit {
    kick: Kick,
    tom: Tom,
    snare: Snare,
    clap: Clap,
    cymbal: Cymbal,
}

/// ドラムの値 (意味は ibgm-core の `DrumParams`)。部品の変種 (`var`) は本体が表を引き、
/// 音程・減衰・明るさのずれと音量の倍率 (`var_*`) にして渡す
#[derive(Debug, Clone, Default)]
struct Params {
    kind: DrumKind,
    noise: NoiseKind,
    dir: ChimeDir,
    var: u8,
    reverse: bool,
    grains: u32,
    tune: f32,
    decay: f32,
    tone: f32,
    attack: f32,
    swell: f32,
    range: f32,
    jitter: f32,
    var_tune: f32,
    var_decay: f32,
    var_tone: f32,
    var_gain: f32,
    /// クラップ・金物の左右の広がり (0 でモノラル)
    spread: f32,
    kit: Kit,
}

nums!(Params {
    "tune" => tune = 0.0,
    "decay" => decay = 1.0,
    "tone" => tone = 0.5,
    "attack" => attack = 0.0,
    "swell" => swell = 0.0,
    "range" => range = 24.0,
    "jitter" => jitter = 0.3,
    "var_tune" => var_tune = 0.0,
    "var_decay" => var_decay = 1.0,
    "var_tone" => var_tone = 0.0,
    "var_gain" => var_gain = 1.0,
    "kick.f" => kit.kick.f = 48.0,
    "kick.sweep" => kit.kick.sweep = 4.0,
    "kick.pitch" => kit.kick.pitch = 0.03,
    "kick.decay" => kit.kick.decay = 0.15,
    "kick.click" => kit.kick.click = 0.6,
    "kick.click_t" => kit.kick.click_t = 0.002,
    "kick.drive" => kit.kick.drive = 1.4,
    "kick.gain" => kit.kick.gain = 1.0,
    "kick.punch" => kit.kick.punch = 0.0,
    "kick.punch_t" => kit.kick.punch_t = 0.0,
    "tom.f" => kit.tom.f = 110.0,
    "tom.drop" => kit.tom.drop = 0.8,
    "tom.pitch" => kit.tom.pitch = 0.06,
    "tom.decay" => kit.tom.decay = 0.15,
    "tom.noise" => kit.tom.noise = 0.2,
    "snare.f" => kit.snare.f = 185.0,
    "snare.sweep" => kit.snare.sweep = 120.0,
    "snare.pitch" => kit.snare.pitch = 0.01,
    "snare.decay" => kit.snare.decay = 0.05,
    "snare.body" => kit.snare.body = 0.6,
    "snare.noise" => kit.snare.noise = 0.4,
    "snare.noise_t" => kit.snare.noise_t = 0.08,
    "snare.hp" => kit.snare.hp = 1500.0,
    "snare.gate" => kit.snare.gate = 0.0,
    "clap.bp" => kit.clap.bp = 1100.0,
    "clap.q" => kit.clap.q = 0.35,
    "clap.win" => kit.clap.win = 0.03,
    "clap.gap" => kit.clap.gap = 0.01,
    "clap.tail" => kit.clap.tail = 0.1,
    "clap.level" => kit.clap.level = 0.7,
    "clap.gain" => kit.clap.gain = 1.0,
    "cymbal.filter" => kit.cymbal.filter = 1.0,
    "cymbal.mix" => kit.cymbal.mix = 0.4,
    "cymbal.ride_mix" => kit.cymbal.ride_mix = 0.8,
    "cymbal.metal" => kit.cymbal.metal = 1.0,
    "cymbal.decay" => kit.cymbal.decay = 1.0,
    "cymbal.gain" => kit.cymbal.gain = 1.0,
    "cymbal.ride_gain" => kit.cymbal.ride_gain = 1.0,
    "spread" => spread = SPREAD,
    "kick.split" => kit.kick.split = 0.0,
    "tom.modes" => kit.tom.modes = 0.0,
    "snare.modes" => kit.snare.modes = 0.0,
    "snare.wires" => kit.snare.wires = 0.0,
    "cymbal.fm" => kit.cymbal.fm = 0.0,
});

/// 左右の広がり (`spread`) の既定値 (ibgm-core の `DRUM_SPREAD` と同じ)
const SPREAD: f32 = 0.3;

/// 同時に鳴る声の数 (同じ種類の重なり。速いロール・クラッシュの余韻の重なりで切れない数)
const VOICES: usize = 16;

/// 数値でないパラメータの数 (並びの頭。数値のパラメータの番号はこの後ろから)
const FIXED: usize = 9;

fn drum_params() -> &'static [ParamDesc] {
    static D: LazyLock<Vec<ParamDesc>> = LazyLock::new(|| {
        let mut v = vec![
            choice("kind", "kick", DRUM_KINDS),
            choice("noise", "white", NOISE_KINDS),
            choice("dir", "up", CHIME_DIRS),
            int("var", 0),
            flag("reverse", false),
            int("grains", 12),
            flag("kick.tri", false),
            flag("tom.tri", false),
            flag("snare.tri", false),
        ];
        assert_eq!(v.len(), FIXED);
        v.extend(NUMS.iter().map(|&(name, d)| ParamDesc {
            name,
            default: ibgm_sdk::Param::Num(d),
        }));
        v
    });
    &D
}

impl Params {
    fn from_map(m: &ParamMap) -> Result<Params, String> {
        use DrumKind as D;
        const KINDS: [DrumKind; 17] = [
            D::Kick,
            D::Snare,
            D::Clap,
            D::Hat,
            D::OpenHat,
            D::Tom,
            D::Crash,
            D::Ride,
            D::Riser,
            D::Fall,
            D::Rim,
            D::Cowbell,
            D::Impact,
            D::SubDrop,
            D::Uplifter,
            D::Downlifter,
            D::WindChime,
        ];
        let int = |name: &str| -> Result<i64, String> { m.int(name) };
        let mut p = Params {
            kind: KINDS[pick(m, "kind", DRUM_KINDS)?],
            noise: [NoiseKind::White, NoiseKind::Lfsr, NoiseKind::Metal]
                [pick(m, "noise", NOISE_KINDS)?],
            dir: [ChimeDir::Up, ChimeDir::Down, ChimeDir::Random][pick(m, "dir", CHIME_DIRS)?],
            var: u8::try_from(int("var")?).map_err(|_| "var: 0〜255 の整数を書いてください")?,
            reverse: m.flag("reverse")?,
            grains: u32::try_from(int("grains")?)
                .map_err(|_| "grains: 0 以上の整数を書いてください")?,
            kit: Kit {
                kick: Kick {
                    tri: m.flag("kick.tri")?,
                    ..Kick::default()
                },
                tom: Tom {
                    tri: m.flag("tom.tri")?,
                    ..Tom::default()
                },
                snare: Snare {
                    tri: m.flag("snare.tri")?,
                    ..Snare::default()
                },
                ..Kit::default()
            },
            ..Params::default()
        };
        read_nums(m, &mut p, NUMS, num_mut)?;
        Ok(p)
    }

    /// 部品の変種 (`var`) を当てた値 (音程・減衰・tone) と音量の倍率。var 0 はそのまま
    fn varied(&self) -> (Params, f32) {
        let mut p = self.clone();
        if self.var == 0 {
            return (p, 1.0);
        }
        p.tune += self.var_tune;
        p.decay *= self.var_decay;
        p.tone = (p.tone + self.var_tone).clamp(0.0, 1.0);
        (p, self.var_gain)
    }
}

/// オートメーション: パラメータの並びの番号 index の値を v にする (数値のものだけ)
fn set_index(p: &mut Params, index: usize, v: f32) {
    if let Some(x) = index.checked_sub(FIXED).and_then(|i| num_mut(p, i)) {
        *x = v;
    }
}

/// 組み込みのドラム
pub struct DrumInst;
/// 組み込みのドラムの種類
pub static DRUM: DrumInst = DrumInst;

impl InstrumentKind for DrumInst {
    fn name(&self) -> &str {
        "drum"
    }
    fn params(&self) -> &[ParamDesc] {
        drum_params()
    }
    fn create(&self, m: &ParamMap, sr: f32, seed: u32) -> Result<Box<dyn Instrument>, String> {
        let p = Params::from_map(m)?;
        // クラップの前打ち: 主バーストの前の窓の長さだけ、ノートより遅れて鳴らす (エンジンがほかの音と揃える。D7)
        let pre = if p.kind == DrumKind::Clap && !p.reverse {
            (p.kit.clap.win * sr) as u32
        } else {
            0
        };
        // 4 倍のレートで回す種類: キックの胴の歪み (三角波 (チップ) の胴は実機と同じ帯域制限なしのまま) と、
        // 金物の矩形波 (矩形波を混ぜないキット (チップ) はノイズだけなので元のレートのまま)
        let c = &p.kit.cymbal;
        let os = match p.kind {
            DrumKind::Kick => !p.kit.kick.tri,
            DrumKind::Hat | DrumKind::OpenHat | DrumKind::Crash => c.mix > 0.0,
            DrumKind::Ride => c.ride_mix > 0.0,
            _ => false,
        };
        let down = os.then(<[Down4; 2]>::default);
        Ok(Box::new(Drum {
            p,
            pre,
            down,
            voices: vec![DrumVoice::default(); VOICES],
            rev: vec![vec![]; VOICES],
            sr,
            clock: 0,
            rng: seed,
        }))
    }
}

/// LFSR を 1 ステップ進めて ±1 を返す
#[inline]
fn lfsr_step(s: &mut u32) -> f32 {
    let bit = (*s ^ (*s >> 1)) & 1;
    *s = (*s >> 1) | (bit << 14);
    if *s & 1 == 0 { 1.0 } else { -1.0 }
}

/// LFSR の短周期モード (帰還をビット 6 から取る。2A03 のノイズのモードフラグ)
#[inline]
fn lfsr_short_step(s: &mut u32) -> f32 {
    let bit = (*s ^ (*s >> 6)) & 1;
    *s = (*s >> 1) | (bit << 14);
    if *s & 1 == 0 { 1.0 } else { -1.0 }
}

struct Drum {
    p: Params,
    /// クラップの前打ちの長さ (サンプル。遅れとして返す)
    pre: u32,
    /// 4 倍のレートで回す種類の左右の出口 (このときの出力は DOWN4_DELAY 遅れる)
    down: Option<[Down4; 2]>,
    voices: Vec<DrumVoice>,
    /// 逆再生用のバッファ (ボイスごと。発音時に音長ぶんを合成して後ろから読む。容量は使い回す)
    rev: Vec<Vec<f32>>,
    sr: f32,
    clock: u64,
    rng: u32,
}

/// tanh(1.4) (basic のキックの歪みの山の大きさ)
const TANH_14: f32 = 0.885_352_4;

/// FM の金物の周波数 (矩形波の周波数に対する倍率。矩形波は倍音で高域を埋めるが、サイン波の FM は側帯波で埋めるので上に置く)
const FM_MUL: f32 = 4.0;

/// FM の金物の 3 組の音量の倍率 (矩形波 6 本と同じ割合で混ぜたときの大きさを揃える)
const FM_GAIN: f32 = 1.5;

/// 胴のモードの数の上限
const MODES: usize = 8;

/// 円形の膜の振動モード (0,1)・(1,1)・(2,1)・(0,2)・(3,1)・(1,2)・(4,1)・(2,2) の周波数の比 (ベッセル関数の零点の比)、
/// 打った時の振幅、胴の減衰に対する長さの倍率。(0,1)・(0,2) は空気へよく放射して速く減衰する (Synth Secrets の「2 倍以上の速さ」)
const MEMBRANE: [(f32, f32, f32); MODES] = [
    (1.0, 1.0, 0.5),
    (1.593, 0.75, 1.0),
    (2.135, 0.55, 0.85),
    (2.295, 0.45, 0.45),
    (2.653, 0.35, 0.7),
    (2.917, 0.3, 0.6),
    (3.155, 0.25, 0.55),
    (3.5, 0.2, 0.4),
];

/// 響き線のノイズの帯域の中心 (Hz) とレゾナンス
const WIRE_BP: (f32, f32) = (4500.0, 0.05);

/// 808 系メタリック音の矩形波周波数 (Hz)
const METAL: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

/// 逆再生で合成する長さの上限 (秒)。これより長いノートは頭が無音になる (終わりの位置は変わらない)
const REV_MAX_SEC: f32 = 8.0;

/// ウインドチャイムの粒の上限
const MAX_GRAINS: usize = 24;

/// ウインドチャイムの粒の立ち上がり (秒)。0 から直線で上げて、打った瞬間のクリック (硬さ) を和らげる
const CHIME_ATTACK_SEC: f32 = 0.008;

/// ウインドチャイムの棒の振動モード (両端自由の棒の 1〜3 次: 1 : 2.756 : 5.404) と相対音量
const CHIME_MODES: [(f32, f32); 3] = [(1.0, 1.0), (2.756, 0.5), (5.404, 0.25)];

/// ウインドチャイムの 1 粒 (棒を 1 回鳴らす)。モードごとに減衰する回転 (coupled form) で正弦波を作る
#[derive(Debug, Clone, Copy, Default)]
struct Grain {
    /// 鳴り始め (ノートオンからのサンプル数) と鳴っている長さ
    start: u32,
    life: u32,
    /// 立ち上がりの傾き (1 サンプルあたりの増分)
    att: f32,
    gl: f32,
    gr: f32,
    /// モードごとの [x, y, cos, sin, 減衰]。出力は y
    m: [[f32; 5]; 3],
}

#[derive(Debug, Clone, Default)]
struct DrumVoice {
    active: bool,
    age: u64,
    t: u32,
    len: u32,
    vel: f32,
    tm: f32,
    ph: f32,
    f_end: f32,
    fd: f32,
    pcoef: f32,
    amp: f32,
    acoef: f32,
    namp: f32,
    ncoef: f32,
    mph: [f32; 6],
    noise: u32,
    lfsr: u32,
    lacc: f32,
    lout: f32,
    svf: Svf,
    /// 胴の歪み (tanh の入力倍率) と、歪みで変わる音量の補正
    drive: f32,
    norm: f32,
    /// 胴を三角波 (4 bit) にする (チップ)
    tri: bool,
    /// スネア: 胴の量 / ハット系: 金属音の割合 / アップリフター系: トーンの割合
    mix: f32,
    /// ハット系: 金属音の周波数の倍率
    mmul: f32,
    /// クラップ: バースト区間の長さ・間隔・余韻の時定数・余韻の音量
    cwin: f32,
    cgap: f32,
    ctail: f32,
    clev: f32,
    /// 出力の倍率 (キットごとの音量合わせ)
    gain: f32,
    /// サブドロップ・リフター: 1 サンプルごとの周波数の倍率
    fmul: f32,
    /// 逆再生中 (rev バッファを後ろから読む)
    rev: bool,
    /// ゲートリバーブのスネア: ゲートが閉じ始めるサンプル (0 は無し) と、閉じた後の減衰の係数
    gate: u32,
    gcoef: f32,
    /// キックの打った瞬間に足す歪み (drive に対する倍率の上乗せ) と、その減衰の係数
    kdrv: f32,
    kdc: f32,
    /// 右のフィルタとノイズ (クラップ・金物。左は svf・noise)
    svf2: Svf,
    noise2: u32,
    /// 左右の広がり (0 で左右同じ)、右のノイズの左との相関
    spread: f32,
    corr: f32,
    /// 左右の音量 (いま・目標)。クラップはバーストごとに目標を変え、1 ms で寄せる
    gl: f32,
    gr: f32,
    tl: f32,
    tr: f32,
    /// 左右の音量を目標へ寄せる係数 (1 サンプルあたり)
    gk: f32,
    /// クラップ: いまのバーストの番号 (u32::MAX は始まる前)
    burst: u32,
    /// 金物: 部分音ごとの左右の振り (-1〜1)
    mpan: [f32; 6],
    /// スネア・タムの胴のモード (膜の振動モード): 本数・位相・振幅・減衰の係数・音程の比。振幅の和を 1 にする倍率
    nm: usize,
    mph2: [f32; MODES],
    ma: [f32; MODES],
    mc: [f32; MODES],
    mnorm: f32,
    /// スネアの響き線のノイズの量 (胴の包絡に追う)
    wire: f32,
    /// キックの帯域分け: 1 次ローパスの状態と係数 (4 倍のレート、0 で分けない)
    klp: f32,
    kla: f32,
    /// 金物の FM の変調指数 (0 で矩形波 6 本)
    fmi: f32,
    /// ウインドチャイムの粒と数、鳴り終わる位置
    grains: [Grain; MAX_GRAINS],
    ng: usize,
    end: u32,
}

impl Instrument for Drum {
    fn set(&mut self, index: usize, v: f32) {
        set_index(&mut self.p, index, v);
    }

    fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (l, r) in l.iter_mut().zip(r) {
            (*l, *r) = self.next();
        }
    }

    fn latency(&self) -> u32 {
        self.pre
            + if self.down.is_some() {
                DOWN4_DELAY as u32
            } else {
                0
            }
    }

    fn note_on(&mut self, _: u32, midi: Option<f32>, vel: f32, _: bool, len: u32) {
        let pre = self.pre;
        self.clock += 1;
        let vi = self
            .voices
            .iter()
            .position(|v| !v.active)
            .unwrap_or_else(|| {
                (0..self.voices.len())
                    .min_by_key(|&i| self.voices[i].age)
                    .unwrap()
            });
        let (pv, vg) = self.p.varied();
        let p = &pv;
        let sr = self.sr;
        let tm = ((p.tune + midi.map_or(0.0, |m| m - 60.0)) / 12.0).exp2();
        let dm = p.decay.max(0.05);
        let tau = |s: f32| (-1.0 / (s * sr)).exp();
        let mut v = DrumVoice {
            active: true,
            age: self.clock,
            len: len.max(1),
            vel: vel * vg,
            tm,
            amp: 1.0,
            noise: self
                .rng
                .wrapping_add((self.clock as u32).wrapping_mul(0x9E37_79B9))
                | 1,
            lfsr: 1,
            spread: p.spread.clamp(0.0, 1.0),
            corr: 1.0 - p.spread.clamp(0.0, 1.0),
            gl: 1.0,
            gr: 1.0,
            tl: 1.0,
            tr: 1.0,
            gk: 1.0 - (-1.0 / (0.001 * sr)).exp(),
            burst: u32::MAX,
            drive: 1.4,
            norm: 1.0,
            gain: 1.0,
            mmul: 1.0,
            ..Default::default()
        };
        // 右のノイズは別の種 (左と同じ種から決める。広がりが 0 なら使わない)
        v.noise2 = v.noise.wrapping_mul(0x2C1B_3C6D) ^ 0x297A_2D39 | 1;
        match p.kind {
            DrumKind::Kick => {
                // (終点 Hz, 掃引の初期量 (倍), ピッチの時定数, 減衰, クリック, クリックの時定数, 歪み, 三角波, 音量)
                let k = &self.p.kit.kick;
                let (f, sw, pt, at, click, ct, drive, tri, gain) = (
                    k.f, k.sweep, k.pitch, k.decay, k.click, k.click_t, k.drive, k.tri, k.gain,
                );
                v.f_end = f * tm;
                v.fd = v.f_end * sw;
                v.pcoef = tau(pt);
                v.acoef = tau(at * dm);
                v.namp = click * p.tone;
                v.ncoef = tau(ct);
                (v.drive, v.tri, v.gain) = (drive, tri, gain);
                // 歪みで変わる音量の補正 (basic の歪み 1.4 では 1)
                v.norm = 1.4f32.tanh() / drive.tanh();
                // アタックの歪み (docs/sound_design.md「キックのキレ」): 量は tone 0.5 で 1 倍 (tone 0 のランブルには付かない)
                let (kd, kt) = (k.punch, k.punch_t);
                v.kdrv = kd * 2.0 * p.tone;
                v.kdc = tau(kt);
                // 帯域分け: split より下 (サブ) は歪ませず、上 (アタック) だけを歪ませる (4 倍のレートの 1 次のローパスで分ける)
                if k.split > 0.0 {
                    v.kla = 1.0 - (-TAU * k.split * tm / (4.0 * sr)).exp();
                }
            }
            DrumKind::Tom => {
                let k = &self.p.kit.tom;
                let (f, drop, pt, at, nz, tri) = (k.f, k.drop, k.pitch, k.decay, k.noise, k.tri);
                v.f_end = f * tm;
                v.fd = v.f_end * drop;
                v.pcoef = tau(pt);
                v.acoef = tau(at * dm);
                v.namp = nz * p.tone;
                v.ncoef = tau(0.005);
                v.tri = tri;
                modes_setup(&mut v, k.modes, at * dm, sr);
            }
            DrumKind::Snare => {
                // (胴 Hz, 掃引 Hz, ピッチの時定数, 胴の減衰, 胴の量, ノイズの基本量, ノイズの時定数, ノイズの HPF, 三角波)
                let k = &self.p.kit.snare;
                let (f, sw, pt, at, body, nb, nt, hp, tri) = (
                    k.f, k.sweep, k.pitch, k.decay, k.body, k.noise, k.noise_t, k.hp, k.tri,
                );
                if k.gate > 0.0 {
                    v.gate = (k.gate * dm * sr) as u32;
                    v.gcoef = tau(0.012);
                }
                v.f_end = f * tm;
                v.fd = sw * tm;
                v.pcoef = tau(pt);
                v.acoef = tau(at * dm);
                v.namp = nb + 0.6 * p.tone;
                v.ncoef = tau(nt * dm);
                v.svf.set(hp * tm, 0.1, sr);
                (v.mix, v.tri) = (body, tri);
                modes_setup(&mut v, k.modes, at * dm, sr);
                if k.wires > 0.0 {
                    v.wire = k.wires;
                    v.svf2.set(WIRE_BP.0 * tm, WIRE_BP.1, sr);
                }
            }
            DrumKind::Clap => {
                let c = &self.p.kit.clap;
                let (bp, q, win, gap, tail, lev, gain) =
                    (c.bp, c.q, c.win, c.gap, c.tail, c.level, c.gain);
                v.svf.set(bp * tm, q, sr);
                // バーストごとに中心をずらすときの元 (f_end・fd はクラップでは使わない)
                (v.f_end, v.fd) = (bp * tm, q);
                // 余韻の時定数は発音時の decay (変種を当てた値) で決める
                (v.cwin, v.cgap, v.ctail, v.clev, v.gain) =
                    (win, gap, tail * p.decay.max(0.05), lev, gain);
                if !p.reverse {
                    // 前打ちを曲頭で切り詰めた分は飛ばす (主バーストは拍の上のまま)
                    v.t = ((win * sr) as u32).saturating_sub(pre);
                }
            }
            DrumKind::Hat | DrumKind::OpenHat | DrumKind::Crash | DrumKind::Ride => {
                let (fc, t) = match p.kind {
                    DrumKind::Hat => (7000.0, 0.03),
                    DrumKind::OpenHat => (7000.0, 0.22),
                    DrumKind::Crash => (4500.0, 0.9),
                    _ => (5500.0, 0.6),
                };
                let ride = p.kind == DrumKind::Ride;
                // (フィルタの倍率, 金属音の割合, 金属音の周波数の倍率, 減衰の倍率, 音量)
                let c = &self.p.kit.cymbal;
                let (mix, gain) = if ride {
                    (c.ride_mix, c.ride_gain)
                } else {
                    (c.mix, c.gain)
                };
                let (fm, mm, tmul) = (c.filter, c.metal, c.decay);
                // 4 倍のレートで回すときはフィルタもそのレートで
                let fsr = if self.down.is_some() { 4.0 * sr } else { sr };
                v.svf.set(fc * fm * tm * (0.6 + 0.8 * p.tone), 0.2, fsr);
                // 膨らみのカーブを使う逆再生は、減衰を音長ぶん伸ばす (形は swell で付ける)
                let stretch = if p.reverse && p.swell > 0.0 {
                    v.len as f32 / sr
                } else {
                    0.0
                };
                v.acoef = tau(t * tmul * dm + stretch);
                (v.mix, v.mmul, v.gain) = (mix, mm, gain);
                v.fmi = c.fm;
                v.svf2 = v.svf;
                // 部分音を左右へ交互に振る (隣り合う 522.7 / 540 Hz のうなりの対も左右に分かれる)。左右の和は同じ
                v.mpan = std::array::from_fn(|i| if i % 2 == 0 { -0.5 } else { 0.5 } * v.spread);
            }
            DrumKind::Rim => {
                v.f_end = 1700.0 * tm;
                v.acoef = tau(0.018 * dm);
                v.namp = 0.5 * p.tone;
                v.ncoef = tau(0.003);
                v.svf.set(2500.0 * tm, 0.3, sr);
            }
            DrumKind::Cowbell => {
                v.acoef = tau(0.12 * dm);
                v.svf.set(800.0 * tm, 0.35, sr);
            }
            DrumKind::Impact => {
                v.f_end = 35.0 * tm;
                v.fd = 85.0 * tm;
                v.pcoef = tau(0.08);
                v.acoef = tau(0.7 * dm);
                v.namp = 0.9 * p.tone;
                v.ncoef = tau(0.25 * dm);
                v.svf.set(1500.0 * tm, 0.1, sr);
                v.drive = 2.0;
                v.norm = 1.4f32.tanh() / 2f32.tanh();
            }
            DrumKind::SubDrop => {
                // 80 Hz から音長をかけて 1.4 オクターブ下げる
                v.f_end = 80.0 * tm;
                v.fmul = (-1.4 / v.len as f32).exp2();
            }
            DrumKind::Uplifter | DrumKind::Downlifter => {
                let up = p.kind == DrumKind::Uplifter;
                v.f_end = if up { 250.0 } else { 1000.0 } * tm;
                v.fmul = ((if up { 2.0 } else { -2.0 }) / v.len as f32).exp2();
                v.mix = 0.6 * p.tone;
            }
            DrumKind::WindChime => chime_setup(&mut v, p, sr),
            DrumKind::Riser | DrumKind::Fall => {}
        }
        // 長さに沿って変わるフィルタの係数を声の始まりで決める (次の制御ブロックの頭まで係数 0 の無音にしない)
        sweep_ctrl(&mut v, p.kind, sr);
        let chime = p.kind == DrumKind::WindChime;
        if p.reverse && chime {
            // ステレオ (L, R 交互) で音長ぶんを合成して後ろから読む
            let n = (v.len as usize).min((REV_MAX_SEC * sr) as usize);
            let mut fwd = v.clone();
            let buf = &mut self.rev[vi];
            buf.clear();
            buf.reserve(2 * n);
            for _ in 0..n {
                let (l, r) = if fwd.active {
                    chime_tick(&mut fwd)
                } else {
                    (0.0, 0.0)
                };
                buf.extend([l, r]);
            }
            let fade = ((0.03 * sr) as usize).min(n / 2).max(1);
            for (i, x) in buf.chunks_mut(2).rev().take(fade).enumerate() {
                x.iter_mut().for_each(|x| *x *= i as f32 / fade as f32);
            }
            v.rev = true;
        } else if p.reverse {
            // 音長ぶん (上限 REV_MAX_SEC) を先に合成しておき (L, R 交互)、後ろから読む
            let n = (v.len as usize).min((REV_MAX_SEC * sr) as usize);
            let mut fwd = v.clone();
            let buf = &mut self.rev[vi];
            buf.clear();
            buf.reserve(2 * n);
            for i in 0..n {
                if i % CTRL == 0 {
                    sweep_ctrl(&mut fwd, p.kind, sr);
                }
                let (l, r) = if fwd.active {
                    tick(&mut fwd, p, sr)
                } else {
                    (0.0, 0.0)
                };
                buf.extend([l, r]);
            }
            if self.down.is_some() {
                // 4 倍のレートの種類: 元のレートに落として遅れの分を詰める (読むときにもう一度 Down4 を通るので遅れは揃う)
                let mut d = <[Down4; 2]>::default();
                let mut fwd = v.clone();
                buf.clear();
                for i in 0..n + DOWN4_DELAY {
                    let (zl, zr) = if fwd.active {
                        tick4(&mut fwd, p, sr)
                    } else {
                        ([0.0; 4], [0.0; 4])
                    };
                    let y = [d[0].push(zl), d[1].push(zr)];
                    if i >= DOWN4_DELAY {
                        buf.extend(y);
                    }
                }
            }
            // 逆再生の頭 (= 順方向の尾の切れ目) を 30 ms でフェードインしてクリックを消す
            let fade = ((0.03 * sr) as usize).min(n / 2).max(1);
            for (i, x) in buf.chunks_mut(2).rev().take(fade).enumerate() {
                x.iter_mut().for_each(|x| *x *= i as f32 / fade as f32);
            }
            // 膨らみのカーブ: buf[2j..2j+2] は音長の中の位置 (len - j) / len で鳴る
            if p.swell > 0.0 {
                let len = v.len as f32;
                for (j, x) in buf.chunks_mut(2).enumerate() {
                    let g = ((len - j as f32) / len).powf(p.swell);
                    x.iter_mut().for_each(|x| *x *= g);
                }
            }
            v.rev = true;
        }
        self.voices[vi] = v;
    }

    fn control(&mut self, _: &Ctx) {
        let sr = self.sr;
        let k = self.p.kind;
        for v in self.voices.iter_mut().filter(|v| v.active && !v.rev) {
            sweep_ctrl(v, k, sr);
        }
    }
}

impl Drum {
    #[inline]
    fn next(&mut self) -> (f32, f32) {
        let p = &self.p;
        let sr = self.sr;
        if let Some(d) = &mut self.down {
            let (mut zl, mut zr) = ([0.0; 4], [0.0; 4]);
            let (mut rl, mut rr) = (0.0, 0.0);
            for (v, buf) in self.voices.iter_mut().zip(&self.rev).filter(|x| x.0.active) {
                if v.rev {
                    // 逆再生のバッファは元のレートに落としてあるので Down4 を通さず (前に漏れる尾を作らない)、
                    // 遅れ (DOWN4_DELAY) だけ後ろへずらす。声は音長 + 遅れまで鳴る
                    let i = (v.len as usize + DOWN4_DELAY).saturating_sub(v.t as usize);
                    v.t += 1;
                    if v.t as usize >= v.len as usize + DOWN4_DELAY {
                        v.active = false;
                    }
                    if (1..=buf.len() / 2).contains(&i) {
                        rl += buf[2 * i - 2] * v.vel;
                        rr += buf[2 * i - 1] * v.vel;
                    }
                } else {
                    let (l, r) = tick4(v, p, sr);
                    for k in 0..4 {
                        zl[k] += l[k] * v.vel;
                        zr[k] += r[k] * v.vel;
                    }
                }
            }
            // キックは左右同じなので片側だけ落とす
            let l = d[0].push(zl);
            let r = if p.kind == DrumKind::Kick {
                l
            } else {
                d[1].push(zr)
            };
            return (l + rl, r + rr);
        }
        let chime = p.kind == DrumKind::WindChime;
        let (mut ol, mut or) = (0.0, 0.0);
        for (v, buf) in self.voices.iter_mut().zip(&self.rev).filter(|x| x.0.active) {
            let (l, r) = if v.rev {
                // 音長の終わりから buf.len() / 2 サンプル前に始まり、音長ちょうどで切れる
                let i = (v.len - v.t) as usize;
                v.t += 1;
                if v.t >= v.len {
                    v.active = false;
                }
                if i <= buf.len() / 2 {
                    (buf[2 * i - 2], buf[2 * i - 1])
                } else {
                    (0.0, 0.0)
                }
            } else if chime {
                chime_tick(v)
            } else {
                tick(v, p, sr)
            };
            ol += l * v.vel;
            or += r * v.vel;
        }
        (ol, or)
    }
}

/// 長さに沿って変わるフィルタ (ライザー・リフター) を制御レートで更新する
fn sweep_ctrl(v: &mut DrumVoice, k: DrumKind, sr: f32) {
    if !matches!(
        k,
        DrumKind::Riser | DrumKind::Fall | DrumKind::Uplifter | DrumKind::Downlifter
    ) {
        return;
    }
    let x = v.t as f32 / v.len as f32;
    let x = if matches!(k, DrumKind::Riser | DrumKind::Uplifter) {
        x
    } else {
        1.0 - x
    };
    v.svf.set(400.0 * v.tm * 20f32.powf(x), 0.5, sr);
}

/// ウインドチャイムの粒を決める (時刻・棒の音程・強さ・パン)。乱数はボイスの種 (シード + 発音の通し番号) から
fn chime_setup(v: &mut DrumVoice, p: &Params, sr: f32) {
    let n = (p.grains as usize).clamp(1, MAX_GRAINS);
    let j = p.jitter.clamp(0.0, 1.0);
    let mut rng = v.noise ^ 0x2545_f491;
    // 演奏順 → 棒の番号 (低い順)
    let mut order: [usize; MAX_GRAINS] = std::array::from_fn(|i| i);
    match p.dir {
        ChimeDir::Up => {}
        ChimeDir::Down => order[..n].reverse(),
        ChimeDir::Random => {
            for i in (1..n).rev() {
                let k = ((rand(&mut rng) * 0.5 + 0.5) * (i + 1) as f32) as usize;
                order.swap(i, k.min(i));
            }
        }
    }
    // 一番低い棒 1.6 kHz (tune と音高で移調)。高い棒・高いモードほど短く鳴る
    let base = 1600.0 * v.tm;
    let step = if n > 1 {
        v.len as f32 / (n - 1) as f32
    } else {
        0.0
    };
    let tau0 = 0.45 * p.decay.max(0.05);
    let mut end = 0;
    for k in 0..n {
        let tube = order[k];
        let x = if n > 1 {
            tube as f32 / (n - 1) as f32
        } else {
            0.5
        };
        // 演奏順の位置 (0〜1)。粒の間隔は両端で広く中ほどで詰まり (なめらかに変わる)、強さは中ほどが山で
        // 両端は 1/4 (-12 dB)。急に鳴り始めず、急に終わらない。1.3 倍は山にした分 (平均 0.73 倍) の音量の補い
        let u = if n > 1 {
            k as f32 / (n - 1) as f32
        } else {
            0.5
        };
        let at = u + 0.35 * (TAU * u).sin() / TAU;
        let swell = 1.3 * (0.25 + 0.75 * (PI * u).sin());
        // 両端の粒は音長の頭と終わりに合わせ、間の粒だけ時刻を揺らす (揺れは小さめ: 間隔のなめらかさを保つ)
        let dt = if k == 0 || k == n - 1 {
            0.0
        } else {
            rand(&mut rng) * 0.2 * j * step
        };
        let start = (at * (n - 1) as f32 * step + dt).max(0.0) as u32;
        let f = base * ((p.range * x + rand(&mut rng) * 0.6 * j) / 12.0).exp2();
        let amp = swell * (1.0 - 0.45 * j * (rand(&mut rng) * 0.5 + 0.5));
        // 中ほど (中央寄り) の粒が大きいので、左右は以前 (±0.7) より広く振る (両端は振り切る)
        let pan = ((x * 2.0 - 1.0) * 1.05 + rand(&mut rng) * 0.25 * j).clamp(-1.0, 1.0);
        let tau = tau0 * (2000.0 / f).powf(0.3);
        let g = &mut v.grains[k];
        g.start = start;
        g.life = (tau * 9.2 * sr) as u32;
        g.att = 1.0 / (CHIME_ATTACK_SEC * sr).max(1.0);
        (g.gl, g.gr) = ((1.0 - pan).min(1.0), (1.0 + pan).min(1.0));
        for (m, &(ratio, a)) in g.m.iter_mut().zip(&CHIME_MODES) {
            let fm = f * ratio;
            // 明るさ (tone) で上のモードの量を変える。ナイキストに近いモードは鳴らさない
            let a = if fm < 0.42 * sr {
                amp * a * if ratio > 1.0 { 2.0 * p.tone } else { 1.0 }
            } else {
                0.0
            };
            let w = TAU * fm / sr;
            *m = [
                a,
                0.0,
                w.cos(),
                w.sin(),
                (-1.0 / (tau / ratio.powf(0.7) * sr)).exp(),
            ];
        }
        end = end.max(start + g.life);
    }
    v.ng = n;
    v.end = end.max(1);
}

/// ウインドチャイムを 1 サンプル進める (L, R)
#[inline]
fn chime_tick(v: &mut DrumVoice) -> (f32, f32) {
    let t = v.t;
    let (mut l, mut r) = (0.0, 0.0);
    for g in v.grains[..v.ng].iter_mut() {
        if t < g.start || t >= g.start + g.life {
            continue;
        }
        let mut s = 0.0;
        for m in g.m.iter_mut() {
            let [x, y, c, sn, d] = *m;
            m[0] = d * (x * c - y * sn);
            m[1] = d * (x * sn + y * c);
            s += m[1];
        }
        let s = s * ((t - g.start) as f32 * g.att).min(1.0);
        l += s * g.gl;
        r += s * g.gr;
    }
    v.t += 1;
    if v.t >= v.end {
        v.active = false;
    }
    (l * 0.3, r * 0.3)
}

/// 胴の波形 (サインか 4 bit の三角波)。位相 0 で 0 から上がる
#[inline]
fn body_wave(ph: f32, tri: bool) -> f32 {
    if tri {
        let x = 4.0 * ((ph + 0.75).fract() - 0.5).abs() - 1.0;
        ((x + 1.0) * 8.0).floor().min(15.0) / 7.5 - 1.0
    } else {
        (ph * TAU).sin()
    }
}

/// ノイズの源を 1 サンプル進める
#[inline]
fn noise_of(v: &mut DrumVoice, p: &Params, sr: f32) -> f32 {
    match p.noise {
        NoiseKind::White => rand(&mut v.noise),
        NoiseKind::Lfsr | NoiseKind::Metal => {
            v.lacc += 16000.0 * v.tm / sr;
            while v.lacc >= 1.0 {
                v.lacc -= 1.0;
                v.lout = if p.noise == NoiseKind::Lfsr {
                    lfsr_step(&mut v.lfsr)
                } else {
                    lfsr_short_step(&mut v.lfsr)
                };
            }
            v.lout
        }
    }
}

/// キックを 1 サンプル進める (4 倍のレートの 4 サンプル、ベロシティを掛ける前)。胴の tanh を 4 倍のレートで掛け、
/// クリックのノイズは元のレートの値を 0 を挟んで足す。式は 4 倍にする前の `mono` のキックと同じ
#[inline]
fn kick_tick(v: &mut DrumVoice, p: &Params, sr: f32) -> [f32; 4] {
    let noise = noise_of(v, p, sr);
    let t = v.t as f32 / sr;
    let inc = 0.25 * (v.f_end + v.fd) / sr;
    // 打った瞬間だけ歪みを深くして胴を矩形に近づける (倍音で中域のアタック)
    let drive = v.drive * (1.0 + v.kdrv);
    v.kdrv *= v.kdc;
    let mut z = [0.0; 4];
    for z in &mut z {
        let b = body_wave(v.ph, false) * v.amp;
        *z = if v.kla > 0.0 {
            // 帯域分け: サブは歪ませず (大きさは basic の歪み 1.4 の山に揃える)、上の帯域にだけ歪み (打った瞬間の上乗せ込み)
            v.klp += (b - v.klp) * v.kla;
            (v.klp * TANH_14 + ((b - v.klp) * drive).tanh() * v.norm) * v.gain
        } else {
            (b * drive).tanh() * v.norm * v.gain
        };
        v.ph = (v.ph + inc).fract();
    }
    v.fd *= v.pcoef;
    z[0] += 4.0 * noise * v.namp;
    v.namp *= v.ncoef;
    if p.attack > 0.0 {
        let a = (t / p.attack).min(1.0);
        z.iter_mut().for_each(|z| *z *= a);
    }
    v.amp *= v.acoef;
    if v.amp < 1e-4 {
        v.active = false;
    }
    v.t += 1;
    z
}

/// 4 倍のレートで回す種類を 1 サンプル進める (左右それぞれ 4 倍のレートの 4 サンプル、ベロシティを掛ける前)
#[inline]
fn tick4(v: &mut DrumVoice, p: &Params, sr: f32) -> ([f32; 4], [f32; 4]) {
    if p.kind == DrumKind::Kick {
        let z = kick_tick(v, p, sr);
        (z, z)
    } else {
        metal_tick(v, p, sr)
    }
}

/// 金物 (hat・open_hat・crash・ride) を 4 倍のレートで 1 サンプル進める。6 本の矩形波 (PolyBLEP) とノイズを混ぜ、
/// 4 倍のレートのフィルタを通す。白色ノイズは 4 倍のレートで作って 2 倍にする (落としたあとの帯域の中の大きさが元のレートと同じ)
#[inline]
fn metal_tick(v: &mut DrumVoice, p: &Params, sr: f32) -> ([f32; 4], [f32; 4]) {
    let t = v.t as f32 / sr;
    let mode = if p.kind == DrumKind::Ride {
        FilterMode::Bp
    } else {
        FilterMode::Hp
    };
    let nk = if p.noise == NoiseKind::White {
        2.0
    } else {
        1.0
    };
    // 4 倍にして減った分の音量の補正 (折り返しと 21 kHz より上が無くなった分。ソロの RMS を元のレートの時と揃えた値)
    let os = match p.kind {
        DrumKind::Hat | DrumKind::OpenHat => 1.18,
        DrumKind::Crash => 1.137,
        _ => 0.96,
    };
    let g = v.amp * 1.5 * v.gain * os;
    let (mut zl, mut zr) = ([0.0; 4], [0.0; 4]);
    for k in 0..4 {
        let (mut ml, mut mr) = (0.0, 0.0);
        if v.fmi > 0.0 {
            // FM: 矩形波の周波数の 4 倍を 2 本ずつ組にし (821 / 1218・1478 / 2091・2160 / 3200 Hz × 倍率)、比が整数でない変調で
            // 倍音に乗らない側帯波の束を作る。変調指数は減衰につれて半分まで下がる (打った直後が明るい)
            let k = v.fmi * (0.5 + 0.5 * v.amp.min(1.0));
            for j in 0..3 {
                let (fc, fm) = (METAL[2 * j], METAL[2 * j + 1]);
                let w = FM_MUL * v.mmul * v.tm / (4.0 * sr);
                v.mph[2 * j] = (v.mph[2 * j] + fc * w).fract();
                v.mph[2 * j + 1] = (v.mph[2 * j + 1] + fm * w).fract();
                let x = (TAU * v.mph[2 * j] + k * (TAU * v.mph[2 * j + 1]).sin()).sin() * FM_GAIN;
                // 3 組を左・右・中央に
                let a = [v.mpan[0], v.mpan[1], 0.0][j];
                ml += x * (1.0 - a);
                mr += x * (1.0 + a);
            }
        } else {
            for ((ph, f), a) in v.mph.iter_mut().zip(METAL).zip(v.mpan) {
                let dt = f * v.mmul * v.tm / (4.0 * sr);
                *ph = (*ph + dt).fract();
                let sq = square(*ph, dt);
                ml += sq * (1.0 - a);
                mr += sq * (1.0 + a);
            }
        }
        let n = noise_of(v, p, 4.0 * sr);
        let (nl, nr) = stereo_noise(v, p, n);
        let (nl, nr) = (nl * nk, nr * nk);
        zl[k] = v.svf.process(ml / 6.0 * v.mix + nl * (1.0 - v.mix), mode) * g;
        zr[k] = v.svf2.process(mr / 6.0 * v.mix + nr * (1.0 - v.mix), mode) * g;
    }
    if p.attack > 0.0 {
        let a = (t / p.attack).min(1.0);
        zl.iter_mut().chain(zr.iter_mut()).for_each(|z| *z *= a);
    }
    v.amp *= v.acoef;
    if v.amp < 1e-4 {
        v.active = false;
    }
    v.t += 1;
    (zl, zr)
}

/// 胴をモードで鳴らす準備: n 本 (0 で従来の 1 本の胴)、基音のモードの減衰 at 秒。包絡はモードごとに持つので
/// 共通の包絡 (amp) は減らさない (amp はモードの振幅の和を 0〜1 にした値で、鳴り終わりの判定と響き線に使う)
fn modes_setup(v: &mut DrumVoice, n: f32, at: f32, sr: f32) {
    let n = (n.round().max(0.0) as usize).min(MODES);
    if n == 0 {
        return;
    }
    v.nm = n;
    v.acoef = 1.0;
    let sum: f32 = MEMBRANE[..n].iter().map(|m| m.1).sum();
    v.mnorm = 1.0 / sum;
    for (i, &(_, a, d)) in MEMBRANE[..n].iter().enumerate() {
        v.ma[i] = a;
        v.mc[i] = (-1.0 / (at * d * sr)).exp();
    }
}

/// 胴のモードを 1 サンプル進める (音程は全部のモードが同じ割合で掃引する)。g は全部の振幅に掛ける (ゲート)。
/// ナイキストの 0.45 倍を超えるモードは鳴らさない
#[inline]
fn modal(v: &mut DrumVoice, sr: f32, g: f32) -> f32 {
    let f = (v.f_end + v.fd) / sr;
    let (mut s, mut e) = (0.0, 0.0);
    for i in 0..v.nm {
        let r = MEMBRANE[i].0;
        if f * r < 0.45 {
            s += (v.mph2[i] * TAU).sin() * v.ma[i];
        }
        e += v.ma[i];
        v.mph2[i] = (v.mph2[i] + f * r).fract();
        v.ma[i] *= v.mc[i] * g;
    }
    v.amp = e * v.mnorm;
    s * v.mnorm * MODAL_GAIN
}

/// モードの胴の音量の倍率 (同じ値の 1 本の胴とソロの RMS を揃える)
const MODAL_GAIN: f32 = 3.0;

/// PolyBLEP (段差の前後 1 サンプルを多項式で丸める。crates/osc と同じ)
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

/// 帯域制限した矩形波 (位相 t、増分 dt。t < 0.5 で +1)
#[inline]
fn square(t: f32, dt: f32) -> f32 {
    let naive = if t < 0.5 { 1.0 } else { -1.0 };
    naive + blep(t, dt) - blep((t + 0.5).fract(), dt)
}

/// 左右のノイズ。右は左との相関が corr になるよう別の白色ノイズを混ぜる (広がり 0 なら左と同じ。LFSR は左右同じ)
#[inline]
fn stereo_noise(v: &mut DrumVoice, p: &Params, n: f32) -> (f32, f32) {
    if v.corr >= 1.0 || p.noise != NoiseKind::White {
        return (n, n);
    }
    let n2 = rand(&mut v.noise2);
    (n, v.corr * n + (1.0 - v.corr * v.corr).sqrt() * n2)
}

/// 左右の音量を目標へ 1 ms で寄せる
#[inline]
fn pan_step(v: &mut DrumVoice) {
    v.gl += (v.tl - v.gl) * v.gk;
    v.gr += (v.tr - v.gr) * v.gk;
}

/// 1 ボイスを 1 サンプル進める (左右、ベロシティを掛ける前の値)。鳴り終わったら active を落とす
#[inline(always)]
fn tick(v: &mut DrumVoice, p: &Params, sr: f32) -> (f32, f32) {
    let noise = noise_of(v, p, sr);
    let t = v.t as f32 / sr;
    let (sl, sr2) = match p.kind {
        DrumKind::Clap => {
            // 間隔 cgap の前打ちのバースト (0.7) を cwin まで → 主バースト (1.0) + 余韻。cwin が拍の位置
            let e = if t < v.cwin {
                0.7 * (-(t % v.cgap) / 0.003).exp()
            } else {
                let u = t - v.cwin;
                (-u / 0.003).exp() * (1.0 - v.clev) + (-u / v.ctail).exp() * v.clev
            };
            if t > v.cwin && e < 1e-4 {
                v.active = false;
            }
            // バーストが変わったら、左右の振りと中心 (手ごとの響きの違い) を決め直す。主バーストは中央
            let k = if t < v.cwin {
                (t / v.cgap) as u32
            } else {
                u32::MAX - 1
            };
            if k != v.burst && v.spread > 0.0 {
                v.burst = k;
                let h = hash_unit(v.noise2 ^ k);
                let a = if k == u32::MAX - 1 {
                    0.0
                } else {
                    // 交互に振る (向きの始まりは声ごと)
                    let side = if (k ^ v.noise2 >> 7) & 1 == 0 {
                        1.0
                    } else {
                        -1.0
                    };
                    side * (v.spread * (1.0 + 0.5 * h.abs())).min(1.0)
                };
                // 反対側だけを下げる (同じ側は上げない。片側だけ聞いても前打ちが主バーストより前に出ない)
                (v.tl, v.tr) = (1.0 - a.max(0.0), 1.0 + a.min(0.0));
                let f = v.f_end * (v.spread * 0.08 * hash_unit(v.noise2 ^ k ^ 0x55)).exp2();
                v.svf.set(f, v.fd, sr);
            }
            // ノイズとフィルタは左右で同じ (左右で別のノイズにすると山の出方が左右で変わり、キックと重なる所の山が
            // 1 dB 以上上がった。`drum_var_combos`)。左右の違いは前打ちのバーストごとの振りだけ
            pan_step(v);
            // 掛ける順は広げる前と同じ (広がり 0 で 1 ビットも同じにする)
            let x = v.svf.process(noise, FilterMode::Bp) * e * 3.0 * v.gain;
            (x * v.gl, x * v.gr)
        }
        DrumKind::Hat | DrumKind::OpenHat | DrumKind::Crash | DrumKind::Ride => {
            let (mut ml, mut mr) = (0.0, 0.0);
            for ((ph, f), a) in v.mph.iter_mut().zip(METAL).zip(v.mpan) {
                let dt = f * v.mmul * v.tm / sr;
                *ph = (*ph + dt).fract();
                let sq = square(*ph, dt);
                ml += sq * (1.0 - a);
                mr += sq * (1.0 + a);
            }
            let (nl, nr) = stereo_noise(v, p, noise);
            let mode = if p.kind == DrumKind::Ride {
                FilterMode::Bp
            } else {
                FilterMode::Hp
            };
            let xl = ml / 6.0 * v.mix + nl * (1.0 - v.mix);
            let xr = mr / 6.0 * v.mix + nr * (1.0 - v.mix);
            (
                v.svf.process(xl, mode) * v.amp * 1.5 * v.gain,
                v.svf2.process(xr, mode) * v.amp * 1.5 * v.gain,
            )
        }
        _ => {
            let s = mono(v, p, sr, noise, t);
            (s, s)
        }
    };
    let (sl, sr2) = if p.attack > 0.0 {
        let a = (t / p.attack).min(1.0);
        (sl * a, sr2 * a)
    } else {
        (sl, sr2)
    };
    v.amp *= v.acoef;
    if v.amp < 1e-4
        && !matches!(
            p.kind,
            DrumKind::Snare
                | DrumKind::Clap
                | DrumKind::Riser
                | DrumKind::Fall
                | DrumKind::Uplifter
                | DrumKind::Downlifter
                | DrumKind::SubDrop
                | DrumKind::Impact
                | DrumKind::WindChime
        )
    {
        v.active = false;
    }
    v.t += 1;
    (sl, sr2)
}

/// 左右に分けない種類を 1 サンプル進める (`tick` の中身。包絡の共通の後始末は `tick`)
#[inline(always)]
fn mono(v: &mut DrumVoice, p: &Params, sr: f32, noise: f32, t: f32) -> f32 {
    match p.kind {
        DrumKind::Kick | DrumKind::Tom | DrumKind::Snare => {
            let gate = p.kind == DrumKind::Snare && v.gate > 0 && v.t >= v.gate;
            let body = if v.nm > 0 {
                modal(v, sr, if gate { v.gcoef } else { 1.0 })
            } else {
                body_wave(v.ph, v.tri) * v.amp
            };
            v.ph = (v.ph + (v.f_end + v.fd) / sr).fract();
            v.fd *= v.pcoef;
            let n = noise * v.namp;
            v.namp *= v.ncoef;
            if p.kind == DrumKind::Snare {
                if gate {
                    v.namp *= v.gcoef;
                    if v.nm == 0 {
                        v.amp *= v.gcoef;
                    }
                }
                let n = v.svf.process(n, FilterMode::Hp);
                // 響き線: 胴の包絡 (モードの振幅の和) に追って開閉する帯域ノイズ
                let w = if v.wire > 0.0 {
                    v.svf2.process(noise, FilterMode::Bp) * v.wire * v.amp
                } else {
                    0.0
                };
                if v.amp < 1e-4 && v.namp < 1e-4 {
                    v.active = false;
                }
                body * v.mix + n + w
            } else {
                // 打った瞬間だけ歪みを深くして胴を矩形に近づける (倍音で中域のアタック。tom は kdrv 0)
                let drive = v.drive * (1.0 + v.kdrv);
                v.kdrv *= v.kdc;
                (body * drive).tanh() * v.norm * v.gain + n
            }
        }
        DrumKind::Rim => {
            // 1.7 kHz と 0.47 倍の 2 つのサイン + バンドパスしたクリック
            let a = (v.ph * TAU).sin() * 0.6 + (v.mph[0] * TAU).sin() * 0.5;
            v.ph = (v.ph + v.f_end / sr).fract();
            v.mph[0] = (v.mph[0] + v.f_end * 0.276 / sr).fract();
            let n = v.svf.process(noise * v.namp, FilterMode::Bp);
            v.namp *= v.ncoef;
            (a * v.amp + n) * 1.2
        }
        DrumKind::Cowbell => {
            let mut m = 0.0;
            for (ph, f) in v.mph.iter_mut().zip([540.0, 800.0]) {
                let dt = f * v.tm / sr;
                *ph = (*ph + dt).fract();
                m += 0.5 * square(*ph, dt);
            }
            v.svf.process(m, FilterMode::Bp) * v.amp * 2.0
        }
        DrumKind::Impact => {
            let body = (v.ph * TAU).sin() * v.amp;
            v.ph = (v.ph + (v.f_end + v.fd) / sr).fract();
            v.fd *= v.pcoef;
            let n = v.svf.process(noise * v.namp, FilterMode::Lp);
            v.namp *= v.ncoef;
            if v.amp < 1e-4 && v.namp < 1e-4 {
                v.active = false;
            }
            (body * v.drive).tanh() * v.norm + n
        }
        DrumKind::SubDrop => {
            // 5 ms で立ち上がり、音長の終わりで 0 になるように直線で消える
            let x = v.t as f32 / v.len as f32;
            let a = (t / 0.005).min(1.0) * (1.0 - x);
            let s = (v.ph * TAU).sin();
            v.ph = (v.ph + v.f_end / sr).fract();
            v.f_end *= v.fmul;
            if v.t + 1 >= v.len {
                v.active = false;
            }
            s * a
        }
        // 左右に分ける種類は tick、ウインドチャイムは chime_tick で鳴らす (ここには来ない)
        DrumKind::WindChime
        | DrumKind::Clap
        | DrumKind::Hat
        | DrumKind::OpenHat
        | DrumKind::Crash
        | DrumKind::Ride => 0.0,
        DrumKind::Riser | DrumKind::Fall | DrumKind::Uplifter | DrumKind::Downlifter => {
            let x = v.t as f32 / v.len as f32;
            let up = matches!(p.kind, DrumKind::Riser | DrumKind::Uplifter);
            let a = if up { x * x } else { (1.0 - x) * (1.0 - x) };
            if v.t + 1 >= v.len {
                v.active = false;
            }
            let n = v.svf.process(noise, FilterMode::Bp) * a * 1.5;
            if matches!(p.kind, DrumKind::Riser | DrumKind::Fall) {
                n
            } else {
                // トーン: 鋸歯状波 (PolyBLEP) を音長かけて 2 オクターブ上下させる
                let tone = 2.0 * v.ph - 1.0 - blep(v.ph, v.f_end / sr);
                v.ph = (v.ph + v.f_end / sr).fract();
                v.f_end *= v.fmul;
                n * (1.0 - v.mix) + tone * a * v.mix * 0.5
            }
        }
    }
}

/// 本体の登録簿に足す
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_instrument(&DRUM)
}

ibgm_sdk::export_plugin!(register);

#[cfg(test)]
mod tests {
    use super::*;
    use ibgm_sdk::Value;

    /// 長さに沿って変わるフィルタの音 (riser・fall・uplifter・downlifter) は、声の始まりから鳴る:
    /// エンジンと同じ順 (制御ブロックの頭の `control` → ブロックの途中のノート) で、次の制御ブロックの頭までが無音でない。
    /// 頭のノートは `control` の前に渡しても後に渡しても同じ
    #[test]
    fn sweep_from_voice_start() {
        const SR: f32 = 48_000.0;
        let ctx = Ctx {
            sr: SR,
            spb: SR / 2.0,
            beat: 0.0,
            frame: 0,
        };
        for kind in ["riser", "fall", "uplifter", "downlifter"] {
            let mut m = ParamMap::defaults(drum_params());
            m.0.iter_mut().find(|(k, _)| *k == "kind").unwrap().1 = Value::Text(kind.into());
            let play = |order: u8| {
                let mut d = DRUM.create(&m, SR, 7).unwrap();
                let (mut l, mut r) = ([0.0; CTRL], [0.0; CTRL]);
                if order == 1 {
                    d.control(&ctx);
                }
                d.note_on(1, Some(60.0), 0.8, false, (SR * 0.5) as u32);
                if order == 2 {
                    d.control(&ctx);
                }
                d.render(&mut l, &mut r);
                l
            };
            let head = play(1);
            let rms = (head.iter().map(|x| x * x).sum::<f32>() / CTRL as f32).sqrt();
            // riser・uplifter は頭の包絡がほぼ 0 なので、無音でないことだけを見る
            assert!(rms > 0.0, "{kind}: 声の始まりの {CTRL} サンプルが無音");
            if matches!(kind, "fall" | "downlifter") {
                assert!(rms > 1e-3, "{kind}: 頭が欠ける (RMS {rms})");
            }
            assert_eq!(head, play(2), "{kind}: control の前後で頭が変わる");
        }
    }

    /// 種類 kind を名前と値の組 set で作り、ノートを times (サンプル) に置いて n サンプル描く (L, R)
    fn play(kind: &str, set: &[(&str, f32)], times: &[usize], n: usize) -> (Vec<f32>, Vec<f32>) {
        const SR: f32 = 48_000.0;
        let mut m = ParamMap::defaults(drum_params());
        m.0.iter_mut().find(|(k, _)| *k == "kind").unwrap().1 = Value::Text(kind.into());
        for &(name, v) in set {
            m.0.iter_mut().find(|(k, _)| *k == name).unwrap().1 = Value::Num(v);
        }
        let mut d = DRUM.create(&m, SR, 7).unwrap();
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        let mut a = 0;
        while a < n {
            let b = (a + CTRL).min(n);
            if times.contains(&a) {
                d.note_on(1, Some(60.0), 0.8, false, (SR * 0.5) as u32);
            }
            d.render(&mut l[a..b], &mut r[a..b]);
            a = b;
        }
        (l, r)
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
    }

    fn corr(a: &[f32], b: &[f32]) -> f64 {
        let e = |a: &[f32], b: &[f32]| {
            a.iter()
                .zip(b)
                .map(|(x, y)| *x as f64 * *y as f64)
                .sum::<f64>()
        };
        e(a, b) / (e(a, a) * e(b, b)).sqrt()
    }

    /// 広がり (`spread`): 0 なら左右が 1 ビットも同じ。0 より大きいとクラップ (前打ちのバースト)・金物だけ左右が分かれ、
    /// 左右それぞれの音量はモノラルのときと ±1.5 dB、左右の差は 1 dB 以内 (片側に寄らない)。キックなどは 0 でなくても左右同じ
    #[test]
    fn spread_stereo() {
        let times: Vec<usize> = (0..8).map(|i| i * 6000).collect();
        let n = 48_000;
        for kind in ["clap", "hat", "open_hat", "crash", "ride"] {
            let (l0, r0) = play(kind, &[("spread", 0.0)], &times, n);
            assert_eq!(l0, r0, "{kind}: 広がり 0 で左右が違う");
            for s in [0.3, 0.6, 1.0] {
                let (l, r) = play(kind, &[("spread", s)], &times, n);
                let c = corr(&l, &r);
                let db = |x: &[f32]| 20.0 * (rms(x) / rms(&l0)).log10();
                println!(
                    "{kind} spread {s}: 相関 {c:.2}、L {:+.2} dB、R {:+.2} dB",
                    db(&l),
                    db(&r)
                );
                // クラップは前打ちのバーストだけを振る (ノイズは左右で同じ) ので、相関はほぼ 1 のまま
                let max_c = if kind == "clap" { 0.99999 } else { 0.99 };
                assert!(c < max_c && c > -0.2, "{kind} {s}: 相関 {c}");
                assert!(db(&l).abs() < 1.5 && db(&r).abs() < 1.5, "{kind} {s}");
                assert!((db(&l) - db(&r)).abs() < 1.0, "{kind} {s}");
            }
        }
        for kind in ["kick", "snare", "tom", "rim", "cowbell", "uplifter"] {
            let (l, r) = play(kind, &[("spread", 1.0)], &times, n);
            assert_eq!(l, r, "{kind}: 左右が違う");
        }
    }

    /// x (長さが f0 の周期の整数倍) のうち、f0 の倍音と直流に乗らない成分 (折り返し) の割合 (dB)
    fn inharmonic_db(x: &[f32], f0: f64) -> f64 {
        use std::f64::consts::TAU;
        let total: f64 = x.iter().map(|v| (*v as f64).powi(2)).sum();
        let m: f64 = x.iter().map(|v| *v as f64).sum::<f64>() / x.len() as f64;
        let mut harm = m * m * x.len() as f64;
        for k in (1..).map(|k| k as f64 * f0).take_while(|f| *f < 24_000.0) {
            let (mut c, mut s) = (0.0, 0.0);
            for (i, v) in x.iter().enumerate() {
                let ph = TAU * k * i as f64 / 48_000.0;
                c += *v as f64 * ph.cos();
                s += *v as f64 * ph.sin();
            }
            harm += 2.0 * (c * c + s * s) / x.len() as f64;
        }
        10.0 * ((total - harm).max(1e-30) / total).log10()
    }

    /// 折り返しを減らした所: 強く歪ませたキックの胴 (4 倍のレート)、金物・カウベルの矩形波と
    /// アップリフターの鋸歯状波 (PolyBLEP)。どれも素朴な作りより 20 dB 以上少ない
    #[test]
    fn drum_aliasing() {
        // 音程を動かさない 562.5 Hz の胴を drive 9 で (ガバのキックの歪み。素朴な作りの値は式で直接作る)。
        // 位相の増分が 2 進で割り切れる音程にして (4 倍のレートで 3/1024)、位相の丸めの誤差を測らないようにする。
        // 折り返しは 187.5 Hz の倍数に落ちるので、その 3 つに 2 つが倍音でない成分になる (0.64 秒 = 30720 サンプルで割り切れる)
        let f0 = 562.5;
        let set = [
            ("kick.f", f0),
            ("kick.sweep", 0.0),
            ("kick.decay", 1000.0),
            ("kick.drive", 9.0),
            ("kick.click", 0.0),
        ];
        let n = 30_720;
        let (l, _) = play("kick", &set, &[0], n + 4000);
        let over = inharmonic_db(&l[4000..], f0 as f64);
        let naive: Vec<f32> = (0..n)
            .map(|i| ((TAU * f0 * i as f32 / 48_000.0).sin() * 9.0).tanh())
            .collect();
        let plain = inharmonic_db(&naive, f0 as f64);
        println!("キック: 素朴 {plain:.1} dB → 4 倍 {over:.1} dB");
        assert!(over < plain - 20.0, "{plain} {over}");
        // 矩形波・鋸歯状波 (同じ 562.5 Hz。金物の部分音は 205〜800 Hz × キットの倍率)。金物は 4 倍のレートで PolyBLEP を掛けて落とす。
        // カウベル (矩形波) とアップリフター (鋸歯状波) は元のレートの PolyBLEP
        let wave = |f: &dyn Fn(f32, f32) -> f32, os: bool| -> Vec<f32> {
            let k = if os { 4 } else { 1 };
            let dt = f0 / 48_000.0 / k as f32;
            let mut ph = 0.0f32;
            let mut d = Down4::default();
            (0..n + 100)
                .map(|_| {
                    let mut next = || {
                        ph = (ph + dt).fract();
                        f(ph, dt)
                    };
                    if os {
                        d.push(std::array::from_fn(|_| next()))
                    } else {
                        next()
                    }
                })
                .skip(100)
                .collect()
        };
        let naive_sq = |t: f32, _: f32| if t < 0.5 { 1.0 } else { -1.0 };
        let naive_saw = |t: f32, _: f32| 2.0 * t - 1.0;
        let saw = |t: f32, dt: f32| 2.0 * t - 1.0 - blep(t, dt);
        let db = |x: &[f32]| inharmonic_db(x, f0 as f64);
        let sq = [
            db(&wave(&naive_sq, false)),
            db(&wave(&square, false)),
            db(&wave(&naive_sq, true)),
            db(&wave(&square, true)),
        ];
        println!(
            "矩形波: 素朴 {:.1} dB / PolyBLEP {:.1} dB / 4 倍 {:.1} dB / 4 倍 + PolyBLEP {:.1} dB",
            sq[0], sq[1], sq[2], sq[3]
        );
        assert!(sq[3] < sq[0] - 40.0 && sq[1] < sq[0] - 12.0, "{sq:?}");
        let (a, b) = (db(&wave(&naive_saw, false)), db(&wave(&saw, false)));
        println!("鋸歯状波: 素朴 {a:.1} dB → PolyBLEP {b:.1} dB");
        assert!(b < a - 12.0, "{a} {b}");
    }

    /// 周波数 f の成分の大きさ (相関で測る)
    fn tone_at(x: &[f32], f: f64) -> f64 {
        let (mut c, mut s) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let ph = std::f64::consts::TAU * f * i as f64 / 48_000.0;
            c += *v as f64 * ph.cos();
            s += *v as f64 * ph.sin();
        }
        (c * c + s * s).sqrt() / x.len() as f64
    }

    /// 胴のモード (`snare.modes`・`tom.modes`): 膜のモードの比の所に山があり、モードの間の谷より 20 dB 以上大きい。
    /// 同じ値の 1 本の胴とソロの RMS が ±1.5 dB。響き線 (`snare.wires`) は胴が鳴っている間だけ鳴る。
    /// FM の金物 (`cymbal.fm`) は同じ周波数の矩形波 6 本と RMS が ±1.5 dB。
    /// キックの帯域分け (`kick.split`) は打った瞬間の歪みを上の帯域だけに掛け、サブ (60 Hz 以下) の大きさは分けない時と ±1 dB
    #[test]
    fn modes_fm_split() {
        let n = 24_000;
        for (kind, pre) in [("snare", "snare"), ("tom", "tom")] {
            let base = [
                (format!("{pre}.f"), 200.0),
                (format!("{pre}.sweep"), 0.0),
                (format!("{pre}.drop"), 0.0),
                (format!("{pre}.decay"), 0.3),
                (format!("{pre}.noise"), 0.0),
                ("tone".to_string(), 0.0),
            ];
            let set = |modes: f32| -> Vec<(&str, f32)> {
                let mut v: Vec<(&str, f32)> = base
                    .iter()
                    .filter(|(k, _)| drum_params().iter().any(|d| d.name == k.as_str()))
                    .map(|(k, x)| (k.as_str(), *x))
                    .collect();
                v.push((
                    if kind == "snare" {
                        "snare.modes"
                    } else {
                        "tom.modes"
                    },
                    modes,
                ));
                v
            };
            let (one, _) = play(kind, &set(0.0), &[0], n);
            let (m, _) = play(kind, &set(8.0), &[0], n);
            let db = 20.0 * (rms(&m) / rms(&one)).log10();
            let peaks: Vec<f64> = MEMBRANE
                .iter()
                .map(|r| 20.0 * tone_at(&m[..4800], 200.0 * r.0 as f64).log10())
                .collect();
            let valley = 20.0 * tone_at(&m[..4800], 200.0 * 1.3).log10();
            println!(
                "{kind}: モード 8 本 / 1 本 {db:+.2} dB、山 {peaks:.1?} dB、谷 {valley:.1} dB"
            );
            assert!(db.abs() < 1.5, "{kind}: {db}");
            assert!(peaks[..3].iter().all(|p| *p > valley + 20.0), "{kind}");
        }
        // 響き線: 胴の包絡に追う (胴の減衰 0.3 秒の 10 倍の後は鳴っていない)
        let (w, _) = play(
            "snare",
            &[
                ("snare.modes", 8.0),
                ("snare.wires", 1.0),
                ("snare.noise", 0.0),
                ("tone", 0.0),
                ("snare.decay", 0.05),
            ],
            &[0],
            n,
        );
        let head = rms(&w[..2400]);
        let late = rms(&w[20_000..]);
        println!(
            "響き線: 頭 {:.1} dB、0.4 秒後 {:.1} dB",
            20.0 * head.log10(),
            20.0 * late.log10()
        );
        assert!(late < head * 0.01);
        // FM の金物
        for kind in ["hat", "open_hat", "crash", "ride"] {
            let (sq, _) = play(
                kind,
                &[
                    ("cymbal.mix", 1.0),
                    ("cymbal.ride_mix", 1.0),
                    ("spread", 0.0),
                    ("cymbal.metal", 4.0),
                ],
                &[0],
                n,
            );
            let (fm, _) = play(
                kind,
                &[
                    ("cymbal.mix", 1.0),
                    ("cymbal.ride_mix", 1.0),
                    ("spread", 0.0),
                    ("cymbal.fm", 3.0),
                ],
                &[0],
                n,
            );
            let db = 20.0 * (rms(&fm) / rms(&sq)).log10();
            println!("{kind}: FM / 矩形波 (どちらも周波数 4 倍) {db:+.2} dB");
            assert!(db.abs() < 1.5, "{kind}: {db}");
        }
        // キックの帯域分け: 強く歪ませたキック (drive 4、終点 50 Hz) の尾 (0.1〜0.3 秒) の 3 倍音 (濁り) が 8 dB 以上減り、
        // 頭 (25 ms) の高域 (差分の RMS) は 3 dB 以内
        let k = [
            ("kick.f", 50.0),
            ("kick.decay", 0.3),
            ("kick.drive", 4.0),
            ("kick.punch", 3.0),
            ("kick.punch_t", 0.015),
            ("kick.click", 0.0),
        ];
        let (a, _) = play("kick", &k, &[0], n);
        let mut ks = k.to_vec();
        ks.push(("kick.split", 150.0));
        let (b, _) = play("kick", &ks, &[0], n);
        let thd = |x: &[f32]| {
            let t = &x[4800 + DOWN4_DELAY..14_400 + DOWN4_DELAY];
            20.0 * (tone_at(t, 150.0) / tone_at(t, 50.0)).log10()
        };
        let hi = |x: &[f32]| {
            let d: Vec<f32> = x[..1200 + DOWN4_DELAY]
                .windows(2)
                .map(|w| w[1] - w[0])
                .collect();
            20.0 * rms(&d).log10()
        };
        println!(
            "キック: 尾の 3 倍音 {:.1} → {:.1} dB、頭の高域 {:.1} → {:.1} dB",
            thd(&a),
            thd(&b),
            hi(&a),
            hi(&b)
        );
        assert!(thd(&b) < thd(&a) - 8.0 && (hi(&a) - hi(&b)).abs() < 3.0);
    }
}
