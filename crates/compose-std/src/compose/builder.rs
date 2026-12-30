//! 譜面の組み立て: clip・トラック・配置を溜めて [`Draft`] にする [`Builder`]

use super::Part::*;
use super::{Plan, ending, root_name, sound};
use crate::fx::FxSpec;
use crate::score::{
    Bus, ChordBars, ChordProg, Clip, Curve, Draft, Follow, Instrument, KeyChange, Master, Meter,
    MeterChange, NoteSeq, Osc, Placement, Pos, Section, TempoChange, Track,
};
use std::collections::BTreeMap;

pub(super) fn pos(beat: f64) -> Pos {
    let bar = (beat / 4.0).floor();
    Pos {
        bar: bar as u32 + 1,
        beat: beat - bar * 4.0 + 1.0,
    }
}

pub fn beat_of(p: Pos) -> f64 {
    (p.bar as f64 - 1.0) * 4.0 + p.beat - 1.0
}

/// 値を保った hold から次の値へ移る直線の長さ (拍)。幅やフィルタの瞬時の切り替えによるクリックを避ける (138 BPM で ~27 ms)
pub const HOLD_EDGE: f64 = 0.0625;

/// オートメーションの値の印: トラックの静的な値 (音量・エフェクトなどに書いた値)。`REST * 1.1` ならその 1.1 倍。
/// 編曲は音色やエフェクトの値が決まる前に走るので、「元に戻す」はこれで書き、[`Builder::finish`] で値に直す。
/// 負の値を取らない param ([`rest_value`]) だけで使える
pub const REST: f32 = -1.0;

/// [`REST`] で書ける param の、いまの静的な値 (そのエフェクト・フィルタが無ければ None)
fn rest_value(t: &Track, param: &str) -> Option<f32> {
    let fx = |f: fn(&FxSpec) -> Option<f32>| t.fx.iter().find_map(f);
    match param {
        "volume" => Some(t.volume),
        "filter.cutoff" => match &t.inst {
            crate::score::Instrument::Synth(s) => Some(s.filter.cutoff),
            _ => None,
        },
        "release" | "env2.decay" => match &t.inst {
            crate::score::Instrument::Synth(s) => s.num(param),
            _ => None,
        },
        "fx.reverb.mix" => fx(|f| match f {
            FxSpec::Reverb(x) => Some(x.mix),
            _ => None,
        }),
        "fx.delay.mix" => fx(|f| match f {
            FxSpec::Delay(x) => Some(x.mix),
            _ => None,
        }),
        "fx.width.amount" => fx(|f| match f {
            FxSpec::Width(x) => Some(x.amount),
            _ => None,
        }),
        _ => None,
    }
}

/// 印 ([`REST`]) で書いた値を、いまの静的な値に直す
fn resolve_rests(clips: &mut BTreeMap<String, Clip>, t: &mut Track) {
    for i in 0..t.clips.len() {
        let Some(param) = t.clips[i].param.as_deref() else {
            continue;
        };
        let Some(rest) = rest_value(t, param) else {
            continue;
        };
        let mut c = clips[&t.clips[i].clip].clone();
        let Some(env) = c.env.as_mut().filter(|e| e.0.iter().any(|x| x.1 < 0.0)) else {
            continue;
        };
        for x in env.0.iter_mut().filter(|x| x.1 < 0.0) {
            // 静的な値そのものは丸めない
            x.1 = if x.1 == REST {
                rest
            } else {
                (x.1 / REST * rest * 1e4).round() / 1e4
            };
        }
        let name = format!("{}_rest{rest}", t.clips[i].clip);
        clips.insert(name.clone(), c);
        t.clips[i].clip = name;
    }
}

