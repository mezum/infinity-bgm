# Uplifting Trance (`uplifting`) の作曲ルール

古い 14 ジャンルの 1 つ。作ったときの調査と作り方は docs/genres.md の 2 章 (Trance → `uplifting`) にある。この文書には本場との照合 (11 章) だけを書く
(1〜10 章は docs/genres.md 2 章を参照)。

- 実装: `crates/compose/src/compose/genre/uplifting.rs` (`seed_salt`: 2)
- テストと基準: `crates/compose/src/compose/tests/genre/uplifting.rs`、曲全体を描画するテストは `tests/render/genre/uplifting.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/uplifting.txt`

## 11. 本場との照合 (2026-12-16)

ユーザーの指摘 (本場の曲と比べてジャンルに沿っていないものが多い。雰囲気でなく作り方を調べ、憶測で組まない) を受けて、制作の解説・百科事典・
製作者の話を調べ (11.1)、いまの出力を数え (11.2)、差を直した (11.3)。手順は tech-house の 10 章・uk-hardcore の 11 章と同じ。

### 11.1 調査の要点

制作の解説・記事 (13 件)。文章で読めたものだけ (動画・講座の中身は読めていない)。[UP7] (Armin van Buuren の講座) は検索の抜粋だけ
(本文は 403)。[UP5] [UP6] [UP9] は製作者のブログ・道具の販売元で、数字は「慣習」程度。[UP10] は生成記事らしい箇所がある (信頼度を下げた)。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | 136〜142、中心は 138 | [UP1] 135〜140、[UP4] 「reaches for 138」、[UP5] 136〜140・138、[UP6] 136〜142・138、[UP8] 138 (古典)、[UP3] 140 (130〜150) |
| 調 | 短調が主。高揚は短調の中の長三和音 (VI・III・VII) から | [UP5] 「Almost always minor」、[UP6] F・G・B♭・F♯ マイナー、[UP3] 「most trance is in a minor key」、[UP4] 短調が多いが長調もある |
| 和音 | i–VI–III–VII、1 コード 1 小節、4〜8 小節のループ。和音は 4 つ前後の単純なもの | [UP5]、[UP4] 「around four chords」、[UP2] 長短の釣り合い |
| **主題の出し方** | **主旋律はブレイクダウンで初めて (静かに) 出し、ブレイク明けのドロップでリードが全開で鳴らす**。ブレイクより前は和音の進行・アルペジオ・関連する動機まで | [UP5] 「revealed quietly in the breakdown and returns on the lead when the kick comes back」、[UP4] 「exposed in the breakdown and returns at the climax」、[UP7] 和音の進行はブレイクの前から、旋律はブレイクで初めて入る、[UP9] 主旋律の初出はブレイク (柔らかい音色)、前のブレイクは「主旋律に関係するが主旋律ではない」プラック、[UP12] ブレイクで主題を予告し、クライマックスで全主題 |
| ブレイク | キック・ベース・ハットを抜き、パッド・ストリングス・主旋律だけ。いちばん盛り上がる場面 | [UP4] 「genuinely empty」、[UP11] 「hands in the air moment ... is usually the breakdown」、[UP13] 弦・効果音・声だけに、[UP2] 長いブレイク、[UP5] [UP6] [UP9] |
| ブレイクの長さ | 32 小節が既定 (32〜64、もっと長い例も) | [UP5] 32、[UP6] 32〜64、[UP9] 64〜96、docs/genres.md 2.2 の [3] 32〜64 (食い違い: [UP4] は「8 か 16 小節」) |
| ベース | キックの間 (8 分裏) の短い音か 16 分のローリング。和音の根音を追う。サイドチェイン | [UP4] 「eighth-note bass sitting between the kicks」、[UP5] 裏ごと・根音・16 分のロール、[UP13] 「between the kicks」、[UP3] 裏の短い音、[UP6] 裏かローリング、[UP8] 16 分のオフビート |
| ドラム | 4 つ打ち、2・4 拍のクラップ、裏 / 16 分のハット | [UP3] [UP8] [UP13] [UP6]、[UP9] 16 分のクローズドハットと裏のオープンハット |
| ビルド | スネアロール (4 分 → 32 分へ加速)・ライザー・フィルタ | [UP4] [UP6] [UP9] 8 分 → 16 分 → 32 分、[UP11] |
| 音色 | 7 声以上のデチューンのスーパーソー (オクターブ上を重ねる)、16 分のトランスゲート、柔らかいパッド | [UP5] [UP6] [UP4]、[UP11] JP-8000 系 |
| 曲の長さと形 | 6〜8 分の 12 インチ版。イントロ 16〜32 小節 (DJ 用のドラム) → … → ブレイク → ビルド → ドロップ 32〜64 → アウトロ 16〜32 | [UP6] [UP9] [UP5] [UP11] (ラジオ版 3 分半) |

