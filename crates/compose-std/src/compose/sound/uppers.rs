//! 上物の音色の族 (docs/sound_design.md「上物の音色の候補」): 主旋律以外の上物 (パッド・コード・アルペジオ・鍵盤・ベース) の
//! 音色を、プリセットはそのままに「型」(明るい / 暗い × 速い / 遅いアタック、波形の混ぜ方・声数・デチューン・
//! フィルタ・エンベロープの形) を曲ごとに 1 つ引いて変える。`vary` (小さな揺らぎ) と違い、別の音に聞こえる大きさの
//! 離散的な差で、似かよりの指紋 (`sameness_report`) では型ごとに別の音色として数える。
//!
//! - 表 [`TABLE`] は (トラック, プリセット) ごと。プリセットはジャンル専用なので、型もジャンル間で共有しない
//! - 先頭の型は元の音 (`素`)。型の値は今の値への倍率・置き換え (曲ごとのカットオフ・トラックの上書きを保つ)
//! - 乱数はトラックごとの専用の系列 (`shape:<トラック>`)。音符・構成・主旋律の音色・ドラムは変わらない
//! - 音量は型ごとの倍率 (同じフレーズのソロの RMS を元の音に揃える。テスト `upper_shapes_sane`)
//! - 合成エンジンの機能は足さない (既存のパラメータの組み合わせだけ)。EQ のブーストは使わない
//! - 主旋律 (`lead*`・`riff`・`vox`) とドラムは対象外

use crate::compose::{Builder, Plan, Rng};
use crate::score::Instrument;
use crate::synth::{Preset, SynthParams, Wave};

/// 型: (名前, 音量の倍率, 変え方)
pub struct Shape {
    pub name: &'static str,
    pub gain: f32,
    pub f: fn(&mut SynthParams),
}

const fn sh(name: &'static str, gain: f32, f: fn(&mut SynthParams)) -> Shape {
    Shape { name, gain, f }
}

/// 元の音 (型の候補の先頭)
const PLAIN: Shape = sh("素", 1.0, |_| {});

// --- シンセウェーブ (レトロなアナログ / FM 鍵盤の族) ---

/// シーケンスベース (synth_bass・synth_saw_bass): 丸い (フィルタを閉じてエンベロープを浅く) / 硬い (持続を短く・エンベロープを深く)
const SW_BASS: &[Shape] = &[
    PLAIN,
    sh("丸い", 1.12, |s| {
        s.filter.cutoff *= 0.5;
        s.filter.env *= 0.3;
        s.filter.reso = 0.0;
    }),
    sh("硬い", 1.58, |s| {
        s.sustain *= 0.5;
        s.decay *= 0.8;
        s.filter.env += 0.8;
        s.filter.reso += 0.15;
    }),
];

/// ポリシンセのパッド (synth_pad・synth_poly_pad): スウェル (遅く暗い、saw だけ) / 明るい (速く開いて広い、矩形波を厚く)。
/// パッドのカットオフはセクションで書き換える (オートメーション) ので、明暗は osc2 の混ぜ方とデチューンでも付ける
const SW_PAD: &[Shape] = &[
    PLAIN,
    sh("スウェル", 1.42, |s| {
        s.attack = 0.9;
        s.release *= 1.4;
        s.osc2_level = 0.0;
        s.filter.cutoff *= 0.7;
    }),
    sh("明るい", 0.67, |s| {
        s.attack = 0.06;
        s.osc2_level *= 1.6;
        s.filter.cutoff *= 1.35;
        s.detune *= 1.4;
    }),
];

/// ブラスのスタブ (synth_brass): 柔らか (遅いフィルタ) / スタブ (短く弾く) / PWM 風 (細いパルス + 3 声のデチューン)
const SW_BRASS: &[Shape] = &[
    PLAIN,
    sh("柔らか", 1.0, |s| {
        s.attack = 0.06;
        s.filter.env *= 0.5;
        s.filter.attack *= 2.0;
        s.filter.cutoff *= 1.3;
    }),
    sh("スタブ", 1.38, |s| {
        (s.decay, s.sustain) = (0.2, 0.4);
        s.filter.env *= 1.3;
        s.filter.decay = 0.15;
        s.filter.reso = 0.25;
    }),
    sh("PWM", 1.12, |s| {
        s.duty = 0.15;
        s.unison = 3;
        s.detune *= 1.5;
    }),
];

