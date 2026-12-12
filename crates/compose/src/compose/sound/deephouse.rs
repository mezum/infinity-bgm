//! ディープハウスの音色とメロディの語法 (docs/genres.md「ディープハウス」、docs/sound_design.md「ディープハウス」)。
//!
//! テクノ (techno.rs) と同じ形: 音程のあるパート (ベース・パッド・スタブ・鍵盤のリード・重ね・ロングトーン) は
//! ここで全部作る (ジャンル間で音源を共有しない)。ドラム・変わり目の FX は sound.rs の共通の作り方にキット
//! `deep` を当てる。スウィングは sound.rs の `groove` (ジャンルの表) で、ハット・シェイカー・パーカッション・
//! ベース・スタブに掛ける。

use super::{duck, sidechain};
use crate::compose::melody::{Contour, Figure, Op::*, Style};
use crate::compose::{Builder, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::{Chord, Follow, Instrument};
use crate::synth::{Preset, SynthParams};

/// 鍵盤の短いフレーズ: 音数は少なめで、拍の裏から入る長めの音 (レイドバック)
pub(crate) static DEEP: Style = Style {
    cells: &[
        "x---..x---x-----",
        "..x---x-..x-----",
        "x--x---x--------",
        "x-----x-..x-x---",
        "..x--x----x-----",
        "x--x--x---x-----",
        "..x-..x-x-------",
    ],
    tails: &["x--x--x---------", "..x---x---------", "x-----x---------"],
    ends: &[],
    notes: (3, 6),
    strong: &[0, 8],
    max_leap: 5,
    lo: -2,
    hi: 5,
    p_app: 0.05,
    p_skip: 0.2,
    p_repeat: 0.15,
    max_run: 2,
    mutate: 0.5,
    bars: 2,
    pickup: 0.6,
    pickup_unit: 2,
    pickup_lens: &[(2, 0.4), (4, 0.4), (6, 0.2)],
    pickup_mid: 0.0,
    contours: &[Contour::Wave, Contour::Arch, Contour::Wave],
    climax: (0.5, 0.85),
    forms: &[
        &[Same, Same, Same, Tail],
        &[Same, Tail, Same, Keep],
        &[Same, Seq, Same, Tail],
    ],
    figures: &[
        (Figure::Line, 0.45),
        (Figure::Repeat, 0.25),
        (Figure::Arp, 0.2),
        (Figure::Pedal, 0.1),
    ],
    p_oct: 0.05,
    motions: crate::compose::melody::DEEP_MOTIONS,
    motion: crate::compose::melody::Motion::Chord,
};

fn synth(preset: Preset, f: impl FnOnce(&mut SynthParams)) -> Instrument {
    let mut s = Preset::base(Some(preset));
    s.preset = Some(preset);
    f(&mut s);
    Instrument::Synth(s)
}

fn delay(time: f32, feedback: f32, mix: f32, lowcut: f32) -> FxSpec {
    fx!(Delay {
        time: time,
        feedback: feedback,
        mix: mix,
        lowcut: lowcut
    })
}

/// 和音の 9 度 (根音の 1 つ上のスケールの音) が根音の半音上 (短 9 度) にならないか
fn ninth_ok(p: &Plan, chord: &str) -> bool {
    chord.split_whitespace().all(|c| {
        let rc = Chord::parse(c).unwrap().resolve(p.scale);
        p.scale.semis(rc.root_step + 1) - p.scale.semis(rc.root_step) != 1
    })
}

/// 9 度を積んだスタブ (名前が `prefix` で始まる clip。ディープハウスは `dstab_*`、ニューディスコは `nd9_*`) の配置のうち、
/// 鳴る小節に短 9 度になる和音 (長調の iii・短調の v や V など) を含むものを 4 和音の版 (`<名前>7`) に差し替える。
/// 編曲の後に呼ぶ (乱数は使わない)
pub(crate) fn safe_ninths(b: &mut Builder, p: &Plan, prefix: &str) {
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == "chords") else {
        return;
    };
    for pl in t.clips.iter_mut().filter(|c| c.param.is_none()) {
        if !pl.clip.starts_with(prefix) || pl.clip.ends_with('7') {
            continue;
        }
        let bars = (pl.at.bar..pl.at.bar + pl.loops.max(1)).map(|bar| bar as usize - 1);
        if bars
            .filter_map(|i| p.chords.get(i))
            .any(|c| !ninth_ok(p, c))
        {
            pl.clip = format!("{}7", pl.clip);
        }
    }
}

