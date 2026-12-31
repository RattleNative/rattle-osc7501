#!/usr/bin/env bash
# Keep the v0.12.0 baseline immutable and check additions separately.
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="$PWD/build/api-target"
out=$(mktemp -d)
trap 'rm -r -- "$out"' EXIT
tests/compat.sh "$out"
cargo test --locked --manifest-path tests/api/Cargo.toml
cargo run --quiet --locked --manifest-path tests/api/Cargo.toml -- "$out" > build/api.txt
LC_ALL=C sort tests/api/v0.12.0.txt tests/api/borrowed.txt > "$out/expected.txt"
diff -u "$out/expected.txt" build/api.txt
