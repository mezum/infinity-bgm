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

use super::{adsr, copy_notes, route, synth};
use crate::compose::{Builder, Part, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::{Follow, Genre, Instrument, Track};
use crate::synth::{EnvParams, FilterMode, ModDst, ModSrc, Preset, SynthParams, Wave};

/// 層 1 つ
pub(crate) struct Layer {
    /// トラック名 (`lead_` で始まる)
    pub(crate) track: &'static str,
    /// lead からのオクターブ
    pub(crate) oct: i32,
    /// 芯に対する大きさ (dB)。重ねる層は `LEAD_PHRASE` のソロの RMS の差、アタックの層は 16 分の各音の頭 30 ms の
    /// RMS の差 (`lead_layers_sane`)。アタックの層は短く、曲の RMS にはほぼ足されない (`norm` に数えない)
    pub(crate) db: f32,
    /// 音源の大きさの補正 (音量の倍率)。トラックの音量 = 芯の音量 × `db` × `gain`
    pub(crate) gain: f32,
    pub(crate) inst: fn() -> Instrument,
}

/// 芯の候補 (ジャンルの既存の芯に足すもの)
pub(crate) struct Core {
    pub(crate) inst: fn() -> Instrument,
    /// 既存の芯に対する音量の倍率 (同じフレーズのソロの RMS を揃える)
    pub(crate) gain: f32,
}

/// ジャンルの候補
pub(crate) struct Table {
    /// 足す芯の候補 (既存の芯 = lead のまま、も同じ重みで選ぶ)
    pub(crate) cores: &'static [Core],
    /// 重ねる層の組 (空 = 重ねない)。重複は重み
    pub(crate) bodies: &'static [&'static [&'static Layer]],
    /// アタックの層 (None = 足さない)
    pub(crate) attacks: &'static [Option<&'static Layer>],
    /// 基準の組 (今までの音) の層の寄与 (芯に対するパワーの比の和)。音量はこれと同じ合計に揃える
    pub(crate) base: f32,
    /// 相性の悪い組 (芯の呼び名 `sig`, 重ねる層, アタックの層)
    pub(crate) bad: fn(&str, &[&Layer], Option<&Layer>) -> bool,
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

/// ユーロビート: 左右いっぱいに広げたデチューンの saw (スーパーソー)。頭は芯に任せて少し遅らせる (2 ms)
fn euro_wide() -> Instrument {
    synth(Some(Preset::Supersaw), |s| {
        (s.unison, s.detune, s.detune_shape) = (9, 0.35, 1.45);
        (s.spread, s.uni_mix, s.voices) = (1.0, 1.0, 4);
        adsr(s, 0.002, 0.1, 0.5, 0.1);
        s.filter.cutoff = 7000.0;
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
};
static HOUSE_DBL: Layer = Layer {
    track: "lead_dbl",
    oct: 0,
    db: -6.0,
    gain: 1.38,
    inst: house_rhodes,
};
static HOUSE_PLUCK: Layer = Layer {
    track: "lead_pluck",
    oct: 1,
    db: -8.0,
    gain: 5.25,
    inst: house_ks,
};
static HOUSE_CLICK: Layer = Layer {
    track: "lead_click",
    oct: 0,
    db: -9.0,
    gain: 3.55,
    inst: fm_click,
};

/// 今までのユーロビートのサビの層 (芯より 6 dB 小さい = 音量 0.6 倍)
static EURO_WIDE: Layer = Layer {
    track: "lead_wide",
    oct: 0,
    db: -4.437,
    gain: 1.0,
    inst: euro_wide,
};
static EURO_UP: Layer = Layer {
    track: "lead_oct",
    oct: 1,
    db: -8.0,
    gain: 1.0,
    inst: euro_up,
};
static EURO_PLUCK: Layer = Layer {
    track: "lead_pluck",
    oct: 1,
    db: -9.0,
    gain: 1.29,
    inst: saw_pluck,
};
static EURO_CLICK: Layer = Layer {
    track: "lead_click",
    oct: 0,
    db: -10.0,
    gain: 1.33,
    inst: fm_click,
};

// ---------------------------------------------------------------------------
// 芯の候補
// ---------------------------------------------------------------------------

/// ユーロビートのサビの芯 (`euro_split_riff` が使う今までの芯): 厚いリード (euro_thick_lead) のユニゾンを狭く寄せ
/// (5 声・広がり 0.4)、1 オクターブ上の矩形波 (薄い輝きの層) と 1 オクターブ下の saw (胴) はそのまま。頭は 1 ms で
/// 立ち上げ、フィルタのエンベロープを速く深く (+3 oct、40 ms)、ピッチの落ち (1 オクターブ・30 ms) とノイズのクリック
/// (20 ms) で 1 音ずつ粒を立てる。持続はリフ (`punch` の 0.35) より残す (サビの長い音が痩せない)
pub(crate) fn euro_thick_core() -> Instrument {
    synth(Some(Preset::EuroThickLead), |s| {
        (s.unison, s.detune, s.spread) = (5, 0.15, 0.4);
        (s.osc2_level, s.noise, s.noise_decay) = (0.3, 0.3, 0.02);
        adsr(s, 0.001, 0.05, 0.35, 0.06);
        let f = &mut s.filter;
        (f.cutoff, f.env, f.decay) = (9000.0, 3.0, 0.04);
        route(s, ModSrc::Velocity, ModDst::Cutoff, 0.5);
    })
}

/// 今までの芯の値を書き換える (厚み = 持続のノイズ・ビブラート・頭のデチューンは残す。`euro_sabi_vs_riff`)
fn euro_thick_with(f: fn(&mut SynthParams)) -> Instrument {
    match euro_thick_core() {
        Instrument::Synth(mut s) => {
            f(&mut s);
            Instrument::Synth(s)
        }
        x => x,
    }
}

/// ユーロビートの芯「広い」: saw × 9 を広く (デチューン 0.22・広がり 0.7)
fn euro_core_wide() -> Instrument {
    euro_thick_with(|s| (s.unison, s.detune, s.spread) = (9, 0.22, 0.7))
}

// 見送った芯 (どれも倍音の密度がリフ (euro_sabi_vs_riff) を下回る曲が出た): 上の層を 1 オクターブ上の saw にした
// 「明るい」・25 % のパルスにした「鼻声」・サブを矩形波にした「中空」・euro_hyper_saw / euro_lead から作ったもの
static EURO_CORES: [Core; 1] = [Core {
    inst: euro_core_wide,
    gain: 0.89,
}];

// ---------------------------------------------------------------------------
// ジャンルの表
// ---------------------------------------------------------------------------

fn house_bad(core: &str, _body: &[&Layer], attack: Option<&Layer>) -> bool {
    // ベルの頭 (FM の変調) にクリックを足すと 2〜8 kHz が刺さる
    core.starts_with("FmBell") && name(attack) == "lead_click"
}

fn euro_bad(_core: &str, _body: &[&Layer], _attack: Option<&Layer>) -> bool {
    false
}

static HOUSE: Table = Table {
    cores: &[],
    bodies: &[&[], &[&HOUSE_UP], &[&HOUSE_DBL]],
    attacks: &[None, Some(&HOUSE_PLUCK), Some(&HOUSE_CLICK)],
    base: 0.0,
    bad: house_bad,
};

static EURO: Table = Table {
    cores: &EURO_CORES,
    bodies: &[&[&EURO_WIDE], &[&EURO_WIDE, &EURO_UP]],
    attacks: &[None, Some(&EURO_PLUCK), Some(&EURO_CLICK)],
    base: 0.36,
    bad: euro_bad,
};

pub(crate) fn table(g: Genre) -> Option<&'static Table> {
    match g {
        Genre::House => Some(&HOUSE),
        Genre::Eurobeat => Some(&EURO),
        _ => None,
    }
}

/// 音色の呼び名 (計測用): プリセット (無ければ発振器) と、揺らぎ (`vary`) が変えない作りの違い (ユニゾンの数・
/// サブ・osc2 の波形と音程・パルスのデューティ)。同じプリセットの芯の候補を区別する
pub(crate) fn sig(inst: &Instrument) -> String {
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
    x
}

/// 芯の音量の倍率 (重ねる層を足した分を下げ、基準の組と同じ合計にする)
pub(crate) fn norm(t: &Table, body: &[&Layer]) -> f32 {
    let sum: f32 = body.iter().map(|l| 10f32.powf(l.db / 10.0)).sum();
    ((1.0 + t.base) / (1.0 + sum)).sqrt()
}

/// 芯 (音量 `core_vol`) に重ねる層のトラック (ノート無し)。チェーンは lead と同じで残響を外す
pub(crate) fn layer_track(lead: &Track, l: &Layer, core_vol: f32) -> Track {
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
pub(crate) fn choose(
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
        (body, attack) = (t.bodies[0], None);
    }
    (k, body, attack)
}

/// ドロップ / サビの主旋律に層を重ねる。`sound::instruments` の最後 (`lead_alt` の後、`vary` の前) に呼ぶ
pub(crate) fn apply(b: &mut Builder, p: &Plan) {
    let Some(t) = table(p.genre) else {
        return;
    };
    let Some(li) = b.tracks.iter().position(|x| x.name == "lead") else {
        return;
    };
    let (k, body, attack) = choose(t, p.seed, &b.tracks[li].inst);
    if let Some(i) = k {
        let c = &t.cores[i];
        let lead = &mut b.tracks[li];
        (lead.inst, lead.volume) = ((c.inst)(), lead.volume * c.gain);
    }
    let lead = b.tracks[li].clone();
    let layers: Vec<&Layer> = body.iter().copied().chain(attack).collect();
    let n = norm(t, body);
    let (fol, lo) = b.defaults.get("lead").copied().unwrap_or((Follow::None, 0));
    for l in &layers {
        let tr = layer_track(&lead, l, lead.volume * n);
        b.track(
            &tr.name,
            tr.inst,
            tr.volume,
            tr.pan,
            tr.fx,
            (fol, lo + l.oct),
        );
        copy_notes(b, p, "lead", l.track, &[Part::Drop], None, false);
    }
    // ドロップ / サビの間だけ芯を下げる (層の無い区間の lead の音量は変えない)
    if (n - 1.0).abs() > 1e-3 {
        let v = (lead.volume * n * 1e4).round() / 1e4;
        let mut on = false;
        for s in &p.secs {
            let drop = s.part == Part::Drop;
            if drop && !on {
                b.hold("lead", "volume", s.at, v);
            } else if !drop && on {
                b.hold("lead", "volume", s.at, lead.volume);
            }
            on = drop;
        }
    }
}
