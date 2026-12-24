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
        // DCS, SOS, PM, and APC payloads are opaque through ST or cancellation.
        if self.opaque {
            bytes.push(b);
            if (self.escape && b == b'\\') || matches!(b, 0x18 | 0x1a) {
                self.reset();
            } else {
                self.escape = b == 0x1b;
            }
            return;
        }
        if self.matched == PREFIX.len() {
            if self.escape {
                if b == b'\\' {
                    flush(events, bytes);
                    events.push(self.complete(Terminator::St));
                    return;
                }
                // An ESC without a backslash starts another escape sequence.
                self.reset();
                self.matched = 1;
            } else {
                match b {
                    7 => {
                        flush(events, bytes);
                        events.push(self.complete(Terminator::Bel));
                    }
                    0x18 | 0x1a => self.reset(),
                    0x1b => self.escape = true,
                    _ => {
                        // Ignored C0 controls still count toward the frame limit.
                        let (next, keep) = crate::body_step(self.wire_len, b);
                        self.wire_len = next;
                        if keep {
                            self.body.push(b);
                        }
                    }
                }
                return;
            }
        }
        if b == PREFIX[self.matched] {
            self.matched += 1;
        } else {
            bytes.extend_from_slice(&PREFIX[..self.matched]);
            self.opaque = self.matched == 1 && matches!(b, b'P' | b'X' | b'^' | b'_');
            if b == 0x1b {
                self.matched = 1;
            } else {
                self.matched = 0;
                bytes.push(b);
            }
        }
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

#[test]
fn opaque_strings_and_reset() {
    let mut scanner = Scanner::new(Direction::ToTerminal);
    for start in [b'P', b'X', b'^', b'_'] {
        let mut opaque = vec![0x1b, start];
        opaque.extend_from_slice(b"\x1b]7501;?\x07\x1b\\");
        assert_eq!(scanner.feed(&opaque), vec![Output::Bytes(opaque)]);
    }
    assert!(scanner.feed(PREFIX).is_empty());
    assert!(scanner.finish().is_empty());
    assert_eq!(
        scanner.feed(b"\x1b]7501;?\x07"),
        vec![Output::Sequence(Ok(Message::Query), Terminator::Bel)]
    );
}

#[test]
fn count_ignored_bytes_and_recover() {
    let mut scanner = Scanner::new(Direction::ToTerminal);
    scanner.feed(PREFIX);
    scanner.feed(&[0u8; 8192]);
    assert!(scanner.body.is_empty());
    assert_eq!(
        scanner.feed(b"state=done\x07!"),
        vec![
            Output::Sequence(Err(Error::Limit), Terminator::Bel),
            Output::Bytes(vec![b'!'])
        ]
    );
}

#[test]
fn overlapping_prefix_keeps_the_first_escape() {
    let mut scanner = Scanner::new(Direction::ToProgram);
    assert_eq!(
        scanner.feed(b"\x1b\x1b]7501;?\x07"),
        vec![
            Output::Bytes(vec![0x1b]),
            Output::Sequence(
                Ok(Message::Reply(crate::Capabilities::default())),
                Terminator::Bel
            )
        ]
    );
}

#[test]
fn saturation_and_eof_boundaries() {
    let limit = Terminator::Bel.max_body();
    assert_eq!(crate::body_step(limit - 1, 0x1f), (limit, false));
    assert_eq!(crate::body_step(limit - 1, 0x20), (limit, true));
    assert_eq!(crate::body_step(limit, 0x20), (limit + 1, false));
    assert_eq!(crate::body_step(usize::MAX, 0xff), (limit + 1, false));
    for end in [Terminator::St, Terminator::Bel] {
        for extra in [0, 1] {
            let mut scanner = Scanner::new(Direction::ToTerminal);
            let mut body = b"state=idle:x=".to_vec();
            body.resize(end.max_body() + extra, b'x');
            assert!(scanner.feed(PREFIX).is_empty());
            assert!(scanner.feed(&body).is_empty());
            let events = scanner.feed(end.bytes());
            assert_eq!(events.len(), 1);
            let Output::Sequence(ref result, actual) = events[0] else {
                panic!()
            };
            assert_eq!(result.is_ok(), extra == 0);
            assert_eq!(actual, end);
            assert!(scanner.finish().is_empty());
        }
    }
}
