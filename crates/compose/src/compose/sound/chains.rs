//! エフェクトのチェーンの型 (docs/sound_design.md「エフェクトのチェーンの型」): 上物の役割 (パッド・コード・アルペジオ・
//! 鍵盤・主旋律・歌メロ) ごとに、揺れ物・空間 (リバーブ・ディレイ)・質感の「型」を専用の乱数で引き、ジャンルで組んだ
//! チェーンを書き換える。今までは揺れ物 1 つを曲の全上物で共有し、後から足したジャンルは固定だった。
//!
//! - 乱数は役割ごとの系列 (`chain:<役割>`)。音符・構成・音色・ドラムは変わらない。値の揺らぎ (`vary`) の後に
//!   掛けるので、型で替えない段の値は今までと同じ (段を足し引きしても揺らぎの乱数の並びがずれない)。型で足した段は揺らさない
//! - まとまり: 揺れ物が掛かる役割は 1 曲 [`MAX_MOTION`] つまで、種類は [`MAX_KINDS`] つまで (超えた役割は揺れ物なし)
//! - 対象外: キック・ベース・ドラム・変わり目の FX (空間系を足さない)、チップチューン (2A03 の型。エフェクトは今のまま)
//! - ジャンルの型は保つ: シンセウェーブのパッド・コードのコーラス、トランスのゲート (トレモロを重ねない)、
//!   ダブステップのダブのディレイ (コード)、ハウスのオルガン・エレピのトレモロ (楽器の揺れなので触らない)
//! - 主旋律は控えめ: 揺れ物はコーラス・フェイザー・なしだけ、空間はプレート・ホールと控えめな送り (ディレイはそのまま)、質感は変えない
//! - ディレイを外すのはディレイにオートメーションの無いトラックだけ。ディレイの時間は拍なので BPM に同期する
//! - EQ はブーストしない (質感の「暗い」は EQ のローパスを足すだけ)。マスターのチェーンは変えない

use super::Motion;
use crate::GenreDef;
use crate::compose::{Builder, Family, Plan, Rng};
use crate::fx::FxSpec;

/// 1 曲で揺れ物が掛かる役割の数の上限
const MAX_MOTION: usize = 3;
/// 1 曲の揺れ物の種類の上限
const MAX_KINDS: usize = 2;

/// ジャンルごとのチェーンの型の候補 ([`super::SoundDef::chains`])
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChainDef {
    /// 主旋律の揺れ物の型の候補 (他の役割はジャンルに依らない)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub(crate) lead_motions: &'static [Mo],
    /// パッドの揺れ物の型の候補 (フランジャーはパッドの持続音を櫛で削ってギャップの「間」が浅くなるので入れない)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub(crate) pad_motions: &'static [Mo],
    /// コードの揺れ物の型の候補
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub(crate) chord_motions: &'static [Mo],
    /// コードのディレイの型の候補
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub(crate) chord_echoes: &'static [Echo],
    /// パッドの質感の型の候補
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub(crate) pad_textures: &'static [Tex],
    /// パッド・主旋律・歌メロ以外の質感の型の候補 (主旋律・歌メロは常に Clean)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub(crate) textures: &'static [Tex],
}

impl ChainDef {
    /// 既定値 (主旋律はジャンルの型のまま、ほかは素の型だけ)
    pub(crate) const DEFAULT: ChainDef = ChainDef {
        lead_motions: &[Mo::Keep],
        pad_motions: &[Mo::Keep],
        chord_motions: &[Mo::Off],
        chord_echoes: &[Echo::Off],
        pad_textures: &[Tex::Clean],
        textures: &[Tex::Clean],
    };
}

/// 揺れ物の型。`Keep` はジャンルの型 (今のチェーンのまま)
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Mo {
    Keep,
    Off,
    M(Motion),
}

/// YAML では `keep`・`off` か揺れ物の名前 (`chorus` など)
impl<'de> serde::Deserialize<'de> for Mo {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::IntoDeserializer;
        let s = String::deserialize(d)?;
        Ok(match s.as_str() {
            "keep" => Mo::Keep,
            "off" => Mo::Off,
            _ => Mo::M(Motion::deserialize(s.as_str().into_deserializer())?),
        })
    }
}

/// リバーブの型 (今のチェーンにリバーブがあるトラックだけ)
#[derive(Clone, Copy, PartialEq, Debug)]
enum Verb {
    /// プレート風 (中くらいで明るく、プリディレイ無し)
    Plate,
    /// ホール (ジャンルで決めた大きさのまま)
    Hall,
}

