#!/usr/bin/env bash
# Measure the Rust-compatible source separately from Rattle's proof checks.
set -euo pipefail
cd "$(dirname "$0")/.."
out=build/coverage
mkdir -p "$out"
rm -f "$out"/*.profraw
# Keep the line numbers. Only the Rattle attributes and contract clauses differ.
sed -E '/^#\[total\]$|^    ensures \{.*\}$/s/.*//' osc7501/src/lib.rt > "$out/lib.rs"
for file in osc7501/src/*.rs; do
    ln -sf "../../$file" "$out/"
done
flags=(--edition 2024 -C instrument-coverage --crate-name osc7501)
rustc "${flags[@]}" --test "$out/lib.rs" -o "$out/unit"
rustc "${flags[@]}" --crate-type rlib "$out/lib.rs" -o "$out/libosc7501.rlib"
rustc --edition 2024 -C instrument-coverage tests/driver/src/main.rs \
    --extern "osc7501=$out/libosc7501.rlib" -o "$out/driver"
export LLVM_PROFILE_FILE="$out/%m.profraw"
"$out/unit"
DRIVER="$out/driver" python3 tests/conformance.py
profdata=${LLVM_PROFDATA:-llvm-profdata}
cov=${LLVM_COV:-llvm-cov}
"$profdata" merge -sparse "$out"/*.profraw -o "$out/all.profdata"
opts=("$out/driver" -object "$out/unit" -instr-profile="$out/all.profdata" -ignore-filename-regex='(/tests/driver/|/rustc/|/rustlib/)')
"$cov" report "${opts[@]}" | tee "$out/report.txt"
awk '/^TOTAL / { seen = 1; if (($10 + 0) < 95) exit 1 } END { if (!seen) exit 1 }' "$out/report.txt"
"$cov" show "${opts[@]}" > "$out/lines.txt"
