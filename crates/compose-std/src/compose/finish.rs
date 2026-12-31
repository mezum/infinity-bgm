//! 旋律の仕上げ: 作った旋律 ([`Mel`]) を譜面にする前に、最後のドロップの上げ・頂点の色・ハモリ・ユーロビートの刻みと分散和音・下支えを足す

use super::Part::*;
use super::{
    BAR, Builder, EURO_CEIL, Family, Harm, Mel, MelTrack, Note, Part, Plan, Rng, S16, Sec, harmony,
    melody, mixed_seed, stats,
};
use crate::score::{Chord, Follow, Instrument, Placement, SectionKind};
use std::collections::BTreeMap;

/// 素材 (相対位置) の最初の音 (アウフタクトを除く) の段数
pub(super) fn first_step(line: &[Note]) -> i32 {
    line.iter()
        .find(|n| n.role != melody::Role::Pickup)
        .map_or(0, |n| n.step)
}

/// メロディの音の高さ (主音からの半音。転調後は上げ幅を足す)。比較用
pub(super) fn mel_pitch(p: &Plan, mt: &MelTrack, n: &Note) -> i32 {
    let oct = mt
        .units
        .iter()
        .find(|u| (u.0 - BAR..u.0 + u.1).contains(&n.start))
        .map_or(0, |u| u.3);
    let up = p.key_off((n.start.max(0) / BAR) as u32 + 1);
    p.scale.semis(n.step) + n.acc + 12 * oct + up
}

/// 長い曲 (3:45 以上で、ドロップ相当が 2 回以上) の最後のドロップで主題を崩して上がる確率
const CLIMB_P: f64 = 0.6;

/// 最後のドロップで主題を崩して上がる曲か ([`climb_last_drop`] が試す曲。長い曲の `CLIMB_P`)
pub(super) fn climbs(p: &Plan) -> bool {
    let drops = p
        .secs
        .iter()
        .filter(|s| s.kind() == SectionKind::Drop && s.part != Riff)
        .count();
    p.bars as f64 * 240.0 / p.bpm >= 225.0
        && drops >= 2
        && Rng::new(p.seed, "climb").chance(CLIMB_P)
}

/// 長い曲の最後のドロップ (サビ) だけ、最後の 8 小節フレーズの 5〜7 小節目 (山の位置。終止の 8 小節目と前半は主題のまま) を
/// 2〜4 段 (3〜5 度) か 1 オクターブ上へ移して、曲全体の最高音より上へ上がる (docs/melody.md 6.11)。移した骨格音が
/// コードトーンでなくなれば近くのコードトーンへ寄せ、弱拍は同じ音型で埋め直す (`refit_line`)。曲全体の最高音を超え、
/// MIDI 96 とセクション内の音域 2 オクターブを越えず、仕上げの後に同じ高さが 5 つ続かない最小の幅を選ぶ。乱数は専用の系列
pub fn climb_last_drop(p: &Plan, h: &Harm, mel: &mut Mel) -> bool {
    let Some(last) = p.secs.iter().rev().find(|s| s.kind() == SectionKind::Drop) else {
        return false;
    };
    if !climbs(p) {
        return false;
    }
    let range = last.t()..last.t() + last.bars as i32 * BAR;
    let ph = range.end - 8 * BAR;
    let win = ph + 4 * BAR..ph + 7 * BAR;
    let mut rest = i32::MIN;
    let mut low = i32::MAX;
    for mt in mel.tracks.values() {
        for n in &mt.notes {
            let v = mel_pitch(p, mt, n);
            if range.contains(&n.start) {
                low = low.min(v);
            } else {
                rest = rest.max(v);
            }
        }
    }
    let Some(mt) = mel.tracks.get_mut("lead") else {
        return false;
    };
    let idx: Vec<usize> = (0..mt.notes.len())
        .filter(|&i| win.contains(&mt.notes[i].start) && mt.notes[i].role != melody::Role::Pickup)
        .collect();
    // 主題 (ドロップのメロディ) を作ったスタイル。移した音をコードに合わせ直すのに使う
    let st = p.genre.theme.style;
    let mut rng = Rng::new(p.seed, "climb-refit");
    for d in [2, 3, 4, 7] {
        // 骨格音を隣のコードトーンへ寄せ、弱拍を同じ音型で埋め直す (別の場所に置いた音と同じ扱い)
        let mut moved: Vec<Note> = idx
            .iter()
            .map(|&i| Note {
                step: mt.notes[i].step + d,
                ..mt.notes[i]
            })
            .collect();
        melody::refit_line(&mut rng, st, h, &mut moved);
        let Some(top) = moved.iter().map(|n| mel_pitch(p, mt, n)).max() else {
            return false;
        };
        // 仕上げ (tidy) の後も同じ高さが 5 つ続かない (移した音と前後の音が繋がって連打が延びないように)
        let mut line = mt.notes.clone();
        for (&i, n) in idx.iter().zip(&moved) {
            line[i] = *n;
        }
        line.sort_by_key(|n| n.start);
        melody::tidy(h, &mut line);
        line.retain(|n| range.contains(&n.start));
        let runs = line
            .windows(5)
            .any(|w| w.iter().all(|n| (n.step, n.acc) == (w[0].step, w[0].acc)));
        let top = line
            .iter()
            .map(|n| mel_pitch(p, mt, n))
            .max()
            .unwrap_or(top)
            .max(top);
        let low = line
            .iter()
            .map(|n| mel_pitch(p, mt, n))
            .min()
            .unwrap_or(low)
            .min(low);
        // 5〜7 小節目の最高音が元より上がる (仕上げの後で見る)
        let win_top = |v: &mut dyn Iterator<Item = &Note>| {
            v.filter(|n| win.contains(&n.start))
                .map(|n| mel_pitch(p, mt, n))
                .max()
        };
        // 仕上げの前 (移した音そのもの) でも上がる
        let old = win_top(&mut idx.iter().map(|&i| &mt.notes[i]));
        let higher = win_top(&mut line.iter()) > old && win_top(&mut moved.iter()) > old;
        if higher && top > rest && p.root + top <= 96 && top - low <= 24 && !runs {
            for (&i, n) in idx.iter().zip(moved) {
                mt.notes[i] = n;
            }
            return true;
        }
    }
    false
}

