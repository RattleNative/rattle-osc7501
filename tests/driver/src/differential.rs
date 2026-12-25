//! A length-prefixed batch keeps arbitrary input bytes out of the trace format.
use osc7501::{Direction, Output, Store, Terminator, encode};

fn hex(data: &[u8]) {
    for byte in data {
        print!("{:02x}", byte);
    }
    println!();
}

fn trace(input: &[u8], direction: Direction, width: usize) {
    let mut store = Store::new(64);
    for event in super::fuzz::trace(input, direction, width, 0) {
        match event {
            Output::Bytes(data) => super::passthrough(&data),
            Output::Sequence(result, end) => {
                print!("{}\t", if end == Terminator::Bel { "bel" } else { "st" });
                match result {
                    Err(error) => println!("error\t{:?}", error),
                    Ok(msg) => {
                        super::message(&msg);
                        print!("wire\t");
                        match encode(&msg, end) {
                            Ok(frame) => hex(&frame),
                            Err(error) => println!("{:?}", error),
                        }
                        store.apply(msg).unwrap();
                    }
                }
            }
        }
    }
    println!("records");
    for row in store.records() {
        super::record(row, store.effective_app(row.id.as_deref()));
    }
    print!("\0");
}

pub fn run(mut input: &[u8]) {
    let direction = match std::env::args().nth(2).unwrap().as_str() {
        "terminal" => Direction::ToTerminal,
        "program" => Direction::ToProgram,
        _ => panic!("invalid direction"),
    };
    let width = std::env::args().nth(3).unwrap().parse().unwrap();
    while !input.is_empty() {
        let (size, data) = input.split_at(4);
        let length = u32::from_le_bytes([size[0], size[1], size[2], size[3]]) as usize;
        let (stream, rest) = data.split_at(length);
        trace(stream, direction, width);
        input = rest;
    }
}
