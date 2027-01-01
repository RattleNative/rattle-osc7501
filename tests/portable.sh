#!/usr/bin/env bash
# Execute the native lane source with Rust portable SIMD on the runner's CPU.
set -euo pipefail
cd "$(dirname "$0")/.."
out=build/portable
mkdir -p "$out/borrowed" "$out/simd"
tests/compat.sh "$out" --portable-simd
flags=(--edition 2024 -O -Zcrate-attr='feature(portable_simd)')
rustc "${flags[@]}" --test --crate-name osc7501 "$out/lib.rs" -o "$out/unit"
"$out/unit"
build_suite() {
    local dir=$1
    mkdir -p "$dir/borrowed"
    # Keep source paths identical so temporary directory names cannot
    # change the generated code or data layout between paired builds.
    (cd "$dir" && rustc "${flags[@]}" --crate-type rlib --crate-name osc7501 lib.rs -o libosc7501.rlib)
    local suite_flags=("${flags[@]}" --extern "osc7501=$dir/libosc7501.rlib")
    rustc "${suite_flags[@]}" bench/src/main.rs -o "$dir/bench"
    rustc "${suite_flags[@]}" bench/borrowed/src/main.rs -o "$dir/borrowed/borrowed"
}
build_suite "$out"
driver_flags=("${flags[@]}" --extern "osc7501=$out/libosc7501.rlib")
rustc "${driver_flags[@]}" tests/driver/src/main.rs -o "$out/driver"
"$out/driver" public < /dev/null
DRIVER="$out/driver" python3 tests/conformance.py
"$out/driver" fuzz 0 10000 < /dev/null
rustc "${driver_flags[@]}" bench/simd/src/main.rs -o "$out/simd/simd"
baseline=()
if [[ -n ${1:-} ]]; then baseline=(--baseline "$1"); fi
python3 bench/track.py --bin-dir "$out" --save "$out/timings.json" "${baseline[@]}"

# Build only the previous library. Keep today's harness and compiler flags.
if [[ -n ${2:-} ]]; then
    base=$(git rev-parse --verify --end-of-options "$2^{commit}")
    tmp=$(mktemp -d "$out/base_XXXXXXXX")
    trap 'rm -rf "$tmp"' EXIT
    git archive "$base" osc7501/src | tar -x -C "$tmp"
    tests/compat.sh "$tmp" --portable-simd "$tmp/osc7501/src"
    build_suite "$tmp" >&2
    bench/run-paired.sh "$base" "$tmp" "$out" "${@:3}" | tee "$out/paired.txt"
fi
