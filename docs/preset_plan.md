# 組み込みのプリセット・キットを増やす案 (調査、2026-12-14)

**案の一部は実装済み。** 入れたものの記録は 4.2.1・5 章。ほかは着手前 (2026-12-14) の調査で、音色・キットの数は当時のもの。

**この文書は調査と案だけで、作曲・音源のコードは変えていない。** 基準は main f0afebd。足したのは計測用の `#[ignore]` テスト
`preset_census` (`crates/compose/src/compose/tests/reports/preset_census.rs`) だけ。
**[事実]** = コード・計測で確かめたこと、**[推測]** = 見積り・判断、**(補)** = docs に無く一般的な知識で補ったジャンルの慣習。

## 0. 結論

- [事実] 組み込みの音源は、シンセのプリセット 107 種 (`Preset`、`crates/core/src/synth.rs`)、ドラムのキット 13 種 (`DrumKit`)、
  fm4 の音色 5 種 (`genre/jcore.rs` の関数)。**キットはジャンルごとに 1 つに固定**で、曲ごとに変わるのは部品の変種 3 通り (`var`)
  とキックの音程だけ。キックの「2 曲で同じ音」の確率は 14 ジャンルとも 35%。
- [事実] 計測 (14 ジャンル × 50 曲、作曲だけ): 主なパートで 2 曲が同じ音色になる確率が高いのは
  **jcore (ベース・コード・アルペジオ・鍵盤が 100%、しかも曲ごとの値の揺らぎも 0)**、**euphoric (ベース・コード・鍵盤・高域のパッド・
  ロングトーンが 100%)**、**bigroom のリード 64%・melodicdubstep のベース 62%**、2 種類しか無いリード (uplifting・proghouse・deephouse 54%、
  euphoric 50%)。proghouse は鍵盤とロングトーンが 100% で、リード・アルペジオ・ベースは uplifting と同じ候補を使い回している。
- 増やす順 (4 章): **(1) jcore の fm4 の音色とガバのキット、(2) euphoric のベース・コード・リード (スクリーチ) とキック、
  (3) 2 種類しかないリード (bigroom → uplifting・proghouse・deephouse・euphoric)、(4) melodicdubstep のベース、
  (5) proghouse の固有の音、(6) 1 プリセットで回している nudisco・synthwave・psytrance のベース / リード / アルペジオ、
  (7) ドラムのキットを曲ごとに選べるようにする (作曲側の変更が要る)**。
- [事実] プリセット・キットの値は本体 (`crates/core`) が解決して値で WASM に渡すので、**今の機能だけで作るプリセット・キットは
  WASM の作り直し (`cargo xtask wasm`) もハッシュ (`.src`) の更新も要らない**。要るのはステップ型 LFO などの機能の追加だけ (6.3)。
- ステップ型 LFO は、シンセの変調の入力に `step` (16 段の値、テンポ同期) を 1 つ足す形を推奨 (5 章)。サチュレーターはエフェクトの
  `drive` を既存の「段差のあるオートメーション」(同じ拍に点を 2 つ) で 16 分ごとに動かせるので、エンジンの変更は要らない。
  ユーザーへの確認は 5.5 の 4 問。

## 1. いまの仕組み

### 1.1 組み込みの音源

| 種類 | 数 | 置き場所 | 中身 |
|---|---|---|---|
| シンセのプリセット `Preset` | 107 | `crates/core/src/synth.rs` の enum (115 行) と `Preset::base` (513 行〜) | 汎用 (supersaw・pad・pluck・stab・reese・acid・sub_bass・FM 3 種・organ・ks_pluck・chip 2 種)、パッド 8、ジャンル特化 (house_*・trance_*・bigroom_*・euro_*・chip_*・techno_*・deep_*・dub_*・synth_*・disco_*・psy_*)、楽器系 12 (rhodes・wurli・grand_piano・soft_piano・string_* 4・gtr_* 4)、`orch_hit` |
| ドラムのキット `DrumKit` | 13 | `synth.rs` の enum (1836 行)・`BUILTIN` (1870)・`builtin_kit` (2055)・変種の表 `drum_var` (2306) | basic・house・trance・bigroom・euro・chip・techno・deep・dub・retro・disco・psy・hard |
| fm4 の音色 | 5 | `crates/genres/j-core/src/jcore.rs` の `fm_epiano`・`fm_bell`・`fm_bass`・`fm_brass`・`fm_lead` (321〜358 行) | `{type: fm4, …}` の値の組。プリセットの仕組みは無く、ジャンルのファイルの関数 |
| データのプリセット・キット | — | `plugins/` の YAML (`作者/名前`、`Preset::Data`・`DrumKit::Data`) | 組み込みのジャンルは使っていない |

### 1.2 作曲がパートごとの音色を選ぶ流れ

[事実] `sound::define_tracks` (sound.rs 575 行) の順:

1. **曲ごとの選択** `choose` (乱数 `sound`) と `choose_layers` (乱数 `layers`): 旧来の型のジャンル (`SoundDef::classic` が Some =
   pianohouse・uplifting・bigroom・eurobeat・proghouse) は `ClassicSound` の候補 (`Lead`・`Bass`・`Chords`・`Arp`・パッド・揺れ物・ホール) から
   1 つずつ。音源の組み立ては sound.rs の `bass`・`pad`・`chords`・`arp`・`leads` (ジャンルをまたぐ共通のコード)。
2. **フックのジャンル** (`Hooks::tracks` が Some = deephouse・peaktime・melodicdubstep・synthwave・nudisco・psytrance・euphoric・jcore) は
   ジャンルのファイルの `tracks` が全トラックを作る。候補の選択はジャンル専用の乱数 (`preset:<ジャンル>`・`preset:<ジャンル>:<役割>`)。
   チップチューンは sound.rs の `chip`。
3. **ドラム** `drums`・`kick_inst`: キットは `SoundDef::kit` の 1 つ (ジャンル固定)。部品ごとの変種 `drum_vars` (乱数 `drum-kick` など、3 通り)、
   キックの音程 `KickTune` (候補 / 主音に合わせる / 固定)、パーカッション `SoundDef::percs` (3 候補)。
4. **主旋律の層** (`sound/lead_layers.rs`): 芯 × 重ねる層 (`lead_oct`・`lead_dbl`・`lead_5th`・`lead_wide`) × アタックの層 (`lead_pluck`・`lead_click`)。
   層のトラックの音源はジャンルごとに 1 つずつ (計測で 100% と出るのはこのため。選ぶのは層の有無)。
5. **上物の型** (`sound/uppers.rs` の `TABLE`、乱数 `shape:<トラック>`): (トラック, プリセット) ごとに 2〜3 の型 (明るい / 暗い / 速い …)。
6. **主旋律の一時的な音色替え** `lead_alt` (pianohouse・deephouse・chiptune だけ)。
7. **曲ごとの揺らぎ** (`sound/vary.rs`、乱数 `timbre:<役割>`): フィルタ・エンベロープ・デチューンなどを役割の範囲で連続的に揺らす。
   ミックスの土台 (キックの音程・ベースの低域・サブ) とジャンルの型 (ゲート・ウォブル・2A03・ランブル) は揺らさない。
   **音源プラグイン (fm4) には掛からない** (下の 2.5)。

### 1.3 エフェクトのチェーン

[事実] 旧来の型のジャンルは sound.rs の役割ごとの関数 (`bass`・`pad`・`chords`・`arp`・`leads`)、フックのジャンルはジャンルのファイルの `tracks` が
チェーンを組む。その後に `sound/chains.rs` が役割ごとの型 (揺れ物・リバーブ・送り・ディレイ・質感) を曲ごとに引き直し (`SoundDef::chains`)、
`vary` が値を揺らす。キック・ベース・ドラム・変わり目の FX・チップチューンは型の対象外。

### 1.4 プリセットを 1 つ足すときに触る場所

[事実] 過去の追加 (`techno_fm_pluck`・`dub_air_pad`・`psy_*` の横展開) から:

| 場所 | 中身 | 共有のファイルか |
|---|---|---|
| `crates/core/src/synth.rs` | enum `Preset` に 1 行、`Preset::base` の match に 1 腕 (既存の値は変えない) | **共有** (末尾への追記が重なる) |
| ジャンルのファイル `genre/<名前>.rs` | 候補の表 (`sound::pick_timbre(乱数, トラック, &[(Preset::X, GAIN), …])`) と音量の倍率の定数 `*_GAIN` | ジャンル専用 |
| 旧来の型のジャンルだけ: `sound.rs` の `Lead`・`Bass`・`Chords`・`Arp` の enum と組み立て、ジャンルの `CLASSIC` | 新しい型の値と音源の作り | **共有** (5 ジャンルが同じ関数) |
| `tests/sound.rs` の `NEW_PRESETS` (固定長の配列 `[_; 15]`) と `new_presets_level_matched` の倍率の match | 同じフレーズのソロの RMS を既存の候補と ±1.5 dB | **共有** (配列の長さが毎回衝突する) |
| `sound/uppers.rs` の `TABLE` (型を付けるなら) | (トラック, プリセット, 型の表) | 共有 |
| `docs/score_format.md` の「音色プリセット (`preset`)」の表 | 1 行 | 共有 |
| `docs/sound_design.md` | ジャンルの節・追加の記録 | 共有 (節は分かれる) |
| 楽器系の音源をジャンルをまたいで使うとき | `instrument_usage_and_levels` (reports/sound.rs) は全パラメータが同じ音源のジャンル間の共有を 0 に保つ | — |

