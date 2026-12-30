//! ブレイクの聞こえの大きさ (docs/genres/piano-house.md 19 章)

use super::super::common::*;
use super::super::song::loudness;
use super::super::stems::*;
use crate::compose::public::*;

/// ブレイクと前後の区間のラウドネス (LUFS)・一番大きい小節・peak と、その区間で大きいトラック (マスター前の K 特性)。
/// `IBGM_GENRES` で絞り、曲の数は `BREAK_SEEDS` (既定 5)、`BREAK_ROWS=1` で区間ごとの行も出す。
/// `IBGM_GENRES=piano-house cargo test --release -p ibgm-compose --features reports -- --ignored break_levels_report --nocapture`
#[test]
#[ignore]
fn break_levels_report() {
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
    let (n, rows) = (env("BREAK_SEEDS").unwrap_or(5), env("BREAK_ROWS").is_some());
    let first = env("BREAK_FROM").unwrap_or(1);
    let jobs: Vec<(Genre, u64)> = heavy_genres()
        .into_iter()
        .flat_map(|g| (first..first + n).map(move |s| (g, s)))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(vec![]);
    std::thread::scope(|sc| {
        for _ in 0..6 {
            sc.spawn(|| {
                while let Some(&(g, seed)) =
                    jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let r = one(g, seed, rows);
                    out.lock().unwrap().push((format!("{g:?}"), seed, r));
                }
            });
        }
    });
    let mut out = out.into_inner().unwrap();
    out.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    for g in heavy_genres() {
        let of = |f: &dyn Fn(&[f64; 3]) -> f64| -> Vec<f64> {
            let v = out.iter().filter(|x| x.0 == format!("{g:?}"));
            let mut v: Vec<f64> = v.flat_map(|x| x.2.1.iter().map(f)).collect();
            v.sort_by(f64::total_cmp);
            v
        };
        let show = |v: Vec<f64>| match v.is_empty() {
            true => "—".into(),
            false => format!(
                "{:+.1} ({:+.1}〜{:+.1})",
                v[v.len() / 2],
                v[0],
                v[v.len() - 1]
            ),
        };
        println!(
            "| {g:?} | {} | {} | {} |",
            show(of(&|x| x[0])),
            show(of(&|x| x[1])),
            show(of(&|x| x[2]))
        );
    }
    out.iter().for_each(|x| print!("{}", x.2.0));
}

/// 行と、ブレイクごとの [一番大きいドロップとの差, 一番大きい小節どうしの差, peak の差] (dB)
fn one(g: Genre, seed: u64, rows: bool) -> (String, Vec<[f64; 3]>) {
    use crate::score::SectionKind as K;
    let s = generate(g, seed, &Options::default());
    let r = crate::render(&s).unwrap();
    let st = rows.then(|| stems(&s, None));
    let at = |bar: u32| {
        let b = r.meta.bars.get(bar as usize - 1).copied();
        (b.unwrap_or(r.meta.total_frames) as usize).min(r.pcm.len() / 2)
    };
    let (mut text, mut vals) = (String::new(), vec![]);
    for x in &r.meta.sections {
        let (a, e) = (at(x.bar), at(x.bar + x.bars));
        if e <= a + 48_000 {
            continue;
        }
        let pcm = &r.pcm[2 * a..2 * e];
        let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs())) as f64;
        let bars = (x.bar..x.bar + x.bars).map(|b| loudness(&r.pcm[2 * at(b)..2 * at(b + 1)]));
        let v = [
            loudness(pcm),
            bars.fold(-99.0, f64::max),
            20.0 * peak.max(1e-6).log10(),
        ];
        vals.push((x.kind, v));
        let Some(st) = &st else { continue };
        let (fa, fe) = (a / BAL_FRAME, (e / BAL_FRAME).min(st.pre.len()));
        let mut t: Vec<(f64, &str)> = st
            .names
            .iter()
            .zip(&st.e)
            .map(|(n, e)| {
                let k = e[fa..fe].iter().map(|v| v[5] as f64).sum::<f64>();
                (
                    10.0 * (k / (e[fa..fe].len() * BAL_FRAME) as f64).max(1e-9).log10(),
                    n.as_str(),
                )
            })
            .collect();
        t.sort_by(|a, b| b.0.total_cmp(&a.0));
        let inst = |n: &str| {
            let t = s.tracks.iter().find(|t| t.name == n).unwrap();
            match &t.inst {
                crate::score::Instrument::Synth(x) => {
                    x.preset.map_or("synth".into(), |p| format!("{p:?}"))
                }
                crate::score::Instrument::Plugin(p) => format!("<{}>", p.kind.name()),
                _ => String::new(),
            }
        };
        let top: Vec<String> = t
            .iter()
            .take(7)
            .map(|(v, n)| format!("{n}/{} {v:.1}", inst(n)))
            .collect();
        text += &format!(
            "{g:?} {seed} {} {}+{}: {:.1} 最大 {:.1} peak {:.1} | {}\n",
            x.name,
            x.bar,
            x.bars,
            v[0],
            v[1],
            v[2],
            top.join(", ")
        );
    }
    let drop: [f64; 3] = std::array::from_fn(|i| {
        let d = vals.iter().filter(|x| x.0 == K::Drop);
        d.map(|x| x.1[i]).fold(-99.0, f64::max)
    });
    let brk = vals.iter().filter(|x| x.0 == K::Break);
    let d = brk.map(|x| std::array::from_fn(|i| x.1[i] - drop[i]));
    (text, d.collect())
}
