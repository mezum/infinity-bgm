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
- ドロップは和音 (chords)・パッド (pad / pad2) を置かない (`rework` で外す)。本当のドロップ (フェイクを除く) のうち **最後でなく、すぐ後に
  ドロップが続かないものはアンチクライマックス** (`anti_drops`): 旋律 (lead・lead2・arp・keys・vox) を外し、キック + スクリーチ (`screech`) + リバースベースだけ。
  キックの尾はコードの根音に置くだけ (拍ごとの型は使わない)。**最後のドロップ (と、そこへ続くダブルドロップ) がクライマックス**:
  スクリーチの主題のリフ・lead2・アルペジオ (10 章)。
- 16 小節のヴァースの後半はミッドイントロ: アルペジオの代わりにアンチクライマックスと同じ型のスクリーチをフィルタで開く。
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
- 主旋律はクライマックス (最後のドロップ)・ビルド・ブレイクだけ。ドロップ全体の主旋律の音数 / 小節 1.80 (euphoric 4.46。直す前 3.12)。
  主旋律の層は足さない (`lead_layers` None)。
- lead2 はスクリーチの 1 オクターブ上 (広げた重ね)。曲の山 (`p.peaks`) が 16 小節のドロップの前半にあるときは、後半の lead2 を前半に移す
  (`climax_layer`。共通の検査 `climax_alignment`)。

## 7. 音色・編成

| トラック | 音色 | 役 |
|---|---|---|
| lead | `hard_screech` (新規) | **主役のスクリーチ**。曲ごとに cutoff 1300〜2000・reso 0.62〜0.77、ステップ LFO (`step::apply`、専用の乱数) |
| lead2 | `hard_screech` | オクターブ上の重ね (Width 1.9)。クライマックスだけ |
| screech | `hard_screech` (頭の落ち 12 半音・揺れ 0.6 半音) | **アンチクライマックス・ミッドイントロ**。根音とオクターブだけ、曲ごとに 2 小節の型 `SCREECH` (4 種) |
| bass | `reese` | 補助の低域 |
| arp | `pluck` | クライマックスの山から (Notepan) |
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
- `rawstyle_character` (30 曲、euphoric と): 実測 短調系 1.00、キックの音程が動く曲 1.00、ドロップの主旋律の音数 / 小節 1.80 (euphoric 4.46。10 章の前は 3.12)、
  ドロップの和音・パッドの小節 0.00 (euphoric 1.00)。
- `rawstyle_source` (30 曲、euphoric と同じ指標): 10.2 の表。
- `rawstyle_parts`: スクリーチ RMS -25.8 dB (`euro_lead` -20.9)・peak 0.36、キット raw の各部品は basic と ±5 dB、キックの余韻と
  クレスト (4 章)。帯域 (<60 / 60〜120 / 120〜500 / 500〜2k / >2k Hz) raw [-5.2, -4.2, -6.3, -11.5, -18.3] dB・hard [-9.3, -5.0, -3.8, -8.8, -16.9] dB
  (raw は 120 Hz 未満の尾に重心、hard は 120〜2k Hz の頭)。

描画 (`tests/render/genre/rawstyle.rs`、2026-12-15、Apple M4):

- `rawstyle_loudness` (seed 1〜12): RMS -15.65〜-14.46 dBFS、peak -1.00 dBFS (seed 8 -1.18・seed 11 -1.23)、モノラル化 -0.30〜-0.50 dB。
  10 章の直しの後 (2026-12-16、コンテナ): RMS -15.68〜-14.52 dBFS、peak 同じ、モノラル化 -0.30〜-0.49 dB。
  `master_volume` 0.98。
- `master_highs`: 4〜22 kHz -13.1 / -14.8 / -14.8 dB (seed 1〜3)。