キットを 1 つ足すとき [事実]: `synth.rs` の enum・`BUILTIN` (固定長 `[_; 13]`)・`Deserialize` の `NAMES` (固定長)・`builtin_kit` の表・必要なら
`drum_var`・`kick_punch`、`crates/core/src/render.rs` のテストの `KITS` (固定長)、docs/score_format.md のキットの表。**ジャンルが使うキットは
`SoundDef::kit` の 1 つなので、曲ごとにキットを選ぶには作曲側の変更 (候補の表と専用の乱数) が要る** (全ジャンルのファイルの `SoundDef` に
項目が増える。compose_parallel.md 9 章の 3 「既定値の定数」の後なら 1 ファイルで済む)。

fm4 の音色を足すとき [事実]: `jcore.rs` に関数を 1 つと候補の表。本体・WASM・README は触らない (譜面には `{type: fm4, …}` の値が出る)。

#### 音量合わせの手順 (音色を 1 つ足すとき)

`*_GAIN` はこれまで、同じ短いフレーズのソロの RMS を測って手で決めていた (`new_preset_report`・`new_presets_level_matched`)。いまは
`timbre_gain_report` が、曲の実際の譜面とエフェクトのチェーンを通したラウドネス (BS.1770 の LUFS) で写す値を出す。

1. 候補の表を `sound::pick_timbre` (等確率) か `sound::timbre` (重み付き・自前の選び方) に通す。先頭が基準 (定番の音色)。もう通っている表は
   行を足すだけ。候補が 1 つだけの表は乱数を引かないので、専用の乱数の系列にする (共有していると、2 行目を足したときに後ろの選択まで変わる)
2. 倍率を仮に基準と同じ値 (`1.0` など) にして行を足し、測る:
   `IBGM_TIMBRE=electro-house:bass IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose --features reports -- --ignored timbre_gain_report --nocapture`
   (トラックを省くとそのジャンルの全部の表、`IBGM_TIMBRE_SEEDS` で曲の数)
3. 表の「写す値」を倍率に写す。もう一度流して「今の差」がほぼ 0 になれば終わり
   写しても差が変わらないときは、編曲が書いた音量のオートメーションがトラックの音量を上書きしている。共通の編曲は戻し先を
   「静的な値」の印 (`compose::REST`) で書くので追従する。ジャンルの中で数字で書いた `hold` を疑う
4. 「注意」と帯域の列を見る。音量を揃えた後の基準との差なので、`<120` が大きく負なら低域が足りない、`2k–8k`・`>8k` が大きく正なら耳に痛い。
   倍率ではなく音源の値 (サブ・カットオフ) で直す。「注意」の境目 (6 dB) は憶測の目安
5. `IBGM_BLESS=1 cargo test --release -p ibgm-compose score_digest` で譜面のダイジェストを書き直し、自分のジャンルだけが変わったことを見る
6. `timbre_levels_matched` (描画のテスト。`IBGM_GENRES=<ジャンル>` で絞れる) が通ることを確かめる。表を通るトラックは自動で対象になる。
   検査を入れる前から外れている候補は `KNOWN_OFF` (tests/render/timbre.rs) にあり、直したら消す

測るのは候補を差し替えた 1 トラックだけで、重ねる層や曲の中での埋もれ方は見ない (`lead_stands_out`・`*_loudness` で見る)。

## 2. 計測

### 2.1 方法

`IBGM_TEST_JOBS=2 cargo test --release -p ibgm-compose --features reports -- --test-threads=2 --ignored preset_census --nocapture` (`PRESET_SEEDS`、既定 50)。
14 ジャンル × seed 1〜50 を `generate` するだけ (描画なし)。トラックごとに:

- **プリセット種**: プリセットの名前 (無ければ波形、ドラムは種類 / キット、音源プラグインは種類) の種類
- **音色種**: 似かよりの指紋の呼び名に、主の波形・フィルタの種類・歪みの強さ (2 倍刻みの段) の違いを足したもの
  (`fingerprint::track_timbres_fine`。指紋の `track_timbres` は連続再生の曲順を決めるので細かくしない。`track_timbres` = プリセット + 作りの違い (`lead_layers::sig`: ユニゾン・サブ・osc2・デューティ・
  アルペジオ・ビブラート・装飾) + 上物の型、ドラムは種類 / キット / 変種、fm4 は全パラメータのハッシュ)。**フィルタ・エンベロープだけの違い
  (`vary` の揺らぎ) は同じ音色に数える**
- **同じ確率**: そのトラックがある 2 曲で音色が同じになる確率 (Σ 占有率²)
- 変わり目の FX・ゴーストキック・ギャップのトラックは除く

`sameness_report` (docs/variety.md) も同じ呼び名で「音色」の次元を出すが、ジャンル間の共有と同じプリセットでの値の幅が無いので、
`preset_census` を足した。

### 2.2 ジャンル × パート (50 曲。「プリセット種 / 音色種 同じ確率」、— はトラック無し)

| genre | lead | lead2 | bass | chords | pad | pad2 | arp | keys | vox | kick | snare | clap | hat | perc |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pianohouse | 3/3 36% | 1/1 100% | 4/4 33% | 4/4 30% | 2/6 20% | 4/4 25% | — | — | — | 1/3 35% | 1/3 34% | 1/3 34% | 1/3 33% | 3/3 34% |
| uplifting | 2/2 54% | 1/1 100% | 3/7 19% | 2/4 27% | 2/6 20% | 4/4 28% | 3/7 16% | 2/2 50% | 2/2 50% | 1/3 35% | 1/3 34% | 1/3 34% | 1/3 35% | 1/1 100% |
| bigroom | 2/2 **64%** | 1/1 100% | 3/3 34% | 2/6 22% | 2/6 20% | 4/4 33% | — | 2/2 54% | 1/1 100% | 1/3 35% | 1/3 36% | 1/3 34% | 1/3 33% | 2/2 60% |
| eurobeat | 1/2 51% | 1/1 100% | 2/6 20% | 1/4 27% | 2/6 22% | 4/4 35% | 2/4 37% | 2/2 57% | 1/1 100% | 1/3 35% | 1/3 34% | — | 1/3 33% | 2/2 56% |
| chiptune | 2/26 6% | — | — | — | — | — | 2/4 31% | — | — | 1/3 35% | 1/3 34% | — | 1/3 35% | — |
| peaktime | 3/3 33% | 1/1 100% | 2/4 28% | 2/5 23% | 2/8 13% | — | 3/9 13% | 1/3 35% | 1/1 100% | 1/3 35% | 1/3 34% | 1/3 34% | 1/3 33% | 3/3 35% |
| deephouse | 2/2 54% | 1/1 100% | 2/6 20% | 2/4 31% | 2/6 19% | 1/3 35% | — | — | — | 1/3 35% | 1/3 34% | 1/3 34% | 1/3 33% | 2/2 53% |
| melodicdubstep | 1/3 35% | 1/1 100% | 2/2 **62%** | 2/6 18% | 2/6 21% | 1/3 35% | — | 2/6 19% | 1/1 100% | 1/3 35% | 1/3 34% | 1/3 34% | 1/3 33% | 2/2 60% |
| synthwave | 2/3 35% | 1/1 100% | 2/6 19% | 2/5 26% | 2/6 20% | 1/3 35% | 1/3 35% | 1/3 34% | 1/1 100% | 1/3 35% | 1/3 34% | 1/3 34% | 1/3 33% | 1/1 100% |
| nudisco | 1/3 35% | 1/1 100% | 1/4 26% | 2/4 28% | 1/3 36% | 1/3 35% | 1/3 35% | 1/3 35% | — | 1/3 35% | 1/3 34% | 1/3 34% | 1/3 33% | 3/3 34% |
| psytrance | 3/3 34% | 1/1 100% | 1/3 34% | 2/7 17% | 3/10 14% | — | 3/10 14% | 2/6 18% | 1/1 100% | 1/3 35% | 1/3 34% | 1/3 34% | 1/3 33% | 2/2 60% |
| proghouse | 2/2 54% | 1/1 100% | 2/4 29% | 1/3 35% | 2/6 20% | 4/4 26% | 2/4 29% | 1/1 **100%** | 1/1 100% | 1/3 35% | 1/3 34% | 1/3 34% | 1/3 33% | 2/2 56% |
| euphoric | 2/2 50% | 1/1 100% | 1/1 **100%** | 1/1 **100%** | 1/3 36% | 1/1 100% | 1/3 35% | 1/1 **100%** | 1/1 100% | 1/3 35% | 1/3 34% | 1/3 34% | 1/3 33% | 2/2 60% |
| jcore | 1/2 55% | 1/1 100% | 1/1 **100%** | 1/1 **100%** | 1/3 36% | 1/1 100% | 1/1 **100%** | 1/1 **100%** | 1/1 100% | 1/3 35% | 1/3 34% | 1/3 34% | 1/3 33% | 3/3 35% |

ほかのトラック [事実]: 主旋律の層 (`lead_oct`・`lead_dbl`・`lead_5th`・`lead_wide`・`lead_pluck`・`lead_click`) はどのジャンルも 1 種 (層の有無を選ぶ作り)。
eurobeat の `riff` 4/4 38%・`gtr`・`gtr2`・`gtr_lead`・`pno`・`str` は 1 種。pianohouse の `ep`・`str`・`sub`、uplifting の `pizz`・`str`・`sub`、
bigroom・proghouse の `sub`、melodicdubstep の `bass2` (応答のグロウル)・`sub`・`brk`・`bongo`、peaktime の `rumble`、psytrance の `zap` (1/3)、
synthwave の `toms` は 1 種。chiptune は `tri` 1/3・`pulse2` 2/2 51%・`lead_alt` 2/2 50%。

