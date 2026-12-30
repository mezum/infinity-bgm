# 作曲の修正を並列に進めるための構造と仕組み (調査と設計案、2026-12-14)

**9.1 の組み合わせは実施済み。** 今の決まりと手順は 5・13・14 章。ほかの 1〜12 章は実施前 (2026-12-14) の調査。

**この文書は調査と設計案だけで、コードは変えていない。** 基準は main 974a9d8。9.1 の最小の組み合わせは 2026-12-15 に入れた (結果・決まり・手順の確定版は 13 章)。
「確かめた事実」には **[事実]**、見積り・判断には **[推測]** を付ける。数字は特に断りがなければ実測 (git の履歴、統括のログ
`scratchpad/v43/test-*.txt`・`verify-*.log`、この調査で流したコマンド)。

## 0. 結論 (1 ページ)

- 並列化を止めている一番の原因は **ファイルの文字の衝突ではなく「意味の衝突」と「検証の重さ」**。
  - [事実] 12-08 以降の main のマージ 150 件のうち、取り込みで文字の衝突が出たファイルは `docs/metrics.md` 32 回・`README.md` 22 回が
    ほとんどで、作曲のコード (`compose.rs`・`sound.rs`・`tests/sound.rs` など) は各 1〜3 回。
  - [事実] 一方で、共通の生成を変える作業は 1 件で 13〜15 個のジャンルのファイル全部を触り (12-12 以降の 18 マージ中 5 件)、
    取り込み後に別の作業の統計の検査が外れて直し直している (例: 構成の型 c43aa67 は、主題の音の動き 834aa2a を取り込んだ後に
    `melody_quality` などが外れ、直しと流し直しに手間を取った)。
  - [事実] 統括の全テストは重く、どの変更でも 14 ジャンル全部の曲を描画し直す。
- 効く順の対策 (詳しくは 9 章):
  1. **譜面のダイジェスト (ジャンル × パートの譜面のハッシュを、ジャンルごとのファイルにコミット)**。変更が「どのジャンルのどのパートを
     変えたか」がすぐ出て、差分に残る。別々のジャンルを変えた 2 つのブランチは文字の衝突なく続けてマージでき、同じジャンルを
     変えた組は必ず衝突して分かる。
  2. **描画する重いテストを 1 か所 (`tests/render/`) に集め、`IBGM_GENRES` でジャンルを絞れるようにする**。作業中の検査は
     「作曲だけのテスト全部 + 自分のジャンルの描画」、統括は「ダイジェストが変わったジャンルだけ描画」にできる。
  3. **ジャンルの定義の部品に既定値の定数 (`ThemeDef::NONE` など) を作り、ジャンルのファイルは `..X::NONE` で書く**。共通の処理に
     項目を足しても、ジャンルのファイルを 1 つも触らずに済む (今は足すたびに全ジャンルのファイルを触る)。
  4. **ジャンルごとのテストと基準をジャンルごとのファイル (`tests/genre/<名前>.rs`) に**。新しいジャンル = 新しいファイル 2 つ +
     数か所の 1 行。
  5. 文書の追記先を分ける (`docs/metrics.md` のテスト一覧をやめる、記録は作業ごとのファイルへ)。
- 最小の組み合わせ (推奨): **1・2・3・4 と 5 の一部**。これで新ジャンル 15 個を 2〜3 名で並列に足せ、バッキング (ドラム・ベースだけを
  変えることをダイジェストで示せる) と音色の仕上げ (描画だけ変わる。ダイジェストは不変) を並行できる [推測]。
- 描画の結果のディスクへの持ち越しは 2 段目に回し、2026-12-30 に入れた (今の形は 5 章)。
- 乱数の系列の作り直しは **しない** (全曲が一度変わり、全統計を直し直す費用が大きい)。新しい処理は独立の系列にする決まりを文書にする (6 章)。

## 1. 衝突の実態

### 1.1 今日のマージが触ったファイル

[事実] `git log --merges --first-parent main` の 12-14 のマージ (`git diff --numstat <m>^1 <m>`、.wasm を除く、多い順に抜粋):

| マージ | 内容 | 主に触ったファイル (追加 / 削除の行) | ジャンルのファイル |
|---|---|---|---|
| 6ecc48c | 主題をジャンルごとに | melody.rs 172/6、docs/genre_character.md 99/0、compose.rs 28/20、tests/melody.rs 30/14、docs/melody.md・genres.md・metrics.md | **14 個全部** (各 4〜56 行) |
| 024888a | テストの見直しの調査 | docs/test_review.md 287 | 0 |
| 5b4336f | WASM を 1 ファイルに | core/plugins.rs・xtask・docs/plugins.md・docs/metrics.md 18 | 0 |
| 2cbae0c | hardstyle の 3 連 | grid.rs 342 (新規)、docs/genre_character.md 71、tests/structure.rs 63、compose.rs 10、docs/genres.md・metrics.md・plugins.md | **13 個** (各 1 行。新しい項目の既定値) |
| 06db7f0 | プラグインを 1 クレートずつ | plugins-src・xtask・docs/plugins.md | 0 |
| 1aeab02 | テストの時間短縮 | tests/sound.rs 140/244、tests/structure.rs 133/118、tests/common.rs 63、docs/test_review.md、docs/metrics.md 9/7 | 0 |
| 489ae45 | 改名と bigroom | genre.rs 81/19、tests/sound.rs 71/66、docs 7 本、README 31/31、player/dj.rs、src/ui.rs | 改名 3・中身 1 |
| 1915d3f | GUI のジャンルの選び方 | src/ui.rs 672/131、src/genre_prefs.rs 279 (新規)、README 44/3、docs/metrics.md 8 | 0 |
| fc11002 | バッキングの調査 | docs/backing.md 489、tests/reports/backing.rs 472 (新規)、reports/mod.rs 1、docs/metrics.md 1 | 0 |
| 834aa2a | 主題の音の動き | reports/motion.rs 352 (新規)、melody.rs 226/6、docs/melody.md 62、docs/genre_character.md 39、tests/melody.rs 9/3、compose.rs 4/4、docs/metrics.md 3 | **14 個** (各 2〜5 行。新しい項目 `line`) |
| c43aa67 | 構成の型 | form.rs 192/6、compose.rs 80/10、docs/genre_character.md 77、docs/genres.md 26/9、tests/sound.rs 18/6、docs/metrics.md 15、tests/melody.rs 15/1、rhythm.rs・transition.rs・tests/harmony・structure・mood | **14 個** (各 1〜35 行) |
| 974a9d8 | long_mix の帯域 | transitions/lib.rs、player/dj.rs、docs | 0 |

### 1.2 複数の作業が触ったファイル (12-12 以降の first-parent のマージ 18 件)

[事実] マージごとに触ったファイルを数えた (WASM・plugins-src を除く):

| ファイル | 触ったマージの数 | 備考 |
|---|---:|---|
| docs/metrics.md | 12 | ほぼ全部の作業が「テスト一覧」と「末尾の実測の節」に追記 |
| docs/plugins.md | 7 | |
| crates/compose-std/src/compose.rs | 6 | |
| README.md | 5 | |
| docs/genre_character.md | 5 | 5.5 節 (実施の記録) の末尾に追記 |
| crates/player/src/dj.rs | 5 | |
| tests/structure.rs | 5 | |
| genre/{synthwave,psytrance,proghouse,nudisco,jcore,eurobeat,deephouse,chiptune}.rs | 各 5 | 共通の処理の変更が全ジャンルのファイルを触る |
| docs/genres.md・docs/melody.md・tests/melody.rs | 各 4 | |
| melody.rs・form.rs・tests/sound.rs・tests/harmony.rs・tests/mood.rs | 各 3 | |

### 1.3 実際に出た文字の衝突

[事実] 12-08 以降の main の到達範囲のマージ 150 件 (統括のマージと、担当の「main を取り込む」マージの両方) を `git merge-tree` で
作り直し、衝突したファイルを数えた:

| ファイル | 衝突の回数 |
|---|---:|
| docs/metrics.md | 32 |
| README.md | 22 (ほとんどがテスト件数。今は書かない決まり) |
| src/compose/tests.rs (分割前の 1 ファイルのテスト) | 10 |
| tests/reports/sameness.rs | 6 |
| docs/variety.md | 5 |
| docs/examples.md | 4 |
| src/main.rs・src/dj.rs・src/compose.rs・docs/sound_design.md | 各 3 |
| docs/structure.md・core/synth.rs・tests/sound.rs・compose/sound.rs・rhythm.rs | 各 2 |
| compose.rs・tests/melody.rs・docs/genre_character.md・docs/genres.md・docs/melody.md ほか | 各 1 |

