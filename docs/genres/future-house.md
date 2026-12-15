# Future House (`future-house`) の作曲ルール

docs/new_genres.md N3.5 の案を出発点に、実装の値で直したもの (2026-12-15)。

- 実装: `crates/compose/src/compose/genre/future_house.rs` (`seed_salt`: 19、別名 `futurehouse`、系統 `Group::House`)
- テストと基準: `crates/compose/src/compose/tests/genre/future_house.rs`、曲全体を描画するテストは `tests/render/genre/future_house.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/future-house.txt`
- 音色: `crates/core/src/synth.rs` のプリセット `metal_mid_bass`・`clang_mid_bass` (このジャンルで足した共通の部品 = メタリックなミッドベース)

## 1. テンポ・拍子・キー

- 124〜128 BPM (中央 126)。出典の範囲は 126〜128 (120〜130 の幅) [W5]。deephouse (〜125)・pianohouse / proghouse (〜128)・tech-house・
  electro-house (126〜)・bigroom (126〜)・peaktime と重ねて繋がる。
- スケール: 短調 0.4・ドリア 0.2・長調 0.3・ミクソリディア 0.1 (長調系 4 割。electro-house の 1 割より明るい。フリギアは使わない)。
  `LIMITS.minor_max` 0.75 (短調系 6 割 + 余裕。N3 の案の値)。
- 明るさの設定: リディア・長調・ミクソリディア・ドリア・短調。
- 転調しない。

## 2. 曲構成

- `Family::Dance`、構成の型 drop_break。構成・変わり目は electro-house (big room 由来) を土台にした。
- ビルドは 8 小節が主 (`build16` 0.1。16 小節は 1 割)、フェイク 0.1、ダブルドロップ 0.25、ドロップ直前の無音 0.5。
- 谷はブレイク (ピアノの和音) が主: Br8 0.4・Br16 0.3・Groove8 0.2・FakeBuild 0.1。
- ビルドではブレイクの鍵盤のフックの断片を詰める (`build_lead`)。詰める鍵盤はビルドの間だけ中央に寄せる (`Hooks::mixed`、9.2)。

## 3. コード進行

- ディープハウス寄りの 7 度: 短調 i7–VI–III–VII・i7–iv7・i–VI–VII・i7–III–VI–VII、長調 Imaj7–vi7–IV–V・IV–V–vi7–I・Imaj7–IVmaj7、
  ミクソリディア I–bVII–IV。ドロップはフックの下で 2〜4 和音のループ (`hook_shapes` loop 0.6・slow 0.4)。
- 彩り: ドリアの IV・借用の iv・bVI–bVII・副属和音。sus 0.4。
- ビルドの和声から hold (ロングトーンが同じ音に留まる) を外した。

## 4. ドラム

- キット `house`、2・4 拍のクラップ、16 分 / 8 分のハット、裏のオープンハット (`offbeat`)。ゴーストキック (サイドチェイン) あり。
- **弱いシャッフル** (ガラージ寄り): `swing` 34・35・35.5 (53.1〜55.5 %) をハット・シェイカー・パーカッション・スタブに。サブと主役の
  ミッドベースはストレート (裏の跳ねは主題の型で出す)。実測 hat 54.4 %・chords 54.0 %。
- パーカッション: リム・コンガ風のタム・高いリム (`perc_house`・`perc_deep`)。

## 5. ベースライン

- 低域は `bass` (サブ: `sub_bass` をローパス 160 Hz、深いサイドチェイン、音量 0.23)。型はハウスの裏打ち `bass_off`・ディープハウスの `bass_deep`・
  `bass_dot8`・`bass_off16`。
- ドロップの主役のミッドベースは主旋律のトラック (6 章)。

## 6. メロディ / リード

- **主題はベースのフック** を主旋律のトラック `lead` に置き、音色を金属的な FM のミッドベースにする (electro-house の `DirtyMidBass` と同じ置き方)。
- リズム (`FUTURE`): 8 分の裏 (16 分の位置 2・6・10・14) に跳ねる短い音 (16 分 + 休み) と 8 分を混ぜた 1 小節の型 8 つ。句末の型は 8 分以上で落ちる。
  音数 3〜6、音域 −5〜+7 度、オクターブの跳躍 (`p_oct` 0.5)。反復は 1 小節の型を同じ音のまま返す (Same / Hook / Fake)。
