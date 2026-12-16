# Synthwave (`synthwave`) の作曲ルール

- 実装: `crates/compose/src/compose/genre/synthwave.rs` (`seed_salt`: 9)
- テストと基準: `crates/compose/src/compose/tests/genre/synthwave.rs`、曲全体を描画するテストは `tests/render/genre/synthwave.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/synthwave.txt`
- 作ったときの調査と仕様: [docs/genres.md](../genres.md) の「5e. Synthwave」(この文書は照合の章だけ)

## 10. 本場との照合 (2026-12-16)

古い 14 ジャンルの照合 (docs/genres/tech-house.md 10 章と同じ手順)。制作の解説を調べ (10.1)、いまの出力を数え (10.2)、差を見た。
**結論: いまの作りは出典の一致する点をすべて満たしているので、曲は変えず、検査 `synthwave_source` とこの文書だけ足した**
(future-house の照合と同じ形)。シンセウェーブには EDM の「ドロップ」の文化が薄いので、ほかのジャンルの照合の型
(ドロップの頭を短いループに) は当てはめていない。ここでの「ドロップ」は歌もの型のサビ (主題のリード) に当たる。

### 10.0 想定のサブジャンル

**outrun 寄り (Kavinsky・Mitch Murder・Lazerhawk 系) に、dreamwave の柔らかい上物を混ぜたもの**。
- outrun: 明るく陽気、初期はほぼ歌なしの器楽 [SW1][SW9]。ここでは短調が主だが長調・ミクソリディアが半分 (下の旋法)、借用の bVI–bVII の明るい陰り、
  テーマは retro / city / race、サビは 4 つ打ち。
- dreamwave (Timecop1983 など) の要素: Juno 風のコーラスのパッド、DX 風のエレピ (イントロ・落ちサビ) [SW8][SW9]。テンポは dreamwave (80〜110 [SW8]) より速め。
- darksynth (Perturbator・Carpenter Brut。ホラー映画音楽・インダストリアル・メタル寄り [SW1][SW2][SW9]) は**作っていない**。

### 10.1 調査の要点

制作の解説・記事・チュートリアル (15 件)。アーティスト本人の制作インタビューは見つからなかった (Timecop1983 の記事は読めず)。
[SW3] はサンプル販売元の記事、[SW12] [SW14] は宣伝記事 ([SW14] はローマ数字の誤りが多い)。[SW10] はフォーラムの投稿。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| テンポ | 80〜118 が主、速い曲 (outrun) は 128〜140。作例は 95〜115・100・90・140 | [SW1] [SW3]、作例 [SW4] [SW5] [SW6] [SW7] |
| サブジャンル | outrun (明るい)・dreamwave (遅く柔らかい)・darksynth (暗い、outrun の逆) | [SW1] [SW2] [SW8] [SW9] |
| 歌 | ほぼ歌なし (器楽) | [SW1] [SW9] |
| スネア | 2・4 拍、ゲートリバーブ (リバーブの後にゲート) | [SW3] [SW4] [SW5] [SW6] [SW7] |
| キック | 1・3 拍だけ [SW3] [SW4] と 4 つ打ち [SW5] [SW7] の両方 | 同左 |
| ハット | 16 分 [SW4] [SW7]、4 分か 8 分 [SW3]、強弱はほぼ一定 | 同左 |
| タム | 小節末のタムのフィル | [SW3] [SW7] |
| ベース | 和音の根音を 4 分 / 8 分 [SW3]・16 分 [SW6] で連打、根音を追う [SW5]、キックでサイドチェイン | [SW3] [SW5] [SW6] [SW7] [SW12] |
| アルペジオ | 欠かせない要素。16 分 [SW7]、4 音の上行 + ディレイ [SW6] | [SW3] [SW6] [SW7] ([SW13] は抜粋のみ) |
| 調 | 短調が中心、長調はポップ寄り (比率の数値は無い) | [SW3]、検索の抜粋 |
| 和音の彩り | add9・maj7 | [SW6] [SW14] |
| リード | 単音の saw / 矩形波、ビブラート、ポルタメント / グライド、強いリバーブ | [SW3] [SW5] [SW6] |
| パッド | アナログのデチューンのパッドをローパスでこもらせる | [SW3] [SW12] |
| 構成 | パートを 4 小節ごとに積み上げる。ハットは途中から入ることが多い | [SW3] [SW7] |
| スウィング | 無し (ストレート) | [SW4] (「Swing: none」) [SW7] |

