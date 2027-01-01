//! 主旋律の層 (docs/sound_design.md「主旋律の層」): ドロップ / サビの主旋律 (lead) の音色を「芯 × 重ねる層 × アタックの層」の
//! 組み合わせにして、曲ごとの音色の種類を増やす。
//!
//! - 芯は lead の音源 (ジャンルの既存の選択)。芯の候補が 1 つのジャンルは候補を足す (`Table::cores`)
//! - 層は lead のドロップ / サビのノートを写した別トラック (`lead_*`。ユーロビートの `lead_wide` と同じ方式)。音符は同じで
//!   音量は芯より下 (`Layer::db`)。チェーンは lead と同じ (残響は芯のホールに任せて外す)
//! - 芯・重ねる層・アタックの層はそれぞれ専用の乱数の系列 (`lead-core`・`lead-body`・`lead-attack`) で選ぶ。
//!   相性の悪い組 (`Table::bad`) は引き直す。音符・構成・他のパートの音色は変わらない
//! - 音量: 層を足した分だけ、ドロップの間の芯と層をまとめて下げる (`stack`)。層のソロの RMS が芯の `db` になるよう
//!   層の音色側で合わせてあるので、層ごとの寄与 (非相関の和) から計算できる (組み合わせの表は持たない)。
//!   全組み合わせのソロの RMS はテスト `lead_layers_sane` で見る

use super::{adsr, route, synth};
use crate::compose::{Builder, Family, Part, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::{Follow, Instrument, Track};
use crate::synth::{EnvParams, FilterMode, ModDst, ModSrc, Preset, SynthParams, Wave};

/// 層 1 つ
#[derive(Debug)]
pub struct Layer {
    /// トラック名 (`lead_` で始まる)
    pub track: &'static str,
    /// lead からのオクターブ
    pub oct: i32,
    /// 芯に対する大きさ (dB)。重ねる層は `LEAD_PHRASE` のソロの RMS の差、アタックの層は 16 分の各音の頭 30 ms の
    /// RMS の差 (`lead_layers_sane`)。アタックの層は短く、曲の RMS にはほぼ足されない (`norm` に数えない)
    pub db: f32,
    /// 音源の大きさの補正 (音量の倍率)。トラックの音量 = 芯の音量 × `db` × `gain`
    pub gain: f32,
    pub inst: fn() -> Instrument,
    /// 2 回目以降のドロップ / サビにだけ足す (1 回目は抜いて、後のサビを厚くする)
    pub later: bool,
}

/// 芯の候補 (ジャンルの既存の芯に足すもの)
#[derive(Debug)]
pub struct Core {
    pub inst: fn() -> Instrument,
    /// トラックの音量 (既存の芯の音量は芯ごとに揃えてあるので、置き換える芯も絶対値で。同じフレーズのソロの RMS を揃える)
    pub vol: f32,
    /// アタックの層を上げる幅 (dB)。立ち上がりの遅い芯 (ふくらむ・つなぐ) は、芯の頭を速めずにアタックの層で頭を作る
    pub attack_db: f32,
}

/// ジャンルの候補
#[derive(Debug)]
pub struct Table {
    /// 足す芯の候補 (既存の芯 = lead のまま、も同じ重みで選ぶ)
    pub cores: &'static [Core],
    /// 重ねる層の組 (空 = 重ねない)。重複は重み
    pub bodies: &'static [&'static [&'static Layer]],
    /// アタックの層 (None = 足さない)
    pub attacks: &'static [Option<&'static Layer>],
    /// 基準の組 (今までの音) の層の寄与 (芯に対するパワーの比の和)。音量はこれと同じ合計に揃える
    pub base: f32,
    /// 相性の悪い組 (芯の呼び名 `sig`, 重ねる層, アタックの層)
    pub bad: fn(&str, &[&Layer], Option<&Layer>) -> bool,
    /// 層の音量の基準 (None = 芯のトラックの音量)。芯の候補の音量が音源の大きさの違いでばらばらなとき、ソロの RMS を
    /// 揃えた芯の音量 (既存の芯の音量) を書くと、どの芯にも同じ大きさの層が重なる
    pub layer_vol: Option<f32>,
}

fn name(l: Option<&Layer>) -> &str {
    l.map_or("", |l| l.track)
}

// ---------------------------------------------------------------------------
// 層の音色
// ---------------------------------------------------------------------------

/// 短い FM の打撃 (DX の「チッ」)。変調の深さを 20 ms で落とし、音量も 40 ms で消す
fn fm_click() -> Instrument {
    synth(None, |s| {
        (s.osc, s.fm_ratio, s.fm_index, s.voices) = (Wave::Fm, 3.0, 0.0, 4);
        adsr(s, 0.001, 0.04, 0.0, 0.03);
        s.env2 = EnvParams {
            attack: 0.001,
            decay: 0.02,
            sustain: 0.0,
            release: 0.02,
        };
        route(s, ModSrc::Env2, ModDst::Fm, 5.0);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 6000.0);
    })
}

/// ハウス: 1 オクターブ上のオルガン (M1 のピアノ + オルガンの重ね)
fn house_organ_up() -> Instrument {
    synth(Some(Preset::HouseOrgan), |s| {
        adsr(s, 0.005, 0.3, 0.6, 0.1);
        s.voices = 6;
    })
}

/// ハウス: 同じ高さのローズ (柔らかい胴)
fn house_rhodes() -> Instrument {
    synth(Some(Preset::Rhodes), |s| s.voices = 6)
}

/// ハウス: 1 オクターブ上の撥弦 (ギターのピックの粒)
fn house_ks() -> Instrument {
    synth(Some(Preset::KsPluck), |s| {
        adsr(s, 0.001, 0.25, 0.0, 0.08);
        (s.voices, s.ks_damp) = (6, 0.5);
    })
}