共通の検査で直した点: 和声の色付けを 3 種に (`harmony_variety`)、ベースに裏・ギャロップ・16 分の裏を混ぜる (`bass_pattern_distribution`)、
ドロップにアルペジオを足しアウフタクトを増やす (`melody_quality` の密度・アウフタクト)、keys を 0.4 に (`melody_parts_per_genre`)、
キックの音程とロールを 4 小節のブロックに (`four_bar_grid`)、山の位置に lead2 とアルペジオを合わせる (`climax_alignment`)、ホール・lead2 の
幅・アルペジオの Notepan・キックの音量 0.4 (`stereo_width_and_mono` の S/M)、ハットを明るく・キックのクラッシュ・リードの LP 12 kHz
(`master_highs`)。キットの歪みは 11 → 10 (キットの値の範囲 `check_kit` の上限 10)。

### 区別の計測 (いちばん近い euphoric と。30 曲 / ジャンル。10 章の直しの前の値)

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

## 10. 本場との照合 (2026-12-16)

ユーザーの指摘「本来よりメロディが強くて硬派な感じが抜けている」を受けて、制作の解説を調べ (10.1)、いまの出力を数え (10.2)、差を直した (10.3)。

### 10.1 調査の要点

Web の制作解説・用語集・記事・サンプルパックの説明 (約 22 件)。製作者による一次資料は NI の記事だけで、数値の多くは生成記事らしいサイト
(beatkey・hardcultr・monosounds・tracksensei・musicproductionwiki・melodigging) のもの。**数値の信頼度は低い。**

複数の出典で一致した点:

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | euphoric ≒ 150、raw 150〜160 (やや速め寄り) | [R1] [R2] [R3] [R4] サンプルパック [R5] |
| 旋律 | raw は旋律が少ないか無い。スクリーチが旋律の代わり、雰囲気・旋律は脇役 | [R1] 「a lesser focus on melody or a complete lack of it」、[R6] [R2] [R7] [R4] |
| アンチクライマックス | クライマックスと同じ位置の「偽のクライマックス」。主旋律が無く、キックとスクリーチで押す。直前のブレイクで旋律を聴かせる | [R8] [R9] (抜粋のみ) [R6] [R10] |
| キックの尾 | 調に合わせ、ベースを兼ねる (別のベースは基本置かない)。旋律の音ごとに大きく動かすのは euphoric のクライマックス | [R11] [R3] [R2] [R12] [R1] |
| キックの歪み | raw は多段の強い歪み・短めの尾・鋭い上の中域、euphoric はきれいな長い音程の尾 | [R13] [R14] [R3] |
| スクリーチの音 | saw を共鳴の強い BP か FM で鋭くし、強く歪ませ、ピッチを動かす (上向きのピッチのエンベロープ・速いピッチ LFO・200〜400 ms で落ちる「yelp」) | [R15] [R16] [R2] [R12] |
| スクリーチのリズム | キックに沿う (NI はキックの MIDI を写して A4 に移す)・キックの周りのアクセント・2 拍目の「dying bird」 | [R17] [R2] [R10] |
| 声ネタ | 終末的・暴力的な語り、映画の素材 | [R7] [R6] [R2] |
| キックロール | フレーズの終わりの 16 分・3 連、raw で頻繁 | [R10] [R2] [R6] |

1 つの出典だけの点: 曲の組み方は「アンチクライマックス → ビルド → クライマックス」「アンチクライマックスからビルド無しでクライマックス」
「アンチクライマックスだけ」など 4 通り、ミッドイントロは重いキックと荒いスクリーチで旋律なし [R8]。アンチクライマックスはリバースでない
キックを使い、アウトロとスクリーチの型を変える [R9] (抜粋のみ)。リバースベースは raw では廃れた [R10] / 推進力になる [R2] (食い違い)。
gated・zaag のキック [R10]。ラウドネス -4〜-6 LUFS [R12]。アンチクライマックス 16〜32 小節・旋律のドロップ 32〜64 小節 [R14] (生成記事らしい)。

未確認: アンチクライマックスの小節数と 1 曲の数、アンチクライマックスとクライマックスの比、raw のリードの音数・音域、フリギアの使用
(ジャンルの資料なし)、スクリーチの音価、「kick edit」の定義、raw のリードの音作りの数値。

