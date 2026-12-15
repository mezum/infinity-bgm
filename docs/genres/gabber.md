# Gabber (`gabber`) の作曲ルール

- 実装: `crates/compose/src/compose/genre/gabber.rs` (`seed_salt`: 25、`Genre::Gabber`、系統 `Group::Hardcore`)。別名は無し
- テストと基準: `crates/compose/src/compose/tests/genre/gabber.rs`、曲全体を描画するテストは `tests/render/genre/gabber.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/gabber.txt`
- 仕様の案: docs/new_genres.md N3.11・N4.7 (ユーザーの決定: **gabber だけ 175〜190 BPM**、暗いジャンルは `LIMITS` の短調の上限で外す、
  主旋律の無いジャンルの主題はリフ、ハーフタイムはフェイクドロップだけ、フォルマント (声) は作らない、別名は不要)

## 1. テンポ・拍子・キー

- BPM 175〜190 (中央 182.5)。4/4。[確] 140〜190 [W10]。happy-hardcore (166〜176)・jcore (164〜174) より速く、重ねる繋ぎ (±3 BPM) の相手は
  その上端 (前の曲が 172〜176 のとき) だけ。185 以上は重ねない繋ぎ。
- スケール: 短調 0.5・フリギア 0.5 (短調系 10 割)。明るさの設定では Lydian / Major / Mixolydian / Dorian / Minor / Phrygian を残す
  (rawstyle と同じ)。転調しない (`Lift::Never`。キックの音程の追従を単純に保つ)。

## 2. 曲構成

- `Family::Dance`、`DanceForm::DropBreak`。山は Two 0.4 / Three 0.3 / Rising 0.15 / Epic 0.15、谷は Br8 0.55 / Groove8 0.45
  (短いブレイク → キックのドロップ。ブレイクの割合 7.9 %、jcore 10.9 %・happy-hardcore 12.0 %)。
- ドロップは和音 (chords)・パッド (pad / pad2) を置かない: キック + リフ + 暗いアルペジオ + 裏のオープンハット (`rework` でパッドを外す)。
- フェイクドロップ (0.25) は既定のハーフタイム。ハーフタイムはここだけ。
- ドロップ前のギャップの埋め: スネア 0.5・キック 0.4・リバースシンバル 0.1。ギャップが 1 拍以下と短いので、吸い込みのリバースシンバルは
  半拍以上 (`long_swell`。無いと 16 分のリバースシンバルになり `rev_crash_lengths` が落ちる)。
- ビルドの終わり 2 小節はキックのロール (8 分 → 16 分 → 16 分 12 発 + 休み。rawstyle の型を写す)。ビルドの最後の 4 小節でキックの音程を
  7 半音上げる。ビルドのスネアロールは共通の編曲のまま。
- イントロは DrumsFirst 0.6、アウトロは BeatOnly 0.5 (DJ 用のビートだけの頭と尾)。

## 3. コード進行

- 1 和音の停滞が主: 短調は i のペダルに iv・VI・VII・III を時々 (5 組)、フリギアは i↔bII (3 組)。長調・ミクソリディアは明るさの設定用に 2 組ずつ。
- 色付け: ドリアの IV 0.4・借用の iv 0.35・副属和音 0.25。`harmony_variety_and_clashes` が 3 種以上を求めるので、iv と III を 8 小節の
  色付けの位置 (2・3・6・7 小節目) に置いた。
- ビルドの型: tonic pedal 0.2・drop loop 0.22・short loop 0.2・accel 0.15・hold 0.13・rising 0.1 (1 つの型が 3 割以下: `build_progressions`)。

## 4. ドラム

- キット `gabber` (jcore のガバキックと同じ。終点 62 Hz = `KIT_END_MIDI` 35.1)。
- キックの音作り (`mixed`): ハードクリップ (`KICK_CLIP` = drive 4・ceiling 0.5・bias 0.08。rawstyle より強い) → EQ (90 Hz +3 dB・600 Hz -4 dB) →
  ハードクリップ (drive 2・ceiling 0.6) → ビットクラッシュ (8 bit、mix 0.25)。ガバの「909 を潰して中域を削り、もう一度歪ませる」[H1] の縮小版。
