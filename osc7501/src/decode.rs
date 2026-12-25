//! Apply size checks to every occurrence before resolving repeated keys.
use crate::model::*;
use crate::wire::trim;
use crate::{percent, text, valid_app};
use crate::parser::field;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    ToTerminal,
    ToProgram,
}

fn capabilities(body: &[u8]) -> Result<Message, Error> {
    let mut caps = Capabilities::default();
    for pair in body.split(|b| *b == b':').skip(1) {
        if let Some((key, val)) = field(pair, false)? {
            match key {
                b"states" => {
                    caps.states = val.split(|b| *b == b',').filter_map(State::parse).collect()
                }
                b"kinds" => {
                    caps.kinds = val.split(|b| *b == b',').filter_map(Kind::parse).collect()
                }
                _ => {}
            }
        }
    }
    Ok(Message::Reply(caps))
}

fn decoded(s: &[u8], limit: usize, error: Error) -> Result<Option<String>, Error> {
    if s.is_empty() {
        return Ok(None);
    }
    Ok(Some(text::decode(s, limit).ok_or(error)?))
}

fn report(body: &[u8]) -> Result<Message, Error> {
    let raw = crate::parser::collect(body)?;
    let id = if raw.id.is_empty() {
        None
    } else {
        Some(String::from_utf8(raw.id.to_vec()).map_err(|_| Error::Id)?)
    };
    // Even a clear must pass text validation before it can remove a record.
    let title = decoded(raw.title, MAX_TITLE, Error::Title)?;
    let msg = decoded(raw.msg, MAX_MSG, Error::Message)?;
    if raw.state == b"clear" {
        return Ok(Message::Clear(id));
    }
    let state = State::parse(raw.state).ok_or(Error::State)?;
    let app = if valid_app(raw.app) {
        String::from_utf8(raw.app.to_vec()).ok()
    } else {
        None
    };
    let kind = if state.allows_kind() { Kind::parse(raw.kind) } else { None };
    let n = percent(raw.progress);
    let progress = if state.allows_progress() && n <= 100 { Some(n) } else { None };
    Ok(Message::Report(Report {
        state,
        id,
        app,
        kind,
        progress,
        title,
        msg,
    }))
}

/// Parse a body after a VT parser has removed the prefix and terminator.
pub fn decode_body(body: &[u8], end: Terminator, direction: Direction) -> Result<Message, Error> {
    if body.len() > end.max_body() {
        return Err(Error::Limit);
    }
    if !crate::parser::intact(body) {
        return Err(Error::Framing);
    }
    let feature = trim(crate::parser::split(body, b':').0) == b"?";
    match direction {
        Direction::ToProgram => {
            if !feature {
                return Err(Error::Framing);
            }
            capabilities(body)
        }
        Direction::ToTerminal => {
            if trim(body) == b"?" {
                return Ok(Message::Query);
            }
            if feature {
                return Err(Error::Framing);
            }
            report(body)
        }
    }
}

/// Decode exactly one framed sequence. Use a scanner for mixed output.
pub fn decode(frame: &[u8], direction: Direction) -> Result<(Message, Terminator), Error> {
    let (body, end) = crate::wire::unframe(frame).ok_or(Error::Framing)?;
    Ok((decode_body(body, end, direction)?, end))
}
