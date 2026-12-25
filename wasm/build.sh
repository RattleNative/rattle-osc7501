#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --manifest-path wasm/Cargo.toml --locked --target-dir build/cargo \
    --target wasm32-unknown-unknown --release
cp build/cargo/wasm32-unknown-unknown/release/osc7501.wasm build/protocol.wasm
