#!/bin/sh
# 重いテストを LAN のコンテナ (ssh_config の `sandbox`。Linux、20 スレッド) に肩代わりさせる。
# いまの作業場所 (git worktree) を .git・target 抜きで送り、コンテナ側の札 (flock) を取れるまで待ってから 1 つだけ流す。
# Mac 側の scripts/heavy.sh の札とは別なので、Mac を空けたまま流せる。出力はファイルに受けること。
#
#   scripts/sandbox.sh 'IBGM_GENRES=rawstyle IBGM_TEST_JOBS=8 cargo test --release -p ibgm-compose -- --test-threads=8 tests::render' > out.txt 2>&1
#
# 並列は 8 まで (メモリ)。音のデバイスが無いので再生エンジン (ibgm-player)・アプリのテストは Mac で流す。
# 送るのはコミット前の内容も含む作業場所そのまま。結果のファイル (ダイジェストなど) は戻らないので、IBGM_BLESS は Mac で。
set -eu
root=$(git rev-parse --show-toplevel)
name=$(basename "$root")
rsync -a --delete --exclude .git --exclude target --exclude .claude "$root"/ "sandbox:w/$name/"
exec ssh sandbox "cd ~/w/$name && flock ~/heavy.lock bash -lc 'export RUSTC_WRAPPER=sccache CARGO_TARGET_DIR=\$HOME/w/target; $1'"
