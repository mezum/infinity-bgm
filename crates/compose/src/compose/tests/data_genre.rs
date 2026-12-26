//! データのジャンルの検査 (crate を分ける前は compose-std の genre/data.rs の中。組み込みのジャンルを引くので入口の crate へ
//! 移した。docs/compose_split_plan.md 5.3)

use crate::GENRES;
use crate::compose::genre::data::*;
use crate::compose::genre::{GenreDef, builtin};
use crate::compose::{Options, Part, form, plan_for};

pub(crate) const EXAMPLE: &str =
    include_str!("../../../../../examples/plugins/example/progressive/genres.yaml");
const PREFIX: &str = "example/progressive/";

/// 見本の progressive house を読む (エラー無し、試し作曲も通る)
pub(crate) fn example() -> &'static GenreDef {
    let mut e = vec![];
    let v = parse(EXAMPLE, "genres.yaml", PREFIX, &mut e);
    assert!(e.is_empty(), "{e:?}");
    assert_eq!(v.len(), 1);
    v[0].0
}

#[test]
fn data_genre_example() {
    let d = example();
    assert_eq!(d.id.as_str(), "example/progressive/progressive_house");
    assert!(d.genre.is_none() && d.seed_salt >= 1 << 63);
    assert_eq!(d.group, crate::compose::genre::Group::House);
    // 系統は省略でき、既定は「その他」
    let mut e = vec![];
    let v = parse(
        &EXAMPLE.replace("    group: house", "    #"),
        "genres.yaml",
        PREFIX,
        &mut e,
    );
    assert!(e.is_empty(), "{e:?}");
    assert_eq!(v[0].0.group, crate::compose::genre::Group::Other);
    trial(d).unwrap();
}

/// 雛形の無いジャンルの構成 (組み込みは全部が雛形なので、この道はデータのジャンルだけ): 見本を 4 つの型とフェイクドロップありに
/// 変えて、60 シードで 15 種以上の並び、イントロ 3 通り、セクションは 8 / 16 / 32 小節、2〜5 分。`generate` の譜面では
/// フェイクドロップだけがハーフタイム
#[test]
fn data_genre_forms() {
    use form::{Shape, Var};
    for shape in [
        Shape::DropBreak,
        Shape::Progressive,
        Shape::Groove,
        Shape::Song,
    ] {
        let mut d = example().clone();
        d.form.shape = shape;
        d.form.dance.as_mut().unwrap().fake = 0.3;
        let d: &'static GenreDef = Box::leak(Box::new(d));
        let mut kinds = std::collections::BTreeSet::new();
        let mut intros = std::collections::BTreeSet::new();
        let mut fakes = 0;
        for seed in 1..=60 {
            let p = plan_for(d, seed, &Options::default());
            let v: Vec<(Part, u32)> = p.secs.iter().map(|s| (s.part, s.bars)).collect();
            let id = format!("{shape:?} {seed}: {v:?}");
            assert_eq!(v[0], (Part::Setup, 8), "{id}");
            assert!(matches!(v.last(), Some((Part::Outro, 8 | 16))), "{id}");
            assert!(v.iter().all(|x| [8, 16, 32].contains(&x.1)), "{id}");
            assert!(v.iter().any(|x| x.0 == Part::Drop), "{id}");
            let sec = (p.bars + super::super::ending::TAIL) as f64 * 240.0 / p.bpm;
            assert!((120.0..=300.0).contains(&sec), "{id}: {sec} 秒");
            intros.insert(if v[1].0 == Part::Intro { v[1].1 } else { 0 });
            kinds.insert(v);
            if p.secs.iter().any(|x| x.var == Var::Fake) && fakes < 4 {
                fakes += 1;
                let half = super::structure::half_time_bars(&super::super::generate(
                    d,
                    seed,
                    &Options::default(),
                ));
                for x in p.secs.iter().filter(|x| x.part == Part::Drop) {
                    let n = (x.at..x.end()).filter(|b| half.contains(b)).count() as u32;
                    let want = if x.var == Var::Fake { x.bars } else { 0 };
                    assert_eq!(n, want, "{id}: {} 小節目のハーフタイム", x.at);
                }
            }
        }
        println!(
            "{shape:?}: 構成 {} 種、イントロ {intros:?}、フェイク {fakes}",
            kinds.len()
        );
        assert!(kinds.len() >= 15, "{shape:?}: 構成 {} 種", kinds.len());
        assert_eq!(intros.len(), 3, "{shape:?}: イントロ {intros:?}");
        assert_eq!(
            fakes > 0,
            shape == Shape::DropBreak,
            "{shape:?}: フェイク {fakes}"
        );
    }
}

