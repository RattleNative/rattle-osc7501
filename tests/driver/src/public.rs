//! Exercise the public API with values a wire parser would never construct.
use osc7501::{
    Capabilities, Direction, Error, Event, Kind, Message, Report, State, Store, Terminator, decode,
    encode,
};

fn reject(store: &mut Store, report: Report, error: Error) {
    let message = Message::Report(report);
    let before = store.records().to_vec();
    for end in [Terminator::St, Terminator::Bel] {
        assert_eq!(encode(&message, end), Err(error));
    }
    assert_eq!(store.apply(message), Err(error));
    assert_eq!(store.records(), before.as_slice());
}

// Remove only the first violation each time. Both terminators and the store must
// agree on the next error, and no failed update may disturb an existing row.
fn validation_order() {
    let mut store = Store::default();
    store.apply(Message::Report(Report::new(State::Done))).unwrap();
    let mut r = Report::new(State::Idle);
    r.id = Some("/".to_string());
    r.app = Some("a/b".to_string());
    r.kind = Some(Kind::Auth);
    r.progress = Some(101);
    r.title = Some("".to_string());
    r.msg = Some("".to_string());
    reject(&mut store, r.clone(), Error::Id);
    r.id = None;
    reject(&mut store, r.clone(), Error::App);
    r.app = None;
    reject(&mut store, r.clone(), Error::Kind);
    r.kind = None;
    reject(&mut store, r.clone(), Error::Progress);
    r.progress = None;
    reject(&mut store, r.clone(), Error::Title);
    r.title = None;
    reject(&mut store, r, Error::Message);
}

pub fn check() {
    store_window();
    validation_order();
    feature_detection();
    reply_boundaries();
    decoder_boundaries();
    report_chunks();
    borrowed_messages();
    prefix_eof();
    report_fields();
    optional_fields();
    assert_eq!(
        decode(b"\x1b]7501; \tstate\t = done \t: \t = \t\x07", Direction::ToTerminal),
        Ok((Message::Report(Report::new(State::Done)), Terminator::Bel))
    );
    assert_eq!(
        decode(b"\x1b]7501;state=done:msg=====\x07", Direction::ToTerminal),
        Err(Error::Message)
    );
    let mut store = Store::default();
    let mut root = Report::new(State::Done);
    root.app = Some("test".to_string());
    store.apply(Message::Report(root.clone())).unwrap();
    store.apply(Message::Query).unwrap();
    store
        .apply(Message::Reply(Capabilities::default()))
        .unwrap();
    store.event(Event::SoftReset);
    assert_eq!(store.get(None), Some(&root));
    assert_eq!(store.effective_app(Some("a/b")), Some("test"));
    assert_eq!(store.effective_app(Some("a//b")), None);
    assert_eq!(store.get(Some("")), None);
    let mut keyed = Store::default();
    let mut child = Report::new(State::Working);
    child.id = Some("a".to_string());
    keyed.apply(Message::Report(child.clone())).unwrap();
    assert_eq!(keyed.get(Some("a")), Some(&child));
    assert_eq!(keyed.get(Some("a/b")), None);
    assert_eq!(keyed.get(None), None);
    reject(
        &mut store,
        Report {
            id: Some("".to_string()),
            ..root.clone()
        },
        Error::Id,
    );
    reject(
        &mut store,
        Report {
            app: Some("a/b".to_string()),
            ..root.clone()
        },
        Error::App,
    );
    reject(
        &mut store,
        Report {
            kind: Some(Kind::Auth),
            ..root.clone()
        },
        Error::Kind,
    );
    reject(
        &mut store,
        Report {
            progress: Some(0),
            ..root.clone()
        },
        Error::Progress,
    );
    reject(
        &mut store,
        Report {
            title: Some("".to_string()),
            ..root.clone()
        },
        Error::Title,
    );
    reject(
        &mut store,
        Report {
            msg: Some("\n".to_string()),
            ..root
        },
        Error::Message,
    );
    for caps in [
        Capabilities {
            states: vec![State::Idle; 820],
            kinds: Vec::new(),
        },
        Capabilities {
            states: Vec::new(),
            kinds: vec![Kind::Question; 460],
        },
        Capabilities {
            states: vec![State::Idle; 815],
            kinds: Vec::new(),
        },
    ] {
        assert_eq!(
            encode(&Message::Reply(caps), Terminator::St),
            Err(Error::Limit)
        );
    }
    for frame in [b"\x1b]7501;?".as_slice(), b"\x1b]7501;?\x07\x07"] {
        assert_eq!(decode(frame, Direction::ToTerminal), Err(Error::Framing));
    }
    let mut long = b"\x1b]7501;state=done:x=".to_vec();
    long.resize(4096, b'a');
    long.push(7);
    assert_eq!(decode(&long, Direction::ToTerminal), Err(Error::Limit));
}

