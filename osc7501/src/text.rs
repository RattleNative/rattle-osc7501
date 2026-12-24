//! Base64 of single-line UTF-8. Check both the wire and decoded byte limits.
pub(crate) use crate::base64::append;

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
    let out = crate::base64::recover(&input[..len], size)?;
    let text = String::from_utf8(out).ok()?;
    if single_line(&text) { Some(text) } else { None }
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
    use crate::base64::{decode_block, digit, encode_block, symbol};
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

#[test]
fn unpadded_groups() {
    use crate::base64::recover;

    for n in 0..=12 {
        let input: Vec<u8> = (0..n).map(|i| (i * 71) as u8).collect();
        let mut wire = b"prefix".to_vec();
        append(&mut wire, &input);
        assert_eq!(&wire[..6], b"prefix");
        let mut symbols = &wire[6..];
        while symbols.last() == Some(&b'=') {
            symbols = &symbols[..symbols.len() - 1];
        }
        assert_eq!(recover(symbols, 0), Some(input));
        for i in 0..symbols.len() {
            let mut bad = symbols.to_vec();
            bad[i] = b'=';
            assert_eq!(recover(&bad, n), None);
        }
    }
    assert_eq!(recover(b"AAAAB", 0), None);
}
