//! 作曲アルゴリズム: ジャンルと乱数シードから 1 曲分の譜面 ([`Score`]) を決定的に生成する。
//!
//! 手順:
//! 1. 計画: テンポ (全ジャンル 140〜150 BPM の中でジャンルごとの範囲)、曲構成 (2〜3 分に収まる型を選ぶ)、キーとスケール、コード進行、転調
//! 2. メロディ (`melody.rs`): モチーフのリズム骨格 → コードに沿った音高 → 変形してフレーズに展開
//! 3. 編曲: セクションごとにパートを抜き差しし、フィル・ライザー・フィルタのオートメーション・
//!    サイドチェイン・空間系を付ける。伴奏は短い clip を `follow: root` / `follow: chord` で
//!    コード進行に追従させて使い回す
//!
//! ジャンルごとの規則の根拠は docs/genres.md、メロディの作法は docs/melody.md (【確】= 出典あり、【補】= 補完)。

mod melody;
mod stats;

pub use stats::{MELODY_TRACKS, MelodyStats, analyze};

use crate::fx::{Autopan, Chorus, Crush, Delay, Drive, Duck, FilterFx, FxSpec, Reverb, Width};
use crate::score::{
    Chord, ChordBars, ChordProg, Clip, Curve, Follow, Genre, Instrument, KeyChange, Master, Meter,
    MeterChange, NoteSeq, Placement, Pos, Root, Scale, Score, Section, SectionKind, TempoChange,
    Track,
};
use crate::synth::{DrumKind, DrumParams, FilterMode, NoiseKind, SynthParams, Wave};
use melody::{BAR, Note};
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// 公開 API
// ---------------------------------------------------------------------------

/// 生成オプション
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// テンポを固定する (省略時はジャンルの範囲からシードで決める)
    pub bpm: Option<f64>,
    /// 曲名 (省略時はシードから作る)
    pub title: Option<String>,
}

/// 生成できるジャンル
pub const GENRES: [Genre; 5] = [
    Genre::House,
    Genre::Trance,
    Genre::Edm,
    Genre::Eurobeat,
    Genre::Chiptune,
];

impl std::str::FromStr for Genre {
    type Err = String;
    fn from_str(s: &str) -> Result<Genre, String> {
        match s.to_ascii_lowercase().as_str() {
            "house" => Ok(Genre::House),
            "trance" => Ok(Genre::Trance),
            "edm" => Ok(Genre::Edm),
            "eurobeat" | "euro-beat" => Ok(Genre::Eurobeat),
            "chiptune" => Ok(Genre::Chiptune),
            _ => Err(format!(
                "未知のジャンル '{s}' (house / trance / edm / eurobeat / chiptune)"
            )),
        }
    }
}

/// 無限再生用: 呼ぶたびに、有効なジャンル (空なら全ジャンル) からランダムに 1 曲作る関数を返す。
/// 同じ `seed` と同じ呼び出し列からは同じ曲順になる
pub fn endless(seed: u64) -> impl FnMut(&[Genre]) -> Score + Send {
    let mut state = seed;
    move |genres| {
        // SplitMix64
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let pool = if genres.is_empty() {
            &GENRES[..]
        } else {
            genres
        };
        let genre = pool[(z >> 32) as usize % pool.len()];
        generate(genre, z & 0xFFFF_FFFF, &Options::default())
    }
}

/// 1 曲生成する。同じ (genre, seed, opts) からは常に同じ譜面になる。
pub fn generate(genre: Genre, seed: u64, opts: &Options) -> Score {
    // ジャンルが違えば同じシードでも別の曲になるよう、乱数の種にジャンルを混ぜる
    let mixed = seed ^ (genre as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut plan = plan(genre, mixed, opts);
    plan.seed = seed;
    let harm = Harm::new(plan.scale, &plan.chords);
    let mut b = Builder::new(plan.kime, plan.secs.iter().map(|s| s.at).collect());
    arrange(&mut b, &plan, &mut Rng::new(mixed, "arrange"));
    let mel = compose_melody(&plan, &harm, &mut Rng::new(mixed, "melody"));
    emit_melody(&mut b, &plan, mel);
    layer_copies(&mut b, &plan);
    b.finish(&plan)
}

// ---------------------------------------------------------------------------
// 乱数 (SplitMix64)
// ---------------------------------------------------------------------------

/// 小さな決定的 PRNG。用途 (ラベル) ごとに独立した系列を作り、あるパートの生成手順を
/// 変えても他のパートの結果が変わらないようにする。
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64, label: &str) -> Rng {
        let mut h = 0xcbf2_9ce4_8422_2325u64; // FNV-1a
        for b in label.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
        Rng(seed ^ h)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// [0, 1)
    pub(crate) fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub(crate) fn chance(&mut self, p: f64) -> bool {
        self.f() < p
    }
    /// [0, n)
    pub(crate) fn below(&mut self, n: usize) -> usize {
        ((self.f() * n as f64) as usize).min(n.saturating_sub(1))
    }
    /// [lo, hi]
    pub(crate) fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.below((hi - lo + 1) as usize) as i32
    }
    pub(crate) fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
    pub(crate) fn weighted<'a, T>(&mut self, xs: &'a [(T, f64)]) -> &'a T {
        let mut r = self.f() * xs.iter().map(|x| x.1).sum::<f64>();
        for x in xs {
            if r < x.1 {
                return &x.0;
            }
            r -= x.1;
        }
        &xs[xs.len() - 1].0
    }
}

// ---------------------------------------------------------------------------
// 計画: テンポ・構成・キー・コード
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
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
    /// チップチューンの主題 A / 副主題 B とブリッジ
    ThemeA,
    ThemeB,
    Bridge,
}
use Part::*;

#[derive(Clone, Debug)]
struct Sec {
    part: Part,
    /// 開始小節 (1 始まり)
    at: u32,
    bars: u32,
    /// 同じ part の何回目か (0 始まり)
    idx: usize,
}

impl Sec {
    fn end(&self) -> u32 {
        self.at + self.bars
    }
    fn kind(&self) -> SectionKind {
        match self.part {
            Intro => SectionKind::Intro,
            Verse | AMelo => SectionKind::Verse,
            Build | BMelo => SectionKind::Build,
            Drop | Riff => SectionKind::Drop,
            Break | Bridge => SectionKind::Break,
            Outro => SectionKind::Outro,
            ThemeA | ThemeB if self.idx == 0 => SectionKind::Verse,
            ThemeA | ThemeB => SectionKind::Drop,
        }
    }
    fn name(&self, g: Genre) -> String {
        let base = match (self.part, g) {
            (Drop, Genre::Eurobeat) => "sabi",
            (Riff, _) => "synth riff",
            (AMelo, _) => "A melo",
            (BMelo, _) => "B melo",
            (ThemeA, _) => "theme A",
            (ThemeB, _) => "theme B",
            (Bridge, _) => "bridge",
            (Intro, _) => "intro",
            (Verse, _) => "verse",
            (Build, _) => "build",
            (Drop, _) => "drop",
            (Break, _) => "break",
            (Outro, _) => "outro",
        };
        format!("{base} {}", self.idx + 1)
    }
    /// 16 分単位の開始位置
    fn t(&self) -> i32 {
        (self.at as i32 - 1) * BAR
    }
}

/// 曲構成の型 (part, 小節数)。2〜3 分に収まるものをテンポに応じて選ぶ (docs/genres.md 各章 x.2)
fn forms(g: Genre) -> &'static [&'static [(Part, u32)]] {
    match g {
        Genre::House => &[
            &[
                (Intro, 8),
                (Verse, 16),
                (Break, 8),
                (Build, 4),
                (Drop, 16),
                (Verse, 8),
                (Outro, 8),
            ],
            &[
                (Intro, 8),
                (Verse, 16),
                (Drop, 16),
                (Break, 8),
                (Build, 4),
                (Drop, 16),
                (Outro, 8),
            ],
            &[
                (Intro, 8),
                (Verse, 8),
                (Build, 4),
                (Drop, 16),
                (Break, 8),
                (Build, 4),
                (Drop, 16),
                (Verse, 8),
                (Outro, 8),
            ],
            // 140 BPM 台で 2:30 前後になる長めの型
            &[
                (Intro, 8),
                (Verse, 16),
                (Build, 4),
                (Drop, 16),
                (Break, 8),
                (Build, 4),
                (Drop, 16),
                (Verse, 8),
                (Outro, 8),
            ],
        ],
        Genre::Trance => &[
            &[
                (Intro, 8),
                (Verse, 16),
                (Build, 8),
                (Drop, 16),
                (Break, 16),
                (Build, 8),
                (Drop, 16),
                (Outro, 8),
            ],
            &[
                (Intro, 8),
                (Verse, 8),
                (Build, 8),
                (Drop, 16),
                (Break, 8),
                (Build, 8),
                (Drop, 16),
                (Outro, 8),
            ],
        ],
        Genre::Edm => &[
            &[
                (Intro, 8),
                (Verse, 16),
                (Build, 8),
                (Drop, 16),
                (Break, 8),
                (Build, 8),
                (Drop, 16),
                (Outro, 8),
            ],
            &[
                (Intro, 8),
                (Verse, 8),
                (Build, 8),
                (Drop, 16),
                (Break, 8),
                (Build, 4),
                (Drop, 16),
                (Outro, 8),
            ],
        ],
        Genre::Eurobeat => &[
            &[
                (Intro, 8),
                (Riff, 8),
                (AMelo, 8),
                (BMelo, 8),
                (Drop, 16),
                (Riff, 8),
                (BMelo, 8),
                (Drop, 16),
                (Outro, 8),
            ],
            &[
                (Intro, 8),
                (Riff, 8),
                (AMelo, 8),
                (BMelo, 8),
                (Drop, 16),
                (Riff, 8),
                (AMelo, 8),
                (BMelo, 8),
                (Drop, 16),
                (Drop, 16),
                (Outro, 8),
            ],
            // 2 番まであり、最後のサビを繰り返さない型 (146〜150 BPM で 2:34〜2:38)
            &[
                (Intro, 8),
                (Riff, 8),
                (AMelo, 8),
                (BMelo, 8),
                (Drop, 16),
                (Riff, 8),
                (AMelo, 8),
                (BMelo, 8),
                (Drop, 16),
                (Outro, 8),
            ],
        ],
        Genre::Chiptune => &[
            &[
                (Intro, 4),
                (ThemeA, 16),
                (ThemeB, 16),
                (Bridge, 8),
                (ThemeA, 16),
                (ThemeB, 16),
                (Outro, 8),
            ],
            &[
                (Intro, 8),
                (ThemeA, 16),
                (ThemeB, 16),
                (Bridge, 8),
                (ThemeA, 16),
                (ThemeB, 16),
                (Outro, 8),
            ],
        ],
    }
}

