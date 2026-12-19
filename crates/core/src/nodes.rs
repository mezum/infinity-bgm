//! 段 5 のノード (docs/node_graph.md 4.5〜4.9): voices・merge・mux・downmix・loopback-send / loopback-receive。

use crate::graph::{Buf, Chunk, Kind, Node, Port};
use crate::render::CTRL;
use ibgm_sdk::BlockEvent;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// 番号の長さの上限 (SDK の `MAX_COUNT`。桁違いの値を確保の前に止めるだけ。10 章 D12)
pub(crate) const MAX_COUNT: usize = ibgm_sdk::MAX_COUNT as usize;
/// ループバックの遅れの下限 (10 章 D10 = `MAX_BLOCK`)
pub(crate) const MIN_LOOP_DELAY: u32 = ibgm_sdk::MAX_BLOCK as u32;

/// 声 1 つの状態
#[derive(Clone, Default)]
struct Voice {
    /// 鳴らしているノートの id (ゲートが開いている間だけ)
    id: Option<u32>,
    /// 発音した・閉じた描画の位置
    on_at: u64,
    off_at: u64,
    pitch: f32,
    velocity: f32,
}

/// 声に分ける (4.7・D21)。出力は `notes[i]`、`pitch[i]`・`gate[i]`・`velocity[i]` の順
pub(crate) struct Voices {
    v: Vec<Voice>,
}

impl Voices {
    pub fn new(n: usize) -> Voices {
        Voices {
            v: vec![Voice::default(); n],
        }
    }

    /// ノートオンの行き先と、奪ったなら前のノートの id
    fn pick(&self, legato: bool) -> (usize, Option<u32>) {
        let open = |x: &&Voice| x.id.is_some();
        // レガートは、開いている声 (いちばん新しく発音したもの) に続ける
        if legato
            && let Some(k) = (0..self.v.len())
                .filter(|&k| open(&&self.v[k]))
                .max_by_key(|&k| (self.v[k].on_at, k))
        {
            return (k, None);
        }
        // 閉じてからいちばん経った声 (同じなら番号の小さい声)
        if let Some(k) = (0..self.v.len())
            .filter(|&k| !open(&&self.v[k]))
            .min_by_key(|&k| (self.v[k].off_at, k))
        {
            return (k, None);
        }
        // 全部鳴っていれば、いちばん前に発音した声を奪う
        let k = (0..self.v.len())
            .min_by_key(|&k| (self.v[k].on_at, k))
            .unwrap();
        (k, self.v[k].id)
    }
}

impl Node for Voices {
    fn inputs(&self) -> Vec<Port> {
        vec![Port::new("notes", Kind::Events)]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        let n = self.v.len();
        let mut o: Vec<(String, Kind)> = (0..n)
            .map(|i| (format!("notes[{i}]"), Kind::Events))
            .collect();
        for name in ["pitch", "gate", "velocity"] {
            o.extend((0..n).map(|i| (format!("{name}[{i}]"), Kind::Mono)));
        }
        o
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let n = self.v.len();
        let (notes, vals) = outs.split_at_mut(n);
        for o in notes.iter_mut() {
            if let Buf::Events(e) = o {
                e.clear();
            }
        }
        let x = ins[0].map_or(&[][..], Buf::events);
        // 値は出来事の位置まで今の値で埋める
        let mut done = 0;
        let mut fill = |v: &[Voice], vals: &mut [Buf], upto: usize| {
            for (i, x) in v.iter().enumerate() {
                let g = if x.id.is_some() { 1.0 } else { 0.0 };
                for (k, val) in [x.pitch, g, x.velocity].into_iter().enumerate() {
                    vals[k * n + i].value_mut()[0][done..upto].fill(val);
                }
            }
            done = upto;
        };
        for &(t, e) in x {
            fill(&self.v, vals, t as usize);
            let at = ch.p0 + t as u64;
            let push = |notes: &mut [Buf], k: usize, e| {
                if let Buf::Events(v) = &mut notes[k] {
                    v.push((t, e));
                }
            };
            match e {
                BlockEvent::NoteOn {
                    id,
                    midi,
                    vel,
                    legato,
                    ..
                } => {
                    let (k, stolen) = self.pick(legato);
                    if let Some(old) = stolen {
                        push(notes, k, BlockEvent::NoteOff(old));
                    }
                    let v = &mut self.v[k];
                    if !(legato && v.id.is_some()) {
                        v.on_at = at;
                    }
                    v.id = Some(id);
                    v.pitch = midi.unwrap_or(v.pitch);
                    v.velocity = vel;
                    push(notes, k, e);
                }
                BlockEvent::NoteOff(id) => {
                    // 奪われた・レガートで置き換わったノートの NoteOff は捨てる (もう送ってある・続いている)
                    if let Some(k) = self.v.iter().position(|v| v.id == Some(id)) {
                        self.v[k].id = None;
                        self.v[k].off_at = at;
                        push(notes, k, e);
                    }
                }
                _ => {}
            }
        }
        fill(&self.v, vals, ch.n);
    }
}

