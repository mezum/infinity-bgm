# 作曲の crate 分割と WASM のプラグイン化の計画 (調査と計画、2026-12-16)

**この文書は調査と計画だけで、コードは変えていない。** 基準は main b0e4430。
「確かめた事実」には **[事実]**、見積り・判断には **[推測]** を付ける。数字は特に断りがなければ実測 (この調査で流したコマンド、
既存の文書 docs/compose_parallel.md 13.2・docs/test_review.md 2 章・docs/plugins.md 4.1.26〜4.1.30 の記録)。

ユーザーの要望 (要旨): 作曲の処理もいずれ WASM に分ける。共通にするのは **プリミティブな譜面の組み立てとユーティリティ** だけにし、
ジャンル特有になりがちなものは WASM の側に書く。テストの速さにも効くので **crate の分離は早めに**。

## 0. 結論 (1 ページ)

- **線の引き方** (2 章): ユーザーの定義どおり、共通は **SDK のプリミティブ** (普遍的・決定論的・頻出: リズムの型、アルペジオ化、スケールの構成音、
  譜面の組み立て、乱数。今の共通 2.4 万行のうち約 2,300 行) だけにし、意味を固定する (入力 → 出力の golden の検査)。方針 (旋律・構成・変わり目・
  音色の選び方、約 16,000 行 + 品質の仕上げ 2,700 行) は **追記だけの共有ライブラリ std** に置き、既存の関数の出力は変えず、新しい振る舞いは
  新しい版を足してジャンルが選ぶ (P4)。30 ジャンルへの複製 (最大 56 万行) はしない。
- **波及させない** (2.4、ユーザーの追加の要件): 実績では、ジャンルのファイルだけの変更 50 件は全部ほかに波及していない。波及は共通の方針の変更
  (アウトロ 29 ジャンル、旋律の変更 15〜16 ジャンル) とジャンルどうしの借りから来る。→ (b) SDK はプリミティブだけ + (c) std は追記だけ +
  (d) ジャンルどうしの借りの禁止、をジャンルごとのダイジェストの関門で強制。**版の固定は組み込みには成り立たない** (作り直しで入る) ので採らない。
- **crate** (3 章): **ジャンルごとに 1 crate** (+ std・入口 `ibgm-compose`・全ジャンル共通の検査の crate)。実測では 1 ジャンルを変えた担当の待ち時間の
  大半は「作曲だけの検査を全ジャンルで流す」実行 (472 秒、混んだ時) で、ビルドは 47 秒。分けた後は合わせて約 40 秒の見込み (描画 86 秒は別)。
- **WASM** (4 章): ジャンルのプラグインは SDK と std を静的にリンクし、`ibgm_compose` で譜面の YAML (約 40 KB) を返す。ホストの関数は不要だが、
  peak-time・hard-techno の `level_rumble` だけ作曲中に描画している (表に焼き込む案)。作曲は 1 曲 約 27 ms (ネイティブ、混んだ時) で、WASM でも 100 ms 以下の見込み。
- **段取り** (5 章): crate を分けるだけ (段 0〜3。切れ目は段 3 の 1 回) → 波及を止める (段 4〜6) → WASM 化 (段 7〜9)。最初は段 1 (逆向きの参照を切る) と
  「作曲だけの検査も `IBGM_GENRES` で絞る」。
- 段 0〜3 は済み (5.1〜5.3。段 3 で crate を分けた)。この文書は 2026-12-16 のセッションの区切りで止めた。**未了**: release の増分ビルドの計測、crate を分けた後の実測、2.1 の分類の行数の精査 (概算)。


## 1. いまの依存の地図

### 1.1 大きさ

[事実] `crates/compose/src` (main b0e4430):

| まとまり | 行数 | 中身 |
|---|---:|---|
| 共通 (`compose.rs`・`compose/*.rs`・`compose/sound/*.rs`、genre.rs を含む) | 23,593 | 生成の手順・計画・旋律・和声・構成・変わり目・音色・統計・指紋・曲名・登録簿 |
| ジャンル (`compose/genre/*.rs`、30 ジャンル + data.rs) | 23,011 | 1 ジャンル 330〜1,390 行 |
| テスト (`compose/tests/**`) | 27,904 | 下の内訳 |
| └ ジャンル専用 (`tests/genre/*.rs` 64 本、`tests/render/genre/*.rs` 32 本) | 7,474 + 1,219 | |
| └ 全ジャンル共通 (`tests/*.rs`、`tests/render/*.rs`) | 9,559 + 729 | structure・melody・harmony・sound・mood・digest など |
| └ 計測のレポート (`tests/reports/*.rs`、79 本、全部 `#[ignore]`) | 8,923 | |

1 つの crate (`ibgm-compose`) の中で、テストは `compose` モジュールの子 (`mod tests`) なので、**`pub(crate)` も非公開の関数も
自由に呼んでいる** (`plan_for`・`Harm::new`・`compose_melody` などを呼ぶテストのファイルが 10 個以上)。

### 1.2 共通のモジュールをジャンルがどう使っているか

[事実] 30 ジャンルのファイルの `use` と、本文中の `crate::compose::…` の道を機械的に数えた (数字は使っているジャンルの数。
data.rs は除く)。

| 共通のモジュール | 使うジャンル | 主に使うもの (使うジャンルの数) | 性格 |
|---|---:|---|---|
| ルート (`compose.rs`) | 30 | `Rng` 28・`Builder` 25・`Plan` 25・`Part` 17・`Sec` 14・`SOUND_BPM` 5・`filter` 1 | 組み立ての道具 + 計画 (読むだけ) |
| `Builder` のメソッド | 25 | `track` 223 回・`put` 127・`hold` 74・`notes` 56・`sweep` 38・`replace_bar` 13・`auto` 10・`env` 8・`ramp` 4・`place` 2・`has`・`len` | **プリミティブ** |
| `Plan` の項目 (読むだけ) | 25 | `seed` 124 回・`kit` 71・`secs` 39・`lead_oct` 24・`scale` 8・`kime` 8・`root` 7・`chords` 4・`peaks`・`genre`・`bars` 各 3 ほか | 計画の結果 |
| `sound` | 30 | `fx` 27・`sidechain` 26・`duck` 23・`adsr` 18・`synth` 17・`step` 7・`rave_orch` 5・`drum` 4・`swap_inst`・`BELL_LP`・`tail`・`copy_notes`・`hp` 各 3・`acid` 2・`vibrato` 2・`echo` 2・`fm_epiano_keys` 2 ほか 1 つずつ | 音色の組み立て (プリミティブ) が大半 |
| `sound::step` (ステップ型 LFO) | 8 | `StepDef`・`StepPart` | 部品の表の型 |
| `melody` | 29 | `Style`・`Contour`・`Figure`・`Op::*` 29・`ThemeDef` 24・`CAD_HALF` 23・`Line` 23・`CAD_TONIC` 22・`Motion` 16・`Chord` 12・`Common` 11・`Guide` 9・`Tension` 6・`Penta` 4 | **旋律の作り方の型 (方針の引数)** |
| `grid` | 29 | `Straight` 28・`Triplet` 1 | 3 連の格子の指定 |
| `transition` | 13 | `SpaceDef` 10・`SPACE_CALM` 6・`SPACE_BUSY` 4・`drop_orch_call_rubs` 1・`fx_at`/`Fx` 1 | 変わり目の表 |
| `form` | 3 | `Fake` (gabber・hard_techno・rawstyle) | 構成の型 |
| `rhythm` | 3 | `root_degree` (gabber・rawstyle)・`legato` (peaktime) | |
| `stats` | 3 | `is_harm`・`is_roll`・`is_under`・`expand` | 譜面を読む道具 |
| 登録簿 (`genre.rs` が再公開) | 30 | `GenreDef`・`GenreId`・`Genre`・`Hooks`・`FormDef`・`HarmonyDef`・`RhythmDef`・`SoundDef`・`ArrangeDef`・`TransitionDef`・`ChainDef`・`VaryDef`・`DrumMix`・`Lift`・`Tease`・`Arc`・`Valley`・`GapFill`・`IntroKind`・`OutroKind`・`Backbeat`・`KickTune`・`Perc`・`Echo`・`Mo`・`Tex`・`Motion`・リズムの定数 (`HAT8` 24・`CLAP` 22・`HAT16` 21・`OFF` 18 …)・`lead_layers` 13・`Inversion` 7・`Voice` 7 | **方針の表の型 (`GenreDef` の部品)** |
| ibgm-core の型 | 30 | `score::{Scale, Follow, Instrument, Score, Pos, Chord, Clip, NoteSeq, …}`・`synth::{Preset 30, DrumKind 29, DrumKit 29, SynthParams 13, ModDst, ModSrc, Wave, FilterMode, …}`・`fx::FxSpec` 27 | 譜面の型 |

[事実] ジャンルが使う共通の面は狭い: 組み立ては `Builder` の 12 メソッドと `sound` の音色の組み立て、読むのは `Plan` の 10 項目前後。
残りは **`GenreDef` の部品の型** (共通の処理が読む「方針の表」) を埋めるための型。

### 1.3 共通の処理がジャンルに渡す / 受ける型

[事実] (genre.rs)

- ジャンル → 共通: `GenreDef` (登録簿の 1 項目。`id`・`label`・`aliases`・`genre: Option<Genre>`・`group`・`seed_salt`・`bpm`・`family`・
  `scales`・`mood_scales`・`master_volume`・`themes`・`feel_energy`・`theme: ThemeDef`・`peak_tension`・`form: FormDef`・`rhythm: RhythmDef`・
  `harmony: HarmonyDef`・`progs: ProgDef`・`sound: SoundDef`・`arrange: ArrangeDef`・`transition: TransitionDef`・`space`・`hooks: Hooks`・`backing`)。
  どれも `&'static` の定数。`GenreDef::DEFAULT` と各部品の `DEFAULT` がある (compose_parallel.md 13.1 の 3)。
- 共通 → ジャンル: `Hooks` の 10 個の関数ポインタ。`tracks(&mut Builder, &Plan, bool)`・`rework`・`arranged`・`mixed`・`verse`・`drop`・`build`
  (どれも `&mut Builder, &Plan` [+ `&Sec`])・`instruments(&mut Builder, &Plan, &mut Rng)`・`orch(&mut Builder)`・`finish(&mut Score, &Plan)`。
  呼ぶ順は `generate` (compose.rs:428) が決める。
- 外 (アプリ・player) が使う公開の面: `generate`・`Options`・`After`・`Link`・`next_genre`・`endless`・`GENRES`・`Genre`・`genres()`・
  `genres_by_group`・`find_genre`・`parse_genre`・`bpm_range`・`class_offset`・`kick_beats`・`OVERLAP_STEP`・`load_genres` など。
  DJ (crates/player/src/dj.rs) が作曲から受けるジャンルの情報は **テンポ域 (`bpm_range`) と id だけ** (`next_genre` の中)。
  ハーフタイムなどの性質は譜面 (キックの位置 `kick_beats`) から読んでいて、ジャンルの情報としては受けていない。

### 1.4 ジャンルどうしの借り

[事実] ジャンルのファイルが別のジャンルのファイルの `pub(crate)` を使っている所 (テストを除く):

