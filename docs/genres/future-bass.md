# Future Bass (`future-bass`) の作曲ルール

docs/new_genres.md N3.9 の案を出発点に、実装の値で直したもの (2026-12-15)。

- 実装: `crates/compose/src/compose/genre/future_bass.rs` (`seed_salt`: 23、別名 `futurebass`、系統 `Group::Bass`)
- テストと基準: `crates/compose/src/compose/tests/genre/future_bass.rs`、曲全体を描画するテストは `tests/render/genre/future_bass.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/future-bass.txt`
- 共通の部品 (このジャンルで作り、trap が借りる): `future_bass::half_time`・`hat_rolls` (`HAT_BASES`・`HAT_ROLLS`)・`chord_wobble` (7 章)

## 1. テンポ・拍子・キー

- 140〜152 BPM (中央 146、ハーフタイムで 70〜76 に聞こえる) [W8][E3]。melodicdubstep (136〜144)・psytrance・chiptune と重ねて繋がる。
  繋ぎのテンポの扱いは melodicdubstep と同じ (倍 / 半分には見ない)。
- スケール: 長調 0.5・短調 0.4・リディア 0.1。`LIMITS.minor_max` 0.6。明るさの設定: リディア・長調・ミクソリディア・ドリア・短調。
- 転調しない。

## 2. 曲構成

- `Family::Dance`、drop_break。ビルド 8 小節が主 (`build16` 0.1)、ダブルドロップ 0.25、落ちサビ 0.15、ドロップ直前の無音 (1〜2 拍) 0.6。
  フェイクドロップ (`fake`) は 0 (谷の FakeBuild からは出る)。谷はブレイク 8 / 16・グルーヴ 8・フェイクビルド。
- **ハーフタイムはドロップとヴァース (とブレイク・落ちサビ) の両方** (ユーザーの決定)。ビルドと、前後の曲と重ねるセットアップ・イントロ・
  アウトロは 4 つ打ちのまま (`half_time` が 4 つ打ちで組んだ編曲を差し替える。melodicdubstep と同じ形)。
- アウトロに他ジャンル用のハーフタイムの型は使わない (melodicdubstep と同じ表)。

## 3. コード進行

- 長調: IVmaj7–V–iii7–vi7 (王道)・Imaj7–V–vi7–IVmaj7・vi7–IVmaj7–I–V など 4 つ。短調: VI–VII–i7 (作例の 6–7–1 [E3])・i7–VI–III–VII・VI–iv7–i7–VII。
- 和音のトラックは 9 度入り (`[1 3 5 7 9]`)。短 9 度になる和音の区間は 4 和音 (`*7`) に差し替える (`deephouse::safe_ninths` を借りた)。
- 彩り: 借用の iv・bVI–bVII・副属和音・ドリアの IV。sus 0.4。キメ・頂点に 7 度・9 度 (`peak_tension` 1.0)。

## 4. ドラム

- キット `808` (ユーザーの決定。前は `bigroom`)。キックの尾は `rework` で減衰 0.8 倍 (`KICK_DECAY`。曲の中で 120 Hz 未満 -20 dB まで
  380〜540 ms、bigroom のときと同じくらい) に縮め、キックの音量を 0.55 → 0.5 に (尾が長く低域が多い)。サブベースのサイドチェイン 9 dB はそのまま。
  キック 1 拍目 (+ 3 拍目の裏 / 4 拍目の裏 / 2 拍目の裏の 3 種から曲ごと)、クラップは 3 拍目、
  裏のオープンハットは 4 拍目の裏だけ。ゴーストキック (サイドチェイン) もハーフタイム。
- ハット: ハーフタイムの区間は 8 分 (曲ごとに 8 分 / 2・4 拍目の裏に 16 分を足す型)、セクションの偶数番目の小節に 6 割でロール
  (16 分 3 連・32 分・3 連と 32 分の混合・16 分。展開直前の変化・キメ・セクションの最後の小節には置かない)。
- 変種の相性 (`drum_clash`): キック 2 とスネア 2・クラップ 2 とスネア 2 (bigroom のキットのときに peak が上がった組。808 でもそのまま残した)。

