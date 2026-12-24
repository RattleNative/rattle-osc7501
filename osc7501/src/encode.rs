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

fn report(out: &mut Vec<u8>, r: &Report) -> Result<(), Error> {
    validate(r)?;
    field(out, b"state=", r.state.name());
    if let Some(s) = &r.id {
        field(out, b":id=", s);
    }
    if let Some(k) = r.kind {
        field(out, b":kind=", k.name());
    }
    if let Some(p) = r.progress {
        out.extend_from_slice(b":progress=");
        out.extend_from_slice(&crate::print_percent(p));
    }
    if let Some(s) = &r.app {
        field(out, b":app=", s);
    }
    if let Some(s) = &r.title {
        out.extend_from_slice(b":title=");
        text::append(out, s.as_bytes());
    }
    if let Some(s) = &r.msg {
        out.extend_from_slice(b":msg=");
        text::append(out, s.as_bytes());
    }
    Ok(())
}

/// Return one complete frame. No bytes are written to a terminal.
pub fn encode(message: &Message, end: Terminator) -> Result<Vec<u8>, Error> {
    let mut out = PREFIX.to_vec();
    match message {
        Message::Report(r) => report(&mut out, r)?,
        Message::Clear(id) => {
            validate_id(id.as_deref())?;
            out.extend_from_slice(b"state=clear");
            if let Some(s) = id {
                field(&mut out, b":id=", s);
            }
        }
        Message::Query => out.push(b'?'),
        Message::Reply(caps) => {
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
        }
    }
    out.extend_from_slice(end.bytes());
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
