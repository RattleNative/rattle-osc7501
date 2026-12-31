#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
"${BAZEL:-../rattle/rattle/build/bazel}" build --jobs="${BAZEL_JOBS:-6}" //bench/borrowed
bazel-bin/bench/borrowed/borrowed "${1:-100000}" "${@:2}"
