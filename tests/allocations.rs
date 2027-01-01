// Single-threaded probe for the Rust compatibility build.
use osc7501::{Direction, Error, Message, Terminator, decode_body};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering::Relaxed};

static WATCH: AtomicPtr<u8> = AtomicPtr::new(std::ptr::null_mut());

static CALLS: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static ALLOCATOR: Counter = Counter;

struct Counter;

// SAFETY: All pointers and layouts pass unchanged to the system allocator.
// The counter itself performs no allocation.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if WATCH.load(Relaxed) == ptr {
            WATCH.store(std::ptr::null_mut(), Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn measure(body: &[u8], budget: usize) -> Result<Message, Error> {
    CALLS.store(0, Relaxed);
    let result = decode_body(body, Terminator::St, Direction::ToTerminal);
    let count = CALLS.load(Relaxed);
    assert!(
        count <= budget,
        "{body:?} used {count} allocations, budget {budget}"
    );
    result
}

// Track the actual message buffer, since growing the backing vector can
// also deallocate memory on the same update.
fn check_eviction() {
    use osc7501::{Report, State, Store};
    let mut store = Store::new(64);
    for i in 0..200 {
        let mut r = Report::new(State::Done);
        r.id = Some(format!("job/{i}"));
        r.msg = Some("x".repeat(2048));
        if i >= 64 {
            let oldest = store.records()[0].msg.as_ref().unwrap();
            WATCH.store(oldest.as_ptr().cast_mut(), Relaxed);
        }
        store.apply(Message::Report(r)).unwrap();
        assert!(
            WATCH.load(Relaxed).is_null(),
            "eviction retained message at step {i}"
        );
    }
}

fn main() {
    check_eviction();
    check_borrowed();
    assert_eq!(measure(b"id=build/test:state=bad", 0), Err(Error::State));
    assert_eq!(measure(b"id=build/test:title=A", 0), Err(Error::Title));
    for (body, expected) in [
        (b"state=done:msg=YQ==", "a"),
        (b"state=done:msg=YWI=", "ab"),
        (b"state=done:msg=YWJj", "abc"),
    ] {
        let Message::Report(report) = measure(body, 1).unwrap() else { panic!() };
        assert_eq!(report.msg.as_deref(), Some(expected));
    }
    for body in [b"state=done:msg=AB==", b"state=done:msg=AAB=", b"state=done:msg=A_AA"] {
        assert_eq!(measure(body, 0), Err(Error::Message));
    }
    assert_eq!(
        measure(b"id=build/test:state=clear:msg=A", 0),
        Err(Error::Message)
    );
    assert_eq!(
        measure(b"id=build/test:state=clear", 1),
        Ok(Message::Clear(Some("build/test".into())))
    );
    let body = b"state=working:id=build/test:progress=40:msg=UnVubmluZyB0ZXN0cw==";
    let Message::Report(report) = measure(body, 2).unwrap() else {
        panic!()
    };
    assert_eq!(report.id.as_deref(), Some("build/test"));
    assert_eq!(report.msg.as_deref(), Some("Running tests"));
}

fn check_borrowed() {
    use osc7501::{MessageRef, decode, decode_ref};
    use std::io::Read;
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    let mut rest = input.as_slice();
    let mut cases = 0;
    while !rest.is_empty() {
        let len = u32::from_le_bytes(rest[..4].try_into().unwrap()) as usize;
        let (body, tail) = rest[4..].split_at(len);
        rest = tail;
        for end in [b"\x07".as_slice(), b"\x1b\\"] {
            let frame = [osc7501::PREFIX, body, end].concat();
            for dir in [Direction::ToProgram, Direction::ToTerminal] {
                assert_eq!(
                    decode_ref(&frame, dir).map(|(m, e)| (m.into_owned(), e)),
                    decode(&frame, dir)
                );
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 580);
    let frame = b"\x1b]7501;state=working:id=old:id=job:app=cli\x07";
    CALLS.store(0, Relaxed);
    let (MessageRef::Report(r), _) = decode_ref(frame, Direction::ToTerminal).unwrap() else {
        panic!()
    };
    let (id, app) = (r.id.unwrap(), r.app.unwrap());
    assert_eq!(CALLS.load(Relaxed), 0);
    assert_eq!((id, app), ("job", "cli"));
    assert!(frame.as_ptr_range().contains(&id.as_ptr()));
    assert!(frame.as_ptr_range().contains(&app.as_ptr()));
    let frame = b"\x1b]7501;state=working:id=build/test:progress=40:msg=UnVubmluZyB0ZXN0cw==\x1b\\";
    CALLS.store(0, Relaxed);
    let (m, end) = decode_ref(frame, Direction::ToTerminal).unwrap();
    assert!(CALLS.load(Relaxed) <= 1);
    assert_eq!(
        Ok((m.into_owned(), end)),
        decode(frame, Direction::ToTerminal)
    );
    // After a late field error, the next report must borrow only its own last ID.
    let bad = b"\x1b]7501;state=done:app=old:id=ok:id=!\x07";
    CALLS.store(0, Relaxed);
    assert_eq!(decode_ref(bad, Direction::ToTerminal), Err(Error::Id));
    let next = b"\x1b]7501;state=working:id=tmp:id=new\x07";
    let (MessageRef::Report(next_report), _) = decode_ref(next, Direction::ToTerminal).unwrap()
        else { panic!() };
    assert_eq!(CALLS.load(Relaxed), 0);
    assert_eq!(next_report.app, None);
    assert_eq!(next_report.id, Some("new"));
    assert_eq!(next_report.id.unwrap().as_ptr(), next[next.len() - 4..].as_ptr());
    // Both decoded buffers should move intact when the view becomes owned.
    let frame = b"\x1b]7501;state=working:title=VGl0bGU=:msg=TWVzc2FnZQ==\x07";
    CALLS.store(0, Relaxed);
    let (view, _) = decode_ref(frame, Direction::ToTerminal).unwrap();
    let MessageRef::Report(r) = &view else { panic!() };
    let title = r.title.as_ref().unwrap().as_ptr();
    let msg = r.msg.as_ref().unwrap().as_ptr();
    assert_eq!(CALLS.load(Relaxed), 2);
    let Message::Report(owned) = view.into_owned() else { panic!() };
    assert_eq!(CALLS.load(Relaxed), 2);
    assert_eq!(owned.title.as_ref().unwrap().as_ptr(), title);
    assert_eq!(owned.msg.as_ref().unwrap().as_ptr(), msg);
    println!("Borrowed decode passed {cases} comparisons and allocation budgets");
}
