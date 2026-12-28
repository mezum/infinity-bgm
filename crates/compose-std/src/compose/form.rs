//! 曲構成の生成 (docs/structure.md)。固定の型の一覧から選ぶのではなく、
//! 1. エネルギーカーブの型 ([`Arc`]: 山 2 つ・山 3 つ・サビ頭・右肩上がり・長い溜め) を選び、
//! 2. ジャンルの文法 (どのセクションが続けられるか・長さの候補) に沿って山と谷を並べ、
//! 3. 変奏の規則 ([`Var`]: ドロップ前のギャップ・フェイクドロップ (ハーフタイム)・2 回目のヴァースの引き算) を付け、
//!
//! 曲の長さ (2:00〜5:00) を満たすまで引き直す。セクションは 8 / 16 / 32 小節だけなので、開始小節は常に 8 の倍数 + 1。
//! 変奏の音は [`vary`] が編曲の後に付ける (セクション内の装飾だけで、セクションの境界は変えない)

use super::ending::{IntroKind, OutroKind};
use super::{Builder, Family, Part, Part::*, Plan, Rng, Sec};
use crate::GenreDef;
use crate::fx::FxSpec;
use crate::score::{Placement, Pos};
use std::collections::BTreeMap;

/// セクションの変奏 (セクション内の装飾)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Var {
    #[default]
    Plain,
    /// 最後の n 拍を無音にする (ドロップ前のギャップ。1 / 2 拍。1 小節は長く感じるので使わない)
    Gap(u8),
    /// フェイクドロップ (8 小節): ハーフタイムでコード・アルペジオ・パーカッションを抜き、次はもう一度ビルド
    Fake,
    /// 2 回目の変化 (引き算): ベースとコード (チップチューンはドラム) を抜く。16 小節は前半 8 小節だけ抜いて後半で戻す
    Strip,
}

impl Var {
    pub fn label(self) -> Option<String> {
        match self {
            Var::Plain => None,
            Var::Gap(n) => Some(format!("gap {n} beats")),
            Var::Fake => Some("fake drop".into()),
            Var::Strip => Some("stripped".into()),
        }
    }
}

/// エネルギーカーブの型
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arc {
    /// 山 2 つ (標準: build → drop → breakdown → build → drop)
    Two,
    /// 山 3 つ (ブレイク / ブリッジを 2 回挟む)
    Three,
    /// サビ頭 (イントロの直後に山、そこから下りてもう一度上がる)
    Early,
    /// 右肩上がり (最初の山は短い・薄い。谷は短く、最後の山が最も長い)
    Rising,
    /// 長い溜め (最後の山の前に長いブレイク / 落ちサビ / C メロ)
    Epic,
}

pub type Spec = (Part, u32, Var);

/// 構成の型 (docs/genre_character.md 5.5「構成の型」)。ジャンルに 1 つ。ダンス系の 4 つは `DanceForm` の値を
/// 型ごとの読み方で使う。ユーロビート・チップチューンの系統は系統の文法 (`euro`・`chip`) で、型は名前だけ
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// ビルド → ドロップの山と長い谷 (ブレイク) ([`dance`])
    #[default]
    DropBreak,
    /// パートを少しずつ足し引きして上がっていく。ビルドは最後の山の前だけ ([`progressive`])
    Progressive,
    /// グルーヴを保ったまま抜き差しで起伏を作る。ビルド・ギャップ無し、谷は短い ([`groove`])
    Groove,
    /// A メロ (ヴァース)・B メロ (ビルド)・サビ (ドロップ)・間奏・落ちサビ・大サビ ([`song`]、ユーロビートは [`euro`])
    Song,
    /// 短い主題の繰り返し (チップチューン、[`chip`])
    Loop,
}

/// ジャンルごとの構成の確率 ([`super::GenreDef::form`])
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormDef {
    /// 構成の型 (省略は break/drop)
    #[serde(default)]
    pub shape: Shape,
    /// 曲としてのイントロ (無し / 8 / 16 小節) の重み ([`head`])
    pub intro: (f64, f64, f64),
    /// 山の直前のセクションの最後にギャップを付ける確率 ([`variations`]。漸進型・グルーヴ型は使わない)
    pub gap: f64,
    /// ギャップのフィルの重み (弱起が無いとき。[`gap`])
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub gap_fills: &'static [(GapFill, f64)],
    /// フィルのリバースの吸い込みを半拍以上にする
    pub long_swell: bool,
    /// イントロの型の重み (ending.rs の `pick`)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub intros: &'static [(IntroKind, f64)],
    /// アウトロの型の重み
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub outros: &'static [(OutroKind, f64)],
    /// dance の文法 ([`dance`]) の確率 (系統が dance のジャンルだけ)
    pub dance: Option<DanceForm>,
    /// 曲に 1 つは要る谷のセクション (どれか 1 つ。空は問わない)。主題をドロップと (倍の音価で) ブレイクにしか置かない
    /// ジャンルは、谷の無い曲のメロディのリズムが単調になる
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub valleys: &'static [Part],
}

impl FormDef {
    /// 既定値 (使わない・空。`intros`・`outros` などの候補はジャンルが書く)
    pub const DEFAULT: FormDef = FormDef {
        shape: Shape::DropBreak,
        intro: (0.0, 1.0, 0.0),
        gap: 0.0,
        gap_fills: &[],
        long_swell: false,
        intros: &[],
        outros: &[],
        dance: None,
        valleys: &[],
    };
}

/// dance の文法の確率 ([`dance`])
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DanceForm {
    /// エネルギーカーブの型の重み
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub arcs: &'static [(Arc, f64)],
    /// 最初のヴァースが 16 小節になる確率
    pub verse16: f64,
    /// ビルドが 16 小節になる確率の基準 (1 つ目は 1.5 倍、2 つ目以降は 0.6 倍)
    pub build16: f64,
    /// 最後でない山の前にフェイクドロップを挟む確率 (右肩上がりの最初の山は別に 0.5)
    pub fake: f64,
    /// 最後の山を 2 回 (16 + 16 小節) にする確率 (右肩上がり・長い溜めは +0.2)
    pub double: f64,
    /// 最後の山の後にヴァース (8 小節) を挟む確率 (0 なら乱数を引かない)
    pub tail_verse: f64,
    /// アウトロが 16 小節になる確率
    pub outro16: f64,
    /// 最後でない山で、以前のハーフタイムのドロップの乱数を引く (他の曲の構成を変えないため。乱数の使い方を保つだけ)
    pub half_draw: bool,
    /// 長い溜めの最後の谷のブレイクを 6 割で 32 小節にする ([`valley`])
    pub break32: bool,
    /// 長い溜めの最後の谷にブリッジ (歌メロのハーフタイム) → 落ちサビを使う (使わなければ 16 小節のブレイク)
    pub epic_bridge: bool,
    /// 最後の山の前を落ちサビにする確率
    pub quiet: f64,
    /// 谷の種類の重み
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub valleys: &'static [(Valley, f64)],
}

/// ドロップの後の谷の種類 ([`valley`])
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Valley {
    Br8,
    Br16,
    Br32,
    Groove8,
    Groove16,
    Bridge8,
    Bridge16,
    /// フェイクビルド: ビルドしてドロップではなくブレイクに落とす
    FakeBuild,
    /// どの谷もキック抜きのブレイク: 最後の山の前なら 16 小節、ほかの谷も 16 小節 (プログレッシブハウスでは、ドロップの
    /// 間の谷をどれもキック抜きのブレイクにする。docs/genres/prog-house.md 12 章)
    AllBr16,
    /// 同じく、最後の山の前なら 32 小節 (ほかの谷は 16 小節)
    AllBr32,
}

/// テンポ `bpm` で 2:00〜5:00 に収まり、ドロップ (サビ) が 4 回まで・曲の半分までの構成を作る
/// (引き直し 60 回で収まらなければ 3:00 に最も近いもの)
pub fn generate(rng: &mut Rng, g: &'static GenreDef, bpm: f64) -> (Arc, Vec<Spec>) {
    // 長さはアウトロの後ろの終わりの小節 (ending::TAIL) も含める
    let dur = |f: &[Spec]| {
        (f.iter().map(|x| x.1).sum::<u32>() + super::ending::TAIL) as f64 * 240.0 / bpm
    };
    let mut best: Option<(Arc, Vec<Spec>)> = None;
    for _ in 0..60 {
        let (arc, f) = match (g.family, g.form.shape) {
            (Family::Euro, _) => euro(rng, g),
            (Family::Chip, _) => chip(rng, g),
            (_, Shape::Progressive) => progressive(rng, g),
            (_, Shape::Groove) => groove(rng, g),
            (_, Shape::Song) => song(rng, g),
            _ => dance(rng, g),
        };
        let mut f = variations(rng, g, f);
        fit_last_break(g, bpm, &mut f);
        // 同じ主題の山ばかりにしない: ドロップ (サビ) は 4 回まで、曲の半分まで
        let drops = f.iter().filter(|x| x.0 == Drop);
        // 谷 (`FormDef::valleys`) の要るジャンルは、どれか 1 つある曲だけ
        let valley_ok = f.iter().any(|x| g.form.valleys.contains(&x.0));
        let ok = drops.clone().count() <= 4
            && drops.map(|x| x.1).sum::<u32>() * 2 <= f.iter().map(|x| x.1).sum::<u32>()
            && (g.form.valleys.is_empty() || valley_ok);
        if ok && (120.0..=300.0).contains(&dur(&f)) {
            return (arc, f);
        }
        if best
            .as_ref()
            .is_none_or(|b| (dur(&b.1) - 180.0).abs() > (dur(&f) - 180.0).abs())
        {
            best = Some((arc, f));
        }
    }
    best.unwrap()
}

