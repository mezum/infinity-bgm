//! 和声の彩り: 準備つきの転調と、借用和音・セカンダリードミナント・経過的な減七・増三和音・sus。
//!
//! コード進行は小節ごとの度数表記 (`"1"`, `"5(dom7)"`, 1 小節に複数なら空白区切り) の列で扱う。
//! 彩りは進行の素材 (サビの 8 小節・A/B メロ・ビルド) に 1 回だけ入れるので、同じ素材を使うセクションでは
//! 同じ和音になり、使い回すメロディと食い違わない。メロディはこの和音の上で作るので、強拍の
//! コードトーン判定・経過音の臨時記号もその和音 (スケール外の構成音を含む) に合わせられる。
//! 根拠と頻度は docs/harmony.md。

use super::Rng;
use crate::score::{Chord, Genre, Scale};

/// 主音から `semis` 半音上の音の度数表記。スケールに無ければ `flat` なら半音下げ (`-`)、
/// そうでなければ半音上げ (`+`) で書く
pub(super) fn degree_name(scale: Scale, semis: i32, flat: bool) -> String {
    let pc = semis.rem_euclid(12);
    let find = |d: i32| (0..7).find(|&k| (scale.semis(k) + d).rem_euclid(12) == pc);
    let (up, down) = (find(1), find(-1));
    match (find(0), up, down) {
        (Some(k), _, _) => format!("{}", k + 1),
        (None, _, Some(k)) if flat => format!("-{}", k + 1),
        (None, Some(k), _) => format!("+{}", k + 1),
        (None, None, Some(k)) => format!("-{}", k + 1),
        _ => unreachable!("7 音のスケールなら半音で必ず届く"),
    }
}

/// 根音 (主音からの半音) と品質からコードの表記を作る
fn chord(scale: Scale, root: i32, quality: &str, flat: bool) -> String {
    format!("{}({quality})", degree_name(scale, root, flat))
}

/// コードの根音 (主音からの半音、0〜11) と構成音 (根音からの半音)
fn info(scale: Scale, c: &str) -> (i32, Vec<i32>) {
    let rc = Chord::parse(c).unwrap().resolve(scale);
    (
        (scale.semis(rc.root_step) + rc.acc).rem_euclid(12),
        rc.tones[..rc.len].to_vec(),
    )
}

/// 長三和音か短三和音 (dim・sus などはセカンダリードミナントの行き先にしない)
fn is_triad(tones: &[i32]) -> bool {
    tones.len() >= 3 && (tones[1] == 3 || tones[1] == 4) && tones[2] == 7
}

// ---------------------------------------------------------------------------
// 転調
// ---------------------------------------------------------------------------

/// 転調の手法
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ModMethod {
    /// 直前の小節に新しいキーの V7 (ドミナント転調)
    Dominant,
    /// 直前の小節を新しいキーの Vsus4 → V7 (sus4 で引っ張ってから解決)
    SusDominant,
    /// 両方のキーに共通するコード (ピボット) を 2 小節前に置き、直前に新しいキーの V
    Pivot,
    /// 新しいキーの bVI → bVII → I (ゲーム音楽・ポップスの定番。ベースが全音で上行する)
    FlatSix,
    /// 新しいキーの主音へ半音で上がるベース: bVII → vii°7 → I
    Chromatic,
    /// トラックドライバー転調: 準備なしで半音 / 全音上げる (ユーロビートではキメの小節が新しいキーの V)
    TruckDriver,
}

impl ModMethod {
    pub(crate) fn label(self) -> &'static str {
        match self {
            ModMethod::Dominant => "dominant",
            ModMethod::SusDominant => "sus4-dominant",
            ModMethod::Pivot => "pivot",
            ModMethod::FlatSix => "bVI-bVII",
            ModMethod::Chromatic => "chromatic",
            ModMethod::TruckDriver => "truck driver",
        }
    }
}

/// 転調の手法を選ぶ。ユーロビートはキメの小節 (全休止) に準備のコードを置くので、ピボットは使わない
pub(super) fn pick_method(rng: &mut Rng, g: Genre) -> ModMethod {
    use ModMethod::*;
    *rng.weighted(match g {
        Genre::Eurobeat => &[(TruckDriver, 0.45), (SusDominant, 0.35), (Dominant, 0.2)][..],
        Genre::Chiptune => &[
            (FlatSix, 0.35),
            (Dominant, 0.25),
            (Pivot, 0.2),
            (Chromatic, 0.2),
        ],
        _ => &[
            (Dominant, 0.25),
            (SusDominant, 0.25),
            (Pivot, 0.25),
            (Chromatic, 0.15),
            (TruckDriver, 0.1),
        ],
    })
}

