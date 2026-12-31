//! 音作り: パートごとの音源 (プリセット + ADSR・フィルタ・モジュレーションの上書き) とエフェクトチェーン。
//!
//! - チェーンは役割ごとに決めた順 (EQ → 歪み / モジュレーション系 → サイドチェインコンプ → 空間系) で並べる。
//!   方針と各値の根拠は docs/sound_design.md
//! - 曲ごとの個性: 音色の選択 (リード・ベース・コード・アルペジオ) とチェーンの一部 (モジュレーション系の種類、
//!   ディレイタイム、リバーブの大きさ) を、メロディとは別の乱数系列 ("sound") で選ぶ
//! - 低域を持つのはキックとベースだけ (他は `eq` の `hp` で切る)。キックとベースは中央・ドライ
//! - リバーブは負荷が掛かるので 1 曲 6 本まで (クラップ・スネア・パッド・リード・鍵盤・ライザー)。
//!   チップチューンは使わない
//! - サイドチェインは `comp` の `source: kick`。閾値はキックのピーク (≒ 0 dBFS) から、狙いのゲインリダクションを逆算する

// fx! マクロは全フィールドを書いたときも `..Default::default()` を付ける
#![allow(clippy::needless_update)]

use super::{Builder, Family, Plan, Rng};
use crate::GenreDef;
use crate::fx::{Comp, FxSpec};
use crate::score::{Follow, Instrument};
use crate::synth::{
    ChimeDir, DRUM_VARS, DrumKind, DrumKit, DrumParams, EnvParams, FilterMode, LfoParams, ModDst,
    ModRoute, ModSrc, NoiseKind, Preset, SynthParams, Wave,
};
use std::collections::BTreeSet;

/// ジャンルごとの音色の表 ([`super::GenreDef::sound`])
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundDef {
    /// ドラムキット (docs/sound_design.md「ドラムキット」)
    pub kit: DrumKit,
    /// 曲ごとのドラムの音色 (重み, 部品ごとの差し替え)。先頭は `kit` のまま。空は全曲 `kit` ([`kit_part`]。データのジャンルは使わない)
    #[serde(skip)]
    pub kits: &'static [(f64, KitParts)],
    /// キックの音程 ([`kick_inst`])
    pub kick_tune: KickTune,
    /// ウインドチャイム (変わり目の FX) の (棒の数, 音域, 高さ, 120 BPM での余韻, 揺れ) ([`fx_tracks`])
    pub chimes: (u32, f32, f32, f32, f32),
    /// パーカッションの候補 (曲ごとに乱数で 1 つ。[`perc_inst`])
    pub percs: [Perc; 3],
    /// 主旋律とその替えの音色を音量 1・lead のチェーンで `LEAD_PHRASE` を弾いた RMS (dB、`lead_alt_report`)。
    /// 無い音色は替えない ([`lead_unit_db`])
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub lead_db: &'static [(Preset, f32)],
    /// エフェクトのチェーンの型の候補 (sound/chains.rs)
    pub chains: chains::ChainDef,
    /// 主旋律の層の候補 (sound/lead_layers.rs。None は層を足さない)
    #[serde(deserialize_with = "crate::compose::leak::layers")]
    pub lead_layers: Option<&'static lead_layers::Table>,
    /// 強弱 (ベロシティの揺らぎ) の深さ (1 = 既定。sound/expression.rs)
    pub expression: f64,
    /// パッド・コードなどのフィルタを LFO でゆっくり揺らす
    pub filter_lfo: bool,
    /// 自分のオートメーションで動くトラック: 強弱もフィルタの LFO も掛けない
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub steady: &'static [&'static str],
    /// ドラムのトラックの音量・音色 (`drums`)
    pub drum_mix: DrumMix,
    /// スウィング: 量の候補 (8 分の頭から 2 つ目の 16 分までの長さ、1/128 拍単位。32 がストレート) と掛けるトラック (None はストレート。`groove`)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub swing: Option<(&'static [f64], &'static [&'static str])>,
    /// 無音のゴーストキック (`kick_sc`) を曲の半分で置き、キックが抜けるブレイクでもパッドをポンピングさせる
    pub ghost: bool,
    /// 生ドラム寄りに鳴らす種類 (`DrumParams::live`)。シェイカーは金物ではないので含めない
    #[serde(default, deserialize_with = "crate::compose::leak::de")]
    pub live: &'static [DrumKind],
    /// ドラムの部品の相性の悪い変種の組 ((部品, 変種), (部品, 変種))。部品は `drum_vars` の並び (0 kick・1 clap・2 snare・
    /// 3 hat・4 ohat)。後ろの部品を次の変種へずらす。全通りの検査 `drum_var_combos` で見つかったもの: タイト / 短いキックと
    /// 高いスネア・短いハットは頭が重なってピークが標準の組より +1 dB を超える
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub drum_clash: &'static [(DrumPick, DrumPick)],
    /// 音色・チェーンの曲ごとの揺らぎの例外 (sound/vary.rs)
    pub vary: vary::VaryDef,
    /// (トラック, 上限): ユニゾンのデチューン (半音) の上限。低い音域まで鳴る厚い和音のうなりを抑える (揺らぎのあとに掛ける)
    #[serde(default, deserialize_with = "crate::compose::leak::de")]
    pub detune_cap: &'static [(&'static str, f32)],
    /// 主旋律に重ねる 2 声目の音程 (音階の度数、下向き) の試す順。None は音色で決める (`harmonize`)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub lead_harm: Option<&'static [i32]>,
    /// 主旋律の一時的な音色替えの候補 (`lead_alt`)。空は替えない (lead がサビ / ドロップでしか鳴らないジャンル)
    #[serde(deserialize_with = "crate::compose::leak::voices")]
    pub lead_alt: &'static [Voice],
    /// 旧 4 ジャンル (ハウス・トランス・big room・ユーロビート) の音色の型 (None は `Hooks::tracks` で作るか使わない)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub classic: Option<&'static ClassicSound>,
    /// ステップ型 LFO の使い方 (sound/step.rs。データのジャンルは使わない)
    #[serde(skip)]
    pub step: step::StepDef,
    /// リリースカットピアノ (使う曲の割合, 切るトラック。ピアノの音色のときだけ。sound/cut.rs。データのジャンルは使わない)
    #[serde(skip)]
    pub cut: (f64, &'static [&'static str]),
    /// ベースの音の長さの強弱を付ける曲の割合 (sound/bass_len.rs。データのジャンルは使わない)
    #[serde(skip)]
    pub bass_len: f64,
    /// ドロップの直前で 1 つのパートをテープストップさせる曲の割合 (sound/tape.rs。データのジャンルは使わない)
    #[serde(skip)]
    pub tape: f64,
    /// テープストップの範囲: このトラックのある曲だけ、このパートだけ (None = どの曲も、tape.rs の既定のパート)
    #[serde(skip)]
    pub tape_on: Option<(&'static str, &'static [&'static str])>,
    /// ドロップ直前の 1 音残し (docs/sound_design.md): (使う割合, 残すトラックの重み)。使う曲の 1 か所のギャップで、フィルの代わりに
    /// 1 音だけ鳴らす ([`super::form::gaps`]。データのジャンルは使わない)
    #[serde(skip)]
    pub last_note: (f64, &'static [(&'static str, f64)]),
    /// ドロップの和音の刻みを 4・8 小節目だけ変える (compose/chord_turn.rs。データのジャンルは使わない)
    #[serde(skip)]
    pub chord_turn: Option<super::chord_turn::TurnDef>,
    /// 残響の共有 (sound/space.rs)。None はトラックごとのリバーブ・ディレイのまま
    #[serde(default, deserialize_with = "crate::compose::leak::de")]
    pub share: Option<&'static space::ShareDef>,
}

impl SoundDef {
    /// 既定値 (項目を足すときの既定。キット・ドラムの音量・チェーンは仮の値で、ジャンルは書く。ほかは使わない・空・1 倍)
    pub const DEFAULT: SoundDef = SoundDef {
        kit: DrumKit::Basic,
        kits: &[],
        kick_tune: KickTune::Fixed(0.0),
        chimes: (12, 24.0, -4.0, 1.0, 0.3),
        percs: [Perc::NONE; 3],
        lead_db: &[],
        chains: chains::ChainDef::DEFAULT,
        lead_layers: None,
        expression: 1.0,
        filter_lfo: false,
        steady: &[],
        drum_mix: DrumMix::DEFAULT,
        swing: None,
        ghost: false,
        live: &[],
        drum_clash: &[],
        vary: vary::VaryDef::DEFAULT,
        detune_cap: &[],
        lead_harm: None,
        lead_alt: &[],
        classic: None,
        step: step::StepDef::NONE,
        cut: (0.0, &[]),
        bass_len: 0.0,
        tape: 0.0,
        tape_on: None,
        last_note: (0.0, &[]),
        chord_turn: None,
        share: None,
    };
}

/// 旧 4 ジャンルの音色の型 (docs/plugins.md 4.1.19)。曲ごとに候補から乱数で 1 つずつ選ぶ (`choose`・`choose_layers`)
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassicSound {
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub lead: &'static [Lead],
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub bass: &'static [Bass],
    /// アシッドでないパターンに acid が当たったときの代わり (`fit_bass`)
    pub acid_alt: Bass,
    /// コードの候補。リードが `chords_by_lead` のどれかなら、そちらの候補 (リードと同じ鍵盤にしない)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub chords: &'static [Chords],
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub chords_by_lead: &'static [(Lead, &'static [Chords])],
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub arp: &'static [Arp],
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub motion: &'static [Motion],
    /// ホール (パッド・リード) のリバーブの大きさの候補
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub hall: &'static [f32],
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub pad: &'static [Preset],
    /// 高域のパッド (pad2) を重ねる確率
    pub pad2: f64,
    /// ベースをサブとミッドに分けることがある (曲の 4 割)
    pub sub: bool,
    /// ベース (saw のプラック・アシッド) のフィルタを開く (トランス)
    pub bright_bass: bool,
    /// パッドのポンピングの深さ (docs/sound_design.md。big room が最も深く、ユーロビートは浅い)
    pub pump: f32,
    /// saw 系の主役のフィルタを開く (暗めのジャンル。docs/sound_design.md「高域の戻し」)
    pub open_lead: bool,
    /// (音源, 音量): オクターブ上のレイヤー (lead2)・鍵盤 (keys。ブレイクの主題・ヴァースの予告・落ちサビ)・
    /// ロングトーン (vox。ユーロビートの歌メロ代わり、ダンス系はビルド・ブリッジ) の音色。チェーンは共通 (`leads`)
    #[serde(deserialize_with = "crate::compose::leak::track")]
    pub lead2: (Voice, f32),
    #[serde(deserialize_with = "crate::compose::leak::track")]
    pub keys: (Voice, f32),
    #[serde(deserialize_with = "crate::compose::leak::track")]
    pub vox: (Voice, f32),
}

/// 上物の音源: 組み込みのジャンルは関数、データのジャンルは YAML の synth (譜面と同じ書き方。docs/plugins.md 4.1.20 の `TrackDef`)
#[derive(Debug, Clone, Copy)]
pub enum Voice {
    Fn(fn() -> Instrument),
    Data(&'static SynthParams),
}

impl Voice {
    pub fn inst(&self) -> Instrument {
        match self {
            Voice::Fn(f) => f(),
            Voice::Data(p) => Instrument::Synth((*p).clone()),
        }
    }
}

/// 旧 4 ジャンル以外の `choose` の候補。選んだ値は使わない (チップチューンは `chip` が乱数の後半だけ使う)。
/// 候補の数ではなく引く回数で乱数の列が決まるので、どれも 1 つだけ
const NO_CLASSIC: ClassicSound = ClassicSound {
    lead: &[Lead::Supersaw],
    bass: &[Bass::SawPluck],
    acid_alt: Bass::SawPluck,
    chords: &[Chords::Stab],
    chords_by_lead: &[],
    arp: &[Arp::Pluck],
    motion: &[Motion::Chorus, Motion::Flanger, Motion::Phaser],
    hall: &[0.78, 0.85, 0.92],
    pad: &[Preset::Pad],
    pad2: 0.0,
    sub: false,
    bright_bass: false,
    pump: 0.3,
    open_lead: false,
    lead2: (Voice::Fn(unused), 0.0),
    keys: (Voice::Fn(unused), 0.0),
    vox: (Voice::Fn(unused), 0.0),
};

/// `NO_CLASSIC` の埋め草 (`leads` は旧 4 ジャンルでしか呼ばない)
fn unused() -> Instrument {
    synth(None, |_| {})
}

/// 鍵盤の既定: FM エレピ (ハウス・トランス)
pub fn fm_epiano_keys() -> Instrument {
    synth(Some(Preset::FmEpiano), |s| {
        adsr(s, 0.002, 1.0, 0.2, 0.5);
        s.voices = 6;
    })
}

/// 2・4 拍 (clap のトラック) の音
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backbeat {
    Clap,
    /// 太いスネア (高域を少し丸め、ルームを深めに。ダブステップの 3 拍目)
    DubSnare,
    /// ゲートリバーブのスネア (キット retro のスネアがノイズの尾を保って GATE_SEC で切る。シンセウェーブ)
    GatedSnare,
}

/// ドラムのトラックの音量・音色
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrumMix {
    /// キックの音量
    pub kick: f32,
    pub backbeat: Backbeat,
    /// ハットの明るさ (暗いほど高域を削った温かい音)
    pub hat_tone: f32,
    pub hat_vol: f32,
    /// ハットのローパス (Hz。0 = なし)
    pub hat_lp: f32,
    /// オープンハットの音量
    pub ohat_vol: f32,
    /// 909 のハットの 3〜4 kHz の共鳴を削る (ハット・オープンハットを暗く、オープンハットを短く)
    pub notch: bool,
}

impl DrumMix {
    /// 既定値 (uplifting と同じ音量・音色)
    pub const DEFAULT: DrumMix = DrumMix {
        kick: 0.5,
        backbeat: Backbeat::Clap,
        hat_tone: 0.7,
        hat_vol: 0.16,
        hat_lp: 0.0,
        ohat_vol: 0.17,
        notch: false,
    };
}

/// パーカッションの音色 (指定の無い値はドラムの既定値)
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Perc {
    pub kind: DrumKind,
    /// ジャンルのキットで鳴らす (false は既定のキット)
    pub kit: bool,
    pub tune: Option<f32>,
    pub decay: Option<f32>,
    pub tone: Option<f32>,
}

impl Perc {
    pub const NONE: Perc = Perc {
        kind: DrumKind::Tom,
        kit: false,
        tune: None,
        decay: None,
        tone: None,
    };
}

/// キックの音程の決め方
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KickTune {
    /// 候補 (半音) から乱数で
    #[serde(deserialize_with = "crate::compose::leak::de")]
    Pick(&'static [f32]),
    /// キットのキックの終点 (MIDI の音高) から主音の音名へ最短で (±6 半音)
    Root(f32),
    /// 固定 (乱数を引かない)
    Fixed(f32),
}

/// `fx!(Eq { hp: 200.0 })` → `FxSpec::Eq(Eq { hp: 200.0, ..Default::default() })`
/// ジャンルの crate からも `crate::compose::sound::fx` で使う (`#[macro_export]` で crate の根に出し、ここから再公開する)
// `crate::fx` は呼ぶ側の crate の `fx` (ibgm-core の fx。ジャンルの crate も根で `use ibgm_core::fx` している)
#[allow(clippy::crate_in_macro_def)]
#[macro_export]
macro_rules! fx {
    ($t:ident { $($f:ident : $v:expr),* $(,)? }) => {
        // 全部の欄を書いたときの `..Default::default()` は他のモジュール (ジャンルのファイル) から使うと clippy が咎める
        FxSpec::$t({
            #[allow(clippy::needless_update)]
            let x = crate::fx::$t { $($f: $v,)* ..Default::default() };
            x
        })
    };
}
pub use crate::fx;

/// 組み込みのウェーブテーブルのオシレータ (表 `table` = basic・pwm・growl・vowel・sync・clip、位置 0〜1)。
/// [`Builder::osc`] でシンセの差し込み口に差す (docs/osc_plugin.md 5 章)
pub fn wavetable(table: &str, position: f32) -> crate::score::PluginNode {
    use ibgm_sdk::{ParamMap, Value};
    let kind = crate::fx::registry()
        .node("wavetable")
        .expect("組み込みのノード wavetable");
    let mut params = ParamMap::defaults(kind.params());
    for (k, v) in &mut params.0 {
        match *k {
            "table" => *v = Value::Text(table.into()),
            "position" => *v = Value::Num(position),
            _ => {}
        }
    }
    crate::score::PluginNode { kind, params }
}

/// シェイカー (ハウスだけ) の音量
const SHAKER_VOL: f32 = 0.16;

/// サイドチェインの検出元 (キック) のピーク (dBFS)。キックの eq 通過後の実測値
const KICK_PEAK_DB: f32 = 0.0;

pub mod acid;
pub mod bass_len;
pub mod chains;
pub mod cut;
pub mod expression;
pub mod filter_loop;
pub mod lead_layers;
pub mod space;
pub mod step;
pub mod tape;
pub mod uppers;
pub mod vary;

/// キックで `gr` dB 下がるサイドチェインコンプ (閾値は整数 dB に丸める)
pub fn sidechain(gr: f32, ratio: f32, attack: f32, release: f32) -> FxSpec {
    sidechain_from("kick", gr, ratio, attack, release)
}

/// 検出元を指定したサイドチェインコンプ (ゴーストキック `kick_sc` など)
fn sidechain_from(source: &str, gr: f32, ratio: f32, attack: f32, release: f32) -> FxSpec {
    FxSpec::Comp(Comp {
        threshold: (KICK_PEAK_DB - gr / (1.0 - 1.0 / ratio)).round(),
        ratio,
        attack,
        release,
        source: source.into(),
        ..Default::default()
    })
}

/// キックのノート頭で決まった形に下げるダッキング (`depth` = 下げる割合、`release` = 戻るまでの拍)。
/// 持続音 (パッド・サブベース) を拍に合わせて「うねらせる」ときに使う
pub fn duck(source: &str, depth: f32, release: f32) -> FxSpec {
    fx!(Duck {
        source: source.into(),
        depth: depth,
        release: release
    })
}

/// キックと同じ拍に音がある (重なる) ベースのパターン。裏拍だけのパターンはキックと重ならない
pub fn bass_on_kick(pattern: &str) -> bool {
    super::rhythm::on_kick(pattern)
}

/// ベースの音色とパターンの相性: アシッドのパターン (スライド付き) は acid で、acid は他のパターンでは使わない。
/// reese は長い音のパターンだけ (短く刻むと唸りが出ない)
fn fit_bass(g: &'static GenreDef, pattern: &str, bass: Bass) -> Bass {
    match bass {
        _ if pattern == "bass_acid" => Bass::Acid,
        Bass::Acid => g.sound.classic.unwrap_or(&NO_CLASSIC).acid_alt,
        Bass::Reese if !super::rhythm::legato(pattern) => Bass::Growl,
        b => b,
    }
}

// 音色の候補を強制する口 (ibgm-compose の `timbre_gain_report`・`timbre_levels_matched`)。feature `probe` のときだけ。乱数の引き方も、
// 強制しないときの選択も変えない
#[cfg(feature = "probe")]
thread_local! {
    /// (トラック, 候補の番号)。候補の数を超える番号は無視する
    pub static TIMBRE_FORCE: std::cell::RefCell<Option<(String, usize)>> = const { std::cell::RefCell::new(None) };
    /// 作曲の間に通った候補の表: トラック → 候補ごとの音量 (倍率) の値
    pub static TIMBRE_SEEN: std::cell::RefCell<std::collections::BTreeMap<String, Vec<f32>>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// トラック `track` の音色の候補の表 `xs` から、選んだ `i` 番目を取る。`gain` は候補の音量 (倍率) の値。ここを通した表は候補どうしの
/// 大きさを測れる (docs/preset_plan.md 1.4)。先頭が基準 (定番の音色)
pub fn timbre<'a, T>(track: &str, xs: &'a [T], i: usize, gain: impl Fn(&T) -> f32) -> &'a T {
    #[cfg(feature = "probe")]
    let i = {
        TIMBRE_SEEN.with_borrow_mut(|m| m.insert(track.into(), xs.iter().map(&gain).collect()));
        TIMBRE_FORCE.with_borrow(|f| match f {
            Some((t, k)) if t == track && *k < xs.len() => *k,
            _ => i,
        })
    };
    #[cfg(not(feature = "probe"))]
    let _ = (track, gain);
    &xs[i]
}

/// 等確率の [`timbre`]: (音色, 音量の倍率) の表から 1 つ (候補が 1 つなら乱数を引かない)
pub fn pick_timbre<'a, T>(rng: &mut Rng, track: &str, xs: &'a [(T, f32)]) -> &'a (T, f32) {
    let i = if xs.len() == 1 {
        0
    } else {
        rng.below(xs.len())
    };
    timbre(track, xs, i, |x| x.1)
}