/// hold (値が一定の env の配置) を、同じ param の次の配置の頭 (の HOLD_EDGE 拍前) まで伸ばす。レンダラは配置を
/// またいで点を直線で結ぶので、1 拍だけの hold のままだと次の配置まで値が動き続ける。同じ位置で後から上書きされる
/// hold は除く
fn extend_holds(clips: &mut BTreeMap<String, Clip>, ps: &mut Vec<Placement>) {
    let constant = |c: &Clip| {
        c.env
            .as_ref()
            .and_then(|e| e.0.first().filter(|f| e.0.iter().all(|x| x.1 == f.1)))
            .map(|f| f.1)
    };
    let mut dead = vec![];
    for i in 0..ps.len() {
        let (Some(param), Some(v)) = (&ps[i].param, constant(&clips[&ps[i].clip])) else {
            continue;
        };
        let at = beat_of(ps[i].at);
        // 次の配置 = 開始が後のもの (同じ開始なら譜面で後のもの。レンダラの並べ替えは安定なので後の点が勝つ)
        let next = ps
            .iter()
            .enumerate()
            .filter(|(j, q)| q.param.as_ref() == Some(param) && (beat_of(q.at), *j) > (at, i))
            .map(|(_, q)| beat_of(q.at))
            .min_by(f64::total_cmp);
        match next {
            Some(n) if n == at => dead.push(i),
            Some(n) if n - at - HOLD_EDGE > 1.0 => {
                let len = n - at - HOLD_EDGE;
                let name = format!("hold_{v}_{len}");
                clips.entry(name.clone()).or_insert_with(|| Clip {
                    pickup: 0.0,
                    notes: None,
                    env: Some(crate::score::Envelope(vec![(0.0, v), (len, v)])),
                    curve: Curve::Lin,
                });
                ps[i].clip = name;
            }
            _ => {}
        }
    }
    for i in dead.into_iter().rev() {
        ps.remove(i);
    }
}

/// clip の中の音の (トークンの番号, 頭からの拍)。タイで続く音は除く
pub(super) fn clip_notes(c: &Clip) -> Vec<(usize, f64)> {
    use crate::score::Token;
    let (mut b, mut tied, mut v) = (-c.pickup, false, vec![]);
    for (i, t) in c.notes.iter().flat_map(|n| &n.0).enumerate() {
        match t {
            Token::Note { dur, tie, .. } => {
                if !tied {
                    v.push((i, b));
                }
                b += dur;
                tied = *tie;
            }
            Token::Rest { dur } => {
                b += dur;
                tied = false;
            }
            Token::Bar => {}
        }
    }
    v
}

#[derive(Clone)]
pub struct Builder {
    pub clips: BTreeMap<String, Clip>,
    pub tracks: Vec<Track>,
    /// トラックごとの既定の (follow, octave)
    pub defaults: BTreeMap<String, (Follow, i32)>,
    kime: Option<u32>,
    /// セクションの開始小節 (配置の loop はセクションをまたいで合流させない。編集しやすくするため)
    starts: Vec<u32>,
    /// マスターのオートメーション (ドロップ前のギャップ)
    pub(super) master: Vec<Placement>,
    /// バス ([`Builder::bus`])
    pub buses: Vec<Bus>,
    /// シンセの差し込み口に差すオシレータ ([`Builder::osc`])
    pub oscs: Vec<Osc>,
}

impl Builder {
    pub(super) fn new(kime: Option<u32>, starts: Vec<u32>) -> Builder {
        Builder {
            clips: BTreeMap::new(),
            tracks: vec![],
            defaults: BTreeMap::new(),
            kime,
            starts,
            master: vec![],
            buses: vec![],
            oscs: vec![],
        }
    }

    /// トラック `track` のシンセの差し込み口 `slot` (`osc`・`osc2`・`sub`) にオシレータのノードを差す (既にあれば置き換える。
    /// docs/osc_plugin.md 2.7)。ノードは [`sound::wavetable`] など。位置のオートメーションはトラックの clips に `param: osc.position`、
    /// 変調はシンセの mods の行き先 `osc1` (wavetable の位置)
    pub fn osc(&mut self, track: &str, slot: &str, node: crate::score::PluginNode) {
        let i = match self.oscs.iter().position(|o| o.track == track) {
            Some(i) => i,
            None => {
                self.oscs.push(Osc {
                    track: track.into(),
                    ..Osc::default()
                });
                self.oscs.len() - 1
            }
        };
        *self.oscs[i]
            .slot_mut(slot)
            .unwrap_or_else(|| panic!("差し込み口 '{slot}' はありません (osc・osc2・sub)")) =
            Some(node);
    }

    pub fn has(&self, track: &str) -> bool {
        self.tracks.iter().any(|t| t.name == track)
    }

    /// トラックの音源の LFO → パルス幅の変調 (PWM) の mods の番号
    pub(super) fn lfo_pw_route(&self, track: &str) -> Option<usize> {
        let t = self.tracks.iter().find(|t| t.name == track)?;
        let Instrument::Synth(s) = &t.inst else {
            return None;
        };
        s.mods.iter().position(|m| {
            m.dst == crate::synth::ModDst::Pw
                && matches!(
                    m.src,
                    crate::synth::ModSrc::Lfo1 | crate::synth::ModSrc::Lfo2
                )
        })
    }

