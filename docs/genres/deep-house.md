# Deep House (`deep-house`) の作曲ルール

作った時の仕様と調査は [docs/genres.md](../genres.md) の 5c 章 (出典は [new_genres.md](../new_genres.md) の「deep house」)。この文書は本場との照合の章だけ。

- 実装: `crates/compose/src/compose/genre/deephouse.rs` (`seed_salt`: 7、別名 `deephouse`、系統 `Group::House`)
- テストと基準: `crates/compose/src/compose/tests/genre/deephouse.rs`、曲全体を描画するテストは `tests/render/genre/deephouse.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/deep-house.txt`

## 10. 本場との照合 (2026-12-16)

ユーザーの指摘「本場の曲を聴き直すとジャンルに沿っていないものが多い。雰囲気でなく作り方を調べて、憶測で組まない」を受け、
tech-house・detroit-techno などと同じ手順で、制作の解説を調べ (10.1)、いまの出力を数え (10.2)、差を直した (10.3)。

### 10.1 調査の要点

制作の解説・記事 (10 件)。文章で読めたものだけ (譜例・グリッドの画像と動画は読めていない)。[DH9] (Attack の和音の記事) は和音の作り方で、
曲の構成は書いていない。[DH1] の本文には「2 小節の型」と「3 小節目」が食い違う箇所がある。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | 120〜125 前後 (110〜130 の幅) | [DH1] 124 (「120 台の前半〜中ほど」)、[DH2] 125 (120〜128)、[DH5] 123 (120〜126)、[DH4] 120〜125、[DH3] 110〜115 (soulful)、[DH6] 110〜125 |
| ドラム | 4 つ打ち、2・4 拍のクラップ、裏のオープンハット、シェイカー / 16 分のハット | [DH1] [DH2] [DH3] [DH4] [DH5] |
| スウィング | 16 分のスウィング (キックはまっすぐ) | [DH2] (MPC の 61 %)、[DH3] (55〜60 %)、[DH7]、[DH4] (70〜80 %。数え方は不明) |
| 和音 | 7 度・9 度 (11・13 度も) の和音。三和音は使わない | [DH2] [DH4] [DH7] [DH8] [DH9] [DH10] |
| 和音の数 | 2〜4 個の (平行移動の) 和音のループ。2 和音のスタブの往復が多い | [DH5] (2〜4 個)、[DH10] (Kerri Chandler の 2 和音のスタブ)、[DH1] (2 和音)、[DH9] (2〜3 和音)、[DH8] (1 小節 1 和音で 3 つ) |
| ドロップの主役 | **短い和音のスタブの繰り返し**。旋律は柔らかく・後から足す / 8 小節ごとに要素を足す | [DH2] (「短く繰り返す和音のスタブが主なフック」「柔らかい旋律は後から」)、[DH10] (「スタブが曲の全体のエネルギーを保つ」)、[DH1] (オルガンは 9 小節目・リードは 17 小節目から、スタブは短い単音)、[DH6] (「繰り返しで催眠的。溜めと解放を避ける」)、[DH5] (16・32 小節の区切りで層を足す) |
| ベース | キックの間 (8 分の裏) の、サイン波に近い丸いベース。和音の根音をたどる | [DH2] (キックの間・サブ)、[DH5] (サイン波か、ほぼサインまで絞ったのこぎり波)、[DH1] (根音をたどる)、[DH11] (キックの間、一般論) |
| 音色 | エレピ・オルガンのスタブ・暖かいパッド | [DH7] (エレピ)、[DH1] (オルガン・パッド)、[DH6] (パッド・オルガン) |
| 構成 | DJ 向けの長いイントロ、8 / 16 小節ごとに要素を入れ替える | [DH1] (8 小節ごと)、[DH2] (8 小節単位)、[DH5] (16・32 小節) |

**1 つの出典だけの点**: ドロップの後半でオープンハットを足す [DH2]。Reese 風のレガートのベース [DH1]。セクションの前の最後の小節でキックを
倍にする [DH5]。声は単語の切れ端 [DH2]。キックの間のゴーストキック [DH4]。

