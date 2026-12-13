//! ジャンルの登録簿 (docs/plugins.md の段 1)。GUI のトグル・CLI の `--genre`・再開ファイル・テストは、
//! ジャンルの一覧・名前・表示名・別名をここから引く (`Genre` の enum の一覧を直接使わない)。
//! 組み込みのジャンルの静的な表 (+ 段 4f のデータのジャンル)。第三者のジャンル (データ・プラグイン) は段 4 でここに足す。
//! 譜面 (ibgm-core) が持つのは名前 ([`GenreId`]) だけで、作曲の中は組み込みのジャンルを enum ([`Genre`]) のまま使う

use super::Part;
use super::ending::{IntroKind, OutroKind};
use super::form::{Arc, DanceForm, FormDef, GapFill, Valley};
use super::harmony::{HarmonyDef, Lift};
use super::inversion::Inversion;
use super::rhythm::{BACK, CLAP, HAT8, HAT16, KEEP, OFF, OFF2, RhythmDef};
use super::sound::chains::{ChainDef, Echo, Mo, Tex};
use super::sound::lead_layers;
use super::sound::vary::VaryDef;
use super::sound::{
    Arp, Backbeat, Bass, Chords, ClassicSound, DrumMix, KickTune, Lead, Motion, Perc, SoundDef,
    Voice,
};
use super::transition::TransitionDef;
use super::{ArrangeDef, Builder, Family, Plan, ProgDef, Sec, Tease};
pub use crate::score::GenreId;
use crate::score::Scale;
use crate::score::Score;

mod chiptune;
mod data;
pub use data::{genre_errors, load_genres};
pub(crate) mod deephouse;
pub(crate) mod dubstep;
mod edm;
pub(crate) mod eurobeat;
pub(crate) mod hardstyle;
mod house;
pub(crate) mod jcore;
pub(crate) mod nudisco;
mod proghouse;
pub(crate) mod psytrance;
pub(crate) mod synthwave;
pub(crate) mod techno;
mod trance;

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
    ProgHouse,
    Hardstyle,
    JCore,
}

impl Genre {
    /// 登録簿の項目 (ジャンルごとの値)。組み込みの表から引く (登録簿を引くと、データのジャンルを足す前に登録簿が決まってしまう)
    pub(crate) fn def(self) -> &'static GenreDef {
        BUILTIN_DEFS.iter().find(|d| d.genre == Some(self)).unwrap()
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

    /// 名前 (別名を含む) の組み込みのジャンル。登録簿に無い名前は None
    pub fn of(id: GenreId) -> Option<Genre> {
        find_genre(id.as_str()).and_then(|d| d.genre)
    }
}

/// 名前か別名 (登録簿の [`parse_genre`])
impl std::str::FromStr for Genre {
    type Err = String;
    fn from_str(s: &str) -> Result<Genre, String> {
        parse_genre(s)?
            .genre
            .ok_or_else(|| format!("{s}: 組み込みのジャンルではない"))
    }
}

/// 登録簿の 1 ジャンル。名前と、作曲が読むジャンルごとの値 (docs/plugins.md 3.4 の「ジャンル」の層)
#[derive(Debug, Clone)]
pub struct GenreDef {
    /// CLI・譜面での名前 (`genre:` に書く綴り)
    pub id: GenreId,
    /// GUI の表示名
    pub label: &'static str,
    /// 別名 (CLI の `--genre` と譜面で受け付ける)
    pub aliases: &'static [&'static str],
    /// 組み込みのジャンル (作曲の中の enum)。None は組み込みでないジャンル (段 4f のデータのジャンル)
    pub genre: Option<Genre>,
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
    /// 曲の勢い (題名の `Feel`) のジャンルの分の下駄
    pub(crate) feel_energy: f64,
    /// 主題 (ドロップ・サビ・主題 A のメロディ) を作る旋律の語法 (melody.rs の `Style`)
    pub(crate) hook_style: &'static super::melody::Style,
    /// 構成の確率 (form.rs)
    pub(crate) form: FormDef,
    /// ベース・リズムの表 (rhythm.rs)
    pub(crate) rhythm: RhythmDef,
    /// 和声の表 (harmony.rs)
    pub(crate) harmony: HarmonyDef,
    /// コード進行の素材 (compose.rs の `progs`)
    pub(crate) progs: ProgDef,
    /// 音色の表 (sound.rs)
    pub(crate) sound: SoundDef,
    /// 編曲の型 (compose.rs の `dance_section`・`compose_melody`)
    pub(crate) arrange: ArrangeDef,
    /// 展開の変わり目の FX の確率 (transition.rs)
    pub(crate) transition: TransitionDef,
    /// ジャンルのファイルが持つ手続き (None は系統の既定)
    pub(crate) hooks: Hooks,
}

