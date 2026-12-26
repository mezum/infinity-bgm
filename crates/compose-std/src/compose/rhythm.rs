//! ベースのリズムパターン: ジャンル別の定番 (オフビート・ローリング・ギャロップ・8 分のオクターブ・付点・
//! トレシーロ・休符を活かしたファンク・アシッドのスライド・三角波のアルペジオ等) と、セクションごとの選び方
//! (ヴァースは疎、ドロップは主パターン、2 回目以降のドロップは時々密に、ビルドは時々 8 分で押す)、
//! 4 小節ブロックの終わりのアプローチノート (次の小節のコードのルートへ下から 1 音で近づく)。
//!
//! パターンは 1 小節・16 分グリッドで、度数は `follow: root` で読む (1 = コードのルート、8 = オクターブ上、
//! 5 = 5 度、7, = 下の 7 度)。キックと同じ拍に音があるか (`on_kick`) でサイドチェインの深さが変わる
//! (sound.rs、docs/sound_design.md)。一覧と割り当ては docs/sound_design.md「ベースのリズムパターン」

use super::{Builder, Family, Part, Plan, Rng, Sec};
use crate::GenreDef;
use crate::score::{Follow, Placement, Pos};

/// ジャンルごとのベース・リズムの表 ([`super::GenreDef::rhythm`])。値は [`BASS`] などの名前
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RhythmDef {
    /// 曲の主パターン (ドロップ) の候補。plan() で 1 回だけ引く
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub bass: &'static [&'static str],
    /// ヴァース (と A メロ・副主題) の疎なパターンの候補
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub sparse: &'static [&'static str],
    /// 2 回目以降のドロップで時々使う密なパターン (主パターンが 1 つ目ならもう 1 つ)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub dense: (&'static str, &'static str),
    /// 4 小節ブロックの終わりにアプローチノートを付ける確率 ([`put_bass`])
    pub fill: f64,
    /// 展開・ループの直前のリズム変化 ([`accents`]) の確率の倍率
    pub accent_scale: f64,
    /// リズム変化の種類 ([`ACCENTS`] の名前) の重み
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub accents: &'static [(&'static str, f64)],
    /// 区切りのドラムのフィルの型 ([`super::fills::FILLS`] の名前) の重み。空ならスネアの 16 分だけ
    #[serde(default, deserialize_with = "crate::compose::leak::de")]
    pub fills: &'static [(&'static str, f64)],
    /// ドラムの刻みの候補 ([`DrumChoices`]。None は差し替えない)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub drums: Option<DrumChoices>,
    /// セットアップのベースのリズム (次のセクションの頭にベースが無いとき。ending.rs の `setup_bass`)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub setup_bass: Name,
    /// コードのトラックのパターンの候補 (1 つなら乱数を引かない。"" は鳴らさない)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub chords: &'static [&'static str],
    /// アルペジオのトラックのパターンの候補 (同上)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub arp: &'static [&'static str],
    /// パーカッションのパターンの候補 (同上)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub perc: &'static [&'static str],
    /// ダンス系のイントロのベースのリズムの重み (乱数は専用の系列)
    #[serde(deserialize_with = "crate::compose::leak::de")]
    pub intro_bass: &'static [(&'static str, f64)],
}

impl RhythmDef {
    /// 既定値 (使わない・空。ベースの候補 `bass`・`sparse`・`dense`・`setup_bass` はジャンルが書く)
    pub const DEFAULT: RhythmDef = RhythmDef {
        bass: &[],
        sparse: &[],
        dense: ("", ""),
        fill: 0.0,
        accent_scale: 1.0,
        accents: &[],
        fills: &[],
        drums: None,
        setup_bass: "",
        chords: &[],
        arp: &[],
        perc: &[],
        intro_bass: &[],
    };
}