**食い違い**: スウィングの量 (55〜80 %。DAW ごとに数え方が違い比べられない)。BPM の下端 (soulful は 110〜115 [DH3])。

**未確認**: ドロップ・ブレイクの小節数の数値、イントロの小節数 (「長い」まで)、ベースの 1 小節の音数、旋法の割合 (「短調が多い」[DH1] まで。
ドリアの記述は無い)。

### 10.2 いまの出力との差 (30 曲、ドロップはフェイクを除く。`deep_house_source` の `--nocapture`)

指標は tech-house の照合の `src_metrics`。「前」は直す前の deephouse.rs を同じ検査で数えた値。

| 指標 | 本場 (10.1) | 前 | **後** | nu-disco | piano-house | future-house |
|---|---|---:|---:|---:|---:|---:|
| 前半 8 小節に主題の無いドロップ | (スタブで始まり旋律は後から) | 0/83 | **42/83** | 0/78 | 0/79 | 0/80 |
| ドロップの主題の音数 / 小節 | 旋律は少ない | 2.86 | **2.18** | 4.53 | 3.75 | 5.04 |
| 同、音程の種類・繰り返し (小節) | — | 6.1・15.0 | 6.1・15.2 | 6.9・15.8 | 6.5・15.2 | 6.6・15.4 |
| ドロップの上モノの層 / 小節 | — | 4.21 | 3.75 | 4.39 | 3.85 | 2.70 |
| スタブ (chords) / 小節 | 短いスタブの繰り返し | 2.19 | 2.19 | 4.29 | 3.59 | 3.51 |
| ベースの音数 / 小節 | — | 5.13 | 5.13 | 8.64 | 6.46 | 5.11 |
| ベースのうちキックと同じ拍・8 分の裏 | キックの間 | 0.30・0.51 | 同じ | 0.30・0.45 | 0.38・0.45 | 0.06・0.75 |
| パーカッション (perc + shaker) / 小節 | ある | 14.9 | 14.9 | 5.6 | 16.1 | 8.9 |
| 裏のオープンハット | ある | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| 最初のドロップまで (小節) | 長い | 31.7 | 31.7 | 26.9 | 28.8 | 29.1 |
| アウトロ (小節) | — | 14.7 | 14.7 | 12.0 | 14.1 | 11.5 |
| ドロップの長さ (小節)・ブレイク (個 / 曲) | — | 15.2・1.1 | 同じ | 15.8・0.8 | 15.2・1.1 | 15.5・0.8 |
| 曲の長さ (秒) | — | 215 | 215 | 194 | 198 | 208 |
| 旋法 | 短調が多い | 短調 14・ドリア 12・長調 4 | 同じ | 長調 20・ドリア 6・短調 4 | 長調 14・短調 10・ドリア 6 | 長調 11・短調 11・ドリア 5・ミクソ 3 |

ほかに作った時から測っている値: BPM 118〜125 (`deephouse_shape`)、ハット・ベース・スタブのスウィング 59.4 / 60.9 % でキック・クラップは
まっすぐ (`deephouse_sound`)、スタブの 8 割以上が 4 和音以上 (`deephouse_shape`)、進行は 2〜3 和音の 2 小節ずつのヴァンプ (`progs`)。

外れの大きいもの: **ドロップの主役が全部のドロップの頭から 16 小節の主題** (nu-disco・piano-house・future-house と同じ作り)。本場は短い和音の
スタブの繰り返しが主役で、旋律は柔らかく後から入る。BPM・ドラム・スウィング・和音の種類と数・キックの間の丸いベース・長いイントロは本場どおり。

### 10.3 直した点