| 借りる側 | 貸す側 | 借りるもの |
|---|---|---|
| breakbeat-hardcore | happy-hardcore | 定義の残り・ピアノのリフ・ブレイクビーツの層の型とフィル・トラック (`use super::happy_hardcore as hh`、定義の大半) |
| trap | future-bass | `HAT_BASES`・`half_time`・`hat_rolls` |
| gabber | rawstyle | `PITCH_PATTERNS`・`climax_layer`・`hardclip` |
| uk-hardcore | rawstyle | `hardclip` |
| french-house・future-bass・nu-disco | deep-house | `safe_ninths` (短 9 度を避ける差し替え) |
| detroit-techno | deep-house | `STRING_PAD_GAIN`・`CHORD_STAB_GAIN` |
| acid-techno・detroit-techno・hard-techno・minimal-techno・tech-house | peak-time | `FM_PLUCK_GAIN`・`PERC_STAB_GAIN`・`PULSE_DRONE_GAIN` (音色の音量の倍率) |
| hard-techno | peak-time | `level_rumble` (下の 1.6 の描画を伴う) |
| minimal-techno | detroit-techno | `RIDES` |
| french-house | nu-disco | `SYNTH_STAB_GAIN` |

[事実] 共通の処理がジャンルのファイルを参照している所 (逆向き。crate を分けるときに切る必要がある):

| 場所 | 参照 |
|---|---|
| compose.rs:2074 (`compose_melody` の `Family::Euro`) | `genre::eurobeat::{EURO_A, EURO_B, EURO_RIFF}` |
| melody.rs:309 (`ThemeDef::DEFAULT`) | `genre::synthwave::SYNTHWAVE` |
| sound/lead_layers.rs:470 | `genre::eurobeat::EURO_SABI_VOL` |
| genre.rs | `mod` 30 行・`Genre` の enum・`BUILTIN` の表 (全ジャンルの `DEF`)・`rng_name` の 8 ジャンル |

テストの側も、`tests/sound.rs` の音量の倍率の表 (synthwave・nudisco・peaktime・deephouse・melodicdubstep の定数)、
`tests/genre/breakbeat_hardcore.rs` → `happy_hardcore::Source`、`tests/render/genre/happy_hardcore.rs` → `jcore::low_overlap`、
`tests/render/genre/bigroom.rs` → `uplifting::loudness`、`tests/genre/acid_house.rs` → `tech_house::groove` と、ジャンルをまたいで借りている。

### 1.5 共通の処理の中のジャンル特有の分岐

[事実] **ジャンルの id で分ける分岐は共通の処理からほぼ消えている** (plugins.md の段 4c〜4e で `GenreDef` の値とフックに移した)。
残っているのは:

- `Genre::X` を名前で書いている所: genre.rs の `rng_name` (8 ジャンル。id を付け直す前の名前を乱数の系列名に使う。変えると曲が変わる) だけ。
- **系統 (`Family::Dance` / `Euro` / `Chip`) での分岐が 120 か所**: compose.rs 36 (Euro 16・Chip 13)・form.rs 13・sound.rs 11・harmony.rs 10・
  transition.rs 8・sound/vary.rs 6・ending.rs 2・fingerprint.rs 2・sound/chains.rs 2・sound/expression.rs 2・rhythm.rs 1・sound/lead_layers.rs 1。
  Euro はユーロビート 1 ジャンル、Chip はチップチューン 1 ジャンルだけなので、**実質はジャンルの分岐**。
  例: `chop_euro`・`spread_euro` (compose.rs)・`chip_section` (編曲)・`form::euro`/`chip`・`ClassicSound` (音色の表 3 か所)。
- ジャンルのファイルの定数を直接読む所 (1.4 の逆向きの 3 か所)。

### 1.6 作曲の中の描画 (WASM で問題になる)

[事実] `peaktime::level_rumble` (peak-time と hard-techno の `finish` フック) は、**作曲の途中で譜面の一部を `crate::render` で描画して**
RMS を測り、ランブルの音量を決めている (genre/peaktime.rs:441、genre/hard_techno.rs:775)。作曲が描画エンジン (ibgm-core の
レンダラと WASM の音源) に依存しているのはここだけ。WASM のジャンルのプラグインにするときは、ホストの関数 (描画して RMS を返す) を
呼ぶか、値を表に焼き込むかを決める必要がある (4.3)。

### 1.7 データのジャンル (YAML) との関係

[事実] `genre/data.rs` は `plugins/{作者}/{名前}/*.yaml` の `genres:` を `GenreDef` にする。部品は **組み込みのジャンルの名前で借りる**
(`builtin(name)` で組み込みの `GenreDef` を引き、その `theme`・`progs`・トラック定義などを使う)。フックは書けない。
読むファイルは ibgm-core の `plugins::genre_files()` から受け取る (作曲の crate はファイルを読まない)。

### 1.8 外から見た作曲の速さ

[事実] `IBGM_TEST_JOBS=1 cargo test --release -p ibgm-compose score_digest -- --test-threads=1` (30 ジャンル × 33 曲 = 990 曲を 1 本のスレッドで作曲し、
譜面の部分ごとに YAML にしてハッシュ) が **26.3 秒 = 1 曲 約 27 ms** (Apple M4、load average 40〜55 の混んだ時。空いていればもっと速い)。
描画 1 曲 (15〜22 CPU 秒、docs/test_review.md) の 1/500〜1/800 で、作曲は全体の時間にほぼ効いていない。
連続再生の選び直し (`endless`) は 1 曲に最大 `REROLL_TRIES` = 8 回作曲する。

## 2. 線の引き方 (何を「共通」にするか)

### 2.0 ユーザーの定義 (2026-12-16、統括経由)

- **プリミティブ = 普遍的で、決定論的で、頻出する処理**。例: 「n 分音符 + m 分休符のループの生成」「指定した和音の駆け上がり・下がりのアルペジオ化」
  「曲のスケールから構成音を取得する」。
- それらは **プラグイン SDK (`crates/sdk`) のユーティリティ** として入る。作曲のプラグインは SDK だけに依存し、**SDK には方針
  (旋律をどう作るか・構成をどう決めるか・どの変わり目に何を置くか) を入れない**。
- 段階は分ける (crate を分けるだけの段 / 波及を止める段 / WASM 化の段)。
- **版の固定には期待しない**: 組み込みの WASM はリポジトリのソースから作り直すので、共通の部品を変えれば作り直しで全プラグインに入る。

### 2.1 今の共通の処理の仕分け

[推測] 関数ごとに読んで 3 つに分けた (行数は関数の行数の概算。compose.rs のメソッドは目で数えた)。

| 区分 | 中身 (今の場所) | 行数 |
|---|---|---:|
| **SDK に入るプリミティブ** | 乱数 `Rng` (compose.rs、約 60)・譜面の組み立て `Builder` の `track`/`put`/`hold`/`notes`/`sweep`/`replace_bar`/`auto`/`env`/`ramp`/`place` と位置の計算 (`pos`・`beat_of`・`extend_holds`、約 450)・リズムの型の文字列 (`"x-x-"`) の読み取り (melody.rs の `parse_cell`・`rhythm`・`to_seq`・`cut`・`pieces`、約 170)・スケールと和音の計算 (`Harm`・`chord_info`・`respell`・`root_name`・`class_offset`・harmony.rs の `chord`/`info`/`is_triad` の判定部分・melody.rs の `penta`・`semi`・`shift`・`fit_range`、約 450)・3 連の格子への写像 (grid.rs、342)・音色とエフェクトの組み立て (sound.rs の `synth`・`drum`・`adsr`・`vibrato`・`sidechain`・`duck`・`hp`・`echo`・`amp`・`tail`・`swap`・`swap_inst`・`copy_notes`・`move_secs`・`track_preset`、約 250)・譜面を読む道具 (stats.rs の `expand*`・`is_*`・`kick_beats`・`onsets`・`bar_masks`・`chord_seq`・`bass_line`・`brightness`、約 600) | **約 2,300** |
| **ジャンル側に移る方針** | 生成の手順と計画 (compose.rs の `generate`・`plan`・`progs`・`compose_melody`・`climb_last_drop`・`harmonize`・`chop_euro`・`spread_euro`・`underpin`・`emit_melody`・`arrange`・`dance_section`・`chip_section`・`layer_*`、約 3,800)・旋律の作り方 (melody.rs の `motif`・`phrase`・`connect`・`theme*`・`pre_chorus`・`add_pickup`・`build_roll`・`place_climax`・`assign`・`pick_ct`・`fill_weak` ほか、約 2,300)・和声の方針 (harmony.rs の `pivot`・`plain`・`material`・`mood_weight`・`link_end`、約 900)・構成 (form.rs、1,028)・変わり目 (transition.rs、1,170)・始まりと終わり (ending.rs、498)・バッキング (backing.rs、818)・リズムの表 (rhythm.rs、760)・音色の選び方と表 (sound.rs の `choose*`・`kick_inst`・`drums`・`fx_tracks`・`chip`・`bass`・`pad`・`chords`・`arp`・`leads`・`accomp_cut`・`route` と ClassicSound など、約 2,000)・sound/ の `uppers`・`lead_layers`・`chains`・`acid`・`filter_loop`・`step` (約 2,500)・曲名 (title.rs、325) | **約 16,000** |
| **どちらとも言えない** (品質を支える方針。系統で共有したい) | 旋律の仕上げ (melody.rs の `tidy`・`recover_leaps`・`limit_runs`・`fill_gaps`・`break_scales`・`snap_penta`・`soften`・`polish`・`tension_ok`・`peak_tensions`、約 900)・転回形とベースの声部 (inversion.rs、388)・音量とステレオの基準 (sound.rs の `balance`・`stereo`・`groove`・`lead_unit_db`・`lead_alt`、約 400)・値の揺らぎと表情 (sound/vary.rs・expression.rs、約 720)・DJ との約束 (ending.rs の setup 8 小節・`After` に合わせたイントロの和声、compose.rs の `tempo_walk` など、約 300) | **約 2,700** |
| (ホスト側に残る) | 登録簿・`next_genre`・`endless`・`After`・`Link`・`Options`・指紋 (fingerprint.rs、318。選び直しで曲どうしを比べる)・データのジャンルの読み込み (data.rs・leak.rs、約 800) | 約 1,500 |

[事実] 今の SDK (`crates/sdk`、約 1,200 行) は音源・エフェクトの trait と WASM の糊だけで、作曲のものは無い。
譜面の型 (`Score` など) は ibgm-core にあり、ibgm-core は wasmtime に依存している (4.2)。プリミティブを SDK に入れるには、
**譜面の型を SDK (または wasmtime なしの crate) に下ろす** 必要がある。

### 2.2 方針をジャンル側に移したときの重複と扱い

ジャンル側に移る方針は約 16,000 行 (+ どちらとも言えない 2,700 行)。30 ジャンルが全部を持つと約 56 万行になる。扱いの案:

| 案 | 中身 | 重複 | 波及 (ユーザーの目標) | 手間 |
|---|---|---|---|---|
| **P1 素直に複製** | 各ジャンルが方針のコードを自分の crate に写して持つ | 最大 56 万行 (30 × 1.9 万)。ジャンルが使わない部分 (Euro・Chip の分岐など) を削っても 1 ジャンル 1 万行前後 | 無し (完全に独立) | 共通の直し (例: 旋律の仕上げの不具合) を 30 回。担当が他ジャンルの写しを読む量が増える |
| **P2 系統ごとの共有 crate** | ダンス系・ユーロ・チップの 3 つ (または GUI の系統 6 つ) に方針の crate | 3〜6 倍 | 系統の中には戻る (ダンス系は 28 ジャンル。実質今と同じ) | 中 |
| **P3 雛形から生成** | 方針の雛形から各ジャンルに写しを作る (再生成はジャンルの担当が選んだときだけ) | P1 と同じ (生成物をコミット) | 無し。雛形の改善は再生成した時に入る (ジャンルごとの「版」をソースに持つ形。作り直しでは壊れない) | 生成した写しの差分が大きく、レビューしづらい |
| **P4 追記だけの共有ライブラリ (推奨)** | 方針は共有のライブラリ (std) に置くが、**既存の関数の出力を変えない** 決まりにする。振る舞いを変えたいときは新しい関数 / 新しい型 (`Contour::V2` など) を足し、使うジャンルが自分の `GenreDef` で選ぶ。全ジャンルが新しい方へ移ったら古い方を消す (出力不変の掃除) | 無し (古い版と新しい版が一時的に並ぶ分だけ) | **既存のジャンルには波及しない** (選んだジャンルだけ変わる)。破ったことはジャンルごとのダイジェストが落とす (2.4.3) | 小。今の「2 段の決まり」(下地 → 値) を、std のすべての変更に広げたもの |

