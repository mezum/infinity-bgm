//! 4 オペレータ FM 音源 (`inst: {type: fm4}`)。最初の音源プラグイン (docs/plugins.md の段 3 区切り C)。
//! 第三者が書くのと同じ形で、`ibgm-sdk` だけに依存する。
//!
//! - オペレータ 4 つ (サイン波)。繋ぎ方 (`algo`) は 8 種 (OPM・OPN と同じ並び。下の `ALGOS`)。op1 は自己フィードバック付き
//! - オペレータごとに周波数の比率・レベル・ADSR。レベルとベロシティを掛けたものが、モジュレータなら変調の深さ、キャリアなら音量
//! - エイリアシング: ナイキストの 0.45 倍を超えるオペレータは鳴らさず、変調の深さは側帯波がそこを超えない量までに抑える
//!   (Carson の帯域の目安)。フィードバックは高い音ほど弱める
//! - キースケール (`key_scale`): C4 より高い音ほど変調を浅くする (ベル・エレピの高音が硬くなりすぎない)。
//!   ビブラート (`vib_depth`・`vib_rate`): 全オペレータの音高を揺らす。どちらも既定 0 (足す前と同じ出力)
//! - パラメータは平らな並び (`op1_ratio` など)。数値のものはオートメーションでき、次の制御ブロックから効く

use ibgm_sdk::{Ctx, Instrument, InstrumentKind, Param, ParamDesc, ParamMap, Registry};

/// 本体の登録簿に足す (本体が起動時に 1 回呼ぶ)
pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_instrument(&Fm4)
}

ibgm_sdk::export_plugin!(register);

struct Fm4;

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
];

/// 全体の値の番号 (PARAMS の位置)
const KEY_SCALE: usize = 27;
const VIB_DEPTH: usize = 28;
const VIB_RATE: usize = 29;
/// キースケールの基準 (C4)
const KEY_BASE: f32 = 261.63;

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
        let mut v = [0.0; 29];
        for (i, d) in PARAMS.iter().enumerate().skip(1) {
            if i != 2 {
                v[i - 1] = p.num(d.name)?;
            }
        }
        let mut fm = Fm {
            algo: algo as usize - 1,
            p: v,
            sr,
            env: [[0.0; 4]; 4],
            voices: vec![Voice::default(); voices],
            age: 0,
            vib: 1.0,
        };
        fm.update();
        Ok(Box::new(fm))
    }
}

/// オペレータの ADSR の段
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
    env: [f32; 4],
    stage: [Stage; 4],
    /// op1 の直前 2 サンプルの出力 (フィードバック)
    fb: [f32; 2],
    /// 制御ブロックごとに決める: 位相の増分・振幅 (レベル × ベロシティ、鳴らさないなら 0)・変調の深さ
    inc: [f32; 4],
    amp: [f32; 4],
    depth: [f32; 4],
    fb_amt: f32,
}

struct Fm {
    algo: usize,
    /// PARAMS の数値の値 (algo を除いた番号 − 1。voices の位置は使わない)
    p: [f32; 29],
    sr: f32,
    /// オペレータごとの [アタックの増分, ディケイの係数, サステイン, リリースの係数]
    env: [[f32; 4]; 4],
    voices: Vec<Voice>,
    age: u64,
    /// いまの制御ブロックのビブラートの周波数の倍率 (曲頭からの位置で決まる。全声で共通)
    vib: f32,
}

impl Fm {
    fn g(&self, i: usize) -> f32 {
        self.p[i - 1]
    }

    fn op(&self, o: usize, k: usize) -> f32 {
        self.p[OP0 - 1 + 6 * o + k]
    }

