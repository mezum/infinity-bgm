//! 物理モデルのピアノ (音源プラグイン `piano`。docs/physical_piano.md) の音色と、曲ごとの差し替え。
//! 使うジャンル: 静かなブレイクの鍵盤に euphoric・rawstyle・gabber・big-room・j-core・uplifting・happy-hardcore・breakbeat-hardcore、
//! ブレイクのアルペジオに melodic-dubstep、鍵盤の全部とドロップの和音の重ねに future-bass、
//! ミニ・ブレイクの主旋律と和音、ヴァースの和音に piano-house、エレピなどの曲のブレイクだけに uk-hardcore・prog-house・uplifting・
//! melodic-dubstep・synthwave・nu-disco・french-house・deep-house ([`move_part`]) (割合と音量の倍率は各ジャンルのファイル)

use crate::compose::sound::timbre;
use crate::compose::{Builder, Draft, Part, Plan, Rng, stats};
use crate::fx::FxSpec;
use crate::score::{Clip, Curve, Envelope, Follow, Instrument, Placement, Pos, SectionKind, Track};

/// 物理モデルのグランドピアノ (煌びやかに。ペダルは [`pedal`] が踏む)
pub fn physical_piano() -> Instrument {
    let num = ibgm_sdk::Value::Num;
    Instrument::plugin("piano", &[("bright", num(BRIGHT))])
}

/// 普通に伸びるピアノの `bright`。リリースカットの所は 0 (前の音のまま)
pub const BRIGHT: f32 = 1.0;

/// 踏み直しでペダルを上げている秒。既定のダンパーで前の和音が約 −30 dB まで減る長さ
const LIFT: f64 = 0.12;

/// 普通に伸びるピアノのトラックか (リリースカットの音色は除く)
pub fn rings(t: &Track) -> bool {
    matches!(&t.inst, Instrument::Plugin(p) if p.kind.name() == "piano"
        && p.params.num("damper").is_ok_and(|d| d <= RING))
}

/// 打つ間隔の中央値が 16 分以下か (昇順の拍)。細かく刻むアルペジオはペダルで音が溜まり、大きく濁って聞こえる
pub fn fine(beats: impl Iterator<Item = f64>) -> bool {
    let v: Vec<f64> = beats.collect();
    let mut d: Vec<f64> = v.windows(2).map(|w| w[1] - w[0]).collect();
    d.retain(|d| *d > 0.01);
    d.sort_by(f64::total_cmp);
    d.get(d.len() / 2).is_some_and(|d| *d < 0.3)
}

/// 普通に伸びるピアノのペダルを踏む (docs/physical_piano.md 5.4): 和音の変わり目で弾いた音の頭でペダルを上げ、[`LIFT`] 秒後に踏み直す
/// (奏者の踏み方。前の和音だけが止まり、押さえている音は続く)。変わり目をまたぐ先取りの音なら、その頭で踏み直す。
/// 音の無い和音の間は上げておく。16 分のアルペジオ ([`fine`])・ビルド・ドロップは踏まず、その手前では [`LIFT`] 秒前に離す
pub fn pedal(s: &mut Draft) {
    let names: Vec<String> = s
        .tracks
        .iter()
        .filter(|t| rings(t))
        .map(|t| t.name.clone())
        .collect();
    if names.is_empty() {
        return;
    }
    // 踏んでよい区間を、続いているものはつないで (拍)
    let mut spans: Vec<(f64, f64)> = vec![];
    for x in &s.sections {
        if matches!(x.kind, SectionKind::Build | SectionKind::Drop) {
            continue;
        }
        let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
        match spans.last_mut() {
            Some(l) if l.1 == a => l.1 = e,
            _ => spans.push((a, e)),
        }
    }
    let changes = stats::chord_changes(s);
    for name in names {
        let notes = stats::sounding(s, &name);
        let inside = |b: f64| spans.iter().any(|x| (x.0..x.1).contains(&b));
        if fine(notes.iter().map(|n| n.0).filter(|b| inside(*b))) {
            continue;
        }
        for &(a, end) in &spans {
            let bar = (a / 4.0) as u32 + 1;
            let tempo = s.tempo.iter().rfind(|t| t.at.bar <= bar);
            let lift = LIFT * tempo.map_or(120.0, |t| t.bpm) / 60.0;
            let last = end >= s.bars as f64 * 4.0;
            let end = if last { end } else { end - lift };
            // 踏み直す拍: 変わり目をまたいで鳴る先取りの音の頭か、変わり目
            let mut at: Vec<f64> = std::iter::once(a)
                .chain(
                    changes
                        .iter()
                        .copied()
                        .filter(|c| (a + 0.01..end).contains(c)),
                )
                .map(|c| {
                    let ahead = notes
                        .iter()
                        .filter(|n| n.0 >= a && n.0 > c - 0.76 && n.0 + n.1 > c + 0.01);
                    ahead.map(|n| n.0).fold(c, f64::min)
                })
                .collect();
            at.dedup();
            at.push(end);
            let mut env = vec![(0.0, 0.0)];
            for w in at.windows(2) {
                let first = notes.iter().find(|n| (w[0] - 0.01..w[1]).contains(&n.0));
                let Some(down) = first.map(|n| n.0 + lift).filter(|d| *d < w[1]) else {
                    continue;
                };
                env.extend([(down, 0.0), (down, 1.0), (w[1], 1.0), (w[1], 0.0)]);
            }
            if env.len() == 1 {
                continue;
            }
            for x in env.iter_mut().skip(1) {
                x.0 = ((x.0 - a) * 1000.0).round() / 1000.0;
            }
            let clip = format!("pedal_{name}_{bar}");
            s.clips.insert(
                clip.clone(),
                Clip {
                    pickup: 0.0,
                    notes: None,
                    env: Some(Envelope(env)),
                    curve: Curve::default(),
                },
            );
            let t = s.tracks.iter_mut().find(|t| t.name == name).unwrap();
            t.clips.push(Placement {
                clip,
                at: Pos::bar(bar),
                loops: 1,
                transpose: 0,
                octave: 0,
                follow: Follow::None,
                param: Some("pedal".into()),
                ahead: 0.0,
            });
        }
    }
}