/// 最後のドロップの最高音が曲全体の最高音に届いていなければ、最後のドロップの頂点の音を
/// 曲全体の最高音より上のコードトーンへ上げる (3 段以内で届き、MIDI 96 とセクション内の音域 2 オクターブを越えないときだけ。届かなければそのまま)
pub(super) fn lift_last_drop(p: &Plan, h: &Harm, mel: &mut Mel) {
    let Some(last) = p.secs.iter().rev().find(|s| s.kind() == SectionKind::Drop) else {
        return;
    };
    let range = last.t()..last.t() + last.bars as i32 * BAR;
    let mut rest = i32::MIN;
    let mut best: Option<(i32, &'static str, usize)> = None;
    for (&name, mt) in &mel.tracks {
        for (i, n) in mt.notes.iter().enumerate() {
            let v = mel_pitch(p, mt, n);
            if !range.contains(&n.start) {
                rest = rest.max(v);
            } else if n.role != melody::Role::Pickup && best.is_none_or(|b| v > b.0) {
                best = Some((v, name, i));
            }
        }
    }
    let Some((top, name, i)) = best else { return };
    // セクション内の音域は 2 オクターブまで
    let low = mel
        .tracks
        .values()
        .flat_map(|mt| mt.notes.iter().map(move |n| (mt, n)))
        .filter(|(_, n)| range.contains(&n.start))
        .map(|(mt, n)| mel_pitch(p, mt, n))
        .min()
        .unwrap_or(top);
    if top > rest {
        return;
    }
    let mt = mel.tracks.get_mut(name).unwrap();
    let n = mt.notes[i];
    // 息継ぎをずらす弱起から 1 オクターブを超えて跳ばない (docs/melody.md 6.29)
    let led = (mt.notes.iter())
        .filter(|x| x.start < n.start)
        .max_by_key(|x| x.start)
        .filter(|x| !p.genre.theme.breath.is_empty() && x.role == melody::Role::Pickup)
        .map(|x| x.step);
    for c in n.step + 1..=n.step + 3 {
        if led.is_some_and(|s| c - s > 7) {
            break;
        }
        let mut m = n;
        (m.step, m.acc) = (c, h.alt(n.start, c));
        let v = mel_pitch(p, mt, &m);
        if h.is_ct(n.start, c) && v > rest && p.root + v <= 96 && v - low <= 24 {
            mt.notes[i] = m;
            return;
        }
    }
}

/// 場所で決めた sus (`harmony::place_colors`。小節の前半が sus、後半が解決の和音) の間に、メロディ (前の小節から伸びる音を
/// 含む) が同じ根音の 3 度を鳴らすなら、その小節を解決の和音だけにする (sus の音と 3 度がぶつかる。docs/harmony.md 14 章:
/// サビの進行の候補を増やした後に、ブレイクの頭の sus2 の上の経過音や前の小節から伸びる音で出た)。変えたら true
pub(super) fn unsus_clashes(p: &mut Plan, h: &Harm, mel: &Mel) -> bool {
    let mut changed = false;
    for bar in 0..p.chords.len() {
        let toks: Vec<String> = p.chords[bar].split_whitespace().map(String::from).collect();
        if toks.len() != 2 || !toks[0].contains("(sus") {
            continue;
        }
        let (t0, t1) = (bar as i32 * BAR, bar as i32 * BAR + BAR / 2);
        let c = h.chord(t0);
        let third = mel
            .tracks
            .values()
            .flat_map(|mt| mt.notes.iter())
            .filter(|n| n.start < t1 && n.start + n.len > t0)
            .any(|n| {
                matches!(
                    (p.scale.semis(n.step) + n.acc - c.root).rem_euclid(12),
                    3 | 4
                )
            });
        if third {
            p.chords[bar] = toks[1].clone();
            changed = true;
            // 転調の準備の sus4 → V7 (`harmony::prepare`) なら、手法を V7 だけのドミナント転調にする
            if let Some(m) = p
                .mods
                .iter_mut()
                .find(|m| m.bar as usize == bar + 2 && m.method == harmony::ModMethod::SusDominant)
            {
                m.method = harmony::ModMethod::Dominant;
                continue;
            }
            let kind = if toks[0].contains("sus2") {
                "post-drop sus2"
            } else {
                "pre-climax sus4"
            };
            if let Some(i) = p.colors.iter().position(|&x| x == kind) {
                p.colors.remove(i);
            }
        }
    }
    changed
}

/// 盛り上がりの瞬間の彩り (docs/harmony.md 6 章・8 章): 最後のドロップで、メロディの最高音が小節の前半で
/// 鳴り始めるなら、その音を 1 段上げて sus の音 (3 度の上 = 4 度 → sus4、根音の上 = 2 度 → sus2) にし、その小節の
/// コードを前半 sus・後半もとの三和音にする。後半の頭で元の音へ解決させる (4→3 / 2→1)。
/// 頂点の音を 1 段上げるので、山も少し高くなる
pub(super) fn climax_colors(p: &mut Plan, h: &Harm, mel: &mut Mel) {
    // sus は場所と量を絞る (docs/harmony.md 8 章): 最後のドロップの頂点だけ、曲の sus の上限が残っていて 2 割の曲 (10 章)。
    // 頂点の前の小節の減七 (pre-peak dim7) は廃止した
    let mut rng = Rng::new(p.seed, "climax-sus");
    if p.sus_left == 0 || !rng.chance(0.2) {
        return;
    }
    let drops: Vec<Sec> = p
        .secs
        .iter()
        .rfind(|s| s.kind() == SectionKind::Drop)
        .cloned()
        .into_iter()
        .collect();
    for mt in mel.tracks.values_mut() {
        mt.notes.sort_by_key(|n| n.start);
    }
    for s in drops {
        let range = s.t()..s.t() + s.bars as i32 * BAR;
        let top = mel
            .tracks
            .iter()
            .flat_map(|(&k, mt)| mt.notes.iter().enumerate().map(move |(i, n)| (k, mt, i, n)))
            .filter(|(_, _, _, n)| range.contains(&n.start) && n.role != melody::Role::Pickup)
            .max_by_key(|(_, mt, _, n)| (mel_pitch(p, mt, n), -n.start))
            .map(|(k, _, i, n)| (k, i, *n));
        let Some((name, i, n)) = top else { continue };
        let bar = (n.start / BAR) as usize;
        let half = bar as i32 * BAR + BAR / 2;
        let cur = p.chords[bar].clone();
        let Some(deg) = cur.split_once('(').map_or(Some(cur.as_str()), |(d, q)| {
            matches!(q, "maj)" | "min)" | "7)").then_some(d)
        }) else {
            continue;
        };
        // 転調の予兆と準備の小節には入れない
        let fore = |x: &harmony::Mod| {
            (x.fore_from.unwrap_or(x.bar - 1).min(x.bar - 1) as usize - 1..x.bar as usize - 1)
                .contains(&bar)
        };
        if cur.contains(' ')
            || n.start >= half
            || n.start % BAR >= BAR / 2
            || p.mods.iter().any(fore)
        {
            continue;
        }
        // 3 度 → 4 度 (sus4)、根音 → 2 度 (sus2) へ 1 段上げる。5 度ならそのまま (sus のコードの構成音なので、
        // 伴奏だけが浮遊して後半で解決する。ダンス系は sus2、それ以外は sus4)
        let dance = p.genre.family == Family::Dance;
        let (q, lift) = match h.tone_index(n.start, n.step) {
            Some(1) => ("sus4", true),
            Some(0) => ("sus2", true),
            Some(2) if dance => ("sus2", false),
            Some(2) => ("sus4", false),
            _ => continue,
        };
        // 1 段上がスケールの中で sus の音 (根音から 5 半音 / 2 半音) になるか
        let c = h.chord(n.start);
        let up = (p.scale.semis(n.step + 1) - c.root).rem_euclid(12);
        if lift && up != if q == "sus4" { 5 } else { 2 } {
            continue;
        }
        // 前半 (sus の間) に頂点の音以外で 3 度を鳴らす音 (前の小節から伸びる音を含む) があれば入れない (sus の音とぶつかる)
        let t0 = bar as i32 * BAR;
        let third = mel.tracks.iter().any(|(&k, mt)| {
            mt.notes.iter().enumerate().any(|(j, x)| {
                !(k == name && j == i)
                    && x.start < half
                    && x.start + x.len > t0
                    && matches!(
                        (p.scale.semis(x.step) + x.acc - c.root).rem_euclid(12),
                        3 | 4
                    )
            })
        });
        if third {
            continue;
        }
        // セクション内の音域は 2 オクターブまで (lift_last_drop と同じ)
        let low = mel
            .tracks
            .values()
            .flat_map(|mt| mt.notes.iter().map(move |x| (mt, x)))
            .filter(|(_, x)| range.contains(&x.start))
            .map(|(mt, x)| mel_pitch(p, mt, x))
            .min()
            .unwrap_or(0);
        let mt = &mel.tracks[name];
        let raised = melody::Note {
            step: n.step + lift as i32,
            acc: 0,
            ..n
        };
        if mel_pitch(p, mt, &raised) - low > 24 {
            continue;
        }
        let deg = deg.to_string();
        p.chords[bar] = format!("{deg}({q}) {cur}");
        let mt = mel.tracks.get_mut(name).unwrap();
        let orig = n.step;
        mt.notes[i].len = mt.notes[i].len.min(half - n.start);
        if lift {
            mt.notes[i].step += 1;
            mt.notes[i].acc = 0;
        }
        // 後半の頭で解決する (次の音が後半の頭なら、その音を解決の音にする。無ければ足す)
        let next = mt.notes.get(i + 1).copied();
        match next {
            _ if !lift => {}
            Some(x) if x.start == half => {
                mt.notes[i + 1].step = orig;
                mt.notes[i + 1].role = melody::Role::Chord;
            }
            _ => {
                let end = next.map_or(half + 4 * S16, |x| x.start.min(half + 8 * S16));
                if end - half >= 2 * S16 {
                    mt.notes.insert(
                        i + 1,
                        melody::Note {
                            start: half,
                            len: end - half,
                            step: orig,
                            role: melody::Role::Chord,
                            ..n
                        },
                    );
                }
            }
        }
        p.colors.push(if q == "sus4" {
            "climax sus4"
        } else {
            "climax sus2"
        });
        p.sus_left -= 1;
    }
}

/// ビルドのメロディのロール ([`melody::build_roll`]) を入れる Mel のトラックと、鳴らすトラック (元の主旋律と同じ音色)
pub(super) const ROLL_TRACKS: [(&str, &str); 2] = [("rlead", "lead"), ("rkeys", "keys")];
/// ロールの clip の素材名 (= clip 名の接頭辞。[`stats::is_roll`])
pub(super) const ROLL_MATERIAL: &str = stats::ROLL_PREFIX;
/// ロールの強さ (ビルドの頭 → 終わり)。音源の音量は強さに比例する (-3.1 dB → +0.8 dB)
pub(super) const ROLL_VEL: (f64, f64) = (70.0, 110.0);
/// ロールのあるビルドの vox (ロングトーン) の強さ (-3.1 dB。ロールを主役にする)
pub(super) const ROLL_VOX_VEL: u8 = 70;
/// 長いヴァースの主題の断片 ([`super::Tease::Long`]) の素材名 (clip の名前の頭。強弱の揺らぎは専用の系列: `sound::expression`)
pub const VERSE_TEASE: &str = "vtease";

/// ハモリの最低音 (MIDI)。これより下は厚いリードで濁るので重ねない
const HARM_FLOOR: i32 = 55;
/// ハモリの音の強さ (主旋律は既定の 100)。1 声目 / 3 和音の 2 声目。合計の音量の跳ねは 2 和音で約 +1.3 dB、
/// 3 和音で約 +2 dB (音源の音量は vel に比例するので、各音の 2 乗和で見積もる)
pub(super) const HARM_VEL: [u8; 2] = [60, 52];
/// ハモリの音を入れる Mel のトラック (1 声目, 3 和音の 2 声目)。どちらもリードのトラックに置く
pub(super) const HARM_TRACKS: [&str; 2] = ["harm", "harmb"];
/// ハモリの頭の音から、ルートを伸ばしたまま上の旋律だけ動く型にする確率 (残りは平行に動く)
const HARM_PEDAL: f64 = 0.5;
/// キメ・最高潮の 7 度・9 度 (docs/melody.md 6.22): ドロップの 8 小節ごとに、主旋律 (`lead`) の頂点とキメの音を、ジャンルの
/// 確率 (`GenreDef::peak_tension`) でコードの 9 度・短 7 度へ動かす ([`melody::peak_tensions`])。最後のドロップから順に掛け、
/// それより前のドロップの音は最後のドロップの最高音を超えない (最後のドロップを曲の山に保つ)。MIDI 96 まで (主題の後半を持ち上げるジャンルは、セクション内の音域 2 オクターブまで)。
/// 編曲の山 (`peaks`) と転回形 (`inversion`) を決めた後に掛ける (頂点の音は同じ音のまま上げ、構成音とはぶつからない)。
/// 乱数は専用の系列
pub(super) fn peak_tensions(p: &Plan, h: &Harm, mel: &mut Mel) {
    let w = p.genre.peak_tension;
    let Some(mt) = mel.tracks.get_mut("lead").filter(|_| w > 0.0) else {
        return;
    };
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "melody-peak");
    let units = MelTrack {
        units: mt.units.clone(),
        ..Default::default()
    };
    let pitch = |n: &Note| mel_pitch(p, &units, n);
    let drops: Vec<&Sec> = p.secs.iter().filter(|s| s.part == Drop).collect();
    let mut cap = i32::MAX;
    for (k, s) in drops.iter().enumerate().rev() {
        let end = s.t() + s.bars as i32 * BAR;
        // 主題の後半を持ち上げるジャンル (`ThemeDef::second`。docs/melody_issues_plan.md M4) は、セクション内の音域を
        // 2 オクターブに収める (持ち上げ・最後のドロップの登りの後に頂点をさらに上げない)
        let cap_range = !p.genre.theme.second.is_empty();
        for ph in 0..s.bars.div_ceil(8) as i32 {
            // 音域は 8 小節ごとに測り直す (前の 8 小節でキメを下げ、後の 8 小節で頂点を上げると 2 オクターブを超える。
            // synthwave の強拍の色のテンション (M6-2) の後に出た)
            let sec: Vec<i32> = mt
                .notes
                .iter()
                .filter(|n| cap_range && (s.t()..end).contains(&n.start))
                .map(&pitch)
                .collect();
            let (lo, hi) = (sec.iter().min().copied(), sec.iter().max().copied());
            let a = s.t() + ph * 8 * BAR;
            let ok = |m: &Note| {
                p.root + pitch(m) <= 96
                    && pitch(m) <= cap
                    && lo.is_none_or(|l| pitch(m) - l <= 24)
                    && hi.is_none_or(|x| x - pitch(m) <= 24)
            };
            melody::peak_tensions(
                &mut rng,
                h,
                &mut mt.notes,
                (a, (a + 8 * BAR).min(end)),
                w,
                &ok,
            );
        }
        if k + 1 == drops.len() {
            cap = mt
                .notes
                .iter()
                .filter(|n| (s.t()..end).contains(&n.start) && n.role != melody::Role::Pickup)
                .map(&pitch)
                .max()
                .unwrap_or(i32::MAX);
        }
    }
}

