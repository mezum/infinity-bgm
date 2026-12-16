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
- ドロップの主役のミッドベースは主旋律のトラック (6 章) と、最後でないドロップの頭 8 小節のリフ (`stab_loop`、11 章)。

## 6. メロディ / リード

- **主題はベースのリフ** を主旋律のトラック `lead` に置き、音色をダーティなミッドベースにする (N6 問 2 の「リフとして置く」)。
- リズムは 16 分のシンコペーション (3+3+2・裏の 16 分) の 1 小節の型 (`ELECTRO`)。音数 3〜6、音域は狭く (−2〜+5 度)、同音とオクターブを
  混ぜ、跳躍の後は順次で戻る。反復は 1 小節の型を同じ音のまま返す (Same / Hook)。
- ドロップのハモリ (`lead_harm`) は 4 度・5 度下を先に (パワーコード風)。ミッドベースは 2 声。
- 最後でないドロップの頭 8 小節は、主題の代わりに 1 小節のリフ (主音・オクターブ・7 度) を同じミッドベースで繰り返す (11 章)。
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

## 11. 本場との照合 (2026-12-16)

ユーザーの指摘「本場の曲を聴き直すとジャンルに沿っていないものが多い。雰囲気でなく作り方を調べて、憶測で組まない」を受け、
tech-house (10 章)・hard-techno と同じ手順で、制作の解説を調べ (11.1)、いまの出力を数え (11.2)、差を直した (11.3)。

### 11.1 調査の要点

制作の解説・記事・事典 (12 件)。文章で読めたものだけ (動画は見ていない)。エレクトロハウスの制作を 1 曲分通して書いた信頼できる
解説は見つからなかった (Native Instruments の解説 [EH1] は移転して本文を読めず、検索の抜粋だけ)。[EH5] は代筆の販売の宣伝で
生成文らしく、[EH6] は生成文らしい (画像の名前に generated)、[EH7] はテンプレートの宣伝なので、どれも信頼度を下げた。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | 125〜135 (126〜128 が多い) | [EH2] 125〜135、[EH1] 126 (125〜135)、[EH4] 128、[EH3] 122〜130、[EH6] 125〜135 |
| ベースの音 | 歪んだノコギリ波の「ダーティ」なベースがジャンルの決め手 | [EH2] (Reynolds「grinding and whirring sawtooth b-lines」)、[EH8] (歪みが鍵)、[EH6]、[EH3] (PWM・saw・矩形) |
| ベースの層 | サブ (サイン) と中域のベース (歪み・動き) を分ける | [EH5] [EH7] [EH9] (サブだけをサイドチェイン) |
| サイドチェイン | キックで強く (ポンプ感) | [EH1] [EH7] [EH3] (任意) |
| ドラム | 4 つ打ちの大きいキック、2・4 拍のクラップ / スネア、16 分のハット | [EH2] [EH3] [EH5] |
| リフ | 短く、繰り返せるリフ (ベースとリードの掛け合い)。ベースのリズムは単純な反復か短いスタブ | [EH5] [EH6] (どちらも信頼度低)、[EH10] (主役のベースのリフを 1 小節ずつループして組む、製作者の話) |
| 和音 | 少ない・単純 (基本形、変化は少なく)。無くてもよい | [EH11] (Benny Benassi)、[EH3]、[EH5] |
| ビルドとドロップ | 劇的なビルド → ドロップが主役。スネアロールを 8 分 → 16 分 → 32 分、8〜16 小節で音程を上げ、直前に音を切る | [EH1] [EH2] [EH5] [EH7] (半小節前に切る) |
| 要素の出し入れ | リズムは 16〜32 小節ほぼ同じまま、薄い層の出し入れで変化。和音など大きい要素は後半まで取っておく | [EH3]、[EH5] (ドロップで主のリズムとフックが戻る) |

**1 つの出典だけの点**: ハットのスウィング (MPC 16 Swing-55、FL / Reason で 40〜55 %) [EH3]。ベースの LFO の音量の揺れ [EH3]。
曲の長さ 6〜8 分 (DJ 向け) [EH3] (決定済みの 2:00〜5:00 は変えない)。音色を 1〜2 拍ごとに切り替える (complextro。エレクトロハウスの
下位の型) [EH12]。声の切れ端・ボコーダー [EH6] (声のフォルマント合成は作らない決定)。

**未確認**: 旋法の割合 (短調の例は Satisfaction の B♭ マイナー [EH2b] だけ。フリギア・ドリアの記述は無い)、ドロップの長さ・ブレイクの長さの数値、
リフの音数・長さ (1 小節か 2 小節か) の数値。

### 11.2 いまの出力との差 (30 曲、ドロップはフェイクを除く。`electro_house_source` の `--nocapture`)

「前」は直す前の electro_house.rs を同じ指標で数えた値。比較相手は同じ seed の big-room・prog-house・peak-time (いま別の担当が
直している future-house・french-house・detroit-techno は使わない)。

