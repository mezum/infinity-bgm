//! ジャンル edm の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{Arc, DanceForm, Family, FormDef, Genre, GenreDef, GenreId};
use crate::score::Scale::{self, *};

pub(super) const DEF: GenreDef = GenreDef {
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
    form: FormDef {
        intro: (0.3, 0.5, 0.2),
        dance: Some(DanceForm {
            arcs: &[
                (Arc::Two, 0.3),
                (Arc::Three, 0.2),
                (Arc::Early, 0.25),
                (Arc::Rising, 0.2),
                (Arc::Epic, 0.05),
            ],
            verse16: 0.4,
            build16: 0.15,
            fake: 0.2,
            double: 0.3,
            tail_verse: 0.0,
            outro16: 0.4,
            half_draw: true,
        }),
    },
};
