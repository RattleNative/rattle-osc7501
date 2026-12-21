//! Measure public API calls without terminal I/O or process startup.
use osc7501::{
    Direction, Message, Output, Report, Scanner, State, Store, Terminator, decode, encode,
};
use std::time::Instant;

fn measure(name: &str, rounds: usize, mut run: impl FnMut(usize) -> usize) {
    let mut checksum = 0usize;
    let start = Instant::now();
    for i in 0..rounds {
        checksum += run(i);
    }
    let ns = start.elapsed().as_nanos();
    assert!(checksum > 0);
    println!(
        "{}\t{}\t{}\t{}",
        name,
        rounds,
        ns / rounds as u128,
        checksum
    );
}

fn main() {
    let rounds: usize = std::env::args()
        .nth(1)
        .unwrap_or("10000".to_string())
        .parse()
        .unwrap();
    assert!(rounds > 0);
    let mut r = Report::new(State::Working);
    r.id = Some("build/test".to_string());
    r.progress = Some(40);
    r.msg = Some("Running tests".to_string());
    let msg = Message::Report(r);
    let frame = encode(&msg, Terminator::St).unwrap();
    let mut mixed = b"command output\r\n".to_vec();
    mixed.extend_from_slice(&frame);
    mixed.extend_from_slice(b"waiting\r\n");
    let mut scanner = Scanner::new(Direction::ToTerminal);
    let mut store = Store::default();
    let mut rows = Vec::new();
    for i in 0..257 {
        let mut report = Report::new(State::Working);
        report.id = Some(format!("job/{}", i));
        let m = Message::Report(report);
        if i < 256 {
            store.apply(m.clone()).unwrap();
        }
        rows.push(m);
    }
    println!("workload\toperations\tns/op\tchecksum");
    measure("encode", rounds, |_| {
        encode(&msg, Terminator::St).unwrap().len()
    });
    measure("decode", rounds, |_| {
        let (Message::Report(r), _) = decode(&frame, Direction::ToTerminal).unwrap() else {
            panic!()
        };
        r.progress.unwrap() as usize
    });
    measure("scan", rounds, |_| {
        let events = scanner.feed(&mixed);
        assert!(matches!(&events[1], Output::Sequence(Ok(_), _)));
        events.len()
    });
    measure("evict", rounds, |i| {
        store.apply(rows[(i + 256) % 257].clone()).unwrap();
        store.records().len()
    });
}