**1 つの出典だけの点**: ドロップの 2 回目で 1 つだけ層を足す (オクターブ上・声など) [UP9]。ドロップの 9〜16 小節で対旋律、17〜24 小節で 5 度上へ
[UP9]。ブレイクを 8 小節 × 4 (空白 → 予告 → 頂点 → 戻し) に分ける [UP9 系の別記事]。ドロップ直前の 2 拍の無音 [UP9] (決定済みの「最長 2 拍」と同じ)。
sus 和音を「心地よいより 1 小節長く」[UP4]。キックを抜いた別のブレイク (キック・ベースを残して上モノを替える) [UP13]。

**食い違い**: ブレイクの長さ (上の表)。ドロップの有無 — [UP3] は「伝統的なドロップは少なく、ビルドが解決したらブレイクへ」。

**未確認**: 主旋律の 1 小節の音数・音価 (「単純で覚えやすい」[UP11] [UP6] まで)、ブレイクより前のドロップを何回置くか、パーカッションの型。

### 11.2 いまの出力との差 (30 曲。同じ指標で近いジャンルも。`uplifting_source` の `--nocapture`)

比べる相手は、いま別の担当が触っていないジャンル (uk-hardcore: スーパーソーとトランス風のブレイク、eurobeat: 長い主題、tech-house: 短いフック)。

| 指標 | 本場 (11.1) | uplifting 前 | **uplifting 後** | uk-hardcore | eurobeat | tech-house |
|---|---|---:|---:|---:|---:|---:|
| **主旋律 (lead) の音のうち最初のブレイクより前の割合** | 0 (主題はブレイクで初めて) | **(前は全ドロップで鳴る)** | **0.00** | 0.39 | 0.24 | 0.23 |
| **最初のドロップで lead の鳴る小節** | (ブレイクの前なら無し) | **1.00** | **0.03** | 1.00 | 0.10 | 0.50 |
| 最後のドロップで lead の鳴る小節 | 全開 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| ブレイクの数・平均の長さ (小節) | 1〜2・32 が既定 | 1.07・15.3 | 同じ | 1.30・14.5 | 0.37・2.9 | 1.10・8.0 |
| ブレイクでキックの鳴る割合 / 主題 (lead か鍵盤) の鳴るブレイク | キック無し・主題 | 0.00 / 0.97 | 同じ | 0.00 / 1.00 | 0.37 / 0.23 | 0.00 / 1.00 |
| ドロップで和音 (ゲート) の鳴る小節 | 全編 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| ドロップの 4 つ打ち / クラップが 2・4 拍 / オープンハットが裏 / 16 分のハット | どれも | 0.94 / 0.78 / 1.00 / 1.00 | 同じ | 0.95 / 0.78 / 1.00 / 1.00 | 0.93 / 0.00 / 1.00 / 0.00 | 0.97 / 0.78 / 1.00 / 1.00 |
| ベースの発音 頭 / 8 分裏 / 16 分裏、キックと同じ拍 | キックの間 | 0.09 / 0.43 / 0.47、0.10 | 同じ | 0.00 / 0.50 / 0.50、0.01 | 0.20 / 0.55 / 0.25、0.21 | 0.54 / 0.18 / 0.28、0.53 |
| ドロップの前のスネアロール | 有り | 0.96 | 同じ | 1.00 | 0.73 | 0.96 |
| ドロップの数・長さ (小節)、最初のドロップまで (小節)、曲 (秒) | ドロップ 32〜64、6〜8 分 | 2.73・16、41.6、228 | 同じ | 2.83・16、45.3、193 | 5.77・12.5、14.7、219 | 3.20・16、32.8、224 |
| BPM、長調系の曲 (旋法) | 138 前後、短調が主 | 138.3、0.27 (短調 22・長調 8) | 同じ | 171.6、0.07 | 154.9、0.23 | 125.4、0.07 |

