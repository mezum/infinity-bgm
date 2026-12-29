# 開発者向けの説明

README から移した説明。入口は [README](../README.md)。

## クレートの構成

コードは Cargo のワークスペースで、次のクレートに分かれている (`docs/crate_split.md`)。依存の向きは sdk ← dsp ← osc・プラグイン、sdk ← dsp ← core ← compose-std ← genre-<id> ← compose ← player ← アプリ、sdk ← transitions ← player (本体はプラグインに依存しない。テストと dj-brake、Web 版の feature `static-builtin` を除く。docs/web_player.md 15 章):

| クレート | 場所 | 中身 |
|---|---|---|
| `ibgm-sdk` | `crates/sdk` | プラグインの SDK (エフェクト・オシレータ・音源の trait・`Ctx`・パラメータの記述・登録簿)。第三者のプラグインはこれだけに依存する (`docs/plugins.md`) |
| `ibgm-dsp` | `crates/dsp` | 音源とエフェクトが共有する部品 (`Svf`・`Lfo`・`LfoWave`・`read_frac` など、パラメータの並びの部品 `params`) |
| `ibgm-xover` | `crates/xover` | 帯域分割 (4 次 Linkwitz-Riley の 2 帯域・3 帯域) の部品。`ott`・`width`・`saturate` が使う (`ibgm-dsp` に置くと全部の WASM の材料が変わるので分けた) |
| `ibgm-limiter` | `crates/limiter` | 先読みのリミッタ (`LookaheadLimiter`)。マスターの `limiter` ノード (`ibgm-core`) と `maximizer` が使う (`ibgm-dsp` に置かないのは `ibgm-xover` と同じ理由) |
| `ibgm-osc` | `crates/osc` | 組み込みのオシレータ 10 種 (シンセの `osc:` など。SDK の trait で書き、登録簿に入れる。`docs/plugins.md` 4.1.7) |
| `fx-eq`・`inst-synth` など | `plugins-src/builtin/{名前}` | 組み込みのプラグイン (1 プラグイン 1 クレート。エフェクト 17 種・`hardclip`・`ott`・`saturate`・`maximizer`・`transient`・`wavetable`・`fm4`・`piano`・`synth`・`drum`)。`cargo xtask wasm` が `plugins/builtin/{名前}/{名前}.wasm` にする。パッケージ名は種類の接頭辞 (`fx-`・`inst-`・`dj-`) + フォルダ名 |
| `dj-brake` | `plugins-src/builtin/brake` | 繋ぎ方プラグイン `brake` (WASM にはせず、`ibgm-player` がネイティブで組み込む) |
| `fx-gain` | `plugins-src/example/basic` | 第三者の WASM プラグインの見本 (`examples/plugins/example/basic/gain.wasm`) |
| `ibgm-core` | `crates/core` | `score`・`synth`・`fx`・`render`・`plugins`・`wasm` (譜面・音源・エフェクト・レンダラ、`plugins/` からの読み込みと WASM の実行) |
| `ibgm-compose` | `crates/compose` | 作曲の入口 (公開の面と組み込みのジャンルの表 `BUILTIN`・`GENRES`)。作曲の検査 (`src/compose/tests/`。計測レポートは feature `reports`) もここ |
| `ibgm-compose-std` | `crates/compose-std` | 作曲の共通の処理 `compose` (形式・和声・旋律・リズム・音色・題名・統計・登録簿の型・データのジャンル・ジャンルどうしで共有する部品 `compose::parts`) |
| `genre-<id>` × 30 | `crates/genres/<id>` | 組み込みのジャンル (1 ジャンル 1 クレート。依存は `ibgm-compose-std` と `ibgm-core` だけで、ほかのジャンルには依存しない。docs/compose_split_plan.md 5.3) |
| `ibgm-transitions` | `crates/transitions` | 組み込みの繋ぎ方 7 種 (`cut`・`long_mix` など。第三者のプラグインと同じく SDK の trait で書く) |
| `ibgm-player` | `crates/player` | `stretch`・`dj`・`engine` (時間伸縮・DJ ミキサー・再生エンジン。cpal)・`startup` (2 つのアプリの起動時の共通の処理: プラグインの読み込みとデバッグビルドの警告) |
| `infinity-bgm` | `apps/player` | GUI のアプリ (実行ファイル `infinity-bgm`)。`ui`・`resume`・`genre_prefs` (ジャンルの選び方の保存) |
| `infinity-bgm-cli` | `apps/generator` | CLI のアプリ (実行ファイル `infinity-bgm-cli`。`play`・`render`・`mix`・`bench`・`generate`) |
| `infinity-bgm-web` | `apps/web-player` | Web 版 (`.wasm` と画面)。wasm32 だけで中身があり、`cargo xtask web` で組む (docs/web_player.md 16 章) |
| `xtask` | `crates/xtask` | 開発用の手順 (`cargo xtask wasm`・`plugins`・`dist`・`web`) と `cargo live` の監視 (`live.rs`)、`cargo web` の配信 (`serve.rs`)。依存は std だけ。別名 (`.cargo/config.toml`): `cargo xtask` = `cargo run -q -p xtask --`、`cargo live` = `cargo xtask live`、`cargo web` = `cargo xtask serve` |

