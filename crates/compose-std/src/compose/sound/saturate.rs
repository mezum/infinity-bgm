//! ベースと主旋律のアナログ風の歪み (docs/sound_design.md「ベースと主旋律のアナログ風の歪み」)。エフェクトは `saturate`。
//!
//! 譜面にした後 (`Hooks::finish`) に呼ぶ。乱数は使わず、ほかのトラックは変えない。歪ませて変わった大きさは `trim`・[`LEAD_TRIM`] で戻す
//! (値は `saturate_report` のラウドネスの差)

use super::bass_len::scale_volume;
use crate::fx::FxSpec;
use crate::score::{Bus, Draft, Send};
use ibgm_sdk::Value::{Num, Text};

/// ベースの並列の歪みのバス
pub const BASS_BUS: &str = "bass_sat";

/// 主旋律の歪みで下がる大きさを戻す倍率
pub const LEAD_TRIM: f32 = 1.62;

/// 並列の歪みの、この周波数より下は足さない (サブは元の音のまま)
const LOW_CUT: f32 = 150.0;

fn saturate(mode: &str, drive: f32, mix: f32) -> FxSpec {
    let items = [
        ("mode", Text(mode.into())),
        ("drive", Num(drive)),
        ("mix", Num(mix)),
        // 低域の山は足さない
        ("bump", Num(0.0)),
    ];
    FxSpec::plugin("saturate", &items)
}

/// ベースに、チューブ風に歪ませた写しを [`BASS_BUS`] で並べて足す (元の音は変えない)。写しは全帯域を歪ませてから
/// [`LOW_CUT`] より下を切るので、サブの基音から出た倍音だけが中域に乗る。`drive` は fader の後の大きさに対する値。
/// トラックにフィルタ (ループのローパス) があれば、同じ動きのフィルタを歪みの後にも掛ける (閉じた所で倍音が漏れない)
pub fn bass(s: &mut Draft, drive: f32, trim: f32) {
    let Some(t) = s.tracks.iter_mut().find(|t| t.name == "bass") else {
        return;
    };
    scale_volume(t, &mut s.clips, trim, "_sat");
    let mut fx = vec![saturate("tube", drive, 1.0), super::hp(LOW_CUT)];
    let filter = t.fx.iter().find(|f| matches!(f, FxSpec::Filter(_)));
    fx.extend(filter.cloned());
    let clips = t.clips.iter().filter(|c| {
        c.param
            .as_deref()
            .is_some_and(|p| p.starts_with("fx.filter."))
    });
    s.buses.push(Bus {
        name: BASS_BUS.into(),
        volume: 1.0,
        pan: 0.0,
        fx,
        from: vec![],
        sends: vec![Send {
            track: "bass".into(),
            amount: 1.0,
        }],
        clips: clips.cloned().collect(),
    });
}

/// 主旋律 (`lead`) の EQ の直後にテープ風の軽い歪みを混ぜ、大きさを [`LEAD_TRIM`] で戻す
pub fn lead(s: &mut Draft) {
    let Some(t) = s.tracks.iter_mut().find(|t| t.name == "lead") else {
        return;
    };
    let eq = t.fx.iter().position(|f| matches!(f, FxSpec::Eq(_)));
    t.fx.insert(eq.map_or(0, |i| i + 1), saturate("tape", 6.0, 0.6));
    scale_volume(t, &mut s.clips, LEAD_TRIM, "_sat");
}