    pub fn notes(&mut self, name: &str, text: &str) -> String {
        self.clips.entry(name.to_string()).or_insert_with(|| Clip {
            pickup: 0.0,
            notes: Some(NoteSeq::parse(text).unwrap_or_else(|e| panic!("{name}: {e}"))),
            env: None,
            curve: Curve::Lin,
        });
        name.to_string()
    }

    pub fn env(&mut self, name: &str, text: &str, exp: bool) -> String {
        self.clips.entry(name.to_string()).or_insert_with(|| Clip {
            pickup: 0.0,
            notes: None,
            env: Some(crate::score::Envelope::parse(text).unwrap()),
            curve: if exp { Curve::Exp } else { Curve::Lin },
        });
        name.to_string()
    }

    pub fn track(
        &mut self,
        name: &str,
        inst: Instrument,
        volume: f32,
        pan: f32,
        fx: Vec<FxSpec>,
        def: (Follow, i32),
    ) {
        self.tracks.push(Track {
            name: name.into(),
            inst,
            volume,
            pan,
            fx,
            clips: vec![],
        });
        self.defaults.insert(name.into(), def);
    }

    /// バスを作る (docs/node_graph.md 8.1)。入力を足して `fx` の列と音量を掛け、マスターへ送る。
    /// 入力は [`Builder::route`] (トラックの出力を全部) と [`Builder::send`] (fader の後から量を分けて) で足す。
    /// 同じ名前のバスが既にあれば `fx` と音量を置き換える
    pub fn bus(&mut self, name: &str, fx: Vec<FxSpec>, volume: f32) {
        match self.buses.iter_mut().find(|b| b.name == name) {
            Some(b) => (b.fx, b.volume) = (fx, volume),
            None => self.buses.push(Bus {
                name: name.into(),
                volume,
                pan: 0.0,
                fx,
                from: vec![],
                sends: vec![],
                clips: vec![],
            }),
        }
    }

    /// バスの取り出し (無ければチェーン無し・音量 1 で作る)
    pub(super) fn bus_mut(&mut self, name: &str) -> &mut Bus {
        if !self.buses.iter().any(|b| b.name == name) {
            self.bus(name, vec![], 1.0);
        }
        self.buses.iter_mut().find(|b| b.name == name).unwrap()
    }

    /// トラックの出力 (fader の後) を全部バスへ送る (マスターへは直に行かなくなる)
    pub fn route(&mut self, track: &str, bus: &str) {
        let b = self.bus_mut(bus);
        if !b.from.iter().any(|t| t == track) {
            b.from.push(track.into());
        }
    }

    /// トラックの fader の後から `amount` 倍をバスへ分けて送る (マスターへの出力はそのまま)。同じ組なら量を置き換える
    pub fn send(&mut self, track: &str, bus: &str, amount: f32) {
        let b = self.bus_mut(bus);
        match b.sends.iter_mut().find(|x| x.track == track) {
            Some(x) => x.amount = amount,
            None => b.sends.push(crate::score::Send {
                track: track.into(),
                amount,
            }),
        }
    }

    /// `bar` から `bars` 小節を clip のループで埋める。キメの小節は飛ばす (スネア・クラッシュ・キメの clip 以外)
    pub fn put(&mut self, track: &str, clip: &str, bar: u32, bars: u32) {
        if bars == 0 {
            return;
        }
        if let Some(k) = self.kime
            && k >= bar
            && k < bar + bars
            && !matches!(track, "snare" | "crash" | "riser")
            && !clip.ends_with("kime")
        {
            self.put(track, clip, bar, k - bar);
            self.put(track, clip, k + 1, bar + bars - k - 1);
            return;
        }
        let body = self.clips[clip].body_len();
        let loops = ((bars as f64 * 4.0 / body).floor() as u32).max(1);
        let (follow, octave) = self.defaults.get(track).copied().unwrap_or_default();
        self.place(
            track,
            Placement {
                clip: clip.into(),
                at: Pos::bar(bar),
                loops,
                transpose: 0,
                octave,
                follow,
                param: None,
                ahead: 0.0,
            },
        );
    }

    pub fn auto(&mut self, track: &str, clip: &str, bar: u32, param: &str) {
        self.auto_at(track, clip, Pos::bar(bar), param);
    }

