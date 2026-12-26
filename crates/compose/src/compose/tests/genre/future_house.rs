//! future-house 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 短調系 (短調・ドリア) が 7.5 割、長調系 (長調・ミクソリディア) が 2.5 割の設計 (仕様。docs/genres/future-house.md 12 章) + 余裕
    minor_max: 0.9,
    ..Limits::DEFAULT
};

/// 金属的なミッドベース
const METAL: [&str; 2] = ["MetalMidBass", "ClangMidBass"];
/// 金属的でないミッドベース (オルガンベース・ホロウ)
const ROUND: [&str; 2] = ["HouseOrganBass", "HouseFmBass"];

/// フューチャーハウスの形 (20 曲、docs/genres/future-house.md): 124〜128 BPM、2:00〜5:00。主旋律のトラック `lead` は
/// ミッドベース (金属的な FM の [`METAL`] か、オルガンベース・ホロウの [`ROUND`])。ドロップにパッドを置かない。同じ seed で同じ譜面
#[test]
fn future_house_shape() {
    use crate::score::SectionKind as K;
    let g = Genre::FutureHouse;
    let mut bad = vec![];
    let mut kinds = std::collections::BTreeSet::new();
    for seed in 1..=20 {
        let s = generate(g, seed, &Options::default());
        if s != generate(g, seed, &Options::default()) {
            bad.push(format!("{seed}: 同じ seed で譜面が変わる"));
        }
        let bpm = s.tempo[0].bpm;
        if !(124.0..=128.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        let name = synth_name(&s, "lead").unwrap_or_default();
        if !METAL.contains(&name.as_str()) && !ROUND.contains(&name.as_str()) {
            bad.push(format!("{seed}: lead が {name}"));
        }
        kinds.insert(name);
        let pad = s.tracks.iter().find(|t| t.name == "pad").unwrap();
        for d in s.sections.iter().filter(|x| x.kind == K::Drop) {
            if pad
                .clips
                .iter()
                .any(|c| c.param.is_none() && c.at.bar == d.at)
            {
                bad.push(format!("{seed}: ドロップ {} にパッド", d.at));
            }
        }
    }
    // 金属的な 2 種はどちらも出て、金属的でない音も出る
    if METAL.iter().any(|x| !kinds.contains(*x)) || kinds.len() < 3 {
        bad.push(format!("ミッドベースの候補 {kinds:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ドロップの主旋律 (ミッドベース) の (平均の音価 (拍), 8 分の裏 (拍の 0.5) の打点の割合, オクターブ以上の跳躍の割合)
fn drop_lead(s: &crate::score::Score) -> (f64, f64, f64) {
    use crate::score::SectionKind as K;
    let ev: Vec<_> = crate::compose::stats::expand(s, "lead")
        .into_iter()
        .filter(|e| {
            let bar = (e.beat / 4.0) as u32 + 1;
            s.sections
                .iter()
                .any(|x| x.kind == K::Drop && (x.at..x.at + x.bars).contains(&bar))
        })
        .collect();
    let n = ev.len().max(1) as f64;
    let dur = ev.iter().map(|e| e.dur).sum::<f64>() / n;
    let off = ev
        .iter()
        .filter(|e| ((e.beat % 1.0) - 0.5).abs() < 1e-6)
        .count() as f64
        / n;
    let oct = ev
        .windows(2)
        .filter(|w| (w[1].midi - w[0].midi).abs() >= 12)
        .count() as f64
        / (n - 1.0).max(1.0);
    (dur, off, oct)
}

/// 決め手が計測に出ている (30 曲、同じ seed の electro-house と比べる。`--nocapture` で値を出す):
/// 長調系の曲が electro-house より多く 2 割以上、ドロップの主旋律の平均の音価が electro-house の 0.85 倍以下 (短い音価)、
/// 8 分の裏の打点の割合が electro-house の 1.3 倍以上 (裏で跳ねる)、オクターブの跳躍がある。
/// ミッドベースの単体の音は、金属的な 2 種 ([`METAL`]) が electro-house の定番の dirty_mid_bass より重心が高く (明るい・金属の倍音)、
/// 2k–8k の帯域が 3 dB 以上大きい。金属的でない 2 種 ([`ROUND`]) は明るさを見ない (丸い音として入れた。頭の音程の落ちは [`future_house_spec`])
#[test]
fn future_house_character() {
    let n = 30;
    let mut v = [[0.0; 4]; 2];
    for (i, g) in [Genre::FutureHouse, Genre::ElectroHouse]
        .into_iter()
        .enumerate()
    {
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            let (d, o, x) = drop_lead(&s);
            let major = matches!(s.key[0].scale.semis(2), 4) as u32 as f64;
            for (a, b) in v[i].iter_mut().zip([major, d, o, x]) {
                *a += b / n as f64;
            }
        }
    }
    let [f, e] = v;
    println!(
        "長調系 {:.2} / {:.2}、ドロップの音価 {:.3} / {:.3} 拍、8 分の裏 {:.2} / {:.2}、オクターブの跳躍 {:.3} / {:.3} (future / electro)",
        f[0], e[0], f[1], e[1], f[2], e[2], f[3], e[3]
    );
    let mut bad = vec![];
    if f[0] < 0.2 || f[0] <= e[0] {
        bad.push(format!("長調系 {:.2} (electro {:.2})", f[0], e[0]));
    }
    if f[1] > e[1] * 0.85 {
        bad.push(format!("音価 {:.3} (electro {:.3})", f[1], e[1]));
    }
    if f[2] < e[2] * 1.3 {
        bad.push(format!("8 分の裏 {:.2} (electro {:.2})", f[2], e[2]));
    }
    if f[3] <= 0.0 {
        bad.push("オクターブの跳躍が無い".into());
    }
    // 単体の音: 同じフレーズを主旋律のトラックの音色 (チェーン込み、サイドチェイン抜き) で
    let phrase = "1:16 . 8 . . . 5 . 1 . 8 . . . 3 . | .:1";
    let solo = |s: crate::score::Score| {
        let name = synth_name(&s, "lead").unwrap();
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        let lo = lead
            .clips
            .iter()
            .find(|c| c.param.is_none())
            .map_or(0, |c| c.octave);
        let h = hit_feats(&solo_pcm(&s, "lead", phrase, Follow::None, lo).unwrap());
        (name, h)
    };
    // 比べる相手はいつも electro-house の定番の音色 (曲ごとの選択によらない)。`generate` は曲を使い回すので、強制が効くように作り直す
    use crate::compose::internals::sound::TIMBRE_FORCE;
    TIMBRE_FORCE.set(Some(("lead".into(), 0)));
    let base = generate_draft(Genre::ElectroHouse, 1, &Options::default());
    TIMBRE_FORCE.set(None);
    let (_, dirty) = solo(base);
    println!(
        "DirtyMidBass: 重心 {:.0} Hz、帯域 {:.1?}、アタック {:.1} ms、-20 dB {:.0} ms",
        dirty.centroid, dirty.bands, dirty.attack_ms, dirty.t20_ms
    );
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..=20 {
        let (name, h) = solo(generate(Genre::FutureHouse, seed, &Options::default()));
        if !seen.insert(name.clone()) {
            continue;
        }
        println!(
            "{name} (seed {seed}): 重心 {:.0} Hz、帯域 {:.1?}、アタック {:.1} ms、-20 dB {:.0} ms",
            h.centroid, h.bands, h.attack_ms, h.t20_ms
        );
        if !METAL.contains(&name.as_str()) {
            continue;
        }
        if h.centroid <= dirty.centroid || h.bands[3] < dirty.bands[3] + 3.0 {
            bad.push(format!(
                "{name}: 重心 {:.0} Hz・2k–8k {:.1} dB (dirty {:.0} Hz・{:.1} dB)",
                h.centroid, h.bands[3], dirty.centroid, dirty.bands[3]
            ));
        }
    }
    assert!(METAL.iter().all(|x| seen.contains(*x)), "{seen:?}");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 本場との照合の指標 (docs/genres/future-house.md 10 章。30 曲の平均、ドロップはフェイクを除く)
#[derive(Debug, Default, Clone, Copy)]
struct Src {
    /// 前半 8 小節にリフ (主旋律のトラック `lead`) が小節あたり 0.5 音を超えて鳴るドロップの割合
    head: f64,
    /// ドロップのリフの小節のうち、前の小節と打点の位置 (16 分) が同じ小節の割合 (8 小節の句の頭の小節と句末の小節は数えない)
    cell: f64,
    /// リフの打点のうち 8 分の裏の割合
    off8: f64,
    /// リフの打点のうちサブ (`bass`) と同じ時刻に鳴る割合
    lock: f64,
    /// リフの音数 / 小節
    npb: f64,
}

fn src_metrics(s: &crate::score::Score) -> Src {
    use crate::score::SectionKind as K;
    use std::collections::BTreeSet;
    let lead = stats::expand(s, "lead");
    let bass = stats::expand(s, "bass");
    let bar_of = |b: f64| (b / 4.0 + 1e-6).floor() as u32 + 1;
    let row = |bar: u32| -> BTreeSet<i64> {
        lead.iter()
            .filter(|v| bar_of(v.beat) == bar)
            .map(|v| ((v.beat % 4.0) * 4.0).round() as i64)
            .collect()
    };
    let (mut r, mut drops) = (Src::default(), 0.0);
    let (mut cells, mut cell_n, mut on, mut off, mut lock, mut bars) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for d in s
        .sections
        .iter()
        .filter(|x| x.kind == K::Drop && !x.name.contains("fake"))
    {
        drops += 1.0;
        let (a, e) = ((d.at - 1) as f64 * 4.0, (d.at + d.bars - 1) as f64 * 4.0);
        let h8 = a + 4.0 * d.bars.min(8) as f64;
        let ev: Vec<&stats::Ev> = lead
            .iter()
            .filter(|v| v.beat >= a - 1e-6 && v.beat < e - 1e-6)
            .collect();
        let head = ev.iter().filter(|v| v.beat < h8 - 1e-6).count() as f64;
        r.head += (head / d.bars.min(8) as f64 > 0.5) as u32 as f64;
        bars += d.bars as f64;
        for v in &ev {
            on += 1.0;
            off += ((v.beat.rem_euclid(1.0) - 0.5).abs() < 0.1) as u32 as f64;
            lock += bass.iter().any(|b| (b.beat - v.beat).abs() < 0.05) as u32 as f64;
        }
        for b in d.at + 1..d.at + d.bars {
            let k = (b - d.at) % 8;
            if k == 0 || k == 7 {
                continue;
            }
            cell_n += 1.0;
            cells += (!row(b).is_empty() && row(b) == row(b - 1)) as u32 as f64;
        }
    }
    r.head /= f64::max(drops, 1.0);
    r.cell = cells / f64::max(cell_n, 1.0);
    r.off8 = off / f64::max(on, 1.0);
    r.lock = lock / f64::max(on, 1.0);
    r.npb = on / f64::max(bars, 1.0);
    r
}

/// 本場との照合 (30 曲、同じ seed の deep-house・bigroom と同じ指標。docs/genres/future-house.md 10 章):
/// ドロップの主役は主旋律のトラックのミッドベースのリフで、ドロップの頭から鳴る。1 小節のリズムの型を返し
/// (前の小節と同じ打点が 7 割以上)、打点は 8 分の裏が主 (5 割以上) で、
/// サブ (`bass`) が同じ打点で鳴る (仕様でリフをなぞるので 9.5 割以上。12 章)。どれも deep-house・bigroom より大きい。`--nocapture` で値と旋法を出す
#[test]
fn future_house_source() {
    let n = 30;
    let mut sums = vec![];
    for g in [Genre::FutureHouse, Genre::DeepHouse, Genre::Bigroom] {
        let mut m = Src::default();
        let mut scales = std::collections::BTreeMap::new();
        for seed in 1..=n {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let x = src_metrics(&s);
            for (a, b) in [
                (&mut m.head, x.head),
                (&mut m.cell, x.cell),
                (&mut m.off8, x.off8),
                (&mut m.lock, x.lock),
                (&mut m.npb, x.npb),
            ] {
                *a += b / n as f64;
            }
        }
        println!(
            "{g:?}: 頭からリフのあるドロップ {:.2}・1 小節の型の反復 {:.2}・\
             8 分の裏 {:.2}・サブと同じ打点 {:.2}・{:.2} 音/小節、旋法 {scales:?}",
            m.head, m.cell, m.off8, m.lock, m.npb
        );
        sums.push(m);
    }
    let (f, others) = (sums[0], &sums[1..]);
    let all = |p: &dyn Fn(&Src) -> bool| others.iter().all(p);
    let checks = [
        ("頭からリフ", f.head >= 0.95),
        (
            "1 小節の型の反復",
            f.cell >= 0.7 && all(&|o| o.cell < f.cell),
        ),
        ("8 分の裏", f.off8 >= 0.5 && all(&|o| o.off8 < f.off8)),
        (
            "サブと同じ打点",
            f.lock >= 0.95 && all(&|o| o.lock < f.lock),
        ),
    ];
    let bad: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    assert!(bad.is_empty(), "{bad:?}: {f:?} / {others:?}");
}

/// ユーザーの仕様 (docs/genres/future-house.md 12 章) の固定 (30 曲): 明るい曲 (長調・ミクソリディア) は 2〜3 割前後 (15〜40 %)。
/// ドロップのサブ (`bass`) はミッドベースのリフ (`lead` の主旋律) と同じ打点で、同じ音のオクターブ下 (95 % 以上。逆にサブの音の
/// 95 % 以上がリフの打点)、ドロップのサブの最低音は F1〜C2 の近く (4 半音以内)。ハットのスウィングは 53〜58 % で、56 % を超える
/// 曲がある。ミッドベースの頭の音程の落ちはどの曲 (どの音色) にもあり、12 / 24 半音 (両方出る)、減衰 (env2) は 20〜50 ms。`--nocapture` で値を出す
#[test]
fn future_house_spec() {
    use crate::score::{Instrument, SectionKind as K};
    use crate::synth::{ModDst, ModSrc};
    let n = 30;
    let (mut bright, mut leads, mut locked, mut subs, mut on_riff) = (0, 0.0, 0.0, 0.0, 0.0);
    let (mut in_range, mut swings, mut drops_semis) =
        (0, vec![], std::collections::BTreeSet::new());
    let mut bad = vec![];
    for seed in 1..=n {
        let s = generate(Genre::FutureHouse, seed, &Options::default());
        bright += matches!(s.key[0].scale.semis(2), 4) as u32;
        let in_drop = |b: f64| {
            let bar = (b / 4.0 + 1e-6).floor() as u32 + 1;
            s.sections
                .iter()
                .any(|x| x.kind == K::Drop && (x.at..x.at + x.bars).contains(&bar))
        };
        let lead: Vec<_> = stats::expand(&s, "lead")
            .into_iter()
            .filter(|e| in_drop(e.beat))
            .collect();
        let bass: Vec<_> = stats::expand(&s, "bass")
            .into_iter()
            .filter(|e| in_drop(e.beat))
            .collect();
        for l in &lead {
            leads += 1.0;
            locked += bass.iter().any(|b| {
                (b.beat - l.beat).abs() < 1e-6 && l.midi > b.midi && (l.midi - b.midi) % 12 == 0
            }) as u32 as f64;
        }
        for b in &bass {
            subs += 1.0;
            on_riff += lead.iter().any(|l| (b.beat - l.beat).abs() < 1e-6) as u32 as f64;
        }
        let low = bass.iter().map(|b| b.midi).min().unwrap_or(0);
        if !(25..=40).contains(&low) {
            bad.push(format!("{seed}: サブの最低音 {low}"));
        }
        in_range += (29..=36).contains(&low) as u32;
        let sw = swing_of(&s, "hat").unwrap_or(50.0);
        swings.push(sw);
        let lead_t = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        if let Instrument::Synth(p) = &lead_t.inst {
            if !(0.02..=0.05).contains(&p.env2.decay) {
                bad.push(format!("{seed}: 音程の落ちの減衰 {} 秒", p.env2.decay));
            }
            let falls: Vec<i32> = p
                .mods
                .iter()
                .filter(|m| m.src == ModSrc::Env2 && m.dst == ModDst::Pitch)
                .map(|m| m.depth as i32)
                .collect();
            if falls.is_empty() {
                bad.push(format!("{seed}: 頭の音程の落ちが無い ({:?})", p.preset));
            }
            drops_semis.extend(falls);
        }
    }
    let (lo_sw, hi_sw) = swings
        .iter()
        .fold((f64::MAX, f64::MIN), |a, &x| (a.0.min(x), a.1.max(x)));
    println!(
        "明るい曲 {bright}/{n}、リフの音にサブが同じ打点のオクターブ下 {:.3}、サブの音がリフの打点 {:.3}、\
         サブの最低音が F1〜C2 {in_range}/{n}、ハットのスウィング {lo_sw:.1}〜{hi_sw:.1} %、音程の落ち {drops_semis:?} 半音",
        locked / leads,
        on_riff / subs
    );
    let r = bright as f64 / n as f64;
    if !(0.15..=0.4).contains(&r) {
        bad.push(format!("明るい曲 {r:.2}"));
    }
    if locked / leads < 0.95 || on_riff / subs < 0.95 {
        bad.push(format!(
            "サブのなぞり {:.3} / {:.3}",
            locked / leads,
            on_riff / subs
        ));
    }
    if lo_sw < 52.5 || hi_sw > 58.5 || hi_sw < 56.0 {
        bad.push(format!("スウィング {lo_sw:.1}〜{hi_sw:.1}"));
    }
    if drops_semis != [12, 24].into() {
        bad.push(format!("音程の落ち {drops_semis:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