| 指標 | 本場 (11.1) | 前 | **後** | big-room | prog-house | peak-time |
|---|---|---:|---:|---:|---:|---:|
| ドロップの頭 8 小節が 2 小節以下の繰り返し | 短いリフの反復 | 0/81 | **40/81** | 0/72 | 0/69 | 0/80 |
| 同、繰り返すリフの音程の種類 | 少ない | — | **1.8** | — | — | — |
| ドロップの上モノの主役の音程の種類 / 繰り返し (16 小節、tech-house の指標) | — | 6.5 種 / 15.8 小節 | (頭はリフ) | 6.7 / 15.8 | 6.9 / 15.7 | 5.7 / 15.4 |
| 最後のドロップの頭に主題 | (ドロップでフックが戻る) | 30/30 | 30/30 | 30/30 | 30/30 | 30/30 |
| ドロップのスタブ (chords) / 小節 | 少ない | 3.67 | **2.79** | 0.00 | 4.35 | 2.88 |
| ベース (サブ) の音数 / 小節・1 小節の音程 | 単純な反復 | 6.51・1.09 | 同じ | 2.58・1.12 | 9.25・1.39 | 8.95・1.81 |
| パーカッション / 小節 | — | 11.0 | 同じ | 5.3 | 8.9 | 12.5 |
| 最初のドロップまで (小節) | — | 37.3 | 同じ | 33.3 | 35.5 | 34.9 |
| ドロップの長さ・最長の山 (小節) | — | 15.8・21.9 | 同じ | 15.8・18.1 | 15.7・18.1 | 15.7・21.3 |
| ハットのスウィング | 55 % ([EH3] だけ) | 50 % | 50 % | 50 % | 50 % | 50 % |
| 旋法 | 短調 (例は 1 曲) | 短調 20・フリギア 5・ドリア 3・ミクソ 2 | 同じ | 短調 22・長調 8 | 短調 15・長調 9・ドリア 6 | 短調 17・ドリア 9・ほか 4 |

外れの大きい順: ① **ドロップの主役が 16 小節の主題** で、big-room・prog-house・peak-time と同じ作り (6 章の仕様では 1 小節の型を音を変えずに
繰り返す形だが、和音に付いて音が動くので 16 小節の中で繰り返しにならなかった)。本場は短いリフの反復。② スタブが多め
(和音は少なく、後半まで取っておく)。BPM・歪んだミッドベース・サブとの分担・サイドチェイン・4 つ打ち・ビルドの作りは本場どおり。

### 11.3 直した点

- **ドロップの頭 8 小節を 1 小節のリフに** (`drop_riff`、`Hooks::mixed`、新しいトラック `stab_loop`): 最後でなく、すぐ後にドロップが続かない
  ドロップ (30 曲の約半分) の頭 8 小節は、主題 (`lead` とハモリ) とオクターブ上の重ねを外し、曲ごとに 4 種 (`RIFF`: 3+3+2 / 裏の食い /
  オクターブの跳ね / 止め) から 1 つ選んだ 1 小節のリフを繰り返す。度数は**曲の主音・オクターブとつなぎの 7 度だけ**で、和音が動いても
  同じ音のまま (5 度は VI・♭II の和音と半音でぶつかるので使わない)。音色は主題と同じダーティなミッドベース (歪み・ワウも同じ)。
  乱数は新しい系列 `electro-house-riff`。
  - 聴こえ方: そのドロップの頭は、キック・サブ・ハットの上で歪んだミッドベースが同じ 1 小節のリフを 8 回繰り返す。9 小節目から
    主題 (16 小節の主題の後半) と和音のスタブが入る。最後のドロップ (とそこへ続くダブルドロップ) は今までどおり頭から主題・ハモリ・重ね。
- **和音のスタブも後半から**: リフだけの頭 8 小節はスタブを外した ([EH3] の「大きい要素は後まで取っておく」。主題の最高音のある後半が
  前半より薄くならない `climax_alignment` のためでもある)。
- 検査 `electro_house_source` (30 曲、同じ指標で big-room・prog-house・peak-time も): ドロップの 4 割以上で頭 8 小節が 2 小節以下の繰り返し
  (ほかは 2 割未満)、そのリフの音程 4 種以下、最後のドロップの頭に主題 (9 割以上)。
- 譜面のダイジェスト: electro-house だけが変わる (`stab_loop` の追加、`lead`・`lead2`・`chords` の配置。`keys`・`vox` は共通の強弱の
  揺らぎの乱数の並びがずれてベロシティだけが変わった)。
- 音量・広がり (描画の検査、LAN のコンテナ): `electro_house_loudness`・`stereo_width_and_mono` を含む `IBGM_GENRES=electro-house` の描画の
  40 本が通る。

### 11.4 直さなかった点と理由

