//! piano-house の曲全体の音量 (描画する)

use super::super::super::common::*;
use super::super::super::song::{loudness as loudness_of, render_until};
use super::uplifting::{LOUD, Loud, loudness};
use crate::compose::*;

/// ピアノハウスの曲全体の音量 (docs/loudness_sweep.md): サブベースの有無・パッドの音色 (PWM / 暖かい) を混ぜた曲を描画し、
/// RMS が -17〜-14 dBFS、peak がリミッタの天井 (-1 dBFS) に届く (-1.3 dBFS 以上)、モノラル化の低下が 1.5 dB 以内。
/// 曲ごとのばらつき (最大 − 最小) は 1.5 dB 以内。seed 114 (PWM のパッドでモノラル化 -1.76 dB)・119・126・64 (RMS -17.3〜-17.5)
/// は直す前に外れた曲
#[test]
fn pianohouse_loudness() {
    loudness(
        Genre::PianoHouse,
        SEEDS.iter().copied().chain([64, 114, 119, 126]),
        Loud {
            spread: 1.5,
            ..LOUD
        },
    );
}

/// ピアノ・ブレイクが、最初のドロップより 1.5 dB 以上小さく聞こえる (docs/genres/piano-house.md 19 章)。
/// seed 11 は主旋律の替えが伸びるオルガンで、直す前はブレイクの方が 1.2 dB 大きかった曲 (20 曲で一番外れていた)
#[test]
fn pianohouse_breaks() {
    if skip_genre(Genre::PianoHouse) {
        return;
    }
    let s = generate(Genre::PianoHouse, 11, &Options::default());
    let sec = |k| s.sections.iter().find(|x| x.kind == k).unwrap();
    let (brk, drop) = (
        sec(crate::score::SectionKind::Break),
        sec(crate::score::SectionKind::Drop),
    );
    let pcm = render_until(&s, drop.at + drop.bars - 1);
    let bars = crate::render::Renderer::new(&s)
        .unwrap()
        .meta()
        .bars
        .clone();
    let of = |x: &crate::score::Section| {
        let at = |bar: u32| 2 * bars[bar as usize - 1] as usize;
        loudness_of(&pcm[at(x.at)..at(x.at + x.bars)])
    };
    let d = of(brk) - of(drop);
    println!("ブレイク − 最初のドロップ {d:+.1} dB");
    assert!(d < -1.5, "{d:+.1} dB");
}
