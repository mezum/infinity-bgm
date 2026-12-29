//! 曲ごとの音色の揺らぎ (docs/sound_design.md「曲ごとの音色の揺らぎ」): 音色の選択が同じでも曲ごとに雰囲気が変わるよう、
//! 音源 (フィルタ・エンベロープ・デチューン・osc2・ノイズ・FM の深さ) とチェーン (リバーブ・ディレイ・揺れ物・ドライブ・EQ の傾き・
//! 幅) の値を、役割ごとに決めた範囲で揺らす。
//!
//! - 乱数はトラックごとの専用の系列 (`timbre:<役割の鍵>`)。既存の乱数の並びは変わらず、同じ seed なら同じ値。
//!   重ねの写し (rlead / rkeys、ゴーストキック) は元のトラックと同じ鍵なので同じ値になる
//! - 書き出す譜面は「プリセット + 上書き」のままで、揺らした値がそのまま書かれる (保存済みの譜面の解釈は変わらない)
//! - ミックスの土台 (キックの音程・ベースの低域・サブ・サイドチェイン・ダッキング・パン・音量) は揺らさない。
//!   ジャンルらしさを決める値 (トランスのゲートのリリース、ユーロビートのリードのアタック、ダブステップのウォブル、
//!   チップチューンの 2A03 の制約、テクノのランブル) も揺らさない
//! - 明るさは両方向に揺らす (高域の戻しの基準に合わせ、暗い方だけに偏らない)。上向きは下向きより狭く、ベル系のローパスは
//!   上げない (`bell_highs`)。EQ はブーストしない (高域のシェルフは 0 dB を超えない。上向きはカットを浅くする・
//!   シンセのカットオフを開く方で出す)

use crate::GenreDef;
use crate::compose::{Builder, Family, Plan, Rng};
use crate::fx::FxSpec;
use crate::score::{Clip, Instrument, Track};
use crate::synth::{DrumParams, Preset, SynthParams};
use std::collections::BTreeMap;

/// 揺らし方の区分
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Kick,
    /// クラップ・スネア・パーカッション
    Drum,
    /// ハット・シェイカー・シンバル
    Cymbal,
    Bass,
    Lead,
    Keys,
    Pad,
    Chords,
    Arp,
    /// 揺らさない (サブ・三角波・ランブル・変わり目の FX・ウインドチャイム)
    Fixed,
}

/// トラック名 → (役割, 乱数の鍵)
pub fn role(name: &str) -> (Role, &str) {
    use Role::*;
    match name {
        "kick" | "kick_sc" => (Kick, "kick"),
        "clap" | "snare" | "perc" => (Drum, name),
        "hat" | "ohat" | "shaker" | "crash" | "ride" => (Cymbal, name),
        "bass" => (Bass, name),
        // ユーロビートのリフ (`riff`) は lead から分けたトラックなので lead と同じ系列 (分ける前と同じ値)
        "lead" | "rlead" | "riff" => (Lead, "lead"),
        "lead2" | "gtr_lead" | "vox" | "lead_alt" => (Lead, name),
        // 主旋律の層 (lead_layers)。ユーロビートの今までの層 `lead_wide` は揺らさない (サビの厚みの基準。Fixed のまま)
        "lead_oct" | "lead_dbl" | "lead_sub" | "lead_5th" | "lead_pluck" | "lead_click" => {
            (Lead, name)
        }
        "keys" | "rkeys" => (Keys, "keys"),
        "ep" | "pno" | "pno_comp" => (Keys, name),
        "pad" | "pad2" | "str" => (Pad, name),
        "chords" | "str_stac" | "power_brass" | "power_pluck" | "chug" | "gtr" | "gtr2"
        | "orch" | "pulse2" => (Chords, name),
        "arp" | "pizz" => (Arp, name),
        _ => (Fixed, name),
    }
}

/// 一様乱数 [lo, hi)
fn u(r: &mut Rng, lo: f32, hi: f32) -> f32 {
    lo + (hi - lo) * r.f() as f32
}

/// x × 2^[lo, hi) (オクターブ・時間の倍率)
fn oct(r: &mut Rng, x: f32, lo: f32, hi: f32) -> f32 {
    x * u(r, lo, hi).exp2()
}

/// 譜面に短く書けるよう丸める (f64 で丸めてから f32 にして、書き出しが 1.101 のような最短の表記になるように)
fn round(x: f32, step: f64) -> f32 {
    ((x as f64 / step).round() * step) as f32
}