/// ユーロビート: 左右いっぱいに広げたスーパーソー (広がりの層)。saw × 9・片側 25 セントを中央に寄せて並べ (位置 t の 1.6 乗)、
/// 外側ほど小さく (両端 0.6)。頭は芯に任せて少し遅らせる (2 ms)
fn euro_wide() -> Instrument {
    synth(Some(Preset::Supersaw), |s| {
        (s.unison, s.detune, s.detune_shape) = (9, 0.25, 1.6);
        (s.spread, s.uni_mix, s.uni_taper, s.voices) = (1.0, 0.6, 1.0, 4);
        adsr(s, 0.002, 0.1, 0.5, 0.1);
        s.filter.cutoff = 7000.0;
    })
}

/// ユーロビート: 空気の層。1 オクターブ上の saw × 3 (広め) を 7 kHz のハイパスに通し、8 kHz より上の艶だけを足す
fn euro_air() -> Instrument {
    synth(None, |s| {
        (s.unison, s.detune, s.spread, s.voices) = (3, 0.2, 1.0, 4);
        adsr(s, 0.002, 0.1, 0.5, 0.1);
        (s.filter.mode, s.filter.cutoff, s.filter.reso) = (FilterMode::Hp, 7000.0, 0.0);
    })
}

/// ユーロビート: 1 オクターブ上の明るい saw リード
fn euro_up() -> Instrument {
    synth(Some(Preset::EuroLead), |s| {
        adsr(s, 0.002, 0.1, 0.5, 0.1);
        s.voices = 3;
        s.filter.cutoff = 6000.0;
    })
}

/// ユーロビート: 1 オクターブ下の胴 (saw × 9・片側 18 セント、中央寄り、24 dB/oct のローパス 6 kHz)。1 オクターブ下は
/// 8 kHz までの倍音の数が倍になり、デチューンで 1 本ずつが太る (リフの厚いリードの 1 オクターブ下の saw と同じ考え)
fn euro_low() -> Instrument {
    synth(None, |s| {
        (s.unison, s.detune, s.spread, s.voices) = (9, 0.18, 0.3, 4);
        adsr(s, 0.002, 0.15, 0.7, 0.08);
        (s.filter.mode, s.filter.cutoff, s.filter.reso) = (FilterMode::Lp24, 6000.0, 0.1);
    })
}

/// 1 オクターブ上の短いプラック (saw のフィルタの弾き)
fn saw_pluck() -> Instrument {
    synth(Some(Preset::Pluck), |s| {
        adsr(s, 0.001, 0.12, 0.0, 0.05);
        s.voices = 4;
    })
}

static HOUSE_UP: Layer = Layer {
    track: "lead_oct",
    oct: 1,
    db: -9.0,
    gain: 1.33,
    inst: house_organ_up,
    later: false,
};
static HOUSE_DBL: Layer = Layer {
    track: "lead_dbl",
    oct: 0,
    db: -6.0,
    gain: 1.38,
    inst: house_rhodes,
    later: false,
};
static HOUSE_PLUCK: Layer = Layer {
    track: "lead_pluck",
    oct: 1,
    db: -8.0,
    gain: 5.25,
    inst: house_ks,
    later: false,
};
static HOUSE_CLICK: Layer = Layer {
    track: "lead_click",
    oct: 0,
    db: -9.0,
    gain: 3.55,
    inst: fm_click,
    later: false,
};

/// ユーロビートのサビの 4 層 (芯・広がり・アタック・空気。回答の 4 層の目安: 広がり −3〜−1 dB、空気は 1 オクターブ上の
/// saw をハイパスして −15〜−9 dB。高域が目安より暗いので上の端の −9) と、2 回目以降のサビだけに足す 1 オクターブ上の層 (−6〜−4 dB)
static EURO_WIDE: Layer = Layer {
    track: "lead_wide",
    oct: 0,
    db: -3.0,
    // 1.11 から上げた: 声の頭から音の高さが効くようになって (シンセの声の始まりの修正) 層と芯の位相の揃い方が変わり、
    // 合計の RMS が基準の組より 1.5 dB を超えて小さくなった
    gain: 1.3,
    inst: euro_wide,
    later: false,
};
static EURO_AIR: Layer = Layer {
    track: "lead_air",
    oct: 1,
    db: -9.0,
    gain: 3.8,
    inst: euro_air,
    later: false,
};
static EURO_UP: Layer = Layer {
    track: "lead_oct",
    oct: 1,
    db: -6.0,
    gain: 1.0,
    inst: euro_up,
    later: true,
};
/// 1 オクターブ下の胴 (サビだけ。docs/genres/eurobeat.md 8 章): 芯の下で重さと中低域を足し、サビを B メロより重くする。
/// 芯 −2 dB (0 dB では `norm` で芯が下がり、伴奏に埋もれた。8.6)
static EURO_LOW: Layer = Layer {
    track: "lead_sub",
    oct: -1,
    db: -2.0,
    // 歪みとノイズで大きくなる分の補正 (サビの曲の中の大きさを層を足す前と揃える。`euro_melody_report`)
    gain: 0.7,
    inst: euro_low,
    later: false,
};
static EURO_PLUCK: Layer = Layer {
    track: "lead_pluck",
    oct: 1,
    db: -9.0,
    gain: 1.29,
    inst: saw_pluck,
    later: false,
};
static EURO_CLICK: Layer = Layer {
    track: "lead_click",
    oct: 0,
    db: -10.0,
    gain: 1.33,
    inst: fm_click,
    later: false,
};

/// 短いノイズの粒 (ハイハットより短い 10 ms の「チッ」)
fn noise_tick() -> Instrument {
    synth(None, |s| {
        (s.osc, s.noise, s.noise_decay, s.voices) = (Wave::Sine, 1.0, 0.01, 4);
        adsr(s, 0.001, 0.02, 0.0, 0.02);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 5000.0);
    })
}

/// 層の音色を 1 行で: プリセット + 書き換え
fn layer_inst(p: Preset, f: fn(&mut SynthParams)) -> Instrument {
    synth(Some(p), f)
}

