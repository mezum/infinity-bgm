//! レンダラ: `Score` → 48 kHz ステレオ f32 PCM (インターリーブ) + DJ 用メタデータ。
//!
//! [`Renderer::render_block`] を繰り返し呼ぶとインクリメンタルにレンダリングできる。
//! 中断は呼ぶのをやめる (drop する) だけ、スロットリングは呼び出し側がブロック間で sleep する。
//! 制御レート処理 (オートメーション・係数更新) は絶対サンプル位置の 32 サンプル境界で行うので、
//! ブロックサイズに関係なく同じ譜面からは同じ PCM が出る。

use crate::fx::{BandLimit, Fx, FxSpec, Limiter, ScBuf};
use crate::score::{
    Curve, KeyChange, Placement, Pos, ResolvedChord, Root, Scale, Score, SectionKind, Token,
    Transform, degree_to_midi,
};
use crate::synth::Inst;
use ibgm_sdk::Source;

pub const SAMPLE_RATE: u32 = 48_000;

/// 非正規化数を 0 に落とすか (既定 true。`bench --no-ftz` で比べるときだけ false にする)
pub static FLUSH_DENORMALS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

/// 非正規化数のガード: 生きている間、このスレッドの x86-64 の MXCSR に FTZ (flush-to-zero) と
/// DAZ (denormals-are-zero) を立て、drop で元に戻す。
///
/// リバーブのコム / オールパス、biquad、SVF、ディレイの帰還などは入力が無音になると状態が指数的に減衰して
/// 非正規化数に落ち、丸めでそこに張り付く (最小の非正規化数 × 0.84 は丸めで同じ値に戻る)。x86 は非正規化数の
/// 演算をマイクロコードで処理するので 1 演算あたり数十〜百倍遅くなる。曲の途中で鳴らなくなったトラックの
/// リバーブは以後ずっとこの状態になる。Apple Silicon (aarch64) は非正規化数をハードウェアで全速に処理するので
/// 何もしない (FPCR.FZ を立てると Mac の出力が変わるだけで速くならない)。
///
/// MXCSR はスレッドごとなので、レンダリング ([`Renderer::render_block`]) と DJ のミキサー (`dj::Dj::process`)
/// の入口で毎回立てる (呼び出し側のスレッドの設定を汚さない)。出力が変わるのは非正規化数 (|x| < 1.2e-38、
/// -758 dBFS) になる値だけで、聞こえる差は無い。同じ機械・同じ設定なら決定的なまま。
pub struct FtzGuard {
    #[cfg(target_arch = "x86_64")]
    saved: Option<u32>,
}

impl FtzGuard {
    #[allow(clippy::new_without_default)]
    pub fn new() -> FtzGuard {
        #[cfg(target_arch = "x86_64")]
        {
            use std::sync::atomic::Ordering::Relaxed;
            if !FLUSH_DENORMALS.load(Relaxed) {
                return FtzGuard { saved: None };
            }
            let saved = mxcsr::get();
            // bit 15 = FTZ, bit 6 = DAZ
            mxcsr::set(saved | 0x8040);
            FtzGuard { saved: Some(saved) }
        }
        #[cfg(not(target_arch = "x86_64"))]
        FtzGuard {}
    }
}

impl Drop for FtzGuard {
    fn drop(&mut self) {
        #[cfg(target_arch = "x86_64")]
        if let Some(s) = self.saved {
            mxcsr::set(s);
        }
    }
}

/// `_mm_getcsr` / `_mm_setcsr` は非推奨 (Rust は既定の浮動小数点環境を前提にする) なので inline asm で読み書きする。
/// FTZ / DAZ が変えるのは非正規化数の扱いだけで、コンパイル時の定数畳み込みとの差も非正規化数に限られる
#[cfg(target_arch = "x86_64")]
mod mxcsr {
    use std::arch::asm;
    pub fn get() -> u32 {
        let mut v = 0u32;
        unsafe { asm!("stmxcsr [{}]", in(reg) &mut v, options(nostack, preserves_flags)) };
        v
    }
    pub fn set(v: u32) {
        unsafe { asm!("ldmxcsr [{}]", in(reg) &v, options(nostack, readonly, preserves_flags)) };
    }
}
/// 制御レートの間隔 (サンプル)
pub(crate) const CTRL: usize = ibgm_sdk::CTRL;

/// 制御レートで音源・エフェクトに渡す状態 (プラグインと同じ型)
#[doc(hidden)] // DJ のミキサー (ibgm-player) 用
pub use ibgm_sdk::Ctx;

// ---------------------------------------------------------------------------
// メタデータ
// ---------------------------------------------------------------------------

