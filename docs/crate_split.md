# クレート分割の案 (`crates/` 以下のワークスペース)

> ジャンルの名前の付け直し (2026-12-14): edm → `bigroom` (Big Room)、house → `pianohouse` (Piano House)、techno → `peaktime` (Peak Time Techno)、trance → `uplifting` (Uplifting Trance)、dubstep → `melodicdubstep` (Melodic Dubstep)、hardstyle → `euphoric` (Euphoric Hardstyle)。旧名の別名は無い。日付つきの調査・記録の本文は書いた時点の旧名のまま (テスト名・ファイル名・コマンド例は新しい名前に直した)。

**2026-12-11 に推奨案 A (4 クレート) で実施済み (6 章)**。1〜5 章は実施前の案で、`src/…` のパスと行数は分割前のもの。
2026-12-14 に `live` (`src/live.rs`・`src/bin/live.rs`) をルートから `crates/xtask` へ移した (`cargo live` はそのまま。docs/live.md)。以下の `live` の記述はその前のもの。
2026-12-14 に `crates/wasm-builtin` (組み込みの WASM の元。ネイティブではビルドしない) を lib 1 つから bin 21 個 (`src/bin/{名前}.rs`、1 プラグイン 1 ファイル) に変えた
(docs/plugins.md 4.1.34)。`ibgm-fx` のモジュールはそのために `pub`。
2026-12-14 にプラグインの元のソースを 1 プラグイン 1 クレートにして `plugins-src/` へ移し、`ibgm-fx`・`ibgm-synth`・`wasm-builtin` を消した (7 章、docs/plugins.md 4.1.35)。
計測日: 2026-12-11、Apple M4 (10 コア)、cargo 1.100.1。行数は 2026-12-11 の main (ff29f12) 時点。

## 1. 現状

### 1.1 モジュールの行数と役割

`#[cfg(test)]` の行数は、ファイル末尾の `mod tests` (と `compose/tests/` 全体) の行数。

| モジュール | 全体 | うちテスト | 役割 |
|---|---:|---:|---|
| `score` | 1974 | 426 | 譜面のデータ型と YAML の読み書き (serde, serde-saphyr) |
| `synth` | 3028 | 0 | 音源 (シンセ・ドラム)、そのパラメータの型 (`SynthParams`・`DrumParams`)、`Svf` などの DSP 部品 |
| `fx` | 1479 | 308 | エフェクト (`FxSpec` = 譜面の型、`Fx` = 処理) |
| `render` | 1492 | 435 | 譜面 → 48 kHz ステレオ PCM + DJ 用メタデータ。`Ctx`・`CTRL`・`FtzGuard` |
| `stretch` | 733 | 356 | 描画済み PCM の時間伸縮・立ち上がり検出 (依存なし) |
| `compose` (本体 + 下位 15 ファイル) | 17321 | 約 70 + 下記 | アルゴリズム作曲 (形式・和声・旋律・リズム・音色・題名・統計) |
| `compose/tests/` | 11889 | 11889 | 作曲の回帰テスト (`*.rs`) と `#[ignore]` の計測レポート (`reports/`) |
| `dj` | 4129 | 1908 | DJ ミキサー (2 デッキ、ビートマッチ、繋ぎ。cpal に依存しない) |
| `engine` | 1807 | 1052 | 再生エンジン (ワーカー・ミキサー・cpal 出力のスレッド、GUI 向け API) |
| `ui` | 2948 | 808 | GUI (AntiWebUI)。macOS は objc2 で窓の最小サイズ、rfd でファイル選択 |
| `resume` | 139 | 60 | 再開用の状態ファイル |
| `live` | 398 | 127 | `cargo live` の中身 (git fetch → ビルド → 再起動) |
| `lib.rs` | 77 | 2 | マクロ `params!`・`serialize_non_default!` (synth・fx が使う)、再エクスポート |
| `main.rs` | 783 | 0 | CLI (`render`・`play`・`mix`・`bench`・`generate`) と GUI の起動 |
| `bin/live.rs` | 14 | 0 | 監視コマンドの入口 |
| `test_jobs` | 68 | 68 | テストの中の重い並列処理の同時実行数のセマフォ (`#[cfg(test)]`) |
| 合計 | 48279 | 約 17500 | |

### 1.2 モジュール間の依存 (`use crate::…` を洗った結果)

テスト以外のコード (行 → 列に依存)。doc コメントのリンクだけのものは「doc」、テストの中だけのものは「test」。

| ↓ から \ へ → | score | synth | fx | render | stretch | compose | dj | engine | resume |
|---|---|---|---|---|---|---|---|---|---|
| score | | ● 型 | ● 型 | | | | | | |
| synth | ● | | | ● `Ctx`・`CTRL` | | | | | |
| fx | | ● `Svf`・`Lfo` | | ● `Ctx`・`CTRL` | | | | | |
| render | ● | ● | ● | | | | doc | | |
| stretch | | | | test | | test | test | | |
| compose | ● | ● | ● | ● (注 1) | | | doc | | |
| dj | ● | ● `Svf` | ● `Fx`・`Limiter`・`BandLimit` | ● `Ctx`・`render`・`FtzGuard` | ● | ● `Link`・`kick_beats`・`next_genre` | | | |
| engine | ● | | | ● | | ● `After`・`Link` | ● | | |
| ui | ● | | | ● | | ● | ● | ● | ● |
| resume | ● `Genre` | | | | | | | | |
| live | | | | | | | | | |
| main | ● | | | ● | | ● | ● | ● (+ `ui::run`) | |

