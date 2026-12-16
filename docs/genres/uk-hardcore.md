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

- 主は 8 分裏のオクターブ跳躍 (`bass_off_oct`、ドンク寄り)・16 分のローリング (`bass_roll`)・16 分の裏の 2 連 (`bass_techno`)。拍の裏で
  膨らむリバースベース風 (`bass_rev2`) は 1〜2 割 (ヴァース・2 回目以降のドロップの密な型・イントロだけ。12.2 のユーザーの仕様)。
  音色は Reese を短い立ち上がり (15 ms。12.2 の前は 60 ms) + ハードクリップ (euphoric の作りを値を変えて)、1 オクターブ下のサインを少し。
- `bass_off16` は使わない (gabber・happy-hardcore の主の型で、`bass_pattern_distribution` の分布の差 0.3 を割った)。

## 6. メロディ / リード

- 歌える線のアンセム (`UK`): 1 小節 3〜6 音、4 分・2 分・付点 8 分の長めの音価、輪郭は上向き (Rise 2 / Arch 1)、問いと答え 0.7。
  2 小節の句を 4 つ組 (Same–Seq–Same–Tail など) で返す。happy-hardcore の `HAPPY` (8 分が主、2 つ組) とリズムの型を共有しない。
- リード: `Supersaw` 0.5 / `TranceLead` 0.35 (専用の乱数 `uk-lead`)。軽い Drive とホール。フーバーは使わない (11 章)。
- lead2: 細いスーパーソー (ユニゾン 5) を 1 オクターブ上に。主旋律の層は足さない (`lead_layers` None)。

## 7. 音色・編成

| トラック | 音色 | 役 |
|---|---|---|
| lead | `supersaw` / `trance_lead` | **主役のアンセム** |
| lead2 | `supersaw` (ユニゾン 5) | オクターブ上の重ね |
| chords | `supersaw` (ユニゾン 7) | ドロップの和音: 2 分の再打 `uk_saw_hold` / 3+3+2 の付点 4 分 `uk_saw_332`。**ピアノのスタブは置かない** |
| keys | 柔らかい `supersaw` 0.55 / `string_legato` 0.45 | ブレイクの主題の提示 (ピアノは使わない) |
| bass | `reese` + ハードクリップ | 8 分裏のオクターブ・16 分のローリング (リバースベース風は 1〜2 割) |
| pad・pad2 | `warm_pad` / `pad`・`air_pad` | ブレイクの面・ドロップの下 |
| arp | `trance_pluck` / `pluck` | ヴァース後半・ドロップ後半 |
| vox | `choir_pad` | ビルドのロングトーン |

