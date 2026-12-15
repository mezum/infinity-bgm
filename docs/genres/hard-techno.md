# Hard Techno (`hard-techno`) の作曲ルール

docs/new_genres.md N3.8 の案を出発点に、実装の値で直したもの (2026-12-15)。

- 実装: `crates/compose/src/compose/genre/hard_techno.rs` (`seed_salt`: 22、別名 `hardtechno`、系統 `Group::Techno`)
- テストと基準: `crates/compose/src/compose/tests/genre/hard_techno.rs`、曲全体を描画するテストは `tests/render/genre/hard_techno.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/hard-techno.txt`
- 土台: peaktime.rs (ランブル・`tracks` で全トラックを作る形・テクノのキット)、acid_techno.rs (ステップ型 LFO の深さの書き方)

## 1. テンポ・拍子・キー

- 145〜155 BPM (中央 150)、4/4。peaktime (124〜132) より 20 前後速い。重ねる繋ぎ (伸縮 ±5 %) が効くのは hard-techno の下端と peaktime の上端だけ
  (146 と 132 で 138.6 に揃う)。離れた組は `next_genre` の切り替え (reverb_out・scratch など) になる。
- スケール: 短調 0.5・フリギア 0.4・ドリア 0.1 (短調系 10 割)。暗いジャンルの例外 (peaktime と同じ) で `LIMITS.minor_max` 1.0 (案の 0.95 では
  短調系 10 割が通らない)。
- 明るさの設定: リディア・長調・ミクソリディア・ドリア・短調・フリギア。
- 転調しない (`Lift::Never`)。

## 2. 曲構成

- `Family::Dance`、構成の型 drop_break。**区切りは 8 小節が主** (最初のヴァース 16 小節は 0.3、ビルド 16 小節は 0.1、谷は 8 小節のブレイク 0.45・
  キックを残す 8 小節のヴァース 0.4・16 小節のブレイク 0.15)。山 2〜3 つ (Two 0.3・Three 0.35・Early 0.2・Rising 0.15)、ダブルドロップ 0.35、
  ドロップ直前の無音 0.3、落ちサビ 0.1。フェイクドロップは 0 (ハーフタイムを置かない)。
- イントロはほぼ必ず置く (無し 0.03・8 小節 0.77・16 小節 0.2)。ドラムから積む入りが主 (0.45)。アウトロはビートだけ (0.4)。
- 展開はリフのカットオフ・ステップ型 LFO の深さ・アルペジオの出入りで進む (7 章)。

## 3. コード進行

- 1 和音のペダルが主 (`1 | 1 | 1 | 1`)。主音から最初に離れる先は VII (6.3 のセットアップのベースの理由)。その後に VI・iv・III へ。
  フリギアは 1 → ♭2 の往復、ミクソリディアは 1 ↔ ♭VII。
- 彩りは `hook_colors` 0.4 (ドリアの IV・借用の iv・副次ドミナント)。共通の `harmony_variety_and_clashes` の彩り 3 種のため。
- ビルドの型: tonic pedal・hold・drop loop・short loop・descending (accel は使わない。9.2)。
- 和音のトラック (`chords`) は 2 小節に 1 発の短いスタブ `ht_stab` (`[1 4 8]` = 根音・4 度・オクターブの空虚な響き) と、ドロップの山の頭の 1 発。

## 4. ドラム

- キット `techno` (crates/core は触っていない)。**キックは `tracks` でチェーンに足して硬くする**: `drive` (6〜7、mix 0.6) → `hardclip` (drive 1.5・
  ceiling 0.6) → EQ (3 kHz +6 dB)。音量は 0.65 倍 (クリップで平らになる分)。音程は主音に合わせる (`KickTune::Root`)。
- **ランブルは全曲** (peaktime は 6 / 10 曲): 長いキックのリバーブの残響だけ (幅 0) → `drive` 3.0 (mix 0.8) → EQ (hp 32・lp 140〜180・70 Hz +2) →
  キックで深くダッキング。大きさは peaktime と同じ基準 (`peaktime::level_rumble`、−27 dBFS)。上げると中央の低域が増えて曲の Side / Mid が足りない。
- ハット: ドロップは 16 分のハット + **裏のオープンハットを固定** (`drums` の 4 番目 `OFF`)、ハットは明るく (`hat_tone` 0.7・lp 15 kHz)。
  2・4 拍のクラップ。パーカッションは 8 分のライド・低いリム・短い低いタム。ゴーストキック (パッドのポンプ) あり。ストレート。