## 5. ベースライン

- サブ (`sub_bass`、ローパス 150 Hz、深いサイドチェイン、音量 0.22)。ドロップは和音と同じ打点で打ち直す (`fbb_<型>`、11 章)。
  ほかのセクションは長い音: `bass_dot4` (3+3+2)・`bass_tresillo`・`bass_dot8`・`bass_wob`。

## 6. メロディ / リード

- 主題は和音のトップノートのフック (`FB`): 8 分・付点 8 分の 3+3+2・16 分の食いの 1 小節の型、句末は長く。輪郭は上がる形を多め。
  4 小節ごとに対比と句末を入れる (フックの反復だけだとリズムの種類が 4 になり `melody_quality` に落ちた)。
- リードは 3 声 (3 度・6 度下のハモリ)。頭で音程を 1.5 半音下からしゃくる (env2 → pitch。ピッチの上がるフレーズ)。
- ビルドは主旋律の断片を詰める (`build_lead`)。声ネタ (フォルマント) は作らない (ユーザーの決定)。

## 7. 音色・編成

- **うねるスーパーソーの和音** (`chords`、ドロップの主役): `Supersaw` のユニゾン 7・detune 0.18・spread 0.85、頭で 0.7 半音下からしゃくる。
  **ステップ型 LFO → 音量** で膨らませる (型は曲ごとに `chord_wobble` (乱数 `step:chords`) から: 4 分ごと / 3+3+2 / 3+3+3+3+4 の
  スウェル (区切りの頭で沈んで戻る、移り 0.5)。2026-12-16 に 8 分・16 分・3 連のゲートをやめた。11 章)。深さは `mods.<i>.depth` のオートメーション: ドロップ 0.9、ビルドは 0 → 0.6、ほかは 0 (刻まない)。
  サイドチェイン 9 dB、ホール 0.24、`Width` 1.8。`sound/step.rs` (カットオフ・レゾナンス) は使わず、音量版を自分のファイルに置いた。
- 和音の型 (ヴァース・ビルドなど): 2 分 + 2 分 / 3+3+2 / 2 拍目の裏の押し (`fb_hold`・`fb_332`・`fb_push` と `*7`)。
  **ドロップは打ち直しの型の表 `CHOPS`** (11 章。`fb_c<型>`・`fb_c<型>7`、サブは `fbb_<型>`)。
- リード: `trance_lead` / `fm_bell` (曲ごと)。アルペジオ: 頭で音程が上がるプラック (ドロップの頭から)。lead2 は `trance_pluck` (固定)。
- 鍵盤 `fm_epiano` / `deep_keys`、ロングトーン `glass_pad` / `string_pad`、高域のパッド `air_pad` / `glass_pad`、パッド `warm_pad` (どれも専用の乱数で曲ごと)。
- crates/core のプリセットは足していない。WASM も触っていない。キット `808` は後から足した (4 章)。

## 8. 単調さ回避

曲ごと: 和音のうねりの型 (3)・ドロップの打ち直しの型 (セクションごと、6 × 終わり 3 × 2/4 小節)・和音のカットオフ・リード (2)・鍵盤 (2)・ロングトーン (2)・高域のパッド (2)・キックの型 (3)・ハットの基本 (2)・
ロールの位置と種類・和音の型・ベースの型・スケール (3)・構成。

## 9. 検証と実測

### 9.1 検査

- 作曲だけ: `IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render`。
  描画: `IBGM_GENRES=future-bass ... tests::render`。
- `future_bass_shape` (20 曲): 140〜152 BPM、2:00〜5:00、和音が Supersaw、ドロップ・ヴァースに 4 つ打ちのキックが無く、ビルド・セットアップ・
  イントロは 4 つ打ち、ドロップ (フェイクを除く) に和音がありパッドが無い、うねりの深さがドロップ 0.5 以上・ヴァース 0、ハットのロールがある、同じ seed で同じ譜面。
