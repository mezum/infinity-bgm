//! レンダラ: `Score` → 48 kHz ステレオ f32 PCM (インターリーブ) + DJ 用メタデータ。
//!
//! [`Renderer::render_block`] を繰り返し呼ぶとインクリメンタルにレンダリングできる。
//! 中断は呼ぶのをやめる (drop する) だけ、スロットリングは呼び出し側がブロック間で sleep する。
//! 制御レート処理 (オートメーション・係数更新) は絶対サンプル位置の 32 サンプル境界で行うので、
//! ブロックサイズに関係なく同じ譜面からは同じ PCM が出る。

use crate::fx::{Fx, FxSpec, Limiter};
use crate::score::{
    Curve, KeyChange, Placement, Pos, ResolvedChord, Root, Scale, Score, SectionKind, Token,
    Transform, degree_to_midi,
};
use crate::synth::Inst;

pub const SAMPLE_RATE: u32 = 48_000;
/// 制御レートの間隔 (サンプル)
pub(crate) const CTRL: usize = 32;

/// 制御レートで音源・エフェクトに渡す状態
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ctx {
    pub sr: f32,
    /// 1 拍 (4 分音符) のサンプル数
    pub spb: f32,
    /// 曲頭からの拍位置 (4 分音符単位)
    pub beat: f64,
    /// 現在のサブブロック先頭のサンプル位置
    pub frame: u64,
}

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

/// "volume" / "pan" / "fx.<種類か番号>.<名前>" / それ以外は音源のプロパティ
fn parse_target(param: &str, fx: &[FxSpec], inst: Option<&mut Inst>) -> Result<Target, String> {
    match param {
        "volume" => return Ok(Target::Volume),
        "pan" if inst.is_some() => return Ok(Target::Pan),
        _ => {}
    }
    if let Some(rest) = param.strip_prefix("fx.") {
        let (sel, name) = rest.split_once('.').ok_or_else(|| {
            format!("param '{param}': fx.<種類|番号>.<名前> の形で書いてください")
        })?;
        let idx = match sel.parse::<usize>() {
            Ok(i) if i < fx.len() => i,
            _ => fx
                .iter()
                .position(|f| f.name() == sel)
                .ok_or_else(|| format!("param '{param}': fx '{sel}' がありません"))?,
        };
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
    master_fx: Vec<Fx>,
    master_lanes: Vec<Lane>,
    master_vol: f32,
    master_gain: f32,
    ceiling: f32,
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
            let fx = build_fx(&t.fx, score, &all_events, sr, &path)?;
            let lanes = res.lanes(&t.clips, &t.fx, Some(&mut inst), &path)?;
            let inst = Inst::new(&t.inst, seed, sr); // 検証で書き換えた値を戻す
            tracks.push(TrackRt {
                inst,
                fx,
                events: all_events[ti].clone(),
                ei: 0,
                lanes,
                volume: t.volume,
                pan: t.pan,
                gl: 0.0,
                gr: 0.0,
            });
        }
        for t in &mut tracks {
            (t.gl, t.gr) = balance(t.volume, t.pan);
        }
        let master_fx = build_fx(&score.master.fx, score, &all_events, sr, "master")?;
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
            tracks,
            master_fx,
            master_lanes,
            master_vol: score.master.volume,
            master_gain: score.master.volume,
            ceiling: 10f32.powf(score.master.ceiling.min(0.0) / 20.0),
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
        let frames = ((out.len() / 2) as u64).min(self.meta.total_frames - self.pos) as usize;
        let mut done = 0;
        while done < frames {
            let n = (CTRL - (self.pos as usize % CTRL)).min(frames - done);
            if self.pos.is_multiple_of(CTRL as u64) {
                self.control();
            }
            self.ctx.frame = self.pos;
            let (mut ml, mut mr) = ([0f32; CTRL], [0f32; CTRL]);
            for t in &mut self.tracks {
                t.process(self.pos, n, &self.ctx, &mut ml, &mut mr);
            }
            for fx in &mut self.master_fx {
                fx.process(&mut ml[..n], &mut mr[..n], &self.ctx);
            }
            for i in 0..n {
                self.master_gain += (self.master_vol - self.master_gain) * 0.004;
                let (mut l, mut r) = (ml[i] * self.master_gain, mr[i] * self.master_gain);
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
                        Target::Inst(name) => {
                            t.inst.set(name, v);
                        }
                        Target::Fx(i, name) => {
                            t.fx[*i].spec.set(name, v);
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
                        self.master_fx[*i].spec.set(name, v);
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

fn build_fx(
    specs: &[FxSpec],
    score: &Score,
    events: &[Vec<Event>],
    sr: f32,
    path: &str,
) -> Result<Vec<Fx>, String> {
    specs
        .iter()
        .enumerate()
        .map(|(i, spec)| {
            let mut trig = vec![];
            if let FxSpec::Duck(d) = spec {
                let ti = score
                    .tracks
                    .iter()
                    .position(|t| t.name == d.source)
                    .ok_or_else(|| {
                        format!(
                            "{path}.fx[{i}]: duck の source トラック '{}' がありません",
                            d.source
                        )
                    })?;
                trig = events[ti]
                    .iter()
                    .filter(|e| matches!(e.ev, Ev::On { .. }))
                    .map(|e| e.frame)
                    .collect();
                trig.dedup();
            }
            Ok(Fx::new(spec, sr, trig))
        })
        .collect()
}

impl TrackRt {
    fn process(
        &mut self,
        pos: u64,
        n: usize,
        ctx: &Ctx,
        out_l: &mut [f32; CTRL],
        out_r: &mut [f32; CTRL],
    ) {
        let (mut bl, mut br) = ([0f32; CTRL], [0f32; CTRL]);
        for i in 0..n {
            let f = pos + i as u64;
            while let Some(e) = self.events.get(self.ei) {
                if e.frame > f {
                    break;
                }
                match e.ev {
                    Ev::On {
                        id,
                        midi,
                        vel,
                        legato,
                        len,
                    } => self.inst.note_on(id, midi, vel, legato, len),
                    Ev::Off { id } => self.inst.note_off(id),
                }
                self.ei += 1;
            }
            (bl[i], br[i]) = self.inst.next();
        }
        for fx in &mut self.fx {
            fx.process(&mut bl[..n], &mut br[..n], ctx);
        }
        let (tl, tr) = balance(self.volume, self.pan);
        for i in 0..n {
            // 音量・パンの変化は ~5ms で滑らかに追従
            self.gl += (tl - self.gl) * 0.004;
            self.gr += (tr - self.gr) * 0.004;
            out_l[i] += bl[i] * self.gl;
            out_r[i] += br[i] * self.gr;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../examples/neon_highway.yaml");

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
}
