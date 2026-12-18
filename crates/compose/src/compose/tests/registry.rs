//! 登録簿の検査 (crate を分ける前は compose-std の genre.rs の中。組み込みのジャンルの表 `BUILTIN` が入口の crate にあるので
//! ここへ移した。docs/compose_split_plan.md 5.3)

use crate::BUILTIN_DEFS;
use crate::compose::genre::*;
use crate::score::Score;

#[test]
fn registry_names_and_aliases() {
    for d in genres() {
        assert_eq!(find_genre(d.id.as_str()).unwrap().id, d.id);
        assert_eq!(Genre::of(d.id), d.genre);
        for a in d.aliases {
            assert_eq!(find_genre(a).unwrap().id, d.id);
        }
    }
    assert_eq!(find_genre("Deep-House").unwrap().id.as_str(), "deep-house");
    // id をハイフン入りに揃える前の名前は別名で引ける (古い譜面・設定・`--genre`)
    for (old, new) in [
        ("nudisco", "nu-disco"),
        ("deephouse", "deep-house"),
        ("pianohouse", "piano-house"),
        ("peaktime", "peak-time"),
        ("bigroom", "big-room"),
        ("melodicdubstep", "melodic-dubstep"),
        ("proghouse", "prog-house"),
        ("jcore", "j-core"),
    ] {
        assert_eq!(find_genre(old).unwrap().id.as_str(), new);
    }
    assert_eq!(Genre::of(GenreId::new("nosuch")), None);
    // 付け直す前の名前は受け付けない (別名を残さない)
    for old in ["edm", "house", "techno", "trance", "dubstep", "hardstyle"] {
        assert!(find_genre(old).is_none(), "{old}");
    }
    let e = parse_genre("nosuch").unwrap_err();
    assert!(
        e.contains("'nosuch'") && e.contains("synthwave / nu-disco / "),
        "{e}"
    );
}

/// id をハイフン入りに揃える前に書いた譜面 (`genre: deephouse`) と `--genre deephouse` は新しい名前のジャンルとして読む
#[test]
fn old_names_in_scores_and_args() {
    let y = include_str!("../../../../../examples/gen_deephouse.yaml");
    // 配線の譜面を作曲のまとまりに戻して見る
    let s = Score::lift(&ibgm_core::Score::from_yaml(y).unwrap()).unwrap();
    assert_eq!(s.genre.as_str(), "deephouse");
    assert_eq!(GenreDef::of_score(&s).id.as_str(), "deep-house");
    assert_eq!(Genre::of(s.genre), Some(Genre::DeepHouse));
    assert_eq!(crate::compose::After::of(&s).genre.as_str(), "deep-house");
    assert_eq!(genre_label(s.genre), "Deep House");
    assert_eq!(parse_genre("jcore").unwrap().id.as_str(), "j-core");
}

/// 組み込みのジャンルの種の塩 (`seed_salt`) が重ならない (新ジャンルの番号は統括が割り当てる。docs/compose_parallel.md)。
/// 重なると同じ seed で 2 つのジャンルが同じ乱数の系列になる
#[test]
fn builtin_seed_salts_unique() {
    for (i, a) in builtin_defs().iter().enumerate() {
        for b in &BUILTIN_DEFS[..i] {
            assert_ne!(
                a.seed_salt,
                b.seed_salt,
                "{} と {}",
                a.id.as_str(),
                b.id.as_str()
            );
        }
    }
}

/// 系統ごとのまとめ: 全ジャンルがちょうど 1 回、系統の順。組み込みは「その他」に落ちない
#[test]
fn registry_groups() {
    let g = genres_by_group();
    assert_eq!(g.iter().map(|x| x.1.len()).sum::<usize>(), genres().len());
    assert!(g.windows(2).all(|w| w[0].0 < w[1].0));
    let ids = |grp| {
        let x = g.iter().find(|x| x.0 == grp).unwrap();
        x.1.iter().map(|d| d.id.as_str()).collect::<Vec<_>>()
    };
    assert_eq!(
        ids(Group::Bass),
        [
            "big-room",
            "melodic-dubstep",
            "electro-house",
            "future-bass",
            "trap"
        ]
    );
    assert!(builtin_defs().iter().all(|d| d.group != Group::Other));
}
