//! レンダラ: `Score` → 48 kHz ステレオ f32 PCM (インターリーブ) + DJ 用メタデータ。
//!
//! [`Renderer::render_block`] を繰り返し呼ぶとインクリメンタルにレンダリングできる。
//! 中断は呼ぶのをやめる (drop する) だけ、スロットリングは呼び出し側がブロック間で sleep する。
//! 制御レート処理 (オートメーション・係数更新) は絶対サンプル位置の 32 サンプル境界で行うので、
//! ブロックサイズに関係なく同じ譜面からは同じ PCM が出る。
//! 譜面は描画の開始時に配線 (ノードの並び) に下ろし (`lower`。docs/node_graph.md 4.13 の対応)、配線のエンジン (`graph`) が
//! `SEG` (8192 フレーム) のチャンクごとに描く。入力の描き終わったノードから並列に描ける ([`Renderer::set_threads`])。
//! スレッド数・チャンクの大きさで PCM は変わらない。

use crate::fx::FxSpec;
use crate::graph::Graph;
use crate::score::{
    Curve, KeyChange, Placement, Pos, ResolvedChord, Root, Scale, Score, SectionKind, Token,
    Transform, degree_to_midi,
};
use crate::synth::param_index;
use ibgm_sdk::{BlockEvent, MAX_BLOCK};

pub const SAMPLE_RATE: u32 = 48_000;

/// 非正規化数を 0 に落とすか (既定 true。`bench --no-ftz` で比べるときだけ false にする)
pub static FLUSH_DENORMALS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

/// 非正規化数のガード: 生きている間、このスレッドの x86-64 の MXCSR に FTZ (flush-to-zero) と
/// DAZ (denormals-are-zero) を立て、drop で元に戻す。
///
/// リバーブのコム / オールパス、biquad、SVF、ディレイの帰還などは入力が無音になると状態が指数的に減衰して
/// 非正規化数に落ち、丸めでそこに張り付く (最小の非正規化数 × 0.84 は丸めで同じ値に戻る)。x86 は非正規化数の
/// 演算をマイクロコードで処理するので 1 演算あたり大幅に遅くなる。曲の途中で鳴らなくなったトラックの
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
/// 1 回に描く長さ (`MAX_BLOCK`) の中の制御ブロックの数
pub(crate) const SUB: usize = MAX_BLOCK / CTRL;