- **尾の長さをテンポに合わせる**: キックの `decay` を `kick_decay(bpm)` = 1.1 × 175 / BPM (175 で 1.1、190 で 1.01)。120 Hz 未満の
  余韻 (-20 dB まで) は 175 BPM で 310 ms (1 拍 343 ms の 0.90)、182 BPM で 285 ms (0.86)、190 BPM で 270 ms (0.85)。次のキックの頭には
  重ならない (`gabber_kick_tail`)。
- **キックの音程**: キックの尾を主音に合わせ (`KickTune::Root`)、ドロップではコードの根音を追う (小節の途中では動かさない。
  11 章で拍ごとの型 `PITCH_PATTERNS` をやめた)。`tune` のオートメーションは 4 小節のブロック (`four_bar_grid`)。
- ドロップの 8 小節ごとの区切りは `gb_kick_8` (4 分 3 発 + 8 分 2 発)。
- ハットは 8 分だけ (16 分の刻みは置かない)、**裏のオープンハットが主** (`ohat_vol` 0.28 > `hat_vol` 0.16)、2・4 拍のクラップ、
  トライバルのパーカッション (タム / リム)。ブレイクビーツは無い (happy-hardcore・jcore との違い [W3])。

## 5. ベースライン

- ベースは補助 (低域の主役はキックの尾)。Reese を HP 160 Hz (120 Hz 未満を空ける)・LP 450〜600 Hz・ハードクリップで、`bass_off16` を主に `bass_rev2`・
  `bass_gallop16` を混ぜる (共通の検査 `bass_pattern_distribution`)。

## 6. メロディ / リード

- 主題はフーバー / スーパーソーのリフ (`GABBER`): 1 小節 2〜5 音、音域は狭く (主音の 3 つ下から 4 つ上)、16 分の短い刻みと 3+3+2 の押し。
  反復は Same / Hook / Fake / Tail / Contrast の 4 小節の組。rawstyle の `RAW` とリズムの型を共有しない。
- ドロップの主旋律の音数 / 小節 3.83 (jcore 8.30・happy-hardcore 5.43・rawstyle 3.12)。主旋律の層は足さない (`lead_layers` None)。
- lead2 は同じ音色の 1 オクターブ上 (広げた重ね)。山の位置に合わせる処理は rawstyle の `climax_layer` を借りる。

## 7. 音色・編成

| トラック | 音色 | 役 |
|---|---|---|
| lead | `hard_hoover` 0.65 / `supersaw` 0.35 (専用の乱数 `preset:gabber`。11 章で `hard_screech` をやめた) | **主役のリフ**。リリースを 80 ms 以下に (190 BPM の 16 分 79 ms で濁らない)。ステップ LFO (`step::apply`、`step:lead`) |
| lead2 | lead と同じ音色 | オクターブ上の重ね (Width 2.2) |
| bass | `reese` | 補助の中低域 |
| arp | `pluck` | ヴァース後半・ドロップの後半 (Notepan) |
| pad | `dark_pad` | ヴァース・ブレイクの暗い面 (ドロップでは外す) |
| chords | `techno_stab` | ブレイク・ヴァースの 1 和音のスタブ `gb_stab` / `gb_stab_off` |
| keys・vox | `grand_piano`・`choir_pad` | ブレイクの短い主題・ビルドの面 |

新しい音源・キットは足していない (crates/core・WASM は触っていない)。

借りた部品: rawstyle の `PITCH_PATTERNS` (11 章からは根音だけの 0 番)・`hardclip`・`climax_layer` (後の 2 つは `pub(crate)` を足しただけ)・キックのロールの型 (写した)・
happy-hardcore の `hard_hoover`、jcore のキット gabber の終点。

足した部品 (uk-hardcore が借りられる。`genre/gabber.rs` の `pub(crate)`):

