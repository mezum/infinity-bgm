//! 作曲アルゴリズム: ジャンルと乱数シードから 1 曲分の譜面 ([`Draft`]) を決定的に生成する。
//!
//! 手順:
//! 1. 計画: テンポ (ジャンルごとの典型的な範囲。docs/genres.md)、曲構成 (2〜5 分に収まるように生成する。form.rs、docs/structure.md)、キーとスケール、コード進行、転調
//! 2. メロディ (`melody.rs`): モチーフのリズム骨格 → コードに沿った音高 → 変形してフレーズに展開
//! 3. 編曲: セクションごとにパートを抜き差しし、フィル・ライザー・フィルタのオートメーション・
//!    サイドチェイン・空間系を付ける。伴奏は短い clip を `follow: root` / `follow: chord` で
//!    コード進行に追従させて使い回す
//!
//! ジャンルごとの規則の根拠は docs/genres.md、メロディの作法は docs/melody.md (【確】= 出典あり、【補】= 補完)。

pub mod backing;
pub mod ending;
pub mod fills;
pub mod fingerprint;
pub mod form;
pub mod genre;
pub mod grid;
pub mod harmony;
pub mod inversion;
pub mod leak;
pub mod melody;
pub mod parts;
pub mod rhythm;
pub mod sound;
pub mod stats;
pub mod title;
pub mod transition;

pub use stats::{
    Brightness, ChordColors, Clashes, Climax, LINE_TRACKS, MELODY_TRACKS, MelodyStats, Nct,
    NctKind, OutKind, OutNote, analyze, bar_masks, brightness, chord_colors, chord_follow_tracks,
    chord_mono_outs, chromatic_rubs, clashes, climax, color_places, foreshadow_lead, kick_beats,
    mode_brightness, nct, rubs, scale_outs, sus_places,
};

use crate::fx::{FilterFx, FxSpec};
use crate::score::{
    Bus, Chord, ChordBars, ChordProg, Clip, Curve, Draft, Follow, Instrument, KeyChange, Master,
    Meter, MeterChange, NoteSeq, Osc, Placement, Pos, Root, Scale, Score, Section, SectionKind,
    TempoChange, Track,
};
use crate::synth::FilterMode;
pub use fingerprint::{Fingerprint, TOO_SIMILAR};
pub use genre::{
    Genre, GenreDef, GenreId, Group, find_genre, genre_errors, genre_label, genre_names, genres,
    genres_by_group, load_genres, parse_genre,
};
use melody::{BAR, Note, S16};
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
    /// 曲名に使わない単語と、なるべく避ける曲名 (どちらも小文字)。連続再生で直近の曲と同じ単語・同じ曲名が
    /// 続かないように [`endless`] が入れる
    pub avoid_words: Vec<String>,
    pub avoid_titles: Vec<String>,
    /// 前の曲 (DJ で重ねる相手)。あればテンポ・キー・イントロのコードを合わせる (docs/dj_engine.md の「曲の繋ぎ目の和声」)
    pub after: Option<After>,
    /// 明るさの設定 (-2 とても暗い 〜 2 とても明るい、None = おまかせ)。スケール・進行・借用和音・転調の選び方を
    /// 寄せる (docs/harmony.md 11 章)。おまかせでは従来と同じ乱数の使い方をするので、同じシードから同じ曲になる
    pub mood: Option<i8>,
}

/// 明るさの設定の名前 (GUI・CLI・表示用)。None はおまかせ
pub const MOODS: [(Option<i8>, &str, &str); 6] = [
    (None, "auto", "おまかせ"),
    (Some(-2), "very-dark", "とても暗い"),
    (Some(-1), "dark", "暗い"),
    (Some(0), "neutral", "中間"),
    (Some(1), "bright", "明るい"),
    (Some(2), "very-bright", "とても明るい"),
];

/// 明るさの設定の日本語名
pub fn mood_label(m: Option<i8>) -> &'static str {
    MOODS.iter().find(|x| x.0 == m).map_or("?", |x| x.2)
}

/// `--mood` の値: -2〜+2 (-2 = とても暗い、+2 = とても明るい。画面の表示と同じ)、名前 (very-dark / dark / neutral / bright / very-bright)、
/// auto (おまかせ)
pub fn parse_mood(v: &str) -> Result<Option<i8>, String> {
    let v = v.trim().to_ascii_lowercase().replace('_', "-");
    if let Ok(n) = v.parse::<i8>()
        && (-2..=2).contains(&n)
    {
        return Ok(Some(n));
    }
    let v = match v.as_str() {
        "mid" | "middle" | "normal" => "neutral",
        "verydark" => "very-dark",
        "verybright" => "very-bright",
        x => x,
    };
    MOODS.iter().find(|x| x.1 == v).map(|x| x.0).ok_or(format!(
        "--mood: '{v}' (-2〜+2、very-dark / dark / neutral / bright / very-bright、auto)"
    ))
}

/// 前の曲からこの曲への繋ぎの区分。DJ が作曲前に決める (`dj::Dj::next_link`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// 拍を重ねる (long_mix / filter_sweep)。ジャンルは前の曲のテンポの近くを範囲に含むもの ([`endless`])、
    /// テンポは前の曲から ±3 BPM 以内、キーは同じキーか近親調、イントロのコードを前の曲の終わりと半音でぶつかりにくくする
    Overlap,
    /// 前の曲の余韻が次の曲の頭に重なる (echo_out / reverb_out)。テンポ・キーとも自由 (余韻になる小節 ([`After::tail`]) は
    /// 次の曲のセットアップ (打楽器だけ) の上に乗るので、和声は合わせない)
    Tail,
    /// 切って繋ぐ (cut / scratch / roll)。テンポ・キーとも自由
    Clean,
}

/// 前の曲の終わりの情報。次の曲のテンポ・キー・イントロのコードを、繋ぎの区分 ([`Link`]) に応じて合わせる
/// (docs/dj_engine.md の「曲の繋ぎ目の和声」)
#[derive(Debug, Clone, PartialEq)]
pub struct After {
    /// 前の曲からこの曲への繋ぎの区分。[`After::of`] は [`Link::Overlap`] (従来どおり最も強く合わせる)
    pub link: Link,
    /// アウトロの直前の小節のコードの構成音 (エコーアウト / リバーブアウトで余韻になる小節。ビットマスク)
    pub tail: u16,
    /// 最後のテンポ
    pub bpm: f64,
    /// 前の曲のジャンル (重ねる繋ぎで次のジャンルを選ぶときに使う。登録簿の名前、別名は正規の名前に直す)
    pub genre: GenreId,
    /// 最後のキーの「相対長調の主音」のピッチクラス (短調系は主音 +3。dj の key_class と同じ)
    pub key_class: i32,
    /// 最後の 16 小節のコードの構成音 (絶対的なピッチクラスのビットマスク、小節ごと。足りなければ前を 0 で埋める)
    pub bars: Vec<u16>,
}

/// 作曲のまとまりか配線の譜面 (読んだ譜面は [`Draft::lift`] で戻す。下ろしの慣習の形でなければ先頭の項目だけ)
pub trait Song {
    fn draft(&self) -> std::borrow::Cow<'_, Draft>;
}

impl Song for Draft {
    fn draft(&self) -> std::borrow::Cow<'_, Draft> {
        std::borrow::Cow::Borrowed(self)
    }
}

impl Song for Score {
    fn draft(&self) -> std::borrow::Cow<'_, Draft> {
        std::borrow::Cow::Owned(Draft::lift(self).unwrap_or_else(|_| Draft {
            title: self.title.clone(),
            genre: self.genre,
            seed: self.seed,
            mood: self.mood,
            bars: self.bars,
            tempo: self.tempo.clone(),
            meter: self.meter.clone(),
            key: self.key.clone(),
            chords: self.chords.clone(),
            sections: self.sections.clone(),
            clips: self.clips.clone(),
            tracks: vec![],
            buses: vec![],
            oscs: vec![],
            master: Default::default(),
        }))
    }
}

impl After {
    pub fn of(s: &impl Song) -> After {
        let s = &*s.draft();
        let k = s.key.last().unwrap();
        let mut bars = bar_masks(s);
        // 最後のセクション (アウトロ) の終わりまで (その後ろの終わりの小節は次の曲と重ならない)
        let n = s
            .sections
            .last()
            .map_or(bars.len(), |x| (x.at + x.bars - 1) as usize)
            .min(bars.len());
        bars.truncate(n);
        bars = if n >= 16 {
            bars.split_off(n - 16)
        } else {
            let mut v = vec![0; 16 - n];
            v.extend(bars);
            v
        };
        // エコー / リバーブアウトはミックスアウト位置 (アウトロの頭) の 1 小節前の小節を余韻にする
        let tail = s
            .sections
            .iter()
            .rfind(|x| x.kind == SectionKind::Outro)
            .map_or(s.bars, |x| x.at - 1)
            .clamp(1, s.bars);
        let tail = bar_masks(s)[tail as usize - 1];
        After {
            link: Link::Overlap,
            tail,
            bpm: s.tempo.last().unwrap().bpm,
            genre: find_genre(s.genre.as_str()).map_or(s.genre, |d| d.id),
            key_class: (k.root.midi + class_offset(k.scale)).rem_euclid(12),
            bars,
        }
    }
}

/// キーの「相対長調の主音」の主音からの半音 ([`After::key_class`]・DJ のキーの比較)。3 度が短い旋法は +3
/// (短調・ドリア。ドリアは従来どおり平行短調と同じ扱い)、リディアは +7、フリギアは +8 (同じ音の長調の主音)
pub fn class_offset(scale: Scale) -> i32 {
    let iv = scale.intervals();
    match scale {
        Scale::Lydian => 7,
        Scale::Phrygian => 8,
        _ if iv.contains(&3) && !iv.contains(&4) => 3,
        _ => 0,
    }
}

/// ジャンルの系統 (編曲の骨組み)。`g.genre == Genre::X` で「その他」に落とさず、新しいジャンルは系統を 1 回選ぶ
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    /// 4 つ打ちのダンス系 (`dance_section` の編曲、`form::dance` の構成)
    Dance,
    /// ユーロビート (A / B / サビの構成、キメ、必ずの転調)
    Euro,
    /// チップチューン (主題 A / B、`chip_section` の編曲)
    Chip,
}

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

