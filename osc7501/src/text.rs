//! Base64 of single-line UTF-8. Check both the wire and decoded byte limits.
use crate::base64::{digit, join, split, symbol};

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
    if len % 4 == 1 || input.len() - len > 2 || (len < input.len() && input.len() % 4 != 0) {
        return None;
    }
    // A partial block can only be the last one. Its unused bits must be zero.
    let size = len / 4 * 3 + (len % 4).saturating_sub(1);
    if size > limit {
        return None;
    }
    let mut out = Vec::with_capacity(size);
    for part in input[..len].chunks(4) {
        let a = digit(part[0]);
        let b = digit(part[1]);
        let c = part.get(2).map(|v| digit(*v)).unwrap_or(0);
        let d = part.get(3).map(|v| digit(*v)).unwrap_or(0);
        let (x, y, z) = join(a, b, c, d)?;
        if (part.len() == 2 && y != 0) || (part.len() < 4 && z != 0) {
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
        let (w, x, y, z) = split(
            part[0],
            part.get(1).copied().unwrap_or(0),
            part.get(2).copied().unwrap_or(0),
        );
        out.push(symbol(w));
        out.push(symbol(x));
        out.push(if part.len() > 1 { symbol(y) } else { b'=' });
        out.push(if part.len() > 2 { symbol(z) } else { b'=' });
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
            let (a, b, c, d) = split(x, y, 0);
            assert_eq!(join(a, b, c, d), Some((x, y, 0)));
        }
    }
    for bad in ["?AAA", "A?AA", "AA?A", "AAA?", "QQ==="] {
        assert!(decode(bad.as_bytes(), 4).is_none());
    }
}