## 5. ベースライン

- 低域の芯はランブル。ベースは `techno_bass` (ローパス 260 Hz、音量 0.18、弱い歪み) の 16 分のローリング: `bass_roll16` ×2・`bass_off16`・
  `bass_tech_roll`。4 分間隔の型 (`bass_rev`・`bass_off`) は `bass_pattern_distribution` の「4 分だけの小節」が 43 % になったので外した。

## 6. メロディ / リード

### 6.1 主題 (リフ)

- 主題はリフ (主旋律の無いジャンルの扱い)。型 `HARD`: 16 分の 3+3+2 や裏の食いを混ぜた 1 小節の型 (音数 3〜6)、音域は主音の 1 つ下から 6 度
  (`lo` −2・`hi` 5)、2 小節単位、拍の頭の 8 分以上の音を 1 つは入れる。リフの音色は 7.1。
- `lead` は 2 声 (共通の `lead_harmony` のため)。ハモリの音色は同じ。

### 6.2 ほか

- 鍵盤 (`techno_keys`) がブレイクの主題・予告、最後のドロップのオクターブ上の重ねは `techno_pluck` / `techno_fm_pluck`、ビルドのロングトーンは `techno_vox`。

### 6.3 セットアップのベースと進行

- 共通の `setup_bass_leads_into_next` は「セットアップのベースが予告する 2 つ目の根音 (次の 16 小節で主音と違う最初の根音) から、次の頭の主音へ順次で
  戻る」ことを見る。イントロ無しで 8 小節のヴァース (1 和音のペダル) の直後にビルドが来ると、2 つ目の根音がビルドの IV・VI になって落ちた (seed 40・73)。
  イントロをほぼ必ず置き、進行の最初に離れる先を VII にし、ビルドの accel を descending にした。

## 7. 音色・編成

### 7.1 リフ (`lead`)

| 候補 (専用の乱数 `preset:hard-techno`) | 音量 | 歪み |
|---|---:|---:|
| `techno_stab` (レイヴのスタブ) | 0.26 | 3.5 |
| `hard_hoover` (フーバー) | 0.17 | 2.5 |
| `techno_lead` (パルスのリード) | 0.24 | 3.0 |

- フーバー以外は短いエンベロープ (decay 0.25・sustain 0.3・release 0.1) とユニゾン 3 (detune 0.12・spread 0.8)。レゾナンス 0.35 以上。
- チェーン: EQ (hp 180、2.5 kHz +2) → `drive` (歪み × 0.85〜1.15、mix 0.55) → 左右逆相のコーラス (mix 0.65) → EQ (lp 11 kHz、400 Hz −2) →
  サイドチェイン → ディレイ → 薄いリバーブ。303 は使わない (acid-techno との差)。

### 7.2 ステップ型 LFO (共通の部品 `sound::step`、関数は書き換えていない)

- `step::apply(&mut s, &mut Rng::new(seed, "step:lead"), 1.0, 0.2)`: 16 分の段でカットオフ (1 oct)・レゾナンス (0.2)。
- **歪みの 16 分の刻み**: 同じ段の値で `ModRoute { Step, Amp, 0.5 }` を足す (歪みの前の音量 = 歪みの掛かり)。番号はカットオフ・レゾナンスの次。
- 深さ (`Hooks::mixed` で `mods.<i>.depth` を 3 本まとめて): ドロップ (と Riff) で全開 + カットオフ 2600 Hz、ビルドで 0 → 全開のランプ + 700 →
  2600 Hz の掃引、ほかは 0 (刻まない) + 1200 Hz。

### 7.3 ほか

- アルペジオ (`techno_fm_pluck` / `techno_pluck` / `techno_perc_stab`): ヴァースの後半 (600 → 1800 Hz) とドロップの頭から (1500 → 5000 Hz)。
  ビルドには置かない (ドロップより密になるため)。左右に振る (Notepan 1.0)。
- パッド (`techno_drone` / `techno_pulse_drone`、0.1、幅 2.0)、スタブ (`techno_stab` / `techno_perc_stab`、歪み 2.0、幅 2.0)、鍵盤 (幅 2.0)。
- プリセット・キット・音源の WASM は足していない。共通の `hardclip` プラグインを electro_house.rs と同じ書き方で使う。

## 8. 単調さ回避

