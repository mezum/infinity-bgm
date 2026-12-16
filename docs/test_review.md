# テストと検証手順の見直し (調査、2026-12-14)

> ジャンルの名前の付け直し (2026-12-14): edm → `bigroom` (Big Room)、house → `pianohouse` (Piano House)、techno → `peaktime` (Peak Time Techno)、trance → `uplifting` (Uplifting Trance)、dubstep → `melodicdubstep` (Melodic Dubstep)、hardstyle → `euphoric` (Euphoric Hardstyle)。旧名の別名は無い。日付つきの調査・記録の本文は書いた時点の旧名のまま (テスト名・ファイル名・コマンド例は新しい名前に直した)。

全テスト (`IBGM_TEST_JOBS=5 cargo test --release --no-fail-fast -- --test-threads=4`) が 20 分前後かかるので、
時間の内訳を測り、不要・重複・削れるものを洗い出した。**この文書は調査だけで、コードは変えていない。**
「確かめた事実」(計測・コードを読んで確かめたこと) と「推測」(見積り・判断) を分けて書く。
計測は 19a984d、行番号 (file:line) は 6ecc48c (main。19a984d からテストは melody.rs しか変わっていない) のもの。

## 1. 結論

- 全テストの時間のほぼ全部が `ibgm-compose` の実行ファイル (1103〜1124 秒)。その CPU 時間の **約 9 割は曲全体を描画する 16 本のテスト**
  (計 約 5900 CPU 秒、描画 1 曲 ≈ 15〜22 CPU 秒)。作曲だけのテスト 112 本は全部で 640 CPU 秒・単独で 129 秒しかかからない。
- 効果の大きい順に:
  1. `chain_types_sane` (1 本で 1740 CPU 秒 = compose の 27%): 13 ジャンル × 6 通りの曲全体を 78 回描画している。ジャンルを絞る・
     最初のドロップまでに切る、で 1200〜1500 CPU 秒減らせる見込み。
  2. 曲全体の音量・高域・ステレオを見る 4 種のテスト (`*_loudness` 9 本・`master_highs`・`stereo_width_and_mono`・`break_build_kick_fade`
     の全体の描画) が **同じ (ジャンル, seed) の曲を別々に描画している**。1 回の描画から全部の指標を取れば、検出力を落とさずに
     約 1100 CPU 秒減る。ついでに、今は曲全体の RMS の回帰の検査が 1 曲 (house・trance・EDM、`break_build_kick_fade` の中) か無い (eurobeat・chiptune) ジャンルも 3 曲ずつ見られる。
  3. 上の 2 つで compose の CPU 時間 約 6500 秒のうち 約 2300〜2600 秒 (35〜40%) が減り、compose の実時間は 1103 秒 → **約 660〜720 秒**
     (全テストで 7 分前後の短縮) と見積もる (推測。6 章)。
- seed を減らす案 (音量 10 → 5 曲、`master_highs` 3 → 1 曲) は、計測した値で見ると **検出力がはっきり落ちる** (曲ごとのばらつきの検査が
  緩くなる) ので勧めない (5 章)。
- `#[ignore]` のレポート・doc テスト・player / core のテストは時間にほぼ効いていない。WASM 化の後に残ったネイティブとの比較 (core) は
  今も意味があり軽いので残す。
- 統括のマージ前の検証のうち「明るさ × ジャンル 264 曲」と「ジャンル指定なし 150 曲の並び」は出力が変わらない変更のための検査で、
  テストとは重なっていない。出力を変える変更では毎回「全部違う」になるだけなので省ける。264 曲の方は 11 ジャンルしか見ていない
  (proghouse・hardstyle・jcore が抜けている)。

## 2. 時間の内訳 (確かめた事実)

### 2.1 実行ファイルごと

統括の全テストのログ (`test-19a984d.txt`・`test-3f80f2b.txt`、Apple M4 10 コア) の `finished in`:

| 実行ファイル | テスト | 時間 |
|---|---|---|
| `ibgm-compose` | 128 本 (+ ignore 72) | 1123.5 秒 / 1103.1 秒 |
| `ibgm-player` | 54 本 (+ ignore 6) | 18.3 秒 / 20.3 秒 |
| `ibgm-core` | 63 本 (+ ignore 3) | 3.6 秒 / 3.9 秒 |
| `infinity-bgm` (アプリ) | 16 本 | 0.6 秒 |
| ほか (プラグイン・sdk・synth・osc 等) | 計 16 本 | 0.0 秒 |
| doc テスト (13 クレート、どれも 0 本) | 0 本 | 合計 1.9 秒 (`cargo test --release --doc` を作り直し無しで実測) |

これに加えてビルドがある (`cargo test --release -p ibgm-compose --no-run` が負荷のある状態で 1 分 56 秒。全体のビルドは変更の範囲次第)。
テストの見直しで縮められるのは compose だけと言ってよい。

### 2.2 compose の中