/// ディレイの型 (今のチェーンにディレイがあるトラックだけ)
#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Echo {
    /// 8 分
    Eighth,
    /// 付点 8 分
    Dotted,
    /// ジャンルで決めた時間のまま (主旋律は曲ごとに選んでいる)
    Keep,
    /// 外す
    Off,
}

/// 質感の型
#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Tex {
    Clean,
    /// 軽いサチュレーション
    Warm,
    /// 薄いビットクラッシュ
    Crush,
    /// フィルタの色 (EQ のローパス)
    Dark,
}

/// 役割ごとの型
#[derive(Clone, Copy, Debug)]
struct Pick {
    mo: Mo,
    verb: Verb,
    /// リバーブの送りの量の倍率
    send: f32,
    echo: Echo,
    tex: Tex,
}

/// 役割 (乱数の鍵) の並び。揺れ物の上限はこの順で数える (主旋律・パッドを先に)
const GROUPS: &[&str] = &["lead", "pad", "chords", "keys", "arp", "vox"];

/// トラック名 → 役割 (対象外は None)。主旋律の層・写しは lead と同じ型
fn group(name: &str) -> Option<&'static str> {
    Some(match name {
        "lead" | "rlead" | "riff" | "lead_alt" | "lead_wide" | "lead_oct" | "lead_dbl"
        | "lead_sub" | "lead_pluck" | "lead_click" => "lead",
        "pad" | "str" => "pad",
        "chords" | "gtr" | "gtr2" | "str_stac" | "power_brass" | "power_pluck" | "chug" => "chords",
        "keys" | "rkeys" | "ep" | "pno" | "pno_comp" => "keys",
        "arp" | "pizz" => "arp",
        "vox" | "lead2" => "vox",
        _ => return None,
    })
}

fn motions(g: &'static GenreDef, grp: &str) -> &'static [Mo] {
    use Mo::*;
    use Motion::*;
    let d = &g.sound.chains;
    match grp {
        // 歌メロ (vox) の揺れ物は広がりと主旋律との距離を作っているので今のまま
        "vox" => &[Keep],
        "lead" => d.lead_motions,
        "pad" => d.pad_motions,
        "chords" => d.chord_motions,
        // アルペジオの短い音にトレモロを重ねない
        "arp" => &[M(Chorus), M(Phaser), M(Flanger), Off],
        _ => &[M(Chorus), M(Phaser), M(Flanger), M(Tremolo), Off],
    }
}

fn verbs(grp: &str) -> &'static [Verb] {
    use Verb::*;
    match grp {
        // パッドはホールのまま (プレートの短い尾で曲の Side が下がる)。主旋律もホールのまま (プレートの明るい尾で
        // 主旋律の層の 2〜8 kHz が芯より 3 dB 以上増えた: ディープハウスの deep_stab + lead_dbl)
        "lead" | "pad" => &[Hall],
        _ => &[Plate, Hall],
    }
}

