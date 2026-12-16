# Detroit Techno (`detroit-techno`) の作曲ルール

docs/new_genres.md N3.12・N4.8 の案を出発点に、実装の値で直したもの (2026-12-15)。

- 実装: `crates/compose/src/compose/genre/detroit_techno.rs` (`seed_salt`: 26、別名 `detroittechno`、系統 `Group::Techno`)
- テストと基準: `crates/compose/src/compose/tests/genre/detroit_techno.rs`、曲全体を描画するテストは `tests/render/genre/detroit_techno.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/detroit-techno.txt`
- 土台: peaktime.rs (漸進型の構成・`tracks` で全トラックを作る形・テクノのキット)、deephouse.rs (9 度の和音の扱い)。主題の型の数値は tech_house.rs (共通の検査を例外なしで通る形)
- 共通の部品 (このジャンルで作り、minimal-techno などが借りる): `detroit_techno::safe_ninths`・`RIDES` (7 章)

## 1. テンポ・拍子・キー

- 120〜126 BPM (中央 123。照合で 122〜130 から下げた: 10 章)、4/4。peaktime・deephouse・tech-house・pianohouse・proghouse と ±3 BPM で重なり、重ねる繋ぎの相手になる。
- スケール: ドリア 0.5・短調 0.3・長調 0.2 (短調系 8 割。peaktime の短調 5 割・フリギアより明るい側)。`LIMITS.minor_max` 0.85。
- 明るさの設定: リディア・長調・ミクソリディア・ドリア・短調 (deephouse と同じ)。転調しない。

## 2. 曲構成

- `Family::Dance`、構成の型 progressive。山 2〜3 つ (Two 0.4・Three 0.3・Rising 0.15・Epic 0.15)。谷はキックを残すヴァースと 8 小節のブレイク
  (Groove16 0.4・Br8 0.4・Groove8 0.2。ストリングスが前に出る)。ビルド 16 小節 0.3、ダブルドロップ 0.25、ドロップ直前の無音 0.1。
- イントロはドラムから積む入りが多い (DrumsFirst 0.35)、アウトロは Strip・BeatOnly。

## 3. コード進行

- 三和音で書き、**7 度・9 度はスタブ・パッドの積み方で鳴らす** (進行に `(7)` を付けると sus・ドリアの IV が入らない)。
- 短調 (ドリア): i–VII–VI–VII の下がる平行移動、i–iv (ドリアでは i–IV) のヴァンプなど 6 つ (和音 2 小節ずつ)。長調 3 つ、ミクソリディア 2 つ。
- 彩り: ドリアの IV・借用の iv・副次ドミナント (`hook_colors` 0.3)。ビルドは tonic pedal・hold・drop loop・short loop・accel。

## 4. ドラム

- キット `techno` (909 寄り)。キックは少し控えめ (`drum_mix.kick` 0.48)、主音に合わせる。2・4 拍のクラップ、裏のオープンハット。ランブルは使わない。
- **ハットとライドのシャッフル**: 16 分のスウィング 34 / 35 (/64 = 53.1 / 54.7 %) を hat・shaker・perc に。キック・クラップ・ベース・和音はストレート。
- **パーカッションは 3 つともライド** (明るさ・長さ・高さの違う 3 音)、型は 3 つ (`RIDES`): 8 分 (表を弱く)・8 分の裏・16 分の 909 風の刻み。

## 5. ベースライン

- saw + サブの短いベース (`techno_bass`、カットオフ 240〜320 Hz、軽い drive)。シンプルな反復: 16 分の裏のギャロップ (`bass_gallop16`)・付点 8 分 (`bass_dot8`)・
  裏の「ン・タタ」(`bass_off16`)。セットアップ・イントロも 16 分の裏の型が主 (8 分裏の `bass_off` を減らした: 4 分間隔だけの小節が 3 割を超えたため)。
- 下の 7 度に下がる `bass_funk` は主旋律のハモリと半音でぶつかった (`lead_harmony`) ので使わない。

## 6. メロディ / リード

