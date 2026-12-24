//! One bounded store per terminal, ordered from oldest to newest update.
use crate::encode::validate_id;
use crate::{Error, Message, Report};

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
        if let Some(path) = id {
            if !crate::valid_id(path.as_bytes()) {
                return None;
            }
        }
        crate::records::resolve(&self.rows, id.unwrap_or("").as_bytes())
    }

    /// Validate before mutating, including for manually constructed messages.
    pub fn apply(&mut self, msg: Message) -> Result<(), Error> {
        match msg {
            Message::Report(r) => {
                crate::records::put(&mut self.rows, self.capacity, r)?;
            }
            Message::Clear(id) => {
                validate_id(id.as_deref())?;
                let parent = id.as_deref().unwrap_or("").as_bytes();
                self.rows = crate::records::clear(std::mem::take(&mut self.rows), parent);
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
                self.rows = crate::records::ended(std::mem::take(&mut self.rows), self.drop_idle);
            }
        }
    }
}