/// (名前, ノート, キックと同じ拍に音があるか, 4 小節目の終わりを空けた版 (アプローチノート用、無ければ None))
pub const BASS: &[(&str, &str, bool, Option<&str>)] = &[
    // 8 分裏 (ハウス・トランス・プログレッシブ): ..1...1...1...1.
    (
        "bass_off",
        ".:8 1 . 1 . 1 . 1",
        false,
        Some(".:8 1 . 1 . 1 . ."),
    ),
    // 8 分裏のオクターブ跳躍 (J-core・ハッピーハードコア): ..1...8...1...8.
    (
        "bass_off_oct",
        ".:8 1 . 8 . 1 . 8",
        false,
        Some(".:8 1 . 8 . 1 . ."),
    ),
    // ローリング (トランス): .111.111.111.111 (3 連打の 2・3 発目を弱く)
    (
        "bass_roll",
        ".:16 1 1@75 1@85 . 1 1@75 1@85 . 1 1@75 1@85 . 1 1@75 1@85",
        false,
        Some(".:16 1 1@75 1@85 . 1 1@75 1@85 . 1 1@75 1@85 . 1 . ."),
    ),
    // 16 分を全部 (サイドチェインでうねらせる)
    (
        "bass_roll16",
        "1:16 1@70 1@85 1@75 1 1@70 1@85 1@75 1 1@70 1@85 1@75 1 1@70 1@85 1@75",
        true,
        Some("1:16 1@70 1@85 1@75 1 1@70 1@85 1@75 1 1@70 1@85 1@75 1 1@70 . ."),
    ),
    // 8 分のルート連打 (アクセントは表。ハウスのポンプ・ユーロビートのストレート)
    (
        "bass_pump",
        "1:8 1@80 1 1@80 1 1@80 1 1@80",
        true,
        Some("1:8 1@80 1 1@80 1 1@80 1 ."),
    ),
    ("bass_sus", "1:1", true, None),
    // シンコペ A (ハウス): 1..1..b7.1...5..
    (
        "bass_house",
        "1:8 .:16 1:8 .:16 7,:8 1:8 . 5,:8 .",
        true,
        Some("1:8 .:16 1:8 .:16 7,:8 1:8 . . ."),
    ),
    // ギャロップ (8 分 + 16 分 2 つ): 1.88 1.88 1.88 1.88
    (
        "bass_gallop",
        "1:8 8:16 8 1:8 8:16 8 1:8 8:16 8 1:8 8:16 8",
        true,
        Some("1:8 8:16 8 1:8 8:16 8 1:8 8:16 8 1:8 .:8"),
    ),
    // 8 分のオクターブ交互 (ディスコ・ユーロビート): 1.8.1.8.
    (
        "bass_oct",
        "1:8 8 1 8 1 8 1 8",
        true,
        Some("1:8 8 1 8 1 8 1 ."),
    ),
    // エレクトロ (ルートとオクターブのシンコペ): 1.81.8..1..8.1..
    (
        "bass_electro",
        "1:16 . 8 1 . 8 . . 1 . . 8 . 1 . .",
        true,
        Some("1:16 . 8 1 . 8 . . 1 . . 8 . . . ."),
    ),
    // --- 追加 ---
    // トレシーロ (3+3+2 の 16 分を 2 回、ハウス・プログレッシブ): 1..1..8.1..1..5.
    (
        "bass_tresillo",
        "1:8. 1@85 8:8 1:8. 1@85 5:8",
        true,
        Some("1:8. 1@85 8:8 1:8. 1@85 .:8"),
    ),
    // 付点 8 分の刻み (16 分 3 つ周期: 3+3+3+3+2+2、big room のシンコペーション)
    (
        "bass_dot8",
        "1:8. 1@85 1 1@85 1:8 8@90",
        true,
        Some("1:8. 1@85 1 1@85 1:8 .:8"),
    ),
    // 付点 4 分のロングトーン (3+3+2 の 8 分。reese・グロウル向け)
    (
        "bass_dot4",
        "1:4. 1:4. 1:4",
        true,
        Some("1:4. 1:4. 1:8 .:8"),
    ),
    // 休符とゴーストノートのファンク (ハウス): 1..g..8..g1.7.5.
    (
        "bass_funk",
        "1:16 . . 1@55 . . 8 . . 1@55 1 . 7, . 5, .",
        true,
        Some("1:16 . . 1@55 . . 8 . . 1@55 1 . 7, . . ."),
    ),
    // 16 分の裏のギャロップ (トランス): ..11..11..11..11
    (
        "bass_gallop16",
        ".:16 . 1 1@80 . . 1 1@80 . . 1 1@80 . . 1 1@80",
        false,
        Some(".:16 . 1 1@80 . . 1 1@80 . . 1 1@80 . . . ."),
    ),
    // 8 分裏と「ン・タタ」(裏に 16 分 2 つ) の交互 (2・4 拍目で弾む。4 分間隔だけにならない裏打ち): ..1. ..11 ..1. ..11
    (
        "bass_off16",
        ".:16 . 1:8 .:16 . 1 1@80 . . 1:8 .:16 . 1 1@80",
        false,
        Some(".:16 . 1:8 .:16 . 1 1@80 . . 1:8 .:4"),
    ),
    // 16 分のオクターブ交互 (ユーロビート): 1818 1818 …
    (
        "bass_oct16",
        "1:16 8@80 1 8@80 1 8@80 1 8@80 1 8@80 1 8@80 1 8@80 1 8@80",
        true,
        Some("1:16 8@80 1 8@80 1 8@80 1 8@80 1 8@80 1 8@80 1 8@80 . ."),
    ),
    // アシッド (303): アクセント (@120) とスライド (~、モノのレガート + グライド)
    (
        "bass_acid",
        "1:16 1@70 8@120~ 7 1 . 5,@120 1 . 1@70 8~ 10@120 . 8 1@70 3",
        true,
        Some("1:16 1@70 8@120~ 7 1 . 5,@120 1 . 1@70 8~ 10@120 . 8 . ."),
    ),
    // テクノのローリング (各拍の 2・3 番目の 16 分、2 発目を弱く): .11..11..11..11.
    (
        "bass_techno",
        ".:16 1 1@75 . . 1 1@75 . . 1 1@75 . . 1 1@75 .",
        false,
        Some(".:16 1 1@75 . . 1 1@75 . . 1 1@75 . . . . ."),
    ),
    // ディープハウス: キックの間に置く短い音 (8 分の裏の手前・拍の 4 つ目の 16 分)。16 分と 8 分の頭だけで
    // 書いてあるので、スウィング (sound::groove) で 16 分の裏が遅れる: ..1. ..11 ..1- ..8.
    (
        "bass_deep",
        ".:8 1:16 . .:8 1:16 1@70 .:8 1:8 .:8 8:16 .",
        false,
        Some(".:8 1:16 . .:8 1:16 1@70 .:8 1:8 .:4"),
    ),
    // ディープハウスのサブ寄り (キックと同じ拍にも): 1 拍目の頭、2・3 拍目の裏、4 拍目の頭から 4 拍目の最後の 16 分の
    // オクターブで次の 1 拍目へ食い込む。ベースのサイドチェインでキックの直後に持ち上がる前提 (docs/genres/deep-house.md 12 章):
    // 1... ..1. ..1. 1..8
    (
        "bass_deep_on",
        "1:8 .:8 .:16 . 1:8 .:16 . 1:8 1:8 .:16 8@80",
        true,
        Some("1:8 .:8 .:16 . 1:8 .:16 . 1:8 .:4"),
    ),
    // テックハウスのローリング (16 分の 1・5・9・12・15 番目、docs/new_genres.md): 1...1...1..1..1.
    (
        "bass_tech",
        "1:16 . . . 1 . . . 1 . . 1@85 . . 1@90 .",
        true,
        Some("1:16 . . . 1 . . . 1 . . 1@85 . . . ."),
    ),
    // ダブステップのウォブルベース (follow: root)。長い音の中をフィルタの LFO (テンポ同期) が刻むので、音符は少なく長い。
    // 付点 2 分 + 4 拍目の打ち直し / 3 拍目 (スネア) を空ける / 3 拍目でオクターブ上へ
    ("bass_wob", "1:2. 1:4", true, None),
    ("bass_wob_gap", "1:4. 1:8 .:8 1:8 1:4", true, None),
    ("bass_wob_oct", "1:2 8:4 1:4", true, None),
    // シンセウェーブ: ルートの 16 分の同じ強さの連打 (シーケンサーのベース)。サイドチェインでうねらせる
    (
        "bass_sw16",
        "1:16 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1",
        true,
        Some("1:16 1 1 1 1 1 1 1 1 1 1 1 1 1 . ."),
    ),
    // シンセウェーブ: 8 分のルートの連打 (同じ強さ、ヴァース向け)
    (
        "bass_sw8",
        "1:8 1 1 1 1 1 1 1",
        true,
        Some("1:8 1 1 1 1 1 1 ."),
    ),
    // ニューディスコ: オクターブを跳ねる 16 分のシンコペーション (ファンクのベース): 1.8. .18. 1.8. .188
    (
        "bass_disco",
        "1:16 . 8 . . 1 8 . 1 . 8 . . 1 8 8@70",
        true,
        Some("1:16 . 8 . . 1 8 . 1 . 8 . . 1 . ."),
    ),
    // ニューディスコ: スラップ風 (上のオクターブを強く弾き、ゴーストノートを挟む): 1.81 .18. 1.81 .58.
    (
        "bass_disco_slap",
        "1:16 . 8@110 1@60 . 1 8@110 . 1 . 8@110 1@60 . 5, 8@110 .",
        true,
        Some("1:16 . 8@110 1@60 . 1 8@110 . 1 . 8@110 1@60 . . . ."),
    ),
    // サイケデリックトランスの KBBB (full-on): キックの後に 16 分 3 つ、1 発目を弱く (Bonedo)。キックの拍は空ける: .111.111.111.111
    (
        "bass_psy",
        ".:16 1@70 1 1@95 . 1@70 1 1@95 . 1@70 1 1@95 . 1@70 1 1@95",
        false,
        Some(".:16 1@70 1 1@95 . 1@70 1 1@95 . 1@70 1 1@95 . 1@70 . ."),
    ),
    // サイケデリックトランスの KBB (プログレッシブ寄り、拍の最後の 16 分を空けて弾む): .11..11..11..11.
    (
        "bass_psy_prog",
        ".:16 1@75 1@100 . . 1@75 1@100 . . 1@75 1@100 . . 1@75 1@100 .",
        false,
        Some(".:16 1@75 1@100 . . 1@75 1@100 . . 1@75 1@100 . . . . ."),
    ),
    // ハードスタイルのリバースベース (キックの後の 16 分から 3/16 鳴らし、音色の長い立ち上がりで膨らんで切れる): .111.111.111.111
    (
        "bass_rev",
        ".:16 1:8. .:16 1:8. .:16 1:8. .:16 1:8.",
        false,
        Some(".:16 1:8. .:16 1:8. .:16 1:8. .:4"),
    ),
    // 2 音 (16 分 + 8 分。2 つ目を強く膨らませる): .1 11.1 11.1 11.1 11
    (
        "bass_rev2",
        ".:16 1@80 1:8@110 .:16 1@80 1:8@110 .:16 1@80 1:8@110 .:16 1@80 1:8@110",
        false,
        Some(".:16 1@80 1:8@110 .:16 1@80 1:8@110 .:16 1@80 1:8@110 .:4"),
    ),
    // オクターブ交互
    (
        "bass_rev_oct",
        ".:16 1:8. .:16 8:8. .:16 1:8. .:16 8:8.",
        false,
        Some(".:16 1:8. .:16 8:8. .:16 1:8. .:4"),
    ),
    // ダブステップのヴァースのウォブル: 長い音で呼びかけ、間を空けて短く答える (遅いレートで浅く揺らす。
    // melodicdubstep::wobble) / ドロップの後半の刻み (melodicdubstep::bass_form)
    ("dub_wob_call", "1:2. .:8 1:8", true, None),
    ("dub_wob_call2", "1:4. .:8 .:4 1:4", true, None),
    ("dub_wob_chop", "1:4 .:8 1:8 .:8 1:8 8:4", true, None),
    // --- チップチューン (三角波) ---
    (
        "tri_arp",
        "1:8 5 8 5 1 5 8 5",
        true,
        Some("1:8 5 8 5 1 5 8 ."),
    ),
    // ルート + 5 度
    (
        "tri_root5",
        "1:8 5, 1 5, 1 5, 1 5,",
        true,
        Some("1:8 5, 1 5, 1 5, 1 ."),
    ),
    // 4 分のウォーキング (1 3 5 6)
    ("tri_walk", "1:4 3 5 6", true, Some("1:4 3 5 6:8 .:8")),
    // --- テックハウスの転がるベース (bass_tech の 1・5・9・12・15 の位置のまま) ---
    // 12 番目をオクターブ上 (2 音のリフ。下の 7 度はリードのハモリと半音でぶつかるので作らない): 1...1...1..8..1.
    (
        "bass_tech_oct",
        "1:16 . . . 1 . . . 1 . . 8@85 . . 1@90 .",
        true,
        Some("1:16 . . . 1 . . . 1 . . 8@85 . . . ."),
    ),
    // ヴァース向けに 5 番目を抜いた版: 1.......1..1..1.
    (
        "bass_tech_half",
        "1:16 . . . . . . . 1 . . 1@85 . . 1@90 .",
        true,
        Some("1:16 . . . . . . . 1 . . 1@85 . . . ."),
    ),
    // 密な版 (2 回目以降のドロップ): 拍の 4 つ目の 16 分に弱いゴーストノート: 1..g1..g1..1..1g
    (
        "bass_tech_roll",
        "1:16 . . 1@55 1 . . 1@55 1 . . 1@85 . . 1@90 1@55",
        true,
        Some("1:16 . . 1@55 1 . . 1@55 1 . . 1@85 . . . ."),
    ),
];