測り方: `cargo test --release -p ibgm-compose --no-run` で作ったテストの実行ファイルを `crates/compose` で
`/usr/bin/time -l env IBGM_TEST_JOBS=4 <bin> --exact --test-threads=1 --nocapture <名前>` で 1 本ずつ動かし、user (CPU 時間) を見た。
同じ機械で別の作業が動いていて負荷 (load average) が 6〜22 と揺れたので、**実時間より CPU 時間を比べる**。同じテストの 2 回の計測で
最大 3 割ずれた (`master_highs` 883 / 1131 CPU 秒)。

| テスト (場所) | 描画するもの | CPU 秒 | 実時間 (jobs 4) |
|---|---|---:|---:|
| `chain_types_sane` (crates/compose/src/compose/tests/sound.rs:414) | 13 ジャンル × (元 + 型 5 通り) の曲全体 = 78 曲 | 1740〜1890 | 555〜581 |
| `master_highs` (sound.rs:5267) | 14 ジャンル × seed 1〜3 の曲全体 = 42 曲 | 883〜1131 | 282〜339 |
| `*_loudness` 9 本 (sound.rs:1310・1565・2148・2345・2548・2737・2888・3017・3121) | techno 8・hardstyle 12・ほか 7 ジャンル 10 曲 = 90 曲 | 計 1915 (1 本 122〜256) | 1 本 35〜88 |
| `lead_stands_out` (sound.rs:5560) | 14 ジャンル × 2 曲を最初のドロップの終わりまで、トラックごとに解析 | 341 | 105 |
| `break_build_kick_fade` (sound.rs:3702) | 作曲 14 × 25 曲 + ダンス系 12 ジャンル × (曲全体 1 + キックだけ 1) | 336 | 126 |
| `stereo_width_and_mono` (crates/compose/src/compose/tests/stereo.rs:117) | 14 ジャンル × seed 2 の曲全体 = 14 曲 | 289 | 111 |
| `bell_highs` (sound.rs:5140) | 6 曲の全体 (トラック 1 本の寄与を解析) | 160 | 57 |
| `gap_keeps_tail_and_fills` (crates/compose/src/compose/tests/structure.rs:914) | 14 × 2 曲の抜粋を 3 通り = 84 回。**並列にしていない** | 100 | 101 |
| 上の 16 本の計 | | 約 5900 | |
| 残りの 112 本 (`--skip` で上を除き、jobs 5・threads 4 でまとめて) | 作曲だけ、または数小節のソロ | 638 | **129** |

残りのうち目立つもの (1 本ずつ、CPU 秒): `drum_var_combos` 46、`euro_sabi_vs_riff` 28、`lead_alt_switch` 13 (直列)、
`upper_shapes_sane` 11、`mood_levels_keep_limits` 10、`setup_percussion_and_bass` 8、`sound_chains` 4、`new_sounds_sane` 3、
`kick_punch` 2、`rev_crash_lengths` 1.6、`instrument_presets_sane` 1.2、`euro_lead_attack` 0.9、`build_roll_after_away_return` 0.8
(全ジャンル 300 曲を回すが計画だけで決まる所が多い)。**作曲は 1 曲数 ms で、作曲の重複はほぼ時間に効かない。**

合計は約 6500 CPU 秒で、全テストの compose の 1103 秒から割ると平均 5.9 コアが埋まっている (`IBGM_TEST_JOBS=5` の枠 5 + 枠を取らずに
直列で動くテスト)。描画の重いテストは枠 (`crates/core/src/test_jobs.rs`) を取り合うので、**compose の実時間は描画の CPU 時間の合計で
ほぼ決まる** (推測。終わり際は 2.4 節)。

### 2.3 描画 1 曲の費用

`stereo_width_and_mono` の 14 曲で 289 CPU 秒 = 1 曲 20.7 秒、`master_highs` で 21〜27 秒、`chain_types_sane` で 22 秒、`peaktime_loudness` で 15 秒。
テストの描画は `crate::render` (1 スレッド、crates/core/src/render.rs:671)。

### 2.4 終わり際

libtest は名前の順にテストを始めるので、`stereo::*`・`structure::*`・`title::*` は後半に始まる。どちらのログでも最後に終わったのは
`stereo_width_and_mono` (127 番目) と `gap_keeps_tail_and_fills` (128 番目、直列で約 100 秒)。最後の 1〜2 分は空いているコアがある
(推測。1 本ずつの終わりの時刻はログに無い)。

## 3. 重複 (確かめた事実と、その扱いの案)

### 3.1 同じ曲を何度も描画している

曲全体を描画するテストの (ジャンル, seed):

