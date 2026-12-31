#!/usr/bin/env bash
# Run after check.sh and wasm/check.sh, using the same checkout.
set -euo pipefail
cd "$(dirname "$0")/.."
out=build/differential
tests/compat.sh "$out"
rustc --edition 2024 --crate-name osc7501 --crate-type rlib "$out/lib.rs" -o "$out/libosc7501.rlib"
rustc --edition 2024 tests/driver/src/main.rs --extern "osc7501=$out/libosc7501.rlib" -o "$out/driver"
rustc --edition 2024 tests/allocations.rs --extern "osc7501=$out/libosc7501.rlib" -o "$out/allocations"
"$out/allocations"
bench/borrowed/check.sh
node tests/differential.mjs
node tests/api/wire.mjs bazel-bin/tests/driver/driver "$out/driver"
node tests/api/errors.mjs bazel-bin/tests/driver/driver "$out/driver"