- [事実] 担当が main を取り込んだマージは 12-10 以降で 76 件。取り込みのたびにテストを流し直している (取り込み後の直しのコミット、
  例: c43aa67 の枝の `9baf1de melody_quality: 取り込み後の 2 度の下限の型を直す`・`c16e044 構成の型: 取り込み後の旋律・リズムの検査に合わせる`)。
- [事実] テストの 1 ファイルへの集中 (src/compose/tests.rs) は分割後に衝突が消えた (分割は効いた)。

### 1.4 並列化の邪魔の順位

1. **全ジャンルの曲を変える共通の変更 + ジャンルをまたぐ統計の検査** (意味の衝突。取り込み後の直しと流し直し) [事実と推測]
2. **検証の重さ** (どの変更でも全ジャンルを描画。統括の検証用 worktree は 1 つ) [事実]
3. **ジャンルの定義に項目を足すと全ジャンルのファイルを触る** (`GenreDef` の部品は全項目を書く構造体のリテラル。12-12 以降の 18 マージ中 5 件が 13〜15 ファイル)。
   新ジャンルの枝は文字の衝突は無くても、取り込むとコンパイルが通らない (項目が足りない) [事実]
4. **docs/metrics.md** (触った 12 / 18、衝突 32 回)。次いで docs/genre_character.md・docs/genres.md の末尾への追記 [事実]
5. **ジャンルを足すと必ず触る共通の箇所** (2 章): genre.rs の 3 か所の末尾、tests/sound.rs の末尾、tests/mood.rs の網羅の match、README の一覧 [事実]
6. 大きなコードのファイル (compose.rs 4781 行・tests/sound.rs 5526 行) は、触る回数の割に文字の衝突は少ない (1〜3 回) [事実]。分割の効果は小さい (8 章)。

## 2. 1 ジャンルを足すときに触る場所

[事実] proghouse (7119aa1)・hardstyle (ab725db、今の euphoric)・jcore (9e35d60) を足したコミット (どれも main に直接):

| 場所 | proghouse | hardstyle | jcore | 必須か |
|---|---|---|---|---|
| `genre/<名前>.rs` (新規) | 436 | 567 | 615 | 本体 |
| `genre.rs`: `mod` 行・`Genre` の enum の末尾・`BUILTIN` の末尾と配列の長さ | 7/3 | 4/1 | 4/1 | 必須 (3 か所とも「末尾に足す」決まり) |
| `genre/<名前>.rs` の `seed_salt` (手で 12・13・14 と連番) | ○ | ○ | ○ | 必須。**並列に足すと同じ番号を選ぶ** |
| tests/sound.rs (ジャンルの `_shape`・`_loudness` など) | +133 | +136 | +170 | 慣習 |
| tests/mood.rs の `mood_limits` の網羅の `match g` (短調の割合の上限) | +2 | +2 | +1 | 必須 (網羅なのでコンパイルが通らない) |
| tests/melody.rs・tests/stereo.rs・tests/expression.rs の例外の `matches!(g, ...)` | | 5/3・5/1 | 3/2 | 例外が要るとき |
| rhythm.rs の共通のリズムの型の表 (名前で引く) | | +21 | +7 | 新しい型が要るとき |
| compose.rs・fingerprint.rs (fm4 の音源に無い自動化を外す、指紋に音源プラグインの値) | | | 11・9/2 | 新しい種類の音源を初めて使うとき |
| crates/core (synth.rs のドラムキット・render.rs) | | 16/5・2/2 | | 新しいキットが要るとき (描画が変わる) |
| README.md の `--genre` の一覧 (3 か所)・`render --genre` の表 | 13/13 | 14/13 | 16/14 | 慣習 |
| docs/genres.md (ジャンルの節) | +38 | +37 | +44 | 慣習 |
| docs/sound_design.md (ジャンルの節) | +20 | +27 | +32 | 慣習 |
| docs/metrics.md (テスト一覧と「〇〇の追加」の実測の節) | +8 | +8 | +10 | 慣習 |
| docs/examples.md | 9/1 | 11/1 | +9 | 慣習 |
| examples/gen_<名前>.yaml (後のコミット) | | ○ | ○ | 慣習 (新規ファイル) |

[事実] 触らなくてよいもの (登録簿から引いている): GUI (`src/ui.rs` のトグル・系統)、CLI の `--genre`、`scripts/baseline.sh`
(ジャンルの一覧を `infinity-bgm-cli usage` から取る)、統括の `verify.sh` (ジャンルの一覧を手で持っている。**統括の方で 1 語足す**)、xtask、
player。テストの `for g in GENRES` は自動で新しいジャンルも回す (= 新しいジャンルが既存の共通の基準に全部掛かる)。

「新しいジャンル = 新しいファイルだけ」に足りないもの:

1. genre.rs の 3 か所 (`mod`・enum・`BUILTIN`) と `seed_salt`。並列の 2 つの枝はどちらも末尾に足すので **必ず文字の衝突**
   (解き方は「両方残す」で簡単) になり、`seed_salt` は同じ値を選ぶ。**enum の番号は乱数に混ぜないが (塩は `seed_salt` の値)、
   `BUILTIN` の並びは `next_genre` の結果を変える** (ジャンル省略の曲・連続再生)。
2. tests/mood.rs の網羅の match (ジャンルごとの基準を共通のテストの中に持っている。3 章)。
3. ジャンルのテストの置き場所が tests/sound.rs の末尾。
4. README・docs の一覧と節。
5. 部品の表 (rhythm.rs のリズムの型など) が共通のファイルにある。ジャンルのファイルで定義できると新規の型は共通のファイルを触らない。

### 2.1 データのジャンル (YAML) との関係

[事実] `genre/data.rs` は `plugins/{作者}/{プラグイン}/*.yaml` の `genres:` を `GenreDef` にする。項目は組み込みと同じで、**フック (`Hooks`) は書けない**
(系統の既定の作り方)。部品 (主題・進行・上物の層) は組み込みのジャンルの名前で借りる。`seed_salt` は名前のハッシュ (`salt(name)`) で、
組み込みとの重なりを検査している。

[推測] 組み込みのジャンルをデータの形に寄せる価値は小さい:
- 組み込みはフックを多く使う (melodicdubstep 1369 行・peaktime 792 行の大半はフックと音色の関数)。データに寄せられるのは数値の表だけで、
  それは今もジャンルのファイルの中にあり、並列化の邪魔ではない。
- 寄せると得られるのは「コードの変更なしで足せる」だが、新ジャンルの作業は音色・フックを伴うので、結局コードを触る。
- 使える部分: **データのジャンルの `salt(name)` を新しい組み込みにも使う** と、`seed_salt` の番号の調整が要らなくなる (既存の 14 個は番号のまま)。
  ただし、統括が依頼の時点で番号 (15, 16, ...) を割り当てる方が変更が無くて簡単。

## 3. テストの結合