fn feature_detection() {
    for end in [Terminator::St, Terminator::Bel] {
        for id in [None, Some("task/abc".to_string()), Some("a/b/c/d/e/f/g/h".to_string())] {
            let clear = Message::Clear(id);
            let frame = encode(&clear, end).unwrap();
            assert_eq!(decode(&frame, Direction::ToTerminal), Ok((clear, end)));
            assert_eq!(decode(&frame, Direction::ToProgram), Err(Error::Framing));
        }
        let mut query = encode(&Message::Query, end).unwrap();
        assert_eq!(decode(&query, Direction::ToTerminal), Ok((Message::Query, end)));
        assert_eq!(decode(&query, Direction::ToProgram),
            Ok((Message::Reply(Capabilities::default()), end)));
        query.extend_from_slice(b"\x1b[c");
        assert_eq!(osc7501::feature_probe(end), query);
        let reply = Message::Reply(Capabilities::default());
        let frame = encode(&reply, end).unwrap();
        assert_eq!(decode(&frame, Direction::ToProgram), Ok((reply, end)));
    }
}

// Exercise the public wrappers around the verified block and body operations.
fn report_chunks() {
    use osc7501::{Output, Scanner};

    for text in ["✓", "✓a", "✓ab", "<", "<<<", ">>>", "???"] {
        for end in [Terminator::St, Terminator::Bel] {
            let mut report = Report::new(State::Working);
            report.app = Some("agent-1".to_string());
            report.progress = Some(40);
            report.msg = Some(text.to_string());
            let message = Message::Report(report);
            let wire = encode(&message, end).unwrap();
            assert_eq!(decode(&wire, Direction::ToTerminal), Ok((message.clone(), end)));
            for split in 0..=wire.len() {
                let mut scanner = Scanner::new(Direction::ToTerminal);
                let mut events = scanner.feed(&wire[..split]);
                events.extend(scanner.feed(&wire[split..]));
                assert_eq!(events, vec![Output::Sequence(Ok(message.clone()), end)]);
                assert!(scanner.finish().is_empty());
            }
        }
    }
}

// Enumerate the entire state, kind and legal progress domain, including absence.
fn report_fields() {
    for state in [State::Idle, State::Working, State::Done, State::Blocked, State::Error] {
        for kind in [None, Some(Kind::Permission), Some(Kind::Question), Some(Kind::Auth)] {
            for value in 0..=101u8 {
                let mut report = Report::new(state);
                report.kind = kind;
                if value <= 100 {
                    report.progress = Some(value);
                }
                let message = Message::Report(report);
                for end in [Terminator::Bel, Terminator::St] {
                    let result = encode(&message, end);
                    if kind.is_some() && state != State::Blocked {
                        assert_eq!(result, Err(Error::Kind));
                    } else if value <= 100 && !matches!(state, State::Working | State::Blocked) {
                        assert_eq!(result, Err(Error::Progress));
                    } else {
                        let wire = result.unwrap();
                        assert_eq!(decode(&wire, Direction::ToTerminal), Ok((message.clone(), end)));
                    }
                }
            }
        }
    }
}

fn optional_fields() {
    for mask in 0..16u8 {
        let mut report = Report::new(State::Blocked);
        report.kind = Some(Kind::Permission);
        report.progress = Some(83);
        if mask & 1 != 0 {
            report.id = Some("task/abc".to_string());
        }
        if mask & 2 != 0 {
            report.app = Some("editor".to_string());
        }
        if mask & 4 != 0 {
            report.title = Some("Title: ✓".to_string());
        }
        if mask & 8 != 0 {
            report.msg = Some("Message = ✓".to_string());
        }
        let message = Message::Report(report);
        for end in [Terminator::Bel, Terminator::St] {
            let wire = encode(&message, end).unwrap();
            assert_eq!(decode(&wire, Direction::ToTerminal), Ok((message.clone(), end)));
        }
    }
}

fn prefix_eof() {
    use osc7501::{PREFIX, Scanner};

    for matched in 0..=PREFIX.len() {
        for split in 0..=matched {
            let mut scanner = Scanner::new(Direction::ToTerminal);
            assert!(scanner.feed(&PREFIX[..split]).is_empty());
            assert!(scanner.feed(&PREFIX[split..matched]).is_empty());
            let expected = if matched == PREFIX.len() { &PREFIX[..0] } else { &PREFIX[..matched] };
            assert_eq!(scanner.finish().as_slice(), expected);
            assert!(scanner.finish().is_empty());
        }
    }
}

