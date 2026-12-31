#!/usr/bin/env bash
# Preserve line numbers and fail closed if a future contract needs new syntax.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$1
mkdir -p "$out"
for file in osc7501/src/*.rt; do
    sed -E '/^    ghost indexed: \{.*\},$/s/.*//; /^#!\[dialect\(Rust\)\]$|^#!\[total\]$|^ *#\[(total|partial|derive\(Drop\))\]$|^ +(ensures|requires)( [a-z_]+)? \{.*\}$/s/.*//' "$file" > "$out/$(basename "$file" .rt).rs"
done
