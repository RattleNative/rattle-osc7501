//! A consumer of the public API. Single-line fields cannot contain tabs.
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
        "parse" => parse(&input, Direction::ToTerminal),
        "reply" => parse(&input, Direction::ToProgram),
        _ => panic!("unknown operation"),
    }
}