/// アルペジオのプラック (synth_arp): 矩形 (中空で長め) / saw (レゾナンスで鳴く)
const SW_ARP: &[Shape] = &[
    PLAIN,
    sh("矩形", 0.72, |s| {
        s.duty = 0.5;
        s.decay *= 1.6;
        s.filter.cutoff *= 0.85;
    }),
    sh("saw", 1.57, |s| {
        s.osc = Wave::Saw;
        s.filter.reso = 0.4;
        s.filter.env *= 1.3;
        s.filter.cutoff *= 0.75;
    }),
];

/// DX 風のエレピ (synth_keys): 柔らか (胴を厚く暗く) / ベル (非整数比の鐘)。短い型・2 声の型は同じ音量で頭の peak が上がりすぎるので入れない
const SW_KEYS: &[Shape] = &[
    PLAIN,
    sh("柔らか", 0.82, |s| {
        s.osc2_level *= 1.5;
        s.filter.cutoff *= 0.6;
        s.decay *= 1.3;
    }),
    sh("ベル", 0.87, |s| {
        s.fm_ratio = 3.5;
        s.decay *= 1.6;
        s.filter.cutoff *= 0.8;
    }),
];

// --- ニューディスコ (クラビ / エレピ / ストリングス / ギターの奏法・音色の違い) ---

/// ファンクのベース (disco_bass): シンセ (saw・スラップ無し) / ミュート (短く暗い) / ゴム (レゾナンスで鳴く)
const ND_BASS: &[Shape] = &[
    PLAIN,
    sh("シンセ", 1.14, |s| {
        s.osc = Wave::Saw;
        s.noise = 0.0;
        s.filter.env *= 0.7;
        s.filter.cutoff *= 1.15;
    }),
    sh("ミュート", 1.95, |s| {
        s.decay *= 0.6;
        s.sustain = 0.2;
        s.filter.cutoff *= 0.8;
        s.filter.env *= 0.8;
    }),
    sh("ゴム", 0.93, |s| {
        s.filter.reso = 0.7;
        s.filter.env *= 1.3;
        s.filter.decay *= 1.8;
    }),
];

/// ストリングスの白玉 (disco_strings): 柔らか (遅く暗い) / 明るい (速く細い、ソリーナ風)
const ND_STRINGS: &[Shape] = &[
    PLAIN,
    sh("柔らか", 1.14, |s| {
        s.attack = 0.6;
        s.release *= 1.3;
        s.filter.cutoff *= 0.7;
    }),
    sh("明るい", 0.89, |s| {
        s.attack = 0.1;
        s.filter.cutoff *= 1.3;
        s.detune *= 0.6;
    }),
];

/// ストリングスの駆け上がり: 明るい (細く開く) / 暗い (厚く閉じる)
const ND_RUN: &[Shape] = &[
    PLAIN,
    sh("明るい", 0.95, |s| {
        s.filter.cutoff *= 1.6;
        s.detune *= 0.5;
    }),
    sh("暗い", 1.04, |s| {
        s.filter.cutoff *= 0.55;
        s.detune *= 1.5;
    }),
];

/// クラビ (disco_clav): ワウ (レゾナンスで長く鳴く) / 丸い (太いパルスで噛みつかない)
const ND_CLAV: &[Shape] = &[
    PLAIN,
    sh("ワウ", 0.95, |s| {
        s.filter.reso = 0.55;
        s.filter.env *= 1.3;
        s.filter.decay *= 2.5;
    }),
    sh("丸い", 0.72, |s| {
        s.duty = 0.45;
        s.decay *= 1.6;
        s.filter.env *= 0.6;
    }),
];

