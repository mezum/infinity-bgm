# ジャンルごとの構成 (展開) の雛形 (設計と下地)

ユーザーの要望: 「本来ジャンルごとに異なる曲展開が 1 つの画一されたフォーマットになっているので、それを各ジャンルで定義する形にしたい」。
仕様の見本は、音楽に詳しい別の AI の回答 6 回分 (30 ジャンル全部。ハウス・ディスコ系 → プログレッシブハウス・テクノ系 → トランス・
ハードダンス系 → ハードコア・ユーロビート系 → ベース・シンセ・チップチューン系 → Big Room・Electro House・Future House と全体のまとめ)。
回答の形は「ジャンルごとに 1〜3 の型 (割合つき)。各型はセクションの並びで、行ごとに呼び名・小節数の候補と割合・エネルギー 1〜5・
鳴っているもの / 抜けているもの・役割」と、固有のセクション、2 回目の変え方、長さの決まり。
6 回目の末尾の「9 つの型 (A〜I)」の表は相手のまとめで、ジャンルごとの表と合わない所がある (例: peak-time は表ではブレイクダウン +
ビルド + ドロップなのに漸進型に入っている)。**仕様として採るのはジャンルごとの表で、型の分類は参考**。設計も「型の enum を増やす」の
ではなく「ジャンルが雛形を宣言する」。

構成: 0. ユーザーの決定、1. 調査 (いまの共通の決め打ち)、2. 推奨の設計、3. 入れた下地 (出力不変)、4. 次の段、5. ユーザーに決めて
もらう点、6. 適用の手順と見積り。

## 0. ユーザーの決定 (2026-12-17)

1. **曲頭の導入 (setup) は全ジャンル 8 小節のまま、中身をジャンルが決める**。ドラムだけでは不自然なジャンル (eurobeat・future-bass・trap・
   melodic-dubstep・synthwave・chiptune ほか) は薄いパッド・アルペジオ・リフの断片を混ぜる。プレイヤー側の繋ぎは変えない。
2. **ドロップ直前の全体の無音は、ジャンルの表で 1 小節の無音が書かれているジャンルだけ 1 小節まで**。ほかは最長 2 拍のまま。全ジャンル
   共通の定数ではなくジャンルの宣言 (上限) にし、該当の検査も宣言から期待値を引く。
3. **以前のジャンルごとの回答と食い違うとき**: セクションの並び・小節数・型の割合は今回の構成の回答を優先。各セクションの中で何をどう
   鳴らすかは以前の回答で決めた実装を保つ。どちらにも当てはまらない食い違いだけ一覧にして聞く (5 章)。
4. **適用の順はいまとの差が大きい系統から**: uplifting・psytrance → trap・future-bass・melodic-dubstep → hard-techno・gabber・
   breakbeat-hardcore → 残り。1 系統ごとに main へ。

### 追加の決定 (2026-12-17、段 A の着手時)

5. **ジャンルの呼び名はアプリの表示だけ** (5 章の問 1 は A)。譜面 YAML の形は変えず、呼び名は追加の項目に入れる。この段では雛形の
   `name` を譜面のセクションの `label` (空なら書かない) に出す。アプリの表示は別の依頼。
6. **euphoric・rawstyle は今回の「アンチクライマックス → クライマックス」の割合 (約 85 %) にする** (問 3 は B)。以前の 30〜40 % と
   rawstyle の型の重みは上書き。適用はあとの段。
7. **割合が 100 % に足りない型は、書かれた型だけで正規化する** (問 2 は A。確定)。

## 1. 調査: いまの共通の決め打ち

### 1.1 構成の作り方

- `form::generate` が系統と `FormDef::shape` で 5 つの文法のどれかを呼ぶ: `dance` (break/drop。13 ジャンル)、`progressive` (7)、
  `groove` (6)、`song` (j-core。eurobeat は `euro`)、`chip` (chiptune)。ジャンルが変えられるのは確率の表 (`DanceForm`: 山の数の型 `Arc`、
  ヴァース・ビルドが 16 になる確率、谷の種類の重み、ダブルドロップ、落ちサビ…) だけで、**セクションの並びそのものは 5 つの関数に書かれている**。
- 曲頭は全曲 `Setup 8` + `Intro 0/8/16` (`head`)、最後は `Outro 8/16`。セクションは 8 / 16 / 32 小節だけ (`form.rs` の冒頭のコメント
  「開始小節は常に 8 の倍数 + 1」)。setup の中身は全曲ドラム + 主音のベース (`ending::dance_setup`・`chip_setup`)。
- 変奏 (`variations`) も共通: 2 回目以降の 16 小節のヴァースの前半を引き算 (`Var::Strip`)、ドロップの直前に 1/2 拍のギャップ
  (`Var::Gap`。漸進型・グルーヴ型は使わない。1 小節は以前の感想で外した)、フェイクドロップ (`Var::Fake`)。「2 回目は足し算」は書けない。
- 長さは 2:00〜5:00 に入るまで 60 回引き直す。ドロップは 4 回まで・曲の半分までの縛りもここ。

### 1.2 `Part` を見て分岐している所

`Part` は 14 種 (Setup・Intro・Verse・Build・Drop・Break・Outro・Riff・AMelo・BMelo・ThemeA・ThemeB・Bridge・Quiet)。
譜面の `SectionKind` (7 種) へは `Sec::kind` で写す。`.part`・`SectionKind::` を読む箇所は std でおよそ 150、ジャンルの crate で 130
(26 ファイル。フック `verse`・`drop`・`build`・`rework` の中)。主な読み手:

