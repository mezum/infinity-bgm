//! リリースカットピアノ (docs/sound_design.md「リリースカットピアノ」): 鍵盤の余韻を短く切り、残響・ディレイを外して乾かし、
//! 弱い OTT で硬くする。後ろに休符の無い音は縮めて、切れた後の隙間が聞こえるようにする。
//! 使う曲は専用の乱数で決め、使わない曲は何も変えない

use crate::compose::parts::growl::ott;
use crate::compose::{Builder, Plan, Rng, stats};
use crate::fx::FxSpec;
use crate::score::{Instrument, NoteSeq, Token};
use crate::synth::Preset;

/// リリース (秒)。約 24 ms で −40 dB。これより短いと `house_piano` の低い音の切れ際がプツッと跳ねる
pub const RELEASE: f32 = 0.02;
/// OTT の深さ
const DEPTH: f32 = 0.3;
/// 後ろに休符の無い音を縮める割合
const KEEP: f64 = 0.65;

/// (対象のピアノの音色, OTT とリリースで減った大きさを元の音色に揃える倍率。`release_cut_piano_sound` で測る)
pub const PIANOS: [(Preset, f32); 3] = [
    (Preset::HousePiano, 2.0),
    (Preset::GrandPiano, 1.85),
    (Preset::SoftPiano, 1.7),
];

/// この曲で使うか (`SoundDef::cut` の割合)。ジャンルの側で音色をピアノに決めるときにも使う
pub fn chosen(p: &Plan) -> bool {
    let (share, _) = p.genre.sound.cut;
    share > 0.0 && Rng::new(p.seed, &format!("release-cut:{}", p.genre.rng_name())).chance(share)
}

/// `SoundDef::cut` のトラックのうち、ピアノの音色のものを切る (音色の揺らぎ・チェーンの型の後、音量のバランスの前)
pub fn apply(b: &mut Builder, p: &Plan) {
    for track in p.genre.sound.cut.1 {
        cut(b, p, track);
    }
}

/// `track` を切る (使わない曲・ピアノでない音色なら何もしない)
pub fn cut(b: &mut Builder, p: &Plan, track: &str) {
    if !chosen(p) {
        return;
    }
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) else {
        return;
    };
    let Instrument::Synth(s) = &mut t.inst else {
        return;
    };
    let Some(&(_, gain)) = PIANOS.iter().find(|x| Some(x.0) == s.preset) else {
        return;
    };
    s.release = RELEASE;
    t.volume *= gain;
    t.fx.retain(|f| !matches!(f, FxSpec::Reverb(_) | FxSpec::Delay(_)));
    // 低域を切った後、ダッキング・広がりの前
    let i =
        t.fx.iter()
            .take_while(|f| matches!(f, FxSpec::Eq(_) | FxSpec::Filter(_)))
            .count();
    t.fx.insert(i, ott(DEPTH));
    // 外したエフェクトのオートメーション (静的な値に戻す `REST` も含む)
    t.clips.retain(|c| {
        c.param
            .as_deref()
            .is_none_or(|q| !q.starts_with("fx.reverb.") && !q.starts_with("fx.delay."))
    });
    for c in t.clips.iter_mut().filter(|c| c.param.is_none()) {
        // 連打に刻んだ clip は、名前の終わりで見分けるので触らない
        if stats::is_chop(&c.clip) {
            continue;
        }
        let mut clip = b.clips[&c.clip].clone();
        if clip.notes.as_mut().is_some_and(open) {
            c.clip += "_cut";
            b.clips.insert(c.clip.clone(), clip);
        }
    }
}

/// 後ろに休符の無い音を [`KEEP`] 倍 (1/16 拍単位で切り捨て) に縮めて、残りを休符にする。音の頭は動かさない。
/// 縮めた音があれば true
pub fn open(seq: &mut NoteSeq) -> bool {
    let mut out = vec![];
    // タイで続く前の音の長さ
    let mut held = 0.0;
    let mut hit = false;
    for (i, t) in seq.0.iter().enumerate() {
        let next = seq.0[i + 1..].iter().find(|t| !matches!(t, Token::Bar));
        let Token::Note { dur, tie, .. } = *t else {
            out.push(t.clone());
            continue;
        };
        if tie {
            held += dur;
            out.push(t.clone());
            continue;
        }
        let keep = ((held + dur) * KEEP * 16.0).floor() / 16.0 - held;
        held = 0.0;
        out.push(t.clone());
        // ponytail: タイの最後の音だけでは足りないほど短いとき (前の音で KEEP を超える) はそのまま
        if keep > 0.0 && !matches!(next, Some(Token::Rest { .. })) {
            if let Some(Token::Note { dur, .. }) = out.last_mut() {
                *dur = keep;
            }
            out.push(Token::Rest { dur: dur - keep });
            hit = true;
        }
    }
    seq.0 = out;
    hit
}

/// [`open`] で縮めた音を元の長さに戻す (足した休符を音に返す)。もともと休符が続く音は、長さの比が合わないのでそのまま。
/// 戻した音があれば true
pub fn close(seq: &mut NoteSeq) -> bool {
    let mut out: Vec<Token> = vec![];
    let mut held = 0.0;
    let mut hit = false;
    for t in &seq.0 {
        if let (
            Token::Rest { dur: rest },
            Some(Token::Note {
                dur, tie: false, ..
            }),
        ) = (t, out.last_mut())
        {
            let keep = ((held + *dur + rest) * KEEP * 16.0).floor() / 16.0 - held;
            if (keep - *dur).abs() < 1e-9 {
                *dur += rest;
                hit = true;
                continue;
            }
        }
        match (out.last(), t) {
            (Some(Token::Note { dur, tie: true, .. }), Token::Note { .. }) => held += dur,
            (_, Token::Note { .. }) => held = 0.0,
            _ => {}
        }
        out.push(t.clone());
    }
    seq.0 = out;
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_gaps_only_where_legato() {
        let mut s = NoteSeq::parse("1:2 3:8 .:8 5:4 | 1:4~ 1:2. ").unwrap();
        assert!(open(&mut s));
        let len = |s: &NoteSeq| -> f64 {
            s.0.iter()
                .map(|t| match t {
                    Token::Note { dur, .. } | Token::Rest { dur } => *dur,
                    Token::Bar => 0.0,
                })
                .sum()
        };
        assert_eq!(len(&s), 8.0);
        let mut again = s.clone();
        assert!(!open(&mut again), "2 回目は変わらない: {s}");
        assert!(close(&mut s));
        let whole = NoteSeq::parse("1:2 3:8 .:8 5:4 | 1:4~ 1:2. ").unwrap();
        assert_eq!(s, whole, "戻すと元のまま");
        assert!(!close(&mut s));
    }
}