/// 旧キーにも新しいキーにも三和音として含まれるコード (ピボット)。新しいキーで ii か IV
/// (ドミナントの前の和音) になるものを優先する。旧キーの度数表記で返す
fn pivot(scale: Scale, semis: i32) -> Option<String> {
    let triad = |k: i32| {
        let r = scale.semis(k);
        (
            r.rem_euclid(12),
            [scale.semis(k + 2) - r, scale.semis(k + 4) - r],
        )
    };
    let mut best: Option<(i32, String)> = None;
    for k in 1..7 {
        let (r, q) = triad(k);
        if q[1] != 7 {
            continue; // 減三和音は避ける
        }
        for j in 0..7 {
            let (r2, q2) = triad(j);
            if (r2 + semis).rem_euclid(12) == r && q2 == q {
                let score = match j {
                    1 | 3 => 2, // 新しいキーの ii / IV
                    5 => 1,
                    _ => 0,
                };
                if best.as_ref().is_none_or(|b| score > b.0) {
                    best = Some((score, format!("{}", k + 1)));
                }
            }
        }
    }
    best.map(|b| b.1)
}

/// 転調の準備のコードを、転調するセクションの直前の小節 (`bars[last]`) とその前 (`bars[last - 1]`) に書く
/// (どちらも旧キーの度数で書く)。ピボットが見つからなければドミナント転調にする。実際に使った手法を返す
pub(super) fn prepare(
    bars: &mut [String],
    last: usize,
    scale: Scale,
    semis: i32,
    method: ModMethod,
    kime: bool,
) -> ModMethod {
    let five = 7 + semis;
    let minor = scale.semis(2) == 3;
    let v = if minor || kime { "maj" } else { "dom7" };
    match method {
        ModMethod::Dominant => bars[last] = chord(scale, five, "dom7", false),
        ModMethod::SusDominant => {
            bars[last] = format!(
                "{} {}",
                chord(scale, five, "sus4", false),
                chord(scale, five, "dom7", false)
            )
        }
        ModMethod::Pivot => match pivot(scale, semis) {
            Some(p) if last > 0 => {
                bars[last - 1] = p;
                bars[last] = chord(scale, five, v, false);
            }
            _ => return prepare(bars, last, scale, semis, ModMethod::Dominant, kime),
        },
        ModMethod::FlatSix => {
            bars[last] = format!(
                "{} {}",
                chord(scale, semis + 8, "maj", true),
                chord(scale, semis + 10, "maj", true)
            )
        }
        ModMethod::Chromatic => {
            bars[last] = format!(
                "{} {}",
                chord(scale, semis + 10, "maj", true),
                chord(scale, semis + 11, "dim7", false)
            )
        }
        ModMethod::TruckDriver => {
            if kime {
                bars[last] = chord(scale, five, "maj", false);
            }
        }
    }
    method
}

// ---------------------------------------------------------------------------
// 借用和音・変化和音
// ---------------------------------------------------------------------------

/// 彩りの種類 (集計とテスト用の名前)
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const COLORS: &[&str] = &[
    "secondary dominant",
    "relative tonicization",
    "passing dim7",
    "borrowed iv",
    "borrowed bVI-bVII",
    "dorian IV",
    "sus4 resolve",
    "sus2 float",
    "aug cliche",
    "V+",
];

