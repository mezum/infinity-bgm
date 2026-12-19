//! フィルタのループ (docs/new_genres.md N5 #8): 合成のループ (コードのチョップ・ストリングス・ギター・ベース) の
//! 複数のトラックに、同じローパスの掃引を書く。譜面にバス (複数トラックを 1 本のチェーンに通す) が無いので、
//! トラックごとにチェーンの頭のフィルタ ([`lowpass`]) を置き、同じオートメーションを並べて「ループ全体のフィルタ」にする。
//! french house で作った共通の部品 (future house のブレイク・nudisco が借りられる)。
//!
//! - 使い方: `Hooks::tracks` でループのトラックのチェーンの頭に [`lowpass`] を置き、編曲の後 (`Hooks::mixed`) に
//!   [`apply`] でセクションごとの掃引を書く。カットオフの形 (セクション → 頭と終わりの Hz) は呼ぶ側が渡す
//! - 乱数は使わない (既存の系列を引かない)。呼ばないジャンルの曲は変わらない

use crate::compose::{Builder, Plan, Sec};
use crate::fx::FxSpec;
use crate::synth::FilterMode;

/// オートメーションの対象 (チェーンの最初の `filter` のカットオフ)
pub const PARAM: &str = "fx.filter.cutoff";

/// ループのトラックのチェーンの頭に置くローパス (開き切った値と、少し鳴く程度のレゾナンス)
pub fn lowpass(open: f32, reso: f32) -> FxSpec {
    FxSpec::Filter(crate::fx::FilterFx {
        mode: FilterMode::Lp,
        cutoff: open,
        reso,
        ..Default::default()
    })
}

/// `tracks` の (トラック名, カットオフの下限 Hz) のそれぞれに、セクションごとに `curve` の (頭, 終わり) Hz の掃引を書く
/// (同じ値なら固定)。下限はベースなど低域の役のトラックが消えないため。曲に無いトラックは飛ばす
pub fn apply(
    b: &mut Builder,
    p: &Plan,
    tracks: &[(&str, f32)],
    curve: impl Fn(&Sec) -> (f32, f32),
) {
    for s in &p.secs {
        let (from, to) = curve(s);
        for &(t, floor) in tracks {
            if !b.has(t) {
                continue;
            }
            let (f, e) = (from.max(floor), to.max(floor));
            if f == e {
                b.hold(t, PARAM, s.at, f);
            } else {
                b.sweep(t, PARAM, s.at, s.bars, f, e);
            }
        }
    }
}