/// 重み付きの音色の候補: (プリセット, 重み, 音量, 変え方)。先頭が定番
pub type Alt = (Preset, f64, f32, fn(&mut SynthParams));

/// トラック `track` の音源と音量を、曲ごとに候補の表 `xs` から選ぶ (docs/sound_design.md「曲ごとの vox と lead2」)。
/// 乱数はトラックごとの専用の系列 (`alt:<トラック>`)
pub fn pick_alt(p: &Plan, track: &str, xs: &'static [Alt]) -> (Instrument, f32) {
    let ws: Vec<(usize, f64)> = xs.iter().map(|x| x.1).enumerate().collect();
    let i = *Rng::new(p.seed, &format!("alt:{track}")).weighted(&ws);
    let &(pre, _, vol, shape) = timbre(track, xs, i, |x| x.2);
    (synth(pre, shape), vol)
}

/// 他のジャンルに足したサイの音色の音量の倍率 (同じフレーズのソロの RMS を元の候補に揃える。`new_presets_level_matched`)
pub const PSY_ROLL_GAIN: f32 = 1.51;
pub const PSY_FM_ARP_GAIN: f32 = 0.55;

// ジャンルが足した音色の音量の倍率 (ほかのジャンルも同じ音色に掛けて借りるので共通の表に置く。全ジャンル共通の
// 検査 `new_presets_level_matched` が固定する)。genre/ のファイルから移した (docs/compose_split_plan.md 5.2)

// synthwave
/// 追加の音色の音量の倍率 (`new_preset_report` の同じフレーズのソロの RMS で元の音色に揃える)
pub const SAW_BASS_GAIN: f32 = 1.93;
pub const POLY_PAD_GAIN: f32 = 0.98;
pub const SQUARE_LEAD_GAIN: f32 = 0.76;
pub const POLY_STAB_GAIN: f32 = 1.64;

// deephouse
/// 追加の音色の音量の倍率 (`new_preset_report` の同じフレーズのソロの RMS で元の音色に揃える)
pub const STRING_PAD_GAIN: f32 = 0.79;
pub const CHORD_STAB_GAIN: f32 = 1.88;

// nudisco
/// 追加の音色の音量の倍率 (同じフレーズのソロの RMS で元の音色に揃える。`new_presets_level_matched`)
pub const SYNTH_STAB_GAIN: f32 = 1.41;

// melodicdubstep
/// 追加の音色の音量の倍率 (`new_preset_report` の同じフレーズのソロの RMS で元の音色に揃える)
pub const BELL_KEYS_GAIN: f32 = 1.06;
pub const AIR_PAD_GAIN: f32 = 0.87;

// peaktime
/// 追加の音色の音量の倍率 (`new_preset_report` の同じフレーズのソロの RMS で元の音色に揃える)
pub const PULSE_DRONE_GAIN: f32 = 0.68;
pub const FM_PLUCK_GAIN: f32 = 0.72;
/// サイの 16 分のアシッド (アルペジオの候補) の倍率
pub const PSY_ACID_GAIN: f32 = 0.62;
pub const PERC_STAB_GAIN: f32 = 0.6;

pub fn synth(preset: impl Into<Option<Preset>>, f: impl FnOnce(&mut SynthParams)) -> Instrument {
    let preset = preset.into();
    let mut p = Preset::base(preset);
    p.preset = preset;
    f(&mut p);
    Instrument::Synth(p)
}

pub fn drum(kind: DrumKind, f: impl FnOnce(&mut DrumParams)) -> Instrument {
    let mut p = DrumParams {
        kind,
        ..Default::default()
    };
    f(&mut p);
    Instrument::Drum(p)
}

pub fn delay(time: f32, feedback: f32, mix: f32, lowcut: f32) -> FxSpec {
    fx!(Delay {
        time: time,
        feedback: feedback,
        mix: mix,
        lowcut: lowcut
    })
}

pub fn adsr(s: &mut SynthParams, a: f32, d: f32, su: f32, r: f32) {
    (s.attack, s.decay, s.sustain, s.release) = (a, d, su, r);
}

/// ディレイビブラート (lfo1 → pitch)
pub fn vibrato(s: &mut SynthParams, rate: f32, delay: f32, depth: f32) {
    s.lfo1 = LfoParams {
        rate,
        delay,
        ..Default::default()
    };
    s.mods.retain(|m| m.src != ModSrc::Lfo1);
    s.mods.push(ModRoute {
        src: ModSrc::Lfo1,
        dst: ModDst::Pitch,
        depth,
    });
}

/// ユーロビートのリフ・主旋律のアタック (docs/sound_design.md「主役の聞き取りやすさ」「ユーロビートのリード」): 頭だけ大きく
/// すぐ落とす (D 50 ms で S 0.35 へ) + フィルタエンベロープで頭を明るく (+2.2 oct、40 ms)、リリースは 40 ms までに縮める
/// (サビの 16 分の連打の粒が前の音の尾で埋まらない。2026-12 に D 80 ms・S 0.45・+1.8 oct 60 ms・リリースは音源のまま
/// から変更)。持続が下がる分は音量 `PUNCH_GAIN` で戻す
fn punch(s: &mut SynthParams) {
    (s.attack, s.decay, s.sustain) = (0.001, 0.05, 0.35);
    s.release = s.release.min(0.04);
    s.filter.env = s.filter.env.max(2.2);
    s.filter.decay = 0.04;
}

/// 作曲で使う fm_bell のローパス (Hz)。プリセットの 2.5 kHz (ベル系の高音の対処) から少し開く (高域の戻し。
/// 3.2〜8 kHz の山はテスト `bell_highs` で見る)。プリセットは手書きの譜面が使うので変えない
pub const BELL_LP: f32 = 3500.0;

/// トランス・ユーロビートの saw 系のリードのカットオフの倍率 (+7 半音。docs/sound_design.md「高域の戻し」)
const LEAD_OPEN: f32 = 1.5;

/// リードのホールの残響に入れる高域の上限 (Hz。8 kHz から開いた。高域の戻し)
const LEAD_HALL_HIGHCUT: f32 = 10000.0;

/// `punch` の持続の低下 (S 0.75 前後 → 0.35) を戻す音量の倍率 (+4.9 dB)
const PUNCH_GAIN: f32 = 1.75;

/// リリースの長い音源 (euro_lead 200 ms・supersaw 250 ms) は `punch` で 40 ms に縮めた分の尾も無くなるので、さらに +0.8 dB
const CUT_GAIN: f32 = 1.1;

fn route(s: &mut SynthParams, src: ModSrc, dst: ModDst, depth: f32) {
    s.mods.push(ModRoute { src, dst, depth });
}

/// 揺れ物 (リード・パッド・コードに挿すモジュレーション系)。`choose` で曲ごとに 1 種類選んで全パートに挿し、
/// チェーンの型 (`chains`) が役割ごとに引き直す
#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    Chorus,
    Flanger,
    Phaser,
    /// 左右逆相のトレモロ (チェーンの型 `chains` だけが使う)
    Tremolo,
}