| 読み手 | 場所 | Part で決めていること |
|---|---|---|
| 編曲 (どのトラックが鳴るか) | `compose.rs` の `dance_section` (Part ごとの match)、`chip_section`、`ending::dance_setup`・`dance_intro`・`dance_outro` | **鳴るトラックは Part で固定**。Verse = キック・バックビート・8 分ハット・ベース・コード・パッド、Drop = 全部 + 後半からパーカッション・アルペジオ、Break = パッド (+ pad2・ゴーストキック)、Build = ロール・ライザー・キックのフェードイン、Quiet = キック・ベース抜き、Bridge = ハーフタイム。ジャンルの差はフック (`hooks.*`) と `ArrangeDef` の旗だけ |
| 旋律 | `compose_melody` | Drop = 主題、Break = 主題の倍の音価、Quiet = 鍵盤の主題、Build・Bridge = プリコーラス、歌もの型の Verse = A メロ、Intro/Outro の型で断片 |
| 和声 | `plan` (転調の場所)、`progs`、`harmony::builds`、`inversion::grammar` | 上げる転調は最後の Drop (チップは ThemeA)、一時転調は Break (ユーロは Bridge・Quiet、チップは ThemeB)、ビルドの進行 |
| 変わり目 | `transition.rs` (約 20 箇所)、`fills`、`rhythm::accents`・`drum_grooves` | 前後の Part の組で効果音の重み (`importance`)、Drop/Riff の前のフィル |
| ギャップ | `form::gaps`・`variations` | 次が Drop のセクションの最後 1/2 拍 |
| 山・クライマックス | `grid::mark_climax`、`climax_block`、`climb_last_drop`、`backing.rs`、`stats.rs` | 最後の Drop (kind) が最も厚く・高い |
| 漸進型・グルーヴ型の 4 小節ロール | `dance_section` の最後 | Verse/Break の次が Drop で 8 小節以上 |

### 1.3 8 / 16 / 32 小節の前提

std で小節数を 8・16 と比べる・8 を足す箇所は約 40。主なもの:

- `fills`: 8 小節ごと (`s.at + 7`) の最後の小節にフィル。Drop の 2 発目のクラッシュ (`a + 8`)、パーカッションは後半 8 小節から
  (`n > 8`)、`Var::Strip` は前半 8 小節、ビルドのロールは最後の `min(n, 8)` 小節、フェイクドロップは 8 小節。
- 検査: `four_bar_grid` (セクション頭・長さが 4 の倍数、**アウトロの終わりが 8 の倍数**)、`outro_ends_on_phrase` (アウトロ 4 の倍数)、
  `generate_roundtrip_and_structure` (setup が 1 小節目から 8 小節・アウトロ 4〜16 小節)、`form_energy_curve` (ギャップは 16 小節より後・
  アウトロの 8 小節より前、**ジャンルごとに `Arc` が 4 種以上**、最後の山が最も厚い)。

### 1.4 4 小節のセクションを入れると壊れる所

- `four_bar_grid` の「アウトロの終わりが 8 の倍数」: 4 小節のセクションが奇数個あると落ちる (4 の倍数に緩める)。
- 主題 (8 小節) を 4 小節の Drop/Break に置く所 (`mel.add` の長さ・主題の単位)、和声の素材 (8 小節単位の `cycle`・`stretch`) は未確認。
- `fills` は 4 小節のセクションでは鳴らない (8 小節目が無い)。漸進型の 4 小節ロールは `n >= 8` で付かない。
- 4 小節の Build は `roll(b, 4)` で作れるが、キックのフェードイン・ライザーの長さは試していない。

### 1.5 回答から出てきた、いまの仕組みで書けないもの

| 項目 | ジャンル | いま |
|---|---|---|
| 小節数の候補と割合 (16 が 7 割・32 が 3 割) | 全部 | 確率は数種類だけ (`verse16`・`build16`・`outro16`) |
| セクションごとの鳴らす役・抜く役 (キックだけ抜く、ベース抜きのストリップ、リードを抜いたテック・ドロップ、音数を削る big room のドロップ 1) | minimal・tech-house・uplifting 型 2・big-room ほか | Part で固定 |
| 山が 1 つだけ・ヴァースが無い・ビルドなしでループ | prog-house 型 1・uplifting・hard-techno・trap 型 2 | 文法が山 2 つ以上・ヴァースから |
| ブレイクダウンを前半 (静) と後半 (昇華) の 2 セクションに | uplifting | 1 つの Break |
| 4 小節のセクション (ビルド・キック抜き・イントロ・アウトロ) | hard-techno (6 割)・gabber (7 割)・breakbeat-hc・acid-techno・synthwave・chiptune・eurobeat ほか 2 割 | 不可 |
| 最後の 1 小節だけキック抜き・ビルド末の 1 小節や 2〜4 拍の無音 + ワンショット | peak-time・psytrance・big-room・future-bass・trap・melodic-dubstep・rawstyle・future-house | ギャップは最長 2 拍 |
| 2 回目以降のビルドの縮め方・ビルドの有無が型ごとに違う (piano-house はビルドあり、prog-house 型 2 は無し) | 多数 | 文法 (shape) ごとに固定 |
| 1 セクションの前半 / 後半で中身を変える (2 回目のドロップの作り変え・後半 16 小節だけ足す) | melodic-dubstep・future-bass・trap・big-room・electro-house | 前半 8 小節の引き算 (`Strip`) だけ |
| ドロップの途中でキックの音色を 4〜8 小節ごとに切り替え、キックの型の切り替え (ブレイクビーツ ↔ 4 つ打ち) | rawstyle・breakbeat-hc | ジャンルのフックで個別 |
| フィルターを 16〜32 小節かけて開く・マスター全体の LPF | deep-house・french-house・prog-house | イントロの型 `FilterOpen`、ビルドのパッドの掃引だけ |
| キックの連打のビルド・タムロールのビルド | gabber・synthwave | ビルドはスネアロール (rawstyle はキックのロールを個別に) |
| setup がドラムだけでは不自然 | eurobeat・future-bass・trap・melodic-dubstep・synthwave・chiptune (uplifting・psytrance も薄く混ぜる方がよい) | 全曲ドラム + 主音のベース |
| アウトロ 4 小節のカットアウト・フェードアウト | eurobeat・chiptune・synthwave | アウトロは 8/16 とその型 (`OutroKind`) |
| 同じリフのセクションが何度も戻る、部分列の繰り返し (A2 → B2 → サビ2) | eurobeat・j-core | `euro` の中に固定 |

## 2. 推奨の設計: ジャンルが「重みつきの雛形の一覧」を宣言する

### 2.1 形

回答の表の 1 行 = `FormSec`、1 つの型 = `FormTemplate`。ジャンルは `GenreDef::form_templates` に並べる (空なら今の文法のまま)。