- ドロップのハモリ (`lead_harm`) は 3 度・6 度下を先に (明るい和音)。ミッドベースは 2 声。
- 鍵盤 (ヴァースの予告・ブレイク): ハウスのピアノ (`house_piano`) か明るいプラック (`bigroom_pluck`)。

## 7. 音色・編成

- **`metal_mid_bass` (新規、crates/core)**: 比 2 の FM (矩形に近い中空の音) + 1 オクターブ上の矩形 (0.3。メタリックベースの作り [A1] の「2 つ目を +12」)。
  発音の頭 100 ms だけ変調を深く (env2 → fm +3.5) し、音程を 3 半音上から落とす (env2 → pitch。弾む頭)。アタック 1 ms・減衰 180 ms・
  サステイン 0.45 (硬く短い)。ローパス 2.5 kHz をフィルタエンベロープ (+1.5 oct) と強弱で開く。モノ・グライド 20 ms。高い音ほど変調を浅く (keytrack → fm −0.5)。
- **`clang_mid_bass` (新規)**: 比 √2 の FM (側帯波が基音の整数倍に乗らない鐘の金属音)、矩形のサブ (0.2) で音程を支え、頭は変調 +4.5・音程 5 半音上から。
- 2 つを曲ごとに選ぶ (専用の乱数 `preset:future-house`、30 曲で clang 16・metal 14)。曲ごとに変調の深さ (0.8〜1.3)・カットオフ (2.2〜3.4 kHz)・歪み。
- ミッドベースのチェーン: EQ (hp 90、1.5 kHz +2) → `drive` (1.2〜1.8、mix 0.35。薄く) → EQ (lp 9 kHz、3 kHz +1.5) → サイドチェイン (7 dB) →
  3/8 拍のディレイ (薄く) → ホール (mix 0.3)。ユニゾン 2 (spread 1.0)・2 声。2 小節で開閉するゆっくりしたフィルタの揺れ (lfo 0.4 oct、8 拍)。
- 上物: スタブ (`house_stab` / `deep_stab`、ディープハウスの型 `dstab_off7`・`dstab_push7` の 7 度の和音、スウィング)、ドロップはパッドを外してスタブだけ。
  パッド `warm_pad`、ビルドのロングトーン `air_pad` / `string_pad`、アルペジオはプラック、最後のドロップの重ねは `techno_fm_pluck`。
- 声ネタ (フォルマント) は作らない (ユーザーの決定)。ステップ型 LFO は使っていない。
- 広がり: ミッドベースは中央のまま、ユニゾンの spread とホールで横を作る。スタブ `width` 1.8、鍵盤 1.6、パッド 1.7、サブは控えめ。
- バッキング: ヴァースは元のまま 0.4・offpush 0.3・push2 0.3、ドロップは元のまま 0.6・dot8 0.4、合いの手 0.15、食い 0.35、アルペジオ oct / updown。

## 8. 単調さ回避

- 曲ごと: ミッドベースの音色 (2 種)・変調の深さ・カットオフ・歪み、スタブの音色 (2 種)・カットオフ、鍵盤 (2 種)、ロングトーン (2 種)、スタブの型 (2 つ)、
  ベースの型、バッキングの型、スケール (4 つ)、構成、スウィングの量 (3 つ)。

## 9. 検証と実測

### 9.1 検査

- 作曲だけ: `IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 --skip tests::render`。
  描画: `IBGM_GENRES=future-house ... tests::render` (`future_house_loudness` と共通の描画の検査)。
- `future_house_shape` (20 曲): 124〜128 BPM、2:00〜5:00、主旋律のトラックが `metal_mid_bass` か `clang_mid_bass` で 2 種とも出る、ドロップにパッドが無い、同じ seed で同じ譜面。
- `future_house_character` (30 曲、同じ seed の electro-house と比べる): 決め手が計測に出る (9.3)。
- `future_house_loudness` (seed 1〜12 と 42・20261210): RMS −17〜−14 dBFS、peak −1.3 dBFS 以上、モノラル化 −1.5 dB 以内、ばらつき 2 dB 以内。
- 基準 `LIMITS`: `minor_max` 0.75。キックは見ない (キット house のまま)。

