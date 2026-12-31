//! 曲の「指紋」: 譜面 ([`Draft`]) から、聴いて目立つ次元 (主旋律の音色・ドラムの音色と型・上物の音色・進行・調・テンポ・構成) を
//! 読み出したもの。連続再生で直近の曲と似た曲を避ける ([`super::Endless`]) のと、似かよりの計測 (`sameness_report`) に使う
//! (docs/variety.md 10 章)。描画はしない (作曲 1 回より軽い)。値は譜面から読むので、音色・リズムの候補が増えても自動で追従する

use super::stats::{self, Ev};
use super::transition::Fx;
use crate::GenreId;
use crate::fx::FxSpec;
use crate::score::{Draft, Instrument, SectionKind};
use ibgm_sdk::Value;

/// 主役の候補 (この順に、最初のドロップ相当で鳴るトラックを主旋律とみなす)
pub const MAIN_ORDER: &[&str] = &[
    "lead", "riff", "lead_alt", "keys", "keys_pno", "vox", "sax", "arp", "pizz", "chords", "ep",
    "ep_pno", "str", "pno", "gtr", "pad", "pad2",
];
/// 主旋律の層 (`sound::lead_layers`。ドロップ / サビの lead と同じ音符)
pub const LEAD_LAYERS: &[&str] = &[
    "lead_oct",
    "lead_dbl",
    "lead_wide",
    "lead_pluck",
    "lead_click",
    "lead_5th",
    "lead_air",
    "lead_sub",
];
/// ドラムの音色の組に数える部品
const KIT: &[&str] = &["kick", "clap", "snare", "hat", "ohat"];

/// 似かよりの重み (聴いて目立つ順: 主旋律の音色 > ドラムの型・上物の音色 > ドラムの音色・進行 > 調・テンポ・構成・ジャンル・チェーン)
const W_LEAD: f64 = 4.0;
const W_DRUMS: f64 = 3.0;
const W_UPPERS: f64 = 3.0;
const W_KIT: f64 = 2.0;
const W_PROG: f64 = 2.0;
const W_KEY: f64 = 1.0;
const W_TEMPO: f64 = 1.0;
const W_FORM: f64 = 1.0;
const W_GENRE: f64 = 1.0;
const W_CHAINS: f64 = 1.0;

/// 全体の一致度がこれ以上なら「似ている」(連続再生の模擬 100 曲 × 11 通りの、直近 5 曲との一致度の最大の上位 5% 付近。
/// docs/variety.md 10 章)
pub const TOO_SIMILAR: f64 = 0.5;