[事実] 作曲の回帰テスト 123 本 (`#[ignore]` を除く。tests/*.rs を機械的に数えた) のうち **63 本が全ジャンルを回して判定する**
(`GENRES`・`genres()`・`moods(`・`bass_songs(`)。ファイル別: structure.rs 18・sound.rs 14・melody.rs 13・harmony.rs 9・mood.rs 3・
expression.rs 2・stereo.rs 2・lead_layers.rs 1・title.rs 1。

そのうち **30 本がジャンルの名前の例外を中に持つ** (`matches!(g, Genre::X | ...)`・`match g { ... }`)。例:

| テスト | 例外の形 |
|---|---|
| `mood_limits` (mood.rs:21) | 全ジャンルの網羅の match (短調の割合の上限)。新ジャンルで必ず編集 |
| `inversions_smooth_the_bass` (harmony.rs:883) | 4 ジャンルの値と `_ =>` 既定 |
| `melody_quality` (melody.rs) | 5 ジャンルの `matches!` |
| `build_roll_after_away_return`・`orch_fill_places`・`sound_chains`・`drum_grooves_keep_type` | 6〜8 個のジャンル名 |
| `filter_moves_in_songs` (expression.rs:150) | フィルタの無いジャンル (chiptune・synthwave・jcore) を除く |

[事実] ジャンル専用のテストは名前がジャンルで始まる (`jcore_shape`・`jcore_loudness`・`eurobeat_*` など 42 本) が、
置き場所は分野のファイル (tests/sound.rs に 36 本) の中。`cargo test jcore_` で絞れるが、ファイルは共有。

[事実] ジャンルで絞る仕組み: 共通のものは無い (`GS_GENRE` は無い)。レポートごとの環境変数が散在 (`SCALE_GENRE`・`BAL_GENRE`・
`LEVEL_GENRES`・`*_SEEDS`)。

### 3.1 ジャンルごとの基準を「ジャンルの定義の横」に置けるか

- 製品の `GenreDef` にテスト専用の値を持たせるのは勧めない (データのジャンルにも項目が要ることになる)。
- 案: **`tests/genre/<名前>.rs` を 1 ジャンル 1 ファイル**で作り、(a) そのジャンル専用のテスト (`*_shape`・`*_loudness` など。tests/sound.rs から移す) と
  (b) 共通のテストが読む基準の定数 `pub(super) const LIMITS: Limits = Limits { minor_max: 0.7, ..Limits::DEFAULT };` を置く。
  共通のテストは `limits(g).minor_max` を読む。`limits` は tests/genre/mod.rs の 1 か所の `match` (1 ジャンル 1 行)。
- 例外の `matches!(g, ...)` も、性質で書けるものは性質に (例: `filter_moves_in_songs` の除外は「主役の音源にフィルタが無い」= 譜面から判定)。
- 効果: 新ジャンルは tests/genre/<名前>.rs (新規) + mod.rs の 2 行。共通のテストのファイルは触らない。
  **ジャンルの基準の変更も自分のファイルの中** で済み、別のジャンルの作業と衝突しない。

## 4. 影響範囲をすぐ知る仕組み (譜面のダイジェスト)

### 4.1 今あるもので代用できる範囲

- [事実] `scripts/baseline.sh compare` の出力はファイル名にジャンルが入る (`gen_jcore_1.yaml` など) ので、変わったジャンルは分かる。
  ただし 1 ジャンル 7 曲 (seed 1・2・42、暗い・明るい、--after 2 つ) で、どのパートが変わったかは出ない。
- [事実] baseline の作曲は CLI を 1 曲ずつ起動する。起動のたびに組み込みを読み込むので、作曲そのものより起動の方がずっと重い。
- [事実] プロセスの中で作曲すれば起動の分がかからない (`genre_character_report` は 14 ジャンル × 50 曲をプロセスの中で作曲する)。
- [事実] `fingerprint.rs` の「指紋」は似かよりの計測用 (主旋律の音色・ドラムの型など) で、譜面の一致を見るものではない。名前の衝突を避けて
  新しい道具は「ダイジェスト」と呼ぶ。

### 4.2 案: ジャンルごとのダイジェストのファイルをコミットする

- **何を**: 作曲だけのテスト `score_digest` を 1 本。14 ジャンル × (seed 1〜20 の既定、seed 1〜5 の明るさ 1 と 5、seed 1〜3 の --after) ≈ 33 曲/ジャンル
  を作曲し、ジャンルごとに **「部分 → ハッシュ」の数行** を作る。部分は譜面の上の方の項目 (`tempo`・`key`・`chords`・`sections`・`master`) と
  トラック名ごと (`kick`・`bass`・`lead`・`chords`・`pad`・...、トラックの `inst` と clips)。
- **どこに**: `crates/compose/src/compose/tests/digest/<ジャンル>.txt` (1 ジャンル 1 ファイル)。テストは今の値とファイルを比べ、違えば
  「jcore: bass・lead が変わった」と出して落ちる。`IBGM_BLESS=1` で書き直す。
- **重さ**: [推測] 14 × 33 ≈ 460 曲を作曲するだけなので軽い。作曲だけのテストの組 (5 章) に入る。
- **効くこと**:
  - (a) 担当: 「自分の変更は jcore だけ・バッキングならドラムとベースだけを変えた」を差分 (`git diff --stat .../digest/`) で示せる。
    音色の仕上げ (描画側の変更) ならダイジェストは不変 = 曲 (譜面) は変わっていない、を示せる。
  - (b) 統括: マージ前に `git diff main...<枝> --stat -- '*/digest/*'` で変わったジャンルが分かり、重いテストをそのジャンルに絞れる (7 章)。
  - (c) 別々のジャンルのファイルを変えた 2 つの枝は文字の衝突なしに続けてマージできる。同じジャンルを変えた枝同士は
    そのファイルで **必ず衝突** する (= 本当に重なっている合図)。合わせた後に `score_digest` が通れば、組み合わせても互いの曲を変えていない。
  - 共通の処理を「出力を変えない下地」として入れたとき、ダイジェストが 1 行も変わらないことが証拠になる (今は baseline.sh の 304 ファイル)。
- **危険**: 譜面の YAML の書き方 (シリアライズ) を変えると全部変わる → その変更では全ファイルを書き直すだけ (中身の確認は baseline で)。
  ジャンルを足すと `next_genre` が変わり --after の曲ではなく「ジャンル省略」の曲が変わるが、ダイジェストはジャンルを指定した曲だけなので影響しない。
- [推測] 手間: テスト 1 本 (約 80 行) と 14 ファイルの初回の書き出し。共通のファイルは tests/mod.rs の 1 行。

### 4.3 テストを「変わったジャンルだけ」に絞る

- 作曲だけのテスト (docs/test_review.md 2.2) は **絞らずに常に全ジャンル** (軽いので。
  ジャンルの並び・繋ぎのテストもある)。
- 描画する重いテスト (16 本。CPU 時間の大半) だけを **環境変数 `IBGM_GENRES=j-core,euphoric`** で絞る。
  読み取りは tests/common.rs の 1 関数 (`heavy_genres()` = `GENRES` から絞ったもの)。ジャンル専用の重いテスト (`jcore_loudness`) は
  対象外なら何もせずに通る。
- 重いテストを **`tests/render/` のモジュールに集める** (今は sound.rs・stereo.rs・structure.rs に散在) と、名前のフィルタで分けられる:
  - 作曲だけ: `cargo test --release -p ibgm-compose -- --skip tests::render`
  - 自分のジャンルの描画: `IBGM_GENRES=j-core cargo test --release -p ibgm-compose tests::render`

## 5. 描画の結果の持ち越し (ディスクのキャッシュ)

2026-12-30 に入れた。描画の検査の時間の大半は、曲全体の描画 (`song`)・型を当てた描画 (`chain_types_sane`)・音色の候補のソロ (`timbre_levels_matched`)
で決まる。この 3 つと `lead_stands_out` は、譜面と描画の材料が前に流したときと同じなら、前に測った値で済ませられる。

### 5.1 使い方

環境変数 `IBGM_SONG_CACHE` に置き場所のフォルダを渡したときだけ効く。`scripts/sandbox.sh` は、worktree をまたいで共有できる
コンテナの `$HOME/w/song-cache` を渡すので、sandbox では普段から効いている (手元の機械で直接流すときは既定で効かない)。
切るときはコマンドの中で空にする:

```sh
scripts/sandbox.sh 'IBGM_SONG_CACHE= IBGM_TEST_JOBS=8 cargo test --release -p ibgm-compose -- --test-threads=8 tests::render' > out.txt 2>&1
```

全部を描き直すのは次の時点:

- リリース前 (`scripts/check.sh` は `IBGM_SONG_CACHE` を空にして流すので、いつも全部を描く)
- 持ち越した値と描き直した値が違って検査が落ちたとき (5.3。空にして流し直し、鍵に足りない材料を探して足す)

- 残すのは測った値だけ (1 件 1 ファイルの小さな YAML)。PCM は残さない。枝が違っても、鍵が中身で決まるので混ざらない
- Linux 以外では効かない (数学関数の中身と CPU を確かめられないため)

### 5.2 鍵 (`crates/compose/src/compose/tests/song.rs` の `carry`・`carried`)

次のどれか 1 つでも変わると描き直す:

- 譜面の中身 (配線に下ろす前の YAML 全体) と、測る値の種類・区間
- 描画の材料: `crates/core` と、その Cargo.toml から辿ったワークスペースの依存 (`dsp`・`limiter`・`sdk`)、`osc`・`xover`、`plugins/` (組み込みの wasm)、
  `Cargo.toml`・`Cargo.lock`・`rust-toolchain.toml`・`.cargo/config.toml`
- 指標の計算: `tests/song.rs`・`tests/stems.rs` (`lead_stands_out` の主役と伴奏のバランス) と `crates/compose/src/lib.rs` (検査の
  `render`)。**持ち越す値の計算はこの 2 つのファイルに置く** (外の補助を呼ぶなら `MATERIALS` に足す)。`stems.rs` が使う共通の処理の
  定数 (主役の候補の並び・共有の空間のバス名と返りの値) は、値そのものを鍵に入れる
- `rustc -vV`、デバッグビルドか、組み込みを静的につなぐ構成 (`static-builtin`) か、libm の中身、CPU の種類、環境変数 (`IBGM_*` のうち対象の絞り込みと並列の数を除くもの・`CARGO_PROFILE_*`・`*RUSTFLAGS`)

### 5.3 古い値を使わないための抑え

- 描画のソースがテストの実行ファイルより新しければ、その回は持ち越しを使わない (流している間に同じ作業場所から送り直したとき)
- 当たったものの 1/16 は、日ごとに順に描き直して値を比べる。違えば検査が落ちる (鍵の漏れが見つかる)
- 書いてから 14 日で消す (使っても延びない)
- NaN のある値は残さない

### 5.4 乗せていないもの

`tape_stop`・`gap_keeps_tail_and_fills`・`bass_note_length`・低域の検査 (`low_overlap`) など。指標の計算がよく変わるファイル
(`tests/sound.rs` など) にあり、鍵にそのファイルを入れるとすぐ無効になる。乗せるなら計算を `song.rs` のような小さなファイルに分けてから。

### 5.5 曲の一部だけを描いて音量を見積もる案 (入れていない)

`*_loudness` を、区間ごとに一部の小節だけ描いて見積もり、基準の近くの曲だけ全部を描く案を 2026-12-30 に全曲 (357 曲) の小節ごとのエネルギーで数えた。

- 一番大きいドロップと静かな区間だけでは当たらない (3 ジャンル 27 曲で、RMS を平均 2 dB 外す)
- 区間ごとに 4 小節 (と助走 2 小節) なら RMS の差は最大 0.33 dB。基準から 0.45 dB 以内の曲・ばらつきの両端・seed 1〜3 (高域とステレオに全体が要る)
  は全部描くので、描く小節は 77 % 残る
- 実際に区間を抜き出して描くと、リミッタや残響の始まりが変わる分の誤差が乗る (区間の頭 8 小節、36 曲で RMS の差は最大 0.44 dB)
- 前に基準を割った版 (a3a23e3) の 7 曲 (RMS 5 曲・モノラル化 2 曲) は、部分の値でも 7 曲とも基準を割った。ただし超え方が 0.03 dB しかない曲もあり、
  誤差より小さい。基準の近くを全部描く段は外せない (同じ版で、通っていた uplifting の seed 58 は部分の値だと落ちる)

## 6. 共通の生成の処理を変えるときの型

### 6.1 決まりとして書く価値

[事実] 今日うまくいった形:
- 「出力を変えない下地を先に main に入れ、値はジャンルごとの項目で 0 から」(f05b468 → 6ecc48c の主題、2cbae0c の 3 連の格子)。
- 「専用の乱数の系列を使い、主の乱数の消費を変えない」(melody.rs:2005 の `Rng::new(rng.0, "melody-line")`)。

[推測] 価値は大きい。下地の段は baseline (またはダイジェスト) の一致だけで検証でき、統括の負担が軽く、並行の作業がすぐ取り込める。
値を入れる段はジャンルごとに分けられ、別の担当が別のジャンルを並列に進められる。

### 6.2 乱数の系列の現状

[事実] `Rng::new(seed, ラベル)` でラベルごとに独立の系列 (compose.rs:607)。主な系列と使い手:

| 系列 (ラベル) | 種 | 使う処理 | ほかへの波及 |
|---|---|---|---|
| `plan` | ジャンルを混ぜた種 | テンポの半分・スケール・根音・`progs`・転調 (`Lift::Chance`・`lift_semis`) | **順に引く**。途中で 1 回多く引くと後ろの全部 (進行・転調) が変わる |
| `harmony` | 同 | `colorize` (サビ・ビルド・ヴァースの彩り) | 順に引く。サビの彩りを変えるとビルド・ヴァースも変わる |
| `form` | 同 | 構成 (`form::generate` → 型ごとの関数・谷・`variations`) | 順に引く。構成が変わると下流 (主題・編曲) は全部変わる (構造上当然) |
| `melody` | 同 | `compose_melody` が全セクションを順に | **前のセクションの引く回数が後ろの全セクションの旋律を変える** |
| `arrange` | 同 | `arrange` → セクションごとの `dance_section`・`chip_section`・`fills` | **前のセクションが後ろを変える** |
| `inversion` | 同 | 転回形 | 独立 |
| `bpm`・`tempo`・`after`・`hook-shape`・`ending`・`setup-bass`・`build`・`lift-m3`・`away`・`foreshadow`・`color-budget` | 同 | 1 つの判断ごと | 独立 |
| `bass{小節}`・`fill{小節}{トラック}`・`gap{小節}`・`kick-fade{小節}` | ジャンルを混ぜない seed | セクション・場所ごと | 独立 (よい形) |
| `sound`・`layers`・`kit`・`instruments`・`lead_alt`・`stereo`・`groove`・`chip-pwm`・ドラムの変種のキーごと | 同 | 音色の選択 | `sound` の中は順に引く (候補の数を変えると後ろの選択が変わる) |
| `orch`・`orch_fill`・`transition`・`chime` | 同 | 変わり目の FX | 独立 |
| `melody-line`・`pre-climax IV/5` | 親の系列の今の状態から派生 (`Rng::new(rng.0, ..)`) | 主題の線・サビ前の IV/5 | 親を消費しない (よい形)。親の位置には依存 |
| `amelo`・`ending-melody`・`climb`・`climb-refit`・`climax-sus`・`harmony-hold`・`harmony-full`・`melody-motion`・`euro-*` | 混ぜる / 混ぜない が混在 | 旋律の後処理 | 独立 |

**波及する箇所** (ある処理の変更がほかのパートの乱数に波及する所): `plan` の中の順、`harmony` の中の順、`melody` のセクション間、
`arrange` のセクション間、`sound` の中の順。新しい処理をこの系列の途中に「1 回引く」で足すと、そのジャンルの曲の後ろのパートが全部変わる。

### 6.3 決まりの案 (文書に入れる)

1. 新しい判断は **新しいラベルの系列** (`Rng::new(p.seed, "<名前>")`、場所ごとなら `"<名前>{小節}"`) か、親から派生して親を消費しない
   (`Rng::new(rng.0, "<名前>")`) で引く。共有の系列 (`plan`・`harmony`・`melody`・`arrange`・`sound`) からは引かない。
2. 候補の表に項目を足すときは、重み 0 の既定で足す (引く回数・区間が変わらない) か、「ジャンルの項目が空なら引かない」(`pick_or_only` の形)。
3. 共通の変更は 2 段に: (段 1) 出力を変えない下地 (ダイジェスト一致で検証)、(段 2) ジャンルごとの値 (ダイジェストの変わったジャンル = 値を入れたジャンル)。
4. `plan`・`melody`・`arrange` をセクションごとの系列に作り直すのは **しない**: 全ジャンルの全曲が一度変わり、全部の統計の検査を直し直す。
   どうしても作り直すなら、ほかの作曲の作業が無い時に 1 回だけ。

## 7. 統括の検証と CPU

### 7.1 CPU

[事実] 作曲のテストの使い方: `IBGM_TEST_JOBS` = 描画・作曲の重い処理の同時数 (プロセス内の計数セマフォ、crates/core/src/test_jobs.rs)、
`--test-threads` = テストの本数。統括の全テストは `IBGM_TEST_JOBS=5 --test-threads=4` (docs/test_review.md 2.2)、
最大の常駐メモリ 2.5 GB。描画 1 曲は 1 スレッド (`crate::render`)。

[事実] 同じ機械で担当が描画を流していると、統括の全テストは大きく遅くなる。

[推測] 割り当ての案 (10 コアの機械で、合計をコア数に収める):

| 誰が | 何を | `IBGM_TEST_JOBS` / `--test-threads` | `CARGO_BUILD_JOBS` |
|---|---|---|---|
| 統括 (1) | 検証 | 4 / 4 | 4 |
| 担当 (最大 3) | 作曲だけのテスト・自分のジャンルの描画 | 2 / 2 | 2 |

- 3 名 × 2 + 統括 4 = 10。描画は作曲だけのテストよりずっと重いので、**担当が全テスト (描画全ジャンル) を流さないことが一番効く**。
- 4 名以上なら担当は 1 / 2 にする。メモリは 1 プロセスで最大 2.5 GB 程度なので 32 GB で足りる。
- worktree ごとに target があり、release のビルドも CPU を使う (今回は測っていない)。

### 7.2 統括の検証の手順の案

今の `verify.sh` (ビルド → baseline → 連続再生 150 曲 → 明るさ 336 曲 → 全テスト → clippy → fmt) と `verify_song.sh` を、ダイジェストで分ける:

1. 合わせる (`git merge`)。衝突が `tests/digest/*.txt` なら **同じジャンルを 2 つの枝が変えた** → 後の枝の担当に戻す。
2. `cargo build --release`、`cargo test --release -p ibgm-compose -- --skip tests::render` (作曲だけ全部。ダイジェストもここで見る)。
3. 変わったジャンル C = `git diff --name-only main HEAD -- '*/digest/*'`。描画のコード (`crates/core`・`crates/dsp`・`crates/osc`・`crates/sdk`・
   `plugins/`) の変更が無ければ `IBGM_GENRES=C cargo test --release -p ibgm-compose tests::render`。あれば描画は全ジャンル。
4. C が空 (曲を変えない変更) なら今の `verify.sh` の baseline の一致だけ (描画のテストは要らない)。
5. 作曲以外のクレート (`ibgm-core`・`ibgm-player` など) のテストは今どおり、clippy・fmt。
6. push の前 (区切りごと) に今と同じ全部 (描画全ジャンル・キャッシュなし)。

[推測] 新ジャンル 1 つの検証は、作曲だけ + そのジャンルの描画 (約 12 曲) + ビルドで済み、全ジャンルを描画する今より大幅に軽い。

## 8. ファイルの分割

| 案 | 効果 (1 章の数字に照らして) | 手間 | 推奨 |
|---|---|---|---|
| tests/sound.rs (5526 行) のジャンル専用のテスト 36 本を `tests/genre/<名前>.rs` へ | 新ジャンル・ジャンルの直しが共通のファイルを触らない。名前で絞れる | 移すだけ (1 回、数千行の移動)。並行の作業と衝突するので、作曲の作業が少ない時に | **する** (3 章) |
| 描画するテスト 16 本を `tests/render/` へ | `--skip` と `IBGM_GENRES` で分けられる | 移すだけ + 16 本に絞り込みの 1 行 | **する** (4.3) |
| compose.rs (4781 行) をパート別 (ベース・コード・ドラム・リード・FX) に | 文字の衝突は 12-08 以降で 1〜3 回。意味の衝突は割っても消えない | 大きい (関数の移動と可視性) | しない。触るついでに、新しいまとまりは新しいファイルで (grid.rs・motion の形) |
| melody.rs (2655 行)・sound.rs (2686 行) | 同上 (各 2〜3 回) | 同上 | しない |
| docs/metrics.md のテスト一覧 (7 章の 1 行 1 テスト) | 衝突 32 回の主な原因の 1 つ。中身はコードと重複 | 一覧を消して「`cargo test -p ibgm-compose -- --list` と各ファイルの冒頭のコメント」に置き換え | **消す** (ユーザーに確認、10 章) |
| docs/metrics.md の末尾の実測の節 (「〇〇の追加」など) | 末尾への追記は 2 つの枝で必ず衝突 | 新しい記録は作業の文書 (docs/<作業>.md) に書き、metrics.md には書かない | **決まりにする** |
| docs/genres.md (1205 行)・docs/sound_design.md のジャンルの節 | 新ジャンルが末尾に節を足す → 並列なら必ず衝突 | 新ジャンルは `docs/genres/<名前>.md` (新規) に書き、genres.md の表に 1 行のリンク | **新ジャンルから** (既存は移さない) |
| docs/genre_character.md の 5.5 (実施の記録) | 5 回触られ 1 回衝突 | 記録は作業の文書へ、ここには 1 行のリンク | 決まりにする |
| README の `--genre` の一覧 (3 か所) | 新ジャンルのたびに 3 行の書き換え | 「`infinity-bgm-cli usage` の一覧」と書き、名前の列挙をやめる | する (小さい) |

## 9. 設計案: 効果の大きい順

| # | 何をするか | 消える衝突・待ち | 手間 (触るファイルと規模) | 危険 | 順番 |
|---|---|---|---|---|---|
| 1 | **譜面のダイジェスト** (4.2): `tests/digest.rs` (テスト 1 本) と `tests/digest/<ジャンル>.txt` | 「自分の変更がどのジャンル・パートを変えたか」の確かめ (今は全テストか baseline)、統括の全描画、取り込み後の「何が変わったか分からない」 | 新規 1 ファイル 約 80 行 + 14 ファイル。tests/mod.rs 1 行 | 低。曲は変えない (baseline 一致で検証) | 1 |
| 2 | **重いテストを `tests/render/` に集め `IBGM_GENRES` で絞る** (4.3) | 担当の待ち、CPU の取り合い、統括の全描画 | tests/sound.rs・stereo.rs・structure.rs から 16 本を移す、common.rs に 1 関数 | 低。絞った時は他のジャンルを見ない (統括の手順と push 前の全部で抑える) | 2 (1 と同じ枝でもよい) |
| 3 | **ジャンルの定義の部品に既定値の定数** (`ThemeDef::NONE`・`FormDef::NONE`・`SoundDef`・`ArrangeDef`・`TransitionDef`・`Hooks::NONE` など) と、ジャンルのファイルを `..X::NONE` で書き直す。data.rs は `#[serde(default)]` | 共通の項目の追加で全ジャンルのファイルを触る (5 / 18 マージ)、新ジャンルの枝が取り込み後にコンパイルが通らない | 部品の型の定義の横に定数 (各 10〜40 行) + 14 ジャンルのファイルを 1 回書き直す (既定と同じ値の行を消す) | 低。値を変えないこと (ダイジェスト一致) で検証。全ジャンルのファイルを触るので、作曲の作業が無い時に 1 回 | 3 |
| 4 | **ジャンルのテストと基準を `tests/genre/<名前>.rs` に** (3.1)。`mood_limits` の網羅の match などを `limits(g)` に | 新ジャンル・ジャンルの直しで共通のテストのファイルを触る | tests/sound.rs から 36 本、tests/mood.rs ほかの例外 (30 本のうち基準の値のもの) | 低〜中。移動で検査を落とさない (テスト名の一覧を前後で比べる) | 4 |
| 5 | **文書の追記先** (8 章): metrics.md のテスト一覧をやめる、記録は作業ごとの文書、新ジャンルは docs/genres/<名前>.md、README の一覧をやめる | docs/metrics.md の衝突 (32 回)、genres.md・genre_character.md の末尾 | 文書だけ | なし | 1 と並行 |
| 6 | **新ジャンルの `seed_salt` は統括が依頼で割り当てる** + 組み込みの塩が重ならないテスト 1 本 | 並列の新ジャンルが同じ塩を選ぶ | genre.rs のテストに数行 | なし | 3 と一緒に |
| 7 | **共通の処理を変える型と乱数の決まり** (6.3) を docs に | 共通の変更が全ジャンルの曲を一度に変えて統計を直し直す | 文書だけ | なし | 1 と並行 |
| 8 | リズムの型などの部品をジャンルのファイルで定義できるように (rhythm.rs の名前の表に、ジャンルの持つ表を足して引く) | 新ジャンルが rhythm.rs を触る | rhythm.rs の引く所 (数十行) | 低 | 必要になったら |
| 9 | 描画の結果のディスクのキャッシュ (5 章) | 流し直し・検証で変わっていない曲の描画 | tests/common.rs (+ 指標の関数の移動)、約 100 行 | 中 (材料の漏れ)。push 前のキャッシュなしで抑える | 2 段目 |
| 10 | 大きなコードのファイルの分割 (8 章) | 文字の衝突 (少ない) | 大 | 中 | しない |

### 9.1 最小の組み合わせ (推奨)

**1 + 2 + 3 + 4 + 5 + 6 + 7** (8〜10 は後回し)。順番:

1. 文書 (5・7) と、統括の手順 (7.2) の書き換え。すぐできる。
2. 1 と 2 を 1 つの枝で (テストの移動と新しいテスト。曲は変えない)。
3. 3 と 6 を 1 つの枝で (全ジャンルのファイルを触るので、作曲の作業が止まっている時に。曲は変えない = ダイジェスト一致)。
4. 4 (テストの移動。曲は変えない)。

2〜4 は全部「曲を変えない」ので、ダイジェストの一致と、移動の前後でテスト名の一覧が同じことで検証できる。
[推測] 担当 1 名で進められる。2〜4 の間は作曲の作業を止める (ジャンルのファイル・テストのファイルを大きく動かすので)。

入れた後にできること [推測]:
- 新ジャンル 15 個を 2〜3 名で並列に: 各担当は `genre/<名前>.rs`・`tests/genre/<名前>.rs`・`tests/digest/<名前>.txt`・`docs/genres/<名前>.md`
  (全部新規) + genre.rs の 3 行・tests/genre/mod.rs の 2 行。後者の衝突は「両方残す」で統括が解ける。既存のジャンルのダイジェストが
  変わっていなければ他のジャンルを壊していない。
- バッキングのリズムの作り直し: ダイジェストで「ドラム・ベースのトラックだけ変わった」を示す。共通の処理なので 6.3 の 2 段で。
  新ジャンルの作業とは、新ジャンルのダイジェストが変わる (= 新ジャンルの担当が取り込んで書き直す) ところだけが重なる。
- 音色の仕上げ: 譜面を変えない (ダイジェスト不変) か、ジャンルのファイルの音色の関数だけ。描画のテストはそのジャンルだけ。

## 10. 入れた後の進め方の決まり (案)

### 10.1 担当への依頼の雛形に足す文

```
- 作業中のテストは、作曲だけ: `IBGM_TEST_JOBS=2 cargo test --release -p ibgm-compose -- --test-threads=2 --skip tests::render`、
  描画は自分のジャンルだけ: `IBGM_GENRES=<ジャンル> IBGM_TEST_JOBS=2 cargo test --release -p ibgm-compose -- --test-threads=2 tests::render`。
  描画の全ジャンルは流さない (統括が流す)。ビルドは `CARGO_BUILD_JOBS=2`。
- 譜面が変わる変更は `IBGM_BLESS=1 cargo test --release -p ibgm-compose score_digest` でダイジェストを書き直してコミットし、
  報告に「変わったジャンルとパート」(`git diff --stat main -- '*/digest/*'`) を書く。依頼に無いジャンルが変わったら理由を書く。
- 共通の処理を変えるときは 2 段に分ける (出力を変えない下地 → ジャンルの値)。新しい判断は新しいラベルの乱数の系列で引き、
  共有の系列 (plan・harmony・melody・arrange・sound) から引く回数を変えない (docs/compose_parallel.md 6.3)。
- 新ジャンル: seed_salt は <統括が割り当てた番号>。テストと基準は tests/genre/<名前>.rs、文書は docs/genres/<名前>.md に。
  共通のテストのファイル・docs/metrics.md には書かない。
```

### 10.2 統括の検証

7.2 の手順。`verify.sh` の連続再生・明るさの曲 (出力を変えない変更の確認) は、ダイジェストで置き換えられる部分が多い
(明るさ 336 曲はダイジェストの明るさの曲と重なる。連続再生 150 曲はジャンル省略の並びなので残す)。
同時に 2 つの枝を検証したいときは、検証用の worktree を 2 つにし、`IBGM_TEST_JOBS` を 2 つで分ける (4 + 4 まで)。

## 11. ユーザーに決めてもらう点 (選択式)

1. **最初に入れる組み合わせ**
   - (推奨) 9.1 の最小の組み合わせ (ダイジェスト・重いテストの分離と絞り込み・ジャンルの定義の既定値・ジャンルのテストのファイル・文書の決まり)
   - 最小の組み合わせ + 描画の結果のディスクのキャッシュ
   - 文書の決まりと統括の手順だけ (コードは変えない)
2. **統括の検証で、ダイジェストが「ジャンル X だけ変わった」と示したとき**
   - (推奨) 作曲だけのテストは全部 + 描画のテストは X だけ。push の前に全部
   - 毎回全部 (今と同じ)
3. **docs/metrics.md の「テスト一覧」(1 行 1 テスト)**
   - (推奨) やめる (`cargo test -- --list` とファイル・モジュールの名前で代える)
   - ファイルごとの文書に分けて残す
   - 今のまま
4. **作業中のコードの移動 (2〜4 の枝) のために、作曲の作業を止める時間を取るか**
   - (推奨) 取る: 今の melody.rs の作業が main に入った後、新ジャンルの前に
   - 止めずに、触るファイルが空いた順に少しずつ

## 12. 確かめていないこと

- 作曲だけのテストの重さは docs/test_review.md の計測を使った。この調査ではビルドが要るので流していない
  (この worktree に target が無く、並行の担当の CPU を取らないため)。
- ダイジェストの重さは `genre_character_report` (14 × 50 曲をプロセスの中で作曲) からの見積り。
- release のビルドの時間と、worktree ごとの target の CPU の費用。
- baseline.sh 全体の所要 (作曲 約 250 回の起動 + 描画 38 本)。

## 13. 入れた結果 (2026-12-15、main 625e4ff から)

9.1 の最小の組み合わせ (1〜7) を入れた。**曲は 1 音も変えていない** (`scripts/baseline.sh compare` で 304 ファイル全部一致、段ごとに
ダイジェスト一致)。コミットは段ごとに 1 つ: ダイジェスト → 重いテストの分離と絞り込み → ジャンルの定義の既定値 → ジャンルのテストのファイル → 文書。

### 13.1 入れたもの

| # | 何を | 場所 |
|---|---|---|
| 1 | 譜面のダイジェスト `score_digest` (作曲だけ)。`IBGM_BLESS=1` で書き直し。違えば `jcore: arp・bass・chords が変わった` の形で落ちる | `crates/compose/src/compose/tests/digest.rs`、`tests/digest/<ジャンル>.txt` (14 ファイル) |
| 2 | 曲全体を描画するテスト 16 本を `tests::render` に。`IBGM_GENRES=a,b` で対象のジャンルを絞る (`common::heavy_genres`。未指定・空なら全部、知らない名前は落とす) | `tests/render/{sound,stereo,structure}.rs`、`tests/render/genre/<名前>.rs` (`*_loudness` 9 本) |
| 3 | 部品の既定値の定数 `GenreDef::DEFAULT`・`ThemeDef`・`FormDef`・`RhythmDef`・`HarmonyDef`・`ProgDef`・`SoundDef`・`ChainDef`・`DrumMix`・`VaryDef`・`ArrangeDef`・`TransitionDef` の `DEFAULT`、`Hooks::NONE`。ジャンルのファイルは `..GenreDef::DEFAULT` と `sound` の `..SoundDef::DEFAULT` で終える | 各部品の型の横、`genre/*.rs`、`genre/data.rs` |
| 4 | ジャンル専用のテスト 24 本 (tests/sound.rs の `<ジャンル>_sound`・`_shape` など) と基準を `tests/genre/<名前>.rs` に。`mood_limits` の網羅の `match` (短調の上限) と `kick_punch` の 11 ジャンルの表を、ジャンルのファイルの `LIMITS` (`Limits { minor_max, kick, ..Limits::DEFAULT }`) と `tests/genre/mod.rs` の既定値つきの表に。固定長の表 (`NEW_PRESETS`・`INSTRUMENT_PRESETS`・`INSTRUMENT_USES`) をスライスに | `tests/genre/`、`tests/mood.rs`・`tests/sound.rs` |
| 5 | docs/metrics.md のテスト一覧 (1 行 1 テスト、145 行) をやめ、置き場所の 1 段落に。新ジャンルの文書の雛形 `docs/genres/TEMPLATE.md`。README の `--genre` の名前の列挙 3 か所のうち 2 か所を「`generate` の `--genre` と同じ」に (一覧は `generate` の表に 1 つ残す)。README のテストの置き場所・コマンド | 文書 |
| 6 | 組み込みの `seed_salt` が重ならない検査 `builtin_seed_salts_unique` | `genre.rs` の `mod tests` |

テストの本数: 移動の前 206 本 (`--list`、ignore 75 本を含む) → 後 208 本。名前 (モジュールの接頭辞を除く) で突き合わせて、消えたテストは無い。
増えたのは `score_digest` と `builtin_seed_salts_unique`。

### 13.2 使うコマンド

| 何を | コマンド | 備考 |
|---|---|---|
| ダイジェスト | `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose score_digest` | 14 ジャンル × 33 曲 |
| 作曲だけ全部 | `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose -- --test-threads=3 --skip tests::render` | 117 本 |
| 描画を 1 ジャンルに絞る | `IBGM_GENRES=j-core IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose -- --test-threads=3 tests::render` | 16 本。ジャンル専用の 8 本は飛ばす |
| 作曲の全テスト | `IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose -- --test-threads=3` | 133 本。描画は全ジャンル |
| baseline | `BIN=... JOBS=3 scripts/baseline.sh compare <dir>` | 304 ファイル |

### 13.3 文書の案から変えた点

- **描画するジャンル専用のテスト** (`*_loudness`) は `tests/genre/` ではなく `tests/render/genre/<名前>.rs` に置いた。`tests::render` の接頭辞で
  選べるようにするため (モジュールの位置がテスト名になる)。新ジャンルのテストのファイルは、作曲だけの `tests/genre/<名前>.rs` と、
  描画する `tests/render/genre/<名前>.rs` (要るときだけ) の 2 つ。
- **描画のテストの中の作曲だけの検査**: `break_build_kick_fade` の作曲の検査 (ブレイク明けのビルドのフェード) は、絞っても全ジャンルで見る
  (描画だけを絞る)。`stereo_width_and_mono` の「主要パートが中央」(作曲だけ) は描画と同じ曲を見るので、対象のジャンルだけ。どちらも
  `--skip tests::render` では流れない。
- **絞ったときのジャンルをまたぐ判定**: `gap_keeps_tail_and_fills` の「余韻の区間がある曲 6 曲以上・フィルの種類 1 つ以上」だけが該当し、
  絞ったときは飛ばして「飛ばした」と出す。ジャンル専用の描画のテストは対象外なら「IBGM_GENRES の外なので飛ばした」と出して通る。
- **ダイジェストの曲**: 前の曲ありの曲は examples の譜面ではなく固定の値 (`After` を直接書く) にした (examples を書き直すと全ジャンルの
  ダイジェストが変わってしまうため)。部分は `(head)` (曲名・テンポ・キー・コード・セクションなど)・`(master)`・トラック名 (トラックと、
  それが使う clips)。ハッシュは譜面の部分ごとの YAML (`serde_saphyr`) の FNV-1a 64 (曲の名札を前に混ぜる)。ファイルは改行の CR を
  無視して読む (Windows の checkout で CRLF になっても同じ)。
- **既定値で書き直したのは `GenreDef` と `SoundDef` だけ** (足す見込みの高いもの: バッキング `backing` は `GenreDef` の項目の予定
  (docs/backing.md 5.2)、キットの曲ごとの選択・音色の候補・ステップ型 LFO の使い方は `SoundDef`)。ほかの部品は定数だけ作り、ジャンルの
  ファイルは触っていない (項目を足す人が、その部品のリテラルに `..X::DEFAULT` を 14 ファイルに 1 回足す)。既存の行は消していない
  (全項目を書いたまま `..DEFAULT` で終える)。clippy の `needless_update` は `genre` と `tests/genre` のモジュールで許した。
  `DanceForm` は定数を作らなかった (使い道が無いと未使用の警告になる)。
- **データのジャンル (YAML) の `#[serde(default)]` は入れていない** (今の YAML は全項目を書く。項目を足すときは今どおり
  `#[serde(default)]` をその項目に付ける)。`genre/data.rs` は `..GenreDef::DEFAULT` で終える形にした (フックは全部 None で同じ)。
- **基準の表**: 3.1 の `match` ではなく、`tests/genre/mod.rs` の `&[(Genre, Limits)]` の表 + 既定値 (`Limits::DEFAULT`: 短調の上限 0.5、
  キックは見ない)。基準が既定のままのジャンルは表に足さなくてよい。`kick_punch` の表もここに移した。
- **移したのは tests/sound.rs のジャンル名で始まるテストだけ** (tests/sound.rs は 5541 → 2955 行)。tests/melody.rs の `eurobeat_*` 5 本・
  tests/structure.rs の `euphoric_climax_triplet`・tests/sound.rs の `euro_*`・`chip_*` は動かしていない。共通のテストの中の
  `matches!(g, Genre::X | ...)` の例外 (網羅でないもの。足さなくてもコンパイルは通る) も残した。
- **README の一覧**: 8 章の「名前の列挙をやめる」ではなく、`generate` の `--genre` の表に 1 つ残し、譜面の `genre` と `bench --genre` の
  2 か所をそれへの参照にした (新ジャンルで触る README の行は 1 行)。
- **ジャンルの id の一覧**: 1 行ずつ出す CLI は無い (足していない)。`infinity-bgm-cli usage` の `generate [--genre a|b|...]` から取る
  (scripts/baseline.sh と同じ) か、ダイジェストのファイル名 (`ls crates/compose/src/compose/tests/digest/`) を使う。

### 13.4 決まり

**seed_salt (6)**: 新しい組み込みのジャンルの `seed_salt` は統括が依頼の時点で割り当てる (今は 1〜14 を使用。次は 15, 16, ...)。
担当は自分で選ばない。重なりは `builtin_seed_salts_unique` が落とす。`Genre` の enum (crates/compose-std/src/compose/genre.rs)・
`BUILTIN` (と配列の長さ。crates/compose/src/lib.rs)・入口の Cargo.toml の依存は末尾に足す (並列の枝はここで必ず文字の衝突になり、
統括が「両方残す」で解く。`BUILTIN` の並びは `next_genre` の結果を変える)。2026-12-17 の crate の分割の後の置き場所は 14.2。

**id**: 複合語はハイフン入りが正式名 (`deep-house`・`electro-house`)、ハイフン無し (`deephouse`) を別名に残す。既存 14 ジャンルも
2026-12-15 にこの形に揃えた (docs/new_genres.md N8 の追記)。id は乱数に混ぜない (乱数の系列の名前にジャンルを入れるなら
`GenreDef::rng_name`。揃える前の名前を返すので、id を変えても曲が変わらない)。

**共通の処理を変えるとき (7)**: 6.3 の 1〜4 を決まりにする。要点:
1. 新しい判断は新しいラベルの乱数の系列 (`Rng::new(p.seed, "<名前>")`) か、親を消費しない派生 (`Rng::new(rng.0, "<名前>")`) で引く。
   共有の系列 (`plan`・`harmony`・`melody`・`arrange`・`sound`) から引く回数を変えない。
2. 候補の表に項目を足すときは重み 0 の既定か「ジャンルの項目が空なら引かない」。ジャンルの定義に項目を足すときは、部品の
   `DEFAULT` (と `GenreDef::DEFAULT`) に「足す前と同じ出力」の値を書き、ジャンルのファイルは触らない。
3. 2 段に分ける: (段 1) 出力を変えない下地 (ダイジェストが 1 行も変わらない)、(段 2) ジャンルごとの値 (ダイジェストが変わるのは値を
   入れたジャンルだけ)。
4. 主の系列をセクションごとに作り直すことはしない。

**記録の置き場所**: 作業の記録・実測は作業ごとの文書 (`docs/<作業>.md`) に書き、docs/metrics.md の末尾・docs/genre_character.md の
5.5 には足さない。新ジャンルの文書は `docs/genres/<名前>.md` (雛形 `docs/genres/TEMPLATE.md`)。

### 13.5 担当への依頼の雛形に足す文 (確定版)

```
- 作業中のテストは作曲だけ: `IBGM_TEST_JOBS=2 CARGO_BUILD_JOBS=2 cargo test --release -p ibgm-compose -- --test-threads=2 --skip tests::render`
  (ダイジェスト `score_digest` もここに入る)。作業中は `IBGM_GENRES=<ジャンル>` を付けて作曲だけの共通の検査も絞る (14 章)。
  main に入れる前の 1 回は絞らない。描画は自分のジャンルだけ:
  `IBGM_GENRES=<ジャンル> IBGM_TEST_JOBS=2 CARGO_BUILD_JOBS=2 cargo test --release -p ibgm-compose -- --test-threads=2 tests::render`。
  描画の全ジャンルは流さない (統括が流す)。
- 譜面が変わる変更は `IBGM_BLESS=1 cargo test --release -p ibgm-compose score_digest` でダイジェストを書き直してコミットし、
  報告に「変わったジャンルとパート」(`git diff main -- crates/compose/src/compose/tests/digest/`) を書く。依頼に無いジャンルが変わったら理由を書く。
  譜面を変えない変更 (描画・音源・文書) はダイジェストが 1 行も変わらないこと。
- 共通の処理を変えるときは 2 段に分ける (出力を変えない下地 → ジャンルの値)。新しい判断は新しいラベルの乱数の系列で引き、
  共有の系列 (plan・harmony・melody・arrange・sound) から引く回数を変えない。ジャンルの定義に項目を足すときは部品の `DEFAULT` に
  「足す前と同じ出力」の値を書き、ジャンルのファイルは触らない (docs/compose_parallel.md 13.4)。
- 新ジャンル: seed_salt は <統括が割り当てた番号>。触るのは新しい crate crates/genres/<id>/ (Cargo.toml・src/lib.rs は既存のジャンルの写し、
  src/<名前>.rs は `..GenreDef::DEFAULT`・`..SoundDef::DEFAULT` で終える)、crates/compose/Cargo.toml の依存 1 行、crates/compose/src/lib.rs の
  `BUILTIN` の末尾 1 行と配列の長さ・検査の `genre` モジュールの 1 行、crates/compose-std/src/compose/genre.rs の `Genre` の enum の末尾 1 行
  (14.2)、tests/genre/<名前>.rs と tests/genre/mod.rs の 1〜2 行 (mod と、基準が既定で
  なければ LIMITS の表)、描画するテストがあれば tests/render/genre/<名前>.rs と tests/render/mod.rs の 1 行、tests/digest/<名前>.txt (BLESS で作る)、
  docs/genres/<名前>.md (雛形 docs/genres/TEMPLATE.md)、README の `generate --genre` の表の 1 行。共通のテストのファイル・docs/metrics.md・
  docs/genres.md には書かない。
```

### 13.6 統括の検証の手順

[development.md](development.md) の「マージ前・リリース前に流すもの」(`scripts/check.sh`)。

- ダイジェストのファイル (`tests/digest/*.txt`) が衝突したら、同じジャンルを 2 つの枝が変えている。後の枝の担当に戻す。
- ダイジェストは指定したジャンルの曲だけを見る。`BUILTIN` の並び (`next_genre`) が変わる変更 (新ジャンルの追加) では、ジャンル省略の曲・
  連続再生の並びも変わる。

## 14. 重い処理の順番待ち (scripts/heavy.sh)

描画するテスト・全テストは `scripts/heavy.sh` を通して流す。札 (`/tmp/ibgm-heavy.lock`) を取れるまで待ち、1 つずつ走る。
3 つを同時に 2 並列ずつ流すと全員が同時に遅くなるが、順に広い並列で流せば、合計の時間は同じで、先に流した作業から早く終わる。

```sh
IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render      # 作曲だけ
IBGM_GENRES=<ジャンル> IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 tests::render
```

- 札を持ったまま長く待たせない: 通すのは 1 回のテストやビルドのコマンドだけ (シェルの塊を丸ごと通さない)
- 待ち時間はコマンドのタイムアウトに含まれるので、タイムアウトは長め (30 分) に取る
- 速い確認 (`score_digest`、clippy、fmt) は通さなくてよい

**作業中は作曲だけのテストも `IBGM_GENRES=<ジャンル>` で絞る。main に入れる前の 1 回 (担当の最終報告の前・統括の検証) は絞らない。**
絞ると、全ジャンルを回す共通の検査 (structure・melody・harmony・sound・mood・stereo・expression・lead_layers・space_fx の
`for g in ...`) が対象のジャンルだけを回す (`common::heavy_genres`。描画と同じ仕組み)。ジャンル専用のテスト (`tests::genre::`) は
絞りに関係なく全部流れるので、作業中は別に外して自分のジャンルの分だけ流す:

```sh
IBGM_GENRES=<ジャンル> IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render --skip tests::genre::
cargo test --release -p ibgm-compose tests::genre::<ジャンルのファイル名>     # 例: tests::genre::tech_house
```

- 絞ったときの扱い: ジャンルを合わせた数・割合の判定 (「全体で 4 割以上」など) は飛ばす。ジャンルどうしを比べる検査は、
  `bass_pattern_distribution` は絞ったジャンルどうしだけ、`melody_parts_per_genre` は絞ったジャンルと基準のジャンル (uplifting・
  big room・vox の基準のダンス系の全ジャンル) だけで比べる。決まったジャンルを見る判定 (`sound_chains` の 4 ジャンル・`step_lfo_usage` の 6 ジャンル) は
  対象の外なら飛ばす。ダイジェスト `score_digest`・曲名 `title_variety`・`bar_head_contour`・連続再生の検査などは絞らずに全部流す
  (ほかのジャンルへの波及を見るため)
- 隣のジャンルと比べる `*_source` (`tests/genre/<名前>.rs`) は、比べる相手に自分のジャンルが入っていることがある
  (`grep -l 'Genre::<名前>' crates/compose/src/compose/tests/genre/`)。それも流すか、main に入れる前の絞らない 1 回で見る


### 14.2 作曲の crate の分割の後 (2026-12-17、docs/compose_split_plan.md 5.3)

作曲は 3 種類の crate に分かれた。**テストのコマンドは変わらない** (作曲の検査は入口の crate `ibgm-compose` のテストのまま。
テストの名前 `tests::render`・`tests::genre::<名前>`・`score_digest` も、ダイジェストの場所 `crates/compose/src/compose/tests/digest/` も同じ)。

| crate | 場所 | 中身 |
|---|---|---|
| `ibgm-compose` (入口) | crates/compose | 公開の面の再エクスポート・組み込みのジャンルの表 `BUILTIN`・`GENRES`、作曲の検査 (`src/compose/tests/`) |
| `ibgm-compose-std` (共通) | crates/compose-std | 共通の処理 (`compose.rs`・`compose/*.rs`)、登録簿の型 (`Genre` の enum・`GenreDef`)、データのジャンル、ジャンルどうしで共有する部品 `compose/parts/` |
| `genre-<id>` × 30 | crates/genres/<id> | ジャンルのファイル (`src/<名前>.rs`。中身と書き方は分ける前と同じ) |

- ジャンルのファイルの道は分ける前のまま書く: `super::…` は登録簿の部品、`crate::compose::…` は共通の処理、`crate::score` などは譜面の型
  (各ジャンルの `src/lib.rs` がこの道を通す)。**ほかのジャンルの crate には依存しない**。借りたい部品は共通の `compose/parts/<貸すジャンル>.rs`
  に上げる (値も乱数の引き方も変えずに移し、使うジャンルを先頭に書く。そこを変えると使うジャンル全部が変わる)。
- ジャンルのファイルだけを変えたときは、そのジャンルの crate と入口 (とその検査) だけが作り直される (ほかのジャンルの crate は作り直されない =
  ほかのジャンルの譜面は変わっていない)。`crates/compose-std` を触ったときは全ジャンルが作り直される (ダイジェストで波及を見る)。
- 共通の処理だけの単体の検査 (3 本) は `cargo test --release -p ibgm-compose-std`。作曲の全部は `-p ibgm-compose -p ibgm-compose-std`
  (ルートで `-p` なしの `cargo test --release` は全部を含む)。
- 計測のレポート (`tests/reports/`) は feature `reports` のときだけ入る。ルートで `-p` なしに流せば入る (`cargo test --release -- --ignored
  <名前> --nocapture`、今まで通り)。`-p ibgm-compose` で流すなら `--features reports` を付ける。
- 新ジャンルの手順: `crates/genres/<id>/` を既存のジャンル (例 trap) から写し (Cargo.toml の `name`、`src/lib.rs` の `pub mod <名前>`)、
  `crates/compose/Cargo.toml` の依存に 1 行、`crates/compose/src/lib.rs` の `BUILTIN` の末尾に 1 行 (配列の長さも) と検査の `genre` モジュールに 1 行、
  `crates/compose-std/src/compose/genre.rs` の `Genre` の enum の末尾に 1 行。ワークスペースの `members` は `crates/genres/*` なので触らない。
- ジャンルのファイルだけを変えたあとは作り直す範囲が狭いので、テストの実行ファイルの作り直しが速くなる。共通の処理を変えたあとは
  全ジャンルが作り直されるので、効果は小さい (docs/compose_split_plan.md 5.3)。

### 14.1 コンテナに肩代わりさせる (scripts/sandbox.sh)

LAN の Linux のコンテナ (ssh_config の `sandbox`。20 スレッド) が使える環境では、描画するテストなどの重い処理をそちらに回せる。
`scripts/sandbox.sh` が、いまの作業場所を `.git`・`target` 抜きで送り、コンテナ側の札 (`flock ~/heavy.lock.1`〜`.3` の 3 枚。同時に 3 本まで) を取ってから流す。Mac の札とは別。

```sh
scripts/sandbox.sh 'IBGM_GENRES=<ジャンル> IBGM_TEST_JOBS=8 cargo test --release -p ibgm-compose -- --test-threads=8 tests::render' > out.txt 2>&1
```

- 並列は 8 まで (10 並列でメモリ不足と見られる停止が起きた)
- 計測のレポート (`--features reports -- --ignored <名前> --nocapture`) もコンテナで流せる。Mac の札 (`heavy.sh`) は 1 枚なので、
  全ジャンルの描画 (`baseline.sh compare`・全テスト) が札を持っている間は、短いレポートもその後ろで待つ。待たせたくない測定はコンテナへ
- 送るのは札を待つ前。待っている間に同じ作業場所から送り直すと、待っている方も新しい中身でビルドする (前後を比べるときは 1 本ずつ流す)
- 送るときに更新時刻は写さない (中身の違うファイルだけを書き、コンテナの今の時刻にする)。以前は Mac の更新時刻を写していて、
  前の回を送ってからビルドが始まるまで (札待ちを含む) の間に直したファイルが古く見え、cargo が作り直さずに前のビルドで流れたことがあった
- 再生エンジン (`ibgm-player`)・アプリのテストも、音のデバイス無しで通る。`cargo xtask web` も通る。Mac で流すのは `cargo fmt` と、node の要る `node apps/web-player/check.mjs` だけ
- 処理は接続から切り離して流す。手元の機械がスリープして接続が切れても続き、つながったら出力を続きから読む。途中で止めるときは `ssh` ではなく `sandbox.sh` を番号で止める (コンテナの処理も止まる)
- 通ったかは`test result:` の行が最後まで出ているかで見る (パイプや `;` でつないだ終了コードは当てにしない)
- 結果のファイルは戻らない。例外はダイジェスト: コマンドに `IBGM_BLESS=1` を入れると、成功したときに Mac へ写す
- 譜面のダイジェストは Mac と Linux で一致する
- コンテナで流すのはこのスクリプト経由だけ (直接 ssh して別の場所を触らない)
