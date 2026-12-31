#!/usr/bin/env bash
# Keep this experiment out of the native and published Rust APIs.
set -euo pipefail
cd "$(dirname "$0")/../.."
out=build/borrowed
tests/compat.sh "$out"
mkdir -p "$out/decode"
cp bench/borrowed/mod.rs "$out/decode/borrowed.rs"
printf '\npub mod borrowed;\n' >> "$out/decode.rs"
printf '\npub use decode::borrowed::{MessageRef, decode_ref};\n' >> "$out/lib.rs"
rustc --edition 2024 --crate-name osc7501 --crate-type rlib "$out/lib.rs" -o "$out/libosc7501.rlib"
rustc --edition 2024 --cfg borrowed tests/allocations.rs --extern "osc7501=$out/libosc7501.rlib" -o "$out/check"
python3 - <<'PY' | "$out/check"
import json
import sys
with open("tests/fixtures/parse.json", encoding="utf-8") as source:
    for case in json.load(source)["cases"]:
        body = case["body"].encode()
        sys.stdout.buffer.write(len(body).to_bytes(4, "little") + body)
PY
