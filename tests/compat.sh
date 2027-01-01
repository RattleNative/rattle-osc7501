#!/usr/bin/env bash
# Preserve line numbers and fail closed if a future contract needs new syntax.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$1
mkdir -p "$out"
for file in "${3:-osc7501/src}"/*.rt; do
    sed -E '/^    ghost indexed: \{.*\},$/s/.*//; /^#!\[dialect\(Rust\)\]$|^#!\[total\]$|^ *#\[(total|partial|derive\(Drop\))\]$|^ +(ensures|requires)( [a-z_]+)? \{.*\}$/s/.*//' "$file" > "$out/$(basename "$file" .rt).rs"
done
if [[ ${2:-} == --portable-simd ]]; then exit 0; fi
# Stable Rust and Wasm use the scalar alphabet with the same block layout.
cat >"$out/lanes.rs" <<'RS'
pub(crate) fn digits(input: &[u8]) -> [u8; 16] {
    std::array::from_fn(|i| crate::base64::digit(input[i]))
}

pub(crate) fn digits32(input: &[u8]) -> [u8; 32] {
    std::array::from_fn(|i| crate::base64::digit(input[i]))
}

pub(crate) fn valid(ds: &[u8; 16]) -> bool {
    ds.iter().all(|&d| d < 64)
}

pub(crate) fn valid32(ds: &[u8; 32]) -> bool {
    ds.iter().all(|&d| d < 64)
}

pub(crate) fn pack(ds: &[u8; 16]) -> [u8; 16] {
    pack_words(ds)
}

pub(crate) fn pack32(ds: &[u8; 32]) -> [u8; 32] {
    pack_words(ds)
}

fn pack_words<const N: usize>(ds: &[u8; N]) -> [u8; N] {
    let mut result = [0; N];
    for (src, dst) in ds.chunks_exact(4).zip(result.chunks_exact_mut(4)) {
        let word = src.iter().fold(0u32, |n, &b| n * 64 + b as u32);
        dst.copy_from_slice(&word.to_le_bytes());
    }
    result
}

pub(crate) fn find(input: &[u8], sep: u8) -> usize {
    input[..16].iter().position(|&b| b == sep).unwrap_or(16)
}

pub(crate) fn find8(input: &[u8], sep: u8) -> usize {
    input[..8].iter().position(|&b| b == sep).unwrap_or(8)
}

pub(crate) fn compact(words: &[u8; 16]) -> [u8; 12] {
    std::array::from_fn(|i| words[4 * (i / 3) + 2 - i % 3])
}

pub(crate) fn compact32(first: &[u8], second: &[u8]) -> [u8; 24] {
    let mut bytes = [0; 24];
    bytes[..12].copy_from_slice(&compact(first.try_into().unwrap()));
    bytes[12..].copy_from_slice(&compact(second.try_into().unwrap()));
    bytes
}

pub(crate) fn printable8(input: &[u8]) -> bool {
    input[..8].iter().all(|&b| (32..127).contains(&b))
}
RS