/// カッティングのギター (disco_gtr): ミュート (短い刻み・ワウ浅め) / クリーン (ワウ無し) / 遅いワウ (2 拍周期で深く)
const ND_GTR: &[Shape] = &[
    PLAIN,
    sh("ミュート", 1.3, |s| {
        s.ks_damp = 0.45;
        s.decay *= 0.5;
        s.filter.lfo_depth = 0.3;
    }),
    sh("クリーン", 1.22, |s| {
        s.filter.lfo_depth = 0.0;
        s.filter.cutoff *= 1.5;
        s.filter.reso = 0.2;
    }),
    sh("遅いワウ", 0.99, |s| {
        s.filter.lfo_depth = 1.3;
        s.filter.lfo_period = 2.0;
    }),
];

/// エレピ (disco_keys): 明るい (打鍵の変調を深く) / 柔らか (変調を浅く暗く)
const ND_KEYS: &[Shape] = &[
    PLAIN,
    sh("明るい", 0.95, |s| {
        s.fm_index *= 2.0;
    }),
    sh("柔らか", 0.91, |s| {
        s.fm_index = 0.15;
        s.osc2_level *= 1.4;
        s.filter.cutoff *= 0.7;
    }),
];

// --- テクノ (スタブ・ドローン・パーカッシブなシンセ) ---
// パッド (ドローン)・スタブのカットオフはセクションで書き換える (スイープ・保持) ので、型は声数・デチューン・ノイズ・
// フィルタの LFO・エンベロープ・レゾナンスで付ける

/// 裏打ちのベース (techno_bass): 丸い (レゾナンスとエンベロープを浅く、サブを厚く) / パルス (中空の矩形の胴)
const TC_BASS: &[Shape] = &[
    PLAIN,
    sh("丸い", 0.95, |s| {
        s.filter.reso = 0.1;
        s.filter.env *= 0.6;
        s.sub = 0.7;
    }),
    sh("パルス", 0.66, |s| {
        (s.osc, s.duty) = (Wave::Pulse, 0.35);
    }),
];

/// ドローン (techno_drone・techno_pulse_drone): 厚い (5 声で広く) / 静か (揺れを浅く、ノイズ無し、遅い立ち上がり) /
/// 揺れ (フィルタの LFO を深く、レゾナンスで鳴く)
const TC_DRONE: &[Shape] = &[PLAIN, DRONE_THICK, sh("静か", 1.2, drone_quiet), DRONE_SWAY];
/// techno_pulse_drone の型。静かの倍率だけ 1.16 (声の頭から音の高さが効くようになって (シンセの声の始まりの修正)
/// 和音の位相の揃い方が変わり、1.2 では peak が 0.90 になった)
const TC_PULSE_DRONE: &[Shape] = &[
    PLAIN,
    DRONE_THICK,
    sh("静か", 1.16, drone_quiet),
    DRONE_SWAY,
];
const DRONE_THICK: Shape = sh("厚い", 0.94, |s| {
    s.unison = 5;
    s.detune *= 1.4;
});
const DRONE_SWAY: Shape = sh("揺れ", 0.93, |s| {
    s.filter.lfo_depth *= 1.7;
    s.filter.reso += 0.15;
});
fn drone_quiet(s: &mut SynthParams) {
    s.filter.lfo_depth *= 0.4;
    s.noise = 0.0;
    s.attack = 1.6;
}

/// スタブ (techno_stab): ダブ (長く尾を引く柔らかい和音) / 硬い (レゾナンスで弾いて短く) / 中空 (1 声 + 上の矩形波を厚く)
const TC_STAB: &[Shape] = &[
    PLAIN,
    sh("ダブ", 0.6, |s| {
        (s.decay, s.release) = (0.6, 0.5);
        s.filter.reso = 0.15;
        s.filter.env *= 0.7;
    }),
    sh("硬い", 1.12, |s| {
        s.decay = 0.12;
        s.filter.reso = 0.5;
        s.filter.env *= 1.4;
    }),
    sh("中空", 0.78, |s| {
        s.unison = 1;
        s.osc2_level = 0.4;
    }),
];

