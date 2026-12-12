//! 曲名: ゲーム配信で違和感のない英語の曲名を、曲の性質 (明暗・勢い・ジャンル) に合わせて作る。
//!
//! 語彙 (`title_words.txt`) の各語は品詞・テーマ・明暗・勢い・タグを持つ。曲名は先頭の語から順に選び、先頭の語の
//! 品詞とタグで次に来られる語を絞る (連接表): 形容詞 / 自動詞の現在分詞 / 名詞の修飾語 → その語が修飾して自然な
//! 分類の名詞、「X of」→ X が取れる分類 (場所・時間・抽象・集団・物) の語、名詞 → 単独か The + 名詞。
//! 名詞は先頭の語と同じテーマ (か相性の良いテーマ [`LINKS`]) から選ぶ。
//! 明るい曲には暗い語を、暗い曲には明るい語を使わない。勢いのある曲には穏やかな語を、穏やかな曲には勢いのある語を
//! 使わない。実在の作品名やそれを強く連想させる語・組み合わせ ([`BLOCKED`]) は使わない。

use super::Rng;
use super::stats::{brightness, kick_beats};
use crate::Genre;
use crate::score::{Score, SectionKind};
use std::sync::OnceLock;

/// 語彙の 1 語
pub(crate) struct Word {
    pub text: &'static str,
    /// A 形容詞 / P 現在分詞 / M 名詞の修飾語 / N 名詞 / H 主名詞 (修飾語の後だけ) / O 「X of」の X / T of の後ろ
    pub pos: char,
    pub theme: &'static str,
    /// 明 1 / 中立 0 / 暗 -1
    pub mood: i8,
    /// 勢いのある語 1 / 普通 0 / 穏やかな語 -1
    pub energy: i8,
    /// A / P / M / O は後に置ける分類、N / H / T は自分の分類
    pub tags: Vec<&'static str>,
}

/// 語彙 (`title_words.txt` を読む)
pub(crate) fn vocab() -> &'static [Word] {
    static V: OnceLock<Vec<Word>> = OnceLock::new();
    V.get_or_init(|| {
        include_str!("title_words.txt")
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| {
                let f: Vec<&str> = l.split('|').collect();
                let m = f[3].as_bytes();
                Word {
                    text: f[0],
                    pos: f[1].chars().next().unwrap(),
                    theme: f[2],
                    mood: match m[0] {
                        b'B' => 1,
                        b'D' => -1,
                        _ => 0,
                    },
                    energy: match m.get(1) {
                        Some(b'+') => 1,
                        Some(b'-') => -1,
                        _ => 0,
                    },
                    tags: f[4].split(',').filter(|t| !t.is_empty()).collect(),
                }
            })
            .collect()
    })
}

/// 先頭の語のテーマ → 続く名詞を選んでよい別のテーマ
const LINKS: &[(&str, &str)] = &[
    ("space", "time"),
    ("time", "space"),
    ("nature", "time"),
    ("time", "nature"),
    ("adventure", "nature"),
    ("cyber", "race"),
    ("cyber", "city"),
    ("race", "city"),
    ("city", "time"),
    ("fantasy", "mystery"),
    ("mystery", "fantasy"),
    ("mystery", "time"),
    ("cozy", "time"),
    ("action", "sports"),
    ("sports", "action"),
    ("puzzle", "cyber"),
    ("festival", "city"),
    ("festival", "time"),
];

/// 実在の作品名・強く連想させる組み合わせ (小文字の部分一致)。語彙からは外してあるが、組み合わせで偶然できるものを弾く
pub(crate) const BLOCKED: &[&str] = &[
    "final fantasy",
    "dark souls",
    "mega man",
    "street fighter",
    "metal gear",
    "kingdom hearts",
    "dragon quest",
    "monster hunter",
    "star fox",
    "sonic",
    "mario",
    "zelda",
    "pokemon",
    "tetris",
    "pac-man",
    "apex",
    "outrun",
    "burnout",
    "need for speed",
    "gran turismo",
    "ridge racer",
    "halo",
    "portal",
    "destiny",
    "minecraft",
    "fortnite",
    "overwatch",
    "starfield",
    "uncharted",
    "haunted mansion",
    "full throttle",
    "silent hill",
    "resident evil",
    "lunar legend",
    "hollow knight",
    "elden ring",
    "chrono trigger",
    "secret of mana",
    "shadow of the colossus",
    "rocket league",
    "counter strike",
    "crystal castle",
    "tiny tower",
    "horizon dawn",
    "horizon zero",
    "lucky star",
    "golden sun",
    "neon white",
    "hyper light",
    "clash of clans",
    "rainbow six",
    "rainbow road",
    "midnight club",
    "iron man",
    "call of the wild",
    "edge of glory",
    "heart of the ocean",
    "edge of tomorrow",
    "silent night",
    "lost horizon",
    "northern lights",
];

