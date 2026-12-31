//! Experimental full quartets only. The production decoder also handles
//! padding, canonical tails, size limits, UTF-8 and control characters.
use std::simd::ToBytes;
use std::simd::prelude::*;
use std::time::Instant;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn scalar(input: &[u8]) -> Option<[u8; 12]> {
    let mut out = [0; 12];
    for i in 0..4 {
        let mut bits = 0u32;
        for &b in &input[i * 4..i * 4 + 4] {
            let d = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            bits = (bits << 6) | d as u32;
        }
        out[i * 3..i * 3 + 3].copy_from_slice(&bits.to_be_bytes()[1..]);
    }
    Some(out)
}

fn vector(input: &[u8]) -> Option<[u8; 12]> {
    let b = u8x16::from_slice(input);
    let upper = b - u8x16::splat(b'A');
    let lower = b - u8x16::splat(b'a');
    let number = b - u8x16::splat(b'0');
    let mut d = b
        .simd_eq(u8x16::splat(b'/'))
        .select(u8x16::splat(63), u8x16::splat(64));
    d = b.simd_eq(u8x16::splat(b'+')).select(u8x16::splat(62), d);
    d = number
        .simd_lt(u8x16::splat(10))
        .select(number + u8x16::splat(52), d);
    d = lower
        .simd_lt(u8x16::splat(26))
        .select(lower + u8x16::splat(26), d);
    d = upper.simd_lt(u8x16::splat(26)).select(upper, d);
    if d.simd_eq(u8x16::splat(64)).any() {
        return None;
    }

    // Put each quartet in one word, then remove the two unused bits per sextet.
    let words = u32x4::from_le_bytes(simd_swizzle!(
        d,
        [3, 2, 1, 0, 7, 6, 5, 4, 11, 10, 9, 8, 15, 14, 13, 12]
    ));
    let packed = ((words & u32x4::splat(0x3f000000)) >> 6)
        | ((words & u32x4::splat(0x003f0000)) >> 4)
        | ((words & u32x4::splat(0x00003f00)) >> 2)
        | (words & u32x4::splat(0x0000003f));
    let bytes = simd_swizzle!(
        packed.to_le_bytes(),
        [2, 1, 0, 6, 5, 4, 10, 9, 8, 14, 13, 12, 0, 0, 0, 0]
    );
    let mut out = [0; 12];
    out.copy_from_slice(&bytes.to_array()[..12]);
    Some(out)
}

fn main() {
    let rounds: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    assert!(rounds > 0);
    let mut block = *b"UnVubmluZyB0ZXN0";
    assert_eq!(vector(&block), Some(*b"Running test"));
    for i in 0..16 {
        let saved = block[i];
        for b in 0..=255u8 {
            block[i] = b;
            assert_eq!(scalar(&block), vector(&block));
        }
        block[i] = saved;
    }
    // Every output byte joins two sextets. Cover every such pair in every quartet.
    for i in 0..15 {
        if i % 4 == 3 {
            continue;
        }
        for &a in ALPHABET {
            for &b in ALPHABET {
                block[i] = a;
                block[i + 1] = b;
                assert_eq!(scalar(&block), vector(&block));
            }
        }
    }
    let mut data = Vec::new();
    for i in 0..160 {
        for j in 0..16 {
            data.push(ALPHABET[(i * 17 + j * 13) % 64]);
        }
    }
    for block in data.chunks_exact(16) {
        assert_eq!(scalar(block), vector(block));
    }
    println!("workload\toperations\tns/op\tchecksum");
    let a = measure("scalar", rounds, &data, scalar);
    let b = measure("vector", rounds, &data, vector);
    assert_eq!(a, b);
}

fn measure(
    name: &str,
    rounds: usize,
    input: &[u8],
    unpack: impl Fn(&[u8]) -> Option<[u8; 12]>,
) -> usize {
    let start = Instant::now();
    let mut checksum = 0;
    for i in 0..rounds {
        let mut out = Vec::with_capacity(1920);
        for block in input.chunks_exact(16) {
            out.extend_from_slice(&unpack(block).unwrap());
        }
        checksum += out[i % out.len()] as usize;
    }
    println!(
        "{}\t{}\t{}\t{}",
        name,
        rounds,
        start.elapsed().as_nanos() / rounds as u128,
        checksum
    );
    checksum
}
