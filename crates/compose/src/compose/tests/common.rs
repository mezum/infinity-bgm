//! 複数の領域のテスト・レポートで使う補助: シード、帯域の計測 (`measure`)、1 トラックの描画、「暗さ・奇抜さ」の指標 (`mood`)

use crate::compose::internals::*;
use crate::compose::public::*;
use crate::score::{Score, SectionKind};
use std::collections::BTreeSet;

pub(super) const SEEDS: [u64; 5] = [1, 2, 3, 42, 20261210];

/// 主旋律 (lead) の無いドロップで終わる曲を作るジャンル (rawstyle のクライマックスなし・前半型。docs/genres/rawstyle.md 11.6。
/// hard-techno の主題の無い曲。docs/genres/hard-techno.md 13 章)
pub(super) const ANTI_END: &[Genre] = &[Genre::Rawstyle, Genre::HardTechno];

/// 雛形の行の `plays` が役 `r` を抜いたセクション (`p.secs[i]`。行の後半 (`half`) のセクションは `Half::plays`。雛形の無いジャンル・
/// セットアップは false。docs/form_per_genre.md)
pub(super) fn tpl_cuts(p: &crate::compose::Plan, i: usize, r: form::Role) -> bool {
    let x = &p.secs[i];
    let Some(t) = x.tpl else { return false };
    let plays = match (t.half, form::half_of(p, x)) {
        (Some(h), Some((_, mid, _))) if x.at >= mid => h.plays,
        _ => t.plays,
    };
    plays.is_some_and(|x| !x.contains(&r))
}

/// 単独で作った曲 (前の曲の無い曲) の曲頭のセットアップの小節数: 雛形の最初の行の `Trick::Setup` (0 は無し)。宣言の無い
/// ジャンル・型は 8 (docs/form_per_genre.md 21 章)
pub(super) fn setup_len(g: Genre, seed: u64) -> u32 {
    let p = plan_for(g.def(), seed, &Options::default());
    p.secs
        .iter()
        .find_map(|s| s.tpl)
        .and_then(|r| {
            r.tricks.iter().find_map(|t| match t {
                form::Trick::Setup(n) => Some(*n),
                _ => None,
            })
        })
        .unwrap_or(8)
}

/// 雛形の行の `plays` が、曲のどのドロップでも主旋律を抜く曲 (hard-techno の型 2。docs/genres/hard-techno.md 14 章)。
/// 主旋律はイントロ・アウトロの断片だけなので、主題の旋律を前提にする検査はこの曲を外す
pub(super) fn tpl_no_lead(g: Genre, seed: u64) -> bool {
    let p = plan_for(g.def(), seed, &Options::default());
    let drops: Vec<usize> = (0..p.secs.len())
        .filter(|&i| p.secs[i].part == Part::Drop)
        .collect();
    !drops.is_empty() && drops.iter().all(|&i| tpl_cuts(&p, i, form::Role::Lead))
}

/// 雛形の宣言に 4 小節の行があるジャンル (docs/form_per_genre.md 9 章)
pub(super) fn tpl_four(g: Genre) -> bool {
    g.def()
        .form_templates
        .iter()
        .flat_map(|t| t.secs)
        .any(|x| x.bars.iter().any(|b| b.0 == 4))
}

/// 雛形の宣言で `part` の行の小節数の候補の最大 (雛形の無いジャンル・その Part の行が無いジャンルは None)
pub(super) fn tpl_max_bars(g: Genre, part: Part) -> Option<u32> {
    g.def()
        .form_templates
        .iter()
        .flat_map(|t| t.secs)
        .filter(|x| x.part == part)
        .flat_map(|x| x.bars)
        .map(|b| b.0)
        .max()
}

/// 雛形の宣言で `part` の行の小節数の期待値 (雛形の重み × 行の小節数の重みの平均。行ごとに数える)
pub(super) fn tpl_mean_bars(g: Genre, part: Part) -> Option<f64> {
    let (mut sum, mut w) = (0.0, 0.0);
    for t in g.def().form_templates {
        for x in t.secs.iter().filter(|x| x.part == part) {
            let tw: f64 = x.bars.iter().map(|b| b.1).sum();
            sum += t.weight * x.bars.iter().map(|b| b.0 as f64 * b.1).sum::<f64>() / tw;
            w += t.weight;
        }
    }
    (w > 0.0).then_some(sum / w)
}