/// ジャンルのファイルが持つ手続き。どれも None なら系統の既定の作り方になる
#[derive(Debug, Clone, Default)]
pub(crate) struct Hooks {
    /// 上物 (音程のあるパート) のトラックの定義。引数はゴーストキック (`kick_sc`) の有無。
    /// None は既定の音色の型 (sound.rs の `bass`・`pad`・`chords`・`arp`・`leads`)
    pub(crate) tracks: Option<fn(&mut Builder, &Plan, bool)>,
    /// 4 つ打ちで組んだ編曲 (セクションの配置・変わり目・アクセント) に手を入れる (ドラムの刻みの変種を選ぶ前)
    pub(crate) rework: Option<fn(&mut Builder, &Plan)>,
    /// 編曲の後、主旋律を置く前 (`generate`)
    pub(crate) arranged: Option<fn(&mut Builder, &Plan)>,
    /// ミックス (ステレオ・バランス・スウィング・ギャップ) の後、強弱を付ける前
    pub(crate) mixed: Option<fn(&mut Builder, &Plan)>,
    /// 譜面にした後 (マスターの音量の補正など)
    pub(crate) finish: Option<fn(&mut Score, &Plan)>,
    /// ダンス系のヴァースの上物 (コード・パッド・アルペジオ)。None は既定 (コードとパッド)
    pub(crate) verse: Option<fn(&mut Builder, &Plan, &Sec)>,
    /// ダンス系のドロップ・リフの上物 (引数は山のブロックの頭)。None は既定 (コード・パッド・アルペジオ)
    #[allow(clippy::type_complexity)]
    pub(crate) drop: Option<fn(&mut Builder, &Plan, &Sec, Option<u32>)>,
    /// ダンス系のビルド (ロールの前) の上物。None は足さない
    pub(crate) build: Option<fn(&mut Builder, &Plan, &Sec)>,
    /// 楽器系の音源 (鍵盤・ストリングス・ギター) を足す / 差し替える (編曲の後。引数は "instruments" の乱数。
    /// 判断ごとに必ず 1 回引く)。None は足さない
    pub(crate) instruments: Option<fn(&mut Builder, &Plan, &mut crate::compose::Rng)>,
    /// 展開の直前の合いの手 (`transition::orch_fills`) の音のトラック `orch` を足す。None は足さない
    pub(crate) orch: Option<fn(&mut Builder)>,
}

/// 表示の順 (テンポ順。生成テンポの範囲の中央が遅い順。近いもの同士が重ねて繋がる)。この並びは乱数の結果を決める
/// (`next_genre` は候補を順に回して重みの区間を選ぶ。docs/plugins.md 1.5) ので、足すときは既存の並びを変えない位置に。
/// const なのは `GENRES` (const) を作るため。実体は登録簿 (`REGISTRY`) の 1 つだけ
#[allow(clippy::large_const_arrays)]
const BUILTIN: [GenreDef; 14] = [
    synthwave::DEF,
    nudisco::DEF,
    deephouse::DEF,
    house::DEF,
    techno::DEF,
    edm::DEF,
    trance::DEF,
    dubstep::DEF,
    psytrance::DEF,
    chiptune::DEF,
    eurobeat::DEF,
    // 足したジャンルは末尾に (既存の並びを変えない)
    proghouse::DEF,
    hardstyle::DEF,
    jcore::DEF,
];

/// 組み込みのジャンル (データのジャンルが部品を名前で借りる先。登録簿を作る前にも引ける)
static BUILTIN_DEFS: [GenreDef; BUILTIN.len()] = BUILTIN;

/// 組み込みのジャンルを名前で引く (別名は使わない)
pub(crate) fn builtin(name: &str) -> Option<&'static GenreDef> {
    BUILTIN_DEFS.iter().find(|d| d.id.as_str() == name)
}

/// 登録簿: 組み込みの後にデータのジャンル (段 4f)。最初に引いたときに作り、その後は変わらない
static REGISTRY: std::sync::OnceLock<Vec<GenreDef>> = std::sync::OnceLock::new();

/// 組み込みのジャンル (登録簿の順)。作曲の中とテストが回す一覧
pub const GENRES: [Genre; BUILTIN.len()] = {
    let mut v = [Genre::House; BUILTIN.len()];
    let mut i = 0;
    while i < v.len() {
        v[i] = BUILTIN[i].genre.unwrap();
        i += 1;
    }
    v
};

/// 登録されているジャンル (表示の順)
pub fn genres() -> &'static [GenreDef] {
    REGISTRY.get_or_init(|| BUILTIN.into())
}

impl GenreDef {
    /// 作曲した譜面のジャンル (作曲の中だけで使う。作曲した譜面のジャンルは必ず登録簿にある)
    pub(crate) fn of_score(s: &crate::score::Score) -> &'static GenreDef {
        find_genre(s.genre.as_str()).expect("作曲した譜面のジャンルは登録簿にある")
    }
}

/// 組み込みのジャンルの登録簿の項目 (公開の入口は `Genre` と `&GenreDef` のどちらでも受ける)
impl From<Genre> for &'static GenreDef {
    fn from(g: Genre) -> &'static GenreDef {
        g.def()
    }
}

/// 名前か別名 (大文字小文字を区別しない) でジャンルを引く
pub fn find_genre(name: &str) -> Option<&'static GenreDef> {
    let l = name.to_ascii_lowercase();
    genres()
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
    genres()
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
            assert_eq!(Genre::of(d.id), d.genre);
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