### 9.2 共通の検査で直したこと (どれも例外を足さずにジャンルの値で)

| 落ちた検査 | 原因 | 直し方 |
|---|---|---|
| `filter_moves_in_songs` | フィルタが動くトラックが 2 本 (electro-house はミッドベースの 16 分の LFO があった) | ミッドベースに 2 小節周期のゆっくりした揺れ |
| `bass_pattern_distribution` (4 分間隔だけの小節 42 %) | サブの型が裏打ち `bass_off` に偏った | `bass_deep` を主に |
| `melody_quality` (同音の割合 0.42) | 動きの型の共通音保持 (Common) が多い | Common 0.35 → 0.15、Repeat を減らす |
| `melody_quality` (同音連続 5〜6、seed 20261210) | 16 小節のビルドのロングトーン (`pre_chorus`) が同じ音に留まる | ビルド 16 を 0.1 に、主題の音域を −5 から (ロングトーンの上り幅) |
| `melody_quality` (リズムの種類 4) | 型が少ない | 型を 8 つに、変異 0.45 |
| `last_drop_full_harmony` | 16 分の短い音ばかりで、途中のドロップも「ほぼ全部和音」に数えられた | 型に 8 分を混ぜる |
| `four_bar_grid` | 自前のスタブの型 (16 分の音) がスウィングで小節線を越えた | ディープハウスのスタブの型 (`dstab_*7`) を借りる |
| `stereo_width_and_mono` (L−R、ビルド 3〜6 dB) | 共通のパンで片側 (−0.55) に置いた鍵盤が、ピアノのブレイクの直後のビルドで大きなロールを詰める | `Hooks::mixed` でビルドの間だけ鍵盤を中央に。ハウスのピアノを 0.6 倍 |
| `stereo_width_and_mono` (S/M −10.9 dB) | 主役が中央 | ミッドベースのホール mix 0.3・スタブ / 鍵盤の Width・サブを控えめ |

### 9.3 計測 (2026-12-15、Apple M4、main db7c4e4 + この枝)

**区別** (`genre_character_report`、`CHARACTER_SEEDS=30`)。いちばん近いのは electro-house (構成の土台が同じ)。比 = 相手との一致 / future-house 内の一致:

| 次元 | future-house 内 % | electro-house と % (比) | bigroom と % (比) | deephouse と % (比) |
|---|---:|---:|---:|---:|
| 主題のリズムの型の素材 (共有数) | 10 | 0 (0.00) ○ | 0 (0.00) ○ | 0 (0.00) ○ |
| 主題のリズム (1 小節) | 9 | 4 (0.44) ○ | 0 (0.00) ○ | 0 (0.00) ○ |
| 主題のリズム (2 小節) | 9 | 4 (0.44) ○ | 0 (0.00) ○ | 0 (0.00) ○ |
| 主題の頭 2 拍のリズム | 19 | 14 (0.74) ○ | 1 (0.05) ○ | 0 (0.00) ○ |
| 主題の開始 | 35 | 28 (0.80) | 28 (0.80) | 35 (1.00) |
| 主題の反復の構造 | 75 | 68 (0.91) | 0 (0.00) ○ | 12 (0.16) ○ |
| 主題の輪郭の上下 | 4 | 4 (1.00) | 2 (0.50) ○ | 3 (0.75) ○ |
| フレーズ末の向き | 13 | 14 (1.08) | 12 (0.92) | 15 (1.15) |
| 山と谷の交替 | 19 | 22 (1.16) | 17 (0.89) | 0 (0.00) ○ |
| 構成の骨格 | 3 | 3 (1.00) | 3 (1.00) | 0 (0.00) ○ |
| 編成の重なり: drop | 84 | 88 (1.05) | 60 (0.71) ○ | 67 (0.80) |
| 編成の重なり: break | 80 | 84 (1.05) | 56 (0.70) ○ | 22 (0.28) ○ |

