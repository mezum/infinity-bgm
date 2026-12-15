# Tech House (`tech-house`) の作曲ルール

- 実装: `crates/compose/src/compose/genre/tech_house.rs` (`seed_salt`: 16、別名 `techhouse`、系統 `Group::House`)
- テストと基準: `crates/compose/src/compose/tests/genre/tech_house.rs`、曲全体を描画するテストは `tests/render/genre/tech_house.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/tech-house.txt`
- 仕様の案: docs/new_genres.md N3.2・N4.3。土台は deephouse.rs (groove の構成・スウィング・`tracks` で全トラックを作る形)

## 1. テンポ・拍子・キー

- 123〜128 BPM、4/4。deephouse (118〜125)・pianohouse・proghouse・peaktime と ±3 BPM で重なり、重ねる繋ぎの相手になる。
- スケール: 短調 0.5・ドリア 0.4・ミクソリディア 0.1 (短調系 9 割。`LIMITS.minor_max` 0.95)。明るさの設定で残すのは長調・ミクソリディア・ドリア・短調。
- 転調しない。

## 2. 曲構成

- `Family::Dance`、構成の型 groove (ビルド 16 は無し、ギャップ 0.15、フェイク無し、ダブルドロップ 0.3)。谷は 16 小節のヴァースが主
  (Groove16 0.5・Br8 0.25・Groove8 0.25)。
- イントロはビートから入る型が多い (DrumsFirst 0.4・FilterOpen 0.3・Standard 0.2・Teaser 0.1)、アウトロは BeatOnly 0.4・Strip 0.3・FilterClose 0.3。

## 3. コード進行

- 1 和音の停滞か i–VII (各和音 2 小節以上)。短調 4 種・長調 2 種・ミクソリディア 2 種。
- 彩りは少しだけ (ドリアの IV・借用の iv・副次ドミナント、`hook_colors` 0.3)。共通の検査 (`harmony_variety_and_clashes` の彩り 3 種以上) のため 0 にはしない。

## 4. ドラム

- キット `techno` (909 寄りの硬く短いキック・暗いハット)。キックは −2〜0 半音 (低め)。新しいキット `tech` は作らなかった (7 章)。
- クラップ 2・4 拍、裏のオープンハット、ヴァース 8 分・ドロップ 16 分のハット (刻みの変種は HAT16・HAT8・CLAP)、シェイカー (`house: true`)。
- **シャッフル**: 16 分のスウィング 35 / 36 / 37 (/128 = 54.7 / 56.3 / 57.8 %) を曲ごとに。ハット・シェイカー・パーカッション・ベース・スタブに掛け、キック・クラップはストレート。
- **パーカッション**: 新しい型 `perc_tech` (2 小節のコンガのシンコペーション)・`perc_tech2` (リムの 3-3-3-3-2-2)・`perc_tech3` (16 分の裏)。
  音はコンガ風の高いタム / 乾いたリム / 低めのリムから曲ごとに。ヴァースは頭から (共通の編曲は 16 小節のヴァースの後半だけなので `verse` で前半にも置く)。

## 5. ベースライン

- **転がるベース**: 16 分の 1・5・9・12・15 番目 (`bass_tech`) とその変種を rhythm.rs に足した (共通の部品。テックハウスで初めて使う):
  `bass_tech_oct` (12 番目をオクターブ上)・`bass_tech_half` (5 番目を抜いたヴァース向け)・
  `bass_tech_roll` (拍の 4 つ目の 16 分に弱いゴーストノートを足した密な版)。
  12 番目を下の 7 度にする版も試したが、リードのハモリと半音でぶつかる (`lead_harmony`) ので外した。
- 主パターン: bass_tech 2・oct・roll、ヴァース: half・tech・oct、2 回目以降のドロップの密: roll。
- 音色: DeepRollBass (deephouse の bass_tech と同じ短い saw) / TechnoBass を半々。ドライブ・深めのサイドチェイン。

## 6. メロディ / リード

- 主題はリフ (`TECH`): 3〜5 音、音域は `lo` −2・`hi` 5 (仕様の「5 度以内」より広い)、跳躍は 5 度まで、16 分のシンコペーション、2 小節単位。
  拍頭の長めの音で終わる型 (`tails`) を混ぜる (ハモリ `lead_harmony` は拍頭の 1 拍以上の和音の音が要る)。
- 共通の旋律の検査 (`melody_quality`) はフック寄りのジャンルの一覧に入らない (共通のテストは触らない約束) ので、2 度の割合・
  音価の種類・リズムの種類・強拍の和音の音の割合を満たすよう `Figure::Line` 0.55・`Arp` 0.35 を主に、`step` 0.5、
  弱起 0.9 (セクション頭)・0.2 (途中)、動き方は Chord・Common・Guide (Tension は強拍の和音の音が 0.30 まで下がるので外した)。
  そのため音域・音の数は仕様より広く、リフというより短いフレーズ寄り。
