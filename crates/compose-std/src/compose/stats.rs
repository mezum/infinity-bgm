//! 生成結果の品質指標。耳で聴けないので、譜面を展開してメロディと密度を数値で確かめる。
//! 生成器の内部状態ではなく最終的な Draft から計算するので、手で編集した譜面にも使える。

use crate::score::{
    Draft, Follow, Pitch, ResolvedChord, Scale, SectionKind, Token, Transform, degree_to_midi,
};
use std::collections::BTreeMap;
use std::fmt;

/// メロディとして評価するトラック (オクターブ重ねやエコーは除く)
pub const MELODY_TRACKS: &[&str] = &["lead", "riff", "lead_alt", "vox", "keys", "keys_pno", "sax"];

#[derive(Debug, Clone, Default)]
pub struct MelodyStats {
    /// メロディの音数
    pub notes: usize,
    /// 強拍 (1・3 拍目の頭) の音のうちコードトーンの割合
    pub strong_chord_tone: f64,
    /// 強拍の音のうち、コードトーンか構成音と半音でぶつからない音 (テンション) の割合
    pub strong_stable: f64,
    /// 最低音・最高音 (MIDI)
    pub lowest: i32,
    pub highest: i32,
    /// 1 セクション内の音域 (半音) の最大。曲全体の音域はオクターブ上げた再現を含むので別に見る
    pub section_range: i32,
    /// 同じ高さの音が続く最長の数
    pub max_same_run: usize,
    /// 隣り合う音が同じ高さである割合
    pub same_pitch_ratio: f64,
    /// 完全 5 度以上の跳躍の次の音が反対方向に動いた割合
    pub leap_recovery: f64,
    /// メロディのある小節のうち、最も多い 1 小節のリズム (発音位置の並び) が占める割合
    pub top_rhythm_share: f64,
    /// 異なる 1 小節リズムの数
    pub distinct_rhythms: usize,
    /// 隣り合う音の音程の分布 (割合): [同音, 2 度 (1〜2 半音), 3 度 (3〜4), 4〜5 度 (5〜7), 6 度以上 (8〜)]。
    /// 休符を挟んだ (フレーズの切れ目) 音どうしは数えない
    pub intervals: [f64; 5],
    /// 隣り合う音のうち半音 (1 半音) で動く割合 (休符を挟んだ組は数えない)
    pub semitone: f64,
    /// 隣り合う音のうち増音程で動く割合: 三全音 (6 半音) と、3 半音でどちらかの音がその時点のスケールに無いもの (増 2 度)
    pub augmented: f64,
    /// 同じ向きの順次進行 (2 度) が続く最長の音程数 (音階をなぞるだけの「なだらか」な動きの検出用)
    pub max_scale_run: usize,
    /// 同じ向きの順次進行が 4 音程以上続く箇所に含まれる音程の割合
    pub scale_run_ratio: f64,
    /// 異なる音価 (16 分単位、タイでまとめた後) の数
    pub dur_kinds: usize,
    /// ドロップ (サビ・主題の 2 周目) の 8 小節フレーズの最高音の位置 (フレーズ内の割合) の平均
    pub climax_pos: f64,
    /// セクションごとの 1 小節あたりの発音数 (全トラック)
    pub density: Vec<(SectionKind, String, f64)>,
    /// メロディのフレーズ (4 小節グリッド上の頭から始まるメロディの配置。問い・答えの 4 小節) のうち、
    /// アウフタクト (`pickup` > 0) で始まる割合
    pub pickup_ratio: f64,
    /// メロディの clip 配置 (= モチーフ 1 個分の単位) のうち、アウフタクトで始まる割合
    pub pickup_motif_ratio: f64,
    /// セクションの頭に置いたメロディの配置のうち、アウフタクトで始まる割合 (サビ・ドロップの入りなど)
    pub entry_pickup_ratio: f64,
    /// サビ相当 (`kind: drop`) のセクションの頭の配置のうち、アウフタクトで始まる割合 (主要な入り)
    pub main_entry_pickup_ratio: f64,
    /// セクションの頭以外の 4 小節グリッドの頭の配置のうち、アウフタクトで始まる割合 (まれであるべき)
    pub inner_pickup_ratio: f64,
    /// アウフタクトの回数 (メロディの配置のうち pickup > 0 のもの)
    pub pickup_count: usize,
    /// 小節の 1 拍目以外へ向かうアウフタクトの回数 (0 であるべき)
    pub pickup_off_downbeat: usize,
    /// アウフタクトの長さの分布 (回数): [8 分 1 つ以下, 1 拍以下, 1 拍半以下, 2 拍以下, 2 拍超]
    pub pickup_lens: [usize; 5],
}

impl fmt::Display for MelodyStats {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(f, "メロディ {} 音", self.notes)?;
        writeln!(
            f,
            "  強拍のコードトーン率 {:.2} (テンション込み {:.2}) / 音域 {}〜{} (セクション内 最大 {} 半音) / 同音連続 最長 {} (隣接同音率 {:.2})",
            self.strong_chord_tone,
            self.strong_stable,
            self.lowest,
            self.highest,
            self.section_range,
            self.max_same_run,
            self.same_pitch_ratio
        )?;
        writeln!(
            f,
            "  跳躍後の反行率 {:.2} / 最頻リズムの割合 {:.2} / リズムの種類 {}",
            self.leap_recovery, self.top_rhythm_share, self.distinct_rhythms
        )?;
        let iv = self.intervals;
        writeln!(
            f,
            "  音程 同音 {:.2} / 2 度 {:.2} (半音 {:.2}) / 3 度 {:.2} / 4〜5 度 {:.2} / 6 度以上 {:.2} / 増音程 {:.3} / 音階の連続 最長 {} (割合 {:.2}) / 音価 {} 種 / 最高音の位置 {:.2}",
            iv[0],
            iv[1],
            self.semitone,
            iv[2],
            iv[3],
            iv[4],
            self.augmented,
            self.max_scale_run,
            self.scale_run_ratio,
            self.dur_kinds,
            self.climax_pos
        )?;
        writeln!(
            f,
            "  弱起 {} 回 / フレーズ {:.2} / モチーフ {:.2} / セクション頭 {:.2} (サビ相当 {:.2}) / それ以外の 4 小節頭 {:.2} / 長さの分布 [≤8分 ≤1拍 ≤1.5拍 ≤2拍 >2拍] {:?}",
            self.pickup_count,
            self.pickup_ratio,
            self.pickup_motif_ratio,
            self.entry_pickup_ratio,
            self.main_entry_pickup_ratio,
            self.inner_pickup_ratio,
            self.pickup_lens
        )?;
        write!(f, "  密度 (発音数/小節):")?;
        for (k, name, d) in &self.density {
            write!(f, " {name}({k:?})={d:.1}")?;
        }
        Ok(())
    }
}

/// 展開済みの 1 音
#[derive(Debug, Clone, Copy)]
pub struct Ev {
    pub beat: f64,
    pub dur: f64,
    pub midi: i32,
    /// 発音時点のコード構成音のピッチクラス (ビット集合)
    pub mask: u16,
}

struct Ctx {
    bar_start: Vec<f64>,
    keys: Vec<(f64, i32, Scale)>,
    chords: Vec<(f64, ResolvedChord)>,
}

impl Ctx {
    fn new(s: &Draft) -> Ctx {
        let mut bar_start = vec![];
        let (mut b, mut mi) = (0.0, 0);
        for bar in 1..=s.bars + 1 {
            if mi + 1 < s.meter.len() && s.meter[mi + 1].at == bar {
                mi += 1;
            }
            bar_start.push(b);
            b += s.meter[mi].sig.beats();
        }
        let beat = |bs: &[f64], p: crate::score::Pos| bs[p.bar as usize - 1] + p.beat - 1.0;
        let keys: Vec<(f64, i32, Scale)> = s
            .key
            .iter()
            .map(|k| (beat(&bar_start, k.at), k.root.midi, k.scale))
            .collect();
        let mut c = Ctx {
            bar_start,
            keys,
            chords: vec![],
        };
        for prog in &s.chords {
            for (bi, bar) in prog.prog.0.iter().enumerate() {
                let i = (prog.at - 1) as usize + bi;
                let (b0, b1) = (c.bar_start[i], c.bar_start[i + 1]);
                for (ci, ch) in bar.iter().enumerate() {
                    let t = b0 + (b1 - b0) * ci as f64 / bar.len() as f64;
                    let sc = c.key(t).1;
                    c.chords.push((t, ch.resolve(sc)));
                }
            }
        }
        c.chords.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut chords = std::mem::take(&mut c.chords);
        crate::score::link_basses(&mut chords, |t| c.key(t));
        c.chords = chords;
        c
    }

    fn key(&self, t: f64) -> (i32, Scale) {
        let i = self
            .keys
            .partition_point(|k| k.0 <= t + 1e-9)
            .saturating_sub(1);
        (self.keys[i].1, self.keys[i].2)
    }

    fn chord(&self, t: f64) -> Option<&ResolvedChord> {
        let i = self.chords.partition_point(|c| c.0 <= t + 1e-9);
        if i == 0 {
            None
        } else {
            Some(&self.chords[i - 1].1)
        }
    }

    fn bar_of(&self, t: f64) -> usize {
        self.bar_start
            .partition_point(|&b| b <= t + 1e-9)
            .saturating_sub(1)
    }
}

/// トラックのノートを展開する (タイで繋がった同じ高さの音は 1 音にまとめる)
/// ハモリ ([`is_harm`]。主旋律の指標は和音のトップノート = 主旋律で数える) とビルドのロール ([`is_roll`]) は除く。
/// 16 分の連打に刻んだ clip ([`is_chop`]) は、続けて鳴る同じ高さの音を 1 音にまとめる (旋律の線として数える)
pub fn expand(s: &Draft, track: &str) -> Vec<Ev> {
    expand_sel(s, track, Sel::Main, false)
}

/// ユーロビートのサビで長い音を 16 分の連打に刻んだ clip の名前の接尾辞 (docs/melody.md 6.12)。
/// 旋律の指標 ([`expand`] ほか) は連打を 1 音にまとめ、鳴っている粒 (リズム) は [`expand_hits`] で数える
pub const CHOP_SUFFIX: &str = "_rep";

pub fn is_chop(clip: &str) -> bool {
    clip.ends_with(CHOP_SUFFIX)
}

/// [`expand`] と同じだが、連打に刻んだ clip ([`is_chop`]) の音を 1 打ずつ数える (リズムの指標用)
pub fn expand_hits(s: &Draft, track: &str) -> Vec<Ev> {
    expand_opt(s, track, Sel::Main, false, false)
}

/// ハモリ (主旋律の盛り上がる数音に重ねた下の音) の clip の名前の接頭辞。リードのトラックに主旋律と重ねて
/// 置くので、主旋律の指標 (expand・発音数・アウフタクト) からは除き、半音の衝突 ([`clashes`]) には含める
pub const HARM_PREFIX: &str = "harm";

pub fn is_harm(clip: &str) -> bool {
    clip.starts_with(HARM_PREFIX)
}

