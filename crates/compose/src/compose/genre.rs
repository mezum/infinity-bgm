//! ジャンルの登録簿 (docs/plugins.md の段 1)。GUI のトグル・CLI の `--genre`・再開ファイル・テストは、
//! ジャンルの一覧・名前・表示名・別名をここから引く (`Genre` の enum の一覧を直接使わない)。
//! いまは組み込みの 11 ジャンルの静的な表。第三者のジャンル (データ・プラグイン) は段 4 でここに足す。
//! 譜面 (ibgm-core) が持つのは名前 ([`GenreId`]) だけで、作曲の中は組み込みのジャンルを enum ([`Genre`]) のまま使う

use super::Family;
pub use crate::score::GenreId;
use crate::score::Scale::{self, *};

/// 組み込みのジャンル (作曲の中の分岐に使う)。enum の番号は乱数の種に混ぜている (`mixed_seed`) ので、
/// 足すときは末尾に足す (途中に入れると既存のジャンルの曲が変わる)。一覧・名前・表示名は登録簿 ([`genres`]) が持つ
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    House,
    Trance,
    Edm,
    Eurobeat,
    Chiptune,
    Techno,
    DeepHouse,
    Dubstep,
    Synthwave,
    NuDisco,
    Psytrance,
}

impl Genre {
    /// 登録簿の項目 (ジャンルごとの値)
    pub(crate) fn def(self) -> &'static GenreDef {
        REGISTRY.iter().find(|d| d.genre == self).unwrap()
    }

    /// 登録簿の名前 (譜面の `genre:`)
    pub fn id(self) -> GenreId {
        self.def().id
    }

    /// CLI・譜面での名前
    pub fn name(self) -> &'static str {
        self.def().id.as_str()
    }

    /// GUI の表示名
    pub fn label(self) -> &'static str {
        self.def().label
    }

    /// 作曲した譜面のジャンル (作曲の中だけで使う。作曲した譜面は必ず組み込みのジャンル)
    pub(crate) fn of_score(s: &crate::score::Score) -> Genre {
        Genre::of(s.genre).expect("作曲した譜面のジャンルは登録簿にある")
    }

    /// 名前 (別名を含む) の組み込みのジャンル。登録簿に無い名前は None
    pub fn of(id: GenreId) -> Option<Genre> {
        find_genre(id.as_str()).map(|d| d.genre)
    }
}

/// 名前か別名 (登録簿の [`parse_genre`])
impl std::str::FromStr for Genre {
    type Err = String;
    fn from_str(s: &str) -> Result<Genre, String> {
        parse_genre(s).map(|d| d.genre)
    }
}

/// 登録簿の 1 ジャンル。名前と、作曲が読むジャンルごとの値 (docs/plugins.md 3.4 の「ジャンル」の層)
#[derive(Debug)]
pub struct GenreDef {
    /// CLI・譜面での名前 (`genre:` に書く綴り)
    pub id: GenreId,
    /// GUI の表示名
    pub label: &'static str,
    /// 別名 (CLI の `--genre` と譜面で受け付ける)
    pub aliases: &'static [&'static str],
    /// 作曲の実体 (組み込みのジャンル)
    pub genre: Genre,
    /// 乱数の種に混ぜる値 (`mixed_seed`)。組み込みは enum の番号 + 1 (変えると既存の曲が変わる。docs/plugins.md 1.5)
    pub(crate) seed_salt: u64,
    /// 生成テンポの範囲 (BPM)。ジャンルの典型的なテンポ (出典は docs/genres.md の「生成テンポ」)。
    /// テンポ域が離れたジャンルの間は重ねない繋ぎになる (`next_genre`)
    pub bpm: (f64, f64),
    /// 系統 (構成の文法と編曲の骨組み)
    pub(crate) family: Family,
    /// スケールの重み。全体が暗く偏らないよう、トランスとユーロビート以外は長調系を半分以上にする (docs/harmony.md 8 章)
    pub(crate) scales: &'static [(Scale, f64)],
    /// 明るさの設定で使うスケール (ジャンルの文法で成立するもの。`mood_scales` の段階の表からこれに含まれるものを残す)
    pub(crate) mood_scales: &'static [Scale],
    /// マスター音量 (ジャンル間で RMS を揃える。検証用テストの数値を見て決めた)
    pub(crate) master_volume: f32,
    /// 曲名のテーマの重み (`title::theme_weight`。無いテーマは共通の既定値)
    pub(crate) themes: &'static [(&'static str, f64)],
}

