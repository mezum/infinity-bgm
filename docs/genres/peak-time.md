# Peak Time Techno (`peak-time`) の本場との照合

作ったときの調査と作曲ルールは [docs/genres.md](../genres.md) の 5b 章 (「Techno」)。この文書は 2026-12-16 の本場との照合だけを書く
(tech-house・minimal-techno・detroit-techno の 10 章と同じ手順)。

- 実装: `crates/compose/src/compose/genre/peaktime.rs` (`seed_salt`: 6、id `peak-time`、別名 `peaktime`、系統 `Group::Techno`)
- テストと基準: `crates/compose/src/compose/tests/genre/peaktime.rs` (`peaktime_source` を足した)、描画は `tests/render/genre/peaktime.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/peak-time.txt`

## 1. 本場との照合 (2026-12-16)

### 1.1 調査の要点

制作の解説記事 (文章で読めたもの)。動画・譜例の画像は読めていない。[PT4] はサンプルパックの説明。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | 126〜132 (128 が中心)。広く取ると 120〜135 | [PT1] 126〜132、[PT2] 120〜135 (例は 132)、[PT5] 126 |
| ドロップの主役 | **1〜2 小節のループのリフ** / 短い句。長い旋律ではない | [PT1] 「1〜2 小節のループで足りる」、[PT3] シーケンサーのリフは 1〜2 小節、[PT2] フックは短い句 (旋律でない) |
| ベース | 16 分で転がる単純な反復、キックでサイドチェイン | [PT1] [PT2] (16 分のアルペジオ) [PT3] (キックの間の 16 分) [PT5] (16 分のローリング) |
| ドラム | 4 つ打ち、2・4 拍のクラップ、裏のオープンハット、8 分 / 16 分のハット、ドロップでライド | [PT3] (クラップ・裏のハット)、[PT1] (ドロップでライド)、[PT2] (8 分のライド、8・16 分のハット) |
| ランブル | 短いキック + リバーブを掛けてポンピングさせた低域 | [PT5] (キックの下にランブルのサブ)、[PT6] [PT7] (リバーブ + サイドチェイン)、[PT4] (ランブルのループ) |
| 和音 | 少ない。短調の短いスタブ | [PT3] 「単純な短調の和音のヒット」、[PT5] (短調のスタブ) |
| 展開 | ループを繰り返し、フィルタ・オートメーションと要素の出し入れで進める。大きなブレイクは控えめ | [PT3] (「手を挙げるようなブレイク」を避ける)、[PT1] (要素を足していく)、[PT2] (8 小節のループを 4 回以上) [PT5] |

**1 つの出典だけの点**: 構成の時刻 (イントロ 1 分 → ビルド → ドロップ → ブレイク → 2 回目のドロップ → アウトロ) [PT1]。16 小節ごとの
インパクト・8 小節ごとのスイープ [PT2]。135 BPM [PT5] (ほかより速い)。

**未確認**: 調 (短調という記述はあるが旋法の割合は無い)、スウィングの有無 (「ハットとシェイカーで揺れ」[PT1] だけ)。

### 1.2 いまの出力との差 (30 曲、ドロップはフェイクを除く。`peaktime_source` の `--nocapture`、指標は minimal-techno の `src_mean`)

| 指標 | 直す前 | 直した後 | 本場 |
|---|---|---|---|
| 前半 8 小節に主題の無いドロップ | 0 / 80 | 40 / 80 | ドロップの頭はリフ |
| ドロップの上モノの主役の繰り返しの長さ | 15.4 小節 (16 小節の主題) | 1.5 小節 (リフ) | 1〜2 小節 |
| 主役の音程の種類 | 5.7 種 | 2.7 種 | 少ない |
| 主役の音数 / 小節 | 3.6 | 7.6 | (16 分のローリング) |
| 最後のドロップの頭に主題 | 30 / 30 | 30 / 30 | - |
| ベースの音数 / 小節・キックと同じ拍 | 8.95・0.05 | 同じ | 16 分でキックの間 |
| 裏のオープンハット | 1.00 | 同じ | ある |
| BPM・曲の長さ | 124〜132・225 秒 | 同じ | 126〜132 |

差が大きく出典が一致したのは「ドロップの主役」だけ。ほか (BPM・ベース・ドラム・ランブル・和音・展開) はいまの作りで合っている。

