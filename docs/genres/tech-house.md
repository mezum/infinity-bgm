# Tech House (`tech-house`) の作曲ルール

- 実装: `crates/compose/src/compose/genre/tech_house.rs` (`seed_salt`: 16、別名 `techhouse`、系統 `Group::House`)
- テストと基準: `crates/compose/src/compose/tests/genre/tech_house.rs`、曲全体を描画するテストは `tests/render/genre/tech_house.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/tech-house.txt`
- 仕様の案: docs/new_genres.md N3.2・N4.3。土台は deephouse.rs (groove の構成・スウィング・`tracks` で全トラックを作る形)

## 1. テンポ・拍子・キー

- 123〜128 BPM、4/4。deephouse (118〜125)・pianohouse・proghouse・peaktime と ±3 BPM で重なり、重ねる繋ぎの相手になる。
- スケール: 短調 0.5・ドリア 0.4・ミクソリディア 0.1 (短調系 9 割。`LIMITS.minor_max` 0.95)。明るさの設定で残すのは長調・ミクソリディア・ドリア・短調。
- 転調しない。

## 2. 曲構成

- `Family::Dance`、構成の型 groove (ビルド 16 は無し、ギャップ 0.15、フェイク無し、ダブルドロップ 0.6。10 章で 0.3 から上げた)。谷は 16 小節のヴァースが主
  (Groove16 0.5・Br8 0.25・Groove8 0.25)。
- イントロはビートから入る型が多い (DrumsFirst 0.4・FilterOpen 0.3・Standard 0.2・Teaser 0.1)、アウトロは BeatOnly 0.4・Strip 0.3・FilterClose 0.3。

## 3. コード進行

- 1 和音の停滞か i–VII (各和音 2 小節以上)。短調 4 種・長調 2 種・ミクソリディア 2 種。
- 彩りは少しだけ (ドリアの IV・借用の iv・副次ドミナント、`hook_colors` 0.3)。共通の検査 (`harmony_variety_and_clashes` の彩り 3 種以上) のため 0 にはしない。

## 4. ドラム

- キット `techno` (909 寄りの硬く短いキック・暗いハット)。キックは −2〜0 半音 (低め)。新しいキット `tech` は作らなかった (7 章)。
- クラップ 2・4 拍、裏のオープンハット、ヴァース 8 分・ドロップ 16 分のハット (刻みの変種は HAT16・HAT8・CLAP)、シェイカー (`house: true`)。
- **シャッフル**: 16 分のスウィング 35 / 36 / 37 (/128 = 54.7 / 56.3 / 57.8 %) を曲ごとに。ハット・シェイカー・パーカッション・ベース・スタブに掛け、キック・クラップはストレート。
- **ライド**: ドロップ (フェイクを除く) の拍の頭に、909 系の短いライドを小さく (トラック `ride`、10 章で足した)。
- **パーカッション**: 新しい型 `perc_tech` (2 小節のコンガのシンコペーション)・`perc_tech2` (リムの 3-3-3-3-2-2)・`perc_tech3` (16 分の裏)。
  音はコンガ風の高いタム / 乾いたリム / 低めのリムから曲ごとに。ヴァースは頭から (共通の編曲は 16 小節のヴァースの後半だけなので `verse` で前半にも置く)。

## 5. ベースライン

- **転がるベース**: 16 分の 1・5・9・12・15 番目 (`bass_tech`) とその変種を rhythm.rs に足した (共通の部品。テックハウスで初めて使う):
  `bass_tech_oct` (12 番目をオクターブ上)・`bass_tech_half` (5 番目を抜いたヴァース向け)・
  `bass_tech_roll` (拍の 4 つ目の 16 分に弱いゴーストノートを足した密な版)。
  12 番目を下の 7 度にする版も試したが、リードのハモリと半音でぶつかる (`lead_harmony`) ので外した。
- 主パターン: bass_tech 2・oct・roll、ヴァース: half・tech・oct、2 回目以降のドロップの密: roll。
- 音色: DeepRollBass (deephouse の bass_tech と同じ短い saw) / TechnoBass を半々。ドライブ・深めのサイドチェイン。

## 6. メロディ / リード