- `kick_tune_at(end, root, semis)`: rawstyle の `kick_tune` の終点を引数にしたもの。
- `kick_pitch(b, p, end, prefix)`: キックの尾の音程のオートメーション (ドロップはコードの根音・ビルドの 7 半音上げ)。キット hardcore なら
  `end` = 終点 56 Hz の MIDI (≒ 33.1)、`prefix` は自分の clip の名前 (`uk_tune` など)。
- `kick_decay(bpm)`: テンポに合わせたキックの減衰の倍率 (キット gabber の値。別のキットは自分の値で同じ形に)。
- `LEADS` (フーバー / スーパーソーの候補)、主題の型 `GABBER`、`KIT_END_MIDI`。

## 8. 単調さ回避

曲ごとに変わるもの: リフの音色 (フーバー / スーパーソー) と cutoff・ステップ LFO・歪み、ベースの型、
アルペジオ (2 種)、構成 (山の数・谷・フェイクドロップ・ダブルドロップ)、テンポ (175〜190)。固定のもの: キット gabber (決め手)、
bass の Reese・keys・vox (脇役。低域の主役はキックの尾、keys・vox はブレイク・ビルドだけ)。

## 9. 検証と実測

作業中の検査: 作曲だけ `IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render`、
描画は `IBGM_GENRES=gabber ... tests::render`。

基準 (`LIMITS`): `minor_max` 1.0 (暗いジャンルの例外。ユーザーの決定)。

ジャンル専用のテスト (`tests/genre/gabber.rs`):

- `gabber_shape` (20 曲): BPM・長さ・セクション、転調なし、キックはキット gabber (テンポの減衰) + hardclip 2 段 + crush、ビルドのロール、
  ドロップのキックの音程のブロック、lead がフーバー / スーパーソー、本当のドロップに chords・pad・pad2 が無い、同じ seed で同じ譜面、譜面の往復。
- `gabber_character` (30 曲、jcore・happy-hardcore・rawstyle と): 下の表。
- `gabber_kick_tail`: 4 章のキックの尾の長さ。

描画 (`tests/render/genre/gabber.rs`、2026-12-15、Apple M4):

- `gabber_loudness` (seed 1〜12): RMS -15.49〜-14.60 dBFS、peak -1.00 dBFS (seed 4 -1.13)、モノラル化 -0.39〜-0.68 dB、ばらつき 0.89 dB。
  `master_volume` 1.08・キックの音量 0.27 (下の「音量を下げた前後」)。
- `master_highs`: 4〜22 kHz -11.2 / -11.6 / -13.0 dB (seed 1〜3)。`stereo_width_and_mono` (seed 2) は通る。
- `gabber_kick_low_share` (seed 1・2): 120 Hz 未満のエネルギーのうちキックの系統の割合 (kick・gap_kick・rev_kick の音量と音量の
  オートメーションを 0 にして描画し直した差。マスターは 12 dB 下げてコンプ・リミッタを効かせない): **gabber 0.95** (キックの音量 0.34 の
  ときは 0.96)・jcore 0.85・happy-hardcore 0.73・rawstyle 0.72。

**音量を約 0.5 dB 下げた前後** (2026-12-15。RMS が上限 -14 dBFS に近かった: 統括の測定で seed 57 -14.17・seed 59 -14.45):

| | 前 (`master_volume` 1.02・キック 0.34) | 後 (1.08・0.27) |
|---|---|---|
| RMS (dBFS、seed 1〜12・42・57・59) | −14.95〜−14.09 (平均 −14.60) | −15.57〜−14.60 (平均 −15.18) |
| ばらつき (seed 1〜12) | 0.79 dB | 0.89 dB |
| peak (dBFS) | −1.28〜−1.00 (seed 4 −1.28・6 −1.16) | −1.13〜−1.00 (seed 4 −1.13) |
| モノラル化 | −0.27〜−0.50 dB | −0.39〜−0.68 dB |
| 120 Hz 以下の割合 (dB) | −4.40〜−2.60 (平均 −3.34) | −4.87〜−3.00 (平均 −3.76) |
| `master_highs` 4〜22 kHz (seed 1〜3) | −12.5 / −12.9 / −14.2 | −11.2 / −11.6 / −13.0 |

