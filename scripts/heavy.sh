#!/bin/sh
# 重い処理 (描画するテスト・全テスト・まっさらなビルド) を、この機械で 1 つずつ流すための順番待ち。
# 複数の作業場所 (git worktree) から同時に流すと CPU を取り合って全員が遅くなるので、札 (ロック) を取れるまで待ってから流す。
# 札を取ったら 1 つだけが走るので、並列数は広く取ってよい (例: IBGM_TEST_JOBS=8、--test-threads=8)。
#
#   IBGM_TEST_JOBS=8 scripts/heavy.sh cargo test --release -p ibgm-compose -- --test-threads=8 tests::render
#
# macOS の lockf を使う。無い環境 (Windows など) ではそのまま流す。
L=/tmp/ibgm-heavy.lock
command -v lockf >/dev/null 2>&1 && exec lockf -k "$L" "$@"
exec "$@"