/// ドラムの型を「同じなら似ている」として比べる直近の曲数 (それより前・0 なら一致度の重みだけで見る)。
/// チップチューンは 2A03 の 3 声のドラムの型 (`chip_section`) が 1 曲 1 つに決まっていて (直近 5 曲に同じ型 94%)、
/// 避けようとすると毎回上限近くまで作曲するので比べない。ユーロビートは刻みの候補が少ない (ドロップで 6 通り程度。
/// `RhythmDef::drums`) ので直近 2 曲だけ (docs/variety.md 10 章)。登録簿に無いジャンルの譜面は 5
pub fn drums_recent(g: GenreId) -> usize {
    match super::find_genre(g.as_str()).map(|d| d.family) {
        Some(super::Family::Chip) => 0,
        Some(super::Family::Euro) => 2,
        _ => 5,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fingerprint {
    /// 登録簿の名前 (別名は正規の名前に直す)
    pub genre: GenreId,
    /// 主旋律のトラックと音色 (lead なら主旋律の層も)。無ければ "-"
    pub lead: String,
    /// ドラムの型: 打楽器のトラックごとの、最初のドロップ相当の頭 4 小節の音の頭 (16 分)
    pub drums: String,
    /// ドラムの音色の組 (kick・clap・snare・hat・ohat の種類 / キット / 部品の変種)
    pub kit: String,
    /// 上物 (主旋律とその層・ドラム・繋ぎの効果音以外のトラック) の (トラック名, 音色)
    pub uppers: Vec<(String, String)>,
    /// 進行: 最初のドロップ相当の頭 7 小節の和音 (転回形・オクターブ記号は除く)
    pub prog: String,
    /// 調 (スケールと主音)
    pub key: String,
    /// テンポ帯 (4 BPM 刻みの下端)
    pub tempo: i32,
    /// 構成 (セクションの種類の並び)
    pub form: String,
    /// エフェクトのチェーン: トラックごとの (トラック名, エフェクトの種類の並び)。繋ぎの効果音は除く
    pub chains: Vec<(String, String)>,
}

/// 繋ぎの効果音のトラック (`transition::Fx::track`) とビルドのライザー
pub fn is_fx_track(name: &str) -> bool {
    [
        Fx::RevCrash,
        Fx::RevKick,
        Fx::RevClap,
        Fx::Uplift,
        Fx::Impact,
        Fx::SubDrop,
        Fx::Downlift,
        Fx::OrchHit,
        Fx::ChipSweep,
        Fx::ChipFall,
        Fx::ChimeUp,
        Fx::ChimeDown,
        Fx::RiserShort,
        Fx::FallShort,
    ]
    .iter()
    .any(|f| f.track() == name)
        || matches!(name, "riser" | "fall" | "crash")
}

/// 音色の呼び名: シンセはプリセットと作りの違い (`lead_layers::sig`)、ドラムは種類 / キット / 部品の変種
pub fn timbre(inst: &Instrument) -> String {
    match inst {
        Instrument::Synth(_) => super::sound::lead_layers::sig(inst),
        Instrument::Drum(d) => format!("{:?}/{:?}/{}", d.kind, d.kit, d.var),
        // 音源プラグイン (J-core の fm4 など): 種類と全パラメータの値の要約 (同じ種類でも音色の作りが違えば別)
        Instrument::Plugin(p) => {
            let h = format!("{:?}", p.params.0)
                .bytes()
                .fold(0x811c_9dc5u32, |h, b| {
                    (h ^ b as u32).wrapping_mul(0x0100_0193)
                });
            format!("{}#{h:08x}", p.kind.name())
        }
    }
}

/// トラックごとの音色の呼び名 ([`timbre`]。上物の型 (`sound::uppers`) があれば `<呼び名>/<型>`)。
/// 型は譜面の seed とトラック (名前・プリセット) から決まるので、譜面から読み直せる
pub fn track_timbres(s: &Draft) -> Vec<String> {
    s.tracks
        .iter()
        .zip(super::sound::uppers::labels(s.seed, &s.tracks))
        .map(|(t, l)| match l {
            Some(x) => format!("{}/{x}", timbre(&t.inst)),
            None => timbre(&t.inst),
        })
        .collect()
}

/// 計測用の細かい呼び名: [`track_timbres`] に、`sig` が区別しない主の波形・フィルタの種類 (プリセットと違うとき) と
/// 歪みの段 (種類と、強さを 2 倍刻みに丸めた段) を足す。[`Fingerprint`] (連続再生の選び直し) の呼び名を変えると
/// 曲順が変わるので、計測だけが使う
pub fn track_timbres_fine(s: &Draft) -> Vec<String> {
    s.tracks
        .iter()
        .zip(track_timbres(s))
        .map(|(t, mut x)| {
            if let Instrument::Synth(p) = &t.inst {
                let base = crate::synth::Preset::base(p.preset);
                if p.preset.is_some() && p.osc != base.osc {
                    x += &format!(" osc {:?}", p.osc);
                }
                if p.filter.mode != base.filter.mode {
                    x += &format!(" filter {:?}", p.filter.mode);
                }
            }
            for f in &t.fx {
                // ponytail: 強さは 2 倍刻みの段。曲ごとに連続で揺れる歪みは段の境で 2 種に割れることがある
                let drive = match f {
                    FxSpec::Drive(d) => Some(d.amount),
                    FxSpec::Plugin(p) => match p.params.get("drive") {
                        Some(Value::Num(v)) => Some(*v),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(d) = drive {
                    x += &format!(" {}^{:.0}", f.name(), d.max(1.0).log2());
                }
            }
            x
        })
        .collect()
}

/// 2 つの (名前, 値) の組で、同じ名前で同じ値の割合 (名前は両方の和集合で数える。どちらも空なら 1)
fn share(a: &[(String, String)], b: &[(String, String)]) -> f64 {
    let names: std::collections::BTreeSet<&str> = a.iter().chain(b).map(|u| u.0.as_str()).collect();
    if names.is_empty() {
        1.0
    } else {
        a.iter().filter(|u| b.contains(u)).count() as f64 / names.len() as f64
    }
}

/// 区間 [from, to) (拍) の音の頭の 16 分位置 (区間の頭から)
pub fn onsets(ev: &[Ev], from: f64, to: f64) -> String {
    let v: Vec<String> = ev
        .iter()
        .filter(|e| (from..to).contains(&e.beat))
        .map(|e| ((e.beat - from) * 4.0).round().to_string())
        .collect();
    if v.is_empty() {
        "休み".into()
    } else {
        v.join(",")
    }
}

/// ドロップ相当のセクションの区間 (拍)
pub fn drops(s: &Draft) -> Vec<(f64, f64)> {
    let start = |bar: u32| (bar - 1) as f64 * 4.0;
    s.sections
        .iter()
        .filter(|x| x.kind == SectionKind::Drop)
        .map(|x| (start(x.at), start(x.at + x.bars)))
        .collect()
}

/// トラック (の展開した音) が頭 4 小節で鳴る最初のドロップ相当の区間
pub fn first_drop(drops: &[(f64, f64)], ev: &[Ev]) -> Option<(f64, f64)> {
    drops
        .iter()
        .find(|d| ev.iter().any(|e| (d.0..d.0 + 16.0).contains(&e.beat)))
        .copied()
}

/// 主旋律のトラック: lead、無ければ [`MAIN_ORDER`] の順で最初のドロップ相当で鳴るトラック
pub fn main_track(s: &Draft, drops: &[(f64, f64)]) -> Option<(&'static str, Vec<Ev>)> {
    MAIN_ORDER
        .iter()
        .map(|&n| (n, stats::expand(s, n)))
        .find(|(_, ev)| first_drop(drops, ev).is_some())
}

impl Fingerprint {
    pub fn of(s: &impl super::Song) -> Fingerprint {
        let s = &*s.draft();
        let drops = drops(s);
        let lead_name = main_track(s, &drops).map_or("-", |m| m.0);
        let mut drums = vec![];
        let mut kit = vec![];
        let mut uppers = vec![];
        let mut chains = vec![];
        let timbres = track_timbres(s);
        for (t, tm) in s.tracks.iter().zip(&timbres).filter(|(t, _)| {
            // 写し (`gap_*`)・鳴らないゴーストキック (`kick_sc`)・繋ぎの効果音は数えない
            !t.name.starts_with("gap_") && t.name != "kick_sc" && !is_fx_track(&t.name)
        }) {
            let chain: Vec<&str> = t.fx.iter().map(|f| f.name()).collect();
            chains.push((t.name.clone(), chain.join(">")));
            match t.inst {
                Instrument::Drum(_) => {
                    if KIT.contains(&t.name.as_str()) {
                        kit.push(format!("{}={}", t.name, timbre(&t.inst)));
                    }
                    let ev = stats::expand(s, &t.name);
                    let r = first_drop(&drops, &ev)
                        .map_or("-".into(), |d| onsets(&ev, d.0, d.0 + 16.0));
                    drums.push(format!("{}={r}", t.name));
                }
                Instrument::Synth(_) | Instrument::Plugin(_) => {
                    if t.name != lead_name && !LEAD_LAYERS.contains(&t.name.as_str()) {
                        uppers.push((t.name.clone(), tm.clone()));
                    }
                }
            }
        }
        let lead = s
            .tracks
            .iter()
            .find(|t| t.name == lead_name)
            .map_or("-".into(), |t| format!("{lead_name} {}", timbre(&t.inst)));
        let lead = if lead_name == "lead" {
            // 主旋律の層 (`sound::lead_layers`) も主旋律の音色に含める
            LEAD_LAYERS
                .iter()
                .filter_map(|n| s.tracks.iter().find(|t| t.name == *n))
                .fold(lead, |l, t| format!("{l} + {} {}", t.name, timbre(&t.inst)))
        } else {
            lead
        };

        // 最初のドロップ相当の頭から 7 小節 (最後の小節は sus / dim の彩りが入りやすいので除く)
        let bars: Vec<String> = s
            .chords
            .iter()
            .flat_map(|c| c.prog.0.iter())
            .map(|bar| {
                bar.iter()
                    .map(|c| {
                        let t = c.to_string();
                        t.split('/').next().unwrap().replace([',', '\''], "")
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        let d0 = s
            .sections
            .iter()
            .find(|x| x.kind == SectionKind::Drop)
            .map_or(0, |x| x.at as usize - 1)
            .min(bars.len());
        let prog = bars[d0..(d0 + 7).min(bars.len())].join(" | ");

        let k = &s.key[0];
        let bpm = s.tempo[0].bpm.round() as i32;
        Fingerprint {
            genre: super::find_genre(s.genre.as_str()).map_or(s.genre, |d| d.id),
            lead,
            drums: drums.join(" "),
            kit: kit.join(" "),
            uppers,
            prog,
            key: format!("{:?} {}", k.scale, k.root.midi % 12),
            tempo: bpm - bpm.rem_euclid(4),
            form: s
                .sections
                .iter()
                .map(|x| format!("{:?}", x.kind))
                .collect::<Vec<_>>()
                .join(" "),
            chains,
        }
    }

    /// 2 曲の一致度 (0〜1): 次元ごとの一致 (上物は同じトラック名で同じ音色の割合) の重み付き平均。
    /// ジャンルが違っても同じプリセット・同じ進行・同じテンポ帯なら一致に数える
    pub fn similarity(&self, o: &Fingerprint) -> f64 {
        let eq = |a: bool| a as u8 as f64;
        let sum = W_LEAD * eq(self.lead == o.lead)
            + W_DRUMS * eq(self.drums == o.drums)
            + W_UPPERS * share(&self.uppers, &o.uppers)
            + W_CHAINS * share(&self.chains, &o.chains)
            + W_KIT * eq(self.kit == o.kit)
            + W_PROG * eq(self.prog == o.prog)
            + W_KEY * eq(self.key == o.key)
            + W_TEMPO * eq(self.tempo == o.tempo)
            + W_FORM * eq(self.form == o.form)
            + W_GENRE * eq(self.genre == o.genre);
        sum / (W_LEAD
            + W_DRUMS
            + W_UPPERS
            + W_CHAINS
            + W_KIT
            + W_PROG
            + W_KEY
            + W_TEMPO
            + W_FORM
            + W_GENRE)
    }

    /// 直近の曲 `recent` (古い順) に対する似かより: (主旋律の音色・進行が同じ曲と、直近 [`drums_recent`] 曲で
    /// ドラムの型が同じ曲の数, 一致度の最大)。1 つ目が 0 で 2 つ目が [`TOO_SIMILAR`] 未満なら「似ていない」
    pub fn closeness(&self, recent: &[Fingerprint]) -> (usize, f64) {
        let near = recent.len().saturating_sub(drums_recent(self.genre));
        let same = recent
            .iter()
            .enumerate()
            .map(|(i, r)| {
                (r.lead == self.lead) as usize
                    + (i >= near && r.drums == self.drums) as usize
                    + (r.prog == self.prog) as usize
            })
            .sum();
        let sim = recent
            .iter()
            .map(|r| self.similarity(r))
            .fold(0.0, f64::max);
        (same, sim)
    }
}
