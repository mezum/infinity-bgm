//! ジャンル house の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{Family, FormDef, Genre, GenreDef, GenreId};
use crate::score::Scale::{self, *};

pub(super) const DEF: GenreDef = GenreDef {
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
    form: FormDef {
        intro: (0.2, 0.5, 0.3),
    },
};
