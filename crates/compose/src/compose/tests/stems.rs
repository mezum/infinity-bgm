//! トラックごとの解析と主役 / 伴奏のバランス ([`balance`])、その持ち越し ([`balance_until`]。docs/compose_parallel.md 5 章)。
//! 持ち越しの鍵にはこのファイルと `song.rs` の中身が入るので、ほかの検査の補助を呼ばないこと (呼ぶなら `song::MATERIALS` に
//! そのファイルを足す)。共通の処理 (compose-std) は鍵に中身が入らないので、使うのは定数だけにして、値を [`balance_until`] の
//! 鍵に入れる (そのため `use` は 1 つずつ書く)

use super::song::{Bq, carried, k_weight, sec_label};
use crate::compose::internals::sound::space::{BLOOM, BLOOM_RET, ECHO, HALL, ROOM, SHIMMER};
use crate::score::{Pos, Score};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// 主役の候補 (この順に、セクションの半分以上の小節でノートがあるトラックを主役とみなす)。曲の指紋 (`fingerprint`) と同じ並び
pub(super) use crate::compose::internals::fingerprint::MAIN_ORDER;

/// 計測のフレーム (10 ms)
pub(super) const BAL_FRAME: usize = 480;

/// 帯域の境目 (Hz): <200 / 200–500 / 500–1k / 1k–5k / >5k
pub(super) const BAL_EDGES: [f64; 4] = [200.0, 500.0, 1000.0, 5000.0];

/// 伴奏 (ドラム・ベース・変わり目の FX を除く上物。主役になったトラックは除いて数える)
pub(super) const ACCOMP: &[&str] = &[
    "lead", "keys", "keys_pno", "vox", "arp", "pizz", "chords", "ep", "ep_pno", "str", "pno",
    "gtr", "gtr2", "pad", "pad2", "pulse2",
    // melodic-dubstep のドロップのスーパーソーの壁 (docs/genres/melodic-dubstep.md 2.2)
    "wall",
];

pub(super) const BASSES: &[&str] = &["bass", "sub", "tri"];

/// 打楽器。変わり目の FX (ライザー・インパクトなど) は伴奏にもドラムにも数えない
pub(super) const DRUMS: &[&str] = &[
    "kick", "clap", "snare", "hat", "ohat", "perc", "shaker", "crash", "ride",
];

/// 1 系統の解析: 10 ms ごとに [<200, <500, <1k, <5k を通したエネルギー, 全体, K 特性, Side] (Mid = (L+R)/2)
#[derive(Clone)]
struct Chan {
    lp: [[Bq; 2]; 4],
    k: [Bq; 2],
    acc: [f64; 7],
}

impl Chan {
    fn new() -> Chan {
        Chan {
            lp: BAL_EDGES.map(|f| [Bq::lp(f); 2]),
            k: k_weight(),
            acc: [0.0; 7],
        }
    }
    fn push(&mut self, l: f32, r: f32) {
        let (m, s) = (0.5 * (l + r) as f64, 0.5 * (l - r) as f64);
        for (i, f) in self.lp.iter_mut().enumerate() {
            let y = f[0].run(m);
            let y = f[1].run(y);
            self.acc[i] += y * y;
        }
        self.acc[4] += m * m;
        let k = self.k[0].run(m);
        let k = self.k[1].run(k);
        self.acc[5] += k * k;
        self.acc[6] += s * s;
    }
    fn take(&mut self) -> [f32; 7] {
        let v = self.acc.map(|x| x as f32);
        self.acc = [0.0; 7];
        v
    }
}

/// 帯域 (0: <200, 1: 200–500, 2: 500–1k, 3: 1k–5k, 4: >5k) のエネルギー。5: K 特性、6: Side
pub(super) fn bal_band(v: &[f32; 7], i: usize) -> f64 {
    match i {
        1..=4 => (v[i] as f64 - v[i - 1] as f64).max(0.0),
        _ => v[i] as f64,
    }
}

