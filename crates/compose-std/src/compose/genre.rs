//! ジャンルの登録簿 (docs/plugins.md の段 1)。GUI のトグル・CLI の `--genre`・再開ファイル・テストは、
//! ジャンルの一覧・名前・表示名・別名をここから引く (`Genre` の enum の一覧を直接使わない)。
//! 組み込みのジャンルの静的な表 (+ 段 4f のデータのジャンル)。第三者のジャンル (データ・プラグイン) は段 4 でここに足す。
//! 譜面 (ibgm-core) が持つのは名前 ([`GenreId`]) だけで、作曲の中は組み込みのジャンルを enum ([`Genre`]) のまま使う。
//! 組み込みのジャンルの値 (`DEF`) はジャンルの crate (crates/genres/*) にあり、表 `BUILTIN` と一覧 `GENRES` は入口の crate
//! `ibgm-compose` が持つ ([`builtin_defs`] で引く)。ジャンルのファイルは `super::…` でこのモジュールの項目 (下の `pub use` を含む) を使う
// ジャンルのファイルは全項目を書いていても `..GenreDef::DEFAULT` などで終える (後から項目を足してもファイルを触らない)
#![allow(clippy::needless_update)]

pub use super::Part;
pub use super::ending::{IntroKind, OutroKind};
pub use super::form::{Arc, DanceForm, FormDef, GapFill, Shape, Valley};
pub use super::harmony::{HarmonyDef, Lift};
pub use super::inversion::Inversion;
pub use super::rhythm::{BACK, CLAP, HAT8, HAT16, KEEP, OFF, OFF2, RhythmDef};
pub use super::sound::chains::{ChainDef, Echo, Mo, Tex};
pub use super::sound::lead_layers;
pub use super::sound::vary::VaryDef;
pub use super::sound::{
    Arp, Backbeat, Bass, Chords, ClassicSound, DrumMix, KickTune, Lead, Motion, Perc, SoundDef,
    Voice,
};
pub use super::transition::TransitionDef;
pub use super::{ArrangeDef, Builder, Family, Plan, ProgDef, Sec, Tease};
pub use crate::score::Draft;
pub use crate::score::GenreId;
pub use crate::score::Scale;

pub mod data;
pub use data::{genre_errors, load_genres};

/// 組み込みのジャンル (作曲の中の分岐に使う)。enum の番号は乱数の種に混ぜている (`mixed_seed`) ので、
/// 足すときは末尾に足す (途中に入れると既存のジャンルの曲が変わる)。一覧・名前・表示名は登録簿 ([`genres`]) が持つ
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    PianoHouse,
    Uplifting,
    Bigroom,
    Eurobeat,
    Chiptune,
    PeakTime,
    DeepHouse,
    MelodicDubstep,
    Synthwave,
    NuDisco,
    Psytrance,
    ProgHouse,
    Euphoric,
    JCore,
    ElectroHouse,
    TechHouse,
    HappyHardcore,
    AcidTechno,
    FutureHouse,
    FrenchHouse,
    Rawstyle,
    FutureBass,
    HardTechno,
    AcidHouse,
    Gabber,
    DetroitTechno,
    Trap,
    UkHardcore,
    MinimalTechno,
    BreakbeatHardcore,
}