const fn layer(
    track: &'static str,
    oct: i32,
    db: f32,
    gain: f32,
    inst: fn() -> Instrument,
) -> Layer {
    Layer {
        track,
        oct,
        db,
        gain,
        inst,
        later: false,
    }
}

// トランス: スーパーソーの族の中で
fn trance_up() -> Instrument {
    layer_inst(Preset::Supersaw, |s| {
        (s.unison, s.detune, s.voices) = (7, 0.3, 4);
        adsr(s, 0.002, 0.1, 0.6, 0.15);
        s.filter.cutoff = 6000.0;
    })
}
fn trance_wide() -> Instrument {
    layer_inst(Preset::Supersaw, |s| {
        (s.unison, s.detune, s.spread, s.uni_mix, s.voices) = (9, 0.45, 1.0, 1.0, 4);
        adsr(s, 0.01, 0.2, 0.7, 0.2);
        s.filter.cutoff = 5000.0;
    })
}
fn trance_pluck() -> Instrument {
    layer_inst(Preset::TrancePluck, |s| s.voices = 4)
}
// big room: 1 オクターブ上の saw と 5 度 (big room の重ね)
fn edm_up() -> Instrument {
    layer_inst(Preset::Supersaw, |s| {
        (s.unison, s.detune, s.voices) = (5, 0.2, 4);
        adsr(s, 0.002, 0.1, 0.6, 0.15);
        s.filter.cutoff = 6000.0;
    })
}
fn edm_5th() -> Instrument {
    layer_inst(Preset::BigroomLead, |s| {
        (s.voices, s.arp) = (4, vec![7]);
    })
}
// テクノ: パルスの 1 オクターブ上、ダブテクノの 5 度、短いプラック (楽器系の音源は使わない)
fn techno_up() -> Instrument {
    layer_inst(Preset::TechnoLead, |s| s.voices = 2)
}
fn techno_5th() -> Instrument {
    layer_inst(Preset::TechnoStab, |s| {
        (s.voices, s.arp) = (2, vec![7]);
        (s.decay, s.sustain, s.release) = (0.3, 0.35, 0.15);
        s.filter.cutoff = 1500.0;
    })
}
fn techno_pluck() -> Instrument {
    layer_inst(Preset::TechnoPluck, |s| {
        (s.voices, s.decay) = (2, 0.12);
    })
}
// ディープハウス: Wurli の胴・1 オクターブ上のビブラフォン風
fn deep_wurli() -> Instrument {
    // 芯 (deep_keys) は暗いので、明るくならないようローパスを 1.3 kHz に (1.4 kHz は、声の頭から音の高さが効くように
    // なって芯と位相が揃い、deep_stab との組で 2〜8 kHz が芯 + 3 dB を超えた)
    layer_inst(Preset::Wurli, |s| {
        s.voices = 6;
        s.filter.cutoff = 1300.0;
    })
}
/// ディープハウス: 1 オクターブ上の撥弦を暗く (減衰を速く)
fn deep_ks() -> Instrument {
    layer_inst(Preset::KsPluck, |s| {
        adsr(s, 0.001, 0.2, 0.0, 0.08);
        (s.voices, s.ks_damp) = (6, 0.8);
    })
}
fn deep_vibes() -> Instrument {
    layer_inst(Preset::FmBell, |s| {
        s.fm_index *= 0.5;
        s.filter.cutoff = 3500.0;
        adsr(s, 0.001, 1.8, 0.0, 0.6);
        s.voices = 6;
    })
}
// ダブステップ: 1 オクターブ上の同じリード・広げた saw
fn dub_up() -> Instrument {
    layer_inst(Preset::DubLead, |_| {})
}
fn dub_wide() -> Instrument {
    layer_inst(Preset::Supersaw, |s| {
        (s.unison, s.detune, s.spread, s.voices) = (7, 0.3, 1.0, 3);
        adsr(s, 0.01, 0.4, 0.7, 0.25);
        s.filter.cutoff = 2400.0;
    })
}
// シンセウェーブ: 1 オクターブ上のパルス (アルペジオの音)・同じ高さのポリシンセのブラス
fn synth_up() -> Instrument {
    layer_inst(Preset::SynthArp, |s| {
        (s.decay, s.sustain, s.release) = (0.3, 0.5, 0.15);
    })
}
fn synth_brass() -> Instrument {
    layer_inst(Preset::SynthBrass, |s| s.voices = 4)
}
// J-core: 芯 (FM / 矩形に近い FM) の下に敷く広いスーパーソー (厚みと広がり。頭の硬さは芯に任せて少し遅らせる)
fn jcore_saw() -> Instrument {
    layer_inst(Preset::Supersaw, |s| {
        (s.unison, s.detune, s.spread, s.uni_mix, s.voices) = (9, 0.35, 0.8, 1.0, 4);
        adsr(s, 0.004, 0.2, 0.75, 0.15);
        s.filter.cutoff = 6500.0;
    })
}

