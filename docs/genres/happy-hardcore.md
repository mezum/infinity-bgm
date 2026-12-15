# Happy Hardcore (`happy-hardcore`) の作曲ルール

- 実装: `crates/compose/src/compose/genre/happy_hardcore.rs` (`seed_salt`: 17、`Genre::HappyHardcore`、系統 `Group::Hardcore`)。
  別名 `happyhardcore`
- テストと基準: `crates/compose/src/compose/tests/genre/happy_hardcore.rs`、曲全体を描画するテストは `tests/render/genre/happy_hardcore.rs`
- 譜面のダイジェスト: `crates/compose/src/compose/tests/digest/happy-hardcore.txt`
- 仕様の案: docs/new_genres.md N3.3・N4.1 (ユーザーの決定: happy / UK hardcore は両方作り、調・主役の音・構成で離す)

## 1. テンポ・拍子・キー

- BPM 166〜176 (中央 171)。英国の曲は 170 前後 (new_genres.md N3.3 の出典)。4/4。
- 重ねる繋ぎ (`next_genre` の ±3 BPM・再生の各デッキ ±5%) の相手は jcore (164〜174) と、あとで足すハードコア系 (UK hardcore・gabber)。
  ほかのジャンルとは 161 BPM 未満で離れているので、相手がいないときは重ねない繋ぎ (既存の仕組みどおり)。
- スケール: 長調 0.8・ミクソリディア 0.1・短調 0.1 (長調系 9 割)。明るさの設定では Lydian / Major / Mixolydian / Minor を残す。
- 転調: 最後のサビの前で半音 / 全音上げる (`Lift::Chance(0.4)`、セクションの頭)。ほかでは転調しない。

## 2. 曲構成

- `Family::Dance`、構成の型 `Shape::Song` (jcore と同じ歌もの型): ヴァース (ピアノのスタブ) → サビ (リード + ピアノ + スーパーソーのスタブ)。
- 谷はピアノのブレイク 8 小節 (6 割) / 16 小節 (4 割)。ブレイクの後はスネアロールのギャップ (ギャップのフィルはスネア 7 割)。
- 山の数は jcore に近い (Two 0.35・Three 0.15・Early 0.2・Epic 0.3)。曲の長さは構成の生成器が 2:00〜5:00 に収める。
- イントロ / アウトロは DJ 用のビートだけの型 (DrumsFirst・BeatOnly) を 4 割。

## 3. コード進行

- 長調: I–V–vi–IV、vi–IV–I–V、I–vi–IV–V、IV–V–iii–vi (問い / 答えの 4 小節の組)。短調は 2 組だけ (曲の 1 割)。
- ビルドの和声は上昇系を控えめに (rising 0.15・accel 0.1。共通の検査 `build_progressions` の上昇の動き 0.45 以下)。

## 4. ドラム

- キット `hardcore` (新規。`gabber` の変種): 終点 56 Hz、歪み 4.5 (gabber 9)、減衰 0.08 (gabber 0.1)。120 Hz 未満の余韻 (-20 dB まで)
  は 180 ms (gabber 270 ms) で、8 分裏のベースの前に落ちる。クラップ・ハットは gabber より少し明るい。キックは主音に合わせる
  (`KickTune::Root(33.3)`)。
- 4 つ打ちだけ (jcore のブレイクビーツの型は使わない)。裏のオープンハット (`ohat_vol` 0.18)、16 分 / 8 分のハット、2・4 拍のクラップ。

## 5. ベースライン

- 8 分裏 (`bass_off`) を主に、16 分の裏 (`bass_off16`)・ギャロップ・ローリングを混ぜる (共通の検査 `bass_pattern_distribution` の
  「4 分間隔だけの小節 3 割以下」のため)。音色は明るい矩形 / saw (曲ごとに半々) + 1 オクターブ下のサイン、キックでポンプ。
  音量は矩形 0.2・saw 0.3 (矩形は基音が大きく、同じ音量ではベースが 4 dB 大きかった。9 章)。

## 6. メロディ / リード

- 歌える線 (`HAPPY`): 1 小節 4〜8 音、順次 0.85、問いと答え 0.6、弧の輪郭。jcore (6〜11 音、16 分の駆け上がり) より音数が少ない。
- リードは明るい saw (`euro_lead` 4 割) / 矩形 (`synth_square_lead` 3 割) / フーバー (`hard_hoover` 3 割、歪み + コーラス)。
  オクターブ上の重ねは矩形を混ぜたプラック。声ネタの代わり (フォルマント) は作らない。