/// 生成テンポの範囲。DJ のロングミックスでビートを合わせやすいよう、全ジャンルを 140〜150 BPM に
/// 揃え、その中でジャンル本来のテンポの傾向 (house / EDM は遅め、euro-beat / chiptune は速め) を残す。
/// house (本来 120〜128) と EDM (本来 126〜130) は本来より速い
fn bpm_range(g: Genre) -> (f64, f64) {
    match g {
        Genre::House => (140.0, 143.0),
        Genre::Edm => (140.0, 145.0),
        Genre::Trance => (142.0, 148.0),
        Genre::Chiptune => (144.0, 150.0),
        Genre::Eurobeat => (146.0, 150.0),
    }
}

fn scales(g: Genre) -> &'static [(Scale, f64)] {
    match g {
        Genre::House => &[
            (Scale::Minor, 0.35),
            (Scale::Dorian, 0.25),
            (Scale::Major, 0.4),
        ],
        Genre::Trance => &[(Scale::Minor, 1.0)],
        Genre::Edm => &[(Scale::Minor, 0.6), (Scale::Major, 0.4)],
        Genre::Eurobeat => &[(Scale::Minor, 0.75), (Scale::Major, 0.25)],
        Genre::Chiptune => &[
            (Scale::Major, 0.55),
            (Scale::Minor, 0.25),
            (Scale::Mixolydian, 0.2),
        ],
    }
}

type Pair = (&'static str, &'static str);

/// コード進行の素材。(問い 4 小節, 答え 4 小節) の組は、答えの最後が主音を含むコードになるようにした
struct Progs {
    /// サビ / ドロップ / 主題 A (8 小節)
    hook: Vec<String>,
    /// 副主題 (ユーロビートの A メロ・B メロ、チップチューンの主題 B)
    a: Vec<String>,
    b: Vec<String>,
    /// ビルド・ブリッジ (4 小節、長さに合わせて引き伸ばす)
    build: Vec<String>,
}

fn bars_of(s: &str) -> Vec<String> {
    s.split('|').map(|x| x.trim().to_string()).collect()
}

fn pair(p: &Pair) -> Vec<String> {
    let mut v = bars_of(p.0);
    v.extend(bars_of(p.1));
    v
}