static JC_SAW: Layer = layer("lead_wide", 0, -3.0, 1.0, jcore_saw);
static TR_UP: Layer = layer("lead_oct", 1, -10.0, 1.85, trance_up);
static TR_WIDE: Layer = layer("lead_dbl", 0, -6.0, 1.41, trance_wide);
static TR_PLUCK: Layer = layer("lead_pluck", 1, -9.0, 1.45, trance_pluck);
static TR_CLICK: Layer = layer("lead_click", 0, -10.0, 2.1, fm_click);
static ED_UP: Layer = layer("lead_oct", 1, -10.0, 1.82, edm_up);
static ED_5TH: Layer = layer("lead_5th", 0, -9.0, 1.0, edm_5th);
static ED_PLUCK: Layer = layer("lead_pluck", 1, -9.0, 2.11, saw_pluck);
static ED_CLICK: Layer = layer("lead_click", 0, -10.0, 2.14, fm_click);
static TE_UP: Layer = layer("lead_oct", 1, -10.0, 1.0, techno_up);
static TE_5TH: Layer = layer("lead_5th", 0, -9.0, 1.82, techno_5th);
static TE_PLUCK: Layer = layer("lead_pluck", 1, -9.0, 1.64, techno_pluck);
static TE_TICK: Layer = layer("lead_click", 0, -10.0, 2.93, noise_tick);
static DH_DBL: Layer = layer("lead_dbl", 0, -12.5, 2.08, deep_wurli);
static DH_UP: Layer = layer("lead_oct", 1, -15.0, 1.12, deep_vibes);
static DH_PLUCK: Layer = layer("lead_pluck", 1, -15.0, 5.08, deep_ks);
// ディープハウスは芯 (deep_keys) が暗いので、どの層も小さめ (2〜8 kHz が芯 + 3 dB を超えない)
static DH_CLICK: Layer = layer("lead_click", 0, -14.0, 3.02, fm_click);
static DS_UP: Layer = layer("lead_oct", 1, -10.0, 1.36, dub_up);
static DS_WIDE: Layer = layer("lead_dbl", 0, -7.0, 1.75, dub_wide);
static DS_PLUCK: Layer = layer("lead_pluck", 1, -9.0, 2.24, saw_pluck);
static DS_CLICK: Layer = layer("lead_click", 0, -10.0, 2.3, fm_click);
static SW_UP: Layer = layer("lead_oct", 1, -10.0, 1.98, synth_up);
static SW_BRASS: Layer = layer("lead_dbl", 0, -7.0, 2.17, synth_brass);
static SW_PLUCK: Layer = layer("lead_pluck", 1, -9.0, 3.51, saw_pluck);
static SW_CLICK: Layer = layer("lead_click", 0, -10.0, 3.59, fm_click);

// ニューディスコ: ストリングスマシンのユニゾン・1 オクターブ上のフィルタの saw (フレンチ・タッチ)・1 オクターブ上の
// クラビの粒 (同じ高さのパルスは芯の矩形波と打ち消し合って合計が 1.6 dB 下がった)
fn disco_strings() -> Instrument {
    layer_inst(Preset::DiscoStrings, |s| {
        (s.voices, s.attack) = (4, 0.03);
    })
}
fn disco_saw_up() -> Instrument {
    synth(None, |s| {
        (s.unison, s.detune, s.voices) = (2, 0.08, 3);
        adsr(s, 0.003, 0.2, 0.5, 0.1);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 2500.0);
    })
}
fn disco_clav() -> Instrument {
    layer_inst(Preset::DiscoClav, |s| s.voices = 4)
}
static ND_DBL: Layer = layer("lead_dbl", 0, -8.0, 1.19, disco_strings);
static ND_UP: Layer = layer("lead_oct", 1, -11.0, 2.45, disco_saw_up);
static ND_CLAV: Layer = layer("lead_pluck", 1, -9.0, 0.84, disco_clav);
static ND_CLICK: Layer = layer("lead_click", 0, -10.0, 2.33, fm_click);

// サイケデリックトランス: 1 オクターブ上の短いリード・同じ高さのうなる FM・1 オクターブ上の FM のプラック (テクノのもの)
fn psy_up() -> Instrument {
    layer_inst(Preset::PsyLead, |s| {
        s.voices = 2;
        s.filter.cutoff = 2400.0;
    })
}
fn psy_fm_dbl() -> Instrument {
    layer_inst(Preset::PsyFm, |s| s.voices = 2)
}
fn psy_pluck() -> Instrument {
    layer_inst(Preset::TechnoFmPluck, |s| s.voices = 2)
}
static PS_UP: Layer = layer("lead_oct", 1, -10.0, 1.35, psy_up);
static PS_DBL: Layer = layer("lead_dbl", 0, -8.0, 1.1, psy_fm_dbl);
static PS_PLUCK: Layer = layer("lead_pluck", 1, -9.0, 0.9, psy_pluck);
static PS_TICK: Layer = layer("lead_click", 0, -10.0, 2.25, noise_tick);

// ---------------------------------------------------------------------------
// 芯の候補
// ---------------------------------------------------------------------------

fn disco_vox_bright() -> Instrument {
    // うなりの矩形波を 1 オクターブ上の saw に (明るいトークボックス)
    layer_inst(Preset::DiscoVox, |s| {
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.3, 12.0);
    })
}
fn disco_vox_fat() -> Instrument {
    // saw × 3 を少し広げる (厚いチョップ)
    layer_inst(Preset::DiscoVox, |s| {
        (s.unison, s.detune, s.spread) = (3, 0.12, 0.6);
    })
}
static DISCO_CORES: [Core; 2] = [
    Core {
        inst: disco_vox_bright,
        vol: 0.26,
        attack_db: 0.0,
    },
    Core {
        inst: disco_vox_fat,
        vol: 0.26,
        attack_db: 0.0,
    },
];

fn dub_hollow() -> Instrument {
    // 1 オクターブ下を三角波から矩形波に (中空の胴)
    layer_inst(Preset::DubLead, |s| {
        (s.osc2, s.osc2_level) = (Wave::Square, 0.3);
    })
}
fn dub_core_wide() -> Instrument {
    // saw × 5 を広く (デチューン 0.18・広がり 0.8)
    layer_inst(Preset::DubLead, |s| {
        (s.unison, s.detune, s.spread) = (5, 0.18, 0.8);
    })
}
fn synth_oct_saw() -> Instrument {
    // 矩形波のうなりを 1 オクターブ上の saw に (明るいアナログのリード)
    layer_inst(Preset::SynthLead, |s| {
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.35, 12.0);
    })
}
static DUB_CORES: [Core; 2] = [
    Core {
        inst: dub_hollow,
        vol: 0.26,
        attack_db: 0.0,
    },
    Core {
        inst: dub_core_wide,
        vol: 0.26,
        attack_db: 0.0,
    },
];
static SYNTH_CORES: [Core; 1] = [Core {
    inst: synth_oct_saw,
    vol: 0.33,
    attack_db: 0.0,
}];

