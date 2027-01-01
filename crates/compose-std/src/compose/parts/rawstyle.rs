//! rawstyle から上げた部品。使うジャンル: rawstyle・gabber・uk-hardcore (`hardclip`)

use crate::compose::sound::fx;
use crate::compose::{Builder, Part, Plan};
use crate::fx::FxSpec;
use ibgm_sdk::Value::{Bool, Num};

/// ドロップのキックの音程の型 (2 小節 × 4 拍。コードの根音からのスケールの段)。曲ごとに 1 つ
pub const PITCH_PATTERNS: &[[i32; 8]] = &[
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 2],
    [0, 0, 0, 2, 0, 0, -1, 0],
    [0, 0, 2, 0, 0, 0, 4, 2],
    [0, 0, 0, 0, 0, 0, 1, 2],
    [0, 2, 0, 0, 0, 2, 4, 0],
];

/// `{type: hardclip, …}` (段 2 のエフェクトプラグイン)
pub fn hardclip(drive: f32, ceiling: f32, bias: f32) -> FxSpec {
    FxSpec::plugin(
        "hardclip",
        &[
            ("drive", Num(drive)),
            ("ceiling", Num(ceiling)),
            ("bias", Num(bias)),
        ],
    )
}

/// 最後でない 16 小節のドロップで、主旋律の最高音が前半にあるとき、オクターブ上の重ね (`lead2`。共通の処理は後半に置く)
/// を前半へ移す (リフの主題は前半と後半が同じ型なので、最高音は前半に来る。山を最高音のブロックに揃える)
pub fn climax_layer(b: &mut Builder, p: &Plan) {
    let last = p.secs.iter().rfind(|x| x.part == Part::Drop).map(|x| x.at);
    for s in &p.secs {
        let (a, n, e) = (s.at, s.bars, s.end());
        let h = a + n / 2;
        if s.part != Part::Drop
            || n < 16
            || Some(a) == last
            || p.peaks.get(&a).is_none_or(|&c| c >= h)
        {
            continue;
        }
        let in_half = |bar: u32, from: u32, to: u32| bar >= from && bar < to;
        let lead: Vec<crate::score::Placement> = b
            .tracks
            .iter()
            .find(|t| t.name == "lead")
            .map(|t| {
                t.clips
                    .iter()
                    .filter(|c| {
                        c.param.is_none()
                            && in_half(c.at.bar, a, h)
                            && !crate::compose::stats::is_harm(&c.clip)
                            && !crate::compose::stats::is_under(&c.clip)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let copies: Vec<crate::score::Placement> = lead
            .into_iter()
            .filter_map(|mut c| {
                let len = (b.clips[&c.clip].body_len() / 4.0).round() as u32;
                if len == 0 {
                    return None;
                }
                // 後半へまたぐ繰り返しは前半の分だけ
                c.loops = c.loops.min((h - c.at.bar) / len);
                c.octave += 1;
                (c.loops > 0).then_some(c)
            })
            .collect();
        let Some(t) = b.tracks.iter_mut().find(|t| t.name == "lead2") else {
            continue;
        };
        t.clips
            .retain(|c| c.param.is_some() || !in_half(c.at.bar, h, e));
        t.clips.extend(copies);
        t.clips.sort_by(|x, y| {
            (x.at.bar, x.at.beat)
                .partial_cmp(&(y.at.bar, y.at.beat))
                .unwrap()
        });
    }
}

/// `hardclip` の 4 倍オーバーサンプリング版 (`oversample: true`。強い歪みの折り返しを抑える)。hardstyle 系 (euphoric・rawstyle) の
/// キックと FM のスクリーチが使う (ほかの段は付けても外しても折り返しが変わらなかった。docs/sound_baseline.md「発振器の折り返し」)
pub fn hardclip_os(drive: f32, ceiling: f32, bias: f32) -> FxSpec {
    FxSpec::plugin(
        "hardclip",
        &[
            ("drive", Num(drive)),
            ("ceiling", Num(ceiling)),
            ("bias", Num(bias)),
            ("oversample", Bool(true)),
        ],
    )
}

/// ハードコアのキックの追加の 1 段 (EQ → 歪み → EQ。docs/genres/gabber.md 18 章): 低域を引き 700 Hz を持ち上げてから潰すので、
/// 歪みが中域に付き、後ろの EQ で戻した低域の芯は太ったままになる。`low`・`mid` は後ろの EQ の 150 Hz 以下と山 (dB)、`freq` は山の位置 (Hz)
pub fn grind_kick(low: f32, mid: f32, freq: f32) -> [FxSpec; 3] {
    grind(
        (-9.0, 9.0, 700.0),
        4.0,
        fx!(Eq {
            low: low,
            mid2: mid,
            mid2_freq: freq,
            mid2_q: 0.7
        }),
    )
}

/// ハードコアのベースの追加の 1 段 ([`grind_kick`] と同じ形)。太る 300 Hz を後ろの EQ で引く
pub fn grind_bass(low: f32, mid: f32, freq: f32) -> [FxSpec; 3] {
    grind(
        (-6.0, 6.0, 900.0),
        3.0,
        fx!(Eq {
            low: low,
            mid: -4.0,
            mid_freq: 300.0,
            mid2: mid,
            mid2_freq: freq,
            mid2_q: 0.7
        }),
    )
}

/// 前の EQ (150 Hz 以下 dB, 山 dB, 山 Hz) → ハードクリップ → 後ろの EQ
fn grind((low, mid, mid_freq): (f32, f32, f32), drive: f32, back: FxSpec) -> [FxSpec; 3] {
    let front = fx!(Eq {
        low: low,
        mid: mid,
        mid_freq: mid_freq,
        mid_q: 0.7
    });
    [front, hardclip_os(drive, 0.5, 0.05), back]
}

/// hardstyle 系のベースの系統 1 つ: (プリセット, 音量の倍率, 歪み (hardclip) の drive, 歪みの後のローパス Hz)。
/// 音量の倍率は同じフレーズのソロの RMS を `hs_rev_bass` に揃える値 (検査 `hs_bass_families`)
pub struct HsBass {
    pub preset: crate::synth::Preset,
    pub gain: f32,
    pub drive: f32,
    pub lp: f32,
}

/// hardstyle 系 (euphoric・rawstyle) のベースの系統 (曲ごとに 1 つ、専用の乱数 `hs-bass`。docs/genres/euphoric.md 15 章):
/// リバースベース・キックと繋がるミッドベース・強く歪ませるダーティなベース・裏拍のハードベース・サブ・ステップのベース
pub const HS_BASSES: [HsBass; 6] = {
    use crate::synth::Preset::*;
    [
        HsBass {
            preset: HsRevBass,
            gain: 1.0,
            drive: 3.0,
            lp: 4000.0,
        },
        HsBass {
            preset: HsMidBass,
            gain: 1.05,
            drive: 4.0,
            lp: 3000.0,
        },
        HsBass {
            preset: HsDirtyBass,
            gain: 0.82,
            drive: 8.0,
            lp: 2500.0,
        },
        HsBass {
            preset: HsOffBass,
            gain: 1.15,
            drive: 2.5,
            lp: 4000.0,
        },
        HsBass {
            preset: HsSubBass,
            gain: 1.13,
            drive: 1.5,
            lp: 600.0,
        },
        HsBass {
            preset: HsStepBass,
            gain: 0.94,
            drive: 3.0,
            lp: 3500.0,
        },
    ]
};

/// hardstyle 系のベースのトラック `bass` を曲の系統 ([`HS_BASSES`]) で作る。`vol` はリバースベースの音量、`cut` は
/// リバースベースのカットオフ (Hz。ほかの系統は同じ比で動かす)、`attack` はリバースベースの膨らむ長さ (秒)、
/// `hp` はローカット (Hz)、`drive` は歪みの倍率 (ジャンルの荒さ)。低域はモノ (どの系統も広がり 0)。選んだ系統の番号を返す。
/// 歪みの 4 倍は付けても外しても折り返しが変わらなかったので付けない。サブの系統だけシンセを内側 4 倍で回す
/// (発振器の折り返しが A4 で 30 dB 減る。docs/sound_baseline.md「発振器の折り返し」)
#[allow(clippy::too_many_arguments)]
pub fn hs_bass(
    b: &mut Builder,
    p: &Plan,
    vol: f32,
    cut: f32,
    attack: f32,
    hp: f32,
    drive: f32,
) -> usize {
    use crate::compose::sound::{sidechain, step, synth};
    use crate::synth::Preset;
    let i = crate::compose::Rng::new(p.seed, "hs-bass").below(HS_BASSES.len());
    let x = crate::compose::sound::timbre("bass", &HS_BASSES, i, |x| x.gain);
    let inst = synth(Some(x.preset), |s| {
        s.filter.cutoff = (s.filter.cutoff * cut / 600.0).round();
        if x.preset == Preset::HsRevBass {
            s.attack = attack;
        }
        s.oversample = x.preset == Preset::HsSubBass;
        if x.preset == Preset::HsStepBass {
            step::apply(
                s,
                &mut crate::compose::Rng::new(p.seed, "step:bass"),
                1.5,
                0.1,
            );
        }
    });
    b.track(
        "bass",
        inst,
        vol * x.gain,
        0.0,
        vec![
            fx!(Eq {
                hp: hp,
                mid: -2.0,
                mid_freq: 300.0
            }),
            hardclip(x.drive * drive, 0.6, 0.0),
            fx!(Eq { lp: x.lp }),
            sidechain(3.0, 8.0, 1.0, 60.0),
        ],
        (crate::score::Follow::Root, -2),
    );
    i
}
