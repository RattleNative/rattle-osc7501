// Individual costs overlap. Do not sum the rows to estimate end-to-end time.
fn main() {
    use std::hint::black_box;
    use std::time::Instant;
    let rounds: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    assert!(rounds > 0);
    let frame = b"\x1b]7501;state=working:id=build/test:progress=40:msg=UnVubmluZyB0ZXN0cw==\x1b\\";
    assert_eq!(frame.len(), 73);
    let (body, end) = wire::unframe(frame).unwrap();
    assert_eq!(end, Terminator::St);
    let mut raw = parser::empty();
    parser::collect(body, &mut raw).unwrap();
    assert_eq!(raw.id, b"build/test");
    assert_eq!(raw.progress, b"40");
    let payload = b"Running tests";
    assert_eq!(text::decode(raw.msg, 2048).unwrap().as_bytes(), payload);
    let long = b"UnVubmluZyB0ZXN0cy4g".repeat(128);
    assert_eq!(
        base64::decode(&long, 2048).unwrap(),
        b"Running tests. ".repeat(128)
    );
    let mut ignored = b"state=done:progress=".to_vec();
    ignored.resize(4000, b'0');
    ignored.extend_from_slice(b"42");
    let decode_done = || decode_body(black_box(&ignored), end, Direction::ToTerminal).unwrap();
    assert_eq!(decode_done(), Message::Report(Report::new(State::Done)));
    println!("stage\toperations\tns/op");
    macro_rules! time {
        ($name:literal, $expr:expr) => {{
            let start = Instant::now();
            for _ in 0..rounds {
                black_box($expr);
            }
            println!(
                "{}\t{}\t{:.2}",
                $name,
                rounds,
                start.elapsed().as_nanos() as f64 / rounds as f64
            );
        }};
    }
    time!("unframe", wire::unframe(black_box(frame)).unwrap());
    time!("intact", parser::intact(black_box(body)));
    time!("collect", {
        let mut fields = parser::empty();
        parser::collect(black_box(body), &mut fields).unwrap();
        fields
    });
    time!("id", valid_id(black_box(raw.id)));
    time!("value", parser::value(black_box(raw.msg)));
    time!("one_byte", base64::decode(black_box(b"YQ=="), 2048).unwrap());
    time!("one_triple", base64::decode(black_box(b"YWJj"), 2048).unwrap());
    time!("invalid_tail", base64::decode(black_box(b"AB=="), 2048).is_none());
    time!("base64", base64::decode(black_box(raw.msg), 2048).unwrap());
    time!("text", text::decode(black_box(raw.msg), 2048).unwrap());
    time!(
        "borrowed",
        decode_ref(black_box(frame), Direction::ToTerminal).unwrap()
    );
    time!(
        "owned",
        decode(black_box(frame), Direction::ToTerminal).unwrap()
    );
    time!("ignored_progress", decode_done());
    time!(
        "base64_long",
        base64::decode(black_box(&long), 2048).unwrap()
    );
}