### 2.3 少ない・偏っている順 (主なパート、2 曲で同じ確率の高い順)

主旋律の層・サブ・楽器系の補助トラック (上の「ほかのトラック」) と、全ジャンル同じ形のドラム (キット 1 つ × 変種 3) は除いて並べた。

| 順 | 同じ確率 | ジャンル | パート | 中身 |
|---:|---:|---|---|---|
| 1 | 100% | jcore | bass・chords・arp・keys (と lead2) | fm4 の 1 音色ずつ、曲ごとの揺らぎも 0 |
| 2 | 100% | euphoric | bass (reese のリバースベース)・chords (supersaw 9 声)・keys (grand_piano)・pad2 (air_pad)・vox (choir_pad) | 1 プリセット、型も無い |
| 3 | 100% | proghouse | keys (rhodes)・vox (string_pad) | 1 プリセット |
| 4 | 100% | uplifting・synthwave | perc (トランスのタム / タンバリン) | 1 つ |
| 5 | 100% | 全ジャンル (chiptune 以外) | lead2 | 1 プリセット (pianohouse は fm_bell。sound_design.md で「後回し」と記録済み) |
| 6 | 64% | bigroom | lead | bigroom_lead 38・FM ブラス 12 |
| 7 | 62% | melodicdubstep | bass | dub_wobble 37・dub_reese 13 (型なし。ウォブルの型は保つ方針) |
| 8 | 60% | bigroom・melodicdubstep・psytrance・euphoric | perc | 2 候補 (36 : 14) |
| 9 | 57% | eurobeat | keys | euro_piano 11・grand_piano 5 (16 曲に出る) |
| 10 | 55% | jcore | lead | fm_lead 2/3・fm_brass 1/3 |
| 11 | 54% | uplifting・proghouse・deephouse | lead | 2 プリセット (proghouse は uplifting と同じ supersaw / trance_lead) |
| 11 | 54% | bigroom | keys | grand_piano 32・fm_bell 18 |
| 13 | 51% | eurobeat | lead | euro_thick_lead の 2 作り (サビは 1 通りが型) |
| 14 | 50% | euphoric | lead | supersaw 27・bigroom_lead 23 |
| 14 | 50% | uplifting | keys・vox | 2 候補 |
| 16 | 35〜36% | 全ジャンル | kick・snare・clap・hat・ohat | キット 1 × 変種 3 |
| 17 | 34〜37% | nudisco (lead・pad・arp・keys・bass)・synthwave (arp・keys)・psytrance (bass)・melodicdubstep (lead)・euphoric (arp・pad)・proghouse (chords)・jcore (pad) | 1 プリセット × 型 3〜4 |
| — | 13〜33% | 残り | 2〜4 プリセット × 型 | 十分に散っている (peaktime の pad・arp、psytrance の pad・arp・chords、uplifting の arp・bass など) |

### 2.4 ジャンル間で同じプリセット・キットを使う組 [事実]

プリセットの名前で数えた (値はジャンルごとに上書きしてあり、全パラメータが同じ組は `instrument_usage_and_levels` で 0 に保っている)。

| 呼び名 | ジャンル数 | 使う所 |
|---|---:|---|
| `osc fm` (アタックの層 `lead_click`) | 10 | 層のトラック。ほか bigroom の lead (FM ブラス) |
| `rim/basic` | 9 | perc の候補 (bigroom・deephouse・euphoric・jcore・melodicdubstep・peaktime・pianohouse・proghouse・psytrance) |
| `air_pad` | 7 | pad2 (bigroom・euphoric・eurobeat・jcore・pianohouse・proghouse・uplifting) |
| `choir_pad`・`string_pad`・`pluck`・`supersaw` | 6 | 高域のパッド・ロングトーン・コード・主旋律の層 |
| `glass_pad`・`fm_bell` | 5 | 高域のパッド (fm_bell は pianohouse の lead・lead2、uplifting・proghouse の arp、bigroom の keys、deephouse の lead_alt) |
| `grand_piano`・`warm_pad`・`sub_bass`・`osc saw` | 4 | 鍵盤 / パッド / サブ / ベース |
| `cowbell/basic`・`rhodes`・`ks_pluck`・`trance_pluck` | 3 | |
| キット `house` | 2 | pianohouse・proghouse (キック・クラップ・スネア・ハット・タム全部) |
| キット `bigroom` | 2 | bigroom・jcore (同上) |
| `trance_lead`・`trance_rolling_bass`・`sweep_pad` | 2 | uplifting・proghouse |
| `reese`・`bigroom_lead` | 2 | bigroom・euphoric |
| `psy_*`・`techno_*`・`dub_*` の一部 | 2 | 横展開 (peaktime・psytrance・uplifting・melodicdubstep) |

[推測] 目立つのは **proghouse が uplifting の音をほぼそのまま使っていること** (リード 2・アルペジオ 2・ベース 1・パッド 1 が同じプリセット) と、
**キットの共有 (house・bigroom)**。パッド系の共有は値を変えてあり、高域のパッドは聴感の差が小さい役割なので後回しでよい。

### 2.5 曲ごとの揺らぎの幅 (同じプリセットで、50 曲の最小〜最大) [事実]

- シンセの上物: カットオフはおおむね **0.5 オクターブ** (`vary` の範囲)。上物の型が掛かると 0.8〜1.6 オクターブ (synthwave の bass 1.6、
  nudisco の arp 2.0、psytrance の arp・keys 1.2)。レゾナンスは ±0.04〜0.2 (型で 0.5)、デチューン 0.05〜0.1 の幅、
  アタックはパッドで 0.05〜1.8 秒 (型の「速い」と揺らぎ)、減衰・リリースは ±15% 前後。
- 揺れが小さい・無い: **jcore の fm4 は全パート 0** (`vary` が音源プラグインに掛からない)、melodicdubstep のウォブル 0.2 oct・リース 0.13 oct
  (型を保つ方針)、chiptune の三角波 0 (2A03 の制約)、eurobeat の FM ベースは減衰・リリースだけ、pianohouse の house_piano は減衰・リリースだけ。
- ドラム: キックの音程は主音に合わせるジャンルで -6〜+6 半音、合わせないジャンルで ±1 (deephouse・uplifting は -2〜0)、減衰 ±7%、tone は
  キックで固定 (変種でだけ動く)、スネア・クラップ・ハットは減衰 ±13%・tone ±0.05。変種は 3 通り。

[推測] 連続の揺らぎ (0.5 oct) は「同じ音の別テイク」に聞こえる幅で、別の音色に聞こえる差はプリセットか型の違いでしか出ていない。
増やすならプリセット (または型) が効く。jcore は fm4 に `vary` が掛かっていないので、プリセットを足すのと別に、fm4 の値 (レベル・減衰・
フィードバック) を揺らす作曲側の小さな変更も効く (プリセットの追加とは別の作業。6 章)。

## 3. ジャンルの慣習との突き合わせ

出典は docs/genres.md・docs/sound_design.md (各ジャンルの節と「見送ったもの」)・docs/genre_character.md。それ以外は (補)。
「ある」は今の音源で鳴っているもの、「無い」がこの調査で足す候補。