/// 漸進型の最後の山の前のブレイク (最後のビルドの直前) の長さを曲の長さで決める (`GenreDef::short_break`。0 なら何もしない):
/// ブレイクを 8 小節にした曲の長さ (`generate` と同じ数え方) が上限より短ければ 8 小節、そうでなければ谷の種類のまま
/// (8 小節を引いていたら 16)。乱数は引かない
fn fit_last_break(g: &GenreDef, bpm: f64, f: &mut [Spec]) {
    if g.short_break <= 0.0 || g.form.shape != Shape::Progressive {
        return;
    }
    let Some(i) = f.iter().rposition(|x| x.0 == Build) else {
        return;
    };
    let Some(brk) = i.checked_sub(1).filter(|&j| f[j].0 == Break) else {
        return;
    };
    let bars = f.iter().map(|x| x.1).sum::<u32>() - f[brk].1 + 8 + super::ending::TAIL;
    f[brk].1 = if (bars as f64 * 240.0 / bpm) < g.short_break {
        8
    } else {
        f[brk].1.max(16)
    };
}

/// 曲頭: セットアップ (8 小節、DJ のミックスイン用の打楽器だけの素材) と、曲としてのイントロ (無し / 8 / 16 小節)。
/// `early` (サビ頭) はセットアップから直接ドロップへ入ることが多い
fn head(r: &mut Rng, g: &'static GenreDef, early: bool) -> Vec<Spec> {
    let (none, i8, i16) = g.form.intro;
    let none = if early { none * 3.0 } else { none };
    let mut f = vec![(Setup, 8, Var::Plain)];
    match *r.weighted(&[(0, none), (8, i8), (16, i16)]) {
        0 => {}
        n => f.push((Intro, n, Var::Plain)),
    }
    f
}

fn len(rng: &mut Rng, p16: f64) -> u32 {
    if rng.chance(p16) { 16 } else { 8 }
}

/// house / trance / big room
fn dance(r: &mut Rng, g: &'static GenreDef) -> (Arc, Vec<Spec>) {
    use Arc::*;
    let d = g
        .form
        .dance
        .as_ref()
        .expect("dance の文法のジャンルは dance の確率を持つ");
    let arc = *r.weighted(d.arcs);
    // DJ 向けのイントロは 16〜32 小節が多い (club): セットアップ 8 小節 + イントロ 0 / 8 / 16 小節
    let mut f = head(r, g, arc == Early);
    let peaks = match arc {
        Three | Rising => 3,
        // サビ頭は、ヴァースを挟んだ 2 つ目の山で終わるか、さらに谷を挟んで 3 つ目まで
        Early => 2 + r.chance(0.5) as usize,
        _ => 2,
    };
    for k in 0..peaks {
        let last = k + 1 == peaks;
        // 山の前 (A 相当 / 谷)
        let mut faked = false;
        let direct = if k == 0 {
            if arc == Early {
                // サビ頭: イントロの直後にドロップ、ヴァースは 2 番目の山の前
                f.push((Drop, 16, Var::Plain));
                f.push((Verse, len(r, 0.5), Var::Plain));
                continue;
            }
            f.push((Verse, len(r, d.verse16), Var::Plain));
            false
        } else if arc == Early && k == 1 {
            // サビ頭の後のヴァースが谷を兼ねる
            false
        } else {
            valley(r, g, arc, last, &mut f)
        };
        // 山へのアプローチ: ブリッジ・落ちサビは自前のライザーとフィルで直接ドロップへ
        if !direct {
            let fake = !last
                && r.chance(match arc {
                    Rising if k == 0 => 0.5,
                    _ => d.fake,
                });
            if fake {
                // フェイクドロップ: ビルド → 薄いドロップ (8) → もう一度ビルド → 本当のドロップ
                f.push((Build, 8, Var::Plain));
                f.push((Drop, 8, Var::Fake));
                faked = true;
            }
            // 2 つ目以降のビルドは短めに (2 回目のビルドは短くするか捻る)。長い溜めの型の最後は長く
            let b16 = match (arc, k) {
                (Epic, _) if last => 0.7,
                (_, 0) => d.build16 * 1.5,
                _ => d.build16 * 0.6,
            };
            f.push((Build, len(r, b16), Var::Plain));
        }
        // 山
        if last {
            f.push((Drop, 16, Var::Plain));
            let p_double = d.double
                + if matches!(arc, Rising | Epic) {
                    0.2
                } else {
                    0.0
                };
            if r.chance(p_double) {
                f.push((Drop, 16, Var::Plain));
            }
        } else {
            // 右肩上がりの最初の山は 8 小節 (フェイクドロップを挟んだら本当のドロップは 16)
            let short = arc == Rising && k == 0 && !faked;
            // 以前はここで確率でハーフタイムのドロップにしていた。本物のドロップは頭から通常のビートの方が盛り上がる
            // という感想で、ハーフタイムはフェイクドロップだけにした。乱数は同じだけ引く (他の曲の構成を変えない)
            // (ダブステップは元からハーフタイムで、ここで乱数を引いていなかった)
            if !short && d.half_draw {
                r.f();
            }
            f.push((Drop, if short { 8 } else { 16 }, Var::Plain));
        }
    }
    // 最後の山の後の余韻 (ハウス): グルーヴに戻してからアウトロ
    if d.tail_verse > 0.0 && r.chance(d.tail_verse) {
        f.push((Verse, 8, Var::Plain));
    }
    f.push((Outro, len(r, d.outro16), Var::Plain));
    (arc, f)
}

/// ドロップの後の谷。戻り値はドロップへ直接入るか (ブリッジ / 落ちサビで終わる)
fn valley(r: &mut Rng, g: &'static GenreDef, arc: Arc, last: bool, f: &mut Vec<Spec>) -> bool {
    use Arc::*;
    let d = g.form.dance.as_ref().unwrap();
    if last && arc == Epic {
        // 長い溜め: 長いブレイク (トランスは 32 小節も) か、C メロ → 落ちサビ
        return match r.below(3) {
            0 => {
                f.push((
                    Break,
                    if d.break32 && r.chance(0.6) { 32 } else { 16 },
                    Var::Plain,
                ));
                false
            }
            1 if !d.epic_bridge => {
                f.push((Break, 16, Var::Plain));
                false
            }
            1 => {
                f.push((Bridge, 8, Var::Plain));
                f.push((Quiet, len(r, 0.5), Var::Plain));
                true
            }
            _ => {
                f.push((Break, 16, Var::Plain));
                f.push((Quiet, 8, Var::Plain));
                true
            }
        };
    }
    // 最後の山の前は時々落ちサビ (主題を鍵盤で) にする
    if last && arc != Rising && r.chance(d.quiet) {
        f.push((Quiet, len(r, 0.3), Var::Plain));
        return true;
    }
    if arc == Rising {
        // 谷は短く
        f.push((*r.pick(&[Break, Break, Verse]), 8, Var::Plain));
        return false;
    }
    use Valley as V;
    let v = *r.weighted(d.valleys);
    match v {
        V::Br8 => f.push((Break, 8, Var::Plain)),
        V::Br16 => f.push((Break, 16, Var::Plain)),
        V::Br32 => f.push((Break, 32, Var::Plain)),
        V::Groove8 => f.push((Verse, 8, Var::Plain)),
        V::Groove16 => f.push((Verse, 16, Var::Plain)),
        V::Bridge8 | V::Bridge16 => {
            f.push((
                Bridge,
                if matches!(v, V::Bridge8) { 8 } else { 16 },
                Var::Plain,
            ));
            return true;
        }
        V::FakeBuild => {
            f.push((Build, 8, Var::Plain));
            f.push((Break, len(r, 0.5), Var::Plain));
        }
        V::AllBr16 | V::AllBr32 => f.push(shallow(v, 8, last)),
    }
    false
}

/// 谷の種類 `v` を、ビルドを使わない型 (漸進型・グルーヴ型) の谷 1 つにする: ブレイク (キック抜き) は `brk` 小節、
/// `Groove16` はヴァース 16 (2 回目以降は前半のベース・コードを抜く `variations`)、他はヴァース 8。
/// `AllBr16`・`AllBr32` は最後の山の前 (`last`) ならブレイク 16・32 小節、ほかはブレイク 16
fn shallow(v: Valley, brk: u32, last: bool) -> Spec {
    match v {
        Valley::Br8 | Valley::Br16 | Valley::Br32 => (Break, brk, Var::Plain),
        Valley::AllBr16 if last => (Break, 16, Var::Plain),
        Valley::AllBr32 if last => (Break, 32, Var::Plain),
        Valley::AllBr16 | Valley::AllBr32 => (Break, 16, Var::Plain),
        Valley::Groove16 => (Verse, 16, Var::Plain),
        _ => (Verse, 8, Var::Plain),
    }
}