**推奨: P4**。SDK (プリミティブ、意味を固定) + std (方針、追記だけ) + ジャンル (選ぶ・上書きする)。理由:
(1) 実績として、2 段の決まりで入れた共通の変更 (7992341・e8b7b67・2943886) は、値を入れたジャンルしか変えていない (2.4.1)。それを例外なく
全部の変更に課せば、ユーザーの目標がコードの重複なしに成り立つ。(2) 版の固定に頼らないので、組み込みの WASM を作り直しても出力は変わらない
(std の既存の関数の出力が変わらないため)。(3) 違反はジャンルごとのダイジェストで機械的に分かる。
ジャンルが std の型で書けない作り方をしたいときは、ジャンルの crate に自分の関数を書く (今のフックと同じ。P1 を部分的に使う)。

P4 の弱点: 古い版が溜まる (掃除の作業が要る)。不具合の修正 (例: 旋律の仕上げが禁則を見落とす) は既存の出力を変える → **不具合の修正も
「新しい版を足して、直したいジャンルが選ぶ」** が原則。全ジャンルを一度に直したいときは「全体の変更」として統括とユーザーの判断で入れ、
ダイジェストを全部書き直す (今のアウトロの変更 6ed4a8f と同じ扱い。例外として記録する)。

### 2.3 SDK のユーティリティの「出力を変えない」ことを固定する検査

[推測] 形:

- **入力 → 出力の固定値の表** (golden): 関数ごとに代表の入力 10〜30 個と、期待する出力をテストのソースに直書き。例:
  `assert_eq!(loop_pattern(Div::N8, Div::N16, bars(1)), "x-x-x-x-x-x-x-x-")`、
  `assert_eq!(arpeggio(&chord("Am7"), Dir::Up, Div::N16, 1), [57, 60, 64, 67, 69, …])`、
  `assert_eq!(scale_tones(Key::A, Scale::Minor), [9, 11, 0, 2, 4, 5, 7])`。
- **乱数を通す関数は全域のハッシュ**: seed 1〜1000 × 代表の引数で出力を作り、FNV のハッシュ 1 つを定数で持つ (`assert_eq!(hash, 0x…)`)。
  1 ビットでも変われば落ちる (`Rng` そのものもこれで固定する)。
- 決まり: SDK の既存の関数の golden を書き換える変更は **不具合の修正だけ** で、ジャンルのダイジェストがどう変わったかを添える。
  新しい振る舞いは新しい関数で足す。golden のファイルは SDK の crate の中 (`crates/sdk/src/compose/tests.rs` など)。
- std (P4) も同じ考えで、std の関数の golden はそれを使うジャンルのダイジェストが兼ねる (std 専用の golden は要らない)。

### 2.4 設計の目標: 1 ジャンルのための修正をほかのジャンルに波及させない (2026-12-16 追加の要件)

ユーザーの要件: crate 分けや WASM 化では、特定のジャンルのために変えた修正が、ほかのジャンルに影響しないようにしたい。

#### 2.4.1 いま波及している所の棚卸し

[事実] main のダイジェストのファイル (`tests/digest/<ジャンル>.txt`) を変えた直近 60 コミット (マージを除く) で、変わったジャンルの数と
触ったソース:

| 変わったジャンル | コミット | 触ったソース |
|---:|---|---|
| 29 (全部) | 6ed4a8f アウトロの終わりの小節を 4 → 2 | ending.rs |
| 29 (全部) | 66c07bd アウトロの終わりの合図の位置 | compose.rs・ending.rs・form.rs |
| 15 | 1d8ab6f 最高潮のテンションに短調の 11・13 度 | melody.rs・stats.rs |
| 16 | 0f9bca3 小節頭のジグザグの直し (まだ main の外の枝) | melody.rs |
| 13 | 7992341 キメ・最高潮の 7・9 度 (段 2: ジャンルの強さの値) | ジャンルのファイル 13 個 (段 1 の下地は出力不変) |
| 10 | e8b7b67 変わり目の FX の値を 10 ジャンルに | ジャンルのファイル 10 個 (下地は `GenreDef::space` の既定 None で出力不変) |
| 6 | 2943886 ステップ型 LFO を 6 ジャンルに | ジャンルのファイル 6 個 |
| 2 | 7ec3256 キット 808 を足し 2 ジャンルに当てる | ジャンルのファイル 2 個 |
| 1 | 残りの 50 コミット (ジャンルの調整・新ジャンル) | そのジャンルのファイル (+ 新ジャンルは genre.rs) |

- [事実] **ジャンルのファイルだけを触ったコミットは、どれもそのジャンルのダイジェストしか変えていない** (50 件)。共通の処理に「下地 (既定値で出力不変)
  → 値 (ジャンルのファイル)」の 2 段で入れた変更 (7992341・e8b7b67・2943886) も、値を入れたジャンルだけが変わった。
- [事実] 波及しているのは **共通の処理の方針そのものを変えたとき** (ending.rs・melody.rs・form.rs・compose.rs)。1 つのジャンルの問題を直す
  動機でも、共通の関数を直すと全部 (または同じ系統の全部) が変わる。
- ジャンルどうしの借り (1.4): 貸す側を変えると借りる側も変わる。peak-time の定数・`level_rumble` に 6 ジャンル、deep-house の `safe_ninths` に
  3 ジャンル、rawstyle に 2 ジャンル、future-bass に trap、happy-hardcore に breakbeat-hardcore (定義の大半)。
  [推測] 貸す側の担当は借り手を意識していない (例: future-bass の仕様合わせ 17a3e34 は trap を変えなかったが、変えうる)。
- 共通の音色の表・ドラムのキット: `sound.rs` の表 (`Preset::`・`DrumKit::` を 46 か所) と ibgm-core のプリセット・キット。キットの音色 (ibgm-core) を
  変えると、譜面は変わらず (ダイジェスト不変) **描画だけ** が全部の使用ジャンルで変わる。ダイジェストでは見えない。
- 全ジャンル共通の検査: 共通の検査のファイル (`tests/*.rs`・`tests/render/*.rs`) にジャンルの名前 (`Genre::X`) が 169 か所 (例外と、特定のジャンルを
  例に取る所)。1 ジャンルの例外を足すと、ほかのジャンルの基準と同じ式・同じファイルを触る。ジャンルごとの基準の表 (`tests/genre/mod.rs` の
  `LIMITS` 30 行) は既にジャンルのファイルの側に寄せてある (compose_parallel.md 13.1 の 4)。

#### 2.4.2 仕組みで保証する案

| 案 | 中身 | 重複 | 手間 | 保証の強さ |
|---|---|---|---|---|
| (a) 共通の部品の版を固定 | ジャンルが使う共通の部品の版を固定する | 古い版の写し | 大 | **組み込みには成り立たない** (ユーザーの指摘: 組み込みの WASM はリポジトリのソースから作り直すので、共通を変えれば作り直しで全部に入る)。外部 (第三者) のプラグインにだけ自然に成り立つ (自分の .wasm を作り直すまで変わらない) |
| (b) SDK はプリミティブだけ | 方針を SDK に置かない。SDK の関数は意味を固定 (2.3 の golden) | 無し | 中 (2.1 の切り分け) | SDK の変更は既存の出力を変えない (golden が守る) |
| (c) 2 段の決まりを全部の共通の変更に | std の既存の関数の出力を変えない。新しい振る舞いは新しい版を足し、ジャンルが選ぶ (2.2 の P4) | 一時的な古い版だけ | 小 | 決まり + ジャンルごとのダイジェストの関門で、違反は必ず分かる |
| (d) ジャンルどうしの借りを禁止 | 借りる部品は std に上げる (以後は追記だけ) か、借りる側が写しを持つ | 写すなら 1.4 の部品 (定数・`safe_ninths` 約 40 行・trap のハット約 150 行・gabber の rawstyle の部品・breakbeat-hardcore は happy-hardcore の大半 ≈ 900 行) | 小〜中 | 借りによる波及が無くなる |

**推奨: (b) + (c) + (d)、強制はジャンルごとのダイジェストの関門 (2.4.3)。(a) は採らない** (外部のプラグインの性質として注記するだけ)。
軸は「共通には意味が固定された純粋な関数だけ (SDK)。方針は追記だけの std かジャンル自身」。
理由: 実績として、ジャンルのファイルだけの変更は 50 件全部ほかに波及していない (2.4.1)。波及は共通の方針の変更と借りからだけ来るので、
その 2 つを決まり (追記だけ・借りは std 経由) と関門で止めれば、コードの重複なしで足りる。

#### 2.4.3 検査の側

[推測] 案:

- **ジャンルごとのダイジェストを、そのジャンルの crate の中に置く** (`crates/genres/<id>/digest.txt` と、そのジャンルの crate の `#[test] fn digest`)。
  ジャンルの crate のテストは自分のダイジェストしか見ないので、ほかのジャンルの変更では落ちない。SDK / std を変えたときは、
  ワークスペースの全ジャンルの crate のテストで、変わったジャンルが全部出る (今の `score_digest` と同じ情報)。
- **全ジャンル共通の検査は「譜面という出力だけ」を見る** (今の検査の多くは `plan_for`・`Harm::new` などの内部も見ている。内部を見る検査は
  std の crate の単体の検査に移し、全ジャンル共通の検査は `generate` の結果の `Score` だけを受ける形に)。
- **ジャンルごとの例外はジャンルの側が宣言する**: 今の `Limits` (短調の上限・キック) を広げ、共通の検査の `matches!(g, Genre::X | …)` の例外
  (169 か所の大半) を性質の名前の項目 (`Limits { filter_moves: false, melody_leaps_max: 0.3, .. }` など) に置き換える。`Limits` はジャンルの crate が
  `GenreDef` の横 (テスト専用の定数) に持ち、検査の crate は登録簿から引く。検査のコードにジャンルの id を直書きしない。
  [推測] 置き換えは 1 検査ずつで、出力 (譜面) は変わらない。手間は検査 30 本前後 (compose_parallel.md 3 章の「例外を中に持つ 30 本」)。
- **方針がジャンル側に散ったあとも品質の検査を保つ**: 全ジャンル共通の検査の中身 (旋律の跳躍・同音の連続・和音とのぶつかり・構成の長さと格子・
  DJ との約束・音量の範囲など) を、譜面を受けて結果を返す関数の集まり (検査のライブラリ `ibgm-compose-checks`、
  `fn check_song(s: &Score, l: &Limits) -> Vec<Failure>` の形) にする。各ジャンルの crate のテストは自分の曲 (seed 1〜20 など) にそれを掛ける。
  方針をどこに置いても (std でもジャンル自身のコードでも)、出力の譜面に同じ基準が掛かる。ジャンルをまたぐ検査 (ジャンルの区別 `sameness`・
  連続再生の並び) だけは検査の crate に残す。検査の基準を変えるのは「全体の変更」(全ジャンルに効く) として扱う。
- 描画だけが変わる変更 (ibgm-core のキット・音色) はダイジェストで見えない。今どおり描画の検査 (`tests::render`) と、必要なら
  「描画のダイジェスト」(曲の PCM のハッシュ。描画は決定的) を将来足す。

#### 2.4.4 「触ったジャンル以外が変わっていない」の確かめ方