/// 表示の順 (テンポ順。生成テンポの範囲の中央が遅い順。近いもの同士が重ねて繋がる)。この並びは乱数の結果を決める
/// (`next_genre` は候補を順に回して重みの区間を選ぶ。docs/plugins.md 1.5) ので、足すときは既存の並びを変えない位置に
const BUILTIN: [GenreDef; 11] = [
    GenreDef {
        id: GenreId::new("synthwave"),
        label: "Synthwave",
        aliases: &["outrun", "retrowave"],
        genre: Genre::Synthwave,
        seed_salt: 9,
        // 本来 80〜118 (Wikipedia・Mode Audio)。DJ で繋ぐため速めの帯に。上端 115〜116 は
        // ディープハウス (118〜) と OVERLAP_STEP 以内で重なる (docs/genres.md「シンセウェーブ」)
        bpm: (104.0, 116.0),
        family: Family::Dance,
        // 短調の哀愁が主。長調 (シンセポップ寄り) と bVII のミクソリディアも
        scales: &[
            (Scale::Minor, 0.55),
            (Scale::Major, 0.3),
            (Scale::Mixolydian, 0.15),
        ],
        // リディアは使わない。暗い側は短調まで (フリギアの不穏さは合わない)
        mood_scales: &[Major, Mixolydian, Dorian, Minor],
        master_volume: 1.0,
        // 80 年代の懐かしさ (レトロ)・夜の都会・ネオン・時間
        themes: &[
            ("retro", 3.0),
            ("city", 1.5),
            ("cyber", 1.0),
            ("time", 1.0),
            ("race", 0.4),
        ],
    },
    GenreDef {
        id: GenreId::new("nudisco"),
        label: "Nu-Disco",
        aliases: &["nu-disco", "disco"],
        genre: Genre::NuDisco,
        seed_salt: 10,
        // 本来 110〜124 (例は 115・121)。シンセウェーブとディープハウスの間を埋める帯にした。
        // 下端 112〜119 はシンセウェーブ、上端 115〜122 はディープハウス、117〜122 はハウスと OVERLAP_STEP 以内で重なる
        // (docs/genres.md「ニューディスコ」)
        bpm: (112.0, 122.0),
        family: Family::Dance,
        // 明るい長調が主 (長調系を半分以上)。ドリアの m7 の響き (ファンク) と短調も
        scales: &[
            (Scale::Major, 0.55),
            (Scale::Dorian, 0.3),
            (Scale::Minor, 0.15),
        ],
        mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
        master_volume: 1.15,
        // 夜の都会のダンスフロア (祝祭)・夜・くつろぎ
        themes: &[
            ("city", 2.5),
            ("festival", 2.0),
            ("time", 1.2),
            ("cozy", 0.8),
        ],
    },
    GenreDef {
        id: GenreId::new("deephouse"),
        label: "Deep House",
        aliases: &["deep-house"],
        genre: Genre::DeepHouse,
        seed_salt: 7,
        bpm: (118.0, 125.0),
        family: Family::Dance,
        // 短調・ドリアの m7 の響きが主 (docs/genres.md「ディープハウス」)
        scales: &[
            (Scale::Minor, 0.4),
            (Scale::Dorian, 0.4),
            (Scale::Major, 0.2),
        ],
        mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
        master_volume: 1.15,
        // 夜の都会・くつろぎ・時間 (深夜のクラブ・ラウンジ)
        themes: &[("city", 2.5), ("cozy", 2.0), ("time", 2.0), ("nature", 1.0)],
    },
    GenreDef {
        id: GenreId::new("house"),
        label: "House",
        aliases: &[],
        genre: Genre::House,
        seed_salt: 1,
        bpm: (120.0, 128.0),
        family: Family::Dance,
        scales: &[
            (Scale::Minor, 0.25),
            (Scale::Dorian, 0.2),
            (Scale::Major, 0.55),
        ],
        mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
        master_volume: 1.15,
        // 都会・日常・夏
        themes: &[
            ("city", 3.0),
            ("cozy", 1.6),
            ("time", 1.6),
            ("nature", 0.8),
            ("festival", 0.8),
        ],
    },
    GenreDef {
        id: GenreId::new("techno"),
        label: "Techno",
        aliases: &[],
        genre: Genre::Techno,
        seed_salt: 6,
        bpm: (124.0, 132.0),
        family: Family::Dance,
        // 短調系が基本 (docs/genres.md「テクノ」)。フリギアは暗すぎるので 1 割、ミクソリディアで少し明るい曲も
        scales: &[
            (Scale::Minor, 0.5),
            (Scale::Dorian, 0.3),
            (Scale::Phrygian, 0.1),
            (Scale::Mixolydian, 0.1),
        ],
        // 長調系はミクソリディアと長調まで (リディアの浮遊感は合わない)
        mood_scales: &[Major, Mixolydian, Dorian, Minor, Phrygian],
        master_volume: 1.21,
        themes: &[],
    },
    GenreDef {
        id: GenreId::new("edm"),
        label: "EDM",
        aliases: &[],
        genre: Genre::Edm,
        seed_salt: 3,
        bpm: (126.0, 132.0),
        family: Family::Dance,
        scales: &[(Scale::Minor, 0.45), (Scale::Major, 0.55)],
        mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor, Phrygian],
        master_volume: 1.15,
        // 祝祭・電気
        themes: &[
            ("festival", 3.0),
            ("cyber", 1.5),
            ("action", 1.5),
            ("space", 1.0),
        ],
    },
    GenreDef {
        id: GenreId::new("trance"),
        label: "Trance",
        aliases: &[],
        genre: Genre::Trance,
        seed_salt: 2,
        bpm: (134.0, 142.0),
        family: Family::Dance,
        scales: &[(Scale::Minor, 0.8), (Scale::Major, 0.2)],
        mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor, Phrygian],
        master_volume: 1.15,
        // 宇宙・空・光
        themes: &[
            ("space", 3.0),
            ("time", 2.0),
            ("nature", 1.5),
            ("fantasy", 1.0),
            ("adventure", 1.0),
        ],
    },
    GenreDef {
        id: GenreId::new("dubstep"),
        label: "Dubstep",
        aliases: &[],
        genre: Genre::Dubstep,
        seed_salt: 8,
        // 140 前後 (ハーフタイムで 70 に聞こえる)。トランスと重なり、重ねる繋ぎの相手になる
        bpm: (136.0, 144.0),
        family: Family::Dance,
        // メロディック寄り: 短調が主。長調の曲も 3 割 (docs/genres.md「ダブステップ」)
        scales: &[
            (Scale::Minor, 0.6),
            (Scale::Dorian, 0.1),
            (Scale::Major, 0.3),
        ],
        // リディアの浮遊感を使わない (暗い側はフリギアまで)
        mood_scales: &[Major, Mixolydian, Dorian, Minor, Phrygian],
        master_volume: 1.0,
        themes: &[],
    },
    GenreDef {
        id: GenreId::new("psytrance"),
        label: "Psytrance",
        aliases: &["psy", "psy-trance"],
        genre: Genre::Psytrance,
        seed_salt: 11,
        // 本来 138〜148 (full-on は 140〜148)。配信向けにプログレッシブ寄り (136〜140) を中心にした帯。
        // トランス・ダブステップ・チップチューンと OVERLAP_STEP 以内で重なる (docs/genres.md「サイケデリックトランス」)
        bpm: (136.0, 145.0),
        family: Family::Dance,
        // 短調とフリギア (bII の不穏さ) が主。ゴアの明るい曲として長調も少し
        scales: &[
            (Scale::Minor, 0.5),
            (Scale::Phrygian, 0.35),
            (Scale::Major, 0.15),
        ],
        // 長調まで (リディアの浮遊感は合わない。docs/new_genres.md 7 の 8)
        mood_scales: &[Major, Mixolydian, Dorian, Minor, Phrygian],
        master_volume: 1.35,
        // 宇宙・幻想・自然 (ゴアの森と浜)・電脳
        themes: &[
            ("space", 2.5),
            ("fantasy", 1.8),
            ("nature", 1.5),
            ("cyber", 1.2),
        ],
    },
    GenreDef {
        id: GenreId::new("chiptune"),
        label: "Chiptune",
        aliases: &[],
        genre: Genre::Chiptune,
        seed_salt: 5,
        bpm: (140.0, 160.0),
        family: Family::Chip,
        scales: &[
            (Scale::Major, 0.6),
            (Scale::Minor, 0.2),
            (Scale::Mixolydian, 0.2),
        ],
        mood_scales: &[Lydian, Major, Mixolydian, Dorian, Minor],
        master_volume: 0.9,
        // レトロゲーム
        themes: &[
            ("puzzle", 3.0),
            ("adventure", 1.5),
            ("fantasy", 1.5),
            ("action", 1.0),
            ("sports", 0.8),
        ],
    },
    GenreDef {
        id: GenreId::new("eurobeat"),
        label: "Euro Beat",
        aliases: &["euro-beat"],
        genre: Genre::Eurobeat,
        seed_salt: 4,
        bpm: (150.0, 160.0),
        family: Family::Euro,
        scales: &[(Scale::Minor, 0.7), (Scale::Major, 0.3)],
        mood_scales: &[Major, Mixolydian, Dorian, Minor],
        master_volume: 1.09,
        // 速さ・夜の街・熱さ
        themes: &[
            ("race", 2.2),
            ("city", 2.0),
            ("action", 1.5),
            ("cyber", 1.0),
            ("sports", 1.0),
        ],
    },
];

