#!/usr/bin/env bash
# Compare the candidate with the reviewed declarations from v0.12.0.
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="$PWD/build/api-target"
out=$(mktemp -d)
trap 'rm -r -- "$out"' EXIT
tests/compat.sh "$out"
cargo test --locked --manifest-path tests/api/Cargo.toml
cargo run --quiet --locked --manifest-path tests/api/Cargo.toml -- "$out" > build/api.txt
diff -u tests/api/v0.12.0.txt build/api.txt