impl Motion {
    /// 量は amount (0〜1) で決める。テンポ同期の遅い揺れ
    fn fx(self, amount: f32) -> FxSpec {
        match self {
            Motion::Chorus => fx!(Chorus {
                sync: 4.0,
                depth: 3.0,
                mix: 0.5 * amount,
                phase: 0.5
            }),
            Motion::Flanger => fx!(Flanger {
                delay: 1.5,
                depth: 2.5,
                feedback: 0.45,
                sync: 16.0,
                mix: 0.4 * amount
            }),
            Motion::Phaser => fx!(Phaser {
                freq: 900.0,
                depth: 1.5,
                feedback: 0.4,
                sync: 8.0,
                mix: 0.5 * amount
            }),
            Motion::Tremolo => fx!(Tremolo {
                depth: ((0.15 + 0.2 * amount) * 100.0).round() / 100.0,
                sync: 1.0,
                phase: 0.5
            }),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lead {
    /// supersaw (トランスの定番)
    Supersaw,
    /// supersaw + 1 オクターブ上の矩形波 + 軽い歪み (big room / ユーロビートのシンセリード)
    SawSquare,
    /// 2 オペレータ FM のブラス風リード (big room)
    FmBrass,
    /// FM エレピ (ハウスのピアノリフ)
    Epiano,
    /// オルガン (ハウス)
    Organ,
    /// FM ベル (ハウス)
    Bell,
    /// supersaw + 1 オクターブ下の saw (トランス)
    Trance,
    /// big room リード (広いデチューン + 矩形波 + 頭のピッチダイブ)
    Bigroom,
    /// ユーロビートの明るい saw リード
    Euro,
    /// ユーロビートのシンセリフ: 強いアタック・短いリリースの supersaw + ノイズ + 歪み
    Hyper,
    /// ユーロビートの厚いリード: saw × 9 + 1 オクターブ下の saw + 頭のピッチの落とし + ノイズ + 歪み (ユーロビートの既定)
    Thick,
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bass {
    /// 鋸歯状波 + サブ、フィルタエンベロープで弾く (ハウス / トランスの裏打ち・ローリング)
    SawPluck,
    /// 303 風
    Acid,
    /// FM ベース
    Fm,
    /// reese (デチューンした 2 本の鋸歯状波 + フェイザー)
    Reese,
    /// 鋸歯状波 + ドライブ (big room)
    SawDrive,
    /// オクターブベース (ユーロビート、鋸歯状波 + 1 オクターブ下の矩形波)
    Octave,
    /// M1 オルガンベース (ハウス)
    HouseOrgan,
    /// FM ベース (ハウス。DX100 / TX81Z 風の頭だけ明るい短いベース)
    HouseFm,
    /// サイの短いプラックのベース (`psy_bass`。トランスのローリングの別案)
    PsyRoll,
    /// ローリングベース (トランス)
    TranceRolling,
    /// 歪ませたミッドベース (big room、8 分でフィルタがうなる)
    Growl,
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chords {
    Stab,
    Organ,
    Epiano,
    /// トランスのゲート: supersaw を短く刻む
    GateSaw,
    /// トランスのゲート: パッド系 (柔らかい)
    GatePad,
    Pluck,
    /// big room の広いプラックコード
    BigroomPluck,
    Brass,
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arp {
    /// トランスのプラック
    Pluck,
    /// 素の pluck (big room)
    EdmPluck,
    Bell,
    /// 撥弦 (ハープ / ギター風)
    Ks,
    /// 三角波の短い減衰
    Tri,
    /// うなる FM のシーケンス (`psy_fm`。トランスのプラックの別案)
    PsyFm,
}

/// 曲ごとの音色とチェーンの選択
struct Sound {
    lead: Lead,
    bass: Bass,
    chords: Chords,
    arp: Arp,
    motion: Motion,
    /// リードのディレイタイム (拍)
    delay: f32,
    /// ホール (パッド・リード) のリバーブの大きさ
    hall: f32,
    /// チップチューン: リードにしゃくり (ピッチスライド) を付ける
    scoop: bool,
    /// チップチューン: ビットクラッシュのビット数
    bits: f32,
    /// パッドの音色 (低め・主役) と、ブレイクと最後のドロップに重ねる高域のパッド (無しもある)
    pad: Preset,
    pad2: Option<Preset>,
    /// ベースをサブ (サイン波、深くダッキング) とミッド (倍音、浅いサイドチェイン) の 2 トラックに分ける
    sub: bool,
    /// 無音のゴーストキック (`kick_sc`) を検出元にして、キックが抜けるブレイクでもパッドをポンピングさせる
    ghost: bool,
}

fn choose(g: &'static GenreDef, rng: &mut Rng) -> Sound {
    let c = g.sound.classic.unwrap_or(&NO_CLASSIC);
    let lead = *rng.pick(c.lead);
    let bass = *rng.pick(c.bass);
    let chords = *rng.pick(
        c.chords_by_lead
            .iter()
            .find(|x| x.0 == lead)
            .map_or(c.chords, |x| x.1),
    );
    let arp = *rng.pick(c.arp);
    let motion = *rng.pick(c.motion);
    Sound {
        lead,
        bass,
        chords,
        arp,
        motion,
        delay: *rng.pick(&[0.75, 0.75, 0.5, 1.5]),
        hall: *rng.pick(c.hall),
        scoop: rng.chance(0.5),
        bits: *rng.pick(&[6.0, 7.0, 8.0]),
        pad: Preset::Pad,
        pad2: None,
        sub: false,
        ghost: false,
    }
}

/// パッドとベースの構成の選択 (既存の選択の乱数列を変えないよう、後から別に引く)
fn choose_layers(g: &'static GenreDef, rng: &mut Rng, sd: &mut Sound) {
    use Preset::*;
    let c = g.sound.classic.unwrap_or(&NO_CLASSIC);
    sd.pad = *rng.pick(c.pad);
    let highs: Vec<Preset> = [AirPad, GlassPad, ChoirPad, StringPad]
        .into_iter()
        .filter(|&x| x != sd.pad)
        .collect();
    sd.pad2 = rng.chance(c.pad2).then(|| *rng.pick(&highs));
    sd.sub = c.sub && rng.chance(0.4);
    sd.ghost = g.sound.ghost && rng.chance(0.5);
}

/// トラックの定義 (名前, 音源, 音量, パン, エフェクト, follow, オクターブ)。
/// 音量は mix_report (tests/reports/sound.rs) の RMS・帯域バランスを見ながら決めた
pub fn define_tracks(b: &mut Builder, p: &Plan) {
    let g = p.genre;
    let mut sd = choose(g, &mut Rng::new(p.seed, "sound"));
    sd.bass = fit_bass(g, p.kit.bass, sd.bass);
    choose_layers(g, &mut Rng::new(p.seed, "layers"), &mut sd);
    let mut kick = drums(b, g, p, &mut Rng::new(p.seed, "kit"));
    for t in &mut b.tracks {
        if let Some((kit, gain)) = kit_part(p, &t.name)
            && let Instrument::Drum(d) = &mut t.inst
        {
            d.kit = kit;
            t.volume *= gain;
            if t.name == "kick" {
                kick = t.inst.clone();
            }
        }
    }
    fx_tracks(b, g, p.bpm);
    if g.family == Family::Chip {
        chip(b, p, &sd);
        return;
    }
    if sd.ghost {
        // ゴーストキック: キックと同じ音色で音量 0。サイドチェインの検出元にだけ使う (配置は compose 側)
        b.track(
            "kick_sc",
            kick,
            0.0,
            0.0,
            vec![fx!(Eq {
                low: 2.0,
                low_freq: 80.0,
                hp: 30.0
            })],
            (Follow::None, 0),
        );
    }
    if let Some(f) = g.hooks.tracks {
        f(b, p, sd.ghost);
        return;
    }
    bass(b, g, &sd, p);
    pad(b, g, &sd);
    chords(b, &sd);
    arp(b, g, &sd);
    leads(b, p, &sd);
}

/// キック (kick と kick_sc で同じ音にする)。big room は曲のキーの主音に合わせて音程を付ける
fn kick_inst(g: &'static GenreDef, p: &Plan, rng: &mut Rng) -> Instrument {
    let chip = g.family == Family::Chip;
    let tune = match g.sound.kick_tune {
        KickTune::Pick(xs) => *rng.pick(xs),
        KickTune::Root(end) => ((p.root as f32 - end + 6.0).rem_euclid(12.0) - 6.0).round(),
        KickTune::Fixed(x) => x,
    };
    drum(DrumKind::Kick, |d| {
        d.kit = g.sound.kit;
        d.tone = if chip { 0.15 } else { 0.5 };
        d.decay = if chip { 0.6 } else { 1.0 };
        d.tune = tune;
        d.var = drum_vars(p)[0];
    })
}

/// ドラムの部品の変種 (docs/sound_design.md「ドラムの部品の変種」): [kick, clap, snare, hat, ohat] を部品ごとの乱数の系列で
/// 独立に選ぶ (旋律・和声・他の音色の系列は変えない)。相性の悪い組 (`SoundDef::drum_clash`) は後ろの部品を次の変種へずらす
pub fn drum_vars(p: &Plan) -> [u8; 5] {
    let mut v = [
        "drum-kick",
        "drum-clap",
        "drum-snare",
        "drum-hat",
        "drum-ohat",
    ]
    .map(|k| Rng::new(p.seed, k).below(DRUM_VARS as usize) as u8);
    for &((a, va), (b, vb)) in p.genre.sound.drum_clash {
        if v[a] == va && v[b] == vb {
            v[b] = (vb + 1) % DRUM_VARS;
        }
    }
    v
}

/// 部品 ([`DRUM_PARTS`] の並び) ごとの (キット, 音量の倍率)。None は `SoundDef::kit` のまま
pub type KitParts = [Option<(DrumKit, f32)>; 5];

/// 変種・キットを選ぶドラムのトラック
pub const DRUM_PARTS: [&str; 5] = ["kick", "clap", "snare", "hat", "ohat"];

/// 曲のドラムの音色 (`SoundDef::kits`) で `track` を差し替えるキットと音量の倍率 (専用の乱数)
pub fn kit_part(p: &Plan, track: &str) -> Option<(DrumKit, f32)> {
    let kits = p.genre.sound.kits;
    let part = DRUM_PARTS.iter().position(|t| *t == track)?;
    if kits.is_empty() {
        return None;
    }
    let ws: Vec<(usize, f64)> = kits.iter().enumerate().map(|(i, k)| (i, k.0)).collect();
    let i = *Rng::new(p.seed, &format!("drum-kit:{}", p.genre.rng_name())).weighted(&ws);
    timbre(track, kits, i, |k| k.1[part].map_or(1.0, |x| x.1)).1[part]
}

/// (部品の番号, 変種)
pub type DrumPick = (usize, u8);

fn drums(b: &mut Builder, g: &'static GenreDef, p: &Plan, rng: &mut Rng) -> Instrument {
    let chip = g.family == Family::Chip;
    let m = &g.sound.drum_mix;
    let kit = g.sound.kit;
    let noise = if chip {
        NoiseKind::Lfsr
    } else {
        NoiseKind::White
    };
    let none = (Follow::None, 0);
    let kick = kick_inst(g, p, rng);
    let [_, cv, sv, hv, ov] = drum_vars(p);
    // キック: サイドチェインの検出元。低域を少し持ち上げ、箱鳴り (350 Hz) を削る。中央・ドライ
    let mut kick_fx = vec![fx!(Eq {
        low: 2.0,
        low_freq: 80.0,
        mid: -3.0,
        mid_freq: 350.0,
        hp: 30.0
    })];
    if chip {
        // チップチューンのキックは DPCM のサンプル風: 7 bit・16 kHz (補間なしのサンプルホールド) で鳴らす。
        // 三角波のチャンネルはベースが使うので、キックは別のチャンネル (DMC) の音にする (docs/sound_design.md「チップチューン」)
        kick_fx.push(fx!(Crush {
            bits: 7.0,
            downsample: 3.0,
            mix: 1.0
        }));
    }
    b.track("kick", kick.clone(), m.kick, 0.0, kick_fx, none);
    // クラップ: 胴鳴りを切ってルームリバーブ
    let room = |mix: f32| {
        fx!(Reverb {
            size: 0.45,
            damp: 0.6,
            mix: mix,
            predelay: 12.0,
            lowcut: 300.0,
            // 8 kHz から開いた (高域の戻し)
            highcut: 12000.0
        })
    };
    if m.backbeat == Backbeat::DubSnare {
        // ダブステップの 3 拍目 (clap のトラック): 太いスネア。高域を少し丸め、ルームを深めに
        b.track(
            "clap",
            drum(DrumKind::Snare, |d| (d.kit, d.tone, d.var) = (kit, 0.5, cv)),
            0.34,
            0.0,
            vec![
                fx!(Eq {
                    hp: 150.0,
                    // -3 → -1.5 (高域の戻し)
                    high: -1.5,
                    high_freq: 7000.0
                }),
                room(0.28),
            ],
            none,
        );
    } else if m.backbeat == Backbeat::GatedSnare {
        // シンセウェーブの 2・4 拍 (clap のトラック): ゲートリバーブのスネア (キット retro のスネアがノイズの尾を
        // 保って GATE_SEC で切る)。小さいルームで尾をなじませる
        b.track(
            "clap",
            drum(DrumKind::Snare, |d| {
                (d.kit, d.tone, d.var) = (kit, 0.55, cv)
            }),
            0.3,
            0.0,
            vec![
                fx!(Eq {
                    hp: 150.0,
                    mid2: -3.0,
                    mid2_freq: 5000.0
                }),
                room(0.18),
            ],
            none,
        );
    } else {
        b.track(
            "clap",
            drum(DrumKind::Clap, |d| (d.kit, d.var) = (kit, cv)),
            0.32,
            0.0,
            vec![fx!(Eq { hp: 200.0 }), room(0.2)],
            none,
        );
    }
    // スネア: HPF (ビルドで開く) → ルームリバーブ (ビルドで深くする)
    b.track(
        "snare",
        drum(DrumKind::Snare, |d| {
            d.tone = 0.6;
            d.noise = noise;
            d.kit = kit;
            d.var = sv;
        }),
        if chip { 0.3 } else { 0.26 },
        0.0,
        if chip {
            vec![super::filter(FilterMode::Hp, 150.0)]
        } else {
            vec![super::filter(FilterMode::Hp, 200.0), room(0.15)]
        },
        none,
    );
    // ハット: 低域を切り、刺さる帯域を少し抑え、ノートごとに左右へ交互に振る
    b.track(
        "hat",
        drum(DrumKind::Hat, |d| {
            // チップのハットは時々 LFSR の短周期モード (金属的)
            d.noise = if chip && rng.chance(0.4) {
                NoiseKind::Metal
            } else {
                noise
            };
            // ハウスは少し暗く (90 年代のハウスのハットは高域を削った温かい音。docs/sound_design.md「ハウス」)
            // テクノも暗め (909 のハットの 3〜4 kHz の共鳴を削る。docs/sound_design.md「テクノ」)
            // ダブステップも暗め (4 kHz 以上を出しすぎない)
            // (高域の戻しで 10 kHz のシェルフのカットを外した。テクノは外さない。tone・ローパスはハットの重心の型
            // (`pianohouse_sound` 10.5 kHz 以下・`peaktime_sound` 9 kHz 以下) のためそのまま)
            d.tone = m.hat_tone;
            d.attack = 0.001;
            d.kit = kit;
            d.var = hv;
        }),
        m.hat_vol,
        0.15,
        vec![
            fx!(Eq {
                hp: 500.0,
                high: if m.notch { -2.0 } else { 0.0 },
                high_freq: 10000.0,
                lp: m.hat_lp,
                mid2: if m.notch { -3.0 } else { 0.0 },
                mid2_freq: if m.notch { 3500.0 } else { 2500.0 }
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.25
            }),
        ],
        none,
    );
    b.track(
        "ohat",
        // ユーロビートは 16 分 1 つ分で切れる短いオープン (C C O - の休みを聞かせる。-20 dB まで約 110 ms)
        drum(DrumKind::OpenHat, |d| {
            // (148 BPM で決めた長さ。速いテンポでも 16 分 1 つに収まるよう縮める)
            d.decay = if g.family == Family::Euro {
                0.25 * (148.0 / p.bpm as f32).min(1.0)
            } else if m.notch {
                0.45
            } else {
                0.5
            };
            d.noise = noise;
            d.kit = kit;
            d.var = ov;
        }),
        // ディープハウスの裏のオープンハットは弱く (ベロシティ 70 相当。docs/new_genres.md 4.4)
        m.ohat_vol,
        -0.2,
        vec![fx!(Eq {
            hp: 400.0,
            lp: if m.notch { 13000.0 } else { 0.0 },
            mid2: if m.notch { -3.0 } else { 0.0 },
            mid2_freq: if m.notch { 3500.0 } else { 2500.0 }
        })],
        none,
    );
    // パーカッション: ノートごとにランダムなパン + 短いディレイで隙間を埋める
    b.track(
        "perc",
        perc_inst(g, rng),
        0.16,
        0.0,
        vec![
            fx!(Eq { hp: 150.0 }),
            fx!(Notepan { depth: 0.6 }),
            fx!(Delay {
                time: 0.75,
                feedback: 0.25,
                mix: 0.15,
                lowcut: 300.0
            }),
        ],
        none,
    );
    // シェイカー (ハウス): 柔らかい立ち上がり (粒が擦れる) と少し長い減衰、ハットより低い帯域。キックで軽く揺らす (docs 1.7)
    b.track(
        "shaker",
        drum(DrumKind::Hat, |d| {
            (d.tone, d.decay, d.attack) = (0.35, 1.4, 0.004);
            d.kit = kit;
        }),
        SHAKER_VOL,
        -0.35,
        vec![
            fx!(Eq {
                hp: 600.0,
                lp: 9000.0
            }),
            sidechain(3.0, 3.0, 1.0, 100.0),
        ],
        none,
    );
    b.track(
        "crash",
        drum(DrumKind::Crash, |d| {
            d.noise = noise;
            d.kit = kit;
        }),
        0.18,
        -0.15,
        vec![fx!(Eq { hp: 300.0 }), fx!(Width { amount: 1.4 })],
        none,
    );
    // ライザー: フェイザーの掃引 (ビルドで freq をオートメーション) → ディレイ → 大きいリバーブ
    b.track(
        "riser",
        drum(DrumKind::Riser, |_| {}),
        0.16,
        0.0,
        vec![
            fx!(Eq { hp: 300.0 }),
            fx!(Phaser {
                freq: 600.0,
                depth: 0.5,
                feedback: 0.6,
                sync: 2.0,
                mix: 0.5
            }),
            fx!(Delay {
                time: 0.5,
                feedback: 0.3,
                mix: 0.2,
                lowcut: 400.0
            }),
            fx!(Reverb {
                size: 0.9,
                mix: 0.3,
                predelay: 20.0,
                lowcut: 300.0
            }),
        ],
        none,
    );
    // ダウンリフター: リバーブの代わりにディレイで尾を引かせる (リバーブの本数を抑える)
    b.track(
        "fall",
        drum(DrumKind::Fall, |_| {}),
        0.14,
        0.0,
        vec![
            fx!(Eq { hp: 200.0 }),
            fx!(Delay {
                time: 1.0,
                feedback: 0.45,
                mix: 0.35,
                lowcut: 300.0
            }),
            fx!(Width { amount: 1.5 }),
        ],
        none,
    );
    kick
}

/// リバースシンバルの膨らみのカーブ (DrumParams::swell)
pub const REV_SWELL: f32 = 3.0;

/// 変わり目の FX の尾: ディレイ
pub fn tail(time: f32, mix: f32) -> FxSpec {
    fx!(Delay {
        time: time,
        feedback: 0.35,
        mix: mix,
        lowcut: 300.0
    })
}
/// 合いの手の音 (`Hooks::orch`): 90 年代のレイヴ / トランスのスタブ (ORCH5 のオーケストラヒット)
pub fn rave_orch(b: &mut Builder) {
    // big room・トランス: 展開の直前の合いの手 (transition::orch_fills) だけ。90 年代のレイヴ / トランスのスタブ (ORCH5 の
    // サンプルそのもの) として同じ音源と crush を使う。中域の持ち上げ (mid2) は無し。1 発の RMS はユーロビートと同じくらい
    b.track(
        "orch",
        synth(Some(Preset::OrchHit), |_| {}),
        0.14,
        0.0,
        vec![
            fx!(Crush {
                bits: 8.0,
                downsample: 2.0,
                mix: 0.5
            }),
            fx!(Eq {
                hp: 70.0,
                lp: 5000.0
            }),
            sidechain(3.0, 4.0, 2.0, 100.0),
            tail(0.75, 0.15),
        ],
        (Follow::Chord, 0),
    );
}

/// 変わり目の FX のトラック (配置は transition.rs)。リバーブは使わない (1 曲のリバーブの本数を増やさない):
/// 逆再生はそれ自体が膨らむ形なので幅だけ、インパクト・リフターはディレイで尾を引かせる。
/// チップチューンは LFSR ノイズのスイープだけ
fn fx_tracks(b: &mut Builder, g: &'static GenreDef, bpm: f64) {
    let none = (Follow::None, 0);
    let kit = g.sound.kit;
    if g.family == Family::Chip {
        for (name, kind) in [
            ("chip_sweep", DrumKind::Riser),
            ("chip_fall", DrumKind::Fall),
        ] {
            b.track(
                name,
                drum(kind, |d| d.noise = NoiseKind::Lfsr),
                0.12,
                0.0,
                vec![
                    fx!(Eq { hp: 300.0 }),
                    fx!(Crush {
                        bits: 6.0,
                        mix: 0.4
                    }),
                ],
                none,
            );
        }
        return;
    }
    // リバースシンバル: クラッシュを逆再生。長さは 2 拍〜4 小節 (transition.rs の rev_lens) なので、どの長さでも同じ形に
    // なるよう膨らみのカーブ (swell: 位置 x で x^3 倍、減衰は音長ぶん伸ばす) で後半に立ち上げる。前半はほぼ聞こえず (30% で -34 dB)、
    // 中盤からなめらかに大きくなる (以前の 1.5 は頭で急に立ち上がり、半分で -12 dB と前半から聞こえていた)
    b.track(
        "rev_crash",
        drum(DrumKind::Crash, |d| {
            (d.kit, d.reverse, d.decay, d.swell) = (kit, true, 3.0, REV_SWELL)
        }),
        0.2,
        0.1,
        vec![
            fx!(Eq {
                hp: 300.0,
                high: -2.0,
                high_freq: 9000.0
            }),
            fx!(Width { amount: 1.5 }),
        ],
        none,
    );
    // リバースキック: 減衰を長くしたキックを逆再生 (サブの膨らみが吸い込むように立ち上がる)
    b.track(
        "rev_kick",
        drum(DrumKind::Kick, |d| {
            (d.kit, d.reverse, d.decay) = (kit, true, 2.5)
        }),
        0.3,
        0.0,
        vec![fx!(Eq {
            hp: 40.0,
            mid: -3.0,
            mid_freq: 350.0
        })],
        none,
    );
    b.track(
        "rev_clap",
        drum(DrumKind::Clap, |d| {
            (d.kit, d.reverse, d.decay) = (kit, true, 4.0)
        }),
        0.22,
        0.0,
        vec![fx!(Eq { hp: 300.0 }), fx!(Width { amount: 1.3 })],
        none,
    );
    b.track(
        "uplift",
        drum(DrumKind::Uplifter, |_| {}),
        0.1,
        0.0,
        vec![fx!(Eq { hp: 250.0 }), fx!(Width { amount: 1.4 })],
        none,
    );
    // インパクト: 低域のヒットに 1 拍のディレイで尾を付ける
    b.track(
        "impact",
        drum(DrumKind::Impact, |_| {}),
        0.3,
        0.0,
        vec![
            fx!(Eq {
                hp: 25.0,
                lp: 8000.0
            }),
            tail(1.0, 0.2),
        ],
        none,
    );
    // サブドロップ: キックとぶつかる帯域なのでキックで軽くダッキング
    b.track(
        "subdrop",
        drum(DrumKind::SubDrop, |_| {}),
        0.3,
        0.0,
        vec![
            fx!(Eq {
                hp: 25.0,
                lp: 200.0
            }),
            duck("kick", 0.5, 0.5),
        ],
        none,
    );
    b.track(
        "downlift",
        drum(DrumKind::Downlifter, |_| {}),
        0.1,
        0.0,
        vec![
            fx!(Eq { hp: 200.0 }),
            tail(1.0, 0.3),
            fx!(Width { amount: 1.5 }),
        ],
        none,
    );
    // 空いている境界の短いスイープ (transition::space。値の無いジャンルはトラックも作らない): バンドパスのノイズの掃引を
    // 5 度上げて (600 Hz〜12 kHz) 1 小節で。リバーブの代わりにディレイの尾 (1 曲のリバーブの本数を増やさない)
    if g.space.is_some() {
        for (name, kind, time) in [
            ("riser_short", DrumKind::Riser, 0.5),
            ("fall_short", DrumKind::Fall, 0.75),
        ] {
            b.track(
                name,
                drum(kind, |d| d.tune = 7.0),
                0.1,
                0.0,
                vec![
                    fx!(Eq { hp: 400.0 }),
                    tail(time, 0.25),
                    fx!(Width { amount: 1.4 }),
                ],
                none,
            );
        }
    }
    // 展開の直前の合いの手 (transition::orch_fills) の音 (無いジャンルは合いの手も無い)
    if let Some(f) = g.hooks.orch {
        f(b);
    }
    // ウインドチャイム: 上昇 (小節頭に向けて鳴らす) と下降 (小節頭から)。棒の数・音域・高さ・余韻をジャンルで変える
    // 高さは以前 (house -2 / trance 0 / big room 2 / techno -5 / deep house -4 / euro 3) から 4 半音下げた (一番高い棒が 4〜6 kHz に収まり、
    // 耳に痛い 6 kHz 以上に基音が出ない)。余韻 (decay) は 120 BPM での値で、テンポに反比例させる (粒の終わりから -40 dB まで約 1 小節)
    let (grains, range, tune, decay, jitter) = g.sound.chimes;
    // 譜面に書く値なので 2 桁に丸める
    let decay = (decay * (12_000.0 / bpm) as f32).round() / 100.0;
    for (name, dir) in [("chime_up", ChimeDir::Up), ("chime_down", ChimeDir::Down)] {
        b.track(
            name,
            // tone 0.3: 上のモード (2.756 / 5.404 倍。4 kHz 以上に出る) を既定の 6 割に (ベル系の高音が耳に痛くないように)
            drum(DrumKind::WindChime, |d| {
                (d.grains, d.range, d.tune, d.decay, d.jitter, d.dir, d.tone) =
                    (grains, range, tune, decay, jitter, dir, 0.3)
            }),
            if g.family == Family::Euro { 0.15 } else { 0.22 },
            0.0,
            // 高域を抑え (6 kHz のローパスと 5 kHz を中心に 3〜8 kHz を -6 dB)、ディレイの代わりに長めのリバーブで粒をなじませる。
            // リバーブは eq の後なので高域は既に削れている。damp 0.5 で尾を少し暗くする
            vec![
                fx!(Eq {
                    hp: 1200.0,
                    lp: 6000.0,
                    mid2: -6.0,
                    mid2_freq: 5000.0,
                    mid2_q: 0.7
                }),
                fx!(Reverb {
                    size: 0.8,
                    damp: 0.5,
                    mix: 0.4,
                    predelay: 20.0,
                    lowcut: 1500.0
                }),
                fx!(Width { amount: 1.5 }),
            ],
            none,
        );
    }
}

/// パーカッション (ジャンルごとの候補からシードで選ぶ)
fn perc_inst(g: &'static GenreDef, rng: &mut Rng) -> Instrument {
    let d = &g.sound;
    let x = d.percs[rng.below(3)];
    drum(x.kind, |p| {
        if x.kit {
            p.kit = d.kit;
        }
        if let Some(v) = x.tune {
            p.tune = v;
        }
        if let Some(v) = x.decay {
            p.decay = v;
        }
        if let Some(v) = x.tone {
            p.tone = v;
        }
    })
}

/// チップチューン: 2A03 風 (パルス 2 本 + 三角波 + ノイズ)。リバーブとサイドチェインは使わず、
/// ビットクラッシュ・短いエコー・ビブラート・パン (Pulse1 左 / Pulse2 右) で作る (docs 5.7)
fn chip(b: &mut Builder, p: &Plan, sd: &Sound) {
    let lo = p.lead_oct;
    // PWM の変種 (別の乱数系列で引くので、他の選択は変わらない): リードは LFO の PWM、アルペジオは発音ごとの
    // デューティ掃引、Pulse2 はノートごとの段階的なデューティ切り替え。半分前後の曲で使う
    let mut pr = Rng::new(p.seed, "chip-pwm");
    let lead = *pr.pick(&[Preset::ChipLead, Preset::ChipPwmLead]);
    let arp = *pr.pick(&[Preset::ChipPulse12, Preset::ChipPwmSweep]);
    let p2 = if pr.chance(0.4) {
        Preset::ChipDutyCycle
    } else {
        Preset::ChipSquare
    };
    b.track(
        "tri",
        synth(Some(Preset::ChipTri), |s| {
            s.voices = 1;
            adsr(s, 0.002, 0.1, 0.9, 0.02);
        }),
        0.39,
        0.0,
        vec![fx!(Eq { hp: 35.0 })],
        (Follow::Root, -1),
    );
    let echo = fx!(Delay {
        time: sd.delay.min(0.75),
        feedback: 0.25,
        mix: 0.18,
        pingpong: false,
        // 実機のエコーは別のチャンネルで小さく鳴らし直すだけ (こもらない)
        damp: 0.0
    });
    b.track(
        "lead",
        synth(Some(lead), |s| {
            s.voices = 2;
            adsr(s, 0.001, 0.12, 0.75, 0.04);
            vibrato(s, 6.0, 0.18, if sd.scoop { 0.25 } else { 0.35 });
            if sd.scoop {
                // 発音の瞬間に下からしゃくり上げる
                s.env2 = EnvParams {
                    attack: 0.001,
                    decay: 0.04,
                    sustain: 0.0,
                    release: 0.02,
                };
                route(s, ModSrc::Env2, ModDst::Pitch, -1.0);
            }
        }),
        0.18,
        -0.2,
        vec![
            fx!(Crush {
                bits: sd.bits,
                mix: 0.35
            }),
            echo,
        ],
        (Follow::None, lo),
    );
    b.track(
        "pulse2",
        synth(Some(p2), |s| {
            s.voices = 2;
            adsr(s, 0.001, 0.12, 0.6, 0.04);
            vibrato(s, 6.0, 0.25, 0.2);
        }),
        0.08,
        0.3,
        vec![fx!(Crush {
            bits: sd.bits,
            mix: 0.35
        })],
        (Follow::None, lo),
    );
    b.track(
        "arp",
        synth(Some(arp), |s| {
            s.voices = 4;
            adsr(s, 0.001, 0.08, 0.5, 0.03);
        }),
        0.07,
        0.0,
        vec![
            fx!(Crush {
                bits: sd.bits - 1.0,
                downsample: 2.0,
                mix: 0.5
            }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.4
            }),
        ],
        (Follow::Chord, 0),
    );
}

fn bass(b: &mut Builder, g: &'static GenreDef, sd: &Sound, p: &Plan) {
    let c = g.sound.classic.unwrap_or(&NO_CLASSIC);
    // 低域の整理: 35 Hz 以下を切り、300 Hz の濁りを削る。サブを分けるときはミッドの基音 (110 Hz 以下) を切る
    let hp_mid = if sd.sub { 110.0 } else { 0.0 };
    let tidy = |hp: f32| {
        fx!(Eq {
            hp: hp.max(hp_mid),
            mid: -3.0,
            mid_freq: 300.0
        })
    };
    // サイドチェイン: リリースはテンポに合わせる。キックと同じ拍に音があるパターンは 1 拍の 0.35 倍
    // (時定数。次のキックまでに 95% 戻る) で深く、裏拍のパターンはキックと重ならないので浅く短く。
    // サブを分けたときのミッドは浅め (倍音はキックの帯域とあまり重ならない)
    // (リリースは SOUND_BPM での値で書き、compose.rs でテンポに合わせて伸縮する)
    let beat_ms = 60_000.0 / super::SOUND_BPM as f32;
    let on_kick = bass_on_kick(p.kit.bass);
    let sc = |gr: f32| {
        let gr = if sd.sub { gr * 0.5 } else { gr };
        if on_kick {
            sidechain(gr + 2.0, 8.0, 1.0, (0.35 * beat_ms).round())
        } else {
            sidechain(gr * 0.6, 8.0, 1.0, (0.25 * beat_ms).round())
        }
    };
    let (inst, vol, fx) = match sd.bass {
        Bass::SawPluck => (
            synth(None, |s| {
                (s.osc, s.voices, s.sub) = (Wave::Saw, 1, 0.5);
                adsr(s, 0.003, 0.15, 0.5, 0.05);
                let f = &mut s.filter;
                (f.mode, f.reso, f.env, f.decay) = (FilterMode::Lp, 0.3, 2.5, 0.12);
                f.cutoff = if c.bright_bass { 420.0 } else { 380.0 };
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.8);
            }),
            0.28,
            vec![
                fx!(Drive {
                    amount: 2.0,
                    mix: 0.3
                }),
                tidy(35.0),
                sc(10.0),
            ],
        ),
        Bass::Acid => (
            synth(Some(Preset::Acid), |s| {
                adsr(s, 0.002, 0.25, 0.5, 0.05);
                s.sub = 0.4;
                // トランスのアシッドはやや明るく、レゾナンスを抑えて長めに鳴らす (ローリングの代わり)
                if c.bright_bass {
                    (s.filter.cutoff, s.filter.reso, s.decay) = (420.0, 0.75, 0.3);
                } else {
                    s.filter.cutoff = 320.0;
                }
            }),
            0.25,
            vec![
                fx!(Drive {
                    amount: 3.0,
                    mix: 0.5
                }),
                tidy(40.0),
                sc(9.0),
                fx!(Delay {
                    time: 0.75,
                    feedback: 0.3,
                    mix: 0.12,
                    lowcut: 500.0
                }),
            ],
        ),
        Bass::Fm => (
            // 裏打ちの 8 分を短く切る (ゲート 50 % 前後。D 0.25・S 0.6 では 8 分の裏が次の表まで伸びて刻みがぼやけた)。
            // 持続が下がる分は音量で戻す
            synth(Some(Preset::FmBass), |s| {
                adsr(s, 0.001, 0.12, 0.4, 0.03);
            }),
            0.34,
            vec![tidy(35.0), sc(9.0)],
        ),
        Bass::Reese => (
            synth(Some(Preset::Reese), |s| {
                adsr(s, 0.005, 0.2, 1.0, 0.08);
                s.filter.cutoff = 800.0;
                s.filter.env = 1.0;
                s.filter.decay = 0.2;
            }),
            0.25,
            vec![
                fx!(Drive {
                    amount: 3.0,
                    mix: 0.5
                }),
                fx!(Eq {
                    hp: 35.0,
                    lp: 5000.0
                }),
                fx!(Phaser {
                    sync: 8.0,
                    depth: 1.0,
                    mix: 0.3
                }),
                sc(12.0),
            ],
        ),
        Bass::SawDrive => (
            synth(None, |s| {
                (s.osc, s.voices, s.sub) = (Wave::Saw, 1, 0.5);
                adsr(s, 0.003, 0.15, 0.5, 0.05);
                let f = &mut s.filter;
                (f.mode, f.cutoff, f.reso, f.env, f.decay) =
                    (FilterMode::Lp, 600.0, 0.3, 2.5, 0.12);
            }),
            0.26,
            vec![
                fx!(Drive {
                    amount: 3.0,
                    mix: 0.5
                }),
                tidy(35.0),
                sc(12.0),
            ],
        ),
        // M1 オルガンベース: 5 度 + 1 オクターブ上 (+19 半音) の矩形波を薄く足してドローバー風の倍音にし、ローパスを
        // 低めに、発音の頭に短いノイズのクリック (オルガンのキークリック)。減衰は短めで歯切れ良く
        Bass::HouseOrgan => (
            synth(Some(Preset::HouseOrganBass), |s| {
                adsr(s, 0.002, 0.2, 0.45, 0.05);
                (s.osc2_level, s.osc2_pitch) = (0.14, 19.0);
                (s.noise, s.noise_decay) = (0.12, 0.006);
                s.filter.cutoff = 900.0;
            }),
            0.3,
            vec![tidy(35.0), sc(9.0)],
        ),
        Bass::HouseFm => (
            synth(Some(Preset::HouseFmBass), |s| {
                adsr(s, 0.001, 0.22, 0.3, 0.04);
            }),
            0.3,
            vec![tidy(35.0), sc(9.0)],
        ),
        Bass::TranceRolling => (
            synth(Some(Preset::TranceRollingBass), |s| {
                adsr(s, 0.002, 0.14, 0.4, 0.03);
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.8);
            }),
            0.27,
            vec![
                fx!(Drive {
                    amount: 1.5,
                    mix: 0.25
                }),
                tidy(35.0),
                sc(10.0),
            ],
        ),
        // サイの短いプラック: キックの間で切れる短い音なのでドライブは浅く。音量はトランスのローリングに揃える
        Bass::PsyRoll => (
            synth(Some(Preset::PsyBass), |_| {}),
            0.27 * PSY_ROLL_GAIN,
            vec![
                fx!(Drive {
                    amount: 1.5,
                    mix: 0.2
                }),
                tidy(35.0),
                sc(8.0),
            ],
        ),
        Bass::Growl => (
            synth(Some(Preset::BigroomGrowl), |s| {
                adsr(s, 0.003, 0.2, 0.9, 0.06);
            }),
            0.19,
            vec![
                fx!(Drive {
                    amount: 4.0,
                    mix: 0.6
                }),
                fx!(Eq {
                    hp: hp_mid.max(35.0),
                    lp: 6000.0,
                    mid: -3.0,
                    mid_freq: 300.0
                }),
                sc(12.0),
            ],
        ),
        Bass::Octave => (
            synth(Some(Preset::EuroBass), |s| {
                adsr(s, 0.001, 0.1, 0.35, 0.03);
            }),
            0.28,
            // ユーロビートのサイドチェインは浅め (docs 4.7)。裏打ちはキックと重ならないので他と同じ浅い設定
            vec![
                tidy(40.0),
                if on_kick {
                    sidechain(6.0, 4.0, 1.0, (0.3 * beat_ms).round())
                } else {
                    sc(10.0)
                },
            ],
        ),
    };
    // 長い音のパターン (持続音・付点 4 分) は低域のエネルギーが多いので 2 dB 下げる
    let vol = if super::rhythm::legato(p.kit.bass) {
        vol * 0.8
    } else {
        vol
    };
    b.track("bass", inst, vol, 0.0, fx, (Follow::Root, -2));
    if sd.sub {
        // サブベース: サイン波で最低域だけを持ち、キックのノート頭で深く下げて 1 拍かけて戻す (うねり)。
        // 倍音が無いので drive や EQ のブーストは掛けない
        b.track(
            "sub",
            synth(Some(Preset::SubBass), |s| {
                adsr(s, 0.005, 0.2, 1.0, 0.08);
                s.voices = 1;
            }),
            0.24,
            0.0,
            vec![
                fx!(Eq {
                    hp: 30.0,
                    lp: 200.0
                }),
                duck("kick", 0.85, 0.8),
            ],
            (Follow::Root, -2),
        );
    }
}

/// パッド: EQ で低域を整理 → 揺れ物 → サイドチェイン → ホール → ステレオ幅。
/// 音色は曲ごとに選ぶ (warm / strings / choir / sweep / dark / PWM / 素の pad)。サイドチェインはキックの
/// ノート頭で決まった形に下げる duck (持続音を拍に合わせてうねらせる)。深さはジャンルで変える。
/// ブレイクと最後のドロップには高域のパッド (pad2: air / glass / choir / strings) を重ねる。
/// オートメーション: filter.cutoff (セクションごと)、fx.reverb.mix (ブレイクで深く)、fx.width.amount
fn pad(b: &mut Builder, g: &'static GenreDef, sd: &Sound) {
    let src = if sd.ghost { "kick_sc" } else { "kick" };
    let depth = g.sound.classic.unwrap_or(&NO_CLASSIC).pump;
    b.track(
        "pad",
        synth(Some(sd.pad), |s| {
            if sd.pad == Preset::Pad {
                adsr(s, 0.5, 1.0, 0.8, 1.0);
                s.filter.cutoff = 3000.0;
            }
            s.voices = 6;
        }),
        0.14,
        0.0,
        vec![
            fx!(Eq {
                hp: 180.0,
                low: -3.0,
                low_freq: 250.0
            }),
            sd.motion.fx(0.8),
            fx!(Reverb {
                size: sd.hall,
                mix: 0.28,
                predelay: 30.0,
                lowcut: 200.0,
                highcut: 7000.0
            }),
            // ダッキングはリバーブの後に掛けて、残響ごとポンピングさせる (前に掛けると残響で埋まって効かない)
            duck(src, depth, 0.9),
            fx!(Width { amount: 1.3 }),
        ],
        (Follow::ChordNear, 0),
    );
    if let Some(p2) = sd.pad2 {
        // 高域のパッド: 低域をしっかり切って 1 オクターブ上で鳴らす。リバーブの本数を増やさないよう、
        // 長いリリースとコーラス・幅で広げる
        b.track(
            "pad2",
            synth(Some(p2), |s| s.voices = 6),
            0.08,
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
                duck(src, depth * 0.7, 0.9),
                fx!(Width { amount: 1.6 }),
            ],
            (Follow::ChordNear, 1),
        );
    }
}

fn chords(b: &mut Builder, sd: &Sound) {
    let hp = |f: f32| fx!(Eq { hp: f });
    let echo = |mix: f32| {
        fx!(Delay {
            time: 0.75,
            feedback: 0.3,
            mix: mix,
            lowcut: 400.0
        })
    };
    let (inst, vol, fx) = match sd.chords {
        // ハウスのスタブ: 揺れ物 (フランジャー等) を薄く、キックで揺らす、付点 8 分のディレイ
        Chords::Stab => (
            synth(Some(Preset::HouseStab), |s| {
                adsr(s, 0.002, 0.22, 0.1, 0.12);
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.6);
            }),
            0.12,
            vec![
                hp(200.0),
                sd.motion.fx(0.7),
                sidechain(5.0, 4.0, 2.0, 150.0),
                echo(0.15),
            ],
        ),
        Chords::Organ => (
            synth(Some(Preset::HouseOrgan), |s| {
                adsr(s, 0.002, 0.3, 0.7, 0.08);
                s.voices = 8;
            }),
            0.08,
            vec![
                fx!(Eq {
                    hp: 200.0,
                    mid2: -2.0,
                    mid2_freq: 500.0
                }),
                // ロータリー風の揺れ (左右逆相のトレモロ = オートパン)
                fx!(Tremolo {
                    depth: 0.25,
                    sync: 0.5,
                    phase: 0.5
                }),
                sidechain(5.0, 4.0, 2.0, 150.0),
                echo(0.12),
            ],
        ),
        Chords::Epiano => (
            synth(Some(Preset::HousePiano), |s| {
                adsr(s, 0.001, 0.8, 0.15, 0.25);
            }),
            0.14,
            vec![
                hp(180.0),
                fx!(Tremolo {
                    depth: 0.3,
                    sync: 1.0,
                    phase: 0.5
                }),
                sidechain(5.0, 4.0, 2.0, 150.0),
                echo(0.15),
            ],
        ),
        // トランスのゲート: 短く刻むので空間系は入れず、幅で広げる
        Chords::GateSaw => (
            synth(Some(Preset::TranceGate), |s| {
                // ゲートの閉じ (リリース) は 12 ms で、休むマスを無音近くまで落とす
                adsr(s, 0.003, 0.1, 0.8, 0.012);
                // JP-8000 の Super Saw: 7 本、内側のボイスを中央に寄せる (docs/sound_design.md「トランス」)
                (s.unison, s.detune, s.detune_shape) = (7, 0.2, 1.45);
                s.filter.cutoff = 6000.0;
            }),
            // 明るくした分、主役 (リード) との差を保つよう 1 dB 下げる (balance_report)
            0.09,
            vec![
                hp(250.0),
                // 揺れ物の残り (フランジャーの帰還) で休むマスを埋めないよう薄く
                sd.motion.fx(0.3),
                sidechain(6.0, 4.0, 2.0, 150.0),
                fx!(Width { amount: 1.5 }),
            ],
        ),
        Chords::GatePad => (
            synth(Some(Preset::Pad), |s| {
                adsr(s, 0.005, 0.12, 0.6, 0.012);
                s.voices = 8;
                s.filter.cutoff = 3000.0;
            }),
            0.13,
            vec![
                hp(250.0),
                // 揺れ物の残り (フランジャーの帰還) で休むマスを埋めないよう薄く
                sd.motion.fx(0.3),
                sidechain(6.0, 4.0, 2.0, 150.0),
                fx!(Width { amount: 1.5 }),
            ],
        ),
        // big room の pluck コード: 深いサイドチェイン (ポンピング) + ディレイ
        Chords::Pluck => (
            synth(Some(Preset::Pluck), |s| {
                adsr(s, 0.001, 0.25, 0.0, 0.15);
                (s.unison, s.detune) = (4, 0.12);
                s.filter.cutoff = 900.0;
                s.filter.env = 3.0;
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.8);
            }),
            0.13,
            vec![
                hp(200.0),
                sidechain(9.0, 6.0, 1.0, 180.0),
                echo(0.2),
                fx!(Width { amount: 1.3 }),
            ],
        ),
        // big room の広いプラックコード: 深いサイドチェイン + ディレイ
        Chords::BigroomPluck => (
            synth(Some(Preset::BigroomPluck), |s| {
                adsr(s, 0.001, 0.35, 0.0, 0.2);
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.8);
            }),
            0.11,
            vec![
                hp(220.0),
                sidechain(9.0, 6.0, 1.0, 180.0),
                echo(0.2),
                fx!(Width { amount: 1.4 }),
            ],
        ),
        // ユーロビートのブラス (JD-800 風): フィルタエンベロープで立ち上がり、明るさを足す
        Chords::Brass => (
            // ヒットの頭を立てる: 立ち上がり 12 → 6 ms、フィルタが開くまで 40 → 20 ms (16 分 = 97 ms の刻みで遅れないよう)
            synth(Some(Preset::EuroBrass), |s| {
                adsr(s, 0.006, 0.25, 0.5, 0.1);
                s.filter.attack = 0.02;
            }),
            0.1,
            vec![
                fx!(Eq {
                    hp: 200.0,
                    mid2: 2.0,
                    mid2_freq: 1500.0
                }),
                sd.motion.fx(0.5),
                sidechain(3.0, 4.0, 2.0, 100.0),
            ],
        ),
    };
    // ハウスのスタブ・ユーロのブラスは和音の塊を平行に動かすのが型 (リフのヒット)。それ以外 (オルガン・エレピ・
    // ゲート・プラック) は近い転回形でつなぐ (docs/harmony.md 13 章)
    let follow = match sd.chords {
        Chords::Stab | Chords::Brass => Follow::Chord,
        _ => Follow::ChordNear,
    };
    b.track("chords", inst, vol, -0.15, fx, (follow, 0));
}

