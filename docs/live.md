# 自動更新して再起動する `live` コマンドの設計メモ

使い方は [gui.md](gui.md) の「自動更新して動かし続ける (`cargo live`)」。ここは決めたことと理由だけ。

## 形

- **xtask のサブコマンド** (`cargo xtask live`、中身は `crates/xtask/src/live.rs`)。シェルスクリプト 2 本 (PowerShell / sh) にしなかったのは、同じコードとテストで Windows と macOS を揃えられるため。依存クレートは足さず (xtask は std だけ)、git と cargo は `std::process::Command` で呼ぶ
- `.cargo/config.toml` の alias `cargo live` = `cargo run -q -p xtask -- live` (`cargo xtask live` と同じ)。引数の書き方 (`cargo live --interval 5 -- --volume 0.5`) は前と同じ
- 2026-12-14 に、ルートのパッケージの別バイナリ (`src/bin/live.rs` + `src/live.rs`、`cargo run --release --bin live`) から xtask へ移した。
  監視を起動するまでのビルドが、アプリ一式 (GUI の依存を含む) の release ビルドから std だけの xtask の debug ビルドになる
  (空の target から `cargo live --help` が動くまで 93 秒 → 0.7 秒、Apple M4。監視が最初にするアプリのビルドは前と同じ)。ルートの `default-run` も不要になったので外した

## 流れ

1. 起動時に `cargo build --release --bin infinity-bgm` して、アプリを起動する (引数は `--` の後ろをそのまま渡す)
2. `--interval` 分 (既定 10) ごとに `git fetch` → `HEAD` と上流 (`--upstream`、既定 `@{u}`) を比べる
   - 同じ、または手元が先 → 何もしない
   - 早送りできない (分岐した) → 取り込まず警告。アプリはそのまま
   - 追跡しているファイルに変更がある → 取り込まず警告 (未追跡のファイル、例えば `scores/` は気にしない)
   - それ以外 → `git merge --ff-only`
3. 取り込んだら **先に** ビルドする (アプリは動かしたまま。音が止まるのは入れ替えの 1〜2 秒だけ)。失敗したら入れ替えず警告し、次の確認で (差分が無くても) ビルドし直す
4. ビルドできたらアプリを終了し、新しいバイナリを `--resume` を足した引数で起動する
5. アプリが自分で終わったら (窓を閉じた) 監視も終わる

## Windows の exe のロック

- 動いている exe は上書きできないので、アプリはビルドの出力 `target/release/infinity-bgm(.exe)` ではなく、写した `target/live/infinity-bgm(.exe)` を動かす。ビルドは動いているアプリに邪魔されず、入れ替えは「終了 → 写す → 起動」
- 監視側 (`target/debug/xtask(.exe)`) も動いている間は上書きできないので、監視側のビルドは `--bin infinity-bgm` だけにして自分を作り直さない (`--bin infinity-bgm` は xtask を作らない)。**監視側 (`crates/xtask/` の下、または alias の `.cargo/config.toml`) が変わったときは警告だけ出し、次に手で `cargo live` し直すまで古い監視側で動く**
- 監視側の exe は `cargo xtask` と同じなので、Windows で監視を動かしたまま、xtask が変わる更新の後に別の端末で `cargo xtask …` を流すと、xtask.exe を作り直せずに失敗する。監視を止めてから流す (止めれば `cargo live` が作り直す)
- `cargo live` (= `cargo run`) は、監視側を起動するとビルドのロックを放すので、中から呼ぶ `cargo build` は待たされない (macOS で確認。Windows は未確認)。もし待たされるなら、`cargo build -p xtask` してから `target\debug\xtask.exe live -- ...` を直接起動する
- 出力先は `CARGO_TARGET_DIR` があればそれに従う

## 組み込みの音源・エフェクト (`plugins/`)

- アプリはリポジトリの根をカレントディレクトリにして起動するので、組み込み (`plugins/builtin/{名前}/{名前}.wasm`) は探索先の 2 番目
  `$cwd/plugins` = 取り込んだばかりのリポジトリの `plugins/` から読まれる (同じ名前は先に見つけたもの)。写しの横 (`target/live/plugins`) には何も置かず、
  `target/release/plugins` (`cargo xtask plugins` の写し。Windows では古くなりうる) は見ないので、監視は `cargo xtask plugins` を呼ばない
- 組み込みの `.wasm` はコミット済みのものを使う (組み込みのソース `plugins-src/` を変えたら `cargo xtask wasm` でコミットする決まり。`plugins-src/` の変更は監視側の変更ではない)。監視は wasm32 のビルドをしない
- アプリは起動のたびに標準エラーへ「組み込み N 個を … から読みました (実行ファイルの横の … のものではありません)」を 1 行出す (実行ファイルの横以外から読んだときの知らせ。エラーではない)
- アプリの引数に `--plugin-dir` を渡すと、そちらが先に探される (取り込んだ `plugins/` より優先)

## 状態の引き継ぎ (`--resume`)

- GUI は 2 秒ごとに `<譜面の保存先>/resume.state` (YAML) を書く。中身は音量スライダーの値・ミュート・再生中の曲の譜面ファイル (保存先に保存したもの) と曲名・位置 (秒)・固定したつなぎ・ジャンル・明るさ。一時ファイルに書いてから rename するので、書いている途中で落ちても壊れない
- `--resume` で起動すると、これを読み、音量・ミュート・つなぎ・ジャンル・明るさを戻す (引数の `--volume` などより優先)。曲は**譜面ファイルから描画し直し**、その位置を含む小節の頭から 1 秒のフェードインで始める (新しいバイナリでは作曲や音色が変わっているかもしれないので、PCM ではなく譜面を引き継ぐ)
- 状態ファイルが無い・壊れている・譜面が読めない (形式が変わった) ときは、警告を出して普通に新しい曲から始める (落ちない)
- アプリの終了は強制終了 (`Child::kill`)。状態は 2 秒ごとに書いているので、位置は最大 2 秒 (+ 小節の頭への丸め) 戻る。音量・ミュートの変更も最大 2 秒で反映される
- 引き継がないもの: 次の曲 (作り直す。再開した曲の終わりに合わせて作曲する)、表示の設定 (可視化の ON/OFF、窓の大きさ、表示タイミング。これらは引数で渡す)、出力デバイスの選択 (引数の `--device`)
