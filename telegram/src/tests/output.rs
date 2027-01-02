use std::io::Write;

use super::support::Written;
use crate::protocol::{Event, Output};

#[test]
fn each_event_is_one_json_line_and_an_empty_update_is_not_sent() {
    let written = Written::default();
    let output = Output::new(written.clone());
    output.state("connected", "");
    output.update(Event::update());
    output.update(Event { history: true, read_up_to: vec![crate::protocol::ReadUpTo { conversation: "c".into(), at: 1 }], ..Event::update() });
    let events = written.events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0], serde_json::json!({ "type": "state", "state": "connected" }));
    assert_eq!(events[1]["read_up_to"][0]["at"], 1);
}

struct Broken;

impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("closed"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_closed_output_is_survived() {
    Output::new(Broken).state("connected", "");
}