**1 つの出典だけの点**: 歌もの型の構成 (イントロ 8 → ヴァース 16 → プリコーラス 8 → コーラス 16 → ポストコーラス 4 → … → ブリッジ → コーラス → アウトロ) [SW5]。
器楽の曲はテクノ寄り (イントロ 8 → メイン 16 → 2 小節のブレイク → アウトロ)、サビ・山場の無い曲が多い [SW10]。1 小節に 4 和音もよくある [SW3]。
繰り返しの多い覚えやすい旋律 [SW5]。ブラス系のリード [SW5]、和音のスタブ (長 1 + 短く切った 3 で 1 小節) [SW6]。オクターブのベース [SW12]。
付点 8 分のディレイ [SW12]。ギターの二重録り [SW5]。dreamwave は 80〜110 BPM [SW8]。

**未確認**: 最後のサビの転調の頻度 (一般のポップの定番としての説明だけ [SW15])、サックスのソロ・DX7 のエレピ・Juno のコーラス
(名前を挙げた本文が無い)、i–VI–III–VII が定番という話 (抜粋のみ)、どのサブジャンルが「中心」か、darksynth のテンポ。

### 10.2 いまの出力 (30 曲。`synthwave_source` の `--nocapture`。参考に deep-house)

| 指標 | 本場 (10.1) | synthwave | deep-house (参考) |
|---|---|---:|---:|
| テンポ (平均) | 80〜118 | 109.8 (104〜116) | 121.5 |
| 旋法 | 短調が中心 | 短調 15・長調 12・ミクソリディア 3 | ドリア 12・短調 14・長調 4 |
| ヴァースでキックが 1・3 拍型の小節 | 1・3 拍 / 4 つ打ちの両方 | 0.94 (残りは展開前のリズム変化) | 0.00 |
| サビで 4 つ打ちの小節 | 同上 | 0.95 (同上) | 0.97 |
| サビで 2・4 拍のスネアの小節 | 2・4 拍 | 1.00 (ゲートリバーブ、`synthwave_sound`) | 1.00 |
| サビのハットの発音位置 / 小節 | 8 分〜16 分 | 15.1 | 13.1 |
| サビのベースの音数 / 小節・1 小節の音程 | 根音の 8 分 / 16 分の連打 | 15.7・1.17 | 5.1・1.34 |
| サビのベースのうち和音のベース音 (オクターブ違いを含む) | 根音を追う | 0.996 | 0.95 |
| サビでアルペジオの鳴る小節・発音位置 / 小節 | 欠かせない、16 分 | 0.84・10.3 | 0.00 |
| サビで主題 (lead) の鳴る小節 | (器楽の主旋律) | 1.00 | 1.00 |
| 和音の数 / 小節 | 1 小節 1 和音 (4 和音もある [SW3]) | 1.10 | 1.02 |
| タムのフィルのある曲 | 小節末のタム | 0.90 | 0.00 |
| ヴァースのある曲 (歌もの型) | [SW5] だけ | 1.00 | 0.97 |
| 最初のサビまで (小節、セットアップ込み) | イントロ 8 [SW5] | 32.0 | 31.7 |
| 転調のある曲 (一時転調を含む) | 未確認 | 0.50 | 0.00 |
| 曲の長さ (秒) | — | 277 | 215 |
| スウィング | 無し | 無し (`synthwave_sound`) | あり |

### 10.3 結論 (直さなかった点と理由)

出典の一致する点 (ストレート、2・4 拍のゲートリバーブのスネア、1・3 拍 / 4 つ打ちのキック、8〜16 分のハット、根音の連打のベースと
サイドチェイン、16 分のアルペジオ、短調が中心、モノのグライドのリード、タムのフィル、テンポの帯) はすべて満たしている。曲は変えていない。

- **テンポ 104〜116** (出典の主な帯は 80〜118): DJ で他のジャンルと繋ぐために遅い帯の上側にした作ったときの決定 (docs/genres.md 5e.1) のまま。帯の中ではある。
- **歌もの型の構成** ([SW5] だけ。器楽のテクノ寄りの積み上げ型 [SW10] もフォーラムの 1 件): 出典が 1 つずつで分かれるので変えない。
- **転調 (一時転調を含め 5 割の曲)**: シンセウェーブでの頻度は未確認。質問にする。
- **1 小節に 4 和音** ([SW3] だけ): いまは 1 小節 1 和音が主 (1.10)。
- **サックス・ギターのソロ** (未確認・[SW5] だけ): 作っていない。