/// キックと同じ拍に音があるパターンか (4 小節版・未知の名前は true)
pub fn on_kick(clip: &str) -> bool {
    // 4 小節版 (`_f`)・セットアップの簡素版 (`_setup`、最後の小節は `_setup_f`) は元のパターンで判定する
    let base = clip.trim_end_matches("_f").trim_end_matches("_setup");
    BASS.iter().find(|x| x.0 == base).is_none_or(|x| x.2)
}

/// 長い音のパターン (reese など持続音のベースに合う)
pub fn legato(clip: &str) -> bool {
    matches!(clip, "bass_sus" | "bass_dot4")
}

/// ダンス系のイントロのベース (セットアップはこのリズムを主音で鳴らす)。以前は全曲 8 分裏 (`bass_off`) で、
/// 4 分間隔だけの刻みが曲頭の 16〜24 小節続いていた。ユーロビートは 8 分の裏打ちが様式なのでそのまま (ダブステップも変えない)。
/// 乱数は専用の系列 (他の選択を変えない)
pub fn intro_bass(p: &Plan) -> &'static str {
    let w = p.genre.rhythm.intro_bass;
    Rng::new(p.seed, "intro-bass").weighted(w)
}

/// 2 回目以降のドロップで時々使う密なパターン
fn dense(g: &'static GenreDef, main: &str) -> &'static str {
    let (a, b) = g.rhythm.dense;
    if main != a { a } else { b }
}

/// セクションのベースパターン
pub fn section_bass(p: &Plan, s: &Sec) -> &'static str {
    let mut rng = Rng::new(p.seed, &format!("bass{}", s.at));
    let g = p.genre;
    let main = p.kit.bass;
    match s.part {
        Part::Verse | Part::AMelo => rng.pick(g.rhythm.sparse),
        Part::ThemeA if s.idx == 0 => main,
        Part::ThemeB => {
            let alts: Vec<&str> = g
                .rhythm
                .sparse
                .iter()
                .copied()
                .filter(|x| *x != main)
                .collect();
            rng.pick(&alts)
        }
        // ビルドは時々 8 分のルート連打で押す (アシッドはそのまま)
        Part::Build | Part::BMelo if main != "bass_acid" && rng.chance(0.35) => "bass_pump",
        Part::Drop | Part::Riff | Part::ThemeA if s.idx > 0 && rng.chance(0.35) => dense(g, main),
        _ => main,
    }
}