- **主題は FM / アナログの短いシーケンスのリフ** (`DETROIT`): 16 分の食いと付点 8 分の 3+3+… の 1 小節の型、音数 3〜6、音域は主音の 1 つ下から 6 度上、
  2 小節単位。数値 (変異・弱起・`figures`) は tech_house の `TECH` と同じ。`peak_tension` は 0 (主題がリフ)。
- 音色 (曲ごとに半々): FM のプラック (`techno_fm_pluck`、3 声) / saw のプラック (`techno_pluck`、3 声)。プレゼンスの EQ +3 dB (2.8 kHz)。
- ビルドに主旋律の断片を詰める (`build_lead`。共通の `build_roll`)。
- **ドロップの頭は和音のリフ** (10 章): 最後でなく、すぐ後にドロップが続かないドロップでは、主題を前半 8 小節から外して後半から足す
  (`Hooks::mixed`)。最後のドロップ (とダブルドロップ) は頭から主題が揃う。

## 7. 音色・編成

- **ストリングスのパッド (`pad`)**: `deep_string_pad` / `string_pad` (曲ごと)、`follow: chord_near` で `[1 2 3 5]` (9 度を 2 度として内声に置く
  add9。トップノートは三和音のまま滑らかに動く: 共通の `chord_parts_move_smoothly`)。共通の編曲が置く `pad`・`pad7` も `arranged` で差し替える。
  ヴァース・ドロップは頭から鳴らす (ドロップは 2.4 kHz、ヴァースは 900 → 2600 Hz)。
- **スタブ (`chords`)**: `deep_chord_stab` (コードメモリー風の saw) / `disco_strings` (短く切ったストリングス) を曲ごと。`follow: root` で `[1 3 5 7 9]`
  (根音の上にスケールの 7 度・9 度。**同じ積み方のまま平行に動く**)。型は `dtstab_off` (1・3 拍目の裏)・`dtstab_dot` (付点 8 分の 3 発)・`dtstab_push`。
- アルペジオ: `techno_fm_pluck` / `fm_bell`。重ね (`lead2`): 浅い `fm_bell`。鍵盤: `fm_epiano`。ビルドのロングトーン: `string_pad`。
- **ステップ型 LFO** (`SoundDef::step`): 曲の 4 割で、ドロップと後半のビルドにシーケンス (lead・arp) のカットオフ (1.0〜1.2 oct)・レゾナンス。
- **共通の部品**:
  - `safe_ninths(b, p, track, &[(9 度の版, 抜いた版)])`: 9 度を積んだ 1 小節の型の配置を小節ごとに見て、9 度が短 9 度になる和音の小節だけ
    抜いた版にする (配置を塊に分ける)。deephouse の `safe_ninths` (配置ごと・chords だけ) を小節ごと・トラック指定にしたもの。乱数は使わない。
  - `RIDES`: ライドの型 3 つ。minimal-techno は `tracks` で `for &(n, t) in super::detroit_techno::RIDES { b.notes(n, t) }`、`rhythm.perc` に名前を書き、
    `percs` を `DrumKind::Ride` にする (`detroit_techno` の mod を `pub(crate)` にする必要がある)。
- crates/core のプリセット・キット、音源の WASM は足していない。

## 8. 単調さ回避

曲ごと: BPM、スケール (3)、リード (2)・スタブ (2)・パッド (2)・アルペジオ (2) の音色、スタブの型 (3)、ライドの型・音 (3 × 3)、ベースの型、
スウィングの量 (2)、ディレイの長さ、カットオフ、ステップ型 LFO の有無と段の型、構成。

## 9. 検証と実測

(2026-12-15、main dd467c6 + この枝、Apple M4)

### 9.1 検査

- 作曲だけ: `IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render`。
  描画: `IBGM_GENRES=detroit-techno ... tests::render` (`detroit_techno_loudness` と共通の描画の検査)。
- `detroit_techno_shape` (20 曲): 120〜126 BPM (照合の前は 122〜130)、2:00〜5:00、転調しない、同じ seed で同じ譜面。4 音以上の和音が曲の 6 割以上の小節で鳴り、和音の 5 割以上が
  4 音以上、perc はライド、ハットのスウィング 52〜56 %。同じ seed の peaktime より 4 音以上の和音の小節・割合が 2 倍以上、ドリア・ライドの曲が多い。