/// 漸進型 (テクノ・プログレッシブハウス・サイケデリックトランス): ヴァースで層を積み、ビルド無しで山 (ドロップ) へ。
/// 山の後は浅い谷 (キックを残したヴァースか 8 小節のブレイク) からまた山へ。ビルドとギャップは最後の山の前だけ。
/// `DanceForm` の読み方: `arcs` の `Three` = 山 3 つ (他は 2 つ)・`Rising` = 最初の山が 8 小節・`Epic` = 最後の谷の
/// ブレイクが 16 小節。`valleys` は [`shallow`]。`build16`・`double`・`tail_verse`・`outro16` は break/drop 型と同じ。
/// 落ちサビ (`quiet`) は使わない
fn progressive(r: &mut Rng, g: &'static GenreDef) -> (Arc, Vec<Spec>) {
    use Arc::*;
    let d = g.form.dance.as_ref().expect("漸進型は dance の確率を持つ");
    let arc = *r.weighted(d.arcs);
    let mut f = head(r, g, false);
    // 最初のヴァース: イントロの後なら前半を引き算 (後半でベース・コードが入る。セットアップの直後はベースを続ける)
    let first = if f.len() > 1 { Var::Strip } else { Var::Plain };
    f.push((Verse, 16, first));
    let peaks = if arc == Three { 3 } else { 2 };
    for k in 0..peaks {
        let last = k + 1 == peaks;
        if k > 0 {
            let brk = if last && arc == Epic { 16 } else { 8 };
            f.push(shallow(*r.weighted(d.valleys), brk, last));
        }
        if last {
            f.push((Build, len(r, d.build16), Var::Plain));
            f.push((Drop, 16, Var::Plain));
            if r.chance(d.double) {
                f.push((Drop, 16, Var::Plain));
            }
        } else {
            let short = arc == Rising && k == 0;
            f.push((Drop, if short { 8 } else { 16 }, Var::Plain));
        }
    }
    if r.chance(d.tail_verse) {
        f.push((Verse, 8, Var::Plain));
    }
    f.push((Outro, len(r, d.outro16), Var::Plain));
    (arc, f)
}

/// グルーヴ型 (ハウス系): キックとベースのグルーヴを保ったまま、ヴァース (フックの無いグルーヴ) と山 (フックが戻る
/// ドロップ) を交互に。ビルド・フェイクドロップ・ギャップを使わず、谷は 8 小節のブレイクかヴァース (最後の山の前は `quiet` の確率で 8 小節の落ちサビ)。
/// `DanceForm` の読み方: `arcs` の `Three` = 山 3 つ・`Early` = イントロの直後に山 (山 2〜3 つ)・`Rising` = 最初の山が
/// 8 小節・他は山 2 つ。`valleys` は [`shallow`] (ブレイクは 8 小節だけ)。`verse16`・`double`・`tail_verse`・`outro16` は同じ
fn groove(r: &mut Rng, g: &'static GenreDef) -> (Arc, Vec<Spec>) {
    use Arc::*;
    let d = g
        .form
        .dance
        .as_ref()
        .expect("グルーヴ型は dance の確率を持つ");
    let arc = *r.weighted(d.arcs);
    let mut f = head(r, g, arc == Early);
    let peaks = match arc {
        Three => 3,
        Early => 2 + r.chance(0.5) as usize,
        _ => 2,
    };
    for k in 0..peaks {
        if k > 0 {
            // 最後の山の前は時々 8 小節の落ちサビ (主題を鍵盤で。ハウスの定番)
            if k + 1 == peaks && d.quiet > 0.0 && r.chance(d.quiet) {
                f.push((Quiet, 8, Var::Plain));
            } else {
                f.push(shallow(*r.weighted(d.valleys), 8, k + 1 == peaks));
            }
        } else if arc != Early {
            f.push((Verse, len(r, d.verse16), Var::Plain));
        }
        let short = arc == Rising && k == 0;
        f.push((Drop, if short { 8 } else { 16 }, Var::Plain));
    }
    if r.chance(d.double) {
        f.push((Drop, 16, Var::Plain));
    }
    if r.chance(d.tail_verse) {
        f.push((Verse, 8, Var::Plain));
    }
    f.push((Outro, len(r, d.outro16), Var::Plain));
    (arc, f)
}

/// 歌もの型 (ダンス系の編曲の骨組みのまま): ヴァース = A メロ、ビルド = B メロ (スネアロールと長いライザーの無い
/// プリコーラス。`dance_section`)、ドロップ = サビ、ブレイク = 間奏、落ちサビ、ブリッジ = C メロ。
/// (イントロ →) A → B → サビ → (間奏) → (A) → B → サビ → 大サビへの持っていき方 → 大サビ (→ もう 1 回) → アウトロ。
/// `DanceForm` の読み方: `arcs` の `Early` = サビ頭、`Epic` = 落ちサビ (`epic_bridge` なら 3 割で C メロ → 落ちサビ)、
/// `Three` = C メロ、他 = 間奏 → B メロ。`valleys` は 1 番の後の間奏 (`Br*` = ブレイク 8、他 = 無し)。
/// `verse16` (1 番の A メロ)・`double` (大サビの繰り返し)・`outro16` は同じ
fn song(r: &mut Rng, g: &'static GenreDef) -> (Arc, Vec<Spec>) {
    use Arc::*;
    let d = g
        .form
        .dance
        .as_ref()
        .expect("歌もの型は dance の確率を持つ");
    let p = Var::Plain;
    let arc = *r.weighted(d.arcs);
    let mut f = head(r, g, arc == Early);
    if arc == Early {
        f.push((Drop, 16, p));
    }
    f.extend([(Verse, len(r, d.verse16), p), (Build, 8, p), (Drop, 16, p)]);
    if matches!(
        r.weighted(d.valleys),
        Valley::Br8 | Valley::Br16 | Valley::Br32
    ) {
        f.push((Break, 8, p));
    }
    // 2 番: A B か B だけ
    if r.chance(0.75) {
        f.push((Verse, 8, p));
    }
    f.extend([(Build, 8, p), (Drop, 16, p)]);
    match arc {
        Epic => {
            if d.epic_bridge && r.chance(0.3) {
                f.push((Bridge, 8, p));
            }
            f.push((Quiet, 8, p));
        }
        Three => f.push((Bridge, 8, p)),
        _ => f.extend([(Break, 8, p), (Build, 8, p)]),
    }
    f.push((Drop, 16, p));
    if r.chance(d.double) {
        f.push((Drop, 16, p));
    }
    f.push((Outro, len(r, d.outro16), p));
    (arc, f)
}

/// ユーロビート: イントロ → リフ → A → B → サビ → リフ → 2 番 (A B / B だけ / A A B) → サビ → (C メロ / 落ちサビ / 間奏) → 大サビ → リフ
fn euro(r: &mut Rng, g: &'static GenreDef) -> (Arc, Vec<Spec>) {
    let p = Var::Plain;
    // ユーロビートのイントロは 16〜32 小節も多い (docs/structure.md): セットアップ 8 小節 + イントロ 0 / 8 / 16 小節
    let early = r.chance(0.2);
    let mut f = head(r, g, early);
    if early {
        f.push((Drop, 16, p));
    }
    f.push((Riff, 8, p));
    if r.chance(0.15) {
        f.push((Riff, 8, p));
    }
    f.push((AMelo, 8, p));
    if r.chance(0.25) {
        f.push((AMelo, 8, p));
    }
    f.extend([(BMelo, 8, p), (Drop, 16, p), (Riff, 8, p)]);
    if r.chance(0.25) {
        f.push((Riff, 8, p));
    }
    // 2 番: A B / B だけ (ハーフ) / A A B
    match *r.weighted(&[(0, 0.5), (1, 0.3), (2, 0.2)]) {
        0 => f.push((AMelo, 8, p)),
        2 => f.extend([(AMelo, 8, p), (AMelo, 8, p)]),
        _ => {}
    }
    f.extend([(BMelo, 8, p), (Drop, 16, p)]);
    // 大サビへの持っていき方
    let climax = *r.weighted(&[(0, 0.2), (1, 0.2), (2, 0.2), (3, 0.15), (4, 0.1), (5, 0.15)]);
    match climax {
        1 => f.extend([(Bridge, 8, p), (Drop, 16, p)]),
        2 => f.extend([(Quiet, 8, p), (Drop, 16, p)]),
        3 => f.extend([(Bridge, 8, p), (Quiet, 8, p), (Drop, 16, p)]),
        4 => f.extend([(Riff, 8, p), (Bridge, 8, p), (Quiet, 8, p), (Drop, 16, p)]),
        5 => f.extend([(Riff, 8, p), (Riff, 8, p), (BMelo, 8, p), (Drop, 16, p)]),
        _ => {}
    }
    if r.chance(0.25) {
        f.push((Drop, 16, p));
    }
    if r.chance(0.5) {
        f.push((Riff, 8, p));
    }
    f.push((Outro, len(r, 0.4), p));
    let arc = match climax {
        _ if early => Arc::Early,
        0 => Arc::Two,
        5 => Arc::Rising,
        _ => Arc::Epic,
    };
    (arc, f)
}

/// チップチューン: 主題 A / B (16 小節) とブリッジ (C) のループ。A B の後に「A B」「C A」「C A B」「A」「B A」を足していく
fn chip(r: &mut Rng, g: &'static GenreDef) -> (Arc, Vec<Spec>) {
    let p = Var::Plain;
    let mut f = head(r, g, false);
    let aab = r.chance(0.2);
    if aab {
        // AABA (A A' B A')
        f.extend([(ThemeA, 16, p), (ThemeA, 16, p), (ThemeB, 16, p)]);
    } else {
        f.extend([(ThemeA, 16, p), (ThemeB, 16, p)]);
    }
    let blocks = r.range(1, 3);
    let mut bridges = 0;
    for _ in 0..blocks {
        let c = len(r, 0.3);
        match *r.weighted(&[(0, 0.25), (1, 0.25), (2, 0.15), (3, 0.15), (4, 0.15)]) {
            0 => f.extend([(ThemeA, 16, p), (ThemeB, 16, p)]),
            1 => {
                f.extend([(Bridge, c, p), (ThemeA, 16, p)]);
                bridges += 1;
            }
            2 => {
                f.extend([(Bridge, c, p), (ThemeA, 16, p), (ThemeB, 16, p)]);
                bridges += 1;
            }
            3 => f.push((ThemeA, 16, p)),
            _ => f.extend([(ThemeB, 16, p), (ThemeA, 16, p)]),
        }
    }
    // 主題 A の再現 (2 回目以降。最後の主題 A が転調の場所) を必ず作る
    if f.iter().filter(|x| x.0 == ThemeA).count() < 2 {
        f.push((ThemeA, 16, p));
    }
    f.push((Outro, len(r, 0.4), p));
    let arc = match (aab, bridges) {
        (true, _) => Arc::Early,
        (_, 0) => Arc::Two,
        (_, 1) => Arc::Epic,
        _ => Arc::Three,
    };
    (arc, f)
}

