#!/usr/bin/env bash
# 段の前後でビット一致を確かめる (docs/plugins.md 4.2)。macOS の開発機用 (Windows では回さない)。
#
#   scripts/baseline.sh snapshot <dir>   今のバイナリで基準を取る (<dir>/base と <dir>/base.sha)
#   scripts/baseline.sh compare <dir>    今のバイナリで作り直し (<dir>/new)、基準とハッシュを比べる
#
# 先に cargo build --release と cargo xtask plugins (出力のディレクトリで動かすので、組み込みの音源・エフェクトは
# 実行ファイルの横の plugins/ から読む。BIN が配布物なら横の plugins/ ごと置く)。バイナリは BIN、並列数は JOBS (既定 5) で変えられる。
# 書くのは <dir> の下だけ。比べるもの: generate の譜面と標準エラーの要約 (11 ジャンル × seed、明るさ、--after、
# ジャンル省略)、examples/ と tests/fixtures/ の render の PCM (24bit)、mix --transition all (伸縮 auto / off)
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
usage() {
    echo "使い方: scripts/baseline.sh snapshot <dir> | compare <dir>" >&2
    exit 2
}
[ $# -eq 2 ] || usage
CMD=$1
DIR=$(mkdir -p "$2" && cd "$2" && pwd)
B=${BIN:-$ROOT/target/release/infinity-bgm-cli}
JOBS=${JOBS:-5}
[ -x "$B" ] || {
    echo "$B がありません (先に cargo build --release)" >&2
    exit 1
}

case $CMD in
snapshot)
    [ ! -e "$DIR/base" ] || {
        echo "$DIR/base が既にあります (別のディレクトリを指定)" >&2
        exit 1
    }
    O=$DIR/base
    ;;
compare)
    [ -f "$DIR/base.sha" ] || {
        echo "$DIR/base.sha がありません (先に snapshot)" >&2
        exit 1
    }
    rm -rf "${DIR:?}/new"
    O=$DIR/new
    ;;
*) usage ;;
esac
mkdir -p "$O"

# ジャンルの一覧はバイナリの使い方の表示 (generate の --genre) から取る (登録簿の並び)。
# 不明なサブコマンドは使い方を出して終わる (引数なしや -- で始まる引数は GUI が起動するので使わない)
GENRES=$("$B" usage 2>&1 | sed -n 's/.*--genre \([a-z|-]*\)\].*/\1/p' | head -1 | tr '|' ' ' || true)
[ -n "$GENRES" ] || {
    echo "ジャンルの一覧が取れません ($B usage の表示を確かめる。組み込みが見つからないなら cargo xtask plugins)" >&2
    exit 1
}

# 1 行 1 仕事。重い仕事 (mix・render) を先に並べる
jobs() {
    for st in auto off; do echo "mix $st"; done
    for f in "$ROOT"/examples/*.yaml "$ROOT"/tests/fixtures/*.yaml; do
        echo "render $(basename "$(dirname "$f")")_$(basename "$f" .yaml) $f"
    done
    for g in $GENRES; do
        for s in 1 2 42; do echo "gen gen_${g}_$s --genre $g --seed $s"; done
        echo "gen dark_$g --genre $g --seed 7 --mood -2"
        echo "gen bright_$g --genre $g --seed 7 --mood +2"
        # 繋ぎ目の和声 (前の曲は固定の譜面にして、生成の変化が連鎖しないようにする)
        echo "gen after_pianohouse_$g --genre $g --seed 8 --after $ROOT/examples/gen_pianohouse.yaml"
        echo "gen after_euro_$g --genre $g --seed 8 --after $ROOT/examples/gen_eurobeat.yaml"
    done
    # ジャンルの省略 (seed からの選択、--after のテンポに近いジャンルからの選択。登録簿の並びに依存する)
    for s in 1 2 3 4 5 6 7 8 9 10 11; do
        echo "gen pick_$s --seed $s"
        echo "gen pick_after_$s --seed $s --after $ROOT/examples/gen_pianohouse.yaml"
    done
}

# 出力は相対パス (ログに出る名前を基準と揃える)
run() {
    cd "$O"
    local kind=$1 name=$2
    shift 2
    case $kind in
    mix)
        "$B" mix "$ROOT/examples/pair_a.yaml" "$ROOT/examples/pair_b.yaml" -o "mix_$name.wav" \
            --transition all --seed 1 --stretch "$name" >"mix_$name.log"
        ;;
    render)
        # 2 行目は所要時間なので除く
        "$B" render "$1" -o "$name.wav" --bits 24 | grep -v '^レンダリング ' >"$name.log"
        ;;
    gen) "$B" generate "$@" -o "$name.yaml" 2>"$name.log" ;;
    esac || {
        echo "失敗: $kind $name $*" >&2
        return 255
    }
}
export -f run
export B O ROOT

t0=$(date +%s)
jobs | xargs -P "$JOBS" -L 1 bash -c 'run "$@"' _
(cd "$O" && shasum -a 256 -- * | sort -k2) >"$O.sha"
n=$(wc -l <"$O.sha" | tr -d ' ')
echo "$n ファイル、$(($(date +%s) - t0)) 秒 ($O)"

if [ "$CMD" = compare ]; then
    if diff -q "$DIR/base.sha" "$DIR/new.sha" >/dev/null; then
        echo "一致"
    else
        echo "不一致:"
        diff "$DIR/base.sha" "$DIR/new.sha" | sed -n 's/^[<>] [0-9a-f]*  //p' | sort -u | while read -r f; do
            echo "  $f"
            case $f in
            *.yaml | *.log) diff "$DIR/base/$f" "$DIR/new/$f" 2>&1 | head -5 | sed 's/^/      /' || true ;;
            # 差の大きさと位置 (docs/node_graph.md 10.3 の N7)
            *.wav) (cd "$ROOT" && cargo xtask wavdiff "$DIR/base/$f" "$DIR/new/$f") 2>&1 | sed 's/^/      /' || true ;;
            esac
        done
        exit 1
    fi
fi
