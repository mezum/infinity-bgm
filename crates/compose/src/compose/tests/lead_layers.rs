//! 主旋律の層 (docs/sound_design.md「主旋律の層」) の回帰テスト

use super::common::*;
use super::sound::{LEAD_PHRASE, LeadFeats, lead_feats, one_score, traits};
use crate::compose::internals::sound::lead_layers::{Layer, Table, layer_track, lift, norm, sig};
use crate::compose::internals::sound::saturate::LEAD_TRIM;
use crate::compose::public::*;
use crate::score::{Follow, Placement, Pos, Score, Track};
use std::collections::BTreeMap;

/// 芯 (サイドチェインを外す) と層を `LEAD_PHRASE` で描画する
fn phrase(tracks: &[(Track, i32)]) -> Vec<f32> {
    let mut x = one_score("{type: synth}", LEAD_PHRASE, 3);
    x.tracks = tracks
        .iter()
        .map(|(t, oct)| {
            let mut t = t.clone();
            t.fx.retain(|f| f.source().is_none_or(|x| x.is_empty()));
            t.pan = 0.0;
            t.clips = vec![Placement {
                clip: "c".into(),
                at: Pos::START,
                loops: 1,
                transpose: 0,
                octave: *oct,
                follow: Follow::None,
                param: None,
                ahead: 0.0,
            }];
            t
        })
        .collect();
    crate::render(&x).unwrap().pcm
}