/// 変奏: 2 回目以降の 16 小節のヴァース (チップは主題 B / A の 2 回目以降で最後でないもの) の前半を引き算、
/// ドロップ (サビ・山の主題) の直前のセクションの最後に 1 / 2 拍のギャップ
fn variations(r: &mut Rng, g: &'static GenreDef, mut f: Vec<Spec>) -> Vec<Spec> {
    let n = f.len();
    let last_peak = f
        .iter()
        .rposition(|x| matches!(x.0, Drop | ThemeA | ThemeB))
        .unwrap();
    let mut seen = std::collections::BTreeMap::new();
    for i in 0..n {
        let c = seen.entry(f[i].0).or_insert(0);
        let idx = *c;
        *c += 1;
        if f[i].2 != Var::Plain {
            continue;
        }
        let after_drop = i > 0 && f[i - 1].0 == Drop;
        let strip = match (g.family, f[i].0) {
            (Family::Chip, ThemeB) => idx > 0 && i != last_peak && r.chance(0.3),
            // ユーロビート: 最後のサビの後のリフは引き算で終わりへ (最後のサビを最も厚く)、2 番の A メロは時々ベース抜き
            (Family::Euro, Riff) => i > last_peak,
            (Family::Euro, AMelo) => idx > 0 && r.chance(0.35),
            // 2 回目以降のヴァース、またはドロップの直後に戻るヴァース (16 小節のみ。8 小節で抜くと 4 小節目で変わる)
            (Family::Chip | Family::Euro, _) => false,
            (_, Verse) => f[i].1 == 16 && (idx > 0 || after_drop) && r.chance(0.6),
            _ => false,
        };
        if strip {
            f[i].2 = Var::Strip;
        }
    }
    let p_gap = g.form.gap;
    // ユーロビートの最後のサビの前はキメ (全休止) があるので除く
    let last_drop = f.iter().rposition(|x| x.0 == Drop);
    for i in 1..n - 1 {
        let into_peak = match g.family {
            Family::Chip => i + 1 == last_peak,
            Family::Euro => f[i + 1].0 == Drop && Some(i + 1) != last_drop,
            // 漸進型・グルーヴ型は全体の無音で溜めない
            _ => f[i + 1].0 == Drop && !matches!(g.form.shape, Shape::Progressive | Shape::Groove),
        };
        if into_peak && !matches!(f[i].0, Setup | Intro) && f[i].2 == Var::Plain && r.chance(p_gap)
        {
            // 以前は 1 / 1 / 2 / 4 拍から選んでいた。1 小節 (4 拍) は長いという感想で 2 拍に (乱数の引き方は同じなので、
            // 1 拍・2 拍の曲は以前と同じ)
            f[i].2 = Var::Gap(*r.pick(&[1, 1, 2, 2]));
        }
    }
    f
}

/// 変奏の音を付ける (編曲の後、変わり目の FX とリズム変化の前)
pub fn vary(b: &mut Builder, p: &Plan) {
    let backbeat = if p.genre.family == Family::Euro {
        "snare"
    } else {
        "clap"
    };
    for s in &p.secs {
        let (a, e) = (s.at, s.end());
        match s.var {
            Var::Plain => {}
            // ギャップは全トラックが揃ってから付ける (`gaps`)
            Var::Gap(_) => {}
            // ハーフタイムはフェイクドロップだけ (8 小節)。本物のドロップは頭から通常のビート (docs/structure.md 3.10)
            Var::Fake => {
                half_time(b, backbeat, a, e);
                for t in ["chords", "arp", "perc", "shaker"] {
                    cut(b, t, a, e);
                }
            }
            Var::Strip => {
                let tracks: &[&str] = match p.genre.family {
                    Family::Chip => &["kick", "snare", "hat"],
                    Family::Euro => &["bass", "chords", "pad"],
                    Family::Dance => &["bass", "chords", "arp"],
                };
                // 16 小節以上は前半 8 小節、8 小節のセクションは全体
                let to = if s.bars >= 16 { a + 8 } else { e };
                for t in tracks {
                    cut(b, t, a, to);
                }
            }
        }
    }
}

/// ギャップのフィルの種類
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GapFill {
    /// 次のセクションのメロディの弱起 (アウフタクト) がフィルの役をする
    Pickup,
    /// スネアの 16 分 (32 分) の連打
    Snare,
    /// キックの 16 分の連打
    Kick,
    /// リバースのクラッシュ (チップはノイズのスイープ) がドロップの頭へ膨らむ
    Swell,
    /// 1 音だけ ([`last_note`] が選ぶ。`gap_fills` には書かない)
    #[serde(skip)]
    One,
}

/// ギャップの長さ (拍) → フィルの長さ (拍)。1 拍のギャップは前半を残響、最後の 8 分 (時々 16 分) をフィルにする。
/// 2 拍は最後の 1 拍
pub fn gap_fill_len(beats: u8, r: &mut Rng) -> f64 {
    let short = r.chance(0.3);
    match (beats, short) {
        (1, true) => 0.25,
        (1, false) => 0.5,
        _ => 1.0,
    }
}

/// ドロップ前のギャップ (`Var::Gap`) の音を付ける。全トラックが揃った後 (`generate` の最後) に呼ぶ。
///
/// - 残響: マスター音量ではなく、各トラックの fx の前の入力ゲイン (`input`) を絞る。直接音は止まり、
///   トラックのリバーブ・ディレイの余韻は鳴り続ける。リバーブの `size` をギャップの間に 0 へ下げて余韻を
///   ドロップの頭までに減衰させ、ドロップの頭の半拍は `size` 0・ディレイの帰還 0 のままにして余韻を消し、
///   ドロップの 1 拍目のキックとベースを濁らせない
/// - フィル: 最後の 1 拍 (1 拍のギャップは最後の 8 分か 16 分) をアウフタクトのフィルにする。
///   次のセクションのメロディに弱起があればそれがフィル (そのトラックは弱起の頭で開ける)。無ければジャンルと
///   シードでスネア / キックの連打 (元のトラックを写した専用のトラック `gap_snare` / `gap_kick`) か、
///   リバースのクラッシュ (FX のトラックをフィルの頭で開ける) を選ぶ。変わり目の吸い込み系の FX (リバースの
///   クラッシュ・キック・クラップ) はフィルがリバースのときだけフィルの頭から鳴らし、他はギャップの間は止める
pub fn gaps(b: &mut Builder, p: &Plan) {
    let last = last_note(b, p);
    for s in &p.secs {
        let Var::Gap(beats) = s.var else { continue };
        let bar = s.end() - 1;
        if p.kime == Some(bar) {
            continue;
        }
        let one = last.as_ref().filter(|x| x.0 == bar).map(|x| &x.1);
        gap(b, p, bar, beats, one);
    }
    // ユーロビートのキメの全休止の型 (docs/genres/eurobeat.md 4 章): キメの小節の最後の 1〜2 拍をギャップと同じく閉じる
    if let (Some(bar), super::Kime::Rest(beats)) = (p.kime, p.kime_kind) {
        gap(b, p, bar, beats, None);
    }
}

/// 1 音残しのクリップの名前の頭
pub const ONE: &str = "gap_fill_one_";
/// 1 音残しの歌の音量の倍率 (+6 dB。測って決めた)
const LAST_VOX: f32 = 2.0;

