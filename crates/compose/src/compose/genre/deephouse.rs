//! ジャンル deephouse の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{Family, FormDef, Genre, GenreDef, GenreId};
use crate::score::Scale::{self, *};

pub(super) const DEF: GenreDef = GenreDef {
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
    form: FormDef {
        // DJ 向けにイントロを長めに (ミックスの間に溶け込ませる)
        intro: (0.1, 0.5, 0.4),
    },
};
