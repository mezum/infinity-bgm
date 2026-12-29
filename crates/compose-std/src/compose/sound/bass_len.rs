//! ベースの音の長さの強弱 (docs/sound_design.md「ベースの音の長さの強弱」): 拍の頭を短く、8 分の裏を長く、間の 16 分を中間にして、
//! 同じ打点のまま弾ませる。変えるのは長さだけ (頭の位置・高さ・強さは同じ)。
//! 使う曲は専用の乱数で決め、使わない曲は何も変えない

use crate::compose::{Builder, Plan, Rng};
use crate::score::{Clip, Instrument, NoteSeq, Token, Track};
use std::collections::BTreeMap;

/// 拍の頭 / 間の 16 分 (書いてある長さに掛ける。8 分を超える音は 8 分から)
const ON: f64 = 0.6;
/// 拍の頭の音の上限 (拍)。8 分・付点 8 分で書いた型でも、裏との差が聞こえる長さ
const ON_MAX: f64 = 0.24;
const MID: f64 = 0.75;
/// 8 分の裏 (次の音までの間に掛ける。8 分まで)
const OFF: f64 = 0.95;
/// リリースの上限 (秒)。これより長いと、短くした音の後ろが埋まって差が聞こえない
pub const RELEASE: f32 = 0.05;

/// この曲で使うか (`SoundDef::bass_len` の割合)
pub fn chosen(p: &Plan) -> bool {
    let share = p.genre.sound.bass_len;
    share > 0.0 && Rng::new(p.seed, &format!("bass-len:{}", p.genre.rng_name())).chance(share)
}

/// `bass` の音の長さに強弱を付ける (スウィングと強弱の後。スウィングは決まった長さの音しか動かせず、強弱の前だと写しの分だけ乱数がずれる)
pub fn apply(b: &mut Builder, p: &Plan) {
    if !chosen(p) {
        return;
    }
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "bass") else {
        return;
    };
    // 音の長さの合計 (前, 後)
    let mut total = (0.0, 0.0);
    for c in t.clips.iter_mut().filter(|c| c.param.is_none()) {
        let mut clip = b.clips[&c.clip].clone();
        let Some(old) = &clip.notes else { continue };
        let new = shape(old, -clip.pickup);
        total.0 += sounding(old) * c.loops as f64;
        total.1 += sounding(new.as_ref().unwrap_or(old)) * c.loops as f64;
        if new.is_some() {
            clip.notes = new;
            c.clip += "_len";
            b.clips.insert(c.clip.clone(), clip);
        }
    }
    if total.0 == total.1 {
        return;
    }
    if let Instrument::Synth(s) = &mut t.inst {
        s.release = s.release.min(RELEASE);
    }
    // 長さの変化で変わった大きさを補う。短くした拍の頭はキックで沈んでいて元から小さいので、長さの比の半分 (dB) だけ (測った値に合う)。
    // 音量のオートメーションの値にも。負は静的な値の印 `REST` なので付いてくる
    let gain = (total.0 / total.1).powf(0.25) as f32;
    scale_volume(t, &mut b.clips, gain, "_len");
}

/// トラックの音量を、音量のオートメーションの値ごと `gain` 倍する (`suffix` は書き直した clip の名前の後ろに付ける)
pub(super) fn scale_volume(
    t: &mut Track,
    clips: &mut BTreeMap<String, Clip>,
    gain: f32,
    suffix: &str,
) {
    t.volume *= gain;
    for c in &mut t.clips {
        if c.param.as_deref() == Some("volume") {
            let mut clip = clips[&c.clip].clone();
            for x in clip.env.iter_mut().flat_map(|e| &mut e.0) {
                if x.1 > 0.0 {
                    x.1 *= gain;
                }
            }
            c.clip += suffix;
            clips.insert(c.clip.clone(), clip);
        }
    }
}