/// 1 音残しの音: (元のトラック, 音の文字列, 配置の (移調, オクターブ, follow))
type One = (&'static str, String, (i32, i32, crate::score::Follow));

/// 1 音残し (`SoundDef::last_note`) を使う曲なら、その 1 か所 (ギャップの小節) と残す音。乱数は専用。
/// 1 拍のギャップ (残響がまだ大きく 1 音が埋もれる)・弱起のあるギャップ (メロディが先に入る)・転調の直前には置かない
fn last_note(b: &Builder, p: &Plan) -> Option<(u32, One)> {
    let (share, parts) = p.genre.sound.last_note;
    let mut r = Rng::new(p.seed, &format!("last-note:{}", p.genre.rng_name()));
    if share <= 0.0 || !r.chance(share) {
        return None;
    }
    let mut spots = vec![];
    for w in p.secs.windows(2) {
        let (bar, drop) = (w[0].end() - 1, w[1].at);
        if !matches!(w[0].var, Var::Gap(2..))
            || w[1].part != Part::Drop
            || p.kime == Some(bar)
            || p.mod_at(drop).is_some()
            || !pickups(b, drop).is_empty()
        {
            continue;
        }
        let on: Vec<(One, f64)> = parts
            .iter()
            .filter_map(|&(t, w)| Some((one(b, t, drop)?, w)))
            .collect();
        if !on.is_empty() {
            spots.push((bar, on));
        }
    }
    if spots.is_empty() {
        return None;
    }
    let (bar, on) = spots.swap_remove(r.below(spots.len()));
    Some((bar, r.weighted(&on).clone()))
}

/// `track` の 1 音。太鼓は 1 打、旋律はドロップで最初に鳴る音 (和音ならそのまま) を 8 分で先に見せる
fn one(b: &Builder, track: &'static str, drop: u32) -> Option<One> {
    use crate::score::{NoteSeq, Token};
    let t = b.tracks.iter().find(|t| t.name == track)?;
    let (follow, octave) = b.defaults.get(track).copied().unwrap_or_default();
    if matches!(t.inst, crate::score::Instrument::Drum(_)) {
        return Some((track, "x:8@124".into(), (0, octave, follow)));
    }
    // ドロップで最初に鳴る音。ドロップで鳴らないトラック (歌) は直前に鳴らした音
    let mut near: Vec<_> = t
        .clips
        .iter()
        .filter(|c| c.param.is_none() && (drop.saturating_sub(24)..drop + 8).contains(&c.at.bar))
        .collect();
    near.sort_by(|a, b| {
        (a.at.bar, a.at.beat)
            .partial_cmp(&(b.at.bar, b.at.beat))
            .unwrap()
    });
    let next = near.iter().find(|c| c.at.bar >= drop);
    let pl = next.or(near.last())?;
    let mut toks = b.clips[&pl.clip]
        .notes
        .as_ref()?
        .0
        .iter()
        .filter_map(|t| match t {
            Token::Note { pitches, .. } => Some(Token::Note {
                pitches: pitches.clone(),
                dur: 0.5,
                tie: false,
                vel: Some(120),
            }),
            _ => None,
        });
    let tok = if next.is_some() {
        toks.next()
    } else {
        toks.next_back()
    }?;
    Some((
        track,
        NoteSeq(vec![tok]).to_string(),
        (pl.transpose, pl.octave, pl.follow),
    ))
}

/// `drop` 小節の頭の配置に弱起のあるトラックと、弱起の頭 (前の小節の拍)。変わり目の FX の吸い込み (`fx_in_*`) は数えない
fn pickups(b: &Builder, drop: u32) -> BTreeMap<String, f64> {
    let mut open = BTreeMap::new();
    for t in &b.tracks {
        let pk = t
            .clips
            .iter()
            .filter(|c| c.param.is_none() && c.at == Pos::bar(drop) && !c.clip.starts_with("fx_"))
            .map(|c| b.clips[&c.clip].pickup)
            .fold(0.0, f64::max);
        if pk > 0.0 {
            open.insert(t.name.clone(), 4.0 - pk);
        }
    }
    open
}

/// `bar` 小節の最後の `beats` 拍のギャップ
fn gap(b: &mut Builder, p: &Plan, bar: u32, beats: u8, one: Option<&One>) {
    use super::transition::{Fx, fx_at};
    let mut r = Rng::new(p.seed, &format!("gap{bar}"));
    let drop = bar + 1;
    let start = 4.0 - beats as f64;
    // 2 拍以上なら 1 拍 (1 音残しはギャップの最後の拍の頭に置く)
    let flen = gap_fill_len(beats, &mut r);
    // 次のセクションの頭に弱起のある配置 (メロディ・その写し)。弱起の頭 (ギャップの小節の拍)
    let mut open = pickups(b, drop);
    let swell = if p.genre.family == Family::Chip {
        Fx::ChipSweep
    } else {
        Fx::RevCrash
    };
    let kind = if one.is_some() {
        GapFill::One
    } else if !open.is_empty() {
        GapFill::Pickup
    } else {
        let w = p.genre.form.gap_fills;
        let k = *r.weighted(w);
        match k {
            GapFill::Swell if !b.has(swell.track()) => GapFill::Snare,
            GapFill::Kick if !b.has("kick") => GapFill::Snare,
            _ => k,
        }
    };
    let fill_at = 4.0 - flen;
    match kind {
        GapFill::Pickup => {}
        GapFill::Swell => {
            // 既に同じ小節頭へ向かう吸い込みがあれば、その最後の部分がフィルになる
            let placed = b
                .tracks
                .iter()
                .filter(|t| t.name == swell.track())
                .flat_map(|t| &t.clips)
                .any(|pl| pl.param.is_none() && pl.at == Pos::bar(drop));
            if !placed {
                // 16 分のリバースシンバルは吸い込みに聞こえないので半拍以上に (ギャップは閉じたまま、
                // 吸い込みが半拍前から鳴る)。ponytail: シンセウェーブ・プログレッシブハウス・ダブステップ・ユーロビートだけ (他のジャンルの譜面を変えないため)
                let len = if p.genre.form.long_swell {
                    flen.max(0.5)
                } else {
                    flen
                };
                fx_at(b, swell, drop, len);
            }
            // 吸い込み系の FX はフィルの頭から鳴らす
            for fx in [
                Fx::RevCrash,
                Fx::RevKick,
                Fx::RevClap,
                Fx::Uplift,
                Fx::ChipSweep,
            ] {
                open.insert(fx.track().into(), fill_at);
            }
        }
        GapFill::Snare | GapFill::Kick | GapFill::One => {
            let src = match (one, kind) {
                (Some(o), _) => o.0,
                (_, GapFill::Kick) => "kick",
                _ => "snare",
            };
            let name = &format!("gap_{src}");
            if let Some(t) = b.tracks.iter().find(|t| t.name == src).cloned() {
                if !b.has(name) {
                    // サイドチェインの検出元を参照する fx と、リバーブ・ディレイ (フィルの尾をドロップに残さない) は写さない
                    let fx =
                        t.fx.into_iter()
                            .filter(|f| {
                                f.source().is_none_or(str::is_empty)
                                    && !matches!(f, FxSpec::Reverb(_) | FxSpec::Delay(_))
                            })
                            .collect();
                    let def = b.defaults.get(src).copied().unwrap_or_default();
                    // 歌はほかの音の後ろに置く音量なので、1 音だけ残すときは上げる
                    let up = if src == "vox" { LAST_VOX } else { 1.0 };
                    b.track(name, t.inst, t.volume * up, t.pan, fx, def);
                }
                let text = match (kind, flen) {
                    (GapFill::One, _) => &one.unwrap().1,
                    (GapFill::Kick, 1.0) => "x:16@75 x@85 x@100 x@120",
                    (GapFill::Kick, 0.5) => "x:16@95 x@120",
                    (GapFill::Kick, _) => "x:32@100 x@120",
                    (_, 1.0) => "x:16@70 x@85 x@100 x@120",
                    (_, 0.5) => "x:16@95 x@120",
                    _ => "x:32@105 x@125",
                };
                let what = if one.is_some() { ONE } else { "gap_fill_" };
                let clip = b.notes(&format!("{what}{src}_{flen}"), text);
                let (follow, octave) = b.defaults.get(src).copied().unwrap_or_default();
                let (transpose, octave, follow) = one.map_or((0, octave, follow), |o| o.2);
                b.place(
                    name,
                    Placement {
                        clip,
                        at: Pos {
                            bar,
                            beat: fill_at + 1.0,
                        },
                        loops: 1,
                        transpose,
                        octave,
                        follow,
                        param: None,
                        ahead: 0.0,
                    },
                );
                // フィルの尾はドロップの頭で切る (尾の長いキック (melodicdubstep) は 2 拍後も鳴り、ドロップの頭を濁らせる)。
                // ドロップの頭は元のトラックが鳴らすので、専用のトラックはドロップの小節の終わりまで閉じておく
                let c = b.env("gap_fill_cut", "0=1 4=1 4.12=0 8=0 8=1", false);
                b.auto(name, &c, bar, "input");
            }
        }
    }
    // 入力ゲイン: ギャップの頭で閉じ、ドロップの頭 (弱起・フィルのトラックはその頭) の少し前で開く。
    // フィルの専用トラック (`gap_*`) は閉じない
    let f = |x: f64| (x * 1000.0).round() / 1000.0;
    let names: Vec<String> = b
        .tracks
        .iter()
        .filter(|t| t.clips.iter().any(|c| c.param.is_none()))
        .map(|t| t.name.clone())
        .collect();
    for name in names {
        let at = open.get(&name).copied().unwrap_or(4.0);
        // 弱起がギャップの頭より前から鳴るトラックも閉じない
        if !name.starts_with("gap_") && at > start + 0.01 {
            let o = f(at - 0.02).max(start);
            let c = b.env(
                &format!("gap_in_{start}_{o}"),
                &format!("0=1 {start}=1 {start}=0 {o}=0 {o}=1 4=1"),
                false,
            );
            b.auto(&name, &c, bar, "input");
        }
        // 余韻: ギャップの間にリバーブの size を 0 へ下げていき (尾がだんだん短くなってドロップの頭で消える)、
        // ドロップの頭の半拍はリバーブを短く (size 0)・ディレイの帰還を 0 にしたまま、その後で元に戻す。
        // 長いパッドのリバーブ (size 0.9 以上) をそのまま鳴らすとギャップが洗い流されて「間」にならない
        let t = b.tracks.iter().find(|t| t.name == name).unwrap();
        let size = t.fx.iter().find_map(|x| match x {
            FxSpec::Reverb(r) => Some(r.size),
            _ => None,
        });
        let fb = t.fx.iter().find_map(|x| match x {
            FxSpec::Delay(d) => Some(d.feedback),
            _ => None,
        });
        // ビルドの主旋律のロール (ギャップの直前まで詰めて強く鳴る) は、リバーブの返りの量もギャップの間は半分にする
        // (size を下げても鳴っている残響は残り、返りの多い鍵盤では「間」が埋まる。uplifting seed 3)
        let rolled = t.clips.iter().any(|c| {
            c.param.is_none()
                && super::stats::is_roll(&c.clip)
                && c.at.bar <= bar
                && c.at.bar as f64 + b.clips[&c.clip].body_len() / 4.0 > bar as f64
        });
        if rolled
            && let Some(m) = t.fx.iter().find_map(|x| match x {
                FxSpec::Reverb(r) => Some(r.mix),
                _ => None,
            })
        {
            let h = f(m as f64 / 2.0);
            let c = b.env(
                &format!("gap_wet_{start}_{m}"),
                &format!("0={m} {start}={m} {start}={h} 4.5={h} 4.5={m}"),
                false,
            );
            b.auto(&name, &c, bar, "fx.reverb.mix");
        }
        for (v, param, from) in [
            (size, "fx.reverb.size", start),
            (fb, "fx.delay.feedback", 4.0),
        ] {
            if let Some(v) = v {
                let c = b.env(
                    &format!("gap_tail_{from}_{v}"),
                    &format!("0={v} {from}={v} 4=0 4.5=0 4.5={v}"),
                    false,
                );
                b.auto(&name, &c, bar, param);
            }
        }
    }
}

/// [a, e) 小節のキックを 1 拍目だけ、バックビートを 3 拍目だけにする (BPM はそのままで半分の速さに聞かせる)。
/// `e` を越えて続く配置 (1 小節の clip のループ) は `e` で割り、`e` から先は元のまま
fn half_time(b: &mut Builder, backbeat: &str, a: u32, e: u32) {
    for (track, from, to) in [("kick", "four", "downbeat"), (backbeat, "backbeat", "on3")] {
        let Some(t) = b.tracks.iter_mut().find(|t| t.name == track) else {
            continue;
        };
        let mut out = vec![];
        for mut pl in std::mem::take(&mut t.clips) {
            if pl.param.is_none() && pl.clip == from && (a..e).contains(&pl.at.bar) {
                // four / backbeat は 1 小節の clip
                let n = e - pl.at.bar;
                let rest = (pl.loops > n).then(|| Placement {
                    at: Pos::bar(e),
                    loops: pl.loops - n,
                    ..pl.clone()
                });
                pl.loops = pl.loops.min(n);
                pl.clip = to.into();
                out.push(pl);
                out.extend(rest);
            } else {
                out.push(pl);
            }
        }
        t.clips = out;
    }
}

/// `track` の [from, to) 小節の音の配置を除く (ループの途中で割る。1 ループが整数小節の小節頭の配置だけ)
pub fn cut(b: &mut Builder, track: &str, from: u32, to: u32) {
    let Some(t) = b.tracks.iter().position(|t| t.name == track) else {
        return;
    };
    let mut out = vec![];
    for pl in std::mem::take(&mut b.tracks[t].clips) {
        let body = b.clips[&pl.clip].body_len() / 4.0;
        if pl.param.is_some() || pl.at.beat != 1.0 || body.fract() != 0.0 || body < 1.0 {
            out.push(pl);
            continue;
        }
        let body = body as u32;
        let (a, e) = (pl.at.bar, pl.at.bar + pl.loops * body);
        if e <= from || a >= to {
            out.push(pl);
            continue;
        }
        let before = from.saturating_sub(a) / body;
        if before > 0 {
            out.push(Placement {
                loops: before,
                ..pl.clone()
            });
        }
        let skip = (to - a).div_ceil(body);
        if skip < pl.loops {
            out.push(Placement {
                at: Pos::bar(a + skip * body),
                loops: pl.loops - skip,
                ..pl
            });
        }
    }
    b.tracks[t].clips = out;
}

/// エネルギーカーブの分類 (計測用): セクションごとの密度 (1 小節あたりの鳴っているトラック数) の列から、
/// 山 (前後より密度が高いセクションの塊) の数と、最も密なセクションの位置 (前半 / 後半) を返す
pub fn curve_shape(density: &[f64]) -> String {
    let n = density.len();
    if n < 3 {
        return "flat".into();
    }
    let body = &density[1..n - 1];
    let max = body.iter().cloned().fold(0.0, f64::max);
    let hi = max * 0.85;
    let mut peaks = 0;
    let mut prev = false;
    for &d in body {
        let h = d >= hi;
        if h && !prev {
            peaks += 1;
        }
        prev = h;
    }
    let top = body.iter().rposition(|&d| d >= max - 1e-9).unwrap();
    let late = top * 2 >= body.len();
    format!("{peaks} peaks, top {}", if late { "late" } else { "early" })
}

// ---------------------------------------------------------------------------
// ジャンルが宣言する構成の雛形 (docs/form_per_genre.md)。`GenreDef::form_templates` が空のジャンルは上の生成のまま
// ---------------------------------------------------------------------------

/// 雛形のセクションで鳴らす役 (回答の表の「鳴っているもの」の単位。トラックとの対応は docs/form_per_genre.md 3.3)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Kick,
    Bass,
    /// ハット・オープンハット・シェイカー・パーカッション
    Hat,
    /// クラップ・スネアのバックビート
    Clap,
    /// コード・パッド
    Chords,
    /// 主旋律 (とその写し)
    Lead,
    Arp,
    /// ライザー・クラッシュなどの効果音
    Fx,
}

