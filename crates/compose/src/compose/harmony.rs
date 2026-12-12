//! 和声の彩り: 準備つきの転調と、借用和音・セカンダリードミナント・経過的な減七・増三和音・sus。
//!
//! コード進行は小節ごとの度数表記 (`"1"`, `"5(dom7)"`, 1 小節に複数なら空白区切り) の列で扱う。
//! 彩りは進行の素材 (サビの 8 小節・A/B メロ・ビルド) に 1 回だけ入れるので、同じ素材を使うセクションでは
//! 同じ和音になり、使い回すメロディと食い違わない。メロディはこの和音の上で作るので、強拍の
//! コードトーン判定・経過音の臨時記号もその和音 (スケール外の構成音を含む) に合わせられる。
//! 根拠と頻度は docs/harmony.md。

use super::{Family, Rng, family};
use crate::Genre;
use crate::score::{Chord, Scale};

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

/// 転調の型 (docs/modulation.md)。どれも長調 / 短調 (スケール) は変えず、主音だけを動かす
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ModKind {
    /// 上げて最後まで (最後のサビ・ドロップ・主題 A の再現。半音 / 全音 / 短 3 度上)
    Lift,
    /// 一時転調: 1 つのセクション (ブレイク・C メロ・落ちサビ・主題 B) だけ別のキーへ行く
    Away,
    /// 一時転調から元のキーへ戻る (次のセクションの頭)
    Home,
}

impl ModKind {
    pub(crate) fn label(self) -> &'static str {
        match self {
            ModKind::Lift => "lift",
            ModKind::Away => "away",
            ModKind::Home => "home",
        }
    }
}

/// 1 回の転調 (セクションの頭)
#[derive(Clone, Debug)]
pub(crate) struct Mod {
    /// 転調する小節 (1 始まり。セクションの頭)
    pub bar: u32,
    /// 直前のキーからの半音 (下がるなら負)
    pub semis: i32,
    pub kind: ModKind,
    /// 準備のコードの手法
    pub method: ModMethod,
    /// 予兆の手法 (docs/harmony.md 7 章) と、和音の予兆が始まる小節
    pub fore: Vec<&'static str>,
    pub fore_from: Option<u32>,
}

impl Mod {
    /// セクションの名前に書く表記。上げて最後までは従来どおり `key +2: …`、一時転調は `key -3 away: …` / `key +3 home: …`
    pub(crate) fn label(&self) -> String {
        let kind = match self.kind {
            ModKind::Lift => String::new(),
            k => format!(" {}", k.label()),
        };
        format!(
            "key {:+}{kind}: {}; foreshadow: {}",
            self.semis,
            self.method.label(),
            self.fore.join(" + ")
        )
    }
}

/// 一時転調の行き先 (主音からの半音) の重み。`part` は行き先のセクション、`last` はその次が最後の上げる転調か
/// (落ちサビで下げて大サビで上げる)。どれも同じスケールのまま主音だけを動かす (docs/modulation.md 3 章)
pub(super) fn away_offsets(g: Genre, part: super::Part, last: bool) -> &'static [(i32, f64)] {
    use super::Part::*;
    match (g, part) {
        // 落ちサビ → 大サビ: 落ちサビだけ下げ、大サビで上げる
        (_, Quiet) if last => &[(-2, 0.5), (-1, 0.2), (-3, 0.3)],
        // 主題 B を下属調 (4 度上) へ (ゲーム音楽・クラシックの定番)、または短 3 度
        (Genre::Chiptune, _) => &[(5, 0.5), (3, 0.25), (-3, 0.25)],
        // C メロ: 短 3 度上下 (アニソンの PR / RP)・下属調
        (_, Bridge) => &[(3, 0.4), (-3, 0.3), (5, 0.3)],
        // ブレイクダウン: 短 3 度上下・全音下・下属調
        _ => &[(-3, 0.35), (3, 0.25), (-2, 0.25), (5, 0.15)],
    }
}

/// 一時転調 (行き・戻り) の準備の手法。準備なし (トラックドライバー) は使わない (行って戻るので、どちらも和音で導く)。
/// チップチューンは上げる転調と同じく sus4 を使わない (Pulse2 のハモリ (3 度下) が sus の構成音のスケール外の音を写して
/// ぶつかる)
pub(super) fn pick_away_method(rng: &mut Rng, g: Genre) -> ModMethod {
    use ModMethod::*;
    *rng.weighted(match g {
        Genre::Chiptune => &[(Dominant, 0.45), (Pivot, 0.4), (Chromatic, 0.15)][..],
        _ => &[
            (Dominant, 0.35),
            (SusDominant, 0.25),
            (Pivot, 0.3),
            (Chromatic, 0.1),
        ],
    })
}