- `future_bass_character` (30 曲、同じ seed の melodicdubstep と比べる): 9.3 の決め手。
- `future_bass_loudness` (seed 1〜12 と 42・20261210)。
- 基準 `LIMITS`: `minor_max` 0.6。キックは見ない。

### 9.2 共通の検査で直したこと (どれも例外を足さずにジャンルの値で)

| 落ちた検査 | 原因 | 直し方 |
|---|---|---|
| `melody_quality` (ドロップより密なビルド) | ビルドの 16 分のアルペジオ + ロール + 4 つ打ちが、ハーフタイムのドロップより発音数が多い | ビルドのアルペジオをやめ、ドロップに頭から |
| `melody_quality` (最頻リズム 0.60・リズム 4 種) | フックの反復だけの forms | 4 小節ごとに対比・句末、変異 0.55 |
| `build_roll` | 主旋律の後のビルドにロールが無い | `build_lead` |
| `drum_grooves_keep_type` (刻みの組 3 通り) | ハーフタイムでハットが 1 種 | ハットの基本を 2 種 |
| `drum_var_combos` | big room のキットの変種の組で peak | `drum_clash` |
| `melody_parts_per_genre` (lead2 −39 dB) | 小さすぎ | 0.11 → 0.27 |
| `stereo_width_and_mono` (S/M −10.5 dB ちょうど) | 主役の和音が中央寄り | 和音の spread・Width・ホール、リードのホール、サブを控えめ |
| `registry_groups` | Bass の系統の一覧 | 一覧に `future-bass` を足した (genre.rs の mod tests) |

### 9.3 計測 (2026-12-15、Apple M4、main 922a91f + この枝)

**区別** (`genre_character_report`、`CHARACTER_SEEDS=30`)。比 = 相手との一致 / future-bass 内の一致 (○ は 0.8 未満):

| 次元 | future-bass 内 % | melodicdubstep と % (比) | future-house と % (比) | bigroom と % (比) |
|---|---:|---:|---:|---:|
| 主題のリズムの型の素材 (共有数) | 9 | 1 (0.11) ○ | 0 (0.00) ○ | 0 (0.00) ○ |
| 主題のリズム (1 小節) | 1 | 0 (0.00) ○ | 1 (1.00) | 0 (0.00) ○ |
| 主題の反復の構造 | 55 | 22 (0.40) ○ | 0 (0.00) ○ | 2 (0.04) ○ |
| 主題の頭 2 拍のリズム | 9 | 2 (0.22) ○ | 8 (0.89) | 2 (0.22) ○ |
| 山と谷の交替 | 25 | 15 (0.60) ○ | 22 (0.88) | 17 (0.68) ○ |
| 編成の重なり: drop | 89 | 56 (0.63) ○ | 68 (0.76) ○ | 65 (0.73) ○ |
| 編成の重なり: break | 100 | 66 (0.66) ○ | 60 (0.60) ○ | 65 (0.65) ○ |
| フレーズ末の向き | 28 | 27 (0.96) | 13 (0.46) ○ | 13 (0.46) ○ |
| 主題の輪郭の上下 | 3 | 3 (1.00) | 2 (0.67) ○ | 3 (1.00) |
| 編成の重なり: verse | 94 | 77 (0.82) | 85 (0.90) | 82 (0.87) |
| 主題の開始 | 34 | 41 (1.21) | 31 (0.91) | 40 (1.18) |

いちばん近い melodicdubstep と 0.8 倍未満の次元は 7 つ (基準は 3 つ以上)。

**決め手** (`future_bass_character`、30 曲、同じ seed の melodicdubstep):

| | future-bass | melodicdubstep |
|---|---:|---:|
| 長調系の曲 | **0.57** | 0.20 |
| ドロップの和音の 1 発の声部 | **4.77** | 4.00 |
| ドロップで和音が鳴っている拍 | **0.99** | 0.49 |
| 和音のトラックのうねりの深さ (32 分より細かい窓の音量の、1 拍の移動平均からの揺れの RMS) | **4.20 dB** | 1.18 dB |
| 和音の単体の重心 | 731 Hz | 599 Hz |

