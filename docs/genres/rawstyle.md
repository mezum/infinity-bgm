# Rawstyle (`rawstyle`) の作曲ルール

- 実装: `crates/compose/src/compose/genre/rawstyle.rs` (`seed_salt`: 21、`Genre::Rawstyle`、系統 `Group::Hardcore`)。別名は無し
- テストと基準: `crates/compose/src/compose/tests/genre/rawstyle.rs`、曲全体を描画するテストは `tests/render/genre/rawstyle.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/rawstyle.txt`
- 仕様の案: docs/new_genres.md N3.7・N4.6 (ユーザーの決定: 暗いジャンルは peaktime と同じく `LIMITS` の短調の上限で外す、主旋律の無いジャンルの
  主題はリフ、ハーフタイムはフェイクドロップだけ、フォルマント (声) は作らない)

## 1. テンポ・拍子・キー

- BPM 150〜158 (中央 154)。4/4。重ねる繋ぎの相手は euphoric (147〜153)・eurobeat・chiptune (と、あとで足す hardtechno)。
  happy-hardcore (166〜) とは 8 BPM 離れていて重ねない (new_genres.md の決定 4)。
- スケール: 短調 0.6・フリギア 0.4 (短調系 10 割)。明るさの設定では Lydian / Major / Mixolydian / Dorian / Minor / Phrygian を残す
  (明るい側を選ばれたときだけ長調系の進行を使う。30 曲の実測で短調系 1.00)。転調しない (`Lift::Never`)。

## 2. 曲構成

- `Family::Dance`、`DanceForm::DropBreak`。山は Two 0.45 / Three 0.2 / Rising 0.15 / Epic 0.2、谷は Br8 0.45 / Br16 0.3 / Groove8 0.25。
- ドロップは **アンチクライマックス**: キック + スクリーチのリフだけで押し、和音 (chords)・パッド (pad / pad2) を置かない (`rework` で外す)。
- フェイクドロップ (0.3) は既定のハーフタイム。ハーフタイムはここだけ。
- ビルドの終わり 2 小節はキックのロール (8 分 → 16 分 → 16 分 12 発 + 休み)。ビルドの最後の 4 小節でキックの音程を 7 半音上げる。
- イントロは DrumsFirst 0.6、アウトロは BeatOnly 0.5 (DJ 用のビートだけの頭と尾)。

## 3. コード進行

- 短調: i–VI、i–VII、i–iv など 6 組。フリギア: i↔bII の停滞を 3 組。長調・ミクソリディアは明るさの設定用に 2 組ずつ。
- 色付け: ドリアの IV 0.4・借用の iv 0.35・副属和音 0.25 (acid-techno と同じ組)。`hook_colors` 0.4。減和音 0、sus 0.3。
- ドロップに和音の楽器は鳴らないが、進行はキックの音程 (根音) とスクリーチ・アルペジオの音を決める。

## 4. ドラム

- キット `raw` (新規): `hard` より掃引を大きく速く (sweep 13、終点 48 Hz)、胴を強く歪ませ (drive 10)、減衰を長く (0.11)。
  120 Hz 未満の余韻 (-20 dB まで) は 340 ms (hard 195 ms)、クレスト 9.4 dB (hard 10.5 dB)。
- キックの音作り (`mixed`): 非対称のハードクリップ (`KICK_CLIP` = drive 3・ceiling 0.5・bias 0.1) → EQ (400 Hz +4 dB・2 kHz +2 dB) →
  ビットクラッシュ (8 bit、mix 0.3)。NI のロウキックの作り (歪み → 中域の持ち上げ → クラッシュ) の縮小版。
- **キックの音程 (ピッチング)**: キックの尾 (キットの終点 `KIT_END_MIDI` 30.64) を主音に合わせ (`KickTune::Root`)、ドロップでは拍ごとに
  コードの根音 + 型 `PITCH_PATTERNS` (2 小節 × 4 拍のスケールの段、曲ごとに 1 つ) の高さへ動かす。キックの `tune` のオートメーションを 4 小節の
  ブロックに置く (`four_bar_grid` の格子)。`kick_tune(root, semis)` が -6〜+5 半音に折り返す。
- ドロップの 8 小節ごとの区切りは `raw_kick_8` (4 分 3 発 + 8 分 2 発)。
- 16 分 / 8 分のハット、クラップ、裏のオープンハット、トライバルのパーカッション (タム / リム)。

## 5. ベースライン

- ベースは補助 (主役はキックの尾)。Reese を LP 420〜580 Hz・ハードクリップで、`bass_rev2` (リバースベース風の裏) を主に
  `bass_gallop16`・`bass_off16` を混ぜる (共通の検査 `bass_pattern_distribution`)。