/// 転調の手法を選ぶ。ユーロビートはキメの小節 (全休止) に準備のコードを置くので、ピボットは使わない
pub(super) fn pick_method(rng: &mut Rng, g: Genre) -> ModMethod {
    use ModMethod::*;
    *rng.weighted(match g {
        Genre::Eurobeat => &[(TruckDriver, 0.45), (SusDominant, 0.2), (Dominant, 0.35)][..],
        Genre::Chiptune => &[
            (FlatSix, 0.4),
            (Dominant, 0.3),
            (Pivot, 0.2),
            (Chromatic, 0.1),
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
/// - dominant pedal: 新しいキーの V7 を 1 小節置き、準備の小節の V7 へ延ばす (10 章で 7sus4 をやめた)
/// - ii-V: 新しいキーの (vi →) ii–V7 を置き、準備の小節の V へ繋ぐ (ii–V の連鎖)
/// - rising: 準備の小節の最初のコードへ、半音ずつ上がる長三和音を並べる (ベースが半音で上行する。10 章で sus4 をやめた)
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
        // 半音で上がる和音 (rising) は奇抜に聞こえやすいので控えめに (docs/harmony.md 8 章)
        ModMethod::FlatSix | ModMethod::Chromatic => Some(*rng.weighted(match g {
            Genre::Chiptune => &[("rising", 0.25), ("ii-V", 0.75)][..],
            _ => &[("rising", 0.3), ("ii-V", 0.7)],
        })),
        // 準備が sus4 → V7 の手法では、その前に 7sus4 (dominant pedal) を置くと sus が続いて解決しないまま並ぶので使わない
        ModMethod::SusDominant => Some(*rng.weighted(match g {
            Genre::Chiptune => &[("rising", 0.25), ("ii-V", 0.75)][..],
            _ => &[("rising", 0.15), ("ii-V", 0.85)],
        })),
        _ => Some(*rng.weighted(match g {
            Genre::Eurobeat => &[("ii-V", 0.5), ("dominant pedal", 0.3), ("rising", 0.2)][..],
            Genre::Chiptune => &[("rising", 0.25), ("ii-V", 0.45), ("dominant pedal", 0.3)],
            _ => &[("dominant pedal", 0.45), ("rising", 0.15), ("ii-V", 0.4)],
        })),
    };
    // 予兆の長さ (準備の小節の前に何小節使うか): ii-V は 1〜2 小節、dominant pedal・rising は 1 小節
    let k = (1 + rng.range(0, 1) as usize).min(last.saturating_sub(first));
    let k = if main == Some("ii-V") { k } else { k.min(1) };
    // 1 小節の rising に新しいキーにしか無い音が無ければ予兆にならないので ii-V にする
    let in_key =
        |pc: i32, tonic: i32| (0..7).any(|d| (scale.semis(d) + tonic - pc).rem_euclid(12) == 0);
    let new_tone = |c: &str| {
        let (r, t) = info(scale, c);
        t.iter().any(|&x| !in_key(r + x, 0) && in_key(r + x, semis))
    };
    let main = match main {
        Some("rising") => {
            let target = info(scale, bars[last].split_whitespace().next().unwrap()).0;
            let c = chord(scale, target - 1, "maj", true);
            if !new_tone(&c) { Some("ii-V") } else { main }
        }
        m => m,
    };
    match main {
        Some("dominant pedal") if k > 0 => {
            // 準備の小節 (V7) の前に新しいキーの V7 を 1 小節 (V7 を 2 小節に延ばす)。以前は 7sus4 だったが、使い回すサビのメロディの
            // 3 度とぶつかることがあったので sus にしない (docs/harmony.md 10 章)
            bars[last - 1] = chord(scale, five, "dom7", false);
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
        Some("rising") if k > 0 => {
            let target = info(scale, bars[last].split_whitespace().next().unwrap()).0;
            // 以前は小節ごとに sus4 → 長三和音だったが、使い回すメロディの 3 度とぶつかることがあったので
            // 長三和音だけにした (docs/harmony.md 10 章)
            for j in 1..=k {
                bars[last - j] = chord(scale, target - j as i32, "maj", true);
            }
            used.push("rising");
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
        // ベースの跳躍 (前の和音・次の小節の頭のベースとの音程が 5 半音を超える) が最も少ない小節から選ぶ。
        // ルート位置のベースも直前に近いオクターブに置く (inversion::bass_line) ので、跳躍になるのは根音どうしが
        // 増 4 度 (どちらのオクターブでも 6 半音) のときだけ。跳躍が出るなら入れない (トラックドライバーは予兆が
        // これだけなので、跳躍が最も少ない小節に入れる)
        let leaps = |i: usize| {
            let t = semis.rem_euclid(12);
            let next = bars[i + 1].split_whitespace().next().unwrap();
            [info(scale, &bars[i]).0, info(scale, next).0]
                .iter()
                .filter(|&&x| ((x - t + 6).rem_euclid(12) - 6).abs() > 5)
                .count()
        };
        let least = cand.iter().map(|&i| leaps(i)).min().unwrap_or(0);
        let cand: Vec<usize> = cand
            .into_iter()
            .filter(|&i| leaps(i) == least && (least == 0 || main.is_none()))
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

/// 前の曲と重ねるイントロのコード: 小節 i ごとに、前の曲の重なりうる 2 小節 (`prev[i % 8]` と `prev[8 + i % 8]`。
/// セットアップの後のイントロでは、呼び出し側が両方に前の曲の最後の 8 小節を渡す) と半音でぶつかる組が最も少ない
/// ダイアトニックの三和音を選ぶ (同じなら元のコード、主和音、平行調の主和音の順)。`tonic` は重ねる間の主音 (音程のずれを含む)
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
// サビの素材の和声リズムの型 (docs/harmony.md 14 章)
// ---------------------------------------------------------------------------

/// サビの素材の和声リズムの型 (集計とテスト用の名前)
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const HOOK_SHAPES: &[&str] = &["loop", "slow", "push"];

/// サビ / ドロップの素材 (8 小節) の和声リズムを型で変える。型は専用の乱数の系列で選ぶ (他の系列の消費順を変えない)。
/// - loop: 素材のまま (1 小節 1 和音の 4 小節 × 2)
/// - slow: 問いの 4 和音を 2 小節ずつ (和声リズムを半分に。最後の小節だけ答えの終止の和音)。問いに同じ和音が続く素材
///   (ヴァンプ) では使わない
/// - push: 問いの最後の小節の後半に、答えの頭の和音へ 4 度上行で入るダイアトニックの和音を足す (2 拍ずつの和声リズムで
///   問いから答えへ押し出す。短調で主和音へ入るなら V)
///
/// 実際に使った型を返す (変えられなければ loop)
pub(super) fn shape_hook(
    rng: &mut Rng,
    g: Genre,
    scale: Scale,
    bars: &mut [String],
) -> &'static str {
    let w: &[(&str, f64)] = match g {
        // テクノ・サイケデリックトランスは各和音 2 小節以上の停滞が型なので変えない
        Genre::Techno | Genre::Psytrance => return "loop",
        Genre::DeepHouse => &[("loop", 0.7), ("slow", 0.3)],
        Genre::Dubstep => &[("loop", 0.6), ("slow", 0.4)],
        Genre::Trance => &[("loop", 0.55), ("slow", 0.3), ("push", 0.15)],
        Genre::Edm => &[("loop", 0.55), ("slow", 0.25), ("push", 0.2)],
        Genre::House | Genre::Synthwave => &[("loop", 0.5), ("slow", 0.25), ("push", 0.25)],
        Genre::NuDisco | Genre::Eurobeat | Genre::Chiptune => &[("loop", 0.6), ("push", 0.4)],
    };
    let kind = *rng.weighted(w);
    if bars.len() != 8 {
        return "loop";
    }
    match kind {
        "slow" if bars[..4].windows(2).all(|w| w[0] != w[1]) => {
            let q: Vec<String> = bars[..4].to_vec();
            for (i, bar) in bars[..7].iter_mut().enumerate() {
                *bar = q[i / 2].clone();
            }
            "slow"
        }
        "push" if !bars[3].contains(' ') => {
            let next = bars[4].split_whitespace().next().unwrap();
            let d: i32 = next
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .unwrap();
            let minor = scale.semis(2) == 3;
            let x = (d + 3).rem_euclid(7) + 1;
            let c = if minor && d == 1 {
                "5(maj)".to_string()
            } else {
                x.to_string()
            };
            let cur = info(scale, &bars[3]).0;
            if is_dim(scale, &c) || info(scale, &c).0 == cur {
                return "loop";
            }
            bars[3] = format!("{} {c}", bars[3]);
            "push"
        }
        _ => "loop",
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
    "pre-climax IV/5",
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

/// 明るさの設定 (`lean`、正 = 明るく) による彩りの重みの倍率 (docs/harmony.md 11 章)。サブドミナントマイナー (iv) と
/// bVI-bVII は同主短調から借りるので陰り、ドリアの IV (短調の iv → IV) は短調を明るくする。明るくする向きでは iv を
/// 入れず、暗くする向きではドリアの IV を入れない
fn mood_weight(kind: &str, lean: f64) -> f64 {
    match kind {
        "borrowed iv" if lean > 0.0 => 0.0,
        "borrowed iv" | "borrowed bVI-bVII" => (-0.5 * lean).exp(),
        "dorian IV" if lean < 0.0 => 0.0,
        "dorian IV" | "secondary dominant" => (0.5 * lean).exp(),
        _ => 1.0,
    }
}

/// 長調系の進行のサブドミナントマイナー (`4(min)`) を IV に戻す (明るくする向きの設定。ビルドの素材の IV → iv など)
pub(super) fn no_minor_iv(bars: &mut [String]) {
    for bar in bars.iter_mut() {
        if bar.split_whitespace().any(|c| c == "4(min)") {
            let mut v: Vec<&str> = bar
                .split_whitespace()
                .map(|c| if c == "4(min)" { "4" } else { c })
                .collect();
            v.dedup();
            *bar = v.join(" ");
        }
    }
}

/// 進行の素材 (8 小節か 4 小節) に彩りを最大 `n` 個入れる。置き場所はフレーズの途中と問いの終わり
/// (8 小節なら 2・3・6・7 小節目)。答えの最後 (主和音の終止) と頭は変えない。`lean` は明るさの設定の向き
/// (None = おまかせ。従来の重み)。入れた種類を返す
pub(super) fn colorize(
    rng: &mut Rng,
    g: Genre,
    scale: Scale,
    bars: &mut [String],
    n: usize,
    lean: Option<f64>,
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
        // ダブステップ (メロディック寄り): 借用の bVI–bVII と iv の陰り。属和音の副次和音は少なめ
        Genre::Dubstep => &[
            ("borrowed bVI-bVII", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        // シンセウェーブ: 借用の bVI–bVII (80 年代の映画・ポップの明るい陰り) が主
        Genre::Synthwave => &[
            ("borrowed bVI-bVII", 0.45),
            ("borrowed iv", 0.25),
            ("secondary dominant", 0.3),
        ],
        // ニューディスコ: セカンダリードミナント (ii–V の連鎖) とドリアの IV・借用の iv (ファンクの m7 の色)
        Genre::NuDisco => &[
            ("secondary dominant", 0.4),
            ("dorian IV", 0.3),
            ("borrowed iv", 0.3),
        ],
        // テクノはサビの素材に彩りを入れない (plan の n_hook が 0)。ビルドの素材 (rising でしか使わない) 用
        Genre::Techno | Genre::Psytrance => &[("dorian IV", 0.5), ("borrowed iv", 0.5)],
        // ディープハウス: 短調系のサブドミナント (ドリアの IV・借用の iv) の色が主。属和音の副次和音は少なめ
        Genre::DeepHouse => &[
            ("dorian IV", 0.4),
            ("borrowed iv", 0.35),
            ("secondary dominant", 0.25),
        ],
        Genre::Chiptune => &[
            ("borrowed bVI-bVII", 0.3),
            ("secondary dominant", 0.3),
            ("aug cliche", 0.2),
            ("V+", 0.2),
        ],
    };
    let tuned: Vec<(&str, f64)>;
    let weights = match lean {
        None => weights,
        Some(l) => {
            tuned = weights
                .iter()
                .map(|&(k, w)| (k, w * mood_weight(k, l)))
                .filter(|x| x.1 > 0.0)
                .collect();
            &tuned[..]
        }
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

/// 曲ごとの経過的な減七の数の上限 (0 か 1)。8〜9 割の曲は 0 (docs/harmony.md 10 章)
pub(super) fn dim_budget(rng: &mut Rng, g: Genre) -> usize {
    let p = match g {
        Genre::House => 0.15,
        Genre::Trance => 0.08,
        Genre::Edm => 0.1,
        Genre::Eurobeat => 0.08,
        Genre::Chiptune => 0.15,
        // テクノはスタブ・アルペジオをスケール内の音だけにするので減和音を入れない
        Genre::Techno | Genre::Psytrance => 0.0,
        Genre::DeepHouse => 0.1,
        Genre::Dubstep => 0.08,
        Genre::Synthwave => 0.08,
        Genre::NuDisco => 0.1,
    };
    rng.chance(p) as usize
}

/// 曲ごとの sus の数の上限 (盛り上げる直前・ブレイクの頭・頂点で使う。転調の予兆の sus は別)。
/// 半分以上の曲は 0 (docs/harmony.md 10 章)
pub(super) fn sus_budget(rng: &mut Rng, g: Genre) -> usize {
    let p = match g {
        Genre::Trance | Genre::Edm => 0.45,
        Genre::Eurobeat => 0.3,
        _ => 0.35,
    };
    if rng.chance(p) { 1 + rng.below(2) } else { 0 }
}

/// セクションの区切りの情報 (place_colors 用)
pub(super) struct Span {
    /// 先頭の小節番号 (0 始まり) と小節数
    pub at: usize,
    pub len: usize,
    /// 次のセクションがサビ相当か / このセクションがドロップの直後のブレイクか
    pub next_drop: bool,
    pub after_drop: bool,
    /// セクションの種類 (同じ種類のセクションはメロディを使い回すので、sus / dim の有無をそろえる)
    pub group: usize,
}

/// 場所で決める sus / dim (docs/harmony.md 10 章)。先頭 (イントロ) と最後 (アウトロ) は除く。
/// `skip` は転調の準備に使う小節。sus は `sus_left`、減七は `dims_left` の数まで:
/// - 盛り上げる直前 (サビ相当の直前の小節): その小節が V だけなら Vsus4 → V (同じ小節の後半で 3 度へ解決し、
///   次の小節頭のサビへ)。sus を使わない曲では、真の経過和音になる減七を小節の後半に
/// - ドロップの直後のブレイク: 1 小節目の前半を sus2 にして後半で解決する (盛り上がりの後の一息)
/// - それ以外のセクションの末尾: 経過和音になる減七 (小節の後半) だけ
///
/// 減七は「前の和音の根音から半音上、次の和音の根音の半音下」(全音の順次進行を半音で埋める I → #I°7 → ii 型) の
/// ときだけ置く。同じ種類のセクションには同じ判断を使う (使い回すメロディと食い違わない)。入れた種類を返す
#[allow(clippy::too_many_arguments)]
pub(super) fn place_colors(
    rng: &mut Rng,
    g: Genre,
    scale: Scale,
    bars: &mut [String],
    secs: &[Span],
    skip: &[usize],
    sus_left: &mut usize,
    dims_left: &mut usize,
) -> Vec<&'static str> {
    let mut used = vec![];
    let n = secs.len();
    // IV/5 の判断は別の系列で引く (sus / dim の判断の乱数の並びを変えない)
    let mut iv = Rng::new(rng.0, "pre-climax IV/5");
    // (種類, 場所) ごとの判断 (true = 入れる)
    let mut memo: std::collections::BTreeMap<(usize, u8), bool> = Default::default();
    for sp in secs.iter().take(n.saturating_sub(1)).skip(1) {
        let (at, len, next_drop) = (sp.at, sp.len, sp.next_drop);
        // ドロップの直後のブレイク: 1 小節目の前半を sus2 (盛り上がりの後の浮遊)、後半で解決
        if sp.after_drop
            && *sus_left > 0
            && !skip.contains(&at)
            && let Some(d) = plain(&bars[at]).map(str::to_string)
            && *memo
                .entry((sp.group, 0))
                .or_insert_with(|| rng.chance(0.35))
        {
            bars[at] = format!("{d}(sus2) {}", bars[at]);
            *sus_left -= 1;
            used.push("post-drop sus2");
        }
        let last = at + len - 1;
        if skip.contains(&last) || last + 1 >= bars.len() {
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
        // 経過的な減七: 前の和音 (この小節) の根音の半音上 = 次の和音の根音の半音下 (根音が全音で上がるところだけ)
        let passing = single && (nr - root).rem_euclid(12) == 2;
        let dim = |bars: &mut [String]| {
            bars[last] = format!("{cur} {}", chord(scale, root + 1, "dim7", false));
        };
        if next_drop {
            if *sus_left > 0 && single && root == 7 {
                if *memo.entry((sp.group, 1)).or_insert_with(|| rng.chance(0.6)) {
                    bars[last] = format!("5(sus4) {cur}");
                    used.push("pre-climax sus4");
                    *sus_left -= 1;
                }
            } else if single
                && root == 7
                && matches!(
                    g,
                    Genre::Eurobeat | Genre::Chiptune | Genre::House | Genre::DeepHouse
                )
                && !is_dim(scale, "4")
                && *memo.entry((sp.group, 4)).or_insert_with(|| iv.chance(0.35))
            {
                // sus4 を使わない曲のサビ前: 属音の上の IV (IV/5 → V。sus4 と同じく 3 度を伏せたドミナントで、
                // ベースは V のまま上声だけが IV → V と動く。J-POP・ユーロビートのサビ前の定番。12 章)
                bars[last] = format!("4/5 {cur}");
                used.push("pre-climax IV/5");
            } else if *dims_left > 0
                && passing
                && *memo.entry((sp.group, 2)).or_insert_with(|| rng.chance(0.6))
            {
                dim(bars);
                used.push("pre-climax dim7");
                *dims_left -= 1;
            }
        } else if *dims_left > 0
            && passing
            && *memo.entry((sp.group, 3)).or_insert_with(|| rng.chance(0.5))
        {
            dim(bars);
            used.push("link dim7");
            *dims_left -= 1;
        }
    }
    used
}

// ---------------------------------------------------------------------------
// ビルド (サビ / ドロップ直前の盛り上げ区間) の進行の型 (docs/harmony.md 9 章)
// ---------------------------------------------------------------------------

/// ビルドの進行の型 (集計とテスト用の名前)
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const BUILD_KINDS: &[&str] = &[
    "rising",
    "tonic pedal",
    "hold",
    "dominant pedal",
    "subdominant hold",
    "drop loop",
    "short loop",
    "accel",
    "descending",
    "cliche",
    "contrast",
    "fifths",
];

/// 進行の素材を小節にどう並べるか
#[derive(Clone, Copy, PartialEq)]
enum Layout {
    /// 各コードを n / 素材の長さ 小節ずつ (4 小節の素材を 8 小節なら 2 小節ずつ)
    Stretch,
    /// 1 小節 1 コードで繰り返す
    Cycle,
    /// 和声リズムの加速 (4 コード): 前半は a・b を n/4 小節ずつ、3/4 までは c・d を n/8 小節ずつ、最後の 1/4 は c–d を半小節ずつ
    Accel,
    /// 短くなるループ (ドロップの 8 小節): 前半は後半 4 小節、後半は最後の 2 小節を繰り返す
    Loop,
}

/// 曲のビルド (1 回目と、2 回目以降) の進行
pub(super) struct Builds {
    kinds: [&'static str; 2],
    bars: [Vec<String>; 2],
    layout: [Layout; 2],
    /// ビルドの次のセクション (ドロップ・主題) の最初のコード
    head: String,
}

impl Builds {
    pub(super) fn kinds(&self) -> [&'static str; 2] {
        self.kinds
    }

    /// `idx` 回目のビルド (n 小節) のコード。最後のコードは次のセクションの最初のコードへ自然に繋がるようにする
    pub(super) fn lay(&self, scale: Scale, idx: usize, n: u32) -> Vec<String> {
        let (v, n) = (&self.bars[idx.min(1)], n as usize);
        let mut out: Vec<String> = match self.layout[idx.min(1)] {
            Layout::Stretch => {
                let k = (n / v.len()).max(1);
                (0..n).map(|i| v[(i / k) % v.len()].clone()).collect()
            }
            Layout::Cycle => (0..n).map(|i| v[i % v.len()].clone()).collect(),
            Layout::Accel => {
                let q = (n / 4).max(1);
                (0..n)
                    .map(|i| match i / q {
                        0 => v[0].clone(),
                        1 => v[1].clone(),
                        2 => v[2 + (i % q) * 2 / q].clone(),
                        _ => format!("{} {}", v[2], v[3]),
                    })
                    .collect()
            }
            Layout::Loop => (0..n)
                .map(|i| {
                    if i < n / 2 {
                        v[4 + i % 4].clone()
                    } else {
                        v[6 + i % 2].clone()
                    }
                })
                .collect(),
        };
        link_end(scale, &mut out, &self.head);
        out
    }
}

/// 最後のコードの根音から次のコードの根音への動きが、ドロップへの入り方として自然か:
/// 4 度上 (V → I・I → IV)、5 度上 (IV → I)、全音上 (bVII → I・V → vi・IV → V)、半音上 (V → bVI)、
/// 同じ和音のまま主和音へ入る (主和音のペダル)、V → IV (J-POP のサビ頭の IV)
pub(super) fn links(from: i32, to: i32) -> bool {
    let d = (to - from).rem_euclid(12);
    matches!(d, 1 | 2 | 5 | 7) || (d == 0 && to == 0) || (from == 7 && to == 5)
}

/// ビルドの最後の和音が次のコードへ自然に繋がらなければ、最後の小節の後半を繋がる和音
/// (V (短調は長三和音)・IV・bVII・I の順) にする
fn link_end(scale: Scale, bars: &mut [String], head: &str) {
    let minor = scale.semis(2) == 3;
    let to = info(scale, head).0;
    let last = bars.last_mut().unwrap();
    let toks: Vec<String> = last.split_whitespace().map(String::from).collect();
    if links(info(scale, toks.last().unwrap()).0, to) {
        return;
    }
    let five = if minor { "5(maj)" } else { "5" };
    let cands: &[&str] = if minor {
        &[five, "4", "7", "1"]
    } else {
        &[five, "4", "1"]
    };
    let first = &toks[0];
    if let Some(c) = cands
        .iter()
        .find(|c| links(info(scale, c).0, to) && info(scale, c).0 != info(scale, first).0)
    {
        *last = format!("{first} {c}");
    }
}

/// ビルドの進行の型を選び、素材を作る。`hook` はドロップの 8 小節、`rising` は従来の上昇系の素材 (ダンス系は 4 小節の
/// ビルドの素材、ユーロビート・チップチューンは 8 小節の B メロの素材)。2 回目以降のビルドは半分の曲で別の型にする
pub(super) fn builds(
    rng: &mut Rng,
    g: Genre,
    scale: Scale,
    hook: &[String],
    rising: &[String],
) -> Builds {
    let weights: &[(&str, f64)] = match g {
        // ダブステップ: ビルドはドロップのループを引き継ぐか、ペダル・1 和音で溜める (ドロップの頭で解放)
        Genre::Dubstep => &[
            ("rising", 0.15),
            ("drop loop", 0.25),
            ("tonic pedal", 0.15),
            ("hold", 0.15),
            ("short loop", 0.1),
            ("subdominant hold", 0.1),
            ("descending", 0.1),
        ],
        // シンセウェーブ: プリコーラスらしく上がる・下がる進行が主 (歌もの風)。ドロップのループの引き継ぎも
        Genre::Synthwave => &[
            ("rising", 0.3),
            ("drop loop", 0.2),
            ("descending", 0.15),
            ("subdominant hold", 0.15),
            ("contrast", 0.1),
            ("hold", 0.1),
        ],
        // EDM: ドロップの頭まで和音を動かさない (ペダル・1 和音) か、ドロップのループをそのまま・短くして使う
        Genre::Edm => &[
            ("rising", 0.15),
            ("tonic pedal", 0.12),
            ("hold", 0.12),
            ("dominant pedal", 0.08),
            ("drop loop", 0.15),
            ("short loop", 0.15),
            ("accel", 0.08),
            ("subdominant hold", 0.05),
            ("descending", 0.05),
            ("contrast", 0.05),
        ],
        // トランス: ブレイクのループを引き継ぐ・ペダル・加速
        Genre::Trance => &[
            ("rising", 0.15),
            ("drop loop", 0.22),
            ("tonic pedal", 0.1),
            ("hold", 0.1),
            ("short loop", 0.1),
            ("accel", 0.1),
            ("descending", 0.08),
            ("contrast", 0.08),
            ("subdominant hold", 0.07),
        ],
        // ハウス: 1〜2 和音のヴァンプ、IV に留まる、ii–V、下降、クリシェ
        Genre::House => &[
            ("rising", 0.15),
            ("drop loop", 0.12),
            ("hold", 0.1),
            ("tonic pedal", 0.05),
            ("subdominant hold", 0.15),
            ("fifths", 0.12),
            ("descending", 0.1),
            ("cliche", 0.09),
            ("short loop", 0.12),
        ],
        // ユーロビート・チップチューン: B メロらしい進行 (サブドミナント / vi 始まり、下降、ii–V、V で終わる)
        Genre::Eurobeat => &[
            ("rising", 0.25),
            ("descending", 0.25),
            ("contrast", 0.2),
            ("subdominant hold", 0.1),
            ("fifths", 0.1),
            ("cliche", 0.1),
        ],
        // ニューディスコ: ii–V の連鎖 (5 度圏)・ドロップのループ・上昇・下降・クリシェ。ビルドでも和音を動かす
        // (IV に留まる型は 16 小節のビルドでロングトーンが同じ音に張り付く)
        Genre::NuDisco => &[
            ("fifths", 0.25),
            ("drop loop", 0.2),
            ("rising", 0.25),
            ("descending", 0.1),
            ("short loop", 0.1),
            ("cliche", 0.1),
        ],
        // ディープハウス: ヴァンプを崩さない (ドロップのループ・1 和音・IV に留まる) が主
        Genre::DeepHouse => &[
            ("drop loop", 0.25),
            ("hold", 0.15),
            ("subdominant hold", 0.2),
            ("short loop", 0.15),
            ("tonic pedal", 0.1),
            ("fifths", 0.1),
            ("rising", 0.05),
        ],
        // サイケデリックトランス: 1 和音で溜める型が主。主題が 1 和音の持続なので、ドロップのループは少なめ
        // (引き継ぐと 1 和音のままで「hold」と同じ形になる)
        Genre::Psytrance => &[
            ("tonic pedal", 0.3),
            ("subdominant hold", 0.1),
            ("short loop", 0.25),
            ("hold", 0.2),
            ("drop loop", 0.15),
        ],
        // テクノ: ドロップの頭まで和音を動かさない (ペダル・1 和音) か、ドロップのループを引き継ぐ
        Genre::Techno => &[
            // 属音のペダル (dominant pedal) は短調で長三和音の V になりスケール外の音が出るので使わない
            ("tonic pedal", 0.26),
            ("hold", 0.24),
            ("drop loop", 0.2),
            ("subdominant hold", 0.15),
            ("short loop", 0.15),
        ],
        Genre::Chiptune => &[
            ("rising", 0.3),
            ("descending", 0.2),
            ("contrast", 0.15),
            ("fifths", 0.15),
            ("subdominant hold", 0.1),
            ("cliche", 0.1),
        ],
    };
    let head = hook[0].split_whitespace().next().unwrap().to_string();
    let first = *rng.weighted(weights);
    // ユーロビートの B メロはメロディを使い回すので同じ型
    let second = if family(g) == Family::Euro || rng.chance(0.5) {
        first
    } else {
        let rest: Vec<(&str, f64)> = weights.iter().copied().filter(|w| w.0 != first).collect();
        *rng.weighted(&rest)
    };
    let mut make = |k: &'static str| material(rng, g, scale, hook, rising, &head, k);
    let (a, b) = (make(first), make(second));
    Builds {
        kinds: [first, second],
        bars: [a.0, b.0],
        layout: [a.1, b.1],
        head,
    }
}

/// 型ごとの素材 (ダイアトニックが基本。非ダイアトニックは短調の V と、クリシェ・サブドミナントマイナーの 1 か所だけ)
fn material(
    rng: &mut Rng,
    g: Genre,
    scale: Scale,
    hook: &[String],
    rising: &[String],
    head: &str,
    kind: &str,
) -> (Vec<String>, Layout) {
    let minor = scale.semis(2) == 3;
    // ユーロビートの B メロは 1 小節 1 コード (A メロと同じ和声リズム)、他は 2 小節ずつ
    let per_bar = family(g) == Family::Euro;
    let lay = if per_bar {
        Layout::Cycle
    } else {
        Layout::Stretch
    };
    let pick = |rng: &mut Rng, xs: &[&str]| -> Vec<String> {
        rng.pick(xs)
            .split('|')
            .map(|x| x.trim().to_string())
            .collect()
    };
    let end = |v: &[String]| {
        v.last()
            .unwrap()
            .split_whitespace()
            .last()
            .unwrap()
            .to_string()
    };
    let mut out = match kind {
        "rising" => {
            let l = if rising.len() == 4 {
                Layout::Stretch
            } else {
                Layout::Cycle
            };
            return (rising.to_vec(), l);
        }
        // 主和音のペダル: ビルドの間ずっと主和音 (ライザー・スネアロールとフィルタだけで盛り上げる)。
        // 後半は 7 度を足して上声だけ動かす (メロディが三和音の 3 音だけにならない)
        // 2 つ目は主音のペダルの上の IV (IV/1。上声だけ動き、ベースは主音のまま。12 章)
        // (リディアのように IV が減三和音になるスケールでは使わない)
        "tonic pedal" => {
            let iv = if is_dim(scale, "4") { "1" } else { "4/1" };
            ["1", iv, "1(7)", "1(7)"].map(String::from).to_vec()
        }
        // ドロップのループの最後の和音を伸ばし続ける (ループの最後の和音は頭の和音へ戻る和音)。
        // 三和音なら後半に 7 度を足す (主和音のペダルと同じ)
        "hold" => {
            let x = end(hook);
            let x7 = if x.contains('(') {
                x.clone()
            } else {
                format!("{x}(7)")
            };
            vec![x.clone(), x, x7.clone(), x7]
        }
        // ドミナントの延長: V のまま、後半は V7 (短調は v → 最後だけ V)
        "dominant pedal" => {
            // 2 つ目は属音のペダルの上の IV (IV/5。12 章。IV が減三和音になるスケールでは V のまま)
            let iv = if is_dim(scale, "4") { "5" } else { "4/5" };
            if minor {
                ["5", iv, "5", "5(maj)"].map(String::from).to_vec()
            } else {
                ["5", iv, "5(7)", "5(7)"].map(String::from).to_vec()
            }
        }
        // IV に留まって V に抜ける / IV → iv → I (サブドミナントマイナー。次が主和音のときだけ)
        "subdominant hold" => {
            if !minor && info(scale, head).0 == 0 && rng.chance(0.3) {
                ["4", "4", "4(min)", "4(min)"].map(String::from).to_vec()
            } else if minor {
                ["4", "4", "4", "5(maj)"].map(String::from).to_vec()
            } else {
                ["4", "4", "4", "5"].map(String::from).to_vec()
            }
        }
        // ドロップの進行をそのまま (ブレイク・ビルド・ドロップで同じループ)
        "drop loop" => return (hook.to_vec(), Layout::Cycle),
        // ドロップの進行の後半 → 最後の 2 小節だけを繰り返す (ループが短くなって加速する)
        "short loop" => return (hook.to_vec(), Layout::Loop),
        // 和声リズムの加速: 2 小節 → 1 小節 → 2 拍
        "accel" => {
            let v = if minor {
                pick(
                    rng,
                    &["6 | 4 | 6 | 7", "1 | 6 | 6 | 7", "4 | 6 | 4 | 5(maj)"],
                )
            } else {
                pick(rng, &["6 | 4 | 4 | 5", "1 | 4 | 4 | 5", "6 | 2 | 4 | 5"])
            };
            let mut v = v;
            no_dim(scale, &mut v);
            return (v, Layout::Accel);
        }
        // 下降: IV–iii–ii–V (順次下降して V)、vi–V–IV (→ I)、短調はアンダルシア終止 i–bVII–bVI–V
        "descending" => {
            if minor {
                pick(
                    rng,
                    &["1 | 7 | 6 | 5(maj)", "6 | 5 | 4 | 5(maj)", "1 | 7 | 6 | 6"],
                )
            } else {
                pick(rng, &["4 | 3 | 2 | 5", "6 | 5 | 4 | 4", "1 | 5 | 4 | 4"])
            }
        }
        // ラインクリシェ: 主和音の上で 1 → 7 → 6 → 5 と下りる声部
        "cliche" => {
            if minor {
                ["1", "1(7)", "6", "5(maj)"].map(String::from).to_vec()
            } else {
                ["1", "1(7)", "1(6)", "5"].map(String::from).to_vec()
            }
        }
        // サビと対比する始まり (vi・IV 始まり)。ドロップの頭と同じ根音で始まるものは避ける
        "contrast" => {
            let xs: &[&str] = if minor {
                &["6 | 3 | 7 | 7", "4 | 6 | 7 | 7", "6 | 3 | 4 | 5(maj)"]
            } else {
                &["6 | 3 | 4 | 5", "4 | 1 | 4 | 5", "4 | 5 | 3 | 6"]
            };
            let hr = info(scale, head).0;
            let ok: Vec<&str> = xs
                .iter()
                .copied()
                .filter(|x| info(scale, x.split('|').next().unwrap().trim()).0 != hr)
                .collect();
            pick(rng, if ok.is_empty() { xs } else { &ok })
        }
        // 4 度上行 (5 度下行) の連鎖: iii–vi–ii–V、vi–ii–V
        "fifths" => {
            if minor {
                pick(rng, &["4 | 7 | 3 | 6", "1 | 4 | 7 | 3"])
            } else {
                pick(rng, &["3 | 6 | 2 | 5", "6 | 2 | 5 | 5"])
            }
        }
        _ => unreachable!("ビルドの型 {kind}"),
    };
    no_dim(scale, &mut out);
    (out, lay)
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