新しい音源・キットは足していない (crates/core・WASM は触っていない)。スーパーソーのユニゾンは 7 まで (描画の負荷。N7 #11)。

借りた部品: rawstyle の `hardclip`、happy-hardcore のキット hardcore、euphoric のリバースベースと supersaw の和音の作り
(値を変えて写した)。ほかのジャンルのファイルは書き換えていない。

## 8. 単調さ回避

曲ごとに変わるもの: リード (2 種)、鍵盤 (2 種)、パッド (2 種)、アルペジオ (2 種)、ベースのカットオフ、ベースの型 (3 種)、和音の型 (2 種)、
構成 (山の数・谷・フェイク・ダブルドロップ)、転調の有無。固定のもの: chords の `supersaw` (決め手)、キット hardcore、vox。

## 9. 検証と実測

作業中の検査: 作曲だけ `IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render`、
描画は `IBGM_GENRES=uk-hardcore ... tests::render`。

基準 (`LIMITS`): `minor_max` 0.8 (短調系の重み 0.7 に余裕。暗いジャンルの例外)。キックの `kick_punch` の基準は置かない (既定)。

ジャンル専用のテスト (`tests/genre/uk_hardcore.rs`):

- `uk_hardcore_shape` (20 曲): BPM・長さ・8 小節単位、ブレイクは 16 小節まで、キックはキット hardcore + hardclip、ブレイクビーツの型が無い、
  ピアノの音色を使わない、lead がスーパーソー / トランスのリード、本当のドロップに lead と chords、ブレイクのある曲 9 割以上、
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

`preset_census` (30 曲、11 章の直しの前。直した後はフーバー 0 %): lead は `supersaw` 43 % / `trance_lead` 40 % / `hard_hoover` 17 %、keys は `string_legato` 57 % / `supersaw` 43 %、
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

## 11. 本場との照合 (2026-12-16)

ユーザーの指摘 (本場の曲と比べてジャンルに沿っていないものが多い。雰囲気でなく作り方を調べ、憶測で組まない) を受けて、制作の解説・
百科事典・歴史の記事・サンプルパックの説明を調べ (11.1)、いまの出力を数え (11.2)、差を直した (11.3)。手順は tech-house の 10 章・
gabber の 11 章・happy-hardcore の 11 章と同じ。年代の割り当て (uk-hardcore = 2000 年代以降、4 つ打ち・スーパーソー) は
docs/genres/happy-hardcore.md 12 章のユーザーの仕様 [HH12] を正とし、ウェブの調査で上書きしない。

### 11.1 調査の要点

UK hardcore (2000 年代以降) に限った**制作の解説はほとんど見つからなかった**。数字まで書いた一次資料 (製作者の解説・インタビュー) は
無く、読めたのは歴史の記事 [U1] [U2] [U8] [U11]、happy hardcore 全般の制作の小技 [U3]、サンプルパックの説明 [U7]。melodigging [U5] [U6] は
数字が多いが生成記事らしく、**信頼度は低い**。[U9] [U10] は検索の抜粋だけ (本文を読めていない)。

**複数の出典で一致した点**

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | 170 前後 | [U1] 「supersaw trance synths playing uplifting melodies at 170bpm」、[U2] 「170 b.p.m.」(英国の曲)、[U7] 「Banging 170 Bpm Drumloops」、[U5] 165〜175 |
| 主役の音 | **トランスのスーパーソー**。トランスの要素が「レイヴのスタブと陽気な声」に代わった | [U1] 「the trance elements had replaced the rave stabs and cheesy vocals」、[HH12] 2000 年代以降の UK Hardcore や今の Happy Hardcore ではスーパーソーが定番、[U5] 「big supersaw leads」、[U6] 7〜9 声のスーパーソー・トランスのプラック・アルペジオ、[U8] 2000 年代のトランス |
| キック | 4 つ打ちの踏み鳴らす歪んだキック (909)。ブレイクビーツは減る / 無い | [U2] 「a stomping distorted 909 4/4 kick」「increasingly losing their breakbeats」、[U3] 少しずつ歪ませる (Hixxy・Scott Brown の例)、[HH12] 「ブレイクビーツがもっと少ない、あるいは全編四つ打ち」、[U4] 「later lost the breakbeats」 |
| ブレイク | トランス風のブレイクダウン (パッド・スーパーソー) → ライザー → ドロップ | [U1] 「trance elements had become a major feature」、[U5] 「trance-like breakdowns, dramatic risers」・パッド / スーパーソーのブレイク、[U6] パッド・合唱・ピアノかプラックの長いブレイク |
| 和音・パッドのダッキング | 旋律の層とベースをキックでサイドチェイン | [U6] 「Sidechain compression on all melodic layers keyed to the kick」、[U5] パッドとベースをキックの下に |

**1 つの出典だけの点**: ベースは「tight off-beat bass or rolling bassline」[U5] (生成記事らしい)・「fully resonant offbeat bass」(powerstomp、[U10] の
抜粋だけ)。ベースには別のしっかりした音とサインのサブ [U3] (happy hardcore 全般)。2 回目のブレイク / ドロップの組がよくある [U5]。
ブレイクビーツを戻した作り手もいる [U1] / パックに「break beat and trance influences」[U7] (仕様 [HH12] にある、少ないか全編四つ打ちという指定を優先)。
ピアノのリフで 90 年代を思わせることもある [U5]。

**食い違い**: 旋法 — 「Major keys are typical」[U5] / 「minor modes (Aeolian, Phrygian)」[U6] (どちらも生成記事らしい)。happy hardcore 全般は
「celebratory, upful」[U2]。

**未確認**: 主旋律の 1 小節の音数・リフの長さ・反復の周期、ピッチベンド、ベースの音色 (リバースベースか、オフビートの短い音か)、
ブレイクの小節数 (生成記事 [U6] の 32〜64 小節だけ。ユーザーの決定で最大 16)、ドロップの回数と長さ、ハット・ライド、
euphoric (hardstyle) との制作上の差 (「BPM だけの違いになることもある」という掲示板の書き込みの抜粋だけ)。

### 11.2 いまの出力との差 (30 曲。同じ指標で近いジャンルも。`uk_hardcore_source` の `--nocapture`)

| 指標 | 本場 (11.1) | uk 前 | **uk 後** | happy-hardcore | gabber | jcore | euphoric |
|---|---|---:|---:|---:|---:|---:|---:|
| **lead がフーバーの曲** | 無い (スーパーソーがレイヴの音に代わった) | **0.17** | **0.00** | 0.23 | 0.60 | 0.00 | 0.00 |
| lead がスーパーソー系 (`supersaw`・`trance_lead`) の曲 | 主 | 0.83 | **1.00** | 0.00 | 0.40 | 0.00 | 0.53 |
| ドロップで和音がスーパーソーの小節 | 主 | 1.00 | 1.00 | 0.00 | 0.00 | 0.00 | 1.00 |
| ドロップでキックが 4 つ打ちの小節 | 全編 4 つ打ち | 0.95 | 0.95 | 0.95 | 0.90 | 0.70 | 0.54 |
| ベースの発音 頭 / 8 分裏 / 16 分裏 | 裏 (1 件) | 0.00 / 0.50 / 0.50 | 同じ | 0.00 / 0.62 / 0.38 | 0.00 / 0.56 / 0.44 | 0.01 / 0.48 / 0.51 | 0.00 / 0.10 / 0.90 |
| ベースのうちキックと同じ拍 | (重ねない) | 0.01 | 0.01 | 0.01 | 0.01 | 0.09 | 0.04 |
| ベースのリバースベース風の型 (`bass_rev`) の小節 | (出典なし) | 0.46 | 0.46 | 0.00 | 0.31 | 0.00 | 0.87 |
| ドロップの主旋律の音数 / 小節・平均の音価 (拍) | (未確認) | 3.55・1.14 | 同じ | 5.42・0.74 | 3.83・0.91 | 8.30・0.48 | 4.46・0.90 |
| ドロップの主旋律の反復の周期 (小節) | (未確認) | 11.4 | 11.4 | 11.1 | 11.9 | 11.4 | 13.0 |
| ドロップの上モノの層 / 小節 | (未確認) | 5.20 | 5.20 | 5.12 | 2.64 | 5.12 | 5.17 |
| ブレイクの数 / 平均の長さ (小節) | トランス風のブレイク (長さは未確認) | 1.30 / 14.5 | 同じ | 1.67 / 8.0 | 0.93 / 7.7 | 1.33 / 7.5 | 0.87 / 12.5 |
| ブレイクでキックが鳴る割合 / パッドか鍵盤の鳴るブレイク | キック無し・パッド | 0.00 / 1.00 | 同じ | 0.03 / 1.00 | 0.00 / 0.77 | 0.18 / 0.93 | 0.00 / 0.80 |
| ドロップの前のスネアロール | ライザー・ビルド | 1.00 | 1.00 | 0.96 | 1.00 | 0.97 | 0.99 |
| 最初のドロップまで (小節)・ドロップの数・曲 (秒) | (未確認) | 42.7・2.8・193 | 同じ | 34.9・3.5・203 | 40.0・2.9・177 | 33.1・3.5・193 | 40.8・2.6・204 |
| 長調系の曲 (旋法) | 食い違い | 0.07 (短調 24・ドリア 4・長調 2) | 同じ | 0.83 | 0.00 | 0.53 | 0.23 |
| BPM | 170 前後 | 168〜176 | 同じ | 166〜176 | 175〜190 | 164〜174 | – |

外れ: ① **lead の 17 % がフーバー** (90 年代のレイヴ・gabber の音 = 隣のジャンルの音色。出典はトランスのスーパーソーが
レイヴの音に代わったと書き、ユーザーの仕様もスーパーソーを 2000 年代の定番とする)。ほか (BPM・4 つ打ちの歪んだキック・スーパーソーの和音・
キックの止まるパッドのブレイク・スネアロール・サイドチェイン) は合っている。ベースの音色・旋法・旋律の長さは出典が足りない (11.4)。

### 11.3 直した点

- **lead からフーバーを外した** (`LEADS`): `hard_hoover` 0.15 をやめ、`supersaw` 0.5 / `trance_lead` 0.35 だけに (重みの比は前と同じ。
  フーバー用の Chorus の分岐も消した)。乱数の系列 `uk-lead` は同じ (引く回数は変わらない。候補が減ったので選ばれる音色が変わる曲がある)。
  - 聴こえ方: 前はおよそ 6 曲に 1 曲、ドロップとビルドの主旋律がうねる太いフーバー (90 年代のレイヴの音) だった。直した後は全曲で、
    ドロップの主旋律がトランスの明るいスーパーソー (またはスーパーソー + 1 オクターブ下のトランスのリード) になり、ドロップの和音
    (スーパーソー) と同じ系統の音で揃う。ほかのセクション・パートは変わらない (譜面のダイジェストで変わったのは lead だけ)。
- 検査 `uk_hardcore_source` (30 曲、happy-hardcore・gabber・jcore・euphoric と同じ指標): lead がスーパーソー系 99 % 以上でフーバー 0
  (gabber は 5 割以上)、ドロップの和音のスーパーソー 95 % 以上 (happy-hardcore・gabber・jcore は 5 % 未満)、ドロップの 4 つ打ち 9 割以上
  (jcore は 0.8 未満)、ベースの拍の頭とキックと同じ拍が 5 % 以下、ブレイクにキックが無くパッドか鍵盤が 95 % 以上で鳴り、近い 3 つより長い、
  ドロップの前のスネアロール 9 割以上。`uk_hardcore_shape` の lead の条件からフーバーを外した。
- 音量 (直した後): 11.6 に。`genre_blurb` (アプリの説明文) は実態と変わらないので直していない。

### 11.4 直さなかった点と理由

- **ベースの音色と型** (Reese + 遅い立ち上がり + ハードクリップのリバースベース風 `bass_rev2` 46 %。euphoric の作りを写したもの):
  UK hardcore のベースの出典は「オフビートかローリング」[U5] (生成記事らしい) と powerstomp の「オフビートのベース」[U10] (抜粋だけ) だけで、
  リバースベースの出典は hardstyle・hard trance・Nu-NRG の文脈だけ [U9]。いまの型はどれも拍の頭に置かない (キックと重ねない。0 %) ので
  「裏」とは合っている。音色を変えるのは出典が増えてから (質問 1)。
- **旋法** (短調系 93 %): 出典が食い違う (どちらも生成記事)。happy-hardcore と分ける決め手 (`uk_hardcore_character`・`hardcore_eras_apart` の
  「長調系 uk < bh < hh」) でもあるので変えない (質問 2)。
- **ドロップの主旋律** (16 小節の長い主題、3.6 音 / 小節、反復なし): 出典は「uplifting melodies」[U1]・「bright melodic hooks」[U5] で、
  tech-house のような短いフックの反復を示す資料は無い。長さ・音数の数字は未確認 (質問 3)。
- **ブレイクビーツ**: [U1] [U7] は戻した作り手もいると書くが、ユーザーの仕様 [HH12] (少ない / 全編 4 つ打ち) と 3 ジャンルの区別
  (`hardcore_eras_apart` の「ブレイクビーツの曲 uk 0」) を優先。
- **ピアノ** (90 年代を思わせるリフ [U5]、ブレイクのピアノ [U6]): 生成記事だけ。12 章の割り当て (uk は触らない、レイヴ・スタブ 0) を優先 (質問 4)。
- **2 回目のブレイク / ドロップ** ([U5] だけ): いまはブレイク 1.3 個 / 曲・ドロップ 2.8 個。変えない。
- **ブレイクの長さ** ([U6] の 32〜64 小節): ユーザーの決定 (最大 16 小節) を残す。**調査と決定がぶつかった点**。
- 声ネタ: 声のフォルマント合成は作らない決定。

### 11.5 仮に決めた点

- `supersaw` 0.5 / `trance_lead` 0.35 の比 (正規化して約 6 : 4): 前の重みのまま。出典は「スーパーソー」までで、2 つの比は**憶測**。
- 検査のブレイクの条件「近い 3 つより長い」: 出典は「トランス風のブレイク」まで。長さの数字は無い (前の `uk_hardcore_character` と同じ考え)。

### 11.6 音量 (直した後)

描画のテスト (`IBGM_GENRES=uk-hardcore ... tests::render`、LAN のコンテナ、40 本すべて通る):

- `uk_hardcore_loudness` (seed 1〜12): RMS -15.57〜-14.79 dBFS、peak -1.00 dBFS、モノラル化 -0.33〜-0.49 dB、ばらつき 0.78 dB
  (前は -15.55〜-14.76・ばらつき 0.79 dB。`master_volume` 1.12 は変えていない)。
- `master_highs`: 4〜22 kHz -12.6 / -13.3 / -14.1 dB (seed 1〜3。前と同じ)。`uk_hardcore_kick_bite`・`stereo_width_and_mono` も通る。

### 11.7 ユーザーへの質問の案 (回答済み: 12 章)

1. ベース: UK ハードコアのドロップのベースは、キックの間で「ブォン」と膨らむリバースベース (hardstyle 寄り) と、裏拍の短い「ボッ」という
   オフビートのベースの、どちらが近いですか? (いまの状態: リバースベース風の型が半分弱、残りは 8 分裏のオクターブ跳躍と 16 分のローリング。
   どれもキックと重ならない)
2. 調: 本場の曲は短調と長調のどちらが多いですか? (いまの状態: 短調系が 9 割強。happy-hardcore と分ける決め手にしている)
3. ドロップの主旋律: 16 小節ほどの長い歌える旋律と、2〜4 小節の短いリフの繰り返しの、どちらが多いですか? (いまの状態: 16 小節の長めの
   音の主題で、1 小節に 3〜4 音)
4. ピアノ: ブレイクでピアノを使う曲はありますか? (いまの状態: ピアノは使わず、ブレイクの主題は柔らかいスーパーソーかストリングス)
5. ブレイクの長さ: 16 小節が上限のままでよいですか? (いまの状態: 平均 14.5 小節。解説記事の 1 つは 32〜64 小節と書く)

1〜5 とも**回答済み** (2026-12-16、12 章に対応)。

### 11.8 出典

- [U1] Toucan Music: History of UK hardcore rave music https://toucanmusic.com/articles/ukhardcore/ (= 10 章の [T1])
- [U2] Wikipedia: Happy hardcore (UK hardcore の項目はここへ転送) https://en.wikipedia.org/wiki/Happy_hardcore
- [U3] MusicRadar: 24 happy hardcore tips https://www.musicradar.com/tuition/tech/24-happy-hardcore-tips-33701
- [U4] Wikipedia: Hardcore (electronic dance music genre) https://en.wikipedia.org/wiki/Hardcore_(electronic_dance_music_genre)
- [U5] melodigging: UK hardcore (生成記事らしい。信頼度低) https://www.melodigging.com/genre/uk-hardcore
- [U6] melodigging: Trancecore (生成記事らしい。信頼度低) https://www.melodigging.com/genre/trancecore
- [U7] Loopmasters: Breeze And Styles Extreme Hardcore (パックの説明) https://www.loopmasters.com/genres/74-Hard-Dance/products/382-Breeze-And-Styles-Extreme-Hardcore
- [U8] Red Bull Music Academy: Happy Hardcore https://daily.redbullmusicacademy.com/2015/08/happy-hardcore-feature
- [U9] Wikipedia: Hard NRG (検索の抜粋だけ) https://en.wikipedia.org/wiki/Hard_NRG
- [U10] TV Tropes: Hardcore Techno (検索の抜粋だけ。本文は読めていない) https://tvtropes.org/pmwiki/pmwiki.php/Main/HardcoreTechno
- [U11] MusicRadar: The beginner's guide to hardcore https://www.musicradar.com/news/the-beginners-guide-to-hardcore
- [HH12] ユーザーの仕様 (docs/genres/happy-hardcore.md 12.1)

## 12. ユーザーの仕様 (2026-12-16、11.7 の質問への回答)

11.7 の 5 つの質問へのユーザーの回答。**ウェブの調査 (11 章) より優先する**。項目ごとに「数える → 直す → 検査 `uk_hardcore_spec`
(`tests/genre/uk_hardcore.rs`、30 曲) に固定」した。数値は seed 1〜30 の平均。

### 12.1 原文

(回答の原文は公開のリポジトリには載せていない。)

### 12.2 ベース (項目 1)

- 数えた (前): ヴァース・ドロップのベースの発音は 8 分裏 0.50 / 16 分の裏 0.50 (拍の頭 0)。ただしベースの小節のうち
  **リバースベース風の型 (`bass_rev2`) が 0.46**。主の型の候補 5 つのうち 2 つ・ヴァースの候補の半分・セットアップ・イントロの 6 割が
  `bass_rev2` だった。音色も立ち上がり 60 ms で、どの型でも拍の裏で膨らむ鳴り方だった。
- 直した: 主の型 (ドロップ・ビルド・アウトロ) を 8 分裏のオクターブ跳躍 `bass_off_oct`・16 分のローリング `bass_roll` (2 つ)・16 分の裏の
  2 連 `bass_techno` (`.11..11..11..11.`) にし、`bass_rev2` は外した。リバースベース風は**アクセント**として、ヴァースの候補の 4 つに 1 つ・
  2 回目以降のドロップの密な型 (`dense`、ドロップの 35 %)・イントロの 2 割にだけ残した。セットアップの既定は `bass_roll`。
  ベースの立ち上がりを 60 ms → 15 ms にした (短いオフビートの粒。`bass_rev2` の膨らみは強弱 (16 分 80・8 分 110) で付く)。
- 数えた (後): リバースベース風の小節 **0.14** (`bass_pattern_distribution` の 40 曲では 18 %)、8 分裏・16 分の型 (`bass_off_oct`・
  `bass_roll`・`bass_techno`・`bass_off16`) の小節 0.78。発音は拍の頭 0・キックと同じ拍 0.01 のまま。4 分間隔だけの小節 16 %
  (基準 30 % 以下。前の案で `bass_off_oct` をヴァースにも入れると 29 % で境目だったのでやめた)。分布の差は近いジャンルと 0.39 以上
  (基準 0.3)。
- 聴こえ方: ドロップのベースが「キックの間でブォンと膨らむ」音から、裏拍で「ボッ・ボッ」と刻む短いオクターブ跳躍か、16 分で転がる
  ローリングになる。ヴァースの一部と 2 回目以降のドロップの一部だけ、膨らむリバースベース風が混ざる。
- 検査: リバースベース風 0.1〜0.2、8 分裏・16 分の型 0.6 以上。

### 12.3 調 (項目 2: 変えない)

- 数えた: 30 曲のうち短調系 **28 曲 (短調 24・ドリア 4)**、長調 2 曲。仕様で 9 割強が短調は妥当とされたとおり、定義 (短調 0.6・長調 0.3・ドリア 0.1)
  は変えない。
- 長調の曲が「単なる明るいメジャー」に寄っていないか: 長調の 2 曲は、どちらも最初のドロップが **vi (主音から 9 半音) の和音**で始まる
  (vi–IV–I–V)。長調の進行の候補 3 つ (vi–IV–I–V・I–V–vi–IV・IV–I–V–vi) のうち I で始まるのは 1 つだけで、平行短調の和音から入る
  「切ない高揚感」寄りの進行が主。30 曲では明るい I 始まりのドロップは 0 曲。長調の曲が少ない (2 曲) ので割合の検査にはせず、表示だけにした。
- 明るさの設定 (`--mood`) を上げたときは Lydian・Major・Mixolydian が選ばれる (前のまま)。
- 検査: 短調系 9 割以上 (`uk_hardcore_spec` の (2))。happy-hardcore・breakbeat-hardcore との順 (長調系 uk < bh < hh) は
  `hardcore_eras_apart` が見る。