外れ: ① **主題をブレイクより前のドロップで全部鳴らしていた** (ブレイクで鍵盤が弾く主題は、すでに 1〜2 回聴いた旋律の再演になっていた。
出典は主題の初出をブレイクにし、前は和音・アルペジオで押す)。② ブレイクの長さ (16 小節まで) は出典の既定 (32) より短いが、ユーザーの決定
(コミット deb8daa「32 小節は長く感じる」) を残す。③ ドロップ 1 つの長さ (16) は出典 (32〜64) より短いが、ダブルドロップ (16 + 16) が 30 曲中
およそ半分あり、曲の長さの仕様 (2:00〜5:00) の中では妥当。ほか (BPM・短調・i–VI–III–VII・キックの間のベース・4 つ打ち・2・4 拍・裏のハット・
16 分のハット・スネアロール・ゲートのスーパーソー・キックの止まるブレイク) は合っている。

### 11.3 直した点

- **主題はブレイクダウンで初めて出す** (`Hooks::mixed` の `mixed`): 最初のブレイクより前のドロップ (フェイクを含む) から、主旋律と重ね
  (名前が `lead` で始まるトラック: `lead`・`lead2`・`lead_dbl`・`lead_oct`・`lead_pluck`・`lead_click`) を外し、その直後のビルドの
  主旋律のロール (前のドロップの主題から作るもの。共通の検査 `build_roll` の「直前の主旋律が無いビルドにロールは無い」) も外す。
  ブレイクの無い曲 (谷がフェイクのビルドの曲) は変えない。乱数は引かない (ほかのパートの譜面・音量・エフェクトは 30 曲で同じことを確かめた)。
  - 聴こえ方: ブレイクより前のドロップは、ゲートで刻んだスーパーソーの和音・16 分のアルペジオ・ローリングベース・ドラムで押し、
    ヴァース・イントロの予告 (`Tease::Fragment` ほか) は変えていない。ブレイクで鍵盤 (ピアノ / エレピ) が主題を初めて通して弾き、ビルドのロールを経て、
    ブレイク明けのドロップでスーパーソーの主題が初めて全開で鳴る (「待っていた旋律が来る」形)。ブレイク明けの最後の山は前と同じ。
- 検査 `uplifting_source` (30 曲、uk-hardcore・eurobeat・tech-house と同じ指標): 最初のブレイクより前の主旋律 1 % 以下 (近い 3 つは 15 % 以上)、
  最後のドロップの主題 95 % 以上、ブレイクにキック無し・主題の鳴るブレイク 9 割以上、ドロップの和音 95 % 以上、ベースのキックと同じ拍 15 % 以下で
  tech-house の 3 分の 1 未満、4 つ打ち 9 割・2・4 拍のクラップ 7 割・裏のオープンハット 95 %・16 分のハット 9 割以上、スネアロール 9 割以上、
  平均 136〜140 BPM・長調系 4 割以下。
- アプリの説明文 (`src/ui.rs` の `genre_blurb`): 「スーパーソーの和音と長い旋律 / ブレイクで静まり、ビルドで盛り上げる」を
  「ゲートで刻むスーパーソーの和音 / 長い主旋律はブレイクで初めて現れ、明けのドロップで全開に」に。
- 譜面のダイジェスト: 変わったのは uplifting の `(head)`・`lead` 系 6 本・`keys`・`vox` だけ (`keys`・`vox` は音符・音量・エフェクトが同じ。
  主旋律と共有する clip の扱いでハッシュだけ変わった)。

### 11.4 直さなかった点と理由

- **ブレイクの長さ** (いまは最大 16 小節、平均 15.3): 出典の既定は 32 ([UP5] [UP6] [UP9]、[UP4] は 8〜16)。ユーザーの決定 (deb8daa) を残す。
  **調査と決定がぶつかった点** (質問 1)。
- **ドロップの長さ** (1 つ 16 小節、ダブルドロップで 32): 出典は 32〜64。曲の長さ (2:00〜5:00) の範囲で 6〜8 分の 12 インチ版を縮めた形なので
  変えない (質問 2)。
- **ブレイクより前のドロップの数** (いまは 1〜2): 出典は「ブレイクの前は和音・アルペジオ」までで、何回置くかは未確認。[UP3] はドロップ自体が
  少ないと書く。変えない。
- **主旋律の音数・長さ** (ドロップで 16 小節の主題、1 小節に約 4 音): 出典は「単純で覚えやすい」「2 小節の問いと 2 小節の答え」[UP5] まで。
  いまの主題 (8 小節 = 問い 4 + 答え 4、2 小節の動機) と矛盾しない。
- **ベースが拍の頭に来る 1 割**: アシッド風の型 (`bass_acid`) とフィルの分。出典はローリング / 裏が主で、主の型は合っている。
- イントロ 16〜32 小節 (DJ 用): 先頭 setup 8 小節は決定済みの仕様。いまも最初のドロップまで平均 41.6 小節あり、合っている。

