//! 計画: テンポ・構成・キー・コード進行・転調を決める ([`Plan`])

use super::{
    BAR, Family, GenreDef, Link, Options, Rng, class_offset, ending, form, grid, harmony,
    mode_brightness, rubs,
};
use crate::score::{Chord, Root, Scale, SectionKind};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// 曲頭の 8 小節。DJ のミックスイン用の打楽器だけの素材 (和声・メロディ無し)
    Setup,
    Intro,
    Verse,
    Build,
    Drop,
    Break,
    Outro,
    /// ユーロビートのシンセリフ (インストのサビ)
    Riff,
    AMelo,
    BMelo,
    /// チップチューンの主題 A / 副主題 B
    ThemeA,
    ThemeB,
    /// ブリッジ (C メロ)。チップチューンは主題 B と再現の間、ダンス系・ユーロビートはハーフタイムのドラムで
    /// 新しい進行と B メロ風のメロディを鳴らし、ドロップ (サビ) へ繋ぐ
    Bridge,
    /// 落ちサビ: ドラムとベースを抜いて主題を鍵盤で鳴らし、最後のドロップ (大サビ) へ繋ぐ
    Quiet,
}
use Part::*;

#[derive(Clone, Debug)]
pub struct Sec {
    pub part: Part,
    /// 開始小節 (1 始まり)
    pub at: u32,
    pub bars: u32,
    /// 同じ part の何回目か (0 始まり)
    pub idx: usize,
    /// 変奏 (ギャップ・ハーフタイム・フェイクドロップ・引き算。form.rs)
    pub var: form::Var,
    /// リズムの格子 (grid.rs)
    pub grid: grid::Grid,
    /// 雛形の行 (`GenreDef::form_templates` のジャンルだけ。セットアップは None。docs/form_per_genre.md)
    pub tpl: Option<&'static form::FormSec>,
}

impl Sec {
    pub fn end(&self) -> u32 {
        self.at + self.bars
    }
    /// B メロの編曲 (ロール・長いライザー・キックのフェードイン無し) にするか: B メロと、歌もの型 (`Shape::Song`) のビルド。
    /// 雛形の行が `Trick::Build` のビルドはビルドの編曲
    pub fn bmelo(&self, g: &GenreDef) -> bool {
        self.part == BMelo
            || (self.part == Build
                && g.form.shape == form::Shape::Song
                && !self.tpl.is_some_and(|t| t.has(form::Trick::Build)))
    }
    pub fn kind(&self) -> SectionKind {
        match self.part {
            Setup => SectionKind::Setup,
            Intro => SectionKind::Intro,
            // 落ちサビはメロディが主題と同じ密度なので Break ではなく Verse 扱い (薄い伴奏)
            Verse | AMelo | Quiet => SectionKind::Verse,
            Build | BMelo => SectionKind::Build,
            // 最後のサビの後の引き算のリフ (コーダ) は山に数えない (最後のサビを最も厚い山にする)
            Riff if self.var == form::Var::Strip => SectionKind::Verse,
            Drop | Riff => SectionKind::Drop,
            Bridge if self.tpl.is_some_and(|t| t.has(form::Trick::PreChorus)) => SectionKind::Build,
            Break | Bridge => SectionKind::Break,
            Outro => SectionKind::Outro,
            // 1 回目と、前半でドラムを抜いた 2 回目以降 (引き算) は山に数えない
            ThemeA | ThemeB if self.idx == 0 || self.var == form::Var::Strip => SectionKind::Verse,
            ThemeA | ThemeB => SectionKind::Drop,
        }
    }
    pub fn name(&self, g: &'static GenreDef) -> String {
        if self.part == Setup {
            return "setup".into();
        }
        // 歌もの型 (ダンス系) のヴァース・ビルドは A / B メロ (ドロップはダンス系の名前のまま)
        let song = g.form.shape == form::Shape::Song;
        let base = match (self.part, g.family) {
            (Drop, Family::Euro) => "sabi",
            (Verse, _) if song => "A melo",
            (Build, _) if self.bmelo(g) => "B melo",
            (Riff, _) => "synth riff",
            (AMelo, _) => "A melo",
            (BMelo, _) => "B melo",
            (ThemeA, _) => "theme A",
            (ThemeB, _) => "theme B",
            (Bridge, _) => "bridge",
            (Quiet, Family::Euro) => "quiet sabi",
            (Quiet, _) => "quiet drop",
            (Setup, _) => "setup",
            (Intro, _) => "intro",
            (Verse, _) => "verse",
            (Build, _) => "build",
            (Drop, _) => "drop",
            (Break, _) => "break",
            (Outro, _) => "outro",
        };
        match self.var.label() {
            Some(v) => format!("{base} {} ({v})", self.idx + 1),
            None => format!("{base} {}", self.idx + 1),
        }
    }
    /// 16 分単位の開始位置
    pub fn t(&self) -> i32 {
        (self.at as i32 - 1) * BAR
    }
}

/// 重ねる繋ぎで、前の曲のテンポから次の曲のテンポまでの差の上限 (BPM)。前の曲のテンポがこの差の内側に
/// 範囲がかかるジャンルへは重ねて繋げる ([`super::next_genre`])。3 BPM は 120 BPM で 2.5% (43 セント) で、
/// 可変速で寄せる分の音程のずれは半音単位でキーに見込み、残りは DJ がキー相性で見る
pub const OVERLAP_STEP: f64 = 3.0;

/// 重ねる繋ぎのテンポ: 前の曲から -2〜+2 BPM (0・±1 が多い) のランダムウォークを、ジャンルの範囲に収める。
/// 1 割は範囲の中央の側へ 1 BPM。
/// 前の曲が別のジャンル (範囲の外) なら範囲の端に寄る ([`OVERLAP_STEP`] 以内)
fn tempo_walk(rng: &mut Rng, g: &'static GenreDef, prev: f64) -> f64 {
    let (lo, hi) = g.bpm;
    let step = *rng.weighted(&[
        (-2.0, 0.1),
        (-1.0, 0.25),
        (0.0, 0.3),
        (1.0, 0.25),
        (2.0, 0.1),
    ]);
    // 範囲の中央の側へ 1 割ずつ寄せる (広い範囲の端に張り付かず、典型的なテンポへ戻る。重ねる種類に固定していても、
    // 中央を通って隣のジャンルの域へ届く)
    let toward = if prev.round() < (lo + hi) / 2.0 {
        1.0
    } else {
        -1.0
    };
    let step = if rng.chance(0.1) { toward } else { step };
    (prev.round() + step).clamp(lo, hi)
}

/// 音色・エフェクトの ms 指定の値を決めたときのテンポ (以前の生成テンポ 140〜150 の中央)。ms 指定のうち拍に
/// 合わせるべきもの (サイドチェインのリリースなど) はこのテンポとの比で伸縮する
pub const SOUND_BPM: f64 = 145.0;