/// アルペジオ: ノートごとに左右へ振り、ピンポンディレイで広げる。filter.cutoff をセクションで開く
fn arp(b: &mut Builder, g: &'static GenreDef, sd: &Sound) {
    let (inst, vol, hp) = match sd.arp {
        Arp::Pluck => (
            // トランスのプラック: 余韻を少し残す (-20 dB まで 70 ms → 約 150 ms。アンプ・フィルタの減衰は教材の 200〜400 /
            // 150〜300 ms の短い側。16 分で濁らないよう)
            synth(Some(Preset::TrancePluck), |s| {
                adsr(s, 0.001, 0.25, 0.0, 0.12);
                s.voices = 4;
                s.filter.cutoff = 1500.0;
                s.filter.decay = 0.15;
            }),
            // 余韻が伸びた分 1 dB 下げる
            0.105,
            250.0,
        ),
        Arp::EdmPluck => (
            synth(Some(Preset::Pluck), |s| {
                adsr(s, 0.001, 0.15, 0.0, 0.1);
                (s.unison, s.detune, s.voices) = (2, 0.06, 4);
                s.filter.cutoff = 1800.0;
                s.filter.env = 2.5;
                s.filter.decay = 0.12;
            }),
            0.12,
            250.0,
        ),
        Arp::Bell => (
            synth(Some(Preset::FmBell), |s| {
                s.filter.cutoff = BELL_LP;
                adsr(s, 0.001, 0.35, 0.0, 0.2);
                s.voices = 4;
                s.fm_index = 1.0;
            }),
            0.14,
            300.0,
        ),
        Arp::Ks => (
            synth(Some(Preset::KsPluck), |s| {
                adsr(s, 0.001, 0.6, 1.0, 0.2);
                s.ks_damp = 0.3;
                s.voices = 4;
                (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 6000.0);
            }),
            0.19,
            200.0,
        ),
        Arp::Tri => (
            synth(None, |s| {
                (s.osc, s.voices) = (Wave::Triangle, 4);
                adsr(s, 0.001, 0.3, 0.0, 0.3);
                (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 6000.0);
            }),
            0.16,
            200.0,
        ),
        // うなる FM のシーケンス (サイから): 4 声。音量はトランスのプラックに揃える
        Arp::PsyFm => (
            synth(Some(Preset::PsyFm), |s| s.voices = 4),
            0.105 * PSY_FM_ARP_GAIN,
            250.0,
        ),
    };
    // ベルはシンセのフィルタをセクションのオートメーション (〜7 kHz) が開けてしまうので、チェーンの EQ でも
    // 4 kHz のローパスを掛ける (3 kHz から戻した。高域の戻し) (docs/sound_design.md「ベル系の高音」)。他の音色は掛けない (0 = 無効)
    let lp = if sd.arp == Arp::Bell { 4000.0 } else { 0.0 };
    b.track(
        "arp",
        inst,
        vol,
        0.0,
        vec![
            fx!(Eq { hp: hp, lp: lp }),
            fx!(Notepan {
                mode: crate::fx::NotepanMode::Alternate,
                depth: 0.35
            }),
            sidechain(4.0, 4.0, 2.0, 120.0),
            fx!(Delay {
                time: if sd.delay == 0.75 { 0.75 } else { 0.5 },
                feedback: 0.4,
                mix: 0.22,
                lowcut: 400.0
            }),
        ],
        (Follow::Chord, if g.family == Family::Euro { 1 } else { 0 }),
    );
}