/// イベントの合流 (4.8)。同じ時刻はノートオンを先、その中は入力の番号の順。id は (入力の番号, 元の id) ごとに出現の順に 1 から振り直す
pub(crate) struct Merge {
    pub n: usize,
    ids: HashMap<(usize, u32), u32>,
    next: u32,
}

impl Merge {
    pub fn new(n: usize) -> Merge {
        Merge {
            n,
            ids: HashMap::new(),
            next: 1,
        }
    }
}

impl Node for Merge {
    fn inputs(&self) -> Vec<Port> {
        (0..self.n)
            .map(|k| Port::new(format!("in[{k}]"), Kind::Events))
            .collect()
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("notes".into(), Kind::Events)]
    }
    fn run(&mut self, _: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let mut all: Vec<(u32, bool, usize, BlockEvent)> = vec![];
        for (k, x) in ins.iter().enumerate() {
            let x = x.map_or(&[][..], Buf::events);
            all.extend(
                x.iter()
                    .map(|&(t, e)| (t, !matches!(e, BlockEvent::NoteOn { .. }), k, e)),
            );
        }
        // 安定な並べ替え (同じ入力の中の並びを保つ)
        all.sort_by_key(|x| (x.0, x.1, x.2));
        let Buf::Events(y) = &mut outs[0] else {
            unreachable!()
        };
        y.clear();
        for (t, _, k, e) in all {
            let e = match e {
                BlockEvent::NoteOn {
                    id,
                    midi,
                    vel,
                    legato,
                    len,
                } => {
                    let new = self.next;
                    self.next = self.next.wrapping_add(1);
                    self.ids.insert((k, id), new);
                    BlockEvent::NoteOn {
                        id: new,
                        midi,
                        vel,
                        legato,
                        len,
                    }
                }
                BlockEvent::NoteOff(id) => match self.ids.remove(&(k, id)) {
                    Some(new) => BlockEvent::NoteOff(new),
                    None => continue,
                },
                e => e,
            };
            y.push((t, e));
        }
    }
}

/// 入力を選ぶ (4.5)。`select` は制御ブロックの頭の値 (小数を切り捨て、範囲の外は端)。`fade` > 0 なら切り替わりを直線で混ぜる
pub(crate) struct Mux {
    pub n: usize,
    pub select: f32,
    pub fade: u32,
    cur: usize,
    prev: usize,
    /// 切り替わりからのサンプル数 (`fade` 以上で混ぜ終わり)
    pos: u32,
}

impl Mux {
    pub fn new(n: usize, select: f32, fade: u32) -> Mux {
        let mut m = Mux {
            n,
            select,
            fade,
            cur: 0,
            prev: 0,
            pos: fade,
        };
        m.cur = m.index();
        m.prev = m.cur;
        m
    }

    fn index(&self) -> usize {
        (self.select.max(0.0) as usize).min(self.n.saturating_sub(1))
    }
}

impl Node for Mux {
    fn inputs(&self) -> Vec<Port> {
        let mut p: Vec<Port> = (0..self.n)
            .map(|k| Port::new(format!("in[{k}]"), Kind::Stereo))
            .collect();
        p.push(Port::new("select", Kind::Mono));
        p
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Stereo)]
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let y = outs[0].value_mut();
        let get = |k: usize, c: usize, i: usize| ins[k].map_or(0.0, |b| b.value()[c][i]);
        for i in 0..ch.n {
            if i % CTRL == 0 {
                if let Some(v) = ins[self.n].map(|b| b.value()[0][i]).filter(|v| !v.is_nan()) {
                    self.select = v;
                }
                let k = self.index();
                if k != self.cur {
                    (self.prev, self.cur, self.pos) = (self.cur, k, 0);
                }
            }
            let a = if self.pos < self.fade {
                self.pos as f32 / self.fade as f32
            } else {
                1.0
            };
            self.pos = self.pos.saturating_add(1);
            for (c, y) in y.iter_mut().enumerate() {
                let x = get(self.cur, c, i);
                y[i] = if a < 1.0 {
                    get(self.prev, c, i) * (1.0 - a) + x * a
                } else {
                    x
                };
            }
        }
    }
}