| | 今 | 分けた後 |
|---|---|---|
| 担当 | `cargo test score_digest` (全ジャンル 30 × 33 曲) が落ちたら、`git diff --stat .../digest/` で変わったジャンルを見る | `cargo test -p genre-<id>` で自分のジャンル。SDK / std を触っていなければ **ほかのジャンルの crate はビルドもされない** (cargo の依存で、変えていない crate は作り直されないことが、ほかに波及していない証拠になる) |
| 統括 | マージ前に `git diff main...<枝> --stat -- '*/digest/*'` | 同じ (ファイルの場所が `crates/genres/<id>/digest.txt` に変わるだけ)。加えて `git diff --stat main...<枝> -- crates/sdk crates/compose-std` が空なら、ほかのジャンルの検査は省ける |
| CI (push の前) | 全テスト | 全テスト (同じ)。ジャンルの crate のテストは並列にビルド・実行される |

## 3. crate の分け方の案 (早めにやる部分)

### 3.1 いまの遅さの内訳 (実測)

[事実] Apple M4 (10 コア)、`scripts/heavy.sh` の札の中で 1 回ずつ。同じ機械でほかの担当が動いていて **load average が 25〜86** と高かった
(空いている時より遅い。比は参考になるが絶対値は割り引くこと)。計測のために trap.rs の末尾に注釈を 1 行足し、最後に元に戻した。

| 何を | コマンド | 所要 |
|---|---|---:|
| まっさらなビルド (依存を含む) | `cargo test --release -p ibgm-compose --no-run --timings` | 423 秒 (load 65〜86)。うち `ibgm-compose` の lib 128 秒・テスト用 147 秒 (並行)、wasmtime 系 (cranelift-codegen 207 秒など) |
| ジャンルのファイルを 1 行変えた後の lib の再ビルド | `cargo build --release -p ibgm-compose` | **40 秒** |
| 同じく、テストの実行ファイルの再ビルド | `cargo test --release -p ibgm-compose --no-run` | **47 秒** (`cargo test` は lib とテスト用の 2 つを作り直す) |
| ダイジェスト (30 ジャンル × 33 曲、1 スレッド) | `IBGM_TEST_JOBS=1 … score_digest -- --test-threads=1` | 26.3 秒 (1 曲 約 27 ms) |
| 1 ジャンル (trap) 専用の検査 | `… tests::genre::trap` | 0.4 秒 (3 本) |
| 作曲だけの全部 (全ジャンル) | `IBGM_TEST_JOBS=8 … -- --test-threads=8 --skip tests::render` | **472 秒** (168 本。compose_parallel.md 13.2 の空いた時の記録は 120〜150 秒) |
| 描画を 1 ジャンル (trap) に絞る | `IBGM_GENRES=trap IBGM_TEST_JOBS=8 … tests::render` | 86 秒 (40 本) |
| release の増分ビルド (`CARGO_INCREMENTAL=1`) | | **未了**: この機械では `RUSTC_WRAPPER=sccache` が効いていて、増分と併用できずに失敗した (sccache は増分を扱わない)。測り直しは sccache を外して |

**遅さの元の切り分け** (1 ジャンルだけを変えた担当が今の決まりで流す場合): ビルド 47 秒 + 作曲だけの全部 472 秒 (空いていれば 120〜150) +
描画 86 秒。**一番大きいのは「作曲だけの検査を全ジャンルで流す」実行の時間**で、次が描画、ビルドは 1 割弱。
ビルドは「1 行でも変えると 7.4 万行の crate を丸ごと作り直す」(release は増分なし) ので、crate を分けると縮む。


### 3.2 案

| 案 | crate | ジャンルを 1 つ変えたときに作り直すもの |
|---|---|---|
| (a) ジャンルごと | `ibgm-compose-std` (今の共通) + `genre-<id>` × 30 + `ibgm-compose` (登録簿・公開の入口) + `ibgm-compose-tests` (全ジャンル共通の検査) | そのジャンル (約 0.8 万行 + 専用のテスト) と借りている側・`ibgm-compose`・検査の crate (約 1 万行) |
| (b) 系統ごと | std + `genres-house`・`-techno`・`-trance`・`-bass`・`-hardcore`・`-retro` (GUI の `Group` の 6 つ) + 入口 + 検査 | その系統 (3,000〜6,000 行 + 専用のテスト) と入口・検査 |
| (c) std + ジャンル 1 つ | std + `ibgm-compose-genres` (30 ジャンル) + 入口 + 検査 | ジャンルの crate 全体 (2.3 万行 + 専用のテスト 0.9 万行) と入口・検査 |

[推測] 見積り (行数に比例するとして、テスト用のビルド 7.4 万行 = 47 秒 → 約 0.6 ms/行。リンクは 1 実行ファイル数秒):

| | ジャンルを 1 つ変えた後のビルド | 作曲だけの検査 (そのジャンル) | 合計 (描画 86 秒を除く) |
|---|---:|---:|---:|
| 今 | 47 秒 | 472 秒 (全ジャンル) | 約 520 秒 |
| (a) ジャンルごと | ジャンルの crate 1〜3 秒 + 検査の crate (約 1 万行) 6〜10 秒 + リンク 2 本 → **約 15 秒** | `IBGM_GENRES` を作曲だけの検査にも効かせて 1/30 → **約 15〜25 秒** (+ ジャンルをまたぐ検査) | **約 40 秒** |
| (b) 系統ごと | 系統の crate (3,000〜6,000 行 + 専用のテスト) 3〜5 秒 + 検査 + リンク → 約 20 秒 | 同じ | 約 45 秒 |
| (c) ジャンル 1 つ | ジャンルの crate (3.2 万行) 約 20 秒 + 検査 + リンク → 約 30 秒 | 同じ | 約 55 秒 |

- **速さの大半は crate の分け方ではなく「作曲だけの検査をジャンルで絞る」ことから来る** (472 → 20 秒前後)。これは crate を分けなくても
  入れられる (今 `IBGM_GENRES` は描画にだけ効く)。crate の分割はビルドの 47 秒 → 15〜30 秒と、「ほかのジャンルの crate が作り直されない =
  波及していない」ことが目に見える点が効く。
- 共通 (std) を変えたときは、30 のジャンルの crate が並列にビルドされる (今は 1 つの crate のフロントエンドが 1 本のスレッド)。全体のビルドも
  今より速くなる見込み。ただしテストの実行ファイルが 30 本増え、それぞれ wasmtime を含むのでリンクの回数が増える (描画する検査を持つ
  ジャンルの crate だけ ibgm-core に依存させれば減らせる)。
- 推奨は **(a)**。並列の担当の衝突 (3.4) と波及の見え方 (2.4.4) でも (a) が一番よい。


### 3.3 全ジャンル共通の検査と描画の検査の置き場所

[推測] 推奨の形:

| 検査 | 置き場所 | 理由 |
|---|---|---|
| ジャンル専用 (`tests/genre/<名前>.rs`・`tests/render/genre/<名前>.rs`) | そのジャンルの crate の `#[cfg(test)] mod tests` | ジャンルの非公開の部品を見る。ジャンルの crate の中なら `pub(crate)` のまま |
| 全ジャンル共通 (structure・melody・harmony・sound・mood・stereo・expression・backing・title・reroll・lead_layers・space_fx・digest) | 検査の crate `ibgm-compose-tests` (全ジャンルに依存) | 全ジャンルを回す。ジャンルの区別 (`sameness`) も |
| 共通の処理だけの単体の検査 | std (段 6 の後は SDK の golden、2.3) | |
| 描画する共通の検査 (`tests/render/{sound,stereo,structure}.rs`) | 検査の crate の `render` モジュール (今と同じ `tests::render` の接頭辞と `IBGM_GENRES`) | |
| 計測のレポート (`reports/`、全部 `#[ignore]`) | 別の crate `ibgm-compose-reports` (または検査の crate の `--features reports`) | 8,900 行あり、毎回のビルドに入れない |

全ジャンル共通の検査は今、`plan_for`・`Harm::new`・`compose_melody` など共通の処理の非公開の関数を呼んでいる。検査の crate に移すと
それらを `pub` にする必要がある。**`#[doc(hidden)] pub` にして `pub mod internals` 1 か所から出す** (または std の feature `test-api`)
のを推奨 (WASM の境界は譜面なので、Rust の `pub` を広げてもプラグインの API にはならない)。

ジャンルを 1 つだけ変えた担当が流すもの (分けた後):

```sh
# 1. そのジャンルの crate のテスト (専用の検査とそのジャンルのダイジェスト。作曲だけ)
cargo test --release -p genre-trap
# 2. 全ジャンル共通の検査をそのジャンルだけで (IBGM_GENRES を作曲だけの検査にも効かせる。今は描画だけに効く)
IBGM_GENRES=trap cargo test --release -p ibgm-compose-tests -- --skip render
# 3. 描画 (今と同じ)
scripts/sandbox.sh 'IBGM_GENRES=trap IBGM_TEST_JOBS=8 cargo test --release -p ibgm-compose-tests -- --test-threads=8 render'
```

SDK / std を触っていなければ、ほかのジャンルのダイジェストは見なくてよい (2.4.4。ほかのジャンルの crate は入力が変わっていない)。

ただし、ジャンルをまたぐ検査 (`sameness` のジャンルの区別、`next_genre` の並び、`gap_keeps_tail_and_fills` の集計) は絞ると意味が
変わる。今の `IBGM_GENRES` と同じく「絞ったときは飛ばしたと出す」にする。

### 3.4 並列の担当どうしの衝突と、新ジャンルで触るファイル

[事実] 今、新ジャンルで共通のファイルを触る所: `genre.rs` (`mod`・`Genre` の enum・`BUILTIN`)・`tests/genre/mod.rs` (`mod` と `LIMITS` の表)・
`tests/render/genre/mod.rs` (`mod`)・`src/ui.rs` の `genre_blurb`・README の一覧 1 行・ダイジェストのファイル (新規)。

| 案 | 新ジャンルで触る共通のファイル | 並列の枝の衝突 |
|---|---|---|
| 今 | genre.rs 3 か所・tests/genre/mod.rs 2 か所・tests/render/genre/mod.rs 1・src/ui.rs 1・README 1 | 全部「末尾に足す」の文字の衝突 (両方残すで解ける) |
| (a) | ワークスペースの `Cargo.toml` (`members` が `crates/genres/*` の glob なら 0)・入口の crate の `Cargo.toml` の依存 1 行と登録の表 1 行・`Genre` の enum 1 行 (残すなら)・README 1 行。説明文と `LIMITS` はジャンルの crate に移せる | 入口の crate の 2〜3 行だけ |
| (b) | 系統の crate の `lib.rs` 2 行・入口の表 1 行 | 同じ系統を 2 人で足すと系統の crate で衝突 |
| (c) | ジャンルの crate の `lib.rs` 2〜3 行・入口 1 行 | 今とほぼ同じ |

[推測] (a) で説明文 (`genre_blurb`) と基準 (`LIMITS`) を `GenreDef` の横 (ジャンルの crate) に持たせれば、新ジャンルは
**新しい crate のフォルダ + 入口の 2 行** になる。`seed_salt` の割り当て (統括) と `BUILTIN` の並び (`next_genre` の結果を変える) の決まりは今のまま。

### 3.5 移すときの手間と危険

[事実] 動かすもの: ジャンルのファイル 30 個 (2.3 万行)・ジャンル専用のテスト 59 ファイル (0.9 万行)・共通の検査 (1 万行)・レポート (0.9 万行)。
共通のファイル (2.4 万行) は crate のフォルダを移すだけ (`git mv`)。

[推測] 手間と危険:

