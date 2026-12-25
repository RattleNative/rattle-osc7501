#!/usr/bin/env bash
# Instrument only the host test executable and report just the bridge source.
set -euo pipefail
cd "$(dirname "$0")/.."
out=build/bridge-coverage
mkdir -p "$out"
cargo rustc --manifest-path wasm/Cargo.toml --locked --profile test --lib \
    --features bridge-tests --message-format=json -- -C instrument-coverage > "$out/artifacts.jsonl"
runner=$(python3 - "$out/artifacts.jsonl" <<'PY'
import json
import sys

with open(sys.argv[1]) as lines:
    runner, = (a["executable"] for a in map(json.loads, lines)
               if a.get("executable") and a["profile"]["test"] and a["target"]["name"] == "osc7501")
print(runner)
PY
)
LLVM_PROFILE_FILE="$out/bridge.profraw" "$runner" adapter::tests::
"${LLVM_PROFDATA:-llvm-profdata}" merge -sparse "$out/bridge.profraw" -o "$out/bridge.profdata"
opts=("$runner" -instr-profile="$out/bridge.profdata" "$PWD/wasm/adapter.rs")
"${LLVM_COV:-llvm-cov}" report "${opts[@]}" | tee "$out/report.txt"
"${LLVM_COV:-llvm-cov}" show "${opts[@]}" > "$out/lines.txt"
awk '/^TOTAL / {
    seen = 1
    if (!$2 || !$5 || !$8 || ($4 + 0) < 97 || ($7 + 0) < 100 || ($10 + 0) < 99) exit 1
} END { if (!seen) exit 1 }' "$out/report.txt"
