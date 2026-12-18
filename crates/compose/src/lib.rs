//! ibgm-compose: アルゴリズム作曲の入口 (公開の面と、組み込みのジャンルの表)。
//! 中身は共通の処理 `ibgm-compose-std` (crates/compose-std) とジャンルの crate (crates/genres/<id>) にあり、ここは公開の面の
//! 再エクスポートと、全ジャンルに依存して組み込みのジャンルの表 [`BUILTIN`] を作るだけ。作曲の検査 (全ジャンル共通・
//! ジャンル専用・ダイジェスト・描画) もこの crate のテスト (`src/compose/tests/`)。docs/compose_split_plan.md 5.3

pub use ibgm_compose_std::*;

/// 表示の順 (テンポ順。生成テンポの範囲の中央が遅い順。近いもの同士が重ねて繋がる)。この並びは乱数の結果を決める
/// (`next_genre` は候補を順に回して重みの区間を選ぶ。docs/plugins.md 1.5) ので、足すときは既存の並びを変えない位置に。
/// const なのは [`GENRES`] (const) を作るため。実体は登録簿 (`REGISTRY`) の 1 つだけ
#[allow(clippy::large_const_arrays)]
const BUILTIN: [GenreDef; 30] = [
    genre_synthwave::synthwave::DEF,
    genre_nu_disco::nudisco::DEF,
    genre_deep_house::deephouse::DEF,
    genre_piano_house::pianohouse::DEF,
    genre_peak_time::peaktime::DEF,
    genre_big_room::bigroom::DEF,
    genre_uplifting::uplifting::DEF,
    genre_melodic_dubstep::melodicdubstep::DEF,
    genre_psytrance::psytrance::DEF,
    genre_chiptune::chiptune::DEF,
    genre_eurobeat::eurobeat::DEF,
    // 足したジャンルは末尾に (既存の並びを変えない)
    genre_prog_house::proghouse::DEF,
    genre_euphoric::euphoric::DEF,
    genre_j_core::jcore::DEF,
    genre_electro_house::electro_house::DEF,
    genre_tech_house::tech_house::DEF,
    genre_happy_hardcore::happy_hardcore::DEF,
    genre_acid_techno::acid_techno::DEF,
    genre_future_house::future_house::DEF,
    genre_french_house::french_house::DEF,
    genre_rawstyle::rawstyle::DEF,
    genre_future_bass::future_bass::DEF,
    genre_hard_techno::hard_techno::DEF,
    genre_acid_house::acid_house::DEF,
    genre_gabber::gabber::DEF,
    genre_detroit_techno::detroit_techno::DEF,
    genre_trap::trap::DEF,
    genre_uk_hardcore::uk_hardcore::DEF,
    genre_minimal_techno::minimal_techno::DEF,
    genre_breakbeat_hardcore::breakbeat_hardcore::DEF,
];

/// 組み込みのジャンル (データのジャンルが部品を名前で借りる先。登録簿を作る前にも引ける)
static BUILTIN_DEFS: [GenreDef; BUILTIN.len()] = BUILTIN;

/// 共通の処理 (ibgm-compose-std の `genre::builtin_defs`) が引く組み込みのジャンルの表。共通の処理はジャンルの crate に
/// 依存できないので、名前 (シンボル) で繋ぐ
#[unsafe(no_mangle)]
fn ibgm_builtin_genres() -> &'static [GenreDef] {
    &BUILTIN_DEFS
}

/// 組み込みのジャンル (登録簿の順)。作曲の中とテストが回す一覧
pub const GENRES: [Genre; BUILTIN.len()] = {
    let mut v = [Genre::PianoHouse; BUILTIN.len()];
    let mut i = 0;
    while i < v.len() {
        v[i] = BUILTIN[i].genre.unwrap();
        i += 1;
    }
    v
};

// 検査の中のコードの `crate::score::…`・`crate::render(…)`・`crate::Rendered` をそのまま通す
#[cfg(test)]
use ibgm_core::{Rendered, fx, synth, test_jobs};

/// 検査は配線に下ろす前の作曲のまとまりを見る (docs/node_graph.md 9 章の段 2): 検査の中の `Score` は [`ibgm_core::draft::Draft`]、
/// `generate` は `generate_draft` (既定の Options の曲は使い回す。下の [`generate`])、`crate::render(…)` は下ろしてから描く
#[cfg(test)]
mod score {
    pub use ibgm_core::score::Draft as Score;
    pub use ibgm_core::score::*;
}
#[cfg(test)]
mod render {
    pub use ibgm_core::render::*;
    /// 作曲のまとまりを下ろしてから組む描画器
    pub struct Renderer;
    impl Renderer {
        #[allow(clippy::new_ret_no_self)]
        pub fn new(d: &ibgm_core::draft::Draft) -> Result<ibgm_core::render::Renderer, String> {
            ibgm_core::render::Renderer::new(&d.lower()?)
        }
    }
}
#[cfg(test)]
fn render(d: &ibgm_core::draft::Draft) -> Result<Rendered, String> {
    ibgm_core::render(&d.lower()?)
}

