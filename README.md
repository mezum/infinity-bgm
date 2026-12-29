# infinity-bgm

止まらずに流れ続ける BGM を作るツール。ダンス系のジャンルの曲をアルゴリズムで 1 曲ずつ作曲し、その場で音にして、
DJ のように 2 台のデッキで次の曲へ繋いでいく。音は全て合成で、サンプル素材は使わない。

![GUI](docs/gui.png)

## 主な特徴

- 30 ジャンル (ハウス・テクノ・トランス・ベース系・ハードコア・レトロ系)。曲の構成 (展開) の雛形をジャンルごとに持つ
- 作曲 → 譜面 (YAML) → 48 kHz ステレオの PCM。同じジャンル・シード・オプションからは同じ曲になる
- 2 デッキの DJ ミキサー: 繋ぎ方はロングミックス・フィルター・エコーアウト・スクラッチなど。次の曲は前の曲のテンポ・キーに合わせて作り、音程を保ったままテンポを寄せる
- 曲の明るさを 5 段階 (とても暗い 〜 とても明るい) かおまかせで選べる
- 再生した曲は譜面で残る。手で編集して音にし直せる
- 音源・エフェクトは WASM のプラグインで、起動時に `plugins/` から読む (第三者のプラグインも同じ手順)
- GUI (macOS・Windows。実行ファイル `infinity-bgm`) と CLI (`infinity-bgm-cli`)

## ダウンロードして使う

[Releases](../../releases) から OS に合うものを落として展開し、フォルダの中の `infinity-bgm` (Windows は `infinity-bgm.exe`) を起動する
(GUI。CLI は同じフォルダの `infinity-bgm-cli`)。`plugins/` は実行ファイルの横に置いたまま、フォルダごと動かす。

- **Windows** (`windows-x86_64.zip`): 署名していないので、SmartScreen が出たら「詳細情報」→「実行」
- **macOS** (`macos-aarch64` は Apple Silicon、`macos-x86_64` は Intel): 署名・公証していないので、ブラウザで落としたものは「開けません」と止められる。
  展開したフォルダで一度だけ `xattr -dr com.apple.quarantine .` を流してから `./infinity-bgm` で起動する
- **Linux** (`linux-x86_64-cli.tar.gz`): **GUI なしの CLI 版** (`infinity-bgm-cli` だけ。`play`・`render`・`generate` など。下の「CLI」)。
  例: `./infinity-bgm-cli play --genre deep-house`。ALSA (`libasound2`) が要る

作り方とタグの打ち方は [docs/release.md](docs/release.md)。

## ソースからビルドして使う

必要なもの: Rust (日付で固定した nightly。`rust-toolchain.toml` があるので rustup なら自動で入る)。Linux では `libasound2-dev`・`pkg-config` も要る
(Linux は GUI を作らないので CLI だけ: `cargo build --release -p infinity-bgm-cli`。[docs/release.md](docs/release.md) の「OS ごとの注意」)。

```sh
cargo build --release      # GUI は target/release/infinity-bgm、CLI は target/release/infinity-bgm-cli
cargo xtask plugins        # 最初に 1 回: 組み込みの音源・エフェクト (plugins/) を target/release・target/debug の横に置く
cargo run-gui              # GUI を起動 (cargo run --release -p infinity-bgm の別名)
```

**必ず `--release` でビルドする**。デバッグビルドは描画がとても遅い (起動すると警告が出る)。

リポジトリ直下で起動すると `plugins/` はカレントディレクトリから読む。別の場所から `target/release/` の実行ファイルを起動するときは、
先に `cargo xtask plugins` を流しておく。配る形 (実行ファイル + 横の `plugins/`) は `cargo xtask dist` で `target/dist/` に作れる。
探す場所の順と `--plugin-dir` は [docs/development.md](docs/development.md) の「組み込みの音源・エフェクトの場所」。

### Web 版

`cargo xtask web` で、作曲・描画・再生をすべてブラウザで行う静的なページが `target/web-player/` にできる (wasm-opt があれば使う)。
中身をそのままサイトの好きなフォルダへ写せば動く (サーバーの設定は要らない)。手元で開くには `cargo web` (ビルドして `http://127.0.0.1:8000/` で配り、
`cargo live` と同じく上流の更新を取り込んで作り直す。開いているページは曲の切れ目で読み込み直して続きから鳴らす)。
作りと制限は [docs/web_player.md](docs/web_player.md) の 16・17 章。

### GUI

```sh
./target/release/infinity-bgm                              # GUI を開く (再生ボタンで無限再生を始める)
./target/release/infinity-bgm --volume 0.3 --genre deep-house,uplifting
./target/release/infinity-bgm --size 900x260               # 横長の帯の窓で
./target/release/infinity-bgm --resume                     # 前回の曲の続きから
```

