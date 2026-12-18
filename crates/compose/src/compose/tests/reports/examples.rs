//! examples/gen_*.yaml の選定用のレポート (docs/examples.md)

use crate::compose::*;

/// examples/gen_*.yaml の選定用 (`cargo test --release -- --ignored examples_report --nocapture`)。
/// ジャンルごとに `EX_SEEDS` (既定 40) 個のシードを作曲・描画し、指標と点数を表にする (点数の高い順)。
/// `EX_FILES=a.yaml,b.yaml` を付けると、代わりにその譜面 (手書き含む) を同じ指標で出す。点数の式と選定は docs/examples.md
#[test]
#[ignore]
fn examples_report() {
    fn row(s: &Score) -> (f64, String) {
        let r = crate::render(s).unwrap();
        let rms =
            (r.pcm.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / r.pcm.len() as f64).sqrt();
        let rms = 20.0 * rms.log10();
        let peak = 20.0 * r.pcm.iter().fold(0f32, |m, x| m.max(x.abs())).log10();
        let nan = r.pcm.iter().filter(|x| !x.is_finite()).count();
        let m = analyze(s);
        let c = climax(s);
        let cl = clashes(s).rate();
        let n = nct(s);
        let tot = n.total().max(1) as f64;
        let float = n.floating as f64 / tot;
        let nonchord = 1.0 - n.chord_tone as f64 / tot;
        let fs = foreshadow_lead(s, 1);
        let modu = s
            .sections
            .iter()
            .find_map(|x| x.name.find("(key").map(|i| x.name[i..].to_string()))
            .unwrap_or_else(|| "-".into());
        let outro = s.sections.last().map_or(String::new(), |x| x.name.clone());
        // ドロップのベースで最も長く鳴るパターン (アプローチノート版 `_f` は元の名前にまとめる)
        let mut bass: std::collections::BTreeMap<String, u32> = Default::default();
        if let Some(t) = s
            .tracks
            .iter()
            .find(|t| t.name == "bass" || t.name == "tri")
        {
            for p in &t.clips {
                let inside = s.sections.iter().any(|x| {
                    x.kind == SectionKind::Drop && (x.at..x.at + x.bars).contains(&p.at.bar)
                });
                if inside {
                    *bass
                        .entry(p.clip.trim_end_matches("_f").into())
                        .or_default() += p.loops;
                }
            }
        }
        let bass = bass
            .into_iter()
            .max_by_key(|x| x.1)
            .map_or("-".into(), |x| x.0);
        // 進行の素直さ: sus / dim の和音と、臨時記号付き (借用・セカンダリー) のコードの 8 小節あたりの数
        let color: usize = color_places(s).iter().sum();
        let borrowed: usize = s
            .chords
            .iter()
            .flat_map(|p| p.prog.0.iter().flatten())
            .filter(|c| c.acc != 0)
            .count();
        let per8 = |x: usize| x as f64 * 8.0 / s.bars as f64;
        let bright = matches!(
            s.key[0].scale,
            Scale::Major | Scale::Mixolydian | Scale::Lydian | Scale::PentatonicMajor
        );
        let iv = m.intervals;
        let score = 2.0 * c.last_highest as u8 as f64 + 0.5 * bright as u8 as f64
            - 0.5 * per8(color + borrowed)
            + (s.key.len() > 1) as u8 as f64
            + fs.is_some_and(|x| x >= 2) as u8 as f64
            + (m.leap_recovery - 0.5)
            - 10.0 * cl
            - 20.0 * float
            - 3.0 * (iv[1] - 0.41).abs()
            - 2.0 * (iv[0] - 0.18).abs()
            - 5.0 * (iv[4] - 0.15).max(0.0)
            - if (-17.0..=-14.0).contains(&rms) {
                0.0
            } else {
                5.0
            };
        let k = &s.key[0];
        // 構成の型: セクション名を構成の記号 (I V Bu D Br C O R A B TA TB Q) + 小節数に縮める
        let form: Vec<String> = s
            .sections
            .iter()
            .map(|x| {
                let n = x.name.split(" (").next().unwrap_or("");
                let n = n.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
                let t = match n {
                    "intro" => "I",
                    "verse" => "V",
                    "build" => "Bu",
                    "drop" | "sabi" => "D",
                    "break" => "Br",
                    "bridge" => "C",
                    "outro" => "O",
                    "synth riff" => "R",
                    "A melo" => "A",
                    "B melo" => "B",
                    "theme A" => "TA",
                    "theme B" => "TB",
                    _ if n.starts_with("quiet") => "Q",
                    _ => n,
                };
                format!("{t}{}", x.bars)
            })
            .collect();
        let secs = s.bars as f64 * 240.0 / s.tempo[0].bpm;
        let cc = chord_colors(s);
        let line = format!(
            "| {:.2} | {} {:?} | {}/{} | {:.1}/{:.1} | {} | {} ({}:{:02}) | {} | {} | {} | {} | {} | {:.2}/{:.2}/{:.2} | {:.2} | {:.2} | {:.3} | {:.3} | {} | {:.1} | {:.1} | {nan} |",
            score,
            k.root.name,
            k.scale,
            cc.dims,
            cc.sus,
            per8(color),
            per8(borrowed),
            s.tempo[0].bpm,
            s.bars,
            secs as u32 / 60,
            secs as u32 % 60,
            form.join(" "),
            modu,
            fs.map_or("-".into(), |x| x.to_string()),
            outro,
            bass,
            iv[0],
            iv[1],
            iv[4],
            m.leap_recovery,
            nonchord,
            float,
            cl,
            if c.last_highest { "○" } else { "×" },
            rms,
            peak,
        );
        (score, line)
    }
    let head = "| 点 | キー | dim/sus (数) | sus・dim/借用 (8 小節あたり) | BPM | 小節 (長さ) | 構成の型 | 転調 | 予兆 (小節前) | アウトロ | ドロップのベース | 同音/2度/6度以上 | 跳躍後の反行 | 非和声音 | 浮いた音 | 半音衝突 | 最後のドロップが最高音 | RMS | peak | NaN |";
    let sep = "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|";
    if let Ok(files) = std::env::var("EX_FILES") {
        println!("| 譜面 |{}\n|---{sep}", &head[1..]);
        for f in files.split(',') {
            // テストの作業ディレクトリは crates/compose なので、相対パスはリポジトリのルートから読む
            let path = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join(f);
            let s = Score::lift(
                &ibgm_core::Score::from_yaml(&std::fs::read_to_string(path).unwrap()).unwrap(),
            )
            .unwrap();
            println!("| {f} {}", row(&s).1);
        }
        return;
    }
    let n: u64 = std::env::var("EX_SEEDS").map_or(40, |v| v.parse().unwrap());
    /// (点数, シード, 表の行)
    type Ranked = Vec<(f64, u64, String)>;
    let rows: Vec<(Genre, Ranked)> = std::thread::scope(|sc| {
        let hs: Vec<_> = GENRES
            .iter()
            .map(|&g| {
                crate::test_jobs::spawn(sc, move || {
                    let mut v: Vec<_> = (1..=n)
                        .map(|seed| {
                            let (sc, l) = row(&generate(g, seed, &Options::default()));
                            (sc, seed, l)
                        })
                        .collect();
                    v.sort_by(|a, b| b.0.total_cmp(&a.0));
                    (g, v)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (g, v) in rows {
        println!("\n### {g:?}\n\n| seed |{}\n|---{sep}", &head[1..]);
        for (_, seed, l) in v {
            println!("| {seed} {l}");
        }
    }
}