fn echoes(g: &'static GenreDef, grp: &str) -> &'static [Echo] {
    use Echo::*;
    match grp {
        "lead" | "vox" => &[Keep],
        "chords" => g.sound.chains.chord_echoes,
        // アルペジオのディレイはオートメーションがある (外さない)
        // 4 分 (1 拍) はギャップ (1〜2 拍の無音) の間にエコーが 1 つ落ちて「間」を埋めた (trance seed 2) ので入れない
        "arp" => &[Eighth, Dotted],
        // 鍵盤の 8 分のエコーも 1 拍のギャップの余韻を持ち上げた (trance seed 2: 間 5.8 dB < 6) ので付点 8 分かなし
        "keys" => &[Dotted, Off],
        _ => &[Eighth, Dotted, Off],
    }
}

fn textures(g: &'static GenreDef, grp: &str) -> &'static [Tex] {
    let d = &g.sound.chains;
    match grp {
        "lead" | "vox" => &[Tex::Clean],
        "pad" => d.pad_textures,
        _ => d.textures,
    }
}

/// 曲の役割ごとの型 (`groups` = 曲にある役割)。まとまりの上限を超えた役割は揺れ物なし
fn choose(seed: u64, g: &'static GenreDef, groups: &[&str]) -> Vec<(&'static str, Pick)> {
    let mut out: Vec<(&'static str, Pick)> = vec![];
    let (mut n, mut kinds): (usize, Vec<Motion>) = (0, vec![]);
    for &grp in GROUPS.iter().filter(|x| groups.contains(x)) {
        let mut r = Rng::new(seed, &format!("chain:{grp}"));
        let mut p = Pick {
            mo: *r.pick(motions(g, grp)),
            verb: *r.pick(verbs(grp)),
            // 増やす方 (1.2 倍) はギャップの余韻が残りすぎたので入れない。主旋律は変えない
            send: *r.pick(match grp {
                "lead" => &[1.0][..],
                "vox" => &[0.85, 1.0],
                _ => &[0.8, 1.0],
            }),
            echo: *r.pick(echoes(g, grp)),
            tex: *r.pick(textures(g, grp)),
        };
        let kind = match p.mo {
            Mo::M(m) => Some(m),
            // シンセウェーブのパッド・コードのコーラスは数える (歌メロは数えない)
            Mo::Keep if grp != "vox" => Some(Motion::Chorus),
            Mo::Keep => None,
            Mo::Off => None,
        };
        if let Some(m) = kind {
            if n >= MAX_MOTION || (!kinds.contains(&m) && kinds.len() >= MAX_KINDS) {
                if p.mo != Mo::Keep {
                    p.mo = Mo::Off;
                }
            } else {
                n += 1;
                if !kinds.contains(&m) {
                    kinds.push(m);
                }
            }
        }
        out.push((grp, p));
    }
    out
}

fn groups_of<'a>(names: impl Iterator<Item = &'a str>) -> Vec<&'static str> {
    names.filter_map(group).collect()
}

/// トラックごとの型の呼び名 (対象外は None)。似かよりの指紋で型ごとに別のチェーンとして数える
#[cfg(test)]
pub(crate) fn labels(
    seed: u64,
    g: &'static GenreDef,
    tracks: &[crate::score::Track],
) -> Vec<Option<String>> {
    if g.family == Family::Chip {
        return vec![None; tracks.len()];
    }
    let picks = choose(seed, g, &groups_of(tracks.iter().map(|t| t.name.as_str())));
    tracks
        .iter()
        .map(|t| {
            let grp = group(&t.name)?;
            let p = picks.iter().find(|x| x.0 == grp)?.1;
            Some(format!(
                "{:?}/{:?}{}/{:?}/{:?}",
                p.mo, p.verb, p.send, p.echo, p.tex
            ))
        })
        .collect()
}

/// チェーンの 1 段の呼び名 (表・指紋用): 段の名前と、ディレイの時間・ピンポン、リバーブの大きさ (0.1 刻み)
#[cfg(test)]
pub(crate) fn stage(f: &FxSpec) -> String {
    match f {
        FxSpec::Delay(x) => format!("delay {}{}", x.time, if x.pingpong { " pp" } else { "" }),
        FxSpec::Reverb(x) => format!("reverb {:.1}", x.size),
        _ => f.name().into(),
    }
}

/// 揺れ物の段 (コーラス・フランジャー・フェイザー) の量 (`Motion::fx` の amount に直したもの)
fn motion_amount(f: &FxSpec) -> Option<f32> {
    match f {
        FxSpec::Chorus(x) => Some(x.mix / 0.5),
        FxSpec::Flanger(x) => Some(x.mix / 0.4),
        FxSpec::Phaser(x) => Some(x.mix / 0.5),
        _ => None,
    }
}

/// 揺れ物・質感を差し込む位置: コンプ・ダッキング・空間系・幅の前
fn insert_at(fx: &[FxSpec]) -> usize {
    fx.iter()
        .position(|f| {
            matches!(
                f,
                FxSpec::Comp(_)
                    | FxSpec::Duck(_)
                    | FxSpec::Delay(_)
                    | FxSpec::Reverb(_)
                    | FxSpec::Width(_)
            )
        })
        .unwrap_or(fx.len())
}

/// 役割に揺れ物の段が無いときの量
fn default_amount(grp: &str) -> f32 {
    match grp {
        "pad" => 0.6,
        "chords" => 0.5,
        "lead" => 0.35,
        _ => 0.4,
    }
}

/// 作曲の `sound::vary` の後 (`stereo`・`balance`・`gaps` の前) に呼ぶ
pub(crate) fn apply(b: &mut Builder, p: &Plan) {
    let g = p.genre;
    if g.family == Family::Chip {
        return;
    }
    let picks = choose(
        p.seed,
        g,
        &groups_of(b.tracks.iter().map(|t| t.name.as_str())),
    );
    for t in &mut b.tracks {
        let Some(grp) = group(&t.name) else { continue };
        if let Some(&(_, pk)) = picks.iter().find(|x| x.0 == grp) {
            rewrite(t, grp, pk);
        }
    }
}

/// [`force`] の型の組の数
#[cfg(test)]
pub(crate) const KINDS: usize = 5;

/// 型の健全性のテスト用: `k` = 0..[`KINDS`] の組で全部の型を 1 回ずつ当てる (曲の上物の全トラックに同じ組)
#[cfg(test)]
pub(crate) fn force(tracks: &mut [crate::score::Track], k: usize) {
    use Motion::*;
    let pk = Pick {
        mo: [
            Mo::M(Chorus),
            Mo::M(Phaser),
            Mo::M(Flanger),
            Mo::M(Tremolo),
            Mo::Off,
        ][k],
        verb: [
            Verb::Plate,
            Verb::Hall,
            Verb::Plate,
            Verb::Hall,
            Verb::Plate,
        ][k],
        send: [0.8, 1.0, 0.85, 1.0, 0.8][k],
        echo: [
            Echo::Eighth,
            Echo::Dotted,
            Echo::Keep,
            Echo::Keep,
            Echo::Off,
        ][k],
        tex: [Tex::Clean, Tex::Warm, Tex::Crush, Tex::Dark, Tex::Warm][k],
    };
    for t in tracks {
        if let Some(grp) = group(&t.name) {
            rewrite(t, grp, pk);
        }
    }
}

/// トラックのチェーンを型で書き換える
fn rewrite(t: &mut crate::score::Track, grp: &str, pk: Pick) {
    let fx = &mut t.fx;
    // 揺れ物: 今の段を差し替える (無ければ足す)。トレモロ (楽器の揺れ) は残し、重ねない
    let old = fx.iter().position(|f| motion_amount(f).is_some());
    // 主旋律はジャンルで揺れ物を挿した音色だけ種類を替える (無い音色に足すと lead_alt・主旋律の層との音量の釣り合いが崩れた。ハウスのベル)
    if pk.mo != Mo::Keep && (old.is_some() || grp != "lead") {
        let amount = old.map_or(default_amount(grp), |i| motion_amount(&fx[i]).unwrap());
        let at = match old {
            Some(i) => {
                fx.remove(i);
                i
            }
            None => insert_at(fx),
        };
        let has_trem = fx.iter().any(|f| matches!(f, FxSpec::Tremolo(_)));
        match pk.mo {
            Mo::M(Motion::Tremolo) if has_trem => {}
            Mo::M(m) => fx.insert(at.min(fx.len()), m.fx(amount)),
            _ => {}
        }
    }
    // 空間
    let auto_delay = t.clips.iter().any(|c| {
        c.param
            .as_deref()
            .is_some_and(|x| x.starts_with("fx.delay"))
    });
    let mut drop_delay = false;
    for f in fx.iter_mut() {
        match f {
            FxSpec::Reverb(x) => {
                match pk.verb {
                    // 大きさを詰めすぎると残響の広がり (Side) が減るので 0.75 倍に留める
                    Verb::Plate => (x.size, x.damp, x.predelay) = (x.size * 0.75, 0.15, 0.0),
                    Verb::Hall => {}
                }
                x.mix = ((x.mix * pk.send) as f64 * 100.0).round() as f32 / 100.0;
            }
            FxSpec::Delay(x) => match pk.echo {
                Echo::Eighth => x.time = 0.5,
                Echo::Dotted => x.time = 0.75,
                Echo::Keep => {}
                Echo::Off => drop_delay = !auto_delay,
            },
            _ => {}
        }
    }
    if drop_delay {
        fx.retain(|f| !matches!(f, FxSpec::Delay(_)));
    }
    // 質感 (歪み・クラッシュが既にあるトラックには足さない)
    let dirty = fx
        .iter()
        .any(|f| matches!(f, FxSpec::Drive(_) | FxSpec::Crush(_)));
    match pk.tex {
        Tex::Warm if !dirty => {
            fx.insert(
                insert_at(fx),
                fx!(Drive {
                    amount: 1.5,
                    mix: 0.2
                }),
            );
            // 小さい音で +1 dB 前後上がる分を戻す
            t.volume = ((t.volume as f64 * 0.9 * 1e4).round() / 1e4) as f32;
        }
        Tex::Crush if !dirty => fx.insert(
            insert_at(fx),
            fx!(Crush {
                bits: 10.0,
                downsample: 2.0,
                mix: 0.15
            }),
        ),
        Tex::Dark => {
            if let Some(FxSpec::Eq(e)) = fx.iter_mut().find(|f| matches!(f, FxSpec::Eq(_)))
                && e.lp == 0.0
            {
                e.lp = 8000.0;
            }
        }
        _ => {}
    }
}