| ジャンル | 典型の音 | ある | 無い (候補) |
|---|---|---|---|
| pianohouse | M1 風ピアノ・M1 オルガンベース・オルガン・スタブ・FM ベース (genres.md 1.7) | house_piano・house_organ_bass・house_organ・house_stab・house_fm_bass・grand_piano・rhodes | lead2 の別案 (今は fm_bell だけ)。(補) 90 年代の「ピアノの和音のスタブ」(短く明るいピアノのコード)、サンプラー風のボーカルの代わりのオルガンのリード |
| uplifting | supersaw・pluck・ゲートのかかったパッド・rolling bass・1 oct 上の矩形波の層 (genres.md 2.7) | supersaw・trance_lead・trance_pluck・trance_gate・trance_rolling_bass・psy_bass・acid | リードの 3 つ目 (今 2 種)。(補) アシッドトランスのリード (303 系のリード)、ハードトランス寄りの「フーバー」 |
| bigroom | 広い saw のリード + 1 oct 上の矩形波 + 歪み、音程つきキック、プラックのコード (genres.md 3.7) | bigroom_lead・FM ブラス・bigroom_pluck・bigroom_growl・音程つきキック (`KickTune::Root`) | リードの 3 つ目 (64% で最も偏る)。キックの別案 (hard の横展開、sound_design.md「ハードスタイル」の提案)。(補) サイレン風の「ホーン」(フェスのドロップの単音)、future bass 風の和音のリード |
| eurobeat | オクターブベース・supersaw + 矩形波・ブラスのスタブ・ハープ・ストリングス・オケヒ (genres.md 4.7) | euro_* 6 種・orch_hit・ギター 3・ピアノ | ブラスの別案 (今 1 プリセット × 型 4)。FM ベースの専用プリセット (sound_design.md の見送り「DX7 / TX81Z 風のフィードバック」) |
| chiptune | パルス (デューティ違い)・三角波・LFSR ノイズ (genres.md 5.7) | chip_* 7 種・デューティ 12.5/25/50% の作り・キット chip (LFSR) | ほぼ揃っている。ノイズの短周期 (`NoiseKind::Metal`) のハットの変種 (キットの値で作れる) |
| peaktime | ランブル・ダブテクノのスタブ・アシッド・ドローン (genres.md 5b) | techno_* 8 + 3 種・ランブル (キックを伸ばす) | ランブルの別の作り (今 1 種)。(補) ハードテクノ寄りの歪んだキック、レイヴのスタブ (フーバー) |
| deephouse | エレピ・オルガン寄りのスタブ・サブ寄りのベース・暗いパッド (genres.md 5c) | deep_* 6 種・rhodes・wurli・fm_bell | リードの 3 つ目 (今 2)。(補) ログドラム風のベース (サインの短い音程の落ちる打撃。アマピアノ由来で deep house の典型ではない)、ヴィブラフォン (lead_oct の層にはある)、オルガンベース |
| melodicdubstep | ウォブル・リース・サブ・グロウル (応答)・ダブのスカンク・サイレン (genres.md 5d) | dub_* 9 種・応答の FM のグロウル | ベースの 3 つ目 (今 2、62%)、グロウルの別案 (今 1)、メロディカ風のリード (sound_design.md の見送り「矩形波 + 息のノイズ」)、LFO の無いガラス系のパッド (同「次に増やすなら」) |
| synthwave | Juno のパッド・ポリシンセのブラス・パルスのアルペジオ・DX7 のエレピ・ゲートリバーブのスネア (genres.md 5e) | synth_* 9 種・キット retro (ゲートのスネア) | アルペジオ・鍵盤の 2 つ目 (今 1)。(補) FM のベル (synth_keys の型「ベル」はある)・saw のアルペジオ (型「saw」はある)・ハードシンクのリード (機能が要る) |
| nudisco | ディスコのベース・ストリングス・クラビ・ギターのカッティング・トークボックス (genres.md 5f) | disco_* 7 種 | ベース・リード・パッド・鍵盤の 2 つ目 (今 1)。スラップ風のベース、(補) フレンチハウスのフィルタの掛かった saw のリード、ホーンのスタブ、ストリングスのヒット (sound_design.md の見送り) |
| psytrance | KBBB のベース・16 分のアシッド・FM のシーケンス・ズワップ (genres.md 5g) | psy_* 5 種・techno / dub の横展開 | **KBBB のベースの別の音色 (今 1 × 型 3)**。(補) フルオン寄りの明るいベース、FM のベース |
| proghouse | プラックのコード・supersaw・ローズ (genres.md 5h) | 既存のプリセットだけ (uplifting と共有) | **固有の音が無い**。鍵盤・ロングトーンの 2 つ目 (今 1)、プラックの別案。(補) 矩形波 + saw の長いプラック (付点 8 分のディレイで鳴らす型)、ミッドの効いたベース |
| euphoric | ハードスタイルのキック・リバースベース・supersaw・スクリーチ (アンチクライマックス、genre_character.md ⑤) | キット hard・reese のリバースベース・supersaw・bigroom_lead | **スクリーチ (無い)**、ベース・コード・鍵盤の 2 つ目 (今 1)、キックの別案 (キットが 1 つ)。(補) ローストールのキック、ユーフォリックのリードの「ピッチの落ちる頭」 |
| jcore | ガバキック + ブレイクビーツ (ユーザーの決定)、FM の音 (genres.md 5j) | fm4 5 音色・キット bigroom | **ガバキック (無い)**、ブレイクビーツ向きのスネア (今 bigroom のキット)、fm4 の各パートの 2 つ目。(補) フーバー (ハッピーハードコア / ガバの定番) |

## 4. 追加の案

### 4.1 今の機能で作れるプリセット (優先度順)

A = 計測で 100% か 60% 以上 / 慣習で欠けている核の音、B = 1 プリセットのパート / 2 種の候補、C = 余裕があれば。
土台と変える値は案 (作るときに単体の計測で詰める)。どれも既存の値は変えない。

