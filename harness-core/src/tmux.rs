//! Starting queue workers, conversations, the assistant and cloud sessions in tmux sessions, reading and typing into
//! their panes, and listing tmux sessions. No Tauri.
//!
//! This is the terminal path. An agent started as `claude -p` with stream-json (agent.rs, a `json:` handle) has no
//! screen: the functions marked "Terminal path" read or type into a pane, and are never called for one.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::accounts::Login;

mod assistant;
mod cloud;
mod panes;
mod rules;
mod screen;
mod start;
mod trust;
mod typing;
pub use assistant::*;
pub use cloud::*;
pub use panes::*;
pub use rules::*;
pub use screen::*;
pub use start::*;
pub use trust::*;
pub use typing::*;

/// In tests, answers every tmux call in place of a tmux server: `tmux_stdin` passes its commands as a third argument
/// after `source-file -`.
#[cfg(test)]
type FakeTmux = Box<dyn FnMut(&[&str]) -> Result<Output, String>>;
#[cfg(test)]
thread_local! {
    static FAKE_TMUX: std::cell::RefCell<Option<FakeTmux>> = const { std::cell::RefCell::new(None) };
}

/// The fake's answer to `args` when a test has set one.
#[cfg(test)]
fn fake_tmux(args: &[&str]) -> Option<Result<Output, String>> {
    FAKE_TMUX.with_borrow_mut(|f| f.as_mut().map(|f| f(args)))
}
#[cfg(not(test))]
fn fake_tmux(_: &[&str]) -> Option<Result<Output, String>> {
    None
}

fn tmux(args: &[&str]) -> Result<Output, String> {
    if let Some(out) = fake_tmux(args) {
        return out;
    }
    Command::new("tmux")
        .args(args)
        // As in terminal.rs: use the default tmux server, not the one the app may have been started in.
        .env_remove("TMUX")
        // tmux gives a pane it starts this command's PATH, not the session's: it is the PATH agents start with.
        .env("PATH", crate::search_path::for_agents())
        .stdin(Stdio::null())
        .output()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => "`tmux` is not installed or not on the app's PATH.".to_string(),
            _ => e.to_string(),
        })
}

/// Runs tmux commands written to its stdin (`source-file -`), for a value that must not be on a command line.
fn tmux_stdin(commands: &str) -> Result<(), String> {
    if let Some(out) = fake_tmux(&["source-file", "-", commands]) {
        return out
            .ok()
            .filter(|o| o.status.success())
            .map(|_| ())
            .ok_or_else(|| "tmux refused the command.".into());
    }
    let mut child = Command::new("tmux")
        .args(["source-file", "-"])
        .env_remove("TMUX")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        // Dropped: an error could quote the command, which holds the value.
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let written = child
        .stdin
        .take()
        .map(|mut s| s.write_all(commands.as_bytes()));
    match (written, child.wait()) {
        (Some(Ok(())), Ok(status)) if status.success() => Ok(()),
        _ => Err("tmux refused the command.".into()),
    }
}

fn tmux_ok(args: &[&str]) -> Result<(), String> {
    let out = tmux(args)?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err
        .lines()
        .next()
        .unwrap_or("tmux refused the command.")
        .trim()
        .to_string())
}

#[cfg(test)]
mod tests;