/// ジャンルごとの生成テンポの範囲 (BPM)。ジャンルの典型的なテンポ ([`GenreDef::bpm`])。
/// 以前は DJ のロングミックスのため全ジャンル 140〜150 BPM に揃えていたが、テンポもキーも重ねない繋ぎで
/// 大きく変えられるので、ジャンル本来のテンポにした。テンポ域が離れたジャンルの間は重ねない繋ぎになる ([`super::next_genre`])
pub fn bpm_range(g: impl Into<&'static GenreDef>) -> (f64, f64) {
    g.into().bpm
}

/// 明るさの設定の段階ごとのスケールの重み (docs/harmony.md 11 章)。ジャンルの文法で成立するスケールだけ残す
/// (フリギアはトランス・big room、リディアはユーロビート以外)
fn mood_scales(g: &'static GenreDef, m: i8) -> Vec<(Scale, f64)> {
    use Scale::*;
    let level: &[(Scale, f64)] = match m.clamp(-2, 2) {
        2 => &[(Lydian, 0.4), (Major, 0.6)],
        1 => &[(Major, 0.5), (Mixolydian, 0.5)],
        0 => &[(Mixolydian, 0.5), (Dorian, 0.5)],
        -1 => &[(Dorian, 0.5), (Minor, 0.5)],
        _ => &[(Minor, 0.6), (Phrygian, 0.4)],
    };
    let ok = g.mood_scales;
    level
        .iter()
        .copied()
        .filter(|x| ok.contains(&x.0))
        .collect()
}

/// 進行・借用和音・転調をどちらの明るさへ寄せるか (正 = 明るく)。おまかせは None。中間の設定では、選んだスケールと
/// 逆の向き (長調系なら暗く、短調系なら明るく) へ寄せて中間に近づける
fn lean(scale: Scale, mood: Option<i8>) -> Option<f64> {
    mood.map(|m| match m {
        0 => -2.0 * mode_brightness(scale),
        1 | -1 => 0.5 * m as f64,
        _ => m as f64,
    })
}

/// 進行の素材の明暗の傾き (-1〜1): 長三和音 +1・短三和音と減三和音 -1 の平均。最初の和音 (vi 始まりは陰る) と
/// 主和音は 2 倍に数える。長調でも vi・iii が多いと低く、短調でも bVI・bVII・bIII が多いと高くなる
fn tilt(scale: Scale, bars: &[String]) -> f64 {
    let (mut sum, mut w) = (0.0, 0.0);
    for (i, bar) in bars.iter().enumerate() {
        let cs: Vec<&str> = bar.split_whitespace().collect();
        for c in &cs {
            let rc = Chord::parse(c).unwrap().resolve(scale);
            let t = &rc.tones[..rc.len];
            let q = match (t.get(1), t.get(2)) {
                (Some(4), Some(7)) => 1.0,
                (Some(3), Some(6 | 7)) => -1.0,
                _ => 0.0,
            };
            let tonic = (scale.semis(rc.root_step) + rc.acc).rem_euclid(12) == 0;
            let k =
                if i == 0 { 2.0 } else { 1.0 } * if tonic { 2.0 } else { 1.0 } / cs.len() as f64;
            sum += q * k;
            w += k;
        }
    }
    if w > 0.0 { sum / w } else { 0.0 }
}

/// 進行の素材を選ぶ。おまかせ (`lean` が None) は従来どおり一様に選ぶ。設定があれば、素材の明暗の傾き ([`tilt`]) が
/// `lean` の向きのものを重くする (どちらも乱数を 1 回使う)
fn choose<'a, T>(rng: &mut Rng, xs: &'a [T], lean: Option<f64>, tilt: impl Fn(&T) -> f64) -> &'a T {
    let Some(l) = lean else {
        return rng.pick(xs);
    };
    let t: Vec<f64> = xs.iter().map(tilt).collect();
    let mean = t.iter().sum::<f64>() / t.len() as f64;
    let w: Vec<(usize, f64)> = t
        .iter()
        .enumerate()
        .map(|(i, x)| (i, (2.5 * l * (x - mean)).exp()))
        .collect();
    &xs[*rng.weighted(&w)]
}

pub type Pair = (&'static str, &'static str);

/// ジャンルごとのコード進行の素材 ([`GenreDef::progs`])。(問い 4 小節, 答え 4 小節) の組。
/// 各ジャンルの定番は docs/harmony.md 14 章。ジャンルをまたいで同じ 4 小節の骨格にならないよう、i–VI–III–VII は
/// トランス・big room、vi–IV–I–V は big room・トランス、I–V–vi–IV はシンセウェーブ・チップチューン、王道進行はユーロビートに寄せた
/// ジャンルごとの編曲の型 ([`GenreDef::arrange`])
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrangeDef {
    /// ハウスの編曲: 主旋律がピアノ (落ちサビ・ブレイクの主題も lead)、サビの終止を開く、7 度のパッド、シェイカー、
    /// ドロップのパーカッションは頭から
    pub house: bool,
    /// ビルドでアルペジオを鳴らし、フィルタとディレイを開いていく
    pub build_arp: bool,
    /// ドロップ・ブレイクの頭にフォール (下降する効果音) を鳴らす
    pub fall: bool,
    /// ブリッジ (C メロ) でアルペジオを鳴らす
    pub bridge_arp: bool,
    /// ブレイクの後半に裏打ちのハットを入れる
    pub break_hat: bool,
    /// ビルドのスネアロールに、直前のセクションの主旋律の断片を詰めながら持ち込む
    pub build_lead: bool,
    /// ヴァースで主題を予告する型
    pub verse_tease: Tease,
    /// 山のブロックで高域のパッドの代わりにシェイカーの 16 分を足す
    pub climax_shaker: bool,
    /// イントロ (とフィルタを開く型のセットアップの後半) にバックビート (クラップ) を入れる
    pub intro_backbeat: bool,
    /// 主旋律を繰り返し (loop) で置く: ドロップ後半のオクターブ上の重ねは、後半の頭をまたぐ繰り返しの後半の分だけ
    pub lead_loops: bool,
    /// クライマックス (最後の山のドロップ) のリズムの格子。3 連は euphoric だけ (grid.rs)
    #[serde(default)]
    pub climax_grid: grid::Grid,
}

impl ArrangeDef {
    /// 既定値 (どの型も使わない)
    pub const DEFAULT: ArrangeDef = ArrangeDef {
        house: false,
        build_arp: false,
        fall: false,
        bridge_arp: false,
        break_hat: false,
        build_lead: false,
        verse_tease: Tease::None,
        climax_shaker: false,
        intro_backbeat: false,
        lead_loops: false,
        climax_grid: grid::Grid::Straight,
    };
}