/// DJ ミキサー向けのタイミング情報。位置は全てサンプル (フレーム) 単位。
#[derive(Debug, Clone, PartialEq)]
pub struct RenderMeta {
    pub sample_rate: u32,
    pub total_frames: u64,
    /// 各小節の開始位置。`bars[i]` が i+1 小節目、末尾要素は曲の終端 (len = 小節数 + 1)
    pub bars: Vec<u64>,
    /// 各拍 (4 分音符) の開始位置。曲頭から 4 分音符間隔
    pub beats: Vec<u64>,
    pub sections: Vec<SectionMark>,
    /// テンポ変化点 (先頭は 0)
    pub tempo: Vec<TempoMark>,
    /// キー変化点 (先頭は 0)
    pub keys: Vec<KeyMark>,
    /// 明るさ (譜面のメタ情報。表示用)
    pub mood: Option<crate::score::MoodInfo>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SectionMark {
    pub kind: SectionKind,
    pub name: String,
    /// 開始小節 (1 始まり) と小節数
    pub bar: u32,
    pub bars: u32,
    pub start: u64,
    pub end: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoMark {
    pub frame: u64,
    pub bpm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyMark {
    pub frame: u64,
    pub root: Root,
    pub scale: Scale,
}

impl RenderMeta {
    fn last_at<T>(v: &[T], frame: u64, f: impl Fn(&T) -> u64) -> usize {
        v.partition_point(|x| f(x) <= frame).saturating_sub(1)
    }
    pub fn bpm_at(&self, frame: u64) -> f64 {
        self.tempo[Self::last_at(&self.tempo, frame, |t| t.frame)].bpm
    }
    pub fn key_at(&self, frame: u64) -> &KeyMark {
        &self.keys[Self::last_at(&self.keys, frame, |k| k.frame)]
    }
    /// その位置を含む小節番号 (1 始まり)
    pub fn bar_at(&self, frame: u64) -> u32 {
        Self::last_at(&self.bars[..self.bars.len() - 1], frame, |&b| b) as u32 + 1
    }
}

// ---------------------------------------------------------------------------
// 時間軸
// ---------------------------------------------------------------------------

/// 小節・拍 ⇔ 拍 (曲頭からの 4 分音符数) ⇔ 秒 ⇔ サンプル の変換
struct Timeline {
    bar_start: Vec<f64>,
    /// (拍, bpm, その拍の秒)
    tempo: Vec<(f64, f64, f64)>,
}

impl Timeline {
    fn new(score: &Score) -> Result<Timeline, String> {
        let mut bar_start = Vec::with_capacity(score.bars as usize + 1);
        let mut b = 0.0;
        let mut mi = 0;
        for bar in 1..=score.bars {
            if mi + 1 < score.meter.len() && score.meter[mi + 1].at == bar {
                mi += 1;
            }
            bar_start.push(b);
            b += score.meter[mi].sig.beats();
        }
        bar_start.push(b);
        let mut tl = Timeline {
            bar_start,
            tempo: vec![],
        };
        for (i, t) in score.tempo.iter().enumerate() {
            let beat = tl.beat(t.at).map_err(|e| format!("tempo[{i}]: {e}"))?;
            let sec = match tl.tempo.last() {
                Some(&(b0, bpm0, s0)) => s0 + (beat - b0) * 60.0 / bpm0,
                None => 0.0,
            };
            tl.tempo.push((beat, t.bpm, sec));
        }
        Ok(tl)
    }

    fn beat(&self, p: Pos) -> Result<f64, String> {
        let bars = self.bar_start.len() - 1;
        let i = p.bar as usize - 1;
        if i > bars || (i == bars && p.beat != 1.0) {
            return Err(format!("位置 {p} は曲の長さ ({bars} 小節) を超えています"));
        }
        let len = if i < bars {
            self.bar_start[i + 1] - self.bar_start[i]
        } else {
            0.0
        };
        if p.beat - 1.0 >= len.max(1e-9) && i < bars {
            return Err(format!("位置 {p}: この小節は {len} 拍しかありません"));
        }
        Ok(self.bar_start[i] + p.beat - 1.0)
    }

    fn sec(&self, beat: f64) -> f64 {
        let i = self
            .tempo
            .partition_point(|t| t.0 <= beat)
            .saturating_sub(1);
        let (b0, bpm, s0) = self.tempo[i];
        s0 + (beat - b0) * 60.0 / bpm
    }

    fn frame(&self, beat: f64) -> u64 {
        (self.sec(beat.max(0.0)) * SAMPLE_RATE as f64).round() as u64
    }

    /// サンプル位置 → (拍, bpm)
    fn at_frame(&self, frame: u64) -> (f64, f64) {
        let sec = frame as f64 / SAMPLE_RATE as f64;
        let i = self.tempo.partition_point(|t| t.2 <= sec).saturating_sub(1);
        let (b0, bpm, s0) = self.tempo[i];
        (b0 + (sec - s0) * bpm / 60.0, bpm)
    }
}

// ---------------------------------------------------------------------------
// イベントとオートメーション
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
enum Ev {
    On {
        id: u32,
        midi: Option<f32>,
        vel: f32,
        legato: bool,
        len: u32,
        /// 音源の preroll で拍より早めたサンプル数 (frame は早めた後の位置)
        pre: u32,
    },
    Off {
        id: u32,
    },
}

#[derive(Debug, Clone, Copy)]
struct Event {
    frame: u64,
    ev: Ev,
}

#[derive(Debug, Clone, PartialEq)]
enum Target {
    Volume,
    Pan,
    /// fx の前の入力ゲイン (0〜1)。0 で直接音だけ止まり、リバーブ・ディレイの余韻は残る
    Input,
    Inst(String),
    Fx(usize, String),
}

struct Lane {
    param: String,
    target: Target,
    /// (サンプル位置, 値, 次の点まで指数補間するか)
    pts: Vec<(u64, f32, bool)>,
    i: usize,
}

impl Lane {
    fn value(&mut self, pos: u64) -> Option<f32> {
        let p = &self.pts;
        if pos < p[0].0 {
            return None; // 最初の点より前は譜面の既定値のまま
        }
        while self.i + 1 < p.len() && p[self.i + 1].0 <= pos {
            self.i += 1;
        }
        let (f0, v0, exp) = p[self.i];
        let Some(&(f1, v1, _)) = p.get(self.i + 1) else {
            return Some(v0);
        };
        let x = (pos - f0) as f32 / (f1 - f0) as f32;
        Some(if exp {
            v0 * (v1 / v0).powf(x)
        } else {
            v0 + (v1 - v0) * x
        })
    }
}

/// "volume" / "pan" / "input" / "fx.<種類か番号>.<名前>" / それ以外は音源のプロパティ
fn parse_target(param: &str, fx: &[FxSpec], inst: Option<&mut Inst>) -> Result<Target, String> {
    match param {
        "volume" => return Ok(Target::Volume),
        "pan" if inst.is_some() => return Ok(Target::Pan),
        "input" if inst.is_some() => return Ok(Target::Input),
        _ => {}
    }
    if let Some(rest) = param.strip_prefix("fx.") {
        let (sel, name) = rest.split_once('.').ok_or_else(|| {
            format!("param '{param}': fx.<種類|番号>.<名前> の形で書いてください")
        })?;
        let idx =
            fx_index(fx, sel).ok_or_else(|| format!("param '{param}': fx '{sel}' がありません"))?;
        if !fx[idx].clone().set(name, 0.0) {
            return Err(format!(
                "param '{param}': {} に数値プロパティ '{name}' はありません",
                fx[idx].name()
            ));
        }
        return Ok(Target::Fx(idx, name.to_string()));
    }
    // 名前の検証のため値を書き換える (呼び出し側は検証後に音源を作り直す)
    if inst.is_some_and(|i| i.set(param, 0.0)) {
        Ok(Target::Inst(param.to_string()))
    } else {
        Err(format!(
            "param '{param}': オートメーションできないプロパティです"
        ))
    }
}

/// オートメーションの fx 指定 → チェーン内の位置。
/// `3` = 0 始まりの位置、`eq` = 最初の eq、`eq2` = 2 つめの eq (1 始まり)
fn fx_index(fx: &[FxSpec], sel: &str) -> Option<usize> {
    if let Ok(i) = sel.parse::<usize>() {
        return (i < fx.len()).then_some(i);
    }
    let digits = sel.len() - sel.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (name, nth) = match sel.split_at(sel.len() - digits) {
        (n, "") => (n, 1),
        (n, k) => (n, k.parse::<usize>().ok().filter(|&k| k >= 1)?),
    };
    fx.iter()
        .enumerate()
        .filter(|(_, f)| f.name() == name)
        .nth(nth - 1)
        .map(|(i, _)| i)
}

/// トラック 1 本分の実行時状態
struct TrackRt {
    inst: Inst,
    fx: Vec<Fx>,
    events: Vec<Event>,
    ei: usize,
    lanes: Vec<Lane>,
    volume: f32,
    pan: f32,
    gl: f32,
    gr: f32,
    /// fx の前の入力ゲイン (目標値と、~5ms で追従する現在値)
    input: f32,
    gi: f32,
}

/// 譜面を解決した結果の時間軸情報
struct Resolved<'a> {
    score: &'a Score,
    tl: Timeline,
    keys: Vec<(f64, i32, Scale)>,
    chords: Vec<(f64, ResolvedChord)>,
}

impl Resolved<'_> {
    fn at<T>(v: &[(f64, T)], beat: f64) -> Option<&T> {
        let i = v.partition_point(|x| x.0 <= beat);
        if i == 0 { None } else { Some(&v[i - 1].1) }
    }

    fn key(&self, beat: f64) -> (i32, Scale) {
        let i = self.keys.partition_point(|k| k.0 <= beat).saturating_sub(1);
        (self.keys[i].1, self.keys[i].2)
    }

    /// ノート clip の配置 → ノートオン / オフ
    fn events(&self, ps: &[Placement], total: u64, path: &str) -> Result<Vec<Event>, String> {
        struct N {
            start: f64,
            dur: f64,
            midis: Vec<Option<f32>>,
            vel: f32,
            tie: bool,
            legato: bool,
        }
        let mut evs = vec![];
        let mut id = 0u32;
        for (pi, p) in ps.iter().enumerate() {
            let clip = &self.score.clips[&p.clip];
            let Some(seq) = &clip.notes else { continue };
            let at = self
                .tl
                .beat(p.at)
                .map_err(|e| format!("{path}.clips[{pi}]: {e}"))?;
            let tf = Transform {
                transpose: p.transpose,
                octave: p.octave,
                follow: p.follow,
            };
            for k in 0..p.loops {
                let mut b = at + k as f64 * clip.body_len() - clip.pickup;
                let mut notes: Vec<N> = vec![];
                for t in &seq.0 {
                    match t {
                        Token::Bar => {}
                        Token::Rest { dur } => b += dur,
                        Token::Note {
                            pitches,
                            dur,
                            vel,
                            tie,
                        } => {
                            let (root, scale) = self.key(b);
                            let chord = Self::at(&self.chords, b);
                            let midis = pitches
                                .iter()
                                .map(|&pt| match pt {
                                    crate::score::Pitch::Hit => None,
                                    _ => Some(degree_to_midi(pt, root, scale, chord, tf) as f32),
                                })
                                .collect();
                            let n = N {
                                start: b,
                                dur: *dur,
                                midis,
                                vel: vel.unwrap_or(crate::score::DEFAULT_VEL) as f32 / 127.0,
                                tie: *tie,
                                legato: false,
                            };
                            b += dur;
                            // タイ: 同じ音なら伸ばし、違う音ならレガート (モノシンセでグライド)
                            if let Some(prev) = notes.last_mut()
                                && prev.tie
                                && (prev.start + prev.dur - n.start).abs() < 1e-9
                            {
                                if prev.midis == n.midis {
                                    prev.dur += n.dur;
                                    prev.tie = n.tie;
                                    continue;
                                }
                                notes.push(N { legato: true, ..n });
                                continue;
                            }
                            notes.push(n);
                        }
                    }
                }
                for n in notes {
                    if n.start < 0.0 {
                        continue; // 曲頭より前 (1 小節目に置いたアウフタクト) は鳴らさない
                    }
                    let on = self.tl.frame(n.start);
                    let off = self.tl.frame(n.start + n.dur);
                    if on >= total {
                        continue;
                    }
                    for m in n.midis {
                        id += 1;
                        let len = (off - on).min(u32::MAX as u64) as u32;
                        evs.push(Event {
                            frame: on,
                            ev: Ev::On {
                                id,
                                midi: m,
                                vel: n.vel,
                                legato: n.legato,
                                len,
                                pre: 0,
                            },
                        });
                        evs.push(Event {
                            frame: off,
                            ev: Ev::Off { id },
                        });
                    }
                }
            }
        }
        // 同一サンプルではノートオンを先に処理する (モノシンセの連打・レガートのため)
        evs.sort_by_key(|e| (e.frame, matches!(e.ev, Ev::Off { .. })));
        Ok(evs)
    }

    /// env clip の配置 → オートメーションレーン (param ごとに 1 本)
    fn lanes(
        &self,
        ps: &[Placement],
        fx: &[FxSpec],
        mut inst: Option<&mut Inst>,
        path: &str,
    ) -> Result<Vec<Lane>, String> {
        let mut lanes: Vec<Lane> = vec![];
        for (pi, p) in ps.iter().enumerate() {
            let clip = &self.score.clips[&p.clip];
            let (Some(env), Some(param)) = (&clip.env, &p.param) else {
                continue;
            };
            let path = format!("{path}.clips[{pi}]");
            let at = self.tl.beat(p.at).map_err(|e| format!("{path}: {e}"))?;
            let li = match lanes.iter().position(|l| &l.param == param) {
                Some(i) => i,
                None => {
                    let target = parse_target(param, fx, inst.as_deref_mut())
                        .map_err(|e| format!("{path}: {e}"))?;
                    lanes.push(Lane {
                        param: param.clone(),
                        target,
                        pts: vec![],
                        i: 0,
                    });
                    lanes.len() - 1
                }
            };
            for k in 0..p.loops {
                let base = at + k as f64 * clip.body_len() - clip.pickup;
                for &(b, v) in &env.0 {
                    lanes[li]
                        .pts
                        .push((self.tl.frame(base + b), v, clip.curve == Curve::Exp));
                }
            }
        }
        for l in &mut lanes {
            l.pts.sort_by_key(|p| p.0);
        }
        Ok(lanes)
    }
}

// ---------------------------------------------------------------------------
// レンダラ
// ---------------------------------------------------------------------------

/// インクリメンタルレンダラ
pub struct Renderer {
    tl: Timeline,
    meta: RenderMeta,
    tracks: Vec<TrackRt>,
    /// トラックの処理順 (サイドチェインの検出元を先に処理する)
    order: Vec<usize>,
    /// 各トラックの現在のサブブロックの信号 (fx 通過後・volume 前)。サイドチェインの検出に使う
    sc: Vec<ScBuf>,
    master_fx: Vec<Fx>,
    master_lanes: Vec<Lane>,
    master_vol: f32,
    master_gain: f32,
    ceiling: f32,
    /// リミッタの前の帯域制限 (20 Hz〜20 kHz。譜面に依らず常に)
    band: BandLimit,
    limiter: Limiter,
    pos: u64,
    ctx: Ctx,
}

/// 一括レンダリングの結果
pub struct Rendered {
    /// インターリーブのステレオ (L, R, L, R, ...)
    pub pcm: Vec<f32>,
    pub meta: RenderMeta,
}

/// 譜面を一括でレンダリングする
pub fn render(score: &Score) -> Result<Rendered, String> {
    let mut r = Renderer::new(score)?;
    let mut pcm = vec![0.0; r.total_frames() as usize * 2];
    r.render_block(&mut pcm);
    Ok(Rendered { pcm, meta: r.meta })
}

impl Renderer {
    /// 譜面を検証し、イベント列・音源・エフェクトを準備する (メタデータはこの時点で確定)
    pub fn new(score: &Score) -> Result<Renderer, String> {
        score.validate()?;
        let sr = SAMPLE_RATE as f32;
        let tl = Timeline::new(score)?;
        let total = tl.frame(tl.bar_start[score.bars as usize]);
        let mut keys = vec![];
        for (i, KeyChange { at, root, scale }) in score.key.iter().enumerate() {
            keys.push((
                tl.beat(*at).map_err(|e| format!("key[{i}]: {e}"))?,
                root.midi,
                *scale,
            ));
        }
        let mut res = Resolved {
            score,
            tl,
            keys,
            chords: vec![],
        };
        for prog in &score.chords {
            for (bi, bar) in prog.prog.0.iter().enumerate() {
                let i = (prog.at - 1) as usize + bi;
                let (b0, b1) = (res.tl.bar_start[i], res.tl.bar_start[i + 1]);
                for (ci, c) in bar.iter().enumerate() {
                    let b = b0 + (b1 - b0) * ci as f64 / bar.len() as f64;
                    let scale = res.key(b).1;
                    res.chords.push((b, c.resolve(scale)));
                }
            }
        }
        res.chords.sort_by(|a, b| a.0.total_cmp(&b.0));
        let keys = &res.keys;
        crate::score::link_basses(&mut res.chords, |b| {
            let i = keys.partition_point(|k| k.0 <= b).saturating_sub(1);
            (keys[i].1, keys[i].2)
        });

        // トラック
        let mut tracks = vec![];
        let mut all_events = vec![];
        for (ti, t) in score.tracks.iter().enumerate() {
            let path = format!("tracks[{ti}] ({})", t.name);
            all_events.push(res.events(&t.clips, total, &path)?);
        }
        for (ti, t) in score.tracks.iter().enumerate() {
            let path = format!("tracks[{ti}] ({})", t.name);
            let seed = (score.seed as u32)
                ^ (score.seed >> 32) as u32
                ^ (ti as u32 + 1).wrapping_mul(0x9E37_79B9);
            let mut inst = Inst::new(&t.inst, seed, sr);
            let fx = build_fx(&t.fx, score, &all_events, sr, &path, Some(ti))?;
            let lanes = res.lanes(&t.clips, &t.fx, Some(&mut inst), &path)?;
            let inst = Inst::new(&t.inst, seed, sr); // 検証で書き換えた値を戻す
            tracks.push(TrackRt {
                inst,
                fx,
                events: preroll(&all_events[ti], &t.inst, sr),
                ei: 0,
                lanes,
                volume: t.volume,
                pan: t.pan,
                gl: 0.0,
                gr: 0.0,
                input: 1.0,
                gi: 1.0,
            });
        }
        for t in &mut tracks {
            (t.gl, t.gr) = balance(t.volume, t.pan);
        }
        let master_fx = build_fx(&score.master.fx, score, &all_events, sr, "master", None)?;
        let order = process_order(&tracks, score)?;
        let master_lanes = res.lanes(&score.master.clips, &score.master.fx, None, "master")?;

        // メタデータ
        let tl = &res.tl;
        let meta = RenderMeta {
            sample_rate: SAMPLE_RATE,
            total_frames: total,
            bars: tl.bar_start.iter().map(|&b| tl.frame(b)).collect(),
            beats: (0..*tl.bar_start.last().unwrap() as u64)
                .map(|b| tl.frame(b as f64))
                .collect(),
            sections: score
                .sections
                .iter()
                .map(|s| SectionMark {
                    kind: s.kind,
                    name: s.name.clone(),
                    bar: s.at,
                    bars: s.bars,
                    start: tl.frame(tl.bar_start[s.at as usize - 1]),
                    end: tl.frame(tl.bar_start[(s.at + s.bars - 1) as usize]),
                })
                .collect(),
            tempo: tl
                .tempo
                .iter()
                .map(|&(b, bpm, _)| TempoMark {
                    frame: tl.frame(b),
                    bpm,
                })
                .collect(),
            keys: score
                .key
                .iter()
                .zip(&res.keys)
                .map(|(k, r)| KeyMark {
                    frame: tl.frame(r.0),
                    root: k.root.clone(),
                    scale: k.scale,
                })
                .collect(),
            mood: score.mood,
        };
        let ctx = Ctx {
            sr,
            spb: 0.0,
            beat: 0.0,
            frame: 0,
        };
        Ok(Renderer {
            tl: res.tl,
            meta,
            sc: vec![[[0.0; CTRL]; 2]; tracks.len()],
            tracks,
            order,
            master_fx,
            master_lanes,
            master_vol: score.master.volume,
            master_gain: score.master.volume,
            ceiling: 10f32.powf(score.master.ceiling.min(0.0) / 20.0),
            band: BandLimit::new(sr),
            limiter: Limiter::new(sr),
            pos: 0,
            ctx,
        })
    }