### 1.3 直した点

- **ドロップの主役を 1〜2 小節のリフに** (`Hooks::mixed` の `mixed`): 主題と同じ音色・歪みのトラック `stab_loop` を足し、ドロップ (フェイクを除く) の
  全小節で曲ごとに 1 つ選んだ型 (`RIFF`、新しい乱数の系列 `peak-time-riff`) を主音から繰り返す。型は 16 分の裏を転がす 1 小節 2 種と、
  2 小節目の終わりだけ変える 2 小節 2 種。度数は 1・5・7・8 だけ (どの和音の上でも半音でぶつからない)。ディレイで飛ばし、リバーブは
  付けない (1 曲 7 本まで)。
- **長い主題は後半から**: 最後でなく、すぐ後にドロップが続かないドロップでは、主題 (`lead`) を前半 8 小節から外して後半 8 小節で足し、
  オクターブ上の `lead2` は外す。最後のドロップ (とダブルドロップ) は頭から主題が揃う。detroit-techno・minimal-techno と同じ規則。
  同じモチーフの繰り返し (`lead_loops`) が後半の頭をまたぐときは、後半の分だけ残す (`four_bar_grid` に当たったため。`lead2` の重ねと同じ切り方)。
- **アルペジオ**: 主題を前半から外すドロップでは後半の頭から (detroit-techno と同じ)。
- アプリの説明文 (`src/ui.rs` の `genre_blurb`) を実態に合わせた (「旋律はほぼ無く」→ リフと、後半・最後のドロップの主題)。

### 1.4 直さなかった点と理由

- BPM (124〜132): 出典の 126〜132 とほぼ同じ。下端 124 は [PT2] の 120〜135 の内側なので残した。
- ランブル (曲の 3/4)・ブレイク (曲あたり 0.4 個 3.5 小節): 出典と合っている (ランブルの有無の割合は出典に無い)。
- スウィング: 出典が 1 つだけで具体的でない。

### 1.5 憶測で決めた点

- リフの型 4 種 (16 分の位置と 1・5・7・8 度の並び) は出典の「1〜2 小節のループ」「16 分のローリング」からの推測。具体的な譜例は読めていない。
- リフの音量は主題の 0.85 倍 (主題と同時に鳴る最後のドロップで主題が埋もれないように)。

### 1.6 ほかのジャンルの検査から外したもの

peak-time は「主題が頭から鳴る隣のジャンル」として比べられていた。今回の直しで前提が崩れたので、相手のジャンルの出力・基準は変えずに、
比較から peak-time だけを外した。

| 検査 | 外したもの |
|---|---|
| `electro_house_source` | 比較の列から peak-time を外した (頭が短い繰り返しのドロップは 2 割未満、の相手) |
| `minimal_techno_source` | 比較の列から peak-time を外した (前半に主題の無いドロップ・主役の音程・繰り返しの相手) |
| `detroit_techno_source` | 「前半に主題の無いドロップ」の相手を deep-house だけに、「ドロップの頭の主題が peak-time の 8 割未満」の条件を外した (スタブの発音 2 発以上は残す) |
| `acid_techno_source` | 比較の列から peak-time を外し、peak-time を見ていた「主題の鳴るドロップの小節」「ドロップのベース」の相手の条件を外した |
| `hard_techno_source` | 「主役の音程」「主役の繰り返し」の相手を rawstyle・gabber だけに (2 行) |

`electro_house::drop_heads` は `peaktime_source` から使うため `pub(crate)` にした。

### 1.7 ユーザーへの質問の案 (回答済み: 2 章)

1. ドロップの頭の 16 分のリフ (主題と同じ音色) は peak-time らしく聴こえるか。— いまは 1〜2 小節の型を全部のドロップで繰り返す。
2. 長い主題は「最後でないドロップは後半 8 小節から、最後のドロップは頭から」でよいか (主題を最後のドロップだけにする案もある)。— いまは後半から。
3. 主題とリフが同時に鳴る区間 (ドロップの後半・最後のドロップ) はうるさくないか。— いまはリフを主題の 0.85 倍で重ねている。
4. テンポの下端 124 BPM は遅すぎないか (出典は 126〜132)。— いまは 124〜132。
5. ランブルが無い曲 (1/4) があってよいか。— いまは 3/4 の曲で鳴る。

