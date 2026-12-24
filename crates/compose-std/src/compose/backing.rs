//! バッキング (伴奏の和音のパート: コード・パッド・スタブ・アルペジオ) の型の表と生成器 (docs/backing.md)。
//!
//! - 和音の型 [`CHORDS`]: 名前つきの 1 小節の clip (度数は `follow: chord` で読む)。
//! - アルペジオ [`ARPS`]: 度数の周期 × 音価から [`arp_text`] で 1 小節の clip を作る。既存の名前 (`arp_up` など) は
//!   今までと同じ音符の列になる。

use super::{Builder, Plan, Rng};
use crate::score::{Draft, Follow, NoteSeq, Pitch, Placement, Pos, SectionKind, Token};
use std::collections::BTreeMap;

/// 和音の型 (follow: chord)。展開の直前のリズム変化 ([`super::rhythm::accents`]) の対象は [`ACCENT_CHORDS`]
pub const CHORDS: &[(&str, &str)] = &[
    ("pad", "[1 3 5]:1"),
    ("pad7", "[1 3 5 7]:1"),
    (
        "stab",
        "[1 3 5 7]:8 .:16 [1 3 5 7]:8 .:16 [1 3 5 7]:8. .:16 [1 3 5 7]:8 .:16 [1 3 5 7]:8 .:16",
    ),
    (
        "stab_off",
        ".:8 [1 3 5 7] . [1 3 5 7] . [1 3 5 7] . [1 3 5 7]",
    ),
    (
        "gate",
        "[1 3 5]:16 . [1 3 5] [1 3 5] . [1 3 5] [1 3 5] . [1 3 5] . [1 3 5] [1 3 5] . [1 3 5] . [1 3 5]",
    ),
    (
        "pluck",
        "[1 3 5 8]:8 .:16 [1 3 5 8]:8 .:16 [1 3 5 8]:8 .:8 [1 3 5 8]:8 .:16 [1 3 5 8]:8 .:16",
    ),
    (
        "brass",
        "[1 3 5]:8 . . [1 3 5] . [1 3 5]:16 [1 3 5] [1 3 5]:8 .",
    ),
    ("chord_hit", "[1 3 5]:2 .:2"),
    // --- テクノ ---
    // スタブ (follow: chord の三和音を 16 分で短く。ディレイで飛ばす): 裏の 16 分 2 発 / 8 分の裏 / 3-3 の 2 発
    (
        "tstab_dub",
        ".:16 . [1 3 5] . . . . . . . [1 3 5] . . . . .",
    ),
    ("tstab_off", ".:8 [1 3 5]:16 . .:8 . . [1 3 5]:16 . .:8 ."),
    (
        "tstab_332",
        "[1 3 5]:16 . . [1 3 5] . . . . . . . . . . . .",
    ),
    // --- ディープハウス ---
    // スタブ (follow: chord): 9 度を積んだ m9 / maj9 (`dstab_*`) と、9 度が根音の半音上になる和音の区間用の 4 和音
    // (`dstab_*7`。編曲の後に genre::deephouse::safe_ninths が差し替える)。8 分の裏 2 発 / 3-3 の 3 発 / 次の小節への
    // 16 分の食い。16 分と 8 分の頭だけで書き、スウィング (sound::groove) で 16 分の裏がハットと揃って遅れる
    ("dstab_off", ".:8 [1 3 5 7 9]:8 .:4 .:8 [1 3 5 7 9]:8 .:4"),
    ("dstab_off7", ".:8 [1 3 5 7]:8 .:4 .:8 [1 3 5 7]:8 .:4"),
    (
        "dstab_dot",
        "[1 3 5 7 9]:16 . . [1 3 5 7 9] . . [1 3 5 7 9] . .:2",
    ),
    (
        "dstab_dot7",
        "[1 3 5 7]:16 . . [1 3 5 7] . . [1 3 5 7] . .:2",
    ),
    (
        "dstab_push",
        ".:4 .:8 [1 3 5 7 9]:8 .:4 .:8 .:16 [1 3 5 7 9]",
    ),
    ("dstab_push7", ".:4 .:8 [1 3 5 7]:8 .:4 .:8 .:16 [1 3 5 7]"),
    // --- ダブステップ: まばらなコード (follow: chord): 1 拍目だけ / 1 拍目と 2 拍目の裏 ---
    ("dchord_one", "[1 3 5 8]:4. .:8 .:2"),
    ("dchord_push", "[1 3 5 8]:8 .:8 .:8 [1 3 5 8]:8 .:2"),
    // --- シンセウェーブ: 1 拍目 + 2 拍目の裏の押し / 8 分の刻み (3+3+2) ---
    ("swstab_push", "[1 3 5 8]:4. [1 3 5 8]:8 .:2"),
    ("swstab_eight", "[1 3 5 8]:8 . . [1 3 5 8] . . [1 3 5 8] ."),
];

