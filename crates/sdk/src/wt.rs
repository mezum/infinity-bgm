//! ウェーブテーブルの表の補助 (docs/osc_plugin.md 5 章、O19・O20)。表を作る ([`Table::from_harmonics`]・[`Table::from_cycles`])・
//! 読む ([`Table::read`])・表からシンセの差し込み口に差せるオシレータのノードを作る ([`TableOsc`])。
//! ゲストの中で完結する (本体に新しい口は無い)。組み込みの `wavetable` もこの補助で作る。
//!
//! 表の持ち方 (帯域制限のミップマップ):
//! - 段 j (0〜[`LEVELS`] − 1) は倍音 `HARMONICS >> j` 本まで。1 周期の長さは倍音の 16 倍 (32〜2048 サンプル。段 0〜2 は 2048 で
//!   倍音の 2〜8 倍、段 0 は倍音 1023 本)。長さが倍音の 4 倍・8 倍では、3 次の補間の像 (表の長さ × 基音 − 倍音 の高さ) が内側のレートで
//!   折り返して C6〜G7 で −66〜−76 dB になった (16 倍で −88 dB 以下。docs/osc_plugin.md 7.1 の段 4 の記録)。
//!   段 0〜2 を使うのは低い音で、像になる上の方の倍音は聞こえない高さにある。
//! - 読むときは「いちばん高い倍音 × 増分 ≤ 0.5」(内側のレートのナイキスト) を満たす段 a と、その次の段 (倍音が半分) を、
//!   増分の対数で混ぜる。段の境目で音色が跳ばず、ナイキストを超える倍音は使わない。
//! - フレーム (表の位置を動かしたときに移り変わる 1 周期) は、段 0 の 1 周期のピークを 1 に揃える (位置で音量が大きく跳ねない)。直流は持たない。
//! - 1 周期の中は 4 点の 3 次 (Hermite)、フレームの間は直線で補間する。
//! - 大きさ: 1 フレームの全部の段で 10273 個の f32 (約 40 KiB)。64 フレームで約 2.5 MiB (2,629,888 バイト)。

use crate::{
    BlockEvent, Channels, Count, MAX_UNISON, Node, NodeIo, NodeKind, Param, ParamDesc, ParamMap,
    PortDesc, PortType,
};
use std::f64::consts::TAU;
use std::sync::{Arc, Mutex, OnceLock};

/// 組み込みの表のフレームの数 (O19)。第三者の表は 1 以上なら何枚でもよい
pub const FRAMES: usize = 64;
/// いちばん多い倍音の本数 (段 0)
pub const HARMONICS: usize = 1024;
/// 段の数 (倍音 1024・512・…・1 本)
pub const LEVELS: usize = 11;
/// オシレータの内側のレートの倍率 (差し込んだら常に 4 倍。O14)
pub const OVERSAMPLE: usize = 4;

/// 段 j の 1 周期の長さ
fn level_len(j: usize) -> usize {
    (16 * (HARMONICS >> j)).clamp(32, 2048)
}

/// 帯域制限した表 (フレーム × 段 × 1 周期)
pub struct Table {
    frames: usize,
    /// 段ごとの (1 周期の長さ, フレームの並び。1 フレームは前に 1・後ろに 2 の写しを付けた 長さ + 3 個)
    levels: Vec<(usize, Vec<f32>)>,
}

