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

(実測は下に追記)

## 10. 出典

docs/new_genres.md N10 の [T1] (Toucan Music: UK hardcore)・[W3] (Wikipedia: Happy hardcore)・[R1]。
