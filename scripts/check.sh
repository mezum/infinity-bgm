#!/bin/sh
# マージ前・リリース前に流す検査の全部 (Mac 用。docs/development.md の「マージ前・リリース前に流すもの」)。
#
#   scripts/check.sh                         全部 (全ジャンルの描画を含む。重い)
#   scripts/check.sh --skip tests::render    引数はワークスペースのテストに渡る (この例は曲全体の描画を外す)
#   IBGM_GENRES=j-core scripts/check.sh      共通の検査と描画のジャンルを絞る
#
# テストは scripts/heavy.sh の札を 1 つずつ取って流す。1 つでも落ちたらそこで止まる。
# 要るもの: node (Web 版の確かめ)。wasm32 の target は rust-toolchain.toml が入れる。
set -eu
cd "$(dirname "$0")/.."
export IBGM_TEST_JOBS="${IBGM_TEST_JOBS:-8}"
# 描画の結果の持ち越し (docs/compose_parallel.md 5 章) は使わず、全部を描く
export IBGM_SONG_CACHE=

cargo fmt --check
cargo clippy --release --workspace --all-targets --features ibgm-compose/reports -- -D warnings
# Web 版は wasm32 だけで中身がある (ネイティブでは空の crate)
cargo clippy --release --target wasm32-unknown-unknown -p infinity-bgm-web -- -D warnings

scripts/heavy.sh cargo test --release --workspace -- --test-threads=8 "$@"
# Web 版と同じ、組み込みのプラグインを静的につなぐ構成 (上のテストには入らない)
scripts/heavy.sh cargo test --release -p ibgm-core --features static-builtin
scripts/heavy.sh cargo test --release -p ibgm-compose --features static-builtin --test static_builtin

scripts/heavy.sh cargo xtask web
scripts/heavy.sh node apps/web-player/check.mjs
echo "全部通った"