```rust
pub struct FormTemplate { pub weight: f64, pub arc: Arc, pub secs: &'static [FormSec] }
pub struct FormSec {
    pub part: Part,                       // 既存の処理がどれとして読むか (2.2)
    pub name: &'static str,               // ジャンルの呼び名
    pub bars: &'static [(u32, f64)],      // 小節数の候補と重み
    pub energy: (u8, u8),                 // エネルギー 1〜5 (下限, 上限)
    pub plays: Option<&'static [Role]>,   // 鳴らす役 (None = Part の既定の編曲)
    pub gap: f64,                         // 次がドロップのとき最後を無音にする確率
    // 次の段で足す (4 章): gap_beats、half、tricks
}
pub enum Role { Kick, Bass, Hat, Clap, Chords, Lead, Arp, Fx }
```

- **並びは表をそのまま写す**。setup 8 小節だけは自動で頭に付く (決定 1。中身は 2.4)。
- **2 回目の変え方は別の行として書く**: 「グルーヴ A / グルーヴ B」「メイン A / メイン B」は別の行なので、2 回目の行の `plays` (足す役)
  と演出で表す。共通の変奏の規則 (`variations`) は雛形のジャンルでは使わない。
- **1 行の中の前半 / 後半** (big-room のドロップ 2「前半はドロップ 1 と同じ、後半 16 小節で足す」、melodic-dubstep のドロップ 2「前半は
  グロウル主体、後半はメロディック」) は次の段で `half: Option<Half>` (`Half { plays, tricks }` = 後半 (候補が 32 小節なら後半 16) の差分)
  を足す。行を 2 つに割らないのは、表の 1 行 = 1 つの山 (Drop の回数・最後の山の判定・転調の位置) を保つため。
- **複合のセクション・部分列の繰り返し** (A2 → B2 → サビ2、eurobeat のリフの再演) は行を展開して書く。省略されることがある行は、
  省略した型を別の雛形にして重みで分ける (行ごとの省略の確率は作らない)。
- **固有の演出** は次の段で `tricks: &'static [Trick]` を足す (例: `FilterOpen { bars }`、`KickOut { last_bars }`、`KickRoll`、`TomRoll`、
  `FadeOut`、`KickSwitch { every }`、`Beat(Breaks | Four)`)。演出は適用の順 (6 章) で要るものから足す。
- `FormSec::DEFAULT` を `..` で使って書くので、後から項目を足してもジャンルの雛形はそのまま通る。
- `FormDef` ではなく `GenreDef` に置く: ジャンルの crate の `FormDef` は `..DEFAULT` で終わっていない (29 ファイル)。`GenreDef` は全ジャンルが
  `..GenreDef::DEFAULT` で終える。雛形のあるジャンルでは `FormDef` の `shape`・`dance`・`intro`・`gap`・`valleys` は使わない
  (`intros`・`outros`・`gap_fills`・`long_swell` は引き続き使う)。

### 2.2 既存の `Part` との対応

雛形の行は必ず既存の `Part` を 1 つ持ち、旋律の置き方・ビルド・ギャップ・転調・変わり目・検査は今まで通り `Part` で読む。
新しい `Part` は作らない (作ると 1.2 の 280 箇所すべてに分岐が要る)。違いは `plays`・`half`・演出で付ける。

| 回答の呼び名の例 | Part | 既存の処理での読まれ方 |
|---|---|---|
| グルーヴ・イン、イントロ、ローリング・イントロ、キック・イン、ミッドイントロ | Intro | `ending::dance_intro` (イントロの型)。旋律は Teaser のときだけ |
| ベース・イン、グルーヴ A、ドライビング、ヴァース、マイクロ・レイヤー、テクスチャ積層 | Verse | 主題なし (歌もの型は A メロ) |
| エレメント・イン、グルーヴ B、メイン、ドロップ、クライマックス、サビ、リエントリー、アンチクライマックス、テック・ドロップ | Drop | 主題・山 (最後の Drop が最も厚い・高い)・上げる転調の場所 |
| ミニ・ブレイク、ブレイクダウン (前半)、ストリップ、キック・ドロップ、ショート・ブレイク | Break | キック抜き・主題の倍の音価・一時転調の候補 |
| ブレイクダウン (後半: 昇華)、落ちサビ、ピアノ・ブレイク (主題を鍵盤で) | Quiet | キック・ベース抜きで主題 |
| ビルド、ロング・ビルド、ショート・ビルド、プリ・ブレイク (ライズ)、ストップ & ビルド、B メロ | Build (歌もの型は B メロ) | ロール・ライザー・ギャップの前 |
| ブリッジ (コードが変わる間奏) | Bridge | ハーフタイム・新しい進行 |
| アウトロ、ストリップ・アウト、クールダウン | Outro | `ending::dance_outro` |

「キックを残したストリップ」(tech-house の 2nd ストリップ、detroit のストリップ) は Verse + `plays`、「キックだけ抜く」(minimal) は
Break + `plays` (ベース・ハットを残す) のように、**近い Part を選んで `plays` で差を付ける**。決定 3 により、各セクションの中身 (euphoric の
アンチクライマックス、rawstyle のスクリーチ、eurobeat のリフの編曲など) は今のフックの実装をそのまま使い、雛形は並び・小節数・割合と
`plays` だけを決める。

### 2.3 ジャンルの呼び名

`FormSec::name` に持つ。譜面 YAML の `sections[].name` は今は英語の Part 名 (`drop 2` など。検査・DJ の繋ぎが読む) なので、
出すかどうかは問 1。

### 2.4 決まりとの関係

- 曲の長さ 2:00〜5:00: `from_templates` が今と同じく 60 回引き直し、収まらなければ 3:00 に最も近いもの。`check_templates` がテンポの範囲の
  両端で「最短〜最長の組み合わせが 2:00〜5:00 にかかる」ことを見る。
- **setup 8 小節 (決定 1)**: 雛形には書かず自動で付ける。中身は `GenreDef::setup: SetupKind` (`Drums` (既定・今の中身) / `Pad` / `Arp` /
  `Riff`) で選ぶ。混ぜるのは薄い断片で、繋ぎ (`After`・`Link`) が読む setup の長さ・位置は変えない。雛形の有無に関係なく使える
  (雛形を持たないジャンルにも効く)。