## 7. 音色・編成

| トラック | 音色 | 役 |
|---|---|---|
| chords | `house_piano` (M1 風) を短く (D 0.5) | **主役のピアノのスタブ**。型 `hh_pno_off` (8 分裏)・`hh_pno_roll` (16 分 x.xx.xx.)・`hh_pno_332` (3+3+2) |
| stab | `hard_saw_stab` (新規) | サビの 8 分裏のスーパーソーのスタブ (`hh_saw_off`) |
| keys | `grand_piano` / `house_piano` | ブレイクの主題 |
| arp | `trance_pluck` / `pluck` / `fm_bell` (synth の 2 オペレータ FM。fm4 ではない) | ヴァース後半・サビ後半 |
| pad・pad2・vox | `warm_pad`・`air_pad`・`string_pad` | |

足した共通の部品 (ハードコア系が借りる):

- プリセット `hard_hoover`: パルス × 5 (デチューン 0.25) + 2.5 Hz の PWM、1 オクターブ下の saw、頭を 2 半音下から 120 ms でしゃくる。
- プリセット `hard_saw_stab`: saw × 7 (描画の負荷の上限) + 1 オクターブ上の矩形、LP 3 kHz をエンベロープで弾く短いスタブ。
- キット `hardcore` (4 章)。
- ピアノのスタブの型 `PIANO_STABS` (`genre/happy_hardcore.rs` の `pub(crate)` の表。和音は 3 声)。

バッキング (`GenreDef::backing`): ヴァース = 元の型 0.5 / `offpush` 0.3 / `eighth` の分散 0.2、サビ = 元の型 0.5 / `dot8` 0.25 / `off8` 0.25、
ブレイク = ストライド 0.5 / `eighth` の分散 0.5。合いの手 0.2、食い (先取り) 0.35。アルペジオは updown・up・oct の 16 分。

## 8. 単調さ回避

曲ごとに変わるもの: リード (3 種)、アルペジオ (3 種)、ベースの波形 (2 種)、鍵盤 (2 種)、ピアノのスタブの型 (3 種 + バッキングの作り直し)、
ベースの型、構成 (山の数・谷の長さ)、転調の有無。

## 9. 検証と実測

作業中の検査: 作曲だけ `IBGM_TEST_JOBS=2 cargo test --release -p ibgm-compose -- --test-threads=2 --skip tests::render`、描画は
`IBGM_GENRES=happy-hardcore ... tests::render`。

基準 (`LIMITS`): `minor_max` 0.2 (短調の重み 0.1 に余裕)。キックの `kick_punch` の基準は置かない (既定)。

ジャンル専用のテスト (`tests/genre/happy_hardcore.rs`):

- `happy_hardcore_shape` (20 曲): BPM・長さ 2:00〜5:00・8 小節単位、fm4 を使わない、キックはキット hardcore、サビ全部に chords と stab、
  最後のサビに arp と lead、ブレイクビーツの型が無い、ブレイクのある曲 7 割以上 (実測 20 / 20)、同じ seed で同じ譜面、譜面の往復。
- `happy_hardcore_character` (40 曲): 決め手が計測に出る。実測 長調系 0.88・サビの小節にピアノのスタブ 1.00・ヴァース / サビの 4 つ打ちの小節 0.92。
- `happy_hardcore_parts`: フーバー・スタブ・キット hardcore を単体で描画 (NaN・peak・既存との音量差、キットの各部品は basic と ±5 dB)。
  実測 `hard_hoover` -17.7 dB (`euro_lead` -20.9)、`hard_saw_stab` -29.1 dB (`stab` -31.4)、キックの余韻 hardcore 180 ms / gabber 270 ms。

描画 (`tests/render/genre/happy_hardcore.rs`、2026-12-15、Apple M4):

- `happy_hardcore_loudness` (seed 1〜12): RMS -15.76〜-14.14 dBFS (平均 -14.9)、peak -1.00 dBFS、モノラル化 -0.33〜-0.70 dB、ばらつき 1.62 dB。
  `master_volume` 1.15 (jcore と同じ)。-14.5 寄りにするには上げたいが、seed 7 が -14.14 なので上げると上限 -14 に近づく (仮に据え置き)。