/// ヴァースで主題を予告する型 ([`ArrangeDef::verse_tease`])
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tease {
    None,
    /// 主題を 2 倍の長さに伸ばしてハーフタイムで鳴らす (コードも主題の進行を伸ばす。big room)
    HalfTime,
    /// 後半に主題の断片を鍵盤で鳴らす (トランス)
    Fragment,
    /// 32 小節以上のヴァースだけ、後半 16 小節に主題の頭の 1 小節を 4 小節ごとに鍵盤で鳴らす (シンセウェーブの器楽型。
    /// 最初のサビまで主旋律が長く無い曲。docs/genres/synthwave.md 16.3)
    Long,
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgDef {
    /// サビ / ドロップ / 主題 A: 短調系 (短調・ドリア)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub minor: &'static [Pair],
    /// サビ / ドロップ / 主題 A: 長調系 (長調・リディア)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub major: &'static [Pair],
    /// フリギア・ミクソリディアの専用の表 (None は [`PHRYGIAN_HOOKS`]・[`MIXOLYDIAN_HOOKS`])
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub phrygian: Option<&'static [Pair]>,
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub mixolydian: Option<&'static [Pair]>,
    /// 副主題 (ユーロビートの A メロ・B メロ、チップチューンの主題 B) の (a, b)。短調系 (フリギアを含む)・長調系。ダンス系は空
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub sub_minor: (&'static [Pair], &'static [Pair]),
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub sub_major: (&'static [Pair], &'static [Pair]),
}

impl ProgDef {
    /// 既定値 (表は空。短調系・長調系の表はジャンルが書く)
    pub const DEFAULT: ProgDef = ProgDef {
        minor: &[],
        major: &[],
        phrygian: None,
        mixolydian: None,
        sub_minor: (&[], &[]),
        sub_major: (&[], &[]),
    };
}

/// フリギア (専用の表が無いジャンルの、明るさの設定が「とても暗い」とき): bII → i の終止 (フリギア終止) を使う
const PHRYGIAN_HOOKS: &[Pair] = &[
    ("1 | 2 | 1 | 2", "1 | 2 | 7 | 1"),
    ("1 | 6 | 2 | 1", "1 | 6 | 7 2 | 1"),
    ("1 | 7 | 6 | 2", "1 | 7 | 6 2 | 1"),
];

/// ミクソリディア (専用の表が無いジャンルの、明るさの設定があるとき): bVII を使う
const MIXOLYDIAN_HOOKS: &[Pair] = &[
    ("1 | 7 | 4 | 1", "1 | 7 | 4 5 | 1"),
    ("1 | 4 | 7 | 4", "1 | 4 | 7 | 1"),
    ("4 | 7 | 1 | 1", "4 | 7 | 4 | 1"),
];

/// コード進行の素材。(問い 4 小節, 答え 4 小節) の組は、答えの最後が主音を含むコードになるようにした
struct Progs {
    /// サビ / ドロップ / 主題 A (8 小節)
    hook: Vec<String>,
    /// 副主題 (ユーロビートの A メロ・B メロ、チップチューンの主題 B)
    a: Vec<String>,
    b: Vec<String>,
    /// ビルド (4 小節、長さに合わせて引き伸ばす)
    build: Vec<String>,
    /// ブリッジ (C メロ、8 小節)。チップチューンは副主題の B
    bridge: Vec<String>,
}

fn bars_of(s: &str) -> Vec<String> {
    s.split('|').map(|x| x.trim().to_string()).collect()
}

fn pair(p: &Pair) -> Vec<String> {
    let mut v = bars_of(p.0);
    v.extend(bars_of(p.1));
    v
}

fn progs(rng: &mut Rng, g: &'static GenreDef, scale: Scale, lean: Option<f64>) -> Progs {
    let minor = matches!(scale, Scale::Minor | Scale::Dorian | Scale::Phrygian);
    let d = &g.progs;
    let hooks = match scale {
        Scale::Phrygian => d.phrygian.unwrap_or(PHRYGIAN_HOOKS),
        Scale::Mixolydian => d.mixolydian.unwrap_or(MIXOLYDIAN_HOOKS),
        _ if minor => d.minor,
        _ => d.major,
    };
    // 明るさの設定があるときだけ足す素材 (おまかせの選び方を変えないよう、従来の一覧には入れない)。
    // 短調の i–iv–v (自然短音階の v。導音が無い) は最も暗く、長調の I–IV–V だけの進行は最も明るい
    let extra: &[Pair] = match lean {
        Some(l) if l < 0.0 && minor && scale != Scale::Phrygian => &[
            ("1 | 4 | 1 | 5", "1 | 4 | 5 | 1"),
            ("1 | 4 | 6 | 5", "1 | 4 | 5 | 1"),
        ],
        Some(l) if l > 0.0 && matches!(scale, Scale::Major | Scale::Lydian) => &[
            ("1 | 4 | 5 | 4", "1 | 4 | 5 | 1"),
            ("1 | 5 | 4 | 5", "1 | 5 | 4 5 | 1"),
        ],
        _ => &[],
    };
    let hooks: Vec<Pair> = hooks.iter().chain(extra).copied().collect();
    let hooks = &hooks[..];
    let (a, b) = if minor { d.sub_minor } else { d.sub_major };
    let build: &[&str] = if minor {
        &["4 | 5 | 6 | 7", "6 | 7 | 6 | 7", "4 | 4 | 5 | 5(maj)"]
    } else {
        &["4 | 5 | 4 | 5", "4 | 5 | 6 | 5", "2 | 4 | 5 | 5"]
    };
    // ブリッジ (C メロ): サビと違う和音 (IV や vi) から始め、最後は V (短調は bVII / V) でサビへ渡す
    let bridges: &[Pair] = if minor {
        &[
            ("6 | 7 | 4 | 1", "6 | 7 | 4 | 5(maj)"),
            ("4 | 6 | 7 | 1", "4 | 6 | 7 | 7"),
        ]
    } else {
        &[
            ("4 | 5 | 3 | 6", "4 | 5 | 5 | 5"),
            ("2 | 3 | 4 | 5", "2 | 3 | 4 | 5"),
            ("4 | 1 | 4 | 1", "6 | 4 | 5 | 5"),
        ]
    };
    let tp = |p: &Pair| tilt(scale, &pair(p));
    let mut p = Progs {
        bridge: vec![],
        hook: pair(choose(rng, hooks, lean, tp)),
        a: if a.is_empty() {
            vec![]
        } else {
            pair(choose(rng, a, lean, tp))
        },
        b: if b.is_empty() {
            vec![]
        } else {
            pair(choose(rng, b, lean, tp))
        },
        build: bars_of(choose(rng, build, lean, |x| tilt(scale, &bars_of(x)))),
    };
    p.bridge = if g.family == Family::Chip {
        p.b.clone()
    } else {
        pair(choose(rng, bridges, lean, tp))
    };
    // スケールの上で減三和音になる度数 (ドリアの vi・ミクソリディアの iii など) は使わない
    for v in [&mut p.hook, &mut p.a, &mut p.b, &mut p.build, &mut p.bridge] {
        harmony::no_dim(scale, v);
    }
    p
}

fn cycle(v: &[String], n: u32) -> Vec<String> {
    (0..n as usize).map(|i| v[i % v.len()].clone()).collect()
}

/// 各コードを k 小節ずつに引き伸ばす (ブレイクで時間を引き伸ばす / ビルドの長さ合わせ)
fn stretch(v: &[String], k: u32, n: u32) -> Vec<String> {
    let s: Vec<String> = v
        .iter()
        .flat_map(|c| std::iter::repeat_n(c.clone(), k as usize))
        .collect();
    cycle(&s, n)
}

/// ユーロビートの最後のサビの前のキメの型 (docs/genres/eurobeat.md 4 章)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kime {
    /// キック・ベース・パッドが 3+3+2 で同じ和音を打つ
    Hits,
    /// 頭で和音を伸ばし、最後の 1〜2 拍を全休止 (ドロップ前のギャップと同じ仕組み。最長 2 拍)
    Rest(u8),
    /// 頭で和音を伸ばし、2 拍目からタム回し
    Toms,
}