impl Genre {
    /// 登録簿の項目 (ジャンルごとの値)。組み込みの表から引く (登録簿を引くと、データのジャンルを足す前に登録簿が決まってしまう)
    pub fn def(self) -> &'static GenreDef {
        builtin_defs()
            .iter()
            .find(|d| d.genre == Some(self))
            .unwrap()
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

/// ジャンルのファイルが `backing` を書くための名前 (`super::BackingDef` など)
pub use super::backing::{
    BackingDef, KEEP as SAME,
    Voicing::{Block, Spread, Stride},
};

/// 登録簿の 1 ジャンル。名前と、作曲が読むジャンルごとの値 (docs/plugins.md 3.4 の「ジャンル」の層)
#[derive(Debug, Clone)]
pub struct GenreDef {
    /// CLI・譜面での名前 (`genre:` に書く綴り)
    pub id: GenreId,
    /// GUI の表示名
    pub label: &'static str,
    /// GUI のタグを押すと出る特徴の説明 (改行で区切る。空は説明なし。データのジャンルは空)
    pub blurb: &'static str,
    /// 別名 (CLI の `--genre` と譜面で受け付ける)
    pub aliases: &'static [&'static str],
    /// 組み込みのジャンル (作曲の中の enum)。None は組み込みでないジャンル (段 4f のデータのジャンル)
    pub genre: Option<Genre>,
    /// GUI の系統 (トグルのまとまり。作曲には使わない。`family` とは別)
    pub group: Group,
    /// 乱数の種に混ぜる値 (`mixed_seed`)。組み込みは enum の番号 + 1 (変えると既存の曲が変わる。docs/plugins.md 1.5)
    pub seed_salt: u64,
    /// 生成テンポの範囲 (BPM)。ジャンルの典型的なテンポ (出典は docs/genres.md の「生成テンポ」)。
    /// テンポ域が離れたジャンルの間は重ねない繋ぎになる (`next_genre`)
    pub bpm: (f64, f64),
    /// 系統 (構成の文法と編曲の骨組み)
    pub family: Family,
    /// スケールの重み。全体が暗く偏らないよう、トランスとユーロビート以外は長調系を半分以上にする (docs/harmony.md 8 章)
    pub scales: &'static [(Scale, f64)],
    /// 明るさの設定で使うスケール (ジャンルの文法で成立するもの。`mood_scales` の段階の表からこれに含まれるものを残す)
    pub mood_scales: &'static [Scale],
    /// マスター音量 (ジャンル間で RMS を揃える。検証用テストの数値を見て決めた)
    pub master_volume: f32,
    /// 曲名のテーマの重み (`title::theme_weight`。無いテーマは共通の既定値)
    pub themes: &'static [(&'static str, f64)],
    /// 曲の勢い (題名の `Feel`) のジャンルの分の下駄
    pub feel_energy: f64,
    /// 主題 (ドロップ・サビ・主題 A のメロディ) の作り方 (melody.rs の `ThemeDef`)
    pub theme: super::melody::ThemeDef,
    /// 主旋律のキメ・最高潮にコードの 7 度・9 度を置く確率 (melody.rs の `peak_tensions`。docs/melody.md 6.22)。0 は置かない
    pub peak_tension: f64,
    /// 構成の確率 (form.rs)
    pub form: FormDef,
    /// ベース・リズムの表 (rhythm.rs)
    pub rhythm: RhythmDef,
    /// 和声の表 (harmony.rs)
    pub harmony: HarmonyDef,
    /// コード進行の素材 (compose.rs の `progs`)
    pub progs: ProgDef,
    /// 音色の表 (sound.rs)
    pub sound: SoundDef,
    /// 編曲の型 (arrange.rs の `dance_section`、compose.rs の `compose_melody`)
    pub arrange: ArrangeDef,
    /// 展開の変わり目の FX の確率 (transition.rs)
    pub transition: TransitionDef,
    /// 空いている境界の FX とスロー (transition.rs の `space`・`throws`)。None は置かない
    pub space: Option<&'static super::transition::SpaceDef>,
    /// ジャンルのファイルが持つ手続き (None は系統の既定)
    pub hooks: Hooks,
    /// バッキングのリズムの型・鳴らし方・メロディとの関係 (backing.rs。None は今までの型のまま)
    pub backing: Option<&'static super::backing::BackingDef>,
    /// サビの進行のループをブレイク・アウトロでもそのまま回す (ブレイクの和声リズムを倍にしない・アウトロを主和音と平行調の
    /// 行き来にしない)。french-house (docs/genres/french-house.md 11 章)。false は今まで通り
    pub chord_loop: bool,
    /// 漸進型 (`Shape::Progressive`) の最後の山の前のブレイクを 8 小節にする曲の長さの上限 (秒。ブレイクを 8 小節にしたときの
    /// 長さ)。これより短い曲は 8 小節、長い曲は谷の種類のまま (8 小節を引いたら 16)。0 は使わない (谷の種類のまま)。
    /// prog-house (docs/genres/prog-house.md 13 章。form.rs の `fit_last_break`)
    pub short_break: f64,
    /// 曲ごとの型違い (別の定義, 確率)。この確率で、この曲だけ別の定義 (同じジャンルの構成違いなど) で作る。乱数は専用の
    /// 系列 "genre-variant" (None のジャンルは引かない)。synthwave の器楽型 (docs/genres/synthwave.md 11.3)
    pub variant: Option<(&'static GenreDef, f64)>,
    /// ジャンルが宣言する構成の雛形 (重みつき。form.rs の `from_templates`、docs/form_per_genre.md)。空は `form` の確率で生成
    /// (今まで通り)。`FormDef` に置かないのは、ジャンルの crate の `FormDef` が `..DEFAULT` で終わっていないため
    pub form_templates: &'static [super::form::FormTemplate],
    /// 曲頭のセットアップ (8 小節) の中身 (ユーザーの決定 1。docs/form_per_genre.md 0 章)。既定はドラムと主音のベースだけ (今まで通り)
    pub setup: super::ending::SetupDef,
    /// セットアップのリズムの役 (キック・ハット・クラップ・ベース) を、続くセクション (雛形の行) の `plays` に合わせる (無い役は
    /// 鳴らさない。キックが無ければ `setup.pad` のパッドを頭から)。アウトロの行がキックを抜くなら終わりの合図のキックも鳴らさない。
    /// future-bass・trap の共通のハーフタイム (`parts::future_bass`) はセットアップ・イントロ・アウトロも 4 つ打ちにしない
    /// (issue #5〜#9・#15。docs/form_per_genre.md 19 章)。既定 false は今まで通り
    pub setup_follow: bool,
    /// ドロップの直前の全体の無音の上限 (拍。ユーザーの決定 2)。既定 2、ジャンルの表に 1 小節の無音があるジャンルは 4
    pub silence_max: u8,
    /// 漸進型・グルーヴ型で、ビルドを通らない山の前 (ヴァース / ブレイク → ドロップ、8 小節以上) の最後の 4 小節に短いスネアロール
    /// (4 分 → 32 分) を置く (arrange.rs の `dance_section` の末尾)。false はロールの代わりに最後の 1 小節のフィルだけ
    /// (ヴァースは今の `fills`、ブレイクにも 1 小節のフィル)。既定 true (今まで通り)。表にスネアロールの溜めの無いジャンル
    /// (acid-house・deep-house・french-house・nu-disco、GitHub の issue #1〜#4)
    pub groove_roll: bool,
}

