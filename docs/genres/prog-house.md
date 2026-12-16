# Progressive House (`prog-house`) の作曲ルール

作った時の調査と仕様は [docs/genres.md](../genres.md) の 5h 章 (と [new_genres.md](../new_genres.md)「progressive house」)。この文書は本場との照合の章だけを書く。

- 実装: `crates/compose/src/compose/genre/proghouse.rs` (`seed_salt` 12)
- テストと基準: `crates/compose/src/compose/tests/genre/proghouse.rs` (`proghouse_shape`・`proghouse_source`)、曲全体を描画するテストは `tests/render/genre/proghouse.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/prog-house.txt`

## 10. 本場との照合 (2026-12-16)

ユーザーの指摘「本場の曲を聴き直すとジャンルに沿っていないものが多い。雰囲気でなく作り方を調べて、憶測で組まない」を受け、tech-house (10 章) と
同じ手順で、制作の解説を調べ (10.1)、いまの出力を数え (10.2)、差を直した (10.3)。あわせて、主旋律の小節頭のジグザグ (docs/bar_head_contour.md) が
ほかのジャンルより多い点を直した。

### 10.1 調査の要点

制作の解説・記事 (13 件)。文章で読めたものだけ (動画・譜例・音は読めていない)。[PH9] (studyraid) は生成記事らしい・[PH11] は検索の要約だけなので
信頼度を下げた。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | 122〜130 (124〜128 が中心) | [PH1] 122〜128 (例 125)、[PH2] 126〜128、[PH4] 122〜130、[PH6] 124 前後、[PH7] 122〜128 |
| ドラム | 4 つ打ち、2・4 拍のクラップ、裏のハット、シェイカー。タム・パーカッションは控えめ | [PH1] [PH2] [PH4] [PH7] (裏のハット・シェイカー・タムは控えめ)、[PH6] (2・4 拍) |
| 展開 | 層を少しずつ足し引きして盛り上げる「旅」。ドロップより道のり | [PH1] ("journey" > "drop")、[PH5] (層の足し引き)、[PH3] (楽器は出入りさせる)、[PH7] (ゆっくりのビルド)、[PH2] (構成の順) |
| フィルタ | カットオフ・リバーブ・ディレイを時間をかけて動かす。プラックのフィルタを開く | [PH1] (プラックのフィルタを開くマクロ)、[PH3] (ローパスを上げ下げしてエネルギーを上げ下げ、長い区間のフィルタのノイズ)、[PH7] (カットオフの変調)、[PH10] (イントロ全体で少しずつ) |
| 和音・上物 | プラックの和音・アルペジオ (16 分)、付点 8 分のディレイ、1 小節 1 音のパッド | プラック [PH1] [PH3]、16 分のアルペジオ [PH2] [PH4]、付点 8 分 [PH2] [PH4] [PH6]、パッド [PH2] [PH4] |
| ブレイク | キック (とベース) を抜く | [PH5] (フェスの型ではキックを抜く)、[PH1] ("Breakdown (no bass)")、[PH9]、[PH2] (break → full beat → main buildup → main drop) |
| 旋律 | 主役は旋律 (覚えやすい・単純)。短い動機を繰り返し、少しずつ変える | [PH7] (旋律が決め手、ビルドとブレイクで変わり続ける)、[PH4] (単純・反復、Strobe)、[PH6] (短い動機を何度も)、[PH9] (山で主旋律) |
| フレーズ | 4・8・16 小節 | [PH5] (4・8・16)、[PH9] (8・16)、[PH11] (16・32) |
| 長いイントロ | DJ 向けに長い (キックを入れずに 16〜32 小節など) | [PH6] (キック抜き 16、できれば 32)、[PH11] (1〜2 分)、[PH3] (曲は 7 分以上) |