| 項目 | 見積り | 抑え方 |
|---|---|---|
| `pub(crate)` → `pub` | 共通の側 約 530 か所のうち、ジャンルが使う型・関数・項目 (1.2 の表。`GenreDef` と部品の型の項目、`Builder` の 12 メソッド、`Plan` の 10 項目、`sound` の約 30 関数、`melody` の型) で 150〜250 か所。検査の crate が呼ぶ内部 (`plan_for` など) は `internals` から再公開 | 機械的 (`sed`)。コンパイラが足りない所を全部教える |
| 逆向きの参照 (1.4 の 3 か所) を切る | `EURO_A/B/RIFF`・`EURO_SABI_VOL` を共通の側へ移す (ユーロビートの定数を共通に置く) か `GenreDef` の項目に。`ThemeDef::DEFAULT` の `SYNTHWAVE` を共通の側の中立の `Style` に | 値を変えずに置き場所だけ変える。ダイジェストで確かめる |
| `Genre` の enum と `BUILTIN` の表 | enum は共通の側に残し (1 ジャンル 1 行)、`BUILTIN` の表と `GENRES` は入口の crate (全ジャンルに依存) へ。共通の側が `BUILTIN` を引く所 (`Genre::def`・`builtin`・データのジャンルの借り) は、入口が起動時に登録簿を渡す形 (`OnceLock` に入れる) に | `BUILTIN` の並びと `seed_salt` は変えない (`next_genre` の結果と乱数が変わる) |
| ジャンルどうしの借り (1.4) | (a) では借りる側の crate が貸す側の crate に依存する (peak-time に 6 ジャンルがぶら下がる)。音量の倍率の定数は共通の側 (音色の表) に移すのが簡単 | breakbeat-hardcore → happy-hardcore のように大半を借りるものは、同じ crate に入れるか、依存のまま |
| 同じ seed で同じ譜面 | どの段も「置き場所と公開範囲だけ」を変え、乱数を引く順を変えない | 段ごとに `score_digest` (30 ジャンル × 33 曲) と `scripts/baseline.sh compare` (CLI の出力全部) が 1 バイトも変わらないこと |
| 他の担当とぶつかる | ジャンルのファイルを触っている枝は、移動の後に取り込むと git の名前の変更の追跡で多くは自動で付いてくる (`git mv` で中身を変えない段に限る)。`use super::…` を書き換える段は必ず衝突する | 下の 5 章の切れ目で、移動と `use` の書き換えを 1 コミットに集め、その前に作業中の枝を全部マージしてもらう |

[推測] 一気に移す切れ目は **1 回** 要る (ジャンルのファイルの `use super::…`・`crate::compose::…` の書き換えが全ジャンルのファイルに入るため)。
その前後の段 (共通の公開範囲を広げる、逆向きの参照を切る、検査の内部の再公開) は出力を変えない普通の変更として並行できる。

## 4. WASM にするときの形 (あとの段)

### 4.1 プラグインが外に出す関数

[推測] 今の音源・エフェクトの ABI (`ibgm_sdk::guest`: `ibgm_init` がマニフェストの文字列を返す、`ibgm_alloc` でホストが書く場所を取る、
結果は `(ptr << 32 | len)`) をそのまま使い、関数を 2 つ足す:

| 関数 | 中身 |
|---|---|
| `ibgm_init() -> u64` (既存) | マニフェストに `genre <id>` の行と、`label`・`aliases`・`group`・`bpm <lo> <hi>`・`seed_salt`・`blurb` (説明文)・`sdk <版>` |
| `ibgm_compose(kind, seed, mood, ip, in) -> u64` (新規) | 入力 (`Options` の残り: テンポの指定・曲名・避ける語・`After`) を `ip`/`in` のバイト列で受け、譜面を返す |

- マニフェストで足りる情報: DJ と曲選び (`next_genre`) が要るのは **id とテンポ域だけ** (1.3)。GUI は `label`・`group`・説明文。
  ハーフタイムなどは今も譜面 (キックの位置) から読んでいるので、ジャンルの情報として渡す必要は無い。
- **説明文 (`src/ui.rs` の `genre_blurb`、表示名で引く 30 項目) はプラグインのマニフェストに持たせる**。crate の段では `GenreDef::blurb` に移す
  (新ジャンルで src/ui.rs を触らなくなる。衝突の元が 1 つ減る)。
- 1 つの WASM に複数のジャンル (今の `Registry` が複数の種類を持つのと同じ)。

### 4.2 譜面の受け渡し

[事実] 譜面の YAML は 1 曲 約 40 KB (examples/gen_*.yaml の 14 曲の平均 40 KB、最大 59 KB)。`Score` は ibgm-core の `serde` の型。

[推測] **YAML の文字列で返す** のを推奨: 譜面の形式の版の互換を YAML 側の検査 (今のデータのプラグインと同じ検査) で済ませられ、
第三者のプラグインを信頼できない入力として扱う道 (`Score::from_yaml` の検査) をそのまま通る。40 KB の YAML の書き出し + 読み込みは
数 ms の見込みで、作曲 1 曲 (1.8) と同じ桁。バイナリ (bincode など) は速いが、形式の版の管理が別に要る。速さが問題になってから。

`ibgm-core` は wasmtime に依存しているので、プラグインの側が譜面の型を使うには **譜面の型 (score.rs と、その中の `SynthParams`・`DrumParams`・
`FxSpec` などの値の型) を wasmtime なしでビルドできる crate (例 `ibgm-score`) に分ける** か、ibgm-core の wasmtime を feature にする必要がある。

### 4.3 ホストの関数

- 乱数・時計: 要らない (`Rng` は seed から決まる。今もそう)。
- **描画**: `peaktime::level_rumble` (1.6) が作曲の中で描画している。案: (1) ホストの関数 `ibgm_measure_rms(score)` を与える
  (インポートを 1 つ足す。今の音源プラグインは「インポート無し」)、(2) ランブルの音量を表に焼き込む (出力が少し変わる)、
  (3) `finish` の後処理をホストの側 (譜面への後処理) に移す。**(2) を推奨** (プラグインを純粋な関数のままにできる。peak-time と hard-techno の
  曲が変わるのでダイジェストの書き直しと聴き比べが要る)。
- データのジャンルが組み込みのジャンルの部品を名前で借りる仕組み (1.7): 組み込みが WASM になると、ホストは部品を持たない。
  データのジャンルの読み込み (`data.rs`) を **std を含む 1 つのプラグイン** (「データのジャンルを作曲するプラグイン」) に入れ、YAML をそのプラグインに
  渡す形にする (データのジャンルの YAML はホストが読み、文字列で渡す)。

### 4.4 既存の仕組みの使い回し

| 仕組み | 使い回せるか |
|---|---|
| `ibgm-sdk` の `export_plugin!`・マニフェスト・`ibgm_alloc` | そのまま (種類に「ジャンル」を足す) |
| `cargo xtask wasm` (`plugins-src/builtin/<名前>` → `plugins/builtin/<名前>/<名前>.wasm` と `.src` のハッシュ) | そのまま (ジャンルの crate も `crate-type = ["cdylib", "rlib"]` にする。音源と同じく rlib でネイティブのテストも書ける) |
| 読み込み (`plugins::search_dirs`: `--plugin-dir` → `$cwd/plugins` → 実行ファイル横の `plugins`、`builtin/` は組み込み) | そのまま |
| 第三者の時間の上限 (epoch 約 1 秒)・メモリの上限 64 MiB | 作曲 1 曲は数 ms〜数十 ms なので収まる見込み。メモリは std の表と譜面で数 MB |
| インスタンス | 音源は 1 つごとに 1 インスタンス。作曲は 1 曲ごとに新しいインスタンス (状態を持ち越さない。決定性) |

### 4.5 WASM での作曲の速さ

[推測] 既存の WASM (wasmtime) はネイティブの 0.7〜2.4 倍 (DSP。plugins.md 4.1.26)。作曲は分岐・`BTreeMap`・`String` の確保が多く、
DSP より不利と見て **1.5〜3 倍** → 1 曲 40〜80 ms (混んだ時の値から)。選び直し 8 回でも 1 秒未満で、描画 (数秒〜十数秒) の裏で済む。
インスタンスの生成 (mmap) は 1 曲ごとで数十 µs〜1 ms (plugins.md 4.1.29 の音源の記録から)。起動時のコンパイルは 2.2 の通り遅延にする。
テストは 4.6 の通りネイティブで流すので、WASM の遅さはテストの時間に効かない。

### 4.6 テストを WASM 越しに流すか

[推測] **ネイティブの crate のまま流す** (今の音源プラグインと同じ。plugins-src の crate は rlib でもあり、ネイティブでテストできる)。
WASM 越しに流すのは「ネイティブと WASM で同じ譜面になる」の検査 1 本 (ダイジェストを WASM でも計算して比べる) だけにする。
注意: 作曲は `powf` 8・`log2` 4・`exp2` 4・`sin` 3・`log10` 3・`exp` 3・`ln` 1 か所で libm を使う。WASM の libm (Rust の移植) と macOS の libm は
最後の桁が違いうる (plugins.md 4.1.26 で音源について確かめた)。その値が抽選の境目や譜面に書く値に効くと、**ネイティブと WASM で譜面が違う**。
対策: 作曲の側 (SDK のプリミティブと std) で `libm` crate の関数を使う (ネイティブでも同じ実装にする)。これは出力を変えうるので、WASM 化の前の段で入れて
ダイジェストを確かめる (変わったらその段で書き直す)。Windows と macOS の差も同時に消える。

## 5. 段取りの推奨

[推測] どの段も **出力 (譜面) を変えない**。各段の終わりに `score_digest` (全ジャンル) が 1 バイトも変わらないこと、区切りで
`scripts/baseline.sh compare` (CLI の出力全部) が一致することを確かめる。例外は段 7 と段 9 (出力が変わることを明示して入れる)。

ユーザーの言う 3 つの段階との対応: **crate を分けるだけ = 段 0〜3**、**波及を止める = 段 4〜6** (ジャンルごとのダイジェスト・例外の宣言・
SDK のプリミティブと std の追記だけの決まり)、**WASM 化 = 段 7〜9**。

| 段 | 中身 | 大きさ | ほかの担当を止める切れ目 |
|---|---|---|---|
| 0 | **作曲だけの検査も `IBGM_GENRES` で絞れるようにする** (済み、5.1。前は描画だけ。3.2 の見積りで一番効く)。release の増分ビルドは効果を測ってから (3.1 で未了。sccache と併用できない) | 小 | 不要 |
| 1 | (済み、5.2) 逆向きの参照を切る (1.4 の 3 か所: ユーロビートの定数・`ThemeDef::DEFAULT` の `SYNTHWAVE`・`EURO_SABI_VOL`)。ジャンルどうしの借りの定数 (peak-time の音量の倍率ほか) を共通の音色の表へ。説明文 `genre_blurb` を `GenreDef::blurb` へ | 小 (100〜200 行の移動) | 不要 (触るジャンルのファイルが 10 個ほど。行単位の衝突は小さい) |
| 2 | (済み、5.2) 共通の検査が使う内部を `internals` に集める (`pub(crate)` のまま、検査は `internals::*` から引く形に書き換える) | 中 (検査のファイルの `use` の書き換え) | 不要 (検査のファイルだけ) |
| 3 | **切れ目**: crate を分ける。`crates/compose-std` (今の共通をそのまま `git mv`) / `crates/genres/<id>` × 30 (または 3.2 の推奨の形) / `crates/compose-tests` (全ジャンル共通の検査・ダイジェスト) / 入口 (`ibgm-compose` の名前を入口に残すと、player・アプリの `use` が変わらない)。`pub(crate)` → `pub`、ジャンルのファイルの `use super::…` の書き換え | 大 (ファイルの移動 約 150、`use` の書き換え 全ジャンル) | **要る**: 作業中の枝を全部マージしてから、1 日以内に一気に。移動と `use` の書き換えだけで、中身の変更を混ぜない |
| 4 | ジャンルごとのダイジェストと専用の検査をジャンルの crate へ (2.4.3) | 中 | 不要 (新しい置き場所に移るだけ。並列の担当は段 3 の後の形で作業) |
| 5 | 共通の検査のジャンルの例外を `Limits` の宣言へ (2.4.3。1 検査ずつ) | 中 (30 本前後) | 不要 |
| 6 | 共通の中からプリミティブ (2.1 の表、約 2,300 行) を SDK に下ろし、golden の検査 (2.3) を付ける。譜面の型を wasmtime なしの所 (SDK か `ibgm-score`) へ。std は「追記だけ」の決まり (2.2 の P4) を始める | 大 (compose.rs の分解) | 不要 (共通の処理を触る作業とは衝突する。ジャンルの作業とはしない) |
| 7 | WASM の下地: 譜面の型を wasmtime なしの crate に (`ibgm-score`)、作曲の libm を `libm` crate に揃える (**出力が変わりうる**)、`level_rumble` を表に焼き込む (**peak-time・hard-techno が変わる**) | 中 | 不要 |
| 8 | WASM の ABI (`genre` のマニフェストと `ibgm_compose`)、ホストの読み込み、1 ジャンル (変更の少ないもの) を WASM で動かし、ネイティブとダイジェストを比べる | 中 | 不要 |
| 9 | 全ジャンルを WASM に (組み込みの埋め込みはしない。`plugins/builtin/<id>/`)。データのジャンルの作曲を 1 つのプラグインに | 大 | 不要 (ジャンルの crate の中身は変わらない) |