/// マスター音量の補正 (倍率)。サブ寄りのベースはキックの間を長い音で埋めるので、テックハウスのローリング
/// (短い音・キックと同じ拍) の曲より RMS が 0.7 dB ほど大きい (リミッタの手前の音量はほぼ同じ)。ローリングの曲を
/// その分上げて揃える
pub(crate) fn master_trim(p: &Plan) -> f32 {
    if p.kit.bass == "bass_tech" { 1.08 } else { 1.0 }
}

/// 追加の音色の音量の倍率 (`new_preset_report` の同じフレーズのソロの RMS で元の音色に揃える)
pub(crate) const STRING_PAD_GAIN: f32 = 0.79;
pub(crate) const CHORD_STAB_GAIN: f32 = 1.88;

/// ディープハウスの音程のあるパートのトラック
pub(super) fn tracks(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "deephouse-sound");
    let lo = p.lead_oct;
    let beat_ms = 60_000.0 / crate::compose::SOUND_BPM as f32;

    // ベース: テックハウスのローリング (bass_tech) は saw の短いベース、それ以外は丸いサブ寄りのベース (キックの間)
    let (inst, vol, fx) = if p.kit.bass == "bass_tech" {
        let cut = (280.0 + 60.0 * rng.f()).round() as f32;
        (
            synth(Preset::DeepRollBass, |s| s.filter.cutoff = cut),
            0.37,
            vec![
                fx!(Drive {
                    amount: 1.5,
                    mix: 0.2
                }),
                fx!(Eq {
                    hp: 35.0,
                    mid: -3.0,
                    mid_freq: 300.0
                }),
                // キックと同じ拍に音があるので深め
                sidechain(10.0, 8.0, 1.0, (0.35 * beat_ms).round()),
            ],
        )
    } else {
        (
            synth(Preset::DeepSubBass, |_| {}),
            0.34,
            vec![
                fx!(Eq {
                    hp: 32.0,
                    lp: 2500.0,
                    mid: -2.0,
                    mid_freq: 300.0
                }),
                sidechain(6.0, 8.0, 1.0, (0.25 * beat_ms).round()),
            ],
        )
    };
    b.track("bass", inst, vol, 0.0, fx, (Follow::Root, -2));

    // パッド: 暗いローパス (セクションで少し開く) を 16 拍の LFO で揺らし、キックで軽くうねらせる。
    // 音色は deep_pad かストリングマシン風 (専用の乱数。倍率はソロの RMS を揃える音量)
    let (pad_p, pad_g) = *Rng::new(p.seed, "preset:deephouse").pick(&[
        (Preset::DeepPad, 1.0),
        (Preset::DeepStringPad, STRING_PAD_GAIN),
    ]);
    b.track(
        "pad",
        synth(pad_p, |s| {
            s.filter.lfo_period = *rng.pick(&[16.0, 16.0, 8.0]);
        }),
        0.13 * pad_g,
        0.0,
        vec![
            fx!(Eq {
                hp: 180.0,
                low: -3.0,
                low_freq: 250.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.3,
                phase: 0.5
            }),
            fx!(Reverb {
                size: 0.7,
                mix: 0.28,
                predelay: 30.0,
                lowcut: 200.0,
                highcut: 6000.0
            }),
            duck("kick", 0.4, 0.9),
            fx!(Width { amount: 1.3 }),
        ],
        (Follow::ChordNear, 0),
    );

    // 高域のパッド (ブレイク・落ちサビ・ドロップの山の 8 小節に重ねる): 同じ音色を 1 オクターブ上で明るく薄く。
    // リバーブの本数を増やさないよう、コーラスと幅で広げる
    b.track(
        "pad2",
        synth(Preset::DeepPad, |s| {
            (s.filter.cutoff, s.filter.lfo_depth) = (2400.0, 0.3);
        }),
        0.07,
        0.1,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            fx!(Chorus {
                sync: 8.0,
                mix: 0.3,
                phase: 0.5
            }),
            duck("kick", 0.3, 0.9),
            fx!(Width { amount: 1.6 }),
        ],
        (Follow::ChordNear, 1),
    );

    // スタブ: m9 / maj9 のオルガン寄りのヒットを付点 8 分のディレイで飛ばす (リバーブは使わない。空間はディレイで)
    let stab_cut = (950.0 + 300.0 * rng.f()).round() as f32;
    // (またはコードメモリー風の saw のスタブ。候補の乱数は役割ごとの専用の系列。曲ごとのカットオフは deep_stab の
    // 1.1 kHz 比で)
    let (stab_p, stab_g) = *Rng::new(p.seed, "preset:deephouse:chords").pick(&[
        (Preset::DeepStab, 1.0),
        (Preset::DeepStab, 1.0),
        (Preset::DeepChordStab, CHORD_STAB_GAIN),
    ]);
    b.track(
        "chords",
        synth(stab_p, |s| {
            s.filter.cutoff = (s.filter.cutoff * stab_cut / 1100.0).round()
        }),
        0.15 * stab_g,
        -0.15,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: -2.0,
                mid2_freq: 3500.0
            }),
            sidechain(5.0, 4.0, 2.0, 150.0),
            delay(0.75, 0.4, 0.25, 400.0),
        ],
        (Follow::Chord, 0),
    );

    // リード: 曲ごとにエレピ (左右に揺れるトレモロ) / オルガンのスタブの単音
    let hall = |mix: f32| {
        fx!(Reverb {
            size: 0.66,
            mix: mix,
            predelay: 20.0,
            lowcut: 250.0,
            highcut: 7000.0
        })
    };
    let organ = rng.chance(0.3);
    let (inst, vol) = if organ {
        (
            synth(Preset::DeepStab, |s| {
                s.voices = 6;
                (s.decay, s.sustain, s.release) = (0.6, 0.45, 0.15);
                s.filter.cutoff = 1800.0;
            }),
            0.26,
        )
    } else {
        (synth(Preset::DeepKeys, |_| {}), 0.3)
    };
    b.track(
        "lead",
        inst,
        vol,
        0.0,
        vec![
            fx!(Eq {
                hp: 200.0,
                mid2: 2.0,
                mid2_freq: 2500.0
            }),
            fx!(Tremolo {
                depth: if organ { 0.15 } else { 0.3 },
                sync: 1.0,
                phase: 0.5
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.2, 400.0),
            hall(0.2),
        ],
        (Follow::None, lo),
    );

    // オクターブ上の重ね (最後のドロップ): エレピを薄く短く (リバーブ無し)
    b.track(
        "lead2",
        synth(Preset::DeepKeys, |s| {
            (s.decay, s.sustain) = (0.8, 0.0);
            s.filter.cutoff = 5000.0;
        }),
        0.1,
        0.25,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.5, 0.3, 0.2, 500.0),
        ],
        (Follow::None, lo),
    );

    // 鍵盤 (イントロの予告): エレピ
    b.track(
        "keys",
        synth(Preset::DeepKeys, |_| {}),
        0.28,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            fx!(Tremolo {
                depth: 0.3,
                sync: 1.0,
                phase: 0.5
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.35, 0.22, 400.0),
            hall(0.3),
        ],
        (Follow::None, lo),
    );

    // ビルド・ブリッジのロングトーン: パッドの音色を速く立ち上げ、少し明るく
    b.track(
        "vox",
        synth(Preset::DeepPad, |s| {
            (s.voices, s.attack, s.release) = (4, 0.12, 0.5);
            (s.filter.cutoff, s.filter.lfo_depth) = (1600.0, 0.2);
        }),
        0.16,
        0.0,
        vec![
            fx!(Eq {
                hp: 250.0,
                mid2: 2.0,
                mid2_freq: 3000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            delay(0.75, 0.3, 0.18, 400.0),
            fx!(Reverb {
                size: 0.6,
                damp: 0.3,
                mix: 0.2,
                predelay: 10.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, lo),
    );
}