| 優 | ジャンル | パート | 名前の案 | どんな音 | 土台 → 変える値 |
|---|---|---|---|---|---|
| A **済** | jcore | bass | fm4 `fm_bass_slap` | DX のソリッドベース (頭に硬い打撃、短い) | `fm_bass` → op の比 1 : 2 の対を足す (algo 5)、フィードバック 0.6、変調の減衰 0.08 秒 |
| A **済** | jcore | chords | fm4 `fm_strings` / `fm_organ` | FM のストリングス (遅い立ち上がりの持続) / 加算的なオルガン | `fm_brass` → アタック 0.15 秒・ビブラート / algo 8 (全部キャリア) で比 1・2・3・4 |
| A **済** | jcore | arp・lead2 | fm4 `fm_marimba` | 木琴・マリンバ (比 4 の短い打撃) | `fm_bell` → 比 4・1、減衰 0.4 秒、key_scale 0.6 |
| A **済** | jcore | keys | fm4 `fm_epiano_bright` | DX の明るいエレピ (ティンを強く長く) | `fm_epiano` → 比 14 の op のレベル +、減衰 0.6 秒 |
| A **済** | jcore | lead | fm4 `fm_square_lead` | 矩形に近いリード (偶数倍音の少ない FM) | `fm_lead` → 比 2 の帰還を弱めて比 3 を足す (2027-01 に消した。genres/j-core.md 11 章) |
| A | euphoric | lead | `hard_screech` | スクリーチ: BP + 強いレゾナンス + 速いピッチ / フィルタの LFO、歪み | `bigroom_growl` 系 → `filter.mode: bp`・reso 0.8、lfo1 → pitch ±0.7 半音 (8〜12 Hz)・lfo2 → cutoff 1.5 oct (1/16 同期)、チェーンにハードクリップ。フォルマントがあると本物に近い (4.3) |
| A | euphoric | bass | `hard_rev_bass` | リバースベースの別案 (saw ではなく矩形 + saw の明るい尾) | `reese` → osc2 square 0.6・LP 900 Hz・A 0.12 秒・S 1 |
| A | euphoric | chords | `hard_saw_stab` | 8 分裏のスタブ向きの短い supersaw + 1 oct 上の矩形波 | `supersaw` → D 0.25・S 0.2、osc2 square +12 |
| A | euphoric | keys | (横展開) `soft_piano` / 新規 `hard_bell` | 静かな主題の別案 | `soft_piano` は値をジャンル用に上書き / `fm_bell` → 比 2.0 |
| A | bigroom | lead | `bigroom_horn` | フェスのホーン (単音の太い saw + 矩形波、強いピッチダイブ、歪み) | `bigroom_lead` → env2 → pitch −3 半音 0.08 秒、ユニゾン 5・detune 0.12、osc2 square −12 |
| A | melodicdubstep | bass | `dub_square_wobble` | 矩形波のウォブル (中空のうねり) | `dub_wobble` → osc square・osc2 saw −12・reso 0.6 (ウォブルの作り (`wobble`) はそのまま) |
| A | melodicdubstep | bass2 | `dub_growl_fm2` | 比 2 の FM のグロウル (応答の別の声) | `fm_bass` の上書き (今の bass2) → fm_ratio 2・BP 950 Hz |
| A | proghouse | chords | `prog_pluck` | 矩形 + saw の長いプラック (付点 8 分のディレイで鳴らす) | `pluck` → osc2 square 0.5・D 0.6・LP 700 Hz + env 3 oct |
| A | proghouse | keys | (横展開) `wurli` | ローズの別案 | 値をジャンル用に上書き |
| A | proghouse | vox | (横展開) `string_legato` / `choir_pad` | ロングトーンの別案 | 同上 |
| B | uplifting・proghouse | lead | `trance_acid_lead` | アシッドトランスのリード (saw のモノ、レゾナンス、グライド) | `acid` → ユニゾン 3・detune 0.1・reso 0.6・LP 1.2 kHz + env 2.5 oct (proghouse は暗い値) |
| B | deephouse | lead | `deep_organ` | オルガン寄りのリード (サイン 3 本、パーカッション) | `organ` → osc2 +19 (2 2/3')、noise_decay 0.01 の打鍵 |
| B | nudisco | bass | `disco_slap_bass` | スラップ風 (親指の胴 + プルの硬い頭) | `disco_bass` → noise 0.3・noise_decay 0.015、env 3 oct 0.04 秒、velocity → cutoff 1.5 |
| B | nudisco | lead | `disco_filter_lead` | フレンチハウスのフィルタの saw (トークボックスの代わり) | `disco_vox` → ユニゾン 3・LP 900 Hz・reso 0.65、lfo1 → cutoff (1 拍同期) |
| B | nudisco | chords | `disco_horn` | ホーンのスタブ | `synth_brass` 系 → A 0.02・LP 1.8 kHz・env 1.5 oct |
| B | nudisco | pad・arp | `disco_strings_solina` | ストリングスマシン (狭いデチューン + 強いコーラス前提) | `disco_strings` → ユニゾン 6・detune 0.05・LP 3.5 kHz |
| B | synthwave | arp | `synth_saw_arp` | saw のアルペジオ (型「saw」より太い、サブ付き) | `synth_arp` → osc saw・sub 0.3・LP 1.6 kHz |
| B | synthwave | keys | `synth_bell` | FM のベル (DX の「グラス」) | `synth_keys` → fm_ratio 3.5・減衰 1.2 秒 |
| B | psytrance | bass | `psy_bass_fm` / `psy_bass_square` | KBBB の別の声 (FM の打撃 / 矩形の太い胴) | `psy_bass` → osc fm・比 1・env2 → fm 3 / osc square・LP 150 Hz |
| B | eurobeat | chords | `euro_brass_jump` | 明るいブラス (saw + パルスのフィルタの開き) | `euro_brass` → osc2 pulse 0.35・env 2.5 oct 0.12 秒 |
| B | eurobeat | bass | `euro_fm_bass` | DX / TX81Z 風のフィードバックのベース (sound_design.md の見送り) | `fm_bass` → fm_ratio 0.5・env2 → fm 5 (シンセの FM は 2 オペレータなので fm4 で作る案もある) |
| B | melodicdubstep | lead | `dub_melodica` | メロディカ (矩形波 + 息のノイズ、sound_design.md の見送り) | `dub_lead` → osc square・noise_floor 0.08・LP 2.2 kHz |
| B | melodicdubstep | pad | `dub_glass_pad` | LFO の無いガラス系 (sound_design.md「次に増やすなら」) | `glass_pad` → LP 2 kHz・LFO なし |
| B | peaktime | lead・chords | `techno_rave_stab` | レイヴのスタブ (フーバー寄りのパルスのユニゾン) | `techno_stab` → osc pulse・ユニゾン 5・lfo1 → pw 0.3 |
| B | 全ジャンル | lead2 | 各ジャンル 1 つ | 主旋律のオクターブ上の重ねの別案 | 今の lead2 の値を土台に型か別プリセット (pianohouse は `house_organ` の明るい変種) |
| C | uplifting・synthwave | perc | 既存のキットの値 (`perc` の候補) | パーカッションの 2 つ目 | `Perc` の候補の表 (コード 1 行、プリセットは不要) |
| C | chiptune | hat | (キットの変種) | 短周期ノイズ (`NoiseKind::Metal`) のハット | `drum_var` / perc の候補 |

[推測] 量の見込み: A が 15 前後、B が 15 前後。1 ジャンルあたり 2〜5 個。

### 4.2 ドラムのキット

| 優 | キット | ジャンル | どんな音 | 今の機能で作れるか |
|---|---|---|---|---|
| A **済** | `gabber` | jcore (ユーザーの決定)、予定の gabber・UK hardcore・happy hardcore | 高く長い音程の尾 (終点 60〜70 Hz)・強い歪み・短い胴の「ドゥフ」、クラップは薄く | キックの値 (`f`・`sweep`・`decay`・`drive` 4〜6・`punch`) で近似可。歪みの形 (4.3 の `drive` の `shape: hard/fold`) があると本物に近い |
| A **済** | `break` (ブレイクビーツ用) | jcore、(予定) UK hardcore・happy hardcore | 明るく短いスネア (ゴーストノート向き)・乾いたハット・タイトなキック | 可 (dub のスネアの値を土台に。melodicdubstep の `brk` と同じ作り方) |
| A | `hard` の別案 `raw` | euphoric、(予定) rawstyle | ローストール: 音程の落ちが速く、尾がより歪む・高い | 可 (近似)。`drive` の形があると良い |
| A **済** (5 ジャンル。sound_design.md「曲ごとのキット」) | キットの曲ごとの選択 (仕組み) | 全ジャンル | `SoundDef::kit` を候補の表にし、キット専用の乱数で選ぶ | **作曲側の変更** (全ジャンルの `SoundDef` に項目)。compose_parallel.md の既定値の定数の後に |
| B | `prog` | proghouse (今 house と共有) | house より丸く低いキック・柔らかいクラップ | 可 |
| B | `hardtechno` | peaktime の一部、(予定) hard techno・acid techno | 歪んだ短いキック・金属的なハット | 可 (近似) |
| B | bigroom ← `hard` の横展開 | bigroom (big room 寄りの曲) | sound_design.md「ハードスタイル」の提案 | 可 (キットの候補の仕組みが要る) |
| C **済** | `808` | acid house・future bass・trap | 長いサイン + 歪みのキック (ベースを兼ねる)・808 のスネア / クラップ / カウベル | キックの値で近似可。808 のベース (音程の滑り) は 4.3 のピッチベンド (4.2.2) |
| C | `909` 寄りの別案 | pianohouse・deephouse・(予定) acid house・tech house・detroit techno | 909 のハットの金属の比・クラップの前打ち違い | 可 |

[事実] キットの値を変えると手書きの譜面 (`examples/*.yaml` のうちそのキットを使うもの) の音が変わるので、既存のキットは変えずに新しい名前で足す
(sound_design.md「909 のキット (kit house) の値の調整」の見送りと同じ理由)。

### 4.2.1 jcore で入れた結果 (2026-12-15)

値・音量・低域の計測は [sound_design.md](sound_design.md)「J-core」の「音色・キットの追加」、選ばれ方は [genres.md](genres.md) 5j.4・5j.6。
fm4 の音色 7 つ (上の 5 つ + `fm_bass_round`・`fm_organ` を鍵盤にも) をパートごとの候補に、fm4 の値の曲ごとの揺らぎ、キット
`gabber`・`break` (`crates/core` に足した組み込みのキット) とブレイクビーツの型 (ガバのみ / ブレイクビーツ / 併用を曲ごと)、
高域のパッド・ロングトーンは既存のパッドを 3 つずつの候補にした。キットの曲ごとの選択の仕組み (共通) は作らず、jcore の
`Hooks::tracks` で bigroom のキットのドラムを替えた。

`preset_census` (50 曲、「音色種 / 同じ確率」。後は fm4 の揺らぎを止めて数えた。揺らぎ込みでは fm4 のパートは 50 種 / 2%):

| | lead | lead2 | bass | chords | pad | pad2 | arp | keys | vox | kick | snare | clap | hat | brk |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 前 | 2 55% | 1 100% | 1 100% | 1 100% | 3 36% | 1 100% | 1 100% | 1 100% | 1 100% | 3 35% | 3 34% | 3 34% | 3 33% | — |
| 後 | 3 36% | 3 41% | 3 34% | 3 47% | 3 36% | 3 34% | 3 36% | 3 35% | 3 34% | 6 21% | 6 21% | 6 21% | 6 21% | 3 36% (37 曲) |

### 4.2.2 キット `808` (2026-12-15)

ユーザーの決定 (「808 風のキットをすぐ作り、acid-house・trap・future-bass に当てる」)。`DrumKit::Tr808` (譜面の名前 `808`)。今のドラム音源の
項目の値だけで近づけた (WASM は触っていない):

| 部品 | 値 | 狙い |
|---|---|---|
| キック | 終点 50 Hz・掃引 2.2 倍・ピッチの時定数 12 ms・減衰 0.3・クリック 0.15 (1.5 ms)・歪み 1.1・音量 0.8・アタックの歪み 0.5 (6 ms) | 低い正弦波の長い尾 (120 Hz 未満 -20 dB まで 655 ms、bigroom 465 ms)、音程の落ちは短く浅い (53 ms、bigroom 77 ms)、2 kHz 以上は bigroom より 24 dB 少ない |
| スネア | 胴 238 Hz (掃引 60 Hz)・胴の減衰 0.06・胴 0.5・ノイズ 0.55 (75 ms)・HPF 2.6 kHz | 短い胴 + 明るいノイズ |
| クラップ | BP 1.1 kHz・Q 0.35・前打ち 30 ms (間隔 10 ms) + 主バースト・余韻 0.15 (0.65) | 4 発 + 余韻 |
| ハット | フィルタ 1.25 倍・金属音 0.7 (ライド 0.85)・金属音の周波数 1 倍・減衰 0.9・音量 2.1 (ライド 1.1) | 6 本の矩形波 (205〜800 Hz の比は 808 と同じ) を主に、細く短い。矩形波の和は HPF で多く削れるので音量で basic に揃えた |
| タム | 130 Hz・落ち 0.45・減衰 0.2・ノイズ 0.04 | 正弦波に近い丸いタム |

各部品の 1 発の RMS は basic と ±5 dB (タム ±7 dB) の中 (`kit_808_parts`、tests/genre/acid_house.rs)。

**できなかった点** (音源に機能が無い): スネアの胴は 1 本 (808 は 2 本)。クローズとオープンのハットの減衰は同じ倍率 1 つ (オープンだけ長くは
できない。今の比は 7 倍)。カウベル (540・800 Hz の矩形波 = 808 の値) とリム (1.7 kHz) はキットに依らない固定の音なので 808 用に変えていない。
キックの歪みは tanh だけ (808 のベースを兼ねる「歪んだ 808」は、トラックの `drive`・`hardclip` で足す)。ノートごとの音程の滑り (808 のスライド) は無い。

**借り方** (trap など): ジャンルの `SoundDef` に `kit: DrumKit::Tr808`。キックの尾は長いので、ジャンルのフック (`Hooks::mixed`・`rework` など、
トラックができた後) でキック (`kick` と、ゴーストキックがあれば `kick_sc`) の `DrumParams::decay` に倍率を掛けて縮める/伸ばす (acid-house 0.6、
future-bass 0.8。`gabber::kick_decay` と同じやり方)。808 のベースを兼ねるなら `decay` 1.5〜2 と `kick_tune` (`KickTune::Root(50 Hz の MIDI 31.35)`) で
主音に合わせる。キックの音量はトラックの音量 (`DrumMix::kick`) で 0.5 前後から。

### 4.3 機能の追加が要るもの

| 機能 | どこに | 効く音 | 使うジャンル (既存) | 使うジャンル (予定の 15) | 規模 [推測] |
|---|---|---|---|---|---|
| ステップ型 LFO (5 章) | シンセ (`plugins-src/builtin/synth`) + 本体の譜面の型 | 16 分で刻むフィルタ・レゾナンス・音量 (ゲート)・ピッチ | peaktime・psytrance・uplifting (ゲート)・proghouse・nudisco・deephouse・melodicdubstep | acid techno・acid house・minimal techno・tech house・hard techno・future house・future bass・french house・electro house | 小〜中 |
| 303 風のスライドとアクセント | シンセ | アクセント = 強いベロシティで頭の音量・カットオフ・減衰が変わる、スライド = 重なる音だけ滑る | peaktime・psytrance・pianohouse・uplifting (acid) | acid techno・acid house | **ほぼ今の機能で可** [事実]: `velocity → cutoff`・`velocity → decay` (ModDst::Decay) の変調と、モノのレガートのグライド (`glide`、重なる音だけ滑る) がある。足りないのは「アクセントの音だけ減衰を短く・音量を上げる」の 2 段の曲線と 24 dB/oct のフィルタ |
| 24 dB/oct のフィルタ (`slope: 24`) | シンセ・`filter` の fx | アシッド・ウォブルの切れ | peaktime・psytrance・melodicdubstep | acid techno・acid house | 小〜中 (new_genres.md 5 章の 12) |
| フォルマント (`filter.mode: vowel` + `vowel`) | シンセ | スクリーチ・ヨイ・トークボックス・声の代わり | euphoric (スクリーチ)・melodicdubstep・nudisco | rawstyle・future house・future bass・happy hardcore・UK hardcore・french house・electro house | 中 (new_genres.md 5 章の 7) |
| ウェーブテーブル | オシレータ (`crates/osc`) | 形の動く倍音 (グロウル・コンプレクストロ・フューチャーハウスのベース) | melodicdubstep | electro house・future house・future bass | 中〜大。**オシレータのプラグインの方針 (バッファ受け渡しの 1 本に統一、波形表の別入口は作らない) と合わせる** |
| リバース (シンセの音を逆に) | シンセ | リバースベース・リバースのパッド | euphoric (今は A 110 ms で近似)・uplifting・bigroom | rawstyle | 中 (ドラムにはある: `DrumParams::reverse`) |
| ハードシンク | シンセ | シンクのリード (エレクトロの「キュイーン」) | synthwave | electro house | 小〜中 |
| `drive` の形 (`shape: tanh / hard / fold / asym`) | `drive` の fx・ドラムのキック | ガバ・ローストール・ハードテクノのキック、歪んだベース | euphoric・jcore・peaktime | gabber・rawstyle・hard techno・UK hardcore・happy hardcore・electro house | 小 (new_genres.md 5 章の 4) |
| LFO のサンプル & ホールド・リトリガ | シンセ | ランダムに跳ぶフィルタ、音の頭で揃う LFO | psytrance・peaktime・melodicdubstep | minimal techno・acid techno | 小 (new_genres.md 5 章の 10)。**ステップ型 LFO と一緒に入れると安い** |
| ノートごとのピッチベンド | 作曲の記法 + シンセ | フューチャーベースの和音の滑り、808 の滑り、フーバーの頭 | bigroom・synthwave | future bass・trap・tech house・happy hardcore | 中 (new_genres.md 5 章の 8) |
| fm4 の揺らぎ (作曲側) | `sound/vary.rs` | fm4 の音を曲ごとに少し変える | jcore | (FM を使う新ジャンル) | 小。プリセットの追加とは別 |
| 変調の行き先 `reso` | シンセ | ステップ型 LFO・エンベロープでレゾナンスを動かす | 上と同じ | 同上 | 小 (ステップ型 LFO と一緒に) |

フーバー (ガバ・ハッピーハードコア・UK hardcore・ハードテクノ・peaktime のレイヴ) は [推測] 今の機能で近似できる: パルスのユニゾン 5〜7 +
`lfo1 → pw` + `env2 → pitch` (頭の下がり) + コーラス。本物の「Alpha Juno の PWM の saw」とは違うが、プリセットで先に試してよい。

### 4.4 横展開の候補

| 元 | 行き先 | 中身 | 注意 |
|---|---|---|---|
| キット `hard` (キックとハードクリップ) | bigroom (big room 寄りの曲)、予定の rawstyle | sound_design.md の提案 | キットの曲ごとの選択 (4.2) が先に要る |
| euphoric のリバースベース (`bass_rev*` の型) | uplifting・bigroom のビルド / 2 回目のドロップ | 同上の提案 | 作曲側 (ベースのパターン) の変更も伴う |
| FM のエレピ・ベル・ベース・ブラス (fm4 の 5 音色 + 4.1 の追加) | synthwave (DX7 の鍵盤)・eurobeat (FM ベース・ブラス)・deephouse (ヴィブラフォン)・pianohouse (DX のベース) | fm4 は 4 オペレータで、シンセの 2 オペレータの FM より厚い | fm4 は `vary`・フィルタのオートメーションが効かない (`Builder::finish` で外す)。チェーンで広げる (fm4 は片チャンネル) |
| `psy_acid`・`psy_bass`・`psy_fm` | (済み) peaktime・uplifting | — | — |
| `hard_screech` (4.1) | 予定の rawstyle | | |
| `gabber`・`break` のキット (4.2) | 予定の gabber・UK hardcore・happy hardcore | | |
| `techno_rave_stab`・フーバーの近似 | 予定の hard techno・UK hardcore・happy hardcore | | |
| `trance_acid_lead`・acid | 予定の acid techno・acid house | | |
| `disco_*`・`disco_filter_lead` | 予定の french house | | |
| `deep_*`・`techno_*` | 予定の tech house・minimal techno・detroit techno | | |

[事実] 楽器系の音源 (grand_piano など) をほかのジャンルに使うときは、`instrument_usage_and_levels` の「全パラメータが同じ音源をジャンル間で共有しない」
を守るため、ジャンルごとに値を上書きする。

## 5. ステップ型 LFO の案

ユーザーが共有した技法: 「ステップシーケンサー型の LFO を 16 分で刻み、ローパス + レゾナンスやサチュレーターなどに掛ける。16 分ごとにオートメーションで変化」。
音色の仕上げの段で入れる (決定済み)。

**音源の側は実装済み (2026-12-15、docs/plugins.md 4.1.36)**: 5.2 の形 (`step` の入力、`reso` の行き先、平らなパラメータを末尾に 19 個) で入れた。
glide 0 でも 4 ms は均す。作曲の側は acid-techno (docs/genres/acid-techno.md) と、既存の 6 ジャンル (5.6) で使っている。

### 5.1 今の仕組みで出来ること・出来ないこと [事実]

- シンセの LFO は 2 本 (`lfo1`・`lfo2`、波形 sine / triangle / saw / square、`sync` でテンポ同期) と、フィルタ専用の LFO (`filter.lfo_depth`・`lfo_period`、サイン)。
  変調は `mods` (16 本まで、組み込みは最大 5 本) で、入力は lfo1・lfo2・env2・velocity・keytrack・random、行き先は pitch・pw・cutoff・amp・pan・fm・decay・detune。
  **レゾナンスは行き先に無い**。値は制御ブロック (32 サンプル) ごとに計算する。
- **オートメーションで階段は既に書ける**: env clip は「同じ拍に点を 2 つ書くと段差」(docs/score_format.md の「エンベロープ記法」)。1 小節に 16 段 (32 点) の clip をループで置けば、
  `filter.cutoff`・`filter.reso`・エフェクトの `fx.drive.drive` などを 16 分ごとに動かせる。ただし同じ `param` の配置は 1 本のレーンに
  時刻順に繋がる (docs/score_format.md「オートメーション」) ので、**今のセクションのカットオフの掃引 (パッド・アルペジオ・コードのフィルタを開く編曲) とは
  足し合わせられない** (掃引しながら刻むには、掃引と刻みを掛け合わせた点を作曲が書くことになる)。
- サチュレーター: シンセの中に歪みは無く、エフェクトの `drive` (と `hardclip`)。`drive` の値は上の段差のオートメーションで 16 分ごとに動かせる。

### 5.2 推奨する入れ方: 変調の入力 `step` を 1 本足す

- シンセに **16 段のステップの値 (−1〜1) をテンポ同期で読む入力 `step`** を足し、既存の `mods` から好きな行き先に掛ける。
  加算の変調なので、カットオフの掃引 (オートメーション) と重ねられる。行き先に **`reso`** を足す (レゾナンスを刻む)。
- 位相は曲頭からの拍 (`ctx.beat`) で決める (フィルタの LFO と同じ。ボイスごとに持たない。和音の全部の音が同じ段で動き、DJ の繋ぎでもずれない)。
- 段の切り替えの角を丸める `glide` (段の長さに対する割合、0 = 角のまま) を付ける (クリックを避ける。0.05〜0.2 程度)。
- 「16 分ごとにオートメーションで変化」: 段の値 `step.v0`〜`step.v15` を数値のパラメータにするので、作曲が小節・セクションごとに段の値を
  オートメーションで書き換えられる (パターンを変える)。
- サチュレーター (エフェクトの `drive`) は 5.1 の段差のオートメーションで刻む (作曲が同じステップのパターンから env clip を書く)。
  エフェクト側に LFO を足すのは、使ってみて足りなかったら (全エフェクトの WASM に響くので後回し) [推測]。

譜面の書式 (案):

```yaml
inst: {type: synth, preset: techno_stab,
       step: {rate: 0.25, len: 16, glide: 0.1,
              values: [1, 0, 0.4, 0, 1, 0, 0.7, 0.2, 1, 0, 0.4, 0, 0.8, 0.3, 0.6, 0]},
       mods: [{src: step, dst: cutoff, depth: 2.0}, {src: step, dst: reso, depth: 0.25}]}
```

- `rate`: 1 段の長さ (拍。0.25 = 16 分、0.5 = 8 分、1/6 = 16 分の 3 連)。`len`: 使う段の数 (1〜16。3 や 5 で 4 分とずれるポリリズム)。
- `values`: 段の値 (−1〜1)。足りない分は 0。
- オートメーション: `param: step.v3` (段 3 の値)・`step.rate`・`step.glide`・`mods` の depth (今と同じ)。

平らなパラメータ (今 11 + 39 + 48 = 98 項目) への足し方 (案):

| 足すもの | 数 | 置き場所 |
|---|---:|---|
| `step.v0`〜`step.v15` (数値、既定 0) | 16 | 並びの末尾 (変調の欄の後) |
| `step.rate` (既定 0.25)・`step.glide` (既定 0)・`step.len` (数値で持ち、整数に丸める。既定 16) | 3 | 同上 |
| 変調の入力の選択肢に `step`、行き先の選択肢に `reso` | 0 (選択肢の末尾に足す) | `MOD_SRCS`・`MOD_DSTS` と本体の `ModSrc`・`ModDst` |

計 98 → 117 項目。並びの途中に挟まず末尾に足す (fm4 の「足したものは末尾に」と同じ。既存の番号が変わらない)。既定値では足す前と同じ出力
(`step` の変調が無ければ計算しない)。

触る場所 [推測]: `plugins-src/builtin/synth/src/lib.rs` (パラメータの並び・`control` で段の値を計算・`m` に reso を足す)、
`crates/core/src/synth.rs` (`SynthParams` に `step: StepParams` の patch_struct・`ModSrc::Step`・`ModDst::Reso`・`synth_map`)、
docs/score_format.md のシンセの節、テスト (`synth_params_default_matches_desc`・`inst_param_index_matches_names` は並びから自動で回る。段の値が拍に揃うことの
小さなテストを 1 つ)、`cargo xtask wasm` (synth の WASM と `.src`)。`crates/dsp` の `LfoWave` には足さない (dsp に足すと dsp に依存する全エフェクトの
WASM が作り直しになる)。

### 5.3 作曲での使い方 (案)

- 段のパターンは少数の型 (4 分の頭を強く / 裏を強く / 3+3+2 / 3 段の周期 / 乱数の段 (シード由来)) から曲ごとに引き、専用の乱数 (`step:<トラック>`) にする
  (既存の乱数の並びを変えない。compose_parallel.md 6 章の決まり)。
- 掛ける区間はドロップ (と後半のビルド) に限る案と、曲全体の案がある (5.5 の問 4)。音量の倍率は、ステップで平均の音量が下がる分を同じフレーズのソロで揃える
  (`new_presets_level_matched` と同じ考え方)。
- 似かよりの指紋 (`lead_layers::sig`) にステップの型を足すと、計測で別の音色として数えられる。

### 5.4 使うジャンル / パートの候補

| ジャンル | パート | 掛け先 | 理由 |
|---|---|---|---|
| peaktime | chords (スタブ)・arp・bass | cutoff + reso (+ drive) | アシッド・ダブテクノのフィルタの刻み (補) |
| psytrance | arp (主のシーケンス)・chords (副) | cutoff + reso | 16 分のシーケンスが主役。今はセクション単位の開閉だけ |
| uplifting | chords (ゲート)・pad | amp (ゲート) | トランスゲートの刻みの型を増やす (今はゲートのリリースが型) |
| proghouse・deephouse | chords (プラック / スタブ) | cutoff | 漸進的にフィルタが動く (補) |
| nudisco | chords (クラビ)・gtr | cutoff | フレンチハウスのフィルタ (補) |
| melodicdubstep | pad・chords | amp / cutoff | ハーフタイムの中の 16 分の動き。ウォブル (ベース) は今のフィルタの LFO が型なので触らない |
| bigroom・euphoric | chords (supersaw) | amp | サイドチェインと重なるので弱く (補) |
| (予定) acid techno・acid house・minimal techno・tech house・hard techno・future house・future bass・french house | 上と同じ | 上と同じ | 新ジャンルを足すときに最初から |

### 5.5 ユーザーへの確認 (選択式、4 問。先頭が推奨)

1. **どのパートに使うか**
   - (推奨) アルペジオ・シーケンスとコードのスタブ (主旋律・ベース・ドラムは触らない)
   - 上に加えてパッド (音量のゲート)
   - 上に加えてベース
   - 全部の上物 (主旋律も)
2. **どのジャンルから入れるか**
   - (推奨) peaktime・psytrance (16 分のシーケンスが主役) と、予定のアシッド系・テクノ系の新ジャンル
   - 上に加えて uplifting・proghouse・deephouse・nudisco
   - 全ジャンル (chiptune を除く) で曲ごとに確率で
   - まず 1 ジャンルだけ試して聴いてから決める
3. **何に掛けるか**
   - (推奨) ローパスのカットオフ + レゾナンス (シンセの中だけ。WASM はシンセだけ作り直し)
   - 上に加えてサチュレーター (エフェクトの drive を 16 分のオートメーションで)
   - 上に加えて音量 (ゲート)
   - カットオフだけ
4. **どのくらいの頻度・区間で使うか**
   - (推奨) 使うジャンルで曲の 3〜5 割、ドロップと後半のビルドだけ
   - 使うジャンルで全曲、ドロップだけ
   - 使うジャンルで全曲、曲全体
   - 曲の 2 割程度、アクセントとして 4〜8 小節だけ

### 5.6 既存の 6 ジャンルで使った結果 (2026-12-15)

5.5 のユーザーの決定: パートはアルペジオ・シーケンス・コードのスタブ・パッド (パッドは音量のゲート)、ジャンルは peaktime・psytrance・
uplifting・proghouse・deephouse・nudisco、掛け先はカットオフ + レゾナンス + サチュレーター (drive の 16 分のオートメーション)、
頻度は曲の 3〜5 割で、使う曲でもドロップと後半のビルドだけ。

**仕組み** (`sound/step.rs` の `song`、`generate` の強弱 (`expression`) の後に 1 回):

- ジャンルの定義 `SoundDef::step` (`StepDef { share, parts }`、既定 `StepDef::NONE` = 使わない)。データのジャンル (YAML) は使わない (`#[serde(skip)]`)。
- **使う曲**: `seed × 黄金比` の小数部 (ジャンルごとに `step-use:<ジャンル>` のラベルの乱数でずらす) が `share` 未満の曲。独立に引くと
  40 曲で ±1 割ぶれる (最初の版は 6 ジャンルとも 21 / 40 だった) ので、続きの seed で割合が揃う刻みにした。
- **パート**: 区間 (下) で音を鳴らしているシンセの候補を、`step-use:<ジャンル>` の乱数で半分の確率ずつ選ぶ (1 つも当たらなければ先頭)。
  段の型・深さの揺らぎ (0.75〜1 倍)・ゲートの rate はパートごとの `step:<トラック>` の乱数。共有の系列は引かない。
- **段の型**: カットオフは `values` (acid-techno と同じ 5 種)・rate はパートの値・glide 0.15。ゲートは足した `gates` (0 / -1 の 16 段のトランスゲート 4 種)・
  rate は 8 分 / 16 分・glide 0.2。
- **区間**: ドロップと、曲の後半 (開始小節 − 1 が曲の小節数の半分以上) に始まるビルド (`spans`)。音源の `mods` に `step` → カットオフ / レゾナンス /
  音量を深さ 0 で足し、`mods.<i>.depth` のオートメーションで区間の中だけ深さを上げる。ドロップは頭の 16 分で 0 → 深さ、ビルドは区間の全体で
  0 → 深さ (フィルタを開く掃引と一緒に深くなる)、区間の終わりは最後の 16 分で 0 へ。続く区間 (ビルド → ドロップ、ドロップ → ドロップ) は深さのまま繋ぐ。
- **drive**: `drive` > 0 のパートは、チェーンの頭のフィルタ・EQ の後に `drive` (amount 2.5、mix 0) を足し (nudisco の chords は頭のフィルタのループを保つ)、区間の中で `fx.drive.mix` を 16 分の段差
  (段の値 -1〜1 → mix 0〜上限、段の頭から 0.22 拍は一定で次の段へ 0.03 拍で移る) の 1 小節の clip のループで動かす。区間の終わりで mix 0 に戻す。
  段は同じパートの step の値 (len が 16 でない型は 16 段に折り返す)。

| ジャンル | 候補 (トラック: 掛け先と深さ) | 使った曲 (40 曲) | 掛けたパート (使った 16 曲の内訳) |
|---|---|---:|---|
| peaktime | chords (スタブ): カットオフ 1.5 oct・レゾナンス 0.2・drive 0.35、arp: 1.2 oct・0.15 | 16 | arp 12・chords 9 (drive 9) |
| psytrance | arp (主のシーケンス): 1.2 oct・0.2、chords (副のシーケンス): 1.0 oct・0.15 | 16 | arp 12・chords 9 |
| uplifting | pad: ゲート (音量 0.8)、arp: 1.0 oct・0.1 | 16 | pad 13・arp 6 |
| proghouse | chords (プラック): 1.0 oct・0.1、arp: 1.0 oct・0.1、pad: ゲート 0.5 | 16 | chords 13・pad 10・arp 8 |
| deephouse | chords (スタブ): 0.7 oct・0.08、8 分の段 (スウィングとずらさない) | 16 | chords 16 |
| nudisco | chords (クラビ / スタブ): 1.0 oct・0.1・drive 0.3 | 16 | chords 16 (drive 16) |

区間: 使った 16 曲で、peaktime ドロップ 43・後半のビルド 15、psytrance 46・16、uplifting 43・13、proghouse 36・16、deephouse 41・0、
nudisco 40・0 (deephouse・nudisco は曲の後半にビルドが無い)。計測は `step_lfo_report` (#[ignore])。

**譜面の変化**: ダイジェストが変わったのは 6 ジャンルの掛けたパートだけ (peaktime arp・chords、psytrance arp・chords、uplifting arp・pad、
proghouse arp・chords・pad、deephouse chords、nudisco chords)。acid-techno ほかは変わらない。使わない曲は `song` が何もしない (乱数も引かない)。

**音量** (`step_lfo_loudness`、6 ジャンル × 3 曲、どれも使う曲): 曲全体の RMS -16.4〜-14.5 dBFS、peak -1.00、モノラル化 -0.27〜-0.72 dB。
掛けたトラックだけのソロを掛けない譜面と比べて、RMS -0.70〜+0.25 dB (パッドのゲートで -0.6〜-0.7 dB。曲全体なのでドロップの中ではもっと下がる)、
peak -1.07〜+0.23 dB、6 kHz より上の瞬間の最大 -1.81〜+1.60 dB (ゲートの段差のクリックは出ていない)。

**検査**: `step_lfo_usage` (作曲だけ: 使い方を持たないジャンルは使わない・6 ジャンルは 40 曲のうち 12〜20 曲・区間の外では深さと mix が 0・
段の値 / rate / glide / mods の本数が音源の制約の内・既定の深さ 0・同じ seed で同じ譜面)、`step_lfo_loudness` (描画、上の基準)。

## 6. 進め方

### 6.1 並列の単位

[推測] **1 単位 = 1 ジャンル** (そのジャンルのプリセット / fm4 の音色 / キット 1〜5 個と、候補の表・音量の倍率・文書の節)。
ジャンルごとに乱数の系列が分かれている (`preset:<ジャンル>:<役割>`) ので、あるジャンルの候補を増やしても **ほかのジャンルの曲は変わらない**
(変わるのは選ばれた候補の音源・音量と、それに追従する `balance` の hold・`expression` のフィルタの LFO の配置。2026-12 の追加の記録と同じ)。

ただし共有のファイルが残る:

| 共有の箇所 | 衝突の形 | 対処 (下地として先に 1 回) |
|---|---|---|
| `synth.rs` の enum `Preset` の末尾と `Preset::base` の末尾 | 末尾への追記どうしの文字の衝突 (両方残せば済む) | ジャンルごとの区切りのコメントを先に置き、各担当は自分のジャンルの区切りの下に足す |
| `tests/sound.rs` の `NEW_PRESETS` (固定長 `[_; 15]`) と倍率の match | 長さの数字が必ず衝突 | `&[(名前, 下げ, 比べる既存, 倍率)]` のスライスにして倍率も表に持つ。compose_parallel.md の「ジャンルごとのテストのファイル」が入れば各ジャンルのファイルへ |
| キットの `BUILTIN`・`NAMES`・`render.rs` の `KITS` (固定長 `[_; 13]`) | 同上 | スライスにする |
| 旧来の型のジャンル (pianohouse・uplifting・bigroom・eurobeat・proghouse) の音源の組み立て (sound.rs の `Lead`・`Bass` などと `leads`・`bass`) | 5 ジャンルが同じ関数 | この 5 ジャンルは同じ担当で直列にするか、ジャンルのファイルに `Voice::Fn` で候補を持つ形 (`lead_alt`・`lead2` が既にそうしている) で足す |
| docs/score_format.md の表・docs/sound_design.md | 末尾の追記 | 記録はこの文書かジャンルの節へ。README は 1 行ずつ |
| キットの曲ごとの選択 (4.2) | 全ジャンルの `SoundDef` | compose_parallel.md 9 章の 3 (既定値の定数) の後に 1 回 |

同時に動かすのは 3 名まで。jcore (fm4 だけでジャンルのファイルに閉じる)・euphoric・melodicdubstep などフックのジャンルは並列に向く。
旧来の型の 5 ジャンルは 1 名に寄せる。

### 6.2 1 単位で確かめること

| 確かめること | どう | 基準 |
|---|---|---|
| 音量が既存と揃う | 候補の表は `timbre_levels_matched` (1.4 の手順、実際の譜面のラウドネスが ±1.5 dB)。`new_presets_level_matched` (`NEW_PRESETS` に行を足す)、型を付けたら `upper_shapes_sane`、キットは `kick_punch`・`drum_var_combos` | 同じフレーズのソロの RMS が比べる既存の候補と ±1.5 dB (倍率後)、peak 0.88 以下・有限・無音でない |
| ほかのジャンルの曲が変わらない | 譜面のダイジェスト (compose_parallel.md 4.2) が入れば `git diff --stat '*/digest/*'` で自分のジャンルのファイルだけが変わる。入るまでは `scripts/baseline.sh compare` (譜面・PCM) | 自分のジャンル以外の譜面・WAV が一致 |
| seed での揺らぎ | `preset_census` (この文書の 2 章。ジャンルの行の「同じ確率」が下がる)・`timbre_varies_per_seed`・`sameness_report` | 新しい候補が 50 曲で選ばれている、同じ確率が下がる |
| ジャンルの音量・モノラル互換・高域 | `IBGM_GENRES=<ジャンル>` で描画するテストに絞って: 各ジャンルの `*_loudness`・`*_sound`、`stereo_width_and_mono`、`master_highs`、`lead_stands_out` | RMS −17〜−14 dBFS・peak −1.0、モノラル化の低下 −1.5 dB 以内 (`lead_layers_sane` と同じ目安)、マスターの 4〜22 kHz が下限 (−15.9 dB) を割らない |
| 保存済みの譜面 | 既存のプリセット・キットの値を変えていないこと (差分で見る) | `examples/*.yaml`・`tests/fixtures/*.yaml` の PCM が同じ |

### 6.3 WASM の作り直しが要るか [事実]

- **プリセット・キット・fm4 の音色を今の機能だけで足す**: 要らない。プリセット (`Preset::base`)・キット (`builtin_kit`)・変種 (`drum_var`) は本体
  (`crates/core`) が値に解決して WASM に渡す (docs/plugins.md 4.1.30)。組み込みのシンセ・ドラムの WASM の材料は `plugins-src/builtin/{synth,drum}` と
  `crates/sdk`・`crates/dsp`・`crates/osc` だけ (各 Cargo.toml の依存と `crates/xtask` の `wasm_files`)。fm4 の音色は作曲 (`jcore.rs`) の値。
- **機能を足す** (ステップ型 LFO・`reso` の行き先・フォルマント・24 dB・リバース・ハードシンク・S&H): `plugins-src/builtin/synth` を変えるので
  `cargo xtask wasm` で `plugins/builtin/synth/synth.wasm` と `synth.src` を作り直す (`wasm_builtin_matches_source` が材料のハッシュを見る)。
  ドラムのキックの歪みの形なら drum、`drive` の形なら drive の WASM。**`crates/dsp`・`crates/osc`・`crates/sdk` を触ると、それに依存する全部の
  WASM が作り直し**になるので、機能はできるだけ各プラグインのクレートの中に置く。既定値で前と同じ出力にし、`scripts/baseline.sh compare` で
  既存の譜面の PCM が変わらないことを確かめる。
- ウェーブテーブルはオシレータ (`crates/osc`) の変更で、オシレータのプラグインの方針 (バッファ受け渡しの 1 本に統一) と一緒に決める。

### 6.4 順番の案

1. 下地 (1 回、曲は変えない): `NEW_PRESETS` とキットの表をスライスに、`synth.rs` にジャンルごとの区切り。
2. 並列 (3 名まで): jcore (fm4 の音色 4〜5 + キット `gabber`・`break`。キットは曲ごとの選択の仕組みが無くても jcore の `SoundDef::kit` を
   `gabber` に替える形で入れられる [推測]) / euphoric (スクリーチ・ベース・コード・鍵盤) / melodicdubstep・psytrance・nudisco・synthwave の B。
3. 旧来の型の 5 ジャンル (bigroom のリード → uplifting・proghouse のリード、proghouse の固有の音) を 1 名で直列に。
4. キットの曲ごとの選択 (作曲側) → 各ジャンルの 2 つ目のキット。
5. ステップ型 LFO (ユーザーの確認の後。機能 → 5.4 のジャンルの順)。
6. 予定の 15 ジャンルは、そのジャンルを足すときに 4.3・4.4 の行を使う。

## 7. 確かめていないこと

- 4 章の値は案で、単体の描画・聴感は確かめていない (作るときに `new_preset_report` で既存の候補との違いを測る)。
- (補) を付けた慣習は文献に当たり直していない。
- (済、2026-12-15) fm4 の音色の追加でエイリアシング (`jcore_fm_presets`) は基準内 (どれも -60 dB 以下)。
- ステップ型 LFO の負荷 (制御ブロックごとに段を 1 つ読むだけなので小さいと見ている [推測]) と、段の切り替えのクリック (glide で抑える) は未計測。
- 50 曲は seed 1〜50 (既定のオプション)。明るさ・--after の曲は数えていない。