### 11.5 仮に決めた点

- ブレイクより前の**フェイクのドロップ**からも主題を外したこと: 出典は「主題の初出はブレイク」まで。フェイクだけ残す理由が無いので揃えた (**憶測**)。
- ヴァースの主題の断片 (予告、`Tease::Fragment`) は残したこと: [UP9] の「主旋律に関係する動機」・docs/genres.md 2.2 の「断片化した予告」に当たると見た。
- 検査の比較相手の値 (近い 3 つは 15 % 以上が前): 出典に数字は無い。区別が出ていることを見るための値。

### 11.6 共通の検査で当たったもの

- `build_roll`: 主題を外したドロップの直後のビルドに、前の主題から作ったロールが残った (直前の主旋律が無いのにロール)。ロールも外して通った。
- そのほかの作曲の共通の検査 (`melody_quality`・`climax_alignment`・`form_energy_curve` など。`IBGM_GENRES=uplifting`) と `melody_parts_per_genre`
  (keys の基準のジャンル。keys は変えていない) は通る (11.7)。

### 11.7 検証

main を取り込んだ後 (2026-12-16):

- 作曲だけ全部 (絞らない。LAN のコンテナ): 184 本すべて通る (`score_digest`・`melody_parts_per_genre`・ほかのジャンルの `*_source` を含む)
- 描画 (`IBGM_GENRES=uplifting ... tests::render`、LAN のコンテナ): 40 本すべて通る (`uplifting_loudness`・`stereo_width_and_mono` を含む。
  外したのは主旋律の音符だけで音量の設定は変えていない)
- `cargo clippy --release --all-targets` 警告 0、`cargo test --release -p infinity-bgm` 通る、`cargo fmt --check` 通る

### 11.8 ユーザーへの質問の案

1. ブレイクの長さ: 16 小節が上限のままでよいですか? (いまの状態: 平均 15 小節。解説記事の多くは 32 小節を既定、もっと長い例もあると書く)
2. ドロップの長さ: 山は 16 小節 (半分ほどの曲は 16 + 16 の 32 小節) で足りていますか? (いまの状態: 解説記事は 32〜64 小節)
3. 主題の初出: ブレイクより前のドロップで主旋律が鳴らなくなったのは、本場の曲の聴こえ方に近いですか? (いまの状態: 前のドロップは和音のゲートと
   アルペジオだけ、ブレイクで鍵盤が初めて主題を弾き、明けのドロップでスーパーソーが全開)
4. ブレイクより前のドロップ: 主旋律の代わりに、主題に関係する短い動機 (プラックなど) を鳴らした方が近いですか? (いまの状態: 何も足していない)

### 11.9 出典

- [UP1] Wikipedia: Uplifting trance https://en.wikipedia.org/wiki/Uplifting_trance
- [UP2] LANDR: Trance Music Production https://blog.landr.com/trance-music-production
- [UP3] Native Instruments: How to make trance music https://www.native-instruments.com/blogs/blog/trance-music
- [UP4] Orphiq: What Is Trance Music? BPM, Breakdowns, and Origins https://orphiq.com/resources/what-is-trance-music
- [UP5] Trance Tools: How to Make Uplifting Trance, Step by Step https://trancetools.com/guides/how-to-make-uplifting-trance/
- [UP6] omarg2: What is Uplifting Trance? https://omarg2.com/blog/what-is-uplifting-trance.html
- [UP7] MasterClass: Armin van Buuren Teaches Dance Music, Arranging a Track (検索の抜粋だけ) https://www.masterclass.com/classes/armin-van-buuren-teaches-dance-music/chapters/arranging-a-track
- [UP8] The Producer School: 5 Essential Bass Patterns (hard house と trance) https://theproducerschool.com/blogs/featured-blogs/5-essential-bass-patterns-that-define-hard-house-and-trance-music
- [UP9] Myloops: Uplifting Trance Arrangement, The 8-Minute Blueprint https://www.myloops.net/how-to-arrange-an-uplifting-trance-track-from-start-to-finish
- [UP10] musicproductionwiki: How to make trance (生成記事らしい。信頼度低。使っていない) https://musicproductionwiki.com/articles/how-to-make-trance
- [UP11] Sound On Sound: Secrets of house & trance https://www.soundonsound.com/techniques/secrets-house-trance
- [UP12] melodigging: Uplifting trance (検索の抜粋だけ。本文は 404) https://www.melodigging.com/genre/uplifting-trance-14507
- [UP13] MusicRadar: 26 trance tips https://www.musicradar.com/tuition/tech/26-trance-tips-34006
