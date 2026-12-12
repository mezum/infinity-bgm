//! ジャンルの登録簿 (docs/plugins.md の段 1)。GUI のトグル・CLI の `--genre`・再開ファイル・テストは、
//! ジャンルの一覧・名前・表示名・別名をここから引く (`Genre` の enum の一覧を直接使わない)。
//! いまは組み込みの 11 ジャンルの静的な表。第三者のジャンル (データ・プラグイン) は段 4 でここに足す

use crate::score::Genre;

/// 登録簿の 1 ジャンル
#[derive(Debug)]
pub struct GenreDef {
    /// CLI・譜面での名前 (`genre:` に書く綴り)
    pub id: &'static str,
    /// GUI の表示名
    pub label: &'static str,
    /// 別名 (CLI の `--genre` と譜面で受け付ける)
    pub aliases: &'static [&'static str],
    /// 作曲の実体 (組み込みのジャンル)
    pub genre: Genre,
}

const fn def(
    id: &'static str,
    label: &'static str,
    aliases: &'static [&'static str],
    genre: Genre,
) -> GenreDef {
    GenreDef {
        id,
        label,
        aliases,
        genre,
    }
}

/// 表示の順 (テンポ順。生成テンポの範囲の中央が遅い順。近いもの同士が重ねて繋がる)。この並びは乱数の結果を決める
/// (`next_genre` は候補を順に回して重みの区間を選ぶ。docs/plugins.md 1.5) ので、足すときは既存の並びを変えない位置に
#[rustfmt::skip]
static REGISTRY: [GenreDef; 11] = [
    def("synthwave", "Synthwave", &["outrun", "retrowave"], Genre::Synthwave),
    def("nudisco", "Nu-Disco", &["nu-disco", "disco"], Genre::NuDisco),
    def("deephouse", "Deep House", &["deep-house"], Genre::DeepHouse),
    def("house", "House", &[], Genre::House),
    def("techno", "Techno", &[], Genre::Techno),
    def("edm", "EDM", &[], Genre::Edm),
    def("trance", "Trance", &[], Genre::Trance),
    def("dubstep", "Dubstep", &[], Genre::Dubstep),
    def("psytrance", "Psytrance", &["psy", "psy-trance"], Genre::Psytrance),
    def("chiptune", "Chiptune", &[], Genre::Chiptune),
    def("eurobeat", "Euro Beat", &["euro-beat"], Genre::Eurobeat),
];

/// 登録されているジャンル (表示の順)
pub fn genres() -> &'static [GenreDef] {
    &REGISTRY
}

/// 名前か別名 (大文字小文字を区別しない) でジャンルを引く
pub fn find_genre(name: &str) -> Option<&'static GenreDef> {
    let l = name.to_ascii_lowercase();
    REGISTRY
        .iter()
        .find(|d| d.id == l || d.aliases.contains(&l.as_str()))
}

/// CLI の `--genre` の値。知らない名前は一覧を添えたエラー
pub fn parse_genre(s: &str) -> Result<&'static GenreDef, String> {
    find_genre(s).ok_or_else(|| format!("未知のジャンル '{s}' ({})", genre_names(" / ")))
}

/// ジャンルの名前を区切りで繋いだもの (ヘルプ・エラーメッセージ用)
pub fn genre_names(sep: &str) -> String {
    REGISTRY.iter().map(|d| d.id).collect::<Vec<_>>().join(sep)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_names_and_aliases() {
        for d in genres() {
            assert_eq!(find_genre(d.id).unwrap().id, d.id);
            for a in d.aliases {
                assert_eq!(find_genre(a).unwrap().id, d.id);
            }
        }
        assert_eq!(find_genre("Deep-House").unwrap().id, "deephouse");
        let e = parse_genre("nosuch").unwrap_err();
        assert!(
            e.contains("'nosuch'") && e.contains("synthwave / nudisco / "),
            "{e}"
        );
        assert_eq!(
            genres().iter().map(|d| d.genre).collect::<Vec<_>>(),
            crate::GENRES
        );
    }
}
