//! bigroom 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // big room は短調 (自然短音階・フリギア) が 9 割以上 (2026-12-16 のユーザーの回答で長調を 1 割未満に。docs/genres/big-room.md 2.6。
    // `bigroom_spec` が 200 曲で長調系 3〜10 % 未満を見る)
    minor_max: 0.97,
    // キックのキレ: 控えめ (big room は主音の聞こえる長い尾が型。`bigroom_sound` が 450 ms 以上を見る): -2.5 → -2.6、-13.5 → -12.4、520 → 470
    kick: Some((-2.1, -12.9, 560.0)),
    ..Limits::DEFAULT
};

/// big room らしい音 (docs/sound_design.md「big room」): キックは頭 200 Hz 以上から 120 ms で終点に落ち
/// (曲の主音に合わせて ±6 半音。36〜65 Hz)、−20 dB まで 450 ms 以上の長いテール (主音に合わせた音程が聞こえる)。ドロップのリードは big room のリード
/// (頭のピッチのダイブ) が 6 割以上、ブレイクの鍵盤はピアノが半分以上
#[test]
fn bigroom_sound() {
    let seeds: Vec<u64> = SEEDS.iter().copied().chain(100..110).collect();
    let mut bad = vec![];
    let (mut big, mut piano) = (0, 0);
    for &seed in &seeds {
        let s = generate(Genre::Bigroom, seed, &Options::default());
        big += (synth_name(&s, "lead").as_deref() == Some("BigroomLead")) as usize;
        let physical = s.tracks.iter().any(|t| t.name == "keys" && is_piano(t));
        piano += (physical || synth_name(&s, "keys").as_deref() == Some("GrandPiano")) as usize;
        if seed != seeds[0] {
            continue;
        }
        let k = hit_feats(&solo_pcm(&s, "kick", "x:1 | .:1", Follow::None, 0).unwrap());
        println!("kick {k:?}");
        if k.f0[0] < 200.0 || !(36.0..=65.0).contains(&k.f0[3]) || k.t20_ms < 450.0 {
            bad.push(format!("キック {:?} / {} ms", k.f0, k.t20_ms));
        }
    }
    println!("big room のリード {big} / {}、ピアノ {piano}", seeds.len());
    if big * 10 < seeds.len() * 6 || piano * 2 < seeds.len() {
        bad.push(format!("リード {big}、ピアノ {piano}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// ドロップの頭 8 小節の主役 (モチーフ `stab_loop`、無ければ主題 `lead`) の 1 曲の値: (ドロップの数,
/// 頭が 4 小節以下の繰り返しで、前の小節と同じ音 (位置と高さ) の小節が半分以上のドロップの数, その音程の種類の合計,
/// 頭の音数 / 小節の合計, 最後のドロップの後半の頭 8 小節に主題があるか)。構成の雛形の 32 小節の行 (16 + 16 の同じ呼び名の
/// ドロップ) は 1 つに数える (頭は行の頭)。雛形の無いジャンルは、最後のドロップのセクションの後半 = その頭 (以前と同じ)
fn drop_heads(s: &crate::score::Score) -> (f64, f64, f64, f64, bool) {
    use super::tech_house::loop_len;
    use crate::score::SectionKind;
    use std::collections::BTreeSet;
    let (motif, lead) = (stats::expand(s, "stab_loop"), stats::expand(s, "lead"));
    let (mut n, mut short, mut pcs, mut npb, mut last) = (0.0, 0.0, 0.0, 0.0, false);
    // 行 (頭, 終わり)
    let mut rows: Vec<(u32, u32)> = vec![];
    for (i, x) in s.sections.iter().enumerate() {
        if x.kind != SectionKind::Drop {
            continue;
        }
        match rows.last_mut() {
            Some(r) if !x.label.is_empty() && s.sections[i - 1].label == x.label => {
                r.1 = x.at + x.bars
            }
            _ => rows.push((x.at, x.at + x.bars)),
        }
    }
    for (k, &(at, end)) in rows.iter().enumerate() {
        let bars = (end - at).min(8);
        let a = (at - 1) as f64 * 4.0;
        let in_bar = |v: &[stats::Ev], b: u32| -> BTreeSet<(i64, i32)> {
            let s = a + b as f64 * 4.0;
            v.iter()
                .filter(|v| v.beat >= s - 1e-6 && v.beat < s + 4.0 - 1e-6)
                .map(|v| (((v.beat - s) * 4.0).round() as i64, v.midi))
                .collect()
        };
        let head = |v: &[stats::Ev]| -> Vec<stats::Ev> {
            v.iter()
                .filter(|v| v.beat >= a - 1e-6 && v.beat < a + bars as f64 * 4.0 - 1e-6)
                .cloned()
                .collect()
        };
        let th = head(&lead);
        if k + 1 == rows.len() {
            // 後半の頭 8 小節 (雛形の無いジャンルの 16 小節のドロップは頭から。以前の「最後のドロップの頭」)
            let m = if s.sections.iter().any(|x| !x.label.is_empty()) {
                at + (end - at) / 2
            } else {
                at
            };
            let (ma, me) = (
                (m - 1) as f64 * 4.0,
                (m - 1 + (end - m).min(8)) as f64 * 4.0,
            );
            let cnt = lead
                .iter()
                .filter(|v| v.beat >= ma - 1e-6 && v.beat < me - 1e-6)
                .count();
            last = cnt as f64 / (end - m).min(8) as f64 > 0.5;
        }
        let mut ev = head(&motif);
        if ev.is_empty() {
            ev = th;
        }
        n += 1.0;
        npb += ev.len() as f64 / bars as f64;
        let same = (1..bars)
            .filter(|&b| !in_bar(&ev, b).is_empty() && in_bar(&ev, b) == in_bar(&ev, b - 1))
            .count();
        let r: Vec<&stats::Ev> = ev.iter().collect();
        if loop_len(&r, a, bars) <= 4.0 && same * 2 >= (bars - 1) as usize {
            short += 1.0;
            pcs += ev
                .iter()
                .map(|v| v.midi.rem_euclid(12))
                .collect::<BTreeSet<_>>()
                .len() as f64;
        }
    }
    (n, short, pcs, npb, last)
}

/// 本場との照合 (30 曲、同じ seed の electro-house・future-house・tech-house と同じ指標。docs/genres/big-room.md):
/// 最後でないドロップの頭は 1 小節のモチーフの A A A B (4 割以上のドロップ、音程 3 種以下。future-house・tech-house は 2 割未満)、
/// 長い主題は最後のドロップの後半の頭に残る (9 割以上。構成の雛形の型 1 のドロップ 2 は前半がモチーフ)。big-room は雛形の型 1 の曲だけ。ドロップは要素が少ない: スタブ (和音) 無し、上モノの層・パーカッションが
/// ほかの 3 つより少ない。サブはキックに付く (ベースのうちキックと同じ拍が 6 割以上でほかより多い)。
/// `--nocapture` で値と、ベース・構成・旋法を出す (electro-house も頭はリフなので、頭の割合は比べない)
#[test]
fn bigroom_source() {
    use super::tech_house::src_metrics;
    let n = 30;
    let mut rows = vec![];
    for g in [
        Genre::Bigroom,
        Genre::ElectroHouse,
        Genre::FutureHouse,
        Genre::TechHouse,
    ] {
        let mut scales = std::collections::BTreeMap::new();
        let mut m = [0.0; 5];
        let mut lastn = 0;
        let mut v = [0.0; 14];
        // big-room は雛形の型 1 の曲だけ (型 2 のエピック型 (1 割) はドロップで音数を減らさない宣言。docs/genres/big-room.md 4 章)
        let seeds: Vec<u64> = (1..)
            .filter(|&seed| {
                g != Genre::Bigroom
                    || plan_for(g.def(), seed, &Options::default())
                        .secs
                        .iter()
                        .any(|x| x.tpl.is_some_and(|t| t.name.starts_with("ドロップ")))
            })
            .take(n as usize)
            .collect();
        for &seed in &seeds {
            let s = generate(g, seed, &Options::default());
            *scales.entry(format!("{:?}", s.key[0].scale)).or_insert(0) += 1;
            let d = drop_heads(&s);
            for (a, b) in m.iter_mut().zip([d.0, d.1, d.2, d.3]) {
                *a += b;
            }
            lastn += d.4 as u32;
            let x = src_metrics(&s);
            for (a, b) in v.iter_mut().zip([
                x.lead_npb,
                x.lead_loop,
                x.layers,
                x.bass_npb,
                x.bass_pcs_bar,
                x.bass_on_kick,
                x.bass_off8,
                x.perc,
                x.stabs,
                x.intro,
                x.drop_len,
                x.peak_len,
                x.breaks,
                x.secs,
            ]) {
                *a += b / n as f64;
            }
        }
        println!(
            "{g:?}: 頭が短い繰り返し {}/{}・その音程 {:.1} 種・頭 {:.2} 音/小節、最後の後半の頭に主題 {lastn}/{n}、主役 {:.2} 音/小節・繰り返し {:.1}、層 {:.2}、\
             ベース {:.2} 音/小節・音程 {:.2}・キックと同じ {:.2}・裏 {:.2}、パーカッション {:.1}、スタブ {:.2}、最初のドロップまで {:.1}・ドロップ {:.1}・山 {:.1}・ブレイク {:.1}・{:.0} 秒、旋法 {scales:?}",
            m[1],
            m[0],
            m[2] / f64::max(m[1], 1.0),
            m[3] / m[0],
            v[0],
            v[1],
            v[2],
            v[3],
            v[4],
            v[5],
            v[6],
            v[7],
            v[8],
            v[9],
            v[10],
            v[11],
            v[12],
            v[13]
        );
        // (頭が短い繰り返しの割合, その音程, 最後の頭の主題, 層, キックと同じ拍, パーカッション, スタブ)
        rows.push((
            m[1] / m[0],
            m[2] / f64::max(m[1], 1.0),
            lastn,
            v[2],
            v[5],
            v[7],
            v[8],
        ));
    }
    let (b, others) = (rows[0], &rows[1..]);
    let mut bad = vec![];
    if b.0 < 0.4 || others[1..].iter().any(|o| o.0 >= 0.2) {
        bad.push("頭が短い繰り返しのドロップの割合");
    }
    if b.1 > 3.0 {
        bad.push("モチーフの音程の種類");
    }
    if b.2 < n as u32 * 9 / 10 {
        bad.push("最後のドロップの後半の頭の主題");
    }
    if b.6 > 0.1 || others.iter().any(|o| o.3 <= b.3 || o.5 <= b.5) {
        bad.push("ドロップの要素の少なさ (スタブ・層・パーカッション)");
    }
    if b.4 < 0.6 || others.iter().any(|o| o.4 >= b.4) {
        bad.push("キックに付くサブ");
    }
    assert!(bad.is_empty(), "{bad:?}: {rows:?}");
}

/// ユーザーの仕様 (2026-12-16 の回答 4 通目。docs/genres/big-room.md 2 章) の固定 (30 曲):
/// - モチーフの音作り: モチーフ (`stab_loop`) のある曲は、1 オクターブ上 (`stab_loop_up`)・1 オクターブ下 (`stab_loop_low`)・
///   残響だけの大きいホール (`stab_hall`) がモチーフの小節で同じ位置で鳴る (ドロップの主題にも付く。主題の側は見ない)。低中域は 80 Hz より下を切り (サブに被らない)、ホールは dry 0・
///   大きさ 0.85 以上で、その後ろでキックで 0.8 以上ダッキングする
/// - ビルドの最後: ビルドからドロップへの境界 (キメを除く) の 9 割以上で、ドロップの直前の 1 拍 (ギャップがあればその直前の 1 拍) に
///   クラップが 1 発鳴り、その小節でクラップのリバーブの大きさを 0.85 以上にする。ギャップは無音の上限 (`silence_max`) まで
/// - ライド: 16 小節以上のドロップの行 (構成の雛形の行。32 小節は 16 + 16) の後半 8 小節 (最後の行は後半) に 8 分のライドが
///   あり、それより前には無い (docs/genres/big-room.md 4 章)
/// - モチーフの音程: 主音 (とオクターブ) ともう 1 音だけ。フリギアの曲はその 1 音が ♭2 (主音の半音上) で、回答 6 通目 (3 章) により
///   モチーフのどの小節 (繰り返す A の小節も) にも「根音 → ♭2 → 根音」(オクターブ違いの根音を含む) の続く 3 音がある
/// - ビルドの旋律 (回答 6 通目の 5): ドロップの直前のビルドで vox が鳴れば、vox にリバーブがあり、ビルドの間に大きさ 0.85 以上・
///   返りが増えて 0.5 以上に届き、最後の小節で大きさ 0 (ドロップの頭で残響を切る)。モチーフの残響のある曲はスネアのリバーブを外す
/// - 旋法 (200 曲の計画): 長調系 (短 3 度でない旋法) は 5〜10 % 未満、フリギアは 2 割以上
/// - 1 回目のドロップ: モチーフのある曲の 1 回目のドロップの行は、まるごとモチーフだけ (どの小節にもモチーフがあり、
///   主題 `lead` の音は無い)。主題は後のドロップで鳴る
/// - モチーフの音程は、そのときの調 (ドロップ 2 の頭で上げる転調の後はその調) の主音から数える
#[test]
fn bigroom_spec() {
    let n = 30;
    let mut bad = vec![];
    let (mut motif, mut hits, mut edges, mut firsts, mut phr_songs) = (0, 0, 0, 0, 0);
    let (mut phr_bars, mut phr_turns) = (0u32, 0u32);
    let (mut vox_edges, mut vox_deep) = (0u32, 0u32);
    use crate::fx::FxSpec;
    for seed in 1..=n {
        let s = generate(Genre::Bigroom, seed, &Options::default());
        let core = stats::expand(&s, "stab_loop");
        // その拍の調の主音
        let root_at = |beat: f64| {
            s.key
                .iter()
                .rfind(|k| ((k.at.bar - 1) as f64 * 4.0 + k.at.beat - 1.0) <= beat + 1e-6)
                .unwrap_or(&s.key[0])
                .root
                .midi
        };
        if !core.is_empty() {
            motif += 1;
            motif_layers(&s, &core, seed, &mut bad);
            let pcs: std::collections::BTreeSet<i32> = core
                .iter()
                .map(|v| (v.midi - root_at(v.beat)).rem_euclid(12))
                .collect();
            let phr = s.key[0].scale == crate::score::Scale::Phrygian;
            phr_songs += phr as u32;
            if pcs.len() > 2 || !pcs.contains(&0) || (phr && !pcs.contains(&1)) {
                bad.push(format!("{seed}: モチーフの音程 {pcs:?} (フリギア {phr})"));
            }
            // 回答 6 通目の 4: フリギアの曲は、モチーフのどの小節 (繰り返す A も) にも「根音 → ♭2 → 根音」の続く 3 音がある
            if phr {
                let mut bars: std::collections::BTreeMap<i64, Vec<i32>> = Default::default();
                for v in &core {
                    bars.entry((v.beat / 4.0).floor() as i64)
                        .or_default()
                        .push((v.midi - root_at(v.beat)).rem_euclid(12));
                }
                phr_bars += bars.len() as u32;
                phr_turns += bars
                    .values()
                    .filter(|v| v.windows(3).any(|w| w == [0, 1, 0]))
                    .count() as u32;
            }
        }
        use crate::score::SectionKind;
        // ドロップの行 (頭, 小節数)。同じ呼び名の続くドロップ (32 小節の行の 16 + 16) は 1 つ
        let mut rows: Vec<(u32, u32)> = vec![];
        for (i, x) in s.sections.iter().enumerate() {
            if x.kind != SectionKind::Drop {
                continue;
            }
            match rows.last_mut() {
                Some(r) if s.sections[i - 1].label == x.label => r.1 += x.bars,
                _ => rows.push((x.at, x.bars)),
            }
        }
        // 1 回目のドロップ (モチーフのある曲)
        if !core.is_empty() && rows.len() > 1 {
            firsts += 1;
            let d = crate::score::Section {
                at: rows[0].0,
                bars: rows[0].1,
                ..s.sections[0].clone()
            };
            let d = &d;
            let inside = |name: &str, a: u32, e: u32| {
                stats::expand(&s, name)
                    .iter()
                    .filter(|v| v.beat >= (a - 1) as f64 * 4.0 && v.beat < (e - 1) as f64 * 4.0)
                    .count()
            };
            let full = (d.at..d.at + d.bars).all(|b| inside("stab_loop", b, b + 1) > 0);
            let theme = inside("lead", d.at, d.at + d.bars);
            let later = inside("lead", d.at + d.bars, s.bars + 1);
            if !full || theme > 0 || later == 0 {
                bad.push(format!(
                    "{seed}: 1 回目のドロップ (モチーフ {full}・主題 {theme} 音・後の主題 {later} 音)"
                ));
            }
        }
        // ビルドの最後のクラップ
        let clap = stats::expand_hits(&s, "clap");
        for w in s.sections.windows(2) {
            if w[0].kind != SectionKind::Build || w[1].kind != SectionKind::Drop {
                continue;
            }
            edges += 1;
            let gap = (1..=4)
                .find(|g| w[0].name.contains(&format!("gap {g} beats")))
                .unwrap_or(0);
            if gap > Genre::Bigroom.def().silence_max {
                bad.push(format!("{seed}: ギャップ {gap} 拍"));
            }
            let at = (w[1].at - 1) as f64 * 4.0 - 1.0 - gap as f64;
            // クラップの小節 (1 小節の無音なら前の小節)
            let bar = (at / 4.0).floor() as u32 + 1;
            let deep = s
                .tracks
                .iter()
                .find(|t| t.name == "clap")
                .unwrap()
                .clips
                .iter()
                .any(|c| {
                    c.param.as_deref() == Some("fx.reverb.size")
                        && c.at.bar == bar
                        && s.clips[&c.clip]
                            .env
                            .as_ref()
                            .is_some_and(|e| e.0.iter().any(|p| p.1 >= 0.85))
                });
            hits += (deep && clap.iter().any(|v| (v.beat - at).abs() < 1e-3)) as u32;
            // 回答 6 通目の 5: ビルドの旋律 (vox) の深いリバーブ。返りがビルドの間に増え、ドロップの頭で残響を切る
            let vox = stats::expand(&s, "vox");
            let (va, ve) = ((w[0].at - 1) as f64 * 4.0, (w[1].at - 1) as f64 * 4.0);
            if vox.iter().any(|v| v.beat >= va && v.beat < ve) {
                vox_edges += 1;
                let t = s.tracks.iter().find(|t| t.name == "vox").unwrap();
                let env = |param: &str, a: u32, e: u32| -> Vec<f32> {
                    t.clips
                        .iter()
                        .filter(|c| c.param.as_deref() == Some(param) && (a..e).contains(&c.at.bar))
                        .flat_map(|c| s.clips[&c.clip].env.as_ref().unwrap().0.iter().map(|p| p.1))
                        .collect()
                };
                let has_rv = t.fx.iter().any(|f| matches!(f, FxSpec::Reverb(_)));
                let size = env("fx.reverb.size", w[0].at, w[1].at);
                let mix = env("fx.reverb.mix", w[0].at, w[1].at);
                let big = size.iter().any(|&v| v >= 0.85);
                let cut = env("fx.reverb.size", w[1].at - 1, w[1].at).contains(&0.0);
                let swell =
                    mix.len() >= 2 && mix.last() > mix.first() && mix.iter().any(|&v| v >= 0.5);
                if has_rv && big && cut && swell {
                    vox_deep += 1;
                } else {
                    bad.push(format!(
                        "{seed} {}: ビルドの vox のリバーブ (あり {has_rv}・大きさ {size:?}・返り {mix:?}・切る {cut})",
                        w[0].name
                    ));
                }
            }
        }
        // モチーフの残響を足した曲は、リバーブを 7 本に保つためスネアのリバーブを外す
        if s.tracks.iter().any(|t| t.name == "stab_hall")
            && s.tracks
                .iter()
                .filter(|t| t.name == "snare")
                .flat_map(|t| &t.fx)
                .any(|f| matches!(f, FxSpec::Reverb(_)))
        {
            bad.push(format!("{seed}: スネアにリバーブが残る"));
        }
        // ドロップのライド (行ごと。最後の行は後半から、ほかは後半 8 小節)
        let ride = stats::expand_hits(&s, "ride");
        for (k, &(at, bars)) in rows.iter().enumerate().filter(|x| x.1.1 >= 16) {
            let from = if k + 1 == rows.len() {
                bars / 2
            } else {
                bars - 8
            };
            let x = &s.sections.iter().find(|x| x.at == at).unwrap();
            let (a, h, e) = (
                (at - 1) as f64 * 4.0,
                (at + from - 1) as f64 * 4.0,
                (at + bars - 1) as f64 * 4.0,
            );
            let back: Vec<f64> = ride
                .iter()
                .filter(|v| v.beat >= h && v.beat < e)
                .map(|v| v.beat)
                .collect();
            if back.len() < (bars - from - 1) as usize * 8
                || back.iter().any(|b| (b * 2.0).fract() != 0.0)
            {
                bad.push(format!("{seed} {}: 後半のライド {}", x.name, back.len()));
            }
            if ride.iter().any(|v| v.beat >= a && v.beat < h) {
                bad.push(format!("{seed} {}: 前半にライド", x.name));
            }
        }
    }
    let (mut major, mut phr) = (0, 0);
    for seed in 1..=200 {
        let sc = plan_for(Genre::Bigroom.def(), seed, &Options::default()).scale;
        major += (sc.semis(2) != 3) as u32;
        phr += (sc == crate::score::Scale::Phrygian) as u32;
    }
    println!("200 曲の長調系 {major}、フリギア {phr}");
    if !(10..20).contains(&major) || phr < 40 {
        bad.push(format!("旋法: 長調系 {major} / 200、フリギア {phr}"));
    }
    println!("ビルドの最後のクラップ {hits} / {edges}");
    if hits * 10 < edges * 9 {
        bad.push(format!("ビルドの最後のクラップ {hits} / {edges}"));
    }
    println!(
        "モチーフのある曲 {motif} / {n} (フリギア {phr_songs})、1 回目のドロップがモチーフだけの曲 {firsts}"
    );
    if motif * 2 < n {
        bad.push(format!("モチーフのある曲 {motif}"));
    }
    println!("ビルド → ドロップのうち vox の鳴るビルド {vox_edges}、深いリバーブ {vox_deep}");
    if vox_edges == 0 {
        bad.push("vox の鳴るビルドが無い".into());
    }
    println!(
        "フリギアの曲のモチーフの小節 {phr_bars}、うち「根音 → ♭2 → 根音」のある小節 {phr_turns}"
    );
    if phr_turns < phr_bars || phr_bars == 0 {
        bad.push(format!(
            "フリギアのモチーフの ♭2 {phr_turns} / {phr_bars} 小節"
        ));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// `bigroom_spec` のモチーフの重ねとホール
fn motif_layers(s: &crate::score::Score, core: &[stats::Ev], seed: u64, bad: &mut Vec<String>) {
    use crate::fx::FxSpec;
    // モチーフの鳴る小節だけで比べる (重ねとホールはドロップの主題にも付く)
    let bars: std::collections::BTreeSet<i64> =
        core.iter().map(|e| (e.beat / 4.0).floor() as i64).collect();
    let key = |v: &[stats::Ev], d: i32| -> Vec<(i64, i32)> {
        v.iter()
            .filter(|e| bars.contains(&((e.beat / 4.0).floor() as i64)))
            .map(|e| ((e.beat * 4.0).round() as i64, e.midi + d))
            .collect()
    };
    for (name, d) in [
        ("stab_loop_up", -12),
        ("stab_loop_low", 12),
        ("stab_hall", 0),
    ] {
        // 主題の弱起がモチーフの小節に掛かることがあるので、モチーフの音が全部あるかを見る
        let have: std::collections::BTreeSet<(i64, i32)> =
            key(&stats::expand(s, name), d).into_iter().collect();
        if !key(core, 0).iter().all(|k| have.contains(k)) {
            bad.push(format!("{seed}: {name} がモチーフと揃っていない"));
        }
    }
    let fx = |name: &str| &s.tracks.iter().find(|t| t.name == name).unwrap().fx;
    if !fx("stab_loop_low")
        .iter()
        .any(|f| matches!(f, FxSpec::Eq(e) if e.hp >= 80.0))
    {
        bad.push(format!("{seed}: 低中域の低域を切っていない"));
    }
    let hall = fx("stab_hall");
    let rv = hall
        .iter()
        .position(|f| matches!(f, FxSpec::Reverb(r) if r.dry == 0.0 && r.size >= 0.85));
    let dk = hall.iter().position(
        |f| matches!(f, FxSpec::Duck(d) if d.source.starts_with("kick") && d.depth >= 0.8),
    );
    if !matches!((rv, dk), (Some(r), Some(d)) if r < d) {
        bad.push(format!(
            "{seed}: ホールの残響がキックでダッキングされていない"
        ));
    }
}