### 10.4 仮に決めた点

- サブジャンルを outrun 寄り (10.0) と書いたのは、作ったときの値 (明るい借用和音・race / city のテーマ・4 つ打ちのサビ) からの判断。出典に「中心のサブジャンル」の記述は無い。
- 検査の基準 (1・3 拍型 9 割以上、4 つ打ち 9 割以上など) は、展開前のリズム変化 (`acc_*`) の小節を除いて全部になることから決めた。

### 10.5 検査

`synthwave_source` (30 曲): テンポ 100〜118、ヴァースのキックが 1・3 拍型の小節 9 割以上、サビの 4 つ打ち 9 割以上、サビの 2・4 拍のスネア
9.5 割以上、ハット 8 分以上、サビのベース 8 音 / 小節以上・1 小節の音程 1.3 種以下・和音のベース音 9 割以上、アルペジオがサビの半分以上、
和音 0.6〜1.4 / 小節、タムのフィル 6 割以上の曲、ヴァースのある曲 9 割以上。deep-house は参考に出すだけ (比べない)。
既存の `synthwave_sound` (ゲートのスネア・スウィング無し・モノのリード) と `synthwave_shape` (テンポ・短調系・ドロップのベースの型) はそのまま。

### 10.6 ユーザーへの質問の案

1. テンポはいま 104〜116 (平均 110) です。出典の主な帯 80〜118 に合わせて、もっと遅い (90 台の) 曲も出しますか (DJ の繋ぎで重ねられない曲が増えます)。
2. 転調はいま半分の曲で起きます (最後のサビで 1〜2 半音上げる・ブレイクの一時転調)。シンセウェーブとして多すぎますか。
3. 構成はいま全曲が歌もの型 (A メロ → B メロ → サビ) です。サビの無い、パートを積み上げるだけの器楽型の曲も混ぜますか。
4. いまは outrun 寄り (明るめ) です。Perturbator のような暗い darksynth 寄りの曲も欲しいですか。
5. いまサックス・ギターのソロはありません (エレピとブラスのシンセだけ)。80 年代風のサックスのソロは欲しいですか。

### 10.7 出典

- [SW1] Wikipedia「Synthwave」 https://en.wikipedia.org/wiki/Synthwave
- [SW2] Wikipedia「Darksynth」 https://en.wikipedia.org/wiki/Darksynth
- [SW3] Mode Audio「Synthwave: 5 Production Essentials」 https://modeaudio.com/magazine/synthwave-5-production-essentials (サンプル販売元)
- [SW4] Attack Magazine「Beat Dissected: Synthwave drums」 https://www.attackmagazine.com/technique/beat-dissected/synthwave-drums/
- [SW5] EDMProd「How to Make Synthwave」 https://www.edmprod.com/how-to-make-synthwave/
- [SW6] MusicRadar「how to produce an authentic 80s-style synth track」 https://www.musicradar.com/how-to/songwriting-basics-how-to-produce-an-authentic-80s-style-synth-track-in-your-daw
- [SW7] Native Instruments blog (Tim Cant, 2023)「Synthwave」 https://www.native-instruments.com/blogs/blog/synthwave
- [SW8] Producer Hive「Synthwave subgenres guide」 https://producerhive.com/ask-the-hive/synthwave-subgenres-guide/
- [SW9] Forever Synth「Subgenres」 https://foreversynth.com/subgenres
- [SW10] Renoise のフォーラム https://forum.renoise.com/t/topic/46571
- [SW11] Wikipedia「Gated reverb」 https://en.wikipedia.org/wiki/Gated_reverb (抜粋のみ)
- [SW12] Baby Audio「How to make synthwave」 https://babyaud.io/blog/how-to-make-synthwave (宣伝)
- [SW13] Computer Music (pressreader) https://www.pressreader.com/australia/computer-music/20170419/282467118753637 (抜粋のみ)
- [SW14] eMastered「7 Common Synthwave Chord Progressions」 https://emastered.com/blog/synthwave-chord-progressions (宣伝、誤りが多い)
- [SW15] Splice「What is a key change」 https://splice.com/blog/what-is-a-key-change/ (抜粋のみ、ジャンル全般)