/// ドロップ (フェイクを除く) にベースのトラックを鳴らさず、低域をキックの長い尾だけで埋めるジャンル (euphoric。
/// docs/genres/euphoric.md 11 章)。「ドロップでベースが鳴る」を前提にする検査は、ドロップではキックをベースとして扱う。
/// ビルドにもベースを鳴らさない (低域はスネアロールとライザーに譲る。euphoric.md 12.5)
pub(super) const KICK_BASS: &[Genre] = &[Genre::Euphoric];

/// 本当のドロップ (`kind: drop`、フェイクドロップを除く) ごとに、主旋律 (lead) の音があるか (4/4 の曲)
pub(super) fn lead_drops(s: &crate::score::Score) -> Vec<bool> {
    let lead = stats::expand(s, "lead");
    s.sections
        .iter()
        .filter(|x| x.kind == crate::score::SectionKind::Drop)
        .map(|x| {
            let (a, e) = ((x.at - 1) as f64 * 4.0, (x.at + x.bars - 1) as f64 * 4.0);
            lead.iter().any(|v| v.beat >= a && v.beat < e)
        })
        .collect()
}

/// ドロップに主旋律 (lead) の無い曲で、ドロップのリフ (`stab_loop`) を主役として見るジャンル (peak-time の主題の無い曲。
/// 曲の 6〜7 割。docs/genres/peak-time.md 2 章。synthwave の器楽型のうちリフが主役の曲。docs/genres/synthwave.md 12.2)
pub(super) const RIFF_LEAD: &[Genre] = &[Genre::PeakTime, Genre::Synthwave];

/// [`RIFF_LEAD`] のジャンルで、ドロップに主旋律の無い曲 (リフが主役)
pub(super) fn riff_only(g: Genre, s: &crate::score::Score) -> bool {
    RIFF_LEAD.contains(&g) && !lead_drops(s).contains(&true)
}

/// 16 分で切った音 (future-bass のドロップ。clip 名の `_s16`。docs/genres/future-bass.md 28 章) を、後ろの休符へ 4 拍まで伸ばした譜面
/// (切る前とほぼ同じ長さになる)。
/// 音のつながり (経過音・ハモリの箇所) を、切った隙間に惑わされずに頭どうしの間隔で見るため。ほかの音とジャンルは変わらない
pub(super) fn uncut(mut s: crate::score::Score) -> crate::score::Score {
    use crate::score::Token;
    for (_, c) in s.clips.iter_mut().filter(|(k, _)| k.contains("_s16")) {
        let Some(seq) = &mut c.notes else { continue };
        for i in 1..seq.0.len() {
            let (a, b) = seq.0.split_at_mut(i);
            if let (Some(Token::Note { dur, .. }), Token::Rest { dur: rest }) =
                (a.last_mut(), &mut b[0])
            {
                let add = rest.min((4.0 - *dur).max(0.0));
                *dur += add;
                *rest -= add;
            }
        }
        seq.0
            .retain(|t| !matches!(t, Token::Rest { dur } if *dur <= 1e-9));
    }
    s
}

/// 旋律の検査が見る譜面: [`RIFF_LEAD`] のジャンルでドロップに主旋律の無い曲は、リフの配置を主旋律 (lead) に足す。
/// コンプレクストロの切り替え (electro-house 型 1。1 つのリフの音を音色のトラックへ振り分ける。docs/genres/electro-house.md 14 章) は
/// 1 本のリフ (`stab_loop`) に戻して見る (編曲の厚みに 3 本と数えない)
pub(super) fn melody_view(g: Genre, mut s: crate::score::Score) -> crate::score::Score {
    let switched: Vec<_> = s
        .tracks
        .iter()
        .filter(|t| super::genre::electro_house::SWITCHED.contains(&t.name.as_str()))
        .flat_map(|t| t.clips.iter().filter(|c| c.param.is_none()).cloned())
        .collect();
    if !switched.is_empty() {
        s.tracks
            .retain(|t| !super::genre::electro_house::SWITCHED.contains(&t.name.as_str()));
        if let Some(t) = s.tracks.iter_mut().find(|t| t.name == "stab_loop") {
            t.clips.extend(switched);
        }
    }
    if riff_only(g, &s) {
        let riff: Vec<_> = s
            .tracks
            .iter()
            .filter(|t| t.name == "stab_loop")
            .flat_map(|t| t.clips.iter().filter(|c| c.param.is_none()).cloned())
            .collect();
        if let Some(t) = s.tracks.iter_mut().find(|t| t.name == "lead") {
            t.clips.extend(riff);
        }
    }
    s
}