- 基準 `LIMITS`: `minor_max` 0.85。キックは見ない。

### 9.2 共通の検査で直したこと (どれも例外を足さずにジャンルの値で)

| 落ちた検査 | 原因 | 直し方 |
|---|---|---|
| `chord_parts_move_smoothly` (トップノート 9〜16 半音) | パッドの 9 度をオクターブ上に積んだ | 9 度を 2 度として内声に (`[1 2 3 5]`) |
| `bass_pattern_distribution` (4 分間隔だけの小節 5 割) | 8 分裏の型 (`bass_off`・`bass_off_oct`) が多い | 16 分の裏の型を主に |
| `lead_harmony` (半音の衝突) | `bass_funk` の下の 7 度 | 型から外した |
| `build_roll` | ビルドに主旋律のロールが無い | `build_lead: true` |
| `lead_stands_out` (パッド −3.5 dB、1k–5k −4.6 dB) | ストリングスが大きい | パッド 0.14 → 0.12、リードのプレゼンス +3 dB |

### 9.3 計測

**区別** (`genre_character_report`、`CHARACTER_SEEDS=30`)。比 = 相手との一致 / detroit-techno 内の一致 (○ は 0.8 未満):

| 次元 | detroit 内 % | peaktime と % (比) | deephouse と % (比) | acid-techno と % (比) |
|---|---:|---:|---:|---:|
| 主題のリズムの型の素材 (共有数) | 9 | 1 (0.11) ○ | 0 (0.00) ○ | 0 (0.00) ○ |
| 主題のリズム (1 小節) | 3 | 0 (0.00) ○ | 0 (0.00) ○ | 0 (0.00) ○ |
| 主題のリズム (2 小節) | 1 | 0 (0.00) ○ | 0 (0.00) ○ | 0 (0.00) ○ |
| 主題の頭 2 拍のリズム | 21 | 4 (0.19) ○ | 6 (0.29) ○ | 5 (0.24) ○ |
| 主題の開始 | 41 | 24 (0.59) ○ | 28 (0.68) ○ | 46 (1.12) |
| 主題の反復の構造 | 26 | 20 (0.77) ○ | 12 (0.46) ○ | 20 (0.77) ○ |
| フレーズ末の向き | 13 | 11 (0.85) | 10 (0.77) ○ | 14 (1.08) |
| 山と谷の交替 | 34 | 36 (1.06) | 0 (0.00) ○ | 39 (1.15) |
| 構成の骨格 | 7 | 8 (1.14) | 0 (0.00) ○ | 11 (1.57) |
| 編成の重なり: verse / build / drop / break | 95 / 91 / 94 / 87 | 88 / 84 / 82 / 89 (0.87〜1.02) | 84 / — / 72 / 36 (drop・break ○) | 77 / 82 / 95 / 86 |

いちばん近い peaktime と 0.8 倍未満の次元は 6 つ (基準は 3 つ以上)。構成は peaktime・acid-techno と同じ漸進型の骨組みなので比が 1 前後。

**決め手** (`detroit_techno_shape` の計測、20 曲の平均):

| | detroit-techno | peaktime | deephouse | acid-techno |
|---|---:|---:|---:|---:|
| 4 音以上 (7 度・9 度) の和音が鳴る小節の割合 | **0.87** | 0.00 | 0.77 | 0.00 |
| 和音 (chords・pad) の 1 発の音の数 (ピッチクラス) | **4.49** | 3.00 | 4.45 | 2.99 |
| 4 音以上の和音の割合 | **1.00** | 0.00 | 0.93 | 0.00 |
| ドリアの曲 | **0.50** | 0.30 | 0.40 | 0.25 |
| perc がライドの曲 | **1.00** | 0.60 | 0.00 | 0.60 |
| ハットのスウィング (%) | **54.1** | 50.0 | 60.3 | 50.0 |

deephouse とは和音の豊かさが近く、テンポ・スウィングの強さ (54 % / 60 %)・ライド・キット・構成 (漸進型 / グルーヴ型) で分かれる。