pub struct Plan {
    pub genre: &'static GenreDef,
    pub seed: u64,
    pub(super) title: String,
    pub bpm: f64,
    pub scale: Scale,
    /// 主音 (MIDI)。度数 1 の高さ
    pub root: i32,
    pub secs: Vec<Sec>,
    pub bars: u32,
    /// 小節ごとのコード (度数表記、1 小節に複数なら空白区切り)
    pub chords: Vec<String>,
    /// 転調 (小節順。docs/modulation.md): 上げて最後まで (lift)、一時転調 (away) とその戻り (home)
    pub mods: Vec<harmony::Mod>,
    /// 全パートを止める「キメ」の小節 (ユーロビートの転調前)
    pub kime: Option<u32>,
    /// キメの小節の型 (キメのある曲だけ意味を持つ)
    pub kime_kind: Kime,
    /// 進行に入れた借用和音・変化和音の種類 (テストの集計用)
    #[cfg_attr(not(test), allow(dead_code))]
    pub colors: Vec<&'static str>,
    /// サビの素材の和声リズムの型 (`harmony::shape_hook`。集計用)
    #[cfg_attr(not(test), allow(dead_code))]
    pub hook_shape: &'static str,
    /// ビルドの進行の型 (1 回目・2 回目以降。docs/harmony.md 9 章)
    #[cfg_attr(not(test), allow(dead_code))]
    pub build_kinds: [&'static str; 2],
    /// 頂点の sus に使える残りの数 (曲ごとの sus の上限から place_colors の分を引いたもの)
    pub(super) sus_left: usize,
    /// 転回形にした (小節, コード) (docs/harmony.md 12 章。集計用)
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) inversions: Vec<(u32, String)>,
    /// 小節ごと・コードごとのルート位置のベースのオクターブ (譜面のコードのオクターブ記号。`inversion::bass_line`)
    pub(super) bass_oct: Vec<Vec<i32>>,
    /// メロディ用トラックのオクターブ
    pub lead_oct: i32,
    pub kit: Kit,
    /// ドロップ (開始小節) ごとのメロディの最高音の小節
    pub peaks: BTreeMap<u32, u32>,
    /// 主旋律の音の (頭, 終わり) (曲頭からの拍。バッキングのキメ・合いの手・食いの判定用。編曲の直前に載せる)
    pub melody: Vec<(f64, f64)>,
    /// 句の終わりを空けて別の楽器が返す小節 ([`super::reply`])。ドラムのフィルを重ねないために見る
    pub replies: Vec<u32>,
    /// 最後のドロップで主題を崩して上がったか ([`super::climb_last_drop`])
    pub(super) climbed: bool,
    /// ユーロビートのサビの動きの型 (`ThemeDef::moves`) の引き直しの何回目か。None なら掛けない (元のリズムを作るとき)
    pub(super) take: Option<u64>,
    /// エネルギーカーブの型 (form.rs。集計用)
    #[cfg_attr(not(test), allow(dead_code))]
    pub arc: form::Arc,
    /// イントロとアウトロの型
    pub intro: ending::IntroKind,
    pub outro: ending::OutroKind,
    /// セットアップのベースの入り方
    pub setup_bass: ending::SetupBass,
    /// 重ねる繋ぎで、セットアップの小節ごとに重なる前の曲の音 (この曲のキーでのピッチクラスのビットマスク。
    /// 8 小節の繋ぎと 16 小節のロングミックスの両方。重ねない繋ぎは 0)。ここと半音でぶつかるアプローチの音・
    /// 2 つ目の音は置かない
    pub(super) setup_avoid: [u16; 8],
}

impl Plan {
    /// 小節 `bar` (1 始まり) の主音の、曲頭の主音からの半音 (転調の幅の和)
    pub fn key_off(&self, bar: u32) -> i32 {
        self.mods
            .iter()
            .filter(|m| m.bar <= bar)
            .map(|m| m.semis)
            .sum()
    }

    /// 小節 `bar` (1 始まり) の頭で起きる転調
    pub fn mod_at(&self, bar: u32) -> Option<&harmony::Mod> {
        self.mods.iter().find(|m| m.bar == bar)
    }