/// コード名 (度数表記) の先頭のルート度数。臨時記号付き (`6b`・`4#` など借用和音) は None
pub fn root_degree(chord: &str) -> Option<i32> {
    let c = chord.split_whitespace().next()?;
    // 分数コードのベースは直前のベースに近いオクターブに置かれるので、度数の帯で近づくアプローチは使わない
    if c.contains('/') {
        return None;
    }
    let digits: String = c.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    if matches!(c[digits.len()..].chars().next(), Some('#' | 'b')) {
        return None;
    }
    digits.parse().ok()
}

/// セクションのベースを置く。4 小節ブロックの終わり (セクション最後のブロックを除く) では、確率で
/// 最後の 8 分を空けた 4 小節版にして、次の小節のコードのルートの 1 音下 (スケール上) からアプローチする。
/// 次のコードのルートが同じか、臨時記号付き・転調の直前なら 5 度で跳ねる
pub fn put_bass(b: &mut Builder, p: &Plan, s: &Sec, track: &str, at: u32, bars: u32) {
    if bars == 0 {
        return;
    }
    let pat = section_bass(p, s);
    let entry = BASS.iter().find(|x| x.0 == pat);
    let mut rng = Rng::new(p.seed, &format!("fill{}{track}", s.at));
    let p_fill = p.genre.rhythm.fill;
    let blocks = bars / 4;
    let use_fill = matches!(
        s.part,
        Part::Verse | Part::Drop | Part::Riff | Part::AMelo | Part::ThemeA | Part::ThemeB
    ) && blocks >= 2
        && entry.is_some_and(|e| e.3.is_some())
        && p.kime.is_none_or(|k| k < at || k >= at + bars)
        && rng.chance(p_fill);
    if !use_fill {
        b.put(track, pat, at, bars);
        return;
    }
    let (_, text, _, fill) = entry.unwrap();
    let name = format!("{pat}_f");
    let body = format!("{text} | {text} | {text} | {}", fill.unwrap());
    b.notes(&name, &body);
    let filled = (blocks - 1) * 4;
    b.put(track, &name, at, filled);
    b.put(track, pat, at + filled, bars - filled);
    for k in 0..blocks - 1 {
        let last = at + k * 4 + 3;
        approach(b, p, track, last, next_root(p, last));
    }
}