/// 展開の直前のリズム変化を和音のトラックに掛ける型 (和音の積み方は clip の最初の和音から読む)
pub const ACCENT_CHORDS: &[&str] = &["stab", "stab_off", "gate", "pluck", "brass"];

/// アルペジオ (follow: chord、docs 2.6): (名前, 度数の周期, 音価 (16 = 16 分))。1 小節を周期で埋める
pub const ARPS: &[(&str, &[&str], u32)] = &[
    ("arp_up", &["1", "3", "5", "8"], 16),
    ("arp_updown", &["1", "3", "5", "8", "5", "3"], 16),
    ("arp_pedal", &["1", "5", "1", "8", "1", "5", "1", "3"], 16),
    ("arp_oct", &["1", "8", "5", "8"], 16),
    ("harp", &["1", "5", "8", "10", "8", "5"], 16),
    ("arp_techno", &["1", "8", "5", "3"], 16),
    ("arp_sw8", &["1", "3", "5", "8", "10", "8", "5", "3"], 8),
];

/// 度数の周期を音価 `rate` (1 小節の音の数。16 = 16 分、8 = 8 分、12 = 8 分 3 連) で 1 小節に並べた clip の文字列
pub fn arp_text(cycle: &[&str], rate: u32) -> String {
    let notes: Vec<&str> = cycle.iter().copied().cycle().take(rate as usize).collect();
    let dur = if rate == 12 {
        "8t".into()
    } else {
        rate.to_string()
    };
    format!("{}:{dur} {}", notes[0], notes[1..].join(" "))
}

/// 型の表の clip を登録する (編曲の最初に)
pub fn define(b: &mut Builder) {
    for &(name, text) in CHORDS {
        b.notes(name, text);
    }
    for &(name, cycle, rate) in ARPS {
        b.notes(name, &arp_text(cycle, rate));
    }
}

/// アルペジオの出だしの度数の重み (配分は推測。docs/backing.md 9 章)
const ARP_START: &[(i32, f64)] = &[(1, 0.3), (3, 0.3), (5, 0.2), (8, 0.2)];

/// 単音の並びを、重みで引いた度数から始まるように回す。度数の周期の中で始まりの位置だけをずらし、リズム・強弱・使う度数は
/// 変えない (各ジャンルの「使ってよい度数」の決まりがそのまま残る)。並びに無い度数は候補から外す。
/// 引いた度数を返す (和音を含む並び・候補が無い並びは変えずに None)
pub fn turn(seq: &mut NoteSeq, rng: &mut Rng, starts: &[(i32, f64)]) -> Option<i32> {
    let mut v = vec![];
    for t in &seq.0 {
        if let Token::Note { pitches, .. } = t {
            let [Pitch::Degree { deg, .. }] = pitches[..] else {
                return None;
            };
            v.push((deg, pitches.clone()));
        }
    }
    let per = (1..=v.len()).find(|&q| (q..v.len()).all(|i| v[i] == v[i - q]))?;
    let at = |d: i32| v[..per].iter().position(|x| x.0 == d);
    let have: Vec<(i32, f64)> = starts
        .iter()
        .copied()
        .filter(|x| at(x.0).is_some())
        .collect();
    if have.is_empty() {
        return None;
    }
    let deg = *rng.weighted(&have);
    let mut i = at(deg)?;
    for t in &mut seq.0 {
        if let Token::Note { pitches, .. } = t {
            *pitches = v[i % per].1.clone();
            i += 1;
        }
    }
    Some(deg)
}

/// ドロップの固定リフの型を、曲ごとに引いた度数から始める ([`turn`]。型を選ぶ乱数とは別の系列 `riff-start`)。
/// 返すのは (clip の名前, 譜面)
pub fn turn_riff(p: &Plan, name: &str, text: &str, starts: &[(i32, f64)]) -> (String, String) {
    let mut seq = NoteSeq::parse(text).unwrap_or_else(|e| panic!("{name}: {e}"));
    match turn(&mut seq, &mut Rng::new(p.seed, "riff-start"), starts) {
        Some(d) => (format!("{name}_from{d}"), seq.to_string()),
        None => (name.into(), text.into()),
    }
}

/// アルペジオ (`arp`) とその写し (`pizz`) の出だしの度数を曲ごとに変える ([`turn`]。専用の系列 `arp-start`)
pub fn turn_arps(score: &mut Draft, seed: u64) {
    for t in &mut score.tracks {
        if t.name != "arp" && t.name != "pizz" {
            continue;
        }
        for pl in t.clips.iter_mut().filter(|c| c.param.is_none()) {
            let mut clip = score.clips[&pl.clip].clone();
            let Some(seq) = &mut clip.notes else {
                continue;
            };
            if let Some(d) = turn(seq, &mut Rng::new(seed, "arp-start"), ARP_START) {
                pl.clip = format!("{}_from{d}", pl.clip);
                score.clips.insert(pl.clip.clone(), clip);
            }
        }
    }
}