| テスト | ジャンル | seed | 見る値 |
|---|---|---|---|
| `*_loudness` 9 本 | techno・deephouse・dubstep・synthwave・nudisco・psytrance・proghouse・hardstyle・jcore | `SEEDS` (1, 2, 3, 42, 20261210) + 3〜7 曲 | RMS・peak・(一部) モノラル化・NaN・ばらつき |
| `master_highs` | 14 | 1, 2, 3 | 4〜22 kHz と 22 kHz より上の割合 |
| `stereo_width_and_mono` | 14 | 2 | S/M・モノラル化・低域の相関・L/R の差 |
| `chain_types_sane` の「元」 | 13 (chiptune 以外) | 1 | RMS (型を当てた版との差の基準) |
| `break_build_kick_fade` の全体 | ダンス系 12 | フェードのある最初の seed (`SEEDS` の順) | RMS・peak・NaN |
| `bell_highs` | house 1・103、EDM 1、trance 2・42、eurobeat 2 | 左のとおり | 1 トラックの高域 |

例: techno の seed 1 は `peaktime_loudness`・`master_highs`・`chain_types_sane` (元) で 3 回、seed 2 は `peaktime_loudness`・`master_highs`・
`stereo_width_and_mono` で 3 回描画している。14 ジャンルで数えると、`master_highs` の 42 曲のうち 27 曲は音量のテストでも描画しており、
`stereo_width_and_mono` の 14 曲は全部 `master_highs` でも描画している。

テスト間で描画の結果を使い回す仕組みは今は無い (`OnceLock` などの共有のキャッシュは tests/ に無い。`IBGM_TEST_JOBS` は同時実行数の上限だけ)。

**案 (結果を使い回せる)**: 曲全体の指標 (RMS・peak・NaN・`measure` の帯域とモノラル化・`master_bands`・`stereo_of`) を 1 回の描画でまとめて取る。
やり方は 2 通り:

- (a) 1 本のテストにまとめる (例: `song_levels`。音量の 9 本・`master_highs`・`stereo_width_and_mono` の検査を 1 か所に)。失敗の文言にジャンル・
  seed・指標を出せば、どこが落ちたかは分かる。いちばん単純。
- (b) プロセス内のキャッシュ (`(Genre, seed)` → 指標の小さな構造体。PCM は持たない。1 曲 4 分の PCM は約 90 MB なので PCM を持つと
  40 曲で数 GB になる)。テストは分かれたまま。最初に頼んだテストが描画し、他は待つ。**待つ側は `test_jobs` の枠を取る前に待つ**こと
  (枠を持ったまま待つと、枠を無駄に塞ぐ)。`--exact` で 1 本だけ流すときは今と同じ時間。

どちらでも描画は、音量のテストの曲 (90 曲) + `master_highs` のうち音量のテストの無い 5 ジャンル × 3 曲 (15 曲) = 105 曲になる
(今は 90 + 42 + 14 + 13 + 12 = 171 曲)。`chain_types_sane` の「元」も同じキャッシュから取れる (4 章の案で抜粋にするなら別)。
`break_build_kick_fade` の全体の描画は、その RMS・peak の検査をまとめた方へ移せば要らなくなる (キックだけの描画は残す)。

### 3.2 同じ性質を別のテストでも見ている

| 性質 | 見ているテスト | 備考 |
|---|---|---|
| 曲全体の RMS -17〜-14 dBFS・peak | `*_loudness` 9 本 (各 8〜12 曲)、`break_build_kick_fade` (各ジャンル 1 曲、sound.rs:3819) | house・trance・EDM は `break_build_kick_fade` の 1 曲が**唯一の**回帰の検査。eurobeat・chiptune は回帰テストが無い (`euro_loudness`・`roll_loudness`・`render_all` は `#[ignore]` のレポート) |
| モノラル化 -1.5 dB 以内 | `stereo_width_and_mono` (全ジャンル seed 2)、psytrance・proghouse・hardstyle・jcore の `*_loudness`、`chain_types_sane` | |
| ユーロビートの riff のアタック | `euro_lead_attack` (sound.rs:4751、seed 1〜12、riff の頭 − 胴 ≥ 3.5・立ち上がり ≤ 2 ms・RMS ≥ -26.5)、`euro_sabi_vs_riff` (sound.rs:4771、seed 1〜40、同じ `attack_of(track_riff(&s, "riff", true))` を計算して lead との比較に使う) | 前者の seed は後者の部分集合。後者に riff の 3 条件を足せば前者は要らない (時間は 1 秒未満なので整理のため) |
| プリセット 12 種の音量 | `new_sounds_sane` (sound.rs:161〜173、±6 dB・peak・NaN) と `new_presets_level_matched` (sound.rs:323、同じフレーズで倍率込み ±1.5 dB) | 前者の 12 行は後者の方が厳しい (後者は NaN・peak を見ないので、前者から消すなら後者に足す)。数秒 |
| 同じ seed で同じ譜面 | `generate_roundtrip_and_structure` (structure.rs:9、14 × 5 曲を 2 回作曲)、`timbre_varies_per_seed` (sound.rs:5322)、`reroll_is_deterministic`、統括の `verify_genre.sh` の同じ seed の 2 回の比較 | どれも軽い。CLI を通すかだけの違い |

