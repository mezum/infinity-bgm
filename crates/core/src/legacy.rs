//! 配線にする前の描画 (トラックごとに 音源 → fx の列 → 音量・パン → マスター)。新しい描画 (`graph`) と PCM を比べるためだけに残す
//! (docs/node_graph.md 9 章の段 1a。段 1b の最初で消す)。中身は段 1a の前の `render.rs` のまま (並列と計測の口だけ外した)

use crate::fx::{BandLimit, Fx, FxSpec, Limiter, LookaheadLimiter, ScBuf};
use crate::render::{
    CTRL, Ctx, Event, Events, FtzGuard, Lane, SAMPLE_RATE, SEG, SUB, Target, Timeline, balance,
    build_fx, preroll, resolve,
};
use crate::score::Score;
use crate::synth::new_instrument;
use ibgm_sdk::Instrument as InstrumentRt;
use ibgm_sdk::{BlockEvent, MAX_BLOCK};

/// 譜面を古い描画で一括に描く (1 スレッド)
pub fn render(score: &Score) -> Result<Vec<f32>, String> {
    let mut r = Legacy::new(score)?;
    let mut pcm = vec![0.0; r.total as usize * 2];
    let _ftz = FtzGuard::new();
    let mut done = 0;
    while done < r.total as usize {
        if r.buf_at == r.buf_len {
            r.render_seg();
        }
        let k = (r.buf_len - r.buf_at).min(r.total as usize - done);
        pcm[done * 2..(done + k) * 2].copy_from_slice(&r.buf[r.buf_at * 2..(r.buf_at + k) * 2]);
        r.buf_at += k;
        done += k;
    }
    Ok(pcm)
}

/// トラック 1 本分の実行時状態
struct TrackRt {
    inst: Box<dyn InstrumentRt>,
    fx: Vec<Fx>,
    events: Vec<Event>,
    ei: usize,
    lanes: Vec<Lane>,
    volume: f32,
    pan: f32,
    gl: f32,
    gr: f32,
    input: f32,
    gi: f32,
    vpi: [(f32, f32, f32); SUB],
    inst_ev: Events,
    fx_ev: Vec<Events>,
    mixed: Vec<ScBuf>,
    lag: Vec<[f32; 2]>,
    lag_at: usize,
}

struct Legacy {
    tl: Timeline,
    total: u64,
    tracks: Vec<TrackRt>,
    /// トラックごとの区間の信号 (fx 通過後・volume 前。サイドチェインの検出に使う)
    outs: Vec<Vec<ScBuf>>,
    levels: Vec<Vec<usize>>,
    master_fx: Vec<Fx>,
    master_lanes: Vec<Lane>,
    master_vol: f32,
    master_gain: f32,
    ceiling: f32,
    band: BandLimit,
    limiter: Limiter,
    lookahead: Option<LookaheadLimiter>,
    head: u64,
    rpos: u64,
    sr: f32,
    buf: Vec<f32>,
    buf_at: usize,
    buf_len: usize,
    master_ev: Vec<Events>,
}

/// いまの区間
struct Seg {
    p0: u64,
    n: usize,
    ctxs: Vec<Ctx>,
}