/// `last` 小節の次の小節でコードのルートが変わるなら、次のルートの度数 (同じ・臨時記号付き・転調の直前は None)
pub fn next_root(p: &Plan, last: u32) -> Option<i32> {
    let cur = root_degree(&p.chords[(last - 1) as usize]);
    let tgt = root_degree(&p.chords[last as usize]);
    let modulates = p.mod_at(last + 1).is_some();
    match (cur, tgt) {
        (Some(c), Some(t)) if c != t && !modulates => Some(t),
        _ => None,
    }
}

/// `last` 小節 (最後の 8 分を空けた版を置いた小節) の最後の 8 分に、次のルート `tgt` の 1 音下 (スケール上) からの
/// アプローチを置く。None なら 5 度で跳ねる
pub fn approach(b: &mut Builder, p: &Plan, track: &str, last: u32, tgt: Option<i32>) {
    let (_, octave) = b.defaults.get(track).copied().unwrap_or_default();
    let (clip, follow, transpose, octave) = match tgt {
        // 7, (主音の下の 7 度) を (t - 1) 度ずらす = 次のルートの 1 音下。次のコードのベースのオクターブ (12.6) に合わせる
        Some(t) => (
            b.notes("fill_bass_appr", ".:2. .:8 7,:8"),
            Follow::None,
            t - 1,
            octave + p.bass_oct_at(last as usize, 0),
        ),
        None => (
            b.notes("fill_bass_pop", ".:2. .:8 5:8"),
            Follow::Root,
            0,
            octave,
        ),
    };
    b.place(
        track,
        Placement {
            clip,
            at: Pos::bar(last),
            loops: 1,
            transpose,
            octave,
            follow,
            param: None,
            ahead: 0.0,
        },
    );
}