/// ジャンルが違えば同じシードでも別の曲になるよう、乱数の種にジャンルを混ぜる
pub fn mixed_seed(genre: &'static GenreDef, seed: u64) -> u64 {
    seed ^ genre.seed_salt.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

pub fn plan_for(genre: &'static GenreDef, seed: u64, opts: &Options) -> Plan {
    let mut plan = plan(genre, mixed_seed(genre, seed), opts);
    plan.seed = seed;
    plan
}

/// 1 曲生成する (ジャンルは組み込みの `Genre` か登録簿の項目)。同じ (genre, seed, opts) からは常に同じ譜面になる。
/// 返すのは配線の譜面 ([`generate_draft`] のまとまりを下ろしたもの)
pub fn generate(genre: impl Into<&'static GenreDef>, seed: u64, opts: &Options) -> Score {
    lower(&generate_draft(genre, seed, opts))
}

/// 作曲したまとまりを配線の譜面に下ろす (作曲のまとまりは必ず下ろせる)
fn lower(d: &Draft) -> Score {
    d.lower().expect("作曲したまとまりは配線に下ろせる")
}

/// 1 曲生成して、配線に下ろす前の作曲のまとまりを返す (作曲の検査・ダイジェスト用。docs/node_graph.md 8.1)
pub fn generate_draft(genre: impl Into<&'static GenreDef>, seed: u64, opts: &Options) -> Draft {
    let genre: &'static GenreDef = genre.into();
    let mixed = mixed_seed(genre, seed);
    let mut plan = plan_for(genre, seed, opts);
    // 型違い (`GenreDef::variant`) を選んだ曲は、その定義の手続きを使う
    let genre = plan.genre;
    let harm = Harm::new(plan.scale, &plan.chords);
    // メロディを先に作り、ドロップの最高音の小節に編曲の山 (レイヤー・クラッシュ・フィル) を合わせる
    let mut mel = compose_melody(&plan, &harm, &mut Rng::new(mixed, "melody"));
    plan.climbed = climb_last_drop(&plan, &harm, &mut mel);
    lift_last_drop(&plan, &harm, &mut mel);
    // 場所で決めた sus の間にメロディが 3 度を鳴らすなら、その sus をやめる (作り直した和声で頂点の sus を選ぶ)
    let harm = if unsus_clashes(&mut plan, &harm, &mel) {
        Harm::new(plan.scale, &plan.chords)
    } else {
        harm
    };
    // 頂点の音を sus の音にしてから解決し、その前の小節に緊張する減七を置く (コードを変えるので和声を作り直す)
    climax_colors(&mut plan, &harm, &mut mel);
    let harm = Harm::new(plan.scale, &plan.chords);
    // ビルドのロールはコードトーンだけで作ってあり、同じ音の反復を崩さないよう仕上げを掛けない
    for (name, mt) in mel.tracks.iter_mut() {
        if !ROLL_TRACKS.iter().any(|r| r.0 == *name) {
            melody::tidy(&harm, &mut mt.notes);
        }
    }
    // ロールは作曲時の直前 2 小節の主旋律から作るが、仕上げで転調の準備の遠いコードの上の音が消えると元が無くなる
    // (一時転調から戻るビルドの前)。元が残っていないビルドのロールは外す (`build_roll_after_away_return`)
    for &(rt, src) in &ROLL_TRACKS {
        for s in plan.secs.iter().filter(|s| s.part == Part::Build) {
            let (t, e) = (s.t(), s.t() + s.bars as i32 * BAR);
            let left = mel.tracks.get(src).is_some_and(|mt| {
                mt.notes
                    .iter()
                    .any(|n| n.role != melody::Role::Pickup && (t - 2 * BAR..t).contains(&n.start))
            });
            if !left && let Some(mt) = mel.tracks.get_mut(rt) {
                mt.notes.retain(|n| !(t..e).contains(&n.start));
            }
        }
    }
    // ベースが跳ぶところを転回形で順次進行にする (コードの構成音は変えないのでメロディはそのまま)
    plan.inversions = inversion::apply(&mut plan, &mel, &mut Rng::new(mixed, "inversion"));
    // ルート位置のベースも直前のベース音に近いオクターブへ (docs/harmony.md 12.6)
    plan.bass_oct = inversion::bass_line(&plan)
        .iter()
        .map(|v| v.iter().map(|x| x.1).collect())
        .collect();
    plan.peaks = peaks(&plan, &mel);
    plan.melody = backing::melody(&mel);
    let mut b = Builder::new(plan.kime, plan.secs.iter().map(|s| s.at).collect());
    arrange(&mut b, &plan, &mut Rng::new(mixed, "arrange"));
    if let Some(f) = genre.hooks.arranged {
        f(&mut b, &plan);
    }
    // バッキングのリズムの型・鳴らし方・メロディとの関係 (ジャンルの `backing`。無ければ何もしない)
    backing::apply(&mut b, &plan);
    layer_low(&mut b, &plan);
    peak_tensions(&plan, &harm, &mut mel);
    fold_euro(&plan, &mut mel);
    harmonize(&b, &plan, &harm, &mut mel);
    chop_euro(&plan, &harm, &mut mel);
    spread_euro(&plan, &harm, &mut mel);
    underpin(&plan, &harm, &mut mel);
    emit_melody(&mut b, &plan, &harm, mel);
    layer_copies(&mut b, &plan);
    transition::orch_fills(&mut b, &plan);
    transition::space(&mut b, &plan);
    // 雛形の `plays` に無い役を抜く (雛形のジャンルだけ)
    form::apply_plays(&mut b, &plan);
    sound::instruments(&mut b, &plan);
    sound::live_drums(&mut b, &plan);
    sound::vary::apply(&mut b, &plan);
    // エフェクトのチェーンの型 (役割ごとの専用の乱数)。値の揺らぎの後に掛けて、型で替えない段の値 (揺らぎ込み) を今のまま保つ
    sound::chains::apply(&mut b, &plan);
    // リリースカットピアノ (リリースの揺らぎ・チェーンの型で上書きされないよう後に)
    sound::cut::apply(&mut b, &plan);
    sound::stereo(&mut b, &plan);
    sound::balance(&mut b, &plan);
    sound::groove(&mut b, &plan);
    // 区切りのフィルの型 (専用の乱数。音作りの後に掛けて、ほかの抽選とトラックの並びを変えない)
    fills::vary(&mut b, &plan);
    form::gaps(&mut b, &plan);
    // ダブステップのドロップのベースを主役にする場面など (ギャップの入力ゲインの後。`Hooks::mixed`)
    if let Some(f) = genre.hooks.mixed {
        f(&mut b, &plan);
    }
    // 強弱とフィルタの動き (音符は変えない。乱数は専用の系列)
    sound::expression::apply(&mut b, &plan);
    // ステップ型 LFO (使う曲・パートは専用の乱数。ドロップと後半のビルドだけ)
    sound::step::song(&mut b, &plan);
    // 3 連のセクションの音を 3 連の格子へ (全トラック。編曲・強弱の後)
    grid::apply(&mut b, &plan);
    for (track, over) in YIELDS {
        b.yield_to(track, over);
    }
    let mut score = b.finish(&plan);
    if let Some(f) = genre.hooks.finish {
        f(&mut score, &plan);
    }
    transition::throws(&mut score, &plan);
    // 残響の共有 (トラックのリバーブ・ディレイを 3 系統のバスへの送りに。ジャンルの `SoundDef::share`)
    sound::space::apply(&mut score, &plan);
    backing::turn_arps(&mut score, seed);
    scale_safe_arps(&mut score);
    quiet_pulse2_rubs(&mut score);
    score.mood = Some(crate::score::MoodInfo {
        setting: opts.mood,
        brightness: (brightness(&score).score * 100.0).round() / 100.0,
    });
    // 曲名は曲の性質 (明暗・勢い) が決まってから付ける。乱数は曲名専用なので曲の中身は変わらない
    if opts.title.is_none() {
        score.title = title::make(&score, genre, &opts.avoid_words, &opts.avoid_titles);
    }
    score
}

/// 同じトラックで重ねて鳴らす clip (トラック, 上に重ねる clip の名前の頭)。同じ時刻の下の音は休ませる ([`Builder::yield_to`])
const YIELDS: [(&str, &str); 3] = [
    // スネアのフィルと 4 拍目のバックビート
    ("snare", "fill"),
    // ブレイクビーツのフィルとゴースト
    ("brk", "fill"),
    // ドロップのリフをなぞるサブのアウフタクトと、手前のベース (future-house)
    ("bass", "hook"),
];

/// 旋律のように聞こえる単音の伴奏 (アルペジオ `arp` と、その音を写すピチカート `pizz`) は、dim / sus 以外の
/// 非ダイアトニックなコードの上でスケール外の構成音を鳴らさない (`follow: chord_scale`。近くのスケール内の構成音に
/// 置き換える。docs/melody.md 6.8)。和音として同時に鳴らす clip (コードのヒット・キメ) は借用和音の色を残すので
/// `follow: chord` のまま
fn scale_safe_arps(score: &mut Draft) {
    let clips = &score.clips;
    let mono = |name: &str| {
        clips[name].notes.as_ref().is_some_and(|n| {
            n.0.iter().all(
                |t| !matches!(t, crate::score::Token::Note { pitches, .. } if pitches.len() > 1),
            )
        })
    };
    for t in score
        .tracks
        .iter_mut()
        .filter(|t| t.name == "arp" || t.name == "pizz")
    {
        for p in &mut t.clips {
            if p.param.is_none() && p.follow == Follow::Chord && mono(&p.clip) {
                p.follow = Follow::ChordScale;
            }
        }
    }
}

/// チップチューンの Pulse2 (主旋律の 3 度下・遅れのエコーのコピー) が、彩りの和音 (dim / sus 以外の非ダイアトニック)
/// の上の強拍か 1 拍以上の音で構成音と半音でぶつかる箇所 ([`chromatic_rubs`]) だけ休ませる。該当する配置だけ
/// clip を複製して (`<名前>_q<番号>`)、その音 (とタイで続く音) を休符にする (docs/melody.md 6.8)
fn quiet_pulse2_rubs(score: &mut Draft) {
    use crate::score::Token;
    let rubs: Vec<f64> = chromatic_rubs(score)
        .into_iter()
        .filter(|r| r.0 == "pulse2")
        .map(|r| r.1)
        .collect();
    let Some(ti) = score.tracks.iter().position(|t| t.name == "pulse2") else {
        return;
    };
    let mut n = 0;
    for pi in 0..score.tracks[ti].clips.len() {
        let p = score.tracks[ti].clips[pi].clone();
        let clip = &score.clips[&p.clip];
        let (Some(seq), None) = (&clip.notes, &p.param) else {
            continue;
        };
        let mut hit = std::collections::BTreeSet::new();
        for k in 0..p.loops {
            let mut b = beat_of(p.at) + k as f64 * clip.body_len() - clip.pickup;
            let mut tied = false;
            for (i, t) in seq.0.iter().enumerate() {
                match t {
                    Token::Rest { dur } => {
                        b += dur;
                        tied = false;
                    }
                    Token::Note { dur, tie, .. } => {
                        let rub = rubs.iter().any(|&r| (r - b).abs() < 1e-6);
                        if rub || tied {
                            hit.insert(i);
                        }
                        tied = (rub || tied) && *tie;
                        b += dur;
                    }
                    Token::Bar => {}
                }
            }
        }
        if hit.is_empty() {
            continue;
        }
        let mut c = clip.clone();
        if let Some(seq) = &mut c.notes {
            for &i in &hit {
                if let Token::Note { dur, .. } = seq.0[i] {
                    seq.0[i] = Token::Rest { dur };
                }
            }
        }
        let name = loop {
            n += 1;
            let name = format!("{}_q{n}", p.clip);
            if !score.clips.contains_key(&name) {
                break name;
            }
        };
        score.clips.insert(name.clone(), c);
        score.tracks[ti].clips[pi].clip = name;
    }
}

// ---------------------------------------------------------------------------
// 乱数 (SplitMix64)
// ---------------------------------------------------------------------------

/// 小さな決定的 PRNG。用途 (ラベル) ごとに独立した系列を作り、あるパートの生成手順を
/// 変えても他のパートの結果が変わらないようにする。
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64, label: &str) -> Rng {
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
    pub fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn chance(&mut self, p: f64) -> bool {
        self.f() < p
    }
    /// [0, n)
    pub fn below(&mut self, n: usize) -> usize {
        ((self.f() * n as f64) as usize).min(n.saturating_sub(1))
    }
    /// [lo, hi]
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.below((hi - lo + 1) as usize) as i32
    }
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
    /// 候補が 1 つなら乱数を引かずにそれ、2 つ以上なら 1 つ選ぶ
    pub fn pick_or_only<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        if xs.len() == 1 { &xs[0] } else { self.pick(xs) }
    }
    pub fn weighted<'a, T>(&mut self, xs: &'a [(T, f64)]) -> &'a T {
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
/// 範囲がかかるジャンルへは重ねて繋げる ([`next_genre`])。3 BPM は 120 BPM で 2.5% (43 セント) で、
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
/// 大きく変えられるので、ジャンル本来のテンポにした。テンポ域が離れたジャンルの間は重ねない繋ぎになる ([`next_genre`])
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
    title: String,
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
    sus_left: usize,
    /// 転回形にした (小節, コード) (docs/harmony.md 12 章。集計用)
    #[cfg_attr(not(test), allow(dead_code))]
    inversions: Vec<(u32, String)>,
    /// 小節ごと・コードごとのルート位置のベースのオクターブ (譜面のコードのオクターブ記号。`inversion::bass_line`)
    bass_oct: Vec<Vec<i32>>,
    /// メロディ用トラックのオクターブ
    pub lead_oct: i32,
    pub kit: Kit,
    /// ドロップ (開始小節) ごとのメロディの最高音の小節
    pub peaks: BTreeMap<u32, u32>,
    /// 主旋律の音の (頭, 終わり) (曲頭からの拍。バッキングのキメ・合いの手・食いの判定用。編曲の直前に載せる)
    pub melody: Vec<(f64, f64)>,
    /// 最後のドロップで主題を崩して上がったか ([`climb_last_drop`])
    climbed: bool,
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
    setup_avoid: [u16; 8],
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
    fn chord_text(&self, i: usize) -> String {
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
    fn bass_oct_at(&self, i: usize, k: usize) -> i32 {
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

fn plan(genre: &'static GenreDef, seed: u64, opts: &Options) -> Plan {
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
        climbed: false,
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
fn respell(scale: Scale, step: i32, acc: i32, semis: i32) -> (i32, i32) {
    let target = scale.semis(step) + acc + semis;
    (step - 4..=step + 4)
        .map(|k| (k, target - scale.semis(k)))
        .min_by_key(|&(_, d)| (d.abs(), d < 0))
        .unwrap()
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

pub struct ChordInfo {
    /// 構成音のピッチクラス (主音 = 0) のビット集合
    mask: u16,
    /// スケール段ごとの臨時記号 (dim / sus のコードがスケール外の音を含むときだけ。ほかのコードでは 0)
    alt: [i32; 7],
    /// dim / sus 以外で、スケール外の構成音を持つコード (借用和音・セカンダリードミナント・短調の V・転調の準備)
    color: bool,
    /// ルートの半音 (主音基準) と構成音 (ルートからの半音)
    pub root: i32,
    pub tones: Vec<i32>,
}

pub struct Harm {
    pub scale: Scale,
    chords: Vec<ChordInfo>,
    /// 16 分ごとのコード番号 (引くときは時刻 ([`S16`] の単位) を 16 分に切り捨てる)
    at: Vec<usize>,
}

impl Harm {
    pub fn new(scale: Scale, bars: &[String]) -> Harm {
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
            for s in 0..16 {
                at.push(base + s * cs.len() / 16);
            }
        }
        Harm { scale, chords, at }
    }

    pub fn chord(&self, t: i32) -> &ChordInfo {
        &self.chords[self.chord_id(t)]
    }

    /// その時点のコードの番号 (コードの変わり目の判定用)
    pub fn chord_id(&self, t: i32) -> usize {
        self.at[((t.max(0) / S16) as usize).min(self.at.len() - 1)]
    }

    pub fn pc(&self, t: i32, step: i32) -> i32 {
        (self.scale.semis(step) + self.alt(t, step)).rem_euclid(12)
    }

    /// その時点のコードに合わせたスケール段の臨時記号
    pub fn alt(&self, t: i32, step: i32) -> i32 {
        self.chord(t).alt[step.rem_euclid(7) as usize]
    }

    pub fn is_ct(&self, t: i32, step: i32) -> bool {
        self.chord(t).mask >> self.pc(t, step) & 1 == 1
    }

    /// その時点のコードが dim / sus 以外でスケール外の構成音を持つか ([`ChordInfo::color`])
    pub fn color(&self, t: i32) -> bool {
        self.chord(t).color
    }

    /// その段の音がコードトーンと半音 (短 2 度・長 7 度) でぶつかるか
    pub fn rubs(&self, t: i32, step: i32) -> bool {
        let m = self.chord(t).mask;
        let pc = self.pc(t, step);
        [1, 11]
            .iter()
            .any(|d| m >> (pc + d).rem_euclid(12) & 1 == 1)
    }

    /// その段の音の、そのときのコードの根音からの半音 (0〜11)
    pub fn rel(&self, t: i32, step: i32) -> i32 {
        (self.pc(t, step) - self.chord(t).root).rem_euclid(12)
    }

    /// コードトーンなら何番目の構成音か (0 = 根音, 1 = 3 度, 2 = 5 度, 3 = 7 度 ...)
    pub fn tone_index(&self, t: i32, step: i32) -> Option<usize> {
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
    // メロディはスケールの音だけで作る。スケール外の構成音を使ってよいのは、明確に dim / sus のコードの間だけ
    // (docs/melody.md 6.6)。借用和音・セカンダリードミナント・短調の V・転調の準備の上では臨時記号を付けず、
    // スケール外の構成音は「コードトーンでない音」になる (メロディはスケール内の構成音と経過音で動く)
    let tones = &rc.tones[..rc.len];
    let spice = (tones.contains(&3) && tones.contains(&6))
        || tones == [0, 2, 7]
        || tones == [0, 5, 7]
        || tones == [0, 5, 7, 10];
    for (i, &t) in tones.iter().enumerate() {
        let pc = (root + t).rem_euclid(12);
        mask |= 1 << pc;
        if spice && !in_scale(pc) {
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
        color: !spice && tones.iter().any(|&t| !in_scale((root + t).rem_euclid(12))),
        root: root.rem_euclid(12),
        tones: tones.to_vec(),
    }
}

// ---------------------------------------------------------------------------
// メロディの割り当て
// ---------------------------------------------------------------------------

/// トラック 1 本分のメロディ: 音 (絶対位置) と clip に切り出す区間 (開始, 長さ, 素材名, オクターブ)
#[derive(Default)]
pub struct MelTrack {
    pub notes: Vec<Note>,
    units: Vec<(i32, i32, &'static str, i32)>,
}

pub struct Mel {
    pub tracks: BTreeMap<&'static str, MelTrack>,
    kime: Option<u32>,
    /// 素材ごとに選んだメロディの動きの型 (選んだ順。計測用)
    #[allow(dead_code)]
    pub motions: Vec<melody::Motion>,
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

/// ユーロビートの上げる転調の前のキメの小節 (準備の和音が鳴る。docs/genres/eurobeat.md 8.8) に、サビの最初の音 (今の
/// アウフタクトがあればその最初の音) へ 8 分で順に上がるアウフタクトを足す。3 拍前 (アウフタクトの長さの上限) から埋める。
/// アウフタクトなので、高さは新しいキーに書き直され、準備の和音の構成音に寄せられる (`emit_melody`)
fn euro_lift_run(line: &[Note]) -> Vec<Note> {
    let Some(first) = line.iter().min_by_key(|n| n.start) else {
        return line.to_vec();
    };
    let (from, to) = (-12 * S16, first.start.min(0));
    let n = (to - from) / (2 * S16);
    (0..n)
        .map(|k| Note {
            start: from + k * 2 * S16,
            len: 2 * S16,
            step: first.step - (n - k),
            acc: 0,
            role: melody::Role::Pickup,
            ..*first
        })
        .chain(line.iter().copied())
        .collect()
}

/// ユーロビートの 1 オクターブ上げた A メロ・サビの最高音 (C7。全ジャンルの旋律の音域の上限 `melody_quality` と同じ)
const EURO_CEIL: i32 = 96;
/// ユーロビートのサビを 1 オクターブ上げる曲の、上げた後のサビの中央値の上限 (E6。上げると G6 より上が 3〜4 割になる曲は上げない)
const EURO_MID: i32 = 88;

pub fn compose_melody(p: &Plan, h: &Harm, rng: &mut Rng) -> Mel {
    use melody::*;
    let mut mel = Mel {
        tracks: BTreeMap::new(),
        kime: p.kime,
        motions: vec![],
    };
    let first = |part: Part| p.secs.iter().find(|s| s.part == part);
    let oct = p.lead_oct;
    // メロディの動きの型 (docs/melody.md 6.16) は専用の乱数で選び、主の乱数 (melody) の系列を変えない
    let mut mr = Rng::new(mixed_seed(p.genre, p.seed), "melody-motion");
    match p.genre.family {
        Family::Dance => {
            let th = p.genre.theme;
            let st = &th.style.with_motion(&mut mr);
            mel.motions.push(st.motion);
            let house = p.genre.arrange.house;
            let drop = first(Drop).unwrap();
            let (hook, base) = theme(rng, st, h, drop.t(), (th.mid, th.end), &th);
            let unit = st.bars * BAR;
            // 鍵盤 (ピアノ / pluck) の音: ハウスはリードがピアノなので lead に入れる
            let keys = if house { "lead" } else { "keys" };
            // 歌もの型の A メロ (ヴァース): 主題と同じ語法の 8 小節を半終止で B メロへ渡す (乱数は専用の系列)
            let song = p.genre.form.shape == form::Shape::Song;
            let amelo = first(Verse).filter(|_| song).map(|s| {
                let mut r = Rng::new(p.seed, "amelo");
                let form = pick_form(&mut r, st);
                let (mut v, _) = phrase(&mut r, st, h, s.t(), 8, form, None, CAD_HALF, None);
                if let Some(pl) = plan_pickup(&mut r, st, false) {
                    pickups(st, h, &mut v, s.t(), 8, &pl);
                }
                // 仕上げ (`tidy`) で隣の音へ寄せて連打が 1 つ延びても上限に収まるよう、1 つ短く切る
                let short = Style {
                    max_run: st.max_run.saturating_sub(1).max(1),
                    ..*st
                };
                limit_runs(&short, h, &mut v);
                melody::start(&r, h, &mut v, s.t(), form, &th);
                shift(&v, -s.t(), 0)
            });
            // 2 回目以降のドロップの変奏 (docs/melody_issues_plan.md M5)。フェイクドロップは数えず、変えない。
            // 最後のドロップで登る曲は、登る 8 小節を変えない
            let mut dv = Rng::new(mixed_seed(p.genre, p.seed), "melody-drop-vary");
            let last_drop = p
                .secs
                .iter()
                .rfind(|s| s.kind() == SectionKind::Drop)
                .map(|s| s.at);
            let mut drops = 0;
            for s in &p.secs {
                match s.part {
                    Drop => {
                        let fake = s.var == form::Var::Fake;
                        let line = if drops > 0 && !fake && !th.drop_vary.is_empty() {
                            let end = s.t() + s.bars as i32 * BAR;
                            let upto = if Some(s.at) == last_drop && climbs(p) {
                                end - 8 * BAR
                            } else {
                                end
                            };
                            let v = vary_drop(
                                &mut dv,
                                st,
                                h,
                                &shift(&hook, s.t(), 0),
                                s.t(),
                                upto,
                                th.drop_vary,
                            );
                            shift(&v, -s.t(), 0)
                        } else {
                            hook.clone()
                        };
                        drops += !fake as usize;
                        mel.add("lead", "hook", &line, s.t(), s.bars, unit, oct)
                    }
                    Verse if song => {
                        if let Some(v) = &amelo {
                            mel.add("vox", "amelo", v, s.t(), s.bars, 2 * BAR, oct);
                        }
                    }
                    // 落ちサビ: 主題をそのまま鍵盤で (ハウスはリードがピアノ)
                    Quiet => mel.add(keys, "hook", &hook, s.t(), s.bars, unit, oct),
                    // ブリッジ (C メロ): ビルドと同じ控えめなロングトーンで次のドロップの最初の音へ上がる
                    Bridge => {
                        let v =
                            pre_chorus(rng, st, h, s.t(), s.bars as i32, first_step(&hook), true);
                        mel.add(
                            "vox",
                            "cmelo",
                            &shift(&v, -s.t(), 0),
                            s.t(),
                            s.bars,
                            2 * BAR,
                            oct,
                        );
                    }
                    // ブレイク: 主題を倍の音価で (リズム拡大, docs 2.6-8)
                    Break => {
                        let mut v = augment(&hook, 2, 0, s.t(), s.bars as i32 * BAR);
                        refit_line(rng, st, h, &mut v);
                        if let Some(pl) = plan_pickup(rng, st, false) {
                            pickups(st, h, &mut v, s.t(), s.bars as i32, &pl);
                        }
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
                    // big room のヴァースはハーフタイムで主題を予告 (docs 3.6)
                    Verse if p.genre.arrange.verse_tease == Tease::HalfTime => {
                        let mut v = augment(&hook, 2, 0, s.t(), s.bars as i32 * BAR);
                        refit_line(rng, st, h, &mut v);
                        if let Some(pl) = plan_pickup(rng, st, false) {
                            pickups(st, h, &mut v, s.t(), s.bars as i32, &pl);
                        }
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
                    // イントロ後半の予告 / アウトロ前半のモチーフ (主題の断片)。乱数は別系列にして、
                    // 他のセクションのメロディを変えない
                    Intro | Outro
                        if (s.part == Intro && p.intro == ending::IntroKind::Teaser)
                            || (s.part == Outro && p.outro == ending::OutroKind::Motif) =>
                    {
                        let half = s.bars / 2;
                        let at = s.t()
                            + if s.part == Intro {
                                half as i32 * BAR
                            } else {
                                0
                            };
                        let mut r = Rng::new(p.seed, "ending-melody");
                        let v = tease(&mut r, st, h, &base, BAR, at, half as i32);
                        let track = if s.part == Outro { "lead" } else { keys };
                        mel.add(track, "tease", &shift(&v, -at, 0), at, half, 2 * BAR, oct);
                    }
                    // ビルド (A メロ相当とドロップの間の B メロ相当): スネアロール・ライザーと共存する控えめなロングトーンで、
                    // ドロップの最初の音の手前まで上がる。音色はリードと別の歌メロ風 (vox)
                    Build => {
                        let v =
                            pre_chorus(rng, st, h, s.t(), s.bars as i32, first_step(&hook), true);
                        mel.add(
                            "vox",
                            "rise",
                            &shift(&v, -s.t(), 0),
                            s.t(),
                            s.bars,
                            2 * BAR,
                            oct,
                        );
                        // 直前のセクションに主旋律 (lead / keys) があれば、その断片をスネアロールのように詰めながら
                        // 鳴らし続けてドロップへ繋ぐ (docs/melody.md 6.9)。clip は 8 小節ごと (強さはビルドの位置で決める)
                        // テクノはビルドをスタブのフィルタとロールで溜める様式で、主旋律 (短いモチーフ) を持ち込まない。
                        // ダブステップ (メロディック寄り) もビルドはパッド・ボーカルとスネアで溜め、ドロップで主旋律を出す
                        // (リードの付点 8 分のディレイとホールが、詰めたロールの後のギャップを埋めて「間」が消える)
                        let Some(prev) = p.secs.iter().rfind(|x| x.end() == s.at) else {
                            continue;
                        };
                        // 歌もの型の B メロはロールが無いので、主旋律を詰めない
                        if !p.genre.arrange.build_lead || s.bmelo(p.genre) {
                            continue;
                        }
                        let pe = prev.t() + prev.bars as i32 * BAR;
                        let tail = |t: &str| {
                            mel.tracks.get(t).map_or(0, |mt| {
                                mt.notes
                                    .iter()
                                    .filter(|n| n.role != Role::Pickup)
                                    .filter(|n| (pe - 2 * BAR..pe).contains(&n.start))
                                    .count()
                            })
                        };
                        let Some(&(rt, src)) = ROLL_TRACKS
                            .iter()
                            .filter(|r| tail(r.1) > 0)
                            .max_by_key(|r| tail(r.1))
                        else {
                            continue;
                        };
                        let v = build_roll(h, &mel.tracks[src].notes, pe, s.t(), s.bars as i32);
                        // clip は 8 小節ごと。4 小節のビルド (雛形の宣言。docs/form_per_genre.md 9 章) は 4 小節の clip
                        // (8 小節の単位のままだと単位が 0 個で鳴らない)
                        mel.add(
                            rt,
                            ROLL_MATERIAL,
                            &shift(&v, -s.t(), 0),
                            s.t(),
                            s.bars,
                            s.bars.min(8) as i32 * BAR,
                            oct,
                        );
                    }
                    // トランスのヴァース後半: 主題の断片で予告 (docs 2.2)
                    Verse if p.genre.arrange.verse_tease == Tease::Fragment => {
                        let half = s.bars / 2;
                        let at = s.t() + half as i32 * BAR;
                        let v = tease(rng, st, h, &base, BAR, at, half as i32);
                        mel.add("keys", "tease", &shift(&v, -at, 0), at, half, 2 * BAR, oct);
                    }
                    // 長いヴァースの後半 16 小節: 主題の頭の 1 小節を 4 小節ごとに (乱数は別系列)。clip は 4 小節ごとの頭から 3 小節
                    // (4 小節の格子の 1 小節前で抜ける形)。鳴る小節がセクションの半分未満なので、主旋律の出ている間の伴奏の下げ
                    // (`sound::balance`) は掛からない
                    Verse if p.genre.arrange.verse_tease == Tease::Long && s.bars >= 32 => {
                        let mut r = Rng::new(p.seed, "verse-tease");
                        for k in 0..4 {
                            let at = s.t() + (s.bars - 16 + 4 * k) as i32 * BAR;
                            let v = tease(&mut r, st, h, &base, BAR, at, 1);
                            mel.add("keys", VERSE_TEASE, &shift(&v, -at, 0), at, 3, 3 * BAR, oct);
                        }
                    }
                    _ => {}
                }
            }
        }
        Family::Euro => {
            // 動きの型はリフ・A メロ・サビで別々に選ぶ。サビが主題 (`theme`)、リフ・A/B メロはユーロビートの素材
            use melody::{EURO_A, EURO_B, EURO_RIFF};
            let th = p.genre.theme;
            let riff_st = EURO_RIFF.with_motion(&mut mr);
            let a_st = EURO_A.with_motion(&mut mr);
            let sabi_st = th.style.with_motion(&mut mr);
            mel.motions
                .extend([riff_st.motion, a_st.motion, sabi_st.motion]);
            let riff_sec = first(Riff).unwrap();
            let form = pick_form(rng, &riff_st);
            let (riff, _) = phrase(
                rng,
                &riff_st,
                h,
                riff_sec.t(),
                8,
                form,
                None,
                CAD_TONIC,
                None,
            );
            let mut riff = riff;
            if let Some(pl) = plan_pickup(rng, &riff_st, false) {
                pickups(&riff_st, h, &mut riff, riff_sec.t(), 8, &pl);
            }
            let riff = shift(&riff, -riff_sec.t(), 0);
            let a_sec = first(AMelo).unwrap();
            let form = pick_form(rng, &a_st);
            let (mut amelo, _) = phrase(rng, &a_st, h, a_sec.t(), 8, form, None, CAD_HALF, None);
            if let Some(pl) = plan_pickup(rng, &a_st, false) {
                pickups(&a_st, h, &mut amelo, a_sec.t(), 8, &pl);
            }
            melody::start(rng, h, &mut amelo, a_sec.t(), form, &th);
            let amelo = shift(&amelo, -a_sec.t(), 0);
            let sabi_sec = first(Drop).unwrap();
            let (sabi, _) = theme(rng, &sabi_st, h, sabi_sec.t(), (th.mid, th.end), &th);
            // B メロ: A メロ (動きがある) とサビ (フック) の間で落ち着かせてから持ち上げる、音数の少ない上行
            let b_sec = first(BMelo).unwrap();
            let bmelo = pre_chorus(rng, &EURO_B, h, b_sec.t(), 8, first_step(&sabi), false);
            let bmelo = shift(&bmelo, -b_sec.t(), 0);
            // A メロとサビは 1 オクターブ上 (docs/genres/eurobeat.md 8.8。低くて地味だった)。上げたサビの中央値が `EURO_MID` を
            // 超える曲 (もとから高いキー) はどちらも上げない。上げると C7 (`EURO_CEIL`) を超える音 (サビの山の数音) だけ
            // 1 オクターブ下へ折り返す。高さは区間のうち最も高いキー (上げる転調の後) で見る
            let key = |part: Part| {
                p.secs
                    .iter()
                    .filter(|s| s.part == part)
                    .map(|s| {
                        p.root
                            + p.mods
                                .iter()
                                .filter(|m| m.bar <= s.at)
                                .map(|m| m.semis)
                                .sum::<i32>()
                    })
                    .max()
                    .unwrap_or(p.root)
            };
            let pitch =
                |n: &Note, part: Part, o: i32| key(part) + 12 * o + h.scale.semis(n.step) + n.acc;
            let mut sv: Vec<i32> = sabi.iter().map(|n| pitch(n, Drop, oct + 1)).collect();
            sv.sort();
            let up = oct + sv.get(sv.len() / 2).is_some_and(|&m| m <= EURO_MID) as i32;
            let fold = |line: &[Note], part: Part| -> Vec<Note> {
                let deg = h.scale.intervals().len() as i32;
                line.iter()
                    .map(|n| Note {
                        step: n.step - deg * (pitch(n, part, up) > EURO_CEIL) as i32,
                        ..*n
                    })
                    .collect()
            };
            let (amelo_up, sabi_up) = (fold(&amelo, AMelo), fold(&sabi, Drop));
            for s in &p.secs {
                match s.part {
                    Riff => mel.add("lead", "riff", &riff, s.t(), s.bars, BAR, oct),
                    AMelo => mel.add("vox", "amelo", &amelo_up, s.t(), s.bars, 2 * BAR, up),
                    BMelo => mel.add("vox", "bmelo", &bmelo, s.t(), s.bars, 2 * BAR, oct),
                    Drop => {
                        // 上げる転調の前のキメの小節 (準備の和音) は、サビの最初の音へ駆け上がって繋ぐ
                        let lift = p.kime == Some(s.at - 1)
                            && p.mods
                                .iter()
                                .any(|m| m.bar == s.at && m.kind == harmony::ModKind::Lift);
                        let line = if lift {
                            euro_lift_run(&sabi_up)
                        } else {
                            sabi_up.clone()
                        };
                        mel.add("lead", "sabi", &line, s.t(), s.bars, 2 * BAR, up)
                    }
                    // 落ちサビ: サビを鍵盤で
                    Quiet => mel.add("keys", "sabi", &sabi, s.t(), s.bars, 2 * BAR, oct),
                    // C メロ: B メロと同じ作りで、別の進行の上をサビの最初の音へ上がる
                    Bridge => {
                        let v = pre_chorus(
                            rng,
                            &EURO_B,
                            h,
                            s.t(),
                            s.bars as i32,
                            first_step(&sabi),
                            false,
                        );
                        mel.add(
                            "vox",
                            "cmelo",
                            &shift(&v, -s.t(), 0),
                            s.t(),
                            s.bars,
                            2 * BAR,
                            oct,
                        );
                    }
                    Outro => mel.add("lead", "riff", &riff, s.t(), 4, BAR, oct),
                    _ => {}
                }
            }
        }
        Family::Chip => {
            // 動きの型は主題 A と B で別々に選ぶ。B も A と同じ語法で、ループの頭 (A) へ戻るよう半終止で終える
            let th = p.genre.theme;
            let chip_a = th.style.with_motion(&mut mr);
            let chip_b = th.style.with_motion(&mut mr);
            mel.motions.extend([chip_a.motion, chip_b.motion]);
            let a_sec = first(ThemeA).unwrap();
            let (a, _) = theme(rng, &chip_a, h, a_sec.t(), (th.mid, th.end), &th);
            let b_sec = first(ThemeB).unwrap();
            let (b, _) = theme(rng, &chip_b, h, b_sec.t(), (CAD_HALF, CAD_HALF), &th);
            for s in &p.secs {
                // 2 周目は 1 オクターブ上 (docs 5.2 A')。B' も上げて、A' から B' のアウフタクトで
                // 2 オクターブ近く落ちないようにする。高くなりすぎるキーでは上げない
                let up = s.idx > 0 && p.root + 12 * oct <= 66;
                let o = oct + up as i32;
                match s.part {
                    ThemeA => mel.add("lead", "a", &a, s.t(), s.bars, 2 * BAR, o),
                    ThemeB => mel.add("lead", "b", &b, s.t(), s.bars, 2 * BAR, o),
                    // ブリッジ (主題 B と主題 A の再現の間): 再現の頭の音へ上がるシンプルな線。高さは再現に合わせる
                    Bridge => {
                        let o = oct + (p.root + 12 * oct <= 66) as i32;
                        let v = pre_chorus(
                            rng,
                            th.style,
                            h,
                            s.t(),
                            s.bars as i32,
                            first_step(&a),
                            false,
                        );
                        mel.add(
                            "lead",
                            "bridge",
                            &shift(&v, -s.t(), 0),
                            s.t(),
                            s.bars,
                            2 * BAR,
                            o,
                        );
                    }
                    _ => {}
                }
            }
        }
    }
    mel
}

/// 素材 (相対位置) の最初の音 (アウフタクトを除く) の段数
fn first_step(line: &[Note]) -> i32 {
    line.iter()
        .find(|n| n.role != melody::Role::Pickup)
        .map_or(0, |n| n.step)
}

/// メロディの音の高さ (主音からの半音。転調後は上げ幅を足す)。比較用
fn mel_pitch(p: &Plan, mt: &MelTrack, n: &Note) -> i32 {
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
fn climbs(p: &Plan) -> bool {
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
fn lift_last_drop(p: &Plan, h: &Harm, mel: &mut Mel) {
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
    for c in n.step + 1..=n.step + 3 {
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
fn unsus_clashes(p: &mut Plan, h: &Harm, mel: &Mel) -> bool {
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
fn climax_colors(p: &mut Plan, h: &Harm, mel: &mut Mel) {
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
const ROLL_TRACKS: [(&str, &str); 2] = [("rlead", "lead"), ("rkeys", "keys")];
/// ロールの clip の素材名 (= clip 名の接頭辞。[`stats::is_roll`])
const ROLL_MATERIAL: &str = stats::ROLL_PREFIX;
/// ロールの強さ (ビルドの頭 → 終わり)。音源の音量は強さに比例する (-3.1 dB → +0.8 dB)
const ROLL_VEL: (f64, f64) = (70.0, 110.0);
/// ロールのあるビルドの vox (ロングトーン) の強さ (-3.1 dB。ロールを主役にする)
const ROLL_VOX_VEL: u8 = 70;
/// 長いヴァースの主題の断片 ([`Tease::Long`]) の素材名 (clip の名前の頭。強弱の揺らぎは専用の系列: `sound::expression`)
pub const VERSE_TEASE: &str = "vtease";

/// ハモリの最低音 (MIDI)。これより下は厚いリードで濁るので重ねない
const HARM_FLOOR: i32 = 55;
/// ハモリの音の強さ (主旋律は既定の 100)。1 声目 / 3 和音の 2 声目。合計の音量の跳ねは 2 和音で約 +1.3 dB、
/// 3 和音で約 +2 dB (音源の音量は vel に比例するので、各音の 2 乗和で見積もる)
const HARM_VEL: [u8; 2] = [60, 52];
/// ハモリの音を入れる Mel のトラック (1 声目, 3 和音の 2 声目)。どちらもリードのトラックに置く
const HARM_TRACKS: [&str; 2] = ["harm", "harmb"];
/// ハモリの頭の音から、ルートを伸ばしたまま上の旋律だけ動く型にする確率 (残りは平行に動く)
const HARM_PEDAL: f64 = 0.5;
/// キメ・最高潮の 7 度・9 度 (docs/melody.md 6.22): ドロップの 8 小節ごとに、主旋律 (`lead`) の頂点とキメの音を、ジャンルの
/// 確率 (`GenreDef::peak_tension`) でコードの 9 度・短 7 度へ動かす ([`melody::peak_tensions`])。最後のドロップから順に掛け、
/// それより前のドロップの音は最後のドロップの最高音を超えない (最後のドロップを曲の山に保つ)。MIDI 96 まで (主題の後半を持ち上げるジャンルは、セクション内の音域 2 オクターブまで)。
/// 編曲の山 (`peaks`) と転回形 (`inversion`) を決めた後に掛ける (頂点の音は同じ音のまま上げ、構成音とはぶつからない)。
/// 乱数は専用の系列
fn peak_tensions(p: &Plan, h: &Harm, mel: &mut Mel) {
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
fn harmonize(b: &Builder, p: &Plan, h: &Harm, mel: &mut Mel) {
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
                let in_beats = |t: i32| {
                    ns.iter().any(|m| {
                        m.len >= 2 * S16 && m.start / (4 * S16) * (4 * S16) <= t && t < up(m.end())
                    })
                };
                let mut v: Vec<Note> = vec![];
                let mut d = prefs[0];
                // 8 分以上の音の数と、そのうち和音にできた数
                let (mut long, mut hit) = (0, 0);
                for &&m in &ns {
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
fn fold_euro(p: &Plan, mel: &mut Mel) {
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
fn chop_euro(p: &Plan, h: &Harm, mel: &mut Mel) {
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
                let cands: &[(i32, bool)] = match (m, d_next) {
                    (1, Some(2)) => &[(1, false), (2, true), (-2, true)],
                    (1, Some(-2)) => &[(-1, false), (-2, true), (2, true)],
                    (1, Some(0)) | (2, _) => &[(1, false), (-1, false), (2, true), (-2, true)],
                    _ => &[(2, true), (-2, true)],
                };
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
        mt.notes = out;
    }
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
const SPREAD_VEL: u8 = 66;
/// 分散した音を入れる Mel のトラックと、元の主旋律の Mel のトラック (鳴らすトラックも同じ)
const SPREAD_TRACKS: [(&str, &str); 1] = [("spread", "lead")];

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
fn spread_euro(p: &Plan, h: &Harm, mel: &mut Mel) {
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
const UNDER_VEL: u8 = 50;
/// 下支えの音を入れる Mel のトラックと、元の主旋律の Mel のトラック (鳴らすトラックも同じ)
const UNDER_TRACKS: [(&str, &str); 2] = [("under", "lead"), ("under_v", "vox")];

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
fn underpin(p: &Plan, h: &Harm, mel: &mut Mel) {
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

/// ドロップ (開始小節) ごとのメロディの最高音の小節 (同じ高さなら最初)
fn peaks(p: &Plan, mel: &Mel) -> BTreeMap<u32, u32> {
    let mut out = BTreeMap::new();
    for s in p.secs.iter().filter(|s| s.kind() == SectionKind::Drop) {
        let range = s.t()..s.t() + s.bars as i32 * BAR;
        let top = mel
            .tracks
            .values()
            .flat_map(|mt| mt.notes.iter().map(move |n| (mt, n)))
            .filter(|(_, n)| range.contains(&n.start) && n.role != melody::Role::Pickup)
            .max_by_key(|(mt, n)| (mel_pitch(p, mt, n), -n.start));
        if let Some((_, n)) = top {
            out.insert(s.at, (n.start / BAR) as u32 + 1);
        }
    }
    out
}

/// ドロップの山: メロディの最高音を含む 8 小節ブロック (セクションは 8 / 16 / 32 小節なので展開の区切りに揃う) を厚くする (高域のパッドを重ね、パッドの
/// フィルタを開き、ブロックの頭にクラッシュ、その前の小節にフィル)。ブロックの頭を返す
fn climax_block(b: &mut Builder, p: &Plan, s: &Sec) -> Option<u32> {
    let peak = *p.peaks.get(&s.at)?;
    let cb = s.at + (peak - s.at) / 8 * 8;
    let end = (cb + 8).min(s.end());
    if cb > s.at && cb != s.at + 8 {
        b.put("crash", "hit", cb, 1);
        // 8 小節の区切りの前は fills() が置く
        if !(cb - s.at).is_multiple_of(8) {
            b.put("snare", "fill", cb - 1, 1);
        }
    }
    if b.has("pad2") {
        b.put("pad2", "pad", cb, end - cb);
    }
    // テクノ・サイケデリックトランスは高域のパッドの代わりにシェイカーの 16 分を足す
    if p.genre.arrange.climax_shaker {
        b.put("shaker", "shaker", cb, end - cb);
    }
    if p.genre.family != Family::Chip {
        let (open, back) = if p.genre.family == Family::Euro {
            (6500.0, 4000.0)
        } else {
            (5500.0, 3000.0)
        };
        b.hold("pad", "filter.cutoff", cb, open);
        if end < s.end() {
            b.hold("pad", "filter.cutoff", end, back);
        }
    }
    Some(cb)
}

/// メロディを clip に切り出して配置する。同じ形 (移調で一致するものを含む) の clip は使い回す
fn emit_melody(b: &mut Builder, p: &Plan, h: &Harm, mut mel: Mel) {
    // アウフタクトの区間 (頭の前) で鳴っている他の音 (同じトラックの前のフレーズの末尾、別のメロディ
    // トラックの音) は、アウフタクトの手前で切る
    let mut spans: Vec<(i32, i32)> = vec![];
    for mt in mel.tracks.values() {
        let mut ps: Vec<&Note> = mt
            .notes
            .iter()
            .filter(|n| n.role == melody::Role::Pickup)
            .collect();
        ps.sort_by_key(|n| n.start);
        for n in ps {
            match spans.last_mut() {
                Some(sp) if sp.1 == n.start => sp.1 = n.start + n.len,
                _ => spans.push((n.start, n.start + n.len)),
            }
        }
    }
    for mt in mel.tracks.values_mut() {
        mt.notes.retain(|n| {
            n.role == melody::Role::Pickup || !spans.iter().any(|&(a, e)| (a..e).contains(&n.start))
        });
        for n in mt
            .notes
            .iter_mut()
            .filter(|n| n.role != melody::Role::Pickup)
        {
            for &(a, _) in &spans {
                if n.start < a && n.start + n.len > a {
                    n.len = a - n.start;
                }
            }
        }
    }
    // ロールのあるビルドの区間。そこでは vox のロングトーンを弱めてロールを主役にする
    let rolled: Vec<(i32, i32)> = p
        .secs
        .iter()
        .map(|x| (x.t(), x.t() + x.bars as i32 * BAR))
        .filter(|&(a, e)| {
            ROLL_TRACKS.iter().any(|r| {
                mel.tracks
                    .get(r.0)
                    .is_some_and(|mt| mt.notes.iter().any(|n| (a..e).contains(&n.start)))
            })
        })
        .collect();
    // 分散和音の音の位置 (鳴らすトラック, 16 分)
    let spread_at: Vec<(&str, i32)> = SPREAD_TRACKS
        .iter()
        .filter_map(|&(m, t)| mel.tracks.get(m).map(|mt| (t, mt)))
        .flat_map(|(t, mt)| mt.notes.iter().map(move |n| (t, n.start)))
        .collect();
    for (track, mut mt) in mel.tracks {
        // ハモリはリードのトラックに、弱い音で重ねる
        let harm = HARM_TRACKS.iter().position(|&x| x == track);
        // 下支え (underpin) は元の主旋律のトラックに、ハモリより弱い音で重ねる
        let under = UNDER_TRACKS.iter().find(|u| u.0 == track).map(|u| u.1);
        // 分散和音 (spread_euro) も元の主旋律のトラックに置く
        let spread = SPREAD_TRACKS.iter().find(|u| u.0 == track).map(|u| u.1);
        let under = under.or(spread);
        let track = match ROLL_TRACKS.iter().find(|r| r.0 == track) {
            Some(r) => r.1,
            None if harm.is_some() => "lead",
            None => under.unwrap_or(track),
        };
        for &harmony::Mod {
            bar, semis, kind, ..
        } in &p.mods
        {
            // 転調するセクションへのアウフタクトは旧キーの区間で鳴るので、新しいキーの高さになるよう書き直す
            let m = (bar as i32 - 1) * BAR;
            // 一時転調 (行き・戻り) のセクションには弱起を付けない (下がる転調・戻りの弱起は前のセクションの音域の外へ
            // 跳ぶ。準備の和音の後、転調の頭で入る)
            if kind != harmony::ModKind::Lift {
                mt.notes.retain(|n| {
                    !(n.role == melody::Role::Pickup && (m - BAR..m).contains(&n.start))
                });
                continue;
            }
            for n in mt
                .notes
                .iter_mut()
                .filter(|n| n.role == melody::Role::Pickup && (m - BAR..m).contains(&n.start))
            {
                // 準備のコード (新しいキーの V など) の上でコードトーンから外れたら、新しいキーのスケールの
                // 近くの構成音へ (浮いた音を残さない)。強拍か長い音で無ければ、構成音と半音でぶつからない音へ
                let mask = h.chord(n.start).mask;
                let pc = |(s, a): (i32, i32)| (p.scale.semis(s) + a).rem_euclid(12);
                let rub = |x| [1, 11].iter().any(|d| mask >> ((pc(x) + d) % 12) & 1 == 1);
                let ct = |x| mask >> pc(x) & 1 == 1;
                let orig = respell(p.scale, n.step, n.acc, semis);
                let cands = [0, -1, 1, -2, 2].map(|d| respell(p.scale, n.step + d, 0, semis));
                let loud = n.start % (8 * S16) == 0 || n.len >= 4 * S16;
                (n.step, n.acc) = *Some(&orig)
                    .filter(|&&x| ct(x))
                    .or_else(|| cands.iter().find(|&&x| ct(x)))
                    .or_else(|| cands.iter().find(|&&x| loud && !rub(x)))
                    .unwrap_or(&cands[0]);
            }
            // ユーロビートの駆け上がり (`euro_lift_run`) は、構成音へ寄せて同じ高さが続いたら、前の音より上の構成音
            // (新しいキーの音階の音) へ。ほかの系統は変えない
            if p.genre.family == Family::Euro {
                let semi = |(s, a): (i32, i32)| p.scale.semis(s) + a;
                let mut idx: Vec<usize> = (0..mt.notes.len())
                    .filter(|&i| {
                        let n = &mt.notes[i];
                        n.role == melody::Role::Pickup && (m - BAR..m).contains(&n.start)
                    })
                    .collect();
                idx.sort_by_key(|&i| mt.notes[i].start);
                for w in idx.windows(2) {
                    let (a, b) = (mt.notes[w[0]], mt.notes[w[1]]);
                    if semi((b.step, b.acc)) != semi((a.step, a.acc)) {
                        continue;
                    }
                    let mask = h.chord(b.start).mask;
                    let cands: Vec<(i32, i32)> = (1..=6)
                        .flat_map(|d| [0, 1, -1].map(|x| (a.step + d, x)))
                        .filter(|&x| {
                            semi(x) > semi((a.step, a.acc))
                                && (0..7).any(|k| {
                                    (p.scale.semis(k) + semis - semi(x)).rem_euclid(12) == 0
                                })
                        })
                        .collect();
                    let pc = |x: (i32, i32)| semi(x).rem_euclid(12);
                    // 構成音、無ければ構成音と半音でぶつからない音
                    let up = cands
                        .iter()
                        .find(|&&x| mask >> pc(x) & 1 == 1)
                        .or_else(|| {
                            cands.iter().find(|&&x| {
                                ![1, 11].iter().any(|d| mask >> ((pc(x) + d) % 12) & 1 == 1)
                            })
                        })
                        .copied();
                    // どちらも無ければそのまま (同じ高さの 2 打)
                    if let Some(x) = up {
                        (mt.notes[w[1]].step, mt.notes[w[1]].acc) = x;
                    }
                }
            }
        }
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
            // 単位の音が全部消えた (キメの小節と、スケールの音を含まない転調の準備の和音の上で休ませた音)
            // ときは、ユーロビートでは休符だけの clip を置いて、パートの連なりを 4 小節グリッドで切る
            // (B メロの最後の 2 小節が丸ごと抜けると、サビの 2 小節前で旋律が途切れる)
            if notes.is_empty() && (p.genre.family != Family::Euro || pickup > 0 || track != "vox")
            {
                continue;
            }
            let (key, s0) = melody::shape(pickup, &notes);
            // ロールは位置で強さが変わるので使い回さない
            let reuse = material != ROLL_MATERIAL;
            let (name, transpose) = match seen
                .iter()
                .find(|x| reuse && x.0 == material && x.1 == key)
            {
                Some(x) => (x.2.clone(), s0 - x.3),
                None => {
                    // 名前はトラックをまたいで一意にする (イントロ・アウトロの tease とヴァースの tease など)
                    // 16 分の連打に刻んだ clip (chop_euro) は名前の末尾で区別する (指標は連打を 1 音にまとめて数える)
                    let chop = notes.iter().any(|n| n.role == melody::Role::Repeat);
                    // 連打の一部を分散和音に移した主旋律の clip は末尾 `_arp_rep` (指標は休符をまたいで同じ高さの音をまとめる)
                    let holed = harm.is_none()
                        && under.is_none()
                        && spread_at
                            .iter()
                            .any(|&(t, x)| t == track && (start..start + len).contains(&x));
                    let suffix = match (chop, holed) {
                        (true, true) => stats::SPREAD_CHOP_SUFFIX,
                        (true, false) => stats::CHOP_SUFFIX,
                        _ => "",
                    };
                    let c = count.entry(material).or_insert(0);
                    let name = loop {
                        *c += 1;
                        let name = format!("{material}{c}{suffix}");
                        if !b.clips.contains_key(&name) {
                            break name;
                        }
                    };
                    let mut seq = melody::to_seq(pickup, &notes, len);
                    let v = match (harm, spread, under) {
                        (Some(k), ..) => Some(HARM_VEL[k]),
                        (_, Some(_), _) => Some(SPREAD_VEL),
                        (_, _, Some(_)) => Some(UNDER_VEL),
                        _ => None,
                    };
                    if let Some(v) = v {
                        for t in &mut seq.0 {
                            if let crate::score::Token::Note { vel, .. } = t {
                                *vel = Some(v);
                            }
                        }
                    }
                    if track == "vox" && rolled.iter().any(|&(a, e)| (a..e).contains(&start)) {
                        for t in &mut seq.0 {
                            if let crate::score::Token::Note { vel, .. } = t {
                                *vel = Some(ROLL_VOX_VEL);
                            }
                        }
                    }
                    // ロールはビルドの頭から終わりへ強くする (スネアロールのクレッシェンドに合わせる)
                    if material == ROLL_MATERIAL
                        && let Some(sec) = p
                            .secs
                            .iter()
                            .find(|x| (x.t()..x.t() + x.bars as i32 * BAR).contains(&start))
                    {
                        let (a, l) = (
                            (start - sec.t()) as f64 / (4 * S16) as f64,
                            sec.bars as f64 * 4.0,
                        );
                        let mut b = 0.0;
                        for t in &mut seq.0 {
                            match t {
                                crate::score::Token::Note { vel, dur, .. } => {
                                    let x = (a + b) / l;
                                    *vel = Some((ROLL_VEL.0 + (ROLL_VEL.1 - ROLL_VEL.0) * x) as u8);
                                    b += *dur;
                                }
                                crate::score::Token::Rest { dur } => b += *dur,
                                crate::score::Token::Bar => {}
                            }
                        }
                    }
                    b.clips.insert(
                        name.clone(),
                        Clip {
                            pickup: pickup as f64 / (4 * S16) as f64,
                            notes: Some(seq),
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
                    at: pos(start as f64 / (4 * S16) as f64),
                    loops: 1,
                    transpose,
                    octave: oct,
                    follow: Follow::None,
                    param: None,
                    ahead: 0.0,
                },
            );
        }
    }
}

/// 低域とサイドチェインのレイヤー: ゴーストキック (kick_sc) にキックの配置を写し、サブベース (sub) に
/// ベースの配置を写す。サブは、ベースが裏拍だけのパターンなら持続音 (bass_sus) にしてキックでうねらせる
fn layer_low(b: &mut Builder, p: &Plan) {
    let copy = |b: &Builder, from: &str| -> Vec<Placement> {
        b.tracks
            .iter()
            .find(|t| t.name == from)
            .map(|t| {
                t.clips
                    .iter()
                    .filter(|c| c.param.is_none())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    };
    if b.has("kick_sc") {
        for pl in copy(b, "kick") {
            b.place("kick_sc", pl);
        }
    }
    // テクノのランブル: ベースの鳴るヴァース・ビルド・ドロップだけ、キックの配置を写す (セットアップ・イントロ・
    // アウトロは前後の曲と重ねるので低域を薄く保つ)
    if b.has("rumble") {
        let on = |bar: u32| {
            p.secs
                .iter()
                .any(|s| matches!(s.part, Verse | Build | Drop) && s.at <= bar && bar < s.end())
        };
        for pl in copy(b, "kick") {
            if on(pl.at.bar) {
                b.place("rumble", pl);
            }
        }
    }
    if b.has("sub") {
        for mut pl in copy(b, "bass") {
            // 裏拍だけのパターン (4 小節版も) は持続音にする。ループ回数は小節数が同じになるように直す
            if pl.clip.starts_with("bass_") && !rhythm::on_kick(&pl.clip) {
                pl.loops = (pl.loops as f64 * b.clips[&pl.clip].body_len() / 4.0).round() as u32;
                pl.clip = "bass_sus".into();
            }
            b.place("sub", pl);
        }
    }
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
                .filter(|c| {
                    c.param.is_none() && !stats::is_harm(&c.clip) && !stats::is_under(&c.clip)
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let in_range = |pl: &Placement, from: u32, to: u32| pl.at.bar >= from && pl.at.bar < to;
    for s in &p.secs {
        match (p.genre.family, s.part) {
            (Family::Chip, ThemeA | ThemeB) => {
                // 2A03 の Pulse2: 前半はハーモニー (3 度下) / エコー (3 ステップ遅れ) を区間ごとに切り替える (docs 5.6)
                let (from, to) = if s.idx == 0 {
                    (s.at + s.bars / 2, s.end())
                } else {
                    (s.at, s.end())
                };
                let echo = (s.part == ThemeA) == (s.idx > 0);
                for pl in lead.iter().filter(|pl| in_range(pl, from, to)) {
                    let mut c = pl.clone();
                    // 転調するセクションへのアウフタクトは旧キーの区間で新しいキーの高さに書き直してある
                    // (emit_melody) ので、遅らせて転調の後に鳴るエコーは高さがずれ、3 度下のハモリは準備の和音と
                    // ぶつかる。どちらも重ねない
                    if p.mod_at(pl.at.bar).is_some() && b.clips[&pl.clip].pickup > 0.0 {
                        c.clip = no_pickup(b, &pl.clip);
                    }
                    if echo {
                        c.at = pos(beat_of(c.at) + 0.75);
                    } else {
                        c.transpose -= 2;
                    }
                    b.place("pulse2", c);
                }
            }
            (Family::Chip, _) => {}
            // 8 小節のドロップ (フェイク・右肩上がりの最初の山) は 4 小節目で変わらないよう重ねない
            (_, Drop) if s.bars >= 16 => {
                // ドロップ後半 8 小節 (最後のドロップは全体) で 1 オクターブ上を重ねる (docs 2.8 / 3.8)
                let last = p.secs.iter().rposition(|x| x.part == Drop)
                    == p.secs.iter().position(|x| std::ptr::eq(x, s));
                let from = if last { s.at } else { s.at + s.bars / 2 };
                // 同じモチーフを繰り返し (loop) で置くジャンル (テクノと、主題に同じ音のままの反復 `Op::Hook` があるジャンル) は、
                // 後半の頭をまたぐ繰り返しの後半の分だけ重ねる
                let hooks = p
                    .genre
                    .theme
                    .style
                    .forms
                    .iter()
                    .any(|f| f.contains(&melody::Op::Hook));
                if p.genre.arrange.lead_loops || hooks {
                    for pl in lead.iter().filter(|pl| pl.at.bar < from && pl.loops > 1) {
                        let len = (b.clips[&pl.clip].body_len() / 4.0).round() as u32;
                        let skip = (from - pl.at.bar).div_ceil(len.max(1));
                        if len > 0 && skip < pl.loops && pl.at.bar + skip * len == from {
                            let mut c = pl.clone();
                            (c.at.bar, c.loops, c.octave) = (from, pl.loops - skip, c.octave + 1);
                            b.place("lead2", c);
                        }
                    }
                }
                for pl in lead.iter().filter(|pl| in_range(pl, from, s.end())) {
                    let mut c = pl.clone();
                    c.octave += 1;
                    b.place("lead2", c);
                }
            }
            (Family::Euro, Riff) if s.idx > 0 => {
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

/// アウフタクト (最初の小節線より前の音) を除いた clip の複製の名前 (`<名前>_np`)
fn no_pickup(b: &mut Builder, name: &str) -> String {
    let np = format!("{name}_np");
    let mut c = b.clips[name].clone();
    if let Some(seq) = &mut c.notes
        && let Some(i) = seq
            .0
            .iter()
            .position(|t| matches!(t, crate::score::Token::Bar))
    {
        seq.0.drain(..=i);
    }
    c.pickup = 0.0;
    b.clips.insert(np.clone(), c);
    np
}

// ---------------------------------------------------------------------------
// 編曲
// ---------------------------------------------------------------------------

/// 伴奏・ドラムのパターン clip。度数は follow: root / chord で読む (コード・アルペジオの型は [`backing::CHORDS`]・[`backing::ARPS`])
const PATTERNS: &[(&str, &str)] = &[
    ("four", "x x x x"),
    ("four_stop", "x x x ."),
    // 転調の直前の小節にベースが無いとき (ビルドの後半・落ちサビ): 準備の和音の根音を 4 分で最後の拍まで
    ("mod_bass", "1:4 1 1 1"),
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
    // ユーロビートのハット: 1 拍に 16 分でクローズ 2 つ・(オープンは ohat の offbeat)・休み (docs/genres.md 4.4)
    ("euro_hat", "x:16 x@75 . . x x@75 . . x x@75 . . x x@75 . ."),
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
    // ベース (follow: root)。リズムパターンの本体は rhythm.rs の BASS
    ("tri_half", "1:2 5,"),
    ("bass_hit", "1:2 .:2"),
    // コード・アルペジオの型は backing.rs
    // アウトロのキメ (3+3+2)
    ("kime", "x:4. x x:4"),
    ("bass_kime", "1:4. 1 1:4"),
    ("chord_kime", "[1 3 5]:4. [1 3 5] [1 3 5]:4"),
    // 最後のサビの前のキメの別の型 (全休止・タム回し): 頭の 1 発で和音を伸ばす (全休止はギャップが最後の拍を閉じる)
    ("hold_kime", "x:4 .:2."),
    ("bass_hold_kime", "1:1"),
    ("chord_hold_kime", "[1 3 5]:1"),
    // --- テクノ ---
    // パーカッション: 3/16 の周期のリム・タム / 8 分のライド (表を弱く)
    ("perc_techno", "x:16 . . x . . x . . x . . x . . ."),
    // --- サイケデリックトランス (テクノのパーカッションの候補にも) ---
    // パーカッション: トライバルの 16 分のシンコペーション / ギャロップ
    ("perc_psy", ".:16 . x . . x@70 . x . . x . x@70 . x ."),
    ("perc_psy2", "x:16 . x x . . x . x . x x . . x ."),
    // --- ディープハウス ---
    // パーカッション: リムの 3-3-4 (16 分。スウィングが掛かる)
    ("perc_deep", ".:16 . . x . . x . . . x . . . x@70 ."),
    ("ride_eighths", "x:8@60 x x@60 x x@60 x x@60 x"),
    // --- ダブステップ (docs/genres.md「ダブステップ」) ---
    // ハーフタイムのキック: 1 拍目 + 3 拍目の裏の「遅れた」キック / 4 拍目の裏 (`melodicdubstep::half_time` が four と差し替える)
    ("dub_kick", "x:16 . . . . . . . . . x@85 . . . . ."),
    ("dub_kick4", "x:16 . . . . . . . . . . . . . x@80 ."),
    // 裏のオープンハット (4 拍目の裏だけ。ハウスの 8 分裏の代わり)
    ("dub_ohat", ".:2. .:8 x:8"),
    // パーカッション: リムの 2・4 拍目の裏 / 4 拍目の 3 連
    ("perc_dub", ".:16 . . . . . x . . . . . . . x@80 ."),
    // --- シンセウェーブ (docs/genres.md「シンセウェーブ」) ---
    // ヴァースのキック: 1・3 拍 + 小節の最後の 16 分 (`synthwave::verse_beat` が four と差し替える)
    ("sw_kick", "x:16 . . . . . . . x . . . . . . x@80"),
    // 2 小節目の終わりに 32 分のハットのフリック (16 分のハットの 2 小節周期)
    (
        "sw_hat",
        "x:16 x@60 x@80 x@60 x x@60 x@80 x@60 x x@60 x@80 x@60 x x@60 x@85 x@60 | x:16 x@60 x@80 x@60 x x@60 x@80 x@60 x x@60 x@80 x@60 x x@60 x:32@55 x@65 x@80 x@95",
    ),
    // パーカッション: 2・4 拍のタンバリン (16 分の装飾付き) / 8 分の裏
    ("perc_sw", ".:4 x:16 . x@60 . .:4 x:16 . x@60 ."),
    ("perc_sw2", ".:8 x@70 . x . x@70 . x"),
    ("perc_dub_trip", ".:2. x:8t@70 x@85 x"),
    // --- テックハウス: 16 分のシンコペーションの密なパーカッション (コンガ・リム。スウィングが掛かる) ---
    (
        "perc_tech",
        ".:16 . x . x@70 . . x . . x . x@70 . x@80 . | .:16 . x . . x@70 . x . . x . . x@70 x .",
    ),
    ("perc_tech2", "x:16@70 . . x . . x . . x@70 . x . . x ."),
    (
        "perc_tech3",
        ".:16 x@60 . x . x@60 . x . x@60 . x . x@60 x .",
    ),
];

pub fn filter(mode: FilterMode, cutoff: f32) -> FxSpec {
    FxSpec::Filter(FilterFx {
        mode,
        cutoff,
        ..Default::default()
    })
}

/// セクションごとのパートの抜き差し・フィル・オートメーション
fn arrange(b: &mut Builder, p: &Plan, rng: &mut Rng) {
    for &(name, text) in PATTERNS {
        b.notes(name, text);
    }
    backing::define(b);
    for &(name, text, ..) in rhythm::BASS {
        b.notes(name, text);
    }
    for &(name, text, _) in rhythm::DRUMS {
        b.notes(name, text);
    }
    sound::define_tracks(b, p);
    // 上物の音色の型 (専用の乱数。オートメーション・音量の基準を書く前に)
    sound::uppers::apply(b, p);
    // サイドチェインコンプのリリース (ms) は音作りをした SOUND_BPM での値。拍に対する戻り方が同じになるよう
    // テンポで伸縮する (120 BPM で 1.2 倍、160 BPM で 0.9 倍)
    for t in &mut b.tracks {
        for f in &mut t.fx {
            if let FxSpec::Comp(c) = f
                && !c.source.is_empty()
            {
                c.release = (c.release * (SOUND_BPM / p.bpm) as f32).round();
            }
        }
    }
    for (i, s) in p.secs.iter().enumerate() {
        let next = p.secs.get(i + 1).map(|x| x.part);
        if p.genre.family == Family::Chip {
            chip_section(b, p, s, next, rng);
        } else {
            dance_section(b, p, s, next, rng);
        }
    }
    // セットアップのベースは次のセクションのベースに合わせるので、それを置いた後に
    ending::setup_bass(b, p);
    ending::setup_pad(b, p);
    form::vary(b, p);
    transition::transitions(b, p);
    transition::orch_hits(b, p);
    rhythm::accents(b, p);
    // ダブステップのハーフタイム・シンセウェーブのヴァースのキックなど (`Hooks::rework`)
    if let Some(f) = p.genre.hooks.rework {
        f(b, p);
    }
    // ドロップ・ヴァースのドラムの刻みを曲ごとに選ぶ (docs/sound_design.md「ドラムの刻みの変種」)
    rhythm::drum_grooves(b, p);
}

/// ブレイク明けのビルドでキックをフェードインする型と重み。None のジャンルは使わない (今はトランスだけ)
fn kick_fade_weights(g: &'static GenreDef) -> Option<&'static [(KickFade, f64)]> {
    // ブレイク (キック無し) の直後のビルドは必ずフェードインする (ダンス系の全ジャンル。ユーロビート・チップチューンは
    // ブレイクの後にビルドが無い)。ハイパスで低域を抜いた状態から戻す型は 4 つ打ちのキックの定番
    match g.family {
        Family::Dance => Some(&[(KickFade::HpVolume, 0.6), (KickFade::Hp, 0.4)]),
        _ => None,
    }
}

/// キックのフェードインの型
#[derive(Clone, Copy, Debug, PartialEq)]
enum KickFade {
    /// ハイパスを開き (400 Hz → 元の 30 Hz) ながら音量も上げる (4 割 → 元の音量)
    HpVolume,
    /// ハイパスだけ (音量はそのまま。低域が戻ってくる)
    Hp,
}

/// ブレイクの直後のビルドで、キックを高域だけの薄い音から少しずつ低域まで戻し、次のセクション (ドロップ) の頭で
/// 元の音に戻す (キックの `fx.eq.hp` と `volume` のオートメーション。ビルドの長さに合わせる)。
/// キックを検出元にする `comp` はハイパス後の信号で検出するので自然に浅くなるが、`duck` (キック・ゴーストキックの
/// ノート頭で決まった形に下げる) はキックの大きさに依らないので、同じ区間で深さも 35% → 元の深さに上げる。
/// 型はシードで選ぶ (`kick_fade_weights`)。使った型を返す
fn kick_fade_in(b: &mut Builder, p: &Plan, s: &Sec) -> Option<KickFade> {
    let w = kick_fade_weights(p.genre)?;
    let i = p.secs.iter().position(|x| x.at == s.at)?;
    if i == 0 || p.secs[i - 1].part != Break {
        return None;
    }
    let kind = *Rng::new(p.seed, &format!("kick-fade{}", s.at)).weighted(w);
    let (a, n, e) = (s.at, s.bars, s.end());
    let back = e <= p.bars;
    let kick = b.tracks.iter().find(|t| t.name == "kick")?;
    let hp = kick
        .fx
        .iter()
        .find_map(|f| match f {
            FxSpec::Eq(q) => Some(q.hp),
            _ => None,
        })
        .unwrap_or(30.0);
    b.sweep("kick", "fx.eq.hp", a, n, 400.0, hp);
    if back {
        b.hold("kick", "fx.eq.hp", e, hp);
    }
    if kind == KickFade::HpVolume {
        b.ramp("kick", "volume", a, n, REST * 0.4, REST, false);
        if back {
            b.hold("kick", "volume", e, REST);
        }
    }
    let ducks: Vec<(String, f32)> = b
        .tracks
        .iter()
        .filter_map(|t| {
            t.fx.iter().find_map(|f| match f {
                FxSpec::Duck(d) if matches!(d.source.as_str(), "kick" | "kick_sc") => {
                    Some((t.name.clone(), d.depth))
                }
                _ => None,
            })
        })
        .collect();
    let r3 = |x: f32| (x * 1000.0).round() / 1000.0;
    for (t, d) in ducks {
        let d = r3(d);
        b.ramp(&t, "fx.duck.depth", a, n, r3(d * 0.35), d, false);
        if back {
            b.hold(&t, "fx.duck.depth", e, d);
        }
    }
    Some(kind)
}

/// セクション `s` の直前のセクションの最後の小節で鳴っているベースのパターン (小節頭から整数小節の配置。
/// フィル・キメ・アプローチの飾りは除き、4 小節目の終わりを空けた版 `*_f` は元の型に戻す)
fn prev_bass(b: &Builder, p: &Plan, s: &Sec) -> Option<String> {
    let i = p.secs.iter().position(|x| x.at == s.at)?;
    let prev = p.secs.get(i.checked_sub(1)?)?;
    // 雛形の行がベースを抜くセクションの後は、鳴っていないものとして扱う (`GenreDef::setup_follow` のジャンル。trap のイントロ)
    if p.genre.setup_follow
        && form::plays_of(p, prev).is_some_and(|x| !x.contains(&form::Role::Bass))
    {
        return None;
    }
    let last = prev.end() - 1;
    let t = b.tracks.iter().find(|t| t.name == "bass")?;
    t.clips
        .iter()
        .filter(|pl| pl.param.is_none() && pl.at.beat == 1.0)
        .filter(|pl| {
            let body = b.clips[&pl.clip].body_len() / 4.0;
            body.fract() == 0.0 && pl.at.bar <= last && last < pl.at.bar + pl.loops * body as u32
        })
        .map(|pl| pl.clip.trim_end_matches("_f").to_string())
        .find(|c| !c.starts_with("fill_") && !c.ends_with("kime") && b.clips.contains_key(c))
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

/// ブレイクのパッドの幅 (元の幅に対する倍率)
const BREAK_WIDTH: f32 = 1.15;

fn dance_section(b: &mut Builder, p: &Plan, s: &Sec, next: Option<Part>, rng: &mut Rng) {
    let g = p.genre;
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    let half = n / 2;
    let backbeat = if g.family == Family::Euro {
        "snare"
    } else {
        "clap"
    };
    let house = g.arrange.house;
    let pad = if house { "pad7" } else { "pad" };
    // ハットの刻み: ユーロビートはクローズ 2 つ + オープン + 休み (C C O -) が基本形、落ち着かせる所は
    // 拍頭のクローズ + 裏のオープン (8 分)。他のジャンルは 16 分 / 8 分の連打
    let (hat16, hat8) = if g.family == Family::Euro {
        ("euro_hat", "four")
    } else {
        ("sixteenths", "eighths")
    };
    match s.part {
        // DJ 用: 1 小節目からキックとハットでビートを明示する
        Setup => ending::dance_setup(b, p, s, backbeat),
        Intro => ending::dance_intro(b, p, s, backbeat, pad),
        Verse => {
            b.put("kick", "four", a, n);
            b.put(backbeat, "backbeat", a, n);
            // ヴァースのハットは 8 分 (ハウスは 16 分をシェイカーが刻む。120 BPM 台のハウスの定番の組み合わせ)
            b.put("hat", "eighths", a, n);
            b.put("ohat", "offbeat", a, n);
            let pa = if n > 8 { a + 8 } else { a };
            b.put("perc", k.perc, pa, e - pa);
            if house {
                b.put("shaker", "shaker", a, n);
            }
            rhythm::put_bass(b, p, s, "bass", a, n);
            if let Some(f) = g.hooks.verse {
                f(b, p, s);
            } else {
                b.put("chords", k.chords, a, n);
                b.put("pad", pad, a, n);
                b.hold("pad", "filter.cutoff", a, 2500.0);
            }
            fills(b, s, next, rng, 0.5);
        }
        Build | BMelo => {
            // 歌もの型のビルドは B メロ (ユーロビートの B メロと同じ編曲: ロール・長いライザー・キックのフェードイン無し)。
            // 雛形の行が `Trick::Build` ならビルド
            let bmelo = s.bmelo(g);
            let last = e - 1;
            b.put("kick", "four", a, n - 1);
            b.put("kick", "four_stop", last, 1);
            b.put("hat", hat16, a + half, n - half);
            b.put("ohat", "offbeat", a, half);
            // ビルド: 直前のセクションの最後の小節でベースが鳴っていれば、同じパターンのままビルドの最後まで続ける
            // (スネアロールの間にベースが急に消えると違和感がある。ロールに合わせて細かくはしない)。
            // 直前にベースが無ければ前半だけビルドのパターン (後半のロールはベース無し)
            match prev_bass(b, p, s).filter(|_| s.part == Build) {
                Some(c) => b.put("bass", &c, a, n),
                None => rhythm::put_bass(b, p, s, "bass", a, if bmelo { n - 1 } else { half }),
            }
            b.put("pad", pad, a, n);
            b.sweep("pad", "filter.cutoff", a, n, 1200.0, 7000.0);
            // ビルド: パッドのリバーブを深くしていき、次のセクション (ドロップ) の頭でドライ寄りに戻す
            b.ramp("pad", "fx.reverb.mix", a, n, REST, 0.45, false);
            if e <= p.bars {
                b.hold("pad", "fx.reverb.mix", e, REST);
            }
            if g.arrange.build_arp {
                b.put("arp", k.arp, a, n);
                b.sweep("arp", "filter.cutoff", a, n, 1500.0, 7000.0);
                // アルペジオのディレイも増やしていく
                b.ramp("arp", "fx.delay.mix", a, n, REST, 0.4, false);
                if e <= p.bars {
                    b.hold("arp", "fx.delay.mix", e, REST);
                }
            }
            // ニューディスコ: ビルドの最後の小節の後半でストリングスが駆け上がってドロップへ
            if bmelo {
                b.put("snare", "backbeat", a, n - 1);
                b.put("chords", k.chords, a + half, n - half - 1);
                b.put("snare", "fill_bar", last, 1);
                let r = riser(b, 4);
                b.put("riser", &r, e - 4, 1);
                // ライザーのフェイザーを上へ掃引する
                b.sweep("riser", "fx.phaser.freq", e - 4, 4, 400.0, 6000.0);
            } else {
                kick_fade_in(b, p, s);
                // テクノ: ビルドでスタブのフィルタを開き、アシッドのベースも開いていく
                if let Some(f) = g.hooks.build {
                    f(b, p, s);
                }
                // スネアロール (4 分 → 8 分 → 16 分 → 32 分) + クレッシェンド + HPF を開く + ピッチを上げる (docs 1.4 / 2.4)
                // 16 小節のビルドは前半をロール無しの溜めにして、ロールとライザーは最後の 8 小節 (docs/structure.md)
                let (a, n) = (e - n.min(8), n.min(8));
                let roll = roll(b, n);
                b.put("snare", &roll, a, n);
                b.ramp("snare", "volume", a, n, 0.06, 0.32, false);
                b.ramp("snare", "fx.filter.cutoff", a, n, 300.0, 4000.0, true);
                b.ramp("snare", "tune", a, n, 0.0, 7.0, false);
                b.ramp("snare", "fx.reverb.mix", a, n, 0.1, 0.35, false);
                let r = riser(b, n);
                b.put("riser", &r, a, 1);
                b.sweep("riser", "fx.phaser.freq", a, n, 400.0, 6000.0);
                // 次のセクションのフィルのために戻す
                if e <= p.bars {
                    b.hold("snare", "volume", e, REST);
                    b.hold("snare", "fx.filter.cutoff", e, 200.0);
                    b.hold("snare", "tune", e, 0.0);
                    b.hold("snare", "fx.reverb.mix", e, REST);
                }
            }
        }
        Drop | Riff => {
            b.put("crash", "hit", a, 1);
            if n > 8 {
                b.put("crash", "hit", a + 8, 1);
            }
            if g.arrange.fall {
                b.put("fall", "hit", a, 1);
            }
            b.put("kick", "four", a, n);
            b.put(backbeat, "backbeat", a, n);
            b.put("hat", hat16, a, n);
            b.put("ohat", "offbeat", a, n);
            let pa = if house || n <= 8 { a } else { a + 8 };
            // パーカッションは後半から (最高音が前半にあればそのブロックから)。主題を崩して上がった最後のドロップは
            // 最高音が後ろへ移るので頭から (最後のドロップを最も厚く保つ)
            let last_climb = p.climbed
                && p.secs
                    .iter()
                    .rfind(|x| x.kind() == SectionKind::Drop)
                    .is_some_and(|x| x.at == a);
            let pa = if last_climb { a } else { pa };
            let pa = p.peaks.get(&a).map_or(pa, |&c| pa.min(a + (c - a) / 8 * 8));
            b.put("perc", k.perc, pa, e - pa);
            if house {
                b.put("shaker", "shaker", a, n);
            }
            rhythm::put_bass(b, p, s, "bass", a, n);
            if g.family != Family::Euro {
                // コードを支える薄いパッド (キックでポンピング)
                b.put("pad", pad, a, n);
                b.hold("pad", "filter.cutoff", a, 3000.0);
            }
            let cb = climax_block(b, p, s);
            if let Some(f) = g.hooks.drop {
                f(b, p, s, cb);
            } else {
                b.put("chords", k.chords, a, n);
                if g.family == Family::Euro {
                    b.put("pad", pad, a, n);
                }
                if cb != Some(a) {
                    b.hold("pad", "filter.cutoff", a, 4000.0);
                }
                let ha = if s.idx > 0 || s.part == Riff {
                    a
                } else {
                    a + half
                };
                if s.part == Drop {
                    b.put("arp", k.arp, ha, e - ha);
                }
            }
            // リードのディレイ: ドロップ中は控えめ、最後の小節の後半で「投げる」
            b.hold("lead", "fx.delay.mix", a, REST);
            let env = b.env("delay_throw", "0=-1 2=-1 2=0.5 4=0.5", false);
            b.auto("lead", &env, e - 1, "fx.delay.mix");
            // 投げた後は次のセクションの頭で元に戻す (戻さないと次の配置まで直線で下がり続ける)
            if e <= p.bars {
                b.hold("lead", "fx.delay.mix", e, REST);
            }
            fills(b, s, next, rng, 0.6);
        }
        Break => {
            if g.arrange.fall {
                b.put("fall", "hit", a, 1);
            }
            b.put("pad", pad, a, n);
            // ブレイク: 高域のパッドを重ねて広く明るく。ゴーストキックがあればパッドのポンピングを続ける
            if b.has("pad2") {
                b.put("pad2", "pad", a, n);
            }
            if b.has("kick_sc") {
                b.put("kick_sc", "four", a, n);
            }
            b.sweep("pad", "filter.cutoff", a, n, 300.0, 3500.0);
            // ブレイク: 空間を広げる (パッドのリバーブと幅、主題を弾く鍵盤のリバーブ)。次のセクションで戻す
            let keys = if house { "lead" } else { "keys" };
            b.hold("pad", "fx.reverb.mix", a, 0.45);
            b.hold("pad", "fx.width.amount", a, REST * BREAK_WIDTH);
            b.hold(keys, "fx.reverb.mix", a, 0.38);
            if e <= p.bars {
                // 次がビルドならビルドのランプ (元の値から) が戻す
                if next != Some(Build) {
                    b.hold("pad", "fx.reverb.mix", e, REST);
                }
                b.hold("pad", "fx.width.amount", e, REST);
                b.hold(keys, "fx.reverb.mix", e, REST);
            }
            if g.arrange.break_hat {
                b.put("hat", "offbeat", a + half, n - half);
            }
        }
        AMelo => {
            b.put("kick", "four", a, n);
            b.put("snare", "backbeat", a, n);
            b.put("hat", hat8, a, n);
            b.put("ohat", "offbeat", a, n);
            rhythm::put_bass(b, p, s, "bass", a, n);
            b.put("pad", pad, a, n);
            b.hold("pad", "filter.cutoff", a, 2500.0);
            fills(b, s, next, rng, 0.5);
        }
        // ブリッジ (C メロ): ハーフタイムのドラム (キック 1 拍目・バックビート 3 拍目) とベースの 2 分音符で
        // 減速して聞かせ、最後の 4 小節のライザーとスネアのフィルで次のドロップへ
        Bridge => {
            b.put("kick", "downbeat", a, n);
            b.put(backbeat, "on3", a, n);
            b.put("hat", hat8, a, n);
            b.put("bass", "tri_half", a, n);
            b.put("pad", pad, a, n);
            b.hold("pad", "filter.cutoff", a, 3000.0);
            if g.arrange.bridge_arp {
                b.put("arp", k.arp, a, n);
                b.hold("arp", "filter.cutoff", a, 3000.0);
            }
            b.put("snare", "fill_bar", e - 1, 1);
            let r = riser(b, 4);
            b.put("riser", &r, e - 4, 1);
            b.sweep("riser", "fx.phaser.freq", e - 4, 4, 400.0, 6000.0);
        }
        // 落ちサビ: キック・ベースを抜き、パッド (+ 高域のパッド) と鍵盤の主題だけ。後半にハット、最後にフィル
        Quiet => {
            b.put("pad", pad, a, n);
            b.hold("pad", "filter.cutoff", a, 3500.0);
            if b.has("pad2") {
                b.put("pad2", "pad", a, n);
            }
            if b.has("kick_sc") {
                b.put("kick_sc", "four", a, n);
            }
            b.put("hat", "offbeat", a + half, n - half);
            // 雛形の行が `Trick::Roll` なら最後の 4 小節をスネアロール (4 分 → 32 分) にして山へ。ヴァース / ブレイクの
            // 最後の 4 小節のロール (この match の後) と同じ形
            if n >= 8 && s.tpl.is_some_and(|t| t.has(form::Trick::Roll)) {
                let roll = roll(b, 4);
                b.put("snare", &roll, e - 4, 4);
                b.ramp("snare", "volume", e - 4, 4, 0.12, 0.3, false);
                b.ramp("snare", "fx.filter.cutoff", e - 4, 4, 300.0, 4000.0, true);
                if e <= p.bars {
                    b.hold("snare", "volume", e, REST);
                    b.hold("snare", "fx.filter.cutoff", e, 200.0);
                }
            } else {
                b.put("snare", "fill_bar", e - 1, 1);
            }
            let r = riser(b, 4);
            b.put("riser", &r, e - 4, 1);
            b.sweep("riser", "fx.phaser.freq", e - 4, 4, 400.0, 6000.0);
        }
        Outro => ending::dance_outro(b, p, s, backbeat, pad),
        ThemeA | ThemeB => unreachable!(),
    }
    // 漸進型・グルーヴ型のビルドを通らない山の前: ヴァース / ブレイクの最後の 4 小節を短いスネアロールで山へ
    // (4 分 → 8 分 → 16 分 → 32 分。ライザーは使わない)。最後の小節のフィルの代わり。
    // ロールを使わないジャンル (`groove_roll`) は最後の 1 小節のフィルだけ (ブレイクには `fills` が無いので置く)
    let into_drop = matches!(s.part, Verse | Break)
        && next == Some(Drop)
        && n >= 8
        && matches!(g.form.shape, form::Shape::Progressive | form::Shape::Groove);
    if into_drop && !g.groove_roll && s.part == Break {
        b.put("snare", "fill", e - 1, 1);
    }
    if into_drop && g.groove_roll {
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "snare") {
            t.clips
                .retain(|c| !(c.param.is_none() && c.clip == "fill" && c.at.bar == e - 1));
        }
        let a = e - 4;
        let roll = roll(b, 4);
        b.put("snare", &roll, a, 4);
        b.ramp("snare", "volume", a, 4, 0.12, 0.3, false);
        b.ramp("snare", "fx.filter.cutoff", a, 4, 300.0, 4000.0, true);
        if e <= p.bars {
            b.hold("snare", "volume", e, REST);
            b.hold("snare", "fx.filter.cutoff", e, 200.0);
        }
    }
}

fn chip_section(b: &mut Builder, p: &Plan, s: &Sec, next: Option<Part>, rng: &mut Rng) {
    let k = &p.kit;
    let (a, n, e) = (s.at, s.bars, s.end());
    let half = n / 2;
    match s.part {
        // 導入・イントロのキックも主題の型に合わせる (`chip_kick`。主題が 4 つ打ちでない曲で食い違わない)
        Setup => {
            let kick = chip_kick(b, p);
            ending::chip_setup(b, s, &kick)
        }
        Intro => {
            let kick = chip_kick(b, p);
            b.put("kick", &kick, a, n);
            b.put("hat", "offbeat", a, n);
            b.put("snare", "backbeat", a, n);
            b.put("tri", "bass_oct", a, n);
        }
        ThemeA | ThemeB => {
            let peak = s.idx > 0;
            let last = p.secs.iter().rev().find(|x| x.kind() == SectionKind::Drop);
            let last = last.is_some_and(|x| x.at == s.at);
            if peak {
                b.put("crash", "hit", a, 1);
            }
            // 最後の山は後半の頭 (8 小節の区切り) にもクラッシュ
            if last && n > 8 {
                b.put("crash", "hit", a + 8, 1);
            }
            let kick = chip_kick(b, p);
            b.put("kick", &kick, a, n);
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
            rhythm::put_bass(b, p, s, "tri", a, n);
            let aa = if peak && (s.part == ThemeB || last) {
                a
            } else if peak {
                // 最高音が前半にあればそのブロックから
                p.peaks
                    .get(&a)
                    .map_or(a + half, |&c| (a + (c - a) / 8 * 8).min(a + half))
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
            // PWM のリードは揺れの深さもセクションで変える (最初の主題 A は浅く、副主題・山で深く)
            if let Some(i) = b.lfo_pw_route("lead") {
                let depth = match (s.part, peak) {
                    (ThemeA, false) => 0.05,
                    (ThemeB, false) => 0.12,
                    _ => 0.18,
                };
                b.hold("lead", &format!("mods.{i}.depth"), a, depth);
            }
            if peak {
                climax_block(b, p, s);
            }
            fills(b, s, next, rng, 0.6);
        }
        // 歌もの型の B メロ (docs/genres/chiptune.md 13.3): ビートを保ち、後半でハットを 16 分・アルペジオを足し、最後の小節を
        // スネアのフィルにしてサビへ上がる
        Bridge if s.tpl.is_some_and(|t| t.has(form::Trick::PreChorus)) => {
            let kick = chip_kick(b, p);
            b.put("kick", &kick, a, n);
            b.put("snare", "backbeat", a, n - 1);
            b.put("snare", "fill_bar", e - 1, 1);
            b.put("hat", "eighths", a, half);
            b.put("hat", "sixteenths", a + half, n - half);
            rhythm::put_bass(b, p, s, "tri", a, n);
            b.put("arp", k.arp, a + half, n - half);
        }
        Bridge => {
            // ハーフタイムのドラム + アルペジオ (docs 5.8)
            b.put("kick", "downbeat", a, n);
            b.put("snare", "on3", a, n);
            b.put("tri", "tri_half", a, n);
            b.put("arp", k.arp, a, n);
            b.put("snare", "fill_bar", e - 1, 1);
        }
        Outro => ending::chip_outro(b, p, s),
        _ => unreachable!(),
    }
}

/// チップの主題のキックの型 (曲ごとに 1 つ。専用の乱数の系列 `chip-kick`。docs/genres/chiptune.md 13.2): 4 つ打ち・
/// 1・3 拍 (ロック / ポップ。スネアの 2・4 拍と交互)・8 ビート (1・3 拍 + 3 拍の裏)
fn chip_kick(b: &mut Builder, p: &Plan) -> String {
    match *Rng::new(p.seed, "chip-kick").weighted(&[(0, 0.4), (1, 0.35), (2, 0.25)]) {
        0 => "four".into(),
        1 => b.notes("chip_kick13", "x . x ."),
        _ => b.notes("chip_kick8", "x:8 . . . x x . ."),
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
pub fn riser(b: &mut Builder, bars: u32) -> String {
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

pub fn beat_of(p: Pos) -> f64 {
    (p.bar as f64 - 1.0) * 4.0 + p.beat - 1.0
}

/// 値を保った hold から次の値へ移る直線の長さ (拍)。幅やフィルタの瞬時の切り替えによるクリックを避ける (138 BPM で ~27 ms)
pub const HOLD_EDGE: f64 = 0.0625;

/// オートメーションの値の印: トラックの静的な値 (音量・エフェクトなどに書いた値)。`REST * 1.1` ならその 1.1 倍。
/// 編曲は音色やエフェクトの値が決まる前に走るので、「元に戻す」はこれで書き、[`Builder::finish`] で値に直す。
/// 負の値を取らない param ([`rest_value`]) だけで使える
pub const REST: f32 = -1.0;

/// [`REST`] で書ける param の、いまの静的な値 (そのエフェクト・フィルタが無ければ None)
fn rest_value(t: &Track, param: &str) -> Option<f32> {
    let fx = |f: fn(&FxSpec) -> Option<f32>| t.fx.iter().find_map(f);
    match param {
        "volume" => Some(t.volume),
        "filter.cutoff" => match &t.inst {
            crate::score::Instrument::Synth(s) => Some(s.filter.cutoff),
            _ => None,
        },
        "fx.reverb.mix" => fx(|f| match f {
            FxSpec::Reverb(x) => Some(x.mix),
            _ => None,
        }),
        "fx.delay.mix" => fx(|f| match f {
            FxSpec::Delay(x) => Some(x.mix),
            _ => None,
        }),
        "fx.width.amount" => fx(|f| match f {
            FxSpec::Width(x) => Some(x.amount),
            _ => None,
        }),
        _ => None,
    }
}

/// 印 ([`REST`]) で書いた値を、いまの静的な値に直す
fn resolve_rests(clips: &mut BTreeMap<String, Clip>, t: &mut Track) {
    for i in 0..t.clips.len() {
        let Some(param) = t.clips[i].param.as_deref() else {
            continue;
        };
        let Some(rest) = rest_value(t, param) else {
            continue;
        };
        let mut c = clips[&t.clips[i].clip].clone();
        let Some(env) = c.env.as_mut().filter(|e| e.0.iter().any(|x| x.1 < 0.0)) else {
            continue;
        };
        for x in env.0.iter_mut().filter(|x| x.1 < 0.0) {
            // 静的な値そのものは丸めない
            x.1 = if x.1 == REST {
                rest
            } else {
                (x.1 / REST * rest * 1e4).round() / 1e4
            };
        }
        let name = format!("{}_rest{rest}", t.clips[i].clip);
        clips.insert(name.clone(), c);
        t.clips[i].clip = name;
    }
}

/// hold (値が一定の env の配置) を、同じ param の次の配置の頭 (の HOLD_EDGE 拍前) まで伸ばす。レンダラは配置を
/// またいで点を直線で結ぶので、1 拍だけの hold のままだと次の配置まで値が動き続ける。同じ位置で後から上書きされる
/// hold は除く
fn extend_holds(clips: &mut BTreeMap<String, Clip>, ps: &mut Vec<Placement>) {
    let constant = |c: &Clip| {
        c.env
            .as_ref()
            .and_then(|e| e.0.first().filter(|f| e.0.iter().all(|x| x.1 == f.1)))
            .map(|f| f.1)
    };
    let mut dead = vec![];
    for i in 0..ps.len() {
        let (Some(param), Some(v)) = (&ps[i].param, constant(&clips[&ps[i].clip])) else {
            continue;
        };
        let at = beat_of(ps[i].at);
        // 次の配置 = 開始が後のもの (同じ開始なら譜面で後のもの。レンダラの並べ替えは安定なので後の点が勝つ)
        let next = ps
            .iter()
            .enumerate()
            .filter(|(j, q)| q.param.as_ref() == Some(param) && (beat_of(q.at), *j) > (at, i))
            .map(|(_, q)| beat_of(q.at))
            .min_by(f64::total_cmp);
        match next {
            Some(n) if n == at => dead.push(i),
            Some(n) if n - at - HOLD_EDGE > 1.0 => {
                let len = n - at - HOLD_EDGE;
                let name = format!("hold_{v}_{len}");
                clips.entry(name.clone()).or_insert_with(|| Clip {
                    pickup: 0.0,
                    notes: None,
                    env: Some(crate::score::Envelope(vec![(0.0, v), (len, v)])),
                    curve: Curve::Lin,
                });
                ps[i].clip = name;
            }
            _ => {}
        }
    }
    for i in dead.into_iter().rev() {
        ps.remove(i);
    }
}

/// clip の中の音の (トークンの番号, 頭からの拍)。タイで続く音は除く
fn clip_notes(c: &Clip) -> Vec<(usize, f64)> {
    use crate::score::Token;
    let (mut b, mut tied, mut v) = (-c.pickup, false, vec![]);
    for (i, t) in c.notes.iter().flat_map(|n| &n.0).enumerate() {
        match t {
            Token::Note { dur, tie, .. } => {
                if !tied {
                    v.push((i, b));
                }
                b += dur;
                tied = *tie;
            }
            Token::Rest { dur } => {
                b += dur;
                tied = false;
            }
            Token::Bar => {}
        }
    }
    v
}

pub struct Builder {
    pub clips: BTreeMap<String, Clip>,
    pub tracks: Vec<Track>,
    /// トラックごとの既定の (follow, octave)
    pub defaults: BTreeMap<String, (Follow, i32)>,
    kime: Option<u32>,
    /// セクションの開始小節 (配置の loop はセクションをまたいで合流させない。編集しやすくするため)
    starts: Vec<u32>,
    /// マスターのオートメーション (ドロップ前のギャップ)
    master: Vec<Placement>,
    /// バス ([`Builder::bus`])
    pub buses: Vec<Bus>,
    /// シンセの差し込み口に差すオシレータ ([`Builder::osc`])
    pub oscs: Vec<Osc>,
}

impl Builder {
    fn new(kime: Option<u32>, starts: Vec<u32>) -> Builder {
        Builder {
            clips: BTreeMap::new(),
            tracks: vec![],
            defaults: BTreeMap::new(),
            kime,
            starts,
            master: vec![],
            buses: vec![],
            oscs: vec![],
        }
    }

    /// トラック `track` のシンセの差し込み口 `slot` (`osc`・`osc2`・`sub`) にオシレータのノードを差す (既にあれば置き換える。
    /// docs/osc_plugin.md 2.7)。ノードは [`sound::wavetable`] など。位置のオートメーションはトラックの clips に `param: osc.position`、
    /// 変調はシンセの mods の行き先 `osc1` (wavetable の位置)
    pub fn osc(&mut self, track: &str, slot: &str, node: crate::score::PluginNode) {
        let i = match self.oscs.iter().position(|o| o.track == track) {
            Some(i) => i,
            None => {
                self.oscs.push(Osc {
                    track: track.into(),
                    ..Osc::default()
                });
                self.oscs.len() - 1
            }
        };
        *self.oscs[i]
            .slot_mut(slot)
            .unwrap_or_else(|| panic!("差し込み口 '{slot}' はありません (osc・osc2・sub)")) =
            Some(node);
    }

    pub fn has(&self, track: &str) -> bool {
        self.tracks.iter().any(|t| t.name == track)
    }

    /// トラックの音源の LFO → パルス幅の変調 (PWM) の mods の番号
    fn lfo_pw_route(&self, track: &str) -> Option<usize> {
        let t = self.tracks.iter().find(|t| t.name == track)?;
        let Instrument::Synth(s) = &t.inst else {
            return None;
        };
        s.mods.iter().position(|m| {
            m.dst == crate::synth::ModDst::Pw
                && matches!(
                    m.src,
                    crate::synth::ModSrc::Lfo1 | crate::synth::ModSrc::Lfo2
                )
        })
    }

    pub fn notes(&mut self, name: &str, text: &str) -> String {
        self.clips.entry(name.to_string()).or_insert_with(|| Clip {
            pickup: 0.0,
            notes: Some(NoteSeq::parse(text).unwrap_or_else(|e| panic!("{name}: {e}"))),
            env: None,
            curve: Curve::Lin,
        });
        name.to_string()
    }

    pub fn env(&mut self, name: &str, text: &str, exp: bool) -> String {
        self.clips.entry(name.to_string()).or_insert_with(|| Clip {
            pickup: 0.0,
            notes: None,
            env: Some(crate::score::Envelope::parse(text).unwrap()),
            curve: if exp { Curve::Exp } else { Curve::Lin },
        });
        name.to_string()
    }

    pub fn track(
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

    /// バスを作る (docs/node_graph.md 8.1)。入力を足して `fx` の列と音量を掛け、マスターへ送る。
    /// 入力は [`Builder::route`] (トラックの出力を全部) と [`Builder::send`] (fader の後から量を分けて) で足す。
    /// 同じ名前のバスが既にあれば `fx` と音量を置き換える
    pub fn bus(&mut self, name: &str, fx: Vec<FxSpec>, volume: f32) {
        match self.buses.iter_mut().find(|b| b.name == name) {
            Some(b) => (b.fx, b.volume) = (fx, volume),
            None => self.buses.push(Bus {
                name: name.into(),
                volume,
                pan: 0.0,
                fx,
                from: vec![],
                sends: vec![],
                clips: vec![],
            }),
        }
    }

    /// バスの取り出し (無ければチェーン無し・音量 1 で作る)
    fn bus_mut(&mut self, name: &str) -> &mut Bus {
        if !self.buses.iter().any(|b| b.name == name) {
            self.bus(name, vec![], 1.0);
        }
        self.buses.iter_mut().find(|b| b.name == name).unwrap()
    }

    /// トラックの出力 (fader の後) を全部バスへ送る (マスターへは直に行かなくなる)
    pub fn route(&mut self, track: &str, bus: &str) {
        let b = self.bus_mut(bus);
        if !b.from.iter().any(|t| t == track) {
            b.from.push(track.into());
        }
    }

    /// トラックの fader の後から `amount` 倍をバスへ分けて送る (マスターへの出力はそのまま)。同じ組なら量を置き換える
    pub fn send(&mut self, track: &str, bus: &str, amount: f32) {
        let b = self.bus_mut(bus);
        match b.sends.iter_mut().find(|x| x.track == track) {
            Some(x) => x.amount = amount,
            None => b.sends.push(crate::score::Send {
                track: track.into(),
                amount,
            }),
        }
    }

    /// `bar` から `bars` 小節を clip のループで埋める。キメの小節は飛ばす (スネア・クラッシュ・キメの clip 以外)
    pub fn put(&mut self, track: &str, clip: &str, bar: u32, bars: u32) {
        if bars == 0 {
            return;
        }
        if let Some(k) = self.kime
            && k >= bar
            && k < bar + bars
            && !matches!(track, "snare" | "crash" | "riser")
            && !clip.ends_with("kime")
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
                ahead: 0.0,
            },
        );
    }

    pub fn auto(&mut self, track: &str, clip: &str, bar: u32, param: &str) {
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
                ahead: 0.0,
            },
        );
    }

    /// `bars` 小節かけて from → to (指数カーブ) のオートメーション
    pub fn sweep(&mut self, track: &str, param: &str, bar: u32, bars: u32, from: f32, to: f32) {
        self.ramp(track, param, bar, bars, from, to, true);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ramp(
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

    /// 値を固定する (それまでのスイープの終点を上書きする)。finish で同じ param の次の配置の頭まで伸ばす (extend_holds)
    pub fn hold(&mut self, track: &str, param: &str, bar: u32, v: f32) {
        // 1 点だけの env は長さ 0 で検証に通らないので 2 点にする
        let c = self.env(&format!("hold_{v}"), &format!("0={v} 1={v}"), false);
        self.auto(track, &c, bar, param);
    }

    /// `track` の `bar` 小節を覆う 1 小節の clip (`only` のどれか) の配置を割って、その小節だけ `clip` にする。
    /// 覆う配置が無ければ false
    pub fn replace_bar(&mut self, track: &str, bar: u32, clip: &str, only: &[&str]) -> bool {
        let one_bar = |c: &str| (self.clips[c].body_len() - 4.0).abs() < 1e-9;
        let Some(t) = self.tracks.iter().position(|t| t.name == track) else {
            return false;
        };
        let Some(i) = self.tracks[t].clips.iter().position(|p| {
            p.param.is_none()
                && only.contains(&p.clip.as_str())
                && one_bar(&p.clip)
                && p.at.beat == 1.0
                && p.at.bar <= bar
                && bar < p.at.bar + p.loops
        }) else {
            return false;
        };
        let pl = self.tracks[t].clips[i].clone();
        let (before, after) = (bar - pl.at.bar, pl.at.bar + pl.loops - bar - 1);
        let mut v = vec![];
        if before > 0 {
            v.push(Placement {
                loops: before,
                ..pl.clone()
            });
        }
        v.push(Placement {
            clip: clip.into(),
            at: Pos::bar(bar),
            loops: 1,
            ..pl.clone()
        });
        if after > 0 {
            v.push(Placement {
                at: Pos::bar(bar + 1),
                loops: after,
                ..pl
            });
        }
        self.tracks[t].clips.splice(i..=i, v);
        true
    }

    /// `track` で名前が `over` で始まる clip の音と同じ時刻に始まる、ほかの clip の音を休符にする (同じ音が 2 つ重なって
    /// その打点だけ大きくならないように)
    fn yield_to(&mut self, track: &str, over: &str) {
        let tick = |b: f64| (b * 960.0).round() as i64;
        let Some(t) = self.tracks.iter().find(|t| t.name == track) else {
            return;
        };
        let mut hits = std::collections::BTreeSet::new();
        for p in t
            .clips
            .iter()
            .filter(|p| p.param.is_none() && p.clip.starts_with(over))
        {
            let c = &self.clips[&p.clip];
            for k in 0..p.loops {
                let at = beat_of(p.at) + k as f64 * c.body_len();
                hits.extend(clip_notes(c).iter().map(|x| tick(at + x.1)));
            }
        }
        if !hits.is_empty() {
            self.rest_at(
                track,
                |p| p.clip.starts_with(over),
                |t| hits.contains(&tick(t)),
            );
        }
    }

    /// `track` の音のうち、始まる時刻 (曲頭からの拍) が `hit` に当たるものを休符にする (`keep` の配置は触らない)。
    /// 該当する繰り返しだけ clip を複製して割る。乱数は使わない
    fn rest_at(
        &mut self,
        track: &str,
        keep: impl Fn(&Placement) -> bool,
        hit: impl Fn(f64) -> bool,
    ) {
        use crate::score::Token;
        let Some(ti) = self.tracks.iter().position(|t| t.name == track) else {
            return;
        };
        let top = |p: &Placement| p.param.is_some() || keep(p);
        let mut out: Vec<Placement> = vec![];
        for p in std::mem::take(&mut self.tracks[ti].clips) {
            if top(&p) {
                out.push(p);
                continue;
            }
            let c = self.clips[&p.clip].clone();
            let (body, ns) = (c.body_len(), clip_notes(&c));
            // 直前の繰り返しと同じ clip なら 1 つの配置にまとめる
            let start = out.len();
            for k in 0..p.loops {
                let at = beat_of(p.at) + k as f64 * body;
                let rest: Vec<usize> = ns.iter().filter(|x| hit(at + x.1)).map(|x| x.0).collect();
                let mut clip = p.clip.clone();
                if !rest.is_empty() {
                    for i in &rest {
                        clip += &format!("_y{i}");
                    }
                    let mut c = c.clone();
                    let toks = &mut c.notes.as_mut().unwrap().0;
                    for &i in &rest {
                        // タイで続く音も一緒に休ませる
                        for t in &mut toks[i..] {
                            let Token::Note { dur, tie, .. } = *t else {
                                continue;
                            };
                            *t = Token::Rest { dur };
                            if !tie {
                                break;
                            }
                        }
                    }
                    self.clips.insert(clip.clone(), c);
                }
                match out[start..].last_mut() {
                    Some(l) if l.clip == clip => l.loops += 1,
                    _ => out.push(Placement {
                        clip,
                        at: pos(at),
                        loops: 1,
                        ..p.clone()
                    }),
                }
            }
        }
        // 同じ時刻なら上に重ねる方を後に (割った配置が前の配置に続いて並ぶ)
        out.sort_by(|a, b| {
            let key = |p: &Placement| (beat_of(p.at), top(p));
            key(a).partial_cmp(&key(b)).unwrap()
        });
        self.tracks[ti].clips = out;
    }

    /// 配置を追加する。直前の配置の続きで同じ clip・同じ変換なら loop に合流させる
    pub fn place(&mut self, track: &str, p: Placement) {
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

    fn finish(mut self, p: &Plan) -> Draft {
        // 使わなかったトラックと clip を除く
        self.tracks.retain(|t| !t.clips.is_empty());
        for t in &mut self.tracks {
            // 登録簿の音源 (fm4 など) にはシンセのフィルタなどが無い。共通の編曲が置いた、その音源に無いプロパティの
            // オートメーション (`filter.cutoff` など) は外す (シンセのトラックは変わらない)
            if let crate::score::Instrument::Plugin(pi) = &t.inst {
                t.clips.retain(|c| {
                    c.param.as_deref().is_none_or(|n| {
                        matches!(n, "volume" | "pan" | "input")
                            || n.starts_with("fx.")
                            || pi.kind.params().iter().any(|d| d.name == n)
                    })
                });
            }
            // オートメーションは時刻順に並べておく (読みやすさのため。レンダラは順不同でも良い)
            t.clips.sort_by(|a, b| {
                (a.param.is_some(), beat_of(a.at))
                    .partial_cmp(&(b.param.is_some(), beat_of(b.at)))
                    .unwrap()
            });
            resolve_rests(&mut self.clips, t);
            extend_holds(&mut self.clips, &mut t.clips);
        }
        extend_holds(&mut self.clips, &mut self.master);
        // 除いたトラックへの経路を外し、入力の無くなったバスを除く
        for b in &mut self.buses {
            let has = |t: &str| self.tracks.iter().any(|x| x.name == t);
            b.from.retain(|t| has(t));
            b.sends.retain(|x| has(&x.track));
        }
        self.buses
            .retain(|b| !b.from.is_empty() || !b.sends.is_empty());
        let used: std::collections::BTreeSet<&str> = self
            .tracks
            .iter()
            .flat_map(|t| t.clips.iter().map(|c| c.clip.as_str()))
            .chain(self.master.iter().map(|c| c.clip.as_str()))
            .chain(
                self.buses
                    .iter()
                    .flat_map(|b| b.clips.iter().map(|c| c.clip.as_str())),
            )
            .collect();
        self.clips.retain(|k, _| used.contains(k.as_str()));

        let mut key = vec![KeyChange {
            at: Pos::START,
            root: root_name(p.root),
            scale: p.scale,
        }];
        for m in &p.mods {
            key.push(KeyChange {
                at: Pos::bar(m.bar),
                root: root_name(p.root + p.key_off(m.bar)),
                scale: p.scale,
            });
        }
        // コード進行は 8 小節ずつ書く
        let mut chords = vec![];
        for s in &p.secs {
            let mut bar = s.at;
            while bar < s.end() {
                let to = (bar + 8).min(s.end());
                let text = ((bar - 1) as usize..(to - 1) as usize)
                    .map(|i| p.chord_text(i))
                    .collect::<Vec<_>>()
                    .join(" | ");
                chords.push(ChordProg {
                    at: bar,
                    prog: ChordBars::parse(&text).unwrap(),
                });
                bar = to;
            }
        }
        // 終わりの小節 (アウトロの次の小節から ending::TAIL 小節。合図の 1 発と余韻) は主和音
        chords.push(ChordProg {
            at: p.bars + 1,
            prog: ChordBars::parse(&vec!["1"; ending::TAIL as usize].join(" | ")).unwrap(),
        });
        Draft {
            title: p.title.clone(),
            genre: p.genre.id,
            seed: p.seed,
            mood: None,
            bars: p.bars + ending::TAIL,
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
                    name: match p.mod_at(s.at) {
                        // 転調するセクションの名前に、幅・型・手法・予兆を書いておく (譜面で読めるように。harmony::Mod::label)
                        Some(m) => format!("{} ({})", s.name(p.genre), m.label()),
                        // イントロ・アウトロの型も名前に書く
                        _ if s.part == Intro => {
                            format!("{} ({})", s.name(p.genre), p.intro.label())
                        }
                        _ if s.part == Outro => {
                            format!("{} ({})", s.name(p.genre), p.outro.label())
                        }
                        _ => s.name(p.genre),
                    },
                    label: s.tpl.map_or(String::new(), |t| t.name.to_string()),
                    at: s.at,
                    bars: s.bars,
                })
                .collect(),
            clips: self.clips,
            tracks: self.tracks,
            buses: self.buses,
            oscs: self.oscs,
            master: Master {
                volume: p.genre.master_volume,
                ceiling: -1.0,
                lookahead: false,
                fx: sound::master_fx(),
                clips: self.master,
            },
        }
    }
}

/// 公開の面 (lib.rs が `pub use compose::public::*` で出し、入口の crate `ibgm-compose` がそのまま出すもの)。`compose` の中の部品は
/// ジャンルの crate と作曲の検査のために `pub` にしてあるので、外に出す項目はここに並べる (docs/compose_split_plan.md 5.3)。
/// 組み込みのジャンルの一覧 `GENRES` は入口の crate が持つ (組み込みのジャンルの表 `BUILTIN` から作るため)
pub mod public {
    pub use super::{
        After, Brightness, ChordColors, Clashes, Climax, Endless, Fingerprint, GENRE_CAP,
        GENRE_SPAN, Genre, GenreDef, GenreId, Group, LINE_TRACKS, Link, MELODY_TRACKS, MOODS,
        MelodyStats, Nct, NctKind, OVERLAP_STEP, Options, OutKind, OutNote, REROLL_RECENT,
        REROLL_TRIES, Song, TOO_SIMILAR, analyze, bar_masks, bpm_range, brightness, chord_colors,
        chord_follow_tracks, chord_mono_outs, chromatic_rubs, clashes, class_offset, climax,
        color_places, endless, find_genre, foreshadow_lead, generate, generate_draft, genre_errors,
        genre_label, genre_names, genres, genres_by_group, kick_beats, load_genres,
        mode_brightness, mood_label, nct, next_genre, parse_genre, parse_mood, rubs, scale_outs,
        sus_places,
    };
}

/// 全ジャンル共通の検査 (入口の crate の `tests/*.rs`・`tests/render/*.rs`) が使う、公開の面に無い部品 (docs/compose_split_plan.md 段 2・5.3)。
/// 検査は公開の面と ここだけから引く
#[doc(hidden)]
pub mod internals {
    pub use super::Part::{self, *};
    pub use super::melody::{BAR, S16};
    pub use super::{
        Family, HOLD_EDGE, Harm, Rng, Sec, beat_of, climb_last_drop, compose_melody, mixed_seed,
        plan_for,
    };
    pub use super::{
        backing, ending, fingerprint, form, grid, harmony, melody, rhythm, sound, stats, title,
        transition,
    };
}

#[cfg(test)]
mod bus_tests {
    use super::Builder;

    /// `bus`・`route`・`send`: 送り先のバスが無ければ作り、同じ組は重ねない (送りは量を置き換える)
    #[test]
    fn builder_buses() {
        let mut b = Builder::new(None, vec![]);
        b.bus("orch", vec![], 0.9);
        b.route("hit1", "orch");
        b.route("hit2", "orch");
        b.route("hit1", "orch");
        b.send("pad", "verb", 0.3);
        b.send("pad", "verb", 0.2);
        b.send("lead", "verb", 0.1);
        let names: Vec<_> = b
            .buses
            .iter()
            .map(|x| (x.name.as_str(), x.volume))
            .collect();
        assert_eq!(names, [("orch", 0.9), ("verb", 1.0)]);
        assert_eq!(b.buses[0].from, ["hit1", "hit2"]);
        let sends: Vec<_> = b.buses[1]
            .sends
            .iter()
            .map(|x| (x.track.as_str(), x.amount))
            .collect();
        assert_eq!(sends, [("pad", 0.2), ("lead", 0.1)]);
    }
}