- `master_volume` だけを 0.96 に下げると RMS は −15.47〜−14.61 になるが、peak が seed 4 −1.80・6 −1.69・11 −1.33・42 −1.51・59 −1.31 に
  なり `gabber_loudness` (peak −1.3 以上) を満たさない (seed 4 は 1.02 で既に −1.28 なので、マスターだけでは少しも下げられない)。
- **peak の差の原因**: ピークの瞬間 (天井を外して描画) の内訳は、キック (ハードクリップで頭打ち、どの曲も約 0.19〜0.20) + その時に重なる音。
  peak が高い曲 (seed 3・5・7・10・12) はビルドの keys の頭 (0.45〜0.87) が重なる所、低い曲 (seed 4・6・11) はスネアのロール + キック +
  ベースの所。曲の音量 (RMS) とは関係が無く、ビルドに鍵盤の強い頭があるかで決まる。RMS のばらつき (seed 1〜12 で 0.8 dB) はキック単体の
  RMS のばらつき (約 1 dB。キックの音程・テンポとは相関が見えない。構成の違いと見ているが切り分けていない) が主。
- **直し方**: キックは RMS のほとんど (キック単体の RMS は全体の −0.5〜−0.9 dB) だが peak の 2〜3 割なので、キックの音量を 0.34 → 0.27
  (−2.0 dB) に下げ、`master_volume` を 1.02 → 1.08 (+0.5 dB) に上げた。キックの大きさは全体に対して −1.5 dB、ほかのパートは +0.5 dB。
- 聴きどころ: seed 9 (いちばん大きい曲、182 BPM) の 57 小節からのドロップ 2 (キックとリフの釣り合い)、seed 4 の 104 小節 (ドロップ 2 の
  頭のスネアのロール。peak がいちばん低い所)。

### 区別の計測 (いちばん近い jcore と。30 曲 / ジャンル)

決め手 (`gabber_character`、30 曲の平均):

| | gabber | jcore | happy-hardcore | rawstyle |
|---|---:|---:|---:|---:|
| BPM | 182.4 | 168.6 | 170.3 | 153.6 |
| 短調系の割合 | 1.00 | 0.47 | 0.17 | 1.00 |
| ドロップの主旋律の音数 / 小節 | 3.83 | 8.30 | 5.43 | 3.12 |
| ドロップで和音・パッドの鳴る小節 | 0.00 | 1.00 | 1.00 | 0.00 |
| キックの音程が動く曲 | 1.00 | – | – | 1.00 |
| 低域 (120 Hz 未満) のキックの割合 (描画、seed 1・2) | 0.95 | 0.85 | 0.73 | 0.72 |

`genre_character_report` (CHARACTER_SEEDS=30) の一致の確率 (%)。基準「jcore との一致 < ジャンル内 × 0.8」は 7 次元で満たす:

| 次元 | gabber 内 | gabber–jcore | 比 | gabber–happy | gabber–raw | 基準 (jcore) |
|---|---:|---:|---:|---:|---:|---|
| 主題のリズムの型の素材 (cells + tails の共有数) | 9 | 0 | 0.00 | 1 | 0 | 満たす |
| 主題のリズム (1 小節) | 11 | 0 | 0.00 | 0 | 0 | 満たす |
| 主題のリズム (2 小節) | 2 | 0 | 0.00 | 0 | 0 | 満たす |
| 主題の頭 2 拍のリズム | 15 | 0 | 0.00 | 9 | 7 | 満たす |
| 山と谷の交替 | 28 | 9 | 0.32 | 16 | 26 | 満たす |
| 構成の骨格 | 3 | 1 | 0.33 | 1 | 6 | 満たす |
| 編成の重なり: break (Jaccard) | 100 | 43 | 0.43 | 42 | 100 | 満たす |
| 編成の重なり: build | 90 | 72 | 0.80 | 72 | 90 | 満たさない (境目) |
| 編成の重なり: drop | 85 | 68 | 0.80 | 65 | 81 | 満たさない (境目) |
| 編成の重なり: verse | 89 | 74 | 0.83 | 72 | 89 | 満たさない |
| フレーズ末の向き | 13 | 13 | 1.00 | 12 | 16 | 満たさない |
| 主題の反復の構造 | 28 | 29 | 1.04 | 21 | 26 | 満たさない |
| 主題の開始 | 35 | 44 | 1.26 | 42 | 38 | 満たさない |

