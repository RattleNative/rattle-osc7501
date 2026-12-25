//! Strict writer. Reject inconsistent fields instead of silently losing data.
use crate::model::*;
use crate::{text, valid_app, valid_id};

pub(crate) fn validate_id(id: Option<&str>) -> Result<(), Error> {
    if let Some(path) = id {
        if !valid_id(path.as_bytes()) {
            return Err(Error::Id);
        }
    }
    Ok(())
}

fn valid_text(value: &Option<String>, limit: usize) -> bool {
    match value {
        None => true,
        Some(s) => !s.is_empty() && s.len() <= limit && text::single_line(s),
    }
}

pub(crate) fn validate(r: &Report) -> Result<(), Error> {
    validate_id(r.id.as_deref())?;
    if let Some(app) = &r.app {
        if !valid_app(app.as_bytes()) {
            return Err(Error::App);
        }
    }
    if r.kind.is_some() && !r.state.allows_kind() {
        return Err(Error::Kind);
    }
    if let Some(n) = r.progress {
        if n > 100 || !r.state.allows_progress() {
            return Err(Error::Progress);
        }
    }
    if !valid_text(&r.title, MAX_TITLE) {
        return Err(Error::Title);
    }
    if !valid_text(&r.msg, MAX_MSG) {
        return Err(Error::Message);
    }
    Ok(())
}

fn field(out: &mut Vec<u8>, key: &[u8], value: &str) {
    out.extend_from_slice(key);
    out.extend_from_slice(value.as_bytes());
}

/// Return one complete frame. No bytes are written to a terminal.
pub fn encode(message: &Message, end: Terminator) -> Result<Vec<u8>, Error> {
    let out = match message {
        Message::Report(r) => {
            validate(r)?;
            crate::wire::frame(r, end)
        }
        Message::Clear(id) => {
            validate_id(id.as_deref())?;
            let mut out = PREFIX.to_vec();
            out.extend_from_slice(b"state=clear");
            if let Some(s) = id {
                field(&mut out, b":id=", s);
            }
            out.extend_from_slice(end.bytes());
            out
        }
        Message::Query => {
            let mut out = PREFIX.to_vec();
            out.push(b'?');
            out.extend_from_slice(end.bytes());
            out
        }
        Message::Reply(caps) => {
            let mut out = PREFIX.to_vec();
            out.extend_from_slice(b"?:states=");
            for (i, s) in caps.states.iter().enumerate() {
                if i != 0 {
                    out.push(b',');
                }
                out.extend_from_slice(s.name().as_bytes());
                if out.len() > MAX_SEQUENCE {
                    return Err(Error::Limit);
                }
            }
            out.extend_from_slice(b":kinds=");
            for (i, k) in caps.kinds.iter().enumerate() {
                if i != 0 {
                    out.push(b',');
                }
                out.extend_from_slice(k.name().as_bytes());
                if out.len() > MAX_SEQUENCE {
                    return Err(Error::Limit);
                }
            }
            out.extend_from_slice(end.bytes());
            out
        }
    };
    if out.len() > MAX_SEQUENCE {
        return Err(Error::Limit);
    }
    Ok(out)
}

/// Build a feature query followed by primary device attributes (DA1).
/// The host owns the terminal, reply deadline, and unrelated input bytes.
pub fn feature_probe(end: Terminator) -> Vec<u8> {
    let mut bytes = PREFIX.to_vec();
    bytes.push(b'?');
    bytes.extend_from_slice(end.bytes());
    bytes.extend_from_slice(b"\x1b[c");
    bytes
}