- 主題はリフ (`TECH`): 3〜5 音、音域は `lo` −2・`hi` 5 (仕様の「5 度以内」より広い)、跳躍は 5 度まで、16 分のシンコペーション、2 小節単位。
  拍頭の長めの音で終わる型 (`tails`) を混ぜる (ハモリ `lead_harmony` は拍頭の 1 拍以上の和音の音が要る)。
- 共通の旋律の検査 (`melody_quality`) はフック寄りのジャンルの一覧に入らない (共通のテストは触らない約束) ので、2 度の割合・
  音価の種類・リズムの種類・強拍の和音の音の割合を満たすよう `Figure::Line` 0.55・`Arp` 0.35 を主に、`step` 0.5、
  弱起 0.9 (セクション頭)・0.2 (途中)、動き方は Chord・Common・Guide (Tension は強拍の和音の音が 0.30 まで下がるので外した)。
  そのため音域・音の数は仕様より広く、リフというより短いフレーズ寄り。
- 音色 (曲ごとに 1/3 ずつ): オルガン寄りのスタブの単音 / テクノのスタブの単音 / 短く切ったパルスのリード。ハモリが付くよう 2 声以上。

- **ドロップの主役は短いフック** (10 章): 2 小節の型 4 種 (`HOOK`) を主音・5 度・7 度・オクターブで繰り返すトラック `stab_loop`
  (主題と同じ音色、ディレイで飛ばす)。最後のドロップ (とダブルドロップ) 以外は、主題を前半 8 小節から外して後半 8 小節で足す。

## 7. 音色・編成

- 和音: **ほぼ無い**。スタブは 1 小節に 1 発 (`thstab_and`・`thstab_two`・`thstab_push`、ジャンルのファイルで登録)、バッキングの
  `tech_one` (2 小節に 1 発) をヴァース 0.7・ドロップ 0.5。合いの手は入れない。パッドはブレイク・ビルドと、ドロップの山の 8 小節だけ
  (共通の編曲がヴァースに置く `pad7` は `arranged` で外し、ドロップの `pad7` は後半 8 小節だけ残す)。高域のパッド `pad2` は山の 8 小節に重ねる。
  パッドを全部外すと広がりが足りない (`stereo_width_and_mono` の Side / Mid が −12 dB、基準 −10.5) ので、この量に落ち着いた。
- 上の重ね (`lead2`): TechnoPluck / TechnoFmPluck を半々 (peaktime と同じ候補。1 つに固定すると `preset_census` で 100 % になる)。
- スタブの音色: DeepStab / TechnoStab / TechnoPercStab (1/3 ずつ)。
- 足したもの: ベースの型 4 つ (rhythm.rs `BASS` の末尾)、パーカッションの型 3 つ (compose.rs `PATTERNS` の末尾)。プリセット・キット・音源の WASM は足していない。

## 8. 単調さ回避

- 曲ごと: BPM、スケール、ベースの型と音色、リード・スタブの音色、パーカッションの型と音、スウィングの量、ディレイの長さ、カットオフ。
- 2 回目以降のドロップは 35 % で密なベース、刻みの変種 (ハット・クラップ)。

## 9. 検証と実測

(2026-12-15、main 5c5013a + この枝、Apple M4)

- 作業中の検査: 作曲だけ `IBGM_TEST_JOBS=2 cargo test --release -p ibgm-compose -- --test-threads=2 --skip tests::render`、描画は
  `IBGM_GENRES=tech-house ... tests::render`。
- `tech_house_shape` (20 曲): ベースの 16 分の位置 (ドロップ・ヴァース) の 8 割以上が 1・5・9・12・15 (実測は各 18 % 前後、計 9 割)、
  ハットのスウィング 54〜58 %、同じ seed の deephouse よりスタブ (chords) の発音が 0.55 倍以下・和音 (chords・pad・pad2) が 0.7 倍以下・
  ベースとパーカッションの発音が多い。実測 (1 小節あたり、tech-house / deephouse): ベース 5.33 / 5.00、和音 1.57 / 2.55
  (うちスタブ 0.91 / 1.84)、パーカッション 18.81 / 14.17。