**1 つの出典だけの点**: ベースは 3+3+2 のシンコペ [PH1] / 1 音のクラブ風か音を替える型 [PH2] / 転がる (ローリング) ベース [PH10]・
シンコペのミッドベース [PH7] (型は分かれる)。和音は 8 分で刻む [PH8]。ドロップでは旋律を抜くか 1 小節目だけループする [PH12] (逆の主張は
[PH7] [PH9])。短調が既定 [PH6] (長調の例: Strobe は B メジャー [PH13]、[PH1] の作例のプラックは G メジャー)。6/8 のハットを重ねる [PH7]。

**未確認**: スウィングの量 (どの出典も数値なし。[PH1] はクラップのずらし)、ブレイクの長さの数値、ドロップの長さの数値、旋律の小節頭の上下の形。

### 10.2 いまの出力との差 (30 曲、ドロップはフェイクを除く。`proghouse_source` の `--nocapture`)

「前」は直す前、「後」は直した後。比較相手は、いま別の担当が触っていない electro-house・future-house・tech-house。

| 指標 | 本場 (10.1) | 前 | **後** | electro-house | future-house | tech-house |
|---|---|---:|---:|---:|---:|---:|
| 前半 8 小節に主題の無いドロップ | 主旋律が主役 | 0.00 | 0.00 | 0.49 | 0.00 | 0.50 |
| ドロップの主役の音数 / 小節・音程・繰り返し (小節) | 単純な動機の反復 | 4.25・6.9・15.7 | 4.25・6.9・15.7 | 4.24・4.2・15.6 | 5.04・6.6・15.4 | 2.67・2.4・2.0 |
| ドロップの上モノの層 (トラック / 小節) | 積み上げる | 4.92 | 4.90 | 2.46 | 2.70 | 4.35 |
| ドロップのアルペジオ・主題・プラックの小節 | 16 分のアルペジオ・プラック | 0.96・1.00・1.00 | 0.94・1.00・1.00 | 0・0.75・0.75 | 0・1.00・1.00 | 0・0.75・1.00 |
| ベースの音数 / 小節・1 小節の音程 | 型は出典が分かれる | 9.25・1.39 | 9.25・1.39 | 6.51・1.09 | 5.11・1.10 | 5.89・1.06 |
| ベースのうちキックと同じ拍・8 分の裏 | — | 0.23・0.33 | 0.23・0.33 | 0.26・0.29 | 0.06・0.75 | 0.52・0.17 |
| パーカッション / 小節 | 控えめ | 8.9 | 8.8 | 11.0 | 8.9 | 18.7 |
| 裏のオープンハット | ある | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| 最初のドロップまで (小節) | 長い | 35.5 | 35.5 | 37.3 | 29.1 | 32.8 |
| ドロップ・最長の山 (小節) | — | 15.7・18.1 | 15.7・18.1 | 15.8・21.9 | 15.5・19.7 | 16.0・25.6 |
| ブレイク (個 / 曲)・うちキック無し | キック抜きのブレイク | 0.6・17/17 | 0.6・17/17 | 0.8・23/23 | 0.8・23/23 | 1.1・33/33 |
| 曲の長さ (秒) | (本場は 6〜9 分。仕様は 2:00〜5:00) | 229 | 229 | 227 | 208 | 224 |
| 主題の頭 8 小節のジグザグ % | (出典なし) | **20.0** | **13.3** | 0.0 | 0.0 | 6.7 |
| 主題の頭 4 小節の向きの一致 % | (出典なし) | 7.8 | 9.4 | 7.8 | 5.5 | 4.4 |
| 旋法 | 短調が既定、長調の例も | 短調 15・長調 9・ドリア 6 | 同じ | 短調 20・フリギア 5・ドリア 3・ミクソ 2 | 長調 11・短調 11・ドリア 5・ミクソ 3 | 短調 15・ドリア 13・ミクソ 2 |