/// 1 つの組み合わせの計測
#[derive(Debug)]
pub(super) struct Combo {
    pub(super) genre: Genre,
    pub(super) core: String,
    pub(super) layers: String,
    /// 合計の RMS − 基準の組の RMS (dB)
    pub(super) d_rms: f64,
    /// 層ごとのソロの RMS − 芯のソロ (dB) と目標 (`Layer::db`)
    pub(super) rel: Vec<(&'static str, f64, f32)>,
    pub(super) feats: LeadFeats,
    pub(super) core_feats: LeadFeats,
    /// (重心 Hz, アタック ms, 減衰 ms, 広がり)
    pub(super) traits: (f64, f64, f64, f64),
    pub(super) peak: f32,
    pub(super) finite: bool,
}

/// ジャンルの芯 (seed 1〜40 に出る lead の音源ごとに 1 曲) の lead トラック
fn cores(g: Genre) -> Vec<(String, Track)> {
    let mut m: BTreeMap<String, Track> = BTreeMap::new();
    for seed in 1..=40 {
        let s: Score = generate(g, seed, &Options::default());
        // 共有の空間への送りはインサートに戻して測る (層は芯のチェーンのディレイを写す)
        let lead = with_space(&s, "lead").unwrap();
        let key = sig(&lead.inst);
        m.entry(key).or_insert(lead);
    }
    m.into_iter().collect()
}

/// ジャンルの全組み合わせ (相性の表で除いたものを除く) を 1 回ずつ描画して測る
pub(super) fn combos(gs: &[Genre]) -> Vec<Combo> {
    let mut jobs = vec![];
    for &g in gs {
        let Some(t) = g.def().sound.lead_layers else {
            continue;
        };
        let cs = cores(g);
        // 層の音量の基準 (`Table::layer_vol`) があり芯の候補を足す表は、層の大きさを既存の芯 (足した候補でないもの) に対して測る。
        // 足さない表 (ユーロビートは芯の候補をジャンルのファイルで選び、大きさは揃えてある) は、同じ曲の芯に対して測る
        let added: Vec<String> = t.cores.iter().map(|c| sig(&(c.inst)())).collect();
        let refer = t
            .layer_vol
            .filter(|_| !t.cores.is_empty())
            .and_then(|_| cs.iter().find(|c| !added.contains(&c.0)))
            .map(|c| c.1.clone());
        for (name, lead) in cs.clone() {
            let core = sig(&lead.inst);
            for &body in t.bodies {
                for &attack in t.attacks {
                    if !(t.bad)(&core, body, attack) {
                        let r = refer.clone().unwrap_or_else(|| lead.clone());
                        jobs.push((g, t, name.clone(), lead.clone(), r, body, attack));
                    }
                }
            }
        }
    }
    // 重みの重複を除く
    jobs.sort_by_key(|j| (j.0 as u8, j.2.clone(), bname(j.5), lname(j.6)));
    jobs.dedup_by_key(|j| (j.0 as u8, j.2.clone(), bname(j.5), lname(j.6)));
    std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .into_iter()
            .map(|(g, t, name, lead, refer, body, attack)| {
                crate::test_jobs::spawn(sc, move || {
                    measure_combo(g, t, name, lead, refer, body, attack)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

/// `LEAD_PHRASE` の 16 分の各音の頭 30 ms の RMS (dB)
fn head_db(pcm: &[f32]) -> f64 {
    let step = 60.0 / 145.0 / 4.0 * 48000.0;
    let mut e = 0.0;
    for k in 0..16 {
        let a = (k as f64 * step) as usize * 2;
        e += pcm[a..a + 30 * 48 * 2]
            .iter()
            .map(|v| (*v as f64).powi(2))
            .sum::<f64>();
    }
    10.0 * (e / (16.0 * 30.0 * 48.0 * 2.0)).max(1e-20).log10()
}

fn bname(b: &[&Layer]) -> String {
    if b.is_empty() {
        "-".into()
    } else {
        b.iter().map(|l| l.track).collect::<Vec<_>>().join("+")
    }
}

fn lname(l: Option<&Layer>) -> &'static str {
    l.map_or("-", |l| l.track)
}

fn measure_combo(
    g: Genre,
    t: &Table,
    core: String,
    lead: Track,
    refer: Track,
    body: &'static [&'static Layer],
    attack: Option<&'static Layer>,
) -> Combo {
    let layers: Vec<&Layer> = body.iter().copied().chain(attack).collect();
    // 層は芯の歪み (`sound::saturate`。層を作った後の `Hooks::finish` で芯だけに挿す) を写さず、大きさの基準も歪みの前
    let mut plain = lead.clone();
    plain.fx.retain(|f| f.name() != "saturate");
    if plain.fx.len() < lead.fx.len() {
        plain.volume /= LEAD_TRIM;
    }
    let base = t.layer_vol.unwrap_or(plain.volume);
    // 芯の候補ごとのアタックの層の上げ幅 (`Core::attack_db`) と、その分の芯と重ねる層の下げ
    let db = t
        .cores
        .iter()
        .find(|c| sig(&(c.inst)()) == core)
        .map_or(0.0, |c| c.attack_db);
    let (down, up) = lift(body, attack, db);
    let n = norm(t, body) * down;
    let solo = phrase(&[(lead.clone(), 0)]);
    let core_feats = lead_feats(&solo);
    // 層のソロの比べる相手 (層の音量の基準の芯。無ければこの芯)
    let ref_solo = phrase(&[(refer, 0)]);
    let ref_rms = lead_feats(&ref_solo).rms;
    let mut scaled = lead.clone();
    scaled.volume *= n;
    let mut all = vec![(scaled, 0)];
    let mut rel = vec![];
    for l in &layers {
        // 層のソロは芯の元の音量に対する差で測る
        let tr = layer_track(&plain, l, base);
        let x = phrase(&[(tr, l.oct)]);
        let r = if body.iter().any(|b| std::ptr::eq(*b, *l)) {
            rms_db(&x) - ref_rms
        } else {
            head_db(&x) - head_db(&ref_solo)
        };
        rel.push((l.track, r, l.db));
        let mut tr = layer_track(&plain, l, base * n);
        if attack.is_some_and(|a| std::ptr::eq(a, *l)) {
            tr.volume *= up;
        }
        all.push((tr, l.oct));
    }
    let pcm = phrase(&all);
    let feats = lead_feats(&pcm);
    let tr = traits(&pcm);
    Combo {
        genre: g,
        core,
        layers: format!("{} {}", bname(body), lname(attack)),
        d_rms: feats.rms - (core_feats.rms + 10.0 * (1.0 + t.base as f64).log10()),
        rel,
        feats,
        core_feats,
        traits: (tr.1, tr.2, tr.3, tr.4),
        peak: pcm.iter().fold(0f32, |m, v| m.max(v.abs())),
        finite: pcm.iter().all(|v| v.is_finite()),
    }
}

/// 主旋律の層の全組み合わせ (ジャンル × 芯 × 重ねる層 × アタックの層、相性の表で除いたものを除く) を `LEAD_PHRASE` で
/// 1 回ずつ描画し: NaN なし・peak 0.95 未満、合計の RMS が基準の組 (今までの音) と ±1.5 dB、層のソロの RMS が目標
/// (`Layer::db`) ±3 dB、2〜8 kHz の割合が芯だけより 3 dB 以上増えない (刺さらない)、モノラル化で -1.5 dB 以内 (芯だけで
/// 下回るものは芯より悪くしない)
#[test]
fn lead_layers_sane() {
    let mut bad = vec![];
    let cs = combos(&heavy_genres());
    for c in &cs {
        let id = format!("{:?} {} [{}]", c.genre, c.core, c.layers);
        println!(
            "{id}: 密度 {:.0} / {:.0}、芯 {:.1} dBFS、RMS {:+.1}、層 {:?}、輝き {:.1} / {:.1}、モノ {:.2}、peak {:.2}",
            c.feats.density,
            c.core_feats.density,
            c.core_feats.rms,
            c.d_rms,
            c.rel,
            c.feats.air,
            c.core_feats.air,
            c.feats.mono_db,
            c.peak
        );
        if !c.finite || c.peak >= 0.95 {
            bad.push(format!("{id}: NaN か peak {}", c.peak));
        }
        if c.d_rms.abs() > 1.5 {
            bad.push(format!("{id}: RMS {:+.1} dB", c.d_rms));
        }
        for &(l, r, want) in &c.rel {
            if (r - want as f64).abs() > 3.0 {
                bad.push(format!("{id}: {l} {r:+.1} dB (目標 {want:+.1})"));
            }
        }
        if c.feats.air > c.core_feats.air + 3.0 {
            bad.push(format!(
                "{id}: 2〜8 kHz {:.1} / 芯 {:.1}",
                c.feats.air, c.core_feats.air
            ));
        }
        // 芯だけで -1.5 dB を下回るもの (トランスの trance_lead・big room の FM ブラス) は芯より悪くしない
        if c.feats.mono_db < (-1.5f64).min(c.core_feats.mono_db) - 0.1 {
            bad.push(format!("{id}: モノラル化 {:.2} dB", c.feats.mono_db));
        }
    }
    assert!(!cs.is_empty() || !all_heavy());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// 主旋律の強弱 (`sound::expression`): 全ジャンル 2 曲で、lead と主旋律の層 (ジャンルの `lead_layers` の表で宣言した
/// トラック) の旋律の clip (ハモリ・下支え・ロール・連打を除く) のベロシティが一様でない。層は lead の clip を写して
/// 鳴らすので、付け方の違うトラックが共有する clip として強弱を飛ばされると、ドロップ / サビの主旋律の強弱が消える
#[test]
fn lead_layers_keep_dynamics() {
    use crate::compose::internals::stats::{is_chop, is_harm, is_roll, is_under};
    let mut bad = vec![];
    for g in GENRES {
        let mut names = vec!["lead"];
        if let Some(t) = g.def().sound.lead_layers {
            names.extend(
                t.bodies
                    .iter()
                    .flat_map(|b| b.iter())
                    .chain(t.attacks.iter().flatten())
                    .map(|l| l.track),
            );
        }
        names.sort();
        names.dedup();
        for seed in [1, 2] {
            let s = generate(g, seed, &Options::default());
            for t in s.tracks.iter().filter(|t| names.contains(&t.name.as_str())) {
                let set: std::collections::BTreeSet<u8> = t
                    .clips
                    .iter()
                    .filter(|c| {
                        c.param.is_none()
                            && ![is_harm, is_under, is_roll, is_chop]
                                .iter()
                                .any(|f| f(&c.clip))
                    })
                    .filter_map(|c| s.clips[&c.clip].notes.as_ref())
                    .flat_map(|q| &q.0)
                    .filter_map(|x| match x {
                        crate::score::Token::Note { vel, .. } => {
                            Some(vel.unwrap_or(crate::score::DEFAULT_VEL))
                        }
                        _ => None,
                    })
                    .collect();
                if set.len() == 1 {
                    bad.push(format!(
                        "{g:?} {seed}: {} のベロシティが一様 {set:?}",
                        t.name
                    ));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
