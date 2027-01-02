//! Where events go, one JSON line each: stdout in the helper, a buffer in tests. While a new account is being linked,
//! events about it wait until `linked`, as Harness deletes the last account's messages when that arrives
//! (HARNESS-EXCHANGE.md section 2).

use std::io::Write;
use std::sync::{Arc, Mutex};

use super::event::Event;

#[derive(Clone)]
pub struct Output(Arc<Mutex<Inner>>);

struct Inner {
    to: Box<dyn Write + Send>,
    /// Events held back until `linked`; None once linked, or when not linking.
    held_back: Option<Vec<Event>>,
}

impl Output {
    /// `linking`: started to link a new account, so account events wait for `linked`.
    pub fn new(to: impl Write + Send + 'static, linking: bool) -> Output {
        Output(Arc::new(Mutex::new(Inner {
            to: Box::new(to),
            held_back: linking.then(Vec::new),
        })))
    }

    /// Sends `event`, or holds it back while linking if it is about the account.
    pub fn emit(&self, event: Event) {
        let mut inner = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match &mut inner.held_back {
            Some(held) if is_about_the_account(&event) => held.push(event),
            _ => write(&mut inner.to, &event),
        }
    }

    pub fn state(&self, state: &str, error: &str) {
        self.emit(Event::state(state, error));
    }

    /// Sends an update unless it is empty.
    pub fn update(&self, update: Event) {
        if !update.is_empty_update() {
            self.emit(update);
        }
    }

    /// Sends `linked`, then what was held back, in its order.
    pub fn linked(&self) {
        let mut inner = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        write(
            &mut inner.to,
            &Event {
                kind: "linked",
                ..Event::default()
            },
        );
        for event in inner.held_back.take().unwrap_or_default() {
            write(&mut inner.to, &event);
        }
    }
}

/// Answers, and the states of the sign-in itself, are never held back.
fn is_about_the_account(event: &Event) -> bool {
    match event.kind {
        "answer" => false,
        "state" => !matches!(event.state.as_str(), "linking" | "unlinked"),
        _ => true,
    }
}

fn write(to: &mut Box<dyn Write + Send>, event: &Event) {
    let written = serde_json::to_writer(&mut *to, event)
        .map_err(std::io::Error::from)
        .and_then(|_| writeln!(to))
        .and_then(|_| to.flush());
    if let Err(e) = written {
        log::error!("could not write an event: {e}");
    }
}
