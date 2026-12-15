# UK Hardcore (`uk-hardcore`) の作曲ルール

- 実装: `crates/compose/src/compose/genre/uk_hardcore.rs` (`seed_salt`: 28、`Genre::UkHardcore`、系統 `Group::Hardcore`)。
  別名 `ukhardcore`
- テストと基準: `crates/compose/src/compose/tests/genre/uk_hardcore.rs`、曲全体を描画するテストは `tests/render/genre/uk_hardcore.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/uk-hardcore.txt`
- 仕様の案: docs/new_genres.md N3.14・N4.1。ユーザーの決定: happy hardcore と UK hardcore は両方作って**はっきり離す**、
  ハーフタイムはフェイクドロップだけ、フォルマント (声) は作らない、ブレイクは最大 16 小節、id はハイフン入りが正式名

## 1. テンポ・拍子・キー

- BPM 168〜176 (中央 172)。[確] 約 170 [T1]。4/4。重ねる繋ぎ (±3 BPM) の相手は happy-hardcore (166〜176)・jcore (164〜174)・
  gabber (175〜190) の下端。
- スケール: 短調 0.6・長調 0.3・ドリア 0.1 (短調系 7 割。happy-hardcore は長調 8 割)。明るさの設定では Lydian / Major / Mixolydian /
  Dorian / Minor を残す。
- 転調: 最後のドロップの前で半音 / 全音上げる (`Lift::Chance(0.25)`、happy-hardcore の 0.4 より少なく)。一時転調はしない。

## 2. 曲構成

- `Family::Dance`、`Shape::DropBreak` (happy-hardcore は歌もの型 `Song`)。
- 山: Two 0.3・Three 0.15・Rising 0.1・Epic 0.45 (長い溜めが主)。谷は **16 小節のブレイクダウン 0.8**・8 小節 0.2 (最大 16。
  `break32` 無し)。ブレイクはキック無しでパッドと主題の提示 (`keys`)。
- ビルドは 16 小節が多め (`build16` 0.5)、ギャップの埋めはスネアロール 0.6・吸い込み 0.3・キック 0.1、長いライザー
  (`long_rev` 16 小節 0.5)・リバースシンバル 0.8・アップリフター。
- フェイクドロップ 0.15 (ハーフタイムはここだけ)。イントロ / アウトロは DJ 用のビートだけの型 (DrumsFirst・BeatOnly) を 4 割。

## 3. コード進行

- 短調: i–VI–III–VII、VI–VII–i、i–VII–VI–VII、VI–iv–i–VII (トランス寄りの循環)。長調: vi–IV–I–V、I–V–vi–IV、IV–I–V–vi。
- 色付けは借用の bVI-bVII 0.4・副属和音 0.3・ドリアの IV 0.3。ビルドの型は 1 つが 3 割を超えないよう均す (`build_progressions`。
  drop loop は重み 0.2 で 31 % 出たので 0.1 に)。

## 4. ドラム

- キット `hardcore` (happy-hardcore と同じ)。キックは主音に合わせる (`KickTune::Root(33.3)`、終点 56 Hz)。
- **キックを硬く歪ませる** (`mixed`): ハードクリップ (drive 3.5・ceiling 0.5・bias 0.08。rawstyle と gabber の間) → EQ
  (150 Hz +2 dB・4 kHz +6 dB)。happy-hardcore はキットのまま (クリップ無し)。
- 4 つ打ちだけ (ブレイクビーツの型は使わない)。16 分 / 8 分のハット、裏のオープンハット (`ohat_vol` 0.17)、2・4 拍のクラップ。
- キックの音程はドロップで動かさない (gabber の `kick_pitch` は借りていない。9 章の「仮に決めた点」)。

## 5. ベースライン

- 拍の裏で膨らんで切れるリバースベース風 (`bass_rev2`)・8 分裏のオクターブ跳躍 (`bass_off_oct`、ドンク寄り)・ローリング (`bass_roll`)。
  音色は Reese を長い立ち上がり (60 ms) + ハードクリップ (euphoric の作りを値を変えて)、1 オクターブ下のサインを少し。
- `bass_off16` は使わない (gabber・happy-hardcore の主の型で、`bass_pattern_distribution` の分布の差 0.3 を割った)。

## 6. メロディ / リード

- 歌える線のアンセム (`UK`): 1 小節 3〜6 音、4 分・2 分・付点 8 分の長めの音価、輪郭は上向き (Rise 2 / Arch 1)、問いと答え 0.7。
  2 小節の句を 4 つ組 (Same–Seq–Same–Tail など) で返す。happy-hardcore の `HAPPY` (8 分が主、2 つ組) とリズムの型を共有しない。
- リード: `Supersaw` 0.5 / `TranceLead` 0.35 / `HardHoover` 0.15 (専用の乱数 `uk-lead`)。軽い Drive とホール。
- lead2: 細いスーパーソー (ユニゾン 5) を 1 オクターブ上に。主旋律の層は足さない (`lead_layers` None)。