/// ジャンルごとの揺らぎの例外 ([`crate::compose::sound::SoundDef::vary`])
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VaryDef {
    /// ベースの音源を揺らさない (チェーンだけ。音源を自分のオートメーションで動かすダブステップのウォブル)
    pub keep_bass: bool,
    /// エンベロープ (減衰・リリース・立ち上がり) を揺らさないトラック (トランスのゲート)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub keep_env: &'static [&'static str],
    /// (トラック, 下限, 上限): リバーブの大きさをジャンルの型の範囲に収める
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub hall: &'static [(&'static str, f32, f32)],
}

impl VaryDef {
    /// 既定値 (例外なし)
    pub const DEFAULT: VaryDef = VaryDef {
        keep_bass: false,
        keep_env: &[],
        hall: &[],
    };
}

/// 作曲の `sound::instruments` の後 (`stereo`・`balance`・`gaps` の前) に呼ぶ
pub fn apply(b: &mut Builder, p: &Plan) {
    let g = p.genre;
    for t in &mut b.tracks {
        let (role, key) = role(&t.name);
        if role == Role::Fixed {
            continue;
        }
        // テクノのランブルは Fixed。ダブステップのウォブル (bass) は音源を揺らさない (チェーンだけ)
        let mut r = Rng::new(p.seed, &format!("timbre:{key}"));
        let before = cutoff(&t.inst);
        match &mut t.inst {
            Instrument::Synth(s) if !(g.sound.vary.keep_bass && role == Role::Bass) => {
                synth(s, role, g, &t.name, &mut r)
            }
            Instrument::Drum(d) => drum(d, role, g, &mut r),
            // 物理モデルのピアノに揺らす値は無い。グランドピアノと同じ数だけ引いて捨て、チェーンの揺らぎを鍵盤がシンセの曲と
            // 同じにする (鍵盤の残響の値がずれると、共有の残響の大きさも変わり、ほかのトラックに響く)
            Instrument::Plugin(x) if x.kind.name() == "piano" => {
                let mut s = Preset::base(Some(Preset::GrandPiano));
                synth(&mut s, role, g, &t.name, &mut r)
            }
            _ => {}
        }
        if role != Role::Kick {
            for f in &mut t.fx {
                fx(f, role, g, &t.name, &mut r);
            }
        }
        if HELD.contains(&role)
            && let (Some(x), Some(y)) = (before, cutoff(&t.inst))
            && x != y
        {
            scale_holds(&mut b.clips, t, y / x);
        }
    }
}

/// 編曲がセクションごとに数字で固定したカットオフ (`Builder::hold`) にも揺らぎの比を掛ける役割。固定した所では音源の値が
/// 鳴らないので、掛けないと揺らぎが聞こえない。ベースと主旋律は除く (303 のつまみ・リフの開閉・ウォブルなど、ジャンルが
/// 値を決めた動き)。掃引 (`Builder::sweep`) はどの役割も変えない (イントロの開閉・ビルドの開き)
const HELD: [Role; 4] = [Role::Pad, Role::Chords, Role::Arp, Role::Keys];

fn cutoff(i: &Instrument) -> Option<f32> {
    match i {
        Instrument::Synth(s) => Some(s.filter.cutoff),
        _ => None,
    }
}

/// `t` の `filter.cutoff` の値が一定のオートメーションを `k` 倍する ([`crate::compose::REST`] で書いたものは静的な値に付いてくるので除く)
fn scale_holds(clips: &mut BTreeMap<String, Clip>, t: &mut Track, k: f32) {
    for p in &mut t.clips {
        if p.param.as_deref() != Some("filter.cutoff") {
            continue;
        }
        let mut c = clips[&p.clip].clone();
        let Some(env) = c.env.as_mut() else { continue };
        let v = env.0[0].1;
        if v < 0.0 || env.0.iter().any(|x| x.1 != v) {
            continue;
        }
        let v = round(v * k, 1.0);
        env.0.iter_mut().for_each(|x| x.1 = v);
        p.clip = format!("hold_{v}");
        clips.entry(p.clip.clone()).or_insert(c);
    }
}

