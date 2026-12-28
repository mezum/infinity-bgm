//! 音色の候補の音量合わせ (docs/preset_plan.md 1.4): 候補の表 (`sound::timbre` を通る表) の音色を 1 つずつ強制して同じ seed の曲を作り、
//! そのトラックだけを実際の譜面・チェーンで描いて、先頭の候補 (基準) と同じラウドネスになる倍率を出す

use super::super::common::*;
use super::super::sound::*;
use crate::compose::internals::sound::{TIMBRE_FORCE, TIMBRE_SEEN};
use crate::compose::public::*;
use crate::score::{Instrument, Score};

/// 候補どうしのラウドネスの差の許容 (dB)。同じフレーズのソロの検査 (`new_presets_level_matched`) と同じ幅
const TOL: f64 = 1.5;

/// 検査で測る曲の数 (`timbre_gain_report` の既定と同じ)
pub(in super::super) const SEEDS_N: usize = 3;

/// ソロを描くときのマスターの音量 (リミッタに触れない大きさ)
const HEAD: f32 = 0.1;

/// [`TOL`] に入っていない今の候補 (ジャンル, トラック, 音色)。検査を入れたときに既に外れていたもので、音は変えていない。
/// 値は `timbre_gain_report` で見る。直したら消す
const KNOWN_OFF: &[(&str, &str, &str)] = &[
    ("synthwave", "bass", "SynthSawBass"),
    ("french-house", "bass", "SynthBass"),
    ("french-house", "lead", "HouseOrgan"),
    ("tech-house", "bass", "TechnoBass"),
    ("eurobeat", "bass", "FmBass"),
    ("uplifting", "bass", "UpliftPluckBass"),
    ("uplifting", "lead", "UpliftPluckLead"),
    ("j-core", "arp", "fm4#1"),
    ("j-core", "bass", "fm4#1"),
    ("j-core", "lead2", "fm4#1"),
    ("rawstyle", "bass", "HsMidBass"),
    ("rawstyle", "lead", "RawFmScreech"),
    ("rawstyle", "lead", "RawWahScreech"),
    ("euphoric", "bass", "HsMidBass"),
];

/// 候補 1 つの計測 (基準との差は seed の平均、dB)
pub(in super::super) struct Row {
    pub(in super::super) name: String,
    /// 表の今の値と、写す値 (基準と同じラウドネスになる)
    pub(in super::super) gain: f32,
    pub(in super::super) new_gain: f64,
    /// 今の値でのラウドネスの差と、seed ごとの最小・最大
    pub(in super::super) d: f64,
    pub(in super::super) range: (f64, f64),
    /// 写す値を当てた後の peak (dBFS、seed の最大)
    pub(in super::super) peak: f64,
    /// 写す値を当てた後の、帯域 (`Mix::bands`) の量の基準との差
    pub(in super::super) bands: [f64; 5],
    /// 帯域の割合 (自分の全体比 dB) の (基準, この候補)
    pub(in super::super) share: ([f64; 5], [f64; 5]),
    /// NaN・無限大も無音も無い
    pub(in super::super) sane: bool,
}

/// トラックの音源の呼び名。プリセットの名前、無ければ種類と候補の番号 `k` (`fm4#1`)
fn name_of(s: &Score, track: &str, k: usize) -> String {
    match &s.tracks.iter().find(|t| t.name == track).unwrap().inst {
        Instrument::Synth(p) => p
            .preset
            .as_ref()
            .map_or_else(|| format!("synth#{k}"), |p| format!("{p:?}")),
        Instrument::Plugin(p) => format!("{}#{k}", p.kind.name()),
        Instrument::Drum(d) => format!("{:?}#{k}", d.kind),
    }
}