**最初の 1 段**: 段 0 (作曲だけの検査の絞り込み) と段 1 (逆向きの参照を切る) を同じ担当で。どちらも小さく、出力が変わらず、
ほかの担当を止めない。段 3 の切れ目の日を統括が決める。

### 5.1 段 0 の結果 (2026-12-16)

[事実] 作曲だけの共通の検査 (tests の structure・melody・harmony・sound・mood・stereo・expression・lead_layers・space_fx・common の
`moods`) の全ジャンルの `for g in GENRES` を、描画と同じ `common::heavy_genres()` に通した。`IBGM_GENRES` が無いときは今までと同じ
(全ジャンル、検査の中身・基準は同じ、件数も同じ 176 本、ダイジェストは不変)。絞ったときの扱いは検査ごとに選んだ:

- ジャンルごとの判定だけの検査 (大半) は、対象のジャンルだけを回す
- ジャンルを合わせた数・割合の判定 (`last_drop_climbs` の 4〜8 割、`dim_and_sus_places` の 85% など 20 か所ほど) は、絞ったとき
  (`!all_heavy()`) は飛ばす (ジャンルごとの判定は流す)。描画の `gap_keeps_tail_and_fills` と同じ形
- ジャンルどうしを比べる検査: `bass_pattern_distribution` は絞ったジャンルどうし、`melody_parts_per_genre` は絞ったジャンルと基準の
  ジャンルだけで比べる。`inversions_smooth_the_bass` のジャンル間の量の並びは飛ばす。決まったジャンルを見る判定 (`sound_chains` の
  4 ジャンル・`step_lfo_usage` の 6 ジャンル・`harmony_variety_and_clashes` のユーロビートとチップチューン) は対象の外なら飛ばす
- 絞らずに全部流す: ダイジェスト `score_digest` (ほかのジャンルへの波及を見る)・`title_variety`・`bar_head_contour`・
  `tail_link_avoids_semitone_clash`・`follows_previous_song`・連続再生・`modulation_*` など (ジャンルをまたぐか、1 秒未満)
- ジャンル専用のテスト (`tests/genre/<名前>.rs`、71 本) は絞りに関係なく全部流れる (ジャンルのファイルは触っていない)。作業中は
  `--skip tests::genre::` で外し、自分のジャンルの分を名前で流す (docs/compose_parallel.md 14 章)

[事実] 実測 (`IBGM_TEST_JOBS=8 ... -- --test-threads=8 --skip tests::render`、ビルド済み、`finished in` の秒数):

| 何を | コンテナ (Linux 20 スレッド) | Mac (M4、別の担当が動いていて load 45〜78) |
|---|---:|---:|
| 絞らない (176 本) | 265 秒 | 395 秒 |
| `IBGM_GENRES=trap` (176 本) | 62 秒 | 146 秒 |
| `IBGM_GENRES=trap` + `--skip tests::genre::` (105 本) | **36 秒** | 134 秒 |
| `IBGM_GENRES=tech-house,deep-house` (176 本) | 77 秒 | 290 秒 |
| `IBGM_GENRES=tech-house,deep-house` + `--skip tests::genre::` (105 本) | **32 秒** | 177 秒 |

- コンテナでは見込みどおり、共通の検査は 1〜2 ジャンルで 30〜40 秒 (+ 自分のジャンルの専用のテスト)。Mac の数字は混んでいる時のもので、
  空いていれば同じ程度の見込み ([推測])
- 絞っても残る重い検査 (コンテナ、trap、1 本ごと): `title_variety` 20 秒・`score_digest` 17 秒・`bar_head_contour` 16 秒・
  `euro_sabi_vs_riff` 10 秒。これが下限を決める
- ジャンル専用のテストは全部で CPU 約 240 秒 (Mac、混んだ時)。重いのは `synthwave_sound`・`melodicdubstep_sound`・`hard_techno_*`・
  `*_source`。段 4 でジャンルの crate に移せば、絞り込みの外にあるこの分も自然に外れる
- release の増分ビルドは今回も測っていない (未了のまま)

### 5.2 段 1・2 の結果 (2026-12-17)

[事実] どれも出力を変えない (各コミットで `cargo test --release -p ibgm-compose -- score_digest` が bless なしで通り、
区切りで `scripts/baseline.sh compare` (CLI の譜面・描画の PCM・mix 530 ファイル) が段 1・2 の前と一致)。移動と `use` の書き換えだけ。

#### 数え直した逆向きの参照 (共通の処理 → 個別のジャンルのファイル、main 1071ffc)

`compose.rs`・`compose/*.rs`・`compose/sound/*.rs`・全ジャンル共通の検査 (`tests/*.rs`・`tests/render/*.rs`) から
`genre::<ジャンル>`・`<ジャンル>::` を grep した (コメントの中の言及は除く)。

| 場所 | 参照 | 扱い |
|---|---|---|
| compose.rs `compose_melody` の `Family::Euro` | `eurobeat::{EURO_A, EURO_B, EURO_RIFF}` | **切った**: 3 つの `Style` を melody.rs の末尾 (「ユーロビートの系統の素材」) へ移した。使うのは共通の Euro の分岐だけ (サビの `EURO_SABI` は eurobeat の `theme` なのでジャンルに残した) |
| melody.rs `ThemeDef::DEFAULT` | `synthwave::SYNTHWAVE` | **切った**: 置き場所の値を共通の `EURO_A` に。組み込み 30 ジャンルは全部 `style` を書き、データのジャンルは組み込みの `theme` を借りるので、この値は曲に出ない (ダイジェスト不変で確かめた) |
| sound/lead_layers.rs `EURO_CORES` | `eurobeat::EURO_SABI_VOL` | **切った**: 定数を lead_layers.rs へ移し、eurobeat.rs が `lead_layers::EURO_SABI_VOL` を読む |
| tests/sound.rs `new_presets_level_matched` | `{synthwave, nudisco, peaktime, deephouse, melodicdubstep}::*_GAIN` (13 個) | **切った**: 下の音量の倍率と一緒に sound.rs へ |
| genre.rs | `mod` 30 行・`BUILTIN` の表 (全ジャンルの `DEF`) | 残した: 登録簿そのもの。段 3 で `BUILTIN` を入口の crate に移す (3.5) |

逆向きでないと確かめたもの (仕分け):

- `lead_layers.rs` の `JCORE`・`SYNTHWAVE`・`DISCO`・`PSY`・`CHIP` などの表: 共通の側の表をジャンルのファイルが `lead_layers: Some(&lead_layers::JCORE)` で
  選ぶ (順向き)。名前がジャンルなだけで、ジャンルのファイルは参照していない。段 6 で std に置くか、ジャンル側に移すかを決める
- `GenreDef::variant`: 共通の型の項目。値 (`&'static GenreDef`) はジャンルのファイル (synthwave) が自分の別の定義を入れる (順向き)
- `euro-kime` (compose.rs の計画のキメ): `Family::Euro` の分岐 (1.5 の系統の分岐の 1 つ)。ジャンルのファイルは参照していない
- `ThemeDef::flourish`: 共通の項目と共通の関数 `flourish`。ジャンルは値を書くだけ
- `rng_name` の `Genre::X` (8 ジャンル): enum の名前で、ジャンルのファイルは参照していない
- tests/common.rs の `KICK_BASS`・`RIFF_LEAD`・`ANTI_END` (と共通の検査の `Genre::X` 177 か所): ジャンルの例外の一覧で、`Genre` の enum だけを使う。
  ファイルの参照ではないので段 3 は妨げない。段 5 (`Limits` の宣言) で消す
- コメントの中の言及 (compose.rs の `melodicdubstep::half_time`・`synthwave::verse_beat`、backing.rs・rhythm.rs の `deephouse::safe_ninths` など 6 か所): コードではない

#### ジャンルどうしの借り (段 1 で切ったもの・残したもの)

**切った**: 音色の音量の倍率 13 個を sound.rs の `PSY_ROLL_GAIN` の隣 (共通の音色の表) へ移した。
`SAW_BASS_GAIN`・`POLY_PAD_GAIN`・`SQUARE_LEAD_GAIN`・`POLY_STAB_GAIN` (synthwave)・`STRING_PAD_GAIN`・`CHORD_STAB_GAIN` (deep-house)・
`SYNTH_STAB_GAIN` (nu-disco)・`BELL_KEYS_GAIN`・`AIR_PAD_GAIN` (melodic-dubstep)・`PULSE_DRONE_GAIN`・`FM_PLUCK_GAIN`・`PSY_ACID_GAIN`・`PERC_STAB_GAIN` (peak-time)。
これで acid-techno・detroit-techno・hard-techno・minimal-techno・tech-house → peak-time、detroit-techno → deep-house、french-house → nu-disco の
定数の借りが無くなった。どれも「その音色のソロの RMS を揃える倍率」で、音色 (プリセット) の性質なので共通の表に置くのが自然と判断した
(psytrance の `PAD_DARK_GAIN` などは psytrance とその専用の検査しか使わないので残した)。

**残した** (関数・型の表。std に上げるか写すかは 6 章の Q3 の答え待ち):

| 借りる側 | 貸す側 | 借りるもの | 計画を書いた後の変化 |
|---|---|---|---|
| breakbeat-hardcore | happy-hardcore | 定義の大半 (`use super::happy_hardcore as hh`) | |
| trap | future-bass | `HAT_BASES`・`HAT_ROLLS`・`half_time`・`hat_rolls` | `HAT_ROLLS` が増えた |
| gabber | rawstyle | `PITCH_PATTERNS`・`climax_layer`・`hardclip` | |
| uk-hardcore | rawstyle | `hardclip` | |
| french-house・future-bass・nu-disco | deep-house | `safe_ninths` | |
| deep-house | detroit-techno | `bare_drops` | **新しい** |
| electro-house・future-house・prog-house・psytrance | hard-techno | `clear_notes` (区間のノートを消す 10 行ほどの道具) | **新しい** (4 ジャンル) |
| hard-techno | peak-time | `level_rumble` (作曲の中の描画、1.6) | |
| minimal-techno | detroit-techno | `RIDES` (ライドの型の表) | |

[推測] `clear_notes` は普遍的な譜面の操作なので SDK のプリミティブ (2.1) の候補。`RIDES`・`HAT_*`・`PITCH_PATTERNS` は定数の表だが、
借りる側が関数 (`half_time` など) も借りていて、表だけ移しても依存は切れないので一緒に扱う。