/// アルペジオ (techno_pluck・techno_fm_pluck): 長い (減衰を 2 倍、レゾナンス) / 暗い (ローパスを下げ、上の倍音を抜く)
const TC_ARP: &[Shape] = &[
    PLAIN,
    sh("長い", 0.71, |s| {
        s.decay *= 2.0;
        s.filter.reso += 0.15;
    }),
    sh("暗い", 1.09, |s| {
        s.filter.cutoff *= 0.6;
        s.osc2_level = 0.0;
    }),
];

/// 鍵盤 (techno_keys): ベル (非整数比の鐘) / 柔らか (変調を浅く暗く)
const TC_KEYS: &[Shape] = &[
    PLAIN,
    sh("ベル", 1.22, |s| s.fm_ratio = 3.5),
    sh("柔らか", 1.02, |s| {
        s.fm_index = 0.2;
        s.filter.cutoff *= 0.6;
    }),
];

// --- ディープハウス (エレピ・オルガン・温かいパッド)。マスターの高域の余裕が小さい (`master_highs`) ので明るくしない ---

/// ベース (deep_sub_bass・deep_roll_bass): 丸い (ローパスを下げレゾナンス無し) / 胴 (ローパスを上げて 200〜500 Hz の胴を出す)
const DH_BASS: &[Shape] = &[
    PLAIN,
    sh("丸い", 1.1, |s| {
        s.filter.cutoff *= 0.7;
        s.filter.reso = 0.0;
    }),
    sh("胴", 0.97, |s| {
        s.filter.cutoff *= 1.4;
        s.filter.reso += 0.1;
    }),
];

/// パッド (deep_pad・deep_string_pad): 速い (立ち上がりを速く、狭いデチューン) / 広い (デチューンを広げ、遅い立ち上がり)
const DH_PAD: &[Shape] = &[
    PLAIN,
    sh("速い", 0.83, |s| {
        s.attack = 0.3;
        s.release *= 0.7;
        s.detune *= 0.7;
    }),
    sh("広い", 1.11, |s| {
        s.detune *= 1.6;
        s.spread = 1.0;
        s.attack *= 1.3;
    }),
];

/// スタブ (deep_stab): 長い (オルガンのように伸ばす) / 丸い (上の矩形波とクリックを抜いたサイン)
const DH_STAB: &[Shape] = &[
    PLAIN,
    sh("長い", 0.65, |s| {
        (s.decay, s.release) = (0.6, 0.3);
    }),
    sh("丸い", 1.02, |s| {
        s.osc2_level = 0.05;
        s.noise = 0.0;
    }),
];

/// 鍵盤 (deep_keys): ベル (低い比の鐘) / 柔らか (上のサインを抜いて暗く)
const DH_KEYS: &[Shape] = &[
    PLAIN,
    sh("ベル", 0.98, |s| s.fm_ratio = 3.0),
    sh("柔らか", 1.02, |s| {
        s.filter.cutoff *= 0.6;
        s.osc2_level = 0.0;
    }),
];

// --- ダブステップ (暗いパッド・ベル・プラック) ---

/// パッド (dub_pad・dub_air_pad): 暗い (ローパスを下げ遅く、フィルタの LFO を深く) / 薄い (2 声の狭いデチューンで速く)
const DB_PAD: &[Shape] = &[
    PLAIN,
    sh("暗い", 1.22, |s| {
        s.filter.cutoff *= 0.6;
        s.attack = 1.0;
        s.filter.lfo_depth += 0.4;
    }),
    sh("薄い", 0.98, |s| {
        s.unison = 2;
        s.detune *= 0.6;
        s.attack = 0.3;
    }),
];

/// コードの鍵盤 (dub_keys・dub_bell_keys): プラック (短く弾く) / 長い (減衰とリリースを伸ばす)
const DB_CHORDS: &[Shape] = &[
    PLAIN,
    sh("プラック", 1.49, |s| {
        s.decay *= 0.45;
        s.sustain = 0.0;
        s.filter.cutoff *= 0.8;
    }),
    sh("長い", 0.81, |s| {
        s.decay *= 1.8;
        s.release *= 1.5;
    }),
];

