# Electro House (`electro-house`) の作曲ルール

docs/new_genres.md N3.1 の案を出発点に、実装の値で直したもの (2026-12-15)。

- 実装: `crates/compose/src/compose/genre/electro_house.rs` (`seed_salt`: 15、別名 `electrohouse`、系統 `Group::Bass`)
- テストと基準: `crates/compose/src/compose/tests/genre/electro_house.rs`、曲全体を描画するテストは `tests/render/genre/electro_house.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/electro-house.txt`
- 音色: `crates/core/src/synth.rs` のプリセット `dirty_mid_bass` (このジャンルで足した共通の部品)

## 1. テンポ・拍子・キー

- 126〜130 BPM (中央 128)。出典の範囲は 125〜135 [W1]。bigroom (126〜132)・peaktime (124〜132)・pianohouse / proghouse (〜128) と重ねて繋がる。
- スケール: 短調 0.55・フリギア 0.2・ドリア 0.15・ミクソリディア 0.1。短調系が 9 割なので、暗いジャンルの例外 (peaktime と同じ) で
  `LIMITS.minor_max` 0.95。
- 明るさの設定: リディア・長調・ミクソリディア・ドリア・短調・フリギア (とても明るいで長調だけにすると「明るい」と分かれないので、
  big room と同じくリディアを残した)。
- 転調しない (`Lift::Never`・一時転調 0)。

## 2. 曲構成

- `Family::Dance`、構成の型 drop_break。構成・ビルド・変わり目は big room を土台にした。
- ビルド 16 小節が 6 割 (長いビルド)、フェイクのドロップ 0.05、ダブルドロップ 0.35、ドロップ直前の無音 0.6。
- 谷はブレイク 8 が主 (Br8 0.45・Groove8 0.3・Br16 0.15・FakeBuild 0.1)。イントロはドラムから積む型が多い。
- 山のブロック (`climax_block`) ではシェイカーの 16 分を足す (`climax_shaker`)。

## 3. コード進行

- 短調: i–VI–VII–i、i–i–VI–VII、i–iv–VI–VII、i の停滞。ドロップは和音の停滞 (`hook_shapes` は slow・loop)。
- フリギア: **1→♭2 (II)** の往復 (`1 | 2 | 1 | 2` など)。エレクトロハウスの不穏な半音上の動きは、和音の動きとしてここで出す。
- 長調 (明るさの設定のとき) は big room と同じ素材。ビルドの型から subdominant hold を外した (リディアの IV が減三和音になる)。
- 借用和音は `hook_colors` 0.35 (iv・bVI–bVII)。

## 4. ドラム

- キット `house` (パンチのある短いキック、音程は −1〜+1 半音から)、2・4 拍のクラップ、16 分 / 8 分のハット、裏のオープンハット。
  スウィング無し。ゴーストキック (サイドチェイン) あり。
- パーカッション: 低いタム・高低 2 つのリム、`perc_tribal`。

## 5. ベースライン

- 低域は `bass` のトラック (サブ: `sub_bass` をローパス 180 Hz、深いサイドチェイン、音量 0.27 と控えめ)。型は `bass_electro` (ルートとオクターブの 16 分の
  シンコペーション) が半分、`bass_dot8`・`bass_off16`。
- ドロップの主役のミッドベースは主旋律のトラック (6 章)。

## 6. メロディ / リード

- **主題はベースのリフ** を主旋律のトラック `lead` に置き、音色をダーティなミッドベースにする (N6 問 2 の「リフとして置く」)。
- リズムは 16 分のシンコペーション (3+3+2・裏の 16 分) の 1 小節の型 (`ELECTRO`)。音数 3〜6、音域は狭く (−2〜+5 度)、同音とオクターブを
  混ぜ、跳躍の後は順次で戻る。反復は 1 小節の型を同じ音のまま返す (Same / Hook)。
- ドロップのハモリ (`lead_harm`) は 4 度・5 度下を先に (パワーコード風)。ミッドベースは 2 声。
- ブレイクの短いフック (keys) は明るいプラック (`bigroom_pluck` を長めの減衰で)。

## 7. 音色・編成

- **`dirty_mid_bass` (新規、crates/core)**: saw × 3 (デチューン 0.12) + 1 オクターブ下の矩形 (0.8)、レゾナンス 0.5 のローパス 700 Hz を
  フィルタエンベロープ (+2.5 oct、180 ms) で弾き、16 分の LFO で開閉 (「しゃべる」ワウ)。モノ・短いグライド・sub 0。
  主旋律の音域 (E4 前後) で鳴らしても、下の矩形で胴が中低域に寄る。歪ませる前提で素の音は丸め。future house のメタリック版の隣に置く想定。