まとめ: **いまの作りはおおむね本場どおり**。BPM・ドラム・長いイントロ・層の積み上げ (上モノの層が 4 つのうち最多)・プラックとアルペジオ・
フィルタを時間をかけて開く展開 (`proghouse_shape`: 続けて開く区間が全曲 24 小節以上)・キック抜きのブレイク・旋律が主役のドロップは、
複数の出典と一致する。tech-house・electro-house のように「ドロップの主役を短いループに替える」直しは、出典が逆を言っている ([PH7] [PH9]。
ループにする説は [PH12] の 1 件だけ) ので入れていない。

外れていそうな点 (直さなかった。10.4): ブレイクのある曲が半分ほど (ブレイク 0.6 個 / 曲)。ベースの音数が多い (9.25 / 小節。3+3+2 なら 3)。

### 10.3 直した点

- **主旋律の小節頭のジグザグを減らす** (`PROG` の `forms`): 2 小節の動機の 4 回の反復のうち、3 つ目 (5〜6 小節目) か 2 つ目 (3〜4 小節目) を
  原型そのまま (`Same`・`Tail`) から **シーケンス** (`Seq`: 和音に合う度数だけずらす) にした。
  `[Same, Fake, Same, Tail]` → `[Same, Fake, Seq, Tail]`、`[Same, Tail, Same, Tail]` → `[Same, Seq, Same, Tail]` (`[Same, Hook, Seq, Tail]` はそのまま)。
  出典の「短い動機を繰り返しながら少しずつ変える」([PH6] [PH7]) の範囲の直し。
  - 値 (30 曲、`bar_head` の計測): ジグザグ 20.0 → **13.3 %** (ほかの平均 約 9 %)、頭 4 小節の向きの一致 7.8 → 9.4 % (一様の乱数 7.6 %)。
  - 聴こえ方: プログレッシブハウスのドロップ (とブレイク・ヴァースの予告) の主旋律で、2 小節の句を 2 回同じ高さで鳴らした後に「上がって戻る」を
    繰り返していたのが、2 回目か 3 回目の句が和音に合わせて高さを変えて鳴るようになる (同じ所を往復する感じが減る)。
  - 試して入れなかったもの: 3 つ目を `Hook`・`Keep` にした版 (ジグザグ 13.3 % で同じ、一致 10.8 %)、階段の確率 0.85 → 1.0 (ジグザグ変わらず)、
    輪郭の候補から `Arch` を外す版 (ジグザグ 16.7 %。悪くなる)。
- 検査 `proghouse_source` (30 曲、electro-house・future-house・tech-house と同じ指標): 前半 8 小節に主題の無いドロップが 1 割未満、
  上モノの層がほかの 3 つより多い、裏のオープンハット、最初のドロップまで 24 小節以上、ブレイクは全部キック抜き、ドロップの 8 割以上の小節に
  アルペジオ (ほかは 1 割未満)・全小節にプラック・95 % 以上に主題、ジグザグ 15 % 以下。

### 10.4 直さなかった点と理由

- **ブレイク (キック抜き) を増やす**: 出典は「最後の山の前にブレイク」を挙げる (10.1) が、いまはブレイクのある曲が半分ほど (谷の 55 % が
  キックの残るヴァース)。谷のブレイクを 0.3 → 0.55 にした版を試すと、ブレイクは 0.6 → 0.9 個 / 曲 になったが、ヴァース → ビルド → ドロップと
  32 小節以上続けてフィルタを開く曲が 20 曲中 6 曲に減り (`proghouse_shape` の基準は半分以上)、出典の一致する「時間をかけてフィルタを開く」と
  ぶつかった。どちらを優先するかはユーザーに聞く (10.6)。