/// リード: EQ → (歪み) → 揺れ物 → サイドチェイン → ピンポンディレイ → リバーブ。
/// レイヤー (lead2)・鍵盤 (keys)・歌メロ代わり (vox) も
fn leads(b: &mut Builder, p: &Plan, sd: &Sound) {
    let g = p.genre;
    let lo = p.lead_oct;
    let delay = fx!(Delay {
        time: sd.delay,
        feedback: 0.35,
        mix: 0.2,
        lowcut: 400.0
    });
    let hall = |mix: f32, predelay: f32| {
        fx!(Reverb {
            size: sd.hall,
            mix: mix,
            predelay: predelay,
            lowcut: 250.0,
            highcut: LEAD_HALL_HIGHCUT
        })
    };
    let presence = |hp: f32| {
        fx!(Eq {
            hp: hp,
            mid2: 2.0,
            mid2_freq: 3000.0
        })
    };
    let (inst, vol, fx) = match sd.lead {
        Lead::Supersaw => (
            synth(Some(Preset::Supersaw), |s| {
                adsr(s, 0.005, 0.4, 0.75, 0.3);
                s.voices = 4;
                s.filter.cutoff = 4500.0;
                // JP-8000 のデチューンの配分 (内側のボイスを中央に寄せる。docs/sound_design.md「トランス」)
                s.detune_shape = 1.45;
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.5);
            }),
            0.2,
            vec![
                presence(200.0),
                sd.motion.fx(0.5),
                sidechain(3.0, 3.0, 5.0, 150.0),
                delay,
                hall(0.2, 20.0),
            ],
        ),
        Lead::Trance => (
            synth(Some(Preset::TranceLead), |s| {
                adsr(s, 0.008, 0.5, 0.75, 0.35);
                s.detune_shape = 1.45;
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.5);
            }),
            0.19,
            vec![
                presence(200.0),
                sd.motion.fx(0.5),
                sidechain(3.0, 3.0, 5.0, 150.0),
                delay,
                hall(0.22, 25.0),
            ],
        ),
        Lead::Bigroom => (
            // 頭 (ピッチのダイブ) を立て、持続を下げてドロップの短い刻みの粒を出す (持続の低下は音量で戻す)
            synth(Some(Preset::BigroomLead), |s| {
                adsr(s, 0.002, 0.25, 0.6, 0.15);
            }),
            0.18,
            vec![
                fx!(Drive {
                    amount: 2.0,
                    mix: 0.35
                }),
                presence(250.0),
                sidechain(5.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.16, 15.0),
            ],
        ),
        Lead::Euro => (
            synth(Some(Preset::EuroLead), |s| {
                adsr(s, 0.004, 0.3, 0.8, 0.2);
                punch(s);
            }),
            0.19 * PUNCH_GAIN * CUT_GAIN,
            vec![
                presence(220.0),
                sd.motion.fx(0.4),
                sidechain(3.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.14, 10.0),
            ],
        ),
        // 16 分の粒を立てる: drive で倍音を足し、リバーブは控えめ (ディレイで広げる)
        Lead::Hyper => (
            synth(Some(Preset::EuroHyperSaw), |s| {
                adsr(s, 0.001, 0.15, 0.6, 0.05);
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.5);
                punch(s);
            }),
            0.15 * PUNCH_GAIN,
            vec![
                fx!(Drive {
                    amount: 2.5,
                    mix: 0.45
                }),
                presence(250.0),
                sd.motion.fx(0.35),
                sidechain(3.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.12, 10.0),
            ],
        ),
        // 胴 (150 Hz から上) を残して歪みは浅く、中央の芯はそのまま (広がりはユニゾンの両脇とディレイで)
        Lead::Thick => (
            synth(Some(Preset::EuroThickLead), |s| {
                route(s, ModSrc::Velocity, ModDst::Cutoff, 0.5);
                punch(s);
            }),
            0.17 * PUNCH_GAIN,
            vec![
                fx!(Drive {
                    amount: 2.0,
                    mix: 0.3
                }),
                presence(150.0),
                sd.motion.fx(0.35),
                sidechain(3.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.12, 10.0),
            ],
        ),
        Lead::SawSquare => (
            synth(Some(Preset::Supersaw), |s| {
                adsr(s, 0.005, 0.35, 0.7, 0.25);
                s.voices = 4;
                (s.unison, s.detune) = (9, 0.25);
                (s.osc2, s.osc2_level, s.osc2_pitch) = (Wave::Square, 0.3, 12.0);
                s.filter.cutoff = 5000.0;
                if g.family == Family::Euro {
                    punch(s);
                }
            }),
            if g.family == Family::Euro {
                0.18 * PUNCH_GAIN * CUT_GAIN
            } else {
                0.18
            },
            vec![
                fx!(Drive {
                    amount: 1.5,
                    mix: 0.3
                }),
                presence(220.0),
                sd.motion.fx(0.5),
                sidechain(3.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.16, 15.0),
            ],
        ),
        Lead::FmBrass => (
            synth(None, |s| {
                (s.osc, s.fm_ratio, s.fm_index) = (Wave::Fm, 1.0, 1.2);
                (s.unison, s.detune, s.voices) = (3, 0.08, 4);
                // ドロップの刻みで遅れないよう立ち上がりを速く (20 → 5 ms、明るさの山 40 → 10 ms)
                adsr(s, 0.005, 0.3, 0.75, 0.2);
                s.env2 = EnvParams {
                    attack: 0.01,
                    decay: 0.3,
                    sustain: 0.3,
                    release: 0.2,
                };
                route(s, ModSrc::Env2, ModDst::Fm, 2.0);
                route(s, ModSrc::Velocity, ModDst::Fm, 0.8);
                vibrato(s, 5.5, 0.3, 0.12);
                (s.filter.mode, s.filter.cutoff) = (FilterMode::Lp, 6000.0);
            }),
            0.2,
            vec![
                presence(200.0),
                sd.motion.fx(0.5),
                sidechain(4.0, 4.0, 5.0, 150.0),
                delay,
                hall(0.18, 20.0),
            ],
        ),
        // ハウスの鍵盤リード: 150 Hz 以下を切り、付点 8 分ディレイ + 小さめのホール (docs 1.7)
        Lead::Epiano => (
            synth(Some(Preset::HousePiano), |s| {
                adsr(s, 0.001, 1.0, 0.15, 0.35);
                s.voices = 6;
            }),
            0.25,
            vec![
                fx!(Eq {
                    hp: 150.0,
                    mid2: -2.0,
                    mid2_freq: 600.0,
                    high: 2.0
                }),
                fx!(Tremolo {
                    depth: 0.2,
                    sync: 2.0,
                    phase: 0.5
                }),
                sidechain(3.0, 3.0, 5.0, 150.0),
                delay,
                hall(0.2, 0.0),
            ],
        ),
        Lead::Organ => (
            synth(Some(Preset::HouseOrgan), |s| {
                adsr(s, 0.005, 0.2, 0.8, 0.1);
                s.voices = 6;
            }),
            // 鍵盤のリードの中で最も小さかった (balance_report: ピアノのコードと同じ大きさのドロップがあった)
            0.18,
            vec![
                fx!(Eq {
                    hp: 150.0,
                    mid2: -2.0,
                    mid2_freq: 500.0
                }),
                fx!(Chorus {
                    rate: 5.5,
                    depth: 1.0,
                    mix: 0.3
                }),
                sidechain(3.0, 3.0, 5.0, 150.0),
                delay,
                hall(0.18, 0.0),
            ],
        ),
        Lead::Bell => (
            synth(Some(Preset::FmBell), |s| {
                s.filter.cutoff = BELL_LP;
                adsr(s, 0.001, 1.2, 0.0, 0.8);
                s.voices = 6;
            }),
            0.23,
            vec![
                fx!(Eq { hp: 300.0 }),
                sidechain(3.0, 3.0, 5.0, 150.0),
                delay,
                hall(0.25, 30.0),
            ],
        ),
    };
    // 暗めのジャンル (トランス・ユーロビート) の saw 系の主役はフィルタを開く (高域の戻し)
    let mut inst = inst;
    if let Instrument::Synth(s) = &mut inst
        && g.sound.classic.unwrap_or(&NO_CLASSIC).open_lead
        && sd.lead != Lead::Bell
    {
        s.filter.cutoff = (s.filter.cutoff * LEAD_OPEN).round();
    }
    b.track("lead", inst, vol, 0.0, fx, (Follow::None, lo));
    // オクターブ上のレイヤー: リードと被らないよう少し右に置き、短いディレイだけ。音色はジャンルごとに別 (`ClassicSound::lead2`)
    let c = g.sound.classic.unwrap_or(&NO_CLASSIC);
    let (l2, l2_vol) = (c.lead2.0.inst(), c.lead2.1);
    b.track(
        "lead2",
        l2,
        l2_vol,
        0.25,
        vec![
            fx!(Eq {
                hp: 400.0,
                high: -2.0,
                high_freq: 8000.0
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            fx!(Delay {
                time: 0.5,
                feedback: 0.3,
                mix: 0.2,
                lowcut: 500.0
            }),
        ],
        (Follow::None, lo),
    );
    // 鍵盤 (ブレイクの主題・ヴァースの予告・落ちサビ): ブレイクで空間を広げるので大きめのホール。
    // 音色はジャンルごとに別 (`ClassicSound::keys`)
    let (keys, keys_vol) = (c.keys.0.inst(), c.keys.1);
    b.track(
        "keys",
        keys,
        keys_vol,
        -0.1,
        vec![
            fx!(Eq {
                hp: 150.0,
                mid2: -2.0,
                mid2_freq: 600.0
            }),
            fx!(Chorus {
                sync: 4.0,
                mix: 0.25,
                phase: 0.5
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.35,
                mix: 0.22,
                lowcut: 400.0
            }),
            hall(0.3, 25.0),
        ],
        (Follow::None, lo),
    );
    // ユーロビートの歌メロ代わり (ダンス系はビルド・ブリッジのロングトーン): プレート風の短いリバーブ。
    // 音色はジャンルごとに別 (`ClassicSound::vox`)。ダンス系は控えめな音量
    let (vox, vox_vol) = (c.vox.0.inst(), c.vox.1);
    b.track(
        "vox",
        vox,
        vox_vol,
        0.0,
        vec![
            presence(250.0),
            fx!(Chorus {
                mix: 0.25,
                phase: 0.5
            }),
            sidechain(3.0, 3.0, 5.0, 150.0),
            fx!(Delay {
                time: 0.75,
                feedback: 0.3,
                mix: 0.18,
                lowcut: 400.0
            }),
            fx!(Reverb {
                size: 0.6,
                damp: 0.15,
                mix: 0.15,
                predelay: 5.0,
                lowcut: 300.0
            }),
        ],
        (Follow::None, lo),
    );
}

/// マスター: 超低域を切り、中低域の濁りを少し削る → 緩いグルーコンプ → (帯域制限 → リミッタ はレンダラが常に)。
/// マスターの EQ はカットだけ (ブーストしない。docs/sound_design.md「高域の戻し」)。明るさはトラック側のカットを緩めて出す。
/// コンプは 2:1・アタック 10 ms で、ピークを 2〜3 dB 均す程度に留める (ポンピングや歪みを出さない)
pub fn master_fx() -> Vec<FxSpec> {
    vec![
        fx!(Eq {
            hp: 25.0,
            mid: -1.0,
            mid_freq: 300.0
        }),
        // ステレオ幅 (セクションで動かす。`stereo`)
        fx!(Width { amount: 1.0 }),
        fx!(Comp {
            threshold: -10.0,
            ratio: 2.0,
            attack: 10.0,
            release: 200.0
        }),
    ]
}

// ---------------------------------------------------------------------------
// 楽器系の音源 (鍵盤・ストリングス・ギター) の割り当て (docs/sound_design.md「楽器系の音源」)
// ---------------------------------------------------------------------------

/// 楽器系の音源をジャンルの特徴に合わせて足す / 差し替える。編曲 (セクションごとの配置) の後に呼ぶ。
/// 選択は別の乱数系列 ("instruments") なので、他の音色・メロディ・配置は変わらない。既存のパートの配置を
/// セクションの種類で写す (`copy_notes`) か、既存のトラックの音源を差し替える (`swap`) だけで、配置の規則は増やさない
pub fn instruments(b: &mut Builder, p: &Plan) {
    let mut rng = Rng::new(p.seed, "instruments");
    if let Some(f) = p.genre.hooks.instruments {
        f(b, p, &mut rng);
    }
    lead_alt(b, p);
    lead_layers::apply(b, p);
}

/// `SoundDef::live` の種類のドラムを生ドラム寄りに (シェイカーは粒の擦れる音なので替えない)
pub fn live_drums(b: &mut Builder, p: &Plan) {
    for t in b.tracks.iter_mut().filter(|t| t.name != "shaker") {
        if let Instrument::Drum(d) = &mut t.inst
            && p.genre.sound.live.contains(&d.kind)
            // 差し替えたキットはその機材の音のまま
            && kit_part(p, &t.name).is_none()
        {
            d.live = true;
        }
    }
}

/// 楽器系の音源 (`Hooks::instruments`) の部品: ローカットだけの EQ
pub fn hp(f: f32) -> FxSpec {
    fx!(Eq { hp: f })
}

/// テープ風のディレイの揺れ (wow, flutter。ms)。1 回のこだまの音程の揺れが強 ±9・中 ±7・弱 ±5 セントほどで、
/// 繰り返しを重ねても ±20 セントに収まる (調子外れに聞こえない深さ。docs/sound_issues_plan.md の P11)
pub const TAPE_STRONG: (f32, f32) = (0.8, 0.04);
pub const TAPE_MID: (f32, f32) = (0.6, 0.03);
pub const TAPE_WEAK: (f32, f32) = (0.4, 0.02);

/// ディレイをテープ風にする (揺れ + 録音の歪み)。`drive` はトラックのディレイの入力の大きさがそれぞれ違うので個別に決める
pub fn tape(mut fx: FxSpec, (wow, flutter): (f32, f32), drive: f32) -> FxSpec {
    if let FxSpec::Delay(d) = &mut fx {
        (d.wow, d.flutter, d.drive) = (wow, flutter, drive);
    }
    fx
}

/// 楽器系の音源の部品: 付点 8 分のディレイ
pub fn echo(mix: f32) -> FxSpec {
    fx!(Delay {
        time: 0.75,
        feedback: 0.3,
        mix: mix,
        lowcut: 400.0
    })
}

/// 楽器系の音源の部品: ギターのキャビネット風。歪みの前でローカット、歪みの後でローカット・ハイカット + 中域のピーク
pub fn amp(drive: f32, lp: f32) -> Vec<FxSpec> {
    vec![
        fx!(Eq { hp: 90.0 }),
        fx!(Drive { amount: drive }),
        fx!(Eq {
            hp: 110.0,
            lp: lp,
            mid: 4.0,
            mid_freq: 1600.0,
            mid_q: 0.9,
            mid2: -3.0,
            mid2_freq: 400.0
        }),
    ]
}

/// トラックの音源のプリセット (無いトラック・ドラムは None)
pub fn track_preset(b: &Builder, track: &str) -> Option<Preset> {
    match b.tracks.iter().find(|t| t.name == track) {
        Some(t) => match &t.inst {
            Instrument::Synth(s) => s.preset,
            _ => None,
        },
        None => None,
    }
}

/// `from` の配置 (ノート・オートメーション) のうち、`pick` のセクションの小節で始まるものを `to` に移す。
/// `same_inst` でなければ、音源のプロパティ (duty・mods など) のオートメーションは移さない (音源が違うと当てられない。
/// チェーン `fx.*` は同じなので移す)
pub fn move_secs(
    b: &mut Builder,
    p: &Plan,
    from: &str,
    to: &str,
    same_inst: bool,
    pick: impl Fn(&super::Sec) -> bool,
) {
    let hit = |bar: u32| {
        p.secs
            .iter()
            .any(|s| pick(s) && s.at <= bar && bar < s.end())
    };
    let mut moved = vec![];
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == from) {
        t.clips.retain(|pl| {
            let ok = same_inst || pl.param.as_ref().is_none_or(|x| x.starts_with("fx."));
            let mv = ok && hit(pl.at.bar);
            if mv {
                moved.push(pl.clone());
            }
            !mv
        });
    }
    for pl in moved {
        b.place(to, pl);
    }
}

