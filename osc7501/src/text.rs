//! Base64 of single-line UTF-8. Check both the wire and decoded byte limits.
pub(crate) use crate::base64::append;

pub(crate) fn single_line(text: &str) -> bool {
    !text
        .chars()
        .any(|c| c <= '\u{1f}' || ('\u{7f}'..='\u{9f}').contains(&c))
}

pub(crate) fn decode(input: &[u8], limit: usize) -> Option<String> {
    let out = crate::base64::decode(input, limit)?;
    let text = String::from_utf8(out).ok()?;
    if single_line(&text) { Some(text) } else { None }
}
