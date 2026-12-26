//! 無限再生の作曲: 曲ごとのジャンルの選び方 ([`next_genre`]) と、似た曲の選び直し ([`Endless`])

use super::{
    After, Fingerprint, GenreDef, GenreId, Link, OVERLAP_STEP, Options, Song, TOO_SIMILAR,
    bpm_range, find_genre, generate_draft, genres, lower, title,
};
use crate::score::{Draft, Score};

/// SplitMix64 の 1 段 (状態を進めた値から出力を作る)
fn splitmix(state: u64) -> u64 {
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// 選び直しで振り返る直近の曲数と、1 曲あたりの作曲の上限 (最初の候補 + 選び直し)
pub const REROLL_RECENT: usize = 5;
pub const REROLL_TRIES: usize = 8;

/// 無限再生の作曲: [`Endless::next`] を呼ぶたびに、有効なジャンル (空なら全ジャンル) から 1 曲作る。
/// 同じ `seed`・同じ呼び出し列 (と [`Endless::note`]) からは同じ曲順になる。
///
/// 直近 [`REROLL_RECENT`] 曲と似た曲 ([`Fingerprint::closeness`]) は、作曲 (譜面の生成。描画の前) を最大 [`REROLL_TRIES`] 回
/// 試し、似ていない最初の候補 (無ければいちばん似ていない候補) を採る (docs/variety.md 10 章)。選び直しの候補の
/// seed・ジャンルの乱数は元の乱数から決定的に導き、ジャンルは同じ条件 ([`next_genre`]: 有効なジャンル・重ねる繋ぎの
/// テンポ) で選び直すので、ジャンル固定なら同じジャンルの中、おまかせならジャンルも含めて選び直す
pub struct Endless {
    state: u64,
    /// 直近の曲名の単語 (同じ単語が近くで続かないように、次の曲名ではこれを避ける)
    words: std::collections::VecDeque<String>,
    titles: std::collections::VecDeque<String>,
    /// 直近 10 曲のジャンル (比率の偏りを戻す。next_genre)
    genres: std::collections::VecDeque<&'static GenreDef>,
    /// 直近の曲の指紋 (作った曲と [`Endless::note`] で知らせた曲)
    recent: std::collections::VecDeque<Fingerprint>,
    /// 1 曲あたりの選び直しの上限 (既定 [`REROLL_TRIES`] − 1、0 = 選び直さない)
    pub max_rerolls: usize,
    /// 直前の [`Endless::next`] で選び直した回数 (表示用)
    pub rerolls: usize,
}

impl Endless {
    pub fn new(seed: u64) -> Endless {
        Endless {
            state: seed,
            words: Default::default(),
            titles: Default::default(),
            genres: Default::default(),
            recent: Default::default(),
            max_rerolls: REROLL_TRIES - 1,
            rerolls: 0,
        }
    }

    /// 作曲せずに鳴らす曲 (再開した曲・譜面ファイル) を直近の曲に入れる (次の曲がこれと似ないように)
    pub fn note(&mut self, s: &impl Song) {
        self.remember(Fingerprint::of(&*s.draft()));
    }

    fn remember(&mut self, f: Fingerprint) {
        self.recent.push_back(f);
        if self.recent.len() > REROLL_RECENT {
            self.recent.pop_front();
        }
    }

    /// 次の曲。`genres` は有効なジャンル (登録簿の名前。空・どれも登録簿に無ければ全部)、
    /// `after` は前の曲 (あればテンポ・キー・イントロのコードを合わせる)、`mood` は明るさの設定 ([`Options::mood`])
    pub fn next(&mut self, genres: &[GenreId], after: Option<&After>, mood: Option<i8>) -> Score {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = splitmix(self.state);
        let mut pool: Vec<&'static GenreDef> = genres
            .iter()
            .filter_map(|g| find_genre(g.as_str()))
            .collect();
        if pool.is_empty() {
            pool = self::genres().iter().collect();
        }
        let opts = Options {
            after: after.cloned(),
            avoid_words: self.words.iter().cloned().collect(),
            avoid_titles: self.titles.iter().cloned().collect(),
            mood,
            ..Options::default()
        };
        let recent = self.recent.make_contiguous().to_vec();
        let mut best: Option<(Draft, Fingerprint, (usize, f64), usize)> = None;
        for k in 0..=self.max_rerolls {
            // 最初の候補は選び直しを入れる前と同じ乱数 (同じ seed から同じ曲順)。k 回目は元の乱数から導く
            let z = if k == 0 {
                z
            } else {
                splitmix(z ^ (k as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93))
            };
            let genre = next_genre(
                &pool,
                after,
                self.genres.make_contiguous(),
                (z >> 11) as f64 / (1u64 << 53) as f64,
            );
            let s = generate_draft(genre, z & 0xFFFF_FFFF, &opts);
            let f = Fingerprint::of(&s);
            let c = f.closeness(&recent);
            let better = best
                .as_ref()
                .is_none_or(|b| c.0 < b.2.0 || (c.0 == b.2.0 && c.1 < b.2.1));
            if better {
                best = Some((s, f, c, k));
            }
            let b = &best.as_ref().unwrap().2;
            if b.0 == 0 && b.1 < TOO_SIMILAR {
                break;
            }
        }
        let (s, f, _, k) = best.unwrap();
        self.rerolls = k;
        self.remember(f);
        self.genres.push_back(GenreDef::of_score(&s));
        // 釣り合いを取る履歴は、選べるジャンルの 2 倍の曲数 (10 曲だけだと、ジャンルが多いときに出ていないジャンルを
        // ほとんど区別できず、近いテンポの相手が多いジャンル (chiptune) に寄る)
        while self.genres.len() > (2 * pool.len()).max(10) {
            self.genres.pop_front();
        }
        self.words.extend(title::words(&s.title));
        // 直近 4 曲分 (1 曲 1〜3 語)
        while self.words.len() > 12 {
            self.words.pop_front();
        }
        // 同じ曲名は直近 1000 曲で繰り返さない
        self.titles.push_back(s.title.to_ascii_lowercase());
        if self.titles.len() > 1000 {
            self.titles.pop_front();
        }
        lower(&s)
    }
}

/// [`Endless`] を関数にしたもの (選び直しの回数・[`Endless::note`] を使わない呼び出し元用)
pub fn endless(seed: u64) -> impl FnMut(&[GenreId], Option<&After>, Option<i8>) -> Score + Send {
    let mut e = Endless::new(seed);
    move |genres, after, mood| e.next(genres, after, mood)
}

/// 同じジャンルは直近 [`GENRE_SPAN`] 曲のうち [`GENRE_CAP`] 曲まで ([`next_genre`])
pub const GENRE_SPAN: usize = 7;
pub const GENRE_CAP: usize = 2;

/// 次の曲のジャンル (`r` は [0, 1) の乱数、`recent` は直近の曲のジャンル)。重ねる繋ぎ ([`Link::Overlap`]) なら、
/// 前の曲のテンポから [`OVERLAP_STEP`] 以内を範囲に含むジャンルだけから選ぶ (前の曲と同じジャンルは常に入る)。
/// 重ねない繋ぎ・最初の曲は `pool` 全部から選ぶ。
///
/// 重ねるときの重みは、前の曲と違う近いジャンルがそれぞれ 1 / |pool|、前の曲と同じジャンルはその 1/4 (続けて同じジャンルに
/// なりにくくする。近いジャンルがほかに無ければ同じジャンルになる)。テンポ域の幅と重なり方が違うので、広い域や真ん中の域に
/// 寄りやすい。そこで全ての重みに 1 / (1 + 直近の曲数)² を掛けて、出ていないジャンルを選びやすくする
/// (`recent` は呼び出し側が持つ履歴で、連続再生では選べるジャンルの 2 倍の曲数。2 乗と長い履歴で、19 ジャンルのとき
/// chiptune が一様の 1.3〜1.7 倍 → 1.1〜1.3 倍)
/// (docs/metrics.md の「テンポとジャンル」)
pub fn next_genre<G: Copy + Into<&'static GenreDef>>(
    pool: &[G],
    after: Option<&After>,
    recent: &[G],
    r: f64,
) -> G {
    // ジャンルは名前で比べる (組み込みの `Genre` でも登録簿の項目でも同じ)
    let id = |g: G| -> GenreId { g.into().id };
    let w: Vec<f64> = match after.filter(|a| a.link == Link::Overlap) {
        Some(a) => {
            let near = |g: G| {
                let (lo, hi) = bpm_range(g);
                a.bpm >= lo - OVERLAP_STEP && a.bpm <= hi + OVERLAP_STEP
            };
            let n = pool.len() as f64;
            pool.iter()
                .map(|&g| match g {
                    // 前の曲と同じジャンルは、ほかの近いジャンル 1 つの 1/4 の重み (続けて同じジャンルになりにくくする。
                    // 近いジャンルがほかに無ければ、これだけが残って同じジャンルになる)
                    _ if id(g) == a.genre && near(g) => 0.25 / n,
                    _ if near(g) => 1.0 / n,
                    _ => 0.0,
                })
                .collect()
        }
        None => vec![1.0; pool.len()],
    };
    // 近いジャンルが無い (前の曲が範囲外のテンポの譜面ファイルなど): 全部から。テンポが離れていれば DJ が重ねない種類にする
    let w = if w.iter().sum::<f64>() > 0.0 {
        w
    } else {
        vec![1.0; pool.len()]
    };
    // 同じジャンルは直近 GENRE_SPAN 曲 (これから選ぶ曲を含む) に GENRE_CAP 曲まで。近いテンポのジャンルが全部上限なら
    // 上限でないジャンルへ、有効なジャンルが少なくて全部上限なら上限を外す
    let last = &recent[recent.len().saturating_sub(GENRE_SPAN - 1)..];
    let capped = |g: &G| last.iter().filter(|&&r| id(r) == id(*g)).count() >= GENRE_CAP;
    let w = if pool.iter().zip(&w).any(|(g, w)| *w > 0.0 && !capped(g)) {
        pool.iter()
            .zip(w)
            .map(|(g, w)| if capped(g) { 0.0 } else { w })
            .collect()
    } else if pool.iter().any(|g| !capped(g)) {
        // 離れたジャンルへ (伸縮で届けば重ねる。届かなければ DJ が重ねない種類にする)
        pool.iter()
            .map(|g| if capped(g) { 0.0 } else { 1.0 })
            .collect()
    } else {
        w
    };
    let w: Vec<f64> = pool
        .iter()
        .zip(w)
        .map(|(&g, w)| {
            w / ((1 + recent.iter().filter(|&&r| id(r) == id(g)).count()) as f64).powi(2)
        })
        .collect();
    let mut x = r * w.iter().sum::<f64>();
    for (g, w) in pool.iter().zip(&w) {
        if x < *w {
            return *g;
        }
        x -= w;
    }
    *pool.iter().zip(&w).rfind(|p| *p.1 > 0.0).unwrap().0
}