- 注 1: `compose/genre/peaktime.rs` が作曲の途中でランブルの音量を合わせるために `crate::render(&x)` で描画する。作曲は描画より下には置けない。
- **循環: `score` ↔ `synth`・`fx` ↔ `render` が 1 つの強連結成分**。譜面の型 `Score` が音源・エフェクトのパラメータの型 (`SynthParams`・`DrumParams`・`FxSpec`) を持ち、音源・エフェクトは `render::Ctx` を、`render` は全部を使う。それ以外 (compose → 描画、dj → compose、engine → dj、ui → engine) は一方向で、循環は無い (doc リンクの render → dj、compose → dj を除く)。
- テストだけの依存: `stretch` のテストが `compose::generate`・`render`・`dj::pcm_stats` を、`compose/tests/sound.rs` が `render::render_stems` (`#[cfg(test)]`) と `fx::BandLimit` を使う。`test_jobs` は compose・dj・stretch のテストが使う。
- いまは同じクレートなので `pub(crate)` で済んでいるが、境界をまたぐもの: `fx::{Fx, BandLimit, Limiter, ScBuf}`、`synth::{Svf, rand}`、`render::{Ctx, CTRL}` (dj が使う)、`render::render_stems` (compose のテストが使う)。

### 1.3 外部クレート

| クレート | 使うモジュール | 推移的な依存の数 (`cargo tree`) |
|---|---|---:|
| serde | score・synth・fx・resume (+ lib.rs のマクロ) | — |
| serde-saphyr | score・synth・resume | 19 |
| cpal | engine | 15 |
| rtrb | engine | 1 |
| anti-webui (+ wgpu のフォーク、naga など) | ui | 139 |
| rfd | ui | 17 |
| objc2・objc2-app-kit・objc2-foundation (macOS のみ) | ui | (anti-webui と共有) |
| 合計 | | 164 |

作曲・描画のテストに要るのは serde と serde-saphyr (約 20 クレート) だけだが、いまは `cargo test` のたびに 164 クレート (wgpu を含む) とリンクする。

### 1.4 テストの置き場所と重さ

| 場所 | `#[test]` の数 (うち `#[ignore]`) | 重さの目安 |
|---|---:|---|
| `compose/tests/*.rs` (回帰) + `compose/harmony.rs` | 84 | 重い。`generate` 約 90 か所、`sound.rs` は描画 31 か所 |
| `compose/tests/reports/` (計測) | 52 (52) | `--ignored` で手で流す。docs/metrics.md の表 |
| `dj` | 41 (5) | 重い。曲を作って描画しミックスする |
| `render` | 15 (2) | 中。`examples/` と `tests/fixtures/` を描画 |
| `ui` | 12 | 軽い (headless の GUI) |
| `engine` | 10 | 中 (`tests/fixtures/mini_*.yaml` の描画、スレッドの待ち) |
| `score`・`fx`・`stretch`・`live`・`resume`・`test_jobs` | 26 (1) | `stretch` の 1 本 (全ジャンルを作曲・描画) 以外は軽い |

テストの時間の大半は作曲 (`compose/tests`) と DJ (`dj`) の 2 領域で、どちらも描画を呼ぶ。GUI・エンジン・譜面のテストは軽い。
(全テストは今回流していない。上は呼び出しの数からの見立て)

フィクスチャの参照: `render`・`dj`・`engine` のテストが `include_str!("../tests/fixtures/…")`・`include_str!("../examples/…")`・
`concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/…")` で、`compose/tests/reports/examples.rs` と `render` が `CARGO_MANIFEST_DIR` 起点で `examples/` を読む。

### 1.5 ビルドの設定

- `Cargo.toml` に `[profile]` は無い = release は既定の `opt-level = 3`・`lto = false` (クレート内だけの thin-local LTO)・`codegen-units = 16`・`incremental = false`。
- `[patch.crates-io]` で wgpu 一式をフォークに固定 (ワークスペースのルートにしか書けない)。
- `default-run = "infinity-bgm"`、`.cargo/config.toml` の `live = "run --release --bin live --"`。
- `cargo live` の監視は `cargo build --release --bin infinity-bgm` を呼び、`target/release/infinity-bgm(.exe)` を写し、`src/live.rs`・`src/bin/live.rs` の変更で警告を出す (パスを直書き)。

## 2. 分割案

### 2.1 推奨案 A: 4 クレート (core / compose / player / アプリ)

```
crates/core     ibgm-core     score, synth, fx, render, test_jobs, マクロ
                   ↑
crates/compose  ibgm-compose  compose (+ compose/tests)
                   ↑
crates/player   ibgm-player   stretch, dj, engine           (+ cpal, rtrb)
                   ↑
.  (ルート)     infinity-bgm  ui, resume, live, main, bin/live (+ anti-webui, rfd, objc2)
```

矢印は「上が下に依存」。player は core にも、アプリは 3 つ全部にも直接依存する。循環は無い。

