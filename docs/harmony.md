# 和声の彩り: 転調と借用和音 (調査と実装)

作曲 (`src/compose/harmony.rs`) が使う転調の手法と、ダイアトニック以外の和音 (借用和音・セカンダリードミナントなど) の
まとめ。出典は一般的な和声学の教科書的な知識と、ジャンルの定番進行の聞き取り・解説記事による。数値は実装の計測値。

## 1. 定番の進行 (ジャンル別)

| ジャンル | 定番 | 彩りとしてよく出るもの |
|---|---|---|
| ハウス | i7–iv7 の 2 コード、vi–IV–I–V、ii7–V7–Imaj7 (ディープハウス / ガラージ)、Dm7–G7 の 2 コードのループ | セカンダリードミナント (V7/ii)、経過的な減七 (#iv°7)、短調の iv を IV にする (ドリア) / 長調の iv (同主調から借用) |
| トランス | i–VI–III–VII、i–VI–VII–i、vi–IV–I–V | sus2 / sus4 (解決しない浮遊感)、長調での bVI–bVII (エピックトランス)、短調の IV (ドリア) |
| EDM (big room / progressive) | vi–IV–I–V、i–VI–III–VII | sus4 → 三和音、sus2、iv (借用)、bVI–bVII–I |
| ユーロビート | VI–VII–v–i、IV–V–iii–vi (王道進行)、IV–V–I | セカンダリードミナント (III7 → vi が王道進行の定番)、経過減七、V+、サビ前の V7sus4 → V7 |
| チップチューン (ゲーム音楽) | I–V–vi–IV、I–IV–V、最後に bVI–bVII–I (マリオ終止) | bVI–bVII、セカンダリードミナント、クリシェ (I → I+ → I6)、経過減七、V+ |

## 2. 転調の手法

最後のドロップ (サビ / 主題の 2 周目) で半音か全音上げる。転調の位置はセクションの頭 (4 小節グリッドの上)。
準備のコードは **転調するセクションの直前の小節** (とその前の小節) に、**旧キーの度数** で書く
(譜面の `chords` を読めば準備が分かる)。転調するセクションの名前には `(key +2: pivot)` のように上げ幅と手法を書く。

| 手法 | 準備のコード (新しいキーで) | 例 (C → D) | 使うジャンル |
|---|---|---|---|
| ドミナント (`dominant`) | 直前の小節に V7 | A7 → D | 全ジャンル |
| sus4 → V7 (`sus4-dominant`) | 直前の小節を Vsus4 → V7 (半小節ずつ) | Asus4 A7 → D | ダンス系・ユーロビート |
| ピボット (`pivot`) | 2 小節前に両方のキーに共通する三和音 (新しいキーで ii か IV を優先)、直前に V | Em (C の iii = D の ii) → A → D | ダンス系・チップチューン。共通の三和音が無ければドミナントにする |
| bVI–bVII (`bVI-bVII`) | 直前の小節を bVI → bVII (半小節ずつ)。ベースが全音で上がって新しい主音に着く | Bb C → D | チップチューン (マリオ終止の転調版) |
| クロマチック (`chromatic`) | 直前の小節を bVII → vii°7。ベースが半音で新しい主音へ | C C#°7 → D | ダンス系・チップチューン |
| トラックドライバー (`truck driver`) | 準備なしで上げる。ユーロビートではキメの小節 (全休止) を新しいキーの V にする | (キメ: A) → D | ユーロビート・ダンス系 (10%) |

- 選び方の重み: ユーロビートは truck driver 0.45 / sus4 0.35 / dominant 0.2、チップチューンは bVI-bVII 0.35 / dominant 0.25 /
  pivot 0.2 / chromatic 0.2、ダンス系は dominant / sus4 / pivot 各 0.25、chromatic 0.15、truck driver 0.1
- ユーロビートはキメの小節に準備のコードを置く (キメのスタブが V を鳴らす)
- 転調するセクションへのアウフタクトは旧キーの区間で鳴るので、新しいキーの高さに書き直し、準備のコード上で拍頭や長い音が
  コードトーンから外れたら近くの構成音へ寄せる

## 3. 借用和音・変化和音

進行の **素材** (ドロップの 8 小節・A/B メロ・ビルド) に入れる。同じ素材を使うセクションは同じ和音になり、使い回す
メロディと食い違わない。メロディはこの和音の上で作るので、強拍のコードトーン判定や経過音の臨時記号もその和音に合う。
置き場所は 8 小節の 2・3・6・7 小節目 (フレーズの途中と問いの終わり)。頭と答えの終止は変えない。隣り合う小節には入れない。
sus2 / sus4 / 経過的な減七は、以前はここにも入れていたが、どこにでも出て「流れが不自然」になるので、6 章の場所の規則だけで
入れるようにした。

| 種類 | 書き方 (例) | 条件 |
|---|---|---|
| セカンダリードミナント | 小節の後半に次の和音への V7 (`6 3(dom7)` → `6`) | 次の和音が長・短三和音で主和音以外 |
| 平行調への一時転調 | 平行調の主和音へ向かう V7 (長調の III7 → vi、短調の VII7 → III) | 上の特別な場合 (別に数える) |
| 借用 iv (長調) | `4 4(min)` (IV → iv) | 長調で IV の小節 |
| 借用 bVI–bVII (長調) | `6b(maj) 7b(maj)` → `1` | 長調で次が主和音 |
| ドリアの IV (短調) | `4(maj)` | 短調で iv の小節 |
| クリシェ | `1 1(aug)` → `1(6)` | 長調で主和音の小節 (次が主和音なら I6 にする) |
| V+ | `5 5(aug)` → `1` | 長調で V の小節、次が主和音 |

1 曲あたりの数: ドロップの素材にハウス / ユーロビート / チップチューンは 1〜2 個、トランス / EDM は 0〜1 個、A/B メロに各 0〜1 個
(60%)、ビルドに 0〜1 個 (50%)。

### 3.1 計測 (5 ジャンル × 35 シード、`cargo test harmony_variety_and_clashes -- --nocapture`。6 章の変更前)

| ジャンル | 転調の手法 (出たもの) | 彩り (回数) |
|---|---|---|
| house | dominant / pivot / truck driver | secondary dominant 27、passing dim7 19、dorian IV 3、borrowed iv 2、relative tonicization 2、sus4 resolve 2 |
| trance | chromatic / dominant / pivot / sus4-dominant | sus2 float 33、secondary dominant 9、sus4 resolve 4 |
| edm | chromatic / dominant / sus4-dominant / truck driver | sus2 float 39、secondary dominant 5、sus4 resolve 4、borrowed iv 2、relative tonicization 1 |
| eurobeat | dominant / sus4-dominant / truck driver | secondary dominant 56、passing dim7 31、sus4 resolve 16、relative tonicization 4、V+ 1 |
| chiptune | bVI-bVII / chromatic / dominant / pivot | secondary dominant 48、passing dim7 29、relative tonicization 7、borrowed bVI-bVII 6、V+ 2、aug cliche 1 |

トランスと EDM はほとんど短調なので、長調向けの借用 (bVI–bVII・iv・クリシェ・V+) はほぼ出ない。

### 3.2 衝突の指標

`compose::clashes(&score)`: シンセの全トラックについて、8 分より長い音が 2 音以上同時に鳴っている 16 分のうち、半音
(短 2 度・長 7 度・短 9 度) でぶつかる組があり、少なくとも一方がコードトーンでない 16 分の割合。コード構成音どうしの半音
(maj7 の 7 度と根音) は数えない。pulse2 (リードの遅れたエコー) は除く。「彩りの小節」は臨時記号付きの度数か、dom7 / dim /
dim7 / aug / sus / 6 のコードを含む小節。

| 段階 | 全体 | 彩りの小節 |
|---|---|---|
| 彩りを入れただけ | 0.020 | 0.022 |
| `follow: root` の 3/5/7 度を構成音に (ベースの 5 度が借用和音の 5 度と合う) | 0.013 | 0.016 |
| 借用和音の上の経過音を同主短調の音に + 4 分以上の非和声音を構成音へ寄せる (`soften`) | **0.004** | **0.004** |
| メロディの仕上げ (`tidy`、docs/melody.md 6.4) | 0.002 | 0.004 |
| sus / dim を場所の規則だけにする (6 章) | **0.000** | **0.000** |

テスト (`harmony_variety_and_clashes`) は、1 曲ごとに全体 ≤ 0.12・彩りの小節 ≤ 0.15 (16 分 64 個以上あるとき)、全体の平均 < 0.03、
手法が 5 種以上・ユーロビートとチップチューンで 2 種以上、彩りがジャンルごとに 3 種以上・全体で 9 種以上を確かめる。

## 6. sus2 / sus4 / dim を置く場所

### 6.1 調査

【確】は本文で確かめたこと、(要約) は検索結果の要約だけで確かめたこと、【補】は調査からの推定 (実装の判断)。

- 【確】sus4 は 4 度が 3 度へ下りて解決する和音。ポップスでは解決しないまま使うことも多い。V7sus4 は三全音を含まないので浮遊感があり、
  sus を続けると解決を引き延ばせる [S1]
- 【確】sus4 は sus2 より不安定。よくある使い方は終止の Vsus4 → V → I、V → Isus4 → I、IVsus2、sus2 の繰り返し (ヴァンプ) [S2]
- 【確】メロディは 4 度を保ってから 3 度へ下りる。前の和音の共通音を伸ばして掛留にする [S1]
- 【確】減七 vii°7 は根音の無い V7 として働く。ほかの度数の上では副次的な vii°7/x。共通音の減七 (♯ii°7 → I、♯vi°7 → V) は
  半音上へ解決する。IV → ♯iv°7 → V、♭iii°7 の経過的な減七もある [S3]
- (要約) 短調の iiø7 → V7 → i (半減七)
- 【確】王道進行 IVM7 → V7 → iii7 → vi は J-POP とユーロビートで定番。III7 の変形もある [S4]
- 【確】sus はトランスの「アンセム的・多幸的」な響き、解決しない sus は「憧れ」の感じ [S5]
- 【確】sus4 は調が曖昧なので、転調のきっかけにも使う [S6]
- 【補】置き場所の規則は調査からの推定: sus4 / 減七は「次へ進みたい」緊張なので、盛り上げる直前 (サビの前の小節) と
  セクションの末尾 (半終止・終止の前) に置く。盛り上がりの瞬間は、最高音を sus の音 (4 度・2 度) にして解決を半小節遅らせ、
  頂点を引き延ばす

### 6.2 置き場所の規則 (実装)

テンプレートの途中 (`harmony::colorize`) からは sus / dim を外し、次の 3 種類の場所だけに置く。伴奏 (パッド・ベース・アルペジオ) は
コード進行を鳴らすので、メロディと同じ sus / dim になる。メロディはこのコードの上で作り、仕上げ (`tidy`) でコードトーンか経過音・
刺繍音にそろえる。

| 場所 | 種類 (plan.colors の名前) | 書き方 | 条件 |
|---|---|---|---|
| 盛り上げる直前 (サビ相当の直前の小節) | pre-climax sus4 | `5(sus4) 5`、ダンス系は `X(sus4) X` | V の小節、またはトランス / EDM の三和音の小節 (85%) |
| 〃 | pre-climax dim7 | `X Y#(dim7)` (サビの最初の和音の半音下の減七を小節の後半に) | 上に当たらないとき |
| 〃 (最高音の小節の前の小節) | pre-peak dim7 | 頂点の和音の半音下の減七を小節の後半に | 頂点の sus を入れたとき。クライマックス前の緊張のコード |
| 盛り上がりの瞬間 (サビ相当の最高音の小節) | climax sus4 / climax sus2 | `X(sus4) X`: 前半 sus、後半で解決 | 最高音が小節の前半で鳴り始め、3 度 (→ 4 度に上げる) か根音 (→ 2 度に上げる)、または 5 度 (そのまま) のとき。後半の頭に元の音を置いて解決する。セクション内の音域 2 オクターブを越えるなら入れない |
| セクションの末尾 | half-cadence sus4 | `5(sus4) 5` | 最後の小節が V (半終止) |
| 〃 | cadence sus4 | 最後から 2 小節目の V を `5(sus4) 5` | V → I の終止 |
| 〃 | section-end sus2 | `X(sus2)` (解決しない) | トランス / EDM の三和音 |
| 〃 | link dim7 | 次のセクションの最初の和音の半音下の減七を小節の後半に | 上に当たらないとき |

- イントロとアウトロ、転調の準備の小節には入れない (転調の準備は 2 章の sus4-dominant が持つ)
- セクションの末尾は 50%、盛り上げる直前は 85% の確率で入れる

### 6.3 計測 (5 ジャンル × 35 シード)

`compose::color_places(&score)` は sus2 / sus4 / 7sus4 / dim / dim7 / m7b5 の和音を、盛り上げる直前 (サビ相当の直前の小節と最高音の
小節の前の小節)・頂点 (最高音の小節)・セクションの末尾 (最後の 2 小節)・転調の準備 (転調の 1〜2 小節前)・それ以外に分けて数える。

| ジャンル | 直前 | 頂点 | 末尾 | 転調の準備 | それ以外 |
|---|---|---|---|---|---|
| house | 24 | 8 | 16 | 0 | 0 |
| trance | 27 | 6 | 29 | 2 | 0 |
| EDM | 31 | 14 | 34 | 2 | 0 |
| eurobeat | 30 | 6 | 30 | 6 | 0 |
| chiptune | 25 | 8 | 24 | 8 | 1 |

変更前は sus2 float (トランス 33・EDM 39)・passing dim7 (ハウス 19・ユーロビート 31・チップチューン 29) がフレーズの途中に
出ていた。衝突の指標は全体 0.002 → 0.000、彩りの小節 0.004 → 0.000。テスト (`harmony_variety_and_clashes`) は、ジャンルごとに
「それ以外」が 1 割以下で、頂点の sus が 1 回以上あることを確かめる。

彩りの回数 (35 シード):

| ジャンル | 彩り (回数) |
|---|---|
| house | secondary dominant 38、link dim7 33、pre-climax dim7 26、pre-climax sus4 21、half-cadence sus4 10、cadence sus4 7、dorian IV 7、relative tonicization 5、borrowed iv 4 |
| trance | section-end sus2 50、pre-climax sus4 49、secondary dominant 28、cadence sus4 21、dorian IV 4、relative tonicization 4 |
| EDM | pre-climax sus4 53、section-end sus2 52、secondary dominant 30、half-cadence sus4 12、cadence sus4 7、borrowed iv 6、borrowed bVI-bVII 5、relative tonicization 1 |
| eurobeat | secondary dominant 98、pre-climax dim7 29、link dim7 28、pre-climax sus4 26、half-cadence sus4 17、cadence sus4 15、relative tonicization 4、V+ 3 |
| chiptune | secondary dominant 72、pre-climax dim7 30、half-cadence sus4 27、link dim7 18、pre-climax sus4 17、relative tonicization 7、borrowed bVI-bVII 5、V+ 3、cadence sus4 3、aug cliche 2 |

頂点の sus (climax sus2 / sus4) と pre-peak dim7 は作曲の後に入れるので、この表 (plan の段階) には出ない。

### 6.4 参照 URL

- S1 https://sleepfreaks-dtm.com/music-theory/sus-2/
- S2 https://www.hooktheory.com/cheat-sheet/suspended-chords
- S3 https://en.wikipedia.org/wiki/Diminished_seventh_chord
- S4 https://en.wikipedia.org/wiki/Royal_road_progression
- S5 https://www.musicradar.com/how-to/suspensions
- S6 https://scrapbox.io/villagepump/転調パターン全網羅

## 7. 転調の予兆

### 7.1 調査

- 【確】転調の手法: ピボット (両方のキーに共通の和音)、共通音、半音階的な転調、減七の異名同音、準備なしのフレーズ転調
  (トラックドライバー) [M1]
- 【確】「冬がはじまるよ」はサビの 2 小節前から新しいキーの ii–V を置き、続けてターゲットの V で転調する [M2]
- 【確】転調の型の一覧: sus4 をきっかけにする、共通の和音、半音で上がる和音の組、ドミナントモーション、ベースが半音で上がる
  Csus4 → C → D♭sus4 → D♭、転調の直前のメロディの臨時記号、最後のサビで半音上げる [M3]
- 【確】トラックドライバーは機械的と批判されることがあり、ユーロビートでは比較的少なく、スペースシンセで多い。
  ロックマン 2 の例 [M4]
- 【確】間奏の直後に上げる、ピボットの音を伸ばして繋ぐ [M5]
- 【確】EDM の 8 小節のビルドアップ: ノイズのスイープ、和声に合わせたライザーの音程、最後の小節のフィル [M6]
- (要約) スネアロールを倍々に細かくする、最後の拍を切る、4〜16 小節のライザー (musicradar のビルドアップの記事、ujam)
- 【補】一時転調で新しいキーを先に少しだけ聴かせる (tonicization)。グラディウスが転調を匂わせる例 (検索要約)

### 7.2 実装 (`harmony::foreshadow`)

転調する小節 (4 小節グリッド上) の 1 小節前が準備の小節 (2 章の手法)。その前の小節に、ジャンルと種で選んだ和音の予兆を置き、
転調に近づくほど新しいキーの色を濃くする。メロディと伴奏はこの和音の上で作るので、予兆の間も旧キーの素材と新しいキーの音が
ぶつからない (衝突の指標は 0.000)。

| 手法 | 書き方 (例: ハ長調 → ニ長調) | 長さ | 強まり方 |
|---|---|---|---|
| dominant pedal | 新しいキーの V を根音にした `Asus4` → `A7sus4` → 準備の小節の `A7` | 準備の前に 1〜3 小節 | sus4 (旧キーと共通の音だけ) → 7sus4 → 3 度の入った V7 |
| ii-V | (`Bm` →) `Em A7` → 準備の小節 | 1〜2 小節 | 新しいキーの vi → ii–V → V。ピボットの手法なら、ピボットの小節の後半を V7 に |
| rising sus | 準備の小節の最初の和音へ、半音ずつ上がる `X(sus4) X` の組 | 1〜3 小節 | ベースが小節ごとに半音上がる |
| hint | 転調の 4〜7 小節前の小節の後半に新しいキーの主和音 (`D`) | 半小節 | 予兆の最初の、弱い一瞬 |
| riser (編曲) | ダンス系のビルド・ユーロビートの B メロの既存のライザー、サビの途中の転調では繋ぎの 2 小節に 2 小節のライザー | 2〜8 小節 | ライザーが上がっていき、転調の頭でクラッシュ |
| kime (編曲) | ユーロビートの既存のキメ (全休止) の小節が準備の小節 | 1 小節 | 最後の一押し |

- ジャンル別の重み: ユーロビート ii-V 0.4 / dominant pedal 0.3 / rising sus 0.3、チップチューン rising sus 0.4 / ii-V 0.3 /
  dominant pedal 0.3、ダンス系 dominant pedal 0.4 / rising sus 0.3 / ii-V 0.3。準備の小節が V で始まらない手法 (bVI-bVII・
  chromatic) では dominant pedal を使わない。トラックドライバー (準備なし) では和音の予兆は hint だけ (70%)、ほかは hint を 40%
- 予兆はイントロに入れない。最も遠くて転調の 8 小節前
- リバースシンバルの代わりに既存のライザーとクラッシュを使う (新しい音色は足していない)

置き場所:
- 前のセクションの後半で予兆 → サビ相当の頭で転調 (従来どおり。ユーロビートの最後のサビ、チップチューンの主題 A の 2 回目、
  ダンス系の最後のドロップ)
- ダンス系で最後のドロップが 16 小節なら 40% で、サビを元のキーで 1 回 (8 小節) → 7〜8 小節目を繋ぎにして予兆 (和音 + 2 小節の
  ライザー) → 9 小節目 (繰り返しのサビ) で転調。セクション名は `drop 2 (key +2 from bar 9: ...)`

転調するセクションの名前に、手法と予兆を書く (例: `sabi 2 (key +2: sus4-dominant; foreshadow: ii-V + hint + riser + kime)`)。

### 7.3 計測 (5 ジャンル × 40 シード、`cargo test --release modulation_is_foreshadowed -- --nocapture`)

転調する 114 曲。`compose::foreshadow_lead(&score)` は、転調の 8〜1 小節前のうち、新しいキーにしか無い音を含むコード、新しいキーの
V を根音にする旧キーの三和音でないコード、転調の小節で終わるライザーのどれかが最初に現れる小節を数える。

| 予兆の始まり (転調の何小節前) | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|
| 曲数 | 6 | 6 | 27 | 8 | 17 | 34 | 16 |

手法の回数: riser 74、hint 59、kime 40、ii-V 37、rising sus 37、dominant pedal 19。転調の位置: セクションの頭 96、サビの途中 18。
テストは、全ての転調で予兆が 2 小節以上前から始まること、和音の予兆が 3 種以上出ること、両方の置き場所が出ることを確かめる。

### 7.4 参照 URL

- M1 https://en.wikipedia.org/wiki/Modulation_(music)
- M2 https://scrapbox.io/dtmclub/「冬がはじまるよ」の浮遊感や転調感、またスケールの聴き取り方について
- M3 https://scrapbox.io/villagepump/転調パターン全網羅
- M4 https://allthetropes.org/wiki/Truck_Driver%27s_Gear_Change
- M5 https://ukulelemagazine.com/?p=27020
- M6 https://www.soundbridge.io/8-bar-edm-buildup
- 検索要約のみ: https://www.ragnet.co.jp/modulation-songs/8 、NPR (2022、キーチェンジの記事)、musicradar のビルドアップの記事、ujam

## 4. 譜面の記法の拡張 (`src/score.rs`)

- コードの品質に `(6)` (0 4 7 9)、`(m6)` (0 3 7 9)、`(7sus4)` (0 5 7 10) を追加
- 臨時記号は度数の後ろに `#` / `b` で書く (`7b`、`4#`)。旧表記の前置 `+` / `-` と前置の `#` / `b` (`b7`) も読めるが、書き出しは後置に揃う
- `follow: root` の 3 / 5 / 7 度は、コードの構成音を使う (以前はルートからスケールの音程で数えていた)。ダイアトニックの
  コードでは同じ音になるので、既存の譜面の音は変わらない。借用和音 (bVII の 5 度など) とセカンダリードミナント (III7 の 3 度) で
  ベースの 5 度・3 度がコードとぶつからなくなる

## 5. 既知の制限

- 彩りは素材に入れるので、セクションごとに違う彩りにはならない (同じサビは同じ和音)
- 解決先を見るのは次の小節の最初の和音だけ。2 小節先へ向かう II–V などは作らない
- 長調向けの借用はトランス / EDM ではほぼ出ない (短調が多いため)
- 耳での確認はしていない。sus2 の解決しない浮遊感や V+ の濁りの量は聴いて詰める余地がある
- 頂点の sus は、最高音が小節の前半で始まり 3 度・根音・5 度のときだけなので、サビ相当の 1〜2 割にしか入らない