/// 主題の鍵盤 (dub_keys・dub_bell_keys): 柔らか (暗く) / 細い (胴を薄く短く)
const DB_KEYS: &[Shape] = &[
    PLAIN,
    sh("柔らか", 1.03, |s| s.filter.cutoff *= 0.6),
    sh("細い", 1.24, |s| {
        s.osc2_level *= 0.5;
        s.decay *= 0.6;
    }),
];

/// ダブサイレン (dub_siren): 速い (半拍で上下) / 遅い (2 拍で上下)
const DB_SIREN: &[Shape] = &[
    PLAIN,
    sh("速い", 1.0, |s| s.lfo1.sync = 0.5),
    sh("遅い", 1.0, |s| s.lfo1.sync = 2.0),
];

// --- サイケデリックトランス (転がるベース・16 分のシーケンス・効果音) ---

/// 転がるベース (psy_bass): 丸い (フィルタの弾きを浅く) / 硬い (レゾナンスで弾く)
const PS_BASS: &[Shape] = &[
    PLAIN,
    sh("丸い", 1.0, |s| {
        s.filter.env *= 0.6;
        s.filter.cutoff *= 0.8;
    }),
    sh("硬い", 1.0, |s| {
        s.filter.reso = 0.45;
        s.filter.env += 0.8;
    }),
];

/// アシッドのシーケンス (psy_acid): 鳴き (レゾナンスを上げて閉じるのを遅く) / 暗い / 滑る (グライドを長く)
const PS_ACID: &[Shape] = &[
    PLAIN,
    sh("鳴き", 1.0, |s| {
        s.filter.reso = 0.9;
        s.filter.decay *= 1.6;
    }),
    sh("暗い", 1.0, |s| {
        s.filter.cutoff *= 0.6;
        s.filter.env *= 0.8;
    }),
    sh("滑る", 1.0, |s| s.glide = 0.09),
];

/// うなる FM のシーケンス (psy_fm): 金属 (非整数比) / 柔らか (変調の頭を浅く)
const PS_FM: &[Shape] = &[
    PLAIN,
    sh("金属", 1.0, |s| s.fm_ratio = 3.5),
    sh("柔らか", 1.0, |s| {
        if let Some(m) = s.mods.first_mut() {
            m.depth *= 0.5;
        }
        s.filter.cutoff *= 0.7;
    }),
];

/// 効果音 (psy_zap): 金属 (FM の比を上げる) / 長い (落ちる音程を伸ばす)
const PS_ZAP: &[Shape] = &[
    PLAIN,
    sh("金属", 0.65, |s| s.fm_ratio = 3.0),
    sh("長い", 0.82, |s| {
        s.env2.decay *= 2.5;
        s.decay *= 1.5;
    }),
];

// --- 元の 5 ジャンル (候補が 2 以下の役割を 3 以上に)。型の値は役割の共通の形 (プリセットがジャンルごとに違うので、
// 同じ形でもジャンル間で同じ音にはならない) ---

/// パッド (house・trance・big room・euro-beat のパッド): 速い (立ち上がりを速く、狭いデチューン) / 広い (デチューンを広げ遅く)
const PAD: &[Shape] = &[
    PLAIN,
    sh("速い", 0.81, pad_fast),
    sh("広い", 1.06, pad_wide),
];
/// 立ち上がりが元から速いパッド (glass_pad・string_pad): 同じ型で、速い型の音量の倍率だけ違う
const PAD_QUICK: &[Shape] = &[
    PLAIN,
    sh("速い", 0.97, pad_fast),
    sh("広い", 1.06, pad_wide),
];

fn pad_fast(s: &mut SynthParams) {
    s.attack = s.attack.min(0.15);
    s.detune *= 0.7;
}

fn pad_wide(s: &mut SynthParams) {
    s.detune *= 1.5;
    s.attack *= 1.4;
}

/// プラック (trance・big room のアルペジオ、big room のコード): 長い (減衰を伸ばしレゾナンス) / 暗い (エンベロープを浅く)
const PLUCK: &[Shape] = &[
    PLAIN,
    sh("長い", 0.76, |s| {
        s.decay *= 1.8;
        s.filter.reso += 0.1;
    }),
    sh("暗い", 1.08, |s| {
        s.filter.env *= 0.6;
        s.filter.cutoff *= 0.8;
    }),
];