- ミッドベースのチェーン: EQ (hp 80、1 kHz +2) → `drive` (曲ごとに 1.5〜2.5、mix 0.5) → `hardclip` (drive 1.2・ceiling 0.8。2 声のハモリを強く潰すと濁って耳に痛いので控えめ) →
  EQ (lp 6 kHz、2.5 kHz +2) → サイドチェイン (8 dB) → 3/16 のディレイ (薄く)。曲ごとにカットオフ 600〜1000 Hz・LFO の周期 (16 分 2 / 8 分 1)。
- **`drive` の形は足さなかった**: tanh の `drive` の後に `hardclip` を重ねる今のエフェクトの組み合わせで、潰れた歪み (奇数次 + 頭の平ら) が
  作れたため。音源の WASM は変えていない。
- ステップ型 LFO は使っていない (別の作業。フィルタの LFO の 8 分 / 16 分で代わりにした)。
- 上物: スタブ (`stab` か `bigroom_pluck` の短い和音を曲ごとに、ジャンルの型 `eh_stab` = 2 拍目の裏と 4 拍目 / `eh_stab332` = 3+3+2 の 3 発)、ドロップはパッドを外して
  スタブだけを薄く。パッドは `dark_pad`、ビルドのロングトーンは `sweep_pad` か `glass_pad`、
  鍵盤は `bigroom_pluck` か `pluck` (候補は専用の乱数 `preset:electro-house`)、オクターブ上の重ねは細い supersaw。
- 広がり: ミッドベースは中央 (パン 0) のまま、ユニゾンの spread 1.0 と薄いホール (mix 0.2) で横を作り、中央の低域 (サブ) を控えめにする (曲全体の S/M の下限 −10.5 dB を
  ミッドベースが大きいので割った)。スタブ・鍵盤・ロングトーン・重ねは `width` 1.4〜1.5、パッドは 1.8 (はじめ 1.7。アウトロの最後の小節まで拍を続けるようにしたとき (docs/endings.md 4.1) seed 2 の S/M が -10.47 → -10.50 dB で下限を割ったので 1.8 にして -10.47 に戻した)。
- バッキング (`backing`): ヴァースは元のまま 0.4・stab332 0.35・off8 0.25、ドロップは元のまま 0.5・dot8 0.25・charleston 0.25 (どれもブロック)、
  食い 0.15。

## 8. 単調さ回避

- 曲ごと: ミッドベースのカットオフ・LFO の周期・歪みの量、スタブのカットオフ、スタブ・鍵盤・ロングトーンの音色 (2 つずつ)、和音の型 (`eh_stab` / `eh_stab332`)、ベースの型、
  バッキングの型、スケール (4 つ)、構成。

## 9. 検証と実測

### 9.1 検査

- 作曲だけ: `IBGM_TEST_JOBS=2 cargo test --release -p ibgm-compose -- --test-threads=2 --skip tests::render` (共通の検査すべてと
  `electro_house_shape`)。描画: `IBGM_GENRES=electro-house ... tests::render` (`electro_house_loudness` と共通の描画の検査)。
- `electro_house_shape` (20 曲): 126〜130 BPM、2:00〜5:00、主旋律のトラックが `dirty_mid_bass` + `drive` + `hardclip`、ドロップにパッドが無い、
  ミッドベースの単体の重心が 300 Hz〜2 kHz。
- `electro_house_loudness` (seed 1〜12 と 42・20261210): RMS −17〜−14 dBFS、peak −1.3 dBFS 以上、モノラル化 −1.5 dB 以内、ばらつき 2 dB 以内。
- 基準 `LIMITS`: `minor_max` 0.95 (短調系 9 割の設計 + 余裕。peaktime と同じ例外)。キックは見ない (キット house のまま)。

### 9.2 共通の検査で直したこと (どれも例外を足さずにジャンルの値で)

