//! 曲どうしの似かより (docs/variety.md): 曲の「指紋」を次元に分けて取り、次元ごとの選択肢の数と偏り、組み合わせの実効数、
//! 2 曲の一致率、連続再生で直近の曲と同じものが来る割合を、ジャンルごとに数える (譜面だけ。描画はしない)。
//! `cargo test --release -p ibgm-compose -- --ignored --nocapture sameness_report` (曲数は `SAMENESS_SEEDS`、既定 100)

use super::super::sound::{LAYERS, LEAD_LAYERS, MAIN_ORDER};
use crate::compose::transition::Fx;
use crate::compose::*;
use crate::score::{Instrument, SectionKind};
use std::collections::{BTreeMap, BTreeSet};

/// 一致率の重み (仮置き。聴いて目立つ順: 音色 > リズム > 和声・旋律 > エフェクト・構成・テンポ。docs/variety.md 2 章)
const WEIGHTS: &[(&str, f64)] = &[
    ("音色", 4.0),
    ("リズム", 3.0),
    ("和声", 2.0),
    ("旋律", 2.0),
    ("FX", 1.0),
    ("構成", 1.0),
    ("テンポ", 1.0),
];

/// 一致率が高すぎるとみなす値
const TOO_CLOSE: f64 = 0.8;
/// 連続再生の 1 回の曲数と、振り返る曲数
const RUN: usize = 20;
const RECENT: usize = 5;