// ---------------------------------------------------------------------------
// 展開・ループの直前のリズム変化 (キックとコード)
// ---------------------------------------------------------------------------

/// リズム変化の種類: (名前, キック, コードのリズム (`C` を和音に置き換える))。どれも 1 小節
pub const ACCENTS: &[(&str, &str, &str)] = &[
    // 3-3-2 (付点 4 分 2 つ + 4 分)
    ("332", "x:4. x x:4", "C:8 .:4 C:8 .:4 C:8 .:8"),
    // 付点 8 分 (3+3+3+3+2+2)
    (
        "dot8",
        "x:8. x x x x:8 x",
        "C:16 .:8 C:16 .:8 C:16 .:8 C:16 .:8 C:16 . C:16 .",
    ),
    // 後半を 8 分で詰める
    ("8th", "x:4 x x:8 x x x", "C:8 .:8 C:8 .:8 C:8 C C C"),
    // 後半を 16 分の 3-3-2 で
    (
        "half332",
        "x:4 x x:8. x x:8",
        "C:8 .:8 C:8 .:8 C:16 .:8 C:16 .:8 C:8",
    ),
    // 後半 2 拍を抜く (次の頭を際立たせる)
    ("stop", "x:4 x .:2", "C:8 .:8 C:8 .:8 .:2"),
];

/// 展開の直前 (セクションの最後の小節) とループの直前 (8 / 4 小節ブロックの最後の小節) で、4 つ打ちのキックと
/// コード楽器を同じリズムの変化 (3-3-2・付点 8 分・8 分・後半抜き) にする。位置の重要度 (次がドロップ相当 >
/// 他の展開 > 8 小節 > 4 小節)・ジャンル・シードで有無と種類を変える。スネアのフィルがある小節では、後半が
/// 細かい変化 (8 分・16 分の 3-3-2) を避ける。サイドチェインはキックの音 (と、後で配置を写すゴーストキック)
/// から掛かるので変化に追従する。変えた小節の数を返す
pub fn accents(b: &mut Builder, p: &Plan) -> usize {
    let mut rng = Rng::new(p.seed, "accents");
    let mut roll_rng = Rng::new(p.seed, "accents-roll");
    let d = &p.genre.rhythm;
    let mut done = 0;
    for (i, s) in p.secs.iter().enumerate() {
        if !matches!(
            s.part,
            Part::Verse | Part::Drop | Part::Riff | Part::AMelo | Part::ThemeA | Part::ThemeB
        ) {
            continue;
        }
        let next = p.secs.get(i + 1).map(|x| x.part);
        for k in (3..s.bars).step_by(4) {
            let bar = s.at + k;
            let imp = if bar + 1 == s.end() {
                match next {
                    Some(Part::Drop | Part::Riff | Part::ThemeA | Part::ThemeB) => 3,
                    _ => 2,
                }
            } else if (k + 1) % 8 == 0 {
                1
            } else {
                0
            };
            let prob = [0.08, 0.3, 0.5, 0.6][imp] * d.accent_scale;
            // キメ・転調の直前の小節 (準備のコード・ライザー) は除く。漸進型・グルーヴ型のヴァースから山へは
            // スネアロールで入る (`dance_section` の最後) ので、キックの型を変えるのは半分に (別の系列で引く)
            let rolled = s.part == Part::Verse
                && imp == 3
                && matches!(
                    p.genre.form.shape,
                    super::form::Shape::Progressive | super::form::Shape::Groove
                )
                && roll_rng.chance(0.5);
            if p.kime == Some(bar) || p.mod_at(bar + 1).is_some() || !rng.chance(prob) || rolled {
                continue;
            }
            let fill = b
                .tracks
                .iter()
                .find(|t| t.name == "snare")
                .is_some_and(|t| {
                    t.clips
                        .iter()
                        .any(|c| c.clip == "fill" && c.at == Pos::bar(bar))
                });
            let mut kind = *rng.weighted(d.accents);
            if fill && matches!(kind, "8th" | "half332") {
                kind = "332";
            }
            let (_, kick, chord) = ACCENTS.iter().find(|a| a.0 == kind).unwrap();
            let kname = b.notes(&format!("acc_{kind}"), kick);
            // チップの主題の 4 つ打ちでないキック (`chip_kick`) も変える
            if !b.replace_bar("kick", bar, &kname, &["four", "chip_kick13", "chip_kick8"]) {
                continue;
            }
            done += 1;
            // コード楽器も同じリズムに (鳴っていれば)
            let cur = b
                .tracks
                .iter()
                .find(|t| t.name == "chords")
                .and_then(|t| {
                    t.clips
                        .iter()
                        .find(|c| c.param.is_none() && c.at.bar <= bar && bar < c.at.bar + c.loops)
                })
                .map(|c| c.clip.clone());
            // バッキングを定義したジャンルは、和音の型すべて (9 度を積んだ型は除く: 9 度を差し替える
            // `deephouse::safe_ninths` が名前で探すため) に掛ける
            let all = p.genre.backing.is_some();
            let cur = cur.filter(|c| {
                super::backing::ACCENT_CHORDS.contains(&c.as_str())
                    || (all
                        && !c.starts_with("fill")
                        && super::backing::voicing(b, c).is_some_and(|v| !v.contains('9')))
            });
            if let Some((cname, voicing)) =
                cur.and_then(|c| super::backing::voicing(b, &c).map(|v| (c, v)))
            {
                let name = b.notes(
                    &format!("acc_{kind}_{cname}"),
                    &chord.replace('C', &voicing),
                );
                b.replace_bar("chords", bar, &name, &[&cname]);
            }
        }
    }
    done
}

