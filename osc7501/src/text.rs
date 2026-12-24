//! Base64 of single-line UTF-8. Check both the wire and decoded byte limits.
use crate::base64::{canonical_tail, decode_block, encode_block};

pub(crate) fn single_line(text: &str) -> bool {
    !text
        .chars()
        .any(|c| c <= '\u{1f}' || ('\u{7f}'..='\u{9f}').contains(&c))
}

pub(crate) fn decode(input: &[u8], limit: usize) -> Option<String> {
    let mut len = input.len();
    while len > 0 && input[len - 1] == b'=' {
        len -= 1;
    }
    let size = crate::base64::decoded_size(len, input.len())?;
    if size > limit {
        return None;
    }
    let mut out = Vec::with_capacity(size);
    for part in input[..len].chunks(4) {
        // 'A' represents the zero sextet omitted from a partial block.
        let (x, y, z) = decode_block(
            part[0],
            part[1],
            part.get(2).copied().unwrap_or(b'A'),
            part.get(3).copied().unwrap_or(b'A'),
        )?;
        if !canonical_tail(part.len(), y, z) {
            return None;
        }
        out.push(x);
        if part.len() > 2 {
            out.push(y);
        }
        if part.len() > 3 {
            out.push(z);
        }
    }
    let text = String::from_utf8(out).ok()?;
    if single_line(&text) { Some(text) } else { None }
}

pub(crate) fn append(out: &mut Vec<u8>, input: &[u8]) {
    for part in input.chunks(3) {
        let (w, x, y, z) = encode_block(
            part[0],
            part.get(1).copied().unwrap_or(0),
            part.get(2).copied().unwrap_or(0),
        );
        out.push(w);
        out.push(x);
        out.push(if part.len() > 1 { y } else { b'=' });
        out.push(if part.len() > 2 { z } else { b'=' });
    }
}

#[test]
fn padding_and_utf8() {
    for (raw, encoded) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("ab>", "YWI+"),
        ("✓", "4pyT"),
    ] {
        let mut wire = Vec::new();
        append(&mut wire, raw.as_bytes());
        assert_eq!(wire.as_slice(), encoded.as_bytes());
        assert_eq!(decode(&wire, raw.len()).as_deref(), Some(raw));
    }
    assert_eq!(decode(b"Zm8", 2).as_deref(), Some("fo"));
    assert!(decode(b"Zm8=", 1).is_none());
    for s in [
        "A", "AA=", "AAA==", "AA=A", "QR==", "QUJ", "//4=", "AA==", "Cg", "fw==", "woU=",
    ] {
        assert!(decode(s.as_bytes(), 8).is_none());
    }
}

#[test]
fn alphabet_and_partial_blocks() {
    use crate::base64::{digit, symbol};
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for byte in 0..=255u8 {
        let index = alphabet.iter().position(|b| *b == byte);
        assert_eq!(digit(byte) as usize, index.unwrap_or(64));
        if let Some(n) = index {
            assert_eq!(symbol(n as u8), byte);
        }
    }
    for x in 0..=255u8 {
        for y in 0..=255u8 {
            let (a, b, c, d) = encode_block(x, y, 0);
            assert_eq!(decode_block(a, b, c, d), Some((x, y, 0)));
        }
    }
    for bad in ["?AAA", "A?AA", "AA?A", "AAA?", "QQ==="] {
        assert!(decode(bad.as_bytes(), 4).is_none());
    }
}

#[test]
fn padding_lengths() {
    for n in 0..=16 {
        for total in 0..=20 {
            let padded = (n + 3) / 4 * 4;
            let expected = if n % 4 != 1 && (total == n || total == padded) {
                Some(n * 3 / 4)
            } else {
                None
            };
            assert_eq!(crate::base64::decoded_size(n, total), expected);
        }
    }
    assert_eq!(crate::base64::decoded_size(usize::MAX, usize::MAX), Some(usize::MAX / 4 * 3 + 2));
}