/// 主旋律の検査の seed: [`RIFF_LEAD`] のジャンルは、ドロップに主旋律のある曲が `seeds` の半分になるまで seed (1000 から) を足す
pub(super) fn riff_lead_seeds(g: Genre, mut seeds: Vec<u64>) -> Vec<u64> {
    if !RIFF_LEAD.contains(&g) {
        return seeds;
    }
    let lead = |x: u64| lead_drops(&generate(g, x, &Options::default())).contains(&true);
    let need = seeds.len().div_ceil(2);
    let mut have = seeds.iter().filter(|&&x| lead(x)).count();
    let mut next = 1000;
    while have < need {
        have += lead(next) as usize;
        seeds.push(next);
        next += 1;
    }
    seeds
}

/// [`ANTI_END`] のジャンルで、最後のドロップに主旋律が無い曲 (クライマックスなし・前半型)。「最後のドロップが最も厚く
/// 最も高い」を前提にする検査はこの曲を外す
pub(super) fn anti_end(g: Genre, s: &crate::score::Score) -> bool {
    ANTI_END.contains(&g) && lead_drops(s).last() == Some(&false)
}

/// ミックスの計測値 (帯域ごとのエネルギー比、L/R 相関、モノラル化での低下)
pub(super) struct Mix {
    pub(super) rms_db: f64,
    /// <120 / 120–500 / 500–2k / 2k–8k / >8k Hz の割合 (dB、全体比)
    pub(super) bands: [f64; 5],
    /// L/R の相関係数
    pub(super) corr: f64,
    /// (L+R)/2 の RMS とステレオ RMS の差 (dB、0 に近いほどモノラル互換)
    pub(super) mono_db: f64,
}

pub(super) const BAND_EDGES: [f32; 4] = [120.0, 500.0, 2000.0, 8000.0];

/// 2 段の Butterworth ローパス (24 dB/oct、48 kHz のモノ信号)
pub(super) fn lowpass(x: &[f32], fc: f32) -> Vec<f32> {
    let w = std::f32::consts::TAU * fc / 48_000.0;
    let (s, c) = w.sin_cos();
    let al = s / std::f32::consts::SQRT_2;
    let a0 = 1.0 + al;
    let (b0, b1, a1, a2) = (
        (1.0 - c) / 2.0 / a0,
        (1.0 - c) / a0,
        -2.0 * c / a0,
        (1.0 - al) / a0,
    );
    let mut y = x.to_vec();
    for _ in 0..2 {
        let (mut x1, mut x2, mut y1, mut y2) = (0f32, 0f32, 0f32, 0f32);
        for v in y.iter_mut() {
            let out = b0 * *v + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, *v, y1, out);
            *v = out;
        }
    }
    y
}

/// 2 段の Butterworth ローパス (24 dB/oct) を通したエネルギーの差で帯域ごとのエネルギーを近似する
pub(super) fn measure(pcm: &[f32]) -> Mix {
    let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
    let energy = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let total = energy(&mono).max(1e-12);
    let below: Vec<f64> = BAND_EDGES
        .iter()
        .map(|&f| energy(&lowpass(&mono, f)))
        .collect();
    let mut bands = [0.0; 5];
    let mut prev = 0.0;
    for (i, b) in below.iter().chain([total].iter()).enumerate() {
        bands[i] = 10.0 * ((b - prev).max(1e-12) / total).log10();
        prev = *b;
    }
    let (mut ll, mut rr, mut lr) = (0f64, 0f64, 0f64);
    for f in pcm.chunks(2) {
        let (l, r) = (f[0] as f64, f[1] as f64);
        (ll, rr, lr) = (ll + l * l, rr + r * r, lr + l * r);
    }
    let n = pcm.len() as f64;
    Mix {
        rms_db: 10.0 * (energy(pcm) / n).log10(),
        bands,
        corr: lr / (ll * rr).sqrt().max(1e-12),
        mono_db: 10.0 * (total / (n / 2.0) / (energy(pcm) / n)).log10(),
    }
}

