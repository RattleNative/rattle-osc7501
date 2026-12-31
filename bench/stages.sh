#!/usr/bin/env bash
# Attach a local harness to the compatibility build without exporting internals.
set -euo pipefail
cd "$(dirname "$0")/.."
out=build/stages
tests/compat.sh "$out"
cat bench/stages.rs >> "$out/lib.rs"
rustc --edition 2024 -O "$out/lib.rs" -o "$out/stages"
"$out/stages" "${1:-100000}"