/// 部品を借りる組み込みのジャンルは、ハイフン入りに揃える前の名前 (別名) でも引ける
#[test]
fn data_genre_borrows_by_alias() {
    for name in ["deephouse", "deep-house"] {
        let mut e = vec![];
        let y = EXAMPLE.replace("progs: uplifting", &format!("progs: {name}"));
        parse(&y, "genres.yaml", PREFIX, &mut e);
        assert!(e.is_empty(), "{name}: {e:?}");
    }
    assert_eq!(builtin("jcore").unwrap().id.as_str(), "j-core");
}

/// 組み込みのジャンルは検査を通る。外れた値はパニックせずエラーになる
#[test]
fn data_genre_rules() {
    for g in GENRES {
        check(g.def()).unwrap_or_else(|e| panic!("{g:?}: {e}"));
    }
    let bad = |from: &str, to: &str, want: &str| {
        assert!(EXAMPLE.contains(from), "{from}");
        let mut e = vec![];
        let v = parse(&EXAMPLE.replacen(from, to, 1), "t.yaml", PREFIX, &mut e);
        assert!(v.is_empty(), "{to}");
        assert!(e.len() == 1 && e[0].contains(want), "{to}: {e:?}");
    };
    // 範囲外
    bad("bpm: [125, 129]", "bpm: [125, 300]", "bpm");
    bad("pad2: 0.6", "pad2: 1.5", "pad2");
    // 重みが 0
    bad(
        "scales: [[minor, 0.6], [dorian, 0.25], [major, 0.15]]",
        "scales: [[minor, 0.0]]",
        "scales",
    );
    // 存在しない名前
    bad("theme: uplifting", "theme: nosuch", "nosuch");
    bad("progs: uplifting", "progs: nosuch", "nosuch");
    bad("lead_layers: uplifting", "lead_layers: nosuch", "nosuch");
    bad("setup_bass: bass_off", "setup_bass: nosuch", "nosuch");
    bad("preset: trance_pluck", "preset: me/x/nosuch", "nosuch");
    bad(
        "lead: [supersaw, trance]",
        "lead: [supersaw, nosuch]",
        "nosuch",
    );
    // 巨大な表
    let many = format!("perc: [{}]", vec!["perc_house"; 65].join(", "));
    bad("perc: [perc_house]", &many, "上限");
    // dance なのに必須が無い
    bad("      dance:\n", "      no_dance:\n", "no_dance");
    bad("    form:\n", "    form:\n      dance: null\n", "duplicate");
    bad("        - [perc_house, perc_house2]\n", "", "5 個");
    bad(
        "      classic:\n",
        "      classic: null\n      unused:\n",
        "unused",
    );
    // NaN・別の作者の名前・数の上限
    bad("feel_energy: -0.2", "feel_energy: .nan", "NaN");
    bad(
        "  example/progressive/progressive_house:",
        "  other/x/y:",
        "名前",
    );
    // 系統
    bad("family: dance", "family: chip", "family");
}

/// dance なのに `form.dance`・`rhythm.drums`・`sound.classic` が無いものは、作曲で取り出す前にエラー
#[test]
fn data_genre_requires_dance_parts() {
    let mut d = example().clone();
    d.form.dance = None;
    d.rhythm.drums = None;
    d.sound.classic = None;
    let e = check(&d).unwrap_err();
    for w in ["form.dance", "rhythm.drums", "sound.classic"] {
        assert!(e.contains(w), "{e}");
    }
}
