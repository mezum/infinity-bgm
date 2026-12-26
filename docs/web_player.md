# Web 版 `apps/web-player` の調査 (壁と方針)

**実装済み。** 今の作りは 15〜19 章。1〜14 章は実装の前の調査で、「いま」は当時のもの。

作曲・描画・再生をすべてブラウザで動かす Web 版の、実装の前の調査。コードを読み、捨てる前提の小さな試しで確かめた事実と、
それにもとづく方針の案をまとめる。**実装は、描画のノード配線への作り替え (docs/node_graph.md) が済んでから**。

- 範囲: ビルドできる範囲・プラグインの動かし方・スレッドと描画・音の出力・JS との橋渡しとビルド・メモリ・状態の保存・ライセンス。
- 試しは作業ツリーの写し (`/tmp` の下) で行い、リポジトリには入れていない。試しの中身と再現の手順は 13 章。
- かかる時間・負荷・速さの比は、機械で変わるので書かない (docs/development.md の決まり)。測り方だけ 13 章に書く。
- 確かめられなかった点は「未確認」と書く (まとめは 14 章)。

## 0. 決まっていること (ユーザー、2026-12-18)

| 項目 | 決定 |
|---|---|
| 動かす範囲 | 作曲・描画・再生をすべてブラウザで。画面は簡単な HTML と JavaScript (再生/停止・スキップ・音量・ジャンルの選択・曲名の表示程度)。ネイティブの GUI は移さない |
| 配り方 | ユーザーが既存のサイトに static なアセットとして手動でコピーする。ビルドしたら、分かりやすい場所のディレクトリに「コピーすべきファイルだけ」がまとまっている。サーバー側の処理は無い |
| ターゲット | `wasm32-unknown-unknown` (`rust-toolchain.toml` の `targets` に入っている) |
| 時期 | ノード配線 (プラグインの受け渡しの形が変わる) が済んでから実装。この調査はその前に壁と方針を固めるため |

## 1. 結論の要約

- **作曲 (`ibgm-compose`・全ジャンル)・描画 (`ibgm-core`)・DJ のミキサー (`ibgm-player` の `dj`・`stretch`) は、wasmtime を外せば
  `wasm32-unknown-unknown` でそのままビルドでき、ブラウザの WebAssembly (V8) の上で曲を作曲して最後まで描けた** (試し、13 章)。
  インポートは 0 個 (JS から何も渡さなくてよい)。
- 壁は「コンパイルが通らないもの」は wasmtime だけで、ほかは「コンパイルは通るが、実行すると失敗・パニックするもの」(スレッド・時刻・ファイル・環境)。
  どれも Web 版が通らない道にあるか、feature で切れば済む (2 章)。
- プラグインは **(a) 組み込みのプラグインの crate をネイティブの関数として静的にリンクする** を推奨 (3 章)。
  試しで、全プラグインを 1 つの `.wasm` にまとめて描けた。要る手直しは 2 つ (`export_plugin!` の名前の衝突、`fm4`・`hardclip` を rlib に)。
- 描画は **Web Worker 1 つで単スレッド** を基本にする (ヘッダの設定が要らない)。COOP/COEP のヘッダが付けられる場合だけ並列にする 2 段目は、後回しでよい (4 章)。
- 音は **AudioWorklet** で出し、**DJ のミキサーは Worker** で回して、できた PCM を小分けにして AudioWorklet へ送る。cpal は使わない (5 章)。
- 橋渡しは **wasm-bindgen を使わず、素の export と小さな手書きの JS** を推奨。生成物は `dist/web-player/` に 4〜5 ファイル (6 章)。

## 2. 壁の一覧

### 2.1 `cargo check --target wasm32-unknown-unknown` の結果 (いまの main)

| crate | 結果 | 理由 |
|---|---|---|
| `ibgm-sdk`・`ibgm-dsp`・`ibgm-osc`・`ibgm-transitions` | 通る | 依存は `serde` だけ (sdk は依存なし) |
| `ibgm-core` | 通らない | `wasmtime` (`crates/core/Cargo.toml`) が wasm32 でコンパイルできない (`crate::runtime::vm::sys::mmap` が無い) |
| `ibgm-compose-std`・`ibgm-compose`・各ジャンル・`ibgm-player` | 通らない | `ibgm-core` 経由の wasmtime だけ |

試しの写しで wasmtime を wasm32 のときだけ外し (`[target.'cfg(not(target_arch = "wasm32"))'.dependencies]`)、`crates/core/src/wasm.rs` の代わりに
「組み込みのプラグインを静的にリンクする」小さな差し替え (3.2) を置いたところ、`ibgm-core`・`ibgm-compose-std`・`ibgm-compose`・`ibgm-player` がすべて通った。
`ibgm-player` は cpal ごと通る (cpal は wasm32 では Web Audio の後ろ盾を持ち、`wasm-bindgen`・`js-sys`・`web-sys` を引き込む。5.3)。

### 2.2 コンパイルは通るが、実行で困るもの

`wasm32-unknown-unknown` の std は、スレッド・時刻・ファイル・環境を「コンパイルは通るが、呼ぶとエラーかパニック」で用意している。
コードを読んで洗い出した (テストの中だけのものは除く)。

| 種類 | 場所 | wasm32 での動き | Web 版での扱い |
|---|---|---|---|
| スレッドの起動 | `crates/core/src/render.rs` の `Renderer::set_threads` (`std::thread::Builder::spawn`) | パニック | `n <= 1` なら起動しない (今のコードのまま)。Web 版は常に 1 で呼ぶ |
| スレッド数の問い合わせ | `render.rs` の `default_threads` (`available_parallelism`) | エラー → 1 になる | 問題なし |
| スレッドの起動 | `crates/core/src/plugins.rs` の `read_dirs` (`std::thread::scope` で `.wasm` ごとに起動) | 読むファイルが無ければ起動しない | Web 版はファイルを読まない (下の「ファイル」) |
| スレッド・時刻 | `crates/core/src/wasm.rs` (epoch の刻みのスレッド、`Instant`) | (wasmtime ごと外れる) | 3 章 |
| スレッド・時刻・時計 | `crates/player/src/engine.rs` (ワーカー・ミキサー・cpal の出力のスレッド、`Instant`・`SystemTime`、`mpsc`) | パニック | Web 版は使わない。engine は feature で切る (5.4) |
| ファイル・環境 | `plugins.rs` の `search_dirs` (`env::current_dir`・`current_exe`)、`read_dirs` (`fs::read_dir` など) | エラー (読めない扱いで続く) | Web 版は呼ばない。データのプリセット・キット・ジャンルを読む口は 7 章 |
| 環境 | `crates/compose-std/src/compose/stats.rs` (`env::var("CLASH_DEBUG")`) | エラー → 無い扱い | 問題なし |
| ロック | `render.rs` (`Mutex`・`RwLock`)、`score.rs` の `NAMES` (`Mutex`) | スレッドの無い wasm32 では、ただのセルとして動く | 問題なし |
| 非正規化数 | `render.rs` の `FtzGuard` | x86-64 だけの処理で、ほかでは何もしない | 問題なし (5.5 の決定性を参照) |
| 乱数・時刻の種 | 作曲・描画は種 (`seed`) から決まり、OS の乱数・時計を使っていない (`getrandom`・`rand` は依存に無い) | — | 曲ごとの種は JS 側で決めて渡す (`crypto.getRandomValues` など) |

### 2.3 リンク時の登録簿 `ibgm_builtin_genres`

linkme・inventory ではなく、`ibgm-compose` (`crates/compose/src/lib.rs`) が `#[unsafe(no_mangle)] fn ibgm_builtin_genres()` を定義し、
`ibgm-compose-std` (`crates/compose-std/src/compose/genre.rs`) が `unsafe extern "Rust"` で名前を引く形。
wasm32 でも 1 つのモジュールの中のリンクなので、そのまま動いた (試しで全ジャンルを作曲できた)。
副作用として、`ibgm_builtin_genres` が `.wasm` の export に出る (呼ばれないので害は無い)。

### 2.4 プラグインを静的にリンクするときの壁 (試しで分かったこと)

| 壁 | 事実 | 回避の案 |
|---|---|---|
| export の名前の衝突 | `ibgm_sdk::export_plugin!` (`crates/sdk/src/guest.rs`) は `cfg(target_arch = "wasm32")` のとき `ibgm_init`・`ibgm_run` などを `no_mangle` で定義する。複数のプラグインの crate を 1 つの wasm32 のバイナリにリンクすると、rust-lld が `duplicate symbol: ibgm_alloc` などで止まった | マクロの `cfg` に「静的リンクでないとき」の条件を足す。試しでは `cfg(all(target_arch = "wasm32", not(ibgm_static)))` にして、Web 版のビルドだけ `RUSTFLAGS="--cfg ibgm_static"` を渡して通した (`check-cfg` の宣言も要る) |
| crate の型 | `plugins-src/builtin/fm4`・`hardclip` (と `example/basic`) は `crate-type = ["cdylib"]` だけで、ほかの crate から使えない | `["cdylib", "rlib"]` にする (ほかの 19 個と同じ。ネイティブの本体の `ibgm-core` のテストは既にこの形で 19 個を rlib としてリンクしている) |
| 種類の出どころ | 登録簿 (`fx::registry`) と `wasm::synth`・`wasm::drum` は `plugins::wasm_kinds` (WASM を読んだ結果) から引く | 「組み込みの種類の一覧を返す」口を 1 つにして、wasmtime で読む実装と、静的にリンクした crate の `register` を呼ぶ実装を差し替える (3.2) |

## 3. プラグインの動かし方

wasmtime はブラウザでは動かない (2.1)。案は 3 つ。

### 3.1 比較