/// ローリングベース (trance_rolling_bass)・ユーロビートのベース: 丸い / 硬い (シンセウェーブのベースと同じ形)
const ROLL_BASS: &[Shape] = SW_BASS;

/// FM ベース (ユーロビート): 硬い (変調を深く) / 丸い (変調を浅く、サブを厚く)
const FM_BASS: &[Shape] = &[
    PLAIN,
    sh("硬い", 1.02, |s| s.fm_index *= 1.6),
    sh("丸い", 0.86, |s| {
        s.fm_index *= 0.5;
        s.sub = 0.5;
    }),
];

/// トランスのゲート (trance_gate): ゲートの切れ (リリース) は型なので変えない。厚い (デチューンを広く) / 暗い
const GATE: &[Shape] = &[
    PLAIN,
    sh("厚い", 0.99, |s| s.detune *= 1.4),
    sh("暗い", 1.02, |s| s.filter.cutoff *= 0.65),
];

/// ユーロビートのブラス (euro_brass): 立ち上がり (`eurobeat_backing_sound`) は変えない。厚い / 暗い / 短い
const EURO_BRASS: &[Shape] = &[
    PLAIN,
    sh("厚い", 0.9, |s| {
        s.unison = 5;
        s.detune *= 1.3;
    }),
    sh("暗い", 1.05, |s| {
        s.filter.env *= 0.6;
        s.filter.cutoff *= 0.8;
    }),
    sh("短い", 1.66, |s| {
        s.sustain *= 0.5;
        s.filter.decay *= 0.6;
    }),
];

/// 撥弦 (ks_pluck、ユーロビートのアルペジオ): 明るい (ダンピングを弱く) / こもる (強く)
const KS: &[Shape] = &[
    PLAIN,
    sh("明るい", 0.97, |s| {
        s.ks_damp = (s.ks_damp - 0.2).max(0.0)
    }),
    sh("こもる", 1.07, |s| s.ks_damp += 0.25),
];

/// チップチューンの三角波 (chip_tri): 2A03 の三角波は音量・音色が変えられないので、音程の揺れと長さだけ。
/// ビブラート (ソフトウェアの音程の揺れ) / しゃくり (頭で 1 半音下から上がる)。短く切る型は同じ音量で揃えられない
/// (三角波は音量を変えられない) ので入れない
const CHIP_TRI: &[Shape] = &[
    PLAIN,
    sh("ビブラート", 1.0, |s| {
        s.lfo1 = crate::synth::LfoParams {
            rate: 6.0,
            delay: 0.25,
            ..Default::default()
        };
        s.mods.push(crate::synth::ModRoute {
            src: crate::synth::ModSrc::Lfo1,
            dst: crate::synth::ModDst::Pitch,
            depth: 0.2,
        });
    }),
    sh("しゃくり", 1.0, |s| {
        s.env2 = crate::synth::EnvParams {
            attack: 0.001,
            decay: 0.05,
            sustain: 0.0,
            release: 0.02,
        };
        s.mods.push(crate::synth::ModRoute {
            src: crate::synth::ModSrc::Env2,
            dst: crate::synth::ModDst::Pitch,
            depth: -1.0,
        });
    }),
];

/// チップチューンの 12.5% のパルス (chip_pulse12、アルペジオ): デューティ比を 25% / 50% に
const CHIP_DUTY: &[Shape] = &[
    PLAIN,
    sh("25%", 0.76, |s| s.duty = 0.25),
    sh("50%", 0.65, |s| s.duty = 0.5),
];

