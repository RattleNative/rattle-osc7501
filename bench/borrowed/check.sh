#!/usr/bin/env bash
# Test the shared decoder with allocation instrumentation in the Rust build.
set -euo pipefail
cd "$(dirname "$0")/../.."
out=build/borrowed
mkdir -p "$out"
if [[ $# == 0 ]]; then
    tests/compat.sh "$out"
    rustc --edition 2024 --crate-name osc7501 --crate-type rlib "$out/lib.rs" -o "$out/libosc7501.rlib"
fi
rustc --edition 2024 tests/allocations.rs --extern "osc7501=${1:-$out/libosc7501.rlib}" -o "$out/check"
python3 - <<'PY' | "$out/check"
import json
import sys
with open("tests/fixtures/parse.json", encoding="utf-8") as source:
    for case in json.load(source)["cases"]:
        body = case["body"].encode()
        sys.stdout.buffer.write(len(body).to_bytes(4, "little") + body)
PY
