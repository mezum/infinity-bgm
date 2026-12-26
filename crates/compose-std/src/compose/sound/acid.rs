//! 303 のアシッドライン (共通の部品。docs/genres/acid-techno.md 7 章): 16 分のパターン、スライド (違う高さの次の音への
//! タイ = モノのレガート + グライド)、アクセント (強いベロシティ → カットオフが開き、音量も上がる)、レゾナンスの高いローパス。
//! acid techno (主役のリードと 2 本目の 303) で作り、acid house (303 のベース) が値 ([`Line`]・[`Voice`]) を変えて借りる。
//!
//! - [`pattern`]: 16 分のパターンを作る (follow: root で読む度数の音符の文字列。`Builder::notes` で clip にする)
//! - [`articulate`]: 既にある旋律の clip (主題のリフ) に 303 の弾き方 (アクセントとスライド) を付ける。音の位置・高さ・長さは変えない
//! - [`synth`]: 303 の音色 (`techno_acid` が土台)。歪み (`drive`) はトラックのチェーンで
//! - 乱数は呼ぶ側が渡す専用の系列 (既存の系列を引かない)

use crate::compose::Rng;
use crate::compose::parts::rawstyle::hardclip_os;
use crate::fx::FxSpec;
use crate::score::{NoteSeq, Token};
use crate::synth::{FilterMode, ModDst, ModSrc, Preset, SynthParams, Wave};

/// アクセントの音のベロシティ (`melody::REPEAT_VEL` に無い値)
pub const ACCENT_VEL: u8 = 122;
/// アクセントの無い音のベロシティ
pub const PLAIN_VEL: u8 = 86;

/// パターンの作り方
pub struct Line {
    /// 音の度数 (follow: root。1 = 根音、8 = オクターブ上、5, = 下の 5 度) と重み。1 拍目の頭は必ず根音
    pub degrees: &'static [(&'static str, f64)],
    /// 16 分の各段に音を置く確率 (拍の頭はこの 1.3 倍)
    pub density: f64,
    /// アクセントの確率
    pub accent: f64,
    /// 次の段に違う高さの音があるときにスライドする確率
    pub slide: f64,
}

/// アシッドテクノの 2 本目の 303 (中高域で動く、音数が多い。和音は根音のペダルなので短調・フリギア・ドリアのどれでも鳴る度数)
pub const TECHNO: Line = Line {
    degrees: &[
        ("1", 3.0),
        ("8", 2.0),
        ("5", 1.0),
        ("7,", 1.0),
        ("3", 1.0),
        ("10", 0.5),
        ("4", 0.5),
    ],
    density: 0.62,
    accent: 0.3,
    slide: 0.5,
};

