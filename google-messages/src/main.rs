//! harness-google-messages links one Google Messages account, through the user's Android phone, and passes its
//! messages to Harness. It reads one JSON command per line on stdin and writes one JSON event per line on stdout; its
//! log goes to stderr. It ends when stdin closes.
//!
//!     harness-google-messages google_messages <folder for the session and files> [link]

mod account;
mod client;
mod commands;
mod crypto;
mod emoji;
mod exchange;
mod files;
mod live;
mod log_to_stderr;
mod old_session;
mod private_files;
mod session;
mod sign_in;
mod start;
#[cfg(test)]
mod tests;
mod transport;
mod wire;

use std::path::PathBuf;
use std::sync::Arc;

use client::Timing;
use exchange::Output;
use transport::ureq_http::UreqHttp;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (folder, link) = match args.as_slice() {
        [_, service, folder] if service == "google_messages" => (folder, false),
        [_, service, folder, link] if service == "google_messages" && link == "link" => {
            (folder, true)
        }
        _ => {
            eprintln!("usage: harness-google-messages google_messages <folder> [link]");
            std::process::exit(2);
        }
    };
    log_to_stderr::start();
    let output = Output::new(std::io::stdout(), link);
    let start = start::Start {
        folder: PathBuf::from(folder),
        link,
        http: Arc::new(UreqHttp::new()),
        timing: Timing::google(),
        output: output.clone(),
    };
    let code = match start::run(start, std::io::BufReader::new(std::io::stdin())) {
        Ok(()) => 0,
        Err(why) => {
            output.state("disconnected", &why);
            1
        }
    };
    std::process::exit(code);
}
