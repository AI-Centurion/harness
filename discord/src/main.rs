//! harness-discord signs in to one personal Discord account and passes its direct messages, group messages and server
//! channels to Harness. It reads one JSON command per line on stdin and writes one JSON event per line on stdout; its
//! log goes to stderr. It ends when stdin closes.
//!
//!     harness-discord <folder for the sign-in and downloaded files> [link]
//!
//! With `link`, it forgets any saved sign-in and waits for a sign_in command with the token Discord's web page keeps,
//! which Harness's sign-in window reads (src-tauri/src/inbox/discord.rs).

mod commands;
mod directory;
mod dispatch;
mod gateway;
mod helper;
mod history;
mod known;
mod log_to_stderr;
mod messages;
mod mutes;
mod private_files;
mod protocol;
mod rate_limits;
mod rest;
mod session;
mod start;
#[cfg(test)]
mod tests;
mod time;

use std::path::PathBuf;

use gateway::Timing;
use protocol::Output;
use rest::Endpoints;

pub const SIGNED_OUT: &str = "Discord ended this sign-in. Sign in again to see its messages.";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (folder, link) = match args.as_slice() {
        [_, folder] => (folder, false),
        [_, folder, link] if link == "link" => (folder, true),
        _ => {
            eprintln!("usage: harness-discord <folder> [link]");
            std::process::exit(2);
        }
    };
    log_to_stderr::start();
    let output = Output::new(std::io::stdout());
    let start = start::Start {
        folder: PathBuf::from(folder),
        link,
        endpoints: Endpoints::discord(),
        timing: Timing::discord(),
        output: output.clone(),
        end: Box::new(|| std::process::exit(0)),
    };
    let code = match start::run(start, std::io::stdin().lock()) {
        Ok(()) => 0,
        Err(why) => {
            output.state("disconnected", &why);
            1
        }
    };
    std::process::exit(code);
}
