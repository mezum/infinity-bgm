# Detroit Techno (`detroit-techno`) の作曲ルール

docs/new_genres.md N3.12・N4.8 の案を出発点に、実装の値で直したもの (2026-12-15)。

- 実装: `crates/compose/src/compose/genre/detroit_techno.rs` (`seed_salt`: 26、別名 `detroittechno`、系統 `Group::Techno`)
- テストと基準: `crates/compose/src/compose/tests/genre/detroit_techno.rs`、曲全体を描画するテストは `tests/render/genre/detroit_techno.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/detroit-techno.txt`
- 土台: peaktime.rs (漸進型の構成・`tracks` で全トラックを作る形・テクノのキット)、deephouse.rs (9 度の和音の扱い)。主題の型の数値は tech_house.rs (共通の検査を例外なしで通る形)
- 共通の部品 (このジャンルで作り、minimal-techno などが借りる): `detroit_techno::safe_ninths`・`RIDES` (7 章)

## 1. テンポ・拍子・キー

- 122〜130 BPM (中央 126)、4/4。peaktime・deephouse・tech-house・pianohouse・proghouse と ±3 BPM で重なり、重ねる繋ぎの相手になる。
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
- `detroit_techno_shape` (20 曲): 122〜130 BPM、2:00〜5:00、転調しない、同じ seed で同じ譜面。4 音以上の和音が曲の 6 割以上の小節で鳴り、和音の 5 割以上が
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

## 10. 出典

- docs/new_genres.md N10 の [S1] (シンコペーションした和音、ストリングスのスタブ、808・909・DMX、ファンキーなシーケンスのベース)・[W11] (909 が中心、ファンクと未来主義)。