/// clip の最初の和音 (2 音以上の音符) の積み方 (`[1 3 5 7]` の形)。和音が無ければ None
pub fn voicing(b: &Builder, clip: &str) -> Option<String> {
    use crate::score::Token;
    let seq = b.clips.get(clip)?.notes.as_ref()?;
    seq.0.iter().find_map(|t| match t {
        Token::Note { pitches, .. } if pitches.len() > 1 => Some(format!(
            "[{}]",
            pitches
                .iter()
                .map(|p| p.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        )),
        _ => None,
    })
}

// ---------------------------------------------------------------------------
// 型 × 鳴らし方 × メロディとの関係 (ジャンルの `backing`。docs/backing.md 5 章)
// ---------------------------------------------------------------------------

/// 鳴らし方
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Voicing {
    /// 型の音の頭ごとに和音 (元の clip の積み方のまま)
    Block,
    /// 型の音の頭ごとに構成音を 1 音ずつ下から順に (ブロークンコード。follow: chord_scale)
    Spread,
    /// 1・3 拍の頭に低音 (根音と 5 度を交互)、それ以外の頭に中音域の和音 `[3 5 8]` (follow: chord)。
    /// ヴァース・ドロップでは 1 ブロック (4 小節) だけ使い、そこはベースを止めて低音を持つ
    Stride,
}

/// ((型の名前 ([`TYPES`]。[`KEEP`] はジャンルの元の型のまま), 鳴らし方), 重み)
pub type Choices = &'static [((&'static str, Voicing), f64)];

/// ジャンルのバッキングの定義 ([`super::GenreDef::backing`])。型はセクションの種類ごとに曲で 1 つ引き、
/// 2 回目以降のドロップは 3 割で引き直す
#[derive(Debug)]
pub struct BackingDef {
    /// ヴァース (落ちサビ・A メロを含む)・ドロップ・ブレイクの型と鳴らし方 (空は元のまま)。ブレイクは元が和音を
    /// 置かないので、曲の最初の和音の積み方で新しく置く
    pub verse: Choices,
    pub drop: Choices,
    pub brk: Choices,
    /// キメ (メロディの音の頭をなぞる) と合いの手 (メロディの 1 拍以上の休みに短く入る) の重み。どちらかが正なら、
    /// 和音の小節の [`MELODY_SHARE`] の割合を差し替える
    pub kime: f64,
    pub answer: f64,
    /// コードが変わる小節線の前の 8 分 / 16 分で次のコードを食う確率 (小節ごと)
    pub anticipate: f64,
    /// アルペジオの ((周期の名前 [`ORDERS`], 音価 (16・8・12 = 8 分 3 連)), 重み)。空なら変えない
    pub arp: &'static [((&'static str, u32), f64)],
    /// 16 分 / 8 分のスウィングを掛けるバッキングのトラック (量は曲で 1 つ。sound::groove)
    pub swing: &'static [&'static str],
    pub swing8: &'static [&'static str],
}

impl BackingDef {
    /// 既定値 (何も変えない)
    pub const DEFAULT: BackingDef = BackingDef {
        verse: &[],
        drop: &[],
        brk: &[],
        kime: 0.0,
        answer: 0.0,
        anticipate: 0.0,
        arp: &[],
        swing: &[],
        swing8: &[],
    };
}

/// ジャンルの表にスウィングが無いときの量 (/128。8 分の中の 1 つ目の 16 分の長さ。55〜56 %)
pub const SWING: &[f64] = &[35.0, 36.0];

/// 元の型のまま
pub const KEEP: &str = "keep";

/// キメ・合いの手にする小節の割合 (和音の小節に対して。曲ごとにこの範囲で引く)
pub const MELODY_SHARE: (f64, f64) = (0.1, 0.2);