| | (a) 静的にリンク | (b) プラグインの `.wasm` をブラウザで個別に起動 | (c) wasm の中で wasm のインタプリタ (wasmi など) |
|---|---|---|---|
| 仕組み | `plugins-src/builtin/*` の crate を rlib として Web 版の `.wasm` に入れ、`register(&mut Registry)` を直に呼ぶ | 本体の `.wasm` が JS の関数 (import) を呼び、JS がプラグインの `WebAssembly.Instance` のメモリへ入出力を写して `ibgm_run` を呼ぶ | 本体の `.wasm` の中でプラグインの `.wasm` を解釈して動かす |
| 速さの見込み | ネイティブの関数呼び出し。本体とプラグインの間の写しも境界も無い (いちばん速い) | ブロック (最大 `MAX_BLOCK` = 256 フレーム) ごと、ノードごとに wasm → JS → wasm の往復と写しが入る。プラグインの中身は JIT なので速いが、往復の分だけ遅くなる (どれだけかは未確認) | インタプリタなので、プラグインの中身 (描画の大半の計算) が大きく遅くなる見込み。描画が再生に間に合わない恐れが大きい |
| ファイルの数 | `.wasm` は 1 つ | 本体 + プラグイン 21 個 (いまの `plugins/builtin/` で約 1.8 MB) | 本体 + プラグイン 21 個 |
| Worker・AudioWorklet との相性 | 1 つの `.wasm` を Worker で起動するだけ | Worker の中で同期的に `new WebAssembly.Module` する必要がある (Worker の中なら大きさの制限なく使える)。描画を並列にするとき (4.3) は、プラグインのインスタンスもスレッドごとに要る | 1 つの `.wasm` で済む |
| ノード配線後の受け渡し | SDK の trait (`EffectKind`・`InstrumentKind`、配線後の `NodeKind`) をそのまま使う。ABI の変更 (node_graph.md 7.2) の影響を受けない | 配線後の ABI (ポートごとの io の領域、入出力の出来事の欄) を JS 側にもう 1 度書くことになる | ABI はネイティブと同じだが、インタプリタの API に合わせた本体側の層がもう 1 つ要る |
| 実行時読み込みの方針 (第三者のプラグイン) | 第三者のものは使えない (組み込みだけ) | 原理的には読める (ただし static なサイトでは、何を置くかはサイトの持ち主が決める) | 読める |
| 依存 | 増えない | 増えない (JS を手書き) | wasmi などが増える |

### 3.2 推奨: (a) 静的にリンク

- Web 版は「サイトの持ち主がビルドして置く」ものなので、第三者のプラグインを実行時に読む必要は薄い。組み込みだけで全ジャンルが鳴る。
- 速さ・ファイルの数・ノード配線後の受け渡しのどれでも (a) がいちばん手間が少ない。
- 第三者のプラグインを Web 版でも使いたくなったら、そのときに (b) を「第三者のものだけ」の道として足せる (組み込みは (a) のまま)。

形 (試しで動いたもの。名前は案):

- `ibgm-core` の feature を 2 つにする: `wasmtime` (既定で入る。いまの `wasm.rs`) と `static-builtin` (組み込みのプラグインの crate に依存し、`register` を呼んで種類の一覧を作る)。
  Web 版は `default-features = false, features = ["static-builtin"]`。試しは `#[cfg_attr(target_arch = "wasm32", path = "wasm_static.rs")] mod wasm;` で差し替えた。
- `export_plugin!` は 2.4 のとおり「静的リンクでないとき」だけ export を作る。
- 本体とプラグインで、同じ計算がネイティブ (wasmtime の JIT) と Web (ブラウザの JIT) で動く。PCM が同じになるかは 5.5。
- `dj-brake` (繋ぎ方のプラグイン) は、いまでもネイティブの本体が rlib としてリンクしている (`crates/player/src/dj.rs`) ので、そのまま。

## 4. スレッドと描画

### 4.1 なぜ Worker か

1 曲の描画は重く、メインスレッドで回すと画面が止まる。Web 版では描画を Web Worker で回す。

### 4.2 1 段目 (基本): ヘッダなしで動く形

- **Worker 1 つ**に、作曲・描画・DJ のミキサーを全部入れる (wasm のインスタンスは 1 つ、スレッドは使わない)。
- Worker の中は 1 本のループで、「AudioWorklet へ送る音の先行分が減ったらミキサーを回す」「それ以外の時間は次の曲を少しずつ描く」を交互にする。
  描画は `Renderer::render_block` で区切って進められる (いまのネイティブのワーカーと同じ使い方) ので、区切りごとにミキサーの番を挟める。
- Worker の中は `SharedArrayBuffer` を使わず、`postMessage` (ArrayBuffer の転送) だけで話す。COOP/COEP のヘッダは要らない。
- 区切りの細かさ: 区切りが長いとミキサーの番が遅れて音が途切れる。区切り 1 つの描画は、送ってある先行分より十分短くする (実測して決める。13 章)。

試しの結果 (定性): node (Chrome と同じ V8) の上の 1 スレッドの描画は、いまのネイティブの本体 (プラグインは wasmtime) の 1 スレッドの描画と同じくらいの速さで、
曲の長さより十分短い時間で 1 曲を描き終えた (ネイティブより遅くならなかったのは、静的リンクで本体とプラグインの間の境界が無くなったためと思われる。未確認)。
次の曲の用意は、DJ が次の曲を要るようになるまで (今の曲のほぼ 1 曲分) に十分間に合う見込み。
Firefox・Safari の wasm の速さと、遅い機械 (スマートフォンなど) では未確認。

### 4.3 2 段目 (任意): ヘッダがあれば並列

- 描画を並列にするには、wasm のスレッド (`SharedArrayBuffer` を共有する複数の Worker) が要り、ページが cross-origin isolated
  (`Cross-Origin-Opener-Policy: same-origin` と `Cross-Origin-Embedder-Policy: require-corp` か `credentialless`) でないと使えない。
  既存の static なサイトでは、このヘッダを変えられないことが多い。
- さらに wasm のスレッドは、`-C target-feature=+atomics` と std の作り直し (`-Z build-std`。nightly が要る) が要る。
  この workspace は `channel = "stable"` なので、2 段目は stable のままではできない。
- 代わりの並列の形 (ヘッダなしでできる): 「描画の Worker」と「ミキサーの Worker」を分け、描き終えた 1 曲分の PCM を ArrayBuffer の転送で渡す。
  1 曲の中は並列にならないが、ミキサーの番が描画に邪魔されなくなる。2 つの wasm のインスタンスに同じ `.wasm` を使える (ファイルは増えない)。
  1 曲分の PCM の写しが一時的に 2 つできる (7 章)。
- 推奨: 1 段目で始め、足りないと分かってから「描画とミキサーの Worker を分ける」形を足す。wasm のスレッドは採らない (stable で作れない・ヘッダが要る)。

## 5. 音の出力

### 5.1 AudioWorklet か AudioBuffer か

| | AudioWorklet + 小分けの送り (推奨) | 描画済みの PCM を `AudioBuffer` にして繋ぐ |
|---|---|---|
| 形 | Worker のミキサーが作った PCM を小分け (例: 数千フレーム) で AudioWorklet へ送る。AudioWorklet は待ち行列から出すだけ | 曲ごと、または区切りごとに `AudioBufferSourceNode` を作り、時刻を指定して順に鳴らす |
| DJ のミキサー | Worker で今の `Dj::process` をそのまま使える (2 デッキ・繋ぎ・テンポの伸縮・繋ぎのエフェクト) | 繋ぎ・テンポの伸縮・繋ぎのエフェクトを Web Audio のノードで組み直すことになる (今の `dj.rs` と同じ音にならない) |
| スキップ・一時停止・音量 | 音量・一時停止のフェードは AudioWorklet の中で掛ける (すぐ効く)。スキップは Worker のミキサーに伝わる (先行分だけ遅れる) | 予定した区切りの作り直しが要る |

AudioWorklet へは、`SharedArrayBuffer` を使わずに送れる: メインスレッドで `MessageChannel` を作り、片方を Worker へ、もう片方を
`AudioWorkletNode` の `port` 経由で AudioWorklet へ渡すと、Worker から AudioWorklet へ直接 `postMessage` (Float32Array の転送) できる。
`SharedArrayBuffer` が使える場合はリングバッファにしてもよいが、基本の形では要らない。

### 5.2 DJ のミキサーはどこで動かすか

- **Worker** (推奨): `Dj` は 1 曲分の PCM を持ち、曲を受け取るとき (`Song::new`) に波形の要約と立ち上がりを曲全体から求める。
  これを音の処理のスレッド (AudioWorklet) に置くと、大きなメモリと重い計算が音の途切れに直結する。
- AudioWorklet: 置けなくはない (`WebAssembly.Module` は `postMessage` で渡せる) が、上の理由で採らない。

### 5.3 cpal の wasm 対応

- cpal 0.18 は wasm32 で 2 つの後ろ盾を持つ (`~/.cargo/registry` の cpal の `src/host/webaudio`・`src/host/audioworklet`):
  - `webaudio`: メインスレッドで `AudioContext` を作り、`AudioBufferSourceNode` を時刻を指定して順に鳴らす。`AudioContext` は Worker の中では作れないので、ミキサーをメインスレッドで回すことになる。
  - `audioworklet` (feature): `target_feature = "atomics"` が要る (= 4.3 の wasm のスレッドと同じ条件)。
- どちらも `wasm-bindgen` が前提で、基本の形 (Worker でミキサー、ヘッダなし) に合わない。**cpal は使わず、Web Audio を手書きの JS で直に使う**。
  `ibgm-player` の cpal・rtrb・`engine` は feature (例: `native-output`、既定で入る) で切り、Web 版は `dj`・`stretch` だけを使う。

### 5.4 自動再生の制限

- ブラウザは、ユーザーの操作 (クリックなど) の前に作った `AudioContext` を `suspended` にする。最初の「再生」のクリックの中で
  `AudioContext` を作るか `resume()` する。作曲・描画は、ページを開いた時点で Worker で先に始めておける (音を出さないので制限を受けない)。