/// ユーロビートの A・B メロの主旋律の既定の系統 (以前のサビの芯。`euro_core`): 厚いリード (euro_thick_lead) のユニゾンを狭く寄せ
/// (5 声・広がり 0.4)、1 オクターブ上の矩形波 (薄い輝きの層) と 1 オクターブ下の saw (胴) はそのまま。頭は 1 ms で
/// 立ち上げ、フィルタのエンベロープを速く深く (+3 oct、40 ms)、ピッチの落ち (1 オクターブ・30 ms) と息のノイズ
/// (`EURO_BREATH`) で 1 音ずつ粒を立てる。持続はリフ (`punch` の 0.35) より残す (長い音が痩せない)
pub fn euro_thick_core() -> Instrument {
    synth(Some(Preset::EuroThickLead), |s| {
        (s.unison, s.detune, s.spread) = (5, 0.15, 0.4);
        s.osc2_level = 0.3;
        euro_breath(s);
        adsr(s, 0.001, 0.05, 0.35, 0.06);
        let f = &mut s.filter;
        (f.cutoff, f.env, f.decay) = (9000.0, 3.0, 0.04);
        route(s, ModSrc::Velocity, ModDst::Cutoff, 0.5);
    })
}

/// ユーロビートの主旋律の息のノイズ (量, 減衰の秒, 持続の割合): 頭で鳴ってすぐ小さくなり、伸ばしている間はごく小さく残る。
/// A・B メロの主旋律 (`vox`・`vox_dbl`) とサビの芯で同じ (区間をまたいでも質感がつながる。サビの層には入れない。
/// docs/genres/eurobeat.md 8.6・8.7)
pub const EURO_BREATH: (f32, f32, f32) = (0.1, 0.02, 0.06);

/// 音源に `EURO_BREATH` を入れる (音源のプリセットのノイズを置き換える)
pub fn euro_breath(s: &mut SynthParams) {
    (s.noise, s.noise_decay, s.noise_floor) = EURO_BREATH;
}

/// ユーロビートの主旋律の芯の音量の基準 (`LEAD_PHRASE` のソロの RMS を厚いリードのこの音量に揃える)
pub const EURO_SABI_VOL: f32 = 0.24;

// ユーロビートの A・B メロの主旋律の系統 (docs/genres/eurobeat.md 6 章・8.7): 厚いリードと下の 5 つの 6 系統。曲ごとに 1 つを
// `vox` に使う (`euro_core`)。以前はサビの芯だった (8.7 でサビの太い音と入れ替えた)。芯はどれも中央に寄せる。音量は
// `LEAD_PHRASE` のソロの RMS を `vox` のチェーンで厚いリードに揃える (`eurobeat_sound_families`)

/// 明るいシンセブラス: saw × 6・片側 12 セント、立ち上がり 10 ms (A・B メロの短い刻みで頭が立つように。docs/genres/eurobeat.md 15 章)、24 dB/oct のローパスをフィルタの
/// エンベロープ (+1.8 oct、8 ms で開いて 4.5 kHz 前後へ戻る) で頭に開く
fn euro_brass_core() -> Instrument {
    layer_inst(Preset::EuroBrass, |s| {
        (s.unison, s.detune, s.detune_shape, s.spread) = (6, 0.12, 1.6, 0.3);
        (s.uni_mix, s.uni_taper, s.osc2_level) = (0.6, 1.0, 0.3);
        (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.01, 0.25, 0.85, 0.05);
        euro_breath(s);
        let f = &mut s.filter;
        (f.mode, f.cutoff, f.env) = (FilterMode::Lp24, 2500.0, 1.8);
        (f.attack, f.decay, f.sustain) = (0.008, 0.25, 0.4);
        super::vibrato(s, 5.5, 0.25, 0.2);
    })
}
/// FM のプラック: 比 2 の FM (+ 1 オクターブ上の三角波) を短く (D 140 ms・S 0.1・R 60 ms)、ローパス 5 kHz を頭で +2.5 oct
fn euro_fm_core() -> Instrument {
    layer_inst(Preset::EuroPiano, |s| {
        (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.001, 0.14, 0.1, 0.06);
        euro_breath(s);
        let f = &mut s.filter;
        (f.mode, f.cutoff, f.env, f.decay) = (FilterMode::Lp24, 5000.0, 2.5, 0.08);
    })
}
/// ソロのレガート: saw × 4・片側 10 セント + 少しずらした矩形波、モノのグライド 20 ms・リリース 40 ms (短い刻みが次の休符に残らない)、ローパス 3.5 kHz、
/// 遅れて掛かるビブラート (5 Hz ±0.2 半音)
fn euro_solo_core() -> Instrument {
    layer_inst(Preset::SynthLead, |s| {
        (s.unison, s.detune, s.spread) = (4, 0.1, 0.3);
        (s.glide, s.attack, s.release) = (0.02, 0.004, 0.04);
        euro_breath(s);
        (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp24, 3500.0);
        super::vibrato(s, 5.0, 0.25, 0.2);
    })
}
/// オクターブのスタッカート: saw × 3・片側 8 セント + 1 オクターブ上のパルス、A 1 ms・D 90 ms・S 0・R 40 ms で切る、ローパス 4 kHz
fn euro_stac_core() -> Instrument {
    layer_inst(Preset::EuroLead, |s| {
        (s.unison, s.detune, s.spread, s.osc2_level) = (3, 0.08, 0.3, 0.45);
        (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.001, 0.09, 0.0, 0.04);
        euro_breath(s);
        let f = &mut s.filter;
        (f.mode, f.cutoff, f.env, f.decay) = (FilterMode::Lp24, 4000.0, 1.0, 0.06);
    })
}
/// 5 度のスタブ: シンセリフ用の saw × 7 の 1 オクターブ上の矩形波を 5 度上にして、1 音で根音 + 5 度の和音のスタブにする
/// (回答の「コード・スタブ」は 3 和音だが、主旋律の音符は変えないので 5 度の重ねにした)。A 1 ms・D 180 ms・S 0.2
fn euro_stab_core() -> Instrument {
    layer_inst(Preset::EuroHyperSaw, |s| {
        (s.unison, s.detune, s.spread) = (5, 0.1, 0.3);
        (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Saw, 0.6, 7.0);
        (s.voices, s.attack, s.decay, s.sustain, s.release) = (4, 0.001, 0.18, 0.2, 0.06);
        euro_breath(s);
        (s.filter.mode, s.filter.env) = (FilterMode::Lp24, 1.5);
    })
}
/// A・B メロの主旋律の系統 (音源, 音量)。厚いリード (`euro_thick_core`) と同じ重みで選ぶ
static EURO_CORES: [(fn() -> Instrument, f32); 5] = [
    (euro_brass_core, 0.148),
    (euro_fm_core, EURO_SABI_VOL),
    (euro_solo_core, 0.091),
    (euro_stac_core, 0.39),
    (euro_stab_core, 0.211),
];

