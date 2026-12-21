//! Encode a report, consume it as a terminal, and update a single store.
use osc7501::{Direction, Event, Message, Report, State, Store, Terminator, decode, encode};

fn main() {
    let mut report = Report::new(State::Working);
    report.id = Some("build/test".to_string());
    report.progress = Some(40);
    report.msg = Some("Running tests".to_string());
    let frame = encode(&Message::Report(report), Terminator::St).unwrap();

    let (message, _) = decode(&frame, Direction::ToTerminal).unwrap();
    let mut store = Store::default();
    store.apply(message).unwrap();
    let row = store.get(Some("build/test")).unwrap();
    assert_eq!(row.progress, Some(40));
    println!("{}: {}%", row.state.name(), row.progress.unwrap());

    store.event(Event::Prompt);
    assert!(store.records().is_empty());
}