fn decoder_boundaries() {
    for end in [Terminator::Bel, Terminator::St] {
        assert_eq!(encode(&Message::Clear(Some("a//b".to_string())), end), Err(Error::Id));
        let mut store = Store::default();
        assert_eq!(store.apply(Message::Clear(Some("a//b".to_string()))), Err(Error::Id));
        for body in [
            "?:abcdefghijklmnopq=1:states=idle",
            "?:kinds=auth:abcdefghijklmnopq=1",
        ] {
            assert_eq!(osc7501::decode_body(body.as_bytes(), end, Direction::ToProgram),
                Err(Error::Limit));
        }
        let mut r = Report::new(State::Blocked);
        r.id = Some("a".repeat(32) + "/" + &"b".repeat(32) + "/" + &"c".repeat(32) + "/" + &"d".repeat(29));
        r.app = Some("a".repeat(32));
        r.kind = Some(Kind::Permission);
        r.progress = Some(100);
        r.title = Some("✓".repeat(64));
        r.msg = Some("💡".repeat(512));
        let message = Message::Report(r);
        let frame = encode(&message, end).unwrap();
        assert_eq!(frame.len(), if end == Terminator::St { 3220 } else { 3219 });
        assert_eq!(decode(&frame, Direction::ToTerminal), Ok((message, end)));
    }
}

fn reply_boundaries() {
    for end in [Terminator::Bel, Terminator::St] {
        for caps in [
            Capabilities { states: vec![], kinds: vec![] },
            Capabilities {
                states: vec![State::Done, State::Blocked, State::Done],
                kinds: vec![Kind::Auth, Kind::Permission, Kind::Auth],
            },
        ] {
            let message = Message::Reply(caps);
            let frame = encode(&message, end).unwrap();
            assert_eq!(decode(&frame, Direction::ToProgram), Ok((message, end)));
            assert_eq!(decode(&frame, Direction::ToTerminal), Err(Error::Framing));
        }
        // Idle and auth each cost five bytes including the comma. Error adds one.
        let extra = if end == Terminator::Bel { 4 } else { 3 };
        for n in [extra, extra + 1] {
            let mut states = vec![State::Error; n];
            states.resize(813, State::Idle);
            let reply = Message::Reply(Capabilities { states, kinds: vec![Kind::Auth] });
            let result = encode(&reply, end);
            if n == extra {
                let frame = result.unwrap();
                assert_eq!(frame.len(), 4096);
                assert_eq!(decode(&frame, Direction::ToProgram), Ok((reply, end)));
            } else {
                assert_eq!(result, Err(Error::Limit));
            }
        }
    }
}

// Exercise both sides of compaction and events while the live window is offset.
fn store_window() {
    for cap in [64, 127, 256] {
        let mut store = Store::new(cap);
        for i in 0..(3 * cap + 4) {
            let mut r = Report::new(State::Done);
            r.id = Some(format!("jobs/{i}"));
            r.app = Some("runner".to_string());
            store.apply(Message::Report(r)).unwrap();
            if i >= cap {
                let oldest = format!("jobs/{}", i + 1 - cap);
                assert_eq!(store.records()[0].id.as_deref(), Some(oldest.as_str()));
                assert_eq!(store.records().len(), cap);
                assert!(store.get(None).is_none());
            }
        }
        let last = format!("jobs/{}", 3 * cap + 3);
        assert_eq!(store.effective_app(Some(&last)), Some("runner"));
        let mut invalid = Report::new(State::Working);
        invalid.id = Some(last.clone());
        invalid.progress = Some(101);
        reject(&mut store, invalid, Error::Progress);
        store.event(Event::SoftReset);
        store.event(Event::Prompt);
        assert_eq!(store.records().len(), cap);
        let mut parent = Report::new(State::Done);
        parent.id = Some("jobs".to_string());
        store.apply(Message::Report(parent)).unwrap();
        store.apply(Message::Clear(Some("jobs".to_string()))).unwrap();
        assert!(store.records().is_empty());
    }
}

fn borrowed_messages() {
    use osc7501::{MessageRef, decode_ref};
    for body in ["state=working", "state=clear:id=x", "?", "?:states=idle", "state=bad",
                 "state=working:id=x:id=y:app=cli:msg=YQ==", "id=!:msg=A", "state=clear:title=A"] {
        for end in [Terminator::Bel, Terminator::St] {
            let mut frame = osc7501::PREFIX.to_vec();
            frame.extend_from_slice(body.as_bytes());
            frame.extend_from_slice(end.bytes());
            for dir in [Direction::ToTerminal, Direction::ToProgram] {
                let owned = decode_ref(&frame, dir).map(|(m, t)| (m.into_owned(), t));
                assert_eq!(owned, decode(&frame, dir));
            }
        }
    }
    assert_eq!(decode_ref(b"bad", Direction::ToTerminal), Err(Error::Framing));
    let frame = b"\x1b]7501;state=working:id=build/test:app=cli:msg=YQ==\x07";
    let (MessageRef::Report(r), _) = decode_ref(frame, Direction::ToTerminal).unwrap() else {
        panic!()
    };
    assert_eq!(r.id, Some("build/test"));
    assert_eq!(r.app, Some("cli"));
    assert_eq!(r.msg.as_deref(), Some("a"));
}