- `tech_house_loudness` (seed 1〜12 を描画): RMS −17〜−14 dBFS、peak −1.3 dBFS 以上、モノラル化 −1.5 dB 以内、ばらつき 1.5 dB 以内。
  実測: RMS −16.5〜−15.5 dBFS、peak −1.0、モノラル化 −0.31〜−0.71 dB、ばらつき 0.95 dB (`master_volume` 1.2 のまま)。
- deephouse との区別 (`genre_character_report`、`CHARACTER_SEEDS=30`。ジャンル内の一致 % と deephouse との一致 %、0.8 倍未満に ○):

  | 次元 | tech-house 内 | tech–deep | |
  |---|---:|---:|---|
  | 主題のリズムの型の素材の共有数 | 9 | 0 | ○ |
  | 主題のリズム (1 小節) | 6 | 0 | ○ |
  | 主題の頭 2 拍のリズム | 9 | 2 | ○ |
  | 主題の開始 | 49 | 26 | ○ |
  | 主題の輪郭の上下 (最初の 6 音程) | 6 | 3 | ○ |
  | フレーズ末の向き | 17 | 13 | ○ |
  | 主題の反復の構造 | 14 | 11 | ○ (0.79) |
  | 編成の重なり: break | 94 | 75 | ○ |
  | 編成の重なり: verse / drop | 95 / 98 | 83 / 86 | |
  | 構成の骨格 | 5 | 7 | |

  `backing_rhythm_report` の chords の最頻の型の一致: tech-house 内 72 %、deephouse–tech-house 29 %。

## 10. 本場との照合 (2026-12-16)

ユーザーの指摘「本場の曲を聴き直すとジャンルに沿っていないものが多い。雰囲気でなく作り方を調べて、憶測で組まない」を受け、
hard-techno (10 章)・trap (10 章)・gabber (11 章) と同じ手順で、制作の解説を調べ (10.1)、いまの出力を数え (10.2)、差を直した (10.3)。

### 10.1 調査の要点

制作の解説・記事・製作者の話・サンプルパックの説明 (16 件)。文章で読めたものだけ (動画・譜例の画像は読めていない)。
[TH9] (musicproductionwiki) と [TH10] (The Producer School) は生成記事らしい (同じ主張の繰り返し・換算の誤り・残った下書きの参照)
ので信頼度を下げた。[TH8] (Mix Elite) は宣伝を含む記事。[TH15] はパックの説明 (検索の抜粋)。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | 122〜130 (125〜128 が中心) | [TH1] 130、[TH5] 122〜128、[TH6] 125〜130、[TH7] 122〜127、[TH3] 125〜128、[TH8] 124〜128 |
| キック | 4 つ打ち、短く・パンチがあり、ベースの場所を空ける | [TH2] [TH5] [TH8] [TH11] (短く深く暗く、時に歪む) |
| ハット | 裏のオープンハット、16 分のクローズドハット / シェイカー | 裏 [TH4] [TH6] [TH7] [TH8] [TH3]、16 分 [TH4] [TH6] [TH2] |
| クラップ | 2・4 拍 (重ねる) | [TH2] [TH4] [TH5] [TH6] [TH3] [TH8] |
| ライド | 拍の頭 (909 のライドをキックの下に、ほとんど聞こえない程度) か 8 分 | 拍 [TH4] [TH5]、8 分 [TH7]、「一定のライド」[TH12] |
| パーカッション | 多い (シェイカー・リム・コンガ、ラテン / アフリカの音) | [TH2] [TH8] [TH6] [TH15] |
| ベースの音 | 1〜2 音、短調、キックでサイドチェイン | 1〜2 音 [TH2] [TH8]・1 音 [TH1]、サイドチェイン [TH2] [TH4] [TH3] [TH8] [TH14] |
| ベースの繰り返し | 1〜4 小節 | [TH2] (1〜4 小節)、[TH1] (4 小節)、[TH4] (2 小節) |
| フック | **1 つの短いフック** (声の切れ端か和音のスタブ・短いシンセのスタブ) を繰り返す。「拍の周りを動く一定のスタブ」 | [TH8] [TH12] [TH2] (覚えやすいフック)、[TH1] (リード G3–A♯3–G3 の 3 音)、[TH13] (1 つの声ネタ)、[TH14] (オルガンのスタブ)、[TH9] |
| 和音 | 少ない (進行を持たない) | [TH8] [TH1] (和音なし)、[TH13] (削ぎ落とした編曲)、[TH9] |
| 構成 | DJ 向けのリズムのイントロ (16〜32 小節) → ビートの無いブレイク → ドロップ。8 小節ごとに要素を変える | [TH1] [TH3] (32) [TH8] (32)、8 小節 [TH1] [TH3] |
| ドロップの長さ | 32 小節 | [TH3] (A〜D の 4 つの 8 小節)、[TH8] |
| 調 | 短調 (F・F♯・G・A マイナー) | [TH2] [TH8] [TH3] (フリギア) [TH9] |