- 曲ごと: BPM、スケール、リフの音色 (3 種) と歪みの量、ステップ型 LFO の段の型、キックの歪みの量、ランブルの残響の長さとローパス、ディレイの長さ、
  ベースの型、アルペジオ・パッド・スタブの音色、構成。
- 固定のパート: ランブル (`Kick/Techno` 100 %。ジャンルの顔)、シェイカー・`vox` (100 %、peaktime と同じ作り)。

## 9. 検証と実測

(2026-12-15、main 7cabc68 + この枝、Apple M4)

### 9.1 検査

- 作曲だけ: `IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render` (共通の検査すべてと
  `hard_techno_shape`)。描画: `IBGM_GENRES=hard-techno ... tests::render` (`hard_techno_loudness` と共通の描画の検査)。
- `hard_techno_shape` (20 曲): 145〜155 BPM、2:00〜5:00、転調しない、同じ seed で同じ譜面。キック・ランブル・リフに `drive`、リフは 303 でなく
  ステップの変調 3 本 (カットオフ・レゾナンス・音量)。8 小節以下の区切りの割合が peaktime + 0.1 より大きい。実測: **0.52 (peaktime 0.25)**、
  最初のドロップ 35.4 小節目 (peaktime 36.2)。
- `hard_techno_loudness` (seed 1〜12): RMS −15.4〜−14.0 dBFS、peak −1.0、モノラル化 −0.34〜−0.83 dB、ばらつき 1.43 dB (`master_volume` 1.2)。
- 共通の描画の検査の値: `master_highs` 4–22k −14.0 / −15.0 / −13.6 dB (seed 1〜3)、`stereo_width_and_mono` S/M −10.5 dB 以上。
- `LIMITS`: `minor_max` 1.0 だけ (暗いジャンルの例外)。

### 9.2 共通の検査で直したこと (どれも例外を足さずにジャンルの値で)

| 落ちた検査 | 原因 | 直し方 |
|---|---|---|
| `harmony_variety_and_clashes` (彩り 2 種) | 1 和音のペダルばかり | `hook_colors` 0.4、III への進行 |
| `bass_pattern_distribution` (4 分だけの小節 43 %) | `bass_rev`・`bass_off` | 16 分のローリングの型に |
| `melody_quality` (ビルドがドロップより密) | ビルドのアルペジオ | `build_arp` false、アルペジオをドロップの頭から |
| `build_progressions` (根音の列 24) | 進行が少ない | 短調の進行 8 つ |
| `climax_alignment` | 同上 (ビルドが密) | 同上 |
| `setup_bass_leads_into_next` (seed 40・73) | 6.3 | イントロをほぼ必ず・VII が先・descending |
| `wind_chime_is_smooth` (上りのチャイムが無い) | 落ちサビが無い | `quiet` 0.1 |
| `stereo_width_and_mono` (S/M −13.1 dB) | 主役のリフ・キック・ランブル・ベースが中央 | リフのユニゾンと逆相のコーラス、パッド・スタブ・鍵盤の幅 2.0、アルペジオを振る |
| `master_highs` (4–22k −16.6 dB) | 低域が大きい | キック 0.7 倍・ベース 0.18、ハットを明るく |
| `lead_stands_out` (パッドがリフの 3.2 dB 下) | パッドが大きい | パッド 0.1 |

### 9.3 計測

**区別** (`genre_character_report`、`CHARACTER_SEEDS=30`。いちばん近い既存ジャンルは peaktime、acid-techno も並べる。値は一致の確率 %):

| 次元 | hard-techno 内 | peaktime と | 比 | acid-techno と | 比 |
|---|---:|---:|---:|---:|---:|
| 主題のリズムの型の素材の共有数 | 9 | 0 | 0.00 ○ | 0 | 0.00 ○ |
| 主題のリズム (1 小節) | 4 | 0 | 0.00 ○ | 0 | 0.00 ○ |
| 主題の頭 2 拍のリズム | 9 | 0 | 0.00 ○ | 4 | 0.44 ○ |
| 山と谷の交替 | 36 | 0 | 0.00 ○ | 0 | 0.00 ○ |
| 構成 (長さ付き) | 1 | 0 | 0.00 ○ | 0 | 0.00 ○ |
| 構成の骨格 | 7 | 0 | 0.00 ○ | 0 | 0.00 ○ |
| 主題の開始 | 37 | 24 | 0.65 ○ | 44 | 1.19 |
| 主題の輪郭の上下 | 3 | 2 | 0.67 ○ | 3 | 1.00 |
| 編成の重なり: build | 93 | 72 | 0.77 ○ | 71 | 0.76 ○ |
| 編成の重なり: verse | 95 | 76 | 0.80 | 81 | 0.85 |
| 主題の反復の構造 | 19 | 16 | 0.84 | 10 | 0.53 ○ |
| 編成の重なり: drop | 96 | 85 | 0.89 | 89 | 0.93 |
| フレーズ末の向き | 13 | 12 | 0.92 | 16 | 1.23 |
| 編成の重なり: break | 94 | 92 | 0.98 | 88 | 0.94 |
| 主題の音色トラック | 100 | 100 | 1.00 | 100 | 1.00 |

