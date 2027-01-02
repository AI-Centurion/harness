//! From start to end: waits for the sign-in or reads the saved one, keeps the gateway connected on a thread of its
//! own, and answers Harness's commands, each on its own thread, until Harness closes the helper's input.

use std::io::BufRead;
use std::path::PathBuf;
use std::sync::Arc;

use crate::commands;
use crate::dispatch;
use crate::gateway::{self, GatewayEnd, Timing};
use crate::helper::Helper;
use crate::private_files;
use crate::protocol::{Command, Event, Output};
use crate::rest::{Endpoints, Rest};

pub struct Start {
    /// Holds the session and the downloaded files.
    pub folder: PathBuf,
    /// Whether to link an account afresh, with the token a sign_in command brings.
    pub link: bool,
    pub endpoints: Endpoints,
    pub timing: Timing,
    pub output: Output,
    /// Ends the helper once it has said why it stops.
    pub end: Box<dyn Fn() + Send + Sync>,
}

pub fn run(start: Start, input: impl BufRead) -> Result<(), String> {
    let helper = Arc::new(Helper::new(start.output, start.folder, start.endpoints, start.end));
    if start.link {
        helper.session_file().erase();
        private_files::remove_folder_if_present(&helper.media_folder());
    }
    private_files::create_folder(&helper.media_folder()).map_err(|e| format!("Could not make the Discord folder: {e}"))?;
    let saved = if start.link { None } else { helper.session_file().read()? };
    if !start.link && saved.is_none() {
        helper.stop(crate::SIGNED_OUT);
        return Ok(());
    }
    let connection = {
        let helper = helper.clone();
        std::thread::spawn(move || connect(&helper, saved, start.link, &start.timing))
    };
    for line in input.lines() {
        let Ok(line) = line else { break };
        match serde_json::from_str::<Command>(&line) {
            Ok(command) => {
                let helper = helper.clone();
                std::thread::spawn(move || commands::answer(&helper, command));
            }
            // Neither the line nor the parser's message, which quotes it, is logged or answered: it may hold the token.
            Err(_) => match serde_json::from_str::<serde_json::Value>(&line).ok().and_then(|v| v["request"].as_i64()) {
                Some(request) => helper.output.emit(&Event::answer(request, "unreadable command")),
                None => log::warn!("unreadable command"),
            },
        }
    }
    helper.set_stopping();
    connection.join().map_err(|_| "The Discord connection failed.".to_string())?
}

/// Keeps the gateway connected with the saved sign-in, or the one the sign_in command brings.
fn connect(helper: &Arc<Helper>, saved: Option<crate::session::Session>, link: bool, timing: &Timing) -> Result<(), String> {
    let session = match saved {
        Some(session) => {
            helper.output.state("connecting", "");
            session
        }
        None => match helper.wait_for_sign_in() {
            Some(session) => session,
            None => return Ok(()),
        },
    };
    helper.set_rest(Rest::new(helper.endpoints.clone(), session.token.clone()));
    let mut newly_linked = link;
    let mut on_event = |name: &str, d: &serde_json::Value| {
        dispatch::on_event(helper, name, d, newly_linked);
        if name == "READY" {
            newly_linked = false;
        }
    };
    match gateway::run(helper, &session.token, timing, &mut on_event)? {
        GatewayEnd::Stopped => Ok(()),
        GatewayEnd::SignedOut => {
            helper.session_file().erase();
            helper.stop(crate::SIGNED_OUT);
            Ok(())
        }
    }
}