impl Table {
    /// 倍音から作る。`f(フレーム, h)` が h に倍音 1〜[`HARMONICS`] 本目の (振幅, 位相) を書く (h\[k − 1\] = k 本目。
    /// 波形は Σ 振幅 · sin(2π k t + 位相)。書かない所は 0)
    pub fn from_harmonics(frames: usize, mut f: impl FnMut(usize, &mut [(f32, f32)])) -> Table {
        let frames = frames.max(1);
        let mut t = Table {
            frames,
            levels: (0..LEVELS)
                .map(|j| (level_len(j), vec![0.0; frames * (level_len(j) + 3)]))
                .collect(),
        };
        let mut h = vec![(0.0, 0.0); HARMONICS];
        let (mut re, mut im) = (vec![0.0; 2048], vec![0.0; 2048]);
        for fr in 0..frames {
            h.fill((0.0, 0.0));
            f(fr, &mut h);
            let mut scale = 1.0;
            for (j, level) in t.levels.iter_mut().enumerate() {
                let len = level_len(j);
                let (re, im) = (&mut re[..len], &mut im[..len]);
                re.fill(0.0);
                im.fill(0.0);
                for k in 1..=(HARMONICS >> j).min(len / 2 - 1) {
                    let (a, p) = h[k - 1];
                    re[k] = a as f64 * (p as f64).cos();
                    im[k] = a as f64 * (p as f64).sin();
                }
                // Σ a e^{iφ} e^{i 2π k n / len} の虚部 = Σ a sin(2π k n / len + φ)
                fft(re, im, true);
                if j == 0 {
                    let peak = im.iter().fold(0.0f64, |m, x| m.max(x.abs()));
                    if peak > 1e-12 {
                        scale = 1.0 / peak;
                    }
                }
                let d = &mut level.1[fr * (len + 3)..(fr + 1) * (len + 3)];
                for (n, y) in d.iter_mut().enumerate() {
                    *y = (im[(n + len - 1) % len] * scale) as f32;
                }
            }
        }
        t
    }

    /// 1 周期の波形から作る。`f(フレーム, y)` が y (長さ `len`、2 の冪) に 1 周期を書く。FFT で倍音に分けてから [`from_harmonics`](Self::from_harmonics) と同じ道で作る
    /// (`len / 2` 本より上の倍音は無いものとする。角や段差のある波形は `len` を大きくすると表の中の折り返しが減る。16384 で −80 dB 程度)
    pub fn from_cycles(frames: usize, len: usize, mut f: impl FnMut(usize, &mut [f32])) -> Table {
        assert!(
            len.is_power_of_two() && len >= 4,
            "1 周期の長さは 4 以上の 2 の冪"
        );
        let mut y = vec![0.0f32; len];
        let (mut re, mut im) = (vec![0.0; len], vec![0.0; len]);
        Table::from_harmonics(frames, |fr, h| {
            y.fill(0.0);
            f(fr, &mut y);
            for (r, x) in re.iter_mut().zip(&y) {
                *r = *x as f64;
            }
            im.fill(0.0);
            fft(&mut re, &mut im, false);
            // x = a sin(2π k t + φ) の X_k = len · a e^{iφ} / (2i) なので a e^{iφ} = 2i X_k / len
            let n = len as f64;
            for k in 1..=HARMONICS.min(len / 2 - 1) {
                let (zr, zi) = (-2.0 * im[k] / n, 2.0 * re[k] / n);
                h[k - 1] = (zr.hypot(zi) as f32, zi.atan2(zr) as f32);
            }
        })
    }

    pub fn frames(&self) -> usize {
        self.frames
    }

    /// 位置 `position` (0〜1)・位相 `phase` (周期)・増分 `inc` (周期 / サンプル) の 1 サンプル
    pub fn read(&self, position: f32, phase: f32, inc: f32) -> f32 {
        let f = position.clamp(0.0, 1.0) * (self.frames - 1) as f32;
        let i0 = (f as usize).min(self.frames - 1);
        let (i1, t) = ((i0 + 1).min(self.frames - 1), f - i0 as f32);
        // g = log2(HARMONICS / h)、h = 0.5 / inc (使ってよい倍音の本数)
        let g = (2.0 * HARMONICS as f32 * inc.abs()).max(1e-9).log2();
        let a = (g.ceil().max(0.0) as usize).min(LEVELS - 1);
        let wa = (a as f32 - g).clamp(0.0, 1.0);
        let b = (a + 1).min(LEVELS - 1);
        let phase = phase - phase.floor();
        let at = |j: usize| {
            let x = self.cycle(j, i0, phase);
            if t > 0.0 {
                x + (self.cycle(j, i1, phase) - x) * t
            } else {
                x
            }
        };
        let x = at(a);
        if wa < 1.0 {
            at(b) + (x - at(b)) * wa
        } else {
            x
        }
    }