/// トラックごとのまとまり (`group[トラック]`) を、`render_stems` が受けるマスターの入力ごとに並べ替える。マスターの入力は
/// バスへ送らないトラック → バスの順。バスの出力は最初に受けるトラック (from、無ければ送りの最初) のまとまりに足す
/// (オケヒのバスなら芯の `orch` に、層と残響をまとめて数える)
pub(super) fn by_input(s: &Score, group: &[usize]) -> Vec<usize> {
    let of = |name: &str| {
        s.tracks
            .iter()
            .position(|t| t.name == name)
            .map_or(usize::MAX, |i| group[i])
    };
    s.tracks
        .iter()
        .filter(|t| !s.buses.iter().any(|b| b.from.contains(&t.name)))
        .map(|t| of(&t.name))
        .chain(s.buses.iter().map(|b| {
            b.from
                .first()
                .or(b.sends.first().map(|x| &x.track))
                .map_or(usize::MAX, |t| of(t))
        }))
        .collect()
}

/// 1 曲をトラックごとに解析した結果 (10 ms ごと)
pub(super) struct Stems {
    pub(super) names: Vec<String>,
    /// [トラック][フレーム] (`Chan` の 7 値)
    pub(super) e: Vec<Vec<[f32; 7]>>,
    /// マスター前の合計とマスター後の出力
    pub(super) pre: Vec<[f32; 7]>,
    pub(super) out: Vec<[f32; 7]>,
    pub(super) meta: crate::render::RenderMeta,
    pub(super) peak: f32,
    /// 描画した区間の RMS (dBFS)
    pub(super) rms_db: f64,
}

/// 返りのダッキング (`ShareDef::pump`) のあるホールを、送るトラックごとの同じバスに分ける。返りの沈みはインサートでは表せず、外して
/// 測ると、沈む分だけ多く送っているパッドの残響を実際より大きく数えるため。送り手が 1 つなので [`by_input`] がそのトラックに数え、
/// リバーブもダッキングも線形なので、足すと元のバスの出力と同じ
fn split_pumped(s: &Score) -> Score {
    let mut x = s.clone();
    for b in std::mem::take(&mut x.buses) {
        if b.name == HALL && b.fx.iter().any(|f| f.name() == "duck") {
            for snd in &b.sends {
                let name = format!("{}_{}", b.name, snd.track);
                let (from, to) = (format!("send.{}", b.name), format!("send.{name}"));
                for t in x.tracks.iter_mut().filter(|t| t.name == snd.track) {
                    for c in &mut t.clips {
                        if c.param.as_ref() == Some(&from) {
                            c.param = Some(to.clone());
                        }
                    }
                }
                let sends = vec![snd.clone()];
                x.buses.push(crate::score::Bus {
                    name,
                    sends,
                    ..b.clone()
                });
            }
        } else {
            x.buses.push(b);
        }
    }
    x
}