- **ドロップ直前の無音 (決定 2)**: 上限は `GenreDef::silence_max: u8` (拍。既定 2、1 小節を許すジャンルは 4)。行ごとの長さの候補は
  `FormSec::gap_beats: &[(u8, f64)]` (既定は今の 1/1/2/2) で、`check_templates` が上限を超える候補を弾く。1 小節の無音もギャップの仕組み
  (直接音を止め、余韻・フィル・ワンショットを残す) のまま長くする。`form_energy_curve` などのギャップの検査は `silence_max` から期待値を引く。
  1 小節を許すのは、ジャンルの表に 1 小節の無音が書かれているもの: big-room・psytrance・rawstyle・future-bass・trap・melodic-dubstep・
  peak-time・future-house (ビルドの「最後の 1 拍〜1 小節を無音に」)。electro-house (「無音ストップ」の長さが書かれていない)・
  uk-hardcore (「1〜2 拍」)・euphoric (「1〜2 小節のキック抜き」は無音ではない) は 2 拍のまま。
- 転調はセクション頭: 今の仕組み (最後の Drop の頭で上げる、Break の頭で一時転調) のまま。j-core の大サビの半音上げは `Lift::Last`。

### 2.5 共通の検査がジャンルの宣言から期待値を引く形

`Sec::tpl` (雛形の行) を検査が読む。

- `form_energy_curve`: 雛形のジャンルは「最後の山が最も厚い」の代わりに、**宣言のエネルギーの順に密度が並ぶこと** を見る
  (エネルギーの下限が別の行の上限より高い組で、密度が 0.25 トラック以上逆転しない曲が 9 割)。hard-techno の「終始 4〜5」は比べる組が
  少なくなるだけで通る。`Arc` が 4 種以上の要件は「宣言した雛形がどれも出る」に替える。
- `climax_alignment`・`melody_quality` の「最後の Drop が最も厚く・高い」は、最後の Drop の行のエネルギーが最大のときだけ見る
  (今の手書きの `ANTI_END` を宣言から引ける)。
- `plays` は「`plays` に無い役のトラックがそのセクションで鳴らない」を検査で固定する。ギャップの長さは `silence_max` 以下。

### 2.6 WASM 化との相性

雛形は `&'static` の値だけ (関数を持たない) なので、ジャンルの crate が構成を全部持ち、std は読むだけになる。WASM の境界では
雛形をそのままシリアライズして渡せる (データのジャンルの YAML にも `leak` の `plain!` で載る)。今の 5 つの文法は、雛形を持たない
ジャンルの既定として std に残し、全ジャンルが雛形に移ったら消せる。

### 2.7 deep-house の宣言の例 (回答 1 回目の型 1 をそのまま)

```rust
const S: FormSec = FormSec::DEFAULT;
form_templates: &[FormTemplate {
    weight: 0.8,
    arc: Arc::Two,
    secs: &[
        FormSec { part: Intro, name: "groove in", bars: &[(16, 1.0)], energy: (2, 2),
                  plays: Some(&[Kick, Hat, Chords]), ..S },
        FormSec { part: Verse, name: "bass in", bars: &[(16, 0.5), (32, 0.5)], energy: (3, 3),
                  plays: Some(&[Kick, Bass, Hat, Clap, Chords]), ..S },
        FormSec { part: Drop, name: "elements in", bars: &[(16, 0.5), (32, 0.5)], energy: (4, 4),
                  plays: Some(&[Kick, Bass, Hat, Clap, Chords, Arp, Lead]), ..S },
        FormSec { part: Break, name: "mini break", bars: &[(8, 0.5), (16, 0.5)], energy: (2, 2),
                  plays: Some(&[Chords, Fx]), ..S },
        FormSec { part: Drop, name: "groove B", bars: &[(32, 1.0)], energy: (4, 5), ..S },
        FormSec { part: Outro, name: "strip out", bars: &[(16, 1.0)], energy: (2, 3),
                  plays: Some(&[Kick, Bass, Hat, Clap]), ..S },
    ],
}],
```

回答 1 回目は小節数の割合が無いので「16 または 32」は 5 割ずつ (憶測)。型 1 の約 80 % の残りは書かれていない (問 2)。
固有の「フィルター・オープン (16〜32 小節)」は次の段の `Trick::FilterOpen`。この雛形は検査の中の仮のジャンル定義として
`crates/compose/src/compose/tests/structure.rs` の `form_template` に入れてあり、譜面が作れることを確かめた。

## 3. 入れた下地 (出力不変)

| 変更 | 場所 | 中身 |
|---|---|---|
| 型の追加 | `crates/compose-std/src/compose/form.rs` (末尾に追記) | `Role`・`FormSec` (+ `DEFAULT`)・`FormTemplate`・`Templated`、`from_templates` (雛形を重みで選び、行ごとに小節数を引き、`gap` の確率で `Var::Gap(1/2)`、2:00〜5:00 まで 60 回引き直し)、`check_templates` (系統はダンス系だけ・最後はアウトロ・Drop が 1 つ以上・Setup/ThemeA/B は不可・小節数は 8/16/32 と正の重み・エネルギー 1〜5・gap は次がドロップの行だけ (イントロ不可)・テンポの両端で長さが入る) |
| 項目の追加 | `GenreDef::form_templates` (既定 `&[]`) | 空のジャンルは今まで通り |
| 項目の追加 | `Sec::tpl` | 雛形の行 (setup と雛形の無いジャンルは None) |
| **既存の関数の書き換え (1 箇所)** | `compose.rs` の `plan` | `form::generate` の呼び出しを「雛形が空なら `generate`、あれば `from_templates`」の分岐にし、`Sec` に `tpl` を入れる。乱数の系列 (`form`) は同じ。雛形の無いジャンルは同じ値になる |
| 検査 | `crates/compose/src/compose/tests/structure.rs` の `form_template` | `form_templates_check` (全ジャンルの雛形が通る (今は 0 個)・試験用の deep-house の雛形が通る・壊した雛形を弾く)、`form_template_compose` (試験用の雛形 (2.7) で 8 曲: 並びが雛形どおり・頭に setup 8・小節数は候補のどれか・2:00〜5:00・YAML 往復・決定的・小節数を引いている)。Drop 32・Verse 32 でも譜面が作れる |

`plays`・`energy`・`name` はまだどの処理も読まない (次の段)。

## 4. 次の段 (適用の順に合わせた切り分け)

