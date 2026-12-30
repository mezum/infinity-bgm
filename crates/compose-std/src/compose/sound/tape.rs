//! テープストップ (docs/sound_design.md「テープストップ」): ドロップの直前で 1 つのパートだけ、回転が落ちて止まるように音程と音量を
//! 落とす。ドラムとほかのパートは続ける。使う曲・場所・長さ・パートは専用の乱数で決め、使わない曲は何も変えない

use crate::compose::builder::{beat_of, pos};
use crate::compose::form::{ONE, Var};
use crate::compose::transition::{lane, lane_at};
use crate::compose::{Builder, Part, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::{Clip, Curve, Draft, Envelope, Follow, Instrument, Placement, Token};
use crate::synth::{ModDst, ModRoute, ModSrc};

/// 掛けるパートの候補 (先のものほど、音程の落ちるのが聞き取りやすいので優先する。低いベースは最後)。
/// 同じクリップを鳴らす層 (`lead2` など) は一緒に止める
const PARTS: [&str; 6] = ["lead", "keys", "chords", "arp", "pad", "bass"];
/// 1 曲に掛ける回数の上限
const MAX: usize = 2;
/// 止め始める何拍前から残響・ディレイへ送る量を絞るか (元の高さの響きを先に減らしておく)
const DRY: f64 = 2.0;
/// 止まるまでの進み具合 (0〜1) と (音程 (半音), 音量)。回転が一定の割合で落ちるときの音程 12·log2(1 − x)
const STOP: [(f64, f32, f32); 7] = [
    (0.0, 0.0, 1.0),
    (0.25, -5.0, 1.0),
    (0.5, -12.0, 0.9),
    (0.7, -20.8, 0.7),
    (0.85, -32.8, 0.4),
    (0.95, -51.9, 0.15),
    (1.0, -60.0, 0.0),
];

/// 鳴る音 1 つ (頭・終わり (拍)、ベロシティ、クリップ名)
type Sound = (f64, f64, u8, String);

/// この曲で使うか (`SoundDef::tape` の割合)
pub fn chosen(p: &Plan) -> bool {
    let share = p.genre.sound.tape;
    share > 0.0 && Rng::new(p.seed, &format!("tape-stop:{}", p.genre.rng_name())).chance(share)
}

/// ドロップの直前から場所を選んで掛ける (強弱の後。ベロシティで割って深さを決めるため)
pub fn apply(b: &mut Builder, p: &Plan) {
    if !chosen(p) {
        return;
    }
    let parts: &[&str] = match p.genre.sound.tape_on {
        Some((t, _)) if !b.has(t) => return,
        Some((_, parts)) => parts,
        None => &PARTS,
    };
    let mut rng = Rng::new(p.seed, "tape-stop-place");
    let parts: Vec<(&str, Vec<Sound>)> = parts.iter().map(|&t| (t, sounds(b, t))).collect();
    // (ドロップの前の小節, 止まりきる拍, (パート, 長さ) の候補)
    let mut spots = vec![];
    for w in p.secs.windows(2) {
        let (s, bar) = (&w[0], w[0].end() - 1);
        if w[1].part != Part::Drop || p.kime == Some(bar) {
            continue;
        }
        // ギャップがあれば、止まったところで全体が黙る
        let end = bar as f64 * 4.0
            - match s.var {
                Var::Gap(n) => n as f64,
                _ => 0.0,
            };
        let len = *rng.pick(&[2.0, 4.0]);
        // パッドは響きが長く、半小節では音程の落ちるのが聞こえない
        let on: Vec<(&str, f64)> = parts
            .iter()
            .map(|x| (x, if x.0 == "pad" { 4.0 } else { len }))
            .filter(|((_, v), len)| fills(v, end - len, end))
            .map(|(x, len)| (x.0, len))
            .collect();
        if !on.is_empty() {
            spots.push((bar, end, on));
        }
    }
    while spots.len() > MAX {
        spots.remove(rng.below(spots.len()));
    }
    let mut last = "";
    for (bar, end, on) in spots {
        // 2 回目は、できれば別のパート
        let (part, len) = *on.iter().find(|t| t.0 != last).unwrap_or(&on[0]);
        last = part;
        // 1 音残し (`form::last_note`) と重なった所は取り消す (抽選の後なので、ほかの場所は動かない)
        let one = |c: &Placement| c.at.bar == bar && c.clip.starts_with(ONE);
        if !b.tracks.iter().flat_map(|t| &t.clips).any(one) {
            stop(b, part, end, len);
        }
    }
}

/// `from`〜`to` でずっと鳴っているか (16 分までの隙間は続いているとみなす)
fn fills(v: &[Sound], from: f64, to: f64) -> bool {
    let mut at = from;
    for s in v.iter().filter(|s| s.1 > from && s.0 < to) {
        if s.0 > at + 0.25 {
            return false;
        }
        at = at.max(s.1);
    }
    at >= to - 0.25
}

/// `part` と、同じクリップを鳴らす層を `end` (拍) で止める。次の音の頭で元に戻す
fn stop(b: &mut Builder, part: &str, end: f64, len: f64) {
    let from = end - len;
    let within = |v: Vec<Sound>| -> Vec<Sound> {
        v.into_iter().filter(|s| s.1 > from && s.0 < end).collect()
    };
    let main = within(sounds(b, part));
    for i in 0..b.tracks.len() {
        let name = b.tracks[i].name.clone();
        let all = sounds(b, &name);
        let next = all.iter().map(|s| s.0).filter(|x| *x > end - 1e-6);
        let next = next.fold(f64::INFINITY, f64::min) - from;
        let hit = within(all);
        if name != part && !hit.iter().any(|s| main.iter().any(|m| m.3 == s.3)) {
            continue;
        }
        let Instrument::Synth(s) = &mut b.tracks[i].inst else {
            continue;
        };
        // 常に 1 の変調元は無いのでベロシティを使い、一番弱い音も止まる深さにする
        let vel = hit.iter().map(|s| s.2).min().unwrap_or(127) as f32 / 127.0;
        let mut autos = vec![];
        for (dst, label) in [(ModDst::Pitch, "pitch"), (ModDst::Amp, "amp")] {
            // 深さ 0 の割り当ては前の回に足したもの
            let route = |m: &ModRoute| m.src == ModSrc::Velocity && m.dst == dst && m.depth == 0.0;
            let m = s.mods.iter().position(route).unwrap_or_else(|| {
                s.mods.push(ModRoute {
                    src: ModSrc::Velocity,
                    dst,
                    depth: 0.0,
                });
                s.mods.len() - 1
            });
            let depth = |x: (f64, f32, f32)| match dst {
                ModDst::Pitch => x.1 / vel,
                _ => (x.2 - 1.0) / vel,
            };
            let mut pts: Vec<String> = STOP
                .iter()
                .map(|&x| format!("{}={:.3}", x.0 * len, depth(x)))
                .collect();
            if next.is_finite() {
                pts.push(format!(
                    "{next}={:.3} {next}=0",
                    depth(STOP[STOP.len() - 1])
                ));
            }
            autos.push((
                format!("tape_{label}_{name}_{from}"),
                pts.join(" "),
                format!("mods.{m}.depth"),
            ));
        }
        for (clip, text, param) in autos {
            let clip = b.env(&clip, &text, false);
            b.place(&name, auto(clip, from, &param));
        }
    }
}

/// 止める間は残響・ディレイへ送らない (`fx.*.mix` を 0 に)。送ったままだと、元の高さの響きに隠れて音程の落ちるのが聞こえない。
/// 値の印 (`REST`) が値に直った後、残響の共有の前に呼ぶ
pub fn dry(s: &mut Draft) {
    for ti in 0..s.tracks.len() {
        let t = &s.tracks[ti];
        // (閉じる拍, 元に戻す拍)
        let spans: Vec<(f64, f64)> = t
            .clips
            .iter()
            .filter(|c| c.clip.starts_with("tape_pitch_"))
            .map(|c| (beat_of(c.at), beat_of(c.at) + s.clips[&c.clip].body_len()))
            .collect();
        let mix = |f: &FxSpec| match f {
            FxSpec::Reverb(x) => Some(("fx.reverb.mix", x.mix)),
            FxSpec::Delay(x) => Some(("fx.delay.mix", x.mix)),
            _ => None,
        };
        let wets: Vec<_> = t.fx.iter().filter_map(mix).collect();
        if spans.is_empty() {
            continue;
        }
        // ギャップの間に返りを半分にする配置は、残響の共有でバスへ移る (ほかのパートの響きにも効く) ので、よけておく
        let (gap, rest): (Vec<Placement>, _) = std::mem::take(&mut s.tracks[ti].clips)
            .into_iter()
            .partition(|c| c.clip.starts_with("gap_wet_"));
        s.tracks[ti].clips = rest;
        for (param, base) in wets {
            for (i, &(from, to)) in spans.iter().enumerate() {
                // ponytail: 指数の動きも直線にする (mix を指数で動かす所は無い)
                let pts = lane(s, ti, param);
                let at = |x| lane_at(&pts, x).unwrap_or(base);
                let pre = from - DRY;
                let mut env: Vec<(f64, f32)> = vec![];
                env.extend(pts.iter().filter(|p| p.0 < pre).map(|p| (p.0, p.1)));
                env.extend([(pre, at(pre)), (from, 0.0), (to, 0.0), (to, at(to))]);
                env.extend(pts.iter().filter(|p| p.0 > to).map(|p| (p.0, p.1)));
                let clip = format!("tape_dry{i}_{}_{param}", s.tracks[ti].name);
                s.clips.insert(
                    clip.clone(),
                    Clip {
                        pickup: 0.0,
                        notes: None,
                        env: Some(Envelope(env)),
                        curve: Curve::Lin,
                    },
                );
                let clips = &mut s.tracks[ti].clips;
                clips.retain(|c| c.param.as_deref() != Some(param));
                clips.push(auto(clip, 0.0, param));
            }
        }
        s.tracks[ti].clips.extend(gap);
    }
}

/// `at` (拍) から始まる `param` のオートメーション
fn auto(clip: String, at: f64, param: &str) -> Placement {
    Placement {
        clip,
        at: pos(at),
        loops: 1,
        transpose: 0,
        octave: 0,
        follow: Follow::None,
        param: Some(param.into()),
        ahead: 0.0,
    }
}

/// シンセと物理モデルのピアノのトラックの音 (タイはまとめる。ほかの音源は空)。ピアノは音程を動かせないので止まらないが、選ぶ場所と
/// ほかのパートを、鍵盤がシンセの曲と同じにするため数える
fn sounds(b: &Builder, track: &str) -> Vec<Sound> {
    let mut out: Vec<Sound> = vec![];
    let t = b.tracks.iter().find(|t| t.name == track);
    let pitched = |t: &&crate::score::Track| match &t.inst {
        Instrument::Synth(_) => true,
        Instrument::Plugin(x) => x.kind.name() == "piano",
        Instrument::Drum(_) => false,
    };
    let Some(t) = t.filter(pitched) else {
        return out;
    };
    for pl in t.clips.iter().filter(|c| c.param.is_none()) {
        let c = &b.clips[&pl.clip];
        for k in 0..pl.loops {
            let mut at = beat_of(pl.at) + k as f64 * c.body_len() - c.pickup;
            let mut tied = false;
            for tok in c.notes.iter().flat_map(|n| &n.0) {
                match tok {
                    Token::Note { dur, tie, vel, .. } => {
                        if tied {
                            out.last_mut().unwrap().1 += dur;
                        } else {
                            let vel = vel.unwrap_or(crate::score::DEFAULT_VEL);
                            out.push((at, at + dur, vel, pl.clip.clone()));
                        }
                        tied = *tie;
                        at += dur;
                    }
                    Token::Rest { dur } => {
                        tied = false;
                        at += dur;
                    }
                    Token::Bar => {}
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}
