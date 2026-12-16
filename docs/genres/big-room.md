# Big Room (`big-room`) の作曲ルール

古い 14 ジャンルの 1 つ。作った時の調査と仕様は docs/genres.md 3 章 (EDM 主流) のまま。この文書は本場との照合の章だけ。

- 実装: `crates/compose/src/compose/genre/bigroom.rs` (`seed_salt` 3、別名 `bigroom`)
- テストと基準: `crates/compose/src/compose/tests/genre/bigroom.rs` (`bigroom_sound`・`bigroom_source`・`LIMITS`)、描画は `tests/render/genre/bigroom.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/big-room.txt`

## 1. 本場との照合 (2026-12-16)

ユーザーの指摘「本場の曲を聴き直すとジャンルに沿っていないものが多い。雰囲気でなく作り方を調べて、憶測で組まない」を受け、
tech-house・electro-house と同じ手順で、制作の解説を調べ (1.1)、いまの出力を数え (1.2)、差を直した (1.3)。

### 1.1 調査の要点

制作の解説・事典・作例の記事 (11 件)。文章で読めたものだけ (動画は見ていない)。big room を名指しして 1 曲分の作り方を書いた解説は
少なく、Spinnin' Records の解説 [BR2] は本文が動画の要約だけ。[BR6] (MusicRadar) と [BR9] (Magnetic) は big room に限らないドロップ /
progressive house の一般論。[BR8] (Attack Magazine の「big room house」) は 120〜125 BPM・強いスウィングの別の型 (90 年代の
「大きな会場向けのハウス」の意味) で、いまの big room とは別物として外した。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | 126〜132 (128 が多い) | [BR1] 126〜132、[BR4] 126〜132、[BR5] 128 (Animals の作例)、[BR7] 125〜135 |
| ドロップの要素 | 少ない (キック + 単純なリード + キックに付くサブ) | [BR1] (相対的なミニマリズム)、[BR3] (ドロップの要素は少ない)、[BR4] (パンチのあるキックと単純なリード)、[BR5] (別のベースラインは無く 1 本のシンセの単純な旋律) |
| リード | 単純で覚えやすいモチーフ | [BR1] (simple and minimal)、[BR4] (simple, memorable lead motif)、[BR5] (短い旋律を量子化してループ)、[BR6] (一般論) |
| 反復 | ドロップの旋律は繰り返す。A A A B (3 小節同じで 4 小節目を変える) | [BR6] (一般論)、[BR5] (ループ)、docs/genres.md 3.6 の [補] |
| キック | 4 つ打ち、音程のある (曲のキーに合わせた) キックが中心 | [BR2] (キーごとのキックを選ぶ)、[BR3] (音程のあるアタック)、[BR5] (歪んだ長いキック) |
| サブ | リードではなくキックに付く | [BR3]、[BR4] |
| ドロップの打楽器 | 少ない (キックかタム + 少しのハット) | [BR1] (要出典)、[BR4] |
| 調 | 短調がほとんど | [BR3] (almost always minor)、[BR4] (ブレイクは短調の進行) |
| 構成 | 長いビルド → ドロップ。ビルド 2 つ・ドロップ 2 つ・ブレイク 1〜2 つ | [BR1] [BR4] [BR5] (Intro → Breakdown → Buildup → Drop → Breakdown → Buildup → 長いドロップ → Outro) |
| ブレイク | 主題をブレイクで提示する (Animals はブレイクで旋律が 3 層で入る) | [BR5]、docs/genres.md 3.2 の [補] |
| 音色 | デチューンしたスーパーソーを重ね (芯のモノ + 幅のソー + オクターブ上 + 残響)、大きいホールのリバーブ | [BR1] [BR2] [BR3] [BR4] [BR5] |

**1 つの出典だけの点**: ビルドの前のリバーブの深いスネア 1 発・ドロップの短いライド [BR7]。ドロップの旋律の 1 小節目だけをループする
[BR9] (progressive house の話)。長調/フリギアの特性音 (F♯) を和音を変えずに混ぜる [BR3]。

**未確認**: ドロップのモチーフの音数・長さ (1 小節か 2 小節か) の数値、ドロップ・ブレイクの小節数 ([BR4] は 16〜32 の幅だけ)、
ハットの位置、タムの型。

### 1.2 いまの出力との差 (30 曲、ドロップはフェイクを除く。`bigroom_source` の `--nocapture`)

「前」は直す前の bigroom.rs を同じ検査で数えた値。比較相手は同じ seed の electro-house・future-house・tech-house (いま別の担当が
直している prog-house・deep-house などは使わない)。