各段は「出力不変の下地 → 値」の 2 段。段の中の項目は、その系統の適用の前に要るもの。

**段 A (uplifting・psytrance の前)**
1. `plays` を読む: 編曲の後に `plays` に無い役のトラックを `form::cut` で抜き (旋律は `emit_melody` で置かない)、`plays` にあって Part の
   既定に無い役を足す (Part ごとの役の既定のパターン。例: Break に Bass・Hat)。役とトラックの対応 (Kick = kick・kick_sc、
   Bass = bass・sub・tri、Hat = hat・ohat・shaker・perc、Clap = clap・snare のバックビート、Chords = chords・pad・pad2・keys、
   Lead = lead と写し・vox、Arp = arp、Fx = riser・crash・fall・fx_*)。
2. 検査を宣言から引く (2.5)。
3. setup の中身 (`GenreDef::setup`、決定 1)。
4. 無音の上限 (`GenreDef::silence_max`・`FormSec::gap_beats`、決定 2)。psytrance のストップ & ビルドの「最後の 1 小節の無音 + FX 1 発」。
5. 山が 1 つ・ヴァースが無い雛形 (今の `from_templates` で書ける。検査の `Arc` 4 種の要件を外す所だけ)。
   psytrance の「4 小節のストップ」(2 割) は段 C までは 8 小節に寄せる。

**段 B (trap・future-bass・melodic-dubstep の前)**
6. `half` (1 行の前半 / 後半の差分)。2 回目のドロップの作り変え (リズム・音色の差し替えはジャンルのフックが `Sec::tpl` を見て行う)。
7. trap 型 2 (ビルドなしのループ) はそのまま書ける。4 小節のビルド (2 割) は段 C まで 8 小節に寄せる。

**段 C (hard-techno・gabber・breakbeat-hardcore の前)**
8. 4 小節のセクション (1.4: `four_bar_grid` の終わりを 4 の倍数に、旋律・和声の単位、フィル・ロール・ライザーの長さ)。
9. `tricks` のうち `KickRoll`・`KickOut`・`Beat(Breaks | Four)` (キックの型の切り替え)・`KickSwitch` (rawstyle は残りの段で)。

**残りの段**
10. `tricks` の残り (`FilterOpen`・`TomRoll`・`FadeOut`)、アウトロ 4 小節のカットアウト、呼び名の表示 (問 1)。
11. ダンス系以外 (`Family::Euro`・`Family::Chip`) の雛形 (`chip_section`・`euro` の Riff/AMelo/BMelo/ThemeA/B)。chiptune の 4 小節イントロ。
12. データのジャンルの YAML に `form_templates` を足す (`leak` の `plain!` に `Role` など)。

段 A は入れた (7 章)、段 B も入れた (8 章)。1 の「足す」はキック抜きの Part (Break・Quiet) のキックだけで、ほかの役は足さない (次の段)。

## 5. ユーザーに決めてもらう点 (問 1〜3 は 0 章の 5〜7 で決定済み)

**問 1. ジャンルの呼び名 (グルーヴ・イン、アンチクライマックス、サブリフ…) を出すか** (いま: 譜面もアプリも英語の Part 名)
- (推奨) A. アプリの表示だけジャンルの呼び名、譜面 YAML の `sections[].name` は今のまま (検査・繋ぎが読む名前を変えない)
- B. 譜面 YAML もジャンルの呼び名にする
- C. 出さない

**問 2. 回答の割合が 100 % に足りない型 (deep-house の型 1 が約 80 %、big-room 型 1 約 90 % など、残りの型が書かれていない) の残り**
(いま: 全曲が今の文法)
- (推奨) A. 書かれた型だけで 100 % にする (重みを正規化。今の文法は使わない)
- B. 残りの割合は今の文法 (`groove` など) で作る

**問 3. 決定 3 で割り切れない食い違い** (型の割合は今回優先だが、その割合が以前の回答で「何をどう鳴らすか」として決めたものと重なる):

| ジャンル | 以前に決めたこと | 今回の構成の回答 |
|---|---|---|
| euphoric | 1 回目のドロップをアンチクライマックスにする曲は全曲の 30〜40 % (docs/genres/euphoric.md 11.5) | 「アンチクライマックス → クライマックス」が型 1 で約 85 % |
| rawstyle | 構成の型の重み: クライマックスなし 0.2・後半型 0.4・前半型 0.2・前後型 0.2 (rawstyle.md 11.6、ユーザーの決定) | 型 1 (約 85 %): アンチクライマックス 1 → ブレイク → アンチクライマックス 2 (またはメロディック) |

- (推奨) A. 以前の割合を保つ (アンチクライマックスにするかどうかは「中身」とみなす。雛形は並びと小節数だけ)
- B. 今回の割合にする (euphoric は約 85 % がアンチクライマックスで始まる、rawstyle は後半型が中心)
- C. ジャンルごとに別々に決める

## 6. 適用の手順と見積り (決定 4 の順)

各系統で共通の手順 (`crates/genres/<id>` と `docs/genres/<id>.md` だけ。std はその前の段で入れる):
1. 回答の表を `docs/genres/<id>.md` に新しい章として全文載せる (割合の書かれていない候補は憶測と書く)。
2. 表を `form_templates` に写す (2.7 の形。呼び名 → Part は 2.2、中身は今のフックのまま (決定 3))。
3. 雛形の検査 (`<id>_spec`): 並び・小節数・鳴る役・エネルギーの順。ダイジェストを bless (そのジャンルだけ変わる)。
4. 共通の検査に当たったら、基準を緩める前に宣言との食い違いを見る。1 系統ごとに main へ。

| 順 | 系統 | 前に要る段 | 見積り |
|---|---|---|---|
| 1 | uplifting・psytrance | 段 A (std 1 担当、1 日) | ジャンル 1 担当ずつ並列で半日。uplifting はブレイクダウン前半 (Break) + 後半 (Quiet)、山 1 つ。psytrance は 1 小節の無音とリエントリー、型 2 はブレイクなし |
| 2 | trap・future-bass・melodic-dubstep | 段 B (半日) | 3 担当並列で半日。2 回目のドロップの前半 / 後半、setup の中身 (段 A で入れたもの) |
| 3 | hard-techno・gabber・breakbeat-hardcore | 段 C (4 小節のセクションが重い。1〜1.5 日) | 3 担当並列で半日〜1 日。breakbeat-hc のキックの型の切り替えが重め |
| 4 | 残り 22 ジャンル (ハウス系 6・テクノ系 4・トランス / ハード系 3・ハードコア 3・big-room 系 3・synthwave・eurobeat・chiptune) | 残りの段 (演出・Euro/Chip の雛形。1〜1.5 日) | 1 ジャンル 1〜2 時間、3 担当並列で 2〜3 日 |