/// 曲の A・B メロの主旋律の系統 (音源, 音量)。厚いリードと 5 系統から曲ごとに 1 つ (以前のサビの芯と同じ乱数の系列)
pub fn euro_core(seed: u64) -> (Instrument, f32) {
    match Rng::new(seed, "lead-core").below(EURO_CORES.len() + 1) {
        0 => (euro_thick_core(), EURO_SABI_VOL),
        k => ((EURO_CORES[k - 1].0)(), EURO_CORES[k - 1].1),
    }
}

// ---------------------------------------------------------------------------
// ジャンルの表
// ---------------------------------------------------------------------------

fn house_bad(core: &str, _body: &[&Layer], attack: Option<&Layer>) -> bool {
    // ベルの頭 (FM の変調) にクリックを足すと 2〜8 kHz が刺さる
    core.starts_with("FmBell") && name(attack) == "lead_click"
}

fn psy_bad(core: &str, body: &[&Layer], _attack: Option<&Layer>) -> bool {
    // FM の芯に同じ FM を重ねると位相の揃った同じ音になって音量だけが上がる
    core.starts_with("PsyFm") && body.iter().any(|l| l.track == "lead_dbl")
}

pub static HOUSE: Table = Table {
    cores: &[],
    bodies: &[&[], &[&HOUSE_UP], &[&HOUSE_DBL]],
    attacks: &[None, Some(&HOUSE_PLUCK), Some(&HOUSE_CLICK)],
    base: 0.0,
    bad: house_bad,
    layer_vol: None,
};

pub static EURO: Table = Table {
    cores: &[],
    bodies: &[
        &[&EURO_WIDE, &EURO_AIR, &EURO_LOW],
        &[&EURO_WIDE, &EURO_AIR, &EURO_LOW, &EURO_UP],
    ],
    attacks: &[Some(&EURO_PLUCK), Some(&EURO_CLICK)],
    base: 0.36,
    bad: never,
    layer_vol: Some(EURO_SABI_VOL),
};

fn never(_core: &str, _body: &[&Layer], _attack: Option<&Layer>) -> bool {
    false
}

pub static TRANCE: Table = Table {
    cores: &[],
    bodies: &[&[], &[&TR_UP], &[&TR_WIDE]],
    attacks: &[None, Some(&TR_PLUCK), Some(&TR_CLICK)],
    base: 0.0,
    bad: never,
    layer_vol: None,
};
pub static EDM: Table = Table {
    cores: &[],
    bodies: &[&[], &[&ED_UP], &[&ED_5TH]],
    attacks: &[None, Some(&ED_PLUCK), Some(&ED_CLICK)],
    base: 0.0,
    bad: never,
    layer_vol: None,
};
pub static TECHNO: Table = Table {
    cores: &[],
    bodies: &[&[], &[&TE_UP], &[&TE_5TH]],
    attacks: &[None, Some(&TE_PLUCK), Some(&TE_TICK)],
    base: 0.0,
    bad: never,
    layer_vol: None,
};
/// ディープハウス: 打撃の層はエレピだけ (オルガン・アナログ・笛は立ち上がりの柔らかさが違いなので、頭を硬くしない)
fn deep_bad(core: &str, _body: &[&Layer], attack: Option<&Layer>) -> bool {
    attack.is_some() && core != "DeepKeys"
}

pub static DEEP: Table = Table {
    cores: &[],
    bodies: &[&[], &[&DH_DBL], &[&DH_UP]],
    attacks: &[None, Some(&DH_PLUCK), Some(&DH_CLICK)],
    base: 0.0,
    bad: deep_bad,
    // 曲ごとの芯は音源の大きさが違うので、層は定番の芯の音量に合わせる
    layer_vol: Some(0.3),
};
pub static DUB: Table = Table {
    cores: &DUB_CORES,
    bodies: &[&[], &[&DS_UP], &[&DS_WIDE]],
    attacks: &[None, Some(&DS_PLUCK), Some(&DS_CLICK)],
    base: 0.0,
    bad: never,
    layer_vol: None,
};
pub static SYNTHWAVE: Table = Table {
    cores: &SYNTH_CORES,
    bodies: &[&[], &[&SW_UP], &[&SW_BRASS]],
    attacks: &[None, Some(&SW_PLUCK), Some(&SW_CLICK)],
    base: 0.0,
    bad: never,
    layer_vol: None,
};
pub static DISCO: Table = Table {
    cores: &DISCO_CORES,
    bodies: &[&[], &[&ND_DBL], &[&ND_UP]],
    attacks: &[None, Some(&ND_CLAV), Some(&ND_CLICK)],
    base: 0.0,
    bad: never,
    layer_vol: None,
};
pub static PSY: Table = Table {
    cores: &[],
    bodies: &[&[], &[&PS_UP], &[&PS_DBL]],
    attacks: &[None, Some(&PS_PLUCK), Some(&PS_TICK)],
    base: 0.0,
    bad: psy_bad,
    layer_vol: None,
};
/// J-core (docs/genres/j-core.md 2 章、ユーザーの仕様): スーパーソーと FM (またはゲーム機風のパルス) の芯の重ねが定番なので、
/// 全曲で重ねる (芯は jcore の選択のまま)。今までの音は層なし (base 0) で、重ねた分だけ芯を下げて合計の大きさを保つ
pub static JCORE: Table = Table {
    cores: &[],
    bodies: &[&[&JC_SAW]],
    attacks: &[None],
    base: 0.0,
    bad: never,
    // 曲ごとの芯は音源の大きさが違うので、層は定番の芯の音量に合わせる
    layer_vol: Some(0.2),
};
/// チップチューン: 層のトラックは足さない (2A03 のチャンネル数)。芯の作りを `chip` で選ぶ
pub static CHIP: Table = Table {
    cores: &[],
    bodies: &[&[]],
    attacks: &[None],
    base: 0.0,
    bad: never,
    layer_vol: None,
};

