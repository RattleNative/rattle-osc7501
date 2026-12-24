//! Incremental scanner for seven-bit OSC framing in mixed output.
use crate::{Direction, Error, Message, PREFIX, Terminator, decode_body};

#[derive(Debug, PartialEq, Eq)]
pub enum Output {
    Bytes(Vec<u8>),
    Sequence(Result<Message, Error>, Terminator),
}

pub struct Scanner {
    direction: Direction,
    matched: usize,
    body: Vec<u8>,
    wire_len: usize,
    escape: bool,
    opaque: bool,
}

fn flush(events: &mut Vec<Output>, bytes: &mut Vec<u8>) {
    if !bytes.is_empty() {
        events.push(Output::Bytes(std::mem::take(bytes)));
    }
}

impl Scanner {
    #[cfg(test)]
    pub(crate) fn buffered_len(&self) -> usize { self.body.len() }
    pub fn new(direction: Direction) -> Self {
        Self {
            direction,
            matched: 0,
            body: Vec::new(),
            wire_len: 0,
            escape: false,
            opaque: false,
        }
    }

    fn reset(&mut self) {
        self.matched = 0;
        self.body.clear();
        self.wire_len = 0;
        self.escape = false;
        self.opaque = false;
    }

    fn complete(&mut self, end: Terminator) -> Output {
        let result = if self.wire_len > end.max_body() {
            Err(Error::Limit)
        } else {
            decode_body(&self.body, end, self.direction)
        };
        self.reset();
        Output::Sequence(result, end)
    }

    /// Pass through unrelated bytes. Adjacent byte runs may span calls.
    pub fn feed(&mut self, chunk: &[u8]) -> Vec<Output> {
        let mut events = Vec::new();
        let mut bytes = Vec::new();
        for &b in chunk {
            self.step(b, &mut events, &mut bytes);
        }
        flush(&mut events, &mut bytes);
        events
    }

    // Chunk boundaries only flush passthrough bytes. All protocol state
    // changes happen here, once per byte, in input order.
    fn step(&mut self, b: u8, events: &mut Vec<Output>, bytes: &mut Vec<u8>) {
        use crate::framing::{Action, step};
        let (matched, opaque, escape, len, action) =
            step(self.matched, self.opaque, self.escape, self.wire_len, b);
        self.matched = matched;
        self.opaque = opaque;
        self.escape = escape;
        match action {
            Action::Wait => {}
            // A failed ST can restart prefix matching with its pending ESC.
            Action::Start | Action::Reset => self.body.clear(),
            Action::Pass(count, pass) => {
                self.body.clear();
                bytes.extend_from_slice(&PREFIX[..count]);
                if pass {
                    bytes.push(b);
                }
            }
            Action::Keep => self.body.push(b),
            Action::Bell => {
                flush(events, bytes);
                events.push(self.complete(Terminator::Bel));
            }
            Action::Stop => {
                flush(events, bytes);
                events.push(self.complete(Terminator::St));
            }
        }
        self.wire_len = len;
    }

    /// At EOF, release a partial prefix and discard an incomplete OSC 7501.
    pub fn finish(&mut self) -> Vec<u8> {
        let mut bytes = Vec::new();
        if self.matched < PREFIX.len() {
            bytes.extend_from_slice(&PREFIX[..self.matched]);
        }
        self.reset();
        bytes
    }
}
