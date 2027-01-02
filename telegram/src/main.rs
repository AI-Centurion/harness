//! harness-telegram signs in to one Telegram account by QR code and passes its messages to Harness.
//! It reads one JSON command per line on stdin and writes one JSON event per line on stdout; its log goes to stderr.
//! It ends when stdin closes.
//!
//!     harness-telegram <folder for the session and downloaded files>
//!
//! Harness gives the API ID and API hash the user got from my.telegram.org in TELEGRAM_API_ID and TELEGRAM_API_HASH.

mod account;
mod commands;
mod connection;
mod content;
mod events;
mod helper;
mod history;
mod incoming;
mod listening;
mod log_to_stderr;
mod names;
mod protocol;
mod session_file;
mod telegram_account;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use grammers_client::sender::{ConnectionParams, SenderPool};
use grammers_client::Client;
use tokio::io::{AsyncBufReadExt, BufReader};

use helper::Helper;
use protocol::{Command, Event, Output};
use session_file::SessionFile;
use telegram_account::TelegramAccount;

pub const NO_API_ID: &str = "Add the API ID and API hash from my.telegram.org first.";

/// The name Telegram shows under Devices.
const DEVICE_NAME: &str = "Harness";

/// The app's ID and hash at Telegram.
pub struct ApiCredentials {
    pub id: i32,
    pub hash: String,
}

/// The credentials in `id` and `hash`; None when either is missing or the ID is not a number.
pub fn api_credentials(id: Option<String>, hash: Option<String>) -> Option<ApiCredentials> {
    let id = id?.trim().parse().ok()?;
    let hash = hash?.trim().to_string();
    (!hash.is_empty()).then_some(ApiCredentials { id, hash })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, folder] = args.as_slice() else {
        eprintln!("usage: harness-telegram <folder>");
        std::process::exit(2);
    };
    log_to_stderr::start();
    let output = Output::new(std::io::stdout());
    let Some(credentials) = api_credentials(std::env::var("TELEGRAM_API_ID").ok(), std::env::var("TELEGRAM_API_HASH").ok()) else {
        output.state("disconnected", NO_API_ID);
        std::process::exit(1);
    };
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("could not start the async runtime");
    if let Err(e) = runtime.block_on(run(PathBuf::from(folder), credentials, output.clone())) {
        output.state("disconnected", &e);
        std::process::exit(1);
    }
    std::process::exit(0);
}

async fn run(folder: PathBuf, credentials: ApiCredentials, output: Output) -> Result<(), String> {
    std::fs::create_dir_all(folder.join("media")).map_err(|e| e.to_string())?;
    let session = Arc::new(SessionFile::open(folder.join("session.json"))?);
    let params = ConnectionParams { device_model: DEVICE_NAME.into(), ..ConnectionParams::default() };
    let SenderPool { runner, handle, updates } = SenderPool::with_configuration(session.clone(), credentials.id, params);
    let client = Client::new(handle.clone());
    let pool = tokio::spawn(runner.run());
    let account = TelegramAccount { client, session: session.clone(), api_id: credentials.id, api_hash: credentials.hash };
    let helper = Arc::new(Helper::new(output.clone(), account, folder, Box::new(|| std::process::exit(0))));
    let mut listening = tokio::spawn(listening::connect_and_listen(helper.clone(), handle.thin.clone(), session, updates));
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let ended = loop {
        tokio::select! {
            line = lines.next_line() => {
                let Ok(Some(line)) = line else { break Ok(()) };
                match serde_json::from_str::<Command>(&line) {
                    Ok(command) => {
                        let helper = helper.clone();
                        tokio::spawn(async move { commands::answer(&helper, command).await });
                    }
                    // The line is not logged: it may hold the two-step password.
                    Err(e) => match unreadable_command_answer(&line, &e) {
                        Some(answer) => output.emit(&answer),
                        None => log::warn!("unreadable command"),
                    },
                }
            }
            done = &mut listening => break done.map_err(|e| e.to_string()).and_then(|r| r),
        }
    };
    handle.thin.quit();
    let _ = pool.await;
    ended
}

/// The answer to the unreadable command on `line`, when it has a request number to answer.
fn unreadable_command_answer(line: &str, error: &serde_json::Error) -> Option<Event> {
    let request = serde_json::from_str::<serde_json::Value>(line).ok()?["request"].as_i64()?;
    Some(Event { kind: "answer", request, error: format!("unreadable command: {error}"), ..Event::default() })
}