画面は上から、波形とメーター → 再生中 (A) と次の曲 (B) → 操作 (停止・一時停止・スキップ・ミュート・音量、次の曲の作り直し、
つなぎ方、ジャンル、明るさ、出力デバイス)。ジャンルは系統ごとに ON/OFF でき、組み合わせを名前つきで保存できる。
再生した譜面は `--save-dir` (既定はカレントディレクトリの `scores`) に溜まる。

オプションの一覧、画面の各部、波形のつかみ方、表示と音のずれの合わせ方は [docs/gui.md](docs/gui.md)。
リポジトリの更新を取り込んで起動し直し続ける `cargo live` も同じ文書にある。

### CLI

実行ファイルは `infinity-bgm-cli` (GUI の `infinity-bgm` とは別)。サブコマンドは `play`・`generate`・`render`・`mix`・`bench`。知らないサブコマンド (`infinity-bgm-cli help` など) を渡すと使い方の一覧が出る。

```sh
B=./target/release/infinity-bgm-cli
$B play --genre deep-house,uplifting                   # 作曲しながら無限再生 (窓なし。Ctrl+C で終了)
$B play --list-devices                                 # 出力デバイスの一覧
$B generate --genre uplifting --seed 42 -o song.yaml   # 1 曲作曲して譜面を保存
$B generate --genre chiptune --mood +2 -o bright.yaml  # 明るさを指定 (-2〜+2 か auto)
$B render song.yaml -o song.wav                        # 譜面を WAV にする (--bits 24 で 24bit)
$B mix examples/pair_a.yaml examples/pair_b.yaml --transition long_mix -o pair.wav --excerpt 8   # 2 曲の繋ぎを書き出す
$B bench                                               # 作曲・描画の速さを測る
```

- `--genre` はカンマ区切りで、下の「ジャンル」の id (か別名) を書く。省くと全ジャンル (`generate` はシードから 1 つ選ぶ)
- `--device null` で音を出さずに回せる (`play`・GUI)
- 譜面の例は `examples/` (手書きの手本は `neon_highway.yaml`・`sunset_drive.yaml`)

オプションの説明は [docs/cli.md](docs/cli.md)、譜面の書き方は [docs/score_format.md](docs/score_format.md)。

## ジャンル

GUI の系統ごとに並べた。テンポはそのジャンルで作曲するときの範囲。`--genre` には id の代わりに別名も書ける。

| 系統 | ジャンル | id | テンポ (BPM) | 別名 |
|---|---|---|---|---|
| ハウス系 | Nu-Disco | `nu-disco` | 112〜122 | `nudisco`・`disco` |
| | Deep House | `deep-house` | 118〜125 | `deephouse` |
| | Piano House | `piano-house` | 120〜128 | `pianohouse` |
| | Progressive House | `prog-house` | 122〜128 | `proghouse`・`progressive`・`progressive-house` |
| | Tech House | `tech-house` | 123〜128 | `techhouse` |
| | Future House | `future-house` | 124〜128 | `futurehouse` |
| | French House | `french-house` | 120〜126 | `frenchhouse`・`filter-house` |
| | Acid House | `acid-house` | 118〜125 | `acidhouse` |
| テクノ系 | Peak Time Techno | `peak-time` | 128〜135 | `peaktime` |
| | Acid Techno | `acid-techno` | 132〜144 | `acidtechno` |
| | Hard Techno | `hard-techno` | 145〜155 | `hardtechno` |
| | Detroit Techno | `detroit-techno` | 120〜126 | `detroittechno` |
| | Minimal Techno | `minimal-techno` | 124〜130 | `minimaltechno` |
| トランス系 | Uplifting Trance | `uplifting` | 134〜142 | |
| | Psytrance | `psytrance` | 138〜145 | `psy`・`psy-trance` |
| ベース・EDM 系 | Big Room | `big-room` | 126〜132 | `bigroom` |
| | Melodic Dubstep | `melodic-dubstep` | 136〜144 | `melodicdubstep` |
| | Electro House | `electro-house` | 126〜130 | `electrohouse` |
| | Future Bass | `future-bass` | 140〜152 | `futurebass` |
| | Trap | `trap` | 140〜150 | `edm-trap` |
| ハードコア系 | Euphoric Hardstyle | `euphoric` | 147〜153 | |
| | Rawstyle | `rawstyle` | 150〜158 | |
| | Breakbeat Hardcore | `breakbeat-hardcore` | 155〜165 | |
| | Happy Hardcore | `happy-hardcore` | 166〜176 | `happyhardcore` |
| | UK Hardcore | `uk-hardcore` | 168〜176 | `ukhardcore` |
| | J-Core | `j-core` | 172〜180 | `jcore` |
| | Gabber | `gabber` | 175〜190 | |
| レトロ・ポップ系 | Synthwave | `synthwave` | 104〜116 | `outrun`・`retrowave` |
| | Chiptune | `chiptune` | 140〜160 | |
| | Euro Beat | `eurobeat` | 150〜160 | `euro-beat` |