**1 つの出典だけの点**: ドロップの後半で旋律を変える・C・D でシェイカーを足す [TH3]。8・16 小節ごとのドラムのフィル [TH2]。
ノイズの多いスネア・303 風の旋律・歪んだキック [TH11]。アウトロ 32 小節 [TH8] ([TH9] は 16〜32)。キックの直前のこっそりしたスネア [TH5]。
フックは 2 小節鳴って 6 小節休む [TH9] (生成記事らしい)。2 回目のドロップで声の切れ端を変える [TH8]。

**食い違い**: ベースとキックの関係 — 16 分の 1・5・9・12・15 (5 つのうち 3 つがキックと同じ拍) [TH1] / ほぼ裏 [TH8] [TH9] / 主音をキックに
重ね、間を 5 度とオクターブで埋める [TH10]。スウィング — 60〜75 % [TH5]・60〜65 % [TH6]・56〜58 % [TH10]・FL の 40 % [TH8]・10〜15 % [TH9]
(DAW ごとに数え方が違い、比べられない)。

**未確認**: ラウドネス、旋法の割合 (ドリアは出典に無い。フリギアは [TH3] だけ)、ブレイクの長さの数値、スタブ / フックの音数の数値、
minimal-techno・deep-house との制作上の差を数値で書いた資料 (deep-house との差は「和音が少なく打楽器的・声は切れ端」[TH11]・検索の要約だけ)。

### 10.2 いまの出力との差 (30 曲、ドロップはフェイクを除く。`tech_house_source` の `--nocapture`)

「前」は直す前の tech_house.rs を同じ検査で数えた値。

| 指標 | 本場 (10.1) | 前 | **後** | deep-house | minimal-techno | future-house |
|---|---|---:|---:|---:|---:|---:|
| 前半 8 小節に主題の無いドロップ | (フックで始まる) | 0/88 | **48/96** | 0/83 | 0/76 | 0/80 |
| ドロップの上モノの主役の音程の種類 | 少ない (1 つの短いフック) | 6.0 | **2.4** | 6.3 | 5.6 | 6.6 |
| 同、繰り返しの長さ (小節) | 短い反復 | 16.0 | **2.0** | 15.2 | 15.5 | 15.4 |
| 同、音数 / 小節 | 短い | 3.40 | **2.67** | 2.87 | 3.40 | 5.03 |
| ドロップの上モノの層 (トラック数 / 小節) | 少ない | 4.12 | 4.35 | 4.21 | 3.00 | 2.70 |
| ドロップのライドの小節 | 拍の頭か 8 分 | 0.00 | **1.00** | 0.00 | 0.00 | 0.00 |
| 最長の山 (続くドロップ、小節) | 32 | 21.3 | **25.6** | 17.1 | 20.8 | 19.7 |
| ベースの音数 / 小節・1 小節の音程 | 1〜2 音 | 5.85・1.06 | 5.89・1.06 | 5.13・1.34 | 6.20・1.04 | 5.11・1.10 |
| ベースのうちキックと同じ拍・8 分の裏 | 食い違い | 0.52・0.18 | 0.52・0.17 | 0.30・0.51 | 0.18・0.41 | 0.06・0.75 |
| ベースの繰り返し (ドロップ、小節) | 1〜4 | 9.8 | 9.7 | 12.6 | 9.3 | 12.7 |
| パーカッション (perc + shaker) / 小節 | 多い | 18.7 | 18.7 | 14.9 | 3.4 | 8.8 |
| スタブ (chords) / 小節 | 少ない | 1.06 | 1.06 | 2.20 | 0.78 | 3.51 |
| 裏のオープンハット | ある | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| 最初のドロップまで (小節) | 16〜32 | 32.8 | 32.8 | 31.7 | 34.1 | 29.1 |
| アウトロ (小節) | 32 ([TH8] だけ) | 14.4 | 14.4 | 14.7 | 13.9 | 11.5 |
| ブレイク (個 / 曲) | ある | 1.1 | 1.1 | 1.1 | 0.1 | 0.8 |
| 曲の長さ (秒) | — | 216 | 224 | 215 | 221 | 208 |
| 旋法 | 短調 | 短調 15・ドリア 13・ミクソリディア 2 | 同じ | 短調 14・ドリア 12・長調 4 | 短調 14・ドリア 10・ミクソ 6 | 長調 11・短調 11・ドリア 5・ミクソ 3 |