/// 鳴っている長さの合計 (拍)
fn sounding(seq: &NoteSeq) -> f64 {
    let len = |t: &Token| match t {
        Token::Note { dur, .. } => *dur,
        _ => 0.0,
    };
    seq.0.iter().map(len).sum()
}

#[derive(Clone, Copy, PartialEq)]
enum Spot {
    On,
    Off,
    Mid,
}

/// `start` (拍) から始まる `seq` の長さを付け直す。伸ばすのが持ち味の型 (タイ・スライド、1 拍を超える音) と、全部が同じ位置で
/// 差の付かない型 (8 分の裏打ちだけなど) は None。弱いゴーストノート (@60 以下) はそのまま
fn shape(seq: &NoteSeq, start: f64) -> Option<NoteSeq> {
    let spot = |pos: f64| match pos.rem_euclid(1.0) {
        x if x < 0.01 => Spot::On,
        x if (x - 0.5).abs() < 0.01 => Spot::Off,
        _ => Spot::Mid,
    };
    let ghost = |v: Option<u8>| v.is_some_and(|v| v <= 60);
    // (頭, トークン)。休符は後で置き直す
    let (mut items, mut spots, mut pos) = (vec![], vec![], start);
    for t in &seq.0 {
        match t {
            Token::Note { dur, tie, vel, .. } => {
                if *tie || *dur > 1.0 {
                    return None;
                }
                if !ghost(*vel) {
                    spots.push(spot(pos));
                }
                items.push((pos, t.clone()));
                pos += dur;
            }
            Token::Rest { dur } => pos += dur,
            Token::Bar => items.push((pos, t.clone())),
        }
    }
    if spots.iter().all(|s| *s == spots[0]) {
        return None;
    }
    // 拍の頭に音の無い型 (3 連打のローリング・裏の 16 分) は、間の 16 分が短い側
    let mid = if spots.contains(&Spot::On) { MID } else { ON };
    let end = pos;
    let (mut out, mut cur) = (vec![], start);
    for i in 0..items.len() {
        let (at, mut t) = items[i].clone();
        if at > cur {
            out.push(Token::Rest { dur: at - cur });
            cur = at;
        }
        if let Token::Note { dur, vel, .. } = &mut t {
            let next = items[i + 1..]
                .iter()
                .find(|x| !matches!(x.1, Token::Bar))
                .map_or(end, |x| x.0);
            if !ghost(*vel) {
                let x = match spot(at) {
                    Spot::On => (*dur * ON).min(ON_MAX),
                    Spot::Mid => dur.min(0.5) * mid,
                    Spot::Off => (next - at).min(0.5) * OFF,
                };
                // 2 進で割り切れる長さ (ループの長さに誤差を溜めない)
                *dur = (x * 128.0).floor() / 128.0;
            }
            cur += *dur;
        }
        out.push(t);
    }
    if end > cur {
        out.push(Token::Rest { dur: end - cur });
    }
    Some(NoteSeq(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_onsets_and_length() {
        let onsets = |s: &NoteSeq| {
            let (mut v, mut at) = (vec![], 0.0);
            for t in &s.0 {
                match t {
                    Token::Note {
                        pitches, dur, vel, ..
                    } => {
                        v.push((at, pitches.clone(), *vel));
                        at += dur;
                    }
                    Token::Rest { dur } => at += dur,
                    Token::Bar => {}
                }
            }
            (v, at)
        };
        for (name, text, ..) in crate::compose::rhythm::BASS {
            let s = NoteSeq::parse(text).unwrap();
            let new = shape(&s, 0.0);
            if let Some(n) = &new {
                assert_eq!(onsets(&s), onsets(n), "{name}: {n}");
            }
            // 伸ばすのが持ち味の型・差の付かない型
            let keep = ["bass_off", "bass_sus", "bass_dot4", "bass_acid"];
            assert!(!keep.contains(name) || new.is_none(), "{name}");
        }
    }
}