合計: 共通の段 3.5〜4.5 日 + ジャンル 3.5〜5 日。共通の段とジャンルは系統ごとに交互に進むので、系統 1 が聴ける形で main に入るのは
段 A の後の 1.5 日目。

## 7. 結果: 段 A と uplifting・psytrance (2026-12-17)

### 7.1 段 A (std。雛形の無いジャンルの出力は不変)

- `FormSec::plays` を読む (`form::apply_plays`、`Role::of` でトラック名 → 役): `plays` を持つ行のセクションで、そこに無い役のトラックの
  音の配置を抜く。キック抜きの Part (Break・Quiet) で `plays` に Kick があれば 4 つ打ちを足す。ほかの役は足さない (ponytail のコメント)。
- setup の中身 (`GenreDef::setup: SetupDef { pad, bass }`、既定はドラムだけ = 今まで): `bass` は主音のベースを薄く始めて膨らませる
  (`SetupBass::Swell`。前の曲の尾に重ねる繋ぎでは今まで通り)、`pad` は後半 4 小節に薄いパッド (カットオフ 400 で閉じたまま)。
- 無音の上限 (`GenreDef::silence_max`、既定 2 拍) と、行ごとのストップの拍数の重み (`FormSec::gap_beats`、空なら今の 1/1/2/2 拍)。
  `check_templates` が 1〜min(上限, 4) 拍を確かめる。検査 (`gaps_and_half_time_are_short`) は上限を宣言から引く。
- 検査を宣言から引く: `form_energy_curve` は雛形のジャンルで「カーブの型 = 宣言した雛形の型」「宣言のエネルギーが 2 段以上違う組で、
  密度 (鳴るトラックの数) が 0.25 以上逆転しない曲が 9 割以上」、`forms_variety_and_length` のイントロの長さ 3 種は雛形の無いジャンル
  だけ、`setup_percussion_and_bass` は `setup.pad` のジャンルで後半のパッドを許す。新しい検査 `form_templates_followed` (60 曲):
  並び・小節数が宣言のどれか・`label` が呼び名・雛形の割合が重みから 0.15 以内。
- 譜面のセクションに `label` (雛形の呼び名。空なら YAML に書かない。決定 5)。
- 32 小節のドロップは 16 + 16 の 2 セクションにする (`from_templates`)。今の「ダブルドロップ」の仕組み (2 つ目で厚くする・uplifting の
  17 小節目からのライド・クライマックスの頂点) がそのまま 32 小節の山に効く。

### 7.2 数えた値 (`form_templates_followed`、60 曲ずつ)

| ジャンル | 雛形 (重み → 出た割合) | 曲の長さ (最短・中央・最長) |
|---|---|---|
| uplifting | 型 1 Epic 0.80 → 0.78、型 2 Two 0.20 → 0.22 | 198・262・298 秒 |
| psytrance | 型 1 Two 0.80 → 0.67、型 2 (レイヤー C 32) 0.16 → 0.23、型 2 (レイヤー C 16) 0.04 → 0.10 | 180・285・297 秒 |

psytrance の型 1 が重みより少ないのは、5:00 に入らない組 (32 小節の行が多い) を引き直すため (型 1 は 8 行で長い)。

セクションの長さの分布 (行: 小節数: 曲数):

- uplifting 型 1: ローリング・イントロ 16:32・32:15 / ドライビング 16:12・32:35 / ブレイクダウン前半 16:32・32:15 / 後半 8:17・16:30 /
  ビルドアップ 8:29・16:18 / クライマックス 16:14・32:33 / クールダウン 16:47
- uplifting 型 2: テック・イントロ 16:11・32:2 / ドライビング & アシッド 16:2・32:11 / ブレイクダウン 16:6・32:7 / ビルドアップ 8:10・16:3 /
  クライマックス 16:2・32:11 / テック・ドロップ 8:1・16:12 / アウトロ 16:13
- psytrance 型 1: イントロ・グラインド 16:29・32:11 / テクスチャ積層 A 16:7・32:33 / ミニ・ブレイク 8:34・16:6 / リエントリー 16:6・32:34 /
  テクスチャ転換 16:35・32:5 / ストップ & ビルド 8:40 / ドロップ B 16:12・32:28 / アウトロ 16:40
- psytrance 型 2 (2 つの雛形の合計 20 曲): ディープ・イン 16:4・32:16 / レイヤー A 16:4・32:16 / フィルタ・ディップ 8:3・16:17 /
  レイヤー B 16:7・32:13 / レイヤー C 32 (ヴァース 16 + アウトロ 16):14・16 (アウトロだけ):6

### 7.3 表から外した所 (憶測・次の段)

- アウトロの 32 小節 (uplifting 3 割・2 割、psytrance 2 割) は 16 に寄せた (`check_templates` のアウトロ 16 小節まで。今の終わり方の決まり)。
- psytrance のストップ & ビルドの 4 小節 (2 割) は 8 に寄せた (段 C)。無音の拍数の重み 4 拍 5 割・3 拍 2.5 割・2 拍 2.5 割は憶測。
- setup の「フィルターをかけたローリングベース」は音量の膨らみ (Swell) で近づけた (フィルタは次の段)。

### 7.4 psytrance の 2 問の決定 (2026-12-17)

- 型 2 は表どおりビルドなし。共通の `melody_quality` の音価の種類の下限は「選ばれた雛形にビルドの行が無い曲」だけ 2 (宣言から引く)、
  `break_build_kick_fade` の「ブレイク明けのビルド」は宣言にブレイク → ビルドの並びがある雛形のジャンルだけ。
