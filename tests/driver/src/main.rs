//! A consumer of the public API. Single-line fields cannot contain tabs.
mod fuzz;
mod public;
mod differential;
use osc7501::{Direction, Message, Report, Terminator, decode, decode_body, encode};
use std::io::{self, Read};

fn record(r: &Report, effective: Option<&str>) {
    println!(
        "report\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        r.state.name(),
        r.id.as_deref().unwrap_or(""),
        r.kind.map(|k| k.name()).unwrap_or(""),
        r.progress.map(|n| n.to_string()).unwrap_or_default(),
        r.app.as_deref().unwrap_or(""),
        r.title.as_deref().unwrap_or(""),
        r.msg.as_deref().unwrap_or(""),
        effective.unwrap_or("")
    );
}

fn message(m: &Message) {
    match m {
        Message::Report(r) => record(r, None),
        Message::Clear(id) => println!("clear\t{}", id.as_deref().unwrap_or("")),
        Message::Query => println!("query"),
        Message::Reply(caps) => {
            print!("reply\t");
            for s in &caps.states {
                print!("{},", s.name());
            }
            print!("\t");
            for k in &caps.kinds {
                print!("{},", k.name());
            }
            println!();
        }
    }
}

fn parse(input: &[u8], direction: Direction) {
    match decode_body(input, Terminator::St, direction) {
        Ok(m) => {
            for end in [Terminator::Bel, Terminator::St] {
                let wire = encode(&m, end).unwrap();
                let (again, actual) = decode(&wire, direction).unwrap();
                assert_eq!(again, m);
                assert_eq!(end, actual);
            }
            message(&m);
        }
        Err(_) => println!("discard"),
    }
}

fn main() {
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input).unwrap();
    match std::env::args().nth(1).unwrap().as_str() {
        "public" => public::check(),
        "decode-error" => {
            let direction = match std::env::args().nth(2).unwrap().as_str() {
                "terminal" => Direction::ToTerminal,
                "program" => Direction::ToProgram,
                _ => panic!("invalid direction"),
            };
            println!("{:?}", decode(&input, direction).unwrap_err());
        }
        "differential" => differential::run(&input),
        "replay" => fuzz::check(&input, 0),
        "fuzz" => fuzz::run(
            std::env::args().nth(2).unwrap().parse().unwrap(),
            std::env::args().nth(3).unwrap().parse().unwrap(),
        ),
        "scan" => scan(&input),
        "store" => store(&input),
        "parse" => parse(&input, Direction::ToTerminal),
        "reply" => parse(&input, Direction::ToProgram),
        _ => panic!("unknown operation"),
    }
}

fn store(input: &[u8]) {
    use osc7501::{Event, Store};
    let capacity = std::env::args().nth(2).unwrap().parse().unwrap();
    let mut store = Store::new(capacity);
    for line in input.split(|b| *b == b'\n') {
        match line {
            b"prompt" => store.event(Event::Prompt),
            b"process_exit" => store.event(Event::ProcessExit),
            b"reset" => store.event(Event::Reset),
            b"drop_idle" => store.drop_idle = true,
            _ => {
                let body = line.strip_prefix(b"report ").unwrap();
                if let Ok(m) = decode_body(body, Terminator::St, Direction::ToTerminal) {
                    store.apply(m).unwrap();
                }
            }
        }
    }
    for r in store.records() {
        record(r, store.effective_app(r.id.as_deref()));
    }
}

fn passthrough(bytes: &[u8]) {
    if !bytes.is_empty() {
        print!("bytes\t");
        for b in bytes {
            print!("{:02x}", b);
        }
        println!();
    }
}

fn scan(input: &[u8]) {
    use osc7501::{Output, Scanner};
    let width = std::env::args().nth(2).unwrap().parse().unwrap();
    let mut scanner = Scanner::new(Direction::ToTerminal);
    for chunk in input.chunks(width) {
        for event in scanner.feed(chunk) {
            match event {
                Output::Bytes(bytes) => passthrough(&bytes),
                Output::Sequence(result, end) => {
                    print!("{}\t", if end == Terminator::St { "st" } else { "bel" });
                    match result {
                        Ok(m) => message(&m),
                        Err(_) => println!("discard"),
                    }
                }
            }
        }
    }
    passthrough(&scanner.finish());
}