ジャンル専用の検査どうしの借り (段 4 で検査をジャンルの crate に移すときに切る): `tests/genre/` の
`tech_house::{loop_len, src_metrics, Src, groove}`・`minimal_techno::{loop_len, src_mean}`・`happy_hardcore::Source`・`psytrance::{param_peak, param_vals}`・
`electro_house::drop_heads`、`tests/render/genre/` の `jcore::low_overlap`・`uplifting::loudness`。計測の道具なので検査の crate (共通) に上げるのが簡単。

#### 説明文

`src/ui.rs` の `genre_blurb` の 30 項目を `GenreDef::blurb` (公開の項目、空は説明なし) に移し、GUI は登録簿から表示名で引く。
新ジャンルで src/ui.rs を触らなくてよくなった (3.4 の衝突の元が 1 つ減る)。足し忘れの検査 `every_builtin_genre_has_blurb` はそのまま。

#### 段 2: 共通の検査の内部

compose.rs に `#[cfg(test)]` のモジュールを 2 つ置いた:

- `public`: 公開の面 (lib.rs が出す `pub` の 60 項目) の写し。crate の中では `crate::*` や `crate::compose::*` から `pub(crate)` も
  非公開の部品も見えてしまい、検査が内部を使っても気付けないので、公開の項目だけを並べた (段 3 で `ibgm_compose::*` に置き換えて消す)
- `internals`: 検査が使う非公開の部品。項目 13 個 (`plan_for`・`mixed_seed`・`compose_melody`・`climb_last_drop`・`Harm`・`Rng`・`Sec`・`Family`・
  `Part` とその値・`BAR`・`S16`・`beat_of`・`HOLD_EDGE`) とモジュール 12 個 (`backing`・`ending`・`fingerprint`・`form`・`grid`・`harmony`・`melody`・
  `rhythm`・`sound`・`stats`・`title`・`transition`)。非公開の関数を含むので `pub(super)`

全ジャンル共通の検査 18 本 (`tests/*.rs` 15 本・`tests/render/{sound,stereo,structure}.rs`) は `use crate::compose::*` をやめ、
`public::*`・`internals::*`・`crate::score::…` (譜面の型。以前は compose.rs の非公開の `use` 経由で見えていた)・`std::collections::BTreeMap` から引く。
`crate::compose::<モジュール>::…` の道は `crate::compose::internals::<モジュール>::…` に書き換えた。6 本 (backing・digest・lead_layers・reroll・space_fx・
render/stereo) は内部を使っていない。

#### 段 3 の前に残る作業

- 6 章の Q3 (残したジャンルどうしの借り、上の表) と Q4 (切れ目の日) の答え
- `internals` のモジュール 12 個は丸ごとなので、段 3 で std の crate に移すと、検査が呼ぶ `pub(crate)` のメソッド・項目 (`Plan` の項目、`Harm::new`、
  `Builder` のメソッドなど) を `pub` にする必要がある (今の `pub(super)`/`pub(crate)` のままでは crate の外から見えない。コンパイラが全部教える)
- ジャンル専用の検査 (`tests/genre/*.rs`・`tests/render/genre/*.rs`) と計測のレポート (`tests/reports/`) はまだ `use crate::compose::*` で内部を
  自由に使っている。段 2 の範囲外 (段 4 でジャンルの crate に移すときと、レポートの crate を作るときに整える)
- 共通の中の系統の分岐 (`Family::Euro`・`Chip`、1.5) は std に残る。ユーロビートの素材 (`EURO_RIFF` など) も今は std の側
- `level_rumble` (作曲の中の描画) は peak-time と hard-techno の 2 ジャンルが使う。段 3 では peak-time の crate (または std) が ibgm-core の描画に依存する

### 5.3 段 3 の結果 (2026-12-17)

[事実] 6 章の決定 (Q1 ジャンルごとに 1 crate・Q2 追記だけの std・Q3 借りは std に上げる) と 7 章の仮の決定で分けた。どれも出力を変えない
(`score_digest` が bless なしで通り、`scripts/baseline.sh compare` (CLI の譜面・描画の PCM・mix 530 ファイル) が分ける前の main e0a094c と一致)。
移動 (`git mv`) と `use`・公開範囲の書き換えだけで、中身は変えていない (例外は下の「妥協」)。

#### できた crate と依存

| crate | 場所 | 中身 | 依存 |
|---|---|---|---|
| `ibgm-compose` (入口、名前は同じ) | crates/compose | 公開の面の再エクスポート (`pub use ibgm_compose_std::*`)・組み込みのジャンルの表 `BUILTIN`・`GENRES`。作曲の検査 (`src/compose/tests/`、動かしていない) | std・ジャンル 30 |
| `ibgm-compose-std` | crates/compose-std | 今までの共通の処理をそのまま (`compose.rs`・`compose/*.rs`・`sound/`)。登録簿の型 (`Genre` の enum・`GenreDef`・`Hooks`)・データのジャンル (`genre/data.rs`)・ジャンルどうしで共有する部品 `compose/parts/` | ibgm-core・ibgm-sdk・serde |
| `genre-<id>` × 30 | crates/genres/<id> | ジャンルのファイル (`src/<名前>.rs`、名前は分ける前のまま) と、分ける前の道を通す `src/lib.rs` (12 行) | std・ibgm-core (j-core は ibgm-sdk、`hardclip` を自前で持つ 4 つは serde-saphyr) |

```
infinity-bgm (アプリ) ─┐
ibgm-player ───────────┼─> ibgm-compose ──┬─> genre-trap ──┐
                       │   (入口・検査)   ├─> genre-...  ──┼─> ibgm-compose-std ─> ibgm-core
                       │                  └───────────────(30)┘
```

- **ジャンルの crate どうしの依存は無い** (Cargo.toml で確かめられる)。ジャンルのファイルだけを変えると、そのジャンルの crate と入口 (とその検査)
  だけが作り直される。ほかのジャンルの crate が作り直されないことが、ほかのジャンルに波及していないことの証拠になる (2.4.4)
- **登録簿の向き**: 共通の処理 (`Genre::def`・`genres`・`find_genre`・`builtin`・データのジャンルの借り) は組み込みのジャンルの表を引くが、
  std はジャンルの crate に依存できない。表は入口の crate に置き、std は `unsafe extern "Rust" { safe fn ibgm_builtin_genres() }` で宣言し、
  入口が `#[unsafe(no_mangle)]` で定義する (リンクのときに繋ぐ。getrandom の独自の乱数源と同じ形)。Mac (ld64) と Linux のコンテナ (rust 1.100 の
  既定の lld) で動くことを確かめた。**Windows (MSVC の link.exe) では確かめていない** (link.exe は後ろの参照も解決するはずだが、Windows 機の
  ビルドで確かめること)。std だけの単体の検査 (`cargo test -p ibgm-compose-std`) では空の表を `#[cfg(test)]` で定義する
- **ジャンルのファイルの道は分ける前のまま**: `super::…` (登録簿の部品。std の `genre.rs` の `pub use` を glob で)・`crate::compose::…` (std の
  `compose` モジュール)・`crate::score` など (ibgm-core) を、各ジャンルの `src/lib.rs` が通す。ジャンルのファイルの差分は公開範囲 (`pub(super)`/
  `pub(crate)` → `pub`) と借りの道の書き換えだけ (git の名前の変更の追跡が効く。作業中の枝を後から取り込みやすい)
- `fx!` のマクロは `#[macro_export]` にして `compose::sound::fx` から再公開した (中身の `crate::fx` は呼ぶ側の crate の道のまま。clippy の
  `crate_in_macro_def` を許した)

#### std に上げた借り (Q3)

`compose/parts/<貸していたジャンル>.rs` に、値も乱数の引き方も変えずに移した (コミット 54c1a89。ダイジェスト不変):

| モジュール | 移したもの | 使うジャンル |
|---|---|---|
| `parts::deephouse` | `safe_ninths` (と中の `ninth_ok`) | deep-house・french-house・future-bass・nu-disco |
| `parts::detroit_techno` | `RIDES`・`bare_drops` | detroit-techno・minimal-techno (`RIDES`)・deep-house (`bare_drops`) |
| `parts::future_bass` | `HAT_BASES`・`HAT_ROLLS`・`half_time`・`hat_rolls`・`hat_rolls_from`・`four_floor_part`・`four_floor` | future-bass・trap |
| `parts::hard_techno` | `clear_notes` | hard-techno・electro-house・future-house・prog-house・psytrance |
| `parts::peaktime` | `level_rumble`・`RUMBLE_RMS` (作曲の中の描画、1.6) | peak-time・hard-techno |
| `parts::rawstyle` | `PITCH_PATTERNS`・`climax_layer`・`hardclip` | rawstyle・gabber・uk-hardcore (`hardclip`) |
| `parts::happy_hardcore` | 定義の土台 `BASE` (happy-hardcore の `DEF` から名前・テンポ・調・音量・`rework` を除いたもの)・ピアノのリフ・ブレイクビーツの層・レイヴのスタブ・トラック・主旋律の型ほか (元のファイルの大半。git mv) | happy-hardcore (`DEF` = 名前などと `rework` + `..BASE`)・breakbeat-hardcore (`..hh::DEF` → `..hh::BASE`) |

happy-hardcore の `DEF` を `BASE` と名前などに分けたのは、breakbeat-hardcore が `..hh::DEF` で借りていた項目 (系統・構成・和声・音色・バッキング
など全部) を std に置き、happy-hardcore だけのもの (名前・説明・テンポ・調・音量・`rework`) をジャンルの crate に残すため。どちらのジャンルの
`GenreDef` も項目の値は前と同じ (ダイジェストで確かめた)。

#### 公開範囲を広げた数

- std: `pub(crate)` → `pub` 549 か所、`pub(super)` → `pub` 86 か所 (機械的に全部)、非公開 → `pub` 91 か所 (ジャンルと検査が使う分だけ、
  コンパイラが示したもの: `compose.rs` の `Builder` のメソッド・`Plan`・`Sec` の欄・`Rng` の中身・`plan_for` など 88、`genre.rs` の `use` 3)。
  `compose` モジュールは `#[doc(hidden)] pub`、外向きの面は `compose::public` の 60 項目の一覧 (前は `#[cfg(test)]` の写し) を std の根と入口が出す
- ジャンル: `pub(crate)` → `pub` 107 か所、`pub(super)` → `pub` 31 か所 (機械的に全部。`DEF` を入口が引き、ジャンル専用の検査が部品を引くため)
- `#[cfg(test)]` だけで作っていた検査用の部品 (`stats::expand_hits`・`signature`・`peak_tones`・`chains::labels`・`force`・`form::curve_shape` など 12 個)
  は、検査が別の crate (入口) になったので常に作る (`pub`。使わなければ最適化で消える)。`internals` も `#[doc(hidden)] pub mod`

#### 検査の置き場所 (3.3 からの変更) と判断

- **作曲の検査は入口の crate `ibgm-compose` のテストのまま** (`crates/compose/src/compose/tests/` を動かしていない)。入口の `src/lib.rs` の
  `#[cfg(test)] mod compose` が分ける前の道 (`crate::compose::…`・`crate::compose::genre::<名前>`・`public`・`internals`) を std とジャンルの crate に繋ぐ。
  3.3 の推奨 (ジャンル専用の検査をジャンルの crate へ・共通の検査を `ibgm-compose-tests` へ) は採らなかった。理由:
  1. ジャンル専用の検査は `generate` を通して曲を作る → 登録簿 (入口の crate) が要る。ジャンルの crate のテストから入口に依存すると循環する
     (dev-dependency の循環は crate が 2 重にコンパイルされて型が合わない)
  2. ジャンル専用の検査 59 本のうち多くが共通の検査の補助 (`tests/common.rs` の曲の生成・描画・`heavy_genres`、`tests/sound.rs` の `kick_feats`・
     `phrase`、ほかのジャンルの検査の補助 `tech_house::src_metrics` など) を使う。分けるには補助を別の crate に切り出す必要があり、今回の範囲を超える
  3. 入口の crate のテストにすると、**テストのコマンドとテストの名前・ダイジェストの場所が 1 つも変わらない** (rules.md・compose_parallel.md の
     コマンドがそのまま使える)。入口の crate の本体は小さい (表と再エクスポート) ので、別の検査の crate を作るのとビルドの量は同じ