impl GenreDef {
    /// 既定値。ジャンルのファイルは `..GenreDef::DEFAULT` で終え、部品も `..SoundDef::DEFAULT` などで終える (足す見込みの高い部品)。
    /// 共通の処理に項目を足すときは、ここ (と部品の `DEFAULT`) に「足す前と同じ出力」になる値を書けば、ジャンルのファイルを
    /// 触らずに済む (docs/compose_parallel.md)。名前・テンポ・系統・必須の候補は置き場所の値で、ジャンルは必ず書く
    pub const DEFAULT: GenreDef = GenreDef {
        id: GenreId::new(""),
        label: "",
        blurb: "",
        aliases: &[],
        genre: None,
        group: Group::Other,
        seed_salt: 0,
        bpm: (120.0, 130.0),
        family: Family::Dance,
        scales: &[],
        mood_scales: &[],
        master_volume: 1.0,
        themes: &[],
        feel_energy: 0.0,
        theme: super::melody::ThemeDef::DEFAULT,
        peak_tension: 0.0,
        form: FormDef::DEFAULT,
        rhythm: RhythmDef::DEFAULT,
        harmony: HarmonyDef::DEFAULT,
        progs: ProgDef::DEFAULT,
        sound: SoundDef::DEFAULT,
        arrange: ArrangeDef::DEFAULT,
        transition: TransitionDef::DEFAULT,
        space: None,
        hooks: Hooks::NONE,
        backing: None,
        chord_loop: false,
        short_break: 0.0,
        variant: None,
        form_templates: &[],
        setup: super::ending::SetupDef::DRUMS,
        setup_follow: false,
        silence_max: 2,
        groove_roll: true,
    };
}

/// GUI でジャンルのトグルをまとめる系統 (並びは表示の順)。データのジャンルは `group:` を省くと「その他」
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    House,
    Techno,
    Trance,
    Bass,
    Hardcore,
    Retro,
    #[default]
    Other,
}

impl Group {
    /// GUI の表示名
    pub fn label(self) -> &'static str {
        match self {
            Group::House => "ハウス系",
            Group::Techno => "テクノ系",
            Group::Trance => "トランス系",
            Group::Bass => "ベース・EDM 系",
            Group::Hardcore => "ハードコア系",
            Group::Retro => "レトロ・ポップ系",
            Group::Other => "その他",
        }
    }
}