### 1.8 出典

- [PT1] Beatportal「Step-by-Step Guide to Producing Peak Time Techno in the Style of Layton Giordani, Eli Brown, and Adam Beyer」
  https://www.beatportal.com/articles/783088-step-by-step-guide-to-producing-techno-peak-time-driving-in-the-style-of-layton-giordani-eli-brown-and-adam-beyer
- [PT2] EDMProd「How to Make Techno」 https://www.edmprod.com/how-to-make-techno/
- [PT3] MusicRadar「9 ways to make better techno」 https://www.musicradar.com/tuition/tech/9-ways-to-make-better-techno-619005
- [PT4] Loopmasters「Peaktime Driving Techno」(パックの説明) https://www.loopmasters.com/genres/199-Peak-Time-Driving/products/17532-Peaktime-Driving-Techno
- [PT5] The Producer School「How to Create Drumcode Style Techno」 https://theproducerschool.com/blogs/featured-blogs/how-to-create-techno-beats-inspired-by-drumcode-artists
- [PT6] Attack Magazine「Adding reverb to a techno kick」 https://www.attackmagazine.com/technique/tutorials/adding-reverb-techno-kick/
- [PT7] Attack Magazine「Dark techno rumble」 https://www.attackmagazine.com/technique/beat-dissected/dark-techno-rumble/

## 2. ユーザーの仕様 (回答 4 通目、2026-12-16 夜)

1.7 の質問への回答 (前提: シンセ合成のみ)。**ウェブの調査 (1 章) より優先する仕様**として扱う。全ジャンルを通じた優先度の 4 が peak-time の 2。

### 2.1 仕様 (全文)

(回答の原文は公開のリポジトリには載せていない。)

### 2.2 直した点と聴こえ方

- **4. テンポ**: 124〜132 → **128〜135 BPM** (`bpm`。範囲の中央は 131.5 で、連続再生のテンポの歩みが中央の側へ寄るので 130〜132 が中心になる)。
  `peaktime_shape` の範囲も 128〜135 に。docs/genres.md 5b.1 の BPM の行も直した。
  - ほかのジャンルの検査で peak-time の BPM と比べているもの (grep `Genre::PeakTime`): `detroit_techno_source` の「BPM が peak-time より低い」だけ
    (detroit-techno は 120〜126 なので通る)。acid-techno (132〜144) とは 132〜135 で帯が重なるが、acid-techno・hard-techno (145〜155) の検査は
    BPM で peak-time と区別していない (比べるのは主役の音程・スタブ・セクション)。`IBGM_GENRES=peak-time` の作曲だけの検査 192 本 (ジャンル専用の
    検査は全ジャンル分) と ibgm-player の `tempo_follows_genre` (Mac) が通った。
  - 聴こえ方: 124〜127 BPM のゆったりした曲が無くなり、どの曲も 128 以上で押す。
- **1. リフの音使い** (`RIFF`): いまの型 4 種は度数 1・5・7・8 だけだった。王道の往復の型を 3 種足した (7 種から曲ごとに 1 つ):
  主音と 2 度上の往復 `pt_riff_step` (フリギアは♭2 = 半音上、ほかは全音上)、5 度と短 7 度の往復の 2 小節 `pt_riff_57` (2 小節目の終わりで
  主音・オクターブへ)、主音・3 度・5 度の転がり `pt_riff_m3`。乱数の系列 (`peak-time-riff`) は同じで、候補が増えた分だけ曲ごとの型が変わる。
  - 聴こえ方: 10 曲に 4 曲ほどで、リフが主音と半音 / 全音上を行き来する (フリギアでは不穏に擦れる) か、5 度と短 7 度を行き来する。
  - 検査: `peaktime_source` に「リフに 2 度上 (♭2・2) か短 3 度がある曲が 2 割以上」を足した (30 曲で 10 曲)。主役の音程の種類 2〜3 種の
    検査はそのまま通る (2.63 種)。
  - 憶測: 型の 16 分の位置。`pt_riff_m3` の 3 度はスケールの 3 度なので、ミクソリディア (曲の 1 割) では長 3 度になる (仕様は短 3 度)。
