//! The live connection: the long-lived response on which the phone's replies and updates arrive (PROTOCOL.md 8.3
//! and section 9).

pub mod acknowledgements;
pub mod connection;
pub mod deliveries;
pub mod framing;
pub mod pings;
pub mod state;
pub mod take_over;

use std::sync::atomic::Ordering;

pub use state::{LiveState, PhoneReply};

use crate::client::Client;
use crate::exchange::Event;

/// Opens the live connection and starts acknowledging. While pairing, that is all.
pub fn open(client: &Client) {
    client.spawn(connection::keep_connected);
    client.spawn(acknowledgements::keep_acknowledging);
}

/// Starts taking updates and pinging, with the connection open or opening. `just_linked`: the connection is open
/// already, as after pairing, so the steps that follow a connection run now, listing older conversations too.
pub fn start_running(client: &Client, just_linked: bool) {
    client.live.running.store(true, Ordering::SeqCst);
    client.spawn(pings::keep_pinging);
    if just_linked {
        connected(client);
        client.spawn(|client| {
            take_over::after_connecting(
                client,
                true,
                crate::account::listing::OLDER_PAGES_AFTER_LINKING,
            )
        });
    }
}

/// Connected, with the account's name.
pub fn connected(client: &Client) {
    let account = client.session().account.clone();
    client.output.emit(Event {
        account,
        ..Event::state("connected", "")
    });
}