**音色の偏り** (`preset_census`、50 曲): lead 50 %・vox 50 %・pad 46 %・arp 42 %・keys 60 %・pad2 62 % (2 候補の 50 曲の揺れ)・perc 70 % (キットの部品)。
固定は bass (`sub_bass`。低域の役)・chords (`supersaw`。ジャンルの決め手)・lead2 (`trance_pluck`。最後のドロップの薄い重ね)。

**音量** (`future_bass_loudness`): RMS −15.77〜−14.52 dBFS、peak −1.00 dBFS、モノラル化 −0.31〜−0.80 dB、ばらつき 1.25 dB。`master_volume` 1.2。

**繋ぎ**: `mix` で future-bass (seed 1) → melodicdubstep (seed 1)・その逆 (`--transition long_mix --excerpt 8`): NaN 0・拍ずれ 0.00 ms・
最長無音 0 (141.9 BPM に歩み寄り、伸縮 ±2.9 %)。`play --device null --stop-after 3 --genre future-bass,melodicdubstep`: 4 曲 (melodicdubstep 2・
future-bass 2) で underrun 0・xrun 0。

**キット 808 にした前後** (seed 1〜12、`generate` → 描画。キックの単体は曲のキックのトラック (音量・減衰込み) で 1 発):

| | 前 (`bigroom`) | 後 (`808`) |
|---|---|---|
| RMS (dBFS) | −15.77〜−14.52 (平均 −15.12) | −15.72〜−14.61 (平均 −15.11) |
| peak / モノラル化 | −1.00 / −0.31〜−0.70 dB | −1.00 / −0.30〜−0.73 dB |
| 曲全体の 120 Hz 以下の割合 (dB) | −4.03〜−2.17 (平均 −2.91) | −3.23〜−1.67 (平均 −2.43) |
| キック単体の重心 (Hz) | 77〜82 | 69〜75 |
| キック単体の 2〜8 kHz (dB) | −26.6〜−22.5 | −50.3〜−44.7 |
| キック単体の -20 dB まで (ms) | 465〜520 | 380〜540 |
| キック単体の RMS (dBFS) | −28.7〜−28.2 | −28.6〜−27.3 |

### 9.4 残り (次に直すなら)

- 主題の開始・ヴァースの編成は melodicdubstep と同程度 (どちらもハーフタイムのヴァースにパッドと和音)。
- perc の偏り (リム 2 つの表) は直していない。

### 9.5 聴きどころ

- seed 1 (E♭ 長調、146 BPM): 17 小節のドロップ (うねるスーパーソーの和音 + ハーフタイム + ハットのロール)、33 小節のハーフタイムのヴァース、
  49 小節のビルド (4 つ打ち、和音の刻みが深くなる) → 2 拍の無音 → 57 小節のドロップ。
- seed 2 (F 短調): 41・73・105・121 小節のドロップ (105 → 121 はダブルドロップ)。
- seed 5 (B♭ 短調): 57 → 73 小節のダブルドロップ。
- キット 808: seed 1 の 17 小節のドロップ (ハーフタイムのクラップ + ハットのロール、キックの尾とサブの重なり)、seed 7 (キックの尾が最長 540 ms)。

## 11. 本場との照合 (2026-12-16)

ユーザーの指摘「future bass を特徴づける付点のリズムがほぼない」を受け、**調べる → いまの出力を数える → 差を直す** の順で見直した。

### 11.1 調査の要点

制作の解説 (チュートリアル・制作の解説記事・サンプルパックの解説) を集めた。文章で読めたものだけ (動画・画像の中の譜例は読めていない)。

**複数の出典で一致した点**