| クレート | 含めるもの | 行数 (うちテスト) | 依存 | 公開する API の概略 |
|---|---|---:|---|---|
| `ibgm-core` | `score`・`synth`・`fx`・`render`・`test_jobs` (feature `test-util`)・マクロ 2 つ | 約 8100 (1240) | serde, serde-saphyr | `Score` と譜面の型、`render`・`Renderer`・`RenderMeta`・`SAMPLE_RATE`、DJ のミキサーが使う DSP 部品 (`Fx`・`Limiter`・`BandLimit`・`Svf`・`Ctx`・`FtzGuard`)。いまの `pub` はそのまま |
| `ibgm-compose` | `compose` 全体 (`compose/tests/` も) | 約 29200 (11900) | ibgm-core | `generate`・`endless`・`Options`・`After`・`Link`・`GENRES`・`next_genre`・`kick_beats`・`class_offset`・`parse_mood`・`MOODS` など (いまの `pub`) |
| `ibgm-player` | `stretch`・`dj`・`engine` | 約 6700 (3300) | ibgm-core, ibgm-compose, cpal, rtrb | `Dj`・`Song`・`TransitionKind`・`Engine`・`Config`・`Status` など |
| `infinity-bgm` (ルート) | `ui`・`resume`・`live`・`main.rs`・`bin/live.rs`、`lib.rs` は再エクスポートだけ | 約 4300 (1000) | 上の 3 つ, anti-webui, rfd, objc2 | なし (アプリ) |

決め方の理由:

- **score・synth・fx・render は 1 つにする**。1.2 の循環 (譜面の型がパラメータの型を持つ) を切るにはファイルの中身を分ける必要があり、`git mv` だけで済まない。さらに作曲が描画を呼ぶ (注 1) ので、score だけ切り出しても compose のビルドから描画は外れず、得るものが少ない。描画のホットパス (render → synth・fx) が同じクレートに残るので、最適化は今と変わらない。
- **stretch は player に置く**。使うのは dj だけで、テストが compose・dj を使う (core に置くと開発用の依存が逆向きになる)。
- **dj と engine は分けない**。dj を変えると engine も必ずビルドし直すので分ける利点が小さく、dj のテストに cpal (15 クレート、軽い) が付くだけ。
- **アプリはルートのパッケージのまま** (`src/` に残るのは ui・resume・live・main・bin)。`cargo run --release`・`--bin infinity-bgm`・`target/release/infinity-bgm`・`cargo live` の監視が見る `src/live.rs` のパスが全部そのまま使える。

#### 既存のパス (`crate::…`) を書き換えないための工夫

各クレートのルートで別クレートを同じ名前で `use` すると、中のコードの `crate::score::…`・`crate::render(…)` はそのまま通る (移すファイルの中身を変えずに済み、git の履歴と並行作業のマージが楽):

```rust
// crates/compose/src/lib.rs
use ibgm_core::{fx, render, score, synth}; // crate::score::… と crate::render(…) (関数も同名で入る) が通る
#[cfg(test)]
use ibgm_core::test_jobs;
mod compose;          // 中身は今の src/compose.rs と src/compose/ をそのまま
pub use compose::*;

// crates/player/src/lib.rs
use ibgm_compose as compose;
use ibgm_core::{fx, render, score, synth};
pub mod dj;
pub mod engine;
pub mod stretch;

// src/lib.rs (アプリ)。main.rs・ui.rs の infinity_bgm::… / crate::… もそのまま通る
pub use ibgm_compose as compose;
pub use ibgm_core::{RenderMeta, Rendered, Renderer, SAMPLE_RATE, Score, fx, render, score, synth};
pub use ibgm_player::{dj, engine, stretch};
pub mod live;
pub mod resume;
pub mod ui;
```

中身に要る変更は、1.2 の境界をまたぐ `pub(crate)` → `pub` (10 か所前後、フィールド・メソッドを含めると 20 か所程度。`#[doc(hidden)]` を付けて内部用と分かるようにする)、
`render_stems` の `#[cfg(test)]` → `#[cfg(any(test, feature = "test-util"))]`、フィクスチャのパス、doc リンク 2 つ (render → dj、compose → dj。壊れても警告だけ) だけ。

### 2.2 Cargo.toml (案 A)

```toml
# ルート
[package]
name = "infinity-bgm"
version = "0.1.0"
edition = "2024"
default-run = "infinity-bgm"

[workspace]
members = ["crates/*"]
# ルートで cargo build / cargo test したときに全クレートを対象にする (無いとルートのアプリだけになる)
default-members = [".", "crates/*"]

[workspace.dependencies]
ibgm-core = { path = "crates/core" }
ibgm-compose = { path = "crates/compose" }
ibgm-player = { path = "crates/player" }
serde = { version = "1.0.230", features = ["derive"] }
serde-saphyr = "3.0.0"

[dependencies]
ibgm-core.workspace = true
ibgm-compose.workspace = true
ibgm-player.workspace = true
anti-webui = { git = "…", rev = "92f70e2", … }   # 今のまま
rfd = "0.18.0"
serde.workspace = true                           # resume が使う
serde-saphyr.workspace = true

[target.'cfg(target_os = "macos")'.dependencies]   # 今のまま (objc2 一式)
[patch.crates-io]                                   # 今のまま (ルートにしか書けない)

# crates/compose/Cargo.toml
[dependencies]
ibgm-core.workspace = true
[dev-dependencies]
ibgm-core = { workspace = true, features = ["test-util"] }   # test_jobs と render_stems
```

core は `[features] test-util = []`、player は `ibgm-core`・`ibgm-compose`・`cpal`・`rtrb` (dev では core の `test-util`)。
edition 2024 は resolver 3 なので、dev-dependencies の feature はリリースのビルドに混ざらない。

既存のコマンド (スクラッチのワークスペースで `cargo run`・`cargo run --bin live`・`cargo build --bin <アプリ>`・`cargo test` を確認済み):