/// 主旋律とその替えの音色を音量 1・lead のチェーンで `LEAD_PHRASE` を弾いた RMS (dB、`lead_alt_report`)
fn lead_unit_db(g: &'static GenreDef, x: Preset) -> Option<f32> {
    g.sound.lead_db.iter().find(|y| y.0 == x).map(|y| y.1)
}

/// 主旋律の一時的な音色替えが入る曲の割合 (lead がサビ / ドロップ以外でも鳴るジャンル)
const LEAD_ALT_P: f64 = 0.5;

/// 主旋律の一時的な音色替え (docs/sound_design.md「主旋律の一時的な音色替え」): サビ / ドロップ以外のセクション
/// (イントロ・ヴァース・ビルド・ブレイク) で lead が弾く配置を、曲ごとの確率で `lead_alt` (ジャンルに合う別の音色) に
/// 移す。サビ / ドロップとアウトロは元の音色のまま (戻ったときに映える)。切り替えはセクションの頭 (配置ごと移す)。
/// 音色は lead と違うものから選び、音量は `LEAD_PHRASE` の RMS を lead に揃える (`lead_unit_db`)。
/// チェーンは lead と同じ。専用の乱数なので他の判断は変わらない
fn lead_alt(b: &mut Builder, p: &Plan) {
    use crate::score::SectionKind as K;
    let mut rng = Rng::new(p.seed, "lead_alt");
    let pick = |s: &super::Sec| matches!(s.kind(), K::Intro | K::Verse | K::Build | K::Break);
    let Some(lead) = b.tracks.iter().find(|t| t.name == "lead").cloned() else {
        return;
    };
    let cur = match &lead.inst {
        Instrument::Synth(s) => s.preset,
        _ => None,
    };
    let has = lead.clips.iter().any(|pl| {
        pl.param.is_none()
            && p.secs
                .iter()
                .any(|s| pick(s) && s.at <= pl.at.bar && pl.at.bar < s.end())
    });
    let opts = p.genre.sound.lead_alt.iter().map(Voice::inst);
    let opts: Vec<Instrument> = opts
        .filter(|i| !matches!(i, Instrument::Synth(s) if s.preset == cur && cur.is_some()))
        .collect();
    // 判断ごとに必ず引く (系列をずらさない)
    let on = rng.chance(LEAD_ALT_P);
    let k = rng.below(opts.len().max(1));
    if !on || !has || opts.is_empty() {
        return;
    }
    let inst = opts[k].clone();
    // 音量: 音量 1 で `LEAD_PHRASE` を弾いた RMS (lead のチェーン込み、lead_alt_report) の差を lead の音量に掛ける
    let unit = |i: &Instrument| match i {
        Instrument::Synth(s) => s.preset.and_then(|x| lead_unit_db(p.genre, x)),
        _ => None,
    };
    let gain = match (unit(&lead.inst), unit(&inst)) {
        (Some(l), Some(a)) => 10f32.powf((l - a) / 20.0),
        _ => 1.0,
    };
    let def = b.defaults.get("lead").copied().unwrap_or((Follow::None, 0));
    b.track("lead_alt", inst, lead.volume * gain, lead.pan, lead.fx, def);
    move_secs(b, p, "lead", "lead_alt", false, pick);
}

