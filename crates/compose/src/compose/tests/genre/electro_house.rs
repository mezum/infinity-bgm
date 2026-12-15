//! electro-house 専用のテストと、共通のテストが読む基準 (`LIMITS`)

use super::super::sound::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    // 暗いジャンルの例外 (peaktime と同じ): 短調系 (短調・フリギア・ドリア) が 9 割、長調系はミクソリディアの 1 割
    minor_max: 0.95,
    ..Limits::DEFAULT
};

/// エレクトロハウスの形と音 (20 曲、docs/genres/electro-house.md): 126〜130 BPM、2:00〜5:00。主旋律のトラック `lead` は
/// ダーティなミッドベース (`dirty_mid_bass` を drive → hardclip)。ドロップにパッドを置かない。ミッドベースの単体の音は 300 Hz〜2 kHz に重心 (ミッドベースの帯域)
#[test]
fn electro_house_shape() {
    use crate::score::SectionKind as K;
    let mut bad = vec![];
    for seed in 1..=20 {
        let s = generate(Genre::ElectroHouse, seed, &Options::default());
        let bpm = s.tempo[0].bpm;
        if !(126.0..=130.0).contains(&bpm) {
            bad.push(format!("{seed}: {bpm} BPM"));
        }
        let sec = s.bars as f64 * 240.0 / bpm;
        if !(120.0..=300.0).contains(&sec) {
            bad.push(format!("{seed}: {sec:.0} 秒"));
        }
        let lead = s.tracks.iter().find(|t| t.name == "lead").unwrap();
        if synth_name(&s, "lead").as_deref() != Some("DirtyMidBass")
            || !lead.fx.iter().any(|f| f.name() == "hardclip")
            || !lead.fx.iter().any(|f| f.name() == "drive")
        {
            bad.push(format!("{seed}: lead がミッドベースでない"));
        }
        let lo = lead
            .clips
            .iter()
            .find(|c| c.param.is_none())
            .map_or(0, |c| c.octave);
        let pad = s.tracks.iter().find(|t| t.name == "pad").unwrap();
        for d in s.sections.iter().filter(|x| x.kind == K::Drop) {
            if pad
                .clips
                .iter()
                .any(|c| c.param.is_none() && c.at.bar == d.at)
            {
                bad.push(format!("{seed}: ドロップ {} にパッド", d.at));
            }
        }
        if seed == 1 {
            let h = hit_feats(
                &solo_pcm(&s, "lead", "1:8 1 8 1 . 1 8 1 | .:1", Follow::None, lo).unwrap(),
            );
            println!("ミッドベース {h:?}");
            if !(300.0..=2000.0).contains(&h.centroid) {
                bad.push(format!("ミッドベースの重心 {:.0} Hz", h.centroid));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