// ---------------------------------------------------------------------------
// ドラムの刻みの変種 (docs/sound_design.md「ドラムの刻みの変種」)
// ---------------------------------------------------------------------------

/// ドロップ・ヴァースのドラムの刻みの変種 (名前, ノート, 替える前の clip)。1 小節・16 分の格子。スウィングは `sound::groove` が掛け、強弱は書いた値を
/// `sound::expression` が保つ)
pub const DRUMS: &[(&str, &str, &str)] = &[
    // ハット (ドロップ): 拍頭を抜いた 16 分 (拍頭はキックに任せる) / ギャロップ (1 e . a) / 8 分 + 拍の最後の 16 分
    (
        "hat_skip",
        ".:16 x@60 x@90 x@60 . x@60 x@90 x@60 . x@60 x@90 x@60 . x@60 x@95 x@60",
        "sixteenths",
    ),
    (
        "hat_gallop",
        "x:16 x@60 . x@75 x x@60 . x@75 x x@60 . x@75 x x@60 . x@80",
        "sixteenths",
    ),
    (
        "hat_8_16",
        "x:16 . x@70 x@55 x . x@70 x@55 x . x@70 x@55 x . x@75 x@60",
        "sixteenths",
    ),
    // シンセウェーブの 2 小節周期の `sw_hat` の代わり (2 小節目の最後に 32 分のフリック)
    (
        "sw_hat_8_16",
        "x:16 . x@70 x@55 x . x@70 x@55 x . x@70 x@55 x . x@75 x@60 | x:16 . x@70 x@55 x . x@70 x@55 x . x@70 x@55 x . x:32@55 x@65 x@80 x@95",
        "sw_hat",
    ),
    // ハット (ヴァース): 8 分 + 小節の最後に 16 分の押し / 4 拍目の頭を抜いた 8 分
    (
        "hat_8_push",
        "x:8 x@70 x x@70 x x@70 x x:16@70 x@55",
        "eighths",
    ),
    ("hat_8_gap", "x:8 x@70 x x@70 x x@70 . x@75", "eighths"),
    // クラップ・スネア (2・4 拍は必ず残す): 4 拍目の前の 16 分の装飾 / 4 拍目の後の 16 分の装飾
    (
        "clap_push",
        ".:16 . . . x . . . . . . x@65 x . . .",
        "backbeat",
    ),
    (
        "clap_drag",
        ".:16 . . . x . . . . . . . x . x@60 .",
        "backbeat",
    ),
    // オープンハット: 2・4 拍の裏だけ (8 分裏の代わり。裏のオープンが型でないジャンルだけ)
    ("ohat_24", ".:8 . . x . . . x", "offbeat"),
    // パーカッション (各ジャンルの既定の型の対。差し替えで配置の長さが変わらないよう、元の型と同じ小節数)
    (
        "perc_house2",
        ".:16 . x . . . . x . . x . . . . x | .:16 . x . . . . x . . . . x . x .",
        "perc_house",
    ),
    // サイのトライバルの 16 分のシンコペーション (ハウスの型と同じ 2 小節)
    (
        "perc_house3",
        ".:16 . x . . x@70 . x . . x . x@70 . x . | .:16 . x . . x@70 . x . . x . x@70 . x .",
        "perc_house",
    ),
    (
        "perc_trance2",
        ".:16 . . x . . x . . . . x . . x .",
        "perc_trance",
    ),
    (
        "perc_tribal2",
        "x:16 . . x . . x . x . . x . . x .",
        "perc_tribal",
    ),
    (
        "perc_euro2",
        ".:16 . . . x . . x . . . . x . . .",
        "backbeat",
    ),
];