/// 作曲の検査 (`compose::tests`)。crate を分ける前と同じ道 (`crate::compose::…`) で共通の処理とジャンルを引けるようにする
// 共通の処理の `compose` (隠した再エクスポート) をテストの中だけこのモジュールで置き換える
#[cfg(test)]
#[allow(hidden_glob_reexports)]
mod compose {
    pub(crate) use ibgm_compose_std::compose::*;
    /// 検査の `generate` (`generate_draft`)。既定の `Options` の曲は、プロセスの中で (ジャンル, seed) ごとに 1 回だけ作曲して
    /// 写しを返す (多くの検査が同じ曲を作り直していた)。同じ曲を作曲中なら終わるまで待つ。作曲は (ジャンル, seed, Options) で決まる。
    /// 使い回す曲は 1 プロセスで数千曲あり、写しの分だけ常駐メモリが増える
    pub(crate) fn generate(
        genre: impl Into<&'static GenreDef>,
        seed: u64,
        opts: &Options,
    ) -> ibgm_core::draft::Draft {
        use std::sync::{Arc, Mutex, OnceLock};
        type Cell = Arc<OnceLock<ibgm_core::draft::Draft>>;
        static SONGS: Mutex<std::collections::BTreeMap<(usize, u64), Cell>> =
            Mutex::new(std::collections::BTreeMap::new());
        let genre: &'static GenreDef = genre.into();
        // 項目を足したらここも見直す (分解をすべての項目で書いておく)
        let Options {
            bpm,
            title,
            avoid_words,
            avoid_titles,
            after,
            mood,
        } = opts;
        if bpm.is_some()
            || title.is_some()
            || !avoid_words.is_empty()
            || !avoid_titles.is_empty()
            || after.is_some()
            || mood.is_some()
        {
            return generate_draft(genre, seed, opts);
        }
        let cell = SONGS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry((genre as *const GenreDef as usize, seed))
            .or_default()
            .clone();
        cell.get_or_init(|| {
            // 使い回すと「同じ seed で 2 回作ると同じ譜面」の検査が同じ写しどうしを比べて素通りになるので、
            // 初めての曲はここで 2 回作曲して比べる (使い回すすべての曲で決定性を見る)
            let d = generate_draft(genre, seed, opts);
            assert!(
                d == generate_draft(genre, seed, opts),
                "{} seed {seed}: 2 回作曲すると違う譜面",
                genre.id
            );
            d
        })
        .clone()
    }

    // 分ける前の compose.rs の非公開の `use` (ジャンル専用の検査が `use crate::compose::*` で拾っていたもの)
    #[allow(unused_imports)]
    pub(crate) use crate::score::{
        Chord, ChordBars, ChordProg, Clip, Curve, Follow, Instrument, KeyChange, Master, Meter,
        MeterChange, NoteSeq, Placement, Pos, Root, Scale, Score, Section, SectionKind,
        TempoChange, Track,
    };
    #[allow(unused_imports)]
    pub(crate) use ibgm_compose_std::compose::Part::*;
    #[allow(unused_imports)]
    pub(crate) use ibgm_compose_std::compose::melody::{BAR, Note, S16};
    #[allow(unused_imports)]
    pub(crate) use std::collections::BTreeMap;

    /// 公開の面 (入口の crate が出すもの)。全ジャンル共通の検査はここと `internals` だけから引く
    pub(crate) mod public {
        pub(crate) use super::generate;
        pub(crate) use crate::GENRES;
        pub(crate) use ibgm_compose_std::compose::public::*;
    }

    /// 登録簿と、ジャンルの crate のモジュール (ジャンル専用の検査が `crate::compose::genre::<名前>::…` で引く)
    #[allow(unused_imports)]
    pub(crate) mod genre {
        pub(crate) use genre_acid_house::acid_house;
        pub(crate) use genre_acid_techno::acid_techno;
        pub(crate) use genre_big_room::bigroom;
        pub(crate) use genre_breakbeat_hardcore::breakbeat_hardcore;
        pub(crate) use genre_chiptune::chiptune;
        pub(crate) use genre_deep_house::deephouse;
        pub(crate) use genre_detroit_techno::detroit_techno;
        pub(crate) use genre_electro_house::electro_house;
        pub(crate) use genre_euphoric::euphoric;
        pub(crate) use genre_eurobeat::eurobeat;
        pub(crate) use genre_french_house::french_house;
        pub(crate) use genre_future_bass::future_bass;
        pub(crate) use genre_future_house::future_house;
        pub(crate) use genre_gabber::gabber;
        pub(crate) use genre_happy_hardcore::happy_hardcore;
        pub(crate) use genre_hard_techno::hard_techno;
        pub(crate) use genre_j_core::jcore;
        pub(crate) use genre_melodic_dubstep::melodicdubstep;
        pub(crate) use genre_minimal_techno::minimal_techno;
        pub(crate) use genre_nu_disco::nudisco;
        pub(crate) use genre_peak_time::peaktime;
        pub(crate) use genre_piano_house::pianohouse;
        pub(crate) use genre_prog_house::proghouse;
        pub(crate) use genre_psytrance::psytrance;
        pub(crate) use genre_rawstyle::rawstyle;
        pub(crate) use genre_synthwave::synthwave;
        pub(crate) use genre_tech_house::tech_house;
        pub(crate) use genre_trap::trap;
        pub(crate) use genre_uk_hardcore::uk_hardcore;
        pub(crate) use genre_uplifting::uplifting;
        pub(crate) use ibgm_compose_std::compose::genre::*;
    }

    #[allow(unused_imports)]
    pub(crate) use crate::GENRES;

    mod tests;
}