fn drum(d: &mut DrumParams, role: Role, g: &'static GenreDef, r: &mut Rng) {
    // キックは減衰だけ少し (音程・アタック・明るさはサイドチェインの検出とミックスの土台なので変えない)
    if role == Role::Kick {
        d.decay = round(oct(r, d.decay, -0.1, 0.1), 0.01);
        return;
    }
    // ユーロビートのオープンハットは 16 分 1 つで切る長さなので短くする方だけ
    let up = if g.family == Family::Euro && role == Role::Cymbal {
        0.0
    } else {
        0.2
    };
    d.decay = round(oct(r, d.decay, -0.2, up), 0.01);
    // 暗い方は狭く (打楽器がマスターの 4 kHz より上の大半。master_highs)
    d.tone = round((d.tone + u(r, -0.04, 0.06)).clamp(0.0, 1.0), 0.01);
}

fn synth(s: &mut SynthParams, role: Role, g: &'static GenreDef, name: &str, r: &mut Rng) {
    let chip = g.family == Family::Chip;
    // ユーロビートのリードのアタック (`punch`) とトランスのゲートのリリースは揺らさない
    let euro_lead = g.family == Family::Euro && role == Role::Lead;
    let gate = g.sound.vary.keep_env.contains(&name);
    let bell = matches!(s.preset, Some(Preset::FmBell));
    // ユーロビートのリフのデチューンは狭く揺らす (広げ方が小さいと倍音の密度が上がり、サビの主旋律より厚くなる曲があった。`euro_sabi_vs_riff`)
    let riff = g.family == Family::Euro && name == "riff";
    // チップチューン: 2A03 の制約 (波形・デューティ・ユニゾン無し) は変えず、減衰とリリースだけ
    if !euro_lead && !gate {
        s.decay = round(oct(r, s.decay, -0.2, 0.2), 0.001);
        s.release = round(oct(r, s.release, -0.2, 0.2), 0.001);
        if s.attack > 0.004 {
            s.attack = round(oct(r, s.attack, -0.3, 0.3), 0.001);
        }
    }
    if chip {
        return;
    }
    let f = &mut s.filter;
    if f.mode != crate::synth::FilterMode::Off {
        // 明るさは両方向 (上は下より狭く)。ベル系は上げない。ベースは低域の土台なので狭く
        let (lo, hi) = match role {
            Role::Bass => (-0.2, 0.15),
            _ if bell => (-0.3, 0.0),
            _ => (-0.3, 0.25),
        };
        f.cutoff = round(oct(r, f.cutoff, lo, hi), 1.0);
        f.reso = round((f.reso + u(r, -0.05, 0.03)).clamp(0.0, 0.9), 0.01);
        if !euro_lead && f.env > 0.0 {
            f.env = round(f.env * u(r, 0.8, 1.15), 0.01);
        }
    }
    if s.unison > 1 {
        let (lo, hi) = if riff { (0.9, 1.1) } else { (0.8, 1.2) };
        s.detune = round(s.detune * u(r, lo, hi), 0.01);
        if let Some(&(_, cap)) = g.sound.detune_cap.iter().find(|c| c.0 == name) {
            s.detune = s.detune.min(cap);
        }
    }
    if s.osc2_level > 0.0 {
        s.osc2_level = round(s.osc2_level * u(r, 0.8, 1.2), 0.01);
    }
    if s.noise > 0.0 {
        s.noise = round(s.noise * u(r, 0.7, 1.2), 0.01);
    }
    if s.osc == crate::synth::Wave::Fm {
        s.fm_index = round(s.fm_index * u(r, 0.85, if bell { 1.0 } else { 1.1 }), 0.01);
    }
    if s.osc == crate::synth::Wave::Ks {
        s.ks_damp = round((s.ks_damp + u(r, -0.08, 0.1)).clamp(0.0, 1.0), 0.01);
    }
}

