#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
"${BAZEL:-../rattle/rattle/build/bazel}" test --jobs=6 --test_output=errors //osc7501 //osc7501:unit
"${RATTLE_WASM:-../rattle-wasm/build/sdk/rattle-wasm}" --compact osc7501/src/lib.rt osc7501 build/osc7501.wasm valid_id
node tests/id.mjs tests/fixtures/parse.json