    pub fn meta(&self) -> &RenderMeta {
        &self.meta
    }

    pub fn total_frames(&self) -> u64 {
        self.meta.total_frames
    }

    /// レンダリング済みのフレーム数
    pub fn position(&self) -> u64 {
        self.pos
    }

    /// 進捗 (0.0〜1.0)
    pub fn progress(&self) -> f32 {
        self.pos as f32 / self.meta.total_frames.max(1) as f32
    }

    pub fn is_done(&self) -> bool {
        self.pos >= self.meta.total_frames
    }

    /// `out` (インターリーブ L/R) を埋め、書いたフレーム数を返す。曲の終端に達したら 0。
    /// ヒープ確保はしない。
    pub fn render_block(&mut self, out: &mut [f32]) -> usize {
        let _ftz = FtzGuard::new();
        let frames = ((out.len() / 2) as u64).min(self.meta.total_frames - self.pos) as usize;
        let mut done = 0;
        while done < frames {
            let n = (CTRL - (self.pos as usize % CTRL)).min(frames - done);
            if self.pos.is_multiple_of(CTRL as u64) {
                self.control();
            }
            self.ctx.frame = self.pos;
            let (mut ml, mut mr) = ([0f32; CTRL], [0f32; CTRL]);
            for &ti in &self.order {
                self.tracks[ti].process(self.pos, n, &self.ctx, &mut self.sc, ti);
            }
            // 合計は常に譜面の順 (処理順に依らず同じ PCM にする)
            for (t, b) in self.tracks.iter_mut().zip(&self.sc) {
                t.mix(n, b, &mut ml, &mut mr);
            }
            for fx in &mut self.master_fx {
                fx.process_sc(&mut ml[..n], &mut mr[..n], &self.sc, &self.ctx);
            }
            for i in 0..n {
                self.master_gain += (self.master_vol - self.master_gain) * 0.004;
                let (mut l, mut r) = (ml[i] * self.master_gain, mr[i] * self.master_gain);
                self.band.process(&mut l, &mut r);
                self.limiter.process(&mut l, &mut r, self.ceiling);
                out[(done + i) * 2] = l;
                out[(done + i) * 2 + 1] = r;
            }
            self.pos += n as u64;
            done += n;
        }
        frames
    }