/// 1 小節 × `bars` の 16 分のパターン (アクセント `@ACCENT_VEL`・ほかは `@PLAIN_VEL`、スライド `~`)。同じ高さが続くところは
/// 滑らせない (タイで 1 音に繋がってしまう)
pub fn pattern(rng: &mut Rng, l: &Line, bars: u32) -> String {
    let n = 16 * bars as usize;
    let steps: Vec<Option<(&str, bool)>> = (0..n)
        .map(|i| {
            let p = if i % 4 == 0 {
                (l.density * 1.3).min(1.0)
            } else {
                l.density
            };
            let on = i == 0 || rng.chance(p);
            // 音の有無に依らず引く回数を揃える (値を変えても後ろの段の乱数がずれない)
            let deg = *rng.weighted(l.degrees);
            let acc = rng.chance(l.accent);
            on.then_some((if i == 0 { "1" } else { deg }, acc))
        })
        .collect();
    (0..n)
        .map(|i| {
            let slide = rng.chance(l.slide);
            let Some((d, acc)) = steps[i] else {
                return ".".to_string();
            };
            // 音長は先頭の音にだけ書く (以降は 16 分のまま)
            let dur = if i == 0 { ":16" } else { "" };
            let vel = if acc { ACCENT_VEL } else { PLAIN_VEL };
            let tie = slide
                && steps
                    .get(i + 1)
                    .copied()
                    .flatten()
                    .is_some_and(|x| x.0 != d);
            format!("{d}{dur}@{vel}{}", if tie { "~" } else { "" })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// 旋律の clip に 303 のアクセントを付ける (確率 `accent`、拍の頭は 1.5 倍)。ほかの音は `PLAIN_VEL`。音の位置・高さ・長さは変えない。
/// スライドは付けない (主題を弾くトラックはハモリのために 2 声で、モノのグライドが効かない。スライドは [`pattern`] の 303 で)
pub fn articulate(seq: &mut NoteSeq, rng: &mut Rng, accent: f64) {
    let mut t = 0.0;
    for tok in &mut seq.0 {
        match tok {
            Token::Note { dur, vel, .. } => {
                let on_beat = (t % 1.0f64).abs() < 1e-9;
                let p = if on_beat { accent * 1.5 } else { accent };
                *vel = Some(if rng.chance(p) { ACCENT_VEL } else { PLAIN_VEL });
                t += *dur;
            }
            Token::Rest { dur } => t += *dur,
            Token::Bar => {}
        }
    }
}

/// 303 の音色の値
pub struct Voice {
    /// 波形 (saw / square)
    pub osc: Wave,
    /// カットオフ (Hz)・レゾナンス・フィルタのエンベロープ (オクターブ)・その減衰 (秒)
    pub cutoff: f32,
    pub reso: f32,
    pub env: f32,
    pub decay: f32,
    /// 声数 (1 = モノ: スライド (タイのレガート) で glide 秒かけて滑る)・スライドの長さ (秒)
    pub voices: u32,
    pub glide: f32,
    /// アクセント (ベロシティ) → カットオフの深さ (オクターブ)
    pub accent: f32,
}

/// 303 の音色: モノならスライドはタイのレガート + glide、レゾナンスの高いローパスをフィルタのエンベロープで弾く
pub fn synth(v: &Voice) -> SynthParams {
    let mut s = Preset::base(Some(Preset::TechnoAcid));
    s.preset = Some(Preset::TechnoAcid);
    s.osc = v.osc;
    (s.voices, s.glide) = (v.voices, v.glide);
    (s.filter.cutoff, s.filter.reso, s.filter.env, s.filter.decay) =
        (v.cutoff, v.reso, v.env, v.decay);
    for m in s
        .mods
        .iter_mut()
        .filter(|m| m.src == ModSrc::Velocity && m.dst == ModDst::Cutoff)
    {
        m.depth = v.accent;
    }
    s
}

/// 303 の音色の変種 (曲ごとに 1 つ。どれも 303 の範囲。重みと音量の倍率はジャンルの表)
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Saw,
    Square,
    /// SH-101 風: 矩形波 + 1 オクターブ下の矩形波のサブ
    Sub,
    /// 24 dB/oct: 切れが鋭い (エンベロープは少し深く短く)
    Steep,
    /// saw + 同じ高さの細いパルス (50 % の矩形波だと基音が saw と打ち消し合う)
    Stack,
    /// saw のまま、トラックの歪みの後に非対称のクリップ ([`Kind::dirt`]) を足してざらつかせる
    Dirty,
}

impl Kind {
    /// [`synth`] (`osc: Saw`) の音色をこの変種にする
    pub fn shape(self, s: &mut SynthParams) {
        match self {
            Kind::Saw | Kind::Dirty => {}
            Kind::Square => s.osc = Wave::Square,
            Kind::Sub => {
                s.osc = Wave::Square;
                (s.sub, s.sub_wave) = (0.35, Wave::Square);
            }
            Kind::Steep => {
                s.filter.mode = FilterMode::Lp24;
                s.filter.env += 0.4;
                s.filter.decay *= 0.75;
            }
            Kind::Stack => {
                (s.osc2, s.osc2_level, s.osc2_pitch, s.duty) = (Wave::Pulse, 0.5, 0.0, 0.2);
            }
        }
    }

    /// [`Kind::Dirty`] のクリップ (トラックの `drive` の直後に入れる)。声の内側の `filter.drive` はフィルタの前なので
    /// レゾナンスの山が歪まず、声を 4 倍レートで回すので、後段のこちらにした
    pub fn dirt(self) -> Option<FxSpec> {
        (self == Kind::Dirty).then(|| hardclip_os(2.0, 0.7, 0.3))
    }
}

/// アシッドハウスの 303 のベース (低域で動く。根音とオクターブが主、音を減らしてスライドを多めに。和音は 7 度のヴァンプなので
/// 7 度・3 度も鳴る。4 度は IV の上でリディアの増 4 度になり、ハモリと半音でぶつかるので使わない)
pub const HOUSE: Line = Line {
    degrees: &[("1", 4.0), ("8", 2.5), ("5", 1.0), ("7", 0.6), ("3", 0.5)],
    density: 0.5,
    accent: 0.3,
    slide: 0.6,
};

#[cfg(test)]
mod tests {
    use super::*;

    /// パターンは 1 小節 16 分ちょうど・頭は根音・読める記法。スライドは違う高さの音の間だけ
    #[test]
    fn acid_pattern_parses() {
        for seed in 0..50 {
            let text = pattern(&mut Rng::new(seed, "t"), &TECHNO, 2);
            let seq = NoteSeq::parse(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert!((seq.len() - 8.0).abs() < 1e-9, "{text}");
            assert!(text.starts_with("1:16@"), "{text}");
            let notes: Vec<_> = seq
                .0
                .iter()
                .filter_map(|t| match t {
                    Token::Note { pitches, tie, .. } => Some((pitches.clone(), *tie)),
                    _ => None,
                })
                .collect();
            for w in notes.windows(2) {
                assert!(!(w[0].1 && w[0].0 == w[1].0), "{text}");
            }
        }
    }
}