/// 最後のドロップの主旋律をほぼ全部和音にする確率 (docs/melody.md 6.13)
const HARM_FULL: f64 = 0.25;

/// 盛り上がる箇所だけ、主旋律の数音に下のハモリを重ねて和音にする (docs/melody.md 6.5)。
/// 対象はドロップ (サビ) と、チップチューンの 2 周目の主題 A (Pulse2 がハモらずエコーの区間) だけ。
/// 8 小節フレーズごとに、山 (フレーズの最高音)・長く伸ばす音・頭や終わりの決めの音から点数の高い順に選ぶ。
/// 数は曲の後ろほど多い (最初のドロップはセクションに 1 音、途中のドロップはフレーズに 1 音、最後のドロップは
/// フレーズに 2 音で、山と長い音は 3 和音)。重ねる音は、そのときの三和音の構成音 (根音・3 度・5 度) で、主旋律より下
/// (主旋律がトップノート)、主旋律がコードトーンの音だけに付ける。和音にし始めた音の後続の 1〜2 拍の音も和音のまま続け
/// (平行に動くか、合う音が無ければ伸ばす)、確率でルートを伸ばしたまま上の旋律だけ動かす (docs/melody.md 6.10)。
/// 確率 [`HARM_FULL`] で、最後のドロップは選んだ音だけでなく主旋律のほぼ全部の音を和音にする (docs/melody.md 6.13)。
/// 和音にする範囲は拍に揃える: 対象の音から遡って直近の拍の頭〜次の拍の直前の音も和音にする (docs/melody.md 6.14)。
/// 乱数は専用の系列 (他の選択を変えない)
pub(super) fn harmonize(b: &Builder, p: &Plan, h: &Harm, mel: &mut Mel) {
    let Some(Instrument::Synth(sp)) = b.tracks.iter().find(|t| t.name == "lead").map(|t| &t.inst)
    else {
        return;
    };
    // モノフォニックのリード (ボイス 1) では和音にならない
    if sp.voices < 2 {
        return;
    }
    let chip = p.genre.family == Family::Chip;
    let triad_ok = sp.voices >= 3 && !chip;
    // ユニゾン・デチューンの濃い音色は 3 度で濁りやすいので 6 度・オクターブ・5 度を先に試す。
    // ジャンルの順 (`SoundDef::lead_harm`) があればそれ
    let thick = sp.unison >= 5 && sp.detune >= 0.15;
    let prefs: &[i32] = match p.genre.sound.lead_harm {
        Some(x) => x,
        None if thick => &[-5, -7, -4, -2, -3],
        None => &[-2, -5, -7, -4, -3],
    };
    let targets: Vec<&Sec> = p
        .secs
        .iter()
        .filter(|s| match s.part {
            Drop => true,
            // 2 周目の主題 B は Pulse2 が全体で 3 度下をハモる (layer_copies) ので足さない
            ThemeA => chip && s.kind() == SectionKind::Drop,
            _ => false,
        })
        .collect();
    let Some(lead) = mel.tracks.get("lead") else {
        return;
    };
    // 主旋律との音程: 平行に動く音は 3・4・7・8・9・12 半音、伸ばしたまま主旋律だけ動く音 (斜行) は 3 半音以上で
    // 短 2 度・増 4 度・長 7 度 (とそのオクターブ違い) 以外
    let parallel = |iv: i32| [3, 4, 7, 8, 9, 12].contains(&iv);
    let hold = |iv: i32| iv >= 3 && ![1, 6, 11].contains(&iv.rem_euclid(12));
    // 乱数は専用の系列 (他の選択を変えない)
    let mut rng = Rng::new(p.seed, "harmony-hold");
    // 最後のドロップの主旋律をほぼ全部和音にするか (docs/melody.md 6.13)
    let full = Rng::new(mixed_seed(p.genre, p.seed), "harmony-full").chance(HARM_FULL);
    let mut out: [Vec<Note>; 2] = [vec![], vec![]];
    for (si, s) in targets.iter().enumerate() {
        // 1: 最初のドロップ (セクションに 1 音)、2: 途中 (フレーズに 1 音)、3: 最後 (フレーズに 2 音 + 3 和音)
        let level = if si + 1 == targets.len() {
            3
        } else if si == 0 {
            1
        } else {
            2
        };
        let phrases = (s.bars / 8).max(1) as i32;
        // アシッドのベース (`bass_acid`) は根音の半音下 (7 度) を通るので、そのセクションでは根音を重ねない
        let acid_pls: Vec<&Placement> = b
            .tracks
            .iter()
            .filter(|t| t.name == "bass")
            .flat_map(|t| &t.clips)
            .filter(|pl| {
                pl.param.is_none()
                    && pl.clip.starts_with("bass_acid")
                    && pl.at.bar < s.end()
                    && pl.at.bar + pl.loops > s.at
            })
            .collect();
        let acid = !acid_pls.is_empty();
        // そのうち和音に付いて移らない (`follow: none`。曲の主音の軸で回す) ラインの音のピッチクラス (主音基準)。
        // 和音が動いても鳴り続けるので、ハモリはこれと半音でぶつからない音にする (acid-house。docs/genres/acid-house.md 13 章)
        let axis_pcs: Vec<i32> = acid_pls
            .iter()
            .filter(|pl| pl.follow == Follow::None)
            .filter_map(|pl| b.clips.get(&pl.clip)?.notes.as_ref())
            .flat_map(|seq| seq.0.iter())
            .filter_map(|t| match t {
                crate::score::Token::Note { pitches, .. } => Some(pitches),
                _ => None,
            })
            .flatten()
            .filter_map(|x| match *x {
                crate::score::Pitch::Degree { deg, acc, .. } => {
                    Some((p.scale.semis(deg - 1) + acc).rem_euclid(12))
                }
                _ => None,
            })
            .collect();
        for ph in 0..phrases {
            if level == 1 && ph + 1 < phrases {
                continue;
            }
            let quota = if level == 3 { 2 } else { 1 };
            let (a, e) = (s.t() + ph * 8 * BAR, s.t() + (ph + 1) * 8 * BAR);
            let ns: Vec<&Note> = lead
                .notes
                .iter()
                .filter(|n| (a..e).contains(&n.start) && n.role != melody::Role::Pickup)
                .collect();
            let pitch = |n: &Note| p.root + mel_pitch(p, lead, n);
            let Some(top) = ns.iter().map(|n| pitch(n)).max() else {
                continue;
            };
            let peak = ns.iter().find(|n| pitch(n) == top).map(|n| n.start);
            // 分数コードのベース音 (転回形の 3 度・5 度・7 度) は重ねない (第 1 転回の 3 度の重複を避ける。docs/harmony.md 12.6)
            let slash_pc = |t: i32| {
                let toks: Vec<&str> = p.chords[(t / BAR) as usize].split_whitespace().collect();
                let k = (t % BAR) as usize * toks.len() / BAR as usize;
                Chord::parse(toks[k])
                    .ok()
                    .and_then(|c| c.bass)
                    .map(|(d, a)| (p.scale.semis(d - 1) + a).rem_euclid(12))
            };
            // 主旋律の音 m の下に段 st の音を重ねられるか: そのときの三和音の構成音 (根音・3 度・5 度)、主旋律との
            // 音程 (半音) が iv_ok、MIDI 55 以上、主旋律・構成音と半音でぶつからない、分数コードのベース音でない。
            // ピッチクラスは主音基準 (コードの構成音 c.mask と同じ)
            let fits = |m: &Note, st: i32, iv_ok: &dyn Fn(i32) -> bool| {
                let c = h.chord(m.start);
                let hp = pitch(&Note {
                    step: st,
                    acc: h.alt(m.start, st),
                    ..*m
                });
                let hpc = h.pc(m.start, st);
                let near = |pc: i32| [1, 11].contains(&(hpc - pc).rem_euclid(12));
                h.is_ct(m.start, st)
                    && h.tone_index(m.start, st).is_some_and(|k| k <= 2)
                    && iv_ok(pitch(m) - hp)
                    && hp >= HARM_FLOOR
                    && !near(h.pc(m.start, m.step))
                    && slash_pc(m.start) != Some(hpc)
                    && !(acid && hpc == c.root.rem_euclid(12))
                    && !axis_pcs.iter().any(|&pc| near(pc))
                    && !(0..12).any(|pc| c.mask >> pc & 1 == 1 && near(pc))
            };
            // t の次の拍の頭 (拍の頭ならその位置。和音の区間を拍に揃える。docs/melody.md 6.14)
            let up = |t: i32| (t + 4 * S16 - 1) / (4 * S16) * (4 * S16);
            // t のコードが続く終わり (コードの変わり目か、4 小節ブロックの最後の 8 分 = ベースのアプローチノート)
            let chord_end = |t: i32| {
                let id = h.chord_id(t);
                (t..e)
                    .find(|&x| h.chord_id(x) != id || x.rem_euclid(4 * BAR) >= 4 * BAR - 2 * S16)
                    .unwrap_or(e)
            };
            // 最後のドロップを丸ごと和音にする型: 8 分以上の主旋律の音と、その音から遡って直近の拍の頭〜音の終わりの次の拍の
            // 直前にある音 (16 分を含む。docs/melody.md 6.14) すべてに、前の音と同じ段数の下 (無ければ優先順) の
            // ハモリを平行に付ける。合う音が無ければ同じコードの間は前のハモリを伸ばし、それも無理なら単音のまま。
            // 3 和音の 2 声目は重ねない (連打のユーロビートで重くなりすぎない)。スケール外の音は重ねない
            if level == 3 && full {
                // 息継ぎをずらす弱起 (句の途中) も和音にする
                let head = |t: i32| t >= s.t() + (s.bars as i32 - 1) * BAR;
                let all = lead.notes.iter().filter(|n| {
                    (a..e).contains(&n.start)
                        && (n.role != melody::Role::Pickup
                            || !p.genre.theme.breath.is_empty() && !head(n.start))
                });
                let in_beats = |t: i32| {
                    all.clone().any(|m| {
                        m.len >= 2 * S16 && m.start / (4 * S16) * (4 * S16) <= t && t < up(m.end())
                    })
                };
                let mut v: Vec<Note> = vec![];
                let mut d = prefs[0];
                // 8 分以上の音の数と、そのうち和音にできた数
                let (mut long, mut hit) = (0, 0);
                for &m in all.clone() {
                    let len = m.end().min(chord_end(m.start)) - m.start;
                    if len < S16 || !in_beats(m.start) {
                        continue;
                    }
                    let m = Note { len, ..m };
                    long += (m.len >= 2 * S16) as i32;
                    let ok = |st: i32, iv: &dyn Fn(i32) -> bool| {
                        h.alt(m.start, st) == 0 && fits(&m, st, iv)
                    };
                    if let Some(&nd) = std::iter::once(&d)
                        .chain(prefs)
                        .find(|&&x| ok(m.step + x, &parallel))
                    {
                        d = nd;
                        hit += (m.len >= 2 * S16) as i32;
                        v.push(Note {
                            step: m.step + d,
                            acc: 0,
                            ..m
                        });
                    } else if let Some(last) = v.last_mut().filter(|l| {
                        l.start + l.len == m.start
                            && h.chord_id(m.start) == h.chord_id(l.start)
                            && ok(l.step, &hold)
                    }) {
                        last.len += m.len;
                        hit += (m.len >= 2 * S16) as i32;
                    }
                }
                // 和音にできない音 (同じ音のまま進行の上で繰り返すフックのテンション) が 3 割を超えるときは、ほぼ全部和音の
                // 型にせず、選んだ音だけの型にする
                if hit * 10 >= long * 7 {
                    out[0].extend(v);
                    continue;
                }
            }
            let mut cands: Vec<(i32, Note, Vec<i32>)> = vec![];
            for (i, &&n) in ns.iter().enumerate() {
                let is_peak = Some(n.start) == peak;
                // キメ・最高潮の 7 度・9 度 (`Role::Peak`) にも重ねる (重ねる音は三和音の構成音)
                let chord = n.role == melody::Role::Chord && h.is_ct(n.start, n.step);
                if !(chord || n.role == melody::Role::Peak)
                    || n.start % (4 * S16) != 0
                    || (n.len < 4 * S16 && !is_peak)
                    || n.acc != h.alt(n.start, n.step)
                {
                    continue;
                }
                // メジャー / マイナーの三和音 (7th 付きを含む) の上だけ。sus・dim・aug は彩りなので重ねない
                let c = h.chord(n.start);
                if !c.tones.contains(&7) || !c.tones.iter().any(|&x| x == 3 || x == 4) {
                    continue;
                }
                // コードが変わるところと、4 小節ブロックの最後の 8 分 (ベースのアプローチノート。rhythm::put_bass) で切る
                let id = h.chord_id(n.start);
                let len = (n.start..n.start + n.len)
                    .take_while(|&t| {
                        h.chord_id(t) == id && t.rem_euclid(4 * BAR) < 4 * BAR - 2 * S16
                    })
                    .count() as i32;
                if len < 3 * S16 {
                    continue;
                }
                let Some(&d1) = prefs.iter().find(|&&d| fits(&n, n.step + d, &parallel)) else {
                    continue;
                };
                let mut ds = vec![d1];
                let long = is_peak || n.len >= 8 * S16;
                if level == 3 && triad_ok && long {
                    let pc_of = |d: i32| h.pc(n.start, n.step + d);
                    if let Some(&d2) = prefs.iter().find(|&&d| {
                        d != d1
                            && pc_of(d) != pc_of(d1)
                            && fits(&n, n.step + d, &|iv| parallel(iv) || iv == 5)
                    }) {
                        ds.push(d2);
                    }
                }
                let score = 4 * is_peak as i32
                    + if n.len >= 8 * S16 {
                        2
                    } else {
                        (n.len >= 4 * S16) as i32
                    }
                    + (n.start % BAR == 0) as i32
                    + (i == 0) as i32
                    + (i + 1 == ns.len()) as i32;
                cands.push((score, Note { len, ..n }, ds));
            }
            cands.sort_by_key(|c| (-c.0, c.1.start));
            let mut heads: Vec<(Note, Vec<i32>)> = vec![];
            for (_, n, ds) in cands {
                // 頭どうしは 2 拍以上離し、前の頭の音の終わりから 1 拍は空ける (頭の音が次の頭まで伸びると 2 つの箇所が
                // 続いて 1 つに聞こえる)
                let near =
                    |a: &Note, b: &Note| b.start >= a.start && b.start < a.start + a.len + 4 * S16;
                if heads.len() >= quota
                    || heads.iter().any(|x| {
                        (x.0.start - n.start).abs() < 8 * S16 || near(&x.0, &n) || near(&n, &x.0)
                    })
                {
                    continue;
                }
                heads.push((n, ds));
            }
            heads.sort_by_key(|x| x.0.start);
            for (hi, (n, ds)) in heads.iter().enumerate() {
                // 後続の 1〜2 拍の音も和音のまま (16 分を超える休符で切る)。
                // 確率でルートを伸ばしたまま上だけ動く型 (docs/melody.md 6.10)
                let span = if rng.chance(0.5) { 4 * S16 } else { 8 * S16 };
                let pedal_try = rng.chance(HARM_PEDAL);
                let ce = chord_end(n.start);
                let head_end = ns
                    .iter()
                    .find(|m| m.start == n.start)
                    .map_or(n.start + n.len, |m| m.end());
                // 次に和音にする音の 1 拍前で切る (2 つの箇所が続いて 1 つに聞こえないように)。続ける範囲の終わりは
                // 拍の境目に揃える (docs/melody.md 6.14)
                let lim = heads.get(hi + 1).map_or(e, |x| x.0.start - 4 * S16);
                let we = up(head_end + span).min(lim);
                let mut follow: Vec<Note> = vec![];
                let mut t = head_end;
                // 頭の音をコードの変わり目・ブロックの終わりで切ったときは続けない
                let cut_head = n.start + n.len < head_end;
                for &&m in ns
                    .iter()
                    .filter(|m| !cut_head && m.start >= head_end && m.start < we)
                {
                    let len = m.end().min(chord_end(m.start)).min(lim) - m.start;
                    // 16 分を超える休符で止めるのは次の拍に入ってから (同じ拍の中の音は和音にする)
                    if (m.start - t > S16 && m.start >= up(t)) || len < S16 {
                        break;
                    }
                    t = m.end();
                    follow.push(Note { len, ..m });
                    // 途中で切った音の後は続けない (箇所が途切れて 2 つに聞こえる)
                    if len < m.len {
                        break;
                    }
                }
                // ルートを伸ばす型は同じコードの間だけ
                let root = (1..=9)
                    .map(|k| n.step - k)
                    .find(|&st| h.tone_index(n.start, st) == Some(0) && fits(n, st, &hold));
                let under: Vec<&Note> = follow
                    .iter()
                    .take_while(|m| m.start < ce && root.is_some_and(|r| fits(m, r, &hold)))
                    .collect();
                let mut v: Vec<Note> = vec![];
                // 和音にした主旋律の終わり
                let mut covered = n.start + n.len;
                match root {
                    Some(r) if pedal_try && !under.is_empty() => {
                        let end = under.last().map_or(n.start + n.len, |m| m.start + m.len);
                        covered = end.min(ce);
                        v.push(Note {
                            step: r,
                            acc: h.alt(n.start, r),
                            len: end.min(ce) - n.start,
                            ..*n
                        });
                    }
                    _ => {
                        let mut d = ds[0];
                        v.push(Note {
                            step: n.step + d,
                            acc: h.alt(n.start, n.step + d),
                            ..*n
                        });
                        for m in &follow {
                            let last = *v.last().unwrap();
                            if let Some(&nd) = std::iter::once(&d)
                                .chain(prefs)
                                .find(|&&x| fits(m, m.step + x, &parallel))
                            {
                                d = nd;
                                v.push(Note {
                                    step: m.step + d,
                                    acc: h.alt(m.start, m.step + d),
                                    ..*m
                                });
                            } else if m.start == last.start + last.len
                                && h.chord_id(m.start) == h.chord_id(last.start)
                                && fits(m, last.step, &hold)
                            {
                                v.last_mut().unwrap().len += m.len;
                            } else {
                                break;
                            }
                            covered = m.end();
                        }
                    }
                }
                // 拍の途中で止まって同じ拍に和音にしない音が残るときは、その拍の頭まで戻す (頭の音のハモリは残す)
                if ns
                    .iter()
                    .any(|m| m.start >= covered && m.start < up(covered))
                {
                    let cut = (covered / (4 * S16) * (4 * S16)).max(n.start + n.len);
                    v.retain(|x| x.start < cut);
                    for x in &mut v {
                        x.len = x.len.min(cut - x.start);
                    }
                }
                // ルートを伸ばす型で 1 声目がこの音になっていれば、同じ高さなので足さない
                let first = v.first().map(|x| x.step);
                out[0].extend(v);
                if let Some(&d) = ds.get(1)
                    && first != Some(n.step + d)
                {
                    let st = n.step + d;
                    out[1].push(Note {
                        step: st,
                        acc: h.alt(n.start, st),
                        ..*n
                    });
                }
            }
        }
    }
    let units: Vec<_> = lead.units.clone();
    for (k, notes) in out.into_iter().enumerate() {
        if notes.is_empty() {
            continue;
        }
        let name = HARM_TRACKS[k];
        let units = units.iter().map(|u| (u.0, u.1, name, u.3)).collect();
        mel.tracks.insert(name, MelTrack { notes, units });
    }
}