/// 曲を `until` フレームまで描画し、トラックごとの寄与 (volume / pan 後・マスター前) を 10 ms ごとに解析する。
/// 共有の空間のバスは [`inline_space`] でインサートに戻して描く (ギャップの尾のバスのオートメーションは外れる)。返りのダッキングの
/// あるバスは [`split_pumped`] で送り手ごとに分ける
pub(super) fn stems(s: &Score, until: Option<u64>) -> Stems {
    // 共有の空間 (段 7) はトラックのインサートに戻して、残響をそれぞれのトラックの寄与に数える
    let s = &inline_space(&split_pumped(s));

    let mut r = crate::render::Renderer::new(s).unwrap();
    let meta = r.meta().clone();
    let total = until.unwrap_or(meta.total_frames).min(meta.total_frames) as usize;
    let n = s.tracks.len();
    let group = by_input(s, &(0..n).collect::<Vec<_>>());
    let block = BAL_FRAME * 20;
    let mut out = vec![0.0; block * 2];
    let mut st = vec![vec![0.0; block * 2]; n];
    // トラックごとの解析は重いので、トラックごとのスレッドで描画と並べて回す (`track_hf` と同じ。サンプルの順に足し、10 ms の
    // 区切りも同じなので値は 1 本で回すのと同じ)。呼ぶ側が test_jobs の枠を持っていることがあるので、枠は取らない
    let (e, [pre, out_e], peak, sq, done) = std::thread::scope(|sc| {
        let (txs, hs): (Vec<_>, Vec<_>) = (0..n)
            .map(|_| {
                let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(8);
                let h = sc.spawn(move || {
                    let (mut c, mut v, mut f) = (Chan::new(), vec![], 0usize);
                    for x in rx {
                        for p in x.chunks(2) {
                            c.push(p[0], p[1]);
                            f += 1;
                            if f % BAL_FRAME == 0 {
                                v.push(c.take());
                            }
                        }
                    }
                    v
                });
                (tx, h)
            })
            .unzip();
        let mut ch = [Chan::new(), Chan::new()];
        let mut res = [vec![], vec![]];
        let (mut peak, mut sq, mut done) = (0f32, 0f64, 0usize);
        while done < total {
            let want = block.min(total - done);
            let k = r.render_stems(&mut out[..want * 2], &group, &mut st);
            if k == 0 {
                break;
            }
            for (tx, x) in txs.iter().zip(&st) {
                tx.send(x[..k * 2].to_vec()).unwrap();
            }
            for i in 0..k {
                let (mut pl, mut pr) = (0f32, 0f32);
                for x in &st {
                    pl += x[i * 2];
                    pr += x[i * 2 + 1];
                }
                let (l, rr) = (out[i * 2], out[i * 2 + 1]);
                ch[0].push(pl, pr);
                ch[1].push(l, rr);
                peak = peak.max(l.abs()).max(rr.abs());
                sq += (l as f64).powi(2) + (rr as f64).powi(2);
                if (done + i + 1) % BAL_FRAME == 0 {
                    for (c, v) in ch.iter_mut().zip(res.iter_mut()) {
                        v.push(c.take());
                    }
                }
            }
            done += k;
        }
        drop(txs);
        let e: Vec<Vec<[f32; 7]>> = hs.into_iter().map(|h| h.join().unwrap()).collect();
        (e, res, peak, sq, done)
    });
    Stems {
        names: s.tracks.iter().map(|t| t.name.clone()).collect(),
        e,
        pre,
        out: out_e,
        meta,
        peak,
        rms_db: 10.0 * (sq / (2 * done.max(1)) as f64).max(1e-20).log10(),
    }
}

/// トラックのノートがある小節 (1 始まり。小節頭に向けたアウフタクトは前の小節から)
pub(super) fn note_bars(s: &Score, track: &str) -> BTreeSet<u32> {
    let mut bars = BTreeSet::new();
    let Some(t) = s.tracks.iter().find(|t| t.name == track) else {
        return bars;
    };
    for pl in t.clips.iter().filter(|p| p.param.is_none()) {
        let c = &s.clips[&pl.clip];
        let pk = (c.pickup / 4.0).ceil() as u32;
        let n = ((pl.loops as f64 * c.body_len() + c.pickup) / 4.0).ceil() as u32;
        let a = pl.at.bar.saturating_sub(pk).max(1);
        bars.extend(a..a + n.max(1));
    }
    bars
}

/// 1 セクションの主役と伴奏のバランス
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct SecBal {
    pub(super) label: String,
    pub(super) bar: u32,
    pub(super) main: String,
    /// 主役 − 伴奏 (ドラム・ベース・レイヤー・FX を除く上物の合計) の K 特性のエネルギー (dB、主役が鳴っている 10 ms)
    pub(super) d_acc: f64,
    /// 主役 − ドラムとベースの合計 (dB、K 特性)
    pub(super) d_db: f64,
    /// 帯域ごとの主役 − それ以外 (伴奏 + ドラム + ベース) (dB)。3 が 1k–5k (明瞭度の帯域)
    pub(super) bands: [f64; 5],
    /// 1k–5k で主役がそれ以外より小さい 50 ms の割合
    pub(super) masked: f64,
    /// 主役の Side / Mid (dB)
    pub(super) side: f64,
    /// トラックごとの主役との差 (dB、K 特性。ドラム・FX を含む全トラック)
    pub(super) rel: Vec<(String, f64)>,
    /// キックの鳴っている 10 ms のマスターのゲインの落ち (dB、キックの無い 10 ms との差)
    pub(super) master_gr: f64,
}

pub(super) fn db_ratio(a: f64, b: f64) -> f64 {
    (10.0 * (a.max(1e-20) / b.max(1e-20)).log10()).clamp(-60.0, 60.0)
}