(「主役」は直した後の tech-house はフック `stab_loop`、ほかは主題 `lead`。上モノの層は lead・lead2・keys・vox・arp・stab_loop・chords・pad・pad2。)

外れの大きい順: ① **ドロップの主役が 16 小節の主題** (音程 6 種・繰り返し無し) で、deep-house・minimal-techno・future-house と同じ作り
(「隣のジャンルの作り」)。本場は 1 つの短いフックの反復。② ドロップに**ライドが無い** (4 件が挙げる)。③ ドロップ (山) が 16 小節中心
(本場 32 小節)。BPM・キック・裏のハット・クラップ・パーカッションの量・和音の少なさ・ベースの音数・長いイントロ・ブレイクは本場どおり。

### 10.3 直した点

- **ドロップの主役を 2 小節の短いフックに** (`drop_hook`、`Hooks::mixed`、新しいトラック `stab_loop`): ドロップ (フェイクを除く) の全小節に、
  曲ごとに 2 小節の型 4 種 (`HOOK`: 8 分の裏 2 打 + 食い / 3+3+4 の食い / 裏 2 打と最後の 16 分の食い / 前半の呼びかけ 3 打と後半の答え 2 打)
  から 1 つ選んで、**主音・5 度・7 度・オクターブだけ** (1 つの型で 2〜3 種、2 小節に 4〜6 音、16 分の短い音) で繰り返す。和音が i–VII・iv・
  副次ドミナントに動いても半音でぶつからない度数だけにした。音色は主題 (`lead`) と同じ (オルガン / テクノのスタブ / パルス)、ディレイで飛ばし、
  リバーブは付けない。乱数は新しい系列 `tech-house-hook`。
  - 聴こえ方: ドロップの頭は、ベース・ドラムの上で同じ 2 小節の短いスタブのフックだけが繰り返す。最後でないドロップは 9 小節目から主題 (前と同じ
    16 小節の主題の後半) がフックの上に乗る。最後のドロップ (とダブルドロップ) は頭からフックと主題・オクターブ上・高域のパッドが揃う (全部が揃うのは最後の山)。
- **主題は後から足す**: 最後でなく、すぐ後にドロップが続かないドロップ (30 曲の 50 %) では、主題を前半 8 小節から外し (後半から足す)、オクターブ上の
  重ね `lead2` と高域のパッド `pad2` を外した ([TH1] [TH3] の「8 小節ごとに要素を変える」)。主題はブレイク・イントロの予告には残る。
- **ドロップにライド** (トラック `ride`): 拍の頭に 909 系 (キット techno) の短いライドを小さく (音量 0.12、4 kHz 以上だけ、キックで軽く下げる)。
  - 聴こえ方: ドロップの間、キックの上で細い金属のチッという音が拍ごとに鳴る (ハットより小さい)。