/// 雛形の 1 セクション (回答の表の 1 行)
#[derive(Clone, Copy, Debug)]
pub struct FormSec {
    /// 既存の編曲・旋律・ビルド・ギャップ・検査がこのセクションをどれとして読むか
    pub part: Part,
    /// ジャンルでの呼び名 (回答の表の「セクション名」。いまは譜面に出さない)
    pub name: &'static str,
    /// 小節数の候補と重み (いまは 8 / 16 / 32)
    pub bars: &'static [(u32, f64)],
    /// エネルギー 1〜5 (下限, 上限)。共通の検査が期待値に使う (次の段)
    pub energy: (u8, u8),
    /// 鳴らす役。None は `part` の既定の編曲のまま (読むのは次の段)
    pub plays: Option<&'static [Role]>,
    /// 最後を無音にする確率 (次のセクションがドロップのときだけ)
    pub gap: f64,
    /// 無音の長さ (拍) の候補と重み。空は今の 1 / 1 / 2 / 2 拍から等確率。`GenreDef::silence_max` まで
    pub gap_beats: &'static [(u8, f64)],
    /// 行の演出 (ジャンルのフックが読む。docs/form_per_genre.md 9 章)
    pub tricks: &'static [Trick],
    /// 行の後半の差分 (2 回目のドロップの作り変えなど。前半は `plays`、後半は `Half::plays`)。行の小節数の半分で割る
    /// (32 小節の行は 16 + 16、16 小節の行は 8 + 8)。リズム・音色の差し替えはジャンルのフックが [`half_of`] で読む
    pub half: Option<Half>,
}

/// 雛形の行の演出。std は読まず、ジャンルのフックが `Sec::tpl` から読む
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick {
    /// キックを 4 つ打ちでないブレイクビーツの型にする (breakbeat-hardcore の型 1 のドロップ・ビルド)
    Breaks,
    /// この行 (ドロップ) の頭で必ず上げる転調 (j-core の大サビ)。`HarmonyDef::lift` の確率より優先し、`lift_semis` から選ぶ。
    /// std の `plan` が読む
    Lift,
    /// この行のセクションを引き算 (`Var::Strip`) にする (以前の文法の変奏を行で宣言する。eurobeat の最後のサビの後のリフ)
    Strip,
    /// この行を持つ雛形を選んだ曲は `GenreDef::variant` の定義で作る (synthwave の器楽型。雛形の最初の行に付ける)。
    /// `plan` が読み、雛形のジャンルは型違いを別の乱数で引かない
    Variant,
    /// 歌もの型 (`Shape::Song`) のジャンルでも、この行 (ビルド) を B メロではなくビルドの編曲にする (ブレイク明けのキックの
    /// フェードイン・スネアロール・ライザー・主旋律の断片の持ち込み)。std の `Sec::bmelo` が読む
    Build,
    /// この行 (落ちサビ) の最後の 4 小節をスネアロールにして次の山へ渡す (最後の小節のフィルの代わり)。std の `dance_section` が読む
    Roll,
    /// チップの系統のブリッジの行 (歌もの型の B メロ) を、ハーフタイムでなくビートを保った上昇型のプリコーラスの編曲にし、
    /// ビルドとして数える。std の `chip_section`・`Sec::kind` が読む
    PreChorus,
    /// この雛形の曲は曲頭のセットアップを n 小節 (0 は省く。8 以下) にする (雛形の最初の行に付ける。無ければ 8 小節)。
    /// 前の曲に重ねる・余韻が残る繋ぎで入る曲は長くする ([`setup_bars`])。std の `from_templates` が読む
    Setup(u32),
}

/// 雛形の 1 行の後半 (`FormSec::half`)
#[derive(Clone, Copy, Debug)]
pub struct Half {
    /// 後半に鳴らす役。None は `part` の既定の編曲のまま
    pub plays: Option<&'static [Role]>,
}

impl FormSec {
    pub const DEFAULT: FormSec = FormSec {
        part: Verse,
        name: "",
        bars: &[(16, 1.0)],
        energy: (3, 3),
        plays: None,
        gap: 0.0,
        gap_beats: &[],
        tricks: &[],
        half: None,
    };

    /// 演出 `t` を持つ行か
    pub fn has(&self, t: Trick) -> bool {
        self.tricks.contains(&t)
    }
}

/// 雛形 1 つ (回答の「型」。セットアップ (既定 8 小節、[`Trick::Setup`]) は自動で前に付くので書かない)
#[derive(Clone, Copy, Debug)]
pub struct FormTemplate {
    /// 選ばれる重み (回答の割合)
    pub weight: f64,
    /// 集計用のカーブの型 (`Plan::arc`)
    pub arc: Arc,
    pub secs: &'static [FormSec],
}