**音色の偏り** (`preset_census`、50 曲): lead 52 %・chords 54 %・arp 42 %・pad 28 % (2 候補の 50 曲の揺れ)。固定は perc (ライド。ジャンルの決め手、
音の値は 3 種)・lead2 (`fm_bell`。最後のドロップの薄い重ね)・keys (`fm_epiano`)・vox (`string_pad`。ビルドのロングトーン)・bass (`techno_bass`)。

**音量** (`detroit_techno_loudness`、seed 1〜12): RMS −16.4〜−15.4 dBFS、peak −1.0 dBFS、モノラル化 −0.42〜−0.86 dB、ばらつき 1.08 dB。`master_volume` 1.27。
`master_highs`・`stereo_width_and_mono`・`lead_stands_out`・`chain_types_sane`・`step_lfo_loudness` も通る。

**繋ぎ**: `mix` (detroit-techno seed 3 → peaktime seed 3、その逆) の `long_mix --excerpt 8`: NaN 0・拍ずれ 0.00 ms・最長無音 0 (125.5 BPM に歩み寄り、
伸縮 ±1.2 %)。`play --device null --stop-after 3 --genre detroit-techno,peaktime`: 5 曲 (detroit-techno 3・peaktime 2) で underrun 0・xrun 0。

### 9.4 聴きどころ

- seed 1 (127 BPM、A♭ ドリア、2:46): 9 小節のヴァース (ストリングスのパッドが開く)、25 小節のドロップ (9 度のスタブ + パッド + リフ)、57 小節のビルド → 65 小節のドロップ。
- seed 2 (123 BPM、A 長調、4:09): 33・65・105 小節のドロップ (長調の maj7 / maj9 の響き)。
- seed 5 (127 BPM、B♭ ドリア、3:01): 41 小節のドロップ、57 小節の 8 小節のブレイク (ストリングス) → 65 小節のビルド → 73 小節のドロップ。

### 9.5 残り (次に直すなら)

- スタブの「平行移動」はスケール内の積み方の平行 (ダイアトニックの平行)。半音で同じ形のまま動く本来のコードメモリーは、度数でなく半音で積む追従
  (`Follow` の追加、crates/core) が要る。
- 構成・編成は peaktime と同じ骨組みで比が 0.85〜1。分ける次元は主題のリズムと、和音・ライド・スウィング (音の側)。

## 10. 本場との照合 (2026-12-16)

tech-house・minimal-techno (10 章) と同じ手順で、制作の解説を調べ (10.1)、いまの出力を数え (10.2)、差を直した (10.3)。

### 10.1 調査の要点

制作の解説・曲の分解・百科事典・掲示板 (全文を読んだもの 12 件、ほかは検索の抜粋)。Detroit に絞った制作の解説は少なく、
ドラムの型 ([DT1] [DT2] [DT3]) と和音 ([DT4] [DT5] [DT6]) と「Strings of Life」の分解 ([DT7] [DT8] [DT9]) が中心。
旋律・構成を Detroit に絞って書いた資料はほとんど無く、テクノ一般の解説 ([DT10] [DT11] [DT12]) で補った。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | 120〜125 | [DT1] [DT2] (どちらも 120〜125)、[DT3] (120)。テクノ一般は 125〜140 [DT11] |
| キット | 909 (と 808) | [DT1] [DT2] [DT3] [DT9]、Wikipedia [DT13] |
| キック | 4 つ打ちで変化なし、低めに調律して軽く歪ませる | [DT1] [DT2] [DT3] |
| オープンハット | 裏の 8 分ごと | [DT1] [DT2] [DT3] |
| クラップ / スネア | 2・4 拍 | [DT3] [DT7] (909 のスネア)、テクノ一般 [DT10] [DT11] |
| クローズドハット | 16 分で 2 本重ね、強弱を付ける | [DT1] [DT2] [DT3] (強弱のアクセント) |
| スウィング | 55〜60 % (50 % がストレート) | [DT1] [DT2] (同じ雑誌。DAW の数え方は不明)。[DT3] は 909 のシャッフル (数値なし)。UR 風の 808 の作例 [DT14] は 50 % (138 BPM) |
| 和音 | 短調・短 7 度。1 つの鍵で同じ形の和音を鳴らす (コードメモリー / 1 本指の和音) ので **形を保って平行に動く** (調の外に出てもよい) | [DT4] [DT5] [DT6]、テクノ一般の「単純な短調の和音のスタブ」[DT10] |
| スタブのリズム | 16 分の短い音でシンコペーション (拍の頭以外を強く) | [DT6]、「シンコペーションしたピアノの和音」[DT9] |
| 曲の主役 | **和音のリフ** (Strings of Life はピアノの 4 和音のリフが「土台」で、ストリングスのスタブが重なる。長い旋律ではない) | [DT7] [DT8] [DT9] |
| リフ | ステップシーケンサーの単純な、少しずつ変わるリフ | [DT10] (テクノ一般)、[DT9] (Clear は SQD1 のシーケンス) |
| 構成 | 層の足し引き。大げさなブレイクを嫌う | [DT10] [DT11] (16 小節ごと)、[DT7] (ブレイクは短く、キックを抜く・下げる) |

