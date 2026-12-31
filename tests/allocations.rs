// Single-threaded probe for the Rust compatibility build.
use osc7501::{Direction, Error, Message, Terminator, decode_body};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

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

fn main() {
    assert_eq!(measure(b"id=build/test:state=bad", 0), Err(Error::State));
    assert_eq!(measure(b"id=build/test:title=A", 0), Err(Error::Title));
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