### 3.3 テストのコメントが古い (時間には効かない)

`chain_types_sane` は「9 ジャンル」(sound.rs:411、実際は 13)、`master_highs` は「8 ジャンル × 3 曲」(sound.rs:5263、実際は 14)、
`lead_stands_out` は「5 ジャンル × 2 曲」(sound.rs:5554、実際は 14)。docs/metrics.md の `master_highs` の行も「8 ジャンル」。
ジャンルを足すたびに `GENRES` を回すテストの費用が自動で増えてきた (14 ジャンルで、曲全体の描画は 1 ジャンルあたり約 12 曲)。

## 4. 提案の表 (効果の大きい順)

見込みの短縮は CPU 秒と、それを compose の平均 5.9 コアで割った実時間 (推測)。確信は 高 / 中 / 低。

### 4.1 統合できる / 結果を使い回せる

| 案 | 見込みの短縮 | 失う検出力 | 根拠 | 確信 |
|---|---|---|---|---|
| A. 曲全体の指標を 1 回の描画で取る (3.1 の (a) か (b))。`master_highs`・`stereo_width_and_mono`・`break_build_kick_fade` の全体の描画を、音量のテストの描画と共有 | 約 1100 CPU 秒 (描画 66 曲 × 約 18 秒)、実時間 約 3 分。`chain_types_sane` を全曲のまま残すなら「元」の 13 曲も共有して さらに約 270 CPU 秒 | なし (同じ曲・同じ検査)。逆に house・trance・EDM・eurobeat・chiptune の RMS が 3 曲ずつ見られるようになる | 3.1 の表。sound.rs:5279・stereo.rs:124・sound.rs:3786 と各 `*_loudness` の `crate::render(&generate(...))` | 短縮は高、作りの手間は中 |
| B. `euro_lead_attack` を `euro_sabi_vs_riff` に入れる | 1 秒未満 | なし (riff の 3 条件を後者に移す) | 3.2 | 高 |
| C. `new_sounds_sane` の 12 種を `new_presets_level_matched` に任せる | 数秒 | なし (NaN・peak を後者に足す場合) | 3.2 | 高 |

### 4.2 対象を減らせる

| 案 | 見込みの短縮 | 失う検出力 | 根拠 | 確信 |
|---|---|---|---|---|
| D. `chain_types_sane` のジャンルを 13 → 4 前後に (7 章の値で余裕の小さいジャンル: psytrance・trance・eurobeat・deephouse) | 約 1200 CPU 秒 (78 → 24 曲)、実時間 約 3.5 分 | 型と、外したジャンル固有の上物 (プリセット・チェーン) の組み合わせの事故 (Crush の歪みで peak が 1 を超えるなど)。`force` は全部の上物に同じ型を当てる強めの検査で、型そのものの事故 (NaN・大きな音量差) はどのジャンルでも出る | sound.rs:414〜461、`chains::force` (crates/compose-std/src/compose/sound/chains.rs:324)。型は 5 組 (`KINDS`) で、ジャンルに依らない | 中 (7 章の値。13 ジャンルの差は型ごとに同じ向きで、外れそうなのは決まったジャンル) |
| E. `chain_types_sane` を最初のドロップの終わりまでの抜粋にする (`lead_stands_out` と同じ切り方。RMS の比較は元の曲の同じ区間と) | D と別に 約 50〜60% (13 ジャンルのままなら 約 900 CPU 秒、D と合わせて 約 1500 CPU 秒) | ドロップより後 (転調・最後のドロップ・アウトロ) でだけ起きる事故 | `lead_stands_out` は 28 曲の抜粋 + トラックごとの解析で 341 CPU 秒 (1 曲あたり全体の描画の約半分) | 中 (推測。抜粋の長さは曲次第) |
| F. `gap_keeps_tail_and_fills` を `test_jobs::spawn` で曲ごとに並列に | CPU は同じ。終わり際の 1〜1.5 分 (いつも最後に終わる) | なし | structure.rs:914 (2 重の for で直列)、2.4 節 | 中 (効くのは終わり際だけ) |

### 4.3 seed を減らせる (勧めない・保留)

| 案 | 見込みの短縮 | 失う検出力 | 根拠 | 確信 |
|---|---|---|---|---|
| G. `*_loudness` を `SEEDS` の 5 曲だけに | 約 950 CPU 秒 | **大きい**。ばらつき (最大 − 最小) の検査が、5 曲だと今の 10 曲の半分前後しか見えない (5 章) | 5 章の表 | 高 (勧めない) |
| H. `master_highs` を seed 1 曲だけに | 約 600〜750 CPU 秒 (A をしないとき) | 中。ジャンル内で 4〜22 kHz が最大 2.4 dB 違い、最も低い seed がジャンルで違う (techno・deephouse は seed 2、trance・proghouse は seed 3) | 5 章 | 高 (勧めない。A で共有すれば費用はほぼ消える) |
| I. `lead_stands_out` を 1 ジャンル 1 曲に | 約 170 CPU 秒 | 不明 (失敗した行しか出さないので余裕を測っていない) | sound.rs:5560 | 低 (保留) |

