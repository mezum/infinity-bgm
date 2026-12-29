//! ステレオの広がりの回帰テスト (docs/sound_design.md「ステレオの広がり」)

use super::common::*;
use crate::compose::internals::*;
use crate::compose::public::*;
use crate::score::{Placement, Score, SectionKind};

// ---------------------------------------------------------------------------
// ステレオの広がり (docs/sound_design.md「ステレオの広がり」)
// ---------------------------------------------------------------------------

/// ミックス全体のステレオの指標
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Stereo {
    /// Side / Mid のエネルギー比 (dB)。M = (L+R)/2、S = (L-R)/2。-∞ がモノラル、0 で M と S が同じ
    pub(super) sm_db: f64,
    /// 帯域別の L/R 相関 (<150 Hz / 150 Hz〜2 kHz / >2 kHz)
    pub(super) corr: [f64; 3],
    /// L と R の RMS の差 (dB、正 = 左が大きい)。曲全体
    pub(super) bal_db: f64,
    /// セクション単位の L/R の差の絶対値の最大 (dB) とそのセクションの名前
    pub(super) bal_sec_db: f64,
    pub(super) bal_sec: &'static str,
    /// モノラル (M) にしたときの RMS の変化 (dB、ステレオの RMS 比。0 に近いほどモノラル互換)
    pub(super) mono_db: f64,
    /// 時間方向の動き: 1 拍ごとの L/R の差 (dB) の標準偏差
    pub(super) move_db: f64,
    /// セクションの種類別の Side / Mid (dB): ヴァース系 (verse / build / break) とドロップ
    pub(super) sm_verse: f64,
    pub(super) sm_drop: f64,
}

pub(super) fn stereo_of(r: &crate::Rendered) -> Stereo {
    let pcm = &r.pcm;
    let (l, rr): (Vec<f32>, Vec<f32>) = pcm.chunks(2).map(|f| (f[0], f[1])).unzip();
    let e = |a: &[f32], b: &[f32]| {
        a.iter()
            .zip(b)
            .map(|(x, y)| *x as f64 * *y as f64)
            .sum::<f64>()
    };
    let corr = |a: &[f32], b: &[f32]| e(a, b) / (e(a, a) * e(b, b)).sqrt().max(1e-20);
    let (l150, r150) = (lowpass(&l, 150.0), lowpass(&rr, 150.0));
    let (l2k, r2k) = (lowpass(&l, 2000.0), lowpass(&rr, 2000.0));
    let sub = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<f32>>();
    let (lm, rm) = (sub(&l2k, &l150), sub(&r2k, &r150));
    let (lh, rh) = (sub(&l, &l2k), sub(&rr, &r2k));
    let sm = |a: usize, b: usize| {
        let (mut m, mut s) = (0.0, 0.0);
        for i in a..b {
            let (x, y) = (l[i] as f64, rr[i] as f64);
            m += (x + y).powi(2);
            s += (x - y).powi(2);
        }
        10.0 * (s.max(1e-20) / m.max(1e-20)).log10()
    };
    let bal = |a: usize, b: usize| {
        10.0 * (e(&l[a..b], &l[a..b]).max(1e-20) / e(&rr[a..b], &rr[a..b]).max(1e-20)).log10()
    };
    let n = l.len();
    let (ee_l, ee_r) = (e(&l, &l), e(&rr, &rr));
    let mono = l
        .iter()
        .zip(&rr)
        .map(|(x, y)| (0.5 * (*x as f64 + *y as f64)).powi(2))
        .sum::<f64>();
    let mut st = Stereo {
        sm_db: sm(0, n),
        corr: [corr(&l150, &r150), corr(&lm, &rm), corr(&lh, &rh)],
        bal_db: bal(0, n),
        mono_db: 10.0 * (mono / (0.5 * (ee_l + ee_r))).log10(),
        ..Default::default()
    };
    let (mut vs, mut ds) = ((0.0, 0.0), (0.0, 0.0));
    for sec in &r.meta.sections {
        let (a, b) = (sec.start as usize, (sec.end as usize).min(n));
        if b <= a {
            continue;
        }
        if bal(a, b).abs() > st.bal_sec_db {
            st.bal_sec_db = bal(a, b).abs();
            st.bal_sec = sec.name.clone().leak();
        }
        let (m, s) = l[a..b]
            .iter()
            .zip(&rr[a..b])
            .fold((0.0, 0.0), |acc, (x, y)| {
                let (x, y) = (*x as f64, *y as f64);
                (acc.0 + (x + y).powi(2), acc.1 + (x - y).powi(2))
            });
        match sec.kind {
            SectionKind::Drop => (ds.0, ds.1) = (ds.0 + m, ds.1 + s),
            SectionKind::Verse | SectionKind::Build | SectionKind::Break => {
                (vs.0, vs.1) = (vs.0 + m, vs.1 + s)
            }
            _ => {}
        }
    }
    let db = |x: (f64, f64)| 10.0 * (x.1.max(1e-20) / x.0.max(1e-20)).log10();
    (st.sm_verse, st.sm_drop) = (db(vs), db(ds));
    let beats: Vec<f64> = r
        .meta
        .beats
        .windows(2)
        .filter(|w| (w[1] as usize) <= n && w[1] > w[0])
        .map(|w| bal(w[0] as usize, w[1] as usize))
        .filter(|b| b.abs() < 30.0)
        .collect();
    let mean = beats.iter().sum::<f64>() / beats.len().max(1) as f64;
    st.move_db =
        (beats.iter().map(|b| (b - mean).powi(2)).sum::<f64>() / beats.len().max(1) as f64).sqrt();
    st
}