**1 つの出典だけの点**: ライドはキックと同じ 4 分で (Strings of Life の後半) [DT7]。ベースが無い曲がある (Strings of Life) [DT7]。
ベースはファンキー・ソウルフル [DT11] [DT9] (No UFOs)。和音のトラックがベースの音を追う (ベースの譜面を和音の音源にそのまま貼る) [DT4]。
旋律に重きを置いた曲もある (Inner City「Good Life」) [DT9]、Larkin・Pullen の旋律的な作風 [DT13]。リムショットはキックと重ねない [DT1]。

**食い違い**: 旋律 — 和音のリフが主役 [DT7] [DT8] / 旋律の曲もある [DT9] [DT13]。スウィング — 55〜60 % [DT1] [DT2] / 50 % [DT14]。
和音の明るさ — 短調・短 7 度 [DT4] [DT5] / 長 7 度も ([DT16]、抜粋だけ)・「希望のある哀しさ」([DT17]、抜粋だけ)。

**未確認**: 曲の長さ、ドロップの小節数、ベースの具体の型、ストリングスのパッドの扱い (Strings of Life のスタブ以外)、ライドの常用。

### 10.2 いまの出力との差 (30 曲、ドロップはフェイクを除く。`detroit_techno_source` の `--nocapture`)

「前」は直す前の detroit_techno.rs を同じ検査で数えた値。ほかのジャンルは同じ seed の 30 曲。

| 指標 | 本場 (10.1) | 前 | **後** | minimal-techno | peak-time | deep-house | tech-house |
|---|---|---:|---:|---:|---:|---:|---:|
| BPM (平均) | 120〜125 | 125.9 | **122.8** | 126.9 | 128.6 | 121.5 | 125.4 |
| 前半 8 小節に主題の無いドロップ | 主役は和音のリフ | 0/73 | **38/73** | 37/76 | 0/80 | 0/83 | 48/96 |
| ドロップの頭 8 小節の主題の発音 / 小節 | 〃 | 4.05 | **2.01** | 1.74 | 3.61 | 2.87 | 1.68 |
| 同、スタブの発音 / 小節 | 16 分の短いスタブ | 2.27 | 2.27 | 0.78 | 2.89 | 2.21 | 1.05 |
| スタブの繰り返し (小節) | 和音の進行ごと | 7.7 | 7.7 | 6.3 | 15.5 | 14.1 | 11.0 |
| 和音の 4 音以上 (7 度・9 度) の割合 | 短 7 度 | 1.00 | 1.00 | 0.00 | 0.00 | 0.93 | 0.00 |
| ドロップの主題の音程の種類・繰り返し (小節) | 単純なリフ | 6.5・15.5 | 6.4・16.0 |
| ドロップで鳴るトラック・発音 / 小節 | — | 11.7・71.0 | 11.0・65.6 | 10.1・42.5 | 13.9・80.6 | 12.8・56.9 | 12.6・62.0 | 1.0・1.0 | 5.7・15.4 | 6.1・15.0 | 2.4・2.0 |
| ハットのスウィング (%) | 55〜60 | 54.0 | 54.0 | 51.5 | 50.0 | 60.2 | 56.5 |
| 裏のオープンハット / クラップ (発音 / 小節) | 裏の 8 分・2 と 4 | 1.00 / 2.67 | 同じ | 1.00 / 2.67 | 1.00 / 2.67 | 1.00 / 2.67 | 1.00 / 2.67 |
| ライドの曲 | (未確認) | 1.00 | 1.00 | 0.30 | 0.53 | 0.00 | 0.00 |
| ブレイク (個 / 曲) | 短い・少ない | 0.4 | 0.4 | 0.1 | 0.4 | 1.1 | 1.1 |
| ベースのキックと同じ拍・8 分の裏 | ファンキー | 0.08・0.50 | 同じ | 0.18・0.41 | 0.05・0.50 | 0.30・0.51 | 0.52・0.17 |
| 旋法 | 短調・短 7 度 | ドリア 11・長調 10・短調 9 | 同じ | 短調 14・ドリア 10・ミクソ 6 | 短調 17・ドリア 9 ほか | 短調 14・ドリア 12・長調 4 | 短調 15・ドリア 13・ミクソ 2 |