- **ベースの型** (いまは 3+3+2 が 2/5、裏の 16 分・付点 8 分・ローリング): 出典が 3+3+2 [PH1]・1 音の型 [PH2]・ローリング [PH10] と分かれる。
- **ドロップで旋律を抜く / 1 小節だけループ** ([PH12] だけ。[PH7] [PH9] は逆): 入れていない。
- **和音を 8 分で刻む** ([PH8] だけ): いまはプラックの 3+3+2 のまま。
- **曲の長さ** (本場は 6〜9 分 [PH3] [PH7]): 仕様 (2:00〜5:00) が優先。
- **6/8 のハット** ([PH7] だけ)。

### 10.5 仮に決めた点

- ジグザグの直しで `Seq` を置く位置 (2 つ目か 3 つ目): 出典は「繰り返しながら変える」までで、どの句を変えるかは憶測。
- `proghouse_source` のジグザグの上限 15 %: 直した後の 13.3 % に余裕を足した値 (出典なし)。

### 10.6 ユーザーへの質問の案

1. 最後の山の前のキック抜きのブレイクを増やしますか。いまは半分ほどの曲で、谷はキックの残るヴァース (プラックのフィルタがビルドまで続けて開く) です。増やすと、長く続けて開く曲が減ります。
2. ドロップの主役はいまのまま主旋律 (supersaw) でよいですか。ドロップの頭は旋律を抜いてプラック・アルペジオだけにする作り方もあります (出典は 1 件)。
3. ベースは 3+3+2 のシンコペ・裏の 16 分・ローリングが混ざっています (ドロップで小節あたり 9 音ほど)。3+3+2 だけ (小節あたり 3 音) に寄せますか。
4. 主旋律が 2 小節ごとに上下を往復する感じ (ジグザグ) は減りましたか。いまはドロップの主旋律で、2 回目か 3 回目の句が高さを変えます。
5. 旋法は短調 5 割・長調 3 割・ドリア 2 割のままでよいですか (出典は「短調が既定」が 1 件、長調の有名曲もあります)。

### 10.7 出典

- [PH1] EDMProd: How to Make Progressive House Like Anjuna in 5 Easy Steps https://www.edmprod.com/how-to-make-progressive-house/ (= new_genres.md の出典)
- [PH2] Native Instruments: How to make a progressive house track https://www.native-instruments.com/blogs/blog/progressive-house (= new_genres.md の出典)
- [PH3] UJAM: The Ultimate Guide to Progressive House https://www.ujam.com/tutorials/the-ultimate-guide-to-progressive-house/
- [PH4] eMastered: How to Make Progressive House Music https://emastered.com/blog/how-to-make-progressive-house-music
- [PH5] Wikipedia: Progressive house https://en.wikipedia.org/wiki/Progressive_house
- [PH6] UJAM: How to Produce a Laid-Back Progressive House Track https://www.ujam.com/tutorials/how-to-produce-progressive-house/
- [PH7] EDMProd: What is Progressive House? https://www.edmprod.com/what-is-progressive-house/
- [PH8] MusicRadar: How to program progressive house eighth-note chords https://musicradar.com/how-to/how-to-program-progressive-house-eighth-note-chords
- [PH9] StudyRaid: Typical song structure in progressive house https://app.studyraid.com/en/read/7161/175756/typical-song-structure-in-progressive-house (生成記事らしい)
- [PH10] SoundBridge: Progressive intros https://soundbridge.io/progressive-intros (と、検索の要約だけの SoundBridge の melodic techno のベースの記事)
- [PH11] 検索の要約だけ: melodigging「progressive electro house」https://www.melodigging.com/genre/progressive-electro-house (16/32 小節の句、DJ 向けのイントロ)
- [PH12] Magnetic Magazine: Ways to make progressive house productions hit harder in a club https://magneticmag.com/2022/07/ways-to-make-progressive-house-productions-hit-harder-in-a-club/
- [PH13] ブログ: Song Analysis: Strobe by deadmau5 https://ashovertroubledwater.blogspot.com/2017/08/song-analysis-strobe-by-deadmau5.html (B メジャー、128 BPM、長いイントロの後にキック、5 分ごろからキック抜きのブレイク)