    /// 計測用 (テスト専用): `render_block` と同じ出力を `out` に書き、トラック `ti` の寄与 (volume / pan 後・マスター前)
    /// を `stems[group[ti]]` (インターリーブ L/R、`out` と同じ長さ) に足す。`group[ti]` が `stems.len()` 以上なら捨てる。
    /// マスター前の合計は全トラックを同じグループにすれば得られる
    #[cfg(any(test, feature = "test-util"))]
    #[doc(hidden)]
    pub fn render_stems(
        &mut self,
        out: &mut [f32],
        group: &[usize],
        stems: &mut [Vec<f32>],
    ) -> usize {
        let _ftz = FtzGuard::new();
        let frames = ((out.len() / 2) as u64).min(self.meta.total_frames - self.pos) as usize;
        for s in stems.iter_mut() {
            s[..frames * 2].fill(0.0);
        }
        let mut done = 0;
        while done < frames {
            let n = (CTRL - (self.pos as usize % CTRL)).min(frames - done);
            if self.pos.is_multiple_of(CTRL as u64) {
                self.control();
            }
            self.ctx.frame = self.pos;
            let (mut ml, mut mr) = ([0f32; CTRL], [0f32; CTRL]);
            for &ti in &self.order {
                self.tracks[ti].process(self.pos, n, &self.ctx, &mut self.sc, ti);
            }
            for (ti, (t, b)) in self.tracks.iter_mut().zip(&self.sc).enumerate() {
                // 0 + x = x なので、トラックごとに足してから合計に足しても PCM は render_block と同じ
                let (mut tl, mut tr) = ([0f32; CTRL], [0f32; CTRL]);
                t.mix(n, b, &mut tl, &mut tr);
                for i in 0..n {
                    ml[i] += tl[i];
                    mr[i] += tr[i];
                }
                if let Some(s) = stems.get_mut(group[ti]) {
                    for i in 0..n {
                        s[(done + i) * 2] += tl[i];
                        s[(done + i) * 2 + 1] += tr[i];
                    }
                }
            }
            for fx in &mut self.master_fx {
                fx.process_sc(&mut ml[..n], &mut mr[..n], &self.sc, &self.ctx);
            }
            for i in 0..n {
                self.master_gain += (self.master_vol - self.master_gain) * 0.004;
                let (mut l, mut r) = (ml[i] * self.master_gain, mr[i] * self.master_gain);
                self.band.process(&mut l, &mut r);
                self.limiter.process(&mut l, &mut r, self.ceiling);
                out[(done + i) * 2] = l;
                out[(done + i) * 2 + 1] = r;
            }
            self.pos += n as u64;
            done += n;
        }
        frames
    }

    /// 制御レート処理: テンポ情報の更新とオートメーションの適用
    fn control(&mut self) {
        let (beat, bpm) = self.tl.at_frame(self.pos);
        self.ctx.beat = beat;
        self.ctx.spb = (60.0 / bpm) as f32 * self.ctx.sr;
        let pos = self.pos;
        for t in &mut self.tracks {
            for l in &mut t.lanes {
                if let Some(v) = l.value(pos) {
                    match &l.target {
                        Target::Volume => t.volume = v,
                        Target::Pan => t.pan = v,
                        Target::Input => t.input = v,
                        Target::Inst(name) => {
                            t.inst.set(name, v);
                        }
                        Target::Fx(i, name) => {
                            t.fx[*i].set(name, v);
                        }
                    }
                }
            }
            t.inst.control(&self.ctx);
            t.fx.iter_mut().for_each(|f| f.control(&self.ctx));
        }
        for l in &mut self.master_lanes {
            if let Some(v) = l.value(pos) {
                match &l.target {
                    Target::Volume => self.master_vol = v,
                    Target::Fx(i, name) => {
                        self.master_fx[*i].set(name, v);
                    }
                    _ => {}
                }
            }
        }
        self.master_fx.iter_mut().for_each(|f| f.control(&self.ctx));
    }
}

fn balance(vol: f32, pan: f32) -> (f32, f32) {
    let pan = pan.clamp(-1.0, 1.0);
    (vol * (1.0 - pan).min(1.0), vol * (1.0 + pan).min(1.0))
}

/// エフェクトを作り、source の参照 (duck / notepan のトリガー、comp のサイドチェイン) を解決する。
/// me はそのチェーンを持つトラック (マスターなら None)
fn build_fx(
    specs: &[FxSpec],
    score: &Score,
    events: &[Vec<Event>],
    sr: f32,
    path: &str,
    me: Option<usize>,
) -> Result<Vec<Fx>, String> {
    specs
        .iter()
        .enumerate()
        .map(|(i, spec)| {
            let kind = spec.kind();
            let src = match spec.source() {
                None => None,
                Some("") => match kind.source() {
                    Source::Notes {
                        self_if_empty: true,
                    } => Some(me.ok_or_else(|| {
                        format!(
                            "{path}.fx[{i}]: マスターの {} には source が必要です",
                            spec.name()
                        )
                    })?),
                    // comp: 自分の入力で検出、duck: 参照しない
                    _ => None,
                },
                Some(name) => Some(
                    score
                        .tracks
                        .iter()
                        .position(|t| t.name == name)
                        .ok_or_else(|| {
                            format!(
                                "{path}.fx[{i}]: {} の source トラック '{name}' がありません",
                                spec.name()
                            )
                        })?,
                ),
            };
            let mut trig = vec![];
            if let (Some(ti), Source::Notes { .. }) = (src, kind.source()) {
                trig = events[ti]
                    .iter()
                    .filter(|e| matches!(e.ev, Ev::On { .. }))
                    .map(|e| e.frame)
                    .collect();
                trig.dedup();
            }
            let mut fx = Fx::new(spec, sr, trig).map_err(|e| format!("{path}.fx[{i}]: {e}"))?;
            if kind.source() == Source::Signal {
                if src.is_some() && src == me {
                    return Err(format!(
                        "{path}.fx[{i}]: {} の source に自分自身は指定できません (省略すると自分の入力で検出します)",
                        spec.name()
                    ));
                }
                fx.sc = src;
            }
            Ok(fx)
        })
        .collect()
}

/// サイドチェインの検出元が先に処理されるようなトラックの順序 (循環はエラー)
fn process_order(tracks: &[TrackRt], score: &Score) -> Result<Vec<usize>, String> {
    // 0 = 未訪問, 1 = 訪問中, 2 = 済み
    fn visit(
        i: usize,
        tracks: &[TrackRt],
        score: &Score,
        mark: &mut [u8],
        out: &mut Vec<usize>,
    ) -> Result<(), String> {
        match mark[i] {
            2 => return Ok(()),
            1 => {
                return Err(format!(
                    "tracks[{i}] ({}): comp のサイドチェインが循環しています",
                    score.tracks[i].name
                ));
            }
            _ => {}
        }
        mark[i] = 1;
        for d in tracks[i].fx.iter().filter_map(|f| f.sc) {
            visit(d, tracks, score, mark, out)?;
        }
        mark[i] = 2;
        out.push(i);
        Ok(())
    }
    let mut mark = vec![0u8; tracks.len()];
    let mut out = vec![];
    for i in 0..tracks.len() {
        visit(i, tracks, score, &mut mark, &mut out)?;
    }
    Ok(out)
}

/// 音源が拍より前から鳴る分 (クラップの前打ち) だけノートオンを早める (曲頭より前には出さず、早めた量を
/// `pre` で音源に伝える)。fx のトリガー (duck など) は早めない元のイベントを使う
fn preroll(evs: &[Event], inst: &crate::score::Instrument, sr: f32) -> Vec<Event> {
    let crate::score::Instrument::Drum(d) = inst else {
        return evs.to_vec();
    };
    let n = (d.preroll() * sr) as u64;
    if n == 0 {
        return evs.to_vec();
    }
    let mut out: Vec<Event> = evs
        .iter()
        .map(|e| match e.ev {
            Ev::On { .. } => {
                let k = n.min(e.frame);
                let mut e = *e;
                e.frame -= k;
                if let Ev::On { pre, .. } = &mut e.ev {
                    *pre = k as u32;
                }
                e
            }
            Ev::Off { .. } => *e,
        })
        .collect();
    out.sort_by_key(|e| (e.frame, matches!(e.ev, Ev::Off { .. })));
    out
}

impl TrackRt {
    /// 音源 → fx を通し、結果を sc[me] に書く (volume / pan は mix で掛ける)
    fn process(&mut self, pos: u64, n: usize, ctx: &Ctx, sc: &mut [ScBuf], me: usize) {
        let [mut bl, mut br] = [[0f32; CTRL]; 2];
        // 音源はノートのイベントの位置で区切ってブロックで描く
        let mut i = 0;
        while i < n {
            let f = pos + i as u64;
            let mut end = n;
            while let Some(e) = self.events.get(self.ei) {
                if e.frame > f {
                    end = end.min((e.frame - pos) as usize);
                    break;
                }
                match e.ev {
                    Ev::On {
                        id,
                        midi,
                        vel,
                        legato,
                        len,
                        pre,
                    } => self.inst.note_on(id, midi, vel, legato, len, pre),
                    Ev::Off { id } => self.inst.note_off(id),
                }
                self.ei += 1;
            }
            self.inst.render(&mut bl[i..end], &mut br[i..end]);
            i = end;
        }
        for i in 0..n {
            if self.gi != 1.0 || self.input != 1.0 {
                self.gi += (self.input - self.gi) * 0.004;
                if (self.gi - self.input).abs() < 1e-4 {
                    self.gi = self.input;
                }
                bl[i] *= self.gi;
                br[i] *= self.gi;
            }
        }
        for fx in &mut self.fx {
            fx.process_sc(&mut bl[..n], &mut br[..n], sc, ctx);
        }
        sc[me] = [bl, br];
    }