- 音色 (曲ごとに 1/3 ずつ): オルガン寄りのスタブの単音 / テクノのスタブの単音 / 短く切ったパルスのリード。ハモリが付くよう 2 声以上。

## 7. 音色・編成

- 和音: **ほぼ無い**。スタブは 1 小節に 1 発 (`thstab_and`・`thstab_two`・`thstab_push`、ジャンルのファイルで登録)、バッキングの
  `tech_one` (2 小節に 1 発) をヴァース 0.7・ドロップ 0.5。合いの手は入れない。パッドはブレイク・ビルドと、ドロップの山の 8 小節だけ
  (共通の編曲がヴァースに置く `pad7` は `arranged` で外し、ドロップの `pad7` は後半 8 小節だけ残す)。高域のパッド `pad2` は山の 8 小節に重ねる。
  パッドを全部外すと広がりが足りない (`stereo_width_and_mono` の Side / Mid が −12 dB、基準 −10.5) ので、この量に落ち着いた。
- 上の重ね (`lead2`): TechnoPluck / TechnoFmPluck を半々 (peaktime と同じ候補。1 つに固定すると `preset_census` で 100 % になる)。
- スタブの音色: DeepStab / TechnoStab / TechnoPercStab (1/3 ずつ)。
- 足したもの: ベースの型 4 つ (rhythm.rs `BASS` の末尾)、パーカッションの型 3 つ (compose.rs `PATTERNS` の末尾)。プリセット・キット・音源の WASM は足していない。

## 8. 単調さ回避

- 曲ごと: BPM、スケール、ベースの型と音色、リード・スタブの音色、パーカッションの型と音、スウィングの量、ディレイの長さ、カットオフ。
- 2 回目以降のドロップは 35 % で密なベース、刻みの変種 (ハット・クラップ)。

## 9. 検証と実測

(2026-12-15、main 5c5013a + この枝、Apple M4)

- 作業中の検査: 作曲だけ `IBGM_TEST_JOBS=2 cargo test --release -p ibgm-compose -- --test-threads=2 --skip tests::render`、描画は
  `IBGM_GENRES=tech-house ... tests::render`。
- `tech_house_shape` (20 曲): ベースの 16 分の位置 (ドロップ・ヴァース) の 8 割以上が 1・5・9・12・15 (実測は各 18 % 前後、計 9 割)、
  ハットのスウィング 54〜58 %、同じ seed の deephouse よりスタブ (chords) の発音が 0.55 倍以下・和音 (chords・pad・pad2) が 0.7 倍以下・
  ベースとパーカッションの発音が多い。実測 (1 小節あたり、tech-house / deephouse): ベース 5.33 / 5.00、和音 1.57 / 2.55
  (うちスタブ 0.91 / 1.84)、パーカッション 18.81 / 14.17。
- `tech_house_loudness` (seed 1〜12 を描画): RMS −17〜−14 dBFS、peak −1.3 dBFS 以上、モノラル化 −1.5 dB 以内、ばらつき 1.5 dB 以内。
  実測: RMS −16.5〜−15.5 dBFS、peak −1.0、モノラル化 −0.31〜−0.71 dB、ばらつき 0.95 dB (`master_volume` 1.2 のまま)。
- deephouse との区別 (`genre_character_report`、`CHARACTER_SEEDS=30`。ジャンル内の一致 % と deephouse との一致 %、0.8 倍未満に ○):

  | 次元 | tech-house 内 | tech–deep | |
  |---|---:|---:|---|
  | 主題のリズムの型の素材の共有数 | 9 | 0 | ○ |
  | 主題のリズム (1 小節) | 6 | 0 | ○ |
  | 主題の頭 2 拍のリズム | 9 | 2 | ○ |
  | 主題の開始 | 49 | 26 | ○ |
  | 主題の輪郭の上下 (最初の 6 音程) | 6 | 3 | ○ |
  | フレーズ末の向き | 17 | 13 | ○ |
  | 主題の反復の構造 | 14 | 11 | ○ (0.79) |
  | 編成の重なり: break | 94 | 75 | ○ |
  | 編成の重なり: verse / drop | 95 / 98 | 83 / 86 | |
  | 構成の骨格 | 5 | 7 | |

  `backing_rhythm_report` の chords の最頻の型の一致: tech-house 内 72 %、deephouse–tech-house 29 %。

## 10. 出典

docs/new_genres.md N10 の [N2] (Native Instruments の tech house の作例)・[W2]。