/// ジャンルごとの刻みの候補: [ドロップのハット, ヴァースのハット, クラップ / スネア, オープンハット, パーカッション]。
/// 先頭が従来の型で、差し替えるのは先頭の clip だけ。候補 1 つの所は型として固定 (ユーロビートのハット C C O -・
/// ニューディスコ・シンセウェーブの 2・4 拍だけのクラップ・ハウス / ディープハウス / ニューディスコ / トランス /
/// ユーロビートの裏のオープンハット)、
/// 空は既に曲ごとに選んでいるパーカッション
/// パターンの名前 (別名にしているのは、serde の derive が `&'static str` の欄を YAML から借りようとするのを避けるため)
pub type Name = &'static str;

pub type DrumChoices = [&'static [&'static str]; 5];

// 刻みの候補の組 (ジャンルのファイルの `drums`)
pub const HAT16: &[&str] = &["sixteenths", "hat_skip", "hat_gallop", "hat_8_16"];
pub const HAT8: &[&str] = &["eighths", "hat_8_push", "hat_8_gap"];
pub const CLAP: &[&str] = &["backbeat", "clap_push", "clap_drag"];
pub const OFF: &[&str] = &["offbeat"];
pub const OFF2: &[&str] = &["offbeat", "offbeat", "ohat_24"];
pub const KEEP: &[&str] = &[];
pub const BACK: &[&str] = &["backbeat"];

/// ドロップ (リフ) とヴァースのハット・クラップ / スネア・オープンハット・パーカッションの刻みを、曲ごとに部品ごとの
/// 乱数の系列 (`drum-groove-*`) で候補から選んで差し替える。2 回目以降のドロップは 3 割でハットを次の候補へ進める
/// (後半の山で刻みが変わる)。セットアップ・イントロ・ビルド・ブレイク・アウトロと、展開直前の変化・フィルの clip は
/// そのまま。候補は元の型と同じ小節数 (配置の長さを変えない)。編曲の最後 (`accents` とジャンル固有の差し替えの後) に呼ぶ
pub fn drum_grooves(b: &mut Builder, p: &Plan) {
    let Some(ch) = p.genre.rhythm.drums else {
        return;
    };
    let pick = |i: usize, key: &str| -> Option<&'static str> {
        (!ch[i].is_empty()).then(|| *Rng::new(p.seed, key).pick(ch[i]))
    };
    let hat16 = pick(0, "drum-groove-hat16");
    let hat8 = pick(1, "drum-groove-hat8");
    let clap = pick(2, "drum-groove-clap");
    let ohat = pick(3, "drum-groove-ohat");
    let perc = pick(4, "drum-groove-perc");
    let mut later = Rng::new(p.seed, "drum-groove-later");
    let mut drops = 0;
    // (開始, 終了, ドロップか, ハット)
    let mut secs: Vec<(u32, u32, bool, Option<&str>)> = vec![];
    for s in &p.secs {
        let (drop, h) = match s.part {
            Part::Drop | Part::Riff => {
                drops += 1;
                let h = match hat16 {
                    Some(h) if drops > 1 && later.chance(0.3) => {
                        let i = ch[0].iter().position(|x| *x == h).unwrap_or(0);
                        Some(ch[0][(i + 1) % ch[0].len()])
                    }
                    h => h,
                };
                (true, h)
            }
            Part::Verse => (false, hat8),
            _ => continue,
        };
        secs.push((s.at, s.end(), drop, h));
    }
    let backbeat = if p.genre.family == Family::Euro {
        "snare"
    } else {
        "clap"
    };
    let perc_from = p.kit.perc;
    for t in b.tracks.iter_mut() {
        let name = t.name.clone();
        for pl in t.clips.iter_mut().filter(|c| c.param.is_none()) {
            let bar = pl.at.bar;
            let Some(&(_, _, drop, h)) = secs.iter().find(|s| (s.0..s.1).contains(&bar)) else {
                continue;
            };
            let first = |i: usize| ch[i].first().copied();
            let to = match (name.as_str(), pl.clip.as_str()) {
                ("hat", c) if drop && Some(c) == first(0) => h,
                ("hat", c) if !drop && Some(c) == first(1) => h,
                (n, "backbeat") if n == backbeat => clap,
                ("ohat", "offbeat") => ohat,
                ("perc", c) if c == perc_from => perc,
                _ => None,
            };
            if let Some(to) = to {
                pl.clip = to.into();
            }
        }
    }
}