### 4.4 削除してよい (時間には効かない)

| 案 | 見込みの短縮 | 失う検出力 | 根拠 | 確信 |
|---|---|---|---|---|
| J. `#[ignore]` の `roll_loudness` (crates/compose/src/compose/tests/reports/sound.rs:1664) | 0 (ビルドがわずか) | なし。docs のどこからも参照されず、docs/metrics.md 7 章の表にも無い。A をすれば house・deephouse・trance・EDM の RMS は回帰テストで見られる | `grep` で docs・README の参照 0 件 | 中 |
| K. `chain_types_sane` の peak ≤ 1.0 (sound.rs:454) | 0 | なし。全 78 行が 0.891 (リミッタの天井) で常に真 | 7.1 | 高 |
| L. 参照が docs/metrics.md の表だけのレポート (`euro_report`・`title_report`・`clash_debug`、core の `fx_load`・`hit_timing_report`) | 0 | 調べ物の道具としての価値 (使った記録が無いだけ) | 同上 (参照 1 件) | 低 (残してよい) |

### 4.5 そのまま

| 対象 | 理由 |
|---|---|
| WASM とネイティブの比較 (`wasm_builtin_manifest_matches_native`・`wasm_synth_close_to_native`・`wasm_eq_close_to_native`、crates/core/src/wasm.rs:627・751・841) | 本体はネイティブの経路を消したが、組み込みの WASM の中身は `ibgm-fx`・`ibgm-synth` のソースそのもの。作り直し忘れや wasm32 での数学関数のずれを見る意味が今もある。core 全体で 4 秒 |
| 作曲だけのテスト (structure・melody・harmony・mood・title・reroll・expression) | 計 640 CPU 秒・単独 129 秒。300 曲を回すものも 1 秒前後 |
| `bell_highs` (160 CPU 秒) | 曲・トラックを選んだ 6 曲で、他と重ならない |
| player (20 秒)・core (4 秒)・アプリ (0.6 秒)・doc テスト (1.9 秒) | 効果が小さい |
| `drum_var_combos` (46 CPU 秒) | 3^5 の組を全部見るのが目的 |

## 5. seed を減らした場合の根拠 (計測した値)

### 5.1 音量のテスト (RMS dBFS、`--nocapture` の出力)

| ジャンル | `SEEDS` の 5 曲 | 追加の seed | 5 曲のばらつき | 10 曲のばらつき | 上限 |
|---|---|---|---:|---:|---:|
| deephouse | -15.7 -15.3 -15.6 -15.6 -15.3 | 4・6・10・12・17: -15.3 -15.4 -15.6 -15.4 -15.2 | 0.4 | 0.5 | 1.5 |
| dubstep | -14.8 -15.1 -15.5 -15.4 -15.4 | -14.9 -15.4 -14.9 **-16.2** -14.8 | 0.7 | 1.4 | 1.5 |
| synthwave | -16.2 -16.2 -15.8 -16.1 -16.2 | -15.5 -16.0 -15.8 -16.3 -15.8 | 0.4 | 0.8 | 1.5 |
| nudisco | -16.1 -15.7 -15.8 -16.0 -16.0 | -16.1 -16.0 -15.5 -16.3 **-16.7** | 0.4 | 1.2 | 1.5 |
| psytrance | -15.5 -15.7 -15.5 -16.0 -15.8 | 4〜8: -16.1 -16.1 -15.3 -15.7 -15.0 | 0.5 | 1.1 | 1.5 |
| proghouse | -15.64 -15.18 -15.19 -15.99 -15.78 | 4〜8: -16.05 -15.81 **-14.37** -15.29 -14.96 | 0.81 | 1.68 | 2.0 |
| jcore | -15.40 **-14.36** -15.39 -15.61 **-16.12** | 4〜8: -14.88 -15.06 -14.57 -15.58 -14.63 | 1.76 | 1.76 | 2.0 |

(techno・hardstyle は最初の計測で出力を残していない。docs/metrics.md には hardstyle 12 曲で -16.1〜-14.9。)

- RMS の範囲 (-17〜-14) の余裕は最小 0.36 dB (jcore seed 2) で、どの seed でも見える。範囲の検査だけなら 5 曲でもほぼ同じ。
- ばらつきの検査は、追加の seed が最大・最小を作っている (dubstep 12、nudisco 17、proghouse 6)。5 曲にすると、今の 10 曲で上限の 8〜9 割の
  ばらつき (dubstep 1.4 / 1.5、proghouse 1.68 / 2.0) が 0.7〜0.8 にしか見えない。**seed を減らすとこの検査の意味が薄れる**。