- 曲ごとの音量のばらつき (2026-12-16、docs/loudness_sweep.md 1 章): seed 1〜12・101〜130 で上限寄り (116 が -14.09、別の検証で 62 が -14.20)。
  原因はベースの波形: 矩形と saw が同じ音量 0.3 で、矩形の曲のベースの寄与が 4 dB 大きく (-19.6 / -23.6 dB)、曲全体が 0.85 dB 大きかった
  (上限寄りの 4 曲はどれも矩形のベース + 矩形のリード)。矩形のベースを 0.2 に。42 曲で RMS -15.76〜-14.09 → -15.76〜-14.60 dBFS
  (ばらつき 1.67 → 1.16 dB)、peak -1.00、モノラル化 -0.77 dB 以内。テストに seed 62・116 を足した (後: -14.73・-14.60)。
- `happy_hardcore_low_end` (jcore の `low_overlap`): seed 1〜6 で裏の濁り -8.9〜-3.1 dB (jcore の基準 +7 より 10 dB 低い。キックの尾が短く、
  裏のベースが裏の主役)、頭のぶつかり -15.4〜-9.1 dB。基準は濁り +3・ぶつかり -6。

共通の検査で直した点: 和音の積み方を 4 声 `[1 5 8 10]` → 3 声 `[1 3 5]` (分散で 2 音ずつ鳴らすとトップノートが 9〜12 半音跳ぶ:
`chord_parts_move_smoothly`)、ビルドの上昇系を減らす (`build_progressions`)、ベースに 16 分の裏・ギャロップ・ローリングを混ぜる
(`bass_pattern_distribution`)、オケヒの合いの手を使わない (`orch_fill_places` の対象外)、和音のリバーブを外す (`sound_chains` の 7 本まで)、
lead2・vox を他ジャンルと別の値に (`melody_parts_per_genre`)、ピアノを主旋律より 4 dB 以上小さく (`lead_stands_out`)、
和音・スタブ・アルペジオを広げる (`stereo_width_and_mono` の S/M -10.5 dB 以上)。

### 区別の計測 (いちばん近い jcore と。30〜40 曲 / ジャンル)

`genre_character_report` (CHARACTER_SEEDS=30) の一致の確率 (%)。基準「jcore との一致 < ジャンル内 × 0.8」:

| 次元 | happy 内 | happy–jcore | 比 | 基準 |
|---|---:|---:|---:|---|
| 主題のリズム (1 小節) | 13 | 0 | 0.00 | 満たす |
| 主題の頭 2 拍のリズム | 21 | 0 | 0.00 | 満たす |
| 主題の反復の構造 (2 小節 × 4) | 49 | 38 | 0.78 | 満たす |
| 構成の骨格 | 8 | 4 | 0.50 | 満たす |
| 構成 (長さ付き) | 2 | 1 | 0.50 | 満たす |
| 主題のリズムの型の素材 (cells + tails の共有数) | 9 | 0 | 0.00 | 満たす |
| 編成の重なり: verse (Jaccard) | 91 | 76 | 0.84 | 満たさない |
| 編成の重なり: drop | 95 | 86 | 0.91 | 満たさない |
| 編成の重なり: break | 82 | 74 | 0.90 | 満たさない |
| 主題の開始 | 52 | 58 | 1.10 | 満たさない |

数値の指標: 音数 / 小節 happy 5.4・jcore 8.3、16 分裏 2.2 %・33.3 %、跳躍 27 %・23 %、拍またぎ 4.9 %・12.2 %。

`backing_rhythm_report` (40 曲): ヴァースの chords は jcore に無い (jcore のヴァースはパッドとアルペジオ) → 一致 0。刻む和集合のヴァースの最頻の型は
happy が 8 分 (`0,6,12,…` 28 %)、jcore が 16 分 (100 %)。サビの chords の最頻の型は同じ 8 分裏 (`6,18,30,42`。一致 17 %)。

決め手 (`happy_hardcore_character`): 長調系 0.88 (8 割以上)、サビのピアノのスタブ 1.00、4 つ打ち 0.92。jcore は短調 0.45 の重み・
fm4・ブレイクビーツの型 6 割。

`preset_census` (30 曲): chords (`house_piano`)・stab (`hard_saw_stab`) は 100 % (ジャンルの決め手として固定)。ほかは最頻 53 % 以下
(lead 47 %・arp 30 %・bass 50 %・keys 53 %・lead2 63 %・vox 60 %・pad2 50 %)。

転調はサビ前の上げだけ (`away` 0。一時転調はしない)。

## 10. 出典

docs/new_genres.md N10 の [W3] (Wikipedia: Happy hardcore)・[R1] (Red Bull Music Academy: Happy hardcore)・[T1] (Toucan Music: UK hardcore)。
