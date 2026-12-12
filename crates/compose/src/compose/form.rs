//! 曲構成の生成 (docs/structure.md)。固定の型の一覧から選ぶのではなく、
//! 1. エネルギーカーブの型 ([`Arc`]: 山 2 つ・山 3 つ・サビ頭・右肩上がり・長い溜め) を選び、
//! 2. ジャンルの文法 (どのセクションが続けられるか・長さの候補) に沿って山と谷を並べ、
//! 3. 変奏の規則 ([`Var`]: ドロップ前のギャップ・フェイクドロップ (ハーフタイム)・2 回目のヴァースの引き算) を付け、
//!
//! 曲の長さ (2:00〜5:00) を満たすまで引き直す。セクションは 8 / 16 / 32 小節だけなので、開始小節は常に 8 の倍数 + 1。
//! 変奏の音は [`vary`] が編曲の後に付ける (セクション内の装飾だけで、セクションの境界は変えない)

use super::{Builder, Family, Genre, Part, Part::*, Plan, Rng, family};
use crate::fx::FxSpec;
use crate::score::{Placement, Pos};
use std::collections::BTreeMap;

/// セクションの変奏 (セクション内の装飾)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Var {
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
    pub(super) fn label(self) -> Option<String> {
        match self {
            Var::Plain => None,
            Var::Gap(n) => Some(format!("gap {n} beats")),
            Var::Fake => Some("fake drop".into()),
            Var::Strip => Some("stripped".into()),
        }
    }
}

