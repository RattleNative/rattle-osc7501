//! Measure public API calls without terminal I/O or process startup.
use osc7501::{
    Direction, Message, MessageRef, Output, Report, Scanner, State, Store, Terminator, decode, decode_ref, encode,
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

fn decode_cases(rounds: usize) {
    println!("workload\toperations\tns/op\tchecksum");
    let mut long = Report::new(State::Working);
    long.msg = Some("Running tests. ".repeat(128));
    let long_frame = encode(&Message::Report(long), Terminator::St).unwrap();
    for (name, frame, progress, size) in [
        ("short", &b"\x1b]7501;state=working\x07"[..], None, 0),
        ("repeated", &b"\x1b]7501;state=working:progress=1:progress=99\x07"[..], Some(99), 0),
        ("long", &long_frame[..], None, 1920),
    ] {
        measure(name, rounds, |_| {
            let (Message::Report(r), _) = decode(frame, Direction::ToTerminal).unwrap() else {
                panic!()
            };
            assert_eq!(r.progress, progress);
            let len = r.msg.as_ref().map_or(0, |s| s.len());
            assert_eq!(len, size);
            1 + len + r.progress.unwrap_or(0) as usize
        });
    }
}

fn main() {
    let rounds: usize = std::env::args()
        .nth(1)
        .unwrap_or("10000".to_string())
        .parse()
        .unwrap();
    assert!(rounds > 0);
    let mode = std::env::args().nth(2);
    if mode.as_deref() == Some("--decode") {
        return decode_cases(rounds);
    }
    let mut r = Report::new(State::Working);
    r.id = Some("build/test".to_string());
    r.progress = Some(40);
    r.msg = Some("Running tests".to_string());
    let msg = Message::Report(r);
    let frame = encode(&msg, Terminator::St).unwrap();
    if let Some(mode) = mode {
        assert_eq!(mode, "--borrowed");
        assert_eq!(frame.len(), 73);
        let (view, end) = decode_ref(&frame, Direction::ToTerminal).unwrap();
        assert_eq!((view.into_owned(), end), (msg, Terminator::St));
        println!("workload\toperations\tns/op\tchecksum");
        measure("decode_ref", rounds, |_| {
            let (MessageRef::Report(r), _) = decode_ref(&frame, Direction::ToTerminal).unwrap() else {
                panic!()
            };
            r.progress.unwrap() as usize
        });
        return;
    }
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
