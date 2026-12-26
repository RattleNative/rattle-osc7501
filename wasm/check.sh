#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test --manifest-path wasm/Cargo.toml --locked
wasm/build.sh
node tests/api/javascript.mjs
node tests/api/wire.mjs
node tests/api/errors.mjs
node --test --experimental-test-coverage --test-coverage-include=wasm/protocol.mjs \
    --test-coverage-lines=99 --test-coverage-functions=100 --test-coverage-branches=95 tests/wasm.mjs