| 項目 | 内容 | 出典 |
|---|---|---|
| テンポ | 130〜175 BPM (多くは 140〜160)、ハーフタイムで 70〜85 に感じる | [S1][S2][S3][S4][S5] |
| ドラム | ハーフタイム: キック 1 拍目・スネア (クラップ重ね) 3 拍目。ハットは 8 分に 16 分・32 分のロール | [S2][S3][S6][S7][S8] |
| ドロップの和音 | 伸ばしっぱなしにせず **リズムに刻む** ("chop")。8 分・16 分の打点で長さを変え、ドラムに対してシンコペーション。ビルドでは長く、ドロップで刻む | [S4][S5][S7][S9] |
| 和音の打点とほかのパート | キック・スネアを和音のリズムに合わせる / キックは和音のリズムを助ける所にだけ足す / ベースは和音の打点に合わせる | [S7][S8] |
| ボイシング | 7 度・9 度 (add9・sus2 も)、2〜4 オクターブに広げる (ルートは低く、上に 3・5・7・9)。上の音を 1 本の線として聴く | [S2][S4][S8][S10][S11] |
| うねり | LFO (またはオートメーション) で音量かフィルタを動かす "wobble"、サイドチェインの "pump"。LFO を 1/4・1/8 に同期 | [S1][S2][S5][S9][S10] |
| ピッチ | 発音の頭で音程を上げるエンベロープ / 和音ごとのベンド | [S5][S7][S10] |
| ベース | サイン寄りのサブ + 上の層。和音のルートを追う | [S2][S3][S7][S8] |
| 構成 | イントロ 8〜16 → ビルド 8 → ドロップ 16 → ブレイク → ドロップ 16。ドロップ直前にドラムを抜く・無音 | [S2][S3][S7] |

**1 つの出典だけの点**

- 和音は短い打点、ベースは長い音 [S9]。ベースは和音のルートを 8 分で [S2] (と矛盾)。サブは全音符・2 分音符 [S3]。
- 刻みのエンベロープ: アタック 0〜10 ms・サステイン 0・リリース 0.8〜1.5 s [S3]。
- スネアの位置を空けて和音を刻む [S10]。LFO の速さを時々変えて単調にしない [S12]。異なる同期の速さの LFO をマクロで切り替える (カットオフ) [S13]。
- kawaii future bass: 明るい音色・チップチューン・Jersey club の要素・ハットを多用 [S1]。Jersey club にはトレシージョ (3+3+2) が出る [S14]。

**未確認 (文章で確かめられなかった点)**

- **付点 8 分・付点 4 分の型そのもの** (3+3+2・3+3+3+3+4 などの譜例)。読んだ解説は「シンコペーションで刻む」まで。具体の型は動画・MIDI の中で、
  文章には無かった。今回の型の表はユーザーの聴取 (付点が特徴) + 一致した点 (8 分・16 分の打点のシンコペーション、和音とベース・キックを同じ
  打点に) + トレシージョの族 (kawaii が借りる Jersey club [S1][S14]) から組んだ **推定**。
- 3 連の LFO の切り替え・ボーカルチョップの具体の置き方・trap / melodic dubstep との数で示した違い。

**近いジャンルとの違い** (出典は概観の記事 [S1][S15] と、このリポジトリの実装・計測):

| | future bass | trap | melodic dubstep |
|---|---|---|---|
| テンポ | 140〜152 (ハーフタイム) | 140〜150 (ハーフタイム) | 136〜144 (ハーフタイム) |
| 主役 | 和音 (スーパーソー、7・9 度、うねり) | 808 とドラム | 重いベース + 大きなスーパーソー |
| ドロップの和音 | 付点で打ち直し続ける (1 小節に 4〜6 打) | 疎らなスタブ (1 小節に 2 打) | 2 拍ごとの和音 |
| 音色の印象 | 明るく、とげの少ない [S1] | 808・ロールが中心 | 陶酔・トランス寄りの和声 |

### 11.2 いまの出力を数えた (seed 1〜30、ドロップ)

`future_bass_drop_rhythm` (`--nocapture`) の値。「打点」は和音の発音と、ステップ型 LFO → 音量のゲート (移りが速い型で深さ 0.5 以上) を
合わせた聞こえる打点。16 分の格子。