(クラップの 2.67 はフィルの音を含む。「主題の発音」は同じ拍を 1 発に数える。)

外れの大きい順: ① **ドロップの主役が頭から 16 小節の主題** (全ドロップ)。本場の手本 (Strings of Life) は和音のリフが土台で、旋律は後から・
無いこともある。② BPM が本場の帯 (120〜125) より 1〜5 高い。③ 長調の曲が 3 割 (本場の和音は短調・短 7 度)。④ スウィング (54 % と 55〜60 %)。
⑤ スタブの平行移動がスケール内の積み方 (本場は同じ形のまま半音でも動く)。キット・裏のオープンハット・2 と 4・16 分のハット・7 度 / 9 度の
和音・ブレイクの少なさは本場どおり。

### 10.3 直した点

- **ドロップの頭は和音のリフ** (`mixed`、`Hooks::mixed`): 最後でなく、すぐ後にドロップが続かないドロップ (73 のうち 38) では、主題 (`lead`) を
  前半 8 小節から外して後半から足し、オクターブ上の `lead2` を外す。最後のドロップ (とダブルドロップ) は頭から主題が揃う。
  新しいトラックは足していない: ドロップの頭から鳴っている 7 度・9 度のスタブ (`chords`。1 小節の型が和音の進行に沿って平行に動く) と
  9 度を足したストリングスのパッドが、そのまま主役になる。乱数は使わない (主題の作り方・ほかのトラックは変わらない)。
  tech-house・minimal-techno と同じ規則 (共通の検査 `melody_quality` のため主題を丸ごとは外さない)。
  - そのドロップでは**アルペジオも主題と一緒に後半から** (前は最高音のブロックか後半の早い方から): 主題の最高音が後半に移るので、
    厚みの山を合わせる (共通の検査 `climax_alignment`、20 曲の平均 0.99 → 1.0 以上)。
  - **主題の 9 小節目の入りに弱起を付ける確率** `pickup_mid` を 0.2 → 0.5: 前半を外したドロップでは主題の入りが 9 小節目になり、
    ドロップの頭の弱起が無くなって 1 曲の弱起の回数が下限を割った (`melody_quality`、平均 0.55 回 / 曲、下限 1)。後半からの入りに
    弱起を付けて戻した (乱数を引く回数は変わらない)。
  - 聴こえ方: 最後でないドロップは、キック・ハット・ライド・ベースの上で、9 度のスタブがシンコペーションで刻み、ストリングスが和音を
    敷くところから始まり、FM / saw のリフは 9 小節目から加わる。最後のドロップは頭からリフとベルの重ねが揃う。
- **BPM を 120〜126 に** (前 122〜130): [DT1] [DT2] [DT3] の 120〜125 に合わせ、上は peak-time (124〜132) と重ねる繋ぎのため 1 だけ残した。
  平均 125.9 → 122.8。
- 検査 `detroit_techno_source` (30 曲、同じ指標で minimal-techno・peak-time・deep-house・tech-house も): 前半に主題の無いドロップが 3 割以上
  (peak-time・deep-house は 2 割未満)、ドロップの頭の主題の発音が peak-time の 8 割未満でスタブは 2 発 / 小節以上、BPM の平均が 120〜126 で
  peak-time より遅い、裏のオープンハットがドロップの全小節、4 音以上の和音 9 割以上・ライド。`detroit_techno_shape` の BPM の範囲も 120〜126 に。