| コマンド | 分割後 |
|---|---|
| `cargo run --release` | 変わらない (bin があるのはルートだけ、`default-run` も効く) |
| `cargo build --release` | 全クレート (default-members) |
| `cargo live` (`run --release --bin live --`) | 変わらない。`.cargo/config.toml` もそのまま |
| `cargo live` の監視側 (`cargo build --release --bin infinity-bgm`、`target/release/infinity-bgm`) | 変わらない (target はワークスペースのルート)。移行中に古い監視が動いていても新しい配置をビルドできる |
| `cargo test --release` | 全クレートのテスト (クレートごとにテストの実行ファイルが分かれ、順に走る) |
| `cargo test --release -- --ignored mood_report --nocapture` | 変わらない (名前の絞り込みは全実行ファイルに効く)。速くしたければ `-p ibgm-compose` |
| `cargo test --release -p ibgm-compose` / `-p ibgm-player` / `-p infinity-bgm` | 新しく使える (領域ごと) |
| `rust-toolchain.toml`・`rustfmt.toml`・`Cargo.lock` | ルートに 1 つのまま、全クレートに効く |
| `IBGM_TEST_JOBS` | 変わらない (セマフォはテストの実行ファイルごと = クレートごと。実行ファイルは順に走るので同時に 2 つにはならない) |

### 2.3 テストとフィクスチャ

- `examples/`・`tests/fixtures/` は**ルートに残す** (README・docs・CLI の例がこのパスを使っている)。各クレートのテストは
  `include_str!("../../../tests/fixtures/…")` (core の `src/render.rs` から) か `concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/…")` で読む。
  ここだけは移したファイルの中身を変える (render 3 か所、dj 2、engine 4、compose/tests/reports/examples 1)。
- テストはモジュールと一緒に移る (`compose/tests/` は ibgm-compose に、dj・engine・stretch のテストは ibgm-player に)。
- `test_jobs` は `#[cfg(test)]` のままでは他のクレートから使えないので、core の `#[doc(hidden)] pub mod test_jobs` を feature `test-util` の時だけ入れる
  (core 自身のテスト `with_slot_caps_concurrency` は `cfg(test)` でも入れる)。`render_stems` も同じ feature。テスト用の小さなクレートを別に作るより少ない。
- `stretch` のテストが使う `compose::generate`・`dj::pcm_stats` は同じ player の中・上流なのでそのまま。

### 2.4 代案 B: 2 クレート (GUI だけ外す)

```
crates/core  ibgm-core     score, synth, fx, render, stretch, compose, dj, engine, test_jobs (+ cpal, rtrb)
                ↑
.            infinity-bgm  ui, resume, live, main, bin/live (+ anti-webui, rfd, objc2)
```

- 変更が最も少ない (`pub(crate)` の変更は `render_stems` 以外ほぼ無く、`crate::` パスはルートの `use` も要らない。フィクスチャのパスとアプリの `lib.rs` だけ)。
- GUI の依存 (wgpu 等 139 クレート) は作曲・描画・DJ のテストから外れ、ui を変えたときのビルドは案 A と同じく速くなる。
- 作曲を変えると dj・engine も含めた約 2.7 万行を作り直すので、作曲の 1 行の変更のビルドは今とほぼ同じ (3 章)。`cargo test -p` で作曲だけ・DJ だけを流すこともできない (名前の絞り込みは今と同じく使える)。
- A を後からやるときの 1 段目にもなる (4 章の段 1〜2 と同じ形)。

検討して採らなかった案 C (score を独立させ、synth・fx・render を「描画」、stretch・dj・engine を「再生」に分ける 6 クレート): score を独立させるには
`SynthParams`・`DrumParams`・`FxSpec` などの型を synth.rs・fx.rs から score 側へ切り出す必要があり、ファイルの中身が大きく動く (履歴が追いにくい・並行作業と衝突する)。
作曲が描画に依存する (注 1) ので、作曲から描画を外せる利点も無い。

## 3. 得るもの・失うもの

### 3.1 計測 (このワークツリー、`cargo build --release` 済みの状態から)

| 計測 | 実時間 | CPU (user) | 負荷 (`uptime` の 1 分平均、前 → 後) |
|---|---:|---:|---:|
| 何も無い状態からの `cargo build --release` (依存 164 クレート込み) | 91.5 s | 490 s | 10.0 → 22.9 |
| その後の `cargo test --release --no-run` (lib・main・live のテスト用ビルド) | 28.3 s | 113 s | 22.9 → 23.2 |
| `src/compose/melody.rs` に 1 行足して `cargo build --release` | **21.1 s** (うち lib 18.6 s、bin 2 つ 2.4 s。`--timings`) | 67 s | 21.9 → 20.9 |
| 続けて `cargo test --release --no-run` | **40.6 s** | 117 s | 20.9 → 25.0 |

各 1 回 (他の担当が重い処理を流していて負荷 20 前後、10 コア)。計測用の 1 行は測った後に `git checkout` で戻した。
release は `incremental = false` なので、どのファイルを 1 行変えても lib 全体 (4.8 万行) を作り直す。

### 3.2 分割後の見込み (推定)

コード生成の時間がテスト以外の行数にほぼ比例すると仮定した見積もり (lib のテスト以外 約 3.1 万行で 18.6 s):

| 変える場所 | いま (build / test --no-run) | 案 A | 案 B |
|---|---|---|---|
| compose | 21 s / 41 s | build 13〜17 s (compose 1.7 万行 ≒ 10 s + player・アプリ ≒ 4 s + bin。パイプラインで一部重なる)。`cargo test -p ibgm-compose --no-run` は 20〜25 s (テスト込み 2.9 万行) で player・アプリは作らない | ほぼ今と同じ (19〜21 s / 35〜40 s) |
| dj・engine | 21 s / 41 s | build 7〜9 s、`-p ibgm-player` のテスト 8〜12 s | ほぼ今と同じ |
| ui・resume・live | 21 s / 41 s | **build 4〜6 s、`-p infinity-bgm` のテスト 5〜8 s** | 案 A と同じ |
| score・synth・fx・render | 21 s / 41 s | 今と同じか 1〜3 s 遅い (下流を全部作り直し、クレートの鎖は直列) | 今と同じ |
| 新しいワークツリーで作曲のテストだけ (`cargo test -p ibgm-compose`) | 91 s + 28 s (全依存) | 30〜45 s (依存は serde 系の約 20 クレートだけ。wgpu・naga を作らない) | 50〜60 s (cpal は残る、wgpu は無し) |