- **最後でないドロップの頭を 9 度のスタブのヴァンプに** (`deephouse::mixed`、`Hooks::mixed`): 最後でなく、すぐ後にドロップが続かないドロップ
  (フェイクを除く) が 2 つ以上ある曲 (山 3 つ以上。30 曲のドロップの 51 %) では、主題 (`lead` と主旋律の替えの `lead_alt`、重ねの層 `lead_dbl`・`lead_oct`・`lead_pluck`・`lead_click`)
  を前半 8 小節から外して後半 8 小節から足し、オクターブ上の重ね `lead2` は外した。detroit-techno の 10 章と同じ規則 (主題を減らすドロップの
  選び方 `detroit_techno::bare_drops` を借りた)。乱数は使わない (ほかのジャンルの譜面は変わらない)。
  - 聴こえ方: 山が 3 つ以上の曲では、1 回目 (と途中) のドロップの頭 8 小節は、キックとベース・パーカッションの上で 9 度のスタブ (裏・付点 8 分・頭の手前の 16 分の型) と
    暗いパッドだけが回り、エレピ / オルガンの短いフレーズは 9 小節目から入る。最後のドロップ (とダブルドロップ) は頭からフレーズと
    オクターブ上の重ねが揃う (全部が揃うのは最後の山。高域のパッド `pad2` は前のまま)。
- 検査 `deep_house_source` (30 曲、同じ指標で nu-disco・piano-house・future-house も。2026-12-16: nu-disco・piano-house も照合でドロップの頭がリフになったので、比較相手を prog-house・future-house に替えた。docs/genres/nu-disco.md 10.6): 前半に主題の無いドロップが 3 割以上 (ほかは 2 割未満)、
  ドロップのスタブが 1 小節に 2 発以上、ベースは 8 分の裏がキックと同じ拍より多い、裏のオープンハットがドロップの全小節、最初のドロップまで
  16 小節以上、ブレイクがある。
- **比較相手から外した検査** (deep-house を「主題が頭から鳴る隣のジャンル」として比べていた箇所。相手の出力・基準は変えていない):
  - `tech_house_source`: 「前半に主題の無いドロップ」「ドロップの上モノの主役の音数」を future-house だけと比べる (パーカッション・スタブ・
    最長の山・音程・繰り返しは deep-house とも比べたまま)
  - `minimal_techno_source`: 「前半に主題の無いドロップ」を peak-time だけと比べる
  - `detroit_techno_source`: 「前半に主題の無いドロップ」を peak-time だけと比べる
  - `french_house_source`: 「前半に主題の無いドロップ」を nu-disco だけと比べる (ドロップの頭の上モノの繰り返し・ループの繰り返しは deep-house とも比べたまま)
  - `future_house_source`・`acid_house_source` は主題の位置を見ていないので変えていない (通る)

### 10.4 直さなかった点と理由

- **ベースの型** (3 割の曲がテックハウス寄りのローリング `bass_tech` でキックと同じ拍に音がある): 平均ではキックの間が主 (8 分の裏 0.51 /
  キックと同じ拍 0.30)。作った時の仕様 (deep house + tech house 寄り) のまま。質問 2。
- **スウィングの量** (59.4 / 60.9 %): 出典の数値は DAW ごとの数え方で比べられない。[DH2] の 61 %・[DH3] の 55〜60 % とは重なる。
- **ドリアの割合** (4 割): 出典は「短調が多い」まで。ドリアは短調系の旋法 (主音の上が短 3 度)。作った時の仕様のまま。
- **主題の形** (2 小節の型を 16 小節で変形していく。繰り返しの長さ 16 小節): 出典は「柔らかい旋律」まで。ドロップの頭から外したので、主題の
  鳴る長さは半分になった。短いループに替えると「旋律は少なく、和音の響きで聴かせる」から外れて、tech-house のフックと同じ作りになる。
- **ドロップの後半にオープンハットを足す** ([DH2] だけ)、**セクションの前のキックの倍打ち** ([DH5] だけ)、**声の切れ端** (声のフォルマント合成は作らない決定)。

### 10.5 仮に決めた点

- どのドロップで主題を減らすか (最後でなく、すぐ後にドロップが続かないもの。山 2 つの曲は減らさない) と、後半 8 小節から足すこと: 出典は「旋律は後から」「8・16 小節ごとに
  要素を足す」まで。**どのドロップで・何小節目から、は憶測** (tech-house・detroit-techno と同じ規則)。主題を丸ごと外すと 2 山の曲で主旋律が
  足りなくなる (tech-house 10.6 の `melody_quality`)。