- **ダブルドロップを 0.3 → 0.6**: 最後の山が 32 小節 (16 + 16) になる曲が増える ([TH3] [TH8] の 32 小節のドロップ)。曲は平均 8 秒長くなった (2:00〜5:00 の内)。
- 検査 `tech_house_source` (30 曲、同じ指標で deep-house・minimal-techno・future-house も): 前半に主題の無いドロップが 4 割以上 (ほかは 2 割未満)、
  主役の音程 3 種以下でほかの半分以下、繰り返し 2 小節以下でほかの 4 分の 1 以下、音数 3 / 小節以下でほかより少ない、ベースの 1 小節の音程 1.2 種以下、
  パーカッションが deep-house より多く minimal-techno の 2 倍超、スタブが deep-house の 0.6 倍未満、裏のオープンハットとライドがドロップの全小節、
  最初のドロップまで 24 小節以上、最長の山が 24 小節以上でほかより長い。
- 音量 (直した後、`tech_house_loudness`、seed 1〜12。LAN のコンテナ): RMS LOUD_RANGE dBFS、peak −1.0 dBFS、モノラル化 MONO_RANGE dB。
  `stereo_width_and_mono`・`master_highs` も通る。`master_volume` は変えていない。

### 10.4 直さなかった点と理由

- **ベースとキックの関係** (いまは 5 打のうち 3 打がキックと同じ拍): 出典が食い違う (10.1)。作った時の根拠 [TH1] (NI の作例) の型のまま。
- **スウィングの量** (54.7〜57.8 %): 出典の数値は DAW ごとの数え方で比べられない。[TH10] の 56〜58 % とは重なる。
- **アウトロを 32 小節に**: [TH8] だけ ([TH9] は生成記事らしい)。groove の構成の共通の処理 (form.rs) の範囲 (16 小節まで)。
- **ドリアを減らす**: 出典は「短調」までで、ドリアは短調系の旋法 (主音の上が短 3 度)。作った時の仕様 (new_genres.md N3.2) のまま。
- **ベースの繰り返しの長さ** (ドロップで 9.7 小節): 1 小節の型は同じで、和音の根音の動き (2 小節ごと) と 8 小節目の終わりのフィル・キメで
  ずれる。8・16 小節ごとのフィルは出典 [TH2] どおり。
- **ドロップの上モノの層の数**: 主題を減らしたぶんフック・ライドが増え、層の数は前とほぼ同じ (4.12 → 4.35)。パッドまで外すと広がりが足りない
  (10.6)。主旋律系の重なりは、前半はフックだけになった。
- **声の切れ端のフック**: 声のフォルマント合成は作らない決定 (new_genres.md)。出典のもう一方 (スタブ) で置いた。
- **ノイズの多いスネア・歪んだキック** ([TH11] だけ)、**キック直前のこっそりしたスネア** ([TH5] だけ)。

### 10.5 仮に決めた点

- フックの型 4 種のリズムと音数 (2 小節に 4〜6 音)・度数 (1・5・7・8): 出典は「1 つの短いフック」「拍の周りを動くスタブ」「3 音のリード」まで。
  **具体のリズムと 2 小節の長さは憶測** (hard-techno の 1 小節より少し長くした)。
- 主題を後半 8 小節から足すこと: 「8 小節ごとに要素を変える」[TH1] [TH3] からの推論。**どのドロップで減らすかは憶測** (hard-techno と同じ規則)。
- ライドを拍の頭 (8 分でなく) にしたこと・音量: 拍の頭が 2 件・8 分が 1 件。音量は「ほとんど聞こえない程度」[TH5] から小さく (試聴していない)。
- ダブルドロップの確率 0.6: 出典は「32 小節」まで。全部を 32 にすると曲の長さ・ドロップの割合 (曲の半分まで) の制約に当たりやすいので半分強にした。

### 10.6 共通の検査で当たったもの

- `stereo_width_and_mono` (seed 2): 最後でないドロップからパッド (`pad`) も外した版は Side / Mid が −11.4 dB (基準 −10.5)。フックに幅 (Width 1.6) を
  付けても −10.8 dB、少し左に振っても −10.9 dB。検査は変えず、パッド (後半 8 小節の薄いパッド) は残した (高域の `pad2` だけ外す)。
- `melody_quality` (seed 1、山 2 つの曲): 最後でないドロップから主題を丸ごと外した版は主旋律が 60 音 (下限 61)。検査は変えず、主題を前半だけ外して
  後半 8 小節で足す形にした。