/// ユーロビートの 1 オクターブ上げた A メロ・サビ (docs/genres/eurobeat.md 8.8) の仕上げ: 作曲の後の手直し (山の上げ・
/// テンション) で `EURO_CEIL` を超えた音を 1 オクターブ下へ折り返す (ハモリ・刻み・下支えの前に呼ぶ)
pub(super) fn fold_euro(p: &Plan, mel: &mut Mel) {
    if p.genre.family != Family::Euro {
        return;
    }
    let deg = p.scale.intervals().len() as i32;
    for name in ["lead", "vox"] {
        let Some(mt) = mel.tracks.get(name) else {
            continue;
        };
        let hi: Vec<bool> = mt
            .notes
            .iter()
            .map(|n| p.root + mel_pitch(p, mt, n) > EURO_CEIL)
            .collect();
        let mt = mel.tracks.get_mut(name).unwrap();
        for (n, hi) in mt.notes.iter_mut().zip(hi) {
            n.step -= deg * hi as i32;
        }
    }
}

/// 刻みの型 (`chop_euro`): (元の音の長さ (16 分の数), 刻んだ長さの列, 各打の動き)。動き: 0 = 元の音、1 = 次の音へ
/// 向かう音 (最後の打だけ。次の音が 2 段先なら経過音、同じ高さなら刺繍音、ほかは 3 度のコードトーン)、2 = 刺繍音 (次の打で
/// 元の音へ戻る)。サブリフ (16 分の粒を 8 分で区切る) の刻み方に寄せて、16 分・付点 8 分 + 16 分・16 分のシンコペーション・
/// 3+3+2 を混ぜる (docs/genres/eurobeat.md 8.9)。[`CHOP_DOT`] の番号は付点 8 分 + 16 分で始まる型
const CHOP_CELLS: [(i32, &[i32], &[u8]); 12] = [
    (2, &[1, 1], &[0, 1]),
    (3, &[2, 1], &[0, 1]),
    (3, &[1, 2], &[0, 1]),
    (4, &[3, 1], &[0, 1]),
    (4, &[1, 2, 1], &[0, 2, 0]),
    (4, &[2, 1, 1], &[0, 2, 0]),
    (6, &[3, 3], &[0, 1]),
    (8, &[3, 3, 2], &[0, 2, 0]),
    (8, &[3, 1, 4], &[0, 2, 0]),
    (6, &[3, 1, 2], &[0, 2, 0]),
    (12, &[3, 1, 8], &[0, 2, 0]),
    (16, &[3, 1, 12], &[0, 2, 0]),
];
const CHOP_DOT: [usize; 5] = [3, 8, 9, 10, 11];
/// 刻む割合 (A メロ・B メロ・サビの前の小節・サビの後ろの小節。刻める音のうち)
const CHOP_RATE: [f64; 4] = [0.4, 0.6, 0.9, 0.45];
/// 刻んだ音のうち、動かさずに同じ高さを続ける (連打) 割合 (ユーザーの指摘: 同じ高さはある程度避ける。2〜3 割)。
/// 動かせる音が無い打も連打・伸ばす音になるので、16 分で続く 2 打のうち同じ高さは A 0.14・B 0.17・サビ 0.21 (10 曲)
const CHOP_SAME: [f64; 4] = [0.25, 0.1, 0.2, 0.2];

