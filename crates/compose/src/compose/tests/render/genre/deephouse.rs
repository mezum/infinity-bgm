//! deephouse の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// ディープハウスの曲全体の音量 (docs/sound_design.md「ディープハウス」): ベースの種類 (サブ寄り / テックハウスの
/// ローリング) を混ぜた 10 曲を描画し、RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)。
/// 曲ごとのばらつき (最大 − 最小) は 1.5 dB 以内、ベースの種類による平均の差は 0.5 dB 以内 (`deephouse::master_trim`)
#[test]
fn deephouse_loudness() {
    if skip_genre(Genre::DeepHouse) {
        return;
    }
    let res = loudness(
        Genre::DeepHouse,
        SEEDS.iter().copied().chain([4, 6, 10, 12, 17]),
        Loud {
            mono_min: f64::MIN,
            spread: 1.5,
            ..LOUD
        },
    );
    let mean = |on: bool| {
        let v: Vec<f64> = res
            .iter()
            .filter(|x| {
                let p = plan_for(Genre::DeepHouse.def(), x.0, &Options::default());
                (p.kit.bass == "bass_tech") == on
            })
            .map(|x| x.1)
            .collect();
        assert!(!v.is_empty(), "テック {on} の曲が無い");
        v.iter().sum::<f64>() / v.len() as f64
    };
    let d = mean(true) - mean(false);
    println!("ベースの種類による平均の差 {d:+.2} dB");
    assert!(d.abs() <= 0.5, "ベースの種類で {d:+.2} dB");
}