/// 曲頭のセットアップの小節数: 雛形の最初の行の [`Trick::Setup`] (無ければ 8)。前の曲に重ねて入る曲 (`link` が
/// `Overlap`) は 8 小節以上 (重ねる 8 小節の下地)、前の曲の余韻が残る繋ぎ (`Tail`) は 4 小節以上 (余韻の 1〜2 小節を
/// ベースの無い前半で受ける)。切る繋ぎ (セットアップを飛ばす) と前の曲の無い曲 (最初の曲・単独の生成) は宣言のまま
pub fn setup_bars(t: &FormTemplate, link: Option<super::Link>) -> u32 {
    let n = t
        .secs
        .first()
        .and_then(|s| {
            s.tricks.iter().find_map(|x| match x {
                Trick::Setup(n) => Some(*n),
                _ => None,
            })
        })
        .unwrap_or(8);
    match link {
        Some(super::Link::Overlap) => n.max(8),
        Some(super::Link::Tail) => n.max(4),
        _ => n,
    }
}

/// 雛形の構成 (セクションと、その元の雛形の行。セットアップは None)
pub type Templated = (Arc, Vec<(Spec, Option<&'static FormSec>)>);

/// 雛形の山の Part (チップチューンは主題 A、ほかはドロップ)。ギャップ・転調の行の相手
fn peak_part(g: &GenreDef) -> Part {
    if g.family == Family::Chip {
        ThemeA
    } else {
        Drop
    }
}

/// ギャップを置ける行の次の Part。チップチューンは主題 A・B (以前の文法は最後の主題の前。最後の主題 A は転調で、
/// その前のギャップは消える)、ほかはドロップ
fn gap_into(g: &GenreDef, p: Part) -> bool {
    if g.family == Family::Chip {
        matches!(p, ThemeA | ThemeB)
    } else {
        p == Drop
    }
}

/// 行を分けるセクションの単位 (小節)。山 (ドロップ・主題) は 16 (今の編曲の山の単位)、ユーロビートのリフ・A / B メロは
/// 8 (旋律の素材が 8 小節で、以前の文法も 8 小節を続けて並べていた)。None は分けない
fn row_unit(p: Part) -> Option<u32> {
    match p {
        Drop | ThemeA | ThemeB => Some(16),
        Riff | AMelo | BMelo => Some(8),
        _ => None,
    }
}

/// 系統ごとの、雛形に要る Part と書ける Part (旋律の素材の元になるセクションが要る。`compose_melody`)
fn family_parts(f: Family) -> (&'static [Part], &'static [Part]) {
    match f {
        Family::Dance => (
            &[Drop],
            &[Intro, Verse, Build, Drop, Break, Outro, Bridge, Quiet],
        ),
        Family::Euro => (
            &[Riff, AMelo, BMelo, Drop],
            &[Intro, Riff, AMelo, BMelo, Drop, Bridge, Quiet, Outro],
        ),
        Family::Chip => (&[ThemeA, ThemeB], &[Intro, ThemeA, ThemeB, Bridge, Outro]),
    }
}

/// 雛形から構成を作る: 雛形を重みで選び、セクションごとに小節数を引く。2:00〜5:00 に収まるまで 60 回引き直し、
/// 収まらなければ 3:00 に最も近いもの。32 小節のドロップは今の編曲の山の単位 (16 + 16 のダブルドロップ。転調・クライマックス・
/// 17 小節目からの足し算が読む) に写す
pub fn from_templates(
    rng: &mut Rng,
    g: &'static GenreDef,
    bpm: f64,
    link: Option<super::Link>,
) -> Templated {
    let dur = |f: &Templated| {
        (f.1.iter().map(|x| x.0.1).sum::<u32>() + super::ending::TAIL) as f64 * 240.0 / bpm
    };
    let tpls: Vec<(&'static FormTemplate, f64)> =
        g.form_templates.iter().map(|t| (t, t.weight)).collect();
    let mut best: Option<Templated> = None;
    for _ in 0..60 {
        let t = *rng.weighted(&tpls);
        let mut f = match setup_bars(t, link) {
            0 => vec![],
            n => vec![((Setup, n, Var::Plain), None)],
        };
        for (i, s) in t.secs.iter().enumerate() {
            let bars = *rng.weighted(s.bars);
            let into_drop = t.secs.get(i + 1).is_some_and(|x| gap_into(g, x.part));
            let var = if s.gap > 0.0 && into_drop && rng.chance(s.gap) {
                Var::Gap(if s.gap_beats.is_empty() {
                    *rng.pick(&[1, 1, 2, 2])
                } else {
                    *rng.weighted(s.gap_beats)
                })
            } else {
                Var::Plain
            };
            // 山の単位より長い行は単位ごとのセクションに分ける (ギャップは最後のセクション)
            let n = bars / row_unit(s.part).filter(|&u| bars > u).unwrap_or(bars);
            let strip = s.has(Trick::Strip);
            for k in 0..n {
                let v = match (strip, k + 1 == n) {
                    (true, _) => Var::Strip,
                    (false, true) => var,
                    (false, false) => Var::Plain,
                };
                f.push(((s.part, bars / n, v), Some(s)));
            }
        }
        let out = (t.arc, f);
        if (120.0..=300.0).contains(&dur(&out)) {
            return out;
        }
        if best
            .as_ref()
            .is_none_or(|b| (dur(b) - 180.0).abs() > (dur(&out) - 180.0).abs())
        {
            best = Some(out);
        }
    }
    best.unwrap()
}

/// 雛形の検査 (空なら問題なし)。今の編曲が読めない形 (4 小節のドロップ・ダンス系以外の系統など) は
/// 次の段まで弾く (docs/form_per_genre.md 6 章)
pub fn check_templates(g: &GenreDef) -> Vec<String> {
    let mut e = vec![];
    if g.form_templates.is_empty() {
        return e;
    }
    let (need, can) = family_parts(g.family);
    let peak = peak_part(g);
    for (k, t) in g.form_templates.iter().enumerate() {
        let k = k + 1;
        let at = |i: usize| format!("雛形 {k} のセクション {}", i + 1);
        if t.weight.is_nan() || t.weight <= 0.0 {
            e.push(format!("雛形 {k} の重みは正に ({})", t.weight));
        }
        if t.secs.last().is_none_or(|s| s.part != Outro) {
            e.push(format!("雛形 {k} の最後はアウトロに"));
        }
        for p in need {
            if !t.secs.iter().any(|s| s.part == *p) {
                e.push(format!("雛形 {k} に {p:?} が要る"));
            }
        }
        // セットアップ 8 小節と終わりの小節を含めた最短・最長
        let (mut lo, mut hi) = (8 + super::ending::TAIL, 8 + super::ending::TAIL);
        for (i, s) in t.secs.iter().enumerate() {
            if !can.contains(&s.part) {
                e.push(format!("{}: {:?} は書けない", at(i), s.part));
            }
            if s.bars.is_empty() {
                e.push(format!("{}: 小節数の候補が無い", at(i)));
            }
            if s.has(Trick::Variant) && (i > 0 || g.variant.is_none()) {
                e.push(format!(
                    "{}: Variant は型違いのあるジャンルの最初の行だけ",
                    at(i)
                ));
            }
            // 4 小節は山以外 (山は 16 小節の単位で読む。docs/form_per_genre.md 9 章)。分ける行は単位の倍数
            for &(n, w) in s.bars {
                let four = n == 4 && row_unit(s.part) != Some(16);
                let unit = row_unit(s.part).is_none_or(|u| n <= u || n % u == 0);
                if !unit {
                    e.push(format!("{}: 小節数 {n} は分ける単位の倍数に", at(i)));
                }
                if !(four || [8, 16, 32].contains(&n)) || w.is_nan() || w <= 0.0 {
                    e.push(format!(
                        "{}: 小節数 {n} (重み {w}) は 8 / 16 / 32 (ドロップ以外は 4 も) と正の重みに",
                        at(i)
                    ));
                }
            }
            lo += s.bars.iter().map(|x| x.0).min().unwrap_or(0);
            hi += s.bars.iter().map(|x| x.0).max().unwrap_or(0);
            let (a, b) = s.energy;
            if !(1 <= a && a <= b && b <= 5) {
                e.push(format!("{}: エネルギー {a}〜{b} は 1〜5 に", at(i)));
            }
            if !(0.0..=1.0).contains(&s.gap) {
                e.push(format!("{}: gap は 0〜1 に ({})", at(i), s.gap));
            }
            if s.part == Outro && s.bars.iter().any(|x| x.0 > 16) {
                e.push(format!("{}: アウトロは 16 小節まで", at(i)));
            }
            for &(n, w) in s.gap_beats {
                if n == 0 || n > g.silence_max.min(4) || w.is_nan() || w <= 0.0 {
                    e.push(format!(
                        "{}: 無音 {n} 拍 (重み {w}) は 1〜{} 拍と正の重みに",
                        at(i),
                        g.silence_max.min(4)
                    ));
                }
            }
            if s.has(Trick::Lift) && s.part != peak {
                e.push(format!("{}: Lift は山の行だけ", at(i)));
            }
            if s.half.is_some() && s.bars.iter().any(|x| x.0 < 16) {
                e.push(format!("{}: half は 16 小節以上の行だけ", at(i)));
            }
            let into_drop = t.secs.get(i + 1).is_some_and(|x| gap_into(g, x.part));
            if s.gap > 0.0 && (s.part == Intro || !into_drop) {
                e.push(format!(
                    "{}: gap は次がドロップのセクションだけ (イントロは不可)",
                    at(i)
                ));
            }
        }
        // テンポの範囲の両端で、2:00〜5:00 に入る小節数の組み合わせがあるか
        for bpm in [g.bpm.0, g.bpm.1] {
            let sec = |n: u32| n as f64 * 240.0 / bpm;
            if sec(lo) > 300.0 || sec(hi) < 120.0 {
                e.push(format!(
                    "雛形 {k}: {bpm} BPM で {:.0}〜{:.0} 秒 (2:00〜5:00 に入らない)",
                    sec(lo),
                    sec(hi)
                ));
            }
        }
    }
    e
}

impl Role {
    /// トラックの役 (役の決まらないトラックは None で、`plays` で抜かない)。ギャップのフィルの専用トラック (`gap_*`) は除く
    pub fn of(track: &str) -> Option<Role> {
        use Role::*;
        let pre = |p: &[&str]| {
            p.iter()
                .any(|x| track == *x || track.starts_with(&format!("{x}_")))
        };
        if track.starts_with("gap_") {
            None
        } else if pre(&["kick"]) {
            Some(Kick)
        } else if pre(&["bass", "sub", "tri"]) {
            Some(Bass)
        } else if pre(&["hat", "ohat", "shaker", "perc", "ride"]) {
            Some(Hat)
        } else if pre(&["clap", "snare"]) {
            Some(Clap)
        } else if pre(&["chords", "pad", "pad2", "pad7", "stab", "wall"])
            // ギターのカッティング (nu-disco・french-house の `gtr`、eurobeat の `gtr`・`gtr2`)。主旋律の `gtr_lead` は含めない
            || track == "gtr"
            || track == "gtr2"
        {
            Some(Chords)
        } else if pre(&["lead", "lead2", "keys", "vox", "riff"]) {
            Some(Lead)
        } else if pre(&["arp"]) {
            Some(Arp)
        } else if pre(&["riser", "crash", "fall", "fx", "rev", "uplift"]) {
            Some(Fx)
        } else {
            None
        }
    }
}

/// 雛形の行の (頭, 後半の頭, 終わり) の小節。行は同じ雛形の行が続くセクション (32 小節のドロップは 16 + 16)
pub fn row_span(p: &Plan, s: &Sec) -> Option<(u32, u32, u32)> {
    let t = s.tpl?;
    let same = |x: &&Sec| x.tpl.is_some_and(|u| std::ptr::eq(u, t));
    let i = p.secs.iter().position(|x| x.at == s.at)?;
    let a = p.secs[..=i]
        .iter()
        .rev()
        .take_while(same)
        .last()
        .map_or(s.at, |x| x.at);
    let e = p.secs[i..]
        .iter()
        .take_while(same)
        .last()
        .map_or(s.end(), |x| x.end());
    Some((a, a + (e - a) / 2, e))
}

/// `half` を持つ行のセクションなら、その行の (頭, 後半の頭, 終わり) の小節 (ジャンルのフックが作り変えの前半 / 後半を読む)
pub fn half_of(p: &Plan, s: &Sec) -> Option<(u32, u32, u32)> {
    s.tpl?.half?;
    row_span(p, s)
}

/// セクション `s` の雛形の `plays` (`half` を持つ行の後半は `Half::plays`)。None は Part の既定の編曲 (雛形の無いセクションも)
pub fn plays_of(p: &Plan, s: &Sec) -> Option<&'static [Role]> {
    let t = s.tpl?;
    match (t.half, half_of(p, s)) {
        (Some(h), Some((_, mid, _))) if s.at >= mid => h.plays,
        _ => t.plays,
    }
}

/// 雛形の `plays` を読む: `plays` を持つセクションで、そこに無い役のトラックの音の配置を抜く (編曲・旋律・変わり目の後)。
/// `half` を持つ行は、後半 (行の小節数の半分から) を `Half::plays` で読む。
/// 足すのはキック抜きの Part (ブレイク・落ちサビ) のキック (4 つ打ち) だけ。
/// ponytail: ほかの役は足さない (Part の既定の編曲に無い役は鳴らない。次の段)。1 小節単位の配置だけ割る (`cut`) ので、
/// セクションをまたぐ小節の途中の配置 (弱起など) は残る
pub fn apply_plays(b: &mut Builder, p: &Plan) {
    // セットアップは続く行に合わせる (`GenreDef::setup_follow`)。アプローチの音など小節の途中の配置も含めて、セットアップの中で
    // 始まる音を全部抜く
    if let Some(s) = p.secs.first().filter(|s| s.part == Setup) {
        let names: Vec<String> = b
            .tracks
            .iter()
            .filter(|t| Role::of(&t.name).is_some_and(|r| setup_cuts(p, r)))
            .map(|t| t.name.clone())
            .collect();
        for t in names {
            let i = b.tracks.iter().position(|x| x.name == t).unwrap();
            b.tracks[i]
                .clips
                .retain(|pl| pl.param.is_some() || !(s.at..s.end()).contains(&pl.at.bar));
        }
    }
    for s in &p.secs {
        let Some(t) = s.tpl else {
            continue;
        };
        let mut parts = vec![(s.at, s.end(), t.plays)];
        if let (Some(h), Some((_, mid, _))) = (t.half, half_of(p, s)) {
            parts = vec![
                (s.at, mid.clamp(s.at, s.end()), t.plays),
                (mid.clamp(s.at, s.end()), s.end(), h.plays),
            ];
        }
        for (a, e, plays) in parts {
            let Some(plays) = plays.filter(|_| a < e) else {
                continue;
            };
            let names: Vec<String> = b
                .tracks
                .iter()
                .filter(|t| Role::of(&t.name).is_some_and(|r| !plays.contains(&r)))
                .map(|t| t.name.clone())
                .collect();
            for t in names {
                cut(b, &t, a, e);
                // 3 連を含む 1 小節の型 (ハットのロールなど) は長さが浮動小数の誤差で整数の小節にならず `cut` が残すので、
                // 区間の中で始まって区間に収まる 1 回の配置を除く
                let i = b.tracks.iter().position(|x| x.name == t).unwrap();
                let clips = &b.clips;
                b.tracks[i].clips.retain(|pl| {
                    let body = clips[&pl.clip].body_len() / 4.0;
                    let n = body.round();
                    !(pl.param.is_none()
                        && pl.at.beat == 1.0
                        && pl.loops == 1
                        && n >= 1.0
                        && (body - n).abs() < 1e-6
                        && (a..e).contains(&pl.at.bar)
                        && pl.at.bar + n as u32 <= e)
                });
            }
            if plays.contains(&Role::Kick) && matches!(s.part, Break | Quiet) {
                b.put("kick", "four", a, e - a);
            }
            // キックを抜いたアウトロは、終わりの合図 (アウトロの次の小節) でもキックを鳴らさない (`setup_follow` のジャンル)
            if p.genre.setup_follow && s.part == Outro && !plays.contains(&Role::Kick) {
                let names: Vec<String> = b
                    .tracks
                    .iter()
                    .filter(|t| Role::of(&t.name) == Some(Role::Kick))
                    .map(|t| t.name.clone())
                    .collect();
                for t in names {
                    cut(b, &t, e, e + super::ending::TAIL);
                }
            }
        }
    }
}

/// セットアップが鳴らさない役 (`GenreDef::setup_follow` のジャンルで、続くセクションの雛形の行の `plays` に無い
/// キック・ハット・クラップ・ベースと、パッド (`SetupDef::pad`) の和音の役)。それ以外は false (今まで通り)
pub fn setup_cuts(p: &Plan, r: Role) -> bool {
    p.genre.setup_follow
        && matches!(
            r,
            Role::Kick | Role::Hat | Role::Clap | Role::Bass | Role::Chords
        )
        && p.secs.first().is_some_and(|s| s.part == Setup)
        && p.secs
            .get(1)
            .and_then(|s| s.tpl)
            .and_then(|t| t.plays)
            .is_some_and(|x| !x.contains(&r))
}

/// ドロップの行 (始まり, 終わり) を曲の順に (フェイクを除く)。雛形の 32 小節の行 (16 + 16 のセクション) は 1 つに数える。雛形の無い
/// 曲はセクションごと (下の [`drop_rows`] は雛形の曲だけ)。ドロップの頭の主題を外すジャンルのフック (deep-house・tech-house・french-house・nu-disco・acid-house) が読む
pub fn drop_rows_any(p: &Plan) -> Vec<(u32, u32)> {
    let mut rows: Vec<(u32, u32, Option<&'static FormSec>)> = vec![];
    for s in p
        .secs
        .iter()
        .filter(|s| s.part == Drop && s.var != Var::Fake)
    {
        match rows.last_mut() {
            Some(r) if r.1 == s.at && r.2.zip(s.tpl).is_some_and(|(a, b)| std::ptr::eq(a, b)) => {
                r.1 = s.end()
            }
            _ => rows.push((s.at, s.end(), s.tpl)),
        }
    }
    rows.into_iter().map(|r| (r.0, r.1)).collect()
}

/// [`drop_rows_any`] のうち、最後でなく、すぐ後にドロップの行が続かない行 (主題を頭から外す山。雛形の無い曲では
/// `parts::detroit_techno::bare_drops` と同じ)
pub fn bare_rows(p: &Plan) -> Vec<(u32, u32)> {
    drop_rows_any(p)
        .windows(2)
        .filter(|w| w[0].1 != w[1].0)
        .map(|w| w[0])
        .collect()
}

/// 雛形の山 (Drop) の行ごとの (頭, 後半の頭, 終わり) の小節 (曲の頭から順。32 小節の行の 16 + 16 は 1 つ)。
/// 雛形の無いジャンルは空
pub fn drop_rows(p: &Plan) -> Vec<(u32, u32, u32)> {
    let mut v: Vec<(u32, u32, u32)> = p
        .secs
        .iter()
        .filter(|s| s.part == Drop)
        .filter_map(|s| row_span(p, s))
        .collect();
    v.dedup();
    v
}
