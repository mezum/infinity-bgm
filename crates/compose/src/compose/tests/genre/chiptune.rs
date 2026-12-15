//! chiptune 専用のテスト (tests/sound.rs から移した) と、共通のテストが読む基準 (`LIMITS`)

use super::super::common::*;
use super::Limits;
use crate::compose::*;

pub(super) const LIMITS: Limits = Limits {
    minor_max: 0.32,
    // キックのキレ: 変更なし (2A03 の三角波のキック)
    kick: Some((-10.2, -7.0, 240.0)),
    ..Limits::DEFAULT
};

/// チップチューンの制約 (docs/sound_design.md「チップチューン」): 音程のあるパートは 2A03 のチャンネル (パルス 2 本 + 三角波、
/// ユニゾン無し)、リバーブ・サイドチェインは使わない、リードのエコーはこもらせない、キックは DPCM 風 (7 bit 前後・サンプルホールド)
#[test]
fn chiptune_sound() {
    use crate::fx::FxSpec;
    use crate::synth::Wave;
    let mut bad = vec![];
    for seed in SEEDS.iter().copied().chain(100..105) {
        let s = generate(Genre::Chiptune, seed, &Options::default());
        for t in &s.tracks {
            for f in &t.fx {
                let side = f.source().is_some_and(|x| !x.is_empty());
                if matches!(f, FxSpec::Reverb(_)) || side {
                    bad.push(format!("{seed} {}: {f:?}", t.name));
                }
                if let FxSpec::Delay(d) = f
                    && (d.damp > 0.0 || d.pingpong)
                {
                    bad.push(format!("{seed} {}: エコー {d:?}", t.name));
                }
            }
            if let crate::score::Instrument::Synth(p) = &t.inst {
                let wave = if t.name == "tri" {
                    Wave::Tri4
                } else {
                    Wave::Pulse
                };
                if p.osc != wave || p.unison > 1 || p.osc2_level > 0.0 {
                    bad.push(format!("{seed} {}: {:?} × {}", t.name, p.osc, p.unison));
                }
                // 音量は 2A03 の 4 bit (16 段)。三角波は音量の制御が無いので掛けない
                let bits = if wave == Wave::Tri4 { 0 } else { 4 };
                if p.env_bits != bits {
                    bad.push(format!("{seed} {}: env_bits {}", t.name, p.env_bits));
                }
            }
        }
        let kick = s.tracks.iter().find(|t| t.name == "kick").unwrap();
        if !kick
            .fx
            .iter()
            .any(|f| matches!(f, FxSpec::Crush(c) if c.downsample >= 2.0 && c.bits <= 8.0))
        {
            bad.push(format!("{seed} キックが DPCM 風でない"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