- **ハットのスウィング** (いまはストレート): 出典は [EH3] だけ。質問にする。
- **旋法の割合**: 出典は「短調」の例 1 曲だけで、フリギア・ドリア・ミクソリディアの割合を判断できない。作った時の仕様のまま。
- **ドロップのスタブを無くす**: 出典は「少ない・無くてもよい」。後半には残した (外すと広がりが足りない恐れ。11.6)。質問にする。
- **音色の 1〜2 拍ごとの切り替え (complextro)**: 出典は 1 つで、エレクトロハウスの下位の型の作り。
- **曲の長さ 6〜8 分**: 決定済みの 2:00〜5:00 を変えない。

### 11.5 仮に決めた点

- リフの 4 種のリズムと音数 (1 小節に 4〜6 音)・度数 (1・8・7): 出典は「短く繰り返せるリフ」「1 小節ずつ組む」まで。**具体のリズムは憶測**
  (今の主題の型 `ELECTRO` の 3+3+2・裏の 16 分から取った)。
- どのドロップで主題を後半からにするか: tech-house・hard-techno と同じ規則 (最後でなく、すぐ後にドロップが続かないもの)。**憶測**。
- リフを主音に固定すること (和音に付いて動かさない): 本場の例 (Satisfaction など) は和音の動きの少ない上の固定のリフだが、数えた出典は無い。

### 11.6 共通の検査で当たったもの

- `stereo_width_and_mono` (seed 2): リフを単音で置いた版は Side / Mid が −10.6 dB (基準 −10.5。2 声のハモリのある主題より Side が小さい)。
  リフのトラックだけ `Width` 1.3 で少し広げて通した (リフは「中央に置く主要パート」(kick・bass・lead) の外。リバーブは曲の 7 本の上限なので付けない)。
- `climax_alignment`: リフを頭 8 小節にだけ足した版は、主題の最高音のある後半が前半より薄く、比が 0.99 (基準 1.0)。後半にシェイカーを足す案は
  最後のドロップより厚くなった (最後が最も厚い 1/20)。頭 8 小節からスタブを外す形で通した。

### 11.7 ユーザーへの質問の案

1. ハットはストレート (スウィング無し) のままでよいですか、少し跳ねさせますか (55 % 前後。出典は 1 つだけ)。
2. 最後でないドロップは、頭 8 小節を 1 小節のリフだけにし、主題は後半から入れました。主題をそのドロップから丸ごと外す方が本場に近いと感じますか。
3. リフは主音とオクターブ (つなぎに 7 度) で、和音が動いても同じ音です。和音の根音に付いて動く方がよいですか。
4. ドロップの和音のスタブ (後半だけ) は要りますか、外しますか (出典は「和音は少ない・無くてもよい」)。
5. 旋法は短調 5.5 割・フリギア 2 割・ドリア 1.5 割・ミクソリディア 1 割のままでよいですか (出典は短調の例 1 曲だけ)。

### 11.8 出典

- [EH1] Native Instruments (Tim Cant): How to make a dynamic electro house track https://blog.native-instruments.com/electro-house/ (移転で本文は読めず、検索の抜粋のみ)
- [EH2] Wikipedia: Electro house https://en.wikipedia.org/wiki/Electro_house (= 10 章の [W1])。[EH2b] Satisfaction (Benny Benassi song) https://en.wikipedia.org/wiki/Satisfaction_(Benny_Benassi_song) (B♭ マイナー・130 BPM)
- [EH3] Mode Audio: Electro House: 5 Production Essentials https://modeaudio.com/magazine/electro-house-5-production-essentials
- [EH4] EDMProd: How to Make Bass House https://www.edmprod.com/how-to-make-bass-house/ (「エレクトロハウスも 128 BPM が多い」)
- [EH5] YGP: What Are The Key Elements Of An Electro House Track? https://yourghostproduction.com/content/what-are-the-key-elements-of-an-electro-house-track (宣伝・生成文らしい)
- [EH6] Melodigging: Electro house https://www.melodigging.com/genre/electro-house (生成文らしい)
- [EH7] LOUDDAR: How to Create a Pro Electro House Beat in 5 Minutes https://www.louddar.club/post/how-to-create-a-pro-electro-house-beat-in-5-minutes-logic-pro-tutorial (テンプレートの宣伝)
- [EH8] MusicRadar (Computer Music): How to make a filthy electro sound in Reason 4 https://www.musicradar.com/tuition/tech/how-to-make-a-filthy-electro-sound-in-reason-4-225654 (検索の抜粋)
- [EH9] Computer Music (PressReader): サブだけをサイドチェインする https://www.pressreader.com/australia/computer-music/20201007/282398401864791 (検索の抜粋)
- [EH10] Gearspace: How to get this electro glitchy effect in the drop? https://gearspace.com/board/electronic-music-instruments-and-electronic-music-production/1013542-how-get-electro-glitchy-effect-drop.html (検索の抜粋。製作者の話)
- [EH11] MusicRadar: Benny Benassi tells you how to create a dance anthem https://musicradar.com/news/tech/benny-benassi-tells-you-how-to-create-a-dance-anthem-171965
- [EH12] Melodigging: Complextro https://www.melodigging.com/genre/complextro (検索の抜粋)