/// ステレオ → モノ ((left + right) × 0.5。4.6)
pub(crate) struct Downmix;

impl Node for Downmix {
    fn inputs(&self) -> Vec<Port> {
        vec![Port::new("audio", Kind::Stereo)]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Mono)]
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], outs: &mut [Buf]) {
        let y = &mut outs[0].value_mut()[0][..ch.n];
        match ins[0].map(Buf::value) {
            Some([l, r]) => y
                .iter_mut()
                .zip(l.iter().zip(r))
                .for_each(|(y, (l, r))| *y = (l + r) * 0.5),
            _ => y.fill(0.0),
        }
    }
}

/// send の入力の履歴 (描画の位置 p を `p % 長さ` に。長さは読む receive の `delay` の最大 + `SEG` なので、
/// 同じチャンクの書き込みが読み出しの所を上書きしない)
pub(crate) type LoopRing = Arc<Mutex<Vec<[f32; 2]>>>;

pub(crate) fn loop_ring(max_delay: u32) -> LoopRing {
    Arc::new(Mutex::new(vec![
        [0.0; 2];
        max_delay as usize + crate::render::SEG
    ]))
}

/// ループバックの送り (4.9)。入力を履歴に書く
pub(crate) struct LoopSend(pub LoopRing);

impl Node for LoopSend {
    fn inputs(&self) -> Vec<Port> {
        vec![Port::new("audio", Kind::Stereo)]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![]
    }
    fn run(&mut self, ch: &Chunk, ins: &[Option<&Buf>], _: &mut [Buf]) {
        let mut ring = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let len = ring.len() as u64;
        for i in 0..ch.n {
            let x = ins[0].map_or([0.0; 2], |b| [b.value()[0][i], b.value()[1][i]]);
            ring[((ch.p0 + i as u64) % len) as usize] = x;
        }
    }
}

/// ループバックの受け (4.9)。send の入力を `delay` サンプル遅らせて出す (曲頭から `delay` の間は無音)。
/// エンジンは `delay` 以下の区切りで回すので、読む所は前の区切りまでに書き終わっている
pub(crate) struct LoopReceive {
    pub from: String,
    pub delay: u32,
    pub ring: LoopRing,
}