## 7. 音色・編成

| トラック | 音色 | 役 |
|---|---|---|
| lead | `supersaw` / `trance_lead` / `hard_hoover` | **主役のアンセム** |
| lead2 | `supersaw` (ユニゾン 5) | オクターブ上の重ね |
| chords | `supersaw` (ユニゾン 7) | ドロップの和音: 2 分の再打 `uk_saw_hold` / 3+3+2 の付点 4 分 `uk_saw_332`。**ピアノのスタブは置かない** |
| keys | 柔らかい `supersaw` 0.55 / `string_legato` 0.45 | ブレイクの主題の提示 (ピアノは使わない) |
| bass | `reese` + ハードクリップ | 裏のリバースベース / ドンク |
| pad・pad2 | `warm_pad` / `pad`・`air_pad` | ブレイクの面・ドロップの下 |
| arp | `trance_pluck` / `pluck` | ヴァース後半・ドロップ後半 |
| vox | `choir_pad` | ビルドのロングトーン |

新しい音源・キットは足していない (crates/core・WASM は触っていない)。スーパーソーのユニゾンは 7 まで (描画の負荷。N7 #11)。

借りた部品: rawstyle の `hardclip`、happy-hardcore のキット hardcore・`HardHoover`、euphoric のリバースベースと supersaw の和音の作り
(値を変えて写した)。ほかのジャンルのファイルは書き換えていない。

## 8. 単調さ回避

曲ごとに変わるもの: リード (3 種)、鍵盤 (2 種)、パッド (2 種)、アルペジオ (2 種)、ベースのカットオフ、ベースの型 (3 種)、和音の型 (2 種)、
構成 (山の数・谷・フェイク・ダブルドロップ)、転調の有無。固定のもの: chords の `supersaw` (決め手)、キット hardcore、vox。

## 9. 検証と実測

作業中の検査: 作曲だけ `IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render`、
描画は `IBGM_GENRES=uk-hardcore ... tests::render`。

基準 (`LIMITS`): `minor_max` 0.8 (短調系の重み 0.7 に余裕。暗いジャンルの例外)。キックの `kick_punch` の基準は置かない (既定)。

ジャンル専用のテスト (`tests/genre/uk_hardcore.rs`):

- `uk_hardcore_shape` (20 曲): BPM・長さ・8 小節単位、ブレイクは 16 小節まで、キックはキット hardcore + hardclip、ブレイクビーツの型が無い、
  ピアノの音色を使わない、lead がスーパーソー / トランスのリード / フーバー、本当のドロップに lead と chords、ブレイクのある曲 9 割以上、
  同じ seed で同じ譜面、譜面の往復。
- `uk_hardcore_character` (30 曲、happy-hardcore・jcore・gabber と): 下の決め手の表。

描画 (`tests/render/genre/uk_hardcore.rs`、2026-12-15、Apple M4):

- `uk_hardcore_loudness` (seed 1〜12): RMS -15.55〜-14.76 dBFS (平均 -15.05)、peak -1.00 dBFS、モノラル化 -0.32〜-0.50 dB、ばらつき 0.79 dB。
  `master_volume` 1.12。キックの高域を上げるとリミッタが早く効き、0.93 → 1.12 に上げても RMS は 0.4 dB しか上がらない。
- `uk_hardcore_kick_bite` (seed 1・2): キックのトラックだけを描画した 2〜8 kHz のエネルギーの割合 (マスターは 12 dB 下げる):
  **uk -14.4 / -15.0 dB、happy-hardcore -17.8 / -20.6 dB** (+3.4 / +5.6 dB。基準 +2.5)。ハードクリップだけでは低域が増えて
  割合は下がる (-20.0 dB) ので、2 kHz の高域の持ち上げ (+10 dB) が要る。
- `master_highs`: 4〜22 kHz -12.6 / -13.3 / -14.1 dB (seed 1〜3)。`stereo_width_and_mono` は通る (幅を chords 2.0・lead2 2.1・pad 1.9・
  keys 1.8 に広げた後。前は S/M -10.7 dB で落ちた)。

繋ぎ (`mix --transition long_mix --excerpt 8`、seed 3 の happy-hardcore 173 BPM と uk-hardcore 170 BPM、前後両方): NaN 0・拍ずれ 0.00 ms・
無音 0 秒。`play --device null --stop-after 3 --genre uk-hardcore,happy-hardcore`: underrun 0 (filter_sweep・roll の繋ぎ)。

聴きどころ: seed 1 (176 BPM) の 73〜88 小節の 16 小節のブレイク (パッド + 主題) → 89 小節のビルド → 97 小節の最後のドロップ、
seed 1 の 17〜24 小節のビルドと 25 小節の最初のドロップ (キックの硬さ・スーパーソーの和音)、seed 3 (170 BPM) の 41 小節のドロップ。

### 区別の計測 (いちばん近い happy-hardcore と。30 曲 / ジャンル)

決め手 (`uk_hardcore_character`、30 曲の平均):

| | uk-hardcore | happy-hardcore | jcore | gabber |
|---|---:|---:|---:|---:|
| 短調系の割合 | 0.93 | 0.17 | 0.47 | 1.00 |
| ブレイクの小節数 / 曲 | 18.9 | 13.3 | 10.7 | 9.1 |
| ドロップの主旋律の平均の音価 (拍) | 1.15 | 0.74 | 0.48 | 0.91 |
| ブレイクビーツの型のある曲 | 0.00 | 0.00 | 0.77 | 0.00 |
| キックの 2〜8 kHz (描画、seed 1・2) | -14.4 / -15.0 | -17.8 / -20.6 | – | – |
| ピアノの音色 | 無し | chords・keys | – | keys |

短調系の割合は重み (0.7) より高い (既定の明るさ設定の選び方で短調側に寄る。`mood_limits` の 200 曲・全明るさでは 0.8 以下で通る)。

`genre_character_report` (CHARACTER_SEEDS=30) の一致の確率 (%)。基準「happy-hardcore との一致 < ジャンル内 × 0.8」は **9 次元で満たす**:

| 次元 | uk 内 | uk–happy | 比 | uk–jcore | uk–gabber | 基準 (happy) |
|---|---:|---:|---:|---:|---:|---|
| 主題のリズムの型の素材 (cells + tails の共有数) | 9 | 1 | 0.11 | 0 | 0 | 満たす |
| 主題のリズム (1 小節) | 6 | 0 | 0.00 | 0 | 2 | 満たす |
| 構成の骨格 | 12 | 1 | 0.08 | 0 | 6 | 満たす |
| 山と谷の交替 | 44 | 13 | 0.30 | 7 | 34 | 満たす |
| 主題の頭 2 拍のリズム | 12 | 7 | 0.58 | 0 | 10 | 満たす |
| 編成の重なり: break (Jaccard) | 100 | 63 | 0.63 | 64 | 67 | 満たす |
| 主題の反復の構造 | 16 | 11 | 0.69 | 18 | 21 | 満たす |
| 編成の重なり: build | 95 | 75 | 0.79 | 76 | 90 | 満たす (境目) |
| フレーズ末の向き | 24 | 19 | 0.79 | 20 | 11 | 満たす (境目) |
| 編成の重なり: verse | 89 | 72 | 0.81 | 74 | 89 | 満たさない |
| 編成の重なり: drop | 87 | 84 | 0.97 | 88 | 68 | 満たさない |
| 主題の開始 | 54 | 54 | 1.00 | 60 | 42 | 満たさない |

数値の指標 (uk / happy / jcore / gabber): 音数 / 小節 3.5 / 5.4 / 8.3 / 3.8、ブレイク % 15.2 / 12.0 / 10.9 / 7.9、ビルド % 22.8 / 15.5 / 15.2 / 21.7、
跳躍 45.1 / 27.3 / 23.0 / 36.3 %、拍またぎ 21.9 / 5.0 / 12.2 / 15.2 %。構成の骨格の一致は uplifting と 11 % (土台が近い。テンポは +30)。

`preset_census` (30 曲): lead は `supersaw` 43 % / `trance_lead` 40 % / `hard_hoover` 17 %、keys は `string_legato` 57 % / `supersaw` 43 %、
pad 60 / 40 %、arp 60 / 40 %。固定 (100 %) は chords の `supersaw` (決め手)、bass の `reese` (裏のリバースベースの音色)、lead2 (細い
スーパーソー)・pad2 (`air_pad`)・vox (`choir_pad`) (脇役。値は曲ごとに変わらない)。

共通の検査で直した点: 山の型を 4 種に (`form_energy_curve`。Rising 0.1 を足す)、主旋律の音域を 2 オクターブ以内に (`melody_quality`。
`hi` 8 → 7・`p_oct` 0.12 → 0.08)、ベースの型の分布を gabber・rawstyle から離す (`bass_pattern_distribution` の差 0.3。`bass_off16` を外し
`bass_off_oct`・`bass_roll` を入れる。4 分間隔だけの型は 1 つまで)、ビルドの型の偏り (`build_progressions`。drop loop 0.2 → 0.1)、
横の広がり (`stereo_width_and_mono`)。

仮に決めた点: gabber の `kick_pitch` (ドロップでキックの音程を拍ごとに動かす) は借りなかった (UK hardcore はベースが別にあり、
サビ前の転調 (`Lift`) と `kick_pitch` の主音の固定が合わないため)。キックは主音に合わせるだけ。

## 10. 出典

docs/new_genres.md N10 の [T1] (Toucan Music: UK hardcore)・[W3] (Wikipedia: Happy hardcore)・[R1]。
