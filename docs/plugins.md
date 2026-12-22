# プラグイン化の調査と計画 (音源・エフェクト・DJ・作曲手法)

> ジャンルの名前の付け直し (2026-12-14): edm → `bigroom` (Big Room)、house → `pianohouse` (Piano House)、techno → `peaktime` (Peak Time Techno)、trance → `uplifting` (Uplifting Trance)、dubstep → `melodicdubstep` (Melodic Dubstep)、hardstyle → `euphoric` (Euphoric Hardstyle)。旧名の別名は無い。日付つきの調査・記録の本文は書いた時点の旧名のまま (テスト名・ファイル名・コマンド例は新しい名前に直した)。

要望 (ユーザー): 「そろそろ plugin システムを考えても良さそう。以下を plugin システムにできると良いのだけれども、一気には大変だから、
まずは crate 化を 1 つずつやる方が良いかな。 — 音源 / エフェクト / DJ (繋ぎ方) / 作曲手法」。
あわせて、今後ジャンルを 3 つ (progressive house、J-core / FM ゲーム音楽、hardstyle) 足したい。ジャンルを足すたびに触る場所が多いのが今の痛み。

ユーザーの回答 (2026-12-13、決定事項):

1. **プラグインを書くのは、将来的には第三者にも**。第 1 段階は組み込み式 (クレート + 登録簿) でよいが、境界は
   「第三者が本体のソースを触らずに書ける形」を前提にする (公開 API を小さく安定させる、型と trait だけの SDK クレートを分ける、
   版の付け方、第三者のコードの決定性と安全性)。
2. **作曲手法の単位はジャンル丸ごと 1 つ**。ただし部品ごとのプラグインもあった方がよいので、**作曲そのもの (ジャンル) と部品の 2 階層**にする。

ユーザーの決定 (2026-12-13、この文書の 6 章の問いへの回答):

3. **順番は本文の順** (基準作り → `Genre` を開く → エフェクト → 音源 → 作曲 → 新ジャンル 3 つ → DJ)。
4. **progressive house はプラグイン化のあと** (段 4f の後、データのジャンルの最初の実例)。
5. **DJ は最後** (段 6)。
6. **実行時の読み込みは、データ (プリセット・キット・ジャンル定義・トランジション) は第 1 段階から**。WASM は後回し。
7. **オシレータも本体に残さず、コードで書くもの (trait) に含める**。呼び出しの単位と制御レートの扱いは 3.2.1 (音源の段の最初に計測して決める)。

ユーザーの決定 (2026-12-13、段 2 の前):

8. **組み込みのエフェクト 17 種も trait に移す** (段 2b)。段 2a の trait は 17 種が無理なく載る形にする。
9. 譜面のエフェクトの書き間違いのエラー文言は変わってよい (項目名と場所が分かる文言は保つ)。
10. 実行時に読むデータの置き場所は保存先の `plugins/` (読むのは音源の段から)。
11. 最初のプラグインは `hardclip`。第三者が書くのと同じ形の独立クレート `crates/plugins/fx-hardclip` に置く (4.1.35 で `plugins-src/builtin/hardclip` に移した)。
12. 実行時の読み込みは データ → WASM (dylib は採らない)。エフェクトの trait もオシレータと同じく、ブロック単位 (長さ可変 ≤ 256) にする。

ユーザーの決定 (2026-12-13、段 3 の区切り C):

13. **最終的には、コードに残った組み込みの音源とエフェクトも WASM に移したい**。残っている作業の見積もりは 4.6 (実装はまだしない)。

ユーザーの決定 (2026-12-14、WASM 段 1):

14. **組み込みの音源・エフェクトの WASM への移行を優先する**。最終形は組み込みも第三者も同じ WASM の入口。置き場所は `<保存先>/plugins/{作者名}/{プラグイン名}/`。
    プラグインにはファイルの読み書きをさせない (WASI を渡さない)。
15. **ネイティブとのビット一致は求めない** (破壊的変更をしてよい時期)。ネイティブ版と WASM 版を二重に持ち続けない。差の大きさは測る。
    決定性 (同じ seed で同じ譜面、同じ譜面・同じ環境で同じ PCM) は保つ。段 1 の記録は 4.1.26、続きの案は 4.1.27。

ユーザーの決定 (2026-12-14、プラグインの探索先。記録は 4.1.32。10・14 の「保存先の `plugins/`」を置き換える):

16. **組み込みの `.wasm` も本体に埋め込まず、`plugins/` から実行時に読む** (組み込みも第三者も同じ手順)。
17. **探索先は順に `--plugin-dir` で足した場所 (複数可、書いた順) → `$cwd/plugins/` → 実行ファイルと同じ階層の `plugins/`**。
    保存先 (`--save-dir`) の下の `plugins/` は探さない (`--save-dir` は譜面と状態の保存先だけ)。
18. **同じ名前が複数見つかったときの動作は未定義** (実装は先に見つけたものを使う)。
19. 機械語への変換結果のキャッシュは入れない (起動時間を測って報告するだけ)。
20. 譜面の互換性は気にしなくてよい (まだ公開していない)。

この文書は調査と計画として書いた。数えた値・行番号は 2026-12-13 の main (1868bbd) の時点。
段 0・1・2 (2a・2b) は実装済み (2026-12-13。実施の記録は 4.1.1〜4.1.6)。段 3 (オシレータと音源の trait、データのプリセット・キット、音源プラグイン `fm4`) は実装済み (4.1.7〜4.1.11)。段 4a は実装済み、4b は 4f へ繰り延べ (4.1.12)。4c は実装済み (4.1.13〜4.1.15。`drums`・`leads`・`instruments`・`choose` は 4d・4e へ)。4d は実装済み (4.1.16・4.1.17)。4e は実装済み (4.1.18・4.1.19)。4f の計画は 4.1.20、実施は 4.1.21〜。段 6 は 4.1.23〜4.1.25。WASM 段 1 (ランタイム・ABI・読み込み・4 種の置き換え) は 4.1.26、続きの案は 4.1.27、段 2 は 4.1.28、段 3 (エフェクト全部と DJ) は 4.1.29、段 4 (シンセ・ドラム) は 4.1.30。プラグインの探索先と、組み込みを実行時に読む形は 4.1.32。
「テスト以外」は、ファイル末尾の `#[cfg(test)] mod tests` と `compose/tests/` を除いた行。
行番号はその時点のもので、関数を示すときは関数の中の最初の参照の行。

---

## 0. まとめ

- **第 1 段階はコンパイル時に組み込む「SDK クレート + 名前で引く登録簿」**。統括の仮の方針どおり。dylib は採らない (5 章)。
- **境界は 3 種類に分ける** (領域ごとの詳細は 3 章):
  - データで書けるものはデータにする: プリセット (107 種)、ドラムキット (12 種)、トランジションの大半、ジャンルの表の大半。
    第三者にいちばん安全に開ける面で、実行時の読み込みもそのまま効く。
  - コードが要るものは、ブロック単位の trait にする: エフェクト、新しい音源の方式 (FM 4 オペレータなど)、
    **オシレータの波形 (決定 7。ボイスごとのブロック呼び出しにする。3.2.1)**、作曲の部品の一部。
  - 組み込みのエフェクト 17 種も trait に移した (決定 8、段 2b)。組み込みと第三者のエフェクトは同じ登録簿・同じ実行時の道を通る (4.1.6)。
- **作曲は「枠 (本体)」「ジャンル (上の層)」「部品 (下の層)」の 3 つに分ける** (3.4 節)。今のコードの関数を層に割り当てた対応表は 3.4.4。
- **順番** (4 章、決定 3): 基準作り → `Genre` を開く → エフェクト → 音源 (データ化 → 音源・オシレータの trait) → 作曲 (5 段) → 新ジャンル 3 つ → DJ。
  - 新ジャンルは、それぞれ検証したい層ができた段の直後に足す:
    - progressive house: データだけのジャンルを検証する。
    - hardstyle: エフェクトと音源のプラグインを検証する。
    - J-core / FM: 音源の trait を検証する。
- **統括の仮の方針と違う結論になった点** (詳細は 4.4):
  1. 作曲より前に、`ibgm-core` の `Genre` enum を開く段が要る。譜面・再開ファイル・GUI のトグルが閉じた enum を前提にしている。
  2. 音源はほとんど trait ではなくデータの問題だった。プリセット・キットは数値の表で、trait が要るのは新しい合成方式だけ。
  3. DJ は 3 番目ではなく最後にする。今は新しい繋ぎの要望が無い。7 種類の分岐が 1 つの構造体に絡んでいて、切り出しの手間に見合わない。
  4. ジャンルを 1 つずつ別クレートにするのは後にする。作曲の内部 API (`Plan` 26 フィールド・`Builder`・`Rng`・`Sec`) が広く、まだ公開できる形ではない。
     まずは `ibgm-compose` の中で 3 層に分ける。
  5. 「全ジャンルの譜面がバイト一致」には例外が 2 つある。部品を他のジャンルへ横展開するとき (4ba0361 の型) と、DJ に繋ぎを足すときは、既存の出力が変わる。

---

## 1. 現状の境界 (1 つ足すときに触る場所)

### 1.1 エフェクト (`crates/core/src/fx.rs`、1482 行、うちテスト 308)

- **種類**: 17 種。`FxSpec` の enum (fx.rs:15) で、YAML では `type:` のタグ。
  filter, eq, drive, crush, chorus, delay, reverb, autopan, width, duck, comp, flanger, phaser, tremolo, ringmod, haas, notepan。
- **処理の形**:
  - 実行時の `Fx` (fx.rs:364) が `spec: FxSpec` と状態 `State` (enum、fx.rs:371) を持つ。
  - `control` (32 サンプルごと、fx.rs:560) と `process_sc` (≤ 32 サンプルのブロック、fx.rs:635) が `(spec, state)` の組で `match` する。
  - **既にブロック単位**。レンダラは制御ブロック (CTRL = 32) ごとに各エフェクトを 1 回呼ぶ (render.rs:765・824・1042)。
- **譜面**:
  - パラメータの構造体は `fx_params!` で作る。既定値と差分の書き出し (`serialize_non_default!`) と `deny_unknown_fields` が付く。
  - オートメーションは `FxSpec::set` (名前で数値を書き換える。`fx_spec_dispatch!`、fx.rs:35-54)。

1 種類足すときに触る場所:

| # | 場所 | 内容 |
|---|---|---|
| 1 | fx.rs:15 | `FxSpec` の variant |
| 2 | fx.rs:49 | `fx_spec_dispatch!` の名前の対応 |
| 3 | fx.rs:69〜340 | `fx_params!` のパラメータの構造体 |
| 4 | fx.rs:371 | `State` の variant (状態があれば) |
| 5 | fx.rs:476 | `Fx::new` の腕 |
| 6 | fx.rs:569 | `control` の腕 (係数・LFO があれば) |
| 7 | fx.rs:641 | `process_sc` の腕 |
| 8 | fx.rs:343・render.rs:902〜930 | `source()` とトリガー・サイドチェインの配線 (他トラックを参照する種類だけ) |
| 9 | README.md:880〜945 | 「エフェクトチェーン」の表 |

**7〜9 か所。すべてコンパイラが教えてくれる網羅的な `match` か、手で書く表。**
作曲側 (`chains.rs` 16・`vary.rs` 8・`sound.rs` 9・`form.rs` 3 か所の `FxSpec::`) は既存の種類を読むだけなので、新しい種類を使わない限り触らない。
DJ のミキサー (dj.rs:720〜770) も `FxSpec::{Filter, Delay, Reverb}` を直接作っている。

### 1.2 音源 (`crates/core/src/synth.rs`、3523 行、テストは別ファイル)

| 部品 | 数 | 定義 | 1 つ足すときに触る場所 |
|---|---:|---|---|
| オシレータ (`Wave`) | 10 | synth.rs:14 | 3〜4 か所: enum、`osc()` (synth.rs:2094、帯域制限の波形)、`Synth::next` のボイスごとの `match p.osc` (synth.rs:2673、**サンプルごと・ボイスごと**)、状態が要れば `Inst::new` (synth.rs:2278、ks のバッファ)。それに README |
| プリセット (`Preset`) | 107 | synth.rs:134 | 2 か所: enum と `Preset::base` の腕 (synth.rs:504〜1686、約 1180 行)。それに README の表と `new_sounds_sane` 系のテスト |
| ドラムキット (`DrumKit`) | 12 | synth.rs:1817 | 7 か所: enum、`clap_shape` (1901)、`kick_punch` (1921)、`Drum::note_on` のキックの表 (2951)・スネア (2982)・タム (3013)・シンバル (3062)。必要なら `drum_var` (1944)。それに render.rs のテストの `KITS` |
| ドラムの種類 (`DrumKind`) | 17 | synth.rs:1759 | `Drum::note_on` / `tick` の分岐と、上の各キットの表の列 |

- **プリセットは純粋なデータ**:
  - `Preset::base` は `SynthParams` の値を書くだけ。
  - `SynthParams` の全フィールドは譜面の YAML にそのまま書ける。`preset:` は既定値を決めるだけで、個別のプロパティで上書きできる。
  - **譜面の中で音色をインラインで定義することは今でもできる**。できないのは**名前付きの新しいプリセットを YAML で足すこと**。
    `Preset` が閉じた enum で、`SynthParams` の書き出しは `Preset::base` との差分を書く (synth.rs:467)。
- **キットも数値の表**: キットごとの値は 6 つの `match` の行 (タプル) に散っている。
  コードの分岐はシンセウェーブのゲート (`kit == K::Retro`、2973・3029) と、チップの三角波 (タプルの bool) だけ。
- **音源の呼び出し**:
  - `Inst` (synth.rs:2266、Synth / Drum の 2 つ) の `next()` を、レンダラがサンプルごとに呼ぶ (render.rs:1031)。
  - その合間に、サンプル単位の位置でノートオン・オフのイベントを処理する (render.rs:1014〜1028)。
- psytrance の追加では synth.rs が 9 か所 (プリセット 5 種・キット `psy`)。

### 1.3 DJ (繋ぎ方) (`crates/player/src/dj.rs`、4159 行、うちテスト約 1970)

- **種類**: 7 種 (`TransitionKind`、dj.rs:339)。cut, long_mix, filter_sweep, echo_out, reverb_out, scratch, roll。
- **区分** `Link` (compose.rs:101、Overlap / Tail / Clean): 作曲前に DJ が決め (`Dj::next_link`、dj.rs:1269)、作曲がテンポ・キーの合わせ方に使う。
- `TransitionKind::` はテスト以外の dj.rs に 79 回。種類ごとの分岐は次の 20 か所に散っている:

| 分岐の場所 (dj.rs) | 内容 |
|---|---|
| 357 `ALL`・367 `name`・380 `parse` | 一覧と名前 |
| 388 `link`・397 `overlaps`・402 `fallback`・411 `weight` | 区分・重なるか・代わりの種類・自動選択の重み |
| 241 `Song::entry_bar` | B が入る小節 |
| 707・730・747 `Transition::new` | Roll の待ち、デッキのフィルタ、送りのエフェクト (delay / reverb) |
| 837 `attach`・856 `roll_bars` | Roll のループ長 |
| 878 `a_pos` | A の再生位置 (スクラッチ・ロールは位置が飛ぶ。サンプルごと) |
| 918 `automation` | 種類ごとの音量・アイソレータ・カットオフ・ウェットの曲線 (32 サンプルごと) |
| 1042 `tick` | 重なる間のヘッドルーム |
| 1062 `span` | B が入る拍・終わる拍 |
| 1106 `out_cues` | CUE マーカー |
| 1359・1390 | 表示 (ループ長・位置が飛ぶか) |
| 1679・1688・1699 `choose` の `start` | 長さの候補・開始小節・成立条件 |
| 1739 | 固定した種類が成立しないときの代わり |
| 1770・1778 | テンポ差・音程差による重みの補正 |

本体の外では次の 2 か所を手で直す:

- `apps/player/src/ui.rs` の `kind_label` (日本語名)。
- `apps/generator/src/main.rs` の USAGE の「トランジションの種類」の文字列。手書きなので漏れてもコンパイラは教えない。

GUI の選択肢 (ui.rs:1638)、`--transition` の解釈 (main.rs:165・387・390)、再開ファイル (ui.rs:2069) は `ALL` と `parse` から作られる。

**1 種類足すと約 22 か所**。網羅的な `match` は 10 か所ほどで、残りは `== TransitionKind::Roll` などの個別の判定。
種類ごとのコードは、`Transition` という 1 つの構造体 (状態 30 フィールド) の中で分岐している。

### 1.4 作曲手法 (ジャンル) (`crates/compose/src/`)

- **ジャンル**: 11 種。`Genre` は **`ibgm-core` の `score.rs:92`** にある。譜面の `genre:` に書き出され、`Song`・エンジン・再開ファイル・GUI が持ち回る。
  - 一覧・名前・表示名は `Genre::ALL` / `name` / `label` (score.rs:115〜162) の 1 か所にまとまっている。
  - CLI の `--genre`・ヘルプ、GUI のトグル (`[bool; GENRES.len()]`、ui.rs:49)、テストの配列はそこから作られる (new_genres.md 6 章の整理の結果)。
- **系統**: `Family` (Dance / Euro / Chip、compose.rs:183)。

テスト以外のコードでのジャンルの参照:

| | 数 |
|---|---:|
| `Genre::` と `family(` の参照 | **798** (106 関数) |
| うち、ジャンルごとの表になっている関数 (参照 11 以上 ≒ ジャンルごとに腕が 1 つ) | **41** |
| ジャンルで分ける `match` | 84 (+ `Family` の `match` 3) |
| `== / != Genre::X` | 61 |
| `matches!(…, Genre::…)` | 13 |
| `family(g)` の呼び出し | 55 |

ファイルごとの内訳 (参照の数・関数の数、主な表):

| ファイル | 参照 / 関数 | ジャンルごとの表 (参照 11 以上) |
|---|---|---|
| `compose.rs` | 258 / 24 | `family` (192), `bpm_range` (792), `scales` (817), `mood_scales` (882), `progs` (984, 29), **`plan` (1447, 69)**, `compose_melody` (2166, 25), `climb_last_drop` (2503), **`dance_section` (4265, 38)**, `master_volume` (5145) |
| `sound.rs` | 144 / 21 | `kit_of` (523), `kick_inst` (544, 12), `drums` (604), `fx_tracks` (908, 18), `perc_inst` (1184, 23), `leads` (2039, 15), `instruments` (2432), `lead_unit_db` (2773, 13) |
| `form.rs` | 86 / 9 | `head` (94), `dance` (126, 19), `valley` (268, 14), `variations` (503, 18), `gap` (649, 13) |
| `rhythm.rs` | 79 / 8 | `main_choices` (236), `sparse` (328), `dense` (368), `put_bass` (427), `accents` (555, 18), `BACK` (745) |
| `harmony.rs` | 61 / 11 | `shape_hook` (513), `colorize` (691), `dim_budget` (791), `builds` (1055, 12) |
| `title.rs` | 38 / 2 | `theme_weight` (201, 33) |
| `ending.rs` | 28 / 4 | `pick` (69, 13), `setup_bass` (202, 13) |
| `sound/chains.rs` | 18 / 5 | `motions` (100, 14) |
| `sound/lead_layers.rs` | 12 / 2 | `table` (575, 11) |
| `sound/vary.rs`・`expression.rs`・`transition.rs`・`inversion.rs`・`fingerprint.rs` | 10・9・10・7・2 | (系統か個別のジャンルの判定) |
| `core/score.rs` | 36 / 4 | `ALL`・`name`・`label`・`from_str` |
| `sound/<ジャンル>.rs` (techno・deephouse・dubstep・synthwave・nudisco・psytrance) | 369〜1052 行 / ファイル | ジャンルの音程のあるパートのトラックと `melody::Style`、編曲の後処理 (`half_time`・`verse_beat`・`safe_ninths` など) |

**実例: psytrance の追加 (1163ef8) の実コスト**

- 全体: 27 ファイル、+2185 / −65 行。
- 製品コード: **既存の 13 ファイルの 83 か所 (diff の塊) + 新規 `sound/psytrance.rs` (404 行)**。
  内訳: compose.rs 19・sound.rs 14・synth.rs 9・form.rs 9・rhythm.rs 8・score.rs 6・lead_layers.rs 4・harmony.rs 4・chains.rs 3・ending.rs 3・uppers.rs 2・title.rs 1・melody.rs 1。
- テスト: 7 ファイル (sound.rs 233 行の追加が中心。横断のテストの分岐、render.rs の `KITS`)。
- 文書と見本: README・docs 5 本・`examples/gen_psytrance.yaml`。
- 続く 4ba0361 (サイの音色をテクノ・トランス・ハウスの候補へ横展開) が 7 ファイル。
  **これは他のジャンルの出力を意図して変える変更**で、部品の共有の典型 (3.4 節)。

### 1.5 横断の制約 (どの案でも守るもの)

- **乱数の種にジャンルの番号を混ぜている**:
  - `mixed_seed` (compose.rs:410) は `genre as u64 + 1`。enum の並びがそのまま種になっている。
  - 登録簿に移しても、既存の 11 ジャンルにはこの値を固定の「種の塩」として持たせる。
- **ジャンルの並びが乱数の結果を決める**:
  - `next_genre` (compose.rs:351) は `pool` (= `GENRES` の表示順) を順に回して重みの区間を選ぶ。
  - 登録簿の列挙順も、今の `Genre::ALL` の並びと同じにする必要がある。
- **乱数の系列は名前 (ラベル) で分けている**:
  - `Rng::new(seed, label)` (compose.rs:616、FNV-1a)。
  - 新しいジャンルや部品が新しいラベルを使う限り、既存の系列はずれない。プラグインのラベルにはプラグイン名を接頭辞として強制する。
- **serde には文脈が無い**:
  - `SynthParams` の `Deserialize` (synth.rs:473) は `Preset::base` を直接呼ぶ。
  - プリセットを登録簿に移すなら、読み込みの時点で引ける大域の登録簿 (`OnceLock`) が要る。
  - または、名前の解決を描画の時点へ遅らせる。
- **DJ の自動選択は候補の並びと重みの合計で決まる** (dj.rs:1718・1797):
  - 種類を足すと、`play` の自動選択の結果は (既存の種類だけの場面でも) 変わる。
  - `mix --transition <種類>` の固定は変わらない。
- **譜面を鳴らすのに作曲のプラグインは要らない**:
  - 保存した譜面はノートと音色を全部持っている。
  - 鳴らすのに要るのは**音源とエフェクトのプラグインだけ**。作曲のプラグインを外しても、保存済みの曲は鳴る。

---

## 2. 設計の前提 (決定事項から)

### 2.1 SDK クレートを本体から分ける

| クレート (案) | 中身 | 依存 |
|---|---|---|
| `ibgm-sdk` | 型と trait だけ: `Ctx` (sr・spb・beat・frame)、`CTRL`、`ParamDesc` (名前・既定値・範囲・単位)、`ParamMap`、`Rng` (今の FNV-1a + SplitMix の手順を仕様として凍結)、各領域の trait、`Registry`、`SDK_VERSION` | serde だけ |
| `ibgm-dsp` (任意) | `Svf`・`Lfo`・`Biquad`・`read_frac`・`flush` などの部品。プラグインを書く人が使ってよい | `ibgm-sdk` |
| `ibgm-core` | 譜面・レンダラ・組み込みの音源・エフェクト | `ibgm-sdk`, `ibgm-dsp` |

- `ibgm-sdk` は本体の内部 (`Score`・`Builder`・`Plan`) を一切含めない。
  第三者のプラグインは `ibgm-sdk` (と任意で `ibgm-dsp`) だけに依存し、本体のソースを触らずに書ける。
- **公開面を小さくする規則** (5 章の WASM へ移るときにそのまま効く):
  - trait はオブジェクト安全にする (`dyn` で持てる)。メソッドにジェネリクスを置かない。
  - 本体とプラグインの間で受け渡すのは、`&mut [f32]` のブロック、数値、`ParamMap` (名前 → 数値 / 文字列)、所有権のある値だけ。
    プラグインのメモリを指す参照を本体が持ち続けない。
  - 乱数・テンポ・位置は**引数で渡す**。プラグインは時刻、`HashMap` の列挙順、大域の可変状態を使わない (決定性)。
  - 失敗は `Result<_, String>` で返す (パニックに頼らない)。

### 2.2 版の付け方

- `ibgm-sdk` は semver。0.x の間は minor を破壊的変更とみなす。
  プラグインは登録関数で `SDK_VERSION` を申告し、登録簿は major (0.x なら minor) が違えば読み込まずに名前と理由を表示する。
- データファイル (プリセット・キット・ジャンル定義・トランジション) は先頭に `format: 1` を書き、本体が読める版を明示する。
- 名前の衝突を避ける:
  - 第三者のプラグインの名前は `作者/名前` (例 `acme/hardclip`)。組み込みは接頭辞なし。
  - 同じ名前の二重登録はエラーにする (後勝ちにしない)。
- 譜面に `plugins: [{ name, version }]` を任意で書き出す (診断用)。
  - 鳴らすのに要るプラグインが無い譜面は、パニックせず、プラグイン名を挙げたエラーにする。
  - 既存の譜面 (`plugins:` 無し) はそのまま読める。

### 2.3 第三者のコードの決定性と安全性 (組み込み式の段階での扱い)

組み込み式では、第三者のプラグインも利用者が自分でビルドに入れる依存クレートなので、信頼の程度は普通の依存と同じ。
それでも、実行時の失敗は次のように閉じ込める。

| 起きること | 場所 (スレッド) | 扱い |
|---|---|---|
| 作曲のプラグインのパニック | ワーカー (先行して作る) | `catch_unwind` で捕まえ、その曲は組み込みのジャンルで作り直す。ログにプラグイン名 |
| 音源・エフェクトのパニック | ワーカー (描画も先行) | その曲を捨てて次の曲へ (今のレンダリングの失敗と同じ扱い) |
| 繋ぎのプラグインのパニック | エンジン (ミキサー。リアルタイムに近い) | `catch_unwind` でカットに落とす。ミキサーのループは止めない |
| 遅い (締切に間に合わない) | ワーカー | 今のペース配分 (docs/dj_engine.md「スレッド構成」) がそのまま見る。間に合わなければ今と同じく全速、それでも駄目なら次の曲へ |
| NaN・無限大・過大な出力 | 描画 | プラグインの出力の後に、安価な検査 (ブロックの最大値、NaN なら 0 にしてログ) を挟む |
| 非決定 (同じ seed で違う譜面・PCM) | テスト | 適合テスト (下) で検出する。実行時には検出しない |

**適合テスト** (`ibgm-sdk` の `conformance` feature か、別の `ibgm-conformance` クレート) を第三者に配る:

- 作曲のプラグイン:
  - 同じ seed で 2 回作って譜面が一致すること。
  - 今の横断のテスト (`compose/tests/` のうち `GENRES` を回すもの: スケール外の音・衝突・`melody_quality`・4 小節の格子・セットアップは打楽器だけ・音量) を通ること。
- 音源・エフェクトのプラグイン:
  - ブロックサイズを変えても同じ PCM になること (今の `hits_on_the_beat` などと同じ形)。
  - 無音で非正規化数を出さないこと (`bench` の無音の表と同じ)。
  - 既定のパラメータで ±6 dB に収まること。

---

## 3. 境界の案 (領域ごと)

### 3.1 エフェクト

**案 E1 (推奨): 組み込みは enum のまま、プラグインの道を足す**

```rust
// ibgm-sdk
pub trait EffectKind: Send + Sync + 'static {
    fn name(&self) -> &str;                          // `type:` に書く名前
    fn params(&self) -> &[ParamDesc];                // 既定値・範囲 (YAML の検証、README・GUI の一覧)
    fn uses_source(&self) -> bool { false }          // comp / duck / notepan のように他トラックを参照するか
    fn create(&self, p: &ParamMap, sr: f32) -> Result<Box<dyn Effect>, String>;
}
pub trait Effect: Send {
    fn set(&mut self, name: &str, v: f32) -> bool;   // オートメーション
    fn control(&mut self, ctx: &Ctx);                // 32 サンプルごと
    fn process(&mut self, l: &mut [f32], r: &mut [f32], io: &FxIo, ctx: &Ctx); // ≤ CTRL サンプル
}
pub struct FxIo<'a> { pub sidechain: Option<&'a [[f32; CTRL]; 2]>, pub triggers: &'a [u64] }
```

- 譜面:
  - `FxSpec` に `Plugin { kind: String, params: ParamMap }` を足す。
  - `Deserialize` を手書きにする: `type:` が組み込みの 17 種なら今までどおり、それ以外は登録簿で引く。
  - 組み込みの書き出しは変わらないので、既存の譜面の YAML はバイト一致する。
- 性能:
  - 呼び出しは 32 サンプルに 1 回なので、動的ディスパッチは 1 エフェクトあたり毎秒 1500 回。
  - 呼び出しの費用は、エフェクトそのものの処理 (`bench` の無音の表で測れる) に比べて無視できる大きさ (推定)。
  - 組み込みは静的ディスパッチのまま残すので、既存の曲の速さは変わらない。
- 本体に残すもの:
  - チェーンの直列処理、`source` の解決と処理順 (`process_order`、render.rs:944)、トリガーの抽出、マスターの帯域制限とリミッタ。

**案 E2 (E1 の後、任意): 組み込みも trait で実装して `ibgm-fx` クレートへ (ドッグフーディング)**

- 組み込みの 17 種を `EffectKind` の実装にし、`ibgm-core` から `ibgm-fx` に出す。
  組み込みが第三者と同じ API だけで書けることを、コンパイラで確かめられる。
- 費用:
  - `FxSpec` の型付きの構造体を使っている作曲側 (`chains.rs` などの約 40 か所) と DJ (dj.rs:720〜770) を、名前とパラメータで組み立てる形に直す必要がある。
  - 型付きのまま残すなら、`ibgm-fx` が構造体を公開する形になる。
- 書き出しの順番 (`serialize_non_default!` のフィールド順) は、`ParamDesc` の並びで再現できる。YAML のバイト一致で確かめる。
- 迷うなら E1 で止めてよい。E2 は「SDK が足りているか」の確認としての価値が主。

**最初のプラグインの候補**: `hardclip` (ハードクリップ・非対称の歪み)。hardstyle に要る (new_genres.md の hardstyle の節「エンジンの追加」)。
小さく閉じていて、型を確立するのに向く。

段 2a で実装した形は上の案から少し変えた (4.1.2)。

#### 3.1.1 エフェクトプラグインの書き方 (段 2 の形、`hardclip` を例に)

1. クレートを作る。依存は `ibgm-sdk` だけでよい (`hardclip` は 4 倍オーバーサンプリングの部品 `ibgm_dsp::os` のために `ibgm-dsp` も使う。`plugins-src/builtin/hardclip/Cargo.toml`。組み込みのプラグインの置き方は 4.1.35)。
2. 種類 (`EffectKind`) を書く: `type:` に書く名前、パラメータの一覧 (`ParamDesc`。並びが書き出しの順とオートメーションの番号になる)、
   `create` (譜面のパラメータから実行時のエフェクトを作る)。第三者の名前は `作者/名前`。
3. 実行時のエフェクト (`Effect`) を書く: `process` (l・r をその場で処理)。係数や LFO があれば `control` (32 サンプルごと)、
   オートメーションは `set(番号, 値)`。他のトラックを参照するなら `EffectKind::inputs` で入力ポートを 1 つ宣言する
   (SDK 0.3 から。ステレオの値 = サイドチェインの信号は `process` の `sc`、イベント = ノートは `Effect::event`)。
   遅れ (先読み・オーバーサンプリング) があれば `Effect::latency` で返す (本体が他の経路を揃える)。
4. `pub fn register(r: &mut Registry) -> Result<(), String>` を公開する。
5. 本体に組み込む: ワークスペースの依存に足し、`crates/core/src/fx.rs` の `registry()` に `register` の呼び出しを 1 行足す
   (第 1 段階は組み込み式。WASM の段で、ここがファイルの走査に変わる)。
   組み込みの 17 種 (`plugins-src/builtin/{名前}/`) も同じ形で書かれていて、同じ登録簿に先に入っている。名前が重なれば登録簿を作るときにパニックする。
   **WASM 段 1 から**: 第三者は本体を触らず、`.wasm` を `plugins/` (探索先。3.5) に置く。`hardclip`・`fm4` も組み込みの WASM
   (`plugins/builtin/hardclip/hardclip.wasm` など。元のソースは `plugins-src/builtin/hardclip/`。4.1.35) から登録され、本体はネイティブでは依存しない。
6. テスト: プラグインのクレートの中は SDK だけで (`ParamMap::defaults` から作って `process` を呼ぶ)、譜面から使うテストは本体
   (`crates/core/src/render.rs` の `hardclip_plugin_from_score`)。ブロックの区切り方に関係なく同じ出力になること、無音は無音のままのこと。

```rust
struct HardClip;
const PARAMS: &[ParamDesc] = &[
    ParamDesc { name: "drive", default: Param::Num(1.0) },
    ParamDesc { name: "ceiling", default: Param::Num(1.0) },
    ParamDesc { name: "bias", default: Param::Num(0.0) },
    ParamDesc { name: "mix", default: Param::Num(1.0) },
];
impl EffectKind for HardClip {
    fn name(&self) -> &str { "hardclip" }
    fn params(&self) -> &[ParamDesc] { PARAMS }
    fn create(&self, p: &ParamMap, _sr: f32, _: Vec<u64>) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(Clip { v: [p.num("drive")?, p.num("ceiling")?, p.num("bias")?, p.num("mix")?] }))
    }
}
struct Clip { v: [f32; 4] }
impl Effect for Clip {
    fn set(&mut self, index: usize, v: f32) { self.v[index] = v; }
    fn process(&mut self, l: &mut [f32], r: &mut [f32], _: Option<[&[f32]; 2]>, _: &Ctx) { /* … */ }
}
pub fn register(r: &mut Registry) -> Result<(), String> { r.add_effect(&HardClip) }
```

譜面では組み込みと同じく `{type: hardclip, drive: 4, ceiling: 0.5}`。書き出しは `type:` が先頭で、既定値と違うパラメータだけ。
オートメーションは `param: fx.hardclip.drive` (数値のパラメータだけ)。

### 3.2 音源

**案 S1 (推奨): プリセットとキットをデータにする (trait にしない)**

- プリセット:
  - 107 種の `Preset::base` を、`presets/*.yaml` (`name: { SynthParams の部分上書き }`) に移す。`include_str!` で本体に埋め込む。
  - YAML は手で写さず、各プリセットの `Preset::base(p)` を既定値との差分で書き出して作る (`SynthParams::ser_diff` が既にある)。
  - **全 107 種で「読み直した値 == 元の値」のテスト**を通してから切り替える。
    f32 の値は Rust のリテラルと YAML の 10 進表記で同じ丸めになる。`vib` などの計算で作った値は書き出した値をそのまま使うので、ずれない。
- `preset:` の値:
  - enum から名前 (`PresetId`、文字列) に変える。
  - 書き出しの差分の基準は登録簿から引く (大域の `OnceLock<Registry>`。1.5 の serde の制約)。
  - 別名 (`euro_orch_hit` → `orch_hit`) はデータの `aliases:` に。
- 第三者の追加:
  - `作者/名前` のプリセットを YAML で足せる。実行時の読み込みもこのまま効く (5 章)。
- キット:
  - 6 つの表のタプルを、構造体 `KitDef { kick, snare, tom, cymbal, clap, punch, vars }` の 1 行にまとめ、`kits/*.yaml` に移す。
  - コードの分岐を値にする: `Retro` のゲート → `snare_gate_sec`、チップの三角波 → `tri: true`。
- 本体に残すもの: `SynthParams` の意味 (オシレータ・フィルタ・エンベロープ・変調) と、`Synth`・`Drum` の合成の内側。

**案 S2: 新しい合成方式は音源の trait (ブロック単位) にする**

```rust
pub trait InstrumentKind: Send + Sync + 'static {
    fn name(&self) -> &str;                       // 譜面の `inst: { type: <name>, ... }`
    fn params(&self) -> &[ParamDesc];
    fn create(&self, p: &ParamMap, seed: u32, sr: f32) -> Result<Box<dyn Instrument>, String>;
}
pub trait Instrument: Send {
    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool, len: u32);
    fn note_off(&mut self, id: u32);
    fn set(&mut self, name: &str, v: f32) -> bool;
    fn control(&mut self, ctx: &Ctx);
    fn render(&mut self, l: &mut [f32], r: &mut [f32]);   // イベントの間の区間 (≤ CTRL)
}
```

- レンダラはイベントの位置でブロックを区切って `render` を呼ぶ (今のサンプルごとの `next()` と同じ PCM になる)。
- 組み込みの `Synth`・`Drum` は今の `Inst` の enum のまま (サンプルごとの静的ディスパッチ)。新しい方式だけ `Inst::Plugin(Box<dyn Instrument>)` を通る。
- 最初のプラグインの候補: `fm4` (4 オペレータ・8 アルゴリズム・フィードバック、YM2612 風)。
  J-core / FM ゲーム音楽に要る (new_genres.md の J-core / FM の節)。今の 2 オペレータの `Wave::Fm` を壊さずに足せる。

#### 3.2.1 オシレータも trait にする (決定 7) と、呼び出しの単位

決定 7 で、オシレータ (`Wave`、10 種) も本体に残さず trait で書く (初版のこの節は「開かない」としていた。理由は下の負荷の見積もり)。
ユーザーの案: 「処理負荷が問題になるかもしれないから 32 サンプルじゃなくて 256 サンプルにしてループの頻度を下げた方が良さそう」。

**今の作り** (synth.rs):

- `Synth::next` (2657) がサンプルごとに呼ばれ、鳴っているボイスごとに `match p.osc` し、その中でユニゾン (1〜16) ごとに `osc()` (2093) を呼ぶ。
  そのあと osc2・ノイズ・サブ・フィルタ・アンプのエンベロープを同じサンプルの中で順に掛け、ボイスの和を返す。
- `Synth::control` (2542) が CTRL = 32 サンプル (48 kHz で 0.67 ms) ごとに、グライド・LFO・変調の行き先
  (音程・パルス幅・カットオフ・音量・パン・FM の深さ・ディケイ・デチューン) を計算し、ボイスの位相の増分 `inc`・`duty`・`fm_idx`・
  フィルタの係数・音量とパンの傾き (`mgs`、32 サンプルで直線に寄せる) を書く。
- **32 は呼び出しの単位であると同時に制御レートでもある**: エフェクトの `control` (fx.rs:560)・音源の `control`・
  オートメーションの曲線・DJ のミキサーの曲線が、どれも 32 サンプルごとに値を変える。

**動的ディスパッチの回数の見積もり** (1 曲のドロップで同時に鳴るオシレータの流れ = シンセのトラック 12 × 鳴っているボイス 4 × ユニゾン 3 ≒ 150。推定):