- いちばん効くのは **GUI・エンジンを触る作業** (ビルドが 1/4 程度) と、**担当ごとに新しいワークツリーを作るときの初回ビルド** (wgpu を作らない)。作曲の 1 行の変更は 2〜4 割短くなる程度。
- `cargo test -p …` で領域ごとに流せる。いまも名前の絞り込みはできるが、ビルドは全体になる。
- 全テスト (`cargo test --release`) の実時間は、クレートごとの実行ファイルが順に走る分 (前の実行ファイルの最後の数本が CPU を使い切らない時間) 少し延びる見込み。重いのは compose と player の 2 つなので、延びは数秒〜十数秒の見込み。

### 3.3 最適化への影響

- 描画のホットパス (render → synth・fx のサンプル・ブロックごとの処理) は案 A・B とも同じクレート (core) に残るので、インライン化は今と変わらない。**synth・fx・render は同じクレートに置くべき**で、案 A はそうしている。
- 境界をまたぐ毎サンプルの呼び出しは **dj のミキサー → core の `Fx::process`・`Svf`・`Limiter`・`BandLimit`** だけ (案 A のみ。案 B は同じクレート)。
  `lto = false` ではクレートをまたぐインライン化は `#[inline]`・ジェネリック・小さい関数 (rustc の既定で自動) に限られる。`Fx::process` は大きな match なので今もインライン化されていない可能性が高いが、`Svf` の 1 サンプルの処理などは確認が要る。
  対策 (差が出たときだけ): 該当の小さいメソッドに `#[inline]`、または `[profile.release] lto = "thin"` (リンクが数秒延びる)。
- Rust は fast-math も FMA への自動の結合もしないので、インライン化が変わっても PCM はビット一致するはず (4 章で確認する)。

### 3.4 失うもの

- 公開 API が増える: 2.1 の `pub(crate)` → `pub` が 20 か所程度。外部に公開するライブラリではないので互換性の負担は無いが、「内部用」の印 (`#[doc(hidden)]`) と、`pub` の未使用が警告されなくなる (dead_code の検出がクレートの外の使用を見ない) のが保守の負担。
- `Cargo.toml` が 4 つになり、依存を足すときにどのクレートか考える必要がある (`[workspace.dependencies]` で版は 1 か所)。
- docs・README の `src/…` のパスの参照 111 か所が古くなる (直すまでの間は「移した」と冒頭に書く)。
- core を変えたときのビルドは速くならない (わずかに遅い)。

## 4. 移行の手順 (案 A)

各段で `cargo build --release` と影響範囲のテストが通り、最後に 1 回全テストを流してから main にマージする。
**ファイルの移動 (`git mv` だけ) のコミットと、中身の変更のコミットを分ける**。移動だけのコミットは類似度 100% なので、`git log --follow`・`git blame` が追え、
並行して作業している担当のブランチがそのファイルを変えていても、`git merge main` の名前変更の検出で新しい場所に自動で取り込まれる。