- `AudioContext` の標本化周波数は、`new AudioContext({ sampleRate: 48000 })` で 48 kHz を求める (描画は 48 kHz 固定、`render::SAMPLE_RATE`)。
  指定を受け付けない環境での動き (ブラウザ側の変換になるか) は未確認。

### 5.5 決定性 (同じ種で同じ PCM か)

- **Web 版の PCM はネイティブ版とビット単位では一致しなかった** (試し。deep-house・種 1 で、macOS (arm64) のネイティブと node の wasm を比べた)。
  差はごく小さい: 差の信号のピークが約 -75 dBFS、RMS が約 -94 dBFS。最初の違いは曲頭から約 16 秒の所。
- 原因は未確認。候補は三角関数・指数などの数学の関数: ネイティブの本体 (`ibgm-core` など) は OS の数学ライブラリを、wasm32 は Rust の側の実装を使う
  (プラグインはネイティブでも wasmtime の上の wasm32 なので、どちらでも同じ計算のはず)。
- Web 版の中では、SIMD の有無 (`+simd128`) で PCM は同じだった。同じ種なら毎回同じ PCM になる見込み (ブラウザの違いで変わるかは未確認)。
- 決めてほしい点 W-9 (12 章): ネイティブとの一致を求めるか。

## 6. JS との橋渡しとビルド

### 6.1 wasm-bindgen を使うか

| | 素の export/import と手書きの JS (推奨) | wasm-bindgen |
|---|---|---|
| 依存 | 増えない | `wasm-bindgen` (と `js-sys`・`web-sys`) が増える。ビルドに `wasm-bindgen-cli` (crate の版と完全に同じ版) が要る |
| 生成物 | `.wasm` 1 つ + 手書きの JS | `.wasm` + 生成された JS の糊 |
| 受け渡しの量 | 少ない: 「設定 (ジャンル・種) を渡す」「次の PCM の位置と長さ」「曲名・状態を UTF-8 で読む」程度 | 文字列・構造体を楽に渡せるが、ここでは使い道が少ない |

試しは素の export (`extern "C"`) と 30 行ほどの JS で、作曲・描画・PCM の読み出し・曲名の受け渡しができた。
JS → wasm の文字列は「wasm 側で場所を確保 → JS が UTF-8 で書く」、wasm → JS は「位置と長さを返す → JS が `TextDecoder` で読む」で足りる。
注意: wasm のメモリが伸びると、前に作った `memory.buffer` の view は無効になる (試しで踏んだ)。呼び出しのたびに作り直す。

### 6.2 ビルドの手順

- `cargo xtask web` の 1 コマンドにする (xtask パターン、docs/plugins.md)。中身:
  1. `cargo build --release -p web-player --target wasm32-unknown-unknown` (Web 版の crate の feature と `--cfg ibgm_static` を付ける。
     `RUSTFLAGS` を変えると全部作り直しになるので、`CARGO_TARGET_DIR` を分けるか `target/web` を使う)。
  2. (任意) `wasm-opt -O3` で小さくする。`wasm-opt` (binaryen) が無ければこの段を飛ばす (無くても動く)。
  3. `dist/web-player/` を空にして、`apps/web-player/web/` の HTML・JS・CSS と `.wasm` を写す。
- ツール: 必須は Rust (wasm32 の target) だけ。`wasm-bindgen-cli`・`wasm-pack` は要らない。

### 6.3 生成物の置き場所と中身

`dist/web-player/` (リポジトリの直下。`.gitignore` に足す) に、コピーすべきものだけを置く:

```
dist/web-player/
  index.html          画面 (再生/停止・スキップ・音量・ジャンル・曲名)
  player.js           画面の処理。Worker と AudioWorklet を起動する
  worker.js           Worker: wasm を起動し、作曲・描画・ミキサーを回す
  worklet.js          AudioWorklet: 送られた PCM を出すだけ
  infinity-bgm.wasm   作曲・描画・ミキサー・組み込みのプラグインの全部
  LICENSES.txt        9 章
```

- **相対パスだけ**を使う (`new URL("./worker.js", import.meta.url)` など)。サイトのどのサブディレクトリに置いても動く。
- **MIME**: `WebAssembly.instantiateStreaming` は `application/wasm` でないと失敗する。サーバーの設定に頼らないよう、
  `fetch` → `arrayBuffer()` → `WebAssembly.instantiate` で読む (MIME を問わない)。`.js` は `text/javascript` で配られる前提 (一般的な static サーバーの既定)。
  module の Worker (`type: "module"`) と AudioWorklet の `addModule` は JS の MIME を見る。
- **キャッシュ**: ファイル名は固定にし、`player.js` が `?v=<版>` (ビルドのときに中身のハッシュを埋める) を付けて読む。サイト側のキャッシュの設定に頼らない。
- **大きさ**: 試しの `.wasm` (全ジャンル・全プラグイン、wasm-bindgen なし) は、そのままで約 4.9 MB、`wasm-opt -O3` で約 3.7 MB、
  それを gzip すると約 1.3 MB、brotli で約 0.9 MB (ツールの版で変わる)。圧縮して配るかはサイト側のサーバー次第 (多くの static ホストは自動で圧縮する)。
  `-C target-feature=+simd128` の版も作れた (12 章の W-8、13 章)。 いまの大きさと減らし方は 19 章。

## 7. メモリ

- PCM は 48 kHz・ステレオ・f32 なので 1 秒あたり 384,000 バイト。5 分の曲で約 115 MB。
- ネイティブの再生エンジンと同じく「再生中の曲 + 次の曲」の 2 曲分と、繋ぎのあとに作り始める 3 曲目の描画中の分を持つと、長い曲で 350 MB 前後。
- wasm32 のメモリの上限は 4 GiB (ブラウザによってはもっと小さい)。デスクトップのブラウザには収まる。スマートフォンのブラウザでの上限は未確認。
- 描画中の作業領域は小さい: 試しで、PCM を溜めずに描くだけなら wasm のメモリは数十 MiB で済んだ。
- wasm のメモリは縮まない (一番大きかったときの大きさのまま)。曲の PCM は使い終わったら解放し、同じ場所を次の曲で使い回す (Rust のアロケータに任せれば概ねそうなる)。
- 4.3 の「描画とミキサーの Worker を分ける」形では、渡す 1 曲分が両方の Worker に一時的にある (+115 MB 程度)。
- 減らす案 (今は採らない): PCM を i16 にする (音が変わる)、描き終えた分から先に渡す。

## 8. 状態の保存

- 最小の範囲: 音量、ジャンルの選択 (オン・オフ)。`localStorage` に JSON で 1 つのキー (例: `infinity-bgm/web-player`) で保存する。
  サイトの同じオリジンのほかのページとキーがぶつからないよう、接頭辞を付ける。
- 保存しないもの (今は): 再生位置の再開、譜面の保存、データのプリセット (`plugins/` の YAML)。
  データのプリセット・キット・データのジャンルを Web 版でも使いたくなったら、ビルドのときに `.wasm` に埋めるか、`dist/web-player/` に置いて `fetch` して文字列で渡す口を作る
  (`plugins.rs` の `read_dirs` は中身の検査とファイルの列挙が 1 つになっているので、「中身の文字列を渡す」口に分ける必要がある)。

## 9. ライセンス・公開物

- MIT・Apache-2.0 は、バイナリで配るときも著作権表示と許諾文を添えることを求める。`.wasm` に入る依存の表示が要る。
- 試しのビルド (cpal を含む) の依存のライセンス: ほとんど `MIT OR Apache-2.0`。例外は `encoding_rs` (`(Apache-2.0 OR MIT) AND BSD-3-Clause`)、
  `slab`・`zmij` (MIT)、`cpal` (Apache-2.0。Web 版では外す)。`unicode-ident` (`Unicode-3.0` を含む) はビルドのときだけの依存 (proc-macro) で、`.wasm` には入らない。
- 案: `cargo xtask web` が `cargo metadata` から、`.wasm` に入る crate (normal の依存、target = wasm32) の名前・版・ライセンス・各 crate の LICENSE ファイルを集めて
  `LICENSES.txt` を作る。道具 (cargo-about など) を足さずに xtask の中で書ける大きさ。Rust の標準ライブラリの表示も入れる。
- 本体 (この workspace) の `LICENSE-MIT`・`LICENSE-APACHE` も添える (ネイティブの配布物と同じ。docs/release.md)。

## 10. 段階の計画 (ノード配線のあと)

各段は作業ブランチで作り、合格の条件を満たしたら main へ。

### 段 W1: wasm32 でビルドできるようにする (本体の中の手直し)

- 中身: `ibgm-core` の feature `wasmtime` (既定) と `static-builtin`、`export_plugin!` の静的リンクの条件、`fm4`・`hardclip` を rlib に、
  `ibgm-player` の feature で cpal・rtrb・`engine` を切る。
- 合格の条件:
  - `cargo check --target wasm32-unknown-unknown -p ibgm-compose -p ibgm-player --no-default-features --features …` が通る。
  - ネイティブのビルド・テストと baseline (`scripts/baseline.sh compare`) が「一致」(ネイティブの PCM を変えない)。
  - ネイティブで `static-builtin` を有効にした描画と、wasmtime の描画の PCM が一致するテスト (静的にリンクしても同じ計算であることの確認)。

### 段 W2: 描画の芯を wasm で (画面なし)

- 中身: `apps/web-player` の crate (cdylib)。素の export: 初期化・ジャンルの一覧・作曲 (ジャンル・種)・描画の 1 区切り・PCM の位置と長さ・曲名。
  `cargo xtask web` の 1・3 段目 (ビルドと `dist/web-player/` への写し)。
- 合格の条件:
  - `cargo xtask web` の 1 コマンドで `dist/web-player/` ができ、中身が 6.3 の表のファイルだけ。
  - node (またはブラウザ) で全ジャンルを 1 曲ずつ作曲して描き切れる (パニックしない)。
  - 同じ種で 2 回描いた PCM がビット一致 (Web 版の中の決定性)。ネイティブとの一致は W-9 の決定しだい (求めないなら、差を測って記録するだけ)。
  - `.wasm` の import が 0 個。