/// 候補 `k` を強制した曲と、通った表の音量の値。描くのは `track` だけ (サイドチェインの検出元は音量 0 で残す。検出は音量の前)
fn solo(g: Genre, seed: u64, track: &str, k: usize) -> Option<(Score, Vec<f32>)> {
    TIMBRE_SEEN.take();
    TIMBRE_FORCE.set(Some((track.into(), k)));
    let mut s = generate_draft(g, seed, &Options::default());
    TIMBRE_FORCE.set(None);
    let gains = TIMBRE_SEEN.take().remove(track)?;
    // トラックに音の無い曲 (リフが主役の曲など) は測らない
    s.tracks
        .iter()
        .find(|t| t.name == track && t.clips.iter().any(|c| c.param.is_none()))?;
    let mut sources: Vec<String> = s
        .tracks
        .iter()
        .filter(|t| t.name == track)
        .flat_map(|t| &t.fx)
        .chain(s.buses.iter().flat_map(|b| &b.fx))
        .filter_map(|f| f.source().map(String::from))
        .collect();
    // 検出元が別の検出元を持つことがある (バスが lead を検出元にし、lead の comp は kick を見る) ので、辿って全部残す
    let mut i = 0;
    while i < sources.len() {
        let next: Vec<String> = s
            .tracks
            .iter()
            .filter(|t| t.name == sources[i])
            .flat_map(|t| &t.fx)
            .filter_map(|f| f.source().map(String::from))
            .filter(|x| !sources.contains(x))
            .collect();
        sources.extend(next);
        i += 1;
    }
    s.tracks
        .retain(|t| t.name == track || sources.contains(&t.name));
    for t in s.tracks.iter_mut().filter(|t| t.name != track) {
        t.volume = 0.0;
        t.clips.retain(|c| {
            (c.param.as_deref()).is_none_or(|p| p != "volume" && !p.starts_with("send."))
        });
    }
    // 検出元はバスにも送らない (送りは音量の後なので鳴らないが、バスごと除ける)
    for b in &mut s.buses {
        b.from.retain(|t| t == track);
        b.sends.retain(|x| x.track == track);
    }
    s.prune_buses();
    s.master.fx.clear();
    s.master.clips.clear();
    // マスターのリミッタ (天井 −1 dB) に触れると倍率が効かないので、下げて描く (`render_head` が戻す)
    s.master.volume = HEAD;
    Some((s, gains))
}

/// 曲頭から、`track` が鳴る最初のドロップ (drop / sabi / theme A。[`sec_label`]) の終わりまでの PCM。無ければ曲の全部
fn render_head(s: &Score, track: &str) -> Vec<f32> {
    let t = s.tracks.iter().find(|t| t.name == track).unwrap();
    let end = s
        .sections
        .iter()
        .filter(|x| matches!(sec_label(&x.name).as_str(), "drop" | "sabi" | "theme A"))
        .find(|x| {
            t.clips
                .iter()
                .any(|c| c.param.is_none() && (x.at..x.at + x.bars).contains(&c.at.bar))
        })
        .map(|x| (x.at + x.bars) as usize - 1);
    let mut r = crate::render::Renderer::new(s).unwrap();
    let m = r.meta();
    let n = end
        .and_then(|b| m.bars.get(b).map(|&f| f as usize))
        .unwrap_or(m.total_frames as usize);
    let mut pcm = vec![0.0; n * 2];
    r.render_block(&mut pcm);
    // マスターの音量を戻す
    pcm.iter_mut().for_each(|x| *x /= HEAD);
    pcm
}