- 譜面のダイジェスト: tech-house だけが変わる (フック・ライドの追加、構成の確率)。

### 10.7 ユーザーへの質問の案

1. ベースはキックと同じ拍にも音がある「1・5・9・12・15」のままでよいですか、それとも「ほぼ裏 (キックの間)」に寄せますか (出典が分かれています)。
2. ドロップのフックは 2 小節の短いスタブにしました。声の切れ端の代わりとして、音色は主題と同じ (オルガン / スタブ / パルス) でよいですか。
3. 最後でないドロップは、頭 8 小節をフックだけにして主題を後半から足しました。主題をそのドロップから丸ごと外す方が本場に近いと感じますか。
4. 旋法は短調 5 割・ドリア 4 割のままでよいですか (出典は「短調」とだけ書き、ドリアの記述はありません)。
5. アウトロは最長 16 小節です。DJ 向けに 32 小節まで伸ばしたいですか (共通の構成の処理を触る変更になります)。
6. ライドは拍の頭に小さく入れました。8 分で刻む方がよいですか、それとも聞こえない方がよいですか。

### 10.8 出典

- [TH1] Native Instruments (Tim Cant): Tech house https://www.native-instruments.com/blogs/blog/tech-house (= new_genres.md の [N2])
- [TH2] MusicRadar: How to make a banging tech house groove https://musicradar.com/how-to/tech-house-groove
- [TH3] EDMProd (Simon Haven): How to Make Tech House like FISHER in 5 Easy Steps https://www.edmprod.com/how-to-make-tech-house/
- [TH4] Loopmasters: How To Make A Tech House Beat & Bass Tutorial https://www.loopmasters.com/articles/4300-How-To-Make-A-Tech-House-Beat-Bass-Tutorial
- [TH5] Attack Magazine: Chugging tech house (Beat Dissected) https://www.attackmagazine.com/technique/beat-dissected/chugging-tech-house/
- [TH6] Attack Magazine: Deep tech house (Beat Dissected) https://www.attackmagazine.com/technique/beat-dissected/deep-tech-house/
- [TH7] Attack Magazine: Dirty tech house (Beat Dissected) https://www.attackmagazine.com/technique/beat-dissected/dirty-tech-house/
- [TH8] Mix Elite: How to Make Tech House: BPM, Song Structure and Sounds https://mixelite.com/?p=41325 (宣伝を含む)
- [TH9] Music Production Wiki: How to make tech house https://musicproductionwiki.com/articles/how-to-make-tech-house (生成記事らしい)
- [TH10] The Producer School: Building a Rolling Bassline Like Chris Stussy https://theproducerschool.com/blogs/featured-blogs/building-a-rolling-bassline-like-chris-stussy-the-3-note-pattern-that-defines-modern-tech-house (生成記事らしい・パックの宣伝)
- [TH11] Wikipedia: Tech house https://en.wikipedia.org/wiki/Tech_house (= [W2])
- [TH12] DJ TechTools (2014): Creating tech house style grooves in Traktor https://djtechtools.com/2014/05/12/creating-tech-house-style-grooves-in-traktor/
- [TH13] Magnetic Magazine: How It Was Made — Pursefurst "PIMP" https://magneticmag.com/2026/12/how-it-was-made-pursefurst-pimp-desolat-tech-house/
- [TH14] Magnetic Magazine: How It Was Made — Braydon Terzo "Work" https://magneticmag.com/2025/10/how-it-was-made-braydon-terzo-work-feat-nevve-sound-delite/
- [TH15] Loopmasters のパックの説明 (検索の抜粋のみ): Tech House Vol 1・2、Tuff Tech、Mainroom Tech House ほか https://www.loopmasters.com/genres/66-Tech-House
- [TH16] Attack Magazine: Low end theory — the off-beat bass (tech house に限らない) https://attackmagazine.com/technique/tutorials/low-end-theory-exploring-eight-common-bassline-styles/

## 11. 出典 (作った時)

docs/new_genres.md N10 の [N2] (Native Instruments の tech house の作例)・[W2]。