| | 本場 (11.1) | 前 | 後 | trap | melodic-dubstep |
|---|---|---:|---:|---:|---:|
| 打点の間隔のうち付点 (3・6 の 16 分) | 多い (ユーザーの聴取) | 0.27 | **0.61** | 0.51 | 0.03 |
| 1 小節あたりの付点の間隔 | — | 1.04 | **2.49** | 0.99 | 0.06 |
| 8 分の格子だけの小節 | シンコペーション | 0.85 | **0.24** | 0.73 | 0.79 |
| 1 小節の型の種類 (最多の割合) | — | 8 (0.25) | 9 (0.13) | 3 (0.49) | 8 (0.37) |
| 最多の型 | — | `x.....x.x.......` (2 分 + 8 分のゲート由来) | `x.....x.....x...` (6+6+4) | `x.....x.........` | `....x.......x...` |
| 鳴っている塊の長さ (16 分) | 長さを変える | 3.29 | 3.87 | 2.27 | 3.82 |
| ベースの打点のうち和音と同じ | 和音の打点に合わせる | 0.47 | **1.00** | 0.38 | 0.33 |
| うねり (LFO) | 1/4・1/8 のうねり・pump | 8 分 / 16 分 / 3 連のゲート・4 分・3+3+2 | 4 分 / 3+3+2 / 3+3+3+3+4 のスウェル | — | — |
| ドラム | キック 1・スネア 3・ハットのロール | 同じ (キック 1 + 3 拍目の裏 / 4 拍目の裏 / 2 拍目の裏) | 変えていない | | |

前の主な外れ (大きい順):
1. **ドロップの和音が 2 分の伸ばし + ステップ型 LFO のゲートで刻まれ、打点の 85 % の小節が 8 分の格子だけ** (8 分・16 分・3 連の
   ゲートは表拍の等間隔)。付点は `fb_332` と 3+3+2 のうねりの曲だけで、1 小節あたりの付点は trap と同じ (記録の「基準ちょうど」の正体)。
2. ベースが和音と別のリズム (打点の一致 0.47)。
3. 型が曲ごとに 1 つで、セクションで変わらない。

### 11.3 直した点

- **ドロップの打ち直しの型の表 `CHOPS`** (1 小節、`x` 打つ・`-` 伸ばす): `332` (3+3+2 ×2)・`33334`・`664` (付点 4 分)・`33244`・`33433` (3 拍目の
  頭 = スネアを避ける)・`43324`、句の終わり `TURNS`: `t33`・`t6`・`t332` (付点で入って伸ばす)。セクションごとに主の型と終わりの型を引き
  (乱数 `<rng_name>-chop<小節>`)、2 小節 (主・終わり) か 4 小節 (主 ×3・終わり) で繰り返す。1 小節に和音が 2 つある小節は 3 拍目の頭で
  打つ `332` にする (和声が遅れない)。和音は小節の中で切らずに打ち直す (既存の「ドロップで和音が鳴っている拍 ≥ melodic-dubstep の 2 倍」
  を保つため。打点は頭のピッチのしゃくり・サイドチェイン・スウェルで聞こえる)。
- **サブベースはドロップで和音と同じ打点** (4 つ打ちの編曲が置いた型・フィルを外して置き直す)。
- **ステップ型 LFO → 音量をスウェルに**: 8 分・16 分・3 連のゲートは付点の位置の打点を消すのでやめ、4 分 / 3+3+2 / 3+3+3+3+4 の区切りの頭で
  沈んで戻る型 (移り 0.5) に。うねりの深さの指標は 3.87 dB (基準 melodic-dubstep 1.18 の 3 倍 = 3.54 以上)。
- テスト `future_bass_drop_rhythm`: 付点の間隔 ≥ 0.5、8 分の格子だけの小節 ≤ 0.35、型 ≥ 6 種・最多 ≤ 0.3、ベースの一致 ≥ 0.9、
  1 小節の付点が trap の 1.5 倍以上・melodic-dubstep の 5 倍以上。

### 11.4 直さなかった点と理由