/// トラックの音源と音量を差し替える (チェーンはそのまま)
pub fn swap_inst(b: &mut Builder, track: &str, inst: Instrument, volume: f32) {
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) {
        (t.inst, t.volume) = (inst, volume);
    }
}

/// 主旋律のまとまり (`lead`・`riff`・名前が `lead` で始まる層) のシンセを、声の内側で 4 倍のレートで回す (`oversample`。
/// 発振器の折り返しを減らす。docs/sound_baseline.md「発振器の折り返し」)。譜面にした後 (`Hooks::finish`) に呼ぶ
pub fn oversample_leads(s: &mut crate::score::Draft) {
    for t in s.tracks.iter_mut() {
        if let Instrument::Synth(p) = &mut t.inst
            && (t.name == "riff" || t.name.starts_with("lead"))
        {
            p.oversample = true;
        }
    }
}

/// トラックの音源・音量・チェーンを差し替える
pub fn swap(b: &mut Builder, track: &str, inst: Instrument, volume: f32, fx: Vec<FxSpec>) {
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) {
        (t.inst, t.volume, t.fx) = (inst, volume, fx);
    }
}

/// `from` のノートの配置のうち `parts` のセクションで始まるもの (セットアップに掛かる pickup を除く) を `to` に写す (`mv` なら `from` から消す)。
/// clip を `clip` に差し替えるときは長さの違いを loop の数で合わせる。follow はそのまま (和音の追従
/// (chord / chord_near) は写し先のトラックの既定に合わせる)、オクターブは 2 つのトラックの既定のオクターブの差だけずらす
pub fn copy_notes(
    b: &mut Builder,
    p: &Plan,
    from: &str,
    to: &str,
    parts: &[super::Part],
    clip: Option<&str>,
    mv: bool,
) {
    let in_parts = |bar: u32| {
        p.secs
            .iter()
            .any(|s| parts.contains(&s.part) && s.at <= bar && bar < s.end())
    };
    let in_setup = |bar: u32| {
        p.secs
            .iter()
            .any(|s| s.part == super::Part::Setup && s.at <= bar && bar < s.end())
    };
    let oct = |t: &str| b.defaults.get(t).map_or(0, |d| d.1);
    let shift = oct(to) - oct(from);
    let near = |f: Follow| matches!(f, Follow::Chord | Follow::ChordNear);
    let fol = b.defaults.get(to).map(|d| d.0).filter(|&f| near(f));
    let clips = &b.clips;
    let Some(t) = b.tracks.iter_mut().find(|t| t.name == from) else {
        return;
    };
    let mut hit = vec![];
    t.clips.retain(|pl| {
        // セットアップ (打楽器だけの曲頭) に掛かるアウフタクト (pickup) は写さない
        // 下支え (主旋律の下の和音の音) は元のトラックだけに置き、層・ユニゾンには写さない (移すときは一緒に)
        let h = pl.param.is_none()
            && (mv || !super::stats::is_under(&pl.clip))
            && in_parts(pl.at.bar)
            && (clips[&pl.clip].pickup == 0.0 || !in_setup(pl.at.bar - 1));
        if h {
            hit.push(pl.clone());
        }
        !(h && mv)
    });
    for mut pl in hit {
        if let Some(c) = clip {
            let ratio = b.clips[&pl.clip].body_len() / b.clips[c].body_len();
            pl.loops = ((pl.loops as f64 * ratio).round() as u32).max(1);
            pl.clip = c.into();
        }
        pl.octave += shift;
        if let Some(f) = fol
            && near(pl.follow)
        {
            pl.follow = f;
        }
        b.place(to, pl);
    }
}

// ---------------------------------------------------------------------------
// 主役の聞き取りやすさ (docs/sound_design.md「主役の聞き取りやすさ」)
// ---------------------------------------------------------------------------

/// 主旋律 (lead・鍵盤の主題・vox のロングトーン) が鳴るセクションだけ伴奏の音量を下げる (dB)。
/// 主役のいないセクション (イントロ・アウトロのパッドなど) は元の音量のまま
fn accomp_cut(g: &'static GenreDef, track: &str) -> f32 {
    if g.family == Family::Chip {
        return 0.0; // 主旋律が伴奏より 10 dB 以上大きい (balance_report)
    }
    match track {
        "pad" => -7.0,
        "pad2" => -4.0,
        "arp" | "pizz" => -3.0,
        // ハウスのコードはピアノ / スタブで、鍵盤のリードと同じ帯域でぶつかるので深めに
        "chords" if g.arrange.house => -4.0,
        "chords" | "ep" | "str" | "pno" | "gtr" | "gtr2" => -2.0,
        _ => 0.0,
    }
}

/// 伴奏の明瞭度の帯域 (2.5 kHz) の常時のカット (dB)。-3 から戻した (高域の戻し)
const ACCOMP_CLARITY_CUT: f32 = -2.0;

/// 主旋律のトラック (lead・鍵盤の主題・vox のロングトーン)。ユーロビートのリフ (`riff`) と一時的に替えた主旋律 (`lead_alt`) も
/// lead と同じに扱う (lead から分けたトラック)
const SUNG: [&[&str]; 3] = [&["lead", "riff", "lead_alt"], &["keys"], &["vox"]];

/// `track` にノートのある小節。ビルドのロール (直前の主旋律の断片の反復、stats::is_roll) は数えない (ビルドは vox の
/// ロングトーンが主役)
fn bars_of(b: &Builder, track: &str) -> BTreeSet<u32> {
    note_bars(b, track, false)
}

/// `track` にノートのある小節。`rolls` ならビルドのロールも数える
fn note_bars(b: &Builder, track: &str, rolls: bool) -> BTreeSet<u32> {
    let mut bars = BTreeSet::new();
    for t in b.tracks.iter().filter(|t| t.name == track) {
        for pl in t
            .clips
            .iter()
            .filter(|c| c.param.is_none() && (rolls || !super::stats::is_roll(&c.clip)))
        {
            let n = (pl.loops as f64 * b.clips[&pl.clip].body_len() / 4.0).ceil() as u32;
            bars.extend(pl.at.bar..pl.at.bar + n.max(1));
        }
    }
    bars
}

/// [`balance`] が伴奏の 1 トラックに掛けた下げ幅
pub struct Cut {
    track: String,
    /// Side を保つ幅の param (`fx.width<N>.amount`)
    width: String,
    /// セクションごとの下げ幅 (dB、0 以下)
    db: Vec<f32>,
}

/// 下げ幅 `db` の間の幅 (Side を元の大きさに保つ。1 倍未満にはしない)
fn side_kept(db: f32) -> f32 {
    (10f32.powf(-db / 20.0).max(1.0) * 1e3).round() / 1e3
}

/// 編曲・楽器の割り当ての後に呼ぶ。セクションの半分以上の小節で主旋律のトラックにノートがあれば、伴奏を
/// `accomp_cut` だけ下げた音量をセクションの頭で保持し (`hold`)、主旋律の無いセクションの頭で元に戻す。
/// イントロの予告 (`IntroKind::Teaser`) は断片の頭から下げる。この後に主旋律を外したドロップは [`ease_bare_drops`] が戻す
pub fn balance(b: &mut Builder, p: &Plan) -> Vec<Cut> {
    let mut cuts = vec![];
    let melody: Vec<BTreeSet<u32>> = SUNG
        .iter()
        .map(|ts| ts.iter().flat_map(|t| bars_of(b, t)).collect())
        .collect();
    // 0: 主旋律なし、1: lead / keys、2: vox だけ (ビルドのロングトーン。小さめの音色なので伴奏をさらに下げる)
    let sung: Vec<u8> = p
        .secs
        .iter()
        .map(|s| {
            let on = |m: &BTreeSet<u32>| m.range(s.at..s.end()).count() * 2 >= s.bars as usize;
            match (on(&melody[0]) || on(&melody[1]), on(&melody[2])) {
                (true, _) => 1,
                (false, true) => 2,
                _ => 0,
            }
        })
        .collect();
    let tracks: Vec<(String, f32)> = b
        .tracks
        .iter()
        .filter(|t| accomp_cut(p.genre, &t.name) != 0.0)
        .map(|t| (t.name.clone(), t.volume))
        .collect();
    for (name, base) in tracks {
        // ノートの無いトラックは finish で消えるので、オートメーションだけを残さない
        if bars_of(b, &name).is_empty() {
            continue;
        }
        // 主旋律の明瞭度の帯域 (1〜5 kHz) を伴奏から少し空ける (常時。2.5 kHz を中心に -3 dB、Q 0.7)。
        // 最後に幅 (Side だけを上げる) を足し、下げている間も Side は元の大きさに保つ (中央だけを主役に空ける)
        let widths = {
            let t = b.tracks.iter_mut().find(|t| t.name == name).unwrap();
            t.fx.push(fx!(Eq {
                mid: ACCOMP_CLARITY_CUT,
                mid_freq: 2500.0,
                mid_q: 0.7
            }));
            t.fx.push(fx!(Width { amount: 1.0 }));
            t.fx.iter()
                .filter(|f| matches!(f, FxSpec::Width(_)))
                .count()
        };
        let width_param = format!("fx.width{widths}.amount");
        let round = |x: f32| (x * 1e3).round() / 1e3;
        let cut = accomp_cut(p.genre, &name);
        let (mut vol, mut wide) = (base, 1.0);
        let mut dbs = vec![];
        for (s, &on) in p.secs.iter().zip(&sung) {
            let db = match on {
                0 => 0.0,
                // vox だけのセクション (ビルド・歌もの型の B メロ) は vox のロングトーンが小さめの音色なので、パッドをさらに
                // 下げ、ほかの伴奏も 2 dB 深く (コード・アルペジオ・パッドの合計が vox を超えない。synthwave の B メロ)
                2 if name == "pad" => cut - 5.0,
                2 => cut - 2.0,
                _ => cut,
            };
            // Side は下げない (幅を 1 倍未満にはしない)
            let (v, w) = (
                if db == 0.0 {
                    base
                } else {
                    round(base * 10f32.powf(db / 20.0)).max(0.001)
                },
                side_kept(db),
            );
            dbs.push(db);
            // イントロの予告は後半だけなので、断片の頭から下げる (前半は主役がいない)
            let at = if s.part == super::Part::Intro && p.intro == super::ending::IntroKind::Teaser
            {
                let first = |m: &BTreeSet<u32>| m.range(s.at..s.end()).next().copied();
                melody.iter().filter_map(first).min().unwrap_or(s.at)
            } else {
                s.at
            };
            if v != vol {
                b.hold(&name, "volume", at, v);
                vol = v;
            }
            if w != wide {
                b.hold(&name, &width_param, at, w);
                wide = w;
            }
        }
        cuts.push(Cut {
            track: name,
            width: width_param,
            db: dbs,
        });
    }
    cuts
}

/// 主旋律が 1 音も鳴らないドロップの伴奏の下げ幅を、dB で半分に戻す (`Hooks::mixed` の後)。[`balance`] は主題のある譜面で下げ幅を
/// 決めるので、その後にジャンルが主題を外したドロップ (リフ・ループ・303 だけのドロップなど) では、主旋律の無いまま伴奏が
/// 下がっていた。リフやスクリーチが主役になるので、全部は戻さない。後半から主題が入るドロップは変えない
pub fn ease_bare_drops(b: &mut Builder, p: &Plan, cuts: &[Cut]) {
    let sung: BTreeSet<u32> = SUNG
        .iter()
        .flat_map(|ts| ts.iter())
        .flat_map(|t| bars_of(b, t))
        .collect();
    let set = |b: &mut Builder, track: &str, param: &str, bar: u32, v: f32| {
        if let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) {
            t.clips.retain(|c| {
                c.param.as_deref() != Some(param) || c.at != crate::score::Pos::bar(bar)
            });
        }
        b.hold(track, param, bar, v);
    };
    for (i, s) in p.secs.iter().enumerate() {
        if s.part != super::Part::Drop || sung.range(s.at..s.end()).next().is_some() {
            continue;
        }
        for c in cuts.iter().filter(|c| c.db[i] != 0.0) {
            if bars_of(b, &c.track).range(s.at..s.end()).next().is_none() {
                continue;
            }
            let (Some(v), Some(after)) = (vol_at(b, &c.track, s.at), vol_at(b, &c.track, s.end()))
            else {
                continue;
            };
            let half = c.db[i] / 2.0;
            let up = (v * 10f32.powf(-half / 20.0) * 1e4).round() / 1e4;
            set(b, &c.track, "volume", s.at, up);
            set(b, &c.track, "volume", s.end(), after);
            set(b, &c.track, &c.width, s.at, side_kept(half));
            let next = c.db.get(i + 1).copied().unwrap_or(0.0);
            set(b, &c.track, &c.width, s.end(), side_kept(next));
        }
    }
}

/// `track` の `bar` 小節頭で効いている音量 (それまでの最後の volume の hold。無ければトラックの音量)
pub fn vol_at(b: &Builder, track: &str, bar: u32) -> Option<f32> {
    let t = b.tracks.iter().find(|t| t.name == track)?;
    let v = t
        .clips
        .iter()
        .filter(|c| c.param.as_deref() == Some("volume") && c.at.bar <= bar && c.at.beat == 1.0)
        .max_by_key(|c| c.at.bar)
        .and_then(|c| b.clips[&c.clip].env.as_ref().map(|e| e.0[0].1));
    Some(v.unwrap_or(t.volume))
}

/// `track` の `from` 〜 `to` 小節の音量を、効いている値の `gain` 倍にする ([`balance`] の後、`Hooks::mixed` で)
pub fn gain_bars(b: &mut Builder, track: &str, from: u32, to: u32, gain: f32) {
    let (Some(v), Some(after)) = (vol_at(b, track, from), vol_at(b, track, to)) else {
        return;
    };
    b.hold(track, "volume", from, (v * gain * 1e4).round() / 1e4);
    b.hold(track, "volume", to, after);
}

// ---------------------------------------------------------------------------
// ステレオの配置 (docs/sound_design.md「ステレオの広がり」)
// ---------------------------------------------------------------------------

