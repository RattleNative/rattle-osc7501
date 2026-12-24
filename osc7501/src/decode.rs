//! Apply size checks to every occurrence before resolving repeated keys.
use crate::model::*;
use crate::{percent, text, valid_app, valid_id};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    ToTerminal,
    ToProgram,
}

fn trim(mut s: &[u8]) -> &[u8] {
    while matches!(s.first(), Some(b' ' | b'\t')) {
        s = &s[1..];
    }
    while matches!(s.last(), Some(b' ' | b'\t')) {
        s = &s[..s.len() - 1];
    }
    s
}

fn field(pair: &[u8], is_report: bool) -> Result<Option<(&[u8], &[u8])>, Error> {
    let Some(eq) = pair.iter().position(|b| *b == b'=') else {
        return Ok(None);
    };
    let k = trim(&pair[..eq]);
    let v = trim(&pair[eq + 1..]);
    if k.len() > 16 {
        return Err(Error::Limit);
    }
    if k.is_empty() || !k.iter().all(|b| b.is_ascii_lowercase()) {
        return Ok(None);
    }
    if is_report {
        match k {
            b"id" if !valid_id(v) => return Err(Error::Id),
            b"app" if v.len() > 32 => return Err(Error::Limit),
            b"title" if v.len() > 256 => return Err(Error::Limit),
            b"msg" if v.len() > 2732 => return Err(Error::Limit),
            _ => {}
        }
    }
    if !v
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || b"_.,+/=-".contains(b))
    {
        return Ok(None);
    }
    Ok(Some((k, v)))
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
    let mut state = &b""[..];
    let mut id = None;
    let mut app = None;
    let mut kind = None;
    let mut progress = None;
    let mut title = &b""[..];
    let mut msg = &b""[..];
    for pair in body.split(|b| *b == b':') {
        let Some((k, v)) = field(pair, true)? else {
            continue;
        };
        match k {
            b"state" => state = v,
            b"id" => id = Some(String::from_utf8(v.to_vec()).map_err(|_| Error::Id)?),
            b"app" => {
                app = if valid_app(v) {
                    String::from_utf8(v.to_vec()).ok()
                } else {
                    None
                }
            }
            b"kind" => kind = Kind::parse(v),
            b"progress" => {
                let n = percent(v);
                progress = if n <= 100 { Some(n) } else { None };
            }
            b"title" => title = v,
            b"msg" => msg = v,
            _ => {}
        }
    }
    // Even a clear must pass text validation before it can remove a record.
    let title = decoded(title, MAX_TITLE, Error::Title)?;
    let msg = decoded(msg, MAX_MSG, Error::Message)?;
    if state == b"clear" {
        return Ok(Message::Clear(id));
    }
    let state = State::parse(state).ok_or(Error::State)?;
    if state != State::Blocked {
        kind = None;
    }
    if !matches!(state, State::Working | State::Blocked) {
        progress = None;
    }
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
    if body.iter().any(|b| matches!(*b, 7 | 24 | 26 | 27)) {
        return Err(Error::Framing);
    }
    let feature = trim(body.split(|b| *b == b':').next().unwrap_or_default()) == b"?";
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
    let rest = frame.strip_prefix(PREFIX).ok_or(Error::Framing)?;
    for end in [Terminator::St, Terminator::Bel] {
        if let Some(body) = rest.strip_suffix(end.bytes()) {
            return Ok((decode_body(body, end, direction)?, end));
        }
    }
    Err(Error::Framing)
}

#[test]
fn role_and_frame() {
    let frame = b"\x1b]7501;?\x07";
    assert_eq!(
        decode(frame, Direction::ToTerminal),
        Ok((Message::Query, Terminator::Bel))
    );
    assert_eq!(
        decode(frame, Direction::ToProgram),
        Ok((Message::Reply(Capabilities::default()), Terminator::Bel))
    );
    for bad in [
        "",
        "\x1b]7501;state=done",
        "\x1b]7501;state=idle\x07x\x07",
        "\x1b]7501;?:states=idle\x07",
    ] {
        assert!(decode(bad.as_bytes(), Direction::ToTerminal).is_err());
    }
    assert!(decode(b"\x1b]7501;state=done\x07", Direction::ToProgram).is_err());
}

#[test]
fn duplicates_and_limits() {
    for bad in [
        "state=clear:id=:id=ok",
        "state=clear:msg=A",
        "state=done:app=123456789012345678901234567890123!",
    ] {
        assert!(decode_body(bad.as_bytes(), Terminator::St, Direction::ToTerminal).is_err());
    }
    let message = decode_body(
        b"state=idle:msg=A:msg=SGk",
        Terminator::Bel,
        Direction::ToTerminal,
    )
    .unwrap();
    let mut expected = Report::new(State::Idle);
    expected.msg = Some("Hi".to_string());
    assert_eq!(message, Message::Report(expected));
}

#[test]
fn count_wire_bytes_and_ignore_bad_reply_pairs() {
    let mut body = b"state=done:x=".to_vec();
    body.resize(Terminator::Bel.max_body(), b'a');
    assert!(decode_body(&body, Terminator::Bel, Direction::ToTerminal).is_ok());
    assert_eq!(
        decode_body(&body, Terminator::St, Direction::ToTerminal),
        Err(Error::Limit)
    );
    assert_eq!(
        decode_body(
            b"?:bad:states=idle!:kinds=auth",
            Terminator::St,
            Direction::ToProgram
        ),
        Ok(Message::Reply(Capabilities {
            states: Capabilities::default().states,
            kinds: vec![Kind::Auth]
        }))
    );
}

#[test]
fn only_a_standalone_question_mark_selects_feature_detection() {
    for body in ["?bad:state=done", "?=bad:state=done", " ?x :state=done"] {
        assert_eq!(
            decode_body(body.as_bytes(), Terminator::St, Direction::ToTerminal),
            Ok(Message::Report(Report::new(State::Done)))
        );
        assert_eq!(
            decode_body(body.as_bytes(), Terminator::St, Direction::ToProgram),
            Err(Error::Framing)
        );
    }
    assert_eq!(
        decode_body(b" ? :state=done", Terminator::St, Direction::ToTerminal),
        Err(Error::Framing)
    );
}
