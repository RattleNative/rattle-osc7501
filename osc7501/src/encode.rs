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
    if r.kind.is_some() && r.state != State::Blocked {
        return Err(Error::Kind);
    }
    if let Some(n) = r.progress {
        if n > 100 || !matches!(r.state, State::Working | State::Blocked) {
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

#[test]
fn exact_report() {
    let mut r = Report::new(State::Blocked);
    r.id = Some("build/test".to_string());
    r.msg = Some("Why?".to_string());
    r.progress = Some(0);
    r.kind = Some(Kind::Question);
    let wire = encode(&Message::Report(r), Terminator::St).unwrap();
    assert_eq!(
        wire.as_slice(),
        b"\x1b]7501;state=blocked:id=build/test:kind=question:progress=0:msg=V2h5Pw==\x1b\\"
    );
    assert_eq!(
        encode(&Message::Query, Terminator::Bel).unwrap().as_slice(),
        b"\x1b]7501;?\x07"
    );
}

#[test]
fn reject_bad_fields() {
    let mut r = Report::new(State::Idle);
    r.kind = Some(Kind::Auth);
    assert_eq!(validate(&r), Err(Error::Kind));
    r.kind = None;
    r.progress = Some(1);
    assert_eq!(validate(&r), Err(Error::Progress));
    r.state = State::Working;
    r.progress = Some(101);
    assert_eq!(validate(&r), Err(Error::Progress));
    r.progress = None;
    r.title = Some("a\nb".to_string());
    assert_eq!(validate(&r), Err(Error::Title));
    r.title = None;
    r.msg = Some("a".repeat(2049));
    assert_eq!(validate(&r), Err(Error::Message));
    r.app = Some("a:b".to_string());
    assert_eq!(validate(&r), Err(Error::App));
    assert_eq!(validate_id(Some("")), Err(Error::Id));
}

#[test]
fn reply_limits_include_framing() {
    // With 815 idle entries, the lists fit before the closing fields are added.
    for n in [815, 820] {
        let caps = Capabilities {
            states: vec![State::Idle; n],
            kinds: Vec::new(),
        };
        assert_eq!(
            encode(&Message::Reply(caps), Terminator::St),
            Err(Error::Limit)
        );
    }
    let caps = Capabilities {
        states: Vec::new(),
        kinds: vec![Kind::Auth; 820],
    };
    assert_eq!(
        encode(&Message::Reply(caps), Terminator::Bel),
        Err(Error::Limit)
    );
}

#[test]
fn largest_canonical_report() {
    let msg = Message::Report(Report {
        state: State::Blocked,
        id: Some(("a".repeat(32) + "/").repeat(3) + &"d".repeat(29)),
        kind: Some(Kind::Permission),
        progress: Some(100),
        app: Some("a".repeat(32)),
        title: Some("t".repeat(MAX_TITLE)),
        msg: Some("m".repeat(MAX_MSG)),
    });
    for end in [Terminator::St, Terminator::Bel] {
        let wire = encode(&msg, end).unwrap();
        assert_eq!(wire.len(), 3218 + end.bytes().len());
        assert_eq!(
            crate::decode(&wire, crate::Direction::ToTerminal),
            Ok((msg.clone(), end))
        );
    }
}
