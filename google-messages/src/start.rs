//! The helper's run, from its folder to the end of its input (HARNESS-EXCHANGE.md sections 1, 2 and 7). Everything it
//! depends on comes in `Start`, so that tests can run it with a stand-in for Google.

use std::io::BufRead;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use crate::client::{Client, FILES_FOLDER, Timing};
use crate::exchange::command::{json_error_without_values, unreadable_command_request};
use crate::exchange::{Command, Event, Output};
use crate::session::Session;
use crate::transport::Http;
use crate::{commands, live, old_session, private_files};

/// Said when Harness counts the account as linked but this helper has no session of its own for it.
pub const SIGN_IN_AGAIN: &str = "Harness connects to Google Messages in a new way. Sign in again.";
const UNREADABLE_SESSION: &str =
    "The saved Google Messages session could not be read. Sign in again.";
/// The time allowed for cancelling a pairing at the end of input (PROTOCOL.md 3.9).
const CANCEL_WAIT: Duration = Duration::from_secs(5);

pub struct Start {
    /// The service's folder, for the session and the files.
    pub folder: PathBuf,
    /// No account is linked: wait for `sign_in`.
    pub link: bool,
    pub http: Arc<dyn Http>,
    pub timing: Timing,
    pub output: Output,
}

/// Runs until the input ends or the helper ends by itself. An error means it could not start.
pub fn run(start: Start, input: impl BufRead + Send + 'static) -> Result<(), String> {
    private_files::create_folder(&start.folder)
        .map_err(|e| format!("Could not create the Google Messages folder: {e}"))?;
    let had_go_session = old_session::remove_go_session(&start.folder);
    let session = if start.link {
        Session::delete(&start.folder);
        private_files::remove_folder_if_present(&start.folder.join(FILES_FOLDER));
        None
    } else {
        let saved = Session::load(&start.folder);
        let why = match &saved {
            _ if had_go_session => Some(SIGN_IN_AGAIN),
            Ok(None) => Some(SIGN_IN_AGAIN),
            Err(e) => {
                log::error!("{e}");
                Some(UNREADABLE_SESSION)
            }
            Ok(Some(_)) => None,
        };
        if let Some(why) = why {
            Session::delete(&start.folder);
            start.output.state("unlinked", why);
            return Ok(());
        }
        saved.ok().flatten()
    };
    let (ended, end) = channel();
    let client = Client::new(
        start.http,
        start.output,
        start.folder,
        start.timing,
        session,
        ended.clone(),
    );
    if !start.link {
        live::start_running(&client, false);
        live::open(&client);
    }
    read_commands(client.clone(), input, ended);
    let _ = end.recv();
    if !client.is_stopping() {
        cancel_pairing_in_time(&client);
        client.end();
    }
    Ok(())
}

/// Reads commands on a thread of its own, each answered on its own thread. Says so on `input_ended` at the end.
fn read_commands(
    client: Arc<Client>,
    input: impl BufRead + Send + 'static,
    input_ended: Sender<()>,
) {
    std::thread::spawn(move || {
        for line in input.lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<Command>(&line) {
                Ok(command) => client.spawn(move |client| commands::answer(client, command)),
                // The line may hold message text, so neither it nor serde's message is passed on.
                Err(e) => {
                    let why = format!("unreadable command: {}", json_error_without_values(&e));
                    match unreadable_command_request(&line) {
                        Some(request) => client.output.emit(Event {
                            error: why,
                            ..Event::answer(request)
                        }),
                        None => log::warn!("{why}"),
                    }
                }
            }
        }
        let _ = input_ended.send(());
    });
}

/// Cancels a pairing still waiting for the emoji, allowing the send a few seconds.
fn cancel_pairing_in_time(client: &Client) {
    let (done, finished) = channel();
    client.spawn(move |client| {
        crate::sign_in::cancel::cancel_pairing(client);
        let _ = done.send(());
    });
    let _ = finished.recv_timeout(CANCEL_WAIT);
}
