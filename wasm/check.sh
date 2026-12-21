#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test --manifest-path wasm/Cargo.toml --locked
cargo build --manifest-path wasm/Cargo.toml --locked --target-dir build/cargo \
    --target wasm32-unknown-unknown --release
cp build/cargo/wasm32-unknown-unknown/release/osc7501.wasm build/protocol.wasm
node --test --experimental-test-coverage --test-coverage-include=wasm/protocol.mjs \
    --test-coverage-lines=99 --test-coverage-functions=100 --test-coverage-branches=95 tests/wasm.mjs