/// 音源・エフェクトに 1 回で渡す出来事の列 (`(ブロックの頭からの位置, 出来事)`)
pub(crate) type Events = Vec<(u32, BlockEvent)>;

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
    /// ジャンルでの呼び名 (譜面の `Section::label`。表示用。無ければ空)
    pub label: String,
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
pub(crate) struct Timeline {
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
    pub(crate) fn at_frame(&self, frame: u64) -> (f64, f64) {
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
pub(crate) enum Ev {
    On {
        id: u32,
        midi: Option<f32>,
        vel: f32,
        legato: bool,
        len: u32,
    },
    Off {
        id: u32,
    },
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Event {
    pub(crate) frame: u64,
    pub(crate) ev: Ev,
}

impl Ev {
    /// 音源に渡す出来事
    pub(crate) fn block(self) -> BlockEvent {
        match self {
            Ev::On {
                id,
                midi,
                vel,
                legato,
                len,
            } => BlockEvent::NoteOn {
                id,
                midi,
                vel,
                legato,
                len,
            },
            Ev::Off { id } => BlockEvent::NoteOff(id),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Target {
    Volume,
    Pan,
    /// fx の前の入力ゲイン (0〜1)。0 で直接音だけ止まり、リバーブ・ディレイの余韻は残る
    Input,
    /// 音源のパラメータ (`InstrumentRt::set` の番号)
    Inst(usize),
    Fx(usize, String),
}

pub(crate) struct Lane {
    /// 出力の名前 (配置の `out:`)
    pub(crate) param: String,
    /// (サンプル位置, 値, 次の点まで指数補間するか)
    pts: Vec<(u64, f32, bool)>,
    i: usize,
}

impl Lane {
    pub(crate) fn value(&mut self, pos: u64) -> Option<f32> {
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

/// "volume" / "pan" / "input" / "fx.<種類か番号>.<名前>" / それ以外は音源のプロパティ (作曲のまとまりの `param:`)
pub(crate) fn parse_target(
    param: &str,
    fx: &[FxSpec],
    inst: Option<&crate::score::Instrument>,
) -> Result<Target, String> {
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
    inst.and_then(|i| param_index(i, param))
        .map(Target::Inst)
        .ok_or_else(|| format!("param '{param}': オートメーションできないプロパティです"))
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

/// 譜面を解決した結果の時間軸情報
pub(crate) struct Resolved<'a> {
    score: &'a Score,
    pub(crate) tl: Timeline,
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
    pub(crate) fn events(
        &self,
        ps: &[Placement],
        total: u64,
        path: &str,
    ) -> Result<Vec<Event>, String> {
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
                            let (root, scale) = self.key(b + p.ahead);
                            let chord = Self::at(&self.chords, b + p.ahead);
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

    /// env clip の配置 → オートメーションレーン (出力の名前 `out:` ごとに 1 本、最初に現れた順)
    pub(crate) fn lanes(&self, ps: &[Placement], path: &str) -> Result<Vec<Lane>, String> {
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
                    lanes.push(Lane {
                        param: param.clone(),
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

/// インクリメンタルレンダラ。譜面を配線 (`lower`) に下ろし、配線のエンジン (`graph`) で描く
pub struct Renderer {
    tl: Timeline,
    /// 配線の確定で見つけた警告 (描画は続ける。docs/node_graph.md 4.12)
    warnings: Vec<String>,
    meta: RenderMeta,
    graph: Graph,
    /// 出力の遅れ (renderer の入力の遅れ。トラックのチェーン・マスターのエフェクト・先読みの和)。描いた頭のこの長さを捨て、
    /// 終わりを同じだけ長く描く (拍の位置を譜面どおりにする)
    head: u64,
    /// 描き終えたフレーム数 (渡し終えた `pos` より `head` だけ先へ進む)
    rpos: u64,
    /// 渡し終えたフレーム数
    pos: u64,
    sr: f32,
    /// 描いた区間 (インターリーブ、チャンクの長さ) と、その中の渡し終えた位置・長さ
    buf: Vec<f32>,
    buf_at: usize,
    buf_len: usize,
    /// チャンクの長さ (フレーム、`MAX_BLOCK` の倍数)
    chunk: usize,
}

/// 1 回にまとめて描く長さ (フレーム、`MAX_BLOCK` の倍数)。ノードの並列はこの区間ごとに割り振る
/// (短いと待ち合わせの割合が増え、長いとノードごとの出力の置き場が増える: ステレオの出力 1 本で 64 KiB)
pub(crate) const SEG: usize = 32 * MAX_BLOCK;

/// アプリの既定の描画スレッド数: 使えるコア数 − 1 (下限 1) と 2 の小さい方
/// (ゲームや配信ソフトと同じ機械で動くので控えめに)
pub fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .saturating_sub(1)
        .clamp(1, 2)
}

/// 一括レンダリングの結果
pub struct Rendered {
    /// インターリーブのステレオ (L, R, L, R, ...)
    pub pcm: Vec<f32>,
    pub meta: RenderMeta,
    /// renderer に届いた NaN・無限大の数 (その値は 0 にした。docs/node_graph.md 10.3 の N1)
    pub nonfinite: u64,
    /// 配線の確定で見つけた警告 ([`Renderer::warnings`])
    pub warnings: Vec<String>,
}

/// 譜面を一括でレンダリングする (1 スレッド)
pub fn render(score: &Score) -> Result<Rendered, String> {
    render_with(score, 1, || {})
}

/// 譜面を一括でレンダリングする (`threads` と `init` は [`Renderer::set_threads`])
pub fn render_with(
    score: &Score,
    threads: usize,
    init: impl Fn() + Send + Sync + 'static,
) -> Result<Rendered, String> {
    let mut r = Renderer::new(score)?;
    r.set_threads(threads, init);
    let mut pcm = vec![0.0; r.total_frames() as usize * 2];
    r.render_block(&mut pcm);
    Ok(Rendered {
        pcm,
        nonfinite: r.nonfinite(),
        warnings: r.warnings.clone(),
        meta: r.meta,
    })
}

/// 譜面を検証し、時間軸・キー・コードを解決する。曲の長さ (フレーム) も返す
pub(crate) fn resolve(score: &Score) -> Result<(Resolved<'_>, u64), String> {
    score.validate()?;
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
    Ok((res, total))
}

fn meta_of(score: &Score, res: &Resolved, total: u64) -> RenderMeta {
    let tl = &res.tl;
    RenderMeta {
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
                label: s.label.clone(),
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
    }
}

impl Renderer {
    /// 譜面を検証し、配線に下ろして音源・エフェクトを準備する (メタデータはこの時点で確定)
    #[cfg_attr(target_arch = "wasm32", optimize(size))]
    pub fn new(score: &Score) -> Result<Renderer, String> {
        Self::with_chunk(score, SEG)
    }

    fn with_chunk(score: &Score, chunk: usize) -> Result<Renderer, String> {
        Self::build(score, chunk, crate::graph::BUDGET, |_| {})
    }

    /// `chunk` はチャンクの長さの上限 (出力のバッファが予算 `budget` バイトを超えるなら短くする)。
    /// `edit` は下ろした配線を描く前に書き換える (テストがノードを挟むため)
    fn build(
        score: &Score,
        chunk: usize,
        budget: usize,
        edit: impl FnOnce(&mut Vec<crate::graph::NodeDef>),
    ) -> Result<Renderer, String> {
        let sr = SAMPLE_RATE as f32;
        let (res, total) = resolve(score)?;
        let (mut defs, warnings) = crate::lower::lower(score, &res, total, sr)?;
        edit(&mut defs);
        let graph = Graph::with_budget(defs, chunk, budget)?;
        let chunk = graph.chunk();
        Ok(Renderer {
            warnings,
            meta: meta_of(score, &res, total),
            tl: res.tl,
            head: graph.head() as u64,
            graph,
            rpos: 0,
            pos: 0,
            sr,
            buf: vec![0.0; 2 * chunk],
            buf_at: 0,
            buf_len: 0,
            chunk,
        })
    }

    pub fn meta(&self) -> &RenderMeta {
        &self.meta
    }

    /// 配線の確定で見つけた警告 (renderer の直前が limiter でない、など。呼び出し側が標準エラーや GUI に 1 回出す)
    pub fn warnings(&self) -> &[String] {
        &self.warnings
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

    /// ここまでに renderer に届いた NaN・無限大の数 (その値は 0 にして渡した。docs/node_graph.md 10.3 の N1)
    pub fn nonfinite(&self) -> u64 {
        self.graph.nonfinite()
    }

    /// 描画のスレッド数 (呼び出し側のスレッドを含む。1 なら呼び出し側だけで描き、スレッドを起動しない)。
    /// 入力の描き終わったノードから空いたスレッドで描くので、どのスレッド数でも PCM は同じ。ワーカーは `init`
    /// (優先度の設定など) を最初に呼び、この `Renderer` の drop まで生きる。同時に描けるノードの数より多いスレッドは立てない
    pub fn set_threads(&mut self, n: usize, init: impl Fn() + Send + Sync + 'static) {
        self.graph.set_threads(n, init);
    }

    /// `out` (インターリーブ L/R) を埋め、書いたフレーム数を返す。曲の終端に達したら 0。
    /// ヒープ確保は区間 (チャンク) ごとの小さなもの (仕事の受け渡し) と、出来事の列が最初に伸びるときだけ。
    pub fn render_block(&mut self, out: &mut [f32]) -> usize {
        self.deliver(out, |_, _, _, _| {})
    }

    /// `out` を描いた区間から埋める。`stem(位置, 渡す区間の中の位置, 長さ)` は計測用
    fn deliver(
        &mut self,
        out: &mut [f32],
        mut stem: impl FnMut(&Self, usize, usize, usize),
    ) -> usize {
        let _ftz = FtzGuard::new();
        let frames = ((out.len() / 2) as u64).min(self.meta.total_frames - self.pos) as usize;
        let mut done = 0;
        while done < frames {
            if self.buf_at == self.buf_len {
                self.render_seg();
            }
            let k = (self.buf_len - self.buf_at).min(frames - done);
            let b = &self.buf[self.buf_at * 2..(self.buf_at + k) * 2];
            out[done * 2..(done + k) * 2].copy_from_slice(b);
            stem(self, done, self.buf_at, k);
            self.buf_at += k;
            self.pos += k as u64;
            done += k;
        }
        frames
    }

    /// 計測用 (テスト専用): `render_block` と同じ出力を `out` に書き、トラック `ti` の寄与 (volume / pan 後・マスター前。
    /// マスターの mixer の入力 `in[ti]` を遅れを揃えた後で読む) を `stems[group[ti]]` (インターリーブ L/R、`out` と同じ長さ) に足す。
    /// `group[ti]` が `stems.len()` 以上なら捨てる。マスター前の合計は全トラックを同じグループにすれば得られる。曲頭からこれだけで描くこと
    #[cfg(any(test, feature = "test-util"))]
    #[doc(hidden)]
    pub fn render_stems(
        &mut self,
        out: &mut [f32],
        group: &[usize],
        stems: &mut [Vec<f32>],
    ) -> usize {
        self.render_inputs("master", out, group, stems)
    }

    /// [`Self::render_stems`] をマスターの mixer ではなくノード `id` の入力で (`master/limit` ならリミッタに入る音)
    #[cfg(any(test, feature = "test-util"))]
    #[doc(hidden)]
    pub fn render_inputs(
        &mut self,
        id: &str,
        out: &mut [f32],
        group: &[usize],
        stems: &mut [Vec<f32>],
    ) -> usize {
        let frames = (out.len() / 2).min((self.meta.total_frames - self.pos) as usize);
        for s in stems.iter_mut() {
            s[..frames * 2].fill(0.0);
        }
        let wires = self.graph.wires(id);
        // 描いた後で読むので、入力の置き場は返さない
        self.graph.pin_inputs(id);
        self.deliver(out, |me, done, at, k| {
            // mixer のポートは in[0..n] の後に weight[0..n] (トラックは in の分だけ)
            for (&g, w) in group.iter().zip(&wires) {
                if let (Some(s), Some(w)) = (stems.get_mut(g), w) {
                    me.graph.read(*w, |b| {
                        let [l, r] = b else {
                            unreachable!("入力はステレオ")
                        };
                        for i in 0..k {
                            s[(done + i) * 2] += l[at + i];
                            s[(done + i) * 2 + 1] += r[at + i];
                        }
                    });
                }
            }
        })
    }

    /// 次のチャンク (曲の終わりでは残り) を `buf` に描く
    fn render_seg(&mut self) {
        let p0 = self.rpos;
        let n = (self.meta.total_frames + self.head - p0).min(self.chunk as u64) as usize;
        // 制御ブロックの頭ごとのテンポ (音楽の時刻で。ノードごとの揃えはエンジンが)
        let (tl, sr) = (&self.tl, self.sr);
        let ctx = |frame| {
            let (beat, bpm) = tl.at_frame(frame);
            Ctx {
                sr,
                spb: (60.0 / bpm) as f32 * sr,
                beat,
                frame,
            }
        };
        self.graph.run(p0, n, ctx, &mut self.buf);
        self.rpos += n as u64;
        (self.buf_at, self.buf_len) = (self.head.saturating_sub(p0).min(n as u64) as usize, n);
    }
}

pub(crate) fn balance(vol: f32, pan: f32) -> (f32, f32) {
    let pan = pan.clamp(-1.0, 1.0);
    (vol * (1.0 - pan).min(1.0), vol * (1.0 + pan).min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draft::Draft;

    /// テストの譜面 (配線の形か、作曲のまとまり) を配線の譜面にする
    trait ToScore {
        fn score(&self) -> Result<Score, String>;
    }
    impl ToScore for Score {
        fn score(&self) -> Result<Score, String> {
            Ok(self.clone())
        }
    }
    impl ToScore for Draft {
        fn score(&self) -> Result<Score, String> {
            self.lower()
        }
    }
    /// 作曲のまとまりを読む (古い形はそのまま、配線の形は [`Draft::lift`] で戻す)
    fn draft(y: &str) -> Result<Draft, String> {
        if Draft::is_old(y) {
            Draft::from_yaml(y)
        } else {
            Draft::lift(&Score::from_yaml(y)?)
        }
    }
    fn low(s: &impl ToScore) -> Score {
        s.score().unwrap()
    }
    fn render(s: &impl ToScore) -> Result<Rendered, String> {
        super::render(&s.score()?)
    }
    fn renderer(s: &impl ToScore) -> Result<Renderer, String> {
        Renderer::new(&s.score()?)
    }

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
        let bad = EXAMPLE.replace("{clip: hit, at: 17}", "{clip: nothing, at: 17}");
        let e = Score::from_yaml(&bad).unwrap_err();
        assert!(e.contains("nodes[22] (crash).clips[1]"), "{e}");
        let bad = EXAMPLE.replace("auto: {duty: chiparp:duty}", "auto: {dutyy: chiparp:duty}");
        let e = renderer(&Score::from_yaml(&bad).unwrap()).err().unwrap();
        assert!(e.contains("auto.dutyy"), "{e}");
    }

    #[test]
    fn bar_to_sample_with_tempo_and_meter_changes() {
        let mut s = draft(EXAMPLE).unwrap();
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
        let r = renderer(&s).unwrap();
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
        let mut r = renderer(&s).unwrap();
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
        let mut s = draft(EXAMPLE).unwrap();
        for t in &mut s.tracks {
            if t.name != "pad" && t.name != "kick" {
                t.clips.clear();
            }
        }
        s.tracks[0].volume = 0.0;
        let rms = |s: &Draft| {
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
        let mut r = renderer(&s).unwrap();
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
    fn one_track(inst: &str, fx: &str) -> Draft {
        draft(&format!(
            "title: t\ngenre: pianohouse\nbars: 2\ntempo: [{{ at: 1, bpm: 120 }}]\n\
             key: [{{ at: 1, root: C, scale: major }}]\n\
             clips: {{ n: {{ notes: \"1@127 . . .\" }}, k: {{ notes: x x x x }} }}\n\
             tracks:\n\
             - {{ name: kick, inst: {{ type: drum }}, volume: 0, clips: [{{ clip: k, at: 1, loop: 2 }}] }}\n\
             - {{ name: a, inst: {inst}, fx: [{fx}], clips: [{{ clip: n, at: 1 }}] }}\n"
        ))
        .unwrap()
    }

    /// トラック a の 1 拍目の L チャンネル
    fn first_beat(s: &impl ToScore) -> Vec<f32> {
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
        assert!(renderer(&s).err().unwrap().contains("循環"));
        let s = one_track("{ type: synth }", "{ type: comp, source: a }");
        assert!(renderer(&s).is_err());
    }

    /// サイドチェインを 3 段 (kick → bass → lead) にし、マスターの comp も kick で検出する譜面。
    /// 遅れの揃えも通るよう、lead の歪みを 4 倍のオーバーサンプリングにし、マスターを先読みのリミッタにする
    fn wired_score() -> Draft {
        let mut s = draft(EXAMPLE).unwrap();
        let comp = |src: &str| -> FxSpec {
            serde_saphyr::from_str(&format!(
                "{{ type: comp, source: {src}, threshold: -30, ratio: 8 }}"
            ))
            .unwrap()
        };
        for (t, src) in [("bass", "kick"), ("pad", "kick"), ("lead", "bass")] {
            let t = s.tracks.iter_mut().find(|x| x.name == t).unwrap();
            t.fx.push(comp(src));
        }
        s.master.fx.push(comp("kick"));
        let lead = s.tracks.iter_mut().find(|x| x.name == "lead").unwrap();
        lead.fx
            .push(serde_saphyr::from_str("{ type: drive, oversample: true }").unwrap());
        s.master.lookahead = true;
        s
    }

    /// スレッド数 (1・2・3・4) と渡すブロックの大きさを変えても PCM が 1 ビットも変わらない
    #[test]
    fn threads_do_not_change_pcm() {
        let s = wired_score();
        let base = render(&s).unwrap().pcm;
        for threads in [2, 3, 4] {
            let mut r = renderer(&s).unwrap();
            r.set_threads(threads, || {});
            assert_eq!(r.graph.workers(), threads - 1);
            let mut pcm = vec![];
            let mut buf = vec![0.0; 2 * 3000];
            while let n @ 1.. = r.render_block(&mut buf) {
                pcm.extend_from_slice(&buf[..n * 2]);
            }
            assert!(pcm == base, "{threads} スレッドで PCM が変わった");
        }
    }

    /// チャンクの大きさ (エンジンが 1 回に描く長さ) を変えても PCM が 1 ビットも変わらない
    #[test]
    fn chunk_size_does_not_change_pcm() {
        let s = wired_score();
        let base = render(&s).unwrap().pcm;
        for chunk in [MAX_BLOCK, 3 * MAX_BLOCK] {
            let mut r = Renderer::with_chunk(&low(&s), chunk).unwrap();
            let mut pcm = vec![0.0; r.total_frames() as usize * 2];
            r.render_block(&mut pcm);
            assert!(pcm == base, "チャンク {chunk} で PCM が変わった");
        }
    }

    /// 遅れを足しても音は変わらない (N4・D8): 1 トラック (bass。サイドチェインの検出元でも掛かる側でもある) の音源の後に、
    /// 遅れだけを宣言するノード (CTRL の倍数でない長さ。クラップの前打ちより長くし、曲全体の遅れも変える) を挟んでも、PCM が 1 ビットも変わらない
    #[test]
    fn added_latency_does_not_change_pcm() {
        use crate::graph::{Buf, Chunk, Kind, Node, NodeDef, Port, Ref};
        /// 入力を d サンプル遅らせ、その遅れを宣言する
        struct Late(Vec<[f32; 2]>, usize);
        impl Node for Late {
            fn inputs(&self) -> Vec<Port> {
                vec![Port {
                    name: "audio".into(),
                    kind: Kind::Stereo,
                }]
            }
            fn outputs(&self) -> Vec<(String, Kind)> {
                vec![("audio".into(), Kind::Stereo)]
            }
            fn latency(&self) -> usize {
                self.0.len()
            }
            fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
                let (Some(Buf::Value(x)), Buf::Value(y)) = (ins[0], &mut outs[0]) else {
                    unreachable!()
                };
                for i in 0..ch.n {
                    let v = std::mem::replace(&mut self.0[self.1], [x[0][i], x[1][i]]);
                    (y[0][i], y[1][i]) = (v[0], v[1]);
                    self.1 = (self.1 + 1) % self.0.len();
                }
            }
        }
        let s = wired_score();
        let base = render(&s).unwrap().pcm;
        let mut r = Renderer::build(&low(&s), SEG, crate::graph::BUDGET, |defs| {
            for d in defs.iter_mut() {
                for (_, r) in d.ins.iter_mut().filter(|(_, r)| r.node == "bass/inst") {
                    *r = Ref::to("bass/late");
                }
            }
            defs.push(NodeDef {
                id: "bass/late".into(),
                at: defs.len(),
                node: Box::new(Late(vec![[0.0; 2]; 2000], 0)),
                ins: vec![("audio".into(), Ref::to("bass/inst"))],
            });
        })
        .unwrap();
        assert!(r.head > renderer(&s).unwrap().head);
        let mut pcm = vec![0.0; r.total_frames() as usize * 2];
        r.render_block(&mut pcm);
        assert!(pcm == base, "遅れを足すと PCM が変わった");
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
        assert_eq!(draft(&yaml).unwrap(), s);
        let fx = &s.tracks[1].fx;
        assert!(parse_target("fx.hardclip.ceiling", fx, None).is_ok());
        assert!(parse_target("fx.hardclip.ceil", fx, None).is_err());
        // 4 倍オーバーサンプリング: 同じように潰れて (RMS は 0.05 前後)、書き出しにも残る
        let os = one_track(
            osc,
            "{ type: hardclip, drive: 8, ceiling: 0.05, oversample: true }",
        );
        let r = rms_of(&first_beat(&os));
        assert!((0.04..0.055).contains(&r), "{r}");
        let yaml = os.to_yaml().unwrap();
        assert!(yaml.contains("oversample: true"), "{yaml}");
        assert_eq!(draft(&yaml).unwrap(), os);
    }

    /// マスターの `lookahead: true`: 書き出しに残る。天井より下の音は変わらない (遅れは頭を詰めて消す)、大きい音も天井以下
    #[test]
    fn lookahead_limiter_from_score() {
        let with = |s: &Draft| {
            let mut s = s.clone();
            s.master.lookahead = true;
            s
        };
        let mut quiet = one_track("{ type: synth, osc: sine }", "");
        quiet.tracks[1].volume = 0.5;
        let s = with(&quiet);
        let yaml = s.to_yaml().unwrap();
        assert!(yaml.contains("lookahead: true"), "{yaml}");
        assert!(!quiet.to_yaml().unwrap().contains("lookahead"));
        assert_eq!(draft(&yaml).unwrap(), s);
        assert_eq!(first_beat(&quiet), first_beat(&s));
        let ceiling = 10f32.powf(-1.0 / 20.0);
        let loud = with(&one_track(
            "{ type: synth, osc: saw }",
            "{ type: drive, amount: 4 }",
        ));
        let b = first_beat(&loud);
        let peak = b.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!(peak <= ceiling && peak > ceiling * 0.9, "{peak}");
    }

    /// チェーンの遅れ (`oversample` の段・シンセの `oversample`・マスターの先読み) は描画で揃える: 自分・別のトラックの
    /// oversample、先読みのどれを使っても、拍の頭の立ち上がりの位置は使わない譜面と同じ (±1 サンプル)。長さも同じ
    #[test]
    fn latency_keeps_beats_in_place() {
        let score_with = |fx: &str, kick_fx: &str, la: bool, inst: &str| {
            let mut s = draft(&format!(
                "title: t\ngenre: pianohouse\nbars: 2\ntempo: [{{ at: 1, bpm: 120 }}]\n\
                 key: [{{ at: 1, root: C, scale: major }}]\n\
                 clips: {{ n: {{ notes: \"1:8 . 1 . 1 . 1 .\" }}, k: {{ notes: x x x x }} }}\n\
                 tracks:\n\
                 - {{ name: kick, inst: {{ type: drum }}, volume: 0, fx: [{kick_fx}], clips: [{{ clip: k, at: 1, loop: 2 }}] }}\n\
                 - {{ name: a, inst: {{ type: synth, attack: 0.001{inst} }}, volume: 0.3, fx: [{fx}], clips: [{{ clip: n, at: 1, loop: 2 }}] }}\n"
            ))
            .unwrap();
            s.master.lookahead = la;
            s
        };
        let score = |fx: &str, kick_fx: &str, la: bool| score_with(fx, kick_fx, la, "");
        // 拍ごとの立ち上がり (拍の 10 ms 前から探し、最大の 5 % を越えた所)
        let onsets = |s: &Draft| {
            let pcm = render(s).unwrap().pcm;
            let x: Vec<f32> = pcm.iter().step_by(2).copied().collect();
            let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
            let on = (0..8)
                .map(|k| {
                    let b = (k * 24_000usize).saturating_sub(480);
                    b + x[b..].iter().position(|v| v.abs() > peak * 0.05).unwrap()
                })
                .collect::<Vec<_>>();
            (on, x.len())
        };
        let (drive, os) = (
            "{ type: drive, amount: 2 }",
            "{ type: drive, amount: 2, oversample: true }",
        );
        let (base, len) = onsets(&score(drive, "", false));
        assert!(
            base.iter()
                .enumerate()
                .all(|(k, &f)| f.abs_diff(k * 24_000) < 100),
            "{base:?}"
        );
        for (fx, kick_fx, la) in [
            (os, "", false),
            (drive, os, false),
            (drive, "", true),
            (os, os, true),
        ] {
            let (on, n) = onsets(&score(fx, kick_fx, la));
            assert_eq!(n, len);
            let ok = on.iter().zip(&base).all(|(a, b)| a.abs_diff(*b) <= 1);
            assert!(ok, "{fx} / {kick_fx} / {la}: {on:?} {base:?}");
        }
        // シンセの oversample (単独・歪みの oversample と重ねる)
        for fx in [drive, os] {
            let (on, n) = onsets(&score_with(fx, "", false, ", oversample: true"));
            assert_eq!(n, len);
            let ok = on.iter().zip(&base).all(|(a, b)| a.abs_diff(*b) <= 1);
            assert!(ok, "synth oversample / {fx}: {on:?} {base:?}");
        }
    }

    /// 音源プラグイン fm4: 譜面から鳴る、往復が安定、オートメーションが届く、`type:` が先頭でなくても読める
    #[test]
    fn fm4_plugin_from_score() {
        let inst = "{ type: fm4, algo: 7, op1_ratio: 3.5, feedback: 0.4 }";
        let s = one_track(inst, "");
        let a = first_beat(&s);
        assert!(
            rms_of(&a) > 0.02 && a.iter().all(|x| x.is_finite()),
            "{}",
            rms_of(&a)
        );
        let yaml = s.to_yaml().unwrap();
        assert!(
            yaml.contains("type: fm4\n    algo: 7\n    feedback: 0.4\n    op1_ratio: 3.5\n"),
            "{yaml}"
        );
        let back = draft(&yaml).unwrap();
        assert_eq!(back, s);
        assert_eq!(back.to_yaml().unwrap(), yaml);
        // type が先頭でない手書き (組み込みも同じ扱い)
        let late = one_track("{ op1_ratio: 3.5, algo: 7, feedback: 0.4, type: fm4 }", "");
        assert_eq!(late.tracks[1].inst, s.tracks[1].inst);
        let late = one_track("{ preset: pad, type: synth, filter: { cutoff: 900 } }", "");
        let early = one_track("{ type: synth, preset: pad, filter: { cutoff: 900 } }", "");
        assert_eq!(late.tracks[1].inst, early.tracks[1].inst);
        // オートメーション: キャリア (algo 7 の op2・3・4) のレベルを 0 にすると無音
        let auto =
            draft(&yaml.replacen("clips:\n  k:", "clips:\n  z: {env: 0=0 8=0}\n  k:", 1)).unwrap();
        let mut auto = auto;
        for n in ["op2_level", "op3_level", "op4_level"] {
            let mut p = auto.tracks[1].clips[0].clone();
            p.clip = "z".into();
            p.param = Some(n.into());
            auto.tracks[1].clips.push(p);
        }
        let x = first_beat(&auto);
        assert!(rms_of(&x[2400..]) < 1e-6, "{}", rms_of(&x[2400..]));
        let t = &s.tracks[1];
        assert!(parse_target("op1_level", &t.fx, Some(&t.inst)).is_ok());
        assert!(parse_target("op1_levl", &t.fx, Some(&t.inst)).is_err());
        // algo は整数なのでオートメーションできない
        assert!(parse_target("algo", &t.fx, Some(&t.inst)).is_err());
    }

    /// 知らない音源・知らないパラメータ・範囲外の algo は、項目名と場所の分かるエラー
    #[test]
    fn unknown_inst_or_param_is_a_located_error() {
        for (inst, want) in [
            ("{ type: fm5 }", vec!["`fm5`", "`fm4`", "`synth`"]),
            (
                "{ type: fm4, op1_ratoi: 2 }",
                vec!["`op1_ratoi`", "`op1_ratio`"],
            ),
            ("{ type: fm4, algo: 1.5 }", vec!["1.5"]),
            ("{ type: synth, presett: pad }", vec!["`presett`"]),
        ] {
            let y = format!(
                "title: t\ngenre: pianohouse\nbars: 1\ntempo: [{{ at: 1, bpm: 120 }}]\nkey: [{{ at: 1, root: C, scale: major }}]\n\
                 clips: {{ n: {{ notes: \"1\" }} }}\ntracks:\n- {{ name: a, inst: {inst}, clips: [{{ clip: n, at: 1 }}] }}\n"
            );
            let e = Draft::from_yaml(&y).unwrap_err();
            assert!(e.contains("line 8"), "{inst}: {e}");
            for w in want {
                assert!(e.contains(w), "{inst}: {e}");
            }
        }
        let Err(e) = render(&one_track("{ type: fm4, algo: 9 }", "")) else {
            panic!("algo 9 が通った")
        };
        assert!(e.contains("nodes[4] (a/inst)") && e.contains("algo"), "{e}");
    }

    /// 第三者の音源の出力が NaN・過大なら、その区間を無音にする
    #[test]
    fn plugin_inst_output_is_guarded() {
        use ibgm_sdk::{Instrument as Rt, InstrumentKind, ParamDesc, ParamMap};
        struct Bad;
        struct BadRt(u32);
        impl InstrumentKind for Bad {
            fn name(&self) -> &str {
                "test/bad"
            }
            fn params(&self) -> &[ParamDesc] {
                &[]
            }
            fn create(&self, _: &ParamMap, _: f32, _: u32) -> Result<Box<dyn Rt>, String> {
                Ok(Box::new(BadRt(0)))
            }
        }
        /// 1 回目は NaN、2 回目は過大、3 回目からは 0.5
        impl Rt for BadRt {
            fn note_on(&mut self, _: u32, _: Option<f32>, _: f32, _: bool, _: u32) {}
            fn set(&mut self, _: usize, _: f32) {}
            fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
                self.0 += 1;
                l.fill(0.5);
                r.fill(0.5);
                match self.0 {
                    1 => l[3] = f32::NAN,
                    2 => r[0] = 100.0,
                    _ => {}
                }
            }
        }
        static BAD: Bad = Bad;
        let spec = crate::score::Instrument::Plugin(crate::score::PluginInst {
            kind: &BAD,
            params: ParamMap(vec![]),
        });
        let mut inst = crate::synth::new_instrument(&spec, 1, 48000.0).unwrap();
        let (mut l, mut r) = ([0f32; 32], [0f32; 32]);
        for want in [0.0, 0.0, 0.5] {
            inst.render(&mut l, &mut r);
            assert!(l.iter().chain(&r).all(|x| *x == want), "{l:?}");
        }
    }

    /// 知らない種類・知らないパラメータは、項目名と場所の分かるエラー
    #[test]
    fn unknown_fx_or_param_is_a_located_error() {
        let read = |fx: &str| {
            let fx = fx.trim_matches(['{', '}', ' ']).replace(", ", "\n  ");
            Score::from_yaml(&EXAMPLE.replace("type: duck\n  depth: 0.8\n  release: 0.45", &fx))
                .unwrap_err()
        };
        for (fx, want) in [
            ("{ type: hardclp }", ["`hardclp`", "`hardclip`"]),
            ("{ type: hardclip, driv: 2 }", ["`driv`", "`drive`"]),
            ("{ type: hardclip, drive: x }", ["\"x\"", "f32"]),
            ("{ type: duck, sorce: kick }", ["`sorce`", "`depth`"]),
            (
                "{ type: duck, source: kick }",
                ["source は書けません", "triggers"],
            ),
        ] {
            let e = read(fx);
            assert!(e.contains("line 269"), "{e}");
            for w in want {
                assert!(e.contains(w), "{fx}: {e}");
            }
        }
    }

    /// プラグインが宣言した入力ポート (`EffectKind::inputs`): イベントは `event` でその位置に、ステレオの値は `process` の `sc` に届く
    #[test]
    fn plugin_ports_are_wired() {
        use crate::score::{Node, NodeKind, PortRef};
        use ibgm_sdk::{BlockEvent, Effect, EffectKind, ParamDesc, ParamMap, PortDesc};
        struct Probe(&'static [PortDesc]);
        /// `sc` があればそれを、無ければ無音を出し、イベントの後の区間の頭の左に 1 を書く
        struct Mark(bool);
        impl EffectKind for Probe {
            fn name(&self) -> &str {
                "test/probe"
            }
            fn params(&self) -> &[ParamDesc] {
                &[]
            }
            fn inputs(&self) -> &[PortDesc] {
                self.0
            }
            fn create(&self, _: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
                Ok(Box::new(Mark(false)))
            }
        }
        impl Effect for Mark {
            fn set(&mut self, _: usize, _: f32) {}
            fn event(&mut self, e: &BlockEvent) {
                self.0 |= matches!(e, BlockEvent::NoteOn { .. });
            }
            fn process(&mut self, l: &mut [f32], r: &mut [f32], sc: Option<[&[f32]; 2]>, _: &Ctx) {
                match sc {
                    Some([a, b]) => (l.copy_from_slice(a), r.copy_from_slice(b)),
                    None => (l.fill(0.0), r.fill(0.0)),
                };
                if std::mem::take(&mut self.0) {
                    l[0] = 1.0;
                }
            }
        }
        static TRIG: Probe = Probe(&[PortDesc::events("triggers")]);
        static SIDE: Probe = Probe(&[PortDesc::stereo("sidechain")]);
        // renderer の前を probe (port は kind のポートにつなぐ) か、to にする
        let with = |kind: Option<&'static Probe>, port: &str, to: &str| {
            let mut s = low(&one_track("{ type: synth }", ""));
            let out = s.nodes.iter_mut().find(|n| n.id == "out").unwrap();
            out.ins[0].1 = PortRef::to(if kind.is_some() { "probe" } else { to });
            if let Some(kind) = kind {
                s.nodes.push(Node {
                    id: "probe".into(),
                    group: "probe".into(),
                    kind: NodeKind::Fx(FxSpec::Plugin(crate::fx::PluginFx {
                        kind,
                        params: ParamMap(vec![]),
                    })),
                    ins: vec![
                        ("audio".into(), PortRef::to("a/inst")),
                        (port.into(), PortRef::to(to)),
                    ],
                    auto: vec![],
                });
            }
            s
        };
        // kick は 1 拍ごと (120 bpm で 24000 サンプル) を 2 小節
        let pcm = super::render(&with(Some(&TRIG), "triggers", "kick"))
            .unwrap()
            .pcm;
        let at: Vec<usize> = (0..pcm.len() / 2).filter(|&i| pcm[2 * i] != 0.0).collect();
        assert_eq!(at, (0..8).map(|k| k * 24_000).collect::<Vec<_>>());
        // 検出元の信号がそのまま届く
        let a = super::render(&with(Some(&SIDE), "sidechain", "kick/inst"))
            .unwrap()
            .pcm;
        let b = super::render(&with(None, "", "kick/inst")).unwrap().pcm;
        assert!(a.iter().any(|x| *x != 0.0) && a == b);
        // 宣言していないポート
        let e = Renderer::new(&with(Some(&SIDE), "triggers", "kick"))
            .err()
            .unwrap();
        assert!(e.contains("ポート 'triggers' はありません"), "{e}");
        // 段 2 の書き出しの `source: ""` は読める (書いていないのと同じ)
        let y = EXAMPLE.replace(
            "type: duck, depth: 0.8, release: 0.45",
            "type: duck, source: \"\", depth: 0.8, release: 0.45",
        );
        assert_eq!(
            Score::from_yaml(&y).unwrap(),
            Score::from_yaml(EXAMPLE).unwrap()
        );
    }

    /// 登録簿のノード (見本の WASM の `example/basic/split`): 番号のある出力 (`copy[1]`) をつなげ、番号の外はエラー
    #[test]
    #[cfg_attr(
        feature = "static-builtin",
        ignore = "静的な構成には見本のプラグイン (examples/plugins/ の .wasm) が無い"
    )]
    fn plugin_node_outputs_by_index() {
        use crate::score::{Node, NodeKind, PluginNode, PortRef};
        let wasm = include_bytes!("../../../examples/plugins/example/basic/gain.wasm");
        let w = crate::wasm::load(wasm, Some("example/basic/")).unwrap();
        let Some(crate::wasm::Kind::Node(kind)) =
            w.into_iter().find(|k| k.name() == "example/basic/split")
        else {
            panic!("split が無い")
        };
        let with = |out: PortRef| {
            let mut s = low(&one_track("{ type: synth }", ""));
            s.nodes.iter_mut().find(|n| n.id == "out").unwrap().ins[0].1 = out;
            s.nodes.push(Node {
                id: "split".into(),
                group: "split".into(),
                kind: NodeKind::Plugin(PluginNode {
                    kind,
                    params: ibgm_sdk::ParamMap::defaults(kind.params()),
                }),
                ins: vec![("audio".into(), PortRef::to("a/inst"))],
                auto: vec![],
            });
            s
        };
        let copy = |index| PortRef {
            out: Some("copy".into()),
            index,
            ..PortRef::to("split")
        };
        let base = super::render(&with(PortRef::to("a/inst"))).unwrap().pcm;
        let two = super::render(&with(copy(1))).unwrap().pcm;
        assert!(base.iter().any(|x| *x != 0.0));
        assert!(base.iter().zip(&two).all(|(a, b)| a * 2.0 == *b));
        let e = Renderer::new(&with(copy(2))).err().unwrap();
        assert!(e.contains("番号は 0〜1 です"), "{e}");
        // 幅の広い出力 (copies 200 で 401 チャンネル。D12 の 256 は撤廃): WASM の中の置き場もエンジンのバッファも足り、
        // 出力のバッファの予算を小さくするとチャンクが短くなる (音は同じ)
        let mut wide = with(copy(199));
        if let crate::score::NodeKind::Plugin(p) = &mut wide.nodes.last_mut().unwrap().kind {
            p.params.0[0].1 = ibgm_sdk::Value::Num(0.005);
            p.params.0[1].1 = ibgm_sdk::Value::Int(200);
        }
        let big = super::render(&wide).unwrap().pcm;
        assert!(
            base.iter()
                .zip(&big)
                .all(|(a, b)| a * (0.005f32 * 200.0) == *b)
        );
        let mut r = Renderer::build(&wide, SEG, 600 * 4 * 2 * MAX_BLOCK, |_| {}).unwrap();
        assert_eq!(r.chunk, 2 * MAX_BLOCK);
        let mut pcm = vec![0.0; r.total_frames() as usize * 2];
        r.render_block(&mut pcm);
        assert!(pcm == big);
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
            let s = draft(&std::fs::read_to_string(&path).unwrap()).unwrap();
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
            let time = |s: &Draft| {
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
            "title: t\ngenre: pianohouse\nseed: 1\nbars: 2\ntempo: [{{ at: 1, bpm: 140 }}]\n\
             key: [{{ at: 1, root: C, scale: minor }}]\nclips: {{ hit: {{ notes: \". x . .\" }} }}\n\
             tracks:\n  - name: d\n    inst: {{ type: drum, kind: {kind}, kit: {kit} }}\n    volume: 0.3\n    clips: [{{ clip: hit, at: 1 }}]\n"
        );
        let s = Draft::from_yaml(&y).unwrap();
        let mut r = renderer(&s).unwrap();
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
    const KITS: [&str; 20] = [
        "basic", "house", "trance", "bigroom", "euro", "chip", "techno", "deep", "dub", "retro",
        "disco", "psy", "hard", "gabber", "break", "hardcore", "raw", "808", "707", "live",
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

    /// 1 小節目 2 拍目に 1 発置いた 2 小節の描画の RMS (dB、左右の平均)
    fn hit_rms(kind: &str, kit: &str) -> f64 {
        let y = format!(
            "title: t\ngenre: pianohouse\nseed: 1\nbars: 2\ntempo: [{{ at: 1, bpm: 140 }}]\n\
             key: [{{ at: 1, root: C, scale: minor }}]\nclips: {{ hit: {{ notes: \". x . .\" }} }}\n\
             tracks:\n  - name: d\n    inst: {{ type: drum, kind: {kind}, kit: {kit} }}\n    volume: 0.3\n    clips: [{{ clip: hit, at: 1 }}]\n"
        );
        let mut r = renderer(&Draft::from_yaml(&y).unwrap()).unwrap();
        let (mut pcm, mut buf) = (vec![], vec![0.0; 2 * CTRL * 64]);
        while let n @ 1.. = r.render_block(&mut buf) {
            pcm.extend_from_slice(&buf[..n * 2]);
        }
        let e = pcm.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / pcm.len() as f64;
        10.0 * e.max(1e-20).log10()
    }

    /// キット live (膜のモード・響き線・FM の金物・キックの帯域分け) の部品は、house の同じ部品とソロの RMS が ±1.5 dB
    #[test]
    fn live_kit_levels() {
        let mut bad = vec![];
        for kind in [
            "kick", "snare", "tom", "hat", "open_hat", "crash", "ride", "clap",
        ] {
            let d = hit_rms(kind, "live") - hit_rms(kind, "house");
            println!("{kind}: live − house {d:+.2} dB");
            if d.abs() > 1.5 {
                bad.push(format!("{kind}: {d:+.2} dB"));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// `live: true` (キットの性格のまま live の作り方) にしても、どのキットの部品もソロの RMS が ±1.5 dB、
    /// スネアの頭は拍から ±3 ms。効かない種類 (キック・クラップ) と live のキットは 1 ビットも変わらない
    #[test]
    fn live_parts_levels() {
        let mut bad = vec![];
        for kit in KITS {
            let on = format!("{kit}, live: true");
            for kind in ["snare", "tom", "hat", "open_hat", "crash", "ride"] {
                let d = hit_rms(kind, &on) - hit_rms(kind, kit);
                println!("{kit} {kind}: live − 前 {d:+.2} dB");
                if d.abs() > 1.5 || (kit == "live" && d != 0.0) {
                    bad.push(format!("{kit} {kind}: {d:+.2} dB"));
                }
            }
            for kind in ["kick", "clap"] {
                if hit_rms(kind, &on) != hit_rms(kind, kit) {
                    bad.push(format!("{kit} {kind}: 変わった"));
                }
            }
            let t = hit_timing("snare", &on, None).0;
            if t.abs() > 3.0 {
                bad.push(format!("{kit} snare: {t:.1} ms"));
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

    /// オートメーションの番号 (`param_index` → 音源の `set`) が、その値で作り直した音源と同じ音になること。
    /// 組み込みのシンセ・ドラムの全部の数値のプロパティについて
    #[test]
    fn inst_param_index_matches_names() {
        use crate::score::Instrument;
        use crate::synth::{DrumParams, ModDst, ModRoute, ModSrc, SynthParams};
        let mut p = SynthParams::default();
        for _ in 0..2 {
            p.mods.push(ModRoute {
                src: ModSrc::Lfo1,
                dst: ModDst::Pitch,
                depth: 0.1,
            });
        }
        // ステップ型 LFO の値 (step.*) も音に効くように
        p.mods.push(ModRoute {
            src: ModSrc::Step,
            dst: ModDst::Cutoff,
            depth: 1.0,
        });
        p.filter.mode = crate::synth::FilterMode::Lp;
        let synth = Instrument::Synth(p.clone());
        let drum = Instrument::Drum(DrumParams::default());
        let play = |i: &mut dyn ibgm_sdk::Instrument| {
            let (mut out, mut l, mut r) = (Vec::<f32>::new(), [0f32; CTRL], [0f32; CTRL]);
            for b in 0..100 {
                i.control(&Ctx {
                    sr: 48000.0,
                    spb: 24000.0,
                    beat: b as f64 * CTRL as f64 / 24000.0,
                    frame: (b * CTRL) as u64,
                });
                if b == 0 {
                    i.note_on(1, Some(60.0), 0.8, false, 2400);
                }
                i.render(&mut l, &mut r);
                out.extend(l.iter().chain(&r));
            }
            out
        };
        let mut names = vec![];
        for (spec, kind) in [(&synth, crate::wasm::synth()), (&drum, crate::wasm::drum())] {
            for (i, d) in kind.params().iter().enumerate() {
                let Some(j) = param_index(spec, d.name) else {
                    continue;
                };
                assert_eq!(i, j, "{}", d.name);
                names.push(d.name);
                // filter.drive は作る時の値が 0 より大きいかで声の内側のレート (4 倍) が決まるので、0 でない値から動かす
                let mut from = spec.clone();
                if let (Instrument::Synth(p), "filter.drive") = (&mut from, d.name) {
                    p.filter.drive = 1.0;
                }
                let mut a = crate::synth::new_instrument(&from, 1, 48000.0).unwrap();
                a.set(j, 0.37);
                let mut m = match spec {
                    Instrument::Synth(p) => crate::synth::synth_map(p).unwrap(),
                    Instrument::Drum(p) => crate::synth::drum_map(p, &p.kit.def()),
                    _ => unreachable!(),
                };
                m.0[i].1 = ibgm_sdk::Value::Num(0.37);
                let mut b = kind.create(&m, 48000.0, 1).unwrap();
                assert_eq!(play(&mut *a), play(&mut *b), "{}", d.name);
            }
        }
        // シンセの数値のプロパティ 46 (末尾の uni_taper・filter.drive・filter.vowel・osc2 / サブのパンと減衰を含む)・
        // 使っている mods の depth 3・ステップ型 LFO 19、ドラムの PARAMS
        assert_eq!(names.len(), 46 + 3 + 19 + DrumParams::PARAMS.len());
        for n in [
            "mods.3.depth",
            "step.v16",
            "mods.0.src",
            "filter.mode",
            "osc",
            "lfo3.rate",
            "x",
        ] {
            assert_eq!(param_index(&synth, n), None, "{n}");
        }
        for n in ["swell", "kick.f", "kind", "var_gain"] {
            assert_eq!(param_index(&drum, n), None, "{n}");
        }
    }

    /// 声の質感の項目 (issue #26 の 5 番) の譜面の書式: 書いたものだけ読み書きし、平らなパラメータに写る。書かない音の書き出しには出ない
    #[test]
    fn synth_voice_params_yaml() {
        use crate::synth::{FilterMode, LfoWave, ModDst, SynthParams};
        use ibgm_sdk::Value;
        let y = "{osc: saw, filter: {mode: formant, drive: 3, reso: 0.7, vowel: 1.5}, \
                 lfo1: {wave: random, sync: 0.25}, osc2_pan: -0.5, osc2_decay: 0.02, sub_pan: 0.3, sub_decay: 0.4, \
                 step: {len: 4, values: [0, 0.75, 0.5, 1]}, mods: [{src: step, dst: vowel, depth: 4}]}";
        let p: SynthParams = serde_saphyr::from_str(y).unwrap();
        assert_eq!(p.filter.mode, FilterMode::Formant);
        assert_eq!(p.lfo1.wave, LfoWave::Random);
        assert_eq!(p.mods[0].dst, ModDst::Vowel);
        let m = crate::synth::synth_map(&p).unwrap();
        for (n, v) in [
            ("filter.drive", 3.0),
            ("filter.vowel", 1.5),
            ("osc2_pan", -0.5),
            ("osc2_decay", 0.02),
            ("sub_pan", 0.3),
            ("sub_decay", 0.4),
        ] {
            assert_eq!(m.get(n), Some(&Value::Num(v)), "{n}");
        }
        assert_eq!(m.get("filter.mode"), Some(&Value::Text("formant".into())));
        assert_eq!(m.get("mods.0.dst"), Some(&Value::Text("vowel".into())));
        let back: SynthParams =
            serde_saphyr::from_str(&serde_saphyr::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
        crate::wasm::synth().create(&m, 48_000.0, 1).unwrap();
        let plain = serde_saphyr::to_string(&SynthParams::default()).unwrap();
        for n in ["drive", "vowel", "_pan", "_decay"] {
            assert!(!plain.contains(n), "{n}: {plain}");
        }
    }

    /// ステップ型 LFO の譜面の書式: 書いたものだけ読み書きし、段の値は 16 個まで
    #[test]
    fn step_lfo_yaml() {
        use crate::synth::{ModSrc, SynthParams};
        let y = "{preset: techno_stab, step: {rate: 0.5, glide: 0.1, values: [1, 0, 0.5]}, \
                 mods: [{src: step, dst: reso, depth: 0.3}]}";
        let p: SynthParams = serde_saphyr::from_str(y).unwrap();
        assert_eq!((p.step.rate, p.step.len, p.step.glide), (0.5, 16, 0.1));
        assert_eq!(p.mods[0].src, ModSrc::Step);
        let m = crate::synth::synth_map(&p).unwrap();
        assert_eq!(m.get("step.v2"), Some(&ibgm_sdk::Value::Num(0.5)));
        assert_eq!(m.get("step.v3"), Some(&ibgm_sdk::Value::Num(0.0)));
        assert_eq!(m.get("step.rate"), Some(&ibgm_sdk::Value::Num(0.5)));
        let back: SynthParams =
            serde_saphyr::from_str(&serde_saphyr::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
        // step を書かない音は書き出しにも出ない
        let plain: SynthParams = serde_saphyr::from_str("{preset: techno_stab}").unwrap();
        assert!(!serde_saphyr::to_string(&plain).unwrap().contains("step"));
        let mut many = p.clone();
        many.step.values = vec![0.0; 17];
        let e = crate::synth::synth_map(&many).unwrap_err();
        assert!(e.contains("16 個まで"), "{e}");
    }

    /// 組み込みの音源の選択肢の並びが、譜面の enum の並び (`as usize`) と同じ綴り (`synth::option` が位置で引く)
    #[test]
    fn choice_names_match_score() {
        use crate::synth::{ChimeDir, DrumKind, EnvCurve, ModDst, ModSrc, NoiseKind};
        use serde::de::DeserializeOwned;
        fn check<T: DeserializeOwned>(
            k: &dyn ibgm_sdk::InstrumentKind,
            name: &str,
            skip: usize,
            idx: fn(T) -> usize,
        ) {
            let Some(ibgm_sdk::Param::Choice(_, all)) = k
                .params()
                .iter()
                .find(|d| d.name == name)
                .map(|d| d.default)
            else {
                panic!("{name}");
            };
            for (i, n) in all.iter().enumerate().skip(skip) {
                let v: T = serde_saphyr::from_str(n).unwrap_or_else(|e| panic!("{name} {n}: {e}"));
                assert_eq!(idx(v) + skip, i, "{name} {n}");
            }
        }
        let (s, d) = (crate::wasm::synth(), crate::wasm::drum());
        check::<EnvCurve>(s, "curve", 0, |x| x as usize);
        check::<crate::synth::FilterMode>(s, "filter.mode", 0, |x| x as usize);
        check::<crate::synth::LfoWave>(s, "lfo1.wave", 0, |x| x as usize);
        check::<ModSrc>(s, "mods.0.src", 1, |x| x as usize);
        check::<ModDst>(s, "mods.0.dst", 0, |x| x as usize);
        check::<DrumKind>(d, "kind", 0, |x| x as usize);
        check::<NoiseKind>(d, "noise", 0, |x| x as usize);
        check::<ChimeDir>(d, "dir", 0, |x| x as usize);
    }

    /// 譜面の既定値を写した並びが、組み込みのシンセ・ドラム (plugins-src/builtin/) の既定値の並びと同じ (写し間違いと既定値のずれを捕まえる)
    #[test]
    fn synth_params_default_matches_desc() {
        use crate::synth::{DrumKit, DrumParams, SynthParams};
        use ibgm_sdk::ParamMap;
        let s = crate::synth::synth_map(&SynthParams::default()).unwrap();
        assert_eq!(s, ParamMap::defaults(crate::wasm::synth().params()));
        let d = crate::synth::drum_map(&DrumParams::default(), &DrumKit::Basic.def());
        assert_eq!(d, ParamMap::defaults(crate::wasm::drum().params()));
    }

    /// 配線の譜面の 3.5 のエラー (loopback の行は段 5)。見つけたものを全部、場所つきで並べる
    #[test]
    fn node_wiring_errors() {
        const BASE: &str = r#"title: t
genre: pianohouse
bars: 1
tempo: [{at: 1, bpm: 120.0}]
key: [{at: 1, root: C, scale: major}]
clips: {"n": {notes: "1"}, e: {env: 0=1 4=0}}
nodes:
- {id: a, group: a, type: track, clips: [{clip: "n", at: 1}, {clip: e, at: 1, out: lv}]}
- {id: a/inst, group: a, type: synth, in: {notes: a}}
- {id: a/fx0, group: a, type: comp, in: {audio: a/inst}}
- {id: a/fader, group: a, type: fader, in: {audio: a/fx0}}
- {id: master, group: master, type: mixer, in: [a/fader]}
- {id: master/band, group: master, type: bandlimit, in: {audio: master}}
- {id: master/limit, group: master, type: limiter, in: {audio: master/band}}
- {id: out, group: master, type: renderer, in: {audio: master/limit}}
"#;
        let err = |from: &str, to: &str| -> String {
            assert!(BASE.contains(from), "{from}");
            let y = BASE.replace(from, to);
            match Score::from_yaml(&y) {
                Err(e) => e,
                Ok(s) => renderer(&s).err().unwrap_or_else(|| panic!("通った: {to}")),
            }
        };
        renderer(&Score::from_yaml(BASE).unwrap()).unwrap();
        let cases: &[(&str, &str, &str)] = &[
            // ID の重複・使えない文字
            (
                "{id: a/fx0,",
                "{id: a/inst,",
                "nodes[2]: ID 'a/inst' は nodes[1] と重複しています",
            ),
            ("{id: a/fx0,", "{id: \"a fx\",", "ID 'a fx' に使えない文字"),
            // 種類が無い (候補を並べる)
            ("type: comp", "type: compp", "expected one of `track`"),
            // 参照先のノード・出力・番号・入力ポート
            (
                "{audio: a/inst}",
                "{audio: a/inst2}",
                "nodes[2] (a/fx0).in.audio: ノード 'a/inst2' がありません (近い名前: a/inst)",
            ),
            (
                "{audio: a/inst}",
                "{audio: \"a/inst:pich\"}",
                "'a/inst' に出力 'pich' はありません (出力: audio)",
            ),
            (
                "{audio: a/inst}",
                "{audio: \"a/inst:audio[1]\"}",
                "番号は 0〜0 です",
            ),
            (
                "{audio: a/inst}",
                "{side: a/inst}",
                "nodes[2] (a/fx0).in: ポート 'side' はありません (ポート: audio, sidechain)",
            ),
            // 型・チャンネルの違い
            (
                "{notes: a}",
                "{notes: a/fx0}",
                "nodes[1] (a/inst).in.notes: 'a/fx0' は値 [left, right]です (このポートはイベント)",
            ),
            (
                "{audio: a/inst}",
                "{audio: \"a:lv\"}",
                "{ node: a, ch: value }",
            ),
            // 1 つのポートに 2 つ
            (
                "{audio: a/inst}",
                "{audio: a/inst, audio.left: a/inst}",
                "nodes[2] (a/fx0).in.audio.left: 1 つのポート (チャンネル) に 2 つ以上",
            ),
            // ループ
            (
                "{audio: a/inst}",
                "{audio: a/fader}",
                "配線が循環しています: a/fx0 → a/fader → a/fx0",
            ),
            // renderer の数・必須の入力
            (
                "- {id: out, group: master, type: renderer, in: {audio: master/limit}}\n",
                "",
                "renderer は 1 つだけ置いてください (0 個あります)",
            ),
            (
                "in: {audio: master/limit}}",
                "in: {audio: master/limit}}\n- {id: out2, group: master, type: renderer, in: {audio: master/limit}}",
                "(2 個あります)",
            ),
            (
                "type: renderer, in: {audio: master/limit}}",
                "type: renderer}",
                "nodes[7] (out).in.audio: renderer の audio をつないでください",
            ),
            // group の文字
            (
                "{id: a/fx0, group: a,",
                "{id: a/fx0, group: \"a b\",",
                "nodes[2] (a/fx0).group: 'a b' に使えない文字",
            ),
            // パラメータのポート: 数値でないパラメータ・無いパラメータ
            (
                "type: synth, in: {notes: a}",
                "type: synth, in: {notes: a}, auto: {osc: \"a:lv\"}",
                "synth に数値のパラメータ 'osc' はありません",
            ),
            (
                "type: synth, in: {notes: a}",
                "type: synth, in: {notes: a}, auto: {cutof: \"a:lv\"}",
                "nodes[1] (a/inst).auto.cutof: synth に数値のパラメータ 'cutof' はありません",
            ),
        ];
        let mut got = vec![];
        for (from, to, want) in cases {
            let e = err(from, to);
            got.push(format!("{to} => {e}"));
            if !e.contains(want) {
                got.push(format!("  ^^^ 期待: {want}"));
            }
        }
        // ポートのチャンネルの上限 (D12) は撤廃: 入力 390 チャンネルの mixer も確定できる
        let many = (0..130).map(|_| "a/fader").collect::<Vec<_>>().join(", ");
        let wide = BASE.replace("in: [a/fader]", &format!("in: [{many}]"));
        renderer(&Score::from_yaml(&wide).unwrap()).unwrap();
        let txt = got.join("\n");
        assert!(!txt.contains("^^^"), "{txt}");
    }

    /// ループバックの譜面 (段 5): `{IN}` を入れ替えて使う
    const LOOP: &str = r#"title: t
genre: pianohouse
bars: 2
tempo: [{at: 1, bpm: 120.0}]
key: [{at: 1, root: C, scale: major}]
clips: {"n": {notes: "1 3 5"}}
nodes:
- {id: a, group: a, type: track, clips: [{clip: "n", at: 1}]}
- {id: a/inst, group: a, type: synth, in: {notes: a}}
{IN}
"#;

    fn loop_pcm(nodes: &str, chunk: usize, threads: usize) -> Result<Vec<f32>, String> {
        let s = Score::from_yaml(&LOOP.replace("{IN}", nodes))?;
        let mut r = Renderer::with_chunk(&s, chunk)?;
        r.set_threads(threads, || {});
        let mut pcm = vec![0.0; r.total_frames() as usize * 2];
        r.render_block(&mut pcm);
        Ok(pcm)
    }

    /// loopback: receive の出力は send の入力のちょうど delay サンプル後。帰還 (mixer → send → receive → mixer) は
    /// y[i] = x[i] + 0.5 × y[i − delay] になり、チャンクの大きさ・スレッド数を変えても 1 ビットも変わらない
    #[test]
    fn loopback_delay_and_feedback() {
        let dry = loop_pcm(
            "- {id: out, group: a, type: renderer, in: {audio: a/inst}}",
            SEG,
            1,
        )
        .unwrap();
        assert!(dry.iter().any(|x| *x != 0.0));
        let late = loop_pcm(
            "- {id: tx, group: a, type: loopback-send, in: {audio: a/inst}}
- {id: rx, group: a, type: loopback-receive, from: tx, delay: 1000}
- {id: out, group: a, type: renderer, in: {audio: rx}}",
            SEG,
            1,
        )
        .unwrap();
        assert!(late[..2000].iter().all(|x| *x == 0.0));
        assert!(late[2000..] == dry[..dry.len() - 2000]);
        let echo = "- {id: m, group: m, type: mixer, weights: [1, 0.5], in: [a/inst, rx]}
- {id: tx, group: m, type: loopback-send, in: {audio: m}}
- {id: rx, group: m, type: loopback-receive, from: tx, delay: 300}
- {id: out, group: m, type: renderer, in: {audio: m}}";
        let y = loop_pcm(echo, SEG, 1).unwrap();
        // 描画側は FTZ / DAZ で非正規化数を 0 に落とすので、期待値の足し算も同じ設定で行う (x86-64 で差が出る)
        let _ftz = FtzGuard::new();
        for i in 0..y.len() {
            let fb = if i >= 600 { y[i - 600] * 0.5 } else { 0.0 };
            assert_eq!(y[i], dry[i] + fb, "{i}");
        }
        // 遅れのあるノードがループの中と外にあっても、区切り方とスレッド数で変わらない
        let lat = "- {id: d, group: m, type: drive, oversample: true, in: {audio: a/inst}}
- {id: m, group: m, type: mixer, weights: [1, 0.5], in: [d, rx]}
- {id: fb, group: m, type: drive, oversample: true, in: {audio: m}}
- {id: tx, group: m, type: loopback-send, in: {audio: fb}}
- {id: rx, group: m, type: loopback-receive, from: tx, delay: 256}
- {id: out, group: m, type: renderer, in: {audio: m}}";
        let base = loop_pcm(lat, SEG, 1).unwrap();
        assert!(base.iter().any(|x| *x != 0.0));
        for (chunk, threads) in [(MAX_BLOCK, 1), (3 * MAX_BLOCK, 3), (SEG, 4)] {
            assert!(
                loop_pcm(lat, chunk, threads).unwrap() == base,
                "{chunk} {threads}"
            );
        }
        // 下限より短い delay・無い send
        let e = loop_pcm(&echo.replace("delay: 300", "delay: 255"), SEG, 1).unwrap_err();
        assert!(
            e.contains("nodes[4] (rx).delay: 255 は短すぎます (256 サンプル以上)"),
            "{e}"
        );
        let e = loop_pcm(&echo.replace("from: tx", "from: m"), SEG, 1).unwrap_err();
        assert!(
            e.contains("nodes[4] (rx).from: loopback-send のノード 'm' がありません"),
            "{e}"
        );
    }

    /// voices・merge・mux・downmix を譜面から: 声ごとの単音の synth を合わせた音が、1 つの synth の和音の音と同じ長さで鳴り、
    /// YAML の書き出しと読み直しで同じ譜面に戻る
    #[test]
    fn stage5_nodes_from_score() {
        let nodes = "- {id: v, group: a, type: voices, voices: 2, in: {notes: a}}
- {id: g, group: a, type: merge, in: [\"v:notes[0]\", \"v:notes[1]\"]}
- {id: s0, group: a, type: synth, voices: 1, in: {notes: \"v:notes[0]\"}}
- {id: s1, group: a, type: synth, voices: 1, in: {notes: \"v:notes[1]\"}}
- {id: s2, group: a, type: synth, in: {notes: g}}
- {id: x, group: a, type: mux, select: 1, fade: 64, in: [s0, s1, s2]}
- {id: dm, group: a, type: downmix, in: {audio: x}}
- {id: out, group: a, type: renderer, in: {audio: {node: dm, ch: value}}}";
        let y = LOOP.replace("{IN}", nodes);
        let s = Score::from_yaml(&y).unwrap();
        assert_eq!(Score::from_yaml(&s.to_yaml().unwrap()).unwrap(), s);
        let pcm = loop_pcm(nodes, SEG, 1).unwrap();
        assert!(pcm.iter().any(|x| *x != 0.0));
        assert!(pcm.chunks(2).all(|c| c[0] == c[1]));
        let e = loop_pcm(&nodes.replace("voices: 2,", "voices: 65537,"), SEG, 1).unwrap_err();
        assert!(
            e.contains("nodes[2] (v).voices: 1〜65536 で書いてください"),
            "{e}"
        );
    }

    /// バス: 全トラックをチェーン無し・音量 1 のバスにまとめても PCM は同じ (足す順も同じ)。
    /// チェーンと送りのあるバスも描ける
    #[test]
    fn bus_without_fx_keeps_pcm() {
        use crate::draft::{Bus, Send};
        let d = draft(EXAMPLE).unwrap();
        let base = render(&d).unwrap().pcm;
        let mut all = d.clone();
        all.buses.push(Bus {
            name: "all".into(),
            volume: 1.0,
            pan: 0.0,
            fx: vec![],
            from: d.tracks.iter().map(|t| t.name.clone()).collect(),
            sends: vec![],
            clips: vec![],
        });
        assert!(render(&all).unwrap().pcm == base);
        let mut x = d.clone();
        x.buses.push(Bus {
            name: "verb".into(),
            volume: 1.0,
            pan: 0.0,
            fx: vec![serde_saphyr::from_str("{ type: reverb, mix: 1 }").unwrap()],
            from: vec![],
            sends: vec![Send {
                track: d.tracks[0].name.clone(),
                amount: 0.5,
            }],
            clips: vec![],
        });
        let pcm = render(&x).unwrap().pcm;
        assert!(pcm != base && pcm.iter().all(|v| v.is_finite()));
    }

    /// ステムはトラックの数だけ (mixer の weight のポートは数えない)
    #[test]
    fn stems_follow_tracks() {
        let d = draft(EXAMPLE).unwrap();
        let mut r = renderer(&d).unwrap();
        let mut out = vec![0.0; 4096 * 2];
        let mut st = vec![vec![0.0; 4096 * 2]];
        let n = r.render_stems(&mut out, &vec![0; d.tracks.len()], &mut st);
        assert!(n > 0 && st[0].iter().any(|x| *x != 0.0));
        // 測っても出力は同じ。リミッタに入る音も読める
        let (mut plain, mut lin) = (out.clone(), vec![out.clone()]);
        renderer(&d).unwrap().render_block(&mut plain);
        let mut r = renderer(&d).unwrap();
        r.render_inputs("master/limit", &mut out, &[0], &mut lin);
        assert!(out == plain && lin[0].iter().any(|x| *x != 0.0));
    }

    /// 出力の置き場の使い回し (docs/node_graph.md 5.9): 作る置き場の数が出力のチャンネルの合計よりずっと少なく、
    /// トラックを増やしても 1 トラックあたりマスターの入力の分 (ステレオ) とその前後の数本しか増えない。スレッド数・チャンクの長さで PCM は同じ
    #[test]
    fn buffers_are_reused() {
        let d = draft(EXAMPLE).unwrap();
        let count = |d: &Draft, threads: usize| {
            let mut r = renderer(d).unwrap();
            r.set_threads(threads, || {});
            let mut pcm = vec![0.0; r.total_frames() as usize * 2];
            r.render_block(&mut pcm);
            (r.graph.buffers(), r.graph.total_chans(), pcm)
        };
        let (made, total, base) = count(&d, 1);
        eprintln!(
            "トラック {}: 置き場 {made} / 出力のチャンネル {total}",
            d.tracks.len()
        );
        assert!(made * 3 < total, "{made} / {total}");
        let mut more = d.clone();
        let extra: Vec<_> = d
            .tracks
            .iter()
            .cloned()
            .map(|mut t| {
                t.name = format!("{}x", t.name);
                t
            })
            .collect();
        more.tracks.extend(extra);
        let (made2, total2, _) = count(&more, 1);
        eprintln!(
            "トラック {}: 置き場 {made2} / 出力のチャンネル {total2}",
            more.tracks.len()
        );
        assert!(made2 - made < (total2 - total) / 3, "{made2} {total2}");
        for threads in [2, 5] {
            let (m, _, pcm) = count(&d, threads);
            assert!(pcm == base, "{threads} スレッドで PCM が変わった");
            eprintln!("{threads} スレッド: 置き場 {m}");
        }
    }

    /// bundle の譜面 (`{IN}` を入れ替えて使う)。見本のプラグインの `example/basic/amps` (音量 3 段、真ん中が差し込み口 `mid`)
    const BUNDLE: &str = r#"title: t
genre: pianohouse
bars: 2
tempo: [{at: 1, bpm: 120.0}]
key: [{at: 1, root: C, scale: major}]
clips: {"n": {notes: "1 3 5"}, e: {env: 0=0.5 8=1.5}}
nodes:
- {id: a, group: a, type: track, clips: [{clip: "n", at: 1}, {clip: e, at: 1, out: lv}]}
- {id: a/inst, group: a, type: synth, in: {notes: a}}
{IN}
"#;

    /// bundle の譜面を描く: (PCM, 確定した配線のノードの ID)。`expand` なら必ず展開する (`IBGM_EXPAND=1` と同じ)
    fn bundle_pcm(
        nodes: &str,
        chunk: usize,
        threads: usize,
        expand: bool,
    ) -> Result<(Vec<f32>, Vec<String>), String> {
        let s = Score::from_yaml(&BUNDLE.replace("{IN}", nodes))?;
        crate::bundle::FORCE.with(|f| f.set(expand));
        let r = Renderer::with_chunk(&s, chunk);
        crate::bundle::FORCE.with(|f| f.set(false));
        let mut r = r?;
        r.set_threads(threads, || {});
        let mut pcm = vec![0.0; r.total_frames() as usize * 2];
        r.render_block(&mut pcm);
        Ok((pcm, r.graph.ids().to_vec()))
    }

    /// bundle: 差し込み口が空ならまとめたノード 1 つ、必ず展開させても 1 ビット同じ (パラメータとオートメーションを中のノードへ配る)。
    /// 展開した形はチャンクの長さ・スレッド数でも変わらない。譜面に中のノードを手で並べたものとも同じ
    #[test]
    #[cfg_attr(
        feature = "static-builtin",
        ignore = "静的な構成には見本のプラグイン (examples/plugins/ の .wasm) が無い"
    )]
    fn bundle_fast_and_expanded_match() {
        let p = "- {id: p, group: a, type: example/basic/amps, gain: 0.7, in: {audio: a/inst}, auto: {gain: \"a:lv\"}}
- {id: out, group: a, type: renderer, in: {audio: p}}";
        let (fast, ids) = bundle_pcm(p, SEG, 1, false).unwrap();
        assert!(ids.iter().any(|x| x == "p") && !ids.iter().any(|x| x.starts_with("p#")));
        assert!(fast.iter().any(|x| *x != 0.0));
        let (full, ids) = bundle_pcm(p, SEG, 1, true).unwrap();
        assert!(
            ["p#a", "p#mid", "p#b"]
                .iter()
                .all(|x| ids.iter().any(|y| y == x))
        );
        assert!(full == fast, "展開した形とまとめた形が違う");
        for (chunk, threads) in [(MAX_BLOCK, 1), (3 * MAX_BLOCK, 3)] {
            assert!(
                bundle_pcm(p, chunk, threads, true).unwrap().0 == fast,
                "{chunk} {threads}"
            );
        }
        let hand = "- {id: h1, group: a, type: example/basic/amp, gain: 0.7, in: {audio: a/inst}, auto: {gain: \"a:lv\"}}
- {id: h2, group: a, type: example/basic/amp, gain: 0.7, in: {audio: h1}, auto: {gain: \"a:lv\"}}
- {id: h3, group: a, type: example/basic/amp, gain: 0.7, in: {audio: h2}, auto: {gain: \"a:lv\"}}
- {id: out, group: a, type: renderer, in: {audio: h3}}";
        assert!(bundle_pcm(hand, SEG, 1, false).unwrap().0 == fast);
        // 書き出しと読み直しで同じ譜面
        let s = Score::from_yaml(&BUNDLE.replace("{IN}", p)).unwrap();
        assert_eq!(Score::from_yaml(&s.to_yaml().unwrap()).unwrap(), s);
    }

    /// 差し込み口に指したノードが中のノードの代わりに入る。遅れのあるノード (oversample の drive) を差しても、
    /// 外の素通りの音との揃えは手で並べた配線と 1 ビット同じ。差し込むと必ず展開する
    #[test]
    #[cfg_attr(
        feature = "static-builtin",
        ignore = "静的な構成には見本のプラグイン (examples/plugins/ の .wasm) が無い"
    )]
    fn bundle_insert_replaces_inner_node() {
        let p = "- {id: d, group: a, type: drive, oversample: true, amount: 0.8}
- {id: p, group: a, type: example/basic/amps, gain: 0.7, in: {audio: a/inst, mid: d}}
- {id: m, group: a, type: mixer, in: [p, a/inst]}
- {id: out, group: a, type: renderer, in: {audio: m}}";
        let (got, ids) = bundle_pcm(p, SEG, 1, false).unwrap();
        assert!(ids.iter().any(|x| x == "p#a") && !ids.iter().any(|x| x == "p#mid"));
        let hand = "- {id: h1, group: a, type: example/basic/amp, gain: 0.7, in: {audio: a/inst}}
- {id: d, group: a, type: drive, oversample: true, amount: 0.8, in: {audio: h1}}
- {id: h3, group: a, type: example/basic/amp, gain: 0.7, in: {audio: d}}
- {id: m, group: a, type: mixer, in: [h3, a/inst]}
- {id: out, group: a, type: renderer, in: {audio: m}}";
        let want = bundle_pcm(hand, SEG, 1, false).unwrap().0;
        assert!(got.iter().any(|x| *x != 0.0) && got == want);
        assert!(bundle_pcm(p, MAX_BLOCK, 3, true).unwrap().0 == want);
    }

    /// シンセを分けた bundle (`synth/bundle`) の譜面。`{SYNTH}` はシンセ、`{IN}` はその後ろのノード
    const SYNTH_BUNDLE: &str = r#"title: t
genre: pianohouse
bars: 2
tempo: [{at: 1, bpm: 120.0}]
key: [{at: 1, root: C, scale: major}]
clips: {"n": {notes: "[1 3 5 7]:4 [2 4 6]:8 [1 5]:8 3:16 5:16 .:8 [1 3 5 7 9 11 13]:2 8:4"}, e: {env: 0=0.5 8=1.5}}
nodes:
- {id: a, group: a, type: track, clips: [{clip: "n", at: 1}, {clip: e, at: 1, out: lv}]}
- {id: a/inst, group: a, in: {notes: a}, {SYNTH}}
{IN}
- {id: out, group: a, type: renderer, in: {audio: a/inst}}
"#;

    /// シンセの譜面を描く: (PCM, 確定した配線のノードの ID, (置き場の数, 出力のチャンネルの合計, チャンクの長さ))
    #[allow(clippy::type_complexity)]
    fn synth_pcm(
        synth: &str,
        nodes: &str,
        chunk: usize,
        threads: usize,
        expand: bool,
    ) -> Result<(Vec<f32>, Vec<String>, (usize, usize, usize)), String> {
        let y = SYNTH_BUNDLE
            .replace("{SYNTH}", synth)
            .replace("{IN}", nodes);
        let s = Score::from_yaml(&y)?;
        crate::bundle::FORCE.with(|f| f.set(expand));
        let r = Renderer::with_chunk(&s, chunk);
        crate::bundle::FORCE.with(|f| f.set(false));
        let mut r = r?;
        r.set_threads(threads, || {});
        let mut pcm = vec![0.0; r.total_frames() as usize * 2];
        r.render_block(&mut pcm);
        let g = &r.graph;
        Ok((
            pcm,
            g.ids().to_vec(),
            (g.buffers(), g.total_chans(), g.chunk()),
        ))
    }

    /// シンセの機能を一通り使った音色 (ユニゾン・osc2・サブ・FM・ノイズ・フィルタの全部の型・歪みの 4 倍・グライド・
    /// 声の奪い合い・LFO・ステップ・量子化・変調)
    const SYNTHS: &[&str] = &[
        "type: synth, voices: 3, unison: 7, detune: 0.3, uni_taper: 0.5, osc2_level: 0.4, osc2: square, osc2_pitch: 7, osc2_pan: 0.3, osc2_decay: 0.2, sub: 0.5, sub_wave: square, sub_decay: 0.3, noise: 0.08, noise_decay: 0.1, noise_floor: 0.2, filter: {mode: lp, cutoff: 1500, reso: 0.5, env: 2, lfo_depth: 0.5, drive: 1.2}, lfo1: {rate: 3, delay: 0.05}, lfo2: {rate: 7, wave: random}, env2: {attack: 0.01, decay: 0.2}, step: {values: [0.5, -0.5, 1, 0]}, mods: [{src: lfo1, dst: pitch, depth: 0.2}, {src: lfo2, dst: pan, depth: 0.5}, {src: env2, dst: pw, depth: 0.3}, {src: step, dst: reso, depth: 0.5}, {src: velocity, dst: amp, depth: -0.3}, {src: random, dst: decay, depth: 0.5}, {src: env2, dst: detune, depth: 0.8}]",
        "type: synth, osc: fm, fm_ratio: 2, fm_index: 3, voices: 2, filter: {mode: comb, cutoff: 400, reso: 0.7}, oversample: true, mods: [{src: env2, dst: fm, depth: 2}], auto: {fm_ratio: \"a:lv\"}",
        "type: synth, osc: pulse, pw_steps: 8, voices: 1, glide: 0.08, unison: 3, filter: {mode: formant, vowel: 1.5}, osc_bits: 6, env_bits: 4, mods: [{src: step, dst: vowel, depth: 1}], step: {values: [0, 1, 2]}",
        "type: synth, osc: ks, voices: 2, filter: {mode: hp, cutoff: 300}, mods: [{src: keytrack, dst: cutoff, depth: 1}], auto: {filter.cutoff: \"a:lv\"}",
        "type: synth, osc: triangle, unison: 2, osc2_level: 0.5, osc2: noise, sub: 0.4, sub_wave: lfsr, filter: {mode: bp, cutoff: 900}",
        "type: synth, osc: saw, noise: 0.2, filter: {mode: notch, cutoff: 1200}, arp: [0, 4, 7], arp_rate: 12",
        "type: synth, osc: square, voices: 4, sub: 0.6, filter: {mode: lp24, cutoff: 2000, drive: 0.5}, lfo1: {wave: square, sync: 0.5}, mods: [{src: lfo1, dst: amp, depth: 0.5}]",
    ];

    /// 音源のシンセを必ず展開させた形 (前半・オシレータ 3 つ・後半の 5 ノード) が、今の音源と 1 ビット同じ。
    /// チャンクの長さ・スレッド数でも変わらない。`synth/bundle` を直に置いた形 (まとめたノード `synth/whole`) も同じ
    #[test]
    fn synth_bundle_matches_instrument() {
        for (k, syn) in SYNTHS.iter().enumerate() {
            let (base, ids, _) = synth_pcm(syn, "", SEG, 1, false).unwrap();
            assert!(base.iter().any(|x| *x != 0.0), "{k}: 無音");
            assert!(!ids.iter().any(|x| x.contains('#')), "{k}");
            let (full, ids, _) = synth_pcm(syn, "", SEG, 1, true).unwrap();
            for x in [
                "a/inst#ctl",
                "a/inst#osc",
                "a/inst#osc2",
                "a/inst#sub",
                "a/inst#post",
            ] {
                assert!(ids.iter().any(|y| y == x), "{k}: {x}");
            }
            let at = base
                .iter()
                .zip(&full)
                .position(|(a, b)| a.to_bits() != b.to_bits());
            assert_eq!(at, None, "{k}: 展開した形が音源と違う");
            if k < 2 {
                for (chunk, threads) in [(MAX_BLOCK, 1), (3 * MAX_BLOCK, 3)] {
                    let x = synth_pcm(syn, "", chunk, threads, true).unwrap().0;
                    assert!(x == base, "{k}: {chunk} {threads}");
                }
            }
        }
        // bundle を直に置く (差し込み口が空なのでまとめたノード。種は音源と同じ)
        let syn = "type: synth/bundle, voices: 3, unison: 5, osc2_level: 0.3, filter.mode: lp, filter.cutoff: 1500, filter.env: 2";
        let want = "type: synth, voices: 3, unison: 5, osc2_level: 0.3, filter: {mode: lp, cutoff: 1500, env: 2}";
        let (got, ids, _) = synth_pcm(syn, "", SEG, 1, false).unwrap();
        assert!(!ids.iter().any(|x| x.contains('#')));
        assert!(got == synth_pcm(want, "", SEG, 1, false).unwrap().0);
        assert!(got == synth_pcm(syn, "", SEG, 1, true).unwrap().0);
    }

    /// 8 声 × ユニゾン 7 を展開した形も、チャンクの自動の短縮と置き場の使い回しの上で描ける (置き場の数を出す。前半の出力は
    /// 後半が読むまで、オシレータの出力も後半が読むまで生きているので、使い回せるものはほとんど無い)
    #[test]
    fn synth_bundle_large() {
        let syn = "type: synth, voices: 8, unison: 7, osc2_level: 0.3, sub: 0.3, filter: {mode: lp, cutoff: 3000}";
        let (base, _, made) = synth_pcm(syn, "", SEG, 1, false).unwrap();
        let (full, ids, made2) = synth_pcm(syn, "", SEG, 2, true).unwrap();
        eprintln!(
            "8 声 × 7: (置き場, 出力のチャンネル, チャンク) まとめた形 {made:?} / 展開した形 {made2:?} (ノード {})",
            ids.len()
        );
        assert!(full == base);
    }

    /// 差し込み口 (osc・osc2・sub) に見本のサインのオシレータを指すと鳴る (声・ユニゾンの数は bundle がつなぐ相手から決める)。
    /// 形の合わないノードはエラー
    #[test]
    #[cfg_attr(
        feature = "static-builtin",
        ignore = "静的な構成には見本のプラグイン (examples/plugins/ の .wasm) が無い"
    )]
    fn synth_bundle_insert() {
        let syn = "type: synth, voices: 3, unison: 3, osc2_level: 0.5, sub: 0.5, osc2: noise, sub_wave: lfsr";
        let (base, _, _) = synth_pcm(syn, "", SEG, 1, false).unwrap();
        for slot in ["osc", "osc2", "sub"] {
            let s = syn.replace(
                "type: synth,",
                &format!("type: synth, in: {{notes: a, {slot}: sin}},"),
            );
            let s = s.replace("in: {notes: a}, ", "");
            let y = SYNTH_BUNDLE.replace(
                "- {id: a/inst, group: a, in: {notes: a}, {SYNTH}}",
                &format!("- {{id: a/inst, group: a, {s}}}"),
            );
            let y = y.replace("{IN}", "- {id: sin, group: a, type: example/basic/sine}");
            let sc = Score::from_yaml(&y).unwrap();
            let mut r = Renderer::with_chunk(&sc, SEG).unwrap();
            assert!(r.graph.ids().iter().any(|x| x == "sin"), "{slot}");
            assert!(
                !r.graph.ids().iter().any(|x| *x == format!("a/inst#{slot}")),
                "{slot}"
            );
            let mut pcm = vec![0.0; r.total_frames() as usize * 2];
            r.render_block(&mut pcm);
            assert!(
                pcm.iter().all(|x| x.is_finite()) && pcm != base,
                "{slot}: 変わらない"
            );
            if slot != "osc" {
                // osc2・サブは無音の波形 (noise・lfsr) なので、差し込んだサインの分だけ鳴る
                let e: f32 = pcm.iter().zip(&base).map(|(a, b)| (a - b).abs()).sum();
                assert!(e > 1.0, "{slot}: {e}");
            }
        }
        // 組み込みのオシレータのノードを明示して差しても、同じ音 (4 倍のレートの音色どうしで比べる)
        let syn = "type: synth, voices: 3, unison: 3, osc: pulse, pw_steps: 4, osc2_level: 0.5, osc2: square, osc2_pitch: 5, sub: 0.5, oversample: true";
        let (base, _, _) = synth_pcm(syn, "", SEG, 1, false).unwrap();
        let ins = "in: {notes: a, osc: o1, osc2: o2, sub: o3}";
        let y = SYNTH_BUNDLE
            .replace("in: {notes: a}, {SYNTH}", &format!("{ins}, {syn}"))
            .replace(
                "{IN}",
                "- {id: o1, group: a, type: synth/osc, osc: pulse, pw_steps: 4}
- {id: o2, group: a, type: synth/osc2, osc2: square}
- {id: o3, group: a, type: synth/sub}",
            );
        let mut r = Renderer::with_chunk(&Score::from_yaml(&y).unwrap(), SEG).unwrap();
        let mut pcm = vec![0.0; r.total_frames() as usize * 2];
        r.render_block(&mut pcm);
        assert!(
            pcm == base,
            "組み込みのオシレータを明示して差すと音が変わる"
        );
        let y = SYNTH_BUNDLE
            .replace(
                "in: {notes: a}, {SYNTH}",
                "in: {notes: a, osc: d}, type: synth",
            )
            .replace("{IN}", "- {id: d, group: a, type: drive}");
        let e = Score::from_yaml(&y)
            .and_then(|s| Renderer::with_chunk(&s, SEG).map(|_| ()))
            .unwrap_err();
        assert!(
            e.contains("nodes[1] (a/inst).in.osc: 'd' (drive) は差し込み口 osc の形ではありません"),
            "{e}"
        );
    }

    /// 譜面を描く (チャンクの長さ・スレッド数)
    fn yaml_pcm(y: &str, chunk: usize, threads: usize) -> Result<Vec<f32>, String> {
        let mut r = Renderer::with_chunk(&Score::from_yaml(y)?, chunk)?;
        r.set_threads(threads, || {});
        let mut pcm = vec![0.0; r.total_frames() as usize * 2];
        r.render_block(&mut pcm);
        Ok(pcm)
    }

    /// シンセ `syn` の差し込み口に `ins` を書き、ノード `nodes` を足した譜面
    fn synth_with(syn: &str, ins: &str, nodes: &str) -> String {
        SYNTH_BUNDLE
            .replace(
                "in: {notes: a}, {SYNTH}",
                &format!("in: {{notes: a, {ins}}}, {syn}"),
            )
            .replace("{IN}", nodes)
    }

    /// ウェーブテーブル (組み込みの `wavetable`) を osc・osc2・sub のどれに差しても鳴り、チャンクの長さ・スレッド数で変わらない
    /// (置き場は NaN で汚してある = `IBGM_DIRTY=1`)。ユニゾン・グライド・声の奪い合い・FM・osc1 の変調・位置のオートメーションが効く
    #[test]
    fn synth_bundle_wavetable() {
        let wt = "- {id: wt, group: a, type: wavetable, table: growl, position: 0.3}";
        let syn = "type: synth, voices: 3, unison: 3, osc2_level: 0.5, sub: 0.5, osc2: noise, sub_wave: lfsr";
        let (base, _, _) = synth_pcm(syn, "", SEG, 1, false).unwrap();
        for slot in ["osc", "osc2", "sub"] {
            let y = synth_with(syn, &format!("{slot}: wt"), wt);
            let pcm = yaml_pcm(&y, SEG, 1).unwrap();
            assert!(pcm.iter().all(|x| x.is_finite()), "{slot}");
            let e: f32 = pcm.iter().zip(&base).map(|(a, b)| (a - b).abs()).sum();
            assert!(e > 1.0, "{slot}: {e}");
            for (chunk, threads) in [(MAX_BLOCK, 1), (3 * MAX_BLOCK, 3)] {
                assert!(
                    yaml_pcm(&y, chunk, threads).unwrap() == pcm,
                    "{slot}: {chunk} {threads}"
                );
            }
        }
        // 機能ごとに (それを使う形, 使わない形) が違う音になる
        let one = |syn: &str, wt: &str| yaml_pcm(&synth_with(syn, "osc: wt", wt), SEG, 1).unwrap();
        let s = "type: synth, voices: 3, unison: 3, detune: 0.3";
        let w = "- {id: wt, group: a, type: wavetable, table: basic, position: 0.5}";
        let cases = [
            ("ユニゾン", s, w, "type: synth, voices: 3, unison: 1", w),
            (
                "グライド",
                "type: synth, voices: 1, glide: 0.1",
                w,
                "type: synth, voices: 1",
                w,
            ),
            ("声の奪い合い", "type: synth, voices: 1", w, s, w),
            (
                "FM",
                "type: synth, fm_index: 2",
                "- {id: wt, group: a, type: wavetable, fm: 1}",
                "type: synth, fm_index: 2",
                "- {id: wt, group: a, type: wavetable}",
            ),
            (
                "osc1",
                "type: synth, mods: [{src: lfo1, dst: osc1, depth: 0.5}]",
                w,
                "type: synth",
                w,
            ),
            (
                "位置のオートメーション",
                s,
                "- {id: wt, group: a, type: wavetable, auto: {position: \"a:lv\"}}",
                s,
                "- {id: wt, group: a, type: wavetable}",
            ),
        ];
        for (name, s1, w1, s2, w2) in cases {
            let (a, b) = (one(s1, w1), one(s2, w2));
            assert!(a.iter().all(|x| x.is_finite()) && a != b, "{name}");
        }
    }

    /// 作曲のまとまりの `oscs` (docs/osc_plugin.md 7.1 の段 5): 下ろした譜面が鳴り、差さないとき・位置のオートメーションが無いときと違う音、
    /// チャンクの長さ・スレッド数で変わらない (静的な構成でも流す = Web 版の組み込みで鳴る)
    #[test]
    fn draft_oscs_render() {
        let d = |oscs: &str, lane: &str| {
            draft(&format!(
                "title: t\ngenre: pianohouse\nbars: 2\ntempo: [{{ at: 1, bpm: 120 }}]\nkey: [{{ at: 1, root: C, scale: major }}]\n\
                 clips: {{ n: {{ notes: \"[1 3 5]:2 [2 4 6]:2\" }}, m: {{ env: 0=0 8=1 }} }}\n\
                 tracks:\n- {{ name: a, inst: {{ type: synth, voices: 3, unison: 3, detune: 0.2 }}, clips: [{{ clip: n, at: 1, loop: 2 }}{lane}] }}\n{oscs}"
            ))
            .unwrap()
            .lower()
            .unwrap()
            .to_yaml()
            .unwrap()
        };
        let osc = "oscs: [{ track: a, osc: { type: wavetable, table: growl }, sub: { type: wavetable, table: vowel } }]\n";
        let lane = ", { clip: m, at: 1, param: osc.position }";
        let y = d(osc, lane);
        let pcm = yaml_pcm(&y, SEG, 1).unwrap();
        assert!(pcm.iter().all(|x| x.is_finite()) && rms_of(&pcm) > 0.01);
        for (chunk, threads) in [(MAX_BLOCK, 1), (3 * MAX_BLOCK, 3)] {
            assert!(
                yaml_pcm(&y, chunk, threads).unwrap() == pcm,
                "{chunk} {threads}"
            );
        }
        assert!(yaml_pcm(&d("", ""), SEG, 1).unwrap() != pcm);
        assert!(yaml_pcm(&d(osc, ""), SEG, 1).unwrap() != pcm);
    }

    /// bundle の外のオシレータ: track → voices → osc-in → オシレータ → osc-out (docs/osc_plugin.md 2.6)。
    /// `[番号]` を書かない入力は番号ごとにつなぎ、声・ユニゾンの数はつなぐ相手から決まる
    const OSC_IO: &str = r#"title: t
genre: pianohouse
bars: 2
tempo: [{at: 1, bpm: 120.0}]
key: [{at: 1, root: C, scale: major}]
clips: {"n": {notes: "{NOTES}"}}
nodes:
- {id: a, group: a, type: track, clips: [{clip: "n", at: 1}]}
- {id: a/v, group: a, type: voices, voices: {V}, in: {notes: a}}
- {id: a/in, group: a, type: osc-in, unison: {U}, in: {notes: "a/v:notes", pitch: "a/v:pitch", gate: "a/v:gate", velocity: "a/v:velocity"}}
- {id: a/osc, group: a, {OSC}, in: {notes: "a/in:notes", on: "a/in:on", inc: "a/in:inc", base: "a/in:base", fm: "a/in:fm", gain: "{GAIN}"}}
- {id: a/out, group: a, type: osc-out, in: {audio: a/osc, amp: "a/in:amp"}}
- {id: out, group: a, type: renderer, in: {audio: a/out}}
"#;

    fn osc_io(notes: &str, v: u32, u: u32, osc: &str, gain: &str) -> String {
        OSC_IO
            .replace("{NOTES}", notes)
            .replace("{V}", &v.to_string())
            .replace("{U}", &u.to_string())
            .replace("{OSC}", osc)
            .replace("{GAIN}", gain)
    }

    /// osc-in → wavetable → osc-out が鳴り、チャンクの長さ・スレッド数で変わらない。組み込みの saw のノードを挟むと、同じ設定のシンセ
    /// (フィルタなし・音量の包絡は持続 1) と持続の所で同じ音 (音の高さ・ユニゾン)。形の合わない配線はエラー
    #[test]
    fn osc_io_outside_bundle() {
        let chords = "[1 3 5 7]:4 [2 4 6]:8 [1 5]:8 3:16 5:16 .:8 [1 3 5 7 9 11 13]:2 8:4";
        let y = osc_io(
            chords,
            4,
            2,
            "type: wavetable, table: basic, position: 0.66",
            "a/in:gain",
        );
        let pcm = yaml_pcm(&y, SEG, 1).unwrap();
        assert!(pcm.iter().all(|x| x.is_finite()) && pcm.iter().any(|x| x.abs() > 0.05));
        for (chunk, threads) in [(MAX_BLOCK, 1), (3 * MAX_BLOCK, 3)] {
            assert!(
                yaml_pcm(&y, chunk, threads).unwrap() == pcm,
                "{chunk} {threads}"
            );
        }
        // 組み込みの saw (synth/osc) を挟んだものと、シンセ (持続 1・フィルタなし・4 倍) の持続の所 (0.5〜0.9 秒) を比べる
        for u in [1, 3] {
            let y = osc_io("1:1", 1, u, "type: synth/osc, osc: saw", "a/in:gain");
            let got = yaml_pcm(&y, SEG, 1).unwrap();
            let syn = format!(
                "type: synth, voices: 1, unison: {u}, osc: saw, oversample: true, sustain: 1, decay: 0.01"
            );
            let want = SYNTH_BUNDLE
                .replace("{SYNTH}", &syn)
                .replace("{IN}", "")
                .replace(r#"notes: "[1 3 5 7]:4 [2 4 6]:8 [1 5]:8 3:16 5:16 .:8 [1 3 5 7 9 11 13]:2 8:4""#, r#"notes: "1:1""#);
            let want = yaml_pcm(&want, SEG, 1).unwrap();
            let (a, b) = (&got[48_000..86_400], &want[48_000..86_400]);
            let peak = b.iter().fold(0f32, |m, x| m.max(x.abs()));
            let diff = a.iter().zip(b).fold(0f32, |m, (x, y)| m.max((x - y).abs()));
            // ユニゾン 2 本以上は初期位相の種が違うので、音量 (RMS) と音の高さ (左の 0 の横切りの数) で比べる
            let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
            let cross = |x: &[f32]| {
                x.chunks(2)
                    .map(|c| c[0])
                    .collect::<Vec<_>>()
                    .windows(2)
                    .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
                    .count()
            };
            let (ra, rb, ca, cb) = (rms(a), rms(b), cross(a), cross(b));
            eprintln!(
                "osc-in → synth/osc → osc-out とシンセ (ユニゾン {u}): 差の最大 {diff:.2e} (ピーク {peak:.3})、RMS {ra:.4} / {rb:.4}、0 の横切り {ca} / {cb}"
            );
            assert!(
                peak > 0.1 && (20.0 * (ra / rb).log10()).abs() < 0.5,
                "{u}: {ra} {rb}"
            );
            if u == 1 {
                assert!(diff == 0.0, "{u}: {diff}");
            } else {
                assert!(ca.abs_diff(cb) <= cb / 50, "{u}: {ca} {cb}");
            }
        }
        // 形の合わない配線: gain (声 × ユニゾン) に声ごとの base をつなぐ
        let y = osc_io(chords, 4, 2, "type: wavetable", "a/in:base");
        let e = yaml_pcm(&y, SEG, 1).unwrap_err();
        assert!(
            e.contains("nodes[3] (a/osc).in.gain: 'a/in:base' の番号の長さ 4 がポート gain の長さ 8 と違います"),
            "{e}"
        );
        // osc-out の amp は必須
        let y =
            osc_io(chords, 4, 2, "type: wavetable", "a/in:gain").replace(", amp: \"a/in:amp\"", "");
        let e = yaml_pcm(&y, SEG, 1).unwrap_err();
        assert!(
            e.contains("nodes[4] (a/out).in: 入力 'amp' は必須です"),
            "{e}"
        );
    }

    /// bundle のエラー: 差し込み口に形の合わないノード・in: を書いたノード、知らない差し込み口、2 つの差し込み口、
    /// 知らない出力・パラメータ、循環 (中の ID で道を示す)
    #[test]
    #[cfg_attr(
        feature = "static-builtin",
        ignore = "静的な構成には見本のプラグイン (examples/plugins/ の .wasm) が無い"
    )]
    fn bundle_errors() {
        let e = |nodes: &str| bundle_pcm(nodes, SEG, 1, false).unwrap_err();
        let out = "\n- {id: out, group: a, type: renderer, in: {audio: p}}";
        let cases = [
            (
                "- {id: v, group: a, type: voices, voices: 2}
- {id: p, group: a, type: example/basic/amps, in: {audio: a/inst, mid: v}}",
                "nodes[3] (p).in.mid: 'v' (voices) は差し込み口 mid の形ではありません (入力 audio、出力 audio が要ります)",
            ),
            (
                "- {id: d, group: a, type: drive, in: {audio: a/inst}}
- {id: p, group: a, type: example/basic/amps, in: {audio: a/inst, mid: d}}",
                "nodes[2] (d).in.audio: 差し込まれたノードの入力は p がつなぎます。in: を消してください",
            ),
            (
                "- {id: d, group: a, type: drive}
- {id: p, group: a, type: example/basic/amps, in: {audio: a/inst, osc: d}}",
                "nodes[3] (p).in: ポート 'osc' はありません (入力: audio、差し込み口: mid)",
            ),
            (
                "- {id: d, group: a, type: drive}
- {id: q, group: a, type: example/basic/amps, in: {audio: a/inst, mid: d}}
- {id: p, group: a, type: example/basic/amps, in: {audio: q, mid: d}}",
                "'d' は q と p の両方に差し込まれています (1 つにしてください)",
            ),
            (
                "- {id: p, group: a, type: example/basic/amps, in: {audio: a/inst}, auto: {drive: \"a:lv\"}}",
                "nodes[2] (p).auto.drive: example/basic/amps に数値のパラメータ 'drive' はありません",
            ),
            (
                "- {id: d, group: a, type: drive}
- {id: p, group: a, type: example/basic/amps, in: {audio: d, mid: d}}",
                "配線が循環しています: d → p#a → d",
            ),
        ];
        for (nodes, want) in cases {
            let got = e(&format!("{nodes}{out}"));
            assert!(got.contains(want), "{got}\n期待: {want}");
        }
        let got = e(
            "- {id: p, group: a, type: example/basic/amps, in: {audio: a/inst, mid: a/inst}}
- {id: out, group: a, type: renderer, in: {audio: \"p:wet\"}}",
        );
        assert!(
            got.contains("nodes[3] (out).in.audio: 'p' に出力 'wet' はありません (出力: audio)"),
            "{got}"
        );
    }
}
