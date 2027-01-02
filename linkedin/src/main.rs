//! harness-linkedin links one LinkedIn account, signed in with the cookies of Harness's sign-in window, and passes its
//! messages to Harness. It reads one JSON command per line on stdin and writes one JSON event per line on stdout; its
//! log goes to stderr, never with cookies or message text. It ends when stdin closes.
//!
//!     harness-linkedin linkedin <folder for the session and files> [link]

mod account;
mod api;
mod commands;
mod exchange;
mod http;
mod kept_files;
mod log_to_stderr;
mod parse;
mod private_files;
mod session;
mod start;
mod sync;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use api::Pace;
use api::addresses::LINKEDIN;
use exchange::Output;
use http::ureq_http::UreqHttp;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (folder, link) = match args.as_slice() {
        [_, service, folder] if service == "linkedin" => (folder, false),
        [_, service, folder, link] if service == "linkedin" && link == "link" => (folder, true),
        _ => {
            eprintln!("usage: harness-linkedin linkedin <folder> [link]");
            std::process::exit(2);
        }
    };
    log_to_stderr::start();
    let output = Output::new(std::io::stdout(), link);
    let start = start::Start {
        folder: PathBuf::from(folder),
        link,
        http: Arc::new(UreqHttp::new()),
        linkedin: LINKEDIN.into(),
        pace: Pace::linkedin(),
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