    /// 譜面に書く小節 i (0 始まり) のコード。ルート位置のベースのオクターブ記号 (`6,`) を付ける
    pub(super) fn chord_text(&self, i: usize) -> String {
        self.chords[i]
            .split_whitespace()
            .enumerate()
            .map(|(k, t)| {
                let o = self.bass_oct_at(i, k);
                let mark = if o > 0 { "'" } else { "," };
                format!("{t}{}", mark.repeat(o.unsigned_abs() as usize))
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// 小節 i (0 始まり) の k 番目のコードのベースのオクターブ (オクターブ記号の数)
    pub(super) fn bass_oct_at(&self, i: usize, k: usize) -> i32 {
        self.bass_oct
            .get(i)
            .and_then(|v| v.get(k))
            .copied()
            .unwrap_or(0)
    }
}

/// 伴奏パターンの選択 (clip 名)
pub struct Kit {
    pub bass: &'static str,
    pub chords: &'static str,
    pub arp: &'static str,
    pub perc: &'static str,
}

pub(super) fn plan(genre: &'static GenreDef, seed: u64, opts: &Options) -> Plan {
    // 曲ごとの型違い (`GenreDef::variant`): 専用の乱数の系列で、この曲だけ別の定義で作る
    // (雛形のジャンルは引かず、選んだ雛形が `Trick::Variant` を宣言していれば型違いにする。構成の後で)
    let genre = match genre.variant {
        Some((v, p))
            if genre.form_templates.is_empty() && Rng::new(seed, "genre-variant").chance(p) =>
        {
            v
        }
        _ => genre,
    };
    let mut rng = Rng::new(seed, "plan");
    let (lo, hi) = genre.bpm;
    // 範囲の中で中央に寄せる (2 つの一様乱数の平均 = 三角分布)。典型的なテンポが多く、端も出る
    let u = (rng.f() + Rng::new(seed, "bpm").f()) / 2.0;
    let mut bpm = opts
        .bpm
        .unwrap_or_else(|| (lo + u * (hi - lo)).round())
        .clamp(20.0, 400.0);
    // 前の曲に重ねて入るなら、テンポはそこからのランダムウォーク (ジャンルの範囲に収める)。
    // 重ねる間は両方のデッキが同じテンポで鳴るので、テンポ差がそのまま音程のずれになる (2 BPM ≒ 24 セント)。
    // 重ねない繋ぎ (カット・エコーアウトなど) は B が自分のテンポで入るので、ジャンルの範囲から新しく選ぶ
    if let (None, Some(a)) = (opts.bpm, &opts.after)
        && a.link == Link::Overlap
    {
        bpm = tempo_walk(&mut Rng::new(seed, "tempo"), genre, a.bpm);
    }
    // 構成: エネルギーカーブの型 × ジャンルの文法 × 変奏の規則から、2:00〜5:00 に収まるものを作る (form.rs)。
    // 以前の固定の一覧から選んでいたときと同じだけ plan の乱数を進めて、キーや進行の選び方を変えない
    rng.f();
    // 雛形を宣言したジャンルは雛形から (同じ乱数の系列。雛形の無いジャンルは今まで通り)
    let (arc, form) = if genre.form_templates.is_empty() {
        let (arc, f) = form::generate(&mut Rng::new(seed, "form"), genre, bpm);
        (arc, f.into_iter().map(|x| (x, None)).collect())
    } else {
        form::from_templates(
            &mut Rng::new(seed, "form"),
            genre,
            bpm,
            opts.after.as_ref().map(|a| a.link),
        )
    };
    let genre = match genre.variant {
        Some((v, _))
            if form
                .iter()
                .any(|x| x.1.is_some_and(|t| t.has(form::Trick::Variant))) =>
        {
            v
        }
        _ => genre,
    };
    let mut secs = vec![];
    let mut at = 1;
    for ((part, bars, var), tpl) in form {
        let idx = secs.iter().filter(|s: &&Sec| s.part == part).count();
        secs.push(Sec {
            part,
            at,
            bars,
            idx,
            var,
            grid: grid::Grid::Straight,
            tpl,
        });
        at += bars;
    }
    grid::mark_climax(&mut secs, genre.arrange.climax_grid);
    let bars = at - 1;

    // 明るさの設定があれば、その段階のスケールの重み (乱数は同じく 1 回)
    let scale = match opts.mood {
        None => *rng.weighted(genre.scales),
        Some(m) => *rng.weighted(&mood_scales(genre, m)),
    };
    let lean = lean(scale, opts.mood);
    let mut root = 57 + rng.range(0, 11); // A3〜G#4
    // 前の曲があれば、キーは同じキー (相対調を含む) か 5 度上・下。重ねる繋ぎなら、重ねる間のテンポ差による
    // 音程のずれ (半音単位に丸めたもの) も見込む (重ねない繋ぎは可変速しないのでずれない)
    let shift = opts
        .after
        .as_ref()
        .filter(|a| a.link == Link::Overlap)
        .map_or(0, |a| (12.0 * (a.bpm / bpm).log2()).round() as i32);
    if let Some(a) = opts.after.as_ref().filter(|a| a.link == Link::Overlap) {
        let rel = *Rng::new(seed, "after").weighted(&[(0, 0.6), (7, 0.2), (5, 0.2)]);
        let class_off = class_offset(scale);
        let pc = a.key_class + rel - shift - class_off;
        root = 57 + (pc - 57).rem_euclid(12);
    }
    let mut progs = progs(&mut rng, genre, scale, lean);
    // サビの素材の和声リズムの型 (2 小節ずつ・問いの終わりで押し出す。乱数は専用の系列。docs/harmony.md 14 章)
    let hook_shape = harmony::shape_hook(
        &mut Rng::new(seed, "hook-shape"),
        genre,
        scale,
        &mut progs.hook,
    );
    // 借用和音・変化和音: 進行の素材に入れる (同じ素材のセクションは同じ和音になる)
    let mut hr = Rng::new(seed, "harmony");
    let (intro, outro) = ending::pick(&mut Rng::new(seed, "ending"), genre);
    let tail = opts.after.as_ref().is_some_and(|a| a.link == Link::Tail);
    let setup_bass = ending::pick_setup_bass(&mut Rng::new(seed, "setup-bass"), tail);
    // セットアップのベースを頭から薄く (`SetupDef::bass`。余韻の残る繋ぎは後半からのまま)
    let setup_bass = if genre.setup.bass && !tail {
        ending::SetupBass::Swell
    } else {
        setup_bass
    };
    // 基本はダイアトニック。彩りは要所だけ (docs/harmony.md 8 章: 以前はサビに 1〜2 個、A/B メロに 6 割、ビルドに 5 割)
    let p_hook = genre.harmony.hook_colors;
    let n_hook = if p_hook > 0.0 {
        hr.chance(p_hook) as usize
    } else {
        0
    };
    let mut colors = harmony::colorize(&mut hr, genre, scale, &mut progs.hook, n_hook, lean);
    let n = hr.chance(0.3) as usize;
    let c = harmony::colorize(&mut hr, genre, scale, &mut progs.build, n, lean);
    // ビルド (B メロ相当) の進行の型 (docs/harmony.md 9 章)。従来の上昇系はユーロビートの B メロ・チップチューンのブリッジ・ダンス系のビルドの素材
    let rising = match genre.family {
        Family::Euro => &progs.b,
        Family::Chip => &progs.bridge,
        Family::Dance => &progs.build,
    };
    let builds = harmony::builds(
        &mut Rng::new(seed, "build"),
        genre,
        scale,
        &progs.hook,
        rising,
    );
    if genre.family == Family::Dance && builds.kinds().contains(&"rising") {
        colors.extend(c);
    }
    if genre.family == Family::Euro {
        progs.b = builds.lay(scale, 0, 8);
    }
    for v in [&mut progs.a, &mut progs.b] {
        if !v.is_empty() {
            let n = hr.chance(0.35) as usize;
            colors.extend(harmony::colorize(&mut hr, genre, scale, v, n, lean));
        }
    }
    let minor = matches!(scale, Scale::Minor | Scale::Dorian | Scale::Phrygian);
    // 上げる転調は明るく聞こえるので、明るさの設定でダンス系の転調の確率を変える (とても暗いでは上げない)
    let up = |p: f64| lean.map_or(p, |l| (p * (1.0 + 0.5 * l)).clamp(0.0, 0.6));

    // 上げる転調 (`HarmonyDef::lift`): チップチューンは最後の主題 A で時々上げる。他 (ユーロビートを含む) は時々 (docs 1.3 / 2.3 / 3.3)
    let drops = secs.iter().filter(|s| s.part == Drop).count();
    let peak = if genre.family == Family::Chip {
        ThemeA
    } else {
        Drop
    };
    // 雛形の行が上げる転調を宣言していれば、その行 (の最後のセクション。下でダブルドロップの頭へ戻す) で必ず上げる
    let tpl_lift = secs
        .iter()
        .rposition(|s| s.tpl.is_some_and(|t| t.has(form::Trick::Lift)));
    let target = match genre.harmony.lift {
        _ if tpl_lift.is_some() => tpl_lift,
        harmony::Lift::Last => secs.iter().rposition(|s| s.part == peak),
        // チップの系統は主題 A が山 (ドロップが無い)。共有の系列の回数を変えないよう専用の系列で引く
        harmony::Lift::Chance(p) if genre.family == Family::Chip => Rng::new(seed, "chip-lift")
            .chance(up(p))
            .then(|| secs.iter().rposition(|s| s.part == peak))
            .flatten(),
        harmony::Lift::Chance(p) if drops > 1 && rng.chance(up(p)) => {
            secs.iter().rposition(|s| s.part == peak)
        }
        _ => None,
    };
    let dance = genre.family == Family::Dance;
    // ダンス系でドロップが続く (ダブルドロップ) ときは、続きの 2 つ目ではなく最初のドロップの頭 (ビルドの後) で上げる
    // 雛形の 1 行を分けたセクション (チップチューンの 32 小節の主題 A) も行の頭で上げる
    let same_row = |i: usize| {
        secs[i]
            .tpl
            .is_some_and(|t| secs[i - 1].tpl.is_some_and(|u| std::ptr::eq(t, u)))
    };
    let target = target.map(|mut i| {
        while i > 0 && (dance && secs[i - 1].part == Drop || same_row(i)) {
            i -= 1;
        }
        i
    });
    let semis = *rng.pick_or_only(genre.harmony.lift_semis);
    let lead_oct = if root < 64 { 1 } else { 0 };
    // 転調後の主音の範囲: ベースが低くなりすぎない (主音 A3 = 57 以上。inversion::BAND の下限) ・リードが上がりすぎない
    // (メロディ用トラックのオクターブを含めた主音が、従来の最も高い場合 = D#4 の 1 オクターブ上 + 全音 = 77 まで)
    let fits = |off: i32| root + off >= 57 && root + 12 * lead_oct + off <= 77;
    // 短 3 度上げる (アニソンの定番。docs/modulation.md、`HarmonyDef::lift_m3`): ユーロビート・チップチューン・トランスの 2 割。乱数は専用の系列
    let semis = if genre.harmony.lift_m3 && Rng::new(seed, "lift-m3").chance(0.2) && fits(3) {
        3
    } else {
        semis
    };
    // 一時転調 (docs/modulation.md 3 章): ブレイクダウン・C メロ・落ちサビ・主題 B のどれか 1 つだけ別のキーへ行き、
    // 次のセクションの頭で戻る (次が上げる転調のセクションなら、そこへ直接)。スケールは変えない (長調 ↔ 短調にしない)。
    // テクノ・ディープハウス・ダブステップは転調しない。とても暗い / 暗いでは下へ、明るい / とても明るいでは上へだけ行く
    let mut ar = Rng::new(seed, "away");
    let away = if ar.chance(genre.harmony.away) {
        let cand: Vec<usize> = (2..secs.len().saturating_sub(1))
            .filter(|&i| {
                let ok = match genre.family {
                    Family::Dance => secs[i].part == Break,
                    Family::Euro => matches!(secs[i].part, Bridge | Quiet),
                    Family::Chip => secs[i].part == ThemeB,
                };
                ok && target.is_none_or(|t| i < t)
                    && !matches!(secs[i - 1].part, Setup | Intro)
                    && secs[i + 1].part != Outro
            })
            .collect();
        (!cand.is_empty()).then(|| *ar.pick(&cand)).and_then(|i| {
            let last = target == Some(i + 1);
            let offs: Vec<(i32, f64)> = harmony::away_offsets(genre, secs[i].part, last)
                .iter()
                .copied()
                .filter(|&(x, _)| {
                    fits(x)
                        && !(last && x == semis)
                        && opts
                            .mood
                            .is_none_or(|m| (m >= 0 || x < 0) && (m <= 0 || x > 0))
                })
                .collect();
            (!offs.is_empty()).then(|| (i, *ar.weighted(&offs)))
        })
    } else {
        None
    };
    // 転調するセクション (番号, 曲頭からの半音, 型) の並び
    let mut keys: Vec<(usize, i32, harmony::ModKind)> = vec![];
    if let Some((i, x)) = away {
        keys.push((i, x, harmony::ModKind::Away));
        if target != Some(i + 1) {
            keys.push((i + 1, 0, harmony::ModKind::Home));
        }
    }
    if let Some(t) = target {
        keys.push((t, semis, harmony::ModKind::Lift));
    }
    // キメ (全休止) は転調するセクションの直前の 1 小節。転調そのものはセクションの頭 (8 小節の倍数 + 1 小節目) で行う
    // 転調しない曲も半分は最後のサビの直前にキメを入れる (ユーザーの仕様 2026-12-16 回答 6、docs/genres/eurobeat.md 3.2)。
    // 乱数は専用の系列 (ほかの選択を変えない)
    let mut kr = Rng::new(seed, "euro-kime");
    let kime_at = match (genre.family, target) {
        (Family::Euro, Some(i)) => Some(i),
        (Family::Euro, None) if kr.chance(0.5) => {
            secs.iter().rposition(|s| s.part == Drop).filter(|&i| i > 0)
        }
        _ => None,
    };
    let kime = kime_at.map(|i| secs[i].at - 1);
    // キメの型 (回答 7 通目、docs/genres/eurobeat.md 4 章): 全体で 3+3+2 の打ち込み 4・全休止 3・タム回し 3 の目安。
    // 転調の直前の小節はベースを止めない (docs/harmony.md 7.6) ので、全休止は転調しない曲だけ: 転調する曲は打ち込み 6・
    // タム回し 4、しない曲は打ち込み 2・全休止 6・タム回し 2 (キメのある曲は転調する曲としない曲がほぼ半々)。
    // キメの無い曲では引かない (同じ系列の続き。ほかの選択は変えない)
    // (一時転調の戻りがキメの次の小節に来る曲も転調する曲と同じ)
    let modulates = kime_at.is_some_and(|i| keys.iter().any(|k| k.0 == i));
    let kime_kind = match (kime, modulates) {
        (None, _) => Kime::Hits,
        (Some(_), true) => match kr.below(10) {
            0..=5 => Kime::Hits,
            _ => Kime::Toms,
        },
        (Some(_), false) => match kr.below(10) {
            0..=1 => Kime::Hits,
            2..=7 => Kime::Rest(*kr.pick(&[1, 2])),
            _ => Kime::Toms,
        },
    };
    // 転調する小節: 常にセクションの頭 (前のセクションの最後の 1〜2 小節で予兆 → 新しい展開の頭で転調)。
    // 以前はダンス系の 16 小節のサビで 40% を 9 小節目 (サビの途中) にしていたが、中途半端な位置に聞こえるのでやめた。
    // 予兆の乱数の系列をずらさないため、その判定の分は引いておく
    let mut fr = Rng::new(seed, "foreshadow");
    for &(i, ..) in &keys {
        if dance && secs[i].bars >= 16 {
            fr.chance(0.4);
        }
    }
    // (転調する小節, 直前のキーからの半音, 型)
    let mut prev_off = 0;
    let key_bars: Vec<(u32, i32, harmony::ModKind)> = keys
        .iter()
        .map(|&(i, off, kind)| {
            let rel = off - prev_off;
            prev_off = off;
            (secs[i].at, rel, kind)
        })
        .collect();
    // 転調の直前にはギャップを作らない (準備の和音のベースが途中で止まり、転調が唐突に聞こえる。docs/structure.md 3.7)。
    // 乱数は form で引き終えているので、転調しない曲は変わらない
    for i in keys.iter().map(|k| k.0).chain(kime_at) {
        if i > 0 && matches!(secs[i - 1].var, form::Var::Gap(_)) {
            secs[i - 1].var = form::Var::Plain;
        }
    }

    // セクションごとのコード
    let mut chords = vec![];
    for s in &secs {
        let n = s.bars;
        let mut v = match s.part {
            // コード楽器は鳴らない。ベースが根音を鳴らす (follow: root)。続くセクションの進行は後で写す
            Setup => vec!["1".into(); n as usize],
            Build => builds.lay(scale, s.idx, n),
            Bridge if genre.family == Family::Chip => builds.lay(scale, s.idx, n),
            Break if !genre.chord_loop => stretch(&progs.hook, 2, n),
            Verse if genre.arrange.verse_tease == Tease::HalfTime => stretch(&progs.hook, 2, n),
            AMelo => cycle(&progs.a, n),
            BMelo => cycle(&progs.b, n),
            ThemeB => cycle(&progs.a, n),
            Bridge => cycle(&progs.bridge, n),
            _ => cycle(&progs.hook, n),
        };
        if s.part == BMelo {
            *v.last_mut().unwrap() = if minor { "5(maj)" } else { "5" }.into();
        }
        if s.part == Outro && !genre.chord_loop {
            // 次の曲と重ねる区間なので、主和音と平行調の主和音 (半音を含まない) を 2 小節ずつ
            let rel = if minor { "3" } else { "6" };
            v = (0..n)
                .map(|i| if i / 2 % 2 == 0 { "1" } else { rel }.into())
                .collect();
            // 終止の I はアウトロの次の小節 (終わりの小節 ending::TAIL。譜面を書くときに主和音を置く)
            let k = v.len();
            v[k - 1] = "1".into();
            if genre.family == Family::Chip && !minor && k >= 2 {
                // マリオ終止 (bVI - bVII - I)
                v[k - 2] = "6b(maj)".into();
                v[k - 1] = "7b(maj)".into();
            }
            if outro == ending::OutroKind::Cadence && (genre.family != Family::Chip || minor) {
                // キメの小節 (アウトロの最後の小節) は IV-V (短調は iv-V) で、次の小節の I へ終止する
                v[k - 1] = if minor { "4 5(maj)" } else { "4 5" }.into();
            }
            // リディアの IV は減三和音なので II にする (他のスケールでは何もしない)
            harmony::no_dim(scale, &mut v);
        }
        chords.extend(v);
    }
    // 明るくする向きでは、ビルドの素材のサブドミナントマイナー (IV → iv) を IV のままにする
    if lean.is_some_and(|l| l > 0.0) && !minor {
        harmony::no_minor_iv(&mut chords);
    }
    // ビルドの型がスケールの上で減三和音になる度数を作らない (経過的な減和音は後の place_colors で入れる)
    if genre.harmony.build_no_dim {
        harmony::no_dim(scale, &mut chords);
    }
    // 前の曲と重ねる繋ぎなら、イントロ (セットアップの後) のコードを前の曲の最後の 8 小節と半音でぶつかりにくいものにする。
    // 16 小節のロングミックスは B のセットアップ (和音の楽器無し、ベースだけ) が A のアウトロの前の 8 小節、B のイントロの最初の 8 小節が
    // A の最後の 8 小節と重なる。8 小節の繋ぎ (フィルタスイープ・8 小節のロングミックス) はセットアップだけが重なる。
    // セットアップのベースの主音が前の曲の最後の 16 小節のどこかと半音でぶつかり、5 度ならぶつからなければ 5 度にする。
    // 余韻が残る繋ぎ (エコー / リバーブアウト) の余韻 (2 小節) はセットアップの前半 (ベース無し) の上なので、キーは合わせない
    if let Some(a) = opts.after.as_ref().filter(|a| a.link == Link::Overlap) {
        let prev = a.bars.iter().fold(0, |m, x| m | x);
        let note = |d: i32| 1u16 << (root + shift + d).rem_euclid(12);
        // フリギア (明るさの設定) の v は減三和音 (5 度上の三和音に 2 度の音が無い) なので、5 度にせず主音のまま
        if rubs(prev, note(0)) > 0 && rubs(prev, note(7)) == 0 && !harmony::is_dim(scale, "5") {
            chords[..secs[0].bars as usize].fill("5".into());
        }
    }
    // セットアップの k 小節目は、8 小節の繋ぎで A の最後の 8 小節の k 小節目、16 小節のロングミックスで A の最後の 16 小節の
    // k 小節目に重なる
    let setup_avoid = opts
        .after
        .as_ref()
        .filter(|a| a.link == Link::Overlap)
        .map_or([0; 8], |a| {
            std::array::from_fn(|k| {
                let m = a.bars[k] | a.bars[k + 8];
                (0..12)
                    .filter(|&x| m >> (x + shift).rem_euclid(12) & 1 == 1)
                    .fold(0u16, |acc, x| acc | 1 << x)
            })
        });
    if let Some(a) = opts.after.as_ref().filter(|a| a.link == Link::Overlap)
        && let Some(i) = secs.get(1).filter(|s| s.part == Intro)
    {
        let last: Vec<u16> = a.bars[8..].iter().chain(&a.bars[8..]).copied().collect();
        let (from, n) = (i.at as usize - 1, i.bars.min(8) as usize);
        harmony::fit_intro(scale, root + shift, &mut chords[from..from + n], &last);
    }
    // セットアップのベースは続くセクション (イントロ) の進行の根音をなぞる (同じ小節目の和音。和音の楽器は鳴らないので
    // ベースのルート追従だけに効く)。重ねる繋ぎで、その小節の根音が前の曲の重なる音と半音でぶつかるなら、上で決めた
    // 主音 (か 5 度) のままにする。docs/structure.md 3.15
    if let Some(next) = secs.get(1).filter(|_| secs[0].part == Setup) {
        let (n, from, len) = (
            secs[0].bars as usize,
            next.at as usize - 1,
            next.bars as usize,
        );
        for k in 0..n.min(8) {
            let c = chords[from + k % len].clone();
            // setup_avoid は小節ごと (重ねない繋ぎは 0 なので常に通る)
            let ok = c.split_whitespace().all(|c| {
                let rc = Chord::parse(c).unwrap().resolve(scale);
                let pc = (root + scale.semis(rc.root_step) + rc.acc).rem_euclid(12);
                rubs(setup_avoid[k], 1 << pc) == 0
            });
            if ok {
                chords[k] = c;
            }
        }
    }
    // 場所で決める sus / dim (盛り上げる直前・セクションの末尾)。転調の準備の小節は除く
    let spans: Vec<harmony::Span> = secs
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let next = secs.get(i + 1);
            let drop = |x: &Sec| x.kind() == SectionKind::Drop;
            harmony::Span {
                at: s.at as usize - 1,
                len: s.bars as usize,
                // 構成の雛形でブレイクから直接ドロップへ入る所 (ビルドを挟まない。breakbeat-hardcore の型 2) は、ブレイクの
                // 鍵盤の長い音がサビ前の sus4 の 3 度とぶつかるので、盛り上げる直前の彩りを置かない (docs/form_per_genre.md 9 章)
                next_drop: next.is_some_and(drop) && !(s.part == Break && s.tpl.is_some()),
                // ドロップの直後の sus2 はブレイクだけ (ユーロビートのリフの後の A メロなどはメロディを使い回すので入れない)
                after_drop: i > 0 && drop(&secs[i - 1]) && s.part == Break,
                group: s.part as usize,
            }
        })
        .collect();
    let skip: Vec<usize> = key_bars.iter().map(|k| k.0 as usize - 2).collect();
    let mut br = Rng::new(seed, "color-budget");
    let mut sus_left = harmony::sus_budget(&mut br, genre);
    let mut dims_left = harmony::dim_budget(&mut br, genre);
    colors.extend(harmony::place_colors(
        &mut hr,
        genre,
        scale,
        &mut chords,
        &spans,
        &skip,
        &mut sus_left,
        &mut dims_left,
    ));
    // 転調の準備: 転調するセクションの直前の小節 (ユーロビートはキメの小節) に新しいキーへ導くコードを置く。
    // まだ転調前なので旧キーの度数で書く (半音 2 つ上げなら 6 度の半音上など)
    // 一時転調 (行き・戻り) は和音で導く手法だけ (harmony::pick_away_method)。キメはユーロビートの上げる転調だけ
    let mut mods: Vec<harmony::Mod> = vec![];
    for &(mb, rel, kind) in &key_bars {
        let lift = kind == harmony::ModKind::Lift;
        let k = lift && kime.is_some();
        let m = if lift {
            harmony::pick_method(&mut hr, genre)
        } else {
            harmony::pick_away_method(&mut ar, genre)
        };
        // sus は 1 曲に 3 個まで (docs/harmony.md 8 章): 場所で決めた sus と前の転調の準備で使い切っていれば属七で導く
        // (ブレイクの多い曲は一時転調の行き・戻りと上げる転調が続く)
        let m = match m {
            harmony::ModMethod::SusDominant
                if chords
                    .iter()
                    .map(|c| c.matches("(sus").count())
                    .sum::<usize>()
                    >= 3 =>
            {
                harmony::ModMethod::Dominant
            }
            m => m,
        };
        let method = harmony::prepare(&mut chords, mb as usize - 2, scale, rel, m, k);
        // 転調の予兆: 準備の小節の前 (最大 7 小節前まで、イントロと、前の転調の後の 2 小節には入れない) に新しいキーへ
        // 近づく和音を置く。編曲の予兆 (ビルド・B メロのライザー、サビ内の転調の前のライザー、ユーロビートのキメ) も名前に記録する
        let last = mb as usize - 2;
        let intro_end = secs
            .iter()
            .find(|x| !matches!(x.part, Setup | Intro))
            .map_or(0, |x| x.at as usize - 1);
        let after_prev = mods.last().map_or(0, |x| x.bar as usize + 1);
        let first = last
            .saturating_sub(7)
            .max(intro_end)
            .max(after_prev)
            .min(last);
        let before = chords.clone();
        let mut fore =
            harmony::foreshadow(&mut fr, genre, scale, rel, &mut chords, first..last, method);
        let prev = secs.iter().rfind(|x| x.end() <= mb);
        if dance || prev.is_some_and(|x| matches!(x.part, BMelo | Bridge | Quiet)) {
            fore.push("riser");
        }
        if k {
            fore.push("kime");
        }
        let fore_from = (first..last)
            .find(|&i| chords[i] != before[i])
            .map(|i| i as u32 + 1);
        mods.push(harmony::Mod {
            bar: mb,
            semis: rel,
            kind,
            method,
            fore,
            fore_from,
        });
    }
    // テクノはスタブ・アルペジオ・ベースをスケール内の音だけにする: 短調の V (和声的短音階の長三和音) を
    // 自然短音階の v に戻す (ビルドの終わり・ドロップへの繋ぎで作られる)
    if genre.harmony.diatonic {
        for c in &mut chords {
            // (フリギアは v が減三和音になるので VII にする)
            let v = if harmony::is_dim(scale, "5") {
                "7"
            } else {
                "5"
            };
            // 頂点の前の Vsus4 も VIIsus4 にする (サイケデリックトランス。テクノは従来のまま)
            if genre.harmony.sus_seven && v == "7" {
                *c = c.replace("5(sus4)", "7(sus4)");
            }
            *c = c.replace("5(maj)", v);
        }
    }

    let d = &genre.rhythm;
    let kit = Kit {
        bass: rng.pick(d.bass),
        chords: rng.pick_or_only(d.chords),
        arp: rng.pick_or_only(d.arp),
        perc: rng.pick_or_only(d.perc),
    };

    Plan {
        genre,
        seed,
        peaks: BTreeMap::new(),
        melody: vec![],
        replies: vec![],
        climbed: false,
        take: Some(0),
        arc,
        intro,
        setup_bass,
        setup_avoid,
        outro,
        // 曲名は曲ができてから決める (generate)
        title: opts.title.clone().unwrap_or_default(),
        bpm,
        scale,
        root,
        secs,
        bars,
        chords,
        mods,
        kime,
        kime_kind,
        colors,
        hook_shape,
        build_kinds: builds.kinds(),
        sus_left,
        inversions: vec![],
        bass_oct: vec![],
        lead_oct,
        kit,
    }
}

/// 度数 (段, 臨時記号) で書いた音を、主音が `semis` 半音高いキーの度数で読んだ音として書き直す
/// (転調の直前に鳴るアウフタクトを、まだ旧キーの区間で正しい高さにするため)
pub(super) fn respell(scale: Scale, step: i32, acc: i32, semis: i32) -> (i32, i32) {
    let target = scale.semis(step) + acc + semis;
    (step - 4..=step + 4)
        .map(|k| (k, target - scale.semis(k)))
        .min_by_key(|&(_, d)| (d.abs(), d < 0))
        .unwrap()
}

/// 主音の表記 (オクターブ 4 以外は数字を付ける)
pub(super) fn root_name(midi: i32) -> Root {
    const N: [&str; 12] = [
        "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    let oct = midi.div_euclid(12) - 1;
    let name = N[midi.rem_euclid(12) as usize];
    let s = if oct == 4 {
        name.to_string()
    } else {
        format!("{name}{oct}")
    };
    Root::parse(&s).unwrap()
}
