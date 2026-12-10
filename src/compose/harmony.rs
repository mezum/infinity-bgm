//! 和声の彩り: 準備つきの転調と、借用和音・セカンダリードミナント・経過的な減七・増三和音・sus。
//!
//! コード進行は小節ごとの度数表記 (`"1"`, `"5(dom7)"`, 1 小節に複数なら空白区切り) の列で扱う。
//! 彩りは進行の素材 (サビの 8 小節・A/B メロ・ビルド) に 1 回だけ入れるので、同じ素材を使うセクションでは
//! 同じ和音になり、使い回すメロディと食い違わない。メロディはこの和音の上で作るので、強拍の
//! コードトーン判定・経過音の臨時記号もその和音 (スケール外の構成音を含む) に合わせられる。
//! 根拠と頻度は docs/harmony.md。

use super::Rng;
use crate::score::{Chord, Genre, Scale};

/// 主音から `semis` 半音上の音の度数表記。スケールに無ければ `flat` なら半音下げ (`b`)、
/// そうでなければ半音上げ (`#`) で書く
pub(super) fn degree_name(scale: Scale, semis: i32, flat: bool) -> String {
    let pc = semis.rem_euclid(12);
    let find = |d: i32| (0..7).find(|&k| (scale.semis(k) + d).rem_euclid(12) == pc);
    let (up, down) = (find(1), find(-1));
    match (find(0), up, down) {
        (Some(k), _, _) => format!("{}", k + 1),
        (None, _, Some(k)) if flat => format!("{}b", k + 1),
        (None, Some(k), _) => format!("{}#", k + 1),
        (None, None, Some(k)) => format!("{}b", k + 1),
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

/// 減三和音を含むコード (dim / dim7 / m7b5。スケールの上で減三和音になる度数も)
pub(super) fn is_dim(scale: Scale, c: &str) -> bool {
    c.split_whitespace().any(|c| {
        let t = info(scale, c).1;
        t.contains(&3) && t.contains(&6)
    })
}

/// 進行の素材から、スケールの上で減三和音になる度数 (長調の vii・短調の ii・ドリアの vi・ミクソリディアの iii) を
/// 3 度下の和音 (構成音を 2 つ共有する: vii° → V、ドリアの vi° → IV など) に置き換える。減和音は場所の規則
/// (`place_colors`) で入れる経過和音だけにする (docs/harmony.md 8 章)
pub(super) fn no_dim(scale: Scale, bars: &mut [String]) {
    for bar in bars.iter_mut() {
        let v: Vec<String> = bar
            .split_whitespace()
            .map(|c| {
                if !is_dim(scale, c) {
                    return c.to_string();
                }
                let digits: String = c.chars().take_while(|ch| ch.is_ascii_digit()).collect();
                let d: i32 = digits.parse().unwrap();
                let rest = &c[digits.len()..];
                let q = if rest == "(7)" { "(7)" } else { "" };
                format!("{}{q}", (d - 3).rem_euclid(7) + 1)
            })
            .collect();
        *bar = v.join(" ");
    }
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
            // 転調先の最初のコード (新しいキーの度数で書いてある) の根音へ、全音 → 半音で上がる
            let t = bars
                .get(last + 1)
                .and_then(|b| b.split_whitespace().next())
                .map_or(0, |c| info(scale, c).0)
                + semis;
            bars[last] = format!(
                "{} {}",
                chord(scale, t - 2, "maj", true),
                chord(scale, t - 1, "dim7", false)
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

/// 転調の予兆 (docs/harmony.md 7 章)。`span` は first..last。準備のコード (`bars[last]`、`prepare` の後に呼ぶ) の前の小節 (`first` 以降) に、
/// 新しいキーへ近づいていく和音を置く。転調の 2〜3 小節前から始まり、転調に近づくほど新しいキーの色が濃くなる:
/// - dominant pedal: 新しいキーの V を根音にした 7sus4 (旧キーと共通の音が多い) を 1 小節置き、準備の小節で V へ
/// - ii-V: 新しいキーの (vi →) ii–V7 を置き、準備の小節の V へ繋ぐ (ii–V の連鎖)
/// - rising sus: 準備の小節の最初のコードへ、半音ずつ上がる sus4 → 長三和音の組を並べる (ベースが半音で上行する)
/// - hint: 転調の 4〜7 小節前の小節の後半に、新しいキーの主和音を一瞬だけ置く (先取りの一時転調)
///
/// 手法はジャンルと種で選ぶ。トラックドライバー (準備なし) では和音の予兆は hint だけにする。使った手法の名前を返す
pub(super) fn foreshadow(
    rng: &mut Rng,
    g: Genre,
    scale: Scale,
    semis: i32,
    bars: &mut [String],
    span: std::ops::Range<usize>,
    method: ModMethod,
) -> Vec<&'static str> {
    let (first, last) = (span.start, span.end);
    let minor = scale.semis(2) == 3;
    let tonic_q = if minor { "min" } else { "maj" };
    let five = 7 + semis;
    let mut used = vec![];
    let free = |i: usize| i >= first && i < last;
    let main = match method {
        ModMethod::TruckDriver => None,
        // 準備の小節が V で始まらない手法 (bVI / bVII) には V のペダルは合わない
        // 半音で上がる sus (rising sus) は奇抜に聞こえやすいので控えめに (docs/harmony.md 8 章)
        ModMethod::FlatSix | ModMethod::Chromatic => Some(*rng.weighted(match g {
            Genre::Chiptune => &[("rising sus", 0.25), ("ii-V", 0.75)][..],
            _ => &[("rising sus", 0.3), ("ii-V", 0.7)],
        })),
        _ => Some(*rng.weighted(match g {
            Genre::Eurobeat => &[("ii-V", 0.5), ("dominant pedal", 0.3), ("rising sus", 0.2)][..],
            Genre::Chiptune => &[
                ("rising sus", 0.25),
                ("ii-V", 0.45),
                ("dominant pedal", 0.3),
            ],
            _ => &[
                ("dominant pedal", 0.45),
                ("rising sus", 0.15),
                ("ii-V", 0.4),
            ],
        })),
    };
    // 予兆の長さ (準備の小節の前に何小節使うか): ii-V は 1〜2 小節、sus を使うもの (dominant pedal・rising sus) は
    // 1 小節 (準備の sus4 → V7 と合わせても sus が続くのは 2 小節まで)
    let k = (1 + rng.range(0, 1) as usize).min(last.saturating_sub(first));
    let k = if main == Some("ii-V") { k } else { k.min(1) };
    // 1 小節の rising sus に新しいキーにしか無い音が無ければ予兆にならないので ii-V にする
    let in_key =
        |pc: i32, tonic: i32| (0..7).any(|d| (scale.semis(d) + tonic - pc).rem_euclid(12) == 0);
    let new_tone = |c: &str| {
        let (r, t) = info(scale, c);
        t.iter().any(|&x| !in_key(r + x, 0) && in_key(r + x, semis))
    };
    let main = match main {
        Some("rising sus") => {
            let target = info(scale, bars[last].split_whitespace().next().unwrap()).0;
            let c = chord(scale, target - 1, "maj", true);
            let s = format!("{}(sus4)", degree_name(scale, target - 1, true));
            if !new_tone(&c) && !new_tone(&s) {
                Some("ii-V")
            } else {
                main
            }
        }
        m => m,
    };
    match main {
        Some("dominant pedal") if k > 0 => {
            // 準備の小節 (V) の前に 7sus4 を 1 小節
            bars[last - 1] = chord(scale, five, "7sus4", false);
            used.push("dominant pedal");
        }
        Some("ii-V") if k > 0 => {
            // 準備の小節の前に新しいキーの ii (ピボットで既に置いてあればその前に vi)
            // ii の小節の後半に新しいキーの V7 (ii–V を 1 小節に入れ、準備の小節の V へ続ける)。
            // 短調の ii は減三和音なので iv にする (iv–V7)
            let ii = format!(
                "{} {}",
                if minor {
                    chord(scale, semis + 5, "min", false)
                } else {
                    chord(scale, semis + 2, "min", false)
                },
                chord(scale, five, "dom7", false)
            );
            let vi = if minor {
                chord(scale, semis + 8, "maj", true)
            } else {
                chord(scale, semis + 9, "min", true)
            };
            let v7 = chord(scale, five, "dom7", false);
            // ピボット (新しいキーの ii / IV) が置いてあれば、その小節の後半を V7 にする
            let at = if method == ModMethod::Pivot && free(last - 1) {
                bars[last - 1] = format!("{} {v7}", bars[last - 1]);
                last - 1
            } else {
                bars[last - 1] = ii;
                last - 1
            };
            if k > 1 && at >= 1 && free(at - 1) {
                bars[at - 1] = vi;
            }
            used.push("ii-V");
        }
        Some("rising sus") if k > 0 => {
            let target = info(scale, bars[last].split_whitespace().next().unwrap()).0;
            for j in 1..=k {
                let r = target - j as i32;
                let c = chord(scale, r, "maj", true);
                let d = degree_name(scale, r, true);
                bars[last - j] = format!("{d}(sus4) {c}");
            }
            used.push("rising sus");
        }
        _ => {}
    }
    // 先取りの一時転調: 転調の 4〜7 小節前の 1 つの和音の小節の後半に、新しいキーの主和音
    // トラックドライバー (和音の準備なし) では予兆がこれだけになるので必ず入れる
    let p_hint = if main.is_none() { 1.0 } else { 0.25 };
    if rng.chance(p_hint) {
        let lo = first.max(last.saturating_sub(6));
        let hi = last.saturating_sub(k + 2);
        let cand: Vec<usize> = (lo..=hi)
            .filter(|&i| i >= first && !bars[i].contains(' '))
            .collect();
        if !cand.is_empty() {
            let i = *rng.pick(&cand);
            let t = chord(scale, semis, tonic_q, true);
            if info(scale, &bars[i]).0 != semis.rem_euclid(12) {
                bars[i] = format!("{} {t}", bars[i]);
                used.push("hint");
            }
        }
    }
    used
}

/// 1 小節のコード (度数表記、空白区切りで複数可) の構成音のピッチクラス (ビットマスク)。`tonic` は主音
pub(super) fn bar_mask(scale: Scale, tonic: i32, bar: &str) -> u16 {
    bar.split_whitespace().fold(0, |m, c| {
        let (r, tones) = info(scale, c);
        tones
            .iter()
            .fold(m, |m, &x| m | 1 << (tonic + r + x).rem_euclid(12))
    })
}

/// 前の曲と重ねるイントロのコード: 小節ごとに、前の曲の最後の 16 小節のうち重なる 2 小節 (ロングミックス 16 小節では
/// アウトロの前の 8 小節、フィルタースイープ・8 小節のミックスではアウトロ) と半音でぶつかる組が最も少ないダイアトニックの
/// 三和音を選ぶ (同じなら元のコード、主和音、平行調の主和音の順)。`tonic` は重ねる間の主音 (音程のずれを含む)
pub(super) fn fit_intro(scale: Scale, tonic: i32, bars: &mut [String], prev: &[u16]) {
    let minor = scale.semis(2) == 3;
    let mask = |c: &str| -> u16 {
        c.split_whitespace().fold(0, |m, c| {
            let (r, tones) = info(scale, c);
            tones
                .iter()
                .fold(m, |m, &x| m | 1 << (tonic + r + x).rem_euclid(12))
        })
    };
    let order: &[&str] = if minor {
        &["1", "3", "6", "4", "7", "5"]
    } else {
        &["1", "6", "4", "5", "2", "3"]
    };
    for (i, bar) in bars.iter_mut().enumerate() {
        let (pre, out) = (prev[i % 8], prev[8 + i % 8]);
        let cost = |c: &str| {
            let m = mask(c);
            crate::compose::rubs(m, pre) + crate::compose::rubs(m, out)
        };
        let orig = bar.clone();
        let best = std::iter::once(orig.as_str())
            .chain(order.iter().copied())
            .filter(|c| !is_dim(scale, c))
            .min_by_key(|c| cost(c))
            .unwrap()
            .to_string();
        *bar = best;
    }
}

// ---------------------------------------------------------------------------
// 借用和音・変化和音
// ---------------------------------------------------------------------------

/// 彩りの種類 (集計とテスト用の名前)
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const COLORS: &[&str] = &[
    "secondary dominant",
    "relative tonicization",
    "borrowed iv",
    "borrowed bVI-bVII",
    "dorian IV",
    "aug cliche",
    "V+",
    // 場所で決める sus / dim (place_colors。頂点の sus は作曲後に入れるので plan には出ない)
    "pre-climax sus4",
    "pre-climax dim7",
    "post-drop sus2",
    "link dim7",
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
        "secondary dominant" => {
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
            let (root, q) = (r + 7, "dom7");
            if root.rem_euclid(12) == r0 {
                return None;
            }
            bars[at] = format!("{cur} {}", chord(scale, root, q, false));
            let relative = if minor { 3 } else { 9 };
            Some(if r == relative {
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
            bars[at] = "6b(maj) 7b(maj)".into();
            Some(kind)
        }
        // 短調の iv → IV (ドリア)
        "dorian IV" if minor && (cur == "4" || cur == "4(7)") => {
            bars[at] = "4(maj)".into();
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
    // sus2 / sus4 / 経過的な減七は、ここ (テンプレートの途中) には入れず、場所の規則 (place_colors と
    // クライマックスの sus) で入れる (docs/harmony.md 6 章)
    let weights: &[(&str, f64)] = match g {
        Genre::House => &[
            ("secondary dominant", 0.45),
            ("borrowed iv", 0.25),
            ("dorian IV", 0.3),
        ],
        Genre::Trance => &[
            ("borrowed bVI-bVII", 0.3),
            ("secondary dominant", 0.4),
            ("dorian IV", 0.3),
        ],
        Genre::Edm => &[
            ("borrowed iv", 0.3),
            ("borrowed bVI-bVII", 0.3),
            ("secondary dominant", 0.4),
        ],
        Genre::Eurobeat => &[("secondary dominant", 0.7), ("V+", 0.3)],
        Genre::Chiptune => &[
            ("borrowed bVI-bVII", 0.3),
            ("secondary dominant", 0.3),
            ("aug cliche", 0.2),
            ("V+", 0.2),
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

/// コードの表記から品質を除いた度数の部分 (`"7b(maj)"` → `"7b"`)。品質が無いか maj / min のときだけ
fn plain(c: &str) -> Option<&str> {
    if c.contains(' ') {
        return None;
    }
    match c.split_once('(') {
        None => Some(c),
        Some((d, "maj)" | "min)")) => Some(d),
        _ => None,
    }
}

/// 曲ごとの経過的な減七の数の上限を決める。半分以上の曲は 0 (docs/harmony.md 8 章)
pub(super) fn dim_budget(rng: &mut Rng, g: Genre) -> usize {
    let p = match g {
        Genre::House => 0.3,
        Genre::Trance => 0.15,
        Genre::Edm => 0.2,
        Genre::Eurobeat => 0.45,
        Genre::Chiptune => 0.3,
    };
    if rng.chance(p) { 1 + rng.below(2) } else { 0 }
}

/// 曲ごとの sus の数の上限 (盛り上げる直前・ドロップの直後・頂点で使う。転調の予兆の sus は別)。
/// 2 割強の曲は 0
pub(super) fn sus_budget(rng: &mut Rng, g: Genre) -> usize {
    let p = match g {
        Genre::Trance | Genre::Edm => 0.85,
        _ => 0.7,
    };
    if rng.chance(p) { 1 + rng.below(3) } else { 0 }
}

/// セクションの区切りの情報 (place_colors 用)
pub(super) struct Span {
    /// 先頭の小節番号 (0 始まり) と小節数
    pub at: usize,
    pub len: usize,
    /// 次のセクションがサビ相当か / 前のセクションがサビ相当で、このセクションはサビ相当でないか
    pub next_drop: bool,
    pub after_drop: bool,
}

/// 場所で決める sus / dim (docs/harmony.md 6 章・8 章)。先頭 (イントロ) と最後 (アウトロ) は除く。
/// `skip` は転調の準備に使う小節。sus は `sus_left`、減七は `dims_left` の数まで:
/// - 盛り上げる直前 (サビ相当の直前の小節): V なら Vsus4 → V、ダンス系 (trance / EDM) はどのコードでも sus4 → 解決。
///   sus を使わない曲では、サビの最初のコードへ半音で迫る経過的な減七を小節の後半に
/// - ドロップの直後 (次のセクションの 1 小節目): 前半を sus2 にして後半で解決する (盛り上がりの後の一息)
/// - それ以外のセクションの末尾: 次のセクションの最初のコードへ半音で繋ぐ減七 (小節の後半) だけ
///
/// 減七はどれも 4 小節ブロックの最後の小節の後半 2 拍にあり、次のコードの根音の半音下になる。入れた種類を返す
#[allow(clippy::too_many_arguments)]
pub(super) fn place_colors(
    rng: &mut Rng,
    g: Genre,
    scale: Scale,
    bars: &mut [String],
    secs: &[Span],
    skip: Option<usize>,
    sus_left: &mut usize,
    dims_left: &mut usize,
) -> Vec<&'static str> {
    let dance = matches!(g, Genre::Trance | Genre::Edm);
    let mut used = vec![];
    let n = secs.len();
    for sp in secs.iter().take(n.saturating_sub(1)).skip(1) {
        let (at, len, next_drop) = (sp.at, sp.len, sp.next_drop);
        // ドロップの直後: 1 小節目の前半を sus2 (盛り上がりの後の浮遊)、後半で解決
        if sp.after_drop
            && *sus_left > 0
            && Some(at) != skip
            && let Some(d) = plain(&bars[at]).map(str::to_string)
            && rng.chance(0.5)
        {
            bars[at] = format!("{d}(sus2) {}", bars[at]);
            *sus_left -= 1;
            used.push("post-drop sus2");
        }
        let last = at + len - 1;
        if Some(last) == skip || last + 1 >= bars.len() {
            continue;
        }
        let cur = bars[last].clone();
        let single = !cur.contains(' ');
        let root = info(scale, cur.split_whitespace().next().unwrap()).0;
        let next = bars[last + 1]
            .split_whitespace()
            .next()
            .unwrap()
            .to_string();
        let (nr, _) = info(scale, &next);
        // 次のコードへ半音下から迫る減七 (小節の後半)
        let dim = |bars: &mut [String]| -> bool {
            let r = (nr + 11).rem_euclid(12);
            if !single || r == root {
                return false;
            }
            bars[last] = format!("{cur} {}", chord(scale, r, "dim7", false));
            true
        };
        if next_drop {
            if !rng.chance(0.7) {
                continue;
            }
            let sus = *sus_left > 0;
            if sus && single && root == 7 {
                bars[last] = format!("5(sus4) {cur}");
                used.push("pre-climax sus4");
                *sus_left -= 1;
            } else if let Some(d) = plain(&cur).filter(|_| dance && sus) {
                bars[last] = format!("{d}(sus4) {cur}");
                used.push("pre-climax sus4");
                *sus_left -= 1;
            } else if *dims_left > 0 && dim(bars) {
                used.push("pre-climax dim7");
                *dims_left -= 1;
            }
        } else if *dims_left > 0 && nr != root && rng.chance(0.5) && dim(bars) {
            used.push("link dim7");
            *dims_left -= 1;
        }
    }
    used
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        // A マイナー: E (7) = 5、F# (9) = 6#、Bb (1) = 2b (flat) / 1#
        assert_eq!(degree_name(Scale::Minor, 7, false), "5");
        assert_eq!(degree_name(Scale::Minor, 9, false), "6#");
        assert_eq!(degree_name(Scale::Minor, 1, true), "2b");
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
        assert_eq!(v[3], "7b(maj) 1(maj)");
    }
}