/// hold のオートメーションはセクションの頭で切り替わり、次の配置まで値を保つ (レンダラは配置をまたいで点を直線で
/// 結ぶので、1 拍だけの hold だと次の配置まで値が動き続けていた)。譜面の点をレンダラと同じ規則で評価して、
/// マスターの幅がドロップの間 1.35 のまま、ブレイク・落ちサビで中央に寄せた keys のパンが次のセクションの頭で戻ること、
/// 一般に値が一定の env の後は同じ param の次の配置の HOLD_EDGE 拍前まで値が変わらないことを確かめる
#[test]
fn holds_step_at_section_heads() {
    // 点を位置の順に並べ (同じ位置は譜面の順。レンダラと同じ安定な並べ替え)、直線で補間する
    let lane = |s: &Score, ps: &[Placement], param: &str| {
        let mut pts: Vec<(f64, f32)> = vec![];
        for p in ps.iter().filter(|p| p.param.as_deref() == Some(param)) {
            let env = s.clips[&p.clip].env.as_ref().unwrap();
            pts.extend(env.0.iter().map(|&(b, v)| (beat_of(p.at) + b, v)));
        }
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        pts
    };
    let value = |pts: &[(f64, f32)], x: f64| -> Option<f32> {
        let i = pts.iter().rposition(|p| p.0 <= x)?;
        let (b0, v0) = pts[i];
        Some(pts.get(i + 1).map_or(v0, |&(b1, v1)| {
            v0 + (v1 - v0) * ((x - b0) / (b1 - b0)) as f32
        }))
    };
    let mut bad = vec![];
    let (mut drops, mut keys) = (0, 0);
    for g in heavy_genres() {
        for seed in [1, 2, 3] {
            let s = generate(g, seed, &Options::default());
            let id = format!("{g:?} {seed}");
            let width = lane(&s, &s.master.clips, "fx.width.amount");
            let kp = s.tracks.iter().find(|t| t.name == "keys");
            let kp = kp.map(|t| (t.pan, lane(&s, &t.clips, "pan")));
            for (i, sec) in s.sections.iter().enumerate() {
                let a = (sec.at - 1) as f64 * 4.0;
                let e = a + sec.bars as f64 * 4.0;
                let steps = ((e - a - HOLD_EDGE) * 4.0) as usize;
                let beats = || (0..=steps).map(|k| a + k as f64 / 4.0);
                if sec.kind == SectionKind::Drop {
                    drops += 1;
                    if let Some(x) = beats().find(|&x| value(&width, x) != Some(1.35)) {
                        let v = value(&width, x);
                        bad.push(format!("{id}: {} の {x} 拍目の幅 {v:?}", sec.name));
                    }
                }
                // 中央に寄せた区間: その頭に 0 の点がある
                let Some((pan, pts)) = &kp else { continue };
                if !pts.contains(&(a, 0.0)) {
                    continue;
                }
                keys += 1;
                if let Some(x) = beats().find(|&x| value(pts, x) != Some(0.0)) {
                    let v = value(pts, x);
                    bad.push(format!(
                        "{id}: {} の {x} 拍目の keys のパン {v:?}",
                        sec.name
                    ));
                }
                // 次も中央に寄せる区間 (ブレイク → 落ちサビ) なら戻さない
                if i + 1 < s.sections.len()
                    && !pts.contains(&(e, 0.0))
                    && value(pts, e) != Some(*pan)
                {
                    let v = value(pts, e);
                    bad.push(format!("{id}: {} の次の頭の keys のパン {v:?}", sec.name));
                }
            }
            // 一般に: 値が一定の env の配置の後は、同じ param の次の配置の HOLD_EDGE 拍前まで値が変わらない
            let lanes = s.tracks.iter().map(|t| (t.name.as_str(), &t.clips));
            for (name, ps) in lanes.chain([("master", &s.master.clips)]) {
                for p in ps {
                    let (Some(param), Some(env)) = (&p.param, &s.clips[&p.clip].env) else {
                        continue;
                    };
                    let v = env.0[0].1;
                    if env.0.iter().any(|x| x.1 != v) {
                        continue;
                    }
                    let at = beat_of(p.at);
                    let next = ps
                        .iter()
                        .filter(|q| q.param == p.param && beat_of(q.at) > at)
                        .map(|q| beat_of(q.at))
                        .min_by(f64::total_cmp);
                    let pts = lane(&s, ps, param);
                    let end = next.map_or(at + 1.0, |n| n - HOLD_EDGE);
                    let steps = ((end - at) * 4.0) as usize;
                    let x = (0..=steps)
                        .map(|k| at + k as f64 / 4.0)
                        .chain([end])
                        .find(|&x| value(&pts, x) != Some(v));
                    if let Some(x) = x {
                        let w = value(&pts, x);
                        bad.push(format!(
                            "{id}: {name} の {param} ({:?} の {v}) が {x} 拍目で {w:?}",
                            p.at
                        ));
                    }
                }
            }
        }
    }
    // 全ジャンルを合わせた数の判定は、IBGM_GENRES で絞ったときは飛ばす
    if all_heavy() {
        assert!(drops > 10 && keys > 0, "drops {drops}, keys {keys}");
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 上物・小物が中央に忘れられていない (`sound::place` の表 `SIDES` に無い名前のトラックを足すと落ちる)。各ジャンル 6 曲で、
/// 下の一覧に無いトラックは、固定のパン・パンのオートメーション・1 音ごとのパン (notepan)・オートパンのどれかを持つ。
/// 片耳だけになる ±0.9 より外には置かない
#[test]
fn tops_are_panned() {
    use crate::fx::FxSpec;
    // 中央に置くと決めたもの (オケヒの重ね `orch_*` も。芯の `orch` は左右に)。`gap_` はギャップに残す元のトラックと同じ
    const CENTER: &[&str] = &[
        // キック・スネア・低い音 (ブレイクビーツのループはスネアを含む)
        "kick",
        "kick_sc",
        "clap",
        "snare",
        "brk",
        "rev_kick",
        "impact",
        "subdrop",
        "bass",
        "bass2",
        "bass_hi",
        "sub",
        "build_sub",
        "rumble",
        "talk",
        "tri",
        // 主旋律とその重ね・主役のリフ (重ねの方を左右に置く)・歌
        "lead",
        "lead_alt",
        "lead_wide",
        "lead_pluck",
        "lead_click",
        "lead_5th",
        "lead_air",
        "lead_sub",
        "riff",
        "sax",
        "screech",
        "acid_main",
        "vox",
        "vox_dbl",
        "stab_loop_low",
        "stab_hall",
        // 長く鳴る広い音 (幅で左右に広げてある)
        "pad",
        "wall",
        "sweep",
        // 鍵盤が主題の区間だけ鳴る曲では中央のまま
        "keys",
        "keys_arp",
        "keys_pno",
        // チップチューンの効果音
        "chip_sweep",
        "chip_fall",
    ];
    let mut bad = std::collections::BTreeSet::new();
    for g in heavy_genres() {
        // 主役のリフを中央に残すジャンル
        let riff = matches!(g, Genre::Bigroom | Genre::ElectroHouse | Genre::PianoHouse);
        for seed in 1..=6 {
            let s = generate(g, seed, &Options::default());
            for t in &s.tracks {
                let name = t.name.strip_prefix("gap_").unwrap_or(&t.name);
                let lane = t
                    .clips
                    .iter()
                    .filter(|c| c.param.as_deref() == Some("pan"))
                    .flat_map(|c| s.clips[&c.clip].env.as_ref().unwrap().0.iter())
                    .map(|x| x.1);
                let pan = lane.fold(t.pan.abs(), |a, x| a.max(x.abs()));
                let moving =
                    t.fx.iter()
                        .any(|f| matches!(f, FxSpec::Notepan(_) | FxSpec::Autopan(_)));
                if pan > 0.9 {
                    bad.insert(format!("{g:?}: {name} のパン {pan} が片寄りすぎ"));
                }
                let center = CENTER.contains(&name)
                    || name.starts_with("orch_")
                    || riff && name == "stab_loop";
                if pan == 0.0 && !moving && !center {
                    bad.insert(format!("{g:?}: {name} が中央のまま"));
                }
            }
        }
    }
    let bad: Vec<String> = bad.into_iter().collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