## 6. メロディ / リード

- 主題はスクリーチのリフ (`RAW`): 1 小節 2〜4 音、跳躍 5 段まで、短い音の反復 (cells は 3 連のような 3-3-2 や 8 分の刻み)。
  反復の型は Same / Hook / Fake / Tail / Contrast の 4 小節の組。アウフタクト 0.7。
- ドロップの主旋律の音数 / 小節 3.12 (euphoric 4.45)。主旋律の層は足さない (`lead_layers` None)。
- lead2 はスクリーチの 1 オクターブ上 (広げた重ね)。曲の山 (`p.peaks`) が 16 小節のドロップの前半にあるときは、後半の lead2 を前半に移す
  (`climax_layer`。共通の検査 `climax_alignment`)。

## 7. 音色・編成

| トラック | 音色 | 役 |
|---|---|---|
| lead | `hard_screech` (新規) | **主役のスクリーチ**。曲ごとに cutoff 1300〜2000・reso 0.62〜0.77、ステップ LFO (`step::apply`、専用の乱数) |
| lead2 | `hard_screech` | オクターブ上の重ね (Width 1.9) |
| bass | `reese` | 補助の低域 |
| arp | `pluck` | ヴァース後半・ドロップの山から (Notepan) |
| pad | `dark_pad` | ヴァース・ブレイクの暗い面 (ドロップでは外す) |
| chords | `techno_stab` | ブレイク・ヴァースの暗いスタブ `raw_stab` / `raw_stab_off` |
| keys・vox | `grand_piano`・`choir_pad` | ブレイクの短い主題・面 |

足した共通の部品 (gabber・UK hardcore が借りられる):

- プリセット `hard_screech` (`Preset::HardScreech`): saw × 3 (デチューン 0.18) + 5 度上の矩形、BP 1.6 kHz・reso 0.7 をエンベロープで弾き、
  頭を 7 半音上から 150 ms で落とす、7 Hz のビブラート + 2 拍周期のフィルタ LFO。
- キット `raw` (`DrumKit::Raw`、4 章)。
- `genre/rawstyle.rs` の `pub(crate)`: `KIT_END_MIDI`・`KICK_CLIP`・`PITCH_PATTERNS`・`kick_tune`・主題の型 `RAW`。
  キックのロールの型 (`raw_kick_roll8`・`raw_kick_roll`・`raw_kick_8`) は `rework` の中の文字列 (写して使う)。
- 借り方: gabber はキット `gabber` のまま `kick_tune` と `PITCH_PATTERNS` で尾の音程を動かし、ロールを写す。UK hardcore は
  `hard_screech` をリフの音色の候補に足す。どちらも `KIT_END_MIDI` は自分のキットの終点 (MIDI) に置き換える。

## 8. 単調さ回避

曲ごとに変わるもの: キックの音程の型 (6 種)、スクリーチの cutoff・reso・ステップ LFO、ベースの型、アルペジオ (2 種)、構成 (山の数・谷・
フェイクドロップ・ダブルドロップ)。固定のもの: lead / lead2 のスクリーチ・キット raw (ジャンルの決め手)、bass の Reese・keys・vox (脇役)。

## 9. 検証と実測

作業中の検査: 作曲だけ `IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render`、
描画は `IBGM_GENRES=rawstyle ... tests::render`。

基準 (`LIMITS`): `minor_max` 1.0 (暗いジャンルの例外。ユーザーの決定)。

ジャンル専用のテスト (`tests/genre/rawstyle.rs`):

- `rawstyle_shape` (20 曲): BPM・長さ・セクション、転調なし、キックはキット raw + ハードクリップ + クラッシュ、ビルドのロール、ドロップの
  キックの音程のブロック、lead が `hard_screech`、本当のドロップに chords・pad・pad2 が無い、同じ seed で同じ譜面、譜面の往復。
- `rawstyle_character` (30 曲、euphoric と): 実測 短調系 1.00、キックの音程が動く曲 1.00、ドロップの主旋律の音数 / 小節 3.12 (euphoric 4.45)、
  ドロップの和音・パッドの小節 0.00 (euphoric 1.00)。
- `rawstyle_parts`: スクリーチ RMS -25.8 dB (`euro_lead` -20.9)・peak 0.36、キット raw の各部品は basic と ±5 dB、キックの余韻と
  クレスト (4 章)。帯域 (<60 / 60〜120 / 120〜500 / 500〜2k / >2k Hz) raw [-5.2, -4.2, -6.3, -11.5, -18.3] dB・hard [-9.3, -5.0, -3.8, -8.8, -16.9] dB
  (raw は 120 Hz 未満の尾に重心、hard は 120〜2k Hz の頭)。

