# リリースの手順

中身は `.github/workflows/release.yml`。依存の更新は `.github/dependabot.yml`。

## タグを打つと起きること

`v*` のタグ (`v0.2.0` など) を push すると:

1. 4 つの成果物を並行でビルドする (`cargo build --release --locked`。ツールチェーンは `rust-toolchain.toml`)
   - `infinity-bgm-<タグ>-windows-x86_64.zip` (windows-latest、MSVC)
   - `infinity-bgm-<タグ>-macos-aarch64.tar.gz` (Apple Silicon)
   - `infinity-bgm-<タグ>-macos-x86_64.tar.gz` (Intel。Apple Silicon のランナーでクロスビルド)
   - `infinity-bgm-<タグ>-linux-x86_64-cli.tar.gz` (ubuntu-22.04。GUI なしの CLI 版。下)
2. 中身はどれも「実行ファイル + 横の `plugins/` + `README.md` + ライセンス (`LICENSE-MIT`・`LICENSE-APACHE` があれば)」。
   実行ファイルは Windows・macOS が GUI の `infinity-bgm` と CLI の `infinity-bgm-cli` の 2 つ、Linux は `infinity-bgm-cli` だけ。
   `plugins/` はリポジトリにコミット済みの `.wasm`・`.yaml` をそのまま入れる (`.src` は外す)。CI では WASM を作り直さない
   (`cargo xtask wasm` はパスを埋め込まない設定だが、別の機械で同じバイト列になる保証は無い。作り直し忘れはテスト `wasm_builtin_matches_source` が捕まえる)
3. 全部できたら GitHub Releases にタグの名前でリリースを作り、4 つを付ける。リリースノートは自動生成 (前のタグからの PR・コミット)。
   1 つでもビルドに失敗したらリリースは作らない (直してタグを打ち直す)

タグを打つ前に、main で `scripts/check.sh` を通しておく ([development.md](development.md) の「マージ前・リリース前に流すもの」)。workflow はテストを流さない。

## 試し流し (タグなし)

GitHub の Actions → `release` → `Run workflow` (または `gh workflow run release.yml -f macos=true`)。
流す OS を選べる (既定は Windows と Linux だけ。macOS のランナーは非公開のうちは料金が高く、手元で確かめられるので既定で外す)。
成果物は Release にせず、その実行の artifact に上がる (3 日で消える)。名前のタグの部分はブランチ名になる。

## OS ごとの注意

- **Linux は CLI 版**: GUI (AntiWebUI) を `features = ["macos", "windows"]` だけでビルドしているので、Linux では窓のバックエンドが無い。
  そのため GUI の `infinity-bgm` はビルドせず、CLI の `infinity-bgm-cli` (`play`・`render`・`generate` など) だけを入れる。
  ビルドに `libasound2-dev`・`pkg-config` が要る (cpal の ALSA)
- **macOS は署名・公証なし**: リンカが付ける ad-hoc 署名だけ。ブラウザで落とすと隔離の印 (`com.apple.quarantine`) が付き、Gatekeeper に止められるので、
  README のとおり `xattr -dr com.apple.quarantine` で外してもらう。`.app` にはしない (素の実行ファイルで GUI も起動する)
- **Windows**: リンク時の登録簿 (ジャンルの表。`docs/compose_split_plan.md` 5.3) は MSVC の link.exe では確かめていない。
  試し流しの成果物で `infinity-bgm-cli.exe play --device null --stop-after 1` などを確かめる

## dependabot

週 1 回。cargo (ルートの 1 つの `Cargo.lock`。plugins-src・crates もこのワークスペース) と GitHub Actions。互換の更新はまとめて 1 本の PR。
AntiWebUI と wgpu のフォークは git の `rev` (コミット) で固定しているので、dependabot は更新を出さない
(dependabot は rev が版の形のタグのときだけ新しいタグへ上げる)。上げるときは手で rev を変えて `cargo update -p wgpu` など (`docs/antiwebui.md`)。