/// ユーロビートの主旋律を、元の音の高さの線 (骨格) を保ったまま、サブリフのように一部だけ 16 分・付点のリズムに刻む
/// (docs/melody.md 6.12・6.15、docs/genres/eurobeat.md 8.8・8.9)。
/// - 対象: A メロ・B メロ (vox)、サビ (lead) のコードトーンの音。落ちサビ (keys)・アウフタクト・ハモリの付いた音・
///   句末の音 (2 小節の単位の最後の音と、後ろに 8 分以上の休符がある音) は刻まない。A メロとサビは 2 分以上の音 (強拍の伸ばす音) も刻まない
/// - 2 小節の単位の中の位置と長さが同じ音をまとめて 1 つの枠とし、区間 (A・B・サビの前の小節・後ろの小節) ごとに枠の
///   [`CHOP_RATE`] を選んで刻む (同じ位置の音は同じ型: 2 小節の動機)。区分ごとに 4 分の枠があれば 1 つは付点 8 分 + 16 分
///   にする。2・4 拍目の頭の刻まない 8 分 + 8 分は、2 音を付点 8 分 + 16 分にする (高さは同じ)
/// - 刻んだ 2 打目以降の高さ: [`CHOP_CELLS`] の動き。経過音・刺繍音は 16 分の裏でコードと半音でぶつからない音階の音
///   (8 分の頭はコードトーン)、3 度の跳びはコードトーンだけ、区間の元の音域の中だけ。続く音 (刺繍音は戻る元の音) が
///   コードトーンのときだけ動かす (次の経過音などの前後の繋がりを崩さない)。無ければ A・B メロは前の打を伸ばし、
///   サビは連打。[`CHOP_SAME`] の割合で同じ高さの連打 (`Role::Repeat`)。同じ高さは 2 つまで。最初の打は元の音
pub(super) fn chop_euro(p: &Plan, h: &Harm, mel: &mut Mel) {
    if p.genre.family != Family::Euro {
        return;
    }
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "euro-chop");
    let harmed: std::collections::BTreeSet<i32> = HARM_TRACKS
        .iter()
        .filter_map(|x| mel.tracks.get(*x))
        .flat_map(|mt| mt.notes.iter().map(|n| n.start))
        .collect();
    let ok =
        |t: i32, st: i32| h.is_ct(t, st) || (t % (2 * S16) != 0 && !h.rubs(t, st) && !h.color(t));
    for (name, parts) in [("vox", &[AMelo, BMelo][..]), ("lead", &[Drop][..])] {
        let Some(mt) = mel.tracks.get_mut(name) else {
            continue;
        };
        mt.notes.sort_by_key(|n| n.start);
        let notes = mt.notes.clone();
        // 各音の (区間の番号, 区分 (0〜3), 2 小節の単位の頭, 刻めるか)
        let info: Vec<Option<(usize, usize, i32)>> = notes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let si = p.secs.iter().position(|s| {
                    parts.contains(&s.part)
                        && (s.t()..s.t() + s.bars as i32 * BAR).contains(&n.start)
                })?;
                let s = &p.secs[si];
                let unit = s.t() + (n.start - s.t()) / (2 * BAR) * 2 * BAR;
                let next = notes.get(i + 1).filter(|x| x.start < unit + 2 * BAR);
                let end_of_phrase = next.is_none_or(|x| x.start - n.end() >= 2 * S16);
                let long = s.part != BMelo && n.len >= 8 * S16;
                let short = s.part == BMelo && n.len < 4 * S16;
                let k = match s.part {
                    AMelo => 0,
                    BMelo => 1,
                    _ => 2 + (n.start - unit >= BAR) as usize,
                };
                let can = n.role != melody::Role::Pickup
                    && !end_of_phrase
                    && !long
                    && !short
                    && !harmed.contains(&n.start)
                    // 骨格の音 (コードトーン) だけ刻む (経過音などの前後の繋がりを崩さない)
                    && h.is_ct(n.start, n.step)
                    && CHOP_CELLS.iter().any(|c| c.0 * S16 == n.len);
                can.then_some((si, k, unit))
            })
            .collect();
        // 枠 (区分, 単位の中の位置, 長さ) を区分ごとに出た順に並べ、割合だけ選んで型を決める
        let mut slots: [Vec<(i32, i32)>; 4] = Default::default();
        for (n, x) in notes.iter().zip(&info) {
            if let Some((_, k, unit)) = x {
                let key = (n.start - unit, n.len);
                if !slots[*k].contains(&key) {
                    slots[*k].push(key);
                }
            }
        }
        let mut pick: BTreeMap<(usize, i32, i32), usize> = BTreeMap::new();
        for (k, v) in slots.iter().enumerate() {
            let mut idx: Vec<usize> = (0..v.len()).collect();
            for a in (1..idx.len()).rev() {
                idx.swap(a, rng.below(a + 1));
            }
            let want = (v.len() as f64 * CHOP_RATE[k]).round() as usize;
            for &a in idx.iter().take(want) {
                let (pos, len) = v[a];
                let cands: Vec<usize> = (0..CHOP_CELLS.len())
                    .filter(|&c| CHOP_CELLS[c].0 * S16 == len)
                    .collect();
                pick.insert((k, pos, len), *rng.pick(&cands));
            }
            // 付点 8 分 + 16 分が無ければ、4 分以上の枠の 1 つを付点で始める (選んだ割合の外でも)
            if !pick.iter().any(|(x, c)| x.0 == k && CHOP_DOT.contains(c))
                && let Some((a, c)) = idx.iter().find_map(|&a| {
                    CHOP_DOT
                        .iter()
                        .find(|&&c| CHOP_CELLS[c].0 * S16 == v[a].1)
                        .map(|&c| (a, c))
                })
            {
                pick.insert((k, v[a].0, v[a].1), c);
            }
        }
        // 4 分・2 分の枠が無く付点が無い区分 (サビは 8 分が主) は、2・4 拍目の頭の 8 分 + 8 分を 1 組だけ刻まずに残し、
        // 付点 8 分 + 16 分にする (下の組の規則)
        for k in 0..4 {
            if pick.iter().any(|(x, c)| x.0 == k && CHOP_DOT.contains(c)) {
                continue;
            }
            let pair = notes.windows(2).zip(&info).find_map(|(w, x)| {
                let &Some((_, kk, unit)) = x else {
                    return None;
                };
                (kk == k
                    && w[0].len == 2 * S16
                    && (w[0].start - unit) % (4 * S16) == 0
                    && (w[0].start - unit) / (4 * S16) % 2 == 1
                    && w[1].start == w[0].end()
                    && w[1].len == 2 * S16
                    && w[1].role != melody::Role::Pickup)
                    .then_some((w[0].start - unit, w[1].start - unit))
            });
            if let Some((a, b)) = pair {
                pick.remove(&(k, a, 2 * S16));
                pick.remove(&(k, b, 2 * S16));
            }
        }
        let range: BTreeMap<usize, (i32, i32)> =
            notes
                .iter()
                .zip(&info)
                .fold(BTreeMap::new(), |mut m, (n, x)| {
                    if let Some((si, ..)) = x {
                        let e = m.entry(*si).or_insert((n.step, n.step));
                        *e = (e.0.min(n.step), e.1.max(n.step));
                    }
                    m
                });
        let mut same: BTreeMap<(usize, i32, i32, i32), bool> = BTreeMap::new();
        let mut out: Vec<Note> = Vec::with_capacity(notes.len() * 2);
        let mut skip = false;
        for (i, n) in notes.iter().enumerate() {
            if std::mem::take(&mut skip) {
                continue;
            }
            let Some((si, k, unit)) = info[i] else {
                out.push(*n);
                continue;
            };
            let Some(&c) = pick.get(&(k, n.start - unit, n.len)) else {
                // 拍の頭の 8 分 + 8 分 (刻まない 2 音) は、2・4 拍目なら付点 8 分 + 16 分に (高さはそのまま)
                // 16 分の後ろの音が同じ高さなら付点にしない (16 分の連打になる)
                let after = notes.get(i + 2);
                let pair = notes.get(i + 1).filter(|x| {
                    after.is_none_or(|y| y.start > x.end() || y.step != x.step)
                        && n.len == 2 * S16
                        && n.start % (4 * S16) == 0
                        && x.start == n.end()
                        && x.len == 2 * S16
                        && x.role != melody::Role::Pickup
                        && !pick.contains_key(&(k, x.start - unit, x.len))
                });
                match pair {
                    Some(x) if (n.start - unit) / (4 * S16) % 2 == 1 => {
                        out.push(Note { len: 3 * S16, ..*n });
                        out.push(Note {
                            start: x.start + S16,
                            len: S16,
                            ..*x
                        });
                        skip = true;
                    }
                    _ => out.push(*n),
                }
                continue;
            };
            let (lo, hi) = range[&si];
            let d_next = notes.get(i + 1).map(|x| x.step - n.step);
            let (_, lens, moves) = CHOP_CELLS[c];
            let mut t = n.start;
            for (&l, &m) in lens.iter().zip(moves) {
                let cands = chop_moves(m, d_next);
                // 動かすのは、続く音 (刺繍音は次の打で戻る元の音、最後の打は次の音) がコードトーンのときだけ (次の音の
                // 前後の繋がりを崩さない)
                let resolved = if m == 2 {
                    h.is_ct(t + l * S16, n.step)
                } else {
                    notes.get(i + 1).is_some_and(|x| h.is_ct(x.start, x.step))
                };
                let fits = |&(d, ct): &(i32, bool)| {
                    let st = n.step + d;
                    (lo..=hi).contains(&st)
                        && resolved
                        && (m != 1 || leap_ok(d, d_next))
                        && if ct { h.is_ct(t, st) } else { ok(t, st) }
                };
                // 同じ高さが続く打の数 (この打を連打にしたとき。次の音が同じ高さなら足す)。3 つ続く連打は作らない
                let run = out
                    .iter()
                    .rev()
                    .take_while(|x| x.step == n.step && x.acc == n.acc)
                    .count()
                    + 1
                    + (d_next == Some(0)) as usize;
                let repeat = (run <= 2).then_some((0, melody::Role::Repeat));
                // None は前の打を伸ばす (刻みを 1 つ減らす)
                let pick = match m {
                    0 if t == n.start => Some((0, n.role)),
                    // 刺繍音から元の音へ戻る打 (刺繍音を置けずに伸ばしたなら、続けて伸ばす)
                    0 if out
                        .last()
                        .is_some_and(|x| x.start >= n.start && x.step == n.step) =>
                    {
                        None
                    }
                    0 => Some((0, n.role)),
                    // 連打にするかは枠と打ごとに 1 度だけ決める (同じ位置の音は同じリズム)
                    _ if *same
                        .entry((k, n.start - unit, n.len, t - n.start))
                        .or_insert_with(|| rng.chance(CHOP_SAME[k])) =>
                    {
                        repeat
                    }
                    _ => match cands.iter().find(|x| fits(x)) {
                        // 動かせる音が無ければ、A・B メロは前の打を伸ばし、サビは連打 (サビの 2 小節の動機を保つ)
                        None => repeat.filter(|_| k >= 2),
                        Some(&(d, ct)) => {
                            let role = match (ct, m) {
                                (true, _) => melody::Role::Chord,
                                (false, 1) if d_next != Some(0) => melody::Role::Passing,
                                _ => melody::Role::Neighbor,
                            };
                            Some((d, role))
                        }
                    },
                };
                let Some((d, role)) = pick else {
                    if let Some(x) = out.last_mut() {
                        x.len += l * S16;
                    }
                    t += l * S16;
                    continue;
                };
                out.push(Note {
                    start: t,
                    len: l * S16,
                    step: n.step + d,
                    acc: if d == 0 { n.acc } else { h.alt(t, n.step + d) },
                    role,
                    ..*n
                });
                t += l * S16;
            }
        }
        mt.notes = if name == "vox" {
            verse_riff(p, h, &notes, out)
        } else {
            out
        };
    }
}