- 追加の seed は「以前に外れた seed」(techno の 14・40) や「ベースの種類を混ぜる」(deephouse) の理由で選ばれている (各テストのコメント)。
- どうしても削るなら、今の最大・最小を作る seed を残して中間を抜く (各 5〜6 曲) 手はあるが、今の値に合わせた選び方なので、
  音作りを変えたあとの検出力は分からない (勧めない)。

### 5.2 `master_highs` (4〜22 kHz の割合 dB、下限 -15.9)

| ジャンル | seed 1 / 2 / 3 | 最小の seed |
|---|---|---|
| techno | -14.8 / -15.4 / -15.2 | 2 (余裕 0.5) |
| deephouse | -13.6 / -15.3 / -14.4 | 2 (余裕 0.6) |
| hardstyle | -14.8 / -14.6 / -14.9 | 3 |
| nudisco | -13.9 / -14.9 / -14.4 | 2 |
| proghouse | -13.3 / -14.5 / -14.8 | 3 |
| trance | -12.3 / -13.2 / -14.7 | 3 |
| house | -12.7 / -13.0 / -14.1 | 3 |
| dubstep | -14.5 / -14.6 / -13.8 | 2 |
| psytrance | -14.1 / -14.1 / -14.2 | 3 |
| eurobeat | -14.0 / -13.5 / -14.3 | 3 |
| EDM | -9.7 / -11.9 / -11.6 | 2 |
| jcore | -11.4 / -13.3 / -11.8 | 2 |
| synthwave | -11.3 / -12.7 / -11.5 | 2 |
| chiptune | -10.9 / -12.4 / -10.9 | 2 |

22 kHz より上は全曲 -26.9〜-36.0 dB (上限 -25)。ジャンル内の差は最大 2.4 dB (trance) で、seed 1 だけにすると下限に近い曲 (techno・deephouse の
seed 2) を見なくなる。A で音量のテストと描画を共有すれば `master_highs` の費用は 5 ジャンル × 3 曲分だけになるので、seed は減らさなくてよい。

## 6. 見積り (推測)

| 組み合わせ | 減る CPU 秒 | compose の実時間 (今 1103 秒) |
|---|---:|---:|
| A だけ | 約 1100〜1370 | 約 880〜920 秒 |
| A + D | 約 2300 | 約 720 秒 |
| A + D + E | 約 2600 | 約 660 秒 |
| 上に F (終わり際) | — | さらに 0〜1 分 |

前提: compose の実時間 ≈ 描画の CPU 時間の合計 ÷ 平均 5.9 コア。A + D + E で全テストは約 20 分 → 約 13 分 (ビルドの時間は別)。
負荷の揺れで CPU 時間の計測は ±3 割ずれるので、実際に入れたら同じ条件の全テストで測り直すこと。

## 7. 追加の計測と未確認のもの

未確認:

- `lead_stands_out` の余裕 (失敗した行しか出さない)。
- `peaktime_loudness`・`euphoric_loudness` の曲ごとの値 (最初の計測で出力を残していない)。
- `scripts/baseline.sh compare` の所要時間 (統括のスクリプトの中で回っていて、ログに時間が無い)。

### 7.1 `chain_types_sane` の値 (`--nocapture`、13 ジャンル × 型 5 通り = 65 行。確かめた事実)

| 見る値 | 上限 | 実測 | 余裕の小さいジャンル |
|---|---|---|---|
| 型を当てた曲の RMS − 元の曲の RMS | ±1.0 dB | -0.50〜+0.44 dB | psytrance (型 0〜2 で -0.36〜-0.50)、proghouse (-0.48)、trance (型 4 で +0.44)、eurobeat (+0.42) |
| モノラル化 | -1.5 dB 以上 | -1.07〜-0.32 dB | deephouse -1.07、EDM -1.02 |
| peak | 1.0 以下 | **全 78 行で 0.891** (マスターのリミッタの天井 -1 dBFS) | — |

- peak ≤ 1.0 の検査は、マスターのリミッタがある限り常に真になる (`*_loudness` の「peak が天井に届く」と同じく、リミッタの有無を見ているだけ)。
  消しても検出力は変わらない (時間にも効かない)。
- RMS の差の向きは型ごとにほぼ揃い (型 0〜2 は下げる側、型 3・4 は上げる側)、大きく動くのはいつも同じジャンル。D でジャンルを絞るなら
  余裕の小さい psytrance・trance・eurobeat・deephouse (EDM・proghouse を足して 6 でも 78 → 36 曲) を残せば、今の値では落ちる行は同じ所に出る。
  ただし音作りを変えたジャンルを外していると、そのジャンルの事故は見えない (`*_loudness`・`master_highs`・`stereo_width_and_mono` の
  モノラル化と RMS の範囲の検査は残るので、型の事故のうち「範囲を外れるほど」のものはそちらで見える)。

## 8. 手順の重複 (統括のマージ前の検証と、テスト・scripts の関係)