impl Legacy {
    fn new(score: &Score) -> Result<Legacy, String> {
        let sr = SAMPLE_RATE as f32;
        let (res, total) = resolve(score)?;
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
            let inst = new_instrument(&t.inst, seed, sr).map_err(|e| format!("{path}: {e}"))?;
            let fx = build_fx(&t.fx, score, &all_events, sr, &path, Some(ti))?;
            let lanes = res.lanes(&t.clips, &t.fx, Some(&t.inst), &path)?;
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
                vpi: [(0.0, 0.0, 0.0); SUB],
                inst_ev: vec![],
                fx_ev: vec![vec![]; t.fx.len()],
                mixed: vec![[[0.0; MAX_BLOCK]; 2]; SEG / MAX_BLOCK],
                lag: vec![],
                lag_at: 0,
            });
        }
        let lat = |fx: &[FxSpec]| fx.iter().map(FxSpec::latency).sum::<usize>();
        let inst_lat = |i: &crate::score::Instrument| match i {
            crate::score::Instrument::Synth(p) if p.oversample => ibgm_dsp::os::DOWN4_DELAY,
            _ => 0,
        };
        let lats: Vec<usize> = score
            .tracks
            .iter()
            .map(|t| lat(&t.fx) + inst_lat(&t.inst))
            .collect();
        let lmax = lats.iter().copied().max().unwrap_or(0);
        for (t, l) in tracks.iter_mut().zip(&lats) {
            (t.gl, t.gr) = balance(t.volume, t.pan);
            t.lag = vec![[0.0; 2]; lmax - l];
        }
        let master_fx = build_fx(&score.master.fx, score, &all_events, sr, "master", None)?;
        let lookahead = score.master.lookahead.then(|| LookaheadLimiter::new(sr));
        let head = (lmax
            + lat(&score.master.fx)
            + lookahead.as_ref().map_or(0, LookaheadLimiter::delay)) as u64;
        let levels = sc_levels(&tracks)?;
        let master_lanes = res.lanes(&score.master.clips, &score.master.fx, None, "master")?;
        Ok(Legacy {
            tl: res.tl,
            total,
            master_ev: vec![vec![]; master_fx.len()],
            outs: vec![vec![[[0.0; MAX_BLOCK]; 2]; SEG / MAX_BLOCK]; tracks.len()],
            tracks,
            levels,
            master_fx,
            master_lanes,
            master_vol: score.master.volume,
            master_gain: score.master.volume,
            ceiling: 10f32.powf(score.master.ceiling.min(0.0) / 20.0),
            band: BandLimit::new(sr),
            limiter: Limiter::new(sr),
            lookahead,
            head,
            rpos: 0,
            sr,
            buf: vec![0.0; 2 * SEG],
            buf_at: 0,
            buf_len: 0,
        })
    }

    fn render_seg(&mut self) {
        let p0 = self.rpos;
        let n = (self.total + self.head - p0).min(SEG as u64) as usize;
        let ctxs = (0..n.div_ceil(CTRL))
            .map(|j| {
                let frame = p0 + (j * CTRL) as u64;
                let (beat, bpm) = self.tl.at_frame(frame);
                Ctx {
                    sr: self.sr,
                    spb: (60.0 / bpm) as f32 * self.sr,
                    beat,
                    frame,
                }
            })
            .collect();
        let seg = Seg { p0, n, ctxs };
        for ids in &self.levels {
            for &ti in ids {
                let mut out = std::mem::take(&mut self.outs[ti]);
                self.tracks[ti].run_seg(&seg, &self.outs, &mut out);
                self.outs[ti] = out;
            }
        }
        for (c, ctxs) in seg.ctxs.chunks(SUB).enumerate() {
            let b0 = c * MAX_BLOCK;
            let n = (n - b0).min(MAX_BLOCK);
            let mut vol = [0.0; SUB];
            self.master_ev.iter_mut().for_each(Vec::clear);
            for (j, c) in ctxs.iter().enumerate() {
                let at = (j * CTRL) as u32;
                for l in &mut self.master_lanes {
                    if let Some(v) = l.value(c.frame) {
                        match &l.target {
                            Target::Volume => self.master_vol = v,
                            Target::Fx(i, name) => {
                                if let Some(k) = self.master_fx[*i].index(name) {
                                    self.master_ev[*i].push((at, BlockEvent::Set(k as u32, v)));
                                }
                            }
                            _ => {}
                        }
                    }
                }
                vol[j] = self.master_vol;
                for e in &mut self.master_ev {
                    e.push((at, BlockEvent::Control(*c)));
                }
            }
            let (mut ml, mut mr) = ([0f32; MAX_BLOCK], [0f32; MAX_BLOCK]);
            for t in &self.tracks {
                let [tl, tr] = &t.mixed[c];
                for i in 0..n {
                    ml[i] += tl[i];
                    mr[i] += tr[i];
                }
            }
            for (fx, ev) in self.master_fx.iter_mut().zip(&self.master_ev) {
                let key = fx.sc.map(|d| {
                    let k = &self.outs[d][c];
                    [&k[0][..], &k[1][..]]
                });
                fx.run_sc(&mut ml[..n], &mut mr[..n], key, ev);
            }
            for i in 0..n {
                self.master_gain += (vol[i / CTRL] - self.master_gain) * 0.004;
                let (mut l, mut r) = (ml[i] * self.master_gain, mr[i] * self.master_gain);
                self.band.process(&mut l, &mut r);
                match &mut self.lookahead {
                    Some(la) => la.process(&mut l, &mut r, self.ceiling),
                    None => self.limiter.process(&mut l, &mut r, self.ceiling),
                }
                self.buf[(b0 + i) * 2] = l;
                self.buf[(b0 + i) * 2 + 1] = r;
            }
        }
        self.rpos += n as u64;
        (self.buf_at, self.buf_len) = (self.head.saturating_sub(p0).min(n as u64) as usize, n);
    }
}