- **和音の間の休符 ("chop" の隙間)**: 既存の基準「ドロップで和音が鳴っている拍が melodic-dubstep の 2 倍以上 (0.98 以上)」に掛かる
  (1 小節に 16 分 1 つの休符で 0.94)。基準は緩めず、打ち直しで刻んだ。隙間を入れるなら基準の見直しが要る (統括の判断)。
- **3 連・16 分の LFO の切り替え**: ステップ型 LFO の型はトラックに 1 つ (セクションで変えられない)。ゲートは付点の打点を消すので外した。
- **キックを和音の打点に寄せる**: ハーフタイムのキックの型 (`half_time` の候補) は曲ごとのまま。`fb_kick` (1 + 2 拍目の裏) は付点の打点と
  重なるが、型を和音に合わせて選ぶのはしていない。
- ボーカルチョップ (ユーザーの決定で作らない)、kawaii の音色、エンベロープ (サステイン 0) は変えていない。

### 11.5 聴きどころ

- seed 1 (146 BPM): 17 小節のドロップ = `33244` (3+3+2+4+4) と句の終わり `t33`、57 小節のドロップ = `43324` (2 拍目から付点で食う)。
- seed 2: 41 小節 = `33433` (3 拍目の頭を避ける) + `t6`、73 小節 = `664` (付点 4 分)、105 → 121 小節のダブルドロップ = `43324`。
  サブが同じ打点で動くのは 41 小節が分かりやすい。



- [W8] docs/new_genres.md N10 の W8 (Wikipedia「Future bass」)。BPM、カットオフ・音量の LFO のうねり、上昇のライザー。
- [E3] docs/new_genres.md N10 の E3 (EDMProd「How to make future bass」)。146 BPM の作例、6–7–1、ハーフタイム、強いサイドチェイン、ドロップ直前の無音。

11 章の出典 (2026-12-16 に読んだ):
- [S1] Future Audio Workshop「Genre DNA: Future Bass」 https://futureaudioworkshop.com/?p=1763 / Wikipedia「Future bass」 https://en.wikipedia.org/wiki/Future_bass
- [S2] Sean Kim「Future bass synth design & arrangement tutorial」 https://blog.imseankim.com/future-bass-synth-design-arrangement-tutorial/
- [S3] Music Production Wiki「How to make future bass」 https://musicproductionwiki.com/articles/how-to-make-future-bass
- [S4] Music Production Wiki「How to recreate future bass chords」 https://musicproductionwiki.com/articles/how-to-recreate-future-bass-chords
- [S5] Tunary「How to make future bass」 https://tunaryinstruments.com/guides/how-to-make-future-bass/
- [S6] EDMProd「How to make future bass like Flume」 https://www.edmprod.com/how-to-make-future-bass/
- [S7] Loopmasters (Tim Cant)「How to make a future bass drop」 https://www.loopmasters.com/articles/4372-How-To-Make-A-Future-Bass-Drop-A-Future-Bass-Production-Tutorial
- [S8] Highlife Samples「Build a future bass drop with samples and MIDI」 https://www.highlifesamples.com/build-future-bass-drop-samples-midi/
- [S9] Feel Your Sound「Future bass tutorial」 https://feelyoursound.com/articles/future-bass-tutorial/
- [S10] Unison「How to make future bass」 https://unison.audio/how-to-make-future-bass/
- [S11] Native Instruments「How to make future bass」 (検索の抜粋のみ。本文は 404) https://blog.native-instruments.com/how-to-make-future-bass
- [S12] Sleepfreaks「Xfer LFO Tool」 (検索の抜粋のみ) https://sleepfreaks-dtm.com/en/softsynth/xfer-lfo-tool
- [S13] SoundBridge「Make future bass chords from scratch」 https://soundbridge.io/en/make-future-bass-chords-from-scratch
- [S14] Splice「How to make drum patterns for different genres」 (Jersey club のトレシージョ、検索の抜粋) https://splice.com/blog/drum-patterns-different-genres/
- [S15] Rolling Stone「Future bass: get familiar with EDM's sound of 2017」 (検索の抜粋のみ) https://www.rollingstone.com/music/features/future-bass-get-familiar-with-edms-sound-of-2017-w466963