    /// パラメータから包絡の係数を決め、鳴っている声の周波数・深さを決め直す
    fn update(&mut self) {
        let sr = self.sr;
        for o in 0..4 {
            let (a, d, s, r) = (self.op(o, 2), self.op(o, 3), self.op(o, 4), self.op(o, 5));
            self.env[o] = [
                1.0 / (a.max(0.0005) * sr),
                1.0 - (-4.0 / (d.max(0.001) * sr)).exp(),
                s.clamp(0.0, 1.0),
                1.0 - (-4.0 / (r.max(0.001) * sr)).exp(),
            ];
        }
        for i in 0..self.voices.len() {
            if self.voices[i].stage.iter().any(|s| *s != Stage::Idle) {
                self.voice_params(i);
            }
        }
    }

    /// 1 声の増分・振幅・変調の深さ (エイリアシングを避ける量に抑える)
    fn voice_params(&mut self, i: usize) {
        let (mods, _) = ALGOS[self.algo];
        let lim = MAX_FREQ * self.sr;
        let v = &self.voices[i];
        let f: [f32; 4] =
            std::array::from_fn(|o| v.freq * self.vib * self.op(o, 0).clamp(0.0, 64.0));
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
        let fb = self.p[0].clamp(0.0, 1.0) * ((lim - f[0]) / lim).clamp(0.0, 1.0).powi(2);
        let sr = self.sr;
        let v = &mut self.voices[i];
        v.inc = f.map(|x| x / sr);
        v.amp = amp;
        v.depth = depth;
        v.fb_amt = fb * 0.5;
    }
}

impl Instrument for Fm {
    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, _: bool, _: u32, _: u32) {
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
        v.id = id;
        v.age = self.age;
        v.freq = 440.0 * ((m - 69.0) / 12.0).exp2();
        v.vel = vel.clamp(0.0, 1.0);
        // 奪った声は今の包絡の値から立ち上げる (クリックを避ける)。位相は 0 から
        v.phase = [0.0; 4];
        v.fb = [0.0; 2];
        v.stage = [Stage::Attack; 4];
        self.voice_params(i);
    }

    fn note_off(&mut self, id: u32) {
        for v in self.voices.iter_mut().filter(|v| v.id == id) {
            for s in v.stage.iter_mut().filter(|s| **s != Stage::Idle) {
                *s = Stage::Release;
            }
        }
    }

    fn set(&mut self, index: usize, v: f32) {
        // 数値のパラメータだけが来る (algo・voices は整数なので来ない)
        if (1..PARAMS.len()).contains(&index) && index != 2 {
            self.p[index - 1] = v;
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
    }

    fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        l.fill(0.0);
        let (mods, car) = ALGOS[self.algo];
        let gain = 0.5 / (car.count_ones() as f32).sqrt();
        let env = self.env;
        for v in &mut self.voices {
            if v.stage.iter().all(|s| *s == Stage::Idle) {
                continue;
            }
            for y in l.iter_mut() {
                let mut out = [0f32; 4];
                let mut sum = 0.0;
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
                    out[o] = (std::f32::consts::TAU * ph).sin() * *e * v.amp[o];
                    v.phase[o] = (v.phase[o] + v.inc[o]).fract();
                    if car & (1 << o) != 0 {
                        sum += out[o];
                    }
                }
                v.fb = [out[0], v.fb[0]];
                *y += sum * gain;
            }
            // キャリアが全部止まったら、モジュレータも止める (声を空ける)
            if (0..4).all(|o| car & (1 << o) == 0 || v.stage[o] == Stage::Idle) {
                v.stage = [Stage::Idle; 4];
                v.env = [0.0; 4];
            }
        }
        r.copy_from_slice(l);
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

    /// `block` ごとに描く (制御ブロック 32 の境目とイベントの位置で区切る)。ノートは 0 で on、`off` で off
    fn run(inst: &mut dyn Instrument, n: usize, block: usize, midi: f32, off: usize) -> Vec<f32> {
        let mut out = vec![0.0; n];
        let mut f = 0;
        while f < n {
            if f % 32 == 0 {
                inst.control(&ctx(f));
            }
            if f == 0 {
                inst.note_on(1, Some(midi), 0.9, false, off as u32, 0);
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
            assert_eq!(l, r);
            out[f..end].copy_from_slice(&l);
            f = end;
        }
        out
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
}