/// 曲の性質: 明暗 (-2 暗い 〜 2 明るい) と勢い (-1 穏やか 〜 1 勢いがある)
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Feel {
    pub bright: i32,
    pub energy: i32,
}

impl Feel {
    /// 作曲結果から求める。明暗は明るさスコア ([`brightness`]: スケール・和音の長短・メロディの長短の音程。
    /// docs/metrics.md 6 章) を丸めたもの (-0.5〜0.5 は中立)。
    /// 勢いはジャンル・テンポ・ドロップの割合・キックの密度から
    pub(crate) fn of(s: &Score) -> Feel {
        let bright = brightness(s).score.round().clamp(-2.0, 2.0) as i32;
        let drop: u32 = s
            .sections
            .iter()
            .filter(|x| x.kind == SectionKind::Drop)
            .map(|x| x.bars)
            .sum();
        let kicks = kick_beats(s).len() as f64 / s.bars as f64;
        let g = Genre::of_score(s);
        let mut e = match g {
            Genre::Edm | Genre::Eurobeat => 0.5,
            Genre::House => -0.5,
            // ディープハウスは落ち着いた曲 (勢いは低め)
            Genre::DeepHouse => -0.8,
            // シンセウェーブは中くらいのテンポで流す曲 (勢いは少し低め)
            Genre::Synthwave => -0.3,
            _ => 0.0,
        };
        // テンポはジャンルの範囲の中での位置 (中央 0、端 ±1)
        let (lo, hi) = super::bpm_range(g);
        e += (s.tempo[0].bpm - (lo + hi) / 2.0) / ((hi - lo) / 2.0);
        e += (drop as f64 / s.bars as f64 - 0.3) * 4.0;
        e += (kicks - 3.0) / 1.5;
        let energy = if e > 0.8 {
            1
        } else if e < -0.8 {
            -1
        } else {
            0
        };
        Feel { bright, energy }
    }

    /// その語を使えるか
    fn fits(&self, w: &Word) -> bool {
        (w.mood == 0 || w.mood as i32 * self.bright > 0) && w.energy as i32 * self.energy >= 0
    }
}

/// テーマの重み: ジャンルの印象に合うテーマを重くする (chiptune → レトロゲーム、trance → 宇宙・空・光、
/// euro-beat → 速さ・夜の街・熱さ、house → 都会・日常・夏、EDM → 祝祭・電気)。レース系は全体で 1 割程度に抑える
fn theme_weight(theme: &str, genre: Genre) -> f64 {
    match (genre, theme) {
        (Genre::House, "city") => 3.0,
        (Genre::House, "cozy" | "time") => 1.6,
        (Genre::House, "nature" | "festival") => 0.8,
        // ディープハウス: 夜の都会・くつろぎ・時間 (深夜のクラブ・ラウンジ)
        (Genre::DeepHouse, "city") => 2.5,
        (Genre::DeepHouse, "cozy" | "time") => 2.0,
        (Genre::DeepHouse, "nature") => 1.0,
        (Genre::Trance, "space") => 3.0,
        (Genre::Trance, "time") => 2.0,
        (Genre::Trance, "nature") => 1.5,
        (Genre::Trance, "fantasy" | "adventure") => 1.0,
        (Genre::Edm, "festival") => 3.0,
        (Genre::Edm, "cyber" | "action") => 1.5,
        (Genre::Edm, "space") => 1.0,
        (Genre::Eurobeat, "race") => 2.2,
        (Genre::Eurobeat, "city") => 2.0,
        (Genre::Eurobeat, "action") => 1.5,
        (Genre::Eurobeat, "cyber" | "sports") => 1.0,
        (Genre::Chiptune, "puzzle") => 3.0,
        (Genre::Chiptune, "adventure" | "fantasy") => 1.5,
        (Genre::Chiptune, "action") => 1.0,
        (Genre::Chiptune, "sports") => 0.8,
        // シンセウェーブ: 80 年代の懐かしさ (レトロ)・夜の都会・ネオン・時間
        (Genre::Synthwave, "retro") => 3.0,
        (Genre::Synthwave, "city") => 1.5,
        (Genre::Synthwave, "cyber" | "time") => 1.0,
        (Genre::Synthwave, "race") => 0.4,
        // ニューディスコ: 夜の都会のダンスフロア (祝祭)・夜・くつろぎ
        (Genre::NuDisco, "city") => 2.5,
        (Genre::NuDisco, "festival") => 2.0,
        (Genre::NuDisco, "time") => 1.2,
        (Genre::NuDisco, "cozy") => 0.8,
        // サイケデリックトランス: 宇宙・幻想・自然 (ゴアの森と浜)・電脳
        (Genre::Psytrance, "space") => 2.5,
        (Genre::Psytrance, "fantasy") => 1.8,
        (Genre::Psytrance, "nature") => 1.5,
        (Genre::Psytrance, "cyber") => 1.2,
        // レトロの語彙はシンセウェーブだけ (他のジャンルの曲名の選び方を変えない)
        (_, "retro") => 0.0,
        (_, "cozy" | "race") => 0.15,
        _ => 0.25,
    }
}