`examples/`・`tests/fixtures/`・`plugins/`・`rust-toolchain.toml`・`.cargo/config.toml`・`Cargo.lock` はルートに 1 つで、全クレートに効く。ルートの `Cargo.toml` はワークスペースだけ (パッケージを持たない)。

## 組み込みの音源・エフェクトの場所 (`plugins/`) と配布物

組み込みのエフェクト 17 種・`hardclip`・`ott`・`saturate`・`maximizer`・`transient`・`wavetable`・`fm4`・`piano`・シンセ・ドラムは、本体に埋め込まず、起動時に `plugins/builtin/{名前}/{名前}.wasm` (1 つ 1 ファイル。`plugins/builtin/eq/eq.wasm` など) を読む
(第三者のプラグインと同じ手順。[score_format.md](score_format.md) の「データのプリセット・キット」)。1 つを差し替えるにはそのファイルを置き換える。探す場所は順に:

1. `--plugin-dir DIR` で足した場所 (何回でも書ける。書いた順)
2. カレントディレクトリの `plugins/`
3. 実行ファイルと同じ階層の `plugins/`

- 同じ名前が複数の場所にあるときの動作は決めていない (今は先に見つけたものを使う)。`--no-default-plugins` で 2・3 を探さない (`--plugin-dir` だけ)。
  どちらのオプションも GUI (`infinity-bgm`) と CLI の全部のコマンド (`play`・`render`・`mix`・`generate`・`bench`) で使える。
- 組み込みが見つからないと、探した場所と無いものの名前を並べたエラーで止まる。実行ファイルの横以外 (カレントディレクトリの `plugins/builtin/` など) から読んだときは、
  起動時に標準エラーへ `プラグイン: 組み込み N 個を … から読みました (実行ファイルの横の … のものではありません)` を 1 行出す。
- リポジトリ直下で `cargo run -p …` すれば 2 で見つかる。別のカレントディレクトリから `target/release/` の実行ファイルを起動するときは、先に
  `cargo xtask plugins` (target/release・target/debug に `plugins` を置く。macOS・Linux はリポジトリの `plugins/` へのリンク、Windows は写し) を 1 回。
  Windows では `plugins/` を更新したら (git pull の後など) もう一度流す。
- 配布物は「実行ファイル + 横の `plugins/` フォルダ」。`cargo xtask dist` (既定 `target/dist/`、`cargo xtask dist DIR` で場所を指定) が
  `cargo build --release` して、`infinity-bgm`・`infinity-bgm-cli` (Windows は `.exe`) と `plugins/` をそこに作る。フォルダごと配る。
