//! 譜面のダイジェスト (docs/compose_parallel.md 4.2): ジャンルごとに決まった曲を作曲し、下ろした譜面の部分 (先頭の項目・
//! `group:` ごと) のハッシュを `digest/<ジャンル>.txt` と比べる。変更が「どのジャンルのどのパートを変えたか」が作曲だけで分かる。
//! 譜面を変える変更では `IBGM_BLESS=1 cargo test --release -p ibgm-compose score_digest` で書き直してコミットする

use crate::compose::public::*;
use std::collections::BTreeMap;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/compose/tests/digest");

/// 1 ジャンルで作曲する曲: seed 1〜20 の既定、seed 1〜5 のとても暗い・とても明るい、seed 1〜3 の前の曲あり (33 曲)
fn cases() -> Vec<(String, u64, Options)> {
    let mut v = vec![];
    for seed in 1..=20 {
        v.push((format!("{seed}"), seed, Options::default()));
    }
    for mood in [-2, 2] {
        for seed in 1..=5 {
            let o = Options {
                mood: Some(mood),
                ..Options::default()
            };
            v.push((format!("{seed} mood {mood}"), seed, o));
        }
    }
    // 前の曲は固定の値 (ほかのジャンルの作曲・examples の書き直しに引きずられないように)
    let c = 1 << 0 | 1 << 4 | 1 << 7;
    let am = 1 << 9 | 1 << 0 | 1 << 4;
    let after = After {
        link: Link::Overlap,
        tail: c,
        bpm: 126.0,
        genre: GenreId::new("piano-house"),
        key_class: 0,
        bars: [am, am, c, c].repeat(4),
    };
    for seed in 1..=3 {
        let o = Options {
            after: Some(after.clone()),
            ..Options::default()
        };
        v.push((format!("{seed} after"), seed, o));
    }
    v
}

/// FNV-1a 64 (実行環境・Rust の版で変わらない)
fn fnv(h: &mut u64, s: &str) {
    for b in s.bytes() {
        *h = (*h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
}

fn yaml<T: serde::Serialize>(x: &T) -> String {
    serde_saphyr::to_string(x).unwrap()
}

/// 1 ジャンルのダイジェスト (ファイルの中身)。下ろした譜面 (配線の形) を、`(head)` (曲名・テンポ・キー・コード・セクションなど、
/// ノードと clips 以外) と `group:` ごと (そのグループのノードと、その track が使う clips。`master` はマスターの mixer・
/// エフェクト・gain・bandlimit・limiter・renderer) に分ける。曲ごとの YAML を順に混ぜる (docs/node_graph.md 9.3)
pub(super) fn digest(g: Genre) -> String {
    use ibgm_core::score::NodeKind;
    let mut parts: BTreeMap<String, u64> = BTreeMap::new();
    for (label, seed, o) in cases() {
        let s = lowered_ends_safely(&generate(g, seed, &o), &format!("{} {label}", g.name()));
        // 書き出した YAML (ノードはブロック、値はフロー) を読み直すと同じ譜面
        let back = ibgm_core::Score::from_yaml(&s.to_yaml().unwrap()).unwrap();
        assert!(
            back == s,
            "{} {label}: YAML の読み直しで譜面が変わった",
            g.name()
        );
        let mut add = |part: &str, text: &str| {
            let h = parts
                .entry(part.to_string())
                .or_insert(0xcbf2_9ce4_8422_2325);
            fnv(h, &label);
            fnv(h, text);
        };
        let mut head = s.clone();
        head.nodes.clear();
        head.clips.clear();
        add("(head)", &head.to_yaml().unwrap());
        // グループ → (文, 混ぜた clips)。clips はグループごとに 1 回
        let mut groups: BTreeMap<&str, (String, Vec<&str>)> = BTreeMap::new();
        for n in &s.nodes {
            let (text, seen) = groups.entry(&n.group).or_default();
            *text += &yaml(n);
            if let NodeKind::Track { clips } = &n.kind {
                for p in clips {
                    if !seen.contains(&p.clip.as_str()) {
                        seen.push(&p.clip);
                        *text += &p.clip;
                        *text += &s.clips.get(&p.clip).map_or(String::new(), yaml);
                    }
                }
            }
        }
        for (g, (text, _)) in &groups {
            add(g, text);
        }
    }
    parts
        .iter()
        .map(|(k, v)| format!("{k} {v:016x}\n"))
        .collect()
}

/// 下ろした譜面は renderer の前が limiter、その前が bandlimit で、全ノードに group がある (docs/node_graph.md 9 章の段 2)
fn lowered_ends_safely(d: &crate::score::Score, at: &str) -> ibgm_core::Score {
    use ibgm_core::score::NodeKind;
    let s = d.lower().unwrap_or_else(|e| panic!("{at}: {e}"));
    let node = |id: &str| s.nodes.iter().find(|n| n.id == id).unwrap();
    let src = |id: &str| node(id).ins[0].1.node.clone();
    let r = s
        .nodes
        .iter()
        .find(|n| matches!(n.kind, NodeKind::Renderer));
    let lim = node(&src(&r
        .unwrap_or_else(|| panic!("{at}: renderer が無い"))
        .id));
    assert!(
        matches!(lim.kind, NodeKind::Limiter { .. }),
        "{at}: renderer の前が {}",
        lim.kind.type_name()
    );
    let band = node(&src(&lim.id));
    assert!(
        matches!(band.kind, NodeKind::Bandlimit),
        "{at}: limiter の前が {}",
        band.kind.type_name()
    );
    for n in &s.nodes {
        assert!(!n.group.is_empty(), "{at}: {} に group が無い", n.id);
    }
    s
}

/// `部分 ハッシュ` の行を表に (改行の CR は無視する。Windows の checkout で CRLF になっても同じ)
fn table(text: &str) -> BTreeMap<&str, &str> {
    text.lines()
        .filter_map(|l| l.trim_end().split_once(' '))
        .collect()
}

/// 全ジャンルのダイジェストがコミットしたファイルと同じ。違えば「ジャンル: 変わった部分」を出して落ちる
#[test]
fn score_digest() {
    let bless = std::env::var("IBGM_BLESS").is_ok_and(|v| v == "1");
    let now: Vec<(Genre, String)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .iter()
            .map(|&g| crate::test_jobs::spawn(sc, move || (g, digest(g))))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut bad = vec![];
    for (g, d) in &now {
        let path = format!("{DIR}/{}.txt", g.name());
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let (a, b) = (table(&old), table(d));
        let mut diff: Vec<String> = vec![];
        for (k, v) in &b {
            match a.get(k) {
                Some(x) if x == v => {}
                Some(_) => diff.push(k.to_string()),
                None => diff.push(format!("+{k}")),
            }
        }
        diff.extend(
            a.keys()
                .filter(|k| !b.contains_key(*k))
                .map(|k| format!("-{k}")),
        );
        if diff.is_empty() {
            continue;
        }
        if bless {
            std::fs::create_dir_all(DIR).unwrap();
            std::fs::write(&path, d).unwrap();
            println!("書き直した {}: {}", g.name(), diff.join("・"));
        } else {
            bad.push(format!("{}: {} が変わった", g.name(), diff.join("・")));
        }
    }
    assert!(
        bad.is_empty(),
        "譜面のダイジェストが違う (意図した変更なら IBGM_BLESS=1 で書き直してコミット):\n{}",
        bad.join("\n")
    );
}