/// 彩りを 1 つ入れる。`at` 小節目の和音を変える (小節の後半に入れるものは前半に元の和音を残す)。
/// 入れられなければ None
fn apply(bars: &mut [String], at: usize, kind: &'static str, scale: Scale) -> Option<&'static str> {
    let minor = scale.semis(2) == 3;
    let single = |b: &str| !b.contains(' ');
    let cur = bars[at].clone();
    let next = bars.get(at + 1).cloned();
    match kind {
        // 次の小節の和音 X へ向かう V7/X を小節の後半に (平行調の主和音へ向かうものは一時転調として数える)
        "secondary dominant" | "passing dim7" => {
            let next = next?;
            let first = next.split_whitespace().next()?;
            if !single(&cur) {
                return None;
            }
            let (r, tones) = info(scale, first);
            let (r0, _) = info(scale, &cur);
            if r == 0 || !is_triad(&tones) {
                return None;
            }
            let (root, q) = if kind == "passing dim7" {
                (r + 11, "dim7")
            } else {
                (r + 7, "dom7")
            };
            if root.rem_euclid(12) == r0 {
                return None;
            }
            bars[at] = format!("{cur} {}", chord(scale, root, q, false));
            let relative = if minor { 3 } else { 9 };
            Some(if kind == "secondary dominant" && r == relative {
                "relative tonicization"
            } else {
                kind
            })
        }
        // 長調の IV → iv (同主調から借りる)
        "borrowed iv" if !minor && cur == "4" => {
            bars[at] = "4 4(min)".into();
            Some(kind)
        }
        // 長調で主和音の前を bVI → bVII にする
        "borrowed bVI-bVII" if !minor && next.as_deref() == Some("1") && single(&cur) => {
            bars[at] = "-6(maj) -7(maj)".into();
            Some(kind)
        }
        // 短調の iv → IV (ドリア)
        "dorian IV" if minor && (cur == "4" || cur == "4(7)") => {
            bars[at] = "4(maj)".into();
            Some(kind)
        }
        // V を sus4 で始めて解決する
        "sus4 resolve" if single(&cur) && info(scale, &cur).0 == 7 => {
            bars[at] = format!("5(sus4) {cur}");
            Some(kind)
        }
        // ダイアトニックの三和音を解決しない sus2 にして浮遊感を出す (トランス / EDM)
        "sus2 float" if single(&cur) && !cur.contains('(') && !cur.starts_with(['+', '-']) => {
            bars[at] = format!("{cur}(sus2)");
            Some(kind)
        }
        // クリシェ: I → I+ → I6 (長調で主和音が 2 小節続くところ)
        // (次が主和音でなければ I → I+ で次の和音 (vi・IV) へ半音で上がる)
        "aug cliche" if !minor && cur == "1" => {
            bars[at] = "1 1(aug)".into();
            if next.as_deref() == Some("1") {
                bars[at + 1] = "1(6)".into();
            }
            Some(kind)
        }
        // 主和音の前の V を後半だけ増三和音に
        "V+" if !minor
            && single(&cur)
            && info(scale, &cur).0 == 7
            && next.as_deref() == Some("1") =>
        {
            bars[at] = format!("{cur} 5(aug)");
            Some(kind)
        }
        _ => None,
    }
}

/// 進行の素材 (8 小節か 4 小節) に彩りを最大 `n` 個入れる。置き場所はフレーズの途中と問いの終わり
/// (8 小節なら 2・3・6・7 小節目)。答えの最後 (主和音の終止) と頭は変えない。入れた種類を返す
pub(super) fn colorize(
    rng: &mut Rng,
    g: Genre,
    scale: Scale,
    bars: &mut [String],
    n: usize,
) -> Vec<&'static str> {
    let weights: &[(&str, f64)] = match g {
        Genre::House => &[
            ("secondary dominant", 0.35),
            ("passing dim7", 0.25),
            ("borrowed iv", 0.2),
            ("dorian IV", 0.2),
            ("sus4 resolve", 0.1),
        ],
        Genre::Trance => &[
            ("sus2 float", 0.3),
            ("sus4 resolve", 0.3),
            ("borrowed bVI-bVII", 0.15),
            ("secondary dominant", 0.15),
            ("dorian IV", 0.1),
        ],
        Genre::Edm => &[
            ("sus4 resolve", 0.3),
            ("sus2 float", 0.25),
            ("borrowed iv", 0.15),
            ("borrowed bVI-bVII", 0.15),
            ("secondary dominant", 0.15),
        ],
        Genre::Eurobeat => &[
            ("secondary dominant", 0.4),
            ("passing dim7", 0.25),
            ("sus4 resolve", 0.2),
            ("V+", 0.15),
        ],
        Genre::Chiptune => &[
            ("borrowed bVI-bVII", 0.25),
            ("secondary dominant", 0.25),
            ("aug cliche", 0.2),
            ("passing dim7", 0.15),
            ("V+", 0.15),
        ],
    };
    let spots: Vec<usize> = if bars.len() >= 8 {
        vec![1, 2, 5, 6]
    } else {
        (1..bars.len().saturating_sub(1)).collect()
    };
    let mut used = vec![];
    let mut done: Vec<usize> = vec![];
    for _ in 0..n * 6 {
        if used.len() >= n {
            break;
        }
        let at = *rng.pick(&spots);
        if done.iter().any(|&d| d.abs_diff(at) <= 1) {
            continue;
        }
        let kind = *rng.weighted(weights);
        if let Some(k) = apply(bars, at, kind, scale) {
            used.push(k);
            done.push(at);
        }
    }
    used
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        // A マイナー: E (7) = 5、F# (9) = +6、Bb (1) = -2 (flat) / +1
        assert_eq!(degree_name(Scale::Minor, 7, false), "5");
        assert_eq!(degree_name(Scale::Minor, 9, false), "+6");
        assert_eq!(degree_name(Scale::Minor, 1, true), "-2");
        // C メジャー → D メジャー (+2) のピボット: Em (iii) = D の ii か G (V) = D の IV
        let p = pivot(Scale::Major, 2).unwrap();
        assert!(p == "3" || p == "5", "{p}");
        // 半音上 (+1) は共通の三和音がほぼ無い
        let mut v: Vec<String> = ["1", "4", "5", "1"].map(String::from).to_vec();
        let m = prepare(&mut v, 3, Scale::Major, 1, ModMethod::Pivot, false);
        assert!(m == ModMethod::Dominant || m == ModMethod::Pivot);
        // C → D (+2) の bVI-bVII: Bb と C
        let mut v: Vec<String> = ["1", "4", "5", "1"].map(String::from).to_vec();
        prepare(&mut v, 3, Scale::Major, 2, ModMethod::FlatSix, false);
        assert_eq!(v[3], "-7(maj) 1(maj)");
    }
}
