//! One bounded store per terminal, ordered from oldest to newest update.
use crate::encode::{validate, validate_id};
use crate::{Error, Message, Report, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Prompt,
    ProcessExit,
    Reset,
    SoftReset,
}

pub struct Store {
    rows: Vec<Report>,
    capacity: usize,
    pub drop_idle: bool,
}

impl Default for Store {
    fn default() -> Self {
        Self::new(256)
    }
}

fn within(id: Option<&str>, ancestor: Option<&str>) -> bool {
    let Some(parent) = ancestor else {
        return true;
    };
    let Some(path) = id else {
        return false;
    };
    match path.strip_prefix(parent) {
        Some(rest) => rest.is_empty() || rest.starts_with('/'),
        None => false,
    }
}

impl Store {
    pub fn new(capacity: usize) -> Self {
        Self {
            rows: Vec::new(),
            capacity: capacity.clamp(64, 256),
            drop_idle: false,
        }
    }

    /// Records in update order. Reading does not affect eviction.
    pub fn records(&self) -> &[Report] {
        &self.rows
    }

    pub fn get(&self, id: Option<&str>) -> Option<&Report> {
        self.rows.iter().find(|row| row.id.as_deref() == id)
    }

    /// Look up the closest current app, even if some parents are missing.
    pub fn effective_app(&self, id: Option<&str>) -> Option<&str> {
        let mut best = None;
        let mut depth = 0;
        for row in &self.rows {
            if let Some(app) = &row.app {
                let path = row.id.as_deref();
                let size = path.unwrap_or("").len();
                if size >= depth && within(id, path) {
                    depth = size;
                    best = Some(app.as_str());
                }
            }
        }
        best
    }

    /// Validate before mutating, including for manually constructed messages.
    pub fn apply(&mut self, msg: Message) -> Result<(), Error> {
        match msg {
            Message::Report(r) => {
                validate(&r)?;
                if let Some(i) = self.rows.iter().position(|row| row.id == r.id) {
                    self.rows.remove(i);
                } else if self.rows.len() == self.capacity {
                    self.rows.remove(0);
                }
                self.rows.push(r);
            }
            Message::Clear(id) => {
                validate_id(id.as_deref())?;
                self.rows
                    .retain(|row| !within(row.id.as_deref(), id.as_deref()));
            }
            Message::Query | Message::Reply(_) => {}
        }
        Ok(())
    }

    pub fn event(&mut self, event: Event) {
        match event {
            Event::Reset => self.rows.clear(),
            Event::SoftReset => {}
            Event::ProcessExit | Event::Prompt => {
                let drop_idle = self.drop_idle;
                self.rows.retain(|row| match row.state {
                    State::Idle => !drop_idle,
                    State::Working | State::Blocked => false,
                    State::Done | State::Error => true,
                });
            }
        }
    }
}

#[test]
fn updates_and_atomicity() {
    let mut store = Store::default();
    let mut r = Report::new(State::Done);
    r.app = Some("old".to_string());
    store.apply(Message::Report(r.clone())).unwrap();
    r.id = Some("sub/job".to_string());
    r.app = None;
    store.apply(Message::Report(r.clone())).unwrap();
    assert_eq!(store.effective_app(Some("sub/job")), Some("old"));
    let before = store.records().to_vec();
    r.msg = Some("bad\n".to_string());
    assert!(store.apply(Message::Report(r)).is_err());
    assert!(store.apply(Message::Clear(Some("".to_string()))).is_err());
    store.event(Event::SoftReset);
    store.apply(Message::Query).unwrap();
    assert_eq!(store.records(), before.as_slice());
    let mut replacement = Report::new(State::Working);
    replacement.app = Some("new".to_string());
    store.apply(Message::Report(replacement)).unwrap();
    assert_eq!(store.effective_app(Some("sub/job")), Some("new"));
    assert_eq!(store.get(None).unwrap().state, State::Working);
    store.event(Event::Prompt);
    assert!(store.effective_app(Some("sub/job")).is_none());
}