- 起動時に `.wasm` を機械語へ変換する (その分だけ起動が遅くなる)。

## release でビルドする

**必ず release でビルドする** (`cargo run --release -p infinity-bgm` (GUI)・`-p infinity-bgm-cli` (CLI)、`cargo build --release`)。`--release` を付けない (デバッグビルド) と、レンダリングがとても遅くなる。デバッグビルドで起動すると、CLI は標準エラーに、GUI は窓のタイトルと下端の赤い行に警告を出す。

## ビルドのキャッシュ (sccache)

開発機には [sccache](https://github.com/mozilla/sccache) を入れ、cargo から使う設定をしておく。作業用の git worktree を並べて同時に進めると、worktree ごとの `target/` が依存ライブラリを一からビルドし直す。sccache があると、同じ依存のコンパイル結果を使い回せる (まっさらな `target/` の release ビルドが速くなる)。

```sh
brew install sccache          # macOS。Windows は scoop install sccache か cargo install sccache --locked
```

設定は機械ごとの `~/.cargo/config.toml` に書く (Windows は `%USERPROFILE%\.cargo\config.toml`)。リポジトリの `.cargo/config.toml` には書かない (sccache を入れていない機械でビルドが止まるため):

```toml
[build]
rustc-wrapper = "sccache"
```

- 入れなくてもビルドはできる (上の設定を書いた機械では sccache が必要)。効いているかは `sccache --show-stats` で分かる
- 使い回せるのは依存ライブラリまで。このリポジトリのクレートは worktree ごとにパスが違うので別物になり、実行ファイルのリンク・ビルドスクリプト・マクロ用のクレートもキャッシュされない

## テスト

`cargo test --release -- --test-threads=3` の `--test-threads` は同時に走るテストの本数を絞る。テストの中で曲ごと・シードごとに並列に作曲・描画するスレッドは、プロセス全体で環境変数 `IBGM_TEST_JOBS` 本 (未設定なら CPU のコア数) までに絞る (`crates/core/src/test_jobs.rs`)。複数人が同時に流すときは `IBGM_TEST_JOBS=3 cargo test --release -- --test-threads=3` のように両方を付ける。

テストはクレートごとの実行ファイルに分かれ、順に 1 つずつ走る (`IBGM_TEST_JOBS` の上限は実行ファイルごとに効くが、同時に 2 つは走らない)。触った領域のクレートだけを `-p` で流すと、ほかのクレート (GUI の wgpu など) をビルドしない:

```sh
IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose -- --test-threads=3   # 作曲 (compose/tests/)
IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose -- --test-threads=3 --skip tests::render       # 作曲だけ (描画する重いテストを除く)
IBGM_GENRES=j-core IBGM_TEST_JOBS=3 cargo test --release -p ibgm-compose -- --test-threads=3 tests::render   # 描画するテストをジャンルを絞って
IBGM_BLESS=1 cargo test --release -p ibgm-compose score_digest              # 譜面を変えたら譜面のダイジェストを書き直す (docs/compose_parallel.md)
IBGM_TEST_JOBS=3 cargo test --release -p ibgm-player -- --test-threads=3    # 伸縮・DJ・エンジン
cargo test --release -p ibgm-core                                           # 譜面・音源・エフェクト・描画
cargo test --release -p fx-hardclip                                         # プラグインの単体 (パッケージ名は plugins-src/ の各 Cargo.toml)
cargo test --release -p infinity-bgm                                        # GUI・再開 (apps/player)
cargo test --release -p xtask                                               # cargo live の監視 (取り込み・ビルド・再起動)、cargo web の配信
cargo test --release -- --ignored mood_report --nocapture                  # 計測レポート (名前で絞る。-p ibgm-compose なら --features reports が要る)
```

```sh
cargo test --release                                  # 回帰テスト
cargo test --release -- --ignored <名前> --nocapture  # 計測レポート 1 つ (名前の一覧の出し方は docs/metrics.md 7 章)
cargo test --release -- --ignored                     # 計測レポート全部 (重い。最も長いのは track_cost)
```

`render_all` と `preset_report` は描画時間を assert するので、他のテストや別の処理と並ぶと
失敗することがある。時間を見るレポートは単独で `--test-threads=1` を付けて実行する。

描画の時間や負荷は機械で変わるので、文書には数値を書かない。時間や負荷に効く変更をするときは、その都度、変更の前後を同じ機械で測って比べる (`infinity-bgm-cli bench`、時間を見るレポート)。

デバッグビルドでは作曲・描画がとても遅いので、テストも `--release` で実行する。テスト名は関数名で指定する (部分一致。モジュールのパスは要らない)。

### マージ前・リリース前に流すもの

`scripts/check.sh` が全部を順に流す (fmt、clippy、ワークスペースの全テスト、`static-builtin` の構成のテスト、Web 版のビルドと `check.mjs`)。
CI (`.github/workflows/release.yml`) はテストを流さないので、リリースのタグを打つ前は必ず引数なしで通す。

- `cargo test --release` (`-p`・`--workspace` なし) だけでは足りない: `xtask`、feature `static-builtin` (Web 版と同じ、プラグインを静的につなぐ構成)、
  wasm32 の Web 版が抜ける
- 曲を変えた枝は、譜面のダイジェスト (`crates/compose/src/compose/tests/digest/`) が変わったジャンルに `IBGM_GENRES` で描画を絞ってよい。
  描画の材料 (`crates/core`・`dsp`・`osc`・`sdk`、`plugins-src`) を変えた枝は全ジャンル
- 曲も音も変えないはずの枝は、加えて `scripts/baseline.sh compare` で変更前のバイナリの出力との一致を見る
- 重い描画は `scripts/sandbox.sh` でコンテナに回せる (docs/compose_parallel.md 14.1)。再生エンジンとアプリのテストは Mac で流す

### テストの置き場所

| 場所 | 内容 |
|---|---|
| `crates/compose/src/compose/tests/structure.rs` | 作曲の構成・繋ぎ: YAML 往復と決定性、テンポ、4 / 8 小節グリッド、構成の種類と長さ、イントロ / アウトロ / セットアップ、エネルギーカーブ、前の曲に合わせた作曲 |
| `crates/compose/src/compose/tests/melody.rs` | メロディ・リズム・ベース (品質指標、シード間の違い、展開前のリズム変化、B メロ相当、非和声音、盛り上がる箇所の和音) |
| `crates/compose/src/compose/tests/harmony.rs` | 和声 (転調と借用和音の衝突、dim / sus の場所と量、転調の予兆、ビルドの進行、分数コードとベースライン) |
| `crates/compose/src/compose/tests/sound.rs` | 音作り (チェーン、プリセット・楽器系の音源・ドラムキットの単体描画、変わり目の FX) |
| `crates/compose/src/compose/tests/genre/<名前>.rs` | ジャンル専用のテスト (固有の音・形) と、共通のテストが読むジャンルごとの基準 (`LIMITS`) |
| `crates/compose/src/compose/tests/render/` | 曲全体を描画する重いテスト (ジャンル専用は `render/genre/<名前>.rs`)。`--skip tests::render` で除き、`IBGM_GENRES` でジャンルを絞る |
| `crates/compose/src/compose/tests/digest.rs`・`digest/<ジャンル>.txt` | 譜面のダイジェスト (`score_digest`。変更がどのジャンルのどのパートを変えたか) |
| `crates/compose/src/compose/tests/osc.rs` | 作曲の側からシンセにオシレータのプラグインを差す (`Draft::oscs`・`sound::wavetable`) |
| `crates/compose/src/compose/tests/stereo.rs` | ステレオの広がり |
| `crates/compose/src/compose/tests/expression.rs` | 強弱 (ベロシティ) とフィルタの動き |
| `crates/compose/src/compose/tests/mood.rs` | 「暗さ・奇抜さ」の上限 (`mood_limits`) と明るさの設定 (`--mood`) |
| `crates/compose/src/compose/tests/title.rs` | 曲名 |
| `crates/compose/src/compose/tests/` のほかのファイル | `backing.rs` (バッキングの型)・`bar_head.rs` (小節の頭の音の輪郭)・`lead_layers.rs` (主旋律の層)・`reroll.rs` (連続再生の選び直し)・`space_fx.rs` (変わり目の FX の隙間)・`registry.rs`・`data_genre.rs` (登録簿とデータのジャンル) |
| `crates/compose/src/compose/tests/common.rs` | 複数のファイルで使う補助 (`SEEDS`、帯域の計測 `measure`、1 トラックの描画 `render_one`、`rms_db`、暗さ・奇抜さの指標 `mood`) |
| `crates/compose/src/compose/tests/reports/*.rs` | `#[ignore]` の計測レポート。上の領域と同じ名前のファイル (`structure` / `melody` / `harmony` / `sound` / `mood` / `title` など) と、領域を持たないレポート (examples の選定用の `examples.rs`、`sameness.rs`・`character.rs` など) |
| `crates/player/src/dj.rs`・`crates/core/src/render.rs`・`apps/player/src/ui.rs` などの `mod tests` | DJ ミキサー・エンジン・レンダラ・音源・エフェクト・譜面・GUI のテスト (それぞれのファイルの末尾) |
| `plugins-src/*/*/src/lib.rs` の `mod tests` | プラグインの単体 (SDK だけで動かす)。譜面から使うテストは `crates/core/src/render.rs` (`hardclip_plugin_from_score`・`fm4_plugin_from_score` など) |
| `crates/core/src/plugins.rs` の `mod tests` | 保存先の `plugins/` のデータのプリセット・キット (`plugin_data_*`。不正な入力・フォルダの外・名前の衝突・譜面の往復) |
| `tests/fixtures/` | テスト用の固定譜面 (下記) |

### 新しいテストを足すとき

- 作曲の回帰テストは、検査する領域のファイルに置く。複数の領域にまたがるなら、主に検査する側 (しきい値を決めた文書の領域) に置く。ファイルの末尾に足すと担当が重なったときに衝突しやすいので、関係の近いテストの隣に置く
- 計測レポート (`#[ignore]` で表を出すもの) は `reports/` の同じ領域のファイルに置き、実行方法を doc コメントに書く (名前の一覧は `--list` で出る。docs/metrics.md 7 章)。回帰テストのファイルにはレポートを置かない (レポートを読まなくても回帰テストを追えるように)
- 補助関数は、1 つの領域でしか使わないならその領域のファイルに置く (`pub(super)` にすればレポートから `super::super::<領域>::*` で使える)。2 つ以上の領域で使うようになったら `common.rs` へ移す
- テスト名 (関数名) は README・docs のコマンドで使うので、変えるときは文書も直す
- 新しい領域のファイルを作るときは `crates/compose/src/compose/tests/mod.rs` (レポートは `reports/mod.rs`) に `mod` を足す
- 時間のかかるもの (曲全体などの重い描画) はジャンルごとに `std::thread::scope` で並列にするか、レポートにする。`cargo test --release` の時間は最も遅いテスト 1 本でほぼ決まる
- 同じ曲の作り直し・描き直しを避ける: 検査の `generate` は、既定の `Options` の曲をプロセスの中で (ジャンル, seed) ごとに 1 回だけ作曲して写しを返す
  (`crates/compose/src/lib.rs` の `compose::generate`)。曲全体の RMS・peak・モノラル化・帯域は共有の描画 `common::song`・`songs` から取る。
  曲の一部の区間だけを見るなら、`crate::render` で曲全体を描かずに `Renderer::new` + `render_block` で見る所まで描く (`chain_types_sane` など。
  描画は頭から順なので、そこまでの PCM は曲全体を描いたときと同じ)
- 時間を見直すときは `docs/test_review.md` の 11 章の測り方 (検査ごとの時間・作曲と描画の回数) を使う

### テスト用の譜面 (`tests/fixtures/`)

| 譜面 | 内容 | 使うテスト |
|---|---|---|
| `mini_a.yaml` | 小さい譜面: setup 8 + intro 8 + drop 8 + outro 8 (32 小節)、138 → 140 bpm、A マイナー → B マイナー、4 トラック、fx はダッキングだけ | `engine::tests::engine_runs_headless` (キューに入れる曲) |
| `mini_b.yaml` | 小さい譜面: setup 8 + drop 8 + outro 8 (24 小節、イントロ無し)、132 bpm、E マイナー、4 トラック | `engine` のテスト (供給関数の曲) |
| `neon_highway.yaml` | 旧版の手書きの譜面 (24 小節、uplifting、138 → 140 bpm、転調、オートメーション・エフェクトを一通り使う) | `render` のテスト (書式の読み込み・エラーの位置・往復・テンポ変化・ダッキング)、`dj` のテストのデッキ A |
| `sunset_drive.yaml` | 旧版の手書きの譜面 (16 小節、pianohouse、132 bpm、E マイナー) | `dj` のテストのデッキ B |

- セクション・テンポ・長さだけを見るテスト (エンジンの状態、繋ぎの予定) には小さい譜面を使う。`examples/` は手本として書き直されるので、テストからは読まない (`examples_report` などのレポートと `render` の `showcase_is_deterministic_and_sane` を除く)
- `dj` のテストは PCM のクリックと無音を元の曲の値と比べる (`pcm_stats`) ので、音の密度で検査の厳しさが変わる。小さい譜面に替えると元の曲のクリックの値が変わり、検査の意味が変わるので、旧版の 2 曲のまま
- 小さい譜面のシンセにはローパスを掛けてある (素の矩形波・ノコギリ波やクラップ単体だと `pcm_stats` のクリックの値が大きくなる)。テストが小節番号・テンポ・曲名に依存するので、譜面を変えるときはテストも見る
- テスト用の譜面は変更しない前提 (テストの期待値が小節番号・秒数・曲名に依存する)。別の構成が要るときは新しい譜面を足す。
  譜面の形を配線 (`nodes:`) にしたとき (docs/node_graph.md 9 章の段 3) だけ、`infinity-bgm-cli convert` で変換した (変換の前後で PCM は同じ)

## 非正規化数 (denormal) の対策

リバーブ (Freeverb のコム / オールパス)、EQ の biquad、フィルタの SVF などの帰還のある処理は、入力が無音になると状態が指数的に減衰して非正規化数 (|x| < 1.2e-38) に落ち、丸めでそこに張り付く (`bench` の表で reverb / eq / filter の無音区間の出力がほぼ全部非正規化数になっている)。x86-64 は非正規化数の演算がとても遅いので、途中で鳴らなくなったトラックのエフェクトが以後ずっと重くなる。対策として、レンダリング (`Renderer::render_block`) と DJ のミキサー (`Dj::process`) の入口で、そのスレッドの MXCSR に FTZ / DAZ を立てて抜けるときに戻す (`render::FtzGuard`)。変わるのは非正規化数になる値だけ (-758 dBFS 以下) で、同じ機械なら出力は決定的なまま。Apple Silicon は非正規化数を全速で処理するので何もしない (Mac の出力は変わらない)。なお sin / exp / tanh などは OS の数学ライブラリを使うので、Mac と Windows で PCM はもともとビット一致しない。

## Windows でビルドするとき

AntiWebUI の Windows (DX12) バックエンドは wgpu のフォーク (bea4dev/wgpu) を前提にしているので、`Cargo.toml` の `[patch.crates-io]` が**必須** (無いと `anti-webui-wgpu` がコンパイルエラーになる)。macOS では無くても動くが、両 OS で同じ Cargo.lock を使うために常に入れてある。

- patch の rev を変えたり後から足したりしたときは `cargo update -p wgpu` を実行する。Cargo.lock に crates.io の wgpu (フォークより新しい版) が残っていると、patch は警告だけ出して黙って無視される
- macOS からは `cargo check --target x86_64-pc-windows-msvc` が通ることまで確認している
- 必ず `cargo run --release -p …` / `cargo build --release` (デバッグビルドはとても遅い)。自分の機械だけで動かすなら、CPU の命令 (AVX2 など) を使わせると少し速くなることがある: PowerShell で `$env:RUSTFLAGS="-C target-cpu=native"; cargo build --release` (既定は SSE2 までの汎用の x86-64。作った exe は別の CPU では動かないことがある。効果は `bench` で比べる)
- ツールチェーンは**日付で固定した nightly** (`rust-toolchain.toml` の `channel`。2026-12-19 から。それまでは stable)。rustup があれば、初めてビルドするときに
  その版と部品 (rust-src・wasm32-unknown-unknown など) が自動で入る。Mac・Windows・Linux (LAN のコンテナ) のどこでも同じ版になる。
  nightly にしたのは Web 版のため: `cargo xtask web` (`cargo web` も) は標準ライブラリを大きさ優先で組み直し (`-Z build-std`)、パニックの文言を捨てる
  (`-Cpanic=immediate-abort`)。この 2 つは Web 版のビルドの中だけで、デスクトップ版・CLI・テスト・`cargo live` は nightly でコンパイルするだけ (docs/web_player.md 19 章)。
  版を上げるときは `scripts/baseline.sh` で前の版の基準と比べ、音が 1 ビットも変わらないことを確かめる。
  nightly の rustc では AntiWebUI の `.gap(8.0)` などの書き方で `float_literal_f32_fallback` の警告が出るので、`apps/player/src/ui.rs` の先頭で allow している (将来の nightly でエラーになる予定の lint)

## 依存の選定

- **serde + serde-saphyr**: `serde_yaml` は非推奨。後継候補のうち `serde_yaml_ng` と `serde_norway` は 2024 年以降更新が止まっている。`serde-saphyr` は活発に保守されていて、純 Rust 実装、エラーに行・列とソース抜粋が付く。そのためこれを選んだ。記法の文字列 (ノート列など) のパースエラーにも YAML 上の行・列が付く。
- **音楽理論は自前の小さなテーブル** (`score.rs` の `Scale` / `Chord`): `rust-music-theory` は音名ベースの API で、「スケール度数 + 臨時記号 → MIDI」やコード構成音への追従を素直に書けない。`kord` はコード名の解析が中心で依存が重い。必要なのは十数種のスケールの音程表とコード品質表だけなので、自前で持った。
- WAV 書き出しと CLI 引数の処理は std だけで書いた (`main.rs`、数十行)。
- **cpal**: オーディオ出力 (CoreAudio / WASAPI)。デバイス切断や既定デバイスの変更をエラーで知らせてくれる。
- **rtrb**: ミキサー → オーディオコールバックのロックフリー SPSC リングバッファ。確保無しでスライス単位に読み書きできる。
- **anti-webui** (GUI、git 依存で rev 固定) と **rfd** (ファイルダイアログ。AntiWebUI には無い)。検証の記録は [docs/antiwebui.md](antiwebui.md)。
- **anti-webui-symbols-outlined** (ボタンのアイコン。AntiWebUI と同じリポジトリ・同じ rev)。Google の Material Symbols (Outlined) をアイコンごとに 1 グリフのフォントにしたもので、使ったアイコン (いまは 14 個) のフォントだけが実行ファイルに埋め込まれる (別のファイルは要らない)。ライセンスはフォントに合わせて Apache License 2.0 (AntiWebUI 本体は MIT / Apache-2.0)。
- FFT (可視化用、1024 点) と線形リサンプル、日付計算 (保存ファイル名) は数十行なので自前で書いた。