描画 (`tests/render/genre/rawstyle.rs`、2026-12-15、Apple M4):

- `rawstyle_loudness` (seed 1〜12): RMS -15.65〜-14.46 dBFS、peak -1.00 dBFS (seed 8 -1.18・seed 11 -1.23)、モノラル化 -0.30〜-0.50 dB。
  `master_volume` 0.98。
- `master_highs`: 4〜22 kHz -13.1 / -14.8 / -14.8 dB (seed 1〜3)。

共通の検査で直した点: 和声の色付けを 3 種に (`harmony_variety`)、ベースに裏・ギャロップ・16 分の裏を混ぜる (`bass_pattern_distribution`)、
ドロップにアルペジオを足しアウフタクトを増やす (`melody_quality` の密度・アウフタクト)、keys を 0.4 に (`melody_parts_per_genre`)、
キックの音程とロールを 4 小節のブロックに (`four_bar_grid`)、山の位置に lead2 とアルペジオを合わせる (`climax_alignment`)、ホール・lead2 の
幅・アルペジオの Notepan・キックの音量 0.4 (`stereo_width_and_mono` の S/M)、ハットを明るく・キックのクラッシュ・リードの LP 12 kHz
(`master_highs`)。キットの歪みは 11 → 10 (キットの値の範囲 `check_kit` の上限 10)。

### 区別の計測 (いちばん近い euphoric と。30 曲 / ジャンル)

`genre_character_report` (CHARACTER_SEEDS=30) の一致の確率 (%)。基準「euphoric との一致 < ジャンル内 × 0.8」:

| 次元 | raw 内 | raw–euphoric | 比 | raw–happy | raw–jcore | 基準 (euphoric) |
|---|---:|---:|---:|---:|---:|---|
| 主題のリズムの型の素材 (cells + tails の共有数) | 9 | 0 | 0.00 | 0 | 0 | 満たす |
| 主題のリズム (1 小節) | 9 | 0 | 0.00 | 0 | 0 | 満たす |
| 主題のリズム (2 小節) | 3 | 0 | 0.00 | 0 | 0 | 満たす |
| 主題の頭 2 拍のリズム | 18 | 1 | 0.06 | 1 | 0 | 満たす |
| 編成の重なり: break (Jaccard) | 100 | 62 | 0.62 | 42 | 43 | 満たす |
| 編成の重なり: drop | 79 | 62 | 0.78 | 63 | 67 | 満たす |
| フレーズ末の向き | 16 | 13 | 0.81 | 13 | 15 | 満たさない |
| 編成の重なり: build | 90 | 82 | 0.91 | 72 | 73 | 満たさない |
| 構成の骨格 | 7 | 7 | 1.00 | 1 | 0 | 満たさない |
| 山と谷の交替 | 31 | 33 | 1.06 | 9 | 5 | 満たさない |
| 主題の開始 | 40 | 48 | 1.20 | 44 | 50 | 満たさない |
| 主題の反復の構造 | 28 | 37 | 1.32 | 9 | 20 | 満たさない |

構成の骨格・山と谷が euphoric と同じなのは土台が同じ drop_break だから (決め手はドロップの中身とキック)。

数値の指標 (euphoric / happy-hardcore / jcore / rawstyle): 拍またぎ 45.5 / 24.2 / 19.9 / 2.9 %、同音 12.7 / 17.2 / 11.8 / 20.9 %、
鳴るトラック数 drop 15.2 / 12.9 / 14.4 / 10.8・build 11.1 / – / 10.0 / 7.4・break 3.9 / 5.3 / 3.5 / 2.6。
主題の音数 / 小節は 5.0 (euphoric 4.3) で多いが、これは曲全体の主題 (短い音の刻み) の数。ドロップの主旋律は 3.12 (上)。

`preset_census` (30 曲): lead・lead2 (`hard_screech`) は 100 % (決め手として固定)。bass (`reese`)・keys・vox も 100 % (脇役。キックの尾が
低域の主役で、keys・vox はブレイクだけ)。キットの部品・pad・arp・chords は曲ごとの値の幅で 33〜53 %、perc は 72 % (タム 25 / リム 5)。

## 10. 出典

docs/new_genres.md N10 の [W7] (Wikipedia: Hardstyle)・[N3] (Native Instruments: rawstyle のキックの作り)・[E1]。
