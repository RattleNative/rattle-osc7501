//! Each Wasm instance owns a scanner, a store, and two reusable buffers.
//! Callers write only into the initialized slice returned by reserve.
use crate::{Capabilities, Direction, Error, Event, Message, Output, Scanner, Store, Terminator};
use serde::Deserialize;
use serde_json::{Value, json};
use std::cell::RefCell;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Request {
    Init(bool, usize, bool),
    Encode(Message, Terminator),
    Defaults,
    Probe(Terminator),
    Apply(Message),
    Records,
    Get(Option<String>),
    EffectiveApp(Option<String>),
    Event(String),
    DropIdle(bool),
    Finish,
}

struct Session {
    direction: Direction,
    scanner: Scanner,
    store: Store,
}

impl Session {
    fn new(direction: Direction, capacity: usize, drop_idle: bool) -> Self {
        let mut store = Store::new(capacity);
        store.drop_idle = drop_idle;
        Self {
            direction,
            scanner: Scanner::new(direction),
            store,
        }
    }

    fn request(&mut self, data: &[u8]) -> Result<Value, String> {
        let req = serde_json::from_slice(data).map_err(|_| "Input")?;
        match req {
            Request::Init(program, capacity, drop_idle) => {
                let dir = if program {
                    Direction::ToProgram
                } else {
                    Direction::ToTerminal
                };
                *self = Self::new(dir, capacity, drop_idle);
            }
            Request::Encode(message, end) => {
                return Ok(json!(crate::encode(&message, end).map_err(code)?));
            }
            Request::Defaults => return Ok(json!(Capabilities::default())),
            Request::Probe(end) => return Ok(json!(crate::feature_probe(end))),
            Request::Apply(message) => self.store.apply(message).map_err(code)?,
            Request::Records => return Ok(json!(self.store.records())),
            Request::Get(id) => return Ok(json!(self.store.get(id.as_deref()))),
            Request::EffectiveApp(id) => return Ok(json!(self.store.effective_app(id.as_deref()))),
            Request::Event(name) => self.store.event(match name.as_str() {
                "prompt" => Event::Prompt,
                "process_exit" => Event::ProcessExit,
                "reset" => Event::Reset,
                "soft_reset" => Event::SoftReset,
                _ => return Err("Input".into()),
            }),
            Request::DropIdle(enabled) => self.store.drop_idle = enabled,
            Request::Finish => return Ok(json!(self.scanner.finish())),
        }
        Ok(Value::Null)
    }
}

fn code(error: Error) -> String {
    format!("{error:?}")
}

struct Bridge {
    input: Vec<u8>,
    output: Vec<u8>,
    session: Session,
}

thread_local! {
    static API: RefCell<Bridge> = RefCell::new(Bridge {
        input: Vec::new(), output: Vec::new(),
        session: Session::new(Direction::ToTerminal, 256, false),
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve(size: usize) -> *mut u8 {
    API.with_borrow_mut(|api| {
        api.input.clear();
        if size > 65536 {
            return std::ptr::null_mut();
        }
        api.input.resize(size, 0);
        api.input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn response_len() -> usize {
    API.with_borrow(|api| api.output.len())
}

fn respond(run: impl FnOnce(&mut Session, &[u8]) -> Result<Value, String>) -> *const u8 {
    API.with_borrow_mut(|api| {
        let reply = match run(&mut api.session, &api.input) {
            Ok(value) => json!({"ok": value}),
            Err(error) => json!({"error": error}),
        };
        api.output.clear();
        serde_json::to_writer(&mut api.output, &reply).unwrap();
        api.output.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn request() -> *const u8 {
    respond(Session::request)
}

#[unsafe(no_mangle)]
pub extern "C" fn decode() -> *const u8 {
    respond(|session, data| {
        let (message, terminator) = crate::decode(data, session.direction).map_err(code)?;
        Ok(json!({ "message": message, "terminator": terminator }))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn decode_body(bel: bool) -> *const u8 {
    respond(|session, data| {
        let end = if bel { Terminator::Bel } else { Terminator::St };
        Ok(json!(
            crate::decode_body(data, end, session.direction).map_err(code)?
        ))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn feed() -> *const u8 {
    respond(|session, data| {
        let events = session
            .scanner
            .feed(data)
            .into_iter()
            .map(|item| match item {
                Output::Bytes(bytes) => json!({"bytes": bytes}),
                Output::Sequence(Ok(message), term) => {
                    json!({"message": message, "terminator": term})
                }
                Output::Sequence(Err(error), term) => {
                    json!({"error": code(error), "terminator": term})
                }
            });
        Ok(Value::Array(events.collect()))
    })
}

#[cfg(test)]
#[path = "adapter_tests.rs"]
mod tests;