    fn auto_at(&mut self, track: &str, clip: &str, at: Pos, param: &str) {
        self.place(
            track,
            Placement {
                clip: clip.into(),
                at,
                loops: 1,
                transpose: 0,
                octave: 0,
                follow: Follow::None,
                param: Some(param.into()),
                ahead: 0.0,
            },
        );
    }

    /// `bars` 小節かけて from → to (指数カーブ) のオートメーション
    pub fn sweep(&mut self, track: &str, param: &str, bar: u32, bars: u32, from: f32, to: f32) {
        self.ramp(track, param, bar, bars, from, to, true);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ramp(
        &mut self,
        track: &str,
        param: &str,
        bar: u32,
        bars: u32,
        from: f32,
        to: f32,
        exp: bool,
    ) {
        let name = format!("{}_{from}_{to}_{bars}", if exp { "sweep" } else { "ramp" });
        let c = self.env(&name, &format!("0={from} {}={to}", bars * 4), exp);
        self.auto(track, &c, bar, param);
    }

    /// 値を固定する (それまでのスイープの終点を上書きする)。finish で同じ param の次の配置の頭まで伸ばす (extend_holds)
    pub fn hold(&mut self, track: &str, param: &str, bar: u32, v: f32) {
        self.hold_at(track, param, Pos::bar(bar), v);
    }

    /// 小節の途中からの [`Builder::hold`]
    pub fn hold_at(&mut self, track: &str, param: &str, at: Pos, v: f32) {
        // 1 点だけの env は長さ 0 で検証に通らないので 2 点にする
        let c = self.env(&format!("hold_{v}"), &format!("0={v} 1={v}"), false);
        self.auto_at(track, &c, at, param);
    }

    /// `track` の `bar` 小節を覆う 1 小節の clip (`only` のどれか) の配置を割って、その小節だけ `clip` にする。
    /// 覆う配置が無ければ false
    pub fn replace_bar(&mut self, track: &str, bar: u32, clip: &str, only: &[&str]) -> bool {
        let one_bar = |c: &str| (self.clips[c].body_len() - 4.0).abs() < 1e-9;
        let Some(t) = self.tracks.iter().position(|t| t.name == track) else {
            return false;
        };
        let Some(i) = self.tracks[t].clips.iter().position(|p| {
            p.param.is_none()
                && only.contains(&p.clip.as_str())
                && one_bar(&p.clip)
                && p.at.beat == 1.0
                && p.at.bar <= bar
                && bar < p.at.bar + p.loops
        }) else {
            return false;
        };
        let pl = self.tracks[t].clips[i].clone();
        let (before, after) = (bar - pl.at.bar, pl.at.bar + pl.loops - bar - 1);
        let mut v = vec![];
        if before > 0 {
            v.push(Placement {
                loops: before,
                ..pl.clone()
            });
        }
        v.push(Placement {
            clip: clip.into(),
            at: Pos::bar(bar),
            loops: 1,
            ..pl.clone()
        });
        if after > 0 {
            v.push(Placement {
                at: Pos::bar(bar + 1),
                loops: after,
                ..pl
            });
        }
        self.tracks[t].clips.splice(i..=i, v);
        true
    }

    /// `track` で名前が `over` で始まる clip の音と同じ時刻に始まる、ほかの clip の音を休符にする (同じ音が 2 つ重なって
    /// その打点だけ大きくならないように)
    pub(super) fn yield_to(&mut self, track: &str, over: &str) {
        let tick = |b: f64| (b * 960.0).round() as i64;
        let Some(t) = self.tracks.iter().find(|t| t.name == track) else {
            return;
        };
        let mut hits = std::collections::BTreeSet::new();
        for p in t
            .clips
            .iter()
            .filter(|p| p.param.is_none() && p.clip.starts_with(over))
        {
            let c = &self.clips[&p.clip];
            for k in 0..p.loops {
                let at = beat_of(p.at) + k as f64 * c.body_len();
                hits.extend(clip_notes(c).iter().map(|x| tick(at + x.1)));
            }
        }
        if !hits.is_empty() {
            self.rest_at(
                track,
                |p| p.clip.starts_with(over),
                |t| hits.contains(&tick(t)),
            );
        }
    }

    /// `track` の音のうち、始まる時刻 (曲頭からの拍) が `hit` に当たるものを休符にする (`keep` の配置は触らない)。
    /// 該当する繰り返しだけ clip を複製して割る。乱数は使わない
    pub(super) fn rest_at(
        &mut self,
        track: &str,
        keep: impl Fn(&Placement) -> bool,
        hit: impl Fn(f64) -> bool,
    ) {
        use crate::score::Token;
        let Some(ti) = self.tracks.iter().position(|t| t.name == track) else {
            return;
        };
        let top = |p: &Placement| p.param.is_some() || keep(p);
        let mut out: Vec<Placement> = vec![];
        for p in std::mem::take(&mut self.tracks[ti].clips) {
            if top(&p) {
                out.push(p);
                continue;
            }
            let c = self.clips[&p.clip].clone();
            let (body, ns) = (c.body_len(), clip_notes(&c));
            // 直前の繰り返しと同じ clip なら 1 つの配置にまとめる
            let start = out.len();
            for k in 0..p.loops {
                let at = beat_of(p.at) + k as f64 * body;
                let rest: Vec<usize> = ns.iter().filter(|x| hit(at + x.1)).map(|x| x.0).collect();
                let mut clip = p.clip.clone();
                if !rest.is_empty() {
                    for i in &rest {
                        clip += &format!("_y{i}");
                    }
                    let mut c = c.clone();
                    let toks = &mut c.notes.as_mut().unwrap().0;
                    for &i in &rest {
                        // タイで続く音も一緒に休ませる
                        for t in &mut toks[i..] {
                            let Token::Note { dur, tie, .. } = *t else {
                                continue;
                            };
                            *t = Token::Rest { dur };
                            if !tie {
                                break;
                            }
                        }
                    }
                    self.clips.insert(clip.clone(), c);
                }
                match out[start..].last_mut() {
                    Some(l) if l.clip == clip => l.loops += 1,
                    _ => out.push(Placement {
                        clip,
                        at: pos(at),
                        loops: 1,
                        ..p.clone()
                    }),
                }
            }
        }
        // 同じ時刻なら上に重ねる方を後に (割った配置が前の配置に続いて並ぶ)
        out.sort_by(|a, b| {
            let key = |p: &Placement| (beat_of(p.at), top(p));
            key(a).partial_cmp(&key(b)).unwrap()
        });
        self.tracks[ti].clips = out;
    }

    /// 配置を追加する。直前の配置の続きで同じ clip・同じ変換なら loop に合流させる
    pub fn place(&mut self, track: &str, p: Placement) {
        let body = self.clips[&p.clip].body_len();
        let section_start = p.at.beat == 1.0 && self.starts.contains(&p.at.bar);
        let t = self
            .tracks
            .iter_mut()
            .find(|t| t.name == track)
            .unwrap_or_else(|| panic!("track {track}"));
        if let Some(last) = t.clips.last_mut()
            && last.clip == p.clip
            && last.transpose == p.transpose
            && last.octave == p.octave
            && last.follow == p.follow
            && last.param == p.param
            && p.param.is_none()
            && !section_start
            && (beat_of(last.at) + last.loops as f64 * body - beat_of(p.at)).abs() < 1e-9
        {
            last.loops += p.loops;
            return;
        }
        t.clips.push(p);
    }

    pub fn finish(mut self, p: &Plan) -> Draft {
        // 使わなかったトラックと clip を除く
        self.tracks.retain(|t| !t.clips.is_empty());
        for t in &mut self.tracks {
            // 登録簿の音源 (fm4 など) にはシンセのフィルタなどが無い。共通の編曲が置いた、その音源に無いプロパティの
            // オートメーション (`filter.cutoff` など) は外す (シンセのトラックは変わらない)
            if let crate::score::Instrument::Plugin(pi) = &t.inst {
                t.clips.retain(|c| {
                    c.param.as_deref().is_none_or(|n| {
                        matches!(n, "volume" | "pan" | "input")
                            || n.starts_with("fx.")
                            || pi.kind.params().iter().any(|d| d.name == n)
                    })
                });
            }
            // オートメーションは時刻順に並べておく (読みやすさのため。レンダラは順不同でも良い)
            t.clips.sort_by(|a, b| {
                (a.param.is_some(), beat_of(a.at))
                    .partial_cmp(&(b.param.is_some(), beat_of(b.at)))
                    .unwrap()
            });
            resolve_rests(&mut self.clips, t);
            extend_holds(&mut self.clips, &mut t.clips);
        }
        extend_holds(&mut self.clips, &mut self.master);
        // 除いたトラックへの経路を外し、入力の無くなったバスを除く
        for b in &mut self.buses {
            let has = |t: &str| self.tracks.iter().any(|x| x.name == t);
            b.from.retain(|t| has(t));
            b.sends.retain(|x| has(&x.track));
        }
        self.buses
            .retain(|b| !b.from.is_empty() || !b.sends.is_empty());
        let used: std::collections::BTreeSet<&str> = self
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter().map(|c| c.clip.as_str()))
            .chain(self.master.iter().map(|c| c.clip.as_str()))
            .chain(
                self.buses
                    .iter()
                    .flat_map(|b| b.clips.iter().map(|c| c.clip.as_str())),
            )
            .collect();
        self.clips.retain(|k, _| used.contains(k.as_str()));

        let mut key = vec![KeyChange {
            at: Pos::START,
            root: root_name(p.root),
            scale: p.scale,
        }];
        for m in &p.mods {
            key.push(KeyChange {
                at: Pos::bar(m.bar),
                root: root_name(p.root + p.key_off(m.bar)),
                scale: p.scale,
            });
        }
        // コード進行は 8 小節ずつ書く
        let mut chords = vec![];
        for s in &p.secs {
            let mut bar = s.at;
            while bar < s.end() {
                let to = (bar + 8).min(s.end());
                let text = ((bar - 1) as usize..(to - 1) as usize)
                    .map(|i| p.chord_text(i))
                    .collect::<Vec<_>>()
                    .join(" | ");
                chords.push(ChordProg {
                    at: bar,
                    prog: ChordBars::parse(&text).unwrap(),
                });
                bar = to;
            }
        }
        // 終わりの小節 (アウトロの次の小節から ending::TAIL 小節。合図の 1 発と余韻) は主和音
        chords.push(ChordProg {
            at: p.bars + 1,
            prog: ChordBars::parse(&vec!["1"; ending::TAIL as usize].join(" | ")).unwrap(),
        });
        Draft {
            title: p.title.clone(),
            genre: p.genre.id,
            seed: p.seed,
            mood: None,
            bars: p.bars + ending::TAIL,
            tempo: vec![TempoChange {
                at: Pos::START,
                bpm: p.bpm,
            }],
            meter: vec![MeterChange {
                at: 1,
                sig: Meter { num: 4, den: 4 },
            }],
            key,
            chords,
            sections: p
                .secs
                .iter()
                .map(|s| Section {
                    kind: s.kind(),
                    name: match p.mod_at(s.at) {
                        // 転調するセクションの名前に、幅・型・手法・予兆を書いておく (譜面で読めるように。harmony::Mod::label)
                        Some(m) => format!("{} ({})", s.name(p.genre), m.label()),
                        // イントロ・アウトロの型も名前に書く
                        _ if s.part == Intro => {
                            format!("{} ({})", s.name(p.genre), p.intro.label())
                        }
                        _ if s.part == Outro => {
                            format!("{} ({})", s.name(p.genre), p.outro.label())
                        }
                        _ => s.name(p.genre),
                    },
                    label: s.tpl.map_or(String::new(), |t| t.name.to_string()),
                    at: s.at,
                    bars: s.bars,
                })
                .collect(),
            clips: self.clips,
            tracks: self.tracks,
            buses: self.buses,
            oscs: self.oscs,
            master: Master {
                volume: p.genre.master_volume,
                ceiling: -1.0,
                // 先読みのリミッタ (標本の間の山を -1 dBTP に収める)。譜面の既定は false (`Master::default`)
                lookahead: true,
                fx: sound::master_fx(),
                clips: self.master,
            },
        }
    }
}

#[cfg(test)]
mod bus_tests {
    use super::Builder;

    /// `bus`・`route`・`send`: 送り先のバスが無ければ作り、同じ組は重ねない (送りは量を置き換える)
    #[test]
    fn builder_buses() {
        let mut b = Builder::new(None, vec![]);
        b.bus("orch", vec![], 0.9);
        b.route("hit1", "orch");
        b.route("hit2", "orch");
        b.route("hit1", "orch");
        b.send("pad", "verb", 0.3);
        b.send("pad", "verb", 0.2);
        b.send("lead", "verb", 0.1);
        let names: Vec<_> = b
            .buses
            .iter()
            .map(|x| (x.name.as_str(), x.volume))
            .collect();
        assert_eq!(names, [("orch", 0.9), ("verb", 1.0)]);
        assert_eq!(b.buses[0].from, ["hit1", "hit2"]);
        let sends: Vec<_> = b.buses[1]
            .sends
            .iter()
            .map(|x| (x.track.as_str(), x.amount))
            .collect();
        assert_eq!(sends, [("pad", 0.2), ("lead", 0.1)]);
    }
}