/// B メロの刻みの型 (2 小節): 表拍の 8 分を主に、16 分を少し混ぜて休符で区切る (docs/genres/eurobeat.md 15 章)。
/// 前半 4 小節の型と、詰めた後半の型
const B_CELLS: [(&str, &str); 4] = [
    (
        "x.x.x...x.x.xx..x.x.x...x.x.x...",
        "x.x.xx..x.x.xx..x.x.xx..x.x.x...",
    ),
    (
        "x.xxx...x.x.x...x.xxx...x...x...",
        "x.xxx.x.x.x.x...x.xxx.x.x...x...",
    ),
    (
        "x...x.x.x.xxx...x...x.x.x.x.....",
        "x.x.x.x.x.xxx...x.x.x.x.x.xx....",
    ),
    (
        "x.x...xxx.x.x...x.x...xxx.x.....",
        "x.x.x.xxx.x.x...x.x.x.xxx.x.....",
    ),
];
/// B メロの最後の小節: 刻んでから伸ばし、サビのアウフタクトの場所を空ける
const B_LAST: &str = "x.xxx-------....";

/// ユーロビートの A メロ・B メロ (`vox`) を、リフのような短い刻みにする (docs/genres/eurobeat.md 15 章)。伸ばすのは 8 小節の
/// 最後の音だけ。`line` は刻む前、`chopped` は `chop_euro` の後の音。
/// - A メロ: 刻んだ線の音を 16 分 (拍の頭は 8 分) で切り、伸ばしていた所には食いの音を足す。4 小節目の終わりは休符にする
/// - B メロ: 上がっていく骨格 (`pre_chorus`) はそのままに、その高さと下の構成音を [`B_CELLS`] の型で刻む
fn verse_riff(p: &Plan, h: &Harm, line: &[Note], chopped: Vec<Note>) -> Vec<Note> {
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "euro-verse");
    let (cell, shapes) = (*rng.pick(&B_CELLS), [rng.below(3), rng.below(3)]);
    let pickup = |n: &Note| n.role == melody::Role::Pickup;
    let sec = |t: i32| {
        (p.secs.iter().filter(|s| matches!(s.part, AMelo | BMelo)))
            .find(|s| (s.t()..s.t() + s.bars as i32 * BAR).contains(&t))
    };
    // `from` から下へ `k` 番目の構成音。`floor` より下になるなら、上へ `k` 番目
    let near = |t: i32, from: i32, k: usize, floor: i32| {
        let nth = |d: i32| {
            (1..=9)
                .map(|x| from + d * x)
                .filter(|&x| x >= floor && h.is_ct(t, x))
                .nth(k)
        };
        nth(-1).or_else(|| nth(1)).unwrap_or(from)
    };
    let hit = |t: i32, len: i32, step: i32, n: &Note| Note {
        start: t,
        len,
        step,
        acc: h.alt(t, step),
        role: melody::Role::Chord,
        ..*n
    };
    let mut out: Vec<Note> = (chopped.iter())
        .filter(|n| pickup(n) || sec(n.start).is_none())
        .map(|n| Note {
            // 弱起も伸ばさない
            len: match sec(n.start) {
                Some(_) => n.len.min(2 * S16),
                None => n.len,
            },
            ..*n
        })
        .collect();
    for s in (p.secs.iter()).filter(|s| matches!(s.part, AMelo | BMelo)) {
        let (a, e) = (s.t(), s.t() + s.bars as i32 * BAR);
        let within = |v: &[Note]| -> Vec<Note> {
            (v.iter().filter(|n| !pickup(n) && (a..e).contains(&n.start)))
                .copied()
                .collect()
        };
        if s.part == AMelo {
            let v = within(&chopped);
            let steps = || v.iter().map(|n| n.step);
            let (lo, hi) = (steps().min().unwrap_or(0), steps().max().unwrap_or(0));
            for (i, n) in v.iter().enumerate() {
                let Some(x) = v.get(i + 1) else {
                    out.push(*n);
                    continue;
                };
                let cut = |t: i32| if t % (4 * S16) == 0 { 2 * S16 } else { S16 };
                out.push(Note {
                    len: n.len.min(cut(n.start)),
                    ..*n
                });
                // 4 小節目の終わりは休む
                if (n.start - a) / (4 * BAR) != (x.start - a) / (4 * BAR) {
                    continue;
                }
                let mut prev = n.step;
                for t in (n.start + 3 * S16..=x.start - S16).step_by(3 * S16 as usize) {
                    if n.len < 4 * S16 || t >= n.end() {
                        break;
                    }
                    // 次の音へ寄る構成音 (前後の音と違う高さで、元の線の音域の中)
                    let Some(step) = [1, -1, 2, -2, 3, -3]
                        .into_iter()
                        .map(|d| prev + if x.step < prev { -d } else { d })
                        .find(|&c| c != x.step && (lo..=hi).contains(&c) && h.is_ct(t, c))
                    else {
                        continue;
                    };
                    out.push(hit(t, S16, step, n));
                    prev = step;
                }
            }
            continue;
        }
        let v = within(line);
        if v.is_empty() {
            continue;
        }
        // 骨格の最低音から 2 段下まで (低い音へ離れすぎると、サビの弱起までの音域が広がる)
        let floor = v.iter().map(|n| n.step).min().unwrap_or(0) - 2;
        let below = |t: i32, from: i32, k: usize| near(t, from, k, floor);
        let bars = s.bars as i32;
        let mut k = 0;
        let mut owner = usize::MAX;
        for b in 0..bars {
            let half = (2 * b / bars) as usize;
            let row = if b == bars - 1 {
                B_LAST
            } else {
                let x = if half == 0 { cell.0 } else { cell.1 };
                &x[(b % 2) as usize * 16..][..16]
            };
            for n in melody::parse_cell(row, a + b * BAR, 0) {
                let i = v.partition_point(|x| x.start <= n.start).max(1) - 1;
                if i != owner {
                    (owner, k) = (i, 0);
                }
                let top = v[i].step;
                let last = n.len > 2 * S16;
                let step = match (shapes[half], k % 4) {
                    _ if last => top,
                    // 低い音との往復
                    (0, 0 | 2) => top,
                    (0, _) => below(n.start, top, 0),
                    // 下から上がる
                    (1, k) => [
                        below(n.start, top, 1),
                        below(n.start, top, 0),
                        top,
                        below(n.start, top, 0),
                    ][k],
                    // 下りて戻る
                    (_, k) => [
                        top,
                        below(n.start, top, 0),
                        below(n.start, top, 1),
                        below(n.start, top, 0),
                    ][k],
                };
                // 骨格の音が途中で変わったコードから外れたら、下の構成音
                let step = if h.is_ct(n.start, step) {
                    step
                } else {
                    below(n.start, step, 0)
                };
                let on = n.start % (4 * S16) == 0;
                let len = if last || on { n.len.max(2 * S16) } else { S16 };
                out.push(hit(n.start, len, step, &v[i]));
                k += 1;
            }
        }
    }
    out.sort_by_key(|n| n.start);
    // 次の音に掛からないように切る
    for i in 1..out.len() {
        let t = out[i].start;
        let n = &mut out[i - 1];
        n.len = n.len.min(t - n.start);
    }
    out
}