統括の `verify.sh` (scratchpad、リポジトリ外) の順: リリースのビルド → `scripts/baseline.sh compare` (304 ファイル) → 150 曲の並び
(`endless_seq` の例を一時的に `crates/compose/examples/` に写して実行) → 明るさ × ジャンル 264 曲の譜面 → 全テスト → clippy → fmt。

| 手順 | 確かめること | テストとの重なり | 案 |
|---|---|---|---|
| `baseline.sh compare` | 譜面・ログ・PCM・mix が**前の版と同じ** | 無い (テストは性質を見るだけで、前の版との一致は見ない)。描画は `examples/`・`tests/fixtures/` の譜面と mix だけで、テストの描画とも重ならない | そのまま |
| 150 曲の並び | 連続再生のジャンル・曲名・選び直しの回数・譜面のハッシュが前の版と同じ | 無い (`mood_changes_in_endless_chain`・`genre_cap_in_recent_songs`・`reroll_*` は性質) | 出力を変える変更では毎回「違う」になるだけなので、出力不変の変更 (リファクタ・WASM 化の段など) のときだけ流す。例のソースはリポジトリ外にあるので、使い続けるなら `baseline.sh` の仕事に入れる |
| 264 曲の譜面 | 明るさ 1〜5・auto × 11 ジャンル × seed 21〜24 の譜面が前の版と同じ | 無い。`baseline.sh` の `dark_*`・`bright_*` (明るさ 1・5、seed 7、全ジャンル) と一部重なる | 150 曲と同じ (出力不変のときだけ)。`baseline.sh` に入れるなら、ジャンルはバイナリから取る (今の手書きの 11 ジャンルは proghouse・hardstyle・jcore が抜けている) |
| 全テスト | 性質 | — | 4 章 |
| clippy・fmt | — | 無い | そのまま |

`verify_genre.sh` (ジャンル追加の検証) の 5 曲の RMS の計測と `*_loudness` は別の seed (21〜24 と例の seed) なので、重複ではなく補い合っている。
同じ seed で同じ譜面になるかの CLI での確認は、`generate_roundtrip_and_structure` が全ジャンルで見ている (CLI を通すかだけの違い)。

docs の手順 (README「開発 (テスト)」、docs/crate_split.md 6.5) は「触った領域のクレートだけ」と「マージ前に全体 1 回」で、重複は無い。
README にテストの件数は書いていない (書かない)。

## 9. 計測に使ったもの

- テストの実行ファイル: `cargo test --release -p ibgm-compose --no-run` (このワークツリー、19a984d)。
- 1 本ずつ: `cd crates/compose && /usr/bin/time -l env IBGM_TEST_JOBS=4 <bin> --exact --test-threads=1 --nocapture <名前>`。
- 残りまとめて: `IBGM_TEST_JOBS=5 <bin> --test-threads=4 --skip <重い 16 本>` (112 本、129 秒・638 CPU 秒)。
- doc テスト: `cargo test --release --doc` をビルド済みの状態で (1.9 秒)。
- 同じ機械で別の作業が動いていた (load average 6〜22)。

## 10. 入れたもの・入れなかったもの・前後の実測 (2026-12-14)

### 10.1 入れたもの

- **A (描画の共有)**: `common.rs` の `song(g, seed)` / `songs(jobs)`。`(ジャンル, seed)` ごとに `OnceLock` を 1 つ持ち、最初に頼んだテストが
  `test_jobs::with_slot` の中で曲全体を描画して、小さな指標 (`Song`: RMS・peak・NaN の数・`measure` と同じモノラル化・seed 1〜3 は
  `master_bands`・seed 2 は `stereo_of`) だけを残す。**PCM は持ち続けない** (描画した枠の中で捨てる)。同じ曲を描画中なら待つ (待つ側は枠を取らない)。
  使うのは `*_loudness` 9 本・`master_highs`・`stereo_width_and_mono`・`break_build_kick_fade` の曲全体 (キックだけの描画は今までどおり)。
  どのテストも曲・検査・基準は同じ。1 本だけフィルタで流すと、その分だけ描画する (今までと同じ)。
- 穴埋め: `master_highs` の 42 曲で RMS -17〜-14 dBFS (`*_loudness`・`break_build_kick_fade` と同じ基準)・NaN 無しも見る (追加の描画なし)。
  ハウス・トランス・EDM・ユーロビート・チップチューンも 3 曲ずつ見られるようになった。42 曲の RMS は -16.69 (House 2) 〜 -14.38 dBFS。
- **E**: `chain_types_sane` を最初のドロップ相当 (drop / sabi / theme A。`lead_stands_out` と同じ) の終わりまでの描画に (`Renderer` で
  その小節の頭のフレームまで描く = 曲全体の描画の先頭と同じ PCM)。RMS は元の曲の同じ区間と比べる。13 ジャンルのまま。
  値 (65 行) の前後: 型 − 元の RMS は 前 -0.60〜+0.45 dB → 後 -0.25 (DeepHouse 型 0)〜+0.30 dB (Eurobeat 型 4)、上限 ±1.0 に対する余裕は 0.40 → 0.70 dB。
  モノラル化は 前 -1.03〜-0.22 → 後 -0.91 (EDM)〜-0.16 dB、下限 -1.5 に対する余裕は 0.47 → 0.59 dB。どちらも抜粋の方が差が小さく出る
  (余裕が増える = 検査は少し甘くなる)。基準は変えていない。
