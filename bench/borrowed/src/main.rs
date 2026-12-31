//! Compare both APIs without changing whole-program optimization of //bench.
use osc7501::{Direction, Message, MessageRef, Terminator, decode, decode_ref};
use std::time::Instant;

fn measure(name: &str, rounds: usize, mut run: impl FnMut() -> u8) {
    let mut checksum = 0usize;
    let start = Instant::now();
    for _ in 0..rounds {
        checksum += run() as usize;
    }
    let ns = start.elapsed().as_nanos();
    assert_eq!(checksum, 40 * rounds);
    println!("{}\t{}\t{}\t{}", name, rounds, ns / rounds as u128, checksum);
}

fn main() {
    let rounds: usize = std::env::args().nth(1).unwrap_or("100000".to_string()).parse().unwrap();
    assert!(rounds > 0);
    let frame = b"\x1b]7501;state=working:id=build/test:progress=40:msg=UnVubmluZyB0ZXN0cw==\x1b\\".to_vec();
    assert_eq!(frame.len(), 73);
    let direction = Direction::ToTerminal;
    let (view, end) = decode_ref(&frame, direction).unwrap();
    assert_eq!(end, Terminator::St);
    assert_eq!((view.into_owned(), end), decode(&frame, direction).unwrap());
    println!("workload\toperations\tns/op\tchecksum");
    measure("decode", rounds, || {
        let (Message::Report(r), _) = decode(&frame, direction).unwrap() else { panic!() };
        r.progress.unwrap()
    });
    measure("decode_ref", rounds, || {
        let (MessageRef::Report(r), _) = decode_ref(&frame, direction).unwrap() else { panic!() };
        r.progress.unwrap()
    });
}