/// 登録簿のジャンルを系統ごとにまとめたもの (系統の順、中は登録簿の順。ジャンルの無い系統は出さない)
pub fn genres_by_group() -> Vec<(Group, Vec<&'static GenreDef>)> {
    let mut v: Vec<(Group, Vec<&'static GenreDef>)> = vec![];
    for d in genres() {
        match v.iter_mut().find(|(g, _)| *g == d.group) {
            Some((_, l)) => l.push(d),
            None => v.push((d.group, vec![d])),
        }
    }
    v.sort_by_key(|(g, _)| *g);
    v
}

/// ジャンルのファイルが持つ手続き。どれも None なら系統の既定の作り方になる
#[derive(Debug, Clone, Default)]
pub struct Hooks {
    /// 上物 (音程のあるパート) のトラックの定義。引数はゴーストキック (`kick_sc`) の有無。
    /// None は既定の音色の型 (sound.rs の `bass`・`pad`・`chords`・`arp`・`leads`)
    pub tracks: Option<fn(&mut Builder, &Plan, bool)>,
    /// 4 つ打ちで組んだ編曲 (セクションの配置・変わり目・アクセント) に手を入れる (ドラムの刻みの変種を選ぶ前)
    pub rework: Option<fn(&mut Builder, &Plan)>,
    /// 編曲の後、主旋律を置く前 (`generate`)
    pub arranged: Option<fn(&mut Builder, &Plan)>,
    /// ミックス (ステレオ・バランス・スウィング・ギャップ) の後、強弱を付ける前
    pub mixed: Option<fn(&mut Builder, &Plan)>,
    /// 譜面にした後 (マスターの音量の補正など)
    pub finish: Option<fn(&mut Draft, &Plan)>,
    /// ダンス系のヴァースの上物 (コード・パッド・アルペジオ)。None は既定 (コードとパッド)
    pub verse: Option<fn(&mut Builder, &Plan, &Sec)>,
    /// ダンス系のドロップ・リフの上物 (引数は山のブロックの頭)。None は既定 (コード・パッド・アルペジオ)
    #[allow(clippy::type_complexity)]
    pub drop: Option<fn(&mut Builder, &Plan, &Sec, Option<u32>)>,
    /// ダンス系のビルド (ロールの前) の上物。None は足さない
    pub build: Option<fn(&mut Builder, &Plan, &Sec)>,
    /// 楽器系の音源 (鍵盤・ストリングス・ギター) を足す / 差し替える (編曲の後。引数は "instruments" の乱数。
    /// 判断ごとに必ず 1 回引く)。None は足さない
    pub instruments: Option<fn(&mut Builder, &Plan, &mut crate::compose::Rng)>,
    /// 展開の直前の合いの手 (`transition::orch_fills`) の音のトラック `orch` を足す。None は足さない
    pub orch: Option<fn(&mut Builder)>,
}

impl Hooks {
    /// どれも None (系統の既定の作り方)
    pub const NONE: Hooks = Hooks {
        tracks: None,
        rework: None,
        arranged: None,
        mixed: None,
        finish: None,
        verse: None,
        drop: None,
        build: None,
        instruments: None,
        orch: None,
    };
}

unsafe extern "Rust" {
    /// 組み込みのジャンルの表 (登録簿の順)。入口の crate `ibgm-compose` (crates/compose/src/lib.rs) が `#[unsafe(no_mangle)]` で
    /// 定義する。共通の処理はジャンルの crate に依存できない (ジャンルの crate が共通の処理に依存する) ので、リンクのときに繋ぐ
    /// (docs/compose_split_plan.md 5.3)
    safe fn ibgm_builtin_genres() -> &'static [GenreDef];
}

/// 組み込みのジャンル (データのジャンルが部品を名前で借りる先。登録簿を作る前にも引ける)
pub fn builtin_defs() -> &'static [GenreDef] {
    ibgm_builtin_genres()
}

/// 組み込みのジャンルを名前か別名で引く (別名: id をハイフン入りに揃える前の名前 `deephouse` などで書いたデータのジャンルも読む)
pub fn builtin(name: &str) -> Option<&'static GenreDef> {
    builtin_defs()
        .iter()
        .find(|d| d.id.as_str() == name || d.aliases.contains(&name))
}

/// 登録簿: 組み込みの後にデータのジャンル (段 4f)。最初に引いたときに作り、その後は変わらない
static REGISTRY: std::sync::OnceLock<Vec<GenreDef>> = std::sync::OnceLock::new();

/// 登録されているジャンル (表示の順)
pub fn genres() -> &'static [GenreDef] {
    REGISTRY.get_or_init(|| builtin_defs().to_vec())
}

impl GenreDef {
    /// 作曲した譜面のジャンル (作曲の中だけで使う。作曲した譜面のジャンルは必ず登録簿にある)
    pub fn of_score(s: &crate::score::Draft) -> &'static GenreDef {
        find_genre(s.genre.as_str()).expect("作曲した譜面のジャンルは登録簿にある")
    }

    /// 乱数の系列の名前に混ぜるジャンルの名前。id をハイフン入りに揃える前の名前のまま (変えると既存の曲が変わる)。
    /// 新しく足すジャンルは id のまま
    pub fn rng_name(&self) -> &str {
        match self.genre {
            Some(Genre::NuDisco) => "nudisco",
            Some(Genre::DeepHouse) => "deephouse",
            Some(Genre::PianoHouse) => "pianohouse",
            Some(Genre::PeakTime) => "peaktime",
            Some(Genre::Bigroom) => "bigroom",
            Some(Genre::MelodicDubstep) => "melodicdubstep",
            Some(Genre::ProgHouse) => "proghouse",
            Some(Genre::JCore) => "jcore",
            _ => self.id.as_str(),
        }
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

/// 共通の処理だけの単体の検査 (`cargo test -p ibgm-compose-std`) は入口の crate をリンクしないので、組み込みのジャンルを空にする
#[cfg(test)]
mod no_builtin {
    #[unsafe(no_mangle)]
    fn ibgm_builtin_genres() -> &'static [super::GenreDef] {
        &[]
    }
}