    fn cycle(&self, j: usize, fr: usize, phase: f32) -> f32 {
        let (len, d) = &self.levels[j];
        let x = phase * *len as f32;
        let i = (x as usize).min(len - 1);
        let t = x - i as f32;
        let p = &d[fr * (len + 3) + i..fr * (len + 3) + i + 4];
        let c1 = 0.5 * (p[2] - p[0]);
        let c2 = p[0] - 2.5 * p[1] + 2.0 * p[2] - 0.5 * p[3];
        let c3 = 0.5 * (p[3] - p[0]) + 1.5 * (p[1] - p[2]);
        ((c3 * t + c2) * t + c1) * t + p[1]
    }
}

/// 基数 2 の FFT (長さは 2 の冪)。`inverse` なら e^{+i…} で、1 / 長さ は掛けない
pub fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2;
    while len <= n {
        let w = sign * TAU / len as f64;
        for k in 0..len / 2 {
            let (c, si) = ((w * k as f64).cos(), (w * k as f64).sin());
            for s in (0..n).step_by(len) {
                let (a, b) = (s + k, s + k + len / 2);
                let (xr, xi) = (re[b] * c - im[b] * si, re[b] * si + im[b] * c);
                (re[b], im[b]) = (re[a] - xr, im[a] - xi);
                re[a] += xr;
                im[a] += xi;
            }
        }
        len <<= 1;
    }
}

/// シンセと同じ乱数 (xorshift32 → −1〜1)
fn rand(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    (*s as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// 声の始まりのユニゾンごとの初期位相 (組み込みのシンセと同じ式: 2 本以上なら種の系列から 0〜1 を引く。1 本なら 0)
pub fn start_phases(seed: u32, unison: usize) -> [f32; MAX_UNISON] {
    let (mut ph, mut s) = ([0.0; MAX_UNISON], seed);
    if unison > 1 {
        for x in ph.iter_mut().take(unison) {
            *x = rand(&mut s) * 0.5 + 0.5;
        }
    }
    ph
}

/// 表の作り方 (起動後に初めて使うときに 1 度だけ呼ぶ)
pub type Build = fn() -> Table;

/// 表の並びから作る、シンセの差し込み口 (`osc`・`osc2`・`sub`) に差せるオシレータのノード (docs/osc_plugin.md 2.3 の口)。
/// 第三者は表を書いて `static` に置き、`Registry::add_node` するだけでよい:
///
/// ```ignore
/// static ORGAN: TableOsc = TableOsc::new("me/pk/organ", &[("organ", organ)]);
/// fn organ() -> Table { Table::from_harmonics(FRAMES, |f, h| { /* … */ }) }
/// ```
///
/// - パラメータ: `table` (表の名前。既定は先頭)・`position` (0〜1)・`fm` (FM の入力に掛ける倍率。既定 0 = FM しない。シンセの `fm_index` の
///   既定は 1 なので、差しただけで FM が掛からないように)・`voices`・`lanes` (bundle がつなぐ相手から入れる)。`position`・`fm` はオートメーションできる。
/// - 入力: `notes`・`on`・`inc`・`base`・`fm`・`gain`・`mod1` (`osc1` の変調。`position` に足す)。出力: `audio` (声 × 4 本)。
/// - 位置は 5 ms で均す (オートメーション・変調の段差でクリックが出ないように)。声の始まりでは均さずに置く。
/// - FM: 基音の増分で回るサインで位相を変調する (深さは 入力 `fm` × パラメータ `fm`、ラジアン)。`on` が 0 の間は状態を進めない。
/// - 表は使う表だけ、そのノードの種類で 1 度作り、全部の声・全部のインスタンスで共有する
///   (WASM の 1 インスタンスはメモリが別なので、WASM で読んだプラグインではノードごとに作る)。
pub struct TableOsc {
    name: &'static str,
    tables: &'static [(&'static str, Build)],
    desc: OnceLock<Vec<ParamDesc>>,
    built: Mutex<Vec<Option<Arc<Table>>>>,
}

const fn port(name: &'static str, channels: Channels, count: &'static str) -> PortDesc {
    PortDesc {
        name,
        ty: PortType::Value { channels },
        count: Count::Param(count),
        required: false,
    }
}