/// ユーロビートの主旋律の下に足す下支えの音 (コードの構成音。docs/melody.md 6.15) の clip の名前の接頭辞。
/// 主旋律と同じトラックに弱く重ねるので、主旋律の指標からは除き (ハモリと同じ)、ハモリの箇所の数え方にも入れない
pub const UNDER_PREFIX: &str = "under";

pub fn is_under(clip: &str) -> bool {
    clip.starts_with(UNDER_PREFIX)
}

/// ユーロビートの連打の一部を分散和音にした音 (docs/melody.md 6.15) の clip の名前の接頭辞。旋律の線の指標
/// ([`expand`] ほか) からは除き (元の clip の連打の続きとみなす)、鳴っている粒 ([`expand_hits`]) には数える
pub const SPREAD_PREFIX: &str = "spread";

pub fn is_spread(clip: &str) -> bool {
    clip.starts_with(SPREAD_PREFIX)
}

/// 連打の一部を分散和音に移した主旋律の clip の名前の接尾辞 ([`is_chop`] でもある)。旋律の指標は、1 拍未満の休符
/// (分散和音に移した打) をまたいで同じ高さの音を 1 音にまとめる
pub const SPREAD_CHOP_SUFFIX: &str = "_arp_rep";

/// トラックの分散和音の clip の音だけを展開する
pub fn expand_spread(s: &Draft, track: &str) -> Vec<Ev> {
    expand_opt(s, track, Sel::Spread, false, false)
}

/// トラックの下支えの clip の音だけを展開する
pub fn expand_under(s: &Draft, track: &str) -> Vec<Ev> {
    expand_opt(s, track, Sel::Under, false, false)
}

/// トラックのハモリの clip の音だけを展開する
pub fn expand_harm(s: &Draft, track: &str) -> Vec<Ev> {
    expand_sel(s, track, Sel::Harm, false)
}

/// ビルドのメロディのロール (直前の主旋律の断片を詰めながら繰り返す飾り。docs/melody.md 6.9) の clip の名前の接頭辞。
/// 同じ音の反復なので主旋律の指標 ([`expand`]・発音数・アウフタクト) からは除き、スケール・半音の衝突の検査
/// ([`scale_outs`]・[`chromatic_rubs`]・[`clashes`]) には含める
pub const ROLL_PREFIX: &str = "melroll";

pub fn is_roll(clip: &str) -> bool {
    clip.starts_with(ROLL_PREFIX)
}

/// トラックのビルドのロールの clip の音だけを展開する
pub fn expand_roll(s: &Draft, track: &str) -> Vec<Ev> {
    expand_sel(s, track, Sel::Roll, false)
}

/// 同じトラックで同じ時刻に始まる同じ高さの音の組 (拍・MIDI・2 つの clip)。オシレータの位相が揃うと 6 dB、ずれると
/// 3 dB ほど大きく鳴り、発音数も 2 倍になる
pub fn doubled<'a>(s: &'a Draft, track: &str) -> Vec<(f64, i32, &'a str, &'a str)> {
    let cx = Ctx::new(s);
    let mut seen = std::collections::BTreeMap::new();
    let mut out = vec![];
    let clips = s.tracks.iter().filter(|t| t.name == track);
    for p in clips.flat_map(|t| &t.clips) {
        let clip = &s.clips[&p.clip];
        let Some(seq) = &clip.notes else { continue };
        let at = cx.bar_start[p.at.bar as usize - 1] + p.at.beat - 1.0;
        let tf = Transform {
            transpose: p.transpose,
            octave: p.octave,
            follow: p.follow,
        };
        for k in 0..p.loops {
            let mut b = at + k as f64 * clip.body_len() - clip.pickup;
            let mut tied = false;
            for tok in &seq.0 {
                match tok {
                    Token::Bar => {}
                    Token::Rest { dur } => {
                        b += dur;
                        tied = false;
                    }
                    Token::Note {
                        pitches, dur, tie, ..
                    } => {
                        let (root, scale) = cx.key(b + p.ahead);
                        let chord = cx.chord(b + p.ahead);
                        for &pt in pitches.iter().filter(|_| !tied) {
                            let midi = match pt {
                                Pitch::Hit => 60,
                                _ => degree_to_midi(pt, root, scale, chord, tf),
                            };
                            let key = ((b * 960.0).round() as i64, midi);
                            if let Some(o) = seen.insert(key, p.clip.as_str()) {
                                out.push((b, midi, o, p.clip.as_str()));
                            }
                        }
                        b += dur;
                        tied = *tie;
                    }
                }
            }
        }
    }
    out
}

