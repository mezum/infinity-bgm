#!/bin/sh
# 使い方: [SKIP_REMOTE=1] [EXTRA="..."] sh verify_split.sh <commit> <seed>
# 作曲・音源のテストはコンテナ (ssh sandbox)、決定性・音量・再生エンジン・アプリ・clippy・fmt は Mac
S=/private/tmp/claude-501/s/985843204706/scratchpad; W=$S/v40/wt; T=$S/vs_$1; B=$W/target/release/infinity-bgm
cd $W && git reset --hard -q && git checkout -q --detach main || { echo "検証用ワークツリーが壊れています"; exit 1; }
git merge -q "$1" 2>&1 | tail -3; git merge-base --is-ancestor "$1" HEAD || { echo "取り込めていません"; exit 1; }; git status --short | grep -E '^(UU|AA)' && exit 1
mkdir -p $T
if [ -z "$SKIP_REMOTE" ]; then
  rsync -az --delete --exclude .git --exclude target --exclude .claude ./ sandbox:ibgm/ || exit 1
  ssh sandbox 'cd ~/ibgm && flock ~/heavy.lock bash -lc "export RUSTC_WRAPPER=sccache; IBGM_TEST_JOBS=8 cargo test --release -p ibgm-compose -p ibgm-compose-std -p ibgm-core --no-fail-fast -- --test-threads=8 > ~/all.txt 2>&1"; grep -a -c . ~/all.txt >/dev/null; grep -a -E "^test result|FAILED|failed|panicked|^error" ~/all.txt | grep -v " 0 passed" | cut -c1-300' > $T/remote.txt 2>&1 &
  R=$!
fi
cargo build --release 2>&1 | tail -1
cat > $T/one.sh <<'EOS'
#!/bin/sh
B=$1; T=$2; g=$3; s=$4
$B generate --genre $g --seed $s -o $T/$g.yaml 2>$T/$g.log >/dev/null && $B generate --genre $g --seed $s -o $T/${g}_2.yaml >/dev/null 2>&1 && cmp -s $T/$g.yaml $T/${g}_2.yaml && $B render $T/$g.yaml -o $T/$g.wav >/dev/null 2>&1 || echo FAIL $g
EOS
for g in synthwave nudisco deephouse pianohouse peaktime bigroom uplifting melodicdubstep chiptune eurobeat psytrance proghouse euphoric jcore $EXTRA; do echo $g; done | xargs -P 5 -n 1 -I{} sh $T/one.sh $B $T {} $2
python3 $S/v41/meas.py $T/*.wav; rm -f "${T:?}"/*.wav; grep -ho "[0-9]*:[0-9][0-9]," $T/*.log | sort | sed -n '1p;$p' | tr '\n' ' '; echo
O=$T/test.txt; cargo test --release --no-fail-fast --workspace --exclude ibgm-compose --exclude ibgm-compose-std --exclude ibgm-core -- --test-threads=4 >$O 2>&1; grep -E "^test result|FAILED|failed" $O | grep -v " 0 passed"; echo "clippy $(cargo clippy --workspace --all-targets 2>&1 | grep -cE '^(warning|error)')"; cargo fmt --check && echo fmt-ok
[ -n "$R" ] && { wait $R; echo "--- コンテナ"; cat $T/remote.txt; }
