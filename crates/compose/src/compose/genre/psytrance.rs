//! ジャンル psytrance の値 (登録簿の項目。docs/plugins.md 3.4)

use super::{Family, FormDef, Genre, GenreDef, GenreId};
use crate::score::Scale::{self, *};

pub(super) const DEF: GenreDef = GenreDef {
    id: GenreId::new("psytrance"),
    label: "Psytrance",
    aliases: &["psy", "psy-trance"],
    genre: Genre::Psytrance,
    seed_salt: 11,
    // 本来 138〜148 (full-on は 140〜148)。配信向けにプログレッシブ寄り (136〜140) を中心にした帯。
    // トランス・ダブステップ・チップチューンと OVERLAP_STEP 以内で重なる (docs/genres.md「サイケデリックトランス」)
    bpm: (136.0, 145.0),
    family: Family::Dance,
    // 短調とフリギア (bII の不穏さ) が主。ゴアの明るい曲として長調も少し
    scales: &[
        (Scale::Minor, 0.5),
        (Scale::Phrygian, 0.35),
        (Scale::Major, 0.15),
    ],
    // 長調まで (リディアの浮遊感は合わない。docs/new_genres.md 7 の 8)
    mood_scales: &[Major, Mixolydian, Dorian, Minor, Phrygian],
    master_volume: 1.35,
    // 宇宙・幻想・自然 (ゴアの森と浜)・電脳
    themes: &[
        ("space", 2.5),
        ("fantasy", 1.8),
        ("nature", 1.5),
        ("cyber", 1.2),
    ],
    form: FormDef {
        // DJ 向けにイントロを長めに (16 小節が多い)
        intro: (0.1, 0.4, 0.5),
    },
};