const INPUTS: &[PortDesc] = &[
    PortDesc {
        name: "notes",
        ty: PortType::Events,
        count: Count::Param("voices"),
        required: false,
    },
    port("on", Channels::Mono, "voices"),
    port("inc", Channels::Mono, "lanes"),
    port("base", Channels::Mono, "voices"),
    port("fm", Channels::Mono, "voices"),
    port("gain", Channels::Stereo, "lanes"),
    port("mod1", Channels::Mono, "voices"),
];
const OUTPUTS: &[PortDesc] = &[port("audio", Channels::Stereo, "voices*4")];

impl TableOsc {
    pub const fn new(name: &'static str, tables: &'static [(&'static str, Build)]) -> TableOsc {
        TableOsc {
            name,
            tables,
            desc: OnceLock::new(),
            built: Mutex::new(Vec::new()),
        }
    }

    /// i 番目の表 (初めてなら作る)
    pub fn table(&self, i: usize) -> Arc<Table> {
        let mut b = self.built.lock().unwrap_or_else(|e| e.into_inner());
        if b.len() < self.tables.len() {
            b.resize(self.tables.len(), None);
        }
        b[i].get_or_insert_with(|| Arc::new((self.tables[i].1)()))
            .clone()
    }
}

impl NodeKind for TableOsc {
    fn name(&self) -> &str {
        self.name
    }
    fn params(&self) -> &[ParamDesc] {
        self.desc.get_or_init(|| {
            let names: Vec<&'static str> = self.tables.iter().map(|t| t.0).collect();
            let names: &'static [&'static str] = Box::leak(names.into_boxed_slice());
            vec![
                ParamDesc {
                    name: "table",
                    default: Param::Choice(names.first().copied().unwrap_or(""), names),
                },
                ParamDesc {
                    name: "position",
                    default: Param::Num(0.0),
                },
                ParamDesc {
                    name: "fm",
                    default: Param::Num(0.0),
                },
                ParamDesc {
                    name: "voices",
                    default: Param::Int(1),
                },
                ParamDesc {
                    name: "lanes",
                    default: Param::Int(1),
                },
            ]
        })
    }
    fn inputs(&self) -> &[PortDesc] {
        INPUTS
    }
    fn outputs(&self) -> &[PortDesc] {
        OUTPUTS
    }
    fn create(&self, p: &ParamMap, sr: f32, _: u32) -> Result<Box<dyn Node>, String> {
        let name = p.text("table")?;
        let i = self
            .tables
            .iter()
            .position(|t| t.0 == name)
            .ok_or_else(|| format!("{}: 表 '{name}' はありません", self.name))?;
        let (v, l) = (p.int("voices")?, p.int("lanes")?);
        if v < 1 || l % v != 0 || !(1..=MAX_UNISON as i64).contains(&(l / v)) {
            return Err(format!(
                "{}: lanes ({l}) は voices ({v}) の 1〜{MAX_UNISON} 倍にしてください",
                self.name
            ));
        }
        let (v, l) = (v as usize, l as usize);
        Ok(Box::new(TableNode {
            table: self.table(i),
            voices: v,
            u: l / v,
            pos: p.num("position")?,
            fm: p.num("fm")?,
            sm: vec![0.0; v],
            fresh: vec![true; v],
            ph: vec![0.0; l],
            mph: vec![0.0; v],
            c: 1.0 - (-1.0 / (0.005 * sr * OVERSAMPLE as f32)).exp(),
        }))
    }
}

struct TableNode {
    table: Arc<Table>,
    voices: usize,
    /// ユニゾンの本数
    u: usize,
    /// パラメータ `position`・`fm`
    pos: f32,
    fm: f32,
    /// 声ごとの均した位置・声の始まり (次に鳴るとき均さずに置く)・FM のサインの位相
    sm: Vec<f32>,
    fresh: Vec<bool>,
    mph: Vec<f32>,
    /// ユニゾンごとの位相
    ph: Vec<f32>,
    /// 位置を均す係数 (内側のサンプルごと)
    c: f32,
}

impl Node for TableNode {
    fn set(&mut self, index: usize, v: f32) {
        match index {
            1 => self.pos = v,
            2 => self.fm = v,
            _ => {}
        }
    }
    fn run(&mut self, io: &mut NodeIo, ev: &[(u32, BlockEvent)]) {
        let (v, u) = (self.voices, self.u);
        let l = v * u;
        let (on, inc, base, fm, gain, m1) = (0, v, v + l, 2 * v + l, 3 * v + l, 3 * v + 3 * l);
        let (mut k, mut j) = (0, vec![0; v]);
        for s in 0..io.n {
            while let Some(&(at, e)) = ev.get(k)
                && at as usize <= s
            {
                if let BlockEvent::Set(i, x) = e {
                    self.set(i as usize, x);
                }
                k += 1;
            }
            for vi in 0..v {
                while let Some(&(at, e)) = io.ev_in[vi].get(j[vi])
                    && at as usize <= s
                {
                    if let BlockEvent::NoteOn {
                        id, legato: false, ..
                    } = e
                    {
                        let ph = start_phases(id, u);
                        self.ph[vi * u..(vi + 1) * u].copy_from_slice(&ph[..u]);
                        self.mph[vi] = 0.0;
                        self.fresh[vi] = true;
                    }
                    j[vi] += 1;
                }
                let out = (vi * OVERSAMPLE) * 2;
                if io.ins[on + vi][s] == 0.0 {
                    for o in &mut io.outs[out..out + 2 * OVERSAMPLE] {
                        o[s] = 0.0;
                    }
                    continue;
                }
                let target = (self.pos + io.ins[m1 + vi][s]).clamp(0.0, 1.0);
                if self.fresh[vi] {
                    (self.sm[vi], self.fresh[vi]) = (target, false);
                }
                let (b, depth) = (io.ins[base + vi][s], io.ins[fm + vi][s] * self.fm);
                for p in 0..OVERSAMPLE {
                    self.sm[vi] += (target - self.sm[vi]) * self.c;
                    let x = if depth != 0.0 {
                        depth * (std::f32::consts::TAU * self.mph[vi]).sin() / std::f32::consts::TAU
                    } else {
                        0.0
                    };
                    self.mph[vi] = (self.mph[vi] + b).fract();
                    let (mut yl, mut yr) = (0.0, 0.0);
                    for i in vi * u..(vi + 1) * u {
                        let d = io.ins[inc + i][s];
                        let y = self.table.read(self.sm[vi], self.ph[i] + x, d);
                        self.ph[i] += d;
                        if self.ph[i] >= 1.0 {
                            self.ph[i] -= 1.0;
                        }
                        yl += y * io.ins[gain + 2 * i][s];
                        yr += y * io.ins[gain + 2 * i + 1][s];
                    }
                    io.outs[out + 2 * p][s] = yl;
                    io.outs[out + 2 * p + 1][s] = yr;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FFT の往復と、倍音から作った表が sin を読めること・ピークが 1 に揃うこと・直流が無いこと
    #[test]
    fn table_basics() {
        let (mut re, mut im) = (vec![0.0; 16], vec![0.0; 16]);
        re[3] = 1.0;
        fft(&mut re, &mut im, false);
        fft(&mut re, &mut im, true);
        assert!((re[3] / 16.0 - 1.0).abs() < 1e-12 && re[2].abs() < 1e-12);
        let t = Table::from_harmonics(2, |f, h| h[0] = (if f == 0 { 1.0 } else { 3.0 }, 0.0));
        for i in 0..100 {
            let ph = i as f32 / 100.0;
            for pos in [0.0, 1.0] {
                let y = t.read(pos, ph, 0.001);
                assert!(
                    (y - (ph * std::f32::consts::TAU).sin()).abs() < 1e-3,
                    "{pos} {ph} {y}"
                );
            }
        }
        // 波形から: 方形波 (直流を足しても消える)
        let t = Table::from_cycles(1, 4096, |_, y| {
            for (n, y) in y.iter_mut().enumerate() {
                *y = if n < 2048 { 1.5 } else { -0.5 };
            }
        });
        let m: f32 = (0..1000)
            .map(|i| t.read(0.0, i as f32 / 1000.0, 0.0001))
            .sum::<f32>()
            / 1000.0;
        assert!(m.abs() < 1e-3, "直流 {m}");
    }
}