/// リリースを切ったもの (リリースカットピアノ)
pub fn cut_piano() -> Instrument {
    Instrument::plugin("piano", &[("damper", ibgm_sdk::Value::Num(CUT))])
}

/// 打つ瞬間 (20 ms ほど) だけを `db` 持ち上げる (`transient`)
pub fn punch(db: f32) -> FxSpec {
    FxSpec::plugin("transient", &[("attack", ibgm_sdk::Value::Num(db))])
}

/// 頭 (立ち上がりから `ms` ほど) だけを `db` 上げ下げする (`transient`)。負なら、波形を曲げずに突き出た山を抑える
pub fn attack(db: f32, ms: f32) -> FxSpec {
    use ibgm_sdk::Value::Num;
    FxSpec::plugin(
        "transient",
        &[("attack", Num(db)), ("attack_time", Num(ms))],
    )
}

/// リリースを切るときのダンパー (パラメータ `damper`、1/s)。離して約 20 ms で −40 dB (`sound::cut::RELEASE` と同じくらい)
pub const CUT: f32 = 200.0;
/// 普通のダンパー (`damper` の既定)
pub const RING: f32 = 40.0;

/// この曲の `track` に使うか。乱数は専用の系列なので、使わない曲は何も変わらない
pub fn chosen(p: &Plan, track: &str, share: f64) -> bool {
    Rng::new(p.seed, &format!("piano:{}:{track}", p.genre.rng_name())).chance(share)
}

/// `track` (作ってある鍵盤) の音源を `share` の曲で物理モデルのピアノに替え、音量に `gain` を掛ける
/// (元の音色と同じラウドネスになる倍率。`timbre_gain_report` で測る)
pub fn swap(b: &mut Builder, p: &Plan, track: &str, share: f64, gain: f32) {
    let i = chosen(p, track, share) as usize;
    let &(physical, gain) = timbre(track, &[(false, 1.0), (true, gain)], i, |x| x.1);
    if !physical {
        return;
    }
    let t = b.tracks.iter_mut().find(|t| t.name == track);
    let t = t.expect("差し替える鍵盤のトラック");
    t.inst = physical_piano();
    t.volume *= gain;
}

/// `keys` のブレイクの音符だけを物理モデルのピアノに移す ([`move_part`])
pub fn move_breaks(s: &mut Draft, p: &Plan, share: f64, gain: f32) {
    move_part(s, p, ("keys", "keys_pno"), Part::Break, share, gain);
}

/// トラック `from` の `part` の音符だけを、`share` の曲で物理モデルのピアノ (トラック `to`) に移す。ビルドの刻みなどは元の音色のまま。
/// `Hooks::finish` から呼ぶ (強弱の揺らぎを付けた後なので、ほかのトラックは変わらない)。エフェクト・パンは `from` の写し
/// (エレピの持ち味のトレモロ・フェイザーは外す) で、音量に `gain` を掛ける。トラックは最後に足す (ほかの音源の乱数の種を動かさない)
pub fn move_part(
    s: &mut Draft,
    p: &Plan,
    (from, to): (&str, &str),
    part: Part,
    share: f64,
    gain: f32,
) {
    let Some(t) = s.tracks.iter_mut().find(|t| t.name == from) else {
        return;
    };
    let inside = |bar: u32| {
        let mut secs = p.secs.iter().filter(|x| x.part == part);
        secs.any(|x| (x.at..x.end()).contains(&bar))
    };
    if !chosen(p, "keys", share) {
        return;
    }
    let mut pno = t.clone();
    pno.clips = t
        .clips
        .extract_if(.., |c| c.param.is_none() && inside(c.at.bar))
        .collect();
    if pno.clips.is_empty() {
        return;
    }
    // トラックとエフェクトのオートメーションは両方に (音源のパラメータは元の音色だけ)
    let wobble = |x: &str| ["tremolo", "phaser"].iter().any(|n| x.starts_with(n));
    pno.fx.retain(|f| !wobble(f.name()));
    let lane = |x: &str| {
        let fx = x.strip_prefix("fx.").is_some_and(|x| !wobble(x));
        fx || ["volume", "pan", "input"].contains(&x)
    };
    let lanes = t.clips.iter();
    let lanes = lanes.filter(|c| c.param.as_deref().is_some_and(lane));
    for mut c in lanes.cloned() {
        // `volume` の値はトラックの音量を置き換えるので、こちらにも倍率を掛ける
        if c.param.as_deref() == Some("volume") {
            let mut clip = s.clips[&c.clip].clone();
            for x in clip.env.iter_mut().flat_map(|e| &mut e.0) {
                x.1 *= gain;
            }
            c.clip += "_pno";
            s.clips.insert(c.clip.clone(), clip);
        }
        pno.clips.push(c);
    }
    pno.name = to.into();
    pno.inst = physical_piano();
    pno.volume *= gain;
    s.tracks.push(pno);
}
