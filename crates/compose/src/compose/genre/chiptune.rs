//! ジャンル chiptune の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{Family, FormDef, GapFill, Genre, GenreDef, GenreId, HarmonyDef, RhythmDef};
use crate::score::Scale::{self, *};

pub(super) const DEF: GenreDef = GenreDef {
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
    form: FormDef {
        intro: (0.3, 0.6, 0.1),
        gap: 0.12,
        gap_fills: &[
            (GapFill::Snare, 0.5),
            (GapFill::Kick, 0.3),
            (GapFill::Swell, 0.2),
        ],
        long_swell: false,
        dance: None,
    },
    rhythm: RhythmDef {
        bass: &["bass_oct", "tri_arp", "tri_root5", "tri_walk"],
        sparse: &["tri_arp", "tri_walk", "tri_root5"],
        dense: ("bass_oct", "tri_arp"),
        fill: 0.5,
        accent_scale: 0.8,
        accents: &[("8th", 0.4), ("332", 0.3), ("stop", 0.3)],
        // 2A03 の 3 声のドラムの型 (`chip_section`)
        drums: None,
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("push", 0.4)],
        colors: &[
            ("borrowed bVI-bVII", 0.3),
            ("secondary dominant", 0.3),
            ("aug cliche", 0.2),
            ("V+", 0.2),
        ],
        dim: 0.15,
        sus: 0.35,
        builds: &[
            ("rising", 0.3),
            ("descending", 0.2),
            ("contrast", 0.15),
            ("fifths", 0.15),
            ("subdominant hold", 0.1),
            ("cliche", 0.1),
        ],
    },
};