/// (トラック, プリセット, 型の候補)。オクターブ下げ (テストのソロのフレーズ) はトラックで決める
pub const TABLE: &[(&str, Preset, &[Shape])] = &[
    ("bass", Preset::SynthBass, SW_BASS),
    ("bass", Preset::SynthSawBass, SW_BASS),
    ("pad", Preset::SynthPad, SW_PAD),
    ("pad", Preset::SynthPolyPad, SW_PAD),
    ("pad2", Preset::SynthPad, SW_PAD),
    ("chords", Preset::SynthBrass, SW_BRASS),
    ("arp", Preset::SynthArp, SW_ARP),
    ("keys", Preset::SynthKeys, SW_KEYS),
    ("bass", Preset::DiscoBass, ND_BASS),
    ("pad", Preset::DiscoStrings, ND_STRINGS),
    ("pad2", Preset::DiscoStrings, ND_STRINGS),
    ("arp", Preset::DiscoStrings, ND_RUN),
    ("chords", Preset::DiscoClav, ND_CLAV),
    ("gtr", Preset::DiscoGtr, ND_GTR),
    ("keys", Preset::DiscoKeys, ND_KEYS),
    ("bass", Preset::TechnoBass, TC_BASS),
    ("pad", Preset::TechnoDrone, TC_DRONE),
    ("pad", Preset::TechnoPulseDrone, TC_PULSE_DRONE),
    ("chords", Preset::TechnoStab, TC_STAB),
    ("arp", Preset::TechnoPluck, TC_ARP),
    ("arp", Preset::TechnoFmPluck, TC_ARP),
    ("keys", Preset::TechnoKeys, TC_KEYS),
    ("bass", Preset::DeepSubBass, DH_BASS),
    ("bass", Preset::DeepRollBass, DH_BASS),
    ("pad", Preset::DeepPad, DH_PAD),
    ("pad", Preset::DeepStringPad, DH_PAD),
    ("pad2", Preset::DeepPad, DH_PAD),
    ("chords", Preset::DeepStab, DH_STAB),
    ("keys", Preset::DeepKeys, DH_KEYS),
    ("pad", Preset::DubPad, DB_PAD),
    ("pad", Preset::DubAirPad, DB_PAD),
    ("pad2", Preset::DubPad, DB_PAD),
    ("chords", Preset::DubKeys, DB_CHORDS),
    ("chords", Preset::DubBellKeys, DB_CHORDS),
    ("keys", Preset::DubKeys, DB_KEYS),
    ("keys", Preset::DubBellKeys, DB_KEYS),
    ("siren", Preset::DubSiren, DB_SIREN),
    ("bass", Preset::PsyBass, PS_BASS),
    ("arp", Preset::PsyAcid, PS_ACID),
    ("arp", Preset::PsyFm, PS_FM),
    ("chords", Preset::PsyAcid, PS_ACID),
    ("chords", Preset::PsyFm, PS_FM),
    ("zap", Preset::PsyZap, PS_ZAP),
    ("pad", Preset::WarmPad, PAD),
    ("pad", Preset::PwmPad, PAD),
    ("pad", Preset::Pad, PAD),
    ("pad", Preset::SweepPad, PAD),
    ("pad", Preset::DarkPad, PAD),
    ("pad", Preset::GlassPad, PAD_QUICK),
    ("pad", Preset::StringPad, PAD_QUICK),
    ("pad", Preset::ChoirPad, PAD),
    ("bass", Preset::TranceRollingBass, ROLL_BASS),
    ("chords", Preset::TranceGate, GATE),
    ("arp", Preset::TrancePluck, PLUCK),
    ("arp", Preset::Pluck, PLUCK),
    ("chords", Preset::Pluck, PLUCK),
    ("chords", Preset::BigroomPluck, PLUCK),
    ("bass", Preset::FmBass, FM_BASS),
    ("bass", Preset::EuroBass, ROLL_BASS),
    ("chords", Preset::EuroBrass, EURO_BRASS),
    ("arp", Preset::KsPluck, KS),
    ("tri", Preset::ChipTri, CHIP_TRI),
    ("arp", Preset::ChipPulse12, CHIP_DUTY),
];