### 段 W3: 鳴らす (1 Worker + AudioWorklet)

- 中身: `worker.js`・`worklet.js`・`player.js`・`index.html`。Worker で作曲 → 描画 → `Dj` → 小分けで AudioWorklet へ。再生/停止・スキップ・音量・曲名。
- 合格の条件:
  - static なサーバー (例: `python3 -m http.server`) で `dist/web-player/` を**サブディレクトリに置いて**開き、ヘッダの設定なしで、クリックのあと鳴り続ける。
  - 2 曲目への繋ぎ (DJ のミキサー) が鳴る。スキップで次の曲へ繋ぐ。
  - 描画中も音が途切れない (区切りの細かさ・先行分の長さを決める)。画面が止まらない。
  - Chrome・Firefox・Safari の最新版で動く。

### 段 W4: ジャンルの選択と保存、仕上げ

- 中身: ジャンルの選択 (いまの `GenrePrefs` の考え方の最小限)、`localStorage`、`LICENSES.txt`、`wasm-opt` (あれば)、キャッシュよけの版。
- 合格の条件: 再読み込みしても音量とジャンルの選択が残る。`LICENSES.txt` に `.wasm` に入る crate が全部載る。

### 段 W5 (任意): 描画とミキサーの Worker を分ける

- 遅い機械で途切れが出たときだけ。合格の条件: 描画の重い曲でも、ミキサーの番が遅れない。

## 11. ノード配線の作業の側で先に気をつけておくと楽になる点

1. **プラグインの受け渡しを 1 か所の口の裏に置く**: 配線のエンジンは「種類 (`NodeKind`・`EffectKind`・`InstrumentKind`) の一覧」だけを見て、
   それが wasmtime で読んだものか静的にリンクしたものかを知らない形にする (今の `wasm::Kind`・`plugins::wasm_kinds` の役)。
   ABI の変更 (node_graph.md 7.2) で `wasm.rs` を書き換えるとき、wasmtime に依存するコードは `wasm.rs` の中に閉じ込め、`render.rs`・新しい `graph.rs` に `wasmtime::` を出さない。
2. **SDK の trait をネイティブでも使える形に保つ**: 組み込みのプラグインの crate が「普通の Rust で trait を実装し、最後に `export_plugin!`」の形のままなら、
   静的リンクはそのまま効く。ABI の変更をマクロと `guest.rs` の中に閉じ込める。新しく作るプラグインの crate も `crate-type = ["cdylib", "rlib"]` にする。
3. **描画は 1 スレッドで呼べる道を残す**: 配線のエンジンの並列 (node_graph.md 5.3) は、スレッド数 1 のときスレッドを起動しない形にする
   (今の `set_threads` と同じ)。仕事の割り振りに `std::thread::scope` などを無条件に使わない。
4. **描画の入口を区切って進められる形に保つ**: 今の `Renderer::render_block` のように、1 曲を少しずつ描ける入口を残す (Web 版の 1 Worker の形はこれに頼る)。
5. **時刻・ファイル・環境を `ibgm-core` の描画の道に入れない**: `Instant`・`SystemTime`・`std::fs`・`std::env` は、読み込み (`plugins.rs`) と再生エンジン (`engine.rs`) だけに。
   配線の確定の検査やエラーの報告で時刻を使わない。
6. **ファイルの読み込みと中身の検査を分ける**: データのプリセット・キット・ジャンルを「中身の文字列」から登録できる口があると、Web 版でも同じ検査で読める (8 章)。
7. **新しい依存を足すときは wasm32 でビルドできるかを見る**: 描画・作曲・DJ のミキサーの道に、OS に依存する crate を入れない。
   ついでに CI か `cargo xtask` に `cargo check --target wasm32-unknown-unknown` (W1 のあと) を入れると、壊したときにすぐ分かる。

## 12. 決めてほしい点

| # | 点 | 案 (推奨を先頭に) |
|---|---|---|
| W-1 | プラグインの動かし方 | a: 組み込みを静的にリンク (第三者のプラグインは Web 版では使えない) / b: プラグインの `.wasm` をブラウザで個別に起動 / c: wasm の中のインタプリタ |
| W-2 | 並列の段 | a: 1 Worker で単スレッドだけ (足りなければ描画とミキサーの Worker を分ける) / b: COOP/COEP のヘッダがある場合の wasm のスレッドも作る (nightly が要る) |
| W-3 | 橋渡し | a: 素の export と手書きの JS / b: wasm-bindgen |
| W-4 | 生成物の置き場所 | a: リポジトリの直下の `dist/web-player/` / b: `target/web-player/` (cargo の出力の中) |
| W-5 | 静的リンクの切り替え方 | a: `--cfg ibgm_static` を xtask が渡す (マクロの `cfg` に足すだけ) / b: プラグインの crate ごとに feature を足す<br>**2026-12-19 にユーザーが feature `static-builtin` に変更** (`ibgm-core`・`ibgm-sdk` の feature。プラグインの crate ごとの feature は足さない。15 章) |
| W-6 | 状態の保存の範囲 | a: 音量とジャンルの選択だけ / b: 加えて、データのプリセットなどを `dist/` に置いて読む |
| W-7 | 対象のブラウザ | a: Chrome・Firefox・Safari の最新版 (デスクトップ)。スマートフォンは動けばよい / b: スマートフォンも合格の条件に入れる |
| W-8 | wasm の SIMD (`+simd128`) | a: 使う (主なブラウザはみな対応。使えないブラウザは動かない。試しでは少し速く、PCM は同じ) / b: 使わない |
| W-9 | ネイティブとの PCM の一致 | a: 求めない (Web 版の中で決定的なら良い。差はごく小さい) / b: 求める (数学の関数をネイティブでも Rust の実装 (`libm` など) に揃える。ネイティブの PCM が変わる) |

## 13. 試しの内容と再現の手順

捨てる前提で、作業ツリーの写し (`/tmp` の下) で行った。リポジトリには入れていない。

1. 各 crate を `cargo check -p <crate> --target wasm32-unknown-unknown` (2.1)。
2. 写しで、`ibgm-core` の wasmtime を wasm32 のときだけ外し、`wasm.rs` を「組み込みのプラグインの crate の `register` を呼んで種類の一覧を作る」小さな差し替えにした。
   wasm32 のときだけ組み込みのプラグインの crate (brake を除く 21 個) に依存。`fm4`・`hardclip` を rlib に。`export_plugin!` に `not(ibgm_static)` を足した。
3. 試しの crate (cdylib、wasm-bindgen なし) で、`compose(seed)`・`render_start()`・`render_block(frames)`・`render_len()` を export し、
   node で `.wasm` を読んで、作曲 → 描画を最後まで回した。同じ crate をネイティブの実行ファイルにしても動かせる。
4. 速さは、同じジャンル・同じ種 (deep-house・種 1、psytrance・種 3) で、試しの crate のネイティブ版 (プラグインはいまの本体と同じく wasmtime) と
   node での描画の時間を交互に比べた。いまの本体なら `infinity-bgm bench --songs 1 --genre <名前> --seed <N> --render-threads 1 --priority normal --no-fx` で測れる
   (`--priority` を付けないと低い優先度で回る。macOS では遅いコアに回されて比べにくくなることがある。未確認)。**ほかの重い処理と同時に測ると大きくぶれる**ので、機械が空いているときに何度か交互に測る。
5. 大きさは `wasm-opt -O3`・`gzip -9`・`brotli -q 11` で測った。
6. PCM の一致は、描いた PCM のビット列のハッシュ (FNV-1a) を、ネイティブと wasm で比べた。

結果 (時間・速さの比は書かない):

- 全ジャンルの作曲と、組み込みのプラグインを静的にリンクした描画が、wasm32 (node の V8) で最後まで動いた。`.wasm` の import は 0 個。
- 速さ: node の上の 1 スレッドの描画は、ネイティブの 1 スレッドの描画と同じくらい。`+simd128` の版は少し速い。描画中の wasm のメモリは数十 MiB。
- PCM: Web 版とネイティブはビット単位では一致しない (5.5)。Web 版の SIMD の有無では一致。
- 静的リンクの手直し (2.4 の 3 つ) のほかに、Web 版のためにコードを変える必要は無かった (作曲・描画の道は wasm32 の std の範囲で動く)。

## 14. 未確認の点

- Firefox・Safari での wasm の速さ、スマートフォンでの速さとメモリの上限 (4.2・7 章)。
- `AudioContext` に 48 kHz を求めて受け付けられないときの動き (5.4)。
- 案 (b) (プラグインを個別に起動) の往復の重さ (3.1)。
- Web 版とネイティブの PCM の違いの原因 (5.5)。
- DJ のミキサー (`Dj`) を wasm で回したときの重さ (コンパイルは通る。動かしてはいない)。

## 15. 実装の記録 (issue #35、2026-12-19)