- minimal-techno の `minimal_techno_source` の「前半に主題の無いドロップ」の比べる相手から detroit-techno を外した (前提の「主題が頭から」が
  崩れるため。deep-house・peak-time とは今どおり比べる)。`minimal_techno_shape` の比べる相手からも detroit-techno を外した (ドロップで
  鳴るトラックの数の差が 0.89 になり「1 以上多い」を割る。要素の数は `minimal_techno_source` で今どおり detroit-techno と比べる)。比べるために、その検査の `Src`・`src_mean`・`loop_len` を `pub(crate)` にした
  (値は変えていない)。
- `src/ui.rs` の説明文: BPM を 120〜126 に、「ドロップはこの和音のリフで始まることが多い」「リフが後から加わる」を足した。
- **主題のプレゼンスを +3 → +3.5 dB** (2.8 kHz): 前半を外したドロップでは主題がアルペジオと同時に入り、主役の聞き取りやすさ
  (`lead_stands_out`、seed 1 の最初のドロップ) の 1k–5k の差が −4.58 dB (基準 −4.5) になったため。
- 音量 (`detroit_techno_loudness`、seed 1〜12) と描画の検査 40 本 (detroit-techno の分) は直した後も通る。

### 10.4 直さなかった点と理由

- **長調の曲** (30 曲で 10。設定は 2 割): 本場の和音は短調・短 7 度 ([DT4] [DT5] [DT10]) だが、[DT4] [DT5] は 1 本指の和音の作り方の説明で、
  曲全体の調の割合を書いた出典は無い。明るい側の資料 (「Good Life」[DT9]・長 7 度 [DT16]・希望 [DT17]) もある。質問 1。
- **スウィング** (本場の数値 55〜60 %、いまは 53.1 / 54.7 %): 出典は同じ雑誌の 2 本で、DAW の数え方が分からない (tech-house 10.4 と同じ理由)。
  差は 1〜6 % と小さい。質問 2。
- **半音で動く平行和音** (コードメモリー): 同じ形のまま根音を半音で動かすと調の外の音が出る。決定済みの仕様「スケール内」と衝突するので、
  いまのスケール内の積み方の平行 (9.5) のまま。
- **ライドを全曲に** (作った時の決め手): ライドの出典は Strings of Life の 1 件 [DT7] だけ。外す根拠も無いので変えない。質問 3。
- **ベース**: 「ファンキー」[DT9] [DT11] は具体の型が無い。ベースの無い曲 [DT7]・和音がベースを追う [DT4] は 1 件ずつ。いまの 16 分の裏の
  ギャロップのまま。
- **主題を丸ごと外す**: 共通の検査 `melody_quality` に当たる (tech-house・minimal-techno と同じ)。旋律の曲もある ([DT9] [DT13]) ので、
  後半から足す形にとどめた。

### 10.5 仮に決めた点

- 主題を外すのは前半 8 小節・どのドロップで減らすか: tech-house・minimal-techno と同じ規則。**8 小節という単位は憶測**。
- BPM の上端 126 (出典は 125): peak-time との繋ぎのための値。
- `pickup_mid` 0.5・アルペジオを後半から: 共通の検査に合わせた値。出典は無い。

### 10.6 共通の検査で当たったもの

- `melody_quality` (1 曲の弱起の回数 0.55、下限 1) と `climax_alignment` (0.99、下限 1.0): 検査は変えず、弱起の確率とアルペジオの入りで直した (10.3)。
- `lead_stands_out` (1k–5k −4.58 dB、基準 −4.5): 検査は変えず、主題のプレゼンスを 0.5 dB 上げた (10.3)。
- minimal-techno の `minimal_techno_source`・`minimal_techno_shape` が detroit-techno を「主題が頭から・厚いジャンル」として比べていたので、
  その点の相手から外した (10.3)。
- 譜面のダイジェスト: detroit-techno だけが変わる (テンポ・主題の前半の削除・アルペジオの入り・9 小節目の弱起)。