/// 曲名の単語 (比較用に小文字。of / the は除く)
pub(crate) fn words(title: &str) -> Vec<String> {
    title
        .split_whitespace()
        .map(|w| w.to_ascii_lowercase())
        .filter(|w| w != "of" && w != "the")
        .collect()
}

/// 曲名を作る。`words` の単語は使わず、`titles` の曲名はなるべく避ける (どちらも小文字。連続再生で直近の曲と
/// 被らないように)
pub(super) fn make(s: &Score, words: &[String], titles: &[String]) -> String {
    make_parts(s, words, titles).0
}

/// 曲名と使った語。同じ単語・同じ語幹 (先頭 4 文字) が 2 回出るもの、作品名に当たるものは引き直す
pub(crate) fn make_parts(
    s: &Score,
    avoid: &[String],
    titles: &[String],
) -> (String, Vec<&'static Word>) {
    let feel = Feel::of(s);
    let v = vocab();
    let g = Genre::of_score(s);
    let mut rng = Rng::new(super::mixed_seed(g, s.seed), "title");
    let ok: Vec<&Word> = v.iter().filter(|w| feel.fits(w)).collect();
    // テーマは、曲に合う語の多さとジャンルで重み付けする
    let mut names: Vec<&str> = v.iter().map(|w| w.theme).filter(|t| *t != "any").collect();
    names.dedup();
    let tw: Vec<(&str, f64)> = names
        .iter()
        .map(|&t| {
            let all = v.iter().filter(|w| w.theme == t).count() as f64;
            let fit = ok.iter().filter(|w| w.theme == t).count() as f64;
            (t, theme_weight(t, g) * (fit / all).powi(2))
        })
        .collect();
    let mut best = (String::new(), vec![]);
    let mut fallback = (String::new(), vec![]);
    for _ in 0..100 {
        let t1 = *rng.weighted(&tw);
        // 先頭の語の品詞 (N は単独か The + 名詞)
        let pos = *rng.weighted(&[
            ('A', 0.32),
            ('P', 0.12),
            ('M', 0.14),
            ('O', 0.17),
            ('N', 0.25),
        ]);
        let first: Vec<(&Word, f64)> = ok
            .iter()
            .filter(|w| w.pos == pos && (w.theme == t1 || w.theme == "any"))
            .map(|w| (*w, if w.theme == "any" { 0.35 } else { 1.0 }))
            .collect();
        if first.is_empty() {
            continue;
        }
        let a = *rng.weighted(&first);
        // 続く語のテーマ: 6.5 割は同じテーマ、残りは相性の良いテーマ
        let links: Vec<&str> = LINKS.iter().filter(|l| l.0 == t1).map(|l| l.1).collect();
        let t2 = if !links.is_empty() && rng.chance(0.35) {
            *rng.pick(&links)
        } else {
            t1
        };
        let follows = |w: &&&Word| w.tags.iter().any(|t| a.tags.contains(t));
        let next: Vec<&Word> = match pos {
            'N' => vec![],
            'O' => ok
                .iter()
                .filter(|w| w.pos == 'T' && (w.theme == t2 || w.theme == "any"))
                .filter(follows)
                .copied()
                .collect(),
            _ => ok
                .iter()
                .filter(|w| matches!(w.pos, 'N' | 'H') && w.theme == t2)
                .filter(follows)
                .copied()
                .collect(),
        };
        let (t, parts) = match pos {
            // 単独の名詞: fixed / bare は The を付けない、the は必ず付ける、他は 6 割で付ける
            'N' if a.tags.iter().any(|t| *t == "fixed" || *t == "bare")
                || (!a.tags.contains(&"the") && rng.chance(0.4)) =>
            {
                (a.text.to_string(), vec![a])
            }
            'N' => (format!("The {}", a.text), vec![a]),
            _ if next.is_empty() => continue,
            'O' => {
                let b = *rng.pick(&next);
                (format!("{} of {}", a.text, b.text), vec![a, b])
            }
            _ => {
                let b = *rng.pick(&next);
                (format!("{} {}", a.text, b.text), vec![a, b])
            }
        };
        let ws = words(&t);
        let stem = |w: &String| w.chars().take(4).collect::<String>();
        let dup = ws
            .iter()
            .enumerate()
            .any(|(i, x)| ws[..i].iter().any(|y| y == x || stem(y) == stem(x)));
        let lower = t.to_ascii_lowercase();
        if dup || BLOCKED.iter().any(|b| lower.contains(b)) {
            continue;
        }
        // 直近の単語は使わない。曲名の繰り返しは、他に無ければ許す
        if ws.iter().any(|x| avoid.contains(x)) {
            if fallback.0.is_empty() {
                fallback = (t, parts);
            }
        } else if titles.contains(&lower) {
            if best.0.is_empty() {
                best = (t, parts);
            }
        } else {
            return (t, parts);
        }
    }
    if best.0.is_empty() { fallback } else { best }
}