rawstyle とは編成 (break 100・build 90・verse 89) と山と谷が近い (土台が同じ)。分けているのはテンポ (+29)、主題のリズムの型 (共有 0)、
ハット (8 分だけ + 裏のオープン。rawstyle は 16 分)、キットと 2 段のクリップ、リフの音色 (フーバーが半分)。

数値の指標 (jcore / happy-hardcore / rawstyle / gabber): 拍またぎ 12.2 / 5.0 / 29.3 / 15.2 %、同音 11.9 / 17.5 / 18.3 / 18.3 %、
順次 65.1 / 55.2 / 33.4 / 45.4 %、鳴るトラック数 drop 13.3 / 14.0 / 9.8 / 9.7・break 5.6 / 5.2 / 2.2 / 2.2。

`preset_census` (30 曲、11 章の前): lead・lead2 は `hard_hoover` 53 % / `hard_screech` 47 % (後は `hard_hoover` 60 % / `supersaw` 40 %)。bass (`reese`)・keys・vox は 100 % (脇役。rawstyle と同じ理由)。
キットの部品・pad・arp・chords は曲ごとの値の幅で 33〜53 %、perc は 83 % (タム 25 / リム 5)。

共通の検査で直した点: 色付けの種類 (`harmony_variety_and_clashes`) のため短調・フリギアの進行に iv・III を、ビルドの型の偏り
(`build_progressions`) を均す、lead2・vox の値を rawstyle と変える (`melody_parts_per_genre` は同じ音源の値の組を禁止)、
短いギャップのリバースシンバル (`rev_crash_lengths`) に `long_swell`、S/M (`stereo_width_and_mono`) のためキックの音量 0.34 (後に音量を下げるとき 0.27)・
lead2 の幅 2.2・lead のホール 0.4・アルペジオ 0.1、高域 (`master_highs`) のためハットを明るく (tone 0.85)、低域をキックに空けるため
ベースの HP 160 Hz・タムを 4・7 半音上げ・サブドロップを 0.3 に。

## 10. 出典

docs/new_genres.md N10 の [W10] (Wikipedia: Gabber)・[H1] (ガバキックの作り)・[W3] (Wikipedia: Happy hardcore)・[R1]。

## 11. 本場との照合 (2026-12-16)

ユーザーの指摘 (本場の曲と比べてジャンルに沿っていないものが多い。雰囲気でなく作り方を調べて直す) を受けて、制作の解説・百科事典・記事・
サンプルパックの説明を調べ (11.1)、いまの出力を数え (11.2)、差を直した (11.3)。手順は rawstyle の 10 章・happy-hardcore の 11 章と同じ。

### 11.1 調査の要点

数字まで裏が取れたのは BPM とキックの作りの手順だけ。構成の小節数・旋律の音数・ハットの置き方は、生成記事らしいページ (beatkey・suno・
technomag) か近いジャンルの資料しか無い。音楽学の論文 [G16] は本文を読めていない (検索の抜粋だけ)。

複数の出典で一致した点:

| 点 | 内容 | 出典 |
|---|---|---|
| BPM | gabber 全体 140〜190、mainstream 160〜180 (165〜180)、90 年代中ごろのロッテルダムはそれより速め | [G1] 「between 140 and 190」、[G2] 「165 to 180」「160-180」「a bit slower than the Rotterdam style of the mid-1990s」、[G9] 170〜200、[G4] 140 → 170 → 200 |
| キックの作り | 909 (または Alpha Juno) のキックを過大入力して矩形に近くなるまでクリップ。ピッチは落ちながら持続が伸び、旋律的な音程を持つ | [G2] 「clipped into a distorted square wave with a falling pitch」「develops a melodic tone」、[G3] 「morphs into a square wave」、[G5] [G6] |
| フーバー | Alpha Juno の「What the」が元 (Mentasm)、本体のコーラスが要る | [G3] [G7] [G8] |
| 声ネタ | 映画のサンプル、叫ぶ・ピッチを変えた・歪ませた声、MC | [G1] 「roared vocals」、[G2] 「screamed, pitch shifted, or distorted」、[G4]、[G10] |
| 全体の歪み | 全体を過大入力して歪ませる | [G1] [G2] [G4] |

1 つの出典だけの点:

- 手順: 909 を「+40 dB」ほど上げる → EQ で中域を削り低域を上げる → もう一度歪ませる [G5] (いまの `mixed` の 2 段のクリップと同じ順)。
  長い減衰の 909 を選び 12 dB 上げるのを繰り返す [G6]。
- **キックの音程はベースラインを追う**: 「It is not uncommon for the bass drum pattern to change pitch throughout the song to follow the bass line」[G2]。
  mainstream は遅くなった分、減衰の長い深いキックになった [G2]。
- **リード**: mainstream は「clean, detuned supersaw lead, similar to uplifting trance」が多い [G2]。初期は応援歌を元にした「staccato melody
  stabbed in piercing tones」[G4]、Mentasm の「convulsive riff-pattern」[G11]。mainstream の曲は「samples and synthesized melodies」を含む [G2]。
- ハットは「hi-hat fillers」[G1]。サンプルパックにライドのループ・キックのロール (95 本)・ドラムのビルドアップが定番の部品として入る [G9] [G10]。
- キックが低域を全部担い、hardstyle のようなキックの間のリバースベースは無い [G12] (生成記事らしい。信頼度低)。
- 構成: イントロ 8〜16・本編 16〜32・ブレイク 4〜8・アウトロ 8〜16 小節 [G12]、DJ 向けの 16/32 小節のイントロ [G13] (どちらも生成記事らしい)。
- happy hardcore は「170 b.p.m., slightly slower than happy gabba」[G14]。speedcore は 300〜600 BPM (遡って 240 から) [G15]。

未確認: 旋律の 1 小節の音数・音域・反復の長さ、旋律の無いドロップの割合、ブレイクの長さと中身、キックだけの区間の割合、裏のオープンハット・
2・4 拍のクラップ (gabber に固有の出典なし)、ゲート、旋法 (フリギア・半音の動きの出典なし。「不協和」[G11] だけ)、ラウドネスの数値。

### 11.2 いまの出力との差 (30 曲。同じ指標で近いジャンルも。`gabber_source` の `--nocapture`)

| 指標 | 本場 | gabber 前 | gabber 後 | rawstyle | happy-hardcore | uk-hardcore |
|---|---|---:|---:|---:|---:|---:|
| **lead の音色: スクリーチの曲** | 無い (フーバー・スタブ・スーパーソー) | **0.47** | **0.00** | 1.00 | 0.00 | 0.00 |
| lead の音色: フーバーの曲 | 主 (early) | 0.53 | 0.60 (残りはスーパーソー) | 0.00 | 0.23 | 0.17 |
| **ドロップのキックの音程が小節の途中で変わる回数 / 小節** | ベースラインを追う (1 件) | **1.33** | **0.00** | 0.86 | 0.00 (動かない) | 0.00 (動かない) |
| ドロップのキックの音程が 2 つ以上の高さに動く曲 | 動く | 1.00 | 0.93 | – | – | – |
| ドロップで旋律の鳴る小節 | 旋律がある (mainstream) | 1.00 | 1.00 | 0.58 | 1.00 | 1.00 |
| ドロップの主旋律の音数 / 小節 | (未確認) | 3.83 | 3.83 | 1.80 | 5.43 | 3.55 |
| ドロップの主旋律の反復の周期 (小節) | (未確認) | 11.9 | 11.9 | 7.0 | 11.9 | 11.4 |
| キックだけ (音程のあるパートがベースのみ) の小節 | (未確認) | 0.15 | 0.15 | 0.13 | 0.12 | 0.10 |
| ベースのリバースベース風の型 (`bass_rev2`) の小節 | 無い (生成記事 1 件) | 0.31 | 0.31 | 0.45 | 0.00 | 0.46 |
| キックの変化 (ロール・フィル) の小節 / 曲 | 定番 (パックに多数) | 7.3 | 7.3 | 6.7 | 0.0 | 0.0 |
| ブレイクの長さ (小節) / キックの鳴る割合 | (未確認) | 7.7 / 0.00 | 同じ | 10.4 / 0.00 | 8.0 / 0.03 | 14.5 / 0.00 |
| 旋法 (短調 / フリギア) | 暗い (フリギアは未確認) | 19 / 11 | 同じ | 16 / 14 | 長調 24 | 短調 24 |
| BPM | 140〜190 (mainstream 160〜180) | 175〜190 | 同じ | 150〜158 | 166〜176 | 168〜176 |