### 10.7 ユーザーへの質問

1. 長調の曲がいま 3 割あります (明るい maj7 / maj9 の和音)。本場の解説は短調・短 7 度が中心です。長調を減らして短調・ドリアだけに
   寄せますか (いまの状態: ドリア 5・短調 3・長調 2 の設定、30 曲で長調 10 曲)。
2. ハットとライドのシャッフルはいま 53〜55 % です。解説の数値 (55〜60 %) に合わせて少し強く跳ねさせますか (いまの状態: 53.1 / 54.7 % を曲ごと)。
3. パーカッションはいま全曲が 909 のライド (3 つの型) です。ライドを残しますか、曲によってはシェイカーやリムショットにしますか
   (いまの状態: 全曲ライド)。
4. 最後でないドロップは、頭 8 小節を和音のスタブとストリングスだけにして、FM / saw のリフを後半から足しました。Detroit らしく聞こえますか、
   リフが頭から鳴る方が良いですか (いまの状態: 最後でないドロップの約半分で、リフは 9 小節目から)。
5. テンポを 120〜126 BPM (平均 123) に下げました。遅く感じますか (いまの状態: 前は 122〜130、平均 126)。

### 10.8 出典

- [DT1] Attack Magazine: Beat Dissected — Motor City Techno https://www.attackmagazine.com/technique/beat-dissected/motor-city-detroit-techno/
- [DT2] Attack Magazine: Beat Dissected — Belleville Techno https://www.attackmagazine.com/technique/beat-dissected/belleville-techno/
- [DT3] Aulart: Create a Detroit techno pattern with the TR-909 https://www.aulart.com/blog/create-a-detroit-techno-pattern-with-the-tr-909/
- [DT4] MusicRadar: How to create Detroit techno-style fixed interval chords https://www.musicradar.com/how-to/how-to-create-detroit-techno-style-fixed-interval-chords
- [DT5] KVR Audio フォーラム: Detroit Chords https://www.kvraudio.com/forum/viewtopic.php?p=2979398 (掲示板)
- [DT6] Attack Magazine: The Theory of Techno — Parallel Chord Stabs https://www.attackmagazine.com/technique/tutorials/the-theory-of-techno-parallel-chord-stabs/ (Detroit の名は無く、UR「Timeline」を例に)
- [DT7] Attack Magazine: Deconstructed — Rhythim Is Rhythim "Strings Of Life" https://www.attackmagazine.com/technique/deconstructed/rhythim-is-rhythim-strings-of-life-derrick-may/
- [DT8] Roland Articles: Sound Behind the Song — "Strings of Life" https://articles.roland.com/strings-of-life-derrick-may/ (検索の抜粋だけ)
- [DT9] Splice: The Sound — Detroit Techno of the 80s https://splice.com/blog/?p=4988
- [DT10] MusicRadar: 9 ways to make better techno https://www.musicradar.com/tuition/tech/9-ways-to-make-better-techno-619005 (テクノ一般)
- [DT11] Native Instruments: How to make techno https://www.native-instruments.com/blogs/blog/how-to-make-techno (テクノ一般、127 BPM の作例)
- [DT12] MusicRadar: 33 classic techno creation tips https://www.musicradar.com/tuition/tech/33-classic-techno-creation-tips-154667 (テクノ一般)
- [DT13] Wikipedia: Detroit techno https://en.wikipedia.org/wiki/Detroit_techno (前半だけ読んだ)
- [DT14] Attack Magazine: Beat Dissected — Underground Resistance "The Final Frontier" https://www.attackmagazine.com/technique/beat-dissected/underground-resistance-the-final-frontier/
- [DT16] soundbridge: Techno chord sound tutorial https://soundbridge.io/techno-chord-sound-tutorial (検索の抜粋だけ)
- [DT17] Mubert: Techno history https://mubert.com/blog/techno-history-how-to-make-it (検索の抜粋だけ)

## 11. 出典 (作った時)

- docs/new_genres.md N10 の [S1] (シンコペーションした和音、ストリングスのスタブ、808・909・DMX、ファンキーなシーケンスのベース)・[W11] (909 が中心、ファンクと未来主義)。