| 落ちた検査 | 原因 | 直し方 |
|---|---|---|
| 明るさの設定 (`mood_levels_keep_limits`) | 長調の表の 7 (減三和音)・リディアの IV (subdominant hold) | 長調の素材を big room と同じに、ビルドから subdominant hold を外す、明るさの設定にリディアを残す |
| `melody_quality` (同音・跳躍後の反行・弱起) | 最初のリフが同音 4 割・オクターブ跳躍が多く、弱起が無い | `p_repeat` 0.2・Repeat 0.3・`p_oct` 0.15・`step` 0.55、弱起 0.6 / 途中 0.3 |
| `last_drop_full_harmony` | 16 分の短い音ばかりで 8 分以上の音が句末だけ → 途中のドロップも「ほぼ全部和音」に数えられた | リフの型を 8 分の音 (`x-`) 主体に |
| `lead_harmony` (全体の 78%) | モノのミッドベースではハモリが付かない | 2 声 + `lead_harm` (4 度・5 度下を先に) |
| `harmony_variety_and_clashes` (彩り 3 種) | 借用和音を入れていなかった | `hook_colors` 0.4、彩りの候補 4 つ、sus 0.45 |
| `build_progressions` (1 つの型が 3 割) | hold・tonic pedal に偏った | big room の表に近い 7 種 |
| `climax_alignment` | 山のブロックが厚くならない (pad2 が無い) | `climax_shaker` (16 分のシェイカー) |
| `orch_fill_places` | 対象外のジャンルに orch | `rave_orch` を使わない |
| `melody_parts_per_genre` | 鍵盤・重ねが小さい | 音量と減衰 |
| `lead_stands_out` | ヴァースの予告 (keys) の 1k–5k が −5.7 dB | 鍵盤の EQ (2.5 kHz +2.5) |
| `stereo_width_and_mono` (S/M −12.9 dB) | 大きいミッドベースが中央 | 9 章の 7 の広がり |

### 9.3 計測 (2026-12-15、Apple M4、main 5c5013a + この枝)

**区別** (`genre_character_report`、`CHARACTER_SEEDS=40`): いちばん近い既存ジャンルは bigroom (構成・テンポ・系統)。
「electro-house 内の一致率」に対する「bigroom との一致率」の比:

| 次元 | electro-house 内 % | bigroom と % | 比 | 0.8 未満 |
|---|---:|---:|---:|---|
| 主題のリズム (1 小節) | 12 | 0 | 0.00 | ○ |
| 主題のリズム (2 小節) | 12 | 0 | 0.00 | ○ |
| 主題の反復の構造 (2 小節 × 4) | 62 | 0 | 0.00 | ○ |
| 主題の頭 2 拍のリズム | 33 | 2 | 0.06 | ○ |
| フレーズ末の向き | 16 | 10 | 0.62 | ○ |
| 主題の輪郭の上下 | 4 | 3 | 0.75 | ○ |
| 構成の骨格 | 4 | 3 | 0.75 | ○ |
| 山と谷の交替 | 24 | 20 | 0.83 | |
| 主題の開始 | 51 | 50 | 0.98 | |
| 主題の音色トラック | 100 | 100 | 1.00 | (どちらも lead) |

0.8 倍未満の次元は 7 つ (基準は 3 つ以上)。

**決め手 (ミッドベースが主役)** (`genre_sound_report`、`GS_SEEDS=10`・`GS_MIX=3`):

| | electro-house | bigroom |
|---|---|---|
| 主旋律のトラックの音色 | `dirty_mid_bass` 10 / 10 | `bigroom_lead` 9・FM 1 |
| 主旋律の単体の重心 | **656 Hz** | 1727 Hz |
| 主旋律の単体の帯域 <120 / 120–500 / 500–2k / 2k–8k / >8k (dB) | −29 / **−4** / −3 / −10 / −26 | −62 / −19 / −2 / −4 / −19 |
| 主旋律の単体の RMS | −19.0 dBFS | −24.0 dBFS |
| ドロップの帯域 120–500 Hz (3 曲) | **−3.4〜−3.7 dB** | −7.6〜−9.0 dB |
| ドロップの帯域 2k–8k (3 曲) | −13.8〜−16.3 dB | −8.8〜−11.3 dB |

ドロップの中低域 (120–500 Hz) が big room より 4〜5 dB 大きく、高域 (2k–8k) は 3〜5 dB 小さい。主旋律の重心は 300 Hz〜2 kHz
(ミッドベースの帯域) の中。

**音量** (`electro_house_loudness`、seed 1〜12・42・20261210): RMS −15.86〜−14.94 dBFS、peak −1.00 dBFS、モノラル化 −0.34〜−0.63 dB、
ばらつき 0.92 dB。`master_volume` は big room と同じ 1.2 のまま。

### 9.4 聴きどころ

- seed 1: 最初のドロップ (ミッドベースのリフ、16 分のシンコペーション)。
- seed 6: 17 小節からの 16 小節のビルド → 2 拍の無音 → 33 小節のドロップ。65・105 小節のドロップ (最後はハモリが厚い)。

## 10. 出典

- [W1] docs/new_genres.md N10 の W1 (Wikipedia「Electro house」)。BPM 125〜135、歪んだ「ダーティ」なベース、大きい 4 つ打ちのキック。