外れの大きい順: ① **lead の半分がスクリーチ** (rawstyle の音。gabber の出典はフーバー・スタブ・スーパーソーだけ) ② **キックの音程が拍ごとに
旋律を弾く** (rawstyle の前の作りを写したもの。出典は「ベースラインを追って変わる」) ③ リバースベース風のベースの型 (出典は生成記事 1 件だけ)。
ほか (BPM・キックの 2 段の歪み・ロール・短調・ドロップの和音なし) は合っているか、出典が無い。

### 11.3 直した点

- **lead の音色** (`LEADS`): `hard_screech` 0.45 をやめ、`hard_hoover` 0.65 / `supersaw` 0.35 に (early のフーバー [G3] [G7]・mainstream の
  デチューンしたスーパーソー [G2])。スクリーチ専用の cutoff・reso の分岐を外した (乱数の順はフーバーの曲で変わらない)。
- **キックの音程** (`kick_pitch`): ドロップは拍ごとの型 (`PITCH_PATTERNS` を曲ごとに 1 つ) をやめ、コードの根音を追うだけ (`PITCH_PATTERNS[0]`)。
  小節の途中では動かない [G2]。ビルドの 7 半音上げは残す。
- 検査 `gabber_source` (30 曲、rawstyle・happy-hardcore・uk-hardcore と同じ指標): フーバーの曲 5 割以上で 3 つより多い、スクリーチ 0
  (rawstyle 9 割以上)、ドロップのキックの音程が小節の途中で動かない (rawstyle は 0.3 回 / 小節以上)、キックの変化 4 小節 / 曲以上
  (happy-hardcore・uk-hardcore は 0)、ドロップの全小節に旋律。`gabber_shape` の lead はフーバー / スーパーソー。
- アプリの説明文 (`genre_blurb`): キックは「コードの根音を追ってベースを兼ねる」、リフは「フーバー (またはスーパーソー)」に。

### 11.4 直さなかった点と理由

- リバースベース風のベースの型 (`bass_rev2` 3 割): 「リバースベースは無い」の出典は生成記事 1 件 [G12]。一方 [G2] は「キックがベースラインを
  追う」と書いており、別のベースの線がある前提にも読める。いまのベースは 160 Hz 未満を削った中域の層。共通の検査 `bass_pattern_distribution`
  (4 種以上・4 分間隔だけの小節 3 割以下) もあるので、出典が増えるまで変えない (ユーザーへの質問 1)。
- 旋律の無いドロップ (アンチクライマックス): 出典は mainstream に「synthesized melodies」があるとだけ [G2]。割合の出典が無いので足さない。
- ライドのループ・ハットのフィル: 出典はサンプルパックの中身 [G9] [G10] と「hi-hat fillers」[G1] だけで、置き方は未確認。
- 旋律の音数・反復の長さ・ブレイクの長さ: 未確認。
- BPM 175〜190: ユーザーの決定。出典の範囲 (140〜190、90 年代のロッテルダムは速め) に入る。
- 声ネタ: 声のフォルマント合成は作らない決定。
- フリギア 4 割: 出典なし (「不協和」[G11] だけ)。暗い短調系であることは合っているので変えない。