impl Node for LoopReceive {
    fn inputs(&self) -> Vec<Port> {
        vec![]
    }
    fn outputs(&self) -> Vec<(String, Kind)> {
        vec![("audio".into(), Kind::Stereo)]
    }
    fn loop_from(&self) -> Option<&str> {
        Some(&self.from)
    }
    fn run(&mut self, ch: &Chunk, _: &[Option<&Buf>], outs: &mut [Buf]) {
        let ring = self
            .ring
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let len = ring.len() as u64;
        let [l, r] = outs[0].value_mut() else {
            unreachable!()
        };
        for i in 0..ch.n {
            let p = ch.p0 + i as u64;
            let x = match p.checked_sub(self.delay as u64) {
                Some(q) => ring[(q % len) as usize],
                None => [0.0; 2],
            };
            (l[i], r[i]) = (x[0], x[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Ctx;

    fn on(id: u32, midi: f32, legato: bool) -> BlockEvent {
        BlockEvent::NoteOn {
            id,
            midi: Some(midi),
            vel: 0.5,
            legato,
            len: 0,
        }
    }

    fn run(node: &mut dyn Node, n: usize, ins: &[Option<&Buf>]) -> Vec<Buf> {
        let ctxs = vec![Ctx::default(); n.div_ceil(CTRL)];
        let ch = Chunk {
            p0: 0,
            n,
            ctxs: &ctxs,
        };
        let mut outs: Vec<Buf> = node
            .outputs()
            .into_iter()
            .map(|(_, k)| match k {
                Kind::Events => Buf::Events(vec![]),
                Kind::Mono => Buf::Value(vec![vec![0.0; n]]),
                Kind::Stereo => Buf::Value(vec![vec![0.0; n]; 2]),
            })
            .collect();
        node.run(&ch, ins, &mut outs);
        outs
    }

    /// 割り当て (閉じてからいちばん経った声)・奪い方 (いちばん前に発音した声。前のノートの NoteOff を直前に)・レガート (同じ声)
    #[test]
    fn voices_assign_steal_legato() {
        let x = Buf::Events(vec![
            (0, on(1, 60.0, false)),
            (1, on(2, 62.0, false)),
            (2, on(3, 64.0, false)), // 全部鳴っている → 声 0 を奪う
            (3, BlockEvent::NoteOff(2)),
            (4, BlockEvent::NoteOff(3)),
            (5, on(4, 65.0, false)),     // 先に閉じた声 1
            (6, on(5, 67.0, true)),      // レガート → 開いている声 1
            (7, BlockEvent::NoteOff(4)), // 置き換わったノート → 捨てる
            (8, BlockEvent::NoteOff(1)), // 奪われたノート → 捨てる
        ]);
        let mut v = Voices::new(2);
        let o = run(&mut v, 10, &[Some(&x)]);
        let ids = |b: &Buf| -> Vec<(u32, String)> {
            b.events()
                .iter()
                .map(|(t, e)| match e {
                    BlockEvent::NoteOn { id, .. } => (*t, format!("on{id}")),
                    BlockEvent::NoteOff(id) => (*t, format!("off{id}")),
                    _ => (*t, "?".into()),
                })
                .collect()
        };
        let s = |v: &[(u32, &str)]| -> Vec<(u32, String)> {
            v.iter().map(|(t, x)| (*t, x.to_string())).collect()
        };
        assert_eq!(
            ids(&o[0]),
            s(&[(0, "on1"), (2, "off1"), (2, "on3"), (4, "off3")])
        );
        assert_eq!(
            ids(&o[1]),
            s(&[(1, "on2"), (3, "off2"), (5, "on4"), (6, "on5")])
        );
        // pitch[1]・gate[0]
        assert_eq!(
            o[3].value()[0][..],
            [0.0, 62.0, 62.0, 62.0, 62.0, 65.0, 67.0, 67.0, 67.0, 67.0]
        );
        assert_eq!(
            o[4].value()[0][..],
            [1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        );
    }

    /// 合流: 時刻順・同じ時刻はノートオンを先・入力の番号の順、id は出現の順に 1 から
    #[test]
    fn merge_renumbers_ids() {
        let a = Buf::Events(vec![(5, on(7, 60.0, false)), (10, BlockEvent::NoteOff(7))]);
        let b = Buf::Events(vec![
            (5, BlockEvent::NoteOff(9)),
            (5, on(7, 62.0, false)),
            (10, BlockEvent::NoteOff(7)),
        ]);
        let mut m = Merge::new(2);
        let o = run(&mut m, 16, &[Some(&a), Some(&b)]);
        let got: Vec<_> = o[0]
            .events()
            .iter()
            .map(|(t, e)| match e {
                BlockEvent::NoteOn { id, midi, .. } => (*t, *id, midi.unwrap()),
                BlockEvent::NoteOff(id) => (*t, *id, -1.0),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(
            got,
            [(5, 1, 60.0), (5, 2, 62.0), (10, 1, -1.0), (10, 2, -1.0)]
        );
    }

    /// 切り替え: select は制御ブロックの頭で読み、範囲の外は端。fade のあいだは直線で混ぜる
    #[test]
    fn mux_switches() {
        let n = 2 * CTRL;
        let a = Buf::Value(vec![vec![1.0; n]; 2]);
        let b = Buf::Value(vec![vec![2.0; n]; 2]);
        let mut sel = vec![f32::NAN; n];
        sel[CTRL..].fill(7.0);
        let sel = Buf::Value(vec![sel]);
        let o = run(
            &mut Mux::new(2, 0.0, 0),
            n,
            &[Some(&a), Some(&b), Some(&sel)],
        );
        assert_eq!(o[0].value()[1][CTRL - 1..CTRL + 1], [1.0, 2.0]);
        let o = run(
            &mut Mux::new(2, 0.0, 4),
            n,
            &[Some(&a), Some(&b), Some(&sel)],
        );
        assert_eq!(
            o[0].value()[0][CTRL - 1..CTRL + 5],
            [1.0, 1.0, 1.25, 1.5, 1.75, 2.0]
        );
    }
}