/// エネルギーカーブの型
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Arc {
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

pub(super) type Spec = (Part, u32, Var);

/// テンポ `bpm` で 2:00〜5:00 に収まり、ドロップ (サビ) が 4 回まで・曲の半分までの構成を作る
/// (引き直し 60 回で収まらなければ 3:00 に最も近いもの)
pub(super) fn generate(rng: &mut Rng, g: Genre, bpm: f64) -> (Arc, Vec<Spec>) {
    let dur = |f: &[Spec]| f.iter().map(|x| x.1).sum::<u32>() as f64 * 240.0 / bpm;
    let mut best: Option<(Arc, Vec<Spec>)> = None;
    for _ in 0..60 {
        let (arc, f) = match g {
            Genre::Eurobeat => euro(rng),
            Genre::Chiptune => chip(rng),
            _ => dance(rng, g),
        };
        let f = variations(rng, g, f);
        // 同じ主題の山ばかりにしない: ドロップ (サビ) は 4 回まで、曲の半分まで
        let drops = f.iter().filter(|x| x.0 == Drop);
        // ハウスは主題をドロップと (倍の音価で) ブレイクにしか置かないので、ブレイクの無い曲はメロディのリズムが単調になる
        // ニューディスコは主題を鍵盤が弾く落ちサビもブレイクと同じ役 (主題・ストリングスの白玉) なので、どちらかが
        // あればよい (山 2 つの型の唯一の谷が落ちサビになる曲を捨てない)
        let valley_ok = f.iter().any(|x| x.0 == Break)
            || (g == Genre::NuDisco && f.iter().any(|x| x.0 == Quiet));
        let ok = drops.clone().count() <= 4
            && drops.map(|x| x.1).sum::<u32>() * 2 <= f.iter().map(|x| x.1).sum::<u32>()
            && (!matches!(g, Genre::House | Genre::DeepHouse | Genre::NuDisco) || valley_ok);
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

/// 曲頭: セットアップ (8 小節、DJ のミックスイン用の打楽器だけの素材) と、曲としてのイントロ (無し / 8 / 16 小節)。
/// `early` (サビ頭) はセットアップから直接ドロップへ入ることが多い
fn head(r: &mut Rng, g: Genre, early: bool) -> Vec<Spec> {
    let (none, i8, i16) = match g {
        Genre::House | Genre::Trance => (0.2, 0.5, 0.3),
        Genre::Edm => (0.3, 0.5, 0.2),
        // ダブステップ: 重ねる繋ぎに使えるよう、イントロは 8 小節が主
        Genre::Dubstep => (0.2, 0.55, 0.25),
        // シンセウェーブ: 遅いので 16 小節のイントロは少なめ (8 小節で約 17 秒)
        Genre::Synthwave => (0.25, 0.6, 0.15),
        // ニューディスコ: DJ で繋ぐディスコ・ハウスなので 8 / 16 小節のイントロ (フィルタで開いていく入りが多い)
        Genre::NuDisco => (0.15, 0.55, 0.3),
        // テクノ・サイケデリックトランスは DJ 向けにイントロを長めに (16 小節が多い)
        Genre::Techno | Genre::Psytrance => (0.1, 0.4, 0.5),
        // ディープハウスも DJ 向けにイントロを長めに (ミックスの間に溶け込ませる)
        Genre::DeepHouse => (0.1, 0.5, 0.4),
        Genre::Eurobeat => (0.15, 0.6, 0.25),
        Genre::Chiptune => (0.3, 0.6, 0.1),
    };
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

/// house / trance / EDM
fn dance(r: &mut Rng, g: Genre) -> (Arc, Vec<Spec>) {
    use Arc::*;
    let (house, trance) = (
        matches!(g, Genre::House | Genre::DeepHouse),
        g == Genre::Trance,
    );
    let arc = *r.weighted(match g {
        Genre::House => &[
            (Two, 0.35),
            (Three, 0.2),
            (Early, 0.25),
            (Rising, 0.1),
            (Epic, 0.1),
        ],
        Genre::Trance => &[
            (Two, 0.25),
            (Three, 0.2),
            (Early, 0.1),
            (Rising, 0.15),
            (Epic, 0.3),
        ],
        // サイケデリックトランス: 長いブレイクとビルドの溜め (Epic) が多い。サビ頭は無し
        Genre::Psytrance => &[(Two, 0.3), (Three, 0.2), (Rising, 0.15), (Epic, 0.35)],
        // テクノ: サビ頭は無し (ドロップは「戻ってくる」もの)。長い溜めと山 2〜3 つ
        Genre::Techno => &[(Two, 0.35), (Three, 0.25), (Rising, 0.15), (Epic, 0.25)],
        // ディープハウス: グルーヴを長く保つ。サビ頭・長い溜めは少なく、山 2 つが主
        Genre::DeepHouse => &[
            (Two, 0.45),
            (Three, 0.2),
            (Early, 0.1),
            (Rising, 0.15),
            (Epic, 0.1),
        ],
        _ => &[
            (Two, 0.3),
            (Three, 0.2),
            (Early, 0.25),
            (Rising, 0.2),
            (Epic, 0.05),
        ],
    });
    // DJ 向けのイントロは 16〜32 小節が多い (club): セットアップ 8 小節 + イントロ 0 / 8 / 16 小節
    let mut f = head(r, g, arc == Early);
    let peaks = match arc {
        Three | Rising => 3,
        // サビ頭は、ヴァースを挟んだ 2 つ目の山で終わるか、さらに谷を挟んで 3 つ目まで
        Early => 2 + r.chance(0.5) as usize,
        _ => 2,
    };
    let p_build16 = match g {
        Genre::Trance | Genre::Psytrance => 0.35,
        // テクノはビルドが長い (16 小節を多めに)
        Genre::Techno => 0.4,
        Genre::Edm => 0.15,
        _ => 0.1,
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
            f.push((
                Verse,
                len(r, if g == Genre::Edm { 0.4 } else { 0.7 }),
                Var::Plain,
            ));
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
                && r.chance(match (g, arc) {
                    (_, Rising) if k == 0 => 0.5,
                    (Genre::Edm, _) => 0.2,
                    (Genre::Trance, _) => 0.12,
                    _ => 0.05,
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
                (_, 0) => p_build16 * 1.5,
                _ => p_build16 * 0.6,
            };
            f.push((Build, len(r, b16), Var::Plain));
        }
        // 山
        if last {
            f.push((Drop, 16, Var::Plain));
            let p_double = match g {
                Genre::House | Genre::DeepHouse => 0.15,
                Genre::Trance => 0.35,
                _ => 0.3,
            } + if matches!(arc, Rising | Epic) {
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
            if !short && g != Genre::Dubstep {
                r.f();
            }
            f.push((Drop, if short { 8 } else { 16 }, Var::Plain));
        }
    }
    // 最後の山の後の余韻: ハウスはグルーヴに戻してからアウトロ
    if house && r.chance(0.2) {
        f.push((Verse, 8, Var::Plain));
    }
    f.push((
        Outro,
        len(r, if house || trance { 0.6 } else { 0.4 }),
        Var::Plain,
    ));
    (arc, f)
}

/// ドロップの後の谷。戻り値はドロップへ直接入るか (ブリッジ / 落ちサビで終わる)
fn valley(r: &mut Rng, g: Genre, arc: Arc, last: bool, f: &mut Vec<Spec>) -> bool {
    use Arc::*;
    // サイケデリックトランスも長いブレイク (30 秒〜1 分以上。Wikipedia) を 32 小節にする
    let trance = matches!(g, Genre::Trance | Genre::Psytrance);
    if last && arc == Epic {
        // 長い溜め: 長いブレイク (トランスは 32 小節も) か、C メロ → 落ちサビ
        return match r.below(3) {
            0 => {
                f.push((
                    Break,
                    if trance && r.chance(0.6) { 32 } else { 16 },
                    Var::Plain,
                ));
                false
            }
            // テクノはブリッジ (歌メロのハーフタイム) を使わない
            1 if matches!(g, Genre::Techno | Genre::Psytrance) => {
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
    let p_quiet = match g {
        Genre::House | Genre::DeepHouse => 0.25,
        Genre::Techno | Genre::Psytrance => 0.1,
        Genre::Trance => 0.15,
        _ => 0.2,
    };
    if last && arc != Rising && r.chance(p_quiet) {
        f.push((Quiet, len(r, 0.3), Var::Plain));
        return true;
    }
    if arc == Rising {
        // 谷は短く
        f.push((*r.pick(&[Break, Break, Verse]), 8, Var::Plain));
        return false;
    }
    #[derive(Clone, Copy)]
    enum V {
        Br8,
        Br16,
        Br32,
        Groove8,
        Groove16,
        Bridge8,
        Bridge16,
        /// フェイクビルド: ビルドしてドロップではなくブレイクに落とす
        FakeBuild,
    }
    let v = *r.weighted(match g {
        Genre::House | Genre::DeepHouse => &[
            (V::Br8, 0.3),
            (V::Br16, 0.15),
            (V::Groove8, 0.15),
            (V::Groove16, 0.1),
            (V::Bridge8, 0.15),
            (V::FakeBuild, 0.05),
        ][..],
        Genre::Trance => &[
            (V::Br16, 0.4),
            (V::Br8, 0.15),
            (V::Br32, 0.1),
            (V::Bridge8, 0.12),
            (V::Bridge16, 0.08),
            (V::FakeBuild, 0.1),
        ],
        // サイケデリックトランス: 長いブレイクが主 (16 / 32 小節)。ハーフタイムのブリッジ (歌メロ) は使わない
        Genre::Psytrance => &[
            (V::Br16, 0.45),
            (V::Br8, 0.15),
            (V::Br32, 0.15),
            (V::Groove16, 0.15),
            (V::FakeBuild, 0.1),
        ],
        // テクノ: ブレイクは短め、グルーヴのまま谷にすることも多い。ハーフタイムのブリッジ (歌メロ) は使わない
        Genre::Techno => &[
            (V::Br8, 0.4),
            (V::Br16, 0.15),
            (V::Groove8, 0.25),
            (V::Groove16, 0.1),
            (V::FakeBuild, 0.1),
        ],
        _ => &[
            (V::Br8, 0.35),
            (V::Br16, 0.15),
            (V::Groove8, 0.2),
            (V::Bridge8, 0.15),
            (V::FakeBuild, 0.1),
        ],
    });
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
    }
    false
}

/// ユーロビート: イントロ → リフ → A → B → サビ → リフ → 2 番 (A B / B だけ / A A B) → サビ → (C メロ / 落ちサビ / 間奏) → 大サビ → リフ
fn euro(r: &mut Rng) -> (Arc, Vec<Spec>) {
    let p = Var::Plain;
    // ユーロビートのイントロは 16〜32 小節も多い (docs/structure.md): セットアップ 8 小節 + イントロ 0 / 8 / 16 小節
    let early = r.chance(0.2);
    let mut f = head(r, Genre::Eurobeat, early);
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
fn chip(r: &mut Rng) -> (Arc, Vec<Spec>) {
    let p = Var::Plain;
    let mut f = head(r, Genre::Chiptune, false);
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
fn variations(r: &mut Rng, g: Genre, mut f: Vec<Spec>) -> Vec<Spec> {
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
        let strip = match (g, f[i].0) {
            (Genre::Chiptune, ThemeB) => idx > 0 && i != last_peak && r.chance(0.3),
            // ユーロビート: 最後のサビの後のリフは引き算で終わりへ (最後のサビを最も厚く)、2 番の A メロは時々ベース抜き
            (Genre::Eurobeat, Riff) => i > last_peak,
            (Genre::Eurobeat, AMelo) => idx > 0 && r.chance(0.35),
            // 2 回目以降のヴァース、またはドロップの直後に戻るヴァース (16 小節のみ。8 小節で抜くと 4 小節目で変わる)
            (Genre::Chiptune | Genre::Eurobeat, _) => false,
            (_, Verse) => f[i].1 == 16 && (idx > 0 || after_drop) && r.chance(0.6),
            _ => false,
        };
        if strip {
            f[i].2 = Var::Strip;
        }
    }
    let p_gap = match g {
        Genre::Edm => 0.45,
        Genre::Trance => 0.3,
        Genre::House | Genre::DeepHouse => 0.25,
        Genre::Eurobeat => 0.25,
        Genre::Chiptune => 0.12,
        Genre::Techno => 0.2,
        Genre::Dubstep => 0.25,
        Genre::Synthwave => 0.25,
        Genre::NuDisco => 0.25,
        Genre::Psytrance => 0.2,
    };
    // ユーロビートの最後のサビの前はキメ (全休止) があるので除く
    let last_drop = f.iter().rposition(|x| x.0 == Drop);
    for i in 1..n - 1 {
        let into_peak = match g {
            Genre::Chiptune => i + 1 == last_peak,
            Genre::Eurobeat => f[i + 1].0 == Drop && Some(i + 1) != last_drop,
            _ => f[i + 1].0 == Drop,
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
pub(super) fn vary(b: &mut Builder, p: &Plan) {
    let backbeat = if family(p.genre) == Family::Euro {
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
                let tracks: &[&str] = match p.genre {
                    Genre::Chiptune => &["kick", "snare", "hat"],
                    Genre::Eurobeat => &["bass", "chords", "pad"],
                    _ => &["bass", "chords", "arp"],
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GapFill {
    /// 次のセクションのメロディの弱起 (アウフタクト) がフィルの役をする
    Pickup,
    /// スネアの 16 分 (32 分) の連打
    Snare,
    /// キックの 16 分の連打
    Kick,
    /// リバースのクラッシュ (チップはノイズのスイープ) がドロップの頭へ膨らむ
    Swell,
}

/// ギャップの長さ (拍) → フィルの長さ (拍)。1 拍のギャップは前半を残響、最後の 8 分 (時々 16 分) をフィルにする。
/// 2 拍は最後の 1 拍
pub(super) fn gap_fill_len(beats: u8, r: &mut Rng) -> f64 {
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
pub(super) fn gaps(b: &mut Builder, p: &Plan) {
    for s in &p.secs {
        let Var::Gap(beats) = s.var else { continue };
        let bar = s.end() - 1;
        if p.kime == Some(bar) {
            continue;
        }
        gap(b, p, bar, beats);
    }
}

/// `bar` 小節の最後の `beats` 拍のギャップ
fn gap(b: &mut Builder, p: &Plan, bar: u32, beats: u8) {
    use super::transition::{Fx, fx_at};
    let mut r = Rng::new(p.seed, &format!("gap{bar}"));
    let drop = bar + 1;
    let start = 4.0 - beats as f64;
    let flen = gap_fill_len(beats, &mut r);
    // 次のセクションの頭に弱起のある配置 (メロディ・その写し)。弱起の頭 (ギャップの小節の拍)
    let mut open: BTreeMap<String, f64> = BTreeMap::new();
    for t in &b.tracks {
        let pk = t
            .clips
            .iter()
            // 変わり目の FX の吸い込み (`fx_in_*`) は弱起に数えない
            .filter(|c| c.param.is_none() && c.at == Pos::bar(drop) && !c.clip.starts_with("fx_"))
            .map(|c| b.clips[&c.clip].pickup)
            .fold(0.0, f64::max);
        if pk > 0.0 {
            open.insert(t.name.clone(), 4.0 - pk);
        }
    }
    let swell = if family(p.genre) == Family::Chip {
        Fx::ChipSweep
    } else {
        Fx::RevCrash
    };
    let kind = if !open.is_empty() {
        GapFill::Pickup
    } else {
        let w: &[(GapFill, f64)] = match p.genre {
            Genre::House | Genre::DeepHouse | Genre::NuDisco => &[
                (GapFill::Snare, 0.35),
                (GapFill::Kick, 0.35),
                (GapFill::Swell, 0.3),
            ],
            Genre::Trance => &[
                (GapFill::Snare, 0.5),
                (GapFill::Kick, 0.2),
                (GapFill::Swell, 0.3),
            ],
            Genre::Edm => &[
                (GapFill::Snare, 0.4),
                (GapFill::Kick, 0.35),
                (GapFill::Swell, 0.25),
            ],
            Genre::Eurobeat => &[(GapFill::Snare, 0.7), (GapFill::Swell, 0.3)],
            // シンセウェーブ: ゲートリバーブのスネア / タムで埋める (Snare のフィル)
            Genre::Dubstep | Genre::Synthwave => &[
                (GapFill::Snare, 0.45),
                (GapFill::Kick, 0.2),
                (GapFill::Swell, 0.35),
            ],
            Genre::Techno | Genre::Psytrance => &[
                (GapFill::Kick, 0.3),
                (GapFill::Snare, 0.3),
                (GapFill::Swell, 0.4),
            ],
            Genre::Chiptune => &[
                (GapFill::Snare, 0.5),
                (GapFill::Kick, 0.3),
                (GapFill::Swell, 0.2),
            ],
        };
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
                // 吸い込みが半拍前から鳴る)。ponytail: シンセウェーブだけ (他のジャンルの譜面を変えないため)
                let len = if p.genre == Genre::Synthwave {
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
        GapFill::Snare | GapFill::Kick => {
            let (src, name) = if kind == GapFill::Kick {
                ("kick", "gap_kick")
            } else {
                ("snare", "gap_snare")
            };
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
                    b.track(name, t.inst, t.volume, t.pan, fx, def);
                }
                let text = match (kind, flen) {
                    (GapFill::Kick, 1.0) => "x:16@75 x@85 x@100 x@120",
                    (GapFill::Kick, 0.5) => "x:16@95 x@120",
                    (GapFill::Kick, _) => "x:32@100 x@120",
                    (_, 1.0) => "x:16@70 x@85 x@100 x@120",
                    (_, 0.5) => "x:16@95 x@120",
                    _ => "x:32@105 x@125",
                };
                let clip = b.notes(&format!("gap_fill_{}_{flen}", src), text);
                let (follow, octave) = b.defaults.get(src).copied().unwrap_or_default();
                b.place(
                    name,
                    Placement {
                        clip,
                        at: Pos {
                            bar,
                            beat: fill_at + 1.0,
                        },
                        loops: 1,
                        transpose: 0,
                        octave,
                        follow,
                        param: None,
                    },
                );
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
fn cut(b: &mut Builder, track: &str, from: u32, to: u32) {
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
#[cfg(test)]
pub(super) fn curve_shape(density: &[f64]) -> String {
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