- 左右の広がりは、表の音 (スウィープ・FM のクリック・ズワップ) を層を積むヴァースに足して直し、`stereo_width_and_mono` の psytrance
  だけの仮の下限を外した (共通の -10.5 dB)。決定 3 の「中身は以前の実装」から外れるのはこの点だけ (ユーザー了承)。
  詳細と数えた値は docs/genres/psytrance.md 4.4。
- 描画の乱数をトラックの名前から決める直しはしない (ユーザーの決定)。足すトラックは並びの最後に置く。

## 8. 結果: 段 B と trap・future-bass・melodic-dubstep (2026-12-17)

### 8.1 段 B (std。雛形の無いジャンルと uplifting・psytrance の出力は不変。ダイジェストで確かめた)

- `FormSec::half: Option<Half>` (`Half { plays }`): 行の後半の差分。前半は行の `plays`、後半は `Half::plays` (None は Part の既定の
  編曲)。半分は行の小節数の半分 (32 小節の行は 16 + 16 のセクションの境目、16 小節の行は 9 小節目)。`check_templates` は `half` を
  16 小節以上の行だけに許す。
- `form::row_span`・`form::half_of`: セクションの属する行の (頭, 後半の頭, 終わり)。ジャンルのフックが作り変えの前半 / 後半を読む
  (リズム・音色の差し替えはジャンルの側。2.1 のとおり std は役の抜き差しだけ)。
- `apply_plays` は前半 / 後半で別の `plays` を読む。3 連を含む 1 小節の型 (ハットのロール) は長さが浮動小数の誤差で整数の小節に
  ならず `cut` が残していたので、区間に収まる 1 回の配置も外す (`plays` の抜けの修正。uplifting・psytrance の譜面は変わらなかった)。
- `Role::of`: `wall` (melodic-dubstep の和音の壁) を和音 (`Chords`) に。
- 「足す」側 (`plays` にあって Part の既定に無い役を足す) は入れていない: 3 ジャンルとも既存の部品の抜き差しとジャンルのフックで
  足りた (ponytail。要る系統で足す)。

### 8.2 3 ジャンル (詳細は各ジャンルの文書)

| ジャンル | 雛形 (重み → 60 曲で出た割合) | 曲の長さ (最短・中央・最長) | ドロップ 2 の作り変え | 文書 |
|---|---|---|---|---|
| trap | 型 1 0.75 → 0.83、型 2 (ビルドなしのループ) 0.25 → 0.17 | 138・173・217 秒 | 前半: ハットのロールを毎小節トラップの型に。後半: 今の「2 回目以降」 | trap.md 14 章 |
| future-bass | 型 1 0.8 → 0.78、型 2 0.2 → 0.22 | 159・199・253 秒 | 型 1 前半: 和音のうねりを 8 分に。型 2 前半: ハットを 8 分だけに | future-bass.md 18 章 |
| melodic-dubstep | ドロップ 2 が 32 小節 0.7 → 0.62、16 小節 0.3 → 0.38 | 182・223・282 秒 | 32 小節のとき前半 16 をグロウル主体 (`plays`) | melodic-dubstep.md 4 章 |

3 ジャンルとも: セットアップの後半にパッド (`SetupDef::pad`)、無音の上限 4 拍 (`silence_max`)、ビルドの「4 小節 (2 割)」は段 C まで
8 小節、イントロ・アウトロは今の中身 (前後の曲と重ねる 4 つ打ち) で宣言のエネルギーは表の 2 に対して上限 3。

### 8.3 書き換えた検査 (理由)

| 検査 | 変更 | 理由 |
|---|---|---|
| `form_templates_followed` | `plays` (`half` の後半は `Half::plays`) に無い役のトラックが、その区間で音の配置を始めないことを足した | 2.5 の「plays の固定」(段 A では未) |
| `form_energy_curve` (宣言のエネルギーの順) | 宣言で役を絞った区間 (`plays`) を含むセクションは、高い側として比べない | melodic-dubstep のグロウル主体の区間は和音・旋律を抜いて重さを出す (トラックの数がエネルギーの目安にならない)。ヴァース (3) より薄く、逆転と見られた |
| `wind_chime_is_smooth` | 雛形のジャンルは、宣言に落ちサビ・ブリッジの行が無ければ上昇のチャイムが無くてよい | 上昇は落ちサビ・ブリッジの頭だけ。melodic-dubstep の表には無い (漸進型と同じ扱いを宣言から) |
| `melody_quality` の同音の割合 | trap は 0.35 → 0.5 (フック寄りのジャンルと同じ) | 型 1 に主題の倍の音価のブレイクが無く、旋律がフックとビルドの断片だけ。seed 20261210 で 0.38 (雛形の前 0.36) |
| `climax_alignment` の最高音のブロックの比 | melodic-dubstep だけ 1.0 → 0.98 | 主旋律の無いドロップ (グロウル主体の前半) は数えないので、比が 1 を超えやすい区間が減る (前 1.01、後 0.998) |
| `break_build_kick_fade` (ブレイク明けのビルドがある) | 7.4 の psytrance の変更 (宣言にブレイク → ビルドの並びがある雛形だけ) と同じ。main の変更をそのまま使う | trap の表もブレイク明けのビルドが無い (型 1 はヴァース → ビルド 2、型 2 はビルドなし) |
| `master_highs` (4〜22 kHz の下限) | trap・future-bass だけ仮に −15.9 → −17.0 dB (質問) | seed 2・3 で trap −16.1 / −16.9、future-bass −16.0 (雛形の前の trap は −14.6〜−15.3)。ビルド・ライザーの無いループの型や、閉じたフィルタのヴァース・ブレイクの長い曲が増えたため。型 2 のヴァースにスタブ・アルペジオを足す・セットアップのパッドを外すのは試して 0.1 dB しか動かず戻した |
| `melodicdubstep_source`・`_spec` | グロウル主体の前半をメロディックなドロップの値に数えない。最初のドロップまで 16〜40 → 32〜56 小節 | 並び・小節数は今回の回答を優先 (以前の範囲はウェブの調べ) |

基準を緩めずに中身で直したもの: melodic-dubstep の 4 つ打ちの後半の確率 (`FOUR_DROP`・`FOUR_HALF`。曲全体の割合を以前の仕様の
2〜3 割・1 割に保つ)、future-bass の型 2 の「リズムを半分」をハットの役を抜くのではなく 8 分に (役を抜くと最後の山が薄くなった)、
melodic-dubstep の「またはその逆」を入れない (最後の 16 小節が最も薄くなる。質問)。

