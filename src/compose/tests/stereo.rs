//! ステレオの広がりの回帰テスト (docs/sound_design.md「ステレオの広がり」)

use super::common::*;
use crate::compose::*;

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

/// ステレオの広がりの回帰 (各ジャンル 1 曲): 広がり (Side / Mid) が一定以上、モノラルにしたときの RMS の低下が
/// 1.5 dB 以内、150 Hz 以下の L/R 相関 0.9 以上、L/R の RMS の差が曲全体で ±1 dB・セクション単位で ±2.5 dB 以内。
/// 主要パート (キック・ベース・リード) はモノラルで消えないよう中央 (パン 0、notepan / width / haas なし)
#[test]
fn stereo_width_and_mono() {
    use crate::fx::FxSpec;
    let mut bad = vec![];
    // 描画が重い (1 曲数秒〜十数秒) ので、ジャンルごとに並列に作曲・描画する。検査は下でジャンルの順に行う
    let songs: Vec<(Score, Stereo)> = std::thread::scope(|sc| {
        let hs = GENRES.map(|g| {
            sc.spawn(move || {
                let s = generate(g, 2, &Options::default());
                let x = stereo_of(&crate::render(&s).unwrap());
                (s, x)
            })
        });
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (g, (s, x)) in GENRES.into_iter().zip(songs) {
        let id = format!("{g:?}");
        for t in &s.tracks {
            let wide = t.fx.iter().any(|f| {
                matches!(
                    f,
                    FxSpec::Notepan(_) | FxSpec::Width(_) | FxSpec::Haas(_) | FxSpec::Autopan(_)
                )
            });
            if matches!(t.name.as_str(), "kick" | "bass" | "lead" | "tri") && (t.pan != 0.0 || wide)
            {
                bad.push(format!("{id}: {} が中央にない", t.name));
            }
        }
        // 改善前 (パンが控えめ) は dance 系 -12.4〜-7.0 dB、チップチューン -26 dB
        let min_sm = if g == Genre::Chiptune { -24.0 } else { -10.5 };
        if x.sm_db < min_sm {
            bad.push(format!("{id}: S/M {:.1} dB < {min_sm}", x.sm_db));
        }
        if x.mono_db < -1.5 {
            bad.push(format!("{id}: モノラル化 {:.2} dB", x.mono_db));
        }
        if x.corr[0] < 0.9 {
            bad.push(format!("{id}: 150 Hz 以下の相関 {:.3}", x.corr[0]));
        }
        if x.bal_db.abs() > 1.0 || x.bal_sec_db > 2.5 {
            bad.push(format!(
                "{id}: L−R {:+.2} dB、セクション最大 {:.2} dB ({})",
                x.bal_db, x.bal_sec_db, x.bal_sec
            ));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
