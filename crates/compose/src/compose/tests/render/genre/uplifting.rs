//! uplifting の曲全体の音量 (描画する)

use super::super::super::common::*;
use crate::compose::*;

/// アップリフティングの曲全体の音量 (docs/loudness_sweep.md): seed 1〜12 と 58・61・121 (小さかった曲) を描画し、RMS が -17〜-14 dBFS、
/// peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化 -1.5 dB 以内、NaN 無し。曲ごとのばらつきは 2 dB 以内
#[test]
fn uplifting_loudness() {
    loudness(Genre::Uplifting, (1..=12).chain([58, 61, 121]), LOUD);
}

/// `*_loudness` の基準。ジャンルごとに違うものだけ [`LOUD`] から変える
pub(super) struct Loud {
    /// 曲全体の RMS の下限 (dBFS。上限は -14)
    pub(super) rms_min: f64,
    /// peak の下限 (dBFS。seed ごと)
    pub(super) peak_min: fn(u64) -> f64,
    /// モノラル化での低下の下限 (dB)。`f64::MIN` のジャンルは見ていない
    pub(super) mono_min: f64,
    /// 曲ごとの RMS のばらつき (最大 − 最小) の上限 (dB)
    pub(super) spread: f64,
    /// マスターのリミッタに頼って潰さない (`Song::squash`): ドロップで音量を下げた分の 95 パーセンタイル (dB) と、3 dB より大きい
    /// 時間の割合 (%) の上限。外れたら `master_volume` か、山の突き出たトラックを下げる
    pub(super) squash: (f64, f64),
}

pub(super) const LOUD: Loud = Loud {
    rms_min: -17.0,
    peak_min: |_| -1.3,
    mono_min: -1.5,
    spread: 2.0,
    squash: (2.0, 2.0),
};

/// `*_loudness` の共通の形: `seeds` を描画して、RMS・peak・モノラル化・ばらつき・リミッタの潰し方が `lim` の中で NaN 無し。
/// (seed, RMS) を返す
pub(super) fn loudness(
    g: Genre,
    seeds: impl IntoIterator<Item = u64>,
    lim: Loud,
) -> Vec<(u64, f64)> {
    if skip_genre(g) {
        return vec![];
    }
    let jobs: Vec<(Genre, u64)> = seeds.into_iter().map(|s| (g, s)).collect();
    let mut bad = vec![];
    let mut res = vec![];
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for (&(_, seed), x) in jobs.iter().zip(songs(&jobs)) {
        let (rms, peak, mono) = (x.rms_db, x.peak_db, x.mono_db);
        let line = format!(
            "seed {seed}: RMS {rms:.2} / peak {peak:.2} dBFS / モノラル化 {mono:.2} dB / NaN {} / リミッタ 95 % {:.2} dB・3 dB 超 {:.1} %",
            x.nan, x.squash.0, x.squash.1
        );
        println!("{line}");
        (lo, hi) = (lo.min(rms), hi.max(rms));
        if !(lim.rms_min..=-14.0).contains(&rms)
            || peak < (lim.peak_min)(seed)
            || mono < lim.mono_min
            || x.nan > 0
            || x.squash.0 > lim.squash.0
            || x.squash.1 > lim.squash.1
        {
            bad.push(line);
        }
        res.push((seed, rms));
    }
    println!("ばらつき {:.2} dB", hi - lo);
    if hi - lo > lim.spread {
        bad.push(format!("ばらつき {:.2} dB", hi - lo));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    res
}