| 呼び出しの位置 | 回数 / 音声 1 秒 | 描画全体に対して (推定) |
|---|---:|---|
| ユニゾンごと・サンプルごと (`osc()` を trait に) | 150 × 48,000 ≒ 720 万 | **目に見えて重くなる** (不可) |
| ボイスごと・サンプルごと (`match p.osc` を trait に) | 48 × 48,000 ≒ 230 万 | 重くなる (不可) |
| ボイスごと・32 サンプルのブロック | 48 × 1,500 = 7.2 万 | **ごく小さい** |
| ボイスごと・256 サンプルのブロック | 48 × 188 ≒ 0.9 万 | さらに小さい |

- **費用を決めるのはブロックにするかどうかで、32 と 256 の差はごく小さい** (ネイティブの trait の場合)。
- ただし WASM (5 章) では境界の呼び出しが 1 桁高くなり (推定)、32 サンプルのブロックでは無視できなくなる。
  呼び出しの単位を広げる価値は、WASM に移るときに出てくる。

**3 案の比較**:

| | (a) 制御レートごと 256 にする | (b) 呼び出しの単位だけ 256、制御は 32 のまま (変調をバッファで渡す) | (c) 32 のまま trait にして計測 |
|---|---|---|---|
| 既存の PCM | **全曲が変わる** (音源・エフェクト・オートメーション・DJ の曲線の更新が 5.3 ms 刻みに) | 変わらない (下の注) | 変わらない (下の注) |
| 音の質 | 粗くなる: フィルタのスイープ・グライド・音量とパンの傾きの段差 (ジッパーノイズ)、短いアタック (1〜5 ms) の時刻の精度、LFO の速い変調 | 今と同じ | 今と同じ |
| 呼び出しの費用 (ネイティブ) | ごく小さい | ごく小さい | 小さい |
| 呼び出しの費用 (WASM、推定) | 小さい | 小さい | 無視できない |
| trait の形 | `render(out: &mut [f32; 256])` (定数の変調) | `render(out: &mut [f32], inc: &[f32], duty: &[f32], fm: &[f32], …)` (長さ可変 ≤ 256、変調はサンプルごとの値) | (b) と同じ形で、長さが ≤ 32 |
| 実装の手間 | 小 (定数を変えるだけ) + 全曲の聴き直しと、レンダラ・テスト (`hits_on_the_beat` などの許容値) の調整 | 大: ボイスのループを「段ごとにブロック」へ組み替え (osc → osc2・ノイズ・サブを足す → フィルタ・アンプ) に加え、制御の値を最大 8 制御ブロック先まで先に計算してバッファに積む (テンポ・オートメーション・ノートのイベントは譜面から先に分かる)。エフェクトは 32 ごとのまま、音源だけ先読みする形になる | 中: ボイスのループの組み替えだけ。レンダラの 32 ごとの枠はそのまま |

注 (PCM が変わらない条件): ブロックに組み替えても、各サンプルでの演算の順番 (ユニゾンの和の順、ボイスの和の順、osc2・ノイズ・サブを足す順) を変えなければ浮動小数点の結果は同じ。
ボイスの和は「ボイスの順に、サンプルごとの出力のバッファへ足す」で今と同じ順になる。段 0 の `scripts/baseline.sh compare` で確かめる。

**推奨**: **(c) で始め、trait の形は (b) にしておく**。

- trait の `render` は最初から「長さ可変 (≤ 256) のブロックと、サンプルごとの変調のバッファ」を受け取る形にする。
  本体は最初は ≤ 32 で呼ぶ (= (c))。組み込みの 10 種もこの trait で実装し、`Wave` の `match` は無くす。
- **音源の段 (3c) の最初に計測して決める**: ボイスのループを組み替えた直後と、10 種を trait に移した後とで `bench` の実時間比を比べる
  (4.2。同じ条件で交互に 2 回)。揺れの範囲を超えて落ちたら、呼び出しの単位を広げる (b) の先読みを入れる。
- (a) は採らない。負荷の差 (ごく小さい) に比べて、既存の全曲の PCM が変わることと、変調の粗さの代償が大きい。
  ユーザーの狙い (ループの頻度を下げる) は (b) で、PCM を変えずに得られる。
- WASM へ移るときは (b) の先読みを入れて単位を 256 にする (境界の費用が 1 桁上がるため)。

#### 3.2.2 音源プラグインの書き方 (段 3 の形、`fm4` を例に)

エフェクト (3.1.1) と同じ形。違うのは trait と、ノートのイベントを受けること。

1. クレートを作る。依存は `ibgm-sdk` だけ (`plugins-src/builtin/fm4/Cargo.toml`)。
2. 種類 (`InstrumentKind`) を書く: `type:` の名前 (第三者は `作者/名前`)、パラメータの一覧 (`ParamDesc` の**平らな並び**。
   入れ子は書けないので、オペレータごとの値も `op1_ratio` のように名前に番号を入れる)、`create(パラメータ, サンプルレート, 種)`。
   `create` で値の検査をしてエラーを返せる (`fm4` の `algo` は 1〜8。エラーは本体が `tracks[i] (名前): …` を付けて出す)。
3. 実行時の音源 (`Instrument`) を書く:
   - `note_on(id, midi, vel, legato, len)`・`note_off(id)` (SDK 0.3 から `pre` は無い。前打ちは `Instrument::latency` で遅れとして返す)。`midi` が None なら音高なしの打撃 (`fm4` は 60 として鳴らす)。
     ポリフォニー・声の奪い方は音源が決める (`fm4` は `voices` 個、空きが無ければ最も古い声)。
   - `render(l, r)`: l・r に**書く** (足すのではない)。長さは `MAX_BLOCK` 以下で、制御ブロック (32) の境目とノートのイベントをまたがない。
   - `set(番号, 値)`: オートメーション。番号は `params()` の中の位置で、来るのは数値 (`Param::Num`) のものだけ。反映は次の `control` から
     (こうするとブロックの区切り方に関係なく同じ出力になる)。
4. `pub fn register(r: &mut Registry) -> Result<(), String>` で `r.add_instrument(&種類)`。本体の `crates/core/src/fx.rs` の `registry()` に 1 行足す。
5. テスト: プラグインのクレートの中は SDK だけで (`ParamMap::defaults` から作る)。音が出る・無音は無音・ノートオフで減衰して止まる・
   ブロックの長さで出力が変わらない・高い音や極端な値でも NaN や過大値が出ない・オートメーションが届く (`plugins-src/builtin/fm4/src/lib.rs`)。
   譜面から使うテストは本体 (`crates/core/src/render.rs` の `fm4_plugin_from_score`)。

```rust
const PARAMS: &[ParamDesc] = &[
    ParamDesc { name: "algo", default: Param::Int(5) },
    ParamDesc { name: "feedback", default: Param::Num(0.0) },
    ParamDesc { name: "voices", default: Param::Int(8) },
    ParamDesc { name: "op1_ratio", default: Param::Num(1.0) },
    // … op1〜op4 の ratio・level・attack・decay・sustain・release
];
impl InstrumentKind for Fm4 {
    fn name(&self) -> &str { "fm4" }
    fn params(&self) -> &[ParamDesc] { PARAMS }
    fn create(&self, p: &ParamMap, sr: f32, _seed: u32) -> Result<Box<dyn Instrument>, String> { /* p.int("algo")? など */ }
}
impl Instrument for Fm {
    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, _: bool, _: u32, _: u32) { /* 声を割り当てる */ }
    fn note_off(&mut self, id: u32) { /* その id の声をリリースへ */ }
    fn set(&mut self, index: usize, v: f32) { /* 値を覚え、次の control で係数に反映 */ }
    fn control(&mut self, _: &Ctx) { /* 包絡の係数・各声の周波数と変調の深さ */ }
    fn render(&mut self, l: &mut [f32], r: &mut [f32]) { /* サンプルごとに 4 オペレータ */ }
}
pub fn register(r: &mut Registry) -> Result<(), String> { r.add_instrument(&Fm4) }
```

- 譜面では `inst: {type: fm4, algo: 5, op1_ratio: 14}`。書き出しは `type:` が先頭で、既定値と違うパラメータだけ (`params()` の並び)。
  オートメーションは `param: op3_level` (`fx.` の付かない名前。組み込みのシンセと同じ)。
- 本体は第三者の音源の出力を検査する (エフェクトと同じ: NaN・無限大・±32 を超えたらその区間を無音にして、1 回だけ標準エラーに知らせる)。組み込みは検査しない。

### 3.3 DJ (繋ぎ方)

**案 D1 (推奨): トランジションの大半をデータで書けるようにする**

既存の 7 種のうち 5 種 (cut・long_mix・filter_sweep・echo_out・reverb_out) は、次の要素で書ける:

- 区分・重み・代わりの種類・長さの候補・開始小節の規則 (`kout` / `kout - 1` / フレーズ頭)・成立条件 (テンポ差・B の長さ)。
- `Auto` の各値 (デッキの音量 `g`、アイソレータ `iso`、カットオフ `cut`、送りの `wet` / `dry` / `post`) の曲線。進み具合 p か拍 x の区分線形。
- 送りのエフェクトの指定。

```yaml
# transitions/filter_sweep.yaml
format: 1
name: filter_sweep
link: overlap
weight: 2.5
fallback: echo_out
lens: [8]
start: phrase          # kout を 8 小節に揃える
deck_filter: [{ mode: hp, cutoff: 20 }, { mode: lp, cutoff: 250 }]
curves:
  g1:   [[0, 0], [0.25, 1]]                  # p (0〜1) → 値、smooth で補間
  cut0: { exp: [20, 1500] }                  # 20 Hz × 75^p
  ...
```

- スクラッチ・ロールは「A の再生位置が飛ぶ」動き (`a_pos`) なので、本体の**動きの部品** (`motion: normal | scratch | roll`) として残し、データから名前で選ぶ。
- 本体に残すもの:
  - デッキの読み出し・伸縮 (`Stretcher`)・歩み寄り・ヘッドルーム・リミッタ・CUE。
  - `choose` の枠 (重み付きの抽選、同じ種類を続けない、`Link` の区分)。
  - テンポ差・音程差による重みの補正は、データの `penalties:` (条件名 → 倍率) で書く。
- 性能:
  - 曲線の評価は制御レート (32 サンプルごと) で、`a_pos` はサンプルごと。
  - 動きの部品は本体の enum なので、動的ディスパッチは増えない。
- 決定性: 抽選の候補の並びは登録順。組み込みの 7 種を先頭に今の順で固定し、追加分はその後に並べる。

**案 D2: 繋ぎの trait (コードで書く)**

- `TransitionKind` を trait にして、`plan` (開始小節と長さ)・`span`・`automation`・`a_pos` をメソッドにする。
- 自由度は最大だが、`Transition` の 30 フィールドの状態を trait の境界に出すことになり、SDK の面が大きい。
  `a_pos` はサンプルごとの動的ディスパッチになる (ミキサーは軽いので許容範囲。推定)。
- D1 で書けない繋ぎ (例: B を逆再生で入れる) の要望が出てから考える。

GUI・CLI:

- 選択肢・`--transition`・USAGE の一覧・日本語名は登録簿から出す (`label:` をデータに持つ)。
- 手書きの 2 か所 (ui.rs:51・main.rs:20) は無くなる。

段 6 で実装した形は D2 寄りの trait で、中身は D1 の「設計図」に近い (4.1.23)。

#### 3.3.1 繋ぎ方プラグインの書き方 (段 6 の形)

1. クレートを作る。依存は `ibgm-sdk` だけ。組み込みの種類 (`crates/transitions`) も同じ形で書かれている。
2. `ibgm_sdk::dj::TransitionKind` を実装する (状態を持たない。時刻・乱数・ファイルを使わない):
   - 名前 (第三者は `作者/名前`)・表示名・区分 (`Link`)。区分で本体の扱い (B が入る小節・テンポの寄せ方・重ねる条件) が決まる。
   - いつ始めるか: `lens` (長さの候補)・`start` (開始小節)・`fits` (成立するか)。スキップ・開始位置を過ぎたときの扱いは本体。
   - `span`: B が入る拍と終わる拍 (開始からの A の拍数)。
   - `filters`・`send`: デッキに挿すエフェクト (エフェクトの登録簿の名前と、既定値から変えるパラメータ)。
   - `automation`: 32 サンプルごとの目標値 (各デッキのフェーダー・アイソレータ、フィルタのカットオフと掛かり具合、送りのウェット・ドライ・出力)。
   - A の再生位置を動かすなら `moves` を真にして `a_pos`。
   - 自動選択に入れるなら `auto` を真にして `weight` (既定は入らない。`--transition` で指定したときだけ使う)。
3. `pub fn register(r: &mut Registry) -> Result<(), String>` で `r.add_transition(&種類)`。本体の `crates/player/src/dj.rs` の `registry()` に 1 行足す。
   `--transition <名前>`・GUI の繋ぎ方の選択肢・`mix --transition <名前>`・USAGE の一覧・表示名は登録簿から出るので、ほかのソースは触らない。
4. テスト: プラグインのクレートの中は SDK だけで (`Pos` を作って `a_pos`・`automation` を呼ぶ)。本体の `dj::tests` は登録簿の全種類を
   `every_transition_is_clean` (NaN・ピーク・無音・クリック) に通し、エフェクトの要求が作れることを `fx_requests_resolve` で見る。

例: `plugins-src/builtin/brake` (パッケージ `dj-brake`、`brake`、ターンテーブルのブレーキ。繋ぎ方は WASM にまだできないので、本体がネイティブで組み込む)。ミックスアウト位置の 1 小節前から A の回転を 1 小節かけて止め
(`moves` + `a_pos`: 速さが 1 から 0 へ直線で落ちる)、後半で A を下げ、止まったところで B をカットで入れる。`auto` は偽のまま (自動選択に入らない)。

### 3.4 作曲手法: 枠・ジャンル・部品の 3 層

#### 3.4.1 層の分け方

```
┌ 枠 (本体 = ibgm-compose) ─────────────────────────────────────────┐
│ 生成の手順 (計画 → 旋律 → 編曲 → 音作り)、乱数 (系列名)、選び直しの指紋、      │
│ 無限再生のジャンル選択、DJ との約束 (setup 8 小節・Link・After)、             │
│ 和声と旋律のエンジン (スケール内の制約・転回形・旋律の品質の後処理)、           │
│ 構成の文法の駆動、音量の基準 (マスター・リミッタ・ラウドネス)、統計・明るさ      │
│                                                                    │
│   ┌ ジャンル (上の層。1 ジャンル = 1 プラグイン) ─────────────────────┐   │
│   │ 名前・別名・表示名・種の塩、テンポ域、スケールと明るさの重み、系統          │   │
│   │ (= どの構成の文法・編曲の型を使うか)、各部品の候補と重み、キット・音色の候補、│   │
│   │ 音量の補正、曲名のテーマの重み、後処理のフック (half_time など)           │   │
│   └──────────────── 名前で選ぶ (重み付き) ─────────────────────┘   │
│   ┌ 部品 (下の層。複数のジャンルから共有) ──────────────────────────┐   │
│   │ 旋律の語法 (Style・動きの型)、進行の候補、ドラムの刻み、ベースの型、        │   │
│   │ 上物の型、アルペジオ、主旋律の層、チェーンの型、変わり目の演出、            │   │
│   │ イントロ / アウトロの型、構成の文法、編曲の型、編曲の後処理                 │   │
│   └────────────────────────────────────────────────────┘   │
└────────────────────────────────────────────────────────────────────┘
```

- **ジャンル**は「部品の名前と重みの表 + 少数のスカラー」。
  大半はデータで書け、コードはフック (編曲の後処理など) だけ。
- **部品**は 2 種類ある:
  - データの部品: パターンの文字列・`Style` の表・進行の表・層の表。
  - コードの部品: `Builder` を使って clip を置くもの。編曲の型 (`dance_section`・`chip_section`)、`melodicdubstep::half_time` など。
- 部品は**名前で登録**し、ジャンルは名前で参照する。4ba0361 の横展開は、テクノの表に `("psy_acid", 0.62)` を 1 行足す形になる。
  - 他のジャンルの出力が変わるのは横展開の本質なので、これはバイト一致の例外として、変更の説明に書く。

```rust
// ibgm-sdk (ジャンルの上の層。データで書ける面)
pub struct GenreDef {
    pub id: &'static str, pub label: &'static str, pub aliases: &'static [&'static str],
    pub seed_salt: u64,                 // 既存 11 ジャンルは今の (enum の番号 + 1)。新規はプラグイン名のハッシュ
    pub bpm: (f64, f64),
    pub scales: Weights<Scale>, pub mood_scales: [Weights<Scale>; 5],
    pub form: &'static str,             // 構成の文法の部品名 ("dance" / "euro" / "chip")
    pub arrange: &'static str,          // 編曲の型の部品名
    pub parts: PartChoices,             // 部品の種類 → [(名前, 重み)]
    pub sound: SoundChoices,            // キット・役割ごとの音色の候補と重み・音量の補正
    pub tables: GenreTables,            // 構成・和声・リズムの確率 (今の 41 の表の値)
    pub hooks: &'static [&'static str], // 編曲の後処理の部品名 (順に適用)
}
// 部品 (コードの部品の例)。Builder は枠が貸す狭い API (clip を置く・パラメータを書く)
pub trait ArrangePart: Send + Sync { fn name(&self) -> &str;
    fn apply(&self, b: &mut dyn ArrangeApi, sec: &SecInfo, rng: &mut Rng); }
```

#### 3.4.2 「ジャンルごとに 1 つの構造体」と乱数の互換

new_genres.md 6 章は「ジャンルごとの設定を 1 つの構造体に集める作り直し」を、乱数の引き方と結び付いているので提案しなかった。
次の 3 つを守れば、出力を変えずに移せる。各段のバイト一致の確認で保証する。

- **表の値と並びを変えない**: `match g { House => &[..], … }` を `def.tables.xxx` に置き換えるだけにする。抽選の回数と順番は同じ。
- **分岐の条件を変えない**:
  - `g == Genre::Chiptune` のような判定は、それと同値の性質 (`def.form == "chip"`、`def.flags.no_clap` など) に置き換える。
  - 一度に置き換えるのは 1 つの関数だけ。
- **抽選の呼び出しを動かさない**: 共通化の誘惑 (2 つの表の抽選を 1 回にまとめる等) は別の変更として、出力が変わることを明示してから行う。

#### 3.4.3 枠に持たせるもの (ジャンル横断の仕組み)

| 仕組み | 今の場所 | 層 | 理由 |
|---|---|---|---|
| 選び直しの指紋 (`Fingerprint`・`TOO_SIMILAR`) | fingerprint.rs | 枠 | 異なるジャンルの曲同士を同じ物差しで比べる。ジャンルは `drums_recent` の値だけ持つ |
| 無限再生のジャンル選択 (`next_genre`・上限) | compose.rs:351 | 枠 | 登録簿の全ジャンルを見る。ジャンルはテンポ域を出すだけ |
| DJ との約束 (setup 8 小節・`Link`・`After`・イントロの和声合わせ) | ending.rs・compose.rs | 枠 | 破るとミキサーが壊れる。プラグインに任せない |
| スケール内の制約・衝突の回避・転回形・旋律の品質 (跳躍の後の反行・同音の連続) | melody.rs・harmony.rs・inversion.rs | 枠 | 横断のテストが見ている性質。ジャンルは重みとフラグで寄せるだけ |
| セクション構成の規則 (4 小節の格子・山の位置・長さ 2〜5 分) | form.rs の駆動部 | 枠 | 文法そのもの (dance / euro / chip) は部品、長さと格子の検査は枠 |
| 音量の基準 (マスター・サイドチェイン・`lead_unit_db` の基準) | sound.rs・compose.rs:5145 | 枠 + ジャンルの補正 | 曲間の音量差は配信で目立つ。ジャンルは補正値だけ持つ |
| 曲ごとの音色の揺らぎ (`vary`)・表情 (`expression`) | sound/vary.rs・expression.rs | 枠 | 役割ごとの範囲で揺らす仕組み。ジャンルは揺らさない型をフラグで指定 |
| 曲名 | title.rs | 枠 + ジャンルの重み | テーマの重み (`theme_weight` の 33 参照) だけジャンル |

#### 3.4.4 今の関数の層の対応表

| 今の関数 (ファイル:行) | 行き先 | 移し方 |
|---|---|---|
| `Genre::ALL`・`name`・`label`・`FromStr` (score.rs:115〜190) | ジャンル | `GenreDef::{id, label, aliases}`、登録簿の列挙 |
| `family` (compose.rs:192) | ジャンル | `GenreDef::{form, arrange}` (系統は部品の選択に分解) |
| `bpm_range`・`scales`・`mood_scales` (792・817・882) | ジャンル | スカラー・重みの表 |
| `progs` (984) | 部品 (進行の候補) + ジャンルの重み | 進行の表を名前付きで登録 |
| `plan` (1447、69 参照) | 枠 | 中のジャンルごとの値 (彩りの数・転調の対象・キメ・Kit) を `GenreDef` から読む |
| `compose_melody` (2166) | 枠 + 部品 (旋律の語法) | ジャンルごとの主題の組み立て方を部品名で選ぶ |
| `climb_last_drop`・`layer_copies`・`kick_fade_weights` | ジャンル | 確率・フラグ |
| `climax_*`・`harmonize`・`chop_euro`・`spread_plan`・`underpin`・`emit_melody` | 枠 | 系統の判定をフラグに |
| `arrange` (4125) | 枠 | 編曲の型を部品名で呼ぶ |
| `dance_section` (4265、38 参照) | 部品 (編曲の型 `dance`) | ジャンルごとの細かい分岐 (`g == House` 等) を `GenreTables` のフラグ・確率に。いちばん大きい |
| `master_volume` (5145) | ジャンル (補正) | スカラー |
| `form::generate` (62) | 枠 | 文法の部品を名前で呼ぶ |
| `form::head`・`dance`・`valley`・`variations`・`vary`・`gap` | ジャンル (確率の表) | 文法 `dance` の引数 |
| `form::euro`・`chip` | 部品 (構成の文法) | そのまま登録 |
| `harmony::shape_hook`・`colorize`・`dim_budget`・`sus_budget`・`builds` | ジャンル (表) + 部品 (彩りの候補・ビルドの進行) | 表の値を移す |
| `harmony::pick_method`・`foreshadow`・`place_colors`・`away_*` | 枠 | 少数の判定をフラグに |
| `inversion::grammar` (135) | 枠 | 系統の判定をフラグに |
| `rhythm::BASS`・`BACK`・`PATTERNS` (compose.rs) | 部品 (ベースの型・ドラムの刻み・コードの刻み) | 名前付きで登録 (既に名前を持っている) |
| `rhythm::main_choices`・`sparse`・`dense`・`put_bass`・`accents`・`intro_bass` | ジャンル (重みの表) | 部品名と重み |
| `melody::Style` (TRANCE・HOUSE・…・PSY)・`*_MOTIONS` | 部品 (旋律の語法・動きの型) | 静的な表なのでそのまま登録 (4.1.33 で各ジャンルのファイルへ移し、`GenreDef::theme` から引く) |
| `sound::choose`・`choose_layers`・`kit_of`・`kick_inst`・`instruments`・`leads` | ジャンル (音色の候補と重み) | 役割 → [(音色名, 重み)] |
| `sound::drums`・`fx_tracks`・`perc_inst`・`bass`・`pad`・`chords`・`arp` | 部品 (トラックの作り方) + ジャンルの値 | 作り方は部品、ジャンル差は引数 |
| `sound::lead_unit_db`・`stereo`・`swing`・`lead_alt`・`accomp_cut` | 枠 + ジャンルの値 | 基準は枠、値はジャンル |
| `sound/uppers.rs` の `SW_*`・`TC_*`・`PS_*` など | 部品 (上物の型) | 名前付きで登録、ジャンルが選ぶ |
| `sound/lead_layers.rs` の `Layer`・`table` (575) | 部品 (主旋律の層) + ジャンルの表 | 層は部品、`table` はジャンルの重み |
| `sound/chains.rs` の `motions` (100)・`verbs`・`echoes`・`textures` | 部品 (チェーンの型) + ジャンルの重み | 型は部品、`motions` の表はジャンル |
| `transition.rs` (オーケストラヒット・`chimes`・`herald`・`rev_lens`) | 部品 (変わり目の演出) + ジャンルの確率 | |
| `ending::pick`・`setup_bass` | ジャンル (イントロ / アウトロの型の重み) | 型 (`dance_intro` 等) は部品 |
| `fingerprint::drums_recent` | 枠 + ジャンルの値 | |
| `title::theme_weight` | ジャンル (データ) | テーマ → 重み |
| `sound/<ジャンル>.rs` の `tracks`・`Style` | ジャンル (コード) | ジャンルのモジュールに残す |
| `melodicdubstep::half_time`・`synthwave::verse_beat`・`deephouse::safe_ninths` (nudisco も使う)・`deephouse::master_trim` | 部品 (編曲の後処理) | 共有されているもの (`safe_ninths`) から部品に |

#### 3.4.5 第三者に開く面は 2 段にする

1. **データのジャンル** (安定。第三者向け):
   - `genres/*.yaml` に `GenreDef` を書く。既存の部品の名前・重み、プリセット・キット (データ)、確率の表だけで作る。
   - コードは要らない。実行時の読み込みもこのまま効く。
   - progressive house はこれで作れる見込み (new_genres.md: 既存の EDM と house の部品で再現度 5・作業量 小)。
2. **コードの部品・フック** (不安定。`ibgm-compose` の feature `unstable-parts` の裏):
   - `ArrangeApi` (clip を置く・パラメータを書く・セクションの情報を読む) を経由する。
   - `Plan`・`Builder` そのものは公開しない。最初は自分 (このリポジトリ) だけが使い、形が落ち着いてから `ibgm-sdk` に上げる。

### 3.5 WASM プラグインの書き方 (エフェクト・音源・ノード。SDK 0.3 の形)

見本は `plugins-src/example/basic` (パッケージ `fx-gain`。音量を変えるだけのエフェクト `example/basic/gain` と、複数の出力を持つノード `example/basic/split`)。
書き方は 3.1.1 (エフェクト)・3.2.2 (音源) と同じで、違いは次だけ。

1. クレートの `Cargo.toml` に `[lib] crate-type = ["cdylib"]`。依存は `ibgm-sdk` だけ (`ibgm-dsp` などの純粋な計算のクレートも可)。
2. `lib.rs` に `register` を書き、最後に 1 行 `ibgm_sdk::export_plugin!(register);`。`wasm32` でビルドしたときだけ、本体から呼ぶ関数が公開される
   (ネイティブのビルドには何も足さない。普通の Rust のテストはそのまま書ける)。
3. 名前は `作者名/プラグイン名/名前` (置くフォルダと同じ。違えばそのファイルは読まない)。
4. ビルド: `rustup target add wasm32-unknown-unknown` のあと `cargo build --release --target wasm32-unknown-unknown -p <クレート>`。
   できた `target/wasm32-unknown-unknown/release/<クレート>.wasm` を探索先の `plugins/{作者名}/{プラグイン名}/` に置く (ファイル名は自由)。
   探索先は順に `--plugin-dir DIR` (何回でも。書いた順) → カレントディレクトリの `plugins/` → 実行ファイルと同じ階層の `plugins/`
   (`--no-default-plugins` で後の 2 つを探さない)。手元で試すならカレントディレクトリの `plugins/`、配布物に同梱するなら実行ファイルの横の `plugins/`。
   同じ名前が複数の探索先にあるときの動作は未定義 (今は先に見つけたものを使う)。
   このリポジトリの見本と組み込みは `cargo xtask wasm` が作る (`crates/xtask`。Windows でも同じ手順。組み込みは 1 つ 1 ファイルで
   `plugins/builtin/{名前}/{名前}.wasm`、材料のハッシュは各 `.wasm` の横の `.src` も書き直す)。作者名の位置の `builtin` は組み込みの予約名で、
   使わないこと (4.1.32・4.1.34)。組み込みのプラグイン (`plugins-src/builtin/{名前}/`、1 プラグイン 1 クレート。4.1.35) も、この見本と同じ `register` + `export_plugin!` の書き方。
5. 1 つの `.wasm` に種類をいくつ入れてもよい (`register` で全部足す)。

```rust
use ibgm_sdk::{Ctx, Effect, EffectKind, Param, ParamDesc, ParamMap, Registry};

pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_effect(&Gain)?;
    r.add_node(&Split)
}
ibgm_sdk::export_plugin!(register);

struct Gain;
impl EffectKind for Gain {
    fn name(&self) -> &str { "example/basic/gain" }
    fn params(&self) -> &[ParamDesc] { &[ParamDesc { name: "gain", default: Param::Num(1.0) }] }
    fn create(&self, p: &ParamMap, _: f32) -> Result<Box<dyn Effect>, String> {
        Ok(Box::new(Run { gain: p.num("gain")? }))
    }
}
// impl Effect for Run { … } (3.1.1 と同じ)
```

譜面では `{type: example/basic/gain, gain: 0.5}`、オートメーションは組み込みと同じ `fx.<種類>.<名前>` で `param: fx.example/basic/gain.gain`。

**3 つの形** (どれも `Registry` に足す):

| 形 | trait | 入出力 | 使うとき |
|---|---|---|---|
| エフェクト | `EffectKind`・`Effect` | `audio` (ステレオ) → `audio`。`inputs()` で入力を 1 つまで足せる (ステレオの値 = `process` の `sc`、イベント = `Effect::event`) | ほとんどのエフェクト。comp は `sidechain`、duck・notepan は `triggers` |
| 音源 | `InstrumentKind`・`Instrument` | ノート → `audio` (ステレオ) | 音源 |
| ノード | `NodeKind`・`Node` | `inputs()`・`outputs()` で宣言した任意のポート | 複数の入出力が要るもの (M/S の分解、声に分けるもの、将来のオシレータ) |

- ポートの宣言 `PortDesc { name, ty, count, required }`: `ty` は `PortType::Value { channels: Stereo | Mono }` か `PortType::Events`、
  `count` (番号の長さ) は `Count::Fixed(n)` か `Count::Param("整数のパラメータの名前")` (`*` でつないだ積も書ける: `"voices*unison"`・`"voices*4"`。1〜65536。作った後は変わらない)。1 ノードの値のチャンネルの合計に上限は無い (2026-12-19 に撤廃。広い配線は本体がチャンクを短くしてメモリの予算に収める。docs/node_graph.md 5.4)。
  譜面の名前は、番号の長さが 1 なら `名前`、ほかは `名前[番号]` (入力 `in: {copy[1]: …}`、参照 `split.copy[1]`)。数値のパラメータは宣言しなくても入力ポートになる (オートメーション)。
- 遅れ: `Effect::latency`・`Instrument::latency`・`Node::latency` で、作った後は変わらない値を返す。本体が他の経路に同じだけの遅れを入れて揃え、
  `Ctx` (`ctx.frame` など) は遅れを引いた音楽の時刻で渡す。
- ノードの `run(io, ev)`: `io.ins` は値の入力のチャンネルを宣言の並び × 番号 × チャンネル (ステレオは l・r) に平らにしたもの、`io.outs` も同じ形で**書く**。
  `io.ev_in` は入力のイベントのポートごと、`io.ev_out` に出力のイベントを積む (位置はブロックの頭から)。`ev` は `Set` (オートメーション) と `Control` (32 ごと) で、
  その位置で区切って反映するのはノードの役目 (見本の `split` の `run`)。種 (`seed`) は譜面の中の位置から決まる。
- **bundle** (ノードの集まりのひな形。docs/node_graph.md 4.14): 同じプラグインの中のノードの種類を組み合わせ、譜面では 1 つのノードとして置ける。
  `register` で中のノード (とまとめたノード) を `add_node` した後に `r.add_bundle(&BUNDLE)?` を呼ぶ。見本は `plugins-src/example/basic` の `AMPS`:

  ```rust
  static AMPS: BundleDesc = BundleDesc {
      name: "example/basic/amps",
      params: GAIN,                      // 外から見えるパラメータ (同じ名前・型のものを中のノードへ配る)
      inputs: AUDIO,                     // 外向きの入力・出力 (番号の長さ 1)
      outputs: AUDIO,
      nodes: &[("a", "example/basic/amp"), ("mid", "example/basic/amp"), ("b", "example/basic/amp")],
      wires: &[("a:audio", "in:audio"), ("mid:audio", "a:audio"), ("b:audio", "mid:audio"), ("out:audio", "b:audio")],
      slots: &[Slot { port: "mid", node: "mid" }],   // 譜面の in.mid にノードを指すと、中の mid の代わりに入る
      fast: Some("example/basic/amp3"),             // 差し込み口が全部空なら、これ 1 つで描く (展開した形と 1 ビット同じ音にすること)
      inst_seed: false,                  // true なら音源として数え、中のノードの種を音源の式で作る (シンセの bundle 用。docs/node_graph.md 4.14)
  };
  ```

  - 中の ID に `in`・`out` は使えない。配線は (つなぐ先, 相手) で `中のID:ポート`・`out:外の出力`・`in:外の入力`。
  - まとめたノードの入力・出力の宣言は bundle と同じにする。展開した形と 1 ビット同じかは、`IBGM_EXPAND=1` で描いて比べて確かめる。
  - 種類の数に数えない (`ibgm_create` の番号を取らない)。マニフェストには `bundle`・`bnode`・`bwire`・`bslot`・`bfast`・`binst` の行で出る (SDK 0.4。`binst` は 0.5)。
  - 中の配線の相手が番号の長さ 1 でないポートなら、本体が番号ごとにつなぐ。つなぐ先のポートの長さが整数のパラメータ 1 つなら、本体がそのパラメータを相手の長さにする
    (差し込んだノードが声の数などを知る道)。差し込んだノードが宣言していない入力はつながない。
  - 組み込みの例はシンセの `synth/bundle` (`plugins-src/builtin/synth/src/split.rs`)。差し込み口 `osc`・`osc2`・`sub` に指すオシレータの口
    (入力 `notes`・`on`・`inc`・`base`・`duty`・`fm`・`gain`・`mod1`〜`mod4`、出力 `audio` = 声 × 4 本の内側のサンプル) は docs/osc_plugin.md 2.3。
    差し込むオシレータの見本は `example/basic/sine` (使う入力 `notes`・`on`・`inc`・`gain` だけを宣言する)。
- **表からオシレータを作る** (SDK の `ibgm_sdk::wt`。docs/osc_plugin.md 5 章、SDK 0.5.1): ウェーブテーブルのオシレータは、表を書くだけで作れる。
  ポート・声・ユニゾン・声の始まりの初期位相 (シンセと同じ式)・`on`・4 倍の出力・位置の均しは [`TableOsc`] が済ませる。見本は `plugins-src/example/tables`
  (`examples/plugins/example/tables/tables.wasm`。譜面では `type: example/tables/organ`):

  ```rust
  use ibgm_sdk::wt::{FRAMES, Table, TableOsc};
  static ORGAN: TableOsc = TableOsc::new("example/tables/organ", &[("organ", organ)]);   // 表は何個並べてもよい (パラメータ table で選ぶ)
  pub fn register(r: &mut Registry) -> Result<(), String> { r.add_node(&ORGAN) }
  fn organ() -> Table {
      // 倍音から: h[k − 1] に k 本目の (振幅, 位相)。波形は Σ 振幅 · sin(2π k t + 位相)
      Table::from_harmonics(FRAMES, |frame, h| { h[0] = (1.0, 0.0); h[1] = (frame as f32 / 63.0, 0.0); })
  }
  // 1 周期の波形から: Table::from_cycles(FRAMES, 16384, |frame, y| { /* y に 1 周期を書く */ })
  ```

  - 表 = フレーム (位置 0〜1 で移り変わる 1 周期) × 帯域制限の段 11 (倍音 1024・512・…・1 本)。フレームの数は 1 以上なら自由 (組み込みは 64)。
    フレームはそれぞれ段 0 のピークを 1 に揃え、直流は捨てる。`from_cycles` は FFT で倍音に分ける (角や段差のある波形は長さを 16384 程度にすると表の中の折り返しが −80 dB 程度)。
  - 読むとき (`Table::read(位置, 位相, 増分)`) は、いちばん高い倍音が内側のレートのナイキストを超えない段と次の段を増分で混ぜる。1 周期の中は 3 次、フレームの間は直線。
  - 表は使うときに初めて作り、全部の声で共有する。大きさは 1 つの表 (64 フレーム) で約 2.5 MiB。WASM の `.wasm` から読んだプラグインはインスタンス
    (= ノード) ごとにメモリが別なので、ノードごとに 1 回作る (使う表だけ)。Web 版 (静的リンク) では全部のノードで 1 つ。
  - ノードのパラメータは `table`・`position` (0〜1)・`fm` (シンセの `fm` 入力に掛ける倍率。既定 0)。変調の `osc1` (`mod1`) は `position` に足す。`mod2`〜`mod4` は使わない。
  - 自分で `NodeKind` を書くときも、`Table` と `start_phases` (ユニゾンの初期位相) は使える。
- 出力の検査 (NaN・無限大・±32 を超えたらそのブロックを無音) は組み込みでないものだけ。ノードは全部の出力を見て、1 つでも外れたらそのブロックの全部を無音にする。

**守られること (本体の扱い)**:

- プラグインには何も渡さない (インポート無し。WASI も無いので、ファイル・ネットワーク・時刻・乱数に触れない)。インポートのある `.wasm` は読まない。
- エフェクト・音源・ノード 1 つごとに別のインスタンス (メモリは 1 つ 64 MiB まで)。他のトラック・他のプラグインの状態は見えない。
- 1 回の呼び出しは約 1 秒まで (epoch。超えたらトラップ)。
- トラップ (パニック・範囲外のメモリ・時間切れ・メモリの上限) したら、そのエフェクト・音源・ノードはその後ずっと無音になり、標準エラーに 1 回だけ知らせる。
- SDK の版は `0.x` の間は minor まで本体と同じものだけ読む (違えば読み込みのエラー「SDK の版 … は使えません」。0.4 で作った `.wasm` は 0.5 の本体では読めないので作り直す)。
- 読み込みの規則は データ (4.1.9) と同じ: 探索先の中のシンボリックリンクを辿らない、フォルダ名の規則、1 ファイル 16 MiB まで、全探索先の yaml と合わせて 64 ファイルまで、
  同じ名前が複数あれば先に見つけたものを使い後のものは知らせる (エフェクトと、音源・ノードは別に数える。文書の上では未定義)、読めないものは `ファイル: 内容` を標準エラーと GUI の下端の赤い行に。

**境界 (ABI)**: `crates/sdk/src/guest.rs` の先頭の説明。要点:

| 関数 (ゲストが公開) | 役目 |
|---|---|
| `ibgm_init() -> u64` | 登録簿を作り、マニフェスト (下) の位置と長さを返す |
| `ibgm_alloc(n) -> ptr` | 本体が書くバッファ (パラメータ) |
| `ibgm_create(kind, sr, seed, pp, pn) -> u64` | 実行時のものを作る。最上位のビットが立っていれば成功で、下位 32 ビットが遅れ。ほかはエラー文の位置と長さ |
| `ibgm_io() -> ptr` | 入出力の `[f32; 4 × 256]` (l・r・サイドチェインの l・r) と、その後ろに出来事の欄 `[[u32; 8]; 1024]` |
| `ibgm_run(n, flags, nev)` | エフェクト・音源の描画はこれだけを呼ぶ。出来事 nev 個を挟みながら n (≤ 256) サンプルを `Effect::run`・`Instrument::run` に渡す |
| `ibgm_set(i, v)`・`ibgm_control(ctx)` | オートメーション・制御ブロックの頭 (出来事が欄に入らないときと、`run` を通らない呼び出し用) |
| `ibgm_process(n, flags, ctx, cframe)` | エフェクト (io の l・r をその場で) |
| `ibgm_note_on`・`ibgm_note_off`・`ibgm_render(n, flags, ctx, cframe)` | 音源 (io の l・r に書く)。エフェクトの `ibgm_note_on`・`ibgm_note_off` は `Effect::event` に届く |
| `ibgm_node_io() -> ptr` | ノードの置き場の位置 `[u32; 4]` (値の入力・値の出力・入力のイベント・出力のイベント)。ゲストが `create` の時に宣言から確保する |
| `ibgm_node_run(n, nev, nin) -> nout` | ノードの 1 ブロック。io の出来事の欄の nev 個 (`Set`・`Control`) と入力のイベント nin 個を渡し、出力のイベントの数を返す |

- 出来事 (`BlockEvent`) は `Set`・`Control`・`NoteOn`・`NoteOff` で、ブロックの頭からの位置つき。1 つ 8 語 (`[at, 種類, 中身 5 語, ポート]`。`guest::encode_event`)。
  ノードの入力・出力のイベントの 8 語目はポート × 番号の通し番号で、WASM のポートで受け渡せるのはノートオン・オフだけ (ほかは捨てる)。どの欄も 1 ブロック 1024 個まで (超えた分は捨てる。SDK 0.5 で 512 から。シンセのノードの数値のパラメータ約 80 個が入るように)。そのためノードの数値のパラメータは 127 個まで。
  本体は 32 サンプル (制御ブロック) ごとに `Set` (オートメーション) と `Control` を、その後にノートを並べる。ゲストの既定の `run` が
  出来事の位置で区切って `set`・`control`・`process` (`render`) を呼ぶので、エフェクト・音源の書き方は 32 ごとに呼ばれていたときと同じ。
- `ibgm_process`・`ibgm_render` の `flags` の 2 は「先に `control` を呼ぶ」。`run` を通らない呼び出し (出来事が 1024 を超えたとき) で、本体は `control` を次の `process`・`render` に載せて送る。
- マニフェストは 1 行 1 項目・タブ区切りの文字列 (`sdk 0.3.0` / `effect <名前>` / `instrument <名前>` / `node <名前>` /
  `param <名前> <num|int|bool|text|choice> <既定値> [選択肢…]` / `in <名前> <value2|value1|events> <番号の長さ|param:名前> [required]` / `out …` (node だけ))。
  本体はこれで `ParamDesc`・`PortDesc` を作るので、譜面の検査・書き出し・オートメーションの番号はネイティブと同じ道を通る。
- パラメータは `params()` の並びで、型の 1 バイトと値 (f32・i64 はリトルエンディアン、文字列は長さ + UTF-8)。
- 繋ぎ方 (`TransitionKind`) は WASM にはまだできない (4.6)。オシレータ (`OscKind`) は単独では登録しない (シンセの中の部品。4.1.30)。

---

## 4. 段階の計画

### 4.1 段の一覧

各段は単独で main に入れられる大きさにする。
「移動だけのコミット」と「中身の変更のコミット」を分ける (crate_split.md 4 章と同じ)。