electro-house との 0.8 倍未満の次元は 4 つ (基準は 3 つ以上)。構成・編成は electro-house とほぼ同じ (土台が同じため。9.4)。

**決め手** (`future_house_character`、30 曲、同じ seed の electro-house):

| | future-house | electro-house |
|---|---:|---:|
| 長調系の曲 | **0.47** | 0.07 |
| ドロップの主旋律の平均の音価 | **0.39 拍** | 0.55 拍 |
| ドロップの主旋律の 8 分の裏の打点 | **0.63** | 0.33 |
| オクターブ以上の跳躍 | 0.02 | 0.006 |

主役の音 (同じフレーズを主旋律のトラックのチェーン込みで): 重心 `metal_mid_bass` 1543 Hz・`clang_mid_bass` 1218 Hz (`dirty_mid_bass` 567 Hz)、
2k–8k の帯域 −4.7 / −5.8 dB (dirty −9.4 dB)、−20 dB までの減衰 165 ms (dirty 1655 ms)。
倍音の非整数性 (持続音の 8192 点のスペクトルで、基音の整数倍 ±3 ビン以外のエネルギーの割合): `metal_mid_bass` −41 dB (C4)・−43 dB (F5)、
`clang_mid_bass` −2 dB・−5 dB (非整数比の側帯波が大半)。

`genre_sound_report` (`GS_SEEDS=10`・`GS_MIX=3`): 主旋律の単体 metal 重心 1825 Hz・clang 1068 Hz (electro-house の dirty 656 Hz)。
ドロップの帯域 (3 曲) <120 / 120–500 / 500–2k / 2k–8k / >8k: −3.0〜−3.7 / −3.9〜−4.5 / −9.9〜−11.5 / −14.2〜−15.3 / −15.1〜−15.7 dB
(electro-house のドロップは 120–500 が −3.4〜−3.7。曲全体の帯域の差はキック・サブに隠れて小さい)。

**折り返し** (エイリアシング): 主旋律の最高音域 F5 の持続音 (変調 1.3 + 頭の +3.5〜4.5) で、10 kHz より上は −53〜−54 dB、`metal_mid_bass` の
倍音以外は −43 dB で、折り返しは聞こえる大きさに無い。

**音色の偏り** (`preset_census`、30 曲): lead 50 % (clang 16・metal 14)、chords 50 % (deep_stab / house_stab)、keys 53 %、vox 60 %、perc 60 %。
固定は bass (`sub_bass`。低域の役)・lead2 (`techno_fm_pluck`。最後のドロップの薄い重ね)・shaker (キットの音)。

**音量** (`future_house_loudness`): RMS −16.54〜−15.29 dBFS、peak −1.00 dBFS、モノラル化 −0.30〜−0.74 dB、ばらつき 1.25 dB。
`master_volume` は 1.2 (electro-house と同じ)。

**繋ぎ**: `mix` で electro-house → future-house・future-house → electro-house (`--transition long_mix --excerpt 8`): NaN 0・拍ずれ 0.00 ms・
最長無音 0。`play --device null --stop-after 3 --genre future-house,deephouse` (2 回): underrun 0・xrun 0。

### 9.4 残り (次に直すなら)

- 構成 (骨格・山と谷・編成) は electro-house と同じ値の土台なので、比が 1 前後。分ける次元は主題のリズム・頭・素材と、調・音価・裏の打点・音色。
- 主題の反復の構造 (`forms`) は electro-house と同じ表 (比 0.91)。

### 9.5 聴きどころ

- seed 1: 最初のドロップ (ミッドベースのフック、裏で跳ねる短い音)。
- seed 2: 33 小節のブレイク (ピアノ) → 41 小節のビルド (中央に寄せた鍵盤のロール) → 49 小節のドロップ。
- seed 5: 長調 (E♭ major) の明るい曲。

## 10. 出典

- [W5] docs/new_genres.md N10 の W5 (Wikipedia「Future house」)。BPM、FM のベース、メタリックで弾性のあるドロップ。
- [A1] docs/new_genres.md N10 の A1 (メタリックベースの作り: 矩形 + 2 つ目 +12、カットオフのエンベロープ、モノのグライド、ベロシティ → カットオフ)。
