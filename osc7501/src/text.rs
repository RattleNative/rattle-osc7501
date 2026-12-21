//! Base64 of single-line UTF-8. Check both the wire and decoded byte limits.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn single_line(text: &str) -> bool {
    !text
        .chars()
        .any(|c| c <= '\u{1f}' || ('\u{7f}'..='\u{9f}').contains(&c))
}

fn digit(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

pub(crate) fn decode(input: &[u8], limit: usize) -> Option<String> {
    let mut len = input.len();
    while len > 0 && input[len - 1] == b'=' {
        len -= 1;
    }
    if len % 4 == 1 || input.len() - len > 2 || (len < input.len() && input.len() % 4 != 0) {
        return None;
    }
    let mut out = Vec::new();
    let mut buffer = 0u16;
    let mut bits = 0u32;
    for &b in &input[..len] {
        buffer = (buffer << 6) | digit(b)? as u16;
        bits += 6;
        if bits >= 8 {
            if out.len() == limit {
                return None;
            }
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    if buffer & ((1 << bits) - 1) != 0 {
        return None;
    }
    let text = String::from_utf8(out).ok()?;
    if single_line(&text) { Some(text) } else { None }
}

pub(crate) fn append(out: &mut Vec<u8>, input: &[u8]) {
    for part in input.chunks(3) {
        let a = part[0] as usize;
        let b = part.get(1).copied().unwrap_or(0) as usize;
        let c = part.get(2).copied().unwrap_or(0) as usize;
        out.push(ALPHABET[a >> 2]);
        out.push(ALPHABET[((a & 3) << 4) | (b >> 4)]);
        out.push(if part.len() > 1 {
            ALPHABET[((b & 15) << 2) | (c >> 6)]
        } else {
            b'='
        });
        out.push(if part.len() > 2 {
            ALPHABET[c & 63]
        } else {
            b'='
        });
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