| 指標 | 本場 (1.1) | 前 | **後** | electro-house | future-house | tech-house |
|---|---|---:|---:|---:|---:|---:|
| ドロップの頭 8 小節が 4 小節以下の繰り返し (前の小節と同じ小節が半分以上) | 単純なモチーフの反復 | 0/72 | **38/72** | 40/81 | 0/80 | 0/96 (2 小節の型なので数えない) |
| 同、モチーフの音程の種類 | 少ない | — | **2.0** | 1.8 | — | — |
| ドロップの頭の主役の音数 / 小節 | 少ない | 5.66 | **5.03** | 5.57 | 4.99 | 2.66 |
| 最後のドロップの頭に主題 | — | 30/30 | 30/30 | 30/30 | 30/30 | 30/30 |
| ドロップの上モノの層 / 小節 | 少ない | 2.05 | 2.05 | 2.46 | 2.70 | 4.35 |
| ドロップのスタブ (和音) / 小節 | 少ない | 0.00 | 0.00 | 2.79 | 3.51 | 1.06 |
| ベース (サブ) のうちキックと同じ拍 | キックに付く | 0.70 | 0.70 | 0.26 | 0.06 | 0.52 |
| ベースの音数 / 小節・1 小節の音程 | — | 2.58・1.12 | 同じ | 6.51・1.09 | 5.11・1.10 | 5.89・1.06 |
| パーカッション / 小節 | 少ない | 5.3 | 5.3 | 11.0 | 8.9 | 18.7 |
| 最初のドロップまで・ドロップ・最長の山 (小節) | 長いビルド | 33.3・15.8・18.1 | 同じ | 37.3・15.8・21.9 | 29.1・15.5・19.7 | 32.8・16.0・25.6 |
| ブレイク (個 / 曲)・曲の長さ (秒) | 1〜2 | 0.7・199 | 同じ | 0.8・227 | 0.8・208 | 1.1・224 |
| 旋法 | 短調がほとんど | 短調 22・長調 8 | 同じ | 短調 20・フリギア 5・ほか 5 | 長調 11・短調 11・ほか 8 | 短調 15・ドリア 13・ミクソ 2 |

外れの大きいもの: ① **ドロップの主役が 16 小節の主題** (1 小節の型のリズムは使うが、和音に付いて音が動くので前の小節と同じ小節は 9 %、
音程は 6.7 種)。本場は単純なモチーフの反復。② 長調が 25 % (本場は「ほとんど短調」。1.4)。要素の少なさ (スタブ無し・層・打楽器が少ない)・
キックに付くサブ・テンポ・音程のあるキック・ブレイクの主題・長いビルドは本場どおり。

### 1.3 直した点

- **最後でないドロップの頭 8 小節を 1 小節のモチーフの A A A B に** (`drop_motif`、`Hooks::mixed`、新しいトラック `stab_loop`):
  最後でなく、すぐ後にドロップが続かないドロップ (フェイクを除く。30 曲の約半分のドロップ) の頭 8 小節は、主題 (`lead`・ハモリ・
  オクターブ上 `lead2`・主旋律の層 `lead_*`) を外し、曲ごとに選んだ 1 小節のモチーフ (`MOTIF_A` 3 種) を 3 小節繰り返し、4 小節目を
  別の小節 (`MOTIF_B` 2 種。後半を空けるタメ) にした 4 小節を 2 回鳴らす。A は**主音とオクターブだけ** (同音連打とオクターブ跳躍。
  docs/genres.md 3.6 の big room の語法)、B は短調系なら 7 度、長調系なら 5 度を 1 音だけ通る (どちらも曲の和音と半音でぶつからない)。
  音色は主題の芯と同じ big room のリード (リバーブだけ外す。曲のリバーブは 7 本まで)。乱数は新しい系列 `big-room-motif`。
  - 聴こえ方: そのドロップの頭は、ピッチ付きキックとサブの上で、big room のリードが「ド・ド・ド・(上の)ド」のような同じ 1 小節を 3 回
    叩き、4 小節目で少し形を変えて止まる。9 小節目から、ブレイクで聴いた主題 (16 小節の主題の後半) と重ねの層が入る。
    最後のドロップ (とそこへ続くダブルドロップ) は今までどおり頭から主題。
- 検査 `bigroom_source` (30 曲、同じ指標で electro-house・future-house・tech-house も): 4 割以上のドロップの頭が短い繰り返し
  (future-house・tech-house は 2 割未満)、モチーフの音程 3 種以下、最後のドロップの頭に主題 (9 割以上)、スタブ無し・上モノの層と
  パーカッションがほか 3 つより少ない、サブのうちキックと同じ拍が 6 割以上でほかより多い。
- 譜面のダイジェスト: big-room だけが変わる (`stab_loop` の追加、`lead`・`lead2`・`lead_*` の配置。`keys`・`vox` は共通の強弱の揺らぎの
  乱数の並びがずれてベロシティだけが変わった。electro-house の照合と同じ)。

### 1.4 直さなかった点と理由

