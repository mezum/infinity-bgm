//! オーケストラヒットに重ねるティンパニ (docs/sound_design.md「オケヒのティンパニ」)。
//! 使うジャンル: eurobeat・big-room・uplifting・euphoric (音量は各ジャンルの `ORCH_TIMP`)。ここを変えると使っているジャンルの曲が変わる。
//! 資料は Sound On Sound「Practical Percussion Synthesis: Timpani」: 胴はモード (1,1)・(2,1)・(3,1)・(4,1) の
//! 1 : 1.50 : 1.98 : 2.44、大きさ 5 : 4 : 3 : 1、減衰の長さの比 45 : 73 : 91 : 84、頭に倍音の揃わない短い成分

use super::fm::fm;
use crate::compose::sound::fx;
use crate::compose::{Draft, beat_of, stats};
use crate::fx::FxSpec;
use crate::score::{Clip, Curve, Instrument, NoteSeq, Pitch, Placement, Pos, Token, Track};

/// 足すトラック
pub const TRACK: &str = "orch_timp";

/// 音域の下の端 (G2 = 98 Hz)。ここから 1 オクターブに収める (実物の音域 D2〜A3 の中で、基音が 100 Hz より下の
/// キック・サブベースの帯域に入らず、胴の 3 本のモードが 98〜370 Hz に並ぶ)
pub const LOW: i32 = 43;

/// ティンパニ: 胴のモード 3 本 (いちばん弱い (4,1) は省く) と、打つ瞬間だけ (1,1) に掛ける比の揃わない変調 (マレットの打撃)
pub fn timpani() -> Instrument {
    // 実物の余韻は数秒だが、オケヒの 1 発 (残響は 0.75 拍で切る) に収まる長さまで縮める。減衰の比は資料のまま
    fm("algo: 7, voices: 3, feedback: 0.6, \
        op1_ratio: 2.76, op1_level: 0.6, op1_attack: 0.0005, op1_decay: 0.03, op1_sustain: 0, op1_release: 0.03, \
        op2_ratio: 1, op2_level: 1, op2_attack: 0.001, op2_decay: 0.4, op2_sustain: 0, op2_release: 0.2, \
        op3_ratio: 1.5, op3_level: 0.8, op3_attack: 0.001, op3_decay: 0.65, op3_sustain: 0, op3_release: 0.2, \
        op4_ratio: 1.98, op4_level: 0.6, op4_attack: 0.001, op4_decay: 0.8, op4_sustain: 0, op4_release: 0.2")
}

/// `orch` の打をティンパニのトラックに写す。`Hooks::finish` の最後に呼ぶ (トラックは末尾。ほかの音源の乱数の種を動かさない)。
/// 高さは打の和音のいちばん下の音 (ふつうは根音。主旋律とぶつかって抜いた打は残った音) を [`LOW`] から 1 オクターブに畳み、
/// 位置は芯と同じ (頭の打撃をそろえる)
pub fn add(s: &mut Draft, volume: f32) {
    let Some(orch) = s.tracks.iter().find(|t| t.name == "orch").cloned() else {
        return;
    };
    let mut clips = vec![];
    for pl in orch.clips.iter().filter(|p| p.param.is_none()) {
        let mut at = beat_of(pl.at);
        let notes = s.clips[&pl.clip].notes.clone();
        for tok in notes.iter().flat_map(|q| &q.0) {
            let dur = match tok {
                Token::Note { dur, .. } | Token::Rest { dur } => *dur,
                Token::Bar => continue,
            };
            if let Token::Note { pitches, vel, .. } = tok
                && let Some(Pitch::Degree { deg, acc, .. }) = pitches.first()
            {
                let name = format!("fx_timp_{deg}_{acc}_{dur:.3}_{}", vel.unwrap_or(100));
                s.clips.entry(name.clone()).or_insert_with(|| Clip {
                    pickup: 0.0,
                    notes: Some(NoteSeq(vec![Token::Note {
                        pitches: vec![Pitch::Degree {
                            deg: *deg,
                            acc: *acc,
                            oct: 0,
                        }],
                        dur,
                        vel: *vel,
                        tie: false,
                    }])),
                    env: None,
                    curve: Curve::Lin,
                });
                clips.push(Placement {
                    clip: name,
                    at: Pos {
                        bar: (at / 4.0) as u32 + 1,
                        beat: at % 4.0 + 1.0,
                    },
                    octave: 0,
                    ..pl.clone()
                });
            }
            at += dur;
        }
    }
    if clips.is_empty() {
        return;
    }
    s.tracks.push(Track {
        name: TRACK.into(),
        inst: timpani(),
        volume,
        pan: 0.0,
        fx: vec![fx!(Eq {
            hp: 80.0,
            lp: 5000.0
        })],
        clips,
    });
    // 高さはコード・キーが決まる譜面の上で数えて畳む
    let midi = stats::expand(s, TRACK);
    let t = s.tracks.last_mut().expect("足したばかりのトラック");
    for pl in &mut t.clips {
        let b = beat_of(pl.at);
        if let Some(e) = midi.iter().find(|e| (e.beat - b).abs() < 1e-6) {
            pl.octave = -(e.midi - LOW).div_euclid(12);
        }
    }
    // ギャップ (無音) の入力のオートメーションは写す
    let gaps = |p: &&Placement| p.param.as_deref() == Some("input");
    t.clips.extend(orch.clips.iter().filter(gaps).cloned());
}