/// 元の音から `d` 段動かした打から、次の音 (元の音から `next` 段) までが、1 オクターブを超えて広がらない
fn leap_ok(d: i32, next: Option<i32>) -> bool {
    next.is_none_or(|x| (x - d).abs() <= x.abs().max(7))
}

/// 刻んだ打の動き `m` ([`CHOP_CELLS`]) の候補 (元の音からの段, コードトーンに限るか)。`next` は次の音までの段
fn chop_moves(m: u8, next: Option<i32>) -> &'static [(i32, bool)] {
    match (m, next) {
        (1, Some(2)) => &[(1, false), (2, true), (-2, true)],
        (1, Some(-2)) => &[(-1, false), (-2, true), (2, true)],
        (1, Some(0)) | (2, _) => &[(1, false), (-1, false), (2, true), (-2, true)],
        _ => &[(2, true), (-2, true)],
    }
}

/// サビの線 `line` (刻む前) の高さを、刻み終えた別の線 `rhythm` の打点と長さに載せる (`chop_euro` の代わり。docs/melody.md 6.28)。
/// サビの外は `line` のまま。元の音の中の最初の打は元の音、2 打目以降は `chop_euro` と同じ動き (刺繍音・次の音へ向かう音) にし、
/// 置ける音が無ければ同じ高さの連打 (3 つ目になるなら近くのコードトーン)
pub(super) fn follow_rhythm(p: &Plan, h: &Harm, line: &[Note], rhythm: &[Note]) -> Vec<Note> {
    let drop = |n: &Note| {
        (p.secs.iter().filter(|s| s.part == Drop))
            .any(|s| (s.t()..s.t() + s.bars as i32 * BAR).contains(&n.start))
    };
    let mut line = line.to_vec();
    line.sort_by_key(|n| n.start);
    let mut out: Vec<Note> = line.iter().filter(|n| !drop(n)).copied().collect();
    let beats: Vec<Note> = rhythm.iter().filter(|n| drop(n)).copied().collect();
    let line: Vec<Note> = line.into_iter().filter(|n| drop(n)).collect();
    // 打ごとの元の音 (打の頭で鳴っているか、直前に始まった音)
    let owner: Vec<usize> = beats
        .iter()
        .map(|t| line.partition_point(|n| n.start <= t.start).max(1) - 1)
        .collect();
    let mut v: Vec<Note> = vec![];
    for (i, t) in beats.iter().enumerate() {
        let Some(&n) = line.get(owner[i]) else {
            continue;
        };
        let put = |step: i32, role: melody::Role| Note {
            start: t.start,
            len: t.len,
            step,
            acc: h.alt(t.start, step),
            role,
            ..n
        };
        if i == 0 || owner[i - 1] != owner[i] {
            // 打の途中で解決する音 (頂点の倚音を割った後半) は打点を足せないので、解決の音だけを鳴らす
            let late = line[owner[i] + 1..]
                .iter()
                .enumerate()
                .take_while(|(_, x)| x.start < t.start + t.len)
                .find(|(k, _)| !owner.contains(&(owner[i] + 1 + k)))
                .map(|(_, x)| x)
                .filter(|x| !h.is_ct(n.start, n.step) && h.is_ct(t.start, x.step));
            v.push(late.map_or(
                Note {
                    start: t.start,
                    len: t.len,
                    ..n
                },
                |x| put(x.step, melody::Role::Chord),
            ));
            continue;
        }
        let next = line
            .get(owner[i] + 1)
            .filter(|x| x.start - n.end() < 4 * S16);
        let last = owner.get(i + 1) != Some(&owner[i]);
        let run = v.iter().rev().take_while(|x| x.step == n.step).count();
        let back = v.last().is_some_and(|x| x.step != n.step);
        let resolved = if last {
            next.is_some_and(|x| h.is_ct(x.start, x.step))
        } else {
            h.is_ct(beats[i + 1].start, n.step)
        };
        let to = next.map(|x| x.step - n.step);
        let same = to == Some(0) && last;
        let again = put(n.step, melody::Role::Repeat);
        let stable = h.is_ct(t.start, n.step);
        let tune = || {
            let m = if last { 1 } else { 2 };
            let c = chop_moves(m, to).iter().find(|&&(d, ct)| {
                let s = n.step + d;
                resolved
                    && (!last || leap_ok(d, to))
                    && (h.is_ct(t.start, s)
                        || !ct
                            && stable
                            && t.start % (2 * S16) != 0
                            && !h.rubs(t.start, s)
                            && !h.color(t.start))
            })?;
            let s = n.step + c.0;
            Some(put(
                s,
                if h.is_ct(t.start, s) {
                    melody::Role::Chord
                } else if last && !same {
                    melody::Role::Passing
                } else {
                    melody::Role::Neighbor
                },
            ))
        };
        v.push(if back && stable {
            // 刺繍音から元の音へ戻る
            put(n.step, melody::Role::Chord)
        } else if t.role == melody::Role::Repeat && stable && run + (same as usize) < 2 {
            again
        } else if let Some(x) = tune() {
            x
        } else if run + (same as usize) < 2 {
            again
        } else {
            [2, -2, 1, -1, 3, -3]
                .into_iter()
                .map(|d| n.step + d)
                .find(|&s| h.is_ct(t.start, s))
                .map_or(again, |s| put(s, melody::Role::Chord))
        });
    }
    out.extend(v);
    out.sort_by_key(|n| n.start);
    out
}

/// サビごとの主旋律 (`lead`) の音域 (半音) の最大
pub(super) fn lead_range(p: &Plan, mel: &Mel) -> i32 {
    let Some(mt) = mel.tracks.get("lead") else {
        return 0;
    };
    (p.secs.iter().filter(|s| s.part == Drop))
        .filter_map(|s| {
            let r = s.t()..s.t() + s.bars as i32 * BAR;
            let v =
                || (mt.notes.iter().filter(|n| r.contains(&n.start))).map(|n| mel_pitch(p, mt, n));
            Some(v().max()? - v().min()?)
        })
        .max()
        .unwrap_or(0)
}

/// サビの小節の繰り返し (続く同じ音はまとめ、3 音に満たない小節は数えない): (前の 4 小節までのどれかと同じ高さの並びの小節の数,
/// 前の 16 小節までの同じリズムの小節との組のうち、上がり下がりの並びも同じ組の割合)
pub(super) fn drop_repeats(p: &Plan, v: &[Note]) -> (usize, f64) {
    let bar = |b: i32| -> (Vec<i32>, Vec<i32>) {
        let mut x: Vec<(i32, i32)> = (v.iter().filter(|n| n.start.div_euclid(BAR) == b))
            .map(|n| (n.start - b * BAR, n.step))
            .collect();
        x.dedup_by_key(|x| x.1);
        x.into_iter().unzip()
    };
    let dirs = |x: &[i32]| -> Vec<i32> { x.windows(2).map(|w| (w[1] - w[0]).signum()).collect() };
    let (mut same, mut pairs, mut like) = (0, 0, 0);
    for s in p.secs.iter().filter(|s| s.part == Drop) {
        let a = s.t() / BAR;
        let bars: Vec<_> = (a..a + s.bars as i32).map(bar).collect();
        for (i, x) in bars.iter().enumerate().filter(|(_, x)| x.0.len() >= 3) {
            same += (bars[i.saturating_sub(4)..i].iter()).any(|y| y.1 == x.1) as usize;
            for y in bars[i.saturating_sub(16)..i].iter().filter(|y| y.0 == x.0) {
                pairs += 1;
                like += (dirs(&y.1) == dirs(&x.1)) as usize;
            }
        }
    }
    (same, like as f64 / pairs.max(1) as f64)
}

/// ハモリ (harm・harmb) の鳴る区間 ([頭, 終わり))
fn harm_spans(mel: &Mel) -> Vec<(i32, i32)> {
    HARM_TRACKS
        .iter()
        .filter_map(|n| mel.tracks.get(n))
        .flat_map(|mt| mt.notes.iter().map(|n| (n.start, n.end())))
        .collect()
}