/// チェーンの 1 段を揺らす。サイドチェイン・ダッキング・パン・クラッシュ・フィルタ (DJ のスイープ) は揺らさない
fn fx(f: &mut FxSpec, role: Role, g: &'static GenreDef, name: &str, r: &mut Rng) {
    let chip = g.family == Family::Chip;
    match f {
        FxSpec::Reverb(x) => {
            // ジャンルの型の範囲 (ハウスのパッド・リードは 0.75 以下、トランスのリードは 0.78 以上) に収める
            let mut size = x.size + u(r, -0.05, 0.05);
            if let Some(&(_, lo, hi)) = g.sound.vary.hall.iter().find(|h| h.0 == name) {
                size = size.max(lo).min(hi);
            }
            x.size = round(size.clamp(0.3, 0.95), 0.01);
            x.damp = round((x.damp + u(r, -0.08, 0.1)).clamp(0.0, 1.0), 0.01);
            x.mix = round(x.mix * u(r, 0.85, 1.15), 0.01);
        }
        FxSpec::Delay(x) => {
            // 時間の種類 (付点 8 分 ⇄ 8 分) は主旋律以外で時々。主旋律はディレイタイムを曲ごとに選んでいる
            if !chip && !matches!(role, Role::Lead) && r.chance(0.3) {
                if x.time == 0.75 {
                    x.time = 0.5;
                } else if x.time == 0.5 {
                    x.time = 0.75;
                }
            }
            x.feedback = round((x.feedback + u(r, -0.08, 0.05)).clamp(0.0, 0.55), 0.01);
            x.mix = round(x.mix * u(r, 0.8, 1.15), 0.01);
        }
        FxSpec::Chorus(x) => {
            x.depth = round(x.depth * u(r, 0.75, 1.3), 0.01);
            x.mix = round(x.mix * u(r, 0.8, 1.2), 0.01);
            if x.sync > 0.0 {
                x.sync = *r.pick(&[x.sync, x.sync, x.sync * 2.0]);
            } else {
                x.rate = round(x.rate * u(r, 0.8, 1.25), 0.01);
            }
        }
        FxSpec::Flanger(x) => {
            x.depth = round(x.depth * u(r, 0.8, 1.2), 0.01);
            x.feedback = round((x.feedback + u(r, -0.1, 0.08)).clamp(-0.9, 0.9), 0.01);
            x.mix = round(x.mix * u(r, 0.8, 1.2), 0.01);
            if x.sync > 0.0 {
                x.sync = *r.pick(&[x.sync, x.sync, x.sync * 2.0]);
            }
        }
        FxSpec::Phaser(x) => {
            x.depth = round(x.depth * u(r, 0.8, 1.2), 0.01);
            x.feedback = round((x.feedback + u(r, -0.1, 0.08)).clamp(-0.9, 0.9), 0.01);
            x.mix = round(x.mix * u(r, 0.8, 1.2), 0.01);
            x.freq = round(oct(r, x.freq, -0.3, 0.3), 1.0);
            if x.sync > 0.0 {
                x.sync = *r.pick(&[x.sync, x.sync, x.sync * 2.0]);
            }
        }
        FxSpec::Drive(x) => {
            // ユーロビートのサビの主旋律 (芯) は歪みを強める側に揺らさない (量・混ぜる割合とも。歪みが頭を潰して
            // 頭 − 胴が 3.5 dB を割った: `euro_sabi_vs_riff` の seed 22)
            let (hi, up) = if g.family == Family::Euro && name == "lead" {
                (1.0, 0.0)
            } else {
                (1.15, 0.1)
            };
            x.amount = round(x.amount * u(r, 0.85, hi), 0.01);
            x.mix = round((x.mix + u(r, -0.1, up)).clamp(0.0, 1.0), 0.01);
        }
        FxSpec::Eq(x) => {
            // 傾き: 高域のシェルフ (カットがあるときだけ) を −1〜+0.75 dB 動かすが 0 dB を超えない (EQ はカットだけ。
            // カットの浅い・深いで揺らす)。シェルフの無いトラックに足すと暗い方にしか動かない (曲の高域が下がる) ので足さない。
            // 乱数は引く (系列をずらさない)。ローパスは上を狭く、打楽器 (マスターの高域の大半) は下も狭く、ベースのハイパスは変えない
            let d = u(r, -1.0, 0.75);
            if x.high < 0.0 {
                x.high = round((x.high + d).min(0.0), 0.1);
            }
            let perc = matches!(role, Role::Drum | Role::Cymbal);
            if x.lp > 0.0 && role != Role::Bass {
                x.lp = round(oct(r, x.lp, if perc { -0.1 } else { -0.2 }, 0.1), 1.0);
            }
            if x.hp > 0.0 && role != Role::Bass {
                x.hp = round(oct(r, x.hp, -0.15, 0.15), 1.0);
            }
        }
        FxSpec::Width(x) => {
            // モノラル互換のため狭める方だけ
            x.amount = round(x.amount * u(r, 0.92, 1.0), 0.01);
        }
        _ => {}
    }
}