/// 1 曲の指紋。`dims` は (分類, 次元の名前, 値)。値 "-" はそのトラック・要素が無い
struct Song {
    dims: Vec<(&'static str, String, String)>,
    /// 連続再生の比較用: 主旋律の音色・ドラムの型 (打楽器のリズムの組)・進行
    lead: String,
    drums: String,
    prog: String,
    /// ドラムの音色の組 (kick・clap・snare・hat・ohat の種類 / キット / 部品の変種)
    kit: String,
}

/// 繋ぎの効果音のトラック (`transition::Fx::track`) とビルドのライザー。音色・チェーンは数えるがリズムは数えない
fn is_fx_track(name: &str) -> bool {
    [
        Fx::RevCrash,
        Fx::RevKick,
        Fx::RevClap,
        Fx::Uplift,
        Fx::Impact,
        Fx::SubDrop,
        Fx::Downlift,
        Fx::OrchHit,
        Fx::ChipSweep,
        Fx::ChipFall,
        Fx::ChimeUp,
        Fx::ChimeDown,
    ]
    .iter()
    .any(|f| f.track() == name)
        || matches!(name, "riser" | "fall" | "crash")
}

/// 主旋律とその重ね (曲ごとに作るフレーズなので「リズム」ではなく「旋律」で数える)
fn is_melody_track(name: &str) -> bool {
    // pulse2 はチップチューンの主旋律のエコー / 3 度下の写し
    matches!(
        name,
        "lead" | "riff" | "lead_alt" | "lead_wide" | "vox" | "pulse2"
    ) || LAYERS.contains(&name)
}

/// 音色の呼び名: シンセはプリセット (無ければ発振器) と作りの違い (ユニゾンの数・サブ・osc2・デューティ。
/// `lead_layers::sig`。同じプリセットから作った芯の候補を区別する)、ドラムは種類 / キット / 部品の変種。揺らぎ (`vary`) の値の違いは数えない
/// (上物の型は呼び出し側で足す)
fn timbre(inst: &Instrument) -> String {
    match inst {
        Instrument::Synth(_) => crate::compose::sound::lead_layers::sig(inst),
        Instrument::Drum(d) => format!("{:?}/{:?}/{}", d.kind, d.kit, d.var),
    }
}

/// 区間 [from, to) (拍) の音の頭の 16 分位置 (区間の頭から)
fn onsets(ev: &[stats::Ev], from: f64, to: f64) -> String {
    let v: Vec<String> = ev
        .iter()
        .filter(|e| (from..to).contains(&e.beat))
        .map(|e| ((e.beat - from) * 4.0).round().to_string())
        .collect();
    if v.is_empty() {
        "休み".into()
    } else {
        v.join(",")
    }
}

fn fingerprint(g: Genre, seed: u64) -> Song {
    let p = plan_for(g, seed, &Options::default());
    let s = generate(g, seed, &Options::default());
    let mut dims: Vec<(&'static str, String, String)> = vec![];
    let start = |bar: u32| (bar - 1) as f64 * 4.0;
    let drops: Vec<(f64, f64)> = s
        .sections
        .iter()
        .filter(|x| x.kind == SectionKind::Drop)
        .map(|x| (start(x.at), start(x.at + x.bars)))
        .collect();
    // トラックがドロップ相当で鳴る最初の区間の、頭から 4 小節
    let first_drop = |ev: &[stats::Ev]| {
        drops
            .iter()
            .find(|d| ev.iter().any(|e| (d.0..d.0 + 16.0).contains(&e.beat)))
            .copied()
    };

    // 音色・エフェクトのチェーン・リズム (トラックごと。繋ぎの効果音は「構成」の組で数える)
    let shapes: BTreeMap<&String, Option<&str>> = s
        .tracks
        .iter()
        .map(|t| &t.name)
        .zip(crate::compose::sound::uppers::labels(seed, &s.tracks))
        .collect();
    let chain_types: BTreeMap<&String, Option<String>> = s
        .tracks
        .iter()
        .map(|t| &t.name)
        .zip(crate::compose::sound::chains::labels(seed, g, &s.tracks))
        .collect();
    let mut drums = vec![];
    let mut kit = vec![];
    for t in s
        .tracks
        .iter()
        // ゴーストキック (`kick_sc`) は鳴らないサイドチェインの検出元なので数えない
        .filter(|t| !t.name.starts_with("gap_") && t.name != "kick_sc" && !is_fx_track(&t.name))
    {
        // 上物の型 (`sound::uppers`) は別の音色として数える
        let tm = match shapes.get(&t.name) {
            Some(Some(x)) => format!("{}/{x}", timbre(&t.inst)),
            _ => timbre(&t.inst),
        };
        dims.push(("音色", t.name.clone(), tm));
        if ["kick", "clap", "snare", "hat", "ohat"].contains(&t.name.as_str()) {
            kit.push(format!("{}={}", t.name, timbre(&t.inst)));
        }
        // 段の並びとディレイの時間・ピンポン、チェーンの型 (`sound::chains`。揺れ物・空間・質感)。揺らぎの値は見ない
        let chain: Vec<String> =
            t.fx.iter()
                .map(|f| match f {
                    crate::fx::FxSpec::Delay(_) => crate::compose::sound::chains::stage(f),
                    _ => f.name().into(),
                })
                .collect();
        let chain = if chain.is_empty() {
            "なし".into()
        } else {
            chain.join(">")
        };
        let chain = match chain_types.get(&t.name) {
            Some(Some(x)) => format!("{chain} [{x}]"),
            _ => chain,
        };
        dims.push(("FX", t.name.clone(), chain));
        if is_melody_track(&t.name) {
            continue;
        }
        let ev = stats::expand(&s, &t.name);
        let r = first_drop(&ev).map_or("-".into(), |d| onsets(&ev, d.0, d.0 + 16.0));
        if matches!(t.inst, Instrument::Drum(_)) {
            drums.push(format!("{}={r}", t.name));
        }
        dims.push(("リズム", t.name.clone(), r));
    }
    // 伴奏のパターンの選択 (plan.kit の clip 名。上の音の頭の位置では区別できないアルペジオの上下などを含む)
    for (name, v) in [
        ("型:bass", p.kit.bass),
        ("型:chords", p.kit.chords),
        ("型:arp", p.kit.arp),
        ("型:perc", p.kit.perc),
    ] {
        if !v.is_empty() {
            dims.push(("リズム", name.into(), v.into()));
        }
    }
    // ビルドの最後の 2 小節のスネア (ロール・フィル)
    if let Some(b) = s.sections.iter().find(|x| x.kind == SectionKind::Build) {
        let e = start(b.at + b.bars);
        dims.push((
            "リズム",
            "ロール (ビルド末 2 小節の snare)".into(),
            onsets(&stats::expand(&s, "snare"), e - 8.0, e),
        ));
    }

    // 和声
    let key = &s.key[0];
    dims.push(("和声", "スケール".into(), format!("{:?}", key.scale)));
    dims.push(("和声", "主音".into(), (key.root.midi % 12).to_string()));
    // 最初のドロップ相当の頭から 7 小節 (最後の小節は sus / dim の彩りが入りやすいので除く)。転回形・オクターブ記号は除く
    let bar_chords: Vec<String> = s
        .chords
        .iter()
        .flat_map(|c| c.prog.0.iter())
        .map(|bar| {
            bar.iter()
                .map(|c| {
                    let t = c.to_string();
                    t.split('/').next().unwrap().replace([',', '\''], "")
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let d0 = s
        .sections
        .iter()
        .find(|x| x.kind == SectionKind::Drop)
        .map_or(0, |x| x.at as usize - 1);
    let hook = &bar_chords[d0..(d0 + 7).min(bar_chords.len())];
    let prog = hook.join(" | ");
    let roots: Vec<String> = hook
        .iter()
        .map(|b| {
            b.split(' ')
                .map(|c| c.split('(').next().unwrap())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    dims.push(("和声", "進行 (和音)".into(), prog.clone()));
    dims.push(("和声", "進行 (根音)".into(), roots.join(" | ")));
    dims.push(("和声", "ビルドの型".into(), p.build_kinds.join("/")));
    let mods: Vec<String> = p
        .mods
        .iter()
        .map(|m| format!("{:?}{:+} {:?}", m.kind, m.semis, m.method))
        .collect();
    dims.push((
        "和声",
        "転調".into(),
        if mods.is_empty() {
            "なし".into()
        } else {
            mods.join(", ")
        },
    ));

    // 旋律 (主旋律 = lead、無ければ MAIN_ORDER の順で最初に鳴るトラック)
    let (lead_name, mel) = MAIN_ORDER
        .iter()
        .map(|&n| (n, stats::expand(&s, n)))
        .find(|(_, ev)| first_drop(ev).is_some())
        .unwrap_or(("-", vec![]));
    let lead = s
        .tracks
        .iter()
        .find(|t| t.name == lead_name)
        .map_or("-".into(), |t| format!("{lead_name} {}", timbre(&t.inst)));
    // 主旋律の層 (`sound::lead_layers`。lead に重ねるトラック) も主旋律の音色に含める
    let layers: Vec<String> = LEAD_LAYERS
        .iter()
        .filter_map(|n| s.tracks.iter().find(|t| t.name == *n))
        .map(|t| format!(" + {} {}", t.name, timbre(&t.inst)))
        .collect();
    let lead = if lead_name == "lead" {
        lead + &layers.concat()
    } else {
        lead
    };
    dims.push(("旋律", "主旋律の音色".into(), lead.clone()));
    if let Some(d) = first_drop(&mel) {
        dims.push((
            "旋律",
            "動機のリズム (1 小節目)".into(),
            onsets(&mel, d.0, d.0 + 4.0),
        ));
        dims.push((
            "旋律",
            "リズム (4 小節)".into(),
            onsets(&mel, d.0, d.0 + 16.0),
        ));
        let sec: Vec<i32> = mel
            .iter()
            .filter(|e| (d.0..d.1).contains(&e.beat))
            .map(|e| e.midi)
            .collect();
        let span = sec.iter().max().unwrap() - sec.iter().min().unwrap();
        dims.push(("旋律", "音域 (半音)".into(), span.to_string()));
        let contour: String = sec
            .windows(2)
            .take(8)
            .map(|w| match w[1].cmp(&w[0]) {
                std::cmp::Ordering::Greater => '上',
                std::cmp::Ordering::Less => '下',
                std::cmp::Ordering::Equal => '同',
            })
            .collect();
        dims.push(("旋律", "輪郭 (最初の 8 音程)".into(), contour));
    }

    // 構成
    let parts: Vec<String> = p.secs.iter().map(|x| format!("{:?}", x.part)).collect();
    dims.push(("構成", "セクションの並び".into(), parts.join(" ")));
    dims.push(("構成", "長さ (小節)".into(), s.bars.to_string()));
    dims.push(("構成", "山の型".into(), format!("{:?}", p.arc)));
    dims.push(("構成", "ドロップの数".into(), drops.len().to_string()));
    let vars: Vec<String> = p.secs.iter().filter_map(|x| x.var.label()).collect();
    dims.push((
        "構成",
        "変奏 (ギャップ・フェイク・引き算)".into(),
        if vars.is_empty() {
            "なし".into()
        } else {
            vars.join(", ")
        },
    ));
    let has = |f: &dyn Fn(&Sec) -> bool| p.secs.iter().any(f).to_string();
    dims.push((
        "構成",
        "フェイクドロップ".into(),
        has(&|x| x.var == form::Var::Fake),
    ));
    dims.push(("構成", "落ちサビ".into(), has(&|x| x.part == Quiet)));
    dims.push(("構成", "ブリッジ".into(), has(&|x| x.part == Bridge)));
    dims.push(("構成", "イントロ".into(), format!("{:?}", p.intro)));
    dims.push(("構成", "アウトロ".into(), format!("{:?}", p.outro)));
    dims.push((
        "構成",
        "セットアップのベース".into(),
        format!("{:?}", p.setup_bass),
    ));
    let fx: Vec<&str> = s
        .tracks
        .iter()
        .map(|t| t.name.as_str())
        .filter(|n| is_fx_track(n) && *n != "crash")
        .collect();
    dims.push(("構成", "繋ぎの効果音の組".into(), fx.join(" ")));
    let rev: BTreeSet<&str> = s
        .tracks
        .iter()
        .filter(|t| t.name == "rev_crash")
        .flat_map(|t| t.clips.iter().filter(|c| c.param.is_none()))
        .map(|c| c.clip.as_str())
        .collect();
    dims.push((
        "構成",
        "リバースシンバルの長さ".into(),
        rev.into_iter().collect::<Vec<_>>().join(" "),
    ));

    // テンポ (4 BPM 刻み)
    let bpm = s.tempo[0].bpm.round() as i32;
    let lo = bpm - bpm.rem_euclid(4);
    dims.push((
        "テンポ",
        "テンポ (4 BPM 刻み)".into(),
        format!("{lo}–{}", lo + 3),
    ));

    Song {
        dims,
        lead,
        drums: drums.join(" "),
        prog,
        kit: kit.join(" "),
    }
}

/// 1 つの次元: (分類, 名前, 曲ごとの値)
type Column = (&'static str, String, Vec<String>);

/// ジャンルごとの、ドラムの部品 (トラック名) と出てきた音色
type DrumParts = Vec<(String, BTreeSet<String>)>;

/// 次元ごとの (分類, 名前, 曲ごとの値) に並べ直す (曲に無い次元は "-")
fn columns(songs: &[Song]) -> Vec<Column> {
    let mut order: Vec<(&'static str, String)> = vec![];
    for s in songs {
        for (c, n, _) in &s.dims {
            if !order.iter().any(|o| o.0 == *c && o.1 == *n) {
                order.push((c, n.clone()));
            }
        }
    }
    order.sort_by_key(|o| WEIGHTS.iter().position(|w| w.0 == o.0));
    order
        .into_iter()
        .map(|(c, n)| {
            let vals = songs
                .iter()
                .map(|s| {
                    s.dims
                        .iter()
                        .find(|d| d.0 == c && d.1 == n)
                        .map_or("-".into(), |d| d.2.clone())
                })
                .collect();
            (c, n, vals)
        })
        .collect()
}

/// 値の数え上げ: (種類の数, 最頻値, その割合, エントロピー bit)
fn spread(vals: &[String]) -> (usize, String, f64, f64) {
    let mut m: BTreeMap<&str, usize> = BTreeMap::new();
    for v in vals {
        *m.entry(v).or_default() += 1;
    }
    let n = vals.len() as f64;
    let (top, k) = m
        .iter()
        .max_by_key(|x| (*x.1, std::cmp::Reverse(*x.0)))
        .unwrap();
    let h = m
        .values()
        .map(|&c| {
            let p = c as f64 / n;
            -p * p.log2()
        })
        .sum::<f64>();
    (m.len(), top.to_string(), *k as f64 / n, h.max(0.0))
}

/// 値の組 (行ごとに選んだ列を繋いだもの) の種類の数と、同じ組の曲の最大数
fn combos(cols: &[&Vec<String>], n: usize) -> (usize, usize) {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    for i in 0..n {
        let k: Vec<&str> = cols.iter().map(|c| c[i].as_str()).collect();
        *m.entry(k.join("\u{1f}")).or_default() += 1;
    }
    (m.len(), m.values().copied().max().unwrap_or(0))
}

/// 次元を 1 つずつ足し、種類の数が最も増えるものから選んだ並び (全曲が区別できるか 6 個まで)
fn growth(cols: &[&Column], n: usize) -> String {
    let mut chosen: Vec<&Vec<String>> = vec![];
    let mut steps = vec![];
    let mut left = cols.to_vec();
    while steps.len() < 6 && !left.is_empty() {
        let (bi, best) = left
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let mut v = chosen.clone();
                v.push(&c.2);
                (i, combos(&v, n).0)
            })
            .max_by_key(|x| (x.1, std::cmp::Reverse(x.0)))
            .unwrap();
        let c = left.remove(bi);
        chosen.push(&c.2);
        steps.push(format!("{}:{} → {best}", c.0, c.1));
        if best == n {
            break;
        }
    }
    steps.join(", ")
}

/// 値の候補の数 ("-" = 無いは除く)
fn kinds(c: &[String]) -> usize {
    c.iter()
        .filter(|v| *v != "-")
        .collect::<BTreeSet<_>>()
        .len()
}

/// 次元ごとの候補の数の掛け算 (トラックが無い曲があれば「無い」も 1 つの候補)
fn product(cs: &[&Vec<String>]) -> f64 {
    cs.iter()
        .map(|c| c.iter().collect::<BTreeSet<_>>().len() as f64)
        .product()
}

/// 2 曲の一致率 (分類ごとの一致の割合の重み付き平均)
fn similarity(cols: &[Column], i: usize, j: usize) -> f64 {
    let (mut num, mut den) = (0.0, 0.0);
    for &(cat, w) in WEIGHTS {
        let c: Vec<_> = cols.iter().filter(|c| c.0 == cat).collect();
        if c.is_empty() {
            continue;
        }
        let eq = c.iter().filter(|c| c.2[i] == c.2[j]).count() as f64 / c.len() as f64;
        num += w * eq;
        den += w;
    }
    num / den
}

/// 連続再生: seed 順に `run` 曲ずつ聴いたとき、直近 `RECENT` 曲に同じ値の曲がある割合
fn recent_rate(keys: &[&str], run: usize) -> f64 {
    let (mut hit, mut n) = (0, 0);
    for run in keys.chunks(run) {
        for k in 1..run.len() {
            n += 1;
            hit += run[k.saturating_sub(RECENT)..k].contains(&run[k]) as usize;
        }
    }
    hit as f64 / n.max(1) as f64
}

/// 案 (e) の見込み: 次の曲が直近 `RECENT` 曲と同じ値なら、使っていない seed から順に最大 `tries` 回選び直す
fn reroll_rate(keys: &[&str], tries: usize) -> f64 {
    let (mut hit, mut n) = (0, 0);
    let mut used = vec![false; keys.len()];
    let mut played: Vec<&str> = vec![];
    let mut next = 0;
    while played.len() < keys.len() {
        while used[next] {
            next += 1;
        }
        let recent = &played[played.len().saturating_sub(RECENT)..];
        let pick = (next..keys.len())
            .filter(|&i| !used[i])
            .take(tries + 1)
            .find(|&i| !recent.contains(&keys[i]))
            .unwrap_or(next);
        if !played.is_empty() {
            n += 1;
            hit += recent.contains(&keys[pick]) as usize;
        }
        used[pick] = true;
        played.push(keys[pick]);
    }
    hit as f64 / n.max(1) as f64
}

fn pct(x: f64) -> String {
    format!("{:.0}%", 100.0 * x)
}

#[test]
#[ignore]
fn sameness_report() {
    let n: u64 = std::env::var("SAMENESS_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    let all: Vec<(Genre, Vec<Song>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .into_iter()
            .map(|g| {
                crate::test_jobs::spawn(sc, move || {
                    (g, (1..=n).map(|s| fingerprint(g, s)).collect::<Vec<_>>())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let n = n as usize;

    // 1. 次元ごとの選択肢の数と偏り (ジャンルごと。全曲で "-" の次元は出さない)
    let mut summary = vec![];
    let mut low = vec![];
    let mut matrix: BTreeMap<(usize, String), BTreeMap<&str, f64>> = BTreeMap::new();
    let mut drum_pool: Vec<(Genre, DrumParts)> = vec![];
    for (g, songs) in &all {
        let cols = columns(songs);
        println!("\n### {g:?} ({n} 曲)\n");
        println!("| 分類 | 次元 | 種類 | 最頻値 | 割合 | bit |\n|---|---|---:|---|---:|---:|");
        let mut ents = vec![];
        for (c, name, vals) in &cols {
            if vals.iter().all(|v| v == "-") {
                continue;
            }
            let (k, top, share, h) = spread(vals);
            let top: String = top.chars().take(60).collect();
            println!("| {c} | {name} | {k} | `{top}` | {} | {h:.2} |", pct(share));
            let ci = WEIGHTS.iter().position(|w| w.0 == *c).unwrap();
            matrix
                .entry((ci, format!("{c} | {name}")))
                .or_default()
                .insert(g.name(), h);
            ents.push((h, format!("{c}:{name}"), k, share));
        }

        // 2. 組み合わせの実効数
        let all_cols: Vec<&Vec<String>> = cols.iter().map(|c| &c.2).collect();
        let of = |cat: &str| -> Vec<&Vec<String>> {
            cols.iter().filter(|c| c.0 == cat).map(|c| &c.2).collect()
        };
        let prog: Vec<&Vec<String>> = cols
            .iter()
            .filter(|c| c.1 == "進行 (和音)")
            .map(|c| &c.2)
            .collect();
        let mut same_pairs = 0;
        let mut sims = vec![];
        for i in 0..n {
            for j in i + 1..n {
                same_pairs += all_cols.iter().all(|c| c[i] == c[j]) as usize;
                sims.push(similarity(&cols, i, j));
            }
        }
        sims.sort_by(f64::total_cmp);
        let q = |p: f64| sims[((sims.len() - 1) as f64 * p).round() as usize];
        let close = sims.iter().filter(|&&x| x >= TOO_CLOSE).count() as f64 / sims.len() as f64;
        println!(
            "\n種類の数の伸び (足すと最も区別が付く次元から): 全次元 {}\n伴奏だけ (音色・リズム・FX): {}",
            growth(&cols.iter().collect::<Vec<_>>(), n),
            growth(
                &cols
                    .iter()
                    .filter(|c| matches!(c.0, "音色" | "リズム" | "FX"))
                    .collect::<Vec<_>>(),
                n
            )
        );
        let (mut bi, mut bj, mut best) = (0, 0, -1.0);
        for i in 0..n {
            for j in i + 1..n {
                let x = similarity(&cols, i, j);
                if x > best {
                    (bi, bj, best) = (i, j, x);
                }
            }
        }
        println!("一致率の最大 {best:.2} (seed {} と {})", bi + 1, bj + 1);

        // 3. 案の見込み (単純な掛け算)。今の候補の数を次元ごとに独立に選んだときの掛け算 (100 曲で見えた候補だけ)
        let drum_t: Vec<&Column> = cols
            .iter()
            .filter(|c| c.0 == "音色" && c.2.iter().any(|v| v.contains('/')))
            .collect();
        drum_pool.push((
            *g,
            drum_t
                .iter()
                .map(|c| {
                    (
                        c.1.clone(),
                        c.2.iter().filter(|v| *v != "-").cloned().collect(),
                    )
                })
                .collect(),
        ));
        let synth_t: Vec<&Vec<String>> = cols
            .iter()
            .filter(|c| c.0 == "音色" && !c.2.iter().any(|v| v.contains('/')))
            .map(|c| &c.2)
            .collect();
        // 2 層: 同じ役割の候補 k 個から 1 つか 2 つ (k + k(k-1)/2 = k(k+1)/2 通り)
        let two_layer: f64 = synth_t
            .iter()
            .map(|c| {
                let k = kinds(c) as f64;
                k * (k + 1.0) / 2.0 + c.iter().any(|v| v == "-") as usize as f64
            })
            .product();
        let lead_k = cols
            .iter()
            .find(|c| c.1 == "主旋律の音色")
            .map_or(0, |c| kinds(&c.2));
        let rhythm = of("リズム");
        let fxc = of("FX");
        println!(
            "案の見込み (今の組の種類 / 候補の掛け算): (b) 上物の音色 {} / {:.2e} → 2 層 {:.2e} (主旋律 {lead_k} → {})、\
             (c) リズム {} / {:.2e}、(d) チェーン {} / {:.2e}",
            combos(&synth_t, n).0,
            product(&synth_t),
            two_layer,
            lead_k * (lead_k + 1) / 2,
            combos(&rhythm, n).0,
            product(&rhythm),
            combos(&fxc, n).0,
            product(&fxc),
        );
        let keys = |f: &dyn Fn(&Song) -> &str| songs.iter().map(f).collect::<Vec<&str>>();
        let (lk, dk, pk) = (keys(&|s| &s.lead), keys(&|s| &s.drums), keys(&|s| &s.prog));
        let kk = keys(&|s| &s.kit);
        println!(
            "案 (e) {n} 曲を続けて、直近 {RECENT} 曲と同じなら先の seed から選び直す (最大 8 回): 主旋律の音色 {} → {}、ドラムの型 {} → {}、進行 {} → {}",
            pct(recent_rate(&lk, n)),
            pct(reroll_rate(&lk, 8)),
            pct(recent_rate(&dk, n)),
            pct(reroll_rate(&dk, 8)),
            pct(recent_rate(&pk, n)),
            pct(reroll_rate(&pk, 8)),
        );

        let any_rate = {
            // どれか 1 つでも直近に同じものがある割合
            let (mut hit, mut m) = (0, 0);
            for (r, run) in songs.chunks(RUN).enumerate() {
                for k in 1..run.len() {
                    m += 1;
                    let i = r * RUN + k;
                    hit += (i.saturating_sub(RECENT).max(r * RUN)..i).any(|j| {
                        songs[j].lead == songs[i].lead
                            || songs[j].drums == songs[i].drums
                            || songs[j].prog == songs[i].prog
                    }) as usize;
                }
            }
            hit as f64 / m.max(1) as f64
        };
        let (tc, tm) = combos(&of("音色"), n);
        let (fc, fm) = combos(&fxc, n);
        let (rc, rm) = combos(&rhythm, n);
        let (pc, pm) = combos(&prog, n);
        summary.push(format!(
            "| {g:?} | {} | {same_pairs} | {tc} / {tm} | {rc} / {rm} | {fc} / {fm} | {pc} / {pm} | {:.2} | {:.2} | {} | {} | {} | {} | {} | {} / {} |",
            cols.iter().filter(|c| !c.2.iter().all(|v| v == "-")).count(),
            q(0.5),
            q(0.95),
            pct(close),
            pct(recent_rate(&lk, RUN)),
            pct(recent_rate(&dk, RUN)),
            pct(recent_rate(&pk, RUN)),
            pct(any_rate),
            kk.iter().collect::<BTreeSet<_>>().len(),
            pct(recent_rate(&kk, RUN)),
        ));
        ents.sort_by(|a, b| a.0.total_cmp(&b.0));
        let few: Vec<String> = ents
            .iter()
            .filter(|e| e.0 > 0.0)
            .take(12)
            .map(|e| format!("{} {}種 {:.2}bit", e.1, e.2, e.0))
            .collect();
        let fixed: Vec<&str> = ents
            .iter()
            .filter(|e| e.0 == 0.0)
            .map(|e| e.1.as_str())
            .collect();
        low.push(format!(
            "{g:?}\n  固定 (1 種類): {}\n  少ない順: {}",
            fixed.join(", "),
            few.join(", ")
        ));
    }

    println!(
        "\n## まとめ\n\n| genre | 次元 | 全次元一致の組 | 音色の組 種類 / 最大 | リズムの組 種類 / 最大 | チェーンの組 種類 / 最大 | 進行 種類 / 最大 | 一致率 中央値 | 上位 5% | ≥{TOO_CLOSE} | 直近 {RECENT} 曲に同じ主旋律の音色 | 同じドラムの型 | 同じ進行 | どれか | ドラムの音色の組 種類 / 直近 {RECENT} 曲に同じ |"
    );
    println!("|---|---:|---:|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---|");
    for s in &summary {
        println!("{s}");
    }
    println!("\n## エントロピー (bit) の一覧\n");
    println!(
        "| 分類 | 次元 | {} |\n|---|---|{}",
        GENRES.map(|g| format!("{g:?}")).join(" | "),
        "---:|".repeat(GENRES.len())
    );
    for ((_, name), m) in &matrix {
        let v: Vec<String> = GENRES
            .iter()
            .map(|g| m.get(g.name()).map_or(String::new(), |h| format!("{h:.2}")))
            .collect();
        println!("| {name} | {} |", v.join(" | "));
    }
    // 案 (a): ドラムの部品ごとに、全ジャンルに出てくる音色 (種類 / キット) から独立に選んだときの掛け算
    let mut pool: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (_, parts) in &drum_pool {
        for (name, vals) in parts {
            pool.entry(name)
                .or_default()
                .extend(vals.iter().map(|v| v.as_str()));
        }
    }
    println!("\n## 案 (a) ドラムを部品ごとに選ぶ\n");
    println!(
        "部品ごとの全ジャンルの候補: {}",
        pool.iter()
            .map(|(k, v)| format!("{k} {}", v.len()))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "| genre | 部品 | 今の候補の掛け算 | ジャンルの中で部品ごとに 3 候補 | 全ジャンルの候補から部品ごと |\n|---|---|---:|---:|---:|"
    );
    for (g, parts) in &drum_pool {
        let now: usize = parts.iter().map(|p| p.1.len().max(1)).product();
        let all: usize = parts.iter().map(|p| pool[p.0.as_str()].len()).product();
        let names: Vec<&str> = parts.iter().map(|p| p.0.as_str()).collect();
        println!(
            "| {g:?} | {} | {now} | {} | {all} |",
            names.join(" "),
            3usize.pow(parts.len() as u32)
        );
    }
    println!("\n## 選択肢の少ない次元 (ジャンルごと)\n");
    for l in low {
        println!("{l}");
    }
}