/// 曲のセクションごとに主役を決めてバランスを測る (主役のいないセクション・描画していないセクションは飛ばす)
pub(super) fn balance(s: &Score, st: &Stems) -> Vec<SecBal> {
    let idx = |n: &str| st.names.iter().position(|x| x == n);
    let frames = st.pre.len();
    let fr_of = |f: u64| (f as usize / BAL_FRAME).min(frames);
    let mut out = vec![];
    for sec in &st.meta.sections {
        // 次のセクションの弱起 (主旋律のパートがセクションの終わりから先に入る拍) は次のセクションの主役なので、
        // このセクションの伴奏に数えない (歌もの型の B メロの vox の終わりに入るドロップの主題の弱起など)
        let next = Pos::bar(sec.bar + sec.bars);
        let pk = s
            .tracks
            .iter()
            .filter(|t| MAIN_ORDER.contains(&t.name.as_str()))
            .flat_map(|t| &t.clips)
            .filter(|c| c.param.is_none() && c.at == next)
            .map(|c| s.clips[&c.clip].pickup)
            .fold(0.0, f64::max);
        let beat = st.meta.bars.get(sec.bar as usize).map_or(0.0, |&x| {
            (x - st.meta.bars[sec.bar as usize - 1]) as f64 / 4.0
        });
        let end = sec.end.saturating_sub((pk * beat) as u64);
        let (a, e) = (fr_of(sec.start), fr_of(end));
        if e < a + 100 || (sec.end as usize) > frames * BAL_FRAME + BAL_FRAME {
            continue;
        }
        let in_sec = |bars: &BTreeSet<u32>| bars.range(sec.bar..sec.bar + sec.bars).count();
        let Some(main) = MAIN_ORDER
            .iter()
            .filter(|n| idx(n).is_some())
            .find(|n| in_sec(&note_bars(s, n)) * 2 >= sec.bars as usize)
        else {
            continue;
        };
        let mi = idx(main).unwrap();
        let mb = note_bars(s, main);
        // 主役のノートがある小節の 10 ms のうち、主役が最大の -30 dB 以上で鳴っているもの
        let bar_of = |f: usize| st.meta.bar_at((f * BAL_FRAME) as u64);
        let cand: Vec<usize> = (a..e).filter(|&f| mb.contains(&bar_of(f))).collect();
        let mx = cand.iter().map(|&f| st.e[mi][f][5]).fold(0f32, f32::max);
        let act: Vec<usize> = cand
            .into_iter()
            .filter(|&f| st.e[mi][f][5] > mx * 1e-3)
            .collect();
        if act.len() < 50 {
            continue;
        }
        let of = |names: &[&str], k: usize, f: usize| -> f64 {
            st.names
                .iter()
                .enumerate()
                .filter(|(t, n)| *t != mi && names.contains(&n.as_str()))
                .map(|(t, _)| bal_band(&st.e[t][f], k))
                .sum()
        };
        let others = |k: usize, f: usize| of(ACCOMP, k, f) + of(DRUMS, k, f) + of(BASSES, k, f);
        let sum = |g: &dyn Fn(usize) -> f64| act.iter().map(|&f| g(f)).sum::<f64>();
        let me = |k: usize| sum(&|f| bal_band(&st.e[mi][f], k));
        let mut b = SecBal {
            label: sec_label(&sec.name),
            bar: sec.bar,
            main: main.to_string(),
            d_acc: db_ratio(me(5), sum(&|f| of(ACCOMP, 5, f))),
            d_db: db_ratio(me(5), sum(&|f| of(DRUMS, 5, f) + of(BASSES, 5, f))),
            side: db_ratio(me(6), sum(&|f| st.e[mi][f][4] as f64)),
            ..Default::default()
        };
        for (k, band) in b.bands.iter_mut().enumerate() {
            *band = db_ratio(me(k), sum(&|f| others(k, f)));
        }
        let (mut win, mut masked) = (0usize, 0usize);
        for w in act.chunks(5) {
            let m: f64 = w.iter().map(|&f| bal_band(&st.e[mi][f], 3)).sum();
            let o: f64 = w.iter().map(|&f| others(3, f)).sum();
            win += 1;
            masked += (m < o) as usize;
        }
        b.masked = masked as f64 / win.max(1) as f64;
        for (t, n) in st.names.iter().enumerate() {
            let x = sum(&|f| st.e[t][f][5] as f64);
            if t != mi && x > 0.0 {
                b.rel.push((n.clone(), db_ratio(x, me(5))));
            }
        }
        // マスターのコンプ / リミッタのゲイン (出力 / マスター前) の、キックが鳴っている 10 ms とそれ以外の差
        if let Some(k) = idx("kick") {
            let kmax = (a..e).map(|f| st.e[k][f][4]).fold(0f32, f32::max);
            let g = |f: usize| db_ratio(st.out[f][4] as f64, st.pre[f][4] as f64);
            let (mut on, mut off) = ((0.0, 0), (0.0, 0));
            for f in (a..e).filter(|&f| st.pre[f][4] > 0.0) {
                if st.e[k][f][4] > kmax * 0.1 {
                    on = (on.0 + g(f), on.1 + 1);
                } else if st.e[k][f][4] < kmax * 1e-3 {
                    off = (off.0 + g(f), off.1 + 1);
                }
            }
            if on.1 > 0 && off.1 > 0 {
                b.master_gr = on.0 / on.1 as f64 - off.0 / off.1 as f64;
            }
        }
        out.push(b);
    }
    out
}