### 10.6 共通の検査で当たったもの

- `melody_quality` (seed 2、山 2 つの曲): 該当するドロップが 1 つだけの曲 (山 2 つ) でも主題を減らした版は、主旋律が 59 音 (下限 61)。
  検査は変えず、山 2 つの曲は主題を減らさない形にした (両方のドロップで頭から主題。主題を減らすドロップは 61 % → 51 %)。
- 譜面のダイジェスト: deep-house だけが変わる (lead・lead_alt・lead2・重ねの層 4 本と、曲から求める明るさ (`(head)` の `mood.brightness`))。

### 10.7 ユーザーへの質問

1. 1 回目のドロップの頭 8 小節を、エレピ / オルガンのフレーズ無しで 9 度のスタブとパッドだけにしました。ドロップに入った感じが弱すぎませんか。
   (いまの状態: 山 3 つ以上の曲の最後でないドロップ、ドロップ全体の 5 割で、フレーズは 9 小節目から。山 2 つの曲は頭から)
2. ベースは 3 割の曲がテックハウス寄りの「キックと同じ拍にも音がある」ローリングです。ディープハウスとしてはキックの間の丸いベースだけに寄せますか。
   (いまの状態: 7 割がキックの間のサブ寄り、3 割がローリング)
3. 旋法は短調 4 割・ドリア 4 割・長調 2 割です。ドリアの明るい短調の響きは多すぎませんか。(いまの状態: 30 曲で短調 14・ドリア 12・長調 4)
4. ドロップの主役はスタブ (裏・付点 8 分・頭の手前の 16 分の 3 型) のままにしました。スタブの型をもっと単純 (1 小節に 1 発の裏など) にしたいですか。
   (いまの状態: 1 小節に約 2 発、付点 8 分のディレイで飛ばす)
5. スウィングは 60 % 前後 (ハット・ベース・スタブ) です。揺れは強すぎませんか。(いまの状態: 59.4 / 60.9 % を曲ごとに選ぶ)

### 10.8 出典

- [DH1] Native Instruments (Tim Cant): How to make a deep house track https://www.native-instruments.com/blogs/blog/how-to-make-a-deep-house-track
- [DH2] EDMProd: How to Make Classic Deep House https://www.edmprod.com/how-to-make-classic-deep-house/
- [DH3] Attack Magazine: Soulful deep house (Beat Dissected) https://www.attackmagazine.com/technique/beat-dissected/soulful-deep-house/
- [DH4] Attack Magazine: Dusted deep house (Beat Dissected) https://www.attackmagazine.com/technique/beat-dissected/dusted-deep-house/
- [DH5] ModeAudio: Deep House — 5 Production Essentials https://modeaudio.com/magazine/deep-house-5-production-essentials
- [DH6] Wikipedia: Deep house https://en.wikipedia.org/wiki/Deep_house
- [DH7] Loopmasters: 11 Inspiring Deep House Production Tips https://www.loopmasters.com/articles/1954-11-Inspiring-Deep-House-Production-Tips
- [DH8] MusicRadar: How to create deep house minor ninth chords https://www.musicradar.com/how-to/how-to-create-deep-house-minor-ninth-chords
- [DH9] Attack Magazine: Passing Notes — deep house chords https://www.attackmagazine.com/technique/passing-notes/passing-notes-deep-house-chords/
- [DH10] Attack Magazine: Passing Notes — Kerri Chandler chords (1・2) https://www.attackmagazine.com/technique/passing-notes/kerri-chandler-chords/ ・ https://www.attackmagazine.com/technique/passing-notes/kerri-chandler-chords-part2/
- [DH11] Attack Magazine: Low end theory — eight common bassline styles (deep house に限らない) https://www.attackmagazine.com/technique/tutorials/low-end-theory-exploring-eight-common-bassline-styles/