段 W1 (10 章) の中身。`apps/web-player` はまだ無い (#36)。

### 15.1 切り方

| どこ | 切り替え | 外れるもの・入るもの |
|---|---|---|
| `ibgm-core` | feature `static-builtin` (既定は無効) | 有効なら `src/wasm.rs` (wasmtime) の代わりに `src/wasm_static.rs` を `mod wasm` にする (`#[cfg_attr(…, path = …)]`)。組み込みのプラグインの crate (brake を除く全部) を rlib としてつなぎ、`register` を呼んで種類を作る。`plugins::read_dirs` はその種類を先頭に足し、`builtin/` の `.wasm` は読まず、第三者の `.wasm` はエラーにする |
| `ibgm-core` | `target_arch = "wasm32"` | wasmtime の依存を外す (`[target.'cfg(not(target_arch = "wasm32"))'.dependencies]`)。wasm32 で `static-builtin` が無ければ `compile_error!` で止める |
| `ibgm-sdk` | feature `static-builtin` (`ibgm-core` の同名の feature が有効にする) | `export_plugin!` が `ibgm_*` を公開しない。切り替えは sdk の中の補助のマクロ (`__exports_unless_static!`) で決まるので、プラグインの crate (`src/lib.rs`・`Cargo.toml`) には何も足さない |
| `ibgm-player` | feature `native-output` (既定で有効) | 外すと `engine`・`startup` と cpal・rtrb が外れ、`dj`・`stretch`・`view` だけになる |
| `ibgm-compose` | feature `static-builtin` (検査用) | `ibgm-core/static-builtin` を有効にして、`tests/static_builtin.rs` を流せるようにする (`required-features`) |
| `fm4`・`hardclip` | `crate-type = ["cdylib", "rlib"]` | ほかの組み込みと同じ形に。この変更で `cargo xtask wasm` の `fm4.wasm`・`hardclip.wasm` のバイト列は変わる (大きさは同じ。描いた PCM は 15.3) |

- 登録の一覧は `crates/core/src/wasm_static.rs` の `BUILTIN` の 1 か所 (と、`Cargo.toml` の feature の依存)。`plugins::tests::static_builtin_lists_all`
  (ふだんのビルドで流れる) が、`plugins-src/builtin/` の brake 以外のフォルダが両方に載っているかを見る。新しい組み込みを足したら両方に足す。
- **feature の統合に気をつける**: feature は足し算で統合される。ネイティブのアプリやテストが `static-builtin` を有効にすると、wasmtime の代わりに静的な構成になる
  (有効なら静的な構成が勝つ。ネイティブで静的な構成を検査できるようにするため)。いまワークスペースで有効にするものは無い (`cargo tree -e features -i ibgm-core` に出ない)。
  Web 版の crate (#36) は、`ibgm-core` の `static-builtin` を **`[target.'cfg(target_arch = "wasm32")'.dependencies]` から**有効にする
  (resolver 2 以降は、ビルドしていない target の依存の feature を統合しないので、ルートの `cargo build` でネイティブの本体に漏れない)。
- `cargo xtask wasm` (プラグインの crate だけを wasm32 でビルド) には `ibgm-core` が入らないので、sdk の `static-builtin` は有効にならない
  (`cargo tree --target wasm32-unknown-unknown -e features -i ibgm-sdk -p <プラグイン>` で確かめた)。
- issue #37 (std / no_std) との重なり: 静的な構成か wasmtime か (プラグインの出どころ) と、std か no_std か (スレッド・ファイル・時計) は別の軸として切った。
  #37 で `std` を足すときは、wasmtime の依存と `plugins.rs` のファイルの読み込み・`engine`・`startup` を `std` の下に入れるだけで、ここで作った feature はそのまま使える。
- wasmtime を feature (`wasmtime`、既定で有効) にするのはやめた: ほかのクレートが既定の feature で依存するので、ネイティブでは外せず、wasm32 では target で外れるため。

### 15.2 ビルドと検査のコマンド

```sh
# wasm32 (core・compose・player の dj と stretch)
cargo build --release --target wasm32-unknown-unknown -p ibgm-core -p ibgm-compose -p ibgm-player \
    --no-default-features --features ibgm-core/static-builtin
# ネイティブの静的な構成で 1 曲を作曲して描く (j-core。NaN が無い・無音でない・本体が名前で引く組み込みが揃う)
cargo test --release -p ibgm-compose --features static-builtin --test static_builtin
```

### 15.3 確かめたこと・確かめていないこと

- 上の wasm32 のビルドが通る。wasmtime・cpal・rtrb は依存に入らない (`cargo tree --target wasm32-unknown-unknown …`)。
- 試しの cdylib (リポジトリの外。`ibgm-core` に `static-builtin`、`ibgm-player` は既定の feature なし) を wasm32 でリンクでき (`duplicate symbol` なし)、
  node で j-core・種 1 を作曲 → 描画して無音でなかった。`.wasm` の import は 0 個、`ibgm_*` の export は `ibgm_builtin_genres` だけ (プラグインの `ibgm_*` は出ない)。
- 上の `static_builtin` の検査が通る。
- ネイティブの既定のビルド: `scripts/baseline.sh compare` が一致。`fm4`・`hardclip` の `.wasm` のバイト列の変化で描いた PCM が変わらないことは、j-core・euphoric を描いて比べた。
- `render::default_threads()` は wasm32 では 1 (`available_parallelism` がエラー → 1)。`render::render` は 1 スレッドで描く (`Graph::set_threads` は 1 以下でスレッドを起動しない)。
- 確かめていない: ブラウザの上での動き、`Dj` を wasm32 で回すこと (コンパイルだけ)、静的な構成で `ibgm-core` 自身の検査 (`wasm.rs` の検査は wasmtime 前提なので外れる)。

## 16. 実装の記録 (issue #36、2026-12-19)

段 W2〜W4 (10 章) の中身。決定 (ユーザー): 1 つの `.wasm` (static-builtin)、wasm-bindgen・バンドラなし、Worker 1 つの単スレッド、
SharedArrayBuffer なし、simd128、生成物は `target/web-player/`・コマンドは `cargo xtask web`、シードの入力なし、波形は OffscreenCanvas の
Worker で (外せる形)、保存は音量とジャンルの選択だけ。画面は**デスクトップ版 (apps/player の GUI) と同じ並び**にし、Web 版に無い機能の部品は
同じ場所に無効の見た目で残す。

### 16.1 構成

```
メインスレッド (player.js)        画面だけ。重い処理をしない
  ├─ Worker (worker.js)          infinity-bgm.wasm: 作曲・描画・Dj のミキサー (1 スレッド)
  │     ├─ MessagePort ──────→ AudioWorklet (worklet.js): 送られた PCM の塊を順に出す。音量・一時停止のフェード
  │     └─ MessagePort ──────→ 波形の Worker (wave.js): OffscreenCanvas に 2 デッキの波形を描く
  └─ 状態 (約 10 回 / 秒) ←── Worker
```

| ファイル (apps/web-player/) | 中身 |
|---|---|
| `Cargo.toml` | crate `infinity-bgm-web` (cdylib)。依存は `[target.'cfg(target_arch = "wasm32")'.dependencies]` だけ (`ibgm-core` の `static-builtin`、`ibgm-player` は既定の feature なし)。ネイティブでは空の crate になり、ルートの `cargo build`・`cargo test` に影響しない |
| `src/lib.rs` | 素の `extern "C"` の export: `init`・`inbuf`・`out_len`・`genres`・`set_options`・`restore`・`work`・`progress`・`need_in`・`mix`・`skip`・`seek`・`status`・`wave`・`wave_len`・`wave_marks`・`sample_rate`。import は 0 個 |
| `web/index.html`・`style.css`・`player.js` | 画面 (16.4) |
| `web/worker.js` | wasm を読み、描画とミキサーの番を回す (16.2) |
| `web/worklet.js` | AudioWorkletProcessor |
| `web/wave.js` | 波形の Worker |
| `check.mjs` | node での確かめ (16.6) |

`crates/xtask` に `cargo xtask web` を足した。core・player・compose の中身は変えていない (Web 版に要る口は既存の公開の API で足りた)。

### 16.2 流れ (ネイティブの再生エンジンの考え方をそのまま)

- 次の曲: `Dj::needs_next` なら `Dj::next_link` で繋ぎの区分を決め、前の曲の `After` に区分を入れて `Endless::next` で作曲 (ネイティブの `ui::supplier` と同じ)。
  `Renderer::render_block` で少しずつ描き、描き終えたら `Song::new` → `Dj::push`。持つのは再生中 + 次の 2 曲と描きかけの 1 曲 (ネイティブと同じ)。
- ミキサー: AudioWorklet に先行して送ってある量が 1 秒 (`LEAD`) を切ったら、1024 フレームずつ `Dj::process` で作って送る (転送)。
  AudioWorklet は塊を出し終えるたびに知らせ、Worker はそれを合図に補う (タイマーに頼らない)。
- 描画の番: 合間に `work` を呼ぶ。1 区切りは約 20 ms に収まるよう区切りの長さを測りながら変える (ミキサーの番を遅らせない)。
  速さはネイティブの `render_duty` と同じ: 次の曲が要る時刻 − 15 秒を 1.5 で割った時間で描き終えるペースに落とし (下限 15 %)、間に合わなければ全速。
- 描画が再生に追いつかないとき: ネイティブと同じく `Dj` が今の曲のミックスアウト位置からループで延長して待つ (音は途切れない。「次の曲」のカードに「ループで延長中」)。
- 鳴り始めるまで: ページを開いた時点で Worker が 1 曲目の作曲と描画を全速で始める (音を出さないので自動再生の制限を受けない)。
  1 曲目は描き終えるまで鳴らせない (`Dj` は描き終えた曲だけを扱う)。待つ間は「次の曲」のカードに「レンダリング中 NN%」とゲージ。
  再生ボタンはいつでも押せ、押したときに `AudioContext` (48 kHz を求める) と AudioWorklet を作る。
- シーク: A の全体波形のクリックで `Dj::seek_to` (ネイティブの Shift + クリックと同じ。約 30 ms のクロスフェード)。先行して送ってある分は
  AudioWorklet に捨てさせ、聞こえている位置から飛ぶ。範囲は描き終えた再生中の曲の頭〜次の繋ぎの 0.5 秒手前。繋ぎの最中・スキップの予定があるときは
  「つなぎ中・スキップ待ちはシークできません」と出して飛ばない。
- 表示の位置: ミキサーの塊ごとにデッキの状態 (`Dj::view`) を記録し、先行して送ってある分を差し引いた「聞こえている」位置を引く (ネイティブの `heard` と同じ)。
  AudioWorklet より先 (ブラウザ・OS・機器) の遅延は差し引いていない。
- タブが裏に回ったとき: AudioWorklet は回り続け、ミキサーは AudioWorklet の知らせで回るので音は続く。描画の休み (`setTimeout`) は Worker なので、
  ページのタイマーほど遅らされない見込み (遅れても余裕 15 秒の中で全速に切り替わる)。波形の Worker は `requestAnimationFrame` が止まるので描かない。
- パニック: wasm は止まる (unreachable)。理由は残らない (`-Cpanic=immediate-abort`。19 章)。Worker は `WebAssembly.RuntimeError` を受けたら、下端の赤い行に「予期しないエラーで止まりました。ページを再読み込みしてください」と出す。止まった後は鳴らない (ページの再読み込みで戻る)。理由を見たいときは、ネイティブで同じジャンル・シードを作曲・描画する。

### 16.3 ビルドとコピー

```sh
cargo xtask web          # target/web-player/ にコピーすべきファイルだけ
```

- wasm32 + `-C target-feature=+simd128` で `target/web-build` に組む (プラグインの `cargo xtask wasm` と RUSTFLAGS が違うので、作り直しを繰り返さないよう別のフォルダ)。
  profile は Web 版専用の `web` (19 章)。
- `wasm-opt` が入っていれば `-Oz` を掛ける (無い・失敗したらそのまま写す)。
- 生成物: `index.html`・`style.css`・`player.js`・`worker.js`・`worklet.js`・`wave.js`・`infinity-bgm.wasm`・`LICENSES.txt`
  (`.wasm` に入るほかの crate の名前・版・ライセンスの一覧と、本体の許諾文 2 つ)。
- 読み込みはすべて相対パスで、`?v=<中身のハッシュ>` を付ける (サイトのキャッシュの設定に頼らない。`__VERSION__` を xtask が置き換える)。
  `.wasm` は `fetch` → `WebAssembly.instantiate` で読むので、サーバーの MIME (`application/wasm`) に頼らない。`.js` は JavaScript の MIME で配られる前提。
- コピー: `target/web-player/` の中身をサイトの好きなフォルダ (サブディレクトリでよい) に写すだけ。COOP/COEP のヘッダは要らない。
- 手元で開く: `cargo web` (17 章)。`python3 -m http.server -d target/web-player 8000` → `http://localhost:8000/` でもよい (`file://` では Worker が読めない)。
- 作り直しは別の場所 (`target/web-player.new`) に作ってから入れ替える (配信中に欠けたファイルを返さないため。無いのは 2 つの rename の間だけ)。

### 16.4 画面 (デスクトップ版との対応)

上から デスクトップ版と同じ: 波形 (見出しの三角で畳む) → A「再生中」・B「次の曲」のカード → 操作のカード 4 枚 → エラーの赤い行。
色・余白・文言は `apps/player/src/ui.rs` の値から取り (色はテーマの表、文字の大きさは 18 章)、曲の行・つなぎの行はデスクトップ版と同じ関数 (`crates/player/src/view.rs` の `track_status`・`next_foot`) で作る。
窓の幅の境目もデスクトップ版と同じ (720 未満で A・B を縦に、940 未満で操作のカードを 2 枚ずつ、476 未満で 1 枚ずつ)。

| 部品 | Web 版 |
|---|---|
| 波形 (拡大 A/B・全体 A/B) | 同じ (縮尺 790 px = 14 秒、青・橙・拍・小節・セクション・CUE・再生ヘッド・A/B の札)。描くのは波形の Worker、30 Hz |
| メーター (L/R) | 同じ (peak・RMS、-60〜0 dB、50 ms ごと、色はテーマの表)。測るのは AudioWorklet (音量の後) |
| テーマ (システムの設定の「設定…」) | 同じ (システムに従う / ライト / ダーク、既定はダーク)。保存はこのブラウザ |
| 「?」・ジャンルのタグの説明の吹き出し | 同じ (押すと開く。外側・もう一度・Esc で閉じる。色はテーマの ui.tooltip) |
| 次の曲の操作: 作り直す・つなぎ方 | 同じ (つなぎの最中は作り直せない)。つなぎ方はこのブラウザに保存する |
| A の全体波形のクリック | シーク (デスクトップ版は Shift + クリック。Web 版は Shift なし) |
| 再生 / 一時停止・スキップ・音量 | 使える |
| ジャンル… (ダイアログ)・明るさ (スライダー + おまかせ) | 使える。ダイアログのプリセットの行は無い (保存はジャンルの選択だけの決定) |
| 無効の見た目で残したもの (乗せる・フォーカスで「Web 版では使えません」の吹き出し) | 停止、ミュート、譜面を開く…、キュー、「設定…」の出力 (選択・再列挙) と表示タイミング (スライダー)。カードの「出力」「表示タイミング」の行は固定の文 |
| 無いもの | スペース + ドラッグ (つかんで動かす)、M キー、ジャンルのダイアログのプリセット、高さが低い窓の詰めた構成と横長の帯 (Web 版は縦にスクロール)、xrun の回数 |

- OffscreenCanvas が無いブラウザでは波形を描かず、A の全体波形の場所に位置だけの帯を出す (シークはできる)。見出しで畳むと波形の Worker を止める (畳んだ状態は保存しない)。

### 16.5 確かめたこと・確かめていないこと

- node (`node apps/web-player/check.mjs`): import 0 個、読み込みが終わる前の操作が捨てられないこと、全ジャンルの一覧、j-core を作曲 → 描画 → `Dj` で鳴らして NaN なし・無音でない、
  波形と目盛りが取れる、シークで位置が進む、スキップで 2 曲目へ繋がる。
- Chrome (macOS、最新版、手元の静的サーバーでサブディレクトリに置いて): コンソールにエラーなし、再生で鳴り始め、AudioWorklet の不足 (アンダーラン) 0、
  2 デッキの波形が描かれる、A の全体波形のクリックでシーク、ジャンルの選択が localStorage に残る、スキップで次の曲へ繋がる (エコーアウト。繋ぎの間も B の波形・「つなぎ: … 進行中」が出る)。
  デスクトップ版の `docs/gui.png` と並べて見比べた (違いは 16.4 の表)。
- 確かめていない: Firefox・Safari (道具が無い)、スマートフォン・狭い窓の並び (CSS の境目だけ書いた)、48 kHz を受け付けない環境、長時間の連続再生、タブを裏に回したときの実際の動き、
  遅い機械での途切れ、メモリの上限。

### 16.6 既知の制限

- 1 曲目は描き終えるまで鳴らない (待つ時間は機械と曲の長さしだい)。
- シークできるのは再生中の曲の、描き終えた範囲の中だけ (次の曲・前の曲へは行けない)。
- 1 曲 5 分で PCM が約 115 MB。再生中 + 次 + 描きかけで数百 MB の wasm のメモリを使う (7 章)。
- 表示の位置はブラウザより先の出力の遅延を含まない (表示がわずかに早い)。

## 17. 手元で配って作り直す `cargo web` (2026-12-19)

```sh
cargo web                       # ビルド → http://127.0.0.1:8000/ で配る → 10 分ごとに上流を確認し、変わったら作り直す
cargo web --port 8080 --interval 5 --upstream origin/main
```

- 中身は `cargo xtask serve` (`crates/xtask/src/serve.rs`)。依存は std だけ (`TcpListener`、接続ごとにスレッド)。待ち受けは `127.0.0.1` だけ。
  配るのは `target/web-player/` の静的ファイル (GET だけ。`.wasm` は `application/wasm`、`.js` は `text/javascript`。`..` などパスの外へ出るものは 403)。
  `Cache-Control: no-store`。`cargo xtask web` (ビルドだけ) はそのまま。
- 作り直しは `cargo live` の監視 (`live.rs` の `Live`) をそのまま使う: 起動の直後と `--interval` 分ごと (端末で `r` + Enter でいますぐ) に
  上流 (`--upstream`、既定 `@{u}`) を `git fetch` し、早送りで取り込めたらビルドする。違いはビルドが `cargo xtask web` と同じもの (動いている xtask を呼ぶ) で、
  アプリを起動し直さないことだけ (`Live::run_app = false`)。**手元のファイルを書き換えただけでは作り直さない** (上流の更新が対象。手で作り直すなら別の端末で `cargo xtask web`。配信中のページはそれも拾う)。
- 再読み込み (hot reload): 開発用サーバは `/__version` でいまの版 (`index.html` の `?v=` のハッシュ) を返し、`index.html` を返すときだけ小さなスクリプトを
  `</body>` の前に差し込む。**生成物 (`target/web-player/`) には入らない** (テスト `serve::tests::built_site_has_no_dev_hooks`)。
  - スクリプトは 1 秒ごとに `/__version` を見る。版が変わっても**すぐには読み込み直さない**: 再生中なら曲の切れ目 (次の曲へのつなぎが終わった所。スキップでも) まで待つ。
    止まっていれば (止めたら) その場で読み込み直す。
  - 読み込み直す直前に、続きに要るものを sessionStorage の `infinity-bgm/hot-reload` に保存し、開き直したらそれを読んで消す (1 回きり):
    いま鳴っている曲 (切れ目の直後なので、始まったばかりの次の曲) のジャンルとシード、明るさの設定、再生中か、音量、ジャンルの選択。
    曲は同じジャンル・シード・明るさで作り直して最初に鳴らす (頭から。描き終えるまでは鳴らない)。前の曲に合わせたテンポ・キーの合わせ込みは引き継がない。
  - ページの側 (player.js) に足したのは `globalThis.infinityBgm` の小さな口だけ: `restore` (開き直したときの続き。1 回だけ読む)・`state()`・`isPlaying()`・
    `onBoundary` (曲の切れ目で呼ぶ)。wasm の側は `restore` (ジャンルとシードを指定して最初の曲を作る。画面には出さない) と、status の `a.id`・`a.seed`・`done`。
    サイトに置いたページではこの口を誰も使わないので、ふだん手で開き直したときは今までどおり音量とジャンルの選択だけが戻る。
- 自動再生: 再生中に読み込み直したら、開き直したページは続けて鳴らそうとする。ブラウザが操作なしの再生を止めたら (`AudioContext` が動かない)、
  止まった状態に戻して待つ (曲は用意してあり、再生ボタン 1 回で続く)。Chrome で確かめた結果:
  そのタブで一度でもページを操作していれば (再生ボタンを押していれば)、読み込み直したあとも続けて鳴った。
  操作の無いタブでは止められ、止まった状態で待ち、再生ボタン 1 回で続いた。Firefox・Safari は未確認。
- 制限: 入れ替え (2 つの rename) の瞬間にちょうど来た要求は 404 になりうる。Windows では配っているファイルを開いている瞬間に入れ替えると rename に失敗しうる
  (そのときはビルドの失敗として次の確認で作り直す)。

## 18. テーマ・次の曲の操作・ジャンルの説明・吹き出し・文字の大きさ・メーター (2026-12-19)

デスクトップ版と同じ機能を同じ配置で足した (issue #36 の続き)。

- **テーマ**: 色は `web/style.css` のカスタムプロパティだけが持ち、`light-dark(ライト, ダーク)` でデスクトップ版の色の表 (`apps/player/src/theme.rs`、`docs/gui.md` の「テーマ」) を写す。
  `<html data-theme>` が無い・`dark` = ダーク (既定)、`light`、`system` (= `color-scheme: light dark`。OS の設定に従い、動いている間の変更にも CSS がそのまま追従)。
  選択は localStorage に保存し、`index.html` の `<head>` の小さなスクリプトが最初の描画の前に `data-theme` を付ける (別のテーマが一瞬見えない)。
  波形の Worker (`wave.js`) には、`player.js` がいまのテーマで解決した色を読んで渡す (テーマを変えたとき・OS の設定が変わったときに渡し直す)。
  `check.mjs` が `docs/gui.md` の表と `style.css` の値が同じかを確かめる (Web 版に無い部品の色 `seek_hover`・`danger` だけは無くてよい)。
- **ダークで変えた色** (デスクトップ版の値に合わせた): 文字 `#e6edf3` → `#f0f6fc`、薄い文字 `#8b949e` → `#9198a1`、カードの枠 `#30363d` → `#3d444d`、ボタンの乗せたとき `#2a313c` → `#262c36` (枠は `#656c76`)、
  無効の部品 (半透明 → 地 `#212830`・文字 `#656c76`)、押してあるジャンルのトグル (アクセントの塗り → 地 `#172f4f`・枠 `#1f6feb`・文字 `#4493f8`)、ジャンルのタグ (地 `#212830`)、ダイアログの地 `#151b23` → `#2a313c`・後ろ `rgba(0,0,0,.5)` → `#010409a6`、
  「?」の吹き出し (白地 `#e6edf3` に黒い文字 → `#3d444d` に `#f0f6fc`)。波形・メーターの色は前と同じ。
- **次の曲の操作**: 作り直す (`regenerate` → `Dj::drop_next`、描きかけなら捨てる) と つなぎ方 (`transitions`・`set_transition` → `Dj::set_transition`)。押せる条件は `status` の `regen` (曲があり、つなぎの最中でない。デスクトップ版と同じ)。
  つなぎ方は名前で localStorage に保存する (無くなった種類は自動に戻す)。
- **ジャンルの説明**: A・B のカードのジャンルのタグを押すと、`GenreDef::blurb` の文 (`genres` の `blurb`) を吹き出しで出す。タグはボタンなのでキーボードでも開ける。
- **吹き出し**: 「?」・ジャンルのタグ (押す) と「Web 版では使えません」(無効の部品を包む `.tip` に乗せる・フォーカス) を同じ見た目 (ui.tooltip / ui.on_tooltip) で出す。ブラウザの `title` は使わない。下に出し、入らなければ上に出す。
- **文字の大きさ**: `font-size` はすべて rem (ルートはブラウザの設定のまま)。デスクトップ版の px を 13 で割る (本文 13 px = 1rem。見出し 11・曲名 15・薄い文字 12・ダイアログの題 14)。文字の入る欄の幅は em、線・枠・角・余白・アイコン・波形とメーターの寸法は px。
  波形の中の文字 (A/B・CUE の札) も同じ比で大きくする。
- **メーター**: AudioWorklet が出力へ書いた音 (音量の後) の peak・RMS を L/R 別に 50 ms ごとに測って画面へ送り、画面は次の描画で高さを変える (デスクトップ版の `meter_unit`: -60〜0 dB、1/200 刻み、落ち方は 50 ms ごとの値をそのまま)。
  波形を畳んでいる・タブが裏のときは測るのも描くのも止める。
- **音切れの数え方を直した**: 1 曲目が届く前 (描画待ち) に再生ボタンを押すと、その待ちの間を AudioWorklet が音切れに数え、最初の塊が届いたときにまとめて足していた。最初の塊が届くまでは数えない。

確かめたこと (Chrome、macOS): ダーク・ライト・システム (OS がダークの側) の画面をデスクトップ版の `docs/gui.png` と並べて見た、吹き出し (「?」・ジャンルの説明・「Web 版では使えません」) の色がテーマで切り替わる、
作り直す (描画中の次の曲が別の曲になる)、つなぎ方の固定 (エコーアウト。つなぎの最中は作り直すが押せない)、メーターが振れる・畳むと止まる、ルートの文字を 20 px にして幅 400・600・900 でカードからはみ出さない、コンソールにエラーなし、音切れ 0。
確かめていない: Firefox・Safari、システムに従うで OS の設定をライトに変えたときの追従 (OS の設定を変えていない)、`::backdrop` にカスタムプロパティが届かない古いブラウザ。

## 19. `.wasm` の大きさ (2026-12-19)

目標 (ユーザー): **圧縮前のファイルそのもので 1 MB 以内**。結論: **作りを変えずに届く手は無い**。ユーザーの決定で「作りを変えずに届く下限まで」削り、
4,290,407 → **1,868,351 バイト** (brotli 603,906) にした (速さ・音は同じ)。手は 4 つ: profile web (19.2 の段 2)、作曲が YAML を読まない (段 3)、
nightly の build-std と immediate-abort (段 4)、ibgm-core の描画でない関数を大きさ優先 (段 5)。ジャンルを全部外しても 1.5 MB 前後が残る。

`cargo xtask web` は、wasm-opt のあとの `.wasm` が 2,000,000 バイト (`crates/xtask/src/main.rs` の `WASM_SIZE_LIMIT`) を超えると警告を出す
(ビルドは失敗させない。wasm-opt が無いときは出さない)。出たら 19.5 の測り方で何が増えたかを見る。

### 19.1 内訳

`twiggy top` (wasm-opt の前の `.wasm` は関数名が残る) の関数を名前で振り分けた。単位 KB、wasm-opt の前の大きさ (`-Oz` の後はおおむね 9 割)。
汎用の関数の単相化は、型の引数に出てくる最初の自前の crate に数える (`BTreeMap<String, Clip>::insert` は ibgm_core)。

| 中身 | 前 (release) | profile web | YAML なし + build-std (試し) | いま (段 5) |
|---|---|---|---|---|
| YAML・serde (serde-saphyr・granit-parser・annotate-snippets と、型ごとの Deserialize) | 1,431 | 702 | 0 | 0 |
| 作曲 (ibgm-compose・ibgm-compose-std) | 988 | 576 | 487 | 493 |
| ibgm-core (譜面・下書き・グラフ・描画) | 645 | 495 | 476 | 368 |
| データ (data 節: パターンの文字列・曲名の語彙・表・エラーの文言) | 455 | 391 | 298 | 302 |
| ジャンル 30 個 (genre-*) | 422 | 336 | 289 | 324 |
| 標準ライブラリ (alloc・core・std・malloc。汎用のコンテナの単相化) | 396 | 278 | 193 | 199 |
| 組み込みプラグイン (plugins-src/builtin) | 196 | 245 | 213 | 213 |
| DSP の部品 (dsp・osc・sdk・xover・limiter・transitions) | 87 | 54 | 48 | 48 |
| 標準ライブラリ: fmt・panic・浮動小数点の書式 | 76 | 63 | 30 | 30 |
| ibgm-player (Dj) | 43 | 40 | 16 | 17 |
| infinity-bgm-web | 25 | 35 | 38 | 35 |
| (関数名の節。wasm-opt で消える) | 795 | 667 | 403 | 417 |

- 「いま」はジャンルが増えた後 (melodic-dubstep のグロウルベースなど) の main に 3 つの手を足したもの。

- YAML の 702 KB (いま) の中身: 型ごとの Deserialize の単相化 440、字句・構文 168、エラーの文言の整形 (annotate-snippets) 67、書き出し 25。
- 実行中に YAML を読むのは作曲の 5 か所だけ: `compose-std` の `parts/fm.rs` の `fm` (`{type: fm4, …}` を `Instrument` に)、`parts/rawstyle.rs` の
  `hardclip`・`hardclip_os`、`genres/hard-techno` と `genres/electro-house` の `hardclip` (`FxSpec` に)。この 5 つのせいで、`Instrument`・`FxSpec`・`Track` の
  Deserialize と YAML の読み手がまるごと入る。ほかに、ファイルを読む `plugins::parse` (core)・`genre/data.rs` (compose-std) も入るが、Web 版ではファイルが無いので通らない。
- 組み込みプラグインがいまの方が大きいのは、lto で描画の関数がプラグインの中へ展開されるため (速さはそのまま)。

### 19.2 段階ごとの大きさ

大きさはバイト。gzip は `gzip -9`、brotli は `brotli -q 11`。「速さ」は下の測り方で前 (release) と比べた判断。音は PCM のハッシュで比べ、どの段も同じだった。

| 段 | 手 | そのまま | gzip | brotli | 速さ | 失うもの |
|---|---|---|---|---|---|---|
| 0 | 前: release (opt-level 3、lto なし) + `wasm-opt -O3` | 4,290,407 | 1,547,882 | 1,091,053 | (基準) | — |
| 2 | lto = "fat"・codegen-units = 1 だけ | 4,353,726 | 1,554,713 | 1,078,747 | 同じ | — (小さくならない) |
| 2 | 全部 opt-level "s" | 2,994,695 | 1,151,590 | 859,766 | 遅い | 速さ |
| 2 | 全部 opt-level "z" + `-Oz` | 2,582,534 | 1,021,488 | 781,922 | 遅い | 速さ |
| 2 | "z" で、リンクする crate (infinity-bgm-web) だけ 3 にしない | 2,819,350 | 1,100,069 | 837,294 | 少し遅い | 速さ |
| **2** | **採用: profile web (外部の crate・作曲・ジャンルは "z"、ほかとリンクする crate は 3、lto fat) + `-Oz`** | **2,899,229** | **1,127,217** | **856,272** | **同じ** | **—** |
| 2 | + `wasm-opt --converge`・`--merge-similar-functions` | ±3 KB | | | 同じ | — |
| 2 | + nightly の `-Z build-std=std,panic_abort` + `optimize_for_size` | 2,706,034 | 1,063,462 | 818,914 | 同じ | 安定版で組めない |
| 2 | + panic = immediate-abort (`-Zunstable-options -Cpanic=immediate-abort`) | 2,635,704 | 1,024,666 | 788,395 | 同じ | パニックの理由 (画面の赤い行) |
| 3 | YAML をやめる (試し: 上の 5 か所を外して測った。採用の profile の上で) | 2,140,327 | 853,135 | 664,962 | 同じ見込み (YAML は作曲の一瞬だけ) | — (書き換えが要る) |
| 3 | YAML をやめる + build-std + immediate-abort | 1,926,366 | 768,933 | 607,793 | 同じ (YAML の要らない deep-house で確かめた) | 上の 2 つ |
| | **以下は採用した段 (2026-12-19 の 2 回目。main がグロウルベースの分だけ大きくなった後に測り直し)** | | | | | |
| 2 | 採用: profile web (main、67871756) | 2,906,108 | 1,130,466 | 859,216 | (基準) | — |
| **3** | **作曲が YAML を読まない** (下の 19.3) | **2,202,856** | **874,880** | **679,052** | **同じ** | **—** |
| **4** | **+ nightly の build-std + optimize_for_size + immediate-abort** | **1,981,066** | **788,276** | **621,297** | **同じ** | **パニックの理由** |
| **5** | **+ ibgm-core の描画でない関数を `#[optimize(size)]`** | **1,868,351** | **761,766** | **603,906** | **同じ** | **—** |

- opt-level の効き方: 作曲 (1 曲に一瞬) は "z" でも速さが変わらない。時間のほとんどは描画 (ibgm-core・プラグイン・DSP) で、ここを "s"・"z" にすると遅くなる。
  lto の最適化の水準はリンクする crate (infinity-bgm-web) のものになるので、それを "z" にすると、描画の crate が 3 でも遅くなる。
- `panic = "abort"`: wasm32-unknown-unknown は初めから abort なので、足しても変わらない。`strip`: wasm-opt が名前の節を落とすので要らない。
- nightly の build-std: このリポジトリの nightly (rust-src あり) で組めた。採るとビルドに nightly と rust-src が要り、`panic_immediate_abort` は今の nightly では
  feature ではなく panic の方式 (`-Cpanic=immediate-abort`) になっている (古い書き方はエラー)。immediate-abort はパニックの文言を捨てるので、Web 版の「パニックの理由を赤い行に出す」が空になる。

### 19.3 採った手・採らなかった手

- 採った: profile web (ルートの `Cargo.toml`)、ジャンルの crate を "z" にする `--config` (`cargo xtask web` が `crates/genres/` から足す)、`wasm-opt -Oz`。
  ネイティブの release・dev は変わらない (`cargo +nightly build -Z unstable-options --unit-graph [--release]` の出力が前後で同じ)。
- 採った (段 3): 作曲が YAML を読まない。実行中に YAML を読んでいたのは作曲の 6 か所 (`parts/fm.rs` の `fm`、`parts/rawstyle.rs` の `hardclip`・`hardclip_os`、
  `parts/growl.rs` の `ott`、hard-techno と electro-house の `hardclip`)。core の `FxSpec::plugin`・`Instrument::plugin` (値の並びから。書いていない項目は既定値)
  で組み立てる。`fm` は書き方 (`名前: 値` の並び) をそのままに平らに区切って読む (数は YAML と同じく f64 で読んで f32 に)。ネイティブも同じ道。
  **これだけで YAML の読み手・書き手と Deserialize の単相化は Web 版から全部消えた** (lto で、呼ばれない `plugins::parse`・`genre/data.rs`・譜面の読み書きは落ちる)。
  そのため cfg や feature で外すコードは足していない (確かめ方: `twiggy top` の出力に `serde`・`saphyr`・`granit` の関数が無い。
  名前の節の `…Cs…_12serde_saphyr` は、標準の汎用の関数を最初に単相化した crate の印で、YAML のコードではない)。
- 採った (段 4): ツールチェーンを日付で固定した nightly にし (`rust-toolchain.toml`。docs/development.md)、`cargo xtask web` だけ
  `-Zbuild-std=std,panic_abort -Zbuild-std-features=optimize_for_size` と `-Zunstable-options -Cpanic=immediate-abort`。デスクトップ版・CLI は nightly でコンパイルするだけで、
  `scripts/baseline.sh compare` は stable の main の基準と一致 (組み込みプラグインの `.wasm` を nightly で作り直した後も一致)。
  パニックの理由は残らないので、Web 版は hook と `panic_msg`・`panic_len` をやめ、Worker が `WebAssembly.RuntimeError` を「予期しないエラーで止まりました。ページを再読み込みしてください」と出す (16 章)。
- 採った (段 5): ibgm-core の描画でない関数 (譜面の組み立て・配線・下ろし、音源の作成、文字列の読み) に `#[cfg_attr(target_arch = "wasm32", optimize(size))]`
  (1.101 で安定化。モジュールには付けられないので関数ごと)。1 曲に 1 回の処理なので速さは同じ。Web 版の `status` などにも付けた (−5 KB)。
- 採らなかった (速さ): 全部 "s"・"z"、ibgm-core を "z"。
- 効き目が小さいので入れない: wasm-opt の追加の引数、`Debug`・書式化を外す (fmt の全部で 30〜60 KB で、パニックの文言・画面の文字列が使っている)。

### 19.4 1 MB に届くか

いま 1.87 MB (作りを変えない手を全部足した)。残りは作曲 (compose-std)・ibgm-core・ジャンル・データ・プラグイン・標準ライブラリで、どれも Web 版に要る。
見積もり (wasm-opt の後):

| 案 (作りを変える) | 減る見込み | 代償 |
|---|---|---|
| ibgm-core の描画でない関数に `#[optimize(size)]` を広げる (いまは大きい関数 16 個。汎用の単相化には効かない) | 10〜30 KB | 関数ごとに描画で呼ばれないか確かめる |
| データ (302 KB) のエラーの文言・曲名の語彙を削る | 30〜80 KB | エラーの読みやすさ・曲名のばらつき |
| ジャンルの定義をデータ (表) にして処理を共通にする | 150〜250 KB (ジャンルのコードの半分強と、重なるパターンの文字列) | 30 ジャンルの書き換え。音を変えずに移すのが難しい |
| ジャンル・音源を別の `.wasm` に分け、使うときに読む | 最初に読む分は減るが合計は増える | wasm32-unknown-unknown には動的リンクが無く、分けた `.wasm` はそれぞれ作曲・core の使う部分を抱える (1 つ 0.6 MB 以上の見込み) |
| ジャンルを全部外す (試算) | 約 400 KB | ジャンル (それでも 1.5 MB 前後) |

**作りを変えない手の下限は 1.87 MB** (いま)。上の案を重ねて 1.5 MB 前後。1 MB にするには、作曲・描画のエンジンそのものを小さく作り直すか、
Web 版の機能を大きく削る必要がある。配るときの大きさ (brotli) は、いま 604 KB。

### 19.5 測り方

```sh
cargo xtask web                                  # target/web-build/wasm32-unknown-unknown/web/infinity_bgm_web.wasm (名前あり) → target/web-player/infinity-bgm.wasm
twiggy top -n 100000 -f csv target/web-build/wasm32-unknown-unknown/web/infinity_bgm_web.wasm   # 関数ごとの大きさ (cargo install twiggy)
wasm-opt --metrics … ; gzip -9c F | wc -c ; brotli -c -q 11 F | wc -c
```

- 段ごとの試しは、`--config 'profile.release.package."<crate>".opt-level="z"'` などを `cargo build` に渡して別の `--target-dir` に組んだ (Cargo.toml を書き換えずに比べられる)。
- 速さ: 同じジャンル・シード (`restore`) で 1 曲を作曲 + 描画する時間を曲の長さで割った比を、j-core・euphoric・deep-house で比べる (`work` を描き終えるまで回す)。
  あわせて 60 秒ぶんの `mix` の出力のハッシュを比べる (音が同じか)。ほかの重い処理と同時に走らせると比が揺れるので、`scripts/heavy.sh` の順番待ちの中で、比べる版を続けて流す。
- 確かめたこと (1 回目): `node apps/web-player/check.mjs` が通る。3 曲の PCM のハッシュが前と同じ。描画の速さの比は前と同じ (揺れの範囲)。ブラウザでは確かめていない。
- 確かめたこと (2 回目、段 3〜5): `check.mjs` が通る。j-core・euphoric・deep-house と rawstyle・hard-techno・electro-house・melodic-dubstep・piano-house の PCM のハッシュが
  段 2 と同じ。速さの比は段 2 と同じ (揺れの範囲)。`score_digest` は不変、`scripts/baseline.sh compare` は stable の main の基準と一致。
  Chrome で 1 曲 (rawstyle) を鳴らしてコンソールにエラーが無い。パニックが `WebAssembly.RuntimeError` (`unreachable`) で届くことも確かめた。