/// チップチューンの芯の作り (2A03 の範囲): デューティ (12.5 / 25 / 50 %) × ビブラート × 頭の装飾 (アルペジオ風の
/// 1 オクターブ / 5 度の跳ね上げ)。それぞれ `lead-core`・`lead-body`・`lead-attack` の系列。PWM のリードはデューティを
/// 変えない。音量はパルスの RMS で揃える
fn chip(s: &mut SynthParams, vol: &mut f32, seed: u64) {
    let duty = *Rng::new(seed, "lead-core").pick(&[None, Some(0.125), Some(0.5)]);
    if let Some(d) = duty
        && s.preset == Some(Preset::ChipLead)
    {
        // パルスの RMS (2√(d(1−d))) で 25 % に揃える
        let rms = |d: f32| 2.0 * (d * (1.0 - d)).sqrt();
        *vol *= rms(s.duty) / rms(d);
        s.duty = d;
    }
    if let Some((rate, delay, depth)) =
        *Rng::new(seed, "lead-body").pick(&[None, Some((7.5, 0.1, 0.15)), Some((4.5, 0.35, 0.5))])
    {
        super::vibrato(s, rate, delay, depth);
    }
    if let Some((st, dec)) =
        *Rng::new(seed, "lead-attack").pick(&[None, Some((12.0, 0.03)), Some((7.0, 0.04))])
    {
        // 頭だけ上から落とす (しゃくりの代わり)
        s.mods
            .retain(|m| !(m.src == ModSrc::Env2 && m.dst == ModDst::Pitch));
        s.env2 = EnvParams {
            attack: 0.001,
            decay: dec,
            sustain: 0.0,
            release: 0.02,
        };
        route(s, ModSrc::Env2, ModDst::Pitch, st);
    }
}

/// 音色の呼び名 (計測用): プリセット (無ければ発振器) と、揺らぎ (`vary`) が変えない作りの違い (ユニゾンの数・
/// サブ・osc2 の波形と音程・パルスのデューティ)。同じプリセットの芯の候補を区別する。
/// 相性の表 ([`Table::bad`]) と連続再生の選び直し (`Fingerprint`) も使うので、細かくすると出力が変わる。主の波形・
/// フィルタの種類・歪みまで分ける計測は `fingerprint::track_timbres_fine`
pub fn sig(inst: &Instrument) -> String {
    let Instrument::Synth(s) = inst else {
        return "drum".into();
    };
    let mut x = s
        .preset
        .map_or(format!("osc {:?}", s.osc), |p| format!("{p:?}"));
    let base = Preset::base(s.preset);
    if s.unison != base.unison {
        x += &format!(" uni{}", s.unison);
    }
    if s.sub > 0.0 && (s.sub_wave != base.sub_wave || base.sub == 0.0) {
        x += &format!(" sub {:?}", s.sub_wave);
    }
    if s.osc2_level > 0.0 && (s.osc2 != base.osc2 || s.osc2_pitch != base.osc2_pitch) {
        x += &format!(" osc2 {:?}{:+}", s.osc2, s.osc2_pitch);
    }
    if s.duty != base.duty {
        x += &format!(" duty {}", s.duty);
    }
    if s.arp != base.arp {
        x += &format!(" arp {:?}", s.arp);
    }
    // チップチューンの作り (`chip`): ビブラートの速さ・頭の音程の装飾
    let pitch = |s: &SynthParams, src| {
        s.mods
            .iter()
            .find(|m| m.src == src && m.dst == ModDst::Pitch)
            .map(|m| m.depth)
    };
    if s.lfo1.rate != base.lfo1.rate && pitch(s, ModSrc::Lfo1).is_some() {
        x += &format!(" vib{}", s.lfo1.rate);
    }
    if let Some(d) = pitch(s, ModSrc::Env2)
        && pitch(&base, ModSrc::Env2) != Some(d)
    {
        x += &format!(" orn{d:+}");
    }
    x
}

/// 芯の音量の倍率 (重ねる層を足した分を下げ、基準の組と同じ合計にする)
pub fn norm(t: &Table, body: &[&Layer]) -> f32 {
    let sum: f32 = body.iter().map(|l| 10f32.powf(l.db / 10.0)).sum();
    ((1.0 + t.base) / (1.0 + sum)).sqrt()
}

/// アタックの層を `db` 上げる (`Core::attack_db`) ときの (芯と重ねる層の倍率, アタックの層の倍率)。上げた分のパワーだけ
/// 芯と重ねる層を下げて合計の大きさを保つ (アタックの層の 16 分 1 音の平均のパワーは頭 30 ms の約 1/4 として数える)
pub fn lift(body: &[&Layer], attack: Option<&Layer>, db: f32) -> (f32, f32) {
    let Some(a) = attack.filter(|_| db != 0.0) else {
        return (1.0, 1.0);
    };
    let p = |x: f32| 10f32.powf(x / 10.0);
    let sum = 1.0 + body.iter().map(|l| p(l.db)).sum::<f32>();
    let k = (sum / (sum + 0.25 * (p(a.db + db) - p(a.db)))).sqrt();
    (k, 10f32.powf(db / 20.0) / k)
}