static REGISTRY: [GenreDef; BUILTIN.len()] = BUILTIN;

/// 組み込みのジャンル (登録簿の順)。作曲の中とテストが回す一覧
pub const GENRES: [Genre; BUILTIN.len()] = {
    let mut v = [Genre::House; BUILTIN.len()];
    let mut i = 0;
    while i < v.len() {
        v[i] = BUILTIN[i].genre;
        i += 1;
    }
    v
};

/// 登録されているジャンル (表示の順)
pub fn genres() -> &'static [GenreDef] {
    &REGISTRY
}

/// 名前か別名 (大文字小文字を区別しない) でジャンルを引く
pub fn find_genre(name: &str) -> Option<&'static GenreDef> {
    let l = name.to_ascii_lowercase();
    REGISTRY
        .iter()
        .find(|d| d.id.as_str() == l || d.aliases.contains(&l.as_str()))
}

/// 表示名 (登録簿に無いジャンルの譜面は名前のまま)
pub fn genre_label(id: GenreId) -> &'static str {
    find_genre(id.as_str()).map_or(id.as_str(), |d| d.label)
}

/// CLI の `--genre` の値。知らない名前は一覧を添えたエラー
pub fn parse_genre(s: &str) -> Result<&'static GenreDef, String> {
    find_genre(s).ok_or_else(|| format!("未知のジャンル '{s}' ({})", genre_names(" / ")))
}

/// ジャンルの名前を区切りで繋いだもの (ヘルプ・エラーメッセージ用)
pub fn genre_names(sep: &str) -> String {
    REGISTRY
        .iter()
        .map(|d| d.id.as_str())
        .collect::<Vec<_>>()
        .join(sep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_names_and_aliases() {
        for d in genres() {
            assert_eq!(find_genre(d.id.as_str()).unwrap().id, d.id);
            assert_eq!(Genre::of(d.id), Some(d.genre));
            for a in d.aliases {
                assert_eq!(find_genre(a).unwrap().id, d.id);
            }
        }
        assert_eq!(find_genre("Deep-House").unwrap().id.as_str(), "deephouse");
        assert_eq!(Genre::of(GenreId::new("nosuch")), None);
        let e = parse_genre("nosuch").unwrap_err();
        assert!(
            e.contains("'nosuch'") && e.contains("synthwave / nudisco / "),
            "{e}"
        );
    }
}
