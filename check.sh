#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
python3 tests/test_contracts.py
python3 tests/contracts.py
bazel="${BAZEL:-../rattle/rattle/build/bazel}"
"$bazel" test --jobs="${BAZEL_JOBS:-6}" --test_output=errors //osc7501 //osc7501:unit //tests/driver //examples/status
python3 tests/conformance.py
bazel-bin/tests/driver/driver public < /dev/null
bazel-bin/tests/driver/driver fuzz 0 "${FUZZ_CASES:-10000}" < /dev/null
bazel-bin/examples/status/status
if [[ ${1:-} == --wasm ]]; then
    "${RATTLE_WASM:-../rattle-wasm/build/sdk/rattle-wasm}" --compact \
        osc7501/src/lib.rt osc7501 build/osc7501.wasm valid_id percent in_subtree
    node tests/fields.mjs tests/fixtures/parse.json
fi