0.8 倍未満の次元は peaktime と 9 つ、acid-techno と 8 つ (基準は 3 つ以上)。

**決め手** (`genre_sound_report`、`GS_SEEDS=10`・`GS_MIX=3`。単体はキック 1 発 / 同じフレーズのソロ):

| | hard-techno | peaktime | acid-techno |
|---|---|---|---|
| テンポ | 145〜155 | 124〜132 | 130〜138 |
| キック単体 <120 / 500 / 2k / 8k / > (dB) | −1 / −7 / −16 / **−23** / −34 | −2 / −5 / −16 / −29 / −30 | −2 / −5 / −18 / −30 / −30 |
| キックの重心 | 90 Hz | 108 Hz | 99 Hz |
| ランブル | 10 / 10 曲 (歪み 3.0) | 6 / 10 曲 (歪み無し) | 無し |
| リフの音源 | `techno_stab` 6・`hard_hoover` 2・`techno_lead` 2 (歪み・ステップ) | `techno_lead` 5・`techno_stab` 5 | `techno_acid` 10 |
| リフの単体の帯域 | −34 / −14 / −1 / −7 / −25 (スタブ) | −53 / −12 / −1 / −9 / −28 (スタブ) | −43 / −14 / −1 / −7 / −20 |
| オープンハットの型 | `offbeat` だけ | `offbeat` 2/3・`ohat_24` 1/3 | 同じ (peaktime と) |

キックの 2〜8 kHz が peaktime より 6 dB 大きい (歪みとクリップの倍音)。リフのスタブは歪みで 120 Hz 以下〜2 kHz と 8 kHz 以上が peaktime より
大きい (−34 / −25 と −53 / −28)。

**音色の偏り** (`preset_census`、30 曲): `rumble`・`shaker`・`vox` が 100 % (8 章の固定のパート)、`lead2` 60 %、`lead` 57 %
(`techno_lead` 17・`hard_hoover` 7・`techno_stab` 6)、ほかは 53 % 以下。`lead` は専用の乱数の系列に分けると 40 % になるが、seed 1〜12 の音量の
ばらつきが 1.69 dB (基準 1.5) になったので今の系列のまま。

**繋ぎ**: `mix` (hard-techno seed 16 (146) → peaktime seed 1 (132)、その逆) の `long_mix --excerpt 8`: 138.6 BPM に揃えて NaN 0・拍ずれ 0.00 ms。
テンポの離れた組 (seed 3 同士、151 / 127) は reverb_out になる (NaN 0)。`play --device null --stop-after 3 --genre hard-techno,peaktime`:
underrun 0 (5 曲を保存: hard-techno 3・peaktime 2。繋ぎは long_mix 2・scratch 1)。

### 9.4 聴きどころ

- seed 1 (151 BPM、A フリギア、`hard_hoover`): 17 小節からのドロップ 1 (リフが 2600 Hz で開いて 16 分で刻む)、49 小節の 8 小節のビルド
  (刻みが 0 から開く) → 57 小節のドロップ 2。1 ↔ ♭2 の往復。
- seed 2 (148 BPM、A フリギア、`techno_stab`): 41 小節のドロップ 1 → 57 小節の 16 小節のブレイク (キックとランブルが抜ける) → 81 小節のドロップ 2、
  105 小節の無音 1 拍のビルド → 113・129 小節のダブルドロップ。
- seed 4 (152 BPM、D フリギア、`techno_lead`): 33 小節のドロップ 1、81 小節の 8 小節のブレイク → 89 小節のビルド → 97 小節のドロップ 3。

## 10. 出典

- docs/new_genres.md N3.8 の [E2] (区切りは 8 小節以内・歪んだキック・鋭い裏のハット・最小限のパーカッション・不協和なシンセ)・[F1] (ランブルキック、
  テンポではなく歪みがジャンルを決める)。