/// 主旋律の音 `n` の下に段 `st` の音を置けるか (下支え・分散和音で共通): そのときのコードの構成音 (dim / sus はその構成音、
/// 借用和音のスケール外の構成音は除く)、主旋律の 3〜9 半音下 (増 4 度を除く)、[`UNDER_FLOOR`] 以上、主旋律・構成音と
/// 半音でぶつからない、分数コードのベース音でない
fn below_tone_ok(p: &Plan, h: &Harm, mt: &MelTrack, n: &Note, st: i32) -> bool {
    let pitch = |x: &Note| p.root + mel_pitch(p, mt, x);
    let top = pitch(n);
    let hp = pitch(&Note {
        step: st,
        acc: h.alt(n.start, st),
        ..*n
    });
    let hpc = h.pc(n.start, st);
    let c = h.chord(n.start);
    let near = |x: i32, y: i32| [1, 11].contains(&(x - y).rem_euclid(12));
    let toks: Vec<&str> = p.chords[(n.start / BAR) as usize]
        .split_whitespace()
        .collect();
    let k = (n.start % BAR) as usize * toks.len() / BAR as usize;
    let slash = Chord::parse(toks[k])
        .ok()
        .and_then(|c| c.bass)
        .map(|(d, a)| (p.scale.semis(d - 1) + a).rem_euclid(12));
    h.is_ct(n.start, st)
        && (3..=9).contains(&(top - hp))
        && top - hp != 6
        && hp >= UNDER_FLOOR
        && !near(hpc, top)
        && slash != Some(hpc)
        && !(0..12).any(|pc| c.mask >> pc & 1 == 1 && near(hpc, pc))
}

/// 連打を分散和音にする展開の出る曲の割合
const SPREAD_CHANCE: f64 = 0.5;
/// 分散和音の形: 拍の中の 2・3・4 番目の 16 分に置く音 (旋律の下に置ける構成音を上から 0, 1, 2 と数えた番号。
/// 足りなければいちばん下)。折り返し (E C G C)・下行 (E C G G、3 音あれば E C A G)・1 音飛ばし (E G C G)
const SPREAD_SHAPES: [[usize; 3]; 3] = [[0, 1, 0], [0, 1, 2], [1, 0, 1]];
/// 分散した音の強さ (連打の弱い打 70〜74 より弱い。旋律の音がいちばん強い)
pub(super) const SPREAD_VEL: u8 = 66;
/// 分散した音を入れる Mel のトラックと、元の主旋律の Mel のトラック (鳴らすトラックも同じ)
pub(super) const SPREAD_TRACKS: [(&str, &str); 1] = [("spread", "lead")];

/// 分散和音にする曲の形と対象 (true = vox、false = サビの lead)。出ない曲は None。`spread_euro` と `chop_euro`
/// (vox を分散和音にする曲は 16 分の動きを付けない) が同じ判定を使う
fn spread_plan(p: &Plan) -> Option<[usize; 3]> {
    if p.genre.family != Family::Euro {
        return None;
    }
    let mut rng = Rng::new(mixed_seed(p.genre, p.seed), "euro-spread");
    if !rng.chance(SPREAD_CHANCE) {
        return None;
    }
    Some(*rng.pick(&SPREAD_SHAPES))
}

/// ユーロビートの連打 (`chop_euro`) の一部を分散和音にする展開 (docs/melody.md 6.15)。曲ごとに専用の乱数で
/// [`SPREAD_CHANCE`] の曲だけ、形 ([`SPREAD_SHAPES`]) を決め、2 回目以降のサビの lead に使う (A / B / C メロの vox は
/// 刻まない。docs/genres/eurobeat.md 8.8)。
/// 拍の頭と元の音の頭は旋律の音のまま残し、拍の中の 2〜4 番目の連打だけを、旋律の下のコードの構成音
/// ([`below_tone_ok`]。下支えと同じ選び方) に動かす。置ける構成音が 2 つ未満の拍・ハモリの鳴る所は連打のまま。
/// 分散した音は別の clip (接頭辞 `spread`) に置き、元の clip のその打は休符になる (clip 名の末尾 `_arp_rep`)
pub(super) fn spread_euro(p: &Plan, h: &Harm, mel: &mut Mel) {
    let Some(shape) = spread_plan(p) else {
        return;
    };
    let (name, src) = SPREAD_TRACKS[0];
    let ranges: Vec<(i32, i32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Drop && s.idx > 0)
        .map(|s| (s.t(), s.t() + s.bars as i32 * BAR))
        .collect();
    let harm = harm_spans(mel);
    let Some(mt) = mel.tracks.get(src) else {
        return;
    };
    let mut out: Vec<Note> = vec![];
    let mut gone = std::collections::BTreeSet::new();
    for (i, n) in mt.notes.iter().enumerate() {
        let pos = n.start.rem_euclid(4 * S16) / S16;
        if n.role != melody::Role::Repeat
            || pos == 0
            || !ranges.iter().any(|r| (r.0..r.1).contains(&n.start))
            || harm.iter().any(|&(a, e)| a <= n.start && n.start < e)
        {
            continue;
        }
        let tones: Vec<i32> = (1..=6)
            .map(|d| n.step - d)
            .filter(|&st| below_tone_ok(p, h, mt, n, st))
            .collect();
        if tones.len() < 2 {
            continue;
        }
        let st = tones[shape[pos as usize - 1].min(tones.len() - 1)];
        out.push(Note {
            step: st,
            acc: h.alt(n.start, st),
            ..*n
        });
        gone.insert(i);
    }
    if out.is_empty() {
        return;
    }
    let units = mt
        .units
        .iter()
        .filter(|u| out.iter().any(|n| (u.0..u.0 + u.1).contains(&n.start)))
        .map(|u| (u.0, u.1, name, u.3))
        .collect();
    let mt = mel.tracks.get_mut(src).unwrap();
    let mut k = 0;
    mt.notes.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
    mel.tracks.insert(name, MelTrack { notes: out, units });
}

/// 下支えの音の最低音 (MIDI)。これより下はベース・パッドの低域と濁るので重ねない (E3 = 165 Hz)
const UNDER_FLOOR: i32 = 52;
/// 下支えの音の強さ (主旋律は既定の 100、連打は 70〜96、ハモリは 60)。主旋律がいちばん上・いちばん強く聞こえるように
pub(super) const UNDER_VEL: u8 = 50;
/// 下支えの音を入れる Mel のトラックと、元の主旋律の Mel のトラック (鳴らすトラックも同じ)
pub(super) const UNDER_TRACKS: [(&str, &str); 2] = [("under", "lead"), ("under_v", "vox")];

/// ユーロビートの主旋律 (シンセリフ・サビの lead、A / B / C メロの vox) の下に、そのときのコードの構成音を 1 音足して
/// 和音で厚くする (docs/melody.md 6.15。刻んだ後に呼ぶ)。
/// - 付ける打: 連打、16 分の音 (刻んだ音。8.9)、4 分以上の音 (伸ばす音。docs/genres/eurobeat.md 8.8)、半小節の 16 分の 3+3+2 の頭と拍の頭 (0・3・4・6
///   番目。拍の頭は 8.8 から) で始まる音だけ (全打に付けると重い)。アウフタクトは除く。
///   ハモリ (`harmonize`) が鳴っている所は既に和音なので足さない
/// - 音: 主旋律の 3〜9 半音下 (短 3 度〜長 6 度。増 4 度は除く。オクターブ下はサビの芯の saw が受け持つので使わない) にある、
///   そのときのコードの根音・5 度・3 度 (この優先順。dim / sus はその構成音)。スケール外の音 (借用和音の構成音) は使わず、
///   主旋律・構成音と半音でぶつかる音、分数コードのベース音、[`UNDER_FLOOR`] より下は使わない。
///   直前の下支えと同じ音が使えるならそれを続ける (下の声部が細かく跳ねない)
/// - 鳴らすのは選んだ音の 1 オクターブ下 (主旋律の 15〜21 半音下、MIDI は [`UNDER_FLOOR`] − 12 以上。docs/melody.md 6.18)
/// - 強さは [`UNDER_VEL`] (主旋律より弱い)、長さは主旋律の音と同じ
pub(super) fn underpin(p: &Plan, h: &Harm, mel: &mut Mel) {
    if p.genre.family != Family::Euro {
        return;
    }
    let in_parts = |t: i32, parts: &[Part]| {
        p.secs
            .iter()
            .any(|s| parts.contains(&s.part) && (s.t()..s.t() + s.bars as i32 * BAR).contains(&t))
    };
    let harm = harm_spans(mel);
    for (name, src) in UNDER_TRACKS {
        let parts: &[Part] = if src == "lead" {
            &[Riff, Drop, Outro]
        } else {
            &[AMelo, BMelo, Bridge]
        };
        let Some(mt) = mel.tracks.get(src) else {
            continue;
        };
        let mut out: Vec<Note> = vec![];
        let mut prev: Option<i32> = None;
        for (i, n) in mt.notes.iter().enumerate() {
            // 連打 (chop_euro) の打: 2 打目以降と、連打が続く 1 打目
            let run = n.role == melody::Role::Repeat
                || mt
                    .notes
                    .get(i + 1)
                    .is_some_and(|x| x.role == melody::Role::Repeat && x.start == n.end());
            if n.role == melody::Role::Pickup
                || !(run
                    || n.len <= S16
                    || n.len >= 4 * S16
                    || [0, 3, 4, 6]
                        .map(|x| x * S16)
                        .contains(&n.start.rem_euclid(8 * S16)))
                || !in_parts(n.start, parts)
                || harm.iter().any(|&(a, e)| a <= n.start && n.start < e)
            {
                continue;
            }
            let ok = |st: i32| below_tone_ok(p, h, mt, n, st);
            let pick = prev.filter(|&st| ok(st)).or_else(|| {
                [0, 2, 1].into_iter().find_map(|k| {
                    (1..=6)
                        .map(|d| n.step - d)
                        .find(|&st| h.tone_index(n.start, st) == Some(k) && ok(st))
                })
            });
            prev = pick;
            // 選んだ音の 1 オクターブ下を鳴らす (docs/melody.md 6.18。選ぶ規則は主旋律との音程・半音の衝突のまま)
            if let Some(st) = pick {
                out.push(Note {
                    step: st - 7,
                    acc: h.alt(n.start, st),
                    ..*n
                });
            }
        }
        if out.is_empty() {
            continue;
        }
        // 下支えの音がある単位だけ (音の無い単位で休符だけの clip を作らない)
        let units = mt
            .units
            .iter()
            .filter(|u| out.iter().any(|n| (u.0..u.0 + u.1).contains(&n.start)))
            .map(|u| (u.0, u.1, name, u.3))
            .collect();
        mel.tracks.insert(name, MelTrack { notes: out, units });
    }
}