### 10.2 いまの出力との差 (30 曲。同じ指標で euphoric も。`rawstyle_source` の `--nocapture`)

| 指標 | 本場 | rawstyle 前 | rawstyle 後 | euphoric |
|---|---|---:|---:|---:|
| 主旋律の無いドロップ (アンチクライマックス) の割合 | ドロップの多く (数は未確認) | 0.00 (0/85) | 0.42 (36/85) | 0.00 |
| ドロップで旋律 (lead・lead2・keys・vox・arp) の鳴る小節 | 少ないか無い | 1.00 | 0.58 | 1.00 |
| ドロップの主旋律の音数 / 小節 | (未確認) | 3.12 | 1.80 | 4.46 |
| 曲全体で旋律の鳴る小節 | 少ない | 0.65 | 0.48 | 0.66 |
| 主旋律のあるセクション | ブレイクとクライマックス | 0.45 | 0.26 | 0.48 |
| ドロップでスクリーチの鳴る小節 | 中心 | 1.00 (旋律のリフとして) | 1.00 (アンチクライマックスは根音の叫び) | 0.00 |
| アンチクライマックスのキックの尾 | 調 (根音) に合わせる | 拍ごとの型で動く | コードの根音だけ | – |
| キックのロール (小節 / 曲) | 頻繁 | 4.7 | 4.7 | 0.0 |
| 旋法 | 暗い短調 (フリギアは未確認) | 短調 16・フリギア 14 | 同じ | 長調 7・短調 23 |
| BPM | 150〜160 | 150〜158 | 同じ | 147〜153 |

外れの大きい順: ① 旋律の量 (ドロップの全小節に旋律があり euphoric と同じ) ② アンチクライマックスが無い (スクリーチが主題の旋律を弾く)
③ キックの尾が拍ごとの旋律 (euphoric のクライマックスの作り) ④ ミッドイントロにアルペジオ。

### 10.3 直した点

- 最後でなく、すぐ後にドロップが続かない本当のドロップをアンチクライマックスに (`anti_drops`): 旋律のトラックを外し、新しいトラック `screech` を置く。スクリーチは
  根音 (follow: root) とそのオクターブだけ、曲ごとに 2 小節の型 4 種から 1 つ (キックの写し [R17]・2 拍目の叫び [R10]・キックの裏・3+3+2)。
  音色は `hard_screech` の頭のピッチの落ちを 7 → 12 半音・150 → 250 ms、速い揺れを 0.25 → 0.6 半音 ([R15] [R16] のピッチの動き)。
- 最後のドロップ (と、そこへ続くダブルドロップ) をクライマックスに (主題のリフ・lead2・アルペジオ・拍ごとのキックの音程) — [R8] の
  「アンチクライマックス → ビルド → クライマックス」。
- アンチクライマックスのキックの尾はコードの根音だけ (`PITCH_PATTERNS[0]`)。
- 16 小節のヴァースの後半をミッドイントロに (アルペジオ → スクリーチ) [R8]。
- 検査 `rawstyle_source` (euphoric と同じ指標で): アンチクライマックス 4 割以上 (euphoric 0)、ドロップの旋律の小節 euphoric の 0.6 倍以下、
  曲全体の旋律の小節 0.8 倍以下、ドロップの全小節にスクリーチ、ロール 2 小節 / 曲以上。`rawstyle_shape` は最後のドロップに lead があり
  screech が無いこと、ほかのドロップは逆で旋律が無いことを見る。

### 10.4 直さなかった点と理由

- BPM (150〜158): 出典の範囲 150〜160 に入っている。上げると重ねる繋ぎの相手 (euphoric など) と離れる。
- リバースベース: 出典が食い違う ([R10] 廃れた / [R2] 推進力)。キックの尾が低域の主役なのは同じなので残した。
- キックの多段の歪み・短い尾: 尾の長さは出典が「短め」[R13]、いまのキット raw は hard より長い (340 ms)。音色の数値の根拠が 1 件
  (生成記事らしい) だけなので変えない。
