//! ジャンル trance の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{Family, FormDef, Genre, GenreDef, GenreId};
use crate::score::Scale::{self, *};

pub(super) const DEF: GenreDef = GenreDef {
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
    form: FormDef {
        intro: (0.2, 0.5, 0.3),
    },
};