/// 型: (名前, 16 分の表)。x = 音の頭、- = 前の音を伸ばす、. = 休み、| = 小節の区切り (2 小節の型は
/// セクションの中で 1 小節目・2 小節目を交互に)。16 分と 8 分の頭だけで書く (スウィングが掛かるように)
pub const TYPES: &[(&str, &str)] = &[
    // 8 分の裏 / 裏 + 最後の 16 分の押し
    ("off8", "..x-..x-..x-..x-"),
    ("offpush", "..x-..x-..x-...x"),
    // 3+3+2 を 2 回 / 付点 8 分 (3+3+3+3+2+2)
    ("stab332", "x-.x-.x-x-.x-.x-"),
    ("dot8", "x-.x-.x-.x-.x-x-"),
    // 1 拍目 + 2 拍目の裏 (チャールストン) / 2・4 拍 (スカンク)
    ("charleston", "x-....x-........"),
    ("skank", "....x-......x-.."),
    // 2 分 / 全音符 / 8 分の刻み / 16 分のチョップ (ゲート)
    ("half", "x-------x-------"),
    ("whole", "x---------------"),
    ("eighth", "x-x-x-x-x-x-x-x-"),
    ("chop16", "xxxxxxxxxxxxxxxx"),
    // future bass のリード役のスタブ
    ("fb_lead", "x.x..x.x..x.x.x."),
    // 2 小節の問いと答え: 押し / テックハウスの 1 発 / 呼びかけと応え
    ("push2", "......x-........|..x-......x-...x"),
    ("tech_one", "..x.............|..........x....."),
    ("call2", "x-.x-.x-........|..x-..x-..x-x-.."),
    // ストライド (鳴らし方 Stride 用): 4 分 (低音・和音・低音・和音) / 8 分 (低音・和音 3 つ × 2)
    ("stride", "x---x---x---x---"),
    ("stride8", "x-x-x-x-x-x-x-x-"),
];

/// アルペジオの周期 (度数。follow: chord → 単音なので chord_scale)。`random` は曲ごとに構成音を 6 つ並べる
pub const ORDERS: &[(&str, &[&str])] = &[
    ("up", &["1", "3", "5", "8"]),
    ("down", &["8", "5", "3", "1"]),
    ("updown", &["1", "3", "5", "8", "5", "3"]),
    ("pedal", &["1", "5", "1", "8", "1", "5", "1", "3"]),
    ("oct", &["1", "8", "5", "8"]),
    ("harp", &["1", "5", "8", "10", "8", "5"]),
    // 3 音の周期 (16 分の 4 つ組とずれて回るポリリズム)
    ("three", &["1", "5", "8"]),
    // 2 オクターブ (8 を超える度数 10・12)
    ("wide", &["1", "5", "8", "10", "12", "10", "8", "5"]),
    ("random", &[]),
];