/// 基数 2 の FFT (その場で。長さは 2 の冪)。窓を掛けたパワースペクトルの計測用
pub(super) fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let tau = std::f64::consts::TAU;
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        for st in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (-tau * k as f64 / len as f64).sin_cos();
                let (a, b) = (st + k, st + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

/// 1 トラックだけの短い譜面を描画する (master は素通し・音量 1)。`clip` は clips の 1 行 (`{ notes: ... }`)
pub(super) fn render_one(
    inst: &str,
    clip: &str,
    at: &str,
    follow: &str,
    bars: u32,
) -> crate::Rendered {
    let y = format!(
        r#"
title: t
genre: uplifting
bars: {bars}
tempo: [{{at: 1, bpm: 145}}]
key: [{{at: 1, root: A3, scale: minor}}]
chords: [{{at: 1, prog: "1"}}]
clips:
  c: {clip}
tracks:
  - name: p
    volume: 0.25
    inst: {inst}
    clips: [{{clip: c, at: "{at}", follow: {follow}}}]
master: {{volume: 1.0}}
"#
    );
    let s = Score::from_yaml(&y).unwrap_or_else(|e| panic!("{inst}: {e}"));
    crate::render(&s).unwrap()
}

/// 曲全体 (`generate(g, seed, 既定)` を `crate::render`) の指標。PCM は持たない (1 曲 4 分で約 90 MB)
pub(super) struct Song {
    pub(super) rms_db: f64,
    /// peak (dBFS)
    pub(super) peak_db: f64,
    /// NaN・無限大のサンプルの数
    pub(super) nan: usize,
    /// `measure` の `mono_db` と同じ値
    pub(super) mono_db: f64,
    /// `master_bands` (seed 1〜3 だけ。`master_highs` の曲)
    pub(super) bands: Option<([f64; 9], f64)>,
    /// `stereo_of` (seed 2 だけ。`stereo_width_and_mono` の曲)
    pub(super) stereo: Option<super::stereo::Stereo>,
}

type SongCell = std::sync::Arc<std::sync::OnceLock<std::sync::Arc<Song>>>;
static SONGS: std::sync::Mutex<Vec<((Genre, u64), SongCell)>> = std::sync::Mutex::new(vec![]);

/// 曲全体の指標を、プロセスの中で (ジャンル, seed) ごとに 1 回だけ描画して共有する (`*_loudness`・`master_highs`・
/// `stereo_width_and_mono`・`break_build_kick_fade`)。同じ曲を描画中なら終わるまで待つ。描画は `test_jobs` の枠の中で
/// するので、呼ぶ側は枠を取らずに (`test_jobs::spawn` ではなく `sc.spawn` で) 呼ぶこと (枠を持ったまま待つと詰まる)
pub(super) fn song(g: Genre, seed: u64) -> std::sync::Arc<Song> {
    let cell = {
        let mut v = SONGS.lock().unwrap_or_else(|e| e.into_inner());
        match v.iter().find(|x| x.0 == (g, seed)) {
            Some(x) => x.1.clone(),
            None => {
                v.push(((g, seed), SongCell::default()));
                v.last().unwrap().1.clone()
            }
        }
    };
    cell.get_or_init(|| {
        crate::test_jobs::with_slot(|| {
            let r = crate::render(&generate(g, seed, &Options::default())).unwrap();
            let pcm = &r.pcm;
            let energy = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
            let mono: Vec<f32> = pcm.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
            let n = pcm.len() as f64;
            std::sync::Arc::new(Song {
                rms_db: rms_db(pcm),
                peak_db: 20.0 * (pcm.iter().fold(0f32, |m, x| m.max(x.abs())) as f64).log10(),
                nan: pcm.iter().filter(|x| !x.is_finite()).count(),
                mono_db: 10.0 * (energy(&mono).max(1e-12) / (n / 2.0) / (energy(pcm) / n)).log10(),
                bands: (seed <= 3).then(|| super::sound::master_bands(pcm)),
                stereo: (seed == 2).then(|| super::stereo::stereo_of(&r)),
            })
        })
    })
    .clone()
}

/// `song` を並列に (結果は `jobs` の順)
pub(super) fn songs(jobs: &[(Genre, u64)]) -> Vec<std::sync::Arc<Song>> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = jobs
            .iter()
            .map(|&(g, seed)| sc.spawn(move || song(g, seed)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

/// 曲全体の RMS の下限 (dBFS)。セットアップを続く行に合わせ、導入・アウトロのドラムやベースを抜いたジャンル (`setup_follow`。
/// issue #5〜#9・#15) は静かな区間が長いので 1 dB 下げる (ドロップの音量は変えていない。`section_levels_report`)
pub(super) fn rms_floor(g: Genre) -> f64 {
    if g.def().setup_follow { -18.0 } else { -17.0 }
}

pub(super) fn rms_db(x: &[f32]) -> f64 {
    10.0 * (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64)
        .max(1e-20)
        .log10()
}

/// 1 曲の「暗さ・奇抜さ」の指標 (docs/metrics.md)。`mood_report` と `mood_limits` で使う
pub(super) struct Mood {
    pub(super) minor: bool,
    pub(super) bars: u32,
    pub(super) secs: f64,
    pub(super) cc: ChordColors,
    pub(super) sus_out: usize,
    pub(super) mods: usize,
    pub(super) method: Option<&'static str>,
    pub(super) m: MelodyStats,
    pub(super) nct: Nct,
    pub(super) clash: f64,
    pub(super) last_highest: bool,
    pub(super) form: String,
    pub(super) off_grid: usize,
    /// 展開の直前 (4 つ打ちのセクションの最後の小節) の数と、そのうちキックのリズムが変わる数
    pub(super) accents: (usize, usize),
}

pub(super) fn mood(g: Genre, seed: u64) -> Mood {
    let p = plan_for(g.def(), seed, &Options::default());
    let s = generate(g, seed, &Options::default());
    let acc: BTreeSet<u32> =
        s.tracks
            .iter()
            .find(|t| t.name == "kick")
            .map_or(BTreeSet::new(), |t| {
                t.clips
                    .iter()
                    .filter(|c| c.clip.starts_with("acc_"))
                    .map(|c| c.at.bar)
                    .collect()
            });
    let mut accents = (0, 0);
    for w in s.sections.windows(2) {
        let four = matches!(w[0].kind, SectionKind::Verse | SectionKind::Drop)
            && !w[0].name.starts_with("quiet");
        if four && w[1].kind != SectionKind::Outro {
            accents.0 += 1;
            accents.1 += acc.contains(&(w[0].at + w[0].bars - 1)) as usize;
        }
    }
    let form: Vec<String> = p
        .secs
        .iter()
        .map(|x| format!("{:?}{}", x.part, x.bars))
        .collect();
    Mood {
        minor: s.key[0].scale.semis(2) == 3,
        bars: s.bars,
        secs: s.bars as f64 * 240.0 / s.tempo[0].bpm,
        cc: chord_colors(&s),
        sus_out: sus_places(&s)[4],
        mods: s.key.len() - 1,
        method: p.mods.last().map(|m| m.method.label()),
        m: analyze(&s),
        nct: nct(&s),
        clash: clashes(&s).rate(),
        last_highest: climax(&s).last_highest,
        form: form.join(" "),
        off_grid: s
            .sections
            .iter()
            .filter(|x| ![8, 16, 32].contains(&x.bars))
            .count(),
        accents,
    }
}

pub(super) fn moods(n: u64) -> Vec<(Genre, Vec<Mood>)> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = heavy_genres()
            .iter()
            .map(|&g| {
                crate::test_jobs::spawn(sc, move || {
                    (g, (1..=n).map(|s| mood(g, s)).collect::<Vec<_>>())
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

pub(super) fn mood_sum(v: &[Mood], f: impl Fn(&Mood) -> f64) -> f64 {
    v.iter().map(f).sum()
}

pub(super) fn mood_avg(v: &[Mood], f: impl Fn(&Mood) -> f64) -> f64 {
    mood_sum(v, f) / v.len() as f64
}

/// 8 小節あたりの数
pub(super) fn per8(v: &[Mood], f: impl Fn(&Mood) -> usize) -> f64 {
    mood_sum(v, |x| f(x) as f64) * 8.0 / mood_sum(v, |x| x.bars as f64)
}

/// 全ジャンルを回すテスト (描画する `tests::render` と作曲だけの共通の検査) の対象のジャンル。環境変数
/// `IBGM_GENRES=j-core,euphoric` (登録簿の名前か別名、カンマ区切り) で絞る。未指定・空なら全部。知らない名前は落とす
/// (打ち間違いで全部を飛ばさないように)。ジャンルを合わせた数・割合の判定は、絞ったとき (`!all_heavy()`) は飛ばす
pub(super) fn heavy_genres() -> Vec<Genre> {
    let Some(v) = std::env::var("IBGM_GENRES")
        .ok()
        .filter(|v| !v.trim().is_empty())
    else {
        return GENRES.to_vec();
    };
    let want: Vec<Genre> = v
        .split(',')
        .map(|x| {
            x.trim()
                .parse()
                .unwrap_or_else(|e| panic!("IBGM_GENRES: {e}"))
        })
        .collect();
    GENRES.into_iter().filter(|g| want.contains(g)).collect()
}

/// `heavy_genres` が全ジャンル (ジャンルをまたぐ判定をしてよい)
pub(super) fn all_heavy() -> bool {
    heavy_genres().len() == GENRES.len()
}

/// `IBGM_GENRES` の外のジャンルなら「飛ばした」と出して true (ジャンル専用の描画のテストの頭で使う)
pub(super) fn skip_genre(g: Genre) -> bool {
    let skip = !heavy_genres().contains(&g);
    if skip {
        println!("{g:?}: IBGM_GENRES の外なので飛ばした");
    }
    skip
}

/// 共有の空間 (docs/node_graph.md 段 7) のバス (部屋・ホール・ディレイ) を、送っていたトラックのインサート (送る量 × 返りの音量 = mix、
/// 元の音は残す) に戻した譜面。リバーブ・ディレイは入力に対して線形なので、トラックごとの残響を足すとバスの出力と同じ
/// (バスのオートメーション (ギャップの尾) と返りのダッキング (`ShareDef::pump`・`bloom`) は外れる)。トラックの寄与・単体の音を残響込みで今までと同じ形で測るとき
pub(super) fn inline_space(s: &crate::score::Score) -> crate::score::Score {
    use crate::compose::internals::sound::space::{BLOOM, BLOOM_RET, ECHO, HALL, ROOM, SHIMMER};
    use crate::fx::FxSpec;
    let mut x = s.clone();
    let (shared, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut x.buses)
        .into_iter()
        .partition(|b| [ROOM, HALL, BLOOM, ECHO, SHIMMER].contains(&b.name.as_str()));
    x.buses = rest;
    for mut b in shared {
        // 返りのコンプはインサートで表せず外すので、隙間のための上乗せも外す (鳴っている間の実際の返りはこれより 0.5〜5 dB 小さい)
        if b.name == BLOOM {
            b.volume /= BLOOM_RET;
        }
        for snd in &b.sends {
            let Some(t) = x.tracks.iter_mut().find(|t| t.name == snd.track) else {
                continue;
            };
            for f in &b.fx {
                let mut f = f.clone();
                match &mut f {
                    FxSpec::Reverb(r) => (r.mix, r.dry) = (snd.amount * b.volume, 1.0),
                    FxSpec::Delay(d) => (d.mix, d.dry) = (snd.amount * b.volume, 1.0),
                    _ => continue,
                }
                let at = t.fx.len();
                t.fx.push(f);
                let send = format!("send.{}", b.name);
                for c in &mut t.clips {
                    if c.param.as_deref() == Some(send.as_str()) {
                        c.param = Some(format!("fx.{at}.mix"));
                        // 返りの音量を掛けた clip に
                        let name = format!("{}*{}", c.clip, b.volume);
                        let mut clip = x.clips[&c.clip].clone();
                        if let Some(e) = &mut clip.env {
                            for p in &mut e.0 {
                                p.1 *= b.volume;
                            }
                        }
                        x.clips.insert(name.clone(), clip);
                        c.clip = name;
                    }
                }
            }
        }
    }
    x
}

/// [`inline_space`] のトラック `name`
pub(super) fn with_space(s: &crate::score::Score, name: &str) -> Option<crate::score::Track> {
    inline_space(s).tracks.into_iter().find(|t| t.name == name)
}

/// スケール外の装飾音 (docs/melody_issues_plan.md M6-1。ユーザーの決定で、`ThemeDef::chroma` を入れたジャンルだけ許す): 8 分以下で、
/// すぐ続く次の音 (コードトーン) へ半音で解決する音
pub(super) fn chroma_ornament(s: &Score, g: Genre, o: &stats::OutNote) -> bool {
    if g.def().theme.chroma <= 0.0 {
        return false;
    }
    let ev = stats::expand(s, o.track);
    ev.iter()
        .position(|e| e.beat == o.beat && e.midi == o.midi)
        .is_some_and(|i| {
            let e = &ev[i];
            e.dur <= 0.5 + 1e-9
                && ev.get(i + 1).is_some_and(|q| {
                    (q.beat - (e.beat + e.dur)).abs() < 1e-6
                        && (q.midi - e.midi).abs() == 1
                        && q.mask >> q.midi.rem_euclid(12) & 1 == 1
                })
        })
}
