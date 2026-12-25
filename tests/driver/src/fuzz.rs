//! Deterministic, replayable mutations of OSC and unrelated byte streams.
use osc7501::{Direction, Message, Output, Scanner, Terminator, decode, encode};

fn next(seed: &mut u32) -> usize {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as usize
}

fn sample(mut seed: u32) -> Vec<u8> {
    let fragments: &[&[u8]] = &[
        b"\x1b]7501;",
        b"\x1b]750",
        b"state=idle",
        b"state=clear:id=x",
        b"\x1b]7501;state=working:progress=100\x07",
        b"\x1b]7501;state=blocked:kind=auth:id=a/b:msg=SGk=\x1b\\",
        b"\x1b]7501;?:states=idle,done\x07",
        b"\x1b]7501;?\x1b\\",
        b"\x1b]0;caption\x07",
        b"\x1bP",
        b"\x1b\\",
        b"\x18",
        b"\x1a",
        b"\x07",
        b"\x1b[31m",
        b":title=AAAA",
        b"\x00\xff",
        b":id=a//b",
        b":msg=QR==",
    ];
    let mut stream = Vec::new();
    for _ in 0..(1 + next(&mut seed) % 16) {
        let choice = next(&mut seed) % (fragments.len() + 2);
        if choice < fragments.len() {
            stream.extend_from_slice(fragments[choice]);
        } else {
            for _ in 0..(next(&mut seed) % 40) {
                stream.push(next(&mut seed) as u8);
            }
        }
    }
    for _ in 0..(next(&mut seed) % 5) {
        let i = next(&mut seed) % (stream.len() + 1);
        if i < stream.len() {
            stream[i] = next(&mut seed) as u8;
        }
    }
    stream
}

pub(super) fn trace(data: &[u8], direction: Direction, width: usize, mut seed: u32) -> Vec<Output> {
    let mut scanner = Scanner::new(direction);
    let mut output = Vec::new();
    let mut bytes = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        let n = if width == 0 {
            1 + next(&mut seed) % 17
        } else {
            width
        };
        let end = pos + n.min(data.len() - pos);
        assert!(scanner.feed(&[]).is_empty());
        for item in scanner.feed(&data[pos..end]) {
            match item {
                Output::Bytes(part) => bytes.extend_from_slice(&part),
                event => {
                    if !bytes.is_empty() {
                        output.push(Output::Bytes(std::mem::take(&mut bytes)));
                    }
                    output.push(event);
                }
            }
        }
        pos = end;
    }
    bytes.extend_from_slice(&scanner.finish());
    assert!(scanner.finish().is_empty());
    if !bytes.is_empty() {
        output.push(Output::Bytes(bytes));
    }
    output
}

pub fn check(data: &[u8], seed: u32) {
    for direction in [Direction::ToTerminal, Direction::ToProgram] {
        let whole = trace(data, direction, data.len(), seed);
        assert_eq!(
            trace(data, direction, 1, seed),
            whole,
            "byte split, seed {}",
            seed
        );
        assert_eq!(
            trace(data, direction, 0, seed),
            whole,
            "mixed split, seed {}",
            seed
        );
        for event in whole {
            if let Output::Sequence(Ok(message), _) = event {
                for end in [Terminator::St, Terminator::Bel] {
                    match encode(&message, end) {
                        Ok(frame) => {
                            let (again, stop) = decode(&frame, direction).unwrap();
                            assert_eq!(message, again);
                            assert_eq!(stop, end);
                        }
                        // An implicit default list may expand in a reply.
                        Err(e) => {
                            assert_eq!(e, osc7501::Error::Limit);
                            assert!(matches!(message, Message::Reply(_)));
                        }
                    }
                }
            }
        }
    }
}

pub fn run(first: u32, cases: u32) {
    for offset in 0..cases {
        let seed = first.wrapping_add(offset);
        check(&sample(seed), seed);
    }
    println!("{} stream mutations passed in both directions", cases);
}