/// 主旋律の音の (頭, 終わり) (曲頭からの拍)
pub fn melody(mel: &super::Mel) -> Vec<(f64, f64)> {
    const TRACKS: &[&str] = &["lead", "riff", "lead_alt", "keys", "vox"];
    let tpb = (super::melody::S16 * 4) as f64;
    let mut v: Vec<(f64, f64)> = mel
        .tracks
        .iter()
        .filter(|(n, _)| TRACKS.contains(n))
        .flat_map(|(_, mt)| mt.notes.iter())
        .map(|n| (n.start as f64 / tpb, (n.start + n.len) as f64 / tpb))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// 1 小節の型の表 (16 文字) を clip の文字列に。和音の積み方 `v` は構成音の文字列。`swing` はスウィングを掛ける
/// 単位 (16 分の数。0 = 掛けない、2 = 16 分のスウィング、4 = 8 分のスウィング): 単位の半分の音・休符か、単位の頭からの
/// 単位の倍数の長さだけにする (sound::groove が書き換えられる形。合わない音は短くし、休符は半単位に割る)
pub fn bar_text(steps: &str, mode: Voicing, v: &[String], swing: usize) -> String {
    let cs: Vec<char> = steps.chars().collect();
    // 16 分の連打は強さを抑える (音数が増えても音量を上げない)
    let vel = if cs.iter().filter(|&&c| c == 'x').count() > 8 {
        "@80"
    } else {
        ""
    };
    let chord = format!("[{}]", v.join(" "));
    let (mut out, mut i, mut k) = (vec![], 0, 0);
    let half = (swing / 2).max(1);
    while i < cs.len() {
        let mut l = 1;
        if cs[i] == 'x' {
            while i + l < cs.len() && cs[i + l] == '-' {
                l += 1;
            }
            if swing > 0 && !(i % swing == 0 && l % swing == 0) && i % half == 0 {
                l = if i % swing == 0 && l > swing {
                    l / swing * swing
                } else {
                    half.min(l)
                };
            }
            let pitch = match mode {
                Voicing::Block => chord.clone(),
                // 隣り合う 2 音ずつ下から順に (単音にしない: 和音のトラックの音は和音として数える検査に合わせる)
                Voicing::Spread => format!("[{} {}]", v[k % v.len()], v[(k + 1) % v.len()]),
                // ストライドの低音 (ベースのトラックに置く。follow: root): 1 拍目は根音、3 拍目は 5 度
                Voicing::Stride => (if i == 0 { "1" } else { "5," }).into(),
            };
            out.push(format!("{pitch}:{}b{vel}", l as f64 / 4.0));
            k += 1;
            i += l;
            continue;
        }
        while i + l < cs.len() && cs[i + l] != 'x' && (swing == 0 || (i + l) % half != 0) {
            l += 1;
        }
        out.push(format!(".:{}b", l as f64 / 4.0));
        i += l;
    }
    out.join(" ")
}

/// ストライドの型を低音 (1・3 拍の頭の音) と和音 (それ以外の頭) の 2 つの表に分ける
pub fn stride_split(steps: &str) -> (String, String) {
    let cs: Vec<char> = steps.chars().collect();
    let (mut lo, mut hi) = (vec!['.'; 16], vec!['.'; 16]);
    let mut cur_lo = false;
    for (i, &c) in cs.iter().enumerate() {
        if c == 'x' {
            cur_lo = i % 8 == 0;
        }
        if c != '.' {
            if cur_lo { lo[i] = c } else { hi[i] = c }
        }
    }
    (lo.into_iter().collect(), hi.into_iter().collect())
}

/// 1 小節の和音の配置の素 (積み方と、元の配置の変換)
#[derive(Clone)]
struct Slot {
    voicing: Vec<String>,
    follow: Follow,
    octave: i32,
    transpose: i32,
    /// 元の clip (ブレイクに新しく置く小節は None)
    clip: Option<String>,
}

/// 作り直す小節 (型の表, 鳴らし方, clip の名前の頭)
#[derive(Clone)]
struct Gen {
    steps: String,
    mode: Voicing,
    tag: String,
}

fn type_steps(name: &str, i: usize) -> String {
    let t = TYPES
        .iter()
        .find(|x| x.0 == name)
        .unwrap_or_else(|| panic!("backing の型 {name} がありません"))
        .1;
    let bars: Vec<&str> = t.split('|').collect();
    bars[i % bars.len()].into()
}

/// バッキングを作り直す (編曲の後、ジャンルの `arranged` の後。ジャンルの `backing` が無ければ何もしない)。
/// 和音のトラック (`chords`) の小節頭からの 1 小節の型の配置を、セクションの種類ごとに引いた型 × 鳴らし方に替え、
/// 曲の 1〜2 割の小節をキメ・合いの手にし、コードの変わり目の前で次のコードを食う音を足す。アルペジオ (`arp`) の
/// 既存の型 ([`ARPS`]) は生成器で引いた周期 × 音価に替える。乱数はすべて専用の系列 (`backing-*`)
pub fn apply(b: &mut Builder, p: &Plan) {
    let Some(d) = p.genre.backing else {
        return;
    };
    arps(b, p, d);
    let Some(ti) = b.tracks.iter().position(|t| t.name == "chords") else {
        return;
    };
    // 1. 小節頭からの 1 小節の和音の配置を小節ごとに分ける (キメ・フィル・展開の直前の変化は残す)
    let mut slots: BTreeMap<u32, Slot> = BTreeMap::new();
    let mut rest = vec![];
    for pl in b.tracks[ti].clips.clone() {
        let one_bar = b
            .clips
            .get(&pl.clip)
            .is_some_and(|c| (c.body_len() - 4.0).abs() < 1e-9);
        let v = voicing(b, &pl.clip);
        let main = pl.param.is_none()
            && pl.at.beat == 1.0
            && pl.ahead == 0.0
            && one_bar
            && !pl.clip.starts_with("fill")
            && !pl.clip.starts_with("acc_")
            && !pl.clip.ends_with("kime");
        match v {
            Some(v) if main => {
                let voicing = v[1..v.len() - 1].split(' ').map(String::from).collect();
                let s = Slot {
                    voicing,
                    follow: pl.follow,
                    octave: pl.octave,
                    transpose: pl.transpose,
                    clip: Some(pl.clip.clone()),
                };
                for k in 0..pl.loops {
                    slots.insert(pl.at.bar + k, s.clone());
                }
            }
            _ => rest.push(pl),
        }
    }
    let Some(first) = slots.values().next().cloned() else {
        return;
    };
    // 2. セクションごとの型 × 鳴らし方
    let mut todo: BTreeMap<u32, Gen> = BTreeMap::new();
    let mut stride: Vec<u32> = vec![];
    let mut drops = 0;
    for s in &p.secs {
        let kind = s.kind();
        let ch = match kind {
            SectionKind::Verse => d.verse,
            SectionKind::Drop => d.drop,
            SectionKind::Break => d.brk,
            _ => &[],
        };
        if ch.is_empty() {
            continue;
        }
        let mut pick = *Rng::new(p.seed, &format!("backing-{kind:?}")).weighted(ch);
        if kind == SectionKind::Drop {
            drops += 1;
            let mut r = Rng::new(p.seed, &format!("backing{}", s.at));
            if drops > 1 && r.chance(0.3) {
                pick = *r.weighted(ch);
            }
        }
        let (name, mode) = pick;
        if name == KEEP {
            continue;
        }
        if kind == SectionKind::Break {
            for bar in (s.at..s.end()).filter(|&x| p.kime != Some(x)) {
                slots.entry(bar).or_insert(Slot {
                    clip: None,
                    ..first.clone()
                });
            }
        }
        let mut bars: Vec<u32> = (s.at..s.end()).filter(|x| slots.contains_key(x)).collect();
        if mode == Voicing::Stride {
            // ブレイクはセクション全体、ほかは最初の 4 小節そろったブロックだけ。ベース (転調の前の準備の根音・
            // ブリッジの 2 分を含む) を止められなければ使わない
            // 転調の直前の小節は除く (準備の和音の根音を小節の最後まで鳴らす。docs/harmony.md 7.6)
            let free = |x: u32| p.mod_at(x + 1).is_none();
            let blk = if kind == SectionKind::Break {
                let e = if free(s.end() - 1) {
                    s.end()
                } else {
                    s.end() - 1
                };
                Some((s.at, e)).filter(|&(a, e)| e > a && (a..e).all(free))
            } else {
                (s.at..s.end())
                    .step_by(4)
                    .find(|&a| (a..a + 4).all(|x| x < s.end() && slots.contains_key(&x) && free(x)))
                    .map(|a| (a, a + 4))
            };
            bars = match blk {
                Some((a, e)) if ["bass", "sub"].iter().all(|t| cut(b, t, a, e, true)) => {
                    for t in ["bass", "sub"] {
                        cut(b, t, a, e, false);
                    }
                    bars.into_iter().filter(|x| (a..e).contains(x)).collect()
                }
                _ => vec![],
            };
        }
        for (i, &bar) in bars.iter().enumerate() {
            todo.insert(
                bar,
                Gen {
                    steps: type_steps(name, i),
                    mode,
                    tag: format!(
                        "{name}{}",
                        if type_steps(name, 1) == type_steps(name, 0) {
                            String::new()
                        } else {
                            ["a", "b"][i % 2].into()
                        }
                    ),
                },
            );
            if mode == Voicing::Stride {
                stride.push(bar);
            }
        }
    }
    // 3. キメ・合いの手 (和音の小節の 1〜2 割)
    if d.kime + d.answer > 0.0 {
        let mut rng = Rng::new(p.seed, "backing-melody");
        let mut cand: Vec<u32> = slots
            .keys()
            .copied()
            .filter(|x| !stride.contains(x) && in_kinds(p, *x))
            .collect();
        let share = MELODY_SHARE.0 + (MELODY_SHARE.1 - MELODY_SHARE.0) * rng.f();
        let mut n = (cand.len() as f64 * share).round() as usize;
        let w = [("kime", d.kime), ("ans", d.answer)];
        while n > 0 && !cand.is_empty() {
            let bar = cand.swap_remove(rng.below(cand.len()));
            let first = *rng.weighted(&w);
            let steps = [first, if first == "kime" { "ans" } else { "kime" }]
                .into_iter()
                .filter(|k| w.iter().any(|x| x.0 == *k && x.1 > 0.0))
                .find_map(|k| {
                    let s = if k == "kime" {
                        kime_steps(p, bar)
                    } else {
                        answer_steps(p, bar)
                    };
                    s.map(|s| (k, s))
                });
            if let Some((k, steps)) = steps {
                todo.insert(
                    bar,
                    Gen {
                        tag: format!("{k}_{steps}"),
                        steps,
                        mode: Voicing::Block,
                    },
                );
                n -= 1;
            }
        }
    }
    // 4. 食い: 作り直した小節で、次の小節のコードが変わり、メロディが休んでいる最後の 8 分 (ベースが鳴っていれば 16 分)
    let mut ants: Vec<(u32, usize)> = vec![];
    if d.anticipate > 0.0 {
        let mut rng = Rng::new(p.seed, "backing-ant");
        let bars: Vec<u32> = todo.keys().copied().collect();
        for bar in bars {
            let g = &todo[&bar];
            if g.mode == Voicing::Stride
                || g.tag.starts_with("kime_")
                || g.tag.starts_with("ans_")
                || !slots.contains_key(&(bar + 1))
                || p.mod_at(bar + 1).is_some()
                || (bar as usize) >= p.chords.len()
            {
                continue;
            }
            let cur = p.chords[bar as usize - 1].split_whitespace().last();
            let next = p.chords[bar as usize].split_whitespace().next();
            let end = bar as f64 * 4.0;
            if cur == next || !silent(&p.melody, end - 0.5, end) || !rng.chance(d.anticipate) {
                continue;
            }
            let step = if sounding(b, "bass", end - 0.5, end) {
                15
            } else {
                14
            };
            let g = todo.get_mut(&bar).unwrap();
            g.steps = format!("{}{}", &g.steps[..step], ".".repeat(16 - step));
            g.tag = format!("{}_a{step}", g.tag);
            ants.push((bar, step));
        }
    }
    // 5. 和音のトラックを組み直す (ストライドの低音はベースのトラックへ)
    let on = |t: &[&str]| t.contains(&"chords");
    let swing = if on(d.swing8) {
        4
    } else if on(d.swing) || p.genre.sound.swing.is_some_and(|x| on(x.1)) {
        2
    } else {
        0
    };
    b.tracks[ti].clips = rest;
    for (&bar, s) in &slots {
        let clip = match todo.get(&bar) {
            Some(g) => {
                let vid = s.voicing.join("-");
                let mode = ["b", "s", "t"][g.mode as usize];
                let name = format!("bk_{}_{mode}_{vid}", g.tag);
                let (lo, hi) = if g.mode == Voicing::Stride {
                    stride_split(&g.steps)
                } else {
                    (String::new(), g.steps.clone())
                };
                let m = if g.mode == Voicing::Stride {
                    Voicing::Block
                } else {
                    g.mode
                };
                if !lo.is_empty() && b.has("bass") {
                    let low = format!("bk_{}_low", g.tag);
                    let low = b.notes(&low, &bar_text(&lo, Voicing::Stride, &[], swing));
                    b.put("bass", &low, bar, 1);
                }
                b.notes(&name, &bar_text(&hi, m, &s.voicing, swing))
            }
            None => match &s.clip {
                Some(c) => c.clone(),
                None => continue,
            },
        };
        let follow = s.follow;
        b.place(
            "chords",
            Placement {
                clip,
                at: Pos::bar(bar),
                loops: 1,
                transpose: s.transpose,
                octave: s.octave,
                follow,
                param: None,
                ahead: 0.0,
            },
        );
    }
    for (bar, step) in ants {
        let s = &slots[&bar];
        let len = (16 - step) as f64 / 4.0;
        let name = format!("fill_ant{step}_{}", s.voicing.join("-"));
        let text = format!(".:{}b [{}]:{len}b", step as f64 / 4.0, s.voicing.join(" "));
        let clip = b.notes(&name, &text);
        b.place(
            "chords",
            Placement {
                clip,
                at: Pos::bar(bar),
                loops: 1,
                transpose: s.transpose,
                octave: s.octave,
                follow: s.follow,
                param: None,
                ahead: len,
            },
        );
    }
}

/// 小節がバッキングを作り直すセクション (ヴァース・ドロップ・ブレイク) にあるか
fn in_kinds(p: &Plan, bar: u32) -> bool {
    p.secs.iter().any(|s| {
        s.at <= bar
            && bar < s.end()
            && matches!(
                s.kind(),
                SectionKind::Verse | SectionKind::Drop | SectionKind::Break
            )
    })
}

/// メロディが [from, to) 拍で鳴っていないか
fn silent(mel: &[(f64, f64)], from: f64, to: f64) -> bool {
    !mel.iter().any(|&(s, e)| s < to - 1e-9 && e > from + 1e-9)
}

/// 小節のメロディの音の頭 (16 分の位置、重複なし)
fn onsets(p: &Plan, bar: u32) -> Vec<usize> {
    let a = (bar - 1) as f64 * 4.0;
    let mut v: Vec<usize> = p
        .melody
        .iter()
        .filter(|x| x.0 >= a - 1e-9 && x.0 < a + 4.0 - 1e-9)
        .map(|x| (((x.0 - a) * 4.0).round() as usize).min(15))
        .collect();
    v.dedup();
    v
}

/// キメ: メロディの音の頭 (3 つ以上) に和音を当てる (長さは次の頭までか 8 分の短い方)
fn kime_steps(p: &Plan, bar: u32) -> Option<String> {
    let on = onsets(p, bar);
    if on.len() < 3 {
        return None;
    }
    let mut s = vec!['.'; 16];
    for (i, &o) in on.iter().enumerate() {
        let next = on.get(i + 1).copied().unwrap_or(16);
        s[o] = 'x';
        for c in s.iter_mut().take(next.min(o + 2)).skip(o + 1) {
            *c = '-';
        }
    }
    Some(s.into_iter().collect())
}

/// 合いの手: メロディのある小節 (か、その次の小節) で、8 分以上の休みの頭から 16 分の短い和音を 1〜3 発 (休みの長さに応じて)
fn answer_steps(p: &Plan, bar: u32) -> Option<String> {
    let a = (bar - 1) as f64 * 4.0;
    // 前の小節からメロディがあること (句の終わりの後の休みに答える)
    if silent(&p.melody, a - 4.0, a + 4.0) {
        return None;
    }
    let free: Vec<bool> = (0..16)
        .map(|i| silent(&p.melody, a + i as f64 / 4.0, a + (i + 1) as f64 / 4.0))
        .collect();
    let mut s = vec!['.'; 16];
    let mut i = 0;
    let mut any = false;
    while i < 16 {
        let mut j = i;
        while j < 16 && free[j] {
            j += 1;
        }
        if j - i >= 2 {
            for k in [i, i + 2, i + 3]
                .into_iter()
                .filter(|&k| k < j && (k < i + 3 || j - i >= 6))
            {
                s[k] = 'x';
            }
            any = true;
        }
        i = j.max(i + 1);
    }
    any.then(|| s.into_iter().collect())
}

/// トラックの音が [from, to) 拍で鳴っているか (曲頭からの拍)
fn sounding(b: &Builder, track: &str, from: f64, to: f64) -> bool {
    let Some(t) = b.tracks.iter().find(|t| t.name == track) else {
        return false;
    };
    t.clips.iter().filter(|pl| pl.param.is_none()).any(|pl| {
        let c = &b.clips[&pl.clip];
        let Some(seq) = &c.notes else { return false };
        let at = (pl.at.bar - 1) as f64 * 4.0 + pl.at.beat - 1.0;
        (0..pl.loops).any(|k| {
            let mut t = at + k as f64 * c.body_len() - c.pickup;
            seq.0.iter().any(|tok| match tok {
                Token::Note { dur, .. } => {
                    let hit = t < to - 1e-9 && t + dur > from + 1e-9;
                    t += dur;
                    hit
                }
                Token::Rest { dur } => {
                    t += dur;
                    false
                }
                Token::Bar => false,
            })
        })
    })
}

/// トラックの [from, to) 小節の音の配置を抜く (小節頭からの整数小節の clip を、型の区切りで割れるときだけ)。
/// `dry` なら抜けるかだけを返す
fn cut(b: &mut Builder, track: &str, from: u32, to: u32, dry: bool) -> bool {
    let Some(ti) = b.tracks.iter().position(|t| t.name == track) else {
        return true;
    };
    let mut out = vec![];
    for pl in b.tracks[ti].clips.clone() {
        let body = b.clips[&pl.clip].body_len();
        let bb = (body / 4.0).round() as u32;
        let end = pl.at.bar + pl.loops * bb.max(1);
        if pl.param.is_some() || end <= from || pl.at.bar >= to {
            out.push(pl);
            continue;
        }
        if pl.at.beat != 1.0
            || bb == 0
            || (body - bb as f64 * 4.0).abs() > 1e-9
            || (from > pl.at.bar && !(from - pl.at.bar).is_multiple_of(bb))
            || (to < end && !(to - pl.at.bar).is_multiple_of(bb))
        {
            return false;
        }
        if from > pl.at.bar {
            out.push(Placement {
                loops: (from - pl.at.bar) / bb,
                ..pl.clone()
            });
        }
        if to < end {
            out.push(Placement {
                at: Pos::bar(to),
                loops: (end - to) / bb,
                ..pl.clone()
            });
        }
    }
    if !dry {
        b.tracks[ti].clips = out;
    }
    true
}

/// アルペジオの既存の型 ([`ARPS`]) の配置を、曲ごとに引いた周期 × 音価に替える (2 回目以降のドロップは 3 割で引き直す)
fn arps(b: &mut Builder, p: &Plan, d: &BackingDef) {
    if d.arp.is_empty() {
        return;
    }
    let Some(ti) = b.tracks.iter().position(|t| t.name == "arp") else {
        return;
    };
    let pick = |label: &str| *Rng::new(p.seed, label).weighted(d.arp);
    let main = pick("backing-arp");
    let mut drops = 0;
    let mut by_sec: Vec<(u32, u32, (&str, u32))> = vec![];
    for s in &p.secs {
        let mut spec = main;
        if s.kind() == SectionKind::Drop {
            drops += 1;
            if drops > 1 && Rng::new(p.seed, &format!("backing-arp{}", s.at)).chance(0.3) {
                spec = pick(&format!("backing-arp-re{}", s.at));
            }
        }
        by_sec.push((s.at, s.end(), spec));
    }
    let random: Vec<&str> = {
        let mut r = Rng::new(p.seed, "backing-arp-random");
        let tones = ["1", "3", "5", "8", "10"];
        (0..6).map(|_| *r.pick(&tones)).collect()
    };
    for i in 0..b.tracks[ti].clips.len() {
        let pl = &b.tracks[ti].clips[i];
        if pl.param.is_some() || !ARPS.iter().any(|a| a.0 == pl.clip) {
            continue;
        }
        let bar = pl.at.bar;
        let Some(&(_, _, (order, rate))) = by_sec.iter().find(|x| x.0 <= bar && bar < x.1) else {
            continue;
        };
        let cycle: &[&str] = if order == "random" {
            &random
        } else {
            ORDERS
                .iter()
                .find(|x| x.0 == order)
                .unwrap_or_else(|| panic!("アルペジオの周期 {order} がありません"))
                .1
        };
        let name = b.notes(&format!("bka_{order}_{rate}"), &arp_text(cycle, rate));
        b.tracks[ti].clips[i].clip = name;
    }
}