## 9. 結果: 段 C と hard-techno・gabber・breakbeat-hardcore (2026-12-17)

### 9.1 段 C (std・プレイヤー。雛形に 4 小節の行の無いジャンルの出力は不変)

- 4 小節の行: `check_templates` はドロップ以外の行に 4 小節を許す (ドロップは 8 / 16 / 32 のまま)。
- 4 小節のビルドのロール: 主旋律のロールの単位を `min(ビルドの小節数, 8)` にした (以前は 8 小節固定で、4 小節のビルドでは 0 個)。
- 行の演出 `FormSec::tricks` (`Trick::Breaks`): std は読まず、ジャンルのフックが読む (breakbeat-hardcore の 4 つ打ちでない行)。
  キック・ロールのビルド (gabber) とキック抜き (hard-techno) は今の仕組み (`plays` とキックのロールのフック) で足りたので足していない。
- プレイヤーの 8 小節のフレーズの格子をアウトロの終わりから数える (`Song::phrase_bar`、SDK の `Bars::phrase` と `phrase_floor`・
  `phrase_ceil`。重ねる繋ぎの始まりと、早いミックスの小節)。4 小節のセクションが 1 つ入ると曲の長さが 8 の倍数でなくなり、頭から数えた
  格子ではアウトロの頭がずれた。アウトロの終わりが 8 の倍数の曲 (今までの全部と、テストの neon_highway) は以前と同じ小節になる。
- ブレイクから直接ドロップへ入る雛形の行 (ビルドを挟まない) には、サビ前の sus4 などを置かない (ブレイクの鍵盤の長い音が sus4 の 3 度と
  ぶつかった。breakbeat-hardcore の型 2)。psytrance はコードの表記が 1 か所変わり、音は不変。

### 9.2 検査の書き換え (理由)

- `four_bar_grid`: 4 小節のセクションの数 × 4 を引いて 8 の倍数を見る。配置の連なりは 4 小節のセクションの中ほどで始まり・終わってもよい
  (半分 = 2 小節)。
- `sections_on_eight_bar_grid`: 4 小節のセクションのある曲は 4 の格子で見る。4 小節のセクションはアウトロの 20 小節より前、アウトロの前の
  16 小節のセクションはアウトロの頭から 8 の格子 (DJ の繋ぎ)。転調も 4 の格子。4 小節のセクションの無い曲は以前のまま。
- `forms_variety_and_length`・`mood_levels_keep_limits`: 宣言に 4 小節の行があるジャンルだけ 4 小節を許す (`tpl_four`)。
- `build_roll`・`pre_chorus_melody`・`melody_quality`: 行の `plays` が主旋律を抜くビルドは主旋律・ロールを期待しない (`tpl_cuts`)。
  ロールの最初の窓は `min(小節数, 8)` から。
- `melody_quality`・`seeds_differ`: どのドロップも主旋律を抜く曲 (`tpl_no_lead`) は 1 曲ごとの音程・リズムと比較から外す。
- `wind_chime_is_smooth`: 静かな行 (Quiet・Bridge) の無い雛形のジャンルは chime_up を見ない。
- `harmony_variety_and_clashes`: 雛形のどの型にも「ドロップ以外 → ビルド / ヴァース → ドロップ」の並びが無いジャンルは彩りの種類 2 から。
- `build_progressions`: 根音の列の種類の下限 15 を「雛形のビルドが 8 小節以下だけ」に広げた (psytrance の 4 小節)。
- `form_templates_check`: わざと壊す雛形を 4 小節のドロップにした。
- `lead_harmony`: どのドロップも主旋律を抜く雛形の曲は数えない。`acid_techno_source` の長い音は主題を測れる曲で平均 (hard-techno の型 2)。
- 描画の `break_build_kick_fade`: 雛形のジャンルでも歌もの型のビルド (B メロ) にはブレイク明けのフェードを期待しない。
- 描画の `gabber_loudness`: キック・ロールのビルドだけの曲は peak の下限 -1.6 dBFS (仮)。
- ジャンル専用: gabber.md 14.5、hard-techno.md 14.5、breakbeat-hardcore.md 12.6。

### 9.3 数えた値 (`form_templates_followed`、60 曲ずつ)

| ジャンル | 雛形 (重み → 出た割合) | 4 小節の行 (出た割合 / 表) | 曲の長さ (最短・中央・最長) |
|---|---|---|---|
| hard-techno | 型 1 Three 0.75 → 0.72、型 2 Two 0.25 → 0.28 | キック抜き 27/43 = 0.63 / 0.6 | 133・197・258 秒 |
| gabber | 型 1 Two 0.80 → 0.90、型 2 Epic 0.20 → 0.10 | キック・ロール 34/54 = 0.63 / 0.7、型 2 のビルド 3/6 / 0.2 | 121・148・175 秒 |
| breakbeat-hardcore | 型 1 Two 0.80 → 0.82、型 2 Two 0.20 → 0.18 | ドラム・ビルド 20/49 = 0.41 / 0.4 | 144・195・222 秒 |
| psytrance | 型 1 0.80 → 0.68 (以前と同じ) | ストップ & ビルド 9/41 = 0.22 / 0.2 | 180・285・298 秒 |

gabber の型 2 が重みより少ないのは、曲の長さに入らない組 (32 小節の行が長い) を引き直すため。

### 9.4 表から外した所・質問

- hard-techno: 2 章の早いドロップ (4〜6 割) と表のイントロ (8 小節は 3 割 × 型 1) が食い違う。表を採った (2 割)。型 2 のリフは残した。
- breakbeat-hardcore: イントロ・アウトロのキックは 4 つ打ちのまま (DJ の繋ぎ。表のイントロはブレイクビーツ)。
- 3 ジャンルとも、ドロップ前の無音は 2 拍まで (表に 1 小節の無音は無い)。ハーフタイムは使わない。無音は以前の文法と同じく
  ビルド (とヴァース) の後だけ (静かなブレイクの後の無音は残響に埋もれて間にならない)。
- gabber: キック・ロールのビルドでは曲の peak がリミッタの天井に届かない曲がある (seed 3 で -1.46)。検査の下限を -1.6 にした (仮)。