### 11.5 仮に決めた点

- フーバー 0.65 / スーパーソー 0.35 の重み: 出典は「early はフーバー」「mainstream はスーパーソーが多い」だけで比は無い — **憶測**。
  スーパーソーは uk-hardcore の主な音色でもあるので、フーバーを多めにした。
- キックの音程を「コードの根音」で追うこと: [G2] の「ベースライン」をコードの根音と読んだ (gabber のベースは根音を刻む型)。

### 11.6 ユーザーへの質問の案

1. ガバのドロップで、キックの間 (裏) に別のベースの音は鳴っていますか? それともキックだけで低音を出していますか?
2. ドロップでメロディ (フーバー・シンセ) が鳴らず、キックと声ネタだけで押す区間はよくありますか? (ある / ときどき / ほとんど無い)
3. メロディの音色は、フーバー (うねる太い音) とスーパーソー (トランスのような明るい音) のどちらが多いですか? ほかに目立つ音 (短いスタブなど) はありますか?
4. ブレイク (キックが止まる所) の長さはどのくらいですか? (8 小節くらい / 16 小節くらい / もっと長い) 中身はメロディですか、声ですか?
5. ハイハットは、裏拍のオープンハットとライド (シャーンと続く音) のどちらが目立ちますか?
6. キックの音程は、コードが変わるときに一緒に変わりますか? それとも 1 曲ずっと同じ高さですか?

### 11.7 出典

- [G1] Wikipedia: Gabber https://en.wikipedia.org/wiki/Gabber
- [G2] Wikipedia: Mainstream hardcore https://en.wikipedia.org/wiki/Mainstream_hardcore
- [G3] MusicRadar: The beginner's guide to hardcore https://www.musicradar.com/news/the-beginners-guide-to-hardcore
- [G4] CTM Festival magazine: Gabber overdrive https://www.ctm-festival.de/magazine/gabber-overdrive
- [G5] The Hardcore Overdogs (製作者のブログ): 90s kick tutorial https://thehardcoreoverdogs.blogspot.com/2024/08/production-tutorial-how-to-create-90s.html
- [G6] Renoise フォーラム: old school gabber kicks https://forum.renoise.com/t/old-school-gabber-kicks-production-method/43338
- [G7] Attack Magazine: liquid hoover bass https://www.attackmagazine.com/technique/synth-secrets/liquid-hoover-bass/
- [G8] gearnews: Roland Alpha Juno https://www.gearnews.com/roland-alpha-juno-synth/
- [G9] Loopmasters: Gabba 909 https://www.loopmasters.com/genres/74-Hard-Dance/products/1066-Gabba-909
- [G10] Loopmasters: Early Hardcore Reborn https://www.loopmasters.com/genres/113-Hardcore/products/21138-Early-Hardcore-Reborn
- [G11] Wikipedia: Hardcore (electronic dance music genre) https://en.wikipedia.org/wiki/Hardcore_(electronic_dance_music_genre)
- [G12] beatkey: How to make gabber (生成記事らしい。信頼度低) https://beatkey.pages.dev/how-to-make-gabber-music
- [G13] suno: hardcore techno (自動生成の説明。信頼度低) https://suno.com/music-library/genres/hardcore-techno
- [G14] Wikipedia: Happy hardcore https://en.wikipedia.org/wiki/Happy_hardcore
- [G15] Wikipedia: Speedcore https://en.wikipedia.org/wiki/Speedcore
- [G16] Rietveld: Gabber — Techno meets Metal (本文は未確認) https://openresearch.lsbu.ac.uk/download/848ef23b655fe6a5ee37b75eb6a46ce5a65196ac88b05273d4946efeed57d0ee/284650/Gabber_Techno%20meets%20Metal-EDITS-6AUG2020-ACCEPTED.pdf
