//! Owned reports can outlive the input buffer. None addresses the root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    target_arch = "wasm32",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase", deny_unknown_fields)
)]
pub enum State {
    Idle,
    Working,
    Done,
    Blocked,
    Error,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Working => "working",
            Self::Done => "done",
            Self::Blocked => "blocked",
            Self::Error => "error",
        }
    }
    pub(crate) fn parse(s: &[u8]) -> Option<Self> {
        match s {
            b"idle" => Some(Self::Idle),
            b"working" => Some(Self::Working),
            b"done" => Some(Self::Done),
            b"blocked" => Some(Self::Blocked),
            b"error" => Some(Self::Error),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    target_arch = "wasm32",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase", deny_unknown_fields)
)]
pub enum Kind {
    Permission,
    Question,
    Auth,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Permission => "permission",
            Self::Question => "question",
            Self::Auth => "auth",
        }
    }
    pub(crate) fn parse(s: &[u8]) -> Option<Self> {
        match s {
            b"permission" => Some(Self::Permission),
            b"question" => Some(Self::Question),
            b"auth" => Some(Self::Auth),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    target_arch = "wasm32",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase", deny_unknown_fields)
)]
pub struct Report {
    pub state: State,
    pub id: Option<String>,
    pub kind: Option<Kind>,
    pub progress: Option<u8>,
    pub app: Option<String>,
    pub title: Option<String>,
    pub msg: Option<String>,
}

impl Report {
    pub fn new(state: State) -> Self {
        Self {
            state,
            id: None,
            kind: None,
            progress: None,
            app: None,
            title: None,
            msg: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    target_arch = "wasm32",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase", deny_unknown_fields)
)]
pub struct Capabilities {
    pub states: Vec<State>,
    pub kinds: Vec<Kind>,
}

impl Default for Capabilities {
    fn default() -> Self {
        Self {
            states: vec![
                State::Idle,
                State::Working,
                State::Done,
                State::Blocked,
                State::Error,
            ],
            kinds: vec![Kind::Permission, Kind::Question, Kind::Auth],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    target_arch = "wasm32",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase", deny_unknown_fields)
)]
pub enum Message {
    Report(Report),
    Clear(Option<String>),
    Query,
    Reply(Capabilities),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    target_arch = "wasm32",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase", deny_unknown_fields)
)]
pub enum Terminator {
    St,
    Bel,
}

impl Terminator {
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::St => b"\x1b\\",
            Self::Bel => b"\x07",
        }
    }
    pub fn max_body(self) -> usize {
        MAX_SEQUENCE - PREFIX.len() - self.bytes().len()
    }
}

pub const MAX_SEQUENCE: usize = 4096;
pub const PREFIX: &[u8] = b"\x1b]7501;";
pub(crate) const MAX_MSG: usize = 2048;
pub(crate) const MAX_TITLE: usize = 192;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Limit,
    State,
    Id,
    App,
    Title,
    Message,
    Progress,
    Kind,
    Framing,
}

pub(crate) fn valid_app(app: &[u8]) -> bool {
    app.len() <= 32 && !app.contains(&b'/') && crate::valid_id(app)
}

#[test]
fn names_and_frame_limits() {
    let all = Capabilities::default();
    for s in all.states {
        assert_eq!(State::parse(s.name().as_bytes()), Some(s));
    }
    for k in all.kinds {
        assert_eq!(Kind::parse(k.name().as_bytes()), Some(k));
    }
    assert_eq!(Terminator::St.max_body(), 4087);
    assert_eq!(Terminator::Bel.max_body(), 4088);
    assert!(!valid_app(b"one/two"));
    assert!(valid_app(b"agent-1"));
}
