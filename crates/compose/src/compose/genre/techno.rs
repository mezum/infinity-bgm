//! ジャンル techno の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{Family, FormDef, Genre, GenreDef, GenreId};
use crate::score::Scale::{self, *};

pub(super) const DEF: GenreDef = GenreDef {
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
    form: FormDef {
        // DJ 向けにイントロを長めに (16 小節が多い)
        intro: (0.1, 0.4, 0.5),
    },
};