| 段 | 内容 | 動かすファイル | 他の担当に頼むこと |
|---|---|---|---|
| 0 | 基準を取る (main で) | なし | なし |
| 1 | ワークスペース化と core の切り出し | `git mv src/{score,synth,fx,render,test_jobs}.rs crates/core/src/`。新規 `crates/core/{Cargo.toml,src/lib.rs}` (マクロは src/lib.rs から移す)。ルート `Cargo.toml`・`src/lib.rs` (`use ibgm_core::…` の再エクスポート)、`pub(crate)` → `pub`、`render_stems` の feature、render のフィクスチャのパス | score・synth・fx・render を触っている担当は段 1 の前に main へマージ (または段 1 の後に `git merge main`)。**`src/lib.rs` と `Cargo.toml` を触る作業は段 1 の間止めてもらう** |
| 2 | compose の切り出し | `git mv src/compose.rs src/compose crates/compose/src/`。新規 `crates/compose/{Cargo.toml,src/lib.rs}`、examples レポートのパス、ルートの `lib.rs`・`Cargo.toml` | **作曲を触っている担当全員に、段 2 の前に main へマージして作業を止めてもらう** (いちばん活発な領域。ディレクトリごと動くので、他のブランチが `src/compose/` に新しいファイルを足していると、git の既定 `merge.directoryRenames = conflict` で衝突として出る)。段 2 は 30 分〜1 時間で終わる |
| 3 | player の切り出し | `git mv src/{stretch,dj,engine}.rs crates/player/src/`。新規 `crates/player/{Cargo.toml,src/lib.rs}`、dj・engine のフィクスチャのパス、ルートの `lib.rs`・`Cargo.toml` (cpal・rtrb を player へ) | dj・engine を触っている担当は段 3 の前に main へマージ |
| 4 | アプリの整理 | 移動なし (ui・resume・live・main は `src/` に残る)。ルートの依存から不要になったものを外す | なし |
| 5 | docs・README の `src/…` のパスを直す | docs/*.md・README.md | なし (段 1〜3 と別のコミット。後回しにしてよい) |

段 1・2・3 はそれぞれ 1 本のブランチで、マージ前に全テストを 1 回。段の間で止めてもよい (各段で全部ビルド・テストが通る)。案 B だけで止める場合は、段 1 で compose・dj・engine・stretch も core に入れる形になる。

### 4.1 各段の確認

段 0 で main のバイナリを使って基準を作り、各段の後に同じものを作って比べる (ファイルは scratchpad に置き、リポジトリには入れない):

```sh
B=./target/release/infinity-bgm
for g in deephouse house techno edm trance dubstep chiptune eurobeat; do   # compose::GENRES の全部 (2026-12-11 時点)
  for s in 1 2 42; do $B generate --genre $g --seed $s -o out/gen_${g}_$s.yaml; done
done
for f in examples/*.yaml; do $B render $f -o out/$(basename $f .yaml).wav --bits 24; done
$B mix examples/pair_a.yaml examples/pair_b.yaml -o out/mix_all.wav --transition all --seed 1   # DJ ミキサーの fx・伸縮
shasum out/* > hashes.txt       # 段の後に diff。1 バイトでも違えば止める
$B bench --songs 6              # 実時間比が ±3% 以内 (負荷の揺れがあるので前後を交互に 2 回)
```

- 譜面の YAML (作曲の決定性)、`examples/*.yaml` の PCM (描画)、`mix` の PCM (DJ と伸縮) の 3 つでビット一致を見る。
- `cargo live` の確認: 段 1 の後に `cargo live --interval 1` を起動して、取り込み → `--bin infinity-bgm` のビルド → 再起動が通ることを 1 回見る。

### 4.2 リスク

- **履歴**: 移動と変更を同じコミットにすると、類似度が下がって名前変更として検出されない場合がある → 必ず分ける。`git log --follow` は 1 ファイルずつなので、移動前の履歴を見るときは `--follow` を付ける。
- **並行作業との衝突**: 名前変更は自動で追えるが、`src/lib.rs`・`Cargo.toml`・`pub(crate)` を変えた行、移したディレクトリへの新しいファイルは手で解決になる。上の表の「止めてもらう」で避ける。
- **Windows**: `include_str!` の `/` 区切りと `../` は Windows でも通る。`[patch.crates-io]` (wgpu のフォーク) と `Cargo.lock` はルートのまま。objc2 は macOS 専用の依存としてアプリに残る。Windows 機で pull して 1 回 `cargo build --release` と `cargo live` の確認をする (段 1 の後と段 3 の後)。
- **`cargo live` の監視側**: バイナリ名・`target/release/` の場所・`src/live.rs`・`src/bin/live.rs` のパスは案 A・B とも変わらないので、動いている古い監視は新しい配置をそのままビルドして入れ替えられる。アプリを `crates/app` に移すとこの 3 つが変わり、古い監視が壊れる (案 A でアプリをルートに残す理由)。
- **公開 API の付け忘れ**: `pub(crate)` のまま移すと、そのクレートのビルドではなく下流のビルドで初めて落ちる。段ごとに `cargo build --release --workspace --all-targets`。

## 5. ユーザーに決めてもらうこと

| 項目 | 選択肢 | 推奨 |
|---|---|---|
| 分割の粒度 | A: 4 クレート (core / compose / player / アプリ) / B: 2 クレート (GUI だけ外す) / C: 6 クレート | **A**。迷うなら B を先にやって、効果を見てから A に進める (B は A の段 1 と同じ形) |
| クレート名 | `ibgm-core`・`ibgm-compose`・`ibgm-player` / `infinity-bgm-*` / 名前だけ (`core` は標準ライブラリと紛らわしい) | **`ibgm-*`** (環境変数 `IBGM_TEST_JOBS` と揃う)。ディレクトリは `crates/core` など接頭辞なし |
| アプリの置き場所 | ルートのパッケージのまま / `crates/app` に移してルートは仮想マニフェスト | **ルートのまま** (`cargo live` の監視・`cargo run`・パスが変わらない) |
| 中のコードの `crate::…` のパス | 残す (各クレートのルートで `use … as …`) / 新しいクレート名に書き換える | **残す**。書き換えは後から任意で |
| テスト用の共有コード (`test_jobs`・`render_stems`) | core の feature `test-util` / 別のテスト用クレート | **feature** |
| stretch の置き場所 | player / core | **player** (使うのは dj だけ、テストが compose を使う) |
| 最適化の設定 | 今のまま (`lto = false`) / `lto = "thin"` | **今のまま**。段 3 の bench で dj のミキサーに差が出たら `#[inline]`、それでも駄目なら thin |
| いつ実施するか | 段 1〜3 を一気に / 段ごとに区切りで | **作曲の担当が手の空く区切り**に段 1〜3 を続けて (合計半日程度)。段 2 の間だけ作曲の作業を止めてもらう |
| docs・README のパスの書き換え | 段と同時 / 最後にまとめて | **最後にまとめて** (段 5) |

## 6. 実施の記録 (2026-12-11、案 A)

5 章はすべて推奨のとおり (`ibgm-*`、アプリはルート、`crate::…` は残す、feature `test-util`、stretch は player、最適化の設定は今のまま、docs は最後にまとめて)。
main d92f6a9 (synthwave・examples の作り直し・テンポの歩み寄りの後) から、段 1〜4 を「`git mv` だけのコミット」と「中身の変更のコミット」に分けて実施した。

### 6.1 実際の構成

| クレート | 場所 | 中身 | 行数 (うち `compose/tests/`) | 依存 |
|---|---|---|---:|---|
| `ibgm-core` | `crates/core` | `score`・`synth`・`fx`・`render`・`test_jobs` (feature `test-util`)・マクロ 2 つ | 8229 | serde, serde-saphyr |
| `ibgm-compose` | `crates/compose` | `compose` (`compose.rs`・`compose/`。lib.rs は再エクスポートだけ) | 30750 (12615) | ibgm-core |
| `ibgm-player` | `crates/player` | `stretch`・`dj`・`engine` | 6716 | ibgm-core, ibgm-compose, cpal, rtrb |
| `infinity-bgm` | ルート (`src/`) | `ui`・`resume`・`live`・`main.rs`・`bin/live.rs`。lib.rs は 3 クレートの再エクスポート + `DEBUG_BUILD_WARNING` | 4309 | 上の 3 つ, anti-webui, rfd, serde, serde-saphyr, objc2 (macOS) |

compose・player のテストは dev-dependencies で core の `test-util` を有効にする (`test_jobs`・`render_stems`)。ルートのテストは `test_jobs` を使わないので付けない。
`[workspace.dependencies]` は ibgm-* の 3 つと serde・serde-saphyr (2 か所以上で使うもの)。cpal・rtrb は player だけなので player の Cargo.toml に直接書いた。

### 6.2 案から変えた点・案に無かった変更

- **`impl FromStr for Genre` を `compose.rs` から `score.rs` へ移した**。`Genre` が core の型になり、compose での impl は orphan rule で通らないため。
  中身は同じ (`GENRES` → `Genre::ALL`、エラー文の列挙も `compose::genre_names` と同じ並び)。`compose::genre_names` はそのまま残した。
- **`pub(crate)` → `pub` は 2.1 の見込み (20 か所程度) より少なく、型 5 つ + 関数 3 つ**: `fx::{Fx, BandLimit, Limiter}`・`synth::Svf`・`render::Ctx`
  (型に `#[doc(hidden)]`、メソッド・フィールドは元から `pub` だった)、`render_stems` (`cfg(any(test, feature = "test-util"))`)、`test_jobs::{with_slot, spawn}`。
  `ScBuf`・`CTRL`・`synth::rand`・`Lfo` などはクレートの外から使われていなかったので `pub(crate)` のまま。compose・player の中は変更なし。
- **`examples_report` の `EX_FILES`** の相対パスを、リポジトリのルート (`CARGO_MANIFEST_DIR/../..`) から読むようにした。
  `cargo test` はテストの作業ディレクトリをパッケージのディレクトリ (`crates/compose`) にするため (`EX_FILES=examples/gen_pianohouse.yaml` がそのまま使える)。
- doc リンク 2 つ (`render` → `crate::dj::Dj::process`、`compose` → `crate::dj::Dj::next_link`) はリンク無しの文字にした (別クレートの下流なのでリンクできない)。
- compose の lib.rs の `Rendered` は `#[cfg(test)]` の `use` に入れた (テストだけが `crate::Rendered` を使う。無いと未使用の警告)。
- `#[inline]`・`lto = "thin"` は不要だった (6.4)。

### 6.3 確認

- **ビット一致**: 各段の後に、9 ジャンル × シード 1・2・42 の `generate` の YAML (27)、`examples/*.yaml` (15) と `tests/fixtures/*.yaml` (4) の `render --bits 24` の PCM、
  `mix examples/pair_a.yaml examples/pair_b.yaml --transition all --seed 1` の 7 種類 × 伸縮 auto / `--stretch off` の PCM、合計 60 ファイルの shasum が分割前の main と全部一致。
- **テスト**: 分割前 lib 187 passed・63 ignored (bin のテストは 0) → 分割後 core 29 (2)・compose 90 (55)・player 51 (6)・ルート 17 (0) = 187 passed・63 ignored。
  `--list` のテスト名 250 個も同じ (モジュールのパスは `compose::tests::…`・`dj::tests::…` のまま)。
- `cargo clippy --workspace --all-targets` 警告 0、`cargo check --workspace --all-targets --target x86_64-pc-windows-msvc` が通る。
- `play --device null --stop-after 3`: トランジション 3 回、underrun 0・xrun 0。GUI を `gui --device null --quit-after 20` で起動して正常終了 (アンダーラン 0)。
- `cargo live`: `.cargo/config.toml` の alias、監視のビルド (`cargo build --release --bin infinity-bgm`)、`target/release/infinity-bgm`、
  監視側のソースの判定 (`src/live.rs`・`src/bin/live.rs`) はどれも分割後もそのまま正しい (アプリがルートに残るため)。`live::` のテスト 3 本が通る。実際の `cargo live` の起動はしていない。

### 6.4 計測 (分割の前後、同じ日・同じ機械。負荷は `uptime` の 1 分平均)

速さ (`bench --priority normal --genre pianohouse,peaktime,melodicdubstep --songs 3`、分割前と後のバイナリを交互に 2 回ずつ、負荷 3 前後):

| | 1 回目 | 2 回目 |
|---|---:|---:|
| 分割前 | 26.7 秒 (26.9x) | 26.8 秒 (26.8x) |
| 分割後 | 26.5 秒 (27.0x) | 26.5 秒 (27.1x) |

`bench` は描画 (core の中) だけなので、DJ のミキサー (player → core の `Fx`・`Svf`・`Limiter`・`BandLimit` をクレートをまたいで呼ぶ) は
`mix … --transition all` の実時間で比べた: 分割前 25.03 s・25.28 s、分割後 25.09 s・25.12 s。どちらも差は 1% 未満なので、`#[inline]`・`lto = "thin"` は入れていない。

ビルド (1 行足して測り、戻す。分割前は d92f6a9 を `git archive` で取り出した別ディレクトリ。どちらも負荷 10 前後 = macOS の syspolicyd 等):

| 変える場所 | 分割前 build / `cargo test --release --no-run` | 分割後 build / `cargo test --release --no-run` | 3.2 の見込み |
|---|---|---|---|
| compose (`melody.rs`) | 11.5 s / 17.4 s | **5.8 s / 13.8 s** (`-p ibgm-compose --no-run` だけなら 9.6 s) | build 13〜17 s、`-p ibgm-compose` 20〜25 s |
| dj (`dj.rs`) | 11.7 s / 17.8 s | **3.6 s / 5.3 s** | build 7〜9 s |
| ui (`ui.rs`) | 11.9 s / 18.3 s | **3.0 s / 3.5 s** | build 4〜6 s |
| synth (`synth.rs`) | 12.1 s / 17.5 s | 9.3 s / 20.9 s | 今と同じか 1〜3 s 遅い |
| 何も無い状態から作曲のテストだけ | `cargo test --release --no-run` 68.7 s (168 クレート) | `cargo test --release -p ibgm-compose --no-run` **20.4 s** (28 クレート) | 30〜45 s |
| 何も無い状態からの `cargo build --release` | 50.4 s | 55.9 s (負荷 12〜15) | — |

3 章の計測 (負荷 20 前後で 21 s / 41 s) より今回は負荷が低いので、分割前の値も 3 章より小さい。比べるのは同じ表の左右。
見込みより全体に速く、core (synth など) を変えたときのテスト用のビルドだけ遅くなった (下流の compose・player・アプリのテストを全部作り直すため。見込みどおり)。

### 6.5 分割後のテストの流し方

```sh
IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose -- --test-threads=3   # 作曲を触ったとき
IBGM_TEST_JOBS=3 cargo test --release -p ibgm-player -- --test-threads=3    # stretch・dj・engine を触ったとき
cargo test --release -p ibgm-core                                           # score・synth・fx・render (下流も影響するのでマージ前は全体)
cargo test --release -p infinity-bgm                                        # ui・resume
cargo test --release -p xtask                                               # live (cargo live の監視)
IBGM_TEST_JOBS=5 cargo test --release -- --test-threads=4                   # 全体 (マージ前に 1 回。クレートの実行ファイルが順に走る)
cargo test --release -p ibgm-compose -- --ignored mood_report --nocapture   # 計測レポート (-p 無しでも名前で絞れる)
```

`IBGM_TEST_JOBS` のセマフォ (`test_jobs`) は core にあり、テストの実行ファイルごと (= クレートごと) に 1 つ。`cargo test` は実行ファイルを順に走らせるので、上限の意味は今までと同じ。

## 7. 今のクレートの一覧と依存 (2026-12-14、プラグインを `plugins-src/` へ移した後)

| クレート | 場所 | 中身 |
|---|---|---|
| `ibgm-sdk` | `crates/sdk` | プラグインの SDK (trait・`Ctx`・パラメータの記述・登録簿・WASM の入口 `export_plugin!`) |
| `ibgm-dsp` | `crates/dsp` | 共有の DSP の部品 (`Svf`・`Lfo`・`read_frac`・`flush`・`ends`・`lerp`) と、パラメータの並びの部品 (`params`・`nums!`) |
| `ibgm-osc` | `crates/osc` | 組み込みのオシレータ 10 種 (シンセの部品) |
| `ibgm-transitions` | `crates/transitions` | 組み込みの繋ぎ方 7 種 (ネイティブ) |
| `ibgm-core` | `crates/core` | 譜面・描画・WASM のランタイム (wasmtime)・プラグインの読み込み |
| `ibgm-compose` | `crates/compose` | 作曲 |
| `ibgm-player` | `crates/player` | 伸縮・DJ・再生エンジン |
| `infinity-bgm` | ルート | GUI・CLI |
| `xtask` | `crates/xtask` | `cargo xtask wasm`・`plugins`・`dist`・`cargo live` (std だけ) |
| `fx-{名前}` × 17・`fx-hardclip`・`inst-synth`・`inst-drum`・`inst-fm4` | `plugins-src/builtin/{名前}` | 組み込みのプラグイン (cdylib。`cargo xtask wasm` が `plugins/builtin/{名前}/{名前}.wasm` にする) |
| `dj-brake` | `plugins-src/builtin/brake` | 繋ぎ方プラグイン (WASM にはせず `ibgm-player` が組み込む) |
| `fx-gain` | `plugins-src/example/basic` | 第三者の見本 (`examples/plugins/example/basic/gain.wasm`) |

```
ibgm-sdk ← ibgm-dsp ← ibgm-osc ← inst-synth
    ↑          ↑  ↖──────────── fx-* (17)・inst-drum
    │          └─ ibgm-core ← ibgm-compose ← ibgm-player ← infinity-bgm
    ├─ fx-hardclip・inst-fm4・fx-gain (sdk だけ)
    ├─ ibgm-transitions ← ibgm-player
    └─ dj-brake ← ibgm-player
```

- 本体 (ibgm-core) は WASM のプラグインのクレートに依存しない (実行時に `.wasm` を読む)。例外は dev-dependencies の 19 個 (エフェクト 17 種・`inst-synth`・`inst-drum`。
  WASM とネイティブの定義を比べるテスト) と、`ibgm-player` が組み込む `dj-brake`。
- members・default-members は `plugins-src/*/*` の glob。ネイティブの `cargo build`・`cargo test` もプラグインのクレートを作る (中のテストを流すため)。
