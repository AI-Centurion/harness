//! Which browser may open which server: by a ticket from the phone page once, then by the browser's own key.

use std::collections::HashMap;

use super::*;

/// How long a ticket works: the time to open the page it is for.
const TICKET_LIFE: Duration = Duration::from_secs(60);

/// A server a phone opens. `phone` is the phone page's key, whose access counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::remote) struct OpenServer {
    pub(in crate::remote) server: i64,
    pub(in crate::remote) phone: String,
}

#[derive(Default)]
struct Given {
    /// By ticket, with when each was made.
    tickets: HashMap<String, (OpenServer, Instant)>,
    /// By the key of the browser that brought a ticket.
    browsers: HashMap<String, OpenServer>,
}

#[derive(Default)]
pub(in crate::remote) struct Grants(Mutex<Given>);

impl Grants {
    pub(super) fn issue(&self, ticket: &str, opening: OpenServer, now: Instant) {
        let mut given = self.given();
        given.tickets.retain(|_, (_, made)| now.duration_since(*made) < TICKET_LIFE);
        given.tickets.insert(ticket.into(), (opening, now));
    }

    /// Uses up `ticket` for the browser with key `browser`. A phone has one server open at a time, as all of them share
    /// one address: a browser of the same phone that has another one open loses it.
    pub(super) fn take(&self, ticket: &str, browser: &str, now: Instant) -> Option<OpenServer> {
        let mut given = self.given();
        let (opening, made) = given.tickets.remove(ticket)?;
        if now.duration_since(made) >= TICKET_LIFE {
            return None;
        }
        given.browsers.retain(|_, other| other.phone != opening.phone || other.server == opening.server);
        given.browsers.insert(browser.into(), opening.clone());
        Some(opening)
    }

    /// The server the browser with key `browser` has open.
    pub(super) fn of(&self, browser: &str) -> Option<OpenServer> {
        self.given().browsers.get(browser).cloned()
    }

    fn given(&self) -> std::sync::MutexGuard<'_, Given> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}