/// トラックで鳴る音の全部 (ハモリ・ロール・和音の全部の声部も): (拍, 長さ, MIDI)、拍の順。タイはつなぐ
pub fn sounding(s: &Draft, track: &str) -> Vec<(f64, f64, i32)> {
    let cx = Ctx::new(s);
    let mut out: Vec<(f64, f64, i32)> = vec![];
    let clips = s.tracks.iter().filter(|t| t.name == track);
    for p in clips.flat_map(|t| &t.clips) {
        let clip = &s.clips[&p.clip];
        let Some(seq) = &clip.notes else { continue };
        let at = cx.bar_start[p.at.bar as usize - 1] + p.at.beat - 1.0;
        let tf = Transform {
            transpose: p.transpose,
            octave: p.octave,
            follow: p.follow,
        };
        for k in 0..p.loops {
            let mut b = at + k as f64 * clip.body_len() - clip.pickup;
            // タイでつながる音の、`out` の中の番号
            let mut tied = 0..0;
            for tok in &seq.0 {
                match tok {
                    Token::Bar => {}
                    Token::Rest { dur } => (b, tied) = (b + dur, 0..0),
                    Token::Note {
                        pitches, dur, tie, ..
                    } => {
                        if tied.is_empty() {
                            tied = out.len()..out.len() + pitches.len();
                            let (root, scale) = cx.key(b + p.ahead);
                            let chord = cx.chord(b + p.ahead);
                            out.extend(
                                pitches.iter().map(|&pt| {
                                    (b, *dur, degree_to_midi(pt, root, scale, chord, tf))
                                }),
                            );
                        } else {
                            out[tied.clone()].iter_mut().for_each(|n| n.1 += dur);
                        }
                        b += dur;
                        if !tie {
                            tied = 0..0;
                        }
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// 和音 (構成音の集まり) の変わる拍 (曲頭の和音も)
pub fn chord_changes(s: &Draft) -> Vec<f64> {
    let cx = Ctx::new(s);
    let mut last = None;
    let mut out = vec![];
    for (t, c) in &cx.chords {
        let (root, scale) = cx.key(*t);
        let croot = root + scale.semis(c.root_step) + c.acc;
        let tones = c.tones[..c.len].iter();
        let mask = tones.fold(0u16, |m, &x| m | 1 << (croot + x).rem_euclid(12));
        if last.replace(mask) != Some(mask) {
            out.push(*t);
        }
    }
    out
}

/// 展開する clip の種類 (主旋律・ハモリ・ビルドのロール)
#[derive(Clone, Copy, PartialEq)]
enum Sel {
    Main,
    Harm,
    Roll,
    Under,
    Spread,
}

/// トラックの `follow: chord` の配置のうち、単音で鳴らす音だけを展開する (和音のトークンは飛ばす)。
/// コードの構成音を分散して鳴らす伴奏 (アルペジオなど) のスケール外の音を数える用
pub fn expand_chord_mono(s: &Draft, track: &str) -> Vec<Ev> {
    expand_sel(s, track, Sel::Main, true)
}

fn expand_sel(s: &Draft, track: &str, sel: Sel, chord_mono: bool) -> Vec<Ev> {
    expand_opt(s, track, sel, chord_mono, true)
}

fn expand_opt(s: &Draft, track: &str, sel: Sel, chord_mono: bool, merge_chop: bool) -> Vec<Ev> {
    let cx = Ctx::new(s);
    let Some(t) = s.tracks.iter().find(|t| t.name == track) else {
        return vec![];
    };
    let mut out: Vec<Ev> = vec![];
    for p in t.clips.iter().filter(|p| {
        let kind = if is_harm(&p.clip) {
            Sel::Harm
        } else if is_roll(&p.clip) {
            Sel::Roll
        } else if is_under(&p.clip) {
            Sel::Under
        } else if is_spread(&p.clip) && (merge_chop || sel == Sel::Spread) {
            Sel::Spread
        } else {
            Sel::Main
        };
        kind == sel
            && (!chord_mono
                || matches!(
                    p.follow,
                    Follow::Chord | Follow::ChordScale | Follow::ChordNear
                ))
    }) {
        let clip = &s.clips[&p.clip];
        let Some(seq) = &clip.notes else { continue };
        let chop = merge_chop && is_chop(&p.clip);
        // 分散和音に移した打の休符 (1 拍未満) をまたいで、同じ高さの音を 1 音にまとめる
        let holed = merge_chop && p.clip.ends_with(SPREAD_CHOP_SUFFIX);
        let at = cx.bar_start[p.at.bar as usize - 1] + p.at.beat - 1.0;
        let tf = Transform {
            transpose: p.transpose,
            octave: p.octave,
            follow: p.follow,
        };
        for k in 0..p.loops {
            let mut b = at + k as f64 * clip.body_len() - clip.pickup;
            let mut tied = false;
            for tok in &seq.0 {
                match tok {
                    Token::Bar => {}
                    Token::Rest { dur } => {
                        b += dur;
                        tied = false;
                    }
                    Token::Note { pitches, dur, .. } if chord_mono && pitches.len() > 1 => {
                        b += dur;
                        tied = false;
                    }
                    Token::Note {
                        pitches,
                        dur,
                        tie,
                        vel,
                    } => {
                        let (root, scale) = cx.key(b + p.ahead);
                        let chord = cx.chord(b + p.ahead);
                        let pt = pitches[0];
                        let midi = match pt {
                            Pitch::Hit => 60,
                            _ => degree_to_midi(pt, root, scale, chord, tf),
                        };
                        let mask = chord.map_or(0, |c| {
                            let croot = root + scale.semis(c.root_step) + c.acc;
                            c.tones[..c.len]
                                .iter()
                                .fold(0u16, |m, &x| m | 1 << (croot + x).rem_euclid(12))
                        });
                        // 連打の 2 打目以降 (ベロシティが `REPEAT_VEL` の打。ボーカル相当の旋律では 16 分で動く。
                        // docs/melody.md 6.17) は、高さが違っても刻む前の 1 音にまとめる (旋律の線は刻む前の音で数える)
                        let cont = chop
                            && vel.is_some_and(|v| crate::compose::melody::REPEAT_VEL.contains(&v));
                        let joined = out.last().is_some_and(|l| {
                            let gap = b - (l.beat + l.dur);
                            (cont && gap.abs() < 1e-9)
                                || (l.midi == midi
                                    && (tied
                                        || (chop && gap.abs() < 1e-9)
                                        || (holed && gap > -1e-9 && gap < 1.0 - 1e-9)))
                        });
                        if joined {
                            let l = out.last_mut().unwrap();
                            // 休符をまたいでまとめたときは休符の分も伸ばす
                            l.dur = b + dur - l.beat;
                        } else {
                            out.push(Ev {
                                beat: b,
                                dur: *dur,
                                midi,
                                mask,
                            });
                        }
                        tied = *tie;
                        b += dur;
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    out
}

/// トラックの和音 (2 音以上のトークン) を発音の拍と音高 (昇順) で展開する。ハモリ・ロールの clip と
/// オートメーションは除く。コードのパートの和音の並べ方 (トップノートの跳躍・各声部の移動) の計測用
pub fn chord_voicings(s: &Draft, track: &str) -> Vec<(f64, Vec<i32>)> {
    chord_hits(s, track)
        .into_iter()
        .map(|(b, _, v)| (b, v))
        .collect()
}

/// [`chord_voicings`] に音符の長さを付けたもの (発音の拍, 長さ, 音高の昇順)
pub fn chord_hits(s: &Draft, track: &str) -> Vec<(f64, f64, Vec<i32>)> {
    let cx = Ctx::new(s);
    let Some(t) = s.tracks.iter().find(|t| t.name == track) else {
        return vec![];
    };
    let mut out = vec![];
    for p in t.clips.iter().filter(|p| {
        p.param.is_none()
            && !is_harm(&p.clip)
            && !is_roll(&p.clip)
            && !is_under(&p.clip)
            && !is_spread(&p.clip)
    }) {
        let clip = &s.clips[&p.clip];
        let Some(seq) = &clip.notes else { continue };
        let at = cx.bar_start[p.at.bar as usize - 1] + p.at.beat - 1.0;
        let tf = Transform {
            transpose: p.transpose,
            octave: p.octave,
            follow: p.follow,
        };
        for k in 0..p.loops {
            let mut b = at + k as f64 * clip.body_len() - clip.pickup;
            for tok in &seq.0 {
                match tok {
                    Token::Bar => {}
                    Token::Rest { dur } => b += dur,
                    Token::Note { pitches, dur, .. } => {
                        if pitches.len() > 1 {
                            let (root, scale) = cx.key(b + p.ahead);
                            let mut v: Vec<i32> = pitches
                                .iter()
                                .map(|&pt| {
                                    degree_to_midi(pt, root, scale, cx.chord(b + p.ahead), tf)
                                })
                                .collect();
                            v.sort();
                            out.push((b, *dur, v));
                        }
                        b += dur;
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// キック (逆再生を除く) の拍位置 (曲頭から、昇順・重複なし)。DJ の拍ずれの検証用
pub fn kick_beats(s: &impl super::Song) -> Vec<f64> {
    use crate::{score::Instrument, synth::DrumKind};
    let s = &*s.draft();
    let mut v: Vec<f64> = s
        .tracks
        .iter()
        // ギャップのフィルのキック (`gap_kick`、form.rs) は数えない (曲の勢いの指標を変えない)
        .filter(|t| {
            matches!(&t.inst, Instrument::Drum(d) if d.kind == DrumKind::Kick && !d.reverse)
                && !t.name.starts_with("gap_")
        })
        .flat_map(|t| expand(s, &t.name).into_iter().map(|e| e.beat))
        .collect();
    v.sort_by(f64::total_cmp);
    v.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    v
}

/// 発音数 (和音は 1 つと数える)
fn onsets(s: &Draft, track: &crate::score::Track, cx: &Ctx, counts: &mut [usize]) {
    for p in track.clips.iter().filter(|p| {
        !is_harm(&p.clip) && !is_roll(&p.clip) && !is_under(&p.clip) && !is_spread(&p.clip)
    }) {
        let clip = &s.clips[&p.clip];
        let Some(seq) = &clip.notes else { continue };
        let at = cx.bar_start[p.at.bar as usize - 1] + p.at.beat - 1.0;
        for k in 0..p.loops {
            let mut b = at + k as f64 * clip.body_len() - clip.pickup;
            for tok in &seq.0 {
                match tok {
                    Token::Note { dur, .. } => {
                        if b >= 0.0 {
                            let bar = cx.bar_of(b);
                            if bar < counts.len() {
                                counts[bar] += 1;
                            }
                        }
                        b += dur;
                    }
                    Token::Rest { dur } => b += dur,
                    Token::Bar => {}
                }
            }
        }
    }
}

pub fn analyze(s: &Draft) -> MelodyStats {
    let cx = Ctx::new(s);
    let mut st = MelodyStats {
        lowest: i32::MAX,
        highest: i32::MIN,
        ..Default::default()
    };
    let (mut strong, mut strong_ct, mut strong_stable) = (0, 0, 0);
    let (mut pairs, mut same) = (0, 0);
    let (mut leaps, mut recovered) = (0, 0);
    let mut rhythms: BTreeMap<(String, usize), Vec<i32>> = BTreeMap::new();
    let mut iv = [0usize; 5];
    let (mut semi, mut aug) = (0, 0);
    let (mut in_runs, mut climax, mut phrases) = (0, 0.0, 0);
    let mut durs = std::collections::BTreeSet::new();
    for &name in MELODY_TRACKS {
        let ev = expand(s, name);
        let mut run = 1;
        // 同じ向きの順次進行の連続 (音程数, 向き)
        let mut scale = (0usize, 0i32);
        let mut end_scale = |scale: &mut (usize, i32), st: &mut MelodyStats| {
            st.max_scale_run = st.max_scale_run.max(scale.0);
            if scale.0 >= 4 {
                in_runs += scale.0;
            }
            *scale = (0, 0);
        };
        for sec in &s.sections {
            let (b0, b1) = (
                cx.bar_start[sec.at as usize - 1],
                cx.bar_start[(sec.at + sec.bars) as usize - 1],
            );
            let ms = ev
                .iter()
                .filter(|e| e.beat >= b0 && e.beat < b1)
                .map(|e| e.midi);
            if let (Some(lo), Some(hi)) = (ms.clone().min(), ms.max()) {
                st.section_range = st.section_range.max(hi - lo);
            }
            // ドロップ (サビ・主題) の 8 小節ごとの最高音 (最初に現れた位置) の位置
            let mut w0 = b0;
            while w0 < b1 && sec.kind == SectionKind::Drop {
                let w1 = (w0 + 32.0).min(b1);
                let w: Vec<&Ev> = ev.iter().filter(|e| e.beat >= w0 && e.beat < w1).collect();
                if w.len() >= 8 {
                    let top = w.iter().map(|e| e.midi).max().unwrap();
                    let at = w.iter().find(|e| e.midi == top).unwrap().beat;
                    climax += (at - w0) / (w1 - w0);
                    phrases += 1;
                }
                w0 = w1;
            }
        }
        for (i, e) in ev.iter().enumerate() {
            durs.insert((e.dur * 4.0).round() as i32);
            st.notes += 1;
            st.lowest = st.lowest.min(e.midi);
            st.highest = st.highest.max(e.midi);
            let bar = cx.bar_of(e.beat);
            let in_bar = e.beat - cx.bar_start[bar];
            if (in_bar - in_bar.round()).abs() < 1e-6 && (in_bar.round() as i32) % 2 == 0 {
                strong += 1;
                let pc = e.midi.rem_euclid(12);
                if e.mask >> pc & 1 == 1 {
                    strong_ct += 1;
                    strong_stable += 1;
                } else if ![1, 11].iter().any(|d| e.mask >> ((pc + d) % 12) & 1 == 1) {
                    strong_stable += 1;
                }
            }
            rhythms
                .entry((name.to_string(), bar))
                .or_default()
                .push((in_bar * 4.0).round() as i32);
            if i > 0 {
                let p = ev[i - 1];
                // 休符を挟んだ (フレーズの切れ目) 音どうしは比べない
                if e.beat - (p.beat + p.dur) <= 1.0 {
                    pairs += 1;
                    if e.midi == p.midi {
                        same += 1;
                        run += 1;
                    } else {
                        run = 1;
                    }
                    st.max_same_run = st.max_same_run.max(run);
                    let a = e.midi - p.midi;
                    let (tonic, sc) = cx.key(e.beat);
                    let out =
                        |m: i32| !(0..7).any(|d| (sc.semis(d) + tonic - m).rem_euclid(12) == 0);
                    semi += (a.abs() == 1) as usize;
                    aug +=
                        (a.abs() == 6 || (a.abs() == 3 && (out(e.midi) || out(p.midi)))) as usize;
                    iv[match a.abs() {
                        0 => 0,
                        1..=2 => 1,
                        3..=4 => 2,
                        5..=7 => 3,
                        _ => 4,
                    }] += 1;
                    if (1..=2).contains(&a.abs()) {
                        if scale.1 != a.signum() {
                            end_scale(&mut scale, &mut st);
                        }
                        scale = (scale.0 + 1, a.signum());
                    } else {
                        end_scale(&mut scale, &mut st);
                    }
                    if a.abs() >= 7
                        && let Some(n) = ev.get(i + 1)
                        && n.beat - (e.beat + e.dur) <= 1.0
                    {
                        leaps += 1;
                        let b = n.midi - e.midi;
                        if b != 0 && b.signum() != a.signum() {
                            recovered += 1;
                        }
                    }
                } else {
                    run = 1;
                    end_scale(&mut scale, &mut st);
                }
            }
        }
        end_scale(&mut scale, &mut st);
    }
    let ratio = |a: usize, b: usize| if b == 0 { 1.0 } else { a as f64 / b as f64 };
    st.intervals = iv.map(|x| ratio(x, pairs));
    st.semitone = ratio(semi, pairs);
    st.augmented = ratio(aug, pairs);
    st.scale_run_ratio = ratio(in_runs, pairs);
    st.dur_kinds = durs.len();
    st.climax_pos = if phrases == 0 {
        0.0
    } else {
        climax / phrases as f64
    };
    st.strong_chord_tone = ratio(strong_ct, strong);
    st.strong_stable = ratio(strong_stable, strong);
    st.same_pitch_ratio = ratio(same, pairs);
    st.leap_recovery = ratio(recovered, leaps);
    let mut freq: BTreeMap<&Vec<i32>, usize> = BTreeMap::new();
    for r in rhythms.values() {
        *freq.entry(r).or_default() += 1;
    }
    st.distinct_rhythms = freq.len();
    st.top_rhythm_share = ratio(freq.values().copied().max().unwrap_or(0), rhythms.len());
    if st.notes == 0 {
        st.lowest = 0;
        st.highest = 0;
    }
    let (mut units, mut with_pickup, mut entries, mut entries_pickup) = (0, 0, 0, 0);
    let (mut phrases4, mut phrases4_pickup) = (0, 0);
    let (mut inner, mut inner_pickup) = (0, 0);
    let (mut mains, mut mains_pickup) = (0, 0);
    for t in s
        .tracks
        .iter()
        .filter(|t| MELODY_TRACKS.contains(&t.name.as_str()))
    {
        for p in t.clips.iter().filter(|p| {
            p.param.is_none()
                && !is_harm(&p.clip)
                && !is_roll(&p.clip)
                && !is_under(&p.clip)
                && !is_spread(&p.clip)
        }) {
            let clip = &s.clips[&p.clip];
            if clip.notes.is_none() {
                continue;
            }
            let entry = p.at.beat == 1.0 && s.sections.iter().any(|sec| sec.at == p.at.bar);
            units += p.loops as usize;
            entries += entry as usize;
            let head4 = p.at.beat == 1.0 && (p.at.bar - 1) % 4 == 0;
            phrases4 += head4 as usize;
            phrases4_pickup += (head4 && clip.pickup > 0.0) as usize;
            let main = p.at.beat == 1.0
                && s.sections
                    .iter()
                    .any(|sec| sec.at == p.at.bar && sec.kind == SectionKind::Drop);
            mains += main as usize;
            mains_pickup += (main && clip.pickup > 0.0) as usize;
            inner += (head4 && !entry) as usize;
            inner_pickup += (head4 && !entry && clip.pickup > 0.0) as usize;
            if clip.pickup > 0.0 {
                with_pickup += 1;
                st.pickup_off_downbeat += (p.at.beat != 1.0) as usize;
                entries_pickup += entry as usize;
                st.pickup_lens[match (clip.pickup * 4.0).round() as i32 {
                    ..=2 => 0,
                    3..=4 => 1,
                    5..=6 => 2,
                    7..=8 => 3,
                    _ => 4,
                }] += 1;
            }
        }
    }
    st.pickup_ratio = ratio(phrases4_pickup, phrases4);
    st.pickup_motif_ratio = ratio(with_pickup, units);
    st.entry_pickup_ratio = ratio(entries_pickup, entries);
    st.inner_pickup_ratio = ratio(inner_pickup, inner);
    st.main_entry_pickup_ratio = ratio(mains_pickup, mains);
    st.pickup_count = with_pickup;
    let mut counts = vec![0usize; s.bars as usize];
    for t in &s.tracks {
        onsets(s, t, &cx, &mut counts);
    }
    st.density = s
        .sections
        .iter()
        .map(|sec| {
            let from = sec.at as usize - 1;
            let n: usize = counts[from..from + sec.bars as usize].iter().sum();
            (sec.kind, sec.name.clone(), n as f64 / sec.bars as f64)
        })
        .collect();
    st
}

/// メロディの最高音と編曲の厚みの対応
#[derive(Debug, Clone, Default)]
pub struct Climax {
    /// ドロップごとの (最高音の MIDI, 最高音の小節 (1 始まり), 鳴っているトラック数の小節平均,
    /// 最高音を含む 8 小節ブロックのトラック数の平均 / ドロップ全体の平均)
    pub drops: Vec<(i32, usize, f64, f64)>,
    /// 最後のドロップの最高音が曲全体のメロディの最高音か
    pub last_highest: bool,
    /// 最後のドロップの厚み (トラック数の平均) が他のドロップ以上か
    pub last_thickest: bool,
}

impl Climax {
    /// 最高音のブロックの厚みの比の平均
    pub fn block_ratio(&self) -> f64 {
        self.drops.iter().map(|d| d.3).sum::<f64>() / self.drops.len().max(1) as f64
    }
}

/// ドロップ (`kind: drop`) ごとにメロディの最高音の位置と、その小節を含む 8 小節ブロックの厚み
/// (音が鳴っているトラックの数。音量 0 のトラックとメロディ自身は除く) を比べる
pub fn climax(s: &Draft) -> Climax {
    use crate::score::SectionKind;
    let cx = Ctx::new(s);
    let nb = s.bars as usize;
    let mut layers = vec![0usize; nb];
    for t in &s.tracks {
        if t.volume <= 0.0 || MELODY_TRACKS.contains(&t.name.as_str()) {
            continue;
        }
        let mut on = vec![false; nb];
        for e in expand(s, &t.name) {
            let a = cx.bar_of(e.beat.max(0.0)).min(nb - 1);
            let b = cx.bar_of((e.beat + e.dur - 1e-3).max(0.0)).min(nb - 1);
            for x in &mut on[a..=b] {
                *x = true;
            }
        }
        for (l, o) in layers.iter_mut().zip(on) {
            *l += o as usize;
        }
    }
    let mut mel: Vec<Ev> = vec![];
    for &name in MELODY_TRACKS {
        mel.extend(expand(s, name));
    }
    let top = mel.iter().map(|e| e.midi).max().unwrap_or(0);
    let mut r = Climax::default();
    for sec in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
        let (from, to) = (sec.at as usize - 1, (sec.at + sec.bars) as usize - 1);
        let Some(peak) = mel
            .iter()
            .filter(|e| (from..to).contains(&cx.bar_of(e.beat)))
            .max_by_key(|e| (e.midi, -(e.beat * 4.0) as i64))
        else {
            continue;
        };
        let bar = cx.bar_of(peak.beat);
        let mean = |a: usize, b: usize| layers[a..b].iter().sum::<usize>() as f64 / (b - a) as f64;
        let blk = from + (bar - from) / 8 * 8;
        let all = mean(from, to);
        r.drops.push((
            peak.midi,
            bar + 1,
            all,
            mean(blk, (blk + 8).min(to)) / all.max(1e-9),
        ));
    }
    if let Some((last, rest)) = r.drops.split_last() {
        r.last_highest = last.0 >= top;
        r.last_thickest = rest.iter().all(|d| last.2 >= d.2);
    }
    r
}

/// 和音の衝突の計測結果
#[derive(Debug, Clone, Copy, Default)]
pub struct Clashes {
    /// 2 音以上の持続音が同時に鳴っている 16 分の数 (全体 / 彩りの和音・転調の準備の小節)
    pub steps: usize,
    pub colored_steps: usize,
    /// そのうち、半音 (短 2 度・長 7 度・短 9 度) でぶつかる組があり、少なくとも一方がコードトーンでない 16 分の数
    pub clashes: usize,
    pub colored_clashes: usize,
}

impl Clashes {
    pub fn rate(&self) -> f64 {
        self.clashes as f64 / self.steps.max(1) as f64
    }
    pub fn colored_rate(&self) -> f64 {
        self.colored_clashes as f64 / self.colored_steps.max(1) as f64
    }
}

/// 同時に鳴る音どうしの半音の衝突を数える (シンセのトラック全部。8 分より長い音だけを見て、
/// メロディの経過音のような短い非和声音は除く)。コード構成音どうしの半音 (maj7 の 7 度と根音など) は数えない。
/// 「彩りの小節」は、臨時記号付きの度数か、dom7 / dim / dim7 / aug / sus / 6 の品質のコードを含む小節
pub fn clashes(s: &Draft) -> Clashes {
    use crate::score::{Instrument, Quality};
    let cx = Ctx::new(s);
    let mut colored = vec![false; s.bars as usize];
    for prog in &s.chords {
        for (bi, bar) in prog.prog.0.iter().enumerate() {
            colored[(prog.at - 1) as usize + bi] = bar.iter().any(|c| {
                c.acc != 0
                    || matches!(
                        c.quality,
                        Some(
                            Quality::Dom7
                                | Quality::Dim
                                | Quality::Dim7
                                | Quality::Aug
                                | Quality::Sus2
                                | Quality::Sus4
                                | Quality::Sixth
                                | Quality::MinSixth
                                | Quality::Dom7Sus4
                        )
                    )
            });
        }
    }
    let mut ev: Vec<(Ev, usize)> = vec![];
    for (ti, t) in s.tracks.iter().enumerate() {
        // pulse2 (チップチューン) はリードの 3 ステップ遅れのエコーを含むので除く (ディレイと同じで、重なりは意図したもの)
        let pitched = match &t.inst {
            Instrument::Synth(_) => true,
            Instrument::Plugin(x) => x.kind.name() == "piano",
            Instrument::Drum(_) => false,
        };
        if pitched && t.volume > 0.0 && t.name != "pulse2" {
            ev.extend(
                expand(s, &t.name)
                    .into_iter()
                    .chain(expand_harm(s, &t.name))
                    .chain(expand_roll(s, &t.name))
                    .filter(|e| e.dur > 0.5)
                    .map(|e| (e, ti)),
            );
        }
    }
    let total = cx.bar_start[s.bars as usize];
    let steps = (total * 4.0).round() as usize;
    let mut on: Vec<Vec<(i32, bool, usize)>> = vec![vec![]; steps];
    for (e, ti) in &ev {
        let a = (e.beat * 4.0).round().max(0.0) as usize;
        let b = (((e.beat + e.dur) * 4.0).round() as usize).min(steps);
        for x in &mut on[a.min(steps)..b] {
            x.push((e.midi, e.mask >> e.midi.rem_euclid(12) & 1 == 1, *ti));
        }
    }
    let mut r = Clashes::default();
    for (i, notes) in on.iter().enumerate() {
        if notes.len() < 2 {
            continue;
        }
        let bar = cx.bar_of(i as f64 / 4.0).min(s.bars as usize - 1);
        let hit = notes.iter().enumerate().any(|(j, a)| {
            notes[j + 1..].iter().any(|b| {
                let ic = (a.0 - b.0).rem_euclid(12);
                (ic == 1 || ic == 11) && !(a.1 && b.1)
            })
        });
        if hit && std::env::var("CLASH_DEBUG").is_ok() {
            let names: Vec<String> = notes
                .iter()
                .map(|n| {
                    format!(
                        "{}:{}{}",
                        s.tracks[n.2].name,
                        n.0,
                        if n.1 { "" } else { "*" }
                    )
                })
                .collect();
            eprintln!("bar {} step {}: {}", bar + 1, i % 16, names.join(" "));
        }
        r.steps += 1;
        r.clashes += hit as usize;
        if colored[bar] {
            r.colored_steps += 1;
            r.colored_clashes += hit as usize;
        }
    }
    r
}

/// シードどうしの違いを比べるための指紋: (小節内の 16 分位置, 直前の音からの音程) の列。主旋律 (lead) の無い曲
/// (rawstyle のクライマックスなし) はアンチクライマックスの主役のスクリーチで
pub fn signature(s: &Draft) -> Vec<(i32, i32)> {
    let mut ev = expand(s, "lead");
    if ev.is_empty() {
        ev = expand(s, "screech");
    }
    ev.windows(2)
        .map(|w| {
            let in_bar = w[1].beat.rem_euclid(4.0);
            ((in_bar * 4.0).round() as i32, w[1].midi - w[0].midi)
        })
        .collect()
}

/// メロディの非和声音の分類 (音の数)。発音時点のコードで判定し、前後の音とは休符 (8 分を超える隙間) を
/// 挟まないときだけ繋がっているとみなす
#[derive(Debug, Clone, Copy, Default)]
pub struct Nct {
    /// コードトーン
    pub chord_tone: usize,
    /// 経過音: 前後と同じ向きの順次 (1〜2 半音) で繋がり、弱拍・1 拍以下で、次の音がコードトーン
    pub passing: usize,
    /// 強拍か 1 拍を超える経過音 (順次では繋がっているが目立つ)
    pub accented_passing: usize,
    /// 刺繍音: 順次で離れて同じ音へ戻る
    pub neighbor: usize,
    /// 倚音: 跳躍 (かフレーズの頭) で入り、順次でコードトーンへ解決する
    pub appoggiatura: usize,
    /// 掛留: 前の音 (前のコードのコードトーン) と同じ高さのまま次のコードに入り、順次で解決する
    pub suspension: usize,
    /// 先取音: 短い弱拍の音で、次のコードトーンと同じ高さ
    pub anticipation: usize,
    /// 逸音: 順次で入り、反対向きの跳躍でコードトーンへ離れる
    pub escape: usize,
    /// テンション: 上のどれでもないが、そのときのコードの構成音と半音でぶつからない音 (9・11・13 度など。
    /// メロディの動きの型 `melody::Motion` が意図して置く。docs/melody.md 6.16)
    pub tension: usize,
    /// 説明できない非和声音 (跳躍で入って跳躍で出る、解決しない、フレーズの終わりの非和声音など)
    pub floating: usize,
    /// コードトーンとして鳴り始め、1 拍以上伸びたまま次のコードの構成音と半音でぶつかる音
    pub held_clash: usize,
    /// 同じ向きの 5 半音以上の跳躍が 2 回続いた箇所
    pub leap_chain: usize,
}

impl Nct {
    pub fn total(&self) -> usize {
        self.chord_tone
            + self.passing
            + self.accented_passing
            + self.neighbor
            + self.appoggiatura
            + self.suspension
            + self.anticipation
            + self.escape
            + self.tension
            + self.floating
    }
    pub fn add(&mut self, o: &Nct) {
        self.chord_tone += o.chord_tone;
        self.passing += o.passing;
        self.accented_passing += o.accented_passing;
        self.neighbor += o.neighbor;
        self.appoggiatura += o.appoggiatura;
        self.suspension += o.suspension;
        self.anticipation += o.anticipation;
        self.escape += o.escape;
        self.tension += o.tension;
        self.floating += o.floating;
        self.held_clash += o.held_clash;
        self.leap_chain += o.leap_chain;
    }
}

/// 非和声音の種類 (分類の結果)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NctKind {
    ChordTone,
    Passing,
    AccentedPassing,
    Neighbor,
    Appoggiatura,
    Suspension,
    Anticipation,
    Escape,
    Tension,
    Floating,
}

fn is_ct(e: &Ev) -> bool {
    e.mask >> e.midi.rem_euclid(12) & 1 == 1
}

/// 1 本のメロディ (時刻順) の i 番目の音を分類する。経過音などで説明できない非和声音のうち、
/// 構成音と半音でぶつからない音はテンションとする
pub fn classify(ev: &[Ev], i: usize) -> NctKind {
    match classify_motion(ev, i) {
        NctKind::Floating => {
            let e = &ev[i];
            let pc = e.midi.rem_euclid(12);
            if [1, 11].iter().any(|d| e.mask >> ((pc + d) % 12) & 1 == 1) {
                NctKind::Floating
            } else {
                NctKind::Tension
            }
        }
        k => k,
    }
}

/// 前後の音の動きによる分類 ([`classify`])
fn classify_motion(ev: &[Ev], i: usize) -> NctKind {
    let e = &ev[i];
    if is_ct(e) {
        return NctKind::ChordTone;
    }
    // 間が 8 分まで。3 連の格子 (euphoric のクライマックス。grid.rs) の音は 3 連の 4 分 (2/3 拍) まで: 8 分の格子の「8 分の休み」が
    // 3 連の格子に移ると 2/3 拍になる (16 分の格子の音どうしの間は 0.25 の倍数なので、ほかの曲の分類は変わらない)
    let joined = |a: &Ev, b: &Ev| {
        let off = |t: f64| ((t * 4.0).round() - t * 4.0).abs() > 1e-6;
        let gap = b.beat - (a.beat + a.dur);
        gap <= 0.5 + 1e-9 || ((off(a.beat) || off(b.beat)) && gap <= 2.0 / 3.0 + 1e-9)
    };
    let p = i.checked_sub(1).map(|k| &ev[k]).filter(|p| joined(p, e));
    let n = ev.get(i + 1).filter(|n| joined(e, n));
    let step = |a: i32, b: i32| (1..=2).contains(&(a - b).abs());
    let in_bar = e.beat.rem_euclid(4.0);
    let strong = (in_bar - in_bar.round()).abs() < 1e-6 && (in_bar.round() as i32) % 2 == 0;
    // 弱拍の短い音 (8 分以下。構成音と半音でぶつからない音は付点 8 分まで) は、前後と 2 度で繋がっていれば前後が
    // コードトーンでなくても経過音・刺繍音 (コードに縛らない経過音。docs/melody.md 6.21、melody::tidy と同じ決まり)
    let pc = e.midi.rem_euclid(12);
    let rub = [1, 11].iter().any(|d| e.mask >> ((pc + d) % 12) & 1 == 1);
    let free = !strong && (e.dur <= 0.5 + 1e-9 || (e.dur <= 0.75 + 1e-9 && !rub));
    match (p, n) {
        (Some(p), Some(n)) if step(p.midi, e.midi) && step(e.midi, n.midi) => {
            if (e.midi - p.midi).signum() == (n.midi - e.midi).signum() {
                if !free && !is_ct(n) && !(i + 2 < ev.len() && is_ct(&ev[i + 2])) {
                    NctKind::Floating
                } else if strong || e.dur > 1.0 {
                    NctKind::AccentedPassing
                } else {
                    NctKind::Passing
                }
            } else if free || p.midi == n.midi || is_ct(n) {
                NctKind::Neighbor
            } else {
                NctKind::Floating
            }
        }
        (Some(p), Some(n)) if p.midi == e.midi && step(e.midi, n.midi) && is_ct(n) => {
            NctKind::Suspension
        }
        (_, Some(n)) if n.midi == e.midi && is_ct(n) && e.dur <= 0.5 && !strong => {
            NctKind::Anticipation
        }
        (Some(p), Some(n)) if step(p.midi, e.midi) && is_ct(n) && !step(e.midi, n.midi) => {
            if (e.midi - p.midi).signum() != (n.midi - e.midi).signum() {
                NctKind::Escape
            } else {
                NctKind::Floating
            }
        }
        (_, Some(n)) if step(e.midi, n.midi) && is_ct(n) => NctKind::Appoggiatura,
        _ => NctKind::Floating,
    }
}

/// キメ・最高潮の 7 度・9 度 (docs/melody.md 6.22) の数。主旋律 (`lead`) のドロップのセクションの 8 小節ごとに数える。
/// 7 度・9 度は、発音時点のコードの根音から 2・10・11 半音 (コードの 7 度の構成音を含む)。短調系の曲では構成音でない
/// 11 度・13 度 (5・9 半音) も含める
#[derive(Debug, Default, Clone)]
pub struct PeakTones {
    /// 8 小節ごとの最高音 (頂点) の数と、そのうち 7 度・9 度
    pub tops: usize,
    pub top_ext: usize,
    /// 1・3 拍目の頭の付点 4 分以上の音 (キメ。頂点を除く) の数と、そのうち 7 度・9 度
    pub kimes: usize,
    pub kime_ext: usize,
    /// 7 度・9 度のうち、次の音 (8 分以内に続く) が 1〜2 半音下か同じ高さのコードトーン (解決した)
    pub resolved: usize,
    /// 7 度・9 度のうち、鳴っている間に (コードトーンでないまま) 構成音と半音でぶつかる音
    pub rubs: usize,
    /// 1・3 拍目の頭の音の数と、そのうちコードトーン
    pub strong: usize,
    pub strong_ct: usize,
    /// 7 度・9 度の (小節, 小節内の拍 (1 始まり), 根音からの半音, 頂点か)。聴きどころを選ぶ用
    pub at: Vec<(usize, f64, i32, bool)>,
}

pub fn peak_tones(s: &Draft) -> PeakTones {
    let cx = Ctx::new(s);
    let ev = expand(s, "lead");
    let mut r = PeakTones::default();
    // 時刻 t のコードの (根音のピッチクラス, 構成音の集合)
    let chord = |t: f64| {
        cx.chord(t).map(|c| {
            let (root, scale) = cx.key(t);
            let croot = root + scale.semis(c.root_step) + c.acc;
            let mask = c.tones[..c.len]
                .iter()
                .fold(0u16, |m, &x| m | 1 << (croot + x).rem_euclid(12));
            (croot, mask)
        })
    };
    for sec in s.sections.iter().filter(|x| x.kind == SectionKind::Drop) {
        for ph in 0..sec.bars.div_ceil(8) {
            let b0 = (sec.at + 8 * ph) as usize;
            let b1 = (b0 + 8).min((sec.at + sec.bars) as usize);
            let (t0, t1) = (cx.bar_start[b0 - 1], cx.bar_start[b1 - 1]);
            let idx: Vec<usize> = (0..ev.len())
                .filter(|&i| ev[i].beat >= t0 - 1e-9 && ev[i].beat < t1 - 1e-9)
                .collect();
            let top = idx.iter().copied().max_by(|&a, &b| {
                ev[a]
                    .midi
                    .cmp(&ev[b].midi)
                    .then(ev[b].beat.total_cmp(&ev[a].beat))
            });
            for &i in &idx {
                let e = &ev[i];
                let bar = cx.bar_of(e.beat);
                let in_bar = e.beat - cx.bar_start[bar];
                let strong =
                    (in_bar - in_bar.round()).abs() < 1e-6 && in_bar.round() as i32 % 2 == 0;
                if strong {
                    r.strong += 1;
                    r.strong_ct += is_ct(e) as usize;
                }
                let is_top = Some(i) == top;
                let rel = chord(e.beat).map_or(0, |(root, _)| (e.midi - root).rem_euclid(12));
                // 短調系の曲では 11 度・13 度 (構成音でないもの) も数える (docs/melody.md 6.22)
                let minor = cx.key(e.beat).1.semis(2) == 3;
                let ext =
                    matches!(rel, 2 | 10 | 11) || (minor && matches!(rel, 5 | 9) && !is_ct(e));
                let next = ev
                    .get(i + 1)
                    .filter(|n| n.beat - (e.beat + e.dur) <= 0.5 + 1e-9);
                // 長い音を割って 2 度下へ解決した 7 度・9 度 (倚音) は、割る前の長さで数える
                let dur = match next {
                    Some(n)
                        if ext
                            && (n.beat - (e.beat + e.dur)).abs() < 1e-9
                            && (1..=2).contains(&(e.midi - n.midi)) =>
                    {
                        e.dur + n.dur
                    }
                    _ => e.dur,
                };
                if !is_top && !(strong && dur >= 1.5 - 1e-9) {
                    continue;
                }
                if is_top {
                    r.tops += 1;
                    r.top_ext += ext as usize;
                } else {
                    r.kimes += 1;
                    r.kime_ext += ext as usize;
                }
                if !ext {
                    continue;
                }
                r.at.push((bar + 1, in_bar + 1.0, rel, is_top));
                let next = ev
                    .get(i + 1)
                    .filter(|n| n.beat - (e.beat + e.dur) <= 0.5 + 1e-9);
                r.resolved +=
                    next.is_some_and(|n| is_ct(n) && (0..=2).contains(&(e.midi - n.midi))) as usize;
                let pc = e.midi.rem_euclid(12);
                let mut t = e.beat;
                while t < e.beat + e.dur - 1e-9 {
                    if let Some((_, m)) = chord(t)
                        && m >> pc & 1 == 0
                        && [1, 11].iter().any(|d| m >> ((pc + d) % 12) & 1 == 1)
                    {
                        r.rubs += 1;
                        break;
                    }
                    t += 0.25;
                }
            }
        }
    }
    r
}

/// メロディのトラック (lead / vox / keys) の非和声音を分類して数える
pub fn nct(s: &Draft) -> Nct {
    let mut r = Nct::default();
    let cx = Ctx::new(s);
    for &name in MELODY_TRACKS {
        let ev = expand(s, name);
        for i in 0..ev.len() {
            match classify(&ev, i) {
                NctKind::ChordTone => r.chord_tone += 1,
                NctKind::Passing => r.passing += 1,
                NctKind::AccentedPassing => r.accented_passing += 1,
                NctKind::Neighbor => r.neighbor += 1,
                NctKind::Appoggiatura => r.appoggiatura += 1,
                NctKind::Suspension => r.suspension += 1,
                NctKind::Anticipation => r.anticipation += 1,
                NctKind::Escape => r.escape += 1,
                NctKind::Tension => r.tension += 1,
                NctKind::Floating => r.floating += 1,
            }
            let e = &ev[i];
            // 伸ばしている間に変わったコードとの半音の衝突
            if is_ct(e) && e.dur >= 1.0 {
                let mut t = e.beat + 0.25;
                while t < e.beat + e.dur - 1e-9 {
                    if let Some(c) = cx.chord(t) {
                        let (root, scale) = cx.key(t);
                        let croot = root + scale.semis(c.root_step) + c.acc;
                        let mask = c.tones[..c.len]
                            .iter()
                            .fold(0u16, |m, &x| m | 1 << (croot + x).rem_euclid(12));
                        let pc = e.midi.rem_euclid(12);
                        if mask >> pc & 1 == 0
                            && [1, 11].iter().any(|d| mask >> ((pc + d) % 12) & 1 == 1)
                        {
                            r.held_clash += 1;
                            break;
                        }
                    }
                    t += 0.25;
                }
            }
            if i >= 2 {
                let (a, b) = (ev[i - 1].midi - ev[i - 2].midi, e.midi - ev[i - 1].midi);
                let joined = e.beat - (ev[i - 1].beat + ev[i - 1].dur) <= 0.5
                    && ev[i - 1].beat - (ev[i - 2].beat + ev[i - 2].dur) <= 0.5;
                if joined && a.abs() >= 5 && b.abs() >= 5 && a.signum() == b.signum() {
                    r.leap_chain += 1;
                }
            }
        }
    }
    r
}

/// 旋律として聞こえるトラック (度数で書いた主旋律と、その重ね・エコー・3 度下のハーモニー)。
/// ハモリ (`harm*`) はリードのトラックに置くので [`scale_outs`] が別に数える
pub const LINE_TRACKS: &[&str] = &[
    "lead", "riff", "lead_alt", "lead2", "keys", "keys_pno", "vox", "pulse2", "sax",
];

/// メロディのスケール外の音が鳴ったときのコードの種類 (docs/melody.md 6.6)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutKind {
    /// 減三和音を含むコード (dim / dim7 / m7b5)
    Dim,
    /// sus2 / sus4 / 7sus4
    Sus,
    /// 転調の 8 小節前から転調までのスケール外の音を含むコード (新しいキーの V7・一時転調の hint・ii-V など)
    Modulation,
    /// 短調系の V の長三和音・属七 (和声的短音階の導音)
    MajorV,
    /// セカンダリードミナント (臨時記号の無い V 以外の根音の上の長三和音・属七)
    Secondary,
    /// 借用和音・変化和音 (bVI・bVII・iv・V+ など)
    Borrowed,
    /// スケールの中だけのコードの上の半音の経過音・刺繍音など
    Diatonic,
}

/// メロディのスケール外の 1 音
#[derive(Debug, Clone, Copy)]
pub struct OutNote<'a> {
    pub track: &'a str,
    pub beat: f64,
    pub midi: i32,
    pub kind: OutKind,
    /// その時点のコードの構成音か
    pub chord_tone: bool,
}

/// `tracks` (旋律系は [`LINE_TRACKS`]。`lead` を含めばハモリも) の音のうち、その時点のキーのスケールに無い音を数える。
/// 戻り値は (スケール外の音, 全音数, 転調の直前の小節で新しいキーのスケールで書いた音の数)。転調の直前の
/// 1 小節の音は、旧キーか新しいキーのどちらかのスケールにあればスケール内とみなす (転調先へのアウフタクト)
pub fn scale_outs<'a>(s: &Draft, tracks: &[&'a str]) -> (Vec<OutNote<'a>>, usize, usize) {
    let harm = tracks
        .contains(&"lead")
        .then(|| ("harm", expand_harm(s, "lead")));
    let tracks = tracks
        .iter()
        .map(|&t| (t, expand(s, t)))
        .chain(harm)
        .chain(tracks.iter().map(|&t| ("roll", expand_roll(s, t))));
    outs_of(s, tracks)
}

/// `follow: chord` で置いた配置のあるトラック (コードの構成音を鳴らす伴奏)。旋律系のトラック ([`LINE_TRACKS`])・
/// ベースは除く (`scale_report` で対象を決める)
pub fn chord_follow_tracks(s: &Draft) -> Vec<&str> {
    s.tracks
        .iter()
        .filter(|t| {
            !LINE_TRACKS.contains(&t.name.as_str()) && !["bass", "sub"].contains(&t.name.as_str())
        })
        .filter(|t| {
            t.clips.iter().any(|p| {
                p.param.is_none()
                    && matches!(
                        p.follow,
                        Follow::Chord | Follow::ChordScale | Follow::ChordNear
                    )
            })
        })
        .map(|t| t.name.as_str())
        .collect()
}

/// 伴奏の `follow: chord` の単音 ([`expand_chord_mono`]) のうち、その時点のキーのスケールに無い音
/// ([`scale_outs`] と同じ数え方)
pub fn chord_mono_outs<'a>(s: &Draft, tracks: &[&'a str]) -> (Vec<OutNote<'a>>, usize, usize) {
    outs_of(s, tracks.iter().map(|&t| (t, expand_chord_mono(s, t))))
}

fn outs_of<'a>(
    s: &Draft,
    tracks: impl Iterator<Item = (&'a str, Vec<Ev>)>,
) -> (Vec<OutNote<'a>>, usize, usize) {
    let cx = Ctx::new(s);
    let in_key = |t: f64, pc: i32| {
        let (tonic, sc) = cx.key(t);
        (0..7).any(|d| (sc.semis(d) + tonic - pc).rem_euclid(12) == 0)
    };
    let mods: Vec<f64> = cx.keys.iter().skip(1).map(|k| k.0).collect();
    let (mut out, mut total, mut next_key) = (vec![], 0, 0);
    for (track, ev) in tracks {
        for e in ev {
            total += 1;
            let pc = e.midi.rem_euclid(12);
            if in_key(e.beat, pc) {
                continue;
            }
            if let Some(&m) = mods.iter().find(|&&m| (m - 4.0..m).contains(&e.beat))
                && in_key(m, pc)
            {
                next_key += 1;
                continue;
            }
            let Some(c) = cx.chord(e.beat) else { continue };
            let (tonic, sc) = cx.key(e.beat);
            let root = tonic + sc.semis(c.root_step) + c.acc;
            let tones = &c.tones[..c.len];
            let bar = cx.bar_of(e.beat) as f64;
            let kind = if tones.contains(&3) && tones.contains(&6) {
                OutKind::Dim
            } else if tones == [0, 2, 7] || tones == [0, 5, 7] || tones == [0, 5, 7, 10] {
                OutKind::Sus
            } else if tones.iter().all(|&x| in_key(e.beat, root + x)) {
                OutKind::Diatonic
            } else if mods
                .iter()
                .any(|&m| e.beat < m && cx.bar_of(m) as f64 - bar <= 8.0)
            {
                OutKind::Modulation
            } else if c.acc == 0 && tones.starts_with(&[0, 4, 7]) && (c.len == 3 || tones[3] == 10)
            {
                if c.root_step == 4 {
                    OutKind::MajorV
                } else {
                    OutKind::Secondary
                }
            } else {
                OutKind::Borrowed
            };
            out.push(OutNote {
                track,
                beat: e.beat,
                midi: e.midi,
                kind,
                chord_tone: is_ct(&e),
            });
        }
    }
    (out, total, next_key)
}

/// 旋律系のトラック ([`LINE_TRACKS`] とハモリ) の音のうち、スケール外の構成音を持つコード (dim / sus 以外) の上で、
/// コードトーンでなく、構成音と半音でぶつかり、強拍 (1・3 拍目の頭) で鳴るか 1 拍以上伸ばす音
/// (C メジャーの bVI = Ab の上の強拍の A や G など)。(トラック, 拍, MIDI, 長さ) の列
pub fn chromatic_rubs(s: &Draft) -> Vec<(&'static str, f64, i32, f64)> {
    let cx = Ctx::new(s);
    let harm = ("harm", expand_harm(s, "lead"));
    let tracks = LINE_TRACKS
        .iter()
        .map(|&t| (t, expand(s, t)))
        .chain([harm])
        .chain(LINE_TRACKS.iter().map(|&t| ("roll", expand_roll(s, t))));
    let mut out = vec![];
    for (track, ev) in tracks {
        for e in ev {
            let Some(c) = cx.chord(e.beat) else { continue };
            let (tonic, sc) = cx.key(e.beat);
            let root = tonic + sc.semis(c.root_step) + c.acc;
            let tones = &c.tones[..c.len];
            let in_key = |pc: i32| (0..7).any(|d| (sc.semis(d) + tonic - pc).rem_euclid(12) == 0);
            let spice = (tones.contains(&3) && tones.contains(&6))
                || tones == [0, 2, 7]
                || tones == [0, 5, 7]
                || tones == [0, 5, 7, 10];
            let pc = e.midi.rem_euclid(12);
            let in_bar = e.beat.rem_euclid(4.0);
            let strong = (in_bar - in_bar.round()).abs() < 1e-6 && (in_bar.round() as i32) % 2 == 0;
            if spice
                || is_ct(&e)
                || tones.iter().all(|&x| in_key(root + x))
                || !(strong || e.dur >= 1.0 - 1e-9)
                || ![1, 11].iter().any(|d| e.mask >> ((pc + d) % 12) & 1 == 1)
            {
                continue;
            }
            out.push((track, e.beat, e.midi, e.dur));
        }
    }
    out
}

/// sus / dim の和音 (sus2・sus4・7sus4・dim・dim7・m7b5) がどこに置かれているかの数:
/// [盛り上げる直前 (サビ相当の直前の小節・最高音の小節の前の小節), 盛り上がりの瞬間 (サビ相当の最高音の小節),
/// セクションの末尾 (最後の 2 小節。V → I の終止の V を含む), 転調の準備と予兆 (転調の 1〜5 小節前), それ以外]
pub fn color_places(s: &Draft) -> [usize; 5] {
    places(s, false)
}

/// [`color_places`] の sus (sus2・sus4・7sus4) だけの版
pub fn sus_places(s: &Draft) -> [usize; 5] {
    places(s, true)
}

fn places(s: &Draft, sus_only: bool) -> [usize; 5] {
    use crate::score::Quality as Q;
    let peaks: Vec<usize> = climax(s).drops.iter().map(|d| d.1).collect();
    let mods: Vec<u32> = s.key.iter().skip(1).map(|k| k.at.bar).collect();
    let mut r = [0; 5];
    for prog in &s.chords {
        for (bi, bar) in prog.prog.0.iter().enumerate() {
            let b = prog.at + bi as u32; // 1 始まり
            for c in bar {
                let sus = matches!(c.quality, Some(Q::Sus2 | Q::Sus4 | Q::Dom7Sus4));
                let dim = matches!(c.quality, Some(Q::Dim | Q::Dim7 | Q::M7b5));
                if !(sus || (dim && !sus_only)) {
                    continue;
                }
                let sec_end = s.sections.iter().position(|x| x.at + x.bars - 1 == b);
                let before_drop = sec_end
                    .and_then(|i| s.sections.get(i + 1))
                    .is_some_and(|x| x.kind == SectionKind::Drop);
                let k = if mods.iter().any(|&m| b < m && b + 5 >= m) {
                    3
                } else if peaks.contains(&(b as usize)) {
                    1
                } else if before_drop || peaks.contains(&(b as usize + 1)) {
                    0
                } else if sec_end.is_some() || s.sections.iter().any(|x| x.at + x.bars - 2 == b) {
                    2
                } else {
                    4
                };
                r[k] += 1;
            }
        }
    }
    r
}

/// 1 曲のコードの彩りの量 (docs/harmony.md 8 章)。品質の名前ではなく構成音で数えるので、スケールの上で
/// 減三和音になる度数 (長調の vii・短調の ii・ドリアの vi) も dim に入る
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChordColors {
    /// コードの数 (1 小節に 2 つなら 2)
    pub chords: usize,
    /// 減三和音を含むコード (dim / dim7 / m7b5) の数と、そのうち許可した場所 (4 小節ブロックの最後の小節の
    /// 後半 2 拍で、次のコードの根音へ半音で繋ぐ) 以外にあるものの数
    pub dims: usize,
    pub dims_misplaced: usize,
    /// sus2 / sus4 / 7sus4 の数、鳴る拍数の合計、sus が続く最長の小節数
    pub sus: usize,
    pub sus_beats: f64,
    pub sus_run: usize,
    /// その時点のキーのスケールに無い音を含むコード (借用和音・セカンダリードミナント・転調の準備など) の数
    pub chromatic: usize,
    /// そのうちセカンダリードミナント型 (臨時記号の無い V 以外の根音の上の長三和音・属七。III7 → vi など) の数と、
    /// 短調系の V の長三和音・属七 (和声的短音階のドミナント) の数。残り (`chromatic - secondary - major_v`) は
    /// 借用和音・変化和音・転調の準備 (bVI・bVII・iv・V+ など)
    pub secondary: usize,
    pub major_v: usize,
}

/// コードの彩りを数える
pub fn chord_colors(s: &Draft) -> ChordColors {
    let cx = Ctx::new(s);
    let mut r = ChordColors::default();
    let end = *cx.bar_start.last().unwrap();
    let abs_root = |t: f64, c: &ResolvedChord| {
        let (tonic, sc) = cx.key(t);
        tonic + sc.semis(c.root_step) + c.acc
    };
    let mut sus_bars = std::collections::BTreeSet::new();
    for (i, (t, c)) in cx.chords.iter().enumerate() {
        r.chords += 1;
        let tones = &c.tones[..c.len];
        let next_t = cx.chords.get(i + 1).map_or(end, |x| x.0);
        let bar = cx.bar_of(*t);
        let (tonic, sc) = cx.key(*t);
        let root = abs_root(*t, c);
        if tones.contains(&3) && tones.contains(&6) {
            r.dims += 1;
            let b0 = cx.bar_start[bar];
            let b1 = cx.bar_start[bar + 1];
            let next = cx.chords.get(i + 1).map(|x| abs_root(x.0, &x.1));
            let ok = (bar + 1).is_multiple_of(4)
                && *t >= b1 - 2.0 - 1e-9
                && *t > b0 + 1e-9
                && (next_t - b1).abs() < 1e-9
                && next.is_some_and(|n| matches!((n - root).rem_euclid(12), 1 | 11));
            if !ok {
                r.dims_misplaced += 1;
            }
        }
        if tones == [0, 2, 7] || tones == [0, 5, 7] || tones == [0, 5, 7, 10] {
            r.sus += 1;
            r.sus_beats += next_t - t;
            sus_bars.insert(bar);
        }
        let in_key = |pc: i32| (0..7).any(|d| (sc.semis(d) + tonic - pc).rem_euclid(12) == 0);
        if tones.iter().any(|&x| !in_key(root + x)) {
            r.chromatic += 1;
            let dom = tones.starts_with(&[0, 4, 7]) && (c.len == 3 || tones[3] == 10);
            if c.acc == 0 && dom {
                if c.root_step == 4 {
                    r.major_v += 1;
                } else {
                    r.secondary += 1;
                }
            }
        }
    }
    let mut run = 0;
    let mut prev = None;
    for &b in &sus_bars {
        run = if prev.is_some_and(|p| p + 1 == b) {
            run + 1
        } else {
            1
        };
        r.sus_run = r.sus_run.max(run);
        prev = Some(b);
    }
    r
}

/// 転調の予兆が転調の何小節前から始まるか (転調が無ければ None)。転調の 8〜1 小節前のうち、最初に次のどれかが
/// 現れる小節を数える: 新しいキーにしか無い音を含むコード、新しいキーの V を根音にする旧キーの三和音でないコード、
/// ライザー (転調の小節で終わるもの)。編曲の予兆 (キメ) は 1 小節なので数えない。`i` は何番目のキーへの転調か (1 始まり)。
/// 前の転調より前の小節は数えない
pub fn foreshadow_lead(s: &Draft, i: usize) -> Option<u32> {
    let k = s.key.get(i)?;
    let m = k.at.bar;
    let (old, sc) = (s.key[i - 1].root.midi, s.key[i - 1].scale);
    let from = s.key[i - 1].at.bar;
    let semis = (k.root.midi - old).rem_euclid(12);
    let in_scale =
        |pc: i32, tonic: i32| (0..7).any(|d| (sc.semis(d) + tonic - pc).rem_euclid(12) == 0);
    let cx = Ctx::new(s);
    let mut first: Option<u32> = None;
    for &(t, ref c) in &cx.chords {
        let b = cx.bar_of(t) as u32 + 1;
        if b + 8 < m || b >= m || b < from {
            continue;
        }
        let root = sc.semis(c.root_step) + c.acc;
        let new_only = c.tones[..c.len]
            .iter()
            .any(|&x| !in_scale(root + x, 0) && in_scale(root + x, semis));
        // 新しいキーの V を根音にする、旧キーの三和音ではないコード (sus4 のペダルなど)
        let r = root.rem_euclid(12);
        let diatonic = c.acc == 0
            && c.len == 3
            && c.tones[1] == sc.semis(c.root_step + 2) - sc.semis(c.root_step)
            && c.tones[2] == sc.semis(c.root_step + 4) - sc.semis(c.root_step);
        if new_only || (r == (semis + 7) % 12 && !diatonic) {
            first = Some(first.map_or(b, |f| f.min(b)));
        }
    }
    if let Some(t) = s.tracks.iter().find(|t| t.name == "riser") {
        for p in &t.clips {
            let len = s.clips[&p.clip].body_len() / 4.0;
            let end = p.at.bar as f64 + len * p.loops as f64;
            // ライザーは最後の 1 拍を空けるので、転調の小節の 1 小節前より後に終わるものを数える
            if end <= m as f64 + 0.01 && end > m as f64 - 1.0 && p.at.bar < m {
                first = Some(first.map_or(p.at.bar, |f| f.min(p.at.bar)));
            }
        }
    }
    first.map(|b| m - b)
}

/// 小節ごとのコードの構成音 (絶対的なピッチクラスのビットマスク。1 小節に複数のコードがあれば合わせる)
pub fn bar_masks(s: &Draft) -> Vec<u16> {
    let cx = Ctx::new(s);
    let mut out = vec![0u16; s.bars as usize];
    // セットアップは和声楽器が鳴らず、ベース (チップチューンは三角波) の音 (主音とオクターブ、最後の小節は
    // 次のコードへのアプローチも) だけを数える
    let setup = |bar: usize| {
        s.sections.iter().any(|x| {
            x.kind == SectionKind::Setup && (x.at..x.at + x.bars).contains(&(bar as u32 + 1))
        })
    };
    for e in ["bass", "tri"].iter().flat_map(|t| expand(s, t)) {
        let bar = cx.bar_of(e.beat);
        if setup(bar) {
            out[bar] |= 1 << e.midi.rem_euclid(12);
        }
    }
    for &(t, ref c) in &cx.chords {
        let (root, sc) = cx.key(t);
        let r = root + sc.semis(c.root_step) + c.acc;
        if setup(cx.bar_of(t)) {
            continue;
        }
        if let Some(m) = out.get_mut(cx.bar_of(t)) {
            for &x in &c.tones[..c.len] {
                *m |= 1 << (r + x).rem_euclid(12);
            }
            // 分数コードのベース音 (コードの構成音でないペダルなど) も鳴る音に数える
            *m |= 1 << (root + c.bass_semis(sc)).rem_euclid(12);
        }
    }
    out
}

/// 2 つの構成音の間の半音の組の数 (重ねたときの濁りの目安)
pub fn rubs(a: u16, b: u16) -> u32 {
    let rot = |m: u16, k: u32| ((m << k) | (m >> (12 - k))) & 0xFFF;
    (0..12)
        .filter(|&p| a >> p & 1 == 1)
        .map(|p| (rot(b, 1) >> p & 1) as u32 + (rot(b, 11) >> p & 1) as u32)
        .sum()
}

/// 1 つの sus / dim の和音の使われ方 (docs/harmony.md 10 章)
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone)]
pub struct Spice {
    /// 小節 (1 始まり) と小節内の拍 (0 始まり)、セクション名
    pub bar: u32,
    pub beat: f64,
    pub section: String,
    /// "sus2" / "sus4" / "7sus4" / "dim" / "dim7" / "m7b5"
    pub kind: &'static str,
    /// 長さ (拍)
    pub beats: f64,
    /// 前・自分・次の和音の根音 (主音からの半音、0〜11) と構成音 (根音からの半音)
    pub prev: Option<(i32, Vec<i32>)>,
    pub this: (i32, Vec<i32>),
    pub next: Option<(i32, Vec<i32>)>,
    /// sus: 次の和音が同じ根音で 3 度を含む (4 → 3 / 2 → 1 の解決)
    pub resolved: bool,
    /// sus: 鳴っている間にメロディが同じ根音の 3 度 (長・短) を鳴らす (sus の音とぶつかる)
    pub melody_third: bool,
    /// sus: メロディが sus の音 (4 度 / 2 度) を鳴らす
    pub melody_sus: bool,
    /// dim: 次の和音の根音へ半音上行で繋ぐ / 前の和音の根音から半音か全音の上行で来る
    pub to_next_semitone: bool,
    pub from_prev_step: bool,
    /// dim: ベースが dim の根音を鳴らす
    pub bass_root: bool,
    /// 鳴っている間のメロディの音のうち、この和音の構成音でも次の和音の構成音でもないものの数
    pub melody_foreign: usize,
    /// 鳴っている間のベースの音 (主音からの半音、0〜11)
    pub bass: Vec<i32>,
    /// 鳴っている間のメロディの音 (主音からの半音、0〜11)
    pub melody: Vec<i32>,
}

#[cfg_attr(not(test), allow(dead_code))]
/// 曲中の sus / dim の和音をすべて調べる (`chord_colors` と同じ構成音による判定)
pub fn spices(s: &Draft) -> Vec<Spice> {
    let cx = Ctx::new(s);
    let end = *cx.bar_start.last().unwrap();
    let rel = |t: f64, c: &ResolvedChord| {
        let (_, sc) = cx.key(t);
        (sc.semis(c.root_step) + c.acc).rem_euclid(12)
    };
    let tonic = |t: f64| cx.key(t).0;
    let mel: Vec<Ev> = MELODY_TRACKS.iter().flat_map(|n| expand(s, n)).collect();
    let bass: Vec<Ev> = ["bass", "tri"].iter().flat_map(|n| expand(s, n)).collect();
    let during = |v: &[Ev], t0: f64, t1: f64, t: f64| -> Vec<i32> {
        v.iter()
            .filter(|e| e.beat < t1 - 1e-9 && e.beat + e.dur > t0 + 1e-9)
            .map(|e| (e.midi - tonic(t)).rem_euclid(12))
            .collect()
    };
    let mut out = vec![];
    for (i, (t, c)) in cx.chords.iter().enumerate() {
        let tones = c.tones[..c.len].to_vec();
        let kind = match tones.as_slice() {
            [0, 2, 7] => "sus2",
            [0, 5, 7] => "sus4",
            [0, 5, 7, 10] => "7sus4",
            [0, 3, 6] => "dim",
            [0, 3, 6, 9] => "dim7",
            [0, 3, 6, 10] => "m7b5",
            _ => continue,
        };
        let t1 = cx.chords.get(i + 1).map_or(end, |x| x.0);
        let info = |j: usize| {
            cx.chords
                .get(j)
                // 転調をまたいでも比べられるよう、この和音の時点の主音からの半音にする
                .map(|(tt, cc)| {
                    let abs = tonic(*tt) + rel(*tt, cc);
                    (
                        (abs - tonic(*t)).rem_euclid(12),
                        cc.tones[..cc.len].to_vec(),
                    )
                })
        };
        let this = (rel(*t, c), tones.clone());
        let prev = if i > 0 { info(i - 1) } else { None };
        let next = info(i + 1);
        let root = this.0;
        let m = during(&mel, *t, t1, *t);
        let b = during(&bass, *t, t1, *t);
        let third = |pc: i32| matches!((pc - root).rem_euclid(12), 3 | 4);
        let resolved = next
            .as_ref()
            .is_some_and(|(r, nt)| *r == root && (nt.contains(&3) || nt.contains(&4)));
        let sus_tone = if kind == "sus2" { 2 } else { 5 };
        let is_tone = |pc: i32, (r, tt): &(i32, Vec<i32>)| {
            tt.iter().any(|x| (r + x - pc).rem_euclid(12) == 0)
        };
        let bar = cx.bar_of(*t);
        let section = s
            .sections
            .iter()
            .rfind(|x| x.at as usize <= bar + 1)
            .map_or(String::new(), |x| x.name.clone());
        out.push(Spice {
            bar: bar as u32 + 1,
            beat: t - cx.bar_start[bar],
            section,
            kind,
            beats: t1 - t,
            resolved,
            melody_third: m.iter().any(|&pc| third(pc)),
            melody_sus: m.iter().any(|&pc| (pc - root).rem_euclid(12) == sus_tone),
            to_next_semitone: next
                .as_ref()
                .is_some_and(|n| (n.0 - root).rem_euclid(12) == 1),
            from_prev_step: prev
                .as_ref()
                .is_some_and(|p| matches!((root - p.0).rem_euclid(12), 1 | 2)),
            bass_root: b.contains(&root),
            melody_foreign: m
                .iter()
                .filter(|&&pc| {
                    !is_tone(pc, &this) && !next.as_ref().is_some_and(|n| is_tone(pc, n))
                })
                .count(),
            bass: b,
            melody: m,
            prev,
            this,
            next,
        });
    }
    out
}

/// 曲のコードの並び: (小節 (1 始まり), 主音からの根音 (0〜11), 構成音, その時点のスケールに無い音を含むか)
#[cfg_attr(not(test), allow(dead_code))]
pub fn chord_seq(s: &Draft) -> Vec<(u32, i32, Vec<i32>, bool)> {
    let cx = Ctx::new(s);
    cx.chords
        .iter()
        .map(|(t, c)| {
            let (_, sc) = cx.key(*t);
            let r = (sc.semis(c.root_step) + c.acc).rem_euclid(12);
            let in_key = |pc: i32| (0..7).any(|d| (sc.semis(d) - pc).rem_euclid(12) == 0);
            let tones = c.tones[..c.len].to_vec();
            let chroma = tones.iter().any(|&x| !in_key(r + x));
            (cx.bar_of(*t) as u32 + 1, r, tones, chroma)
        })
        .collect()
}

/// コードのベース音 (follow: root の 1 度。分数コードはベース音) の 1 つ
#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct BassNote {
    /// 小節 (1 始まり)
    pub bar: u32,
    /// 鳴る高さ (主音の MIDI + ベース音の半音。follow: root のトラックの octave は含まない)
    pub midi: i32,
    /// 分数コードならベース音のコードのルートからの半音 (0〜11)
    pub slash: Option<i32>,
    /// コードの構成音 (ルートからの半音)
    pub tones: [i32; 4],
    pub len: usize,
    /// その小節のセクションの種類と、セクションの頭の和音か
    pub kind: SectionKind,
    pub head: bool,
    /// 4 小節ブロックの頭 (セクションの頭から 4 小節ごと) の和音か
    pub strong: bool,
}

/// 曲のベース音の並び (docs/harmony.md 12 章の集計用)
#[cfg_attr(not(test), allow(dead_code))]
pub fn bass_line(s: &Draft) -> Vec<BassNote> {
    let cx = Ctx::new(s);
    cx.chords
        .iter()
        .map(|(t, c)| {
            let (root, sc) = cx.key(*t);
            let bar = cx.bar_of(*t);
            let sec = s
                .sections
                .iter()
                .find(|x| (x.at..x.at + x.bars).contains(&(bar as u32 + 1)));
            let r = sc.semis(c.root_step) + c.acc;
            BassNote {
                bar: bar as u32 + 1,
                midi: root + c.bass_semis(sc),
                slash: c.bass.map(|b| (b - r).rem_euclid(12)),
                tones: c.tones,
                len: c.len,
                kind: sec.map_or(SectionKind::Verse, |x| x.kind),
                head: sec.is_some_and(|x| x.at == bar as u32 + 1)
                    && (t - cx.bar_start[bar]).abs() < 1e-9,
                strong: sec.is_some_and(|x| (bar as u32 + 1 - x.at).is_multiple_of(4))
                    && (t - cx.bar_start[bar]).abs() < 1e-9,
            }
        })
        .collect()
}

/// 明るさスコアの内訳 (docs/metrics.md 6 章)。`mode`・`chords`・`melody` は -1 (暗い) 〜 1 (明るい)、`score` は -2〜2
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Brightness {
    /// スケール (旋法) の明るさを小節数で重み付けした平均
    pub mode: f64,
    /// 和音の長短: 長三和音 (属七・長七を含む) +1、短三和音・減三和音 -1、それ以外 (sus・増) 0 を、鳴る長さで重み付けした平均。
    /// 主和音 (根音が主音) は 2 倍に数える
    pub chords: f64,
    /// メロディが主音から長 3 度・長 6 度・長 7 度の音を踏む長さと、短 3 度・短 6 度・短 7 度を踏む長さの差 / 和
    pub melody: f64,
    /// 2 × (0.4 × mode + 0.35 × chords + 0.25 × melody)
    pub score: f64,
}

/// 旋法の明るさ (-1〜1)。明るい順に lydian > major > mixolydian > dorian > minor > phrygian (#4 から 1 音ずつ
/// 半音下げた順。docs/harmony.md 11 章)。3 度が長 / 短で分かれるところ (mixolydian と dorian の間) を広く空ける
pub fn mode_brightness(sc: Scale) -> f64 {
    match sc {
        Scale::Lydian => 1.0,
        Scale::Major | Scale::PentatonicMajor => 0.75,
        Scale::Mixolydian => 0.35,
        Scale::Dorian | Scale::MelodicMinor => -0.35,
        Scale::Minor | Scale::HarmonicMinor | Scale::PentatonicMinor | Scale::Blues => -0.75,
        Scale::Phrygian | Scale::Locrian => -1.0,
    }
}

/// 曲の明るさスコア。セットアップ (和声の無い曲頭の 8 小節) の和音は数えない
pub fn brightness(s: &Draft) -> Brightness {
    let cx = Ctx::new(s);
    let end = *cx.bar_start.last().unwrap();
    let mut mode = 0.0;
    for (i, k) in cx.keys.iter().enumerate() {
        let to = cx.keys.get(i + 1).map_or(end, |n| n.0);
        mode += mode_brightness(k.2) * (to - k.0);
    }
    mode /= end.max(1e-9);
    let from = s
        .sections
        .iter()
        .find(|x| x.kind == SectionKind::Setup)
        .map_or(0.0, |x| cx.bar_start[(x.at + x.bars - 1) as usize]);
    let (mut sum, mut w) = (0.0, 0.0);
    for (i, (t, c)) in cx.chords.iter().enumerate() {
        if *t < from - 1e-9 {
            continue;
        }
        let dur = cx.chords.get(i + 1).map_or(end, |x| x.0) - t;
        let tones = &c.tones[..c.len];
        let q = match (tones.get(1), tones.get(2)) {
            (Some(4), Some(7)) => 1.0,
            (Some(3), Some(7 | 6)) => -1.0,
            _ => 0.0,
        };
        let (_, sc) = cx.key(*t);
        let tonic = (sc.semis(c.root_step) + c.acc).rem_euclid(12) == 0;
        let k = if tonic { 2.0 } else { 1.0 } * dur;
        sum += q * k;
        w += k;
    }
    let chords = if w > 0.0 { sum / w } else { 0.0 };
    let (mut major, mut minor) = (0.0, 0.0);
    for &name in MELODY_TRACKS {
        for e in expand(s, name) {
            let (tonic, _) = cx.key(e.beat);
            match (e.midi - tonic).rem_euclid(12) {
                4 | 9 | 11 => major += e.dur,
                3 | 8 | 10 => minor += e.dur,
                _ => {}
            }
        }
    }
    let melody = if major + minor > 0.0 {
        (major - minor) / (major + minor)
    } else {
        0.0
    };
    Brightness {
        mode,
        chords,
        melody,
        score: 2.0 * (0.4 * mode + 0.35 * chords + 0.25 * melody),
    }
}
