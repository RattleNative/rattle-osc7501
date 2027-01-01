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
rustc "${flags[@]}" --crate-type rlib --crate-name osc7501 "$out/lib.rs" -o "$out/libosc7501.rlib"
flags+=(--extern "osc7501=$out/libosc7501.rlib")
rustc "${flags[@]}" tests/driver/src/main.rs -o "$out/driver"
"$out/driver" public < /dev/null
DRIVER="$out/driver" python3 tests/conformance.py
"$out/driver" fuzz 0 10000 < /dev/null
rustc "${flags[@]}" bench/src/main.rs -o "$out/bench"
rustc "${flags[@]}" bench/borrowed/src/main.rs -o "$out/borrowed/borrowed"
rustc "${flags[@]}" bench/simd/src/main.rs -o "$out/simd/simd"
baseline=()
if [[ -n ${1:-} ]]; then baseline=(--baseline "$1"); fi
python3 bench/track.py --bin-dir "$out" --save "$out/timings.json" "${baseline[@]}"