- **長調 25 %** (`scales` の Major 0.25): 出典 2 つ ([BR3] [BR4]) は「ほとんど短調」。ただし 2026-12-14 に長調 5.5 割 → 2.5 割へ決めて
  下げたばかりの値で、明るさの設定 (`mood_scales`) とも関わるので、変えずに質問にする。
- **ビルド前のリバーブのスネア 1 発・ドロップのライド**: [BR7] だけ。
- **ドロップの頭の主役の音数** (5.0 音 / 小節): 出典に数値が無い。モチーフの型は 1 小節に 4〜6 音 (docs/genres.md 3.6 の「3〜6 音」の範囲)。
- **ドロップの長さ・ブレイクの数**: 出典は幅だけ ([BR4] のドロップ 16〜32 小節) で、いまの 16 小節・ダブルドロップ 3 割はその中。

### 1.5 仮に決めた点

- モチーフの 5 種 (A 3 種・B 2 種) のリズムと音数: 出典は「単純で覚えやすい」「短い旋律をループ」「A A A B」まで。**具体のリズムは憶測**
  (docs/genres.md 3.6 の [補] の例 `1..1..1.8...` と 3+3+2 から取った)。
- どのドロップで主題を後半からにするか: tech-house・electro-house と同じ規則 (最後でなく、すぐ後にドロップが続かないもの)。**憶測**。
- モチーフを和音に付いて動かさない (主音とオクターブに固定) こと: 本場の例 (Animals など) は固定のリフに聴こえるが、数えた出典は無い。
- モチーフに主旋律の層 (オクターブ上・5 度) を重ねないこと: 出典は「重ねる」だが、層は主題用の仕組み (lead からの写し) なので、
  頭 8 小節は芯の 1 本にした (後半の主題で層が入る = 8 小節ごとに要素を足す)。

### 1.6 共通の検査で当たったもの

なし (`IBGM_GENRES=big-room` の作曲だけの共通の検査 105 本、`tests::genre::bigroom`・`electro_house`・`future_house` が通る)。
electro-house・future-house の照合の検査は big-room を比較相手に使うが、どちらも通る (electro-house の「2 小節以下の繰り返し」は
big-room の 4 小節の A A A B を数えない。future-house は主題 `lead` の頭を見る) ので、比較相手からは外していない。

### 1.7 ユーザーへの質問の案

1. 最後でないドロップの頭 8 小節を、1 小節のモチーフの A A A B (主音とオクターブの連打) にしました。モチーフはこの単純さでよいですか、
   もう少し音の動き (3 度・5 度) がある方がよいですか。
2. そのドロップでは主題を 9 小節目から入れました。主題をそのドロップから丸ごと外し、モチーフだけで通す方が本場に近いと感じますか。
3. 長調が 4 分の 1 あります (出典は「ほとんど短調」)。1 割ほどに下げますか、今のままにしますか。
4. モチーフは主題と同じリードの芯 1 本で鳴らし、オクターブ上などの重ねは主題が入る後半からです。頭から重ねて厚くする方がよいですか。
5. ビルドの前のリバーブの深いスネア 1 発や、ドロップの短いライドは要りますか (出典は 1 つだけ。いまはどちらも無し)。

### 1.8 出典

- [BR1] Wikipedia: Big room house https://en.wikipedia.org/wiki/Big_room_house
- [BR2] Splice: Spinnin' Records on how to create a big room house track https://splice.com/blog/spinnin-records-big-room-house/
- [BR3] SoundBridge: Making big room house https://soundbridge.io/making-big-room-house
- [BR4] Melodigging: Big room house https://www.melodigging.com/genre/big-room-house (生成文の可能性あり)
- [BR5] M3 (スウェーデン語): Härma stilen — Animals av Martin Garrix https://www.m3.se/article/1855639/harma-stilen-animals-av-martin-garrix.html
- [BR6] MusicRadar: How to use tension and release to make a killer drop https://www.musicradar.com/how-to/make-a-killer-drop (big room に限らない)
- [BR7] Splice: How to make drum patterns for different genres https://splice.com/blog/drum-patterns-different-genres/ (big room の節)
- [BR8] Attack Magazine: Beat dissected — big room house https://www.attackmagazine.com/technique/beat-dissected/big-room-house/ (別の型として外した)
- [BR9] Magnetic Magazine: 7 Ways To Make Progressive House Productions Hit Harder In A Club https://magneticmag.com/?p=5169 (progressive house)
- [BR10] MusicRadar: 8 classic recipes for a perfect drop https://www.musicradar.com/how-to/8-classic-recipes-for-a-perfect-drop (一般論)
- [BR11] UJAM: How to Construct Hard-Hitting EDM Drops https://www.ujam.com/tutorials/how-to-construct-hard-hitting-edm-drops/ (「big room は旋律寄り」)