    /// volume / pan を掛けてマスターに足す
    fn mix(&mut self, n: usize, b: &ScBuf, out_l: &mut [f32; CTRL], out_r: &mut [f32; CTRL]) {
        let (tl, tr) = balance(self.volume, self.pan);
        for i in 0..n {
            // 音量・パンの変化は ~5ms で滑らかに追従
            self.gl += (tl - self.gl) * 0.004;
            self.gr += (tr - self.gr) * 0.004;
            out_l[i] += b[0][i] * self.gl;
            out_r[i] += b[1][i] * self.gr;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../../tests/fixtures/neon_highway.yaml");

    #[test]
    fn ftz_guard_flushes_only_while_alive_on_x86() {
        use std::hint::black_box;
        let x = black_box(1e-39f32);
        assert!(x.is_subnormal());
        {
            let _g = FtzGuard::new();
            let y = black_box(x) * black_box(1.0f32);
            // x86-64 では DAZ で 0 になる。aarch64 では何もしない
            assert_eq!(y == 0.0, cfg!(target_arch = "x86_64"), "{y:e}");
        }
        assert_eq!(black_box(x) * black_box(1.0f32), x, "drop で元に戻る");
    }

    #[test]
    fn yaml_roundtrip() {
        let a = Score::from_yaml(EXAMPLE).unwrap();
        let yaml = a.to_yaml().unwrap();
        let b = Score::from_yaml(&yaml).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn errors_have_location() {
        // YAML の型エラーは行番号付き
        let bad = EXAMPLE.replace("bpm: 140", "bpm: fast");
        let e = Score::from_yaml(&bad).unwrap_err();
        assert!(e.contains("line") || e.contains("行"), "{e}");
        // ノート記法のエラーは文字位置付き
        let bad = EXAMPLE.replace("notes: x x x x", "notes: x x q x");
        let e = Score::from_yaml(&bad).unwrap_err();
        assert!(e.contains("5 文字目"), "{e}");
        // 意味的エラーはフィールドのパス付き
        let bad = EXAMPLE.replace("{ clip: hit, at: 17 }", "{ clip: nothing, at: 17 }");
        assert!(
            Score::from_yaml(&bad)
                .unwrap_err()
                .contains("tracks[6] (crash).clips[1]")
        );
        let bad = EXAMPLE.replace("param: duty", "param: dutyy");
        assert!(Renderer::new(&Score::from_yaml(&bad).unwrap()).is_err());
    }

    #[test]
    fn bar_to_sample_with_tempo_and_meter_changes() {
        let mut s = Score::from_yaml(EXAMPLE).unwrap();
        // 120 bpm で 4/4 が 2 小節、3 小節目から 3/4、3 小節目 2 拍目から 60 bpm
        s.bars = 4;
        s.tempo = vec![
            crate::score::TempoChange {
                at: Pos::START,
                bpm: 120.0,
            },
            crate::score::TempoChange {
                at: Pos { bar: 3, beat: 2.0 },
                bpm: 60.0,
            },
        ];
        s.meter.push(crate::score::MeterChange {
            at: 3,
            sig: crate::score::Meter { num: 3, den: 4 },
        });
        s.key.truncate(1);
        s.chords.clear();
        s.sections.clear();
        s.tracks.clear();
        s.master.clips.clear();
        let r = Renderer::new(&s).unwrap();
        let m = r.meta();
        // 1 拍 = 0.5 秒 (24000)。3 小節目 2 拍目 (= 9 拍目, 216000) 以降は 1 拍 = 1 秒 (48000)
        assert_eq!(
            m.bars,
            vec![
                0,
                96_000,
                192_000,
                216_000 + 2 * 48_000,
                216_000 + 5 * 48_000
            ]
        );
        assert_eq!(m.beats[9], 216_000);
        assert_eq!(m.bpm_at(216_000), 60.0);
        assert_eq!(m.bpm_at(215_999), 120.0);
        assert_eq!(m.bar_at(300_000), 3);
        assert_eq!(m.total_frames, *m.bars.last().unwrap());
    }

    #[test]
    fn render_is_deterministic_and_sane() {
        let s = Score::from_yaml(EXAMPLE).unwrap();
        let a = render(&s).unwrap();
        // ブロックサイズを変えても同じ PCM になる
        let mut r = Renderer::new(&s).unwrap();
        let mut b = vec![];
        let mut buf = vec![0.0; 2 * 1000];
        loop {
            let n = r.render_block(&mut buf);
            if n == 0 {
                break;
            }
            b.extend_from_slice(&buf[..n * 2]);
        }
        assert!(r.is_done() && r.progress() == 1.0);
        assert!(a.pcm == b, "ブロックサイズで結果が変わった");
        // 長さ = テンポ計算 (138 bpm × 48 拍 + 140 bpm × 48 拍)
        let secs = 48.0 * 60.0 / 138.0 + 48.0 * 60.0 / 140.0;
        assert_eq!(a.meta.total_frames, (secs * 48_000.0f64).round() as u64);
        assert_eq!(a.pcm.len() as u64, a.meta.total_frames * 2);
        assert!(a.pcm.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        let rms = (a.pcm.iter().map(|x| x * x).sum::<f32>() / a.pcm.len() as f32).sqrt();
        assert!(rms > 0.01, "ほぼ無音: rms {rms}");
        assert_eq!(a.meta.sections[2].kind, SectionKind::Drop);
        assert_eq!(a.meta.sections[2].start, a.meta.bars[12]);
        assert_eq!(a.meta.key_at(a.meta.bars[16]).root.name, "B");
    }

    #[test]
    fn duck_follows_source_track() {
        // パッドだけ鳴らし、kick の音量を 0 にしてダッキングの有無を比べる
        let mut s = Score::from_yaml(EXAMPLE).unwrap();
        for t in &mut s.tracks {
            if t.name != "pad" && t.name != "kick" {
                t.clips.clear();
            }
        }
        s.tracks[0].volume = 0.0;
        let rms = |s: &Score| {
            let p = render(s).unwrap().pcm;
            (p.iter().map(|x| x * x).sum::<f32>() / p.len() as f32).sqrt()
        };
        let ducked = rms(&s);
        let pad = s.tracks.iter_mut().find(|t| t.name == "pad").unwrap();
        pad.fx.retain(|f| f.name() != "duck");
        let plain = rms(&s);
        assert!(ducked < plain * 0.95, "{ducked} {plain}");
    }

    const SHOWCASE: &str = include_str!("../../../examples/fx_showcase.yaml");

    fn rms_of(p: &[f32]) -> f32 {
        (p.iter().map(|x| x * x).sum::<f32>() / p.len() as f32).sqrt()
    }

    #[test]
    fn showcase_is_deterministic_and_sane() {
        let s = Score::from_yaml(SHOWCASE).unwrap();
        let a = render(&s).unwrap();
        // ブロックサイズ (制御ブロックの途中で切れる大きさ) を変えても同じ PCM
        let mut r = Renderer::new(&s).unwrap();
        let mut b = vec![];
        let mut buf = vec![0.0; 2 * 777];
        while let n @ 1.. = r.render_block(&mut buf) {
            b.extend_from_slice(&buf[..n * 2]);
        }
        assert!(a.pcm == b, "ブロックサイズで結果が変わった");
        assert!(a.pcm.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        assert!(rms_of(&a.pcm) > 0.05);
        // YAML の往復でプリセット名と上書き分が保たれる
        let yaml = s.to_yaml().unwrap();
        assert!(yaml.contains("preset: acid"), "{yaml}");
        assert_eq!(Score::from_yaml(&yaml).unwrap(), s);
    }

    /// 1 トラックだけの譜面 (C4 を 1 小節鳴らす)
    fn one_track(inst: &str, fx: &str) -> Score {
        Score::from_yaml(&format!(
            "title: t\ngenre: house\nbars: 2\ntempo: [{{ at: 1, bpm: 120 }}]\n\
             key: [{{ at: 1, root: C, scale: major }}]\n\
             clips: {{ n: {{ notes: \"1@127 . . .\" }}, k: {{ notes: x x x x }} }}\n\
             tracks:\n\
             - {{ name: kick, inst: {{ type: drum }}, volume: 0, clips: [{{ clip: k, at: 1, loop: 2 }}] }}\n\
             - {{ name: a, inst: {inst}, fx: [{fx}], clips: [{{ clip: n, at: 1 }}] }}\n"
        ))
        .unwrap()
    }

    /// トラック a の 1 拍目の L チャンネル
    fn first_beat(s: &Score) -> Vec<f32> {
        render(s)
            .unwrap()
            .pcm
            .iter()
            .step_by(2)
            .take(24_000)
            .copied()
            .collect()
    }

    fn zero_crossings(x: &[f32]) -> usize {
        x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    }

    #[test]
    fn chain_order_changes_output() {
        let a = first_beat(&one_track(
            "{ type: synth }",
            "{ type: drive, amount: 8 }, { type: eq, lp: 500 }",
        ));
        let b = first_beat(&one_track(
            "{ type: synth }",
            "{ type: eq, lp: 500 }, { type: drive, amount: 8 }",
        ));
        let d: Vec<f32> = a.iter().zip(&b).map(|(x, y)| x - y).collect();
        assert!(rms_of(&d) > 0.1 * rms_of(&a), "順番を入れ替えても同じ");
    }

    #[test]
    fn sidechain_comp_uses_source_track_signal() {
        // kick は volume 0 でも、fx 通過後・volume 前の信号で検出する
        let comp = "{ type: comp, source: kick, threshold: -30, ratio: 10 }";
        let ducked = rms_of(&first_beat(&one_track("{ type: synth, osc: sine }", comp)));
        let plain = rms_of(&first_beat(&one_track("{ type: synth, osc: sine }", "")));
        assert!(ducked < plain * 0.7, "{ducked} {plain}");
        // 循環と自分自身はエラー
        let mut s = one_track("{ type: synth }", comp);
        s.tracks[0].fx = s.tracks[1].fx.clone();
        if let FxSpec::Comp(c) = &mut s.tracks[0].fx[0] {
            c.source = "a".into();
        }
        assert!(Renderer::new(&s).err().unwrap().contains("循環"));
        let s = one_track("{ type: synth }", "{ type: comp, source: a }");
        assert!(Renderer::new(&s).is_err());
    }

    /// プラグイン (hardclip) を譜面の YAML から名前で使える: 鳴る・書き出しと読み直しが一致・オートメーションの名前の検証
    #[test]
    fn hardclip_plugin_from_score() {
        let osc = "{ type: synth, osc: sine }";
        let s = one_track(osc, "{ type: hardclip, drive: 8, ceiling: 0.05 }");
        // 既定値 (±1 で切る) はこの音量のサインを変えない。強く潰すと高さ 0.05 の矩形に近づき、RMS ≒ 0.05
        let plain = first_beat(&one_track(osc, ""));
        assert_eq!(first_beat(&one_track(osc, "{ type: hardclip }")), plain);
        let clipped = rms_of(&first_beat(&s));
        assert!(
            rms_of(&plain) > 0.3 && (0.045..0.051).contains(&clipped),
            "{clipped}"
        );
        let yaml = s.to_yaml().unwrap();
        assert!(
            yaml.contains("{type: hardclip, drive: 8.0, ceiling: 0.05}"),
            "{yaml}"
        );
        assert_eq!(Score::from_yaml(&yaml).unwrap(), s);
        let fx = &s.tracks[1].fx;
        assert!(parse_target("fx.hardclip.ceiling", fx, None).is_ok());
        assert!(parse_target("fx.hardclip.ceil", fx, None).is_err());
    }

    /// 知らない種類・知らないパラメータは、項目名と場所の分かるエラー
    #[test]
    fn unknown_fx_or_param_is_a_located_error() {
        let read = |fx: &str| {
            Score::from_yaml(&EXAMPLE.replace(
                "{ type: duck, source: kick, depth: 0.8, release: 0.45 }",
                fx,
            ))
            .unwrap_err()
        };
        for (fx, want) in [
            ("{ type: hardclp }", ["`hardclp`", "`hardclip`"]),
            ("{ type: hardclip, driv: 2 }", ["`driv`", "`drive`"]),
            ("{ type: hardclip, drive: x }", ["\"x\"", "f32"]),
            ("{ type: duck, sorce: kick }", ["`sorce`", "`source`"]),
        ] {
            let e = read(fx);
            assert!(e.contains("line 170"), "{e}");
            for w in want {
                assert!(e.contains(w), "{fx}: {e}");
            }
        }
    }

    /// プラグインの他トラックの参照 (`Source`): ノートの開始位置と、サイドチェインの検出元が本体から配線される
    #[test]
    fn plugin_source_is_wired() {
        use ibgm_sdk::{Effect, EffectKind, Param, ParamDesc, ParamMap};
        struct Probe(Source);
        struct Nop;
        impl EffectKind for Probe {
            fn name(&self) -> &str {
                "test/probe"
            }
            fn params(&self) -> &[ParamDesc] {
                &[ParamDesc {
                    name: "source",
                    default: Param::Text(""),
                }]
            }
            fn source(&self) -> Source {
                self.0
            }
            /// 受け取ったノートの位置をエラーとして返す (テストで見るため)
            fn create(&self, _: &ParamMap, _: f32, t: Vec<u64>) -> Result<Box<dyn Effect>, String> {
                match self.0 {
                    Source::Notes { .. } => Err(format!("triggers {t:?}")),
                    _ => Ok(Box::new(Nop)),
                }
            }
        }
        impl Effect for Nop {
            fn set(&mut self, _: usize, _: f32) {}
            fn process(&mut self, _: &mut [f32], _: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) {}
        }
        static NOTES: Probe = Probe(Source::Notes {
            self_if_empty: true,
        });
        static SIGNAL: Probe = Probe(Source::Signal);
        let with = |kind: &'static Probe, src: &str| {
            let mut s = one_track("{ type: synth }", "");
            let mut params = ParamMap::defaults(kind.params());
            params.0[0].1 = ibgm_sdk::Value::Text(src.into());
            s.tracks[1]
                .fx
                .push(FxSpec::Plugin(crate::fx::PluginFx { kind, params }));
            s
        };
        // kick は 1 拍ごと (120 bpm で 24000 サンプル) を 2 小節、a は 1 拍目の 1 音だけ
        let e = Renderer::new(&with(&NOTES, "kick")).err().unwrap();
        assert!(
            e.contains("tracks[1] (a).fx[0]: triggers [0, 24000, 48000"),
            "{e}"
        );
        let e = Renderer::new(&with(&NOTES, "")).err().unwrap();
        assert!(e.ends_with("triggers [0]"), "{e}");
        let r = Renderer::new(&with(&SIGNAL, "kick")).unwrap();
        assert_eq!(r.tracks[1].fx[0].sc, Some(0));
        assert!(Renderer::new(&with(&SIGNAL, "a")).is_err());
    }

    #[test]
    fn fx_slot_selection() {
        let s = one_track(
            "{ type: synth }",
            "{ type: eq }, { type: drive }, { type: eq, hp: 100 }",
        );
        let fx = &s.tracks[1].fx;
        assert_eq!(fx_index(fx, "eq"), Some(0));
        assert_eq!(fx_index(fx, "eq1"), Some(0));
        assert_eq!(fx_index(fx, "eq2"), Some(2));
        assert_eq!(fx_index(fx, "eq3"), None);
        assert_eq!(fx_index(fx, "1"), Some(1));
        assert_eq!(fx_index(fx, "eq0"), None);
        assert_eq!(fx_index(fx, "reverb"), None);
        assert!(parse_target("fx.eq2.hp", fx, None).is_ok());
        assert!(parse_target("fx.eq2.cutoff", fx, None).is_err());
    }

    #[test]
    fn mod_routing_changes_pitch() {
        let plain = first_beat(&one_track("{ type: synth, osc: sine }", ""));
        // ベロシティ 127 → +12 半音 ≒ 1 オクターブ上
        let up = first_beat(&one_track(
            "{ type: synth, osc: sine, mods: [{ src: velocity, dst: pitch, depth: 12 }] }",
            "",
        ));
        let (zp, zu) = (zero_crossings(&plain), zero_crossings(&up));
        assert!((zp as i32 - 131).abs() <= 2, "{zp}"); // C4 ≒ 261.6 Hz × 0.5 秒
        assert!((zu as f32 / zp as f32 - 2.0).abs() < 0.05, "{zp} {zu}");
        // ビブラートで波形が変わる
        let vib = first_beat(&one_track(
            "{ type: synth, osc: sine, lfo1: { rate: 6 }, mods: [{ src: lfo1, dst: pitch, depth: 0.5 }] }",
            "",
        ));
        let d: Vec<f32> = vib.iter().zip(&plain).map(|(a, b)| a - b).collect();
        assert!(rms_of(&d) > 0.1 * rms_of(&plain));
    }

    #[test]
    fn presets_render_and_can_be_overridden() {
        use crate::synth::Preset;
        let all = [
            "supersaw",
            "pad",
            "pluck",
            "stab",
            "reese",
            "acid",
            "sub_bass",
            "fm_epiano",
            "fm_bell",
            "fm_bass",
            "organ",
            "ks_pluck",
            "chip_square",
            "chip_lead",
        ];
        for p in all {
            let x = first_beat(&one_track(&format!("{{ type: synth, preset: {p} }}"), ""));
            assert!(x.iter().all(|v| v.is_finite()), "{p}");
            assert!(rms_of(&x) > 0.01, "{p} がほぼ無音");
        }
        // 上書きしたものだけが変わる (フィルタは部分上書き)
        let s = one_track("{ type: synth, preset: acid, filter: { cutoff: 900 } }", "");
        let crate::score::Instrument::Synth(p) = &s.tracks[1].inst else {
            panic!()
        };
        let base = Preset::base(Some(Preset::Acid));
        assert_eq!(p.filter.cutoff, 900.0);
        assert_eq!(p.filter.reso, base.filter.reso);
        assert_eq!(p.glide, base.glide);
        // Karplus-Strong の音程
        let ks = first_beat(&one_track("{ type: synth, preset: ks_pluck }", ""));
        // 自己相関が最大になる周期 ≒ 48000 / 261.6 = 183.5 サンプル
        let w = &ks[4800..9600];
        let corr =
            |lag: usize| -> f32 { w.iter().zip(&ks[4800 + lag..]).map(|(a, b)| a * b).sum() };
        let lag = (100..300)
            .max_by(|&a, &b| corr(a).total_cmp(&corr(b)))
            .unwrap();
        assert!((lag as f32 - 183.5).abs() <= 1.5, "{lag}");
    }

    /// 負荷の実測: 生成譜面の全トラックに EQ + サイドチェインコンプ + モジュレーション系 1 つを足して比べる。
    /// `cargo test --release -- --ignored fx_load --nocapture`
    #[test]
    #[ignore]
    fn fx_load() {
        use crate::fx::{Chorus, Comp, Eq, Flanger, Phaser, Tremolo};
        // examples/ の生成例 (gen_*.yaml) を全部 (ジャンルを足しても直さなくてよいように)
        let dir = format!("{}/../../examples", env!("CARGO_MANIFEST_DIR"));
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("gen_") && n.ends_with(".yaml"))
            })
            .collect();
        paths.sort();
        for path in paths {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let s = Score::from_yaml(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let mut heavy = s.clone();
            for (i, t) in heavy.tracks.iter_mut().enumerate() {
                t.fx.insert(
                    0,
                    FxSpec::Eq(Eq {
                        hp: 40.0,
                        mid: 1.0,
                        ..Default::default()
                    }),
                );
                t.fx.insert(
                    1,
                    FxSpec::Comp(Comp {
                        source: if t.name == "kick" { "" } else { "kick" }.into(),
                        ..Default::default()
                    }),
                );
                t.fx.push(match i % 4 {
                    0 => FxSpec::Chorus(Chorus::default()),
                    1 => FxSpec::Flanger(Flanger::default()),
                    2 => FxSpec::Phaser(Phaser::default()),
                    _ => FxSpec::Tremolo(Tremolo::default()),
                });
            }
            let time = |s: &Score| {
                let t0 = std::time::Instant::now();
                let r = render(s).unwrap();
                (
                    t0.elapsed().as_secs_f64(),
                    r.meta.total_frames as f64 / 48_000.0,
                )
            };
            let (t_plain, len) = time(&s);
            let (t_heavy, _) = time(&heavy);
            println!(
                "{name}: {len:.0} 秒, {} トラック: 既存 {t_plain:.2} 秒 / fx 追加 {t_heavy:.2} 秒 (3 分換算 {:.2} 秒)",
                s.tracks.len(),
                t_heavy * 180.0 / len
            );
        }
    }

    /// 打楽器 1 発の拍からの位置 (ms): (主アタック = 5 ms 窓 (中心) の RMS が最大の -3 dB に最初に達する位置, 立ち上がり = 1 ms 窓の RMS が
    /// 最大の -20 dB を最初に超える位置, 重心 = 拍の 80 ms 前から 150 ms 後までのエネルギーの 50% に達する位置。どれも拍の 80 ms 前から探す)。
    /// 2 小節の譜面の 1 小節目 2 拍目 (と block が Some なら同じブロックサイズで) に 1 発置いて描画する
    pub(crate) fn hit_timing(kind: &str, kit: &str, block: Option<usize>) -> (f64, f64, f64) {
        let y = format!(
            "title: t\ngenre: house\nseed: 1\nbars: 2\ntempo: [{{ at: 1, bpm: 140 }}]\n\
             key: [{{ at: 1, root: C, scale: minor }}]\nclips: {{ hit: {{ notes: \". x . .\" }} }}\n\
             tracks:\n  - name: d\n    inst: {{ type: drum, kind: {kind}, kit: {kit} }}\n    volume: 0.3\n    clips: [{{ clip: hit, at: 1 }}]\n"
        );
        let s = Score::from_yaml(&y).unwrap();
        let mut r = Renderer::new(&s).unwrap();
        let beat = r.meta().beats[1] as usize;
        let mut x = vec![];
        let mut buf = vec![0.0; 2 * block.unwrap_or(CTRL * 64)];
        while let n @ 1.. = r.render_block(&mut buf) {
            x.extend(buf[..n * 2].iter().step_by(2).map(|v| *v as f64));
        }
        let sr = SAMPLE_RATE as f64;
        let ms = |i: usize| (i as f64 - beat as f64) / sr * 1000.0;
        let (a, b) = (beat - (0.08 * sr) as usize, beat + (0.15 * sr) as usize);
        let win =
            |w: usize, i: usize| -> f64 { x[i - w / 2..i + w / 2].iter().map(|v| v * v).sum() };
        let w5 = (0.005 * sr) as usize;
        let m5 = (a..b).map(|i| win(w5, i)).fold(0.0, f64::max);
        let main = (a..b).find(|&i| win(w5, i) >= m5 * 0.5).unwrap();
        let w1 = (0.001 * sr) as usize;
        let m1 = (a..b).map(|i| win(w1, i)).fold(0.0, f64::max);
        let onset = (a..b).find(|&i| win(w1, i) > m1 * 0.01).unwrap();
        let tot: f64 = x[a..b].iter().map(|v| v * v).sum();
        let mut acc = 0.0;
        let half = (a..b)
            .find(|&i| {
                acc += x[i] * x[i];
                acc >= tot / 2.0
            })
            .unwrap();
        (ms(main), ms(onset), ms(half))
    }

    /// 全キット (`DrumKit` の serde 名。キットを足したらここにも足す)
    const KITS: [&str; 12] = [
        "basic", "house", "trance", "bigroom", "euro", "chip", "techno", "deep", "dub", "retro",
        "disco", "psy",
    ];

    /// どのキットでもクラップ・スネアの主アタックが拍から ±3 ms、キックから ±3 ms 以内。ブロックサイズで変わらない
    #[test]
    fn hits_on_the_beat() {
        let mut bad = vec![];
        for kit in KITS {
            let kick = hit_timing("kick", kit, None).0;
            for kind in ["clap", "snare"] {
                let t = hit_timing(kind, kit, None);
                if t.0.abs() > 3.0 || (t.0 - kick).abs() > 3.0 {
                    bad.push(format!("{kit} {kind}: {:.1} ms (キック {kick:.1})", t.0));
                }
                if hit_timing(kind, kit, Some(77)) != t {
                    bad.push(format!("{kit} {kind}: ブロックサイズで変わった"));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// キット別のキック・クラップ・スネアの拍からの位置。`--ignored --nocapture` で表を出す
    #[test]
    #[ignore]
    fn hit_timing_report() {
        println!("| kit | 音 | 主アタック (ms) | 立ち上がり (ms) | エネルギー 50% (ms) |");
        for kit in KITS {
            for kind in ["kick", "clap", "snare"] {
                let (m, o, h) = hit_timing(kind, kit, None);
                println!("| {kit} | {kind} | {m:.1} | {o:.1} | {h:.1} |");
            }
        }
    }

    /// 一時: オシレータを trait に移した描画 (ブロック) が、移す前の 1 サンプルずつの描画とビット一致すること (段 3 の区切り A)
    #[test]
    fn osc_trait_matches_legacy() {
        use crate::synth::{
            EnvCurve, FilterMode, Inst, ModDst, ModRoute, ModSrc, SynthParams, Wave,
        };
        const W: [Wave; 10] = [
            Wave::Sine,
            Wave::Saw,
            Wave::Square,
            Wave::Pulse,
            Wave::Triangle,
            Wave::Noise,
            Wave::Lfsr,
            Wave::Fm,
            Wave::Ks,
            Wave::Tri4,
        ];
        let mut rs = 0x1234_5678u32;
        let mut rnd = move || {
            rs ^= rs << 13;
            rs ^= rs >> 17;
            rs ^= rs << 5;
            rs
        };
        let sr = 48000.0;
        let mut cases = 0;
        let mut nan = 0;
        for case in 0..400 {
            let mut p = SynthParams::default();
            p.osc = W[case % 10];
            p.unison = [1, 1, 3, 7, 16][rnd() as usize % 5];
            p.detune = (rnd() % 100) as f32 / 200.0;
            p.detune_shape = [1.0, 1.45, 0.7][rnd() as usize % 3];
            p.spread = (rnd() % 100) as f32 / 100.0;
            p.uni_mix = (rnd() % 100) as f32 / 100.0;
            p.voices = [1, 2, 4, 8][rnd() as usize % 4];
            p.glide = [0.0, 0.03][rnd() as usize % 2];
            p.duty = 0.1 + (rnd() % 80) as f32 / 100.0;
            p.attack = [0.001, 0.02][rnd() as usize % 2];
            p.decay = 0.1 + (rnd() % 50) as f32 / 100.0;
            p.sustain = (rnd() % 100) as f32 / 100.0;
            p.release = [0.01, 0.2][rnd() as usize % 2];
            p.curve = [EnvCurve::Exp, EnvCurve::Lin][rnd() as usize % 2];
            p.osc2 = W[rnd() as usize % 10];
            p.osc2_level = [0.0, 0.3][rnd() as usize % 2];
            p.osc2_pitch = (rnd() % 24) as f32 - 12.0 + 0.07;
            p.sub_wave = W[rnd() as usize % 10];
            p.sub = [0.0, 0.4][rnd() as usize % 2];
            p.noise = [0.0, 0.2][rnd() as usize % 2];
            p.noise_decay = [0.0, 0.05][rnd() as usize % 2];
            p.noise_floor = [0.0, 0.3][rnd() as usize % 2];
            p.fm_ratio = [1.0, 2.0, 3.5][rnd() as usize % 3];
            p.fm_index = (rnd() % 40) as f32 / 10.0;
            p.ks_damp = (rnd() % 100) as f32 / 100.0;
            p.filter.mode = [
                FilterMode::Off,
                FilterMode::Lp,
                FilterMode::Hp,
                FilterMode::Bp,
            ][rnd() as usize % 4];
            p.filter.env = (rnd() % 40) as f32 / 10.0;
            p.filter.lfo_depth = [0.0, 0.5][rnd() as usize % 2];
            if rnd() % 3 == 0 {
                p.arp = vec![0, 4, 7];
            }
            let src = [
                ModSrc::Lfo1,
                ModSrc::Lfo2,
                ModSrc::Env2,
                ModSrc::Velocity,
                ModSrc::Keytrack,
                ModSrc::Random,
            ];
            let dst = [
                ModDst::Pitch,
                ModDst::Pw,
                ModDst::Cutoff,
                ModDst::Amp,
                ModDst::Pan,
                ModDst::Fm,
                ModDst::Decay,
                ModDst::Detune,
            ];
            for _ in 0..rnd() % 4 {
                p.mods.push(ModRoute {
                    src: src[rnd() as usize % 6],
                    dst: dst[rnd() as usize % 8],
                    depth: (rnd() % 200) as f32 / 100.0 - 1.0,
                });
            }
            p.lfo1.rate = 3.0;
            p.lfo2.sync = 0.5;
            p.lfo1.delay = 0.1;
            if p.osc == Wave::Pulse && rnd() % 2 == 0 {
                p.pw_steps = 8;
            }
            // 変わることが分かっている組み合わせ (docs/plugins.md の段 3 の記録): ノイズのオシレータとノイズの同時使用、
            // 段階的なデューティと osc2 の pulse
            if p.osc == Wave::Noise {
                p.noise = 0.0;
            }
            if p.pw_steps > 0 && p.osc2 == Wave::Pulse {
                p.osc2 = Wave::Saw;
            }
            let spec = crate::score::Instrument::Synth(p.clone());
            let seed = rnd();
            let mut a = Inst::new(&spec, seed, sr);
            let mut b = Inst::new(&spec, seed, sr);
            // イベント: 和音・レガート・重なり・奪い合い
            let total = 48000usize * 2;
            let mut evs: Vec<(usize, Option<(u32, f32, bool)>, u32)> = vec![];
            let mut f = 0usize;
            let mut id = 0u32;
            while f < total - 4000 {
                id += 1;
                let len = 500 + rnd() as usize % 12000;
                let midi = 36.0 + (rnd() % 48) as f32 + [0.0, 0.5][rnd() as usize % 2];
                evs.push((f, Some((id, midi, rnd() % 3 == 0)), id));
                evs.push((f + len, None, id));
                f += [0, 1, 37, 700, 3000][rnd() as usize % 5];
            }
            evs.sort_by_key(|e| (e.0, e.1.is_none()));
            let names = [
                "duty",
                "fm_index",
                "fm_ratio",
                "ks_damp",
                "detune",
                "osc2_level",
                "sub",
                "noise",
                "filter.cutoff",
                "osc2_pitch",
            ];
            let (mut oa, mut ob) = (vec![0f32; 2 * total], vec![0f32; 2 * total]);
            let (mut ea, mut eb) = (0, 0);
            let mut pos = 0;
            while pos < total {
                let ctx = Ctx {
                    sr,
                    spb: if pos < total / 2 { 24000.0 } else { 19200.0 },
                    beat: pos as f64 / 24000.0,
                    frame: pos as u64,
                };
                if rnd() % 8 == 0 {
                    let k = names[rnd() as usize % names.len()];
                    let k = if p.osc == Wave::Noise && k == "noise" {
                        "sub"
                    } else {
                        k
                    };
                    let v = (rnd() % 1000) as f32 / 1000.0
                        * if k == "filter.cutoff" { 5000.0 } else { 1.2 };
                    a.set(k, v);
                    b.set(k, v);
                }
                a.control(&ctx);
                b.control(&ctx);
                let end = (pos + CTRL).min(total);
                // 移す前: 1 サンプルずつ
                for fr in pos..end {
                    while ea < evs.len() && evs[ea].0 <= fr {
                        match evs[ea].1 {
                            Some((id, midi, legato)) => {
                                a.note_on(id, Some(midi), 0.8, legato, 1000, 0)
                            }
                            None => a.note_off(evs[ea].2),
                        }
                        ea += 1;
                    }
                    (oa[2 * fr], oa[2 * fr + 1]) = a.next();
                }
                // 移した後: イベントとばらした長さで区切ったブロック
                let mut fr = pos;
                while fr < end {
                    let mut stop = (fr + 1 + rnd() as usize % CTRL).min(end);
                    while eb < evs.len() && evs[eb].0 <= fr {
                        match evs[eb].1 {
                            Some((id, midi, legato)) => {
                                b.note_on(id, Some(midi), 0.8, legato, 1000, 0)
                            }
                            None => b.note_off(evs[eb].2),
                        }
                        eb += 1;
                    }
                    if eb < evs.len() {
                        stop = stop.min(evs[eb].0);
                    }
                    let (mut l, mut r) = ([0f32; CTRL], [0f32; CTRL]);
                    b.render(&mut l[..stop - fr], &mut r[..stop - fr]);
                    for i in 0..stop - fr {
                        (ob[2 * (fr + i)], ob[2 * (fr + i) + 1]) = (l[i], r[i]);
                    }
                    fr = stop;
                }
                pos = end;
            }
            let bad = oa
                .iter()
                .zip(&ob)
                .position(|(x, y)| x != y && !(x.is_nan() && y.is_nan()));
            assert!(
                bad.is_none(),
                "case {case} ({:?}) sample {:?}: {:?}",
                p,
                bad,
                bad.map(|i| (oa[i], ob[i]))
            );
            assert!(oa.iter().any(|x| *x != 0.0), "case {case}: 無音");
            cases += 1;
            nan += oa.iter().any(|x| x.is_nan()) as usize;
        }
        eprintln!("NaN を含む: {nan} / 400");
        assert_eq!(cases, 400);
    }
}