| 段 | 内容 | 動かすファイル / 新しいクレート | 量 | リスク |
|---|---|---|---|---|
| 0 | **(済)** 基準を取る (4.2 の `scripts/baseline.sh`) | 新規 `scripts/baseline.sh` | 小 | なし |
| 1 | **(済)** **`Genre` を開く**: 譜面の `genre:` を名前 (`GenreId`) に。compose の中は今の enum を「組み込みジャンル」として残し、境界で変換。`ui.rs` のトグルを `Vec<bool>` に、再開ファイルは名前のまま | score.rs・engine.rs・dj.rs (`Song::genre`)・ui.rs・resume.rs・main.rs | 小〜中 | 譜面の書き出しの綴りが変わらないこと (serde の名前と同じ文字列) |
| 2 (2a 済) | **エフェクト**: `EffectKind`・`Effect`・`Registry` を `ibgm-sdk` に、`FxSpec::Plugin`・手書きの `Deserialize`。最初のプラグイン `hardclip` を `crates/plugins/fx-hardclip` に (第三者と同じ形で、本体のソースを触らずに) | fx.rs・render.rs (900〜935)・新規 `crates/sdk`・`crates/dsp` | 中 | `Deserialize` の手書きで、既存のエラーメッセージ (`deny_unknown_fields`) が変わる |
| 2b | 組み込みの 17 種を trait で `ibgm-fx` へ (案 E2。決定 8 で行う。順番と確かめ方は 4.1.2) | fx.rs → `crates/fx`、作曲側の `FxSpec` の利用約 40 か所 | 中 | YAML のフィールド順 |
| 3a | **(済、形は 4.1.9: 組み込みはコードのまま、データは保存先の `plugins/` から)** **プリセットをデータに**: 107 種を `presets/*.yaml` に書き出し、往復のテスト → 切り替え。`preset:` を名前に | synth.rs (134〜250・486〜1686 を削除)、新規 `crates/core/presets/` | 中 | 往復のずれ (テストで全種を検査) |
| 3b | **(済、4.1.9)** **キットをデータに**: `KitDef` と `kits/*.yaml` | synth.rs (1817〜1980・2947〜3080) | 小〜中 | ゲートとチップの三角波のフラグ化 |
| 3c | **(済、4.1.7・4.1.8・4.1.10)** **音源の trait**: `InstrumentKind`・`Instrument`、イベントで区切るブロック描画。**オシレータの trait** (決定 7、3.2.1: 最初にボイスのループを組み替えて計測し、組み込みの 10 種を trait へ)。最初のプラグイン `fm4` | render.rs (1010〜1040)・synth.rs (`Inst`・`Wave`・`osc`・`Synth::next`)・新規 `crates/plugins/inst-fm4` | 中〜大 | 組み込みの経路の速さ (`bench` の実時間比、落ち 3% まで) と PCM の一致 |
| 4a | **(済、4.1.12)** **作曲の登録簿と `GenreDef` (スカラー)**: テンポ・スケール・系統・音量の補正・曲名の重み・種の塩を `GenreDef` へ。`next_genre` は登録簿を回す | compose.rs (`family`・`bpm_range`・`scales`・`mood_scales`・`master_volume`・`mixed_seed`)・title.rs | 中 | 列挙順・種の塩 (1.5) |
| 4b | **(4f へ繰り延べ、4.1.12)** **データの部品の登録**: 旋律の語法・動きの型・ベースの型・刻み・進行・上物・層・チェーンの型を名前で登録 (中身は動かさない) | melody.rs・rhythm.rs・compose.rs (`PATTERNS`・`progs`)・uppers.rs・lead_layers.rs・chains.rs | 中 | なし (登録するだけ) |
| 4c | **(済、4.1.13〜4.1.15)** **41 の表を `GenreTables`・`PartChoices` に**: 1 コミット 1 関数で `match g` を表の参照に置き換える | form.rs・harmony.rs・rhythm.rs・sound.rs・ending.rs・chains.rs・lead_layers.rs | **大** | 抽選の順番 (3.4.2)。関数ごとにバイト一致 |
| 4d | **`==`・`matches!`・`family()` の 129 か所をフラグに** (`dance_section` が中心) | compose.rs・sound.rs・form.rs・vary.rs・expression.rs・transition.rs | **大** | 「その他」に落ちていた既定の取り違え |
| 4e | **ジャンルのモジュールを揃える**: `sound/<ジャンル>.rs` に `GenreDef` とフックを置き、`crates/compose/src/genres/` へ (移動だけのコミット)。後処理を部品に | sound/*.rs → genres/*.rs | 中 | 並行する作曲の作業との衝突 |
| 4f | **データのジャンルの読み込み** (`genres/*.yaml`) と適合テスト (2.3) | 新規 `crates/conformance` | 中 | |
| 5 | **新ジャンル 3 つ** (4.3) | 各ジャンルのデータとモジュール | 中 × 3 | |
| 6 | **DJ**: 案 D1 (データのトランジション + 動きの部品)。表示名・USAGE を登録簿から | dj.rs (339〜430・641〜1110・1601〜1820)・ui.rs:51・main.rs:20 | 中〜大 | 自動選択の結果が変わらないこと (組み込み 7 種の並びと重みを固定) |

- 段 4c・4d は「1 つの関数 = 1 コミット」で進め、毎回 4.2 の確認を流す。
- 段 4 が終わると、ジャンルを 1 つ足すときに触る場所は次の 3 つになる (見込み):
  - `genres/<ジャンル>.{rs,yaml}`
  - 新しい部品があればその登録
  - プリセット・キットのデータ
- 横断のテストは登録簿を回すので、テストの分岐 (今は psytrance で 7 ファイル) は、ジャンル固有のテスト 1 つに減る見込み。

#### 4.1.1 段 0・1 の実施の記録 (2026-12-13)

- 段 0: `scripts/baseline.sh` (4.2)。`ibgm-sdk` の空のクレートは作らない (中身が入る段 2 で作る)。
- 段 1 の結果:
  - `ibgm-core` の `Score::genre` は `GenreId` (名前)。`Genre` の enum・一覧・表示名・`FromStr` は core から無くなった。
  - 登録簿は `crates/compose-std/src/compose/genre.rs` の静的な表 `BUILTIN` (`GenreDef { id, label, aliases, genre }`) と
    `genres()`・`find_genre`・`parse_genre`・`genre_label`・`genre_names`。
  - `Genre` の enum は同じファイルに移した (作曲の中の分岐の実体。enum の番号 = 種の塩は不変)。
    `GENRES` (作曲の中とテストが回す組み込みジャンルの一覧) は表から const で作るので、表と別に並びを書く場所は無い。
  - GUI のトグルは `Vec<bool>` (登録簿の数)、CLI の `--genre`・使い方の一覧・再開ファイルは登録簿から引く。
  - `Song`・エンジンの状態・供給設定 (`SupplyOptions::genres`)・`Endless::next` は `GenreId` で受け渡す。
    `After::genre`・`Fingerprint::genre` も `GenreId` (別名は正規の名前に直して持つ)。
  - 作曲の入口 (`generate`・`next_genre`・`bpm_range`) は enum のまま。CLI の `generate`・`bench` は登録簿の項目の `genre` を渡す。
- 確認: `scripts/baseline.sh compare` が各コミットで一致 (譜面・PCM・mix、256 ファイル)。
  `play --genre pianohouse,outrun,peaktime --seed 1 --stop-after 3` の保存した譜面 5 曲が変更前のバイナリと一致。
  変更前のバイナリで作った保存先を `--resume` で読めること (別名・登録簿に無い名前を手で書き足した `genres:` を含む)。
  `bench` の実時間比は揺れの範囲で変わらない (同じ条件で続けて 1 回ずつ)。
- **計画 (表の段 1) から変えた点と理由**:
  1. `GenreId` は `&'static str` を包んだ `Copy` の型にした (`String` ではなく)。`Song`・状態・`After` などがジャンルをコピーして
     持ち回っているので、`Copy` のままなら呼び出し側の書き換えが型の名前だけで済む。読んだ名前は名前ごとに 1 回だけ確保する
     (`GenreId::intern`。種類はジャンルの数だけ)。
  2. 譜面を読むときに別名を正規の名前に直さない (書いた綴りのまま持ち、同じ綴りで書き出す)。core は登録簿を知らないため
     (1.5 の「serde には文脈が無い」)。正規化は登録簿を引く側 (`find_genre`・`After::of`・`Fingerprint::of`・GUI のトグル) で行う。
     作曲が書き出す譜面は正規の名前なので、出力は変わらない。
  3. **登録簿に無いジャンル名の譜面も読める** (以前は読み込みのエラー)。1.5 の「譜面を鳴らすのに作曲のプラグインは要らない」の実装。
     再開ファイルの `genres:` に登録簿に無い名前があっても読め、GUI のトグルでは無視する (以前はファイル全体が読めず、普通の起動になった)。
     `resume::tests::broken_or_missing_file_is_an_error_not_a_panic` をこれに合わせて直した。
  4. 登録簿は `ibgm-sdk` ではなく `ibgm-compose` に置いた。ジャンルの中身 (作曲) を持つのが compose で、SDK のクレートは段 2 で作るため。
     段 4a で `GenreDef` にテンポ域などを足し、段 4f でデータのジャンルを足すときに、型を SDK へ移すかを決める。
  5. 作曲の入口を `GenreId` にしなかった。`generate` などを呼ぶテストが数百か所あり、段 1 では作曲を動かさない約束なので、
     名前 → enum の変換は登録簿の項目 (`GenreDef::genre`) か `Genre::of` で呼び出し側が行う。段 4a で入口を登録簿の項目に変える。

#### 4.1.2 段 2a の実施の記録 (2026-12-13)

**入ったもの**:

- `crates/sdk` (`ibgm-sdk`、依存なし): `SDK_VERSION`・`CTRL`・`MAX_BLOCK`・`Ctx`・`Param`・`ParamDesc`・`Value`・`ParamMap`・`Source`・
  `EffectKind`・`Effect`・`Registry`。
- `crates/plugins/fx-hardclip` (`fx-hardclip`、依存は `ibgm-sdk` だけ): `hardclip` (drive・ceiling・bias・mix)。
- `ibgm-core`: `FxSpec::Plugin(PluginFx)`、`FxSpec` の手書きの `Deserialize` / `Serialize`、大域の登録簿 `fx::registry()`、
  実行時の `Fx` がプラグインを `Box<dyn Effect>` で持つ。`render::Ctx` は SDK の `Ctx` の再公開 (同じ型)。
- 既存の作曲は `hardclip` を使わない (出力は変わらない)。

**trait の形** (`crates/sdk/src/lib.rs`):

```rust
pub trait EffectKind: Send + Sync {
    fn name(&self) -> &str;
    fn params(&self) -> &[ParamDesc];
    fn source(&self) -> Source { Source::None }        // None / Signal (サイドチェインの信号) / Notes (ノートの開始位置)
    fn create(&self, p: &ParamMap, sr: f32, triggers: Vec<u64>) -> Result<Box<dyn Effect>, String>;
}
pub trait Effect: Send {
    fn set(&mut self, index: usize, v: f32);            // オートメーション (params() の番号、Num のものだけ)
    fn control(&mut self, _ctx: &Ctx) {}                // CTRL (32) サンプルごと
    fn process(&mut self, l: &mut [f32], r: &mut [f32], sc: Option<[&[f32]; 2]>, ctx: &Ctx); // ≤ MAX_BLOCK、制御ブロックをまたがない
}
pub struct Ctx { pub sr: f32, pub spb: f32, pub beat: f64, pub frame: u64 }
pub struct ParamDesc { pub name: &'static str, pub default: Param }
pub enum Param { Num(f32), Int(i64), Bool(bool), Text(&'static str), Choice(&'static str, &'static [&'static str]) }
pub struct ParamMap(pub Vec<(&'static str, Value)>);   // params() の全項目を、その並びで、既定値を埋めて渡す
pub struct Registry { /* Vec<&'static dyn EffectKind> */ }  // add_effect (二重登録はエラー)・effect(name)・effects()
```

17 種から洗い出した要件と、それを受ける場所:

| 要件 | 使う種類 | 受ける場所 |
|---|---|---|
| 状態 (遅延線・フィルタ・包絡・乱数) | ほぼ全部 | `Effect` の実装が持つ (`create` で確保) |
| 制御レートの係数・LFO の更新 | filter・eq・reverb・autopan・duck・comp・chorus・flanger・phaser・tremolo | `control(&Ctx)` |
| テンポ同期 (拍位置・1 拍の長さ) | autopan・duck・delay・chorus / flanger / phaser / tremolo の `sync` | `Ctx::beat`・`Ctx::spb` |
| 制御ブロックの中の位置 (LFO の補間) | flanger・phaser・tremolo・chorus (sync) | `Ctx::frame % CTRL` |
| サンプル位置 (トリガーとの比較) | duck・notepan | `Ctx::frame` + ブロック内の番号 |
| サイドチェインの信号 | comp | `Source::Signal` → `process` の `sc` |
| 他トラックのノートの開始位置 | duck・notepan | `Source::Notes` → `create` の `triggers` |
| ステレオ (左右の相互作用) | width・haas・delay (pingpong)・reverb・autopan・notepan | `process` が l・r を同時に受け取る |
| オートメーション | 17 種の数値のパラメータ | `set(番号, 値)` (反映は次の `control`。今の `FxSpec::set` → `control` と同じ順) |
| 数値以外のパラメータ | filter の mode・LFO の wave・notepan の mode (選択肢)、delay の pingpong (真偽)、phaser の stages (整数)、comp / duck / notepan の source (文字列) | `Param::{Choice, Bool, Int, Text}` |

**計画 (3.1 の案 E1・表の段 2) から変えた点と理由**:

1. **`Effect::set` は名前ではなく `params()` の番号**。本体は譜面を読むときに名前を検証して番号に直す。WASM の境界を文字列が毎回渡らない。
   失敗を返さない (`bool` を返さない): 検証は本体が `ParamDesc` で済ませる。
2. **`triggers` は `create` で 1 回渡す** (案の `FxIo` の `triggers` を毎回渡す形にしない)。ノートの位置は描画の前に全部決まっていて、
   WASM へ移るとき毎回コピーしないで済む。サイドチェインの信号だけ `process` の引数 (`sc`)。`FxIo` の構造体は作らなかった (引数 1 つ)。
3. **`uses_source() -> bool` ではなく `source() -> Source`** (`None` / `Signal` / `Notes`)。comp (信号) と duck・notepan (ノート) で、本体の配線が違うため。
   参照先は `Text` のパラメータ `source` に書く約束。空のときの扱いは `Signal` = 自分の入力、`Notes` = 自分のトラック (マスターではエラー)。
4. **`process` のブロックは長さ可変 (`MAX_BLOCK` = 256 以下)、制御ブロック (`CTRL` = 32) をまたがない** (決定 12。オシレータの 3.2.1 (b) と同じ考え方)。
   本体はいま 32 以下で呼ぶ。呼び出しの単位を広げるときも、制御レートは 32 のまま (`control` は 32 ごと) にできる形。
5. **`ParamDesc` は名前と既定値 (型) だけ**。範囲・単位は入れなかった (今の 17 種は範囲を処理の中で丸めていて、読み込みでは検査していない。
   GUI・一覧で要るようになったら足す)。`Param::Int` は phaser の `stages` (書き出しが `4` で `4.0` にならないこと) のため。
6. **登録簿は大域** (`fx::registry()`、`LazyLock`)。段 1 の `compose::genres` (静的な表) と同じく、どこからでも引ける。
   理由: 譜面の `Deserialize` に文脈を渡せない (1.5「serde には文脈が無い」)。明示的に渡す形だと `Score::from_yaml` の全呼び出し
   (テスト・CLI・再開・DJ) に登録簿を通すことになる。登録の内容は組み込み (コンパイル時に決まる) なので、大域でも決定性は変わらない。
   プラグインの名前が組み込みの 17 種と同じなら、登録簿を作るときにパニックする (組み込み式の間はテストで必ず見つかる)。
7. **`ibgm-dsp` はまだ作らない**。`hardclip` は部品を使わない。段 2b で組み込みを移すとき (`Svf`・`Lfo`・`read_frac`・`rand`・`Biquad` が要る) に作る。
8. **`SDK_VERSION` の申告と照合はまだしない**。組み込み式では、SDK の版が合わないプラグインは型が合わずコンパイルが通らない。
   WASM の段でマニフェストに書かせて照合する。
9. **プラグインの出力の検査 (2.3 の NaN・過大な値) はまだ入れていない**。組み込み式の間は普通の依存と同じ信頼。WASM の段で入れる。
10. ワークスペースの `members` を `crates/*` から列挙に変えた (`crates/plugins` 自体はクレートではないので、`crates/*` が拾うとエラーになる)。

**譜面の読み込み**:

- `FxSpec` の `Deserialize` を手書きにした。項目を一度溜め (`Raw`、serde の内部タグ付き enum と同じく `deserialize_any` で読む)、
  `type:` が組み込みの 17 種なら今までの構造体 (`deny_unknown_fields` の derive) で、それ以外は登録簿で引いて `ParamDesc` で検証する。
- 書き出しは、組み込みは今までと同じ derive (タグ付き enum を参照で作り直したもの)、プラグインは `type:` + 既定値と違うパラメータを `params()` の順。
- エラー文言の変化 (決定 9): 文言は同じで、列が項目の先頭から末尾に変わった。知らない種類の一覧にプラグインの名前が加わった。

| 書き間違い | 前 | 後 |
|---|---|---|
| ``{type: filter, mode: hp, cutof: 200.0}`` | ``line 415 column 5: unknown field `cutof`, expected one of `mode`, `cutoff`, `reso` `` | ``line 415 column 30:`` (以下同じ) |
| ``{type: filtr, …}`` | ``line 415 column 6: unknown variant `filtr`, expected one of `filter`, …, `notepan` `` | ``line 415 column 5:`` (以下同じで、一覧の末尾に `` `hardclip` ``) |
| ``{type: filter, cutoff: abc}`` | ``line 415 column 5: invalid type: string "abc", expected f32`` | ``line 415 column 30:`` (以下同じ) |
| ``{type: hardclip, driv: 2}`` | (なし) | ``line 415 column 5: unknown field `driv`, expected one of `drive`, `ceiling`, `bias`, `mix` `` |

**確認**: `scripts/baseline.sh compare` が一致 (256 ファイル)。`bench` の実時間比は変更前と交互に 2 回ずつで揺れの範囲。
`cargo check --release --target x86_64-pc-windows-msvc` が通る。

**段 2b (組み込み 17 種の移行) の順番の案**:

0. 準備: `crates/dsp` (`ibgm-dsp`) を作り、`Svf`・`FilterMode`・`Lfo`・`LfoWave`・`read_frac`・`rand`・`flush`・`Biquad`・`db_to_lin` を移す (移動だけのコミット)。
   synth.rs も同じものを使うので、`ibgm-core` → `ibgm-dsp` の依存にする。`ibgm-fx` (移した 17 種) → `ibgm-sdk`・`ibgm-dsp`。
1. 状態の無い数値だけのもの: `width`・`drive`。
2. 単純な状態と選択肢: `crush`・`ringmod` (wave)・`haas`・`autopan` (`Ctx::beat`)。
3. フィルタ: `filter` (選択肢 mode)・`eq` (係数のキャッシュは `set` で汚れの印を立てる形に)。
4. LFO: `tremolo`・`chorus`・`flanger`・`phaser` (`Int` の stages)。
5. 空間: `delay` (真偽 pingpong、`Ctx::spb`)・`reverb`。
6. 他トラックの参照: `comp` (`Signal`)・`notepan` (`Notes`)・`duck` (`Notes`)。
7. 最後に `FxSpec` の enum と `Fx` の `State` を消す。作曲側 (約 40 か所) と DJ (dj.rs の `new_fx`) が型付きの構造体を使っているので、
   `ibgm-fx` が構造体を公開して `FxSpec` 相当の型付きの組み立てを残すか、名前とパラメータで組み立てる形に直すかをここで決める。

**1 種ずつの確かめ方**:

- 移す前の実装を一時的にテストの中に残し、同じ入力 (ノイズ・サイン、オートメーションで全部の数値パラメータを動かす、ブロックの長さを 1〜32 でばらす) で
  新旧の PCM がビット一致することを確かめる (その種類を移したコミットで足し、enum を消すときに消す)。
- `scripts/baseline.sh compare` (256 ファイル)。17 種はどれも基準の入力 (`examples/` の手書きの譜面と作曲の出力) で使われている
  (`fx_showcase.yaml` に無い filter・autopan・width・duck も、作曲の出力と他の手本で使われている)。
- 譜面の YAML の往復 (書き出しの順・既定値の省略) は baseline の譜面の比較と `yaml_roundtrip` で見る。
- `bench` の実時間比 (揺れの範囲を超えて落ちないこと)。

**ビット一致を保ちにくいところ (懸念)**:

- `duck` の `source` が空のとき: 今は「トリガー無し (ダッキングしない)」、`Source::Notes` の約束では「自分のトラック」。
  作曲は空にしないが、譜面に書けるので、duck だけ今の扱いを保つ (例えば既定値 `kick` のまま空を「参照しない」と読む) か、変わることを書いて入れる。
- `eq` の係数のキャッシュ (`prev` と比べて変わったときだけ計算) を汚れの印に替えると、`set` で同じ値を書いたときにも計算し直す。
  係数は同じ値になるので PCM は変わらないはずだが、計算の回数が増える分の速さを `bench` で見る。
- `phaser` の `stages` (u32) は `Param::Int` で書き出しの綴りが変わらないこと。`notepan` の乱数 (`rand` の種 `0x2545_f491`) と
  `comp` の検出 (`key` の添字) は、ブロックの区切りに依らない実装のまま移す。
- 型付きの構造体を使う作曲側と DJ の書き換え (7) は量が多い。PCM ではなく譜面の綴りがずれやすい (`serialize_non_default!` の順と `ParamDesc` の順)。

#### 4.1.3 段 2b の実施の記録 (2026-12-13、区切り A: 手順 0〜2)

- 手順 0: `crates/dsp` (`ibgm-dsp`、依存は `ibgm-sdk`・serde) に `FilterMode`・`LfoWave`・`Svf`・`Lfo`・`rand`・`read_frac` を移した (移動だけ)。
  synth は再公開するので、作曲側・DJ のパスは変わらない。クレートをまたいでも今と同じくインライン化されるよう、`Svf::set`・`Lfo::control` に `#[inline]`。
  - **移したのは音源とエフェクトの両方が使う部品だけ**。案に書いた `flush`・`Biquad`・`db_to_lin` はエフェクトしか使わないので、
    `ibgm-fx` に移す種類と一緒に移す (区切り B・C)。SDK に入れなかったのは、部品の中身 (計算の順番) が PCM を決め、
    直すたびに SDK の版を上げることになるため。SDK は trait と型だけに保つ。
- 手順 1・2: `crates/fx` (`ibgm-fx`、依存は `ibgm-sdk`・`ibgm-dsp` だけ) に drive・crush・autopan・width・ringmod・haas の `EffectKind` を書いた。
  - 譜面の型付きの構造体 (`FxSpec::Drive(Drive)` など) は残す (YAML の綴り・作曲側のコードは不変。構造体を消すのは手順 7)。
    実行時は、構造体のフィールド (`fx_params!` が作る `values()`) を `ParamDesc` の並びの `ParamMap` にして `create` する (`FxSpec::kind`・`param_map`)。
  - `Fx` は trait の種類を覚え、オートメーションは `FxSpec::set` (構造体) と `Effect::set` (番号) の両方に書く。
  - 組み込みの種類はまだ登録簿 (`fx::registry`) に入れない (`ibgm_fx::kind(name)` で引く)。登録簿に入れるのは enum を消す手順 7。
- 確かめ方: 一時テスト `migrated_fx_match_legacy` (コミット 797bbf9 にだけある) で、新旧の実装に同じ入力 (ステレオのノイズ + サイン 3 秒、
  全部の数値パラメータを直線でオートメーション、途中で 120 → 150 bpm、ブロックの長さを新旧で別々に 1〜32 でばらす) を通し、PCM のビット一致を確かめてから旧実装を消した。
  テストが違いを検出できることは、ringmod の位相の増分を 1e-7 だけずらして失敗することで確かめた。
- 残した検査: `builtin_kinds_match_typed_params` (trait に移した種類の `ParamDesc` が構造体と同じ並び・既定値で、数値のパラメータとオートメーションできる名前が一致)。

#### 4.1.4 段 2b の実施の記録 (区切り B: 手順 3〜5)

- `ibgm-fx` に filter・eq (`filter.rs`、`Biquad` も)、chorus・flanger・phaser・tremolo (`modulation.rs`)、delay・reverb (`space.rs`、`Freeverb` も) を移した。
  エフェクトしか使わない `flush`・`Biquad`・`Freeverb` は dsp ではなく `ibgm-fx` に置いた。LFO の補間 (`ends`・`lerp`) は `ibgm-fx` の中で共有。
- eq は「係数を計算したときのパラメータ (12 個の数値) と比べ、変わったときだけ計算し直す」を保った (今の `prev` と同じ比較。NaN も今と同じく毎回計算)。
- phaser の `stages` は `Param::Int` (書き出しは `4` のまま)。delay の `pingpong` は `Param::Bool`、filter の `mode` と LFO の `wave` は `Param::Choice`。
  SDK に `ParamMap::{int, flag}`、dsp に `FilterMode::{ALL, NAMES, from_name}` を足した。
- **DJ のミキサーの変更**: フィルタのカットオフと送りの wet のオートメーションを `f.spec.set(..)` から `Fx::set` に替えた。
  `spec` だけを書き換えると trait の中の値に届かないため (組み込みが enum だったときは `spec` を直接読んでいた)。出力は同じ (baseline の mix 14 本が一致)。
- 確かめ方は区切り A と同じ (一時テストは 1b5321d にだけある)。8 種 26 通り: 既定値、全部の数値パラメータのオートメーション (範囲外の値を含む)、
  filter の mode 4 種、eq の全バンドと係数のキャッシュが効く場合、phaser の stages 0・12・40、delay の pingpong 無しと範囲外の time、
  reverb の dry 0 と predelay の上限。全部ビット一致。phaser の LFO の補間を 1 サンプルずらすと失敗することを確かめた。
- 気づいたこと (変えていない): YAML の `mode: off` は真偽値 (false) と読まれ、filter の mode としてはエラーになる (`mode: "off"` なら読める)。
  移す前から同じ (serde の内部タグ付き enum も `deserialize_any` で読むため)。

#### 4.1.5 段 2b の実施の記録 (区切り C: 手順 6・7)

- 手順 6: comp・duck・notepan を `ibgm-fx` の `sidechain.rs` に移した (`db_to_lin`・コンプの静特性も)。
  - **SDK の変更**: `Source::Notes` を `Notes { self_if_empty: bool }` にした。`source` が空のとき、notepan は自分のトラック (`true`、マスターではエラー)、
    duck は参照しない (`false`。今の「ダッキングしない」を保つ)。comp は `Signal` (空なら自分の入力で検出)。
  - 本体の `build_fx` は種類の `Source` だけで配線する (comp・duck・notepan の名前での分岐を無くした)。エラー文言は変わらない。
  - 確かめ方は区切り A・B と同じ (一時テストは cce4cd5 にだけある)。3 種 9 通り × トリガーあり (不規則な間隔・同じ位置・ブロックの境目) となし、
    comp はサイドチェインあり・なし。全部ビット一致。duck のトリガーの比較を `<=` から `<` に変えると失敗することを確かめた。
- 手順 7:
  - **実行時の enum の分岐を消した**。`Fx` は種類 (`&'static dyn EffectKind`) と `Box<dyn Effect>` だけを持ち、組み込みもプラグインも同じ道を通る。
    `fx.rs` から `State`・各種の処理・`Biquad`・`Freeverb`・コンプの部品が無くなった (残るのは譜面の型・読み書き・登録簿・`BandLimit`・`Limiter`)。
  - **組み込みの 17 種を登録簿に入れた** (`ibgm_fx::register`。第三者の `register` と同じ形)。登録順は譜面のエラーの一覧の順で、文言は変わらない。
    組み込みとプラグインの名前の重なりは、登録簿の二重登録のエラーで見つかる (前の段の専用の検査は消した)。
  - **型付きの構造体 (`FxSpec::Drive(Drive)` など) は「譜面の型」として残した**。理由:
    - 作曲側は約 40 か所で構造体のフィールドを読み書きしている (`d.time == 1.5`、`r.mix = …`、`FxSpec::Reverb(_) => Some(r.size)` など)。
      名前とパラメータの表に直すと、型の検査が無くなり読みにくくなる。テスト (約 30 か所) も同じ。
    - YAML の綴り・並び・既定値の省略は、構造体の derive (`serialize_non_default!`・`deny_unknown_fields`) がそのまま保証している。
      `ParamDesc` で書き出す形に替えると、組み込みの全譜面の綴りを比べ直すことになり、得るものが無い。
    - 第三者の道 (`FxSpec::Plugin`、`ParamDesc` で検証・書き出し) は、構造体が無くても通ることを hardclip で確かめている。
    - 構造体と `ParamDesc` のずれ (並び・既定値・オートメーションできる名前) は `builtin_kinds_match_typed_params` が 17 種で検査する。
    - 代わりに、組み込みを 1 つ足すときは、構造体 (`fx_params!`)・`fx_spec_dispatch!` の 1 行・`params!` と、`ibgm-fx` の実装の両方を書く。
      作曲から型付きで使わない種類なら、第三者と同じくプラグインとして足せばよい (構造体は要らない)。
  - 作曲側と DJ の書き換えは要らなかった (構造体を残したため)。DJ は区切り B で `Fx::set` に替えたまま。
- **プラグインの出力の検査** (2.3): `FxSpec::Plugin` (第三者) の `Fx` だけ、処理のあとにブロックの値を見て、NaN・無限大・±32 (+30 dBFS) を超える値があれば
  そのブロックを無音にし、最初の 1 回だけ標準エラーに種類の名前を出す。組み込みは検査しない (今の曲は検査を通らないので `bench` に響かない)。
  テスト `plugin_output_is_guarded`。

#### 4.1.6 段 2 のまとめ (第三者がエフェクトを足す手順)

- 公開面は `ibgm-sdk` (依存なし): `EffectKind`・`Effect`・`Ctx`・`CTRL`・`MAX_BLOCK`・`Param`・`ParamDesc`・`Value`・`ParamMap`・`Source`・`Registry`・`SDK_VERSION`。
  共有の部品は任意で `ibgm-dsp` (`Svf`・`Lfo`・`LfoWave`・`FilterMode`・`read_frac`・`rand`)。
- 足す手順 (3.1.1): クレートを作り `EffectKind` と `Effect` を書く → `register` を公開する → 本体のワークスペースに足し、`fx::registry()` に 1 行
  → 譜面で `{type: 作者/名前, …}`。本体のほかのソースは触らない。読み込みの検証・書き出し (既定値の省略)・オートメーション (`fx.<名前>.<パラメータ>`)・
  他トラックの参照 (`Source`)・出力の検査は本体が受け持つ。
- 組み込みの 17 種も同じ trait で書かれ (`crates/fx`)、同じ登録簿・同じ `Fx` を通る。違いは、譜面の型付きの構造体を持つこと (作曲が使うため) と、出力の検査をしないことだけ。
- 速さ: 呼び出しは制御ブロック (32 サンプル) ごとに 1 回の動的ディスパッチ。`bench` の実時間比は段 2 の前後で落ちていない。
- 残っていること: `ParamDesc` の範囲・単位、`SDK_VERSION` の照合、実行時の読み込み (WASM の段)、適合テスト (2.3) の配布。

#### 4.1.7 段 3 の実施の記録 (区切り A-1: オシレータの trait と、呼び出しの単位の実測)

段 3 の区切り (ユーザーの指示): (A) オシレータ / 音源の trait と実測 → (B) プリセット・キットのデータ化 → (C) `fm4`。
(A) は 2 つに分けた: **A-1 = オシレータ** (この記録)、**A-2 = 音源 (`Synth`・`Drum`) の trait** (残り)。

**入ったもの**:

- `ibgm-sdk`: `OscKind`・`Osc`・`OscIn`・`MAX_UNISON`、`Registry::{add_osc, osc}`。
- `crates/osc` (`ibgm-osc`、依存は `ibgm-sdk`・`ibgm-dsp` だけ): 組み込みの 10 種 (sine・saw・square・pulse・triangle・noise・lfsr・fm・ks・tri4)。
  登録簿 (`fx::registry()`) に組み込みのエフェクトの次に入る。
- `ibgm-core` の `synth.rs` から `osc()`・`blep`・`Wave` の `match`・ボイスの位相・FM・LFSR・KS の状態が無くなった。
  `Wave` の enum は「譜面の型」として残す (段 2 の型付きの構造体と同じ判断。YAML の綴りは不変。`Wave::name` が登録簿の名前)。
- シンセはブロックで描く (`Synth::render`)。レンダラは音源をノートのイベントの位置で区切って呼ぶ (`TrackRt::process`)。
  ドラムはまだ 1 サンプルずつ (`Inst::render` の中で回す。A-2 で trait に移す)。

**trait の形** (`crates/sdk/src/lib.rs`。3.2.1 の (b) の形):

```rust
pub trait OscKind: Send + Sync {
    fn name(&self) -> &str;                       // 譜面の osc: / osc2: / sub_wave: の名前
    fn params(&self) -> &[ParamDesc] { &[] }      // 種類のパラメータ (シンセの数値のプロパティの名前。fm は fm_ratio、ks は ks_damp)
    fn create(&self, sr: f32) -> Box<dyn Osc>;    // 1 ボイスぶん
}
pub trait Osc: Send {
    fn start(&mut self, phase: &[f32], seed: u32);   // 鳴っていないボイスへの割り当て (ユニゾンの初期位相、ボイスの乱数の種)
    fn trigger(&mut self, _seed: u32) {}             // 発音ごと (ks のディレイループを満たす)
    fn render(&mut self, l: &mut [f32], r: &mut [f32], m: &OscIn);  // l・r に書く (長さ ≤ MAX_BLOCK)
}
pub struct OscIn<'a> {
    pub unison: usize,
    pub inc: &'a [f32],     // サンプルごと・ユニゾンごとの位相の増分 (inc[s * unison + i])
    pub base: &'a [f32],    // 基音の増分 (fm のモジュレータ・ks の遅延)
    pub duty: &'a [f32],
    pub stepped: bool,      // duty の変化を 1 本目の周期の頭で反映する (pw_steps)
    pub fm: &'a [f32],      // FM の変調指数
    pub gain: &'a [[f32; 2]],  // ユニゾンごとの左右の音量
    pub params: &'a [f32],  // params() の値 (呼び出しの間は一定)
}
```

- **変調はサンプルごとのバッファ** (長さ可変 ≤ 256)。本体はいま制御ブロック (32) 以下で呼び、バッファは一定の値で埋める。
  呼び出しを 256 に広げても trait は変わらない (本体が 8 制御ブロックぶんの値を並べて渡すだけ)。
- **ユニゾンはオシレータの中** (ボイスごとに 1 回の呼び出し)。ユニゾンごとに呼ぶと、FM のモジュレータを本数ぶん計算し直すことになり、
  呼び出しも 3〜7 倍になる。ユニゾンの和の順番 (各サンプルで 1 本目から) はオシレータが守る。
- osc2 とサブも同じ trait の別のインスタンス (ユニゾン 1、音量 1。音量は本体が掛ける)。noise・lfsr・fm・ks を osc2・サブに書くと
  従来どおり無音 (インスタンスを作らない)。
- 種類のパラメータは `OscIn::params` で毎回渡す (エフェクトの `set` の形にしなかった)。fm_ratio・ks_damp はシンセのプロパティで、
  オートメーションの反映は制御ブロックの頭なので、呼び出しが制御ブロックをまたがない今は毎回渡すのがいちばん単純。
- ボイスの和・フィルタ・音量・ノイズ (`noise`)・osc2 とサブを足す処理は本体 (シンセ) に残る。オシレータの外の処理の順番は従来と同じ。

**描画の組み替え** (`Synth::render`): ボイスごとに、エンベロープ (音に依らないので先に進め、鳴り終わるサンプルを決める) →
オシレータ (ブロック) → osc2・ノイズ・サブを足す (ブロック)、のあと、サンプルごと・ボイスごとにフィルタ・音量を掛けて足す。
各サンプルの演算の順番は 1 サンプルずつ作っていたときと同じ。

- 最初はフィルタまでボイスごとのブロックにしたら、パッド 8 トラックの描画がはっきり遅くなった。
  フィルタ (SVF) の帰還はサンプルごとの依存の鎖で、1 ボイスずつ回すと CPU が鎖を並べられない (従来はボイスをまたいで並んでいた)。
  フィルタ以降をサンプルごと・ボイスごとの最後のループに戻して解消した。
- ユニゾンを外側にしたループ (ユニゾンごとにブロックを回す) も同じ理由で遅い (位相の鎖が 1 本になる)。オシレータの中はサンプルを外側にした。
- ユニゾンの増分をサンプルごとに `copy_from_slice` で並べると、短い `memcpy` の呼び出しになって目立った (1 つずつ写す形に)。
- ドラムの `tick` がインライン化されなくなった (`#[inline(always)]` に)。

**ビット一致を保ちにくいところと扱い** (どちらも組み込みのプリセット・作曲・`examples/` では使っていない):

1. **`osc: noise` と `noise` (> 0) を同時に使う譜面は PCM が変わる**。従来は 1 つの乱数の系列を、オシレータとノイズがサンプルごとに交互に引いていた。
   いまはノイズのオシレータが系列の写しを持つので、片方だけなら同じ、両方なら 2 つが同じ値の列になる (どちらも白色雑音で、聞こえ方は変わらない)。
2. **`pw_steps` (> 0) と `osc2: pulse` を同時に使う譜面は osc2 のデューティ比の切り替わりが変わる**。従来の osc2 は主オシレータが周期の頭で
   切り替えた値を使っていた。いまの osc2 は段階的な切り替えをせず、ノートオンのデューティ比のまま。
3. サブの位相の折り返しが `fract()` から「1 以上なら 1 を引く」に揃った。位相の増分が 1 未満 (サブの音程が 96 kHz 未満) なら同じ計算。
4. 0 の符号 (-0.0 と 0.0) が変わる箇所がある (オシレータは 0 から足し始める)。PCM の値としては同じ。

**確かめ方**:

- 一時テスト `osc_trait_matches_legacy` (コミット 9ab7c44 にだけある): 移す前の `Synth::next` (1 サンプルずつ) と新しい `render` に、
  同じ乱数で作った 400 通りのシンセ (10 種 × ユニゾン 1〜16・ボイス 1〜8・グライド・レガート・osc2 とサブに 10 種・ノイズ・フィルタ 4 種・
  変調の行き先 8 種・アルペジオ・pw_steps・FM・KS・カーブ) と、和音・重なり・奪い合いのノート、制御ブロックごとのオートメーション
  (duty・fm_index・fm_ratio・ks_damp・detune・osc2_level・sub・noise・filter.cutoff・osc2_pitch)、途中のテンポの変化を通し、
  新しい側はブロックの長さを 1〜32 でばらして、全サンプルの一致を確かめた (NaN になる 4 通りは NaN 同士を一致とみなす)。
  上の 1・2 の組み合わせだけ除いた。FM のモジュレータの増分を 1e-7 だけずらすと失敗することを確かめた。
- `scripts/baseline.sh compare` が一致 (256 ファイル)。呼び出しを 8 サンプル以下に強制した版でも一致。
- 残した検査: `ibgm-osc` の `block_size_does_not_change_output` (10 種 × ユニゾン 1・3・5 × 段階的なデューティの有無で、
  ブロックの長さ 1〜37 と 256 の出力が一致し、無音でないこと。SDK だけで書いた適合テストの最初の形)。

**呼び出しの単位の実測** (決める約束だったもの。`bench --priority normal --genre pianohouse,peaktime,melodicdubstep --songs 3` を
同じ時間帯に交互に流し、実時間比と、無音の表の `(なし)` の行 (= パッド 8 トラックの音源だけ) を比べた。比べたのは変更前・区切り A-1 (32 サンプル以下で呼ぶ)・
計測用に呼び出しを 16 / 8 サンプル以下に強制した版。計測用の版は区切り A-1 の途中の版 (旧実装を消す前、9ab7c44) に、レンダラで 1 回の呼び出しの長さの上限を
足しただけのもの (コミットしていない))。途中の版 (フィルタまでボイスごとのブロックにしていた版) は、上の組み替えの前は落ちていた。

- **32 サンプルのまま trait にしても落ちない** (実時間比もパッドの音源だけの負荷も、変更前と揺れの範囲で同じ)。
- **呼び出しの回数は効いていない**: 同じコードで 1 回の呼び出しを 16・8 サンプル以下に強制する (呼び出しが 2 倍・4 倍、PCM は同じ) と、
  実時間比は揺れの範囲で変わらない。256 にまとめて減らせるのは、この呼び出しの費用 (測れない大きさ) だけ。
- **結論: 当面 32 のまま (3.2.1 の (c))。256 の呼び出しはいま入れない**。約束の基準 (揺れの範囲を超えて落ちたら 256) に当たらない。
- **制御レートは 32 のまま呼び出しだけ 256 にまとめる形は、実測しなかった** (ビット一致を保って作るには次の組み替えが要り、
  呼び出しの費用が測れない大きさなので、作って測る価値が無いと判断した)。具体的な事情:
  1. シンセの `control` (32 ごと) は、サンプルごとに進むボイスの状態 (フィルタと変調のエンベロープの値・鳴っているか・`t` によるアルペジオと LFO の遅れ・グライド) を読んで、
     増分・デューティ比・フィルタの係数・音量とパンの傾きを決める。256 の先まで変調を並べるには、エンベロープを 32 ごとに `control` と交互に先へ進める必要がある
     (音には依らないので可能)。フィルタの係数も 32 ごとに変わるので、ブロックの中の係数の表が要る。
  2. テンポ (`Ctx`) とオートメーション (`set`) はレンダラが全トラックに 32 ごとに配っている。音源だけ 256 先まで描くには、レンダラが 8 制御ブロックぶんの
     `Ctx` とオートメーションの値を先に求めて音源に渡す形に変える (どちらも譜面から先に分かる)。
  3. トラックのエフェクト・サイドチェイン (comp の `sc`・処理順) は 32 ごとに回っている。音源の出力を 256 ぶん先に作って溜め、32 ずつエフェクトに渡す形になる。
  4. ノートオンはオシレータの状態を変える (位相の初期化・ks の詰め直し) ので、呼び出しはイベントの位置で区切る。実際の長さは「256 と次のイベントまでの短い方」。
- 256 が要るのは WASM に移るとき (境界の呼び出しの費用が 1 桁上がる、推定。3.2.1)。そのときは上の 1〜3 を入れる。trait の形は変えない。

**残り (A-2)**: 音源の trait。4.1.8 に記録。

#### 4.1.8 段 3 の実施の記録 (区切り A-2: 音源の trait)

**入ったもの**:

- `ibgm-sdk` に実行時の音源の trait `Instrument`:

```rust
pub trait Instrument: Send {
    fn note_on(&mut self, id: u32, midi: Option<f32>, vel: f32, legato: bool, len: u32, pre: u32);
    fn note_off(&mut self, _id: u32) {}
    fn set(&mut self, index: usize, v: f32);   // オートメーション (番号。反映は次の control から)
    fn control(&mut self, _ctx: &Ctx) {}       // 制御ブロックの頭
    fn render(&mut self, l: &mut [f32], r: &mut [f32]);  // ≤ MAX_BLOCK、制御ブロックの境目とノートのイベントをまたがない
}
```

- `ibgm-core`: `Inst` の enum (実行時の分岐) を消した。トラックは `Box<dyn Instrument>` を持ち、シンセ (`Synth`) とドラム (`Drum`) が trait を実装する。
  譜面の音源の定義 (`score::Instrument::{Synth, Drum}` と `SynthParams`・`DrumParams`) は「譜面の型」として残し、`new_instrument` が実行時の音源を作る。
- オートメーションは番号で渡す (エフェクトと同じ。WASM の境界を文字列が毎回渡らない)。譜面を読むときに `param_index` で名前を番号に直し、
  名前の検証もここで済む (以前は検証のために音源を作って値を書き換え、作り直していた)。番号の並びはシンセが本体の数値のプロパティ・`filter.`・`env2.`・
  `lfo1.`・`lfo2.`・`mods.<i>.depth`、ドラムが数値のプロパティ (`params!` が作る `PARAMS`・`set_at`)。
  検査 `inst_param_index_matches_names` (名前での書き換えと番号での書き換えが同じ結果、番号が重ならない)。
- ノートオンの `pre` (ドラムの前打ち) は今の意味のまま trait の引数に残した。

**計画から変えた点と理由**:

1. **`InstrumentKind` (種類・`create`) と登録簿への登録は区切り C (`fm4`) で足す**。組み込みのシンセ・ドラムのパラメータ (`SynthParams` の
   入れ子・`mods`・`arp`・プリセット) は `ParamMap` (数値・整数・真偽・文字列) で表せず、`ParamMap` を広げるのは SDK を大きくするだけ。
   段 2 の組み込みのエフェクトは `ParamMap` で作れたが、音源は譜面の型から直接作る。`InstrumentKind` の最初の使い手は第三者と同じ形の `fm4` になるので、
   `create` の形はそこで決める。
2. **`Synth`・`Drum` は `ibgm-core` に残した**。パラメータの型 (と、区切り B でデータになるプリセット) が core の譜面の型なので、別のクレートに出しても SDK だけでは書けない。
   オシレータ (計算の中身) は A-1 で `ibgm-osc` に出ている。
3. ドラムの描画は 1 サンプルずつのまま (`render` の中でボイスを内側に回す)。ボイスごとのブロックにすると、A-1 のフィルタと同じく帰還の鎖が並ばなくなるため。

**A-1 の懸念 2 件はそのまま** (文書 4.1.7 の 1・2):

- `osc: noise` + `noise > 0`: 従来どおりにするには、オシレータとシンセのノイズが 1 つの乱数の系列をサンプルごとに交互に引く必要がある。
  `noise` はオートメーションで 0 と正を行き来できるので、系列を分けたまま交互の引き方を真似るのは複雑になる。系列をオシレータに貸す (trait に可変の状態を渡す) のは、
  noise の 1 種のためだけに SDK の形を変えることになる。
- `pw_steps > 0` + `osc2: pulse`: 従来の osc2 は、主オシレータの 1 本目の周期の頭で切り替わったデューティ比を同じサンプルで使っていた。
  戻すには主オシレータが「切り替わったデューティ比」をサンプルごとに返す出力を trait に足すことになる (主オシレータが pulse 以外でも切り替えていたので、全種に要る)。
- どちらも組み込みのプリセット・作曲・`examples/` では使わない組み合わせで、変わるのは音の細部 (前者は白色雑音どうし、後者は osc2 の幅の切り替わる時刻) だけ。

**確かめ方**: シンセ・ドラムの計算の中身は変えていない (呼び出しを enum の分岐から trait に替え、オートメーションを番号にしただけ)。
`scripts/baseline.sh compare` が一致 (256 ファイル。オートメーションのある譜面を含む)。`bench` は A-1 (144fe40) と交互に 2 回ずつで
わずかに下がった程度 (パッドの音源だけの負荷は同じ)。

#### 4.1.9 段 3 の実施の記録 (区切り B: データのプリセット・キットと、保存先の `plugins/` からの読み込み)

**組み込みはコードのまま、データのものを同じ型に入れる** (計画の 3a・3b の「107 種を YAML に書き出す」はしない)。

- 理由: 作曲側が `Preset::X` を約 270 か所、`DrumKit` を列挙子で参照している。全部を名前の文字列に替えると作曲側の大きな書き換えになり、
  譜面の書き出し (差分の基準) と PCM のビット一致を全種で確かめ直すことになる。目的 (ユーザー・第三者が置いたデータを譜面から名前で使える) には要らない。
- `Preset` と `DrumKit` に列挙子 `Data(&'static str)` を足した。譜面の `preset:`・`kit:` の読み込みは、まず組み込みの名前、無ければ読み込んだデータの名前を引く。
  - プリセット: `Preset::base(Some(Preset::Data(名前)))` が読み込んだ値を返す。書き出しの差分の基準もその値になるので、組み込みと同じ道を通る。
  - キット: 種類ごとの表 (キック・タム・スネア・クラップ・シンバル類) を `KitDef` (synth.rs の `builtin_kit`) にまとめ、`Drum` が作るときに 1 回引く。
    組み込み 12 種はコードの表から作る。データのキットは組み込みのキット (`base`) の `KitDef` に部分上書きする。
    レトロのゲート (`GATE_SEC`) は `snare.gate`、キックの打った瞬間の歪み (`kick_punch`) は `kick.punch`・`kick.punch_t`、チップの三角波は各種の `tri` になった。
  - 部品の変種 (`var`) の表 (`drum_var`) はデータにしていない。データのキットは `base` の変種を使う。
- 確かめ方: キット 12 × 種類 17 × 変種 3 × 逆再生・ノイズ 4 通りの PCM のハッシュを、表を移す前後で比べて全部一致 (一時テスト。区切りの最後に消した)。
  `baseline.sh compare` 256 ファイル一致。

**置き場所と名前** (ユーザーの指定):

- `<保存先>/plugins/{作者名}/{プラグイン名}/*.yaml`。保存先は `--save-dir` (無ければ既定の `./scores`)。`render`・`mix`・`generate`・`bench`・`play`・GUI の
  どの入口でも、起動時に main.rs で 1 回読む (`ibgm_core::plugins::load`)。`plugins/` が無い・空なら今と同じ動作。
  → 4.1.32 で、置き場所は探索先 (`--plugin-dir` → `$cwd/plugins` → 実行ファイルの横の `plugins`) の `{作者名}/{プラグイン名}/` に変えた (保存先の下は探さない)。
- 譜面での名前は `作者名/プラグイン名/名前`。ファイルの中の名前もこの形で書き、接頭辞がフォルダと違う項目が 1 つでもあれば、そのファイルは丸ごと読まない
  (他の作者・プラグインの名前を名乗れない)。組み込みの名前には `/` が無いので組み込みとは衝突しない。
- 作者名・プラグイン名・名前に使える文字は英小文字・数字・`_`・`-` (64 文字まで)。`.` で始まる名前・区切り文字・大文字 (大小を区別しない macOS・Windows で
  別名にならないように) は不可で、そのフォルダは読まない。
- **ファイルを読むのは本体だけ**。本体は各プラグインのフォルダの中の `*.yaml` だけを読み、中身をそのプラグインの名前の下にだけ登録する。
  - シンボリックリンク (フォルダもファイルも。Windows のジャンクションも `is_symlink` になる) は辿らない。名前の検査で `..`・絶対パス・ドライブ名も作れない。
  - プラグインがファイルに書く機能はこの段では作らない。
- **WASM の段の約束**: プラグインにファイル・ネットワーク・時刻へのアクセスを与えない (WASI を渡さない)。データが要るなら、本体がそのプラグインのフォルダの中身だけを渡す。

**ファイル形式** (見本 `examples/plugins/example/basic/sounds.yaml`):

```yaml
format: 1
presets:
  example/basic/soft_pad: {preset: warm_pad, attack: 0.8, release: 2.5, filter: {cutoff: 1800}}   # 譜面の synth と同じ書き方
kits:
  example/basic/punchy:                       # base の値を種類ごとに部分上書き
    base: house
    kick: {f: 52, decay: 0.14, punch: 4.0}    # f sweep pitch decay click click_t drive tri gain punch punch_t split
    snare: {gate: 0.25}                       # f sweep pitch decay body noise noise_t hp tri gate modes wires
    cymbal: {filter: 1.1}                     # tom: f drop pitch decay noise tri modes / clap: bp q win gap tail level gain
                                              # cymbal: filter mix ride_mix metal decay gain ride_gain fm
```

- データのプリセットの `preset:` に書けるのは組み込みだけ (データのプリセットどうしの継承はしない)。キットの `base` も組み込みだけ。

**名前の衝突**: 同じ名前が 2 つのファイルにあれば、どちらも使わない (後勝ち・先勝ちにしない。読む順で結果が変わらないように)。エラーに名前とファイルを出す。

**読めないファイル**: 起動は続ける。`ファイル:行: 内容` を標準エラーに 1 件 1 行で出し、GUI では下端の赤い行に最初の 1 件と件数を出す
(デバイスのエラー・デバッグビルドの警告があればそちらが先)。構文・型・未知の項目のエラーはそのファイルを丸ごと読まず、値の検査で外れた項目はその項目だけ読まない。

**外部ファイルは信頼できない入力** (テストは `crates/core/src/plugins.rs` の `plugin_data_*`):

| 危険 | 扱い |
|---|---|
| 巨大なファイル・多数のファイル・多数の項目 | 1 ファイル 256 KiB、64 ファイル (名前順の先頭)、1 ファイルのプリセット・キット 128 個ずつまで。超えたら拒否 |
| 深い入れ子 | YAML の深さ 16 まで (serde-saphyr の `Budget::max_depth`)。スタックを使い切らない |
| 未知の項目・型違い・重複したキー | 拒否 (`deny_unknown_fields`、serde-saphyr の重複キーのエラー)。行番号付き |
| NaN・無限大 | 拒否 (プリセットは書き出した値で、キットは範囲の検査で) |
| 範囲外の値 | キットは項目ごとの範囲 (組み込みの値を十分に含む) を外れたら拒否。プリセットは譜面と同じ扱い (シンセ側でボイス数・ユニゾン数などを丸める) に加えて、試し鳴らし (低・中・高の音を 2 秒、キットは全種類を 1 秒) で出力が NaN か ±50 を超えたら拒否 |
| 不正な名前・フォルダの外 | 上の「置き場所と名前」。テスト `plugin_data_path_rules` (リンクのテストは Unix だけ作る。判定のコードは Windows も同じ) |

**譜面の保存・再開との関係**:

- データのプリセット・キットを使った譜面は `preset: 作者/プラグイン/名前` と、そのデータの値からの差分で書き出す (組み込みと同じ)。
- そのプラグインが無い環境で開くと、`プリセット '…' がありません (保存先の plugins/ のデータのプリセット)` (キットも同様) の行番号付きのエラーで読めない
  (パニックしない。値の差分しか書いていないので、データ無しでは元の音を作れない)。再開 (`--resume`) で譜面が読めないときの扱いは、今までの読めない譜面と同じ。
- 作曲側はデータのプリセット・キットを使わないので、生成する曲・無限再生は `plugins/` の有無で変わらない。

**計測**: `bench` は main (10c8947) と交互に 2 回ずつで誤差の範囲。
読み込みは起動時に 1 回で、`plugins/` が無ければフォルダの有無を見るだけ。

#### 4.1.10 段 3 の実施の記録 (区切り C: 音源プラグイン `fm4` と `InstrumentKind`)

- SDK: `InstrumentKind` (`name`・`params`・`create(ParamMap, sr, seed)`) と、登録簿の `add_instrument`・`instrument`・`instruments`。
- `crates/plugins/inst-fm4` (依存は `ibgm-sdk` だけ): 4 オペレータ (サイン)、繋ぎ方 8 種 (OPM・OPN と同じ並び)、op1 の自己フィードバック
  (直前 2 サンプルの平均)、オペレータごとの比率・レベル・ADSR、ポリフォニー (`voices`)、ノートオフ、ベロシティ (全オペレータのレベルに掛ける。
  強く弾くと明るくなる)。エイリアシング:
  - サンプルレートの 0.45 倍を超えるオペレータは鳴らさない。
  - 変調の深さは、変調する側の最高の周波数 f_m と変調される側の周波数 f_c から、側帯波 (Carson の目安 f_c + (I + 1) f_m) が 0.45 倍を
    超えない深さ I までに抑える (制御ブロックごと、声ごと)。
  - フィードバックは高い音ほど弱める (0.45 倍に近づくと 0)。
- 譜面: `score::Instrument` に `Plugin(PluginInst)` を足し、`Serialize`・`Deserialize` を手で書いた。
  - 組み込み (synth・drum) の書き出しは従来の `#[serde(tag = "type")]` と同じ形 (`BuiltinInst`)。baseline の譜面は 1 文字も変わらない。
  - 読み込みは、`type:` が先頭なら残りの項目をそのまま組み込みの構造体 (または登録簿の音源のパラメータ) に渡す。エラーの文言・行・列は今までどおり。
  - `type:` が先頭でない手書き (書き出しは常に先頭なので手書きだけ) は、値の木として読んでから `type:` を先頭に並べ直して読み直す。
    エラーの行・列はその抜き書きの中の位置になる (項目名は分かる)。serde の `#[serde(untagged)]` の variant を足す案は、
    組み込みの書き間違い (`unknown field`) まで「data did not match any variant」になるので採らなかった。
  - 知らない種類: `` unknown variant `fm5`, expected one of `synth`, `drum`, `fm4` ``。知らないパラメータ・合わない型はエフェクトのプラグインと同じ文言 (読み書きの関数を共有)。
- 描画: `new_instrument` が登録簿の音源の `create` を呼ぶ (失敗は `tracks[i] (名前): …` のエラー)。出力の検査は `Guarded` で包んだものだけ。
  オートメーションの番号は `params()` の中の数値のパラメータの位置。
- 作曲ではジャンル jcore が `fm4` を使う (音色は `genre/jcore.rs` の関数。docs/sound_design.md「J-core」)。曲の指紋の音色の呼び名は種類の名前とパラメータの値の要約 (同じ `fm4` でもベルとブラスは別の音色)。fm4 に無いパラメータ (`filter.cutoff` など) への共通の編曲のオートメーションは、譜面の仕上げ (`Builder::finish`) で外す。
- **データのプリセットは音源プラグインを土台にしない (見送り)**: データのプリセット (4.1.9) は `SynthParams` の部分上書きで、
  差分の書き出しの基準も `SynthParams`。プラグインの音源を土台にするには、プラグインの読み込みに `preset:` の予約語と、プリセットごとの
  差分の基準 (`ParamMap`) を足すことになる。`fm4` のパラメータは平らで、譜面の `inst:` に全部書けるので、要望が出るまで足さない。
  そのため `examples/plugins/` に `fm4` の見本は置かず、docs/score_format.md と下の例に譜面の書き方を書いた。
- 確かめ方: `baseline.sh compare` 256 ファイル一致。`bench` は main (52d6380) と交互に 2 回ずつで誤差の範囲 (
  組み込みの道は `new_instrument` が `Result` を返すようになっただけ)。

```yaml
  - name: epiano          # 2 系統 (1→2・3→4)。op1 の 14 倍で金属的なアタック
    inst: { type: fm4, algo: 5, op1_ratio: 14, op1_level: 0.25, op1_decay: 0.3, op1_sustain: 0, op3_level: 0.35, op3_decay: 1.2 }
  - name: bell            # 1→2→3→4 の直列、比率 3.5 で非整数倍音の鐘
    inst: { type: fm4, algo: 1, op1_ratio: 3.5, op2_ratio: 1.41, op4_decay: 3, op4_sustain: 0, op4_release: 2 }
```

#### 4.1.11 段 3 のまとめ

- 音源の形: オシレータ (`OscKind`・`Osc`、組み込み 10 種は `ibgm-osc`) と音源 (`InstrumentKind`・`Instrument`) を SDK の trait にした。
  組み込みのシンセとドラムは本体 (`ibgm-core`) に残り、`Instrument` の trait で描画される (登録簿には入れていない。譜面の型 `SynthParams`・`DrumParams` と結びついているため)。
- 呼び出しの単位: 制御レート 32 のまま、イベントの位置で区切ったブロック (≤ 256) で描く (計測は 4.1.7)。
- データ: 組み込みのプリセット・キットはコードのまま。第三者・ユーザーのものは保存先の `plugins/{作者}/{プラグイン}/*.yaml` から読み、同じ型に入る (4.1.9)。
- 第三者の音源は `crates/plugins/inst-fm4` と同じ形で書ける (3.2.2)。出力は本体が検査する。
- 残り: 音源プラグインを土台にするデータのプリセット (4.1.10 で見送り)、A-1 の懸念 2 件 (4.1.8、組み込みでは使わない組み合わせ)、組み込みの WASM 化 (4.6)。

#### 4.1.12 段 4a の実施の記録と、4b の繰り延べ (2026-12-13)

**4a で `GenreDef` に移したもの** (`crates/compose-std/src/compose/genre.rs` の `BUILTIN`。11 ジャンルを構造体のリテラルで 1 か所に):

```rust
pub struct GenreDef {
    pub id: GenreId, pub label: &'static str, pub aliases: &'static [&'static str],
    pub genre: Genre,                                  // 作曲の中の分岐の実体 (4d まで残る)
    pub(crate) seed_salt: u64,                         // mixed_seed。組み込みは enum の番号 + 1 の値を数で書いた
    pub bpm: (f64, f64),                               // bpm_range
    pub(crate) family: Family,                         // family
    pub(crate) scales: &'static [(Scale, f64)],        // scales
    pub(crate) mood_scales: &'static [Scale],          // mood_scales の「ジャンルの文法で成立するスケール」
    pub(crate) master_volume: f32,                     // master_volume
    pub(crate) themes: &'static [(&'static str, f64)], // title::theme_weight (無いテーマは共通の既定値)
}
```

- `Genre::def()` (登録簿の項目を引く) を crate の中に開いた。`family`・`bpm_range`・`mood_scales`・`mixed_seed`・`theme_weight` は
  `def()` を読む形に (関数は残した。呼び出し側は変えない)。`scales`・`master_volume` の関数は消し、呼び出し (各 1 か所) が直接読む。
- 表の値・並び・抽選の呼び出しは変えていない (3.4.2)。`theme_weight` は「ジャンルの表にあればその値、無ければ共通の既定値
  (retro 0・cozy / race 0.15・他 0.25)」で、元の `match` と同じ値になる。
- 新しいフィールドは `pub(crate)` (型 `Family` が crate の中のもの。データのジャンルを読むのも compose なので、4f まではこれで足りる)。

**計画 (表の段 4a) から変えた点と理由**:

1. **作曲の入口 (`generate`・`next_genre`・`Plan::genre`) は `Genre` の enum のまま**。4.1.1 の 5 で「4a で入口を登録簿の項目に変える」としたが、
   今は enum と登録簿の項目が 1 対 1 で、入口を替えても得るものが無い (呼び出しのテストが数百か所)。
   enum が要らなくなるのは、`match g` / `== Genre::X` を表とフラグに置き換え終えた後 (4c・4d)。データのジャンル (4f) は enum の値を持てないので、
   **4e で作曲の中の持ち回りを `&'static GenreDef` に替え、enum を消す** (コードのジャンル固有の処理は `GenreDef` の関数ポインタのフック)。
2. **`next_genre` は変えていない**。候補は既に登録簿の順 (`GENRES` は `BUILTIN` から const で作る) で回っている。
3. **系統は `form`・`arrange` の部品名に分けず、`Family` の enum のまま 1 つのフィールドにした**。組み込みの構成の文法・編曲の型は
   系統と 1 対 1 (dance / euro / chip) で、名前の文字列にすると型の検査が無くなるだけ。データのジャンル (4f) は YAML で `family: dance` と書く形にする
   (enum に serde の名前を付ける)。構成と編曲を別々に選ぶジャンルが出たら分ける。

**4b (データの部品を名前で登録) は 4f へ繰り延べた**:

- 登録簿を引く側がまだ無い。組み込みのジャンル (Rust) は部品を静的な参照 (`&melody::HOUSE`・`uppers::SW_PAD`・`lead_layers::HOUSE_UP` など) で
  持つのがいちばん安全 (綴りの間違いがコンパイルで見つかり、作曲の途中で名前を引かない)。名前が要るのは、データのジャンルの YAML が部品を
  名前で書くとき (4f) だけ。
- 4b だけを先に入れると、使われない名前の表が 8 種類できる (将来用の足場)。`melody::Style` のように名前を持たない部品は、名前のフィールドも足すことになる。
- 4f で「progressive house の YAML が使う部品の種類」から順に、名前 → 静的な参照の表を足す (YAML の読み込みの中で 1 回引く)。
  4c で `GenreDef` に移す表は、部品を静的な参照で持つ形にしておく (名前の表は後から引くだけで足りる)。

**確かめ方**: `baseline.sh compare` 256 ファイル一致。`Endless` の列 (4.2。下の 5 通り × 30 曲の (ジャンル, 曲名, 選び直しの回数, 譜面の YAML のハッシュ)) が変更前と一致:
前の曲の `After` を繋ぎ (重ねる・余韻・切る を順に) 選び直しあり / 選び直し無し (`max_rerolls = 0`) / ジャンルを 3 つに絞って `mood` 明るい /
`mood` とても暗い・`After` 無し / 別名と登録簿に無い名前を混ぜた絞り込み。150 曲のうち 24 曲で選び直しが起き、11 ジャンルとも出る。
(一時のプログラム。`crates/compose/examples/` に置いて `cargo run --release -p ibgm-compose --example …` で回し、コミットしていない。)
`bench` は main (0069785) と交互に 2 回ずつで揺れの範囲。作曲の時間 (`generate` 66 曲の所要時間) も同じ。

#### 4.1.13 段 4c の実施の記録 (1: ジャンルのファイルへの移動、form.rs・rhythm.rs)

**順番の変更**: 4e の「移動」のうち、`BUILTIN` を 1 ジャンル 1 ファイル (`crates/genres/<id>/src/<名前>.rs` の `DEF`) に分ける移動を 4c の前に行った。
4c で表が増えるたびに、値が最初からジャンルのファイルに入る (`genre.rs` が数千行の 1 ファイルにならない)。`genre.rs` の `BUILTIN` は `<名前>::DEF` の並び (登録簿の順) だけ。
`sound/<ジャンル>.rs` の移動は 4e のまま。

**`GenreDef` に足したもの** (どれも `pub(crate)`。構造体は表を使う側のファイルに置いた):

```rust
pub(crate) form: FormDef,          // form.rs
pub(crate) struct FormDef {
    shape: Shape,                         // 構成の型 (drop_break (既定) / progressive / groove / song / loop。docs/genre_character.md)
    intro: (f64, f64, f64),               // head: イントロ 無し / 8 / 16 小節の重み
    gap: f64,                             // variations: 山の直前のギャップの確率
    gap_fills: &'static [(GapFill, f64)], // gap: フィルの重み
    long_swell: bool,                     // gap: 吸い込みを半拍以上に (シンセウェーブ)
    dance: Option<DanceForm>,             // dance の文法の確率 (系統が dance のジャンルだけ)
}
pub(crate) struct DanceForm {
    arcs: &'static [(Arc, f64)], verse16: f64, build16: f64, fake: f64, double: f64,
    tail_verse: f64,  // 0 なら乱数を引かない (元の `house && r.chance(0.2)` の短絡と同じ)
    outro16: f64,
    half_draw: bool,  // 以前のハーフタイムのドロップの乱数を引く (ダブステップは false。乱数の使い方を保つだけ)
    break32: bool, epic_bridge: bool, quiet: f64,
    valleys: &'static [(Valley, f64)],    // valley の中の enum V を Valley に出した
}
pub(crate) rhythm: RhythmDef,      // rhythm.rs
pub(crate) struct RhythmDef {
    bass: &'static [&'static str],        // main_choices
    sparse: &'static [&'static str],      // sparse
    dense: (&'static str, &'static str),  // dense
    fill: f64,                            // put_bass
    accent_scale: f64, accents: &'static [(&'static str, f64)],  // accents
    drums: Option<DrumChoices>,           // drum_choices (候補の組 HAT16 などは rhythm.rs の const)
}
```

- 1 関数 1 コミット (form: head・dance・valley・variations・gap、rhythm: main_choices・sparse・dense・put_bass・accents・drum_choices)。
  関数の `match g` の腕の値・並び・コメントを、そのまま各ジャンルの `DEF` に写した (`_` の腕は該当するジャンルそれぞれに同じ値を書いた)。
  写したあと `main_choices`・`sparse`・`drum_choices` の関数は消した (呼び出しが表を直接読む)。
- **dance の文法だけが使う値は `Option<DanceForm>`**。ユーロビート・チップチューンは `None` (使わない値を書かせない)。
  `dance`・`valley` は `expect` で取り出す (系統が dance なのに無ければ作曲の不具合)。データのジャンル (4f) は、系統が dance なら必須と検査する。
- `variations` の引き算と山の手前の判定 (`Chiptune` / `Eurobeat` / その他) は表ではなく文法ごとの手続きなので、`family(g)` の判定にした (同値)。
- 表にしていないもの (4d で扱う): `form::generate` (系統で文法を選ぶ・ハウス系の谷の条件)、`euro`・`chip` の中の `head(r, Genre::Eurobeat …)`、
  `vary` の引き算するトラック、`gap` のチップのスイープ (系統)、`rhythm::intro_bass` (`return` の腕がある 5 参照)。
  form.rs に `Genre::`・`family(` が 12、rhythm.rs に 4 残っている (前は 86・79)。

**確かめ方**: 各コミットで `baseline.sh compare` 256 ファイル一致と `Endless` の列 (4.1.12 の 5 通り × 30 曲) の一致。
`Genre::def()` の線形探索の影響は `generate` 66 曲の所要時間を main のバイナリと交互に測って見た (各コミットで main と同じ。
他の重い処理と重なった回も差は無い)。`bench` は区切りの最後に main (0069785) と交互に 2 回ずつで揺れの範囲。

#### 4.1.14 段 4c の実施の記録 (2: harmony.rs・progs・sound.rs)

**`GenreDef` に足したもの**:

```rust
pub(crate) harmony: HarmonyDef,    // harmony.rs
pub(crate) struct HarmonyDef {
    hook_shapes: &'static [(&'static str, f64)], // shape_hook。空 (テクノ・サイ) は乱数を引かずに loop (元の `return "loop"`)
    colors: &'static [(&'static str, f64)],      // colorize
    dim: f64,                                    // dim_budget
    sus: f64,                                    // sus_budget (計画の一覧に無いが同じ形の表なので一緒に)
    builds: &'static [(&'static str, f64)],      // builds
}
pub(crate) progs: ProgDef,         // compose.rs
pub(crate) struct ProgDef {
    minor: &'static [Pair], major: &'static [Pair],               // サビの素材 (短調系・長調系)
    phrygian: Option<&'static [Pair]>, mixolydian: Option<&'static [Pair]>, // None は汎用の PHRYGIAN_HOOKS・MIXOLYDIAN_HOOKS
    sub_minor: (&'static [Pair], &'static [Pair]), sub_major: (…),  // 副主題 (ユーロビート・チップ)。ダンス系は空
}
pub(crate) sound: SoundDef,        // sound.rs
pub(crate) struct SoundDef {
    kit: DrumKit,                          // kit_of
    kick_tune: KickTune,                   // kick_inst: Pick(候補) / Root(キットのキックの終点の MIDI 音高から主音へ) / Fixed
    chimes: (u32, f32, f32, f32, f32),     // fx_tracks のウインドチャイム
    percs: [Perc; 3],                      // perc_inst: Perc { kind, kit: bool, tune / decay / tone: Option<f32> }
    lead_db: &'static [(Preset, f32)],     // lead_unit_db
}
```

- `progs` の `match (g, minor)` はガード付き (テクノ・サイのフリギア、チップ以外のミクソリディア) だった。腕の順番をそのまま解くと
  「フリギア → ジャンルの専用の表か汎用の表、ミクソリディア → 同じ、それ以外は短調系 / 長調系」になる。
  テクノ・サイはミクソリディアで長調系の表を使っていた (汎用の腕より前に来る) ので、`mixolydian` に長調系と同じ表を書いた。
  チップチューンはミクソリディアに専用の 1 組、フリギアは汎用 (専用の腕より汎用の腕が前)。
- `perc_inst` は (ジャンル, 乱数 0〜2) の腕を 3 つの候補の配列にした (候補が 1〜2 種のジャンルは同じ候補を複数書く。乱数の引き方は同じ)。
  クロージャで書いていたドラムの値は `Perc` のデータに (データのジャンルが同じ表を埋められる)。

**表にしなかったもの (理由)**:

- `sound::drums`・`leads`・`instruments`: ジャンルの表ではなく手続き。`drums` は系統と個別の判定 (`house`・`techno`・`dub`・`retro`) が
  キック・クラップ・ハット・オープンハットの値と eq に散っている (4d でフラグにする)。`leads` (l2・keys・vox) と `instruments`
  (ハウス・トランス・EDM・ユーロビートの楽器の音色、約 300 行) はジャンルごとのコードのかたまりなので、4e でジャンルのファイルの
  フック (`sound/<ジャンル>.rs` と同じ扱い) に寄せる。
- `fx_tracks` はウインドチャイムの表だけ移した。残りは系統と個別の判定 (4d)。
- harmony.rs の `away_offsets`・`pick_away_method`・`pick_method`・`foreshadow`・`place_colors`・`material` の系統の判定 (4d)、
  progs の中のチップのブリッジ (系統、4d)。

**確かめ方**: 4.1.13 と同じ (各コミットで baseline 256 一致・Endless の列・`generate` の時間)。この区切りから、明るさの設定 1〜5 ×
11 ジャンル × seed 1〜6 (330 曲) の譜面のハッシュを main のバイナリと比べる検査も各コミットで足した (フリギア・ミクソリディアなど
明るさの設定で選ばれるスケールの表が baseline の `--mood 1`・`--mood 5` (seed 7) だけでは薄いため)。`bench` は main (0069785) と交互に
2 回ずつで揺れの範囲。

#### 4.1.15 段 4c の実施の記録 (3: ending・chains・lead_layers・主題のスタイル・inversion・title)

**`GenreDef` に足したもの** (1 関数 1 コミット):

```rust
pub(crate) feel_energy: f64,                         // title.rs の Feel::of (曲の勢いのジャンルの下駄)
pub(crate) hook_style: &'static melody::Style,       // climb_last_drop と compose_melody (ダンス系) の主題のスタイル
FormDef    { …, intros: &[(IntroKind, f64)], outros: &[(OutroKind, f64)] }   // ending::pick
RhythmDef  { …, setup_bass: &str }                   // ending::setup_bass の既定のベース
HarmonyDef { …, inversion: Option<Inversion> }       // inversion::grammar
pub(crate) struct Inversion { p: f64, cap: usize, only: &'static [Part], skip: &'static [Part] }
SoundDef   { …, chains: ChainDef, lead_layers: Option<&'static lead_layers::Table> }
pub(crate) struct ChainDef {                          // sound/chains.rs
    lead_motions: &[Mo], pad_motions: &[Mo], chord_motions: &[Mo],   // motions
    chord_echoes: &[Echo],                                           // echoes
    pad_textures: &[Tex], textures: &[Tex],                          // textures
}
```

- `chains::motions`・`echoes`・`textures` はジャンルで変わる役割 (主旋律・パッド・コード) だけ `ChainDef` に移し、ジャンルに依らない
  役割 (歌メロ・アルペジオ・鍵盤・その他) は関数に残した。`verbs` はジャンルに依らないので触っていない。
- `inversion::grammar` のガード (トランスはドロップ以外、EDM はビルド・ブレイク・ヴァースだけ) は `only` (空 = すべて) と `skip` にした。
- `lead_layers::table` の 11 個の静的な表 (`HOUSE` など) は lead_layers.rs に残し、ジャンルは参照だけ持つ (部品)。
- `compose_melody` のダンス系の主題のスタイルの `match` は `climb_last_drop` と同じ表だったので、同じ `hook_style` にした
  (計画の一覧の外。ユーロビート・チップの枝は系統の判定なので 4d)。

**表にしなかったもの (理由)**:

- `sound::choose`・`choose_layers` (リード・ベース・コード・アルペジオ・揺れ物・パッドの音色の候補): 計画の一覧に無かった。
  中身はハウス・トランス・EDM・ユーロビートの 4 つだけが使い、`instruments` の手続きの中でしか意味を持たない sound.rs の内部の型
  (`Lead`・`Bass`・`Chords`・`Arp`) の候補なので、`instruments` と一緒に 4e でフックに寄せる。
- ending.rs の残り (セットアップのベースのトラック名が系統で変わる、トランスはフィルタを開くイントロでも従来のまま): 系統と個別の判定 (4d)。

**確かめ方**: 4.1.14 と同じ (各コミットで baseline 256 一致・Endless の列・`generate` の時間・明るさ × ジャンル 330 曲)。
`bench` は main (d8988ca) と交互に 2 回ずつで揺れの範囲。

#### 4.1.16 段 4d の実施の記録 (1: 系統への寄せ、2: plan)

方針 (統括との合意): 目的は新しいジャンルを足すときに触る場所をジャンルのファイルに集めることで、`Genre::` の参照を 0 にすることではない。
フラグは「新しいジャンルを足す人が 1 行で意味を理解して選べるもの」だけにし、1 ジャンルしか真にならないもの
(ディープハウスのビルドの減三和音よけ・サイのフリギアの VIIsus4 など) は残して 4e でジャンルのフックに含める。

**4d-1 系統への寄せ** (ファイルごとに 1 コミット): `== Genre::Eurobeat` / `Chiptune` の判定のうち、文法と編曲の型に当たるものを
`family()` に替えた。組み込みでは同値で、Euro・Chip の系統を持つデータのジャンルでも同じ処理が走る (意図どおり)。

- compose.rs: セクションの名前 (sabi)・ビルドの素材 (`rising`)・キメ・`compose_melody` の外側の分岐・chop_euro・spread_plan・
  underpin・emit_melody・layer_copies。
- form.rs: 構成の文法の分岐 (`euro`・`chip` はジャンルを受け取り、そのジャンルのイントロの重みを使う)・抜くトラック。
- harmony.rs: 一時転調の行き先・手法、上げる転調の手法、予兆の型。
- transition.rs のオーケストラヒット、fingerprint.rs の `drums_recent`、lead_layers.rs のチップのリード。
- 系統に寄せなかったもの: 複数のジャンルが並ぶ表の腕 (`intro_bass`・`p_orch_fill`・expression の量など。4d-4)。

**4d-2 plan** (塊ごとに 1 コミット):

```rust
HarmonyDef {
    …,
    hook_colors: f64,            // サビの素材の借用和音の確率 (0 は入れない。乱数も引かない)
    lift: Lift,                  // 上げる転調: Never / Last (最後の山で必ず) / Chance(p) (ドロップ 2 つ以上で、明るさで増減)
    lift_semis: &'static [i32],  // 上げる幅の候補 (1 つなら引かない)
    lift_m3: bool,               // 2 割で短 3 度上げる (専用の乱数)
    away: f64,                   // 一時転調の確率
    diatonic: bool,              // 短調の V を v に戻す (テクノ・サイ)
}
RhythmDef { …, chords, arp, perc: &'static [&'static str] }   // パターンの候補 (1 つなら引かない、"" は鳴らさない)
Rng::pick_or_only                                              // 候補が 1 つなら引かずにそれ
```

- 上げる転調の山は系統で決める (チップは主題 A、他はドロップ)。`Lift::Chance` の短絡 (`drops > 1 && rng.chance(..)`) は元の順のまま。
- 転調の幅は、転調しないジャンルでも元のとおり乱数を引く (`lift_semis` を `&[1, 2]` にしてある)。
- plan に残したもの: EDM のヴァースの進行 (4d-3 でヴァースの予告と一緒に)、ディープハウスの `no_dim`、サイの VIIsus4 (どちらも 1 ジャンルだけ。4e のフック)。

**確かめ方**: 4.1.15 と同じ。`bench` は main (f5b08f7) と交互に 2 回ずつで揺れの範囲。

#### 4.1.17 段 4d の実施の記録 (3: dance_section・compose_melody、4: transition・expression・drums ほか)

```rust
pub(crate) arrange: ArrangeDef,       // compose.rs (新設)
pub(crate) struct ArrangeDef {
    house: bool,          // ハウスの編曲: 主旋律がピアノ、サビの終止を開く、7 度のパッド、シェイカー、伴奏のコードを深めにカット
    build_arp: bool,      // ビルドでアルペジオのフィルタとディレイを開いていく
    fall: bool,           // ドロップ・ブレイクの頭のフォール
    bridge_arp: bool,     // ブリッジ (C メロ) でアルペジオ
    break_hat: bool,      // ブレイクの後半に裏打ちのハット
    build_lead: bool,     // ビルドのロールに直前の主旋律の断片を持ち込む (テクノ・ダブステップは false)
    verse_tease: Tease,   // None / HalfTime (主題を倍の長さで、コードも主題の進行を伸ばす。EDM) / Fragment (後半に断片。トランス)
    climax_shaker: bool,  // 山のブロックで高域のパッドの代わりにシェイカーの 16 分
    climax_grid: Grid,    // straight (既定、省略可) / triplet (最後の山のドロップの全トラックを 8 分 3 連に。hardstyle。docs/genre_character.md 5.5 区切り 5)
}
pub(crate) transition: TransitionDef, // transition.rs (新設)
pub(crate) struct TransitionDef {
    orch_fill: f64, long_rev: &[(f64, f64)], rev_crash: f64, rev_kick: f64, uplift: bool,
    impact: (f64, f64), downlift: bool, chimes: (f64, f64),
}
SoundDef  { …, expression: f64, filter_lfo: bool, steady: &[&str], drum_mix: DrumMix, swing: Option<(&[f64], &[&str])> }
DrumMix   { kick, backbeat: Backbeat::{Clap, DubSnare, GatedSnare}, hat_tone, hat_vol, hat_lp, ohat_vol, notch: bool }
RhythmDef { …, intro_bass: &[(&str, f64)] }
```

- `steady` (自分のオートメーションで動くトラック: 強弱・フィルタの LFO を掛けない) はダブステップの `bass` とトランスの `chords`。
  vary.rs の同じ 2 トラックの扱いは違う (ダブのベースは音源を揺らさない、トランスゲートは包絡だけ揺らさない) ので、`steady` には寄せず残した。
- ドロップの頭のオーケストラヒットはユーロビートの判定を系統に替えた (`orch_hits` と同じ)。
- 残したもの (4e のフック): dance_section のヴァース・ドロップの上物のジャンルごとの中身、テクノのビルド、ニューディスコの駆け上がり、
  `generate` の後処理、`define_tracks` のジャンルごとのトラック、旧 4 ジャンル (ハウス・トランス・EDM・ユーロビート) の
  `choose`・`choose_layers`・`instruments`・`leads`・`bass`・`pad`・`chords`・`lead_alt`・`fit_bass`、vary.rs の 4 か所。

**確かめ方**: 4.1.15 と同じ。`bench` は main (896cc64) と交互に 2 回ずつで揺れの範囲。

#### 4.1.18 段 4e の実施の記録 (1: 持ち回りを `&'static GenreDef` に、2: ジャンルのファイルとフック)

**4e-1**:
- 作曲の中の持ち回り (`Plan::genre`・関数の引数) を `&'static GenreDef` にした (`Genre::def()` の線形探索が消える)。
- `generate(Genre, …)` は `generate_def(&'static GenreDef, …)` の包み。CLI・GUI・DJ・再開ファイル・`next_genre`・`bpm_range`・`Endless`
  の公開の入口は `Genre` のまま (テストの `Genre::X` 231 か所もそのまま。内部の関数を呼ぶテストに `.def()` を足しただけ)。
- `family()` をやめて `GenreDef::family` を直接見る。残りの個別のジャンルの分岐は `GenreDef::genre` (enum) で比べる。
- `GenreDef::genre` を `Option<Genre>` にするのは、内部の `match g.genre` が無くなる 4e-4 の終わりに回した
  (先に変えると、残りの分岐すべてに `Some(..)` と None の腕が要る。データのジャンルが来る 4f より前なら害が無い。4.1.19 で実施)。

**4e-2**:
- sound/<ジャンル>.rs (テクノ・ディープハウス・ダブステップ・シンセウェーブ・ニューディスコ・サイ) を genre/<ジャンル>.rs へ移した
  (移動だけのコミット)。値 (`DEF`)・旋律の語法 (`Style`)・音色 (`tracks`)・フックが 1 ファイルに揃う。
- `GenreDef::hooks: Hooks` (どれも `Option<fn>`。None は系統の既定):

```rust
pub(crate) struct Hooks {
    tracks: Option<fn(&mut Builder, &Plan, bool)>,                  // 上物のトラックの定義 (引数はゴーストキックの有無)。None は既定の音色の型
    rework: Option<fn(&mut Builder, &Plan)>,                        // 4 つ打ちで組んだ編曲に手を入れる (ダブのハーフタイム・シンセウェーブのヴァースのキック)
    arranged: Option<fn(&mut Builder, &Plan)>,                      // 編曲の後・主旋律の前 (ディープ・ニューディスコの 9 度の差し替え)
    mixed: Option<fn(&mut Builder, &Plan)>,                         // ギャップの後・強弱の前 (ダブのベースの主役の場面)
    finish: Option<fn(&mut Score, &Plan)>,                          // 譜面にした後 (テクノのランブル・ディープの音量の補正)
    verse: Option<fn(&mut Builder, &Plan, &Sec)>,                   // ダンス系のヴァースの上物。None は既定 (コードとパッド)
    drop: Option<fn(&mut Builder, &Plan, &Sec, Option<u32>)>,       // ダンス系のドロップの上物 (引数は山のブロックの頭)
    build: Option<fn(&mut Builder, &Plan, &Sec)>,                   // ダンス系のビルドの上物 (テクノのスタブ、ニューディスコの駆け上がり)
}
```

- ハウス・トランス・EDM のヴァース・ドロップの上物も、それぞれのジャンルのファイルの `verse`・`drop` にした (EDM のヴァースとユーロビートは既定)。
- `fx!` を他のモジュールから使うと clippy の `needless_update` が出るので、マクロの中で許した。
- `Builder`・`Plan`・`Sec` を `pub(crate)` にした (フックの型に出るため)。

**確かめ方**: 4.1.15 と同じ。公開の入口に触ったので `-p ibgm-player`・`-p infinity-bgm` の `genre`・`resume` のテストも流した。
`bench` は main (4df6e75) と交互に 2 回ずつで揺れの範囲。

#### 4.1.19 段 4e の実施の記録 (3: 旧 4 ジャンルの音色、4: 残りの個別の判定と `Option<Genre>`)

**4e-3** (sound.rs の `Genre` の参照 約 50 → 0。sound.rs は 3230 → 2639 行):
- `SoundDef::classic: Option<&'static ClassicSound>`: 旧 4 ジャンル (ハウス・トランス・EDM・ユーロビート) の音色の型。
  一般化はしていない。各ジャンルの値は、そのジャンルのファイルの `const CLASSIC` に置く。
  - 内容は `choose`・`choose_layers` の候補 (lead・bass・chords・arp・motion・hall・pad・pad2 の確率・sub)、
    `fit_bass` の acid の代わり、ベースを明るくするか、パッドのポンピングの深さ、主役のフィルタを開くか、
    lead2・keys・vox の (音源の関数, 音量)。
  - None のジャンル (`Hooks::tracks` で作るジャンルとチップチューン) は、sound.rs の `NO_CLASSIC` (候補 1 つずつ) で同じ回数だけ乱数を引く。
    値は使わない。チップチューンは乱数の後半 (delay・scoop・bits) だけを使う。
- 1 行の分岐のうち、EDM のスタブのサイドチェインと矩形波重ねのリードのサイドチェインは消した。EDM はその音色を選ばないので、届かない分岐だった。
  `Lead::Chip` とその腕 (チップチューンは `leads` を呼ばない) も同じ理由で消した。
- `SoundDef` に足した項目:
  - `ghost`: ゴーストキック。
  - `lead_alt: &[fn() -> Instrument]`: 主旋律の替え。
  - `drum_clash`: 旧 `DRUM_VAR_CLASH`。
- `Hooks` に足した項目:
  - `instruments: Option<fn(&mut Builder, &Plan, &mut Rng)>`: 楽器系の音源。
    `euro_split_riff`・`EURO_SABI_VOL` はユーロビートのファイルへ移した。
  - `orch: Option<fn(&mut Builder)>`: 合いの手の音。EDM・トランスの ORCH5 は sound.rs の部品 `rave_orch` を共有する。
- `hp`・`echo`・`amp`・`track_preset`・`tail`・`synth`・`adsr`・`vibrato`・`swap`・`swap_inst`・`copy_notes`・`move_secs` は、
  ジャンルのファイルから使う部品として `pub(crate)` にした。

**4e-4**:
- 次の判定を値にした (各 1 行で意味が読めるもの)。
  - `HarmonyDef`: `iv_over_v` (サビ前の IV/5)、`build_no_dim` (ディープハウス)、`sus_seven` (サイの VIIsus4)。
  - `FormDef::valleys` (曲に 1 つは要る谷。ハウス・ディープは `[Break]`、ニューディスコは `[Break, Quiet]`)。
  - `ArrangeDef`: `intro_backbeat` (トランスは false)、`lead_loops` (テクノ)。
  - `SoundDef`: `lead_harm` (主旋律の 2 声目の度数の順。チップチューン・EDM)。
  - `SoundDef::vary: VaryDef`: `keep_bass` (ダブステップ)、`keep_env` (トランスの chords)、`hall` (トラックごとのリバーブの大きさの範囲。ハウス・トランス)。
- 揺らぎのリバーブの範囲は `size.max(lo).min(hi)` にした。範囲の無いジャンル (0〜1) では値が変わらない。後の `clamp(0.3, 0.95)` も同じ。
- chains.rs の `verbs`・`echoes` の `match (g.genre, grp)` は、腕がどれも `_` だったので `match grp` にした。
- **`GenreDef::genre: Option<Genre>`** (None は組み込みでないジャンル)。
  - `Genre::of` は `and_then`、`FromStr` は組み込みでなければエラー。
  - main.rs の `--genre` は `parse::<Genre>()` にした (4f で `generate_def` に替える)。
- 作曲の中で `Genre` を見る所は無くなった。残りは公開の入口だけで、4f で `&'static GenreDef` (か名前) に替える:
  - `generate`・`bpm_range`・`next_genre`・`Endless` (pool・直近のジャンル)・`GENRES`。
  - `title` (`Genre::of_score`・`theme_weight`)。
  - `fingerprint` (`Genre::of(..).family`)。
  - 譜面のジャンル名の正規化 (compose.rs・fingerprint.rs の `Genre::of(s.genre).map_or(..)`)。
- `BUILTIN` (const の配列) が clippy の `large_const_arrays` に当たるようになった。`GENRES` (const) を作るのに const が要るので許した
  (実体は `REGISTRY` (static) の 1 つ)。

**確かめ方**:
- 各コミットで 4.1.15 と同じ確認をした (baseline 256・Endless の列・明るさ × ジャンル 330 曲・`generate` 66 曲の時間)。
- 触った所のテストをフィルタで流した (45 件。chain_types_sane を除く)。
- `-p ibgm-player`・`-p infinity-bgm` の `genre`・`resume` も流した。
- `bench` は main (f32ef19) と交互に 2 回ずつで揺れの範囲。

#### 4.1.20 段 4f の計画 (案)

**progressive house の下書き** (今の `GenreDef` の項目をそのまま YAML にした形)。
印の意味は次のとおり。
- 無印: 値として書ける。
- `# 名前`: 組み込みの部品を名前で借りる (4b の繰り延べ分)。
- `# 足りない`: 今の項目では書けない。

```yaml
format: 1
genres:
  example/prog/progressive_house:
    label: Progressive House
    family: dance                       # dance / euro / chip
    bpm: [122, 126]
    scales: {minor: 0.55, dorian: 0.25, major: 0.2}
    mood_scales: [lydian, major, mixolydian, dorian, minor, phrygian]
    master_volume: 1.1
    themes: {night: 1.0, sky: 0.8, ocean: 0.6}
    feel_energy: 0.8
    hook_style: trance                  # 名前 (melody::Style。旋律の語法)
    form:
      shape: progressive                # 構成の型 (省略時は drop_break)
      intro: [0.3, 0.5, 0.2]
      gap: 0.3
      gap_fills: {snare: 0.5, kick: 0.2, swell: 0.3}
      long_swell: true
      intros: {standard: 0.5, filter_open: 0.3, drums_first: 0.2}
      outros: {strip: 0.3, filter_close: 0.4, beat_only: 0.3}
      valleys: [break]
      dance: {arcs: {two: 0.4, three: 0.3, rising: 0.3}, verse16: 0.7, build16: 0.8, fake: 0.0, double: 0.2, tail_verse: 0.3,
              outro16: 0.6, half_draw: false, break32: true, epic_bridge: false, quiet: 0.0, valleys: {br16: 0.6, br32: 0.4}}
    rhythm:
      bass: [bass_roll, bass_roll16, bass_off, bass_gallop16]   # 名前 (PATTERNS)
      sparse: [bass_off]
      dense: [bass_roll16, bass_roll]
      fill: 0.4
      accent_scale: 0.6
      accents: {"332": 0.3, "8th": 0.4, stop: 0.3}
      drums: [[hat16], [hat8], [clap], [off], [perc_house]]      # 名前 (刻み。今は HAT16 などの const の束)
      setup_bass: bass_off
      chords: [stab_off]
      arp: [arp_updown, arp_up, arp_pedal]
      perc: [perc_house]
      intro_bass: {bass_off: 0.6, bass_off16: 0.4}
    harmony: {hook_shapes: {}, colors: {add9: 0.4, sus2: 0.3, "7": 0.3}, dim: 0.0, sus: 0.3, builds: {rising: 0.4, "drop loop": 0.4, hold: 0.2},
              hook_colors: 0.3, lift: never, lift_semis: [], lift_m3: false, away: 0.0, diatonic: false,
              inversion: null, iv_over_v: false, build_no_dim: false, sus_seven: false}
    progs: trance                       # 名前 (ProgDef。組み込みのジャンルの進行の表を借りる。書くなら [ ["1 | 6 | 3 | 7", "…"], … ])
    sound:
      kit: house                        # 名前 (組み込みかデータのキット)
      kick_tune: {pick: [-1, 0]}
      chimes: [10, 19.0, -6.0, 1.0, 0.3]
      percs: [{kind: rim, tone: 0.6}, {kind: shaker}, {kind: tom, kit: true, tune: 5.0}]
      lead_db: []                       # 足りない (lead_alt を使うなら計測値が要る。4f は lead_alt を空に限る)
      chains: {lead_motions: [chorus, off], pad_motions: [chorus, phaser], chord_motions: [chorus, off],
               chord_echoes: [dotted, eighth], pad_textures: [clean], textures: [clean, warm]}
      lead_layers: trance               # 名前 (lead_layers::Table。`bad` が関数なので値では書けない)
      expression: 1.0
      filter_lfo: true
      steady: []
      drum_mix: {kick: 0.5, backbeat: clap, hat_tone: 0.5, hat_vol: 0.24, hat_lp: 12000, ohat_vol: 0.16, notch: false}
      swing: null
      ghost: true
      live: []                          # 生ドラム寄りに鳴らす種類 (例: [snare, tom, hat])。省略で空
      drum_clash: []
      vary: {keep_bass: false, keep_env: [], hall: []}
      lead_harm: null
      lead_alt: []                      # 足りない (今は fn() -> Instrument。TrackDef にすれば書ける。下)
      classic:
        lead: [supersaw, trance]        # 名前 (Lead・Bass・Chords・Arp の型の名前)
        bass: [trance_rolling, saw_pluck]
        acid_alt: saw_pluck
        chords: [gate_pad, pluck]
        chords_by_lead: []
        arp: [pluck, bell]
        motion: [chorus, phaser]
        hall: [0.78, 0.85, 0.92]
        pad: [warm_pad, sweep_pad]
        pad2: 0.6
        sub: true
        bright_bass: false
        pump: 0.55
        open_lead: true
        lead2: {synth: {preset: trance_pluck, attack: 0.001, decay: 0.25, sustain: 0, release: 0.15, voices: 4}, volume: 0.16}  # 足りない → TrackDef
        keys:  {synth: {preset: fm_epiano, decay: 1.0, sustain: 0.2, release: 0.5, voices: 6}, volume: 0.3}
        vox:   {synth: {preset: string_pad, attack: 0.08, voices: 4}, volume: 0.18}
    arrange: {house: false, build_arp: true, fall: true, bridge_arp: true, break_hat: true, build_lead: false,
              verse_tease: fragment, climax_shaker: true, intro_backbeat: true, lead_loops: false}
    transition: {orch_fill: 0.0, long_rev: [[16, 0.5], [8, 0.5]], rev_crash: 0.8, rev_kick: 0.3, uplift: true,
                 impact: [0.3, 0.2], downlift: true, chimes: [0.3, 0.3]}
    # hooks: 書けない (関数)。データのジャンルは全部 None (系統の既定) に限る
```

**足りるもの・足りないもの**:
- **足りる**: 数値・確率・重みの表、enum の名前 (系統・スケール・イントロ / アウトロの型・谷・`Lift`・`Tease`・チェーンの型・ドラムの種類)、
  パターン名、進行の文字列、旧 4 ジャンルの音色の型 (`classic`)。progressive house はトランス寄りの音色の型と既定のフック
  (ヴァースはコードとパッド、ドロップはコード・パッド・アルペジオ) で作れる見込み。
- **名前で借りる (4b の繰り延べ分)**。読み込みの中で 1 回、名前を静的な参照に替える:
  1. `hook_style` (`melody::Style`。組み込み 11 + EURO_RIFF / A / B)
  2. パターン (`PATTERNS`。bass・chords・arp・perc・accents・intro_bass・setup_bass)
  3. 刻み (`drums` の 5 部品。今は `HAT16` などの const)
  4. 進行の表 (`progs`。ジャンル名で借りるか、文字列で書く)
  5. 主旋律の層 (`lead_layers::Table`。`bad` が関数なので名前だけ)
  6. キット・プリセット (組み込みとデータ。段 3 の登録簿)
  7. 音色の型の名前 (`Lead`・`Bass`・`Chords`・`Arp`・`Motion`・パッドの `Preset`)

  上物 (`uppers::TABLE`) は `Hooks::tracks` のジャンルだけが使うので、4f では借りない。
- **足りない**:
  1. 上物の音色 (`classic.lead2`・`keys`・`vox`、`lead_alt`)。今は `fn() -> Instrument` なので **`TrackDef`** にする (下)。
  2. `lead_db`: 計測値。4f のデータのジャンルは `lead_alt` を空に限るので要らない。
  3. `hooks`: 関数なので書けない。データのジャンルは全部 None。系統の既定で足りないジャンルは Rust で書く (組み込みか、将来の WASM)。

**`TrackDef` の案** (一般化しない。今の `fn() -> Instrument` と音量の組を値にするだけ):
`TrackDef { synth: SynthParams (譜面の synth と同じ書き方。preset + 差分), volume: f32 }`。
- 読み込みは段 3 のデータのプリセットと同じ (`preset:` は組み込みかデータのプリセット、残りは差分)。
- チェーンは役割の共通のもの (`leads` の lead2・keys・vox のチェーン) のままで、ジャンルからは変えない。
- 組み込みのジャンルの `fn() -> Instrument` は Rust の関数のまま残す (`TrackDef` に寄せると移し替えの手間だけ増える)。
  型は `enum Voice { Fn(fn() -> Instrument), Data(TrackDef) }` のように両方を持つ。

**置き方と検証** (`<保存先>/plugins/{作者}/{プラグイン}/*.yaml` の `genres:`。段 3 の `presets:`・`kits:` と同じファイル形式・同じ読み込み):
- 名前は `作者/プラグイン/名前` (組み込みと衝突しない)。表示名 (`label`) は 64 文字まで。別名は持たない。GUI の系統 (`group`: `house`・`techno`・`trance`・`bass`・`hardcore`・`retro`・`other`) は省略でき、既定は `other` (その他。2026-12-14 追加、作曲には使わない)。
- 段 3 の制限をそのまま使う: 256 KiB・64 ファイル・深さ 16・未知の項目・重複したキーは拒否。
- 加えてジャンルごとに次を検査する。外れたジャンルは読まない。エラーは `ファイル:行: 内容`。
  - **大きさ**: 1 ファイルのジャンルは 16 個まで、表の長さは 64 まで、文字列は 256 文字まで。
  - **範囲**:
    - テンポは 60〜200 で、下限 ≤ 上限、幅 2 以上。
    - 確率は 0〜1。音量・倍率は 0〜4。NaN・無限大は拒否。
  - **重み**: 重みは 0 以上の有限の値。重みの表は空でなく、合計が 0 より大きいこと。
  - **名前の参照**:
    - 上の 1〜7 の名前が登録簿にあること。綴りの違いは、近い名前を添えてエラーにする。
    - 進行・パターンの文字列は、組み込みと同じ解析を通ること。
    - `classic` の型の名前は serde の enum で検査する。
  - **系統ごとの必須**: dance は `form.dance`・`rhythm.drums`・`classic` が要る。今は `expect` で取り出しているので、無いと作曲でパニックする。
  - **試し作曲** (段 3 の試し鳴らしに当たる):
    - 読み込みの最後に seed 1・2 で 2 回ずつ作り、譜面が一致することを見る。
    - パニックは `catch_unwind` で捕まえて、そのジャンルを拒否する。1 曲 2 秒の締切もある。
    - 描画はしない。譜面の検査 (4 小節の格子・セットアップは打楽器だけ) は安価なので入れる。
- 読み込むのは起動時に 1 回 (段 3 と同じ)。作曲の中で名前を引かない。

**種の塩**: `seed_salt` は名前 (`作者/プラグイン/名前`) の FNV-1a 64 bit に最上位のビットを立てた値。
- 組み込みは 1〜11 なので衝突しない。
- データのジャンルどうしで同じ値になったら、両方を拒否する (読む順で結果が変わらないよう、段 3 の名前の衝突と同じ扱い)。
- 名前を変えると曲も変わる (塩が名前で決まるため)。

**入口への入り方**:
- **登録簿**: `genres()` は組み込み 11 の後に、データのジャンルを名前順で並べる。
  - 実体は起動時に 1 回作る `OnceLock<Vec<&'static GenreDef>>` (データの分は `Box::leak`)。
  - 組み込みだけのときの並び (= `next_genre` の乱数の結果) は今と同じ。
- **GUI のトグル**: `genres()` から作っているので、そのまま増える。
  - 状態ファイルは名前で持つので、プラグインを外しても他のトグルはずれない。
  - 「全部 ON は空 (= 全ジャンル)」なので、**新しく入れたデータのジャンルは既定で ON** になる。この扱いは決めてもらう。
- **`--genre`**: `parse_genre` (登録簿) で引き、`generate_def` で作る。main.rs の `parse::<Genre>()` を戻す。
- **再開ファイル**:
  - ジャンルは名前で持つ。外したデータのジャンルは今と同じく無視する。
  - そのジャンルで作った譜面は自己完結しているので、データのプリセット・キットを使っていなければ、プラグインが無くても鳴らせる。
- **「7 曲に 2 曲まで」・テンポ域での次の曲選び**:
  - `next_genre`・`Endless` の pool と直近のジャンルを `&'static GenreDef` にする。比べるのは名前。
  - テンポ域は `def.bpm` をそのまま使う。
  - データのジャンルが有効なら pool が増えるので、その環境の曲順は変わる (組み込みだけのときは変わらない)。
- **曲名・指紋**: `title` は `def.themes`、`fingerprint` は `def.family` を名前から引く。
  登録簿に無い名前 (外したジャンルの譜面) は、今の「登録簿に無い」扱いのままにする。

**適合テストの要否**:
- `crates/conformance` は作らない案。第三者に配るものは、上の「試し作曲」(読み込み時に毎回走る) で足りる。
- 本体の側では、見本の progressive house (`examples/plugins/example/prog/genres.yaml`) を読み込み、
  `GENRES` を回す横断のテスト (スケール外の音・衝突・`melody_quality`・4 小節の格子・セットアップ・音量) で `genres()` も回す。
  データのジャンルの読み込みの不具合はここで見つかる。
- 作者が手元で確かめる入口は、まず `generate --genre 作者/プラグイン/名前` と `play --stop-after` で足りる。
  検査だけのサブコマンドは、要望が出てから足す。

**4f の順** (案):
1. 入口を `&'static GenreDef` にする。登録簿は可変長にする (ビット一致)。
2. 部品の名前の表 (上の 1〜7) と `TrackDef`。
3. YAML の読み込みと検証、試し作曲。
4. 見本の progressive house と、横断のテストを `genres()` に広げる。

#### 4.1.21 段 4f の実施の記録 (1: 入口の型と可変長の登録簿)

- `generate`・`bpm_range` は `impl Into<&'static GenreDef>` を受ける (`Genre` から登録簿の項目への `From`)。
  `generate_def` は `generate` にまとめた。
- `next_genre` はジャンルの型を引数にとる (`G: Copy + Into<&'static GenreDef>`) ようにし、ジャンルは名前で比べる。
  テスト・DJ の `&GENRES` はそのまま使える。
- `Endless` の pool と直近のジャンルを `&'static GenreDef` にした。
- `GenreDef::of_score` (旧 `Genre::of_score`) を追加した。title・fingerprint・`After` は、譜面のジャンル名を登録簿から引く。
- 登録簿 `REGISTRY` は `OnceLock<Vec<GenreDef>>` にした。最初に引いたときに組み込み 11 で作る (データのジャンルは 4f-3 で足す)。
- CLI (`generate`・`bench`) は登録簿の項目で持つ。表示名は、組み込みは今までどおり enum の名前、データのジャンルは `label`。
- 確かめ方は 4.1.19 と同じで、すべて一致した。

#### 4.1.22 段 4f の実施の記録 (2: 部品の名前と TrackDef、3: 読み込みと検証、4: progressive house の見本)

**4f-2 (型)**:
- 作曲の表の型 (`FormDef`・`RhythmDef`・`HarmonyDef`・`ProgDef`・`SoundDef`・`ClassicSound`・`ChainDef`・`ArrangeDef`・
  `TransitionDef` ほか) と列挙 (`Arc`・`Valley`・`Lead`・`Bass` ほか) に serde の `Deserialize` を付けた
  (`deny_unknown_fields`、列挙は snake_case)。
- `&'static` の欄は compose/leak.rs の `Leak` で YAML の値を leak する (読み込みは起動時に 1 回だけ)。
  - 表は 64 個まで、文字列は 256 字までに制限した。
  - プリセット名は `PresetName` を通して読む (組み込みとデータのプリセットの両方)。
- 部品の借用 (組み込みのジャンルの名前で、組み込みの値を指す):
  - `hook_style` (主題の語法)
  - `progs` (進行の表。表を直接書いてもよい)
  - `sound.lead_layers`
  - 名前は組み込みのジャンルの id だけで、別名は受けない。
- 上物の音色 `ClassicSound::lead2`・`keys`・`vox`・`SoundDef::lead_alt` は `Voice` にした。
  - `Voice` は組み込みの関数 `Fn`、またはデータの synth `Data` のどちらか。
  - データでは `TrackDef {synth, volume}` と書く。synth は譜面の `synth:` と同じ書き方。
- 曲名 (`title::make`) は登録簿を引かずにジャンルを引数で受ける (試し作曲は登録の前に作るため)。
- `Genre::def()` は登録簿ではなく組み込みの表から引く。
  - 登録簿を引くと、試し作曲の途中で登録簿が組み込みだけで決まってしまうため。
  - 中身は同じで、比べるのは名前なので、結果は変わらない。

**4f-3 (読み込み)**:
- ibgm-core の `plugins` は `genres:` のキーを受け、名前を検査し (接頭辞・使える文字。ファイルの規則はプリセット・キットと同じ)、
  ファイルの中身を作曲に渡す (`plugins::genre_files`)。
- 作曲の `load_genres()` (compose/genre/data.rs) が `GenreDef` を作る:
  - `id` は名前、`aliases` は空、`genre` は None。
  - 種の塩は名前の FNV-1a 64 bit に最上位のビットを立てたもの。名前か塩が重なったジャンルは両方外す。
  - フックは全部 None (系統の既定の作り方)。
- 検査 (外れたジャンルは読まず、`ファイル:行: ジャンル '名前': 内容` のエラーにする):
  - `.nan`・`.inf` を書いたものは外す。
  - 範囲: 確率は 0〜1、音量は 0〜4。bpm は 60〜200 で幅 2 以上。
  - 重みの表: 空でなく、重みは 0 以上で合計が正。
  - 乱数で 1 つ選ぶ表は空にできない。
  - リズムの部品の名前は、組み込みの譜面の部品か、組み込みのジャンルが使う名前であること。
  - `drum_clash` の添え字。
  - `family` は dance だけ (euro・chip は組み込みのフックが前提)。
  - dance に必須の `form.dance`・`rhythm.drums`・`sound.classic` がそろっていること。
- 試し作曲: seed 1・2 で 2 回ずつ作り、パニックしないこと (`catch_unwind`) と同じ譜面になることを見る (描画はしない)。
  - 締切 (2 秒) は付けなかった。作曲を打ち切るには別スレッドが要り、パニックの捕捉と合わせて仕組みが増えるため。
  - 代わりに、表の長さ (64)・文字列の長さ・入れ子の深さ (16)・1 ファイルのジャンル数 (16) で暴走を防ぐ。
  - 曲の長さは作曲の側が形式で決める (2〜5 分)。
- 登録:
  - 通ったものを登録簿 (組み込み 11 + データ、データはファイル名と名前の順) にする。
  - データのジャンルが無ければ登録簿に触らないので、今までと同じになる。
  - main.rs はプリセット・キットの読み込みの直後に読み、エラーは `プラグイン: …` として出す。GUI はプラグインのエラーの行に並べて出す。
- テスト (`data_genre_*`):
  - 見本が読めて試し作曲を通ること。
  - 組み込みのジャンルが検査を通ること。
  - 外れた入力がパニックせずエラーになること: 範囲外 (bpm 300・pad2 1.5)、重み 0、存在しない名前、65 個の表、
    dance の必須の欠け、NaN、別の作者の名前、euro・chip の系統。

**4f-4 (progressive house の見本)**: `examples/plugins/example/progressive/genres.yaml`。
- 内容:
  - 125〜129 BPM。
  - イントロはフィルタを開く・ドラムからが中心。ブレイクは 16〜32 小節が中心で、ビルドは 16 小節が多め。
  - フェイクのビルドは無し。
  - 音色は supersaw・pluck・暖かいパッド。
  - 主題の語法と進行はトランスから借りる。
  - 上物 (lead2・keys・vox) はデータの synth で書いた。
- 測定 (seed 1〜4、`generate` → `render`):

| seed | RMS (dBFS) | peak (dBFS) | モノラル化 (dB) |
|---|---|---|---|
| 1 | -16.21 | -1.00 | -0.80 |
| 2 | -15.80 | -1.00 | -0.87 |
| 3 | -15.08 | -1.00 | -0.66 |
| 4 | -16.63 | -1.00 | -0.92 |

  目標 (RMS -17〜-14、peak -1.0、モノラル化 -1.5 dB 以内) に入った。
- 今の項目で書けたこと:
  - テンポ・形式 (長いイントロ・ブレイク・ビルド)。
  - フィルタで開くイントロ・閉じるアウトロ。
  - ビルドのフィルタの上昇 (系統の既定の作り方)。
  - 音色の型と上物の synth。
- 書けなかったこと (足さずに記録):
  - ヴァース・ドロップを通して 32〜64 小節かけてフィルタをゆっくり開く展開。
  - 組み込みではヴァース・ドロップのフック (`verse`・`drop`、Rust の関数) が書いている。データのジャンルはフックを持てないので、
    既定のヴァース (コードとパッド) になる。
  - 足すなら「セクションをまたぐフィルタの自動化の表」(トラック名・始まりと終わりの値・小節数) の項目が要る。
    値の項目だけでは収まらないので、段 5 以降で決める。
- 入口の確認 (新しい保存先に置いて):
  - `generate --genre example/progressive/progressive_house` で作曲できる。
  - `play --device null --stop-after 40`: 42 曲のうち 4 曲が progressive house。「直近 7 曲に 2 曲まで」の違反は無し。
  - `gui --quit-after`: 全部 ON (状態ファイルの `genres: []`)。
  - `gui --resume`: progressive house だけ ON・再生中の曲が progressive house の状態から再開すると、次の曲も progressive house。
    状態ファイルにもその名前が残る。
  - プラグインを外して `--resume`: 前の曲 (データのジャンルの譜面) はそのまま再生する。
    - 有効なジャンルは全部 OFF 扱いになり、組み込みの全部から選ぶ。落ちない。
    - 状態ファイルは `genres: []` に戻る。
- 確かめ方:
  - 4.1.19 と同じ。プラグインが無いときは baseline 256・Endless・330 曲すべて一致。
  - `-p ibgm-core` の plugins、`-p ibgm-player` の genre・resume・endless・supplier・chain、アプリの resume・plugin・genre のテストを流した。
  - Windows の check も流した。
  - `bench` は main と交互に回し、揺れの範囲で同じ (他の重い処理と重なる間は大きく揺れる)。

#### 4.1.23 段 6 の実施の記録 (区切り 1: 繋ぎ方の trait と、filter_sweep・echo_out の移行)

**入ったもの**:

- `ibgm-sdk` の `dj` モジュール: `TransitionKind` (trait)・`Link`・`Bars`・`Fit`・`Pos`・`Automation`・`FxReq`・`FADE`・`ramp`・`smooth`。
  `Registry::{add_transition, transition}`。
- `crates/transitions` (`ibgm-transitions`、依存は `ibgm-sdk` だけ): `filter_sweep`・`echo_out`。
- `ibgm-player`: 繋ぎ方の登録簿 `dj::registry()`。本体 (`Transition`・`choose`・表示) は **7 種すべてを trait を通して**扱う。
  まだ移していない 5 種は、dj.rs の中の一時的な実装 `Legacy` (同じ trait) が今までの分岐を持つ。`TransitionKind` (enum) は種類を指す値として残し、
  `def()` で設計図を引く (移した種類は登録簿から、残りは `Legacy`)。
- `ibgm-core`: `Fx::from_kind` (登録簿の種類とパラメータからデッキのエフェクトを作る。出力の検査は組み込みでない種類だけ)。

**trait の形** (`crates/sdk/src/dj.rs`):

```rust
pub trait TransitionKind: Send + Sync {
    fn name(&self) -> &str;                                   // --transition の名前 (第三者は 作者/名前)
    fn label(&self) -> &str;                                  // 表示名
    fn link(&self) -> Link;                                   // Overlap / Tail / Clean
    fn auto(&self) -> bool { false }                          // 自動選択の候補に入るか
    fn weight(&self, fit: &Fit) -> f64 { 0.0 }                // 自動選択の重み (相性で補正した値)
    fn fallback(&self, fit: &Fit) -> &str { "cut" }           // 成立しないときに代わりに試す種類
    fn lens(&self, q: &Bars) -> Vec<usize> { vec![0] }        // 長さの候補 (小節)
    fn start(&self, q: &Bars, len: usize) -> usize;           // 開始小節
    fn fits(&self, q: &Bars, s: usize, len: usize) -> bool;   // 成立するか
    fn span(&self, bl: f64, len: usize, overlap: f64, hold: f64) -> (f64, f64); // B が入る x・終わる x (拍)
    fn holds(&self) -> bool { false }                         // B が届くまでループで待つ (roll)
    fn filters(&self) -> [Option<FxReq>; 2] { [None, None] }  // A・B のデッキのフィルタ
    fn send(&self) -> Option<FxReq> { None }                  // A の送り (ディレイ・リバーブ)
    fn automation(&self, p: &Pos, u: &mut Automation);        // 32 サンプルごとの目標値 (フェーダー・アイソレータ・カットオフ・ウェット)
    fn band_headroom(&self) -> bool { false }                 // 重なる帯域の割合だけヘッドルームを取る (long_mix)
    fn moves(&self) -> bool { false }                         // A の再生位置が飛ぶ (scratch・roll)
    fn a_pos(&self, p: &Pos) -> f64 { p.a0 + p.x }            // A の拍位置 (moves のときだけサンプルごとに呼ぶ)
}
pub struct Bars { pub bars, pub mix_out, pub phrase, pub skip, pub forced, pub b_intro, pub b_setup, pub loop_bars: Option<usize> }
pub struct Fit { pub double_time: bool, pub key_ok: bool, pub tempo_ok: bool, pub cents: f64 }
pub struct Pos { pub x, pub a0, pub bl, pub enter, pub end, pub hold: f64, pub len: usize, pub entered: bool }
pub struct FxReq { pub kind: &'static str, pub params: &'static [(&'static str, Param)] }   // エフェクトの登録簿の名前と、既定値から変える値
```

**形の理由と、計画 (3.3 の案 D1・D2) から変えた点**:

1. **trait にした (D2 寄り) が、中身は「繋ぎの設計図」を返すだけにした**。種類は状態を持たない (実行時のオブジェクトを作らない)。
   曲線・再生位置は x (拍) の純粋な関数で、デッキの読み出し・伸縮・歩み寄り・ヘッドルーム・リミッタ・帯域制限・抽選は本体に残した。
   D2 の懸念 (`Transition` の 30 フィールドが境界に出る) は、境界に出すのを位置 (`Pos`) と状況 (`Bars`・`Fit`) の数値だけにして避けた。
   大半のメソッドは宣言 (長さ・開始・成立・エフェクトの要求) なので、D1 のデータのトランジションは「YAML を読む `TransitionKind` の実装 1 つ」として後から足せる (別の道にしない)。
2. **区分 (`Link`) で本体の扱いを決める**。今まで種類ごとに分岐していた次の 5 か所は、7 種すべてで区分と一致していたので、種類ではなく区分で分けた:
   B が入る小節 (`Clean` だけ setup を飛ばす)、開始位置を過ぎていたとき (`Overlap` は次のフレーズ、他は次の小節)、
   テンポの寄せ方 (`Overlap` は重ねる間に可変速、他は B が入る瞬間)、B の拍の対応 (倍テンポで重ねるのは `Overlap` だけ)、CUE の END (`Overlap` は終わり、`Tail` は B の入り)。
   `Overlap` の成立条件のうちテンポ差 (`OVERLAP_TOLERANCE_BPM` など) と B の長さは本体が確かめる (種類が勝手に緩められない)。
3. **重みは種類が相性 (`Fit`) から計算する**。3.3 の案のデータの `penalties:` (条件名 → 倍率) にしなかった。
   重みの積の順番 (f64) が抽選の結果を決めるので、今の順番 (倍テンポ → キー → テンポ差 → 音程のずれ) を種類の中に保つ方が確かめやすい。
4. **乱数を渡さない**。今の 7 種は乱数を使わない (抽選と、乱数を進める回数は本体)。要る種類が出たら、本体が種を渡す引数を足す。
5. **自動選択に入るのは `auto()` が真の種類だけ** (既定は偽)。候補の並びは組み込みの順 (今の `ALL`) のままで、自動選択の結果は変わらない。
   第三者の種類は `--transition` で指定したときだけ使う (1.5 の「種類を足すと自動選択の結果が変わる」を避ける)。
6. **デッキのエフェクトは名前とパラメータで要求する** (`FxReq`)。本体がエフェクトの登録簿から作り、`cutoff` (フィルタ)・`mix` (送り) に曲線の値を書く。
   今まで dj.rs が `FxSpec::Filter` などの型付きの構造体で作っていたのを、`ParamMap` (既定値 + 上書き) に替えた (値は同じなので PCM は同じ)。
   第三者のエフェクトも要求できる。全種類の要求がエフェクトの登録簿で作れることはテスト `fx_requests_resolve` で見る。
7. **登録簿は player に別に持つ** (`dj::registry()`)。`fx::registry()` (core) に入れなかったのは、core が DJ を知らないため。
8. **選び方 (抽選) そのものを差し替えるプラグインは作らない**。要望が無いことに加え、抽選は作曲の前に決める区分 (`next_link`) と、
   乱数を進める回数 (無限再生の並び全体を決める) に結びついていて、差し替えると既存の並びを保てない。種類ごとの重み・条件・代わりの種類で足りる。
9. 再生中の処理 (ミキサーのスレッド) の呼び出し: `automation` は 32 サンプルに 1 回、`a_pos` は `moves()` の種類だけサンプルごと。
   設計図 (`&'static dyn`) と `link`・`moves`・`band_headroom` は繋ぎの開始時に `Transition` に覚え、サンプルごとに登録簿を引かない。
   メモリの確保は今と同じく繋ぎの開始時だけ (`Transition` とエフェクトの確保。`ParamMap` の `Vec` が増えた)。ロック・パニックは増えていない
   (`registry()` の `LazyLock` は最初の 1 回だけ初期化する。`expect` は今の `new_fx` と同じく組み込みのエフェクトが作れなかったときだけ)。

**移行のやり方** (段 2b と同じ):

- 本体を先に trait だけで動く形にし、移していない種類は `Legacy` (同じ trait の一時的な実装) に今の分岐を集めた。区切りごとに `Legacy` の腕を `ibgm-transitions` へ移す。
- 確かめ方:
  - `scripts/baseline.sh compare` (256 ファイル。`mix --transition all` の auto / off の 14 本を含む) が一致。
  - **一時テスト `dj::tests::stage6_golden`** (`#[ignore]`、段 6 の間だけ置く): baseline の mix が通らない分岐を、変更前の dj.rs に同じテストを足して書き出した結果 (12395 行) と比べる。
    - 計画: テンポの組 8 (倍・半テンポ、差が大きい組を含む) × 曲の長さ 4 (12・9 小節の短い曲を含む) × 固定 8 (自動 + 7 種) × スキップ × 区分 4 × ループ長 3 × 伸縮 auto / off、
      seed 6 個・直前の種類・開始位置をずらしたときの `Plan` と乱数の状態。
    - 実際の曲 (tests/fixtures の 2 曲): 固定 8 × 伸縮 auto / off / fixed(1.03) × スキップ (2 位置) の PCM のハッシュ・記録・表示 (`transition_info`・`view`・`speeds`)。
    - 次の曲が遅れる (ループで待つ・待ちの途中で届く・スキップしてから届く) と、`next_link` からの自動選択の連鎖 (12 seed × 6 曲)。
    - echo_out のウェットを 0.6 → 0.6001 にすると失敗することを確かめた。
  - `play --device null --seed 1 --stop-after 20` の繋ぎの列 (種類・テンポ・伸縮) が変更前と同じ。underrun 0。
- 見つけたこと (変えていない): 短い曲で、重ねる種類の開始位置を過ぎていると `kb.div_ceil(8) * 8` が曲の外に出て、`meet` の `a.meta.bars[bar]` が
  範囲外でパニックする (変更前から。一時テストでは結果として比べている)。次の曲が届くのがミックスアウト位置の直前で、曲の小節数が 8 の倍数でないときに起こりうる。
  直すと繋ぎの選び方が変わる (その組では重ねる種類が候補から外れる) ので、この段とは別に直す。

**残りの区切り**:

- 2: `cut`・`reverb_out`・`long_mix` (アイソレータと `band_headroom`)。
- 3: `scratch`・`roll` (`moves`・`a_pos`・`holds`。ループで待つ繋ぎは本体が登録簿の `roll` を使う)。ここで `Legacy` が無くなる。
- 4: `TransitionKind` (enum) を登録簿の種類を指す値に替え、GUI の表示名 (ui.rs の `kind_label`)・USAGE の一覧・`--transition` を登録簿から出す。
  最初の第三者の形のプラグインを `crates/plugins/` に (自動選択に入れない)。一時テストを消す。

#### 4.1.24 段 6 の実施の記録 (区切り 2・3: 残りの 5 種の移行と `Legacy` の削除)

- 区切り 2: `cut`・`reverb_out`・`long_mix` を `ibgm-transitions` へ。`long_mix_eq` (アイソレータの入れ替え) と reverb_out の音量の釣り合いの定数も一緒に移した。
- 区切り 3: `scratch`・`roll` を移し、`Legacy` を消した。スクラッチの動き (`scratch`・`rub`・`spin`・`SPIN`・`SPIN_SPEED`) と
  ロールの段階 (`roll_phases`) も crate へ (dj.rs のテストが使うので `pub`)。
- これで 7 種すべてが登録簿にあり、`TransitionKind::def()` は登録簿を名前で引くだけ。登録順 (`KINDS`) は今の `ALL` と同じ並びにした
  (区切り 4 で候補の並びを登録順にしても自動選択が変わらないように)。
- 次の曲が間に合わないときのループで待つ繋ぎは、まだ enum の `TransitionKind::Roll` から登録簿の `roll` を引く (区切り 4 では組み込みの定数 `TransitionKind::Roll` のまま残した。待ちのループは本体の機能で、組み込みの roll を使う約束)。
- 確かめ方: 各区切りで `scripts/baseline.sh compare` が 256 一致、`stage6_golden` が変更前の 12395 行と一致、`dj::`・`engine::` のテスト。
  区切り 3 の後に `play --device null --seed 1 --stop-after 20` の繋ぎの列が変更前と同じ。
- 気づいたこと (変えていない): roll の `a_pos` はサンプルごとに `roll_phases` を呼び、そのたびに小さな `Vec` を確保している (変更前から。
  ミキサーのスレッドで、ロールの後半だけ)。直すなら配列を返す形にする (値は同じ)。

#### 4.1.25 段 6 の実施の記録 (区切り 4: 種類を指す値・登録簿からの一覧・`brake`・パニックの修正)

コミットを 5 つに分けた (どれも `scripts/baseline.sh compare` 256 一致):

1. `roll_phases` を確保しない形 (イテレータ) に。roll の `a_pos` がサンプルごとに `Vec` を確保していた (4.1.24)。値は同じで、一時テストも一致。
2. **`TransitionKind` を enum から「登録簿の種類を指す値」に** (`TransitionKind(&'static dyn sdk::TransitionKind)`、`Copy`)。
   - 同じかどうか・ハッシュは名前で。`Debug` は名前を語ごとに大文字で始めたもの (`long_mix` → `LongMix`、enum だったときと同じ表示)。
   - 組み込みの 7 種は定数 `TransitionKind::Cut` などで残した (テスト約 100 か所と、次の曲を待つループの `Roll`)。
     enum の腕でのパターンマッチは使えなくなった (テストの数か所を `==` に直した)。
   - `TransitionKind::registered()` (登録簿の全種類、登録順) が、自動選択の候補・`--transition` (`parse`)・GUI の選択肢・USAGE の一覧の元。
     `TransitionKind::ALL` は組み込みの 7 種のまま (`mix --transition all` と baseline の 14 本を変えない)。
   - 表示名は種類の `label()`。手書きの `ui.rs` の `kind_label` と USAGE の一覧 (1.3 の手で直す 2 か所) は無くなった。
3. **繋ぎ方プラグイン `dj-brake`** (`crates/plugins/dj-brake`、依存は `ibgm-sdk` だけ。3.3.1)。自動選択には入らない。
   - 確かめたこと: `mix --transition brake` (クリック 7.5・無音 0.04 秒・NaN 0)、`gui --device null --transition brake` で状態ファイルに `transition: brake`、
     `dj::tests::plugin_kind_only_when_forced` (名前で引ける・指定すれば使う・自動選択 300 回で選ばれない)、`every_transition_is_clean` に登録簿の全種類を通す、
     クレートの中のテスト 2 件 (止まるまで速さが単調に落ちる・飛ばない、後半で下がる)。
4. **4.1.23 で見つけたパニックの修正**: 重ねる種類の開始位置を過ぎて、次のフレーズの頭が曲の外になるとき、その種類を成立させない
   (固定していれば今の代わりの種類の規則で重ねない種類へ)。開始小節が曲の外なら「過ぎている」扱い (`ahead`) にもした (プラグインの `start` が曲の外を返しても落ちない)。
   - 再現テスト `overlap_past_the_last_phrase_falls_back` (12 小節の曲で 9 小節目から。修正前はパニック)。
   - 落ちない条件で変わらないこと: baseline 256 一致。一時テストで変わった 1536 行は、修正前にパニックしていた行 (同じテストで印を付けて数えた) とちょうど同じ。
5. 一時テスト `stage6_golden` を消した (上の確認の後)。

- `play --device null --seed 1 --stop-after 20` の繋ぎの列は変更前と同じ (区切り 4 の後)。

**段 6 のまとめ (第三者が繋ぎ方を足す手順)**: 3.3.1。組み込みの 7 種 (`crates/transitions`) も同じ trait・同じ登録簿・同じ実行時の道を通る。
違いは、組み込みには定数 (`TransitionKind::Cut` など) があることと、`auto()` が真であることだけ。

#### 4.1.26 WASM 段 1 の実施の記録 (基盤と計測、2026-12-14)

ユーザーの決定 (冒頭の 14・15): 組み込みの音源・エフェクトの WASM への移行を優先する。最終形は組み込みも第三者も同じ WASM の入口。
**ネイティブとのビット一致は求めない** (破壊的変更をしてよい時期)。ただし差の大きさは測る。決定性 (同じ seed で同じ譜面、同じ譜面・同じ環境で同じ PCM) は保つ。

**入ったもの**:

- `ibgm-sdk::guest` と `export_plugin!` (ゲスト側の糊。3.5)。プラグインは普通の Rust で SDK の trait を実装し、1 行で WASM の入口を作る。
- `ibgm-core::wasm` (ホスト側。wasmtime): 読み込み (マニフェスト → `ParamDesc`・`Source`)、`EffectKind`・`InstrumentKind` の実装 (`create` ごとにインスタンス)、
  トラップの扱い、時間とメモリの上限。
- 組み込みの WASM `crates/core/wasm/builtin.wasm` (`crates/wasm-builtin` = `ibgm-fx` の 17 種 + `hardclip` + `fm4`、150 KB)。
  登録簿 (`fx::registry`) は **`eq`・`phaser`・`hardclip`・`fm4` をこの WASM のものに置き換えた** (`wasm::BUILTIN_KINDS`。並び・名前・パラメータは変わらない)。
  `ibgm-core` は `fx-hardclip`・`inst-fm4` にネイティブでは依存しなくなった (クレートは WASM の材料として残る)。
- 保存先の `plugins/{作者名}/{プラグイン名}/*.wasm` の読み込み (`plugins.rs`。データと同じ規則。3.5)。名前は `作者名/プラグイン名/名前`。
- 第三者の見本 `crates/plugins/fx-gain` → `examples/plugins/example/basic/gain.wasm` (読み込み・トラップのテストにも使う)。
- `scripts/build-wasm.sh` (上の 2 つの `.wasm` を作る。パスを埋め込まないので、同じツールチェインならどの機械でも同じバイト列。2 回ビルドして一致を確かめた)。
  → WASM 段 3 で `cargo xtask wasm` に置き換えた (4.1.29)。
- 計測用の環境変数 `IBGM_WASM_KINDS` (`eq,phaser` のように名前を並べると、その組み込みだけを WASM に。`all` で全部、`none` で全部ネイティブ)。
  続きの段でネイティブと比べるためのもので、既定 (未設定) は `BUILTIN_KINDS`。→ WASM 段 3 で外した (4.1.29)。

**ランタイムの選定: wasmtime 51 (Cranelift の JIT)**。マイクロ計測 (20 秒の信号、32 サンプルごとに `control` + `process`) で、ネイティブ・wasmtime・wasmi 2.0 を比べた。
出力の最大差 (wasmtime 対ネイティブ):

| 種類 | 最大差 |
|---|---:|
| filter | 0 (一致) |
| eq | 0 (一致) |
| drive | 1.2e-7 |
| chorus | 2.4e-5 |
| reverb | 0 (一致) |
| phaser | 1.3e-6 |
| hardclip | 0 (一致) |
| fm4 (8 音) | 2.5e-7 |

- wasmi (インタプリタ) は wasmtime よりずっと遅く、音源を載せられない。wasmtime は種類によってネイティブより速いものも遅いものもある。
- その他の候補 (wasmer など) は依存がさらに重く、wasmtime に対する利点が無いので測っていない。
- 依存: `wasmtime` の feature は `cranelift`・`runtime`・`std` だけ (既定の component-model・WASI・キャッシュ・wat・並列コンパイルは外した)。
- `cargo check --release --target x86_64-pc-windows-msvc` は通る (macOS からのクロスチェック。Windows の実機では未確認)。
- 設定の候補の費用 (マイクロ計測で比べた):
  - 燃料 (`consume_fuel`): はっきり重くなる → 採らない。
  - epoch (時間の上限): 少し重くなる → **第三者だけ**に掛ける (組み込みと第三者で `Engine` を分ける)。
  - NaN の正規化 (`cranelift_nan_canonicalization`): 大きく重くなる → 採らない。NaN のビット列が違っても、NaN でない値の計算は変わらない。
    出力の NaN は第三者は検査で無音、PCM への書き出しでも 0 になる。

**呼び出しの単位 32 と 256** (マイクロ計測。wasmtime): 256 にすると速くなる (軽い種類ほどよく効く)。
ネイティブは 32 と 256 で差が無い (4.1.7 と同じ)。境界の費用は 1 回の呼び出し (入出力の写しを含む) ごとに掛かる。
本体はいま 32 で呼ぶ。256 にするにはレンダラの先読みが要る (4.1.7 の 1〜3)。この段では入れず、代わりに `control` を次の `process` に載せて呼び出しを半分にした。

**`bench` の実時間比** (`--priority normal`、house,techno,dubstep × 3 と jcore,hardstyle × 2 を同じ時間帯に交互に 2 回。変更前は main の ab37dff):
この段 (eq・phaser・hardclip・fm4 が WASM) は全部ネイティブより落ちた。計測用に一部だけ WASM にした版と比べると、落ちのほとんどは eq だけで出る
(phaser だけ・hardclip と fm4 だけでは揺れの範囲)。計測用に全部 (17 種 + hardclip + fm4) を WASM にするとさらに大きく落ちる (`control` を載せる前はもっと落ちていた)。

- 落ちのほとんどは `eq` (どの曲でもトラックの大半に挿さっていて、1 曲に 25〜29 個)。マイクロ計測では eq は WASM の方が速いのに、曲では遅い。
  サンプリング (`sample`) では、全部を WASM にした描画の時間の大半が JIT のコードの中で、境界 (wasmtime の出入り・入出力の写し) は小さい。
  差の主因は境界ではなく、Cranelift の生成するコードが LLVM より遅いこと (と、`sin`・`exp`・`tanh` などが WASM の中のソフトウェア実装になること) と見ている
  (eq がマイクロ計測で速く曲で遅い理由は未確認)。
- `simd128` を有効にしてビルドしても速さは変わらなかった (ループがサンプルごとの帰還の鎖なので、自動ベクトル化が効かない)。
- 合格の目安の中に収まるのは今の 4 種まで。**全部を WASM にすると目安を超えて落ちる**ので、置き換えは 4 種で止めた。

**音の違い** (`scripts/baseline.sh` の基準 (変更前) と比べた。譜面・ログは全部一致、PCM は eq・phaser を使う全部の曲・mix で変わる):

| | 変更前 → 後 |
|---|---|
| RMS | 全 33 本で差 0.000 dB (小数 3 桁で一致) |
| peak | 差 0.000〜0.001 dB |
| モノラル化での低下 | 差 0.000 dB |
| サンプル差の最大値 | 1.2e-4〜2.7e-4 (−78〜−71 dBFS) |
| 差の信号の RMS | −93〜−90 dBFS |

- 原因: WASM の中の数学関数 (`sin`・`cos`・`tan`・`exp`・`powf`・`tanh`。Rust の `libm` の移植) と、macOS のネイティブ (Apple の libm) の実装の違い。
  四則・`sqrt` は IEEE どおりで、WASM には融合積和 (FMA) も無いので、数学関数を使わない種類 (hardclip・reverb・delay) はビット一致する。
  filter・eq も計測した値ではビット一致した (`tan`・`sin`・`cos` を係数の計算でしか使わず、その値がたまたま揃った)。曲の差は主に phaser (`tan`) と fm4 (`sin`・`exp`)。
- 差は聞こえる大きさではない (−90 dBFS 前後)。基準 (RMS −17〜−14 dBFS、peak −1.0 dBFS、モノ互換 −1.5 dB 以内) とテストはそのまま通る。
- **決定性**: 同じ譜面を 2 回描いて PCM が一致 (gen_jcore・gen_melodicdubstep)。同じ seed の `generate` も一致 (作曲は描画に依らない)。
- **macOS (arm64) と Windows (x86_64) で WASM の結果が揃うか**: 理屈の上では揃う (数学関数も含めて計算が WASM の中で完結し、Cranelift は
  浮動小数点の演算を並べ替えない。違いうるのは NaN のビット列だけ)。**実機では未確認** (Windows で `render` の PCM のハッシュを比べれば確かめられる)。
  逆に、ネイティブの組み込みは OS の libm を使うので、Windows と macOS で最後の桁が違いうる (今までもそう)。

**起動・大きさ・ビルド**:

- 起動時のコンパイル: 組み込みの WASM (150 KB) を、登録簿を最初に使うときに 1 回コンパイルする (`render` の小さな譜面はその分だけ長くなる)。
  キャッシュは入れていない (この大きさでは要らない。全部を WASM にしても同じ 1 ファイル)。インスタンスを 1 つ作る費用は小さい。
- 本体のバイナリ: 27.05 MB → 38.15 MB (+11.1 MB。wasmtime と Cranelift)。
- ビルド: 空の target からの `cargo build --release` は wasmtime と Cranelift の分だけ長くなる。`crates/fx` を触った後の再ビルドは変わらない。

**組み込みの配り方の推奨: ビルド済みの `.wasm` をコミットし、`include_bytes!` で本体に埋め込む** (今回この形で入れた):

| 案 | 開発の手間 | 配布 | 判断 |
|---|---|---|---|
| A: ビルド済みをコミット + `include_bytes!` | 組み込みの DSP を触ったら `scripts/build-wasm.sh` を流してコミット (忘れると古い `.wasm` が動く) | 実行ファイル 1 つのまま。Windows 機は `wasm32` のツールを入れずにビルドできる | **推奨** |
| B: build.rs で cargo を入れ子に呼んでビルド + `include_bytes!` | 自動 | 1 つのまま | 入れ子の cargo (ロック・target・feature の伝播) が壊れやすい。どの機械にも `wasm32` のターゲットが要る |
| C: `plugins/` に置く (本体に埋め込まない) | A と同じ | 実行ファイルの横に `.wasm` を配る。無いと組み込みが鳴らない | 配布が 2 ファイルになる |

- A の「忘れる」への手当て: テスト `wasm_builtin_manifest_matches_native` が、`.wasm` の種類・パラメータが `ibgm-fx` のネイティブの定義と同じかを見る
  (パラメータの追加・名前の変更の書き忘れは捕まる。計算の中身の変更は捕まらない)。
- 計算の中身を変えた組み込みは、`build-wasm.sh` の後に `IBGM_WASM_KINDS=none` と既定で聴き比べ・baseline を取る。
- → WASM 段 3 (4.1.29) で、材料のソースのハッシュの照合 (`wasm_builtin_matches_source`。計算の中身の変更も捕まえる) を足した。

**テスト**: `wasm::tests` (マニフェストがネイティブと同じ・eq がネイティブと 1e-4 以内・第三者の読み込みと実行とオートメーション・
不正なモジュールの拒否・トラップ (パニックと時間切れ) で無音)、`plugins::tests::plugin_wasm_load_rules`、`ibgm-sdk` の `guest::tests::params_roundtrip`。

#### 4.1.27 WASM の続きの計画 (段 2 以降、案)

| 段 | 中身 | 見込み | 懸念 |
|---|---|---|---|
| 2 | 呼び出しの単位を 256 に (レンダラの先読み。4.1.7 の 1〜3) | **済み (4.1.28)**。全部 WASM の試算が速くなった (全部ネイティブにはまだ届かない) | — |
| 3 | 重いエフェクトの数学関数を WASM 向けに見直す (多項式近似・表引き。`tanh`・LFO の `sin`) | drive・chorus・autopan・tremolo の WASM での遅さを縮める (推定) | 音が変わる (今は許される) |
| 4 | 残りのエフェクト 13 種を WASM に (DJ で使う filter・delay・reverb を除く) | **済み (4.1.29、WASM 段 3 (A))**。1 種ずつではなく全部まとめて | eq の謎は解けた (4.1.28。マイクロ計測のネイティブが遅く出ていた) |
| 5 | DJ のエフェクト (filter・delay・reverb) | **4.1.29 (WASM 段 3 (B))** | **ミキサー (実時間のオーディオスレッド) が 1 サンプルずつ (`fx1`) 呼ぶ**。WASM の境界を 1 サンプルごとに越える (毎秒 4.8 万回 × 2)。ブロックで呼ぶ形への組み替えと、インスタンスの生成 (mmap を伴う) をオーディオスレッドの外に出すことが先 |
| 6 | オシレータ 10 種・シンセ・ドラム (4.6 の ⑤) | 描画時間の大半。音源ごと WASM に入れる (オシレータ単独は声ごとの呼び出しが細かすぎる) | 譜面の型 (`SynthParams`) からの切り離しが大きい。fm4 のネイティブとの差から見て、全体ではっきり落ちる見込み |
| 7 | 繋ぎ方 (`TransitionKind`) | — | ミキサーのスレッド。最後 |

- 実時間のオーディオスレッドで WASM を呼ぶ箇所は、この段では無い (WASM にした 4 種は DJ の繋ぎが使わない。`new_fx` が作るのは filter・delay・reverb)。
- 全部を WASM にした最終形は、今の測り方でははっきり落ちる (段 2・3 で縮める、推定)。配信用のプリレンダには足りるが、ユーザーに許容範囲を決めてもらう。
  → 段 2 で落ちは縮んだ (4.1.28)。

#### 4.1.28 WASM 段 2 の実施の記録 (速度の手当て、2026-12-14)

目的: 残りを移す前に WASM の経路を速くする。置き換える種類は増やしていない (4 種のまま)。

**1. eq が曲の中で遅い理由** (Instruments の Time Profiler (`xctrace`) で `render` を取り、JIT のアドレスを
wasmtime の `Module::serialize` の ELF の記号に引き当てて測った):

- **WASM の eq が曲の中で特別に遅いのではなく、マイクロ計測のネイティブの eq が遅く出ていた**。曲の中の 1 つあたり (house seed 1、25 個) は
  WASM がネイティブより少し遅い程度。マイクロ計測は WASM の側は曲と合うが、ネイティブの側だけ遅く出る
  (原因は未確認。同じコードで、入力を間欠にしても変わらない)。マイクロ計測でネイティブと比べた値は当てにしない。
- eq だけ WASM にした曲の落ちの内訳は、JIT のコードが遅い分 (Cranelift 対 LLVM)、境界 (wasmtime の出入り・入出力の写し・TLS)、
  **ネイティブの他の処理 (reverb・シンセ・ドラム) が遅くなった分** (キャッシュ・分岐予測の汚れと見ている。未確認) の 3 つで、どれも同じ程度。
- 非正規化数は原因ではない: arm64 (macOS) は非正規化数を全速で扱う (`FtzGuard` の説明のとおり)。x86-64 の WASM は本体の MXCSR を
  そのまま使う (wasmtime は触らない) ので、Windows でも FTZ/DAZ が効くはず (**未確認**)。
- `set`・`control` の多さも主因ではないが、全部 WASM の描画で eq の `control` が目立った (32 サンプルごとに 12 個のパラメータを比べるだけ)。
  `set` が来たときだけ比べるようにした (`EqFx::dirty`。出力は同じ)。

**2. 呼び出しの単位を 256 に** (4.1.7 の 1〜3):

- レンダラは 256 フレームずつ描く (`Renderer::render_chunk`。`render_block` は描いたブロックから渡すだけ)。
  制御ブロック (32) ごとのテンポ・オートメーションの値は先に求められるので、トラックごとに「制御ブロックの頭の `Set`・`Control`、その中のノート」を
  出来事の列 (`(at, BlockEvent)`) にして、音源・エフェクトに 1 回で渡す (`Effect::run`・`Instrument::run`。SDK の既定の中身 `run_effect`・`run_instrument` が
  出来事の位置で区切って今までどおり `set`・`control`・`process`・`render` を呼ぶ)。volume・pan・input は制御ブロックごとの値を持って掛ける。
- WASM は `run` を `ibgm_run` 1 回にする (出来事は io の後ろの欄に書く。512 個を超えたら今までの呼び方に分ける)。SDK の版は 0.2.0 (`ibgm_run` が要る)。
- サイドチェイン: 処理順 (検出元が先) は今までどおりで、`sc` のバッファを 256 に広げただけ。同じ区間の信号を読む。
- **音への影響**: 制御の刻み・順番は 32 のときと同じなので、ネイティブも WASM (eq・phaser・hardclip) も PCM がビット一致 (baseline の 304 ファイルのうち 303)。
  変わったのは `gen_jcore` の 1 本だけで、原因は**以前のレンダラの不具合**: `control` に渡す Ctx の `frame` が 1 つ前の制御ブロックの頭だった
  (`render_block` が `control()` の後で `frame` を更新していた)。`frame` を読むのは fm4 のビブラートだけなので、fm4 のビブラートの位相が 32 サンプル (0.67 ms)
  ずれる。差: RMS・peak・モノラル化の低下とも 0.000 dB、サンプル差の最大 2.8e-2 (−31 dBFS)、差の信号の RMS −55.5 dBFS。
- 全部ネイティブの描画はわずかに遅くなった (256 の作業用の配列と出来事の列の分)。

**3. その他の手当ての候補** (マイクロ計測。全部 WASM の試算への効き目は小さいので入れていない):

- wasm 側のビルド設定: `lto = "fat"`・`codegen-units = 1` はほぼ揺れの範囲 (phaser だけ少し速い)。`wasm-opt -O3` (binaryen 116) は
  種類によって速くも遅くもなる (chorus・comp は速く、ringmod・reverb は遅く)。**`wasm-opt` の導入は要らない**。`simd128` は段 1 で効かないと確認済み。
- Cranelift: 既定の最適化 (`speed`) のまま (ほかの設定は測っていない)。eq の生成コードは、右チャンネルの biquad の状態を毎サンプルメモリに
  読み書きしている (wasm の段階でそうなっているのか、Cranelift の割り当てなのかは未確認)。
- 境界の残り (全部 WASM、256 化の後): wasmtime の出入り・入出力の写し・出来事の読み直しは描画の小さな割合。

**4. 数学関数の近似・表引きの見積もり** (入れていない。全部 WASM の描画、256 化の後、house・dubstep・techno の seed 2 を 1 曲ずつ):
WASM の中の数学関数 (sin・cos・tan・exp・expm1・pow・tanh・log10) の時間は描画の小さな割合で、主な使い手は comp の `exp`・chorus の `sin`・drive の `tanh`。

- 近似で速くしても、描画全体への効き目は小さい見込み (推定)。
  効くのは comp (`exp`: 包絡の係数をサンプルごとに計算している)・chorus (LFO の `sin`)・drive (`tanh`) の 3 つで、ほかはごく小さい。
  comp の `exp` は近似より、係数を `control` で 1 回だけ計算する形に直せるなら音を変えずに済む可能性がある (未確認)。

**5. 計測** (`bench --priority normal --genre pianohouse,peaktime,melodicdubstep --songs 3`、変更前 (6cec578) と交互に 2 回。
既定 (4 種が WASM)・全部ネイティブ (`none`)・全部 WASM (`all`、試算) を比べた):

- 既定は変更前より速くなり、全部ネイティブに近づいた。全部 WASM の試算も速くなった。
- それでも全部 WASM の試算は全部ネイティブに対して目安の落ちの範囲に届かないので、**残り 13 種の置き換えには進まなかった**。
- テスト: `ibgm-sdk` の `run_effect_splits_at_events`・`events_roundtrip`、`wasm_eq_close_to_native` に 256 の `run` (オートメーションあり・出来事が欄に入らないとき) を足した。

#### 4.1.29 WASM 段 3 の実施の記録 (エフェクト全部と DJ、2026-12-14)

ユーザーの決定: 速度の低下は受け入れて、組み込みを WASM へ移す。守るのは音量の基準・既存のテスト・決定性。

**(A) レンダラのエフェクト 17 種をすべて WASM に**:

- 登録簿 (`fx::registry`) の組み込みのエフェクト 17 種・`hardclip`・`fm4` は、みな本体に埋め込んだ WASM のもの (並び・名前・パラメータは変わらない)。
  ネイティブのまま残るのはオシレータ 10 種 (`ibgm-osc`) とシンセ・ドラム (`synth.rs`)。
- `ibgm-core` は `ibgm-fx` に普通の依存では依存しなくなった (テストでネイティブの定義と比べるための dev-dependency だけ)。`ibgm-fx` は WASM の材料。
- `IBGM_WASM_KINDS` と `wasm::BUILTIN_KINDS` は外した。ネイティブの経路が無くなったので選ぶものが無い。
  次の段 (オシレータ・シンセ・ドラム) の比較は、変更前の main のバイナリと交互に `bench` を流せば足りる (この段もそうした)。
- 作り直しの手順は `cargo xtask wasm` (`crates/xtask`、依存は std だけ。`scripts/build-wasm.sh` を置き換えた。Windows でも同じ手順)。
  wasm32 のビルド (パスを埋め込まない `--remap-path-prefix`) → `crates/core/wasm/builtin.wasm` と見本の `gain.wasm` の配置 →
  材料のソースのハッシュ `crates/core/wasm/builtin.src` の書き直し。作り直した `builtin.wasm` は前の段のものとバイト列が同じだった (ソースを変えていないので)。
- **作り直し忘れの検査**: テスト `wasm_builtin_matches_source` が、材料 (`crates/sdk`・`dsp`・`fx`・`wasm-builtin`・`plugins/fx-hardclip`・`inst-fm4`・`fx-gain`) の
  ファイルの (位置, 中身) の FNV-1a 64 (CR は除く) を `builtin.src` と比べる。計算の中身の変更も捕まる (コメントの変更でも落ちる。そのときも流し直す)。
  `wasm_builtin_manifest_matches_native` (パラメータ・source がネイティブの定義と同じ) はそのまま。
- 音を変えない安い手当て: comp の包絡の係数 (`att`・`rel` の `exp`) は既に `control` で 1 回だけ計算していた。サンプルごとに残る `exp`・`log10` は
  包絡からゲインへの変換そのもので、音を変えずには外せないので触っていない。ゲスト側の振り分け (`next_span`・出来事の読み直し) も、
  段 2 の計測で境界全体が描画の小さな割合なので触っていない。

**(A) の計測** (`bench` を変更前 (main の bb2e594) と交互に 2 回。house・techno・dubstep):

- エフェクト全部を WASM にすると落ちた。段 2 の試算どおり。
- 起動: 埋め込みの WASM は前の段と同じもの (175 KB) なので、コンパイルの時間も同じ (小さな譜面の `render` も前後同じ)。
- 音 (`scripts/baseline.sh` の基準と比べた): 譜面・ログは全部一致。WAV は 38 本のうち 35 本が変わった。RMS・peak・モノラル化の低下の差は全部 0.000 dB、
  サンプル差の最大 2.5e-5〜2.6e-4 (chiptune は 2.4e-7)、差の信号の RMS −109〜−89.5 dBFS。原因は段 1 と同じ (WASM の中の数学関数の実装)。

**(B) DJ のミキサーのエフェクト (filter・delay・reverb)**: **WASM のまま使う** (登録簿の種類をそのまま使うので、(A) の時点で WASM になっている)。

- どのスレッドか: DJ のミキサー (`Dj::process`) は **cpal のコールバックではなく、エンジンのスレッド** (`infinity-bgm engine`) で動き、
  0.3 秒のリングバッファへ 1024 フレームずつ先行して書く。cpal のコールバックはリングバッファから読むだけ (確保・ロック・WASM なし。変えていない)。
  エンジンのスレッドは今までも繋ぎの開始で確保 (`Box<Transition>`・`Arc`) をしていて、締め切りは 1 回 21 ms (1024 フレーム) と、リングバッファの残りの 0.3 秒。
- **ブロック単位に組み替えた**: 繋ぎ (`Transition::run`) は、制御ブロック (32) の区切りまでをサンプルごとに読み出し・音量・アイソレータまで進めてから、
  デッキのエフェクトを `Fx::process` 1 回でまとめて掛ける (`fx_block`)。B が入るサンプルでは、今までどおり A のそのサンプルを前の係数で掛けてから
  係数を更新し、B に掛ける (そのサンプルで区切る)。繋ぎの終わりのサンプルでも区切る。`Dj::process` は繋ぎの間はこの単位、それ以外は 1 フレームずつ。
- **音**: 1 サンプルずつ掛けていたとき ((A) の状態) と `mix --transition all` の 14 本の WAV とログがビット一致 (エフェクトはブロックの区切り方に依らず同じ出力)。
- `play --device null --stop-after 20 --seed 1`: 繋ぎ 20 回の種類・テンポ・伸縮の表示と、保存された譜面 22 曲が変更前 (main) と一致。underrun・xrun 0。
- **費用** (繋ぎの間の `Dj::process`。A の終盤から B に入りきるまで、5 回の最小): 1 サンプルずつ WASM を呼ぶ (A) は、エフェクトを使う繋ぎ
  (filter_sweep・echo_out・reverb_out・roll) でネイティブより重くなったが、ブロックにした (B) ではネイティブと同じ程度に戻った。
  long_mix とエフェクトの無い cut・scratch は変わらない。
- **インスタンスの生成** (エンジンのスレッド、繋ぎの開始で最大 3 つ): delay は遅延の線のメモリを WASM の中で確保する分だけ重いが、
  どれも 1 回の締め切り (21 ms) に比べて十分小さいので、
  **別のスレッドで先に作る形にはしていない** (要るのは、ミキサーを cpal のコールバックに移すとき)。
- **wasmtime をこのスレッドで呼んでよいか** (wasmtime 51 のソースと設定で確かめた):
  - トラップの捕まえ方: macOS は既定で Mach の例外ポート (`macos_use_mach_ports`。専用のスレッドが受ける)。スレッドで最初に WASM を呼ぶとき 1 回だけ、
    そのスレッドの例外ポートを登録する (`lazy_per_thread_init`。Linux はシグナル用の代替スタックを mmap)。Windows はベクタ化例外ハンドラ。
    どれもトラップを `Err` に変え、`Rt` がそのエフェクトを無音にする (ミキサーは止まらない)。組み込みはトラップしない前提。
  - スタック: 非同期・スタックの切り替えの機能は入れていない (feature は `cranelift`・`runtime`・`std` だけ) ので、WASM は呼んだスレッドのスタックで動く
    (上限は wasmtime の既定 512 KiB、エンジンのスレッドは Rust の既定 2 MiB)。
  - epoch の割り込み: 組み込みの `Engine` には掛けていない (第三者のものだけ)。DJ のエフェクトの呼び出しが時間切れで止まることは無い。
  - 遅延コンパイル: wasmtime は `Module::new` で全部の関数を Cranelift でコンパイルする (段階的な JIT は無い)。組み込みの WASM のコンパイルは
    登録簿を最初に使うとき (譜面の読み込み。ワーカーが曲を描くとき) に済んでいて、ミキサーが最初の繋ぎに入る前。
  - 1 回の呼び出しに確保・ロックが無いか: 本体側 (`Rt::run_block`・`process`) は確保しない。wasmtime の入口の中は**未確認** (ソースを読み切っていない)。
    インスタンスの生成と破棄は mmap・munmap を伴う。
- 結論: DJ のエフェクトもネイティブに残さず WASM にした (二重の実装は無い。ネイティブの `ibgm-fx` は WASM の材料とテストの比べ相手だけ)。
  残るのは、ミキサーを実時間のコールバックに移すことになった場合の、インスタンスの事前生成 (と wasmtime の入口の確保の有無の確認)。

**段 3 の後の確認** ((A)+(B)、85ad63a):

- `bench` (変更前 bb2e594 と交互に 2 回): 落ちは (A) と同じ程度。DJ のブロック化は描画の速さに関わらない。
- baseline: 譜面・ログは全部一致。WAV の差は (A) と同じ 35 本で、mix の WAV は (A) とビット一致。
- 音量 (seed 5 の house・techno・dubstep・trance・eurobeat・hardstyle・jcore・psytrance を `generate` → `render`): RMS −16.22〜−14.95 dBFS、
  peak −1.00 dBFS、モノラル化の低下 −1.29〜−0.32 dB、NaN 0。同じ譜面を 2 回描いて PCM が一致 (dubstep)。

#### 4.1.30 WASM 段 4 の実施の記録 (シンセ・ドラム、2026-12-14)

前の担当の案 (4.1.29 の末尾・4.6) に沿って 2 つの区切りで進めた。区切り 1 = 切り出しとシンセの WASM 化と計測、区切り 2 = ドラム・ネイティブ経路の削除。

**区切り 1-a: 合成の内側の切り出し (`crates/synth` = `ibgm-synth`、ネイティブのまま)**:

- `ibgm-synth` (依存は `ibgm-sdk`・`ibgm-dsp`・`ibgm-osc` だけ): `Synth`・`Drum`・ボイス・包絡 (`Env`・`EnvC`)・LFSR を `synth.rs` から移した。
  計算の中身は 1 文字も変えていない (型の名前と、パラメータの読み方だけ)。
- **パラメータは第三者の音源と同じ平らな `ParamDesc` の並び** (`SYNTH`・`DRUM` は `InstrumentKind`。名前は `synth`・`drum`):
  - シンセ (11 + 39 + 48 = 98 項目): 数値でないもの (`osc`・`osc2`・`sub_wave` は選択肢、`pw_steps`・`unison`・`voices` は整数、`arp` は
    カンマ区切りの文字列、`curve`・`filter.mode`・`lfo1.wave`・`lfo2.wave` は選択肢) → 数値 39 個 (譜面の数値のプロパティと同じ名前。
    `filter.cutoff` のような入れ子の名前もそのまま) → 変調の欄 `mods.<i>.src`・`dst`・`depth` を 16 組 (使う欄は頭から詰め、残りの src は `none`)
    → ステップ型 LFO (`step.*`) → 波形の量子化 `osc_bits` → 音量のエンベロープの量子化 `env_bits` (どちらも整数。末尾に足したので既存の番号は動かない)。
  - ドラム (9 + 49 = 58 項目): `kind`・`noise`・`dir`・`var`・`reverse`・`grains`・`kick.tri`・`tom.tri`・`snare.tri` → 数値
    (`tune` などの譜面の値、変種のずれ `var_tune`・`var_decay`・`var_tone`・`var_gain`、キットの値 `kick.f` 〜 `cymbal.ride_gain`)。
  - オートメーションの番号はこの並びの位置 (第三者の音源と同じ規則)。オートメーションできる名前は今までどおり
    (シンセは数値 39 個と使っている mods の depth、ドラムは `DrumParams::PARAMS` の 6 個)。
- **本体 (`ibgm-core` の `synth.rs`) に残したもの**: 譜面の型 (`SynthParams`・`DrumParams`・`Wave`・`ModRoute`・`DrumKit`・`KitDef` と YAML の読み書き)、
  プリセット (`Preset::base`)・キットの表 (`builtin_kit`)・変種の表 (`drum_var`)・クラップの前打ち (`preroll`) と、譜面の型を並びに写す
  `synth_map`・`drum_map` (`new_instrument` が使う)。キットと変種はプリセットと同じく「本体が解決して値で渡す」データとした
  (`ibgm-synth` はキットの名前を知らない。データのキット (`plugins/`) もそのまま効く)。
- 制約として増えたもの: `mods` は 16 本まで (超えると `tracks[i] (名前): mods は 16 本までです` のエラー。組み込み・作曲は最大 5 本)。
- 検査: `synth_params_default_matches_desc` (譜面の既定値を写した並び = `ibgm-synth` の既定値の並び)、`inst_param_index_matches_names`
  (全部の数値のプロパティで、オートメーションの番号で書き換えた音 = その値で作り直した音)、`waves_match_osc_kinds`。
- **PCM**: `scripts/baseline.sh compare` で 304 ファイル一致 (切り出しだけでは音は変わらない)。

**区切り 1-b: シンセを WASM に** (ドラムはネイティブのまま):

- 組み込みの WASM (`crates/wasm-builtin`) に `ibgm_synth::SYNTH` を足した。譜面の `type: synth` は `new_instrument` が `synth_map` で並びにして、
  WASM のシンセ (`wasm::synth()`) の `create` を呼ぶ。登録簿 (`fx::registry`) には入れない (`wasm::HIDDEN`。`type: synth` は登録簿を引く前に
  本体の譜面の型として読むので、入れると「知らない種類」のエラーの一覧に 2 回出るだけ)。
- `cargo xtask wasm` の材料に `crates/osc`・`crates/synth` を足した (`wasm_builtin_matches_source`)。`builtin.wasm` は 175 KB → 224 KB。
- ネイティブの `ibgm_synth::SYNTH` は計測と比べ相手 (`wasm_synth_close_to_native`・`synth_speed`) にだけ残る。
- **マイクロ計測** (`cargo test --release -p ibgm-core -- --ignored --nocapture synth_speed`。プリセットのシンセで 0.5 秒ごとに 4 音の和音を 0.4 秒、
  256 ずつ `run` (中で 32 ごとに `control`)、20 秒を 3 回の最小): どのプリセットも WASM の方が遅く、sub_bass・fm_epiano・chip_square のように
  1 声の計算が軽いものほど差が大きい。出力の最大差 (WASM 対ネイティブ):

| プリセット | 最大差 |
|---|---:|
| supersaw (saw × 7 ユニゾン) | 7.2e-7 |
| reese (ベース) | 3.7e-4 |
| sub_bass | 5.6e-5 |
| warm_pad | 1.7e-6 |
| pluck | 1.0e-6 |
| fm_epiano | 9.5e-7 |
| ks_pluck | 0 |
| chip_square | 0 |

- **`bench`** (`--priority normal`、変更前 = main の b0111c0 と交互に 2 回。chiptune・jcore は 1 回ずつ。合計・house・techno・dubstep・
  パッド 8 トラックの音源 (無音の表の `(なし)`)・chiptune・jcore を比べた): シンセを WASM にして落ちた。比べるのは同じ時間帯の前後の組だけ
  (時間帯の負荷で絶対値が揺れる)。
- 目安の下限は下回らないので、遅い部分のプロファイルは取っていない。
- **音** (`scripts/baseline.sh` の基準 (変更前) と比べた): 譜面・ログは全部一致。WAV は 38 本のうち 36 本が変わった
  (同じだったのは `tests/fixtures` の mini_a・mini_b。短い譜面で、シンセの数学関数の結果がネイティブと揃った)。RMS・peak・モノラル化の低下の差は全部 0.000 dB。サンプル差の最大は 34 本が 3.3e-5〜1.5e-3
  (差の信号の RMS −107〜−88.8 dBFS。`fixtures_sunset_drive` は 2.4e-7・−159 dBFS)、2 本が大きい:
  `gen_deephouse` 3.0e-2 (−59.9 dBFS)、`gen_pianohouse` 9.9e-3 (−69.0 dBFS)。この 2 本は差が曲の後半に向かって育つ (deephouse は 52 秒から −59 dB、
  80 秒以降 −42〜−38 dB) ので、長く鳴り続けるボイスの位相のずれ (WASM の中の `exp2` などの最後の桁で音程の増分が 1 ulp 違い、
  位相の誤差が溜まる) と見ている。区切り 2 で確かめた (下の「差が育つ理由」): 位相のずれだけ。
- 音量 (seed 5 の house・techno・dubstep・trance・eurobeat・hardstyle・jcore・psytrance を `generate` → `render`): RMS −16.22〜−14.95 dBFS、
  peak −1.00 dBFS、モノラル化の低下 −1.29〜−0.32 dB、NaN 0 (段 3 の後と同じ値)。同じ譜面を 2 回描いて PCM が一致 (dubstep・house)。
- `cargo check --release --target x86_64-pc-windows-msvc` は通る。

**区切り 2: ドラムも WASM に、ネイティブの経路を消す**:

- 組み込みの WASM に `ibgm_synth::DRUM` も足した (`wasm::drum()`、`HIDDEN` に `drum`)。`type: drum` もキットの試し鳴らし (`plugins.rs`) も
  `synth::drum` から WASM のドラムを作る。本体の `ibgm-synth` は dev-dependency だけ (ネイティブと比べるテスト `wasm_synth_close_to_native`・`synth_speed`)。
- 本体の `synth_map`・`drum_map`・`param_index` は WASM の音源の `params()` を引く。選択肢の名前 (`curve`・`filter.mode`・`lfo*.wave`・
  `mods.*.src`・`dst`、ドラムの `kind`・`noise`・`dir`) は譜面の enum の位置で選択肢の並びから引く (`synth::option`)。並びの綴りと順番が
  譜面の enum と同じことは `choice_names_match_score` が確かめる。`mods` の上限も並びの `mods.*.src` の数から数える。
  `ibgm-synth` の名前の表 (`WAVES`・`MOD_SRCS`・`DRUM_KINDS` など) は crate の外に出さない。
- `builtin.wasm` 224 KB → 248 KB (区切り 1 の前は 175 KB)。**起動時のコンパイル** (`wasmtime::Module::new`) は大きさとともに長くなる。
  起動時に 1 回 (`builtin()` の `LazyLock`)。
- **マイクロ計測** (`synth_speed`。ドラムは 1/8 秒ごとに 1 打。20 秒 × 3 回の最小): ドラムもどれも WASM の方が遅く、clap とチップのキックで差が大きい。
  出力の最大差 (WASM 対ネイティブ):

| 音源 | 最大差 |
|---|---:|
| supersaw | 7.2e-7 |
| reese | 3.7e-4 |
| sub_bass | 5.6e-5 |
| warm_pad | 1.7e-6 |
| pluck | 1.0e-6 |
| fm_epiano | 9.5e-7 |
| ks_pluck | 0 |
| chip_square | 0 |
| drum house kick | 2.4e-7 |
| drum house snare | 2.4e-7 |
| drum house clap | 9.5e-7 |
| drum house hat | 6.0e-7 |
| drum techno ride | 0 |
| drum bigroom crash | 0 |
| drum chip kick | 3.6e-7 |

- **`bench`** (`--priority normal`、変更前 = main の b0111c0 と交互に 2 組。chiptune・jcore は 1 回ずつ):
  - 区切り 1 (シンセだけ) よりドラムの分だけさらに落ちた。chiptune はドラムの割合が大きいので落ちが最も大きい。
  - 他の重い処理と重なった組は捨てた。目安の下限は下回らない。
- **音** (基準 = 変更前の main と比べた): 譜面・ログは全部一致。WAV は区切り 1 と同じ 36 本が変わり、RMS・peak・モノラル化の低下の差は 0.000 dB
  (hardstyle の peak −1.011 → −1.012、neon_highway の peak −1.768 → −1.767 だけ 0.001)。サンプル差の最大 1.2e-7〜7.3e-3
  (差の信号の RMS −151〜−75.5 dBFS)、ただし gen_deephouse 3.0e-2 (−59.9 dBFS)・gen_pianohouse 9.9e-3 (−68.9 dBFS) (区切り 1 と同じ)。
  ドラムで増えた差は chiptune の 7.3e-3 (区切り 1 は 1.5e-3 以下) が最大。
- **差が育つ理由** (トラックごとの音 (`render_stems`) をネイティブのシンセと WASM のシンセで描いて比べた。一時的なテストで、コミットしていない):
  - 1e-3 を超える差は 1 トラックだけ: deephouse の `pad` (`deep_string_pad`、saw、detune 0.14、spread 1.0) が最大 2.2e-2、
    house の `pad` (`warm_pad`、saw、detune 0.14) が 8.2e-3。差は 20 秒から 10 秒ごとに −96 → −56 dB (deephouse)、−96 → −64 dB (house) と育つ。
  - それでも、そのトラックだけの音の 10 秒ごとの RMS の差は最大 0.0098 dB (deephouse)・0.0062 dB (house)、曲全体の 1/3 オクターブごとの
    エネルギーの差は最大 0.0095 dB・0.0063 dB。**音量も音色も同じで、ずれているのは位相だけ** (発散や別の不具合ではない)。
  - 仕組み: パッドの声は鳴り続け (長いサステイン・レガート)、ユニゾンの位相は音の頭で揃え直さない。音程の増分が数学関数の最後の桁で
    違うと、位相の差は鳴っている時間に比例して増える。差の信号は「同じ音を少し位相をずらして引いた」もので、上限はそのトラックの音の
    大きさの 2 倍 (位相は 1 周で戻るので際限なくは育たない。パッドは −27 dB なので、差は最大で −21 dB 程度)。
  - 影響: 聞こえる違いは無い (音量・帯域ごとの音色は 0.01 dB 以内。もともと自由に回る位相の初期値と同じ種類のずれ)。
    PCM を一致させるには数学関数をネイティブと WASM で同じ実装にする必要があり、小さい修正ではないので直していない。
- **mods の上限のエラー**: 17 本の譜面を `render` すると `エラー: m17.yaml: tracks[2] (bass): mods は 16 本までです (17 本)`。ファイル・トラックの番号と名前・上限・実数が出る。
- 音量 (seed 23 の house・techno・dubstep・trance・eurobeat・hardstyle・jcore・psytrance・chiptune・deephouse を `generate` → `render`):
  RMS −16.59〜−14.87 dBFS、peak −1.00 dBFS、モノラル化の低下 −0.79〜−0.03 dB、NaN 0。同じ譜面を 2 回描いて PCM が一致 (techno)。
- `cargo check --release --target x86_64-pc-windows-msvc` は通る。

**オシレータの第三者向けの道**: 登録簿のオシレータ (`Registry::add_osc`・`osc`、`ibgm_osc::register`) を外した。

- 理由: 譜面の `osc:` は閉じた `Wave` の 10 種で、第三者のオシレータは登録しても譜面から使えなかった (道が無かった)。
  シンセを WASM に入れると、WASM の中のシンセから本体の登録簿のオシレータは呼べない (呼べても 1 声 1 ブロックごとに境界を越える。4.1.27 の 6)。
- 残したもの: SDK の `OscKind`・`Osc`・`OscIn` (ライブラリとしての形。`ibgm-osc` の 10 種と `ibgm-synth` がこれで書かれている)。
- 登録簿の API は戻さない (統括の判断。譜面から呼べない入口を戻しても道にならない)。オシレータのプラグインは下の案 (1) を別の段として設計から入れる。

**未実装の案: オシレータだけを足すプラグイン** (ユーザーの意向: 道は残したい。VST は音源が丸ごと内蔵なので、オシレータ単位で足せると表現力が変わる)。
**ユーザーの決定 (2026-12-14): 下の (1) バッファで受け渡す形に統一する。入力は「役割を宣言した列の並び」**。実装は別の段。

(1) **2 段呼び** (シンセ = WASM のインスタンス A、オシレータのプラグイン = インスタンス B。どちらもトラックに 1 つ):

1. A.prepare (256 サンプル): 声ごとの入力の列を出す。包絡・グライド・LFO・アルペジオは音に依らないので、制御ブロック (32) 8 つぶんを
   先に計算できる (今の `Synth::render` も包絡を先に進めている)。フィルタ係数・音量の傾きも 8 つぶん表にして A に残す。
2. ホストが B.render を 1 回呼ぶ: 入力は声ごとの「列の並び」、出力は `out[声 × 2ch][サンプル]`。B は全部の声の状態 (位相・乱数) を持つ。
   ノートオン・奪い直し (位相の初期化・乱数の種) は出来事として B にも送る。
3. A.finish: B の出力にフィルタ・音量を掛けて声を足す (今と同じく、サンプルごとに声をまたいで回す)。

- **入力の列は役割を宣言する** (エフェクトの入出力の 列 0・1 = 音、列 2・3 = サイドチェイン と同じ考え方を広げる):
  - 例: 列 0 = 音の高さ (位相の進み。ユニゾンごと)、列 1 = 変調 (FM の深さ・パルス幅など)、列 2 = 外から来る音 (サイドチェイン・シンクの相手)。
  - プラグインは「どの列を何として受けるか」を名前つきで宣言する (マニフェストの 1 行。`param` と同じ並び)。使わない列は渡さない (写しの量が減る)。
  - 列の本数には上限を置く (io の大きさを固定するため。例 8)。
  - どのトラックの音をどの列に入れるかの譜面の書き方は、エフェクトのサイドチェイン (`source:`) に揃える。処理順 (参照先が先) も同じ。
  - 音量はオシレータのあとでシンセが掛けるので、普通のサイドチェイン (キックで音量を下げる) は今までどおりエフェクト側。
    オシレータに音量の列が要るのは、音量で波形そのものが変わる音のときだけ。
- 呼び出しは 1 ブロック 3 回 (1 トラックで毎秒約 560 回)。境界の出入りの回数としては小さい。
- **費用の主は写し**: 音の高さをサンプルごと・ユニゾンごとに渡すと、8 声 × 7 ユニゾンで 1 ブロック 57 KB、A → ホスト → B と出力の戻りで
  毎秒約 10 MB / トラック (supersaw 1 トラックの描画に対して無視できない量、推定)。
  ユニゾンの比は制御ブロックの中で一定なので「基音の増分の列 + 制御ブロックごとの比」で渡せば 1 桁減る (曲全体への効き目は小さくなる、推定)。
- 相性: 声数・ユニゾン・FM・段階的なデューティ・ノイズ・撥弦は B の中で完結する。osc2・サブも B の別の出力にできる。
  **ハードシンク**: 主の 1 本目の位相の折り返し位置 (ブロックの中のサンプル位置と、その時点の小数の位相) を出力の列として出し、
  従のオシレータは「シンクの相手」の役割の列で受けてそこで位相を戻す。同じ B の中なら内部で済む。別のプラグインどうしは呼び出しの順番が主 → 従に固定になる。
  組み込みには今シンクは無い。
- 要る組み替え: シンセの制御を 256 ぶん先に計算する形 (4.1.7 の 1)、譜面の `osc:` を開く (組み込み 10 種か `作者/名前`)。
  組み込みの 10 種は今どおりシンセの中で直に呼ぶ (境界の費用を払わない)。作業量は中〜大。

(2) **採らなかった案: 1 周期の波形表 (ウェーブテーブル) を `create` で 1 回だけ渡す入口**:

- 利点だったもの: 実行中の境界の費用がゼロで、声数・ユニゾンに依らず組み込みと同じ速さ。YAML のデータでも書ける。
- 限界: 音色は静的 (複数の表の補間だけ)。エイリアシングには音域ごとの帯域制限した表が要る。状態を持つもの (ノイズ・撥弦・FM の帰還・シンク) は書けない。
- **採らなかった理由 (ユーザーの決定)**: 入口が 2 つあると実装が増え、不具合の入る確率とテストの量が増える。
  波形表で書きたい作者には、SDK に「表を渡すと (1) のオシレータとして動く」補助の関数を置けば足りる ((1) の実装のときに入れる)。

#### 4.1.31 1 曲の描画をトラック単位で並列に (2026-12-14)

WASM 段 4 で描画がはっきり遅くなった (4.1.30) ので、空いているコアで 1 曲のトラックを並列に描く。

(当時の記録。2026-12-18 のノード配線の段 1a で、描画はトラック単位の段から配線のノード単位の並列に替わった。docs/node_graph.md 5.3・9 章)

- **トラック間の依存 (render.rs で確かめた実際)**: トラックは「音源 → 入力ゲイン → fx の並び」を自分の状態だけで描く。他のトラックを読むのは
  `Source::Signal` の fx (いまは `comp` の `source`) だけで、検出元のトラックの**同じ 256 フレームのブロック**の信号 (fx 通過後・volume 前) を読む。
  `duck`・`notepan` など `Source::Notes` の fx は検出元のノートの位置を作る時に写すだけで、描画中は読まない。センド・バスは無い。
  マスターは全トラックの寄与 (volume / pan 後) の合計を、譜面の順に足してから、マスターの fx (マスターの `comp` も `source` でトラックの信号を読める)・
  音量・帯域制限・リミッタに通す。
- **形**: 8192 フレーム (`SEG`、32 ブロック) の区間ごとに、トラックをサイドチェインの段 (`sc_levels`。段 0 は検出元を持たない、段 k は段 k-1 以下だけを
  検出元に持つ) に分け、段ごとに、その段のトラックを手の空いたスレッドから順に取って (原子的な番号の取り合い) 区間の全部 (32 ブロック) を描く。
  トラックは区間の 32 ブロック分の信号と寄与を置き (1 トラック 128 KiB)、後の段の `comp` は検出元の同じブロックの信号を読む。全部の段のあと、
  呼び出し側のスレッドがマスターを 256 フレームずつ通す (合計は譜面の順)。生成した曲は段が 1〜2 (kick → bass などの comp)。
- **PCM**: どのブロックも、1 ブロックずつ描くのと同じ計算を同じ順番で行う (トラックの状態は自分だけ、合計の順は譜面の順)。寄与は 0 に足した値
  (0 + x = x) なので、合計に直に足していた前と同じ。スレッド数を変えても 1 ビットも変わらず、1 スレッドも変更前の main と一致する
  (baseline 304 ファイル、既定 2 スレッドと 1 スレッドの両方)。テスト `threads_do_not_change_pcm` (サイドチェイン 3 段 + マスターの comp、1・2・3 スレッド、
  渡すブロック 3000 フレーム)。
- **スレッド**: `Renderer::set_threads(n, init)` で n − 1 本の手伝いのスレッド (`std::thread`) を立て、`Renderer` の drop まで生かす
  (区間・段ごとに `mpsc` で仕事を渡し、終わりの知らせを待つ。呼び出し側のスレッドも 1 本として働く)。段の幅 (最も多い段のトラック数) より多くは立てない。
  `init` は手伝いが最初に呼ぶ (再生・`bench` は `set_thread_priority`。`--priority low` なら手伝いも low)。手伝いの panic は受け止めて呼び出し側で panic にする。
  トラックは `Mutex`、区間の信号は `RwLock` に入れて共有する (検出元は前の段で描き終えているので、ロックを取り合うことはない。`RwLock` は
  音源・fx の trait object が `Sync` でないため信号だけに分けた)。新しい依存は無い。
- **wasmtime**: `Store` は `Send` (`Effect`・`Instrument` は `Send` が要る trait なので、コンパイルが確かめる)。区間ごとに別のスレッドで呼んでよい。
  この構成 (`default-features = false`、`signals-based-traps` なし) はシグナルハンドラを使わず、範囲外のメモリなどは明示の検査でトラップになるので、
  スレッドごとのハンドラの登録は要らない。WASM のスタックは呼んだスレッドのスタックを使う (wasmtime の上限 512 KiB、Rust のスレッドの既定 2 MiB)。
  トラップしたら無音 + 1 行の知らせは `Rt` (インスタンス) の状態なので、どのスレッドで起きても同じ (`wasm_trap_silences` は作ったのと別のスレッドで動かして確かめる)。
- **スレッド数**: `--render-threads N` (`render`・`bench`・`play`・`gui`)。既定は `min(2, 論理コア数 − 1)` (下限 1、`render::default_threads`)。
  `render()`・`Renderer::new` は 1 スレッドのまま (テストは多数の曲を並列に描くので、曲ごと × トラックごとでスレッドが膨れないよう 1 のまま。
  並列にするのは `render_with`・`set_threads` を呼んだところだけ: CLI の `render`・`bench` と再生のワーカー)。`mix` (`Song::render`) は 1 スレッド。
  GUI の設定画面には足していない (足すなら `Config::render_threads` を設定の保存と「楽曲の設定」の欄に)。
- **再生**: ワーカーは手伝いと同じ優先度で描く。眠る割合 (`render_duty`) は描画にかかった実時間で決めるので、並列のあいだはその分 CPU を多く使って
  早く眠る (曲あたりの CPU 時間の合計はほぼ同じ)。`play --device null --stop-after 10` で underrun・xrun 0。

#### 4.1.32 プラグインの探索先と、組み込みの WASM を実行時に読む (2026-12-14)

ユーザーの決定 (冒頭の 16〜20)。

- **探索先** (`plugins::search_dirs`): 順に `--plugin-dir DIR` (何回でも。書いた順) → `$cwd/plugins` → 実行ファイルと同じ階層の `plugins`
  (`current_exe` を `canonicalize` した実体の横。リンクから起動しても実体の横を見る)。
  - `--no-default-plugins` は後の 2 つを両方切る (`--plugin-dir` だけになる。「既定の探索先を使わない」で名前と挙動が素直。検証で読むものを固定するのにも使える)。
  - オプションは main.rs が全部の入口 (`gui`・`play`・`render`・`mix`・`generate`・`bench`) の前に取り除いて読む。
  - 保存先 (`--save-dir`) の下の `plugins/` は探さない。`--save-dir` は `play`・GUI の譜面と状態の保存先だけに戻した
    (`render`・`mix`・`generate`・`bench` は受けない。破壊的変更)。
  - 無い探索先は黙って飛ばす。`--plugin-dir` で明示したものが無いときは `プラグイン: --plugin-dir DIR: フォルダがありません` を出して続ける。
  - 探索先そのものがシンボリックリンクなら辿る (置いた人が選んだ場所なので)。中のリンクは今までどおり辿らない。
- **組み込みの置き場所と名前**: リポジトリ直下の `plugins/ibgm/builtin/builtin.wasm` (1 つのまま。材料のハッシュは同じフォルダの `builtin.src`)。
  → 4.1.34 で `plugins/builtin/{名前}/{名前}.wasm` (1 プラグイン 1 ファイル) に分け、組み込みの判定を作者名 `ibgm` から `builtin` に移した。以下はその前の記録。
  - **公式の作者名 `ibgm` のフォルダの `.wasm` は組み込み**: 名前に接頭辞を付けず (`eq`・`synth`・`fm4` など今までどおり)、時間の上限 (epoch) を掛けない
    (組み込みの Engine)。データ (yaml) は `ibgm/…` でも普通の規則 (`ibgm/プラグイン名/名前`)。
  - 接頭辞なしを残した理由: 譜面の互換性は要らなくなった (決定 20) が、組み込みの名前は譜面の型 (`type: synth`・`type: drum` は本体の
    `SynthParams`・`DrumParams`、`eq` などは `FxSpec` の列挙子と `fx_spec_dispatch!`) と結びついている。全部を `ibgm/builtin/…` にすると、
    型の綴り・作曲の書き出し・README・examples を全部書き換えることになり、特例 1 つ (作者名 `ibgm` のフォルダだけ接頭辞なし) より大きい。
  - 1 つの `.wasm` のままにした理由: 変換は 1 スレッドで大きさにほぼ比例するので、分けても合計は縮まない (分けると SDK・dsp の共通部分が重複して増える)。
    分けて得するのは一部だけを読む場合だが、組み込みはいつも全部要る。
  - リポジトリ直下で `cargo run` すれば `$cwd/plugins` で見つかる。
- **同じ名前**: 文書の上では未定義。実装は先に見つけたものを使う。
  - 同じ `作者名/プラグイン名/ファイル名` が後の探索先にもあれば、後のものは開かない (リポジトリ直下で `target/release/plugins` があっても 2 回変換しない)。
  - 別のファイルが同じ名前を名乗れば、先のものを使い、後のものは `… が複数あります。… のものは使いません` を知らせる (今までの「両方外す」はやめた)。
  - ファイル数の上限 64 は全探索先の合計 (探索先の順・名前順の先頭から)。
- **読む順** (`read_dirs`): `.wasm` を全部読んでから yaml を読む。データのプリセットの試し鳴らし (`check_preset`) が組み込みのシンセを使うため、
  WASM の種類は `KINDS` に先に出す (同じ `OnceLock` の中から引き直すと止まる)。登録簿は組み込み (接頭辞なし) が先、第三者が後。
- **見つからないとき**: 組み込みの種類のうち、譜面の型が前提にしているもの (`synth`・`drum` と、型のあるエフェクト 17 種) が 1 つでも無ければ
  main が止める (`plugins::missing_builtin`。無いまま描くと鳴らないか、`FxSpec::kind` がパニックする)。組み込みが 1 つも無いときの実際の文:

  ```
  エラー: 組み込みの音源・エフェクト (ibgm/builtin/*.wasm) が見つかりません。探した場所:
    /tmp/x/plugins
    /…/target/release/plugins
  実行ファイルの横に plugins/ フォルダを置くか、--plugin-dir で場所を指定してください (開発中はリポジトリ直下で起動するか、cargo xtask plugins で target/ に置く)
  ```

  一部だけ欠けた場合 (古い `builtin.wasm` など) は `… (ibgm/builtin/*.wasm) が足りません (無いもの: eq, phaser)。探した場所: …` で止める。
  `hardclip`・`fm4` は型の無い登録簿の種類なので、欠けても止めない (使う譜面が `unknown variant` の譜面のエラーで読めないだけ)。
  読めなかった `.wasm` は今までどおり標準エラーと GUI の下端の赤い行に出る。
- **テスト**: `cargo test` のカレントディレクトリはクレートのフォルダで、テストのバイナリ (`target/release/deps/`) の横にも `plugins/` は無い。
  `plugins::store` (読まずに引いたときの初期化) が、`cfg(test)` (ibgm-core) と feature `test-util` (他のクレートのテスト。dev-dependencies からだけ有効。
  ルートのパッケージにも足した) のときだけ、コンパイル時の `CARGO_MANIFEST_DIR` からリポジトリの `plugins/` を読む (ibgm-core のテストは見本の
  `examples/plugins/` も)。本番の `main` は必ず先に `load` するのでこの道を通らず、`test-util` 無しのビルドにはリポジトリのパスが入らない。
- **別のカレントディレクトリから `target/release/infinity-bgm`・`infinity-bgm-cli` を起動する** (`scripts/baseline.sh`・検証のスクリプト): `cargo xtask plugins` を 1 回流して
  `target/release/plugins`・`target/debug/plugins` を置く (Unix はリポジトリの `plugins/` へのリンクなので古くならない。Windows は写しなので `plugins/` が変わったら流し直す)。
  `cargo xtask wasm` も最後にこれをする。`--plugin-dir <リポジトリ>/plugins` を付けてもよい。
- **配布**: `cargo xtask dist [DIR]` (既定 `target/dist`) が `cargo build --release` して、実行ファイルと `plugins/` (`.wasm`・`.yaml` だけ) を置く。フォルダごと配る。
- **作り直し忘れの検査** (`wasm_builtin_matches_source`) は、ハッシュの置き場所を `plugins/ibgm/builtin/builtin.src` に変えて同じ (`xtask::BUILTIN_HASH`)。
- **守っている規則**: 名前の規則・大きさの上限・インポート無し (WASI も無し)・読めないファイルの知らせは変えていない。
- **懸念**: 作者名 `ibgm` のフォルダに置かれた `.wasm` は、どの探索先でも組み込みとして時間の上限なしで動く (`$cwd/plugins/ibgm/…` は
  実行ファイルの横の正規の組み込みより先に見つかる)。手元のファイルを置ける人に対する防御ではないが、止まる `.wasm` で描画が止まりうる。
  → ユーザーの決定: このまま扱い、組み込みを実行ファイルの横の `plugins` 以外から読んだときは、起動時に標準エラーへ 1 行
  `プラグイン: 組み込みを <ファイル> から読みました (実行ファイルの横の <場所> のものではありません)` を出す (`plugins::builtin_notice`。
  リンクを解いた実体で比べるので、`target/release/plugins` がリポジトリの `plugins/` へのリンクならリポジトリ直下の `cargo run` では出ない。
  GUI の赤い行・テストの遅延初期化では出さない)。
- **起動時間**: どのコマンドも起動時に変換するので、その分だけ長くなる (`generate`・GUI。`render` は前から払っていた)。キャッシュは入れていない (決定 19)。

#### 4.1.33 主題の作り方を `GenreDef::theme` (`ThemeDef`) に (2026-12-14)

docs/genre_character.md 5.2 の段 ② (a) (出力不変の載せ替え)。

- `GenreDef::hook_style: &Style` を `theme: ThemeDef` にした (melody.rs)。`ThemeDef` は
  `style` (旋律の語法 `Style`: リズムの語彙・反復の構造 `forms`・開始の仕方 `pickup*` ほか) と、主題の前半 8 小節の終止 `mid`・最後の終止 `end`。
  - 終止はこれまで `compose_melody` の中で決めていた (`arrange.house` なら最後を `CAD_OPEN`、ユーロビートのサビは前半も `CAD_TONIC`)。
  - ユーロビートのサビ・チップチューンの主題 A/B・ブリッジも `theme` から読む (値は前と同じ `EURO_SABI`・`CHIP`)。
    ユーロビートのリフ・A/B メロ (`EURO_RIFF`・`EURO_A`・`EURO_B`) と、チップの主題 B の終止 (半終止 2 つ) は系統の組み立ての素材として残した。
- melody.rs にあったジャンルの `Style` (`TRANCE`・`HOUSE`・`EDM`・`CHIP`・`EURO_*`) と `*_MOTIONS` を各ジャンルのファイルへ移した
  (melody.rs は作り方だけ)。hardstyle は `uplifting::TRANCE` を借りている (前と同じ)。
- **データのジャンルの YAML**: `hook_style: <組み込みのジャンル>` → `theme: <組み込みのジャンル>` (語法と終止の組で借りる)。
  前は終止をデータのジャンルの `arrange.house` で決めていたので、`house: true` で `theme` に house 以外を借りる (またはその逆) と主題の最後の音が変わる。
  見本 (`house: false`・`trance`) の曲は変わらない。

#### 4.1.34 組み込みの WASM を 1 プラグイン 1 ファイルに (2026-12-14)

ユーザーの決定: 組み込みを 1 プラグイン 1 ファイルに分け、`plugins/builtin/{プラグイン名}/` に置く (1 つの差し替えがファイルの置き換えだけで済む、
1 つ壊れても読めないのはそれだけ、組み込みが第三者の見本になる)。ビルド時間が延びるのは受け入れる。

- **配置**: `plugins/builtin/{名前}/{名前}.wasm` と材料のハッシュ `{名前}.src` (21 個: エフェクト 17 種・`hardclip`・`fm4`・`synth`・`drum`)。
  名前は譜面の `type:` と同じ (`plugins/builtin/eq/eq.wasm` が `type: eq`)。フォルダを見ればどれが何か分かる。古い `plugins/ibgm/builtin/` は消した
  (`plugins/ibgm/` には他に何も無かったので `ibgm/` ごと無くなった)。
  - 第三者と同じ `{作者名}/{プラグイン名}/*.wasm` の規則に乗り、作者名の位置が `builtin`。組み込み扱い (名前に接頭辞なし・時間の上限なし) の判定は
    作者名 `ibgm` から `builtin` に移した (`plugins::BUILTIN_DIR`。`ibgm` を組み込みにする道は残していない。`ibgm/…` は普通の第三者の名前になる)。
- **入口** (`crates/wasm-builtin`): `src/bin/{名前}.rs` に 1 つずつ、見本 (`crates/plugins/fx-gain`) と同じ `register` + `ibgm_sdk::export_plugin!(register)`。
  `#![cfg_attr(target_arch = "wasm32", no_main)]` で、ネイティブのビルド (`cargo build --workspace`) 用に空の `main` を置く。lib.rs (全部を 1 つに登録していた) は消した。
  - 1 つのクレートに bin を並べたので、`cargo build --target wasm32-unknown-unknown -p wasm-builtin` の 1 回で 21 個が出る (依存のコンパイルは 1 回、
    リンクが 21 回)。wasm32 の bin でも `export_plugin!` の `#[no_mangle]` の関数は公開される (確かめた)。
  - エフェクトを 1 種ずつ登録するため、`ibgm-fx` のモジュール (`basic`・`filter`・`modulation`・`sidechain`・`space`) を `pub` にした。
    `KINDS` を引くと 17 種全部の機械語が入るので、各入口は型を直接指す (`&ibgm_fx::filter::Eq`)。
- **作り直しの再現性**: 元のソースが変わっていないプラグインの `.wasm` は作り直してもバイト列が変わらない。`crates/synth` の既定値を 1 つ変えると
  `synth.wasm` だけ、`crates/fx/src/space.rs` の delay の既定値を変えると `delay.wasm` だけが変わった (戻すと元のバイト列)。
- **ハッシュの照合** (`wasm_builtin_matches_source`): `.wasm` ごとに横の `.src` と比べる (見本の `gain.wasm` も `examples/plugins/example/basic/gain.src`)。
  材料は `xtask::BUILTINS` の表 (エフェクト = `sdk`・`dsp`・`fx`、シンセ・ドラム = `sdk`・`dsp`・`osc`・`synth`、`hardclip`・`fm4` = `sdk` と各クレート) と、
  `crates/wasm-builtin/Cargo.toml`・自分の入口のファイル。クレート単位なので、`crates/fx` を変えると 17 個の `.src` が書き換わる (`.wasm` は変わったものだけ)。
  テストは入口 (`src/bin/*.rs`) と表の名前が揃っていることも確かめる (表に無い入口は置かれないため)。
- **起動時に必ず要るもの** (`plugins::missing_builtin`): 本体が名前で直接引くもの。コードを読んだ結果、今は **21 個全部** がこれに当たる:
  - `synth`・`drum`: 譜面の `type: synth`・`type: drum` (`wasm::synth()`・`drum()` が `expect`)。
  - エフェクト 17 種: 譜面の型 (`FxSpec` の列挙子) で、作曲が構造体のまま作る (`FxSpec::kind` が `expect`)。DJ の繋ぎも `filter`・`delay`・`reverb` を名前で引く。
  - `hardclip`・`fm4`: 作曲が名前で引く (hardstyle のキック、J-core の音源。`crates/compose` の `.expect("… は組み込み")`)。4.1.32 では「欠けても止めない」としたが、
    1 ファイルだった間は一緒に揃っていたので問題が出なかっただけで、分けると欠けた時に `play`・`generate` の途中でパニックしうる。今回、起動時の検査に足した。
  - どれかが無ければ、無いものの名前を並べて止まる: `エラー: 組み込みの音源・エフェクト (builtin/{名前}/{名前}.wasm) が足りません (無いもの: ringmod, hardclip)。探した場所: …`。
    全部無ければ `… が見つかりません。…`。ほかの組み込み (今は無い) は無くても起動し、譜面が引いたときに未知の `type:` のエラーになる。
  - したがって「1 つ壊れてもほかは鳴る」は今の 21 個については成り立たない (壊れたものの名前を言って止まる)。成り立たせるには、作曲・`FxSpec` が
    無い種類を避けるかエラーにする変更が要る (作曲は別の担当の領域なので今回はしていない)。
- **知らせ**: 実行ファイルの横以外から読んだときの知らせはファイルの数だけ出さず 1 行:
  `プラグイン: 組み込み 21 個を <探索先> から読みました (実行ファイルの横の <場所> のものではありません)` (探索先が複数なら `・` で並べる)。
- **起動時の変換を並列に**: wasmtime は 1 ファイルを 1 スレッドで変換し、時間はほぼ大きさに比例する (4.1.30・4.1.32)。合計が 248 KB → 1,755 KB に増えたので、
  `read_dirs` がファイルごとに別のスレッドで読む (`std::thread::scope`。結果は名前順のまま使う)。起動時間は分ける前とほぼ同じ。
- **登録簿の並び**: ファイルは名前順に読まれるので、組み込みのエフェクトは型の並び (`fx::BUILTIN`。「expected one of」の一覧の順) に並べ直す。分ける前と同じ並び。
- **1 ファイルに複数の種類** (3.5 の 5): 組み込みでは使わなくなったが、第三者向けの規則と SDK の ABI (`ibgm_create` の種類の番号) の一部なので残した。
- **大きさ**: 各ファイルに SDK の糊と std の共通部分 (約 70 KB) が入るので、合計は 248,477 → 1,755,408 バイト (7 倍)。小さくする設定
  (`opt-level = "s"`・`name` セクションを落とす等) は入れていない。
- **xtask**: `cargo xtask wasm` は表 `xtask::BUILTINS` の名前ごとに `target/wasm32-unknown-unknown/release/{名前}.wasm` を置き、`.src` を書く。
  `plugins`・`dist` は `plugins/` をフォルダごとリンク・写しするので変更なし。`live` は写しの横に `plugins/` へのリンクを張るだけなので変更なし (テストの例のパスだけ直した)。
- 4.1.35 で入口と中身を 1 プラグイン 1 クレート (`plugins-src/builtin/{名前}/`) にまとめ、`crates/wasm-builtin`・表 `xtask::BUILTINS` は無くなった。

#### 4.1.35 プラグインの元のソースを 1 プラグイン 1 クレートに、`plugins-src/` へ (2026-12-14)

ユーザーの決定: プラグインごとにクレートを分け (`ibgm-fx`・`ibgm-synth` に中身をまとめない。残すのはほかのプラグインでも要る共有の部品だけ)、
置き場所はリポジトリ直下の `plugins-src/` で、中の並びは出来上がりと同じ。

- **配置**: `plugins-src/{グループ}/{フォルダ}/` が 1 クレート。`plugins-src/builtin/eq/` → `plugins/builtin/eq/eq.wasm`、
  `plugins-src/example/basic/` → `examples/plugins/example/basic/gain.wasm` (見本の出来上がりは作者名 `example`・プラグイン名 `basic` のフォルダなので、
  ソースもプラグイン名のフォルダ)。ワークスペースの members・default-members は `plugins-src/*/*` の glob 1 つ。
- **パッケージ名**: 種類の接頭辞 (`fx-`・`inst-`・`dj-`) + フォルダ名 (`fx-eq`・`inst-synth`・`inst-drum`・`dj-brake`。見本は今までどおり `fx-gain`)。
  フォルダ名そのままだと `synth`・`filter` などが本体のモジュール名 (`crate::synth`) と紛れ、`fx-hardclip`・`inst-fm4`・`dj-brake` の既存の付け方とも揃う。
  `.wasm` のファイル名は「パッケージ名から接頭辞を除いたもの」(`fx-gain` → `gain.wasm`。組み込みはフォルダ名と同じ)。
- **クレートの形**: 中身 + `pub fn register` + 最後に `ibgm_sdk::export_plugin!(register)` (3.5 の見本と同じ)。`[lib] crate-type` は
  エフェクト 17 種・`synth`・`drum` が `["cdylib", "rlib"]` (本体のテストがネイティブの定義を引くので rlib も)、`hardclip`・`fm4`・見本は `["cdylib"]`。
  `cdylib` のものだけが WASM になる。`dj-brake` (`plugins-src/builtin/brake`) は繋ぎ方で WASM にまだできない (4.6) ので rlib のまま、`ibgm-player` がネイティブで組み込む。
  - エフェクトの型 (`pub struct Eq` など) は `pub` のまま (本体のテストの `fx::NATIVE` が指す)。`synth`・`drum` は `pub static SYNTH`・`DRUM`。
- **消したクレート**: `ibgm-fx` (`crates/fx`)・`ibgm-synth` (`crates/synth`)・`wasm-builtin` (`crates/wasm-builtin`)。`crates/plugins/` の 4 つは移しただけ。
  `crates/fx/src/{filter,basic,modulation,sidechain,space}.rs` は種類ごとのクレートに分け、`git mv` は一番大きい部分を受け取るクレートへ
  (filter.rs → `eq`、sidechain.rs → `comp`、space.rs → `reverb`、basic.rs → `drive`、modulation.rs → `chorus`)。シンセは `crates/synth/src/{lib,env}.rs` → `synth`、`drum.rs` → `drum`。
- **共有に移したもの** (新しい共有クレートは作らず、`ibgm-dsp` に):
  - `ibgm_dsp::params` (新しいモジュール。`crates/synth/src/params.rs` を `git mv`): パラメータの記述の `num`・`text`・`choice`・`int`・`flag`、
    読み出しの `pick`・`read_nums`・`wave`、マクロ `ibgm_dsp::nums!`。`ibgm-fx` の lib.rs にあった `num`・`choice`・`wave` と sidechain.rs の `text`
    (エフェクトどうしで共有) と、シンセ・ドラムが共有していた params.rs をここにまとめた。`choice` は const fn にした (エフェクトの `const P` で使うため。値は同じ)。
  - `ibgm_dsp::{flush, ends, lerp}`: `ibgm-fx` の lib.rs にあった LFO・帰還路の補助 (delay・reverb・chorus 系が共有)。
  - 1 つのプラグインだけが使うもの (`db_to_lin` は comp、`Biquad` は eq、`Freeverb` は reverb、エンベロープ `env.rs` は synth) はそのクレートに残した。
  - ibgm-synth を「シンセとドラムの共有部分」として残す案より dsp に移す方を選んだ: 分けた後の共有部分は params.rs (約 70 行) だけで、
    エフェクトの共有の部品 (`num`・`choice` など。`choice` はシンセのものと同じ関数) と同じ性質。クレートを 1 つ残すより、dsp に 1 ファイル足す方が小さい。
  - 共有のクレート (`sdk`・`dsp`・`osc`・`transitions`) は `crates/` のまま。`ibgm-osc` はプラグイン (`synth`) しか使わないが、組み込みのオシレータの登録簿で
    第三者も使う共有の部品 (`sdk`・`dsp` と同じ扱い) なので動かしていない。`ibgm-transitions` (組み込みの繋ぎ方 7 種、ネイティブ) も今回の対象外。
- **`cargo xtask wasm`**: `xtask::wasm_files(root)` が `plugins-src/{builtin,example}/*` の `cdylib` のクレートを数え、1 回の
  `cargo build --release --target wasm32-unknown-unknown -p fx-autopan -p fx-chorus …` (22 個) で全部を作る (依存のコンパイルは 1 回)。表 `BUILTINS` は無くなった。
  - 材料のハッシュ (`.src`) は「クレートのフォルダ + `[dependencies]` を辿ったワークスペースの path の依存」。ルートの `[workspace.dependencies]` の path を引く
    (`ibgm-dsp` → `crates/dsp` → `ibgm-sdk` → `crates/sdk`)。エフェクトは sdk・dsp、`synth` は sdk・dsp・osc、`hardclip`・`fm4`・見本は sdk だけ。
  - 出力の場所を `CARGO_TARGET_DIR` に従うようにした (`plugins`・`dist` と同じ。前は `target/` 決め打ち)。
  - テスト `wasm_builtin_matches_source` の「入口のファイルと表の名前が揃う」検査は消した (一覧がフォルダから導かれるので、ずれようがない)。
- **再現性**: eq の既定値を 1 つ変えると `eq.wasm`・`eq.src` だけが変わり、戻すと元のバイト列。`crates/osc` の三角波の式を変えると `synth.wasm`・`synth.src` だけ。
  `ibgm_dsp::flush` のしきい値を変えると、`.wasm` は使う 4 つ (`delay`・`reverb`・`flanger`・`phaser`) だけ、`.src` は dsp に依存する 19 個が変わった。
- **本体のテスト** (WASM とネイティブの比較) は残した。ibgm-core の dev-dependencies に 19 個 (エフェクト 17 種・`inst-synth`・`inst-drum`) を path で足し、
  `ibgm_fx::KINDS` の代わりに `fx::NATIVE` (`#[cfg(test)]`、17 種の型の並び)。19 行は多いが、比べる対象を各プラグインのクレートのテストに移す案
  (各クレートが自分の `.wasm` を wasmtime で読んで比べる) は ibgm-core (wasmtime) への dev-dependency が 19 か所に増え、本体のマニフェストの読み方も各所で要るので採らなかった。
- **ネイティブのビルド**: default-members にプラグインのクレートを入れた (前の `crates/fx`・`crates/synth`・`crates/plugins/*` と同じく、中のテストが `cargo test` で走るように)。
  `wasm-builtin` (入口だけ) を外していたのに倣うと中身のテスト (`synth` の `waves_match_osc_kinds`・`hardclip`・`fm4`・`brake` の単体) が流れなくなるため。
  代わりにネイティブでも cdylib を 21 個リンクする (空からの `cargo build --release` が少し長くなる)。
- 音: `scripts/baseline.sh compare` 304 ファイル全部一致。`.wasm` のバイト列はパス (パニックの文言の位置) が変わったので全部変わった。

#### 4.1.36 シンセのステップ型 LFO (`step`) と変調の行き先 `reso` (2026-12-15)

設計は docs/preset_plan.md 5.2 の推奨どおり。触ったのは組み込みのシンセ (`plugins-src/builtin/synth`) と本体の譜面の型 (`crates/core/src/synth.rs`) だけ
(`crates/sdk`・`crates/dsp` は触らないので、作り直した WASM は `synth.wasm` 1 つ)。

- **平らなパラメータ**: 98 → 117 項目。並びの末尾 (変調の欄の後ろ) に `step.v0`〜`step.v15`・`step.rate` (0.25)・`step.glide` (0)・`step.len` (16、数値で持ち
  整数に丸める) の 19 個を足した。既存の項目の番号は変わらない。変調の入力の選択肢の末尾に `step`、行き先の末尾に `reso` (本体の `ModSrc::Step`・`ModDst::Reso`)。
- **値の計算**: `control` (制御ブロックごと) に `ctx.beat / rate` から段を引く (`StepP::at`。ボイスごとに持たない)。段の頭で前の段の値から直線で移り、
  その長さは `glide` (段の長さに対する割合) と 4 ms の大きい方 (`STEP_MIN_RAMP`。glide 0 でも音量のゲートでクリックが出ない)。
  `step` を入力にする割り当てが無いシンセは計算しない。BPM・拍は既存の `Ctx` (`spb`・`beat`) で足りたので SDK は変えていない。
- **前と同じ出力**: reso の行き先は `f.reso + m[8]` (割り当てが無ければ 0 を足すだけ。`Svf::set` が 0〜1 に制限)。`scripts/baseline.sh compare` で
  main の 304 ファイルが一致 (増えたのは見本 `examples/step_lfo.yaml` の 2 ファイルだけ)。
- **検査**: `inst-synth` のテスト (16 分ごとのカットオフ・テンポへの追従・小節の頭で 1 段目・glide 0 でクリックなし・reso・step を使わない音は同じ・
  決定的・描画の区切り方に依らない)、本体の `step_lfo_yaml` (書式の読み書き・16 個の上限)、`inst_param_index_matches_names` に step の 19 個。
- **限り**: 位相は曲頭からの拍だけ (ノートごとに頭から、は無い)。拍子の変更 (`meter`) や `len × rate` が小節の長さで割り切れない設定では、
  小節の頭で 1 段目とは限らない (`Ctx` に小節の位置が無いため)。

#### 4.1.37 reverb の `modulation`・`duck`・`freeze` (2026-12-16)

docs/space_fx_plan.md 案 3 (6.2 の作業 2)。触ったのは `plugins-src/builtin/reverb` (と作り直した `reverb.wasm`・`.src`) と本体の譜面の型 `fx::Reverb` だけ。
曲 (作曲の側) にはまだ当てていない。

- **項目**: `ParamDesc` の末尾 (`dry` の後ろ) に `modulation` (0)・`duck` (0)・`freeze` (0) の 3 つ。既存の番号 (オートメーションの番号) は動かない。
  譜面では `{ type: reverb, ..., modulation: 1, duck: 0.5 }`、オートメーションは `fx.reverb.freeze` など (既存の仕組みのまま)。省略は 0 で、
  書き出しも 0 なら省く (既存の譜面はそのまま読め、そのまま書ける)。`mod` は Rust の予約語で、`fx_params!` の `stringify!` が `r#mod` になるので `modulation` にした。
- **modulation** (0〜1): 8 本のコムの読み出し位置を `a·(1 + sin)` (a = modulation × 12 サンプル @44.1 kHz) だけ前に寄せて線形補間で読む。
  速さはコム k で 0.3 + 0.8·k/7 Hz、位相はコムごとに 1/8、右は 1/4 周期ずらす。位相は曲頭からのサンプル位置 (`ctx.frame`) で決め、
  値は `control` で制御ブロックの両端を求めて直線補間 (1 サンプルあたり sin 1 回分)。ピッチの揺れの上限は 12·2π·1.1/44100 ≒ 0.19 % (3.3 セント)。
  Dattorro のプレートの揺れ (約 12 サンプル) と同じ大きさにした。
- **duck** (0〜1): 入力 (L+R、フィルタの前) の包絡 e (ピーク、アタック 1 ms・リリース 50 ms。docs/space_fx_plan.md 3 章の目安
  「attack 0、release 40〜50 ms」) で wet に `1 / (1 + duck·16·e)` を掛ける。
- **freeze** (0.5 以上で効く): 入力を 0、帰還を 1、damp を 0 にする (コムが損失の無い循環になり、大きくも小さくもならない)。
  切り替えは 1 制御ブロック (32 サンプル) の直線。帰還は `fb·(1−z) + z` で z = 1 のときちょうど 1。
- **既定で出力不変**: `process` は 3 つとも 0 (freeze は前後の制御ブロックとも 0) なら、足す前と同じ計算の形 (`render::<false>`。
  コムの読みも `process::<false>` で整数の位置) を通る。プラグインのテスト `default_matches_before` (足す前のコードで取った出力のハッシュと一致)、
  変更前後のバイナリで uplifting・synthwave・deep-house の seed 1 の譜面を描画した WAV がバイト単位で一致、`score_digest` は bless なしで通る。
- **数字** (プラグインのテスト、48 kHz):
  - modulation: Freeverb の左右はコムの長さが違うので、モノの入力でも左右の相関は mod 0 で 0.007 (インパルスの尾) とほぼ 0 で、
    mod で**下がる余地が無い** (案の「左右の相関が下がる」は当たらなかった)。効くのはコムの共振の鳴きで、尾 (size 0.9) の 200〜1200 Hz の
    スペクトルの尖り (上位 1 % と中央値の比) が 14.7 → 11.7 dB。線形補間の読みが帰還路で高域を削るので、尾の大きさは 1.3 dB 下がる。
  - duck 1: 440 Hz (振幅 0.3) が鳴っている間の wet が −20.1 dB、切れて 0.2〜0.6 秒後は −0.4 dB (尾が戻る)。
  - freeze: 0.5 秒目からオートメーションで掛けると、入力のノイズが続いていても尾は 1 秒目 −8.22 dB → 10 秒目 −8.24 dB (mod 0)。
    mod 1 と重ねると補間の損失で 10 秒に −5.4 dB 減る。どちらも有限で、1 秒ごとの窓で 1 秒目を超えない。外すと普通に減衰する (4 秒後 −127 dB)。
- **負荷** (ネイティブ、20 秒のノイズ、同じ試験の中で足す前のコードと交互に 9 回の最小): 既定 (どれも 0) は足す前と同じ。
  modulation は大きく重くなり、duck・freeze は少し重くなる。

### 4.2 確認のコマンド (各段の前後でビット一致)

crate_split.md 4.1 を、11 ジャンル・明るさ・`--after` の連鎖まで広げたもの。`scripts/baseline.sh` の 1 コマンドで回す
(macOS の開発機用。zsh / bash と既存の CLI だけ。Windows では回さない)。

```sh
cargo build --release
cargo xtask plugins                          # 最初に 1 回 (組み込みを target/release の横に。4.1.32)
scripts/baseline.sh snapshot $SCRATCH/bl     # 変更前のバイナリで基準 ($SCRATCH/bl/base と base.sha)
# … 変更してビルド …
scripts/baseline.sh compare $SCRATCH/bl      # $SCRATCH/bl/new に作り直して比べる。「一致」か、違うファイルと譜面・ログの diff の頭
target/release/infinity-bgm-cli bench --priority normal --genre piano-house,peak-time,melodic-dubstep --songs 3   # 実時間比 (前後を交互に 2 回。揺れの範囲で比べる)
```

- 書くのは引数のディレクトリの下だけ。`snapshot` は `base` が既にあれば止まる。`compare` は `new` を作り直す。
- 環境変数: `BIN` (比べるバイナリ。既定 `target/release/infinity-bgm-cli`)、`JOBS` (並列数、既定 5)。
  変更前のバイナリを別の名前に写しておけば、`BIN=… scripts/baseline.sh snapshot …` で後から基準を取り直せる。
- 中身 (256 ファイル):
  - `generate` の譜面と標準エラーの要約 (曲名・ジャンル・テンポ・キー・明るさ):
    11 ジャンル × seed 1・2・42、`--mood 1`・`--mood 5` (seed 7)、`--after` (seed 8、前の曲は `examples/gen_pianohouse.yaml` と
    `examples/gen_eurobeat.yaml` に固定し、生成の変化が連鎖しないようにする)。
    ジャンルを省略した seed 1〜11 (seed からの選択) と、その `--after examples/gen_pianohouse.yaml` 付き (`next_genre` の選択)。
    ジャンルの一覧はバイナリの使い方の表示 (`generate --genre`) から取る (登録簿の並び)。
  - `examples/` と `tests/fixtures/` の `render` (24bit の WAV と、所要時間を除いた表示)。
  - `mix examples/pair_a.yaml examples/pair_b.yaml --transition all --seed 1` の `--stretch auto` と `off` (7 種 × 2 の WAV と表示)。
- 段 0 の `ibgm-sdk` の空のクレートは作っていない (段 2a で作った)。

- 無限再生の並び (`next_genre`・選び直し) は `play` を使わずに確かめる。
  `cargo test --release -p ibgm-compose -- reroll mood_changes_in_endless_chain` (`compose/tests/reroll.rs` の `*_is_deterministic` など、`tests/mood.rs`) を流す。
  - これらは性質 (決定性・偏り) を見るテストで、曲順の固定値は持っていない。
  - 段 4a の前に、`Endless` で 30 曲作った (ジャンル, 曲名) の列を基準として scratchpad に書き出し、段の後に比べる。
- 段 6 (DJ) は、`mix --transition all` に加えて、自動選択のテスト (`dj::tests` の `auto_choice_is_balanced`・`kind_distribution`・`skip_auto_is_balanced`) を流す。
  - 自動選択の列そのものは、`play --device null --stop-after 20 --seed 1` の表示を前後で比べる。
- 速さは `bench --priority normal --genre pianohouse,peaktime,melodicdubstep --songs 3` の実時間比で見る。
  他のビルドと並ぶと揺れるので、比べるのは同じ時間帯の前後だけ。

### 4.3 新ジャンル 3 つを足す時期

| ジャンル | 要るもの | 足す時期 (推奨) | 理由 |
|---|---|---|---|
| progressive house | 既存の EDM・house の部品、プリセット数種 | **段 4f の直後** (データのジャンルの最初の実例。決定 4) | データだけで作れるかを確かめる、いちばん良い試金石。急ぐなら今の方式でもすぐ足せる (作業量 小) |
| hardstyle | `hardclip` (段 2)、キックの尾の音程を譜面に追従 (キットのデータ or 音源のプラグイン、段 3)、150〜160 BPM のテンポ域 | 段 4 の後 | エフェクト・音源のプラグインの両方を使う |
| J-core / FM ゲーム音楽 | `fm4` (段 3c)、チップの構成の文法 (既存の部品 `chip`) | 段 4 の後 | 音源の trait と、既存の構成の文法の共有を確かめる |

比較:

- **先に足す** (今の方式で 3 つ):
  - 1 ジャンルあたり約 83 か所 (psytrance の実績) を足し、段 4c・4d で移す量が約 3/11 増える。
  - 移す作業は機械的 (表の腕が 1 つ増えるだけ) なので、増える手間は段 4 の一部で済む (推定)。
  - 新しいエフェクト・音源 (hardclip・fm4) は今の方式でも `FxSpec`・`Wave` に足せる。ただし後で trait に移すときに組み込みに残すかを決め直す。
- **後に足す**: 段 4 の終わりまで (段 4c・4d が大) 待たされる。代わりにプラグインの形を実物で確かめられる。
- **推奨**:
  - progressive house は段 4f を待って、データのジャンルの検証に使う (決定 4: プラグイン化のあと)。
  - hardstyle と J-core は、必要なエンジンの追加 (段 2・3c) の後。

### 4.4 統括の仮の方針との違い (詳細)

1. **段 1 (`Genre` を開く) を作曲より前に**:
   - `Genre` は `ibgm-core` の譜面の型で、DJ (`Song::genre`)・エンジン・再開ファイル・GUI のトグル (固定長の配列) が持ち回っている。
   - 第三者のジャンルは、ここが開かない限り存在できない。小さく独立した変更なので先にやる。
2. **音源はデータの問題**:
   - プリセット 107 種とキット 12 種は数値の表で、trait にすると速さと書き出しの差分の両方で損をする。
   - データにすると、第三者・実行時の読み込みにもそのまま開ける。trait は新しい合成方式 (fm4) と、オシレータ (決定 7、3.2.1)。
3. **DJ は最後**:
   - 要望が無い。切り出すと `Transition` の 30 フィールドの状態が境界に出る。
   - データで書く案 (D1) は、作曲側の登録簿の作りが固まってから同じ形でやるのが安い。
4. **ジャンルの別クレート化は後**:
   - 段 4e までは `ibgm-compose` の中のモジュール。第三者には先にデータのジャンルを開ける。
   - `Plan`・`Builder` を公開 API にするのは、`ArrangeApi` が落ち着いてから。
5. **バイト一致の例外**:
   - 部品の横展開 (別のジャンルの候補に足す) と、DJ の種類の追加は、既存の出力を変える。
   - これは段の中ではやらず、別の変更として「変わるジャンル・変わる理由」を書いてから入れる。

### 4.5 並行できる作業・できない作業

| 作業 | 段 1〜3 (core) と | 段 4 (作曲) と | 段 6 (DJ) と |
|---|---|---|---|
| 新しいプリセット・キットの追加 | **不可** (段 3a・3b の間。synth.rs のその範囲が消える) | 可 | 可 |
| 新しいエフェクト・音源の機能 | 段 2・3c の間は不可 | 可 | 可 |
| ジャンルの調整・追加 (作曲) | 可 (段 1 の `Genre` の変更だけ合わせる) | **不可** (同じ関数を書き換える。4c・4d は関数単位で短く区切るので、区切りの合間なら可) | 可 |
| DJ・GUI・エンジン | 段 1 の `Song::genre` だけ合わせる | 可 | 不可 |
| 文書 | 可 | 可 | 可 |

- 段 2・3 (core) と段 4 (compose) は別のクレートなので、別の担当が並行して進められる。
  ただし、段 3a で `preset:` が名前になると、作曲側の `Preset::X` の参照 (テスト以外で 270 か所) が影響を受ける。
  - 段 3a では `Preset` の enum を「組み込みの名前の定数」として残し、作曲側を変えない形にする。
- 同時に動かす担当は 3 名までなので、組み方は次がよい:
  - 「core の段 (2・3) 1 名」+「作曲の段 (4) 1 名」+「作曲の調整・ジャンル 1 名 (段 4c・4d の区切りの合間)」。

### 4.6 組み込みの音源・エフェクトを WASM へ移す (決定 13) の見積もり

WASM 段 1 で基盤を入れ、eq・phaser・hardclip・fm4 を置き換えた (4.1.26)。下は段 1 の前の見積もり (ビット一致の方針は決定 15 で不要になった)。続きの案は 4.1.27。残っている作業:

- **エフェクト 17 種 (`ibgm-fx`)・オシレータ 10 種 (`ibgm-osc`)・`fm4`・`hardclip`**: 依存は `ibgm-sdk` と `ibgm-dsp` だけで、ファイル・時刻・
  `HashMap` の列挙順を使わない。クレートごと `wasm32-unknown-unknown` へビルドできる見込み (未確認。最初に `cargo build --target wasm32-unknown-unknown -p ibgm-fx` を試す)。
  - 要るもの: ゲスト側のアダプタ (SDK に。trait の実装を WIT の関数に写す)、ホスト側のアダプタ (本体に。WASM のインスタンスを包んだ `Effect`・`Osc`・`Instrument`)。
  - サイドチェイン (`Source::Signal` の `sc`)・ノートの開始位置 (`triggers`) は、ブロックごとの線形メモリへのコピーと `create` の引数で渡せる。
  - オシレータは呼び出しが細かい (声ごと・32 サンプルごと)。WASM の境界の費用が効くので、オシレータを単独で WASM にするより、
    シンセごと WASM に入れる (下) 方が速い見込み。
- **シンセ・ドラム (`ibgm-core` の `synth.rs`)**: 譜面の型 (`SynthParams`・`DrumParams`・`Preset`・`DrumKit`) と serde の差分の書き出し、
  データのプリセットの登録簿 (`plugins.rs`) と結びついている。切り離し方:
  1. 譜面の型は本体に残す (YAML の綴り・差分の基準・プリセットの解決は本体の仕事)。
  2. 合成の内側 (`Synth`・`Drum`・`KitDef`・包絡・フィルタ) を別クレート (`ibgm-synth`、依存は sdk・dsp・osc) に移し、
     パラメータを平らな数値の並び (`ParamMap` か固定長の `[f32]`) で受け取る形にする。`SynthParams` → 平らな並びの変換は本体に置く
     (`mods` の可変長の割り当ては「最大 N 本」の平らな項目にする)。
  3. その上で `ibgm-synth` を WASM へビルドする。キットの表 (`builtin_kit`) も一緒に移る。
- **速度**: 音源が描画時間の大半を占める。wasmtime の JIT はネイティブより遅い (5 章の推定) ので、`bench` の実時間比は大きく落ちる見込み。
  SIMD (wasm の simd128) の有無で大きく変わるので、エフェクト 1 種・シンセ 1 種で先に測る。受け入れの目安は今と同じ (揺れの範囲) にはならないので、
  ユーザーに許容範囲を決めてもらう。
- **ビット一致の確かめ方**: f32 の四則と `sqrt` は WASM でも IEEE で同じ結果。`sin`・`exp`・`tanh`・`powf` などは Rust の `std` が
  プラットフォームの libm を呼ぶので、WASM (Rust の libm) とネイティブで最後の桁が違いうる。
  - 先にネイティブ側も `libm` クレートに揃えるコミットを分けて入れ (そこで baseline が変わるなら基準を取り直す)、その後の WASM 化は `baseline.sh compare` の 256 一致で確かめる。
  - NaN のビット列は wasmtime の NaN の正規化を有効にして揃える (5 章)。
- **順番の案**: ① `libm` に揃える ② ホスト・ゲストのアダプタと `hardclip` で道を通す ③ エフェクト 17 種 ④ `fm4` ⑤ シンセ・ドラムの切り離しと移動 (いちばん大きい)。

---

## 5. 実行時プラグインの選択肢 (将来、第三者への配布を前提に)

| | データ (YAML) | WASM (wasmtime / wasmi) | dylib (C ABI / abi_stable) | スクリプト (rhai / Lua) |
|---|---|---|---|---|
| 書けるもの | プリセット・キット・ジャンル定義 (既存の部品の組み合わせ)・トランジション (D1)・エフェクトのチェーン | すべて (作曲の部品・エフェクト・音源) | すべて | 作曲の判断 (重み・部品の選択・clip の文字列)。DSP は遅すぎる |
| 第三者が作る手間 | 最小 (YAML を書くだけ) | Rust で `ibgm-sdk` を使い `wasm32` へビルド。WIT のバインディングは SDK が用意 | Rust のバージョン・ABI を本体に合わせて、OS ごとにビルド | 小 (スクリプトを書くだけ) |
| 配布 (Windows・macOS) | 1 ファイルで共通 | **1 つの .wasm で共通** | OS・CPU ごとに .dll / .dylib。macOS は署名・公証が無いと Gatekeeper が止める | 1 ファイルで共通 |
| 安全性 | 安全 (値の範囲の検査だけ) | サンドボックス。パニックはトラップとして捕まえられる。燃料 / epoch で無限ループを止められる。メモリの上限 | **無し**。クラッシュ・メモリ破壊がアプリごと落とす | 比較的安全 (rhai は操作数の上限あり) |
| 決定性 | 完全 | 高い。NaN のビット列だけは非決定になりうるので、wasmtime の NaN の正規化 (`cranelift_nan_canonicalization`) を有効にする | 本体と同じ (コード次第) | rhai は決定的。Lua は `pairs` の順が非決定なので禁止が要る |
| 性能 | 本体と同じ (本体のコードが解釈) | JIT (wasmtime) でネイティブより遅い (推定)。境界の呼び出しは 32 サンプルに 1 回なので費用は小さい。wasmi (インタプリタ) はさらにずっと遅い (推定) | ネイティブ | ネイティブよりずっと遅い (推定)。作曲 (先行して作る) なら許容 |
| ビルドサイズの増分 | ほぼ 0 | wasmtime で 10〜20 MB (推定)、wasmi で 1〜2 MB (推定) | ほぼ 0 (abi_stable は数百 KB) | rhai 1〜2 MB、mlua (Lua を同梱) 0.5〜1 MB (推定) |
| 本体の作る手間 | 小 (段 3a・3b・4f・6 の延長) | 大 (ホストの実装、WIT の定義、適合テストの WASM 版) | 中 (ABI の層) + 配布の手間が利用者側に | 中 (API のバインディング) |
| 第 1 段階の trait との関係 | 段 3a・3b・4f・6 がそのまま実行時に効く | trait のメソッドを WIT の関数に 1 対 1 で写せる (2.1 の規則がそのため)。ゲスト側は SDK のアダプタが trait を実装 | trait をそのまま使えない (Rust の trait オブジェクトは ABI が不安定)。C ABI の関数表への写しが要る | trait とは別の API (スクリプト向けの関数) が要る |

**道筋** (決定 6: データは第 1 段階から実行時にも読む。WASM は後回し):

1. **データ (段 3a・3b・4f・6)**: 第三者に最初に開く面。配布・安全・決定性に問題が無い。
   各段で、組み込みのデータ (`include_str!`) と同じ読み込みをファイル (保存先の `plugins/` など、置き場所は段 3a で決める) からも行う。
2. **WASM** (データで書けないコードが第三者から要るようになったら):
   - 作曲の部品とエフェクトから始める。どちらも先行して処理するワーカーで動き、リアルタイムの制約が無い。
   - 音源は描画時間の大半を占める (`bench` の無音の表で、パッド 8 トラックの音源だけとエフェクト 1 種を挿した増分を比べられる)。速さを見てから。
   - DJ の繋ぎはミキサーのスレッドで動くので最後。
3. **dylib は採らない**:
   - 第三者のコードがアプリごと落とせる。OS ごとのビルド・macOS の署名が利用者の負担になる。配信中に落ちる道具は困る。
4. **スクリプトは作曲の判断に限れば候補**。ただし WASM と二重に持つ理由は薄い。データで足りない部分が「重みの計算」程度なら、データの式 (条件 → 倍率) を広げる方が安い。

**第 1 段階の trait から WASM へ移るときに変わること**:

- **変わらない**:
  - trait の形 (メソッド・引数)。2.1 の規則を守っていれば WIT の関数にそのまま写せる。
  - 登録簿の名前・版・適合テストの中身。
- **変わる**:
  - 登録の方法: 明示的な登録関数 → ファイル (`plugins/*.wasm`) の走査と、マニフェスト (名前・版・権限)。
  - 呼び出し: `Box<dyn Effect>` の代わりに、WASM のインスタンスを包んだ `Effect` の実装を本体が持つ (本体側のアダプタ 1 つ)。
    ブロックの受け渡しは線形メモリへのコピー (32 サンプル × 2ch、無視できる)。
  - 作曲の部品の `ArrangeApi`: ホスト関数として公開する。`Builder` への参照は渡せないので、命令 (clip を置く・値を書く) の列を返す形にする。
    **この形を第 1 段階から採っておく** (3.4.5 の `ArrangeApi` を「命令を積む」API にする) と移行が軽い。
  - 失敗の扱い: `catch_unwind` → トラップの捕捉。燃料・メモリの上限を設定に足す。

---

## 6. ユーザーに決めてもらうこと

決定済み (この文書の前提): プラグインは将来的に第三者にも開く / 作曲手法はジャンル丸ごと + 部品の 2 階層。
2026-12-13 の決定 (冒頭の 3〜7) で、下の表の上 5 項目とオシレータの扱いが決まった。

| 項目 | 選択肢 | 推奨 / 決定 |
|---|---|---|
| 実行時の読み込みをいつ入れるか | A: 第 1 段階では入れない (組み込みだけ) / B: データ (プリセット・キット・ジャンル定義) は第 1 段階で実行時にも読む / C: WASM まで早めに | **決定: B** (データは第 1 段階から、WASM は後回し) |
| 順番 | A: 本文の順 (Genre を開く → エフェクト → 音源 → 作曲 → 新ジャンル → DJ) / B: 統括の仮案 (エフェクト → 音源 → DJ → 作曲) / C: 作曲を先に | **決定: A** |
| DJ をプラグイン化するか | A: データの繋ぎ (D1) を段 6 で / B: 見送り (登録簿と表示名だけ) / C: trait (D2) | **決定: 最後 (段 6) に行う**。形は推奨の A (D1) のまま、段 6 の前に確かめる |
| progressive house を足す時期 | A: 段 4f の後 (データのジャンルの検証) / B: 今の方式ですぐ | **決定: A** (プラグイン化のあと) |
| hardstyle・J-core を足す時期 | A: 段 4 の後 / B: エンジンの追加 (hardclip・fm4) だけ先に組み込みで足して、すぐ | **決定: A** (順番の決定で、新ジャンルは作曲の段の後) |
| オシレータを開くか | A: 開かない (初版の推奨) / B: trait にする | **決定: B**。呼び出しの単位は 3.2.1 (推奨: (c) で始めて trait の形は (b)、音源の段の最初に計測) |
| 組み込みのエフェクトも trait に移すか (段 2b) | A: 移す (ドッグフーディング) / B: enum のまま | **決定: A** (決定 8。段 2a の次の段 2b で) |
| プリセット・キットの置き場所 | A: YAML を本体に埋め込み (`include_str!`) + 追加はファイルから / B: すべて外部ファイル | **A** (配布物が 1 ファイルのまま) |
| 部品の横展開 (他のジャンルの候補への追加) の扱い | A: 別の変更として、変わるジャンルを明記して入れる / B: ジャンル追加の変更に含めてよい | **A** (バイト一致の確認と分けるため) |
| 第三者の名前空間 | A: `作者/名前` / B: 接頭辞なし (先勝ち) | **A** |
| 作曲の内部 API (`ArrangeApi`) をいつ第三者に開くか | A: 自分のジャンルで 2〜3 個使って落ち着いてから / B: 段 4 と同時 | **A** (それまでは feature `unstable-parts`) |