- 共通の処理だけの単体の検査 (grid・harmony・acid の 3 本) は std に残した (`cargo test -p ibgm-compose-std`)。登録簿の検査 (genre.rs の 4 本) と
  データのジャンルの検査 (data.rs の 4 本) は組み込みのジャンルの表を引くので、入口の検査 (`tests/registry.rs`・`tests/data_genre.rs`) へ移した
- **計測のレポートは別の crate にせず、入口の crate の feature `reports`** にした (7 章の仮の決定からの変更)。レポートは検査の補助
  (`super::super::<領域>::*`) を広く使い、別の crate にすると補助をライブラリとして出す必要がある。毎回のビルドに入れないという目的は feature で
  満たせる: `-p ibgm-compose` では入らず (作り直し 4.7 秒の差)、ルートで `-p` なしに流すとルートの dev-dependencies が有効にする (今までの
  `cargo test --release -- --ignored <名前> --nocapture` がそのまま動く)。feature なしではレポートだけが使う補助が dead_code になるので、
  検査のモジュールで許した

#### テストのコマンド

**変わらない**。`cargo test --release -p ibgm-compose …` (`tests::render`・`tests::genre::<名前>`・`--skip …`・`IBGM_GENRES`・`IBGM_BLESS=1 … score_digest`)、
`scripts/heavy.sh`・`scripts/sandbox.sh` の使い方も同じ。足したのは:

- 共通の処理だけの単体の検査 3 本: `cargo test --release -p ibgm-compose-std` (作曲の全部を流すときは `-p ibgm-compose -p ibgm-compose-std`。
  ルートの `cargo test --release` は全部を含む)
- 計測のレポートを `-p ibgm-compose` で流すときは `--features reports`
- `scripts/verify/verify_split.sh` は `ibgm-compose-std` をコンテナの側に足した

#### 実測 (Apple M4、load 12〜18、分ける前の main e0a094c の作業場所と交互に。sccache が効かないよう毎回違う注釈を足した)

| 何を | 前 | 後 |
|---|---:|---:|
| ジャンル (trap) のファイルを 1 行変えた後の `cargo test --release -p ibgm-compose --no-run` | 36.8・38.6 秒 | **12.5・13.8 秒** (作り直すのは genre-trap と入口の本体・検査) |
| 同じく、`--features reports` 付き | | 16.7 秒 |
| 共通の処理 (melody.rs) を 1 行変えた後 | 37.5 秒 | 31.6 秒 (std の後に 30 ジャンルを並列) |
| そのジャンルの専用の検査 `tests::genre::trap` | 0.15 秒 | 0.16 秒 |
| 共通の検査をそのジャンルに絞る `IBGM_GENRES=trap … --skip tests::render --skip tests::genre::` (heavy.sh、8 並列) | 23.3 秒 | 22.9 秒 |
| 1 ジャンルを触った担当の待ち (作り直し + 上の 2 つ) | 約 61 秒 | **約 36 秒** |

- 速くなったのはビルドだけ (3 分の 1)。検査の実行は同じ (中身を変えていない)。絞った共通の検査の 23 秒は、絞っても全ジャンルを回す
  `title_variety`・`score_digest`・`bar_head_contour` などが占める (5.1)。段 4 でダイジェストをジャンルの crate に移すと縮む
- 全体のテスト件数: 分ける前の `ibgm-compose` 332 本 = 後の `ibgm-compose` 249 本 (レポート 80 本は feature の側) + `ibgm-compose-std` 3 本

#### 残した逆向きの参照・妥協

- **リンクのときの名前で繋ぐ登録簿** (上)。Windows 機での確認が要る。だめなら、入口が起動時に表を渡す形 (`OnceLock`) に変える
  (player・アプリの入口で 1 回呼ぶ必要がある)
- **書き換えた 2 か所** (同じ値になることを確かめた): `genre/data.rs` の部品の名前の集め方 `crate::GENRES.iter().filter_map(|g| builtin(g.name()))` →
  `builtin_defs()` (同じ表を同じ順に回す)、登録簿の初期値 `BUILTIN.into()` → `builtin_defs().to_vec()`。hard-techno の `super::super::riser` →
  `crate::compose::riser` (道だけ)
- **データのジャンルの試し作曲のパニック表示**: `trial` の `#[cfg(not(test))]` (テストでは他のテストのパニックの表示を消さない) は、std が検査から見て
  別の crate になったので、検査の中でも表示を止めるようになった (止めるのは試し作曲の数 ms だけ。検査の結果は変わらない)
- 共通の処理の中の系統の分岐 (`Family::Euro`・`Chip`) とユーロビートの素材 (`EURO_A` など)・`lead_layers` のジャンル名の表は std のまま (5.2 の通り)
- `parts::peaktime::level_rumble` (作曲の中の描画) は std に入ったので、std が ibgm-core の描画に依存したまま (段 7 で表に焼き込む)
- ジャンル専用の検査どうしの借り (`tech_house::src_metrics` など、5.2) は検査が 1 つの crate のままなので残っている
- 計測のレポートは feature (上)。docs の 68 か所の `--ignored` の書き方は、ルートで流す形なのでそのまま
- `pub(crate)`/`pub(super)` は std とジャンルで全部 `pub` にした (必要な分だけに絞らなかった)。`compose` が `#[doc(hidden)]` で、外向きの面は
  `public` の一覧なので、player・アプリから見える面は変わらない

#### 次の段で要ること

- 段 4: ジャンルごとのダイジェストと専用の検査をジャンルの crate へ。上の理由 1・2 を解く必要がある: (a) 曲の生成に要る登録簿を、ジャンルの crate の
  テストからも引ける形 (例: テストだけ自分の `DEF` を 1 つ登録する) にする、(b) 検査の補助 (`common.rs` など) を検査用のライブラリ crate に切り出す
- 段 5: 共通の検査の `Genre::X` の例外を `Limits` の宣言へ (変わらず)
- 段 6: SDK に下ろすとき、ジャンルのファイルの `crate::compose::…` の道を書き換える (今は分ける前の道を lib.rs で通しているだけ)
- 新ジャンルの手順は docs/compose_parallel.md 14.2

## 6. ユーザーに決めてもらう点 (選択式)

**決定 (2026-12-17、ユーザー)**: Q1 = 1 (ジャンルごとに 1 crate)、Q2 = 1 (追記だけの共有 std)、Q3 = 1 (共有に上げ、ジャンルどうしの直接の借りは禁止)、Q4 = 回答 7 通目の合わせ込みの 3 名が main に入った直後に、全担当を止めて一気に行う。

**Q1. crate の単位**
1. ジャンルごとに 1 crate (推奨) — ジャンルを 1 つ変えたときの再ビルドが最小で、波及しないことが cargo の依存で目に見える
2. 系統ごと (6 crate) — crate の数は少ないが、同じ系統の 2 人が同じ crate で衝突する
3. ジャンルを 1 つの crate にまとめる — 移すのは楽だが、速さの効果が小さい

**Q2. 方針 (旋律・構成・変わり目・音色の選び方) の持ち方**
1. 追記だけの共有ライブラリ std + ジャンルが選ぶ (推奨) — 重複なしで、既存のジャンルの出力を変えない。違反はダイジェストが落とす
2. 各ジャンルが方針の写しを持つ — 完全に独立するが、共通の直しが 30 回になる (最大 56 万行)
3. 系統ごとの共有 crate — 系統の中 (ダンス系は 28 ジャンル) には波及が残る

**Q3. ジャンルどうしの部品の借り (deep-house の `safe_ninths`・future-bass のハット・rawstyle の部品・happy-hardcore の大半・hard-techno の `clear_notes`・detroit-techno の `bare_drops`・`RIDES`、5.2 の表。peak-time などの音量の倍率は段 1 で共通の音色の表に移した)**
1. 共有の部品は std / 系統の共有 crate に上げ、ジャンルどうしの直接の借りは禁止 (推奨) — 貸す側の変更が借り手を黙って変えなくなる
2. 借りる側が写しを持つ — 完全に独立するが、同じ直しを 2 回する
3. 今のまま (ジャンルの crate どうしの依存として残す) — 手間は無いが、波及が残る

**Q4. crate を分ける切れ目 (段 3) の時期**
1. 今進めている新ジャンルの枝が落ち着いた次の区切りで、1 日止めて一気に (推奨) — 段 0〜2 は並行で先に入れられる
2. 今すぐ (作業中の枝はあとで新しい形に移してもらう) — 早く効くが、作業中の枝の `use` の書き換えが要る
3. WASM 化の直前まで待つ — 止める回数は 1 回で済むが、テストの速さの効果が遅れる

## 7. 仮に決めた点

- 線の引き方は SDK (プリミティブ、意味を固定) + std (方針、追記だけ) + ジャンル (2.2 の P4)。SDK に下ろすのは crate を分けた後 (段 6)。
- 入口の crate は今の名前 `ibgm-compose` のまま (player・アプリの `use` を変えない)。今の共通は新しい名前 (例 `ibgm-compose-std`) に。
- `Genre` の enum は残す (1 ジャンル 1 行)。`seed_salt` は統括が割り当て、`BUILTIN` の並びは変えない (今の決まりのまま)。
- 全ジャンル共通の検査が使う内部は `#[doc(hidden)] pub mod internals` から出す。
- 計測のレポート (`reports/`) は別の crate にし、毎回のビルドに入れない。
- WASM の受け渡しは YAML の文字列。説明文・系統・テンポ域はマニフェスト。1 つの WASM に複数のジャンルを入れてよい。
- `peaktime::level_rumble` (作曲の中の描画) は WASM 化の前に表に焼き込む (peak-time・hard-techno の曲が変わる。段 7 で明示して入れる)。
- テストはネイティブの crate のまま流し、WASM 越しはネイティブとのダイジェストの一致の 1 本だけ。
- 作曲の libm は `libm` crate に揃える (段 7。出力が変わったらその段で書き直す)。

## 8. 確かめていないこと

- release の増分ビルドの効果 (sccache と併用できず失敗。sccache を外して測る)。作曲だけの検査のうち、どの検査が時間を食っているかの内訳 (1 本ずつは測っていない)。
- 計測は load average 25〜86 の混んだ時の 1 回ずつ。
- crate を分けた後のビルドの時間は見積り (3.2)。実際に分けて測っていない。リンクの時間 (wasmtime を含む実行ファイルを crate の数だけリンク) は特に不確か。
- 30 ジャンルの WASM の大きさ・起動時のコンパイルの時間 (2.2)、WASM での作曲の速さ (4.5) は、音源の WASM の実測からの推定。
- 作曲の libm の呼び出しが、ネイティブと WASM で譜面を変えるかどうか (4.6)。
- `ibgm-core` から譜面の型を wasmtime なしで切り出せるか (score.rs が `synth`・`fx` の値の型と `ibgm_sdk` に依存している。範囲は読んでいない)。
- データのジャンルを 1 つのプラグインで作曲する形 (4.3) が、今の「組み込みの部品を名前で借りる」を全部満たせるか。
- 共通の検査 169 か所のジャンルの名前のうち、性質の宣言 (`Limits`) に置き換えられる割合。
