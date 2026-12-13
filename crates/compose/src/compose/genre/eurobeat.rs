//! ジャンル eurobeat の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{CLAP, Family, FormDef, GapFill, Genre, GenreDef, GenreId, HarmonyDef, OFF, RhythmDef};
use crate::score::Scale::{self, *};

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("eurobeat"),
    label: "Euro Beat",
    aliases: &["euro-beat"],
    genre: Genre::Eurobeat,
    seed_salt: 4,
    bpm: (150.0, 160.0),
    family: Family::Euro,
    scales: &[(Scale::Minor, 0.7), (Scale::Major, 0.3)],
    mood_scales: &[Major, Mixolydian, Dorian, Minor],
    master_volume: 1.09,
    // 速さ・夜の街・熱さ
    themes: &[
        ("race", 2.2),
        ("city", 2.0),
        ("action", 1.5),
        ("cyber", 1.0),
        ("sports", 1.0),
    ],
    form: FormDef {
        intro: (0.15, 0.6, 0.25),
        gap: 0.25,
        gap_fills: &[(GapFill::Snare, 0.7), (GapFill::Swell, 0.3)],
        long_swell: false,
        dance: None,
    },
    rhythm: RhythmDef {
        // 裏打ち (オフビート) が基本。オクターブ系は時々
        bass: &[
            "bass_off",
            "bass_off",
            "bass_off",
            "bass_off",
            "bass_off",
            "bass_off",
            "bass_oct",
            "bass_gallop",
            "bass_oct16",
        ],
        sparse: &["bass_off", "bass_off", "bass_pump"],
        dense: ("bass_oct16", "bass_gallop"),
        fill: 0.7,
        accent_scale: 1.0,
        accents: &[("8th", 0.35), ("332", 0.35), ("half332", 0.3)],
        drums: Some([
            &["euro_hat"],
            &["four"],
            CLAP,
            OFF,
            &["backbeat", "perc_euro2"],
        ]),
    },
    harmony: HarmonyDef {
        hook_shapes: &[("loop", 0.6), ("push", 0.4)],
        colors: &[("secondary dominant", 0.7), ("V+", 0.3)],
        dim: 0.08,
        sus: 0.3,
        // ユーロビート・チップチューン: B メロらしい進行 (サブドミナント / vi 始まり、下降、ii–V、V で終わる)
        builds: &[
            ("rising", 0.25),
            ("descending", 0.25),
            ("contrast", 0.2),
            ("subdominant hold", 0.1),
            ("fifths", 0.1),
            ("cliche", 0.1),
        ],
    },
};
