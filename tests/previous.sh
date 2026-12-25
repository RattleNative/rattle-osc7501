#!/usr/bin/env bash
# Run the v0.11.0 consumers unchanged against this checkout after wasm/build.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
baseline=2a4da93afdfa53e3a0a642d3909666676b8ef88f
git cat-file -e "$baseline^{commit}" || {
    echo "Fetch the v0.11.0 commit before running this check." >&2
    exit 1
}
tmp=$(mktemp -d previous_XXXXXXXX)
trap 'rm -rf "$tmp"' EXIT
git archive "$baseline" tests/driver tests/conformance.py tests/fixtures tests/wasm.mjs |
    tar -x -C "$tmp"
"${BAZEL:-../rattle/rattle/build/bazel}" build --jobs="${BAZEL_JOBS:-6}" "//$tmp/tests/driver:driver"
driver="$PWD/bazel-bin/$tmp/tests/driver/driver"
"$driver" public </dev/null
DRIVER="$driver" python3 "$tmp/tests/conformance.py"

mkdir "$tmp/wasm"
cp wasm/protocol.mjs "$tmp/wasm/"
ln -s "$PWD/build" "$tmp/build"
(cd "$tmp" && node tests/wasm.mjs)
echo 'v0.11.0 native and JavaScript consumers passed'
