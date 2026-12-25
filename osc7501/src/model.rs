//! Owned reports can outlive the input buffer. None addresses the root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    any(target_arch = "wasm32", all(test, feature = "bridge-tests")),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    any(target_arch = "wasm32", all(test, feature = "bridge-tests")),
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase", deny_unknown_fields)
)]
pub enum Kind {
    Permission,
    Question,
    Auth,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    any(target_arch = "wasm32", all(test, feature = "bridge-tests")),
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
    any(target_arch = "wasm32", all(test, feature = "bridge-tests")),
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase", deny_unknown_fields)
)]
pub struct Capabilities {
    pub states: Vec<State>,
    pub kinds: Vec<Kind>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    any(target_arch = "wasm32", all(test, feature = "bridge-tests")),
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
    any(target_arch = "wasm32", all(test, feature = "bridge-tests")),
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase", deny_unknown_fields)
)]
pub enum Terminator {
    St,
    Bel,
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

#[derive(Debug, PartialEq, Eq)]
pub enum Output {
    Bytes(Vec<u8>),
    Sequence(Result<Message, Error>, Terminator),
}