/// 共有の空間 (docs/node_graph.md 段 7) のバス (部屋・ホール・ディレイ) を、送っていたトラックのインサート (送る量 × 返りの音量 = mix、
/// 元の音は残す) に戻した譜面。リバーブ・ディレイは入力に対して線形なので、トラックごとの残響を足すとバスの出力と同じ
/// (バスのオートメーション (ギャップの尾) と返りのダッキング (`ShareDef::pump`・`bloom`) は外れる)。トラックの寄与・単体の音を残響込みで今までと同じ形で測るとき
pub(super) fn inline_space(s: &crate::score::Score) -> crate::score::Score {
    use crate::fx::FxSpec;
    let mut x = s.clone();
    let (shared, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut x.buses)
        .into_iter()
        .partition(|b| [ROOM, HALL, BLOOM, ECHO, SHIMMER].contains(&b.name.as_str()));
    x.buses = rest;
    for mut b in shared {
        // 返りのコンプはインサートで表せず外すので、隙間のための上乗せも外す (鳴っている間の実際の返りはこれより 0.5〜5 dB 小さい)
        if b.name == BLOOM {
            b.volume /= BLOOM_RET;
        }
        for snd in &b.sends {
            let Some(t) = x.tracks.iter_mut().find(|t| t.name == snd.track) else {
                continue;
            };
            for f in &b.fx {
                let mut f = f.clone();
                match &mut f {
                    FxSpec::Reverb(r) => (r.mix, r.dry) = (snd.amount * b.volume, 1.0),
                    FxSpec::Delay(d) => (d.mix, d.dry) = (snd.amount * b.volume, 1.0),
                    _ => continue,
                }
                let at = t.fx.len();
                t.fx.push(f);
                let send = format!("send.{}", b.name);
                for c in &mut t.clips {
                    if c.param.as_deref() == Some(send.as_str()) {
                        c.param = Some(format!("fx.{at}.mix"));
                        // 返りの音量を掛けた clip に
                        let name = format!("{}*{}", c.clip, b.volume);
                        let mut clip = x.clips[&c.clip].clone();
                        if let Some(e) = &mut clip.env {
                            for p in &mut e.0 {
                                p.1 *= b.volume;
                            }
                        }
                        x.clips.insert(name.clone(), clip);
                        c.clip = name;
                    }
                }
            }
        }
    }
    x
}

/// 小節 `bar` の頭まで描画した [`balance`]。[`carried`] で持ち越す
pub(super) fn balance_until(s: &Score, bar: u32) -> Vec<SecBal> {
    let space = (BLOOM, BLOOM_RET, ECHO, HALL, ROOM, SHIMMER);
    carried(
        &format!("balance {bar} {MAIN_ORDER:?} {space:?}"),
        s,
        || {
            let meta = crate::render::Renderer::new(s).unwrap().meta().clone();
            balance(s, &stems(s, Some(meta.bars[bar as usize - 1])))
        },
    )
}