/// 相性の悪い組 (トラック a, 型 a, トラック b, 型 b): 両方が出たら b を元の音にする
/// - シンセウェーブ: 明るいパッドと PWM のブラスはどちらも速く開いた広い持続音で、同じ帯域 (0.5〜3 kHz) で濁る
/// - ニューディスコ: ワウのクラビと遅いワウのギターは同じ中域で両方がうねり、刻みの輪郭がぼやける
const CLASH: &[(&str, &str, &str, &str)] = &[
    ("pad", "明るい", "chords", "PWM"),
    ("chords", "ワウ", "gtr", "遅いワウ"),
];

/// そのトラックの型の候補から 1 つ引く (表に無ければ None)。同じ seed なら同じ型
fn pick(seed: u64, track: &str, preset: Preset) -> Option<&'static Shape> {
    let (_, _, xs) = TABLE.iter().find(|(t, p, _)| *t == track && *p == preset)?;
    Some(Rng::new(seed, &format!("shape:{track}")).pick(xs))
}

/// 曲のトラック (名前, 音源) ごとの型。相性の悪い組 ([`CLASH`]) は後ろのトラックを元の音に戻す
fn choose(seed: u64, tracks: &[(&str, Option<Preset>)]) -> Vec<Option<&'static Shape>> {
    const PLAIN_REF: &Shape = &PLAIN;
    let mut v: Vec<_> = tracks
        .iter()
        .map(|&(t, p)| p.and_then(|p| pick(seed, t, p)))
        .collect();
    let has = |v: &[Option<&Shape>], t: &str, n: &str| {
        tracks
            .iter()
            .zip(v)
            .any(|(x, s)| x.0 == t && s.is_some_and(|s| s.name == n))
    };
    for &(ta, na, tb, nb) in CLASH {
        if has(&v, ta, na) {
            for (x, s) in tracks.iter().zip(v.iter_mut()) {
                if x.0 == tb && s.is_some_and(|s| s.name == nb) {
                    *s = Some(PLAIN_REF);
                }
            }
        }
    }
    v
}

fn preset_of(inst: &Instrument) -> Option<Preset> {
    match inst {
        Instrument::Synth(s) => s.preset,
        _ => None,
    }
}

/// トラックごとの型の名前 (元の音・表に無いトラックは None)。似かよりの指紋で型ごとに別の音色として数える
pub fn labels(seed: u64, tracks: &[crate::score::Track]) -> Vec<Option<&'static str>> {
    let ts: Vec<_> = tracks
        .iter()
        .map(|t| (t.name.as_str(), preset_of(&t.inst)))
        .collect();
    choose(seed, &ts)
        .into_iter()
        .map(|x| x.map(|x| x.name).filter(|&n| n != PLAIN.name))
        .collect()
}

/// 譜面に短く書けるよう丸める (型で倍率を掛けた値)
fn tidy(s: &mut SynthParams) {
    let r = |x: &mut f32, step: f64| *x = ((*x as f64 / step).round() * step) as f32;
    for x in [&mut s.attack, &mut s.decay, &mut s.sustain, &mut s.release] {
        r(x, 0.001);
    }
    let f = &mut s.filter;
    r(&mut f.cutoff, 1.0);
    for x in [
        &mut f.env,
        &mut f.reso,
        &mut f.decay,
        &mut f.attack,
        &mut f.lfo_depth,
    ] {
        r(x, 0.001);
    }
    for x in [&mut s.detune, &mut s.osc2_level, &mut s.fm_index] {
        r(x, 0.001);
    }
}

/// トラックを定義した直後 (`define_tracks` の後、オートメーションを書く前) に呼ぶ
pub fn apply(b: &mut Builder, p: &Plan) {
    let ts: Vec<_> = b
        .tracks
        .iter()
        .map(|t| (t.name.as_str(), preset_of(&t.inst)))
        .collect();
    let picks = choose(p.seed, &ts);
    for (t, x) in b.tracks.iter_mut().zip(picks) {
        if let (Instrument::Synth(s), Some(x)) = (&mut t.inst, x)
            && x.name != PLAIN.name
        {
            (x.f)(s);
            tidy(s);
            // 譜面に短く書けるよう 4 桁に丸める (f64 で丸めてから f32 に)
            t.volume = ((t.volume as f64 * x.gain as f64 * 1e4).round() / 1e4) as f32;
        }
    }
}