/// 芯 (音量 `core_vol`) に重ねる層のトラック (ノート無し)。チェーンは lead と同じで残響を外す
pub fn layer_track(lead: &Track, l: &Layer, core_vol: f32) -> Track {
    let mut fx = lead.fx.clone();
    fx.retain(|f| !matches!(f, FxSpec::Reverb(_)));
    Track {
        name: l.track.into(),
        inst: (l.inst)(),
        volume: core_vol * 10f32.powf(l.db / 20.0) * l.gain,
        pan: 0.0,
        fx,
        clips: vec![],
    }
}

/// 組み合わせの選択 (芯の候補の番号 (None = 既存の芯), 重ねる層の組, アタックの層)
pub fn choose(
    t: &Table,
    seed: u64,
    core: &Instrument,
) -> (
    Option<usize>,
    &'static [&'static Layer],
    Option<&'static Layer>,
) {
    let k = Rng::new(seed, "lead-core").below(t.cores.len() + 1);
    let k = (k > 0).then(|| k - 1);
    let core = sig(&k.map_or_else(|| core.clone(), |i| (t.cores[i].inst)()));
    let core = core.as_str();
    let (mut rb, mut ra) = (Rng::new(seed, "lead-body"), Rng::new(seed, "lead-attack"));
    let mut body = *rb.pick(t.bodies);
    let mut attack = *ra.pick(t.attacks);
    // 相性の悪い組はアタック → 重ねる層の順に引き直す (それぞれの系列から)
    for i in 0..16 {
        if !(t.bad)(core, body, attack) {
            break;
        }
        if i % 2 == 0 {
            attack = *ra.pick(t.attacks);
        } else {
            body = *rb.pick(t.bodies);
        }
    }
    if (t.bad)(core, body, attack) {
        body = t.bodies[0];
        attack = t
            .attacks
            .iter()
            .copied()
            .find(|a| !(t.bad)(core, body, *a))
            .flatten();
    }
    (k, body, attack)
}

/// ドロップ / サビの主旋律に層を重ねる。`sound::instruments` の最後 (`lead_alt` の後、`vary` の前) に呼ぶ
pub fn apply(b: &mut Builder, p: &Plan) {
    let Some(t) = p.genre.sound.lead_layers else {
        return;
    };
    let Some(li) = b.tracks.iter().position(|x| x.name == "lead") else {
        return;
    };
    if p.genre.family == Family::Chip
        && let Track {
            inst: Instrument::Synth(s),
            volume,
            ..
        } = &mut b.tracks[li]
    {
        chip(s, volume, p.seed);
    }
    let (k, body, attack) = choose(t, p.seed, &b.tracks[li].inst);
    if let Some(i) = k {
        let c = &t.cores[i];
        let lead = &mut b.tracks[li];
        (lead.inst, lead.volume) = ((c.inst)(), c.vol);
    }
    let lead = b.tracks[li].clone();
    let layers: Vec<&Layer> = body.iter().copied().chain(attack).collect();
    let (down, up) = lift(body, attack, k.map_or(0.0, |i| t.cores[i].attack_db));
    let n = norm(t, body) * down;
    // 1 回目のドロップの芯の倍率 (`later` の層を除いた組)
    let first: Vec<&Layer> = body.iter().copied().filter(|l| !l.later).collect();
    let n1 = norm(t, &first) * down;
    let first_drop = p.secs.iter().find(|s| s.part == Part::Drop).map(|s| s.at);
    let (fol, lo) = b.defaults.get("lead").copied().unwrap_or((Follow::None, 0));
    let base = t.layer_vol.unwrap_or(lead.volume);
    for l in &layers {
        let mut tr = layer_track(&lead, l, base * n);
        if attack.is_some_and(|a| std::ptr::eq(a, *l)) {
            tr.volume *= up;
        }
        b.track(
            &tr.name,
            tr.inst,
            tr.volume,
            tr.pan,
            tr.fx,
            (fol, lo + l.oct),
        );
        // ドロップ / サビの lead の配置を写す (下支えは写さない)。`copy_notes` と違い、セットアップに掛かる
        // アウフタクトも写す (lead と同じに鳴る層なので、ドロップの頭の 1 小節が抜けて 4 小節の格子から外れないように)
        for mut pl in lead
            .clips
            .iter()
            .filter(|pl| {
                pl.param.is_none()
                    && !crate::compose::stats::is_under(&pl.clip)
                    && p.secs.iter().any(|s| {
                        s.part == Part::Drop
                            && s.at <= pl.at.bar
                            && pl.at.bar < s.end()
                            && !(l.later && Some(s.at) == first_drop)
                    })
            })
            .cloned()
        {
            pl.octave += l.oct;
            b.place(l.track, pl);
        }
    }
    // ドロップ / サビの間だけ芯を下げる (層の無い区間の lead の音量は変えない)。`later` の層がある組は、1 回目の
    // ドロップを層の少ない分だけ下げ方を浅くする (層のトラックの音量は全部の組の値のまま)
    if (n - 1.0).abs() > 1e-3 || (n1 - 1.0).abs() > 1e-3 {
        let vol = |n: f32| (lead.volume * n * 1e4).round() / 1e4;
        let mut on = None;
        for s in &p.secs {
            let want =
                (s.part == Part::Drop).then(|| vol(if Some(s.at) == first_drop { n1 } else { n }));
            if want != on {
                b.hold("lead", "volume", s.at, want.unwrap_or(lead.volume));
            }
            on = want;
        }
    }
}
