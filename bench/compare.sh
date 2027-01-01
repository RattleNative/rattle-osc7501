#!/usr/bin/env bash
# Build the baseline library with today's benchmark sources and toolchain.
set -euo pipefail
cd "$(dirname "$0")/.."
base=$(git rev-parse --verify --end-of-options "${1:?expected a baseline commit}^{commit}")
tmp=$(mktemp -d paired_XXXXXXXX)
trap 'rm -rf "$tmp"' EXIT
git archive "$base" osc7501 | tar -x -C "$tmp"
for suite in bench bench/borrowed; do
    mkdir -p "$tmp/$suite"
    cp -R "$suite/src" "$tmp/$suite/"
    sed "s|\"//osc7501\"|\"//$tmp/osc7501\"|" "$suite/BUILD.bazel" > "$tmp/$suite/BUILD.bazel"
    grep -Fq "//$tmp/osc7501" "$tmp/$suite/BUILD.bazel"
done
"${BAZEL:-../rattle/rattle/build/bazel}" build --jobs="${BAZEL_JOBS:-6}" \
    "//$tmp/bench" "//$tmp/bench/borrowed" //bench //bench/borrowed >&2
cpu=$(python3 -c 'import os; print(min(os.sched_getaffinity(0)))')
echo "Baseline $base"
echo "Candidate $(git rev-parse HEAD)"
echo "Logical CPU $cpu"
taskset -c "$cpu" python3 bench/paired.py "bazel-bin/$tmp/bench" bazel-bin/bench "${@:2}"