- 声ネタ: フォルマント (声) は作らない決定 (new_genres.md)。
- クライマックスの主題 (リフの型・音数): raw のリードの音数・音域は未確認。
- アンチクライマックスの小節数と数: 未確認。セクションの長さ (8/16/32) は共通の決まりのまま。

### 10.5 仮に決めた点

- 「最後のドロップ (とダブルドロップ) だけがクライマックス」(比 0.42 : 0.58)。出典は組み方の型 [R8] だけで比は未確認 — **憶測を含む**。
  検査の下限 4 割も同じく憶測。
- スクリーチの型 4 種の具体のリズムと、根音・オクターブだけという音程の扱い: [R17] [R10] からの推論。音程を揺らす量 (12 半音・0.6 半音) は
  憶測 (出典は向きだけ)。
- ミッドイントロを 16 小節のヴァースの後半に当てること (8 小節のヴァースは変えない)。

### 10.6 共通の検査で当たったもの

- `mood_levels_keep_limits` の浮いた音 (主旋律の音の 1 % 未満): 最初はダブルドロップの前もアンチクライマックスにしたが、主旋律は 2 つの
  ドロップを続けて作るので、後ろのドロップの頭の音が前の音を失って浮いた (とても明るい seed 6、97 小節、1/95)。検査は旋律が続いて
  作られている前提。検査は変えず、ダブルドロップは続けてクライマックスにした (「アンチクライマックスからビルド無しでクライマックスへ」[R8] の
  型は入らない。アンチクライマックスは 0.65 → 0.42)。
- `sound_chains` のリバーブの本数 (7 本まで): `screech` にはリバーブを付けず、ディレイを深めにした。

### 10.7 出典

- [R1] Wikipedia: Hardstyle https://en.wikipedia.org/wiki/Hardstyle
- [R2] melodigging: Rawstyle https://www.melodigging.com/genre/rawstyle ・Euphoric https://www.melodigging.com/genre/euphoric-hardstyle
- [R3] musicproductionwiki: How to make hardstyle https://musicproductionwiki.com/articles/how-to-make-hardstyle.html
- [R4] vipzone samples https://www.vipzone-samples.com/en/?p=14147
- [R5] Loopmasters のパック https://www.loopmasters.com/products/4798 ・ https://www.loopmasters.com/products/6178
- [R6] iHeartRaves: History of hardstyle https://www.iheartraves.com/blogs/post/history-hardstyle
- [R7] LA Weekly (2015) https://www.laweekly.com/?p=56792
- [R8] NetEase の構成解説 (中国語) https://music.163.com/topic?id=43443113
- [R9] Harderstate フォーラムのガイド (検索の抜粋のみ) https://harderstate.com/viewtopic.php?t=2584
- [R10] hardmusic-culture 用語集 https://hardmusic-culture.com/glossaire
- [R11] EDMProd: How to make hardstyle https://www.edmprod.com/how-to-make-hardstyle/
- [R12] tracksensei: How to mix hardstyle https://tracksensei.com/blog/how-to-mix-hardstyle
- [R13] hardcultr: kick design evolution https://www.hardcultr.com/guides/hardstyle-kick-design-evolution/
- [R14] beatkey: How to make hardstyle https://beatkey.app/how-to-make-hardstyle-music
- [R15] Screech House: rawstyle screech tutorial https://screechhouse.com/rawstyle-screech-tutorial-make-rawstyle-screech-rawstyle-fl-studio-hardstyle-tutorial/
- [R16] monosounds: hardstyle in Serum 2 https://monosounds.studio/how-to-make-hardstyle-in-serum-2-free-presets-inside/
- [R17] Native Instruments: hardstyle music https://www.native-instruments.com/ja/blogs/blog/hardstyle-music

## 11. 出典 (作った時)

docs/new_genres.md N10 の [W7] (Wikipedia: Hardstyle)・[N3] (Native Instruments: rawstyle のキックの作り)・[E1]。