/// `track` の候補の表を、`seeds` 曲 (そのトラックが鳴り、候補で音が変わる曲) で測る。先頭の行が基準。同じ音の候補 (重みの重複) は
/// 1 行にまとめる。表を通らないトラックは空
pub(in super::super) fn rows(g: Genre, track: &str, seeds: usize) -> Vec<Row> {
    type Take = (String, f32, bool, f64, f64, [f64; 5], [f64; 5]);
    let mut songs: Vec<Vec<Score>> = vec![];
    let mut gains = vec![];
    for seed in 1..=24 {
        let solo = |k| crate::test_jobs::with_slot(|| solo(g, seed, track, k));
        let Some((base, gs)) = solo(0) else {
            continue;
        };
        let all: Vec<Score> = std::iter::once(base)
            .chain((1..gs.len()).map(|k| solo(k).unwrap().0))
            .collect();
        // 候補を使わない曲 (パターンや別の仕掛けで音色が決まる曲) は飛ばす
        let same = |a: &Score, b: &Score| a.tracks == b.tracks && a.oscs == b.oscs;
        if gs.len() > 1 && all.iter().all(|x| same(x, &all[0])) {
            continue;
        }
        if gains.is_empty() {
            gains = gs;
        }
        songs.push(all);
        if songs.len() == seeds {
            break;
        }
    }
    if songs.is_empty() {
        return vec![];
    }
    let keep: Vec<usize> = (0..gains.len())
        .filter(|&k| {
            !(0..k).any(|j| {
                songs
                    .iter()
                    .all(|v| v[j].tracks == v[k].tracks && v[j].oscs == v[k].oscs)
            })
        })
        .collect();
    // [候補][seed]
    let takes: Vec<Vec<Take>> = std::thread::scope(|sc| {
        let gains = &gains;
        let hs: Vec<Vec<_>> = keep
            .iter()
            .map(|&k| {
                songs
                    .iter()
                    .map(|v| {
                        crate::test_jobs::spawn(sc, move || {
                            let pcm = render_head(&v[k], track);
                            let (m, loud) = (measure(&pcm), loudness(&pcm));
                            let peak = pcm.iter().fold(0f32, |m, x| m.max(x.abs())) as f64;
                            (
                                name_of(&v[k], track, k),
                                gains[k],
                                pcm.iter().all(|x| x.is_finite()) && loud > -70.0,
                                loud,
                                20.0 * peak.max(1e-10).log10(),
                                m.bands.map(|b| b + m.rms_db + m.mono_db),
                                m.bands,
                            )
                        })
                    })
                    .collect()
            })
            .collect();
        hs.into_iter()
            .map(|v| v.into_iter().map(|h| h.join().unwrap()).collect())
            .collect()
    });
    let mean = |xs: &[f64]| xs.iter().sum::<f64>() / xs.len() as f64;
    let base = &takes[0];
    takes
        .iter()
        .map(|t| {
            let ds: Vec<f64> = t.iter().zip(base).map(|(a, b)| a.3 - b.3).collect();
            let d = mean(&ds);
            let share = |v: &[Take]| {
                std::array::from_fn(|i| mean(&v.iter().map(|x| x.6[i]).collect::<Vec<_>>()))
            };
            Row {
                name: t[0].0.clone(),
                gain: t[0].1,
                new_gain: t[0].1 as f64 * 10f64.powf(-d / 20.0),
                d,
                range: ds
                    .iter()
                    .fold((f64::MAX, f64::MIN), |r, &x| (r.0.min(x), r.1.max(x))),
                peak: t.iter().map(|x| x.4).fold(f64::MIN, f64::max) - d,
                bands: std::array::from_fn(|i| {
                    let v: Vec<f64> = t.iter().zip(base).map(|(a, b)| a.5[i] - b.5[i]).collect();
                    mean(&v) - d
                }),
                share: (share(base), share(t)),
                sane: t.iter().all(|x| x.2),
            }
        })
        .collect()
}

/// 候補の表を通るトラック (seed 1〜3 の曲で通った表)
pub(in super::super) fn tables(g: Genre) -> Vec<String> {
    TIMBRE_SEEN.take();
    for seed in 1..=3 {
        generate_draft(g, seed, &Options::default());
    }
    TIMBRE_SEEN.take().into_keys().collect()
}

/// 音色の候補 (`sound::timbre` を通る表) は、実際の譜面のソロ (エフェクトの後) のラウドネスが先頭の候補と ±[`TOL`] dB。
/// 外れたら `timbre_gain_report` の「写す値」を表に写す
#[test]
fn timbre_levels_matched() {
    let jobs: Vec<(Genre, String)> = heavy_genres()
        .into_iter()
        .flat_map(|g| tables(g).into_iter().map(move |t| (g, t)))
        .collect();
    // 描画と作曲の枠は `rows` の中で取る
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|(g, t)| {
                sc.spawn(move || {
                    let id = g.def().id.to_string();
                    let mut bad = vec![];
                    for r in rows(*g, t, SEEDS_N) {
                        let known = KNOWN_OFF.contains(&(id.as_str(), t.as_str(), r.name.as_str()));
                        if !r.sane || (r.d.abs() > TOL && !known) {
                            bad.push(format!(
                                "{id} {t} {}: 基準との差 {:+.1} dB (今の値 {} → 写す値 {:.3})",
                                r.name, r.d, r.gain, r.new_gain
                            ));
                        }
                    }
                    bad
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
