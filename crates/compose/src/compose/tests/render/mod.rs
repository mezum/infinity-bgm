//! 曲全体を描画する重いテスト。作曲だけのテストは `--skip tests::render` で、描画は `tests::render` で選ぶ。
//! 環境変数 `IBGM_GENRES=j-core,euphoric` で対象のジャンルを絞れる (`common::heavy_genres`。未指定なら全部。
//! 絞ったときはジャンルをまたぐ判定を飛ばして「飛ばした」と出す)。ジャンル専用の描画のテストは `genre/<名前>.rs`

mod sound;
mod stereo;
mod structure;
pub(super) mod timbre;

mod genre {
    mod acid_house;
    mod acid_techno;
    mod bigroom;
    mod breakbeat_hardcore;
    mod deephouse;
    mod detroit_techno;
    mod electro_house;
    mod euphoric;
    mod eurobeat;
    mod french_house;
    mod future_bass;
    mod future_house;
    mod gabber;
    mod happy_hardcore;
    mod hard_techno;
    pub(super) mod jcore;
    mod melodicdubstep;
    mod minimal_techno;
    mod nudisco;
    mod peaktime;
    mod pianohouse;
    mod proghouse;
    mod psytrance;
    mod rawstyle;
    mod synthwave;
    mod tech_house;
    mod trap;
    mod uk_hardcore;
    mod uplifting;
}
