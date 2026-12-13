#!/usr/bin/env bash
# WASM のプラグインをビルドして、リポジトリに置く (docs/plugins.md の「WASM プラグインの書き方」)。
#   crates/wasm-builtin → crates/core/wasm/builtin.wasm (本体に埋め込む組み込みの音源・エフェクト)
#   crates/plugins/fx-gain → examples/plugins/example/basic/gain.wasm (第三者の見本・読み込みのテスト)
# 組み込みのエフェクト・音源 (crates/fx・crates/plugins・crates/sdk) を変えたら流してコミットする。
# 要るもの: rustup target add wasm32-unknown-unknown
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
# パスを埋め込まない (どの機械でビルドしても同じバイト列にする)
export RUSTFLAGS="--remap-path-prefix=$ROOT=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=rustup"
cargo build --release --target wasm32-unknown-unknown -p wasm-builtin -p fx-gain
T=target/wasm32-unknown-unknown/release
cp "$T/wasm_builtin.wasm" crates/core/wasm/builtin.wasm
cp "$T/fx_gain.wasm" examples/plugins/example/basic/gain.wasm
ls -l crates/core/wasm/builtin.wasm examples/plugins/example/basic/gain.wasm