一覧の元は各ジャンルの crate の `DEF` (`crates/genres/<id>`)。作り方と出典はジャンルごとに [docs/genres/](docs/genres/) の `<id>.md`。

## 仕組み

1. **作曲** (`crates/compose`・`crates/compose-std`・`crates/genres/<id>`): ジャンルと乱数シードから、構成 → 和声 → 旋律 → リズム → 音色の順に
   1 曲分の譜面を作る。構成はジャンルごとの雛形から選ぶ ([docs/form_per_genre.md](docs/form_per_genre.md))。詳しくは [docs/compose.md](docs/compose.md)
2. **譜面** (YAML): 人が読み書きできる 1 曲 1 ファイル。音源・エフェクト・音量・マスターをノードの配線 (`nodes:`) で書き、オートメーションまで含む。古い形 (`tracks:`) は `infinity-bgm-cli convert` で変換する ([docs/score_format.md](docs/score_format.md))
3. **描画** (`crates/core`): 譜面を 48 kHz ステレオの PCM にする。ブロック単位で少しずつ描けるので、再生しながら裏で次の曲を作れる
4. **再生** (`crates/player`): 2 デッキのミキサーが、今の曲のアウトロで次の曲へ繋ぐ。繋ぎ方を先に決め、次の曲のテンポ・キーをそれに合わせて作曲する
   ([docs/dj_engine.md](docs/dj_engine.md))

**プラグイン**: 組み込みの音源 (シンセ・ドラム・FM・ピアノ)・エフェクトも WASM のプラグインで、実行時に `plugins/` から読む。
作り方と SDK (`crates/sdk`) は [docs/plugins.md](docs/plugins.md)、見本は `plugins-src/example/basic`。

**crate の構成**: 作曲は 3 層 (共通の処理 `ibgm-compose-std` ← ジャンルごとの `genre-<id>` ← 入口と検査 `ibgm-compose`)。
ほかに SDK・DSP の部品・描画・再生・アプリ。表は [docs/development.md](docs/development.md) の「クレートの構成」、分け方の理由は
[docs/compose_split_plan.md](docs/compose_split_plan.md)・[docs/crate_split.md](docs/crate_split.md)。

## 開発

テストは `--release` で、触った crate だけを `-p` で流す (重い描画のテストは `--skip tests::render` で外し、`IBGM_GENRES` でジャンルを絞れる)。

```sh
cargo test --release -p ibgm-compose -- --skip tests::render       # 作曲
IBGM_GENRES=j-core cargo test --release -p ibgm-compose tests::render   # 描画するテストを 1 ジャンルで
cargo test --release -p ibgm-core                                   # 譜面・音源・エフェクト・描画
cargo test --release -p ibgm-player                                 # 伸縮・DJ・エンジン
cargo test --release -p infinity-bgm                                # GUI・再開 (apps/player)
```

- **譜面のダイジェスト**: 作曲を変えると、どのジャンルのどのグループ (下ろした譜面の `group:`。トラックと master) が変わったかを `crates/compose/src/compose/tests/digest/<id>.txt` で見る。
  意図した変更なら `IBGM_BLESS=1 cargo test --release -p ibgm-compose score_digest` で書き直す ([docs/compose_parallel.md](docs/compose_parallel.md) 13 章)
- **重い処理の順番待ち**: 複数の作業場所から同時に流すときは `scripts/heavy.sh <コマンド>` で包むと 1 つずつ走る (macOS の `lockf`。同 14 章)
- **プラグインの作り直し**: `plugins-src/` を変えたら `cargo xtask wasm` (`plugins/builtin/` の `.wasm` を作り直し、`target/` の横にも置く)
- **全体**: マージの前・リリースの前に `scripts/check.sh` (中身は [docs/development.md](docs/development.md) の「マージ前・リリース前に流すもの」)

テストの置き場所、ビルドのキャッシュ (sccache)、Windows でのビルド、依存の選定などは [docs/development.md](docs/development.md)。
計測のレポートと指標は [docs/metrics.md](docs/metrics.md)。

## ライセンス

[MIT License](LICENSE-MIT) または [Apache License 2.0](LICENSE-APACHE) のどちらかを選んで使える (MIT OR Apache-2.0)。