/// 左右の組 (トラック名, パン, 逆の側に相手のいない区間のパン)。+ と − が逆の側で、全体の左右は曲ごとに入れ替わる ([`place`])。
/// 1 つ目の表が打楽器、2 つ目が上物で、相手は同じ表の中で探す。出入りの速い短い音ほど大きく、長く鳴る和音は控えめ。
/// ±1.0 (片耳だけ) にはしない
const SIDES: [&[(&str, f32, f32)]; 2] = [
    &[
        ("hat", 0.75, 0.55),
        ("rim", 0.6, 0.4),
        ("ohat", -0.75, -0.5),
        ("shaker", -0.9, -0.7),
        ("ride", -0.6, -0.3),
        ("crash", -0.5, -0.15),
    ],
    &[
        ("lead2", 0.8, 0.6),
        ("lead_oct", 0.45, 0.2),
        ("arp", 0.6, 0.35),
        ("stab_loop", 0.6, 0.25),
        ("stab_loop_up", 0.75, 0.6),
        ("stab_pluck", 0.75, 0.5),
        ("stab", 0.6, 0.3),
        ("sparkle", 0.75, 0.4),
        ("zap", 0.8, 0.6),
        ("gtr2", 0.8, 0.65),
        ("ep", 0.6, 0.45),
        ("pno", 0.6, 0.45),
        ("pad2", 0.5, 0.2),
        ("keys", -0.6, -0.6),
        ("lead_dbl", -0.45, -0.2),
        ("orch", -0.75, -0.55),
        ("chords", -0.5, -0.2),
        ("stab_growl", -0.55, -0.35),
        ("gtr", -0.8, -0.65),
        ("gtr_lead", -0.6, -0.4),
        ("str", -0.65, -0.5),
        ("rave", -0.6, -0.3),
        ("drip", -0.7, -0.5),
        ("siren", -0.6, -0.4),
        ("acid_echo", -0.5, -0.3),
    ],
];

/// [`SIDES`] より控えめにするもの (ジャンル, トラック名, パンの大きさの上限): 主にその曲の主役の和音・リフ
const SIDES_MAX: &[(&str, &str, f32)] = &[
    // 高域の少ないジャンル。大きく振ると、モノラルで聞いたときの明るさが足りなくなる
    ("nu-disco", "hat", 0.6),
    ("nu-disco", "ohat", 0.6),
    // キットの組み合わせのピークに余裕が無い (`drum_var_combos`) ので、ハットは相手なしの値のまま
    ("deep-house", "hat", 0.55),
    ("deep-house", "ohat", 0.5),
    // ドロップは和音が旋律を担う
    ("future-bass", "chords", 0.2),
    // 主役は和音のループのチョップ
    ("french-house", "chords", 0.2),
    // ハーフタイムで長く鳴る大きい和音
    ("trap", "chords", 0.2),
    // ドロップを押すスタブのリフ
    ("peak-time", "stab_loop", 0.25),
    ("minimal-techno", "stab_loop", 0.4),
    // 主役はピアノのリフ
    ("piano-house", "stab_loop", 0.0),
    // ドロップのモチーフ・ミッドベースの芯。左右には重ね (`stab_loop_up`、`stab_growl` ↔ `stab_pluck`) を置く
    ("big-room", "stab_loop", 0.0),
    ("electro-house", "stab_loop", 0.0),
];

/// 主旋律のトラック (鍵盤以外)。鳴っていない区間は鍵盤やスタブ・和音が主役になる
const TUNES: [&str; 6] = ["lead", "riff", "lead_alt", "sax", "screech", "acid_main"];

/// 曲ごとの左右の入れ替え (±1)
fn side(seed: u64) -> f32 {
    if Rng::new(seed, "stereo").chance(0.5) {
        1.0
    } else {
        -1.0
    }
}

/// ステレオ幅と動きのあるパン、チップチューンの配置 (L / C / R)、マスターの幅。音作りの後に呼ぶ (別の乱数系列 "stereo" で
/// 左右の入れ替えだけ引く)。固定のパンは、トラックと配置が出そろってから [`place`] で決める。
/// 中央: キック・ベース・スネア / クラップ・主旋律 (低域はモノラルのまま)。パーカッション・アルペジオは 1 音ごとに左右へ、
/// パッド・コードは幅を広く、変わり目の FX はオートパンで左右に流す。マスターの幅はドロップで広げる
pub fn stereo(b: &mut Builder, p: &Plan) {
    let s = side(p.seed);
    let chip = p.genre.family == Family::Chip;
    // 掛け合いの相手がいないギター (big room のパワーコード) は左右逆相のコーラスで左右に重ねる (ダブリング風。
    // Haas はモノラルで櫛形になるので使わない)
    let lone_gtr = !b.has("gtr2");
    for t in &mut b.tracks {
        let fx = &mut t.fx;
        let mut widen = |w: f32| match fx.iter_mut().find_map(|f| match f {
            FxSpec::Width(x) => Some(x),
            _ => None,
        }) {
            Some(x) => x.amount = x.amount.max(w),
            None => fx.push(fx!(Width { amount: w })),
        };
        match t.name.as_str() {
            "lead" | "tri" => t.pan = 0.0,
            "pulse2" if chip => t.pan = 0.8 * s,
            "arp" if chip => {
                fx.retain(|f| !matches!(f, FxSpec::Notepan(_)));
                t.pan = -0.8 * s;
            }
            "hat" if chip => t.pan = -0.5 * s,
            "ohat" if chip => t.pan = -0.5 * s,
            "gtr" if lone_gtr => fx.push(fx!(Chorus {
                mix: 0.5,
                phase: 0.5
            })),
            "str" => widen(1.5),
            "chords" => widen(1.6),
            "pad" | "pad2" | "vox" => widen(1.7),
            // インパクトは低い音なので動かさない
            "riser" | "downlift" | "uplift" | "fall" | "rev_crash" | "rev_clap" | "chime_up"
            | "chime_down" | "riser_short" | "fall_short" => {
                // 2 小節で左右を 1 往復 (拍に同期)
                fx.push(fx!(Autopan {
                    period: 8.0,
                    depth: 0.7
                }));
            }
            _ => {}
        }
        let deep = match t.name.as_str() {
            "perc" | "arp" | "bongo" => 0.85,
            "pizz" => 0.8,
            "toms" => TOMS_PAN,
            _ => 0.0,
        };
        let mut always_wide = false;
        for f in fx.iter_mut() {
            if let FxSpec::Notepan(n) = f {
                n.depth = n.depth.max(deep);
                // パーカッションは 1 音ごとに左右交互 (ランダムは中央の近くに来る音が多く、振れが小さく聞こえる)
                if t.name == "perc" && n.mode != crate::fx::NotepanMode::Alternate {
                    always_wide = true;
                    n.mode = crate::fx::NotepanMode::Alternate;
                }
            }
        }
        if always_wide {
            // どの音も大きく振れて、反対の側が下がった分 (ランダムの平均との差、2 dB) を補う
            bass_len::scale_volume(t, &mut b.clips, 1.26, "_pan");
        }
    }
    // マスターの幅: ドロップで広げ、ヴァース・ビルド・ブレイクは少し狭める (セットアップ・イントロ・アウトロはそのまま)
    for sec in &p.secs {
        use crate::score::SectionKind as K;
        let w = match sec.kind() {
            K::Drop => 1.35,
            K::Verse | K::Build | K::Break => 0.85,
            _ => 1.0,
        };
        let clip = b.env(&format!("hold_{w}"), &format!("0={w} 1={w}"), false);
        b.master.push(crate::score::Placement {
            clip,
            at: crate::score::Pos::bar(sec.at),
            loops: 1,
            transpose: 0,
            octave: 0,
            follow: Follow::None,
            param: Some("fx.width.amount".into()),
            ahead: 0.0,
        });
    }
}

/// タムの 1 音ごとのパンの深さ (低めの音なので打楽器の中では控えめ)
const TOMS_PAN: f32 = 0.6;

/// 固定のパン ([`SIDES`])。`Hooks::mixed` の後 (トラックと配置が出そろってから) に呼ぶ。チップチューンは [`stereo`] の配置のまま。
/// パンはセクションごとに決め、変わる所だけオートメーションを置く:
/// - 逆の側の相手がその区間の半分以上で鳴っていなければ、控えめな方の値
/// - ブレイク・落ちサビ・キックの無い区間と、主旋律 ([`TUNES`]) の鳴らないビルドの鍵盤は中央 (主題を 1 人で弾く大きな音で、左右の相手がいない)
/// - 主旋律も鍵盤も歌も無い区間の和音・スタブは、その区間の主役なので控えめな方の値
pub fn place(b: &mut Builder, p: &Plan) {
    use super::Part;
    if p.genre.family == Family::Chip {
        return;
    }
    let s = side(p.seed);
    // 後から作るタム (フィル) も 1 音ごとに左右へ
    if let Some(t) = b.tracks.iter_mut().find(|t| t.name == "toms")
        && !t.fx.iter().any(|f| matches!(f, FxSpec::Notepan(_)))
    {
        t.fx.push(fx!(Notepan { depth: TOMS_PAN }));
    }
    let lone_gtr = !b.has("gtr2");
    // 鳴る小節 (ビルドのロールも数える)
    let bars: std::collections::BTreeMap<String, BTreeSet<u32>> = b
        .tracks
        .iter()
        .map(|t| (t.name.clone(), note_bars(b, &t.name, true)))
        .collect();
    let most = |name: &str, x: &super::Sec| {
        bars.get(name)
            .is_some_and(|v| v.range(x.at..x.end()).count() * 2 >= x.bars as usize)
    };
    let cap = |name: &str| {
        SIDES_MAX
            .iter()
            .find(|x| x.0 == p.genre.id.as_str() && x.1 == name)
            .map_or(1.0, |x| x.2)
    };
    // 1 音ごとに左右へ動くアルペジオには固定のパンを重ねず、相手にも数えない
    let arp_moves = b
        .tracks
        .iter()
        .any(|t| t.name == "arp" && t.fx.iter().any(|f| matches!(f, FxSpec::Notepan(_))));
    let fixed = |name: &str| !(name == "arp" && arp_moves) && cap(name) > 0.0;
    // パンは反対の側を下げるだけなので、振るほど小さくなる。その大きさ (左右のエネルギーの合計と、モノラルの和の中間)
    let level = |x: f32| {
        let far = 1.0 - x.abs();
        ((1.0 + far * far).sqrt() * (1.0 + far)).sqrt()
    };
    // (トラック名, パン, 音量の補い, 区間ごとの切り替え)
    let mut lanes = vec![];
    for t in &b.tracks {
        // ギャップに残す 1 音 (`gap_<元のトラック>`) は元のトラックと同じ場所
        let name = t.name.strip_prefix("gap_").unwrap_or(&t.name);
        let Some((group, &(_, pan, alone))) = SIDES
            .iter()
            .find_map(|g| Some((g, g.iter().find(|x| x.0 == name)?)))
        else {
            continue;
        };
        if name == "arp" && arp_moves {
            continue;
        }
        let (pan, alone) = if name == "gtr" && lone_gtr {
            (0.6, 0.4)
        } else {
            (pan, alone)
        };
        let max = cap(name);
        // `+ 0.0` は -0 を 0 に
        let at = |x: f32| x.clamp(-max, max) * s + 0.0;
        let want: Vec<(u32, Option<f32>)> = p
            .secs
            .iter()
            .map(|x| {
                if bars[&t.name].range(x.at..x.end()).next().is_none() {
                    return (x.at, None);
                }
                let tune = TUNES.iter().any(|n| most(n, x));
                let solo = matches!(x.part, Part::Quiet | Part::Break)
                    || !most("kick", x)
                    || x.part == Part::Build && !tune;
                let main = !tune && !most("keys", x) && !most("vox", x);
                let v = if name == "keys" && solo {
                    0.0
                } else if matches!(name, "chords" | "stab_loop") && main
                    || !group.iter().any(|o| {
                        o.1 * pan < 0.0 && fixed(o.0) && most(o.0, x) && !(o.0 == "keys" && solo)
                    })
                {
                    at(alone)
                } else {
                    at(pan)
                };
                (x.at, Some(v))
            })
            .collect();
        // 鳴る区間がどれも同じ値なら固定のパンだけ
        let mut vals = want.iter().filter_map(|x| x.1);
        let first = vals.next().unwrap_or(at(pan));
        let home = if vals.all(|v| v == first) {
            first
        } else {
            at(pan)
        };
        let mut now = home;
        let mut lane = vec![];
        for (bar, v) in want {
            let v = v.unwrap_or(home);
            // いつもと違う場所の区間は、続いていても頭ごとに置く
            if v != now || v != home {
                lane.push((bar, v));
                now = v;
            }
        }
        // 大きく振っても、控えめな方の値のときの大きさを保つ
        lanes.push((t.name.clone(), home, level(at(alone)) / level(home), lane));
    }
    for (name, home, gain, lane) in lanes {
        let t = b.tracks.iter_mut().find(|t| t.name == name).unwrap();
        t.pan = home;
        if gain > 1.0 {
            bass_len::scale_volume(t, &mut b.clips, gain, "_pan");
        }
        for (bar, v) in lane {
            b.hold(&name, "pan", bar, v);
        }
    }
}

// ---------------------------------------------------------------------------
// スウィング (docs/sound_design.md「ハウス」「ディープハウス」)
// ---------------------------------------------------------------------------

/// スウィング (MPC / TR-909 のシャッフル): 16 分の刻みで、8 分の中の 2 つ目の 16 分を遅らせる。量と掛けるトラックは
/// ジャンルの表 ([`SoundDef::swing`]。50 % がストレート、66.7 % が 3 連)。キック・クラップ・コードはストレートのまま
/// (909 も楽器ごとに掛け外しできる)。バッキング ([`super::backing::BackingDef`]) の `swing` のトラックにも同じ量で掛け、
/// `swing8` のトラックには 8 分のスウィング (拍の中の 2 つ目の 8 分を同じ割合だけ遅らせる) を掛ける。量は曲で 1 つ
/// (ジャンルの表が無ければ [`super::backing::SWING`])。乱数は別の系列 ("groove") なので他は変わらない。
/// 作曲の最後に呼ぶ (clip を `<名前>_sw` に差し替える)
pub fn groove(b: &mut Builder, p: &Plan) {
    use crate::score::Token;
    let bk = p.genre.backing;
    let (bk16, bk8) = bk.map_or((&[][..], &[][..]), |d| (d.swing, d.swing8));
    let (amounts, tracks) = match p.genre.sound.swing {
        Some(x) => x,
        None if !bk16.is_empty() || !bk8.is_empty() => (super::backing::SWING, &[][..]),
        None => return,
    };
    // 2 進で割り切れる長さ (1/128 拍単位) にして、ループの長さに誤差を溜めない
    let k = *Rng::new(p.seed, "groove").pick(amounts);
    let all = tracks
        .iter()
        .chain(bk16)
        .map(|t| (*t, 0.5))
        .chain(bk8.iter().map(|t| (*t, 1.0)));
    for (name, unit) in all {
        // unit = スウィングの単位 (拍)。16 分なら 8 分 (0.5 拍) の中、8 分なら 1 拍の中の 2 つ目を遅らせる
        let (first, second) = (unit * k / 64.0, unit * (64.0 - k) / 64.0);
        let Some(ti) = b.tracks.iter().position(|t| t.name == name) else {
            continue;
        };
        let used: BTreeSet<String> = b.tracks[ti]
            .clips
            .iter()
            .filter(|c| c.param.is_none() && !c.clip.ends_with("_sw"))
            .map(|c| c.clip.clone())
            .collect();
        for clip in used {
            let Some(seq) = b.clips[&clip].notes.clone() else {
                continue;
            };
            // 半単位の音・休符 (単位の頭か裏から) と、単位の頭から始まる単位の倍数の長さだけなら書き換えられる
            let (mut pos, mut out, mut swung) = (0.0f64, vec![], false);
            let mut ok = true;
            for mut t in seq.0 {
                let dur = match &mut t {
                    Token::Note { dur, .. } | Token::Rest { dur } => dur,
                    Token::Bar => {
                        out.push(t);
                        continue;
                    }
                };
                let even = (pos / unit).fract() == 0.0;
                let d = *dur;
                if d == unit / 2.0 {
                    *dur = if even { first } else { second };
                    swung |= !even;
                } else if !(even && (d / unit).fract() == 0.0) {
                    ok = false;
                    break;
                }
                pos += d;
                out.push(t);
            }
            if !ok || !swung {
                continue;
            }
            let sw = format!("{clip}_sw");
            let mut c = b.clips[&clip].clone();
            c.notes = Some(crate::score::NoteSeq(out));
            b.clips.insert(sw.clone(), c);
            for pl in b.tracks[ti].clips.iter_mut().filter(|c| c.clip == clip) {
                pl.clip = sw.clone();
            }
        }
    }
}
