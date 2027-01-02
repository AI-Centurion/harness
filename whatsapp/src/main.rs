//! harness-whatsapp links one WhatsApp account and passes its messages to Harness.
//! It reads one JSON command per line on stdin and writes one JSON event per line on stdout; its log goes to stderr.
//! It ends when stdin closes.
//!
//!     harness-whatsapp <folder for the session and downloaded media>

mod commands;
mod connection;
mod content;
mod events;
mod helper;
mod incoming;
mod log_to_stderr;
mod names;
mod old_session;
mod protocol;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, BufReader};
use whatsapp_rust::store::SqliteStore;

use helper::Helper;
use names::Names;
use protocol::{Command, Event, Output};

/// Said when the account was linked with the Go helper, whose session this one cannot use.
const LINK_AGAIN: &str = "Harness connects to WhatsApp in a new way. Link it again by scanning the code.";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, folder] = args.as_slice() else {
        eprintln!("usage: harness-whatsapp <folder>");
        std::process::exit(2);
    };
    log_to_stderr::start();
    let output = Output::new(std::io::stdout());
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("could not start the async runtime");
    if let Err(e) = runtime.block_on(run(PathBuf::from(folder), output.clone())) {
        output.state("unlinked", &e);
        std::process::exit(1);
    }
    std::process::exit(0);
}

async fn run(folder: PathBuf, output: Output) -> Result<(), String> {
    std::fs::create_dir_all(folder.join("media")).map_err(|e| e.to_string())?;
    let helper = Arc::new(Helper { output: output.clone(), names: Names::open(folder.join("names.json")), folder: folder.clone() });
    if old_session::remove_go_session(&folder) {
        helper.stop(LINK_AGAIN);
    }
    let store = SqliteStore::open(&session_path(&folder)).await.map_err(|e| format!("Could not open the WhatsApp session: {e}"))?;
    let mut bot = connection::start(helper.clone(), store).await?;
    let client = bot.client();
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    loop {
        tokio::select! {
            line = lines.next_line() => {
                let Ok(Some(line)) = line else { break };
                match serde_json::from_str::<Command>(&line) {
                    Ok(command) => {
                        let (helper, client) = (helper.clone(), client.clone());
                        tokio::spawn(async move { commands::answer(&helper, &client, command).await });
                    }
                    Err(e) => match unreadable_command_answer(&line, &e) {
                        Some(answer) => output.emit(&answer),
                        None => log::warn!("unreadable command: {line}"),
                    },
                }
            }
            _ = &mut bot => return Err("The WhatsApp connection ended.".into()),
        }
    }
    let report = bot.shutdown().await;
    if !report.is_clean() {
        log::warn!("WhatsApp did not shut down cleanly: {report:?}");
    }
    Ok(())
}

fn session_path(folder: &Path) -> String {
    folder.join(old_session::SESSION_FILE).display().to_string()
}

/// The answer to the unreadable command on `line`, when it has a request number to answer.
fn unreadable_command_answer(line: &str, error: &serde_json::Error) -> Option<Event> {
    let request = serde_json::from_str::<serde_json::Value>(line).ok()?["request"].as_i64()?;
    Some(Event { kind: "answer", request, error: format!("unreadable command: {error}"), ..Event::default() })
}