fn progs(rng: &mut Rng, g: Genre, scale: Scale) -> Progs {
    let minor = matches!(scale, Scale::Minor | Scale::Dorian);
    let hooks: &[Pair] = match (g, minor) {
        (Genre::House, true) => &[
            ("1(7) | 4(7) | 1(7) | 4(7)", "1(7) | 4(7) | 6(7) | 7"),
            ("1(7) | 7 | 6(7) | 7", "1(7) | 7 | 6(7) | 1(7)"),
            ("1(7) | 1(7) | 4(7) | 4(7)", "1(7) | 1(7) | 4(7) | 5(7)"),
        ],
        (Genre::House, false) => &[
            ("6 | 4 | 1 | 5", "6 | 4 | 5 | 1"),
            ("2(7) | 5(7) | 1(7) | 6(7)", "2(7) | 5(7) | 1(7) | 1(7)"),
            ("1(7) | 6(7) | 4(7) | 5", "1(7) | 6(7) | 4(7) 5 | 1(7)"),
        ],
        (Genre::Trance, _) => &[
            ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
            ("1 | 6 | 7 | 1", "1 | 6 | 7 5(maj) | 1"),
            ("6 | 7 | 1 | 1", "6 | 7 | 5(maj) | 1"),
            ("1 | 4 | 7 | 3", "6 | 4 | 5(maj) | 1"),
            ("6 | 3 | 7 | 1", "6 | 3 | 7 | 1"),
        ],
        (Genre::Edm, true) => &[
            ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
            ("1 | 6 | 7 | 1", "1 | 6 | 7 | 1"),
            ("1 | 4 | 6 | 5(maj)", "1 | 4 | 6 5(maj) | 1"),
            ("6 | 7 | 1 | 1", "6 | 7 | 1 | 1"),
        ],
        (Genre::Edm, false) => &[
            ("6 | 4 | 1 | 5", "6 | 4 | 5 | 1"),
            ("1 | 5 | 6 | 4", "1 | 5 | 4 | 1"),
            ("4 | 5 | 3 | 6", "4 | 5 | 1 | 1"),
        ],
        (Genre::Eurobeat, true) => &[
            ("6 | 7 | 5 | 1", "6 | 7 | 5(maj) | 1"),
            ("1 | 6 | 7 | 1", "1 | 6 | 7 | 1"),
            ("1 | 6 | 3 | 7", "1 | 6 | 7 | 1"),
        ],
        (Genre::Eurobeat, false) => &[
            ("4 | 5 | 3 | 6", "4 | 5 | 1 | 1"),
            ("1 | 5 | 6 | 4", "1 | 5 | 4 5 | 1"),
        ],
        (Genre::Chiptune, _) => match scale {
            Scale::Mixolydian => &[("1 | 7 | 4 | 1", "1 | 7 | 4 5 | 1")],
            Scale::Minor => &[
                ("1 | 7 | 6 | 7", "1 | 4 | 5(maj) | 1"),
                ("1 | 6 | 7 | 1", "4 | 5 | 6 7 | 1"),
            ],
            _ => &[
                ("1 | 5 | 6 | 4", "1 | 5 | 4 5 | 1"),
                ("1 | 4 | 5 | 1", "6 | 4 | 5 | 1"),
                ("1 | 6 | 2 | 5", "1 | 6 | 2 5 | 1"),
            ],
        },
    };
    let (a, b): (&[Pair], &[Pair]) = match (g, minor) {
        (Genre::Eurobeat, true) => (
            &[
                ("1 | 1 | 6 | 7", "1 | 1 | 6 | 7"),
                ("1 | 5 | 6 | 7", "1 | 5 | 6 | 7"),
            ],
            &[
                ("4 | 5 | 6 | 7", "4 | 5 | 6 | 5(maj)"),
                ("6 | 7 | 1 | 1", "4 | 5 | 6 | 5(maj)"),
            ],
        ),
        (Genre::Eurobeat, false) => (
            &[
                ("1 | 1 | 4 | 5", "1 | 1 | 4 | 5"),
                ("1 | 3 | 4 | 5", "1 | 3 | 4 | 5"),
            ],
            &[
                ("2 | 3 | 4 | 5", "2 | 3 | 4 | 5"),
                ("4 | 5 | 6 | 5", "4 | 5 | 4 | 5"),
            ],
        ),
        (Genre::Chiptune, true) => (
            &[("6 | 7 | 1 | 1", "4 | 5 | 6 | 5(maj)")],
            &[("6 | 6 | 7 | 7", "6 | 6 | 7 | 7")],
        ),
        (Genre::Chiptune, false) => (
            &[
                ("4 | 5 | 3 | 6", "4 | 5 | 6 | 5"),
                ("6 | 4 | 1 | 5", "2 | 4 | 5 | 5"),
            ],
            &[("4 | 4 | 5 | 5", "4 | 4 | 5 | 5")],
        ),
        _ => (&[], &[]),
    };
    let build: &[&str] = if minor {
        &["4 | 5 | 6 | 7", "6 | 7 | 6 | 7", "4 | 4 | 5 | 5(maj)"]
    } else {
        &["4 | 5 | 4 | 5", "4 | 5 | 6 | 5", "2 | 4 | 5 | 5"]
    };
    Progs {
        hook: pair(rng.pick(hooks)),
        a: if a.is_empty() {
            vec![]
        } else {
            pair(rng.pick(a))
        },
        b: if b.is_empty() {
            vec![]
        } else {
            pair(rng.pick(b))
        },
        build: bars_of(rng.pick(build)),
    }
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

struct Plan {
    genre: Genre,
    seed: u64,
    title: String,
    bpm: f64,
    scale: Scale,
    /// 主音 (MIDI)。度数 1 の高さ
    root: i32,
    secs: Vec<Sec>,
    bars: u32,
    /// 小節ごとのコード (度数表記、1 小節に複数なら空白区切り)
    chords: Vec<String>,
    /// 転調 (開始小節, 半音)
    modulation: Option<(u32, i32)>,
    /// 全パートを止める「キメ」の小節 (ユーロビートの転調前)
    kime: Option<u32>,
    /// メロディ用トラックのオクターブ
    lead_oct: i32,
    kit: Kit,
}

/// 伴奏パターンの選択 (clip 名)
struct Kit {
    bass: &'static str,
    chords: &'static str,
    arp: &'static str,
    perc: &'static str,
}

fn plan(genre: Genre, seed: u64, opts: &Options) -> Plan {
    let mut rng = Rng::new(seed, "plan");
    let (lo, hi) = bpm_range(genre);
    let bpm = opts
        .bpm
        .unwrap_or_else(|| (lo + rng.f() * (hi - lo)).round())
        .clamp(20.0, 400.0);
    // 構成: 2:05〜2:58 に収まる型から選ぶ (無ければ 2:30 に最も近い型)
    let all = forms(genre);
    let dur = |f: &[(Part, u32)]| f.iter().map(|x| x.1).sum::<u32>() as f64 * 240.0 / bpm;
    let ok: Vec<&[(Part, u32)]> = all
        .iter()
        .copied()
        .filter(|f| (125.0..=178.0).contains(&dur(f)))
        .collect();
    let form = if ok.is_empty() {
        all.iter()
            .copied()
            .min_by(|a, b| (dur(a) - 150.0).abs().total_cmp(&(dur(b) - 150.0).abs()))
            .unwrap()
    } else {
        *rng.pick(&ok)
    };
    let mut secs = vec![];
    let mut at = 1;
    for &(part, bars) in form {
        let idx = secs.iter().filter(|s: &&Sec| s.part == part).count();
        secs.push(Sec {
            part,
            at,
            bars,
            idx,
        });
        at += bars;
    }
    let bars = at - 1;

    let scale = *rng.weighted(scales(genre));
    let root = 57 + rng.range(0, 11); // A3〜G#4
    let progs = progs(&mut rng, genre, scale);
    let minor = matches!(scale, Scale::Minor | Scale::Dorian);

    // 転調: ユーロビートは最後のサビ、チップチューンは主題 A の 2 回目で必ず上げる。他は時々 (docs 1.3 / 2.3 / 3.3)
    let drops = secs.iter().filter(|s| s.part == Drop).count();
    let target = match genre {
        Genre::Eurobeat => secs.iter().rposition(|s| s.part == Drop),
        Genre::Chiptune => secs.iter().position(|s| s.part == ThemeA && s.idx == 1),
        Genre::House if drops > 1 && rng.chance(0.15) => secs.iter().rposition(|s| s.part == Drop),
        Genre::Trance | Genre::Edm if drops > 1 && rng.chance(0.25) => {
            secs.iter().rposition(|s| s.part == Drop)
        }
        _ => None,
    };
    let semis = match genre {
        Genre::Chiptune => *rng.pick(&[2, 2, 1]),
        Genre::House => 2,
        _ => *rng.pick(&[1, 2]),
    };
    let kime = match (genre, target) {
        (Genre::Eurobeat, Some(i)) => Some(secs[i].at - 1),
        _ => None,
    };
    let modulation = target.map(|i| (kime.unwrap_or(secs[i].at), semis));

    // セクションごとのコード
    let mut chords = vec![];
    for s in &secs {
        let n = s.bars;
        let mut v = match s.part {
            Build => stretch(&progs.build, (n / 4).max(1), n),
            Break => stretch(&progs.hook, 2, n),
            Verse if genre == Genre::Edm => stretch(&progs.hook, 2, n),
            AMelo => cycle(&progs.a, n),
            BMelo => cycle(&progs.b, n),
            ThemeB => cycle(&progs.a, n),
            Bridge => stretch(&progs.b, 1, n),
            _ => cycle(&progs.hook, n),
        };
        if s.part == BMelo {
            *v.last_mut().unwrap() = if minor { "5(maj)" } else { "5" }.into();
        }
        if s.part == Outro {
            let k = v.len();
            if genre == Genre::Chiptune && !minor && k >= 3 {
                // マリオ終止 (bVI - bVII - I)
                v[k - 3] = "-6(maj)".into();
                v[k - 2] = "-7(maj)".into();
            }
            v[k - 1] = "1".into();
        }
        chords.extend(v);
    }
    if let Some(k) = kime {
        // キメの小節は新しいキーのドミナント
        chords[k as usize - 1] = "5(maj)".into();
    }

    let kit = match genre {
        Genre::House => Kit {
            bass: rng.pick(&["bass_house", "bass_off", "bass_gallop"]),
            chords: rng.pick(&["stab", "stab_off"]),
            arp: "",
            perc: "perc_house",
        },
        Genre::Trance => Kit {
            bass: rng.pick(&["bass_roll", "bass_roll", "bass_off"]),
            chords: "gate",
            arp: rng.pick(&["arp_updown", "arp_up", "arp_pedal", "arp_oct"]),
            perc: "perc_trance",
        },
        Genre::Edm => Kit {
            bass: rng.pick(&["bass_off", "bass_electro"]),
            chords: "pluck",
            arp: "arp_up",
            perc: "perc_tribal",
        },
        Genre::Eurobeat => Kit {
            bass: rng.pick(&["bass_oct", "bass_oct", "bass_gallop"]),
            chords: "brass",
            arp: "harp",
            perc: "backbeat",
        },
        Genre::Chiptune => Kit {
            bass: rng.pick(&["bass_oct", "tri_arp"]),
            chords: "",
            arp: rng.pick(&["arp_up", "arp_updown"]),
            perc: "",
        },
    };

    Plan {
        genre,
        seed,
        title: opts.title.clone().unwrap_or_else(|| title(&mut rng)),
        bpm,
        scale,
        root,
        secs,
        bars,
        chords,
        modulation,
        kime,
        lead_oct: if root < 64 { 1 } else { 0 },
        kit,
    }
}

fn title(rng: &mut Rng) -> String {
    const A: &[&str] = &[
        "Neon", "Turbo", "Midnight", "Crimson", "Hyper", "Electric", "Solar", "Phantom", "Chrome",
        "Nitro", "Silver", "Cyber", "Rapid", "Lunar", "Final", "Burning",
    ];
    const B: &[&str] = &[
        "Highway",
        "Circuit",
        "Drift",
        "Overdrive",
        "Horizon",
        "Lap",
        "Boost",
        "Apex",
        "Slipstream",
        "Grid",
        "Rush",
        "Corner",
        "Skyline",
        "Thunder",
        "Velocity",
        "Mirage",
    ];
    format!("{} {}", rng.pick(A), rng.pick(B))
}

/// 主音の表記 (オクターブ 4 以外は数字を付ける)
fn root_name(midi: i32) -> Root {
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

// ---------------------------------------------------------------------------
// 和声 (メロディ生成用に 16 分ごとのコードを引けるようにしたもの)
// ---------------------------------------------------------------------------

struct ChordInfo {
    /// 構成音のピッチクラス (主音 = 0) のビット集合
    mask: u16,
    /// スケール段ごとの臨時記号 (和声的短音階の導音など、コードがスケール外の音を含むとき)
    alt: [i32; 7],
    /// ルートの半音 (主音基準) と構成音 (ルートからの半音)
    root: i32,
    tones: Vec<i32>,
}

pub(crate) struct Harm {
    pub(crate) scale: Scale,
    chords: Vec<ChordInfo>,
    /// 16 分ごとのコード番号
    at: Vec<usize>,
}

impl Harm {
    fn new(scale: Scale, bars: &[String]) -> Harm {
        let mut chords = vec![];
        let mut at = vec![];
        for bar in bars {
            let cs: Vec<Chord> = bar
                .split_whitespace()
                .map(|c| Chord::parse(c).unwrap())
                .collect();
            let base = chords.len();
            for c in &cs {
                chords.push(chord_info(c, scale));
            }
            for s in 0..BAR as usize {
                at.push(base + s * cs.len() / BAR as usize);
            }
        }
        Harm { scale, chords, at }
    }

    fn chord(&self, t: i32) -> &ChordInfo {
        let i = (t.max(0) as usize).min(self.at.len() - 1);
        &self.chords[self.at[i]]
    }

    fn pc(&self, t: i32, step: i32) -> i32 {
        (self.scale.semis(step) + self.alt(t, step)).rem_euclid(12)
    }

    /// その時点のコードに合わせたスケール段の臨時記号
    pub(crate) fn alt(&self, t: i32, step: i32) -> i32 {
        self.chord(t).alt[step.rem_euclid(7) as usize]
    }

    pub(crate) fn is_ct(&self, t: i32, step: i32) -> bool {
        self.chord(t).mask >> self.pc(t, step) & 1 == 1
    }

    /// コードトーンなら何番目の構成音か (0 = 根音, 1 = 3 度, 2 = 5 度, 3 = 7 度 ...)
    pub(crate) fn tone_index(&self, t: i32, step: i32) -> Option<usize> {
        let c = self.chord(t);
        let rel = (self.pc(t, step) - c.root).rem_euclid(12);
        c.tones.iter().position(|&x| x.rem_euclid(12) == rel)
    }
}

fn chord_info(c: &Chord, scale: Scale) -> ChordInfo {
    let rc = c.resolve(scale);
    let root = scale.semis(rc.root_step) + rc.acc;
    let in_scale = |pc: i32| (0..7).any(|k| scale.semis(k).rem_euclid(12) == pc);
    let mut mask = 0u16;
    let mut alt = [0; 7];
    for (i, &t) in rc.tones[..rc.len].iter().enumerate() {
        let pc = (root + t).rem_euclid(12);
        mask |= 1 << pc;
        if !in_scale(pc) {
            // 3 度堆積の位置 (根音から 2i 段) を優先して、半音ずれたスケール段に臨時記号を付ける
            let pref = (rc.root_step + 2 * i as i32).rem_euclid(7);
            let ks = std::iter::once(pref).chain(0..7);
            for k in ks {
                let d = (pc - scale.semis(k)).rem_euclid(12);
                if d == 1 || d == 11 {
                    alt[k as usize] = if d == 1 { 1 } else { -1 };
                    break;
                }
            }
        }
    }
    ChordInfo {
        mask,
        alt,
        root: root.rem_euclid(12),
        tones: rc.tones[..rc.len].to_vec(),
    }
}

// ---------------------------------------------------------------------------
// メロディの割り当て
// ---------------------------------------------------------------------------

/// トラック 1 本分のメロディ: 音 (絶対位置) と clip に切り出す区間 (開始, 長さ, 素材名, オクターブ)
#[derive(Default)]
struct MelTrack {
    notes: Vec<Note>,
    units: Vec<(i32, i32, &'static str, i32)>,
}

struct Mel {
    tracks: BTreeMap<&'static str, MelTrack>,
    kime: Option<u32>,
}

impl Mel {
    /// 相対位置の line を `at` に置く。`bars` 小節を `unit` ごとの clip に切る
    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self,
        track: &'static str,
        material: &'static str,
        line: &[Note],
        at: i32,
        bars: u32,
        unit: i32,
        oct: i32,
    ) {
        let len = bars as i32 * BAR;
        let kime = self.kime.map(|k| (k as i32 - 1) * BAR);
        let mt = self.tracks.entry(track).or_default();
        for n in line {
            let s = n.start + at;
            let in_kime =
                kime.is_some_and(|k| s >= k && s < k + BAR && n.role != melody::Role::Pickup);
            if n.start < len && !in_kime {
                mt.notes.push(Note { start: s, ..*n });
            }
        }
        for k in 0..len / unit {
            mt.units.push((at + k * unit, unit, material, oct));
        }
    }
}

fn compose_melody(p: &Plan, h: &Harm, rng: &mut Rng) -> Mel {
    use melody::*;
    let mut mel = Mel {
        tracks: BTreeMap::new(),
        kime: p.kime,
    };
    let first = |part: Part| p.secs.iter().find(|s| s.part == part);
    let oct = p.lead_oct;
    // 2 フレーズ (8 + 8 小節) の主題: 2 周目は最後の単位だけ末尾変化 (docs 2.6 / 4.6)
    let theme16 = |rng: &mut Rng, st: &Style, at: i32, cad1: &[i32], cad2: &[i32]| {
        let form = pick_form(rng, st);
        let (mut line, base) = phrase(rng, st, h, at, 8, form, None, cad1, None);
        let second = vary_tail(rng, st, h, &line, at, at + 8 * BAR, 8 * BAR, cad2);
        line.extend(second);
        if rng.chance(st.pickup) {
            add_pickup(rng, st, h, &mut line, at);
        }
        if rng.chance(st.pickup * 0.5) {
            add_pickup(rng, st, h, &mut line, at + 8 * BAR);
        }
        (shift(&line, -at, 0), base)
    };
    match p.genre {
        Genre::Trance | Genre::Edm | Genre::House => {
            let st: &Style = match p.genre {
                Genre::Trance => &TRANCE,
                Genre::Edm => &EDM,
                _ => &HOUSE,
            };
            let cad = if p.genre == Genre::House {
                CAD_OPEN
            } else {
                CAD_TONIC
            };
            let drop = first(Drop).unwrap();
            let (hook, base) = theme16(rng, st, drop.t(), CAD_HALF, cad);
            let unit = st.bars * BAR;
            // 鍵盤 (ピアノ / pluck) の音: ハウスはリードがピアノなので lead に入れる
            let keys = if p.genre == Genre::House {
                "lead"
            } else {
                "keys"
            };
            for s in &p.secs {
                match s.part {
                    Drop => mel.add("lead", "hook", &hook, s.t(), s.bars, unit, oct),
                    // ブレイク: 主題を倍の音価で (リズム拡大, docs 2.6-8)
                    Break => {
                        let mut v = augment(&hook, 2, 0, s.t(), s.bars as i32 * BAR);
                        refit_line(rng, st, h, &mut v);
                        mel.add(
                            keys,
                            "theme",
                            &shift(&v, -s.t(), 0),
                            s.t(),
                            s.bars,
                            2 * unit,
                            oct,
                        );
                    }
                    // EDM のヴァースはハーフタイムで主題を予告 (docs 3.6)
                    Verse if p.genre == Genre::Edm => {
                        let mut v = augment(&hook, 2, 0, s.t(), s.bars as i32 * BAR);
                        refit_line(rng, st, h, &mut v);
                        mel.add(
                            "keys",
                            "theme",
                            &shift(&v, -s.t(), 0),
                            s.t(),
                            s.bars,
                            2 * BAR,
                            oct,
                        );
                    }
                    // トランスのヴァース後半: 主題の断片で予告 (docs 2.2)
                    Verse if p.genre == Genre::Trance => {
                        let half = s.bars / 2;
                        let at = s.t() + half as i32 * BAR;
                        let v = tease(rng, st, h, &base, BAR, at, half as i32);
                        mel.add("keys", "tease", &shift(&v, -at, 0), at, half, 2 * BAR, oct);
                    }
                    _ => {}
                }
            }
        }
        Genre::Eurobeat => {
            let riff_sec = first(Riff).unwrap();
            let form = pick_form(rng, &EURO_RIFF);
            let (riff, _) = phrase(
                rng,
                &EURO_RIFF,
                h,
                riff_sec.t(),
                8,
                form,
                None,
                CAD_TONIC,
                None,
            );
            let riff = shift(&riff, -riff_sec.t(), 0);
            let a_sec = first(AMelo).unwrap();
            let form = pick_form(rng, &EURO_A);
            let (mut amelo, _) = phrase(rng, &EURO_A, h, a_sec.t(), 8, form, None, CAD_HALF, None);
            if rng.chance(EURO_A.pickup) {
                add_pickup(rng, &EURO_A, h, &mut amelo, a_sec.t());
            }
            let amelo = shift(&amelo, -a_sec.t(), 0);
            let b_sec = first(BMelo).unwrap();
            let form = pick_form(rng, &EURO_B);
            let (bmelo, _) = phrase(rng, &EURO_B, h, b_sec.t(), 8, form, None, CAD_HALF, None);
            let bmelo = shift(&bmelo, -b_sec.t(), 0);
            let sabi_sec = first(Drop).unwrap();
            let (sabi, _) = theme16(rng, &EURO_SABI, sabi_sec.t(), CAD_TONIC, CAD_TONIC);
            for s in &p.secs {
                match s.part {
                    Riff => mel.add("lead", "riff", &riff, s.t(), s.bars, BAR, oct),
                    AMelo => mel.add("vox", "amelo", &amelo, s.t(), s.bars, 2 * BAR, oct),
                    BMelo => mel.add("vox", "bmelo", &bmelo, s.t(), s.bars, 2 * BAR, oct),
                    Drop => mel.add("lead", "sabi", &sabi, s.t(), s.bars, 2 * BAR, oct),
                    Outro => mel.add("lead", "riff", &riff, s.t(), 4, BAR, oct),
                    _ => {}
                }
            }
        }
        Genre::Chiptune => {
            let a_sec = first(ThemeA).unwrap();
            let (a, _) = theme16(rng, &CHIP, a_sec.t(), CAD_HALF, CAD_TONIC);
            let b_sec = first(ThemeB).unwrap();
            let (b, _) = theme16(rng, &CHIP, b_sec.t(), CAD_HALF, CAD_HALF);
            for s in &p.secs {
                // 2 周目は 1 オクターブ上 (docs 5.2 A')。B' も上げて、A' から B' のアウフタクトで
                // 2 オクターブ近く落ちないようにする。高くなりすぎるキーでは上げない
                let up = s.idx > 0 && p.root + 12 * oct <= 66;
                let o = oct + up as i32;
                match s.part {
                    ThemeA => mel.add("lead", "a", &a, s.t(), s.bars, 2 * BAR, o),
                    ThemeB => mel.add("lead", "b", &b, s.t(), s.bars, 2 * BAR, o),
                    _ => {}
                }
            }
        }
    }
    mel
}

/// メロディを clip に切り出して配置する。同じ形 (移調で一致するものを含む) の clip は使い回す
fn emit_melody(b: &mut Builder, p: &Plan, mel: Mel) {
    for (track, mut mt) in mel.tracks {
        mt.notes.sort_by_key(|n| n.start);
        // 重なり (アウフタクトが前のフレーズの末尾に食い込む等) は前の音を切り詰める
        for i in 1..mt.notes.len() {
            let s = mt.notes[i].start;
            let prev = &mut mt.notes[i - 1];
            if prev.start + prev.len > s {
                prev.len = s - prev.start;
            }
        }
        mt.notes.retain(|n| n.len > 0);
        let mut seen: Vec<(&str, melody::Shape, String, i32)> = vec![];
        let mut count: BTreeMap<&str, usize> = BTreeMap::new();
        for &(start, len, material, oct) in &mt.units {
            let (pickup, notes) = melody::cut(&mt.notes, start, len);
            if notes.is_empty() {
                continue;
            }
            let (key, s0) = melody::shape(pickup, &notes);
            let (name, transpose) = match seen.iter().find(|x| x.0 == material && x.1 == key) {
                Some(x) => (x.2.clone(), s0 - x.3),
                None => {
                    let c = count.entry(material).or_insert(0);
                    *c += 1;
                    let name = format!("{material}{c}");
                    b.clips.insert(
                        name.clone(),
                        Clip {
                            pickup: pickup as f64 / 4.0,
                            notes: Some(melody::to_seq(pickup, &notes, len)),
                            env: None,
                            curve: Curve::Lin,
                        },
                    );
                    seen.push((material, key, name.clone(), s0));
                    (name, 0)
                }
            };
            b.place(
                track,
                Placement {
                    clip: name,
                    at: pos(start as f64 / 4.0),
                    loops: 1,
                    transpose,
                    octave: oct,
                    follow: Follow::None,
                    param: None,
                },
            );
        }
    }
    let _ = p;
}

/// メロディのレイヤー: オクターブ上の重ね (ドロップ後半)、チップチューンのエコーと 3 度下のハーモニー
fn layer_copies(b: &mut Builder, p: &Plan) {
    let lead: Vec<Placement> = b
        .tracks
        .iter()
        .find(|t| t.name == "lead")
        .map(|t| {
            t.clips
                .iter()
                .filter(|c| c.param.is_none())
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let in_range = |pl: &Placement, from: u32, to: u32| pl.at.bar >= from && pl.at.bar < to;
    for s in &p.secs {
        match (p.genre, s.part) {
            (Genre::Chiptune, ThemeA | ThemeB) => {
                // 2A03 の Pulse2: 前半はハーモニー (3 度下) / エコー (3 ステップ遅れ) を区間ごとに切り替える (docs 5.6)
                let (from, to) = if s.idx == 0 {
                    (s.at + s.bars / 2, s.end())
                } else {
                    (s.at, s.end())
                };
                let echo = (s.part == ThemeA) == (s.idx > 0);
                for pl in lead.iter().filter(|pl| in_range(pl, from, to)) {
                    let mut c = pl.clone();
                    if echo {
                        c.at = pos(beat_of(c.at) + 0.75);
                    } else {
                        c.transpose -= 2;
                    }
                    b.place("pulse2", c);
                }
            }
            (Genre::Chiptune, _) => {}
            (_, Drop) => {
                // ドロップ後半 8 小節 (最後のドロップは全体) で 1 オクターブ上を重ねる (docs 2.8 / 3.8)
                let last = p.secs.iter().rposition(|x| x.part == Drop)
                    == p.secs.iter().position(|x| std::ptr::eq(x, s));
                let from = if last { s.at } else { s.at + s.bars / 2 };
                for pl in lead.iter().filter(|pl| in_range(pl, from, s.end())) {
                    let mut c = pl.clone();
                    c.octave += 1;
                    b.place("lead2", c);
                }
            }
            (Genre::Eurobeat, Riff) if s.idx > 0 => {
                for pl in lead.iter().filter(|pl| in_range(pl, s.at, s.end())) {
                    let mut c = pl.clone();
                    c.octave += 1;
                    b.place("lead2", c);
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// 編曲
// ---------------------------------------------------------------------------

/// 伴奏・ドラムのパターン clip。度数は follow: root / chord で読む
const PATTERNS: &[(&str, &str)] = &[
    ("four", "x x x x"),
    ("four_stop", "x x x ."),
    ("downbeat", "x . . ."),
    ("hit", "x:1"),
    ("backbeat", ". x . x"),
    ("on3", ". . x ."),
    ("offbeat", ".:8 x . x . x . x"),
    ("eighths", "x:8 x@70 x x@70 x x@70 x x@70"),
    (
        "sixteenths",
        "x:16 x@55 x@80 x@55 x x@55 x@80 x@55 x x@55 x@80 x@55 x x@55 x@90 x@60",
    ),
    (
        "shaker",
        ".:16 x@70 x@95 x@80 . x@70 x@95 x@80 . x@70 x@95 x@80 . x@70 x@95 x@80",
    ),
    ("fill", ".:2 x:16 x@80 x@90 x@100 x@90 x@105 x@115 x@127"),
    (
        "fill_bar",
        "x:16 x@60 x@70 x@60 x@75 x@70 x@80 x@75 x@90 x@85 x@95 x@90 x@105 x@100 x@115 x@127",
    ),
    ("perc_house", ".:8 . . x . . x . | .:8 . . . . x . x"),
    ("perc_trance", ".:16 . . x . . . . . . x . . . x ."),
    ("perc_tribal", "x:16 . . x . . x . . . x . . x . ."),
    // ベース (follow: root)
    ("bass_off", ".:8 1 . 1 . 1 . 1"),
    (
        "bass_roll",
        ".:16 1 1@75 1@85 . 1 1@75 1@85 . 1 1@75 1@85 . 1 1@75 1@85",
    ),
    ("bass_house", "1:8 .:16 1:8 .:16 7,:8 1:8 . 5,:8 ."),
    ("bass_gallop", "1:8 8:16 8 1:8 8:16 8 1:8 8:16 8 1:8 8:16 8"),
    ("bass_oct", "1:8 8 1 8 1 8 1 8"),
    ("bass_electro", "1:16 . 8 1 . 8 . . 1 . . 8 . 1 . ."),
    ("tri_arp", "1:8 5 8 5 1 5 8 5"),
    ("tri_half", "1:2 5,"),
    ("bass_hit", "1:2 .:2"),
    // コード (follow: chord)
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
    // アルペジオ (follow: chord, docs 2.6)
    ("arp_up", "1:16 3 5 8 1 3 5 8 1 3 5 8 1 3 5 8"),
    ("arp_updown", "1:16 3 5 8 5 3 1 3 5 8 5 3 1 3 5 8"),
    ("arp_pedal", "1:16 5 1 8 1 5 1 3 1 5 1 8 1 5 1 3"),
    ("arp_oct", "1:16 8 5 8 1 8 5 8 1 8 5 8 1 8 5 8"),
    ("harp", "1:16 5 8 10 8 5 1 5 8 10 8 5 1 5 8 10"),
];

fn synth(osc: Wave, f: impl FnOnce(&mut SynthParams)) -> Instrument {
    let mut p = SynthParams {
        osc,
        ..Default::default()
    };
    f(&mut p);
    Instrument::Synth(p)
}

fn drum(kind: DrumKind, f: impl FnOnce(&mut DrumParams)) -> Instrument {
    let mut p = DrumParams {
        kind,
        ..Default::default()
    };
    f(&mut p);
    Instrument::Drum(p)
}

fn reverb(size: f32, mix: f32) -> FxSpec {
    FxSpec::Reverb(Reverb {
        size,
        mix,
        ..Default::default()
    })
}
fn delay(time: f32, feedback: f32, mix: f32) -> FxSpec {
    FxSpec::Delay(Delay {
        time,
        feedback,
        mix,
        ..Default::default()
    })
}
fn duck(depth: f32, release: f32) -> FxSpec {
    FxSpec::Duck(Duck {
        depth,
        release,
        ..Default::default()
    })
}
fn filter(mode: FilterMode, cutoff: f32) -> FxSpec {
    FxSpec::Filter(FilterFx {
        mode,
        cutoff,
        ..Default::default()
    })
}
fn chorus(mix: f32) -> FxSpec {
    FxSpec::Chorus(Chorus {
        mix,
        ..Default::default()
    })
}
fn width(amount: f32) -> FxSpec {
    FxSpec::Width(Width { amount })
}
fn eq(low: f32, high: f32) -> FxSpec {
    FxSpec::Eq(crate::fx::Eq {
        low,
        high,
        ..Default::default()
    })
}

/// トラックの定義 (名前, 音源, 音量, パン, エフェクト, follow, オクターブ)。
/// 音量は全ジャンルで RMS が -18〜-12 dBFS に収まるよう検証しながら決めた
fn define_tracks(b: &mut Builder, p: &Plan) {
    let g = p.genre;
    let lo = p.lead_oct;
    let chip = g == Genre::Chiptune;
    let noise = if chip {
        NoiseKind::Lfsr
    } else {
        NoiseKind::White
    };
    // --- ドラム ---
    b.track(
        "kick",
        drum(DrumKind::Kick, |d| {
            d.tone = if chip { 0.15 } else { 0.5 };
            d.decay = if chip { 0.6 } else { 1.0 };
            d.tune = if g == Genre::House { -1.0 } else { 0.0 };
        }),
        if chip { 0.45 } else { 0.55 },
        0.0,
        vec![],
        (Follow::None, 0),
    );
    b.track(
        "clap",
        drum(DrumKind::Clap, |_| {}),
        0.32,
        0.0,
        vec![reverb(0.45, 0.18)],
        (Follow::None, 0),
    );
    b.track(
        "snare",
        drum(DrumKind::Snare, |d| {
            d.tone = 0.6;
            d.noise = noise;
        }),
        if chip { 0.3 } else { 0.26 },
        0.0,
        if chip {
            vec![filter(FilterMode::Hp, 150.0)]
        } else {
            vec![filter(FilterMode::Hp, 200.0), reverb(0.55, 0.2)]
        },
        (Follow::None, 0),
    );
    b.track(
        "hat",
        drum(DrumKind::Hat, |d| {
            d.noise = noise;
            d.tone = 0.7;
        }),
        0.16,
        0.25,
        vec![],
        (Follow::None, 0),
    );
    b.track(
        "ohat",
        drum(DrumKind::OpenHat, |d| {
            d.decay = 0.5;
            d.noise = noise;
        }),
        0.18,
        -0.15,
        vec![],
        (Follow::None, 0),
    );
    b.track(
        "perc",
        if g == Genre::Eurobeat {
            drum(DrumKind::Hat, |d| {
                d.tone = 0.95;
                d.decay = 0.7;
            })
        } else {
            drum(DrumKind::Tom, |d| {
                d.tune = if g == Genre::Edm { -3.0 } else { 7.0 };
                d.decay = 0.5;
            })
        },
        0.16,
        0.35,
        vec![FxSpec::Autopan(Autopan {
            period: 4.0,
            depth: 0.4,
        })],
        (Follow::None, 0),
    );
    b.track(
        "shaker",
        drum(DrumKind::Hat, |d| {
            d.tone = 0.9;
            d.decay = 0.4;
        }),
        0.12,
        -0.3,
        vec![duck(0.3, 0.3)],
        (Follow::None, 0),
    );
    b.track(
        "crash",
        drum(DrumKind::Crash, |d| d.noise = noise),
        0.2,
        -0.2,
        vec![],
        (Follow::None, 0),
    );
    b.track(
        "riser",
        drum(DrumKind::Riser, |_| {}),
        0.16,
        0.0,
        vec![delay(0.5, 0.3, 0.2), reverb(0.8, 0.3)],
        (Follow::None, 0),
    );
    b.track(
        "fall",
        drum(DrumKind::Fall, |_| {}),
        0.14,
        0.0,
        vec![reverb(0.8, 0.35)],
        (Follow::None, 0),
    );

    if chip {
        // 2A03 風: パルス 2 本 + 三角波 + ノイズ。リバーブは使わない (docs 5.7)
        b.track(
            "tri",
            synth(Wave::Triangle, |s| {
                s.voices = 1;
                s.attack = 0.002;
                s.decay = 0.1;
                s.sustain = 0.9;
                s.release = 0.02;
            }),
            0.42,
            0.0,
            vec![duck(0.25, 0.3)],
            (Follow::Root, -1),
        );
        b.track(
            "lead",
            synth(Wave::Pulse, |s| {
                s.duty = 0.25;
                s.voices = 2;
                s.attack = 0.001;
                s.decay = 0.12;
                s.sustain = 0.75;
                s.release = 0.04;
            }),
            0.16,
            -0.2,
            vec![],
            (Follow::None, lo),
        );
        b.track(
            "pulse2",
            synth(Wave::Pulse, |s| {
                s.duty = 0.5;
                s.voices = 2;
                s.attack = 0.001;
                s.decay = 0.12;
                s.sustain = 0.6;
                s.release = 0.04;
            }),
            0.08,
            0.3,
            vec![],
            (Follow::None, lo),
        );
        b.track(
            "arp",
            synth(Wave::Pulse, |s| {
                s.duty = 0.125;
                s.voices = 4;
                s.attack = 0.001;
                s.decay = 0.08;
                s.sustain = 0.5;
                s.release = 0.03;
            }),
            0.07,
            0.1,
            vec![FxSpec::Crush(Crush {
                bits: 6.0,
                downsample: 2.0,
                mix: 0.5,
            })],
            (Follow::Chord, 0),
        );
        return;
    }

    // --- ベース ---
    let bass = match g {
        Genre::Eurobeat => synth(Wave::Saw, |s| {
            s.voices = 1;
            s.sub = 0.3;
            s.attack = 0.002;
            s.decay = 0.12;
            s.sustain = 0.4;
            s.release = 0.04;
            s.filter.mode = FilterMode::Lp;
            s.filter.cutoff = 900.0;
            s.filter.env = 2.0;
            s.filter.decay = 0.1;
        }),
        _ => synth(Wave::Saw, |s| {
            s.voices = 1;
            s.sub = 0.5;
            s.attack = 0.003;
            s.decay = 0.15;
            s.sustain = 0.5;
            s.release = 0.05;
            s.filter.mode = FilterMode::Lp;
            s.filter.cutoff = if g == Genre::Edm { 600.0 } else { 420.0 };
            s.filter.reso = 0.3;
            s.filter.env = 2.5;
            s.filter.decay = 0.12;
        }),
    };
    let bass_fx = match g {
        Genre::Edm => vec![
            FxSpec::Drive(Drive {
                amount: 3.0,
                mix: 0.5,
            }),
            duck(0.85, 0.4),
        ],
        Genre::Eurobeat => vec![duck(0.4, 0.3)],
        _ => vec![
            FxSpec::Drive(Drive {
                amount: 2.0,
                mix: 0.3,
            }),
            duck(0.8, 0.45),
        ],
    };
    b.track("bass", bass, 0.34, 0.0, bass_fx, (Follow::Root, -2));

    // --- パッド (ブレイク・イントロ・ヴァースの下地) ---
    b.track(
        "pad",
        synth(Wave::Saw, |s| {
            s.unison = 5;
            s.detune = 0.12;
            s.voices = 6;
            s.attack = 0.4;
            s.decay = 1.0;
            s.sustain = 0.8;
            s.release = 0.8;
            s.filter.mode = FilterMode::Lp;
            s.filter.cutoff = 3000.0;
            s.filter.reso = 0.15;
            s.filter.lfo_depth = 0.3;
            s.filter.lfo_period = 8.0;
        }),
        0.1,
        0.0,
        vec![
            filter(FilterMode::Hp, 180.0),
            chorus(0.4),
            reverb(0.85, 0.35),
            width(1.4),
            duck(0.6, 0.5),
        ],
        (Follow::Chord, 0),
    );

    // --- コードのリズム楽器 (スタブ / ゲート / pluck / ブラス) ---
    let (chords, cvol, cfx) = match g {
        Genre::House => (
            synth(Wave::Saw, |s| {
                s.unison = 3;
                s.detune = 0.08;
                s.voices = 8;
                s.attack = 0.002;
                s.decay = 0.25;
                s.sustain = 0.15;
                s.release = 0.12;
                s.filter.mode = FilterMode::Lp;
                s.filter.cutoff = 1800.0;
                s.filter.env = 1.5;
                s.filter.decay = 0.15;
            }),
            0.1,
            vec![
                filter(FilterMode::Hp, 200.0),
                delay(0.75, 0.3, 0.15),
                reverb(0.5, 0.2),
                duck(0.5, 0.4),
            ],
        ),
        Genre::Trance => (
            synth(Wave::Saw, |s| {
                s.unison = 5;
                s.detune = 0.15;
                s.voices = 8;
                s.attack = 0.003;
                s.decay = 0.1;
                s.sustain = 0.7;
                s.release = 0.04;
                s.filter.mode = FilterMode::Lp;
                s.filter.cutoff = 3500.0;
            }),
            0.07,
            vec![filter(FilterMode::Hp, 250.0), width(1.6), duck(0.5, 0.4)],
        ),
        Genre::Edm => (
            synth(Wave::Saw, |s| {
                s.unison = 4;
                s.detune = 0.1;
                s.voices = 8;
                s.attack = 0.002;
                s.decay = 0.2;
                s.sustain = 0.0;
                s.release = 0.15;
                s.filter.mode = FilterMode::Lp;
                s.filter.cutoff = 1500.0;
                s.filter.env = 2.5;
                s.filter.decay = 0.18;
            }),
            0.11,
            vec![
                filter(FilterMode::Hp, 200.0),
                delay(0.75, 0.35, 0.2),
                reverb(0.6, 0.2),
                duck(0.5, 0.4),
            ],
        ),
        _ => (
            // ブラス: フィルタエンベロープで立ち上がりを作る (docs 4.7)
            synth(Wave::Saw, |s| {
                s.unison = 3;
                s.detune = 0.1;
                s.voices = 6;
                s.attack = 0.01;
                s.decay = 0.25;
                s.sustain = 0.5;
                s.release = 0.1;
                s.filter.mode = FilterMode::Lp;
                s.filter.cutoff = 1200.0;
                s.filter.env = 2.0;
                s.filter.attack = 0.03;
                s.filter.decay = 0.15;
            }),
            0.08,
            vec![
                filter(FilterMode::Hp, 200.0),
                reverb(0.4, 0.15),
                duck(0.3, 0.3),
            ],
        ),
    };
    b.track("chords", chords, cvol, -0.1, cfx, (Follow::Chord, 0));

    // --- アルペジオ (pluck) / ハープ ---
    b.track(
        "arp",
        if g == Genre::Eurobeat {
            synth(Wave::Triangle, |s| {
                s.voices = 4;
                s.attack = 0.001;
                s.decay = 0.3;
                s.sustain = 0.0;
                s.release = 0.3;
            })
        } else {
            synth(Wave::Saw, |s| {
                s.unison = 2;
                s.detune = 0.06;
                s.voices = 4;
                s.attack = 0.001;
                s.decay = 0.15;
                s.sustain = 0.0;
                s.release = 0.1;
                s.filter.mode = FilterMode::Lp;
                s.filter.cutoff = 1800.0;
                s.filter.env = 2.5;
                s.filter.decay = 0.12;
            })
        },
        if g == Genre::Eurobeat { 0.13 } else { 0.1 },
        0.3,
        vec![
            delay(0.75, 0.35, 0.25),
            FxSpec::Autopan(Autopan {
                period: 8.0,
                depth: 0.3,
            }),
            duck(0.5, 0.4),
        ],
        (Follow::Chord, if g == Genre::Eurobeat { 1 } else { 0 }),
    );

    // --- メロディ ---
    let lead = match g {
        Genre::House => synth(Wave::Square, |s| {
            // ピアノ風: 速い減衰 + フィルタエンベロープ
            s.voices = 6;
            s.attack = 0.002;
            s.decay = 0.5;
            s.sustain = 0.2;
            s.release = 0.3;
            s.filter.mode = FilterMode::Lp;
            s.filter.cutoff = 1600.0;
            s.filter.env = 2.0;
            s.filter.decay = 0.35;
        }),
        _ => synth(Wave::Saw, |s| {
            // supersaw (docs 2.7: 7 ボイス、デチューン 15〜25 セント)
            s.unison = 7;
            s.detune = 0.2;
            s.spread = 0.9;
            s.voices = 4;
            s.attack = 0.005;
            s.decay = 0.3;
            s.sustain = 0.7;
            s.release = 0.25;
            s.filter.mode = FilterMode::Lp;
            s.filter.cutoff = 4500.0;
            s.filter.env = 1.0;
            s.filter.decay = 0.25;
        }),
    };
    b.track(
        "lead",
        lead,
        if g == Genre::House { 0.2 } else { 0.17 },
        0.0,
        vec![
            eq(-6.0, 1.5),
            delay(0.75, 0.35, 0.2),
            reverb(0.8, 0.2),
            duck(0.3, 0.4),
        ],
        (Follow::None, lo),
    );
    b.track(
        "lead2",
        synth(Wave::Pulse, |s| {
            s.duty = 0.3;
            s.voices = 4;
            s.attack = 0.005;
            s.decay = 0.2;
            s.sustain = 0.5;
            s.release = 0.2;
            s.filter.mode = FilterMode::Lp;
            s.filter.cutoff = 5000.0;
        }),
        0.06,
        0.2,
        vec![delay(0.5, 0.3, 0.2), duck(0.3, 0.4)],
        (Follow::None, lo),
    );
    b.track(
        "keys",
        synth(Wave::Triangle, |s| {
            s.voices = 6;
            s.attack = 0.002;
            s.decay = 0.6;
            s.sustain = 0.2;
            s.release = 0.5;
        }),
        0.3,
        -0.1,
        vec![delay(0.75, 0.35, 0.25), reverb(0.8, 0.3), duck(0.3, 0.4)],
        (Follow::None, lo),
    );
    b.track(
        "vox",
        synth(Wave::Pulse, |s| {
            s.duty = 0.4;
            s.voices = 2;
            s.attack = 0.01;
            s.decay = 0.2;
            s.sustain = 0.8;
            s.release = 0.15;
            s.filter.mode = FilterMode::Lp;
            s.filter.cutoff = 3500.0;
        }),
        0.14,
        0.0,
        vec![
            chorus(0.3),
            delay(0.75, 0.3, 0.2),
            reverb(0.5, 0.15),
            duck(0.25, 0.3),
        ],
        (Follow::None, lo),
    );
}

/// セクションごとのパートの抜き差し・フィル・オートメーション
fn arrange(b: &mut Builder, p: &Plan, rng: &mut Rng) {
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
    define_tracks(b, p);
    for (i, s) in p.secs.iter().enumerate() {
        let next = p.secs.get(i + 1).map(|x| x.part);
        if p.genre == Genre::Chiptune {
            chip_section(b, p, s, next, rng);
        } else {
            dance_section(b, p, s, next, rng);
        }
    }
}

/// 8 小節ブロックの終わりのフィル (docs 6: 4/8 小節単位の小技)
fn fills(b: &mut Builder, s: &Sec, next: Option<Part>, rng: &mut Rng, p: f64) {
    let mut bar = s.at + 7;
    while bar < s.end() {
        let last = bar == s.end() - 1;
        let into_peak = last && matches!(next, Some(Drop | Riff));
        if into_peak || rng.chance(p) {
            b.put("snare", "fill", bar, 1);
        }
        bar += 8;
    }
}

fn dance_section(b: &mut Builder, p: &Plan, s: &Sec, next: Option<Part>, rng: &mut Rng) {
    let g = p.genre;
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    let half = n / 2;
    let backbeat = if g == Genre::Eurobeat {
        "snare"
    } else {
        "clap"
    };
    let pad = if g == Genre::House { "pad7" } else { "pad" };
    match s.part {
        Intro => {
            // DJ 用: 1 小節目からキックとハットでビートを明示する
            b.put("kick", "four", a, n);
            b.put("hat", "eighths", a, n);
            b.put("ohat", "offbeat", a + half, n - half);
            if g != Genre::Trance {
                b.put(backbeat, "backbeat", a + half, n - half);
            }
            b.put("bass", "bass_off", a + half, n - half);
            b.put("pad", pad, a, n);
            b.sweep("pad", "filter.cutoff", a, n, 300.0, 2500.0);
        }
        Verse => {
            b.put("kick", "four", a, n);
            b.put(backbeat, "backbeat", a, n);
            // ハウスも 140 BPM 台では 16 分のハットが忙しいので、ヴァースは 8 分 (16 分はシェイカーに任せる)
            b.put("hat", "eighths", a, n);
            b.put("ohat", "offbeat", a, n);
            let pa = if n > 8 { a + 8 } else { a };
            b.put("perc", k.perc, pa, e - pa);
            if g == Genre::House {
                b.put("shaker", "shaker", a, n);
            }
            b.put("bass", k.bass, a, n);
            match g {
                Genre::House => b.put("chords", k.chords, a, n),
                Genre::Trance => {
                    b.put("arp", k.arp, a, n);
                    b.sweep("arp", "filter.cutoff", a, n, 500.0, 4000.0);
                    b.put("pad", pad, a, n);
                    b.hold("pad", "filter.cutoff", a, 2500.0);
                }
                _ => {
                    b.put("chords", k.chords, a, n);
                    b.put("pad", pad, a, n);
                    b.hold("pad", "filter.cutoff", a, 2500.0);
                }
            }
            fills(b, s, next, rng, 0.5);
        }
        Build | BMelo => {
            let last = e - 1;
            b.put("kick", "four", a, n - 1);
            b.put("kick", "four_stop", last, 1);
            b.put("hat", "sixteenths", a + half, n - half);
            b.put("ohat", "offbeat", a, half);
            b.put(
                "bass",
                k.bass,
                a,
                if s.part == BMelo { n - 1 } else { half },
            );
            b.put("pad", pad, a, n);
            b.sweep("pad", "filter.cutoff", a, n, 1200.0, 7000.0);
            if g == Genre::Trance || g == Genre::Edm {
                b.put("arp", k.arp, a, n);
                b.sweep("arp", "filter.cutoff", a, n, 1500.0, 7000.0);
            }
            if s.part == BMelo {
                b.put("snare", "backbeat", a, n - 1);
                b.put("chords", k.chords, a + half, n - half - 1);
                b.put("snare", "fill_bar", last, 1);
                let r = riser(b, 4);
                b.put("riser", &r, e - 4, 1);
            } else {
                // スネアロール (4 分 → 8 分 → 16 分 → 32 分) + クレッシェンド + HPF を開く + ピッチを上げる (docs 1.4 / 2.4)
                let roll = roll(b, n);
                b.put("snare", &roll, a, n);
                b.ramp("snare", "volume", a, n, 0.06, 0.32, false);
                b.ramp("snare", "fx.filter.cutoff", a, n, 300.0, 4000.0, true);
                b.ramp("snare", "tune", a, n, 0.0, 7.0, false);
                let r = riser(b, n);
                b.put("riser", &r, a, 1);
                // 次のセクションのフィルのために戻す
                if e <= p.bars {
                    b.hold("snare", "volume", e, 0.26);
                    b.hold("snare", "fx.filter.cutoff", e, 200.0);
                    b.hold("snare", "tune", e, 0.0);
                }
            }
        }
        Drop | Riff => {
            b.put("crash", "hit", a, 1);
            if n > 8 {
                b.put("crash", "hit", a + 8, 1);
            }
            if g == Genre::Trance || g == Genre::Edm {
                b.put("fall", "hit", a, 1);
            }
            b.put("kick", "four", a, n);
            b.put(backbeat, "backbeat", a, n);
            b.put("hat", "sixteenths", a, n);
            b.put("ohat", "offbeat", a, n);
            let pa = if g == Genre::House || n <= 8 {
                a
            } else {
                a + 8
            };
            b.put("perc", k.perc, pa, e - pa);
            if g == Genre::House {
                b.put("shaker", "shaker", a, n);
            }
            b.put("bass", k.bass, a, n);
            match g {
                Genre::House => b.put("chords", k.chords, a, n),
                Genre::Trance => {
                    b.put("chords", k.chords, a, n);
                    b.put("arp", k.arp, a, n);
                    b.hold("arp", "filter.cutoff", a, 5000.0);
                }
                Genre::Edm => {
                    b.put("chords", k.chords, a + half, n - half);
                    b.put("arp", k.arp, a + half, n - half);
                    b.hold("arp", "filter.cutoff", a, 4000.0);
                }
                _ => {
                    b.put("chords", k.chords, a, n);
                    b.put("pad", pad, a, n);
                    b.hold("pad", "filter.cutoff", a, 4000.0);
                    let ha = if s.idx > 0 || s.part == Riff {
                        a
                    } else {
                        a + half
                    };
                    if s.part == Drop {
                        b.put("arp", k.arp, ha, e - ha);
                    }
                }
            }
            // リードのディレイ: ドロップ中は控えめ、最後の小節の後半で「投げる」
            b.hold("lead", "fx.delay.mix", a, 0.2);
            let env = b.env("delay_throw", "0=0.2 2=0.2 2=0.5 4=0.5", false);
            b.auto("lead", &env, e - 1, "fx.delay.mix");
            fills(b, s, next, rng, 0.6);
        }
        Break => {
            if g == Genre::Trance || g == Genre::Edm {
                b.put("fall", "hit", a, 1);
            }
            b.put("pad", pad, a, n);
            b.sweep("pad", "filter.cutoff", a, n, 300.0, 3500.0);
            if g == Genre::House {
                b.put("hat", "offbeat", a + half, n - half);
            }
        }
        AMelo => {
            b.put("kick", "four", a, n);
            b.put("snare", "backbeat", a, n);
            b.put("hat", "eighths", a, n);
            b.put("ohat", "offbeat", a, n);
            b.put("bass", k.bass, a, n);
            b.put("pad", pad, a, n);
            b.hold("pad", "filter.cutoff", a, 2500.0);
            fills(b, s, next, rng, 0.5);
        }
        Outro => {
            let last = e - 1;
            b.put("kick", "four", a, n - 1);
            b.put("hat", "eighths", a, n - 1);
            b.put("ohat", "offbeat", a, half);
            b.put(backbeat, "backbeat", a, half);
            b.put("bass", k.bass, a, half);
            b.put("bass", "bass_off", a + half, half - 1);
            b.put("pad", pad, a, n - 1);
            b.sweep("pad", "filter.cutoff", a, n, 3000.0, 400.0);
            // 最後の小節は頭の 1 発だけにして余韻を残す (PCM は bars ちょうどで切れるため)
            b.put("kick", "hit", last, 1);
            b.put("crash", "hit", last, 1);
            b.put("pad", "chord_hit", last, 1);
            b.put("bass", "bass_hit", last, 1);
        }
        ThemeA | ThemeB | Bridge => unreachable!(),
    }
}

fn chip_section(b: &mut Builder, p: &Plan, s: &Sec, next: Option<Part>, rng: &mut Rng) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    let half = n / 2;
    match s.part {
        Intro => {
            b.put("kick", "four", a, n);
            b.put("hat", "offbeat", a, n);
            b.put("snare", "backbeat", a + half, n - half);
            b.put("tri", "bass_oct", a + half, n - half);
        }
        ThemeA | ThemeB => {
            let peak = s.idx > 0;
            if peak {
                b.put("crash", "hit", a, 1);
            }
            b.put("kick", "four", a, n);
            b.put("snare", "backbeat", a, n);
            b.put(
                "hat",
                if peak {
                    "sixteenths"
                } else if s.part == ThemeA {
                    "offbeat"
                } else {
                    "eighths"
                },
                a,
                n,
            );
            b.put(
                "tri",
                if s.part == ThemeA { k.bass } else { "tri_arp" },
                a,
                n,
            );
            let aa = if peak && s.part == ThemeB {
                a
            } else {
                a + half
            };
            if peak || s.part == ThemeB {
                b.put("arp", k.arp, aa, e - aa);
            }
            // デューティ比をセクションで変える (A = 25%, B = 50%, A' = 12.5%, docs 5.6)
            let duty = match (s.part, peak) {
                (ThemeA, false) => 0.25,
                (ThemeB, false) => 0.5,
                (ThemeA, true) => 0.125,
                _ => 0.25,
            };
            b.hold("lead", "duty", a, duty);
            fills(b, s, next, rng, 0.6);
        }
        Bridge => {
            // ハーフタイムのドラム + アルペジオ (docs 5.8)
            b.put("kick", "downbeat", a, n);
            b.put("snare", "on3", a, n);
            b.put("tri", "tri_half", a, n);
            b.put("arp", k.arp, a, n);
            b.put("snare", "fill_bar", e - 1, 1);
        }
        Outro => {
            let last = e - 1;
            b.put("kick", "four", a, n - 1);
            b.put("hat", "offbeat", a, n - 1);
            b.put("snare", "backbeat", a, half);
            b.put("tri", k.bass, a, half);
            b.put("arp", k.arp, a, half);
            b.put("kick", "hit", last, 1);
            b.put("crash", "hit", last, 1);
            b.put("arp", "chord_hit", last, 1);
            b.put("tri", "bass_hit", last, 1);
        }
        _ => unreachable!(),
    }
}

/// スネアロールの clip (4 分 → 8 分 → 16 分 → 32 分、最後の 1 拍は休符)
fn roll(b: &mut Builder, bars: u32) -> String {
    let name = format!("roll{bars}");
    if b.clips.contains_key(&name) {
        return name;
    }
    let q = (bars / 4).max(1) as usize; // 各段の小節数
    let mut s = String::new();
    for (i, (v, per_bar)) in [("4", 4), ("8", 8), ("16", 16), ("32", 32)]
        .iter()
        .enumerate()
    {
        let nb = if i == 3 { bars as usize - 3 * q } else { q };
        for bar in 0..nb {
            let last_bar = i == 3 && bar == nb - 1;
            let count = if last_bar { per_bar * 3 / 4 } else { *per_bar };
            s.push_str(&format!("x:{v}"));
            s.push_str(&" x".repeat(count - 1));
            if last_bar {
                s.push_str(" .:4");
            }
            s.push_str(" | ");
        }
    }
    let s = s.trim_end_matches(" | ").to_string();
    b.notes(&name, &s)
}

/// ライザー (ノイズのスイープ。長さはノートの音長。最後の 1 拍は空ける)
fn riser(b: &mut Builder, bars: u32) -> String {
    b.notes(&format!("riser{bars}"), &format!("x:{}b", bars * 4 - 1))
}

// ---------------------------------------------------------------------------
// 譜面の組み立て
// ---------------------------------------------------------------------------

fn pos(beat: f64) -> Pos {
    let bar = (beat / 4.0).floor();
    Pos {
        bar: bar as u32 + 1,
        beat: beat - bar * 4.0 + 1.0,
    }
}

fn beat_of(p: Pos) -> f64 {
    (p.bar as f64 - 1.0) * 4.0 + p.beat - 1.0
}

struct Builder {
    clips: BTreeMap<String, Clip>,
    tracks: Vec<Track>,
    /// トラックごとの既定の (follow, octave)
    defaults: BTreeMap<String, (Follow, i32)>,
    kime: Option<u32>,
    /// セクションの開始小節 (配置の loop はセクションをまたいで合流させない。編集しやすくするため)
    starts: Vec<u32>,
}

impl Builder {
    fn new(kime: Option<u32>, starts: Vec<u32>) -> Builder {
        Builder {
            clips: BTreeMap::new(),
            tracks: vec![],
            defaults: BTreeMap::new(),
            kime,
            starts,
        }
    }

    fn notes(&mut self, name: &str, text: &str) -> String {
        self.clips.entry(name.to_string()).or_insert_with(|| Clip {
            pickup: 0.0,
            notes: Some(NoteSeq::parse(text).unwrap_or_else(|e| panic!("{name}: {e}"))),
            env: None,
            curve: Curve::Lin,
        });
        name.to_string()
    }

    fn env(&mut self, name: &str, text: &str, exp: bool) -> String {
        self.clips.entry(name.to_string()).or_insert_with(|| Clip {
            pickup: 0.0,
            notes: None,
            env: Some(crate::score::Envelope::parse(text).unwrap()),
            curve: if exp { Curve::Exp } else { Curve::Lin },
        });
        name.to_string()
    }

    fn track(
        &mut self,
        name: &str,
        inst: Instrument,
        volume: f32,
        pan: f32,
        fx: Vec<FxSpec>,
        def: (Follow, i32),
    ) {
        self.tracks.push(Track {
            name: name.into(),
            inst,
            volume,
            pan,
            fx,
            clips: vec![],
        });
        self.defaults.insert(name.into(), def);
    }

    /// `bar` から `bars` 小節を clip のループで埋める。キメの小節は飛ばす (スネア・クラッシュ以外)
    fn put(&mut self, track: &str, clip: &str, bar: u32, bars: u32) {
        if bars == 0 {
            return;
        }
        if let Some(k) = self.kime
            && k >= bar
            && k < bar + bars
            && !matches!(track, "snare" | "crash" | "riser")
        {
            self.put(track, clip, bar, k - bar);
            self.put(track, clip, k + 1, bar + bars - k - 1);
            return;
        }
        let body = self.clips[clip].body_len();
        let loops = ((bars as f64 * 4.0 / body).floor() as u32).max(1);
        let (follow, octave) = self.defaults.get(track).copied().unwrap_or_default();
        self.place(
            track,
            Placement {
                clip: clip.into(),
                at: Pos::bar(bar),
                loops,
                transpose: 0,
                octave,
                follow,
                param: None,
            },
        );
    }

    fn auto(&mut self, track: &str, clip: &str, bar: u32, param: &str) {
        self.place(
            track,
            Placement {
                clip: clip.into(),
                at: Pos::bar(bar),
                loops: 1,
                transpose: 0,
                octave: 0,
                follow: Follow::None,
                param: Some(param.into()),
            },
        );
    }

    /// `bars` 小節かけて from → to (指数カーブ) のオートメーション
    fn sweep(&mut self, track: &str, param: &str, bar: u32, bars: u32, from: f32, to: f32) {
        self.ramp(track, param, bar, bars, from, to, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn ramp(
        &mut self,
        track: &str,
        param: &str,
        bar: u32,
        bars: u32,
        from: f32,
        to: f32,
        exp: bool,
    ) {
        let name = format!("{}_{from}_{to}_{bars}", if exp { "sweep" } else { "ramp" });
        let c = self.env(&name, &format!("0={from} {}={to}", bars * 4), exp);
        self.auto(track, &c, bar, param);
    }

    /// 値を固定する (それまでのスイープの終点を上書きする)
    fn hold(&mut self, track: &str, param: &str, bar: u32, v: f32) {
        // 1 点だけの env は長さ 0 で検証に通らないので 2 点にする
        let c = self.env(&format!("hold_{v}"), &format!("0={v} 1={v}"), false);
        self.auto(track, &c, bar, param);
    }

    /// 配置を追加する。直前の配置の続きで同じ clip・同じ変換なら loop に合流させる
    fn place(&mut self, track: &str, p: Placement) {
        let body = self.clips[&p.clip].body_len();
        let section_start = p.at.beat == 1.0 && self.starts.contains(&p.at.bar);
        let t = self
            .tracks
            .iter_mut()
            .find(|t| t.name == track)
            .unwrap_or_else(|| panic!("track {track}"));
        if let Some(last) = t.clips.last_mut()
            && last.clip == p.clip
            && last.transpose == p.transpose
            && last.octave == p.octave
            && last.follow == p.follow
            && last.param == p.param
            && p.param.is_none()
            && !section_start
            && (beat_of(last.at) + last.loops as f64 * body - beat_of(p.at)).abs() < 1e-9
        {
            last.loops += p.loops;
            return;
        }
        t.clips.push(p);
    }

    fn finish(mut self, p: &Plan) -> Score {
        // 使わなかったトラックと clip を除く
        self.tracks.retain(|t| !t.clips.is_empty());
        for t in &mut self.tracks {
            // オートメーションは時刻順に並べておく (読みやすさのため。レンダラは順不同でも良い)
            t.clips.sort_by(|a, b| {
                (a.param.is_some(), beat_of(a.at))
                    .partial_cmp(&(b.param.is_some(), beat_of(b.at)))
                    .unwrap()
            });
        }
        let used: std::collections::BTreeSet<&str> = self
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter().map(|c| c.clip.as_str()))
            .collect();
        self.clips.retain(|k, _| used.contains(k.as_str()));

        let mut key = vec![KeyChange {
            at: Pos::START,
            root: root_name(p.root),
            scale: p.scale,
        }];
        if let Some((bar, semis)) = p.modulation {
            key.push(KeyChange {
                at: Pos::bar(bar),
                root: root_name(p.root + semis),
                scale: p.scale,
            });
        }
        // コード進行は 8 小節ずつ書く
        let mut chords = vec![];
        for s in &p.secs {
            let mut bar = s.at;
            while bar < s.end() {
                let to = (bar + 8).min(s.end());
                let text = p.chords[(bar - 1) as usize..(to - 1) as usize].join(" | ");
                chords.push(ChordProg {
                    at: bar,
                    prog: ChordBars::parse(&text).unwrap(),
                });
                bar = to;
            }
        }
        Score {
            title: p.title.clone(),
            genre: p.genre,
            seed: p.seed,
            bars: p.bars,
            tempo: vec![TempoChange {
                at: Pos::START,
                bpm: p.bpm,
            }],
            meter: vec![MeterChange {
                at: 1,
                sig: Meter { num: 4, den: 4 },
            }],
            key,
            chords,
            sections: p
                .secs
                .iter()
                .map(|s| Section {
                    kind: s.kind(),
                    name: s.name(p.genre),
                    at: s.at,
                    bars: s.bars,
                })
                .collect(),
            clips: self.clips,
            tracks: self.tracks,
            master: Master {
                volume: master_volume(p.genre),
                ceiling: -1.0,
                fx: vec![],
                clips: vec![],
            },
        }
    }
}

/// マスター音量 (ジャンル間で RMS を揃える。検証用テストの数値を見て決めた)
fn master_volume(g: Genre) -> f32 {
    match g {
        Genre::House => 0.95,
        Genre::Trance => 0.85,
        Genre::Edm => 0.85,
        Genre::Eurobeat => 0.85,
        Genre::Chiptune => 0.72,
    }
}

#[cfg(test)]
mod tests;
