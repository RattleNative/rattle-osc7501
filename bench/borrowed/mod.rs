// Experimental child of the Rust compatibility decoder. The released
// library exports only owned messages.
use super::*;

pub enum MessageRef<'a> {
    Report {
        state: State,
        id: Option<&'a str>,
        app: Option<&'a str>,
        kind: Option<Kind>,
        progress: Option<u8>,
        title: Option<String>,
        msg: Option<String>,
    },
    Clear(Option<&'a str>),
    Query,
    Reply(Capabilities),
}

impl MessageRef<'_> {
    pub fn into_owned(self) -> Message {
        match self {
            Self::Report {
                state,
                id,
                app,
                kind,
                progress,
                title,
                msg,
            } => Message::Report(Report {
                state,
                id: own(id),
                app: own(app),
                kind,
                progress,
                title,
                msg,
            }),
            Self::Clear(id) => Message::Clear(own(id)),
            Self::Query => Message::Query,
            Self::Reply(caps) => Message::Reply(caps),
        }
    }
}

pub fn decode_ref(
    frame: &[u8],
    direction: Direction,
) -> Result<(MessageRef<'_>, Terminator), Error> {
    let (body, end) = crate::wire::unframe(frame).ok_or(Error::Framing)?;
    if body.len() > end.max_body() {
        return Err(Error::Limit);
    }
    if !crate::parser::intact(body) {
        return Err(Error::Framing);
    }
    let (feature, query) = markers(body);
    if direction == Direction::ToProgram {
        if !feature {
            return Err(Error::Framing);
        }
        let Message::Reply(caps) = capabilities(body)? else {
            unreachable!()
        };
        return Ok((MessageRef::Reply(caps), end));
    }
    if query {
        return Ok((MessageRef::Query, end));
    }
    if feature {
        return Err(Error::Framing);
    }
    let raw = crate::parser::collect(body)?;
    let id = identifier(raw.id)?;
    let title = decoded(raw.title, MAX_TITLE, Error::Title)?;
    let msg = decoded(raw.msg, MAX_MSG, Error::Message)?;
    if raw.state == b"clear" {
        return Ok((MessageRef::Clear(id), end));
    }
    let state = State::parse(raw.state).ok_or(Error::State)?;
    let app = if valid_app(raw.app) {
        str::from_utf8(raw.app).ok()
    } else {
        None
    };
    let kind = if state.allows_kind() {
        Kind::parse(raw.kind)
    } else {
        None
    };
    let n = percent(raw.progress);
    let progress = (state.allows_progress() && n <= 100).then_some(n);
    Ok((
        MessageRef::Report {
            state,
            id,
            app,
            kind,
            progress,
            title,
            msg,
        },
        end,
    ))
}
