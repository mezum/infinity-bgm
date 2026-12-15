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

- キット `bigroom` (硬いキック・厚いクラップ)。キック 1 拍目 (+ 3 拍目の裏 / 4 拍目の裏 / 2 拍目の裏の 3 種から曲ごと)、クラップは 3 拍目、
  裏のオープンハットは 4 拍目の裏だけ。ゴーストキック (サイドチェイン) もハーフタイム。
- ハット: ハーフタイムの区間は 8 分 (曲ごとに 8 分 / 2・4 拍目の裏に 16 分を足す型)、セクションの偶数番目の小節に 6 割でロール
  (16 分 3 連・32 分・3 連と 32 分の混合・16 分。展開直前の変化・キメ・セクションの最後の小節には置かない)。
- 変種の相性 (`drum_clash`): キック 2 とスネア 2・クラップ 2 とスネア 2 (big room と同じキットで peak が上がる組)。

## 5. ベースライン

- サブ (`sub_bass`、ローパス 150 Hz、深いサイドチェイン、音量 0.22)。型は和音と同じ長い音: `bass_dot4` (3+3+2)・`bass_tresillo`・`bass_dot8`・`bass_wob`。

## 6. メロディ / リード

- 主題は和音のトップノートのフック (`FB`): 8 分・付点 8 分の 3+3+2・16 分の食いの 1 小節の型、句末は長く。輪郭は上がる形を多め。
  4 小節ごとに対比と句末を入れる (フックの反復だけだとリズムの種類が 4 になり `melody_quality` に落ちた)。
- リードは 3 声 (3 度・6 度下のハモリ)。頭で音程を 1.5 半音下からしゃくる (env2 → pitch。ピッチの上がるフレーズ)。
- ビルドは主旋律の断片を詰める (`build_lead`)。声ネタ (フォルマント) は作らない (ユーザーの決定)。

## 7. 音色・編成

- **うねるスーパーソーの和音** (`chords`、ドロップの主役): `Supersaw` のユニゾン 7・detune 0.18・spread 0.85、頭で 0.7 半音下からしゃくる。
  **ステップ型 LFO → 音量** で刻む (型は曲ごとに `chord_wobble` (乱数 `step:chords`) から: 8 分の刻み / 16 分の刻み / 8 分 3 連の刻み /
  4 分のうねり / 3+3+2)。深さは `mods.<i>.depth` のオートメーション: ドロップ 0.9、ビルドは 0 → 0.6、ほかは 0 (刻まない)。
  サイドチェイン 9 dB、ホール 0.24、`Width` 1.8。`sound/step.rs` (カットオフ・レゾナンス) は使わず、音量版を自分のファイルに置いた。
- 和音の型: 2 分 + 2 分 (LFO が刻む) / 3+3+2 / 2 拍目の裏の押し (`fb_hold`・`fb_332`・`fb_push` と `*7`)。
- リード: `trance_lead` / `fm_bell` (曲ごと)。アルペジオ: 頭で音程が上がるプラック (ドロップの頭から)。lead2 は `trance_pluck` (固定)。
- 鍵盤 `fm_epiano` / `deep_keys`、ロングトーン `glass_pad` / `string_pad`、高域のパッド `air_pad` / `glass_pad`、パッド `warm_pad` (どれも専用の乱数で曲ごと)。
- crates/core のプリセット・キットは足していない。WASM も触っていない。

## 8. 単調さ回避

曲ごと: 和音のうねりの型 (5)・和音のカットオフ・リード (2)・鍵盤 (2)・ロングトーン (2)・高域のパッド (2)・キックの型 (3)・ハットの基本 (2)・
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

### 9.4 残り (次に直すなら)

- 主題の開始・ヴァースの編成は melodicdubstep と同程度 (どちらもハーフタイムのヴァースにパッドと和音)。
- perc の偏り (リム 2 つの表) は直していない。

### 9.5 聴きどころ

- seed 1 (E♭ 長調、146 BPM): 17 小節のドロップ (うねるスーパーソーの和音 + ハーフタイム + ハットのロール)、33 小節のハーフタイムのヴァース、
  49 小節のビルド (4 つ打ち、和音の刻みが深くなる) → 2 拍の無音 → 57 小節のドロップ。
- seed 2 (F 短調): 41・73・105・121 小節のドロップ (105 → 121 はダブルドロップ)。
- seed 5 (B♭ 短調): 57 → 73 小節のダブルドロップ。

## 10. 出典

- [W8] docs/new_genres.md N10 の W8 (Wikipedia「Future bass」)。BPM、カットオフ・音量の LFO のうねり、上昇のライザー。
- [E3] docs/new_genres.md N10 の E3 (EDMProd「How to make future bass」)。146 BPM の作例、6–7–1、ハーフタイム、強いサイドチェイン、ドロップ直前の無音。
