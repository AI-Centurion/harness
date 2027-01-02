//! The helper's run, from its folder to the end of its input. Everything it depends on comes in `Start`, so that
//! tests can run it against a stand-in for LinkedIn.

use std::io::BufRead;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use crate::account::{Account, FILES_FOLDER};
use crate::api::{Addresses, Client, Pace};
use crate::exchange::command::request_of_unreadable;
use crate::exchange::{Command, Event, Output};
use crate::http::Http;
use crate::session::Session;
use crate::{commands, private_files};

pub const SIGN_IN_AGAIN: &str = "Sign in to LinkedIn again.";

pub struct Start {
    /// The service's folder, for the session and the files.
    pub folder: PathBuf,
    /// No account is linked: wait for `sign_in`.
    pub link: bool,
    pub http: Arc<dyn Http>,
    /// LinkedIn's web site, or a stand-in's.
    pub linkedin: String,
    pub pace: Pace,
    pub output: Output,
}

/// Runs until the input ends or the helper ends by itself. An error means it could not start.
pub fn run(start: Start, input: impl BufRead + Send + 'static) -> Result<(), String> {
    private_files::create_folder(&start.folder)
        .map_err(|e| format!("Could not create the LinkedIn folder: {e}"))?;
    let (ended, end) = channel();
    let client = Client::new(
        start.http,
        Addresses {
            base: start.linkedin,
        },
        start.pace,
    );
    let account = Account::new(
        client,
        start.output.clone(),
        start.folder.clone(),
        start.pace,
        ended.clone(),
    );
    if start.link {
        Session::delete(&start.folder);
        private_files::remove_folder_if_present(&start.folder.join(FILES_FOLDER));
        start.output.state("linking", "");
    } else {
        match Session::load(&start.folder) {
            Ok(Some(session)) => {
                account.set_session(session);
                account.start_syncing();
            }
            saved => {
                if let Err(e) = saved {
                    log::error!("{e}");
                }
                account.sign_out(SIGN_IN_AGAIN);
                return Ok(());
            }
        }
    }
    read_commands(account.clone(), input, ended);
    let _ = end.recv();
    account.end();
    Ok(())
}

/// Reads commands on a thread of its own, each answered on its own thread. Says so on `input_ended` at the end.
fn read_commands(
    account: Arc<Account>,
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
                Ok(command) => {
                    let account = account.clone();
                    std::thread::spawn(move || commands::answer(&account, command));
                }
                Err(_) => match request_of_unreadable(&line) {
                    Some(request) => account.output.emit(Event {
                        error: "unreadable command".into(),
                        ..Event::answer(request)
                    }),
                    None => log::warn!("unreadable command"),
                },
            }
        }
        let _ = input_ended.send(());
    });
}
