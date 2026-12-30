#!/bin/sh
# 開発者の手元の環境に合わせたスクリプト (ssh_config に `sandbox` という名前の Linux 機があり、flock・sccache・rsync が入っている前提)。
# 無くても開発はできる: 同じテストは scripts/heavy.sh で手元の機械だけで流せる。
# 重いテストを LAN のコンテナ (ssh_config の `sandbox`。Linux、20 スレッド) に肩代わりさせる。
# いまの作業場所 (git worktree) を .git・target 抜きで送り、コンテナ側の札 (flock) を取れるまで待ってから流す。札は 3 枚で、同時に 3 本まで。
# Mac 側の scripts/heavy.sh の札とは別なので、Mac を空けたまま流せる。出力はファイルに受けること。
#
#   scripts/sandbox.sh 'IBGM_GENRES=rawstyle IBGM_TEST_JOBS=8 cargo test --release -p ibgm-compose -- --test-threads=8 tests::render' > out.txt 2>&1
#
# 1 本の並列は 8 まで (メモリ。コンテナは 15 GB で、8 並列の描画 1 本が約 3 GB)。再生エンジン・アプリのテストも流せる (node は無いので Web 版の check.mjs だけ Mac)。
# 描画の結果の持ち越し (docs/compose_parallel.md 5 章) は普段から使う (IBGM_SONG_CACHE=$HOME/w/song-cache を渡す)。
# 全部を描き直すときはコマンドの中で IBGM_SONG_CACHE= (空) を付ける。
# ビルドの置き場は作業場所ごと (共有すると、別の作業場所の古いバイナリでテストが走ることがあった)。
# 送るのはコミット前の内容も含む作業場所そのまま。結果のファイルは戻らない。例外は譜面のダイジェストで、コマンドに IBGM_BLESS があり、
# 成功したときだけ Mac に写す。
# 送るのは札を待つ前。待っている間に同じ作業場所から送り直すと、待っている方も新しい中身でビルドする。
# 更新時刻は写さない (-a ではなく -rlpD)。中身の違うファイル (-c で比べる) だけを書き、コンテナの今の時刻にする。
# Mac の更新時刻を写すと、前の回の送信からビルドの開始 (札待ちを含む) までの間に直したファイルが、前のビルドより古く見えて
# cargo に作り直されなかった (変えたファイルを touch すると直る、古いビルドが出た)。
set -eu
root=$(git rev-parse --show-toplevel)
name=$(basename "$root")
rsync -rlpD -c --delete --rsync-path="mkdir -p w/$name && rsync" --exclude .git --exclude target --exclude .claude "$root"/ "sandbox:w/$name/"
# 処理は ssh から切り離して流し、出力を読みに行く。Mac がスリープして接続が切れても続き、起きたら続きから読む。
# 途中で止めるときは、このスクリプトを止める (コンテナの処理も止める。ssh だけを止めてもつなぎ直す)。
job=w/.jobs/$name-$$-$(date +%s)
on() { ssh -o ConnectTimeout=10 -o ServerAliveInterval=15 -o ServerAliveCountMax=4 sandbox "$@"; }
# 空いている札を順に試し (99 = 取れなかった)、どれも埋まっていたら 5 秒おきに試し直す (1 枚に決めて待つと、ほかが空いても移れない)。
printf '%s\n' "cd ~/w/$name" "export RUSTC_WRAPPER=sccache CARGO_TARGET_DIR=\$HOME/w/target-$name IBGM_SONG_CACHE=\$HOME/w/song-cache" "$1" | on "mkdir -p w/.jobs && cat > $job.sh
setsid bash -c 'while :; do for i in 1 2 3; do flock -n -E 99 ~/heavy.lock.\$i bash -l $job.sh; r=\$?; [ \$r -ne 99 ] && { echo \$r > $job.rc; exit; }; done; sleep 5; done' > $job.log 2>&1 < /dev/null &
echo \$! > $job.pid"
out=$(mktemp)
trap 'rm -f "$out"' EXIT
trap 'on -n "kill -- -\$(cat $job.pid); rm -f $job.*"; exit 130' INT TERM HUP
read_on() { on -n "tail -c +$(($(wc -c < "$out") + 1)) $1 $job.log" | tee -a "$out"; }
while :; do
  read_on "-f --pid=\$(cat $job.pid)" &
  wait $! || :
  # 終わった処理の終了コード。まだ流れている・つながらないなら読み直す。コンテナごと落ちた処理は 255
  rc=$(on -n "kill -0 \$(cat $job.pid) 2>/dev/null && echo run || cat $job.rc 2>/dev/null || echo 255") || rc=run
  [ "$rc" = run ] || break
  sleep 5
done
read_on ""
on -n "rm -f $job.*"
case "$1" in *IBGM_BLESS*) ;; *) exit "$rc" ;; esac
[ "$rc" = 0 ] || exit "$rc"
digest=crates/compose/src/compose/tests/digest
rsync -rlpD -c "sandbox:w/$name/$digest/" "$root/$digest/"