- **F**: `gap_keeps_tail_and_fills` を曲ごとに `test_jobs::spawn` で並列に (曲の選び方・検査は同じ。出力の 28 行は前後で同じ)。
- **整理** (どれも今のコードで確かめてから):
  - `euro_lead_attack` を削除。`euro_sabi_vs_riff` が同じ `attack_of(track_riff(&s, "riff", true))` を計算していたので、riff の 3 条件
    (頭 − 胴 3.5 dB 以上・立ち上がり 2 ms 以内・RMS -26.5 dBFS 以上) と「seed 1〜12 で riff の音源 3 種以上」を移した。3 条件は
    **seed 1〜12 だけ** に掛ける (40 曲に広げると seed 25・31 の riff の RMS が -26.76 / -26.67 dBFS で落ちる。今まで見ていなかった曲なので基準は触らず報告だけ)。
  - `new_sounds_sane` の重なる 12 種 (候補が 1 つだった役割の追加) を削除し、`new_presets_level_matched` に `new_sounds_sane` の検査
    (NaN・-45 dB 以上・peak 0.88 以下・倍率なしで ±6 dB) を足した。後者の ±1.5 dB は倍率込みなので、倍率が大きいプリセット
    (`synth_saw_bass` 1.93 倍 = +5.7 dB、`deep_chord_stab` 1.88 倍) では倍率なしの ±6 dB を含まない。そのため検査ごと移した
    (`NEW_PRESETS` の 15 種すべてに掛かり、通る)。
  - `chain_types_sane` の peak ≤ 1.0 を削除。マスターのリミッタ (crates/core/src/fx.rs の `Limiter::process`) が出力を `ceiling` (≤ 1.0) で
    clamp するので常に真。
  - `#[ignore]` の `roll_loudness` を削除 (docs・README・コードからの参照はこの文書だけ)。
  - 古いコメント: `chain_types_sane` (9 ジャンル)・`master_highs` (8 ジャンル)・`lead_stands_out` (5 ジャンル)・`spice_songs` (5 ジャンル)・
    `mood_levels_keep_limits` (5 ジャンル)・`drum_grooves_keep_type` (8 ジャンル)・`scale_report` (5 ジャンル)、docs/metrics.md の表。
    tests/melody.rs の 3 か所 (6・7・8 ジャンル) は並行の作業が触っているファイルなので直していない。

### 10.2 入れなかったもの

D (ジャンルを絞る)・G / H (seed を減らす)・I は入れていない (ユーザーの選択)。

### 10.3 前後の実測

`/usr/bin/time -l env IBGM_TEST_JOBS=5 <compose のテストの実行ファイル> --test-threads=4 --nocapture` (crates/compose で。前は 024888a、後は
この変更。Apple M4。別の作業が同じ機械で動いていて load average 20〜40 と高く、実時間は 6 章の前提の 2 倍近い):

| | 実時間 | CPU (user) | 最大の常駐メモリ | テスト |
|---|---:|---:|---:|---|
| 前 | 2091 秒 | 7538 秒 | 2.11 GB | 128 本 (+ ignore 72) |
| 後 | 1338 秒 | 5128 秒 | 2.54 GB | 127 本 (+ ignore 71) |

- CPU 時間は 32% 減 (2410 秒)。6 章の見積り (A + E で 約 2000〜2300 秒) と同じくらい。
- 最大の常駐メモリが 0.4 GB 増えた。PCM は持ち続けないが、`stereo_of` (1 曲で一時に L/R の 2 段のローパスなど約 10 本 = 4 分の曲で 約 0.5 GB) と
  `master_bands` を、今は共有の描画の枠の中で計算するので、それらが同時に 5 枠で重なることがある (前は `stereo_width_and_mono` の 14 曲だけ)。
  見当は 5 枠 × (PCM 約 90 MB + `stereo_of` の作業 約 0.5 GB) ≈ 3 GB が上限。キャッシュそのもの (指標だけ、約 120 曲) は数十 KB。
- 同じ値が出ること: `master_highs` 42 行・`break_build_kick_fade` の曲 12 行・`gap_keeps_tail_and_fills` 28 行は全体の出力で前後一致。
  `psytrance_loudness`・`jcore_loudness` は 1 本ずつ流して 10 行 + ばらつきが前後一致。
- わざと壊して落ちること: `psytrance_loudness` の RMS 上限 -14 → -15.5、`break_build_kick_fade` の RMS 下限 -17 → -16、
  `stereo_width_and_mono` のモノラル化 -1.5 → -0.6 で 3 本とも落ちた (戻したことは `git diff` で確認)。