/// サイドチェインの段 (検出元が前の段に来るように。循環はエラー)
fn sc_levels(tracks: &[TrackRt]) -> Result<Vec<Vec<usize>>, String> {
    fn visit(
        i: usize,
        tracks: &[TrackRt],
        mark: &mut [u8],
        out: &mut Vec<usize>,
    ) -> Result<(), String> {
        match mark[i] {
            2 => return Ok(()),
            1 => {
                return Err(format!(
                    "tracks[{i}]: comp のサイドチェインが循環しています"
                ));
            }
            _ => {}
        }
        mark[i] = 1;
        for d in tracks[i].fx.iter().filter_map(|f| f.sc) {
            visit(d, tracks, mark, out)?;
        }
        mark[i] = 2;
        out.push(i);
        Ok(())
    }
    let mut mark = vec![0u8; tracks.len()];
    let mut order = vec![];
    for i in 0..tracks.len() {
        visit(i, tracks, &mut mark, &mut order)?;
    }
    let mut level = vec![0; tracks.len()];
    for &i in &order {
        let srcs = tracks[i].fx.iter().filter_map(|f| f.sc);
        level[i] = srcs.map(|d| level[d] + 1).max().unwrap_or(0);
    }
    let mut levels = vec![vec![]; level.iter().max().map_or(0, |&m| m + 1)];
    for (i, &l) in level.iter().enumerate() {
        levels[l].push(i);
    }
    Ok(levels)
}

impl TrackRt {
    fn run_seg(&mut self, seg: &Seg, outs: &[Vec<ScBuf>], out: &mut [ScBuf]) {
        for (c, ctxs) in seg.ctxs.chunks(SUB).enumerate() {
            let b0 = c * MAX_BLOCK;
            let n = (seg.n - b0).min(MAX_BLOCK);
            out[c] = self.process(seg.p0 + b0 as u64, n, ctxs, c, outs);
            self.mix(n, &out[c], c);
        }
    }

    fn process(&mut self, p0: u64, n: usize, ctxs: &[Ctx], c: usize, outs: &[Vec<ScBuf>]) -> ScBuf {
        self.inst_ev.clear();
        self.fx_ev.iter_mut().for_each(Vec::clear);
        for (j, c) in ctxs.iter().enumerate() {
            let at = (j * CTRL) as u32;
            for l in &mut self.lanes {
                if let Some(v) = l.value(c.frame) {
                    match &l.target {
                        Target::Volume => self.volume = v,
                        Target::Pan => self.pan = v,
                        Target::Input => self.input = v,
                        Target::Inst(i) => self.inst_ev.push((at, BlockEvent::Set(*i as u32, v))),
                        Target::Fx(i, name) => {
                            if let Some(k) = self.fx[*i].index(name) {
                                self.fx_ev[*i].push((at, BlockEvent::Set(k as u32, v)));
                            }
                        }
                    }
                }
            }
            self.vpi[j] = (self.volume, self.pan, self.input);
            self.inst_ev.push((at, BlockEvent::Control(*c)));
            for e in &mut self.fx_ev {
                e.push((at, BlockEvent::Control(*c)));
            }
            let end = (c.frame + CTRL as u64).min(p0 + n as u64);
            while let Some(e) = self.events.get(self.ei)
                && e.frame < end
            {
                let at = e.frame.saturating_sub(p0) as u32;
                self.inst_ev.push((at, e.ev.block()));
                self.ei += 1;
            }
        }
        let [mut bl, mut br] = [[0f32; MAX_BLOCK]; 2];
        self.inst.run(&mut bl[..n], &mut br[..n], &self.inst_ev);
        for i in 0..n {
            let input = self.vpi[i / CTRL].2;
            if self.gi != 1.0 || input != 1.0 {
                self.gi += (input - self.gi) * 0.004;
                if (self.gi - input).abs() < 1e-4 {
                    self.gi = input;
                }
                bl[i] *= self.gi;
                br[i] *= self.gi;
            }
        }
        for (fx, ev) in self.fx.iter_mut().zip(&self.fx_ev) {
            let key = fx.sc.map(|d| {
                let k = &outs[d][c];
                [&k[0][..], &k[1][..]]
            });
            fx.run_sc(&mut bl[..n], &mut br[..n], key, ev);
        }
        [bl, br]
    }

    fn mix(&mut self, n: usize, b: &ScBuf, c: usize) {
        let [out_l, out_r] = &mut self.mixed[c];
        out_l[..n].fill(0.0);
        out_r[..n].fill(0.0);
        let (mut tl, mut tr) = (0.0, 0.0);
        for i in 0..n {
            if i % CTRL == 0 {
                let (v, p, _) = self.vpi[i / CTRL];
                (tl, tr) = balance(v, p);
            }
            self.gl += (tl - self.gl) * 0.004;
            self.gr += (tr - self.gr) * 0.004;
            out_l[i] += b[0][i] * self.gl;
            out_r[i] += b[1][i] * self.gr;
            if let Some(x) = self.lag.get_mut(self.lag_at) {
                std::mem::swap(&mut x[0], &mut out_l[i]);
                std::mem::swap(&mut x[1], &mut out_r[i]);
                self.lag_at = (self.lag_at + 1) % self.lag.len();
            }
        }
    }
}
